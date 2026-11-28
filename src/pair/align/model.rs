//! The mapping from a point of A to a point of B, and the small linear
//! algebra its fit needs.
//!
//! Two forms, one parameter vector `p` of six:
//!
//! * **Rotation** (both focal lengths known): the prototype's model
//!   (`r3_lib.RotMapF`) — a rotation of the camera about its entrance pupil
//!   (`p[0..3]`, a rotation vector in radians), one focal-ratio correction
//!   (`exp(p[3])` times the metadata's focal ratio) and one radial term per
//!   lens (`p[4]` for A, `p[5]` for B), each normalised by its frame's half
//!   diagonal.
//! * **Planar** (a focal length unknown): the same model in the limit of a
//!   long lens, where a rotation about the pupil is a shift and a turn —
//!   `p[0..2]` the shift in B px, `p[2]` the turn in radians, `exp(p[3])` B
//!   px per A px — with the same two radial terms. Without a focal length a
//!   pan cannot be told from a shift, and this is the form that does not
//!   pretend to.
//!
//! Coordinates are continuous pixel coordinates of each frame (centre of
//! pixel `k` at `k + 0.5`); the optical centres and half diagonals are
//! carried explicitly so the model moves between a working copy and the
//! full frame by scaling ([`Model::scaled`]).

/// The two forms; `Rotation` carries the focal lengths in px of the frames
/// the model is in (B's is the metadata's prior, `p[3]` corrects it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Rotation { fa: f64, fb: f64 },
    Planar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Model {
    pub kind: Kind,
    pub p: [f64; 6],
    pub ca: [f64; 2],
    pub cb: [f64; 2],
    pub rna: f64,
    pub rnb: f64,
}

/// The rotation matrix of the rotation vector `r` (Rodrigues).
pub(crate) fn rodrigues(r: [f64; 3]) -> [[f64; 3]; 3] {
    let th = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    if th < 1e-12 {
        return [[1.0, -r[2], r[1]], [r[2], 1.0, -r[0]], [-r[1], r[0], 1.0]];
    }
    let (x, y, z) = (r[0] / th, r[1] / th, r[2] / th);
    let (s, c) = th.sin_cos();
    let t = 1.0 - c;
    [
        [c + x * x * t, x * y * t - z * s, x * z * t + y * s],
        [y * x * t + z * s, c + y * y * t, y * z * t - x * s],
        [z * x * t - y * s, z * y * t + x * s, c + z * z * t],
    ]
}

/// The rotation vector of the rotation matrix `m` (the inverse of
/// [`rodrigues`]).
pub(crate) fn rotvec(m: &[[f64; 3]; 3]) -> [f64; 3] {
    let tr = m[0][0] + m[1][1] + m[2][2];
    let th = ((tr - 1.0) * 0.5).clamp(-1.0, 1.0).acos();
    let v = [m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]];
    if th < 1e-9 {
        return [v[0] * 0.5, v[1] * 0.5, v[2] * 0.5];
    }
    let k = th / (2.0 * th.sin());
    [v[0] * k, v[1] * k, v[2] * k]
}

pub(crate) fn mat_mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut o = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            o[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    o
}

pub(crate) fn mat_vec(a: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2])
}

pub(crate) fn transpose(a: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    [[a[0][0], a[1][0], a[2][0]], [a[0][1], a[1][1], a[2][1]], [a[0][2], a[1][2], a[2][2]]]
}

/// The radial term `k` applied about `c`, radius normalised by `rn`.
fn dist(p: [f64; 2], k: f64, c: [f64; 2], rn: f64) -> [f64; 2] {
    let q = [(p[0] - c[0]) / rn, (p[1] - c[1]) / rn];
    let g = 1.0 + k * (q[0] * q[0] + q[1] * q[1]);
    [c[0] + q[0] * g * rn, c[1] + q[1] * g * rn]
}

/// Its inverse, by the prototype's eight fixed-point steps.
fn undist(p: [f64; 2], k: f64, c: [f64; 2], rn: f64) -> [f64; 2] {
    let q0 = [(p[0] - c[0]) / rn, (p[1] - c[1]) / rn];
    let mut q = q0;
    for _ in 0..8 {
        let g = 1.0 + k * (q[0] * q[0] + q[1] * q[1]);
        q = [q0[0] / g, q0[1] / g];
    }
    [c[0] + q[0] * rn, c[1] + q[1] * rn]
}

impl Model {
    /// The model with every parameter at zero (the focal prior, no
    /// rotation, no radial term).
    pub fn zero(kind: Kind, size_a: (usize, usize), size_b: (usize, usize)) -> Model {
        let c = |(w, h): (usize, usize)| [w as f64 * 0.5, h as f64 * 0.5];
        let rn = |(w, h): (usize, usize)| (w as f64).hypot(h as f64) * 0.5;
        Model { kind, p: [0.0; 6], ca: c(size_a), cb: c(size_b), rna: rn(size_a), rnb: rn(size_b) }
    }

    /// Where A's point `(x, y)` is seen in B.
    pub fn map(&self, x: f64, y: f64) -> [f64; 2] {
        let p = &self.p;
        let q = undist([x, y], p[4], self.ca, self.rna);
        let pd = match self.kind {
            Kind::Rotation { fa, fb } => {
                let ray = [(q[0] - self.ca[0]) / fa, (q[1] - self.ca[1]) / fa, 1.0];
                let r = mat_vec(&rodrigues([p[0], p[1], p[2]]), ray);
                let k = fb * p[3].exp() / r[2];
                [self.cb[0] + k * r[0], self.cb[1] + k * r[1]]
            }
            Kind::Planar => {
                let d = [q[0] - self.ca[0], q[1] - self.ca[1]];
                let (s, c) = p[2].sin_cos();
                let k = p[3].exp();
                [self.cb[0] + k * (c * d[0] - s * d[1]) + p[0], self.cb[1] + k * (s * d[0] + c * d[1]) + p[1]]
            }
        };
        dist(pd, p[5], self.cb, self.rnb)
    }

    /// The same mapping between frames `ka` (A) and `kb` (B) times larger:
    /// every position, focal length and half diagonal scales; angles, the
    /// focal correction and the normalised radial terms do not; the planar
    /// shift is in B px and its scale is B px per A px.
    pub fn scaled(&self, ka: f64, kb: f64) -> Model {
        let mut m = *self;
        m.ca = [self.ca[0] * ka, self.ca[1] * ka];
        m.cb = [self.cb[0] * kb, self.cb[1] * kb];
        m.rna = self.rna * ka;
        m.rnb = self.rnb * kb;
        match self.kind {
            Kind::Rotation { fa, fb } => m.kind = Kind::Rotation { fa: fa * ka, fb: fb * kb },
            Kind::Planar => {
                m.p[0] *= kb;
                m.p[1] *= kb;
                m.p[3] += (kb / ka).ln();
            }
        }
        m
    }

    /// The mapping's local similarity at A's optical centre: B px per A px
    /// and the turn in degrees, positive clockwise on screen (the form
    /// `AlignReport` states).
    pub fn similarity_at_centre(&self) -> (f64, f64) {
        let (x, y) = (self.ca[0], self.ca[1]);
        let h = 0.5;
        let (a, b) = (self.map(x + h, y), self.map(x - h, y));
        let (c, d) = (self.map(x, y + h), self.map(x, y - h));
        let j = [(a[0] - b[0]) / (2.0 * h), (c[0] - d[0]) / (2.0 * h), (a[1] - b[1]) / (2.0 * h), (c[1] - d[1]) / (2.0 * h)];
        let scale = (j[0] * j[3] - j[1] * j[2]).abs().sqrt();
        let rot = (j[2] - j[1]).atan2(j[0] + j[3]).to_degrees();
        (scale, rot)
    }
}

/// Symmetric eigen-decomposition by cyclic Jacobi rotations: the eigenvalues
/// ascending, and the eigenvectors as COLUMNS of the returned `n × n`
/// row-major matrix.
pub(crate) fn eig_sym(a: &[f64], n: usize) -> (Vec<f64>, Vec<f64>) {
    let mut m = a.to_vec();
    let mut v = vec![0.0; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    for _ in 0..100 {
        let off: f64 = (0..n).flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j))).map(|(i, j)| m[i * n + j].powi(2)).sum();
        let scale: f64 = m.iter().map(|x| x * x).sum::<f64>().max(1e-300);
        if off <= 1e-30 * scale {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = m[p * n + q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let theta = (m[q * n + q] - m[p * n + p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (mkp, mkq) = (m[k * n + p], m[k * n + q]);
                    m[k * n + p] = c * mkp - s * mkq;
                    m[k * n + q] = s * mkp + c * mkq;
                }
                for k in 0..n {
                    let (mpk, mqk) = (m[p * n + k], m[q * n + k]);
                    m[p * n + k] = c * mpk - s * mqk;
                    m[q * n + k] = s * mpk + c * mqk;
                }
                for k in 0..n {
                    let (vkp, vkq) = (v[k * n + p], v[k * n + q]);
                    v[k * n + p] = c * vkp - s * vkq;
                    v[k * n + q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| m[i * n + i].total_cmp(&m[j * n + j]));
    let vals = order.iter().map(|&i| m[i * n + i]).collect();
    let mut vecs = vec![0.0; n * n];
    for (col, &i) in order.iter().enumerate() {
        for r in 0..n {
            vecs[r * n + col] = v[r * n + i];
        }
    }
    (vals, vecs)
}

/// The pseudo-inverse of a symmetric `n × n` matrix (eigenvalues below
/// `1e-15 ·` the largest treated as zero, numpy's default cut).
pub(crate) fn pinv_sym(a: &[f64], n: usize) -> Vec<f64> {
    let (vals, vecs) = eig_sym(a, n);
    let top = vals.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mut out = vec![0.0; n * n];
    for (k, &l) in vals.iter().enumerate() {
        if l.abs() <= 1e-15 * top || l == 0.0 {
            continue;
        }
        for i in 0..n {
            for j in 0..n {
                out[i * n + j] += vecs[i * n + k] * vecs[j * n + k] / l;
            }
        }
    }
    out
}

/// `a x = b` for a square `n × n` row-major `a`, Gaussian elimination with
/// partial pivoting; `None` when `a` is singular.
pub(crate) fn solve(a: &[f64], n: usize, b: &[f64]) -> Option<Vec<f64>> {
    let mut m = a.to_vec();
    let mut x = b.to_vec();
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| m[i * n + col].abs().total_cmp(&m[j * n + col].abs()))?;
        if m[piv * n + col].abs() < 1e-300 {
            return None;
        }
        if piv != col {
            for k in 0..n {
                m.swap(piv * n + k, col * n + k);
            }
            x.swap(piv, col);
        }
        for r in col + 1..n {
            let f = m[r * n + col] / m[col * n + col];
            for k in col..n {
                m[r * n + k] -= f * m[col * n + k];
            }
            x[r] -= f * x[col];
        }
    }
    for col in (0..n).rev() {
        let s: f64 = (col + 1..n).map(|k| m[col * n + k] * x[k]).sum();
        x[col] = (x[col] - s) / m[col * n + col];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

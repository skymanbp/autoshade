//! The pixel blocks' shared tools: the master's transfer curve both ways, a
//! Gaussian blur, row strips with a halo, the one way a stage writes the
//! placed layer, the seam measure, CIE76 ΔE, a hashed Gaussian, and the small
//! exact numerics the blocks need (non-negative least squares, a bounded
//! least-squares fit, the largest eigenvalue of a 3 × 3 symmetric matrix).
//!
//! **Domain.** A [`Frame`] holds sRGB-ENCODED values. Haze, light gains and
//! grain are defined in LINEAR light, so every block converts with [`lin`]
//! (the crate's `render::srgb_to_linear`) before it computes and with [`enc`]
//! (`render::linear_to_srgb`) when it writes, and says so where it does.

use std::collections::HashMap;

use rayon::prelude::*;

use super::types::{Frame, SoftMask, Work};
use crate::render::{gauss_blur_plane, linear_to_srgb, srgb_to_linear};

/// Encoded → linear light, per channel, through the master's own sRGB curve.
pub(super) fn lin(p: [f32; 3]) -> [f32; 3] {
    p.map(srgb_to_linear)
}

/// Linear light → encoded, the inverse of [`lin`]. Negative and above-one
/// values pass through the curve's linear toe and power arm unclamped, so a
/// stage's intermediate survives the round trip; only the composite's end
/// clamps.
pub(super) fn enc(z: [f32; 3]) -> [f32; 3] {
    z.map(linear_to_srgb)
}

/// Rec. 709 luminance weights of linear sRGB.
pub(super) const REC709: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// Linear Rec. 709 luminance of a linear pixel (the shared types' EV and the
/// grain report's luma).
pub(super) fn luma(z: [f32; 3]) -> f32 {
    REC709[0] * z[0] + REC709[1] * z[1] + REC709[2] * z[2]
}

/// The contract's luminance, `0.25·R + 0.5·G + 0.25·B` of linear light: what
/// B's opacity, the edge widths, A's lights and the light match's held-out
/// error are read from, so those numbers are the prototype's quantities.
pub(super) const LUM121: [f32; 3] = [0.25, 0.5, 0.25];

pub(super) fn lum121(z: [f32; 3]) -> f32 {
    LUM121[0] * z[0] + LUM121[1] * z[1] + LUM121[2] * z[2]
}

/// A Gaussian blur of one plane (`render::gauss_blur_plane`, borders
/// clamped, radius ⌈4σ⌉); `sigma ≤ 0` is the identity.
pub(super) fn blur(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 0.0 { src.to_vec() } else { gauss_blur_plane(src, w, h, sigma) }
}

/// The rows a blur of `sigma` reads on each side: its kernel radius.
pub(super) fn reach(sigma: f32) -> usize {
    (4.0 * sigma).ceil() as usize
}

/// Row strips over a frame `h` tall: `rows` rows each, with `halo` rows above
/// and below clipped at the frame, as `(lo, y0, y1, hi)` — the strip owns rows
/// `y0..y1` and reads `lo..hi`. A blur whose radius is at most `halo` gives
/// the owned rows exactly the values a whole-frame blur gives them.
pub(super) fn strips(h: usize, rows: usize, halo: usize) -> Vec<(usize, usize, usize, usize)> {
    let rows = rows.max(1);
    (0..h.div_ceil(rows))
        .map(|i| {
            let (y0, y1) = (i * rows, ((i + 1) * rows).min(h));
            (y0.saturating_sub(halo), y0, y1, (y1 + halo).min(h))
        })
        .collect()
}

/// The `q` quantile with linear interpolation between order statistics (the
/// default rule of numpy, which the prototype used). `NaN` when empty.
pub(super) fn quantile(v: &mut [f32], q: f32) -> f32 {
    if v.is_empty() {
        return f32::NAN;
    }
    v.sort_unstable_by(|a, b| a.total_cmp(b));
    let pos = q.clamp(0.0, 1.0) as f64 * (v.len() - 1) as f64;
    let i = pos.floor() as usize;
    let f = (pos - i as f64) as f32;
    if i + 1 < v.len() { v[i] + (v[i + 1] - v[i]) * f } else { v[i] }
}

/// 1.4826 × the median absolute deviation: the Gaussian σ of `v`, robust to
/// outliers. Reorders `v`.
pub(super) fn mad_sigma(v: &mut [f32]) -> f32 {
    let med = quantile(v, 0.5);
    for x in v.iter_mut() {
        *x = (*x - med).abs();
    }
    1.4826 * quantile(v, 0.5)
}

/// CIE Lab (D65) of an sRGB-encoded pixel — the conversion the zoned fit
/// reports ΔE in (`fit::pixels::cie_lab`, private to that module).
pub(super) fn lab(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = lin(rgb);
    let f = |t: f32| if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 };
    let x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047);
    let y = f(0.2126729 * r + 0.7151522 * g + 0.0721750 * b);
    let z = f((0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// CIE76 ΔE between two Lab colours.
pub(super) fn de76(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The pixels of class `true` that lie within `r` px (Euclidean, between
/// pixel centres) of a pixel of class `false`: the bounded form of
/// `distance_transform_edt(class) <= r`. The nearest `false` pixel of any
/// `true` pixel is 8-adjacent to a `true` one, so marking around those
/// boundary pixels only is exact.
pub(super) fn near_other(class: &[bool], w: usize, h: usize, r: f32) -> Vec<bool> {
    let mut out = vec![false; w * h];
    let ri = r.floor().max(0.0) as i64;
    let r2 = r * r;
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let k = (y as usize) * w + x as usize;
            if class[k] {
                continue;
            }
            let touches = (-1..=1).any(|dy: i64| {
                (-1..=1).any(|dx: i64| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64 && class[ny as usize * w + nx as usize]
                })
            });
            if !touches {
                continue;
            }
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 || (dx * dx + dy * dy) as f32 > r2 {
                        continue;
                    }
                    let q = ny as usize * w + nx as usize;
                    if class[q] {
                        out[q] = true;
                    }
                }
            }
        }
    }
    out
}

/// The layer a placed pixel is mixed over: A's own pixel, or in the fill band
/// A's other side reflected inward (`edge::outside` builds it; the same
/// layer for the replace and for every stage after it).
pub(super) struct Outside<'a> {
    pub a: &'a Frame,
    /// Encoded pixels by index, where the layer is not A's own.
    pub fill: HashMap<usize, [f32; 3]>,
}

impl Outside<'_> {
    /// The layer's encoded pixel `k`.
    pub fn at(&self, k: usize) -> [f32; 3] {
        self.fill.get(&k).copied().unwrap_or(self.a.px[k])
    }
}

/// The one way a stage writes B's placed layer, in LINEAR light.
///
/// [`super::replace`] mixed `z = (1 − p)·z_O + p·z_B`, `z_O` the outside
/// layer ([`Outside`]). A stage maps B's own pixel `z_B → g·z_B + c` (per
/// channel, per pixel: `map(x, y)` gives `(g, c)`), and the mix stays the
/// replace's: `z' = (1 − p)·z_O + g·(z − (1 − p)·z_O) + p·c`, which is exact
/// and never divides by `p`. Pixels with `p = 0` are not touched, so they
/// keep the replace's bytes. Only rows `y0..y1` are written.
pub(super) fn apply_rows(work: &mut Work, outside: &Outside<'_>, y0: usize, y1: usize, map: impl Fn(usize, usize) -> ([f32; 3], [f32; 3]) + Sync) {
    let w = work.picture.w;
    let rows = &mut work.picture.px[y0 * w..y1 * w];
    let placed = &work.placed.v[y0 * w..y1 * w];
    rows.par_chunks_mut(w).zip(placed.par_chunks(w)).enumerate().for_each(|(j, (row, prow))| {
        let y = y0 + j;
        for x in 0..w {
            let p = prow[x];
            if p <= 0.0 {
                continue;
            }
            let (g, c) = map(x, y);
            let za = lin(outside.at(y * w + x));
            let z = lin(row[x]);
            let mut o = [0.0f32; 3];
            for ch in 0..3 {
                let keep = (1.0 - p) * za[ch];
                o[ch] = keep + g[ch] * (z[ch] - keep) + p * c[ch];
            }
            row[x] = enc(o);
        }
    });
}

/// [`apply_rows`] over the whole frame.
pub(super) fn apply_all(work: &mut Work, outside: &Outside<'_>, map: impl Fn(usize, usize) -> ([f32; 3], [f32; 3]) + Sync) {
    let h = work.picture.h;
    apply_rows(work, outside, 0, h, map);
}

/// The median ΔE across the placed area's border: per 32 px tile, the mean
/// Lab of the ring just inside (fully placed pixels within 3 px of a pixel
/// that is not) against the mean Lab of the ring just outside (unplaced
/// pixels within 3 px of a placed one), over the tiles holding at least 8
/// pixels of each ring, leaving out the pixels of `content_edge` (when it
/// is not empty): a cut area's own border is a change of content, which no
/// seam can or should hide. `NaN` when the area has no border left to
/// measure (it is the whole frame, its only border is its content edge, or
/// no tile holds both rings).
pub(super) fn seam_de(picture: &Frame, placed: &SoftMask, content_edge: &[bool]) -> f32 {
    let (w, h) = (picture.w, picture.h);
    let full: Vec<bool> = placed.v.iter().map(|&p| p >= 1.0).collect();
    let none: Vec<bool> = placed.v.iter().map(|&p| p <= 0.0).collect();
    let inside = near_other(&full, w, h, 3.0);
    let outside = near_other(&none, w, h, 3.0);
    const T: usize = 32;
    let (tw, th) = (w.div_ceil(T), h.div_ceil(T));
    let mut acc = vec![([0.0f64; 3], 0usize, [0.0f64; 3], 0usize); tw * th];
    for y in 0..h {
        for x in 0..w {
            let k = y * w + x;
            if (!inside[k] && !outside[k]) || content_edge.get(k).copied().unwrap_or(false) {
                continue;
            }
            let l = lab(picture.px[k]);
            let t = &mut acc[(y / T) * tw + x / T];
            let (sum, n) = if inside[k] { (&mut t.0, &mut t.1) } else { (&mut t.2, &mut t.3) };
            for c in 0..3 {
                sum[c] += l[c] as f64;
            }
            *n += 1;
        }
    }
    let mut des: Vec<f32> = acc
        .iter()
        .filter(|t| t.1 >= 8 && t.3 >= 8)
        .map(|t| {
            let mean = |s: &[f64; 3], n: usize| s.map(|v| (v / n as f64) as f32);
            de76(mean(&t.0, t.1), mean(&t.2, t.3))
        })
        .collect();
    quantile(&mut des, 0.5)
}

/// A cell grid's value at pixel `(x, y)`: bilinear between cell centres
/// (cells `cell` px square, centres at `cell·i + cell/2`), clamped at the
/// grid's edge — the resize the prototype made with `cv2.INTER_LINEAR`.
pub(super) fn cell_bilinear(grid: &[f32], cw: usize, ch: usize, cell: f32, x: usize, y: usize) -> f32 {
    let fx = ((x as f32 + 0.5) / cell - 0.5).clamp(0.0, (cw - 1) as f32);
    let fy = ((y as f32 + 0.5) / cell - 0.5).clamp(0.0, (ch - 1) as f32);
    let (ix, iy) = ((fx as usize).min(cw.saturating_sub(2)), (fy as usize).min(ch.saturating_sub(2)));
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
    let at = |i: usize, j: usize| grid[j.min(ch - 1) * cw + i.min(cw - 1)];
    let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * tx;
    let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * tx;
    top + (bottom - top) * ty
}

/// A 64-bit mix (SplitMix64's finaliser).
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A uniform value in (0, 1) from the hash of `stream` and `k`.
pub(super) fn unit(stream: u64, k: u64) -> f64 {
    ((mix(mix(stream) ^ k) >> 11) as f64 + 0.5) / (1u64 << 53) as f64
}

/// A standard Gaussian sample from the hash of `stream` and `k` (Box–Muller):
/// the same value for the same pixel however the frame is cut into strips.
pub(super) fn gauss(stream: u64, k: u64) -> f32 {
    let (u1, u2) = (unit(stream, 2 * k), unit(stream, 2 * k + 1));
    ((-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()) as f32
}

/// `x` solving the square system `m·x = b` by Gaussian elimination with
/// partial pivoting; `None` when it is singular.
fn solve(mut m: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs()))?;
        if m[piv][col].abs() < 1e-300 {
            return None;
        }
        m.swap(col, piv);
        b.swap(col, piv);
        let pivot_row = m[col].clone();
        for row in col + 1..n {
            let f = m[row][col] / pivot_row[col];
            for (v, p) in m[row][col..].iter_mut().zip(&pivot_row[col..]) {
                *v -= f * p;
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| m[i][k] * x[k]).sum();
        x[i] = (b[i] - s) / m[i][i];
    }
    Some(x)
}

/// Least squares of `a·x = b` over the columns `cols` only (the others 0),
/// through the normal equations.
fn lstsq_cols(a: &[Vec<f64>], b: &[f64], cols: &[usize], n: usize) -> Vec<f64> {
    let ata: Vec<Vec<f64>> = cols.iter().map(|&i| cols.iter().map(|&j| a.iter().map(|r| r[i] * r[j]).sum()).collect()).collect();
    let atb: Vec<f64> = cols.iter().map(|&i| a.iter().zip(b).map(|(r, v)| r[i] * v).sum()).collect();
    let s = solve(ata, atb).unwrap_or_else(|| vec![0.0; cols.len()]);
    let mut x = vec![0.0; n];
    for (&i, v) in cols.iter().zip(s) {
        x[i] = v;
    }
    x
}

/// Non-negative least squares, `argmin ‖a·x − b‖` with `x ≥ 0` (Lawson and
/// Hanson's active set — `scipy.optimize.nnls`). Columns in `fixed_zero`
/// stay 0.
pub(super) fn nnls(a: &[Vec<f64>], b: &[f64], fixed_zero: &[bool]) -> Vec<f64> {
    let n = a.first().map_or(0, |r| r.len());
    let mut x = vec![0.0; n];
    let mut passive = vec![false; n];
    let tol = 1e-12;
    let grad = |x: &[f64]| -> Vec<f64> {
        let r: Vec<f64> = a.iter().zip(b).map(|(row, v)| v - row.iter().zip(x).map(|(p, q)| p * q).sum::<f64>()).collect();
        (0..n).map(|j| a.iter().zip(&r).map(|(row, v)| row[j] * v).sum()).collect()
    };
    for _ in 0..3 * n.max(1) {
        let wv = grad(&x);
        let Some(j) = (0..n).filter(|&j| !passive[j] && !fixed_zero[j] && wv[j] > tol).max_by(|&i, &k| wv[i].total_cmp(&wv[k])) else { break };
        passive[j] = true;
        loop {
            let cols: Vec<usize> = (0..n).filter(|&i| passive[i]).collect();
            let s = lstsq_cols(a, b, &cols, n);
            if cols.iter().all(|&i| s[i] > tol) {
                x = s;
                break;
            }
            let alpha = cols.iter().filter(|&&i| s[i] <= tol).map(|&i| x[i] / (x[i] - s[i])).fold(1.0f64, f64::min);
            for i in 0..n {
                x[i] += alpha * (s[i] - x[i]);
                if passive[i] && x[i] <= tol {
                    passive[i] = false;
                    x[i] = 0.0;
                }
            }
            if !passive.iter().any(|&p| p) {
                break;
            }
        }
    }
    x
}

/// A least-squares fit of `res(x)` inside the box `lo ≤ x ≤ hi`
/// (Levenberg–Marquardt on a central-difference Jacobian, each step projected
/// into the box), from `x0`.
pub(super) fn fit_bounded(res: &dyn Fn(&[f64]) -> Vec<f64>, x0: &[f64], lo: &[f64], hi: &[f64]) -> Vec<f64> {
    let n = x0.len();
    let clamp = |x: &mut Vec<f64>| {
        for i in 0..n {
            x[i] = x[i].clamp(lo[i], hi[i]);
        }
    };
    let cost = |x: &[f64]| res(x).iter().map(|r| r * r).sum::<f64>();
    let mut x = x0.to_vec();
    clamp(&mut x);
    let mut c = cost(&x);
    let mut lambda = 1e-3;
    for _ in 0..400 {
        let r = res(&x);
        let jac: Vec<Vec<f64>> = (0..n)
            .map(|i| {
                let step = 1e-6 * x[i].abs().max(1.0);
                let (mut xp, mut xm) = (x.clone(), x.clone());
                xp[i] += step;
                xm[i] -= step;
                let (rp, rm) = (res(&xp), res(&xm));
                rp.iter().zip(&rm).map(|(a, b)| (a - b) / (2.0 * step)).collect()
            })
            .collect();
        let jtj: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| jac[i].iter().zip(&jac[j]).map(|(a, b)| a * b).sum()).collect()).collect();
        let jtr: Vec<f64> = (0..n).map(|i| jac[i].iter().zip(&r).map(|(a, b)| a * b).sum()).collect();
        let mut improved = false;
        for _ in 0..20 {
            let mut m = jtj.clone();
            for i in 0..n {
                m[i][i] += lambda * jtj[i][i].max(1e-12);
            }
            let Some(d) = solve(m, jtr.iter().map(|v| -v).collect()) else { break };
            let mut xn: Vec<f64> = x.iter().zip(&d).map(|(a, b)| a + b).collect();
            clamp(&mut xn);
            let cn = cost(&xn);
            if cn < c {
                let done = (c - cn) <= 1e-15 * c.max(1e-300);
                x = xn;
                c = cn;
                lambda = (lambda * 0.3).max(1e-12);
                improved = !done;
                break;
            }
            lambda *= 10.0;
        }
        if !improved {
            break;
        }
    }
    x
}

/// The largest eigenvalue of a symmetric 3 × 3 matrix (cyclic Jacobi).
pub(super) fn eig_max3(mut m: [[f64; 3]; 3]) -> f64 {
    for _ in 0..50 {
        let off = m[0][1].abs() + m[0][2].abs() + m[1][2].abs();
        if off < 1e-300 {
            break;
        }
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if m[p][q].abs() < 1e-300 {
                continue;
            }
            let theta = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
            let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
            let t = if theta == 0.0 { 1.0 } else { t };
            let (c, s) = (1.0 / (t * t + 1.0).sqrt(), t / (t * t + 1.0).sqrt());
            let mut r = m;
            for k in 0..3 {
                r[k][p] = c * m[k][p] - s * m[k][q];
                r[k][q] = s * m[k][p] + c * m[k][q];
            }
            let r2 = r;
            for k in 0..3 {
                r[p][k] = c * r2[p][k] - s * r2[q][k];
                r[q][k] = s * r2[p][k] + c * r2[q][k];
            }
            m = r;
        }
    }
    m[0][0].max(m[1][1]).max(m[2][2])
}

/// Cholesky factor `l` (lower) of a symmetric positive-definite 3 × 3 matrix,
/// with `1e-6` on the diagonal as the prototype added.
pub(super) fn cholesky3(m: [[f64; 3]; 3]) -> [[f32; 3]; 3] {
    let mut l = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..=i {
            let s: f64 = (0..j).map(|k| l[i][k] * l[j][k]).sum();
            if i == j {
                l[i][j] = (m[i][i] + 1e-6 - s).max(1e-12).sqrt();
            } else {
                l[i][j] = (m[i][j] - s) / l[j][j];
            }
        }
    }
    l.map(|r| r.map(|v| v as f32))
}

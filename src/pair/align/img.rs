//! Plain array maths the aligner and the check share: one f32 plane and its
//! binning, blur and band-pass; bilinear reads; the area resample to a
//! working size; the sRGB transfer through a 16-bit table; Otsu's threshold,
//! the sky component that touches the top edge, a 4-neighbour erosion and
//! dilation, and an exact Euclidean distance transform.
//!
//! Coordinates: pixel `k` covers `[k, k + 1)` and its centre is `k + 0.5`
//! (the pair module's convention). A plane binned by `f` has pixel `j`
//! covering `[j f, (j + 1) f)` of the plane it came from.

use std::sync::OnceLock;

use rayon::prelude::*;

/// One f32 plane, row-major.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Plane {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
}

impl Plane {
    pub fn new(w: usize, h: usize, v: Vec<f32>) -> Plane {
        debug_assert_eq!(v.len(), w * h);
        Plane { w, h, v }
    }

    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.v[y * self.w + x]
    }

    /// The `f × f` box mean; a trailing partial block is dropped, as the
    /// prototype's `binn` drops it, so level pixel `j` covers exactly
    /// `[j f, (j + 1) f)`.
    pub fn bin(&self, f: usize) -> Plane {
        if f <= 1 {
            return self.clone();
        }
        let (w, h) = (self.w / f, self.h / f);
        let k = 1.0 / (f * f) as f32;
        let v = (0..w * h)
            .into_par_iter()
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let mut acc = 0.0f32;
                for yy in y * f..(y + 1) * f {
                    let row = &self.v[yy * self.w + x * f..][..f];
                    acc += row.iter().sum::<f32>();
                }
                acc * k
            })
            .collect();
        Plane { w, h, v }
    }

    /// A Gaussian blur of standard deviation `sigma` px, borders clamped
    /// (the crate's own separable blur).
    pub fn blur(&self, sigma: f32) -> Plane {
        Plane { w: self.w, h: self.h, v: crate::render::gauss_blur_plane(&self.v, self.w, self.h, sigma) }
    }

    /// Bilinear read at the continuous point `(x, y)` (pixel centres at
    /// `k + 0.5`); `None` outside the span of the pixel centres.
    pub fn sample(&self, x: f64, y: f64) -> Option<f32> {
        let (u, v) = (x - 0.5, y - 0.5);
        if !(u >= 0.0 && v >= 0.0 && u <= (self.w - 1) as f64 && v <= (self.h - 1) as f64) {
            return None;
        }
        let (x0, y0) = ((u as usize).min(self.w.saturating_sub(2)), (v as usize).min(self.h.saturating_sub(2)));
        let (fx, fy) = ((u - x0 as f64) as f32, (v - y0 as f64) as f32);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let top = self.at(x0, y0) * (1.0 - fx) + self.at(x1, y0) * fx;
        let bottom = self.at(x0, y1) * (1.0 - fx) + self.at(x1, y1) * fx;
        Some(top * (1.0 - fy) + bottom * fy)
    }

    pub fn max(&self) -> f32 {
        self.v.iter().copied().filter(|v| v.is_finite()).fold(f32::MIN, f32::max)
    }
}

/// The prototype's band-pass: the difference of two Gaussian blurs divided by
/// the wider one, `(G_s1 − G_s2) / max(G_s2, 1e-6 · max G_s2)` — a local
/// contrast, so a gain between the two photos cancels.
pub(crate) fn bandpass(p: &Plane, s1: f32, s2: f32) -> Plane {
    let a = if s1 > 0.0 { p.blur(s1) } else { p.clone() };
    let b = p.blur(s2);
    let floor = 1e-6 * b.max().max(0.0);
    let v = a.v.par_iter().zip(b.v.par_iter()).map(|(a, b)| (a - b) / b.max(floor).max(f32::MIN_POSITIVE)).collect();
    Plane { w: p.w, h: p.h, v }
}

/// sRGB-encoded 0..1 → linear light through a 65 536-entry table: the
/// frames are read through sixteen bits (`stack::pixels16`), so the table is
/// exact on them and within half a 16-bit step on anything else.
pub(crate) fn lin(v: f32) -> f32 {
    static LUT: OnceLock<Vec<f32>> = OnceLock::new();
    let lut = LUT.get_or_init(|| (0..65536).map(|i| crate::render::srgb_to_linear(i as f32 / 65535.0)).collect());
    lut[(v.clamp(0.0, 1.0) * 65535.0 + 0.5) as usize]
}

/// Linear Rec. 709 luminance of an sRGB-encoded pixel (`stack::luma`'s
/// weights, through [`lin`]).
pub(crate) fn lin_luma(p: &[f32; 3]) -> f32 {
    0.2126 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[2])
}

/// One axis of an area resample by the factor `f` ≥ 1: output pixel `i`
/// averages input `[i f, (i + 1) f)`, partial input pixels by their overlap.
fn area_taps(n_in: usize, f: f64) -> Vec<Vec<(usize, f32)>> {
    let n_out = ((n_in as f64 / f) + 1e-9).floor() as usize;
    (0..n_out)
        .map(|i| {
            let (s, e) = (i as f64 * f, ((i + 1) as f64 * f).min(n_in as f64));
            let mut taps = Vec::new();
            let mut k = s.floor() as usize;
            while (k as f64) < e && k < n_in {
                let ov = ((k + 1) as f64).min(e) - (k as f64).max(s);
                if ov > 0.0 {
                    taps.push((k, (ov / (e - s)) as f32));
                }
                k += 1;
            }
            taps
        })
        .collect()
}

/// A `w × h` field read through `get(index)` and area-resampled by `f` ≥ 1
/// (the working copy): `floor(w / f) × floor(h / f)`, so a working pixel
/// `i` covers exactly `[i f, (i + 1) f)` of the frame and a point maps by
/// one factor on both axes. `f = 1` copies.
pub(crate) fn area_down(w: usize, h: usize, f: f64, get: impl Fn(usize) -> f32 + Sync) -> Plane {
    let (tx, ty) = (area_taps(w, f), area_taps(h, f));
    let (ow, oh) = (tx.len(), ty.len());
    let rows: Vec<f32> = (0..h)
        .into_par_iter()
        .flat_map_iter(|y| {
            let get = &get;
            tx.iter().map(move |taps| taps.iter().map(|&(k, wt)| get(y * w + k) * wt).sum::<f32>())
        })
        .collect();
    let v = (0..ow * oh)
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % ow, i / ow);
            ty[y].iter().map(|&(k, wt)| rows[k * ow + x] * wt).sum::<f32>()
        })
        .collect();
    Plane { w: ow, h: oh, v }
}

/// Otsu's threshold over the finite values, on a 256-bin histogram: the
/// level that maximises the between-class variance (bin centres, as the
/// prototype's `otsu`).
pub(crate) fn otsu(values: &[f32]) -> f32 {
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for &v in values.iter().filter(|v| v.is_finite()) {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if lo >= hi {
        return lo;
    }
    let mut hist = [0f64; 256];
    let step = (hi - lo) / 256.0;
    for &v in values.iter().filter(|v| v.is_finite()) {
        hist[(((v - lo) / step) as usize).min(255)] += 1.0;
    }
    let centre = |i: usize| lo + (i as f32 + 0.5) * step;
    let total: f64 = hist.iter().sum();
    let sum_all: f64 = hist.iter().enumerate().map(|(i, n)| n * centre(i) as f64).sum();
    let (mut w0, mut s0, mut best, mut at) = (0.0f64, 0.0f64, -1.0f64, 0usize);
    for (i, n) in hist.iter().enumerate() {
        w0 += n;
        s0 += n * centre(i) as f64;
        let w1 = total - w0;
        let (m0, m1) = (s0 / w0.max(1.0), (sum_all - s0) / w1.max(1.0));
        let score = w0 * w1 * (m0 - m1).powi(2);
        if score > best {
            best = score;
            at = i;
        }
    }
    centre(at)
}

/// The pixels of `mask` 4-connected to its top row (scipy's default label
/// structure in two dimensions).
pub(crate) fn top_component(mask: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut out = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).filter(|&x| mask[x]).collect();
    for &k in &stack {
        out[k] = true;
    }
    while let Some(k) = stack.pop() {
        let (x, y) = (k % w, k / w);
        let mut push = |n: usize| {
            if mask[n] && !out[n] {
                out[n] = true;
                stack.push(n);
            }
        };
        if x > 0 {
            push(k - 1);
        }
        if x + 1 < w {
            push(k + 1);
        }
        if y > 0 {
            push(k - w);
        }
        if y + 1 < h {
            push(k + w);
        }
    }
    let _ = h;
    out
}

/// The sky by the prototype's rule: Otsu on the log of the blurred
/// luminance, the bright side, and of that the component touching the top
/// edge (`r3_lib.sky_mask`).
pub(crate) fn sky_otsu(l: &Plane, blur: f32) -> Vec<bool> {
    let lg: Vec<f32> = l.blur(blur).v.iter().map(|v| v.max(1e-3).ln()).collect();
    let thr = otsu(&lg);
    let bright: Vec<bool> = lg.iter().map(|&v| v > thr).collect();
    top_component(&bright, l.w, l.h)
}

/// One 4-neighbour erosion (a pixel stays when it and its four neighbours
/// are set; outside the frame counts as unset, scipy's border value).
pub(crate) fn erode(m: &[bool], w: usize, h: usize) -> Vec<bool> {
    (0..w * h)
        .map(|k| {
            let (x, y) = (k % w, k / w);
            m[k] && x > 0 && x + 1 < w && y > 0 && y + 1 < h && m[k - 1] && m[k + 1] && m[k - w] && m[k + w]
        })
        .collect()
}

/// `iters` 4-neighbour dilations.
pub(crate) fn dilate(m: &[bool], w: usize, h: usize, iters: usize) -> Vec<bool> {
    let mut cur = m.to_vec();
    for _ in 0..iters {
        cur = (0..w * h)
            .map(|k| {
                let (x, y) = (k % w, k / w);
                cur[k] || (x > 0 && cur[k - 1]) || (x + 1 < w && cur[k + 1]) || (y > 0 && cur[k - w]) || (y + 1 < h && cur[k + w])
            })
            .collect();
    }
    cur
}

/// The mask's boundary: set pixels with an unset 4-neighbour
/// (`mask ^ erode(mask)`).
pub(crate) fn boundary(m: &[bool], w: usize, h: usize) -> Vec<bool> {
    let e = erode(m, w, h);
    m.iter().zip(&e).map(|(a, b)| *a && !b).collect()
}

/// The sky's boundary inside the frame: [`boundary`] with every pixel within
/// 4 px of the frame's edge cleared (the prototype's `bndA_h[:4] = … =
/// False`) — the sky's top row is not its outline.
pub(crate) fn sky_boundary(m: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut b = boundary(m, w, h);
    for (k, v) in b.iter_mut().enumerate() {
        let (x, y) = (k % w, k / w);
        if x < 4 || y < 4 || x + 4 >= w || y + 4 >= h {
            *v = false;
        }
    }
    b
}

/// The exact Euclidean distance from every pixel to the nearest set pixel of
/// `feature`, px (Felzenszwalb and Huttenlocher's two 1-D passes); a frame
/// with no set pixel answers infinity everywhere.
pub(crate) fn distance(feature: &[bool], w: usize, h: usize) -> Vec<f32> {
    const INF: f64 = 1e20;
    fn pass(f: &[f64], d: &mut [f64]) {
        let n = f.len();
        let (mut v, mut z) = (vec![0usize; n], vec![0f64; n + 1]);
        let mut k = 0usize;
        z[0] = f64::NEG_INFINITY;
        z[1] = f64::INFINITY;
        for q in 1..n {
            // The lower envelope of the parabolas rooted at each sample:
            // drop every parabola the one at q hides, then append it. z[0] is
            // minus infinity, so the loop stops at k = 0 at the latest.
            let s = loop {
                let p = v[k];
                let s = ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * (q as f64 - p as f64));
                if s <= z[k] {
                    k -= 1;
                    continue;
                }
                break s;
            };
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f64::INFINITY;
        }
        k = 0;
        for (q, out) in d.iter_mut().enumerate() {
            while z[k + 1] < q as f64 {
                k += 1;
            }
            let p = v[k];
            *out = (q as f64 - p as f64).powi(2) + f[p];
        }
    }
    let mut g: Vec<f64> = feature.iter().map(|&s| if s { 0.0 } else { INF }).collect();
    let cols: Vec<Vec<f64>> = (0..w)
        .into_par_iter()
        .map(|x| {
            let f: Vec<f64> = (0..h).map(|y| g[y * w + x]).collect();
            let mut d = vec![0.0; h];
            pass(&f, &mut d);
            d
        })
        .collect();
    for (x, col) in cols.iter().enumerate() {
        for (y, v) in col.iter().enumerate() {
            g[y * w + x] = *v;
        }
    }
    g.par_chunks_mut(w).for_each(|row| {
        let f = row.to_vec();
        pass(&f, row);
    });
    g.into_iter().map(|v| if v >= INF * 0.5 { f32::INFINITY } else { v.sqrt() as f32 }).collect()
}

/// The median of `v` (NaN for an empty slice), and its `q` quantile by
/// linear interpolation between order statistics (numpy's default).
pub(crate) fn quantile(v: &[f64], q: f64) -> f64 {
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if s.is_empty() {
        return f64::NAN;
    }
    s.sort_by(|a, b| a.total_cmp(b));
    let pos = q * (s.len() - 1) as f64;
    let (i, t) = (pos.floor() as usize, pos - pos.floor());
    if i + 1 < s.len() { s[i] + t * (s[i + 1] - s[i]) } else { s[i] }
}

pub(crate) fn median(v: &[f64]) -> f64 {
    quantile(v, 0.5)
}

/// A standard Gaussian sample from the hash of `seed` and `k`
/// (SplitMix64 and Box–Muller), so every simulated noise field is one field
/// on every machine.
pub(crate) fn gauss(seed: u64, k: u64) -> f32 {
    fn mix(mut x: u64) -> u64 {
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }
    let unit = |k: u64| ((mix(seed ^ mix(k)) >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
    let (u1, u2) = (unit(2 * k), unit(2 * k + 1));
    ((-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()) as f32
}

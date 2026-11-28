//! The measurements made on A and aligned B side by side, at the working
//! size — what the tiers are decided from (Block 1, step 7) and what the
//! consistency check (Block 6) reads again: the noise model of each picture,
//! the per-tile similarity at three scales with each tile's noise ceiling,
//! A's own sky/land edge width, and the skyline re-measured on aligned B.
//!
//! Everything here is in LINEAR light: the noise model is a variance against
//! linear luminance (Poisson–Gauss, `var = a·S + b`), and the ceilings add
//! simulated noise to linear luminance before the band-pass. The pixels are
//! taken out of their sRGB encoding by [`super::img::lin_luma`] when the
//! working copies are made.

use rayon::prelude::*;

use super::img::{bandpass, gauss, median, quantile, Plane};
use super::tiles::{ncc_surface, peak_parabolic};

/// A picture's noise: variance of its linear luminance against the level,
/// `a · S + b`, at the working size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Noise {
    pub a: f64,
    pub b: f64,
}

/// The noise of `l` measured from `l` itself. The prototype fits the same
/// model to the two green photosites of each Bayer quad (`noise_model`); a
/// master has no photosites left, so here each 8 × 8 block gives the
/// variance of the residual `L − mean of its 4 neighbours` (1.25 σ² for
/// white noise), blocks are put in 16 brightness bins, and each bin's 10th
/// percentile — the flattest blocks: texture only adds variance — is taken
/// as its noise, corrected by the 10 % point of χ²₆₃/63 (Wilson–Hilferty).
/// Then `a`, `b` by least squares weighted 1/var, as the prototype weights.
pub(crate) fn noise(l: &Plane) -> Noise {
    const B: usize = 8;
    let (w, h) = (l.w, l.h);
    if w < B + 2 || h < B + 2 {
        return Noise { a: 0.0, b: 1e-8 };
    }
    let blocks: Vec<(f64, f64)> = (0..(h - 2) / B)
        .into_par_iter()
        .flat_map_iter(|by| {
            (0..(w - 2) / B).map(move |bx| {
                let (mut s, mut s2, mut m) = (0.0f64, 0.0f64, 0.0f64);
                for y in 1 + by * B..1 + (by + 1) * B {
                    for x in 1 + bx * B..1 + (bx + 1) * B {
                        let c = l.at(x, y) as f64;
                        let nb = (l.at(x - 1, y) + l.at(x + 1, y) + l.at(x, y - 1) + l.at(x, y + 1)) as f64 * 0.25;
                        let r = c - nb;
                        s += r;
                        s2 += r * r;
                        m += c;
                    }
                }
                let n = (B * B) as f64;
                (m / n, ((s2 - s * s / n) / (n - 1.0)) / 1.25)
            })
        })
        .collect();
    let mut levels: Vec<f64> = blocks.iter().map(|b| b.0).collect();
    levels.sort_by(|a, b| a.total_cmp(b));
    let k = 63.0f64;
    let q10 = (1.0 - 2.0 / (9.0 * k) - 1.2816 * (2.0 / (9.0 * k)).sqrt()).powi(3);
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for i in 0..16 {
        let (lo, hi) = (quantile(&levels, i as f64 / 16.0), quantile(&levels, (i + 1) as f64 / 16.0));
        let vars: Vec<f64> = blocks.iter().filter(|b| b.0 >= lo && (b.0 < hi || i == 15 && b.0 <= hi)).map(|b| b.1).collect();
        if vars.len() < 20 {
            continue;
        }
        let lv: Vec<f64> = blocks.iter().filter(|b| b.0 >= lo && b.0 <= hi).map(|b| b.0).collect();
        xs.push(median(&lv));
        ys.push((quantile(&vars, 0.10) / q10).max(1e-12));
    }
    if xs.len() < 2 {
        let v = ys.first().copied().unwrap_or(1e-8);
        return Noise { a: 0.0, b: v };
    }
    // Weighted least squares of y = a x + b, weight 1/y.
    let (mut sw, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (&x, &y) in xs.iter().zip(&ys) {
        let wt = 1.0 / y;
        sw += wt;
        sx += wt * x;
        sy += wt * y;
        sxx += wt * x * x;
        sxy += wt * x * y;
    }
    let den = sw * sxx - sx * sx;
    let (a, b) = if den.abs() > 1e-300 { ((sw * sxy - sx * sy) / den, (sxx * sy - sx * sxy) / den) } else { (0.0, sy / sw) };
    // A negative slope or offset is noise in the fit, not physics.
    let (a, b) = if a < 0.0 { (0.0, median(&ys)) } else { (a, b.max(1e-12)) };
    Noise { a, b }
}

impl Noise {
    pub fn var(&self, s: f32) -> f32 {
        (self.a * s.max(0.0) as f64 + self.b) as f32
    }

    /// One realisation of this noise over `l` (`sim_noise_half`: the level
    /// read from `l` blurred at 2 px), deterministic in `seed`.
    pub fn realise(&self, l: &Plane, seed: u64) -> Plane {
        let s = l.blur(2.0);
        let v = s.v.par_iter().enumerate().map(|(k, &lv)| gauss(seed, k as u64) * self.var(lv).sqrt()).collect();
        Plane::new(l.w, l.h, v)
    }
}

/// The three scales of the similarity maps (`SCALES`): bin of the working
/// copy, DoG σ pair in that bin's px, search radius in that bin's px.
pub(crate) const SCALES: [(&str, usize, f32, f32, usize); 3] = [("fine", 1, 1.0, 3.0, 8), ("mid", 2, 1.0, 3.0, 8), ("coarse", 8, 1.5, 4.5, 10)];

/// The map's tile, working px: 512 px of a 9568 px frame (`TILE_FULL`) at
/// the copy's scale, a multiple of 16 so it bins evenly to the coarse scale,
/// at least 32.
pub(crate) fn tile_px(long: usize) -> usize {
    (((long as f64 * 512.0 / 9568.0) / 16.0).round() as usize * 16).max(32)
}

/// One tile at one scale: zero-shift NCC, peak NCC and its shift (working
/// px), the peak on the search edge, and the noise ceiling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sim {
    pub ncc0: f64,
    pub peak: f64,
    pub dx: f64,
    pub dy: f64,
    pub edge: bool,
    pub ceiling: f64,
}

impl Sim {
    pub fn norm_peak(&self) -> f64 {
        if self.ceiling > 0.0 { self.peak / self.ceiling.max(1e-6) } else { f64::NAN }
    }
    pub fn norm_zero(&self) -> f64 {
        if self.ceiling > 0.0 { self.ncc0 / self.ceiling.max(1e-6) } else { f64::NAN }
    }
    pub fn shift(&self) -> f64 {
        self.dx.hypot(self.dy)
    }
}

/// The tile grid of the maps (one grid for all three scales, so a place's
/// three scales are one tile) and each tile's numbers per scale.
pub(crate) struct Maps {
    pub tile: usize,
    pub step: usize,
    pub cols: usize,
    pub rows: usize,
    /// `sims[s][r * cols + c]`: scale `s`, `None` where the tile has no data
    /// or is too small at that scale.
    pub sims: [Vec<Option<Sim>>; 3],
    /// Mean linear luminance of A and of B over each tile (covered pixels).
    pub mean_a: Vec<f64>,
    pub mean_b: Vec<f64>,
}

impl Maps {
    /// The working-px origin of tile `i`.
    pub fn origin(&self, i: usize) -> (usize, usize) {
        ((i % self.cols) * self.step, (i / self.cols) * self.step)
    }
}

/// The similarity of A (`a`) and aligned B (`b`, on A's working grid, data
/// where `covered`) per tile and scale (`compute_maps`): band-passed at the
/// scale, NCC at zero shift and at the peak within the search; the noise
/// ceiling from one simulated realisation of each picture's noise passed
/// through the same chain, `sqrt(SNR²_A/(1+SNR²_A) · SNR²_B/(1+SNR²_B))`.
/// A tile is measured at a scale when its whole search window has data and
/// it is at least 8 px of that scale.
pub(crate) fn maps(a: &Plane, b: &Plane, covered: &[bool], na: Noise, nb: Noise) -> Maps {
    let (w, h) = (a.w, a.h);
    let tile = tile_px(w.max(h));
    let step = tile / 2;
    let cols = if w >= tile { (w - tile) / step + 1 } else { 0 };
    let rows = if h >= tile { (h - tile) / step + 1 } else { 0 };
    let a_n = Plane::new(w, h, a.v.iter().zip(&na.realise(a, 11).v).map(|(x, n)| x + n).collect());
    let b_n = Plane::new(w, h, b.v.iter().zip(&nb.realise(b, 12).v).map(|(x, n)| x + n).collect());
    let cov = Plane::new(w, h, covered.iter().map(|&c| if c { 1.0 } else { 0.0 }).collect());
    let sims = SCALES.map(|(_, f, s1, s2, search)| {
        let (la, lan, lb, lbn, cv) = (a.bin(f), a_n.bin(f), b.bin(f), b_n.bin(f), cov.bin(f));
        let fill = |p: &Plane| {
            let (s, n) = p.v.iter().zip(&cv.v).filter(|(_, c)| **c >= 0.999).fold((0.0f64, 0usize), |(s, n), (v, _)| (s + *v as f64, n + 1));
            let m = if n > 0 { (s / n as f64) as f32 } else { 0.0 };
            Plane::new(p.w, p.h, p.v.iter().zip(&cv.v).map(|(v, c)| if *c >= 0.999 { *v } else { m }).collect())
        };
        let (aa, ean) = (bandpass(&la, s1, s2), bandpass(&lan, s1, s2));
        let (bb, ebn) = (bandpass(&fill(&lb), s1, s2), bandpass(&fill(&lbn), s1, s2));
        let tf = tile / f;
        (0..rows * cols)
            .into_par_iter()
            .map(|i| {
                let (x0, y0) = ((i % cols) * step / f, (i / cols) * step / f);
                if tf < 8 || x0 < search || y0 < search || x0 + tf + search > aa.w || y0 + tf + search > aa.h {
                    return None;
                }
                let all = (y0 - search..y0 + tf + search).all(|y| (x0 - search..x0 + tf + search).all(|x| cv.at(x, y) >= 0.999));
                if !all {
                    return None;
                }
                let pick = |p: &Plane, x0: usize, y0: usize, n: usize| -> Vec<f32> { (y0..y0 + n).flat_map(|y| (x0..x0 + n).map(move |x| p.at(x, y))).collect() };
                let ta = pick(&aa, x0, y0, tf);
                let tb = pick(&bb, x0, y0, tf);
                let var = |v: &[f32]| {
                    let m = v.iter().map(|&x| x as f64).sum::<f64>() / v.len() as f64;
                    v.iter().map(|&x| (x as f64 - m).powi(2)).sum::<f64>() / v.len() as f64
                };
                let diff = |p: &Plane, q: &Plane| -> Vec<f32> { (y0..y0 + tf).flat_map(|y| (x0..x0 + tf).map(move |x| q.at(x, y) - p.at(x, y))).collect() };
                let (va, vb) = (var(&ta), var(&tb));
                let (ea, eb) = (var(&diff(&aa, &ean)), var(&diff(&bb, &ebn)));
                let sa = (va - ea).max(0.0) / ea.max(1e-12);
                let sb = (vb - eb).max(0.0) / eb.max(1e-12);
                let ceiling = (sa / (1.0 + sa) * sb / (1.0 + sb)).sqrt();
                let r0 = ncc_surface(&ta, tf, &tb, 0);
                let win = pick(&bb, x0 - search, y0 - search, tf + 2 * search);
                let r = ncc_surface(&ta, tf, &win, search);
                let (peak, dx, dy, edge) = peak_parabolic(&r, search);
                Some(Sim { ncc0: r0[0] as f64, peak, dx: dx * f as f64, dy: dy * f as f64, edge, ceiling })
            })
            .collect()
    });
    let means = |p: &Plane| -> Vec<f64> {
        (0..rows * cols)
            .into_par_iter()
            .map(|i| {
                let (x0, y0) = ((i % cols) * step, (i / cols) * step);
                let (mut s, mut n) = (0.0f64, 0usize);
                for y in y0..y0 + tile {
                    for x in x0..x0 + tile {
                        if covered[y * w + x] {
                            s += p.at(x, y) as f64;
                            n += 1;
                        }
                    }
                }
                if n > 0 { s / n as f64 } else { f64::NAN }
            })
            .collect()
    };
    Maps { tile, step, cols, rows, sims, mean_a: means(a), mean_b: means(b) }
}

/// A's own sky/land edge width, 10–90 %, over the boundary points of its
/// sky standing more than 20 px above the median boundary row (the raised
/// outline; the flat far horizon is hazy and soft), working px
/// (`edge_width`): per point the luminance profile along the gradient,
/// `t ∈ [−12, 12]` px in quarter steps on a 1 px blur, the two plateaus the
/// medians beyond ±8 px; a point counts when its step is over 4 σ of the
/// blurred noise; the analysis blur is taken out in quadrature
/// (10–90 % of a Gaussian = 2.563 σ). At most 3000 points, evenly spaced.
pub(crate) fn edge_width(l: &Plane, sky: &[bool], noise: Noise) -> Vec<f64> {
    let (w, h) = (l.w, l.h);
    let bnd = super::img::sky_boundary(sky, w, h);
    let rows: Vec<f64> = (0..w)
        .step_by(8)
        .filter_map(|c| (0..h).find(|&r| bnd[r * w + c]).map(|r| r as f64))
        .collect();
    let hz = median(&rows);
    let pts: Vec<(usize, usize)> = (0..w * h)
        .filter(|&k| {
            let (x, y) = (k % w, k / w);
            bnd[k] && (y as f64) < hz - 20.0 && x >= 4 && y >= 4 && x + 4 < w && y + 4 < h
        })
        .map(|k| (k % w, k / w))
        .collect();
    let every = (pts.len() / 3000).max(1);
    let lb = l.blur(1.0);
    let lg = l.blur(2.0);
    let var = Plane::new(w, h, l.v.iter().map(|&v| noise.var(v)).collect()).blur(3.0);
    let ts: Vec<f64> = (0..=96).map(|i| -12.0 + 0.25 * i as f64).collect();
    let c = 48usize;
    pts.iter()
        .step_by(every)
        .filter_map(|&(x, y)| {
            let gx = (lg.at((x + 1).min(w - 1), y) - lg.at(x.saturating_sub(1), y)) as f64 * 0.5;
            let gy = (lg.at(x, (y + 1).min(h - 1)) - lg.at(x, y.saturating_sub(1))) as f64 * 0.5;
            let gn = gx.hypot(gy);
            if gn == 0.0 {
                return None;
            }
            let (dx, dy) = (gx / gn, gy / gn);
            let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
            let prof: Option<Vec<f64>> = ts.iter().map(|t| lb.sample(cx + t * dx, cy + t * dy).map(|v| v as f64)).collect();
            let prof = prof?;
            let lo = median(&prof[..=16]);
            let hi = median(&prof[80..]);
            let sd = (var.at(x, y).max(0.0) as f64).sqrt() / (2.0 * std::f64::consts::PI.sqrt());
            if hi - lo < 4.0 * sd || hi == lo {
                return None;
            }
            let fr: Vec<f64> = prof.iter().map(|p| (p - lo) / (hi - lo)).collect();
            let i10 = (0..=c).rev().find(|&i| fr[i] <= 0.1)?;
            let i90 = (c..fr.len()).find(|&i| fr[i] >= 0.9)?;
            let width = ts[i90] - ts[i10];
            Some((width * width - (2.563f64).powi(2)).max(0.0).sqrt())
        })
        .collect()
}

//! Borrow light and colour (contract Block 3, `r4_haze_relight.py`): the
//! placed area follows A's large-scale light and colour, in LINEAR light.
//!
//! On 8 px cells of the pixels that are B's wholly and lie in A's region of
//! the same kind ([`super::edge::a_region`]: read from A's own light, off
//! its rim; A's hot pixels out), for each candidate scale
//! s ∈ {64, 128, 256, 512, 1024, 2048 px, FLAT} the gain and A's own haze
//! light `a` are fitted jointly by alternating
//! `G = blur_s(N − a·h) / blur_s(B_d)` (normalised convolution weighted by
//! the cell counts) and `a` = the least-squares coefficient of `N − G·B_d` on
//! `h` (`h` the haze the dehaze removed; 0 without it). The scale is CHOSEN
//! by 5-fold cross-validation over 512 px blocks, the rms log error of the
//! predicted luminance on 64 px aggregates; FLAT (one ratio per channel) when
//! no scale beats it, or when the frame holds too few blocks to fold.
//!
//! `a` is not pinned by two frames: its range is [the FLAT joint fit, the
//! joint fit at s*], the middle is used and `G` is re-fitted with it. The
//! light A's noise carries into `G` is reported (the relative noise of the
//! blurred A at s*, from A's own noise measured on A).
//!
//! **A's own lights** (`r2_relight.py`, the list `r4_haze_relight.py` masks)
//! are left out of every cell: B relit by a first gain at 150 px is compared
//! with A, both blurred at 3 px, in the contract's luminance; a candidate
//! pixel is over B's relit level by 8 × the noise of that blur and over twice
//! it; its compact components (8–320 px) are lights when their peak
//! signal-to-noise exceeds twice the 90th percentile of all compact
//! candidates (the night's own lit patches form a continuum, lights are its
//! outliers); each is masked as a disc of twice `max(2, ⌊√(area/π)⌋ + 3)` px.
//! A's hot pixels (over their 5 × 5 median by 8 σ) are left out too.
//!
//! Luminance is the contract's `0.25·R + 0.5·G + 0.25·B` (of linear sRGB;
//! the prototype's was of camera RGB) wherever the prototype read one: the
//! held-out error, the noise carried, the light test. The prototype's
//! far-plain band (rows hz … hz + 150) was held out only so its own
//! acceptance number would be a prediction; it is that pair's check, not
//! part of the block.

use rayon::prelude::*;

use super::dehaze::{components, HazeField, CELL};
use super::types::{CvPoint, LightDetail, ScaleChoice};
use super::grain::{noise_model, NoiseModel};
use super::pixel::{apply_all, blur, cell_bilinear, enc, lin, lum121, luma, quantile, reach, seam_de, strips, unit, Outside, LUM121};
use super::types::{Frame, LightReport, Masks, PairFrames, Params, Refusal, Work};

/// The candidate scales, px (Gaussian σ); `None` is FLAT.
pub const SCALES: [Option<f32>; 7] = [Some(64.0), Some(128.0), Some(256.0), Some(512.0), Some(1024.0), Some(2048.0), None];
/// The held-out block, px.
const BLOCK: usize = 512;
/// The error aggregate, px.
const AGG: usize = 64;
const FOLDS: usize = 5;
/// The joint fit's alternations.
const ITERS: usize = 4;
/// A's hot pixel: over its 5 × 5 median by this many σ.
const HOT_SIGMA: f32 = 8.0;

/// The cell grid the fits run on.
struct Grid {
    cw: usize,
    ch: usize,
    cnt: Vec<f32>,
    n: Vec<[f32; 3]>,
    b: Vec<[f32; 3]>,
    h: Vec<f32>,
    var_l: Vec<f32>,
}

fn median5(a: &super::types::Frame, x: usize, y: usize, c: usize) -> f32 {
    let mut v = [0.0f32; 25];
    let mut i = 0;
    for dy in 0..5 {
        for dx in 0..5 {
            let (xx, yy) = ((x + dx).saturating_sub(2).min(a.w - 1), (y + dy).saturating_sub(2).min(a.h - 1));
            v[i] = lin(a.px[yy * a.w + xx])[c];
            i += 1;
        }
    }
    v.sort_unstable_by(|p, q| p.total_cmp(q));
    v[12]
}

fn grid(pair: &PairFrames, work: &Work, region: &[bool], haze: Option<&HazeField>, noise: &NoiseModel, lights: &[bool]) -> Grid {
    let (a, w, h) = (&pair.a, work.picture.w, work.picture.h);
    let (cw, ch) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let cells: Vec<(f32, [f32; 3], [f32; 3], f32)> = (0..cw * ch)
        .into_par_iter()
        .map(|q| {
            let (i, j) = (q % cw, q / cw);
            let (mut cnt, mut sn, mut sb) = (0.0f32, [0.0f32; 3], [0.0f32; 3]);
            for y in j * CELL..((j + 1) * CELL).min(h) {
                for x in i * CELL..((i + 1) * CELL).min(w) {
                    let k = y * w + x;
                    if work.placed.v[k] < 1.0 || !region[k] || lights.get(k).copied().unwrap_or(false) {
                        continue;
                    }
                    let na = lin(a.px[k]);
                    // Without a measured noise model nothing is called hot.
                    let hot = noise.measured() && (0..3).any(|c| {
                        let m = median5(a, x, y, c);
                        na[c] > m + HOT_SIGMA * noise.sigma(c, m)
                    });
                    if hot {
                        continue;
                    }
                    let nb = lin(work.picture.px[k]);
                    cnt += 1.0;
                    for c in 0..3 {
                        sn[c] += na[c];
                        sb[c] += nb[c];
                    }
                }
            }
            let mean = |s: [f32; 3]| if cnt > 0.0 { s.map(|v| v / cnt) } else { [0.0; 3] };
            let (nm, bm) = (mean(sn), mean(sb));
            // The luminance noise variance of the cell's mean of A.
            let var_l = if cnt > 0.0 { (0..3).map(|c| (LUM121[c] * noise.sigma(c, nm[c])).powi(2)).sum::<f32>() / cnt } else { 0.0 };
            (cnt, nm, bm, var_l)
        })
        .collect();
    let hcell = match haze {
        Some(f) if (f.cw, f.ch) == (cw, ch) => f.h.clone(),
        _ => vec![0.0; cw * ch],
    };
    Grid { cw, ch, cnt: cells.iter().map(|c| c.0).collect(), n: cells.iter().map(|c| c.1).collect(), b: cells.iter().map(|c| c.2).collect(), h: hcell, var_l: cells.iter().map(|c| c.3).collect() }
}

impl Grid {
    /// G for scale `sig` (cells; `None` FLAT) from `N − a·h` over the weights `m`.
    fn gain(&self, sig: Option<f32>, a: [f32; 3], m: &[f32]) -> Vec<[f32; 3]> {
        let nc = self.cnt.len();
        let wts: Vec<f32> = (0..nc).map(|q| m[q] * self.cnt[q]).collect();
        let nd = |q: usize, c: usize| self.n[q][c] - a[c] * self.h[q];
        let flat: [f32; 3] = std::array::from_fn(|c| {
            let (num, den) = (0..nc).fold((0.0f64, 0.0f64), |(p, s), q| (p + (nd(q, c) * wts[q]) as f64, s + (self.b[q][c] * wts[q]) as f64));
            if den > 0.0 { (num / den) as f32 } else { 1.0 }
        });
        let Some(s) = sig else { return vec![flat; nc] };
        let wm = blur(&wts, self.cw, self.ch, s);
        let wmax = wm.iter().copied().fold(0.0f32, f32::max);
        let per: Vec<Vec<f32>> = (0..3)
            .map(|c| {
                let num = blur(&(0..nc).map(|q| nd(q, c) * wts[q]).collect::<Vec<_>>(), self.cw, self.ch, s);
                let den = blur(&(0..nc).map(|q| self.b[q][c] * wts[q]).collect::<Vec<_>>(), self.cw, self.ch, s);
                (0..nc).map(|q| if wm[q] > 1e-3 * wmax { num[q] / den[q].max(1e-9) } else { flat[c] }).collect()
            })
            .collect();
        (0..nc).map(|q| [per[0][q], per[1][q], per[2][q]]).collect()
    }

    /// The joint fit of G and `a` at `sig` over the weights `m`, from `a0`.
    fn joint(&self, sig: Option<f32>, m: &[f32], a0: [f32; 3]) -> (Vec<[f32; 3]>, [f32; 3]) {
        let mut a = a0;
        let mut g = self.gain(sig, a, m);
        for _ in 0..ITERS {
            g = self.gain(sig, a, m);
            for (c, ac) in a.iter_mut().enumerate() {
                let (mut num, mut den) = (0.0f64, 0.0f64);
                for q in 0..self.cnt.len() {
                    if m[q] <= 0.0 {
                        continue;
                    }
                    let r = self.n[q][c] - g[q][c] * self.b[q][c];
                    num += (self.cnt[q] * self.h[q] * r) as f64;
                    den += (self.cnt[q] * self.h[q] * self.h[q]) as f64;
                }
                *ac = if den > 0.0 { (num / den).max(0.0) as f32 } else { 0.0 };
            }
        }
        (g, a)
    }

    /// The first `a`: per channel, the weighted least squares of
    /// `N = g·B_d + a·h`.
    fn regression(&self, m: &[f32]) -> [f32; 3] {
        std::array::from_fn(|c| {
            let (mut s11, mut s12, mut s22, mut t1, mut t2) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for (q, &mq) in m.iter().enumerate().take(self.cnt.len()) {
                if mq <= 0.0 {
                    continue;
                }
                let wq = self.cnt[q] as f64;
                let (x1, x2, y) = (self.b[q][c] as f64, self.h[q] as f64, self.n[q][c] as f64);
                s11 += wq * x1 * x1;
                s12 += wq * x1 * x2;
                s22 += wq * x2 * x2;
                t1 += wq * x1 * y;
                t2 += wq * x2 * y;
            }
            let det = s11 * s22 - s12 * s12;
            if det.abs() < 1e-300 { 0.0 } else { ((s11 * t2 - s12 * t1) / det).max(0.0) as f32 }
        })
    }
}

/// A deterministic permutation of `0..n` (Fisher–Yates on hashed draws).
fn permutation(n: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        let j = (unit(0, i as u64) * (i + 1) as f64) as usize;
        v.swap(i, j.min(i));
    }
    v
}

/// The blur the light test compares A and relit B at, px (the prototype's
/// 1.5 half-resolution px).
const LIGHT_SIGMA: f32 = 3.0;
/// The first gain's scale for the light test, px.
const LIGHT_GAIN_PX: f32 = 150.0;

/// A's own lights (module docs): the masked pixels and each light's centre
/// and area (px of A).
fn find_lights(pair: &PairFrames, work: &Work, noise: &NoiseModel, g0: &Grid, mq0: &[f32]) -> (Vec<bool>, Vec<[f32; 3]>) {
    let (a, w, h) = (&pair.a, work.picture.w, work.picture.h);
    let gain = g0.gain(Some(LIGHT_GAIN_PX / CELL as f32), [0.0; 3], mq0);
    let planes: [Vec<f32>; 3] = std::array::from_fn(|c| gain.iter().map(|v| v[c]).collect());
    let mut cand = vec![false; w * h];
    let mut snr = std::collections::HashMap::new();
    let norm = (4.0 * std::f32::consts::PI).sqrt() * LIGHT_SIGMA;
    for (lo, y0, y1, hi) in strips(h, 256, reach(LIGHT_SIGMA)) {
        if !work.placed.v[y0 * w..y1 * w].iter().any(|&p| p > 0.0) {
            continue;
        }
        let n = hi - lo;
        let relit: Vec<[f32; 3]> = (lo * w..hi * w)
            .map(|k| {
                let z = lin(work.picture.px[k]);
                std::array::from_fn(|c| z[c] * cell_bilinear(&planes[c], g0.cw, g0.ch, CELL as f32, k % w, k / w))
            })
            .collect();
        let ln = blur(&(lo * w..hi * w).map(|k| lum121(lin(a.px[k]))).collect::<Vec<_>>(), w, n, LIGHT_SIGMA);
        let lo_ = blur(&relit.iter().map(|&z| lum121(z)).collect::<Vec<_>>(), w, n, LIGHT_SIGMA);
        for y in y0..y1 {
            for x in 0..w {
                let k = y * w + x;
                if work.placed.v[k] <= 0.0 {
                    continue;
                }
                let i = (y - lo) * w + x;
                let z = relit[i];
                let sig = (0..3).map(|c| (LUM121[c] * noise.sigma(c, z[c])).powi(2)).sum::<f32>().sqrt() / norm;
                let excess = ln[i] - lo_[i];
                if sig > 0.0 && excess > 8.0 * sig && ln[i] > 2.0 * lo_[i].max(1.0 / 65535.0) {
                    cand[k] = true;
                    snr.insert(k, excess / sig);
                }
            }
        }
    }
    let compact: Vec<(f32, f32, usize, f32)> = components(&cand, w, h)
        .into_iter()
        .filter(|c| (8..=320).contains(&c.len()))
        .map(|c| {
            let (sx, sy) = c.iter().fold((0.0f64, 0.0f64), |(sx, sy), &k| (sx + (k % w) as f64, sy + (k / w) as f64));
            let peak = c.iter().map(|k| snr[k]).fold(0.0f32, f32::max);
            ((sx / c.len() as f64) as f32, (sy / c.len() as f64) as f32, c.len(), peak)
        })
        .collect();
    if compact.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let thr = 2.0 * quantile(&mut compact.iter().map(|c| c.3).collect::<Vec<_>>(), 0.9);
    let mut mask = vec![false; w * h];
    let mut centres = Vec::new();
    for &(cx, cy, area, _) in compact.iter().filter(|c| c.3 > thr) {
        centres.push([cx, cy, area as f32]);
        let r = 2.0 * ((area as f32 / std::f32::consts::PI).sqrt().floor() + 3.0).max(2.0);
        let ri = r.ceil() as i64;
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                let (x, y) = (cx.round() as i64 + dx, cy.round() as i64 + dy);
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && ((dx * dx + dy * dy) as f32) <= r * r {
                    mask[y as usize * w + x as usize] = true;
                }
            }
        }
    }
    (mask, centres)
}

/// A's own lights over `work`'s placed area (module docs), their centres
/// and areas in px of A: the list the light match leaves out, for the grain
/// match to leave out too (`r4_grain.py`, discs around the restored lights).
pub(super) fn own_lights(pair: &PairFrames, work: &Work, masks: &Masks, params: &Params) -> Result<Vec<[f32; 3]>, Refusal> {
    let (w, h) = (work.picture.w, work.picture.h);
    let region = super::edge::a_region(&pair.a, masks, params.area)?;
    let a = &pair.a;
    let rows_a = |lo: usize, hi: usize| a.px[lo * w..hi * w].iter().map(|&p| lin(p)).collect::<Vec<_>>();
    let noise = noise_model(w, h, &rows_a, &|k| region[k]);
    let g0 = grid(pair, work, &region, None, &noise, &[]);
    Ok(find_lights(pair, work, &noise, &g0, &usable(&g0)).1)
}

/// The ring around a light the background is read in, px wide.
const LIGHT_RING: f32 = 8.0;

/// A's own lights put back over B's placed pixels, as the prototype
/// restores them (`r4_composite.py`, `light_add`): each light's excess over
/// A's local background (the median of A in a ring `r … r + 8` px around it,
/// `r = √(area/π) + 2`), clipped at 0, added in LINEAR light inside a soft
/// disc `k = clip((r − d)/2 + ½, 0, 1)`, weighted by B's placement there (where
/// A is shown the light already is). Left out of the fit, a light on the
/// placed area would otherwise vanish with A's pixels.
fn restore_lights(a: &Frame, work: &mut Work, lights: &[[f32; 3]]) {
    let (w, h) = (a.w, a.h);
    for &[cx, cy, area] in lights {
        let r = (area / std::f32::consts::PI).sqrt() + 2.0;
        let span = (r + LIGHT_RING).ceil() as i64;
        let (x0, y0) = (cx.round() as i64, cy.round() as i64);
        let at = |dx: i64, dy: i64| -> Option<(usize, f32)> {
            let (x, y) = (x0 + dx, y0 + dy);
            (x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h).then(|| (y as usize * w + x as usize, ((dx * dx + dy * dy) as f32).sqrt()))
        };
        let mut ring: [Vec<f32>; 3] = Default::default();
        for dy in -span..=span {
            for dx in -span..=span {
                if let Some((k, d)) = at(dx, dy)
                    && d >= r
                    && d < r + LIGHT_RING
                {
                    for (c, v) in lin(a.px[k]).into_iter().enumerate() {
                        ring[c].push(v);
                    }
                }
            }
        }
        if ring[0].is_empty() {
            continue;
        }
        let bg: [f32; 3] = std::array::from_fn(|c| quantile(&mut ring[c], 0.5));
        for dy in -span..=span {
            for dx in -span..=span {
                let Some((k, d)) = at(dx, dy) else { continue };
                let kd = ((r - d) / 2.0 + 0.5).clamp(0.0, 1.0) * work.placed.v[k];
                if kd <= 0.0 {
                    continue;
                }
                let (za, zp) = (lin(a.px[k]), lin(work.picture.px[k]));
                work.picture.px[k] = enc(std::array::from_fn(|c| zp[c] + kd * (za[c] - bg[c]).max(0.0)));
            }
        }
    }
}

/// The cells a fit may use: B's wholly over more than half the cell, every
/// channel above 0.
fn usable(g: &Grid) -> Vec<f32> {
    let full = (CELL * CELL) as f32;
    (0..g.cnt.len()).map(|q| if g.cnt[q] > 0.5 * full && g.b[q].iter().all(|&v| v > 0.0) { 1.0 } else { 0.0 }).collect()
}

/// The light match on `work` in place, mixed over `outside`; `haze` the
/// dehaze's removed haze, if it ran. `mask_lights` is the block's own rule
/// (always on); a test turns it off to show what A's lights would do.
pub(super) fn match_light_in(pair: &PairFrames, outside: &Outside<'_>, work: &mut Work, masks: &Masks, params: &Params, haze: Option<&HazeField>, mask_lights: bool) -> Result<LightReport, Refusal> {
    let (w, h) = (work.picture.w, work.picture.h);
    super::replace::check_size(&pair.a, w, h)?;
    let region = super::edge::a_region(&pair.a, masks, params.area)?;
    let a = &pair.a;
    let rows_a = |lo: usize, hi: usize| a.px[lo * w..hi * w].iter().map(|&p| lin(p)).collect::<Vec<_>>();
    let noise = noise_model(w, h, &rows_a, &|k| region[k]);
    let g0 = grid(pair, work, &region, haze, &noise, &[]);
    let (lights, centres) = if mask_lights { find_lights(pair, work, &noise, &g0, &usable(&g0)) } else { (Vec::new(), Vec::new()) };
    let n_lights = centres.len();
    let g = if n_lights > 0 { grid(pair, work, &region, haze, &noise, &lights) } else { g0 };
    let nc = g.cnt.len();
    let mq = usable(&g);
    let full = (CELL * CELL) as f32;
    let a_fit = g.regression(&mq);
    // Folds over 512 px blocks.
    let bc = BLOCK / CELL;
    let nbx = g.cw / bc + 1;
    let bid: Vec<usize> = (0..nc).map(|q| (q / g.cw / bc) * nbx + (q % g.cw) / bc).collect();
    let perm = permutation(bid.iter().copied().max().unwrap_or(0) + 1);
    let fold: Vec<usize> = bid.iter().map(|&b| perm[b] % FOLDS).collect();
    let ac = AGG / CELL;
    let (aw, ah) = (g.cw / ac, g.ch / ac);
    let nl: Vec<f32> = g.n.iter().map(|&v| lum121(v)).collect();
    let mut cv = Vec::new();
    let mut feasible = aw > 0 && ah > 0;
    for &sc in &SCALES {
        if !feasible {
            break;
        }
        let sig = sc.map(|s| s / CELL as f32);
        let mut errs: Vec<f64> = Vec::new();
        for k in 0..FOLDS {
            let tr: Vec<f32> = (0..nc).map(|q| if fold[q] != k { mq[q] } else { 0.0 }).collect();
            let te: Vec<bool> = (0..nc).map(|q| mq[q] > 0.0 && fold[q] == k).collect();
            if !tr.iter().any(|&v| v > 0.0) {
                feasible = false;
                break;
            }
            let (gg, aa) = g.joint(sig, &tr, a_fit);
            let mut n_fold = 0;
            for j in 0..ah {
                for i in 0..aw {
                    let (mut pa, mut na, mut ca) = (0.0f64, 0.0f64, 0.0f64);
                    for jj in j * ac..(j + 1) * ac {
                        for ii in i * ac..(i + 1) * ac {
                            let q = jj * g.cw + ii;
                            if !te[q] {
                                continue;
                            }
                            let pred: [f32; 3] = std::array::from_fn(|c| gg[q][c] * g.b[q][c] + aa[c] * g.h[q]);
                            pa += (lum121(pred) * g.cnt[q]) as f64;
                            na += (nl[q] * g.cnt[q]) as f64;
                            ca += g.cnt[q] as f64;
                        }
                    }
                    if ca > 0.5 * (ac * ac) as f64 * full as f64 && pa > 0.0 && na > 0.0 {
                        errs.push((pa / na).ln().powi(2));
                        n_fold += 1;
                    }
                }
            }
            if n_fold == 0 {
                feasible = false;
                break;
            }
        }
        if feasible {
            cv.push(CvPoint { scale_px: sc, rms_log_err: (errs.iter().sum::<f64>() / errs.len() as f64).sqrt() as f32, n: errs.len() });
        }
    }
    let (scale_px, choice) = if feasible && cv.len() == SCALES.len() {
        let best = (0..cv.len()).min_by(|&i, &j| cv[i].rms_log_err.total_cmp(&cv[j].rms_log_err)).unwrap_or(cv.len() - 1);
        match cv[best].scale_px {
            Some(s) => (Some(s), ScaleChoice::Chosen),
            None => (None, ScaleChoice::FlatWon),
        }
    } else {
        cv.clear();
        (None, ScaleChoice::TooFewBlocks)
    };
    let sig = scale_px.map(|s| s / CELL as f32);
    let (_, a_star) = g.joint(sig, &mq, a_fit);
    let (_, a_flat) = g.joint(None, &mq, a_fit);
    let lo: [f32; 3] = std::array::from_fn(|c| a_flat[c].min(a_star[c]));
    let hi: [f32; 3] = std::array::from_fn(|c| a_flat[c].max(a_star[c]));
    let a_mid: [f32; 3] = std::array::from_fn(|c| 0.5 * (lo[c] + hi[c]));
    let gain = g.gain(sig, a_mid, &mq);
    // A's noise carried into G: relative noise of the gain's numerator.
    let wts: Vec<f32> = (0..nc).map(|q| mq[q] * g.cnt[q]).collect();
    let lnn: Vec<f32> = (0..nc).map(|q| lum121(std::array::from_fn(|c| g.n[q][c] - a_mid[c] * g.h[q]))).collect();
    let noise_carried = match sig {
        Some(s) => {
            let var: Vec<f32> = (0..nc).map(|q| wts[q] * g.cnt[q] * g.var_l[q]).collect();
            let vn = blur(&var, g.cw, g.ch, s / std::f32::consts::SQRT_2);
            let num = blur(&(0..nc).map(|q| wts[q] * lnn[q]).collect::<Vec<_>>(), g.cw, g.ch, s);
            let k = 1.0 / (4.0 * std::f32::consts::PI * s * s);
            let mut rel: Vec<f32> = (0..nc).filter(|&q| mq[q] > 0.0).map(|q| (vn[q] * k).max(0.0).sqrt() / num[q].max(1e-12)).collect();
            quantile(&mut rel, 0.5)
        }
        None => {
            let (v, s) = (0..nc).fold((0.0f64, 0.0f64), |(v, s), q| (v + (wts[q] * wts[q] * g.var_l[q]) as f64, s + (wts[q] * lnn[q]) as f64));
            if s > 0.0 { (v.sqrt() / s) as f32 } else { f32::NAN }
        }
    };
    // Report numbers over the fitted cells, then the gain applied.
    let (mut yb, mut ya) = (0.0f64, 0.0f64);
    let (mut gb, mut ga) = ([0.0f64; 3], [0.0f64; 3]);
    for q in 0..nc {
        if mq[q] <= 0.0 {
            continue;
        }
        let out: [f32; 3] = std::array::from_fn(|c| gain[q][c] * g.b[q][c] + a_mid[c] * g.h[q]);
        yb += (g.cnt[q] * luma(g.b[q])) as f64;
        ya += (g.cnt[q] * luma(out)) as f64;
        for c in 0..3 {
            gb[c] += (g.cnt[q] * g.b[q][c]) as f64;
            ga[c] += (g.cnt[q] * gain[q][c] * g.b[q][c]) as f64;
        }
    }
    let de_before = seam_de(&work.picture, &work.placed, &work.content_edge);
    let planes: [Vec<f32>; 3] = std::array::from_fn(|c| gain.iter().map(|v| v[c]).collect());
    let (cw, ch) = (g.cw, g.ch);
    // Applied in LINEAR light: z_B → G·z_B + a·h.
    apply_all(work, outside, |x, y| {
        let gx: [f32; 3] = std::array::from_fn(|c| cell_bilinear(&planes[c], cw, ch, CELL as f32, x, y));
        let hh = haze.map_or(0.0, |f| f.at(x, y));
        (gx, a_mid.map(|v| v * hh))
    });
    restore_lights(a, work, &centres);
    let de_after = seam_de(&work.picture, &work.placed, &work.content_edge);
    let detail = LightDetail { scale_px, choice, cv, haze_light_range: [lo, hi], haze_light_used: a_mid, noise_carried, lights: n_lights, light_px: lights.iter().filter(|&&v| v).count() };
    Ok(LightReport {
        area: params.area,
        ev: if yb > 0.0 && ya > 0.0 { (ya / yb).log2() as f32 } else { 0.0 },
        gain: std::array::from_fn(|c| if gb[c] > 0.0 { (ga[c] / gb[c]) as f32 } else { 1.0 }),
        de_before,
        de_after,
        detail,
    })
}

/// The placed area's light and colour moved to match A's
/// ([`match_light_in`] on a copy).
///
/// [`Params::dehaze`] says whether `work` was dehazed (by
/// [`super::dehaze`] with the same pair, masks and params). If it was, A's own
/// haze light is added back with the haze that was removed, which the block
/// re-estimates from B aligned on A ([`super::align`], whose refusal it
/// returns); if not, nothing was removed and the gain alone is fitted, as the
/// contract's model has it with `h = 0`.
pub fn match_light(pair: &PairFrames, work: &Work, masks: &Masks, params: &Params) -> Result<(Work, LightReport), Refusal> {
    super::replace::check_size(&pair.a, work.picture.w, work.picture.h)?;
    let haze = if params.dehaze {
        let (aligned, _) = super::align(pair, masks, params)?;
        super::dehaze::estimate(&pair.a, &aligned.b_on_a, &aligned.covered, masks, &work.placed.v, params.area == super::types::Area::Ground).0
    } else {
        None
    };
    let (outside, _, _) = super::edge::outside(&pair.a, masks, params)?;
    let mut out = work.clone();
    let report = match_light_in(pair, &outside, &mut out, masks, params, haze.as_ref(), true)?;
    Ok((out, report))
}

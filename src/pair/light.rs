//! Borrow light and colour (contract Block 3, `r4_haze_relight.py`): the
//! placed area follows A's large-scale light and colour, in LINEAR light.
//!
//! On 8 px cells of the pixels that are B's wholly and lie in A's region of
//! the same kind (A's hot pixels out), for each candidate scale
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
//! Departures: luminance is Rec. 709 of linear sRGB (the prototype weighed
//! camera RGB 1:2:1); the prototype's held-out far-plain test band is an
//! acceptance device of that pair and is not held out; lights are not
//! masked (the prototype's list of lights was a hand-made round-2 product).

use rayon::prelude::*;
use serde::Serialize;

use super::dehaze::{HazeField, CELL};
use super::grain::{noise_model, NoiseModel};
use super::pixel::{apply_all, blur, cell_bilinear, lin, luma, quantile, seam_de, unit, REC709};
use super::types::{LightReport, Masks, PairFrames, Params, Refusal, Work};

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

/// Why the scale is what it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleChoice {
    /// A scale won the cross-validation.
    Chosen,
    /// FLAT won: one ratio per channel.
    FlatWon,
    /// Too few 512 px blocks with data to fold five ways: one ratio per channel.
    TooFewBlocks,
}

/// One candidate's held-out error.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CvPoint {
    /// px; `None` = FLAT.
    pub scale_px: Option<f32>,
    pub rms_log_err: f32,
    pub n: usize,
}

/// What the light match chose and carried.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LightDetail {
    /// s*, px; `None` = FLAT.
    pub scale_px: Option<f32>,
    pub choice: ScaleChoice,
    pub cv: Vec<CvPoint>,
    /// A's own haze light, the range and the middle used (linear R, G, B).
    pub haze_light_range: [[f32; 3]; 2],
    pub haze_light_used: [f32; 3],
    /// A's noise carried into the gain: median relative luminance noise.
    pub noise_carried: f32,
}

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

fn grid(pair: &PairFrames, work: &Work, region: &[f32], haze: Option<&HazeField>, noise: &NoiseModel) -> Grid {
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
                    if work.placed.v[k] < 1.0 || region[k] < 0.999 {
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
            let var_l = if cnt > 0.0 { (0..3).map(|c| (REC709[c] * noise.sigma(c, nm[c])).powi(2)).sum::<f32>() / cnt } else { 0.0 };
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

/// The light match on `work` in place; `haze` the dehaze's removed haze, if
/// it ran.
pub(super) fn match_light_in(pair: &PairFrames, work: &mut Work, masks: &Masks, params: &Params, haze: Option<&HazeField>) -> Result<(LightReport, LightDetail), Refusal> {
    let (w, h) = (work.picture.w, work.picture.h);
    super::replace::check_size(&pair.a, w, h)?;
    let region = masks.get(params.area)?;
    let a = &pair.a;
    let rows_a = |lo: usize, hi: usize| a.px[lo * w..hi * w].iter().map(|&p| lin(p)).collect::<Vec<_>>();
    let noise = noise_model(w, h, &rows_a, &|k| region.v[k] >= 0.999);
    let g = grid(pair, work, &region.v, haze, &noise);
    let nc = g.cnt.len();
    let full = (CELL * CELL) as f32;
    let mq: Vec<f32> = (0..nc).map(|q| if g.cnt[q] > 0.5 * full && g.b[q].iter().all(|&v| v > 0.0) { 1.0 } else { 0.0 }).collect();
    let a_fit = g.regression(&mq);
    // Folds over 512 px blocks.
    let bc = BLOCK / CELL;
    let nbx = g.cw / bc + 1;
    let bid: Vec<usize> = (0..nc).map(|q| (q / g.cw / bc) * nbx + (q % g.cw) / bc).collect();
    let perm = permutation(bid.iter().copied().max().unwrap_or(0) + 1);
    let fold: Vec<usize> = bid.iter().map(|&b| perm[b] % FOLDS).collect();
    let ac = AGG / CELL;
    let (aw, ah) = (g.cw / ac, g.ch / ac);
    let nl: Vec<f32> = g.n.iter().map(|&v| luma(v)).collect();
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
                            pa += (luma(pred) * g.cnt[q]) as f64;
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
    let lnn: Vec<f32> = (0..nc).map(|q| luma(std::array::from_fn(|c| g.n[q][c] - a_mid[c] * g.h[q]))).collect();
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
    let de_before = seam_de(&work.picture, &work.placed);
    let planes: [Vec<f32>; 3] = std::array::from_fn(|c| gain.iter().map(|v| v[c]).collect());
    let (cw, ch) = (g.cw, g.ch);
    // Applied in LINEAR light: z_B → G·z_B + a·h.
    apply_all(work, a, |x, y| {
        let gx: [f32; 3] = std::array::from_fn(|c| cell_bilinear(&planes[c], cw, ch, CELL as f32, x, y));
        let hh = haze.map_or(0.0, |f| f.at(x, y));
        (gx, a_mid.map(|v| v * hh))
    });
    let de_after = seam_de(&work.picture, &work.placed);
    let report = LightReport {
        area: params.area,
        ev: if yb > 0.0 && ya > 0.0 { (ya / yb).log2() as f32 } else { 0.0 },
        gain: std::array::from_fn(|c| if gb[c] > 0.0 { (ga[c] / gb[c]) as f32 } else { 1.0 }),
        de_before,
        de_after,
    };
    let detail = LightDetail { scale_px, choice, cv, haze_light_range: [lo, hi], haze_light_used: a_mid, noise_carried };
    Ok((report, detail))
}

/// The placed area's light and colour moved to match A's ([`match_light_in`]
/// on a copy, with no haze term: alone, the block has no dehaze to read `h`
/// from).
pub fn match_light(pair: &PairFrames, work: &Work, masks: &Masks, params: &Params) -> Result<(Work, LightReport), Refusal> {
    let mut out = work.clone();
    let (report, _) = match_light_in(pair, &mut out, masks, params, None)?;
    Ok((out, report))
}

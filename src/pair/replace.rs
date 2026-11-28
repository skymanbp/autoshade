//! Region replace (contract Block 2, `r4_prep.py` / `r4_composite.py`): B's
//! pixels into A over the area, along the area's border.
//!
//! **Placement weight** `p` (1 = take B, 0 = keep A; the contract's opacity
//! is `a = 1 − p`):
//! * `all` — 1 wherever B covers A.
//! * `box` — a box has no content edge, so its border is a linear ramp
//!   [`Params::feather_px`] wide inside the box's edge.
//! * `sky`, `ground`, `subject` — a cut area: soft ONLY inside B's own
//!   measured edge. The 10–90 % width of B's edge is measured on profiles
//!   along the edge normal at the area's border (the prototype's
//!   `edge_width`); within `p90 / 2 + 0.5` px of the border, `p` is B's own
//!   linear mixing between its local levels on the two sides (41 × 41 box
//!   means); elsewhere it is the hard area. When B's edge cannot be measured
//!   (under [`MIN_PROFILES`] profiles), the half-width is `feather_px / 2`
//!   and the report says so.
//!
//! **Unmixing**: a B pixel on its own soft edge is `p·inside + (1 − p)·outside`;
//! the inside is solved for, `inside = (D − (1 − p)·outside_local) / p`, with
//! `outside_local` the normalised 8 px blur of B over `p = 0`, so no rim of
//! B's other side comes along. Where `p < 0.1` the division would amplify B's
//! noise over 10×, so the local inside level (normalised blur over `p = 1`)
//! is used instead.
//!
//! **Mix** in LINEAR light ([`lin`]): `z = (1 − p)·z_A + p·z_B`. Where `p = 0`
//! A's encoded value is kept byte for byte; where `p = 1` (and B was not
//! unmixed) B's encoded value is copied.

use rayon::prelude::*;
use serde::Serialize;

use super::pixel::{blur, enc, lin, luma, mad_sigma, near_other, quantile, seam_de, strips};
use super::regions::MIN_SHARE;
use super::types::{Aligned, Area, Frame, Masks, PairFrames, Params, Refusal, ReplaceReport, SoftMask, Work};

/// Edge profiles sampled, at most (the prototype's `nmax`).
const PROFILES: usize = 3000;
/// The fewest profiles a 90th percentile is read from: below ten samples it
/// is the largest one.
pub const MIN_PROFILES: usize = 10;
/// Where `p` is under this, the inside comes from the local level rather
/// than the division (the contract's `a > 0.9`).
const UNMIX_MIN: f32 = 0.1;
/// The unmixing blur, px.
const UNMIX_SIGMA: f32 = 8.0;
/// The local-level box, px (41 × 41).
const LEVEL_BOX: usize = 20;

/// How the placed area's border was made.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "border", rename_all = "snake_case")]
pub enum Border {
    /// The whole frame: no border.
    None,
    /// The box: a ramp `px` wide inside its edge.
    Feather { px: f32 },
    /// A cut area, soft inside B's measured edge: `half_width = p90 / 2 + 0.5`.
    Measured { half_width: f32, p90: f32, profiles: usize },
    /// A cut area whose edge on B could not be measured: `feather_px / 2`.
    Fallback { half_width: f32, profiles: usize },
}

/// The counts the contract asks of a replace, beside [`ReplaceReport`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReplaceDetail {
    pub border: Border,
    /// Pixels whose bytes differ from A where `p = 0`: the contract's
    /// refusal count, which must be 0.
    pub differ_outside: usize,
    /// Pixels with `0 < p < 1`, and those of them unmixed.
    pub soft_px: usize,
    pub unmixed_px: usize,
    /// Pixels with `p > 0`.
    pub placed_px: usize,
    /// The share of the area (its mask weight) that B does not cover.
    pub uncovered: f32,
}

/// Bilinear linear luminance of `b` at index-space point `(x, y)`.
fn lum_at(b: &Frame, x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as usize, y.floor() as usize);
    let (tx, ty) = (x - ix as f32, y - iy as f32);
    let l = |i: usize, j: usize| luma(lin(b.px[j.min(b.h - 1) * b.w + i.min(b.w - 1)]));
    let top = l(ix, iy) + (l(ix + 1, iy) - l(ix, iy)) * tx;
    let bottom = l(ix, iy + 1) + (l(ix + 1, iy + 1) - l(ix, iy + 1)) * tx;
    top + (bottom - top) * ty
}

/// B's luminance blurred at 2 px, at pixel `(x, y)` (a local 17 × 17 window).
fn lum_blur2(b: &Frame, x: usize, y: usize) -> f32 {
    let k: Vec<f32> = (-8..=8).map(|d: i32| (-0.5 * (d as f32 / 2.0).powi(2)).exp()).collect();
    let (mut s, mut ws) = (0.0, 0.0);
    for (j, kj) in k.iter().enumerate() {
        for (i, ki) in k.iter().enumerate() {
            let (xx, yy) = ((x + i).saturating_sub(8).min(b.w - 1), (y + j).saturating_sub(8).min(b.h - 1));
            s += kj * ki * luma(lin(b.px[yy * b.w + xx]));
            ws += kj * ki;
        }
    }
    s / ws
}

/// The pixel noise of B's luminance: 1.4826 MAD of `L − G3(L)` over each
/// side's covered pixels away from the border, the flatter side's (the
/// prototype read it on a flat sky band).
fn flat_noise(b: &Frame, covered: &[bool], hard: &[bool]) -> f32 {
    let (w, h) = (b.w, b.h);
    let (mut side_in, mut side_out) = (Vec::new(), Vec::new());
    for (lo, y0, y1, hi) in strips(h, 256, 12) {
        let l: Vec<f32> = b.px[lo * w..hi * w].iter().map(|&p| luma(lin(p))).collect();
        let g = blur(&l, w, hi - lo, 3.0);
        for y in y0..y1 {
            for x in (0..w).step_by(3) {
                let k = y * w + x;
                if covered[k] {
                    let v = l[(y - lo) * w + x] - g[(y - lo) * w + x];
                    if hard[k] { side_in.push(v) } else { side_out.push(v) }
                }
            }
        }
    }
    let a = if side_in.is_empty() { f32::INFINITY } else { mad_sigma(&mut side_in) };
    let b = if side_out.is_empty() { f32::INFINITY } else { mad_sigma(&mut side_out) };
    a.min(b)
}

/// The 10–90 % widths of B's edge at the hard area's border: profiles along
/// the normal of B's 2 px-blurred luminance gradient, ±16 px at 0.25 px,
/// plateaus the medians beyond 10 px on each side, only profiles with a
/// contrast over 4 × the pixel noise.
fn edge_widths(b: &Frame, covered: &[bool], hard: &[bool]) -> Vec<f32> {
    let (w, h) = (b.w, b.h);
    let mut border = Vec::new();
    for y in 20..h.saturating_sub(20) {
        for x in 20..w.saturating_sub(20) {
            let k = y * w + x;
            if hard[k] && covered[k] && (!hard[k - 1] || !hard[k + 1] || !hard[k - w] || !hard[k + w]) {
                border.push((x, y));
            }
        }
    }
    if border.is_empty() {
        return Vec::new();
    }
    let noise = flat_noise(b, covered, hard);
    let step = border.len().div_ceil(PROFILES).max(1);
    let t: Vec<f32> = (0..=128).map(|i| -16.0 + 0.25 * i as f32).collect();
    let centre = 64;
    border
        .par_iter()
        .step_by(step)
        .filter_map(|&(x, y)| {
            let gx = (lum_blur2(b, x + 1, y) - lum_blur2(b, x - 1, y)) * 0.5;
            let gy = (lum_blur2(b, x, y + 1) - lum_blur2(b, x, y - 1)) * 0.5;
            let gn = gx.hypot(gy);
            if gn == 0.0 {
                return None;
            }
            let (dx, dy) = (gx / gn, gy / gn);
            let pts: Vec<(f32, f32)> = t.iter().map(|&s| (x as f32 + s * dx, y as f32 + s * dy)).collect();
            if pts.iter().any(|&(px, py)| px < 0.0 || py < 0.0 || px > (w - 2) as f32 || py > (h - 2) as f32) {
                return None;
            }
            let prof: Vec<f32> = pts.iter().map(|&(px, py)| lum_at(b, px, py)).collect();
            let mut low: Vec<f32> = prof.iter().zip(&t).filter(|(_, s)| **s <= -10.0).map(|(v, _)| *v).collect();
            let mut high: Vec<f32> = prof.iter().zip(&t).filter(|(_, s)| **s >= 10.0).map(|(v, _)| *v).collect();
            let (lo, hi) = (quantile(&mut low, 0.5), quantile(&mut high, 0.5));
            if hi - lo < 4.0 * noise {
                return None;
            }
            let f: Vec<f32> = prof.iter().map(|v| (v - lo) / (hi - lo)).collect();
            let i10 = (0..=centre).rev().find(|&i| f[i] <= 0.1)?;
            let i90 = (centre..f.len()).find(|&i| f[i] >= 0.9)?;
            Some(t[i90] - t[i10])
        })
        .collect()
}

/// `p` of a cut area: the hard area, soft within `half` px of its border
/// where both sides' local levels exist (B's own mixing there).
fn cut_weight(b: &Frame, covered: &[bool], hard: &[bool], half: f32) -> Vec<f32> {
    let (w, h) = (b.w, b.h);
    let not_hard: Vec<bool> = hard.iter().map(|&v| !v).collect();
    let near_in = near_other(hard, w, h, half.max(1.0));
    let near_out = near_other(&not_hard, w, h, half.max(1.0));
    let near: Vec<bool> = near_in.iter().zip(&near_out).map(|(a, b)| *a || *b).collect();
    let mut p: Vec<f32> = (0..w * h).map(|k| if hard[k] && covered[k] { 1.0 } else { 0.0 }).collect();
    let r = LEVEL_BOX;
    for (lo, y0, y1, hi) in strips(h, 256, r) {
        if !near[y0 * w..y1 * w].iter().any(|&v| v) {
            continue;
        }
        let n = hi - lo;
        // Prefix sums (rows lo..hi) of luminance and counts on each side.
        let mut sums = vec![[0.0f64; 4]; (n + 1) * (w + 1)];
        for j in 0..n {
            let mut row = [0.0f64; 4];
            for x in 0..w {
                let k = (lo + j) * w + x;
                if covered[k] && !near[k] {
                    let l = luma(lin(b.px[k])) as f64;
                    if hard[k] { row[0] += l; row[1] += 1.0 } else { row[2] += l; row[3] += 1.0 }
                }
                for q in 0..4 {
                    sums[(j + 1) * (w + 1) + x + 1][q] = sums[j * (w + 1) + x + 1][q] + row[q];
                }
            }
        }
        let rows: Vec<(usize, Vec<(usize, f32)>)> = (y0..y1)
            .into_par_iter()
            .map(|y| {
                let mut out = Vec::new();
                for x in 0..w {
                    let k = y * w + x;
                    if !near[k] || !covered[k] {
                        continue;
                    }
                    let (ya, yb) = (y.saturating_sub(r) - lo, (y + r + 1).min(hi) - lo);
                    let (xa, xb) = (x.saturating_sub(r), (x + r + 1).min(w));
                    let box_sum = |q: usize| sums[yb * (w + 1) + xb][q] - sums[ya * (w + 1) + xb][q] - sums[yb * (w + 1) + xa][q] + sums[ya * (w + 1) + xa][q];
                    let full = ((2 * r + 1) * (2 * r + 1)) as f64;
                    let (din, dout) = (box_sum(1) / full, box_sum(3) / full);
                    if din <= 0.05 || dout <= 0.05 {
                        continue;
                    }
                    let (lin_, lout) = (box_sum(0) / box_sum(1), box_sum(2) / box_sum(3));
                    if (lin_ - lout).abs() <= 1e-12 {
                        continue;
                    }
                    let l = luma(lin(b.px[k])) as f64;
                    out.push((x, ((l - lout) / (lin_ - lout)).clamp(0.0, 1.0) as f32));
                }
                (y, out)
            })
            .collect();
        for (y, vals) in rows {
            for (x, v) in vals {
                p[y * w + x] = v;
            }
        }
    }
    p
}

/// `p` of a box: a ramp `feather` px wide inside the box's edges that have
/// A's pixels beyond them.
fn box_weight(mask: &SoftMask, covered: &[bool], feather: f32) -> Vec<f32> {
    let (w, h) = (mask.w, mask.h);
    let inside = |k: usize| mask.v[k] >= 0.5;
    let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0, usize::MAX, 0);
    for y in 0..h {
        for x in 0..w {
            if inside(y * w + x) {
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
        }
    }
    (0..w * h)
        .map(|k| {
            if !inside(k) || !covered[k] {
                return 0.0;
            }
            if feather <= 0.0 {
                return 1.0;
            }
            let (x, y) = (k % w, k / w);
            let mut d = f32::INFINITY;
            if x0 > 0 { d = d.min((x - x0 + 1) as f32) }
            if x1 + 1 < w { d = d.min((x1 - x + 1) as f32) }
            if y0 > 0 { d = d.min((y - y0 + 1) as f32) }
            if y1 + 1 < h { d = d.min((y1 - y + 1) as f32) }
            (d / feather).min(1.0)
        })
        .collect()
}

/// Solve B's soft-edge pixels for their inside, in LINEAR light, and mix them
/// over A: the picture's pixels with `0 < p < 1`. Returns how many were
/// unmixed.
fn unmix_soft(b: &Frame, a: &Frame, covered: &[bool], p: &[f32], picture: &mut Frame) -> usize {
    let (w, h) = (b.w, b.h);
    let halo = super::pixel::reach(UNMIX_SIGMA);
    let mut count = 0;
    for (lo, y0, y1, hi) in strips(h, 256, halo) {
        if !p[y0 * w..y1 * w].iter().any(|&v| v > 0.0 && v < 1.0) {
            continue;
        }
        let n = hi - lo;
        let side = |want_full: bool| -> ([Vec<f32>; 3], Vec<f32>) {
            let m: Vec<f32> = (lo * w..hi * w).map(|k| if covered[k] && (if want_full { p[k] >= 1.0 } else { p[k] <= 0.0 }) { 1.0 } else { 0.0 }).collect();
            let den = blur(&m, w, n, UNMIX_SIGMA);
            let num = std::array::from_fn(|c| {
                let v: Vec<f32> = (lo * w..hi * w).zip(&m).map(|(k, &mk)| lin(b.px[k])[c] * mk).collect();
                blur(&v, w, n, UNMIX_SIGMA)
            });
            (num, den)
        };
        let (in_num, in_den) = side(true);
        let (out_num, out_den) = side(false);
        for y in y0..y1 {
            for x in 0..w {
                let k = y * w + x;
                let pk = p[k];
                if !(pk > 0.0 && pk < 1.0) {
                    continue;
                }
                let i = (y - lo) * w + x;
                let d = lin(b.px[k]);
                let inside: [f32; 3] = std::array::from_fn(|c| {
                    if pk < UNMIX_MIN {
                        in_num[c][i] / in_den[i].max(1e-6)
                    } else {
                        (d[c] - (1.0 - pk) * out_num[c][i] / out_den[i].max(1e-6)) / pk
                    }
                });
                let za = lin(a.px[k]);
                picture.px[k] = enc(std::array::from_fn(|c| (1.0 - pk) * za[c] + pk * inside[c]));
                count += 1;
            }
        }
    }
    count
}

/// The size check every block makes: B on A and the masks at A's size.
pub(super) fn check_size(a: &Frame, w: usize, h: usize) -> Result<(), Refusal> {
    if (a.w, a.h) == (w, h) {
        Ok(())
    } else {
        Err(Refusal::Unreadable { photo: "A".to_string(), why: format!("a block was handed {w} × {h} pixels for a {} × {} photo", a.w, a.h) })
    }
}

/// [`replace`] with the contract's counts.
pub(super) fn replace_detail(pair: &PairFrames, aligned: &Aligned, masks: &Masks, params: &Params) -> Result<(Work, ReplaceReport, ReplaceDetail), Refusal> {
    let a = &pair.a;
    let b = &aligned.b_on_a;
    let (w, h) = (a.w, a.h);
    check_size(a, b.w, b.h)?;
    check_size(a, masks.w, masks.h)?;
    check_size(a, aligned.covered.len() / h.max(1), h)?;
    let mask = masks.get(params.area)?;
    let covered = &aligned.covered;
    let (mut p, border) = match params.area {
        Area::All => (covered.iter().map(|&c| if c { 1.0 } else { 0.0 }).collect(), Border::None),
        Area::Box => (box_weight(&mask, covered, params.feather_px), Border::Feather { px: params.feather_px }),
        Area::Sky | Area::Ground | Area::Subject => {
            let hard: Vec<bool> = mask.v.iter().map(|&v| v >= 0.5).collect();
            let mut widths = edge_widths(b, covered, &hard);
            let border = if widths.len() >= MIN_PROFILES {
                let p90 = quantile(&mut widths, 0.9);
                Border::Measured { half_width: (p90 / 2.0 + 0.5).max(1.0), p90, profiles: widths.len() }
            } else {
                Border::Fallback { half_width: params.feather_px / 2.0, profiles: widths.len() }
            };
            let half = match border {
                Border::Measured { half_width, .. } | Border::Fallback { half_width, .. } => half_width,
                _ => unreachable!("a cut area's border is measured or falls back"),
            };
            (cut_weight(b, covered, &hard, half), border)
        }
    };
    for (pk, &c) in p.iter_mut().zip(covered) {
        if !c {
            *pk = 0.0;
        }
    }
    let placed = SoftMask { w, h, v: p };
    let share = placed.share();
    if share < MIN_SHARE {
        let cov = covered.iter().filter(|&&c| c).count() as f32 / (w * h).max(1) as f32;
        return Err(Refusal::NoOverlap { share: cov });
    }
    let mut picture = a.clone();
    picture.px.par_iter_mut().enumerate().for_each(|(k, px)| {
        let pk = placed.v[k];
        if pk >= 1.0 {
            *px = b.px[k];
        } else if pk > 0.0 {
            let (za, zb) = (lin(a.px[k]), lin(b.px[k]));
            *px = enc(std::array::from_fn(|c| (1.0 - pk) * za[c] + pk * zb[c]));
        }
    });
    let unmixed_px = if matches!(border, Border::Measured { .. } | Border::Fallback { .. }) { unmix_soft(b, a, covered, &placed.v, &mut picture) } else { 0 };
    let differ_outside = (0..w * h).filter(|&k| placed.v[k] <= 0.0 && picture.px[k].map(f32::to_bits) != a.px[k].map(f32::to_bits)).count();
    let soft_px = placed.v.iter().filter(|&&v| v > 0.0 && v < 1.0).count();
    let placed_px = placed.v.iter().filter(|&&v| v > 0.0).count();
    let (mut mw, mut mu) = (0.0f64, 0.0f64);
    for (k, &m) in mask.v.iter().enumerate() {
        mw += m as f64;
        if !covered[k] {
            mu += m as f64;
        }
    }
    let uncovered = if mw > 0.0 { (mu / mw) as f32 } else { 0.0 };
    let seam = seam_de(&picture, &placed);
    let report = ReplaceReport { area: params.area, replaced_share: share, seam_de: seam };
    let detail = ReplaceDetail { border, differ_outside, soft_px, unmixed_px, placed_px, uncovered };
    Ok((Work { picture, placed }, report, detail))
}

/// A with aligned B's pixels in [`Params::area`] along the area's border
/// (module docs). Pixels where nothing of B was placed stay A's bytes.
pub fn replace(pair: &PairFrames, aligned: &Aligned, masks: &Masks, params: &Params) -> Result<(Work, ReplaceReport), Refusal> {
    replace_detail(pair, aligned, masks, params).map(|(w, r, _)| (w, r))
}

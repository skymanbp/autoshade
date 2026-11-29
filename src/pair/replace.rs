//! Region replace (contract Block 2, `r4_prep.py` / `r4_composite.py`): B's
//! pixels into A over the area, along the area's border.
//!
//! **Placement weight** `p` (1 = take B, 0 = keep A; the contract's opacity
//! is `a = 1 − p`):
//! * `all` — 1 wherever B covers A.
//! * `box` — a box has no content edge, so its border is a linear ramp
//!   [`Params::feather_px`] wide inside the box's edge.
//! * `sky`, `ground`, `subject` — a cut area: A's silhouette read from A's
//!   own light with the segmenter's mask as its guide
//!   ([`super::silhouette`]), B's own silhouette and opacity
//!   ([`super::edge`]), soft only within `p90 / 2 + 0.5` px of B's measured
//!   10–90 % edge width (`feather_px / 2` when fewer than
//!   [`super::edge::MIN_PROFILES`] profiles can be measured, which the
//!   detail says), mixed over A with the fill band.
//!
//! **The soft edge: unmixed, plain, or between — by expected error.** B's
//! pixel there is `D = p·I + (1 − p)·O`, its inside `I` and outside `O`;
//! the composite should be `T = (1 − p)·z_O + p·I` over the outside layer
//! `z_O`. With `p̂ = p + δ`, `Var δ = V(p)` ([`super::edge`]), and the local
//! levels `Ī`, `Ō` (8 px normalised blurs of B over `p = 1` and `p = 0`)
//! with texture `I = Ī + ε_I`, `O = Ō + ε_O`, per-channel variances summed
//! to `S_I`, `S_O`:
//! * the contract's UNMIXED estimate `U = (1 − p̂)·z_O + D − (1 − p̂)·Ō`
//!   (`p̂·inside` with `inside = (D − (1 − p̂)·Ō) / p̂`) has the error
//!   `U − T = −δ·(z_O − Ō) + (1 − p)·ε_O`; where `p̂ < 0.1` the contract takes
//!   the inside level instead, `U = (1 − p̂)·z_O + p̂·Ī`, error
//!   `−δ·(z_O − Ī) − p̂·ε_I`;
//! * the PLAIN mix `P = (1 − p̂)·z_O + p̂·D` has the error
//!   `P − T = −δ·(z_O − D) − p(1 − p)·(I − O)`: the foreign fraction of B's
//!   other side it lets through.
//!
//! The errors depend on the TRUE `p`, which the pixel does not give; the
//! block takes their expectation over `p` given `p̂`: the likelihood
//! `p̂ ~ N(p, V(p))` (the raw, unclamped ratio) times the prior of the true
//! mixing along this stretch of the border, estimated from the band's
//! readings within its 3 × 3 tiles of 64 px ([`super::edge`], nonparametric
//! maximum likelihood on a grid of 101 values). Plugging `p̂` in for `p`, or a uniform prior, fails exactly where
//! it matters: on a sharp edge across a textured ground most pixels of the
//! band are pure (`p` = 0 or 1) while texture moves `p̂` off them, and only
//! the border's own distribution of readings says so.
//! Taking the texture of the local levels' boxes as independent of the
//! pixel's own texture, each estimator's expected squared error is
//! `M_U = E[δ²]·|z_O − Ō|² + E[(1 − p)²]·S_O` (the `p̂ < 0.1` branch:
//! `E[δ²]·|z_O − Ī|² + p̂²·S_I`) and
//! `M_P = E[δ²]·|z_O − D|² + E[(p(1 − p))²]·(|Ī − Ō|² + S_I + S_O)`. The block
//! writes, per pixel, the estimator with the smaller expected error. It does
//! not blend the two: the variance-optimal blend needs their cross-moment,
//! and `δ` is read from the pixel's own luminance, the same texture as the
//! pixel's `ε` terms, so the independence that cross-moment would rest on
//! does not hold (measured: the blend came out worse than the plain mix on a
//! textured ground, the choice does not).
//!
//! **Where B ends inside the area** the layer's coverage edge is a border
//! like any other: `p` ramps from 0 at the edge to 1 over the area's border
//! width (`p90 + 1` of a cut area's measured edge, the box's feather, the
//! feather for the whole frame) inside B's pixels, so the area's own edges
//! and the edge of what B (and its fill photos) reach read alike. No content
//! edge runs along it to unmix; what B does not reach keeps A's pixels and
//! is said ([`ReplaceDetail::uncovered`]).
//!
//! **Mix** in LINEAR light ([`lin`]). Where `p = 0` outside the fill band A's
//! encoded value is kept byte for byte; where `p = 1` B's encoded value is
//! copied.

use std::collections::HashMap;

use rayon::prelude::*;

use super::types::{Border, ReplaceDetail};
use super::edge::{cut_weight, edge_widths, fill_layer, is_cut, Priors, Reading, GRID, MIN_PROFILES, PRIOR_TILE};
use super::pixel::{blur, enc, lin, quantile, reach, seam_de, strips, Outside};
use super::regions::MIN_SHARE;
use super::types::{Aligned, Area, Frame, Masks, PairFrames, Params, Refusal, ReplaceReport, SoftMask, Work};

/// Where `p̂` is under this, the inside comes from the local level rather
/// than the division (the contract's `a > 0.9`).
const UNMIX_MIN: f32 = 0.1;
/// The unmixing blur, px.
const UNMIX_SIGMA: f32 = 8.0;

/// Which estimate the soft edge writes. Only [`Unmix::Choose`] is the block;
/// the other two let a test compare it with each pure estimator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) enum Unmix {
    Choose,
    Unmixed,
    Plain,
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

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The moments of the true `p` given the reading `r` and the border's
/// `prior` (module docs), about the clamped `ph` the picture uses:
/// `E[(p̂ − p)²]`, `E[(1 − p)²]`, `E[(p(1 − p))²]`.
fn posterior(ph: f32, r: &Reading, prior: &[f64]) -> [f32; 3] {
    let mut acc = [0.0f64; 4];
    for (j, &pj) in prior.iter().enumerate() {
        let p = j as f64 / GRID as f64;
        let wt = pj * r.likelihood(p);
        let q = p * (1.0 - p);
        for (a, v) in acc.iter_mut().zip([(ph as f64 - p).powi(2), (1.0 - p).powi(2), q * q]) {
            *a += wt * v;
        }
        acc[3] += wt;
    }
    if acc[3] <= 0.0 {
        return plugged(ph);
    }
    std::array::from_fn(|i| (acc[i] / acc[3]) as f32)
}

/// The same moments with `p̂` taken for `p`: where no reading exists.
fn plugged(ph: f32) -> [f32; 3] {
    [0.0, (1.0 - ph).powi(2), (ph * (1.0 - ph)).powi(2)]
}

/// The weight on the unmixed estimate at one soft pixel, 1 or 0: whichever
/// estimator has the smaller expected error (module docs).
fn choose(p: f32, post: [f32; 3], zo: [f32; 3], d: [f32; 3], ib: [f32; 3], ob: [f32; 3], (s_in, s_out): (f32, f32)) -> f32 {
    let [d2, q1, q2] = post;
    let (a, ex_u) = if p >= UNMIX_MIN { (sub(zo, ob), q1 * s_out) } else { (sub(zo, ib), p * p * s_in) };
    let b = sub(zo, d);
    let f = sub(ib, ob);
    let mu = d2 * dot(a, a) + ex_u;
    let mp = d2 * dot(b, b) + q2 * (dot(f, f) + s_in + s_out);
    if mu <= mp { 1.0 } else { 0.0 }
}

/// Write B's soft-edge pixels (`0 < p < 1`) over the outside layer, by
/// `rule`, in LINEAR light. Returns the sum of the unmixing weights and how
/// many were at least one half.
fn soft_edge(b: &Frame, outside: &Outside<'_>, covered: &[bool], p: &[f32], (readings, priors): (&HashMap<usize, Reading>, &Priors), picture: &mut Frame, rule: Unmix) -> (f64, usize) {
    let (w, h) = (b.w, b.h);
    let (mut wsum, mut half) = (0.0f64, 0usize);
    for (lo, y0, y1, hi) in strips(h, 256, reach(UNMIX_SIGMA)) {
        if !p[y0 * w..y1 * w].iter().any(|&v| v > 0.0 && v < 1.0) {
            continue;
        }
        let n = hi - lo;
        // One side's normalised blur: per channel the mean and the second
        // moment, over B's pixels wholly on that side.
        let side = |inside: bool| -> ([Vec<f32>; 3], [Vec<f32>; 3], Vec<f32>) {
            let m: Vec<f32> = (lo * w..hi * w).map(|k| if covered[k] && (if inside { p[k] >= 1.0 } else { p[k] <= 0.0 }) { 1.0 } else { 0.0 }).collect();
            let den = blur(&m, w, n, UNMIX_SIGMA);
            let moment = |pow: i32| -> [Vec<f32>; 3] {
                std::array::from_fn(|c| {
                    let v: Vec<f32> = (lo * w..hi * w).zip(&m).map(|(k, &mk)| lin(b.px[k])[c].powi(pow) * mk).collect();
                    blur(&v, w, n, UNMIX_SIGMA)
                })
            };
            (moment(1), moment(2), den)
        };
        let (in1, in2, in_den) = side(true);
        let (out1, out2, out_den) = side(false);
        for y in y0..y1 {
            for x in 0..w {
                let k = y * w + x;
                let pk = p[k];
                if !(pk > 0.0 && pk < 1.0) {
                    continue;
                }
                let i = (y - lo) * w + x;
                let mean = |m1: &[Vec<f32>; 3], den: &[f32]| -> [f32; 3] { std::array::from_fn(|c| m1[c][i] / den[i].max(1e-6)) };
                let (ib, ob) = (mean(&in1, &in_den), mean(&out1, &out_den));
                let spread = |m2: &[Vec<f32>; 3], den: &[f32], mu: [f32; 3]| (0..3).map(|c| (m2[c][i] / den[i].max(1e-6) - mu[c] * mu[c]).max(0.0)).sum::<f32>();
                let (s_in, s_out) = (spread(&in2, &in_den, ib), spread(&out2, &out_den, ob));
                let d = lin(b.px[k]);
                let zo = lin(outside.at(k));
                let plain: [f32; 3] = std::array::from_fn(|c| (1.0 - pk) * zo[c] + pk * d[c]);
                let unmixed: [f32; 3] = std::array::from_fn(|c| if pk >= UNMIX_MIN { (1.0 - pk) * zo[c] + d[c] - (1.0 - pk) * ob[c] } else { (1.0 - pk) * zo[c] + pk * ib[c] });
                let wt = match rule {
                    Unmix::Choose => {
                        let post = match readings.get(&k) {
                            Some(r) => match priors.get(&(x / PRIOR_TILE, y / PRIOR_TILE)) {
                                Some(prior) => posterior(pk, r, prior),
                                None => plugged(pk),
                            },
                            None => plugged(pk),
                        };
                        choose(pk, post, zo, d, ib, ob, (s_in, s_out))
                    },
                    Unmix::Unmixed => 1.0,
                    Unmix::Plain => 0.0,
                };
                picture.px[k] = enc(std::array::from_fn(|c| plain[c] + wt * (unmixed[c] - plain[c])));
                wsum += wt as f64;
                if wt >= 0.5 {
                    half += 1;
                }
            }
        }
    }
    (wsum, half)
}

/// A replace's picture, report (its counts in the detail), and the fill
/// band's layer (encoded pixels by index).
pub(super) type Replaced = (Work, ReplaceReport, HashMap<usize, [f32; 3]>);

/// The covered pixels within `width` px of an uncovered one, with
/// `distance / width` (module docs, where B ends): the ramp's factor.
fn coverage_ramp(covered: &[bool], w: usize, h: usize, width: f32) -> Vec<(usize, f32)> {
    let r = width.ceil().max(1.0) as i64;
    let mut best: std::collections::HashMap<usize, f32> = std::collections::HashMap::new();
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let k = y as usize * w + x as usize;
            if covered[k] {
                continue;
            }
            let touches = [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| {
                let (nx, ny) = (x + dx, y + dy);
                nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64 && covered[ny as usize * w + nx as usize]
            });
            if !touches {
                continue;
            }
            for dy in -r..=r {
                for dx in -r..=r {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let q = ny as usize * w + nx as usize;
                    let d = ((dx * dx + dy * dy) as f32).sqrt();
                    if covered[q] && d < width {
                        let e = best.entry(q).or_insert(f32::INFINITY);
                        *e = e.min(d);
                    }
                }
            }
        }
    }
    best.into_iter().map(|(k, d)| (k, d / width)).collect()
}

/// The size check every block makes: B on A and the masks at A's size.
pub(super) fn check_size(a: &Frame, w: usize, h: usize) -> Result<(), Refusal> {
    if (a.w, a.h) == (w, h) {
        Ok(())
    } else {
        Err(Refusal::Unreadable { photo: "A".to_string(), why: format!("a block was handed {w} × {h} pixels for a {} × {} photo", a.w, a.h) })
    }
}

/// [`replace`] with the contract's counts and the fill band's layer, the
/// soft edge written by `rule`.
pub(super) fn replace_with(pair: &PairFrames, aligned: &Aligned, masks: &Masks, params: &Params, rule: Unmix) -> Result<Replaced, Refusal> {
    let a = &pair.a;
    let b = &aligned.b_on_a;
    let (w, h) = (a.w, a.h);
    check_size(a, b.w, b.h)?;
    check_size(a, masks.w, masks.h)?;
    if aligned.covered.len() != w * h {
        return Err(Refusal::Unreadable { photo: "B".to_string(), why: "the alignment's coverage is not A's size".to_string() });
    }
    let mask = masks.get(params.area)?;
    let covered = &aligned.covered;
    let mut readings = HashMap::new();
    let mut priors = HashMap::new();
    let mut moved = 0;
    let mut contour = None;
    let mut content_edge = Vec::new();
    let (p, border, fill, margin) = match params.area {
        Area::All => (covered.iter().map(|&c| if c { 1.0 } else { 0.0 }).collect::<Vec<f32>>(), Border::None, HashMap::new(), None),
        Area::Box => (box_weight(&mask, covered, params.feather_px), Border::Feather { px: params.feather_px }, HashMap::new(), None),
        Area::Sky | Area::Ground | Area::Subject => {
            let hard = super::silhouette::silhouette(a, &mask.v);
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
            let far = match params.area {
                Area::Ground => Some((a, true)),
                Area::Sky => Some((a, false)),
                _ => None,
            };
            let wt = cut_weight(b, covered, &hard, half, far);
            readings = wt.readings;
            priors = wt.priors;
            moved = wt.moved;
            contour = super::silhouette::contour_raised(&hard, &wt.sil, covered, w, h);
            // B's border can sit up to the re-read box from A's, plus its soft
            // half-width and the seam's 3 px rings.
            content_edge = super::edge::either_side_near(&hard, w, h, super::edge::LEVEL_BOX as f32 + half + 3.0);
            let (fill, margin) = fill_layer(a, &hard);
            (wt.p, border, fill, margin)
        }
    };
    let width = match border {
        Border::Measured { half_width, .. } | Border::Fallback { half_width, .. } => 2.0 * half_width,
        Border::Feather { px } => px,
        Border::None => params.feather_px,
    };
    let mut p = p;
    for (k, r) in coverage_ramp(covered, w, h, width) {
        p[k] *= r;
    }
    let placed = SoftMask { w, h, v: p };
    let share = placed.share();
    if share < MIN_SHARE {
        let cov = covered.iter().filter(|&&c| c).count() as f32 / (w * h).max(1) as f32;
        return Err(Refusal::NoOverlap { share: cov });
    }
    let outside = Outside { a, fill };
    let in_fill = |k: usize| covered[k] && placed.v[k] < 1.0 && outside.fill.contains_key(&k);
    let mut picture = a.clone();
    picture.px.par_iter_mut().enumerate().for_each(|(k, px)| {
        let pk = placed.v[k];
        if pk >= 1.0 {
            *px = b.px[k];
        } else if pk > 0.0 {
            let (zo, zb) = (lin(outside.at(k)), lin(b.px[k]));
            *px = enc(std::array::from_fn(|c| (1.0 - pk) * zo[c] + pk * zb[c]));
        } else if covered[k] && outside.fill.contains_key(&k) {
            *px = outside.at(k);
        }
    });
    let soft_px = placed.v.iter().filter(|&&v| v > 0.0 && v < 1.0).count();
    let (wsum, unmixed_px) = if is_cut(params.area) { soft_edge(b, &outside, covered, &placed.v, (&readings, &priors), &mut picture, rule) } else { (0.0, 0) };
    let fill_px = (0..w * h).filter(|&k| in_fill(k)).count();
    let differ_outside = (0..w * h).filter(|&k| placed.v[k] <= 0.0 && !in_fill(k) && picture.px[k].map(f32::to_bits) != a.px[k].map(f32::to_bits)).count();
    let placed_px = placed.v.iter().filter(|&&v| v > 0.0).count();
    let (mut mw, mut mu) = (0.0f64, 0.0f64);
    for (k, &m) in mask.v.iter().enumerate() {
        mw += m as f64;
        if !covered[k] {
            mu += m as f64;
        }
    }
    let uncovered = if mw > 0.0 { (mu / mw) as f32 } else { 0.0 };
    let seam = seam_de(&picture, &placed, &content_edge);
    let detail = ReplaceDetail {
        border,
        differ_outside,
        soft_px,
        unmixed_share: if soft_px > 0 { (wsum / soft_px as f64) as f32 } else { 0.0 },
        unmixed_px,
        placed_px,
        fill_px,
        safe_margin: margin,
        silhouette_moved_px: moved,
        contour_raised: contour,
        uncovered,
    };
    let report = ReplaceReport { area: params.area, replaced_share: share, seam_de: seam, detail };
    Ok((Work { picture, placed, content_edge }, report, outside.fill))
}

/// [`replace`] with the contract's counts and the fill band's layer.
pub(super) fn replace_detail(pair: &PairFrames, aligned: &Aligned, masks: &Masks, params: &Params) -> Result<Replaced, Refusal> {
    replace_with(pair, aligned, masks, params, Unmix::Choose)
}

/// A with aligned B's pixels in [`Params::area`] along the area's border
/// (module docs). Pixels outside the region — nothing of B placed, and not
/// in the fill band — stay A's bytes.
pub fn replace(pair: &PairFrames, aligned: &Aligned, masks: &Masks, params: &Params) -> Result<(Work, ReplaceReport), Refusal> {
    replace_detail(pair, aligned, masks, params).map(|(w, r, _)| (w, r))
}

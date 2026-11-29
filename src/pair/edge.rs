//! A cut area's border (`r4_prep.py`): the 10–90 % width of an edge, B's
//! own silhouette near A's border, B's opacity on its soft edge with the
//! uncertainty of that opacity, and the fill band.
//!
//! Everything is read from the contract's luminance [`lum121`] of LINEAR
//! light.
//!
//! **B's silhouette.** The block cuts nothing on B, so B's silhouette starts
//! as A's (read from A's own light, [`super::silhouette`]) and is re-read
//! from B itself wherever both sides' local levels exist: within
//! [`LEVEL_BOX`] px of A's border, a pixel is on the area's side when B's
//! opacity, on B's luminance blurred at 0.7 px, is at least one half, and
//! the other side keeps only what connects to its core (the prototype's
//! dusk silhouette).
//!
//! **Opacity.** `p̂ = (L − L_out) / (L_in − L_out)` from 41 × 41 box means of
//! each side of B's own final silhouette, away from its soft band (the
//! script's alpha), clamped to 0..=1, soft only within B's measured edge
//! half-width of that silhouette. Each side's
//! local texture spread `σ²_in`, `σ²_out` (the same boxes' variance of `L`)
//! perturbs `L = p·L_in + (1 − p)·L_out` by `p·ε_in + (1 − p)·ε_out`, so
//! `p̂ − p` has the variance `V(p) = p²·v_in + (1 − p)²·v_out`,
//! `v = σ² / (L_in − L_out)²`, and the band's readings together give the
//! distribution of the true mixing along the border (an empirical-Bayes
//! prior) — what the replace weighs its two estimators with.
//!
//! **Fill band** (contract Block 2, step 3, "A's sky reflected inward about
//! the nearest safe-sky pixel"): A's other side is trusted only beyond a safe
//! margin, `ceil(p90)` of A's own 10–90 % edge width; A's own edge pixels
//! carry some of A's area. Wherever B's pixel is not wholly B's area and A is
//! not safely its other side — A's soft edge, and where B's silhouette lies
//! inside A's — the layer B is mixed over is A's other side reflected inward:
//! pixel `x` takes A at `2q − x`, `q` its nearest safe pixel (at `q` itself
//! when the reflection is not safe). Without it, A's own edge, rock and all,
//! would show as a rim wherever B's silhouette lies inside A's.

use std::collections::HashMap;

use rayon::prelude::*;

use super::pixel::{blur, lin, lum121, mad_sigma, near_other, quantile, strips, Outside};
use super::types::{Area, Frame, Masks, Params, Refusal, SoftMask};

/// Edge profiles sampled, at most (the prototype's `nmax`).
const PROFILES: usize = 3000;
/// The fewest profiles a 90th percentile is read from: below ten samples it
/// is the largest one.
pub const MIN_PROFILES: usize = 10;
/// The local-level box's half-size, px (41 × 41): also how far from A's
/// border B's silhouette can be read, as both levels exist only there.
pub(super) const LEVEL_BOX: usize = 20;
/// The widest soft half-width a profile can give: `p90 ≤ 32` px (profiles
/// span ±16 px), so `p90 / 2 + 0.5 ≤ 16.5`.
const MAX_HALF: usize = 17;

/// Bilinear luminance of `f` at index-space point `(x, y)`.
fn lum_at(f: &Frame, x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as usize, y.floor() as usize);
    let (tx, ty) = (x - ix as f32, y - iy as f32);
    let l = |i: usize, j: usize| lum121(lin(f.px[j.min(f.h - 1) * f.w + i.min(f.w - 1)]));
    let top = l(ix, iy) + (l(ix + 1, iy) - l(ix, iy)) * tx;
    let bottom = l(ix, iy + 1) + (l(ix + 1, iy + 1) - l(ix, iy + 1)) * tx;
    top + (bottom - top) * ty
}

/// `f`'s luminance blurred at 2 px, at pixel `(x, y)` (a local 17 × 17 window).
fn lum_blur2(f: &Frame, x: usize, y: usize) -> f32 {
    let k: Vec<f32> = (-8..=8).map(|d: i32| (-0.5 * (d as f32 / 2.0).powi(2)).exp()).collect();
    let (mut s, mut ws) = (0.0, 0.0);
    for (j, kj) in k.iter().enumerate() {
        for (i, ki) in k.iter().enumerate() {
            let (xx, yy) = ((x + i).saturating_sub(8).min(f.w - 1), (y + j).saturating_sub(8).min(f.h - 1));
            s += kj * ki * lum121(lin(f.px[yy * f.w + xx]));
            ws += kj * ki;
        }
    }
    s / ws
}

/// The pixel noise of `f`'s luminance: 1.4826 MAD of `L − G3(L)` over each
/// side's valid pixels, the flatter side's (the prototype read it on a flat
/// sky band).
fn flat_noise(f: &Frame, valid: &[bool], hard: &[bool]) -> f32 {
    let w = f.w;
    let (mut side_in, mut side_out) = (Vec::new(), Vec::new());
    for (lo, y0, y1, hi) in strips(f.h, 256, 12) {
        let l: Vec<f32> = f.px[lo * w..hi * w].iter().map(|&p| lum121(lin(p))).collect();
        let g = blur(&l, w, hi - lo, 3.0);
        for y in y0..y1 {
            for x in (0..w).step_by(3) {
                let k = y * w + x;
                if valid[k] {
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

/// The 10–90 % widths of `f`'s edge at the border of `hard`: profiles along
/// the normal of the 2 px-blurred luminance gradient, ±16 px at 0.25 px,
/// plateaus the medians beyond 10 px on each side, only profiles with a
/// contrast over 4 × the pixel noise — and of those, the third with the
/// highest contrast to noise. A soft edge's width is the optics' blur, so
/// it is measured on edges that are real edges: the prototype takes the
/// buttes' outlines only (`r4_prep.py`, above the horizon less 40 px),
/// that photo's layout; a broad hazy horizon, low in contrast, would widen
/// it (11 px at p90 on the night pair against the script's 8).
pub(super) fn edge_widths(f: &Frame, valid: &[bool], hard: &[bool]) -> Vec<f32> {
    let (w, h) = (f.w, f.h);
    let mut border = Vec::new();
    for y in 20..h.saturating_sub(20) {
        for x in 20..w.saturating_sub(20) {
            let k = y * w + x;
            if hard[k] && valid[k] && (!hard[k - 1] || !hard[k + 1] || !hard[k - w] || !hard[k + w]) {
                border.push((x, y));
            }
        }
    }
    if border.is_empty() {
        return Vec::new();
    }
    let noise = flat_noise(f, valid, hard);
    let step = border.len().div_ceil(PROFILES).max(1);
    let t: Vec<f32> = (0..=128).map(|i| -16.0 + 0.25 * i as f32).collect();
    let centre = 64;
    let measured: Vec<(f32, f32)> = border
        .par_iter()
        .step_by(step)
        .filter_map(|&(x, y)| {
            let gx = (lum_blur2(f, x + 1, y) - lum_blur2(f, x - 1, y)) * 0.5;
            let gy = (lum_blur2(f, x, y + 1) - lum_blur2(f, x, y - 1)) * 0.5;
            let gn = gx.hypot(gy);
            if gn == 0.0 {
                return None;
            }
            let (dx, dy) = (gx / gn, gy / gn);
            let pts: Vec<(f32, f32)> = t.iter().map(|&s| (x as f32 + s * dx, y as f32 + s * dy)).collect();
            if pts.iter().any(|&(px, py)| px < 0.0 || py < 0.0 || px > (w - 2) as f32 || py > (h - 2) as f32) {
                return None;
            }
            let prof: Vec<f32> = pts.iter().map(|&(px, py)| lum_at(f, px, py)).collect();
            let mut low: Vec<f32> = prof.iter().zip(&t).filter(|(_, s)| **s <= -10.0).map(|(v, _)| *v).collect();
            let mut high: Vec<f32> = prof.iter().zip(&t).filter(|(_, s)| **s >= 10.0).map(|(v, _)| *v).collect();
            let (lo, hi) = (quantile(&mut low, 0.5), quantile(&mut high, 0.5));
            if hi - lo < 4.0 * noise {
                return None;
            }
            let fr: Vec<f32> = prof.iter().map(|v| (v - lo) / (hi - lo)).collect();
            let i10 = (0..=centre).rev().find(|&i| fr[i] <= 0.1)?;
            let i90 = (centre..fr.len()).find(|&i| fr[i] >= 0.9)?;
            Some((t[i90] - t[i10], (hi - lo) / noise.max(f32::MIN_POSITIVE)))
        })
        .collect();
    top_third(measured)
}

/// The widths of the third of `(width, contrast to noise)` profiles with the
/// highest contrast to noise.
fn top_third(mut v: Vec<(f32, f32)>) -> Vec<f32> {
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    let keep = v.len().div_ceil(3);
    v.into_iter().take(keep).map(|p| p.0).collect()
}

/// B's opacity where both local levels exist: `p̂` (clamped) and its raw
/// ratio, each side's luminance variance and the contrast `L_in − L_out`.
#[derive(Clone, Copy)]
struct Est {
    p: f32,
    raw: f32,
    var_in: f32,
    var_out: f32,
    contrast: f32,
}

/// One reading of B's opacity: the raw ratio `p̂` and each side's texture
/// over the squared contrast, so `p̂ ~ N(p, p²·v_in + (1 − p)²·v_out)`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reading {
    pub raw: f32,
    pub v_in: f32,
    pub v_out: f32,
}

impl Reading {
    /// The likelihood of this reading if the true mixing is `p`.
    pub fn likelihood(&self, p: f64) -> f64 {
        let var = (p * p * self.v_in as f64 + (1.0 - p).powi(2) * self.v_out as f64).max(1e-10);
        (-(self.raw as f64 - p).powi(2) / (2.0 * var)).exp() / var.sqrt()
    }
}

/// The grid of true mixings the prior and the expectations run over: steps
/// of 0.01.
pub(super) const GRID: usize = 100;
/// The readings the prior is estimated from, at most (evenly spaced).
const PRIOR_READINGS: usize = 20_000;
/// The prior's tile, px: the prior of a pixel is estimated from the readings
/// of its tile and the eight around it, as how sharp the edge is changes
/// along a border (a rock's soft outline beside a sharp textured ground).
pub(super) const PRIOR_TILE: usize = 64;

/// The distribution of the TRUE mixing along this stretch of border, from
/// the band's own readings: a pixel is wholly inside, wholly outside, or
/// mixed in any fraction, so the prior is `π₁·δ(1) + π₀·δ(0) + π_m·U(0, 1)`
/// (on the grid: `π₀` at 0, `π₁` at 1, `π_m` spread evenly over the
/// interior). Its three weights are the maximum-likelihood ones (EM from
/// equal thirds until no weight moves by 1e-9). How sharp the edge is —
/// mostly pure pixels, or a wide ramp of mixed ones — is what it learns.
fn prior_of(readings: &[Reading]) -> Vec<f64> {
    let n = GRID + 1;
    let step = readings.len().div_ceil(PRIOR_READINGS).max(1);
    // Per reading: the likelihood if pure outside, pure inside, and its mean
    // over the interior (the uniform mixing).
    let lik: Vec<[f64; 3]> = readings
        .iter()
        .step_by(step)
        .map(|r| [r.likelihood(0.0), r.likelihood(1.0), (1..GRID).map(|j| r.likelihood(j as f64 / GRID as f64)).sum::<f64>() / (GRID - 1) as f64])
        .collect();
    let mut pi = [1.0 / 3.0; 3];
    for _ in 0..1000 {
        let mut next = [0.0f64; 3];
        let mut used = 0usize;
        for l in &lik {
            let z: f64 = (0..3).map(|c| pi[c] * l[c]).sum();
            if z <= 0.0 || !z.is_finite() {
                continue;
            }
            used += 1;
            for c in 0..3 {
                next[c] += pi[c] * l[c] / z;
            }
        }
        if used == 0 {
            break;
        }
        let next = next.map(|v| v / used as f64);
        let moved = (0..3).map(|c| (next[c] - pi[c]).abs()).fold(0.0f64, f64::max);
        pi = next;
        if moved < 1e-9 {
            break;
        }
    }
    (0..n).map(|j| if j == 0 { pi[0] } else if j == GRID { pi[1] } else { pi[2] / (GRID - 1) as f64 }).collect()
}

/// Each prior tile's prior of the true mixing, by tile `(x, y)`.
pub(super) type Priors = HashMap<(usize, usize), Vec<f64>>;

/// B's placement weight over a cut area; on its soft edge, each pixel's
/// reading; and per prior tile, the prior of the true mixing there.
pub(super) struct Weight {
    pub p: Vec<f32>,
    pub readings: HashMap<usize, Reading>,
    pub priors: Priors,
    /// Pixels where B's silhouette differs from A's.
    pub moved: usize,
    /// B's silhouette (true = the area's side).
    pub sil: Vec<bool>,
}

pub(super) fn either_side_near(class: &[bool], w: usize, h: usize, r: f32) -> Vec<bool> {
    let other: Vec<bool> = class.iter().map(|&v| !v).collect();
    let a = near_other(class, w, h, r);
    let b = near_other(&other, w, h, r);
    a.iter().zip(&b).map(|(x, y)| *x || *y).collect()
}

/// The weight of a cut area whose hard mask on A is `hard`, B on A's frame
/// `b` valid where `covered`, soft within `half` px of B's silhouette (module
/// docs). `far`, for a border between sky and ground, is A and whether
/// `hard` is the ground side: B's silhouette on the far plain is then B's
/// own horizon step ([`super::silhouette::far_plain`]).
pub(super) fn cut_weight(b: &Frame, covered: &[bool], hard: &[bool], half: f32, far: Option<(&Frame, bool)>) -> Weight {
    let (w, h) = (b.w, b.h);
    let near_soft = either_side_near(hard, w, h, half.max(1.0));
    let ring = either_side_near(hard, w, h, LEVEL_BOX as f32);
    let est = levels(b, covered, hard, &near_soft, &ring);
    let mut sil = silhouette_of(b, hard, &ring, &est);
    if let Some((a, ground)) = far {
        super::silhouette::far_plain(a, b, covered, hard, &mut sil, ground);
    }
    let moved = (0..w * h).filter(|&k| sil[k] != hard[k]).count();
    // The soft band's levels split by B's own final silhouette and read
    // along it, away from its band (the script's alpha): read about A's
    // border instead, a band lying farther than the level box from A's
    // silhouette had no levels and stayed hard, and one nearer counted B's
    // ground between the two silhouettes as sky.
    let near_b = either_side_near(&sil, w, h, half.max(1.0));
    let band_est = levels(b, covered, &sil, &near_b, &near_b);
    let mut readings = HashMap::new();
    let mut band = Vec::new();
    let p: Vec<f32> = (0..w * h)
        .map(|k| {
            if !covered[k] {
                return 0.0;
            }
            match band_est.get(&k) {
                Some(e) => {
                    let c2 = e.contrast * e.contrast;
                    let r = Reading { raw: e.raw, v_in: e.var_in / c2, v_out: e.var_out / c2 };
                    band.push((k, r));
                    if e.p > 0.0 && e.p < 1.0 {
                        readings.insert(k, r);
                    }
                    e.p
                }
                None => {
                    if sil[k] { 1.0 } else { 0.0 }
                }
            }
        })
        .collect();
    // Each tile's prior from every reading of its 3 × 3 tiles, the clamped
    // ones included: they are the pure pixels.
    let tile = |k: usize| ((k % w) / PRIOR_TILE, (k / w) / PRIOR_TILE);
    let mut by_tile: HashMap<(usize, usize), Vec<Reading>> = HashMap::new();
    for &(k, r) in &band {
        by_tile.entry(tile(k)).or_default().push(r);
    }
    let wanted: std::collections::HashSet<(usize, usize)> = readings.keys().map(|&k| tile(k)).collect();
    let priors = wanted
        .into_par_iter()
        .map(|(tx, ty)| {
            let mut near = Vec::new();
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (x, y) = (tx as i64 + dx, ty as i64 + dy);
                    if x >= 0
                        && y >= 0
                        && let Some(v) = by_tile.get(&(x as usize, y as usize))
                    {
                        near.extend_from_slice(v);
                    }
                }
            }
            ((tx, ty), prior_of(&near))
        })
        .collect();
    Weight { p, readings, priors, moved, sil }
}

/// Each pixel of `want` (and `covered`): the [`LEVEL_BOX`] box means of B's
/// luminance on each side of `side` over the covered pixels outside
/// `exclude`, and B's opacity between them — where each side fills more
/// than 5 % of the box.
fn levels(b: &Frame, covered: &[bool], side: &[bool], exclude: &[bool], want: &[bool]) -> HashMap<usize, Est> {
    let (w, h) = (b.w, b.h);
    let r = LEVEL_BOX;
    let full = ((2 * r + 1) * (2 * r + 1)) as f64;
    let mut est: HashMap<usize, Est> = HashMap::new();
    for (lo, y0, y1, hi) in strips(h, 256, r) {
        if !want[y0 * w..y1 * w].iter().any(|&v| v) {
            continue;
        }
        let n = hi - lo;
        // Prefix sums over rows lo..hi: Σ L, Σ L², count, inside then outside.
        let mut sums = vec![[0.0f64; 6]; (n + 1) * (w + 1)];
        for j in 0..n {
            let mut row = [0.0f64; 6];
            for x in 0..w {
                let k = (lo + j) * w + x;
                if covered[k] && !exclude[k] {
                    let l = lum121(lin(b.px[k])) as f64;
                    let o = if side[k] { 0 } else { 3 };
                    row[o] += l;
                    row[o + 1] += l * l;
                    row[o + 2] += 1.0;
                }
                for q in 0..6 {
                    sums[(j + 1) * (w + 1) + x + 1][q] = sums[j * (w + 1) + x + 1][q] + row[q];
                }
            }
        }
        let found: Vec<Vec<(usize, Est)>> = (y0..y1)
            .into_par_iter()
            .map(|y| {
                let mut out = Vec::new();
                for x in 0..w {
                    let k = y * w + x;
                    if !want[k] || !covered[k] {
                        continue;
                    }
                    let (ya, yb) = (y.saturating_sub(r) - lo, (y + r + 1).min(hi) - lo);
                    let (xa, xb) = (x.saturating_sub(r), (x + r + 1).min(w));
                    let s = |q: usize| sums[yb * (w + 1) + xb][q] - sums[ya * (w + 1) + xb][q] - sums[yb * (w + 1) + xa][q] + sums[ya * (w + 1) + xa][q];
                    let (nin, nout) = (s(2), s(5));
                    if nin / full <= 0.05 || nout / full <= 0.05 {
                        continue;
                    }
                    let (lin_, lout) = (s(0) / nin, s(3) / nout);
                    let contrast = lin_ - lout;
                    if contrast.abs() <= 1e-12 {
                        continue;
                    }
                    let var_in = (s(1) / nin - lin_ * lin_).max(0.0) as f32;
                    let var_out = (s(4) / nout - lout * lout).max(0.0) as f32;
                    let l = lum121(lin(b.px[k])) as f64;
                    let raw = ((l - lout) / contrast) as f32;
                    out.push((k, Est { p: raw.clamp(0.0, 1.0), raw, var_in, var_out, contrast: contrast as f32 }));
                }
                out
            })
            .collect();
        est.extend(found.into_iter().flatten());
    }
    est
}

/// The prototype's blur of B's luminance for its silhouette, px
/// (`r4_prep.py`, the dusk's `GaussianBlur(Ld, 0.7)`).
const SIL_SIGMA: f32 = 0.7;

/// B's luminance at `(x, y)` blurred by a Gaussian of [`SIL_SIGMA`]
/// (3 × 3 taps, normalised over the frame).
fn lum_blur07(f: &Frame, x: usize, y: usize) -> f32 {
    let k: [f32; 3] = std::array::from_fn(|i| (-0.5 * ((i as f32 - 1.0) / SIL_SIGMA).powi(2)).exp());
    let (mut s, mut ws) = (0.0, 0.0);
    for (j, kj) in k.iter().enumerate() {
        for (i, ki) in k.iter().enumerate() {
            let (xx, yy) = (x + i, y + j);
            if xx < 1 || yy < 1 || xx > f.w || yy > f.h {
                continue;
            }
            s += kj * ki * lum121(lin(f.px[(yy - 1) * f.w + xx - 1]));
            ws += kj * ki;
        }
    }
    s / ws
}

/// B's silhouette re-read where both local levels exist (`est`, within
/// `ring` of A's border `hard`), as the prototype reads the dusk's: the
/// opacity of B's luminance blurred at 0.7 px at one half, and the other
/// side only where it connects to that side's core (the pixels of A's other
/// side outside the ring; the script's `sky_mask`, the sky connected to the
/// top). Read pixel by pixel from the unblurred luminance, a low-contrast
/// hazy horizon (noise a fifth of the contrast on the night pair) put B's
/// contour anywhere over 30 rows, and the soft band followed every wander:
/// a fringe of single pixels flipping between sky and ground.
fn silhouette_of(b: &Frame, hard: &[bool], ring: &[bool], est: &HashMap<usize, Est>) -> Vec<bool> {
    let (w, h) = (b.w, b.h);
    let mut sil = hard.to_vec();
    for (&k, e) in est {
        let l = lum121(lin(b.px[k]));
        let lb = lum_blur07(b, k % w, k / w);
        sil[k] = e.raw + (lb - l) / e.contrast >= 0.5;
    }
    // The other side keeps only what reaches its core.
    let mut reached = vec![false; w * h];
    let mut queue = std::collections::VecDeque::new();
    for k in 0..w * h {
        if !ring[k] && !hard[k] {
            reached[k] = true;
            queue.push_back(k);
        }
    }
    while let Some(k) = queue.pop_front() {
        let (x, y) = (k % w, k / w);
        for q in [(x > 0).then(|| k - 1), (x + 1 < w).then(|| k + 1), (y > 0).then(|| k - w), (y + 1 < h).then(|| k + w)].into_iter().flatten() {
            if !reached[q] && ring[q] && !sil[q] {
                reached[q] = true;
                queue.push_back(q);
            }
        }
    }
    for k in 0..w * h {
        if ring[k] && !sil[k] && !reached[k] {
            sil[k] = true;
        }
    }
    sil
}

/// A's safe margin at the border of `side` on `a`: `ceil(p90)` of A's own
/// 10–90 % edge widths there (the script's `m_safe`); `None` when too few
/// profiles measure it.
pub(super) fn safe_margin(a: &Frame, side: &[bool]) -> Option<u32> {
    let mut widths = edge_widths(a, &vec![true; a.w * a.h], side);
    (widths.len() >= MIN_PROFILES).then(|| quantile(&mut widths, 0.9).ceil().max(0.0) as u32)
}

/// `side` less its rim: the pixels of `side` farther than `margin` px from
/// the other side (the script's `binary_erosion(side, m_safe)`).
pub(super) fn off_rim(side: &[bool], w: usize, h: usize, margin: f32) -> Vec<bool> {
    let rim = near_other(side, w, h, margin);
    side.iter().zip(&rim).map(|(s, r)| *s && !r).collect()
}

/// A's region of `area` as the truth a block measures A on — the script's
/// night masks: for a cut area, A's own side read from A's light with the
/// segmenter's mask as its guide ([`super::silhouette`]), less a rim of A's
/// safe margin along the other side (the script's `Wg`); the whole frame
/// and a box as they are (fully in). The segmenter's mask itself sits
/// 15–35 px off the skyline on the night pair: read as truth it puts A's
/// sky glow into A's ground (the grain's brightest bins, the light's grid).
pub(super) fn a_region(a: &Frame, masks: &Masks, area: Area) -> Result<Vec<bool>, Refusal> {
    let mask = masks.get(area)?;
    if !is_cut(area) {
        return Ok(mask.v.iter().map(|&v| v >= 0.999).collect());
    }
    let side = super::silhouette::silhouette(a, &mask.v);
    let margin = safe_margin(a, &side).unwrap_or(0) as f32;
    Ok(off_rim(&side, a.w, a.h, margin))
}

/// The fill band's layer for a cut area whose hard mask on A is `hard`:
/// encoded pixels by index, for every pixel of A that is not safely the
/// other side and lies within reach of the safe part; and the safe margin
/// (`None` when A's edge could not be measured: margin 0).
pub(super) fn fill_layer(a: &Frame, hard: &[bool]) -> (HashMap<usize, [f32; 3]>, Option<u32>) {
    let (w, h) = (a.w, a.h);
    let margin = safe_margin(a, hard);
    let m = margin.unwrap_or(0) as f32;
    let out_a: Vec<bool> = hard.iter().map(|&v| !v).collect();
    let near_in = near_other(&out_a, w, h, m);
    let safe: Vec<bool> = out_a.iter().zip(&near_in).map(|(o, n)| *o && !*n).collect();
    // The farthest a placed soft pixel can lie from A's safe part: the margin,
    // how far B's silhouette can move, and the widest soft half-width.
    let reach = m as usize + LEVEL_BOX + MAX_HALF;
    let r2 = (reach * reach) as i64;
    let mut best: HashMap<usize, (i64, usize)> = HashMap::new();
    let ri = reach as i64;
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let k = y as usize * w + x as usize;
            if !safe[k] {
                continue;
            }
            let edge = (-1..=1).any(|dy: i64| (-1..=1).any(|dx: i64| {
                let (nx, ny) = (x + dx, y + dy);
                nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64 && !safe[ny as usize * w + nx as usize]
            }));
            if !edge {
                continue;
            }
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let d2 = dx * dx + dy * dy;
                    let (nx, ny) = (x + dx, y + dy);
                    if d2 > r2 || nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let q = ny as usize * w + nx as usize;
                    if safe[q] {
                        continue;
                    }
                    let e = best.entry(q).or_insert((i64::MAX, k));
                    if d2 < e.0 {
                        *e = (d2, k);
                    }
                }
            }
        }
    }
    let fill = best
        .into_iter()
        .map(|(q, (_, s))| {
            let (qx, qy, sx, sy) = ((q % w) as i64, (q / w) as i64, (s % w) as i64, (s / w) as i64);
            let (rx, ry) = (2 * sx - qx, 2 * sy - qy);
            let from = if rx >= 0 && ry >= 0 && rx < w as i64 && ry < h as i64 && safe[ry as usize * w + rx as usize] { ry as usize * w + rx as usize } else { s };
            (q, a.px[from])
        })
        .collect();
    (fill, margin)
}

/// Whether an area has a content edge (cut by the segmenter): only those get
/// a soft edge read from B, an unmixing and a fill band.
pub(super) fn is_cut(area: Area) -> bool {
    matches!(area, Area::Sky | Area::Ground | Area::Subject)
}

/// The layer every stage mixes B's placed pixels over, for `params.area` on
/// A: A itself, with the fill band for a cut area. The same layer the
/// replace made, rebuilt from A and the mask alone (A's silhouette read from
/// A's light the same way).
pub(super) fn outside<'a>(a: &'a Frame, masks: &Masks, params: &Params) -> Result<(Outside<'a>, Option<u32>, SoftMask), Refusal> {
    let mask = masks.get(params.area)?;
    if !is_cut(params.area) {
        return Ok((Outside { a, fill: HashMap::new() }, None, mask));
    }
    let hard = super::silhouette::silhouette(a, &mask.v);
    let (fill, margin) = fill_layer(a, &hard);
    Ok((Outside { a, fill }, margin, mask))
}

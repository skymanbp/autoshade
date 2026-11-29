//! A cut area's silhouette on A, read from A's own light — the prototype's
//! `t = (log L − log L_out) / (log L_in − log L_out)` at one half
//! (`r4_prep.py`, `bands` and `sky_mask`) — with the segmenter's mask as the
//! guide only.
//!
//! The mask is cut on a frame of at most [`super::regions::SEGMENT_EDGE`] px
//! and resized to A's: its half-way contour can sit tens of px off the
//! picture's edge (a gap between two rocks filled, a star cut as a blob of
//! ground). Every border stage measures from the area's hard silhouette — B's
//! own silhouette is re-read within [`super::edge::LEVEL_BOX`] px of it, the
//! fill band's safe margin is counted from it — so it is read from the
//! picture:
//!
//! * **The band**: the pixels within `R` px of the mask's half-way contour,
//!   `R` = [`GUIDE_SLACK`] px of the segmenter's frame at A's scale. Outside
//!   the band the mask decides.
//! * **The levels**: each side's mean log luminance over the mask's side
//!   OUTSIDE the band, on [`CELL`] px cells, carried into the band by a
//!   normalised Gaussian of σ = `R`: the guide is trusted only away from its
//!   own border.
//! * **In the band** a pixel is on the area's side when `t ≥ 1/2` on its
//!   luminance blurred at 1 px (the prototype's blur on the night frame);
//!   where the two levels differ by less than [`MIN_CONTRAST`] (natural log)
//!   the mask keeps the pixel, as the light cannot tell the sides apart.
//! * **Connectivity**: a pixel of the band on the area's side by `t` stays
//!   there only when it connects to the area's core (the mask's side outside
//!   the band), and a pixel on the other side by `t` that connects to
//!   neither core joins the area: a star does not become a blob of ground
//!   and a dark speck of noise in the sky does not either.

use std::collections::VecDeque;

use super::align::img::distance;
use super::pixel::{blur, cell_bilinear, lin, lum121};
use super::types::Frame;

/// How far the segmenter's border is taken to be off, px of its own frame.
pub(super) const GUIDE_SLACK: f32 = 40.0;
/// The level grid's cell, px.
const CELL: usize = 8;
/// The smallest difference of the two sides' log levels the light can
/// separate them by: one tenth of a stop below 0.07 is lost in the noise of
/// a 1 px blur at night; 0.1 (about 10 %).
const MIN_CONTRAST: f32 = 0.1;

/// The band's half-width on a frame `w × h`, px.
pub(super) fn band_px(w: usize, h: usize) -> f32 {
    GUIDE_SLACK * (w.max(h) as f32 / super::regions::SEGMENT_EDGE as f32).max(1.0)
}

/// `f`'s luminance at `(x, y)` blurred by a Gaussian of 1 px (5 × 5 taps).
fn lum_blur1(f: &Frame, x: usize, y: usize) -> f32 {
    const K: [f32; 5] = [0.054_488_685, 0.244_201_34, 0.402_619_95, 0.244_201_34, 0.054_488_685];
    let mut s = 0.0;
    for (j, kj) in K.iter().enumerate() {
        let yy = (y + j).saturating_sub(2).min(f.h - 1);
        for (i, ki) in K.iter().enumerate() {
            let xx = (x + i).saturating_sub(2).min(f.w - 1);
            s += kj * ki * lum121(lin(f.px[yy * f.w + xx]));
        }
    }
    s
}

/// The area's side on `f` (true = the side the guide holds at one half or
/// more), the guide `guide` at `f`'s size (module docs).
pub(super) fn silhouette(f: &Frame, guide: &[f32]) -> Vec<bool> {
    let (w, h) = (f.w, f.h);
    let inside_g: Vec<bool> = guide.iter().map(|&v| v >= 0.5).collect();
    let r = band_px(w, h);
    let (cw, ch) = (w.div_ceil(CELL), h.div_ceil(CELL));
    // Cells the guide's contour crosses, and each cell's distance to them.
    let mut frac = vec![0.0f32; cw * ch];
    let mut cnt = vec![0.0f32; cw * ch];
    for (k, &g) in inside_g.iter().enumerate() {
        let c = ((k / w) / CELL) * cw + (k % w) / CELL;
        frac[c] += g as u8 as f32;
        cnt[c] += 1.0;
    }
    let mixed: Vec<bool> = frac.iter().zip(&cnt).map(|(f, n)| *f > 0.0 && *f < *n).collect();
    if !mixed.iter().any(|&m| m) {
        return inside_g;
    }
    let dist = distance(&mixed, cw, ch);
    let band_c: Vec<bool> = dist.iter().map(|&d| d * CELL as f32 <= r).collect();
    let in_band = |k: usize| band_c[((k / w) / CELL) * cw + (k % w) / CELL];
    // Each side's log level outside the band, carried into it.
    let (mut s_in, mut n_in, mut s_out, mut n_out) = (vec![0.0f32; cw * ch], vec![0.0f32; cw * ch], vec![0.0f32; cw * ch], vec![0.0f32; cw * ch]);
    for (k, &g) in inside_g.iter().enumerate() {
        if in_band(k) {
            continue;
        }
        let c = ((k / w) / CELL) * cw + (k % w) / CELL;
        let l = lum121(lin(f.px[k])).max(1e-6).ln();
        if g {
            s_in[c] += l;
            n_in[c] += 1.0;
        } else {
            s_out[c] += l;
            n_out[c] += 1.0;
        }
    }
    let sigma = r / CELL as f32;
    let level = |s: &[f32], n: &[f32]| -> (Vec<f32>, Vec<f32>) {
        let (bs, bn) = (blur(s, cw, ch, sigma), blur(n, cw, ch, sigma));
        (bs.iter().zip(&bn).map(|(a, b)| if *b > 1e-3 { a / b } else { f32::NAN }).collect(), bn)
    };
    let ((l_in, _), (l_out, _)) = (level(&s_in, &n_in), level(&s_out, &n_out));
    // The band's pixels by t; everywhere else the guide.
    let mut side = inside_g.clone();
    let band: Vec<usize> = (0..w * h).filter(|&k| in_band(k)).collect();
    let by_t: Vec<Option<bool>> = {
        use rayon::prelude::*;
        band.par_iter()
            .map(|&k| {
                let (x, y) = (k % w, k / w);
                let (li, lo) = (cell_bilinear(&l_in, cw, ch, CELL as f32, x, y), cell_bilinear(&l_out, cw, ch, CELL as f32, x, y));
                if !(li.is_finite() && lo.is_finite()) || (li - lo).abs() < MIN_CONTRAST {
                    return None;
                }
                let l = lum_blur1(f, x, y).max(1e-6).ln();
                Some((l - lo) / (li - lo) >= 0.5)
            })
            .collect()
    };
    for (&k, t) in band.iter().zip(&by_t) {
        if let Some(t) = t {
            side[k] = *t;
        }
    }
    // Connectivity inside the band (module docs): flood each side from the
    // band's pixels that touch that side's core.
    let flood = |want: bool| -> Vec<bool> {
        let mut reached = vec![false; w * h];
        let mut queue = VecDeque::new();
        let neighbours = |k: usize| {
            let (x, y) = (k % w, k / w);
            [(x > 0).then(|| k - 1), (x + 1 < w).then(|| k + 1), (y > 0).then(|| k - w), (y + 1 < h).then(|| k + w)]
        };
        for &k in &band {
            if side[k] == want && neighbours(k).iter().flatten().any(|&q| !in_band(q) && inside_g[q] == want) {
                reached[k] = true;
                queue.push_back(k);
            }
        }
        while let Some(k) = queue.pop_front() {
            for q in neighbours(k).into_iter().flatten() {
                if !reached[q] && in_band(q) && side[q] == want {
                    reached[q] = true;
                    queue.push_back(q);
                }
            }
        }
        reached
    };
    let (conn_in, conn_out) = (flood(true), flood(false));
    let mut out = inside_g;
    for &k in &band {
        out[k] = if side[k] { conn_in[k] } else { !conn_out[k] };
    }
    out
}

/// The contour-to-contour distance of two silhouettes on one frame
/// (`r4_align.py` step 4, at full resolution): each border point of `a`
/// measured to the nearest border point of `b` and back, where `covered`
/// (and a point of `b` not at B's data edge), over the raised outline —
/// above the median horizon (each column's first change of side from the
/// top) by 40 px of a 9568 px frame. A distance beyond [`CONTOUR_REACH`]
/// counts as that reach. `None` when either border has no raised point.
pub(super) fn contour_raised(a: &[bool], b: &[bool], covered: &[bool], w: usize, h: usize) -> Option<super::types::Spread> {
    let border = |m: &[bool]| -> Vec<usize> {
        (0..w * h)
            .filter(|&k| {
                let (x, y) = (k % w, k / w);
                let all_cov = covered[k] && (x == 0 || covered[k - 1]) && (x + 1 == w || covered[k + 1]) && (y == 0 || covered[k - w]) && (y + 1 == h || covered[k + w]);
                all_cov && ((x + 1 < w && m[k + 1] != m[k]) || (y + 1 < h && m[k + w] != m[k]))
            })
            .collect()
    };
    let mut firsts: Vec<f64> = (0..w).step_by(8).filter_map(|x| (1..h).find(|&y| a[y * w + x] != a[x]).map(|y| y as f64)).collect();
    if firsts.is_empty() {
        return None;
    }
    firsts.sort_by(f64::total_cmp);
    let hz = firsts[firsts.len() / 2] - 40.0 * w.max(h) as f64 / 9568.0;
    let raised = |k: &usize| ((k / w) as f64) < hz;
    let (ba, bb): (Vec<usize>, Vec<usize>) = (border(a).into_iter().filter(raised).collect(), border(b).into_iter().filter(raised).collect());
    if ba.is_empty() || bb.is_empty() {
        return None;
    }
    // Border points bucketed on a grid of the reach, so each search reads
    // the 3 × 3 buckets around its point.
    let g = CONTOUR_REACH as usize;
    let (gw, gh) = (w.div_ceil(g), h.div_ceil(g));
    let bucket = |pts: &[usize]| {
        let mut out: Vec<Vec<(i64, i64)>> = vec![Vec::new(); gw * gh];
        for &k in pts {
            out[((k / w) / g) * gw + (k % w) / g].push(((k % w) as i64, (k / w) as i64));
        }
        out
    };
    let near = |pts: &[usize], other: &Vec<Vec<(i64, i64)>>| -> Vec<f64> {
        use rayon::prelude::*;
        pts.par_iter()
            .map(|&k| {
                let (x, y) = ((k % w) as i64, (k / w) as i64);
                let (cx, cy) = ((k % w) / g, (k / w) / g);
                let mut best = (CONTOUR_REACH * CONTOUR_REACH) as i64;
                for by in cy.saturating_sub(1)..(cy + 2).min(gh) {
                    for bx in cx.saturating_sub(1)..(cx + 2).min(gw) {
                        for &(px, py) in &other[by * gw + bx] {
                            best = best.min((px - x).pow(2) + (py - y).pow(2));
                        }
                    }
                }
                (best as f64).sqrt()
            })
            .collect()
    };
    let mut d = near(&ba, &bucket(&bb));
    d.extend(near(&bb, &bucket(&ba)));
    d.sort_by(f64::total_cmp);
    let q = |p: f64| d[((d.len() - 1) as f64 * p).round() as usize] as f32;
    Some(super::types::Spread { n: d.len(), median: q(0.5), p90: q(0.9) })
}

/// The farthest a contour distance is searched, px.
pub(super) const CONTOUR_REACH: f32 = 64.0;

//! A cut area's silhouette on A, read from A's own light —
//! `t = (log L − log L_out) / (log L_in − log L_out)` at one half — with
//! the segmenter's mask as the guide only.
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
//!   luminance blurred at 1 px; where the two levels differ by less than [`MIN_CONTRAST`] (natural log)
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
/// The smallest difference between the two sides' log levels that the light
/// is trusted to separate (0.1 in natural log, about 10 %): below it a
/// pixel's luminance, blurred over 1 px, moves across the half-way point
/// with its own noise, so the guide keeps the pixel.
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
/// (at full resolution): each border point of `a`
/// measured to the nearest border point of `b` and back, where `covered`
/// (and a point of `b` not at B's data edge), over the raised outline —
/// above the median horizon (each column's first change of side from the
/// top) by [`RAISED_MARGIN`] of the long edge. A distance beyond
/// [`CONTOUR_REACH`] counts as that reach. `None` when either border has no
/// raised point.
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
    let hz = firsts[firsts.len() / 2] - RAISED_MARGIN * w.max(h) as f64;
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

/// How far above the median horizon the raised outline starts, as a share
/// of the long edge: 40 px of a 9568 px frame, so the far horizon's own
/// line — where
/// a hazy plain blurs the two skylines apart by tens of px — stays out of
/// the buttes' number.
pub(super) const RAISED_MARGIN: f64 = 40.0 / 9568.0;

/// The farthest a contour distance is searched, px.
pub(super) const CONTOUR_REACH: f32 = 64.0;

/// `px` px of the 9568 px reference frame (the frame the constants were
/// measured on) at a frame of long edge `long`.
fn ref_px(px: f64, long: usize) -> f64 {
    px * long as f64 / 9568.0
}

/// How far B's horizon step may lie from A's on a far-plain column, as a
/// share of the long edge: 15 px of a 9568 px frame. Measured on a 60 MP
/// development pair, the two steps differ by 2 px in the median and 11 px
/// at the 95th percentile, so this reach takes B's own edge and leaves the
/// next ridge of the plain, tens of px away, alone.
pub(super) const FAR_STEP_REACH: f64 = 15.0 / 9568.0;

/// The rows the far-plain rule searches for a horizon step, for the
/// horizon row `hz` on a `w × h` frame: from 80 px of a 9568 px frame above
/// it to 160 below.
pub(super) fn far_rows(hz: f64, w: usize, h: usize) -> (usize, usize) {
    let long = w.max(h);
    (((hz - ref_px(80.0, long)).max(3.0)) as usize, ((hz + ref_px(160.0, long)) as usize).min(h.saturating_sub(3)))
}

/// Whether a column's first ground row `y` is a step the far-plain rows can
/// read (2 rows in from each end of `rows`): the column's skyline is the far
/// horizon itself, not a butte standing above it.
pub(super) fn in_far_rows(y: usize, rows: (usize, usize)) -> bool {
    y >= rows.0 + 2 && y + 2 < rows.1
}

/// The log luminance of `f`'s rows `r0..r1` (all columns), blurred by a
/// Gaussian of `sx` px across and `sy` px down, rows clamped at the frame.
fn log_rows_blurred(f: &Frame, r0: usize, r1: usize, sx: f64, sy: f64) -> Vec<f32> {
    let (w, h) = (f.w, f.h);
    let kernel = |s: f64| -> Vec<f32> {
        let r = (3.0 * s).ceil().max(1.0) as i64;
        let k: Vec<f32> = (-r..=r).map(|d| (-0.5 * (d as f64 / s).powi(2)).exp() as f32).collect();
        let sum: f32 = k.iter().sum();
        k.into_iter().map(|v| v / sum).collect()
    };
    let (kx, ky) = (kernel(sx), kernel(sy));
    let (rx, ry) = (kx.len() as i64 / 2, ky.len() as i64 / 2);
    let lo = (r0 as i64 - ry).max(0) as usize;
    let hi = ((r1 as i64 + ry) as usize).min(h);
    let rows = hi - lo;
    let lg: Vec<f32> = (lo * w..hi * w).map(|k| lum121(lin(f.px[k])).max(1e-6).ln()).collect();
    let mut across = vec![0.0f32; rows * w];
    for y in 0..rows {
        for x in 0..w {
            let mut s = 0.0;
            for (i, kv) in kx.iter().enumerate() {
                let xx = (x as i64 + i as i64 - rx).clamp(0, w as i64 - 1) as usize;
                s += kv * lg[y * w + xx];
            }
            across[y * w + x] = s;
        }
    }
    let mut out = vec![0.0f32; (r1 - r0) * w];
    for y in r0..r1 {
        for x in 0..w {
            let mut s = 0.0;
            for (j, kv) in ky.iter().enumerate() {
                let yy = (y as i64 + j as i64 - ry).clamp(lo as i64, hi as i64 - 1) as usize;
                s += kv * across[(yy - lo) * w + x];
            }
            out[(y - r0) * w + x] = s;
        }
    }
    out
}

/// A's horizon step held to one contour (the far-plain rule's step on A,
/// `a_step`): a skyline does not jump. Over each run of columns whose
/// skyline is the far horizon (`horizon`), from the run's middle outward, a
/// column whose step lies farther than `reach` from its neighbour's is
/// re-read inside `reach` of the neighbour's row — its strongest drop there
/// (`drops`, A's log-luminance drop on rows `r0…`) when that drop stands
/// above the column's own noise (1.4826 × the MAD of its drop profile),
/// else the neighbour's row carried on. A drop of 2–5 σ is evidence enough
/// within a window of ±`reach`, though not over the whole column: on a
/// 60 MP development pair a ridge's top fades to that in the frame's last
/// 30 columns, the per-column pick falls to the ridge's foot 80 px lower,
/// and the running median, its window cut at the frame's edge, keeps the
/// wrong picks there.
fn continuous(a_step: &[f64], horizon: &[bool], drops: &[f32], w: usize, r0: usize, reach: f64) -> Vec<f64> {
    let n = drops.len() / w;
    let mut out = a_step.to_vec();
    let reread = |x: usize, prev: f64| -> f64 {
        let col: Vec<f32> = (0..n).map(|y| drops[y * w + x]).collect();
        let mut v = col.clone();
        v.sort_by(f32::total_cmp);
        let med = v[v.len() / 2];
        let mut dev: Vec<f32> = col.iter().map(|d| (d - med).abs()).collect();
        dev.sort_by(f32::total_cmp);
        let sigma = 1.4826 * dev[dev.len() / 2];
        let (lo, hi) = (((prev - reach).floor().max(r0 as f64)) as usize, ((prev + reach).ceil() as usize).min(r0 + n - 1));
        (lo..=hi)
            .map(|y| (y, col[y - r0]))
            .filter(|&(_, d)| d > sigma)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(prev, |(y, _)| y as f64)
    };
    let mut x = 0;
    while x < w {
        if !horizon[x] {
            x += 1;
            continue;
        }
        let start = x;
        while x < w && horizon[x] {
            x += 1;
        }
        let mid = (start + x) / 2;
        for dir in [1i64, -1] {
            let mut prev = out[mid];
            let mut c = mid as i64 + dir;
            while c >= start as i64 && c < x as i64 {
                let cu = c as usize;
                if (out[cu] - prev).abs() > reach {
                    out[cu] = reread(cu, prev);
                }
                prev = out[cu];
                c += dir;
            }
        }
    }
    out
}

/// `v`'s rows held to their neighbours': within each run of consecutive
/// `runs` columns, a running median over `n` of the run's columns that have
/// a row ([`median_filter`], its window cut at the run's ends); a column
/// without a row, or outside the runs, keeps its own.
fn run_median(v: &[Option<usize>], runs: &[bool], n: usize) -> Vec<Option<usize>> {
    let mut out = v.to_vec();
    let mut x = 0;
    while x < v.len() {
        if !runs[x] {
            x += 1;
            continue;
        }
        let start = x;
        while x < v.len() && runs[x] {
            x += 1;
        }
        let have: Vec<usize> = (start..x).filter(|&i| v[i].is_some()).collect();
        let rows: Vec<f64> = have.iter().map(|&i| v[i].map_or(0.0, |r| r as f64)).collect();
        for (&i, m) in have.iter().zip(median_filter(&rows, n)) {
            out[i] = Some(m as usize);
        }
    }
    out
}

/// A running median of `v` over `n` neighbours (odd, clamped at the ends).
fn median_filter(v: &[f64], n: usize) -> Vec<f64> {
    let r = n / 2;
    (0..v.len())
        .map(|i| {
            let mut win: Vec<f64> = v[i.saturating_sub(r)..(i + r + 1).min(v.len())].to_vec();
            win.sort_by(f64::total_cmp);
            win[win.len() / 2]
        })
        .collect()
}

/// The far-plain rule: a hazy far plain stays brighter than half-way to its
/// sky for
/// tens of px below the true horizon, so a silhouette read from B's levels
/// there falls below the plain's edge in scallops, and the band between is
/// filled with A's sky. On a far-plain column — B's own first ground row no
/// more than 40 px of a 9568 px frame above A's horizon, and A's step
/// inside the rows searched — B's silhouette is instead
/// B's own horizon step: among the rows where B's log luminance (blurred
/// 6 px across, 1.5 px down) drops by more than 0.03 over 4 rows at a local
/// maximum, the one nearest A's own step (the first drop over 0.15, refined
/// to its maximum within 8 rows, a running median over 41 columns, held to
/// one contour by [`continuous`]), within
/// [`FAR_STEP_REACH`] of the long edge, else A's step; a running median over
/// 9 columns. Rows above the step are sky, rows below ground, where B
/// covers — only where the step is not below B's own first ground row (the
/// rule lifts B's silhouette; it never lowers it), that row held to the same
/// running median over 9 columns within each run of far-plain columns before
/// the rule reads it: read per column from B's levels it strays (on a 60 MP
/// development pair 5201 against 5225 in neighbouring columns, and two
/// columns 15 rows above their neighbours'), and a stray row put the contour
/// on itself in that column alone. The contour is then the
/// lower of B's row and A's step, A's within [`FAR_STEP_REACH`] below B's:
/// B's ground is placed only where both pictures say ground. Then nothing
/// below the horizon line is sky: the far columns' final contour (their
/// first ground row) is carried through the columns between them
/// ([`horizon_line`]), and in every column B's silhouette at or below it is
/// ground wherever B covers — a column whose skyline is a butte's flank on A
/// (not a far-plain column) otherwise kept B's levels-read silhouette, which
/// read a hazy plain beside the butte, under a brighter sky and next to the
/// dark butte, as sky down to the butte's skirt (a sky-coloured notch
/// beside a butte's base on a 60 MP development pair). The line only ever
/// turns sky into ground. `ground` is true on the ground side in `sil` and
/// `a_side` (A's silhouette); the number of columns whose silhouette it
/// set is returned.
pub(super) fn far_plain(a: &Frame, b: &Frame, covered: &[bool], a_side: &[bool], sil: &mut [bool], ground: bool) -> usize {
    let (w, h) = (a.w, a.h);
    let long = w.max(h);
    let is_ground = |m: &[bool], k: usize| m[k] == ground;
    let firsts = |m: &[bool]| -> Vec<Option<usize>> { (0..w).map(|x| (0..h).find(|&y| is_ground(m, y * w + x))).collect() };
    let (fa, fb) = (firsts(a_side), firsts(sil));
    let mut rows: Vec<usize> = fa.iter().step_by(8).flatten().copied().collect();
    if rows.is_empty() {
        return 0;
    }
    rows.sort_unstable();
    let hz = rows[rows.len() / 2] as f64;
    let near = ref_px(40.0, long);
    let (r0, r1) = far_rows(hz, w, h);
    if r1 <= r0 + 8 {
        return 0;
    }
    // A far-plain column also has A's step inside the rows searched: on a
    // flat plain every column does; a valley's floor
    // far below the horizon is no far plain, and its step cannot be read
    // from these rows. (B's first ground row may lie below them: that is
    // the scallop the rule corrects.)
    let inside = |f: &Option<usize>| f.is_some_and(|y| in_far_rows(y, (r0, r1)));
    let far: Vec<bool> = fb.iter().zip(&fa).map(|(b, a)| b.is_some_and(|y| y as f64 >= hz - near) && inside(a)).collect();
    if !far.iter().any(|&f| f) {
        return 0;
    }
    let (sx, sy) = (ref_px(6.0, long).max(1.0), ref_px(1.5, long).max(0.5));
    let drops = |f: &Frame| -> Vec<f32> {
        // drop(y) = lg(y − 2) − lg(y + 2), rows r0..r1.
        let lg = log_rows_blurred(f, r0 - 2, r1 + 2, sx, sy);
        let at = |y: usize, x: usize| lg[(y - (r0 - 2)) * w + x];
        let mut d = vec![0.0f32; (r1 - r0) * w];
        for y in r0..r1 {
            for x in 0..w {
                d[(y - r0) * w + x] = at(y - 2, x) - at(y + 2, x);
            }
        }
        d
    };
    let (da, db) = (drops(a), drops(b));
    let n = r1 - r0;
    let a_step: Vec<f64> = (0..w)
        .map(|x| {
            let col = |y: usize| da[y * w + x];
            let first = (0..n).find(|&y| col(y) > 0.15).unwrap_or_else(|| (0..n).max_by(|&p, &q| col(p).total_cmp(&col(q))).unwrap_or(0));
            let best = (first..(first + 8).min(n)).max_by(|&p, &q| col(p).total_cmp(&col(q))).unwrap_or(first);
            (r0 + best) as f64
        })
        .collect();
    let odd = |v: f64| (v.round() as usize) | 1;
    let a_step = median_filter(&a_step, odd(ref_px(41.0, long)));
    let reach = FAR_STEP_REACH * long as f64;
    let horizon: Vec<bool> = fa.iter().map(&inside).collect();
    let a_step = continuous(&a_step, &horizon, &da, w, r0, reach);
    let step: Vec<f64> = (0..w)
        .map(|x| {
            let col = |y: usize| db[y * w + x];
            let peak = |y: usize| col(y) > 0.03 && (y.saturating_sub(2)..(y + 3).min(n)).all(|q| col(q) <= col(y));
            (0..n).filter(|&y| peak(y)).map(|y| (r0 + y) as f64).min_by(|p, q| (p - a_step[x]).abs().total_cmp(&(q - a_step[x]).abs())).filter(|y| (y - a_step[x]).abs() <= reach).unwrap_or(a_step[x])
        })
        .collect();
    let step = median_filter(&step, odd(ref_px(9.0, long)));
    let fb = run_median(&fb, &far, odd(ref_px(9.0, long)));
    let mut moved = 0;
    for x in 0..w {
        if !far[x] {
            continue;
        }
        // The rule lifts B's silhouette out of the scallops of a hazy plain;
        // a step below B's own first ground row is a deeper edge of A's (the
        // foot of a far ridge, where the ridge's top drops by less than the
        // threshold), and taking it would un-place a band of B's ground: B's
        // row is then its own first ground row (held to its neighbours').
        let st = step[x].round() as usize;
        let kept = fb[x].filter(|&f| st > f);
        let b_row = kept.unwrap_or(st);
        // B's ground is placed only where both pictures say ground: where
        // A's own step lies lower than B's row, within the reach, the
        // contour is A's step. Above A's skyline B's strip would cover A's
        // sky (B's weak edges, picked by nearness where the placement is
        // unmeasured, stand up to the reach above it in blocks); a step of
        // A's farther below is the foot of a ridge, as above.
        let a_row = a_step[x].round() as usize;
        let s = if a_row > b_row && (a_row - b_row) as f64 <= reach { a_row } else { b_row };
        moved += 1;
        for y in 0..h {
            let k = y * w + x;
            if covered[k] {
                sil[k] = if y >= s { ground } else { !ground };
            }
        }
    }
    // Nothing below the horizon line is sky.
    let contour: Vec<Option<f64>> = (0..w).map(|x| if far[x] { (0..h).find(|&y| sil[y * w + x] == ground).map(|y| y as f64) } else { None }).collect();
    let line = horizon_line(&contour);
    for (x, row) in line.iter().enumerate() {
        let Some(c) = row else { continue };
        for y in (c.ceil().max(0.0) as usize)..h {
            let k = y * w + x;
            if covered[k] {
                sil[k] = ground;
            }
        }
    }
    moved
}

/// The horizon line through every column from the far columns' contour
/// rows (`Some` on a far column): linear between the nearest far column on
/// each side, the nearest one alone toward a frame end, none without any
/// far column.
pub(super) fn horizon_line(contour: &[Option<f64>]) -> Vec<Option<f64>> {
    let n = contour.len();
    let mut left = vec![None; n];
    let mut last = None;
    for (x, c) in contour.iter().enumerate() {
        if let Some(c) = c {
            last = Some((x, *c));
        }
        left[x] = last;
    }
    let mut out = vec![None; n];
    let mut next: Option<(usize, f64)> = None;
    for (x, c) in contour.iter().enumerate().rev() {
        if let Some(c) = c {
            next = Some((x, *c));
        }
        out[x] = match (left[x], next) {
            (Some((xl, cl)), Some((xr, cr))) if xr > xl => Some(cl + (cr - cl) * (x - xl) as f64 / (xr - xl) as f64),
            (Some((_, c)), _) | (None, Some((_, c))) => Some(c),
            (None, None) => None,
        };
    }
    out
}

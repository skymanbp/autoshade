//! Fill photos (contract Block 2, step 2; `r4_prep.py`, the fill frame): more
//! photos of B's moment that reach where B does not, placed into ONE layer
//! with B before any later stage reads it.
//!
//! Each fill photo is put on A's frame by block 1 ([`super::align`]) on its
//! own — a photo that block 1 refuses is left out, its refusal kept — and
//! then matched onto the layer so far over their overlap:
//!
//! 1. **Gain**: a smooth per-channel gain field `blur(D)/blur(F)` over the
//!    overlap (masked sums on 16 px cells, a Gaussian of 300 px of a
//!    9568 px frame), carried into the fill-only part by the same blur.
//! 2. **Shift**: tile NCC of log luminance (128 px tiles every 64 px, a
//!    ±16 px search, peaks over 0.8 off the search edge, over the whole
//!    overlap), smoothed into a shift field by a normalised Gaussian of
//!    250 px (1000 px where 250 leaves a cell without weight), and the fill
//!    resampled by it bicubically — kept only when the tiles, measured
//!    again, sit no farther apart in the median than before. The tile shifts
//!    before and after are reported over every accepted tile.
//! 3. **Seam**: a minimum-cost path through the overlap along the layer's
//!    coverage edge on the side the fill supplies (within 24–600 px of that
//!    edge), cost `|log L_D − log L_F|` blurred at 2 px, one column (or row)
//!    of change per step, on a 4× decimated grid; the two are feathered
//!    across it over `2·ceil(p90 residual) + 4` px, at least 8.
//!
//! The layer takes the fill only beyond the seam and where it has no pixel
//! of its own: later photos reach only where earlier ones do not. All px
//! constants are px of a 9568 px frame, scaled to A's.

use rayon::prelude::*;

use super::align::img::median;
use super::align::fringe::cubic;
use super::align::tiles::{ncc_surface, peak_parabolic};
use super::pixel::{blur, cell_bilinear, enc, lin, lum121, quantile};
use super::types::{Aligned, Frame, Spread};

/// The gain field's and the shift field's grid cell, px.
const CELL: usize = 16;

/// What one fill photo added to the layer.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize)]
pub struct FillReport {
    /// Its place among the fill photos, from 0.
    pub photo: usize,
    /// The share of A's frame it supplied (its weight in the layer).
    pub supplied: f32,
    /// The pixels it newly covers, as a share of A's frame.
    pub newly_covered: f32,
    /// The per-channel gain's median over the overlap.
    pub gain_median: [f32; 3],
    /// The tile shifts between it and the layer before and after the shift
    /// field, A's full-resolution px, over every tile accepted (after: the
    /// unrefined numbers again when the field was not kept).
    pub shift_before: Spread,
    pub shift_after: Spread,
    /// The tiles accepted before (the shift field rests on them) and after.
    pub tiles: usize,
    pub tiles_after: usize,
    /// Whether the shift field was kept: only when it leaves the two no
    /// farther apart in the median.
    pub refined: bool,
    /// Its own placement on A by block 1: the area's tier, the skyline's
    /// tile residual (A's full-resolution px) and the share of A's skyline
    /// measured.
    pub align_tier: Option<super::types::Tier>,
    pub skyline: Spread,
    pub skyline_measured: f32,
    /// The seam's feather, px, and which side of the layer it was on.
    pub feather_px: f32,
    pub side: &'static str,
}

/// px of a 9568 px frame at A's scale.
fn scaled(px: f32, w: usize, h: usize) -> f32 {
    px * w.max(h) as f32 / 9568.0
}

/// A cell grid's per-channel masked sums of linear light.
fn cell_sums(f: &Frame, on: &dyn Fn(usize) -> bool, cw: usize, ch: usize) -> [Vec<f32>; 3] {
    let mut s: [Vec<f32>; 3] = std::array::from_fn(|_| vec![0.0; cw * ch]);
    for k in 0..f.w * f.h {
        if on(k) {
            let c = ((k / f.w) / CELL) * cw + (k % f.w) / CELL;
            let z = lin(f.px[k]);
            for ch_ in 0..3 {
                s[ch_][c] += z[ch_];
            }
        }
    }
    s
}

/// The log luminance of `f` at `k`, floored.
fn log_lum(f: &Frame, k: usize) -> f32 {
    lum121(lin(f.px[k])).max(1e-6).ln()
}

/// The tile shifts of `f` against `d` over `ov` (module docs, step 2):
/// `(centre x, centre y, dx, dy)` in px.
fn tile_shifts(d: &Frame, f: &Frame, ov: &[bool], tile: usize, step: usize, search: usize, every: usize) -> Vec<(f32, f32, f32, f32)> {
    let (w, h) = (d.w, d.h);
    let mut starts = Vec::new();
    let mut y = search;
    while y + tile + search <= h {
        let mut x = search;
        while x + tile + search <= w {
            starts.push((x, y));
            x += step;
        }
        y += step;
    }
    starts
        .into_par_iter()
        .enumerate()
        .filter(|(i, _)| i % every == 0)
        .filter_map(|(_, (x, y))| {
            let win = tile + 2 * search;
            let (x0, y0) = (x - search, y - search);
            for j in 0..win {
                for i in 0..win {
                    if !ov[(y0 + j) * w + x0 + i] {
                        return None;
                    }
                }
            }
            let a: Vec<f32> = (0..tile * tile).map(|q| log_lum(d, (y + q / tile) * w + x + q % tile)).collect();
            let mean = a.iter().sum::<f32>() / a.len() as f32;
            if (a.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / a.len() as f32).sqrt() < 1e-3 {
                return None;
            }
            let b: Vec<f32> = (0..win * win).map(|q| log_lum(f, (y0 + q / win) * w + x0 + q % win)).collect();
            let r = ncc_surface(&a, tile, &b, search);
            let (pk, dx, dy, edge) = peak_parabolic(&r, search);
            (pk > 0.8 && !edge).then_some(((x + tile / 2) as f32, (y + tile / 2) as f32, dx as f32, dy as f32))
        })
        .collect()
}

/// `px` (a `w × h` frame, encoded) read at `(x, y)` (pixel centres at whole
/// numbers) bicubically in linear light — Catmull-Rom, the first warp's
/// kernel, the script's INTER_CUBIC — the border replicated. A bilinear read
/// keeps a quarter of the noise's variance where it lands half-way between
/// pixels and all of it on them, a grid in the noise at the warp's beat that
/// the noise floor then reads; this kernel keeps 0.41 of it there.
pub(super) fn resample_cubic(px: &[[f32; 3]], w: usize, h: usize, x: f32, y: f32) -> [f32; 3] {
    let (x, y) = (x.clamp(0.0, (w - 1) as f32), y.clamp(0.0, (h - 1) as f32));
    let (ix, iy) = (x.floor() as i64, y.floor() as i64);
    let (wx, wy) = (cubic(x - ix as f32), cubic(y - iy as f32));
    let mut acc = [0.0f32; 3];
    for (j, wyj) in wy.iter().enumerate() {
        let yy = (iy + j as i64 - 1).clamp(0, h as i64 - 1) as usize;
        for (i, wxi) in wx.iter().enumerate() {
            let xx = (ix + i as i64 - 1).clamp(0, w as i64 - 1) as usize;
            let z = lin(px[yy * w + xx]);
            for c in 0..3 {
                acc[c] += wyj * wxi * z[c];
            }
        }
    }
    enc(acc.map(|v| v.clamp(0.0, 1.0)))
}

fn spread(v: &[f32]) -> Spread {
    if v.is_empty() {
        return Spread::default();
    }
    let mut v = v.to_vec();
    let mut w = v.clone();
    Spread { n: v.len(), median: quantile(&mut v, 0.5), p90: quantile(&mut w, 0.9) }
}

/// Which side of the layer the fill supplies most: where the fill covers
/// and the layer does not, the bounding side nearest to it.
fn side_of(layer_cov: &[bool], fill_cov: &[bool], w: usize, h: usize) -> &'static str {
    let (mut sx, mut sy, mut n) = (0.0f64, 0.0f64, 0.0f64);
    for k in 0..w * h {
        if fill_cov[k] && !layer_cov[k] {
            sx += (k % w) as f64;
            sy += (k / w) as f64;
            n += 1.0;
        }
    }
    if n == 0.0 {
        return "none";
    }
    let (cx, cy) = (sx / n / w as f64 - 0.5, sy / n / h as f64 - 0.5);
    if cx.abs() >= cy.abs() {
        if cx < 0.0 { "left" } else { "right" }
    } else if cy < 0.0 {
        "top"
    } else {
        "bottom"
    }
}

/// Merge the fill photo `fill` (on A's frame) into `layer` (module docs);
/// `None` when the two do not overlap.
pub(super) fn merge(layer: &mut Aligned, fill: Aligned, photo: usize) -> Option<FillReport> {
    let (w, h) = (layer.b_on_a.w, layer.b_on_a.h);
    let Aligned { b_on_a: mut f, covered: fcov, .. } = fill;
    let ov: Vec<bool> = layer.covered.iter().zip(&fcov).map(|(a, b)| *a && *b).collect();
    let n_ov = ov.iter().filter(|&&v| v).count();
    let newly = (0..w * h).filter(|&k| fcov[k] && !layer.covered[k]).count();
    if n_ov < (w * h) / 1000 || newly == 0 {
        return None;
    }
    let side = side_of(&layer.covered, &fcov, w, h);
    // 1. Gain.
    let (cw, ch) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let on = |k: usize| ov[k];
    let (sd, sf) = (cell_sums(&layer.b_on_a, &on, cw, ch), cell_sums(&f, &on, cw, ch));
    let sigma = scaled(300.0, w, h) / CELL as f32;
    let gain: [Vec<f32>; 3] = std::array::from_fn(|c| {
        let (nd, nf) = (blur(&sd[c], cw, ch, sigma), blur(&sf[c], cw, ch, sigma));
        let total = (sd[c].iter().sum::<f32>() / sf[c].iter().sum::<f32>().max(1e-12)).max(1e-6);
        nd.iter().zip(&nf).map(|(a, b)| if *b > 1e-9 && *a > 1e-9 { a / b } else { total }).collect()
    });
    let mut gmed = [0.0f32; 3];
    for (c, g) in gmed.iter_mut().enumerate() {
        let vals: Vec<f64> = (0..w * h).step_by(97).filter(|&k| ov[k]).map(|k| cell_bilinear(&gain[c], cw, ch, CELL as f32, k % w, k / w) as f64).collect();
        *g = median(&vals) as f32;
    }
    f.px.par_iter_mut().enumerate().for_each(|(k, p)| {
        if fcov[k] {
            let (x, y) = (k % w, k / w);
            let z = lin(*p);
            *p = enc(std::array::from_fn(|c| z[c] * cell_bilinear(&gain[c], cw, ch, CELL as f32, x, y)));
        }
    });
    // Lines run across the seam: rows for a left or right fill, columns for
    // a top or bottom one; `at(line, pos)` is the pixel, `pos` counted from
    // the fill's side; `edges[line]` the layer's first covered pixel.
    let transposed = matches!(side, "top" | "bottom");
    let reversed = matches!(side, "right" | "bottom");
    let (lines, len) = if transposed { (w, h) } else { (h, w) };
    let at = |line: usize, pos: usize| -> usize {
        let pos = if reversed { len - 1 - pos } else { pos };
        if transposed { pos * w + line } else { line * w + pos }
    };
    let edges: Vec<Option<usize>> = (0..lines).map(|line| (0..len).find(|&p| layer.covered[at(line, p)])).collect();
    let (lo, hi) = (scaled(24.0, w, h) as usize, scaled(600.0, w, h) as usize);
    // 2. Shift, from tiles over the whole overlap, as the script reads them.
    let tile = (scaled(128.0, w, h).round() as usize).max(16);
    let step = (tile / 2).max(8);
    let search = (scaled(16.0, w, h).round() as usize).max(4);
    let before = tile_shifts(&layer.b_on_a, &f, &ov, tile, step, search, 1);
    let shift_before = spread(&before.iter().map(|t| t.2.hypot(t.3)).collect::<Vec<_>>());
    let mut tiles = before.len();
    let mut refined: Option<(Spread, usize)> = None;
    if !before.is_empty() {
        let (mut fx, mut fy, mut fw) = (vec![0.0f32; cw * ch], vec![0.0f32; cw * ch], vec![0.0f32; cw * ch]);
        for &(x, y, dx, dy) in &before {
            let c = ((y as usize).min(h - 1) / CELL) * cw + (x as usize).min(w - 1) / CELL;
            fx[c] += dx;
            fy[c] += dy;
            fw[c] += 1.0;
        }
        // The script's normalised convolution: 250 px, or 1000 px when 250
        // leaves a cell without weight; the field is the blurred shifts
        // over the blurred weights (floored at 1e-6) either way.
        let mut sg = scaled(250.0, w, h) / CELL as f32;
        let mut den = blur(&fw, cw, ch, sg);
        if !den.iter().all(|&d| d > 1e-4) {
            sg = scaled(1000.0, w, h) / CELL as f32;
            den = blur(&fw, cw, ch, sg);
        }
        let (bx, by) = (blur(&fx, cw, ch, sg), blur(&fy, cw, ch, sg));
        let field = |b: &[f32]| -> Vec<f32> { b.iter().zip(&den).map(|(a, d)| a / d.max(1e-6)).collect() };
        let (gx, gy) = (field(&bx), field(&by));
        let src = f.px.clone();
        let sample = |x: f32, y: f32| resample_cubic(&src, w, h, x, y);
        f.px.par_iter_mut().enumerate().for_each(|(k, p)| {
            if fcov[k] {
                let (x, y) = (k % w, k / w);
                let (dx, dy) = (cell_bilinear(&gx, cw, ch, CELL as f32, x, y), cell_bilinear(&gy, cw, ch, CELL as f32, x, y));
                *p = sample(x as f32 + dx, y as f32 + dy);
            }
        });
        // Measured again over every tile; a shift field that leaves the
        // two farther apart in the median than before is not kept.
        let after = tile_shifts(&layer.b_on_a, &f, &ov, tile, step, search, 1);
        let shift_after = spread(&after.iter().map(|t| t.2.hypot(t.3)).collect::<Vec<_>>());
        if shift_after.n > 0 && shift_after.median <= shift_before.median {
            refined = Some((shift_after, after.len()));
        } else {
            f.px = src;
        }
    } else {
        tiles = 0;
    }
    let refined_ok = refined.is_some();
    let (shift_after, tiles_after) = refined.unwrap_or((shift_before, tiles));
    // 3. Seam, along the layer's coverage edge on the fill's side.
    let feather = (2.0 * shift_after.p90.ceil() + 4.0).max(8.0);
    let dec = 4usize;
    let cols = len.div_ceil(dec);
    let cost_px = |k: usize| (log_lum(&layer.b_on_a, k) - log_lum(&f, k)).abs();
    let costs: Vec<Vec<f64>> = (0..lines)
        .into_par_iter()
        .map(|line| {
            let edge = edges[line];
            let raw: Vec<f32> = (0..len).map(|p| if ov[at(line, p)] { cost_px(at(line, p)) } else { 0.0 }).collect();
            let sm = blur(&raw, len, 1, 2.0);
            (0..cols)
                .map(|c| {
                    let p = (c * dec + dec / 2).min(len - 1);
                    match edge {
                        Some(e) if p >= e + lo && p <= e + hi && ov[at(line, p)] => sm[p] as f64,
                        _ => 1e3,
                    }
                })
                .collect()
        })
        .collect();
    let mut acc = costs[0].clone();
    let mut back = vec![vec![0i8; cols]; lines];
    for line in 1..lines {
        let prev = acc.clone();
        for c in 0..cols {
            let (mut best, mut bk) = (prev[c], 0i8);
            if c > 0 && prev[c - 1] < best {
                (best, bk) = (prev[c - 1], -1);
            }
            if c + 1 < cols && prev[c + 1] < best {
                (best, bk) = (prev[c + 1], 1);
            }
            acc[c] = best + costs[line][c];
            back[line][c] = bk;
        }
    }
    let mut path = vec![0usize; lines];
    path[lines - 1] = (0..cols).min_by(|&a, &b| acc[a].total_cmp(&acc[b])).unwrap_or(0);
    for line in (1..lines).rev() {
        path[line - 1] = (path[line] as i64 + back[line][path[line]] as i64).clamp(0, cols as i64 - 1) as usize;
    }
    // The layer's weight across the seam (1 = the layer), the fill where the
    // layer has no pixel.
    let mut supplied = 0.0f64;
    let mut px = std::mem::take(&mut layer.b_on_a.px);
    for line in 0..lines {
        // A line whose band held nothing to compare keeps the seam inside
        // its band all the same, so the fill never reaches past it.
        let seam = match edges[line] {
            Some(e) => (path[line] * dec + dec / 2).clamp(e + lo, e + hi) as f32,
            None => 0.0,
        };
        for pos in 0..len {
            let k = at(line, pos);
            if !fcov[k] {
                continue;
            }
            let wl = if layer.covered[k] { ((pos as f32 - seam) / feather + 0.5).clamp(0.0, 1.0) } else { 0.0 };
            if wl < 1.0 {
                let (zd, zf) = (lin(px[k]), lin(f.px[k]));
                px[k] = enc(std::array::from_fn(|c| wl * zd[c] + (1.0 - wl) * zf[c]));
                supplied += (1.0 - wl) as f64;
            }
        }
    }
    layer.b_on_a.px = px;
    for (c, fc) in layer.covered.iter_mut().zip(&fcov) {
        *c |= *fc;
    }
    let frame = (w * h) as f32;
    Some(FillReport { photo, supplied: supplied as f32 / frame, newly_covered: newly as f32 / frame, gain_median: gmed, shift_before, shift_after, tiles, tiles_after, refined: refined_ok, align_tier: None, skyline: Spread::default(), skyline_measured: 0.0, feather_px: feather, side })
}

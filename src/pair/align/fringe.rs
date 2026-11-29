//! B's lateral colour and the warp of B onto A's frame.
//!
//! The master's pixels carry no lateral-colour correction: a RAW's master is
//! developed through `BasePart::master_recipe`, a default recipe with only
//! the profile and Look set (`render/canvas.rs`), whose lens profile is empty
//! and whose `ca_r`, `ca_b` and `auto_lateral_ca` are off (`recipe.rs`), so
//! `render::lens::with_auto_lateral_ca` returns at its first test and
//! `geometry_profile` finds nothing to apply. So B's red and blue are
//! corrected here, as the prototype corrects the dusk frame (`r4_ca.py`):
//! one radial scale per channel against green, about the frame's centre,
//! estimated from the frame and applied inside the warp.
//!
//! The prototype estimated on the raw photosite planes, where no demosaic
//! mixes the channels; a master has been demosaiced, so here the estimate
//! reads the demosaiced channels (in linear light).
//!
//! Why not `stack::align::warp_rgb`: it reads a frame of the destination's
//! own size through a 2-D warp, bilinear, one shared position for the three
//! channels. B has its own size, the contract warps it cubic, and each
//! channel is read at its own radial scale.

use rayon::prelude::*;

use super::img::{bandpass, lin, Plane};
use super::model::Model;
use crate::pair::LateralColour;
use super::tiles::{ncc_surface, shift_info};
use crate::pair::Frame;

/// B's red and blue radial scales against green (`r4_ca.py`): per tile the
/// band-passed green found in red (and in blue) by NCC with its information
/// matrix, kept when the peak is over 0.6; the model `d = (s − 1)(p − C)`
/// solved by information-weighted least squares with three Huber passes
/// (1.345 × the residuals' MAD scale). `None` when fewer than 12 tiles
/// measure a channel.
pub(crate) fn lateral_colour(b: &Frame) -> Option<LateralColour> {
    let (w, h) = (b.w, b.h);
    let long = w.max(h) as f64;
    // The prototype's 128 px tiles, ±4 px search and DoG 1/3 px were half
    // resolution of a 9568 px frame; here in this frame's px.
    let k = long / 4784.0;
    let tile = (((128.0 * k) / 8.0).round() as usize * 8).clamp(32, 256);
    let search = ((4.0 * k).round() as usize).max(4);
    let (s1, s2) = ((k as f32).max(1.0), 3.0 * (k as f32).max(1.0));
    let margin = (3.0 * s2).ceil() as usize + search;
    let span = tile + 2 * margin;
    if w < span + 2 || h < span + 2 {
        return None;
    }
    let (nx, ny) = (((w - span) / tile).clamp(1, 24), ((h - span) / tile).clamp(1, 16));
    let c = [w as f64 * 0.5, h as f64 * 0.5];
    // Tile origins evenly over the frame, edges included.
    let at = |i: usize, n: usize, room: usize| if n == 1 { room / 2 } else { i * room / (n - 1) };
    let spots: Vec<(usize, usize)> = (0..ny).flat_map(|j| (0..nx).map(move |i| (at(i, nx, w - span), at(j, ny, h - span)))).collect();
    // Per tile, per channel (red, blue): the offset from B's centre, the
    // shift found and its information matrix.
    type Meas = Option<([f64; 2], [f64; 2], [[f64; 2]; 2])>;
    let meas: Vec<[Meas; 2]> = spots
        .par_iter()
        .map(|&(x0, y0)| {
            let plane = |ch: usize| {
                let v = (y0..y0 + span).flat_map(|y| (x0..x0 + span).map(move |x| lin(b.px[y * w + x][ch]))).collect();
                bandpass(&Plane::new(span, span, v), s1, s2)
            };
            let g = plane(1);
            let tmpl: Vec<f32> = (margin..margin + tile).flat_map(|y| (margin..margin + tile).map(move |x| (y, x))).map(|(y, x)| g.at(x, y)).collect();
            let p = [x0 as f64 + margin as f64 + tile as f64 * 0.5, y0 as f64 + margin as f64 + tile as f64 * 0.5];
            [0usize, 2].map(|ch| {
                let pl = plane(ch);
                let o = margin - search;
                let win: Vec<f32> = (o..o + tile + 2 * search).flat_map(|y| (o..o + tile + 2 * search).map(move |x| (y, x))).map(|(y, x)| pl.at(x, y)).collect();
                let r = ncc_surface(&tmpl, tile, &win, search);
                let (dx, dy, pk, wm, edge) = shift_info(&r, search);
                (!edge && pk > 0.6 && wm[0][0] + wm[1][1] > 0.0).then_some(([p[0] - c[0], p[1] - c[1]], [dx, dy], wm))
            })
        })
        .collect();
    let solve = |ch: usize| -> Option<(f64, f64, usize)> {
        let pts: Vec<_> = meas.iter().filter_map(|m| m[ch]).collect();
        if pts.len() < 12 {
            return None;
        }
        let mut hub = vec![1.0f64; pts.len()];
        let mut kappa = 0.0;
        let mut se = f64::NAN;
        for _ in 0..3 {
            let (mut num, mut den) = (0.0, 0.0);
            for ((r, d, wm), hw) in pts.iter().zip(&hub) {
                let wr = [wm[0][0] * r[0] + wm[0][1] * r[1], wm[1][0] * r[0] + wm[1][1] * r[1]];
                num += hw * (wr[0] * d[0] + wr[1] * d[1]);
                den += hw * (wr[0] * r[0] + wr[1] * r[1]);
            }
            if den <= 0.0 {
                return None;
            }
            kappa = num / den;
            let res: Vec<f64> = pts.iter().map(|(r, d, _)| (d[0] - kappa * r[0]).hypot(d[1] - kappa * r[1])).collect();
            let med = super::img::median(&res);
            let mad = super::img::median(&res.iter().map(|v| (v - med).abs()).collect::<Vec<_>>());
            let scale = (1.4826 * mad).max(1e-9);
            hub = res.iter().map(|&e| if e <= 1.345 * scale { 1.0 } else { 1.345 * scale / e }).collect();
            let s2 = res.iter().zip(&hub).map(|(e, hw)| hw * e * e).sum::<f64>() / (pts.len() as f64 - 1.0).max(1.0);
            se = (s2 / den).sqrt();
        }
        Some((1.0 + kappa, se, pts.len()))
    };
    let (r, bl) = (solve(0)?, solve(1)?);
    Some(LateralColour { s_r: r.0, s_b: bl.0, se_r: r.1, se_b: bl.1, tiles_r: r.2, tiles_b: bl.2 })
}

/// Catmull-Rom weights at fraction `t`.
pub(crate) fn cubic(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [(-t3 + 2.0 * t2 - t) * 0.5, (3.0 * t3 - 5.0 * t2 + 2.0) * 0.5, (-3.0 * t3 + 4.0 * t2 + t) * 0.5, (t3 - t2) * 0.5]
}

/// B on A's frame: every A pixel's centre through `model` (frame px of both)
/// to B, each channel read there at its radial scale about B's centre
/// (`scales` = R, G, B; G is 1), bicubic in LINEAR light and encoded back. A
/// pixel is covered only where every channel's 4 × 4 support lies inside B;
/// elsewhere it keeps A's own pixel. The one full-size buffer made is the
/// output: B is read in place.
pub(crate) fn warp(a: &Frame, b: &Frame, model: &Model, scales: [f64; 3]) -> (Vec<[f32; 3]>, Vec<bool>) {
    let (wa, wb, hb) = (a.w, b.w, b.h);
    let cb = [wb as f64 * 0.5, hb as f64 * 0.5];
    let mut out = vec![[0.0f32; 3]; a.w * a.h];
    let mut cov = vec![false; a.w * a.h];
    out.par_chunks_mut(wa).zip(cov.par_chunks_mut(wa)).enumerate().for_each(|(y, (row, crow))| {
        for x in 0..wa {
            let q = model.map(x as f64 + 0.5, y as f64 + 0.5);
            let mut px = [0.0f32; 3];
            let mut ok = true;
            for (ch, &s) in scales.iter().enumerate() {
                let u = cb[0] + s * (q[0] - cb[0]) - 0.5;
                let v = cb[1] + s * (q[1] - cb[1]) - 0.5;
                if !(u >= 1.0 && v >= 1.0 && u < wb as f64 - 2.0 && v < hb as f64 - 2.0) {
                    ok = false;
                    break;
                }
                let (ix, iy) = (u.floor() as usize, v.floor() as usize);
                let (wx, wy) = (cubic((u - ix as f64) as f32), cubic((v - iy as f64) as f32));
                let mut acc = 0.0f32;
                for (j, wyj) in wy.iter().enumerate() {
                    let row_b = &b.px[(iy + j - 1) * wb..];
                    let mut r = 0.0f32;
                    for (i, wxi) in wx.iter().enumerate() {
                        r += wxi * lin(row_b[ix + i - 1][ch]);
                    }
                    acc += wyj * r;
                }
                px[ch] = crate::render::linear_to_srgb(acc.clamp(0.0, 1.0));
            }
            let k = y * wa + x;
            if ok {
                row[x] = px;
                crow[x] = true;
            } else {
                row[x] = a.px[k];
            }
        }
    });
    (out, cov)
}

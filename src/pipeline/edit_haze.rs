//! The haze: the air between the sky's selection and the land below it.
//!
//! The sky segmenter stops where it stops being sure, and over a far horizon
//! that is above a band of bright, edgeless air (the canyon of 2026-11-23:
//! the sky's cut ends at 9 % of the height, the far mesas stand at 11 to
//! 15 %, and the air between belongs to neither). Every selection of the far
//! land the model made — a gradient, an ellipse, an object at points, all of
//! them leaving out the sky — took that air in, and light meant for the
//! mesas lit the air behind them; a darkened sky stopped above it and left a
//! pale strip with a hard top. The haze belongs to the sky: the session
//! joins it to every sky selection and keeps every land mask out of it
//! (`EditSession::refine_cut`, `EditSession::keep_land_out_of_haze`).
//!
//! It is read per COLUMN, from the sky cut's bottom down: through photograph
//! with no line in it ([`dose::SEAM_EDGE`]), of the sky's own hue and
//! colourfulness ([`HAZE_COLOUR`] in a* b*) and no darker than the sky's
//! bottom by more than [`HAZE_DARKER`] — air brightens toward the horizon,
//! distant land is darker than the sky above it (the road's hazy blue range
//! has the sky's hue and reads 10 L* and more below it, and is no haze).
//! Where a column stops on a line it ends hard, on the land's own edge; where
//! it stops on colour it fades over [`HAZE_RAMP`] of the height.

use image::{DynamicImage, GrayImage};

use super::dose;

/// The raster path a `haze` exclusion carries until the session binds it to
/// the photo's haze (`Applied::bind_bitmap`).
pub const HAZE_PLACEHOLDER: &str = "<haze>";

/// The least share of the frame a haze must hold to be offered.
pub const HAZE_MIN_SHARE: f32 = 0.002;

/// The most of the frame a haze may hold: a band of air under the sky, not
/// the land. A frame with no edges below its sky is featureless, not hazy,
/// and reads as none (the canyon's haze holds under 1 %).
pub const HAZE_MAX_SHARE: f32 = 0.05;

/// How far (in a* b*) from the sky's own colour at its bottom the air may be.
pub const HAZE_COLOUR: f32 = 10.0;

/// How much darker (L*) than the sky's bottom the air may be: the canyon's
/// haze reads up to 5 below it, the road's hazy range 10 and more.
pub const HAZE_DARKER: f32 = 6.0;

/// The tallest a column of haze may be, as a share of the height.
pub const HAZE_TALLEST: f32 = 0.08;

/// The fade of a column that stops on colour, as a share of the height.
pub const HAZE_RAMP: f32 = 0.01;

/// The haze under `sky` (a soft mask at `frame`'s size), read at the dose's
/// size: its soft mask at `frame`'s size and its span `[left, top, right,
/// bottom]`, or `None` when it holds less than [`HAZE_MIN_SHARE`] or more
/// than [`HAZE_MAX_SHARE`].
pub(crate) fn haze_of(frame: &DynamicImage, sky: &GrayImage) -> Option<(GrayImage, [f32; 4])> {
    let (fw, fh) = (frame.width(), frame.height());
    if sky.dimensions() != (fw, fh) || fw < 8 || fh < 8 {
        return None;
    }
    let scale = (dose::DOSE_EDGE as f32 / fw.max(fh) as f32).min(1.0);
    let (w, h) = (((fw as f32 * scale).round() as usize).max(8), ((fh as f32 * scale).round() as usize).max(8));
    let small = frame.resize_exact(w as u32, h as u32, image::imageops::FilterType::Triangle);
    let lab = crate::advisor::look::lab_of_image(&small.to_rgb8());
    let sky_small = image::imageops::resize(sky, w as u32, h as u32, image::imageops::FilterType::Triangle);
    let inside: Vec<bool> = sky_small.pixels().map(|p| p.0[0] >= 128).collect();
    let r = ((0.005 * w as f32).ceil() as usize).max(2);
    let l: Vec<f32> = lab.iter().map(|p| p[0]).collect();
    let range = dose::local_range(&l, w, h, r);
    let tallest = ((HAZE_TALLEST * h as f32) as usize).max(1);
    let ramp = ((HAZE_RAMP * h as f32) as usize).max(1);
    // Each column's band: from the row under the sky's bottom to the row it
    // stops at, and whether it stopped on the land's own edge.
    let mut runs: Vec<Option<(usize, usize, bool)>> = vec![None; w];
    for x in 0..w {
        // The sky's bottom in this column: the end of its run from the top.
        let Some(top) = (0..h).find(|&y| inside[y * w + x]) else { continue };
        let mut y0 = top;
        while y0 + 1 < h && inside[(y0 + 1) * w + x] {
            y0 += 1;
        }
        // The sky's own colour just above its bottom, a ring-wide patch.
        let (mut sum, mut n) = ([0.0f32; 3], 0usize);
        for yy in y0.saturating_sub(r)..=y0 {
            for xx in x.saturating_sub(r)..=(x + r).min(w - 1) {
                if inside[yy * w + xx] {
                    for c in 0..3 {
                        sum[c] += lab[yy * w + xx][c];
                    }
                    n += 1;
                }
            }
        }
        let sky_colour = sum.map(|s| s / n.max(1) as f32);
        let mut y = y0 + 1;
        let mut on_edge = false;
        while y < h && y <= y0 + tallest {
            let p = lab[y * w + x];
            if range[y * w + x] >= dose::SEAM_EDGE {
                on_edge = true;
                break;
            }
            let hue = ((p[1] - sky_colour[1]).powi(2) + (p[2] - sky_colour[2]).powi(2)).sqrt();
            if hue >= HAZE_COLOUR || p[0] < sky_colour[0] - HAZE_DARKER {
                break;
            }
            y += 1;
        }
        runs[x] = Some((y0, y, on_edge));
    }
    // No step between neighbouring columns: a column's band ends at most a
    // ring width (`r`, the seam guard's own) below where either neighbour's
    // ends, cut back where it is deeper — the fogged snow peaks of
    // 2026-11-24 ran some columns 8 % down the white slope beside columns
    // that stopped at its top, and the darkened sky showed vertical steps.
    // A column cut back no longer ends on its own edge, so it fades.
    let mut end: Vec<Option<usize>> = runs.iter().map(|c| c.map(|(_, y, _)| y)).collect();
    for x in 1..w {
        if let (Some(e), Some(prev)) = (end[x], end[x - 1]) {
            end[x] = Some(e.min(prev + r));
        }
    }
    for x in (0..w.saturating_sub(1)).rev() {
        if let (Some(e), Some(next)) = (end[x], end[x + 1]) {
            end[x] = Some(e.min(next + r));
        }
    }
    let mut haze = vec![0.0f32; w * h];
    for x in 0..w {
        let (Some((y0, stop, edge)), Some(y)) = (runs[x], end[x]) else { continue };
        let y = y.max(y0 + 1);
        let on_edge = edge && y == stop;
        for yy in y0 + 1..y {
            haze[yy * w + x] = 1.0;
        }
        if !on_edge {
            for i in 0..ramp.min(y.saturating_sub(y0 + 1)) {
                let yy = y - 1 - i;
                haze[yy * w + x] = haze[yy * w + x].min((i + 1) as f32 / (ramp + 1) as f32);
            }
        }
    }
    // Columns stop a row apart from their neighbours: smoothed sideways over
    // a few ring widths, the band's lower end is a line, not a comb (the
    // canyon's first replay showed streaks where columns stopped on colour).
    let haze = sideways(&haze, w, h, 2 * r);
    let count = haze.iter().filter(|&&v| v >= 0.5).count();
    if (count as f32) < HAZE_MIN_SHARE * (w * h) as f32 || (count as f32) > HAZE_MAX_SHARE * (w * h) as f32 {
        return None;
    }
    let (mut l0, mut t0, mut r0, mut b0) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for (i, _) in haze.iter().enumerate().filter(|(_, v)| **v >= 0.5) {
        let (x, y) = (i % w, i / w);
        (l0, t0, r0, b0) = (l0.min(x), t0.min(y), r0.max(x), b0.max(y));
    }
    let span = [l0 as f32 / w as f32, t0 as f32 / h as f32, (r0 + 1) as f32 / w as f32, (b0 + 1) as f32 / h as f32];
    let mask_small = GrayImage::from_fn(w as u32, h as u32, |x, y| image::Luma([(haze[y as usize * w + x as usize] * 255.0).round() as u8]));
    Some((image::imageops::resize(&mask_small, fw, fh, image::imageops::FilterType::Triangle), span))
}

/// The air raster: the sky's selection (`sky`, soft) and its haze band
/// (`band`, the same size) with no dip between them. The two are drawn at
/// different sizes — the band at the dose's, from the row under the sky's
/// HALF point; the sky's soft edge at the frame's — and their plain union
/// fell to about half along the sky's contour: the darkened fog of
/// 2026-11-24 kept a bright line around the snow peaks, a contour of its
/// own. Per column, a pixel between the sky above it and the band below it
/// holds at least the lesser of the most of the sky above and the most of
/// the band below.
pub(crate) fn join_band(band: &GrayImage, sky: &GrayImage) -> GrayImage {
    let (w, h) = band.dimensions();
    let mut out = GrayImage::new(w, h);
    for x in 0..w {
        let (mut above, mut below) = (vec![0u8; h as usize], vec![0u8; h as usize]);
        let mut most = 0u8;
        for y in 0..h {
            most = most.max(sky.get_pixel(x, y).0[0]);
            above[y as usize] = most;
        }
        most = 0;
        for y in (0..h).rev() {
            most = most.max(band.get_pixel(x, y).0[0]);
            below[y as usize] = most;
        }
        for y in 0..h {
            let (s, b) = (sky.get_pixel(x, y).0[0], band.get_pixel(x, y).0[0]);
            out.put_pixel(x, y, image::Luma([s.max(b).max(above[y as usize].min(below[y as usize]))]));
        }
    }
    out
}

/// How near (CIE76, L* a* b*) to the sky's own colour close by a pixel at
/// the soft edge of an object's cut must be to be the sky's.
pub const SKY_MATCH: f32 = 10.0;

/// How far (a share of the width) the sky a soft pixel is matched against
/// may lie from it.
pub const SKY_REACH: f32 = 0.01;

/// `cut` (an object's soft cut at `frame`'s size) with the SKY taken out of
/// its soft pixels: a pixel the cut holds only in part, whose colour is
/// within [`SKY_MATCH`] of a pixel `sky` (its soft mask, same size) holds
/// for sure within [`SKY_REACH`], is the sky seen through the object — the
/// gaps of the sign's railing, cut with the panel and left out of the sky's
/// own cut, took the panel's red into the blue and the clouds behind them
/// (2026-11-23). Its share in the cut falls with that distance, to nothing
/// at a match. `None` when no pixel changes.
pub(crate) fn clear_of_sky(frame: &DynamicImage, sky: &GrayImage, cut: &GrayImage) -> Option<GrayImage> {
    let (w, h) = (frame.width() as usize, frame.height() as usize);
    if sky.dimensions() != (w as u32, h as u32) || cut.dimensions() != (w as u32, h as u32) {
        return None;
    }
    let lab = crate::advisor::look::lab_of_image(&frame.to_rgb8());
    let sure: Vec<bool> = sky.pixels().map(|p| p.0[0] >= 230).collect();
    let reach = ((SKY_REACH * w as f32).ceil() as usize).max(1);
    let mut out = cut.clone();
    let mut changed = false;
    for y in 0..h {
        for x in 0..w {
            let c = cut.get_pixel(x as u32, y as u32).0[0];
            if !(13..242).contains(&c) {
                continue;
            }
            let p = lab[y * w + x];
            let mut best = f32::INFINITY;
            for yy in y.saturating_sub(reach)..=(y + reach).min(h - 1) {
                for xx in x.saturating_sub(reach)..=(x + reach).min(w - 1) {
                    if sure[yy * w + xx] {
                        let q = lab[yy * w + xx];
                        best = best.min((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2));
                    }
                }
            }
            let d = best.sqrt();
            if d < SKY_MATCH {
                out.put_pixel(x as u32, y as u32, image::Luma([(f32::from(c) * d / SKY_MATCH).round() as u8]));
                changed = true;
            }
        }
    }
    changed.then_some(out)
}

/// `cut` (a sky cut's raster) joined by the air raster `air` (the sky and
/// its haze, at the frame's size): written beside the cut under a name of
/// its content (`-air-<hash>.png`), or the cut itself when already joined.
pub(crate) fn join_air(air: &str, cut: &str) -> Option<String> {
    if cut.contains("-air-") {
        return Some(cut.to_string());
    }
    let raster = image::open(cut).ok()?.to_luma8();
    let (w, h) = raster.dimensions();
    let air = image::imageops::resize(&image::open(air).ok()?.to_luma8(), w, h, image::imageops::FilterType::Triangle);
    let out = GrayImage::from_fn(w, h, |x, y| image::Luma([raster.get_pixel(x, y).0[0].max(air.get_pixel(x, y).0[0])]));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in out.as_raw() {
        hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    let to = format!("{}-air-{:08x}.png", cut.strip_suffix(".png").unwrap_or(cut), hash as u32);
    if !std::path::Path::new(&to).exists() {
        out.save(&to).ok()?;
    }
    Some(to)
}

/// The reply's mask groups that select LAND: not the engine's, not a sky
/// selection, and either kept out of a haze already (a mask that subtracts
/// an `ai-haze-` raster, the model's or an earlier session's: it was land
/// then, and the haze read on THIS render is not the one it carries) or
/// with their coverage (on `plate`, the dose's) centred, by weight, below
/// `haze_bottom` (0..1 of the height). The centre alone failed the canyon's
/// adjust (2026-11-23): its glow, cut off at the old haze, centred at 0.14
/// of the height, above the new haze's deepest column at 0.15, and the warmth
/// it was asked for went into the new haze.
pub(crate) fn land_groups(applied: &super::edit_apply::Applied, plate: &DynamicImage, haze_bottom: f32) -> anyhow::Result<Vec<usize>> {
    let now = applied.dosed(&applied.initial())?;
    let w = plate.width() as usize;
    Ok((0..applied.groups.len())
        .filter(|&g| !applied.groups[g].engine)
        .filter_map(|g| applied.groups[g].mask_index().map(|i| (g, i)))
        .filter(|&(_, i)| {
            let Some(m) = now.masks.get(i) else { return false };
            if matches!(m.mask, crate::recipe::MaskGeometry::AiMask { subtype: 2, .. }) {
                return false;
            }
            let kept_out = m.components.iter().any(|c| {
                c.mode == crate::recipe::MaskCombine::Subtract
                    && matches!(&c.geometry, crate::recipe::MaskGeometry::Bitmap { path } if path.contains("ai-haze-"))
            });
            if kept_out {
                return true;
            }
            let cov = super::edit::coverage_of(m, i, plate, &now);
            let (mut sum, mut weight) = (0.0f64, 0.0f64);
            for (k, c) in cov.iter().enumerate() {
                sum += f64::from(*c) * (k / w) as f64;
                weight += f64::from(*c);
            }
            let rows = (cov.len() / w.max(1)).max(1) as f64;
            weight > 0.0 && sum / weight / rows > f64::from(haze_bottom)
        })
        .map(|(g, _)| g)
        .collect())
}

/// The running mean of `v` (`w` x `h`) along each row over `2r+1`.
fn sideways(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; v.len()];
    for y in 0..h {
        let row = &v[y * w..(y + 1) * w];
        for x in 0..w {
            let (lo, hi) = (x.saturating_sub(r), (x + r).min(w - 1));
            out[y * w + x] = row[lo..=hi].iter().sum::<f32>() / (hi - lo + 1) as f32;
        }
    }
    out
}

//! A cut selection's edge feathered where the photograph has no edge.
//!
//! A segmenter's cut is nearly binary: its alpha falls from 1 to 0 within a
//! few pixels wherever it draws its line — along a mountain's silhouette,
//! which hides a step, and equally across featureless haze, where any edit
//! the mask carries ends in a visible line. The test is the seam guard's own
//! (`dose::Crossings::smooth`): along the contour, in tiles of 4 % of the
//! width, a crossing is smooth when the photograph's two rings a hundredth of
//! the width apart differ by less than `dose::SEAM_SMOOTH` (CIE76) — and
//! there the cut's alpha is replaced by its own blur, so the edit fades over
//! the feather instead of stopping. One test for both: the feather softens
//! exactly where the guard would read a seam. (Round 8 read smoothness over
//! the feather's whole reach instead, ±4 % of the width; a sky brightening
//! toward the horizon is never that flat, and the canyon's cut of 2026-11-23
//! was left hard in all 25 of its tiles, 6 of which the guard read as seams.)

use image::{DynamicImage, GrayImage};

use super::dose;

/// The feather's half-width, as a share of the frame's width: the sky of the
/// canyon (a ~30 ΔE edit) falls then by under 4 ΔE per hundredth of the
/// width, which the seam guard passes.
pub const FEATHER_SHARE: f32 = 0.04;

/// A box mean of `v` (`w` x `h`) over a `(2r+1)` square, separable, by
/// running sums.
fn box_mean(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let pass = |src: &[f32], len: usize, stride: usize, lines: usize, step: usize| -> Vec<f32> {
        let mut out = vec![0.0f32; src.len()];
        for line in 0..lines {
            let at = |k: usize| line * step + k * stride;
            let mut sum = 0.0f64;
            let mut n = 0usize;
            for k in 0..=r.min(len - 1) {
                sum += f64::from(src[at(k)]);
                n += 1;
            }
            for k in 0..len {
                out[at(k)] = (sum / n as f64) as f32;
                if k + r + 1 < len {
                    sum += f64::from(src[at(k + r + 1)]);
                    n += 1;
                }
                if k >= r {
                    sum -= f64::from(src[at(k - r)]);
                    n -= 1;
                }
            }
        }
        out
    };
    let rows = pass(v, w, 1, h, w);
    pass(&rows, h, w, w, 1)
}

/// `mask` (at `guide`'s size) with its alpha replaced by its own blur
/// where its contour crosses the guide smoothly (each smooth tile's weight
/// spread over a tile, so the feather fades in along the contour too);
/// `None` when no crossing is smooth. Smoothness is read where the seam
/// guard reads it, on the guide and the mask at the dose's size
/// (`dose::DOSE_EDGE`): read at the frame's own size the two disagreed, and
/// a seam the guard held was never feathered.
pub(crate) fn feather_smooth(guide: &DynamicImage, mask: &GrayImage) -> Option<GrayImage> {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    if w < 8 || h < 8 || (guide.width() as usize, guide.height() as usize) != (w, h) {
        return None;
    }
    let scale = (dose::DOSE_EDGE as f32 / w.max(h) as f32).min(1.0);
    let (sw, sh) = (((w as f32 * scale).round() as u32).max(8), ((h as f32 * scale).round() as u32).max(8));
    let small_guide = guide.resize_exact(sw, sh, image::imageops::FilterType::Triangle);
    let small_mask = image::imageops::resize(mask, sw, sh, image::imageops::FilterType::Triangle);
    let (sw, sh) = (sw as usize, sh as usize);
    let inside: Vec<bool> = small_mask.pixels().map(|p| p.0[0] >= 128).collect();
    let cross = dose::Crossings::of(&inside, sw, sh)?;
    let lab = crate::advisor::look::lab_of_image(&small_guide.to_rgb8());
    let smooth = cross.smooth(&lab, sw, sh);
    if !smooth.iter().any(|&s| s) {
        return None;
    }
    let at: Vec<f32> = (0..sw * sh).map(|i| if smooth[(i / sw / cross.tile) * cross.tw + (i % sw) / cross.tile] { 1.0 } else { 0.0 }).collect();
    let weight_small = box_mean(&at, sw, sh, cross.tile / 2);
    let weight_img = image::ImageBuffer::<image::Luma<f32>, Vec<f32>>::from_raw(sw as u32, sh as u32, weight_small)?;
    let weight = image::imageops::resize(&weight_img, w as u32, h as u32, image::imageops::FilterType::Triangle);
    let alpha: Vec<f32> = mask.pixels().map(|p| f32::from(p.0[0]) / 255.0).collect();
    let r = ((FEATHER_SHARE * w as f32).ceil() as usize).max(2);
    // Twice a box of half the width: a triangle-like ramp with no corners.
    let blurred = box_mean(&box_mean(&alpha, w, h, r / 2), w, h, r / 2);
    let out: Vec<f32> = (0..w * h).map(|i| alpha[i] + weight.as_raw()[i] * (blurred[i] - alpha[i])).collect();
    Some(GrayImage::from_fn(w as u32, h as u32, |x, y| image::Luma([(out[(y as usize) * w + x as usize] * 255.0).round().clamp(0.0, 255.0) as u8])))
}

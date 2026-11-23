//! A cut selection's edge feathered where the photograph has no edge.
//!
//! A segmenter's cut is nearly binary: its alpha falls from 1 to 0 within a
//! few pixels wherever it draws its line — along a mountain's silhouette,
//! which hides a step, and equally across featureless haze, where any edit
//! the mask carries ends in a visible line. The canyon of 2026-11-23 darkened
//! its sky by about 30 L* more than the haze below a cut drawn across smooth
//! haze, and the judge saw a hard navy band; `mask_refine::widen_smooth_
//! feather` abstained there (its crossings move more than a code over its
//! probe distance — a sky does brighten toward the horizon). Here the test is
//! the one the seam guard reads (`dose::SEAM_SMOOTH`): a crossing is smooth
//! when the photograph's two sides of it, a feather's width apart, differ by
//! less than that in CIE76 — and there the cut's alpha is replaced by its own
//! blur, so the edit fades over the feather instead of stopping.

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

/// `mask` (at `guide`'s size) with its alpha replaced by its own blur across
/// every crossing of its half-coverage contour where `guide` is smooth over
/// the feather's width; `None` when no crossing is smooth.
pub(crate) fn feather_smooth(guide: &DynamicImage, mask: &GrayImage) -> Option<GrayImage> {
    let (w, h) = (mask.width() as usize, mask.height() as usize);
    if w < 8 || h < 8 || (guide.width() as usize, guide.height() as usize) != (w, h) {
        return None;
    }
    let r = ((FEATHER_SHARE * w as f32).ceil() as usize).max(2);
    let alpha: Vec<f32> = mask.pixels().map(|p| f32::from(p.0[0]) / 255.0).collect();
    let inside: Vec<bool> = alpha.iter().map(|&a| a >= 0.5).collect();
    let outside: Vec<bool> = inside.iter().map(|v| !v).collect();
    let (near_in, near_out) = (dose::dilate(&inside, w, h, r), dose::dilate(&outside, w, h, r));
    let lab = crate::advisor::look::lab_of_image(&guide.to_rgb8());
    let channel = |c: usize| box_mean(&lab.iter().map(|p| p[c]).collect::<Vec<_>>(), w, h, r / 2);
    let means = [channel(0), channel(1), channel(2)];
    let at = |x: usize, y: usize| [means[0][y * w + x], means[1][y * w + x], means[2][y * w + x]];
    let gap = |p: [f32; 3], q: [f32; 3]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt();
    // Twice a box of half the width: a triangle-like ramp with no corners.
    let blurred = box_mean(&box_mean(&alpha, w, h, r / 2), w, h, r / 2);
    let mut out = alpha.clone();
    let mut smooth = 0usize;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !(near_in[i] && near_out[i]) {
                continue;
            }
            let here = at(x, y);
            let reach = [
                at(x.saturating_sub(r), y),
                at((x + r).min(w - 1), y),
                at(x, y.saturating_sub(r)),
                at(x, (y + r).min(h - 1)),
            ];
            if reach.iter().all(|q| gap(here, *q) < dose::SEAM_SMOOTH) {
                out[i] = blurred[i];
                smooth += 1;
            }
        }
    }
    (smooth > 0).then(|| GrayImage::from_fn(w as u32, h as u32, |x, y| image::Luma([(out[(y as usize) * w + x as usize] * 255.0).round().clamp(0.0, 255.0) as u8])))
}

//! The haze: featureless air between the sky's selection and the land below.
//!
//! The sky segmenter stops where it stops being sure, and over a far horizon
//! that is above a band of bright, edgeless air (the canyon of 2026-11-23:
//! the sky's cut ends at 10 % of the height, the far mesas stand at 11 to
//! 15 %, and the band between belongs to neither). Every selection of the far
//! land the model can make — a gradient, an ellipse, an object at points, any
//! of them leaving out the sky — takes that band in, and light meant for the
//! mesas lit the air behind them (four runs, three kinds of selection). The
//! haze is found here, offered to the model as an area with its span, and a
//! mask may leave it out (`exclude: "haze"`) as it leaves out the sky: the
//! model sees the photograph and knows a hazy mountain from the air above it,
//! which a pixel rule does not (the road's hazy peaks read the same).

use image::{DynamicImage, GrayImage};

use super::dose;

/// The raster path a `haze` exclusion carries until the session binds it to
/// the photo's haze (`Applied::bind_bitmap`).
pub const HAZE_PLACEHOLDER: &str = "<haze>";

/// The least share of the frame a haze must hold to be offered.
pub const HAZE_MIN_SHARE: f32 = 0.002;

/// The most of the frame a haze may hold: a band of air under the sky, not
/// the land. A frame with no edges below its sky is not hazy, it is
/// featureless, and reads as none (the canyon's haze holds 1.1 %).
pub const HAZE_MAX_SHARE: f32 = 0.05;

/// How far (CIE76) from the sky's own colour at its lower edge the air may
/// be and still be haze.
pub const HAZE_COLOUR: f32 = 10.0;

/// The haze under `sky` (a soft mask at `frame`'s size): the pixels joined
/// to the sky's selection through photograph with no edge in it
/// (`dose::Crossings`' own line test, [`dose::SEAM_EDGE`]) and within
/// [`HAZE_COLOUR`] of the sky's colour along its lower edge, read at the
/// dose's size; the mask at `frame`'s size and its span `[left, top, right,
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
    if !inside.iter().any(|&v| v) {
        return None;
    }
    let r = ((0.005 * w as f32).ceil() as usize).max(2);
    let outside: Vec<bool> = inside.iter().map(|v| !v).collect();
    let near_out = dose::dilate(&outside, w, h, r);
    let (mut sum, mut n) = ([0.0f64; 3], 0usize);
    for i in 0..w * h {
        if inside[i] && near_out[i] {
            for c in 0..3 {
                sum[c] += f64::from(lab[i][c]);
            }
            n += 1;
        }
    }
    if n == 0 {
        return None;
    }
    let edge_colour = sum.map(|s| (s / n as f64) as f32);
    let l: Vec<f32> = lab.iter().map(|p| p[0]).collect();
    let range = dose::local_range(&l, w, h, r);
    let air = |i: usize| {
        let d = (0..3).map(|c| (lab[i][c] - edge_colour[c]).powi(2)).sum::<f32>().sqrt();
        !inside[i] && range[i] < dose::SEAM_EDGE && d < HAZE_COLOUR
    };
    // From the sky's selection through the air (4-connected).
    let mut reached = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w * h).filter(|&i| inside[i]).collect();
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        let mut visit = |j: usize| {
            if !reached[j] && air(j) {
                reached[j] = true;
                stack.push(j);
            }
        };
        if x > 0 {
            visit(i - 1);
        }
        if x + 1 < w {
            visit(i + 1);
        }
        if y > 0 {
            visit(i - w);
        }
        if y + 1 < h {
            visit(i + w);
        }
    }
    let count = reached.iter().filter(|&&v| v).count();
    if (count as f32) < HAZE_MIN_SHARE * (w * h) as f32 || (count as f32) > HAZE_MAX_SHARE * (w * h) as f32 {
        return None;
    }
    let (mut l0, mut t0, mut r0, mut b0) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for (i, _) in reached.iter().enumerate().filter(|(_, v)| **v) {
        let (x, y) = (i % w, i / w);
        (l0, t0, r0, b0) = (l0.min(x), t0.min(y), r0.max(x), b0.max(y));
    }
    let span = [l0 as f32 / w as f32, t0 as f32 / h as f32, (r0 + 1) as f32 / w as f32, (b0 + 1) as f32 / h as f32];
    let mask_small = GrayImage::from_fn(w as u32, h as u32, |x, y| image::Luma([if reached[y as usize * w + x as usize] { 255 } else { 0 }]));
    Some((image::imageops::resize(&mask_small, fw, fh, image::imageops::FilterType::Triangle), span))
}

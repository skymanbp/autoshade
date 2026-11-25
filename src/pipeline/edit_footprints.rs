//! The masks' footprints, as one picture the edit request carries (round 24):
//! the model places a mask by coordinates and ranges and never sees what it
//! selected — a radial's edge on flat sky, a selection spilling onto a pole,
//! a cut through featureless air. Numbers per mask do not show a wrong
//! footprint; a picture does.
//!
//! One sheet whatever the number of masks: a panel per mask of the start,
//! numbered from 1 in the order the request lists them, each the start
//! dimmed with what the mask selects lit and tinted at its real per-pixel
//! weight (`edit::coverage_of`, the range read on the develop as it stands
//! when the mask runs), so its feather and its range show as a fade.

use image::{DynamicImage, Rgb, RgbImage};

use crate::recipe::EditRecipe;

/// The sheet's long edge at most: IMAGE 1's own edge.
pub(crate) const SHEET_EDGE: u32 = super::super::ADVISOR_PREVIEW_EDGE;

/// The gap between panels, px at the plate's size.
const GAP: u32 = 6;

/// What a mask selects is drawn toward this colour, by its weight.
const ACCENT: [f32; 3] = [255.0, 40.0, 200.0];

/// 3x5 digits, a row per byte (the low three bits, left to right).
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// The footprints of the masks `start` lists (`controls_text::describe_masks`),
/// on `picture` — the start rendered on `plate`, the same size — and each
/// panel's mask name, in order; `None` when the start has no mask.
pub(crate) fn footprints(start: &EditRecipe, plate: &crate::render::Plate, picture: &DynamicImage) -> Option<(RgbImage, Vec<String>)> {
    let listed: Vec<usize> = crate::advisor::controls_text::describe_masks(start).into_iter().map(|(i, _)| i).collect();
    if listed.is_empty() {
        return None;
    }
    let base = picture.to_rgb8();
    let (w, h) = base.dimensions();
    let n = listed.len() as u32;
    let cols = (f64::from(n).sqrt().ceil() as u32).max(1);
    let rows = n.div_ceil(cols);
    let mut sheet = RgbImage::from_pixel(cols * w + (cols - 1) * GAP, rows * h + (rows - 1) * GAP, Rgb([24, 24, 24]));
    for (p, &i) in listed.iter().enumerate() {
        let cov = super::coverage_of(&start.masks[i], i, plate, start);
        let (x0, y0) = ((p as u32 % cols) * (w + GAP), (p as u32 / cols) * (h + GAP));
        for (k, px) in base.pixels().enumerate() {
            let wgt = cov.get(k).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            let c = px.0.map(f32::from);
            let out: [u8; 3] = std::array::from_fn(|j| {
                let dim = c[j] * 0.3;
                let lit = c[j] * 0.7 + ACCENT[j] * 0.3;
                (dim + (lit - dim) * wgt).round().clamp(0.0, 255.0) as u8
            });
            sheet.put_pixel(x0 + k as u32 % w, y0 + k as u32 / w, Rgb(out));
        }
    }
    let (sw, sh) = sheet.dimensions();
    let scale = (f64::from(SHEET_EDGE) / f64::from(sw.max(sh))).min(1.0);
    let mut sheet = if scale < 1.0 {
        let (nw, nh) = (((f64::from(sw) * scale).round() as u32).max(1), ((f64::from(sh) * scale).round() as u32).max(1));
        image::imageops::resize(&sheet, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        sheet
    };
    for p in 0..n {
        let x0 = (f64::from((p % cols) * (w + GAP)) * scale) as u32;
        let y0 = (f64::from((p / cols) * (h + GAP)) * scale) as u32;
        label(&mut sheet, x0, y0, p as usize + 1);
    }
    Some((sheet, listed.iter().map(|&i| start.masks[i].name.clone()).collect()))
}

/// Number `n` in white on a black tab at the panel's top-left corner.
fn label(img: &mut RgbImage, x0: u32, y0: u32, n: usize) {
    const S: u32 = 4;
    let digits: Vec<usize> = n.to_string().bytes().map(|b| usize::from(b - b'0')).collect();
    let (tw, th) = (digits.len() as u32 * 4 * S + S, 7 * S);
    for y in 0..th {
        for x in 0..tw {
            let (gx, gy) = (x / S, y / S);
            let on = (1..=5).contains(&gy) && gx >= 1 && {
                let (d, col) = (((gx - 1) / 4) as usize, (gx - 1) % 4);
                col < 3 && d < digits.len() && DIGITS[digits[d]][(gy - 1) as usize] >> (2 - col) & 1 == 1
            };
            if x0 + x < img.width() && y0 + y < img.height() {
                img.put_pixel(x0 + x, y0 + y, if on { Rgb([255, 255, 255]) } else { Rgb([0, 0, 0]) });
            }
        }
    }
}

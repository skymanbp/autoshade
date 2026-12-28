//! Where a plug-in works on a photo: the part the photographer painted, kept
//! in the recipe itself as a small greyscale picture. It belongs to the
//! plug-in and to nothing else, so no file has to follow the recipe through a
//! copy, a version or a paste. A plug-in's light is soft, so [`EDGE`] pixels
//! hold its area.

use base64::Engine;
use image::GrayImage;
use serde::{Deserialize, Serialize};

/// The area's long edge at most, px.
pub const EDGE: u32 = 768;

/// The longest text an area may be; one of noise at [`EDGE`] fits.
const TEXT_MAX: usize = 1_200_000;

/// A painted area, on the photo's own frame before the lens correction, the
/// frame a mask is painted in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    /// A greyscale PNG, base64: 255 where the plug-in works in full.
    png: String,
    /// Work everywhere but there.
    pub inverted: bool,
}

impl Area {
    /// The painted `weights`, `None` when nothing is painted.
    pub fn painted(weights: &GrayImage, inverted: bool) -> Option<Area> {
        if weights.pixels().all(|p| p.0[0] == 0) {
            return None;
        }
        let (w, h) = weights.dimensions();
        let long = w.max(h);
        let small = if long > EDGE {
            let at = |v: u32| (u64::from(v) * u64::from(EDGE) / u64::from(long)).max(1) as u32;
            image::imageops::resize(weights, at(w), at(h), image::imageops::FilterType::Triangle)
        } else {
            weights.clone()
        };
        Self::of(&small, inverted)
    }

    fn of(small: &GrayImage, inverted: bool) -> Option<Area> {
        let mut bytes = Vec::new();
        small.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).ok()?;
        Some(Area { png: base64::engine::general_purpose::STANDARD.encode(bytes), inverted })
    }

    pub(super) fn fits(&self) -> bool {
        self.png.len() <= TEXT_MAX
    }

    /// The painted weights, `None` when they cannot be read.
    pub fn weights_painted(&self) -> Option<GrayImage> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(self.png.as_bytes()).ok()?;
        let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        (limits.max_image_width, limits.max_image_height) = (Some(EDGE), Some(EDGE));
        reader.limits(limits);
        Some(reader.decode().ok()?.into_luma8())
    }

    /// The weight of every pixel of a `w` × `h` picture whose frame `warp`
    /// carries the painted one into.
    pub(super) fn weights(&self, w: usize, h: usize, warp: &dyn Fn(GrayImage) -> GrayImage) -> Option<Vec<f32>> {
        use rayon::prelude::*;
        let g = warp(self.weights_painted()?);
        let (gw, gh) = (g.width() as usize, g.height() as usize);
        let v = g.as_raw();
        let mut out = vec![0.0f32; w * h];
        out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let fy = ((y as f32 + 0.5) / h as f32 * gh as f32 - 0.5).clamp(0.0, (gh - 1) as f32);
            let (y0, ty) = (fy as usize, fy.fract());
            let y1 = (y0 + 1).min(gh - 1);
            for (x, o) in row.iter_mut().enumerate() {
                let fx = ((x as f32 + 0.5) / w as f32 * gw as f32 - 0.5).clamp(0.0, (gw - 1) as f32);
                let (x0, tx) = (fx as usize, fx.fract());
                let x1 = (x0 + 1).min(gw - 1);
                let at = |x: usize, y: usize| f32::from(v[y * gw + x]);
                let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
                let low = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
                let k = (top + (low - top) * ty) / 255.0;
                *o = if self.inverted { 1.0 - k } else { k };
            }
        });
        Some(out)
    }

    /// The photo was turned: turn the area with it.
    pub(crate) fn turn(&mut self, o: rawler::Orientation) {
        if let Some(turned) = self.weights_painted().and_then(|g| Self::of(&crate::render::oriented(image::DynamicImage::ImageLuma8(g), o).into_luma8(), self.inverted)) {
            *self = turned;
        }
    }
}

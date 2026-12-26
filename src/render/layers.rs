//! Pixel layers (2026-10-01, user decision): a generative fill lands as a
//! LAYER on the card it was made on, over that card's develop, instead of as a
//! new ✨ card — 「如何让生成式填充的部分作为图层，非破坏式的覆盖到原图上（并保存）」,
//! answered 「盖在调色上面」.
//!
//! A layer is one RGBA file covering the whole frame in the develop's own
//! (pre-geometry) coordinates: its colour is the generated pixels as the card
//! looked when they were made, its alpha the feathered painted area
//! (`generative::FillJob::layer`). It is composited LAST in its layer's develop
//! (`apply_develop_with_rasters`, after the SDR rendition), because what the
//! model was shown was that finished picture, and the geometry stage that
//! follows carries it with the rest of the photograph. The recipe holds only
//! the path, a switch and an opacity, so the card's own pixels never change:
//! switching a layer off or deleting it gives the photograph back.
//!
//! The trade the user chose, stated where it lives: the layer is the LOOK of
//! the moment it was made. Sliders of the SAME develop moved afterwards change
//! the photograph under it and not the layer itself, so a large later edit
//! there shows a seam — regenerate the layer then. Since v1.19.4 that is the
//! base layer only: the desktop puts a fill in a card's base
//! ([`crate::recipe::EditRecipe::base_layer`]), and the manual layer over it
//! develops the finished picture, the patch with the rest.
//!
//! A layer's FILE covers the whole frame, but what it holds is the painted
//! area and nothing else, so a decoded layer is kept as the tiles that have
//! anything in them ([`LayerRaster`]) and is charged to the raster budget for
//! those alone. Held whole, one fill on a 60 MP master is 241 MB of the
//! budget's 256 MB: the second fill on a card was then never drawn, and its
//! export refused (user report 2026-12-26).

use super::*;

/// One generated patch over a card's develop. See the module docs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PixelLayer {
    /// The RGBA file (a `./out` master, like every generated card's origin).
    pub path: String,
    /// Off = carried and saved, not drawn.
    pub enabled: bool,
    /// 0..=1, multiplying the file's own alpha.
    pub opacity: f32,
}

impl Default for PixelLayer {
    fn default() -> Self {
        PixelLayer { path: String::new(), enabled: true, opacity: 1.0 }
    }
}

impl PixelLayer {
    /// Does this layer put any pixel on the frame?
    pub fn draws(&self) -> bool {
        self.enabled && self.opacity > 0.0 && !self.path.is_empty()
    }
}

/// What a whole-frame raster loader names in its messages: `what` before the
/// path ("pixel layer"), and the consequence of an unreadable file after it
/// ("the layer is not drawn").
pub(super) struct RasterKind {
    pub(super) what: &'static str,
    pub(super) unloaded: &'static str,
}

const LAYER: RasterKind = RasterKind { what: "pixel layer", unloaded: "the layer is not drawn" };

/// The edge of a [`LayerRaster`] tile, as a shift: 256 px.
const TILE_SHIFT: usize = 8;
const TILE: usize = 1 << TILE_SHIFT;

/// A decoded layer, held as the tiles that have anything in them (see the
/// module docs). A tile is left out only when every byte of it is zero, and a
/// texel of a tile left out reads as four zeros, so every texel reads exactly
/// as the file has it — colour under a zero alpha included, which the
/// bilinear read of [`composite`] mixes in.
#[derive(Debug)]
pub(super) struct LayerRaster {
    w: usize,
    h: usize,
    tiles_x: usize,
    /// Row-major, each kept tile `TILE`×`TILE` RGBA (zero past the frame's edge).
    tiles: Vec<Option<Box<[u8]>>>,
}

impl LayerRaster {
    pub(super) fn from_image(img: &image::RgbaImage) -> Self {
        let (w, h) = (img.width() as usize, img.height() as usize);
        let (tiles_x, tiles_y) = (w.div_ceil(TILE), h.div_ceil(TILE));
        let raw = img.as_raw();
        let tiles = (0..tiles_x * tiles_y)
            .into_par_iter()
            .map(|t| {
                let (x0, y0) = ((t % tiles_x) << TILE_SHIFT, (t / tiles_x) << TILE_SHIFT);
                let (tw, th) = (TILE.min(w - x0), TILE.min(h - y0));
                let row = |r: usize| &raw[((y0 + r) * w + x0) * 4..][..tw * 4];
                if (0..th).all(|r| row(r).iter().all(|b| *b == 0)) {
                    return None;
                }
                let mut tile = vec![0u8; TILE * TILE * 4].into_boxed_slice();
                for r in 0..th {
                    tile[r * TILE * 4..][..tw * 4].copy_from_slice(row(r));
                }
                Some(tile)
            })
            .collect();
        LayerRaster { w, h, tiles_x, tiles }
    }

    /// The RGBA texel at (`x`, `y`) of the layer's own frame.
    fn texel(&self, x: usize, y: usize) -> [u8; 4] {
        match &self.tiles[(y >> TILE_SHIFT) * self.tiles_x + (x >> TILE_SHIFT)] {
            Some(tile) => {
                let i = ((y & (TILE - 1)) * TILE + (x & (TILE - 1))) * 4;
                [tile[i], tile[i + 1], tile[i + 2], tile[i + 3]]
            }
            None => [0; 4],
        }
    }

    /// What holding this layer costs: its kept tiles.
    pub(super) fn bytes(&self) -> usize {
        self.tiles.iter().flatten().count() * TILE * TILE * 4
    }
}

/// One slot of a [`decode_cached`] cache: the path, the file's (mtime, length)
/// when it was decoded, and the decode (or `None` for a cached failure).
pub(super) type DecodeSlot<T> =
    (String, Option<(Option<std::time::SystemTime>, u64)>, Option<std::sync::Arc<T>>);

/// Decode one whole-frame raster (a pixel layer, the lens blur's depth map)
/// through a process-wide cache keyed by the file's (mtime, length) — the
/// preview re-develops on every slider tick, and these files never change once
/// written (a new fill or a new estimate writes a new name), so the decode is
/// paid once. A failure is cached too, so its warning fires once rather than
/// per tick; the bounded header probe runs before any decode, as for every
/// mask raster ([`open_mask_bounded`]). `cap` bounds the entries without LRU
/// bookkeeping on the hot path.
pub(super) fn decode_cached<T>(
    slots: &std::sync::Mutex<Vec<DecodeSlot<T>>>,
    cap: usize,
    path: &str,
    kind: &RasterKind,
    decode: impl FnOnce(image::DynamicImage) -> T,
    diag: &crate::diag::Diag<'_>,
) -> Option<std::sync::Arc<T>> {
    let ident = std::fs::metadata(path).ok().map(|m| (m.modified().ok(), m.len()));
    let hit = slots
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .find(|(p, i, _)| p == path && *i == ident)
        .map(|(_, _, img)| img.clone());
    if let Some(img) = hit {
        return img;
    }
    let decoded = match open_mask_bounded(std::path::Path::new(path)) {
        Ok(img) => Some(std::sync::Arc::new(decode(img))),
        Err(e) => {
            diag.warn(format!("{} '{path}' could not be loaded ({e}) — {}", kind.what, kind.unloaded));
            None
        }
    };
    let mut held = slots.lock().unwrap_or_else(|p| p.into_inner());
    held.retain(|(p, _, _)| p != path);
    if held.len() >= cap {
        held.remove(0);
    }
    held.push((path.to_owned(), ident, decoded.clone()));
    decoded
}

fn load_layer_image(path: &str, diag: &crate::diag::Diag<'_>) -> Option<std::sync::Arc<LayerRaster>> {
    static DECODED: std::sync::OnceLock<std::sync::Mutex<Vec<DecodeSlot<LayerRaster>>>> =
        std::sync::OnceLock::new();
    // A card holds a handful of layers; eight entries of painted tiles.
    let sparse = |img: image::DynamicImage| LayerRaster::from_image(&img.into_rgba8());
    decode_cached(DECODED.get_or_init(Default::default), 8, path, &LAYER, sparse, diag)
}

/// Load one whole-frame raster, charging its footprint to the SAME aggregate
/// budget the mask rasters are charged to (`held` carries what they already
/// hold): its header-projected one (`bytes_per_px`) before the decode, and
/// what the decode kept after it. The two are the same number for a raster
/// held whole (the lens blur's two); a pixel layer keeps its painted tiles
/// only, states no projection (0), and is charged on what it kept — its
/// decode is bounded on its own, file by file ([`open_mask_bounded`]).
/// `strict` (an export) refuses an unreadable or over-budget file outright —
/// a file that silently left out what the canvas showed would be the wrong
/// file; the preview skips it with one line on `diag` and gets `None`.
#[allow(clippy::too_many_arguments)] // the budget's three, the policy's two, and the decode
pub(super) fn load_budgeted<T>(
    path: &str,
    kind: &RasterKind,
    bytes_per_px: usize,
    budget_bytes: usize,
    held: &mut usize,
    strict: bool,
    diag: &crate::diag::Diag<'_>,
    decode: impl FnOnce() -> Option<(std::sync::Arc<T>, usize)>,
) -> Result<Option<std::sync::Arc<T>>> {
    let what = kind.what;
    let projected = image::ImageReader::open(path)
        .ok()
        .and_then(|r| r.into_dimensions().ok())
        .map_or(0, |(w, h)| (w as usize).saturating_mul(h as usize).saturating_mul(bytes_per_px));
    let over = |incoming: usize| -> Result<bool> {
        if held.saturating_add(incoming) <= budget_bytes {
            return Ok(false);
        }
        if strict {
            bail!("{what} '{path}' exceeds the {budget_bytes}-byte raster budget — no pixels were rendered");
        }
        diag.warn(format!("{what} '{path}' skipped: the raster set exceeds the {budget_bytes}-byte budget"));
        Ok(true)
    };
    if over(projected)? {
        return Ok(None);
    }
    let Some((img, bytes)) = decode() else {
        if strict {
            bail!("{what} '{path}' is unreadable — no pixels were rendered");
        }
        return Ok(None);
    };
    if over(bytes)? {
        return Ok(None);
    }
    *held = held.saturating_add(bytes);
    Ok(Some(img))
}

/// Load every drawing layer of `recipe` into `out` through [`load_budgeted`],
/// with the frame its file says it is in (v1.17.0, [`SourceFrame`]): a layer
/// made over a lens-corrected base is lens-corrected itself. A layer whose
/// baked lens geometry is not the one `recipe` develops is refused like an
/// unreadable one — on an export outright, on a preview with one line.
pub(super) fn load_layers(
    recipe: &EditRecipe,
    budget_bytes: usize,
    held: &mut usize,
    strict: bool,
    diag: &crate::diag::Diag<'_>,
    out: &mut std::collections::HashMap<String, (std::sync::Arc<LayerRaster>, bool)>,
) -> Result<()> {
    for layer in recipe.pixel_layers.iter().filter(|l| l.draws()) {
        let path = layer.path.as_str();
        if out.contains_key(path) {
            continue;
        }
        let frame = SourceFrame::of(std::path::Path::new(path)).and_then(|f| f.check(recipe).map(|()| f));
        let corrected = match frame {
            Ok(f) => f.corrected(),
            Err(e) if strict => {
                return Err(e.context(format!("{} '{path}' — no pixels were rendered", LAYER.what)));
            }
            Err(e) => {
                diag.warn(format!("{} '{path}' is not drawn: {e:#}", LAYER.what));
                continue;
            }
        };
        let decode = || load_layer_image(path, diag).map(|img| {
            let bytes = img.bytes();
            (img, bytes)
        });
        if let Some(img) = load_budgeted(path, &LAYER, 0, budget_bytes, held, strict, diag, decode)? {
            out.insert(path.to_owned(), (img, corrected));
        }
    }
    Ok(())
}

/// How a layer's frame and the develop's differ (v1.17.0): each pixel of
/// the develop reads the layer at the point that shows the same content.
#[derive(Clone, Copy)]
pub(super) enum LayerMap<'a> {
    /// The same frame: read in place.
    Same,
    /// A SENSOR-frame layer over a lens-corrected develop
    /// (`MaskFrame::Corrected`): read at the original-frame point each pixel
    /// shows ([`super::masks::MaskUnwarp::source_point`]).
    SensorLayer(&'a super::masks::MaskUnwarp),
    /// A lens-corrected layer over a SENSOR-frame develop (an unmarked master
    /// the tail still corrects): read at the corrected point each pixel will
    /// land on ([`super::masks::MaskUnwarp::engine_at`]).
    CorrectedLayer(&'a super::masks::MaskUnwarp),
}

/// Composite one layer over the develop's `w`×`h` frame, in place, in the
/// develop's own display-referred [0, 1] values. The layer covers the whole
/// frame whatever its own size: a same-size layer is read texel for texel,
/// any other size bilinearly at texel centres (the mask rasters' convention,
/// [`sample_gray_norm`]), so a 2048 px fill lands where it was painted on a
/// full-resolution export too.
///
/// `map` (v1.17.0) is how the develop's frame and the layer's differ ([`LayerMap`]).
pub(super) fn composite(
    data: &mut [[f32; 3]],
    w: usize,
    h: usize,
    layer: &LayerRaster,
    opacity: f32,
    map: LayerMap<'_>,
) {
    let (lw, lh) = (layer.w, layer.h);
    if lw == 0 || lh == 0 || w == 0 || h == 0 {
        return;
    }
    let texel = |x: usize, y: usize| -> [f32; 4] {
        let p = layer.texel(x, y);
        [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0]
    };
    let same = lw == w && lh == h;
    let axis = |i: usize, n: usize, ln: usize| {
        let s = (((i as f32 + 0.5) / n as f32) * ln as f32 - MASK_SAMPLE_CENTRE).clamp(0.0, (ln - 1) as f32);
        let i0 = s.floor() as usize;
        (i0, (i0 + 1).min(ln - 1), s - i0 as f32)
    };
    // The same texel-centre read at a continuous normalised point.
    let at_norm = |nx: f32, ny: f32| -> [f32; 4] {
        let s = |n: f32, ln: usize| {
            let s = (n * ln as f32 - MASK_SAMPLE_CENTRE).clamp(0.0, (ln - 1) as f32);
            let i0 = s.floor() as usize;
            (i0, (i0 + 1).min(ln - 1), s - i0 as f32)
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (s(nx, lw), s(ny, lh));
        let (a, b, c, d) = (texel(x0, y0), texel(x1, y0), texel(x0, y1), texel(x1, y1));
        std::array::from_fn(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
    };
    data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let (y0, y1, fy) = if same { (y, y, 0.0) } else { axis(y, h, lh) };
        for (x, px) in row.iter_mut().enumerate() {
            let p = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            let mapped = match map {
                LayerMap::Same => None,
                LayerMap::SensorLayer(u) => Some(u.source_point(p.0, p.1)),
                LayerMap::CorrectedLayer(u) => Some(u.engine_at(p.0, p.1)),
            };
            let v = if let Some((sx, sy)) = mapped {
                at_norm(sx, sy)
            } else if same {
                texel(x, y)
            } else {
                let (x0, x1, fx) = axis(x, w, lw);
                let (a, b, c, d) = (texel(x0, y0), texel(x1, y0), texel(x0, y1), texel(x1, y1));
                std::array::from_fn(|k| {
                    (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy
                })
            };
            let a = v[3] * opacity;
            if a > 0.0 {
                for k in 0..3 {
                    px[k] = px[k] * (1.0 - a) + v[k] * a;
                }
            }
        }
    });
}

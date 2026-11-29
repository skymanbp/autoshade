//! An [`Area`] as a soft mask on photo A's frame.
//!
//! `all` and `box` are geometry; `sky` and `subject` are what the segmenter
//! cuts on A; `ground` is 1 − sky (the segmenter has no ground target). The
//! segmenter comes in as a closure ([`Segmenter`]) so tests hand in a fake;
//! [`production_segmenter`] wraps the sidecar call the AI edit already makes
//! (`pipeline::edit::EditTools::production`).
//!
//! **The user's box, in one frame.** The user draws a box on the frame they
//! SEE — the develop turned by the photographer's quarter turns, straightened,
//! lens-corrected and cropped — and the pair blocks read it on A's MASTER
//! frame, which is none of those. [`seen_box_to_master`] (the CLI's box, given
//! on the frame the user sees) and [`plate_box_to_master`] (the window's, kept
//! on the turned plate the canvas paints) are the one conversion both use.

use image::{DynamicImage, GrayImage};

use super::types::{Area, Frame, Masks, Rect, Refusal, SoftMask};
use crate::config::Config;
use crate::recipe::EditRecipe;

/// The box around `corners`, clamped into the frame.
fn bounds(corners: [(f32, f32); 4]) -> Rect {
    let fold = |f: fn(f32, f32) -> f32, init: f32, pick: fn(&(f32, f32)) -> f32| corners.iter().map(pick).fold(init, f).clamp(0.0, 1.0);
    Rect {
        left: fold(f32::min, f32::INFINITY, |c| c.0),
        top: fold(f32::min, f32::INFINITY, |c| c.1),
        right: fold(f32::max, f32::NEG_INFINITY, |c| c.0),
        bottom: fold(f32::max, f32::NEG_INFINITY, |c| c.1),
    }
}

fn corners(r: Rect) -> [(f32, f32); 4] {
    [(r.left, r.top), (r.right, r.top), (r.left, r.bottom), (r.right, r.bottom)]
}

/// A box on the turned PLATE (the develop's pixels before straightening:
/// the master turned by `quarter_turns`) on A's master frame: each corner
/// turned back by the inverse quarter turn ([`crate::render::orient_point`]).
pub fn plate_box_to_master(r: Rect, quarter_turns: u8) -> Rect {
    let back = crate::render::quarter_turn_orientation((4 - quarter_turns % 4) % 4);
    bounds(corners(r).map(|(x, y)| crate::render::orient_point(back, x, y)))
}

/// A box on the frame the user SEES under `recipe` — after the user's crop,
/// straightened and lens-corrected, turned — on A's master frame: out of the
/// crop, back through the straightening and the lens geometry
/// ([`crate::render::view_to_original_norm`], the one shared interaction
/// map) onto the turned plate, then [`plate_box_to_master`]. `plate` is the
/// plate's (width, height), any scale: only its aspect enters. The result is
/// the box around the four corners, so a straightened box grows to hold its
/// turned outline.
pub fn seen_box_to_master(r: Rect, recipe: &EditRecipe, plate: (f32, f32)) -> Rect {
    let (cl, ct, cr, cb) = recipe.crop.map_or((0.0, 0.0, 1.0, 1.0), |c| (c.left, c.top, c.right, c.bottom));
    let profile = crate::render::geometry_profile(recipe);
    let on_plate = corners(r).map(|(x, y)| {
        let (vx, vy) = (cl + x * (cr - cl), ct + y * (cb - ct));
        crate::render::view_to_original_norm(vx, vy, plate, recipe.straighten_deg, &profile, recipe.lens_distortion)
    });
    plate_box_to_master(bounds(on_plate), recipe.quarter_turns)
}

/// What the segmenter is asked to cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    Sky,
    Subject,
}

/// A segmenter: the 8-bit mask (255 = selected) of `cut` on a frame, in that
/// frame's own size or any size of the same aspect (it is resized to the
/// mask's).
pub type Segmenter<'a> = dyn Fn(Cut, &DynamicImage) -> anyhow::Result<GrayImage> + 'a;

/// The long edge the segmenter is handed A's frame at, at most: the edge the
/// app cuts every mask on (`segment::SEGMENT_FRAME_EDGE`).
pub const SEGMENT_EDGE: u32 = 4096;

/// An area under this share of the frame is refused ([`Refusal::TooSmall`]).
pub const MIN_SHARE: f32 = 0.01;

/// The production segmenter: the local sidecar, through the AI edit's own
/// sky and subject tools.
pub fn production_segmenter<'a>(cfg: &'a Config, sink: &'a dyn crate::diag::Sink) -> Box<Segmenter<'a>> {
    let tools = crate::pipeline::edit::EditTools::production(cfg, sink);
    Box::new(move |cut, frame| match cut {
        Cut::Sky => (tools.sky)(frame),
        Cut::Subject => (tools.subject)(frame),
    })
}

/// The segmenter cuts an area needs, if any.
fn cut_of(area: Area) -> Option<Cut> {
    match area {
        Area::Sky | Area::Ground => Some(Cut::Sky),
        Area::Subject => Some(Cut::Subject),
        Area::All | Area::Box => None,
    }
}

/// `cut` of A's frame `a`, as a soft mask of `w × h`.
fn segment(a: &Frame, cut: Cut, w: usize, h: usize, seg: &Segmenter<'_>, area: Area) -> Result<SoftMask, Refusal> {
    let failed = |why: String| Refusal::SegmenterFailed { area, why };
    let img = a.image().ok_or_else(|| failed("the frame is too large to hand over".to_string()))?;
    let img = if img.width().max(img.height()) > SEGMENT_EDGE {
        crate::render::thumbnail(&img, SEGMENT_EDGE, SEGMENT_EDGE)
    } else {
        img
    };
    let grey = seg(cut, &img).map_err(|e| failed(format!("{e:#}")))?;
    if grey.width() == 0 || grey.height() == 0 {
        return Err(failed("the segmenter returned an empty mask".to_string()));
    }
    let grey = if grey.dimensions() == (w as u32, h as u32) {
        grey
    } else {
        image::imageops::resize(&grey, w as u32, h as u32, image::imageops::FilterType::Triangle)
    };
    Ok(SoftMask { w, h, v: grey.pixels().map(|p| p.0[0] as f32 / 255.0).collect() })
}

impl Masks {
    /// The masks `areas` need, on A's frame `a` at `size` (width, height):
    /// the segmenter runs once per cut needed (`ground` and `sky` share one),
    /// never for `all` or `box`. `region` is the user's box, if drawn.
    pub fn cut(
        a: &Frame,
        size: (usize, usize),
        areas: &[Area],
        region: Option<Rect>,
        seg: Option<&Segmenter<'_>>,
    ) -> Result<Masks, Refusal> {
        let (w, h) = size;
        let mut masks = Masks { w, h, sky: None, subject: None, region };
        for &area in areas {
            let Some(cut) = cut_of(area) else { continue };
            let have = match cut {
                Cut::Sky => masks.sky.is_some(),
                Cut::Subject => masks.subject.is_some(),
            };
            if have {
                continue;
            }
            let seg = seg.ok_or(Refusal::NoSegmenter { area })?;
            let m = segment(a, cut, w, h, seg, area)?;
            match cut {
                Cut::Sky => masks.sky = Some(m),
                Cut::Subject => masks.subject = Some(m),
            }
        }
        Ok(masks)
    }

    /// `area`'s soft mask at these masks' size. Refused when the area needs
    /// a segmenter cut that was not made ([`Refusal::NoSegmenter`]), when a
    /// box is asked and none is drawn ([`Refusal::NoBox`]), and when the area
    /// covers under [`MIN_SHARE`] of the frame ([`Refusal::TooSmall`]).
    pub fn get(&self, area: Area) -> Result<SoftMask, Refusal> {
        let (w, h) = (self.w, self.h);
        let mask = match area {
            Area::All => SoftMask { w, h, v: vec![1.0; w * h] },
            Area::Box => {
                let r = self.region.ok_or(Refusal::NoBox)?;
                box_mask(r, w, h)
            }
            Area::Sky => self.sky.clone().ok_or(Refusal::NoSegmenter { area })?,
            Area::Subject => self.subject.clone().ok_or(Refusal::NoSegmenter { area })?,
            Area::Ground => {
                let sky = self.sky.as_ref().ok_or(Refusal::NoSegmenter { area })?;
                SoftMask { w, h, v: sky.v.iter().map(|s| 1.0 - s).collect() }
            }
        };
        let share = mask.share();
        if share < MIN_SHARE {
            return Err(Refusal::TooSmall { area, share });
        }
        Ok(mask)
    }
}

/// The box `r` as a hard mask of `w × h`: a pixel is in when its centre is.
fn box_mask(r: Rect, w: usize, h: usize) -> SoftMask {
    let mut v = Vec::with_capacity(w * h);
    for y in 0..h {
        let fy = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let fx = (x as f32 + 0.5) / w as f32;
            let inside = fx >= r.left && fx <= r.right && fy >= r.top && fy <= r.bottom;
            v.push(if inside { 1.0 } else { 0.0 });
        }
    }
    SoftMask { w, h, v }
}

/// One area's soft mask on A's frame `a` at `size`, in one call: the cut and
/// the refusals of [`Masks::cut`] and [`Masks::get`].
pub fn mask(
    a: &Frame,
    size: (usize, usize),
    area: Area,
    region: Option<Rect>,
    seg: Option<&Segmenter<'_>>,
) -> Result<SoftMask, Refusal> {
    Masks::cut(a, size, &[area], region, seg)?.get(area)
}

//! Photo A and photo B into one pixel space.
//!
//! Both are read the way a stack reads its frames (`stack::stack_files`):
//! through [`crate::render::master_pixels_for`] under ONE base part — A's —
//! and through sixteen bits ([`crate::stack::pixels16`]). So a RAW B enters
//! as its neutral pixels through A's camera profile and Look, and its own
//! saved develop is not baked in; the light match is what brings it to A.
//!
//! Unlike a stack, B may have another size and another lens frame: nothing
//! here compares them. [`stack_compatible`] makes the stack's two
//! comparisons, for the workshop to refuse a stack before its plan card
//! shows.

use std::path::Path;

use anyhow::{Context, Result};

use super::types::{Frame, Optics, PairFrames, Refusal};
use crate::render::BasePart;

/// One photo through `part`, its long edge capped at `cap` (`None`: its own
/// full size; a smaller photo is never enlarged).
pub fn frame(path: &Path, part: &BasePart, cap: Option<u32>) -> Result<Frame> {
    let master = crate::render::master_pixels_for(path, part, cap)?;
    let (w, h) = (master.image.width() as usize, master.image.height() as usize);
    Ok(Frame { px: crate::stack::pixels16(&master.image), w, h, baked: master.baked })
}

/// A and B through A's base part `part`, each long edge capped at `cap`
/// independently (`None`: full size). Each photo keeps its own aspect and
/// size, so the scale between the two frames is the aligner's to measure —
/// and it is the scale BETWEEN THESE FRAMES, which [`super::AlignReport`]
/// states with both sizes.
pub fn load(a: &Path, b: &Path, part: &BasePart, cap: Option<u32>) -> Result<PairFrames> {
    let fa = frame(a, part, cap).with_context(|| format!("read photo A ({})", a.display()))?;
    let fb = frame(b, part, cap).with_context(|| format!("read photo B ({})", b.display()))?;
    let full_scale = [full_scale(a, &fa, cap), full_scale(b, &fb, cap)];
    Ok(PairFrames { a: fa, b: fb, optics: [optics(a), optics(b)], full_scale })
}

/// The photo's full-resolution px per px of `f`, its frame as loaded with
/// the long edge capped at `cap`: 1 when nothing was capped, else the long
/// edge of the frame a full develop lands in ([`crate::decode::frame_size`],
/// metadata only) over the loaded one — the same ratio `render::FilmScale`
/// measures a working raster by. A header that will not say is taken as the
/// loaded size (1): the numbers are then the frame's own.
pub fn full_scale(path: &Path, f: &Frame, cap: Option<u32>) -> f64 {
    let loaded = f.w.max(f.h);
    if cap.is_none() || loaded == 0 {
        return 1.0;
    }
    match crate::decode::frame_size(path) {
        Ok((w, h)) if w.max(h) > loaded => w.max(h) as f64 / loaded as f64,
        _ => 1.0,
    }
}

/// Each photo's pixel count at full size (metadata only): what a composite
/// of them holds in memory scales with ([`super::composite_peak_mb`]).
pub fn full_pixels(path: &Path) -> Result<u64> {
    let (w, h) = crate::decode::frame_size(path)?;
    Ok(w as u64 * h as u64)
}

/// What a photo's metadata says about its lens: a RAW's EXIF FocalLength
/// and LensModel (or LensMake), read from its metadata alone — no sensor
/// decode. A baked file answers nothing: the crate reads a baked file's EXIF
/// only inside a decode that loads the whole picture, which a lens prior is
/// not worth. Nothing here fails: a file that will not say is `Optics`'s
/// default, and the aligner works without a focal prior (its planar form).
pub fn optics(path: &Path) -> Optics {
    let read = || -> Option<Optics> {
        if !crate::decode::is_raw(path) {
            return None;
        }
        crate::decode::guard_tiff_chain(path).ok()?;
        let src = rawler::rawsource::RawSource::new(path).ok()?;
        let decoder = crate::decode::decoder_for(path, &src).ok()?;
        let md = crate::decode::guard_parser_panic(path, "raw_metadata", || {
            decoder
                .raw_metadata(&src, &rawler::decoders::RawDecodeParams { image_index: 0 })
                .map_err(|e| anyhow::anyhow!("raw_metadata: {e}"))
        })
        .ok()?;
        let focal_mm = md.exif.focal_length.as_ref().filter(|r| r.d != 0).map(|r| r.n as f32 / r.d as f32).filter(|v| v.is_finite() && *v > 0.0);
        let lens = md.exif.lens_model.clone().or_else(|| md.exif.lens_make.clone()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        Some(Optics { focal_mm, lens })
    };
    read().unwrap_or_default()
}

/// The working-size form: each long edge capped at `long_edge` px.
pub fn load_working(a: &Path, b: &Path, part: &BasePart, long_edge: u32) -> Result<PairFrames> {
    load(a, b, part, Some(long_edge))
}

/// The full-size form, the one a master is baked from.
pub fn load_full(a: &Path, b: &Path, part: &BasePart) -> Result<PairFrames> {
    load(a, b, part, None)
}

/// Could `a` and `b` be stacked? The stack's own two checks, in its order:
/// one lens frame ([`Refusal::NotSameLens`]), then one size
/// ([`Refusal::NotSameSize`]).
///
/// The frames must be FULL size, as a stack reads them: two photos of
/// different sizes but one aspect can come out of a cap at one size, and a
/// check on capped frames would pass them.
pub fn stack_compatible(a: &Frame, b: &Frame) -> Result<(), Refusal> {
    if a.baked != b.baked {
        return Err(Refusal::NotSameLens);
    }
    if (a.w, a.h) != (b.w, b.h) {
        return Err(Refusal::NotSameSize { a: a.size(), b: b.size() });
    }
    Ok(())
}

/// [`stack_compatible`] of two photo files, read at full size through `part`
/// (the read a stack makes anyway); a photo that cannot be read is
/// [`Refusal::Unreadable`].
pub fn stack_compatible_files(a: &Path, b: &Path, part: &BasePart) -> Result<(), Refusal> {
    let read = |path: &Path, name: &str| {
        frame(path, part, None).map_err(|e| Refusal::Unreadable { photo: name.to_string(), why: format!("{e:#}") })
    };
    stack_compatible(&read(a, "A")?, &read(b, "B")?)
}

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

use super::types::{Frame, PairFrames, Refusal};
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
    Ok(PairFrames { a: fa, b: fb })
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

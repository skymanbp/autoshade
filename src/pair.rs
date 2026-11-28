//! Two photographs of one scene: put B on A, say how well it landed, and move
//! B's pixels into A (the AI Workshop's two-photo blocks, phase 2).
//!
//! A is the canvas photo: every output is in A's frame and at A's size. B is
//! the other one, read through A's base settings ([`load`]), and it may
//! differ from A in size and lens — which is why none of this is a stack: the
//! stack's loader refuses exactly that ([`load::stack_compatible`] is its two
//! checks, for a pre-flight).
//!
//! Every block runs in master space, before any develop, and returns its
//! pixels with a report of the numbers it measured, or a typed [`Refusal`].
//! The stages are, in a composite's order:
//!
//! | block | input beyond the pair | output |
//! |---|---|---|
//! | [`align`] | — | B on A's frame, [`AlignReport`] |
//! | [`check`] | the alignment | the disagreement [`Map`], [`CheckReport`] |
//! | [`replace`] | the alignment | A with B's area in, [`ReplaceReport`] |
//! | [`dehaze`] | the replaced picture | [`HazeReport`] |
//! | [`match_light`] | the dehazed picture | [`LightReport`] |
//! | [`match_grain`] | the relit picture | [`GrainReport`] |
//! | [`composite`] | — | all of the above in one pass, [`CompositeReport`] |
//!
//! The order is the prototype's: the dehaze comes before the light gain
//! because the gain is fitted on haze-free values (and A's own haze light is
//! added back with the haze that was removed); grain comes last so that no
//! later stage rescales it. [`composite_detailed`] returns, beside the
//! report, what each stage measured that the report has no field for
//! ([`CompositeDetail`]).
//!
//! Each block's body lives in a file of its own (`align.rs`, `check.rs`,
//! `replace.rs`, `light.rs`, `grain.rs`, `dehaze.rs`, `composite.rs`). Until
//! that file exists, [`unbuilt`] stands in with a body that refuses
//! [`Refusal::NotBuilt`]: the stand-ins come in through a glob, and an
//! explicit `pub use` of the real block shadows its stand-in by name.

pub mod fixtures;
pub mod load;
pub mod regions;
pub mod types;

pub use types::*;
pub use unbuilt::*;

mod composite;
mod dehaze;
mod detail;
mod edge;
mod grain;
mod light;
mod pixel;
mod replace;
pub use composite::{composite, composite_detailed};
pub use detail::{Border, Component, CompositeDetail, CvPoint, GrainDetail, HazeDetail, HazeOutcome, LightDetail, PlaneFit, ReplaceDetail, ScaleChoice, Table};
pub use dehaze::dehaze;
pub use grain::match_grain;
pub use light::match_light;
pub use replace::replace;

/// The blocks' signatures, each with a body that refuses
/// [`Refusal::NotBuilt`] until its own file shadows it.
///
/// The common shape is `fn(&PairFrames, &Masks, &Params) -> Result<(Out,
/// Report), Refusal>`. The four blocks after [`align`] take one more input,
/// the stage before them, rather than re-running it: [`check`] and
/// [`replace`] read the alignment ([`Aligned`]), and the dehaze, light and
/// grain matches read the replaced picture ([`Work`]) — a composite runs
/// align → replace → dehaze → light → grain in memory, and each of those
/// works on what the last one made. [`composite`] keeps the common shape: it
/// runs the whole chain itself.
pub mod unbuilt {
    use super::types::*;

    /// Put B on A's frame and report, per asked-for area ([`Params::areas`]),
    /// how well it landed.
    pub fn align(pair: &PairFrames, masks: &Masks, params: &Params) -> Result<(Aligned, AlignReport), Refusal> {
        let _ = (pair, masks, params);
        Err(Refusal::not_built("align"))
    }

    /// Where A and aligned B disagree, and of what kind, inside each asked-for
    /// area.
    pub fn check(
        pair: &PairFrames,
        aligned: &Aligned,
        masks: &Masks,
        params: &Params,
    ) -> Result<(Map, CheckReport), Refusal> {
        let _ = (pair, aligned, masks, params);
        Err(Refusal::not_built("check"))
    }

    /// A with aligned B's pixels in [`Params::area`], over a soft border
    /// [`Params::feather_px`] wide. Pixels outside the border stay A's.
    pub fn replace(
        pair: &PairFrames,
        aligned: &Aligned,
        masks: &Masks,
        params: &Params,
    ) -> Result<(Work, ReplaceReport), Refusal> {
        let _ = (pair, aligned, masks, params);
        Err(Refusal::not_built("replace"))
    }

    /// The placed area's light and colour moved to match A's surround.
    pub fn match_light(
        pair: &PairFrames,
        work: &Work,
        masks: &Masks,
        params: &Params,
    ) -> Result<(Work, LightReport), Refusal> {
        let _ = (pair, work, masks, params);
        Err(Refusal::not_built("light"))
    }

    /// The placed area's grain matched to A's surround.
    pub fn match_grain(
        pair: &PairFrames,
        work: &Work,
        masks: &Masks,
        params: &Params,
    ) -> Result<(Work, GrainReport), Refusal> {
        let _ = (pair, work, masks, params);
        Err(Refusal::not_built("grain"))
    }

    /// The haze in the placed area removed ADDITIVELY ([`HazeReport`]).
    pub fn dehaze(
        pair: &PairFrames,
        work: &Work,
        masks: &Masks,
        params: &Params,
    ) -> Result<(Work, HazeReport), Refusal> {
        let _ = (pair, work, masks, params);
        Err(Refusal::not_built("dehaze"))
    }

    /// align → replace → dehaze → light → grain, the stages [`Params`] asks
    /// for, in memory; the picture is the master's pixels to write.
    pub fn composite(pair: &PairFrames, masks: &Masks, params: &Params) -> Result<(Work, CompositeReport), Refusal> {
        let _ = (pair, masks, params);
        Err(Refusal::not_built("composite"))
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_blocks;
#[cfg(test)]
mod tests_edge;

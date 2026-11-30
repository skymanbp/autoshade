//! Two photographs of one scene: put B on A, say how well it landed, and move
//! B's pixels into A (the AI Workshop's two-photo blocks).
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
//! The order is fixed: the dehaze comes before the light gain
//! because the gain is fitted on haze-free values (and A's own haze light is
//! added back with the haze that was removed); grain comes last so that no
//! later stage rescales it. Every report carries what its block measured,
//! so [`CompositeReport`] is everything each stage did.
//!
//! Each block's body lives in a file of its own (`align.rs`, `check.rs`,
//! `replace.rs`, `light.rs`, `grain.rs`, `dehaze.rs`, `composite.rs`). The
//! common shape is `fn(&PairFrames, &Masks, &Params) -> Result<(Out,
//! Report), Refusal>`; the blocks after [`align`] take one more input, the
//! stage before them, rather than re-running it: [`check`] and [`replace`]
//! read the alignment ([`Aligned`]), and the dehaze, light and grain matches
//! read the replaced picture ([`Work`]). [`composite`] keeps the common
//! shape: it runs the whole chain itself.

pub mod align;
pub mod check;
pub mod fixtures;
pub mod load;
pub mod regions;
pub mod types;

pub use align::align;
pub use check::check;
pub use types::*;

mod composite;
mod dehaze;
mod edge;
mod fill;
mod grain;
mod light;
mod pixel;
/// The formula language's `luma` (`formula/eval.rs`).
pub(crate) use pixel::luma as rec709_luma;
mod replace;
mod silhouette;
pub use composite::{composite, composite_peak_mb};
pub use fill::FillReport;
pub use dehaze::dehaze;
pub use grain::match_grain;
pub use light::match_light;
pub use replace::replace;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_align;
#[cfg(test)]
mod tests_blocks;
#[cfg(test)]
mod tests_chain;
#[cfg(test)]
mod tests_edge;
#[cfg(test)]
mod tests_fill;
#[cfg(test)]
mod tests_haze;
#[cfg(test)]
mod tests_grain;
#[cfg(test)]
mod tests_sil;

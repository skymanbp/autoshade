//! The two-photo composite: every stage in one pass, in memory.
//!
//! The order is the prototype's (`r4_composite.py`):
//! `O = G·(B − A_B·h) + a·h`, then grain, then the mix over A — so
//! align → check → replace → dehaze → light → grain. The light match reads B
//! already dehazed and adds A's own haze light back with the same `h`; grain
//! is last so no later stage rescales it. Each stage writes B's placed layer
//! through one exact mixing rule (`pixel::apply_rows`), so running the stages
//! on the mixed picture equals the prototype's mix at the end.
//!
//! [`Params::light`], [`Params::grain`] and [`Params::dehaze`] switch their
//! stages off; a stage switched off leaves the picture exactly as it was. The
//! picture is clamped to 0..=1 at the end only (the count is in the detail).
//! Cancel is checked between stages on the calling thread
//! (`advisor::spend::cancelled`, thread-local, which worker threads of a
//! parallel loop cannot read). Nothing is written to disk: the workshop saves
//! the master.
//!
//! **Memory at full size** (61 MP, 732 MB per `[f32; 3]` frame): beside the
//! caller's two frames, `b_on_a` and its coverage, the composite holds the
//! picture (732 MB) and the placed mask (244 MB); the aligned B is dropped
//! after the dehaze. The stages add, at their peak, the grain's brightness
//! plane (244 MB), the replace's near-border flags (one byte a pixel, three
//! planes) and the seam measure's ring flags (three byte planes), plus row
//! strips; the light and haze fits run on 8 px cells (1/64 of a plane).

use serde::Serialize;

use super::dehaze::{self, HazeDetail, Removal};
use super::grain::{self, GrainDetail};
use super::light::{self, LightDetail};
use super::pixel::seam_de;
use super::replace::{self, ReplaceDetail};
use super::types::{AlignReport, Aligned, Area, Caveat, CheckReport, CompositeReport, DisagreeKind, Masks, PairFrames, Params, Refusal, Tier, Work};

/// An area B covers less of than this keeps no caveat (the workshop's own
/// `covered < 0.995` line).
const UNCOVERED_MIN: f32 = 0.005;

/// What a composite measured beyond [`CompositeReport`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompositeDetail {
    pub replace: ReplaceDetail,
    pub haze: Option<HazeDetail>,
    pub light: Option<LightDetail>,
    pub grain: Option<GrainDetail>,
    /// Placed pixels clamped into 0..=1 at the end.
    pub clipped_px: usize,
}

/// [`Refusal::Cancelled`] once a stop was asked for on this thread.
fn stop() -> Result<(), Refusal> {
    if crate::advisor::spend::cancelled() { Err(Refusal::Cancelled) } else { Ok(()) }
}

/// The program's own caveats for `area`: no texture below tier `Pixel`, each
/// viewpoint or light disagreement in the area, and the area's share B does
/// not cover.
fn caveats(area: Area, align: &AlignReport, check: &CheckReport, uncovered: f32) -> Vec<Caveat> {
    let mut out = Vec::new();
    if align.regions.iter().any(|r| r.area == area && r.tier != Tier::Pixel) {
        out.push(Caveat::NoTexture { area });
    }
    for d in check.disagree.iter().filter(|d| d.area == area && d.share > 0.0) {
        match d.kind {
            DisagreeKind::Geometry => out.push(Caveat::Viewpoint { area, share: d.share }),
            DisagreeKind::Light => out.push(Caveat::Light { area, share: d.share }),
            DisagreeKind::Content => {}
        }
    }
    if uncovered >= UNCOVERED_MIN {
        out.push(Caveat::Uncovered { area, share: uncovered });
    }
    out
}

/// Clamp the placed pixels into 0..=1; how many were outside.
fn clamp_placed(work: &mut Work) -> usize {
    let mut n = 0;
    for (px, &p) in work.picture.px.iter_mut().zip(&work.placed.v) {
        if p <= 0.0 {
            continue;
        }
        if px.iter().any(|v| !(0.0..=1.0).contains(v)) {
            n += 1;
            *px = px.map(|v| v.clamp(0.0, 1.0));
        }
    }
    n
}

/// The chain after the alignment and its check: replace → dehaze → light →
/// grain on `aligned`, with `align` and `check` read for the refusal and the
/// caveats.
pub(super) fn composite_aligned(
    pair: &PairFrames,
    aligned: Aligned,
    align: AlignReport,
    check: CheckReport,
    masks: &Masks,
    params: &Params,
) -> Result<(Work, CompositeReport, CompositeDetail), Refusal> {
    let area = params.area;
    if align.regions.iter().any(|r| r.area == area && r.tier == Tier::None) {
        return Err(Refusal::NoBorder { area });
    }
    stop()?;
    let (mut work, placed, rdet) = replace::replace_detail(pair, &aligned, masks, params)?;
    stop()?;
    let (haze, hdet, field) = if params.dehaze {
        let (r, d, f) = dehaze::dehaze_in(&aligned.b_on_a, &aligned.covered, &pair.a, &mut work, masks, params, Removal::Subtract);
        (Some(r), Some(d), f)
    } else {
        (None, None, None)
    };
    drop(aligned);
    stop()?;
    let (light, ldet) = if params.light {
        let (r, d) = light::match_light_in(pair, &mut work, masks, params, field.as_ref())?;
        (Some(r), Some(d))
    } else {
        (None, None)
    };
    stop()?;
    let (grain, gdet) = if params.grain {
        let (r, d) = grain::match_grain_in(pair, &mut work, masks, params, grain::SEED)?;
        (Some(r), Some(d))
    } else {
        (None, None)
    };
    stop()?;
    let clipped_px = clamp_placed(&mut work);
    let seam = seam_de(&work.picture, &work.placed);
    let caveats = caveats(area, &align, &check, rdet.uncovered);
    let report = CompositeReport { align, check, light, grain, haze, replaced_share: placed.replaced_share, seam_de: seam, caveats };
    let detail = CompositeDetail { replace: rdet, haze: hdet, light: ldet, grain: gdet, clipped_px };
    Ok((work, report, detail))
}

/// align → check → replace → dehaze → light → grain, the stages [`Params`]
/// asks for, in memory (module docs); the picture is the master's pixels to
/// write.
pub fn composite(pair: &PairFrames, masks: &Masks, params: &Params) -> Result<(Work, CompositeReport), Refusal> {
    stop()?;
    let (aligned, align) = super::align(pair, masks, params)?;
    stop()?;
    let (_map, check) = super::check(pair, &aligned, masks, params)?;
    composite_aligned(pair, aligned, align, check, masks, params).map(|(w, r, _)| (w, r))
}

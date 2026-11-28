//! The two-photo composite: every stage in one pass, in memory.
//!
//! The order is the prototype's (`r4_composite.py`),
//! `O = G·(B − A_B·h) + a·h`, then grain, then the mix over A: align → check
//! → replace → dehaze → light → grain. The dehaze comes before the light gain
//! because the gain is fitted on haze-free values (`G = blur(N − a·h) /
//! blur(B_d)`, `B_d` the dehazed B) and A's own haze light is added back with
//! the same `h`; grain comes last so no later stage rescales it. Each stage
//! writes B's placed layer through one exact mixing rule
//! (`pixel::apply_rows`) over one outside layer (A, with the replace's fill
//! band), so running the stages on the mixed picture equals the prototype's
//! mix at the end.
//!
//! [`Params::light`], [`Params::grain`] and [`Params::dehaze`] switch their
//! stages off; a stage switched off leaves the picture exactly as it was. The
//! picture is clamped to 0..=1 at the end only (the count is in the detail).
//! Cancel is checked between stages on the calling thread
//! (`advisor::spend::cancelled`, thread-local, which worker threads of a
//! parallel loop cannot read). Nothing is written to disk: the workshop saves
//! the master.
//!
//! **Memory at full size** (an estimate, not a measurement; 61 MP, 732 MB
//! per `[f32; 3]` frame): beside the caller's two frames, `b_on_a` and its
//! coverage, the composite holds the picture (732 MB) and the placed mask
//! (244 MB); the aligned B is dropped after the dehaze. The replace adds a
//! mask copy (244 MB) and up to eight byte-per-pixel flag planes (488 MB)
//! while it measures B's silhouette, about 4.5 GB in all at its peak; the
//! fill band and B's opacity are kept only for pixels near the border. The
//! grain adds its brightness plane (244 MB); the light and haze fits run on
//! 8 px cells, the light test in row strips with one flag plane.

use super::dehaze::{self, Removal};
use super::detail::CompositeDetail;
use super::grain;
use super::light;
use super::pixel::{seam_de, Outside};
use super::replace;
use super::types::{AlignReport, Aligned, Area, Caveat, CheckReport, CompositeReport, DisagreeKind, Masks, PairFrames, Params, Refusal, Tier, Work};

/// An area B covers less of than this keeps no caveat (the workshop's own
/// `covered < 0.995` line).
const UNCOVERED_MIN: f32 = 0.005;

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
    let (mut work, placed, rdet, fill) = replace::replace_detail(pair, &aligned, masks, params)?;
    let outside = Outside { a: &pair.a, fill };
    stop()?;
    let (haze, hdet, field) = if params.dehaze {
        let (r, d, f) = dehaze::dehaze_in(&aligned.b_on_a, &aligned.covered, &outside, &mut work, masks, params, Removal::Subtract);
        (Some(r), Some(d), f)
    } else {
        (None, None, None)
    };
    drop(aligned);
    stop()?;
    let (light, ldet) = if params.light {
        let (r, d) = light::match_light_in(pair, &outside, &mut work, masks, params, field.as_ref(), true)?;
        (Some(r), Some(d))
    } else {
        (None, None)
    };
    stop()?;
    let (grain, gdet) = if params.grain {
        let (r, d) = grain::match_grain_in(pair, &outside, &mut work, masks, params, grain::SEED)?;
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

/// [`composite`] with what each stage measured beyond the report
/// ([`CompositeDetail`]: the haze left in place and why, A's haze-light
/// range, the light's scale and its cross-validation, the grain tables, the
/// replace's counts).
pub fn composite_detailed(pair: &PairFrames, masks: &Masks, params: &Params) -> Result<(Work, CompositeReport, CompositeDetail), Refusal> {
    stop()?;
    let (aligned, align) = super::align(pair, masks, params)?;
    stop()?;
    let (_map, check) = super::check(pair, &aligned, masks, params)?;
    composite_aligned(pair, aligned, align, check, masks, params)
}

/// align → check → replace → dehaze → light → grain, the stages [`Params`]
/// asks for, in memory (module docs); the picture is the master's pixels to
/// write.
pub fn composite(pair: &PairFrames, masks: &Masks, params: &Params) -> Result<(Work, CompositeReport), Refusal> {
    composite_detailed(pair, masks, params).map(|(w, r, _)| (w, r))
}

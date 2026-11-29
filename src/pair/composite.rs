//! The two-photo composite: every stage in one pass, in memory.
//!
//! The order follows `O = G·(B − A_B·h) + a·h`, then grain, then the mix
//! over A: align → check
//! → replace → dehaze → light → grain. The dehaze comes before the light gain
//! because the gain is fitted on haze-free values (`G = blur(N − a·h) /
//! blur(B_d)`, `B_d` the dehazed B) and A's own haze light is added back with
//! the same `h`; grain comes last so no later stage rescales it. Each stage
//! writes B's placed layer through one exact mixing rule
//! (`pixel::apply_rows`) over one outside layer (A, with the replace's fill
//! band), so running the stages on the mixed picture equals running them on
//! B's layer alone and mixing it over A at the end.
//!
//! [`Params::light`], [`Params::grain`] and [`Params::dehaze`] switch their
//! stages off; a stage switched off leaves the picture exactly as it was. The
//! picture is clamped to 0..=1 at the end only (the count is in the report).
//! Cancel is checked between stages on the calling thread
//! (`advisor::spend::cancelled`, thread-local, which worker threads of a
//! parallel loop cannot read). Nothing is written to disk: the workshop saves
//! the master. The pixel stages run on full-size frames (the workshop loads
//! them so): their px constants and the px they report are full-resolution
//! px of A.
//!
//! **Memory at full size** ([`composite_peak_mb`]; an estimate from the
//! buffers' sizes, not a measurement). The composite owns the pair, so it
//! lets go of B's own frame as soon as B is warped onto A, and of the
//! alignment's residual map at once (nothing after the alignment reads
//! either); the check's map goes as soon as the check returns, and the
//! aligned B after the dehaze. What is left at the replace's peak, per pixel
//! of A: A (12 bytes), aligned B (12) and its coverage (1), the picture
//! (12), the placed mask (4), the sky mask (4), the area's mask copy (4),
//! the content-edge plane the seam measure skips (1) and up to eight
//! byte-per-pixel flag planes (8) while it measures B's silhouette —
//! 58 bytes, 3.5 GB at 61 MP; the fill band and B's opacity
//! are kept only for pixels near the border. The alignment's own peak is A,
//! B, aligned B, its coverage and residual and the sky mask (33 bytes per A
//! pixel and 12 per B pixel). A fill photo is aligned while B's layer is
//! held (13 bytes more per A pixel, 12 per pixel of the fill photo), and its
//! merge holds A, the layer, the warped fill and one copy of it to resample
//! from (50 bytes per A pixel). The grain's brightness plane (4) comes after
//! the replace's flags are gone; the light and haze fits run on 8 px cells.

use super::dehaze::{self, Removal};
use super::grain;
use super::light;
use super::pixel::{seam_de, Outside};
use super::replace;
use super::types::{AlignReport, Aligned, Area, Caveat, CheckReport, CompositeReport, DisagreeKind, FillFrame, FillRefused, HazeOutcome, HazeReport, LightReport, Map, Masks, PairFrames, Params, Refusal, ScaleChoice, Tier, Work};

/// An area B covers less of than this keeps no caveat (the workshop's own
/// `covered < 0.995` line); the same floor for the haze left in place.
const UNCOVERED_MIN: f32 = 0.005;

/// Bytes per pixel of A held at the replace's peak, and per pixel of A and
/// of B at the alignment's (module docs).
const PEAK_BYTES_REPLACE: u64 = 58;
const PEAK_BYTES_ALIGN_A: u64 = 33;
const PEAK_BYTES_ALIGN_B: u64 = 12;
/// A fill photo's alignment beside B's layer, per pixel of A and of the
/// fill photo, and its merge per pixel of A (module docs).
const PEAK_BYTES_FILL_A: u64 = 46;
const PEAK_BYTES_FILL_F: u64 = 12;
const PEAK_BYTES_MERGE: u64 = 50;

/// The composite's memory peak at full size, MB, for photos of `a_px` and
/// `b_px` pixels and fill photos of `fill_px` pixels together (0: none): the
/// largest of the replace's, the alignment's and a fill photo's alignment
/// and merge (module docs) — the fill photos not yet placed are held all the
/// while, 12 bytes a pixel — and of reading a photo beside A: one full
/// develop ([`crate::jobs::PER_PHOTO_PEAK_COMMIT_MB`], the measured
/// per-photo constant) while A's frame (12 bytes a pixel) and the photos
/// read before it are held.
pub fn composite_peak_mb(a_px: u64, b_px: u64, fill_px: u64) -> u64 {
    let mb = |bytes: u64| bytes.div_ceil(1 << 20);
    let held = 12 * fill_px;
    let replace = mb(PEAK_BYTES_REPLACE * a_px);
    let align = mb(PEAK_BYTES_ALIGN_A * a_px + PEAK_BYTES_ALIGN_B * b_px + held);
    // B is read beside A; the last fill photo beside A, B and the others.
    let load = mb(12 * a_px + if fill_px == 0 { 0 } else { 12 * b_px + held }) + crate::jobs::PER_PHOTO_PEAK_COMMIT_MB;
    let fill = if fill_px == 0 { 0 } else { mb(PEAK_BYTES_FILL_A * a_px + PEAK_BYTES_FILL_F * fill_px + held).max(mb(PEAK_BYTES_MERGE * a_px + held)) };
    replace.max(align).max(load).max(fill)
}

/// [`Refusal::Cancelled`] once a stop was asked for on this thread.
fn stop() -> Result<(), Refusal> {
    if crate::advisor::spend::cancelled() { Err(Refusal::Cancelled) } else { Ok(()) }
}

/// The program's own caveats for `area`: no texture below tier `Pixel`, each
/// disagreement in the area (a viewpoint, light, other detail, or too little
/// detail to compare), the area's share B does not
/// cover, the skyline the alignment could not measure, and what the dehaze
/// and the light match could not do.
fn caveats(area: Area, align: &AlignReport, check: &CheckReport, uncovered: f32, haze: Option<&HazeReport>, light: Option<&LightReport>) -> Vec<Caveat> {
    let mut out = Vec::new();
    if align.regions.iter().any(|r| r.area == area && r.tier != Tier::Pixel) {
        out.push(Caveat::NoTexture { area });
    }
    for d in check.disagree.iter().filter(|d| d.area == area && d.share > 0.0) {
        match d.kind {
            DisagreeKind::Geometry => out.push(Caveat::Viewpoint { area, share: d.share, px: d.px }),
            DisagreeKind::Light => out.push(Caveat::Light { area, share: d.share }),
            DisagreeKind::Content => out.push(Caveat::OtherDetail { area, share: d.share }),
            DisagreeKind::NoDetail => out.push(Caveat::NoDetail { area, share: d.share }),
        }
    }
    if uncovered >= UNCOVERED_MIN {
        out.push(Caveat::Uncovered { area, share: uncovered });
    }
    out.extend(align.skyline_estimated().map(|share| Caveat::SkylineEstimated { share }));
    if let Some(h) = haze {
        let d = &h.detail;
        match d.outcome {
            HazeOutcome::Removed if d.left_share >= UNCOVERED_MIN => out.push(Caveat::HazeLeft { area, share: d.left_share }),
            HazeOutcome::Removed => {}
            HazeOutcome::NoHaze => out.push(Caveat::NoHaze { area }),
            why => out.push(Caveat::HazeNotRun { area, why }),
        }
        // A face whose colour line was measured but showed no clear minimum.
        let faces = d.components.iter().filter(|c| !c.clear && c.resid_at_0.is_finite()).count();
        if faces > 0 {
            out.push(Caveat::FacesKeptHaze { faces });
        }
    }
    if let Some(l) = light {
        let d = &l.detail;
        match d.choice {
            ScaleChoice::Chosen => {}
            ScaleChoice::FlatWon => {
                let flat = d.cv.iter().find(|p| p.scale_px.is_none()).map(|p| p.rms_log_err);
                let best = d.cv.iter().filter(|p| p.scale_px.is_some()).map(|p| p.rms_log_err).min_by(f32::total_cmp);
                out.push(Caveat::LightOneRatio { area, flat, best });
            }
            ScaleChoice::TooFewBlocks => out.push(Caveat::LightOneRatio { area, flat: None, best: None }),
        }
        if d.lights > 0 {
            out.push(Caveat::LightsKeptOut { count: d.lights });
        }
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
) -> Result<(Work, CompositeReport), Refusal> {
    let area = params.area;
    if align.regions.iter().any(|r| r.area == area && r.tier == Tier::None) {
        return Err(Refusal::NoBorder { area });
    }
    stop()?;
    let (mut work, replace, fill) = replace::replace_detail(pair, &aligned, masks, params)?;
    let outside = Outside { a: &pair.a, fill };
    stop()?;
    let (haze, field) = if params.dehaze {
        let (r, f) = dehaze::dehaze_in(&aligned.b_on_a, &aligned.covered, &outside, &mut work, masks, params, Removal::Subtract);
        (Some(r), f)
    } else {
        (None, None)
    };
    drop(aligned);
    stop()?;
    let light = if params.light { Some(light::match_light_in(pair, &outside, &mut work, masks, params, field.as_ref(), true)?) } else { None };
    stop()?;
    let grain = if params.grain { Some(grain::match_grain_in(pair, &outside, &mut work, masks, params, grain::SEED)?) } else { None };
    stop()?;
    let clipped_px = clamp_placed(&mut work);
    let seam = seam_de(&work.picture, &work.placed, &work.content_edge);
    let caveats = caveats(area, &align, &check, replace.detail.uncovered, haze.as_ref(), light.as_ref());
    let replaced_share = replace.replaced_share;
    let report = CompositeReport { align, check, replace, haze, light, grain, replaced_share, seam_de: seam, clipped_px, caveats, fills: Vec::new(), fills_refused: Vec::new() };
    Ok((work, report))
}

/// The long edge the composite keeps of the check's map, px: the measure's
/// working edge, so a composite's map shows what a measure's does.
pub const MAP_KEEP_EDGE: usize = 2048;

/// align → (fill photos) → check → replace → dehaze → light → grain, the
/// stages [`Params`] asks for, in memory (module docs); the picture is the
/// master's pixels to write, the report holds everything each stage
/// measured, and the check's map comes back at [`MAP_KEEP_EDGE`]. The pair
/// is taken whole so that B's own frame can go once B is warped onto A.
///
/// Each fill photo is aligned to A by the align block on its own and merged
/// into B's layer ([`super::fill`]) before anything reads that layer, in
/// their order; one that the alignment refuses, or that reaches nowhere B
/// does not, is
/// left out with its refusal ([`CompositeReport::fills_refused`]) and the
/// composite goes on without it.
pub fn composite(mut pair: PairFrames, fills: Vec<FillFrame>, masks: &Masks, params: &Params) -> Result<(Work, CompositeReport, Map), Refusal> {
    stop()?;
    let (mut aligned, align) = super::align(&pair, masks, params)?;
    // Nothing after the warp reads B's own frame or the residual map.
    pair.b.px = Vec::new();
    aligned.residual_px = Vec::new();
    let (mut reports, mut refused) = (Vec::new(), Vec::new());
    for (photo, fill) in fills.into_iter().enumerate() {
        stop()?;
        // The fill photo stands in for B while the alignment places it.
        let b = std::mem::replace(&mut pair.b, fill.frame);
        let (optics, scale) = (std::mem::replace(&mut pair.optics[1], fill.optics), std::mem::replace(&mut pair.full_scale[1], fill.full_scale));
        let got = super::align(&pair, masks, params);
        (pair.b, pair.optics[1], pair.full_scale[1]) = (b, optics, scale);
        match got {
            Ok((mut placed, fit)) => {
                placed.residual_px = Vec::new();
                match super::fill::merge(&mut aligned, placed, photo) {
                    Some(mut r) => {
                        r.align_tier = fit.regions.first().map(|g| g.tier);
                        (r.skyline, r.skyline_measured) = (fit.detail.skyline_residual, fit.detail.coverage.measured_share);
                        reports.push(r);
                    }
                    None => refused.push(FillRefused { photo, refusal: Refusal::NoOverlap { share: 0.0 } }),
                }
            }
            Err(Refusal::Cancelled) => return Err(Refusal::Cancelled),
            Err(refusal) => refused.push(FillRefused { photo, refusal }),
        }
    }
    stop()?;
    let (map, check) = super::check(&pair, &aligned, masks, params)?;
    let map = map.shrunk(MAP_KEEP_EDGE);
    let (work, mut report) = composite_aligned(&pair, aligned, align, check, masks, params)?;
    (report.fills, report.fills_refused) = (reports, refused);
    Ok((work, report, map))
}

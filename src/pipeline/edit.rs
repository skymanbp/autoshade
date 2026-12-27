//! The AI EDIT path — AI Analyze and AI adjust as ONE mechanism that edits
//! the develop's CONTROLS (owner's ruling, 2026-11-22). The only difference
//! between the two is the START: an analysis starts from the photograph's
//! initial develop (its calibration, nothing else), an adjust from the
//! variant's current recipe. No reverse fit runs: the result is the start's
//! controls with the model's edits on them, readable and adjustable by hand.
//!
//! One round: the start is rendered and measured in its areas (sky / ground /
//! subject / frame, [`crate::advisor::look`]); the model is shown that render,
//! the start's controls in compact form, the instruction and — when the
//! library guides — the references' measured areas mixed with the start by
//! the strength as TARGETS; it answers control edits and the look each area
//! or mask it touched should have ([`crate::advisor::edits`]). The engine
//! lays the edits on the start ([`super::edit_apply`]), cuts any new AI
//! selection locally, then DOSES each edited control until the measured
//! result reaches the stated look ([`super::dose`]) — bringing the engine's
//! own tools where the reply's controls fall short. The instruction check
//! and the revision rounds are `super::develop`'s.
//!
//! Everything that touches the outside — the source develop, the segmenter,
//! the reference pictures, the mask cutter and the judge's renders — goes
//! through [`EditTools`], so the tests drive the path with fakes.

use std::path::Path;

use anyhow::{Context, Result};

use super::dose::{self, Goal, Source};
use super::edit_apply::{self, GroupKind};
use crate::advisor::edits::{self, EditReply, ReferenceLine, ShownReference};
use crate::advisor::{HintPart, HintWay, HINT_POINTS};
use crate::advisor::look::{self, AreaLook, AreaName, AreaStatement};
use crate::config::Config;
use crate::rationale::Note;
use crate::recipe::EditRecipe;

type SourceFn<'a> = Box<dyn Fn(&Path, Option<&EditRecipe>) -> Result<(crate::render::Plate, EditRecipe)> + 'a>;
type MaskFn<'a> = Box<dyn Fn(&image::DynamicImage) -> Result<image::GrayImage> + 'a>;
type ReferenceFn<'a> = Box<dyn Fn(&Path) -> Result<Vec<u8>> + 'a>;
type MasksFn<'a> = Box<dyn Fn(&Path, &mut EditRecipe) -> Option<String> + 'a>;
type RenderFn<'a> = Box<dyn Fn(&Path, &EditRecipe) -> Result<image::DynamicImage> + 'a>;

/// The edit path's contact with the outside world.
pub struct EditTools<'a> {
    /// The photo's plate and the recipe the analysis STARTS from: for an
    /// analysis [`super::fit_source`] (the plate and the calibration-only
    /// recipe — the photograph's initial develop); for an adjust
    /// (`Some(base)`) the plate built under the base's own calibration.
    pub source: SourceFn<'a>,
    /// The sky mask of a frame, or why not.
    pub sky: MaskFn<'a>,
    /// The main subject's mask of a frame, or why not.
    pub subject: MaskFn<'a>,
    /// A reference photograph's picture, a JPEG at the advisor's edge.
    pub reference: ReferenceFn<'a>,
    /// Cut the selections of the masks an edit added (an `ai` sky, subject,
    /// object, face ...), in place; the warning for any left without pixels.
    pub masks: MasksFn<'a>,
    /// A recipe rendered from the photo at the advisor's edge (the judge's
    /// and the revision's pictures).
    pub render: RenderFn<'a>,
    /// Where to write what each round produced ([`dump`]), or `None`. A
    /// diagnostic switch: production reads `AUTOSHADE_EDIT_DUMP` once.
    pub dump: Option<std::path::PathBuf>,
}

impl<'a> EditTools<'a> {
    /// The production tools.
    pub fn production(cfg: &'a Config, sink: &'a dyn crate::diag::Sink) -> Self {
        EditTools {
            source: Box::new(|raw, base| match base {
                None => super::fit_source(raw),
                Some(b) => super::fit_source_under(raw, b),
            }),
            sky: Box::new(move |frame| mask_of(&crate::segment::SegmentOpts::from_config(cfg, "sky"), frame, "sky")),
            subject: Box::new(move |frame| mask_of(&crate::segment::SegmentOpts::from_config(cfg, "subject"), frame, "subject")),
            reference: Box::new(super::reference_preview),
            masks: Box::new(move |raw, recipe| super::resolve_develop_masks(cfg, raw, raw, recipe).warning()),
            // A RAW or a baked photo alike (`render::render_any`): the
            // judged loop's pictures of a JPEG were refused by the RAW-only
            // render, so its check was never sent.
            render: Box::new(move |raw, recipe| {
                let _permit = crate::decode::DecodePermit::acquire();
                crate::render::render_any(raw, recipe, Some(super::ADVISOR_PREVIEW_EDGE), sink)
            }),
            dump: crate::config::live_env_os("AUTOSHADE_EDIT_DUMP").map(std::path::PathBuf::from),
        }
    }
}

/// `base` with its rasters anchored to the photo's develop dir: a recipe as
/// the store and `/api/recipe` serve it names its masks' rasters by bare file
/// name, and a bare name read anywhere else resolves against the working
/// folder — the web adjust of 2026-11-23 rendered its base's AI masks inert
/// ("could not be loaded"), and the judge saw no pixels. Absolute paths (the
/// GUI's base, resolved where it was loaded) are kept as they are, and so is
/// every name when the photo has no develop dir yet (nothing there to name;
/// the store's resolver would disable the reference for good).
pub(crate) fn anchored_base(raw: &std::path::Path, base: Option<&EditRecipe>) -> Option<EditRecipe> {
    base.map(|b| {
        let mut b = b.clone();
        let dir = crate::store::develop_dir(raw);
        if dir.is_dir() {
            crate::store::resolve_mask_paths(&mut b, &dir);
        }
        b
    })
}

/// A unique scratch path under the temp root.
fn scratch(tag: &str, ext: &str) -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("autoshade-edit-{tag}-{}-{nanos}-{n}.{ext}", std::process::id()))
}

/// The mask `opts` cuts of `frame` by the local segmenter: the frame staged
/// to a temp PNG, segmented, read back bounded; both temp files removed.
fn mask_of(opts: &crate::segment::SegmentOpts, frame: &image::DynamicImage, tag: &str) -> Result<image::GrayImage> {
    let input = scratch("frame", "png");
    let output = scratch(tag, "png");
    let run = || -> Result<image::GrayImage> {
        frame.to_rgb8().save(&input).context("stage the frame for the segmenter")?;
        crate::segment::segment_file(opts, &input, &output)?;
        Ok(crate::render::open_mask_bounded(&output)?.to_luma8())
    };
    let mask = run();
    // Best effort: a temp file that cannot be removed is left to the OS.
    let _ = std::fs::remove_file(&input);
    let _ = std::fs::remove_file(&output);
    mask
}

/// `mask` at `w` x `h` (bilinear when it is another size).
pub(crate) fn mask_at(mask: &image::GrayImage, w: u32, h: u32) -> image::GrayImage {
    if mask.dimensions() == (w, h) {
        mask.clone()
    } else {
        image::imageops::resize(mask, w, h, image::imageops::FilterType::Triangle)
    }
}

/// An area's mask as the measurement reads it: the segmenter's alpha at the
/// frame's size, refined to the frame's own edges and widened where the
/// frame draws no edge (the zoned fit's own two steps), so an area's
/// boundary sits where the picture's does. Either step that abstains leaves
/// the alpha it was given.
fn soft_area_mask(frame: &image::DynamicImage, mask: &image::GrayImage) -> image::GrayImage {
    let m = mask_at(mask, frame.width(), frame.height());
    let m = match crate::mask_refine::guided_refine(frame, &m, crate::fit_zoned::MASK_REFINE_RADIUS, crate::fit_zoned::MASK_REFINE_EPSILON) {
        crate::mask_refine::RefineOutcome::Kept { mask, .. } => mask,
        crate::mask_refine::RefineOutcome::Abstained { .. } => m,
    };
    match crate::mask_refine::widen_smooth_feather(frame, &m) {
        crate::mask_refine::WidenOutcome::Widened { mask, .. } => mask,
        crate::mask_refine::WidenOutcome::Abstained { .. } => m,
    }
}

pub(crate) fn weights_of(mask: &image::GrayImage, w: u32, h: u32) -> Vec<f32> {
    mask_at(mask, w, h).pixels().map(|p| f32::from(p.0[0]) / 255.0).collect()
}

/// A frame's areas and what each measures, plus its Lab.
pub(crate) struct Measured {
    pub(crate) lab: Vec<[f32; 3]>,
    pub(crate) areas: Vec<look::Area>,
    pub(crate) looks: Vec<(AreaName, AreaLook)>,
}

/// Measure `img` in its areas: the sky weight off `sky` (none without one),
/// the subject off `subject` when it covers a meaningful share.
pub(crate) fn measure_areas(img: &image::DynamicImage, sky: Option<&image::GrayImage>, subject: Option<&image::GrayImage>) -> Measured {
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let lab = look::lab_of_image(&rgb);
    let weight = sky.map_or_else(|| vec![0.0; lab.len()], |m| weights_of(m, w, h));
    let subject = subject.map(|m| weights_of(m, w, h));
    let areas = look::areas_with_subject(&weight, subject.as_deref());
    let looks = areas.iter().map(|a| (a.name, look::measure(&lab, &a.weight))).collect();
    Measured { lab, areas, looks }
}

fn jpeg_of(img: &image::DynamicImage) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    img.to_rgb8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg).context("encode JPEG")?;
    Ok(out)
}

/// One reference prepared for the chain: its picture (only when it is
/// shown), its measured areas, its phrases and its weight (how close its
/// scene is); `named` when the photographer named it ([`named`]) rather
/// than the library finding it.
#[derive(Clone)]
pub(crate) struct PreparedReference {
    pub(crate) number: usize,
    pub(crate) jpeg: Option<Vec<u8>>,
    pub(crate) areas: Option<Vec<(AreaName, AreaLook)>>,
    pub(crate) phrases: Option<String>,
    pub(crate) weight: f64,
    pub(crate) named: bool,
}

/// Every reference the library returned, measured — from the store's cache
/// when its entry was measured before ([`super::statement_cache`]) — and its
/// picture kept when `show` (the opt-in). A picture that cannot be prepared
/// is named in the returned error line; the reference still goes as words.
fn prepare_references(hits: &[crate::library::Hit<'_>], tools: &EditTools<'_>, show: bool) -> (Vec<PreparedReference>, Option<String>) {
    let mut out = Vec::new();
    let mut err: Option<String> = None;
    for (i, h) in hits.iter().enumerate() {
        let cached = super::statement_cache::load(h.entry);
        let jpeg = if show || cached.is_none() {
            match (tools.reference)(Path::new(&h.entry.path)) {
                Ok(j) => Some(j),
                Err(e) => {
                    err.get_or_insert_with(|| crate::rationale::error_line(&e));
                    None
                }
            }
        } else {
            None
        };
        let areas = cached.or_else(|| {
            let img = image::load_from_memory(jpeg.as_deref()?).ok()?;
            let sky = (tools.sky)(&img).ok()?;
            let looks = measure_areas(&img, Some(&sky), None).looks;
            super::statement_cache::store(h.entry, &looks);
            Some(looks)
        });
        out.push(PreparedReference {
            number: i + 1,
            jpeg: if show { jpeg } else { None },
            areas,
            phrases: crate::library::phrases_line(h),
            weight: h.scene.max(0.0),
            named: false,
        });
    }
    (out, err)
}

/// The references' TARGET for each start area: the references that measured
/// an area of the same name, averaged by their weights, and the start moved
/// that far toward them by the strength (`start + s (references - start)`).
/// An area no reference measured has no target.
pub(crate) fn reference_targets(
    start: &[(AreaName, AreaLook)],
    references: &[(f64, &[(AreaName, AreaLook)])],
    strength: f32,
) -> Vec<(AreaName, AreaStatement)> {
    let s = strength.clamp(0.0, 1.0);
    let mut out = Vec::new();
    for (name, now) in start {
        let mut sum = ([0.0f64; 5], [[0.0f64; 2]; 3], 0.0f64);
        for (w, areas) in references {
            let Some((_, a)) = areas.iter().find(|(n, _)| n == name) else { continue };
            let w = w.max(1e-6);
            for k in 0..5 {
                sum.0[k] += w * f64::from(a.l[k]);
            }
            for k in 0..3 {
                for c in 0..2 {
                    sum.1[k][c] += w * f64::from(a.ab[k][c]);
                }
            }
            sum.2 += w;
        }
        if sum.2 <= 0.0 {
            continue;
        }
        let mix = |from: f32, to: f64| from + s * ((to / sum.2) as f32 - from);
        let mut run = f32::NEG_INFINITY;
        let l = std::array::from_fn(|k| {
            run = run.max(mix(now.l[k], sum.0[k]));
            run
        });
        let ab = std::array::from_fn(|k| std::array::from_fn(|c| mix(now.ab[k][c], sum.1[k][c])));
        out.push((*name, AreaStatement { l, ab }));
    }
    out
}

/// `r` without its framing (crop, straighten, upright): the dose measures
/// in the uncropped frame the areas were read in.
pub(crate) fn without_framing(r: &EditRecipe) -> EditRecipe {
    EditRecipe { crop: None, straighten_deg: 0.0, upright_transform: Vec::new(), ..r.clone() }
}

/// `r` developed on `plate` with the plug-ins it carries drawn over it, as
/// the photographer sees it.
pub(crate) fn rendered(plate: &crate::render::Plate, r: &EditRecipe) -> image::DynamicImage {
    crate::custom::applied::render(crate::render::develop_preview(plate, r), &r.modules)
}

/// What one round produced.
pub struct EditOutcome {
    /// The start with the dosed edits: every control the edits did not
    /// mention exactly as the start had it.
    pub recipe: EditRecipe,
    /// The model's sentence naming the look.
    pub look: String,
    /// The edits as answered, before the dose, in a few words
    /// (`advisor::edits::reply_words`): told to the next round when this one
    /// is thrown away.
    pub answered: String,
    /// Where the result stands against each goal, one line: what is still
    /// short, past or off by one visible step or more, or on target (the
    /// judge and the revision read it).
    pub reading: String,
    /// What the dose left visibly short, one line (empty when no goal has a
    /// number one visible step short of its look): the revision is asked for
    /// it.
    pub short: String,
    /// The reading at each stage of the dose: the edits as answered, the
    /// reply's own controls dosed, the engine's tools, after the guards.
    pub stages: Vec<(&'static str, String)>,
    /// The typed notes rendering the rationale's deterministic suffix.
    pub notes: Vec<Note>,
}

#[path = "edit_session.rs"]
mod session;
pub use session::EditSession;

#[path = "edit_named.rs"]
pub mod named;

#[path = "edit_card.rs"]
pub(crate) mod card;

#[path = "edit_footprints.rs"]
pub(crate) mod footprints;

/// The diagnostic dump (`AUTOSHADE_EDIT_DUMP`): what one paid round produced,
/// in its own folder (`round-1`, `round-2`): the start render that was
/// measured, its sky and subject masks, the dosed result at the dose's size,
/// and the parsed reply — in the answer's own shape, so the edit probe
/// replays it (`AUTOSHADE_EDIT_PROBE_REPLY`) — with the dose (each knob —
/// its group, its control, a tool or the reply's own — and its factor, the
/// readings, the reading at each stage). No file name, no key, no request
/// text.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dump(
    dir: &Path,
    frame: &image::DynamicImage,
    [sky, subject]: [Option<&image::GrayImage>; 2],
    result: &image::DynamicImage,
    reply: &EditReply,
    dosed: &dose::Dosed,
    labels: &[String],
    knobs: &[edit_apply::Knob],
    stages: &[(&'static str, String)],
) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    frame.to_rgb8().save(dir.join("edit-start.png"))?;
    if let Some(m) = sky {
        mask_at(m, frame.width(), frame.height()).save(dir.join("edit-sky.png"))?;
    }
    if let Some(m) = subject {
        mask_at(m, frame.width(), frame.height()).save(dir.join("edit-subject.png"))?;
    }
    result.to_rgb8().save(dir.join("edit-result.png"))?;
    let set = |v: &[edits::SetValue]| v.iter().map(|s| serde_json::json!({"control": s.control, "value": s.value})).collect::<Vec<_>>();
    let json = serde_json::json!({
        "look": reply.look,
        "guides": reply.guides,
        "global": set(&reply.global),
        "curves": reply.curves.iter().map(|c| serde_json::json!({"curve": c.curve, "points": c.points})).collect::<Vec<_>>(),
        "masks": reply.masks.iter().map(|m| serde_json::json!({
            "op": format!("{:?}", m.op).to_lowercase(), "name": m.name, "mask": m.mask, "range": m.range,
            "inverted": m.inverted, "exclude": m.exclude, "set": set(&m.set), "curve": m.curve
        })).collect::<Vec<_>>(),
        "expect": reply.expect.iter().map(|e| serde_json::json!({
            "area": e.area, "change": e.change, "L": e.look.l, "ab_shadows": e.look.ab[0], "ab_mids": e.look.ab[1], "ab_highlights": e.look.ab[2]
        })).collect::<Vec<_>>(),
        "departures": reply.departures.iter().map(|d| serde_json::json!({"area": d.area, "why": d.why})).collect::<Vec<_>>(),
        "dropped": reply.dropped,
        "dose": {
            "groups": labels,
            "knobs": knobs.iter().map(|k| serde_json::json!({"group": k.group, "control": k.key, "tool": k.tool})).collect::<Vec<_>>(),
            "factors": dosed.factors,
            "renders": dosed.renders,
            "held": dosed.held.iter().map(|(k, why)| serde_json::json!({"knob": k, "why": why})).collect::<Vec<_>>(),
            "readings": dosed.readings.iter().map(|r| r.line()).collect::<Vec<_>>(),
            "stages": stages.iter().map(|(s, r)| serde_json::json!({"stage": s, "reading": r})).collect::<Vec<_>>(),
        }
    });
    std::fs::write(dir.join("edit-reply.json"), serde_json::to_string_pretty(&json)?)?;
    Ok(())
}

/// The base areas' goals for one reply: per area, the references' target
/// unless the model named a departure for it (then its stated look), else
/// its stated look; an area whose goal asks for no visible change has none.
/// `group` is the globals' group (`usize::MAX` without global edits: the goal
/// is read, never dosed).
pub(crate) fn area_goals(
    measured: &Measured,
    targets: &[(AreaName, AreaStatement)],
    reply: &EditReply,
    group: usize,
) -> Vec<Goal> {
    let mut out = Vec::new();
    for (area, (name, start)) in measured.areas.iter().zip(&measured.looks) {
        let stated = reply.expect.iter().find(|e| e.area == name.as_str()).map(|e| e.look);
        let target = targets.iter().find(|(n, _)| n == name).map(|(_, t)| *t);
        let departs = reply.departures.iter().any(|d| d.area == name.as_str());
        let (goal, source) = match (target, stated) {
            (Some(_), Some(s)) if departs => (s, Source::Stated),
            (Some(t), _) => (t, Source::References),
            (None, Some(s)) => (s, Source::Stated),
            (None, None) => continue,
        };
        if dose::distance(start, &goal) < dose::GOAL_MIN_DISTANCE {
            continue;
        }
        out.push(Goal { left: [false; 11], stand: [None; 11], label: name.as_str().to_string(), source, group, weight: area.weight.clone(), start: *start, goal });
    }
    out
}

/// A mask's coverage as the render applies it, at the plate's size: its
/// selection in the frame the preview evaluates it in
/// (`render::preview_mask_coverage`), times its range judged on the develop
/// AS IT STANDS WHEN THE MASK RUNS — the globals and the masks before it
/// applied — since a range reads the developed pixels, not the source's (a
/// darkening global edit lets a luminance range take in more of the frame).
/// `index` counts the masks of the layer in focus, the ones the round edits;
/// what stands before one is [`EditRecipe::before_mask`]'s answer.
pub(crate) fn coverage_of(m: &crate::recipe::LocalAdjustment, index: usize, plate: &image::DynamicImage, recipe: &EditRecipe) -> Vec<f32> {
    let unranged = crate::recipe::LocalAdjustment { range: None, ..m.clone() };
    let mut cov: Vec<f32> =
        crate::render::preview_mask_coverage(&unranged, plate, recipe).pixels().map(|p| f32::from(p.0[0]) / 255.0).collect();
    if let Some(rm) = &m.range {
        let prefix = without_framing(&recipe.before_mask(index));
        let before = crate::render::develop_preview(plate, &prefix).to_rgb8();
        for (c, p) in cov.iter_mut().zip(before.pixels()) {
            if *c > 0.0 {
                *c *= crate::render::range_weight(rm, &p.0.map(|v| f32::from(v) / 255.0));
            }
        }
    }
    cov
}

/// Each mask group's goal: the look stated for it, measured over its
/// coverage in the edited recipe on the dose's plate.
pub(crate) fn mask_goals(
    applied: &edit_apply::Applied,
    edited: &EditRecipe,
    plate: &image::DynamicImage,
    start_lab: &[[f32; 3]],
    reply: &EditReply,
) -> (Vec<Goal>, Vec<(usize, Vec<f32>)>) {
    let mut goals = Vec::new();
    let mut coverage = Vec::new();
    for (g, group) in applied.groups.iter().enumerate() {
        let (GroupKind::Mask(name), Some(i)) = (&group.kind, group.mask_index()) else { continue };
        let Some(m) = edited.masks.get(i) else { continue };
        let cov = coverage_of(m, i, plate, edited);
        if let Some(e) = reply.expect.iter().find(|e| &e.area == name) {
            let start = look::measure(start_lab, &cov);
            let goal = if e.change { changed(&start, &e.look) } else { e.look };
            if start.share > 0.0 && dose::distance(&start, &goal) >= dose::GOAL_MIN_DISTANCE {
                goals.push(Goal { left: [false; 11], stand: [None; 11], label: name.clone(), source: Source::Stated, group: g, weight: cov.clone(), start, goal });
            }
        }
        coverage.push((g, cov));
    }
    (goals, coverage)
}

/// A look stated as a CHANGE (`d`: five dL*, three (da*, db*)) laid on the
/// region's measured `start`: L* within 0..100 and non-decreasing, a* b*
/// within -100..100.
pub(crate) fn changed(start: &look::AreaLook, d: &AreaStatement) -> AreaStatement {
    let mut run = 0.0f32;
    let l = std::array::from_fn(|k| {
        run = run.max((start.l[k] + d.l[k]).clamp(0.0, 100.0));
        run
    });
    let ab = std::array::from_fn(|k| std::array::from_fn(|c| (start.ab[k][c] + d.ab[k][c]).clamp(-100.0, 100.0)));
    AreaStatement { l, ab }
}

/// How far a number a part of the check's hint binds must move against it
/// to be bound ([`bound_by_hint`]).
pub const AGAINST_MIN: f32 = 2.0;

/// The numbers (0..5 the L* anchors, 5..11 the bands' a* b*) of a stated
/// look that its group's OWN edits, as answered and measured by themselves
/// (`own`, over the look's region), move AWAY from it by one visible step
/// ([`dose::GOAL_MIN_DISTANCE`]) or more: the look moves the number by
/// [`dose::OWN_MIN`] or more one way and the edits move it the other, or the
/// look HOLDS it (moves it less than that) and the edits move it. Each of
/// the eleven alike. A hold guards against another group's spill, which
/// `own` leaves out; against the region's own controls it is the model's
/// contradiction, and the controls stand (round 22: a hold its own edits
/// moved kept the dose cutting them, the overcast photograph's lifted
/// blacks among them).
pub(crate) fn against_own(start: &look::AreaLook, goal: &AreaStatement, own: &look::AreaLook) -> Vec<usize> {
    (0..11)
        .filter(|&k| {
            let s = number(&start.l, &start.ab, k);
            let (asked, moved) = (number(&goal.l, &goal.ab, k) - s, number(&own.l, &own.ab, k) - s);
            moved.abs() >= dose::GOAL_MIN_DISTANCE && (asked.abs() < dose::OWN_MIN || asked * moved < 0.0)
        })
        .collect()
}

/// Does a stated look move number `k` WITH its group's own edits (`own`): the
/// look moves it a visible step or more, the edits the same way?
pub(crate) fn moves_with_own(start: &look::AreaLook, goal: &AreaStatement, own: &look::AreaLook, k: usize) -> bool {
    let s = number(&start.l, &start.ab, k);
    let (asked, moved) = (number(&goal.l, &goal.ab, k) - s, number(&own.l, &own.ab, k) - s);
    asked * moved > 0.0 && asked.abs() >= dose::GOAL_MIN_DISTANCE && moved.abs() >= dose::OWN_MIN
}

/// "its midtone colour b* and its highlight colour b* left the look: its own
/// edits move them away from it; the controls stand".
pub(crate) fn left_words(numbers: &[usize]) -> String {
    let name = |k: usize| {
        if k < 5 {
            format!("its {} L*", HINT_POINTS[k])
        } else {
            format!("its {} {}", HINT_POINTS[5 + (k - 5) / 2], if (k - 5).is_multiple_of(2) { "a*" } else { "b*" })
        }
    };
    let names: Vec<String> = numbers.iter().map(|&k| name(k)).collect();
    format!("{} left the look: its own edits move {} away from it; the controls stand", names.join(" and "), if numbers.len() == 1 { "it" } else { "them" })
}

/// Number `k` of a look's eleven: the five L* anchors, then a* and b* of the
/// shadows, midtones and highlights.
fn number(l: &[f32; 5], ab: &[[f32; 2]; 3], k: usize) -> f32 {
    if k < 5 { l[k] } else { ab[(k - 5) / 2][(k - 5) % 2] }
}

/// Does a change `d` go against `way` (0 hold, 1 up, -1 down) by at least
/// [`AGAINST_MIN`]: a held number moved that far, or one moved that far the
/// other way?
fn against_way(d: f32, way: i8) -> bool {
    if way == 0 { d.abs() >= AGAINST_MIN } else { d * f32::from(way) <= -AGAINST_MIN }
}

/// Is a colour HOLD on number `k` (an a* or b* of one band) one the asked
/// controls cannot keep: the edits as answered (`answered`, else the stated
/// look) move it by [`AGAINST_MIN`] or more, and the stated look moves the
/// same axis of ANOTHER band that far the same way — the look asks the
/// region's colour moved, and its controls move every band of it together.
/// No control the edit can bring moves one band's colour apart (the engine's
/// colour tools, saturation, Temp, Tint and the swatch, move them all); the
/// tone points have the highlights, shadows, whites and blacks.
fn colour_hold_conflicts(goal: &Goal, answered: Option<&look::AreaLook>, k: usize) -> bool {
    if k < 5 {
        return false;
    }
    let s = |k: usize| number(&goal.start.l, &goal.start.ab, k);
    let asked = |k: usize| number(&goal.goal.l, &goal.goal.ab, k) - s(k);
    let moved = answered.map_or_else(|| asked(k), |a| number(&a.l, &a.ab, k) - s(k));
    let axis = (k - 5) % 2;
    moved.abs() >= AGAINST_MIN && (0..3).map(|b| 5 + 2 * b + axis).filter(|&o| o != k).any(|o| asked(o) * moved > 0.0 && asked(o).abs() >= AGAINST_MIN)
}

/// `goal` bound by the parts of the check's hint that name its region: each
/// number a part binds that the goal's stated look, or the edits as answered
/// (`answered`, measured over the region), move against it ([`against_way`])
/// is set back to the start — the hint stands over the reply's stated look.
/// It is bound BEFORE the own-edits rule is read ([`against_own`]): a number
/// it holds that the region's own controls move a visible step leaves like
/// any other, and the controls stand — pulling them back is the revision's
/// act, never the dose's (round 22). The bridge of 2026-11-24: the check
/// asked the blacks kept black; the revision stated its black point 1 L* up
/// and its controls raised it 2.6 — the reading says so, the judge sees it.
///
/// The hint goes through the same contradiction rule: a colour hold the
/// asked controls cannot keep ([`colour_hold_conflicts`]) does not bind —
/// the instruction outranks the check's side note, and what in the region
/// should keep its colour belongs outside the mask's selection (the brick of
/// 2026-11-24: "keep the roof and the window trims neutral" became "the
/// brick's highlight colour: hold", and the dose cut every warm control of
/// the brick to hold it). What bound it, and what it left unbound, in words.
pub(crate) fn bound_by_hint(goal: &mut Goal, hint: &[HintPart], answered: Option<&look::AreaLook>) -> (Vec<String>, Vec<String>) {
    let (mut out, mut unbound) = (Vec::new(), Vec::new());
    for part in hint.iter().filter(|p| p.area == goal.label) {
        let mut bound = false;
        if part.way == HintWay::Hold && part.numbers().iter().any(|&(k, _)| colour_hold_conflicts(goal, answered, k)) {
            unbound.push(format!(
                "the check's hint to keep its {} as it was is not held: its look moves the colour of every band, and so do its controls; what in it should keep its colour belongs outside its selection",
                HINT_POINTS[part.point]
            ));
            continue;
        }
        for (k, way) in part.numbers() {
            let s = number(&goal.start.l, &goal.start.ab, k);
            let stated = against_way(number(&goal.goal.l, &goal.goal.ab, k) - s, way);
            if stated || answered.is_some_and(|a| against_way(number(&a.l, &a.ab, k) - s, way)) {
                if k < 5 {
                    goal.goal.l[k] = s;
                } else {
                    goal.goal.ab[(k - 5) / 2][(k - 5) % 2] = s;
                }
                bound = true;
            }
        }
        if bound {
            let point = HINT_POINTS[part.point];
            out.push(if part.way == HintWay::Hold {
                format!("its {point} held as the check's hint says")
            } else {
                format!("its {point} not moved against the check's hint")
            });
        }
    }
    (out, unbound)
}

/// A goal for a region the hint names that the revision states no look for:
/// the edits as answered (`answered`, measured over the region), each number
/// a part binds that they move against it set back to the start. `None` when
/// they move none so — nothing to bind.
pub(crate) fn hint_goal(label: &str, start: look::AreaLook, weight: Vec<f32>, group: usize, answered: &look::AreaLook, hint: &[HintPart]) -> Option<Goal> {
    let mut goal = Goal { left: [false; 11], stand: [None; 11], label: label.to_string(), source: Source::Stated, group, weight, start, goal: AreaStatement { l: answered.l, ab: answered.ab } };
    (!bound_by_hint(&mut goal, hint, None).0.is_empty()).then_some(goal)
}

/// The references as the edit request and the judge describe them.
pub(crate) fn reference_lines(refs: &[PreparedReference]) -> Vec<ReferenceLine<'_>> {
    refs.iter().map(|r| ReferenceLine { number: r.number, phrases: r.phrases.as_deref(), areas: r.areas.as_deref() }).collect()
}

/// The references shown as pictures.
pub(crate) fn shown_references(refs: &[PreparedReference]) -> Vec<ShownReference<'_>> {
    refs.iter().filter_map(|r| r.jpeg.as_deref().map(|jpeg| ShownReference { number: r.number, jpeg })).collect()
}

#[cfg(test)]
#[path = "edit_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "edit_guard_tests.rs"]
mod guard_tests;

#[cfg(test)]
#[path = "edit_round20_tests.rs"]
mod round20_tests;

#[cfg(test)]
#[path = "edit_round22_tests.rs"]
mod round22_tests;

#[cfg(test)]
#[path = "edit_round24_tests.rs"]
mod round24_tests;

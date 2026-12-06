//! The executor's two-photo steps: `measure` and `composite`, the
//! bench checks every step naming another photo passes before it runs or is
//! held, the stack's pre-flight, and the lines the PROGRAM says itself from
//! the pair blocks' reports.
//!
//! The blocks are reached through [`PairTools`], a set of closures like
//! [`crate::pipeline::edit::EditTools`], so tests fake them. The production
//! set loads both photos through A's base part (`pair::load`), cuts the
//! areas on A (`pair::Masks::cut`) and runs `pair::align`, `pair::check` and
//! `pair::composite`; a block's [`Refusal`] comes back as a failed step with
//! the refusal's own sentence. The CLI's `pair` commands and the window run
//! the same two production functions ([`measure_files`],
//! [`composite_files`]).

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::json;

use super::{failed, jpeg, note, refused, Session, Tools};
use crate::pair::{self, AlignReport, Area, Caveat, CheckReport, CompositeReport, DisagreeKind, HazeOutcome, Map, Params, Rect, Refusal, Tier};
use crate::rationale::Note;
use crate::recipe::EditRecipe;
use crate::render::{BakedGeometry, BasePart};
use crate::workshop::{bench_index, bench_letter, caption, keys, Outcome, Region, Step, BENCH_PICTURE_EDGE};

/// The long edge both photos are loaded at for a `measure`, px.
pub const MEASURE_EDGE: u32 = 2048;

/// The long edge of a measure's map picture, px.
pub const MAP_EDGE: u32 = 1024;

/// What a `measure` is asked: photo A (the canvas photo's active pixels),
/// the photo A's pixels were made from (`a` itself when A is the photo; a
/// card's master carries no lens metadata, so the lens and the full size are
/// read from it, `pair::load::Photo`), photo B, A's base part, the areas and
/// the user's box on A's MASTER frame (`pair::regions::seen_box_to_master`
/// and `plate_box_to_master` put it there). B is a bench photo, a file the
/// user put there, so it is its own source.
pub struct MeasureJob<'p> {
    pub a: &'p Path,
    pub a_source: &'p Path,
    pub b: &'p Path,
    pub part: &'p BasePart,
    pub areas: &'p [Area],
    pub region: Option<Rect>,
}

/// What a `measure` found: the alignment, the check, and the map as a JPEG.
pub struct Measured {
    pub align: AlignReport,
    pub check: CheckReport,
    pub map: Option<Vec<u8>>,
}

/// What a `composite` is asked: as [`MeasureJob`], with the blocks' params
/// and the fill photos (bench photos, each its own source) in order.
pub struct CompositeJob<'p> {
    pub a: &'p Path,
    pub a_source: &'p Path,
    pub b: &'p Path,
    pub fills: &'p [PathBuf],
    pub part: &'p BasePart,
    pub params: &'p Params,
    pub region: Option<Rect>,
}

/// What the composite was budgeted in memory before it started: the
/// estimate of its peak ([`pair::composite_peak_mb`]) and the machine's free
/// memory then ([`crate::jobs::free_memory_mb`], `None`: the OS would not
/// say), MB.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize)]
pub struct Memory {
    pub estimate_mb: u64,
    pub free_mb: Option<u64>,
}

/// A composite's pixels, the lens geometry in them (A's), its report, the
/// check's map as a JPEG, and its memory budget.
pub struct Composited {
    pub picture: image::DynamicImage,
    pub baked: Option<BakedGeometry>,
    pub report: CompositeReport,
    pub map: Option<Vec<u8>>,
    pub memory: Memory,
}

type MeasureFn<'a> = Box<dyn Fn(&MeasureJob<'_>) -> Result<Measured> + 'a>;
type CompositeFn<'a> = Box<dyn Fn(&CompositeJob<'_>) -> Result<Composited> + 'a>;
type StackCheckFn<'a> = Box<dyn Fn(&Path, &Path, &BasePart) -> Result<(), Refusal> + 'a>;
type PictureFn<'a> = Box<dyn Fn(&Path) -> Result<Vec<u8>> + 'a>;

/// What the two-photo steps reach the outside through. `measure` and
/// `composite` fail with a [`Refusal`] inside the error when a block says no.
pub struct PairTools<'a> {
    pub measure: MeasureFn<'a>,
    pub composite: CompositeFn<'a>,
    /// Could A and B be stacked ([`pair::load::stack_compatible_files`])?
    pub stack_check: StackCheckFn<'a>,
    /// A bench photo as it opened, a JPEG at [`BENCH_PICTURE_EDGE`].
    pub picture: PictureFn<'a>,
}

impl<'a> PairTools<'a> {
    /// The production set.
    pub fn production(cfg: &'a crate::config::Config, sink: &'a dyn crate::diag::Sink) -> Self {
        PairTools {
            measure: Box::new(move |job| measure_files(cfg, sink, job)),
            composite: Box::new(move |job| composite_files(cfg, sink, job)),
            stack_check: Box::new(pair::load::stack_compatible_files),
            picture: Box::new(|p| jpeg(&crate::render::source_pixels(p, Some(BENCH_PICTURE_EDGE))?)),
        }
    }
}

/// A photo that could not be read, as the blocks refuse it.
/// Its root cause only, so no file path reaches the planner.
fn unreadable(e: anyhow::Error) -> Refusal {
    Refusal::Unreadable { photo: "A or B".to_string(), why: e.root_cause().to_string() }
}

/// The production `measure`: both photos at [`MEASURE_EDGE`], the areas cut
/// on A, `pair::align` then `pair::check`, and the map drawn on A. A block's
/// no is the [`Refusal`] inside the error.
pub fn measure_files(cfg: &crate::config::Config, sink: &dyn crate::diag::Sink, job: &MeasureJob<'_>) -> Result<Measured> {
    let a = pair::load::Photo { pixels: job.a, source: job.a_source };
    let frames = pair::load::load_working(a, pair::load::Photo::itself(job.b), job.part, MEASURE_EDGE).map_err(unreadable)?;
    let seg = pair::regions::production_segmenter(cfg, sink);
    let masks = pair::Masks::cut(&frames.a, (frames.a.w, frames.a.h), job.areas, job.region, Some(&*seg))?;
    let params = Params { areas: job.areas.to_vec(), ..Params::default() };
    let (aligned, align) = pair::align(&frames, &masks, &params)?;
    let (map, check) = pair::check(&frames, &aligned, &masks, &params)?;
    Ok(Measured { map: map_jpeg(&frames.a, &map).ok(), align, check })
}

/// The memory a composite of `a` and `b` (and the fill photos `fills`) at
/// full size is budgeted, or the refusal when the machine's free memory does
/// not hold it.
pub fn composite_memory(a: &Path, b: &Path, fills: &[PathBuf]) -> Result<Memory, Refusal> {
    let px = |p: &Path| pair::load::full_pixels(p).map_err(unreadable);
    let mut fill_px = 0;
    for f in fills {
        fill_px += px(f)?;
    }
    memory_verdict(pair::composite_peak_mb(px(a)?, px(b)?, fill_px), crate::jobs::free_memory_mb())
}

/// The composite's estimate against the machine's free memory, MB: refused
/// when the free memory does not hold it; a machine that will not say
/// (`None`) is not refused. The machine's fact comes in as an argument, as
/// in `jobs::plan_with_peak`, so a test can state it.
pub(crate) fn memory_verdict(estimate_mb: u64, free_mb: Option<u64>) -> Result<Memory, Refusal> {
    match free_mb {
        Some(free) if free < estimate_mb => Err(Refusal::NoMemory { need_mb: estimate_mb, free_mb: free }),
        _ => Ok(Memory { estimate_mb, free_mb }),
    }
}

/// The production `composite`: refused before anything is read when the
/// machine's free memory does not hold its peak ([`composite_memory`]); both
/// photos at full size, the area cut on A, and `pair::composite`, which takes
/// the frames and lets B's go once it is warped. A block's no is the
/// [`Refusal`] inside the error.
pub fn composite_files(cfg: &crate::config::Config, sink: &dyn crate::diag::Sink, job: &CompositeJob<'_>) -> Result<Composited> {
    let memory = composite_memory(job.a, job.b, job.fills)?;
    let a = pair::load::Photo { pixels: job.a, source: job.a_source };
    let frames = pair::load::load_full(a, pair::load::Photo::itself(job.b), job.part).map_err(unreadable)?;
    let fills = job
        .fills
        .iter()
        .map(|p| {
            let frame = pair::load::frame(p, job.part, None)?;
            Ok(pair::FillFrame { frame, optics: pair::load::optics(p), full_scale: 1.0 })
        })
        .collect::<Result<Vec<_>>>()
        .map_err(unreadable)?;
    let seg = pair::regions::production_segmenter(cfg, sink);
    let mut areas = job.params.areas.clone();
    areas.push(job.params.area);
    let masks = pair::Masks::cut(&frames.a, (frames.a.w, frames.a.h), &areas, job.region, Some(&*seg))?;
    let baked = frames.a.baked.clone();
    let (work, report, map) = pair::composite(frames, fills, &masks, job.params)?;
    drop(masks);
    let map = map_jpeg(&work.picture, &map).ok();
    let picture = work.picture.image().ok_or_else(|| anyhow::anyhow!("the composite's size does not fit an image"))?;
    Ok(Composited { picture, baked, report, map, memory })
}

/// The map over the picture `a` (A, or the composite made on it): the
/// picture in grey, each disagreement in its colour (red a viewpoint, yellow
/// light, blue content, a flat pale grey too little detail to compare), and
/// violet where B does not reach, as a JPEG at
/// [`MAP_EDGE`]. A picture of another size than the map is read at the
/// nearest pixel.
pub fn map_jpeg(a: &pair::Frame, map: &Map) -> Result<Vec<u8>> {
    let (sx, sy) = (a.w as f64 / map.w.max(1) as f64, a.h as f64 / map.h.max(1) as f64);
    let img = image::RgbImage::from_fn(map.w as u32, map.h as u32, |x, y| {
        let k = y as usize * map.w + x as usize;
        let (ax, ay) = ((((x as f64 + 0.5) * sx) as usize).min(a.w.saturating_sub(1)), (((y as f64 + 0.5) * sy) as usize).min(a.h.saturating_sub(1)));
        let grey = match a.px.get(ay * a.w + ax) {
            Some(p) => 0.15 + 0.6 * (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]),
            None => 0.3,
        };
        let tint = match map.kind.get(k).copied().flatten() {
            None if map.outside.get(k).copied().unwrap_or(false) => [0.55, 0.30, 0.75],
            None => return image::Rgb([(grey.clamp(0.0, 1.0) * 255.0) as u8; 3]),
            Some(DisagreeKind::Geometry) => [0.92, 0.16, 0.16],
            Some(DisagreeKind::Light) => [0.95, 0.80, 0.12],
            Some(DisagreeKind::Content) => [0.16, 0.36, 0.92],
            // Flat: it covers the picture's own texture, which is what
            // could not be compared there.
            Some(DisagreeKind::NoDetail) => return image::Rgb([212, 212, 216]),
        };
        image::Rgb(tint.map(|c: f32| ((0.75 * c + 0.25 * grey).clamp(0.0, 1.0) * 255.0) as u8))
    });
    jpeg(&crate::render::thumbnail(&image::DynamicImage::ImageRgb8(img), MAP_EDGE, MAP_EDGE))
}

/// Why the turn calls its planner again.
pub(super) enum Again {
    /// A step failed, or the reply could not be used.
    Failed,
    /// A run of measures ended the reply; their maps are the turn's
    /// ([`TurnPictures`]).
    Measured,
}

/// What one turn adds to the planner's pictures: the labels named in the
/// photographer's message and in the turn's steps, and one map per photo
/// measured in the turn — a later measure of the same photo replaces its
/// map. Made afresh for every turn.
#[derive(Debug, Default, Clone)]
pub struct TurnPictures {
    named: Vec<String>,
    /// Each measured photo's label, its map's caption and the map.
    maps: Vec<(String, String, Vec<u8>)>,
}

impl TurnPictures {
    /// A new turn on the photographer's message `text`.
    pub fn begin(&mut self, text: &str) {
        *self = TurnPictures { named: crate::workshop::mentioned(text), maps: Vec::new() };
    }

    /// The photos `steps` name.
    pub fn named(&mut self, steps: &[Step]) {
        self.named.extend(steps.iter().flat_map(Step::photos));
    }

    /// Measure `who` drew `map` (on the canvas photo `canvas`), or none: it
    /// replaces any map of `who` this turn.
    pub fn measured(&mut self, canvas: &str, who: &str, map: Option<Vec<u8>>) {
        self.maps.retain(|(l, _, _)| l != who);
        self.maps.extend(map.map(|m| (who.to_string(), caption::map(canvas, who), m)));
    }

    /// After `o` of `step`: a measure keeps its map and asks for the
    /// re-plan; any other step asks for none.
    pub(super) fn after(&mut self, step: &Step, o: &Outcome) -> Option<Again> {
        let Step::Measure { other, .. } = step else { return None };
        self.measured("A", &label(other), o.preview.clone());
        o.replan.then_some(Again::Measured)
    }

    /// One call's pictures under the budget ([`crate::workshop::pictures::budget`]).
    pub fn pictures(&self, canvas: Option<Vec<u8>>, opened: Option<Vec<u8>>, others: &[(String, PathBuf)], picture: impl FnMut(&Path) -> Result<Vec<u8>>) -> crate::workshop::Budgeted {
        let maps: Vec<(String, Vec<u8>)> = self.maps.iter().map(|(_, c, m)| (c.clone(), m.clone())).collect();
        let set = crate::workshop::Pictures { canvas, opened, maps: &maps, others, named: &self.named };
        crate::workshop::pictures::budget(set, picture)
    }
}

fn label(s: &str) -> String {
    s.trim().to_uppercase()
}

fn pct(share: f32) -> String {
    format!("{:.0}", share * 100.0)
}

fn rect(r: Region) -> Rect {
    Rect { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

/// A block's no, or the error of a production read, as a failed step: a
/// [`Refusal`]'s own sentence when it is one.
fn pair_failed(e: anyhow::Error) -> Outcome {
    match e.downcast_ref::<Refusal>() {
        Some(r) => failed(r.why()),
        None => failed(crate::rationale::error_line(&e)),
    }
}

/// The measure's own line: each area's fit and the exposure difference.
pub fn measured_note(other: &str, align: &AlignReport, check: &CheckReport) -> Note {
    note(keys::PAIR_MEASURED, vec![("other", other.to_string()), ("regions", fits_words(align)), ("ev", format!("{:.1}", check.ev))])
}

/// The skyline line, from the share the alignment could not measure.
fn skyline_note(align: &AlignReport) -> Option<Note> {
    align.skyline_estimated().map(|s| note(keys::PAIR_SKYLINE_ESTIMATED, vec![("share", pct(s))]))
}

/// One disagreement's line: what was measured there.
fn disagree_note(other: &str, area: Area, kind: DisagreeKind, share: f32, px: f32) -> Note {
    let mut args = vec![("other", other.to_string()), ("area", area.name().to_string()), ("share", pct(share))];
    let key = match kind {
        DisagreeKind::Geometry => {
            args.push(("px", if px.is_finite() { format!("{px:.0}") } else { "?".to_string() }));
            keys::CANNOT_VIEWPOINT
        }
        DisagreeKind::Light => keys::CANNOT_LIGHT,
        DisagreeKind::Content => keys::PAIR_OTHER_DETAIL,
        DisagreeKind::NoDetail => keys::PAIR_NO_DETAIL,
    };
    note(key, args)
}

/// The program's lines after a measure: each area that does not line up
/// pixel for pixel, each disagreement as what was measured (a shift, a
/// light, other detail, too little detail), each area that B does not
/// wholly cover, and the part of the skyline the fit could not be measured
/// on.
pub fn measure_caveats(other: &str, align: &AlignReport, check: &CheckReport) -> Vec<Note> {
    let mut out = Vec::new();
    for r in align.regions.iter().filter(|r| r.tier != Tier::Pixel) {
        out.push(note(keys::PAIR_NO_TEXTURE, vec![("other", other.to_string()), ("area", r.area.name().to_string())]));
    }
    for d in &check.disagree {
        out.push(disagree_note(other, d.area, d.kind, d.share, d.px));
    }
    for r in align.regions.iter().filter(|r| r.covered < 0.995) {
        out.push(note(keys::PAIR_UNCOVERED, vec![("other", other.to_string()), ("area", r.area.name().to_string()), ("share", pct(1.0 - r.covered))]));
    }
    out.extend(skyline_note(align));
    out
}

/// One caveat of a composite as the program's line; `share` is the area's
/// share of the frame (the small-area light line).
fn caveat_note(other: &str, c: &Caveat, share: f32) -> Note {
    let s = |v: &str| v.to_string();
    let named = |key: &'static str, area: Area, share: Option<f32>| {
        let mut args = vec![("other", s(other)), ("area", s(area.name()))];
        args.extend(share.map(|v| ("share", pct(v))));
        note(key, args)
    };
    match *c {
        Caveat::NoTexture { area } => named(keys::PAIR_NO_TEXTURE, area, None),
        Caveat::Viewpoint { area, share, px } => disagree_note(other, area, DisagreeKind::Geometry, share, px),
        Caveat::OtherDetail { area, share } => disagree_note(other, area, DisagreeKind::Content, share, f32::NAN),
        Caveat::NoDetail { area, share } => disagree_note(other, area, DisagreeKind::NoDetail, share, f32::NAN),
        Caveat::Light { area, share } => named(keys::CANNOT_LIGHT, area, Some(share)),
        Caveat::Uncovered { area, share } => named(keys::PAIR_UNCOVERED, area, Some(share)),
        Caveat::SkylineEstimated { share } => note(keys::PAIR_SKYLINE_ESTIMATED, vec![("share", pct(share))]),
        Caveat::HazeLeft { area, share } => named(keys::HAZE_LEFT, area, Some(share)),
        Caveat::NoHaze { area } => named(keys::NO_HAZE, area, None),
        Caveat::HazeNotRun { area, why } => match why {
            HazeOutcome::NoAirlight => named(keys::HAZE_NO_HORIZON_SKY, area, None),
            HazeOutcome::TooFewRows { rows } => note(keys::HAZE_FEW_ROWS, vec![("area", s(area.name())), ("rows", rows.to_string())]),
            HazeOutcome::PoorGroundFit { rms } => note(keys::HAZE_POOR_FIT, vec![("area", s(area.name())), ("misfit", format!("{rms:.3}"))]),
            HazeOutcome::FitOnBound { .. } => named(keys::HAZE_FIT_AT_EDGE, area, None),
            HazeOutcome::NoSky | HazeOutcome::Removed | HazeOutcome::NoHaze => named(keys::HAZE_NO_SKY, area, None),
        },
        Caveat::LightOneRatio { area, flat: Some(flat), best: Some(best) } => {
            note(keys::LIGHT_ONE_RATIO, vec![("area", s(area.name())), ("flat", format!("{flat:.3}")), ("best", format!("{best:.3}"))])
        }
        Caveat::LightOneRatio { area, .. } => named(keys::LIGHT_ONE_RATIO_SMALL, area, Some(share)),
        Caveat::LightsKeptOut { count } => note(keys::LIGHTS_KEPT_OUT, vec![("count", count.to_string())]),
    }
}

/// The program's lines after a composite: what each fill photo (`fills`, the
/// labels in the step's order) added or why it was left out, its report's
/// caveats, and the grain match and the dehaze when they ran (the dehaze's
/// line only when it removed something).
pub fn composite_caveats(other: &str, fills: &[String], report: &CompositeReport) -> Vec<Note> {
    let name = |i: usize| fills.get(i).map_or_else(|| format!("{}", i + 1), |l| label(l));
    let mut out: Vec<Note> = Vec::new();
    for f in &report.fills {
        let joined = if f.shift_after.n > 0 { format!("{:.1}", f.shift_after.median) } else { "?".to_string() };
        out.push(note(keys::PAIR_FILL_USED, vec![("photo", name(f.photo)), ("other", other.to_string()), ("share", pct(f.supplied)), ("joined", joined)]));
    }
    for r in &report.fills_refused {
        out.push(note(keys::PAIR_FILL_LEFT_OUT, vec![("photo", name(r.photo)), ("why", r.refusal.why())]));
    }
    out.extend(report.caveats.iter().map(|c| caveat_note(other, c, report.replaced_share)));
    if let Some(g) = &report.grain {
        let r = |v: f32| format!("{v:.2}");
        out.push(note(keys::GRAIN_MATCHED, vec![("area", g.area.name().to_string()), ("before", r(g.ratio_before)), ("after", r(g.ratio_after))]));
    }
    if let Some(h) = report.haze.as_ref().filter(|h| h.removed > 0.0) {
        out.push(note(keys::DEHAZED, vec![("area", h.area.name().to_string()), ("removed", format!("{:.1}", h.removed * 100.0))]));
    }
    out
}

/// Each area's fit in words, for the measure's note.
fn fits_words(align: &AlignReport) -> String {
    align
        .regions
        .iter()
        .map(|r| {
            let off = if r.err_px.is_finite() { format!(" ({:.1} px off)", r.err_px) } else { String::new() };
            let area = crate::workshop::area_words(r.area.name());
            match r.tier {
                Tier::Pixel => format!("the {area} lines up pixel for pixel{off}"),
                Tier::Outline => format!("the {area} lines up in outline only{off}"),
                Tier::None => format!("the {area} does not line up"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl Session {
    /// The labels of the bench, the photograph's "A" first.
    fn labels(&self) -> Vec<String> {
        self.bench_info.iter().map(|b| b.label.clone()).collect()
    }

    /// The file of the bench photo `other` names ([`bench_index`]), or the
    /// refusal's sentence: not on the bench, or the canvas photo itself.
    pub(super) fn other_path(&self, other: &str) -> Result<PathBuf, String> {
        match bench_index(other) {
            Some(0) => Err(Refusal::OtherIsCanvas { other: bench_letter(0) }.why()),
            Some(i) if i <= self.bench.len() => Ok(self.bench[i - 1].clone()),
            _ => Err(Refusal::OtherNotOnBench { other: label(other).chars().take(8).collect() }.why()),
        }
    }

    /// The step refused on its own or against this bench and box.
    pub(super) fn bench_refusal(&self, step: &Step) -> Option<String> {
        step.refusal().or_else(|| step.bench_refusal(&self.labels(), &bench_letter(0), self.region.is_some()).map(|r| r.why()))
    }

    /// The checks a step passes before it runs or is held for confirmation:
    /// [`Session::bench_refusal`], and for a stack that each frame can be
    /// stacked with the photograph. `Some` is the refused outcome.
    pub(super) fn preflight(&self, tools: &Tools<'_>, step: &Step) -> Option<Outcome> {
        if let Some(why) = self.bench_refusal(step) {
            return Some(refused(why));
        }
        if let Some(o) = self.each_preflight(step).or_else(|| self.tool_preflight(step)) {
            return Some(o);
        }
        let Step::Stack { frames, .. } = step else { return None };
        let part = crate::pipeline::photo_base_part(&self.photo);
        frames.iter().find_map(|f| {
            let b = self.other_path(f).ok()?;
            (tools.pair.stack_check)(&self.photo, &b, &part).err().map(|r| refused(r.why()))
        })
    }

    /// The planner's pictures, on every call of a turn, under the one budget
    /// the window sends by ([`TurnPictures::pictures`]): the active card's
    /// rendition, the photograph as it opened (the photo under the active
    /// card's start, made again only when that start changes), the turn's
    /// maps, and the other bench photos as they opened (made once per path).
    pub(super) fn planner_pictures(&mut self, tools: &Tools<'_>) -> Result<crate::workshop::Budgeted> {
        let canvas = (tools.frame)(&self.source(), &self.card().recipe)?;
        let start = self.card().recipe.start_only();
        let cached = self.opened.as_ref().filter(|(r, _)| *r == start).map(|(_, j)| j.clone());
        let opened = match cached {
            Some(j) => j,
            None => {
                let j = (tools.frame)(&self.photo, &start)?;
                self.opened = Some((start, j.clone()));
                j
            }
        };
        let others: Vec<(String, PathBuf)> = self.bench.iter().enumerate().map(|(i, p)| (bench_letter(i + 1), p.clone())).collect();
        let cache = &mut self.pictures;
        Ok(self.turn_pictures.pictures(Some(canvas), Some(opened), &others, |p| cache.get(p, |p| (tools.pair.picture)(p))))
    }

    /// The user's box, given on the frame they see (the active card's
    /// develop), on A's master frame (`pair::regions::seen_box_to_master`).
    pub(super) fn master_box(&self, a: &Path) -> Option<Rect> {
        let recipe = &self.card().recipe;
        let plate = crate::decode::frame_size_turned(a, recipe.quarter_turns).map_or((1.0, 1.0), |(w, h)| (w as f32, h as f32));
        self.region.map(|r| pair::regions::seen_box_to_master(rect(r), recipe, plate))
    }

    /// `measure` and `composite`.
    pub(super) fn pair_step(&mut self, tools: &Tools<'_>, step: &Step) -> Result<Outcome> {
        let other = match step {
            Step::Measure { other, .. } | Step::Composite { other, .. } => other,
            _ => return Ok(refused("the step is not a two-photo step")),
        };
        let b = match self.other_path(other) {
            Ok(p) => p,
            Err(why) => return Ok(refused(why)),
        };
        let (who, part, a, a_source) = (label(other), crate::pipeline::photo_base_part(&self.photo), self.source(), self.photo.clone());
        let region = self.master_box(&a);
        if let Step::Measure { areas, .. } = step {
            let m = match (tools.pair.measure)(&MeasureJob { a: &a, a_source: &a_source, b: &b, part: &part, areas, region }) {
                Ok(m) => m,
                Err(e) => return Ok(pair_failed(e)),
            };
            let said = measured_note(&who, &m.align, &m.check);
            let caveats = measure_caveats(&who, &m.align, &m.check);
            return Ok(Outcome::done(said, m.align.facts(&who, &m.check)).with_caveats(caveats).ending_reply(m.map));
        }
        let Step::Composite { area, light, grain, dehaze, ref fill, .. } = *step else { unreachable!("matched above") };
        let params = Params { areas: vec![area], area, light, grain, dehaze, ..Params::default() };
        let mut fill_paths = Vec::new();
        for f in fill {
            match self.other_path(f) {
                Ok(p) => fill_paths.push(p),
                Err(why) => return Ok(refused(why)),
            }
        }
        let job = CompositeJob { a: &a, a_source: &a_source, b: &b, fills: &fill_paths, part: &part, params: &params, region };
        let done = match (tools.pair.composite)(&job) {
            Ok(c) => c,
            Err(e) => return Ok(pair_failed(e)),
        };
        // A claimed fresh name, so no file is ever overwritten.
        let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "composite", "tif"))?;
        if let Err(e) = crate::pipeline::save_master(&out, done.picture, done.baked.as_ref()) {
            let _ = std::fs::remove_file(&out);
            return Err(e);
        }
        let card = self.add_card("Composite", EditRecipe::default(), Some(out), false);
        let r = &done.report;
        let facts = json!({
            "other": who, "area": area, "replaced": (r.replaced_share * 100.0).round() / 100.0, "seam_de": (r.seam_de * 10.0).round() / 10.0,
            "grain": r.grain.as_ref().map(|g| [g.ratio_before, g.ratio_after]), "haze_removed": r.haze.as_ref().map(|h| h.removed), "caveats": r.caveats,
            "fills": r.fills.iter().map(|f| json!({"photo": fill.get(f.photo).map(|l| label(l)), "supplied": (f.supplied * 1000.0).round() / 1000.0})).collect::<Vec<_>>(),
        });
        let said = note(keys::COMPOSITED, vec![("other", who.clone()), ("area", area.name().to_string()), ("card", card.clone()), ("share", pct(r.replaced_share))]);
        Ok(Outcome::done(said, facts).with_card(card).with_caveats(composite_caveats(&who, fill, r)))
    }
}

/// The CLI's lines for one step that ran: how it ended, the program's own
/// lines after it, and the path of its picture (a measure's map, a new
/// module's try), written to the delivery folder.
pub(super) fn print_ran(out: &mut dyn std::io::Write, photo: &Path, st: &Step, o: &Outcome) -> Result<()> {
    writeln!(out, "  ran {}: {} — {}", st.name(), if o.ok { "ok" } else { "failed" }, crate::workshop::english(&o.note))?;
    for c in &o.caveats {
        writeln!(out, "workshop: {}", crate::workshop::english(c))?;
    }
    if let Some(picture) = &o.preview {
        let (kind, what) = if matches!(st, Step::MakeTool { .. }) { ("workshop-try", "try") } else { ("workshop-map", "map") };
        let path = crate::pipeline::claim_numbered(&crate::pipeline::default_out(photo, kind, "jpg"))?;
        std::fs::write(&path, picture)?;
        writeln!(out, "  {what}: {}", path.display())?;
    }
    Ok(())
}

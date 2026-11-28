//! The executor's two-photo steps (phase 2): `measure` and `composite`, the
//! bench checks every step naming another photo passes before it runs or is
//! held, the stack's pre-flight, and the lines the PROGRAM says itself from
//! the pair blocks' reports.
//!
//! The blocks are reached through [`PairTools`], a set of closures like
//! [`crate::pipeline::edit::EditTools`], so tests fake them. The production
//! set loads both photos through A's base part (`pair::load`), cuts the
//! areas on A (`pair::Masks::cut`) and runs `pair::align`, `pair::check` and
//! `pair::composite`; a block's [`Refusal`] comes back as a failed step with
//! the refusal's own sentence.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::json;

use super::{failed, jpeg, note, refused, Session, Tools};
use crate::pair::{self, AlignReport, Area, Caveat, CheckReport, CompositeReport, DisagreeKind, Map, Params, Rect, Refusal, Tier};
use crate::rationale::Note;
use crate::recipe::EditRecipe;
use crate::render::{BakedGeometry, BasePart};
use crate::workshop::{bench_index, bench_letter, caption, keys, Outcome, Region, Step, BENCH_PICTURE_EDGE};

/// The long edge both photos are loaded at for a `measure`, px.
pub const MEASURE_EDGE: u32 = 2048;

/// The long edge of a measure's map picture, px.
pub const MAP_EDGE: u32 = 1024;

/// What a `measure` is asked: photo A (the canvas photo's active pixels),
/// photo B, A's base part, the areas and the user's box on A.
pub struct MeasureJob<'p> {
    pub a: &'p Path,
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

/// What a `composite` is asked: as [`MeasureJob`], with the blocks' params.
pub struct CompositeJob<'p> {
    pub a: &'p Path,
    pub b: &'p Path,
    pub part: &'p BasePart,
    pub params: &'p Params,
    pub region: Option<Rect>,
}

/// A composite's pixels, the lens geometry in them (A's) and its report.
pub struct Composited {
    pub picture: image::DynamicImage,
    pub baked: Option<BakedGeometry>,
    pub report: CompositeReport,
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
    let frames = pair::load::load_working(job.a, job.b, job.part, MEASURE_EDGE).map_err(unreadable)?;
    let seg = pair::regions::production_segmenter(cfg, sink);
    let masks = pair::Masks::cut(&frames.a, (frames.a.w, frames.a.h), job.areas, job.region, Some(&*seg))?;
    let params = Params { areas: job.areas.to_vec(), ..Params::default() };
    let (aligned, align) = pair::align(&frames, &masks, &params)?;
    let (map, check) = pair::check(&frames, &aligned, &masks, &params)?;
    Ok(Measured { map: map_jpeg(&frames.a, &map).ok(), align, check })
}

/// The production `composite`: both photos at full size, the area cut on A,
/// and `pair::composite`. A block's no is the [`Refusal`] inside the error.
pub fn composite_files(cfg: &crate::config::Config, sink: &dyn crate::diag::Sink, job: &CompositeJob<'_>) -> Result<Composited> {
    let frames = pair::load::load_full(job.a, job.b, job.part).map_err(unreadable)?;
    let seg = pair::regions::production_segmenter(cfg, sink);
    let mut areas = job.params.areas.clone();
    areas.push(job.params.area);
    let masks = pair::Masks::cut(&frames.a, (frames.a.w, frames.a.h), &areas, job.region, Some(&*seg))?;
    let (work, report) = pair::composite(&frames, &masks, job.params)?;
    let picture = work.picture.image().ok_or_else(|| anyhow::anyhow!("the composite's size does not fit an image"))?;
    Ok(Composited { picture, baked: frames.a.baked.clone(), report })
}

/// The map on A's frame: A in grey, each disagreement in its colour (red a
/// viewpoint, yellow light, blue content), as a JPEG at [`MAP_EDGE`].
pub fn map_jpeg(a: &pair::Frame, map: &Map) -> Result<Vec<u8>> {
    let same = (a.w, a.h) == (map.w, map.h);
    let img = image::RgbImage::from_fn(map.w as u32, map.h as u32, |x, y| {
        let k = y as usize * map.w + x as usize;
        let grey = if same {
            let p = a.px[k];
            0.15 + 0.6 * (0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
        } else {
            0.3
        };
        let tint = match map.kind.get(k).copied().flatten() {
            None => return image::Rgb([(grey.clamp(0.0, 1.0) * 255.0) as u8; 3]),
            Some(DisagreeKind::Geometry) => [0.92, 0.16, 0.16],
            Some(DisagreeKind::Light) => [0.95, 0.80, 0.12],
            Some(DisagreeKind::Content) => [0.16, 0.36, 0.92],
        };
        image::Rgb(tint.map(|c: f32| ((0.75 * c + 0.25 * grey).clamp(0.0, 1.0) * 255.0) as u8))
    });
    jpeg(&crate::render::thumbnail(&image::DynamicImage::ImageRgb8(img), MAP_EDGE, MAP_EDGE))
}

/// Why the turn calls its planner again.
pub(super) enum Again {
    /// A step failed, or the reply could not be used.
    Failed,
    /// A measure ended the reply; its map with the map's caption, if drawn.
    Measured(Option<(String, Vec<u8>)>),
}

impl Again {
    /// After `o` of `step`: the measure's re-plan, or none.
    pub(super) fn after(step: &Step, o: &Outcome) -> Option<Again> {
        let Step::Measure { other, .. } = step else { return None };
        o.replan.then(|| Again::Measured(o.preview.clone().map(|m| (caption::map("A", &label(other)), m))))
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

/// The program's lines after a measure: each area that does not line up
/// pixel for pixel, each viewpoint or light disagreement, each area that B
/// does not wholly cover.
pub fn measure_caveats(other: &str, align: &AlignReport, check: &CheckReport) -> Vec<Note> {
    let mut out = Vec::new();
    for r in align.regions.iter().filter(|r| r.tier != Tier::Pixel) {
        out.push(note(keys::PAIR_NO_TEXTURE, vec![("other", other.to_string()), ("area", r.area.name().to_string())]));
    }
    for d in &check.disagree {
        let key = match d.kind {
            DisagreeKind::Geometry => keys::CANNOT_VIEWPOINT,
            DisagreeKind::Light => keys::CANNOT_LIGHT,
            DisagreeKind::Content => continue,
        };
        out.push(note(key, vec![("other", other.to_string()), ("area", d.area.name().to_string()), ("share", pct(d.share))]));
    }
    for r in align.regions.iter().filter(|r| r.covered < 0.995) {
        out.push(note(keys::PAIR_UNCOVERED, vec![("other", other.to_string()), ("area", r.area.name().to_string()), ("share", pct(1.0 - r.covered))]));
    }
    out
}

/// The program's lines after a composite: its report's caveats, and the
/// grain match and the dehaze when they ran.
pub fn composite_caveats(other: &str, report: &CompositeReport) -> Vec<Note> {
    let named = |key: &'static str, area: Area, share: Option<f32>| {
        let mut args = vec![("other", other.to_string()), ("area", area.name().to_string())];
        args.extend(share.map(|s| ("share", pct(s))));
        note(key, args)
    };
    let mut out: Vec<Note> = report
        .caveats
        .iter()
        .map(|c| match *c {
            Caveat::NoTexture { area } => named(keys::PAIR_NO_TEXTURE, area, None),
            Caveat::Viewpoint { area, share } => named(keys::CANNOT_VIEWPOINT, area, Some(share)),
            Caveat::Light { area, share } => named(keys::CANNOT_LIGHT, area, Some(share)),
            Caveat::Uncovered { area, share } => named(keys::PAIR_UNCOVERED, area, Some(share)),
        })
        .collect();
    if let Some(g) = &report.grain {
        let r = |v: f32| format!("{v:.2}");
        out.push(note(keys::GRAIN_MATCHED, vec![("area", g.area.name().to_string()), ("before", r(g.ratio_before)), ("after", r(g.ratio_after))]));
    }
    if let Some(h) = &report.haze {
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
            match r.tier {
                Tier::Pixel => format!("the {} lines up pixel for pixel{off}", r.area.name()),
                Tier::Outline => format!("the {} lines up in outline only{off}", r.area.name()),
                Tier::None => format!("the {} does not line up", r.area.name()),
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
        step.refusal().or_else(|| step.bench_refusal(&self.labels(), &bench_letter(0), self.region.is_some()))
    }

    /// The checks a step passes before it runs or is held for confirmation:
    /// [`Session::bench_refusal`], and for a stack that each frame can be
    /// stacked with the photograph. `Some` is the refused outcome.
    pub(super) fn preflight(&self, tools: &Tools<'_>, step: &Step) -> Option<Outcome> {
        if let Some(why) = self.bench_refusal(step) {
            return Some(refused(why));
        }
        let Step::Stack { frames, .. } = step else { return None };
        let part = crate::pipeline::photo_base_part(&self.photo);
        frames.iter().find_map(|f| {
            let b = self.other_path(f).ok()?;
            (tools.pair.stack_check)(&self.photo, &b, &part).err().map(|r| refused(r.why()))
        })
    }

    /// The planner's pictures: the active card's rendition; on the first
    /// call of a turn whose bench has more than one photo, every other bench
    /// photo as it opened (made once per path); and a measure's map.
    pub(super) fn planner_pictures(&mut self, tools: &Tools<'_>, first: bool, map: Option<(String, Vec<u8>)>) -> Result<Vec<(String, Vec<u8>)>> {
        let mut out = vec![(caption::CANVAS.to_string(), (tools.frame)(&self.source(), &self.card().recipe)?)];
        if first && self.bench_info.len() > 1 {
            for (i, path) in self.bench.iter().enumerate() {
                out.push((caption::bench(&bench_letter(i + 1)), self.pictures.get(path, |p| (tools.pair.picture)(p))?));
            }
        }
        out.extend(map);
        Ok(out)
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
        let (who, part, a, region) = (label(other), crate::pipeline::photo_base_part(&self.photo), self.source(), self.region.map(rect));
        if let Step::Measure { areas, .. } = step {
            let m = match (tools.pair.measure)(&MeasureJob { a: &a, b: &b, part: &part, areas, region }) {
                Ok(m) => m,
                Err(e) => return Ok(pair_failed(e)),
            };
            let said = note(keys::PAIR_MEASURED, vec![("other", who.clone()), ("regions", fits_words(&m.align)), ("ev", format!("{:.1}", m.check.ev))]);
            let caveats = measure_caveats(&who, &m.align, &m.check);
            return Ok(Outcome::done(said, m.align.facts(&who, &m.check)).with_caveats(caveats).ending_reply(m.map));
        }
        let Step::Composite { area, light, grain, dehaze, .. } = *step else { unreachable!("matched above") };
        let params = Params { areas: vec![area], area, light, grain, dehaze, ..Params::default() };
        let done = match (tools.pair.composite)(&CompositeJob { a: &a, b: &b, part: &part, params: &params, region }) {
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
            "grain": r.grain.map(|g| [g.ratio_before, g.ratio_after]), "haze_removed": r.haze.map(|h| h.removed), "caveats": r.caveats,
        });
        let said = note(keys::COMPOSITED, vec![("other", who.clone()), ("area", area.name().to_string()), ("card", card.clone()), ("share", pct(r.replaced_share))]);
        Ok(Outcome::done(said, facts).with_card(card).with_caveats(composite_caveats(&who, r)))
    }
}

/// The CLI's lines for one step that ran: how it ended, the program's own
/// lines after it, and the path of its map, written to the delivery folder.
pub(super) fn print_ran(out: &mut dyn std::io::Write, photo: &Path, st: &Step, o: &Outcome) -> Result<()> {
    writeln!(out, "  ran {}: {} — {}", st.name(), if o.ok { "ok" } else { "failed" }, crate::workshop::english(&o.note))?;
    for c in &o.caveats {
        writeln!(out, "workshop: {}", crate::workshop::english(c))?;
    }
    if let Some(map) = &o.preview {
        let path = crate::pipeline::claim_numbered(&crate::pipeline::default_out(photo, "workshop-map", "jpg"))?;
        std::fs::write(&path, map)?;
        writeln!(out, "  map: {}", path.display())?;
    }
    Ok(())
}

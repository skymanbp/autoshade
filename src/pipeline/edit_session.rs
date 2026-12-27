//! One photo's edit path: the start developed and measured, then one round
//! ([`EditSession::round`]); a revision is the same path started from the
//! first round's result ([`EditSession::continued`]).

use std::cell::Cell;
use std::path::Path;

use anyhow::{Context, Result};

use super::super::dose;
use super::super::edit_apply::{self, GroupKind};
use super::{EditOutcome, EditTools, Measured, PreparedReference};
use crate::advisor::edits::{self, EditAsk, EditRevision, ReferenceLine, ShownReference};
use crate::advisor::look::{AreaName, AreaStatement};
use crate::config::Config;
use crate::rationale::{Note, keys};
use crate::recipe::EditRecipe;

/// The edit path for ONE photo.
pub struct EditSession<'a> {
    raw: &'a Path,
    cfg: &'a Config,
    req: &'a super::super::GradeRequest,
    direction: Option<&'a str>,
    tools: &'a EditTools<'a>,
    /// The recipe the edits are relative to: the photograph's initial
    /// develop for an analysis, the current edit for an adjust, the first
    /// round's dosed develop for a revision.
    start: EditRecipe,
    /// The brief is an adjust's request (the photographer's current edit was
    /// its start), not an analysis's instruction.
    adjusting: bool,
    /// The start is the first round's result ([`Self::continued`]): a
    /// revision.
    continued: bool,
    /// The plate at the dose's size.
    small: crate::render::Plate,
    frame: image::DynamicImage,
    sky: Option<image::GrayImage>,
    subject: Option<image::GrayImage>,
    /// The start measured at the dose's size.
    measured: Measured,
    references: Vec<PreparedReference>,
    /// The reference files' stems, in the library's order.
    files: Vec<String>,
    targets: Vec<(AreaName, AreaStatement)>,
    /// Each area's extent in the frame, for the request.
    spans: Vec<Option<[f32; 4]>>,
    /// The haze's raster and span ([`super::super::edit_haze::haze_of`]).
    haze: Option<(String, [f32; 4])>,
    controls: String,
    masks: Vec<String>,
    /// The start's own masks for the request: each one's line and what it
    /// measures over its coverage ([`mask_lines`]).
    mask_lines: Vec<String>,
    /// The RESPONSE CARD measured on the start ([`super::card`]), as the
    /// request states it; `None` when it could not be measured.
    card: Option<String>,
    frame_jpeg: Vec<u8>,
    /// The start's masks' footprints as one JPEG, and each panel's mask
    /// name in order ([`super::footprints`]); `None` without masks.
    footprints: Option<(Vec<u8>, Vec<String>)>,
    notes: Vec<Note>,
    rounds: Cell<usize>,
}

fn push(recipe: &mut EditRecipe, notes: &mut Vec<Note>, note: Note) {
    crate::rationale::push_note(&mut recipe.rationale, notes, note);
}

impl<'a> EditSession<'a> {
    /// Develop and measure the start: the photograph's initial develop, or
    /// (with `base`) the current edit; its sky and subject; the references,
    /// measured, and their targets.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        raw: &'a Path,
        cfg: &'a Config,
        req: &'a super::super::GradeRequest,
        direction: Option<&'a str>,
        hits: &[crate::library::Hit<'_>],
        base: Option<&EditRecipe>,
        tools: &'a EditTools<'a>,
    ) -> Result<Self> {
        let (references, ref_err) = if hits.is_empty() {
            (Vec::new(), None)
        } else {
            super::prepare_references(hits, tools, req.send_reference_image)
        };
        let files = hits.iter().map(|h| super::super::stem(Path::new(&h.entry.path)).to_string()).collect();
        let mut session = Self::from_start(raw, cfg, req, direction, references, files, base, tools)?;
        if let Some(e) = ref_err {
            session.notes.push(Note::new(keys::STYLE_REF_IMAGE_FAILED, vec![("e", e)]));
        }
        Ok(session)
    }

    /// The revision's session: the same path started from the first round's
    /// dosed develop `first` — its result is the picture NOW, its controls
    /// and masks (the engine's own included) are THE CONTROLS NOW, its areas
    /// and masks are measured as they stand, and the references are this
    /// session's, their targets read again from that start. The brief and its
    /// kind stay this session's; the dump's rounds go on from this one's.
    /// Analysis and adjust are one function that differ only in the state
    /// they start from (owner's ruling); the revision is that function again,
    /// so what the first round got right is not answered again from nothing
    /// (in the live analyses before round 24, answered again from the start,
    /// four of eight revisions were judged no better than the first and
    /// thrown away).
    pub(crate) fn continued(&self, first: &EditRecipe) -> Result<EditSession<'a>> {
        let mut next = Self::from_start(self.raw, self.cfg, self.req, self.direction, self.references.clone(), self.files.clone(), Some(first), self.tools)?;
        next.adjusting = self.adjusting;
        next.continued = true;
        next.rounds.set(self.rounds.get());
        Ok(next)
    }

    /// Develop and measure `base` (else the photograph's initial develop) as
    /// a session's start, with prepared `references`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn from_start(
        raw: &'a Path,
        cfg: &'a Config,
        req: &'a super::super::GradeRequest,
        direction: Option<&'a str>,
        references: Vec<PreparedReference>,
        files: Vec<String>,
        base: Option<&EditRecipe>,
        tools: &'a EditTools<'a>,
    ) -> Result<Self> {
        let mut notes: Vec<Note> = Vec::new();
        let anchored = super::anchored_base(raw, base);
        let base = anchored.as_ref();
        let (plate, initial) = (tools.source)(raw, base).context("develop the photograph for the AI edit")?;
        let plate = super::super::plate_in_rendered_frame(plate, &initial);
        // The haze is the photograph's air, read where the photograph is as
        // it came: an adjust's base had darkened and blued the sky over a
        // blue-hazed range, the range read as the sky's own colour and a
        // third of its columns went to the "haze" (the road's adjust of
        // 2026-11-23). Its sky cut is the frame's; the two share a geometry.
        let as_it_came = base.is_some().then(|| super::rendered(&plate, &super::without_framing(&initial)));
        let start = base.cloned().unwrap_or_else(|| EditRecipe { modules: crate::custom::applied::photo_modules(), ..initial });
        let frame = super::rendered(&plate, &super::without_framing(&start));
        let small = crate::render::Plate::thumbnail_of(&plate, dose::DOSE_EDGE);
        let start_small = super::rendered(&small, &super::without_framing(&start));
        let sky = match (tools.sky)(&frame) {
            Ok(m) => Some(super::soft_area_mask(&frame, &m)),
            Err(e) => {
                notes.push(Note::new(keys::EDIT_NO_SKY, vec![("e", crate::rationale::error_line(&e))]));
                None
            }
        };
        // A subject the segmenter cannot cut is simply not an area.
        let subject = (tools.subject)(&frame).ok().map(|m| super::soft_area_mask(&frame, &m));
        let measured = super::measure_areas(&start_small, sky.as_ref(), subject.as_ref());
        // The air between the sky's selection and the land, as a raster in
        // the photo's develop dir (named by its content).
        // The raster holds the sky's selection AND the haze: one exclusion
        // leaves out all the air above the land.
        let haze = sky.as_ref().and_then(|s| super::super::edit_haze::haze_of(as_it_came.as_ref().unwrap_or(&frame), s).map(|h| (h, s))).and_then(|((band, span), s)| {
            let m = super::super::edit_haze::join_band(&band, s);
            let dir = crate::store::develop_dir(raw);
            std::fs::create_dir_all(&dir).ok()?;
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for b in m.as_raw() {
                hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
            }
            let path = dir.join(format!("ai-haze-{hash:016x}.png"));
            m.save(&path).ok()?;
            Some((path.to_string_lossy().into_owned(), span))
        });
        if crate::config::live_env_os("AUTOSHADE_DOSE_TRACE").is_some() {
            eprintln!("haze at {:?}", haze.as_ref().map(|(_, s)| *s));
        }
        let weighed: Vec<(f64, &[(AreaName, crate::advisor::look::AreaLook)])> =
            references.iter().filter_map(|r| r.areas.as_deref().map(|a| (r.weight, a))).collect();
        let targets = super::reference_targets(&measured.looks, &weighed, if super::named::named(&references) { 1.0 } else { req.strength.get() });
        let (controls, masks) = crate::advisor::controls_text::describe(&start);
        let mask_lines = mask_lines(&start, &small, &measured.lab, start_small.width() as usize);
        // Every region the request lists - each area, each mask the start
        // has - and what one step of each tone and colour control moves in
        // it, measured on this photograph.
        let regions = super::card::regions(
            measured.areas.iter().map(|a| (format!("\"{}\"", a.name.as_str()), a.weight.clone())).collect(),
            crate::advisor::controls_text::describe_masks(&start)
                .into_iter()
                .map(|(i, _)| (i, format!("mask \"{}\"", start.masks[i].name), super::coverage_of(&start.masks[i], i, &small, &start)))
                .collect(),
            &measured.lab,
        );
        let scratch = std::env::temp_dir().join(format!("autoshade-card-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
        let card = match super::card::measure(&small, &start, &measured.lab, &regions, &scratch) {
            Ok(c) => Some(super::card::card_text(&c)),
            Err(e) => {
                crate::diag::Diag::about(crate::diag::stderr(), raw).warn(format!("the response card could not be measured ({e:#})"));
                None
            }
        };
        let spans = measured.areas.iter().map(|a| span_of(&a.weight, start_small.width() as usize)).collect();
        let edge = super::super::ADVISOR_PREVIEW_EDGE;
        let frame_jpeg = super::jpeg_of(&crate::render::thumbnail(&frame, edge, edge))?;
        let footprints = match super::footprints::footprints(&start, &small, &start_small) {
            Some((sheet, names)) => Some((super::jpeg_of(&image::DynamicImage::ImageRgb8(sheet))?, names)),
            None => None,
        };
        Ok(EditSession {
            raw,
            cfg,
            req,
            direction,
            tools,
            start,
            adjusting: base.is_some(),
            continued: false,
            small,
            frame,
            sky,
            subject,
            measured,
            references,
            files,
            targets,
            controls,
            masks,
            mask_lines,
            card,
            spans,
            haze,
            frame_jpeg,
            footprints,
            notes,
            rounds: Cell::new(0),
        })
    }

    /// The start's areas as measured (the probe prints them).
    #[cfg(test)]
    pub(crate) fn measured_looks(&self) -> Vec<(AreaName, crate::advisor::look::AreaLook)> {
        self.measured.looks.clone()
    }

    /// The recipe the edits start from (IMAGE 1 of every check).
    pub fn start(&self) -> &EditRecipe {
        &self.start
    }

    /// The references in words and numbers, and their pictures when shown:
    /// what the judge reads beside the instruction.
    pub fn judge_references(&self) -> (Option<String>, Vec<&[u8]>) {
        let lines = super::reference_lines(&self.references);
        let block = edits::references_block(&lines, super::named::named(&self.references));
        let targets = edits::targets_paragraph(&self.targets, self.req.strength, super::named::named(&self.references));
        let text = match (block, targets) {
            (Some(b), Some(t)) => Some(format!("{t}\n{b}")),
            (b, t) => b.or(t),
        };
        (text, self.references.iter().filter_map(|r| r.jpeg.as_deref()).collect())
    }

    /// The request of one round.
    pub(crate) fn ask<'b>(
        &'b self,
        references: &'b [ReferenceLine<'b>],
        shown: &'b [ShownReference<'b>],
        revision: Option<EditRevision<'b>>,
    ) -> EditAsk<'b> {
        EditAsk {
            frame_jpeg: &self.frame_jpeg,
            adjusting: self.adjusting,
            continued: self.continued,
            areas: &self.measured.looks,
            spans: &self.spans,
            haze: self.haze.as_ref().map(|(_, s)| *s),
            controls: &self.controls,
            modules: &self.start.modules,
            mask_lines: &self.mask_lines,
            card: self.card.as_deref(),
            masks: &self.masks,
            footprints: self.footprints.as_ref().map(|(j, n)| (j.as_slice(), n.as_slice())),
            direction: self.direction,
            adherence: self.req.adherence,
            strength: self.req.strength,
            references,
            shown, named: super::named::named(&self.references),
            targets: &self.targets,
            revision,
        }
    }

    /// ONE round: ask for the edits (with the revision's material when
    /// given, on a session [`Self::continued`] from the first round), lay
    /// them on the start, cut new selections, dose them — the
    /// reply's own knobs first; then, for each goal they leave off target
    /// (a number a visible step or more from its look), the engine's tools: inside a mask the reply
    /// added, or in a mask of the engine's own for a base area (its sky, its
    /// the global knobs cannot move apart from the land).
    pub fn round(&self, revision: Option<EditRevision<'_>>) -> Result<EditOutcome> {
        let references = super::reference_lines(&self.references);
        let shown = super::shown_references(&self.references);
        let parts = revision.as_ref().map(|r| r.parts.to_vec()).unwrap_or_default();
        let reply = edits::ask_edits(self.cfg, &self.ask(&references, &shown, revision)).context("the control edits call")?;
        self.lay_bound(reply, &parts)
    }

    /// A reply laid on the start and dosed, unbound (the tests' first rounds).
    #[cfg(test)]
    pub(crate) fn lay(&self, reply: edits::EditReply) -> Result<EditOutcome> {
        self.lay_bound(reply, &[])
    }

    /// A reply laid on the start and dosed, its goals bound by the parts of
    /// the check's hint (`hint`; none on a first round).
    pub(crate) fn lay_bound(&self, reply: edits::EditReply, hint: &[crate::advisor::HintPart]) -> Result<EditOutcome> {
        let mut notes = self.notes.clone();
        let mut applied = edit_apply::apply(&self.start, &reply)?;
        applied.bind_bitmap(super::super::edit_haze::HAZE_PLACEHOLDER, self.haze.as_ref().map(|(p, _)| p.as_str()));
        let uncut = applied.resolve_masks(|r| (self.tools.masks)(self.raw, r))?;
        applied.soften(&|path, geometry, subtracted| self.refine_cut(path, geometry, subtracted));
        self.keep_land_out_of_haze(&mut applied)?;
        applied.keep_shapes_off_cuts();
        let edited = applied.dosed(&applied.initial())?;
        let small = &self.small;
        let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(super::rendered(small, &super::without_framing(r))) };
        let global = applied.groups.iter().position(|g| g.kind == GroupKind::Global).unwrap_or(usize::MAX);
        let (mask_goals, mut coverage) = super::mask_goals(&applied, &edited, small, &self.measured.lab, &reply);
        let areas = super::area_goals(&self.measured, &self.targets, &reply, global);
        // The edits AS ANSWERED, all of them: what the check's hint is read
        // against, and the first stage's reading.
        let answered = crate::advisor::look::lab_of_image(&render(&edited)?.to_rgb8());
        let mut against: Vec<(String, String)> = Vec::new();
        let (mut areas, mut mask_goals) = (areas, mask_goals);
        // The check's hint binds the revision by the same rule
        // (`super::bound_by_hint`): where a part of it and a goal disagree by
        // `AGAINST_MIN`, the hint stands. A region it names that has no goal
        // gets one where the edits as answered move a number it binds
        // against it: those edits' own result, that number held at the start.
        if !hint.is_empty() {
            for g in areas.iter_mut().chain(mask_goals.iter_mut()) {
                let now = crate::advisor::look::measure(&answered, &g.weight);
                let (why, unbound) = super::bound_by_hint(g, hint, Some(&now));
                for why in why.into_iter().chain(unbound) {
                    against.push((format!("the expected look of \"{}\"", g.label), why));
                }
            }
            let mut named: Vec<&str> = Vec::new();
            for p in hint {
                if !named.contains(&p.area.as_str()) {
                    named.push(&p.area);
                }
            }
            named.retain(|l| !areas.iter().chain(&mask_goals).any(|g| g.label == *l));
            for label in named {
                let base = self.measured.areas.iter().zip(&self.measured.looks).find(|(_, (n, _))| n.as_str() == label);
                if let Some((area, (_, start))) = base {
                    let now = crate::advisor::look::measure(&answered, &area.weight);
                    let goal = super::hint_goal(label, *start, area.weight.clone(), global, &now, hint);
                    areas.extend(goal);
                    continue;
                }
                let group = applied.groups.iter().position(|g| matches!(&g.kind, GroupKind::Mask(n) if n == label));
                if let Some((g, cov)) = group.and_then(|g| coverage.iter().find(|(k, _)| *k == g)) {
                    let (start, now) = (crate::advisor::look::measure(&self.measured.lab, cov), crate::advisor::look::measure(&answered, cov));
                    let goal = super::hint_goal(label, start, cov.clone(), *g, &now, hint);
                    mask_goals.extend(goal);
                }
            }
        }
        // Each stating group's OWN edits as answered, measured by themselves
        // (every other group's knobs at 0): what its stated look is read
        // against, number by number. Another group's edits landing on its
        // pixels are spill, which its look's held numbers guard against —
        // they are never read as the model's contradiction (the upper sky of
        // 2026-11-24, darker and bluer: read on every edit at once its whole
        // look left, and its darkening with it).
        let mut own: Vec<(usize, Vec<[f32; 3]>)> = Vec::new();
        for g in areas.iter().chain(&mask_goals).filter(|g| g.source == dose::Source::Stated).map(|g| g.group) {
            if g == usize::MAX || own.iter().any(|(k, _)| *k == g) {
                continue;
            }
            let alone: Vec<f32> = applied.initial().iter().zip(applied.knobs()).map(|(f, k)| if k.group == g { *f } else { 0.0 }).collect();
            own.push((g, crate::advisor::look::lab_of_image(&render(&applied.dosed(&alone)?)?.to_rgb8())));
        }
        let own_of = |g: &dose::Goal| own.iter().find(|(k, _)| *k == g.group).map(|(_, lab)| crate::advisor::look::measure(lab, &g.weight));
        // A stated NUMBER its group's own edits move away from it by a visible
        // step leaves the dose: the controls stand there (a reference's target
        // is not the model's statement and is not read so). Only that number
        // leaves; the goal's others stay and are dosed, and a goal leaves only
        // when none of its numbers is left. The globals serve every area: an
        // area's number the globals move against it is the model's
        // contradiction only when no other stated area moves WITH its own
        // region there (a frame darkened for its sky, the ground stated
        // brighter, is a ground the engine's tools must carry).
        let carried = |g: &dose::Goal, k: usize| {
            g.group == global && areas.iter().any(|o| o.label != g.label && o.source == dose::Source::Stated && own_of(o).is_some_and(|m| super::moves_with_own(&o.start, &o.goal, &m, k)))
        };
        let against_of = |g: &dose::Goal| -> Vec<usize> {
            if g.source != dose::Source::Stated {
                return Vec::new();
            }
            own_of(g).map(|m| super::against_own(&g.start, &g.goal, &m).into_iter().filter(|&k| !carried(g, k)).collect()).unwrap_or_default()
        };
        let (left_areas, left_masks): (Vec<Vec<usize>>, Vec<Vec<usize>>) = (areas.iter().map(against_of).collect(), mask_goals.iter().map(against_of).collect());
        let mut leave = |goals: Vec<dose::Goal>, lefts: Vec<Vec<usize>>| -> Vec<dose::Goal> {
            goals
                .into_iter()
                .zip(lefts)
                .filter_map(|(mut g, ks)| {
                    if !ks.is_empty() {
                        against.push((format!("the expected look of \"{}\"", g.label), super::left_words(&ks)));
                    }
                    for k in ks {
                        g.left[k] = true;
                    }
                    (!g.left.iter().all(|l| *l)).then_some(g)
                })
                .collect()
        };
        let areas: Vec<dose::Goal> = leave(areas, left_areas);
        let mask_goals: Vec<dose::Goal> = leave(mask_goals, left_masks);
        let mask_goals = dose::areas_govern(mask_goals, &areas, &self.measured.lab);
        let mut goals = dose::masks_govern(areas, &mask_goals, &self.measured.lab);
        goals.extend(mask_goals);
        // A number the edits as answered already carry past its stated value
        // stands there (`dose::stand_past`): the dose aims at what the
        // controls did, never back toward the number.
        for g in &mut goals {
            dose::stand_past(g, &crate::advisor::look::measure(&answered, &g.weight));
        }
        let pixels = self.measured.lab.len();
        let weights_of = |applied: &edit_apply::Applied, coverage: &[(usize, Vec<f32>)]| -> Vec<Vec<f32>> {
            (0..applied.groups.len())
                .map(|g| coverage.iter().find(|(k, _)| *k == g).map_or_else(|| vec![1.0; pixels], |(_, c)| c.clone()))
                .collect()
        };
        let reading_of = |readings: &[dose::Reading]| readings.iter().map(dose::Reading::line).collect::<Vec<_>>().join(" | ");
        let mut stages: Vec<(&'static str, String)> = Vec::new();
        if !goals.is_empty() {
            let now: Vec<_> = goals.iter().map(|g| crate::advisor::look::measure(&answered, &g.weight)).collect();
            stages.push(("as answered", reading_of(&dose::readings_of(&goals, &now))));
        }
        // The reply's masks confined by a range, with their selections as
        // answered: the spill guard holds a dose that would let a range take
        // in more of the picture.
        let ranged: Vec<(usize, Vec<f32>)> = coverage
            .iter()
            .filter(|(g, _)| applied.groups[*g].mask_index().and_then(|i| edited.masks.get(i)).is_some_and(|m| m.range.is_some()))
            .cloned()
            .collect();
        let weights = weights_of(&applied, &coverage);
        let select = |g: usize, r: &EditRecipe| selection(&applied, small, g, r);
        let guards = dose::Guards { weights: &weights, ranged: &ranged, select: &select };
        let mut dosed = dose::dose(&applied, &goals, &self.measured.lab, &guards, &render, dose::Stage::own(&applied))?;
        let own = dosed.readings.clone();
        stages.push(("its own controls dosed", reading_of(&own)));
        let mut uncut2 = None;
        let knobs_before = applied.knobs().to_vec();
        if self.bring_tools(&mut applied, &goals, &dosed) {
            uncut2 = applied.resolve_masks(|r| (self.tools.masks)(self.raw, r))?;
            applied.soften(&|path, geometry, subtracted| self.refine_cut(path, geometry, subtracted));
            let from = applied.carry(&knobs_before, &dosed.factors);
            let now = applied.dosed(&from)?;
            for (g, group) in applied.groups.iter().enumerate() {
                if group.engine
                    && let Some(i) = group.mask_index()
                    && let Some(m) = applied.edited_mask(i)
                {
                    coverage.push((g, super::coverage_of(&m, i, small, &now)));
                }
            }
            let (renders, held) = (dosed.renders, applied.carry_held(&knobs_before, &dosed.held));
            // The tools are free variables of the SAME solve as the reply's
            // own knobs (those a guard held stay held): a tool that holds
            // L95 lets the reply's lift go back up where it was cut for it.
            let stage = dose::Stage {
                free: (0..applied.knobs().len()).map(|k| !held.iter().any(|(h, _)| *h == k)).collect(),
                from,
                // The engine's masks are allowed what any region is beyond
                // the reply's own clipping.
                allowance: Some((0..applied.groups.len()).map(|g| dosed.allowance.get(g).copied().unwrap_or(dose::CLIP_GROWTH_MAX)).collect()),
            };
            let weights = weights_of(&applied, &coverage);
            let select = |g: usize, r: &EditRecipe| selection(&applied, small, g, r);
            let guards = dose::Guards { weights: &weights, ranged: &ranged, select: &select };
            dosed = dose::dose(&applied, &goals, &self.measured.lab, &guards, &render, stage)?;
            dosed.renders += renders;
            dosed.held.splice(0..0, held);
            stages.push(("with the engine's tools", reading_of(&dosed.readings)));
        }
        dose::hold_haloes(&applied, &goals, &mut dosed, &coverage, (small.width() as usize, small.height() as usize), &render)?;
        stages.push(("after the guards", reading_of(&dosed.readings)));
        let labels: Vec<String> = applied.groups.iter().map(|g| g.label()).collect();
        let round = self.rounds.get() + 1;
        self.rounds.set(round);
        if let Some(dir) = &self.tools.dump {
            let result = render(&dosed.recipe)?;
            if let Err(e) = super::dump(&dir.join(format!("round-{round}")), &self.frame, [self.sky.as_ref(), self.subject.as_ref()], &result, &reply, &dosed, &labels, applied.knobs(), &stages) {
                crate::diag::Diag::about(crate::diag::stderr(), self.raw).warn(format!("the AI edit dump could not be written ({e:#})"));
            }
            // The footprints this round's request carried, as sent.
            if let Some((jpeg, _)) = &self.footprints
                && let Err(e) = std::fs::write(dir.join(format!("round-{round}")).join("edit-footprints.jpg"), jpeg)
            {
                crate::diag::Diag::about(crate::diag::stderr(), self.raw).warn(format!("the masks' footprints could not be written to the dump ({e})"));
            }
        }
        let mut recipe = dosed.recipe.clone();
        recipe.rationale = String::new();
        notes.insert(0, Note::new(keys::EDIT_LOOK, vec![("look", reply.look.clone())]));
        let files: Vec<String> = reply.guides.iter().filter_map(|&k| self.files.get(k - 1).cloned()).collect();
        if !files.is_empty() {
            notes.push(Note::new(keys::EDIT_GUIDES, vec![("n", files.len().to_string()), ("files", files.join(", "))]));
        }
        let dropped: Vec<String> = reply.dropped.iter().chain(&applied.dropped).chain(&against).map(|(what, why)| format!("{what}: {why}")).collect();
        if !dropped.is_empty() {
            notes.push(Note::new(keys::EDIT_DROPPED, vec![("edits", dropped.join("; "))]));
        }
        if let Some(w) = uncut.or(uncut2) {
            notes.push(Note::new(keys::EDIT_MASKS_UNCUT, vec![("e", w)]));
        }
        // A departure is from the references' target: without one for that
        // area there is nothing it departs from, whatever the reply says.
        for d in reply.departures.iter().filter(|d| self.targets.iter().any(|(n, _)| n.as_str() == d.area)) {
            notes.push(Note::new(keys::EDIT_DEPARTURE, vec![("area", d.area.clone()), ("why", d.why.clone())]));
        }
        if !applied.knobs().is_empty() {
            notes.push(Note::new(keys::EDIT_DOSE, vec![("doses", dose_line(&applied, &dosed, &goals)), ("n", dosed.renders.to_string())]));
        }
        let tools = applied.describe_tools(&recipe);
        if !tools.is_empty() {
            notes.push(Note::new(keys::EDIT_TOOLS, vec![("tools", tools)]));
        }
        let reading = reading_of(&dosed.readings);
        if !reading.is_empty() {
            notes.push(Note::new(keys::EDIT_READING, vec![("reading", reading.clone())]));
        }
        let short = shortfall(&applied, &dosed);
        if !short.is_empty() {
            notes.push(Note::new(keys::EDIT_SHORT, vec![("short", short.clone())]));
        }
        let mut all = Vec::new();
        for note in notes {
            push(&mut recipe, &mut all, note);
        }
        let answered = edits::reply_words(&reply);
        Ok(EditOutcome { recipe, look: reply.look, answered, reading, short, stages, notes: all })
    }

    /// A cut selection made what the reply means: an `ai object` keeps the
    /// body under its point ([`keep_body`]), then every cut's hard edge is
    /// softened where the frame is featureless ([`Self::soften`]; an
    /// exclusion only ever grows).
    fn refine_cut(&self, path: &str, geometry: &serde_json::Value, subtracted: bool) -> Option<String> {
        let object = geometry.get("kind").and_then(serde_json::Value::as_str) == Some("ai_mask")
            && geometry.get("subtype").and_then(serde_json::Value::as_u64) == Some(0);
        let body = object.then(|| prompt_points(geometry)).filter(|p| !p.is_empty()).and_then(|p| keep_body(path, &p));
        let sky = geometry.get("kind").and_then(serde_json::Value::as_str) == Some("ai_mask")
            && geometry.get("subtype").and_then(serde_json::Value::as_u64) == Some(2);
        if sky && let Some(air) = self.with_haze(path) {
            // The air ends on the land's own edge or fades by itself: no
            // feather (a feather of 4 % of the width blurred the band away).
            return Some(air);
        }
        let path_now = body.as_deref().unwrap_or(path);
        let clear = if object && !subtracted { self.clear_of_sky(path_now) } else { None };
        let path_now = clear.as_deref().unwrap_or(path_now);
        self.soften(path_now, subtracted).or(clear).or(body)
    }

    /// An object's cut with the sky seen through it taken out of its soft
    /// pixels (`edit_haze::clear_of_sky`, read at the frame's size, carried
    /// to the raster's own size as a change only, which only lowers it).
    /// Written beside the cut (`-clear-<hash>.png`); `None` without a sky,
    /// when nothing changes, or for a cut cleared before.
    fn clear_of_sky(&self, path: &str) -> Option<String> {
        if path.contains("-clear-") {
            return None;
        }
        let sky = self.sky.as_ref()?;
        let source = path.split_once("-soft").map(|(head, _)| format!("{head}.png")).filter(|o| std::path::Path::new(o).exists());
        let source = source.as_deref().unwrap_or(path);
        let raster = image::open(source).ok()?.to_luma8();
        let (fw, fh) = (self.frame.width(), self.frame.height());
        let (rw, rh) = raster.dimensions();
        if !self.start.quarter_turns.is_multiple_of(4) || ((rw as f32 / rh as f32) - (fw as f32 / fh as f32)).abs() > 0.01 {
            return None;
        }
        let small = super::mask_at(&raster, fw, fh);
        let clear = super::super::edit_haze::clear_of_sky(&self.frame, sky, &small)?;
        let change = image::ImageBuffer::<image::Luma<f32>, Vec<f32>>::from_fn(fw, fh, |x, y| {
            image::Luma([(f32::from(small.get_pixel(x, y).0[0]) - f32::from(clear.get_pixel(x, y).0[0])) / 255.0])
        });
        let change = image::imageops::resize(&change, rw, rh, image::imageops::FilterType::Triangle);
        let out = image::GrayImage::from_fn(rw, rh, |x, y| {
            let was = f32::from(raster.get_pixel(x, y).0[0]);
            image::Luma([(was - change.get_pixel(x, y).0[0] * 255.0).round().clamp(0.0, was) as u8])
        });
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for b in out.as_raw() {
            hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        let clear = format!("{}-clear-{:08x}.png", source.strip_suffix(".png").unwrap_or(source), hash as u32);
        if !std::path::Path::new(&clear).exists() {
            out.save(&clear).ok()?;
        }
        Some(clear)
    }

    /// A sky cut joined by the haze under it (`edit_haze`): a darkened sky
    /// runs on to the land's own edge instead of stopping above a pale
    /// strip, and a mask leaving out the sky leaves out its haze. Written
    /// beside the cut (`-air-<hash>.png`); `None` without a haze.
    fn with_haze(&self, path: &str) -> Option<String> {
        super::super::edit_haze::join_air(&self.haze.as_ref()?.0, path)
    }

    /// Keep every mask of the reply that selects LAND out of the haze: a
    /// mask whose coverage lies, by its centre of weight, below the haze's
    /// span gets the air (the sky and its haze) subtracted, whether or not
    /// the model asked — light and colour meant for the far mesas lit the
    /// air behind them through a gradient, an ellipse and an object alike,
    /// and the model named the haze in one reply of three (2026-11-23). A
    /// sky selection is joined to the haze instead ([`Self::with_haze`]).
    fn keep_land_out_of_haze(&self, applied: &mut edit_apply::Applied) -> Result<()> {
        let Some((air, span)) = self.haze.as_ref() else { return Ok(()) };
        for g in super::super::edit_haze::land_groups(applied, &self.small, span[3])? {
            applied.subtract_bitmap(g, air);
        }
        Ok(())
    }

    /// A cut selection's hard edge softened where the frame is featureless
    /// (`edit_feather::feather_smooth`, read with the seam guard's own
    /// smoothness test; the zones' `widen_smooth_feather` abstained on the
    /// canyon's haze, whose brightness drifts toward the horizon): a sky
    /// segmenter draws its line across a hazy horizon in about 0.5 % of the
    /// width, and a darkened sky then ends in a visible seam (the canyon of
    /// 2026-11-22: a hard line between the navy sky and the haze above the
    /// mesas). The widening is read at the frame's size and only its CHANGE
    /// is carried to the raster's own size, so an edge the frame draws stays
    /// exactly as cut. A copy is written beside the raster (`-soft-<hash>.png`);
    /// `None` when nothing is widened or the raster is not in the frame's
    /// shape.
    ///
    /// A `subtracted` raster (an exclusion: the sky a land mask leaves out)
    /// only GROWS: the widened edge falls on the side the mask keeps, never
    /// back into what it leaves out — feathered both ways, a sky left out of
    /// the canyon's warm gradient took its warmth along its bottom edge, an
    /// orange fringe above the haze (2026-11-23).
    fn soften(&self, path: &str, subtracted: bool) -> Option<String> {
        // Always from the cut as the segmenter (or the body) left it: a
        // raster softened by an earlier round or build is softened again
        // from its original, under the feather that stands now (the road's
        // mountains carried a round-9 `-soft` and were never feathered where
        // the guard reads, 2026-11-23).
        let original = path.split_once("-soft").map(|(head, _)| format!("{head}.png")).filter(|o| std::path::Path::new(o).exists());
        // The haze is never feathered: it ends on the land's own edge or
        // fades by itself, and a feather of 4 % of the width over a band 1 %
        // tall washed its subtraction out — the canyon's adjust of
        // 2026-11-23 put its warmth back into the haze through a glow mask
        // whose haze had been feathered. One feathered before goes back to
        // its original.
        if path.contains("ai-haze-") {
            return original;
        }
        let source = original.as_deref().unwrap_or(path);
        let raster = image::open(source).ok()?.to_luma8();
        let (fw, fh) = (self.frame.width(), self.frame.height());
        let (rw, rh) = raster.dimensions();
        if !self.start.quarter_turns.is_multiple_of(4) || ((rw as f32 / rh as f32) - (fw as f32 / fh as f32)).abs() > 0.01 {
            return None;
        }
        let small = super::mask_at(&raster, fw, fh);
        let wide = super::super::edit_feather::feather_smooth(&self.frame, &small)?;
        // The change in -255..255, carried as 0..1 (the image crate's float
        // range, which its resize clamps to).
        let change = image::ImageBuffer::<image::Luma<f32>, Vec<f32>>::from_fn(fw, fh, |x, y| {
            image::Luma([(f32::from(wide.get_pixel(x, y).0[0]) - f32::from(small.get_pixel(x, y).0[0]) + 255.0) / 510.0])
        });
        let change = image::imageops::resize(&change, rw, rh, image::imageops::FilterType::Triangle);
        let out = image::GrayImage::from_fn(rw, rh, |x, y| {
            let d = change.get_pixel(x, y).0[0] * 510.0 - 255.0;
            let was = f32::from(raster.get_pixel(x, y).0[0]);
            let now = (was + d).round().clamp(0.0, 255.0);
            image::Luma([if subtracted { now.max(was) } else { now } as u8])
        });
        // Named by its content: a raster an older version names is never
        // overwritten with a different feather.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for b in out.as_raw() {
            hash = (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        let soft = format!("{}-soft-{:08x}.png", source.strip_suffix(".png").unwrap_or(source), hash as u32);
        if soft == path {
            return None;
        }
        if !std::path::Path::new(&soft).exists() {
            out.save(&soft).ok()?;
        }
        Some(soft)
    }

    /// [`Self::soften`], for the tests.
    #[cfg(test)]
    pub(crate) fn soften_for_tests(&self, path: &str, subtracted: bool) -> Option<String> {
        self.soften(path, subtracted)
    }

    /// Bring the engine's tools for the goals the reply's own knobs left
    /// short: into a mask the reply added (its goal), or into a mask of the
    /// engine's own for a base area — the sky (or the ground, the sky
    /// inverted) when a sky was cut, the subject (or the background) when
    /// one was; for an area the globals dose, the global stage's tone-region
    /// tools the reply and the start left unset. The Color swatch tool's hue
    /// points at the colour the region still lacks. Whether any tool was
    /// brought.
    fn bring_tools(&self, applied: &mut edit_apply::Applied, goals: &[dose::Goal], dosed: &dose::Dosed) -> bool {
        let before = applied.knobs().len();
        for (goal, &open) in goals.iter().zip(&dosed.open) {
            // Tools only for a goal with a number still a visible step or
            // more from where the dose aims it (`dose::aim`): a number the
            // reply's edits carried past its look stands where they put it,
            // and no tool is brought to undo them. Which of its numbers each
            // may answer is `dose::tool_answers`'.
            if !open {
                continue;
            }
            let lacks = lacking_hue(goal, &dosed.recipe, &self.small);
            if goal.group != usize::MAX && applied.groups.get(goal.group).is_some_and(|g| g.takes_tools()) {
                applied.add_tools(goal.group, lacks, &goal.label);
                continue;
            }
            // An area goal the globals dose: the global stage's tone-region
            // tools the reply left unset (`edit_apply::is_global_tool`).
            if goal.group != usize::MAX && applied.groups.get(goal.group).is_some_and(|g| g.kind == GroupKind::Global) {
                applied.add_global_tools();
            }
            // The engine makes a mask of its own for the SKY alone: the one
            // area a picture's global controls cannot move apart from the
            // land and that is one surface. A ground, a subject or a
            // background is many surfaces (the road of 2026-11-22: blue
            // mountains, golden grass and grey asphalt as one "ground"), and
            // one mask pushing all of it toward the area's mean washed the
            // mountains pale; the revision is told what such an area lacks.
            if goal.label != "sky" || self.sky.is_none() {
                continue;
            }
            let name = format!("AI dose: {}", goal.label);
            if applied.groups.iter().any(|g| g.kind == GroupKind::Mask(name.clone())) {
                continue;
            }
            if let Err(why) = applied.add_engine_mask(&name, "sky", false, &goal.label) {
                crate::diag::Diag::about(crate::diag::stderr(), self.raw).warn(format!("the engine's mask for the {} was not made ({why})", goal.label));
            }
        }
        applied.knobs().len() > before
    }
}

/// How thin, against the body at the point, a part of an object cut must be
/// to count as another thing attached to it: a part narrower than this share
/// of the body's own thickness at the point is cut away. The cafe of
/// 2026-11-22: the segmenter's object under a point on the sign took the sign
/// WITH both poles (11.1 % of the frame, the poles 1.9 % of it); the poles
/// are about a tenth of the board's thickness, so at a half the board, its
/// letters and its frame stay whole and the poles go.
pub const BODY_NECK: f32 = 0.5;

/// The least share of an object cut [`keep_body`] must remove to rewrite it:
/// a sliver of a few pixels is the cut's own ragged edge, not a second thing.
pub const BODY_MIN_DROP: f32 = 0.05;

/// An `ai` selection's prompt points (0..1): its reference point, then its
/// gesture's dabs (`d x y`, the AI edit's `also`).
fn prompt_points(geometry: &serde_json::Value) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::new();
    if let (Some(x), Some(y)) = (geometry.get("ref_x").and_then(serde_json::Value::as_f64), geometry.get("ref_y").and_then(serde_json::Value::as_f64)) {
        out.push((x as f32, y as f32));
    }
    for stroke in geometry.get("gesture").and_then(serde_json::Value::as_array).into_iter().flatten() {
        for d in stroke.get("dabs").and_then(serde_json::Value::as_str).unwrap_or("").lines() {
            let f: Vec<f32> = d.split_whitespace().skip(1).filter_map(|v| v.parse().ok()).collect();
            if d.starts_with("d ") && f.len() == 2 {
                out.push((f[0], f[1]));
            }
        }
    }
    out
}

/// The BODY of an `ai object` cut under its points (0..1): the
/// segmenter's object is the whole connected thing it sees, a sign with the
/// poles it stands on, while the reply's point names the board. The body is
/// the parts of the cut that stay connected to a point once everything
/// thinner than [`BODY_NECK`] of the cut's thickness at that point is eroded
/// away, grown back by the same radius within the cut (an opening by
/// reconstruction, so a body keeps its own outline), one per point, kept
/// together. Written beside the raster (`-body.png`); `None` when no point is
/// inside the cut or the bodies are the whole cut (less than
/// [`BODY_MIN_DROP`] removed).
pub(crate) fn keep_body(path: &str, points: &[(f32, f32)]) -> Option<String> {
    if path.ends_with("-body.png") || path.contains("-soft") {
        return None;
    }
    let raster = image::open(path).ok()?.to_luma8();
    let (w, h) = (raster.width() as usize, raster.height() as usize);
    let inside: Vec<bool> = raster.pixels().map(|p| p.0[0] >= 128).collect();
    let outside: Vec<bool> = inside.iter().map(|v| !v).collect();
    // Each point's body, kept together: the canyon of 2026-11-23 named five
    // far mesas, and the body under the first alone kept 0.4 % of a 2.8 %
    // cut.
    let mut body = vec![false; w * h];
    let mut any = false;
    for &(x, y) in points {
        let (px, py) = (((x * w as f32) as usize).min(w - 1), ((y * h as f32) as usize).min(h - 1));
        if !inside[py * w + px] || body[py * w + px] {
            continue;
        }
        let Some(part) = body_at(&inside, &outside, w, h, px, py) else { continue };
        for (b, p) in body.iter_mut().zip(part) {
            *b |= p;
        }
        any = true;
    }
    if !any {
        return None;
    }
    let total = inside.iter().filter(|v| **v).count().max(1);
    let kept = inside.iter().zip(&body).filter(|(a, b)| **a && **b).count();
    if (total - kept) as f32 / (total as f32) < BODY_MIN_DROP {
        return None;
    }
    let out = image::GrayImage::from_fn(w as u32, h as u32, |x, y| {
        let i = y as usize * w + x as usize;
        image::Luma([if body[i] { raster.get_pixel(x, y).0[0] } else { 0 }])
    });
    let to = format!("{}-body.png", path.strip_suffix(".png").unwrap_or(path));
    out.save(&to).ok()?;
    Some(to)
}

/// The body of a cut (`inside`) under one pixel: the part still connected to
/// it once everything thinner than [`BODY_NECK`] of the cut's thickness
/// there is eroded, grown back by the same radius (plus 2) within reach.
fn body_at(inside: &[bool], outside: &[bool], w: usize, h: usize, px: usize, py: usize) -> Option<Vec<bool>> {
    // The cut's thickness at the point: the Chebyshev distance to its edge.
    let mut depth = 0usize;
    'grow: for r in 1..w.max(h) {
        for (dx, dy) in (0..=2 * r).flat_map(|k| [(k, 0), (k, 2 * r), (0, k), (2 * r, k)]) {
            let (sx, sy) = ((px + dx).checked_sub(r), (py + dy).checked_sub(r));
            let out = match (sx, sy) {
                (Some(sx), Some(sy)) if sx < w && sy < h => !inside[sy * w + sx],
                _ => true,
            };
            if out {
                break 'grow;
            }
        }
        depth = r;
    }
    let radius = ((depth as f32 * BODY_NECK) as usize).max(1);
    let core: Vec<bool> = super::super::dose::dilate(outside, w, h, radius).into_iter().map(|v| !v).collect();
    if !core[py * w + px] {
        return None;
    }
    // The eroded part connected to the point (4-connected flood fill).
    let mut reached = vec![false; w * h];
    let mut stack = vec![py * w + px];
    reached[py * w + px] = true;
    while let Some(i) = stack.pop() {
        let (cx, cy) = (i % w, i / w);
        let mut visit = |j: usize| {
            if core[j] && !reached[j] {
                reached[j] = true;
                stack.push(j);
            }
        };
        if cx > 0 {
            visit(i - 1);
        }
        if cx + 1 < w {
            visit(i + 1);
        }
        if cy > 0 {
            visit(i - w);
        }
        if cy + 1 < h {
            visit(i + w);
        }
    }
    let grown = super::super::dose::dilate(&reached, w, h, radius + 2);
    Some(grown.iter().zip(inside).map(|(g, i)| *g && *i).collect())
}

/// Where a weight is at least a half, as `[left, top, right, bottom]` in
/// 0..1 of the frame (`None` when nowhere).
/// The start's own masks as the request lists them: each one's line
/// (`controls_text::describe_masks`) and what it measures over its coverage
/// as the render applies it, its share and its span - measured like an
/// area, so the model states a mask's change from numbers it has seen.
pub(crate) fn mask_lines(start: &EditRecipe, plate: &crate::render::Plate, start_lab: &[[f32; 3]], width: usize) -> Vec<String> {
    crate::advisor::controls_text::describe_masks(start)
        .into_iter()
        .map(|(i, line)| {
            let cov = super::coverage_of(&start.masks[i], i, plate, start);
            let look = crate::advisor::look::measure(start_lab, &cov);
            let span = span_of(&cov, width).map_or_else(String::new, |s| format!("; it spans x {:.2}-{:.2}, y {:.2}-{:.2} of the frame", s[0], s[2], s[1], s[3]));
            format!("- {line}; it measures {}{span}", edits::measured_words(&look, "the frame"))
        })
        .collect()
}

fn span_of(weight: &[f32], width: usize) -> Option<[f32; 4]> {
    let height = weight.len() / width.max(1);
    let (mut l, mut t, mut r, mut b) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for (i, &w) in weight.iter().enumerate() {
        if w >= 0.5 {
            let (x, y) = (i % width, i / width);
            (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
        }
    }
    (l != usize::MAX).then(|| [l as f32 / width as f32, t as f32 / height as f32, (r + 1) as f32 / width as f32, (b + 1) as f32 / height as f32])
}

/// Group `g`'s mask's selection under recipe `r`, as the render applies it.
fn selection(applied: &edit_apply::Applied, plate: &crate::render::Plate, g: usize, r: &EditRecipe) -> Vec<f32> {
    match applied.groups[g].mask_index().and_then(|i| r.masks.get(i).map(|m| (i, m))) {
        Some((i, m)) => super::coverage_of(m, i, plate, r),
        None => Vec::new(),
    }
}

/// The hue the Color swatch should push a region toward: the direction of
/// the (a*, b*) it still lacks, its mean over the three bands, as the
/// swatch's wheel reads it (`render::tint_from_push`). `None` when it lacks
/// no colour worth a tint (under 2 in a*b*).
fn lacking_hue(goal: &dose::Goal, recipe: &EditRecipe, plate: &crate::render::Plate) -> Option<f32> {
    let lab = crate::advisor::look::lab_of_image(&super::rendered(plate, &super::without_framing(recipe)).to_rgb8());
    let now = dose::seen(goal, &crate::advisor::look::measure(&lab, &goal.weight));
    let da = (0..3).map(|k| goal.goal.ab[k][0] - now.ab[k][0]).sum::<f32>() / 3.0;
    let db = (0..3).map(|k| goal.goal.ab[k][1] - now.ab[k][1]).sum::<f32>() / 3.0;
    // CIELAB's (a*, b*) and Oklab's (a, b) point the same hues to within the
    // swatch's own fitted wheel; the scale is Oklab's (about 1/300).
    (da.hypot(db) >= 2.0).then(|| crate::render::tint_from_push([da / 300.0, db / 300.0]).0)
}

/// The dose of each group, one clause each: the reply's knobs by their
/// factors, a group without a goal said so, a guard that held it named.
fn dose_line(applied: &edit_apply::Applied, dosed: &dose::Dosed, goals: &[dose::Goal]) -> String {
    applied
        .groups
        .iter()
        .enumerate()
        .filter(|(_, group)| !group.engine)
        .map(|(g, group)| {
            let knobs: Vec<String> = applied
                .knobs()
                .iter()
                .zip(&dosed.factors)
                .enumerate()
                .filter(|(_, (k, _))| k.group == g && !k.tool)
                .map(|(n, (k, f))| {
                    let held = dosed.held.iter().find(|(h, _)| *h == n).map(|(_, why)| format!(" (held by {why})")).unwrap_or_default();
                    format!("{} x{f:.2}{held}", k.key)
                })
                .collect();
            let ungoaled = if goals.iter().any(|x| x.group == g) { "" } else { ", no look stated to measure" };
            format!("{}: {}{ungoaled}", group.label(), knobs.join(", "))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// What the dose left visibly SHORT, for the photographer and for the
/// revision: each goal with a number still one visible step or more short of
/// its look in the way asked (`dose::Reading::short`), those numbers in
/// words, and the knobs at their end. What went past or off a look is in the
/// reading, a different fault: the revision goes further only where a region
/// is short.
fn shortfall(applied: &edit_apply::Applied, dosed: &dose::Dosed) -> String {
    let mut parts: Vec<String> = dosed
        .readings
        .iter()
        .filter_map(|r| {
            let short = r.short();
            (!short.is_empty()).then(|| format!("{} still needs {}", r.label, short.iter().map(|m| m.words()).collect::<Vec<_>>().join(", ")))
        })
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    let ends: Vec<String> = applied.at_their_end(&dosed.factors).into_iter().map(|k| applied.knob_label(k)).collect();
    if !ends.is_empty() {
        parts.push(format!("at the end of their range: {}", ends.join(", ")));
    }
    parts.join("; ")
}

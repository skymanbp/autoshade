//! One photo's edit path: the start developed and measured once, then one or
//! two rounds ([`EditSession::round`]) — the second a revision that sees the
//! first round's result.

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
    /// develop for an analysis, the current edit for an adjust.
    start: EditRecipe,
    adjusting: bool,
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
    controls: String,
    masks: Vec<String>,
    frame_jpeg: Vec<u8>,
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
        let mut notes: Vec<Note> = Vec::new();
        let (plate, initial) = (tools.source)(raw, base).context("develop the photograph for the AI edit")?;
        let plate = super::super::plate_in_rendered_frame(plate, &initial);
        let start = base.cloned().unwrap_or(initial);
        let frame = crate::render::develop_preview(&plate, &super::without_framing(&start));
        let small = crate::render::Plate::thumbnail_of(&plate, dose::DOSE_EDGE);
        let start_small = crate::render::develop_preview(&small, &super::without_framing(&start));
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
        let (references, ref_err) = if hits.is_empty() {
            (Vec::new(), None)
        } else {
            super::prepare_references(hits, tools, req.send_reference_image)
        };
        if let Some(e) = ref_err {
            notes.push(Note::new(keys::STYLE_REF_IMAGE_FAILED, vec![("e", e)]));
        }
        let weighed: Vec<(f64, &[(AreaName, crate::advisor::look::AreaLook)])> =
            references.iter().filter_map(|r| r.areas.as_deref().map(|a| (r.weight, a))).collect();
        let targets = super::reference_targets(&measured.looks, &weighed, req.strength.get());
        let (controls, masks) = crate::advisor::controls_text::describe(&start);
        let edge = super::super::ADVISOR_PREVIEW_EDGE;
        let frame_jpeg = super::jpeg_of(&crate::render::thumbnail(&frame, edge, edge))?;
        let files = hits.iter().map(|h| super::super::stem(Path::new(&h.entry.path)).to_string()).collect();
        Ok(EditSession {
            raw,
            cfg,
            req,
            direction,
            tools,
            start,
            adjusting: base.is_some(),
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
            frame_jpeg,
            notes,
            rounds: Cell::new(0),
        })
    }

    /// The recipe the edits start from (IMAGE 1 of every check).
    pub fn start(&self) -> &EditRecipe {
        &self.start
    }

    /// The references in words and numbers, and their pictures when shown:
    /// what the judge reads beside the instruction.
    pub fn judge_references(&self) -> (Option<String>, Vec<&[u8]>) {
        let lines = super::reference_lines(&self.references);
        let block = edits::references_block(&lines);
        let targets = edits::targets_paragraph(&self.targets, self.req.strength);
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
            areas: &self.measured.looks,
            controls: &self.controls,
            masks: &self.masks,
            direction: self.direction,
            adherence: self.req.adherence,
            strength: self.req.strength,
            references,
            shown,
            targets: &self.targets,
            revision,
        }
    }

    /// ONE round: ask for the edits (with the revision's material when
    /// given), lay them on the start, cut new selections, dose them.
    pub fn round(&self, revision: Option<EditRevision<'_>>) -> Result<EditOutcome> {
        let references = super::reference_lines(&self.references);
        let shown = super::shown_references(&self.references);
        let reply = edits::ask_edits(self.cfg, &self.ask(&references, &shown, revision)).context("the control edits call")?;
        let mut notes = self.notes.clone();
        let mut applied = edit_apply::apply(&self.start, &reply)?;
        let uncut = applied.resolve_masks(|r| (self.tools.masks)(self.raw, r))?;
        let n = applied.groups.len();
        let edited = applied.dosed(&vec![1.0; n])?;
        let small = &self.small;
        let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(small, &super::without_framing(r))) };
        let global = applied.groups.iter().position(|g| g.kind == GroupKind::Global).unwrap_or(usize::MAX);
        let mut goals = super::area_goals(&self.measured, &self.targets, &reply, global);
        let (mask_goals, coverage) = super::mask_goals(&applied, &edited, small, &self.measured.lab, &reply);
        goals.extend(mask_goals);
        let pixels = self.measured.lab.len();
        let group_weights: Vec<Vec<f32>> = (0..n)
            .map(|g| coverage.iter().find(|(k, _)| *k == g).map_or_else(|| vec![1.0; pixels], |(_, c)| c.clone()))
            .collect();
        let mut dosed = dose::dose(&applied, &goals, &self.measured.lab, &group_weights, &render)?;
        dose::hold_haloes(&applied, &goals, &mut dosed, &coverage, (small.width() as usize, small.height() as usize), &render)?;
        let labels: Vec<String> = applied.groups.iter().map(|g| g.label()).collect();
        let round = self.rounds.get() + 1;
        self.rounds.set(round);
        if let Some(dir) = &self.tools.dump {
            let result = render(&dosed.recipe)?;
            if let Err(e) = super::dump(&dir.join(format!("round-{round}")), &self.frame, [self.sky.as_ref(), self.subject.as_ref()], &result, &reply, &dosed, &labels) {
                crate::diag::Diag::about(crate::diag::stderr(), self.raw).warn(format!("the AI edit dump could not be written ({e:#})"));
            }
        }
        let mut recipe = dosed.recipe.clone();
        recipe.rationale = String::new();
        notes.insert(0, Note::new(keys::EDIT_LOOK, vec![("look", reply.look.clone())]));
        let files: Vec<String> = reply.guides.iter().filter_map(|&k| self.files.get(k - 1).cloned()).collect();
        if !files.is_empty() {
            notes.push(Note::new(keys::EDIT_GUIDES, vec![("n", files.len().to_string()), ("files", files.join(", "))]));
        }
        let dropped: Vec<String> = reply.dropped.iter().chain(&applied.dropped).map(|(what, why)| format!("{what}: {why}")).collect();
        if !dropped.is_empty() {
            notes.push(Note::new(keys::EDIT_DROPPED, vec![("edits", dropped.join("; "))]));
        }
        if let Some(w) = uncut {
            notes.push(Note::new(keys::EDIT_MASKS_UNCUT, vec![("e", w)]));
        }
        for d in &reply.departures {
            notes.push(Note::new(keys::EDIT_DEPARTURE, vec![("area", d.area.clone()), ("why", d.why.clone())]));
        }
        if n > 0 {
            let doses: Vec<String> = applied
                .groups
                .iter()
                .enumerate()
                .map(|(g, group)| {
                    let held = dosed.held.iter().find(|(h, _)| *h == g).map(|(_, why)| format!(", held by {why}")).unwrap_or_default();
                    let ungoaled = if goals.iter().any(|x| x.group == g) { "" } else { ", no look stated to measure" };
                    format!("{} x{:.2}{held}{ungoaled}", group.label(), dosed.factors[g])
                })
                .collect();
            notes.push(Note::new(keys::EDIT_DOSE, vec![("doses", doses.join("; ")), ("n", dosed.renders.to_string())]));
        }
        let reading = dosed.readings.iter().map(dose::Reading::line).collect::<Vec<_>>().join("; ");
        if !reading.is_empty() {
            notes.push(Note::new(keys::EDIT_READING, vec![("reading", reading.clone())]));
        }
        let mut all = Vec::new();
        for note in notes {
            push(&mut recipe, &mut all, note);
        }
        let applied_text = applied.describe(&recipe);
        Ok(EditOutcome { recipe, look: reply.look, reading, applied: applied_text, notes: all })
    }
}

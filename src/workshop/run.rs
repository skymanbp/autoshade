//! The SYNCHRONOUS executor: the turn loop of contract §1 run headlessly
//! against the store — what `autoshade workshop` runs, and how the feature
//! is tested without a window. The desktop app runs the steps through its
//! own actions and uses only [`super::plan`], the steps, the transcript, the
//! outcomes, the ledger and the cancel; not this.
//!
//! Every step is the library function the CLI's own subcommand calls:
//! `adjust` the AI edit (`pipeline::produce_develop`), `denoise` the
//! `denoise` command's two arms, `stack` `stack::stack_files`, `heal`
//! `retouch::heal`, `fill` `generative::retouch` / `auto_fill_onto`,
//! `reimagine` `generative::reimagine`, `fit` the `match` command's global
//! fit (`pipeline::run_fit`), `export` `render::render_to_file`, `save` the
//! `analyze` command's gated commit. New masters go to the delivery folder
//! (./out) like their siblings'; the develop is written to the store only by
//! `save`.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use serde_json::json;

use super::{english, keys, plan, BenchPhoto, Cancel, FillTarget, Format, Ledger, Outcome, Region, Reply, Spend, Start, Step, Transcript, View, Weight, TURN_MAX_PLANNER_CALLS};
use crate::advisor::AdvisorError;
use crate::config::Config;
use crate::pipeline::edit::EditTools;
use crate::pipeline::{GradeRequest, Guide};
use crate::rationale::Note;
use crate::recipe::EditRecipe;

/// One card of the session's strip: its name, its develop, and the master
/// its pixels come from (`None`: the photograph itself).
#[derive(Debug, Clone)]
pub struct Card {
    pub name: String,
    pub recipe: EditRecipe,
    pub origin: Option<PathBuf>,
    /// A generated rendition (`reimagine`): what `fit` reads.
    pub generated: bool,
}

type FrameFn<'a> = Box<dyn Fn(&Path, &EditRecipe) -> Result<Vec<u8>> + 'a>;
type StartFn<'a> = Box<dyn Fn(&Path) -> Result<EditRecipe> + 'a>;

/// What the executor reaches the outside through, so the tests drive it
/// with fakes.
pub struct Tools<'a> {
    /// A JPEG of `recipe` rendered from `source` at the advisor's edge.
    pub frame: FrameFn<'a>,
    /// The photograph's initial develop (what `reset` returns to).
    pub start: StartFn<'a>,
    /// The AI edit's own tools (`adjust`).
    pub edit: EditTools<'a>,
    pub sink: &'a dyn crate::diag::Sink,
}

impl<'a> Tools<'a> {
    /// The production tools.
    pub fn production(cfg: &'a Config, sink: &'a dyn crate::diag::Sink) -> Self {
        Tools {
            frame: Box::new(move |src, r| jpeg(&frame_of(src, r, sink)?)),
            start: Box::new(|raw| crate::pipeline::fit_source(raw).map(|(_, r)| r)),
            edit: EditTools::production(cfg, sink),
            sink,
        }
    }
}

/// `recipe` rendered from `source` at the advisor's edge: a RAW as the export
/// develops it, a baked file (a JPEG, a PNG, a master) as the export renders
/// one (`render::render_baked_to_image`) — `render_to_image_in` reads RAWs
/// only, and the planner's picture of a JPEG could not be made at all.
fn frame_of(source: &Path, recipe: &EditRecipe, sink: &dyn crate::diag::Sink) -> Result<image::DynamicImage> {
    let edge = Some(crate::pipeline::ADVISOR_PREVIEW_EDGE);
    let _permit = crate::decode::DecodePermit::acquire();
    if crate::decode::is_raw(source) {
        return crate::render::render_to_image_in(source, recipe, None, edge, crate::render::ExportColorSpace::Srgb, sink);
    }
    let frame = crate::render::SourceFrame::of(source)?;
    frame.check(recipe)?;
    // baked-by-construction: `is_raw` returned above, so this is a baked file.
    let img = crate::decode::load_image_for_develop(source)?;
    crate::render::render_baked_to_image(&img, recipe, None, edge, frame.baked(), frame.colour_nr_in_pixels(), &crate::diag::Diag::about(sink, source))
}

fn jpeg(img: &image::DynamicImage) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    img.to_rgb8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)?;
    Ok(out)
}

/// What one user message came to.
#[derive(Debug, Default)]
pub struct Turn {
    /// The planner's replies, in order.
    pub replies: Vec<Reply>,
    /// Every step run, with how it ended.
    pub ran: Vec<(Step, Outcome)>,
    /// The CONFIRM steps (and those after them) shown and not run.
    pub waiting: Vec<Step>,
    /// The program's closing line(s) to the user.
    pub closing: Vec<String>,
    /// The planner calls this message made.
    pub planner_calls: usize,
    /// The model requests this message sent.
    pub spend: Spend,
    pub stopped: bool,
}

/// One workshop conversation over one photograph.
pub struct Session {
    pub photo: PathBuf,
    /// The other photos in play: B, C, … in order.
    pub bench: Vec<PathBuf>,
    pub cards: Vec<Card>,
    pub active: usize,
    pub region: Option<Region>,
    /// The language `say` is written in.
    pub language: String,
    /// What the planner is told of the bench, read once.
    bench_info: Vec<BenchPhoto>,
    pub transcript: Transcript,
    /// This conversation's requests.
    pub ledger: Ledger,
    undo: Vec<(Vec<Card>, usize)>,
    redo: Vec<(Vec<Card>, usize)>,
}

/// "A", "B", … for bench position `i` (0 is the photograph itself).
fn label(i: usize) -> String {
    char::from(b'A' + (i.min(25) as u8)).to_string()
}

/// What the planner is told of each bench photo: its label, kind and size.
fn bench_photos(photo: &Path, bench: &[PathBuf]) -> Vec<BenchPhoto> {
    std::iter::once(photo)
        .chain(bench.iter().map(PathBuf::as_path))
        .enumerate()
        .map(|(i, p)| BenchPhoto::of(label(i), p))
        .collect()
}

fn note(key: &'static str, args: Vec<(&'static str, String)>) -> Note {
    Note::new(key, args)
}

fn failed(why: impl std::fmt::Display) -> Outcome {
    Outcome::failed(note(keys::FAILED, vec![("why", why.to_string())]))
}

fn refused(why: impl Into<String>) -> Outcome {
    Outcome::failed(note(keys::REFUSED, vec![("why", why.into())]))
}

impl Session {
    /// The photograph's saved develop, or its initial develop.
    pub fn open(photo: &Path, bench: Vec<PathBuf>, tools: &Tools<'_>) -> Result<Self> {
        let saved = crate::pipeline::saved_recipe_snapshot(photo, &crate::diag::photo(photo)).map(|mut r| {
            let dir = crate::store::develop_dir(photo);
            if dir.is_dir() {
                crate::store::resolve_mask_paths(&mut r, &dir);
            }
            r
        });
        let recipe = match saved {
            Some(r) => r,
            None => (tools.start)(photo)?,
        };
        Ok(Self::with(photo, bench, recipe))
    }

    /// A session on `recipe`, the store not read.
    pub fn with(photo: &Path, bench: Vec<PathBuf>, recipe: EditRecipe) -> Self {
        let bench_info = bench_photos(photo, &bench);
        Session {
            bench_info,
            photo: photo.to_path_buf(),
            bench,
            cards: vec![Card { name: "Original".into(), recipe, origin: None, generated: false }],
            active: 0,
            region: None,
            language: "English".into(),
            transcript: Transcript::new(),
            ledger: Ledger::new(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn card(&self) -> &Card {
        &self.cards[self.active]
    }

    /// The pixels the active card develops.
    fn source(&self) -> PathBuf {
        self.card().origin.clone().unwrap_or_else(|| self.photo.clone())
    }

    fn remember(&mut self) {
        self.undo.push((self.cards.clone(), self.active));
        self.redo.clear();
    }

    fn add_card(&mut self, base: &str, recipe: EditRecipe, origin: Option<PathBuf>, generated: bool) -> String {
        let n = self.cards.iter().filter(|c| c.name.starts_with(base)).count() + 1;
        let name = format!("{base} {n}");
        self.remember();
        self.cards.push(Card { name: name.clone(), recipe, origin, generated });
        self.active = self.cards.len() - 1;
        name
    }

    /// One user message, the turn loop of contract §1: the planner, the
    /// steps it asks for in order — DIRECT ones at once, CONFIRM ones (and
    /// everything after the first) only with `yes` — and the planner again
    /// only when a step fails or its reply could not be used, at most
    /// [`TURN_MAX_PLANNER_CALLS`] times. The closing line is the program's,
    /// from the outcomes. `cancel` stops it before the next model call or
    /// step and kills a running child.
    pub fn turn(&mut self, cfg: &Config, tools: &Tools<'_>, user_text: &str, yes: bool, cancel: &Cancel) -> Turn {
        let ledger = self.ledger.clone();
        let before = ledger.snapshot();
        let mut turn = ledger.scope(|| cancel.scope(|| self.turn_inner(cfg, tools, user_text, yes, cancel)));
        turn.spend = ledger.snapshot().since(before);
        turn
    }

    fn turn_inner(&mut self, cfg: &Config, tools: &Tools<'_>, user_text: &str, yes: bool, cancel: &Cancel) -> Turn {
        let mut turn = Turn::default();
        let message = user_text.trim().to_string();
        let mut replan = false;
        loop {
            if turn.planner_calls >= TURN_MAX_PLANNER_CALLS {
                if replan {
                    turn.closing.push(english(&note(keys::CALLS_USED_UP, Vec::new())));
                }
                break;
            }
            if cancel.is_cancelled() {
                turn.stopped = true;
                break;
            }
            // The first call reads the message as new; a re-plan reads it,
            // and what came of it, in the conversation.
            let asked = self.ask_planner(cfg, tools, if turn.planner_calls == 0 { &message } else { "" }, cancel);
            if turn.planner_calls == 0 {
                self.transcript.user(&message);
            }
            let reply = match asked {
                Ok(r) => r,
                Err(AdvisorError::Cancelled) => {
                    turn.planner_calls += 1;
                    turn.stopped = true;
                    break;
                }
                Err(e @ (AdvisorError::ModelFailure(_) | AdvisorError::Json(_))) => {
                    // A reply the program cannot use: said in the transcript,
                    // and the planner asked again within the cap.
                    turn.planner_calls += 1;
                    let o = refused(crate::advisor::BoundedUntrustedText::diagnostic(&e.to_string(), &[]).into_string());
                    self.transcript.said(&english(&o.note));
                    turn.closing.push(english(&o.note));
                    replan = true;
                    continue;
                }
                Err(e) => {
                    turn.planner_calls += 1;
                    turn.closing.push(english(&failed(e).note));
                    break;
                }
            };
            turn.planner_calls += 1;
            self.transcript.reply(&reply);
            let steps = reply.steps.clone();
            turn.replies.push(reply);
            replan = false;
            for (i, step) in steps.iter().enumerate() {
                if cancel.is_cancelled() {
                    turn.stopped = true;
                    break;
                }
                if step.weight() == Weight::Confirm && !yes {
                    turn.waiting = steps[i..].to_vec();
                    self.transcript.waiting(&turn.waiting);
                    break;
                }
                let o = self.execute(cfg, tools, step);
                if o.note.key == keys::STOPPED {
                    turn.stopped = true;
                }
                self.transcript.outcome(step, &o);
                let ok = o.ok;
                turn.ran.push((step.clone(), o));
                if turn.stopped {
                    break;
                }
                if !ok {
                    replan = true;
                    break;
                }
            }
            if !replan || turn.stopped {
                break;
            }
        }
        if turn.stopped {
            turn.closing.push(english(&note(keys::STOPPED, Vec::new())));
        }
        let mut lines: Vec<String> = turn.ran.iter().map(|(_, o)| english(&o.note)).collect();
        if !turn.waiting.is_empty() {
            let names: Vec<&str> = turn.waiting.iter().map(Step::name).collect();
            lines.push(english(&note(keys::WAITING, vec![("steps", names.join(", "))])));
        }
        lines.append(&mut turn.closing);
        turn.closing = lines;
        for l in &turn.closing {
            self.transcript.said(l);
        }
        turn
    }

    fn ask_planner(&self, cfg: &Config, tools: &Tools<'_>, message: &str, cancel: &Cancel) -> Result<Reply, AdvisorError> {
        let card = self.card();
        let frame = (tools.frame)(&self.source(), &card.recipe).map_err(|e| AdvisorError::Missing(format!("the picture for the planner ({e})")))?;
        let cards: Vec<String> = self.cards.iter().map(|c| c.name.clone()).collect();
        let view = View {
            language: &self.language,
            card: &card.name,
            recipe: &card.recipe,
            cards: &cards,
            bench: &self.bench_info,
            canvas: "A",
            region: self.region,
            undo: self.undo.len(),
            redo: self.redo.len(),
        };
        plan(cfg, &view, &self.transcript, message, &[frame], cancel)
    }

    /// Run one step; never panics, never fails the turn: what went wrong is
    /// the outcome.
    pub fn execute(&mut self, cfg: &Config, tools: &Tools<'_>, step: &Step) -> Outcome {
        if crate::advisor::spend::cancelled() {
            return Outcome::failed(note(keys::STOPPED, Vec::new()));
        }
        match self.execute_inner(cfg, tools, step) {
            Ok(o) => o,
            Err(e) if crate::advisor::spend::cancelled() || e.downcast_ref::<AdvisorError>().is_some_and(|a| matches!(a, AdvisorError::Cancelled)) => {
                Outcome::failed(note(keys::STOPPED, Vec::new()))
            }
            Err(e) => failed(crate::rationale::error_line(&e)),
        }
    }

    fn execute_inner(&mut self, cfg: &Config, tools: &Tools<'_>, step: &Step) -> Result<Outcome> {
        if let Some(why) = step.refusal() {
            return Ok(refused(why));
        }
        let part = crate::pipeline::photo_base_part(&self.photo);
        let quality = cfg.openai_image_quality.clone();
        match step {
            Step::Adjust { direction, from, refine } => {
                let src = self.source();
                let base = match from {
                    Start::Current => Some(self.card().recipe.clone()),
                    Start::Neutral => None,
                };
                let req = GradeRequest { guide: Guide::Direction, ..GradeRequest::default() };
                let (recipe, verdict, notes) =
                    crate::pipeline::produce_develop_with(&src, None, cfg, false, Some(direction), base.as_ref(), req, *refine, tools.sink, &tools.edit)?;
                let score = notes.iter().find(|n| n.key == crate::rationale::keys::EDIT_JUDGE).and_then(|n| n.args.iter().find(|(k, _)| *k == "score").map(|(_, v)| v.clone()));
                self.remember();
                self.cards[self.active].recipe = recipe;
                let facts = json!({
                    "verdict": format!("{:?}", verdict.decision).to_lowercase(),
                    "notes": notes.iter().map(|n| n.key).collect::<Vec<_>>(),
                });
                Ok(Outcome::done(
                    match score {
                        Some(s) => note(keys::ADJUSTED_CHECKED, vec![("score", s)]),
                        None => note(keys::ADJUSTED, Vec::new()),
                    },
                    facts,
                ))
            }
            Step::Set { values } => {
                let mut v = serde_json::to_value(&self.card().recipe)?;
                for s in values {
                    v[s.control.as_str()] = json!(s.value);
                }
                let recipe: EditRecipe = serde_json::from_value(v).context("the controls could not be set")?;
                self.remember();
                self.cards[self.active].recipe = recipe;
                let what = values.iter().map(|s| format!("{} to {}", s.control, s.value)).collect::<Vec<_>>().join(", ");
                Ok(Outcome::done(note(keys::SET, vec![("what", what)]), json!({"set": values.len()})))
            }
            Step::Frame { crop, aspect, straighten_deg, turn } => {
                let mut r = self.card().recipe.clone();
                if let Some(c) = crop {
                    r.crop = Some(crate::recipe::Crop { left: c.left, top: c.top, right: c.right, bottom: c.bottom });
                }
                if let Some(a) = aspect.as_deref().and_then(super::parse_aspect) {
                    let frame = (tools.frame)(&self.source(), &EditRecipe { crop: None, ..r.clone() })?;
                    let img = image::load_from_memory(&frame)?;
                    let f = img.width().max(1) as f32 / img.height().max(1) as f32;
                    let (cw, ch) = if a < f { (a / f, 1.0) } else { (1.0, f / a) };
                    r.crop = Some(crate::recipe::Crop { left: (1.0 - cw) / 2.0, top: (1.0 - ch) / 2.0, right: (1.0 + cw) / 2.0, bottom: (1.0 + ch) / 2.0 });
                }
                if let Some(d) = straighten_deg {
                    r.straighten_deg = *d;
                }
                if let Some(t) = turn {
                    r.quarter_turns = (i16::from(r.quarter_turns) + i16::from(*t)).rem_euclid(4) as u8;
                }
                self.remember();
                self.cards[self.active].recipe = r;
                Ok(Outcome::done(note(keys::FRAMED, Vec::new()), serde_json::Value::Null))
            }
            Step::Denoise {} => {
                let src = self.source();
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, crate::store::DENOISE_MASTER_TAG, "tif"))?;
                let opts = crate::denoise::DenoiseOpts::from_config(cfg, None, crate::denoise::default_strength_for(&src));
                if crate::decode::is_raw(&src) {
                    crate::render::render_master_to_file(&src, &part, &out, Some(&opts), tools.sink)?;
                } else {
                    crate::denoise::denoise_active(&opts, &src, &crate::render::BasePart::default(), &out)?;
                }
                let card = self.add_card("Denoised", EditRecipe::default(), Some(out.clone()), false);
                Ok(Outcome::done(note(keys::DENOISED, vec![("card", card.clone())]), json!({"master": out})).with_card(card))
            }
            Step::Stack { kind, frames } => {
                let mut inputs = vec![self.photo.clone()];
                for f in frames {
                    let i = (f.trim().bytes().next().unwrap_or(b'?').to_ascii_uppercase()).wrapping_sub(b'A') as usize;
                    match self.bench.get(i.wrapping_sub(1)) {
                        Some(p) if i >= 1 && f.trim().len() == 1 => inputs.push(p.clone()),
                        _ => return Ok(refused(format!("\"{}\" is not a photo on the bench", f.chars().take(8).collect::<String>()))),
                    }
                }
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, crate::store::STACK_MASTER_TAG, "tif"))?;
                let opts = crate::stack::merge::MergeOptions { kind: kind.kind(), align: Some(crate::stack::align::AlignParams::DEFAULT) };
                let done = crate::stack::stack_files(&inputs, &part, &opts, None, &out)?;
                let card = self.add_card("Stacked", EditRecipe::default(), Some(out.clone()), false);
                Ok(Outcome::done(
                    note(keys::STACKED, vec![("frames", inputs.len().to_string()), ("card", card.clone())]),
                    json!({"master": out, "uncovered": done.merged.uncovered, "headroom_ev": done.merged.headroom_ev}),
                )
                .with_card(card))
            }
            Step::Heal { auto } => {
                let src = self.source();
                let mask = if *auto {
                    None
                } else {
                    match self.region_mask(tools, &src)? {
                        Some(m) => Some(m),
                        None => return Ok(refused("there is no box drawn on the canvas to heal")),
                    }
                };
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "heal", "png"))?;
                let report = crate::retouch::heal(cfg, &src, &part, mask.as_deref(), *auto, false, None, &out)?;
                let card = self.add_card("Healed", EditRecipe::default(), Some(out.clone()), false);
                Ok(Outcome::done(note(keys::HEALED, vec![("spots", report.spots.to_string()), ("card", card.clone())]), json!({"master": out, "spots": report.spots})).with_card(card))
            }
            Step::Fill { target, prompt } => {
                let src = self.source();
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "retouch", "png"))?;
                let words = prompt.as_deref().unwrap_or("");
                let facts = match target {
                    FillTarget::Found => {
                        if words.trim().is_empty() {
                            return Ok(refused("a fill without a box needs words saying what to change"));
                        }
                        let report = crate::generative::auto_fill_onto(
                            cfg,
                            &src,
                            || crate::render::master_pixels_for(&src, &part, Some(2048)),
                            "preview",
                            &crate::generative::AutoFillJob { prompt: words, quality: &quality, out: &out },
                        )?;
                        json!({"layer": out, "coverage": report.coverage})
                    }
                    _ => {
                        let Some(mask) = self.fill_mask(cfg, tools, &src, *target)? else {
                            return Ok(refused("there is no box drawn on the canvas to fill"));
                        };
                        crate::generative::retouch(cfg, &src, &part, &mask, words, &quality, false, &out)?;
                        json!({"master": out})
                    }
                };
                let card = self.add_card("Filled", EditRecipe::default(), Some(out), false);
                Ok(Outcome::done(note(keys::FILLED, vec![("card", card.clone())]), facts).with_card(card))
            }
            Step::Reimagine { prompt } => {
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "reimagine", "png"))?;
                let report = crate::generative::reimagine(cfg, &self.source(), prompt, "high", &quality, false, &out)?;
                let card = self.add_card("Generated", EditRecipe::default(), Some(out.clone()), true);
                Ok(Outcome::done(note(keys::REIMAGINED, vec![("card", card.clone())]), json!({"master": out, "divergence": report.divergence.d})).with_card(card))
            }
            Step::Fit {} => {
                let Some(target) = self.cards.iter().rev().find(|c| c.generated).and_then(|c| c.origin.clone()) else {
                    return Ok(refused("there is no generated version to take the look from"));
                };
                let (mut plate, mut base) = crate::pipeline::fit_source(&self.photo)?;
                let tgt = crate::render::source_pixels(&target, Some(2048))?;
                let raw = crate::decode::is_raw(&self.photo).then_some(self.photo.as_path());
                let fitted = crate::pipeline::fit_target(&mut plate, raw, &tgt, &mut base)?;
                let (report, _) = crate::pipeline::run_fit(&crate::pipeline::FitRun {
                    plate: &plate,
                    target: &fitted,
                    base: &base,
                    options: crate::fit::FitOptions { strength: crate::recipe::GradeStrength::from_optional(None), provider: None },
                    zoned: None,
                    reread: Some(&self.photo),
                    sink: tools.sink,
                })?;
                let card = self.add_card("Fitted", report.recipe, None, false);
                Ok(Outcome::done(note(keys::FITTED, vec![("card", card.clone())]), json!({"err_before": report.err_before, "err_after": report.err_after})).with_card(card))
            }
            Step::Export { format, long_edge, quality } => {
                let format = format.unwrap_or(Format::Jpeg);
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "workshop", format.ext()))?;
                let src = self.source();
                let mut recipe = self.card().recipe.clone();
                let _ = crate::pipeline::resolve_develop_masks(cfg, &self.photo, &src, &mut recipe);
                let opts = crate::render::ExportOpts { long_edge: long_edge.filter(|e| *e > 0), jpeg_quality: quality.unwrap_or(95), ..Default::default() };
                let (w, h) = crate::render::render_to_file(&src, &recipe, &out, None, Some(&opts), tools.sink)?;
                Ok(Outcome::done(note(keys::EXPORTED, vec![("path", out.display().to_string())]), json!({"path": out, "width": w, "height": h})))
            }
            Step::Save {} => {
                let card = self.card().clone();
                let path = match &card.origin {
                    None => {
                        crate::store::with_develop_lock(&self.photo, crate::store::DevelopLockMode::Wait, || -> Result<()> {
                            crate::store::backup_saved_develop(&self.photo, Some(&card.recipe)).map_err(|e| anyhow!("backing the saved develop up failed ({e})"))?;
                            crate::pipeline::commit_analyzed_develop(&self.photo, &card.recipe, tools.sink)
                        })?;
                        crate::store::recipe_target(&self.photo)
                    }
                    // A card on a master: its develop beside the master, the
                    // way `stack` writes an HDR master's recipe.
                    Some(origin) => crate::pipeline::write_recipe(&self.photo, &card.recipe, Some(crate::pipeline::default_out(origin, "recipe", "json")), tools.sink)?,
                };
                Ok(Outcome::done(note(keys::SAVED, Vec::new()), json!({"path": path})))
            }
            Step::Undo { n } | Step::Redo { n } => {
                let undo = matches!(step, Step::Undo { .. });
                let mut walked = 0u32;
                for _ in 0..*n {
                    let (from, to) = if undo { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
                    let Some((cards, active)) = from.pop() else { break };
                    to.push((std::mem::replace(&mut self.cards, cards), std::mem::replace(&mut self.active, active)));
                    walked += 1;
                }
                if walked == 0 {
                    return Ok(refused(if undo { "there is nothing to undo" } else { "there is nothing to redo" }));
                }
                Ok(Outcome::done(note(if undo { keys::UNDONE } else { keys::REDONE }, vec![("n", walked.to_string())]), serde_json::Value::Null))
            }
            Step::UseCard { name } => {
                let Some(i) = self.cards.iter().position(|c| c.name.eq_ignore_ascii_case(name.trim())) else {
                    return Ok(refused(format!("there is no card named \"{}\"", name.chars().take(64).collect::<String>())));
                };
                self.remember();
                self.active = i;
                Ok(Outcome::done(note(keys::CARD, vec![("card", self.cards[i].name.clone())]), serde_json::Value::Null))
            }
            Step::Reset {} => {
                let start = match &self.card().origin {
                    None => (tools.start)(&self.photo)?,
                    Some(_) => EditRecipe::default(),
                };
                self.remember();
                self.cards[self.active].recipe = start;
                Ok(Outcome::done(note(keys::RESET, Vec::new()), serde_json::Value::Null))
            }
        }
    }

    /// The user's box as an RGBA mask at the active frame's size,
    /// transparent inside (the painted-area convention of heal and fill),
    /// written under the delivery folder; `None` without a box.
    fn region_mask(&self, tools: &Tools<'_>, src: &Path) -> Result<Option<PathBuf>> {
        let Some(r) = self.region else { return Ok(None) };
        let img = image::load_from_memory(&(tools.frame)(src, &self.card().recipe)?)?;
        let (w, h) = (img.width().max(1), img.height().max(1));
        let inside = |x: u32, y: u32| {
            let (fx, fy) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            fx >= r.left && fx <= r.right && fy >= r.top && fy <= r.bottom
        };
        let mask = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([0, 0, 0, if inside(x, y) { 0 } else { 255 }]));
        let path = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "workshop-mask", "png"))?;
        mask.save(&path)?;
        Ok(Some(path))
    }

    /// The painted-area mask of a fill: the user's box, or the sky or main
    /// subject as the segmenter cuts them from the active frame.
    fn fill_mask(&self, cfg: &Config, tools: &Tools<'_>, src: &Path, target: FillTarget) -> Result<Option<PathBuf>> {
        let what = match target {
            FillTarget::Box => return self.region_mask(tools, src),
            FillTarget::Sky => "sky",
            FillTarget::Subject => "subject",
            FillTarget::Found => unreachable!("the found fill takes no mask"),
        };
        let frame = image::load_from_memory(&(tools.frame)(src, &self.card().recipe)?)?;
        let staged = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "workshop-frame", "png"))?;
        frame.to_rgb8().save(&staged)?;
        let cut = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "workshop-cut", "png"))?;
        let segmented = crate::segment::segment_file(&crate::segment::SegmentOpts::from_config(cfg, what), &staged, &cut);
        let _ = std::fs::remove_file(&staged);
        segmented?;
        let grey = crate::render::open_mask_bounded(&cut)?.to_luma8();
        let _ = std::fs::remove_file(&cut);
        let mask = image::RgbaImage::from_fn(grey.width(), grey.height(), |x, y| image::Rgba([0, 0, 0, 255 - grey.get_pixel(x, y).0[0]]));
        let path = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "workshop-mask", "png"))?;
        mask.save(&path)?;
        Ok(Some(path))
    }
}

/// The command's inputs.
pub struct Args<'a> {
    pub photo: &'a Path,
    pub says: &'a [String],
    pub bench: &'a [PathBuf],
    pub yes: bool,
    pub region: Option<Region>,
}

/// `autoshade workshop`: open the session, run each `--say` as one user
/// message, and print what was said, the steps, their outcomes and the
/// ledger to `out`.
pub fn cli(cfg: &Config, tools: &Tools<'_>, args: &Args<'_>, out: &mut dyn std::io::Write) -> Result<()> {
    if args.says.is_empty() {
        anyhow::bail!("nothing to do: give at least one --say \"…\"");
    }
    for b in args.bench {
        if !b.is_file() {
            anyhow::bail!("--bench {} does not exist", b.display());
        }
    }
    let mut s = Session::open(args.photo, args.bench.to_vec(), tools)?;
    s.region = args.region;
    let cancel = Cancel::new();
    for (k, said) in args.says.iter().enumerate() {
        writeln!(out, "you: {said}")?;
        let turn = s.turn(cfg, tools, said, args.yes, &cancel);
        for r in &turn.replies {
            if !r.say.is_empty() {
                writeln!(out, "workshop: {}", r.say)?;
            }
            if let Some(a) = &r.ask {
                writeln!(out, "workshop asks: {a}")?;
            }
            if let Some(c) = &r.cannot {
                writeln!(out, "workshop cannot: {c}")?;
            }
            for st in &r.steps {
                writeln!(out, "  step {} [{}] {}", st.name(), if st.weight() == Weight::Direct { "direct" } else { "confirm" }, serde_json::to_string(st)?)?;
            }
        }
        for (st, o) in &turn.ran {
            writeln!(out, "  ran {}: {} — {}", st.name(), if o.ok { "ok" } else { "failed" }, english(&o.note))?;
        }
        if !turn.waiting.is_empty() {
            let calls = turn.waiting.iter().fold(Spend::default(), |a, st| {
                let c = st.paid_calls_at_most();
                Spend { analysis: a.analysis + c.analysis, image: a.image + c.image }
            });
            writeln!(
                out,
                "  waiting (run again with --yes to do them): {} — at most {} analysis and {} image call(s)",
                turn.waiting.iter().map(Step::name).collect::<Vec<_>>().join(", "),
                calls.analysis,
                calls.image
            )?;
        }
        for l in &turn.closing {
            writeln!(out, "workshop: {l}")?;
        }
        let total = s.ledger.snapshot();
        writeln!(
            out,
            "ledger: message {}: {} planner call(s), {} analysis + {} image request(s); this conversation: {} request(s)",
            k + 1,
            turn.planner_calls,
            turn.spend.analysis,
            turn.spend.image,
            total.total()
        )?;
    }
    writeln!(out, "active card: {}", s.card().name)?;
    Ok(())
}

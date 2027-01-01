//! The SYNCHRONOUS executor: the workshop's turn loop run headlessly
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

use super::{english, keys, plan_with, BenchPhoto, Cancel, Cause, FillTarget, Format, Ledger, Outcome, PictureCache, Region, Reply, Spend, Start, Step, Transcript, View, Weight, TURN_MAX_PLANNER_CALLS};
use crate::advisor::AdvisorError;
use crate::config::Config;
use crate::pipeline::edit::EditTools;
use crate::pipeline::{GradeRequest, Guide};
use crate::rationale::Note;
use crate::recipe::EditRecipe;

#[path = "run_pair.rs"]
pub mod pair;
use pair::Again;

#[path = "each.rs"]
pub mod each;
#[path = "tools.rs"]
pub mod tools;
#[path = "cli.rs"]
mod cli;
pub use cli::{cli, Args};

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
    /// The two-photo steps' tools.
    pub pair: pair::PairTools<'a>,
    pub sink: &'a dyn crate::diag::Sink,
}

impl<'a> Tools<'a> {
    /// The production tools.
    pub fn production(cfg: &'a Config, sink: &'a dyn crate::diag::Sink) -> Self {
        Tools {
            frame: Box::new(move |src, r| jpeg(&frame_of(src, r, sink)?)),
            start: Box::new(|raw| crate::pipeline::fit_source(raw).map(|(_, r)| r)),
            edit: EditTools::production(cfg, sink),
            pair: pair::PairTools::production(cfg, sink),
            sink,
        }
    }
}

/// `recipe` rendered from `source` at the advisor's edge, a RAW or a baked
/// file alike (`render::render_any`, the AI edit's own render).
fn frame_of(source: &Path, recipe: &EditRecipe, sink: &dyn crate::diag::Sink) -> Result<image::DynamicImage> {
    let _permit = crate::decode::DecodePermit::acquire();
    crate::render::render_any(source, recipe, Some(crate::pipeline::ADVISOR_PREVIEW_EDGE), sink)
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
    /// The reply each step of `ran` came from, an index into `replies`.
    pub ran_reply: Vec<usize>,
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

impl Turn {
    /// The closing lines past the steps' own: `closing` opens with each run
    /// step's note and caveats, which the CLI has printed with the step.
    pub fn after_steps(&self) -> &[String] {
        let steps: usize = self.ran.iter().map(|(_, o)| 1 + o.caveats.len()).sum();
        &self.closing[steps.min(self.closing.len())..]
    }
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
    /// The steps the last message left waiting ([`super::typed_continue`]).
    held: Vec<Step>,
    /// The bench photos' pictures, made once per path.
    pictures: PictureCache,
    /// The photograph as it opened, for the planner, and the start it was
    /// drawn under.
    opened: Option<(EditRecipe, Vec<u8>)>,
    /// The turn's pictures for the planner (`pair::TurnPictures`).
    turn_pictures: pair::TurnPictures,
    /// The folder an `each` over the folder runs through (`--folder`).
    pub folder: Option<PathBuf>,
    /// Where `export` writes (`None`: the delivery folder) — an `each`'s
    /// photos write to the destination it resolved once.
    pub export_dir: Option<PathBuf>,
    /// The custom-modules switch ([`crate::custom`]; the CLI's `--modules`).
    pub modules: bool,
    /// Whether a `fit` may switch installed plug-ins on by itself (the CLI's
    /// `--plug-ins`; the window runs its own fit, by its own checkbox).
    pub plug_ins: bool,
    undo: Vec<(Vec<Card>, usize)>,
    redo: Vec<(Vec<Card>, usize)>,
}

/// What the planner is told of each bench photo: its label, kind and size.
fn bench_photos(photo: &Path, bench: &[PathBuf]) -> Vec<BenchPhoto> {
    std::iter::once(photo)
        .chain(bench.iter().map(PathBuf::as_path))
        .enumerate()
        .map(|(i, p)| BenchPhoto::of(super::bench_letter(i), p))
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

/// The Workshop changes the photographer's own develop, so a two-layer card is
/// worked on with its MANUAL layer in focus, whichever layer it was saved in
/// (owner's ruling 2026-12-21; the window's own rule is
/// `keep_the_manual_layer_in_focus`). The same develop in its other spelling:
/// the picture does not change, and a one-layer develop is left as it is.
fn turn_to_the_manual_layer(recipe: &mut EditRecipe) {
    if recipe.layer_focus() == crate::recipe::LayerFocus::Base {
        recipe.rotate_layers();
    }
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

    /// A session on `recipe`, the store not read. A two-layer develop comes in
    /// with its MANUAL layer in focus ([`turn_to_the_manual_layer`]).
    pub fn with(photo: &Path, bench: Vec<PathBuf>, mut recipe: EditRecipe) -> Self {
        turn_to_the_manual_layer(&mut recipe);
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
            held: Vec::new(),
            pictures: PictureCache::default(),
            opened: None,
            turn_pictures: pair::TurnPictures::default(),
            folder: None,
            export_dir: None,
            modules: false,
            plug_ins: false,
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

    /// One user message, the turn loop: the planner, the
    /// steps it asks for in order — DIRECT ones at once, CONFIRM ones (and
    /// everything after the first) only with `yes` or a typed continue
    /// ([`super::typed_continue`]) — and the planner again when a step
    /// fails, its reply could not be used, or a `measure` ended the reply,
    /// at most [`TURN_MAX_PLANNER_CALLS`] times. The closing line is the program's,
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
        let held = std::mem::take(&mut self.held);
        let mut again: Option<Again> = None;
        // Closing lines the transcript was told as they happened.
        let mut said_early: Vec<String> = Vec::new();
        self.turn_pictures.begin(&message);
        loop {
            if turn.planner_calls >= TURN_MAX_PLANNER_CALLS {
                if again.is_some() {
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
            let cause = match again.take() {
                _ if turn.planner_calls == 0 => Cause::New(&message),
                Some(Again::Measured) => Cause::Measured,
                _ => Cause::Failed,
            };
            let asked = self.ask_planner(cfg, tools, cause, cancel);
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
                    let line = english(&o.note);
                    self.transcript.said(&line);
                    said_early.push(line.clone());
                    turn.closing.push(line);
                    again = Some(Again::Failed);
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
            // The photos the reply names go in alone on the next call's pictures.
            self.turn_pictures.named(&reply.steps);
            let steps = reply.steps.clone();
            let confirmed = super::typed_continue(&held, &steps);
            turn.replies.push(reply);
            for (i, step) in steps.iter().enumerate() {
                if cancel.is_cancelled() {
                    turn.stopped = true;
                    break;
                }
                let o = match self.preflight(tools, step) {
                    Some(refused) => refused,
                    None if step.weight() == Weight::Confirm && !yes && i >= confirmed => {
                        turn.waiting = steps[i..].to_vec();
                        self.transcript.waiting(&turn.waiting);
                        break;
                    }
                    None => self.execute(cfg, tools, step),
                };
                turn.stopped = o.note.key == keys::STOPPED;
                self.transcript.outcome(step, &o);
                again = if o.ok { self.turn_pictures.after(step, &o) } else { Some(Again::Failed) };
                turn.ran.push((step.clone(), o));
                turn.ran_reply.push(turn.replies.len() - 1);
                if turn.stopped || again.is_some() {
                    // A run of measures runs whole and ends its reply: what
                    // came after its last is said, not run.
                    if matches!(again, Some(Again::Measured)) {
                        if matches!(steps.get(i + 1), Some(Step::Measure { .. })) {
                            continue;
                        }
                        self.transcript.dropped(&steps[i + 1..]);
                    }
                    break;
                }
            }
            if again.is_none() || turn.stopped {
                break;
            }
        }
        if turn.stopped {
            turn.closing.push(english(&note(keys::STOPPED, Vec::new())));
        }
        let mut lines: Vec<String> = turn.ran.iter().flat_map(|(_, o)| std::iter::once(&o.note).chain(&o.caveats).map(english)).collect();
        if !turn.waiting.is_empty() {
            let names: Vec<&str> = turn.waiting.iter().map(Step::name).collect();
            lines.push(english(&note(keys::WAITING, vec![("steps", names.join(", "))])));
        }
        lines.append(&mut turn.closing);
        turn.closing = lines;
        // The transcript already holds each step's note and caveats
        // (`outcome`), the waiting steps (`waiting`) and an unusable reply's
        // line, said when it came: only the rest is said, so the planner
        // reads every line once.
        let known = turn.closing.len() - turn.after_steps().len() + usize::from(!turn.waiting.is_empty());
        for l in &turn.closing[known..] {
            match said_early.iter().position(|e| e == l) {
                Some(i) => {
                    said_early.remove(i);
                }
                None => self.transcript.said(l),
            }
        }
        self.held = turn.waiting.clone();
        self.turn_pictures = pair::TurnPictures::default();
        turn
    }

    fn ask_planner(&mut self, cfg: &Config, tools: &Tools<'_>, cause: Cause<'_>, cancel: &Cancel) -> Result<Reply, AdvisorError> {
        let budgeted = self.planner_pictures(tools).map_err(|e| AdvisorError::Missing(format!("the picture for the planner ({e})")))?;
        let card = self.card();
        let cards: Vec<String> = self.cards.iter().map(|c| c.name.clone()).collect();
        let modules = self.planner_modules();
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
            modules: modules.as_deref(),
            unpictured: &budgeted.unpictured,
        };
        plan_with(cfg, &view, &self.transcript, cause, &budgeted.pictures, cancel)
    }

    /// Run one step; never panics, never fails the turn: what went wrong is
    /// the outcome. Every step finds the manual layer in focus, whatever the
    /// step before it left on the card (a `look` lands in the canvas card's
    /// spelling, an undo or a card switch in the one the card was in).
    pub fn execute(&mut self, cfg: &Config, tools: &Tools<'_>, step: &Step) -> Outcome {
        if crate::advisor::spend::cancelled() {
            return Outcome::failed(note(keys::STOPPED, Vec::new()));
        }
        turn_to_the_manual_layer(&mut self.cards[self.active].recipe);
        match self.execute_inner(cfg, tools, step) {
            Ok(o) => o,
            Err(e) if crate::advisor::spend::cancelled() || e.downcast_ref::<AdvisorError>().is_some_and(|a| matches!(a, AdvisorError::Cancelled)) => {
                Outcome::failed(note(keys::STOPPED, Vec::new()))
            }
            Err(e) => failed(crate::rationale::error_line(&e)),
        }
    }

    fn execute_inner(&mut self, cfg: &Config, tools: &Tools<'_>, step: &Step) -> Result<Outcome> {
        if let Some(why) = self.bench_refusal(step) {
            return Ok(refused(why));
        }
        let part = crate::pipeline::photo_base_part(&self.photo);
        let quality = cfg.openai_image_quality.clone();
        match step {
            Step::Adjust { direction, from, refine, refs } => {
                let src = self.source();
                let base = match from {
                    Start::Current => Some(self.card().recipe.clone()),
                    Start::Neutral => None,
                };
                let req = GradeRequest { guide: Guide::Direction, ..GradeRequest::default() };
                let (recipe, verdict, notes) = if refs.is_empty() {
                    crate::pipeline::produce_develop_with(&src, None, cfg, false, Some(direction), base.as_ref(), req, *refine, tools.sink, &tools.edit)?
                } else {
                    let named = match self.ref_photos(refs) {
                        Ok(photos) => super::refs::edit_references(&photos)?,
                        Err(why) => return Ok(refused(why)),
                    };
                    crate::pipeline::produce_develop_named_with(&src, None, cfg, Some(direction), base.as_ref(), req, *refine, &tools.edit, &named)?
                };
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
                let card = &self.card().recipe;
                let raw_card = crate::decode::is_raw(&self.source());
                let raw = card.layer_focus() != crate::recipe::LayerFocus::Manual && raw_card;
                let recipe = super::with_values(card, values, raw).context("the controls could not be set")?;
                let kept = super::kept_by_the_base(card, values, raw_card);
                self.remember();
                self.cards[self.active].recipe = recipe;
                let what = values.iter().map(|s| format!("{} to {}", s.control, s.value)).collect::<Vec<_>>().join(", ");
                let mut caveats = Vec::new();
                if !kept.is_empty() {
                    let controls = kept.iter().map(|k| k.control.as_str()).collect::<Vec<_>>().join(", ");
                    caveats.push(note(keys::SET_BASE_KEEPS, vec![("what", super::kept_words(&kept)), ("controls", controls)]));
                }
                Ok(Outcome::done(note(keys::SET, vec![("what", what)]), json!({"set": values.len()})).with_caveats(caveats))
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
            Step::Stack { kind, frames, tripod } => {
                let mut inputs = vec![self.photo.clone()];
                for f in frames {
                    match self.other_path(f) {
                        Ok(p) => inputs.push(p),
                        Err(why) => return Ok(refused(why)),
                    }
                }
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, crate::store::STACK_MASTER_TAG, "tif"))?;
                // A tripod's frames are registered already: no alignment.
                let opts = crate::stack::merge::MergeOptions { kind: kind.kind(), align: (!tripod).then_some(crate::stack::align::AlignParams::DEFAULT) };
                let done = crate::stack::stack_files(&inputs, &part, &opts, None, &out)?;
                let card = self.add_card("Stacked", EditRecipe::default(), Some(out.clone()), false);
                Ok(Outcome::done(
                    note(keys::STACKED, vec![("frames", inputs.len().to_string()), ("card", card.clone())]),
                    json!({"master": out, "travel": done.merged.travel, "uncovered": done.merged.uncovered, "headroom_ev": done.merged.headroom_ev}),
                )
                .with_card(card))
            }
            Step::Measure { .. } | Step::Composite { .. } => self.pair_step(tools, step),
            Step::Each { .. } | Step::Look {} => self.each_step(cfg, tools, step),
            Step::MakeTool { .. } | Step::Tool { .. } | Step::DropTool { .. } => self.tool_step(cfg, tools, step),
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
            Step::Fill { target, prompt, refs } => {
                let reference = match self.ref_photos(refs).and_then(|photos| super::refs::image_reference(cfg, photos)) {
                    Ok(r) => r,
                    Err(why) => return Ok(refused(why)),
                };
                let src = self.source();
                let words = prompt.as_deref().unwrap_or("");
                if *target == FillTarget::Found && words.trim().is_empty() {
                    return Ok(refused("a fill without a box needs words saying what to change"));
                }
                let mask = match target {
                    FillTarget::Found => None,
                    _ => match self.fill_mask(cfg, tools, &src, *target)? {
                        Some(m) => Some(m),
                        None => return Ok(refused("there is no box drawn on the canvas to fill")),
                    },
                };
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "retouch", "png"))?;
                let facts = crate::generative::reference::scope(reference, || -> Result<serde_json::Value> {
                    let Some(mask) = &mask else {
                        let job = crate::generative::AutoFillJob { prompt: words, quality: &quality, out: &out };
                        let report = crate::generative::auto_fill_onto(cfg, &src, || crate::render::master_pixels_for(&src, &part, Some(2048)), "preview", &job)?;
                        return Ok(json!({"layer": out, "coverage": report.coverage}));
                    };
                    crate::generative::retouch(cfg, &src, &part, mask, words, &quality, false, &out)?;
                    Ok(json!({"master": out}))
                })?;
                let card = self.add_card("Filled", EditRecipe::default(), Some(out), false);
                Ok(Outcome::done(note(keys::FILLED, vec![("card", card.clone())]), facts).with_card(card))
            }
            Step::Reimagine { prompt, refs } => {
                let reference = match self.ref_photos(refs).and_then(|photos| super::refs::image_reference(cfg, photos)) {
                    Ok(r) => r,
                    Err(why) => return Ok(refused(why)),
                };
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "reimagine", "png"))?;
                let report = crate::generative::reference::scope(reference, || crate::generative::reimagine(cfg, &self.source(), prompt, "high", &quality, false, &out))?;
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
                base.modules = self.card().recipe.modules.clone();
                let offered = if self.plug_ins { crate::custom::plug_ins() } else { Vec::new() };
                let (report, _) = crate::pipeline::run_fit(&crate::pipeline::FitRun {
                    plate: &plate,
                    target: &fitted,
                    base: &base,
                    options: crate::fit::FitOptions { strength: crate::recipe::GradeStrength::from_optional(None), provider: None },
                    offered: &offered,
                    zoned: None,
                    reread: Some(&self.photo),
                    sink: tools.sink,
                })?;
                let key = if report.recipe.fills_a_base_layer() { keys::FITTED } else { keys::FITTED_NOTHING };
                let card = self.add_card("Fitted", report.recipe, None, false);
                Ok(Outcome::done(note(key, vec![("card", card.clone())]), json!({"err_before": report.err_before, "err_after": report.err_after})).with_card(card))
            }
            Step::Export { format, long_edge, quality } => {
                let format = format.unwrap_or(Format::Jpeg);
                let out = crate::pipeline::claim_numbered(&self.deliverable(format.ext()))?;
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

    /// The reference photos `refs` names, each with its file and the develop
    /// the store holds for it (the session holds none unsaved for a bench
    /// photo); a label not on the bench, or the photograph itself, refused.
    fn ref_photos(&self, refs: &[String]) -> Result<Vec<super::refs::RefPhoto>, String> {
        refs.iter().map(|l| self.other_path(l).map(|path| super::refs::RefPhoto { label: l.trim().to_uppercase(), path, held: None })).collect()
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

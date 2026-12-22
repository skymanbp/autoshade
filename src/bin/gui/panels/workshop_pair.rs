//! The Workshop's TWO-PHOTO steps in the window: `measure` and
//! `composite` run on a
//! worker through the library's [`PairTools`], the planner's captioned
//! pictures (the canvas, the photo as opened, each other bench photo, a
//! measure's map), the map as a picture in the chat that opens large over
//! the canvas, the stack's pre-flight, the typed "continue", the bench
//! letters that stay put for the life of a conversation, and the user's box
//! carried into the master frame the pair blocks read.
//!
//! The driver (`workshop_run.rs`) decides when a step runs; the step files
//! say how. This file holds the two-photo half of both, so the driver files
//! only delegate to it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::panels::workshop::{Line, PlanAnswer, WorkshopView};
use crate::panels::workshop_run::Planned;
use crate::panels::workshop_picture::ChatPicture;
use crate::panels::workshop_steps::{note_text, Await, Started};
use crate::*;
use autoshade::advisor::AdvisorError;
use autoshade::pair::{AlignReport, CheckReport, CompositeReport, Params, Rect, Refusal};
use autoshade::rationale::Note;
use autoshade::workshop::run::pair::{composite_caveats, measure_caveats, CompositeJob, MeasureJob, PairTools, TurnPictures};
use autoshade::workshop::{self as ws, keys, Cancel, Ledger, Outcome, PictureCache, Step, Transcript};

pub(crate) use crate::panels::workshop_pair_words::{fits_words, pair_note_text, pair_step_words, refusal_words};

/// Makes the two-photo tools a worker runs with (the test seam's fakes).
pub(crate) type PairMaker = Arc<dyn Fn() -> PairTools<'static> + Send + Sync>;

/// What the driver keeps for the two-photo steps across a conversation.
#[derive(Default)]
pub(crate) struct PairState {
    /// The bench photos' pictures for the planner, made once per path.
    pictures: Arc<Mutex<PictureCache>>,
    /// The plan a typed message may confirm: the turn that message started
    /// and the steps that waited ([`ws::typed_continue`]).
    typed: Option<(u64, Vec<Step>)>,
    /// How many leading steps of the queue count as confirmed.
    lead: usize,
    /// Stacks the planner's worker found cannot be stacked, with why.
    refused: Vec<(Step, Refusal)>,
    /// The turn's share of the planner's pictures: the photos it names and
    /// one map per photo it measured ([`TurnPictures`]).
    turn: TurnPictures,
    /// The picture of each map of the turn, by the measured photo's letter,
    /// for its chat line.
    map_images: Vec<(String, Arc<egui::ColorImage>)>,
    /// Each composite card a step made: its id, and the id and index of the
    /// card it came from — what an undo on it goes back to.
    composites: Vec<(String, String, usize)>,
    /// The frame's context, for the large picture over the canvas.
    pub(crate) ctx: Option<egui::Context>,
    pictures_made: u64,
    /// Test seam: the two-photo tools the workers use, not the production set.
    #[cfg(test)]
    pub(crate) tools: Option<PairMaker>,
}

/// Why the planner is called: the user's message, a failure, or a run of
/// measures (their maps are the turn's, [`TurnPictures`]).
pub(crate) enum Ask {
    New(String),
    Failed,
    Measured,
}

// ── bench letters ──

/// Each bench photo's letter position under [`ws::bench_letter`]: the one it
/// was given when the conversation first used it, or for a photo not given
/// one yet the next free position, in bench order. A removed photo keeps
/// its position, so no other photo ever takes its letter.
pub(crate) fn slots(view: &WorkshopView) -> Vec<usize> {
    let mut next = view.letters.iter().map(|(_, s)| s + 1).max().unwrap_or(0);
    view.bench
        .iter()
        .map(|b| match view.letters.iter().find(|(p, _)| *p == b.path) {
            Some((_, s)) => *s,
            None => {
                next += 1;
                next - 1
            }
        })
        .collect()
}

/// The letter of bench photo `i`.
pub(crate) fn letter(view: &WorkshopView, i: usize) -> String {
    ws::bench_letter(slots(view).get(i).copied().unwrap_or(i))
}

/// Give every bench photo without a letter the one it shows now: from here
/// on the conversation names it by that letter.
pub(crate) fn fix_letters(view: &mut WorkshopView) {
    for (i, s) in slots(view).into_iter().enumerate() {
        let path = view.bench[i].path.clone();
        if !view.letters.iter().any(|(p, _)| *p == path) {
            view.letters.push((path, s));
        }
    }
}

/// The bench photo `label` names ([`ws::bench_index`]), if it is on the bench.
pub(crate) fn bench_at(view: &WorkshopView, label: &str) -> Option<usize> {
    let slot = ws::bench_index(label)?;
    slots(view).iter().position(|s| *s == slot)
}

pub(crate) fn upper(label: &str) -> String {
    label.trim().to_uppercase().chars().take(64).collect()
}

/// A failed or refused step from a pair block's no: the note's `why` is the
/// refusal's English (what the planner reads), `shown` the user's words.
fn refusal_outcome(lang: Lang, key: &'static str, r: &Refusal) -> Outcome {
    Outcome::failed(Note::new(key, vec![("why", r.why()), ("shown", refusal_words(lang, r))]))
}

/// A two-photo worker's error as its step's outcome: a block's [`Refusal`]
/// in words, anything else as the error's own line.
fn pair_failed(lang: Lang, e: &anyhow::Error) -> Outcome {
    match e.downcast_ref::<Refusal>() {
        Some(r) => refusal_outcome(lang, keys::FAILED, r),
        None => Outcome::failed(Note::new(keys::FAILED, vec![("why", autoshade::rationale::error_line(e))])),
    }
}

// ── the planner's call ──

/// The planner's first two pictures, at the advisor's edge: the canvas's
/// rendition, and the photograph as it opened (the Before pane) — the
/// second only beside the first.
fn planner_frames(base: Option<&image::DynamicImage>, source: Option<&image::DynamicImage>, recipe: &EditRecipe, start: &EditRecipe) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let edge = autoshade::pipeline::ADVISOR_PREVIEW_EDGE;
    let small = |img: &image::DynamicImage| {
        if img.width().max(img.height()) > edge { autoshade::render::thumbnail(img, edge, edge) } else { img.clone() }
    };
    let canvas = base.and_then(|b| jpeg(&autoshade::render::develop_preview(&small(b), recipe)));
    let opened = canvas.as_ref().and(source).and_then(|s| jpeg(&autoshade::render::develop_preview(&small(s), start)));
    (canvas, opened)
}

fn jpeg(img: &image::DynamicImage) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    img.to_rgb8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg).ok().map(|_| out)
}

/// The production two-photo tools, or the test seam's.
fn tools_for<'a>(maker: &Option<PairMaker>, cfg: &'a autoshade::config::Config) -> PairTools<'a> {
    match maker {
        Some(make) => make(),
        None => PairTools::production(cfg, autoshade::diag::stderr()),
    }
}

/// Everything one planner call reads, captured on the UI thread and moved
/// into its worker.
pub(crate) struct PlanJob {
    ask: Ask,
    ledger: Ledger,
    transcript: Transcript,
    known: Vec<(PathBuf, ws::BenchPhoto)>,
    language: &'static str,
    card: String,
    cards: Vec<String>,
    recipe: EditRecipe,
    start: EditRecipe,
    /// Every bench photo's letter and file, and the canvas photo's letter.
    bench: Vec<(String, PathBuf)>,
    canvas: String,
    region: Option<ws::Region>,
    undo: usize,
    redo: usize,
    base: Option<Arc<image::DynamicImage>>,
    source: Option<Arc<image::DynamicImage>>,
    pictures: Arc<Mutex<PictureCache>>,
    /// The turn's named photos and maps.
    turn: TurnPictures,
    maker: Option<PairMaker>,
    /// What a stack's pre-flight reads: the canvas card's pixels and base.
    a: Option<PathBuf>,
    part: autoshade::render::BasePart,
    /// The saved modules for the planner while the switch is on.
    modules: Option<Vec<String>>,
}

impl PlanJob {
    /// The call, on its worker: the pictures with their captions, the
    /// planner, and for each stack in the reply the check that its frames
    /// can be stacked with the canvas photo.
    pub(crate) fn run(self, cfg: autoshade::config::Config, cancel: &Cancel) -> Planned {
        let job = self;
        job.ledger.clone().scope(|| {
            let info: Vec<ws::BenchPhoto> = job
                .bench
                .iter()
                .map(|(label, path)| match job.known.iter().find(|(p, _)| p == path) {
                    Some((_, b)) => ws::BenchPhoto { label: label.clone(), ..b.clone() },
                    None => ws::BenchPhoto::of(label.clone(), path),
                })
                .collect();
            let tools = tools_for(&job.maker, &cfg);
            let (canvas, opened) = planner_frames(job.base.as_deref(), job.source.as_deref(), &job.recipe, &job.start);
            // The library's one budget, the CLI session's too; a photo whose
            // picture cannot be made goes in without it, the bench line still
            // names it.
            let others: Vec<(String, PathBuf)> = job.bench.iter().filter(|(l, _)| *l != job.canvas).cloned().collect();
            let cache = |p: &std::path::Path| job.pictures.lock().map_err(|_| anyhow::anyhow!("the picture cache")).and_then(|mut c| c.get(p, |p| (tools.picture)(p)));
            let pictures = job.turn.pictures(canvas, opened, &others, cache);
            let cause = match &job.ask {
                Ask::New(text) => ws::Cause::New(text),
                Ask::Failed => ws::Cause::Failed,
                Ask::Measured => ws::Cause::Measured,
            };
            let view = ws::View {
                language: job.language,
                card: &job.card,
                recipe: &job.recipe,
                cards: &job.cards,
                bench: &info,
                canvas: &job.canvas,
                region: job.region,
                undo: job.undo,
                redo: job.redo,
                modules: job.modules.as_deref(), unpictured: &pictures.unpictured,
            };
            let reply = ws::plan_with(&cfg, &view, &job.transcript, cause, &pictures.pictures, cancel);
            let mut refused = Vec::new();
            if let (Ok(r), Some(a)) = (&reply, &job.a) {
                for step in r.steps.iter().filter(|s| matches!(s, Step::Stack { .. })) {
                    let Step::Stack { frames, .. } = step else { continue };
                    let paths = frames.iter().filter_map(|f| job.bench.iter().find(|(l, _)| *l == upper(f)).map(|(_, p)| p));
                    if let Some(why) = paths.filter(|_| !cancel.is_cancelled()).find_map(|b| (tools.stack_check)(a, b, &job.part).err()) {
                        refused.push((step.clone(), why));
                    }
                }
            }
            Planned { reply, bench: job.bench.into_iter().map(|(_, p)| p).zip(info).collect(), pair: refused }
        })
    }
}

impl AutoShadeApp {
    /// The two-photo tools' maker the workers use: the test seam's, or none
    /// (the production set).
    fn ws_pair_maker(&self) -> Option<PairMaker> {
        #[cfg(test)]
        {
            self.workshop_run.pair.tools.clone()
        }
        #[cfg(not(test))]
        None
    }

    /// One planner call's inputs, read now. The bench letters are given here
    /// (`fix_letters`): from this call on, the conversation names them.
    pub(crate) fn ws_plan_job(&mut self, ask: Ask, known: Vec<(PathBuf, ws::BenchPhoto)>) -> PlanJob {
        fix_letters(&mut self.workshop.view);
        let view = &self.workshop.view;
        let cards = self.ws_card_names();
        PlanJob {
            ask,
            ledger: self.workshop_run.ledger_handle(),
            transcript: self.workshop_run.transcript_copy(),
            known,
            language: if self.lang == Lang::Zh { "Simplified Chinese" } else { "English" },
            card: cards.get(self.active).cloned().unwrap_or_default(),
            cards,
            recipe: self.recipe.clone(),
            start: self.recipe.start_only(),
            bench: view.bench.iter().enumerate().map(|(i, p)| (letter(view, i), p.path.clone())).collect(),
            canvas: view.active.map_or_else(|| ws::bench_letter(0), |i| letter(view, i)),
            region: self.ws_told_box(),
            undo: self.history_steps(true),
            redo: self.history_steps(false),
            base: self.base_preview.clone(),
            source: self.source_preview.clone(),
            pictures: self.workshop_run.pair.pictures.clone(),
            turn: self.workshop_run.pair.turn.clone(),
            maker: self.ws_pair_maker(),
            a: self.active_source_path(),
            part: autoshade::render::BasePart::of(&self.recipe),
            modules: self.ws_planner_modules(),
        }
    }

    /// A planner answer of turn `id` landed: the typed "continue" is
    /// settled against it — the waiting plan card is answered, and as many
    /// leading steps as [`ws::typed_continue`] allows count as confirmed —
    /// and the stacks its worker refused are kept for their turn.
    pub(crate) fn ws_pair_planned(&mut self, id: u64, reply: &Result<ws::Reply, AdvisorError>, refused: Vec<(Step, Refusal)>) {
        let pair = &mut self.workshop_run.pair;
        pair.refused = refused;
        pair.lead = 0;
        if let Some((turn, held)) = pair.typed.take() {
            if turn != id {
                return;
            }
            let n = reply.as_ref().map_or(0, |r| ws::typed_continue(&held, &r.steps));
            pair.lead = n;
            if let Some(p) = self.workshop.view.open_plan_mut() {
                p.answer = Some(if n > 0 { PlanAnswer::Continued } else { PlanAnswer::Cancelled });
            }
        }
    }

    /// A new message while a plan waits: its steps are kept for the typed
    /// "continue" of turn `turn` (the card is answered when the planner's
    /// answer lands).
    pub(crate) fn ws_pair_keep_held(&mut self, turn: u64, held: Vec<Step>) {
        self.workshop_run.pair.typed = (!held.is_empty()).then_some((turn, held));
    }

    /// A message that could not start leaves no plan waiting.
    pub(crate) fn ws_pair_drop_held(&mut self) {
        if self.workshop_run.pair.typed.take().is_some()
            && let Some(p) = self.workshop.view.open_plan_mut()
        {
            p.answer = Some(PlanAnswer::Cancelled);
        }
    }

    /// Before step `step` runs or is held: whether it is one of the leading
    /// steps a typed "continue" confirmed, and the outcome that refuses it
    /// against the bench, the box, or the stack's pre-flight.
    pub(crate) fn ws_pair_before(&mut self, step: &Step) -> (bool, Option<Outcome>) {
        let lang = self.lang;
        let pair = &mut self.workshop_run.pair;
        let lead = pair.lead > 0;
        pair.lead = pair.lead.saturating_sub(1);
        let view = &self.workshop.view;
        let labels: Vec<String> = (0..view.bench.len()).map(|i| letter(view, i)).collect();
        let canvas = view.active.map(|i| letter(view, i)).unwrap_or_default();
        let mut refused = step.bench_refusal(&labels, &canvas, self.region.is_some());
        if refused.is_none()
            && let Some(at) = pair.refused.iter().position(|(s, _)| s == step)
        {
            refused = Some(pair.refused.remove(at).1);
        }
        (lead, refused.map(|r| refusal_outcome(lang, keys::REFUSED, &r)))
    }

    /// The user's box in the frame the pair blocks read it in — A's master
    /// frame — from the turned plate the drag keeps it on (`ws_paint_box`),
    /// through the library's one conversion.
    pub(crate) fn ws_master_box(&self) -> Option<Rect> {
        let [left, top, right, bottom] = self.region?;
        Some(autoshade::pair::regions::plate_box_to_master(Rect { left, top, right, bottom }, self.recipe.quarter_turns))
    }

    /// Start a `measure` or a `composite` on a worker, under the turn's
    /// model scope and the status bar's cancel. A composite claims its new
    /// master first, as a stack does, and never writes over a file.
    pub(crate) fn ws_pair_start(&mut self, step: &Step) -> Started {
        let lang = self.lang;
        let refuse = |r: Refusal| Started::Now(refusal_outcome(lang, keys::REFUSED, &r));
        let (other, composite) = match step {
            Step::Measure { other, .. } => (other, false),
            Step::Composite { other, .. } => (other, true),
            _ => return Started::Now(Outcome::failed(Note::new(keys::FAILED, vec![("why", "the step is not a two-photo step".into())]))),
        };
        let view = &self.workshop.view;
        let (who, canvas) = (upper(other), view.active.map_or_else(|| ws::bench_letter(0), |i| letter(view, i)));
        let Some(b) = bench_at(view, &who).map(|i| view.bench[i].path.clone()) else { return refuse(Refusal::OtherNotOnBench { other: who }) };
        let mut fills = Vec::new();
        if let Step::Composite { fill, .. } = step {
            for f in fill {
                match bench_at(view, &upper(f)) {
                    Some(i) => fills.push(view.bench[i].path.clone()),
                    None => return refuse(Refusal::OtherNotOnBench { other: upper(f) }),
                }
            }
        }
        let Some(a) = self.active_source_path() else { return refuse(Refusal::Unreadable { photo: canvas, why: "no photo is open".into() }) };
        // The R27 gate a stack takes: the master lands in the un-turned frame.
        if composite && self.refuse_pixel_work_on_a_turned_photo() {
            let why = tr(Lang::En, "this photo is turned, and pixel repairs still work on the un-turned frame — turn it back to 0 first");
            return Started::Now(Outcome::failed(Note::new(keys::REFUSED, vec![("why", why.into()), ("shown", self.status.clone())])));
        }
        let out = if composite {
            match unique_out(&a, autoshade::store::STACK_MASTER_TAG) {
                Some(o) => Some(o),
                None => return Started::Now(Outcome::failed(Note::new(keys::FAILED, vec![("why", tr(lang, "over 999 retouch masters for this photo — clean up the masters folder first").into())]))),
            }
        } else {
            None
        };
        let job = PairJob {
            step: step.clone(),
            who,
            canvas,
            a_source: self.src_path.clone().unwrap_or_else(|| a.clone()),
            a,
            b,
            fills,
            part: autoshade::render::BasePart::of(&self.recipe),
            region: self.ws_master_box(),
            turns: self.recipe.quarter_turns % 4,
            edge: self.canvas_edge(),
            out: out.clone(),
            maker: self.ws_pair_maker(),
        };
        let cfg = self.worker_config();
        self.busy = true;
        self.status = pair_step_words(lang, step);
        let (epoch, flag) = self.arm_cancel();
        let scope = self.model_scope(Some(&flag));
        let (step_panic, who_panic, canvas_panic) = (job.step.clone(), job.who.clone(), job.canvas.clone());
        self.spawn_worker(
            move || {
                let _mem = crate::budget::heavy_permit(crate::budget::estimate_mb(Some(&job.a)).saturating_mul(2));
                let done = scope.run(|| job.run(cfg()));
                Msg::WorkshopPair(epoch, Box::new(done))
            },
            move |e| {
                if let Some(o) = &out {
                    release_empty_claim(o);
                }
                Msg::WorkshopPair(epoch, Box::new(PairDone { step: step_panic, who: who_panic, canvas: canvas_panic, got: Err(e) }))
            },
        );
        Started::Awaiting(Await::Pair(epoch))
    }

    /// The composite cards' name: "Composite n", numbered past every card
    /// already named so in either language.
    fn ws_composite_name(&self) -> String {
        let stem = |l: Lang| tr(l, "Composite {n}").replace("{n}", "");
        let taken = self.variants.iter().filter(|v| v.name.as_deref().is_some_and(|n| [Lang::En, Lang::Zh].iter().any(|l| n.starts_with(stem(*l).trim_end())))).count();
        trf(self.lang, "Composite {n}", &[("n", &(taken + 1).to_string())])
    }

    /// A two-photo worker landed (`Msg::WorkshopPair`). A stopped step's
    /// late result is discarded by its cancel epoch — a composite's master
    /// with it, as a stack's is. A composite lands as a ▦ card carrying the
    /// live develop, and the canvas switches to it.
    pub(crate) fn on_workshop_pair(&mut self, ctx: &egui::Context, epoch: u64, done: PairDone) {
        let lang = self.lang;
        if epoch != self.gen_epoch {
            match &done.got {
                Ok(Got::Composited { out, .. }) => {
                    let _ = std::fs::remove_file(out);
                }
                Ok(Got::Module(m)) => {
                    if let Some((out, _)) = &m.master {
                        let _ = std::fs::remove_file(out);
                    }
                }
                // A stopped `each`: the photos it finished keep their new
                // develop, and the program says how many.
                Ok(Got::Each(r)) => {
                    self.batch_progress = None;
                    for n in std::iter::once(r.note()).chain(r.caveats()) {
                        self.workshop.view.lines.push(Line::Workshop { text: note_text(lang, &n), refine: false });
                    }
                }
                _ => {}
            }
            return;
        }
        self.gen_cancel = None;
        self.busy = false;
        let awaited = self.workshop_awaits(Await::Pair(epoch));
        let o = match done.got {
            Err(e) => pair_failed(lang, &e),
            Ok(Got::Each(r)) => {
                self.batch_progress = None;
                r.outcome()
            }
            Ok(Got::Module(m)) => self.ws_module_landed(ctx, *m),
            Ok(Got::Measured { align, check, map }) => {
                let fits = |l: Lang| fits_words(l, &align);
                let args = vec![("other", done.who.clone()), ("regions", fits(Lang::En)), ("ev", format!("{:.1}", check.ev)), ("shown", fits(lang))];
                let caveats = measure_caveats(&done.who, &align, &check);
                let jpeg = map.as_ref().map(|(j, _)| j.clone());
                let pair = &mut self.workshop_run.pair;
                pair.turn.measured(&done.canvas, &done.who, jpeg.clone());
                pair.map_images.retain(|(l, _)| *l != done.who);
                pair.map_images.extend(map.map(|(_, img)| (done.who.clone(), img)));
                Outcome::done(Note::new(keys::PAIR_MEASURED, args), align.facts(&done.who, &check)).with_caveats(caveats).ending_reply(jpeg)
            }
            Ok(Got::Composited { out, img, report }) => {
                let Step::Composite { area, ref fill, .. } = done.step else { unreachable!("a composite's landing") };
                let name = self.ws_composite_name();
                let source = (self.variants.get(self.active).map(|v| v.id.clone()).unwrap_or_default(), self.active);
                self.push_variant(
                    Variant {
                        kind: VariantKind::Stacked,
                        id: new_variant_id(),
                        name: Some(name.clone()),
                        recipe: self.recipe.clone(),
                        base: Some(Arc::new(img)),
                        origin: Some(out),
                        thumb: None,
                    },
                    ctx,
                );
                if let Some(v) = self.variants.get(self.active) {
                    self.workshop_run.pair.composites.push((v.id.clone(), source.0, source.1));
                }
                let r = &report;
                // Rounded in f64, so the facts print as short decimals.
                let round = |v: f32, k: f64| (f64::from(v) * k).round() / k;
                let facts = serde_json::json!({
                    "other": done.who, "area": area, "replaced": round(r.replaced_share, 100.0), "seam_de": round(r.seam_de, 10.0),
                    "grain": r.grain.as_ref().map(|g| [round(g.ratio_before, 100.0), round(g.ratio_after, 100.0)]), "haze_removed": r.haze.as_ref().map(|h| round(h.removed, 1000.0)), "caveats": r.caveats,
                });
                let share = format!("{:.0}", r.replaced_share * 100.0);
                let said = Note::new(keys::COMPOSITED, vec![("other", done.who.clone()), ("area", area.name().to_string()), ("card", name.clone()), ("share", share)]);
                // A fill photo left out says its refusal in the window's
                // language beside the English the planner reads.
                let mut left = r.fills_refused.iter();
                let caveats = composite_caveats(&done.who, fill, r)
                    .into_iter()
                    .map(|mut n| {
                        if n.key == keys::PAIR_FILL_LEFT_OUT
                            && let Some(f) = left.next()
                        {
                            n.args.push(("shown_why", refusal_words(lang, &f.refusal)));
                        }
                        n
                    })
                    .collect();
                Outcome::done(said, facts).with_card(name).with_caveats(caveats)
            }
        };
        self.status = note_text(lang, &o.note);
        if awaited {
            self.workshop_landed_outcome(o);
        }
    }

    /// A measure ran (its outcome `o` is in the transcript): its numbers and
    /// the program's own lines in the chat, then its map. A run of measures
    /// runs whole: when the next step is a measure too, `true` — the queue
    /// goes on. After the run's last, the steps after it are dropped (said
    /// once) and the planner is asked again with every map of the turn —
    /// within the turn's cap — and `false`.
    pub(crate) fn ws_pair_measured(&mut self, o: &Outcome) -> bool {
        let lang = self.lang;
        let text = std::iter::once(&o.note).chain(&o.caveats).map(|n| note_text(lang, n)).collect::<Vec<_>>().join("\n");
        self.workshop.view.lines.push(Line::Workshop { text, refine: false });
        let other = o.note.args.iter().find(|(k, _)| *k == "other").map_or(String::new(), |(_, v)| v.clone());
        let image = self.workshop_run.pair.map_images.iter().find(|(l, _)| *l == other).map(|(_, i)| i.clone());
        if let Some(image) = &image {
            let other = other.as_str();
            let caption = trf(
                lang,
                "Where photo {other} and this one disagree: red is seen from another viewpoint, yellow is lit differently, blue is different content, pale grey has too little detail to compare, violet lies outside photo {other}.",
                &[("other", other)],
            );
            let pair = &mut self.workshop_run.pair;
            pair.pictures_made += 1;
            self.workshop.view.lines.push(Line::Picture(ChatPicture { id: pair.pictures_made, image: image.clone(), caption }));
        }
        if self.workshop_run.next_is_measure() {
            return true;
        }
        let dropped = self.workshop_run.take_queue();
        if !dropped.is_empty() {
            self.workshop_run.transcript_dropped(&dropped);
            self.workshop.view.lines.push(Line::Workshop {
                text: tr(lang, "I measured first, so the rest of that plan did not run; I am working it out again with what I found.").into(),
                refine: false,
            });
        }
        self.ws_replan(Ask::Measured);
        false
    }

    /// A turn starts: its named photos are those `text` names (none for a
    /// Refine click), and it has no maps yet.
    pub(crate) fn ws_pair_begin_turn(&mut self, text: &str) {
        let pair = &mut self.workshop_run.pair;
        pair.turn.begin(text);
        pair.map_images.clear();
    }

    /// The photos a planner reply's `steps` name join the turn's.
    pub(crate) fn ws_pair_named(&mut self, steps: &[Step]) {
        self.workshop_run.pair.turn.named(steps);
    }

    /// The undo of a composite card with nothing left to undo on it: back to
    /// the card it came from (the composite card stays). Whether
    /// it went back.
    pub(crate) fn ws_undo_composite(&mut self, ctx: &egui::Context) -> bool {
        let Some(cur) = self.variants.get(self.active).map(|v| v.id.clone()).filter(|id| !id.is_empty()) else { return false };
        let Some((_, id, at)) = self.workshop_run.pair.composites.iter().rev().find(|(c, _, _)| *c == cur).cloned() else { return false };
        let Some(i) = self.variants.iter().position(|v| !id.is_empty() && v.id == id).or((at < self.variants.len()).then_some(at)) else { return false };
        self.switch_variant(i, ctx);
        self.active == i
    }

    /// A new conversation: the letters are given afresh, and nothing waits.
    pub(crate) fn ws_pair_new_conversation(&mut self) {
        let pair = &mut self.workshop_run.pair;
        pair.typed = None;
        pair.lead = 0;
        pair.refused.clear();
        pair.turn = TurnPictures::default();
        pair.map_images.clear();
        self.workshop.view.letters.clear();
        self.workshop.view.shown = None;
    }
}

// ── the two-photo worker ──

/// What a two-photo worker came to.
pub(crate) enum Got {
    /// A measure: its reports, and its map turned as the canvas shows the
    /// photo — the JPEG and its pixels.
    Measured { align: Box<AlignReport>, check: CheckReport, map: Option<(Vec<u8>, Arc<egui::ColorImage>)> },
    /// A composite: its new master, the picture the canvas shows, its report.
    Composited { out: PathBuf, img: image::DynamicImage, report: Box<CompositeReport> },
    /// An `each` (`workshop_each.rs`): what it came to.
    Each(Box<autoshade::workshop::run::each::EachReport>),
    /// A module made or run (`workshop_modules.rs`).
    Module(Box<crate::panels::workshop_modules::ModuleGot>),
}

/// A two-photo worker's message: the step, the other photo's letter, the
/// canvas photo's letter, and what it came to.
pub(crate) struct PairDone {
    step: Step,
    who: String,
    canvas: String,
    got: anyhow::Result<Got>,
}

impl PairDone {
    /// An `each`'s landing.
    pub(crate) fn each(step: Step, report: autoshade::workshop::run::each::EachReport) -> Self {
        PairDone { step, who: String::new(), canvas: String::new(), got: Ok(Got::Each(Box::new(report))) }
    }

    /// A worker that panicked.
    pub(crate) fn failed(step: Step, e: anyhow::Error) -> Self {
        PairDone { step, who: String::new(), canvas: String::new(), got: Err(e) }
    }

    /// A module step's landing.
    pub(crate) fn module(step: Step, got: anyhow::Result<crate::panels::workshop_modules::ModuleGot>) -> Self {
        PairDone { step, who: String::new(), canvas: String::new(), got: got.map(|g| Got::Module(Box::new(g))) }
    }
}

impl PairState {
    /// The id of the next picture the chat shows.
    pub(crate) fn next_picture(&mut self) -> u64 {
        self.pictures_made += 1;
        self.pictures_made
    }
}

/// One two-photo step's inputs, moved into its worker.
struct PairJob {
    step: Step,
    who: String,
    canvas: String,
    a: PathBuf,
    /// The photo A's pixels were made from (the open photo): its metadata
    /// gives the lens and the full size a card's master does not carry.
    a_source: PathBuf,
    b: PathBuf,
    /// The fill photos, in the step's order.
    fills: Vec<PathBuf>,
    part: autoshade::render::BasePart,
    /// The user's box on A's master frame.
    region: Option<Rect>,
    /// The photographer's quarter turns: the map is turned by them to stand
    /// as the canvas shows the photo.
    turns: u8,
    edge: u32,
    out: Option<PathBuf>,
    maker: Option<PairMaker>,
}

impl PairJob {
    fn run(self, cfg: autoshade::config::Config) -> PairDone {
        let got = self.work(&cfg);
        if got.is_err()
            && let Some(o) = &self.out
        {
            release_empty_claim(o);
        }
        PairDone { step: self.step, who: self.who, canvas: self.canvas, got }
    }

    fn work(&self, cfg: &autoshade::config::Config) -> anyhow::Result<Got> {
        let tools = tools_for(&self.maker, cfg);
        let (a, a_source, b, part) = (self.a.as_path(), self.a_source.as_path(), self.b.as_path(), &self.part);
        match (&self.step, &self.out) {
            (Step::Measure { areas, .. }, _) => {
                let m = (tools.measure)(&MeasureJob { a, a_source, b, part, areas, region: self.region })?;
                let map = m.map.and_then(|j| turned_map(&j, self.turns));
                Ok(Got::Measured { align: Box::new(m.align), check: m.check, map })
            }
            (Step::Composite { area, light, grain, dehaze, .. }, Some(out)) => {
                let params = Params { areas: vec![*area], area: *area, light: *light, grain: *grain, dehaze: *dehaze, ..Params::default() };
                let done = (tools.composite)(&CompositeJob { a, a_source, b, fills: &self.fills, part, params: &params, region: self.region })?;
                if let Err(e) = autoshade::pipeline::save_master(out, done.picture, done.baked.as_ref()) {
                    let _ = std::fs::remove_file(out);
                    return Err(e);
                }
                // baked-by-construction: the PNG master this composite has just written (`unique_out`), never a camera RAW.
                let img = autoshade::render::thumbnail(&autoshade::decode::load_image(out)?, self.edge, self.edge);
                Ok(Got::Composited { out: out.clone(), img, report: Box::new(done.report) })
            }
            _ => anyhow::bail!("the step is not a two-photo step"),
        }
    }
}

/// A measure's map turned by `turns` quarter turns: the JPEG for the
/// planner and the pixels for the chat.
fn turned_map(j: &[u8], turns: u8) -> Option<(Vec<u8>, Arc<egui::ColorImage>)> {
    let img = autoshade::render::turn_image(image::load_from_memory(j).ok()?, turns);
    let rgba = img.to_rgba8();
    let pixels = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
    let out = if turns == 0 { j.to_vec() } else { jpeg(&img)? };
    Some((out, Arc::new(pixels)))
}

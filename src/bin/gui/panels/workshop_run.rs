//! The Workshop's DRIVER: it
//! connects the chat (`workshop.rs`, a view over plain data) to the library's
//! planner (`autoshade::workshop::plan`) and runs the planner's steps through
//! the app's own actions (`workshop_steps.rs`).
//!
//! One user message is one TURN: the planner is asked on a worker (under the
//! turn's [`Cancel`] and the conversation's [`Ledger`]); its words are shown;
//! its steps run IN ORDER — the DIRECT ones before the first CONFIRM one at
//! once, and from the first CONFIRM one on only after the user's yes on ONE
//! plan card. A step's worker reports through the app's own landing (the
//! analysis, retouch, fit and export messages), which finishes the step and
//! advances the queue. A failed step, or a reply the parser refuses, asks
//! the planner again with an empty message, at most
//! [`ws::TURN_MAX_PLANNER_CALLS`] times. The closing line is the PROGRAM's,
//! from the outcomes' notes.
//!
//! STOP raises the turn's cancel (the planner's call and every model call a
//! step's worker makes watch it; a running `claude` child is killed), frees
//! the app through the status bar's own ✕ when a step's worker is armed,
//! drops the queue and the plan, and says so. A late result of a stopped turn
//! is discarded by its turn id.

use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;

use crate::panels::workshop::{Activity, Line, PlanAnswer, PlanCard, StepState};
use crate::panels::workshop_pair::{Ask, PairState};
use crate::panels::workshop_steps::{note_text, step_words, Await, Landed, Started};
use crate::*;
use autoshade::advisor::AdvisorError;
use autoshade::rationale::Note;
use autoshade::workshop::{self as ws, keys, Cancel, Ledger, Outcome, Reply, Start, Step, Transcript, Weight};

/// What the planner's worker hands back: the reply, and what it read of the
/// bench photos (their kind and size), kept so the next call need not read
/// them again.
pub(crate) struct Planned {
    pub(crate) reply: Result<Reply, AdvisorError>,
    pub(crate) bench: Vec<(PathBuf, ws::BenchPhoto)>,
    /// The stacks of the reply whose frames cannot be stacked, with why.
    pub(crate) pair: Vec<(Step, autoshade::pair::Refusal)>,
}

/// The adjust a Refine re-runs: its words, where it started, and the develop
/// it started from.
#[derive(Clone)]
struct AdjustRun {
    direction: String,
    from: Start,
    base: EditRecipe,
    refs: Vec<String>,
}

/// The step a worker is running: which landing ends it, its progress line,
/// and the develop it started from.
struct Running {
    step: Step,
    wait: Await,
    line: usize,
    base: EditRecipe,
}

/// One user message (or one Refine click) and everything it set going.
struct Turn {
    id: u64,
    /// The photo the turn works on; a reply that lands after the canvas
    /// moved to another is not run.
    photo: Option<PathBuf>,
    cancel: Cancel,
    planner_calls: usize,
    /// A planner call is in flight.
    planning: bool,
    /// The user said yes to the plan card: every step left runs.
    confirmed: bool,
    /// A Refine click: a failure ends the turn, it asks no planner.
    no_replan: bool,
    queue: VecDeque<Step>,
    /// The steps the plan card shows, waiting for the yes.
    held: Vec<Step>,
    running: Option<Running>,
    /// The notes of the steps that ran, for the closing line.
    ran: Vec<Note>,
    /// How this turn's last adjust ran: un-judged (`Some(true)`) is what
    /// offers Refine on the closing line.
    unjudged_adjust: Option<bool>,
    /// The develop a Refine's adjust starts from.
    adjust_base: Option<EditRecipe>,
}

/// The conversation the driver holds: the transcript the planner reads, the
/// ledger the spend badge shows, the turn in flight, the last adjust (for
/// Refine), and what is known of the bench photos.
#[derive(Default)]
pub(crate) struct Driver {
    transcript: Transcript,
    ledger: Ledger,
    turn: Option<Turn>,
    turns: u64,
    refine: Option<AdjustRun>,
    bench_info: Vec<(PathBuf, ws::BenchPhoto)>,
    /// The two-photo steps' state (`workshop_pair.rs`).
    pub(crate) pair: PairState,
    /// The image model's reference while a fill or a reimagine of the
    /// Workshop starts (`workshop_refs.rs`); the worker's model scope takes
    /// it, and it is `None` for every other start.
    pub(crate) reference: Option<autoshade::generative::reference::Reference>,
    /// Test seam: the configuration the workshop's workers use instead of the
    /// machine's (both roles on a local stub).
    #[cfg(test)]
    pub(crate) cfg: Option<autoshade::config::Config>,
    /// Test seam: the segmenter a fill of the sky or the subject cuts with.
    #[cfg(test)]
    pub(crate) segment: Option<crate::panels::retouch::SegmentRunner>,
    /// Test seam: the headless session's tools an `each` runs with, not the
    /// production set (`workshop_each.rs`).
    #[cfg(test)]
    pub(crate) each_tools: Option<crate::panels::workshop_each::ToolsMaker>,
}

impl Driver {
    /// A turn is going: planning, running a step, or a plan waiting.
    pub(crate) fn in_turn(&self) -> bool {
        self.turn.is_some()
    }

    /// A step of the turn is running on a worker.
    pub(crate) fn step_running(&self) -> bool {
        self.turn.as_ref().is_some_and(|t| t.running.is_some())
    }

    /// The requests this conversation has sent.
    pub(crate) fn spent(&self) -> ws::Spend {
        self.ledger.snapshot()
    }

    pub(crate) fn ledger_handle(&self) -> Ledger {
        self.ledger.clone()
    }

    pub(crate) fn transcript_copy(&self) -> Transcript {
        self.transcript.clone()
    }

    /// A line the program itself writes in the transcript (a built-in's
    /// button, `workshop_builtin.rs`): what the photographer ran, for the
    /// planner of a later message.
    pub(crate) fn program_said(&mut self, text: &str) {
        self.transcript.said(text);
    }

    /// The steps the turn has left to run, taken off its queue.
    pub(crate) fn take_queue(&mut self) -> Vec<Step> {
        self.turn.as_mut().map(|t| t.queue.drain(..).collect()).unwrap_or_default()
    }

    /// The turn's next step is a measure: a run of measures goes on.
    pub(crate) fn next_is_measure(&self) -> bool {
        self.turn.as_ref().is_some_and(|t| matches!(t.queue.front(), Some(Step::Measure { .. })))
    }

    pub(crate) fn transcript_dropped(&mut self, steps: &[Step]) {
        self.transcript.dropped(steps);
    }

    #[cfg(test)]
    pub(crate) fn transcript_text(&self) -> String {
        self.transcript.render(usize::MAX)
    }
}

/// Where a worker's model calls answer to: the status bar's ✕ (its flag),
/// the Workshop turn's Stop, and the conversation's ledger. Moved into the
/// worker and run around its body ([`ModelScope::run`]).
pub(crate) struct ModelScope {
    flag: Option<Cancel>,
    turn: Option<Cancel>,
    ledger: Option<Ledger>,
    /// The image model's reference ([`Driver::reference`]).
    reference: Option<autoshade::generative::reference::Reference>,
}

impl ModelScope {
    pub(crate) fn run<T>(self, f: impl FnOnce() -> T) -> T {
        let ModelScope { flag, turn, ledger, reference } = self;
        let f = move || autoshade::generative::reference::scope(reference, f);
        let f = move || match turn {
            Some(t) => t.scope(f),
            None => f(),
        };
        let f = move || match flag {
            Some(c) => c.scope(f),
            None => f(),
        };
        match ledger {
            Some(l) => l.scope(f),
            None => f(),
        }
    }
}

/// The ONE chat bubble a planner reply shows, or `None` when it has nothing
/// to say. `cannot` when it says something, else `say`; then `ask`, after a
/// blank line, unless that text already holds it. A blank field counts as
/// absent. `say` is dropped beside `cannot` because the reply schema makes
/// `say` mandatory: a model answering through `cannot` must still fill `say`,
/// and restates the refusal there (a real run said the same thing in all
/// three fields). The transcript keeps all three for the planner.
pub(crate) fn reply_bubble(r: &Reply) -> Option<String> {
    fn field(t: Option<&str>) -> Option<&str> {
        t.map(str::trim).filter(|t| !t.is_empty())
    }
    let lead = field(r.cannot.as_deref()).or(field(Some(&r.say)));
    match (lead, field(r.ask.as_deref())) {
        (Some(lead), Some(ask)) if !lead.contains(ask) => Some(format!("{lead}\n\n{ask}")),
        (Some(lead), _) => Some(lead.to_string()),
        (None, ask) => ask.map(str::to_string),
    }
}

/// An error's text, bounded for a chat line.
fn plain(e: &impl std::fmt::Display) -> String {
    let t = e.to_string();
    if t.chars().count() > 300 { format!("{}…", t.chars().take(300).collect::<String>()) } else { t }
}

impl AutoShadeApp {
    /// The scope a model-calling worker runs in (see [`ModelScope`]):
    /// `flag` is the status bar's cancel the starter armed; the turn's cancel
    /// and the ledger join while a Workshop turn is going.
    pub(crate) fn model_scope(&self, flag: Option<&Arc<AtomicBool>>) -> ModelScope {
        let turn = self.workshop_run.turn.as_ref();
        ModelScope {
            flag: flag.map(|f| Cancel::sharing(f.clone())),
            turn: turn.map(|t| t.cancel.clone()),
            ledger: turn.map(|_| self.workshop_run.ledger.clone()),
            reference: self.workshop_run.reference.clone(),
        }
    }

    /// The configuration a worker loads (the test seam's, under test).
    pub(crate) fn worker_config(&self) -> impl FnOnce() -> autoshade::config::Config + Send + 'static {
        #[cfg(test)]
        {
            let fixed = self.workshop_run.cfg.clone();
            move || fixed.unwrap_or_else(autoshade::config::Config::load)
        }
        #[cfg(not(test))]
        autoshade::config::Config::load
    }

    /// The planner's configuration. Under test without the seam's, the
    /// analysis role points at a closed loopback port with no key, so a test
    /// that sends a line can never reach a real model.
    fn planner_config(&self) -> impl FnOnce() -> autoshade::config::Config + Send + 'static {
        #[cfg(test)]
        {
            let fixed = self.workshop_run.cfg.clone();
            move || {
                fixed.unwrap_or_else(|| autoshade::config::Config {
                    analysis_provider: "api".into(),
                    analysis_api_key: None,
                    analysis_base_url: "http://127.0.0.1:1".into(),
                    openai_api_key: None,
                    openai_base_url: "http://127.0.0.1:1".into(),
                    ..autoshade::config::Config::load()
                })
            }
        }
        #[cfg(not(test))]
        self.worker_config()
    }

    /// The spend badge from the conversation's ledger.
    pub(crate) fn ws_sync_badge(&mut self) {
        self.workshop.view.paid_calls = u32::try_from(self.workshop_run.spent().total()).unwrap_or(u32::MAX);
    }

    /// The box the planner is told, in the frame a `frame` step's crop is
    /// written in: fractions of the photo as turned and straightened, before
    /// the crop (the crop is a window onto that frame — `view_uv`). The drawn
    /// box (`region`) is kept in the plate's own frame — turned, NOT
    /// straightened (`view_norm_to_orig`) — because that is the frame the
    /// fill and heal masks are painted in (`ws_paint_box`); its four corners
    /// are mapped here, as the canvas maps a box for display.
    pub(crate) fn ws_told_box(&self) -> Option<ws::Region> {
        let [l, t, r, b] = self.region?;
        let (dims, deg, dist) = self.geom_ctx();
        let corners = [(l, t), (r, t), (l, b), (r, b)].map(|(x, y)| orig_norm_to_view(x, y, dims, deg, &dist));
        let fold = |f: fn(f32, f32) -> f32, init: f32, pick: fn(&(f32, f32)) -> f32| corners.iter().map(pick).fold(init, f).clamp(0.0, 1.0);
        Some(ws::Region {
            left: fold(f32::min, f32::MAX, |c| c.0),
            top: fold(f32::min, f32::MAX, |c| c.1),
            right: fold(f32::max, f32::MIN, |c| c.0),
            bottom: fold(f32::max, f32::MIN, |c| c.1),
        })
    }

    fn ws_line(&mut self, line: Line) {
        self.workshop.view.lines.push(line);
    }

    fn ws_say(&mut self, text: String) {
        self.ws_line(Line::Workshop { text, refine: false });
    }

    /// A new message: a turn starts with the planner. A plan still waiting
    /// is answered by the planner's reply to it — a typed "continue"
    /// (`ws_pair_planned`) — or dropped.
    pub(crate) fn ws_send(&mut self, text: String) {
        let lang = self.lang;
        if self.workshop_run.turn.as_ref().is_some_and(|t| t.held.is_empty()) {
            return; // the composer does not send while a turn runs
        }
        let held = self.workshop_run.turn.as_mut().map(|t| std::mem::take(&mut t.held)).unwrap_or_default();
        if self.workshop_run.turn.is_some() {
            self.ws_finish();
        }
        self.ws_pair_keep_held(self.workshop_run.turns + 1, held);
        if self.src_path.is_none() {
            self.ws_pair_drop_held();
            self.ws_line(Line::Error(tr(lang, "Open a photo first — the workshop works on the photo on the canvas.").into()));
            return;
        }
        for l in &mut self.workshop.view.lines {
            if let Line::Workshop { refine, .. } = l {
                *refine = false;
            }
        }
        self.ws_begin(false);
        self.ws_pair_begin_turn(&text);
        self.ws_plan(Ask::New(text.clone()));
        self.workshop_run.transcript.user(&text);
    }

    fn ws_begin(&mut self, refine_click: bool) {
        let d = &mut self.workshop_run;
        d.turns += 1;
        d.turn = Some(Turn {
            id: d.turns,
            photo: self.src_path.clone(),
            cancel: Cancel::new(),
            planner_calls: 0,
            planning: false,
            confirmed: refine_click,
            no_replan: refine_click,
            queue: VecDeque::new(),
            held: Vec::new(),
            running: None,
            ran: Vec::new(),
            unjudged_adjust: None,
            adjust_base: None,
        });
    }

    /// Ask the planner, on a worker, for `ask`: with the program's captioned
    /// pictures (`workshop_pair.rs`).
    fn ws_plan(&mut self, ask: Ask) {
        let lang = self.lang;
        let Some(turn) = self.workshop_run.turn.as_mut() else { return };
        turn.planning = true;
        turn.planner_calls += 1;
        let (id, cancel) = (turn.id, turn.cancel.clone());
        let job = self.ws_plan_job(ask, self.workshop_run.bench_info.clone());
        let cfg = self.planner_config();
        self.workshop.view.activity = Activity::Running(tr(lang, "Working out what to do…").into());
        self.spawn_worker(
            move || Msg::Workshop(id, Box::new(job.run(cfg(), &cancel))),
            move |e| Msg::Workshop(id, Box::new(Planned { reply: Err(AdvisorError::Missing(e.to_string())), bench: Vec::new(), pair: Vec::new() })),
        );
    }

    /// The planner answered (`Msg::Workshop`). A stopped or finished turn's
    /// late answer is discarded.
    pub(crate) fn on_workshop_planned(&mut self, id: u64, mut planned: Planned) {
        let lang = self.lang;
        for (path, b) in planned.bench {
            let info = &mut self.workshop_run.bench_info;
            info.retain(|(p, _)| *p != path);
            info.push((path, b));
        }
        let Some(turn) = self.workshop_run.turn.as_mut().filter(|t| t.id == id && t.planning) else { return };
        turn.planning = false;
        if turn.photo != self.src_path {
            self.ws_pair_planned(id, &Err(AdvisorError::Cancelled), Vec::new());
            self.ws_line(Line::Error(tr(lang, "The photo on the canvas changed while I was working it out — say it again for this one.").into()));
            self.ws_finish();
            return;
        }
        self.ws_pair_planned(id, &planned.reply, std::mem::take(&mut planned.pair));
        match planned.reply {
            Ok(r) => {
                self.workshop_run.transcript.reply(&r);
                self.ws_pair_named(&r.steps);
                if let Some(t) = reply_bubble(&r) {
                    self.ws_say(t);
                }
                if let Some(turn) = self.workshop_run.turn.as_mut() {
                    turn.queue = r.steps.into();
                }
                self.ws_advance();
            }
            Err(AdvisorError::Cancelled) => self.workshop_halt(),
            Err(e @ (AdvisorError::ModelFailure(_) | AdvisorError::Json(_))) => {
                // A reply the program cannot use: said in the transcript, and
                // the planner asked again within the cap.
                let n = Note::new(keys::REFUSED, vec![("why", plain(&e))]);
                self.workshop_run.transcript.said(&ws::english(&n));
                self.ws_replan_or_give_up();
            }
            Err(e) => {
                self.ws_line(Line::Error(trf(lang, "The AI could not answer: {why}", &[("why", &plain(&e))])));
                self.ws_finish();
            }
        }
    }

    /// After a failure: the planner again, within the cap; past it, the line
    /// that says so.
    fn ws_replan_or_give_up(&mut self) {
        self.ws_replan(Ask::Failed);
    }

    /// The planner again for `ask`, within the cap; past it, the line that
    /// says so.
    pub(crate) fn ws_replan(&mut self, ask: Ask) {
        let lang = self.lang;
        let Some(turn) = self.workshop_run.turn.as_mut() else { return };
        turn.queue.clear();
        let (no_replan, calls) = (turn.no_replan, turn.planner_calls);
        if !no_replan && calls < ws::TURN_MAX_PLANNER_CALLS {
            self.ws_plan(ask);
        } else {
            if !no_replan {
                self.ws_line(Line::Error(note_text(lang, &Note::plain(keys::CALLS_USED_UP))));
            }
            self.ws_finish();
        }
    }

    /// Run the queue: each step in order while nothing waits — a CONFIRM step
    /// (unless confirmed) holds it and everything after it on one plan card.
    fn ws_advance(&mut self) {
        let lang = self.lang;
        loop {
            let Some(turn) = self.workshop_run.turn.as_mut() else { return };
            if turn.planning || turn.running.is_some() || turn.cancel.is_cancelled() || !turn.held.is_empty() {
                return;
            }
            let Some(step) = turn.queue.pop_front() else {
                self.ws_finish();
                return;
            };
            let confirmed = turn.confirmed;
            let (lead, refused) = self.ws_pair_before(&step);
            let Some(turn) = self.workshop_run.turn.as_mut() else { return };
            if refused.is_none() && step.weight() == Weight::Confirm && !confirmed && !lead {
                let mut held = vec![step];
                held.extend(turn.queue.drain(..));
                turn.held = held.clone();
                // An `each` counts its photos: on the card, in its words and
                // in the paid calls (`workshop_each.rs`).
                let paid = held.iter().map(|s| self.ws_paid_calls(s).total()).sum::<u64>();
                let steps = held.iter().map(|s| self.ws_plan_words(s)).collect();
                self.workshop_run.transcript.waiting(&held);
                self.ws_line(Line::Plan(PlanCard { steps, paid_calls: paid as u32, answer: None }));
                self.workshop.view.activity = Activity::Idle;
                return;
            }
            let adjust_base = turn.adjust_base.take();
            let line = self.workshop.view.lines.len();
            self.ws_line(Line::Step { text: step_words(lang, &step), state: StepState::Running });
            // Several steps run within one frame, so each looks for itself.
            self.keep_the_manual_layer_in_focus();
            let base = adjust_base.clone().unwrap_or_else(|| self.recipe.clone());
            self.commit_now();
            match refused.map_or_else(|| self.ws_start(&step, adjust_base), Started::Now) {
                Started::Now(o) => {
                    if !self.ws_step_ended(step, line, base, o) {
                        return;
                    }
                }
                Started::Awaiting(wait) => {
                    let progress = match &step {
                        Step::Adjust { refine: true, .. } => trf(
                            lang,
                            "Refining with the AI's check — at most {n} paid calls",
                            &[("n", &autoshade::pipeline::EDIT_MAX_CALLS.to_string())],
                        ),
                        s => step_words(lang, s),
                    };
                    self.workshop.view.activity = Activity::Running(progress);
                    if let Some(turn) = self.workshop_run.turn.as_mut() {
                        turn.running = Some(Running { step, wait, line, base });
                    }
                    return;
                }
            }
        }
    }

    /// A step ended with `o`: its line, the transcript, the closing notes,
    /// and Refine's record. `false` when the turn does not go on (a failure
    /// went back to the planner, or the turn ended).
    fn ws_step_ended(&mut self, step: Step, line: usize, base: EditRecipe, o: Outcome) -> bool {
        if let Some(Line::Step { state, .. }) = self.workshop.view.lines.get_mut(line) {
            *state = if o.ok { StepState::Done } else { StepState::Failed };
        }
        self.workshop_run.transcript.outcome(&step, &o);
        let Some(turn) = self.workshop_run.turn.as_mut() else { return false };
        // A measure's lines are said at once (`ws_pair_measured`); every
        // other step's note and the program's lines after it close the turn.
        if !o.replan {
            turn.ran.push(o.note.clone());
            turn.ran.extend(o.caveats.iter().cloned());
        }
        if let (Step::Adjust { direction, from, refine, refs }, true) = (&step, o.ok) {
            turn.unjudged_adjust = Some(!refine);
            self.workshop_run.refine = Some(AdjustRun { direction: direction.clone(), from: *from, base, refs: refs.clone() });
        }
        if !o.ok {
            // The user closed the save dialog: their answer, like a declined
            // plan — the turn ends, and no planner call is spent on it.
            if o.note.key == keys::EXPORT_DECLINED {
                if let Some(t) = self.workshop_run.turn.as_mut() {
                    t.queue.clear();
                }
                self.ws_finish();
            } else {
                self.ws_replan_or_give_up();
            }
            return false;
        }
        if o.replan {
            return self.ws_pair_measured(&o);
        }
        true
    }

    /// Is the running step waiting for this landing?
    pub(crate) fn workshop_awaits(&self, wait: Await) -> bool {
        let epoch_ok = match wait {
            Await::Analyzed(e) | Await::Retouched(e) | Await::Pair(e) => e == self.gen_epoch,
            Await::Fitted | Await::Exported => true,
        };
        epoch_ok && self.workshop_run.turn.as_ref().and_then(|t| t.running.as_ref()).is_some_and(|r| r.wait == wait)
    }

    /// The running step's landing came (after the app's own handler ran).
    pub(crate) fn workshop_landed(&mut self, landed: Landed) {
        let Some(step) = self.workshop_run.turn.as_ref().and_then(|t| t.running.as_ref()).map(|r| r.step.clone()) else { return };
        let o = self.ws_outcome(&step, landed);
        self.workshop_landed_outcome(o);
    }

    /// The running step ended with `o`, its outcome already made.
    pub(crate) fn workshop_landed_outcome(&mut self, o: Outcome) {
        let Some(r) = self.workshop_run.turn.as_mut().and_then(|t| t.running.take()) else { return };
        if self.ws_step_ended(r.step, r.line, r.base, o) {
            self.ws_advance();
        }
    }

    /// A step the window itself asks for (the modules fold's Run,
    /// `workshop_modules.rs`): a turn of its own with no planner, the step
    /// standing on the plan card as a planner's would — the same
    /// confirmation, worker and Stop. Not while a turn runs or with no photo.
    pub(crate) fn ws_run_step(&mut self, step: Step) {
        if self.workshop_run.turn.is_some() || self.src_path.is_none() {
            return;
        }
        self.ws_begin(false);
        if let Some(turn) = self.workshop_run.turn.as_mut() {
            turn.no_replan = true;
            turn.queue = vec![step].into();
        }
        self.ws_advance();
    }

    /// The plan card's answer: run the held steps, or drop them.
    pub(crate) fn ws_answer_plan(&mut self, yes: bool) {
        let lang = self.lang;
        let Some(turn) = self.workshop_run.turn.as_mut().filter(|t| !t.held.is_empty()) else { return };
        let held = std::mem::take(&mut turn.held);
        if yes {
            turn.queue = held.into();
            turn.confirmed = true;
            self.ws_advance();
        } else {
            self.workshop_run.transcript.said("(the photographer cancelled the waiting steps; none of them ran)");
            self.ws_say(tr(lang, "All right — none of that was done.").into());
            self.ws_finish();
        }
    }

    /// The turn is over: the program's closing line, from the notes of the
    /// steps that ran — offering Refine when its last adjust ran un-judged.
    /// Not said in the transcript: each note is already in its step's line
    /// there (`ws_step_ended`).
    fn ws_finish(&mut self) {
        let lang = self.lang;
        let Some(turn) = self.workshop_run.turn.take() else { return };
        if !turn.ran.is_empty() {
            let text = turn.ran.iter().map(|n| note_text(lang, n)).collect::<Vec<_>>().join(" ");
            let refine = turn.unjudged_adjust == Some(true) && self.workshop_run.refine.is_some();
            self.ws_line(Line::Workshop { text, refine });
        }
        self.workshop.view.activity = Activity::Idle;
        self.ws_sync_badge();
    }

    /// Refine: the last adjust again, with the judged loop. The click is the
    /// confirmation; the progress line names the cost.
    pub(crate) fn ws_refine(&mut self) {
        if self.workshop_run.turn.is_some() {
            return;
        }
        let Some(run) = self.workshop_run.refine.clone() else { return };
        for l in &mut self.workshop.view.lines {
            if let Line::Workshop { refine, .. } = l {
                *refine = false;
            }
        }
        self.workshop_run.transcript.user("(the photographer asked to refine the last change with the app's check)");
        self.ws_begin(true);
        self.ws_pair_begin_turn("");
        if let Some(t) = self.workshop_run.turn.as_mut() {
            t.adjust_base = (run.from == Start::Current).then_some(run.base);
            t.queue.push_back(Step::Adjust { direction: run.direction, from: run.from, refine: true, refs: run.refs });
        }
        self.ws_advance();
    }

    /// STOP: no further model call starts — the turn's cancel is raised, a
    /// step's armed worker is cancelled through the status bar's own ✕ (which
    /// also frees the app), and the turn ends with a plain line.
    pub(crate) fn workshop_stop(&mut self) {
        let Some(turn) = self.workshop_run.turn.as_ref() else { return };
        turn.cancel.cancel();
        let running = turn.running.is_some();
        if running && self.gen_cancel.is_some() {
            self.cancel_generative(); // ends the turn too (`workshop_halt`)
        }
        self.workshop_halt();
    }

    /// End the turn as stopped — from Stop, or from the status bar's ✕ while
    /// one of its steps ran.
    pub(crate) fn workshop_halt(&mut self) {
        let lang = self.lang;
        let Some(turn) = self.workshop_run.turn.take() else { return };
        turn.cancel.cancel();
        if let Some(Line::Step { state, .. }) = turn.running.as_ref().and_then(|r| self.workshop.view.lines.get_mut(r.line)) {
            *state = StepState::Failed;
        }
        if let Some(p) = self.workshop.view.open_plan_mut() {
            p.answer = Some(PlanAnswer::Cancelled);
        }
        let stopped = Note::plain(keys::STOPPED);
        self.workshop_run.transcript.said(&ws::english(&stopped));
        self.ws_say(note_text(lang, &stopped));
        self.workshop.view.activity = Activity::Idle;
        self.ws_sync_badge();
    }

    /// A new conversation: the lines, the transcript and the count start
    /// over. The photo, its develop and its cards are not touched; nothing
    /// happens while a turn runs.
    pub(crate) fn ws_new_conversation(&mut self) {
        if self.workshop_run.turn.as_ref().is_some_and(|t| t.held.is_empty()) {
            return;
        }
        self.workshop_run.turn = None;
        self.workshop_run.transcript = Transcript::new();
        self.workshop_run.ledger = Ledger::new();
        self.workshop_run.refine = None;
        self.workshop.view.lines.clear();
        self.workshop.view.activity = Activity::Idle;
        self.workshop.view.paid_calls = 0;
        self.ws_pair_new_conversation();
    }
}

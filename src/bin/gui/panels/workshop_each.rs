//! The Workshop's `each` step in the window: the same steps on every other
//! photo of the bench or the gallery, run by the library's headless runner
//! (`autoshade::workshop::run::each`) on one worker — the open photo's state
//! is never touched. Here: which photos it runs on (a photo whose unsaved
//! changes the window holds is left out and counted), the export
//! destination resolved once before the run (the window asks once; a closed
//! dialog ends the step as `export_declined`), the plan card's counts, the
//! progress as the batch render shows it, and the step's words and lines in
//! the user's language.

use crate::panels::workshop_pair::{letter, PairDone};
use crate::panels::workshop_steps::{step_words, Await, Started};
use crate::*;
use autoshade::rationale::Note;
use autoshade::workshop::run::each::{run_each, EachJob, Target};
use autoshade::workshop::run::Tools;
use autoshade::workshop::{keys, Outcome, Over, Spend, Step};

/// Makes the headless session's tools an `each` runs with (the test seam's
/// fakes).
pub(crate) type ToolsMaker = Arc<dyn Fn() -> Tools<'static> + Send + Sync>;

/// A test's stand-in for the folder dialog: the folder picked, `None` =
/// closed (the save dialog's [`crate::export::SaveDialog`] shape).
#[cfg(test)]
pub(crate) type FolderDialog = fn() -> Option<PathBuf>;

#[cfg(test)]
thread_local! {
    /// Test stand-in for the folder dialog an `each` with an export opens
    /// under "Ask every time": the folder picked, `None` = closed. Unset, the
    /// dialog counts as closed — no native dialog under test.
    pub(crate) static EACH_FOLDER_DIALOG: std::cell::Cell<Option<FolderDialog>> = const { std::cell::Cell::new(None) };
}

/// An `each` in plain words: whom it runs on — with the count when known —
/// and its steps.
pub(crate) fn each_words(lang: Lang, step: &Step, photos: Option<usize>) -> String {
    let Step::Each { over, steps } = step else { return tr(lang, "Give it this photo's look").into() };
    let inner: Vec<String> = steps
        .iter()
        .map(|s| match s {
            Step::Look {} => tr(lang, "Give it this photo's look").into(),
            _ => step_words(lang, s),
        })
        .collect();
    let whom = match (over, photos) {
        (Over::Bench, Some(n)) => trf(lang, "On each of the {n} other photo(s) on the bench", &[("n", &n.to_string())]),
        (Over::Folder, Some(n)) => trf(lang, "On each of the {n} other photo(s) of the folder", &[("n", &n.to_string())]),
        (Over::Bench, None) => tr(lang, "On each other photo on the bench").into(),
        (Over::Folder, None) => tr(lang, "On each other photo of the folder").into(),
    };
    trf(lang, "{whom}: {steps}; then save its develop", &[("whom", &whom), ("steps", &inner.join(tr(lang, ", ")))])
}

/// The `each` notes in the app's language — `note_text`'s arms for them.
pub(crate) fn each_note_text(lang: Lang, n: &Note) -> String {
    let a = |k: &str| n.args.iter().find(|(name, _)| *name == k).map_or("", |(_, v)| v.as_str());
    match n.key {
        keys::LOOKED => tr(lang, "The photo has the look of the canvas card now.").into(),
        keys::EACH_DONE => {
            let mut s = vec![trf(lang, "Done on {done} of {photos} photo(s).", &[("done", a("done")), ("photos", a("photos"))])];
            if a("left_out") != "0" {
                s.push(trf(lang, "{n} left out: they have unsaved changes in the window.", &[("n", a("left_out"))]));
            }
            if a("failed") != "0" {
                s.push(trf(lang, "{n} failed; the first: {why}.", &[("n", a("failed")), ("why", a("why"))]));
            }
            s.join(" ")
        }
        keys::EACH_STOPPED => trf(lang, "Stopped after {done} of {photos} photo(s); the finished ones keep their new develop.", &[("done", a("done")), ("photos", a("photos"))]),
        keys::EACH_NO_FOLDER => tr(lang, "There is no folder open to work through.").into(),
        keys::EACH_BASE_KEEPS => {
            let sliders: Vec<String> = a("what")
                .split(", ")
                .map(|c| crate::panels::workshop_steps::control_label(lang, c).map_or_else(|| c.replace('_', " "), |(label, _)| label))
                .collect();
            trf(
                lang,
                "On {n} photo(s) the base layer keeps its own {what}: the Workshop adjusts the manual layer. Change that on the base layer, in the app's Landscape or Portraits mode.",
                &[("n", a("n")), ("what", &sliders.join(", "))],
            )
        }
        _ => autoshade::workshop::english(n),
    }
}

impl AutoShadeApp {
    /// The other photos `over` names in the window — the bench photos but the
    /// canvas photo, or the gallery's photos but the open one — and how many
    /// were left out because the window holds unsaved changes for them.
    pub(crate) fn ws_each_targets(&self, over: Over) -> (Vec<Target>, usize) {
        let open = self.src_path.as_ref();
        let all: Vec<Target> = match over {
            Over::Bench => {
                let view = &self.workshop.view;
                view.bench
                    .iter()
                    .enumerate()
                    .filter(|(i, b)| view.active != Some(*i) && Some(&b.path) != open)
                    .map(|(i, b)| Target { label: letter(view, i), path: b.path.clone() })
                    .collect()
            }
            Over::Folder => self.gallery.iter().filter(|p| Some(*p) != open).enumerate().map(|(i, p)| Target { label: (i + 1).to_string(), path: p.clone() }).collect(),
        };
        let held = all.iter().filter(|t| self.nav_stash.contains_key(&t.path)).count();
        (all.into_iter().filter(|t| !self.nav_stash.contains_key(&t.path)).collect(), held)
    }

    /// The most paid calls `step` can make here: an `each`'s per photo times
    /// the photos it will run on.
    pub(crate) fn ws_paid_calls(&self, step: &Step) -> Spend {
        match step {
            Step::Each { over, .. } => step.paid_calls_for(self.ws_each_targets(*over).0.len()),
            _ => step.paid_calls_at_most(),
        }
    }

    /// A step's words on the plan card: an `each` with its count.
    pub(crate) fn ws_plan_words(&self, step: &Step) -> String {
        match step {
            Step::Each { over, .. } => each_words(self.lang, step, Some(self.ws_each_targets(*over).0.len())),
            _ => step_words(self.lang, step),
        }
    }

    /// The tools the worker's sessions run with: the test seam's, or none
    /// (the production set).
    fn ws_each_maker(&self) -> Option<ToolsMaker> {
        #[cfg(test)]
        {
            self.workshop_run.each_tools.clone()
        }
        #[cfg(not(test))]
        None
    }

    /// The folder "Ask every time" asks for, once.
    fn ws_each_pick_folder(&self) -> Option<PathBuf> {
        #[cfg(test)]
        {
            EACH_FOLDER_DIALOG.with(std::cell::Cell::get).and_then(|ask| ask())
        }
        #[cfg(not(test))]
        self.pick_batch_folder()
    }

    /// Start an `each` on its worker, under the turn's model scope and the
    /// status bar's cancel; it lands through the two-photo steps' message.
    pub(crate) fn ws_each_start(&mut self, step: &Step) -> Started {
        let lang = self.lang;
        let Step::Each { over, steps } = step else { return Started::Now(Outcome::failed(Note::new(keys::REFUSED, vec![("why", "a look runs only inside an each".into())]))) };
        let (targets, left_out) = self.ws_each_targets(*over);
        // The destination is resolved ONCE, before anything runs.
        let export_dir = if steps.iter().any(|s| matches!(s, Step::Export { .. })) {
            match self.export_dest_dir().or_else(|| self.ws_each_pick_folder()) {
                Some(d) => Some(d),
                None => return Started::Now(Outcome::failed(Note::new(keys::EXPORT_DECLINED, Vec::new()))),
            }
        } else {
            None
        };
        let skin: Vec<PathBuf> = targets.iter().filter(|t| self.skin_held_for(&t.path)).map(|t| t.path.clone()).collect();
        let (look, steps, over, modules) = (self.recipe.clone(), steps.clone(), *over, self.workshop.view.modules.on);
        let (maker, cfg, tx) = (self.ws_each_maker(), self.worker_config(), self.tx.clone());
        self.busy = true;
        self.status = step_words(lang, step);
        self.batch_progress = Some((0, targets.len()));
        let (epoch, flag) = self.arm_cancel();
        let scope = self.model_scope(Some(&flag));
        let (done_step, panic_step) = (step.clone(), step.clone());
        self.spawn_worker(
            move || {
                let cfg = cfg();
                let job = EachJob { over, targets, left_out, steps: &steps, look: &look, skin_held: &skin, export_dir, modules };
                let mut progress = |done: usize, total: usize| {
                    let _ = tx.send(Msg::BatchProgress { done, total });
                };
                let report = scope.run(|| match &maker {
                    Some(make) => run_each(&cfg, &make(), &job, &mut progress),
                    None => run_each(&cfg, &Tools::production(&cfg, autoshade::diag::stderr()), &job, &mut progress),
                });
                Msg::WorkshopPair(epoch, Box::new(PairDone::each(done_step, report)))
            },
            move |e| Msg::WorkshopPair(epoch, Box::new(PairDone::failed(panic_step, e))),
        );
        Started::Awaiting(Await::Pair(epoch))
    }
}

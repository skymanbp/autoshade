//! The `each` step: the same steps on every OTHER photo of the bench or the
//! folder, one photo after another on one worker — ONE headless
//! [`Session`] per photo, so each photo runs the steps exactly as the CLI
//! session runs them on its own photograph, and the canvas photo's state is
//! never touched. Each photo's develop is saved at the end through the
//! session's `save`: the store's gated write (the backup gate, then the
//! single-generation commit under the develop lock), the write a paste makes,
//! so its previous develop is kept as a paste keeps it.
//!
//! A `look` gives the photo the canvas card's develop the way a paste does
//! ([`crate::paste`]), its crop left out. A failure on one photo is counted
//! and the run goes on; the cancel (Stop) ends it between photos and inside
//! each photo's steps. The program says what came of it in one line, and the
//! planner reads the counts — never a file name.

use std::path::{Path, PathBuf};

use serde_json::json;

use super::{note, refused, Session, Tools};
use crate::advisor::spend::Spend;
use crate::config::Config;
use crate::rationale::Note;
use crate::recipe::EditRecipe;
use crate::workshop::{bench_letter, english, keys, Outcome, Over, Step};

/// The longest failure reason the planner and the closing line carry, bytes.
const WHY_MAX: usize = 100;

/// One photo an `each` runs on: how it is spoken of (a bench letter, or its
/// place in the folder, from 1) and its file.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub label: String,
    pub path: PathBuf,
}

/// What one `each` is asked.
pub struct EachJob<'a> {
    pub over: Over,
    /// The photos to run on, in order.
    pub targets: Vec<Target>,
    /// Photos left out before the run: their unsaved changes are held in the
    /// window, and the run never writes over them.
    pub left_out: usize,
    pub steps: &'a [Step],
    /// The canvas card's develop: what a `look` copies.
    pub look: &'a EditRecipe,
    /// Photos whose skin a paste keeps natural (Portraits' switch).
    pub skin_held: &'a [PathBuf],
    /// Where `export` writes, resolved once before the run (`None`: the
    /// delivery folder).
    pub export_dir: Option<PathBuf>,
    /// The custom-modules switch, for a `tool` among the steps.
    pub modules: bool,
}

/// What an `each` came to.
#[derive(Debug, Clone, PartialEq)]
pub struct EachReport {
    pub over: Over,
    /// Every other photo of `over`: those run on and those left out.
    pub photos: usize,
    pub done: usize,
    pub left_out: usize,
    /// Each failed photo's label and why, in order.
    pub failed: Vec<(String, String)>,
    pub stopped: bool,
    /// How many of the photos done have a base layer that still applies a
    /// control the steps set (`keys::SET_BASE_KEEPS`), and those controls, each
    /// once, in the order first seen.
    pub base_keeps: usize,
    pub kept: Vec<String>,
}

/// How one photo's steps ended short.
enum Short {
    Stopped,
    Failed(String),
}

/// The photos of `dir` (the scan the gallery and `batch --include-baked`
/// make) other than `canvas`, each labelled by its place, from 1.
pub fn folder_targets(dir: &Path, canvas: &Path) -> anyhow::Result<Vec<Target>> {
    let same = |p: &Path| p == canvas || matches!((std::fs::canonicalize(p), std::fs::canonicalize(canvas)), (Ok(a), Ok(b)) if a == b);
    let photos = crate::pipeline::find_sources(dir)?;
    Ok(photos.into_iter().filter(|p| !same(p)).enumerate().map(|(i, path)| Target { label: (i + 1).to_string(), path }).collect())
}

/// `why` bounded, with the photo's path and file name taken out: the planner
/// is never told a file name.
fn scrub(why: &str, photo: &Path) -> String {
    let mut s = why.replace(&photo.display().to_string(), "the photo");
    if let Some(name) = photo.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()) {
        s = s.replace(&name, "the photo");
    }
    if s.len() > WHY_MAX {
        let mut end = WHY_MAX;
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        s = format!("{}…", &s[..end]);
    }
    s
}

/// A failed step's reason: its note's `why`, else its whole line.
fn reason(o: &Outcome) -> String {
    o.note.args.iter().find(|(k, _)| *k == "why").map_or_else(|| english(&o.note), |(_, v)| v.clone())
}

/// One photo: its session, the steps in order, then its save — unless the
/// steps end with one. The controls its base layer keeps to itself, as the
/// `set`s among the steps said (`keys::SET_BASE_KEEPS`): what else a step says
/// of one photo is not said of many.
fn one_photo(cfg: &Config, tools: &Tools<'_>, job: &EachJob<'_>, t: &Target) -> Result<Vec<String>, Short> {
    let mut kept = Vec::new();
    let mut s = Session::open(&t.path, Vec::new(), tools).map_err(|e| Short::Failed(crate::rationale::error_line(&e)))?;
    s.export_dir = job.export_dir.clone();
    s.modules = job.modules;
    let skin = job.skin_held.contains(&t.path);
    let saves = matches!(job.steps.last(), Some(Step::Save {}));
    for st in job.steps.iter().chain(std::iter::once(&Step::Save {}).filter(|_| !saves)) {
        let o = match st {
            Step::Look {} => s.look(job.look, skin),
            _ => s.execute(cfg, tools, st),
        };
        if o.note.key == keys::STOPPED {
            return Err(Short::Stopped);
        }
        if !o.ok {
            return Err(Short::Failed(reason(&o)));
        }
        for (_, controls) in o.caveats.iter().filter(|n| n.key == keys::SET_BASE_KEEPS).flat_map(|n| &n.args).filter(|(k, _)| *k == "controls") {
            kept.extend(controls.split(", ").map(str::to_string));
        }
    }
    Ok(kept)
}

/// Run `job`: each photo in order, `progress(done, total)` before each and
/// once at the end. A failed photo is counted and the run goes on; the
/// cancel ends it.
pub fn run_each(cfg: &Config, tools: &Tools<'_>, job: &EachJob<'_>, progress: &mut dyn FnMut(usize, usize)) -> EachReport {
    let total = job.targets.len();
    let mut r = EachReport { over: job.over, photos: total + job.left_out, done: 0, left_out: job.left_out, failed: Vec::new(), stopped: false, base_keeps: 0, kept: Vec::new() };
    for (k, t) in job.targets.iter().enumerate() {
        if crate::advisor::spend::cancelled() {
            r.stopped = true;
            break;
        }
        progress(k, total);
        match one_photo(cfg, tools, job, t) {
            Ok(kept) => {
                r.done += 1;
                r.base_keeps += usize::from(!kept.is_empty());
                for k in kept {
                    if !r.kept.contains(&k) {
                        r.kept.push(k);
                    }
                }
            }
            Err(Short::Stopped) => {
                r.stopped = true;
                break;
            }
            Err(Short::Failed(why)) => r.failed.push((t.label.clone(), scrub(&why, &t.path))),
        }
    }
    if !r.stopped {
        progress(total, total);
    }
    r
}

impl EachReport {
    /// The program's one closing line.
    pub fn note(&self) -> Note {
        let n = |v: usize| v.to_string();
        if self.stopped {
            return note(keys::EACH_STOPPED, vec![("done", n(self.done)), ("photos", n(self.photos))]);
        }
        let why = self.failed.first().map(|(_, w)| w.clone()).unwrap_or_default();
        note(keys::EACH_DONE, vec![("photos", n(self.photos)), ("done", n(self.done)), ("left_out", n(self.left_out)), ("failed", n(self.failed.len())), ("why", why)])
    }

    /// What the program says after that line: that the base layer of some of
    /// the photos keeps controls the steps set, when it does.
    pub fn caveats(&self) -> Vec<Note> {
        if self.base_keeps == 0 {
            return Vec::new();
        }
        vec![note(keys::EACH_BASE_KEEPS, vec![("n", self.base_keeps.to_string()), ("what", self.kept.join(", "))])]
    }

    /// The counts for the planner, under 600 bytes: the first three failures
    /// by label (bench) or place (folder) and why.
    pub fn facts(&self) -> serde_json::Value {
        let who = |l: &str| match self.over {
            Over::Folder => l.parse::<u64>().map_or_else(|_| json!(l), |k| json!(k)),
            Over::Bench => json!(l),
        };
        let failed: Vec<serde_json::Value> = self.failed.iter().take(3).map(|(l, w)| json!({"photo": who(l), "why": w})).collect();
        json!({"over": self.over, "photos": self.photos, "done": self.done, "left_out": self.left_out, "failed": failed, "base_keeps": self.base_keeps})
    }

    /// The step's outcome: done unless the run was stopped.
    pub fn outcome(&self) -> Outcome {
        let o = if self.stopped { Outcome { facts: self.facts(), ..Outcome::failed(self.note()) } } else { Outcome::done(self.note(), self.facts()) };
        o.with_caveats(self.caveats())
    }
}

impl Session {
    /// A `look`: the canvas card's develop `canvas` as a paste writes it to
    /// this photo — the foreign payload, crop left out, this photo's own base
    /// look — on the active card.
    pub(super) fn look(&mut self, canvas: &EditRecipe, skin: bool) -> Outcome {
        let payload = crate::paste::paste_payload(canvas.clone(), false);
        let mut r = crate::paste::paste_recipe_for(&self.photo, &payload.foreign);
        if skin {
            crate::face::keep_skin_natural_in(&mut r);
        }
        self.remember();
        let at = self.active;
        self.cards[at].recipe = r;
        Outcome::done(note(keys::LOOKED, Vec::new()), serde_json::Value::Null)
    }

    /// The file an `export` writes: under [`Session::export_dir`] when set,
    /// else in the delivery folder, by the deliverable's own name.
    pub(super) fn deliverable(&self, ext: &str) -> PathBuf {
        let d = crate::pipeline::default_out(&self.photo, "workshop", ext);
        match (&self.export_dir, d.file_name()) {
            (Some(dir), Some(name)) => dir.join(name),
            _ => d,
        }
    }

    /// The other photos `over` names in this session.
    fn each_targets(&self, over: Over) -> anyhow::Result<Vec<Target>> {
        Ok(match over {
            Over::Bench => self.bench.iter().enumerate().map(|(i, p)| Target { label: bench_letter(i + 1), path: p.clone() }).collect(),
            Over::Folder => match &self.folder {
                Some(dir) => folder_targets(dir, &self.photo)?,
                None => Vec::new(),
            },
        })
    }

    /// The most paid calls `step` can make in this session: an `each`'s per
    /// photo times its photos.
    pub fn paid_calls_of(&self, step: &Step) -> Spend {
        match step {
            Step::Each { over, .. } => step.paid_calls_for(self.each_targets(*over).map_or(0, |t| t.len())),
            _ => step.paid_calls_at_most(),
        }
    }

    /// An `each` over the folder with no folder: refused before it waits.
    pub(super) fn each_preflight(&self, step: &Step) -> Option<Outcome> {
        matches!(step, Step::Each { over: Over::Folder, .. } if self.folder.is_none()).then(|| Outcome::failed(note(keys::EACH_NO_FOLDER, Vec::new())))
    }

    /// `each` (and a `look` standing alone, refused).
    pub(super) fn each_step(&mut self, cfg: &Config, tools: &Tools<'_>, step: &Step) -> anyhow::Result<Outcome> {
        let Step::Each { over, steps } = step else { return Ok(refused("a look runs only inside an each")) };
        if let Some(o) = self.each_preflight(step) {
            return Ok(o);
        }
        let look = self.card().recipe.clone();
        let job = EachJob { over: *over, targets: self.each_targets(*over)?, left_out: 0, steps, look: &look, skin_held: &[], export_dir: None, modules: self.modules };
        Ok(run_each(cfg, tools, &job, &mut |_, _| {}).outcome())
    }
}

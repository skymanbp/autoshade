//! How the analysis answers: through the STATED LOOK.
//!
//! * STATEMENT (the default, every interactive surface) — the instruction (the
//!   typed direction, an adjust request, or the reference library's look)
//!   goes to the analysis model, which states how each area of the finished
//!   picture should look in CIELAB numbers; the frame is moved to them and a
//!   local reverse fit finds the settings ([`super::statement`]). Then the
//!   INSTRUCTION judge ([`crate::advisor::judge_instruction`]) checks first
//!   whether the develop carried the instruction out, visibly and far enough
//!   for the strength, and separately for technical defects. At most ONE
//!   revision round: the judge's hint and the rendered result go back to the
//!   statement, which states the numbers again; the judge keeps whichever
//!   develop carries out the instruction better (a tie keeps the first). The
//!   develop is delivered whatever the verdict ([`lands_whatever_the_verdict`]).
//!   At most [`STATEMENT_MAX_CALLS`] analysis-model calls and two local
//!   reverse fits.
//! * CONTROLS — the vision model answers control values
//!   ([`super::produce_recipe`]: propose → verify → judge → revise). The
//!   automatic fallback where the statement cannot run, and a diagnostic
//!   choice on the command line; batch, eval and the struct default keep it.

use std::path::Path;

use anyhow::Result;

use super::statement::{StatementOutcome, StatementSession, StatementTools};
use super::{GradeRequest, Guide};
use crate::advisor::{Decision, InstructionAsk, InstructionJudgement, Verdict};
use crate::config::Config;
use crate::rationale::{Note, keys};
use crate::recipe::EditRecipe;

/// Which way the analysis answers. The struct default is [`Self::Controls`]
/// (batch and eval build their requests from it); every interactive surface
/// asks for [`Self::Statement`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnalysisApproach {
    /// The stated look, reverse-fitted, checked against the instruction.
    Statement,
    /// The control values only (the older analysis; the fallback).
    #[default]
    Controls,
}

impl AnalysisApproach {
    pub const ALL: [AnalysisApproach; 2] = [AnalysisApproach::Statement, AnalysisApproach::Controls];

    /// The command-line spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            AnalysisApproach::Statement => "statement",
            AnalysisApproach::Controls => "controls",
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        let t = text.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|a| a.as_str() == t)
            .ok_or_else(|| anyhow::anyhow!("unknown analysis approach {text:?} — use \"statement\" or \"controls\""))
    }
}

/// The most analysis-model calls one stated-look analysis makes: the
/// statement and its check, and once more each for the one revision round.
pub const STATEMENT_MAX_CALLS: usize = 4;

/// Why the statement path cannot run on this develop, or `None` when it can.
///
/// A baked file and an adjust both can (the fit has a source for each:
/// [`super::fit_source`], [`super::fit_source_under`]). Generated pixels
/// cannot: the look is baked INTO them while the develop is saved and
/// re-rendered as the RAW's, under the calibration the pixels already carry,
/// so a fit solved on those pixels would be solved in another picture than
/// the one the recipe is applied to.
fn statement_unavailable(pixels: Option<&Path>, cfg: &Config) -> Option<&'static str> {
    if pixels.is_some() {
        Some("the develop is on generated pixels")
    } else if !cfg.analysis_ready() {
        Some("the analysis model is not set up")
    } else {
        None
    }
}

/// Is this analysis result delivered — saved, applied — whatever its
/// verdict? True for a stated-look develop: its verdict and critique ride the
/// rationale, and the develop is the answer either way. A controls answer
/// keeps the old rule (only an Accept saves by itself).
pub fn lands_whatever_the_verdict(notes: &[Note]) -> bool {
    notes.iter().any(|n| n.key == keys::STATEMENT_LOOK)
}

/// The reference library's results for the statement path — the search the
/// controls chain runs, through the one [`super::references::LibrarySearch`]
/// (this photo's image vector, the photo itself excluded) — and, when the
/// library was asked to guide and no reference reached the model, the same
/// disclosure the controls chain writes.
fn with_references<R>(
    raw: &Path,
    cfg: &Config,
    req: &GradeRequest,
    sink: &dyn crate::diag::Sink,
    f: impl FnOnce(&[crate::library::Hit<'_>], Option<Note>) -> R,
) -> R {
    let diag = crate::diag::Diag::about(sink, raw);
    let search = super::references::LibrarySearch::open(
        cfg,
        req,
        || Ok(std::borrow::Cow::Owned(crate::decode::decode_any(raw)?.preview)),
        &diag,
    );
    let hits = search.hits(raw);
    let gap = search.gap_note(req, !hits.is_empty(), &hits);
    f(&hits, gap)
}

fn jpeg(img: &image::DynamicImage) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    img.to_rgb8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)?;
    Ok(out)
}

fn push(recipe: &mut EditRecipe, notes: &mut Vec<Note>, note: Note) {
    crate::rationale::push_note(&mut recipe.rationale, notes, note);
}

/// The instruction the judge checks, in words: the photographer's own words
/// (the typed direction, or the adjust request), else the reference library's
/// look, else nothing.
fn instruction_words(direction: Option<&str>, style_look: Option<&str>) -> Option<String> {
    direction
        .map(str::to_string)
        .or_else(|| style_look.map(|s| format!("the look of the photographer's own finished photographs: {s}")))
}

fn verdict_of(j: &InstructionJudgement) -> Verdict {
    Verdict { decision: j.decision.clone(), reasons: vec![j.critique.clone()], revised_hint: j.hint.clone() }
}

/// [`super::produce_recipe`]'s signature, answering by `req.approach`:
///
/// * `Controls` — `produce_recipe` as is.
/// * `Statement` — the stated look with its instruction check and at most one
///   revision round (see the module head); with `base` an ADJUST of that
///   edit. Where the statement cannot run (generated pixels, the analysis
///   model not set up) or its first round fails, the controls analysis runs
///   and one note says why.
#[allow(clippy::too_many_arguments)]
pub fn produce_develop(
    raw: &Path,
    pixels: Option<&Path>,
    cfg: &Config,
    verbose: bool,
    guidance: Option<&str>,
    base: Option<&EditRecipe>,
    req: GradeRequest,
    judge: bool,
    sink: &dyn crate::diag::Sink,
) -> Result<(EditRecipe, Verdict, Vec<Note>)> {
    if req.approach == AnalysisApproach::Controls {
        return super::produce_recipe(raw, pixels, cfg, verbose, guidance, base, req, judge, sink);
    }
    let tools = StatementTools::production(cfg, sink);
    produce_develop_with(raw, pixels, cfg, verbose, guidance, base, req, judge, sink, &tools)
}

/// [`produce_develop`] over explicit [`StatementTools`] (the tests' fakes).
#[allow(clippy::too_many_arguments)]
pub(crate) fn produce_develop_with(
    raw: &Path,
    pixels: Option<&Path>,
    cfg: &Config,
    verbose: bool,
    guidance: Option<&str>,
    base: Option<&EditRecipe>,
    req: GradeRequest,
    judge: bool,
    sink: &dyn crate::diag::Sink,
    tools: &StatementTools<'_>,
) -> Result<(EditRecipe, Verdict, Vec<Note>)> {
    if req.approach == AnalysisApproach::Controls {
        return super::produce_recipe(raw, pixels, cfg, verbose, guidance, base, req, judge, sink);
    }
    let fallback = |note: Note| -> Result<(EditRecipe, Verdict, Vec<Note>)> {
        let (mut recipe, verdict, mut notes) = super::produce_recipe(raw, pixels, cfg, verbose, guidance, base, req, judge, sink)?;
        push(&mut recipe, &mut notes, note);
        Ok((recipe, verdict, notes))
    };
    if let Some(why) = statement_unavailable(pixels, cfg) {
        return fallback(Note::new(keys::STATEMENT_UNAVAILABLE, vec![("why", why.to_string())]));
    }
    let direction = match req.guide {
        Guide::Library => None,
        Guide::Direction => guidance.filter(|g| !g.trim().is_empty()),
    };
    let say = |s: &str| {
        if verbose {
            println!("statement: {s}");
        }
    };
    let done = with_references(raw, cfg, &req, sink, |hits, gap| -> Result<_> {
        let style_look = crate::library::look_summary(hits);
        let session = StatementSession::prepare(raw, cfg, &req, direction, hits, base, tools, sink)?;
        say("the stated look, then its reverse fit");
        let first = session.round(None)?;
        let ctx = Checked { raw, cfg, req: &req, direction, style_look: style_look.as_deref(), base, tools, say: &say };
        let (mut recipe, verdict, mut notes) = if judge { ctx.judged(&session, first) } else { unchecked(first) };
        if let Some(note) = gap {
            push(&mut recipe, &mut notes, note);
        }
        Ok((recipe, verdict, notes))
    });
    match done {
        Ok(done) => Ok(done),
        Err(e) => fallback(Note::new(keys::STATEMENT_FAILED, vec![("e", crate::rationale::error_line(&e))])),
    }
}

/// The first round's develop delivered unchecked (the check switched off).
fn unchecked(first: StatementOutcome) -> (EditRecipe, Verdict, Vec<Note>) {
    let StatementOutcome { recipe: mut held, notes: mut held_notes, .. } = first;
    push(&mut held, &mut held_notes, Note::plain(keys::STATEMENT_NOT_CHECKED));
    let verdict = Verdict {
        decision: Decision::Revise,
        reasons: vec!["the stated look was not checked against the instruction".into()],
        revised_hint: None,
    };
    (held, verdict, held_notes)
}

/// What the instruction check and the revision round read.
struct Checked<'a> {
    raw: &'a Path,
    cfg: &'a Config,
    req: &'a GradeRequest,
    direction: Option<&'a str>,
    style_look: Option<&'a str>,
    base: Option<&'a EditRecipe>,
    tools: &'a StatementTools<'a>,
    say: &'a dyn Fn(&str),
}

impl Checked<'_> {
    fn render(&self, r: &EditRecipe) -> Result<Vec<u8>> {
        jpeg(&(self.tools.render)(self.raw, r)?)
    }

    /// The instruction check of `after` against IMAGE 1 `before`.
    fn check(&self, before: &[u8], after: &EditRecipe) -> Result<InstructionJudgement> {
        let after = self.render(after)?;
        let instruction = instruction_words(self.direction, self.style_look);
        Ok(crate::advisor::judge_instruction(
            self.cfg,
            &InstructionAsk {
                before,
                after: &after,
                instruction: instruction.as_deref(),
                adjusting: self.base.is_some(),
                strength: self.req.strength,
            },
        )?)
    }

    fn note(recipe: &mut EditRecipe, notes: &mut Vec<Note>, j: &InstructionJudgement) {
        push(recipe, notes, Note::new(keys::STATEMENT_JUDGE, vec![("score", format!("{:.0}", j.score)), ("critique", j.critique.clone())]));
        if let (false, Some(d)) = (j.technical_ok, &j.defects) {
            push(recipe, notes, Note::new(keys::STATEMENT_DEFECT, vec![("defects", d.clone())]));
        }
    }

    /// The instruction check of the first round's develop and, when it is not
    /// accepted, the ONE revision round and the keep-better choice. Never
    /// fails: a check or a revision that cannot be made leaves the develop it
    /// has, and a note says so.
    fn judged(&self, session: &StatementSession<'_>, first: StatementOutcome) -> (EditRecipe, Verdict, Vec<Note>) {
        let StatementOutcome { recipe: mut held, notes: mut held_notes, stated, places, .. } = first;
        // IMAGE 1 of every check: the picture before — the calibration-only
        // develop of a fresh analysis, the current edit of an adjust.
        let checked = (|| -> Result<(Vec<u8>, InstructionJudgement)> {
            let before = match self.base {
                Some(b) => self.render(b)?,
                None => self.render(&super::calibration_recipe(super::photo_calibration(self.raw)))?,
            };
            let j = self.check(&before, &held)?;
            Ok((before, j))
        })();
        let (before, j1) = match checked {
            Ok(c) => c,
            Err(e) => {
                let e = crate::rationale::error_line(&e);
                push(&mut held, &mut held_notes, Note::new(keys::JUDGE_UNAVAILABLE, vec![("e", e.clone())]));
                let verdict = Verdict {
                    decision: Decision::Revise,
                    reasons: vec![format!("the stated look could not be checked against the instruction ({e})")],
                    revised_hint: None,
                };
                return (held, verdict, held_notes);
            }
        };
        (self.say)(&format!("instruction check {:.0}/100 — {}", j1.score, j1.critique));
        if j1.decision == Decision::Accept {
            Self::note(&mut held, &mut held_notes, &j1);
            return (held, verdict_of(&j1), held_notes);
        }
        // The ONE revision round: the hint and the rendered result go back to
        // the statement, which states the numbers again.
        (self.say)("one revision round: the stated look again with the check's hint, then its reverse fit");
        let second = (|| -> Result<(StatementOutcome, InstructionJudgement)> {
            let (result_jpeg, result_areas) = session.result_view(&held)?;
            let rev = crate::advisor::statement::Revision {
                previous: &stated,
                previous_places: &places,
                result_jpeg: &result_jpeg,
                result_areas: &result_areas,
                critique: &j1.critique,
                hint: j1.hint.as_deref().or(j1.defects.as_deref()),
            };
            let out = session.round(Some(rev))?;
            match self.check(&before, &out.recipe) {
                Ok(j2) => Ok((out, j2)),
                Err(e) => {
                    super::discard_rasters(&out.recipe, &held);
                    Err(e)
                }
            }
        })();
        let scores = |a: &InstructionJudgement, b: &InstructionJudgement| {
            vec![("score1", format!("{:.0}", a.carried_out)), ("score2", format!("{:.0}", b.carried_out))]
        };
        match second {
            Ok((out, j2)) if j1.bettered_by(&j2) => {
                (self.say)(&format!("the revision carried out the instruction better ({:.0} -> {:.0}) and is kept", j1.carried_out, j2.carried_out));
                super::discard_rasters(&held, &out.recipe);
                let (mut recipe, mut notes) = (out.recipe, out.notes);
                Self::note(&mut recipe, &mut notes, &j2);
                push(&mut recipe, &mut notes, Note::new(keys::STATEMENT_REVISED, scores(&j1, &j2)));
                (recipe, verdict_of(&j2), notes)
            }
            Ok((out, j2)) => {
                // WHY it lost, as `bettered_by` decided: the technical gate
                // (the revision failed it and the first did not) — its defect
                // named — or a score that was not higher.
                let failed_gate = j1.technical_ok && !j2.technical_ok;
                let defect = j2.defects.clone().unwrap_or_else(|| "a technical defect the check did not name".into());
                (self.say)(&if failed_gate {
                    format!(
                        "the revision carried the instruction to {:.0} (the first {:.0}) but failed the technical check ({defect}); the first develop is kept",
                        j2.carried_out, j1.carried_out
                    )
                } else {
                    format!(
                        "the revision's instruction score was not higher ({:.0} -> {:.0}); the first develop is kept",
                        j1.carried_out, j2.carried_out
                    )
                });
                super::discard_rasters(&out.recipe, &held);
                Self::note(&mut held, &mut held_notes, &j1);
                let note = if failed_gate {
                    let mut args = scores(&j1, &j2);
                    args.push(("defects", defect));
                    Note::new(keys::STATEMENT_REVISION_DEFECT, args)
                } else {
                    Note::new(keys::STATEMENT_REVISION_NOT_KEPT, scores(&j1, &j2))
                };
                push(&mut held, &mut held_notes, note);
                (held, verdict_of(&j1), held_notes)
            }
            Err(e) => {
                Self::note(&mut held, &mut held_notes, &j1);
                push(&mut held, &mut held_notes, Note::new(keys::STATEMENT_REVISION_FAILED, vec![("e", crate::rationale::error_line(&e))]));
                (held, verdict_of(&j1), held_notes)
            }
        }
    }
}

#[cfg(test)]
#[path = "develop_tests.rs"]
mod tests;

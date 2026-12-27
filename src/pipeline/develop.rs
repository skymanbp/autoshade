//! How the analysis answers: AI Analyze and AI adjust are ONE mechanism that
//! EDITS THE CONTROLS (owner's ruling, 2026-11-22) — the only difference is
//! the start: the photograph's initial develop, or the variant's current
//! recipe ([`super::edit`]).
//!
//! The model answers control edits and the look each area or mask it touched
//! should have; the engine lays them on the start, renders, measures and
//! doses them locally. Then the INSTRUCTION judge
//! ([`crate::advisor::judge_instruction`]) checks first whether the develop
//! carried the whole instruction out — the typed words or the adjust
//! request, the references in words, numbers and (opted in) pictures — with
//! the engine's own reading of how far each area moved toward its target,
//! and separately for technical defects. At most [`EDIT_REVISION_ROUNDS`]
//! revision rounds, each the same edit started from the best develop so far
//! with the check of that develop (a round judged no better is thrown away
//! and the next starts again from the best; the rounds stop when a check
//! accepts or a round cannot be made); the hint's
//! parts bind the revision's goals, and a revision is kept only when its
//! check — the best develop so far shown beside it — judges it the better
//! of the two; the develop delivered is the best, with the verdict of the
//! check that saw it (one that accepts a revision no better than the best
//! accepts the best). The develop is
//! delivered whatever the verdict
//! ([`lands_whatever_the_verdict`]). At most [`EDIT_MAX_CALLS`]
//! analysis-model calls; no reverse fit.
//!
//! Where the edit path cannot run (a develop on generated pixels, the
//! analysis model not set up) or its first round fails, the older controls
//! chain ([`super::produce_recipe`]) answers and one note says why.

use std::path::Path;

use anyhow::Result;

use super::edit::{EditOutcome, EditSession, EditTools};
use super::{GradeRequest, Guide};
use crate::advisor::{Decision, InstructionAsk, InstructionJudgement, Verdict};
use crate::config::Config;
use crate::rationale::{Note, keys};
use crate::recipe::EditRecipe;

/// The most revision rounds one AI edit makes, analysis and adjust alike
/// (the owner's ruling, 2026-11-25): each starts from the best develop so
/// far and is given the check of that develop (and, after a round judged no
/// better, what that attempt did and why); the rounds stop early when a
/// check accepts or a round cannot be made.
pub const EDIT_REVISION_ROUNDS: usize = 3;

/// The most analysis-model calls one AI edit makes: the edits and their
/// check, and once more each for every revision round.
pub const EDIT_MAX_CALLS: usize = 2 * (1 + EDIT_REVISION_ROUNDS);

/// Why the edit path cannot run on this develop, or `None` when it can.
///
/// Generated pixels cannot: the look is baked INTO them while the develop is
/// saved and re-rendered over them, so there is no initial develop of the
/// photograph to edit from.
fn edit_unavailable(pixels: Option<&Path>, cfg: &Config) -> Option<&'static str> {
    if pixels.is_some() {
        Some("the develop is on generated pixels")
    } else if !cfg.analysis_ready() {
        Some("the analysis model is not set up")
    } else {
        None
    }
}

/// Is this analysis result delivered — saved, applied — whatever its
/// verdict? True for an AI edit: its verdict and critique ride the
/// rationale, and the develop is the answer either way. A controls answer
/// keeps the old rule (only an Accept saves by itself).
pub fn lands_whatever_the_verdict(notes: &[Note]) -> bool {
    notes.iter().any(|n| n.key == keys::EDIT_LOOK)
}

/// The reference library's results — the search the controls chain runs,
/// through the one [`super::references::LibrarySearch`] — and, when the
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
/// (the typed direction, or the adjust request), else the reference
/// library's look, else nothing.
fn instruction_words(direction: Option<&str>, style_look: Option<&str>) -> Option<String> {
    direction
        .map(str::to_string)
        .or_else(|| style_look.map(|s| format!("the look of the photographer's own finished photographs: {s}")))
}

fn verdict_of(j: &InstructionJudgement) -> Verdict {
    Verdict { decision: j.decision.clone(), reasons: vec![j.critique.clone()], revised_hint: j.hint.clone() }
}

/// [`super::produce_recipe`]'s signature, answering through the AI edit:
/// with `base` an ADJUST of that edit, else an analysis from the
/// photograph's initial develop. Where the edit path cannot run, or its first
/// round fails, the controls analysis runs and one note says why.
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
    let tools = EditTools::production(cfg, sink);
    produce_develop_with(raw, pixels, cfg, verbose, guidance, base, req, judge, sink, &tools)
}

/// [`produce_develop`] over explicit [`EditTools`] (the tests' fakes).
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
    tools: &EditTools<'_>,
) -> Result<(EditRecipe, Verdict, Vec<Note>)> {
    let anchored = super::edit::anchored_base(raw, base);
    let base = anchored.as_ref();
    let fallback = |note: Note| -> Result<(EditRecipe, Verdict, Vec<Note>)> {
        let (mut recipe, verdict, mut notes) = super::produce_recipe(raw, pixels, cfg, verbose, guidance, base, req, judge, sink)?;
        if base.is_none() {
            recipe.modules = crate::custom::applied::photo_modules();
        }
        push(&mut recipe, &mut notes, note);
        Ok((recipe, verdict, notes))
    };
    if let Some(why) = edit_unavailable(pixels, cfg) {
        return fallback(Note::new(keys::EDIT_UNAVAILABLE, vec![("why", why.to_string())]));
    }
    let direction = match req.guide {
        Guide::Library => None,
        Guide::Direction => guidance.filter(|g| !g.trim().is_empty()),
    };
    let say = |s: &str| {
        if verbose {
            println!("ai edit: {s}");
        }
    };
    let done = with_references(raw, cfg, &req, sink, |hits, gap| -> Result<_> {
        let style_look = crate::library::look_summary(hits);
        let session = EditSession::prepare(raw, cfg, &req, direction, hits, base, tools)?;
        let ctx = Checked { raw, cfg, req: &req, direction, style_look: style_look.as_deref(), adjusting: base.is_some(), tools, say: &say };
        let (mut recipe, verdict, mut notes) = ctx.edited(&session, judge)?;
        if let Some(note) = gap {
            push(&mut recipe, &mut notes, note);
        }
        Ok((recipe, verdict, notes))
    });
    match done {
        Ok(done) => Ok(done),
        Err(e) => fallback(Note::new(keys::EDIT_FAILED, vec![("e", crate::rationale::error_line(&e))])),
    }
}

/// [`produce_develop`] guided by reference photographs the photographer
/// NAMED ([`super::edit::named`]): the AI edit with those references in place
/// of the library's, the library not searched, at the calls an edit without
/// references makes. Where the edit path cannot run, or its first round
/// fails, the develop fails and says why: the controls chain cannot take the
/// named photographs, and answering without them would drop what was asked.
#[allow(clippy::too_many_arguments)]
pub fn produce_develop_named(
    raw: &Path,
    pixels: Option<&Path>,
    cfg: &Config,
    guidance: Option<&str>,
    base: Option<&EditRecipe>,
    req: GradeRequest,
    judge: bool,
    sink: &dyn crate::diag::Sink,
    named: &[super::edit::named::NamedReference],
) -> Result<(EditRecipe, Verdict, Vec<Note>)> {
    let tools = EditTools::production(cfg, sink);
    produce_develop_named_with(raw, pixels, cfg, guidance, base, req, judge, &tools, named)
}

/// [`produce_develop_named`] over explicit [`EditTools`] (the tests' fakes).
#[allow(clippy::too_many_arguments)]
pub(crate) fn produce_develop_named_with(
    raw: &Path,
    pixels: Option<&Path>,
    cfg: &Config,
    guidance: Option<&str>,
    base: Option<&EditRecipe>,
    req: GradeRequest,
    judge: bool,
    tools: &EditTools<'_>,
    named: &[super::edit::named::NamedReference],
) -> Result<(EditRecipe, Verdict, Vec<Note>)> {
    if let Some(why) = edit_unavailable(pixels, cfg) {
        anyhow::bail!("the AI edit, the one answer that takes reference photos, cannot run: {why}");
    }
    let anchored = super::edit::anchored_base(raw, base);
    let base = anchored.as_ref();
    let direction = guidance.filter(|g| !g.trim().is_empty());
    let session = super::edit::named::session(raw, cfg, &req, direction, named, base, tools)?;
    let ctx = Checked { raw, cfg, req: &req, direction, style_look: None, adjusting: base.is_some(), tools, say: &|_: &str| {} };
    ctx.edited(&session, judge)
}

/// The first round's develop delivered unchecked (the check switched off).
fn unchecked(first: EditOutcome) -> (EditRecipe, Verdict, Vec<Note>) {
    let EditOutcome { recipe: mut held, notes: mut held_notes, .. } = first;
    push(&mut held, &mut held_notes, Note::plain(keys::EDIT_NOT_CHECKED));
    let verdict = Verdict {
        decision: Decision::Revise,
        reasons: vec!["the AI edit was not checked against the instruction".into()],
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
    adjusting: bool,
    tools: &'a EditTools<'a>,
    say: &'a dyn Fn(&str),
}

impl Checked<'_> {
    /// The first round on `session`, then, with `judge`, the instruction
    /// check and the revision rounds ([`Self::judged`]); without, the first
    /// round's develop unchecked.
    fn edited(&self, session: &EditSession<'_>, judge: bool) -> Result<(EditRecipe, Verdict, Vec<Note>)> {
        (self.say)("the control edits, rendered, measured and dosed");
        let first = session.round(None)?;
        Ok(if judge { self.judged(session, first) } else { unchecked(first) })
    }

    fn render(&self, r: &EditRecipe) -> Result<Vec<u8>> {
        jpeg(&(self.tools.render)(self.raw, r)?)
    }

    /// The instruction check of `after` (rendered, `after_jpeg`) against
    /// IMAGE 1 `before`, with the whole instruction and the engine's reading;
    /// on a revision's check, `first` (the first develop) beside them.
    fn check(&self, session: &EditSession<'_>, before: &[u8], after_jpeg: &[u8], reading: &str, first: Option<&[u8]>) -> Result<InstructionJudgement> {
        let instruction = instruction_words(self.direction, self.style_look);
        let (references, pictures) = session.judge_references();
        Ok(crate::advisor::judge_instruction(
            self.cfg,
            &InstructionAsk {
                before,
                after: after_jpeg,
                instruction: instruction.as_deref(),
                adjusting: self.adjusting,
                strength: self.req.strength,
                references: references.as_deref(),
                reference_images: &pictures,
                reading: Some(reading).filter(|r| !r.is_empty()),
                first,
            },
        )?)
    }

    /// The check of round `round` in the diagnostic dump, beside that
    /// round's edits (`round-N/edit-check.json`): the verdict, the hint in
    /// words and in parts, and on a revision the comparison — so both rounds'
    /// verdicts and hints can be read afterwards.
    fn save_check(&self, round: usize, j: &InstructionJudgement) {
        let Some(dir) = &self.tools.dump else { return };
        let json = serde_json::json!({
            "carried_out": j.carried_out,
            "technical_ok": j.technical_ok,
            "defects": j.defects,
            "score": j.score,
            "decision": format!("{:?}", j.decision).to_lowercase(),
            "critique": j.critique,
            "hint": j.hint,
            "hint_points": j.hint_parts.iter().map(|p| serde_json::json!({"area": p.area, "point": crate::advisor::HINT_POINTS[p.point], "way": p.way})).collect::<Vec<_>>(),
            "better_than_first": j.better_than_first,
        });
        let dir = dir.join(format!("round-{round}"));
        let written = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join("edit-check.json"), serde_json::to_string_pretty(&json).unwrap_or_default()));
        if let Err(e) = written {
            crate::diag::Diag::about(crate::diag::stderr(), self.raw).warn(format!("the AI edit check could not be written to the dump ({e})"));
        }
    }

    fn note(recipe: &mut EditRecipe, notes: &mut Vec<Note>, j: &InstructionJudgement) {
        push(recipe, notes, Note::new(keys::EDIT_JUDGE, vec![("score", format!("{:.0}", j.score)), ("critique", j.critique.clone())]));
        if let (false, Some(d)) = (j.technical_ok, &j.defects) {
            push(recipe, notes, Note::new(keys::EDIT_DEFECT, vec![("defects", d.clone())]));
        }
    }

    /// The instruction check of the first round's develop and, while the
    /// best develop so far is not accepted, up to [`EDIT_REVISION_ROUNDS`]
    /// revision rounds: each the same edit started from the BEST develop so
    /// far (`EditSession::continued`), given the check of THAT develop, and
    /// itself checked beside it. A revision becomes the best only when its
    /// check judges it the better of the two (the scores are only reported);
    /// one judged no better is thrown away, and the next round starts again
    /// from the best, told what that attempt changed and why it was no
    /// better. The rounds stop when a check accepts, when a round cannot be
    /// made, or when they are used up. The best is delivered with the
    /// verdict of the check that saw it — one that accepts a revision no
    /// better than the best accepts the best. Never fails: a check or a
    /// revision that cannot be made leaves the develop it has, and a note
    /// says so.
    fn judged(&self, session: &EditSession<'_>, first: EditOutcome) -> (EditRecipe, Verdict, Vec<Note>) {
        let EditOutcome { recipe: mut held, notes: mut held_notes, reading, short, .. } = first;
        // IMAGE 1 of every check: the start — the photograph's initial
        // develop, or the edit as it was before the request.
        let checked = (|| -> Result<(Vec<u8>, Vec<u8>, InstructionJudgement)> {
            let before = self.render(session.start())?;
            let after = self.render(&held)?;
            let j = self.check(session, &before, &after, &reading, None)?;
            Ok((before, after, j))
        })();
        let (before, after, j1) = match checked {
            Ok(c) => c,
            Err(e) => {
                let e = crate::rationale::error_line(&e);
                push(&mut held, &mut held_notes, Note::new(keys::JUDGE_UNAVAILABLE, vec![("e", e.clone())]));
                let verdict = Verdict {
                    decision: Decision::Revise,
                    reasons: vec![format!("the AI edit could not be checked against the instruction ({e})")],
                    revised_hint: None,
                };
                return (held, verdict, held_notes);
            }
        };
        (self.say)(&format!("instruction check {:.0}/100 — {}", j1.score, j1.critique));
        self.save_check(1, &j1);
        let mut best = Best { recipe: held, notes: held_notes, reading, short, jpeg: after, check: j1 };
        // What each round came to, in order, for the rationale.
        let mut outcomes: Vec<Note> = Vec::new();
        // The verdict delivered when it is not the best's own check's.
        let mut verdict = None;
        // The session the next round continues (its dump rounds go on).
        let mut last: Option<EditSession<'_>> = None;
        // The last attempt, when it was judged no better and thrown away: its
        // edits as answered and the reviewer's reason. A round that stopped
        // the loop here left rounds unused (a city night stopped at round 2
        // with a timid teal and lost its blind comparison, round 24).
        let mut discarded: Option<(String, String)> = None;
        for round in 1..=EDIT_REVISION_ROUNDS {
            // The check is the one authority for the verdict: an accepted
            // develop is delivered as it is, whatever the dose's reading
            // says (a revision forced on an accepted develop replaced an 86
            // with an 84 the check had sent back — 2026-11-24).
            if best.check.decision == Decision::Accept {
                break;
            }
            (self.say)(&format!(
                "revision round {round} of at most {EDIT_REVISION_ROUNDS}: the control edits from the best develop so far, with its check's findings and the measured shortfall"
            ));
            let from_check = best.check.hint.clone().or_else(|| best.check.defects.clone());
            let measured = (!best.short.is_empty()).then(|| format!("Measured after the dose: {}.", best.short));
            let hint = [from_check, measured].into_iter().flatten().collect::<Vec<_>>().join(" ");
            let base = last.as_ref().unwrap_or(session);
            let tried = (|| -> Result<(EditSession<'_>, EditOutcome, Vec<u8>, InstructionJudgement)> {
                let rev = crate::advisor::edits::EditRevision {
                    discarded: discarded.as_ref().map(|(edits, why)| crate::advisor::edits::Discarded { edits, why }),
                    progress: &best.reading,
                    critique: &best.check.critique,
                    hint: Some(hint.as_str()).filter(|h| !h.is_empty()),
                    parts: &best.check.hint_parts,
                };
                let next = base.continued(&best.recipe)?;
                let out = next.round(Some(rev))?;
                let jpeg = self.render(&out.recipe)?;
                // The revision's check sees the best develop so far beside
                // it, and says which of the two carries the instruction out
                // better.
                let j = self.check(session, &before, &jpeg, &out.reading, Some(&best.jpeg))?;
                self.save_check(round + 1, &j);
                Ok((next, out, jpeg, j))
            })();
            let scores = |j: &InstructionJudgement| {
                vec![("round", round.to_string()), ("score1", format!("{:.0}", best.check.score)), ("score2", format!("{:.0}", j.score))]
            };
            match tried {
                Ok((next, out, jpeg, j)) if j.beats_first() => {
                    (self.say)(&format!(
                        "the check judged revision {round} better than the best develop so far ({:.0} -> {:.0}); it is kept",
                        best.check.score, j.score
                    ));
                    outcomes.push(Note::new(keys::EDIT_REVISED, scores(&j)));
                    best = Best { recipe: out.recipe, notes: out.notes, reading: out.reading, short: out.short, jpeg, check: j };
                    discarded = None;
                    last = Some(next);
                }
                Ok((next, out, _, j)) => {
                    // Not judged the better of the two; named with the
                    // technical defect the revision has and the best had
                    // not. The best is delivered with the verdict of the
                    // check that saw BOTH: one that accepts the revision and
                    // finds it no better accepts the best as well (the
                    // aurora of 2026-11-24: revise at the first look, accept
                    // at the second, "no better").
                    if j.decision == Decision::Accept {
                        verdict = Some(Verdict { decision: Decision::Accept, reasons: vec![j.critique.clone()], revised_hint: None });
                    }
                    let failed_gate = best.check.technical_ok && !j.technical_ok;
                    let defect = j.defects.clone().unwrap_or_else(|| "a technical defect the check did not name".into());
                    (self.say)(&if failed_gate {
                        format!(
                            "the check did not judge revision {round} better ({:.0} -> {:.0}) and named a technical defect in it ({defect}); the best develop so far is kept",
                            best.check.score, j.score
                        )
                    } else {
                        format!("the check did not judge revision {round} better ({:.0} -> {:.0}); the best develop so far is kept", best.check.score, j.score)
                    });
                    outcomes.push(if failed_gate {
                        let mut args = scores(&j);
                        args.push(("defects", defect));
                        Note::new(keys::EDIT_REVISION_DEFECT, args)
                    } else {
                        Note::new(keys::EDIT_REVISION_NOT_KEPT, scores(&j))
                    });
                    if verdict.is_some() {
                        break;
                    }
                    // Thrown away; the next round starts again from the best,
                    // told what this attempt did and why it was no better.
                    discarded = Some((out.answered, j.critique));
                    last = Some(next);
                }
                Err(e) => {
                    outcomes.push(Note::new(keys::EDIT_REVISION_FAILED, vec![("round", round.to_string()), ("e", crate::rationale::error_line(&e))]));
                    break;
                }
            }
        }
        let Best { mut recipe, mut notes, check, .. } = best;
        Self::note(&mut recipe, &mut notes, &check);
        for n in outcomes {
            push(&mut recipe, &mut notes, n);
        }
        (recipe, verdict.unwrap_or_else(|| verdict_of(&check)), notes)
    }
}

/// The best develop so far in the revision rounds: its recipe and notes,
/// its reading and shortfall (what the next round is told), its render (the
/// next check's IMAGE 3) and the check that saw it.
struct Best {
    recipe: EditRecipe,
    notes: Vec<Note>,
    reading: String,
    short: String,
    jpeg: Vec<u8>,
    check: InstructionJudgement,
}

#[cfg(test)]
#[path = "develop_tests.rs"]
mod tests;

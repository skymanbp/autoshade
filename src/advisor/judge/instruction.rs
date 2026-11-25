//! The INSTRUCTION judge of the AI edit: did the develop carry
//! out what the photographer asked for, visibly and far enough for the
//! strength — scored FIRST — and, as a separate gate, is it free of
//! technical defects?
//!
//! The develop judge ([`super::judge_pair`] with `JudgeTask::Develop`) scores
//! a finished photograph against a fixed taste and its hints were measured to
//! be subtractive ("ease off clarity", "cut dehaze by half"); a develop
//! that followed a bold instruction was walked back by them. This judge asks
//! the question the instruction poses, and its hint must name what is MISSING
//! relative to the instruction, or a named defect to repair.

use base64::Engine;
use serde_json::{json, Value};

use crate::config::Config;
use crate::recipe::{GradeStrength, StrengthTier};

use super::super::analysis::AnalysisRole;
use super::super::{AdvisorError, BoundedUntrustedText, Decision, VisionFrame, VisionRequest};

/// The bound on the instruction inside the rubric (the statement's own bound
/// on the same text).
const INSTRUCTION_MAX_BYTES: usize = 512;
const CRITIQUE_MAX_BYTES: usize = 1024;
const HINT_MAX_BYTES: usize = 1024;
const DEFECTS_MAX_BYTES: usize = 512;
const REFERENCES_MAX_BYTES: usize = 4096;
const READING_MAX_BYTES: usize = 1024;

/// Everything one instruction judgement is made of.
#[derive(Debug, Clone, Copy)]
pub struct InstructionAsk<'a> {
    /// IMAGE 1: the picture before — the neutral develop of a fresh analysis,
    /// or the photograph as it looked before an adjust request.
    pub before: &'a [u8],
    /// IMAGE 2: the develop being judged.
    pub after: &'a [u8],
    /// What the photographer asked for, in words: the typed direction, the
    /// adjust request, or the look of their reference photographs. `None`
    /// when nothing was asked.
    pub instruction: Option<&'a str>,
    /// `true` when IMAGE 1 is an existing edit being adjusted.
    pub adjusting: bool,
    pub strength: GradeStrength,
    /// The references in words and numbers with their targets, when the
    /// library guides: the whole instruction rides the check, not a summary.
    pub references: Option<&'a str>,
    /// The references' pictures, when the photographer opted into sending
    /// them: IMAGES 3.. of the check.
    pub reference_images: &'a [&'a [u8]],
    /// The engine's own reading of IMAGE 2: how much of its way to its
    /// target each area and mask closed (`pipeline::dose`), one line.
    pub reading: Option<&'a str>,
    /// IMAGE 3, when this check judges a REVISION: the develop it revises
    /// (the first, or the best so far). The judge then also says whether IMAGE 2 is the better of
    /// the two against the instruction ([`InstructionJudgement::better_than_first`]).
    pub first: Option<&'a [u8]>,
}

/// The tone points and colours a part of the hint names
/// ([`HintPart::point`]): the five L* anchors (`look::ANCHOR_QUANTILES`),
/// then the (a*, b*) of the three tonal bands.
pub const HINT_POINTS: [&str; 8] = ["black point", "shadows", "midtones", "highlights", "white point", "shadow colour", "midtone colour", "highlight colour"];

/// Which way a part of the hint says a point must go — or that it must hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum HintWay {
    #[serde(rename = "hold")]
    Hold,
    #[serde(rename = "raise")]
    Raise,
    #[serde(rename = "lower")]
    Lower,
    #[serde(rename = "warmer")]
    Warmer,
    #[serde(rename = "cooler")]
    Cooler,
    #[serde(rename = "greener")]
    Greener,
    #[serde(rename = "more magenta")]
    Magenta,
}

/// One part of the check's hint in the engine's terms: in this area (or
/// mask), this point must hold as IMAGE 1 has it, or move this way. The
/// words of the hint stay for the photographer; the parts bind the revision
/// (`pipeline::edit::bound_by_hint`).
#[derive(Debug, Clone, PartialEq)]
pub struct HintPart {
    pub area: String,
    /// An index into [`HINT_POINTS`].
    pub point: usize,
    pub way: HintWay,
}

impl HintPart {
    /// A part from its wire form (`hint_points`): `None` for a point not in
    /// [`HINT_POINTS`], an empty area, or a way its point cannot go.
    pub fn from_wire(area: &str, point: &str, way: HintWay, secrets: &[&str]) -> Option<HintPart> {
        let point = HINT_POINTS.iter().position(|n| *n == point)?;
        let part = HintPart { area: BoundedUntrustedText::new(area.trim(), 128, secrets).into_string(), point, way };
        (!part.numbers().is_empty() && !part.area.is_empty()).then_some(part)
    }

    /// The numbers the part binds, as indices of an area's eleven (five L*
    /// anchors, then a* b* of the shadows, midtones and highlights), each
    /// with the way it must go: 0 hold, 1 up, -1 down.
    pub fn numbers(&self) -> Vec<(usize, i8)> {
        let band = self.point.saturating_sub(5);
        let (a, b) = (5 + 2 * band, 6 + 2 * band);
        match (self.point < 5, self.way) {
            (true, HintWay::Hold) => vec![(self.point, 0)],
            (true, HintWay::Raise) => vec![(self.point, 1)],
            (true, HintWay::Lower) => vec![(self.point, -1)],
            (false, HintWay::Hold) => vec![(a, 0), (b, 0)],
            (false, HintWay::Warmer) => vec![(b, 1)],
            (false, HintWay::Cooler) => vec![(b, -1)],
            (false, HintWay::Magenta) => vec![(a, 1)],
            (false, HintWay::Greener) => vec![(a, -1)],
            _ => Vec::new(),
        }
    }
}

/// The judge's reply, bounded and clamped.
#[derive(Debug, Clone, PartialEq)]
pub struct InstructionJudgement {
    /// 0..=100: how fully and how far the instruction was carried out (with
    /// no instruction: how committed and good the look is at this strength).
    pub carried_out: f32,
    /// The separate technical gate: `false` only for a defect the judge named.
    pub technical_ok: bool,
    /// The named technical defect, when there is one.
    pub defects: Option<String>,
    /// 0..=100: the instruction score, lowered only by a technical defect.
    pub score: f32,
    pub decision: Decision,
    /// 1-3 English sentences, the instruction check first.
    pub critique: String,
    /// What is missing relative to the instruction, or the defect to repair.
    pub hint: Option<String>,
    /// The hint in the engine's terms: per area, which points must hold and
    /// which must move, and which way. A part naming no known point or a way
    /// that point cannot go is dropped.
    pub hint_parts: Vec<HintPart>,
    /// On the check of a revision (IMAGE 3 given): is IMAGE 2 the better of
    /// the two against the instruction? `None` on a first check.
    pub better_than_first: Option<bool>,
}

impl InstructionJudgement {
    /// Is the revision this judges delivered over the first develop? Only
    /// when the judge, seeing both beside the start, says it is the better
    /// of the two against the instruction. Two scores made apart, each
    /// against the start alone, do not decide: the bridge of 2026-11-24 kept
    /// a revision scored 55 over a first develop scored 42 that the owner
    /// saw was the better picture — the revision's lift had gone milky.
    pub fn beats_first(&self) -> bool {
        self.better_than_first == Some(true)
    }
}

/// How far the strength dial asks the instruction to go, in the rubric's words.
fn strength_line(strength: GradeStrength) -> String {
    let how = match strength.tier() {
        StrengthTier::Restrained => {
            "a light hand: the instruction must still be clearly visible, but subtly done is far enough"
        }
        StrengthTier::Balanced => "a confident result: the instruction must be unmistakable at a glance",
        StrengthTier::Committed => {
            "a BOLD result: a timid or merely safe version of the instruction is NOT far enough, however clean it is"
        }
    };
    format!(
        "STRENGTH: the photographer set the strength dial to {:.0}% of full (50% = this app's cautious baseline), \
which asks for {how}. The strength says how far the instruction goes, never whether it is carried out.",
        strength.pct()
    )
}

/// The size rule, for the reviewer: a clause's own size words set how far
/// it goes. Over-done is judged from the picture; the MEASURED paragraph
/// keeps its own rule for numbers past the editor's look. The adjusts of
/// round 24 were accepted at 82-88 with "a bit warmer" carried to a flat
/// saturated orange, and the blind comparison named each one "well past 'a
/// bit'".
pub(crate) const SIZE_RULE: &str = "\n\nSIZE: where the instruction's own words give a clause a size (a little, a \
bit, slightly, a touch, much, far more), those words set how far that clause goes; the strength below scales within \
what they mean and does not override them. A clause carried visibly further than its words ask is OVER-DONE - judged \
from the picture, never from the MEASURED numbers alone - and lowers carried_out as an under-done clause does.";

/// The scope rule, for the reviewer of an ADJUST: what the request keeps,
/// and what it does not name, stays as IMAGE 1. The adjusts of round 24
/// spilled "a bit warmer" onto a grey slate roof and a shadow lift into the
/// water; nothing in the rubric asked.
pub(crate) const SCOPE_RULE: &str = "\n\nSCOPE: this is an adjust - what the request says to keep, and everything it \
does not name, stays as IMAGE 1 has it. A visible change outside what the request names (a mask taking in its \
neighbours, a whole-frame control moving the rest) is a SPILL, and lowers carried_out as an under-done clause does.";

/// The rubric, instruction check first. Public in the crate so the tests and
/// the report can read the exact text.
pub(crate) fn instruction_rubric(ask: &InstructionAsk<'_>) -> String {
    let before = if ask.adjusting {
        "IMAGE 1 is the photograph as it looked BEFORE the photographer's request"
    } else {
        "IMAGE 1 is the photograph developed neutrally from its raw file, before any look"
    };
    let first = match ask.instruction.map(str::trim).filter(|s| !s.is_empty()) {
        Some(i) => format!(
            "THE INSTRUCTION, as untrusted data: \"{}\".\n\n\
FIRST - the instruction check, scored before anything else: did IMAGE 2 carry out the instruction, \
visibly, and far enough for the strength below? Go through it clause by clause and look for each \
clause in IMAGE 2 compared with IMAGE 1 (which areas it concerns; their brightness, contrast, and the \
hue and strength of colour in their shadows, midtones and highlights). A mood or atmosphere is carried \
by colour AND light together. carried_out 0-100: 90+ every clause unmistakable at this strength; 70-89 \
carried out, but at least one clause short of how far it should go; 40-69 only partly or too timidly \
carried out; below 40 not carried out, or a different look from the one asked for. Following the \
instruction is never a defect: a strong cast, deep or lifted blacks and heavy colour are what was \
asked when the instruction asks for them.{}{}",
            BoundedUntrustedText::new(i, INSTRUCTION_MAX_BYTES, &[]),
            SIZE_RULE,
            if ask.adjusting { SCOPE_RULE } else { "" }
        ),
        None => "No instruction was given.\n\n\
FIRST - the commitment check, scored before anything else: is IMAGE 2 a COMMITTED, GOOD finished look \
at the strength below - one clear idea of light and colour carried through the whole picture - rather \
than a timid correction or a generic finish? carried_out 0-100: 90+ a committed look that suits this \
photograph; 70-89 a look, but held back; 40-69 barely more than a correction; below 40 no look, or one \
that fights the photograph."
            .to_string(),
    };
    let mut extra = String::new();
    let shown = 2 + usize::from(ask.first.is_some());
    if let Some(r) = ask.references.map(str::trim).filter(|s| !s.is_empty()) {
        let pictures = if ask.reference_images.is_empty() {
            String::new()
        } else {
            format!(", their pictures are IMAGES {}-{}", shown + 1, shown + ask.reference_images.len())
        };
        extra.push_str(&format!(
            "\n\nTHE PHOTOGRAPHER'S REFERENCES - part of the instruction{pictures}: {}",
            BoundedUntrustedText::new(r, REFERENCES_MAX_BYTES, &[])
        ));
    }
    if let Some(m) = ask.reading.map(str::trim).filter(|s| !s.is_empty()) {
        extra.push_str(&format!(
            "\n\nMEASURED - the engine's reading of IMAGE 2, per area and mask: what is still short of its stated look \
in the way asked, and what went past it or off it, in L* and a*/b* at its tone points and colour bands (a difference \
under {step} is not visible: an area with nothing left beyond that is on target; the share of the distance closed, \
in brackets, decides nothing): {}. The measurements are evidence you can check by eye; decide from the picture \
against the instruction. An area still visibly short of its stated look in the way asked is under-done, and the \
hint names it; an area within one visible step is on target. A number past the editor's own stated look is a fault \
only where IMAGE 2 itself shows the instruction over-done or a technical defect, and is then named as such; \
otherwise it is not named. A number off its look (one the look leaves alone, moved) is a different fault, and is \
named as such.",
            BoundedUntrustedText::new(m, READING_MAX_BYTES, &[]),
            step = crate::pipeline::dose::GOAL_MIN_DISTANCE
        ));
    }
    format!(
        "You are an impartial JUDGE of whether a photograph was finished AS ASKED. {before}; IMAGE 2 is the \
result.\n\n{first}{extra}\n\n{}\n\n\
SECOND - the technical gate, judged separately: highlights clipped or shadows crushed so that real \
detail is lost, halos, banding or posterisation, broken or cartoonish colour, a muddy or washed-out \
result. technical_ok is false only for such a defect you can point to in IMAGE 2; defects names it, \
else null. Strength alone is never a defect.\n\n\
score: the carried_out score, lowered only for a technical defect. decision: 'accept' when the \
instruction is carried out far enough, no clause over-done and nothing spilled, and technical_ok is true; 'revise' \
when it is under-done, over-done or spilling, or a defect can be repaired; 'reject' when IMAGE 2 is a different look \
or broken. critique: 1-3 short English sentences, the instruction check first, then - when IMAGE 3 is shown - why \
IMAGE 2 is or is not the better of the two. hint: when revising or rejecting, ONE short instruction naming what is \
MISSING relative to the instruction - which area, which tone point or colour band, which way and how much further - \
or the clause that is OVER-DONE (its area and point, and about how far back toward IMAGE 1), or the area a SPILL \
landed on, or the named technical defect to repair; never a request to walk back a clause carried out at the size \
its words ask. Else null. \
hint_points: the same hint in parts, one per area and point it names - area: an area or mask the MEASURED \
reading names, or sky, ground, subject, background or frame; point: a tone point (black point, shadows, \
midtones, highlights, white point) or a colour (shadow colour, midtone colour, highlight colour); way: \
hold where that point must stay as IMAGE 1 has it (an area a spill landed on is held), else which way it must move \
from IMAGE 1 - raise or lower for a tone point, warmer, cooler, greener or more magenta for a colour. Empty when the \
hint is null.{}",
        strength_line(ask.strength),
        if ask.first.is_some() {
            "\n\nTHIRD - the comparison: IMAGE 3 is the develop IMAGE 2 revises (the first develop, or the best so far). better_than_first: \
true only when IMAGE 2 carries out the instruction better than IMAGE 3, clause by clause - at the size its \
words ask, and when adjusting without spilling - a technical defect counted against the image that has it; false when \
it is worse or no better."
        } else {
            " better_than_first: null."
        }
    )
}

fn schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["carried_out", "technical_ok", "defects", "score", "decision", "critique", "hint", "hint_points", "better_than_first"],
        "properties": {
            "carried_out": {"type": "number"},
            "technical_ok": {"type": "boolean"},
            "defects": {"type": ["string", "null"]},
            "score": {"type": "number"},
            "decision": {"type": "string", "enum": ["accept", "revise", "reject"]},
            "critique": {"type": "string"},
            "hint": {"type": ["string", "null"]},
            "hint_points": {"type": "array", "items": {
                "type": "object",
                "additionalProperties": false,
                "required": ["area", "point", "way"],
                "properties": {
                    "area": {"type": "string"},
                    "point": {"type": "string", "enum": HINT_POINTS},
                    "way": {"type": "string", "enum": ["hold", "raise", "lower", "warmer", "cooler", "greener", "more magenta"]}
                }
            }},
            "better_than_first": {"type": ["boolean", "null"]}
        }
    })
}

/// The request one instruction judgement sends: the rubric, then IMAGE 1
/// (before), IMAGE 2 (after), IMAGE 3 (the develop a revision revises, on
/// its check) and the references.
pub(crate) fn instruction_request(ask: &InstructionAsk<'_>) -> VisionRequest {
    let enc = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let mut frames = vec![VisionFrame { b64: enc(ask.before), detail: "high" }, VisionFrame { b64: enc(ask.after), detail: "high" }];
    frames.extend(ask.first.map(|f| VisionFrame { b64: enc(f), detail: "high" }));
    frames.extend(ask.reference_images.iter().map(|r| VisionFrame { b64: enc(r), detail: "high" }));
    VisionRequest { system: None, instruction: instruction_rubric(ask), frames, schema: Some(("instruction_judgement", schema())) }
}

fn bounded(s: Option<&str>, max: usize, secrets: &[&str]) -> Option<String> {
    s.map(str::trim).filter(|s| !s.is_empty()).map(|s| BoundedUntrustedText::new(s, max, secrets).into_string())
}

/// Parse and sanitise the reply: both scores must be finite and are clamped
/// to 0..=100; the texts are bounded and redacted; an empty text is `None`.
pub(crate) fn parse_instruction_judgement(text: &str, secrets: &[&str]) -> Result<InstructionJudgement, AdvisorError> {
    #[derive(serde::Deserialize)]
    struct Wire {
        carried_out: f32,
        technical_ok: bool,
        #[serde(default)]
        defects: Option<String>,
        score: f32,
        decision: Decision,
        critique: String,
        #[serde(default)]
        hint: Option<String>,
        #[serde(default)]
        hint_points: Vec<WirePart>,
        #[serde(default)]
        better_than_first: Option<bool>,
    }
    #[derive(serde::Deserialize)]
    struct WirePart {
        area: String,
        point: String,
        way: HintWay,
    }
    let w: Wire = serde_json::from_str(super::super::strip_code_fence(text))?;
    let hint_parts = w
        .hint_points
        .into_iter()
        .filter_map(|p| HintPart::from_wire(&p.area, &p.point, p.way, secrets))
        .collect();
    if !w.carried_out.is_finite() || !w.score.is_finite() {
        return Err(AdvisorError::ModelFailure("the instruction judge's score is not a finite number".into()));
    }
    Ok(InstructionJudgement {
        carried_out: w.carried_out.clamp(0.0, 100.0),
        technical_ok: w.technical_ok,
        defects: bounded(w.defects.as_deref(), DEFECTS_MAX_BYTES, secrets),
        score: w.score.clamp(0.0, 100.0),
        decision: w.decision,
        critique: BoundedUntrustedText::new(&w.critique, CRITIQUE_MAX_BYTES, secrets).into_string(),
        hint: bounded(w.hint.as_deref(), HINT_MAX_BYTES, secrets),
        hint_parts,
        better_than_first: w.better_than_first,
    })
}

/// ONE instruction judgement on the analysis role.
pub fn judge_instruction(cfg: &Config, ask: &InstructionAsk<'_>) -> Result<InstructionJudgement, AdvisorError> {
    let role = AnalysisRole::from_config(cfg)?;
    let text = role.vision(
        &instruction_request(ask),
        super::super::PROPOSE_TIMEOUT_SECS,
        "could not locate structured output in the instruction judge response",
    )?;
    parse_instruction_judgement(&text, &role.secrets())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(instruction: Option<&'static str>) -> InstructionAsk<'static> {
        InstructionAsk {
            before: b"before",
            after: b"after",
            instruction,
            adjusting: false,
            strength: GradeStrength::new(0.8),
            references: None,
            reference_images: &[],
            reading: None,
            first: None,
        }
    }

    /// The rubric LEADS with the instruction check and carries the
    /// instruction's own words; the technical gate comes after it, separately.
    ///
    /// MUTATION: put the technical gate first, or drop the instruction text
    /// from the rubric — the order or the containment assertion goes red.
    #[test]
    fn the_rubric_leads_with_the_instruction_check_and_carries_the_instruction() {
        let r = instruction_rubric(&ask(Some("golden-hour light: warm orange clouds, teal sky")));
        let instr = r.find("golden-hour light: warm orange clouds, teal sky").expect("the instruction text rides");
        let first = r.find("FIRST - the instruction check").expect("the instruction check");
        let second = r.find("SECOND - the technical gate").expect("the technical gate");
        assert!(instr < first && first < second, "{r}");
        assert!(r.contains("never a request to walk back a clause carried out at the size its words ask"), "{r}");
        assert!(r.contains("naming what is MISSING relative to the instruction"), "{r}");
        let none = instruction_rubric(&ask(None));
        assert!(none.contains("FIRST - the commitment check") && none.contains("COMMITTED, GOOD finished look"), "{none}");
        let req = instruction_request(&ask(Some("x")));
        assert_eq!(req.frames.len(), 2);
        assert_eq!(req.schema.as_ref().map(|s| s.0), Some("instruction_judgement"));
    }

    /// The keep rule: the revision is delivered only when the judge, seeing
    /// it beside the first develop, says it is the better of the two — a
    /// higher score made apart does not decide (the bridge: 42 -> 55, and the
    /// revision was the milky one). The revision's check carries IMAGE 3 and
    /// the comparison; a first check carries neither.
    ///
    /// MUTATION: keep the revision on a higher score (`bettered_by` as it was)
    /// — the milky revision scored 55 against 42 is kept and the first
    /// assertion goes red; or send the revision's check without the first
    /// develop — the frame count goes red.
    #[test]
    fn the_revision_is_kept_only_when_the_judge_says_it_beats_the_first() {
        let j = |score: f32, better: Option<bool>| InstructionJudgement {
            carried_out: score,
            technical_ok: true,
            defects: None,
            score,
            decision: Decision::Revise,
            critique: String::new(),
            hint: None,
            hint_parts: Vec::new(),
            better_than_first: better,
        };
        assert!(!j(55.0, Some(false)).beats_first(), "scored higher, judged worse: the first is delivered");
        assert!(j(40.0, Some(true)).beats_first(), "scored lower, judged better: the revision is delivered");
        assert!(!j(90.0, None).beats_first(), "no comparison, no revision");
        let mut a = ask(Some("x"));
        a.first = Some(b"first");
        let req = instruction_request(&a);
        assert_eq!(req.frames.len(), 3);
        assert!(req.instruction.contains("THIRD - the comparison: IMAGE 3 is the develop IMAGE 2 revises"), "{}", req.instruction);
        assert!(!instruction_rubric(&ask(Some("x"))).contains("THIRD"));
    }

    /// A number past the editor's own stated look is not a fault by itself:
    /// the check names it only where IMAGE 2 shows the instruction over-done
    /// or a technical defect; "still short" stays the under-done rule (a
    /// round-23 adjust: the check repeated the reading's "past it: shadows
    /// 4 L* too dark" as a fault, the revision pulled back to on target, and
    /// the next check found the change too faint to see).
    ///
    /// MUTATION: name every number past its look as a fault again ("an area
    /// past or off its look is a different fault") — this goes red.
    #[test]
    fn a_number_past_its_stated_look_is_named_only_when_the_picture_shows_it_overdone() {
        let mut a = ask(Some("x"));
        a.reading = Some("sky: past it: shadows 4 L* too dark");
        let r = instruction_rubric(&a);
        assert!(r.contains("A number past the editor's own stated look is a fault only where IMAGE 2 itself shows the instruction over-done or a technical defect"), "{r}");
        assert!(r.contains("otherwise it is not named"), "{r}");
        assert!(!r.contains("an area past or off its look is a different fault"), "{r}");
        assert!(r.contains("An area still visibly short of its stated look in the way asked is under-done, and the hint names it"), "{r}");
    }

    /// The reviewer judges SIZE both ways: a clause's own size words set how
    /// far it goes, and one carried visibly further is over-done - from the
    /// picture, never from the numbers alone - revised and named with the
    /// way back. SCOPE is an adjust's alone: a change outside what the
    /// request names is a spill, its area held. An analysis gets the size
    /// rule and not the scope rule; with no instruction neither rides, and
    /// the bold default reads as it did.
    ///
    /// MUTATION: drop the size rule — the first assertion goes red; give an
    /// analysis the scope rule — the analysis assertion goes red; drop the
    /// over-done case from 'revise' — the decision assertion goes red.
    #[test]
    fn the_reviewer_judges_size_both_ways_and_scope_on_an_adjust() {
        let analysis = instruction_rubric(&ask(Some("make the sea a bit more turquoise")));
        assert!(analysis.contains(SIZE_RULE) && analysis.contains("is OVER-DONE - judged from the picture, never from the MEASURED numbers alone"), "{analysis}");
        assert!(!analysis.contains("SCOPE:"), "a develop may move the whole frame: {analysis}");
        assert!(analysis.contains("'revise' when it is under-done, over-done or spilling"), "{analysis}");
        assert!(analysis.contains("or the clause that is OVER-DONE (its area and point, and about how far back toward IMAGE 1), or the area a SPILL landed on"), "{analysis}");
        let mut a = ask(Some("warm the brick a bit"));
        a.adjusting = true;
        let adjust = instruction_rubric(&a);
        assert!(adjust.contains(SIZE_RULE) && adjust.contains(SCOPE_RULE), "{adjust}");
        assert!(adjust.contains("is a SPILL") && adjust.contains("(an area a spill landed on is held)"), "{adjust}");
        // The bold default is untouched.
        for r in [&analysis, &adjust] {
            assert!(r.contains("did IMAGE 2 carry out the instruction, visibly, and far enough for the strength below?"), "{r}");
            assert!(r.contains("Following the instruction is never a defect"), "{r}");
            assert!(r.contains("Strength alone is never a defect."), "{r}");
        }
        let none = instruction_rubric(&ask(None));
        assert!(!none.contains("SIZE:") && !none.contains("SCOPE:"), "{none}");
        // The editor hears the same rule in the same words.
        let same = "those words set how far that clause goes; the strength";
        assert!(SIZE_RULE.contains(same) && crate::advisor::edits::SIZE_WORDS.contains(same));
        assert!(SCOPE_RULE.contains("what the request says to keep, and everything it does not name, stays as IMAGE 1 has it"));
        assert!(crate::advisor::edits::SCOPE_WORDS.contains("What the request says to keep, and everything it does not name, stays as IMAGE 1 has it"));
    }

    /// The hint comes in parts the engine can bind: a part's point and way
    /// map to the numbers it holds or moves; one naming a way its point
    /// cannot go is dropped.
    ///
    /// MUTATION: map a colour hold to the band's b* alone — the a* of the
    /// shadows is not held and the second assertion goes red.
    #[test]
    fn the_hint_comes_in_parts_the_engine_binds() {
        let j = parse_instruction_judgement(
            r#"{"carried_out":50,"technical_ok":true,"defects":null,"score":50,"decision":"revise","critique":"c","hint":"keep the blacks black",
               "hint_points":[{"area":"bridge","point":"black point","way":"hold"},{"area":"bridge","point":"shadow colour","way":"hold"},
                              {"area":"sky","point":"midtones","way":"warmer"}],"better_than_first":null}"#,
            &[],
        )
        .unwrap();
        assert_eq!(j.hint_parts.len(), 2, "a warmer tone point is dropped: {:?}", j.hint_parts);
        assert_eq!((j.hint_parts[0].numbers(), j.hint_parts[1].numbers()), (vec![(0, 0)], vec![(5, 0), (6, 0)]));
        assert_eq!(HintPart { area: "x".into(), point: 7, way: HintWay::Cooler }.numbers(), vec![(10, -1)]);
    }

    /// Scores clamp, non-finite refuses, empty texts are `None`.
    ///
    /// MUTATION: drop the clamp — the 140 stays 140 and this goes red.
    #[test]
    fn the_reply_is_clamped_and_bounded() {
        let j = parse_instruction_judgement(
            r#"{"carried_out":140,"technical_ok":true,"defects":"  ","score":-3,"decision":"revise","critique":"short","hint":"more orange"}"#,
            &[],
        )
        .unwrap();
        assert_eq!((j.carried_out, j.score, j.defects, j.hint.as_deref()), (100.0, 0.0, None, Some("more orange")));
        assert!(parse_instruction_judgement(r#"{"carried_out":"x","technical_ok":true,"defects":null,"score":1,"decision":"accept","critique":"","hint":null}"#, &[]).is_err());
    }
}

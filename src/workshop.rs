//! The AI WORKSHOP (phase 1: one photo, chat-driven). The user types a
//! sentence; ONE analysis-role call — the planner ([`plan`]) — answers a
//! strict-JSON [`Reply`]: what to say and an ordered list of [`Step`]s. The
//! PROGRAM runs the steps with the app's existing functions; the model never
//! runs code and never touches files. The program gives each step its
//! [`Weight`]; it composes the closing line from the step [`Outcome`]s, and
//! calls the planner again only when a step fails or the reply says it
//! cannot — at most [`TURN_MAX_PLANNER_CALLS`] times per user message.
//!
//! Coverage of the desktop app's verbs (all three modes) in v1:
//!
//! | verb | step |
//! |---|---|
//! | AI Analyze (Direction) | `adjust {from: neutral}` (`refine` = the judged loop) |
//! | AI adjust | `adjust {from: current}` |
//! | Tone, WB, presence, curves, HSL, B&W, colour grading, calibration sliders | `adjust` (the edit set) |
//! | Masks: linear / radial / AI subject / AI sky, their sliders and ranges | `adjust` (AI masks of the edit) |
//! | Detail (sharpening, noise), effects (vignette, grain), lens corrections, transform sliders | `set` |
//! | Crop, straighten, turn left / right | `frame` |
//! | AI Denoise now | `denoise` |
//! | Stack (hdr / fuse / focus / noise) | `stack` |
//! | AI heal (auto) / heal area | `heal {auto}` |
//! | Generative fill: remove / fill a painted area, AI edit without painting | `fill {box / sky / subject, found}` |
//! | Generate image | `reimagine` |
//! | Reverse-fit recipe (of a generated image) | `fit` |
//! | Export | `export` |
//! | Save develop | `save` |
//! | Undo / redo / reset / switch card | `undo`, `redo`, `reset`, `use_card` |
//! | Compare, zoom, clipping, shortcuts, hide panels, settings | not covered in v1: views of the window, not edits |
//! | Open photo / folder, library walk, mode page | not covered in v1: the bench is filled by the window |
//! | Brush masks, mask components, raster refine, range sample, eyedropper, point colour, clone stamp | not covered in v1: hand-painted / picked on the canvas (contract §6) |
//! | Lens blur, Portraits panel (faces, skin, eyes, background) | not covered in v1: no step yet; `adjust` takes the words, not the depth or face tools |
//! | Rename / delete / apply-to-original card, save as version, versions list | not covered in v1: card bookkeeping stays in the strip |
//! | Copy / paste develop, batch paste / render, Normal's apply-to-folder | not covered in v1: batch over a folder (contract §6) |
//! | Normal one-click presets, match my references | not covered in v1: `adjust` in words is the workshop's way |
//! | Reference library build, extract style prompt, .xmp import / export | not covered in v1: library and Lightroom bookkeeping, not an edit of the photo |
//! | Generated-image adjust (✨ Adjust) | not covered in v1: `fill {found}` on the generated card is the nearest |

use crate::rationale::Note;

#[path = "workshop/step.rs"]
mod step;
pub use step::{reply_schema, step_schema, FillTarget, Format, Region, SetValue, StackWord, Start, Step, Weight, MAX_HISTORY_STEPS, STEP_NAMES};

#[path = "workshop/transcript.rs"]
mod transcript;
pub use transcript::{Transcript, TRANSCRIPT_MAX_BYTES};

#[path = "workshop/plan.rs"]
mod planner;
pub use planner::{parse_reply, plan, BenchPhoto, Reply, View};

#[path = "workshop/run.rs"]
pub mod run;

pub use crate::advisor::spend::{snapshot as spend_snapshot, Cancel, Ledger, Spend};

/// The most planner calls one user message makes: the first, and one more
/// for each step that failed or reply that could not be done, up to this.
pub const TURN_MAX_PLANNER_CALLS: usize = 3;

/// What one step came to: whether it did what it was asked, the line for
/// the user (a translatable key and its arguments — [`english`] renders the
/// English), the measured facts the planner reads on a re-plan, and the card
/// it made, if any.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub ok: bool,
    pub note: Note,
    pub facts: serde_json::Value,
    pub new_card: Option<String>,
}

impl Outcome {
    pub fn done(note: Note, facts: serde_json::Value) -> Self {
        Self { ok: true, note, facts, new_card: None }
    }

    pub fn failed(note: Note) -> Self {
        Self { ok: false, note, facts: serde_json::Value::Null, new_card: None }
    }

    pub fn with_card(mut self, name: impl Into<String>) -> Self {
        self.new_card = Some(name.into());
        self
    }
}

/// The keys of the workshop's lines to the user. Each takes the arguments
/// named in its English in [`english`].
pub mod keys {
    pub const ADJUSTED: &str = "workshop.adjusted";
    pub const ADJUSTED_CHECKED: &str = "workshop.adjusted_checked";
    /// The judged loop ran and its check could not be made.
    pub const ADJUSTED_UNCHECKED: &str = "workshop.adjusted_unchecked";
    pub const SET: &str = "workshop.set";
    pub const FRAMED: &str = "workshop.framed";
    pub const DENOISED: &str = "workshop.denoised";
    pub const STACKED: &str = "workshop.stacked";
    pub const HEALED: &str = "workshop.healed";
    /// The desktop app heals into the card's own pixels.
    pub const HEALED_IN_PLACE: &str = "workshop.healed_in_place";
    pub const FILLED: &str = "workshop.filled";
    /// The desktop app fills as a layer of the card's own develop.
    pub const FILLED_IN_PLACE: &str = "workshop.filled_in_place";
    pub const REIMAGINED: &str = "workshop.reimagined";
    pub const FITTED: &str = "workshop.fitted";
    pub const EXPORTED: &str = "workshop.exported";
    /// The user closed the save dialog an export opened: the turn ends there.
    pub const EXPORT_DECLINED: &str = "workshop.export_declined";
    pub const SAVED: &str = "workshop.saved";
    pub const UNDONE: &str = "workshop.undone";
    pub const REDONE: &str = "workshop.redone";
    pub const CARD: &str = "workshop.card";
    pub const RESET: &str = "workshop.reset";
    pub const WAITING: &str = "workshop.waiting";
    pub const FAILED: &str = "workshop.failed";
    pub const REFUSED: &str = "workshop.refused";
    pub const STOPPED: &str = "workshop.stopped";
    pub const CALLS_USED_UP: &str = "workshop.calls_used_up";
}

/// The English of a workshop note (the CLI's; the window translates the key).
pub fn english(n: &Note) -> String {
    let a = |k: &str| n.args.iter().find(|(name, _)| *name == k).map_or("", |(_, v)| v.as_str());
    match n.key {
        keys::ADJUSTED => "Done: the develop follows your words.".into(),
        keys::ADJUSTED_CHECKED => format!("Done, and checked against your words ({}/100).", a("score")),
        keys::ADJUSTED_UNCHECKED => format!("Done, but the check against your words could not be made: {}.", a("why")),
        keys::SET => format!("Changed {}.", a("what")),
        keys::FRAMED => "The framing is changed.".into(),
        keys::DENOISED => format!("Denoised into a new card, \"{}\".", a("card")),
        keys::STACKED => format!("Merged {} frames into a new card, \"{}\".", a("frames"), a("card")),
        keys::HEALED => format!("Healed {} spot(s) into a new card, \"{}\".", a("spots"), a("card")),
        keys::HEALED_IN_PLACE => format!("Healed {} spot(s) on \"{}\".", a("spots"), a("card")),
        keys::FILLED => format!("The area is regenerated in a new card, \"{}\".", a("card")),
        keys::FILLED_IN_PLACE => format!("The area is regenerated on \"{}\".", a("card")),
        keys::REIMAGINED => format!("A generated version is ready as a new card, \"{}\".", a("card")),
        keys::FITTED => format!("The generated look is now in the sliders, in a new card, \"{}\".", a("card")),
        keys::EXPORTED => format!("Exported to {}.", a("path")),
        keys::EXPORT_DECLINED => "You closed the save dialog, so nothing was exported.".into(),
        keys::SAVED => "Saved.".into(),
        keys::UNDONE => format!("Went back {} step(s).", a("n")),
        keys::REDONE => format!("Went forward {} step(s).", a("n")),
        keys::CARD => format!("Now on \"{}\".", a("card")),
        keys::RESET => "Back to the photograph as it opened.".into(),
        keys::WAITING => format!("Waiting for you to confirm: {}.", a("steps")),
        keys::FAILED => format!("That did not work: {}.", a("why")),
        keys::REFUSED => format!("That cannot be done as asked: {}.", a("why")),
        keys::STOPPED => "Stopped.".into(),
        keys::CALLS_USED_UP => "I stopped here: this message used all the calls it may make.".into(),
        other => other.to_string(),
    }
}

/// The controls a `set` step may change, with their legal band: every
/// scalar develop control the AI may set (not engine-only, a range of its
/// own) that is NOT in the AI edit's set (`advisor::edits::global_names`) —
/// sharpening, noise, lens, vignette, grain and the like. Framing is the
/// `frame` step's.
pub fn settable_controls() -> Vec<(&'static str, (f32, f32))> {
    use crate::advisor::catalogue::{Shape, RECIPE_CONTROLS};
    let edit_set = crate::advisor::edits::global_names();
    RECIPE_CONTROLS
        .iter()
        .filter(|c| !c.engine_only && c.tier.is_some() && matches!(c.shape, Shape::Number | Shape::NullableNumber))
        .filter(|c| !edit_set.iter().any(|n| n == c.name) && c.name != "straighten_deg")
        .filter_map(|c| c.range.map(|r| (c.name, r)))
        .collect()
}

/// The band of a control a `set` step may change, or `None`.
pub fn settable(name: &str) -> Option<(f32, f32)> {
    settable_controls().into_iter().find(|(n, _)| *n == name).map(|(_, r)| r)
}

/// `"3:2"` as 1.5.
pub fn parse_aspect(s: &str) -> Option<f32> {
    let (w, h) = s.trim().split_once(':')?;
    let (w, h): (f32, f32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    (w > 0.0 && h > 0.0 && (w / h).is_finite()).then_some(w / h)
}

#[cfg(test)]
#[path = "workshop/tests.rs"]
mod tests;

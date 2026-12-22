//! The AI WORKSHOP (one photo or more, chat-driven). The user types a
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
//! | Brush masks, mask components, raster refine, range sample, eyedropper, point colour, clone stamp | not covered in v1: hand-painted / picked on the canvas |
//! | Lens blur, Portraits panel (faces, skin, eyes, background) | not covered in v1: no step yet; `adjust` takes the words, not the depth or face tools |
//! | Rename / delete / apply-to-original card, save as version, versions list | not covered in v1: card bookkeeping stays in the strip |
//! | Copy / paste develop, batch paste / render, Normal's apply-to-folder | `each {over: bench / folder, steps}` — `look` copies the canvas card's develop as a paste does, crop left out; `export` renders each photo |
//! | Normal one-click presets, match my references | not covered in v1: `adjust` in words is the workshop's way |
//! | Reference library build, extract style prompt, .xmp import / export | not covered in v1: library and Lightroom bookkeeping, not an edit of the photo |
//! | Generated-image adjust (✨ Adjust) | not covered in v1: `fill {found}` on the generated card is the nearest |
//! | Custom modules (the Workshop's own tools, behind their switch) | `make_tool`, `tool {area}`, `drop_tool` — a module is a formula ([`crate::formula`]) kept in the store ([`crate::custom`]) |
//! | Built-in modules: the modules list's Two-photo composite row (Measure, Run…) | `measure`, `composite` — the window builds the step from the row ([`crate::custom::builtin`]) and runs it as a plan of one step, no planner call; a `tool` naming a built-in is refused with these steps' names |

use crate::rationale::Note;

#[path = "workshop/step.rs"]
mod step;
pub use step::{reply_schema, reply_schema_for, step_schema, step_schema_for, with_values, Area, FillTarget, Format, Over, Region, SetValue, StackWord, Start, Step, ToolValue, Weight, kept_by_the_base, kept_words, INNER_STEPS, MAX_HISTORY_STEPS, MODULE_STEPS, STEP_NAMES};

#[path = "workshop/transcript.rs"]
mod transcript;
pub use transcript::{Transcript, TRANSCRIPT_MAX_BYTES};

#[path = "workshop/plan.rs"]
mod planner;
pub use planner::{caption, parse_reply, plan, plan_with, BenchPhoto, Cause, PictureCache, Reply, View, BENCH_PICTURE_EDGE};

#[path = "workshop/pictures.rs"]
pub mod pictures;
pub use pictures::{mentioned, Budgeted, Pictures, PLANNER_PICTURES_MAX};

#[path = "workshop/run.rs"]
pub mod run;

#[path = "workshop/refs.rs"]
pub mod refs;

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
    /// Lines the PROGRAM says itself after the note, each a key of [`keys`]
    /// filled from measured numbers only — never the model's words.
    pub caveats: Vec<Note>,
    /// The step ends its reply: the steps after it do not run and the
    /// planner is asked again with what it measured (`measure`).
    pub replan: bool,
    /// A picture of what the step found, a JPEG (`measure`: the map of where
    /// the two photos disagree).
    pub preview: Option<Vec<u8>>,
}

impl Outcome {
    pub fn done(note: Note, facts: serde_json::Value) -> Self {
        Self { ok: true, note, facts, new_card: None, caveats: Vec::new(), replan: false, preview: None }
    }

    pub fn failed(note: Note) -> Self {
        Self { ok: false, note, facts: serde_json::Value::Null, new_card: None, caveats: Vec::new(), replan: false, preview: None }
    }

    pub fn with_card(mut self, name: impl Into<String>) -> Self {
        self.new_card = Some(name.into());
        self
    }

    pub fn with_caveats(mut self, caveats: Vec<Note>) -> Self {
        self.caveats = caveats;
        self
    }

    /// The outcome of a step that ends its reply, with its picture.
    pub fn ending_reply(mut self, preview: Option<Vec<u8>>) -> Self {
        self.replan = true;
        self.preview = preview;
        self
    }
}

/// The label of bench position `i`: "A", "B", … "Z", then "A2", "B2", ….
/// The one rule every step that names a bench photo is resolved through.
pub fn bench_letter(i: usize) -> String {
    let c = char::from(b'A' + (i % 26) as u8);
    match i / 26 {
        0 => c.to_string(),
        k => format!("{c}{}", k + 1),
    }
}

/// The bench position `label` names under [`bench_letter`] (any case,
/// trimmed), or `None`.
pub fn bench_index(label: &str) -> Option<usize> {
    let want = label.trim().to_uppercase();
    let mut chars = want.chars();
    let c = chars.next().filter(char::is_ascii_uppercase)?;
    let rest = chars.as_str();
    let round = if rest.is_empty() { 0 } else { rest.parse::<usize>().ok().filter(|k| *k >= 2)? - 1 };
    let i = round * 26 + (c as u8 - b'A') as usize;
    (bench_letter(i) == want).then_some(i)
}

/// A typed "continue". A plan is waiting (`held`),
/// and the reply to the user's next message starts with exactly the held
/// steps again, unchanged: those steps count as CONFIRMED — but only when
/// none of them can make a paid call ([`Step::paid_calls_at_most`]).
/// Anything that can spend still needs the explicit confirmation (the
/// window's button, the CLI's `--yes`). Steps the reply adds after the held
/// ones keep their own weights. Returns how many leading steps of `reply`
/// count as confirmed: `held.len()`, or 0.
pub fn typed_continue(held: &[Step], reply: &[Step]) -> usize {
    let unpaid = held.iter().all(|s| s.paid_calls_at_most().total() == 0);
    if !held.is_empty() && unpaid && reply.starts_with(held) { held.len() } else { 0 }
}

/// The keys of the workshop's lines to the user. Each takes the arguments
/// named in its English in [`english`].
pub mod keys {
    pub const ADJUSTED: &str = "workshop.adjusted";
    pub const ADJUSTED_CHECKED: &str = "workshop.adjusted_checked";
    /// The judged loop ran and its check could not be made.
    pub const ADJUSTED_UNCHECKED: &str = "workshop.adjusted_unchecked";
    pub const SET: &str = "workshop.set";
    /// A `set` on a two-layer card moved the manual layer, and the base layer
    /// applies some of the same controls itself: `what` (each with the base
    /// layer's value) and `controls` (their catalogue names alone, which an
    /// `each` gathers).
    pub const SET_BASE_KEEPS: &str = "workshop.set_base_keeps";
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
    /// A fit that found no look: its card is the photo as it was.
    pub const FITTED_NOTHING: &str = "workshop.fitted_nothing";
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
    /// A measure ran: args `other`, `regions` (each area's fit in words),
    /// `ev`.
    pub const PAIR_MEASURED: &str = "workshop.pair_measured";
    /// An area lines up in outline only or not at all: `other`, `area`.
    pub const PAIR_NO_TEXTURE: &str = "workshop.pair_no_texture";
    /// Part of an area is seen from another viewpoint: `other`, `area`,
    /// `share` (per cent of the area), `px` (how far its detail sits in the
    /// other photo).
    pub const CANNOT_VIEWPOINT: &str = "workshop.cannot_viewpoint";
    /// Part of an area shows other detail in the other photo, at no shift
    /// that matches it: `other`, `area`, `share`.
    pub const PAIR_OTHER_DETAIL: &str = "workshop.pair_other_detail";
    /// Part of an area has too little detail above the noise to compare the
    /// photos there: `other`, `area`, `share`.
    pub const PAIR_NO_DETAIL: &str = "workshop.pair_no_detail";
    /// Part of an area is lit differently: `other`, `area`, `share`.
    pub const CANNOT_LIGHT: &str = "workshop.cannot_light";
    /// Part of an area lies outside the other photo: `other`, `area`,
    /// `share`.
    pub const PAIR_UNCOVERED: &str = "workshop.pair_uncovered";
    /// A composite landed: `other`, `area`, `card`, `share` (per cent of
    /// the frame).
    pub const COMPOSITED: &str = "workshop.composited";
    /// The grain was matched: `area`, `before`, `after` (ratios to the
    /// surround's grain).
    pub const GRAIN_MATCHED: &str = "workshop.grain_matched";
    /// Haze was taken off: `area`, `removed` (per cent of full light).
    pub const DEHAZED: &str = "workshop.dehazed";
    /// A fill photo filled part of the frame: `photo`, `other`, `share` (per
    /// cent of the frame), `joined` (the median px the two sit apart where
    /// they overlap, after its shift field when that was kept).
    pub const PAIR_FILL_USED: &str = "workshop.pair_fill_used";
    /// A fill photo was left out: `photo`, `why` (the refusal's sentence).
    pub const PAIR_FILL_LEFT_OUT: &str = "workshop.pair_fill_left_out";
    /// Part of the skyline had nothing to measure the fit on: `share` (per
    /// cent of the skyline).
    pub const PAIR_SKYLINE_ESTIMATED: &str = "workshop.pair_skyline_estimated";
    /// Haze was left in place where removing more would bring out noise:
    /// `area`, `share` (per cent of the haze found).
    pub const HAZE_LEFT: &str = "workshop.haze_left";
    /// No haze was found on the area: `area`.
    pub const NO_HAZE: &str = "workshop.no_haze";
    /// The haze was not taken off, one key per reason: no sky on this photo;
    /// none just above the horizon on the other (`other`); too few ground
    /// rows (`rows`); the ground does not fade like haze (`misfit`); the fit
    /// ran to the end of its range.
    pub const HAZE_NO_SKY: &str = "workshop.haze_no_sky";
    pub const HAZE_NO_HORIZON_SKY: &str = "workshop.haze_no_horizon_sky";
    pub const HAZE_FEW_ROWS: &str = "workshop.haze_few_rows";
    pub const HAZE_POOR_FIT: &str = "workshop.haze_poor_fit";
    pub const HAZE_FIT_AT_EDGE: &str = "workshop.haze_fit_at_edge";
    /// The light was matched with one ratio per colour: `area`, and either
    /// the held-out errors `flat` and `best`, or (`LIGHT_ONE_RATIO_SMALL`)
    /// the area's `share` of the frame.
    pub const LIGHT_ONE_RATIO: &str = "workshop.light_one_ratio";
    pub const LIGHT_ONE_RATIO_SMALL: &str = "workshop.light_one_ratio_small";
    /// Lights of this photo were kept out of the light match: `count`.
    pub const LIGHTS_KEPT_OUT: &str = "workshop.lights_kept_out";
    /// A `look` gave the photo the canvas card's develop.
    pub const LOOKED: &str = "workshop.looked";
    /// An `each` ran: `photos` (how many it was to run on), `done`,
    /// `left_out` (unsaved changes held in the window), `failed`, and `why`
    /// (the first failure's reason, when one failed).
    pub const EACH_DONE: &str = "workshop.each_done";
    /// An `each` was stopped: `done` of `photos`.
    pub const EACH_STOPPED: &str = "workshop.each_stopped";
    /// On `n` photos of an `each`, [`SET_BASE_KEEPS`] was said: `what`, the
    /// controls it named, without values (they differ from photo to photo).
    pub const EACH_BASE_KEEPS: &str = "workshop.each_base_keeps";
    /// An `each` over the folder with no folder given (the CLI's `--folder`).
    pub const EACH_NO_FOLDER: &str = "workshop.each_no_folder";
    /// A module step while the custom-modules switch is off.
    pub const TOOLS_OFF: &str = "workshop.tools_off";
    /// A module was made: `title`, `name`, `changed` (per cent of the small
    /// copy's pixels its try changed).
    pub const TOOL_MADE: &str = "workshop.tool_made";
    /// A module ran: `title`, `card`, `changed` (per cent of the pixels).
    pub const TOOL_RAN: &str = "workshop.tool_ran";
    /// Pixels a module's run gave no number, kept as they were: `count`.
    pub const TOOL_NONFINITE: &str = "workshop.tool_nonfinite";
    /// A module was deleted: `name`.
    pub const TOOL_DROPPED: &str = "workshop.tool_dropped";
}

/// An area's name as it reads in an English sentence after "the": the one
/// place a note's `area` value becomes words. The value itself stays the
/// planner's name ("all") in the note, the facts and the step.
pub(crate) fn area_words(name: &str) -> &str {
    if name == "all" { "whole frame" } else { name }
}

/// The English of a workshop note (the CLI's; the window translates the key).
pub fn english(n: &Note) -> String {
    let a = |k: &str| {
        let v = n.args.iter().find(|(name, _)| *name == k).map_or("", |(_, v)| v.as_str());
        if k == "area" { area_words(v) } else { v }
    };
    match n.key {
        keys::ADJUSTED => "Done: the develop follows your words.".into(),
        keys::ADJUSTED_CHECKED => format!("Done, and checked against your words ({}/100).", a("score")),
        keys::ADJUSTED_UNCHECKED => format!("Done, but the check against your words could not be made: {}.", a("why")),
        keys::SET => format!("Changed {}.", a("what")),
        keys::SET_BASE_KEEPS => format!(
            "The base layer keeps its own {}: the Workshop adjusts the manual layer. Change that on the base layer, in the app's Landscape or Portraits mode.",
            a("what")
        ),
        keys::FRAMED => "The framing is changed.".into(),
        keys::DENOISED => format!("Denoised into a new card, \"{}\".", a("card")),
        keys::STACKED => format!("Merged {} frames into a new card, \"{}\".", a("frames"), a("card")),
        keys::HEALED => format!("Healed {} spot(s) into a new card, \"{}\".", a("spots"), a("card")),
        keys::HEALED_IN_PLACE => format!("Healed {} spot(s) on \"{}\".", a("spots"), a("card")),
        keys::FILLED => format!("The area is regenerated in a new card, \"{}\".", a("card")),
        keys::FILLED_IN_PLACE => format!("The area is regenerated on \"{}\".", a("card")),
        keys::REIMAGINED => format!("A generated version is ready as a new card, \"{}\".", a("card")),
        // The window's fit lands as a card's base layer, the CLI's as its one
        // develop.
        keys::FITTED if a("layer") == "base" => {
            format!("The generated look is now the base layer of a new card, \"{}\"; the manual layer over it is empty.", a("card"))
        }
        keys::FITTED => format!("The generated look is now in the sliders, in a new card, \"{}\".", a("card")),
        keys::FITTED_NOTHING => format!("The fit found nothing it could match, so the new card, \"{}\", is the photo unchanged.", a("card")),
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
        keys::PAIR_MEASURED => format!("Measured photo {} on this one: {}; the exposures differ by {} EV.", a("other"), a("regions"), a("ev")),
        keys::PAIR_NO_TEXTURE => {
            format!("The {} of photo {} does not line up pixel for pixel, so its detail cannot be borrowed; it can only be put in whole.", a("area"), a("other"))
        }
        keys::CANNOT_VIEWPOINT => format!(
            "About {} % of the {} is seen from another viewpoint in photo {}: the same detail sits about {} px away there; no step can undo that.",
            a("share"),
            a("area"),
            a("other"),
            a("px")
        ),
        keys::PAIR_OTHER_DETAIL => format!("About {} % of the {} shows different detail in photo {}: no nearby shift matches it.", a("share"), a("area"), a("other")),
        keys::PAIR_NO_DETAIL => format!("About {} % of the {} has too little detail above the noise to compare the two photos there.", a("share"), a("area")),
        keys::CANNOT_LIGHT => format!("About {} % of the {} is lit differently in photo {}; matching the light cannot fully fix that.", a("share"), a("area"), a("other")),
        keys::PAIR_UNCOVERED => format!("{} % of the {} lies outside photo {} and keeps this photo's pixels.", a("share"), a("area"), a("other")),
        keys::COMPOSITED => format!("Put the {} of photo {} into a new card, \"{}\" ({} % of the frame).", a("area"), a("other"), a("card"), a("share")),
        keys::GRAIN_MATCHED => format!("The grain of the {} now matches its surroundings ({}x before, {}x after).", a("area"), a("before"), a("after")),
        keys::DEHAZED => format!("Haze taken off the {}: {} % of full light removed.", a("area"), a("removed")),
        keys::PAIR_FILL_USED => format!(
            "Photo {} filled {} % of the frame where photo {} does not reach; where the two overlap they sit {} px apart in the median.",
            a("photo"),
            a("share"),
            a("other"),
            a("joined")
        ),
        keys::PAIR_FILL_LEFT_OUT => format!("Photo {} was left out of the fill: {}.", a("photo"), a("why")),
        keys::PAIR_SKYLINE_ESTIMATED => format!("Along {} % of the skyline there was nothing to measure the fit on, so the position there is estimated.", a("share")),
        keys::HAZE_LEFT => format!("{} % of the haze found on the {} was left in place: taking off more would bring out noise.", a("share"), a("area")),
        keys::NO_HAZE => format!("No haze was found on the {}, so none was taken off.", a("area")),
        keys::HAZE_NO_SKY => "The haze was not taken off: this photo has no sky to read its colour from.".into(),
        keys::HAZE_NO_HORIZON_SKY => format!("The haze was not taken off: photo {} shows no sky just above the horizon to read its colour from.", a("other")),
        keys::HAZE_FEW_ROWS if one(a("rows")) => format!("The haze was not taken off: only {} row of ground could be measured, and it takes 3.", a("rows")),
        keys::HAZE_FEW_ROWS => format!("The haze was not taken off: only {} rows of ground could be measured, and it takes 3.", a("rows")),
        keys::HAZE_POOR_FIT => format!("The haze was not taken off: the ground does not fade with distance the way haze does (misfit {}, at most 0.05).", a("misfit")),
        keys::HAZE_FIT_AT_EDGE => "The haze was not taken off: its measure of the ground ran to the end of the range it tries, so it cannot be trusted.".into(),
        keys::LIGHT_ONE_RATIO => format!("The light of the {} was matched with one ratio per colour: a finer match did no better on the parts held back to test it ({} against {}).", a("area"), a("flat"), a("best")),
        keys::LIGHT_ONE_RATIO_SMALL => format!("The light of the {} was matched with one ratio per colour: at {} % of the frame it is too small to test a finer match.", a("area"), a("share")),
        keys::LIGHTS_KEPT_OUT if one(a("count")) => format!("{} light of this photo was kept out of the light match.", a("count")),
        keys::LIGHTS_KEPT_OUT => format!("{} lights of this photo were kept out of the light match.", a("count")),
        keys::LOOKED => "The photo has the look of the canvas card now.".into(),
        keys::EACH_DONE => {
            let mut s = format!("Done on {} of {} photo(s).", a("done"), a("photos"));
            if a("left_out") != "0" {
                s.push_str(&format!(" {} left out: they have unsaved changes in the window.", a("left_out")));
            }
            if a("failed") != "0" {
                s.push_str(&format!(" {} failed; the first: {}.", a("failed"), a("why")));
            }
            s
        }
        keys::EACH_STOPPED => format!("Stopped after {} of {} photo(s); the finished ones keep their new develop.", a("done"), a("photos")),
        keys::EACH_BASE_KEEPS => format!(
            "On {} photo(s) the base layer keeps its own {}: the Workshop adjusts the manual layer. Change that on the base layer, in the app's Landscape or Portraits mode.",
            a("n"),
            a("what")
        ),
        keys::EACH_NO_FOLDER => "There is no folder to work through: start the workshop with --folder to name one.".into(),
        keys::TOOLS_OFF => "Custom modules are switched off: turn them on under Modules in the Workshop, or start the workshop with --modules.".into(),
        keys::TOOL_MADE => format!("Made the module \"{}\" ({}); tried on a small copy of this photo it changed {} % of the pixels. The photo itself is unchanged.", a("title"), a("name"), a("changed")),
        keys::TOOL_RAN => format!("Ran \"{}\" into a new card, \"{}\" ({} % of the pixels changed).", a("title"), a("card"), a("changed")),
        keys::TOOL_NONFINITE if one(a("count")) => format!("{} pixel came out as no number and kept the photo's own value.", a("count")),
        keys::TOOL_NONFINITE => format!("{} pixels came out as no number and kept the photo's own value.", a("count")),
        keys::TOOL_DROPPED => format!("Deleted the module \"{}\"; the cards it made stay.", a("name")),
        other => other.to_string(),
    }
}

/// Whether a note's count argument, as written, takes the singular: exactly
/// "1". Each sentence with a count is spelled out in both forms where it is
/// worded (here and in the window's catalogue).
pub fn one(n: &str) -> bool {
    n.trim() == "1"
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

#[cfg(test)]
#[path = "workshop/tests_pair.rs"]
mod tests_pair;

#[cfg(test)]
#[path = "workshop/tests_multi.rs"]
mod tests_multi;

#[cfg(test)]
#[path = "workshop/tests_each.rs"]
mod tests_each;

#[cfg(test)]
#[path = "workshop/tests_tools.rs"]
mod tests_tools;

#[cfg(test)]
#[path = "workshop/tests_refs.rs"]
mod tests_refs;

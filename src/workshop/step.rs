//! The workshop's STEPS: what the planner may ask the program to do, their
//! strict reply schema, the refusal of anything outside it, and the weight
//! the PROGRAM gives each one.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub use crate::pair::Area;

/// How a step runs: at once (undo covers it), or shown as a plan first and
/// run only after the user confirms (it spends a paid call, is slow, or
/// writes a new master).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weight {
    Direct,
    Confirm,
}

/// Where an `adjust` starts: the photograph's initial develop (today's AI
/// analysis) or the develop as it stands (today's AI adjust).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Start {
    Neutral,
    Current,
}

/// One control a `set` step gives a value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetValue {
    pub control: String,
    pub value: f32,
}

/// `recipe` with a `set` step's controls at their values, as the panel's own
/// sliders write them (`EditRecipe::set_resolved`): a control whose default is
/// not 0 stores its 0 as a stated one — bare, it would read as "nothing said"
/// and render at the default — and a value that IS the default goes back to
/// nothing said, as does a 0 on a control that has none
/// (`recipe::COMPANIONS_WITHOUT_A_ZERO`). `raw_source`: whether the layer in
/// focus develops a RAW, the one case in which Sharpening has a default of its
/// own.
pub fn with_values(recipe: &crate::recipe::EditRecipe, values: &[SetValue], raw_source: bool) -> anyhow::Result<crate::recipe::EditRecipe> {
    let mut v = serde_json::to_value(recipe)?;
    for s in values {
        v[s.control.as_str()] = json!(s.value);
    }
    let mut r: crate::recipe::EditRecipe = serde_json::from_value(v)?;
    for s in values {
        let Some((name, lr)) = crate::recipe::LR_COMPANION_DEFAULTS.iter().find(|(n, _)| *n == s.control) else { continue };
        let default = if *name == "sharpening" && !raw_source { 0.0 } else { *lr };
        if s.value == default || (s.value == 0.0 && crate::recipe::COMPANIONS_WITHOUT_A_ZERO.contains(name)) {
            r.clear_resolved(name);
        } else {
            r.set_resolved(name, s.value);
        }
    }
    Ok(r)
}

/// What the BASE layer of a two-layer develop still applies of the controls a
/// `set` names, whatever the set wrote: a `set` moves the manual layer, which
/// develops the base layer's finished picture and cannot take anything off it.
/// Each control whose value in the base layer is not the one an untouched
/// manual layer has, with the base layer's value. `raw_source`: whether the
/// CARD's pixels are a RAW's — the base layer develops them, so its Sharpening
/// has the RAW's own default. Empty with the manual layer not in focus.
///
/// A card fact needs no line of its own: a nested layer holds it at its
/// default (`recipe::EditRecipe::base_layer`), which is what it is compared
/// with here.
pub fn kept_by_the_base(recipe: &crate::recipe::EditRecipe, values: &[SetValue], raw_source: bool) -> Vec<SetValue> {
    let Some(base) = recipe.base_layer.as_deref() else { return Vec::new() };
    let untouched = crate::recipe::EditRecipe::default();
    let applied = |r: &crate::recipe::EditRecipe, control: &str, raw: bool| -> Option<f32> {
        if control == "sharpening" {
            return Some(r.capture_sharpening(raw));
        }
        if crate::recipe::LR_COMPANION_DEFAULTS.iter().any(|(n, _)| *n == control) {
            return Some(r.resolved(control));
        }
        serde_json::to_value(r).ok()?.get(control)?.as_f64().map(|v| v as f32)
    };
    values
        .iter()
        .filter_map(|s| {
            let held = applied(base, &s.control, raw_source)?;
            (Some(held) != applied(&untouched, &s.control, false)).then(|| SetValue { control: s.control.clone(), value: held })
        })
        .collect()
}

/// [`kept_by_the_base`]'s controls in the catalogue's words, each with the base
/// layer's value: the note's argument the planner reads and the CLI prints.
pub fn kept_words(kept: &[SetValue]) -> String {
    kept.iter().map(|s| format!("{} ({})", s.control, s.value)).collect::<Vec<_>>().join(", ")
}

/// A box on the frame, each edge a fraction 0..1 of the displayed frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Region {
    /// Inside the frame and of some size.
    pub fn valid(&self) -> bool {
        let unit = |v: f32| (0.0..=1.0).contains(&v);
        [self.left, self.top, self.right, self.bottom].into_iter().all(unit) && self.right - self.left > 0.01 && self.bottom - self.top > 0.01
    }
}

/// The four stacks of the app (`stack::merge::StackKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StackWord {
    Hdr,
    Fuse,
    Focus,
    Noise,
}

impl StackWord {
    pub fn kind(self) -> crate::stack::merge::StackKind {
        use crate::stack::merge::StackKind;
        match self {
            StackWord::Hdr => StackKind::Hdr,
            StackWord::Fuse => StackKind::Fuse,
            StackWord::Focus => StackKind::Focus,
            StackWord::Noise => StackKind::Noise,
        }
    }
}

/// What a `fill` regenerates: the box the user drew on the canvas, the sky or
/// the main subject as the segmenter cuts them, or the area the image model
/// itself changes (the fill without painting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillTarget {
    Box,
    Sky,
    Subject,
    Found,
}

/// The file an `export` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Jpeg,
    Png,
    Tiff,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
            Format::Tiff => "tif",
        }
    }
}

/// Which other photos an `each` runs on: the bench photos, or the photos of
/// the folder (the window's gallery; the CLI's `--folder`) — never the canvas
/// photo itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Over {
    Bench,
    Folder,
}

/// One value a `tool` step gives a module's parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolValue {
    pub param: String,
    pub value: f64,
}

/// One step of a reply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// A tonal / colour edit with AI masks, in the user's own words; `refs`
    /// names bench photos whose look it is to reach (empty when none).
    Adjust {
        direction: String,
        from: Start,
        refine: bool,
        #[serde(default)]
        refs: Vec<String>,
    },
    /// Controls outside the edit set (detail, lens, effects ...).
    Set { values: Vec<SetValue> },
    /// Crop, aspect, straighten, quarter turns (clockwise, -3..3).
    Frame { crop: Option<Region>, aspect: Option<String>, straighten_deg: Option<f32>, turn: Option<i8> },
    /// AI denoise into a new master.
    Denoise {},
    /// One of the four stacks with other bench photos (by label: "B", "C");
    /// `tripod`: the frames are registered already and are not aligned.
    Stack { kind: StackWord, frames: Vec<String>, tripod: bool },
    /// Put bench photo `other` on the canvas photo and measure how well each
    /// of `areas` lines up; the reply ends here and the numbers come back.
    Measure { other: String, areas: Vec<Area> },
    /// Put `area` of bench photo `other` into the canvas photo's active card,
    /// with the light match, the grain match and the dehaze as asked, into
    /// one new master; `fill` names more bench photos of `other`'s moment
    /// that reach where it does not (in order; empty when none).
    Composite {
        other: String,
        area: Area,
        light: bool,
        grain: bool,
        dehaze: bool,
        #[serde(default)]
        fill: Vec<String>,
    },
    /// Spot / blemish heal (`auto`: the AI finds the spots; else the box).
    Heal { auto: bool },
    /// Generative remove (no prompt) or fill of a region; `refs` names at
    /// most one bench photo the image model is shown as a reference.
    Fill {
        target: FillTarget,
        prompt: Option<String>,
        #[serde(default)]
        refs: Vec<String>,
    },
    /// A whole-frame generated rendition; `refs` as a fill's.
    Reimagine {
        prompt: String,
        #[serde(default)]
        refs: Vec<String>,
    },
    /// Reverse-fit the latest generated rendition into the controls.
    Fit {},
    /// Write a deliverable to the delivery folder.
    Export { format: Option<Format>, long_edge: Option<u32>, quality: Option<u8> },
    /// Save the develop.
    Save {},
    Undo { n: u32 },
    Redo { n: u32 },
    UseCard { name: String },
    /// Back to the photograph's initial develop.
    Reset {},
    /// Run `steps` on every other photo of `over`, one photo after another,
    /// each saved when its steps are done ([`INNER_STEPS`] only).
    Each { over: Over, steps: Vec<Step> },
    /// Inside an `each` only: give the photo the canvas card's develop, as a
    /// paste does, its crop left out.
    Look {},
    /// Write a custom module (`crate::custom`): checked, test-run on the
    /// canvas at preview size, then saved; no pixel of the photo changes.
    MakeTool { name: String, title: String, description: String, params: Vec<crate::custom::Param>, script: String, replace: bool },
    /// Run a saved module on the active card's pixels over `area`, into a
    /// new master and card; parameters not given take their defaults.
    Tool { name: String, values: Vec<ToolValue>, area: Area },
    /// Delete a saved module (the cards it made stay).
    DropTool { name: String },
}

/// The three module steps' tags: the request leaves them out while the
/// switch is off.
pub const MODULE_STEPS: [&str; 3] = ["make_tool", "tool", "drop_tool"];

/// Every step's tag, in schema order. The schema, the weight table test and
/// the catalogue the planner reads all walk this list.
pub const STEP_NAMES: [&str; 21] = [
    "adjust", "set", "frame", "denoise", "stack", "measure", "composite", "heal", "fill", "reimagine", "fit", "export", "save", "undo", "redo", "use_card", "reset",
    "each", "make_tool", "tool", "drop_tool",
];

/// The steps an `each` may run on each photo, in its schema's order: `look`
/// (only here) and the steps that need nothing but the photo itself.
pub const INNER_STEPS: [&str; 8] = ["look", "adjust", "set", "frame", "denoise", "export", "save", "tool"];

/// The most an `undo` / `redo` may walk in one step.
pub const MAX_HISTORY_STEPS: u32 = 50;

/// Bounds on the model's words in a step.
const WORDS_MAX: usize = 2_000;
const NAME_MAX: usize = 64;

impl Step {
    /// The step's tag.
    pub fn name(&self) -> &'static str {
        match self {
            Step::Adjust { .. } => "adjust",
            Step::Set { .. } => "set",
            Step::Frame { .. } => "frame",
            Step::Denoise {} => "denoise",
            Step::Stack { .. } => "stack",
            Step::Measure { .. } => "measure",
            Step::Composite { .. } => "composite",
            Step::Heal { .. } => "heal",
            Step::Fill { .. } => "fill",
            Step::Reimagine { .. } => "reimagine",
            Step::Fit {} => "fit",
            Step::Export { .. } => "export",
            Step::Save {} => "save",
            Step::Undo { .. } => "undo",
            Step::Redo { .. } => "redo",
            Step::UseCard { .. } => "use_card",
            Step::Reset {} => "reset",
            Step::Each { .. } => "each",
            Step::Look {} => "look",
            Step::MakeTool { .. } => "make_tool",
            Step::Tool { .. } => "tool",
            Step::DropTool { .. } => "drop_tool",
        }
    }

    /// The weight the PROGRAM gives this step: CONFIRM for a
    /// paid call, a slow step or a new master; DIRECT for the rest. An
    /// `adjust` without refine is the answer to the sentence and DIRECT; with
    /// refine it runs the judged loop and is CONFIRM.
    pub fn weight(&self) -> Weight {
        match self {
            Step::Adjust { refine, .. } => {
                if *refine {
                    Weight::Confirm
                } else {
                    Weight::Direct
                }
            }
            Step::Set { .. } | Step::Frame { .. } | Step::Export { .. } | Step::Save {} | Step::Measure { .. } => Weight::Direct,
            Step::Undo { .. } | Step::Redo { .. } | Step::UseCard { .. } | Step::Reset {} => Weight::Direct,
            Step::Denoise {} | Step::Stack { .. } | Step::Composite { .. } => Weight::Confirm,
            Step::Heal { .. } | Step::Fill { .. } | Step::Reimagine { .. } | Step::Fit {} => Weight::Confirm,
            // Many photos' develops written to the store: always shown first.
            Step::Each { .. } => Weight::Confirm,
            Step::Look {} => Weight::Direct,
            // Writes a file and changes no pixel; its test run is the check.
            Step::MakeTool { .. } => Weight::Direct,
            // A new master, and a file deleted.
            Step::Tool { .. } | Step::DropTool { .. } => Weight::Confirm,
        }
    }

    /// The most paid model calls this step can make, for the plan card:
    /// analysis-role and image-role calls.
    pub fn paid_calls_at_most(&self) -> crate::advisor::spend::Spend {
        use crate::advisor::spend::Spend;
        let analysis = |n: usize| Spend { analysis: n as u64, image: 0 };
        match self {
            Step::Adjust { refine: false, .. } => analysis(1),
            Step::Adjust { refine: true, .. } => analysis(crate::pipeline::EDIT_MAX_CALLS),
            // The spot finder is one analysis call.
            Step::Heal { auto } => analysis(usize::from(*auto)),
            // One image call; the size ladder may re-post once.
            Step::Fill { .. } | Step::Reimagine { .. } => Spend { analysis: 0, image: 2 },
            // One photo's worth: [`Step::paid_calls_for`] counts the photos.
            Step::Each { steps, .. } => steps.iter().map(Step::paid_calls_at_most).fold(Spend::default(), |a, c| Spend { analysis: a.analysis + c.analysis, image: a.image + c.image }),
            _ => Spend::default(),
        }
    }

    /// The most paid model calls this step can make over `photos` photos: an
    /// `each`'s one photo's worth times the photos; any other step's own.
    pub fn paid_calls_for(&self, photos: usize) -> crate::advisor::spend::Spend {
        let one = self.paid_calls_at_most();
        match self {
            Step::Each { .. } => crate::advisor::spend::Spend { analysis: one.analysis * photos as u64, image: one.image * photos as u64 },
            _ => one,
        }
    }

    /// Why this step cannot run inside an `each`, or `None` when it can.
    fn inner_refusal(&self) -> Option<String> {
        let why = match self {
            Step::Look {} | Step::Set { .. } | Step::Denoise {} | Step::Export { .. } | Step::Save {} => return None,
            Step::Adjust { refs, .. } if !refs.is_empty() => "its refs name other photos, and an each runs on many",
            Step::Adjust { refine: false, .. } => return None,
            Step::Adjust { refine: true, .. } => "an adjust there makes one pass: refine is not available on many photos",
            Step::Frame { crop: None, straighten_deg: None, .. } => return None,
            Step::Frame { .. } => "a frame there changes only the aspect and the turn: a crop or a straighten belongs to one photo",
            Step::Each { .. } => "an each cannot stand inside another",
            Step::Tool { area: Area::Box, .. } => "a tool there cannot use the box: the box is drawn on one photo",
            Step::Tool { .. } => return None,
            Step::MakeTool { .. } | Step::DropTool { .. } => "it changes the list of modules, not a photo",
            Step::Measure { .. } | Step::Composite { .. } | Step::Stack { .. } => "it names another photo",
            Step::Heal { .. } | Step::Fill { .. } => "it works on a box or spots found on one photo",
            Step::Reimagine { .. } | Step::Fit {} => "it makes or reads a generated picture",
            Step::Undo { .. } | Step::Redo { .. } | Step::UseCard { .. } | Step::Reset {} => "it walks one photo's history or cards",
        };
        Some(format!("a {} cannot run inside an each: {why}", self.name()))
    }

    /// The step refused when it falls outside what the program can run:
    /// unknown controls, values out of their range, empty words, a region
    /// off the frame. `None` when it is runnable.
    pub fn refusal(&self) -> Option<String> {
        let words = |what: &str, s: &str, max: usize| -> Option<String> {
            if s.trim().is_empty() {
                Some(format!("{what} is empty"))
            } else if s.len() > max {
                Some(format!("{what} is longer than {max} bytes"))
            } else {
                None
            }
        };
        let label = |s: &str| (s.trim().is_empty() || s.len() > NAME_MAX).then(|| "the other photo's label is not a bench label".to_string());
        match self {
            Step::Adjust { direction, refs, .. } => words("the adjust's direction", direction, WORDS_MAX).or_else(|| super::refs::refusal(self.name(), refs, crate::library::REFERENCE_COUNT)),
            Step::Set { values } => {
                if values.is_empty() {
                    return Some("the set names no control".into());
                }
                values.iter().find_map(|v| super::settable(&v.control).map_or_else(
                    || Some(format!("\"{}\" is not a control a set step may change", bounded(&v.control))),
                    |(lo, hi)| (!v.value.is_finite() || v.value < lo || v.value > hi).then(|| format!("{} = {} is outside {lo}..{hi}", v.control, v.value)),
                ))
            }
            Step::Frame { crop, aspect, straighten_deg, turn } => {
                if crop.is_none() && aspect.is_none() && straighten_deg.is_none() && turn.is_none() {
                    return Some("the frame step changes nothing".into());
                }
                if crop.is_some_and(|c| !c.valid()) {
                    return Some("the crop is not a box inside the frame".into());
                }
                if let Some(a) = aspect
                    && super::parse_aspect(a).is_none()
                {
                    return Some(format!("the aspect \"{}\" is not W:H", bounded(a)));
                }
                if straighten_deg.is_some_and(|d| !d.is_finite() || d.abs() > 45.0) {
                    return Some("the straighten angle is outside -45..45 degrees".into());
                }
                turn.filter(|t| !(-3..=3).contains(t)).map(|_| "a turn is -3..3 quarter turns".into())
            }
            Step::Stack { frames, .. } => {
                if frames.is_empty() {
                    Some("a stack names no other frame".into())
                } else {
                    frames.iter().find(|f| f.len() > NAME_MAX || f.trim().is_empty()).map(|_| "a stack frame label is not a bench label".into())
                }
            }
            Step::Measure { other, areas } => {
                if areas.is_empty() {
                    Some("a measure names no area".into())
                } else if areas.len() > 5 {
                    Some("a measure names more than the five areas".into())
                } else {
                    label(other)
                }
            }
            Step::Composite { other, fill, .. } => {
                if fill.len() > 3 {
                    Some("a composite names more than three fill photos".into())
                } else if fill.iter().any(|f| f.trim().eq_ignore_ascii_case(other.trim())) {
                    Some("a fill photo is the photo being put in itself".into())
                } else {
                    label(other).or_else(|| fill.iter().find_map(|f| label(f)))
                }
            }
            Step::Fill { prompt, refs, .. } => {
                prompt.as_deref().and_then(|p| (p.len() > WORDS_MAX).then(|| "the fill's words are too long".into())).or_else(|| super::refs::refusal(self.name(), refs, 1))
            }
            Step::Reimagine { prompt, refs } => words("the reimagine prompt", prompt, WORDS_MAX).or_else(|| super::refs::refusal(self.name(), refs, 1)),
            Step::Export { long_edge, quality, .. } => {
                if long_edge.is_some_and(|e| e > 65_535) {
                    Some("the long edge is over 65535 pixels".into())
                } else {
                    quality.filter(|q| !(1..=100).contains(q)).map(|_| "the JPEG quality is outside 1..100".into())
                }
            }
            Step::Undo { n } | Step::Redo { n } => (*n == 0 || *n > MAX_HISTORY_STEPS).then(|| format!("a history walk is 1..{MAX_HISTORY_STEPS} steps")),
            Step::UseCard { name } => words("the card name", name, NAME_MAX),
            Step::Denoise {} | Step::Heal { .. } | Step::Fit {} | Step::Save {} | Step::Reset {} | Step::Look {} => None,
            Step::Each { steps, .. } => {
                if steps.is_empty() {
                    return Some("an each names no steps".into());
                }
                steps.iter().find_map(|s| s.inner_refusal().or_else(|| s.refusal().map(|why| format!("inside the each, {why}"))))
            }
            Step::MakeTool { name, title, description, params, script, .. } => {
                let m = crate::custom::Module {
                    format: crate::custom::FORMAT,
                    name: name.clone(),
                    title: title.clone(),
                    description: description.clone(),
                    params: params.clone(),
                    script: script.clone(),
                    made: 0,
                };
                m.check().err()
            }
            Step::Tool { name, values, .. } => {
                // A built-in runs as its own steps: the refusal names them.
                if let Some(b) = crate::custom::builtin::find(name) {
                    return Some(b.tool_refusal());
                }
                if let Some(why) = crate::custom::name_refusal(name) {
                    return Some(why);
                }
                values.iter().find(|v| !crate::custom::valid_param_name(&v.param) || !v.value.is_finite()).map(|v| format!("\"{}\" = {} is not a parameter value", bounded(&v.param), v.value))
            }
            Step::DropTool { name } => crate::custom::name_refusal(name),
        }
    }

    /// The step refused against the bench and the canvas, before anything
    /// runs: a photo it names that is not among `bench` (the labels, in
    /// order) or is the `canvas` photo itself, and an area `box` with no box
    /// drawn. `None` when the bench allows it. The refusal is typed, so the
    /// CLI prints its English ([`crate::pair::Refusal::why`]) and the window
    /// words the same kind in the user's language.
    pub fn bench_refusal(&self, bench: &[String], canvas: &str, has_box: bool) -> Option<crate::pair::Refusal> {
        let other = |label: &str| -> Option<crate::pair::Refusal> {
            let want = label.trim().to_uppercase();
            if want == canvas.to_uppercase() {
                Some(crate::pair::Refusal::OtherIsCanvas { other: bounded(&want) })
            } else if !bench.iter().any(|b| b.to_uppercase() == want) {
                Some(crate::pair::Refusal::OtherNotOnBench { other: bounded(&want) })
            } else {
                None
            }
        };
        let no_box = || (!has_box).then_some(crate::pair::Refusal::NoBox);
        match self {
            Step::Stack { frames, .. } => frames.iter().find_map(|f| other(f)),
            Step::Measure { other: o, areas } => other(o).or_else(|| areas.contains(&Area::Box).then(no_box).flatten()),
            Step::Composite { other: o, area, fill, .. } => other(o).or_else(|| fill.iter().find_map(|f| other(f))).or_else(|| (*area == Area::Box).then(no_box).flatten()),
            Step::Tool { area: Area::Box, .. } => no_box(),
            Step::Adjust { refs, .. } | Step::Fill { refs, .. } | Step::Reimagine { refs, .. } => refs.iter().find_map(|r| other(r)),
            _ => None,
        }
    }

    /// The bench labels the step names (in capitals, trimmed): a measure's
    /// or a composite's other photo and its fill photos, a stack's frames,
    /// the reference photos of an adjust, a fill or a reimagine.
    pub fn photos(&self) -> Vec<String> {
        let up = |s: &String| s.trim().to_uppercase();
        match self {
            Step::Measure { other, .. } => vec![up(other)],
            Step::Composite { other, fill, .. } => std::iter::once(other).chain(fill).map(up).collect(),
            Step::Stack { frames, .. } => frames.iter().map(up).collect(),
            _ => self.refs().iter().map(up).collect(),
        }
    }

    /// The bench photos an adjust, a fill or a reimagine is shown as
    /// references, as the planner wrote them; empty for every other step.
    pub fn refs(&self) -> &[String] {
        match self {
            Step::Adjust { refs, .. } | Step::Fill { refs, .. } | Step::Reimagine { refs, .. } => refs,
            _ => &[],
        }
    }
}

/// A reply's steps refused together, beyond each step's own
/// [`Step::refusal`]: a `look` outside an `each`, and one photo measured twice
/// in one run of consecutive measures (the run measures each once, together).
pub fn reply_refusal(steps: &[Step]) -> Option<String> {
    if steps.iter().any(|s| matches!(s, Step::Look {})) {
        return Some("a look runs only inside an each".into());
    }
    let mut run: Vec<String> = Vec::new();
    for s in steps {
        let Step::Measure { other, .. } = s else {
            run.clear();
            continue;
        };
        let who = bounded(&other.trim().to_uppercase());
        if run.contains(&who) {
            return Some(format!("photo {who} is measured twice in one run of measures"));
        }
        run.push(who);
    }
    None
}

/// The areas a pair step names, as the planner writes them.
const AREAS: [&str; 5] = ["all", "sky", "ground", "subject", "box"];

fn bounded(s: &str) -> String {
    s.chars().take(NAME_MAX).collect()
}

/// The strict schema of ONE step: an `anyOf` of one object per step, each
/// with its tag as a one-word enum, every field required (null where the
/// field is optional) and nothing else allowed — the shape of the other
/// strict replies (`advisor::edits::edit_schema`).
pub fn step_schema() -> Value {
    let nullable = |t: &str| json!({"type": [t, "null"]});
    let words = |e: &[&str]| json!({"type": "string", "enum": e});
    let region = json!({"type": "object", "additionalProperties": false, "required": ["left", "top", "right", "bottom"],
        "properties": {"left": {"type": "number"}, "top": {"type": "number"}, "right": {"type": "number"}, "bottom": {"type": "number"}}});
    let controls: Vec<String> = super::settable_controls().into_iter().map(|(n, _)| n.to_string()).collect();
    let labels = json!({"type": "array", "items": {"type": "string"}});
    let param = json!({"type": "object", "additionalProperties": false, "required": ["name", "title", "lo", "hi", "default", "choices", "role", "only"],
        "properties": {"name": {"type": "string"}, "title": {"type": "string"}, "lo": {"type": "number"}, "hi": {"type": "number"}, "default": {"type": "number"},
            "choices": labels, "role": {"anyOf": [{"type": "string", "enum": crate::custom::ROLES}, {"type": "null"}]},
            "only": {"anyOf": [{"type": "object", "additionalProperties": false, "required": ["param", "is"],
                "properties": {"param": {"type": "string"}, "is": {"type": "integer"}}}, {"type": "null"}]}}});
    let fields = |name: &str| -> Vec<(&'static str, Value)> {
        match name {
            "adjust" => vec![("direction", json!({"type": "string"})), ("from", words(&["neutral", "current"])), ("refine", json!({"type": "boolean"})), ("refs", labels.clone())],
            "set" => vec![(
                "values",
                json!({"type": "array", "items": {"type": "object", "additionalProperties": false, "required": ["control", "value"],
                    "properties": {"control": {"type": "string", "enum": controls}, "value": {"type": "number"}}}}),
            )],
            "frame" => vec![
                ("crop", json!({"anyOf": [region, {"type": "null"}]})),
                ("aspect", nullable("string")),
                ("straighten_deg", nullable("number")),
                ("turn", nullable("integer")),
            ],
            "stack" => vec![
                ("kind", words(&["hdr", "fuse", "focus", "noise"])),
                ("frames", json!({"type": "array", "items": {"type": "string"}})),
                ("tripod", json!({"type": "boolean"})),
            ],
            "measure" => vec![("other", json!({"type": "string"})), ("areas", json!({"type": "array", "items": words(&AREAS)}))],
            "composite" => vec![
                ("other", json!({"type": "string"})),
                ("area", words(&AREAS)),
                ("light", json!({"type": "boolean"})),
                ("grain", json!({"type": "boolean"})),
                ("dehaze", json!({"type": "boolean"})),
                ("fill", json!({"type": "array", "items": {"type": "string"}})),
            ],
            "heal" => vec![("auto", json!({"type": "boolean"}))],
            "fill" => vec![("target", words(&["box", "sky", "subject", "found"])), ("prompt", nullable("string")), ("refs", labels.clone())],
            "reimagine" => vec![("prompt", json!({"type": "string"})), ("refs", labels.clone())],
            "export" => vec![
                ("format", json!({"anyOf": [words(&["jpeg", "png", "tiff"]), {"type": "null"}]})),
                ("long_edge", nullable("integer")),
                ("quality", nullable("integer")),
            ],
            "undo" | "redo" => vec![("n", json!({"type": "integer"}))],
            "use_card" | "drop_tool" => vec![("name", json!({"type": "string"}))],
            "make_tool" => vec![
                ("name", json!({"type": "string"})),
                ("title", json!({"type": "string"})),
                ("description", json!({"type": "string"})),
                ("params", json!({"type": "array", "items": param})),
                ("script", json!({"type": "string"})),
                ("replace", json!({"type": "boolean"})),
            ],
            "tool" => vec![
                ("name", json!({"type": "string"})),
                ("values", json!({"type": "array", "items": {"type": "object", "additionalProperties": false, "required": ["param", "value"],
                    "properties": {"param": {"type": "string"}, "value": {"type": "number"}}}})),
                ("area", words(&AREAS)),
            ],
            _ => Vec::new(),
        }
    };
    let variant = |name: &str, fields: Vec<(&'static str, Value)>| {
        let mut props = serde_json::Map::new();
        props.insert("step".into(), words(&[name]));
        let mut required = vec![json!("step")];
        for (k, v) in fields {
            required.push(json!(k));
            props.insert(k.into(), v);
        }
        json!({"type": "object", "additionalProperties": false, "required": required, "properties": props})
    };
    let inner: Vec<Value> = INNER_STEPS.iter().map(|name| variant(name, fields(name))).collect();
    let variants: Vec<Value> = STEP_NAMES
        .iter()
        .map(|name| match *name {
            "each" => variant(name, vec![("over", words(&["bench", "folder"])), ("steps", json!({"type": "array", "items": {"anyOf": inner.clone()}}))]),
            _ => variant(name, fields(name)),
        })
        .collect();
    json!({"anyOf": variants})
}

/// [`step_schema`] for a request: without the module steps, at the top and
/// inside an `each`, while the custom-modules switch is off.
pub fn step_schema_for(modules: bool) -> Value {
    let mut s = step_schema();
    if !modules {
        let tag = |v: &Value| v["properties"]["step"]["enum"][0].as_str().map(str::to_string).unwrap_or_default();
        if let Some(variants) = s["anyOf"].as_array_mut() {
            variants.retain(|v| !MODULE_STEPS.contains(&tag(v).as_str()));
            for v in variants.iter_mut() {
                if let Some(inner) = v.pointer_mut("/properties/steps/items/anyOf").and_then(Value::as_array_mut) {
                    inner.retain(|i| !MODULE_STEPS.contains(&tag(i).as_str()));
                }
            }
        }
    }
    s
}

/// The strict schema of the planner's whole reply, the module steps offered
/// only when `modules` is on.
pub fn reply_schema_for(modules: bool) -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["say", "steps", "ask", "cannot"],
        "properties": {
            "say": {"type": "string"},
            "steps": {"type": "array", "items": step_schema_for(modules)},
            "ask": {"type": ["string", "null"]},
            "cannot": {"type": ["string", "null"]}
        }
    })
}

/// The strict schema of the planner's whole reply, every step offered.
pub fn reply_schema() -> Value {
    reply_schema_for(true)
}

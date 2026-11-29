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

/// One step of a reply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// A tonal / colour edit with AI masks, in the user's own words.
    Adjust { direction: String, from: Start, refine: bool },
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
    /// Generative remove (no prompt) or fill of a region.
    Fill { target: FillTarget, prompt: Option<String> },
    /// A whole-frame generated rendition.
    Reimagine { prompt: String },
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
}

/// Every step's tag, in schema order. The schema, the weight table test and
/// the catalogue the planner reads all walk this list.
pub const STEP_NAMES: [&str; 17] = [
    "adjust", "set", "frame", "denoise", "stack", "measure", "composite", "heal", "fill", "reimagine", "fit", "export", "save", "undo", "redo", "use_card", "reset",
];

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
            _ => Spend::default(),
        }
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
            Step::Adjust { direction, .. } => words("the adjust's direction", direction, WORDS_MAX),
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
            Step::Fill { prompt, .. } => prompt.as_deref().and_then(|p| (p.len() > WORDS_MAX).then(|| "the fill's words are too long".into())),
            Step::Reimagine { prompt } => words("the reimagine prompt", prompt, WORDS_MAX),
            Step::Export { long_edge, quality, .. } => {
                if long_edge.is_some_and(|e| e > 65_535) {
                    Some("the long edge is over 65535 pixels".into())
                } else {
                    quality.filter(|q| !(1..=100).contains(q)).map(|_| "the JPEG quality is outside 1..100".into())
                }
            }
            Step::Undo { n } | Step::Redo { n } => (*n == 0 || *n > MAX_HISTORY_STEPS).then(|| format!("a history walk is 1..{MAX_HISTORY_STEPS} steps")),
            Step::UseCard { name } => words("the card name", name, NAME_MAX),
            Step::Denoise {} | Step::Heal { .. } | Step::Fit {} | Step::Save {} | Step::Reset {} => None,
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
            _ => None,
        }
    }

    /// The bench labels the step names (in capitals, trimmed): a measure's
    /// or a composite's other photo and its fill photos, a stack's frames.
    pub fn photos(&self) -> Vec<String> {
        let up = |s: &String| s.trim().to_uppercase();
        match self {
            Step::Measure { other, .. } => vec![up(other)],
            Step::Composite { other, fill, .. } => std::iter::once(other).chain(fill).map(up).collect(),
            Step::Stack { frames, .. } => frames.iter().map(up).collect(),
            _ => Vec::new(),
        }
    }
}

/// A reply's steps refused together, beyond each step's own
/// [`Step::refusal`]: one photo measured twice in one run of consecutive
/// measures (the run measures each once, together).
pub fn reply_refusal(steps: &[Step]) -> Option<String> {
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
    let fields = |name: &str| -> Vec<(&'static str, Value)> {
        match name {
            "adjust" => vec![("direction", json!({"type": "string"})), ("from", words(&["neutral", "current"])), ("refine", json!({"type": "boolean"}))],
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
            "fill" => vec![("target", words(&["box", "sky", "subject", "found"])), ("prompt", nullable("string"))],
            "reimagine" => vec![("prompt", json!({"type": "string"}))],
            "export" => vec![
                ("format", json!({"anyOf": [words(&["jpeg", "png", "tiff"]), {"type": "null"}]})),
                ("long_edge", nullable("integer")),
                ("quality", nullable("integer")),
            ],
            "undo" | "redo" => vec![("n", json!({"type": "integer"}))],
            "use_card" => vec![("name", json!({"type": "string"}))],
            _ => Vec::new(),
        }
    };
    let variants: Vec<Value> = STEP_NAMES
        .iter()
        .map(|name| {
            let mut props = serde_json::Map::new();
            props.insert("step".into(), words(&[name]));
            let mut required = vec![json!("step")];
            for (k, v) in fields(name) {
                required.push(json!(k));
                props.insert(k.into(), v);
            }
            json!({"type": "object", "additionalProperties": false, "required": required, "properties": props})
        })
        .collect();
    json!({"anyOf": variants})
}

/// The strict schema of the planner's whole reply.
pub fn reply_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["say", "steps", "ask", "cannot"],
        "properties": {
            "say": {"type": "string"},
            "steps": {"type": "array", "items": step_schema()},
            "ask": {"type": ["string", "null"]},
            "cannot": {"type": ["string", "null"]}
        }
    })
}

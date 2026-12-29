//! The PLANNER: one analysis-role call that reads the conversation, the
//! state and the pictures, and answers what to say and which steps to run.

use base64::Engine;
use serde_json::Value;

use super::{settable_controls, Cancel, Step, Transcript, TRANSCRIPT_MAX_BYTES};
use crate::advisor::analysis::AnalysisRole;
use crate::advisor::{AdvisorError, BoundedUntrustedText, VisionFrame, VisionRequest};
use crate::config::Config;
use crate::recipe::EditRecipe;

/// The planner's answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    /// What to tell the user, in the app's language and plain words.
    pub say: String,
    /// What to run, in order; empty for an answer only.
    pub steps: Vec<Step>,
    /// A question back to the user, instead of steps.
    pub ask: Option<String>,
    /// What was asked and is not something v1 can do, said plainly.
    pub cannot: Option<String>,
}

/// One photo on the bench: its label ("A", "B", …), what it is and its size.
/// The planner is never told a file name.
#[derive(Debug, Clone)]
pub struct BenchPhoto {
    pub label: String,
    pub raw: bool,
    pub width: u32,
    pub height: u32,
}

impl BenchPhoto {
    /// What the planner is told of the photo at `path` under `label`: its
    /// kind and the size of the frame a develop of it lands in, read from
    /// the file's header (a RAW's sensor frame, not its embedded preview's);
    /// 0 x 0 when the header cannot be read, which the planner is told as
    /// a size unknown.
    pub fn of(label: String, path: &std::path::Path) -> Self {
        let raw = crate::decode::is_raw(path);
        let (width, height) = crate::decode::frame_size(path).map_or((0, 0), |(w, h)| (w as u32, h as u32));
        BenchPhoto { label, raw, width, height }
    }

    /// The size as the bench line says it.
    fn size(&self) -> String {
        if self.width == 0 || self.height == 0 { "size unknown".to_string() } else { format!("{} x {}", self.width, self.height) }
    }
}

/// What the planner is told about the state.
pub struct View<'a> {
    /// The app language `say` is written in, as a name ("English",
    /// "Simplified Chinese").
    pub language: &'a str,
    /// The active card's name and its develop.
    pub card: &'a str,
    pub recipe: &'a EditRecipe,
    /// Every card's name, the active one included.
    pub cards: &'a [String],
    pub bench: &'a [BenchPhoto],
    /// The label of the bench photo on the canvas — the one every step works
    /// on. The CLI's photograph is always "A"; the window's is whichever the
    /// user put on the canvas.
    pub canvas: &'a str,
    /// The box the user drew on the canvas, if any — in the frame a `frame`
    /// step's crop is written in (fractions of the photo as turned and
    /// straightened, before the crop).
    pub region: Option<super::Region>,
    /// How many steps undo and redo can walk.
    pub undo: usize,
    pub redo: usize,
    /// The saved custom modules as the planner reads them
    /// ([`crate::custom::planner_lines`]); `None` while the switch is off,
    /// and the three module steps are then neither described nor offered.
    pub modules: Option<&'a [String]>,
    /// The other bench photos the call has no picture of
    /// ([`super::Budgeted::unpictured`]), which the request names.
    pub unpictured: &'a [String],
}

/// The bounds on the reply's words.
const SAY_MAX_BYTES: usize = 4_000;

/// The planner's standing text: the task, the steps, the reply's fields.
const SYSTEM: &str = "You plan the work of the workshop of a photo editing app. A photographer \
talks to you about one photograph. You answer what to say back to them and which steps the app \
runs, in order. The app runs every step with its own tools and reports to the photographer how \
each one went; you do not run anything yourself.\n\n\
The steps:\n\
- adjust: changes the look of the photograph — light, tone, colour, and areas of it such as the \
sky or the subject — as the photographer describes it. direction: the photographer's own words \
for the change, as they wrote them. from: current changes the develop as it stands, neutral \
starts again from the photograph as it opened. refine: false makes one pass; true lets the app \
check the result against the words and rework it, which takes longer and more paid calls — \
use it when the photographer asks for that. refs: when the photographer wants this photograph to \
look like other bench photos, their labels (at most 3), each shown to the step as that photo's \
current develop; else empty.\n\
- set: gives values to controls outside the look (detail, noise, lens corrections, vignette, \
grain and the like), each from the list of CONTROLS.\n\
- frame: crop (a box, each edge 0..1 of the frame), aspect (W:H), straighten_deg, turn \
(clockwise quarter turns, negative for counter-clockwise); null for what stays.\n\
- denoise: AI noise removal into a new card.\n\
- stack: merges this photograph with other photographs on the bench, named by their labels in \
frames: hdr (an exposure bracket into one frame that holds the whole range), fuse (a bracket \
blended), focus (a focus sweep sharp throughout), noise (repeated frames into one with less \
noise); tripod true when the frames were taken from a tripod and need no aligning.\n\
- measure: puts the bench photo named in other onto this photograph and measures how well each \
of areas (all, sky, ground, subject, box) lines up and where the two disagree, for when the \
photographer wants something of another photograph; it ends your reply, and its numbers and a \
map of the disagreement come back to you before anything after it runs.\n\
- composite: puts area of the bench photo named in other into this photograph as a new card, \
with its light, grain and haze matched to this photograph where light, grain and dehaze are \
true, for when the photographer wants that part of this photograph taken from the other; fill \
names more bench photos taken at the same time as other that reach where other does not (an \
edge of the frame other misses), or is empty.\n\
Several measure steps may stand together, one for each photo to look at, and several composite \
steps run in order, each on the new card the one before it made.\n\
- heal: removes spots and blemishes; auto true finds them itself, false heals the box the \
photographer drew.\n\
- fill: the image model regenerates a region — target box (the box the photographer drew), \
sky, subject, or found (the image model finds the area from the words); prompt says what should \
be there, null removes what is there. refs: when the photographer wants the look or something of \
another bench photo, its label (one), shown to the image model as that photo's current develop; \
else empty.\n\
- reimagine: a whole new generated rendition of the photograph from prompt; refs as for fill.\n\
- fit: turns the latest generated rendition into the app's controls.\n\
- export: writes a file; format, long_edge and quality null for the defaults.\n\
- save: saves the develop.\n\
- undo and redo walk n steps of the history; use_card switches to the card of that name; reset \
goes back to the photograph as it opened.\n\
- each: runs steps on every OTHER photo of over — bench (the other photos on the bench) or folder \
(the other photos of the folder) — one photo after another, and saves each photo's develop when \
its steps are done. Its steps may be look (gives that photo this card's look, its crop left out), \
adjust with refine false and empty refs, set, frame (aspect and turn only), denoise, export and save. The \
photograph itself is not among them: to change it too, put the same steps before the each.\n\n\
Answer with no steps when the message needs none. When you need to know something from the \
photographer first, put the question in ask and give no steps. When what is asked is not \
something these steps can do, say so in cannot, plainly, and offer the nearest thing they can \
do. say is written to the photographer in plain words, without control names or technical \
terms: what you are going to do, or your answer.";

/// The planner's standing text on custom modules, added while the switch is
/// on: the three steps and the formula language, its functions from
/// [`crate::formula::FUNCTIONS`].
fn modules_text() -> String {
    let functions = crate::formula::FUNCTIONS.iter().map(|(n, a)| format!("{n}({a})")).collect::<Vec<_>>().join("; ");
    format!(
        "Custom modules: tools the photographer asks you to write once and uses again, listed under MODULES.\n\
         - make_tool: writes one. name is 1 to {} lowercase letters, digits and dashes (no spaces, no \
         underscores); title and description say what it does in the photographer's words; params are at most {} numbers a slider sets (name a lowercase word that is not a given name or a function, title, lo, hi, \
         default, and choices, role and only, below); script is the formula below; replace is true only when the \
         photographer asks to change or replace the module of that name. The app checks it and tries it on this photograph at a small size before it keeps \
         it; the photograph does not change.\n\
         - tool: runs a module of MODULES on the active card over area (all, sky, ground, subject, box) into a new \
         card; values give some of its params, the others take their defaults. It may stand inside an each, \
         without the box.\n\
         - drop_tool: deletes a module of MODULES; the cards it made stay.\n\
         To change a module of MODULES, write it whole again under its name with replace true: what the photographer \
         asks for changed, and every other param (its name, range, choices, role and only) and line of its script as \
         MODULES gives it. One that MODULES gives without its script cannot be changed: say so in cannot.\n\
         A param is a plain slider with choices [], role null and only null. Give it the control that fits:\n\
         - choices: {} to {} words the photographer picks one of; lo 0, hi the number of words less one, default a \
         whole number, role null. The script reads 0, 1, 2.\n\
         - only: the param shows only while another param, one with choices, stands at choice number is.\n\
         - role hue: a colour strip with an eyedropper, 0 to 360 degrees. role tint: from 0, how strongly that hue \
         is laid on.\n\
         - role across and role down: a point the photographer places on the photograph, as a light's place; always \
         the two together, both 0 to 1 (as x and y), or both as far past the two edges, -0.5 to 1.5.\n\
         - role peek: a button that shows what the module works on; 0 to 1, default 0, and at 1 the script gives that \
         as out.\n\
         - role lights: a strip with two edges for a range of brightness; role hues: the same for a range of colours, \
         with an eyedropper. Use them wherever the photographer is to choose which brightness or which colours the \
         module works on. A strip is FOUR params one after the other, all with that role and one title: begins, full \
         from, full to, ends; in rising order; lights 0 to 100, dark to bright as the eye sees it, so lin(v / 100) \
         is the linear brightness; hues 0 to 360, 0, 0, 360, 360 for every colour, and a range past red has its end \
         below its start, so the script measures hues around the circle from the first. With e = enc(src), a pixel's hue \
         is atan2(0.866 * (green(e) - blue(e)), red(e) - (green(e) + blue(e)) / 2) * 57.3, plus 360 where below 0.\n\
         Each role is used once in a module (a strip's by its four), and a param with a role has only null.\n\
         A script is lines name = expression, the last one out = an image. Values are linear light, 1 the white. \
         Given: src (the image), r, g, b (its channels), x and y (0..1 across and down), area (1 inside the step's \
         area and 0 outside, as the area comes cut; blur it to soften the edge), and each param by its name. \
         Numbers, + - * /, < > <= >= (1 or 0), parentheses, and these functions: {functions}. The app clamps out \
         to 0..1 and puts it into the photograph by area.",
        crate::library::NAME_MAX,
        crate::custom::PARAMS_MAX,
        crate::custom::CHOICES_MIN,
        crate::custom::CHOICES_MAX
    )
}

/// Why the planner is called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause<'a> {
    /// The photographer's new message.
    New(&'a str),
    /// A step for the last message failed, or the reply to it could not be
    /// used; the transcript says how.
    Failed,
    /// The reply's `measure` step ran; the transcript holds its numbers.
    Measured,
}

/// The long edge of a bench photo's picture for the planner, px.
pub const BENCH_PICTURE_EDGE: u32 = 1024;

/// The captions of the planner's pictures, the PROGRAM's words: the request
/// reads "IMAGE n is <caption>." for the n-th picture.
pub mod caption {
    /// The active card's rendition (always the first picture).
    pub const CANVAS: &str = "the photograph as the active card shows it now";
    /// The photograph as it opened.
    pub const OPENED: &str = "the photograph as it opened";

    /// Bench photo `label` as it opened.
    pub fn bench(label: &str) -> String {
        format!("bench photo {label} as it opened")
    }

    /// A measure's map of `canvas` and `other`.
    pub fn map(canvas: &str, other: &str) -> String {
        format!(
            "the map of where {canvas} and {other} disagree, on {canvas} shown grey: red where {other} sees it from another \
             viewpoint, yellow where it is lit differently, blue where the content itself differs, flat pale grey where there is \
             too little detail to compare, violet where {other} does not reach; only the areas asked about are marked"
        )
    }
}

/// The bench photos' pictures for the planner, made once per photo and kept
/// by path.
#[derive(Debug, Default, Clone)]
pub struct PictureCache(std::collections::HashMap<std::path::PathBuf, Vec<u8>>);

impl PictureCache {
    /// The picture of `path`, made by `make` the first time it is asked for.
    pub fn get(&mut self, path: &std::path::Path, make: impl FnOnce(&std::path::Path) -> anyhow::Result<Vec<u8>>) -> anyhow::Result<Vec<u8>> {
        if let Some(j) = self.0.get(path) {
            return Ok(j.clone());
        }
        let j = make(path)?;
        self.0.insert(path.to_path_buf(), j.clone());
        Ok(j)
    }
}

/// The planner's request: the state, the controls `set` may change, the
/// conversation, the captioned pictures and why it is called.
fn request(view: &View<'_>, transcript: &Transcript, cause: Cause<'_>, pictures: &[(String, Vec<u8>)]) -> VisionRequest {
    let (controls, masks) = crate::advisor::controls_text::describe(view.recipe);
    let bench = view
        .bench
        .iter()
        .map(|b| format!("{} ({}, {})", b.label, if b.raw { "RAW" } else { "image" }, b.size()))
        .collect::<Vec<_>>()
        .join("; ");
    let unpictured = if view.unpictured.is_empty() { String::new() } else { format!(" There is no picture of {} among the images.", view.unpictured.join(", ")) };
    let settable = settable_controls().into_iter().map(|(n, (lo, hi))| format!("{n} {lo}..{hi}")).collect::<Vec<_>>().join(", ");
    let region = view.region.map_or_else(
        || "none".to_string(),
        |r| format!("left {:.3}, top {:.3}, right {:.3}, bottom {:.3}", r.left, r.top, r.right, r.bottom),
    );
    let mut text = format!(
        "Write say, ask and cannot in {}.\n\nSTATE\nThe photograph on the canvas is {}. Bench: {bench}.{unpictured}\n\
         Active card: \"{}\". Cards: {}.\nUndo can go back {} step(s), redo forward {}.\n\
         The box the photographer drew: {region}.\nThe active card's controls:\n{controls}\n",
        view.language,
        view.canvas,
        view.card,
        view.cards.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", "),
        view.undo,
        view.redo,
    );
    if !masks.is_empty() {
        text.push_str(&format!("Its masks: {}.\n", masks.join(", ")));
    }
    text.push_str(&format!("\nCONTROLS a set step may change: {settable}.\n"));
    if let Some(lines) = view.modules {
        let saved = if lines.is_empty() { "none".to_string() } else { lines.join("\n") };
        text.push_str(&format!("\nMODULES: {saved}.\n"));
    }
    if !transcript.is_empty() {
        text.push_str(&format!("\nTHE CONVERSATION SO FAR\n{}\n", transcript.render(TRANSCRIPT_MAX_BYTES)));
    }
    let captions: Vec<String> = pictures.iter().enumerate().map(|(i, (c, _))| format!("IMAGE {} is {c}.", i + 1)).collect();
    if !captions.is_empty() {
        text.push_str(&format!("\n{}", captions.join(" ")));
    }
    match cause {
        Cause::New(user_text) => text.push_str(&format!("\n\nTHE PHOTOGRAPHER NOW SAYS\n{}", user_text.trim())),
        Cause::Failed => text.push_str(
            "\n\nA step for the photographer's last message failed, or your reply to it could not be used; the \
             conversation says how. Answer that message again: take another route, or tell them.",
        ),
        Cause::Measured => text.push_str(
            "\n\nThe measure step of your last reply ran; the conversation has its numbers. Answer the photographer's \
             last message again with them: the steps to run now, or what to tell them.",
        ),
    }
    let frames = pictures
        .iter()
        .map(|(_, j)| VisionFrame { b64: base64::engine::general_purpose::STANDARD.encode(j), detail: "high" })
        .collect();
    let system = match view.modules {
        Some(_) => format!("{SYSTEM}\n\n{}", modules_text()),
        None => SYSTEM.to_string(),
    };
    VisionRequest { system: Some(system), instruction: text, frames, schema: Some(("workshop_reply", super::step::reply_schema_for(view.modules.is_some()))) }
}

fn refuse(why: impl Into<String>) -> AdvisorError {
    AdvisorError::ModelFailure(format!("the workshop reply {}", why.into()))
}

/// The reply out of the model's text, strictly: the four fields, every step
/// one of the schema's (an unknown step or field is refused), and every step
/// runnable ([`Step::refusal`]). Words are bounded and scrubbed of `secrets`.
pub fn parse_reply(text: &str, secrets: &[&str]) -> Result<Reply, AdvisorError> {
    let v: Value = serde_json::from_str(crate::advisor::strip_code_fence(text))?;
    let o = v.as_object().ok_or_else(|| refuse("is not an object"))?;
    if let Some(k) = o.keys().find(|k| !["say", "steps", "ask", "cannot"].contains(&k.as_str())) {
        return Err(refuse(format!("has an unknown field \"{}\"", k.chars().take(64).collect::<String>())));
    }
    let words = |key: &str| -> Result<Option<String>, AdvisorError> {
        match o.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
            Some(Value::String(s)) => Ok(Some(BoundedUntrustedText::new(s.trim(), SAY_MAX_BYTES, secrets).into_string())),
            Some(_) => Err(refuse(format!("has a {key} that is not text"))),
        }
    };
    let say = words("say")?.unwrap_or_default();
    let steps_json = match o.get("steps") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.clone(),
        Some(_) => return Err(refuse("has steps that are not a list")),
    };
    let mut steps = Vec::with_capacity(steps_json.len());
    for (i, s) in steps_json.into_iter().enumerate() {
        let mut step: Step = serde_json::from_value(s).map_err(|e| refuse(format!("step {} is not a step the app has ({e})", i + 1)))?;
        // A module's words are kept in a file and shown again: scrubbed as
        // say is; its own bounds are the refusal's.
        if let Step::MakeTool { title, description, params, .. } = &mut step {
            let scrub = |s: &mut String| *s = BoundedUntrustedText::new(s.trim(), SAY_MAX_BYTES, secrets).into_string();
            scrub(title);
            scrub(description);
            params.iter_mut().flat_map(|p| std::iter::once(&mut p.title).chain(&mut p.choices)).for_each(scrub);
        }
        if let Some(why) = step.refusal() {
            return Err(refuse(format!("step {} ({}) is refused: {why}", i + 1, step.name())));
        }
        steps.push(step);
    }
    if let Some(why) = super::step::reply_refusal(&steps) {
        return Err(refuse(format!("is refused: {why}")));
    }
    Ok(Reply { say, steps, ask: words("ask")?, cannot: words("cannot")? })
}

/// ONE planner call on the analysis role, the short form.
/// `user_text` is the photographer's new message; empty, the call is a
/// RE-PLAN after a failure ([`Cause::Failed`]). `frames` are JPEGs at the
/// advisor's preview edge: IMAGE 1 the active card's rendition, IMAGE 2
/// (optional) the photograph as it opened. [`plan_with`] is the whole form.
pub fn plan(cfg: &Config, view: &View<'_>, transcript: &Transcript, user_text: &str, frames: &[Vec<u8>], cancel: &Cancel) -> Result<Reply, AdvisorError> {
    let cause = if user_text.trim().is_empty() { Cause::Failed } else { Cause::New(user_text) };
    let pictures: Vec<(String, Vec<u8>)> = frames.iter().zip([caption::CANVAS, caption::OPENED]).map(|(j, c)| (c.to_string(), j.clone())).collect();
    plan_with(cfg, view, transcript, cause, &pictures, cancel)
}

/// ONE planner call on the analysis role, for `cause`. `pictures` are
/// JPEGs, each with the program's caption ([`caption`]), the active card's
/// rendition first; the request numbers them IMAGE 1, 2, … in this order.
/// Nothing starts once `cancel` is raised, and the call watches it while it
/// runs.
pub fn plan_with(
    cfg: &Config,
    view: &View<'_>,
    transcript: &Transcript,
    cause: Cause<'_>,
    pictures: &[(String, Vec<u8>)],
    cancel: &Cancel,
) -> Result<Reply, AdvisorError> {
    cancel.scope(|| {
        cancel.check()?;
        let role = AnalysisRole::from_config(cfg)?;
        let req = request(view, transcript, cause, pictures);
        let text = role.vision(&req, crate::advisor::PROPOSE_TIMEOUT_SECS, "could not locate structured output in the workshop reply")?;
        parse_reply(&text, &role.secrets())
    })
}

#[cfg(test)]
pub(crate) fn request_text(view: &View<'_>, transcript: &Transcript, user_text: &str) -> (String, String) {
    let r = request(view, transcript, Cause::New(user_text), &[]);
    (r.system.unwrap_or_default(), r.instruction)
}

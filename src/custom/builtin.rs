//! The BUILT-IN modules: modules whose work is a step the program already
//! has. They stand in the catalogue ([`super::list`]) and in the window's
//! module list before the written ones, with no script and no file; they
//! cannot be replaced or dropped, and no written module may take their names
//! ([`super::name_refusal`]). They are not behind the custom-modules switch:
//! the switch is about running scripts the model wrote, and a built-in runs
//! the program's own code only.
//!
//! A built-in is one entry of [`ALL`]: its name, its title and description
//! (the window's i18n keys), its inputs, and its buttons, each building the
//! [`Step`] the planner's JSON would give for the same choices. The window
//! draws every entry from this table, so the next built-in is one more entry,
//! not new window code.

use crate::pair::{Area, Params};
use crate::workshop::Step;

/// One input of a built-in.
// No PartialEq: a switch holds a function, and functions are not compared.
#[derive(Debug, Clone, Copy)]
pub enum Input {
    /// Another photo on the bench (not the one on the canvas).
    Photo,
    /// More bench photos (a composite's fill), in the order they are ticked.
    Fill,
    /// The area the step works on.
    Area,
    /// A switch: its word in the step, its title (an i18n key), and its
    /// default, read from the program's own value.
    Switch { word: &'static str, title: &'static str, default: fn() -> bool },
}

/// What the photographer chose for a built-in's inputs: the other photo and
/// the fill photos by their bench letters, the area, and the switches in the
/// order the inputs list them.
#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    pub photo: Option<String>,
    pub fill: Vec<String>,
    pub area: Area,
    pub switches: Vec<bool>,
}

/// A button of a built-in: its title and hover (i18n keys), and the step it
/// builds from the choices (`None` while a needed input is not chosen).
#[derive(Debug, Clone, Copy)]
pub struct Button {
    pub title: &'static str,
    pub hover: &'static str,
    pub build: fn(&Choices) -> Option<Step>,
}

/// A built-in module.
#[derive(Debug)]
pub struct BuiltIn {
    /// A valid module name ([`super::valid_name`]).
    pub name: &'static str,
    /// The window's i18n keys.
    pub title: &'static str,
    pub description: &'static str,
    /// The steps that do its work: what a `tool` step naming it is told to
    /// use instead.
    pub steps: &'static [&'static str],
    /// The command that runs it on the command line.
    pub command: &'static str,
    pub inputs: &'static [Input],
    pub buttons: &'static [Button],
}

impl BuiltIn {
    /// The choices it starts with: no photo chosen, no fill, the program's
    /// own default area, and each switch at its default.
    pub fn defaults(&self) -> Choices {
        let switches = self.inputs.iter().filter_map(|i| if let Input::Switch { default, .. } = i { Some(default()) } else { None }).collect();
        Choices { photo: None, fill: Vec::new(), area: Params::default().area, switches }
    }

    /// Why a `tool` step naming it is refused: the step to use instead.
    pub fn tool_refusal(&self) -> String {
        format!("\"{}\" is a built-in module and runs as the {} step, not as a tool: use that step", self.name, self.steps.join(" or "))
    }
}

// The composite's switches start as the program's own default for a
// composite (`pair::Params::default()`, which the pair CLI takes too): one
// definition, read here, not a third copy.
fn light() -> bool {
    Params::default().light
}
fn grain() -> bool {
    Params::default().grain
}
fn dehaze() -> bool {
    Params::default().dehaze
}

/// The composite's `measure`: the other photo over the chosen area.
fn measure(c: &Choices) -> Option<Step> {
    Some(Step::Measure { other: c.photo.clone()?, areas: vec![c.area] })
}

/// The composite itself: the switches in the inputs' order (light, grain,
/// dehaze).
fn composite(c: &Choices) -> Option<Step> {
    let [light, grain, dehaze] = c.switches[..] else { return None };
    Some(Step::Composite { other: c.photo.clone()?, area: c.area, light, grain, dehaze, fill: c.fill.clone() })
}

/// A key of the window's i18n catalogue: the English the window shows and
/// translates. Only these literals are keys (the i18n audit collects the
/// arguments of this call, `scripts/audit_i18n.py`); the names, the step
/// words and the command stay as they are.
const fn ui_words(english: &'static str) -> &'static str {
    english
}

/// Every built-in, in the order they are listed.
pub static ALL: [BuiltIn; 1] = [BuiltIn {
    name: "composite",
    title: ui_words("Two-photo composite"),
    description: ui_words("Bring part of another photo on the bench into this one, with its light, grain and haze matched, as a new card. Measure first to see how well the two line up."),
    steps: &["measure", "composite"],
    command: "autoshade pair composite",
    inputs: &[
        Input::Photo,
        Input::Area,
        Input::Switch { word: "light", title: ui_words("Match the light"), default: light },
        Input::Switch { word: "grain", title: ui_words("Match the grain"), default: grain },
        Input::Switch { word: "dehaze", title: ui_words("Take off the haze"), default: dehaze },
        Input::Fill,
    ],
    buttons: &[
        Button { title: ui_words("Measure"), hover: ui_words("See how well the two photos line up first; nothing changes"), build: measure },
        Button { title: ui_words("Run…"), hover: ui_words("Put the composite on the plan card; it runs when you continue"), build: composite },
    ],
}];

/// The built-in named `name`.
pub fn find(name: &str) -> Option<&'static BuiltIn> {
    ALL.iter().find(|b| b.name == name)
}

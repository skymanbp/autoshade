//! The executor's custom-module steps ([`crate::custom`]): `make_tool`,
//! `tool` and `drop_tool`, their checks before a step runs or waits — the
//! switch, the module and the values it is given — and the lines the
//! PROGRAM says from what a run measured. The window runs the same library
//! functions ([`crate::custom::make`], [`crate::custom::run_files`]) and says
//! the same lines ([`made_note`], [`ran_note`], [`caveats`]).
//!
//! A module runs on the active card's pixels as a composite reads A, and
//! writes a new master and card the way a composite does; `make_tool` tries
//! the module on a small copy of them and changes nothing of the photo.

use serde_json::json;

use super::{jpeg, note, refused, Session, Tools};
use crate::config::Config;
use crate::custom::{self, Module, Ran, RunJob};
use crate::rationale::Note;
use crate::recipe::EditRecipe;
use crate::workshop::{keys, Outcome, Step, ToolValue};

/// A `tool` step's values as [`Module::values`] takes them.
pub fn given(values: &[ToolValue]) -> Vec<(String, f64)> {
    values.iter().map(|v| (v.param.clone(), v.value)).collect()
}

/// The module a `make_tool` step writes, made now; `None` for any other step.
pub fn module_of(step: &Step) -> Option<Module> {
    let Step::MakeTool { name, title, description, params, script, .. } = step else { return None };
    Some(Module {
        format: custom::FORMAT,
        name: name.clone(),
        title: title.clone(),
        description: description.clone(),
        params: params.clone(),
        script: script.clone(),
        made: custom::now(),
    })
}

/// A share 0..1 as the notes write it: per cent, one decimal.
fn pct(share: f32) -> String {
    format!("{:.1}", share * 100.0)
}

fn round4(v: f32) -> f32 {
    (v * 10_000.0).round() / 10_000.0
}

/// The line of a module made: its title and name, and the share of the small
/// copy's pixels it changed.
pub fn made_note(m: &Module, ran: &Ran) -> Note {
    note(keys::TOOL_MADE, vec![("title", m.title.clone()), ("name", m.name.clone()), ("changed", pct(ran.changed))])
}

/// The line of a module run into the card `card`.
pub fn ran_note(m: &Module, card: &str, ran: &Ran) -> Note {
    ran_note_of(m, card, ran.changed)
}

/// [`ran_note`] from the share of pixels changed alone (the window names the
/// card after the run's picture has gone to its master).
pub fn ran_note_of(m: &Module, card: &str, changed: f32) -> Note {
    note(keys::TOOL_RAN, vec![("title", m.title.clone()), ("card", card.to_string()), ("changed", pct(changed))])
}

/// The program's lines after a run: the pixels that came out as no number
/// and kept the photo's own value, when there were any.
pub fn caveats(ran: &Ran) -> Vec<Note> {
    if ran.nonfinite == 0 {
        Vec::new()
    } else {
        vec![note(keys::TOOL_NONFINITE, vec![("count", ran.nonfinite.to_string())])]
    }
}

/// What the planner reads of a run, under 600 bytes: measured numbers only.
pub fn facts(m: &Module, ran: &Ran) -> serde_json::Value {
    json!({
        "module": m.name, "changed": round4(ran.changed), "mean_change": ran.mean_change.map(round4),
        "nonfinite": ran.nonfinite, "planes": ran.planes, "estimate_mb": ran.estimate_mb,
    })
}

impl Session {
    /// The saved modules as the planner reads them, while the switch is on.
    pub(super) fn planner_modules(&self) -> Option<Vec<String>> {
        self.modules.then(custom::planner_lines)
    }

    /// The module steps refused before they run or wait, inside an `each`
    /// too: any of them while the switch is off; a `tool` whose module cannot
    /// be used or that is given a value it does not take; a `drop_tool` of
    /// no module.
    pub(super) fn tool_preflight(&self, step: &Step) -> Option<Outcome> {
        let one = |s: &Step| -> Option<Outcome> {
            match s {
                Step::MakeTool { .. } | Step::Tool { .. } | Step::DropTool { .. } if !self.modules => Some(Outcome::failed(note(keys::TOOLS_OFF, Vec::new()))),
                Step::Tool { name, values, .. } => custom::load(name).and_then(|m| m.values(&given(values))).err().map(refused),
                Step::DropTool { name } if !custom::valid_name(name) || !custom::path(name).is_file() => {
                    Some(refused(format!("there is no module named \"{}\"", name.chars().take(32).collect::<String>())))
                }
                _ => None,
            }
        };
        match step {
            Step::Each { steps, .. } => steps.iter().find_map(one),
            _ => one(step),
        }
    }

    /// `make_tool`, `tool` and `drop_tool`.
    pub(super) fn tool_step(&mut self, cfg: &Config, tools: &Tools<'_>, step: &Step) -> anyhow::Result<Outcome> {
        if let Some(o) = self.tool_preflight(step) {
            return Ok(o);
        }
        let (a, part) = (self.source(), crate::pipeline::photo_base_part(&self.photo));
        match step {
            Step::MakeTool { replace, .. } => {
                let Some(m) = module_of(step) else { unreachable!("matched above") };
                let ran = custom::make(cfg, tools.sink, &m, *replace, &a, &self.photo, &part)?;
                let mut o = Outcome::done(made_note(&m, &ran), facts(&m, &ran)).with_caveats(caveats(&ran));
                o.preview = jpeg(&ran.picture).ok();
                Ok(o)
            }
            Step::Tool { name, values, area } => {
                let m = custom::load(name).map_err(anyhow::Error::msg)?;
                let checked = m.check().map_err(anyhow::Error::msg)?;
                let values = m.values(&given(values)).map_err(anyhow::Error::msg)?;
                let region = self.master_box(&a);
                let job = RunJob { a: &a, a_source: &self.photo, part: &part, area: *area, region, cap: None };
                let mut ran = custom::run_files(cfg, tools.sink, &m, &checked, &values, &job)?;
                // The full-size picture is handed on, not copied; what the
                // lines read of the run stays.
                let picture = std::mem::replace(&mut ran.picture, image::DynamicImage::new_rgb8(0, 0));
                // A claimed fresh name, so no file is ever overwritten.
                let out = crate::pipeline::claim_numbered(&crate::pipeline::default_out(&self.photo, "module", "tif"))?;
                if let Err(e) = crate::pipeline::save_master(&out, picture, ran.baked.as_ref()) {
                    let _ = std::fs::remove_file(&out);
                    return Err(e);
                }
                let card = self.add_card(&m.title, EditRecipe::default(), Some(out), false);
                let mut f = facts(&m, &ran);
                f["area"] = json!(area);
                f["card"] = json!(card);
                Ok(Outcome::done(ran_note(&m, &card, &ran), f).with_card(card).with_caveats(caveats(&ran)))
            }
            Step::DropTool { name } => {
                custom::delete(name).map_err(anyhow::Error::msg)?;
                Ok(Outcome::done(note(keys::TOOL_DROPPED, vec![("name", name.clone())]), json!({"module": name})))
            }
            _ => Ok(refused("the step is not a module step")),
        }
    }
}

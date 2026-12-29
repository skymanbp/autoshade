//! A plug-in's presets: named sets of its slider values, one file per
//! plug-in (`<store>/modules/presets/<module>.json`). Values are kept by the
//! slider's name, so a module written again keeps the presets that still fit.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{shipped, Module, Role, TITLE_MAX_CHARS};

/// The most presets a plug-in has.
pub const PRESETS_MAX: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub title: String,
    pub values: BTreeMap<String, f64>,
    /// One the plug-in came with ([`shipped::presets`]; no file says so): it
    /// can be neither deleted nor saved over.
    #[serde(skip)]
    pub fixed: bool,
}

const FIXED: &str = "this preset came with the plug-in and stays as it is";

impl Preset {
    /// The slider values this preset sets on `m`: its own inside their
    /// ranges, the defaults for the rest.
    pub fn on(&self, m: &Module) -> Vec<f64> {
        m.params.iter().map(|p| self.values.get(&p.name).filter(|v| v.is_finite()).map_or(p.default, |v| v.clamp(p.lo, p.hi))).collect()
    }
}

fn path(module: &str) -> PathBuf {
    super::dir().join("presets").join(format!("{module}.json"))
}

/// The presets of the module `name`: those it came with, then the saved ones
/// in the order they were saved. A file that cannot be read says so.
pub fn list(name: &str) -> Result<Vec<Preset>, String> {
    let mut all = shipped::presets(name).to_vec();
    let own = saved(name)?;
    all.extend(own.into_iter().filter(|p| !came_with(name, &p.title)));
    Ok(all)
}

fn came_with(name: &str, title: &str) -> bool {
    shipped::presets(name).iter().any(|p| p.title == title)
}

fn saved(name: &str) -> Result<Vec<Preset>, String> {
    if !super::valid_name(name) || !path(name).is_file() {
        return Ok(Vec::new());
    }
    let text = crate::store::read_text_capped(&path(name), crate::store::MAX_STORE_JSON).map_err(|e| e.to_string())?;
    let mut all: Vec<Preset> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    all.retain(|p| !p.title.trim().is_empty());
    all.truncate(PRESETS_MAX);
    Ok(all)
}

fn write(name: &str, all: &[Preset]) -> Result<(), String> {
    let file = path(name);
    std::fs::create_dir_all(super::dir().join("presets")).map_err(|e| e.to_string())?;
    let text = serde_json::to_vec_pretty(all).map_err(|e| e.to_string())?;
    crate::store::durable_write(&file, &text).map_err(|e| e.to_string())
}

/// Save `values` of `m` under `title`, over the preset of that title.
pub fn save(m: &Module, title: &str, values: &[f64]) -> Result<(), String> {
    let title: String = title.trim().chars().take(TITLE_MAX_CHARS).collect();
    if title.is_empty() || !super::valid_name(&m.name) {
        return Err("a preset needs a name".into());
    }
    if came_with(&m.name, &title) {
        return Err(FIXED.into());
    }
    let mut all = saved(&m.name)?;
    let values = m.params.iter().zip(values).filter(|(p, _)| p.role != Some(Role::Peek)).map(|(p, v)| (p.name.clone(), *v)).collect();
    let new = Preset { title, values, fixed: false };
    match all.iter().position(|p| p.title == new.title) {
        Some(i) => all[i] = new,
        None if all.len() >= PRESETS_MAX => return Err(format!("a plug-in has at most {PRESETS_MAX} presets")),
        None => all.push(new),
    }
    write(&m.name, &all)
}

/// Delete the preset `title` of the module `name`; one it came with stays.
pub fn delete(name: &str, title: &str) -> Result<(), String> {
    if came_with(name, title) {
        return Err(FIXED.into());
    }
    let mut all = saved(name)?;
    all.retain(|p| p.title != title);
    write(name, &all)
}

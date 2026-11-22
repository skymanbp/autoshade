//! The model's control EDITS laid on the start recipe, and DOSED.
//!
//! An edit names only what it changes; everything else is the start's,
//! byte for byte. The edits fall into GROUPS — the global controls as one
//! group, each mask the reply adds or changes as one — and a group's dose is
//! ONE factor on its deltas relative to the start: 1 is the edits as the
//! model gave them, 0.5 half of each change, 2 twice it. A removed mask is
//! removed whatever the dose. Only the numbers a group changed are dosed —
//! slider values, HSL cells, colour-grade fields, curve points — never a
//! selection, a name, a switch or anything the edits did not mention.

use anyhow::{Context, Result};
use serde_json::{Map, Value, json};

use crate::advisor::edits::{EditReply, MaskOp};
use crate::recipe::{EditRecipe, LocalAdjustment};

/// What one group of edits is: the globals, or one mask by its name.
#[derive(Debug, Clone, PartialEq)]
pub enum GroupKind {
    Global,
    Mask(String),
}

/// One group of edits: what it is, and the JSON keys it changed (top-level
/// keys for the globals; the mask's own keys for a mask, its index in the
/// edited recipe's masks).
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub kind: GroupKind,
    keys: Vec<String>,
    mask_index: Option<usize>,
    /// The mask's start: the start's own mask for a change, a default
    /// adjustment for an add.
    mask_start: Option<Value>,
    /// Added by this reply (its whole JSON is the edit's).
    added: bool,
    /// Its selection is new (added, or changed by the reply): the mask cutter
    /// gives it pixels before any render.
    new_selection: bool,
}

impl Group {
    pub fn label(&self) -> String {
        match &self.kind {
            GroupKind::Global => "the global controls".into(),
            GroupKind::Mask(n) => format!("mask \"{n}\""),
        }
    }

    /// Its index among the edited recipe's masks (a mask group).
    pub fn mask_index(&self) -> Option<usize> {
        self.mask_index
    }
}

/// The edits laid on a start: both recipes as JSON, and the groups.
#[derive(Debug, Clone)]
pub struct Applied {
    start: Value,
    edited: Value,
    pub groups: Vec<Group>,
    /// Edits that could not be laid on, and why.
    pub dropped: Vec<(String, String)>,
}

fn obj(v: &mut Value) -> &mut Map<String, Value> {
    if !v.is_object() {
        *v = json!({});
    }
    v.as_object_mut().expect("an object")
}

/// The JSON of a point curve.
fn curve_json(points: &[[u8; 2]]) -> Value {
    Value::Array(points.iter().map(|p| json!({"input": p[0], "output": p[1]})).collect())
}

/// Lay one global `control = value` on the recipe JSON; the top-level key it
/// changed, or why not.
fn set_global(v: &mut Value, control: &str, value: f32) -> Result<String, String> {
    if let Some(rest) = control.strip_prefix("hsl.") {
        let (axis, band) = rest.split_once('.').ok_or("not an HSL cell")?;
        let b = crate::recipe::HSL_BANDS.iter().position(|n| n.eq_ignore_ascii_case(band)).ok_or("no such HSL band")?;
        let cell = v.pointer_mut(&format!("/hsl/{axis}/{b}")).ok_or("no such HSL axis")?;
        *cell = json!(value);
        return Ok("hsl".into());
    }
    if let Some(field) = control.strip_prefix("color_grade.") {
        let cell = v.pointer_mut(&format!("/color_grade/{field}")).ok_or("no such colour-grade field")?;
        *cell = json!(value);
        return Ok("color_grade".into());
    }
    // The one switch among the sliders: a number on the wire, on at 0.5.
    let value = if control == "convert_to_grayscale" { json!(value >= 0.5) } else { json!(value) };
    obj(v).insert(control.to_string(), value);
    Ok(control.to_string())
}

/// The masks an edit may address by name: every mask but a reverse fit's
/// zones, the first of each name.
fn addressable(masks: &[LocalAdjustment], name: &str) -> Option<usize> {
    masks.iter().position(|m| m.name == name && !crate::advisor::controls_text::is_fit_zone(m))
}

/// A new mask's JSON: a default adjustment carrying the reply's selection,
/// expanded as the controls proposer expands an `ai` selection
/// (`advisor::openai::expand_ai_mask_intents`).
fn new_mask(name: &str, geometry: &Value, range: Option<&Value>, inverted: Option<bool>) -> Result<Value, String> {
    let mut m = serde_json::to_value(LocalAdjustment::default()).map_err(|e| e.to_string())?;
    let o = obj(&mut m);
    o.insert("name".into(), json!(name));
    o.insert("mask".into(), geometry.clone());
    if let Some(r) = range {
        o.insert("range".into(), r.clone());
    }
    if let Some(i) = inverted {
        o.insert("inverted".into(), json!(i));
    }
    let mut wrapper = json!({ "masks": [m] });
    let dropped = crate::advisor::expand_ai_selection(&mut wrapper);
    if let Some(what) = dropped.first() {
        return Err(format!("no selection named {what:?}"));
    }
    let m = wrapper["masks"].get(0).cloned().ok_or("its selection was refused")?;
    // The selection must parse as the engine's own mask.
    serde_json::from_value::<LocalAdjustment>(m.clone()).map_err(|e| format!("its selection does not parse ({e})"))?;
    Ok(m)
}

/// Lay a reply's edits on `start`.
pub fn apply(start: &EditRecipe, reply: &EditReply) -> Result<Applied> {
    let start_json = serde_json::to_value(start).context("the start recipe as JSON")?;
    let mut edited = start_json.clone();
    let mut dropped: Vec<(String, String)> = Vec::new();
    let mut global_keys: Vec<String> = Vec::new();
    for s in &reply.global {
        match set_global(&mut edited, &s.control, s.value) {
            Ok(k) if !global_keys.contains(&k) => global_keys.push(k),
            Ok(_) => {}
            Err(why) => dropped.push((s.control.clone(), why)),
        }
    }
    for c in &reply.curves {
        obj(&mut edited).insert(c.curve.clone(), curve_json(&c.points));
        if !global_keys.contains(&c.curve) {
            global_keys.push(c.curve.clone());
        }
    }
    let mut masks: Vec<Value> = edited.get("masks").and_then(Value::as_array).cloned().unwrap_or_default();
    // Which edited index each surviving start mask lands at, after removals.
    let mut groups: Vec<Group> = Vec::new();
    let mut removed: Vec<usize> = Vec::new();
    let mut pending: Vec<(usize, Group)> = Vec::new();
    for e in &reply.masks {
        let what = format!("mask \"{}\"", e.name);
        match e.op {
            MaskOp::Remove => match addressable(&start.masks, &e.name) {
                Some(i) => removed.push(i),
                None => dropped.push((what, "no mask of that name can be edited".into())),
            },
            MaskOp::Change => {
                let Some(i) = addressable(&start.masks, &e.name) else {
                    dropped.push((what, "no mask of that name can be edited".into()));
                    continue;
                };
                let before = masks[i].clone();
                let m = obj(&mut masks[i]);
                let mut keys: Vec<String> = Vec::new();
                if let Some(g) = &e.mask {
                    match new_mask(&e.name, g, None, None) {
                        Ok(fresh) => {
                            m.insert("mask".into(), fresh["mask"].clone());
                            if let Some(role) = fresh.get("role") {
                                m.insert("role".into(), role.clone());
                            }
                        }
                        Err(why) => dropped.push((format!("{what}'s new selection"), why)),
                    }
                }
                if let Some(r) = &e.range {
                    m.insert("range".into(), r.clone());
                }
                if let Some(i) = e.inverted {
                    m.insert("inverted".into(), json!(i));
                }
                for s in &e.set {
                    m.insert(s.control.clone(), json!(s.value));
                    keys.push(s.control.clone());
                }
                if let Some(c) = &e.curve {
                    m.insert("main_curve".into(), curve_json(c));
                    keys.push("main_curve".into());
                }
                pending.push((
                    i,
                    Group { kind: GroupKind::Mask(e.name.clone()), keys, mask_index: None, mask_start: Some(before), added: false, new_selection: e.mask.is_some() },
                ));
            }
            MaskOp::Add => {
                let Some(g) = &e.mask else { continue };
                let mut m = match new_mask(&e.name, g, e.range.as_ref().filter(|r| !r.is_null()), e.inverted) {
                    Ok(m) => m,
                    Err(why) => {
                        dropped.push((what, why));
                        continue;
                    }
                };
                let base = m.clone();
                let mut keys: Vec<String> = Vec::new();
                for s in &e.set {
                    obj(&mut m).insert(s.control.clone(), json!(s.value));
                    keys.push(s.control.clone());
                }
                if let Some(c) = &e.curve {
                    obj(&mut m).insert("main_curve".into(), curve_json(c));
                    keys.push("main_curve".into());
                }
                masks.push(m);
                pending.push((
                    masks.len() - 1,
                    Group { kind: GroupKind::Mask(e.name.clone()), keys, mask_index: None, mask_start: Some(base), added: true, new_selection: true },
                ));
            }
        }
    }
    // Removals last, so every index above names the start's mask; the
    // groups' indices are then shifted past the removed ones.
    removed.sort_unstable();
    removed.dedup();
    for &i in removed.iter().rev() {
        masks.remove(i);
    }
    for (i, mut g) in pending {
        if removed.contains(&i) {
            continue;
        }
        g.mask_index = Some(i - removed.iter().filter(|&&r| r < i).count());
        groups.push(g);
    }
    obj(&mut edited).insert("masks".into(), Value::Array(masks));
    if !global_keys.is_empty() {
        groups.insert(0, Group { kind: GroupKind::Global, keys: global_keys, mask_index: None, mask_start: None, added: false, new_selection: false });
    }
    // The whole edit must parse as a recipe before any dose is tried.
    serde_json::from_value::<EditRecipe>(edited.clone()).context("the edited recipe does not parse")?;
    Ok(Applied { start: start_json, edited, groups, dropped })
}

/// `a + f (b - a)` over two JSON values of one shape: numbers interpolated
/// (integers rounded and kept integers), objects key by key, arrays element
/// by element when they have one length. A curve that was the identity (an
/// empty list) is dosed toward it: each point's output from its input. Any
/// other shape takes `b` as it is.
fn lerp(a: &Value, b: &Value, f: f64) -> Value {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
            let v = x + f * (y - x);
            if b.is_u64() || b.is_i64() { json!(v.round().clamp(0.0, 255.0) as u64) } else { json!(v) }
        }
        (Value::Object(x), Value::Object(y)) => {
            Value::Object(y.iter().map(|(k, yv)| (k.clone(), x.get(k).map_or_else(|| yv.clone(), |xv| lerp(xv, yv, f)))).collect())
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => Value::Array(x.iter().zip(y).map(|(p, q)| lerp(p, q, f)).collect()),
        (Value::Array(x), Value::Array(y)) if x.is_empty() => Value::Array(
            y.iter()
                .map(|p| {
                    let input = p["input"].as_f64().unwrap_or(0.0);
                    let output = p["output"].as_f64().unwrap_or(input);
                    json!({"input": input as u64, "output": (input + f * (output - input)).round().clamp(0.0, 255.0) as u64})
                })
                .collect(),
        ),
        _ => b.clone(),
    }
}

/// The white balance is dosed in mireds, where equal steps look equal; a
/// start with no temperature of its own starts from the as-shot anchor, and
/// one with no anchor either is not dosed.
fn lerp_temperature(start: &Value, edited: &Value, f: f64) -> Value {
    let from = start.get("temperature_k").and_then(Value::as_f64).or_else(|| start.get("as_shot_k").and_then(Value::as_f64));
    match (from, edited.get("temperature_k").and_then(Value::as_f64)) {
        (Some(a), Some(b)) if a > 0.0 && b > 0.0 => {
            let (ma, mb) = (1e6 / a, 1e6 / b);
            json!(1e6 / (ma + f * (mb - ma)).max(1.0))
        }
        _ => edited.get("temperature_k").cloned().unwrap_or(Value::Null),
    }
}

impl Applied {
    /// Give the masks with a NEW selection their pixels: `cut` runs on a
    /// recipe holding only those masks (the start's own masks are not its
    /// business), and what it wrote — a raster path, a face outline — goes
    /// back into the edited recipe. Its warning, for a selection left
    /// without pixels.
    pub fn resolve_masks(&mut self, cut: impl FnOnce(&mut EditRecipe) -> Option<String>) -> Result<Option<String>> {
        let idx: Vec<usize> = self.groups.iter().filter(|g| g.new_selection).filter_map(|g| g.mask_index).collect();
        if idx.is_empty() {
            return Ok(None);
        }
        let mut only: EditRecipe = serde_json::from_value(self.edited.clone()).context("the edited recipe does not parse")?;
        only.masks = idx.iter().map(|&i| only.masks[i].clone()).collect();
        let warning = cut(&mut only);
        for (k, &i) in idx.iter().enumerate() {
            if let Some(m) = only.masks.get(k) {
                self.edited["masks"][i] = serde_json::to_value(m)?;
            }
        }
        Ok(warning)
    }

    /// The edited recipe with group `k`'s deltas scaled by `factors[k]`, the
    /// changed values held to their legal ranges (`EditRecipe::clamp`, read
    /// back only where the edits changed something, so an untouched value of
    /// the start is never rewritten).
    pub fn dosed(&self, factors: &[f32]) -> Result<EditRecipe> {
        let mut out = self.edited.clone();
        for (g, &f) in self.groups.iter().zip(factors) {
            let f = f64::from(f);
            match g.kind {
                GroupKind::Global => {
                    for k in &g.keys {
                        let v = if k == "temperature_k" {
                            lerp_temperature(&self.start, &self.edited, f)
                        } else if NOT_DOSED.contains(&k.as_str()) {
                            self.edited[k.as_str()].clone()
                        } else {
                            let from = self.start.get(k).cloned().unwrap_or_else(|| default_global(k));
                            let mut v = lerp(&from, &self.edited[k.as_str()], f);
                            // A colour-grading wheel's hue is a POSITION and
                            // its balance and blending shape the wheels:
                            // only how much colour goes on is dosed.
                            if k == "color_grade" {
                                for field in NOT_DOSED_GRADE {
                                    if let Some(e) = self.edited[k.as_str()].get(field) {
                                        obj(&mut v).insert(field.to_string(), e.clone());
                                    }
                                }
                            }
                            v
                        };
                        obj(&mut out).insert(k.clone(), v);
                    }
                }
                GroupKind::Mask(_) => {
                    let (Some(i), Some(base)) = (g.mask_index, &g.mask_start) else { continue };
                    let edited_mask = self.edited["masks"][i].clone();
                    let target = &mut out["masks"][i];
                    for k in g.keys.iter().filter(|k| !NOT_DOSED.contains(&k.as_str())) {
                        let from = base.get(k).cloned().unwrap_or_else(|| default_local(k));
                        let v = lerp(&from, &edited_mask[k.as_str()], f);
                        obj(target).insert(k.clone(), v);
                    }
                }
            }
        }
        let mut recipe: EditRecipe = serde_json::from_value(out).context("the dosed recipe does not parse")?;
        let mut held = recipe.clone();
        held.clamp();
        let held_json = serde_json::to_value(&held)?;
        let mut back = serde_json::to_value(&recipe)?;
        for g in &self.groups {
            match g.kind {
                GroupKind::Global => {
                    for k in &g.keys {
                        obj(&mut back).insert(k.clone(), held_json[k.as_str()].clone());
                    }
                }
                GroupKind::Mask(_) => {
                    let Some(i) = g.mask_index else { continue };
                    if g.added {
                        back["masks"][i] = held_json["masks"][i].clone();
                    } else {
                        for k in &g.keys {
                            obj(&mut back["masks"][i]).insert(k.clone(), held_json["masks"][i][k.as_str()].clone());
                        }
                    }
                }
            }
        }
        recipe = serde_json::from_value(back).context("the held recipe does not parse")?;
        Ok(recipe)
    }

    /// The edits a recipe carries relative to the start, compact (the
    /// revision round's "edits as applied"): each changed global and each
    /// added or changed mask's changed adjustments.
    pub fn describe(&self, recipe: &EditRecipe) -> String {
        let Ok(now) = serde_json::to_value(recipe) else { return String::new() };
        let mut parts: Vec<String> = Vec::new();
        for g in &self.groups {
            match &g.kind {
                GroupKind::Global => {
                    for k in &g.keys {
                        changed_leaves(k, self.start.get(k).unwrap_or(&Value::Null), &now[k.as_str()], &mut parts);
                    }
                }
                GroupKind::Mask(n) => {
                    let Some(i) = g.mask_index else { continue };
                    let sets: Vec<String> = g.keys.iter().map(|k| format!("{k} {}", compact(&now["masks"][i][k.as_str()]))).collect();
                    parts.push(format!("mask \"{n}\" ({}): {}", if g.added { "added" } else { "changed" }, sets.join(", ")));
                }
            }
        }
        if parts.is_empty() { "no edits".into() } else { parts.join("; ") }
    }

    /// Is any control of the start other than the edited ones different in
    /// `recipe`? (`false` for every recipe [`Self::dosed`] makes.)
    #[cfg(test)]
    pub fn touches_only_its_groups(&self, recipe: &EditRecipe) -> bool {
        let now = serde_json::to_value(recipe).unwrap();
        let keys: Vec<&String> = self.groups.iter().filter(|g| g.kind == GroupKind::Global).flat_map(|g| &g.keys).collect();
        self.start.as_object().unwrap().iter().filter(|(k, _)| k.as_str() != "masks" && !keys.contains(k)).all(|(k, v)| now[k.as_str()] == *v)
    }
}

/// The leaves of `now` that differ from `start`, as `path value`: a whole
/// slider or curve, or the HSL cells (`hsl.saturation.blue`) and colour-grade
/// fields (`color_grade.shadow_hue`) that changed.
fn changed_leaves(path: &str, start: &Value, now: &Value, out: &mut Vec<String>) {
    match (start, now) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                changed_leaves(&format!("{path}.{k}"), a.get(k).unwrap_or(&Value::Null), v, out);
            }
        }
        (Value::Array(a), Value::Array(b)) if path.starts_with("hsl.") && a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if x != y {
                    let band = crate::recipe::HSL_BANDS.get(i).map_or_else(|| i.to_string(), |n| n.to_lowercase());
                    out.push(format!("{path}.{band} {}", compact(y)));
                }
            }
        }
        _ if start != now => out.push(format!("{path} {}", compact(now))),
        _ => {}
    }
}

fn compact(v: &Value) -> String {
    match v {
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            if (f - f.round()).abs() < 1e-4 { format!("{f:.0}") } else { format!("{f:.2}") }
        }
        Value::Array(a) if a.iter().all(|p| p.get("input").is_some()) => {
            a.iter().map(|p| format!("({},{})", p["input"], p["output"])).collect::<Vec<_>>().join(" ")
        }
        other => other.to_string(),
    }
}

/// Controls an edit sets but the dose never scales: positions and shapes,
/// not amounts — how much of a mask applies, the hue its toning sits at, the
/// vignette's midpoint and feather.
const NOT_DOSED: [&str; 4] = ["amount", "toning_hue", "post_crop_vignette_mid", "post_crop_vignette_feather"];

/// The colour-grading fields the dose never scales (see [`NOT_DOSED`]).
const NOT_DOSED_GRADE: [&str; 6] = ["shadow_hue", "midtone_hue", "highlight_hue", "global_hue", "blending", "balance"];

/// A global control's default value as JSON — the start's value when its
/// recipe JSON leaves the control out (a default value is not written).
fn default_global(k: &str) -> Value {
    let neutral = EditRecipe::default();
    match crate::advisor::catalogue::global_value(&neutral, k) {
        Some(crate::advisor::catalogue::GlobalValue::Curve(_)) => json!([]),
        Some(v) => v.scalar().map_or(Value::Null, |v| json!(v)),
        None => Value::Null,
    }
}

/// A mask adjustment's default value as JSON (see [`default_global`]).
fn default_local(k: &str) -> Value {
    let neutral = LocalAdjustment::default();
    match crate::advisor::catalogue::local_value(&neutral, k) {
        Some(crate::advisor::catalogue::LocalValue::Curve(_)) => json!([]),
        Some(v) => v.scalar().map_or(Value::Null, |v| json!(v)),
        None => Value::Null,
    }
}

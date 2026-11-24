//! The model's control EDITS laid on the start recipe, and DOSED.
//!
//! An edit names only what it changes; everything else is the start's,
//! byte for byte. The edits fall into GROUPS — the global controls as one
//! group, each mask the reply adds or changes as one — and each control a
//! group changed is one KNOB, dosed by its own factor on its delta relative
//! to the start: 1 is the edit as the model gave it, 0.5 half of the change,
//! 2 twice it. A removed mask is removed whatever the dose. Only the numbers
//! a group changed are dosed — slider values, HSL cells, colour-grade
//! fields, curve points — never a selection, a name, a switch or anything
//! the edits did not mention.
//!
//! The engine may bring TOOLS where the model's own knobs cannot reach the
//! look stated for a region ([`MASK_TOOLS`]): adjustments inside a mask that
//! is NEW — one the reply added, or one the engine adds itself for the sky
//! when the global knobs cannot move it apart from the land. A tool knob moves
//! its adjustment from the default by whole units, either way, and a mask
//! the engine added whose tools all stay at 0 is not written. Nothing the
//! start had, and no mask the reply only changed, ever gains a tool.

use anyhow::{Context, Result};
use serde_json::{Map, Value, json};

use crate::advisor::edits::{EditReply, MaskOp};
use crate::recipe::{EditRecipe, LocalAdjustment};

#[path = "edit_apply_values.rs"]
mod values;
use crate::advisor::control_kind::{kind_of, Kind};
use values::{NOT_DOSED, NOT_DOSED_GRADE, changed_leaves, compact, default_global, default_local, differs, lerp, lerp_temperature};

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
    /// Its new selection has been cut.
    resolved: bool,
    /// The engine's tools in this mask (keys of [`MASK_TOOLS`]).
    tools: Vec<String>,
    /// A mask the ENGINE added for an area, not the reply.
    pub engine: bool,
    /// The goal (an area's or the mask's own label) its tools were brought
    /// for: they are solved against that goal alone.
    pub serves: Option<String>,
    /// Its cut selection's hard edges were softened where the frame is
    /// featureless (`Applied::soften`).
    softened: bool,
}

impl Group {
    pub fn label(&self) -> String {
        match &self.kind {
            GroupKind::Global => "the global controls".into(),
            GroupKind::Mask(n) if self.engine => format!("the engine's mask \"{n}\""),
            GroupKind::Mask(n) => format!("mask \"{n}\""),
        }
    }

    /// May the engine bring tools into it: a mask the reply added, or one it
    /// changed — an adjust's "a little stronger" on the canyon's glow set
    /// values a few points past the base's, already at the ends of their
    /// ranges, and the glow moved 2 % of the way (2026-11-23).
    pub fn takes_tools(&self) -> bool {
        matches!(self.kind, GroupKind::Mask(_))
    }

    /// Its index among the edited recipe's masks (a mask group).
    pub fn mask_index(&self) -> Option<usize> {
        self.mask_index
    }
}

/// One dosable number: a control a group changed, or an engine tool.
#[derive(Debug, Clone, PartialEq)]
pub struct Knob {
    pub group: usize,
    pub key: String,
    pub tool: bool,
}

/// The engine's tools: the adjustment, the unit a tool knob moves it by, and
/// the bounds of that knob in units. A tool is a control the reply did NOT
/// set on that mask (or in the globals): what the reply set is dosed through
/// its own factor. The tone-region controls (contrast, the highlights to the
/// blacks) move one part of the tone scale apart from another — the one way
/// a stated look that lifts the mids and holds L95 or the black point can be
/// reached when the reply's own lift moves them together (the people and the
/// bridge of 2026-11-24, both cut to a timid grey lift). The global stage
/// takes those alone ([`GLOBAL_TOOLS`]). No mask carries a curve the dose
/// could solve point by point, so no curve is a tool. Exposure, contrast
/// and saturation move a region's tones and colourfulness; Temp and Tint
/// shift its colour along the two white-balance axes; the Color swatch
/// (`toning_amount`, its hue set toward the colour the region still lacks)
/// shifts every pixel's chroma the same way — the one tool that turns a
/// near-neutral surface (a faded sign) toward a colour, which a saturation
/// or a hue slider cannot, since both only scale or turn the colour a pixel
/// already has. The bounds reach each slider's legal range (`EditRecipe::
/// clamp` holds the value there).
pub const MASK_TOOLS: [(&str, f64, f32, f32); 10] = [
    ("exposure_ev", 0.25, -8.0, 8.0),
    ("contrast", 10.0, -6.0, 6.0),
    ("highlights", 10.0, -10.0, 10.0),
    ("shadows", 10.0, -10.0, 10.0),
    ("whites", 10.0, -10.0, 10.0),
    ("blacks", 10.0, -10.0, 10.0),
    ("saturation", 10.0, -10.0, 10.0),
    ("temperature", 10.0, -10.0, 10.0),
    ("tint", 10.0, -10.0, 10.0),
    ("toning_amount", 10.0, 0.0, 10.0),
];

/// The tools the GLOBAL stage takes for an area goal short of its look: the
/// tone-region controls of [`MASK_TOOLS`] (the tone kind but exposure, which
/// moves the whole scale) — the area goals of a picture share the globals, so
/// only what separates one part of the tone scale from another is brought.
pub fn is_global_tool(key: &str) -> bool {
    key != "exposure_ev" && kind_of(key) == Some(Kind::Tone) && MASK_TOOLS.iter().any(|t| t.0 == key)
}

/// The bounds on a reply's own knob: never cut below a quarter of itself
/// (the model asked for it; a knob that moves its regions the wrong way is
/// the judge's to name) nor pushed past four times.
pub const KNOB_MIN: f32 = 0.25;

/// The way a mask pushes colour, in a* b* (unit-free): its Temp toward +b*,
/// its Tint toward +a*, and its Color swatch toward its hue, each at its
/// share of full scale.
fn colour_push(m: &Value) -> [f64; 2] {
    let v = |k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let swatch = v("toning_amount") / 100.0;
    let [sa, sb] = if swatch.abs() > 0.0 {
        let hue = v("toning_hue").rem_euclid(360.0) as f32;
        // The hue at full saturation and value (sRGB, 0..1).
        let ch = |n: f32| {
            let k = (n + hue / 60.0) % 6.0;
            1.0 - k.min(4.0 - k).clamp(0.0, 1.0)
        };
        let lab = crate::fit::cie_lab(&[ch(5.0), ch(3.0), ch(1.0)]);
        let n = f64::from(lab[1].hypot(lab[2])).max(1e-6);
        [f64::from(lab[1]) / n * swatch, f64::from(lab[2]) / n * swatch]
    } else {
        [0.0, 0.0]
    };
    [v("tint") / 100.0 + sa, v("temperature") / 100.0 + sb]
}

/// Do two masks colour their surfaces different ways: saturation of
/// opposite signs, or pushes ([`colour_push`]) both present and more than
/// 60° apart. A mask with no push agrees with any.
pub(crate) fn colours_disagree(a: &Value, b: &Value) -> bool {
    let sat = |m: &Value| m.get("saturation").and_then(Value::as_f64).unwrap_or(0.0);
    if sat(a) * sat(b) < 0.0 {
        return true;
    }
    let (p, q) = (colour_push(a), colour_push(b));
    let (np, nq) = (p[0].hypot(p[1]), q[0].hypot(q[1]));
    np > 1e-6 && nq > 1e-6 && (p[0] * q[0] + p[1] * q[1]) / (np * nq) <= 0.5
}

/// Is `key` a colour control (`advisor::control_kind`): a shape that sets
/// one is kept off the surfaces the reply cut and colours itself
/// ([`Applied::keep_shapes_off_cuts`]).
fn colours_surface(key: &str) -> bool {
    kind_of(key) == Some(Kind::Colour)
}
pub const KNOB_MAX: f32 = 4.0;

/// The edits laid on a start: both recipes as JSON, and the groups.
#[derive(Debug, Clone)]
pub struct Applied {
    start: Value,
    edited: Value,
    pub groups: Vec<Group>,
    /// Every dosable number, group by group.
    knobs: Vec<Knob>,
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

/// The geometry of an `ai` selection of `what`, as the controls proposer
/// expands it (`advisor::openai::expand_ai_mask_intents`).
fn ai_geometry(what: &str) -> Result<Value, String> {
    let mut wrapper = json!({ "masks": [{ "mask": { "kind": "ai", "what": what } }] });
    let dropped = crate::advisor::expand_ai_selection(&mut wrapper);
    if let Some(what) = dropped.first() {
        return Err(format!("no selection named {what:?}"));
    }
    wrapper["masks"][0].get("mask").cloned().ok_or_else(|| "its selection was refused".to_string())
}

/// Leave `what` (an `ai` area: the sky, the subject) out of mask `m`: a
/// Subtract component cut by the same segmenter, after its other ones.
fn exclude(m: &mut Value, what: &str) -> Result<(), String> {
    // The haze is the session's own raster, bound once the edits are laid
    // (`Applied::bind_bitmap`).
    let geometry = if what == "haze" {
        json!({"kind": "bitmap", "path": super::edit_haze::HAZE_PLACEHOLDER})
    } else {
        ai_geometry(what)?
    };
    let o = obj(m);
    let list = o.entry("components").or_insert_with(|| json!([]));
    list.as_array_mut().ok_or("its components are not a list")?.push(json!({ "geometry": geometry, "mode": "subtract" }));
    serde_json::from_value::<LocalAdjustment>(Value::Object(o.clone())).map_err(|e| format!("the exclusion does not parse ({e})"))?;
    Ok(())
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
                let excluded = e.exclude.as_deref().map(|what| exclude(&mut masks[i], what));
                if let Some(Err(why)) = excluded {
                    dropped.push((format!("{what}'s exclusion"), why));
                }
                pending.push((
                    i,
                    Group { kind: GroupKind::Mask(e.name.clone()), keys, mask_index: None, mask_start: Some(before), added: false, new_selection: e.mask.is_some() || e.exclude.is_some(), resolved: false, tools: Vec::new(), engine: false, serves: None, softened: false },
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
                if let Some(Err(why)) = e.exclude.as_deref().map(|x| exclude(&mut m, x)) {
                    dropped.push((format!("{what}'s exclusion"), why));
                }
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
                    Group { kind: GroupKind::Mask(e.name.clone()), keys, mask_index: None, mask_start: Some(base), added: true, new_selection: true, resolved: false, tools: Vec::new(), engine: false, serves: None, softened: false },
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
        groups.insert(0, Group { kind: GroupKind::Global, keys: global_keys, mask_index: None, mask_start: None, added: false, new_selection: false, resolved: false, tools: Vec::new(), engine: false, serves: None, softened: false });
    }
    // The whole edit must parse as a recipe before any dose is tried.
    serde_json::from_value::<EditRecipe>(edited.clone()).context("the edited recipe does not parse")?;
    let mut applied = Applied { start: start_json, edited, groups, knobs: Vec::new(), dropped };
    applied.index_knobs();
    Ok(applied)
}

impl Applied {
    /// Index every dosable number: each group's changed controls (not the
    /// positions [`NOT_DOSED`] names), then its tools.
    fn index_knobs(&mut self) {
        self.knobs = self
            .groups
            .iter()
            .enumerate()
            .flat_map(|(g, group)| {
                let own = group
                    .keys
                    .iter()
                    .filter(|k| !NOT_DOSED.contains(&k.as_str()))
                    .map(move |k| Knob { group: g, key: k.clone(), tool: false });
                let tools = group.tools.iter().map(move |k| Knob { group: g, key: k.clone(), tool: true });
                own.chain(tools).collect::<Vec<_>>()
            })
            .collect();
    }

    /// Every dosable number, in the order [`Self::dosed`] reads its factors.
    pub fn knobs(&self) -> &[Knob] {
        &self.knobs
    }

    /// The factors of the edits as the reply gave them: 1 for each of its
    /// knobs, 0 for each tool.
    pub fn initial(&self) -> Vec<f32> {
        self.knobs.iter().map(|k| if k.tool { 0.0 } else { 1.0 }).collect()
    }

    /// A knob's bounds, in its factor.
    pub fn bounds(&self, knob: usize) -> (f32, f32) {
        let k = &self.knobs[knob];
        if !k.tool {
            return (KNOB_MIN, KNOB_MAX);
        }
        MASK_TOOLS.iter().find(|t| t.0 == k.key).map_or((0.0, 0.0), |t| (t.2, t.3))
    }

    /// One factor per GROUP spread over its knobs (its tools at 0).
    #[cfg(test)]
    pub fn per_group(&self, factors: &[f32]) -> Vec<f32> {
        self.knobs.iter().map(|k| if k.tool { 0.0 } else { factors.get(k.group).copied().unwrap_or(1.0) }).collect()
    }

    /// Give the engine's tools to the mask of group `g`: each of
    /// [`MASK_TOOLS`] the reply did not set itself, at 0 (on a changed mask,
    /// at the mask's own value). `toning_hue` is the hue the Color swatch
    /// tool pushes toward (no swatch tool without one, nor when the reply or
    /// the mask set the swatch). A group that is not a mask takes none.
    pub fn add_tools(&mut self, g: usize, toning_hue: Option<f32>, serves: &str) {
        let Some(group) = self.groups.get(g) else { return };
        let (true, Some(i)) = (group.takes_tools(), group.mask_index) else { return };
        let mut tools: Vec<String> = Vec::new();
        for (key, unit, _, _) in MASK_TOOLS {
            if group.keys.iter().any(|k| k == key) || group.tools.iter().any(|k| k == key) {
                continue;
            }
            if key == "toning_amount" {
                // The reply's own swatch hue stands when it set one (with no
                // amount it is inert — the canyon of 2026-11-22 set the
                // mesas' hue and no amount, and its glow stopped at half);
                // an engine mask of a whole area takes no swatch, which
                // would pull every part of the area to one hue.
                let own = group.keys.iter().any(|k| k == "toning_hue")
                    || (!group.added && self.edited["masks"][i]["toning_amount"].as_f64().is_some_and(|a| a > 0.0));
                if group.engine || (!own && toning_hue.is_none()) {
                    continue;
                }
                if !own && let Some(hue) = toning_hue {
                    obj(&mut self.edited["masks"][i]).insert("toning_hue".into(), json!(hue));
                }
            }
            let from = self.edited["masks"][i].get(key).and_then(Value::as_f64).unwrap_or_else(|| default_local(key).as_f64().unwrap_or(0.0));
            obj(&mut self.edited["masks"][i]).insert(key.to_string(), json!(from + unit));
            tools.push(key.to_string());
        }
        self.groups[g].tools.extend(tools);
        self.groups[g].serves = Some(serves.to_string());
        self.index_knobs();
    }

    /// Bring the global tone-region tools ([`is_global_tool`]) the reply did
    /// not set into the globals, each at one unit (dosed from 0), solved
    /// against every area goal (they serve none alone). Whether any was
    /// brought.
    pub fn add_global_tools(&mut self) -> bool {
        let Some(g) = self.groups.iter().position(|x| x.kind == GroupKind::Global) else { return false };
        let mut tools: Vec<String> = Vec::new();
        for (key, unit, _, _) in MASK_TOOLS.into_iter().filter(|t| is_global_tool(t.0)) {
            let group = &self.groups[g];
            // A control the start already has (an adjust's base, the owner's
            // own contrast) stays as it was: every control the edits do not
            // name keeps the start's value, and the engine brings only what
            // the start leaves at neutral.
            let set_at_start = self.start.get(key).is_some_and(|v| differs(v, &default_global(key)));
            if set_at_start || group.keys.iter().any(|k| k == key) || group.tools.iter().any(|k| k == key) {
                continue;
            }
            let from = default_global(key).as_f64().unwrap_or(0.0);
            obj(&mut self.edited).insert(key.to_string(), json!(from + unit));
            tools.push(key.to_string());
        }
        let any = !tools.is_empty();
        self.groups[g].tools.extend(tools);
        self.index_knobs();
        any
    }

    /// The engine's own mask for an area: an `ai` selection (`what` = sky or
    /// subject, `inverted` for the ground or the background), appended after
    /// every other mask, with its tools at 0. Its group, or why not.
    pub fn add_engine_mask(&mut self, name: &str, what: &str, inverted: bool, serves: &str) -> Result<usize, String> {
        let m = new_mask(name, &json!({"kind": "ai", "what": what}), None, Some(inverted))?;
        let base = m.clone();
        let masks = obj(&mut self.edited).entry("masks").or_insert_with(|| json!([]));
        let list = masks.as_array_mut().ok_or("the masks are not a list")?;
        list.push(m);
        let index = list.len() - 1;
        self.groups.push(Group {
            kind: GroupKind::Mask(name.to_string()),
            keys: Vec::new(),
            mask_index: Some(index),
            mask_start: Some(base),
            added: true,
            new_selection: true,
            resolved: false,
            tools: Vec::new(),
            engine: true,
            serves: None,
            softened: false,
        });
        let g = self.groups.len() - 1;
        self.add_tools(g, None, serves);
        Ok(g)
    }

    /// Give the masks with a NEW selection their pixels: `cut` runs on a
    /// recipe holding only those not cut yet (the start's own masks are not
    /// its business), and what it wrote — a raster path, a face outline —
    /// goes back into the edited recipe. Its warning, for a selection left
    /// without pixels.
    pub fn resolve_masks(&mut self, cut: impl FnOnce(&mut EditRecipe) -> Option<String>) -> Result<Option<String>> {
        let todo: Vec<usize> = (0..self.groups.len()).filter(|&g| self.groups[g].new_selection && !self.groups[g].resolved).collect();
        let idx: Vec<usize> = todo.iter().filter_map(|&g| self.groups[g].mask_index).collect();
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
        for g in todo {
            self.groups[g].resolved = true;
        }
        Ok(warning)
    }

    /// Add a Subtract component of the bitmap `path` to group `g`'s mask
    /// (its edited JSON and its start alike), once.
    pub fn subtract_bitmap(&mut self, g: usize, path: &str) {
        self.subtract_geometry(g, &json!({"kind": "bitmap", "path": path}));
    }

    /// Add a Subtract component of `geometry` to group `g`'s mask (its
    /// edited JSON and its start alike), once.
    fn subtract_geometry(&mut self, g: usize, geometry: &Value) {
        let Some(i) = self.groups.get(g).and_then(|x| x.mask_index) else { return };
        let add = |m: &mut Value| {
            let o = obj(m);
            let list = o.entry("components").or_insert_with(|| json!([]));
            if let Some(list) = list.as_array_mut()
                && !list.iter().any(|c| c["geometry"] == *geometry)
            {
                list.push(json!({"geometry": geometry, "mode": "subtract"}));
            }
        };
        add(&mut self.edited["masks"][i]);
        if let Some(s) = self.groups[g].mask_start.as_mut() {
            add(s);
        }
    }

    /// Does group `g` move a tone control (`advisor::control_kind`) other
    /// than exposure (contrast, the highlights to the blacks, a tone curve)?
    pub fn moves_other_tones(&self, g: usize) -> bool {
        self.groups.get(g).is_some_and(|group| group.keys.iter().any(|k| k != "exposure_ev" && kind_of(k) == Some(Kind::Tone)))
    }

    /// The way group `g`'s own controls push its region, per axis (L*, a*,
    /// b*): +1, -1 or 0. Exposure moves L* — read only when the group moves
    /// no other tone, which may carry its region the other way; a mask's
    /// Tint, Temp and swatch ([`colour_push`], against the mask's start) move
    /// a* and b*; the globals' white balance moves b* (temperature_k against
    /// the start's, or its as-shot: higher is warmer) and their tint a*. A
    /// group that moves b* is not read on a*: a white balance moves both,
    /// and a tint beside it may only balance it (the canyon's 4200 K with
    /// Tint +6, its areas stated greener).
    pub fn push(&self, g: usize) -> [f32; 3] {
        let raw = self.raw_push(g);
        let l = if self.moves_other_tones(g) { 0.0 } else { raw[0] };
        let balance = self.groups.get(g).is_some_and(|group| group.keys.iter().any(|k| k == "temperature_k" || k == "temperature"));
        [l, if raw[2] != 0.0 || balance { 0.0 } else { raw[1] }, raw[2]]
    }

    fn raw_push(&self, g: usize) -> [f32; 3] {
        let sign = |v: f64, dead: f64| if v > dead { 1.0 } else if v < -dead { -1.0 } else { 0.0 };
        let Some(group) = self.groups.get(g) else { return [0.0; 3] };
        match group.kind {
            GroupKind::Global => {
                let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64);
                let set = |k: &str| group.keys.iter().any(|x| x == k);
                let delta = |k: &str| if set(k) { num(&self.edited, k).unwrap_or(0.0) - num(&self.start, k).unwrap_or(0.0) } else { 0.0 };
                let kelvin = |v: &Value| num(v, "temperature_k").or_else(|| num(v, "as_shot_k"));
                let dk = match (set("temperature_k"), kelvin(&self.edited), kelvin(&self.start)) {
                    (true, Some(a), Some(b)) => a - b,
                    _ => 0.0,
                };
                [sign(delta("exposure_ev"), 0.05), sign(delta("tint"), 2.0), sign(dk, 100.0)]
            }
            GroupKind::Mask(_) => {
                let (Some(i), Some(base)) = (group.mask_index, &group.mask_start) else { return [0.0; 3] };
                let m = &self.edited["masks"][i];
                let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                let (p, q) = (colour_push(m), colour_push(base));
                [sign(num(m, "exposure_ev") - num(base, "exposure_ev"), 0.05), sign(p[0] - q[0], 0.02), sign(p[1] - q[1], 0.02)]
            }
        }
    }

    /// Keep each SHAPE of the reply (a gradient, an ellipse) that changes
    /// colour off the surfaces the reply CUT and colours ANOTHER way itself
    /// (an object or subject selection; [`colours_disagree`]): the cut says
    /// where that surface is, and the shape's colour meant for its
    /// neighbour is not painted over it. The road's "green verge" ellipse
    /// took in the right lane the reply had cut as "warm road", and painted
    /// it green (2026-11-23). A shape that colours the cut's surface the
    /// same way is meant for it — the canyon's adjust added a warm band "lit
    /// mesa faces" over its warm mesas' cut, and kept off them it lit only
    /// the gaps between (2026-11-23). A sky cut is left alone: a shape may
    /// colour the sky on purpose (the haze and the land masks have their own
    /// rule, `EditSession::keep_land_out_of_haze`). The groups kept off, as
    /// (shape, cut).
    pub fn keep_shapes_off_cuts(&mut self) -> Vec<(usize, usize)> {
        let colours = |g: &Group| g.keys.iter().any(|k| colours_surface(k));
        let mask_of = |g: &Group| g.mask_index.map(|i| self.edited["masks"][i]["mask"].clone());
        let mut pairs = Vec::new();
        for (s, shape) in self.groups.iter().enumerate() {
            let Some(geometry) = mask_of(shape) else { continue };
            if shape.engine || !colours(shape) || !matches!(geometry["kind"].as_str(), Some("linear" | "radial" | "shaped")) {
                continue;
            }
            for (c, cut) in self.groups.iter().enumerate() {
                let Some(surface) = mask_of(cut) else { continue };
                let surface_cut = surface["kind"] == "ai_mask" && matches!(surface["subtype"].as_u64(), Some(0 | 1));
                let (Some(si), Some(ci)) = (shape.mask_index, cut.mask_index) else { continue };
                if c != s && !cut.engine && colours(cut) && surface_cut && colours_disagree(&self.edited["masks"][si], &self.edited["masks"][ci]) {
                    pairs.push((s, c, surface));
                }
            }
        }
        pairs
            .into_iter()
            .map(|(s, c, surface)| {
                self.subtract_geometry(s, &surface);
                (s, c)
            })
            .collect()
    }

    /// Point every component that carries the raster `placeholder` at
    /// `path`, or drop those components when there is none (no haze in this
    /// photograph): in the edited masks and in their starts alike.
    pub fn bind_bitmap(&mut self, placeholder: &str, path: Option<&str>) {
        let fix = |m: &mut Value| {
            if let Some(list) = m.get_mut("components").and_then(Value::as_array_mut) {
                match path {
                    Some(p) => {
                        for c in list.iter_mut() {
                            if c["geometry"]["path"] == placeholder {
                                c["geometry"]["path"] = json!(p);
                            }
                        }
                    }
                    None => list.retain(|c| c["geometry"]["path"] != placeholder),
                }
            }
        };
        if let Some(list) = self.edited.get_mut("masks").and_then(Value::as_array_mut) {
            list.iter_mut().for_each(fix);
        }
        for g in &mut self.groups {
            if let Some(s) = g.mask_start.as_mut() {
                fix(s);
            }
        }
    }

    /// Refine the cut selections of the masks resolved since the last call:
    /// every raster path in their geometry and components goes through
    /// `soft` with its geometry and whether it is SUBTRACTED (an exclusion)
    /// (`None` keeps it). The mask's start is updated alike, so the
    /// selection is not a delta the dose scales.
    pub fn soften(&mut self, soft: &dyn Fn(&str, &Value, bool) -> Option<String>) {
        for g in 0..self.groups.len() {
            let group = &self.groups[g];
            // A new selection once cut, and a mask the reply changes: the
            // adjust of the road darkened the existing mountains' cut, and
            // its hard edge across the haze held it at half (2026-11-23).
            let (true, false, Some(i)) = (group.resolved || !group.new_selection, group.softened, group.mask_index) else { continue };
            // A segmenter's cut (`raster`) and the haze (a `bitmap` the
            // session made, `edit_haze`); no other bitmap is the engine's to
            // reshape.
            let swap = |geom: &mut Value, subtracted: bool| {
                let key = if geom.get("raster").is_some() {
                    "raster"
                } else if geom.get("path").and_then(Value::as_str).is_some_and(|p| p.contains("ai-haze-")) {
                    "path"
                } else {
                    return;
                };
                if let Some(path) = geom.get(key).and_then(Value::as_str)
                    && let Some(new) = soft(path, geom, subtracted)
                {
                    geom[key] = json!(new);
                }
            };
            swap(&mut self.edited["masks"][i]["mask"], false);
            if let Some(list) = self.edited["masks"][i].get_mut("components").and_then(Value::as_array_mut) {
                for c in list {
                    let subtracted = c["mode"] == "subtract";
                    swap(&mut c["geometry"], subtracted);
                }
            }
            if let Some(start) = self.groups[g].mask_start.as_mut() {
                let (a, b) = (start.get("mask").cloned(), self.edited["masks"][i].get("mask").cloned());
                if let (Some(_), Some(b)) = (a, b) {
                    start["mask"] = b;
                }
                if let Some(c) = self.edited["masks"][i].get("components").cloned() {
                    start["components"] = c;
                }
            }
            self.groups[g].softened = true;
        }
    }

    /// One knob laid on `out` at factor `f`.
    fn dose_knob(&self, out: &mut Value, knob: &Knob, f: f64) {
        let g = &self.groups[knob.group];
        let k = knob.key.as_str();
        match g.kind {
            GroupKind::Global => {
                let v = if k == "temperature_k" {
                    lerp_temperature(&self.start, &self.edited, f)
                } else {
                    let from = self.start.get(k).cloned().unwrap_or_else(|| default_global(k));
                    let mut v = lerp(&from, &self.edited[k], f);
                    // A colour-grading wheel's hue is a POSITION and its
                    // balance and blending shape the wheels: only how much
                    // colour goes on is dosed.
                    if k == "color_grade" {
                        for field in NOT_DOSED_GRADE {
                            if let Some(e) = self.edited[k].get(field) {
                                obj(&mut v).insert(field.to_string(), e.clone());
                            }
                        }
                    }
                    v
                };
                obj(out).insert(k.to_string(), v);
            }
            GroupKind::Mask(_) => {
                let (Some(i), Some(base)) = (g.mask_index, &g.mask_start) else { return };
                let from = base.get(k).cloned().unwrap_or_else(|| default_local(k));
                let v = lerp(&from, &self.edited["masks"][i][k], f);
                obj(&mut out["masks"][i]).insert(k.to_string(), v);
            }
        }
    }

    /// The edited recipe with knob `k`'s delta scaled by `factors[k]`, the
    /// changed values held to their legal ranges (`EditRecipe::clamp`, read
    /// back only where the edits changed something, so an untouched value of
    /// the start is never rewritten). A mask the engine added whose tools
    /// all sit at 0 changes nothing and is left out.
    pub fn dosed(&self, factors: &[f32]) -> Result<EditRecipe> {
        Ok(self.dosed_both(factors)?.1)
    }

    /// The dosed JSON before the ranges hold it, and the recipe after.
    fn dosed_both(&self, factors: &[f32]) -> Result<(Value, EditRecipe)> {
        let mut out = self.edited.clone();
        for (knob, &f) in self.knobs.iter().zip(factors) {
            self.dose_knob(&mut out, knob, f64::from(f));
        }
        let raw = out.clone();
        let recipe: EditRecipe = serde_json::from_value(out).context("the dosed recipe does not parse")?;
        let mut held = recipe.clone();
        held.clamp();
        let held_json = serde_json::to_value(&held)?;
        let mut back = serde_json::to_value(&recipe)?;
        // A held value that serializes as its default is LEFT OUT of the
        // held JSON (`skip_serializing_if`: a grayscale switch off, a gray
        // mix at 0): it is taken out here too, never written as null — the
        // revisions of the aurora and the city night of 2026-11-23 failed
        // with "the held recipe does not parse" on such a null.
        let take = |to: &mut Value, from: &Value, k: &str| match from.get(k) {
            Some(v) => {
                obj(to).insert(k.to_string(), v.clone());
            }
            None => {
                obj(to).remove(k);
            }
        };
        for g in &self.groups {
            match g.kind {
                GroupKind::Global => {
                    for k in g.keys.iter().chain(&g.tools) {
                        take(&mut back, &held_json, k);
                    }
                }
                GroupKind::Mask(_) => {
                    let Some(i) = g.mask_index else { continue };
                    if g.added {
                        back["masks"][i] = held_json["masks"][i].clone();
                    } else {
                        for k in g.keys.iter().chain(&g.tools) {
                            take(&mut back["masks"][i], &held_json["masks"][i], k);
                        }
                    }
                }
            }
        }
        // The engine's masks come last, so leaving one out shifts no other.
        let mut idle: Vec<usize> = (0..self.groups.len())
            .filter(|&g| self.groups[g].engine)
            .filter(|&g| self.knobs.iter().zip(factors).filter(|(k, _)| k.group == g).all(|(_, f)| f.abs() < 1e-6))
            .filter_map(|g| self.groups[g].mask_index)
            .collect();
        idle.sort_unstable();
        if let Some(list) = back.get_mut("masks").and_then(Value::as_array_mut) {
            for &i in idle.iter().rev() {
                if i < list.len() {
                    list.remove(i);
                }
            }
        }
        Ok((raw, serde_json::from_value(back).context("the held recipe does not parse")?))
    }

    /// The knobs that cannot go further at `factors`: at their factor's end,
    /// or held by their control's legal range (the saturation slider at 100).
    pub fn at_their_end(&self, factors: &[f32]) -> Vec<usize> {
        let Ok((raw, held)) = self.dosed_both(factors) else { return Vec::new() };
        let Ok(held) = serde_json::to_value(&held) else { return Vec::new() };
        let mut out = Vec::new();
        for (n, (k, &f)) in self.knobs.iter().zip(factors).enumerate() {
            let (lo, hi) = self.bounds(n);
            let pinned = f >= hi - 1e-3 || (k.tool && lo < 0.0 && f <= lo + 1e-3);
            let g = &self.groups[k.group];
            let clamped = match g.kind {
                GroupKind::Global => differs(&raw[k.key.as_str()], &held[k.key.as_str()]),
                GroupKind::Mask(_) => g.mask_index.is_some_and(|i| {
                    let b = &held["masks"][i][k.key.as_str()];
                    !b.is_null() && differs(&raw["masks"][i][k.key.as_str()], b)
                }),
            };
            if pinned || clamped {
                out.push(n);
            }
        }
        out
    }

    /// Mask `i` of the edited recipe, its tools at one unit (what the
    /// cutter gave it, for reading its coverage).
    pub fn edited_mask(&self, i: usize) -> Option<LocalAdjustment> {
        serde_json::from_value(self.edited["masks"].get(i)?.clone()).ok()
    }

    /// Factors read for `old` knobs carried onto the knobs now (after tools
    /// were brought): the same knob keeps its factor, a new one starts at 0.
    pub fn carry(&self, old: &[Knob], factors: &[f32]) -> Vec<f32> {
        self.knobs.iter().map(|k| old.iter().position(|o| o == k).and_then(|i| factors.get(i).copied()).unwrap_or(0.0)).collect()
    }

    /// Held knobs read for `old` knobs, re-indexed onto the knobs now.
    pub fn carry_held(&self, old: &[Knob], held: &[(usize, &'static str)]) -> Vec<(usize, &'static str)> {
        held.iter().filter_map(|&(k, why)| old.get(k).and_then(|o| self.knobs.iter().position(|n| n == o)).map(|n| (n, why))).collect()
    }

    /// The engine's tools as `recipe` carries them, one clause per mask that
    /// has any away from 0: `mask "sign": toning_amount 40 at hue 12`.
    pub fn describe_tools(&self, recipe: &EditRecipe) -> String {
        let Ok(now) = serde_json::to_value(recipe) else { return String::new() };
        let mut parts = Vec::new();
        for g in self.groups.iter().filter(|g| g.kind == GroupKind::Global) {
            let sets: Vec<String> = g
                .tools
                .iter()
                .filter(|k| now[k.as_str()] != self.start.get(k.as_str()).cloned().unwrap_or_else(|| default_global(k)))
                .map(|k| format!("{k} {}", compact(&now[k.as_str()])))
                .collect();
            if !sets.is_empty() {
                parts.push(format!("the global controls: {}", sets.join(", ")));
            }
        }
        for g in &self.groups {
            let GroupKind::Mask(n) = &g.kind else { continue };
            let Some(m) = g.mask_index.and_then(|i| now["masks"].get(i)).filter(|m| m["name"] == json!(n)) else { continue };
            let sets: Vec<String> = g
                .tools
                .iter()
                .filter(|k| m[k.as_str()] != g.mask_start.as_ref().and_then(|b| b.get(k.as_str())).cloned().unwrap_or_else(|| default_local(k)))
                .map(|k| {
                    let hue = if k == "toning_amount" { format!(" at hue {}", compact(&m["toning_hue"])) } else { String::new() };
                    format!("{k} {}{hue}", compact(&m[k.as_str()]))
                })
                .collect();
            if !sets.is_empty() {
                let whose = if g.engine { "a mask of its own" } else { "mask" };
                parts.push(format!("{whose} \"{n}\": {}", sets.join(", ")));
            }
        }
        parts.join("; ")
    }

    /// A knob as the notes name it: `saturation in mask "sign"`.
    pub fn knob_label(&self, knob: usize) -> String {
        let k = &self.knobs[knob];
        match &self.groups[k.group].kind {
            GroupKind::Global => k.key.clone(),
            GroupKind::Mask(n) => format!("{} in mask \"{n}\"", k.key),
        }
    }

    /// The edits a recipe carries relative to the start, compact (the
    /// revision round's "edits as applied"): each changed global and each
    /// added or changed mask's changed adjustments, the engine's tools and
    /// masks among them.
    pub fn describe(&self, recipe: &EditRecipe) -> String {
        let Ok(now) = serde_json::to_value(recipe) else { return String::new() };
        let mut parts: Vec<String> = Vec::new();
        for g in &self.groups {
            match &g.kind {
                GroupKind::Global => {
                    for k in g.keys.iter().chain(&g.tools) {
                        changed_leaves(k, self.start.get(k).unwrap_or(&Value::Null), &now[k.as_str()], &mut parts);
                    }
                }
                GroupKind::Mask(n) => {
                    let Some(m) = g.mask_index.and_then(|i| now["masks"].get(i)).filter(|m| m["name"] == json!(n)) else { continue };
                    let base = g.mask_start.as_ref();
                    let mut sets: Vec<String> = g.keys.iter().map(|k| format!("{k} {}", compact(&m[k.as_str()]))).collect();
                    for k in &g.tools {
                        let from = base.and_then(|b| b.get(k)).cloned().unwrap_or_else(|| default_local(k));
                        if m[k.as_str()] != from {
                            let hue = if k == "toning_amount" { format!(" at hue {}", compact(&m["toning_hue"])) } else { String::new() };
                            sets.push(format!("{k} {}{hue} (the engine's)", compact(&m[k.as_str()])));
                        }
                    }
                    let how = if g.engine { "added by the engine" } else if g.added { "added" } else { "changed" };
                    parts.push(format!("mask \"{n}\" ({how}): {}", sets.join(", ")));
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

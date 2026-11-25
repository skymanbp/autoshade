//! The RESPONSE CARD: how one step of each tone and colour control moves the
//! numbers the model must state, measured on THIS photograph from its start,
//! per region — each area the request lists and, on an adjust, each mask the
//! start already has — and the start's own masks measured like the areas.
//!
//! The model was told a control's name and range and nothing of what it does
//! here: a mask's exposure +1.9 EV on pixels that sit near L* 3 ran its white
//! point ahead while the body stayed dim, and a top gradient darkened for a
//! "bluer" sky greyed the blue (2026-11-24). The card shows those moves in
//! the numbers themselves — a darkened blue loses chroma, a warmed region
//! gains a* as well as b*, a lift moves the white point most.
//!
//! Which controls: the tone and colour kinds of `control_kind::KINDS` that
//! have a probe step — the unit the dose moves an engine tool by
//! (`edit_apply::MASK_TOOLS`) — and exist in the scope (a global field, or a
//! mask adjustment), in that scope's own units. A control of those kinds
//! with no probe step is not on the card ([`NOT_MEASURED`]).

use std::path::Path;

use anyhow::{Context, Result};

use crate::advisor::control_kind::{KINDS, Kind};
use crate::advisor::look::{self, AreaLook};
use crate::recipe::{EditRecipe, LocalAdjustment, MaskGeometry};

use super::super::dose::GOAL_MIN_DISTANCE;
use super::super::edit_apply::MASK_TOOLS;

/// The tone and colour controls a step cannot be given to, and why: the
/// engine has no probe step for them (it doses them only as the reply's own
/// knob, by a factor of the value the reply set), or their move depends on a
/// second value the model chooses with them.
pub const NOT_MEASURED: [(&str, &str); 14] = [
    ("tone_curve", "a curve has no one step: its move is the shape the model draws"),
    ("main_curve", "a curve has no one step: its move is the shape the model draws"),
    ("base_curve", "a curve has no one step: its move is the shape the model draws"),
    ("red_curve", "a curve has no one step: its move is the shape the model draws"),
    ("green_curve", "a curve has no one step: its move is the shape the model draws"),
    ("blue_curve", "a curve has no one step: its move is the shape the model draws"),
    ("temperature_k", "an absolute Kelvin target: the engine has no step for it (a mask's temperature is on the card)"),
    ("vibrance", "the engine has no probe step for it"),
    ("hue", "the engine has no probe step for it"),
    ("hsl", "the engine has no probe step for it"),
    ("color_grade", "the engine has no probe step for it"),
    ("point_colors", "the engine has no probe step for it"),
    ("toning_amount", "the Color swatch's move is its hue, which the model chooses with it"),
    ("toning_hue", "the Color swatch's hue moves nothing without an amount"),
];

/// One region the card measures: its label as the request writes it (`"sky"`,
/// `mask "far hills"`), its
/// weight at the dose's size, and — for a mask the start has — its index
/// among the start's masks.
pub(crate) struct Region {
    pub(crate) label: String,
    pub(crate) weight: Vec<f32>,
    pub(crate) mask: Option<usize>,
}

/// One control's measured move over one region: the step it was given (in
/// the control's own units, signed) and the change of the region's eleven
/// numbers (the five L* anchors, then a* b* of the three bands).
#[derive(Debug, Clone)]
pub(crate) struct Move {
    pub(crate) control: &'static str,
    pub(crate) step: f32,
    pub(crate) region: String,
    pub(crate) by: [f32; 11],
}

/// The card: each global control's move over every region, and each mask
/// control's move over its own region (a probe mask covering an area, or the
/// start's own mask).
#[derive(Debug, Clone, Default)]
pub(crate) struct Card {
    pub(crate) global: Vec<Move>,
    pub(crate) local: Vec<Move>,
}

/// The controls the card measures in one scope, with their probe step.
pub(crate) fn card_controls(global: bool) -> Vec<(&'static str, f64)> {
    KINDS
        .iter()
        .filter(|(key, kind)| *kind != Kind::Detail && !NOT_MEASURED.iter().any(|(n, _)| n == key))
        .filter_map(|(key, _)| {
            let unit = MASK_TOOLS.iter().find(|t| t.0 == *key)?.1;
            let exists = if global {
                crate::advisor::catalogue::global_control(key).is_some()
            } else {
                crate::advisor::catalogue::LOCAL_CONTROLS.iter().any(|c| c.name == *key)
            };
            exists.then_some((*key, unit))
        })
        .collect()
}

/// The legal band of a control in a scope.
fn band(key: &str, global: bool) -> (f64, f64) {
    let c = if global {
        crate::advisor::catalogue::global_control(key)
    } else {
        crate::advisor::catalogue::LOCAL_CONTROLS.iter().find(|c| c.name == key)
    };
    c.and_then(|c| c.range).map_or((f64::MIN, f64::MAX), |(lo, hi)| (f64::from(lo), f64::from(hi)))
}

/// One step up from `now`, or down where up leaves the control's band (the
/// dose's own probe rule).
fn step_from(now: f64, unit: f64, (lo, hi): (f64, f64)) -> f64 {
    if now + unit <= hi || now - unit < lo { unit } else { -unit }
}

fn numbers(a: &AreaLook) -> [f32; 11] {
    [a.l[0], a.l[1], a.l[2], a.l[3], a.l[4], a.ab[0][0], a.ab[0][1], a.ab[1][0], a.ab[1][1], a.ab[2][0], a.ab[2][1]]
}

fn diff(after: &AreaLook, before: &AreaLook) -> [f32; 11] {
    let (a, b) = (numbers(after), numbers(before));
    std::array::from_fn(|k| a[k] - b[k])
}

/// Measure the card: `start` rendered on `plate` (the dose's), its Lab
/// `start_lab`, and the regions. A probe mask for an area is a bitmap of the
/// area's weight, written under `scratch` and removed after.
pub(crate) fn measure(plate: &crate::render::Plate, start: &EditRecipe, start_lab: &[[f32; 3]], regions: &[Region], scratch: &Path) -> Result<Card> {
    let render = |r: &EditRecipe| look::lab_of_image(&crate::render::develop_preview(plate, &super::without_framing(r)).to_rgb8());
    let before: Vec<AreaLook> = regions.iter().map(|r| look::measure(start_lab, &r.weight)).collect();
    let base = serde_json::to_value(start).context("the start as JSON")?;
    let parse = |v: serde_json::Value| -> Result<EditRecipe> { serde_json::from_value(v).context("the probed start does not parse") };
    let mut card = Card::default();
    for (key, unit) in card_controls(true) {
        let now = base.get(key).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
        let step = step_from(now, unit, band(key, true));
        let mut v = base.clone();
        v[key] = serde_json::json!(now + step);
        let lab = render(&parse(v)?);
        for (r, b) in regions.iter().zip(&before) {
            card.global.push(Move { control: key, step: step as f32, region: r.label.clone(), by: diff(&look::measure(&lab, &r.weight), b) });
        }
    }
    std::fs::create_dir_all(scratch).context("the card's scratch folder")?;
    let (w, h) = (plate.width(), plate.height());
    for (n, (r, b)) in regions.iter().zip(&before).enumerate() {
        // The mask the step is given to: the start's own, or a probe mask
        // covering the area, appended after every other.
        let mut v = base.clone();
        let index = match r.mask {
            Some(i) => i,
            None => {
                let raster = image::GrayImage::from_fn(w, h, |x, y| image::Luma([(r.weight.get((y * w + x) as usize).copied().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8]));
                let path = scratch.join(format!("card-{}-{n}.png", std::process::id()));
                raster.save(&path).context("the card's probe mask")?;
                let probe = LocalAdjustment { name: "card probe".into(), mask: MaskGeometry::Bitmap { path: path.display().to_string() }, ..LocalAdjustment::default() };
                let list = v["masks"].as_array_mut().context("the start's masks are not a list")?;
                list.push(serde_json::to_value(probe)?);
                list.len() - 1
            }
        };
        for (key, unit) in card_controls(false) {
            let now = v["masks"][index].get(key).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
            let step = step_from(now, unit, band(key, false));
            let mut probed = v.clone();
            probed["masks"][index][key] = serde_json::json!(now + step);
            let lab = render(&parse(probed)?);
            card.local.push(Move { control: key, step: step as f32, region: r.label.clone(), by: diff(&look::measure(&lab, &r.weight), b) });
        }
    }
    let _ = std::fs::remove_dir_all(scratch);
    Ok(card)
}

/// The renders [`measure`] makes: one per global control, and one per mask
/// control per region.
#[cfg(test)]
pub(crate) fn renders(regions: usize) -> usize {
    card_controls(true).len() + regions * card_controls(false).len()
}

/// Number `k` of a region's eleven, in the reading's words.
fn number_name(k: usize) -> String {
    const L: [&str; 5] = ["black point", "shadows", "midtones", "highlights", "white point"];
    const BAND: [&str; 3] = ["shadow", "midtone", "highlight"];
    if k < 5 { format!("{} L*", L[k]) } else { format!("{} {}", BAND[(k - 5) / 2], if (k - 5).is_multiple_of(2) { "a*" } else { "b*" }) }
}

/// The visible moves of one measurement, or `None` when none reaches one
/// visible step.
fn moves(by: &[f32; 11]) -> Option<String> {
    let parts: Vec<String> = (0..11).filter(|&k| by[k].abs() >= GOAL_MIN_DISTANCE).map(|k| format!("{} {:+.1}", number_name(k), by[k])).collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn step_words(control: &str, step: f32) -> String {
    if control == "exposure_ev" { format!("{control} {step:+.2} EV") } else { format!("{control} {step:+.0}") }
}

/// The card as the request states it: one line per global control (every
/// region it moves), then one line per mask control per region; a move under
/// one visible step is left out, and a line with none is not written.
pub(crate) fn card_text(card: &Card) -> String {
    let mut out = format!(
        "RESPONSE CARD - measured on this photograph from its state now: what ONE STEP of each control moves, in the \
numbers you state. A larger move grows roughly in proportion until something clips; a step the other way moves them the \
other way. A move under one visible step ({GOAL_MIN_DISTANCE}) is left out, and a control that moves nothing that far in \
a region is not listed for it."
    );
    let mut controls: Vec<&'static str> = Vec::new();
    for m in &card.global {
        if !controls.contains(&m.control) {
            controls.push(m.control);
        }
    }
    let global: Vec<String> = controls
        .iter()
        .filter_map(|c| {
            let ms: Vec<&Move> = card.global.iter().filter(|m| m.control == *c).collect();
            let regions: Vec<String> = ms.iter().filter_map(|m| moves(&m.by).map(|t| format!("{} {t}", m.region))).collect();
            (!regions.is_empty()).then(|| format!("- {}: {}", step_words(c, ms[0].step), regions.join("; ")))
        })
        .collect();
    if !global.is_empty() {
        out.push_str("\nGlobal controls (every region at once):\n");
        out.push_str(&global.join("\n"));
    }
    let local: Vec<String> =
        card.local.iter().filter_map(|m| moves(&m.by).map(|t| format!("- {}, {}: {t}", m.region, step_words(m.control, m.step)))).collect();
    if !local.is_empty() {
        out.push_str(
            "\nA mask's controls, in a mask's own units - on a mask covering each area (a new mask inside an area responds \
roughly as that area does), and on each mask the photograph already has:\n",
        );
        out.push_str(&local.join("\n"));
    }
    out
}

#[cfg(test)]
#[path = "edit_card_tests.rs"]
mod tests;

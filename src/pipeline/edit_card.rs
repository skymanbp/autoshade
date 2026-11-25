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
    /// An area of the request (alone, or sharing its line with a mask whose
    /// coverage reads as the area's): the global controls are listed over
    /// these.
    pub(crate) area: bool,
}

/// The card's regions: each area, and each mask the start has (its index,
/// its label, its coverage) — a mask whose coverage reads as an area's in
/// the request (its share and eleven numbers the same as the request prints
/// them) shares the area's line, named for both, and is measured as the
/// mask (stepped from its own values), so no region is measured twice.
pub(crate) fn regions(areas: Vec<(String, Vec<f32>)>, masks: Vec<(usize, String, Vec<f32>)>, start_lab: &[[f32; 3]]) -> Vec<Region> {
    let words = |w: &[f32]| crate::advisor::edits::measured_words(&look::measure(start_lab, w), "the frame");
    let mut out: Vec<Region> = areas.into_iter().map(|(label, weight)| Region { label, weight, mask: None, area: true }).collect();
    for (i, label, weight) in masks {
        let same = words(&weight);
        match out.iter_mut().find(|r| r.area && r.mask.is_none() && words(&r.weight) == same) {
            Some(r) => {
                r.label = format!("{} = {label}", r.label);
                r.weight = weight;
                r.mask = Some(i);
            }
            None => out.push(Region { label, weight, mask: Some(i), area: false }),
        }
    }
    out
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
        for (r, b) in regions.iter().zip(&before).filter(|(r, _)| r.area) {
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

/// One number of a move at the card's display precision (one decimal); a
/// move that rounds to nothing is printed 0 — the control does not move it.
fn figure(v: f32) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r == 0.0 { "0".to_string() } else { format!("{r:+.1}") }
}

/// All eleven numbers of one move, in the order "expect" answers them, or
/// `None` when every one rounds to 0.0. Display precision only: nothing
/// decides on it.
fn moves(by: &[f32; 11]) -> Option<String> {
    let f: Vec<String> = by.iter().map(|&v| figure(v)).collect();
    (!f.iter().all(|s| s == "0")).then(|| {
        format!("L [{}] ab_shadows [{} {}] ab_mids [{} {}] ab_highlights [{} {}]", f[..5].join(" "), f[5], f[6], f[7], f[8], f[9], f[10])
    })
}

fn step_words(control: &str, step: f32) -> String {
    if control == "exposure_ev" { format!("{control} {step:+.2} EV") } else { format!("{control} {step:+.0}") }
}

/// The card as the request states it: one line per control per region,
/// each with all eleven numbers in the order "expect" answers them (L at the
/// five anchors, then (a, b) of the shadows, midtones and highlights); a line
/// goes only when all eleven round to 0.0.
pub(crate) fn card_text(card: &Card) -> String {
    let mut out = String::from(
        "RESPONSE CARD - measured on this photograph from its state now: how ONE STEP of each control (the step given on \
its line) moves each number you state, in the order \"expect\" answers them. A larger move grows roughly in proportion \
until something clips; a step the other way moves them the other way. 0: the control does not move that number.",
    );
    let line = |m: &Move| moves(&m.by).map(|t| format!("- {} on {}: {t}", step_words(m.control, m.step), m.region));
    let global: Vec<String> = card.global.iter().filter_map(line).collect();
    if !global.is_empty() {
        out.push_str("\nGlobal controls, over each area:\n");
        out.push_str(&global.join("\n"));
    }
    let local: Vec<String> = card.local.iter().filter_map(line).collect();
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

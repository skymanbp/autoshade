//! A develop's CONTROLS as the edit call reads them: compact, one line per
//! control away from its default, each mask with its name, its kind and its
//! adjustments. State the model cannot edit — a colour field, zones a reverse
//! fit made, pixel layers, retouching, framing — is one line each, "present,
//! kept as is", never its data: a recipe's JSON runs to hundreds of
//! kilobytes, and none of it is something the model can act on.

use crate::recipe::{EditRecipe, LocalAdjustment, MaskGeometry};

use super::edits::{COLOR_GRADE_FIELDS, GLOBAL_CURVES, GLOBAL_SLIDERS, MASK_SLIDERS};

/// Is this mask one a reverse fit made (a zone role, or a raster the fit
/// claimed: `mask-zone-*`, `mask-region-*`) rather than the photographer's or
/// an earlier AI edit's? Those are kept as they are and never offered.
pub fn is_fit_zone(m: &LocalAdjustment) -> bool {
    let fit_raster = |path: &str| {
        let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.starts_with("mask-zone") || name.starts_with("mask-region")
    };
    m.role.is_zone() || m.color_gains.is_some() || matches!(&m.mask, MaskGeometry::Bitmap { path } if fit_raster(path))
}

fn num(v: f32) -> String {
    if (v - v.round()).abs() < 1e-4 { format!("{v:.0}") } else { format!("{v:.2}") }
}

fn curve_line(points: &[crate::recipe::CurvePoint]) -> Option<String> {
    let identity = points.is_empty() || points.iter().all(|p| p.input == p.output);
    (!identity).then(|| {
        let p: Vec<String> = points.iter().map(|p| format!("({},{})", p.input, p.output)).collect();
        p.join(" ")
    })
}

/// The global controls away from their defaults, `name value` each.
fn globals(r: &EditRecipe, out: &mut Vec<String>) {
    let neutral = EditRecipe::default();
    if r.convert_to_grayscale {
        out.push("convert_to_grayscale 1 (black and white)".into());
    }
    for name in GLOBAL_SLIDERS {
        let (Some(v), Some(n)) = (super::catalogue::global_value(r, name), super::catalogue::global_value(&neutral, name)) else {
            continue;
        };
        match (v.scalar(), n.scalar()) {
            (Some(a), Some(b)) if (a - b).abs() > 1e-6 => out.push(format!("{name} {}", num(a))),
            (Some(a), None) => out.push(format!("{name} {}", num(a))),
            _ => {}
        }
    }
    for f in super::catalogue::hsl_expansion() {
        let v = super::catalogue::hsl_value(&r.hsl, f.axis, f.band).unwrap_or(0.0);
        if v.abs() > 1e-6 {
            out.push(format!("{} {}", f.metric, num(v)));
        }
    }
    for f in COLOR_GRADE_FIELDS {
        let (v, n) = (
            super::catalogue::color_grade_value(&r.color_grade, f).unwrap_or(0.0),
            super::catalogue::color_grade_value(&neutral.color_grade, f).unwrap_or(0.0),
        );
        if (v - n).abs() > 1e-6 {
            out.push(format!("color_grade.{f} {}", num(v)));
        }
    }
    for (name, points) in GLOBAL_CURVES.iter().zip([&r.tone_curve, &r.red_curve, &r.green_curve, &r.blue_curve]) {
        if let Some(c) = curve_line(points) {
            out.push(format!("{name} {c}"));
        }
    }
}

fn selection(m: &LocalAdjustment) -> String {
    let kind = match &m.mask {
        MaskGeometry::Linear { zero_x, zero_y, full_x, full_y } | MaskGeometry::Shaped { zero_x, zero_y, full_x, full_y, .. } => {
            format!("linear from ({zero_x:.2}, {zero_y:.2}) to ({full_x:.2}, {full_y:.2})")
        }
        MaskGeometry::Radial { top, left, bottom, right, feather, flipped, .. } => format!(
            "radial top {top:.2} left {left:.2} bottom {bottom:.2} right {right:.2} feather {feather:.2}{}",
            if *flipped { " (outside)" } else { "" }
        ),
        MaskGeometry::AiMask { subtype, ref_x, ref_y, .. } => match subtype {
            2 => "ai sky".to_string(),
            1 => "ai subject".to_string(),
            _ => format!("ai object at ({ref_x:.2}, {ref_y:.2})"),
        },
        MaskGeometry::Bitmap { .. } => "a selection cut or painted on the photo".to_string(),
        MaskGeometry::Brush { .. } => "brushed by hand".to_string(),
    };
    let mut parts = vec![kind];
    if !m.components.is_empty() {
        parts.push(format!("{} more component(s)", m.components.len()));
    }
    if m.range.is_some() {
        parts.push("with a range".into());
    }
    if m.inverted {
        parts.push("inverted".into());
    }
    if !m.enabled {
        parts.push("switched off".into());
    }
    parts.join(", ")
}

fn mask_line(m: &LocalAdjustment) -> String {
    let neutral = LocalAdjustment::default();
    let mut adj: Vec<String> = Vec::new();
    for name in MASK_SLIDERS {
        let (Some(v), Some(n)) = (super::catalogue::local_value(m, name), super::catalogue::local_value(&neutral, name)) else {
            continue;
        };
        if let (Some(a), Some(b)) = (v.scalar(), n.scalar())
            && (a - b).abs() > 1e-6
        {
            adj.push(format!("{name} {}", num(a)));
        }
    }
    for (name, points) in ["main_curve", "red_curve", "green_curve", "blue_curve"].iter().zip([&m.main_curve, &m.red_curve, &m.green_curve, &m.blue_curve]) {
        if let Some(c) = curve_line(points) {
            adj.push(format!("{name} {c}"));
        }
    }
    let adj = if adj.is_empty() { "no adjustments".to_string() } else { adj.join(", ") };
    format!("mask \"{}\" ({}): {adj}", m.name, selection(m))
}

/// Each mask an edit may change or remove (every mask but a reverse fit's
/// zones), with its index among the recipe's masks: `mask "name" (its
/// selection): its adjustments`. The request lists them under MASKS, each
/// with what it measures.
pub fn describe_masks(r: &EditRecipe) -> Vec<(usize, String)> {
    r.masks.iter().enumerate().filter(|(_, m)| !is_fit_zone(m)).map(|(i, m)| (i, mask_line(m))).collect()
}

/// The start's global controls for the edit request (its masks are
/// [`describe_masks`]), and the names of the masks an edit may change or
/// remove (every mask but a reverse fit's zones, by its first occurrence).
/// Kept-as-is state is named, never spelled out.
pub fn describe(r: &EditRecipe) -> (String, Vec<String>) {
    let mut lines: Vec<String> = Vec::new();
    globals(r, &mut lines);
    let mut names: Vec<String> = Vec::new();
    let mut zones = 0usize;
    for m in &r.masks {
        if is_fit_zone(m) {
            zones += 1;
            continue;
        }
        if !m.name.is_empty() && !names.contains(&m.name) {
            names.push(m.name.clone());
        }
    }
    let mut kept: Vec<String> = Vec::new();
    if zones > 0 {
        kept.push(format!("{zones} local zone(s) a reverse fit made"));
    }
    if r.colour_field.is_some() {
        kept.push("a colour field a reverse fit made".into());
    }
    // Those switched on are the request's own paragraph (`custom::applied`).
    let off = r.modules.iter().filter(|a| !a.on).count();
    if off > 0 {
        kept.push(format!("{off} plug-in(s) of the photographer's own, switched off"));
    }
    if !r.pixel_layers.is_empty() {
        kept.push(format!("{} generated pixel layer(s)", r.pixel_layers.len()));
    }
    if !r.retouch.is_empty() {
        kept.push(format!("{} retouched spot(s)", r.retouch.len()));
    }
    if r.lens_blur.is_some() {
        kept.push("a lens blur".into());
    }
    if r.crop.is_some() || r.straighten_deg.abs() > 1e-6 {
        kept.push("the framing (crop / straighten)".into());
    }
    if !r.point_colors.is_empty() {
        kept.push(format!("{} point colour(s)", r.point_colors.len()));
    }
    let mut text: Vec<String> = if lines.is_empty() { vec!["(every control at its default)".into()] } else { lines };
    for k in kept {
        text.push(format!("{k}: present, kept as is (not editable here)"));
    }
    (text.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n"), names)
}

//! The edits laid on a start and dosed; the references' targets; the ring a
//! halo would show in; and ONE measurement over a stated-look dump.

use super::super::dose;
use super::super::edit_apply::{self, GroupKind};
use super::*;
use crate::advisor::edits::{Expect, MaskEdit, MaskOp, SetValue};
use crate::recipe::{Crop, LocalAdjustment, MaskGeometry, MaskRole};

/// A dumped reply's expected looks read as they were answered: a dump of a
/// reply made before mask looks were stated as changes carries no `change`
/// flag, and its masks' looks are absolute numbers.
fn as_dumped(text: &str, r: &mut EditReply) {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    for e in &mut r.expect {
        let item = v["expect"].as_array().and_then(|a| a.iter().find(|x| x["area"] == e.area.as_str()));
        e.change = item.and_then(|x| x.get("change")).and_then(serde_json::Value::as_bool).unwrap_or(false);
    }
}

/// The start's own mask is listed with what it measures over its coverage
/// as the render applies it - its share, its span and its eleven numbers -
/// like an area.
///
/// MUTATION: measure the mask over the whole frame — the share reads 100 %
/// and the share assertion goes red.
#[test]
fn an_existing_mask_is_listed_with_what_it_measures() {
    let (w, h) = (64u32, 48u32);
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, _| {
        let v = (40 + x * 2) as u8;
        image::Rgb([v, v, v])
    })));
    let mask = LocalAdjustment {
        name: "left".into(),
        exposure_ev: -0.5,
        mask: MaskGeometry::Radial { top: 0.0, left: 0.0, bottom: 1.0, right: 0.5, feather: 0.0, roundness: 0.0, flipped: false, angle: 0.0, midpoint: 0.5, mask_version: 2 },
        ..LocalAdjustment::default()
    };
    let start = EditRecipe { masks: vec![mask.clone()], ..EditRecipe::default() };
    let lab = crate::advisor::look::lab_of_image(&crate::render::develop_preview(&plate, &start).to_rgb8());
    let lines = session::mask_lines(&start, &plate, &lab, w as usize);
    let look = crate::advisor::look::measure(&lab, &coverage_of(&mask, 0, &plate, &start));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("- mask \"left\" (radial") && lines[0].contains("exposure_ev -0.50"), "{}", lines[0]);
    assert!(look.share < 0.6 && lines[0].contains(&format!("it measures ({:.0}% of the frame)", look.share * 100.0)), "{}", lines[0]);
    assert!(lines[0].contains(&format!("{:.1}", look.l[2])) && lines[0].contains("it spans x 0.00-0.5"), "{}", lines[0]);
}

/// A range mask's coverage on a two-layer develop is judged on the picture as
/// it stands when the mask runs, in the layer in focus: a manual mask on the
/// base's finished picture under the manual layer's own tone, a base mask on
/// the base alone, exactly as on the one-layer develop it came from.
///
/// MUTATION: keep the manual layer in `EditRecipe::before_mask` (the base mask
/// reads the manual layer's tone), or drop the base layer there (the manual
/// mask reads the untouched photo).
#[test]
fn a_range_masks_coverage_is_judged_on_the_layer_it_belongs_to() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(64, 16, |x, _| {
        let v = (20 + x * 3) as u8;
        image::Rgb([v, v, v])
    })));
    let ranged = |name: &str| LocalAdjustment {
        name: name.into(),
        mask: MaskGeometry::Linear { zero_x: -1.0, zero_y: 0.5, full_x: -0.5, full_y: 0.5 },
        range: Some(crate::recipe::RangeMask::Luminance { lo_outer: 0.4, lo: 0.5, hi: 1.0, hi_outer: 1.0 }),
        ..LocalAdjustment::default()
    };
    let base = EditRecipe { exposure_ev: 1.0, masks: vec![ranged("base")], ..EditRecipe::default() };
    let mut two = base.clone();
    two.push_down();
    (two.exposure_ev, two.masks) = (-1.5, vec![ranged("manual")]);

    // The manual mask, focused: its range read on the picture with the whole
    // base and the manual tone, and no manual mask.
    let before = EditRecipe { masks: Vec::new(), ..two.clone() };
    let shown = crate::render::develop_preview(&plate, &before).to_rgb8();
    let rm = two.masks[0].range.as_ref().unwrap();
    let want: Vec<f32> =
        shown.pixels().map(|p| crate::render::range_weight(rm, &p.0.map(|v| f32::from(v) / 255.0))).collect();
    let got = coverage_of(&two.masks[0], 0, &plate, &two);
    assert_eq!(got, want, "the manual mask, on the base's finished picture");
    let alone = EditRecipe { base_layer: None, ..two.clone() };
    assert_ne!(got, coverage_of(&two.masks[0], 0, &plate, &alone), "premise: the base under it is what it reads");

    // The base mask, focused: as on the one-layer develop.
    two.rotate_layers();
    let got = coverage_of(&two.masks[0], 0, &plate, &two);
    assert_eq!(got, coverage_of(&base.masks[0], 0, &plate, &base), "the base mask, on the base alone");
}

fn set(control: &str, value: f32) -> SetValue {
    SetValue { control: control.into(), value }
}

/// A base a reverse fit and a photographer both worked on.
pub(crate) fn reverse_fitted_base() -> EditRecipe {
    let mut r = EditRecipe {
        exposure_ev: 0.2,
        straighten_deg: 1.5,
        lens_distortion: 12.0,
        crop: Some(Crop { left: 0.1, top: 0.05, right: 0.9, bottom: 0.95 }),
        ..Default::default()
    };
    r.colour_field = serde_json::from_value(serde_json::json!({"x": 2, "y": 2, "b": 1, "grid": vec![[1.0, 1.0, 1.0, 0.0, 0.0]; 4]})).ok();
    assert!(r.colour_field.is_some(), "the fixture carries a colour field");
    r.masks = vec![
        LocalAdjustment {
            name: "Sky".into(),
            mask: MaskGeometry::Bitmap { path: "mask-zone-sky-1.png".into() },
            role: MaskRole::ZoneSky,
            exposure_ev: -0.3,
            color_gains: Some([1.1, 1.0, 0.9]),
            ..Default::default()
        },
        LocalAdjustment {
            name: "sign".into(),
            mask: serde_json::from_value(serde_json::json!({"kind": "radial", "top": 0.2, "left": 0.4, "bottom": 0.5, "right": 0.7, "feather": 0.4, "roundness": 0.0, "flipped": false})).unwrap(),
            saturation: 30.0,
            ..Default::default()
        },
    ];
    r
}

fn reply() -> EditReply {
    EditReply {
        look: "x".into(),
        global: vec![set("contrast", 25.0), set("exposure_ev", 0.5), set("color_grade.shadow_hue", 220.0), set("color_grade.shadow_sat", 30.0)],
        masks: vec![
            MaskEdit { op: MaskOp::Change, name: "sign".into(), mask: None, range: None, inverted: None, set: vec![set("saturation", 60.0)], curve: None, exclude: None },
            MaskEdit {
                op: MaskOp::Add,
                name: "dark sky".into(),
                mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 0.6, "full_x": 0.5, "full_y": 0.2})),
                range: None,
                inverted: None,
                set: vec![set("exposure_ev", -0.5)],
                curve: None,
                exclude: None,
            },
        ],
        ..Default::default()
    }
}

/// The edits change exactly what they name, at EVERY dose: each other
/// control of the start — the framing, the lens, a reverse fit's colour
/// field and zone, the photographer's mask's other settings — is the start's,
/// byte for byte; a group's numbers move along the line from the start's
/// value by its own factor.
///
/// MUTATION: clamp the whole recipe after a dose (or dose from the default
/// instead of the start) — the byte-equality or the 0.35 assertion goes red;
/// dose a colour wheel's hue — the 220 assertion goes red.
#[test]
fn the_edits_change_only_what_they_name_at_every_dose() {
    let base = reverse_fitted_base();
    let applied = edit_apply::apply(&base, &reply()).unwrap();
    assert_eq!(applied.groups.len(), 3, "the globals, the changed mask, the added mask");
    let before = serde_json::to_value(&base).unwrap();
    for f in [[1.0, 1.0, 1.0], [0.5, 2.0, 0.25], [2.5, 0.25, 1.0]] {
        let r = applied.dosed(&applied.per_group(&f)).unwrap();
        let now = serde_json::to_value(&r).unwrap();
        for (k, v) in before.as_object().unwrap() {
            if !["contrast", "exposure_ev", "color_grade", "masks"].contains(&k.as_str()) {
                assert_eq!(&now[k.as_str()], v, "{k} moved at {f:?}");
            }
        }
        assert!(applied.touches_only_its_groups(&r));
        assert_eq!(now["masks"][0], before["masks"][0], "the reverse fit's zone is untouched");
        let (mut sign_before, mut sign_now) = (before["masks"][1].clone(), now["masks"][1].clone());
        sign_before.as_object_mut().unwrap().remove("saturation");
        sign_now.as_object_mut().unwrap().remove("saturation");
        assert_eq!(sign_now, sign_before, "the sign's other settings are untouched");
        assert_eq!(r.masks.len(), 3);
    }
    let half = applied.dosed(&applied.per_group(&[0.5, 2.0, 0.25])).unwrap();
    assert!((half.exposure_ev - 0.35).abs() < 1e-5, "0.2 + 0.5 x (0.5 - 0.2): {}", half.exposure_ev);
    assert!((half.contrast - 12.5).abs() < 1e-4, "{}", half.contrast);
    assert_eq!(half.color_grade.shadow_hue, 220.0, "a wheel's hue is a position, never dosed");
    assert!((half.color_grade.shadow_sat - 15.0).abs() < 1e-4, "its saturation is: {}", half.color_grade.shadow_sat);
    assert!((half.masks[1].saturation - 90.0).abs() < 1e-4, "30 + 2 x 30: {}", half.masks[1].saturation);
    assert!((half.masks[2].exposure_ev + 0.125).abs() < 1e-5, "{}", half.masks[2].exposure_ev);
    assert!(matches!(applied.groups[2].kind, GroupKind::Mask(ref n) if n == "dark sky"));
}

/// The mask cutter is handed the masks the edit added and no others: not the
/// other layer's of a two-layer develop, whose uncut selections are not this
/// edit's to cut or to report, and which come out of the edit as they went in.
///
/// MUTATION: hand the cutter the recipe with its nested layer.
#[test]
fn the_mask_cutter_is_not_handed_the_other_layers_masks() {
    let uncut = LocalAdjustment {
        name: "uncut".into(),
        mask: MaskGeometry::select_sky(0.5, 0.2, false, "not-cut-yet.png".into()),
        exposure_ev: 0.3,
        ..Default::default()
    };
    let other = Some(Box::new(EditRecipe { saturation: -20.0, masks: vec![uncut], ..Default::default() }));
    for two in [
        EditRecipe { base_layer: other.clone(), ..reverse_fitted_base() },
        EditRecipe { manual_layer: other.clone(), ..reverse_fitted_base() },
    ] {
        let mut applied = edit_apply::apply(&two, &reply()).unwrap();
        let mut handed = Vec::new();
        let warning = applied
            .resolve_masks(|only| {
                handed = only.all_masks().map(|m| m.name.clone()).collect();
                None
            })
            .unwrap();
        assert_eq!((handed, warning), (vec!["dark sky".to_string()], None), "the added mask alone");
        let out = applied.dosed(&applied.per_group(&[1.0, 1.0, 1.0])).unwrap();
        assert_eq!((&out.base_layer, &out.manual_layer), (&two.base_layer, &two.manual_layer), "the other layer is untouched");
    }
}

/// A removed mask is gone at every dose, and the groups after it still name
/// their own masks.
///
/// MUTATION: remove before the groups are indexed (without shifting them) —
/// the added mask's group points at the wrong mask and this goes red.
#[test]
fn a_removed_mask_is_removed_and_the_others_keep_their_groups() {
    let base = reverse_fitted_base();
    let mut r = reply();
    r.masks[0] = MaskEdit { op: MaskOp::Remove, name: "sign".into(), mask: None, range: None, inverted: None, set: vec![], curve: None, exclude: None };
    let applied = edit_apply::apply(&base, &r).unwrap();
    let out = applied.dosed(&applied.per_group(&vec![2.0; applied.groups.len()])).unwrap();
    assert_eq!(out.masks.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["Sky", "dark sky"]);
    assert!((out.masks[1].exposure_ev + 1.0).abs() < 1e-5, "the added mask's own dose: {}", out.masks[1].exposure_ev);
}

fn area(l: f32, ab: f32) -> AreaLook {
    AreaLook { share: 0.5, l: [l - 20.0, l - 10.0, l, l + 10.0, l + 20.0], centres: [l - 10.0, l, l + 10.0], ab: [[ab, ab]; 3] }
}

/// The references' target: their areas averaged by weight, and the start
/// moved that far toward them by the strength; an area no reference measured
/// has none.
///
/// MUTATION: ignore the strength (or the weights) — the 55 (or the 47) goes red.
#[test]
fn the_references_targets_mix_by_weight_and_by_strength() {
    let start = [(AreaName::Sky, area(40.0, 0.0)), (AreaName::Subject, area(50.0, 0.0))];
    let a = [(AreaName::Sky, area(80.0, 10.0))];
    let b = [(AreaName::Sky, area(60.0, -10.0))];
    let t = reference_targets(&start, &[(1.0, &a[..]), (1.0, &b[..])], 0.5);
    assert_eq!(t.len(), 1, "no reference measured a subject");
    assert!((t[0].1.l[2] - 55.0).abs() < 1e-4, "40 + 0.5 x (70 - 40): {:?}", t[0].1.l);
    let t = reference_targets(&start, &[(3.0, &a[..]), (1.0, &b[..])], 0.2);
    assert!((t[0].1.l[2] - 47.0).abs() < 1e-4, "40 + 0.2 x (75 - 40): {:?}", t[0].1.l);
}

/// The ring a halo shows in: pixels just outside a mask, not inside it, not
/// far from it.
///
/// MUTATION: read the ring inside the mask (or over the whole frame) — the
/// change inside the square counts and this goes red.
#[test]
fn the_ring_reads_just_outside_the_mask() {
    let (w, h) = (100usize, 100usize);
    let cov: Vec<f32> = (0..w * h).map(|i| if (40..60).contains(&(i % w)) && (40..60).contains(&(i / w)) { 1.0 } else { 0.0 }).collect();
    let a = vec![[50.0f32, 0.0, 0.0]; w * h];
    let mut b = a.clone();
    for (i, p) in b.iter_mut().enumerate() {
        if cov[i] > 0.5 || (i % w) < 5 {
            p[1] = 30.0;
        }
    }
    assert!(dose::ring_change(&a, &b, &cov, w, h) < 1e-6, "inside and far away do not count");
    for (i, p) in b.iter_mut().enumerate() {
        let (x, y) = (i % w, i / w);
        if (36..64).contains(&x) && (36..64).contains(&y) && cov[i] < 0.5 {
            p[1] = 10.0;
        }
    }
    assert!(dose::ring_change(&a, &b, &cov, w, h) > 1.0, "a change just outside does");
}

fn frame() -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
        if y < 32 { image::Rgb([90 + (x / 3) as u8, 110, 150]) } else { image::Rgb([40 + (x / 4) as u8, 38, 30]) }
    }))
}

/// The dose loop RAISES an edit that falls short of its stated look, keeps
/// one that moves its goal the wrong way at what the reply answered (the
/// controls stand), and never moves a control the edits did not name.
///
/// MUTATION: skip the loop (keep factor 1) — the factor assertion goes red;
/// scale every control by the factor — `touches_only_its_groups` goes red.
#[test]
fn the_dose_raises_an_under_done_edit_and_never_moves_an_untouched_control() {
    let plate = crate::render::Plate::baked(frame());
    let start = EditRecipe { contrast: 7.0, ..Default::default() };
    let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, r)) };
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; start_lab.len()];
    let now = look::measure(&start_lab, &weight);
    let brighter = AreaStatement { l: now.l.map(|v| (v + 15.0).min(100.0)), ab: now.ab };
    let r = EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.2)], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let goal = |g: AreaStatement| vec![dose::Goal { left: [false; 11], stand: [None; 11], label: "frame".into(), source: dose::Source::Stated, group: 0, weight: weight.clone(), start: now, goal: g }];
    let first = look::measure(&look::lab_of_image(&render(&applied.dosed(&applied.initial()).unwrap()).unwrap().to_rgb8()), &weight);
    let at_one = dose::progress(&now, &first, &brighter);
    let d = dose::dose(&applied, &goal(brighter), &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, dose::Stage::own(&applied)).unwrap();
    assert!(d.factors[0] > 1.5, "an under-done edit is raised: {:?} (progress at 1: {at_one:.2})", d.factors);
    assert!((d.readings[0].progress - 1.0).abs() < (at_one - 1.0).abs(), "{:?} vs {at_one}", d.readings);
    assert!(applied.touches_only_its_groups(&d.recipe));
    assert_eq!(d.recipe.contrast, 7.0);
    let darker = AreaStatement { l: now.l.map(|v| (v - 15.0).max(0.0)), ab: now.ab };
    let d = dose::dose(&applied, &goal(darker), &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, dose::Stage::own(&applied)).unwrap();
    assert_eq!(d.factors, vec![1.0], "an edit the wrong way stands as answered");
}

/// A reply mask confined by a luminance RANGE reads the developed pixels:
/// dosing the global exposure down would let it take in pixels it did not
/// select as answered. The spill guard refuses that step and holds the
/// exposure, so the mask's selection stays what the reply chose.
///
/// MUTATION: drop the spill check from the line search — the exposure is
/// dosed down, the selection spreads past `SPILL_MAX` and this goes red.
#[test]
fn a_dose_never_lets_a_masks_range_take_in_more_of_the_picture() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, _| {
        let v = (40 + x * 2) as u8;
        image::Rgb([v, v, v])
    })));
    let start = EditRecipe::default();
    let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, r)) };
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let mut r = EditReply { look: "x".into(), global: vec![set("exposure_ev", -0.5)], ..Default::default() };
    r.masks.push(MaskEdit {
        op: MaskOp::Add,
        name: "darks".into(),
        mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 1.5, "full_x": 0.5, "full_y": 1.0})),
        range: Some(serde_json::json!({"kind": "luminance", "lo_outer": 0.0, "lo": 0.0, "hi": 0.3, "hi_outer": 0.35})),
        inverted: None,
        set: vec![set("saturation", 10.0)],
        curve: None,
        exclude: None,
    });
    let applied = edit_apply::apply(&start, &r).unwrap();
    let edited = applied.dosed(&applied.initial()).unwrap();
    let select = |g: usize, rec: &EditRecipe| coverage_of(&rec.masks[applied.groups[g].mask_index().unwrap()], 0, &plate, rec);
    let answered = select(1, &edited);
    assert!(answered.iter().sum::<f32>() > 1.0, "the range selects the dark end");
    let weight = vec![1.0f32; start_lab.len()];
    let now = look::measure(&start_lab, &weight);
    let darker = AreaStatement { l: now.l.map(|v| (v - 25.0).max(0.0)), ab: now.ab };
    let goals = vec![dose::Goal { left: [false; 11], stand: [None; 11], label: "frame".into(), source: dose::Source::Stated, group: 0, weight: weight.clone(), start: now, goal: darker }];
    let weights = vec![weight.clone(), weight];
    let ranged = vec![(1usize, answered.clone())];
    let guards = dose::Guards { weights: &weights, ranged: &ranged, select: &select };
    let d = dose::dose(&applied, &goals, &start_lab, &guards, &render, dose::Stage::own(&applied)).unwrap();
    let grown: f32 = answered.iter().zip(&select(1, &d.recipe)).map(|(a, n)| (n - a).max(0.0)).sum();
    assert!(grown <= dose::SPILL_MAX * answered.iter().sum::<f32>(), "spread by {grown}; exposure {}", d.recipe.exposure_ev);
    assert!(d.held.iter().any(|(k, why)| applied.knobs()[*k].key == "exposure_ev" && why.contains("range")), "the exposure is held: {:?}", d.held);
    let free = dose::dose(&applied, &goals, &start_lab, &dose::Guards::plain(&weights), &render, dose::Stage::own(&applied)).unwrap();
    assert!(free.recipe.exposure_ev < d.recipe.exposure_ev - 0.1, "unguarded, the exposure would go further: {} vs {}", free.recipe.exposure_ev, d.recipe.exposure_ev);
}

/// An expected look for a mask is read over the mask's own coverage, and its
/// edits are dosed toward it.
///
/// MUTATION: measure a mask's goal over the whole frame — the mask's start
/// share is 1 and this goes red.
#[test]
fn a_masks_goal_is_read_over_its_coverage() {
    let plate = crate::render::Plate::baked(frame());
    let start = EditRecipe::default();
    let lab = look::lab_of_image(&crate::render::develop_preview(&plate, &start).to_rgb8());
    let mut r = reply();
    r.global.clear();
    r.masks.remove(0);
    r.expect = vec![Expect { area: "dark sky".into(), look: AreaStatement { l: [5.0, 10.0, 15.0, 20.0, 30.0], ab: [[0.0, -20.0]; 3] }, change: false }];
    let applied = edit_apply::apply(&start, &r).unwrap();
    let edited = applied.dosed(&applied.initial()).unwrap();
    let (goals, coverage) = mask_goals(&applied, &edited, &plate, &lab, &r);
    assert_eq!((goals.len(), coverage.len()), (1, 1));
    assert!(goals[0].start.share > 0.2 && goals[0].start.share < 0.8, "{}", goals[0].start.share);
}

/// THE EDIT PROBE (a measurement, not a gate) over a stated-look dump and a
/// canned reply, through the session's own path (`EditSession::lay`: the
/// reply's controls dosed, then the engine's tools, then the guards):
/// `AUTOSHADE_EDIT_PROBE_DIR` = a dump folder holding `statement-frame.png`,
/// `statement-sky.png` (and `statement-subject.png`, `statement-place-1.png`
/// when present); `AUTOSHADE_EDIT_PROBE_REPLY` = a file with the reply's
/// JSON; optional `AUTOSHADE_EDIT_PROBE_OUT` for the start and the result.
/// The fakes cut an `ai` sky from the dump's sky, a subject from its
/// subject, an object from its first place mask (no segmenter runs). Prints
/// the reading at each stage, the notes and the edits as applied.
#[test]
#[ignore = "a measurement over a stated-look dump"]
fn edit_probe_on_a_dump() {
    let (Some(dir), Some(reply)) = (std::env::var_os("AUTOSHADE_EDIT_PROBE_DIR"), std::env::var_os("AUTOSHADE_EDIT_PROBE_REPLY")) else {
        eprintln!("AUTOSHADE_EDIT_PROBE_DIR / _REPLY not set — nothing to measure");
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let load = |n: &str| image::open(dir.join(n)).ok();
    let load = &load;
    // A round folder of the edit dump (`edit-*.png`) or an older stated-look
    // dump (`statement-*.png`).
    let load = |n: &str| load(&format!("edit-{n}.png")).or_else(|| load(&format!("statement-{n}.png")));
    let frame = load("frame").or_else(|| load("start")).expect("the frame").thumbnail(dose::DOSE_EDGE, dose::DOSE_EDGE);
    let (w, h) = (frame.width(), frame.height());
    let gray = |n: &str| load(n).map(|i| mask_at(&i.to_luma8(), w, h));
    let (sky, subject, place) = (gray("sky"), gray("subject"), gray("place-1"));
    // `AUTOSHADE_EDIT_PROBE_CUTS`: a folder of the live run's cut rasters; an
    // object at a point takes the smallest of them that holds the point.
    let cuts: Vec<image::GrayImage> = std::env::var_os("AUTOSHADE_EDIT_PROBE_CUTS")
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "png") && !p.to_string_lossy().contains("-soft") && !p.to_string_lossy().ends_with("-body.png"))
        .filter_map(|p| image::open(p).ok().map(|i| i.to_luma8()))
        .collect();
    // The smallest cut holding every point of the prompt (the first, then
    // the gesture's dabs: the segmenter's one object for them all).
    let object_cut = |points: &[(f32, f32)]| -> Option<image::GrayImage> {
        let holds = |c: &image::GrayImage, (x, y): (f32, f32)| c.get_pixel(((x * c.width() as f32) as u32).min(c.width() - 1), ((y * c.height() as f32) as u32).min(c.height() - 1)).0[0] >= 128;
        cuts.iter()
            .filter(|c| points.iter().all(|&p| holds(c, p)) || (points.len() > 1 && holds(c, points[0]) && !cuts.iter().any(|d| points.iter().all(|&p| holds(d, p)))))
            .min_by_key(|c| c.pixels().filter(|p| p.0[0] >= 128).count())
            .cloned()
    };
    let largest_cut = |x: f32, y: f32| -> Option<image::GrayImage> {
        cuts.iter()
            .filter(|c| c.get_pixel(((x * c.width() as f32) as u32).min(c.width() - 1), ((y * c.height() as f32) as u32).min(c.height() - 1)).0[0] >= 128)
            .max_by_key(|c| c.pixels().filter(|p| p.0[0] >= 128).count())
            .cloned()
    };
    let mut text = std::fs::read_to_string(reply).unwrap();
    // `AUTOSHADE_EDIT_PROBE_BASE` (+ `_BASE_DIR`, where its rasters lie): an
    // ADJUST replayed on the dump's start, which already shows the base. An
    // approximation: the base's masks stand in the start with their
    // adjustments at neutral, its globals at default, and each value the
    // reply sets on a mask it changes becomes its change from the base.
    let base: Option<EditRecipe> = std::env::var_os("AUTOSHADE_EDIT_PROBE_BASE").map(|b| {
        let mut base: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(b).unwrap()).unwrap();
        let blank = serde_json::to_value(crate::recipe::LocalAdjustment::default()).unwrap();
        let mut reply_json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let masks = base["masks"].as_array_mut().cloned().unwrap_or_default();
        let mut neutral = Vec::new();
        for m in masks {
            let mut n = m.clone();
            for (k, v) in m.as_object().unwrap() {
                if v.is_number() && k != "amount" && blank.get(k).is_some() {
                    n[k.as_str()] = blank[k.as_str()].clone();
                }
            }
            for e in reply_json["masks"].as_array_mut().into_iter().flatten() {
                if e["op"] == "change" && e["name"] == m["name"] {
                    for s in e["set"].as_array_mut().into_iter().flatten() {
                        let c = s["control"].as_str().unwrap_or("").to_string();
                        if let (Some(v), Some(from)) = (s["value"].as_f64(), m.get(&c).and_then(serde_json::Value::as_f64)) {
                            s["value"] = serde_json::json!(v - from);
                        }
                    }
                }
            }
            neutral.push(n);
        }
        text = reply_json.to_string();
        let mut r = EditRecipe { masks: serde_json::from_value(serde_json::Value::Array(neutral)).unwrap(), ..Default::default() };
        if let Some(dir) = std::env::var_os("AUTOSHADE_EDIT_PROBE_BASE_DIR") {
            crate::store::resolve_mask_paths(&mut r, std::path::Path::new(&dir));
        }
        r
    });
    let scratch = std::env::temp_dir().join(format!("autoshade-edit-probe-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let plate_frame = frame.clone();
    let tools = EditTools {
        source: Box::new(move |_, _| Ok((crate::render::Plate::baked(plate_frame.clone()), EditRecipe::default()))),
        sky: Box::new(|_| sky.clone().ok_or_else(|| anyhow::anyhow!("no sky in the dump"))),
        subject: Box::new(|_| subject.clone().ok_or_else(|| anyhow::anyhow!("no subject in the dump"))),
        reference: Box::new(|_| anyhow::bail!("no references in the probe")),
        masks: Box::new(|_, rec| {
            let n = rec.masks.len();
            let geometries = rec.masks.iter_mut().flat_map(|m| std::iter::once(&mut m.mask).chain(m.components.iter_mut().map(|c| &mut c.geometry)));
            for (k, g) in geometries.enumerate() {
                if let MaskGeometry::AiMask { subtype, ref_x, ref_y, raster, gesture, .. } = g {
                    let mut points = vec![(*ref_x, *ref_y)];
                    for s in gesture.iter() {
                        for d in s.dabs.lines() {
                            let f: Vec<f32> = d.split_whitespace().skip(1).filter_map(|v| v.parse().ok()).collect();
                            if d.starts_with("d ") && f.len() == 2 {
                                points.push((f[0], f[1]));
                            }
                        }
                    }
                    let object = (*subtype == 0).then(|| object_cut(&points)).flatten();
                    // The live run's own sky cut when there is one: the
                    // dump's sky is the measurement's refined area mask.
                    let sky_cut = (*subtype == 2).then(|| largest_cut(0.5, 0.02)).flatten();
                    let cut = match subtype {
                        2 => sky_cut.as_ref().or(sky.as_ref()),
                        1 => subject.as_ref(),
                        _ => object.as_ref().or(place.as_ref()),
                    };
                    let p = scratch.join(format!("cut-{k}-{subtype}-{n}.png"));
                    cut.expect("the dump holds this selection").save(&p).unwrap();
                    *raster = Some(p.display().to_string());
                }
            }
            None
        }),
        render: Box::new(|_, r| Ok(crate::render::develop_preview(&frame, r))),
        dump: None,
    };
    let cfg = crate::pipeline::advise::tests::stub_cfg("http://127.0.0.1:9");
    let req = crate::pipeline::GradeRequest::default();
    let raw = std::path::Path::new("probe.png");
    let started = std::time::Instant::now();
    let first_session = EditSession::prepare(raw, &cfg, &req, None, &[], base.as_ref(), &tools).expect("the start");
    let start_masks = |r: Option<&EditRecipe>| -> Vec<String> { r.map(|b| b.masks.iter().map(|m| m.name.clone()).collect()).unwrap_or_default() };
    // `AUTOSHADE_EDIT_PROBE_FIRST`: the first round's reply, laid and dosed
    // in the first session; this one is then its revision, laid on a session
    // continued from that result (its masks, the engine's own among them).
    let continued = std::env::var_os("AUTOSHADE_EDIT_PROBE_FIRST").map(|first| {
        let first = std::fs::read_to_string(first).unwrap();
        let names: Vec<AreaName> = first_session.measured_looks().iter().map(|(n, _)| *n).collect();
        let mut r1 = crate::advisor::edits::parse_edits(&first, &names, &start_masks(base.as_ref()), 0, &[]).expect("the first reply parses");
        as_dumped(&first, &mut r1);
        let out1 = first_session.lay(r1).expect("the first round");
        let next = first_session.continued(&out1.recipe).expect("the revision's start");
        (next, start_masks(Some(&out1.recipe)))
    });
    let (session, mask_names) = match &continued {
        Some((next, masks)) => (next, masks.clone()),
        None => (&first_session, start_masks(base.as_ref())),
    };
    for (n, a) in &session.measured_looks() {
        println!("edit probe start {}: L {:?} ab {:?}", n.as_str(), a.l, a.ab);
    }
    let names: Vec<AreaName> = session.measured_looks().iter().map(|(n, _)| *n).collect();
    let mut r = crate::advisor::edits::parse_edits(&text, &names, &mask_names, 0, &[]).expect("the canned reply parses");
    as_dumped(&text, &mut r);
    println!("edit probe dropped: {:?}", r.dropped);
    // `AUTOSHADE_EDIT_PROBE_HINT`: a check's JSON (`edit-check.json` of the
    // round before) whose `hint_points` bind this round as a revision.
    let hint: Vec<crate::advisor::HintPart> = std::env::var_os("AUTOSHADE_EDIT_PROBE_HINT")
        .map(|p| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(p).unwrap()).unwrap())
        .and_then(|v| v["hint_points"].as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let way = serde_json::from_value(p["way"].clone()).ok()?;
            crate::advisor::HintPart::from_wire(p["area"].as_str()?, p["point"].as_str()?, way, &[])
        })
        .collect();
    println!("edit probe hint: {hint:?}");
    let out = session.lay_bound(r, &hint).expect("the reply is laid and dosed");
    for (stage, reading) in &out.stages {
        println!("edit probe {stage}: {reading}");
    }
    for n in &out.notes {
        println!("edit probe note {}: {:?}", n.key.trim(), n.args);
    }
    for m in &out.recipe.masks {
        let comps: Vec<String> = m.components.iter().map(|c| format!("{:?} {}", c.mode, serde_json::to_string(&c.geometry).unwrap_or_default().chars().take(140).collect::<String>())).collect();
        println!("edit probe mask {}: {} | {:?}", m.name, serde_json::to_string(&m.mask).unwrap_or_default().chars().take(140).collect::<String>(), comps);
    }
    println!("edit probe: {w}x{h}, {:.1} s", started.elapsed().as_secs_f32());
    if let Some(dir) = std::env::var_os("AUTOSHADE_EDIT_PROBE_OUT").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&dir).unwrap();
        frame.to_rgb8().save(dir.join("probe-start.png")).unwrap();
        let small = crate::render::Plate::baked(frame.clone());
        crate::render::develop_preview(&small, &without_framing(&out.recipe)).to_rgb8().save(dir.join("probe-result.png")).unwrap();
        // `AUTOSHADE_EDIT_PROBE_ABLATE`: the result again with each control
        // the edit moved put back to its default, one at a time, to find
        // which one makes a defect.
        if std::env::var_os("AUTOSHADE_EDIT_PROBE_ABLATE").is_some() {
            let full = serde_json::to_value(without_framing(&out.recipe)).unwrap();
            let base = serde_json::to_value(EditRecipe::default()).unwrap();
            let blank = serde_json::to_value(crate::recipe::LocalAdjustment::default()).unwrap();
            let mut cases: Vec<(String, serde_json::Value)> = Vec::new();
            for (k, v) in full.as_object().unwrap() {
                if k != "masks" && base.get(k) != Some(v) {
                    let mut r = full.clone();
                    r[k.as_str()] = base[k.as_str()].clone();
                    cases.push((format!("global-{k}"), r));
                }
            }
            for (i, m) in full["masks"].as_array().unwrap().iter().enumerate() {
                let name: String = m["name"].as_str().unwrap_or("").chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
                for (k, v) in m.as_object().unwrap() {
                    if v.is_number() && blank.get(k).is_some_and(|d| d != v) {
                        let mut r = full.clone();
                        r["masks"][i][k.as_str()] = blank[k.as_str()].clone();
                        cases.push((format!("mask-{name}-{k}"), r));
                    }
                }
                let mut r = full.clone();
                r["masks"].as_array_mut().unwrap().remove(i);
                cases.push((format!("mask-{name}-all"), r));
            }
            for (label, r) in cases {
                let recipe: EditRecipe = serde_json::from_value(r).unwrap();
                crate::render::develop_preview(&small, &recipe).to_rgb8().save(dir.join(format!("ablate-{label}.png"))).unwrap();
            }
        }
    }
    drop(continued);
    drop(first_session);
    drop(tools);
    let _ = std::fs::remove_dir_all(scratch);
}

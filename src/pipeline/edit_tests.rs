//! The edits laid on a start and dosed; the references' targets; the ring a
//! halo would show in; and ONE measurement over a stated-look dump.

use super::super::dose;
use super::super::edit_apply::{self, GroupKind};
use super::*;
use crate::advisor::edits::{Expect, MaskEdit, MaskOp, SetValue};
use crate::recipe::{Crop, LocalAdjustment, MaskGeometry, MaskRole};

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
            MaskEdit { op: MaskOp::Change, name: "sign".into(), mask: None, range: None, inverted: None, set: vec![set("saturation", 60.0)], curve: None },
            MaskEdit {
                op: MaskOp::Add,
                name: "dark sky".into(),
                mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 0.6, "full_x": 0.5, "full_y": 0.2})),
                range: None,
                inverted: None,
                set: vec![set("exposure_ev", -0.5)],
                curve: None,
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
        let r = applied.dosed(&f).unwrap();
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
    let half = applied.dosed(&[0.5, 2.0, 0.25]).unwrap();
    assert!((half.exposure_ev - 0.35).abs() < 1e-5, "0.2 + 0.5 x (0.5 - 0.2): {}", half.exposure_ev);
    assert!((half.contrast - 12.5).abs() < 1e-4, "{}", half.contrast);
    assert_eq!(half.color_grade.shadow_hue, 220.0, "a wheel's hue is a position, never dosed");
    assert!((half.color_grade.shadow_sat - 15.0).abs() < 1e-4, "its saturation is: {}", half.color_grade.shadow_sat);
    assert!((half.masks[1].saturation - 90.0).abs() < 1e-4, "30 + 2 x 30: {}", half.masks[1].saturation);
    assert!((half.masks[2].exposure_ev + 0.125).abs() < 1e-5, "{}", half.masks[2].exposure_ev);
    assert!(matches!(applied.groups[2].kind, GroupKind::Mask(ref n) if n == "dark sky"));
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
    r.masks[0] = MaskEdit { op: MaskOp::Remove, name: "sign".into(), mask: None, range: None, inverted: None, set: vec![], curve: None };
    let applied = edit_apply::apply(&base, &r).unwrap();
    let out = applied.dosed(&vec![2.0; applied.groups.len()]).unwrap();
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

/// The dose loop RAISES an edit that falls short of its stated look, cuts
/// one that moves its goal the wrong way to the least of itself, and never
/// moves a control the edits did not name.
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
    let goal = |g: AreaStatement| vec![dose::Goal { label: "frame".into(), source: dose::Source::Stated, group: 0, weight: weight.clone(), start: now, goal: g }];
    let first = look::measure(&look::lab_of_image(&render(&applied.dosed(&[1.0]).unwrap()).unwrap().to_rgb8()), &weight);
    let at_one = dose::progress(&now, &first, &brighter);
    let d = dose::dose(&applied, &goal(brighter), &start_lab, std::slice::from_ref(&weight), &render).unwrap();
    assert!(d.factors[0] > 1.5, "an under-done edit is raised: {:?} (progress at 1: {at_one:.2})", d.factors);
    assert!((d.readings[0].progress - 1.0).abs() < (at_one - 1.0).abs(), "{:?} vs {at_one}", d.readings);
    assert!(applied.touches_only_its_groups(&d.recipe));
    assert_eq!(d.recipe.contrast, 7.0);
    let darker = AreaStatement { l: now.l.map(|v| (v - 15.0).max(0.0)), ab: now.ab };
    let d = dose::dose(&applied, &goal(darker), &start_lab, std::slice::from_ref(&weight), &render).unwrap();
    assert_eq!(d.factors, vec![dose::DOSE_MIN], "an edit the wrong way is cut to the least of itself");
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
    r.expect = vec![Expect { area: "dark sky".into(), look: AreaStatement { l: [5.0, 10.0, 15.0, 20.0, 30.0], ab: [[0.0, -20.0]; 3] } }];
    let applied = edit_apply::apply(&start, &r).unwrap();
    let edited = applied.dosed(&[1.0]).unwrap();
    let (goals, coverage) = mask_goals(&applied, &edited, &plate, &lab, &r);
    assert_eq!((goals.len(), coverage.len()), (1, 1));
    assert!(goals[0].start.share > 0.2 && goals[0].start.share < 0.8, "{}", goals[0].start.share);
}

/// THE EDIT PROBE (a measurement, not a gate) over a stated-look dump and a
/// canned reply: `AUTOSHADE_EDIT_PROBE_DIR` = a dump folder holding
/// `statement-frame.png`, `statement-sky.png` (and `statement-subject.png`,
/// `statement-place-1.png` when present); `AUTOSHADE_EDIT_PROBE_REPLY` = a
/// file with the reply's JSON; optional `AUTOSHADE_EDIT_PROBE_OUT` for the
/// start and the result. An `ai` object selection is cut from the dump's
/// first place mask (no segmenter runs). Prints the groups, the factors, the
/// readings and each mask's ring change.
#[test]
#[ignore = "a measurement over a stated-look dump"]
fn edit_probe_on_a_dump() {
    let (Some(dir), Some(reply)) = (std::env::var_os("AUTOSHADE_EDIT_PROBE_DIR"), std::env::var_os("AUTOSHADE_EDIT_PROBE_REPLY")) else {
        eprintln!("AUTOSHADE_EDIT_PROBE_DIR / _REPLY not set — nothing to measure");
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let load = |n: &str| image::open(dir.join(n)).ok();
    let frame = load("statement-frame.png").expect("the frame").thumbnail(dose::DOSE_EDGE, dose::DOSE_EDGE);
    let (w, h) = (frame.width(), frame.height());
    let gray = |n: &str| load(n).map(|i| mask_at(&i.to_luma8(), w, h));
    let text = std::fs::read_to_string(reply).unwrap();
    let measured = measure_areas(&frame, gray("statement-sky.png").as_ref(), gray("statement-subject.png").as_ref());
    let names: Vec<AreaName> = measured.looks.iter().map(|(n, _)| *n).collect();
    for (n, a) in &measured.looks {
        println!("edit probe start {}: L {:?} ab {:?}", n.as_str(), a.l, a.ab);
    }
    let r = crate::advisor::edits::parse_edits(&text, &names, &[], 0, &[]).expect("the canned reply parses");
    println!("edit probe dropped: {:?}", r.dropped);
    let plate = crate::render::Plate::baked(frame.clone());
    let start = EditRecipe::default();
    let mut applied = edit_apply::apply(&start, &r).unwrap();
    let scratch = std::env::temp_dir().join(format!("autoshade-edit-probe-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let place = gray("statement-place-1.png");
    applied
        .resolve_masks(|rec| {
            for (k, m) in rec.masks.iter_mut().enumerate() {
                if let MaskGeometry::AiMask { raster, .. } = &mut m.mask {
                    let p = scratch.join(format!("object-{k}.png"));
                    place.as_ref().expect("the dump's place mask").save(&p).unwrap();
                    *raster = Some(p.display().to_string());
                }
            }
            None
        })
        .unwrap();
    let render = |rec: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rec)) };
    let n = applied.groups.len();
    let edited = applied.dosed(&vec![1.0; n]).unwrap();
    let global = applied.groups.iter().position(|g| g.kind == GroupKind::Global).unwrap_or(usize::MAX);
    let mut goals = area_goals(&measured, &[], &r, global);
    let (mg, coverage) = mask_goals(&applied, &edited, &plate, &measured.lab, &r);
    goals.extend(mg);
    let weights: Vec<Vec<f32>> = (0..n).map(|g| coverage.iter().find(|(k, _)| *k == g).map_or_else(|| vec![1.0; measured.lab.len()], |(_, c)| c.clone())).collect();
    let started = std::time::Instant::now();
    let first: Vec<String> = goals
        .iter()
        .map(|g| {
            let lab = look::lab_of_image(&render(&edited).unwrap().to_rgb8());
            format!("{} {:.0}%", g.label, 100.0 * dose::progress(&g.start, &look::measure(&lab, &g.weight), &g.goal))
        })
        .collect();
    println!("edit probe at factor 1: {}", first.join("; "));
    let mut d = dose::dose(&applied, &goals, &measured.lab, &weights, &render).unwrap();
    dose::hold_haloes(&applied, &goals, &mut d, &coverage, (w as usize, h as usize), &render).unwrap();
    let labels: Vec<String> = applied.groups.iter().map(|g| g.label()).collect();
    println!("edit probe groups {labels:?} factors {:?} held {:?} renders {}", d.factors, d.held, d.renders);
    println!("edit probe dosed: {}", d.readings.iter().map(dose::Reading::line).collect::<Vec<_>>().join("; "));
    let result = render(&d.recipe).unwrap();
    let rl = look::lab_of_image(&result.to_rgb8());
    for (g, cov) in &coverage {
        let mut without = d.factors.clone();
        without[*g] = 0.0;
        let bl = look::lab_of_image(&render(&applied.dosed(&without).unwrap()).unwrap().to_rgb8());
        let clipped = rl.iter().zip(cov).filter(|(p, c)| **c > 0.5 && (p[0] >= 99.0 || p[0] <= 1.0)).count();
        println!("edit probe {}: ring change {:.2}, clipped inside {clipped}", labels[*g], dose::ring_change(&rl, &bl, cov, w as usize, h as usize));
    }
    println!("edit probe applied: {}", applied.describe(&d.recipe));
    println!("edit probe: {w}x{h}, {:.1} s", started.elapsed().as_secs_f32());
    if let Some(out) = std::env::var_os("AUTOSHADE_EDIT_PROBE_OUT").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&out).unwrap();
        frame.to_rgb8().save(out.join("probe-start.png")).unwrap();
        result.to_rgb8().save(out.join("probe-result.png")).unwrap();
        render(&edited).unwrap().to_rgb8().save(out.join("probe-factor-1.png")).unwrap();
    }
    let _ = std::fs::remove_dir_all(scratch);
}

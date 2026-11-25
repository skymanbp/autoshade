//! The guards of round 24 (2026-11-25): the clipping guard counts detail
//! lost, a step guard holds the knob whose own response causes what it
//! guards against, and the held list names the guard that reduced a knob.

use super::super::dose;
use super::super::edit_apply;
use super::*;
use crate::advisor::edits::{MaskEdit, MaskOp, SetValue};

fn set(control: &str, value: f32) -> SetValue {
    SetValue { control: control.into(), value }
}

/// A look whose black point is `black` and the rest as `start`, over
/// `weight`.
fn black_goal(start: AreaLook, black: f32, weight: Vec<f32>) -> dose::Goal {
    let mut l = start.l;
    l[0] = black;
    dose::Goal { left: [false; 11], stand: [None; 11], label: "trees".into(), source: dose::Source::Stated, group: 0, weight, start, goal: AreaStatement { l, ab: start.ab } }
}

/// (a) A pixel already black in the start of this edit, or inside a region
/// whose look asks for black (its black point within one visible step of the
/// clip), loses no detail going black; any other pixel going black does. Ten
/// pixels, four black in the start, all ten black now.
///
/// MUTATION: count a pixel black in the start (drop the start term of
/// `dose::clip_exempt`) — the first assertion goes red; leave the goals out
/// of it — the second goes red; let a black point a visible step above the
/// clip ask for black — the third goes red.
#[test]
fn a_pixel_black_from_the_start_or_asked_black_is_not_detail_lost() {
    let start: Vec<[f32; 3]> = (0..10).map(|i| [if i < 4 { 0.5 } else { 20.0 }, 0.0, 0.0]).collect();
    let now = vec![[0.5f32, 0.0, 0.0]; 10];
    let whole = vec![1.0f32; 10];
    let look = look::measure(&start, &whole);
    let none = dose::clip_exempt(&start, &[]);
    let share = dose::lost_share(&now, &whole, &none);
    assert!((share - 0.6).abs() < 1e-6, "the four black from the start lose nothing, the six gone black do: {share}");
    let three: Vec<f32> = (0..10).map(|i| if (4..7).contains(&i) { 1.0 } else { 0.0 }).collect();
    let asks = dose::clip_exempt(&start, &[black_goal(look, dose::CLIP_BLACK + 1.5, three.clone())]);
    let share = dose::lost_share(&now, &whole, &asks);
    assert!((share - 0.3).abs() < 1e-6, "three of them lie in a region asked black: {share}");
    let short = dose::clip_exempt(&start, &[black_goal(look, dose::CLIP_BLACK + dose::GOAL_MIN_DISTANCE, three)]);
    let share = dose::lost_share(&now, &whole, &short);
    assert!((share - 0.6).abs() < 1e-6, "a black point a visible step above the clip does not ask for black: {share}");
}

/// (b) A step the clipping guard refuses holds the knob whose own measured
/// response clips, not the knob that moves the picture most. Half the frame
/// is near white, half mid grey; the reply lifts the frame a little
/// (Exposure) and turns it magenta (Tint); its look, stated for the grey half
/// alone, asks it a good deal brighter and far more magenta. The lift blows
/// the near-white half, which no look holds: Exposure is held for the
/// clipping, and Tint — the larger mover, which clips nothing — goes on.
///
/// MUTATION: hold the largest mover again on a clipping refusal — Tint is
/// held for the clipping and the first assertion goes red.
#[test]
fn a_refused_step_holds_the_knob_whose_response_clips() {
    let (w, h) = (64usize, 32usize);
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w as u32, h as u32, |x, _| {
        if x < 32 {
            let v = 238 + (x % 8) as u8 * 2;
            image::Rgb([v, v, v])
        } else {
            image::Rgb([110, 110, 110])
        }
    })));
    let frame = vec![1.0f32; w * h];
    let grey: Vec<f32> = (0..w * h).map(|p| if p % w >= 32 { 1.0 } else { 0.0 }).collect();
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start = EditRecipe::default();
    let r = EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.1), set("tint", 40.0)], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let now = look::measure(&start_lab, &grey);
    let mut goal = AreaStatement { l: now.l, ab: now.ab };
    for v in &mut goal.l {
        *v += 12.0;
    }
    for band in &mut goal.ab {
        band[0] += 20.0;
    }
    let g = dose::Goal { left: [false; 11], stand: [None; 11], label: "grey".into(), source: dose::Source::Stated, group: 0, weight: grey.clone(), start: now, goal };
    let d = dose::dose(&applied, std::slice::from_ref(&g), &start_lab, &dose::Guards::plain(std::slice::from_ref(&frame)), &render, dose::Stage::own(&applied)).unwrap();
    let key = |k: usize| applied.knobs()[k].key.as_str();
    let named: Vec<(&str, &str)> = d.held.iter().map(|&(k, why)| (key(k), why)).collect();
    assert!(named.iter().all(|&(k, _)| k != "tint"), "the larger mover clips nothing and is not held: {named:?}");
    assert!(named.contains(&("exposure_ev", "clipping")), "the lift that blows the bright half is held: {named:?}");
    let tint = applied.knobs().iter().position(|k| k.key == "tint").unwrap();
    assert!(d.factors[tint] > 1.0, "the magenta goes on: x{}", d.factors[tint]);
}

/// The masks' footprints are one sheet whatever their number: a panel
/// per mask in the order the request lists them, laid out in a near-square
/// grid, each the start dimmed with what its mask selects lit at its weight;
/// the names come back in panel order.
///
/// MUTATION: draw every panel dimmed whatever the weight — the inside of
/// the first mask is no brighter than its outside and the last assertion
/// goes red.
#[test]
fn the_footprints_are_one_sheet_a_panel_per_mask() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(96, 64, image::Rgb([120, 120, 120]))));
    let radial = |name: &str, left: f32| crate::recipe::LocalAdjustment {
        name: name.into(),
        mask: serde_json::from_value(serde_json::json!({"kind": "radial", "top": 0.1, "left": left, "bottom": 0.5, "right": left + 0.3, "feather": 0.0, "roundness": 0.0, "flipped": false, "angle": 0.0})).unwrap(),
        exposure_ev: 0.3,
        ..Default::default()
    };
    let start = EditRecipe { masks: (0..5).map(|i| radial(&format!("m{i}"), 0.1 * i as f32)).collect(), ..Default::default() };
    let picture = crate::render::develop_preview(&plate, &super::without_framing(&start));
    let (sheet, names) = super::footprints::footprints(&start, &plate, &picture).expect("five masks, one sheet");
    assert_eq!(names, ["m0", "m1", "m2", "m3", "m4"]);
    assert_eq!(sheet.dimensions(), (3 * 96 + 2 * 6, 2 * 64 + 6), "five panels in three columns and two rows");
    // The first mask spans x 0-0.3, y 0.1-0.5 of its panel (an ellipse
    // centred near x 14, y 19 px; its number's tab covers the 20 x 28 px at
    // the corner); nothing selects the bottom right.
    let inside = sheet.get_pixel(22, 25).0[0];
    let outside = sheet.get_pixel(80, 55).0[0];
    assert!(inside > outside + 40, "the first mask's selection is lit ({inside}) over the dimmed rest ({outside})");
    assert!(super::footprints::footprints(&EditRecipe::default(), &plate, &picture).is_none(), "no mask, no sheet");
}

/// Round 25: the engine's own mask is reused, not added again. A start
/// that already has the engine's "AI dose: sky" gets that mask's tools —
/// one mask of the name, its group pointing at it, its selection kept.
///
/// MUTATION: always push a new mask in `add_engine_mask` — the start's
/// mask and a second one of the same name, and this goes red; leave out a
/// reused engine mask whose tools sit at 0 (the idle rule for an added one)
/// — the start's mask is gone and this goes red.
#[test]
fn the_engines_own_mask_is_reused_not_added_again() {
    let sky = crate::recipe::LocalAdjustment {
        name: "AI dose: sky".into(),
        mask: serde_json::from_value(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 0.6, "full_x": 0.5, "full_y": 0.1})).unwrap(),
        exposure_ev: -0.2,
        ..Default::default()
    };
    let start = EditRecipe { masks: vec![sky], ..Default::default() };
    let r = EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.1)], ..Default::default() };
    let mut applied = edit_apply::apply(&start, &r).unwrap();
    let g = applied.add_engine_mask("AI dose: sky", "sky", false, "sky").expect("the engine's mask");
    let edited = applied.dosed(&applied.initial()).unwrap();
    assert_eq!(edited.masks.iter().filter(|m| m.name == "AI dose: sky").count(), 1, "one mask of the name");
    assert_eq!(applied.groups[g].mask_index(), Some(0), "the group is the start's mask");
    assert!(matches!(edited.masks[0].mask, crate::recipe::MaskGeometry::Linear { .. }), "its selection kept");
    assert!(applied.knobs().iter().any(|k| k.group == g && k.tool), "its tools are free");
}

/// (c) The held list names the guard that REDUCED a knob: a knob a step
/// guard held before and the seam guard then halves is listed first for the
/// seam (the dose line reads the first), the earlier hold after it.
///
/// MUTATION: name a halved knob only when no guard held it before (round
/// 23's `if !any`) — "clipping" stays its first name and this goes red.
#[test]
fn the_guard_that_halved_a_knob_is_named_for_it() {
    let (w, h) = (96u32, 64u32);
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([110, 110, 110]))));
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start = EditRecipe::default();
    let hard = MaskEdit {
        op: MaskOp::Add,
        name: "top".into(),
        mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 0.5, "full_x": 0.5, "full_y": 0.49})),
        range: None,
        inverted: None,
        set: vec![set("exposure_ev", 1.5)],
        curve: None,
        exclude: None,
    };
    let r = EditReply { look: "x".into(), masks: vec![hard], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let edited = applied.dosed(&applied.initial()).unwrap();
    let i = applied.groups[g].mask_index().unwrap();
    let cov = super::coverage_of(&edited.masks[i], i, &plate, &edited);
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weights = vec![cov.clone()];
    let mut d = dose::dose(&applied, &[], &start_lab, &dose::Guards::plain(&weights), &render, dose::Stage::own(&applied)).unwrap();
    let k = applied.knobs().iter().position(|k| k.key == "exposure_ev").unwrap();
    d.held.push((k, "clipping"));
    dose::hold_haloes(&applied, &[], &mut d, &[(g, cov)], (w as usize, h as usize), &render).unwrap();
    assert!(d.factors[k] < 1.0, "the premise: the seam guard halves the lift: x{}", d.factors[k]);
    let first = d.held.iter().find(|(x, _)| *x == k).map(|(_, why)| *why);
    assert!(first.is_some_and(|why| why.contains("seam")), "the seam guard is named first: {:?}", d.held);
    assert!(d.held.contains(&(k, "clipping")), "the earlier hold stays after it: {:?}", d.held);
}

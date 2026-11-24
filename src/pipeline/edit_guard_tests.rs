//! The round of 2026-11-23's guards: an object cut keeps the body under its
//! point, a mask's edit may not leave a seam where the picture has no edge,
//! the dose never carries a stated look past its mark, and a cut is feathered
//! only where the picture has no edge.

use super::super::dose;
use super::super::edit_apply;
use super::*;
use crate::advisor::edits::SetValue;

/// A board on a thin pole, cut as one object: a point on the board keeps
/// the board and drops the pole; a point on the pole keeps everything it
/// reaches (the pole is its own body there), so nothing is rewritten.
///
/// MUTATION: return the cut unchanged (or erode by a fixed small radius) —
/// the pole survives and the first assertion goes red.
#[test]
fn an_object_cut_keeps_the_body_under_its_point_and_drops_a_thin_pole() {
    let dir = std::env::temp_dir().join(format!("autoshade-body-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cut.png");
    let (w, h) = (200u32, 160u32);
    let board = |x: u32, y: u32| (40..160).contains(&x) && (20..80).contains(&y);
    let pole = |x: u32, y: u32| (96..104).contains(&x) && (80..160).contains(&y);
    image::GrayImage::from_fn(w, h, |x, y| image::Luma([if board(x, y) || pole(x, y) { 255 } else { 0 }])).save(&path).unwrap();
    let body = super::session::keep_body(path.to_str().unwrap(), &[(0.5, 0.3)]).expect("the pole is dropped");
    let m = image::open(&body).unwrap().to_luma8();
    assert_eq!(m.get_pixel(100, 150).0[0], 0, "the pole's foot is gone");
    assert_eq!(m.get_pixel(60, 50).0[0], 255, "the board stays whole");
    assert_eq!(m.get_pixel(150, 75).0[0], 255, "to its corners");
    let _ = std::fs::remove_dir_all(dir);
}

/// The seam guard reads a mask's edit across its boundary only where the
/// PHOTOGRAPH has no edge: a darkened half of a flat frame is a seam, the same
/// darkening along a real edge (two different colours meeting) is not, and
/// another mask's step on the same line does not hide it.
///
/// MUTATION: count every crossing, smooth or not — the edge case reads the
/// full step and its assertion goes red; read smoothness on `without` instead
/// of the photo — the last assertion goes red.
#[test]
fn a_seam_is_a_step_in_the_edit_where_the_picture_has_no_edge() {
    let (w, h) = (100usize, 60usize);
    let cov: Vec<f32> = (0..w * h).map(|i| if i / w < 30 { 1.0 } else { 0.0 }).collect();
    let flat = vec![[60.0f32, 0.0, -5.0]; w * h];
    let darker: Vec<[f32; 3]> = (0..w * h).map(|i| if i / w < 30 { [40.0, 0.0, -5.0] } else { [60.0, 0.0, -5.0] }).collect();
    let seam = dose::seam_step(&darker, &flat, &flat, &cov, w, h);
    assert!(seam > dose::SEAM_MAX, "20 L* darker inside a featureless frame: {seam}");
    let edged: Vec<[f32; 3]> = (0..w * h).map(|i| if i / w < 30 { [80.0, -10.0, -30.0] } else { [40.0, 10.0, 20.0] }).collect();
    let edged_darker: Vec<[f32; 3]> = edged.iter().enumerate().map(|(i, p)| if i / w < 30 { [p[0] - 20.0, p[1], p[2]] } else { *p }).collect();
    assert!(dose::seam_step(&edged_darker, &edged, &edged, &cov, w, h) < 1e-6, "a real edge hides the step");
    // Another mask brightened the outside by 15 L* first: `without` now has
    // an edge on the line, the photograph still has none.
    let other: Vec<[f32; 3]> = (0..w * h).map(|i| if i / w < 30 { [60.0, 0.0, -5.0] } else { [75.0, 0.0, -5.0] }).collect();
    let both: Vec<[f32; 3]> = other.iter().enumerate().map(|(i, p)| if i / w < 30 { [p[0] - 20.0, p[1], p[2]] } else { *p }).collect();
    let hidden = dose::seam_step(&both, &other, &flat, &cov, w, h);
    assert!(hidden > dose::SEAM_MAX, "another mask's step does not hide this one's: {hidden}");
}

fn set(control: &str, value: f32) -> SetValue {
    SetValue { control: control.into(), value }
}

/// Two goals on one region asking +6 and +30 L* of one knob: the least
/// squares point between them would carry the first to several times its
/// way. The progress guard, in the reply's own dose as in every stage, keeps
/// the near goal within one visible step (`GOAL_MIN_DISTANCE`) of the
/// distance from its look it had where the stage started.
///
/// MUTATION: apply the progress guard only where the engine's tools are free
/// (as the protection was) — the near goal is carried far past its look and
/// the first assertion goes red.
#[test]
fn no_step_buys_one_goal_at_anothers_expense() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 48, image::Rgb([90, 90, 90]))));
    let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, r)) };
    let start = EditRecipe::default();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; start_lab.len()];
    let now = look::measure(&start_lab, &weight);
    let lift = |d: f32| AreaStatement { l: now.l.map(|v| (v + d).min(100.0)), ab: now.ab };
    let goal = |label: &str, g: AreaStatement| dose::Goal { left: [false; 11], label: label.into(), source: dose::Source::Stated, group: 0, weight: weight.clone(), start: now, goal: g };
    let goals = vec![goal("near", lift(6.0)), goal("far", lift(30.0))];
    let r = EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.2)], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let d = dose::dose(&applied, &goals, &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, dose::Stage::own(&applied)).unwrap();
    let first = look::measure(&look::lab_of_image(&render(&applied.dosed(&applied.initial()).unwrap()).unwrap().to_rgb8()), &weight);
    let at_start = dose::distance(&first, &goals[0].goal);
    let last = look::measure(&look::lab_of_image(&render(&d.recipe).unwrap().to_rgb8()), &weight);
    let near = dose::distance(&last, &goals[0].goal);
    assert!(near <= at_start + dose::GOAL_MIN_DISTANCE + 1e-3, "the near look ends no more than a visible step farther: {at_start} -> {near}");
    assert!(dose::distance(&last, &goals[1].goal) < dose::distance(&first, &goals[1].goal), "and the far one goes on");
}

/// A cut across a featureless frame is feathered (its alpha ramps over the
/// feather's width); the same cut along a real edge stays as cut.
///
/// MUTATION: skip the smoothness test (blur every crossing) — the edged
/// frame's cut is softened and the last assertion goes red; or return the
/// mask unchanged — the first goes red.
#[test]
fn a_cut_is_feathered_only_where_the_picture_has_no_edge() {
    let (w, h) = (200u32, 120u32);
    let cut = image::GrayImage::from_fn(w, h, |_, y| image::Luma([if y < 60 { 255 } else { 0 }]));
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([150, 160, 175])));
    let soft = super::super::edit_feather::feather_smooth(&flat, &cut).expect("a featureless crossing is feathered");
    let a = |m: &image::GrayImage, y: u32| m.get_pixel(100, y).0[0];
    assert!(a(&soft, 57) < 250 && a(&soft, 62) > 5, "the alpha ramps across the line: {} {}", a(&soft, 57), a(&soft, 62));
    let edged = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |_, y| if y < 60 { image::Rgb([60, 90, 160]) } else { image::Rgb([190, 150, 90]) }));
    assert!(super::super::edit_feather::feather_smooth(&edged, &cut).is_none(), "a real edge keeps the cut");
}

/// A look the reply carried past its mark is pulled back under the
/// progress guard: its distance from the look counts the overshoot as a
/// miss, so coming back is a gain, not a loss, and it comes back on target
/// (within one visible step).
///
/// MUTATION: read the guard on the projection along the start-to-goal line
/// (the reading `progress` replaced) — the step back from 200 % reads as the
/// goal losing ground, is refused, and the goal stays far past its look.
#[test]
fn the_protection_lets_an_overshot_look_come_back_to_its_mark() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 48, image::Rgb([90, 90, 90]))));
    let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, r)) };
    let start = EditRecipe::default();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; start_lab.len()];
    let now = look::measure(&start_lab, &weight);
    let lifted = look::measure(&look::lab_of_image(&render(&EditRecipe { exposure_ev: 1.0, ..Default::default() }).unwrap().to_rgb8()), &weight);
    // The mark: half of what Exposure +1 does.
    let goal = AreaStatement { l: std::array::from_fn(|k| (now.l[k] + lifted.l[k]) / 2.0), ab: now.ab };
    let goals = vec![dose::Goal { left: [false; 11], label: "lift".into(), source: dose::Source::Stated, group: 0, weight: weight.clone(), start: now, goal }];
    let r = EditReply { look: "x".into(), global: vec![set("exposure_ev", 1.0)], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let stage = dose::Stage::own(&applied);
    let d = dose::dose(&applied, &goals, &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, stage).unwrap();
    assert!(dose::distance(&now, &goals[0].goal) >= 3.0 * dose::GOAL_MIN_DISTANCE, "the premise: the mark is visibly far from both ends");
    assert!(d.readings[0].on_target(), "the overshot look comes back on target: {}", d.readings[0].line());
}

/// What belongs to the reply is read per CONTROL: a control the reply set
/// on a mask is never one of the engine's tools there (it is dosed through
/// its own factor), and every tone-region and colour control it left unset
/// is.
///
/// MUTATION: let `add_tools` bring a control the reply set — exposure
/// appears among the tools and the first assertion goes red.
#[test]
fn a_control_the_reply_set_is_never_a_tool() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 48, image::Rgb([200, 200, 200]))));
    let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, r)) };
    let start = EditRecipe::default();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; start_lab.len()];
    let now = look::measure(&start_lab, &weight);
    let whole = serde_json::json!({"kind": "radial", "top": -0.5, "left": -0.5, "bottom": 1.5, "right": 1.5, "feather": 0.0, "roundness": 0.0, "flipped": false, "angle": 0.0});
    let mask = crate::advisor::edits::MaskEdit {
        op: crate::advisor::edits::MaskOp::Add,
        name: "m".into(),
        mask: Some(whole),
        range: None,
        inverted: None,
        set: vec![set("exposure_ev", -0.8)],
        curve: None,
        exclude: None,
    };
    let r = EditReply { look: "x".into(), masks: vec![mask], ..Default::default() };
    let mut applied = edit_apply::apply(&start, &r).unwrap();
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(n) if n == "m")).unwrap();
    // The stated look: 8 L* brighter, against the reply's own darkening.
    let goal = AreaStatement { l: now.l.map(|v| v + 8.0), ab: now.ab };
    let goals = vec![dose::Goal { left: [false; 11], label: "m".into(), source: dose::Source::Stated, group: g, weight: weight.clone(), start: now, goal }];
    let guards = dose::Guards::plain(std::slice::from_ref(&weight));
    let _ = (&goals, &guards, &start_lab);
    applied.add_tools(g, None, "m");
    let tools: Vec<&str> = applied.knobs().iter().filter(|k| k.tool && k.group == g).map(|k| k.key.as_str()).collect();
    assert!(!tools.contains(&"exposure_ev"), "the reply's exposure is its own: {tools:?}");
    for key in ["contrast", "highlights", "shadows", "whites", "blacks", "saturation", "temperature", "tint"] {
        assert!(tools.contains(&key), "{key} is the engine's to use: {tools:?}");
    }
}

/// A contour that runs along a tile's border is still read: each tile takes
/// its rings over its square widened by the rings' width.
///
/// MUTATION: count only the pixels inside each tile — the inner ring falls
/// in one tile row, the outer in the next, and the seam reads 0.
#[test]
fn a_seam_on_a_tile_border_is_still_read() {
    let (w, h) = (100usize, 64usize);
    // The tiles are 4 px (4 % of 100): row 32 is a tile border.
    let cov: Vec<f32> = (0..w * h).map(|i| if i / w < 32 { 1.0 } else { 0.0 }).collect();
    let flat = vec![[60.0f32, 0.0, -5.0]; w * h];
    let darker: Vec<[f32; 3]> = (0..w * h).map(|i| if i / w < 32 { [40.0, 0.0, -5.0] } else { [60.0, 0.0, -5.0] }).collect();
    let seam = dose::seam_step(&darker, &flat, &flat, &cov, w, h);
    assert!(seam > dose::SEAM_MAX, "{seam}");
}

/// Two sides of the same colour with a line between them (a sign's rim
/// against a cloud of its own brightness) are an edge, not a smooth
/// crossing: the seam guard does not read the step there.
///
/// MUTATION: drop the line test from `Crossings::smooth` — the rim reads as
/// featureless and the step counts as a seam.
#[test]
fn a_line_between_two_sides_of_one_colour_is_an_edge() {
    let (w, h) = (100usize, 60usize);
    let cov: Vec<f32> = (0..w * h).map(|i| if i / w < 30 { 1.0 } else { 0.0 }).collect();
    let rimmed: Vec<[f32; 3]> = (0..w * h).map(|i| if (29..31).contains(&(i / w)) { [20.0, 0.0, 0.0] } else { [70.0, 0.0, -5.0] }).collect();
    let redder: Vec<[f32; 3]> = rimmed.iter().enumerate().map(|(i, p)| if i / w < 30 { [p[0] - 15.0, p[1] + 30.0, p[2]] } else { *p }).collect();
    assert!(dose::seam_step(&redder, &rimmed, &rimmed, &cov, w, h) < 1e-6, "the rim is an edge");
}

/// A tone tool answers a goal's L* anchors and a colour tool its a* b*.
///
/// MUTATION: let every tool answer every number — Tint answers an L* anchor
/// (the road's range: Tint +55 to darken it, and it went violet) and the
/// first assertion goes red.
#[test]
fn a_colour_tool_answers_colours_and_a_tone_tool_tones() {
    assert!(!dose::tool_answers("tint", 2), "Tint does not darken");
    assert!(dose::tool_answers("tint", 7));
    assert!(dose::tool_answers("highlights", 4));
    assert!(!dose::tool_answers("highlights", 9), "Highlights do not colour");
}

/// Two boards joined by a thin bar, a point on each: both bodies stay and
/// the bar goes; a point on one keeps only that one.
///
/// MUTATION: keep the body under the first point only — the second board is
/// dropped and the second assertion goes red.
#[test]
fn an_object_cut_keeps_the_body_under_every_point() {
    let dir = std::env::temp_dir().join(format!("autoshade-bodies-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cut.png");
    let (w, h) = (240u32, 100u32);
    let left = |x: u32, y: u32| (10..50).contains(&x) && (20..80).contains(&y);
    let right = |x: u32, y: u32| (190..230).contains(&x) && (20..80).contains(&y);
    let bar = |x: u32, y: u32| (50..190).contains(&x) && (47..53).contains(&y);
    image::GrayImage::from_fn(w, h, |x, y| image::Luma([if left(x, y) || right(x, y) || bar(x, y) { 255 } else { 0 }])).save(&path).unwrap();
    let both = image::open(super::session::keep_body(path.to_str().unwrap(), &[(0.125, 0.5), (0.875, 0.5)]).expect("the bar is dropped")).unwrap().to_luma8();
    assert_eq!(both.get_pixel(120, 50).0[0], 0, "the bar is gone");
    assert_eq!(both.get_pixel(210, 50).0[0], 255, "the second board stays");
    assert_eq!(both.get_pixel(30, 50).0[0], 255, "and the first");
    let one = image::open(super::session::keep_body(path.to_str().unwrap(), &[(0.125, 0.5)]).expect("one body")).unwrap().to_luma8();
    assert_eq!(one.get_pixel(210, 50).0[0], 0, "one point keeps one board");
    let _ = std::fs::remove_dir_all(dir);
}

/// An area whose weight the stated masks cover by half or more is governed
/// by them: its own goal leaves the dose; one they barely touch keeps it,
/// read on the rest of it, its start measured again there and its goal that
/// start plus the change the model stated.
///
/// MUTATION: keep every area goal — the covered sky stays in and the first
/// assertion goes red; keep the area's whole weight — the second goes red;
/// lay the stated absolute look on the rest (the b4a49ef re-base) — the
/// ground asks the brighter rest for its old target and the last goes red.
#[test]
fn the_masks_inside_an_area_govern_it() {
    let n = 100;
    let look = look::measure(&vec![[50.0f32, 0.0, 0.0]; n], &vec![1.0; n]);
    let goal = |label: &str, weight: Vec<f32>| dose::Goal { left: [false; 11], label: label.into(), source: dose::Source::Stated, group: 0, weight, start: look, goal: AreaStatement { l: look.l.map(|v| v + 10.0), ab: look.ab } };
    let sky = goal("sky", (0..n).map(|i| if i < 50 { 1.0 } else { 0.0 }).collect());
    let ground = goal("ground", (0..n).map(|i| if i >= 50 { 1.0 } else { 0.0 }).collect());
    let mut clouds = goal("clouds", (0..n).map(|i| if i < 40 { 1.0 } else if i < 55 { 0.5 } else { 0.0 }).collect());
    // A look of its own, not the areas' repeated.
    clouds.goal.l[2] += 2.0;
    // The rest of the ground brighter than the part the clouds cover.
    let lab: Vec<[f32; 3]> = (0..n).map(|i| if i < 55 { [50.0, 0.0, 0.0] } else { [60.0, 0.0, 0.0] }).collect();
    let kept = dose::masks_govern(vec![sky, ground], std::slice::from_ref(&clouds), &lab);
    assert!(!kept.iter().any(|g| g.label == "sky"), "the clouds mask governs the sky");
    let ground = kept.iter().find(|g| g.label == "ground").expect("the ground keeps its goal");
    assert!(ground.weight[52] == 0.5 && ground.weight[60] == 1.0, "and is read on the rest of it");
    assert!(ground.start.l[2] > 55.0 && (ground.goal.l[2] - ground.start.l[2] - 10.0).abs() < 1e-3, "its stated +10 laid on the rest's start: {:?} -> {:?}", ground.start.l, ground.goal.l);
}

/// A goal the reply itself carried past its mark does not freeze the dose:
/// the other goals still reach theirs.
///
/// MUTATION: guard a goal already past its look against going any further
/// (no share at all) — a step that lifts the mask also lifts the overshot
/// half a hair, is refused, a knob is held and the second goal stays short.
#[test]
fn a_look_the_reply_overshot_does_not_freeze_the_others() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 48, image::Rgb([90, 90, 90]))));
    let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, r)) };
    let start = EditRecipe::default();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let left: Vec<f32> = (0..start_lab.len()).map(|i| if i % 64 < 32 { 1.0 } else { 0.0 }).collect();
    let right: Vec<f32> = left.iter().map(|v| 1.0 - v).collect();
    let now_l = look::measure(&start_lab, &left);
    let now_r = look::measure(&start_lab, &right);
    let lift = |a: &AreaLook, d: f32| AreaStatement { l: a.l.map(|v| v + d), ab: a.ab };
    let half = serde_json::json!({"kind": "radial", "top": -0.5, "left": 0.5, "bottom": 1.5, "right": 1.6, "feather": 0.1, "roundness": 0.0, "flipped": false, "angle": 0.0});
    let mask = crate::advisor::edits::MaskEdit { op: crate::advisor::edits::MaskOp::Add, name: "right".into(), mask: Some(half), range: None, inverted: None, set: vec![set("exposure_ev", 0.2)], curve: None, exclude: None };
    let r = EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.4)], masks: vec![mask], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(n) if n == "right")).unwrap();
    let goals = vec![
        dose::Goal { left: [false; 11], label: "left".into(), source: dose::Source::Stated, group: 0, weight: left.clone(), start: now_l, goal: lift(&now_l, 3.0) },
        dose::Goal { left: [false; 11], label: "right".into(), source: dose::Source::Stated, group: g, weight: right.clone(), start: now_r, goal: lift(&now_r, 15.0) },
    ];
    let weights = vec![left.clone(), right.clone()];
    let d = dose::dose(&applied, &goals, &start_lab, &dose::Guards::plain(&weights), &render, dose::Stage::own(&applied)).unwrap();
    // The mask's lift spills a little over the overshot half (its feather):
    // the progress guard lets that half lose its small share and no more,
    // and the mask goal still goes on.
    let first = applied.dosed(&applied.initial()).unwrap();
    let lab0 = look::lab_of_image(&render(&first).unwrap().to_rgb8());
    let at = |gi: usize| dose::progress(&goals[gi].start, &look::measure(&lab0, &goals[gi].weight), &goals[gi].goal);
    let p = |l: &str| d.readings.iter().find(|x| x.label == l).unwrap().progress;
    assert!(p("right") >= at(1) + 0.08, "the mask goal goes on: {} -> {}", at(1), p("right"));
    let last = look::lab_of_image(&render(&d.recipe).unwrap().to_rgb8());
    let left_at = |lab: &[[f32; 3]]| dose::distance(&look::measure(lab, &goals[0].weight), &goals[0].goal);
    assert!(left_at(&last) <= left_at(&lab0) + dose::GOAL_MIN_DISTANCE + 1e-3, "the overshot half ends no more than a visible step farther: {} -> {}", left_at(&lab0), left_at(&last));
}

/// The haze is the edgeless air of the sky's own colour joined to the sky's
/// selection, a band, and it stops at the first line in the photograph; a
/// frame featureless under its sky has none.
///
/// MUTATION: drop the line test from `haze_of` — the haze runs on into the
/// striped land and the last assertion goes red.
#[test]
fn the_haze_is_the_edgeless_air_under_the_skys_selection() {
    let (w, h) = (400u32, 250u32);
    let frame = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| match y {
        0..75 => image::Rgb([150, 170, 200]),
        75..85 => image::Rgb([160, 176, 200]),
        _ => if (x / 3) % 2 == 0 { image::Rgb([60, 50, 40]) } else { image::Rgb([170, 176, 196]) },
    }));
    let sky = image::GrayImage::from_fn(w, h, |_, y| image::Luma([if y < 75 { 255 } else { 0 }]));
    let (haze, span) = super::super::edit_haze::haze_of(&frame, &sky).expect("a band of air");
    assert!(haze.get_pixel(200, 80).0[0] > 200, "the band under the sky is haze");
    assert!((span[1] - 0.30).abs() < 0.02 && (span[3] - 0.34).abs() < 0.02, "{span:?}");
    assert!(haze.get_pixel(200, 170).0[0] < 50, "the striped land is not");
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([150, 170, 200])));
    assert!(super::super::edit_haze::haze_of(&flat, &sky).is_none(), "a featureless frame has no haze");
}

/// A seam is read over the whole contour: a step on one featureless tile of
/// a boundary the photograph otherwise draws is a short stretch, not a seam
/// that holds the whole mask.
///
/// MUTATION: average over the smooth tiles alone — the one tile reads its
/// full 20 and this goes red.
#[test]
fn one_featureless_tile_of_a_long_edge_is_not_a_seam() {
    let (w, h) = (100usize, 60usize);
    let cov: Vec<f32> = (0..w * h).map(|i| if i / w < 30 { 1.0 } else { 0.0 }).collect();
    // A dark line along the boundary everywhere but the first tile.
    let photo: Vec<[f32; 3]> = (0..w * h).map(|i| if (29..31).contains(&(i / w)) && i % w >= 8 { [20.0, 0.0, 0.0] } else { [70.0, 0.0, -5.0] }).collect();
    let darker: Vec<[f32; 3]> = photo.iter().enumerate().map(|(i, p)| if i / w < 30 { [p[0] - 20.0, p[1], p[2]] } else { *p }).collect();
    let seam = dose::seam_step(&darker, &photo, &photo, &cov, w, h);
    assert!(seam < dose::SEAM_MAX, "{seam}");
}

/// A mask whose coverage lies below the haze selects land and is kept out of
/// it; a mask on the sky's side is not.
///
/// MUTATION: return every mask group from `land_groups` — the sky-side
/// gradient is kept out of the haze too and the last assertion goes red.
#[test]
fn land_masks_are_the_ones_below_the_haze() {
    let start = EditRecipe::default();
    let band = |name: &str, zero: f32, full: f32| crate::advisor::edits::MaskEdit {
        op: crate::advisor::edits::MaskOp::Add,
        name: name.into(),
        mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": zero, "full_x": 0.5, "full_y": full})),
        range: None,
        inverted: None,
        set: vec![set("exposure_ev", 0.3)],
        curve: None,
        exclude: None,
    };
    let r = EditReply { look: "x".into(), masks: vec![band("land", 0.3, 0.5), band("sky side", 0.25, 0.0)], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let plate = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 48, image::Rgb([120, 120, 120])));
    let land = super::super::edit_haze::land_groups(&applied, &plate, 0.3).unwrap();
    let name = |g: usize| match &applied.groups[g].kind {
        edit_apply::GroupKind::Mask(n) => n.clone(),
        _ => String::new(),
    };
    assert_eq!(land.iter().map(|&g| name(g)).collect::<Vec<_>>(), vec!["land".to_string()]);
}

/// A mask that subtracts a haze already is land, wherever its centre lies:
/// the haze read on this render replaces the one it was kept out of before
/// (the canyon's adjust changed a glow cut off at the old haze, centred
/// above the new haze's deepest column, and warmed the new haze).
///
/// MUTATION: drop the `kept_out` test in `land_groups` — the sky-side
/// gradient carrying a haze subtraction is left out and this goes red.
#[test]
fn a_mask_kept_out_of_a_haze_before_is_land() {
    let start = EditRecipe::default();
    let r = EditReply {
        look: "x".into(),
        masks: vec![crate::advisor::edits::MaskEdit {
            op: crate::advisor::edits::MaskOp::Add,
            name: "glow".into(),
            mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 0.25, "full_x": 0.5, "full_y": 0.0})),
            range: None,
            inverted: None,
            set: vec![set("exposure_ev", 0.3)],
            curve: None,
            exclude: None,
        }],
        ..Default::default()
    };
    let mut applied = edit_apply::apply(&start, &r).unwrap();
    let plate = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 48, image::Rgb([120, 120, 120])));
    assert!(super::super::edit_haze::land_groups(&applied, &plate, 0.3).unwrap().is_empty());
    let g = (0..applied.groups.len()).find(|&g| applied.groups[g].mask_index().is_some()).unwrap();
    applied.subtract_bitmap(g, "ai-haze-0123456789abcdef.png");
    assert_eq!(super::super::edit_haze::land_groups(&applied, &plate, 0.3).unwrap(), vec![g]);
}

/// A shape of the reply that changes colour is kept off a surface the reply
/// cut and colours another way itself; a shape that colours it the same way
/// (warm light on a warm road), a shape that changes only tones, and a sky
/// cut, are left as they are.
///
/// MUTATION: return no pairs from `keep_shapes_off_cuts` — the verge keeps
/// the road and the first assertion goes red; drop `colours_disagree` from
/// it — the warm light is kept off the road too and it goes red alike.
#[test]
fn a_colouring_shape_is_kept_off_the_surfaces_the_reply_cut() {
    let start = EditRecipe::default();
    let edit = |name: &str, mask: serde_json::Value, set: Vec<SetValue>| crate::advisor::edits::MaskEdit {
        op: crate::advisor::edits::MaskOp::Add,
        name: name.into(),
        mask: Some(mask),
        range: None,
        inverted: None,
        set,
        curve: None,
        exclude: None,
    };
    let ellipse = serde_json::json!({"kind": "radial", "top": 0.6, "left": 0.8, "bottom": 1.0, "right": 1.0, "feather": 0.6, "flipped": false, "angle": 0, "roundness": 0});
    let r = EditReply {
        look: "x".into(),
        masks: vec![
            edit("green verge", ellipse.clone(), vec![set("tint", -18.0)]),
            edit("darker corner", ellipse.clone(), vec![set("exposure_ev", -0.3)]),
            edit("warm light", ellipse, vec![set("temperature", 20.0)]),
            edit("warm road", serde_json::json!({"kind": "ai", "what": "object", "ref_x": 0.45, "ref_y": 0.85, "also": []}), vec![set("temperature", 14.0)]),
            edit("deep sky", serde_json::json!({"kind": "ai", "what": "sky", "ref_x": 0.5, "ref_y": 0.1, "also": []}), vec![set("temperature", -10.0)]),
        ],
        ..Default::default()
    };
    let mut applied = edit_apply::apply(&start, &r).unwrap();
    let pairs = applied.keep_shapes_off_cuts();
    let name = |g: usize| match &applied.groups[g].kind {
        edit_apply::GroupKind::Mask(n) => n.clone(),
        _ => String::new(),
    };
    let named: Vec<(String, String)> = pairs.iter().map(|&(s, c)| (name(s), name(c))).collect();
    assert_eq!(named, vec![("green verge".to_string(), "warm road".to_string())]);
    let recipe = applied.dosed(&applied.initial()).unwrap();
    let verge = recipe.masks.iter().find(|m| m.name == "green verge").unwrap();
    assert_eq!(verge.components.len(), 1, "one subtraction, the road's cut");
    assert_eq!(verge.components[0].mode, crate::recipe::MaskCombine::Subtract);
}

/// The sky seen through an object's soft edge is taken out of its cut: the
/// gaps of a railing over the sky, held in part by the cut and not at all by
/// the sky's own cut, go; the railing's bars, and the panel the cut holds
/// for sure, stay.
///
/// MUTATION: keep every soft pixel in `clear_of_sky` (skip the match) — it
/// returns `None` and the `expect` goes red.
#[test]
fn the_sky_seen_through_an_objects_soft_edge_is_not_the_object() {
    let (w, h) = (1000u32, 200u32);
    let blue = image::Rgb([90, 120, 190]);
    let frame = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| match y {
        0..40 => blue,
        40..48 => if x % 6 == 0 { image::Rgb([60, 40, 35]) } else { blue },
        _ => image::Rgb([150, 60, 55]),
    }));
    let sky = image::GrayImage::from_fn(w, h, |_, y| image::Luma([if y < 40 { 255 } else { 0 }]));
    let cut = image::GrayImage::from_fn(w, h, |_, y| image::Luma([match y {
        0..40 => 0,
        40..48 => 100,
        _ => 255,
    }]));
    let clear = super::super::edit_haze::clear_of_sky(&frame, &sky, &cut).expect("the gaps are the sky's");
    assert!(clear.get_pixel(3, 44).0[0] < 10, "a gap: {}", clear.get_pixel(3, 44).0[0]);
    assert_eq!(clear.get_pixel(6, 44).0[0], 100, "a bar stays");
    assert_eq!(clear.get_pixel(100, 80).0[0], 255, "the panel stays");
}

/// A mask the reply CHANGES takes the engine's tools too, each starting
/// from the mask's own value: one unit of the Temp tool on a glow at 90
/// reads 100, and the glow's own swatch hue stands.
///
/// MUTATION: start a tool from the slider's default in `add_tools` — one
/// unit of Temp reads 10 (a glow pulled cold) and this goes red; keep
/// `takes_tools` to added masks — no tool is added and it goes red alike.
#[test]
fn a_changed_mask_takes_the_tools_from_its_own_values() {
    let start: EditRecipe = serde_json::from_value(serde_json::json!({"masks": [{
        "name": "glow", "mask": {"kind": "linear", "zero_x": 0.5, "zero_y": 0.3, "full_x": 0.5, "full_y": 0.1},
        "temperature": 90.0, "toning_hue": 35.0, "toning_amount": 50.0
    }]}))
    .unwrap();
    let r = EditReply {
        look: "x".into(),
        masks: vec![crate::advisor::edits::MaskEdit {
            op: crate::advisor::edits::MaskOp::Change,
            name: "glow".into(),
            mask: None,
            range: None,
            inverted: None,
            set: vec![set("exposure_ev", 0.2)],
            curve: None,
            exclude: None,
        }],
        ..Default::default()
    };
    let mut applied = edit_apply::apply(&start, &r).unwrap();
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(n) if n == "glow")).unwrap();
    applied.add_tools(g, Some(200.0), "glow");
    let k = applied.knobs().iter().position(|k| k.tool && k.key == "temperature").expect("the Temp tool");
    let mut f = applied.initial();
    assert!((applied.dosed(&f).unwrap().masks[0].temperature - 90.0).abs() < 1e-3, "at 0 the tool leaves the glow as it was");
    f[k] = 1.0;
    let m = applied.dosed(&f).unwrap().masks[0].clone();
    assert!((m.temperature - 100.0).abs() < 1e-3, "{}", m.temperature);
    assert_eq!(m.toning_hue, 35.0, "the glow's own swatch hue stands");
}

/// A mask wider than an area with its own stated look does not govern it:
/// the area keeps its goal on its whole weight, and the mask's goal is read
/// without the area's pixels (a grass gradient over a road the reply stated
/// as grey), its stated change laid on the start measured there.
///
/// MUTATION: return the mask goals unchanged from `areas_govern` — the grass
/// is still read on the road and the second assertion goes red; let every
/// mask govern in `masks_govern` — the road's goal leaves and the first
/// goes red; keep the grass's goal from its whole coverage — its b* change
/// is not the stated one and the last goes red.
#[test]
fn an_area_inside_a_wider_mask_keeps_its_own_look() {
    let n = 100;
    let lab: Vec<[f32; 3]> = (0..n).map(|i| if i < 30 { [50.0, 0.0, 2.0] } else { [50.0, 2.0, 12.0] }).collect();
    let goal = |label: &str, weight: Vec<f32>, b: f32| {
        let start = look::measure(&lab, &weight);
        dose::Goal { left: [false; 11], label: label.into(), source: dose::Source::Stated, group: 0, weight, start, goal: AreaStatement { l: start.l.map(|v| v + 5.0), ab: [[2.0, b]; 3] } }
    };
    let road = goal("subject", (0..n).map(|i| if i < 30 { 1.0 } else { 0.0 }).collect(), 4.0);
    let grass = goal("golden grass", vec![1.0; n], 34.0);
    let change = grass.goal.ab[1][1] - grass.start.ab[1][1];
    let masks = dose::areas_govern(vec![grass], std::slice::from_ref(&road), &lab);
    let kept = dose::masks_govern(vec![road], &masks, &lab);
    let road = kept.iter().find(|g| g.label == "subject").expect("the road keeps its own goal");
    assert_eq!(road.weight[10], 1.0, "on its whole weight");
    assert_eq!(masks[0].weight[10], 0.0, "the grass is read without the road");
    assert_eq!(masks[0].weight[60], 1.0);
    assert!((masks[0].goal.ab[1][1] - masks[0].start.ab[1][1] - change).abs() < 1e-3, "its stated change on the grass's own start");
}

/// A global the reply sets to a value that serializes as its default (the
/// grayscale switch off, a gray mix at 0) doses and holds: the held recipe
/// leaves it out, and it is left out, not written as null.
///
/// MUTATION: insert the held JSON's value as it stands in `dosed_both` — a
/// null lands on `convert_to_grayscale` and the held recipe does not parse.
#[test]
fn a_global_at_its_default_holds() {
    let start = EditRecipe::default();
    let r = EditReply { look: "x".into(), global: vec![set("convert_to_grayscale", 0.0), set("gray_red", 0.0), set("exposure_ev", 0.2)], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let held = applied.dosed(&applied.initial()).expect("the held recipe parses");
    assert!(!held.convert_to_grayscale && held.gray_red == 0.0 && (held.exposure_ev - 0.2).abs() < 1e-6);
}

/// An area whose stated look repeats a mask's is that mask's statement: it
/// leaves the dose, though the mask covers little of it.
///
/// MUTATION: drop the `repeated` filter from `masks_govern` — the subject
/// keeps its goal and this goes red.
#[test]
fn an_area_stating_a_masks_look_again_leaves() {
    let n = 100;
    let lab = vec![[40.0f32, 2.0, 2.0]; n];
    let look = look::measure(&lab, &vec![1.0; n]);
    let warm = AreaStatement { l: look.l, ab: [[9.0, 12.0]; 3] };
    let goal = |label: &str, weight: Vec<f32>| dose::Goal { left: [false; 11], label: label.into(), source: dose::Source::Stated, group: 0, weight, start: look, goal: warm };
    let subject = goal("subject", vec![1.0; n]);
    let brick = goal("warm brick building", (0..n).map(|i| if i < 30 { 1.0 } else { 0.0 }).collect());
    let kept = dose::masks_govern(vec![subject], std::slice::from_ref(&brick), &lab);
    assert!(kept.is_empty(), "{:?}", kept.iter().map(|g| &g.label).collect::<Vec<_>>());
}

/// A mask whose stated look the reply's knob carries PAST in the numbers it
/// asks (a little brighter, the lift much more), and short in one no knob of
/// the reply moves (far bluer), has the knob cut: rising does not bring its
/// asked numbers nearer, so nothing holds it (the floor is read from the
/// measured response each round, not from the look being short as a whole).
///
/// MUTATION: hold a mask's reply knob whenever its look is short as a whole
/// (the side test this replaced) — the exposure stays at x1 and this goes
/// red.
#[test]
fn a_masks_knob_that_carries_its_look_past_is_cut() {
    let (w, h) = (48u32, 32u32);
    let plate = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([120, 120, 120])));
    let start = EditRecipe::default();
    let mask = crate::advisor::edits::MaskEdit {
        op: crate::advisor::edits::MaskOp::Add,
        name: "m".into(),
        mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 1.2, "full_x": 0.5, "full_y": 1.1})),
        range: None,
        inverted: None,
        set: vec![set("exposure_ev", 1.0)],
        curve: None,
        exclude: None,
    };
    let r = EditReply { look: "x".into(), masks: vec![mask], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; (w * h) as usize];
    let now = look::measure(&start_lab, &weight);
    // A look a little brighter (the knob overshoots it) and far bluer (no
    // knob of the reply reaches it): short as a whole.
    let goal = AreaStatement { l: now.l.map(|v| v + 3.0), ab: [[now.ab[0][0], now.ab[0][1] - 40.0]; 3] };
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let goals = vec![dose::Goal { left: [false; 11], label: "m".into(), source: dose::Source::Stated, group: g, weight: weight.clone(), start: now, goal }];
    let guards = dose::Guards::plain(std::slice::from_ref(&weight));
    let d = dose::dose(&applied, &goals, &start_lab, &guards, &render, dose::Stage::own(&applied)).unwrap();
    let k = applied.knobs().iter().position(|k| k.key == "exposure_ev").unwrap();
    assert!(d.factors[k] < 0.9, "the reply's exposure is cut: x{}", d.factors[k]);
}

/// A look stated as a change is laid on the region's measured start: L*
/// within 0..100 and non-decreasing, a* b* added.
///
/// MUTATION: return the change itself from `changed` — the goal reads L* -6
/// and this goes red.
#[test]
fn a_change_is_laid_on_the_measured_start() {
    let lab = vec![[40.0f32, 2.0, 5.0]; 50];
    let start = look::measure(&lab, &[1.0; 50]);
    let d = AreaStatement { l: [-6.0, 0.0, 4.0, 70.0, 8.0], ab: [[2.0, 6.0], [3.0, 10.0], [2.0, 8.0]] };
    let g = super::changed(&start, &d);
    assert!((g.l[0] - (start.l[0] - 6.0)).abs() < 1e-4, "{:?}", g.l);
    assert_eq!(g.l[3], 100.0, "held to 100");
    assert_eq!(g.l[4], 100.0, "and non-decreasing");
    assert!((g.ab[1][1] - (start.ab[1][1] + 10.0)).abs() < 1e-4);
}

/// A stated number its group's own edits move the other way by a visible
/// step is named; one they move less, or the same way, or one the look
/// holds, is not.
///
/// MUTATION: return nothing from `against_own` — the cooler grass is not
/// named and the first assertion goes red; compare against `OWN_MIN` instead
/// of one visible step — the small warming is named and the third goes red.
#[test]
fn a_look_against_its_own_controls_is_named() {
    let lab: Vec<[f32; 3]> = (0..50).map(|i| [20.0 + i as f32, 5.0, 20.0]).collect();
    let start = look::measure(&lab, &[1.0; 50]);
    let cooler = AreaStatement { l: start.l, ab: [[5.0, 16.0]; 3] };
    let warmer = AreaStatement { l: start.l, ab: [[5.0, 28.0]; 3] };
    let warmed = |by: f32| look::AreaLook { ab: start.ab.map(|[a, b]| [a, b + by]), ..start };
    assert_eq!(super::against_own(&start, &cooler, &warmed(3.0)), vec![6, 8, 10]);
    assert!(super::against_own(&start, &warmer, &warmed(3.0)).is_empty());
    assert!(super::against_own(&start, &cooler, &warmed(1.0)).is_empty());
    assert!(super::left_words(&[8]).contains("midtone colour b*"), "{}", super::left_words(&[8]));
}

/// The air joins the sky and its band with no dip between them: a column
/// whose sky fades out above where its band begins is held up between the
/// two (the darkened fog kept a bright line around the snow peaks).
///
/// MUTATION: join the two by a plain per-pixel max in `join_band` — the row
/// between the sky's fade and the band reads about half and this goes red.
#[test]
fn the_air_has_no_dip_between_the_sky_and_its_band() {
    let (w, h) = (8u32, 40u32);
    let sky = image::GrayImage::from_fn(w, h, |_, y| image::Luma([match y {
        0..10 => 255,
        10..20 => (255 - (y - 10) * 25) as u8,
        _ => 0,
    }]));
    let band = image::GrayImage::from_fn(w, h, |_, y| image::Luma([if (16..30).contains(&y) { 255 } else { 0 }]));
    let air = super::super::edit_haze::join_band(&band, &sky);
    assert!((0..30).all(|y| air.get_pixel(3, y).0[0] >= 250), "{:?}", (0..32).map(|y| air.get_pixel(3, y).0[0]).collect::<Vec<_>>());
    assert_eq!(air.get_pixel(3, 35).0[0], 0, "the land under the band stays out");
}

/// Neighbouring columns of the haze end at most a ring width apart: a run
/// of columns that found no edge beside columns that stopped on one is cut
/// back to a slope, not left as a block with a vertical side.
///
/// MUTATION: drop the neighbour limit from `haze_of` — the band's end jumps
/// from 2 rows to the tallest run at the block's side and this goes red.
#[test]
fn the_haze_has_no_step_between_neighbouring_columns() {
    let (w, h) = (400u32, 250u32);
    let frame = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| match y {
        0..75 => image::Rgb([150, 170, 200]),
        // Left: a line right under the sky; right: featureless air.
        77..79 if x < 200 => image::Rgb([40, 40, 40]),
        75..140 => image::Rgb([160, 176, 200]),
        _ => if (x / 3) % 2 == 0 { image::Rgb([60, 50, 40]) } else { image::Rgb([170, 176, 196]) },
    }));
    let sky = image::GrayImage::from_fn(w, h, |_, y| image::Luma([if y < 75 { 255 } else { 0 }]));
    let (haze, _) = super::super::edit_haze::haze_of(&frame, &sky).expect("a band of air");
    let end = |x: u32| (75..h).find(|&y| haze.get_pixel(x, y).0[0] < 128).unwrap_or(h) as i64;
    let worst = (150..260).map(|x| (end(x + 1) - end(x)).abs()).max().unwrap();
    assert!(worst <= 4, "a step of {worst} rows between neighbouring columns");
}

/// The reading is the share of the start-to-goal distance closed: on the way
/// it reads as far as it got; past the look, or off the way, it reads LESS
/// than 100 %; farther than the start it is below 0, and the line says so in
/// words. The bridge's revision of 2026-11-24: midtones half as far again as
/// stated and a drift in the shadows read 96 % on the old projection.
///
/// MUTATION: return the projection on the start-to-goal line from
/// `progress` — the overshoot reads 150 % and the drift 100 %, and the first
/// assertions go red.
#[test]
fn the_reading_is_the_share_of_the_distance_closed() {
    let lab: Vec<[f32; 3]> = (0..50).map(|i| [20.0 + i as f32, 0.0, 0.0]).collect();
    let start = look::measure(&lab, &[1.0; 50]);
    let goal = AreaStatement { l: start.l.map(|v| v + 10.0), ab: start.ab };
    let at = |dl: f32, db: f32| AreaLook { l: start.l.map(|v| v + dl), ab: start.ab.map(|[a, b]| [a, b + db]), ..start };
    let p = |n: &AreaLook| dose::progress(&start, n, &goal);
    assert!((p(&at(5.0, 0.0)) - 0.5).abs() < 1e-3, "half way: {}", p(&at(5.0, 0.0)));
    assert!((p(&at(15.0, 0.0)) - 0.5).abs() < 1e-3, "half as far again reads 50 %: {}", p(&at(15.0, 0.0)));
    assert!(p(&at(10.0, 8.0)) < 0.5, "on the look's L* with a drift in b*: {}", p(&at(10.0, 8.0)));
    assert!(p(&at(-5.0, 0.0)) < 0.0, "farther than the start");
    let away = at(-5.0, 0.0);
    let r = dose::Reading { label: "bridge".into(), source: dose::Source::Stated, progress: p(&away), misses: dose::misses(&start, &away, &goal) };
    assert!(r.line().starts_with("bridge against its stated look: still short: black point 15 L* brighter") && r.line().ends_with("(farther from it than the start)"), "{}", r.line());
    assert_eq!(dose::sides(&start, &at(15.0, 0.0), &goal).0, 0.0, "past, not behind");
}

/// The solve goes on while the miss still falls by a step the readings
/// resolve: a knob that must go from the reply's x1 to past x3 gets there,
/// beyond the four rounds the solve used to stop at.
///
/// MUTATION: end the solve after four rounds again — the trust region
/// ([`dose::TRUST`]) stops the knob at x3.0 and this goes red.
#[test]
fn the_dose_goes_on_while_the_miss_still_falls() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 48, image::Rgb([90, 90, 90]))));
    let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, r)) };
    let start = EditRecipe::default();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; start_lab.len()];
    let now = look::measure(&start_lab, &weight);
    // The mark: what x4 of the reply's Exposure +0.2 does.
    let there = look::measure(&look::lab_of_image(&render(&EditRecipe { exposure_ev: 0.8, ..Default::default() }).unwrap().to_rgb8()), &weight);
    let goal = AreaStatement { l: there.l, ab: there.ab };
    let goals = vec![dose::Goal { left: [false; 11], label: "lift".into(), source: dose::Source::Stated, group: 0, weight: weight.clone(), start: now, goal }];
    let r = EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.2)], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let d = dose::dose(&applied, &goals, &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, dose::Stage::own(&applied)).unwrap();
    assert!(d.factors[0] > 1.0 + 4.0 * dose::TRUST as f32 + 0.1, "the knob stopped at x{}", d.factors[0]);
}

/// The check's hint binds the revision by the controls' rule: a number a
/// part holds that the revision's look moves by `AGAINST_MIN` or more, or
/// one it moves that far the other way, goes back to the start; a smaller
/// change, another area's part and an unbound number stand. A region the
/// hint names with no look stated gets a goal where the edits as answered
/// break the hint: their own result, the bound number held.
///
/// MUTATION: return no binding from `bound_by_hint` — the raised black
/// point stands and the first assertion goes red.
#[test]
fn the_checks_hint_binds_the_revision_by_the_controls_rule() {
    use crate::advisor::{HintPart, HintWay};
    let lab: Vec<[f32; 3]> = (0..50).map(|i| [10.0 + i as f32, 1.0, -2.0]).collect();
    let start = look::measure(&lab, &[1.0; 50]);
    let part = |area: &str, point: usize, way: HintWay| HintPart { area: area.into(), point, way };
    let hint = vec![part("bridge", 0, HintWay::Hold), part("bridge", 2, HintWay::Raise), part("bridge", 5, HintWay::Hold), part("sky", 3, HintWay::Hold)];
    let mut stated = AreaStatement { l: start.l, ab: start.ab };
    stated.l[0] += 5.0; // the black point raised: against the hold
    stated.l[2] -= 1.5; // the midtones lowered a little: under AGAINST_MIN
    stated.l[3] += 6.0; // the highlights: bound only in the sky
    stated.ab[0][1] -= 4.0; // the shadows bluer: against the colour hold
    let mut goal = dose::Goal { left: [false; 11], label: "bridge".into(), source: dose::Source::Stated, group: 0, weight: vec![1.0; 50], start, goal: stated };
    let (why, _) = super::bound_by_hint(&mut goal, &hint, None);
    assert_eq!(goal.goal.l[0], start.l[0], "the black point is held");
    assert_eq!(goal.goal.ab[0][1], start.ab[0][1], "and the shadows' colour");
    assert_eq!((goal.goal.l[2], goal.goal.l[3]), (stated.l[2], stated.l[3]), "a small change and another area's part stand");
    assert_eq!(why.len(), 2, "{why:?}");
    // The edits as answered raise the black point by 3 where the look stated
    // it 1 up: the hint binds it all the same.
    let mut small = dose::Goal { goal: AreaStatement { l: start.l.map(|v| v + 1.0), ab: start.ab }, ..goal.clone() };
    let raised = AreaLook { l: start.l.map(|v| v + 3.0), ..start };
    assert!(super::bound_by_hint(&mut small.clone(), &hint, None).0.is_empty());
    assert_eq!(super::bound_by_hint(&mut small, &hint, Some(&raised)).0.len(), 1);
    assert_eq!(small.goal.l[0], start.l[0]);
    let answered = AreaLook { l: start.l.map(|v| v + 3.0), ..start };
    let held = super::hint_goal("bridge", start, vec![1.0; 50], 0, &answered, &hint).expect("the answered black point breaks the hold");
    assert_eq!((held.goal.l[0], held.goal.l[1]), (start.l[0], answered.l[1]));
    assert!(super::hint_goal("bridge", start, vec![1.0; 50], 0, &start, &hint).is_none(), "nothing broken, nothing bound");
}

/// A lift whose colour shift is a by-product keeps the lift, and the colour
/// tools take the shift back: on a dark blue frame a mask's exposure lift
/// also deepens the blue, by more than a visible step; its stated look asks
/// the lift with the colour held, more than the reply's own knob can give
/// both at once. The tools are free variables of the same solve as the reply's own
/// knob, so the exposure goes back to the lift while they hold the colour.
///
/// MUTATION: free only the tools in the second stage (the reply's knobs held
/// where its own dose cut them) — the exposure stays cut and the first
/// assertion goes red.
#[test]
fn a_by_product_drift_does_not_cut_the_lift_and_the_tools_take_it_back() {
    let (w, h) = (48u32, 32u32);
    // A dark blue ramp (the bands need a spread of L*).
    let plate = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, _| image::Rgb([(10 + x / 2) as u8, (14 + x / 2) as u8, (30 + x) as u8])));
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start = EditRecipe::default();
    let mask = |ev: f32| crate::advisor::edits::MaskEdit {
        op: crate::advisor::edits::MaskOp::Add,
        name: "m".into(),
        mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 1.2, "full_x": 0.5, "full_y": 1.1})),
        range: None,
        inverted: None,
        set: vec![set("exposure_ev", ev)],
        curve: None,
        exclude: None,
    };
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; (w * h) as usize];
    let now = look::measure(&start_lab, &weight);
    let lifted_applied = edit_apply::apply(&start, &EditReply { look: "x".into(), masks: vec![mask(2.0)], ..Default::default() }).unwrap();
    let lifted = look::measure(&look::lab_of_image(&render(&lifted_applied.dosed(&lifted_applied.initial()).unwrap()).unwrap().to_rgb8()), &weight);
    assert!((lifted.ab[1][1] - now.ab[1][1]).abs() >= 2.0 * dose::GOAL_MIN_DISTANCE, "the premise: the lift shifts the blue visibly ({} -> {})", now.ab[1][1], lifted.ab[1][1]);
    let goal = AreaStatement { l: lifted.l, ab: now.ab };
    let mut applied = edit_apply::apply(&start, &EditReply { look: "x".into(), masks: vec![mask(2.0)], ..Default::default() }).unwrap();
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let goals = vec![dose::Goal { left: [false; 11], label: "m".into(), source: dose::Source::Stated, group: g, weight: weight.clone(), start: now, goal }];
    let guards = dose::Guards::plain(std::slice::from_ref(&weight));
    let own = dose::dose(&applied, &goals, &start_lab, &guards, &render, dose::Stage::own(&applied)).unwrap();
    let b_of = |f: &[f32], a: &edit_apply::Applied| look::measure(&look::lab_of_image(&render(&a.dosed(f).unwrap()).unwrap().to_rgb8()), &weight).ab[1][1];
    let b_own = b_of(&own.factors, &applied);
    let before = applied.knobs().to_vec();
    applied.add_tools(g, None, "m");
    let from = applied.carry(&before, &own.factors);
    let stage = dose::Stage { free: vec![true; applied.knobs().len()], from, allowance: None, hinted: Vec::new() };
    let tools = dose::dose(&applied, &goals, &start_lab, &guards, &render, stage).unwrap();
    let k = applied.knobs().iter().position(|k| k.key == "exposure_ev" && !k.tool).unwrap();
    assert!(tools.factors[k] >= 0.9, "the lift is kept: x{} (its own dose x{})", tools.factors[k], own.factors[k]);
    let b_tools = b_of(&tools.factors, &applied);
    assert!((b_tools - now.ab[1][1]).abs() < (b_own - now.ab[1][1]).abs() - 1.0, "the tools take the blue back: {} -> {} (start {})", b_own, b_tools, now.ab[1][1]);
}

/// A stated look that lifts the mids and HOLDS the highlights, on a mask the
/// reply lifts with exposure (which moves both): the engine's tone-region
/// tools hold L95 apart while the reply's exposure carries the mids — the
/// people of 2026-11-24 stopped at 57 % with their exposure cut to x0.79.
///
/// MUTATION: take the tone-region controls out of `MASK_TOOLS` — the mids
/// and L95 can only move together, the solve stops short and the share
/// assertion goes red.
#[test]
fn the_tone_tools_hold_one_part_of_the_scale_while_the_lift_carries_another() {
    let (w, h) = (64u32, 32u32);
    let plate = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, _| {
        let v = (20 + x * 3) as u8;
        image::Rgb([v, v, v])
    }));
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start = EditRecipe::default();
    let mask = crate::advisor::edits::MaskEdit {
        op: crate::advisor::edits::MaskOp::Add,
        name: "people".into(),
        mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 1.2, "full_x": 0.5, "full_y": 1.1})),
        range: None,
        inverted: None,
        set: vec![set("exposure_ev", 0.5)],
        curve: None,
        exclude: None,
    };
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; (w * h) as usize];
    let now = look::measure(&start_lab, &weight);
    let mut applied = edit_apply::apply(&start, &EditReply { look: "x".into(), masks: vec![mask], ..Default::default() }).unwrap();
    let lifted = look::measure(&look::lab_of_image(&render(&applied.dosed(&applied.initial()).unwrap()).unwrap().to_rgb8()), &weight);
    // The mids as the lift takes them, the highlights and the black point
    // held where they start.
    let goal = AreaStatement { l: [now.l[0], lifted.l[1], lifted.l[2], lifted.l[3], now.l[4]], ab: now.ab };
    assert!(lifted.l[4] - now.l[4] >= 4.0, "the premise: the lift raises L95 too ({} -> {})", now.l[4], lifted.l[4]);
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let goals = vec![dose::Goal { left: [false; 11], label: "people".into(), source: dose::Source::Stated, group: g, weight: weight.clone(), start: now, goal }];
    let guards = dose::Guards::plain(std::slice::from_ref(&weight));
    let own = dose::dose(&applied, &goals, &start_lab, &guards, &render, dose::Stage::own(&applied)).unwrap();
    let before = applied.knobs().to_vec();
    applied.add_tools(g, None, "people");
    let from = applied.carry(&before, &own.factors);
    let stage = dose::Stage { free: vec![true; applied.knobs().len()], from, allowance: None, hinted: Vec::new() };
    let joint = dose::dose(&applied, &goals, &start_lab, &guards, &render, stage).unwrap();
    let (p_own, p_joint) = (own.readings[0].progress, joint.readings[0].progress);
    assert!(p_joint >= p_own + 0.3, "the tools separate the scale: {p_own} -> {p_joint}");
    let now_l = look::measure(&look::lab_of_image(&render(&joint.recipe).unwrap().to_rgb8()), &weight).l;
    assert!((now_l[2] - goals[0].goal.l[2]).abs() < 1.0, "the mids reach their lift: {} of {}", now_l[2], goals[0].goal.l[2]);
}

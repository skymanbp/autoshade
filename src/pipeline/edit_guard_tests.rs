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
    let body = super::session::keep_body(path.to_str().unwrap(), (0.5, 0.3)).expect("the pole is dropped");
    let m = image::open(&body).unwrap().to_luma8();
    assert_eq!(m.get_pixel(100, 150).0[0], 0, "the pole's foot is gone");
    assert_eq!(m.get_pixel(60, 50).0[0], 255, "the board stays whole");
    assert_eq!(m.get_pixel(150, 75).0[0], 255, "to its corners");
    let _ = std::fs::remove_dir_all(dir);
}

/// The seam guard reads a mask's edit across its boundary only where the
/// picture has no edge: a darkened half of a flat frame is a seam, the same
/// darkening along a real edge (two different colours meeting) is not.
///
/// MUTATION: count every crossing, smooth or not — the edge case reads the
/// full step and the last assertion goes red.
#[test]
fn a_seam_is_a_step_in_the_edit_where_the_picture_has_no_edge() {
    let (w, h) = (100usize, 60usize);
    let cov: Vec<f32> = (0..w * h).map(|i| if i / w < 30 { 1.0 } else { 0.0 }).collect();
    let flat = vec![[60.0f32, 0.0, -5.0]; w * h];
    let darker: Vec<[f32; 3]> = (0..w * h).map(|i| if i / w < 30 { [40.0, 0.0, -5.0] } else { [60.0, 0.0, -5.0] }).collect();
    let seam = dose::seam_step(&darker, &flat, &cov, w, h);
    assert!(seam > dose::SEAM_MAX, "20 L* darker inside a featureless frame: {seam}");
    let edged: Vec<[f32; 3]> = (0..w * h).map(|i| if i / w < 30 { [80.0, -10.0, -30.0] } else { [40.0, 10.0, 20.0] }).collect();
    let edged_darker: Vec<[f32; 3]> = edged.iter().enumerate().map(|(i, p)| if i / w < 30 { [p[0] - 20.0, p[1], p[2]] } else { *p }).collect();
    assert!(dose::seam_step(&edged_darker, &edged, &cov, w, h) < 1e-6, "a real edge hides the step");
}

fn set(control: &str, value: f32) -> SetValue {
    SetValue { control: control.into(), value }
}

/// Two goals on one region asking +6 and +30 L* of one knob: the least
/// squares point between them would carry the first to several times its
/// way; the overshoot guard holds it at `OVERSHOOT_MAX`.
///
/// MUTATION: drop the overshoot check — the near goal reads past 150 % and
/// this goes red.
#[test]
fn the_dose_never_carries_a_stated_look_past_its_mark() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(64, 48, image::Rgb([90, 90, 90]))));
    let render = |r: &EditRecipe| -> Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, r)) };
    let start = EditRecipe::default();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weight = vec![1.0f32; start_lab.len()];
    let now = look::measure(&start_lab, &weight);
    let lift = |d: f32| AreaStatement { l: now.l.map(|v| (v + d).min(100.0)), ab: now.ab };
    let goal = |label: &str, g: AreaStatement| dose::Goal { label: label.into(), source: dose::Source::Stated, group: 0, weight: weight.clone(), start: now, goal: g };
    let goals = vec![goal("near", lift(6.0)), goal("far", lift(30.0))];
    let r = EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.2)], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let d = dose::dose(&applied, &goals, &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, dose::Stage::own(&applied)).unwrap();
    let near = d.readings.iter().find(|x| x.label == "near").unwrap().progress;
    assert!(near <= dose::OVERSHOOT_MAX + 0.05, "the near look is not overshot: {near}");
    assert!(near > 0.5, "but it is reached: {near}");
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

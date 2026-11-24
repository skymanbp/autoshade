//! The rules of 2026-11-24's round 20: directions are measured, a stated
//! look is read over the region it was stated for, no bound latches, one
//! visible step decides, a hint part goes through the contradiction rule,
//! and the delivered develop carries the comparison's verdict.

use super::super::edit_apply;
use super::*;
use crate::advisor::edits::{MaskEdit, MaskOp, SetValue};

fn set(control: &str, value: f32) -> SetValue {
    SetValue { control: control.into(), value }
}

fn whole_mask(name: &str, set: Vec<SetValue>) -> MaskEdit {
    MaskEdit {
        op: MaskOp::Add,
        name: name.into(),
        mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 1.2, "full_x": 0.5, "full_y": 1.1})),
        range: None,
        inverted: None,
        set,
        curve: None,
        exclude: None,
    }
}

/// The measured change of the edits as answered over the whole frame.
fn moved(plate: &image::DynamicImage, reply: &EditReply) -> (look::AreaLook, look::AreaLook) {
    let render = |rc: &EditRecipe| crate::render::develop_preview(plate, rc);
    let start = EditRecipe::default();
    let applied = edit_apply::apply(&start, reply).unwrap();
    let w = vec![1.0f32; (plate.width() * plate.height()) as usize];
    let a = look::measure(&look::lab_of_image(&render(&start).to_rgb8()), &w);
    let b = look::measure(&look::lab_of_image(&render(&applied.dosed(&applied.initial()).unwrap()).to_rgb8()), &w);
    (a, b)
}

/// The contradiction rule reads the way the edits as answered MOVE a region,
/// measured — not the controls' kinds. A grass warmed by Temp and an orange
/// swatch, with a little green Tint, goes redder: a look stated greener runs
/// against it (the grass of 2026-11-24, whose a* the old reading called
/// "balanced" because the mask held a white balance). A glow lifted by its
/// mask under a frame darkened more is darker, and a look stated darker
/// runs with it.
///
/// MUTATION: zero the a* axis of `measured_push` when the move is mostly b*
/// (the white-balance rule this replaced) — the greener grass is not named
/// and the first assertion goes red; read the mask's own exposure instead of
/// the measured change — the glow is named against its lift and the last
/// assertion goes red.
#[test]
fn the_contradiction_rule_reads_the_measured_change() {
    let grassy = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(48, 32, |x, _| image::Rgb([(90 + x) as u8, (110 + x) as u8, 50])));
    let warm = EditReply {
        look: "x".into(),
        masks: vec![whole_mask("grass", vec![set("temperature", 28.0), set("tint", -4.0), set("toning_hue", 45.0), set("toning_amount", 14.0)])],
        ..Default::default()
    };
    let (start, answered) = moved(&grassy, &warm);
    let push = super::measured_push(&start, &answered);
    assert_eq!(push[1], 1.0, "the premise: the warm edits redden the grass ({} -> {})", start.ab[1][0], answered.ab[1][0]);
    let greener = AreaStatement { l: start.l, ab: start.ab.map(|[a, b]| [a - 3.0, b + 12.0]) };
    assert!(super::runs_against(&start, &greener, push).is_some_and(|(k, _)| k == 1), "a look stated greener runs against them");
    let grey = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(48, 32, |x, _| image::Rgb([(60 + 2 * x) as u8, (60 + 2 * x) as u8, (60 + 2 * x) as u8])));
    let glow = EditReply { look: "x".into(), global: vec![set("exposure_ev", -1.0)], masks: vec![whole_mask("glow", vec![set("exposure_ev", 0.3)])], ..Default::default() };
    let (start, answered) = moved(&grey, &glow);
    let darker = AreaStatement { l: start.l.map(|v| v - 6.0), ab: start.ab };
    assert!(super::runs_against(&start, &darker, super::measured_push(&start, &answered)).is_none(), "the glow is darker, as stated");
}

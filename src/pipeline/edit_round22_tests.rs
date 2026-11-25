//! The rules of round 22 (2026-11-25): the dose adds force and never takes
//! it away. A number the reply's edits carry past its look stands where they
//! put it, and the engine's tools are brought only toward what is still
//! short.

use super::super::dose;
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

/// A dark grey ramp (a lift stays clear of clipping) and a whole-frame
/// weight.
fn dark_ramp() -> (crate::render::Plate, Vec<f32>) {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(64, 32, |x, _| {
        let v = (20 + x) as u8;
        image::Rgb([v, v, v])
    })));
    (plate, vec![1.0f32; 64 * 32])
}

/// Rule 2: a number the look moves and the edits as answered carry past it
/// stands where they carried it; a number they leave short, a number the
/// look holds, and a number that left the look do not. The dose aims at the
/// standing value; the reading still compares with the stated one.
///
/// MUTATION: mark a held number as standing too (drop the `OWN_MIN` test
/// from `dose::stand_past`) — the held midtone b* stands and the second
/// assertion goes red; aim at the stated look in `dose::aim` — the third
/// goes red.
#[test]
fn a_number_the_edits_carry_past_stands_where_they_put_it() {
    let lab: Vec<[f32; 3]> = (0..50).map(|i| [10.0 + i as f32, 0.0, 0.0]).collect();
    let start = look::measure(&lab, &[1.0; 50]);
    // The look: the white point up 4, the midtones up 10, the midtone b*
    // held, the shadow b* bluer by 6 (that number left the look).
    let mut goal = start;
    goal.l[4] += 4.0;
    goal.l[2] += 10.0;
    goal.ab[0][1] -= 6.0;
    let stated = AreaStatement { l: goal.l, ab: goal.ab };
    let mut g = dose::Goal { left: [false; 11], stand: [None; 11], label: "m".into(), source: dose::Source::Stated, group: 0, weight: vec![1.0; 50], start, goal: stated };
    g.left[6] = true;
    // As answered: the white point up 9 (past), the midtones up 5 (short),
    // the midtone b* +1 (held: drift), the shadow b* bluer by 9.
    let mut answered = start;
    answered.l[4] += 9.0;
    answered.l[2] += 5.0;
    answered.ab[1][1] += 1.0;
    answered.ab[0][1] -= 9.0;
    dose::stand_past(&mut g, &answered);
    assert_eq!(g.stand[4], Some(answered.l[4]), "the white point stands where the edits put it");
    assert!(g.stand[2].is_none() && g.stand[8].is_none() && g.stand[6].is_none(), "short, held and left numbers do not stand: {:?}", g.stand);
    assert_eq!(dose::aim(&g).l[4], answered.l[4], "the dose aims at the standing value");
    let r = &dose::readings_of(std::slice::from_ref(&g), &[answered])[0];
    assert!(r.misses.iter().any(|m| m.number == 4 && m.side == dose::Side::Past), "the reading still says past: {}", r.line());
}

/// Rule 2: the engine's tools never undo what the reply's own controls did.
/// A mask's Shadows lift carries its shadows past a look that also asks the
/// midtones further up; with the mask's tools free (the blacks and the
/// contrast among them, which could press the shadows back down), the dose
/// adds force toward the midtones and leaves the shadows at least where the
/// reply put them.
///
/// MUTATION: skip `dose::stand_past` (aim the shadows at their stated
/// value) — a tool presses them back down toward it and the first
/// assertion goes red.
#[test]
fn no_tool_undoes_what_the_replys_controls_did() {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(64, 32, |x, _| {
        let v = (20 + 2 * x) as u8;
        image::Rgb([v, v, v])
    })));
    let weight = vec![1.0f32; 64 * 32];
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start = EditRecipe::default();
    let r = EditReply { look: "x".into(), masks: vec![whole_mask("m", vec![set("shadows", 60.0)])], ..Default::default() };
    let mut applied = edit_apply::apply(&start, &r).unwrap();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let now = look::measure(&start_lab, &weight);
    let answered = look::measure(&look::lab_of_image(&render(&applied.dosed(&applied.initial()).unwrap()).unwrap().to_rgb8()), &weight);
    assert!(answered.l[1] - now.l[1] >= 6.0, "the premise: the lift raises the shadows well ({} -> {})", now.l[1], answered.l[1]);
    // The look: the shadows a third of the way the lift took them, the
    // midtones 5 further than the lift.
    let mut l = answered.l;
    l[1] = now.l[1] + (answered.l[1] - now.l[1]) / 3.0;
    l[0] = now.l[0] + (answered.l[0] - now.l[0]) / 3.0;
    l[2] = answered.l[2] + 5.0;
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let mut goal = dose::Goal { left: [false; 11], stand: [None; 11], label: "m".into(), source: dose::Source::Stated, group: g, weight: weight.clone(), start: now, goal: AreaStatement { l, ab: now.ab } };
    dose::stand_past(&mut goal, &answered);
    applied.add_tools(g, None, "m");
    let stage = dose::Stage { free: vec![true; applied.knobs().len()], from: applied.initial(), allowance: None };
    let d = dose::dose(&applied, std::slice::from_ref(&goal), &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, stage).unwrap();
    let end = look::measure(&look::lab_of_image(&render(&d.recipe).unwrap().to_rgb8()), &weight);
    assert!(end.l[1] >= answered.l[1] - 1.0, "the shadows stay where the reply put them or above: {} (answered {})", end.l[1], answered.l[1]);
    assert!(d.factors.iter().zip(applied.knobs()).all(|(f, k)| k.tool || *f >= 1.0), "no reply knob is cut: {:?}", d.factors);
}

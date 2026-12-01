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

/// Rule 3: a number its group's OWN edits move away from its stated value
/// by a visible step leaves the look — a number stated as held included. A
/// held black point its own edits lift 5 leaves; one they lift 1 stays (a
/// hold still guards against another group's spill, which the own-edits
/// reading leaves out); a number asked up that the edits move up stays; one
/// they move down 3 leaves. A number the check's hint holds is read the same
/// way once bound.
///
/// MUTATION: exempt held numbers again (require the look to move a number
/// by `OWN_MIN` in `against_own`) — the lifted held black point stays and
/// the first assertion goes red.
#[test]
fn a_held_number_its_own_edits_move_leaves_the_look() {
    use crate::advisor::{HintPart, HintWay};
    let lab: Vec<[f32; 3]> = (0..50).map(|i| [10.0 + i as f32, 0.0, 0.0]).collect();
    let start = look::measure(&lab, &[1.0; 50]);
    // The look: black point and shadows held, midtones up 6, white point up 6.
    let mut stated = AreaStatement { l: start.l, ab: start.ab };
    stated.l[2] += 6.0;
    stated.l[4] += 6.0;
    // Its own edits: black point +5, shadows +1, midtones +4, white point -3.
    let mut own = start;
    own.l[0] += 5.0;
    own.l[1] += 1.0;
    own.l[2] += 4.0;
    own.l[4] -= 3.0;
    let left = super::against_own(&start, &stated, &own);
    assert!(left.contains(&0), "the held black point its edits lift a visible step leaves: {left:?}");
    assert!(!left.contains(&1) && !left.contains(&2), "a hold moved under a step, and a number moved with the look, stay: {left:?}");
    assert!(left.contains(&4), "the white point moved against the look leaves: {left:?}");
    // The hint holds the midtones: bound, they are held, and the edits'
    // +4 takes them out of the look.
    let mut g = dose::Goal { left: [false; 11], stand: [None; 11], label: "m".into(), source: dose::Source::Stated, group: 0, weight: vec![1.0; 50], start, goal: stated };
    let (bound, _) = super::bound_by_hint(&mut g, &[HintPart { area: "m".into(), point: 2, way: HintWay::Hold }], Some(&own));
    assert_eq!(bound.len(), 1, "the hint binds the midtones");
    assert!(super::against_own(&start, &g.goal, &own).contains(&2), "the bound hold its own edits move leaves too");
}

/// Rule 4: a technical-damage guard keeps its power to reduce a reply's
/// control, and names it. A mask cut hard across a featureless frame and
/// lifted a stop and a half leaves a seam where the picture has no edge:
/// `dose::hold_haloes` halves its knob below what the reply answered and
/// says so in the held list — the one way a knob ends below x1.
///
/// MUTATION: drop the halving from `dose::hold_haloes` — the knob stays at
/// x1 and the first assertion goes red; halve without naming the guard —
/// the second goes red.
#[test]
fn a_damage_guard_still_holds_a_control_back_and_names_it() {
    let (w, h) = (96u32, 64u32);
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([110, 110, 110]))));
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start = EditRecipe::default();
    let hard = MaskEdit { mask: Some(serde_json::json!({"kind": "linear", "zero_x": 0.5, "zero_y": 0.5, "full_x": 0.5, "full_y": 0.49})), ..whole_mask("top", vec![set("exposure_ev", 1.5)]) };
    let r = EditReply { look: "x".into(), masks: vec![hard], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let edited = applied.dosed(&applied.initial()).unwrap();
    let i = applied.groups[g].mask_index().unwrap();
    let cov = super::coverage_of(&edited.masks[i], i, &plate, &edited);
    assert!(cov.iter().any(|&c| c >= 0.5) && cov.iter().any(|&c| c < 0.5), "the premise: the cut crosses the frame");
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weights = vec![cov.clone()];
    let mut d = dose::dose(&applied, &[], &start_lab, &dose::Guards::plain(&weights), &render, dose::Stage::own(&applied)).unwrap();
    dose::hold_haloes(&applied, &[], &mut d, &[(g, cov)], (w as usize, h as usize), &render).unwrap();
    let k = applied.knobs().iter().position(|k| k.key == "exposure_ev").unwrap();
    assert!(d.factors[k] < 1.0, "the seam guard holds the lift back: x{}", d.factors[k]);
    assert!(d.held.iter().any(|(h, why)| *h == k && why.contains("seam")), "and names it: {:?}", d.held);
}

/// Rule 4, the halo half: a mask's edit that changes the ring just outside
/// it by more than `HALO_RING_DE_MAX` has its knob halved by
/// `dose::hold_haloes`, and the held list names the halo. The render here
/// lights a band 3 to 5 px outside a square mask in step with the mask's
/// exposure: a halo, with nothing changed at the mask's own edge (no seam).
///
/// MUTATION: drop the halo test from `dose::hold_haloes` — the knob stays at
/// x1 and the first assertion goes red; halve without naming the halo — the
/// second goes red.
#[test]
fn a_halo_outside_a_mask_holds_its_control_back_and_is_named() {
    let (w, h) = (100u32, 100u32);
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([110, 110, 110]))));
    // Chebyshev distance from the square 40..60 x 40..60.
    let from_square = |x: u32, y: u32| {
        let dx = 40u32.saturating_sub(x).max(x.saturating_sub(59));
        let dy = 40u32.saturating_sub(y).max(y.saturating_sub(59));
        dx.max(dy)
    };
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> {
        let lift = rc.masks.first().map_or(0.0, |m| m.exposure_ev);
        let mut img = crate::render::develop_preview(&plate, rc).to_rgb8();
        for (x, y, p) in img.enumerate_pixels_mut() {
            if (3..=5).contains(&from_square(x, y)) {
                let v = (f32::from(p[0]) + 40.0 * lift).clamp(0.0, 255.0) as u8;
                *p = image::Rgb([v, v, v]);
            }
        }
        Ok(image::DynamicImage::ImageRgb8(img))
    };
    let start = EditRecipe::default();
    let r = EditReply { look: "x".into(), masks: vec![whole_mask("square", vec![set("exposure_ev", 1.5)])], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let cov: Vec<f32> = (0..w * h).map(|i| if from_square(i % w, i / w) == 0 { 1.0 } else { 0.0 }).collect();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let weights = vec![cov.clone()];
    let mut d = dose::dose(&applied, &[], &start_lab, &dose::Guards::plain(&weights), &render, dose::Stage::own(&applied)).unwrap();
    dose::hold_haloes(&applied, &[], &mut d, &[(g, cov)], (w as usize, h as usize), &render).unwrap();
    let k = applied.knobs().iter().position(|k| k.key == "exposure_ev").unwrap();
    assert!(d.factors[k] < 1.0, "the halo guard holds the lift back: x{}", d.factors[k]);
    assert!(d.held.iter().any(|(h, why)| *h == k && why.contains("halo")), "and names it: {:?}", d.held);
}

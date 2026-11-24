//! The rules of 2026-11-24's round 20: directions are measured, a stated
//! look is read over the region it was stated for, no bound latches, one
//! visible step decides, a hint part goes through the contradiction rule,
//! and the delivered develop carries the comparison's verdict.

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

/// The start and the reply's OWN edits, as answered, over the whole frame
/// (`group`'s knobs at their factors, every other group's at 0).
fn own(plate: &image::DynamicImage, reply: &EditReply, group: fn(&edit_apply::GroupKind) -> bool) -> (look::AreaLook, look::AreaLook) {
    let render = |rc: &EditRecipe| crate::render::develop_preview(plate, rc);
    let start = EditRecipe::default();
    let applied = edit_apply::apply(&start, reply).unwrap();
    let g = applied.groups.iter().position(|x| group(&x.kind)).unwrap();
    let alone: Vec<f32> = applied.initial().iter().zip(applied.knobs()).map(|(f, k)| if k.group == g { *f } else { 0.0 }).collect();
    let w = vec![1.0f32; (plate.width() * plate.height()) as usize];
    let a = look::measure(&look::lab_of_image(&render(&start).to_rgb8()), &w);
    let b = look::measure(&look::lab_of_image(&render(&applied.dosed(&alone).unwrap()).to_rgb8()), &w);
    (a, b)
}

fn is_mask(k: &edit_apply::GroupKind) -> bool {
    matches!(k, edit_apply::GroupKind::Mask(_))
}

/// The contradiction rule is read per NUMBER, on the stating group's OWN
/// edits measured by themselves. A grass warmed by Temp and an orange
/// swatch, with a little green Tint, goes redder: of a look stated greener
/// AND warmer only the three a* numbers leave, and the b* it asks warmer,
/// with the edits, stays (the grass of 2026-11-24 kept b* and L* and lost
/// a*). A number the look holds never leaves, whatever the edits do to it:
/// it is what guards against another group's spill. A glow lifted by its
/// own mask under a frame darkened more is brighter BY ITS OWN EDITS, and a
/// look stated darker runs against them — the frame's darkening is the
/// globals', not the glow's.
///
/// MUTATION: return every number of a goal once one runs against the edits
/// (the whole-goal drop this replaced) — the warm b* leaves and the second
/// assertion goes red; drop the `asked` test from `against_own` — the held
/// L* numbers leave and the third goes red; read the glow on every edit at
/// once — it reads darker and the last goes red.
#[test]
fn a_number_leaves_when_its_groups_own_edits_move_it_the_other_way() {
    let grassy = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(48, 32, |x, _| image::Rgb([(90 + x) as u8, (110 + x) as u8, 50])));
    let warm = EditReply {
        look: "x".into(),
        masks: vec![whole_mask("grass", vec![set("temperature", 28.0), set("tint", -4.0), set("toning_hue", 45.0), set("toning_amount", 14.0)])],
        ..Default::default()
    };
    let (start, moved) = own(&grassy, &warm, is_mask);
    assert!(moved.ab[1][0] - start.ab[1][0] >= dose::GOAL_MIN_DISTANCE, "the premise: the warm edits redden the grass a visible step ({} -> {})", start.ab[1][0], moved.ab[1][0]);
    let greener = AreaStatement { l: start.l, ab: start.ab.map(|[a, b]| [a - 3.0, b + 12.0]) };
    let left = super::against_own(&start, &greener, &moved);
    assert!(left.contains(&7), "the midtone a* stated greener leaves: {left:?}");
    assert!(left.iter().all(|k| [5, 7, 9].contains(k)), "only a* numbers leave; the warmer b* stays: {left:?}");
    assert!(left.iter().all(|&k| k >= 5), "the held L* never leaves: {left:?}");
    let grey = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(48, 32, |x, _| image::Rgb([(60 + 2 * x) as u8, (60 + 2 * x) as u8, (60 + 2 * x) as u8])));
    let glow = EditReply { look: "x".into(), global: vec![set("exposure_ev", -1.0)], masks: vec![whole_mask("glow", vec![set("exposure_ev", 0.3)])], ..Default::default() };
    let (start, moved) = own(&grey, &glow, is_mask);
    let darker = AreaStatement { l: start.l.map(|v| v - 6.0), ab: start.ab };
    assert!(super::against_own(&start, &darker, &moved).contains(&2), "the glow's own lift runs against its darker midtones");
}

/// A number that left the look is read where it was stated: it closes no
/// distance, misses nothing and asks no knob to move — the rest of the goal
/// is read as before (the upper sky of 2026-11-24 kept its darkening when
/// its colour left).
///
/// MUTATION: read the measured number in `dose::readings_of` instead of
/// `dose::seen` — the left b* is read short and the first assertion goes
/// red; set every number in `seen` — the darkening is not read and the last
/// goes red.
#[test]
fn a_left_number_is_neither_read_nor_dosed() {
    let lab = vec![[40.0f32, 0.0, -10.0]; 20];
    let start = look::measure(&lab, &[1.0; 20]);
    let goal = AreaStatement { l: start.l.map(|v| v - 8.0), ab: start.ab.map(|[a, b]| [a, b - 6.0]) };
    let mut g = dose::Goal { left: [false; 11], label: "sky".into(), source: dose::Source::Stated, group: 0, weight: vec![1.0; 20], start, goal };
    g.left[6] = true;
    g.left[8] = true;
    g.left[10] = true;
    let mut now = start;
    now.l = start.l.map(|v| v - 8.0);
    let r = &dose::readings_of(std::slice::from_ref(&g), &[now])[0];
    assert!(r.on_target(), "the darkening reached, the left b* not read: {}", r.line());
    let r = &dose::readings_of(std::slice::from_ref(&g), &[start])[0];
    assert!(r.misses.iter().any(|m| m.number < 5), "the darkening still read short: {}", r.line());
}

/// A grey ramp, the dose's render of it, and a whole-frame weight.
fn ramp() -> (crate::render::Plate, Vec<f32>) {
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(64, 32, |x, _| {
        let v = (30 + x * 3) as u8;
        image::Rgb([v, v, v])
    })));
    (plate, vec![1.0f32; 64 * 32])
}

/// A reply knob is held only while its measured response brings its own
/// goals' ASKED numbers nearer: a lift toward a brighter look holds; the
/// same lift past it does not; a by-product number (the blue a lift
/// deepens, asked unchanged) does not count either way.
///
/// MUTATION: sum the response along every number in `still_asks`, asked or
/// not — the by-product outweighs the lift and the first assertion goes red.
#[test]
fn a_knob_is_held_while_it_moves_its_asked_numbers_nearer() {
    let lab = vec![[40.0f32, 0.0, -10.0]; 20];
    let start = look::measure(&lab, &[1.0; 20]);
    let goal = AreaStatement { l: start.l.map(|v| v + 10.0), ab: start.ab };
    let goals = vec![dose::Goal { left: [false; 11], label: "m".into(), source: dose::Source::Stated, group: 1, weight: vec![1.0; 20], start, goal }];
    let col: Vec<f64> = (0..11).map(|j| if j < 5 { 1.0 } else { -10.0 }).collect();
    let short: Vec<f64> = (0..11).map(|j| if j < 5 { 5.0 } else { 2.0 }).collect();
    let past: Vec<f64> = (0..11).map(|j| if j < 5 { -5.0 } else { 2.0 }).collect();
    assert!(dose::still_asks(&goals, 1, &col, &short), "the lift still brings the brighter look nearer");
    assert!(!dose::still_asks(&goals, 1, &col, &past), "past its look it does not");
    assert!(!dose::still_asks(&goals, 0, &col, &short), "another group's goals are not its own");
}

/// A knob an earlier stage cut is not dragged back to the reply's value by
/// the floor: held while it helps, it is held where it stands, and the
/// solve takes it where the look is (the bridge of 2026-11-24, cut to x0.25,
/// then raised to x1 at the next stage's start and veiled again).
///
/// MUTATION: floor a held knob at the reply's value (x1) instead of
/// `min(x1, where it stands)` — the lift is dragged to x1, past a look that
/// wants about half of it, and this goes red.
#[test]
fn a_cut_knob_is_not_dragged_back_to_the_replys_value() {
    let (plate, weight) = ramp();
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start = EditRecipe::default();
    let r = EditReply { look: "x".into(), masks: vec![whole_mask("m", vec![set("exposure_ev", 1.0)])], ..Default::default() };
    let applied = edit_apply::apply(&start, &r).unwrap();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let now = look::measure(&start_lab, &weight);
    let mut half = applied.initial();
    half[0] = 0.5;
    let there = look::measure(&look::lab_of_image(&render(&applied.dosed(&half).unwrap()).unwrap().to_rgb8()), &weight);
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let goals = vec![dose::Goal { left: [false; 11], label: "m".into(), source: dose::Source::Stated, group: g, weight: weight.clone(), start: now, goal: AreaStatement { l: there.l, ab: there.ab } }];
    let mut from = applied.initial();
    from[0] = 0.3;
    let stage = dose::Stage { free: vec![true; from.len()], from, allowance: None, hinted: Vec::new() };
    let d = dose::dose(&applied, &goals, &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, stage).unwrap();
    assert!(d.factors[0] > 0.35 && d.factors[0] < 0.8, "the lift goes to its look, not back to x1: x{}", d.factors[0]);
}

/// A tool may cross 0 when the measurement says its other side helps: Tint
/// carried in at +1 unit (magenta) on a look that asks greener goes green.
///
/// MUTATION: lock a tool to the side of 0 it stands on (the rule this
/// replaced) — Tint stops at 0, short of the green, and this goes red.
#[test]
fn a_tool_crosses_zero_when_the_measurement_turns() {
    let (plate, weight) = ramp();
    let render = |rc: &EditRecipe| -> anyhow::Result<image::DynamicImage> { Ok(crate::render::develop_preview(&plate, rc)) };
    let start = EditRecipe::default();
    let r = EditReply { look: "x".into(), masks: vec![whole_mask("m", vec![set("exposure_ev", 0.2)])], ..Default::default() };
    let mut applied = edit_apply::apply(&start, &r).unwrap();
    let start_lab = look::lab_of_image(&render(&start).unwrap().to_rgb8());
    let lifted = look::measure(&look::lab_of_image(&render(&applied.dosed(&applied.initial()).unwrap()).unwrap().to_rgb8()), &weight);
    let g = applied.groups.iter().position(|x| matches!(&x.kind, edit_apply::GroupKind::Mask(_))).unwrap();
    let now = look::measure(&start_lab, &weight);
    let goal = AreaStatement { l: lifted.l, ab: now.ab.map(|[a, b]| [a - 6.0, b]) };
    let goals = vec![dose::Goal { left: [false; 11], label: "m".into(), source: dose::Source::Stated, group: g, weight: weight.clone(), start: now, goal }];
    applied.add_tools(g, None, "m");
    let tint = applied.knobs().iter().position(|k| k.tool && k.key == "tint").unwrap();
    let mut from = applied.initial();
    from[tint] = 1.0;
    let stage = dose::Stage { free: vec![true; from.len()], from, allowance: None, hinted: Vec::new() };
    let d = dose::dose(&applied, &goals, &start_lab, &dose::Guards::plain(std::slice::from_ref(&weight)), &render, stage).unwrap();
    assert!(d.factors[tint] < -0.1, "Tint goes green: {}", d.factors[tint]);
}

/// The reading names what is still visibly missing, by side, in L* and
/// a*/b* at the check's own points: short of the look in the way asked,
/// past it, or off it (a number the look leaves alone, moved); a goal with
/// nothing left beyond one visible step is on target, whatever its share.
///
/// MUTATION: call a goal on target by its share (the 80 % mark this
/// replaced) — the small look 1.5 L* short of its +3 reads 50 % and the
/// first assertion goes red; or name a past number as short — the white
/// point reads "brighter" and the last goes red.
#[test]
fn the_reading_names_what_is_short_past_or_off_in_visible_steps() {
    let lab: Vec<[f32; 3]> = (0..50).map(|i| [20.0 + i as f32, 2.0, 10.0]).collect();
    let start = look::measure(&lab, &[1.0; 50]);
    let small = AreaStatement { l: start.l.map(|v| v + 3.0), ab: start.ab };
    let half = look::AreaLook { l: start.l.map(|v| v + 1.5), ..start };
    let r = dose::readings_of(&[dose::Goal { left: [false; 11], label: "clouds".into(), source: dose::Source::Stated, group: 0, weight: vec![1.0; 50], start, goal: small }], &[half]);
    assert!(r[0].on_target() && r[0].progress < 0.6, "within a visible step it is on target: {}", r[0].line());
    let lift = AreaStatement { l: [start.l[0], start.l[1] + 12.0, start.l[2] + 12.0, start.l[3] + 9.0, start.l[4] + 4.0], ab: start.ab };
    let now = look::AreaLook { l: [start.l[0], start.l[1] + 9.0, start.l[2] + 8.0, start.l[3] + 12.0, start.l[4] + 13.0], ab: [start.ab[0], [start.ab[1][0] + 3.0, start.ab[1][1]], start.ab[2]], ..start };
    let m = dose::misses(&start, &now, &lift);
    let side = |k: usize| m.iter().find(|x| x.number == k).map(|x| x.side);
    assert_eq!((side(1), side(2), side(3), side(4), side(7)), (Some(dose::Side::Short), Some(dose::Side::Short), Some(dose::Side::Past), Some(dose::Side::Past), Some(dose::Side::Off)));
    let line = dose::Reading { label: "people".into(), source: dose::Source::Stated, progress: dose::progress(&start, &now, &lift), misses: m }.line();
    assert!(line.contains("still short: shadows 3 L* brighter, midtones 4 L* brighter"), "{line}");
    assert!(line.contains("past it: highlights 3 L* too bright, white point 9 L* too bright") && line.contains("off it: midtone colour 3 a* too magenta"), "{line}");
}

/// A colour HOLD on one band of a region whose stated look moves the colour
/// of its other bands the same way — what the region's colour controls do
/// to every band together — does not bind: the instruction outranks the
/// check's side note, and the conflict is said in words (the brick of
/// 2026-11-24, its warmth cut to hold its highlight colour). A tone hold
/// still binds, as does a colour hold the look does not run through.
///
/// MUTATION: bind every hold as before (drop `colour_hold_conflicts`) — the
/// brick's highlight colour is set back to its start and the first assertion
/// goes red.
#[test]
fn a_colour_hold_the_asked_controls_cannot_keep_does_not_bind() {
    use crate::advisor::{HintPart, HintWay};
    let lab: Vec<[f32; 3]> = (0..50).map(|i| [10.0 + i as f32, 2.0, 0.0]).collect();
    let start = look::measure(&lab, &[1.0; 50]);
    let warm = AreaStatement { l: start.l, ab: [[start.ab[0][0] + 5.0, start.ab[0][1] + 9.0], [start.ab[1][0] + 9.0, start.ab[1][1] + 16.0], [start.ab[2][0] + 7.0, start.ab[2][1] + 13.0]] };
    let answered = look::AreaLook { ab: [[0.0, 0.0], [0.0, 0.0], [start.ab[2][0] + 6.0, start.ab[2][1] + 11.0]], ..start };
    let part = |point: usize, way: HintWay| HintPart { area: "brick".into(), point, way };
    let mut goal = dose::Goal { left: [false; 11], label: "brick".into(), source: dose::Source::Stated, group: 1, weight: vec![1.0; 50], start, goal: warm };
    let (bound, unbound) = super::bound_by_hint(&mut goal, &[part(7, HintWay::Hold), part(4, HintWay::Hold)], Some(&answered));
    assert_eq!(goal.goal.ab[2], warm.ab[2], "the highlight colour stays the look's");
    assert!(unbound.len() == 1 && unbound[0].contains("outside its selection"), "{unbound:?}");
    assert!(bound.is_empty(), "the white point the edits leave alone binds nothing: {bound:?}");
    let raised = look::AreaLook { l: start.l.map(|v| v + 4.0), ..answered };
    let mut toned = dose::Goal { goal: warm, ..goal.clone() };
    let (bound, _) = super::bound_by_hint(&mut toned, &[part(4, HintWay::Hold)], Some(&raised));
    assert_eq!((bound.len(), toned.goal.l[4]), (1, start.l[4]), "a tone hold binds: the tone tools move one point apart");
    let only = AreaStatement { l: start.l, ab: [start.ab[0], start.ab[1], [start.ab[2][0] + 7.0, start.ab[2][1] + 13.0]] };
    let mut alone = dose::Goal { goal: only, ..goal };
    let (bound, unbound) = super::bound_by_hint(&mut alone, &[part(7, HintWay::Hold)], Some(&answered));
    assert!(bound.len() == 1 && unbound.is_empty(), "a hold on the one band the look colours binds: {bound:?} {unbound:?}");
}

//! The response card: known controls on synthetic pictures give the expected
//! signs and sizes, the regions are the request's own, and every tone and
//! colour control is measured or named as not measurable.

use super::*;
use crate::pipeline::dose::GOAL_MIN_DISTANCE;

/// A grey ramp with a blue top half, at the dose's kind of size, and the two
/// halves as regions.
fn picture() -> (crate::render::Plate, Vec<Region>) {
    let (w, h) = (64u32, 48u32);
    let plate = crate::render::Plate::baked(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
        let v = (40 + x * 2) as u8;
        if y < h / 2 { image::Rgb([v / 3, v / 2, v.saturating_add(60)]) } else { image::Rgb([v, v, v]) }
    })));
    let half = |top: bool| (0..w * h).map(|i| if (i / w < h / 2) == top { 1.0 } else { 0.0 }).collect::<Vec<f32>>();
    let regions = vec![
        Region { label: "\"sky\"".into(), weight: half(true), mask: None, area: true },
        Region { label: "\"ground\"".into(), weight: half(false), mask: None, area: true },
    ];
    (plate, regions)
}

fn scratch(tag: &str) -> std::path::PathBuf {
    crate::test_dir(&format!("edit-card-{tag}"))
}

fn lab_of(plate: &crate::render::Plate, r: &EditRecipe) -> Vec<[f32; 3]> {
    look::lab_of_image(&crate::render::develop_preview(plate, r).to_rgb8())
}

fn find<'a>(ms: &'a [Move], control: &str, region: &str) -> &'a Move {
    ms.iter().find(|m| m.control == control && m.region == region).unwrap_or_else(|| panic!("{control} over {region} not measured"))
}

/// One step of a known control moves the numbers the expected way, and by
/// a visible amount where it should: the global exposure lifts every
/// region's midtones; a mask's temperature on the sky warms the sky (b* up)
/// and is measured over the sky alone; a mask's saturation deepens the blue
/// (b* further negative). The step is the dose's own probe unit.
///
/// MUTATION: measure every region against the global render for the local
/// steps (or skip the probe mask) — the sky's temperature move is lost and
/// the b* assertion goes red; change the step from the tool unit — the step
/// assertions go red.
#[test]
fn a_known_control_moves_the_numbers_the_expected_way() {
    let (plate, regions) = picture();
    let start = EditRecipe::default();
    let card = measure(&plate, &start, &lab_of(&plate, &start), &regions, &scratch("known")).unwrap();
    let exposure = find(&card.global, "exposure_ev", "\"ground\"");
    assert_eq!(exposure.step, 0.25, "the dose's probe unit");
    assert!(exposure.by[2] >= GOAL_MIN_DISTANCE, "a quarter stop lifts the ground's midtones visibly: {:?}", exposure.by);
    assert!(find(&card.global, "exposure_ev", "\"sky\"").by[2] > 0.0);
    let warm = find(&card.local, "temperature", "\"sky\"");
    assert_eq!(warm.step, 10.0);
    // One step of a mask's temperature is small (under one visible step
    // here): its sign is what is pinned.
    assert!(warm.by[8] > 0.3 && warm.by[10] > 0.3, "a mask's temperature warms the sky: {:?}", warm.by);
    let deeper = find(&card.local, "saturation", "\"sky\"");
    assert!(deeper.by[8] < 0.0, "more saturation deepens the blue: {:?}", deeper.by);
    assert!(card.local.iter().all(|m| m.region == "\"sky\"" || m.region == "\"ground\""), "a mask control is measured over its own region");
    assert_eq!(card.global.len() + card.local.len(), card_controls(true).len() * 2 + card_controls(false).len() * 2);
    assert_eq!(renders(2), card_controls(true).len() + 2 * card_controls(false).len());
}

/// A control at the end of its band is stepped the other way, as the dose
/// probes it: the step stays legal and carries its sign.
///
/// MUTATION: always step up — the step assertion goes red.
#[test]
fn a_control_at_its_end_is_stepped_down() {
    let (plate, regions) = picture();
    let start = EditRecipe { contrast: 100.0, ..EditRecipe::default() };
    let card = measure(&plate, &start, &lab_of(&plate, &start), &regions, &scratch("end")).unwrap();
    assert_eq!(find(&card.global, "contrast", "\"sky\"").step, -10.0);
}

/// A mask the start already has is measured as its own region, with its
/// own controls stepped from its own values: its temperature warms what it
/// covers.
///
/// MUTATION: step a new probe mask instead of the start's own — the step
/// from the mask's value is lost and the step assertion goes red.
#[test]
fn an_existing_mask_is_stepped_from_its_own_values() {
    let (plate, _) = picture();
    let mask = LocalAdjustment {
        name: "left".into(),
        temperature: 95.0,
        mask: MaskGeometry::Radial { top: 0.0, left: 0.0, bottom: 1.0, right: 0.5, feather: 0.0, roundness: 0.0, flipped: false, angle: 0.0, midpoint: 0.5, mask_version: 2 },
        ..LocalAdjustment::default()
    };
    let start = EditRecipe { masks: vec![mask.clone()], ..EditRecipe::default() };
    let weight = super::super::coverage_of(&mask, 0, &plate, &start);
    assert!(weight.iter().sum::<f32>() > 100.0, "the premise: the mask covers part of the frame");
    let regions = [Region { label: "mask \"left\"".into(), weight, mask: Some(0), area: false }];
    let card = measure(&plate, &start, &lab_of(&plate, &start), &regions, &scratch("mask")).unwrap();
    let warm = find(&card.local, "temperature", "mask \"left\"");
    assert_eq!(warm.step, -10.0, "95 + 10 leaves its band: stepped down from its own value");
    assert!(warm.by[8] < 0.0, "stepped down, it cools: {:?}", warm.by);
}

/// The card's text gives one line per control per region with all eleven
/// numbers in the order "expect" answers them, one decimal, a number that
/// rounds to nothing printed 0; a small move is kept (no visibility cut), a
/// line goes only when all eleven round to 0.0, and it says once how it was
/// measured.
///
/// MUTATION: cut the moves under one visible step again — the tint line goes
/// and its assertion goes red; print a rounded-away number as "-0.0" or
/// "+0.0" — the zero assertions go red; drop the all-zero rule — the
/// "vibrance" assertion goes red.
#[test]
fn the_card_text_gives_all_eleven_numbers_in_order() {
    let by = |v: f32| { let mut b = [0.0f32; 11]; b[2] = v; b[8] = 0.5; b[10] = -0.04; b };
    let card = Card {
        global: vec![
            Move { control: "exposure_ev", step: 0.25, region: "\"sky\"".into(), by: by(3.14) },
            Move { control: "tint", step: 10.0, region: "\"sky\"".into(), by: by(0.4) },
            Move { control: "vibrance", step: 10.0, region: "\"sky\"".into(), by: [0.04; 11] },
        ],
        local: vec![Move { control: "temperature", step: 10.0, region: "\"sky\" = mask \"sky deepen\"".into(), by: by(-2.2) }],
    };
    let t = card_text(&card);
    assert!(t.contains("- exposure_ev +0.25 EV on \"sky\": L [0 0 +3.1 0 0] ab_shadows [0 0] ab_mids [0 +0.5] ab_highlights [0 0]"), "{t}");
    assert!(t.contains("- tint +10 on \"sky\": L [0 0 +0.4 0 0]"), "a small move is kept: {t}");
    assert!(t.contains("- temperature +10 on \"sky\" = mask \"sky deepen\": L [0 0 -2.2 0 0]"), "{t}");
    assert!(!t.contains("-0.0") && !t.contains("+0.0"), "a rounded-away number is 0: {t}");
    assert!(!t.contains("vibrance"), "a line whose eleven all round to 0.0 goes: {t}");
    assert_eq!(t.matches("ONE STEP").count(), 1, "{t}");
}

/// A mask whose coverage reads as an area's in the request shares the area's
/// line, named for both and measured as the mask; a mask over other pixels
/// keeps its own line; the global controls are listed over the areas only.
///
/// MUTATION: never merge — the region count and the shared label assertions
/// go red; list the global controls over every region — the global count
/// assertion goes red.
#[test]
fn a_mask_with_an_areas_coverage_shares_its_line() {
    let (plate, areas) = picture();
    let start = EditRecipe::default();
    let lab = lab_of(&plate, &start);
    let sky = areas[0].weight.clone();
    let left: Vec<f32> = (0..sky.len()).map(|i| if i % 64 < 20 { 1.0 } else { 0.0 }).collect();
    let regions = regions(
        areas.into_iter().map(|r| (r.label, r.weight)).collect(),
        vec![(0, "mask \"sky deepen\"".into(), sky), (1, "mask \"left\"".into(), left)],
        &lab,
    );
    let labels: Vec<(&str, Option<usize>, bool)> = regions.iter().map(|r| (r.label.as_str(), r.mask, r.area)).collect();
    assert_eq!(labels, [("\"sky\" = mask \"sky deepen\"", Some(0), true), ("\"ground\"", None, true), ("mask \"left\"", Some(1), false)]);
    // Measured on two plain areas (the masks' own stepping is the existing-
    // mask test's): the global moves are per area, the mask moves per region.
    let flat: Vec<Region> = regions.iter().map(|r| Region { label: r.label.clone(), weight: r.weight.clone(), mask: None, area: r.area }).collect();
    let card = measure(&plate, &start, &lab, &flat, &scratch("merge")).unwrap();
    assert_eq!(card.global.len(), card_controls(true).len() * 2, "the global controls over the two areas only");
    assert_eq!(card.local.len(), card_controls(false).len() * 3);
    assert!(card.global.iter().all(|m| m.region != "mask \"left\""));
}

/// Every tone and colour control of `control_kind::KINDS` is on the card in
/// some scope or named in [`NOT_MEASURED`] with its reason — none is left
/// out silently; no detail control is measured.
///
/// MUTATION: drop a control from `MASK_TOOLS` without naming it here — this
/// goes red.
#[test]
fn every_tone_and_colour_control_is_measured_or_named() {
    let on: Vec<&str> = card_controls(true).into_iter().chain(card_controls(false)).map(|(k, _)| k).collect();
    for (key, kind) in KINDS {
        let named = NOT_MEASURED.iter().any(|(n, _)| *n == key);
        match kind {
            Kind::Detail => assert!(!on.contains(&key), "{key} is a detail control"),
            _ => assert!(on.contains(&key) != named, "{key}: on the card {} / named {named}", on.contains(&key)),
        }
    }
}

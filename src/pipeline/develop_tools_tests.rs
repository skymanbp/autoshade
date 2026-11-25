//! Where the reply's own controls fall short of a region's goal, the engine
//! brings the right tool (owner via the coordinator, 2026-11-22: changes
//! must LAND): a colour tint inside a mask the reply added, a mask of its
//! own for an area the global controls move together with another — and a
//! develop still short after that is revised once with the measured
//! shortfall, even when the check accepted it.

use super::super::{EditOutcome, EditSession};
use super::*;
use crate::advisor::edits::{EditReply, Expect, MaskEdit, MaskOp, SetValue};
use crate::advisor::look::{AreaLook, AreaName, AreaStatement};

/// A reply laid on the fake frame (sky over ground) from `base`, through
/// the session's own path.
fn laid(reply: EditReply, base: Option<&EditRecipe>) -> EditOutcome {
    let (dir, png) = fixture_png("edit-tools");
    let cfg = stub_cfg("http://127.0.0.1:9");
    let req = GradeRequest { guide: Guide::Direction, ..GradeRequest::default() };
    let t = tools(&dir);
    let session = EditSession::prepare(&png, &cfg, &req, Some("as the reply says"), &[], base, &t).expect("the start");
    let out = session.lay(reply).expect("laid and dosed");
    drop(session);
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
    out
}

/// The fake frame's areas as the session measures them.
fn areas() -> Vec<(AreaName, AreaLook)> {
    let plate = crate::render::Plate::baked(frame_image());
    let start = crate::render::develop_preview(&plate, &EditRecipe::default());
    let sky = image::GrayImage::from_fn(96, 64, |_, y| image::Luma([if y < 32 { 255 } else { 0 }]));
    crate::pipeline::edit::measure_areas(&start, Some(&sky), None).looks
}

fn area(name: AreaName) -> AreaLook {
    areas().into_iter().find(|(n, _)| *n == name).expect("the area is measured").1
}

/// A stage's share of the distance closed for one label (the reading's
/// secondary figure): "ground against ...: ... (41% of the distance closed)"
/// -> 41; "(farther from it than the start)" -> -100, below every share.
fn pct(out: &EditOutcome, stage: &str, label: &str) -> f32 {
    let line = &out.stages.iter().find(|(s, _)| *s == stage).unwrap_or_else(|| panic!("no stage {stage}: {:?}", out.stages)).1;
    let at = line.find(&format!("{label} against ")).unwrap_or_else(|| panic!("{label} not in {line}"));
    let goal = line[at..].split(" | ").next().unwrap();
    if goal.ends_with("(farther from it than the start)") {
        return -100.0;
    }
    let open = goal.rfind('(').unwrap();
    goal[open + 1..].split('%').next().unwrap().parse().unwrap()
}

fn set(control: &str, value: f32) -> SetValue {
    SetValue { control: control.into(), value }
}

/// A mask the reply added asks a near-neutral patch for a strong red but
/// sets only saturation, which cannot give a grey-brown surface a colour it
/// does not have: the engine brings the Color swatch (toning) inside that
/// mask, its hue toward the red the patch lacks, and the patch gets much
/// further than the reply's own control could take it.
///
/// MUTATION: skip `bring_tools` (or give a mask no swatch tool) — no
/// toning, no tools note, and the stage assertion goes red.
#[test]
fn a_colour_the_replys_controls_cannot_give_is_brought_by_the_engines_tint() {
    let ground = area(AreaName::Ground);
    let red = AreaStatement { l: ground.l, ab: [[30.0, 20.0]; 3] };
    let reply = EditReply {
        look: "a red patch".into(),
        masks: vec![MaskEdit {
            op: MaskOp::Add,
            name: "patch".into(),
            mask: Some(json!({"kind": "radial", "top": 0.55, "left": 0.2, "bottom": 0.95, "right": 0.8, "feather": 0.2, "roundness": 0.0, "flipped": false})),
            range: None,
            inverted: None,
            set: vec![set("saturation", 30.0)],
            curve: None,
            exclude: None,
        }],
        expect: vec![Expect { area: "patch".into(), look: red, change: false }],
        ..EditReply::default()
    };
    let out = laid(reply, None);
    let patch = out.recipe.masks.iter().find(|m| m.name == "patch").expect("the patch mask");
    assert!(patch.toning_amount > 0.0, "the engine's tint is on: {patch:?}");
    let hue = patch.toning_hue;
    assert!(!(60.0..=300.0).contains(&hue), "toward red: hue {hue}");
    assert!(out.notes.iter().any(|n| n.key == keys::EDIT_TOOLS), "{}", out.recipe.rationale);
    let (own, tools) = (pct(&out, "its own controls dosed", "patch"), pct(&out, "with the engine's tools", "patch"));
    assert!(tools > own + 20.0, "the tint carries it much further: {own}% -> {tools}%");
}

/// The reply moves the whole frame with one global control while the goals
/// want the sky DARKER and the ground BRIGHTER: no global factor can do both,
/// so the engine adds a mask of its own for the sky and carries the rest
/// there, without moving the ground further from its own look. Every
/// control of the base the reply did not name is untouched; an engine mask
/// that does nothing is never written.
///
/// MUTATION: offer the engine's sky mask no tools (or never add it) — the
/// "AI dose: sky" mask is missing and the progress assertion goes red; add
/// one for the ground too — the mask list assertion goes red; drop the
/// protection of the other goals — the ground assertion may go red; drop
/// `carried` from the session's against-check — the ground, stated brighter
/// under a darkening global its sky moves with, leaves the dose and the
/// ground's reading is missing.
#[test]
fn areas_the_global_controls_move_together_get_a_mask_of_the_engines_own() {
    let (sky, ground) = (area(AreaName::Sky), area(AreaName::Ground));
    let darker = AreaStatement { l: sky.l.map(|v| (v - 20.0).max(0.0)), ab: sky.ab };
    let brighter = AreaStatement { l: ground.l.map(|v| (v + 12.0).min(100.0)), ab: ground.ab };
    let base = EditRecipe { contrast: 7.0, vibrance: 5.0, ..Default::default() };
    let reply = EditReply {
        look: "dark sky, open ground".into(),
        global: vec![set("exposure_ev", -0.3)],
        expect: vec![Expect { area: "sky".into(), look: darker, change: false }, Expect { area: "ground".into(), look: brighter, change: false }],
        ..EditReply::default()
    };
    let out = laid(reply, Some(&base));
    let engine: Vec<&str> = out.recipe.masks.iter().map(|m| m.name.as_str()).filter(|n| n.starts_with("AI dose: ")).collect();
    assert!(!engine.is_empty(), "an area mask of the engine's own: {:?}", out.recipe.masks.iter().map(|m| &m.name).collect::<Vec<_>>());
    assert_eq!(engine, vec!["AI dose: sky"], "the sky alone gets an engine mask: a ground is many surfaces");
    let (own, tools) = (pct(&out, "its own controls dosed", "sky"), pct(&out, "with the engine's tools", "sky"));
    // Read as the share of the distance closed, the darkened sky also
    // counts the blue the darkening drains, which no tool may put back
    // against the reply's own controls (`dose::tool_answers`): the engine's
    // mask is judged on how much further it carries the sky.
    assert!(tools > own + 15.0, "sky: {own}% -> {tools}%");
    let (own, tools) = (pct(&out, "its own controls dosed", "ground"), pct(&out, "with the engine's tools", "ground"));
    assert!(tools >= own - 5.0, "the sky's tools do not buy the sky at the ground's expense: {own}% -> {tools}%");
    assert_eq!((out.recipe.contrast, out.recipe.vibrance), (7.0, 5.0), "the base's other controls");
    let quiet = laid(EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.1)], ..EditReply::default() }, Some(&base));
    assert!(quiet.recipe.masks.is_empty(), "no goal short, no engine mask: {:?}", quiet.recipe.masks);
}

/// A develop the check SENDS BACK while the measurement says a region is
/// still short is revised once, and the revision is told what the region
/// lacks beside the check's own hint; the revision's check decides, and
/// there is no third edit call.
///
/// MUTATION: drop the measured shortfall from the revision's hint — the
/// "Measured after the dose" assertion goes red.
#[test]
fn a_revision_is_told_the_measured_shortfall() {
    let sky = area(AreaName::Sky);
    let impossible = json!([{"area": "sky", "L": [99, 99, 99, 99, 99], "ab_shadows": [90, -90], "ab_mids": [90, -90], "ab_highlights": [90, -90]}]);
    let first = edits(json!([{"control": "exposure_ev", "value": 0.2}]), json!([]), impossible.clone());
    let second = edits(json!([{"control": "exposure_ev", "value": 0.4}]), json!([]), impossible);
    assert!(sky.l[2] < 99.0);
    let r = run(
        vec![first, checked("revise", 60, true, Some("a far more violet sky")), second, super::rechecked("accept", 85, true, true)],
        Ask { guidance: Some("a violet sky"), ..Ask::default() },
    );
    assert_eq!(r.bodies.len(), 4, "edits, check, revised edits, its check");
    let revision = text_of(&r.bodies[2]);
    assert!(revision.contains("REVISION.") && revision.contains("a far more violet sky") && revision.contains("Measured after the dose: sky still needs"), "{revision}");
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_REVISED), "the revision judged better is kept: {}", r.recipe.rationale);
}

/// The detail controls (clarity, texture, dehaze ...) are never dosed: the
/// reply's own value stands at every factor, while a tone control beside it
/// scales.
///
/// MUTATION: take `clarity` off `NOT_DOSED` — it is scaled with the rest and
/// the first assertion goes red.
#[test]
fn a_detail_control_keeps_the_replys_value_at_every_dose() {
    let reply = EditReply { look: "x".into(), global: vec![set("clarity", 15.0), set("dehaze", 10.0), set("contrast", 10.0)], ..EditReply::default() };
    let applied = super::super::super::edit_apply::apply(&EditRecipe::default(), &reply).unwrap();
    for f in [0.25, 1.0, 4.0] {
        let r = applied.dosed(&vec![f; applied.knobs().len()]).unwrap();
        assert_eq!((r.clarity, r.dehaze), (15.0, 10.0), "at {f}");
        assert!((r.contrast - 10.0 * f).abs() < 1e-3, "contrast is dosed: {}", r.contrast);
    }
}

/// A mask may leave an area OUT by that area's own selection: the reply's
/// `exclude: "sky"` becomes a Subtract component cut by the sky segmenter,
/// so a land mask stays off the sky however dark the sky is made.
///
/// MUTATION: ignore `exclude` — the mask has no component and this goes red.
#[test]
fn a_mask_that_excludes_the_sky_carries_a_subtract_component_of_the_sky() {
    let reply = EditReply {
        look: "x".into(),
        masks: vec![MaskEdit {
            op: MaskOp::Add,
            name: "far mesas".into(),
            mask: Some(json!({"kind": "linear", "zero_x": 0.5, "zero_y": 0.3, "full_x": 0.5, "full_y": 0.2})),
            range: None,
            inverted: None,
            set: vec![set("temperature", 30.0)],
            curve: None,
            exclude: Some("sky".into()),
        }],
        ..EditReply::default()
    };
    let out = laid(reply, None);
    let m = out.recipe.masks.iter().find(|m| m.name == "far mesas").expect("the mask");
    assert_eq!(m.components.len(), 1, "{:?}", m.components);
    assert_eq!(m.components[0].mode, crate::recipe::MaskCombine::Subtract);
    assert!(matches!(&m.components[0].geometry, MaskGeometry::AiMask { subtype: 2, .. }), "the sky's own selection: {:?}", m.components[0].geometry);
}

/// A reply that set a mask's Color swatch HUE but no amount left the swatch
/// inert; the engine brings the amount as a tool at the reply's own hue.
///
/// MUTATION: skip the swatch tool when the reply set the hue — no amount
/// knob, and this goes red.
#[test]
fn a_swatch_hue_without_an_amount_gets_the_amount_as_a_tool_at_that_hue() {
    let reply = EditReply {
        look: "x".into(),
        masks: vec![MaskEdit {
            op: MaskOp::Add,
            name: "glow".into(),
            mask: Some(json!({"kind": "linear", "zero_x": 0.5, "zero_y": 0.9, "full_x": 0.5, "full_y": 0.6})),
            range: None,
            inverted: None,
            set: vec![set("toning_hue", 48.0), set("temperature", 20.0)],
            curve: None,
            exclude: None,
        }],
        ..EditReply::default()
    };
    let mut applied = super::super::super::edit_apply::apply(&EditRecipe::default(), &reply).unwrap();
    let g = applied.groups.iter().position(|g| g.kind == super::super::super::edit_apply::GroupKind::Mask("glow".into())).unwrap();
    applied.add_tools(g, Some(200.0), "glow");
    let k = applied.knobs().iter().position(|k| k.tool && k.key == "toning_amount").expect("the amount is a tool");
    let mut f = applied.initial();
    f[k] = 3.0;
    let r = applied.dosed(&f).unwrap();
    let m = r.masks.iter().find(|m| m.name == "glow").unwrap();
    assert_eq!(m.toning_hue, 48.0, "the reply's hue stands");
    assert!((m.toning_amount - 30.0).abs() < 1e-3, "{}", m.toning_amount);
}

/// A departure is from the references' target: without references the
/// rationale never says the edit "departs from the references'".
///
/// MUTATION: write every departure the reply gives — the note appears and
/// this goes red.
#[test]
fn without_references_no_departure_is_written() {
    let ground = area(AreaName::Ground);
    let reply = EditReply {
        look: "x".into(),
        global: vec![set("exposure_ev", 0.2)],
        expect: vec![Expect { area: "ground".into(), look: AreaStatement { l: ground.l.map(|v| (v + 8.0).min(100.0)), ab: ground.ab }, change: false }],
        departures: vec![crate::advisor::edits::Departure { area: "ground".into(), why: "the brief leaves it".into() }],
        ..EditReply::default()
    };
    let out = laid(reply, None);
    assert!(!out.notes.iter().any(|n| n.key == keys::EDIT_DEPARTURE), "{}", out.recipe.rationale);
}

/// A segmenter's hard line across a featureless stretch of the frame is
/// widened (the seam a darkened sky leaves over a hazy horizon), and only
/// there: the softened copy has more partial pixels than the cut, and the
/// cut itself is not touched.
///
/// MUTATION: return the raster unchanged from `soften` — the partial-pixel
/// count does not grow and this goes red.
#[test]
fn a_hard_cut_over_a_featureless_frame_is_softened() {
    let (dir, png) = fixture_png("edit-soften");
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(96, 64, image::Rgb([150, 150, 160])));
    let raster = dir.join("sky-cut.png");
    image::GrayImage::from_fn(192, 128, |_, y| image::Luma([if y < 64 { 255 } else { 0 }])).save(&raster).unwrap();
    let mut t = tools(&dir);
    t.source = Box::new(move |_, _| Ok((crate::render::Plate::baked(flat.clone()), EditRecipe::default())));
    let cfg = stub_cfg("http://127.0.0.1:9");
    let req = GradeRequest::default();
    let session = EditSession::prepare(&png, &cfg, &req, Some("x"), &[], None, &t).expect("the start");
    let soft = session.soften_for_tests(raster.to_str().unwrap(), false).expect("a featureless frame widens the cut");
    let partial = |p: &std::path::Path| image::open(p).unwrap().to_luma8().pixels().filter(|v| v.0[0] > 5 && v.0[0] < 250).count();
    assert!(partial(std::path::Path::new(&soft)) > partial(&raster) + 96, "{} vs {}", partial(std::path::Path::new(&soft)), partial(&raster));
    drop(session);
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
}

/// An adjust's base names its AI mask's raster by bare file name, as the
/// store and `/api/recipe` serve it: the session anchors it to the photo's
/// develop dir, so the start the edit is laid on renders that mask.
///
/// MUTATION: drop `anchored_base` from `EditSession::prepare` — the bare
/// name resolves against the working folder, the mask is inert, and the sky
/// reads as bright as the ground.
#[test]
fn an_adjusts_base_renders_its_ai_masks_from_the_photos_develop_dir() {
    let (dir, png) = fixture_png("edit-anchor");
    let develop = crate::store::develop_dir(&png);
    std::fs::create_dir_all(&develop).unwrap();
    image::GrayImage::from_fn(96, 64, |_, y| image::Luma([if y < 32 { 255 } else { 0 }])).save(develop.join("ai-mask-anchor-test.png")).unwrap();
    let base: EditRecipe = serde_json::from_value(serde_json::json!({"masks": [{
        "name": "dark top",
        "mask": {"kind": "ai_mask", "name": "Object 1", "subtype": 0, "ref_x": 0.5, "ref_y": 0.25, "blend_mode": 0, "value": 1.0,
                 "inverted": false, "mask_version": 1, "provenance": [], "gesture": [], "raster": "ai-mask-anchor-test.png"},
        "exposure_ev": -3.0
    }]}))
    .expect("a base with an AI mask");
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(96, 64, image::Rgb([150, 150, 150])));
    let mut t = tools(&dir);
    t.source = Box::new(move |_, _| Ok((crate::render::Plate::baked(flat.clone()), EditRecipe::default())));
    let cfg = stub_cfg("http://127.0.0.1:9");
    let req = GradeRequest::default();
    let session = EditSession::prepare(&png, &cfg, &req, Some("x"), &[], Some(&base), &t).expect("the start");
    let looks = session.measured_looks();
    let l = |n: AreaName| looks.iter().find(|(a, _)| *a == n).map(|(_, x)| x.l[2]).expect("the area");
    assert!(l(AreaName::Sky) < l(AreaName::Ground) - 10.0, "the base's mask darkens the top: sky {} ground {}", l(AreaName::Sky), l(AreaName::Ground));
    drop(session);
    drop(t);
    let _ = std::fs::remove_dir_all(&develop);
    let _ = std::fs::remove_dir_all(dir);
}

/// A mask the adjust CHANGES gets the feather a new cut gets: its hard cut
/// across a featureless frame is softened before the dose reads it.
///
/// MUTATION: soften only new selections — the changed mask keeps its hard
/// raster and this goes red.
#[test]
fn a_changed_masks_hard_cut_is_feathered_too() {
    let (dir, png) = fixture_png("edit-change-soft");
    let develop = crate::store::develop_dir(&png);
    std::fs::create_dir_all(&develop).unwrap();
    image::GrayImage::from_fn(192, 128, |_, y| image::Luma([if y < 64 { 255 } else { 0 }])).save(develop.join("ai-mask-change-test.png")).unwrap();
    let base: EditRecipe = serde_json::from_value(serde_json::json!({"masks": [{
        "name": "top",
        "mask": {"kind": "ai_mask", "name": "Sky 1", "subtype": 2, "ref_x": 0.5, "ref_y": 0.25, "blend_mode": 0, "value": 1.0,
                 "inverted": false, "mask_version": 1, "provenance": [], "gesture": [], "raster": "ai-mask-change-test.png"},
        "exposure_ev": -0.2
    }]}))
    .expect("a base with a cut");
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(96, 64, image::Rgb([150, 150, 160])));
    let mut t = tools(&dir);
    t.source = Box::new(move |_, _| Ok((crate::render::Plate::baked(flat.clone()), EditRecipe::default())));
    let cfg = stub_cfg("http://127.0.0.1:9");
    let req = GradeRequest::default();
    let session = EditSession::prepare(&png, &cfg, &req, Some("x"), &[], Some(&base), &t).expect("the start");
    let reply = EditReply {
        look: "x".into(),
        masks: vec![MaskEdit { op: MaskOp::Change, name: "top".into(), mask: None, range: None, inverted: None, set: vec![set("exposure_ev", -1.0)], curve: None, exclude: None }],
        ..EditReply::default()
    };
    let out = session.lay(reply).expect("laid");
    let raster = match &out.recipe.masks[0].mask {
        crate::recipe::MaskGeometry::AiMask { raster: Some(r), .. } => r.clone(),
        other => panic!("{other:?}"),
    };
    assert!(raster.contains("-soft"), "{raster}");
    drop(session);
    drop(t);
    let _ = std::fs::remove_dir_all(&develop);
    let _ = std::fs::remove_dir_all(dir);
}

/// The revision continues from the first result: a mask the first round
/// added is in its start, so a change of it is laid in place, and what the
/// revision does not set keeps the first round's value.
///
/// MUTATION: start the continued session from the photograph's own develop
/// (`EditSession::continued` passing no base) — "glow" is not in the start,
/// the change is dropped as "no mask of that name" and this goes red.
#[test]
fn a_revision_may_change_a_mask_the_first_round_added() {
    let (dir, png) = fixture_png("edit-revise-mask");
    let cfg = stub_cfg("http://127.0.0.1:9");
    let req = GradeRequest { guide: Guide::Direction, ..GradeRequest::default() };
    let t = tools(&dir);
    let session = EditSession::prepare(&png, &cfg, &req, Some("x"), &[], None, &t).expect("the start");
    let whole = serde_json::json!({"kind": "radial", "top": 0.1, "left": 0.1, "bottom": 0.9, "right": 0.9, "feather": 0.5, "roundness": 0.0, "flipped": false, "angle": 0.0});
    let first = EditReply {
        look: "x".into(),
        masks: vec![MaskEdit { op: MaskOp::Add, name: "glow".into(), mask: Some(whole), range: None, inverted: None, set: vec![set("exposure_ev", 0.3), set("temperature", 20.0)], curve: None, exclude: None }],
        ..EditReply::default()
    };
    let out1 = session.lay(first).expect("the first round");
    let next = session.continued(&out1.recipe).expect("the revision's start");
    let revision = EditReply {
        look: "x".into(),
        masks: vec![MaskEdit { op: MaskOp::Change, name: "glow".into(), mask: None, range: None, inverted: None, set: vec![set("temperature", 40.0)], curve: None, exclude: None }],
        ..EditReply::default()
    };
    let out = next.lay(revision).expect("the revision");
    let glow = out.recipe.masks.iter().find(|m| m.name == "glow").expect("the first round's mask, in the revision's start");
    assert!(glow.temperature > 20.0 && glow.exposure_ev > 0.0, "its values kept and changed: {} {}", glow.temperature, glow.exposure_ev);
    assert_eq!(out.recipe.masks.iter().filter(|m| m.name == "glow").count(), 1, "changed in place, not added twice");
    drop(next);
    drop(session);
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
}

/// The haze is never feathered: a feather of the frame's width washes out a
/// band about 1 % tall, and the warmth a land mask keeps out of it comes
/// back (the canyon of 2026-11-23). A haze feathered by an older build goes
/// back to its original.
///
/// MUTATION: drop the `ai-haze-` return from `soften` — the haze over the
/// featureless frame is widened like a cut and the first assertion goes red.
#[test]
fn the_haze_is_never_feathered() {
    let (dir, png) = fixture_png("edit-haze-hard");
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(96, 64, image::Rgb([150, 150, 160])));
    let haze = dir.join("ai-haze-0123456789abcdef.png");
    image::GrayImage::from_fn(192, 128, |_, y| image::Luma([if y < 64 { 255 } else { 0 }])).save(&haze).unwrap();
    let legacy = dir.join("ai-haze-0123456789abcdef-soft-00c0ffee.png");
    image::GrayImage::from_pixel(192, 128, image::Luma([128])).save(&legacy).unwrap();
    let mut t = tools(&dir);
    t.source = Box::new(move |_, _| Ok((crate::render::Plate::baked(flat.clone()), EditRecipe::default())));
    let cfg = stub_cfg("http://127.0.0.1:9");
    let req = GradeRequest::default();
    let session = EditSession::prepare(&png, &cfg, &req, Some("x"), &[], None, &t).expect("the start");
    assert_eq!(session.soften_for_tests(haze.to_str().unwrap(), false), None);
    assert_eq!(session.soften_for_tests(legacy.to_str().unwrap(), false).as_deref(), Some(haze.to_str().unwrap()));
    drop(session);
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
}

/// An exclusion's feather only grows it: no pixel it left out is given back
/// (the sky left out of the canyon's warm gradient took the warmth along its
/// bottom edge when feathered both ways), and its edge still widens.
///
/// MUTATION: drop the `max` with the cut for a subtracted raster in
/// `soften` — the cut's full pixels by the edge fall below 255 and the
/// first assertion goes red.
#[test]
fn an_exclusions_feather_only_grows_it() {
    let (dir, png) = fixture_png("edit-soften-exclusion");
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(96, 64, image::Rgb([150, 150, 160])));
    let raster = dir.join("sky-cut.png");
    let cut = image::GrayImage::from_fn(192, 128, |_, y| image::Luma([if y < 64 { 255 } else { 0 }]));
    cut.save(&raster).unwrap();
    let mut t = tools(&dir);
    t.source = Box::new(move |_, _| Ok((crate::render::Plate::baked(flat.clone()), EditRecipe::default())));
    let cfg = stub_cfg("http://127.0.0.1:9");
    let req = GradeRequest::default();
    let session = EditSession::prepare(&png, &cfg, &req, Some("x"), &[], None, &t).expect("the start");
    let soft = session.soften_for_tests(raster.to_str().unwrap(), true).expect("a featureless frame widens the cut");
    let soft = image::open(&soft).unwrap().to_luma8();
    assert!(soft.pixels().zip(cut.pixels()).all(|(s, c)| s.0[0] >= c.0[0]), "an exclusion gave back a pixel it left out");
    let grown = soft.pixels().zip(cut.pixels()).filter(|(s, c)| u16::from(s.0[0]) > u16::from(c.0[0]) + 5).count();
    assert!(grown > 192, "the edge widens on the kept side: {grown}");
    drop(session);
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
}

/// The haze is read on the photograph as it came, not on an adjust's base:
/// a base that warms the band of air under the sky (the canyon's glow) or
/// blues the land to the sky's colour (the road's range) would move what is
/// air. The same photograph and sky give the same haze with such a base.
///
/// MUTATION: read the haze on `frame` in `EditSession::prepare` — the base's
/// warm band is no longer the sky's colour, no haze is found, and the second
/// assertion goes red.
#[test]
fn the_haze_is_read_on_the_photograph_as_it_came() {
    let (dir, png) = fixture_png("edit-haze-as-it-came");
    let develop = crate::store::develop_dir(&png);
    std::fs::create_dir_all(&develop).unwrap();
    let hazes = |d: &std::path::Path| std::fs::read_dir(d).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().starts_with("ai-haze-")).count();
    let air = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| match y {
        0..32 => image::Rgb([150, 170, 200]),
        32..37 => image::Rgb([160, 176, 200]),
        _ => if (x / 2) % 2 == 0 { image::Rgb([60, 50, 40]) } else { image::Rgb([170, 176, 196]) },
    }));
    image::GrayImage::from_fn(96, 64, |_, y| image::Luma([if (32..37).contains(&y) { 255 } else { 0 }])).save(develop.join("ai-mask-band-test.png")).unwrap();
    let base: EditRecipe = serde_json::from_value(serde_json::json!({"masks": [{
        "name": "warm band", "mask": {"kind": "bitmap", "path": "ai-mask-band-test.png"}, "temperature": 100.0, "tint": 60.0
    }]}))
    .expect("a base warming the band");
    let mut t = tools(&dir);
    let plate = air.clone();
    t.source = Box::new(move |_, _| Ok((crate::render::Plate::baked(plate.clone()), EditRecipe::default())));
    let cfg = stub_cfg("http://127.0.0.1:9");
    let req = GradeRequest::default();
    let plain = EditSession::prepare(&png, &cfg, &req, Some("x"), &[], None, &t).expect("the start");
    assert_eq!(hazes(&develop), 1, "the photograph has a band of air under its sky");
    drop(plain);
    for e in std::fs::read_dir(&develop).unwrap().filter_map(|e| e.ok()) {
        if e.file_name().to_string_lossy().starts_with("ai-haze-") {
            std::fs::remove_file(e.path()).unwrap();
        }
    }
    let adjust = EditSession::prepare(&png, &cfg, &req, Some("x"), &[], Some(&base), &t).expect("the adjust's start");
    assert_eq!(hazes(&develop), 1, "the adjust reads the same air");
    drop(adjust);
    drop(t);
    let _ = std::fs::remove_dir_all(&develop);
    let _ = std::fs::remove_dir_all(dir);
}

/// A mask brightened by its own exposure and stated darker runs against its
/// OWN edits, whatever the globals do to it: its L* numbers leave and are
/// named, under a frame darkened more as under one left alone — the
/// globals' darkening is another group's, not the glow's. Its colours, held,
/// stay in the dose, and the goal with them.
///
/// MUTATION: read the glow on every edit at once instead of its own — under
/// the darkened frame it reads darker, nothing leaves and the first
/// rationale assertion goes red; drop a goal with its first left number —
/// its held colours are not read and the stage assertion goes red.
#[test]
fn a_masks_look_is_read_against_its_controls_with_the_globals() {
    let patch = |name: &str, ev: f32| MaskEdit {
        op: MaskOp::Add,
        name: name.into(),
        mask: Some(json!({"kind": "radial", "top": 0.55, "left": 0.2, "bottom": 0.95, "right": 0.8, "feather": 0.2, "roundness": 0.0, "flipped": false})),
        range: None,
        inverted: None,
        set: vec![set("exposure_ev", ev)],
        curve: None,
        exclude: None,
    };
    let darker = AreaStatement { l: [-6.0; 5], ab: [[0.0, 0.0]; 3] };
    let reply = |global: f32| EditReply {
        look: "x".into(),
        global: vec![set("exposure_ev", global)],
        masks: vec![patch("glow", 0.3)],
        expect: vec![Expect { area: "glow".into(), look: darker, change: true }],
        ..EditReply::default()
    };
    for global in [-0.8, 0.0] {
        let out = laid(reply(global), None);
        assert!(out.recipe.rationale.contains("its midtones L*") && out.recipe.rationale.contains("its own edits move them away from it"), "{global}: {}", out.recipe.rationale);
        assert!(out.stages.iter().any(|(_, r)| r.contains("glow against ")), "{global}: {:?}", out.stages);
    }
}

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

/// A stage's percentage for one label: "ground: 41% of the way ..." -> 41.
fn pct(out: &EditOutcome, stage: &str, label: &str) -> f32 {
    let line = &out.stages.iter().find(|(s, _)| *s == stage).unwrap_or_else(|| panic!("no stage {stage}: {:?}", out.stages)).1;
    let at = line.find(&format!("{label}: ")).unwrap_or_else(|| panic!("{label} not in {line}")) + label.len() + 2;
    line[at..].split('%').next().unwrap().parse().unwrap()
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
        }],
        expect: vec![Expect { area: "patch".into(), look: red }],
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
/// so the engine adds a mask of its own for an area and carries the rest
/// there. Every control of the base the reply did not name is untouched; an
/// engine mask that does nothing is never written.
///
/// MUTATION: offer the engine's area masks no tools (or never add them) —
/// the "AI dose:" mask is missing and the progress assertions go red.
#[test]
fn areas_the_global_controls_move_together_get_a_mask_of_the_engines_own() {
    let (sky, ground) = (area(AreaName::Sky), area(AreaName::Ground));
    let darker = AreaStatement { l: sky.l.map(|v| (v - 20.0).max(0.0)), ab: sky.ab };
    let brighter = AreaStatement { l: ground.l.map(|v| (v + 12.0).min(100.0)), ab: ground.ab };
    let base = EditRecipe { contrast: 7.0, vibrance: 5.0, ..Default::default() };
    let reply = EditReply {
        look: "dark sky, open ground".into(),
        global: vec![set("exposure_ev", -0.3)],
        expect: vec![Expect { area: "sky".into(), look: darker }, Expect { area: "ground".into(), look: brighter }],
        ..EditReply::default()
    };
    let out = laid(reply, Some(&base));
    let engine: Vec<&str> = out.recipe.masks.iter().map(|m| m.name.as_str()).filter(|n| n.starts_with("AI dose: ")).collect();
    assert!(!engine.is_empty(), "an area mask of the engine's own: {:?}", out.recipe.masks.iter().map(|m| &m.name).collect::<Vec<_>>());
    for label in ["sky", "ground"] {
        let (own, tools) = (pct(&out, "its own controls dosed", label), pct(&out, "with the engine's tools", label));
        assert!(tools >= 70.0 && tools > own + 15.0, "{label}: {own}% -> {tools}%");
    }
    assert_eq!((out.recipe.contrast, out.recipe.vibrance), (7.0, 5.0), "the base's other controls");
    let quiet = laid(EditReply { look: "x".into(), global: vec![set("exposure_ev", 0.1)], ..EditReply::default() }, Some(&base));
    assert!(quiet.recipe.masks.is_empty(), "no goal short, no engine mask: {:?}", quiet.recipe.masks);
}

/// A develop the check ACCEPTED while the measurement says a region is still
/// short is revised once all the same, and the revision is told what the
/// region lacks; keep-better still decides, and there is no third edit call.
///
/// MUTATION: return on an accept regardless of the shortfall — the stub's
/// third and fourth replies are never asked for and `join_stub` goes red.
#[test]
fn an_accepted_develop_left_short_is_revised_once_with_the_measured_shortfall() {
    let sky = area(AreaName::Sky);
    let impossible = json!([{"area": "sky", "L": [99, 99, 99, 99, 99], "ab_shadows": [90, -90], "ab_mids": [90, -90], "ab_highlights": [90, -90]}]);
    let first = edits(json!([{"control": "exposure_ev", "value": 0.2}]), json!([]), impossible.clone());
    let second = edits(json!([{"control": "exposure_ev", "value": 0.4}]), json!([]), impossible);
    assert!(sky.l[2] < 99.0);
    let r = run(
        vec![first, checked("accept", 80, true, None), second, checked("accept", 85, true, None)],
        Ask { guidance: Some("a violet sky"), ..Ask::default() },
    );
    assert_eq!(r.bodies.len(), 4, "edits, check, revised edits, its check");
    let revision = text_of(&r.bodies[2]);
    assert!(revision.contains("REVISION.") && revision.contains("Measured after the dose: sky still needs"), "{revision}");
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_REVISED), "the better-scored revision is kept: {}", r.recipe.rationale);
}

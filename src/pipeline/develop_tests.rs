//! The AI edit end to end — the edit call, the dose, the instruction check,
//! the revision rounds and the delivery — over canned replies on a
//! loopback stub and fakes for the segmenter, the mask cutter and the
//! renders.

use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use crate::pipeline::advise::tests::{fixture_png, propose_reply, stub_cfg, verdict_reply};
use crate::recipe::MaskGeometry;
use serde_json::{Value, json};

/// One edit reply: its globals, masks and expected looks.
fn edits(global: Value, masks: Value, expect: Value) -> String {
    propose_reply(json!({
        "look": "a warm dusk", "guides": [], "global": global, "curves": [], "masks": masks, "expect": expect, "departures": []
    }))
}

fn exposure(v: f32) -> String {
    edits(json!([{"control": "exposure_ev", "value": v}]), json!([]), json!([]))
}

/// One instruction judgement (a first check: no comparison).
fn checked(decision: &str, carried_out: u32, technical_ok: bool, hint: Option<&str>) -> String {
    judged(decision, carried_out, technical_ok, hint, None)
}

/// A revision's check: `better` is the judge's comparison with the first
/// develop.
pub(crate) fn rechecked(decision: &str, carried_out: u32, technical_ok: bool, better: bool) -> String {
    judged(decision, carried_out, technical_ok, None, Some(better))
}

fn judged(decision: &str, carried_out: u32, technical_ok: bool, hint: Option<&str>, better: Option<bool>) -> String {
    propose_reply(json!({
        "carried_out": carried_out,
        "technical_ok": technical_ok,
        "defects": if technical_ok { Value::Null } else { json!("the highlights are clipped") },
        // The judge lowers its score for a defect it names.
        "score": if technical_ok { carried_out } else { carried_out.saturating_sub(20) },
        "decision": decision,
        "critique": "the clouds are barely orange",
        "hint": hint,
        "hint_points": [],
        "better_than_first": better,
    }))
}

pub(crate) fn frame_image() -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
        if y < 32 { image::Rgb([90 + (x / 3) as u8, 110, 150]) } else { image::Rgb([40 + (x / 4) as u8, 38, 30]) }
    }))
}

/// A reference picture by its path: bright and warm, a middle grey-brown,
/// or dark and cold.
fn reference_picture(path: &std::path::Path) -> image::DynamicImage {
    let p = path.to_string_lossy();
    let base: [u8; 3] = if p.contains("bright") {
        [230, 200, 150]
    } else if p.contains("mid") {
        [130, 120, 105]
    } else {
        [20, 25, 45]
    };
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, _| image::Rgb([base[0], base[1] + (x / 8) as u8, base[2]])))
}

/// Fakes: the frame as the plate under a default calibration, a sky over a
/// ground, no subject, references by path, an `ai` selection cut as a box
/// around its point, renders of the frame.
pub(crate) fn tools(cuts: &std::path::Path) -> EditTools<'_> {
    EditTools {
        source: Box::new(|_, _| Ok((crate::render::Plate::baked(frame_image()), EditRecipe::default()))),
        sky: Box::new(|f| Ok(image::GrayImage::from_fn(f.width(), f.height(), |_, y| image::Luma([if y < f.height() / 2 { 255 } else { 0 }])))),
        subject: Box::new(|_| anyhow::bail!("no subject in these tests")),
        reference: Box::new(|p| {
            let mut j = Vec::new();
            reference_picture(p).write_to(&mut std::io::Cursor::new(&mut j), image::ImageFormat::Jpeg)?;
            Ok(j)
        }),
        masks: Box::new(move |_, recipe| {
            let geometries = recipe.masks.iter_mut().flat_map(|m| std::iter::once(&mut m.mask).chain(m.components.iter_mut().map(|c| &mut c.geometry)));
            for (k, g) in geometries.enumerate() {
                if let MaskGeometry::AiMask { subtype, ref_x, ref_y, raster, .. } = g {
                    let (cx, cy) = ((*ref_x * 96.0) as i32, (*ref_y * 64.0) as i32);
                    // A sky is the frame's top half (the fake segmenter's
                    // sky); anything else a box around its point.
                    let sky = *subtype == 2;
                    let img = image::GrayImage::from_fn(96, 64, |x, y| {
                        let inside = if sky { y < 32 } else { (x as i32 - cx).abs() < 10 && (y as i32 - cy).abs() < 8 };
                        image::Luma([if inside { 255 } else { 0 }])
                    });
                    let p = cuts.join(format!("cut-{k}-{}.png", std::process::id()));
                    img.save(&p).ok()?;
                    *raster = Some(p.display().to_string());
                }
            }
            None
        }),
        render: Box::new(|_, r| Ok(crate::render::develop_preview(&frame_image(), r))),
        dump: None,
    }
}

/// What one run asks.
#[derive(Default)]
struct Ask<'a> {
    style: f32,
    guidance: Option<&'a str>,
    base: Option<&'a EditRecipe>,
    pixels: Option<&'a std::path::Path>,
    no_judge: bool,
    /// The diagnostic dump's folder (`AUTOSHADE_EDIT_DUMP`).
    dump: Option<&'a std::path::Path>,
}

struct Ran {
    recipe: EditRecipe,
    verdict: Verdict,
    notes: Vec<Note>,
    bodies: Vec<String>,
}

fn run(script: Vec<String>, ask: Ask<'_>) -> Ran {
    let (url, seen, handle) = stub_endpoint(script.into_iter().map(|b| (200, "application/json", b)).collect());
    let (dir, png) = fixture_png("edit-run");
    let guide = if ask.guidance.is_some() { Guide::Direction } else { Guide::Library };
    let req = GradeRequest { guide, style: ask.style, ..GradeRequest::default() };
    let mut t = tools(&dir);
    t.dump = ask.dump.map(std::path::Path::to_path_buf);
    let (recipe, verdict, notes) =
        produce_develop_with(&png, ask.pixels, &stub_cfg(&url), false, ask.guidance, ask.base, req, !ask.no_judge, crate::diag::silent(), &t)
            .expect("the canned chain completes");
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
    Ran { recipe, verdict, notes, bodies }
}

fn asks(body: &str, schema: &str) -> bool {
    body.contains(&format!("\"name\":\"{schema}\""))
}

fn text_of(body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap();
    v["input"][0]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

fn images_of(body: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(body).unwrap();
    v["input"][0]["content"].as_array().unwrap().iter().filter(|c| c["type"] == "input_image").map(|c| c["image_url"].as_str().unwrap().to_string()).collect()
}

/// The controls chain, the fallback: propose, verify, judge.
fn controls_script() -> Vec<String> {
    vec![
        propose_reply(json!({ "exposure_ev": 0.3, "rationale": "first" })),
        verdict_reply("accept", None),
        propose_reply(json!({ "score": 90, "decision": "accept", "critique": "seen", "hint": null })),
    ]
}

/// A fresh analysis STARTS from the photograph's initial develop and EDITS
/// its controls: the first request is the edit call over that start (every
/// control at its default), the second the instruction check; the result is
/// the start with the edit on it, nothing else moved. No analysis path calls
/// the reverse fit — not the chain, not the dose.
///
/// MUTATION: start an analysis from anything but the initial develop (or call
/// the reverse fit from the edit path) — the start or the source assertions
/// go red.
#[test]
fn an_analysis_starts_from_the_initial_develop_and_edits_its_controls_without_a_reverse_fit() {
    let r = run(vec![exposure(0.4), checked("accept", 92, true, None)], Ask::default());
    assert_eq!(r.bodies.len(), 2, "the edits and their check");
    assert!(asks(&r.bodies[0], "control_edits") && asks(&r.bodies[1], "instruction_judgement"));
    let t = text_of(&r.bodies[0]);
    assert!(t.contains("developed NEUTRALLY") && t.contains("(every control at its default)"), "{t}");
    assert_eq!(r.recipe.exposure_ev, 0.4, "no stated look: the edit as given");
    assert_eq!(EditRecipe { exposure_ev: 0.0, rationale: String::new(), ..r.recipe.clone() }, EditRecipe::default());
    assert_eq!(r.verdict.decision, Decision::Accept);
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_JUDGE), "{}", r.recipe.rationale);
    for (name, src) in [
        ("develop.rs", include_str!("develop.rs")),
        ("edit.rs", include_str!("edit.rs")),
        ("edit_session.rs", include_str!("edit_session.rs")),
        ("edit_apply.rs", include_str!("edit_apply.rs")),
        ("dose.rs", include_str!("dose.rs")),
    ] {
        for call in ["run_fit(", "fit_recipe", "fit_target(", "fit_zoned::fit", "FitRun"] {
            assert!(!src.contains(call), "{name} calls the reverse fit ({call})");
        }
    }
}

/// An under-done edit is DOSED: the model's exposure falls short of the look
/// it stated for the ground, the engine measures it and raises the edit, and
/// the rationale gives the factor and how far the result went.
///
/// MUTATION: deliver the edit at factor 1 — the exposure assertion goes red.
#[test]
fn an_under_done_edit_is_dosed_toward_its_stated_look() {
    let plate = crate::render::Plate::baked(frame_image());
    let start = crate::render::develop_preview(&plate, &EditRecipe::default());
    let sky = image::GrayImage::from_fn(96, 64, |_, y| image::Luma([if y < 32 { 255 } else { 0 }]));
    let m = super::super::edit::measure_areas(&start, Some(&sky), None);
    let ground = m.looks.iter().find(|(n, _)| *n == crate::advisor::look::AreaName::Ground).unwrap().1;
    let want: Vec<f32> = ground.l.iter().map(|v| v + 14.0).collect();
    let reply = edits(
        json!([{"control": "exposure_ev", "value": 0.15}]),
        json!([]),
        json!([{"area": "ground", "L": want, "ab_shadows": ground.ab[0], "ab_mids": ground.ab[1], "ab_highlights": ground.ab[2]}]),
    );
    let r = run(vec![reply, checked("accept", 90, true, None)], Ask { guidance: Some("brighten the ground"), ..Ask::default() });
    assert!(r.recipe.exposure_ev > 0.25, "raised from 0.15: {}", r.recipe.exposure_ev);
    let dose = r.notes.iter().find(|n| n.key == keys::EDIT_DOSE).expect("the dose is reported");
    assert!(dose.args.iter().any(|(_, v)| v.contains("the global controls: exposure_ev x")), "{:?}", dose.args);
    assert!(r.recipe.rationale.contains("ground against its stated look"), "{}", r.recipe.rationale);
    let check = text_of(&r.bodies[1]);
    assert!(check.contains("MEASURED - the engine's reading") && check.contains("ground against"), "the judge reads the same reading: {check}");
}

/// An ADJUST of a reverse-fitted variant changes ONLY what the edits name:
/// every other control — the framing, the lens, the fit's colour field and
/// zone, the photographer's mask's other settings — is the base's, byte for
/// byte. The model saw the base's controls compact, the fit's work as one
/// line each, and no recipe JSON.
///
/// MUTATION: rebuild the recipe from the edits (or carry the base state by
/// hand) — the byte-equality goes red; send the base as JSON — the no-JSON
/// assertion goes red.
#[test]
fn an_adjust_keeps_every_control_the_edits_do_not_mention_on_a_reverse_fitted_base() {
    let base = super::super::edit::tests::reverse_fitted_base();
    let reply = edits(
        json!([{"control": "contrast", "value": 20}]),
        json!([{"op": "change", "name": "sign", "mask": null, "range": null, "inverted": null, "set": [{"control": "saturation", "value": 55}], "curve": null}]),
        json!([]),
    );
    let request = "more contrast, a stronger sign";
    let r = run(vec![reply, checked("accept", 88, true, None)], Ask { guidance: Some(request), base: Some(&base), ..Ask::default() });
    let t = text_of(&r.bodies[0]);
    assert!(t.contains("AS IT LOOKS NOW") && t.contains(&format!("the photographer's request for this picture: \"{request}\"")), "{t}");
    assert!(t.contains("a colour field a reverse fit made: present, kept as is") && t.contains("1 local zone(s) a reverse fit made"), "{t}");
    assert!(t.contains("mask \"sign\" (radial") && t.contains("- exposure_ev 0.20"), "{t}");
    for json in ["\"colour_field\"", "\"exposure_ev\":", "EditRecipe", "CURRENT EDIT", "grid"] {
        assert!(!t.contains(json), "no recipe data ({json}): {t}");
    }
    let (before, after) = (serde_json::to_value(&base).unwrap(), serde_json::to_value(&r.recipe).unwrap());
    for (k, v) in before.as_object().unwrap() {
        if !["contrast", "masks", "rationale"].contains(&k.as_str()) {
            assert_eq!(&after[k.as_str()], v, "{k} moved");
        }
    }
    assert_eq!(after["masks"][0], before["masks"][0], "the fit's zone is kept as is");
    assert_eq!((r.recipe.contrast, r.recipe.masks[1].saturation), (20.0, 55.0));
    let mut a = after["masks"][1].clone();
    let mut b = before["masks"][1].clone();
    a.as_object_mut().unwrap().remove("saturation");
    b.as_object_mut().unwrap().remove("saturation");
    assert_eq!(a, b, "the sign's selection and other settings are kept");
    let check = text_of(&r.bodies[1]);
    assert!(check.contains("BEFORE the photographer's request") && check.contains(request), "{check}");
}

/// An ADJUST of a two-layer develop edits the layer in focus: no request
/// spells the other layer, every picture sent is the render of both (the same
/// start whichever layer is in focus), and the other layer comes back
/// untouched.
///
/// MUTATION: start the session from a copy without the nested layer (the two
/// forms are shown different pictures, and the layer is gone from the result);
/// print the recipe's JSON in the request (a nested key is in the text).
#[test]
fn an_adjust_of_a_two_layer_develop_keeps_the_other_layer_and_never_spells_it() {
    let masked = |name: &str, v: f32| crate::recipe::LocalAdjustment {
        name: name.into(),
        mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.1, full_x: 0.5, full_y: 0.9 },
        exposure_ev: v,
        ..Default::default()
    };
    let manual_focus = EditRecipe {
        saturation: -60.0,
        masks: vec![masked("mine", 0.3)],
        base_layer: Some(Box::new(EditRecipe { contrast: 12.0, masks: vec![masked("theirs", -0.4)], ..Default::default() })),
        ..Default::default()
    };
    let mut base_focus = manual_focus.clone();
    base_focus.rotate_layers();
    let mut starts = Vec::new();
    for (form, two, own, other) in [("Manual focus", &manual_focus, "mine", "theirs"), ("Base focus", &base_focus, "theirs", "mine")] {
        let ask = Ask { guidance: Some("brighter"), base: Some(two), ..Ask::default() };
        let r = run(vec![exposure(0.4), checked("accept", 90, true, None)], ask);
        for (i, body) in r.bodies.iter().enumerate() {
            assert!(!body.contains("base_layer") && !body.contains("manual_layer"), "{form}: call {i} spells a nested layer");
        }
        let t = text_of(&r.bodies[0]);
        assert!(t.contains(&format!("mask \"{own}\"")) && !t.contains(&format!("mask \"{other}\"")), "{form}: the layer in focus alone: {t}");
        assert_eq!((&r.recipe.base_layer, &r.recipe.manual_layer), (&two.base_layer, &two.manual_layer), "{form}: the other layer is kept as it was");
        assert!(r.recipe.exposure_ev > 0.0, "{form}: the edit is on the layer in focus");
        starts.push(images_of(&r.bodies[0])[0].clone());
    }
    assert_eq!(starts[0], starts[1], "one develop, one picture");
}

/// A clause bound to an object becomes a MASK: "make the sign redder" adds an
/// `ai` object selection under the model's point, cut locally before any
/// render, its edits dosed toward the look stated for it, and nothing global
/// moves.
///
/// MUTATION: lay a mask's adjustments on the globals (or never cut the new
/// selection) — the mask or the raster assertion goes red.
#[test]
fn a_place_bound_clause_becomes_a_mask() {
    let base = EditRecipe { exposure_ev: 0.1, ..Default::default() };
    let reply = edits(
        json!([]),
        json!([{"op": "add", "name": "the sign", "mask": {"kind": "ai", "what": "object", "ref_x": 0.5, "ref_y": 0.75}, "range": null, "inverted": null,
                "set": [{"control": "saturation", "value": 40}, {"control": "temperature", "value": 30}], "curve": null}]),
        json!([{"area": "the sign", "L": [10, 20, 30, 40, 55], "ab_shadows": [25, 15], "ab_mids": [35, 20], "ab_highlights": [25, 15]}]),
    );
    let r = run(vec![reply, checked("accept", 90, true, None)], Ask { guidance: Some("make the sign redder"), base: Some(&base), ..Ask::default() });
    assert_eq!(r.recipe.exposure_ev, 0.1, "nothing global moved");
    let sign = r.recipe.masks.iter().find(|m| m.name == "the sign").expect("the sign is a mask");
    assert!(matches!(&sign.mask, MaskGeometry::AiMask { raster: Some(_), subtype: 0, .. }), "cut as an object: {:?}", sign.mask);
    assert!(sign.saturation > 0.0 && sign.temperature > 0.0);
    assert!(r.recipe.rationale.contains("mask \"the sign\": saturation x"), "the mask's dose is reported: {}", r.recipe.rationale);
}

/// An under-done develop buys up to `EDIT_REVISION_ROUNDS` (3) revisions:
/// each the same edit started from the BEST develop so far (IMAGE 1, its
/// controls the controls now) with that develop's check and reading; each
/// revision's check sees the best so far beside it and decides — kept when
/// it judges the revision the better of the two, whatever the scores. A
/// revision judged no better is thrown away and the next round starts
/// again from the best, told what that attempt changed and why it was no
/// better. The rounds stop when a check accepts, or after the third. The
/// direction rides every call.
///
/// MUTATION: start a later round from the request's own start
/// (`continued(session.start())`) instead of the kept develop — round 3's
/// controls do not read 0.90 and the first run goes red; keep a revision on
/// a higher score — the revision scored 80 but judged no better is kept and
/// the "worse" run goes red; end the loop on a round judged no better
/// (round 24's `break`) — the "again" run makes four calls and goes red;
/// drop the thrown-away attempt from the next request — its assertion goes
/// red; go on after an accept — the stub has no further reply and the call
/// count goes red.
#[test]
fn the_revisions_go_on_from_the_kept_develop_and_stop_on_accept() {
    assert_eq!(EDIT_REVISION_ROUNDS, 3, "the owner's ruling of 2026-11-25");
    assert_eq!(EDIT_MAX_CALLS, 8);
    let words = "golden-hour light: warm orange clouds";
    let hint = "the clouds need far more orange in their highlights";
    let first = || vec![exposure(0.3), checked("revise", 60, true, Some(hint))];
    // Three rounds, each kept, none accepted: the third starts from the
    // second's develop, and no fourth is asked.
    let mut s = first();
    s.extend([exposure(0.6), rechecked("revise", 66, true, true), exposure(0.9), rechecked("revise", 70, true, true), exposure(1.2), rechecked("revise", 74, true, true)]);
    let three = run(s, Ask { guidance: Some(words), ..Ask::default() });
    assert_eq!(three.bodies.len(), 8, "edits, check, and three revisions with their checks — and no more");
    assert_eq!(three.recipe.exposure_ev, 1.2, "the best so far is delivered");
    assert_eq!(three.notes.iter().filter(|n| n.key == keys::EDIT_REVISED).count(), 3, "{}", three.recipe.rationale);
    // A fourth round would find the stub's script used up and fail: no round
    // past the third is tried, so none fails.
    assert!(!three.notes.iter().any(|n| n.key == keys::EDIT_REVISION_FAILED), "no fourth round is tried: {}", three.recipe.rationale);
    for (i, b) in three.bodies.iter().enumerate() {
        assert!(text_of(b).contains(words), "call {i} carries the direction");
    }
    let r1 = text_of(&three.bodies[2]);
    assert!(r1.contains("REVISION.") && r1.contains(hint) && r1.contains("exposure_ev 0.30"), "{r1}");
    assert!(r1.contains("AS YOUR EDITS LEFT IT"), "{r1}");
    assert_eq!(images_of(&three.bodies[2]).len(), 1, "IMAGE 1 is the best develop so far");
    assert!(text_of(&three.bodies[4]).contains("exposure_ev 0.60"), "round 2 starts from round 1's kept develop");
    let r3 = text_of(&three.bodies[6]);
    assert!(r3.contains("exposure_ev 0.90") && !r3.contains("exposure_ev 0.30"), "round 3 starts from round 2's kept develop: {r3}");
    assert_eq!(images_of(&three.bodies[7]).len(), 3, "a revision's check: the start, the revision, the best so far");
    assert!(text_of(&three.bodies[7]).contains("IMAGE 3 is the develop IMAGE 2 revises"));
    assert_eq!(three.verdict.decision, Decision::Revise, "the last check that saw the best did not accept it");
    // A round judged no better is thrown away and does not end the loop:
    // round 3 starts again from round 1's kept develop, told what round 2
    // changed and why it was no better.
    let mut s = first();
    s.extend([exposure(0.6), rechecked("revise", 66, true, true), exposure(0.9), rechecked("revise", 80, true, false), exposure(0.7), rechecked("accept", 82, true, true)]);
    let again = run(s, Ask { guidance: Some(words), ..Ask::default() });
    assert_eq!(again.bodies.len(), 8, "a round judged no better does not end the loop");
    assert_eq!(again.recipe.exposure_ev, 0.7, "round 3, judged better than the best, is delivered");
    assert!(!text_of(&again.bodies[4]).contains("judged no better"), "round 2 follows a kept round");
    let r3 = text_of(&again.bodies[6]);
    assert!(r3.contains("exposure_ev 0.60"), "round 3 starts again from the best: {r3}");
    assert!(r3.contains("That attempt changed: the globals exposure_ev 0.9. Why it was no better: \"the clouds are barely orange\""), "{r3}");
    assert!(again.notes.iter().any(|n| n.key == keys::EDIT_REVISION_NOT_KEPT), "{}", again.recipe.rationale);
    let mut s = first();
    s.extend([exposure(0.6), rechecked("revise", 80, true, false), exposure(0.5), rechecked("revise", 81, true, false), exposure(0.4), rechecked("revise", 82, true, false)]);
    let worse = run(s, Ask { guidance: Some(words), ..Ask::default() });
    assert_eq!(worse.bodies.len(), 8, "every round is used");
    assert_eq!(worse.recipe.exposure_ev, 0.3, "scored higher, judged no better each time: the first develop is delivered");
    assert_eq!(worse.notes.iter().filter(|n| n.key == keys::EDIT_REVISION_NOT_KEPT).count(), 3, "{}", worse.recipe.rationale);
    // An accept ends the loop.
    let mut s = first();
    s.extend([exposure(0.6), rechecked("accept", 85, true, true)]);
    let accepted = run(s, Ask { guidance: Some(words), ..Ask::default() });
    assert_eq!(accepted.bodies.len(), 4, "an accepted revision is the last");
    assert_eq!((accepted.recipe.exposure_ev, accepted.verdict.decision), (0.6, Decision::Accept));
}

/// The masks' footprints ride a request whose start has masks: the
/// revision (its start the first develop, with the mask the first round
/// added) carries them as its last image, the panel named in the text; an
/// adjust whose develop has a mask carries them on its first request; the
/// neutral start, with none, carries no such image.
///
/// MUTATION: drop the footprints frame from `edit_request` — the revision
/// and the adjust have one image each and this goes red.
#[test]
fn the_masks_footprints_ride_a_request_whose_start_has_masks() {
    let glow = || {
        edits(
            json!([]),
            json!([{"op": "add", "name": "glow", "mask": {"kind": "radial", "top": 0.1, "left": 0.1, "bottom": 0.6, "right": 0.6, "feather": 0.5, "roundness": 0.0, "flipped": false, "angle": 0.0},
                    "range": null, "inverted": null, "set": [{"control": "exposure_ev", "value": 0.4}], "curve": null}]),
            json!([]),
        )
    };
    let r = run(vec![glow(), checked("revise", 60, true, Some("more")), exposure(0.2), rechecked("accept", 80, true, true)], Ask::default());
    assert_eq!(images_of(&r.bodies[0]).len(), 1, "the neutral start has no mask");
    assert!(!text_of(&r.bodies[0]).contains("MASK FOOTPRINTS"));
    let rev = text_of(&r.bodies[2]);
    assert!(rev.contains("MASK FOOTPRINTS - IMAGE 2: one numbered panel per mask above (1 \"glow\")"), "{rev}");
    assert!(rev.contains("is repaired by changing or replacing that mask's selection"), "{rev}");
    assert_eq!(images_of(&r.bodies[2]).len(), 2, "IMAGE 1 and the footprints");
    let base = r.recipe.clone();
    let a = run(vec![exposure(0.1), checked("accept", 90, true, None)], Ask { guidance: Some("a touch brighter"), base: Some(&base), ..Ask::default() });
    assert_eq!(images_of(&a.bodies[0]).len(), 2, "an adjust from a develop with a mask sees its footprint");
    assert!(text_of(&a.bodies[0]).contains("(1 \"glow\")"));
}

/// The delivered develop carries the verdict of the check that saw both
/// develops: one that accepts the revision but judges it no better than the
/// first delivers the first as ACCEPTED — the second look found the two
/// alike and the revision acceptable.
///
/// MUTATION: deliver the first with the first check's verdict whatever the
/// comparison said — the verdict reads Revise and this goes red.
#[test]
fn an_accepted_revision_no_better_than_the_first_delivers_the_first_accepted() {
    let r = run(vec![exposure(0.3), checked("revise", 60, true, Some("brighter")), exposure(0.6), rechecked("accept", 76, true, false)], Ask::default());
    assert_eq!(r.recipe.exposure_ev, 0.3, "the first develop is delivered");
    assert_eq!(r.verdict.decision, Decision::Accept, "as accepted");
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_REVISION_NOT_KEPT), "{}", r.recipe.rationale);
}

/// An ACCEPTED develop is delivered as it is, even when the dose left a
/// goal visibly short: the check is the one authority for the verdict, and
/// no revision round follows (one forced on an accept replaced an 86 with an
/// 84 the check had sent back).
///
/// MUTATION: send an accepted develop that is still short to the revision
/// round — a third call is made (the script has none; the round fails and
/// says so) and the call-count assertion goes red.
#[test]
fn an_accepted_develop_gets_no_revision_round() {
    let plate = crate::render::Plate::baked(frame_image());
    let start = crate::render::develop_preview(&plate, &EditRecipe::default());
    let sky = image::GrayImage::from_fn(96, 64, |_, y| image::Luma([if y < 32 { 255 } else { 0 }]));
    let m = super::super::edit::measure_areas(&start, Some(&sky), None);
    let ground = m.looks.iter().find(|(n, _)| *n == crate::advisor::look::AreaName::Ground).unwrap().1;
    // Far more than four times the reply's exposure can give: left short.
    let want: Vec<f32> = ground.l.iter().map(|v| (v + 60.0).min(99.0)).collect();
    let reply = edits(
        json!([{"control": "exposure_ev", "value": 0.02}]),
        json!([]),
        json!([{"area": "ground", "L": want, "ab_shadows": ground.ab[0], "ab_mids": ground.ab[1], "ab_highlights": ground.ab[2]}]),
    );
    let r = run(vec![reply, checked("accept", 90, true, None)], Ask { guidance: Some("brighten the ground"), ..Ask::default() });
    assert!(r.recipe.rationale.contains("still short"), "the premise: the dose left the ground short: {}", r.recipe.rationale);
    assert_eq!(r.bodies.len(), 2, "the edits and their check, nothing more");
    assert_eq!(r.verdict.decision, Decision::Accept);
    assert!(!r.notes.iter().any(|n| [keys::EDIT_REVISED, keys::EDIT_REVISION_FAILED, keys::EDIT_REVISION_NOT_KEPT].contains(&n.key)), "{}", r.recipe.rationale);
}

/// The dump keeps BOTH checks beside their rounds: the first's verdict and
/// its hint in words and in parts, the revision's verdict with its
/// comparison — so a kept or lost revision can be audited afterwards.
///
/// MUTATION: skip `save_check` for the first check — round 1's file is
/// missing and the first assertion goes red.
#[test]
fn the_dump_keeps_both_checks_and_their_hints() {
    let (dir, _) = fixture_png("edit-dump");
    let dump = dir.join("dump");
    let first = propose_reply(json!({
        "carried_out": 40, "technical_ok": true, "defects": null, "score": 40, "decision": "revise", "critique": "milky",
        "hint": "keep the blacks black", "hint_points": [{"area": "sky", "point": "black point", "way": "hold"}], "better_than_first": null
    }));
    let _ = run(vec![exposure(0.3), first, exposure(0.5), rechecked("revise", 55, true, false)], Ask { dump: Some(&dump), ..Ask::default() });
    let read = |n: u32| -> Value { serde_json::from_str(&std::fs::read_to_string(dump.join(format!("round-{n}/edit-check.json"))).expect("the check is in the dump")).unwrap() };
    let (one, two) = (read(1), read(2));
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(one["hint"], "keep the blacks black");
    assert_eq!(one["hint_points"][0]["point"], "black point");
    assert_eq!((one["better_than_first"].clone(), two["better_than_first"].clone()), (Value::Null, json!(false)));
}

/// A develop the check calls Revise is still DELIVERED (Revise still saves):
/// `lands_whatever_the_verdict` says so to every saver; a controls answer
/// keeps the old rule.
///
/// MUTATION: make `lands_whatever_the_verdict` look for a note the edit path
/// does not write — the first assertion goes red.
#[test]
fn a_revise_verdict_still_delivers_the_ai_edit() {
    let r = run(vec![exposure(0.3), checked("revise", 55, false, Some("go further")), exposure(0.4), rechecked("revise", 50, false, false)], Ask::default());
    assert_eq!(r.verdict.decision, Decision::Revise);
    assert!(lands_whatever_the_verdict(&r.notes), "{}", r.recipe.rationale);
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_DEFECT), "{}", r.recipe.rationale);
    let (dir, generated) = fixture_png("edit-generated");
    let c = run(controls_script(), Ask { pixels: Some(&generated), ..Ask::default() });
    let _ = std::fs::remove_dir_all(dir);
    assert!(!lands_whatever_the_verdict(&c.notes), "a controls answer saves on Accept only");
}

/// Without the check the edit is delivered unchecked, said so, after ONE call.
///
/// MUTATION: make a check call anyway — the stub has no reply and this goes red.
#[test]
fn without_the_check_the_ai_edit_is_delivered_unchecked() {
    let r = run(vec![exposure(0.5)], Ask { no_judge: true, ..Ask::default() });
    assert_eq!(r.bodies.len(), 1);
    assert_eq!(r.recipe.exposure_ev, 0.5);
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_NOT_CHECKED));
    assert!(lands_whatever_the_verdict(&r.notes));
}

/// On a BAKED photo (a JPEG on disk) with the production tools, the judged
/// loop renders its pictures, SENDS the instruction check and delivers its
/// score. MUTATION: the production render back on the RAW-only
/// `render_to_image_in` — the check is never sent (one request, not two)
/// and the loop records that the review was unavailable.
#[test]
fn the_judged_loop_checks_a_baked_photo_with_the_production_tools() {
    let (dir, png) = fixture_png("judged-jpeg");
    let jpg = dir.join("photo.jpg");
    image::open(&png).expect("the fixture").to_rgb8().save(&jpg).expect("write the JPEG");
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", exposure(0.4)), (200, "application/json", checked("accept", 90, true, None))]);
    let req = GradeRequest { guide: Guide::Direction, ..GradeRequest::default() };
    let (recipe, _, notes) =
        produce_develop(&jpg, None, &stub_cfg(&url), false, Some("brighter"), None, req, true, crate::diag::silent()).expect("the develop");
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    assert_eq!(bodies.len(), 2, "the edit and its check");
    assert!(bodies[1].contains("instruction_judgement"), "the second request is the check");
    assert!(notes.iter().any(|n| n.key == keys::EDIT_JUDGE), "the score is delivered: {:?}", notes.iter().map(|n| n.key).collect::<Vec<_>>());
    assert!(!notes.iter().any(|n| n.key == keys::JUDGE_UNAVAILABLE));
    assert!(recipe.exposure_ev > 0.0);
    let _ = std::fs::remove_dir_all(dir);
}

/// An edit call that fails, and generated pixels, both run the controls
/// analysis with a note saying why.
///
/// MUTATION: propagate the edit's error instead of falling back — the first
/// run fails on the `expect`.
#[test]
fn where_the_ai_edit_fails_or_cannot_run_the_controls_analysis_runs_with_a_note() {
    let mut s = vec![propose_reply(json!({"look": "x", "global": "not a list"}))];
    s.extend(controls_script());
    let r = run(s, Ask::default());
    assert_eq!(r.bodies.len(), 4, "the refused edits, then propose, verify, judge");
    assert_eq!(r.recipe.exposure_ev, 0.3);
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_FAILED), "{}", r.recipe.rationale);
    let (dir, generated) = fixture_png("edit-generated2");
    let r = run(controls_script(), Ask { pixels: Some(&generated), ..Ask::default() });
    let _ = std::fs::remove_dir_all(dir);
    assert!(r.recipe.rationale.contains("the develop is on generated pixels"), "{}", r.recipe.rationale);
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_UNAVAILABLE));
}

/// An analysis starts over from the photo, and the plug-ins the photographer
/// has on it stay: offered to the model, on the develop it delivers, and on
/// the fallback's develop too.
///
/// MUTATION: start from the bare initial develop — every assertion goes red.
#[test]
fn an_analysis_keeps_the_plug_ins_on_the_photo() {
    use crate::custom::applied::{Applied, with_photo_modules};
    let glow = vec![Applied::new(crate::custom::tests::glow("glow"))];
    let r = with_photo_modules(glow.clone(), || run(vec![exposure(0.5)], Ask { no_judge: true, ..Ask::default() }));
    assert!(r.bodies[0].contains("module.glow.strength"), "offered to the model");
    assert_eq!(r.recipe.modules, glow);
    let mut s = vec![propose_reply(json!({"look": "x", "global": "not a list"}))];
    s.extend(controls_script());
    let r = with_photo_modules(glow.clone(), || run(s, Ask::default()));
    assert_eq!(r.recipe.modules, glow, "the fallback");
    assert!(crate::custom::applied::photo_modules().is_empty(), "scoped");
}

/// When the revision is not judged better and has a technical defect the
/// first develop had not, the note says so and names the defect.
///
/// MUTATION: write `EDIT_REVISION_NOT_KEPT` whatever decided — this goes red.
#[test]
fn a_revision_lost_on_the_technical_gate_says_so_and_names_the_defect() {
    let r = run(vec![exposure(0.3), checked("revise", 72, true, Some("go further")), exposure(0.5), rechecked("revise", 84, false, false)], Ask::default());
    assert_eq!(r.recipe.exposure_ev, 0.3, "the first develop is kept");
    assert!(r.notes.iter().any(|n| n.key == keys::EDIT_REVISION_DEFECT), "{}", r.recipe.rationale);
    assert!(r.recipe.rationale.contains("(72/100 → 64/100) and named a technical defect in it (the highlights are clipped)"), "{}", r.recipe.rationale);
}

/// A library that guided the develop and gave it no reference is disclosed
/// as the controls chain discloses it; a direction-guided develop claims no
/// missing reference.
///
/// MUTATION: drop the gap note — the first assertion goes red.
#[test]
fn the_ai_edit_discloses_a_missing_reference_as_the_controls_chain_does() {
    let style_keys = |notes: &[Note]| -> Vec<&'static str> {
        notes.iter().map(|n| n.key).filter(|k| [keys::STYLE_UNAVAILABLE, keys::STYLE_NO_REFERENCE, keys::STYLE_NO_SHARED_LIGHT].contains(k)).collect()
    };
    let st = run(vec![exposure(0.2), checked("accept", 90, true, None)], Ask { style: 0.5, ..Ask::default() });
    assert_eq!(style_keys(&st.notes).len(), 1, "{}", st.recipe.rationale);
    let dir = run(vec![exposure(0.2), checked("accept", 90, true, None)], Ask { style: 0.5, guidance: Some("warmer"), ..Ask::default() });
    assert!(style_keys(&dir.notes).is_empty(), "{}", dir.recipe.rationale);
}

/// The two places that state the AI edit's bounds as fixed text, not from
/// these constants — the web page's status line and the command line's
/// `analyze` help — say the numbers the loop runs to. The desktop window
/// reads the constants themselves.
///
/// MUTATION: put "at most 4" back in web/index.html (where it stood from
/// the round that made the rounds three until v1.19.0), or change
/// EDIT_REVISION_ROUNDS — this goes red.
#[test]
fn the_web_page_and_the_analyze_help_state_the_edit_bounds() {
    let web = include_str!("../web/index.html");
    let cli = include_str!("../main.rs");
    let calls = format!("at most {EDIT_MAX_CALLS} analysis-model calls");
    assert_eq!(web.matches(calls.as_str()).count(), 2, "web/index.html: both status lines say {calls}");
    for n in (0..=20).filter(|&n| n != EDIT_MAX_CALLS) {
        assert!(!web.contains(&format!("at most {n} analysis-model calls")), "web/index.html says at most {n}");
    }
    let words = ["no", "one", "two", "three", "four", "five", "six"];
    assert!(cli.contains(&format!("up to {} rounds", words[EDIT_REVISION_ROUNDS])), "main.rs: analyze's help names the rounds");
    assert!(cli.contains(&format!("at most {EDIT_MAX_CALLS} analysis-model")), "main.rs: analyze's help names the calls");
    // The manual and the README state the ceiling in the same number, and no
    // other (their lines wrap, so the words are read with the breaks folded).
    for (name, text) in [("USER_MANUAL.md", include_str!("../../docs/USER_MANUAL.md")), ("README.md", include_str!("../../README.md"))] {
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(flat.contains(&format!("at most {EDIT_MAX_CALLS} analysis")), "{name} states at most {EDIT_MAX_CALLS} analysis calls");
        for n in (0..=20).filter(|&n| n != EDIT_MAX_CALLS) {
            assert!(!flat.contains(&format!("at most {n} analysis")), "{name} says at most {n} analysis calls");
        }
    }
}

#[path = "develop_reference_tests.rs"]
mod references;

#[path = "develop_tools_tests.rs"]
mod engine_tools;

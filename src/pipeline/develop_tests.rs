//! The stated-look analysis end to end — the statement, its instruction
//! check, the one revision round and the delivery — over canned replies on a
//! loopback stub and fakes for the segmenter, the fit and the renders.

use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use crate::pipeline::advise::tests::{fixture_png, propose_reply, stub_cfg, verdict_reply};
use crate::pipeline::statement::LookFitResult;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};

const SKY_GROUND: &str = r#""sky":{"L":[50,60,70,80,90],"ab_shadows":[5,10],"ab_mids":[8,14],"ab_highlights":[10,20]},"ground":{"L":[5,10,15,20,30],"ab_shadows":[0,0],"ab_mids":[0,0],"ab_highlights":[0,0]}"#;

fn statement_reply() -> String {
    let inner = format!(r#"{{"look":"a warm dusk","guides":[],"areas":{{{SKY_GROUND}}}}}"#);
    json!({ "output": [{ "content": [{ "type": "output_text", "text": inner }] }] }).to_string()
}

/// One instruction judgement: the instruction score `carried_out`, the
/// technical gate, the decision and a hint.
fn checked(decision: &str, carried_out: u32, technical_ok: bool, hint: Option<&str>) -> String {
    propose_reply(json!({
        "carried_out": carried_out,
        "technical_ok": technical_ok,
        "defects": if technical_ok { Value::Null } else { json!("the highlights are clipped") },
        "score": carried_out,
        "decision": decision,
        "critique": "the clouds are barely orange",
        "hint": hint,
    }))
}

/// A solid frame whose red channel tells which recipe it renders:
/// 200 × exposure (the calibration-only reference 0, the first fit's 0.5 →
/// 100, the revision's 0.6 → 120).
fn tagged(r: &EditRecipe) -> image::DynamicImage {
    let red = (r.exposure_ev * 200.0).round().clamp(0.0, 255.0) as u8;
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(32, 24, image::Rgb([red, 90, 90])))
}

fn frame_image() -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
        if y < 32 { image::Rgb([90 + (x / 3) as u8, 110, 150]) } else { image::Rgb([20 + (x / 4) as u8, 18, 12]) }
    }))
}

/// Fakes: a sky over a ground, no subject, a fit answering exposure 0.5 on
/// its first call and 0.6 on the next (counted in `fits`), renders tagged by
/// exposure.
fn tools(fits: &AtomicUsize) -> StatementTools<'_> {
    StatementTools {
        source: Box::new(|_, _| Ok((crate::render::Plate::baked(frame_image()), EditRecipe::default()))),
        sky: Box::new(|f| Ok(image::GrayImage::from_fn(f.width(), f.height(), |_, y| image::Luma([if y < f.height() / 2 { 255 } else { 0 }])))),
        subject: Box::new(|_| anyhow::bail!("no subject in these tests")),
        object: Box::new(|_, _, _| anyhow::bail!("no object in these tests")),
        reference: Box::new(|_| anyhow::bail!("no references in these tests")),
        fit: Box::new(move |_, _, _, _, _, _places| {
            let n = fits.fetch_add(1, Ordering::SeqCst);
            let recipe = EditRecipe { exposure_ev: 0.5 + 0.1 * n as f32, ..Default::default() };
            Ok(LookFitResult { recipe, notes: Vec::new(), err_before: 0.1, err_after: 0.01 })
        }),
        render: Box::new(|_, r| Ok(tagged(r))),
        dump: None,
    }
}

/// What one run asks.
#[derive(Default)]
struct Ask<'a> {
    /// The library's Style, read only when no guidance is given.
    style: f32,
    guidance: Option<&'a str>,
    base: Option<&'a EditRecipe>,
    pixels: Option<&'a std::path::Path>,
    no_judge: bool,
}

struct Ran {
    recipe: EditRecipe,
    verdict: Verdict,
    notes: Vec<Note>,
    bodies: Vec<String>,
    fits: usize,
}

fn run(approach: AnalysisApproach, script: Vec<String>, ask: Ask<'_>) -> Ran {
    let (url, seen, handle) = stub_endpoint(script.into_iter().map(|b| (200, "application/json", b)).collect());
    let (dir, png) = fixture_png(&format!("e4-{}", approach.as_str()));
    let guide = if ask.guidance.is_some() { Guide::Direction } else { Guide::Library };
    let req = GradeRequest { approach, guide, style: ask.style, ..GradeRequest::default() };
    let fits = AtomicUsize::new(0);
    let t = tools(&fits);
    let (recipe, verdict, notes) = produce_develop_with(
        &png,
        ask.pixels,
        &stub_cfg(&url),
        false,
        ask.guidance,
        ask.base,
        req,
        !ask.no_judge,
        crate::diag::silent(),
        &t,
    )
    .expect("the canned chain completes");
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    let _ = std::fs::remove_dir_all(dir);
    Ran { recipe, verdict, notes, bodies, fits: fits.load(Ordering::SeqCst) }
}

/// Does this request body ask for this reply schema?
fn asks(body: &str, schema: &str) -> bool {
    body.contains(&format!("\"name\":\"{schema}\""))
}

/// The instruction text of a request body.
fn text_of(body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap();
    v["input"][0]["content"][0]["text"].as_str().unwrap_or_default().to_string()
}

fn images_of(body: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(body).unwrap();
    v["input"][0]["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["type"] == "input_image")
        .map(|c| c["image_url"].as_str().unwrap().to_string())
        .collect()
}

fn red_of(data_url: &str) -> u8 {
    use base64::Engine;
    let b64 = data_url.split_once(',').expect("a data URL").1;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).expect("base64");
    let img = image::load_from_memory(&bytes).expect("a JPEG").to_rgb8();
    img.get_pixel(img.width() / 2, img.height() / 2).0[0]
}

/// The old chain with the judge's first look accepting: propose, verify, judge.
fn controls_script() -> Vec<String> {
    vec![
        propose_reply(json!({ "exposure_ev": 0.3, "rationale": "first" })),
        verdict_reply("accept", None),
        propose_reply(json!({ "score": 90, "decision": "accept", "critique": "seen", "hint": null })),
    ]
}

/// `Controls` is the old flow, byte for byte: the same requests in the same
/// order and the same recipe, verdict and notes as `produce_recipe` itself.
///
/// MUTATION: route `Controls` through the statement path (or add a call) — the
/// stub's script is not consumed exactly, or the bodies differ, and this goes red.
#[test]
fn controls_is_byte_for_byte_the_old_flow() {
    let (url, seen, handle) = stub_endpoint(controls_script().into_iter().map(|b| (200, "application/json", b)).collect());
    let (dir, png) = fixture_png("e4-today");
    let today = crate::pipeline::produce_recipe(&png, None, &stub_cfg(&url), false, None, None, GradeRequest::default(), true, crate::diag::silent())
        .expect("the old chain");
    join_stub(handle);
    let today_bodies = seen.lock().unwrap().clone();
    let _ = std::fs::remove_dir_all(dir);
    let r = run(AnalysisApproach::Controls, controls_script(), Ask::default());
    assert_eq!(r.bodies.len(), 3);
    assert_eq!(r.bodies, today_bodies, "the same requests, byte for byte");
    assert_eq!((r.recipe, r.verdict, r.notes.len()), (today.0, today.1, today.2.len()));
}

/// A fresh analysis of a photo answers through the statement — here a BAKED
/// file (the fixture is a PNG): the first request is the look statement, the
/// second the instruction check, and an accepting check ends it after ONE
/// reverse fit.
///
/// MUTATION: refuse the statement on a non-RAW again (or route a fresh
/// analysis to the controls) — the first request is a proposal and this goes red.
#[test]
fn a_fresh_analysis_of_a_baked_file_answers_through_the_statement() {
    let r = run(AnalysisApproach::Statement, vec![statement_reply(), checked("accept", 92, true, None)], Ask::default());
    assert_eq!(r.bodies.len(), 2, "the statement and its check");
    assert!(asks(&r.bodies[0], "look_statement") && asks(&r.bodies[1], "instruction_judgement"));
    assert_eq!((r.fits, r.recipe.exposure_ev), (1, 0.5));
    assert_eq!(r.verdict.decision, Decision::Accept);
    assert!(r.notes.iter().any(|n| n.key == keys::STATEMENT_JUDGE), "{}", r.recipe.rationale);
    assert!(text_of(&r.bodies[0]).contains("developed NEUTRALLY"), "a fresh frame");
}

/// The check's request LEADS with the instruction check and carries the
/// photographer's own words; its IMAGE 1 is the calibration-only develop and
/// IMAGE 2 the statement's develop, both rendered from the photo.
///
/// MUTATION: send the check without the direction, or swap its two images —
/// the containment or the red tags go red.
#[test]
fn the_check_leads_with_the_instruction_and_carries_its_words() {
    let words = "golden-hour light: warm orange clouds, teal sky, deep contrast";
    let r = run(AnalysisApproach::Statement, vec![statement_reply(), checked("accept", 90, true, None)], Ask { guidance: Some(words), ..Ask::default() });
    let statement = text_of(&r.bodies[0]);
    assert!(statement.contains(&format!("THE BRIEF - the photographer's instruction for this picture: \"{words}\"")), "{statement}");
    let check = text_of(&r.bodies[1]);
    let at = check.find(words).expect("the instruction rides the check");
    assert!(at < check.find("FIRST - the instruction check").unwrap(), "{check}");
    assert!(check.find("FIRST - the instruction check").unwrap() < check.find("SECOND - the technical gate").unwrap(), "{check}");
    let reds: Vec<u8> = images_of(&r.bodies[1]).iter().map(|u| red_of(u)).collect();
    assert!(reds.len() == 2 && reds[0] < 10 && (90..110).contains(&reds[1]), "before, after: {reds:?}");
}

/// An under-done first develop buys ONE revision: the second statement sees
/// the first one's result and the hint, the fit runs again, and the check of
/// the revision decides — kept when it carries the instruction out better,
/// the first kept on a tie. Never a third statement.
///
/// MUTATION: adopt the revision on a tie (`>=`), or loop again on a second
/// revise — the tie run keeps exposure 0.6, or the stub has no reply for a
/// fifth call and the `expect` fails.
#[test]
fn one_revision_at_most_and_the_better_develop_is_kept() {
    let hint = "the clouds need far more orange in their highlights";
    let script = |second: u32| vec![statement_reply(), checked("revise", 60, true, Some(hint)), statement_reply(), checked("revise", second, true, Some("more"))];
    let better = run(AnalysisApproach::Statement, script(80), Ask::default());
    assert_eq!(better.bodies.len(), 4, "statement, check, revised statement, its check — and no more");
    assert_eq!(better.fits, 2);
    assert_eq!(better.recipe.exposure_ev, 0.6, "the revision carried it out better and is kept");
    assert!(better.notes.iter().any(|n| n.key == keys::STATEMENT_REVISED), "{}", better.recipe.rationale);
    let revision = text_of(&better.bodies[2]);
    assert!(revision.contains("REVISION.") && revision.contains(hint), "{revision}");
    assert!(revision.contains("Your first statement was:") && revision.contains("IMAGE 2 measures:"), "{revision}");
    let imgs = images_of(&better.bodies[2]);
    assert_eq!(imgs.len(), 2, "the frame, then the first result");
    assert!((90..110).contains(&red_of(&imgs[1])), "the first fit's result goes back");
    let tie = run(AnalysisApproach::Statement, script(60), Ask::default());
    assert_eq!(tie.bodies.len(), 4);
    assert_eq!(tie.recipe.exposure_ev, 0.5, "a tie keeps the first develop");
    assert!(tie.notes.iter().any(|n| n.key == keys::STATEMENT_REVISION_NOT_KEPT), "{}", tie.recipe.rationale);
    assert!(!tie.recipe.rationale.contains("[Stated look: a warm dusk] [Stated look"), "{}", tie.recipe.rationale);
}

/// A develop the check calls Revise is still DELIVERED: the verdict and the
/// critique ride the rationale, and `lands_whatever_the_verdict` says so to
/// every saver; a controls answer keeps the old rule.
///
/// MUTATION: make `lands_whatever_the_verdict` look for a note the statement
/// path does not write — the first assertion goes red, and the CLI, the web
/// and the desktop app go back to not saving it.
#[test]
fn a_revise_verdict_still_delivers_the_stated_look() {
    let r = run(
        AnalysisApproach::Statement,
        vec![statement_reply(), checked("revise", 55, false, Some("go further")), statement_reply(), checked("revise", 50, false, None)],
        Ask::default(),
    );
    assert_eq!(r.verdict.decision, Decision::Revise);
    assert!(lands_whatever_the_verdict(&r.notes), "{}", r.recipe.rationale);
    assert!(r.notes.iter().any(|n| n.key == keys::STATEMENT_DEFECT), "the technical gate rides: {}", r.recipe.rationale);
    let c = run(AnalysisApproach::Controls, controls_script(), Ask::default());
    assert!(!lands_whatever_the_verdict(&c.notes), "a controls answer saves on Accept only");
}

/// An ADJUST answers through the statement too: the model sees the current
/// edit (no recipe JSON in the prompt), the request is the brief, and the
/// base's crop, lens corrections and the photographer's own masks survive on
/// the fitted recipe while the old fit zone does not.
///
/// MUTATION: drop `carry_base_state` (or send the adjust envelope) — the crop
/// or the mask assertions (or the no-JSON assertion) go red; carry a
/// `mask-zone-place` raster as the photographer's — the place-zone assertion
/// goes red.
#[test]
fn an_adjust_answers_through_the_statement_and_keeps_the_bases_framing_and_masks() {
    use crate::recipe::{Crop, LocalAdjustment, MaskGeometry, MaskRole};
    let base = EditRecipe {
        exposure_ev: 0.2,
        crop: Some(Crop { left: 0.1, top: 0.05, right: 0.9, bottom: 0.95 }),
        straighten_deg: 1.5,
        lens_distortion: 12.0,
        masks: vec![
            LocalAdjustment { name: "sign".into(), amount: 1.0, saturation: 30.0, ..Default::default() },
            LocalAdjustment {
                mask: MaskGeometry::Bitmap { path: "mask-zone-sky-1.png".into() },
                role: MaskRole::ZoneSky,
                amount: 1.0,
                exposure_ev: -0.3,
                ..Default::default()
            },
            // A place zone an earlier stated look solved: the fit's, not the
            // photographer's — replaced by this fit's own, never stacked.
            LocalAdjustment {
                mask: MaskGeometry::Bitmap { path: "mask-zone-place-2.png".into() },
                name: "the sign".into(),
                amount: 1.0,
                saturation: 40.0,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let request = "make the sign redder";
    let r = run(
        AnalysisApproach::Statement,
        vec![statement_reply(), checked("accept", 88, true, None)],
        Ask { guidance: Some(request), base: Some(&base), ..Ask::default() },
    );
    assert!(asks(&r.bodies[0], "look_statement"), "the adjust is a statement");
    let t = text_of(&r.bodies[0]);
    assert!(t.contains("AS IT LOOKS NOW") && t.contains(&format!("the photographer's request for this picture: \"{request}\"")), "{t}");
    assert!(!t.contains("EditRecipe") && !t.contains("exposure_ev") && !t.contains("CURRENT EDIT"), "no recipe JSON: {t}");
    assert!(t.contains("keeps the numbers it measures now"), "{t}");
    assert_eq!(r.recipe.exposure_ev, 0.5, "the look is the fit's");
    assert_eq!((r.recipe.crop, r.recipe.straighten_deg, r.recipe.lens_distortion), (base.crop, 1.5, 12.0));
    assert!(r.recipe.masks.iter().any(|m| m.name == "sign" && m.saturation == 30.0), "the photographer's mask survives");
    assert!(!r.recipe.masks.iter().any(|m| m.role == MaskRole::ZoneSky), "the old fit zone is the new fit's to replace");
    assert!(!r.recipe.masks.iter().any(|m| m.name == "the sign" && m.saturation == 40.0), "so is an old place zone: replaced, never stacked");
    let check = text_of(&r.bodies[1]);
    assert!(check.contains("BEFORE the photographer's request") && check.contains(request), "{check}");
    let reds: Vec<u8> = images_of(&r.bodies[1]).iter().map(|u| red_of(u)).collect();
    assert!((30..50).contains(&reds[0]), "IMAGE 1 of an adjust's check is the current edit: {reds:?}");
}

/// Without the check (the judge off) the statement's develop is delivered
/// unchecked, said so, after ONE call.
///
/// MUTATION: make a check call anyway — the stub has no reply and this goes red.
#[test]
fn without_the_check_the_stated_look_is_delivered_unchecked() {
    let r = run(AnalysisApproach::Statement, vec![statement_reply()], Ask { no_judge: true, ..Ask::default() });
    assert_eq!(r.bodies.len(), 1);
    assert_eq!(r.recipe.exposure_ev, 0.5);
    assert!(r.notes.iter().any(|n| n.key == keys::STATEMENT_NOT_CHECKED));
    assert!(lands_whatever_the_verdict(&r.notes));
}

/// A statement that fails, and generated pixels, both run the controls
/// analysis with a note saying why.
///
/// MUTATION: propagate the statement's error (`?`) instead of falling back —
/// the first run fails on the `expect`.
#[test]
fn where_the_statement_fails_or_cannot_run_the_controls_analysis_runs_with_a_note() {
    let refused = json!({ "output": [{ "content": [{ "type": "output_text", "text": r#"{"look":"x","guides":[],"areas":{}}"# }] }] }).to_string();
    let mut s = vec![refused];
    s.extend(controls_script());
    let r = run(AnalysisApproach::Statement, s, Ask::default());
    assert_eq!(r.bodies.len(), 4, "the refused statement, then propose, verify, judge");
    assert_eq!(r.recipe.exposure_ev, 0.3);
    assert!(r.notes.iter().any(|n| n.key == keys::STATEMENT_FAILED), "{}", r.recipe.rationale);
    let (dir, generated) = fixture_png("e4-generated");
    let r = run(AnalysisApproach::Statement, controls_script(), Ask { pixels: Some(&generated), ..Ask::default() });
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(r.bodies.len(), 3);
    assert!(r.recipe.rationale.contains("the develop is on generated pixels"), "{}", r.recipe.rationale);
    assert!(r.notes.iter().any(|n| n.key == keys::STATEMENT_UNAVAILABLE));
}

/// The approach's spellings round-trip, the retired `auto` and `both` are
/// refused, and the struct default is the controls (batch and eval).
#[test]
fn the_approach_spellings_round_trip_and_the_default_is_controls() {
    for a in AnalysisApproach::ALL {
        assert_eq!(AnalysisApproach::parse(a.as_str()).unwrap(), a);
    }
    for retired in ["auto", "both", "sliders"] {
        assert!(AnalysisApproach::parse(retired).is_err(), "{retired}");
    }
    assert_eq!(GradeRequest::default().approach, AnalysisApproach::Controls);
    assert_eq!(STATEMENT_MAX_CALLS, 4, "the statement and its check, twice at most");
}

/// When the revision loses ONLY on the technical gate (a higher instruction
/// score, a named defect), the kept develop's note says so and names the
/// defect — not "did not carry out the instruction better" with 72 -> 84.
///
/// MUTATION: write `STATEMENT_REVISION_NOT_KEPT` whatever decided the
/// choice — the defect note and its text go missing and this goes red.
#[test]
fn a_revision_lost_on_the_technical_gate_says_so_and_names_the_defect() {
    let r = run(
        AnalysisApproach::Statement,
        vec![statement_reply(), checked("revise", 72, true, Some("go further")), statement_reply(), checked("revise", 84, false, None)],
        Ask::default(),
    );
    assert_eq!(r.recipe.exposure_ev, 0.5, "the first develop is kept");
    assert!(r.notes.iter().any(|n| n.key == keys::STATEMENT_REVISION_DEFECT), "{}", r.recipe.rationale);
    assert!(!r.notes.iter().any(|n| n.key == keys::STATEMENT_REVISION_NOT_KEPT), "{}", r.recipe.rationale);
    assert!(
        r.recipe.rationale.contains("scored 84/100 on the instruction against 72/100 but failed the technical check (the highlights are clipped)"),
        "{}",
        r.recipe.rationale
    );
}

/// The stated look discloses a library that guided the develop and gave it
/// no reference exactly as the controls chain does — the same note from the
/// one search (`references::LibrarySearch`) — and a direction-guided develop
/// claims no missing reference.
///
/// MUTATION: drop the gap note from `with_references`'s caller (the statement
/// going without references in silence) — the first assertion goes red.
#[test]
fn the_stated_look_discloses_a_missing_reference_as_the_controls_chain_does() {
    let style_keys = |notes: &[Note]| -> Vec<&'static str> {
        notes
            .iter()
            .map(|n| n.key)
            .filter(|k| [keys::STYLE_UNAVAILABLE, keys::STYLE_NO_REFERENCE, keys::STYLE_NO_SHARED_LIGHT].contains(k))
            .collect()
    };
    let checked_ok = || vec![statement_reply(), checked("accept", 90, true, None)];
    let st = run(AnalysisApproach::Statement, checked_ok(), Ask { style: 0.5, ..Ask::default() });
    let ct = run(AnalysisApproach::Controls, controls_script(), Ask { style: 0.5, ..Ask::default() });
    assert_eq!(style_keys(&st.notes).len(), 1, "the statement says why it went without references: {}", st.recipe.rationale);
    assert_eq!(style_keys(&st.notes), style_keys(&ct.notes), "with the controls chain's own note");
    let dir = run(AnalysisApproach::Statement, checked_ok(), Ask { style: 0.5, guidance: Some("warmer"), ..Ask::default() });
    assert!(style_keys(&dir.notes).is_empty(), "a direction-guided develop never searches: {}", dir.recipe.rationale);
}

/// AI adjust can define a place too: "make the sign redder" names the object
/// under a point, and the adjusted develop says it moved it.
///
/// MUTATION: strip the places from an adjust's reply (or never cut them on
/// an adjust) — the note goes missing and this goes red.
#[test]
fn an_adjust_can_define_a_place() {
    let inner = format!(
        r#"{{"look":"a redder sign","guides":[],"areas":{{{SKY_GROUND}}},"places":[{{"name":"the sign","kind":"radial","x":0.5,"y":0.7,"axis":null,"from":null,"to":null,"rx":0.2,"ry":0.2,"feather":0.3,"within":"any","dL":[0,0,0,0,0],"dab_shadows":[15,5],"dab_mids":[20,5],"dab_highlights":[20,5]}}]}}"#
    );
    let reply = json!({ "output": [{ "content": [{ "type": "output_text", "text": inner }] }] }).to_string();
    let base = EditRecipe { exposure_ev: 0.2, ..Default::default() };
    let r = run(
        AnalysisApproach::Statement,
        vec![reply, checked("accept", 90, true, None)],
        Ask { guidance: Some("make the sign redder"), base: Some(&base), ..Ask::default() },
    );
    assert!(text_of(&r.bodies[0]).contains("AS IT LOOKS NOW"));
    assert!(r.notes.iter().any(|n| n.key == keys::STATEMENT_PLACES), "{}", r.recipe.rationale);
}

//! The analysis chain's revision rounds, over canned provider replies on a
//! loopback stub (no network, no key, no paid call).

use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use serde_json::Value;

/// A config whose ANALYSIS role talks to `url` — every AI call of an
/// analysis (proposer, verifier, judge, statement) is that role's. The image
/// role has no key and a dead base, so a call that strayed onto it fails
/// instead of reaching the stub.
pub(crate) fn stub_cfg(url: &str) -> crate::config::Config {
    crate::config::Config {
        // Fixture placeholders, not credentials — the stub only reads bodies.
        openai_api_key: None,
        openai_base_url: "http://127.0.0.1:1".into(),
        openai_image_model: "test-image".into(),
        openai_image_quality: "auto".into(),
        openai_image_max_px: 4_000_000,
        image_provider: "api".into(),
        image_gen_endpoint: None,
        analysis_provider: "api".into(),
        analysis_model: "test-vision".into(),
        analysis_effort: None,
        analysis_api_family: "auto".into(),
        claude_bin: "claude".into(),
        analysis_api_key: Some("test-key".into()),
        analysis_base_url: url.to_string(),
        python_bin: "python".into(),
        denoise_model: "scunet_color_real_psnr".into(),
        denoise_script: String::new(),
        denoise_raw_script: String::new(),
        weights_dir: String::new(),
        segment_script: String::new(),
        depth_script: String::new(),
        face_script: String::new(),
        embed_script: String::new(),
        correspond_script: String::new(),
        describe_script: String::new(),
        style_strength: 0.5,
        send_reference_image: false,
    }
}

/// A small baked source (a PNG with a gradient and a bright patch) in a fresh
/// directory under the temp root; returns the directory and the file.
pub(crate) fn fixture_png(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("autoshade-advise-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("fixture dir");
    let img = image::RgbImage::from_fn(96, 64, |x, y| {
        if (40..56).contains(&x) && (20..36).contains(&y) {
            image::Rgb([235, 230, 220])
        } else {
            let v = (40 + x + y) as u8;
            image::Rgb([v, v.saturating_sub(10), v.saturating_sub(25)])
        }
    });
    let path = dir.join("photo.png");
    img.save(&path).expect("write the fixture PNG");
    (dir, path)
}

/// A Responses-API reply carrying `recipe` as the structured output.
pub(crate) fn propose_reply(recipe: Value) -> String {
    serde_json::json!({
        "output": [{ "content": [{ "type": "output_text", "text": recipe.to_string() }] }]
    })
    .to_string()
}

/// A Chat Completions reply carrying a verdict.
pub(crate) fn verdict_reply(decision: &str, hint: Option<&str>) -> String {
    let verdict = serde_json::json!({ "decision": decision, "reasons": ["r"], "revised_hint": hint });
    serde_json::json!({
        "choices": [{ "finish_reason": "stop", "message": { "content": verdict.to_string() } }]
    })
    .to_string()
}

/// The image and the instruction one recorded propose request carried.
pub(crate) fn propose_parts(body: &str) -> (String, String) {
    let v: Value = serde_json::from_str(body).expect("the stub records raw JSON");
    let content = v["input"][0]["content"].as_array().expect("a Responses propose body");
    let image = content
        .iter()
        .find(|c| c["type"] == "input_image")
        .and_then(|c| c["image_url"].as_str())
        .expect("one input image")
        .to_string();
    let text = content
        .iter()
        .find(|c| c["type"] == "input_text")
        .and_then(|c| c["text"].as_str())
        .expect("the instruction")
        .to_string();
    (image, text)
}

pub(crate) fn analyze(png: &std::path::Path, url: &str) -> (EditRecipe, crate::advisor::Verdict) {
    let (recipe, verdict, _) = super::super::produce_recipe(
        png,
        None,
        &stub_cfg(url),
        false,
        None,
        None,
        super::super::GradeRequest::default(),
        false,
        crate::diag::stderr(),
    )
    .expect("the canned chain completes");
    (recipe, verdict)
}

/// A verifier-driven revision edits the model's OWN answer while looking at
/// it: the second propose request carries the first reply's recipe (its JSON
/// in the envelope), a frame that is the render of that recipe rather than the
/// original, and the render's histogram; a reply that changes ONE slider (and
/// leaves the rest out, as a schema-ignoring endpoint may) keeps every other
/// control as the first reply set it.
///
/// MUTATION: send `proposer_preview` (the original frame) from `revise` and
/// the frame assertion fails; drop `held: Some(held)` from its context and the
/// contrast falls back to neutral 0.
#[test]
fn a_revision_round_shows_the_model_its_own_answer_and_edits_it() {
    let first = serde_json::json!({
        "exposure_ev": 0.3, "contrast": 12.0, "shadows": 5.0, "rationale": "first answer"
    });
    let (url, seen, handle) = stub_endpoint(vec![
        (200, "application/json", propose_reply(first)),
        (200, "application/json", verdict_reply("revise", Some("lift the shadows about +15"))),
        (200, "application/json", propose_reply(serde_json::json!({ "shadows": 20.0, "rationale": "second" }))),
        (200, "application/json", verdict_reply("accept", None)),
    ]);
    let (dir, png) = fixture_png("c1");
    let (recipe, verdict) = analyze(&png, &url);
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    assert_eq!(bodies.len(), 4, "propose, verify, revise, verify");
    let (frame1, text1) = propose_parts(&bodies[0]);
    let (frame2, text2) = propose_parts(&bodies[2]);
    assert!(!text1.contains("REVISION ROUND"), "a first proposal is not a revision");
    assert_ne!(frame1, frame2, "the revision is shown its own render, not the original frame");
    assert!(text2.contains("REVISION ROUND"), "{text2}");
    assert!(
        text2.contains("\"contrast\":12.0") && text2.contains("\"exposure_ev\":0.3"),
        "the first reply's recipe rides the revision request: {text2}"
    );
    assert!(text2.contains("HISTOGRAM OF IMAGE 1"), "the render's own numbers: {text2}");
    assert!(text2.contains("lift the shadows about +15"), "the reviewer's note: {text2}");
    assert_eq!(recipe.shadows, 20.0, "the one slider the revision moved");
    assert_eq!(recipe.contrast, 12.0, "an untouched slider keeps the first answer's value");
    assert_eq!(recipe.exposure_ev, 0.3, "an untouched slider keeps the first answer's value");
    assert_eq!(verdict.decision, crate::advisor::Decision::Accept);
    let _ = std::fs::remove_dir_all(dir);
}

/// The envelope reuses the ADJUST protocol with the held recipe as the
/// CURRENT EDIT, says whose answer IMAGE 1 is, and carries the photographer's
/// own words when there are any.
#[test]
fn the_revision_envelope_is_the_adjust_envelope_around_the_held_answer() {
    let text = revision_envelope("{\"contrast\":12.0}", Some("warmer"), "p50 0.41");
    assert!(text.contains("YOUR OWN previous answer"), "{text}");
    assert!(text.contains("HISTOGRAM OF IMAGE 1 (your previous answer rendered): p50 0.41"), "{text}");
    assert!(text.contains("CURRENT EDIT (EditRecipe JSON): {\"contrast\":12.0}"), "{text}");
    assert!(text.contains("photographer's request (warmer)"), "{text}");
    let bare = revision_envelope("{}", None, "h");
    assert!(!bare.contains("photographer's request"), "{bare}");
    assert!(bare.contains("apply the REVISION NOTE"), "{bare}");
}

/// A revision's null is "the current value stands", and the current value is
/// the held answer's: a nullable control the held answer stated and the
/// revision left at null keeps that value and stays stated; one the held
/// answer never stated stays unstated.
///
/// MUTATION: return `revised_opinions` unchanged from `inherit_held_opinions`
/// and the grain assertions fail.
#[test]
fn a_revision_null_keeps_the_held_answers_stated_value() {
    let held = EditRecipe { grain: 30.0, ..Default::default() };
    let held_op = Opinions::default().with("grain");
    let mut revised = EditRecipe { grain: 0.0, exposure_ev: 0.4, ..Default::default() };
    let op = inherit_held_opinions(&mut revised, Opinions::default(), &held, held_op);
    assert_eq!(revised.grain, 30.0, "the held answer's grain stands");
    assert!(op.stated("grain"), "…and it is still an opinion, not the base's to replace");
    assert_eq!(revised.exposure_ev, 0.4, "the revision's own values are untouched");
    // Stated by the revision: the revision's number wins.
    let mut revised = EditRecipe { grain: 5.0, ..Default::default() };
    let op = inherit_held_opinions(&mut revised, Opinions::default().with("grain"), &held, held_op);
    assert_eq!(revised.grain, 5.0);
    assert!(op.stated("grain"));
    // Neither stated it: still no opinion.
    let mut revised = EditRecipe::default();
    let op = inherit_held_opinions(&mut revised, Opinions::default(), &EditRecipe::default(), Opinions::default());
    assert!(!op.stated("grain"));
}

/// The absent-key fill touches only the schema's own non-nullable keys and
/// never the prose.
///
/// MUTATION: drop the `rationale` exclusion and the held prose is copied.
#[test]
fn only_absent_schema_keys_are_filled_from_the_held_answer() {
    let held = EditRecipe {
        contrast: 12.0,
        grain: 30.0,
        rationale: "held prose".into(),
        ..Default::default()
    };
    let mut reply = serde_json::json!({ "shadows": 20.0 });
    crate::advisor::fill_absent_from_held(&mut reply, &held);
    assert_eq!(reply["contrast"], 12.0, "an absent slider keeps the held value");
    assert_eq!(reply["shadows"], 20.0, "a present one is the reply's");
    assert!(reply.get("grain").is_none(), "an absent nullable stays 'no opinion'");
    assert!(reply.get("rationale").is_none(), "the held prose is not the revision's");
    assert!(reply.get("colour_field").is_none(), "an engine-only field is not the schema's");
}

/// The verifier's verdicts are RANKED, Accept above Revise above Reject.
#[test]
fn the_verdict_ranking_is_accept_over_revise_over_reject() {
    use crate::advisor::Decision;
    assert!(verdict_rank(&Decision::Accept) > verdict_rank(&Decision::Revise));
    assert!(verdict_rank(&Decision::Revise) > verdict_rank(&Decision::Reject));
}

/// A verifier-driven revision whose verdict ranks only EQUAL to the held
/// recipe's does not replace it, and the verifier loop ends there (one
/// round, not the two the cap allows): the verifier never sees an image, so
/// a re-roll it rates no better is no evidence of an improvement.
///
/// MUTATION: make the do-no-harm guard `<` instead of `<=` and the recipe
/// comes back as the revision's, with a second round paid for (the stub's
/// script, sized for one round, then fails the run).
#[test]
fn an_equally_rated_verifier_revision_keeps_the_held_recipe_and_ends_the_loop() {
    let (url, seen, handle) = stub_endpoint(vec![
        (200, "application/json", propose_reply(serde_json::json!({ "exposure_ev": 0.3, "rationale": "first" }))),
        (200, "application/json", verdict_reply("revise", Some("more contrast"))),
        (200, "application/json", propose_reply(serde_json::json!({ "exposure_ev": 0.9, "rationale": "second" }))),
        (200, "application/json", verdict_reply("revise", Some("still flat"))),
    ]);
    let (dir, png) = fixture_png("c2-equal");
    let (recipe, verdict) = analyze(&png, &url);
    join_stub(handle);
    assert_eq!(seen.lock().unwrap().len(), 4, "one revision round, then the loop ends");
    assert_eq!(recipe.exposure_ev, 0.3, "the held recipe stands");
    assert_eq!(verdict.decision, crate::advisor::Decision::Revise);
    assert_eq!(verdict.revised_hint.as_deref(), Some("more contrast"), "the held recipe's own verdict");
    assert!(
        recipe.rationale.contains(crate::rationale::keys::REVISION_NOT_BETTER.replace("{round}", "1").as_str()),
        "the kept round is disclosed: {}",
        recipe.rationale
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A revision that ranks HIGHER is adopted (Reject → Revise here), and the
/// loop goes on from it; a second revision that ranks only equal to the
/// adopted one is then discarded in its turn.
///
/// MUTATION: drop the rank guard (adopt unconditionally, the old rule) and
/// the second round's re-roll replaces the first revision.
#[test]
fn a_higher_rated_verifier_revision_is_adopted_and_a_lateral_one_is_not() {
    let (url, seen, handle) = stub_endpoint(vec![
        (200, "application/json", propose_reply(serde_json::json!({ "exposure_ev": 0.3, "rationale": "first" }))),
        (200, "application/json", verdict_reply("reject", Some("far too dark"))),
        (200, "application/json", propose_reply(serde_json::json!({ "exposure_ev": 0.8, "rationale": "second" }))),
        (200, "application/json", verdict_reply("revise", Some("a touch more"))),
        (200, "application/json", propose_reply(serde_json::json!({ "exposure_ev": 1.4, "rationale": "third" }))),
        (200, "application/json", verdict_reply("revise", Some("too far now"))),
    ]);
    let (dir, png) = fixture_png("c2-higher");
    let (recipe, verdict) = analyze(&png, &url);
    join_stub(handle);
    assert_eq!(seen.lock().unwrap().len(), 6, "two revision rounds");
    assert_eq!(recipe.exposure_ev, 0.8, "the round-1 revision ranked higher and was adopted; round 2's did not");
    assert_eq!(verdict.revised_hint.as_deref(), Some("a touch more"), "the verdict describes the kept recipe");
    let _ = std::fs::remove_dir_all(dir);
}

/// A FIRST-round verifier failure keeps the paid proposal under a non-Accept
/// verdict (nothing auto-saves it) and says why in the rationale, instead of
/// failing the whole analysis.
///
/// MUTATION: restore `verifier.verify(...)?` and `analyze` panics on the Err.
#[test]
fn a_first_round_verifier_failure_keeps_the_proposal_unaccepted() {
    let refused = serde_json::json!({
        "choices": [{ "finish_reason": "stop", "message": { "content": null, "refusal": "no" } }]
    })
    .to_string();
    let (url, seen, handle) = stub_endpoint(vec![
        (200, "application/json", propose_reply(serde_json::json!({ "exposure_ev": 0.3, "rationale": "first" }))),
        (200, "application/json", refused),
    ]);
    let (dir, png) = fixture_png("c2-fail");
    let (recipe, verdict) = analyze(&png, &url);
    join_stub(handle);
    assert_eq!(seen.lock().unwrap().len(), 2, "no revision round without a verdict to follow");
    assert_eq!(recipe.exposure_ev, 0.3, "the paid proposal is kept");
    assert_ne!(verdict.decision, crate::advisor::Decision::Accept, "an unverified recipe is never accepted");
    assert!(verdict.revised_hint.is_none());
    assert!(recipe.rationale.contains("the verifier could not check this proposal"), "{}", recipe.rationale);
    let _ = std::fs::remove_dir_all(dir);
}

/// A fresh analysis of a RAW looks at the calibrated develop; every other
/// source keeps the embedded preview without even attempting the develop; a
/// develop that fails falls back to the preview and carries the reason.
///
/// MUTATION: ignore `wants_develop` and the baked arm pays for (and panics
/// in) the develop; return the develop's error instead of falling back and
/// the failure arm loses its frame.
#[test]
fn the_analysis_frame_is_the_calibrated_develop_for_a_fresh_raw_analysis_only() {
    let embedded = image::DynamicImage::new_rgb8(4, 3);
    let developed = image::DynamicImage::new_rgb8(8, 6);
    let (img, src) = analysis_frame(embedded.clone(), true, || Ok(developed.clone()));
    assert_eq!(src, FrameSource::CalibratedDevelop);
    assert_eq!(img.width(), 8, "the develop is the frame");
    let (img, src) = analysis_frame(embedded.clone(), false, || panic!("a baked source never develops"));
    assert_eq!(src, FrameSource::CameraPreview);
    assert_eq!(img.width(), 4);
    let (img, src) = analysis_frame(embedded, true, || Err(anyhow::anyhow!("decoder said no")));
    assert_eq!(img.width(), 4, "the embedded preview stands in");
    match src {
        FrameSource::FellBack(e) => assert!(e.contains("decoder said no"), "{e}"),
        other => panic!("a failed develop must be disclosed, got {other:?}"),
    }
}


/// One stray top-level key from an endpoint that ignores the strict schema no
/// longer fails the whole paid parse (and drops the analysis to the heuristic
/// baseline): it is dropped before the parse and named in the rationale.
///
/// MUTATION: skip `drop_unknown_recipe_keys` and the parse fails on
/// `deny_unknown_fields` — the analysis then falls back, and the exposure
/// assertion fails.
#[test]
fn a_stray_reply_key_is_dropped_and_disclosed_instead_of_failing_the_parse() {
    let (url, _seen, handle) = stub_endpoint(vec![
        (
            200,
            "application/json",
            propose_reply(serde_json::json!({ "exposure_ev": 0.3, "made_up_key": 1, "rationale": "r" })),
        ),
        (200, "application/json", verdict_reply("accept", None)),
    ]);
    let (dir, png) = fixture_png("c4-stray");
    let (recipe, _verdict) = analyze(&png, &url);
    join_stub(handle);
    assert_eq!(recipe.exposure_ev, 0.3, "the model's own proposal survives");
    assert!(
        recipe.rationale.contains("keys the response schema does not define: made_up_key"),
        "{}",
        recipe.rationale
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Only keys outside the schema go; every schema key stays.
#[test]
fn only_keys_outside_the_schema_are_dropped() {
    let mut reply = serde_json::json!({ "exposure_ev": 0.3, "masks": [], "zzz": true, "base_curve": [] });
    let mut dropped = crate::advisor::drop_unknown_recipe_keys(&mut reply);
    dropped.sort();
    assert_eq!(dropped, vec!["base_curve".to_string(), "zzz".to_string()]);
    assert_eq!(reply["exposure_ev"], 0.3);
    assert!(reply.get("masks").is_some());
}

/// The fallback is read off the heuristic's own notes, both of them.
#[test]
fn a_heuristic_note_marks_the_analysis_as_fallen_back() {
    use crate::rationale::{keys, Note};
    assert!(analysis_fell_back(&[Note::new(keys::HEURISTIC_NO_KEY, vec![])]));
    assert!(analysis_fell_back(&[Note::new(keys::HEURISTIC_UNAVAILABLE, vec![])]));
    assert!(!analysis_fell_back(&[Note::new(keys::JUDGE_SCORE, vec![])]));
}

/// The judge-guided round asks its adopt-or-keep question in ONE look: the
/// request after the revision carries three frames (the starting frame, the
/// held render, the candidate render), and the candidate is adopted only
/// when the judge prefers it.
///
/// MUTATION: adopt on the winner's score instead of `prefers_candidate` and
/// the "preferred A at 95" run comes back with the revision.
#[test]
fn the_judge_round_chooses_between_the_held_and_the_candidate_in_one_look() {
    let run = |preferred: &str, score: u32| {
        let judgement = serde_json::json!({
            "score": 60, "decision": "revise", "critique": "flat", "hint": "lift the shadows"
        });
        let choice = serde_json::json!({
            "preferred": preferred, "score": score, "decision": "accept", "critique": "c", "hint": null
        });
        let (url, seen, handle) = stub_endpoint(vec![
            (200, "application/json", propose_reply(serde_json::json!({ "exposure_ev": 0.3, "rationale": "first" }))),
            (200, "application/json", verdict_reply("accept", None)),
            (200, "application/json", propose_reply(judgement)),
            (200, "application/json", propose_reply(serde_json::json!({ "shadows": 25.0, "rationale": "second" }))),
            (200, "application/json", verdict_reply("accept", None)),
            (200, "application/json", propose_reply(choice)),
        ]);
        let (dir, png) = fixture_png(&format!("c7-{preferred}"));
        let (recipe, _, _) = super::super::produce_recipe(
            &png,
            None,
            &stub_cfg(&url),
            false,
            None,
            None,
            super::super::GradeRequest::default(),
            true,
            crate::diag::stderr(),
        )
        .expect("the canned chain completes");
        join_stub(handle);
        let bodies = seen.lock().unwrap().clone();
        let v: Value = serde_json::from_str(&bodies[5]).unwrap();
        let frames = v["input"][0]["content"].as_array().unwrap().iter().filter(|c| c["type"] == "input_image").count();
        assert_eq!(frames, 3, "one look at the starting frame, the held and the candidate");
        let _ = std::fs::remove_dir_all(dir);
        recipe
    };
    let adopted = run("B", 80);
    assert_eq!(adopted.shadows, 25.0, "a preferred revision is adopted");
    let kept = run("A", 95);
    assert_eq!(kept.shadows, 0.0, "a revision the judge did not prefer is discarded, whatever the score");
    assert!(kept.rationale.contains("the judge preferred this one"), "{}", kept.rationale);
}

/// A refine of a two-layer develop asks about the layer in focus and shows the
/// whole picture: no request of the chain — the edit, the verifier's, the
/// revision's — spells the other layer, the frame sent is the render of both
/// layers (the same one whichever layer is in focus), and the layer nobody
/// asked about comes back untouched.
///
/// MUTATION: serialise the whole recipe into either envelope (a request then
/// names the nested layer), or strip the nested layer from the copy that is
/// rendered (the two forms are shown different pictures, and the revision's
/// frame has its colour back).
#[test]
fn a_refine_of_a_two_layer_develop_spells_one_layer_and_shows_both() {
    let manual = EditRecipe { saturation: -100.0, ..Default::default() };
    let base_focus = EditRecipe { exposure_ev: 0.4, contrast: 12.0, manual_layer: Some(Box::new(manual)), ..Default::default() };
    let mut manual_focus = base_focus.clone();
    manual_focus.rotate_layers();
    let refine = |base: &EditRecipe| {
        let (url, seen, handle) = stub_endpoint(vec![
            (200, "application/json", propose_reply(serde_json::json!({ "shadows": 10.0, "rationale": "first" }))),
            (200, "application/json", verdict_reply("revise", Some("more contrast"))),
            (200, "application/json", propose_reply(serde_json::json!({ "shadows": 14.0, "rationale": "second" }))),
            (200, "application/json", verdict_reply("accept", None)),
        ]);
        let (dir, png) = fixture_png("two-layer-refine");
        let (recipe, _, _) = super::super::produce_recipe(
            &png,
            None,
            &stub_cfg(&url),
            false,
            Some("lift the shadows"),
            Some(base),
            super::super::GradeRequest::default(),
            false,
            crate::diag::silent(),
        )
        .expect("the canned chain completes");
        join_stub(handle);
        let _ = std::fs::remove_dir_all(dir);
        let bodies = seen.lock().unwrap().clone();
        (recipe, bodies)
    };
    let mut shown = Vec::new();
    for (form, two) in [("Manual focus", &manual_focus), ("Base focus", &base_focus)] {
        let (recipe, bodies) = refine(two);
        assert_eq!(bodies.len(), 4, "{form}: propose, verify, revise, verify");
        for (i, body) in bodies.iter().enumerate() {
            assert!(!body.contains("base_layer") && !body.contains("manual_layer"), "{form}: call {i} spells a nested layer: {body}");
        }
        assert_eq!((&recipe.base_layer, &recipe.manual_layer), (&two.base_layer, &two.manual_layer), "{form}: the other layer is kept as it was");
        assert_eq!(recipe.shadows, 14.0, "{form}: the answer edits the layer in focus");
        shown.push((propose_parts(&bodies[0]), propose_parts(&bodies[2]).0));
    }
    let ((first_a, text_a), _) = &shown[0];
    let ((first_b, text_b), revision_b) = &shown[1];
    assert_eq!(first_a, first_b, "one develop, one picture");
    assert!(text_a.contains("\"saturation\":-100.0") && !text_a.contains("\"contrast\":12.0"), "the manual layer's numbers: {text_a}");
    assert!(text_b.contains("\"contrast\":12.0") && !text_b.contains("\"saturation\":-100.0"), "the base layer's numbers: {text_b}");
    for (which, url) in [("the edit's frame", first_b), ("the revision's frame", revision_b)] {
        use base64::Engine as _;
        let b64 = url.split_once("base64,").expect("an inline JPEG").1;
        let jpeg = base64::engine::general_purpose::STANDARD.decode(b64).expect("base64");
        let img = image::load_from_memory(&jpeg).expect("a JPEG").to_rgb8();
        let grey = img.pixels().all(|p| p.0.iter().max().unwrap() - p.0.iter().min().unwrap() <= 2);
        assert!(grey, "{which}: the manual layer's -100 saturation is in the picture");
    }
}

/// A one-layer recipe is spelled in a prompt byte for byte as it always was.
///
/// MUTATION: write the prompt's recipe from its layer content (the card's
/// lens, straighten and anchor leave the text).
#[test]
fn a_one_layer_recipe_is_spelled_in_a_prompt_as_it_always_was() {
    let one = EditRecipe {
        exposure_ev: 0.3,
        straighten_deg: 1.5,
        as_shot_k: Some(5200.0),
        temperature_k: Some(4800.0),
        lens_distortion: 12.0,
        rationale: "why".into(),
        masks: vec![crate::recipe::LocalAdjustment { name: "m".into(), exposure_ev: 0.5, ..Default::default() }],
        ..Default::default()
    };
    assert_eq!(prompt_json(&one), serde_json::to_string(&one).unwrap());
    let mut two = one.clone();
    two.push_down();
    two.rotate_layers();
    assert_eq!(prompt_json(&two), prompt_json(&one), "the base layer in focus reads as the develop it was");
}

//! The analysis role's dispatcher and its callers, over canned replies only: a
//! loopback stub for `api`, a stand-in script for `oauth` — never a real
//! endpoint, never the real `claude`.

use super::*;
use crate::advisor::VisionFrame;

/// One request the capturing stub saw: the path, the Authorization header and
/// the JSON body.
struct Seen {
    path: String,
    auth: String,
    body: serde_json::Value,
}

/// A loopback endpoint that answers `reply` once and records what reached it
/// — headers included, which `advisor::tests::stub_endpoint` does not keep.
fn capturing_stub(reply: String) -> (String, std::thread::JoinHandle<Seen>) {
    let server = tiny_http::Server::http("127.0.0.1:0").expect("bind the loopback stub");
    let url = format!("http://{}", server.server_addr().to_ip().expect("loopback address"));
    // A reused port inherits no learned request layout.
    crate::advisor::forget_learned_family(&url);
    let handle = std::thread::spawn(move || {
        let mut req = server.recv().expect("one request");
        let auth = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .map(|h| h.value.to_string())
            .unwrap_or_default();
        let path = req.url().to_string();
        let mut raw = String::new();
        let _ = std::io::Read::read_to_string(req.as_reader(), &mut raw);
        let resp = tiny_http::Response::from_string(reply).with_header(
            tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap(),
        );
        let _ = req.respond(resp);
        Seen { path, auth, body: serde_json::from_str(&raw).unwrap_or_default() }
    });
    (url, handle)
}

fn responses_reply(text: &str) -> String {
    serde_json::json!({ "output": [{ "content": [{ "type": "output_text", "text": text }] }] }).to_string()
}

/// A config whose image role is fully set up (key, base) at a dead endpoint,
/// and whose analysis role is `api` at `analysis_base` with its OWN key,
/// model and tier — so every value the dispatcher could pick from the wrong
/// role is distinguishable.
fn both_roles(analysis_base: &str) -> Config {
    let mut cfg = crate::pipeline::advise_test_cfg(analysis_base);
    cfg.openai_api_key = Some("image-role-key".into());
    cfg.openai_base_url = "http://127.0.0.1:1".into();
    cfg.analysis_provider = "api".into();
    cfg.analysis_api_key = Some("analysis-role-key".into());
    cfg.analysis_model = "analysis-vision-model".into();
    cfg.analysis_effort = Some("low".into());
    cfg
}

/// The error of a call that must have refused (the `Ok` types are not all
/// `Debug`, so `expect_err` is not available for every caller).
fn refused<T, E>(r: Result<T, E>, what: &str) -> E {
    match r {
        Err(e) => e,
        Ok(_) => panic!("{what}"),
    }
}

fn one_frame_request() -> VisionRequest {
    VisionRequest {
        system: None,
        instruction: "IMAGE 1 is the photo.".into(),
        frames: vec![VisionFrame { b64: "/9j/4AAQ".into(), detail: "high" }],
        schema: Some(("probe", serde_json::json!({ "type": "object" }))),
    }
}

/// On `api` the dispatcher sends the ANALYSIS role's key to the ANALYSIS
/// base URL, names the analysis model and spells the analysis tier — and the
/// image role's key and base never appear.
///
/// MUTATION: build the `Api` route from `openai_api_key` / `openai_base_url`
/// (the image role, as every vision call did before) — the request goes to
/// the dead image base, the stub never answers and this goes red.
#[test]
fn the_api_route_uses_the_analysis_roles_key_base_model_and_effort() {
    let (url, handle) = capturing_stub(responses_reply("{\"ok\":true}"));
    let cfg = both_roles(&url);
    let role = AnalysisRole::from_config(&cfg).expect("the analysis role is set up");
    let text = role.vision(&one_frame_request(), 30, "no answer").expect("the stub answers");
    assert_eq!(text, "{\"ok\":true}");
    let seen = handle.join().expect("the stub saw the call");
    assert_eq!(seen.path, "/responses", "auto starts on the Responses API");
    assert_eq!(seen.auth, "Bearer analysis-role-key");
    assert_eq!(seen.body["model"], "analysis-vision-model");
    assert_eq!(seen.body["reasoning"]["effort"], "low");
    assert_eq!(seen.body["text"]["format"]["name"], "probe");
    assert_eq!(role.secrets(), vec!["analysis-role-key"], "the parser redacts the key the call used");
}

/// The analysis role's own API style picks the family: `chat` goes straight
/// to `/chat/completions` on the analysis base.
///
/// MUTATION: parse the family from anything but `analysis_api_family` (or
/// pin `ApiFamily::Auto`) — the first POST goes to `/responses` and this goes
/// red.
#[test]
fn the_api_route_honours_the_analysis_api_style() {
    let reply = serde_json::json!({
        "choices": [{ "index": 0, "message": { "role": "assistant", "content": "{\"ok\":1}" } }]
    })
    .to_string();
    let (url, handle) = capturing_stub(reply);
    let mut cfg = both_roles(&url);
    cfg.analysis_api_family = "chat".into();
    let role = AnalysisRole::from_config(&cfg).unwrap();
    assert_eq!(role.vision(&one_frame_request(), 30, "no answer").unwrap(), "{\"ok\":1}");
    let seen = handle.join().unwrap();
    assert_eq!(seen.path, "/chat/completions");
    assert_eq!(seen.body["model"], "analysis-vision-model");
}

/// `api` without an analysis key cannot be asked, whatever the image role
/// holds: `Missing`, before any network.
///
/// MUTATION: fall back to the image key when the analysis key is absent —
/// this goes red.
#[test]
fn an_api_role_without_its_key_is_missing_even_with_an_image_key() {
    let mut cfg = both_roles("http://127.0.0.1:1");
    cfg.analysis_api_key = None;
    assert!(!cfg.analysis_ready());
    assert!(matches!(AnalysisRole::from_config(&cfg), Err(AdvisorError::Missing(_))));
}

/// Every caller that moved — the proposer, the judge, its two-develop
/// choice, the AI edit, the style prompt, retouch spot detection — asks
/// the analysis role: with ONLY an image key (the analysis role `api` with no
/// key) each reports the analysis role missing and reaches no endpoint. The
/// image base is a dead port, so a caller still reading the image role would
/// fail with a transport error instead.
///
/// MUTATION: restore any one caller's `cfg.openai_api_key` gate and
/// `post_vision(&cfg.openai_base_url, …)` call — its arm below gets a
/// transport error (or an image-key `Missing`) and this goes red.
#[test]
fn every_moved_caller_reports_the_analysis_role_missing_with_only_an_image_key() {
    let mut cfg = both_roles("http://127.0.0.1:1");
    cfg.analysis_api_key = None;
    let jpeg: &[u8] = b"\xFF\xD8\xFFjpeg";
    let is_analysis_missing = |what: &str, e: AdvisorError| match e {
        AdvisorError::Missing(m) => assert!(m.contains("analysis API key"), "{what}: {m}"),
        other => panic!("{what} did not report the analysis role missing: {other}"),
    };

    let proposer = crate::advisor::OpenAiProvider::new(&cfg);
    let meta = crate::decode::Meta {
        make: "TestCam".into(),
        model: "T1".into(),
        lens: None,
        iso: None,
        shutter: None,
        aperture: None,
        focal_length_mm: None,
        exposure_bias_ev: None,
        date_time: None,
        width: 4,
        height: 4,
        as_shot_wb_coeffs: [1.0; 4],
    };
    let hist = crate::decode::Histogram {
        luma: vec![0; 256],
        r: vec![0; 256],
        g: vec![0; 256],
        b: vec![0; 256],
        clip_black_pct: 0.0,
        clip_white_pct: 0.0,
        sample_pixels: 1,
    };
    let p = proposer.propose_planned(
        &crate::advisor::Preview { jpeg: jpeg.to_vec() },
        &meta,
        &hist,
        &Default::default(),
    );
    is_analysis_missing("the proposer", refused(p, "the proposer must not run"));

    let j = crate::advisor::judge_pair(
        &cfg,
        crate::advisor::JudgeImages { reference: jpeg, candidate: jpeg },
        crate::advisor::JudgeTask::FitMatch,
        None,
        None,
    );
    is_analysis_missing("the judge", refused(j, "the judge must not run"));

    let c = crate::advisor::judge_choice(
        &cfg,
        crate::advisor::ChoiceImages { reference: jpeg, held: jpeg, candidate: jpeg },
        None,
        None,
        None,
    );
    is_analysis_missing("the choice", refused(c, "the choice must not run"));

    let s = crate::advisor::edits::ask_edits(
        &cfg,
        &crate::advisor::edits::EditAsk {
            frame_jpeg: jpeg,
            adjusting: false,
            areas: &[],
            spans: &[],
            haze: None,
            continued: false,
            footprints: None,
            controls: "",
            modules: &[],
            mask_lines: &[],
            card: None,
            masks: &[],
            direction: None,
            adherence: crate::recipe::DirectionAdherence::new(crate::recipe::DirectionAdherence::DEFAULT),
            strength: crate::recipe::GradeStrength::default(),
            references: &[],
            shown: &[],
            named: false,
            targets: &[],
            revision: None,
        },
    );
    is_analysis_missing("the AI edit", refused(s, "the edit call must not run"));

    let d = crate::advisor::describe_style(&cfg, jpeg, jpeg);
    is_analysis_missing("the style prompt", refused(d, "the style prompt must not run"));

    let r = refused(crate::retouch::detect_spots(&cfg, jpeg), "spot detection must not run");
    let r = r.to_string();
    assert!(r.contains("analysis model is not set up"), "spot detection: {r}");
}

/// On `oauth` the dispatcher runs the `claude` CLI — here a stand-in — and
/// answers what its result event says; the image key never matters.
///
/// MUTATION: route `oauth` to `post_vision` (or refuse it as "no key") — the
/// stand-in never runs and this goes red.
#[test]
fn the_oauth_route_runs_the_claude_cli() {
    let dir = crate::test_dir("analysis-oauth-route");
    let out = dir.join("out.jsonl");
    std::fs::write(
        &out,
        "{\"type\":\"result\",\"is_error\":false,\"result\":\"\",\"structured_output\":{\"ok\":true}}\n",
    )
    .unwrap();
    let bin = crate::write_stand_in(
        &dir,
        "claude",
        &format!("@echo off\r\nfindstr \"^\" > nul\r\ntype \"{}\"\r\n", out.display()),
        &format!("cat > /dev/null\ncat \"{}\"\n", out.display()),
    );
    let mut cfg = both_roles("http://127.0.0.1:1");
    cfg.analysis_provider = "oauth".into();
    cfg.analysis_api_key = None;
    cfg.analysis_effort = None;
    cfg.claude_bin = bin;
    assert!(cfg.analysis_ready(), "the subscription path needs no key");
    let role = AnalysisRole::from_config(&cfg).expect("oauth needs no key");
    assert!(role.secrets().is_empty());
    let text = role.vision(&one_frame_request(), 30, "no answer").expect("the stand-in answers");
    assert_eq!(text, "{\"ok\":true}");
    let _ = std::fs::remove_dir_all(&dir);
}

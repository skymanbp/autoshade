//! The workshop over a loopback stub of the analysis role and fakes for the
//! renders and the segmenter — no real model call anywhere.

use super::run::{Args, Session, Tools};
use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use crate::recipe::EditRecipe;
use serde_json::{json, Value};

/// The analysis role on the stub at `url`; the image role has no key and a
/// dead base, so a call that strayed onto it fails instead of being made.
pub(super) fn stub_cfg(url: &str) -> crate::config::Config {
    crate::config::Config {
        // Fixture placeholders, not credentials: the stub only reads bodies.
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

/// A Responses-API body carrying `v` as the structured output.
pub(super) fn responses(v: Value) -> String {
    json!({ "output": [{ "content": [{ "type": "output_text", "text": v.to_string() }] }] }).to_string()
}

pub(super) fn reply(say: &str, steps: Value) -> String {
    responses(json!({"say": say, "steps": steps, "ask": null, "cannot": null}))
}

pub(super) fn frame_image() -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
        if y < 32 { image::Rgb([90 + (x / 3) as u8, 110, 150]) } else { image::Rgb([40 + (x / 4) as u8, 38, 30]) }
    }))
}

fn fixture_png(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = crate::test_dir(&format!("workshop-{tag}"));
    let path = dir.join("photo.png");
    frame_image().save(&path).expect("write the fixture PNG");
    (dir, path)
}

/// Fakes: the frame as the plate under a default develop, a sky over a
/// ground, no subject, no references, no mask cuts, renders of the frame.
fn edit_tools() -> crate::pipeline::edit::EditTools<'static> {
    crate::pipeline::edit::EditTools {
        source: Box::new(|_, _| Ok((crate::render::Plate::baked(frame_image()), EditRecipe::default()))),
        sky: Box::new(|f| Ok(image::GrayImage::from_fn(f.width(), f.height(), |_, y| image::Luma([if y < f.height() / 2 { 255 } else { 0 }])))),
        subject: Box::new(|_| anyhow::bail!("no subject in these tests")),
        reference: Box::new(|_| anyhow::bail!("no references in these tests")),
        masks: Box::new(|_, _| None),
        render: Box::new(|_, r| Ok(crate::render::develop_preview(&frame_image(), r))),
        dump: None,
    }
}

/// Two-photo tools that answer nothing: every block refuses as unreadable,
/// every stack is compatible, and a bench photo's picture is the frame.
pub(super) fn pair_tools() -> super::run::pair::PairTools<'static> {
    super::run::pair::PairTools {
        measure: Box::new(|_| Err(crate::pair::Refusal::Unreadable { photo: "B".into(), why: "no two-photo tools in this test".into() }.into())),
        composite: Box::new(|_| Err(crate::pair::Refusal::Unreadable { photo: "B".into(), why: "no two-photo tools in this test".into() }.into())),
        stack_check: Box::new(|_, _, _| Ok(())),
        picture: Box::new(|_| {
            let mut out = Vec::new();
            frame_image().to_rgb8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)?;
            Ok(out)
        }),
    }
}

pub(super) fn tools() -> Tools<'static> {
    Tools {
        frame: Box::new(|_, r| {
            let mut out = Vec::new();
            crate::render::develop_preview(&frame_image(), r).to_rgb8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)?;
            Ok(out)
        }),
        start: Box::new(|_| Ok(EditRecipe::default())),
        edit: edit_tools(),
        pair: pair_tools(),
        sink: crate::diag::silent(),
    }
}

/// One example of every step, in [`STEP_NAMES`] order.
fn every_step() -> Vec<Step> {
    vec![
        Step::Adjust { direction: "warmer, and a darker sky".into(), from: Start::Current, refine: false, refs: Vec::new() },
        Step::Set { values: vec![SetValue { control: "sharpening".into(), value: 40.0 }] },
        Step::Frame { crop: Some(Region { left: 0.1, top: 0.1, right: 0.9, bottom: 0.9 }), aspect: None, straighten_deg: Some(1.5), turn: Some(-1) },
        Step::Denoise {},
        Step::Stack { kind: StackWord::Hdr, frames: vec!["B".into()], tripod: true },
        Step::Measure { other: "B".into(), areas: vec![Area::Sky, Area::Ground] },
        Step::Composite { other: "B".into(), area: Area::Ground, light: true, grain: true, dehaze: false, fill: vec!["C".into()] },
        Step::Heal { auto: true },
        Step::Fill { target: FillTarget::Box, prompt: None, refs: Vec::new() },
        Step::Reimagine { prompt: "as a film still".into(), refs: Vec::new() },
        Step::Fit {},
        Step::Export { format: Some(Format::Jpeg), long_edge: Some(2048), quality: Some(90) },
        Step::Save {},
        Step::Undo { n: 1 },
        Step::Redo { n: 2 },
        Step::UseCard { name: "Original".into() },
        Step::Reset {},
        Step::Each { over: Over::Bench, steps: vec![Step::Look {}, Step::Save {}] },
        Step::MakeTool {
            name: "glow".into(),
            title: "Soft glow".into(),
            description: "A soft glow over the highlights.".into(),
            params: vec![crate::custom::Param { name: "strength".into(), title: "Strength".into(), lo: 0.0, hi: 1.0, default: 0.5, ..Default::default() }],
            script: "halo = blur(max(src - 0.5, 0), 30)\nout = src + strength * halo".into(),
            replace: false,
        },
        Step::Tool { name: "glow".into(), values: vec![super::ToolValue { param: "strength".into(), value: 0.8 }], area: Area::Sky },
        Step::DropTool { name: "glow".into() },
    ]
}

/// Every step goes to JSON and back unchanged, its JSON carries exactly the
/// fields its schema variant requires, and the schema has one variant per
/// step. Catches: a serde rename the schema did not follow (the model would
/// be told one field name and the parser read another), or a step added to
/// the enum but not to the schema (or the other way round).
#[test]
fn every_step_round_trips_and_matches_its_schema_variant() {
    let schema = step_schema();
    let variants = schema["anyOf"].as_array().expect("an anyOf of step objects");
    assert_eq!(variants.len(), STEP_NAMES.len());
    let steps = every_step();
    assert_eq!(steps.iter().map(Step::name).collect::<Vec<_>>(), STEP_NAMES, "one example per step, in schema order");
    for (step, variant) in steps.iter().zip(variants) {
        let v = serde_json::to_value(step).unwrap();
        let back: Step = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(&back, step);
        assert_eq!(variant["properties"]["step"]["enum"], json!([step.name()]));
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        let mut required: Vec<&str> = variant["required"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
        keys.sort_unstable();
        required.sort_unstable();
        assert_eq!(keys, required, "{}: serde's fields are the schema's", step.name());
        assert_eq!(variant["additionalProperties"], json!(false));
        assert!(step.refusal().is_none(), "{}: the example is runnable", step.name());
    }
    // The reply parses back through the strict parser whole.
    let text = json!({"say": "ok", "steps": steps, "ask": null, "cannot": null}).to_string();
    assert_eq!(parse_reply(&text, &[]).unwrap().steps, every_step());
}

/// The parser refuses what the program cannot run. Catches: a parser that
/// skips an unknown step or field (the model's intent silently dropped), a
/// `set` that takes any name (an edit-set or engine-only control written
/// past its owner), or one that takes any value (a value past the control's
/// band reaching the render).
#[test]
fn the_reply_parser_refuses_unknown_steps_controls_and_out_of_range_values() {
    let parse = |steps: Value| parse_reply(&json!({"say": "", "steps": steps, "ask": null, "cannot": null}).to_string(), &[]);
    let (lo, hi) = settable("sharpening").expect("sharpening is a set control");
    assert!(parse(json!([{"step": "teleport"}])).is_err(), "an unknown step");
    assert!(parse(json!([{"step": "denoise", "strength": 1}])).is_err(), "an unknown field");
    assert!(parse(json!([{"step": "adjust", "direction": "warmer", "from": "current"}])).is_err(), "a missing field");
    assert!(parse(json!([{"step": "set", "values": [{"control": "exposure_ev", "value": 1}]}])).is_err(), "an edit-set control");
    assert!(parse(json!([{"step": "set", "values": [{"control": "no_such_control", "value": 1}]}])).is_err(), "an unknown control");
    assert!(parse(json!([{"step": "set", "values": [{"control": "sharpening", "value": hi + 1.0}]}])).is_err(), "above the band");
    assert!(parse(json!([{"step": "set", "values": [{"control": "sharpening", "value": lo - 1.0}]}])).is_err(), "below the band");
    assert!(parse(json!([{"step": "frame", "crop": null, "aspect": "wide", "straighten_deg": null, "turn": null}])).is_err(), "a bad aspect");
    assert!(parse(json!([{"step": "undo", "n": 0}])).is_err(), "a zero history walk");
    assert!(parse_reply(&json!({"say": "", "steps": [], "ask": null, "cannot": null, "extra": 1}).to_string(), &[]).is_err(), "an unknown reply field");
    assert!(parse(json!([{"step": "set", "values": [{"control": "sharpening", "value": (lo + hi) / 2.0}]}])).is_ok(), "the positive control");
    // Every control the schema offers `set` is one `settable` accepts, and
    // none of them belongs to the AI edit.
    let edit_set = crate::advisor::edits::global_names();
    for (name, _) in settable_controls() {
        assert!(!edit_set.iter().any(|n| n == name), "{name} is the edit's");
    }
}

/// The weight of every step, decided here once. Catches: a step added to
/// the schema without a row here (the count fails), or a weight changed
/// without this table changing with it — a paid, slow or new-master step
/// running without the user's confirmation.
#[test]
fn every_step_has_its_weight_decided() {
    use Weight::{Confirm, Direct};
    let table: [(&str, Weight); 21] = [
        ("adjust", Direct),
        ("set", Direct),
        ("frame", Direct),
        ("denoise", Confirm),
        ("stack", Confirm),
        ("measure", Direct),
        ("composite", Confirm),
        ("heal", Confirm),
        ("fill", Confirm),
        ("reimagine", Confirm),
        ("fit", Confirm),
        ("export", Direct),
        ("save", Direct),
        ("undo", Direct),
        ("redo", Direct),
        ("use_card", Direct),
        ("reset", Direct),
        ("each", Confirm),
        ("make_tool", Direct),
        ("tool", Confirm),
        ("drop_tool", Confirm),
    ];
    assert_eq!(table.map(|(n, _)| n), STEP_NAMES, "one weight decision per step");
    for (step, (name, weight)) in every_step().iter().zip(table) {
        assert_eq!((step.name(), step.weight()), (name, weight));
    }
    // The judged loop is the one adjust that waits.
    let refine = Step::Adjust { direction: "warmer".into(), from: Start::Current, refine: true, refs: Vec::new() };
    assert_eq!(refine.weight(), Confirm);
    assert_eq!(refine.paid_calls_at_most().analysis, crate::pipeline::EDIT_MAX_CALLS as u64);
    // The two-photo steps run on this computer: no paid call either way.
    for step in every_step().iter().filter(|s| matches!(s, Step::Measure { .. } | Step::Composite { .. } | Step::Stack { .. })) {
        assert_eq!(step.paid_calls_at_most(), Spend::default(), "{}", step.name());
    }
}

/// The transcript keeps the newest lines within its bound and says what it
/// left out. Catches: a rendering that keeps the OLDEST lines (the planner
/// would not see what was just said) or grows past the bound.
#[test]
fn the_transcript_stays_within_its_bound_and_keeps_the_newest_lines() {
    let mut t = Transcript::new();
    for i in 0..300 {
        t.user(&format!("message number {i} {}", "x".repeat(40)));
    }
    t.outcome(&Step::Save {}, &Outcome::done(crate::rationale::Note::new(keys::SAVED, Vec::new()), json!({"path": "p"})));
    let text = t.render(1_000);
    assert!(text.len() <= 1_000, "{} bytes", text.len());
    assert!(text.contains("message number 299"), "the newest user line is kept");
    assert!(text.ends_with("step {\"step\":\"save\"}: done — Saved. {\"path\":\"p\"}"), "the newest line is last: {text}");
    assert!(!text.contains("message number 0 "), "the oldest is the one left out");
    assert!(text.starts_with('(') && text.contains("left out"), "what was left out is said");
    assert!(t.render(1_000_000).lines().count() == 301, "everything fits a big bound, with no marker");
}

/// A turn runs its DIRECT steps and stops before the first CONFIRM one,
/// which waits with the rest; with `yes` false nothing CONFIRM runs and only
/// the planner call is spent. Catches: a CONFIRM step run without the
/// user's confirmation, a DIRECT step held back, or a re-plan after a turn
/// that went well (the second request would fail on the closed stub).
#[test]
fn a_turn_runs_the_direct_steps_and_holds_the_confirm_ones() {
    let steps = json!([
        {"step": "set", "values": [{"control": "sharpening", "value": 40}]},
        {"step": "frame", "crop": null, "aspect": null, "straighten_deg": null, "turn": 1},
        {"step": "denoise"},
        {"step": "save"}
    ]);
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", reply("Sharper, turned, then a cleaner card.", steps))]);
    let (dir, png) = fixture_png("direct-confirm");
    let mut s = Session::with(&png, Vec::new(), EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools(), "sharpen it, turn it right, and clean the noise", false, &Cancel::new());
    join_stub(handle);
    assert_eq!(t.planner_calls, 1);
    assert_eq!(seen.lock().unwrap().len(), 1);
    assert_eq!(t.ran.iter().map(|(st, o)| (st.name(), o.ok)).collect::<Vec<_>>(), [("set", true), ("frame", true)]);
    assert_eq!(t.waiting.iter().map(Step::name).collect::<Vec<_>>(), ["denoise", "save"], "the CONFIRM step and everything after it wait");
    assert_eq!(s.card().recipe.sharpening, 40.0);
    assert_eq!(s.card().recipe.quarter_turns, 1);
    assert_eq!(s.cards.len(), 1, "no master was made");
    assert_eq!(t.spend, Spend { analysis: 1, image: 0 }, "the ledger counts the one request sent");
    assert!(t.closing.iter().any(|l| l.contains("denoise")), "the waiting steps are said: {:?}", t.closing);
    // The planner was shown the state and the controls `set` may change.
    let body = &seen.lock().unwrap()[0];
    assert!(body.contains("workshop_reply") && body.contains("sharpening"), "the reply schema and the controls ride the request");
    let _ = std::fs::remove_dir_all(dir);
}

/// A turn on a two-layer card that comes in with its BASE layer in focus: `set`
/// moves the manual layer and leaves the base as it was, the planner is never
/// told of a nested layer, and the exported file is the picture of both (the
/// manual layer's Saturation -100 over the base: grey).
///
/// MUTATION: hand the session the develop as it was stored, in `Session::with`
/// and in `execute` (the base is sharpened); rebuild the card from the top
/// level's controls in `set` (the base is gone); print the recipe's JSON in the
/// planner's request.
#[test]
fn a_turn_on_a_two_layer_card_keeps_and_exports_both_layers() {
    let steps = json!([
        {"step": "set", "values": [{"control": "sharpening", "value": 25}]},
        {"step": "export", "format": "png", "long_edge": null, "quality": null}
    ]);
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", reply("Sharper, and a copy.", steps))]);
    let (dir, png) = fixture_png("two-layer");
    let base = EditRecipe { exposure_ev: 0.2, ..EditRecipe::default() };
    let manual = Some(Box::new(EditRecipe { saturation: -100.0, ..EditRecipe::default() }));
    let card = EditRecipe { manual_layer: manual, ..base.clone() };
    let mut s = Session::with(&png, Vec::new(), card);
    let t = s.turn(&stub_cfg(&url), &tools(), "sharpen it, then export", false, &Cancel::new());
    join_stub(handle);
    assert_eq!(t.ran.iter().map(|(st, o)| (st.name(), o.ok)).collect::<Vec<_>>(), [("set", true), ("export", true)]);
    let r = &s.card().recipe;
    assert_eq!((r.saturation, r.sharpening), (-100.0, 25.0), "the manual layer moved");
    assert_eq!((r.base_layer.as_deref(), &r.manual_layer), (Some(&base), &None), "the base layer stands");
    for body in seen.lock().unwrap().iter() {
        assert!(!body.contains("base_layer") && !body.contains("manual_layer"), "the planner's request spells a nested layer: {body}");
    }
    let out = std::path::PathBuf::from(t.ran[1].1.facts["path"].as_str().expect("the export's path"));
    let img = image::open(&out).expect("the export is a picture").to_rgb8();
    assert!(img.pixels().all(|p| p.0[0] == p.0[1] && p.0[1] == p.0[2]), "the manual layer is in the file");
    let _ = std::fs::remove_file(out);
    let _ = std::fs::remove_dir_all(dir);
}

/// A `set` of 0 is a 0 in the picture, on every control `set` may change whose
/// default is another number: it is stated (`explicit_zero`), as a slider
/// dragged there states it, and a `set` to the default takes the statement
/// back. A control that has no 0 (Sharpening's Radius, the vignette's Style)
/// takes one as nothing said: a stated one would leave in the .xmp as a style
/// no Lightroom has. Sharpening has a default of its own only over a RAW: over
/// a baked photo 0 is simply no value, and 40 is one. Through the session's own
/// step, on a photo whose name says RAW and on one whose does not, and in the
/// manual layer of the first.
///
/// MUTATIONS THIS CATCHES: write the bare number (a 0 renders at Lightroom's
/// 40); state the 0 of a control that has none; ask the file alone, not the
/// layer, whether the source is a RAW.
#[test]
fn a_set_to_zero_is_a_stated_zero() {
    use crate::recipe::{COMPANIONS_WITHOUT_A_ZERO, LR_COMPANION_DEFAULTS};
    let one = |control: &str, value: f32| vec![SetValue { control: control.into(), value }];
    let fresh = EditRecipe::default();
    let named: Vec<(&str, f32)> = LR_COMPANION_DEFAULTS.into_iter().filter(|(n, _)| *n != "sharpening" && settable(n).is_some()).collect();
    assert!(named.iter().any(|(n, _)| COMPANIONS_WITHOUT_A_ZERO.contains(n)), "premise: `set` may name one that has no 0: {named:?}");
    for (name, default) in COMPANIONS_WITHOUT_A_ZERO.map(|n| LR_COMPANION_DEFAULTS.into_iter().find(|(d, _)| *d == n).unwrap()) {
        let two = with_values(&fresh, &one(name, 2.0), true).unwrap();
        assert_eq!(two.resolved(name), 2.0, "{name}");
        for from in [&fresh, &two] {
            let zero = with_values(from, &one(name, 0.0), true).unwrap();
            assert_eq!((&zero, zero.resolved(name)), (&fresh, default), "{name}: a 0 there says nothing");
        }
    }
    for (name, default) in named.into_iter().filter(|(n, _)| !COMPANIONS_WITHOUT_A_ZERO.contains(n)) {
        let zero = with_values(&fresh, &one(name, 0.0), true).unwrap();
        assert_eq!((zero.resolved(name), zero.explicit_zero.as_slice()), (0.0, &[name.to_string()][..]), "{name}");
        assert_eq!(with_values(&zero, &one(name, default), true).unwrap(), fresh, "{name}: back to its default");
        assert_eq!(with_values(&zero, &one(name, 2.0), true).unwrap().explicit_zero, Vec::<String>::new(), "{name}: another value");
    }

    let (dir, png) = fixture_png("set-zero");
    let raw = dir.join("photo.ARW"); // is_raw goes by the name, and nothing here decodes it
    std::fs::copy(&png, &raw).unwrap();
    let mut over = EditRecipe { exposure_ev: 0.2, ..EditRecipe::default() };
    over.push_down();
    for (what, photo, card, [at_0, at_40]) in [
        ("a RAW", &raw, EditRecipe::default(), [(0.0, 1), (0.0, 0)]),
        ("a baked photo", &png, EditRecipe::default(), [(0.0, 0), (40.0, 0)]),
        ("the manual layer over a RAW", &raw, over, [(0.0, 0), (40.0, 0)]),
    ] {
        for (value, (stored, stated)) in [(0.0, at_0), (40.0, at_40)] {
            let steps = json!([{"step": "set", "values": [{"control": "sharpening", "value": value}]}]);
            let (url, _, handle) = stub_endpoint(vec![(200, "application/json", reply("Done.", steps))]);
            let mut s = Session::with(photo, Vec::new(), card.clone());
            let t = s.turn(&stub_cfg(&url), &tools(), "no sharpening", false, &Cancel::new());
            join_stub(handle);
            assert_eq!(t.ran.iter().map(|(st, o)| (st.name(), o.ok)).collect::<Vec<_>>(), [("set", true)], "{what}");
            let r = &s.card().recipe;
            assert_eq!((r.sharpening, r.explicit_zero.len()), (stored, stated), "{what}, {value}");
            let raw_layer = what == "a RAW";
            assert_eq!(r.capture_sharpening(raw_layer), value, "{what}: the layer's own Sharpening is what was asked for");
            assert_eq!(r.base_layer, card.base_layer, "{what}: the base is not touched");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A `set` on a two-layer card writes the manual layer, which cannot take off
/// what the base layer applies, so the step says which of its controls the base
/// still has and at what value: in the closing text, in the conversation the
/// planner reads next, and nowhere else. The base over a RAW has the RAW's own
/// Sharpening until it is told otherwise; a control the base does not use, a
/// setting the whole card shares, and a card with one develop say nothing.
///
/// MUTATIONS THIS CATCHES: leave the caveat out of the step; compare the bare
/// numbers (the RAW's 40 is not named); ask it of the card's shared settings'
/// top-level value; say it on a one-layer card.
#[test]
fn a_set_over_a_base_layer_says_what_the_base_still_applies() {
    let (dir, png) = fixture_png("set-base-keeps");
    let raw = dir.join("photo.ARW"); // is_raw goes by the name, and nothing here decodes it
    std::fs::copy(&png, &raw).unwrap();
    let under = |base: EditRecipe| {
        let mut r = base;
        r.push_down();
        r
    };
    let look = EditRecipe { exposure_ev: 0.2, ..EditRecipe::default() };
    let mut told_0 = look.clone();
    told_0.set_resolved("sharpening", 0.0);
    let smoothed = EditRecipe { noise_reduction: 30.0, grain_size: 60.0, ..EditRecipe::default() };
    let names = ["sharpening", "noise_reduction", "grain_size"];
    assert!(names.iter().all(|n| settable(n).is_some()), "premise: a `set` may name each");
    for (what, photo, card, kept) in [
        ("one layer over a RAW", &raw, look.clone(), None),
        ("over a RAW", &raw, under(look.clone()), Some("sharpening (40)")),
        ("over a RAW whose base said 0", &raw, under(told_0), None),
        ("over a baked photo", &png, under(look), None),
        ("over a noise reduction", &png, under(smoothed.clone()), Some("noise_reduction (30)")),
        ("over both", &raw, under(smoothed), Some("sharpening (40), noise_reduction (30)")),
    ] {
        let values: Vec<Value> = names.iter().map(|n| json!({"control": n, "value": 0})).collect();
        let steps = json!([{"step": "set", "values": values}]);
        let (url, _, handle) = stub_endpoint(vec![(200, "application/json", reply("Done.", steps))]);
        let mut s = Session::with(photo, Vec::new(), card);
        let t = s.turn(&stub_cfg(&url), &tools(), "no sharpening, no noise reduction", false, &Cancel::new());
        join_stub(handle);
        assert!(t.ran.iter().all(|(_, o)| o.ok) && t.ran.len() == 1, "{what}: {:?}", t.closing);
        let said: Vec<&String> = t.closing.iter().filter(|l| l.contains("base layer")).collect();
        let conversation = s.transcript.render(1 << 20);
        match kept {
            Some(k) => {
                let want = format!("The base layer keeps its own {k}: ");
                assert!(said.len() == 1 && said[0].starts_with(&want), "{what}: {said:?}");
                assert!(conversation.contains(&want), "{what}: {conversation}");
            }
            None => assert!(said.is_empty() && !conversation.contains("base layer"), "{what}: {said:?} {conversation}"),
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The CLI's production picture of a BAKED photo — a PNG here — is made,
/// at the advisor's edge or under it. Catches: the frame drawn with the
/// RAW-only render, which refuses every JPEG and PNG, so the command could
/// not show the planner the photograph at all.
#[test]
fn the_production_frame_of_a_baked_photo_is_made() {
    let (dir, png) = fixture_png("baked-frame");
    let cfg = stub_cfg("http://127.0.0.1:1");
    let tools = Tools::production(&cfg, crate::diag::silent());
    let jpeg = (tools.frame)(&png, &EditRecipe { exposure_ev: 0.5, ..EditRecipe::default() }).expect("the picture of a PNG is made");
    let img = image::load_from_memory(&jpeg).expect("a JPEG");
    assert_eq!((img.width(), img.height()), (96, 64), "a small photo is not enlarged");
    let _ = std::fs::remove_dir_all(dir);
}

/// The edit replies of one adjust: one global exposure change.
fn edits_reply() -> String {
    responses(json!({
        "look": "a brighter evening", "guides": [], "global": [{"control": "exposure_ev", "value": 0.5}],
        "curves": [], "masks": [], "expect": [], "departures": []
    }))
}

fn accepted_check() -> String {
    responses(json!({
        "carried_out": 90, "technical_ok": true, "defects": null, "score": 90, "decision": "accept",
        "critique": "the evening is brighter", "hint": null, "hint_points": [], "better_than_first": null
    }))
}

/// `adjust` without refine is ONE edit-model call and no check; with
/// refine it goes through the judged loop (the edit, then its instruction
/// check). Catches: the refine flag not reaching `produce_develop`'s judge
/// switch either way — a paid check on every chat sentence, or a Refine that
/// never checks.
#[test]
fn adjust_is_one_unjudged_pass_and_refine_runs_the_judged_loop() {
    let (dir, png) = fixture_png("adjust");
    for refine in [false, true] {
        let script = if refine { vec![edits_reply(), accepted_check()] } else { vec![edits_reply()] };
        let (url, seen, handle) = stub_endpoint(script.into_iter().map(|b| (200, "application/json", b)).collect());
        let mut s = Session::with(&png, Vec::new(), EditRecipe::default());
        let ledger = Ledger::new();
        let o = ledger.scope(|| s.execute(&stub_cfg(&url), &tools(), &Step::Adjust { direction: "brighter".into(), from: Start::Current, refine, refs: Vec::new() }));
        join_stub(handle);
        let bodies = seen.lock().unwrap().clone();
        assert!(o.ok, "{:?}", o.note);
        assert!(bodies[0].contains("control_edits"), "the first call is the edit");
        if refine {
            assert_eq!(bodies.len(), 2, "the edit and its check");
            assert!(bodies[1].contains("instruction_judgement"), "the second call is the check");
            assert_eq!(o.note.key, keys::ADJUSTED_CHECKED);
        } else {
            assert_eq!(bodies.len(), 1, "one pass, no check");
            assert_eq!(o.note.key, keys::ADJUSTED);
        }
        assert_eq!(ledger.snapshot().analysis, bodies.len() as u64, "the ledger counts exactly what the stub received");
        assert!(s.card().recipe.exposure_ev > 0.0, "the edit landed on the card");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A failing step sends the turn back to the planner, which may change
/// route; a reply that keeps failing stops at the cap with the line that
/// says so. Catches: no re-plan (the model never hears of the failure), or
/// an uncapped loop spending a call per failure.
#[test]
fn a_failed_step_is_planned_again_up_to_the_cap() {
    let bad = || reply("Switching.", json!([{"step": "use_card", "name": "Nowhere"}]));
    // Fails once, then the planner answers in words: two calls.
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", bad()), (200, "application/json", reply("There is only the original.", json!([])))]);
    let (dir, png) = fixture_png("replan");
    let mut s = Session::with(&png, Vec::new(), EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools(), "go to the other card", false, &Cancel::new());
    join_stub(handle);
    assert_eq!((t.planner_calls, seen.lock().unwrap().len()), (2, 2));
    assert!(seen.lock().unwrap()[1].contains("Nowhere"), "the re-plan reads the failed step in the conversation");
    // Fails every time: the cap.
    let (url, seen, handle) = stub_endpoint((0..TURN_MAX_PLANNER_CALLS).map(|_| (200, "application/json", bad())).collect());
    let t = s.turn(&stub_cfg(&url), &tools(), "go to the other card", false, &Cancel::new());
    join_stub(handle);
    assert_eq!((t.planner_calls, seen.lock().unwrap().len()), (TURN_MAX_PLANNER_CALLS, TURN_MAX_PLANNER_CALLS));
    assert!(t.closing.iter().any(|l| *l == english(&crate::rationale::Note::plain(keys::CALLS_USED_UP))), "{:?}", t.closing);
    // A reply the parser refuses is planned again too, within the cap.
    let (url, seen, handle) = stub_endpoint(vec![
        (200, "application/json", reply("?", json!([{"step": "teleport"}]))),
        (200, "application/json", reply("Done in words.", json!([]))),
    ]);
    let t = s.turn(&stub_cfg(&url), &tools(), "do the thing", false, &Cancel::new());
    join_stub(handle);
    assert_eq!((t.planner_calls, seen.lock().unwrap().len()), (2, 2));
    let _ = std::fs::remove_dir_all(dir);
}

/// A cancel raised before the turn starts no request; one raised between
/// two planner calls starts no second. Catches: a check missing before the
/// planner call, or one that only the first call makes.
#[test]
fn a_cancel_before_or_between_calls_starts_no_further_request() {
    let (dir, png) = fixture_png("cancel");
    let (url, seen, handle) = stub_endpoint(Vec::new());
    let cancel = Cancel::new();
    cancel.cancel();
    let mut s = Session::with(&png, Vec::new(), EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools(), "anything", false, &cancel);
    drop(handle);
    assert!(t.stopped);
    assert_eq!((seen.lock().unwrap().len(), t.spend.total()), (0, 0));

    // Raised while the second call's canvas picture is made — the third
    // frame drawn, after the first call's canvas and opened pictures.
    let bad = reply("Switching.", json!([{"step": "use_card", "name": "Nowhere"}]));
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", bad.clone()), (200, "application/json", bad)]);
    let cancel = Cancel::new();
    let frames = std::sync::atomic::AtomicUsize::new(0);
    let mut t2 = tools();
    let raise = cancel.clone();
    let base = std::mem::replace(&mut t2.frame, Box::new(|_, _| Ok(Vec::new())));
    let frames = std::sync::Arc::new(frames);
    let counter = std::sync::Arc::clone(&frames);
    t2.frame = Box::new(move |p, r| {
        if counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 2 {
            raise.cancel();
        }
        base(p, r)
    });
    let t = s.turn(&stub_cfg(&url), &t2, "go to the other card", false, &cancel);
    assert!(t.stopped);
    assert_eq!(seen.lock().unwrap().len(), 1, "no second request after the cancel");
    assert_eq!(t.spend.analysis, 1);
    drop(handle);
    let _ = std::fs::remove_dir_all(dir);
}

/// A cancel raised while the `claude` CLI child runs KILLS it: the planner
/// returns `Cancelled` long before the slow child would have finished, and
/// the spawn was counted once. Catches: a child left running (and billing)
/// after the stop, or a cancel only checked between calls.
#[test]
fn a_cancel_kills_a_slow_claude_child() {
    let dir = crate::test_dir("workshop-slow-claude");
    let bin = crate::write_stand_in(&dir, "claude", "@echo off\r\nping -n 60 127.0.0.1 > nul\r\n", "sleep 60\n");
    let cfg = crate::config::Config { analysis_provider: "oauth".into(), analysis_model: "test-model".into(), analysis_api_key: None, claude_bin: bin, ..stub_cfg("http://127.0.0.1:1") };
    let recipe = EditRecipe::default();
    let view = View { language: "English", card: "Original", recipe: &recipe, cards: &["Original".to_string()], bench: &[], canvas: "A", region: None, undo: 0, redo: 0, modules: None, unpictured: &[] };
    let cancel = Cancel::new();
    let raise = cancel.clone();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        raise.cancel();
    });
    let ledger = Ledger::new();
    let started = std::time::Instant::now();
    let got = ledger.scope(|| plan(&cfg, &view, &Transcript::new(), "brighter", &[], &cancel));
    let took = started.elapsed();
    stopper.join().unwrap();
    assert!(matches!(got, Err(crate::advisor::AdvisorError::Cancelled)), "{got:?}");
    assert!(took < std::time::Duration::from_secs(20), "the child was killed, not waited out: {took:?}");
    assert_eq!(ledger.snapshot(), Spend { analysis: 1, image: 0 }, "the one spawn is counted");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The planner's texts keep the prompt-hygiene rules: the
/// user's words go in as written, the reply's language is named, and
/// nothing tells the model to change less or leave it to the program.
/// Catches: a prompt that grows a restraint sentence, a request that drops
/// the user's message or the language, or one that names A as the canvas
/// photo whatever the window put there.
#[test]
fn the_planner_prompt_carries_the_message_and_no_restraint() {
    let recipe = EditRecipe::default();
    let cards = ["Original".to_string()];
    let bench = [
        BenchPhoto { label: "A".into(), raw: true, width: 6000, height: 4000 },
        BenchPhoto { label: "B".into(), raw: false, width: 3000, height: 2000 },
    ];
    let view = View { language: "Simplified Chinese", card: "Original", recipe: &recipe, cards: &cards, bench: &bench, canvas: "B", region: None, undo: 0, redo: 0, modules: None, unpictured: &[] };
    let (system, text) = super::planner::request_text(&view, &Transcript::new(), "把天空压暗一点");
    assert!(text.contains("把天空压暗一点") && text.contains("Simplified Chinese"));
    // The label on the canvas is the one the request names, not a fixed A.
    assert!(text.contains("The photograph on the canvas is B."), "{text}");
    let all = format!("{system}\n{text}").to_lowercase();
    for banned in ["subtle", "less is more", "leave it to", "be conservative", "small change", "restrain"] {
        assert!(!all.contains(banned), "\"{banned}\" in the planner prompt");
    }
    // With the modules switch off the three module steps are neither
    // described nor offered; on, they are, with the saved modules.
    for name in STEP_NAMES.iter().filter(|n| !super::step::MODULE_STEPS.contains(n)) {
        assert!(system.contains(&format!("- {name}")) || system.contains(name), "{name} is described");
    }
    assert!(!system.contains("make_tool") && !text.contains("MODULES"), "the switch is off");
    let lines = ["glow — \"A soft glow.\"; parameters strength 0..1 (default 0.5)".to_string()];
    let on = View { modules: Some(&lines), ..view };
    let (system, text) = super::planner::request_text(&on, &Transcript::new(), "make me a glow");
    for name in super::step::MODULE_STEPS {
        assert!(system.contains(&format!("- {name}")), "{name} is described");
    }
    assert!(system.contains("as the area comes cut; blur it to soften the edge"), "the area is not feathered by the program");
    assert!(text.contains("MODULES: glow — "), "{text}");
}

/// The CLI end to end on a synthetic photo with the stub: one message, the
/// DIRECT steps run (a set and an export to the delivery folder), the
/// CONFIRM step listed and not run, and the ledger printed. Catches: the
/// command running a CONFIRM step without `--yes`, an export that writes
/// nothing, or a ledger line that does not count the planner's request.
#[test]
fn the_workshop_command_runs_a_conversation_end_to_end() {
    let (dir, png) = fixture_png("cli");
    let steps = json!([
        {"step": "set", "values": [{"control": "sharpening", "value": 25}]},
        {"step": "export", "format": "png", "long_edge": 48, "quality": null},
        {"step": "reimagine", "prompt": "as a painting"}
    ]);
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", reply("Sharper, a copy for you, then a painting.", steps))]);
    let cfg = stub_cfg(&url);
    let says = vec!["sharpen it, export a small copy, then make it a painting".to_string()];
    let mut out = Vec::new();
    let args = Args { photo: &png, says: &says, bench: &[], yes: false, region: None, folder: None, modules: false, plug_ins: false };
    super::run::cli(&cfg, &tools(), &args, &mut out).expect("the conversation runs");
    join_stub(handle);
    let text = String::from_utf8(out).unwrap();
    assert_eq!(seen.lock().unwrap().len(), 1);
    assert!(text.contains("ran set: ok"), "{text}");
    assert!(text.contains("ran export: ok"), "{text}");
    assert!(text.contains("waiting (run again with --yes to do them): reimagine"), "{text}");
    assert!(!text.contains("ran reimagine"), "{text}");
    assert!(text.contains("1 planner call(s), 1 analysis + 0 image request(s)"), "{text}");
    let exported = text.lines().find_map(|l| l.split("Exported to ").nth(1)).map(|p| std::path::PathBuf::from(p.trim_end_matches('.'))).expect("the export's path is said");
    let img = image::open(&exported).expect("the export is a picture");
    assert_eq!(img.width().max(img.height()), 48, "at the asked long edge");
    let _ = std::fs::remove_file(exported);
    let _ = std::fs::remove_dir_all(dir);
}

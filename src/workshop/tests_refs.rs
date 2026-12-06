//! Reference photos in `refs` (an adjust, a fill, a reimagine), headless:
//! the schema and the refusals, the picture of a bench photo as the
//! photographer knows it, an adjust after B and a reimagine after B over
//! loopback stubs — no real model call — and the two bench defects: a photo
//! with no picture is named, and a size is the frame's or said unknown.

use std::path::PathBuf;

use super::refs::{rendition, Held, RefPhoto};
use super::run::Session;
use super::tests::{frame_image, reply, stub_cfg, tools};
use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use crate::recipe::EditRecipe;
use serde_json::{json, Value};

/// Photo A (the canvas) and photo B, two synthetic PNGs of their own.
fn two(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = crate::test_dir(&format!("workshop-refs-{tag}"));
    let (a, b) = (dir.join("a.png"), dir.join("b.png"));
    frame_image().save(&a).unwrap();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, _| image::Rgb([200, 120 + (x / 2) as u8, 60]))).save(&b).unwrap();
    (dir, a, b)
}

fn parse(steps: Value) -> Result<Reply, crate::advisor::AdvisorError> {
    parse_reply(&json!({"say": "", "steps": steps, "ask": null, "cannot": null}).to_string(), &[])
}

fn mean_l(img: &image::DynamicImage) -> f32 {
    let lab = crate::advisor::look::lab_of_image(&img.to_rgb8());
    lab.iter().map(|p| p[0]).sum::<f32>() / lab.len() as f32
}

/// `refs` may be left out (a reply written before it parses as before), it
/// is offered on the three steps and required by their strict schema, and
/// the photos it names are the step's named photos.
///
/// MUTATION: drop `#[serde(default)]` — the reply without the field is
/// refused; leave refs out of `photos` — the named assertion goes red.
#[test]
fn refs_are_optional_offered_on_three_steps_and_named() {
    let r = parse(json!([{"step": "adjust", "direction": "warmer", "from": "current", "refine": false}])).expect("a reply without refs");
    assert_eq!(r.steps[0].refs(), &[] as &[String]);
    let r = parse(json!([{"step": "fill", "target": "sky", "prompt": "the sky of B", "refs": ["b"]}])).unwrap();
    assert_eq!(r.steps[0].photos(), ["B"]);
    let schema = step_schema();
    for v in schema["anyOf"].as_array().unwrap() {
        let name = v["properties"]["step"]["enum"][0].as_str().unwrap();
        let required = v["required"].as_array().unwrap().iter().any(|k| k == "refs");
        assert_eq!(required, ["adjust", "fill", "reimagine"].contains(&name), "{name}");
    }
}

/// What a step's refs cannot be is refused with a reason the planner can
/// read: more than the step takes, one photo twice, refs inside an each,
/// the canvas photo itself, a label not on the bench.
#[test]
fn refs_that_cannot_be_run_are_refused_plainly() {
    let why = |steps: Value| parse(steps).expect_err("refused").to_string();
    assert!(why(json!([{"step": "adjust", "direction": "x", "from": "current", "refine": false, "refs": ["B", "C", "D", "E"]}])).contains("an adjust may name at most 3 reference photos in refs"));
    assert!(why(json!([{"step": "fill", "target": "sky", "prompt": "x", "refs": ["B", "C"]}])).contains("a fill may name at most one reference photo in refs"));
    assert!(why(json!([{"step": "reimagine", "prompt": "x", "refs": ["B", "C"]}])).contains("a reimagine may name at most one reference photo"));
    assert!(why(json!([{"step": "adjust", "direction": "x", "from": "current", "refine": false, "refs": ["B", "b"]}])).contains("names the same reference photo twice"));
    let each = json!([{"step": "each", "over": "bench", "steps": [{"step": "adjust", "direction": "x", "from": "current", "refine": false, "refs": ["B"]}]}]);
    assert!(why(each).contains("adjust cannot run inside an each: its refs name other photos"));
    let bench = ["A".to_string(), "B".to_string()];
    let step = |l: &str| Step::Adjust { direction: "x".into(), from: Start::Current, refine: false, refs: vec![l.into()] };
    assert!(matches!(step("a").bench_refusal(&bench, "A", false), Some(crate::pair::Refusal::OtherIsCanvas { .. })));
    assert!(matches!(step("Q").bench_refusal(&bench, "A", false), Some(crate::pair::Refusal::OtherNotOnBench { .. })));
    assert!(step("B").bench_refusal(&bench, "A", false).is_none());
}

/// A reference photo is shown as the photographer knows it: the develop the
/// window holds for it, else its saved develop, else as it opened.
///
/// MUTATION: always render the photo as it opened — the saved and the held
/// assertions go red.
#[test]
fn a_reference_is_its_held_then_saved_develop_then_as_it_opened() {
    let (dir, _, b) = two("rendition");
    let opened = mean_l(&rendition(&b, None, 64).unwrap());
    let target = crate::store::recipe_target(&b);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, serde_json::to_string(&EditRecipe { exposure_ev: 1.5, ..EditRecipe::default() }).unwrap()).unwrap();
    let saved = mean_l(&rendition(&b, None, 64).unwrap());
    let held = Held { source: b.clone(), recipe: EditRecipe { exposure_ev: -1.5, ..EditRecipe::default() } };
    let unsaved = mean_l(&rendition(&b, Some(&held), 64).unwrap());
    assert!(saved > opened + 3.0, "the saved develop: {saved:.1} against {opened:.1}");
    assert!(unsaved < opened - 3.0, "the window's unsaved develop wins: {unsaved:.1} against {opened:.1}");
    let _ = std::fs::remove_file(&target);
    let _ = std::fs::remove_dir_all(dir);
}

/// An adjust after B, planned and run headlessly: the edit call carries B's
/// picture after the start and names it a named photograph; no file name
/// reaches any request; the calls are the planner's and the one edit.
///
/// MUTATION: run the adjust without its refs — the edit call carries one
/// image and the assertion goes red.
#[test]
fn an_adjust_after_b_sends_b_to_the_edit_call() {
    let (dir, a, b) = two("adjust");
    let planned = reply("Making it look like B.", json!([{"step": "adjust", "direction": "like B", "from": "current", "refine": false, "refs": ["B"]}]));
    let edits = super::tests::responses(json!({
        "look": "warmer", "guides": [1], "global": [{"control": "exposure_ev", "value": 0.3}],
        "curves": [], "masks": [], "expect": [], "departures": []
    }));
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", planned), (200, "application/json", edits)]);
    let mut s = Session::with(&a, vec![b.clone()], EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools(), "make it look like B", false, &Cancel::new());
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    assert_eq!(t.ran.iter().map(|(st, o)| (st.name(), o.ok)).collect::<Vec<_>>(), [("adjust", true)], "{:?}", t.closing);
    assert_eq!(bodies.len(), 2, "the planner and the one edit");
    assert!(bodies[1].contains("control_edits"));
    assert_eq!(bodies[1].matches("input_image").count(), 2, "the start and B");
    let named = super::refs::edit_references(&[RefPhoto { label: "B".into(), path: b.clone(), held: None }]).unwrap();
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &named[0].jpeg);
    assert!(bodies[1].contains(&b64), "B's picture, as it opened, is the second image");
    assert!(bodies[1].contains("REFERENCES - photographs the photographer NAMED as the look to reach"));
    for body in &bodies {
        assert!(!body.contains("a.png") && !body.contains("b.png") && !body.contains("workshop-refs"), "no file name reaches a request");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The image role on the stub at `url`: enum sizes only, so a 96 x 64 photo
/// asks for 1536 x 1024.
fn image_cfg(url: &str) -> crate::config::Config {
    crate::config::Config { openai_api_key: Some("test-key".into()), openai_base_url: url.into(), openai_image_max_px: 100_000, ..stub_cfg("http://127.0.0.1:1") }
}

/// A reimagine after B sends B as the second input image with the sentence
/// that says what it is; under a custom template with no place for it the
/// step is refused before anything is sent.
///
/// MUTATION: run the reimagine outside the reference scope — the body has
/// no reference part and this goes red.
#[test]
fn a_reimagine_after_b_sends_b_and_a_template_without_a_place_refuses() {
    let (dir, a, b) = two("reimagine");
    let answer = crate::generative::encode_png(&image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(1536, 1024, image::Rgb([90, 100, 120])))).unwrap();
    let body = json!({"data": [{"b64_json": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &answer)}]}).to_string();
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", body)]);
    let mut s = Session::with(&a, vec![b.clone()], EditRecipe::default());
    let step = Step::Reimagine { prompt: "the light of B".into(), refs: vec!["B".into()] };
    let o = s.execute(&image_cfg(&url), &tools(), &step);
    join_stub(handle);
    assert!(o.ok, "{:?}", o.note);
    let sent = seen.lock().unwrap()[0].clone();
    assert!(sent.contains("name=\"image[]\"; filename=\"image.png\"") && sent.contains("name=\"image[]\"; filename=\"reference.png\""), "the photograph and B");
    assert!(sent.contains(crate::image_endpoint::REFERENCE_NOTE.trim()), "the sentence");
    assert!(!sent.contains("b.png"), "no file name");
    if let Some(out) = o.new_card.and_then(|c| s.cards.iter().find(|k| k.name == c).and_then(|k| k.origin.clone())) {
        let _ = std::fs::remove_file(out);
    }

    let mut custom = image_cfg("http://127.0.0.1:1");
    custom.image_gen_endpoint = Some(r#"{"path":"/image/edit","body":{"prompt":"{prompt}","images":["{image}"]}}"#.into());
    let o = s.execute(&custom, &tools(), &step);
    assert!(!o.ok);
    assert_eq!(o.note.key, keys::REFUSED);
    assert!(o.note.args.iter().any(|(_, v)| v == crate::image_endpoint::NO_REFERENCE), "{:?}", o.note);
    let fill = Step::Fill { target: FillTarget::Found, prompt: Some("the sky of B".into()), refs: vec!["B".into()] };
    assert!(s.execute(&custom, &tools(), &fill).note.args.iter().any(|(_, v)| v == crate::image_endpoint::NO_REFERENCE));
    let _ = std::fs::remove_dir_all(dir);
}

/// The planner is told which bench photos it has no picture of, and a
/// photo's size is its frame's, or said unknown.
///
/// MUTATION: drop the unpictured clause — the request has no such line;
/// read the size from a RAW's preview or print 0 x 0 — the size lines go red.
#[test]
fn the_planner_hears_which_photos_have_no_picture_and_no_size() {
    let (dir, _, b) = two("defects");
    let others = vec![("B".to_string(), b.clone()), ("C".to_string(), dir.join("missing.png"))];
    let made = super::pictures::budget(Pictures { canvas: None, opened: None, maps: &[], others: &others, named: &[] }, |p| Ok(std::fs::read(p)?));
    assert_eq!(made.unpictured, ["C"]);
    assert_eq!(made.pictures.len(), 1);
    let b_info = BenchPhoto::of("B".into(), &b);
    assert_eq!((b_info.width, b_info.height), (96, 64));
    let c_info = BenchPhoto::of("C".into(), &dir.join("missing.png"));
    let recipe = EditRecipe::default();
    let bench = [b_info, c_info];
    let view = View { language: "English", card: "Original", recipe: &recipe, cards: &[], bench: &bench, canvas: "A", region: None, undo: 0, redo: 0, modules: None, unpictured: &made.unpictured };
    let (_, text) = super::planner::request_text(&view, &Transcript::new(), "x");
    assert!(text.contains("Bench: B (image, 96 x 64); C (image, size unknown). There is no picture of C among the images."), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}

//! The two-photo steps over a loopback stub of the analysis role, faked pair
//! blocks and the synthetic pair (`pair::fixtures`) — no real model call, no
//! sidecar.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::run::pair::{Composited, Measured, PairTools};
use super::run::{Args, Session, Tools};
use super::tests::{pair_tools, reply, stub_cfg, tools};
use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use crate::pair::{AlignReport, Caveat, CheckReport, CompositeReport, DisagreeKind, Disagreement, GrainReport, HazeReport, RegionFit, Tier};
use crate::recipe::EditRecipe;
use serde_json::json;

/// What the faked measure reports: the sky lines up pixel for pixel, the
/// ground in outline only, 3 % of it outside B, part of it seen from
/// another viewpoint and part lit differently.
pub(super) fn align_report() -> AlignReport {
    AlignReport {
        scale: 1.1,
        rotation_deg: 2.0,
        size_a: (480, 320),
        size_b: (500, 360),
        full_scale: 1.0,
        detail: Default::default(),
        regions: vec![
            RegionFit { area: Area::Sky, tier: Tier::Pixel, err_px: 0.4, p90_px: 0.9, covered: 1.0, share: 0.4 },
            RegionFit { area: Area::Ground, tier: Tier::Outline, err_px: 7.5, p90_px: 12.0, covered: 0.97, share: 0.6 },
        ],
    }
}

pub(super) fn check_report() -> CheckReport {
    CheckReport {
        disagree: vec![
            Disagreement { area: Area::Ground, kind: DisagreeKind::Geometry, share: 0.12, px: 6.0 },
            Disagreement { area: Area::Ground, kind: DisagreeKind::Light, share: 0.05, px: 0.5 },
        ],
        ev: -0.4,
        replace: vec![Area::Sky, Area::Ground],
        borrow_texture: vec![Area::Sky],
    }
}

/// A small JPEG standing in for the map.
pub(super) fn map_jpeg() -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(32, 24, image::Rgb([230, 40, 40])))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)
        .unwrap();
    out
}

/// Faked pair tools that answer the reports above, counting each block call.
fn faked(calls: Arc<AtomicUsize>) -> PairTools<'static> {
    let (m, c) = (Arc::clone(&calls), calls);
    PairTools {
        measure: Box::new(move |_| {
            m.fetch_add(1, Ordering::SeqCst);
            Ok(Measured { align: align_report(), check: check_report(), map: Some(map_jpeg()) })
        }),
        composite: Box::new(move |job| {
            c.fetch_add(1, Ordering::SeqCst);
            let report = CompositeReport {
                align: align_report(),
                check: check_report(),
                replace: Default::default(),
                light: None,
                grain: Some(GrainReport { area: job.params.area, ratio_before: 0.25, ratio_after: 1.02, surround: 0.02, detail: Default::default() }),
                haze: Some(HazeReport { area: job.params.area, airlight: [0.12, 0.13, 0.15], t_min: 0.55, t_max: 0.85, removed: 0.031, detail: Default::default() }),
                replaced_share: 0.58,
                seam_de: 1.2,
                clipped_px: 0,
                caveats: vec![Caveat::Viewpoint { area: job.params.area, share: 0.12, px: 6.0 }],
                fills: Vec::new(),
                fills_refused: Vec::new(),
            };
            Ok(Composited { picture: image::open(job.a)?, baked: None, report, map: None, memory: Default::default() })
        }),
        ..pair_tools()
    }
}

fn tools_with(pair: PairTools<'static>) -> Tools<'static> {
    Tools { pair, ..tools() }
}

/// The synthetic pair written as two PNGs in a test folder, named after the
/// test so the masters made in the shared delivery folder do not meet:
/// (folder, A, B).
pub(super) fn synthetic(tag: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let dir = crate::test_dir(&format!("workshop-pair-{tag}"));
    let (a, b) = crate::pair::fixtures::generate(&crate::pair::fixtures::Spec::default()).write_pngs(&dir).expect("write the synthetic pair");
    let named = |p: std::path::PathBuf, side: &str| {
        let to = dir.join(format!("ws-{tag}-{side}.png"));
        std::fs::rename(&p, &to).expect("name the fixture");
        to
    };
    (dir.clone(), named(a, "a"), named(b, "b"))
}

pub(super) fn ok(body: String) -> (u16, &'static str, String) {
    (200, "application/json", body)
}

fn measure_step() -> serde_json::Value {
    json!({"step": "measure", "other": "B", "areas": ["sky", "ground"]})
}

fn composite_step() -> serde_json::Value {
    json!({"step": "composite", "other": "B", "area": "ground", "light": true, "grain": true, "dehaze": true})
}

fn english_of(o: &Outcome) -> Vec<String> {
    std::iter::once(&o.note).chain(&o.caveats).map(english).collect()
}

/// A measure ends its reply: the step after it is dropped (and said so in
/// the transcript), the planner is asked again with cause Measured — 2
/// calls in all — and that second request carries the facts and the map
/// under the program's caption, and B's own picture rides both. The
/// program's lines come out though the second reply says nothing. Catches:
/// the steps after a measure run on before the planner saw its numbers, a
/// third call, the map or B's picture missing or captioned by nobody, or
/// caveats that depend on the model's `say`.
#[test]
fn a_measure_turn_makes_two_planner_calls_and_drops_the_steps_after_it() {
    let (dir, a, b) = synthetic("measure");
    let first = reply("Let me look at the two.", json!([measure_step(), {"step": "set", "values": [{"control": "sharpening", "value": 40}]}]));
    let (url, seen, handle) = stub_endpoint(vec![ok(first), ok(reply("", json!([])))]);
    let calls = Arc::new(AtomicUsize::new(0));
    let mut s = Session::with(&a, vec![b], EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools_with(faked(Arc::clone(&calls))), "put B's ground into this one", false, &Cancel::new());
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    assert_eq!((t.planner_calls, bodies.len()), (2, 2));
    assert_eq!(calls.load(Ordering::SeqCst), 1, "one measure");
    assert_eq!(t.ran.iter().map(|(st, o)| (st.name(), o.ok)).collect::<Vec<_>>(), [("measure", true)], "the set after the measure did not run");
    assert_eq!(s.card().recipe.sharpening, EditRecipe::default().sharpening);
    // The first request: the canvas, the photograph as it opened and B's
    // picture; the second the same with the map before B (the one picture
    // budget), the facts and the dropped step in the conversation.
    assert!(bodies[0].contains(&caption::bench("B")) && !bodies[0].contains("the map of where"), "{}", &bodies[0][..400.min(bodies[0].len())]);
    assert_eq!(bodies[0].matches("input_image").count(), 3);
    assert!(bodies[1].contains(&format!("IMAGE 3 is {}.", caption::map("A", "B"))) && bodies[1].contains(&format!("IMAGE 4 is {}.", caption::bench("B"))));
    assert_eq!(bodies[1].matches("input_image").count(), 4);
    assert!(bodies[1].contains("The measure step of your last reply ran"), "the cause is Measured");
    assert!(bodies[1].contains(r#"not run, the reply ended at its measure: {\"step\":\"set\""#), "the dropped step is said");
    assert!(bodies[1].contains(r#"\"scale\":1.1"#) && bodies[1].contains(r#"\"ev\":-0.4"#), "the facts ride the conversation");
    // The program's lines, in the closing, with the second reply's say empty.
    assert!(t.replies[1].say.is_empty());
    let lines = english_of(&t.ran[0].1);
    assert_eq!(t.ran[0].1.caveats.iter().map(|n| n.key).collect::<Vec<_>>(), [keys::PAIR_NO_TEXTURE, keys::CANNOT_VIEWPOINT, keys::CANNOT_LIGHT, keys::PAIR_UNCOVERED]);
    // The planner reads each of them once: in the step's own line of the
    // transcript, not said again after it.
    let conversation = s.transcript.render(1 << 20);
    for l in &lines {
        assert!(t.closing.contains(l), "{l} in {:?}", t.closing);
        assert_eq!(conversation.matches(l.as_str()).count(), 1, "{l} once in {conversation}");
    }
    assert!(lines[1].contains("ground") && lines[2].contains("12 %"), "{lines:?}");
    assert!(lines[0].contains("-0.4 EV"), "the exposure difference is said: {}", lines[0]);
    let _ = std::fs::remove_dir_all(dir);
}

/// A measure, then a step that fails, then another failure: the cap of 3
/// planner calls holds, and the line saying so closes. Catches: the measure's
/// re-plan not counted toward the cap.
#[test]
fn a_measure_and_failures_stop_at_the_cap() {
    let (dir, a, b) = synthetic("cap");
    let bad = || ok(reply("Switching.", json!([{"step": "use_card", "name": "Nowhere"}])));
    let (url, seen, handle) = stub_endpoint(vec![ok(reply("", json!([measure_step()]))), bad(), bad()]);
    let mut s = Session::with(&a, vec![b], EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools_with(faked(Arc::new(AtomicUsize::new(0)))), "put B's ground in", false, &Cancel::new());
    join_stub(handle);
    assert_eq!((t.planner_calls, seen.lock().unwrap().len()), (TURN_MAX_PLANNER_CALLS, 3));
    assert!(t.closing.iter().any(|l| *l == english(&crate::rationale::Note::plain(keys::CALLS_USED_UP))), "{:?}", t.closing);
    let _ = std::fs::remove_dir_all(dir);
}

/// The typed-continue rule. Catches: a paid step confirmed by words alone,
/// or a changed plan run as if it were the one shown.
#[test]
fn a_typed_continue_confirms_only_an_unchanged_unpaid_plan() {
    let comp = Step::Composite { other: "B".into(), area: Area::Ground, light: true, grain: true, dehaze: true, fill: Vec::new() };
    let save = Step::Save {};
    let fill = Step::Fill { target: FillTarget::Sky, prompt: Some("clouds".into()), refs: Vec::new() };
    let adjust = Step::Adjust { direction: "darker shadows".into(), from: Start::Current, refine: false, refs: Vec::new() };
    assert_eq!(typed_continue(&[comp.clone(), save.clone()], &[comp.clone(), save.clone()]), 2);
    assert_eq!(typed_continue(std::slice::from_ref(&comp), &[comp.clone(), adjust.clone()]), 1, "the held steps lead, the new one keeps its weight");
    let changed = Step::Composite { other: "B".into(), area: Area::Sky, light: true, grain: true, dehaze: true, fill: Vec::new() };
    assert_eq!(typed_continue(std::slice::from_ref(&comp), &[changed]), 0, "changed");
    let held = [fill.clone()];
    assert_eq!(typed_continue(&held, &[fill]), 0, "an image call");
    assert_eq!(typed_continue(&[comp.clone(), adjust.clone()], &[comp, adjust]), 0, "an analysis call among them");
    assert_eq!(typed_continue(&[], &[save]), 0, "nothing was waiting");
}

/// In a session: a held composite re-emitted after "continue" runs without
/// `yes`; a held reimagine re-emitted does not. Catches: the rule not
/// reaching the turn loop, or reaching it for paid steps.
#[test]
fn a_typed_continue_runs_a_held_composite_and_holds_a_paid_step() {
    let (dir, a, b) = synthetic("continue");
    let (url, _seen, handle) = stub_endpoint(vec![
        ok(reply("I can put it in.", json!([composite_step()]))),
        ok(reply("Going ahead.", json!([composite_step()]))),
        ok(reply("A painting?", json!([{"step": "reimagine", "prompt": "as a painting"}]))),
        ok(reply("Going ahead.", json!([{"step": "reimagine", "prompt": "as a painting"}]))),
    ]);
    let cfg = stub_cfg(&url);
    let calls = Arc::new(AtomicUsize::new(0));
    let tl = tools_with(faked(Arc::clone(&calls)));
    let mut s = Session::with(&a, vec![b], EditRecipe::default());
    let t1 = s.turn(&cfg, &tl, "put B's ground in", false, &Cancel::new());
    assert_eq!(t1.waiting.iter().map(Step::name).collect::<Vec<_>>(), ["composite"]);
    let t2 = s.turn(&cfg, &tl, "continue", false, &Cancel::new());
    assert!(t2.waiting.is_empty() && t2.ran.len() == 1 && t2.ran[0].1.ok, "{:?}", t2.ran);
    assert_eq!(s.card().name, "Composite 1");
    let t3 = s.turn(&cfg, &tl, "now make it a painting", false, &Cancel::new());
    assert_eq!(t3.waiting.iter().map(Step::name).collect::<Vec<_>>(), ["reimagine"]);
    let t4 = s.turn(&cfg, &tl, "continue", false, &Cancel::new());
    join_stub(handle);
    assert_eq!(t4.waiting.iter().map(Step::name).collect::<Vec<_>>(), ["reimagine"], "a paid step needs --yes");
    assert!(t4.ran.is_empty());
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let master = s.card().origin.clone().expect("the composite's master");
    let _ = std::fs::remove_file(master);
    let _ = std::fs::remove_dir_all(dir);
}

/// A step naming another photo is refused before any block runs: B not on
/// the bench, A itself, a box with no box drawn; and a stack the pre-flight
/// refuses never becomes a plan waiting for confirmation. Catches: a check
/// made only after the slow load, or an incompatible stack shown as a plan.
#[test]
fn the_bench_and_the_stack_preflight_refuse_before_anything_runs() {
    let (dir, a, b) = synthetic("refuse");
    let calls = Arc::new(AtomicUsize::new(0));
    let tl = tools_with(faked(Arc::clone(&calls)));
    let cfg = stub_cfg("http://127.0.0.1:1");
    let mut s = Session::with(&a, vec![b.clone()], EditRecipe::default());
    for (step, why) in [
        (Step::Measure { other: "C".into(), areas: vec![Area::All] }, "photo C is not on the bench"),
        (Step::Measure { other: "a".into(), areas: vec![Area::All] }, "photo A is the canvas photo itself"),
        (Step::Composite { other: "B".into(), area: Area::Box, light: false, grain: false, dehaze: false, fill: Vec::new() }, "no box is drawn on the photo"),
        (Step::Composite { other: "B".into(), area: Area::Ground, light: false, grain: false, dehaze: false, fill: vec!["D".into()] }, "photo D is not on the bench"),
        (Step::Composite { other: "B".into(), area: Area::Ground, light: false, grain: false, dehaze: false, fill: vec!["b".into()] }, "the photo being put in itself"),
    ] {
        let o = s.execute(&cfg, &tl, &step);
        assert!(!o.ok && english(&o.note).contains(why), "{}: {}", step.name(), english(&o.note));
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0, "no block was called");
    // The stack pre-flight says no: the planner hears it, nothing waits.
    let (url, seen, handle) = stub_endpoint(vec![
        ok(reply("Merging.", json!([{"step": "stack", "kind": "hdr", "frames": ["B"], "tripod": false}]))),
        ok(reply("Those two cannot be merged.", json!([]))),
    ]);
    let tl = Tools { pair: PairTools { stack_check: Box::new(|_, _, _| Err(crate::pair::Refusal::NotSameSize { a: (480, 320), b: (500, 360) })), ..pair_tools() }, ..tools() };
    let t = s.turn(&stub_cfg(&url), &tl, "merge them as an hdr", false, &Cancel::new());
    join_stub(handle);
    assert!(t.waiting.is_empty(), "nothing waits for a confirmation");
    assert_eq!((t.planner_calls, seen.lock().unwrap().len()), (2, 2));
    assert!(english(&t.ran[0].1.note).contains("differ in size"), "{}", english(&t.ran[0].1.note));
    let _ = std::fs::remove_dir_all(dir);
}

/// With the production tools, measure and composite run the built blocks on
/// the synthetic pair end to end: the composite lands as "Composite 1" on a
/// fresh master, and the two input photos are unchanged. Catches: a block
/// left unjoined, a panic, or a master written over an input.
#[test]
fn the_production_blocks_run_a_pair_step_end_to_end() {
    let (dir, a, b) = synthetic("production");
    let hash = |p: &std::path::Path| std::fs::read(p).unwrap();
    let (ha, hb) = (hash(&a), hash(&b));
    let cfg = stub_cfg("http://127.0.0.1:1");
    let tl = Tools { pair: PairTools::production(&cfg, crate::diag::silent()), ..tools() };
    let mut s = Session::with(&a, vec![b.clone()], EditRecipe::default());
    let o = s.execute(&cfg, &tl, &Step::Measure { other: "B".into(), areas: vec![Area::All] });
    assert!(o.ok && english(&o.note).starts_with("Measured photo B"), "{}", english(&o.note));
    let o = s.execute(&cfg, &tl, &Step::Composite { other: "B".into(), area: Area::All, light: true, grain: true, dehaze: true, fill: Vec::new() });
    assert!(o.ok && o.new_card.as_deref() == Some("Composite 1"), "{}", english(&o.note));
    let master = s.cards[1].origin.clone().expect("the composite's master");
    assert!(master.is_file() && master != a && master != b);
    assert!(hash(&a) == ha && hash(&b) == hb, "the inputs are unchanged");
    let _ = std::fs::remove_file(master);
    let _ = std::fs::remove_dir_all(dir);
}

fn hash(p: &std::path::Path) -> (u64, Vec<u8>) {
    use std::hash::{Hash, Hasher};
    let bytes = std::fs::read(p).unwrap();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    (h.finish(), bytes)
}

/// The CLI end to end on the synthetic pair, faked blocks: the measure, its
/// lines before the next reply's words and its map in the delivery folder;
/// the composite held, a typed "continue" running it into "Composite 1"; both
/// photos byte for byte as they were; the ledger the planner calls; an undo
/// back to the card it came from. Catches: an input written to, caveats
/// printed after the reply they come before, a ledger that counts something
/// else, or a composite saved over a file.
#[test]
fn the_workshop_command_composites_a_synthetic_pair_end_to_end() {
    let (dir, a, b) = synthetic("cli");
    let (ha, hb) = (hash(&a), hash(&b));
    let (url, seen, handle) = stub_endpoint(vec![
        ok(reply("Let me measure them.", json!([measure_step()]))),
        ok(reply("The ground can go in whole.", json!([composite_step()]))),
        ok(reply("Going ahead.", json!([composite_step(), {"step": "undo", "n": 1}, {"step": "redo", "n": 1}]))),
    ]);
    let says = vec!["put B's ground into this one".to_string(), "continue".to_string()];
    let bench = vec![b.clone()];
    let mut out = Vec::new();
    let args = Args { photo: &a, says: &says, bench: &bench, yes: false, region: None, folder: None, modules: false, plug_ins: false };
    super::run::cli(&stub_cfg(&url), &tools_with(faked(Arc::new(AtomicUsize::new(0)))), &args, &mut out).expect("the conversation runs");
    join_stub(handle);
    let text = String::from_utf8(out).unwrap();
    assert_eq!(seen.lock().unwrap().len(), 3);
    let at = |needle: &str| text.find(needle).unwrap_or_else(|| panic!("{needle} in {text}"));
    assert!(at("ran measure: ok") < at("workshop: The ground of photo B does not line up") && at("workshop: About 12 %") < at("workshop: The ground can go in whole."), "{text}");
    assert!(text.contains("waiting (run again with --yes to do them): composite"), "{text}");
    assert!(text.contains("ran composite: ok") && text.contains("\"Composite 1\""), "{text}");
    assert!(text.contains("The grain of the ground now matches its surroundings (0.25x before, 1.02x after)."), "{text}");
    // Each step's lines print once, with the step, not again at the end.
    for once in ["Measured photo B on this one", "The grain of the ground now matches"] {
        assert_eq!(text.matches(once).count(), 1, "{once} once in {text}");
    }
    assert!(text.contains("ran undo: ok") && text.contains("ran redo: ok"), "{text}");
    assert!(text.trim_end().ends_with("active card: Composite 1"), "undo went back and redo forward to the composite: {text}");
    assert!(text.contains("this conversation: 3 request(s)"), "the ledger is the three planner calls: {text}");
    let map = text.lines().find_map(|l| l.strip_prefix("  map: ")).map(std::path::PathBuf::from).expect("the map's path is printed");
    assert_eq!(std::fs::read(&map).unwrap(), map_jpeg(), "the map is written as measured");
    assert_eq!((hash(&a), hash(&b)), (ha, hb), "both photos are byte for byte as they were");
    let _ = std::fs::remove_file(map);
    let master = crate::pipeline::default_out(&a, "composite", "tif");
    assert!(image::open(&master).is_ok(), "the composite's master is a picture");
    let _ = std::fs::remove_file(master);
    let _ = std::fs::remove_dir_all(dir);
}

/// The areas the schema offers a pair step are exactly `pair::Area`'s serde
/// names. Catches: an area the model is offered that the parser refuses, or
/// one the parser takes that the model is never offered.
#[test]
fn the_pair_steps_offer_exactly_the_areas_there_are() {
    let all = [Area::All, Area::Sky, Area::Ground, Area::Subject, Area::Box];
    let names: Vec<serde_json::Value> = all.iter().map(|a| serde_json::to_value(a).unwrap()).collect();
    assert_eq!(names, all.iter().map(|a| json!(a.name())).collect::<Vec<_>>());
    let schema = step_schema();
    let variant = schema["anyOf"].as_array().unwrap().iter().find(|v| v["properties"]["step"]["enum"] == json!(["composite"])).unwrap();
    assert_eq!(variant["properties"]["area"]["enum"], json!(names));
}

/// The bench letters and their inverse are one rule. Catches: a label past
/// Z (or a lower-case one) resolved to another photo.
#[test]
fn bench_letters_and_their_inverse_agree() {
    for i in [0, 1, 25, 26, 27, 60] {
        assert_eq!(bench_index(&bench_letter(i)), Some(i), "{}", bench_letter(i));
    }
    assert_eq!(bench_index(" b "), Some(1));
    assert_eq!((bench_index("A1"), bench_index("BB"), bench_index("")), (None, None, None));
}

/// The program's own lines for what the dehaze, the light match and the
/// alignment could not do, each from its reported number: the haze left
/// under the noise floor, no haze found, the dehaze not run for each reason, the light at one ratio per colour
/// (held-out errors, or the area's share), A's lights kept out, and the
/// skyline the fit could not be measured on — after a composite and, for
/// the skyline, after a measure. Plain words: no jargon. Catches: a caveat
/// with no line, a line without its number, or an internal term leaking.
#[test]
fn the_program_says_what_each_stage_could_not_do_in_its_numbers() {
    use crate::pair::HazeOutcome;
    let area = Area::Ground;
    let mut report = CompositeReport {
        align: align_report(),
        check: check_report(),
        replace: Default::default(),
        light: None,
        grain: None,
        haze: None,
        replaced_share: 0.42,
        seam_de: 1.0,
        clipped_px: 0,
        caveats: vec![
            Caveat::SkylineEstimated { share: 0.243 },
            Caveat::HazeLeft { area, share: 0.33 },
            Caveat::NoHaze { area },
            Caveat::HazeNotRun { area, why: HazeOutcome::FitOnBound { parameter: "c" } },
            Caveat::HazeNotRun { area, why: HazeOutcome::TooFewRows { rows: 1 } },
            Caveat::HazeNotRun { area, why: HazeOutcome::PoorGroundFit { rms: 0.0712 } },
            Caveat::HazeNotRun { area, why: HazeOutcome::NoAirlight },
            Caveat::HazeNotRun { area, why: HazeOutcome::NoSky },
            Caveat::LightOneRatio { area, flat: Some(0.407), best: Some(0.412) },
            Caveat::LightOneRatio { area, flat: None, best: None },
            Caveat::LightsKeptOut { count: 30 },
        ],
        fills: Vec::new(),
        fills_refused: Vec::new(),
    };
    let lines: Vec<String> = run::pair::composite_caveats("B", &[], &report).iter().map(english).collect();
    for l in &lines {
        println!("{l}");
        for jargon in ["airlight", "BIC", "NCC", "dark channel", "cross-validation"] {
            assert!(!l.contains(jargon), "{jargon} in: {l}");
        }
    }
    let want = [
        "24 % of the skyline", "33 % of the haze found on the ground", "No haze was found on the ground",
        "ran to the end of the range", "only 1 row of ground", "misfit 0.071", "photo B shows no sky just above the horizon",
        "this photo has no sky", "(0.407 against 0.412)", "at 42 % of the frame", "30 lights",
    ];
    assert_eq!(lines.len(), want.len(), "{lines:#?}");
    for (l, w) in lines.iter().zip(want) {
        assert!(l.contains(w), "{w:?} not in: {l}");
    }
    // One of a thing reads in the singular.
    report.caveats = vec![Caveat::LightsKeptOut { count: 1 }, Caveat::HazeNotRun { area, why: HazeOutcome::TooFewRows { rows: 2 } }];
    let one: Vec<String> = run::pair::composite_caveats("B", &[], &report).iter().map(english).collect();
    assert!(one[0].starts_with("1 light of this photo was") && one[1].contains("only 2 rows of ground"), "{one:#?}");
    report.caveats.clear();
    assert!(run::pair::composite_caveats("B", &[], &report).is_empty(), "nothing to say, nothing said");
    // The fill photos, by their labels: what one added, why one was left out.
    report.fills = vec![crate::pair::FillReport {
        photo: 1,
        supplied: 0.148,
        shift_after: crate::pair::Spread { n: 30, median: 1.2, p90: 3.46 },
        ..Default::default()
    }];
    report.fills_refused = vec![crate::pair::FillRefused { photo: 0, refusal: crate::pair::Refusal::SkylinesUnlike { similarity: 0.61 } }];
    let fills: Vec<String> = run::pair::composite_caveats("B", &["d".into(), "c".into()], &report).iter().map(english).collect();
    assert_eq!(fills.len(), 2, "{fills:#?}");
    assert!(fills[0].contains("Photo C filled 15 % of the frame where photo B does not reach") && fills[0].contains("1.2 px apart in the median"), "{}", fills[0]);
    assert!(fills[1].starts_with("Photo D was left out of the fill:") && fills[1].contains("0.61"), "{}", fills[1]);
    report.fills.clear();
    report.fills_refused.clear();

    let mut align = align_report();
    align.detail.coverage = crate::pair::Coverage { measured_share: 0.757, columns: 600, unmeasured_x: vec![[2.0, 1374.0]] };
    let said: Vec<String> = run::pair::measure_caveats("B", &align, &check_report()).iter().map(english).collect();
    assert!(said.iter().any(|l| l.starts_with("Along 24 % of the skyline")), "{said:#?}");
    align.detail.coverage.measured_share = 1.0;
    assert!(!run::pair::measure_caveats("B", &align, &check_report()).iter().any(|n| n.key == keys::PAIR_SKYLINE_ESTIMATED));
}

/// The area "all" reads "the whole frame" in every English line — the
/// measure's own (each area's fit, which the planner reads too), its caveats
/// and the composite's — while the notes keep the planner's name as their
/// value. Catches: "the all lines up", "The all of photo B", "of the all".
#[test]
fn the_whole_frame_is_said_as_such_and_kept_as_all() {
    let mut align = align_report();
    for r in &mut align.regions {
        r.area = Area::All;
    }
    let mut check = check_report();
    for d in &mut check.disagree {
        d.area = Area::All;
    }
    let mut notes = vec![run::pair::measured_note("B", &align, &check)];
    notes.extend(run::pair::measure_caveats("B", &align, &check));
    notes.push(crate::rationale::Note::new(keys::COMPOSITED, vec![("other", "B".into()), ("area", "all".into()), ("card", "Composite 1".into()), ("share", "100".into())]));
    let said: Vec<String> = notes.iter().map(english).collect();
    assert!(said[0].contains("the whole frame lines up pixel for pixel") && said.last().unwrap().starts_with("Put the whole frame of photo B"), "{said:#?}");
    for l in &said {
        assert!(!l.contains("the all ") && !l.contains("The all ") && !l.contains("of the all"), "{l}");
    }
    let areas: Vec<&str> = notes.iter().flat_map(|n| n.args.iter()).filter(|(k, _)| *k == "area").map(|(_, v)| v.as_str()).collect();
    assert!(!areas.is_empty() && areas.iter().all(|v| *v == "all"), "{areas:?}");
}

/// A composite whose estimate is above the machine's free memory is refused
/// before anything is read, with both numbers in the program's words, and
/// the step makes no card; an estimate the free memory holds goes on, and a
/// machine that will not say is not refused.
///
/// MUTATION THIS CATCHES: the memory check in `memory_verdict` dropped or
/// turned (the composite would start and run out of memory part way).
#[test]
fn a_composite_the_free_memory_cannot_hold_is_refused_before_it_starts() {
    use crate::pair::Refusal;
    use run::pair::{memory_verdict, Memory};
    let e = memory_verdict(3601, Some(3600)).expect_err("one MB short");
    assert_eq!(e, Refusal::NoMemory { need_mb: 3601, free_mb: 3600 });
    assert_eq!(e.why(), "the composite needs about 3601 MB of memory and 3600 MB is free");
    assert_eq!(memory_verdict(3600, Some(3600)), Ok(Memory { estimate_mb: 3600, free_mb: Some(3600) }));
    assert_eq!(memory_verdict(3600, None), Ok(Memory { estimate_mb: 3600, free_mb: None }));
    // The step: the composite answers the refusal before it reads a pixel,
    // and the session keeps its one card and says why.
    let (dir, a, b) = synthetic("memory");
    let tools = PairTools { composite: Box::new(|_| Err(memory_verdict(3601, Some(3600)).expect_err("short").into())), ..faked(Arc::new(AtomicUsize::new(0))) };
    let mut s = Session::with(&a, vec![b], EditRecipe::default());
    let o = s.execute(&stub_cfg("http://127.0.0.1:1"), &tools_with(tools), &Step::Composite { other: "B".into(), area: Area::Ground, light: true, grain: true, dehaze: true, fill: Vec::new() });
    assert!(!o.ok && o.new_card.is_none() && s.cards.len() == 1, "no card: {}", english(&o.note));
    assert!(english(&o.note).contains("the composite needs about 3601 MB of memory and 3600 MB is free"), "{}", english(&o.note));
    let _ = std::fs::remove_dir_all(dir);
}

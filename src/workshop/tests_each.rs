//! The `each` step headless: the same steps on every other photo of the
//! bench or a folder, over a loopback stub of the analysis role and the fake
//! renders — no real model call, no sidecar. Each test's photos are its own
//! files, and their develops are cleared from the store when it ends.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::run::each::{run_each, EachJob, EachReport, Target};
use super::run::{Args, Session, Tools};
use super::tests::{frame_image, reply, responses, stub_cfg, tools};
use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use crate::recipe::EditRecipe;
use serde_json::json;

fn ok(body: String) -> (u16, &'static str, String) {
    (200, "application/json", body)
}

/// `n` photos in a fresh test folder, named after the test: (folder, files).
fn photos(tag: &str, n: usize) -> (PathBuf, Vec<PathBuf>) {
    let dir = crate::test_dir(&format!("workshop-each-{tag}"));
    let files = (0..n)
        .map(|i| {
            let p = dir.join(format!("each-{tag}-{i}.png"));
            frame_image().save(&p).expect("write a test photo");
            p
        })
        .collect();
    (dir, files)
}

/// Clears the test photos' develops from the store, and their folder, when
/// the test ends.
struct Clean(PathBuf, Vec<PathBuf>);
impl Drop for Clean {
    fn drop(&mut self) {
        for p in &self.1 {
            let _ = std::fs::remove_dir_all(crate::store::develop_dir(p));
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn saved(p: &Path) -> Option<EditRecipe> {
    crate::pipeline::saved_recipe_snapshot(p, &crate::diag::photo(p))
}

/// A develop saved before the test, so the run's write has one to keep.
fn save_before(p: &Path) {
    crate::pipeline::commit_analyzed_develop(p, &EditRecipe { exposure_ev: -0.3, ..EditRecipe::default() }, crate::diag::silent()).expect("an earlier develop");
}

fn canvas_recipe() -> EditRecipe {
    EditRecipe { exposure_ev: 0.7, sharpening: 33.0, crop: Some(crate::recipe::Crop { left: 0.1, top: 0.1, right: 0.9, bottom: 0.9 }), ..EditRecipe::default() }
}

fn each(over: &str, steps: serde_json::Value) -> serde_json::Value {
    json!({"step": "each", "over": over, "steps": steps})
}

fn targets(files: &[PathBuf]) -> Vec<Target> {
    files.iter().enumerate().map(|(i, p)| Target { label: bench_letter(i + 1), path: p.clone() }).collect()
}

/// An `each` with a `look` over a bench of three: each photo's saved develop
/// is the canvas card's, its crop left out, and each photo's earlier
/// develop is kept as a version, as a paste keeps it; the canvas photo
/// itself is not saved, and the closing line counts the photos. Catches: the
/// crop carried to every photo, a write past the backup gate, the canvas
/// photo among the targets, or a closing line from the model.
#[test]
fn an_each_with_a_look_saves_the_canvas_look_on_every_other_bench_photo() {
    let (dir, files) = photos("look", 4);
    let _clean = Clean(dir, files.clone());
    let (canvas, bench) = (files[0].clone(), files[1..].to_vec());
    for p in &bench {
        save_before(p);
    }
    let (url, seen, handle) = stub_endpoint(vec![ok(reply("Giving them all this look.", json!([each("bench", json!([{"step": "look"}]))])))]);
    let mut s = Session::with(&canvas, bench.clone(), canvas_recipe());
    let t = s.turn(&stub_cfg(&url), &tools(), "give the others this look", true, &Cancel::new());
    join_stub(handle);
    assert_eq!(seen.lock().unwrap().len(), 1, "no re-plan after a run that went well");
    assert_eq!(t.ran.iter().map(|(st, o)| (st.name(), o.ok, o.note.key)).collect::<Vec<_>>(), [("each", true, keys::EACH_DONE)]);
    for p in &bench {
        let r = saved(p).expect("a saved develop");
        assert_eq!((r.exposure_ev, r.sharpening, r.crop), (0.7, 33.0, None), "the canvas look, crop left out");
        assert_eq!(crate::store::list_versions(p).len(), 1, "the earlier develop is kept as a version");
    }
    assert!(saved(&canvas).is_none(), "the canvas photo is not among them");
    assert!(t.closing.iter().any(|l| l == "Done on 3 of 3 photo(s)."), "{:?}", t.closing);
}

/// The steps of an `each` work on the manual layer of a photo whose saved
/// develop has its BASE layer in focus, and so do the steps after a `look` that
/// brings the canvas card in that way: the base layer comes out of the run
/// exactly as it went in, and the save keeps both layers. The canvas card's own
/// spelling is not a session's, so the job is handed it as it stands.
///
/// MUTATIONS THIS CATCHES: hand the stored develop to the session as it is
/// spelled (the first photo's base is sharpened); turn it only where the session
/// opens (the second's is, after the look).
#[test]
fn an_each_changes_the_manual_layer_of_a_photo_left_on_its_base() {
    let (dir, files) = photos("base-focus", 2);
    let _clean = Clean(dir, files.clone());
    let base = EditRecipe { exposure_ev: 0.4, sharpening: 12.0, saturation: 30.0, ..EditRecipe::default() };
    let mut stored = base.clone();
    stored.push_down();
    stored.contrast = 20.0;
    stored.rotate_layers();
    assert_eq!((stored.sharpening, stored.layer_focus()), (12.0, crate::recipe::LayerFocus::Base), "premise: the base is in focus");
    crate::pipeline::commit_analyzed_develop(&files[0], &stored, crate::diag::silent()).expect("a develop saved with its base in focus");
    let set = Step::Set { values: vec![SetValue { control: "sharpening".into(), value: 33.0 }] };
    for (photo, steps) in [(&files[0], vec![set.clone()]), (&files[1], vec![Step::Look {}, set])] {
        let steps_named: Vec<&str> = steps.iter().map(Step::name).collect();
        let job = EachJob { over: Over::Bench, targets: targets(std::slice::from_ref(photo)), left_out: 0, steps: &steps, look: &stored, skin_held: &[], export_dir: None, modules: false };
        let r = run_each(&stub_cfg("http://127.0.0.1:1"), &tools(), &job, &mut |_, _| {});
        assert_eq!((r.done, r.failed.len()), (1, 0), "{steps_named:?}: {:?}", r.failed);
        let now = saved(photo).expect("saved");
        assert_eq!((now.contrast, now.sharpening), (20.0, 33.0), "{steps_named:?}: the set is in the manual layer");
        let under = now.base_layer.as_ref().expect("both layers are saved");
        assert_eq!(serde_json::to_string(&under.layer_content()).unwrap(), serde_json::to_string(&base.layer_content()).unwrap(), "{steps_named:?}: the base layer is as it was");
    }
}

/// A `set` run over many photos moves their manual layers, and the closing says
/// on how many the base layer still applies a control it set, naming each
/// control once and no value: the RAW's own Sharpening, here, on the two with
/// two layers and not on the one with a single develop. The planner's facts
/// carry the count. A control no base layer applies is not spoken of.
///
/// MUTATION THIS CATCHES: `one_photo` drops what its steps said.
#[test]
fn an_each_says_on_how_many_photos_the_base_layer_keeps_a_control() {
    let (dir, pngs) = photos("base-keeps", 3);
    // A RAW by its name (`decode::is_raw`); nothing here decodes one.
    let files: Vec<PathBuf> = pngs.iter().map(|p| p.with_extension("ARW")).collect();
    for (from, to) in pngs.iter().zip(&files) {
        std::fs::rename(from, to).unwrap();
    }
    let _clean = Clean(dir, files.clone());
    for (control, kept) in [("sharpening", true), ("noise_reduction", false)] {
        for (i, p) in files.iter().enumerate() {
            let mut r = EditRecipe { exposure_ev: 0.4, ..EditRecipe::default() };
            if i < 2 {
                r.push_down();
            }
            std::fs::create_dir_all(crate::store::develop_dir(p)).unwrap();
            std::fs::write(crate::store::recipe_target(p), serde_json::to_vec(&r).unwrap()).unwrap();
        }
        let set = || Step::Set { values: vec![SetValue { control: control.into(), value: 0.0 }] };
        let steps = [set(), set()]; // said twice of one photo, named once
        let job = EachJob { over: Over::Bench, targets: targets(&files), left_out: 0, steps: &steps, look: &EditRecipe::default(), skin_held: &[], export_dir: None, modules: false };
        let r = run_each(&stub_cfg("http://127.0.0.1:1"), &tools(), &job, &mut |_, _| {});
        assert_eq!((r.done, r.failed.len()), (3, 0), "{control}: {:?}", r.failed);
        let o = r.outcome();
        let said: Vec<String> = o.caveats.iter().map(english).collect();
        if kept {
            assert_eq!(said.len(), 1, "{said:?}");
            assert!(said[0].starts_with("On 2 photo(s) the base layer keeps its own sharpening: "), "{said:?}");
        } else {
            assert!(said.is_empty(), "{said:?}");
        }
        assert_eq!(o.facts["base_keeps"], if kept { 2 } else { 0 }, "{}", o.facts);
    }
}

/// The edits' answer of one adjust: one global exposure change.
fn edits_reply() -> String {
    responses(json!({
        "look": "a brighter evening", "guides": [], "global": [{"control": "exposure_ev", "value": 0.5}],
        "curves": [], "masks": [], "expect": [], "departures": []
    }))
}

/// An `adjust` inside an `each` over three photos counts 3 analysis calls on
/// the plan card before it runs, and exactly 3 more than the planner's on
/// the ledger after; a typed "continue" cannot confirm it. Catches: one
/// photo's worth on the card, or a paid each confirmed by typing.
#[test]
fn an_adjust_inside_an_each_counts_one_call_per_photo() {
    let (dir, files) = photos("adjust", 4);
    let _clean = Clean(dir, files.clone());
    let step: Step = serde_json::from_value(each("bench", json!([{"step": "adjust", "direction": "brighter", "from": "current", "refine": false}]))).unwrap();
    let mut s = Session::with(&files[0], files[1..].to_vec(), EditRecipe::default());
    assert_eq!(s.paid_calls_of(&step), Spend { analysis: 3, image: 0 }, "the plan card's count");
    assert_eq!(typed_continue(std::slice::from_ref(&step), std::slice::from_ref(&step)), 0, "typing does not confirm a paid each");
    let script = vec![ok(reply("Brighter, all of them.", json!([step]))), ok(edits_reply()), ok(edits_reply()), ok(edits_reply())];
    let (url, seen, handle) = stub_endpoint(script);
    let t = s.turn(&stub_cfg(&url), &tools(), "make the others brighter", true, &Cancel::new());
    join_stub(handle);
    assert_eq!(seen.lock().unwrap().len(), 4);
    assert_eq!(t.spend, Spend { analysis: 4, image: 0 }, "the planner and one edit per photo");
    for p in &files[1..] {
        assert!(saved(p).expect("saved").exposure_ev > 0.0, "the edit landed and was saved");
    }
}

/// Tools whose photograph read counts the photos opened and hands each to
/// `hook` (its place, its file).
fn counting(hook: impl Fn(usize, &Path) -> anyhow::Result<()> + 'static) -> Tools<'static> {
    let n = AtomicUsize::new(0);
    Tools { start: Box::new(move |p| hook(n.fetch_add(1, Ordering::SeqCst), p).map(|_| EditRecipe::default())), ..tools() }
}

/// A Stop raised while the second photo opens leaves the first one done and
/// saved and the others untouched, and the line says how many. Catches: a
/// stop that only takes effect between photos (the second saved), or one
/// that undoes the finished photo.
#[test]
fn a_stop_after_the_first_photo_leaves_one_done() {
    let (dir, files) = photos("stop", 3);
    let _clean = Clean(dir, files.clone());
    let cancel = Cancel::new();
    let raise = cancel.clone();
    let tl = counting(move |k, _| {
        if k == 1 {
            raise.cancel();
        }
        Ok(())
    });
    let steps = [Step::Look {}];
    let look = canvas_recipe();
    let job = EachJob { over: Over::Bench, targets: targets(&files), left_out: 0, steps: &steps, look: &look, skin_held: &[], export_dir: None, modules: false };
    let r = cancel.scope(|| run_each(&stub_cfg("http://127.0.0.1:1"), &tl, &job, &mut |_, _| {}));
    assert_eq!((r.done, r.stopped, r.failed.len()), (1, true, 0));
    assert!(saved(&files[0]).is_some() && saved(&files[1]).is_none() && saved(&files[2]).is_none());
    assert_eq!(english(&r.note()), "Stopped after 1 of 3 photo(s); the finished ones keep their new develop.");
}

/// One photo that cannot be read fails alone: the others finish, the line
/// gives the count and the first reason without the file's name, and the
/// planner's facts name the photo by its label and stay under 600 bytes.
/// Catches: the run stopped by one failure, or a file name told to the
/// planner.
#[test]
fn one_failing_photo_is_reported_and_the_others_finish() {
    let (dir, files) = photos("fail", 3);
    let _clean = Clean(dir, files.clone());
    let bad = files[1].clone();
    let tl = counting(move |_, p| if p == bad.as_path() { anyhow::bail!("{} could not be read", p.display()) } else { Ok(()) });
    let steps = [Step::Look {}];
    let look = canvas_recipe();
    let mut ticks = Vec::new();
    let job = EachJob { over: Over::Bench, targets: targets(&files), left_out: 0, steps: &steps, look: &look, skin_held: &[], export_dir: None, modules: false };
    let r = run_each(&stub_cfg("http://127.0.0.1:1"), &tl, &job, &mut |d, t| ticks.push((d, t)));
    assert_eq!((r.done, r.stopped), (2, false));
    assert_eq!(ticks, [(0, 3), (1, 3), (2, 3), (3, 3)], "progress before each photo and at the end");
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].0, "C");
    let name = files[1].file_name().unwrap().to_string_lossy().into_owned();
    assert!(r.failed[0].1.contains("could not be read") && !r.failed[0].1.contains(&name), "{}", r.failed[0].1);
    let line = english(&r.note());
    assert!(line.starts_with("Done on 2 of 3 photo(s). 1 failed; the first: ") && !line.contains(&name), "{line}");
    let facts = r.outcome().facts.to_string();
    assert!(facts.contains(r#""photo":"C""#) && !facts.contains(&name), "{facts}");
    assert!(saved(&files[0]).is_some() && saved(&files[2]).is_some());
    // The facts stay under 600 bytes whatever the failures say.
    let many = EachReport { failed: (0..9).map(|i| (bench_letter(i + 1), "x".repeat(100))).collect(), ..r };
    assert!(many.facts().to_string().len() < 600, "{}", many.facts());
}

/// Everything an `each` cannot run inside it is refused when the reply is
/// parsed, with the reason; so is an empty `each`, and a `look` outside one.
/// The steps it may run parse. Catches: a nested each, a box, another photo,
/// a generated picture or a history walk run on many photos.
#[test]
fn every_step_an_each_cannot_run_is_refused_at_parse() {
    let parse = |steps: serde_json::Value| parse_reply(&json!({"say": "", "steps": steps, "ask": null, "cannot": null}).to_string(), &[]);
    let inside = |inner: serde_json::Value| parse(json!([each("bench", json!([inner]))]));
    for (inner, why) in [
        (json!({"step": "measure", "other": "B", "areas": ["all"]}), "names another photo"),
        (json!({"step": "composite", "other": "B", "area": "all", "light": true, "grain": true, "dehaze": true}), "names another photo"),
        (json!({"step": "stack", "kind": "hdr", "frames": ["B"], "tripod": false}), "names another photo"),
        (json!({"step": "heal", "auto": true}), "a box or spots"),
        (json!({"step": "fill", "target": "box", "prompt": null}), "a box or spots"),
        (json!({"step": "reimagine", "prompt": "a painting"}), "generated picture"),
        (json!({"step": "fit"}), "generated picture"),
        (json!({"step": "undo", "n": 1}), "history"),
        (json!({"step": "redo", "n": 1}), "history"),
        (json!({"step": "use_card", "name": "Original"}), "history"),
        (json!({"step": "reset"}), "history"),
        (each("bench", json!([{"step": "look"}])), "cannot stand inside another"),
        (json!({"step": "adjust", "direction": "warmer", "from": "current", "refine": true}), "refine is not available"),
        (json!({"step": "frame", "crop": {"left": 0.1, "top": 0.1, "right": 0.9, "bottom": 0.9}, "aspect": null, "straighten_deg": null, "turn": null}), "only the aspect and the turn"),
        (json!({"step": "frame", "crop": null, "aspect": null, "straighten_deg": 2.0, "turn": null}), "only the aspect and the turn"),
    ] {
        let err = inside(inner.clone()).expect_err(&inner.to_string());
        assert!(err.to_string().contains("cannot run inside an each") && err.to_string().contains(why), "{inner}: {err}");
    }
    assert!(parse(json!([each("folder", json!([]))])).unwrap_err().to_string().contains("an each names no steps"));
    assert!(parse(json!([{"step": "look"}])).unwrap_err().to_string().contains("a look runs only inside an each"));
    let fine = json!([
        {"step": "look"}, {"step": "adjust", "direction": "warmer", "from": "current", "refine": false},
        {"step": "set", "values": [{"control": "sharpening", "value": 30}]}, {"step": "frame", "crop": null, "aspect": "3:2", "straighten_deg": null, "turn": 1},
        {"step": "denoise"}, {"step": "export", "format": null, "long_edge": null, "quality": null}, {"step": "save"}
    ]);
    assert!(parse(json!([each("folder", fine)])).is_ok(), "the steps an each may run");
    // The schema offers inside an each exactly the steps it may run.
    let schema = step_schema();
    let variant = schema["anyOf"].as_array().unwrap().iter().find(|v| v["properties"]["step"]["enum"] == json!(["each"])).unwrap();
    let inner: Vec<serde_json::Value> = variant["properties"]["steps"]["items"]["anyOf"].as_array().unwrap().iter().map(|v| v["properties"]["step"]["enum"][0].clone()).collect();
    let want: Vec<serde_json::Value> = INNER_STEPS.iter().map(|n| json!(n)).collect();
    assert_eq!(inner, want);
}

/// An `each` over the folder with no folder given is refused before
/// anything waits or runs, with its own line, and the planner hears it.
/// Catches: a plan card for a run that has no photos to run on.
#[test]
fn an_each_over_the_folder_without_a_folder_is_refused() {
    let (dir, files) = photos("no-folder", 1);
    let _clean = Clean(dir, files.clone());
    let (url, seen, handle) = stub_endpoint(vec![ok(reply("All of them.", json!([each("folder", json!([{"step": "look"}]))]))), ok(reply("There is no folder.", json!([])))]);
    let mut s = Session::with(&files[0], Vec::new(), EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools(), "give the folder this look", false, &Cancel::new());
    join_stub(handle);
    assert_eq!((t.planner_calls, seen.lock().unwrap().len()), (2, 2));
    assert!(t.waiting.is_empty(), "nothing waits");
    assert_eq!(t.ran.iter().map(|(_, o)| (o.ok, o.note.key)).collect::<Vec<_>>(), [(false, keys::EACH_NO_FOLDER)]);
}

/// The CLI end to end on a synthetic folder: `--folder` and an `each` with a
/// look and an export — the other two photos saved with the look and
/// exported to the delivery folder, the photograph untouched, the folder's
/// files as they were, the closing line counted. Catches: the photograph
/// among the targets, an export written into the photo folder, or the flag
/// not reaching the session.
#[test]
fn the_workshop_command_runs_an_each_over_a_folder() {
    let (dir, files) = photos("cli", 3);
    let _clean = Clean(dir.clone(), files.clone());
    let listing = |d: &Path| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()).collect();
        v.sort();
        v
    };
    let before = listing(&dir);
    let steps = json!([each("folder", json!([{"step": "look"}, {"step": "export", "format": "png", "long_edge": 32, "quality": null}]))]);
    let (url, _seen, handle) = stub_endpoint(vec![ok(reply("Every photo of the folder.", steps))]);
    let says = vec!["give the whole folder this look and export them".to_string()];
    let mut out = Vec::new();
    let args = Args { photo: &files[0], says: &says, bench: &[], yes: true, region: None, folder: Some(&dir), modules: false, plug_ins: false };
    super::run::cli(&stub_cfg(&url), &tools(), &args, &mut out).expect("the conversation runs");
    join_stub(handle);
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("ran each: ok") && text.contains("Done on 2 of 2 photo(s)."), "{text}");
    for p in &files[1..] {
        assert!(saved(p).is_some(), "saved");
        let exported = crate::pipeline::default_out(p, "workshop", "png");
        assert!(image::open(&exported).is_ok(), "exported to the delivery folder");
        let _ = std::fs::remove_file(exported);
    }
    assert!(saved(&files[0]).is_none(), "the photograph is not among them");
    assert_eq!(listing(&dir), before, "the photo folder is as it was");
}

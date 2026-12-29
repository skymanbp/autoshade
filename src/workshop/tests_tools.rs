//! The custom-module steps headless: `make_tool`, `tool` and `drop_tool` on a
//! synthetic photo, the switch, the schema offered and the words kept. No
//! model call but the loopback stub's; each test's modules carry its own
//! names and are removed when it ends.

use super::run::Session;
use super::tests::{frame_image, reply, stub_cfg, tools};
use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use crate::recipe::EditRecipe;
use serde_json::json;

/// A photo of its own for the test, and the modules it makes, removed when
/// it ends.
struct Clean(std::path::PathBuf, Vec<String>);
impl Drop for Clean {
    fn drop(&mut self) {
        for n in &self.1 {
            let _ = std::fs::remove_file(crate::custom::path(n));
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The photo is named after the test, so the masters its runs write to the
/// delivery folder (`<stem>.module.tif`) are its own.
fn photo(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = crate::test_dir(&format!("workshop-tools-{tag}"));
    let p = dir.join(format!("tools-{tag}-{}.png", std::process::id()));
    frame_image().save(&p).expect("write the test photo");
    (dir, p)
}

fn name(tag: &str) -> String {
    format!("t{}-{tag}", std::process::id())
}

/// A module that darkens by `k` (default one half): it changes every pixel
/// of the test photo, none of which is black.
fn make_dim(name: &str, script: &str) -> Step {
    Step::MakeTool {
        name: name.to_string(),
        title: "Dim".into(),
        description: "Darker by k.".into(),
        params: vec![crate::custom::Param { name: "k".into(), title: "Amount".into(), lo: 0.0, hi: 1.0, default: 0.5, ..Default::default() }],
        script: script.to_string(),
        replace: false,
    }
}

fn session(p: &std::path::Path, modules: bool) -> Session {
    let mut s = Session::with(p, Vec::new(), EditRecipe::default());
    s.modules = modules;
    s
}

/// `make_tool` tries the module on a small copy, keeps it, shows the try and
/// adds no card; one that changes no pixel is not kept; with the switch off
/// nothing is made. Catches: a module saved untried, a try that changed the
/// photo's state, a do-nothing module kept, or the switch ignored.
#[test]
fn make_tool_tries_the_module_then_keeps_it_and_the_photo_is_unchanged() {
    let (made, idle, off) = (name("made"), name("idle"), name("off"));
    let (dir, p) = photo("make");
    let _clean = Clean(dir, vec![made.clone(), idle.clone(), off.clone()]);
    let cfg = stub_cfg("http://127.0.0.1:1");
    let mut s = session(&p, true);
    let o = s.execute(&cfg, &tools(), &make_dim(&made, "out = src * k"));
    assert!(o.ok, "{}", english(&o.note));
    assert_eq!(o.note.key, keys::TOOL_MADE);
    assert!(english(&o.note).contains("changed 100.0 % of the pixels"), "{}", english(&o.note));
    assert!(o.preview.is_some(), "the try is shown");
    assert_eq!((s.cards.len(), o.new_card.as_deref()), (1, None), "no card, no master");
    assert_eq!(crate::custom::load(&made).expect("kept").script, "out = src * k");
    let again = s.execute(&cfg, &tools(), &make_dim(&made, "out = src * k * k"));
    assert!(!again.ok && english(&again.note).contains("exists already"), "{}", english(&again.note));
    let o = s.execute(&cfg, &tools(), &make_dim(&idle, "out = src + 0 * k"));
    assert!(!o.ok && english(&o.note).contains("changed no pixel"), "{}", english(&o.note));
    assert!(crate::custom::load(&idle).is_err(), "not kept");
    let o = session(&p, false).execute(&cfg, &tools(), &make_dim(&off, "out = src * k"));
    assert_eq!((o.ok, o.note.key), (false, keys::TOOLS_OFF));
    assert!(crate::custom::load(&off).is_err(), "nothing made while the switch is off");
}

/// `tool` runs a saved module over the user's box into a new card on a new
/// master: the box's half of the pixels changed and the rest not; a value it
/// does not take, a value outside its range and an unknown module are
/// refused before anything runs; `drop_tool` deletes it and the card stays.
/// Catches: the area ignored, a value past its range reaching the script,
/// or a delete that takes the cards with it.
#[test]
fn tool_runs_a_saved_module_over_its_area_and_drop_tool_deletes_it() {
    let dim = name("dim");
    let (dir, p) = photo("run");
    let _clean = Clean(dir, vec![dim.clone()]);
    let cfg = stub_cfg("http://127.0.0.1:1");
    let mut s = session(&p, true);
    assert!(s.execute(&cfg, &tools(), &make_dim(&dim, "out = src * k")).ok);
    s.region = Some(Region { left: 0.0, top: 0.0, right: 0.5, bottom: 1.0 });
    let value = |param: &str, value: f64| vec![ToolValue { param: param.into(), value }];
    let o = s.execute(&cfg, &tools(), &Step::Tool { name: dim.clone(), values: value("k", 0.25), area: Area::Box });
    assert!(o.ok, "{}", english(&o.note));
    assert_eq!((o.note.key, o.new_card.as_deref()), (keys::TOOL_RAN, Some("Dim 1")));
    let changed = o.facts["changed"].as_f64().unwrap();
    assert!((changed - 0.5).abs() < 0.03, "the box's half changed: {changed}");
    let master = s.card().origin.clone().expect("a new master");
    assert!(master.is_file());
    for (values, why) in [(value("radius", 1.0), "no parameter \"radius\""), (value("k", 3.0), "outside 0..1")] {
        let o = s.execute(&cfg, &tools(), &Step::Tool { name: dim.clone(), values, area: Area::All });
        assert!(!o.ok && english(&o.note).contains(why), "{why}: {}", english(&o.note));
    }
    let o = s.execute(&cfg, &tools(), &Step::Tool { name: name("none"), values: Vec::new(), area: Area::All });
    assert!(!o.ok && english(&o.note).contains("no module named"), "{}", english(&o.note));
    let o = s.execute(&cfg, &tools(), &Step::DropTool { name: dim.clone() });
    assert_eq!((o.ok, o.note.key), (true, keys::TOOL_DROPPED));
    assert!(crate::custom::load(&dim).is_err() && s.cards.iter().any(|c| c.name == "Dim 1"), "the module gone, its card kept");
    let _ = std::fs::remove_file(master);
}

/// A `tool` the planner asks for with a value its module does not take is
/// refused before it waits, inside an `each` too, and the planner hears why;
/// with the switch off an `each` holding a `tool` is refused the same way.
/// Catches: a plan card for a run that cannot happen.
#[test]
fn a_tool_that_cannot_run_is_refused_before_it_waits() {
    let dim = name("wait");
    let (dir, p) = photo("wait");
    let _clean = Clean(dir, vec![dim.clone()]);
    let cfg = stub_cfg("http://127.0.0.1:1");
    let mut s = session(&p, true);
    assert!(s.execute(&cfg, &tools(), &make_dim(&dim, "out = src * k")).ok);
    let bad = json!({"step": "tool", "name": dim, "values": [{"param": "radius", "value": 1}], "area": "all"});
    let inside = json!({"step": "each", "over": "bench", "steps": [{"step": "tool", "name": dim, "values": [], "area": "sky"}]});
    for (steps, modules, key) in [(json!([bad]), true, keys::REFUSED), (json!([inside]), false, keys::TOOLS_OFF)] {
        let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", reply("On it.", steps)), (200, "application/json", reply("That cannot run.", json!([])))]);
        s.modules = modules;
        let t = s.turn(&stub_cfg(&url), &tools(), "use my module", false, &Cancel::new());
        join_stub(handle);
        assert_eq!(seen.lock().unwrap().len(), 2, "the planner hears why");
        assert!(t.waiting.is_empty(), "nothing waits");
        assert_eq!(t.ran.iter().map(|(_, o)| (o.ok, o.note.key)).collect::<Vec<_>>(), [(false, key)]);
    }
}

/// The schema offers the three module steps, at the top and inside an
/// `each`, only while the switch is on; they make no paid call; and a
/// module's words are scrubbed of the secrets as `say` is. Catches: the
/// model offered a step the program will refuse, or a key written into a
/// module file.
#[test]
fn the_module_steps_are_offered_with_the_switch_and_their_words_are_scrubbed() {
    let tags = |schema: &serde_json::Value| -> (Vec<String>, Vec<String>) {
        let tag = |v: &serde_json::Value| v["properties"]["step"]["enum"][0].as_str().unwrap().to_string();
        let top = schema["properties"]["steps"]["items"]["anyOf"].as_array().unwrap();
        let each = top.iter().find(|v| tag(v) == "each").unwrap();
        (top.iter().map(tag).collect(), each["properties"]["steps"]["items"]["anyOf"].as_array().unwrap().iter().map(tag).collect())
    };
    let (top, inner) = tags(&reply_schema_for(false));
    assert!(MODULE_STEPS.iter().all(|m| !top.iter().any(|t| t == m) && !inner.iter().any(|t| t == m)), "{top:?} {inner:?}");
    assert_eq!(top.len(), STEP_NAMES.len() - 3);
    let (top, inner) = tags(&reply_schema_for(true));
    assert_eq!(top, STEP_NAMES);
    assert!(inner.iter().any(|t| t == "tool"));
    assert_eq!(reply_schema_for(true), reply_schema(), "on, the whole schema");
    for st in [make_dim("x", "out = src * k"), Step::Tool { name: "x".into(), values: Vec::new(), area: Area::All }, Step::DropTool { name: "x".into() }] {
        assert_eq!(st.paid_calls_at_most(), Spend::default(), "{}", st.name());
    }
    let mut step = serde_json::to_value(make_dim("scrub", "out = src * k")).unwrap();
    step["description"] = json!("Darker, key sk-test-123456 inside.");
    let text = json!({"say": "ok", "steps": [step], "ask": null, "cannot": null}).to_string();
    let got = parse_reply(&text, &["sk-test-123456"]).unwrap();
    let Step::MakeTool { description, .. } = &got.steps[0] else { panic!("a make_tool") };
    assert_eq!(description, "Darker, key [REDACTED] inside.");
}

/// The planner is given every plug-in that comes with the app whole, and one
/// sent back as the schema has it (every field there, null where empty) is
/// the same module; every role is offered and described, and a choice's words
/// are scrubbed. Catches: a rewrite that turns a plug-in's strip or point
/// into bare sliders, a role the planner never hears of, or the shipped
/// plug-ins grown past what the planner is given.
#[test]
fn the_planner_can_rewrite_a_plugin_with_its_controls() {
    let schema = step_schema().to_string();
    let recipe = EditRecipe::default();
    let cards = ["Original".to_string()];
    let lines: Vec<String> = Vec::new();
    let view = View { language: "English", card: "Original", recipe: &recipe, cards: &cards, bench: &[], canvas: "A", region: None, undo: 0, redo: 0, modules: Some(&lines), unpictured: &[] };
    let (system, _) = super::planner::request_text(&view, &Transcript::new(), "a glow");
    for r in crate::custom::ROLES {
        let word = serde_json::to_value(r).unwrap();
        assert!(schema.contains(&word.to_string()) && system.contains(&format!("role {}", word.as_str().unwrap())), "{word}");
    }
    let given = crate::custom::planner_lines();
    for name in ["highlight-bloom", "light-beams", "star-streaks"] {
        let m = crate::custom::load(name).unwrap();
        let line = given.iter().find_map(|l| l.strip_prefix(&format!("{name} — "))).expect("listed");
        let mut step: serde_json::Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{name} is not given whole: {e}"));
        for p in step["params"].as_array_mut().unwrap() {
            let empty = [("choices", json!([])), ("role", json!(null)), ("only", json!(null))];
            empty.into_iter().filter(|(k, _)| p.get(k).is_none()).collect::<Vec<_>>().into_iter().for_each(|(k, v)| p[k] = v);
        }
        (step["step"], step["name"], step["replace"]) = (json!("make_tool"), json!(name), json!(true));
        let got = parse_reply(&reply_json(&step), &[]).unwrap();
        let back = super::run::tools::module_of(&got.steps[0]).unwrap();
        assert_eq!((back.params, back.script.trim()), (m.params, m.script.trim()), "{name}");
    }
    let mut step = serde_json::to_value(make_dim("scrub", "out = src * k")).unwrap();
    step["params"][0]["choices"] = json!(["soft", "sk-test-123456"]);
    let got = parse_reply(&reply_json(&step).replace("0.5", "0.0"), &["sk-test-123456"]).unwrap();
    let Step::MakeTool { params, .. } = &got.steps[0] else { panic!("a make_tool") };
    assert_eq!(params[0].choices, ["soft", "[REDACTED]"]);
}

fn reply_json(step: &serde_json::Value) -> String {
    json!({"say": "ok", "steps": [step], "ask": null, "cannot": null}).to_string()
}

fn ok(body: String) -> (u16, &'static str, String) {
    (200, "application/json", body)
}

/// The masters the runs on `photo` wrote to the delivery folder, removed.
fn remove_masters(photo: &std::path::Path) {
    let stem = photo.file_stem().unwrap().to_string_lossy().into_owned();
    for e in std::fs::read_dir(crate::config::delivery_root()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with(&format!("{stem}.module")) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Through the stub planner: a script that fails its check comes back as the
/// refusal and is planned again; the second reply makes the module (its try
/// shown, its facts measured) and runs it into "Dim 1"; the photo's file is
/// as it was and the ledger counts the two planner calls only. Catches: a bad
/// script run anyway, a module step that spends a paid call, or a run that
/// writes over the photo.
#[test]
fn the_module_steps_run_through_the_planner_and_spend_no_paid_call() {
    let dim = name("turn");
    let (dir, p) = photo("turn");
    let _clean = Clean(dir, vec![dim.clone()]);
    let before = std::fs::read(&p).unwrap();
    let bad = serde_json::to_value(make_dim(&dim, "out = luma(src)")).unwrap();
    let make = serde_json::to_value(make_dim(&dim, "out = src * k")).unwrap();
    let tool = json!({"step": "tool", "name": dim, "values": [{"param": "k", "value": 0.25}], "area": "all"});
    let (url, seen, handle) = stub_endpoint(vec![ok(reply("Here it is.", json!([bad]))), ok(reply("Made, then run.", json!([make, tool])))]);
    let mut s = session(&p, true);
    let t = s.turn(&stub_cfg(&url), &tools(), "make me a dimmer and use it on this photo", true, &Cancel::new());
    join_stub(handle);
    assert_eq!((t.planner_calls, seen.lock().unwrap().len()), (2, 2));
    assert!(s.transcript.render(100_000).contains("out must be an image"), "the refusal is in the transcript");
    let ran: Vec<(&str, bool)> = t.ran.iter().map(|(st, o)| (st.name(), o.ok)).collect();
    assert_eq!(ran, [("make_tool", true), ("tool", true)], "{:?}", t.closing);
    let (made, run) = (&t.ran[0].1, &t.ran[1].1);
    assert!(made.preview.is_some() && made.facts["planes"].as_u64().is_some() && made.facts["changed"].as_f64() == Some(1.0), "{}", made.facts);
    assert!(made.facts.to_string().len() < 600, "the facts stay under 600 bytes");
    assert_eq!(run.new_card.as_deref(), Some("Dim 1"));
    assert_eq!(std::fs::read(&p).unwrap(), before, "the photo's file is as it was");
    assert_eq!(t.spend, Spend { analysis: 2, image: 0 }, "the planner's two calls and nothing else");
    remove_masters(&p);
}

/// A `tool` inside an `each` runs the module on every other bench photo, one
/// new master each, and leaves their files as they were. Catches: a module
/// that runs only on the canvas photo, or a switch the photos' sessions do
/// not get.
#[test]
fn a_tool_inside_an_each_runs_on_every_other_bench_photo() {
    let dim = name("each");
    let (dir, p) = photo("each-a");
    let (dir_b, b) = photo("each-b");
    let _clean = (Clean(dir, vec![dim.clone()]), Clean(dir_b, Vec::new()));
    let before = std::fs::read(&b).unwrap();
    let mut s = Session::with(&p, vec![b.clone()], EditRecipe::default());
    s.modules = true;
    assert!(s.execute(&stub_cfg("http://127.0.0.1:1"), &tools(), &make_dim(&dim, "out = src * k")).ok);
    let each = json!({"step": "each", "over": "bench", "steps": [{"step": "tool", "name": dim, "values": [], "area": "all"}]});
    let (url, _seen, handle) = stub_endpoint(vec![ok(reply("On the others too.", json!([each])))]);
    let t = s.turn(&stub_cfg(&url), &tools(), "use my dimmer on the other photo", true, &Cancel::new());
    join_stub(handle);
    assert_eq!(t.ran.iter().map(|(st, o)| (st.name(), o.ok, o.note.key)).collect::<Vec<_>>(), [("each", true, keys::EACH_DONE)]);
    assert!(t.closing.iter().any(|l| l == "Done on 1 of 1 photo(s)."), "{:?}", t.closing);
    assert_eq!(std::fs::read(&b).unwrap(), before, "the bench photo's file is as it was");
    let _ = std::fs::remove_dir_all(crate::store::develop_dir(&b));
    remove_masters(&b);
}

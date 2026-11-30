//! The built-in modules (`custom::builtin`): their place in the catalogue,
//! their names, their switches' defaults, the steps their buttons build, and
//! the refusal of a `tool` step that names one.

use super::builtin::{self, Choices, Input};
use super::*;
use crate::pair::{Area, Params};
use crate::workshop::Step;

const AREAS: [Area; 5] = [Area::All, Area::Sky, Area::Ground, Area::Subject, Area::Box];

/// The steps of a planner reply of `steps`, parsed as the planner's are.
fn parsed(steps: serde_json::Value) -> Vec<Step> {
    let text = serde_json::json!({"say": "", "steps": steps, "ask": null, "cannot": null}).to_string();
    crate::workshop::parse_reply(&text, &[]).expect("the reply parses").steps
}

fn button(title: &str) -> fn(&Choices) -> Option<Step> {
    let b = builtin::find("composite").expect("the composite is built in");
    b.buttons.iter().find(|x| x.title == title).unwrap_or_else(|| panic!("no button {title}")).build
}

/// The catalogue lists every built-in first, before the written modules,
/// and a written module saved beside it does not move it. The catalogue is
/// the same with the custom-modules switch on or off: the switch lives in
/// the window and the session and gates the written ones only (the window's
/// side is `ws_builtin_the_row_stands_first_with_the_switch_off_and_on`).
/// Catches: a built-in listed after the files, or hidden behind the switch.
#[test]
fn the_catalogue_lists_the_built_in_first() {
    let name = format!("t{}-first", std::process::id());
    save(&super::tests::glow(&name), true).expect("saved");
    let listed = list();
    let _ = std::fs::remove_file(path(&name));
    let n = builtin::ALL.len();
    assert!(n >= 1);
    for (l, b) in listed.iter().zip(&builtin::ALL) {
        assert!(matches!(l, Listed::BuiltIn(x) if x.name == b.name), "{l:?}");
    }
    assert!(listed[n..].iter().all(|l| !matches!(l, Listed::BuiltIn(_))), "no built-in after the files");
    assert!(listed[n..].iter().any(|l| matches!(l, Listed::Ok(m) if m.name == name)), "the written module is listed after them");
    assert!(planner_lines().iter().all(|l| !l.starts_with("composite ")), "the planner reads the written modules only");
    for b in &builtin::ALL {
        assert!(valid_name(b.name), "{} is a valid module name", b.name);
    }
}

/// No written module may take a built-in's name: saving, making, loading
/// and deleting one by that name are refused with the line that says it is
/// a built-in's; `drop_tool` too. Catches: a written "composite" saved over
/// the built-in, or the built-in deleted.
#[test]
fn a_written_module_cannot_take_a_built_in_name() {
    let want = "\"composite\" is the name of a built-in module, which cannot be written, replaced or deleted: a written module takes another name";
    assert_eq!(name_refusal("composite").as_deref(), Some(want));
    let m = super::tests::glow("composite");
    assert_eq!(m.check().unwrap_err(), want, "make_tool");
    assert_eq!(save(&m, true).unwrap_err(), want, "save, even when replacing is asked");
    assert!(!path("composite").exists(), "nothing written");
    assert_eq!(load("composite").unwrap_err(), want, "load");
    assert_eq!(delete("composite").unwrap_err(), want, "delete");
    assert_eq!(Step::DropTool { name: "composite".into() }.refusal().as_deref(), Some(want), "drop_tool");
}

/// A `tool` step naming a built-in is refused with the steps to use instead,
/// before any plan card: by the step's own check and in a planner reply.
/// Catches: a built-in run as a written module, or refused without naming
/// the step that does its work.
#[test]
fn a_tool_step_naming_a_built_in_names_the_step_to_use() {
    let want = "\"composite\" is a built-in module and runs as the measure or composite step, not as a tool: use that step";
    let tool = Step::Tool { name: "composite".into(), values: Vec::new(), area: Area::All };
    assert_eq!(tool.refusal().as_deref(), Some(want));
    let text = serde_json::json!({"say": "", "steps": [{"step": "tool", "name": "composite", "values": [], "area": "all"}], "ask": null, "cannot": null}).to_string();
    let e = crate::workshop::parse_reply(&text, &[]).unwrap_err().to_string();
    assert!(e.contains(want), "{e}");
}

/// The composite's switches start as the program's own default for a
/// composite — `pair::Params::default()`, which the pair CLI takes too: all
/// three on (the owner's ruling, 2026-11-30) — and no photo is chosen.
/// Catches: a third copy of the defaults that drifts from the program's.
#[test]
fn the_composites_switches_start_as_the_programs_own_default() {
    let b = builtin::find("composite").unwrap();
    let p = Params::default();
    let c = b.defaults();
    assert_eq!(c.switches, [p.light, p.grain, p.dehaze]);
    assert_eq!(c.switches, [true, true, true], "all three on");
    assert_eq!((c.photo, c.fill, c.area), (None, Vec::new(), p.area));
    let words: Vec<&str> = b.inputs.iter().filter_map(|i| if let Input::Switch { word, .. } = i { Some(*word) } else { None }).collect();
    assert_eq!(words, ["light", "grain", "dehaze"], "the switches in the step's order");
}

/// For every combination of the row's inputs — each area, each of the eight
/// switch settings, no fill or one or two fill photos — Run builds exactly
/// the `composite` the planner's JSON gives for the same choices, and Measure
/// the `measure` of that area; with no photo chosen neither builds a step.
/// Catches: a switch wired to another block, the fill dropped or reordered,
/// or a measure of other areas than the one chosen.
#[test]
fn the_rows_steps_equal_the_planners_for_every_choice() {
    let (run, measure) = (button("Run…"), button("Measure"));
    let mut n = 0;
    for area in AREAS {
        for bits in 0..8u8 {
            let switches = vec![bits & 1 != 0, bits & 2 != 0, bits & 4 != 0];
            for fill in [vec![], vec!["C".to_string()], vec!["C".to_string(), "D".to_string()]] {
                let c = Choices { photo: Some("B".into()), fill: fill.clone(), area, switches: switches.clone() };
                let want = parsed(serde_json::json!([{
                    "step": "composite", "other": "B", "area": area.name(),
                    "light": switches[0], "grain": switches[1], "dehaze": switches[2], "fill": fill
                }]));
                assert_eq!(run(&c).map(|s| vec![s]), Some(want), "{c:?}");
                let want = parsed(serde_json::json!([{"step": "measure", "other": "B", "areas": [area.name()]}]));
                assert_eq!(measure(&c).map(|s| vec![s]), Some(want), "{c:?}");
                n += 1;
            }
        }
    }
    assert_eq!(n, 5 * 8 * 3);
    let none = Choices { photo: None, ..builtin::find("composite").unwrap().defaults() };
    assert!(run(&none).is_none() && measure(&none).is_none(), "no step before a photo is chosen");
}

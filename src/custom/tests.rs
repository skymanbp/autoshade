//! The modules catalogue in the test store: names unique to each test, the
//! files removed when it ends.

use super::*;

pub(crate) fn glow(name: &str) -> Module {
    Module {
        format: FORMAT,
        name: name.to_string(),
        title: "Soft glow".into(),
        description: "A soft glow over the highlights.".into(),
        params: vec![Param { name: "strength".into(), title: "Strength".into(), lo: 0.0, hi: 1.0, default: 0.5 }],
        script: "halo = blur(max(src - 0.5, 0), 30)\nout = src + strength * halo".into(),
        made: 1_764_374_400,
    }
}

struct Gone(Vec<String>);
impl Drop for Gone {
    fn drop(&mut self) {
        for n in &self.0 {
            let _ = std::fs::remove_file(path(n));
        }
    }
}

/// Save, list (one corrupted file listed as refused, hiding nothing), load,
/// the replace rule, delete. Catches: a corrupted file that hides the
/// others, a save over an existing module without asking, or a file read
/// without its check.
#[test]
fn the_catalogue_saves_lists_replaces_and_deletes() {
    let tag = std::process::id();
    let (a, b, bad) = (format!("t{tag}-glow"), format!("t{tag}-dim"), format!("t{tag}-bad"));
    let _gone = Gone(vec![a.clone(), b.clone(), bad.clone()]);
    save(&glow(&a), false).expect("saved");
    let mut dim = glow(&b);
    dim.script = "out = src * 0.8".into();
    dim.params.clear();
    save(&dim, false).expect("saved");
    std::fs::write(path(&bad), b"{ not json").unwrap();
    let listed = list();
    let find = |n: &str| listed.iter().find(|l| matches!(l, Listed::Ok(m) if m.name == n) || matches!(l, Listed::Refused { name, .. } if name == n)).cloned();
    assert!(matches!(find(&a), Some(Listed::Ok(_))) && matches!(find(&b), Some(Listed::Ok(_))));
    assert!(matches!(find(&bad), Some(Listed::Refused { why, .. }) if why.contains("is not a module")), "{:?}", find(&bad));
    assert_eq!(load(&a).unwrap(), glow(&a));
    assert!(save(&glow(&a), false).unwrap_err().contains("exists already"), "no silent replace");
    let mut again = glow(&a);
    again.title = "Softer glow".into();
    save(&again, true).expect("replaced when asked");
    assert_eq!(load(&a).unwrap().title, "Softer glow");
    // A file whose script no longer checks is refused when read.
    let mut broken = glow(&b);
    broken.script = "out = luma(src)".into();
    std::fs::write(path(&b), serde_json::to_vec(&broken).unwrap()).unwrap();
    assert!(load(&b).unwrap_err().contains("out must be an image"), "the file is checked when read");
    delete(&a).expect("deleted");
    assert!(load(&a).unwrap_err().contains("no module named"));
    assert!(delete(&a).is_err(), "nothing left to delete");
}

/// One reason for a refused module name, wherever it is refused: writing a
/// module (`make_tool`, the module's own check), the `tool` and `drop_tool`
/// steps' checks, running or deleting one (`module run` loads it): a name
/// with `_`, one with a capital and one a byte over the limit are each
/// refused with the text and what a name may hold; a name with a dash
/// passes. Catches: a name refused without saying what to change (a
/// `soft_glow` module was refused only at run time, as "not a module name").
#[test]
fn a_refused_module_name_says_what_a_name_may_hold() {
    let long = "a".repeat(crate::library::NAME_MAX + 1);
    for bad in ["soft_glow", "Soft-glow", long.as_str()] {
        let want = format!("\"{}\" is not a module name: a name is 1 to 32 lowercase letters, digits and dashes", &bad[..bad.len().min(32)]);
        assert_eq!(name_refusal(bad).as_deref(), Some(want.as_str()), "{bad}");
        assert_eq!(glow(bad).check().unwrap_err(), want, "make_tool: {bad}");
        let area = crate::pair::Area::All;
        assert_eq!(crate::workshop::Step::Tool { name: bad.into(), values: Vec::new(), area }.refusal().as_deref(), Some(want.as_str()), "tool: {bad}");
        assert_eq!(crate::workshop::Step::DropTool { name: bad.into() }.refusal().as_deref(), Some(want.as_str()), "drop_tool: {bad}");
        assert_eq!(load(bad).unwrap_err(), want, "module run: {bad}");
        assert_eq!(delete(bad).unwrap_err(), want, "delete: {bad}");
    }
    assert_eq!(name_refusal("soft-glow"), None);
    assert!(glow("soft-glow").check().is_ok());
}

/// The fields' rules, the values a run takes, the planner's line and the
/// day. Catches: a parameter outside its range accepted, a missing value
/// not taken from the default, or the planner told an unquoted description.
#[test]
fn a_modules_fields_values_and_planner_line() {
    let m = glow("fields");
    assert!(m.check().is_ok());
    for (change, why) in [
        (Box::new(|m: &mut Module| m.name = "Bad Name".into()) as Box<dyn Fn(&mut Module)>, "\"Bad Name\" is not a module name: a name is 1 to 32 lowercase letters, digits and dashes"),
        (Box::new(|m: &mut Module| m.title = "x".repeat(65)), "title is 1 to 64"),
        (Box::new(|m: &mut Module| m.description = "x".repeat(301)), "at most 300 bytes"),
        (Box::new(|m: &mut Module| m.params[0].name = "9lives".into()), "is not a lowercase letter"),
        (Box::new(|m: &mut Module| m.params[0].default = 2.0), "lo < hi with its default"),
        (Box::new(|m: &mut Module| m.params = (0..7).map(|i| Param { name: format!("p{i}"), title: "P".into(), lo: 0.0, hi: 1.0, default: 0.5 }).collect()), "at most 6 parameters"),
        (Box::new(|m: &mut Module| m.format = 2), "format 2"),
    ] {
        let mut bad = m.clone();
        change(&mut bad);
        assert!(bad.check().unwrap_err().contains(why), "{why}: {:?}", bad.check());
    }
    assert_eq!(m.values(&[]).unwrap(), [0.5]);
    assert_eq!(m.values(&[("strength".into(), 0.9)]).unwrap(), [0.9]);
    assert!(m.values(&[("strength".into(), 3.0)]).unwrap_err().contains("outside 0..1"));
    assert!(m.values(&[("radius".into(), 1.0)]).unwrap_err().contains("no parameter \"radius\""));
    assert_eq!(m.planner_line(), "fields — \"A soft glow over the highlights.\"; parameters strength 0..1 (default 0.5)");
    assert_eq!(day(1_764_374_400), "2025-11-29");
    assert_eq!(day(0), "1970-01-01");
}

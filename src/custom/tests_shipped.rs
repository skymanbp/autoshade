//! The plug-ins that come with the program.

use super::applied::{render, Applied};
use super::presets::{self, Preset};
use super::{delete, delete_refusal, list, load, path, save, shipped, Listed, Module};
use image::{DynamicImage, Rgb, RgbImage};

/// Every one of them is a module the check takes, shows on a photo with a
/// lamp in it as soon as it is switched on, and its presets set sliders it
/// has. Catches: a file built in that no user could switch on, and a preset
/// that names a slider of an older version.
#[test]
fn every_shipped_plug_in_works_as_it_comes() {
    let night = DynamicImage::ImageRgb8(RgbImage::from_fn(960, 640, |x, y| if x.abs_diff(480) < 3 && y.abs_diff(200) < 3 { Rgb([255, 240, 210]) } else { Rgb([24, 26, 40]) }));
    let names: Vec<&str> = shipped::all().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["highlight-bloom", "light-beams", "star-streaks"]);
    for m in shipped::all() {
        assert_eq!(m.check().err(), None, "{}", m.name);
        assert!(render(night.clone(), &[Applied::new(m.clone())]) != night, "{} changes nothing", m.name);
        for p in shipped::presets(&m.name) {
            assert!(p.fixed);
            for (k, v) in &p.values {
                let q = m.params.iter().find(|q| q.name == *k).unwrap_or_else(|| panic!("{}: {k}", p.title));
                assert!((q.lo..=q.hi).contains(v), "{}: {k}", p.title);
            }
        }
    }
    assert_eq!(shipped::presets("highlight-bloom").len(), 6);
}

fn listed(name: &str) -> Vec<Module> {
    list().into_iter().filter_map(|l| if let Listed::Ok(m) = l { Some(m) } else { None }).filter(|m| m.name == name).collect()
}

/// A shipped plug-in and its presets cannot be deleted or written over; one
/// saved under its name on purpose stands in for it once, a file that cannot
/// be read does not, and deleting it brings the program's back. Catches: a
/// plug-in listed twice, or gone for good.
#[test]
fn a_shipped_plug_in_stays_and_a_saved_one_stands_in() {
    let came = shipped::find("light-beams").unwrap();
    assert_eq!(listed("light-beams"), std::slice::from_ref(came));
    assert!(delete("light-beams").is_err() && path("light-beams").parent().is_some());
    let own = Module { title: "Mine".into(), ..came.clone() };
    assert!(save(&own, false).is_err(), "only when asked to replace");
    let file = save(&own, true).unwrap();
    assert!(!shipped::is(&own) && shipped::is(came));
    assert_eq!((listed("light-beams"), load("light-beams").unwrap()), (vec![own.clone()], own));
    std::fs::write(&file, "{").unwrap();
    assert_eq!((listed("light-beams"), load("light-beams").unwrap()), (vec![came.clone()], came.clone()));
    assert_eq!(delete_refusal("light-beams"), None);
    delete("light-beams").unwrap();
    assert_eq!(load("light-beams").unwrap(), *came);

    let glow = shipped::find("highlight-bloom").unwrap();
    let values: Vec<f64> = glow.params.iter().map(|p| p.default).collect();
    let titles = || presets::list("highlight-bloom").unwrap().into_iter().map(|p: Preset| p.title).collect::<Vec<_>>();
    let before = titles();
    assert!(presets::delete("highlight-bloom", "Warm light").is_err() && presets::save(glow, "Warm light", &values).is_err());
    presets::save(glow, "mine", &values).unwrap();
    assert_eq!(titles(), [before.clone(), vec!["mine".to_string()]].concat());
    presets::delete("highlight-bloom", "mine").unwrap();
    assert_eq!(titles(), before);
}

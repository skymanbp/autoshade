//! What a plug-in's controls hold beyond sliders: choices, roles, the painted
//! area and the presets.

use super::applied::{clamp, control_names, render, with_peek, Applied};
use super::area::Area;
use super::{Module, Only, Param, Role};
use image::{DynamicImage, GrayImage, Luma, Rgb, RgbImage};

fn module() -> Module {
    let p = |name: &str, hi: f64, default: f64| Param { name: name.into(), title: name.into(), hi, default, ..Default::default() };
    let mut m = super::tests::glow("light");
    m.params = vec![
        Param { choices: vec!["soft".into(), "hard".into()], ..p("kind", 1.0, 0.0) },
        p("k", 1.0, 0.5),
        Param { only: Some(Only { param: "kind".into(), is: 1 }), ..p("edge", 1.0, 0.5) },
        Param { role: Some(Role::Hue), ..p("hue", 360.0, 40.0) },
        Param { role: Some(Role::Peek), ..p("peek", 1.0, 0.0) },
    ];
    m.script = "out = mix(src * (1 - k), src * 0, peek)".into();
    m
}

/// Each rule of the added fields refuses what breaks it, and a file without
/// them is written as before. Catches: a dropdown past its range, or a slider
/// shown for a choice that is not there.
#[test]
fn the_added_fields_are_checked() {
    assert_eq!(module().refusal(), None);
    type Break = fn(&mut Module);
    let breaks: [Break; 6] = [
        |m| m.params[0].hi = 3.0,
        |m| m.params[0].choices.truncate(1),
        |m| m.params[2].only = Some(Only { param: "kind".into(), is: 2 }),
        |m| m.params[2].only = Some(Only { param: "k".into(), is: 0 }),
        |m| m.params[3].hi = 100.0,
        |m| m.params[1].role = Some(Role::Peek),
    ];
    for (i, b) in breaks.iter().enumerate() {
        let mut m = module();
        b(&mut m);
        assert!(m.refusal().is_some(), "break {i}");
    }
    let old = serde_json::to_string(&super::tests::glow("old")).unwrap();
    assert!(!old.contains("choices") && !old.contains("role") && !old.contains("only"), "{old}");
}

/// The AI and the fit get the sliders that do something, never the choice nor
/// the eye. Catches: the AI changing the kind of light, or moving a slider
/// that is hidden.
#[test]
fn only_live_sliders_are_offered() {
    let mut a = Applied::new(module());
    assert_eq!(control_names(std::slice::from_ref(&a)), ["module.light.k", "module.light.hue"]);
    a.values[0] = 1.0;
    assert!(control_names(&[a]).contains(&"module.light.edge".to_string()));
}

/// The eye shows only inside its scope and never stays in a recipe.
/// Catches: an export that shows the workings instead of the photo.
#[test]
fn the_eye_never_reaches_a_recipe() {
    let img = || DynamicImage::ImageRgb8(RgbImage::from_pixel(8, 8, Rgb([200; 3])));
    let mut list = vec![Applied::new(module())];
    let plain = render(img(), &list);
    assert_ne!(with_peek(Some("light".into()), || render(img(), &list)), plain);
    assert_eq!(render(img(), &list), plain);
    list[0].values = vec![0.4, 0.5, 0.5, 40.0, 1.0];
    clamp(&mut list);
    assert_eq!((list[0].values[0], list[0].values[4]), (0.0, 0.0));
}

/// A painted area keeps the plug-in inside it, inverted outside it, and turns
/// with the photo. Catches: an area ignored, or left lying when the photo is
/// turned.
#[test]
fn a_painted_area_holds_the_plug_in() {
    let img = || DynamicImage::ImageRgb8(RgbImage::from_pixel(40, 20, Rgb([200; 3])));
    let left = GrayImage::from_fn(40, 20, |x, _| Luma([if x < 20 { 255 } else { 0 }]));
    let mut a = Applied::new(module());
    a.area = Area::painted(&left, false);
    let at = |a: &Applied, x: u32, y: u32| render(img(), std::slice::from_ref(a)).to_rgb8().get_pixel(x, y).0[0];
    assert!(at(&a, 2, 10) < 200 && at(&a, 37, 10) == 200);
    let mut other = a.clone();
    other.area.as_mut().unwrap().inverted = true;
    assert!(at(&other, 2, 10) == 200 && at(&other, 37, 10) < 200);
    a.area.as_mut().unwrap().turn(crate::render::quarter_turn_orientation(1));
    let g = a.area.as_ref().unwrap().weights_painted().unwrap();
    assert_eq!((g.dimensions(), g.get_pixel(10, 2).0[0], g.get_pixel(10, 37).0[0]), ((20, 40), 255, 0));
    assert_eq!(Area::painted(&GrayImage::new(4, 4), false), None);
}

/// A preset comes back on the sliders it names, inside their ranges, the rest
/// at their defaults. Catches: a preset of an older module shifting onto the
/// wrong sliders.
#[test]
fn a_preset_is_kept_by_slider_name() {
    let p = super::presets::Preset { title: "one".into(), values: [("k".to_string(), 9.0), ("gone".to_string(), 1.0)].into(), fixed: false };
    assert_eq!(p.on(&module()), [0.0, 1.0, 0.5, 40.0, 0.0]);
}

fn banded() -> Module {
    let mut m = module();
    m.params.truncate(2);
    for (role, hi, prefix) in [(Role::Lights, 100.0, "l"), (Role::Hues, 360.0, "h")] {
        for (k, default) in [0.0, 0.0, hi, hi].into_iter().enumerate() {
            m.params.push(Param { name: format!("{prefix}{k}"), title: "Band".into(), hi, default, role: Some(role), ..Default::default() });
        }
    }
    m.script = "out = src * (1 - k) + 0 * (l0 + h0)".into();
    m
}

/// A band is four parameters in a row, and stays in its order whatever moves
/// one of them; the AI and the fit get its two edges only. Catches: a band
/// with an end missing, an edge past the other, and a band across red read as
/// every other hue.
#[test]
fn a_band_is_four_values_in_order() {
    let m = banded();
    assert_eq!(m.check().err(), None);
    type Break = fn(&mut Module);
    let breaks: [Break; 4] = [|m| { m.params.pop(); }, |m| m.params[3].hi = 50.0, |m| m.params[2].default = 60.0, |m| m.params.swap(1, 4)];
    for (i, b) in breaks.iter().enumerate() {
        let mut m = banded();
        b(&mut m);
        assert!(m.refusal().is_some(), "break {i}");
    }
    let (lights, hues) = (m.bands()[0], m.bands()[1]);
    let set = |b: super::Band, four: [f64; 4]| {
        let mut v = vec![0.0; 10];
        v[b.at..b.at + 4].copy_from_slice(&four);
        b.settle(&mut v);
        v[b.at..b.at + 4].to_vec()
    };
    assert_eq!(set(lights, [40.0, 30.0, 20.0, 10.0]), [30.0, 30.0, 30.0, 30.0]);
    assert_eq!(set(hues, [0.0, 0.0, 360.0, 360.0]), [0.0, 0.0, 360.0, 360.0]);
    assert_eq!(set(hues, [330.0, 340.0, 20.0, 40.0]), [330.0, 340.0, 20.0, 40.0], "across red");
    assert_eq!(set(hues, [50.0, 40.0, 80.0, 70.0]), [40.0, 40.0, 80.0, 80.0], "a soft end behind its edge goes");
    let names = control_names(&[Applied::new(m)]);
    assert_eq!(names, ["module.light.k", "module.light.l1", "module.light.l2", "module.light.h1", "module.light.h2"]);
}

/// The Workshop's version taken onto a photo keeps the sliders both have.
/// Catches: values shifted onto their neighbours, or a photo offered a version
/// it already has.
#[test]
fn a_photo_takes_the_workshops_version_and_keeps_its_sliders() {
    let mut a = Applied::new(module());
    a.values[1] = 0.8;
    assert!(!a.outdated(&Module { made: 99, ..module() }));
    let now = banded();
    assert!(a.outdated(&now));
    a.renew(&now);
    assert_eq!(a.values, [0.0, 0.8, 0.0, 0.0, 100.0, 100.0, 0.0, 0.0, 360.0, 360.0]);
    assert!(!a.outdated(&now));
}

fn placed() -> Module {
    let mut m = module();
    let at = |name: &str, role| Param { name: name.into(), title: name.into(), lo: -0.5, hi: 1.5, default: 0.5, role: Some(role), ..Default::default() };
    m.params.extend([at("px", Role::Across), at("py", Role::Down)]);
    m
}

/// A point is an across and a down of one range, alike past both edges.
/// Catches: half a point, or one a turned photo would push off its slider.
#[test]
fn a_point_is_whole_or_refused() {
    assert_eq!((placed().refusal(), placed().point()), (None, Some((5, 6))));
    type Break = fn(&mut Module);
    let breaks: [Break; 4] = [
        |m| drop(m.params.pop()),
        |m| m.params[6].role = Some(Role::Across),
        |m| m.params[6].lo = 0.0,
        |m| (m.params[6].lo, m.params[6].hi) = (0.0, 1.0),
    ];
    for (i, b) in breaks.iter().enumerate() {
        let mut m = placed();
        b(&mut m);
        assert!(m.refusal().is_some(), "break {i}");
    }
}

/// A placed point stays on its spot when the photo is turned. Catches: a lamp
/// left where another part of the photo now is.
#[test]
fn a_placed_point_turns_with_the_photo() {
    let mut a = Applied::new(placed());
    (a.values[5], a.values[6]) = (0.25, -0.5);
    a.turn(crate::render::quarter_turn_orientation(1));
    assert_eq!(a.values[5..7], [1.5, 0.25]);
    a.turn(crate::render::quarter_turn_orientation(3));
    assert_eq!(a.values[5..7], [0.25, -0.5]);
}

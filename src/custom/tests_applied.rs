//! Modules as controls of the develop.

use super::applied::{clamp, Applied, APPLIED_MAX};
use crate::recipe::{Crop, EditRecipe};
use crate::render::{frame_and_finish, CropPolicy, FilmScale};
use image::{DynamicImage, GenericImageView, Rgb, RgbImage};

fn dim(name: &str) -> Applied {
    let mut m = super::tests::glow(name);
    m.params = vec![super::Param { name: "k".into(), title: "How much".into(), lo: 0.0, hi: 1.0, default: 0.5, ..Default::default() }];
    m.script = "out = src * (1 - k * x)".into();
    Applied::new(m)
}

fn finish(r: &EditRecipe, policy: CropPolicy) -> DynamicImage {
    let img = DynamicImage::ImageRgb8(RgbImage::from_pixel(80, 40, Rgb([200, 180, 160])));
    frame_and_finish(img, r, &r.lens_profile, FilmScale::of(None, 80, 40), policy)
}

/// The recipe keeps its modules over a save, renders them on the WHOLE frame
/// whether or not the crop is cut, and an off one or a recipe without any
/// changes no pixel and costs no bytes. Catches: a module run after the crop
/// (the export would show another picture than the canvas), or old recipes
/// written differently.
#[test]
fn a_module_on_a_photo_is_saved_and_drawn_the_same_in_preview_and_export() {
    let bare = EditRecipe::default();
    assert!(!serde_json::to_string(&bare).unwrap().contains("modules"));
    let mut r = EditRecipe { modules: vec![dim("dim")], crop: Some(Crop { left: 0.5, top: 0.0, right: 1.0, bottom: 1.0 }), ..Default::default() };
    r.clamp();
    let back: EditRecipe = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(back, r);
    let (keep, cut) = (finish(&r, CropPolicy::Keep), finish(&r, CropPolicy::Cut));
    assert_eq!((cut.width(), keep.width()), (40, 80));
    assert_eq!(cut.get_pixel(10, 5), keep.get_pixel(50, 5), "the crop shows the canvas's own pixels");
    assert!(keep.get_pixel(79, 5).0[0] < keep.get_pixel(0, 5).0[0], "the module ran");
    r.modules[0].on = false;
    assert_eq!(finish(&r, CropPolicy::Keep), finish(&bare, CropPolicy::Keep));
}

/// What a hand-edited file may hold comes back inside the rules. Catches: a
/// broken script, a second copy, or a slider off its range reaching a render.
#[test]
fn the_clamp_keeps_only_modules_that_can_run() {
    let mut broken = dim("broken");
    broken.module.script = "out = nothing".into();
    let mut wild = dim("wild");
    wild.values = vec![9.0, 1.0];
    let mut short = dim("short");
    short.values.clear();
    let mut list = vec![broken, wild.clone(), wild, short];
    clamp(&mut list);
    assert_eq!(list.iter().map(|a| (a.module.name.as_str(), a.values.clone())).collect::<Vec<_>>(), [("wild", vec![1.0]), ("short", vec![0.5])]);
    let mut many: Vec<Applied> = (0..APPLIED_MAX + 2).map(|i| dim(&format!("m{i}"))).collect();
    clamp(&mut many);
    assert_eq!(many.len(), APPLIED_MAX);
}

/// The search finds the slider a picture was made with, and switches a module
/// that explains nothing off with its slider as it was. Catches: a search
/// stuck on its start, or a useless module left on.
#[test]
fn the_search_finds_the_slider_and_drops_a_useless_module() {
    let img = || DynamicImage::ImageRgb8(RgbImage::from_fn(60, 40, |x, y| Rgb([(x * 4) as u8, (y * 6) as u8, 120])));
    let mut made = dim("dim");
    made.values[0] = 0.83;
    let target = super::applied::render(img(), &[made]).to_rgb8();
    let mut flip = dim("flip");
    flip.module.script = "out = src * (1 - 0.5 * k * y)".into();
    let (found, e) = found_over(&img(), &DynamicImage::ImageRgb8(target), &[dim("dim"), flip]);
    assert!((found[0].values[0] - 0.83).abs() < 0.02 && found[0].on, "{found:?}");
    assert!(!found[1].on && found[1].values == [0.5], "the useless one is off, its slider as it was");
    assert!(e < 5e-3, "{e}");
}

/// [`super::applied::search`] over `photo` toward `target`, by mean difference.
fn found_over(photo: &DynamicImage, target: &DynamicImage, start: &[Applied]) -> (Vec<Applied>, f32) {
    let target = crate::fit::pixels_of(target);
    let draw = |l: &[Applied]| crate::fit::pixels_of(&super::applied::render(photo.clone(), l));
    let err = |px: &[[f32; 3]]| px.iter().zip(&target).map(|(p, q)| (0..3).map(|c| (p[c] - q[c]).abs()).sum::<f32>()).sum::<f32>() / (3 * px.len()) as f32;
    super::applied::search(start, &super::applied::Ruler { draw: &draw, err: &err, gain: &|a, b| err(b) - err(a), quantum: 1e-3 })
}

/// A wide, weak glow is found from a start that is narrow, starts too low and
/// is far too strong, where none at all is closer than the start. Catches: the
/// search turning the strength to nothing first, which leaves every other
/// slider dead and the plug-in off.
#[test]
fn a_start_that_is_too_strong_is_not_turned_off() {
    let photo = DynamicImage::ImageRgb8(RgbImage::from_fn(96, 64, |x, y| {
        let lamp = (x as i32 - 30).pow(2) + (y as i32 - 30).pow(2) < 60;
        Rgb([if lamp { 250 } else { 40 + ((x / 5 + y / 7) % 6) as u8 * 22 }; 3])
    }));
    let p = |name: &str, hi: f64, default: f64| super::Param { name: name.into(), title: name.into(), lo: 0.0, hi, default, ..Default::default() };
    let mut m = super::tests::glow("glow");
    m.params = vec![p("strength", 100.0, 100.0), p("size", 100.0, 5.0), p("start", 1.0, 0.05)];
    m.script = "l = blur(src * smoothstep(start, start + 0.1, luma(src)), size * 2 + 1)\nout = src + (1 - src) * clamp(l * strength / 25, 0, 1)".into();
    let start = Applied::new(m);
    let mut made = start.clone();
    made.values = vec![22.0, 60.0, 0.5];
    let target = super::applied::render(photo.clone(), &[made]);
    let (found, e) = found_over(&photo, &target, std::slice::from_ref(&start));
    assert!(found[0].on && e < 0.004, "{e} {:?}", found[0].values);
}

/// A tint is found together with its hue, from none of either. Catches: a
/// blue light solved as a grey one, because the hue moved alone does nothing
/// and the tint moved alone is the wrong colour.
#[test]
fn a_tint_is_found_with_its_hue() {
    use super::{Param, Role};
    let photo = DynamicImage::ImageRgb8(RgbImage::from_fn(60, 40, |x, y| Rgb([(x * 3 + 40) as u8, (y * 4 + 40) as u8, 120])));
    let p = |name: &str, hi: f64, default: f64, role| Param { name: name.into(), title: name.into(), lo: 0.0, hi, default, role: Some(role), ..Default::default() };
    let mut m = super::tests::glow("tint");
    m.params = vec![p("hue", 360.0, 35.0, Role::Hue), p("tint", 100.0, 0.0, Role::Tint)];
    m.script = "cr = curve(hue, 0, 1, 60, 1, 120, 0, 240, 0, 300, 1, 360, 1)\ncg = curve(hue, 0, 0, 60, 1, 180, 1, 240, 0, 360, 0)\n\
cb = curve(hue, 0, 0, 120, 0, 180, 1, 300, 1, 360, 0)\nl = luma(src)\nout = mix(src, rgb(l * cr, l * cg, l * cb), tint / 100)".into();
    let start = Applied::new(m);
    let mut made = start.clone();
    made.values = vec![212.0, 45.0];
    let target = super::applied::render(photo.clone(), &[made]);
    let (found, e) = found_over(&photo, &target, std::slice::from_ref(&start));
    assert!(found[0].on && e < 0.004 && (found[0].values[0] - 212.0).abs() < 8.0, "{e} {:?}", found[0].values);
}

/// Only a module that is on is offered to the AI, by names that find their
/// slider again; with none on the request says nothing. Catches: an off
/// plug-in the AI could still move.
#[test]
fn only_a_module_that_is_on_is_offered_to_the_ai() {
    use super::applied::{control_names, locate, request_words};
    let mut list = vec![dim("one"), dim("two")];
    list[0].on = false;
    assert_eq!(control_names(&list), ["module.two.k"]);
    assert_eq!((locate(&list, "module.two.k"), locate(&list, "module.one.k")), (Some((1, 0)), None));
    let words = request_words(&list).unwrap();
    assert!(words.contains("module.two.k") && !words.contains("module.one"));
    list[1].on = false;
    assert_eq!(request_words(&list), None);
}

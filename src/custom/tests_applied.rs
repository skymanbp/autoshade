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
    let err = |l: &[Applied]| {
        let got = super::applied::render(img(), l).to_rgb8();
        got.iter().zip(target.iter()).map(|(a, b)| f32::from(a.abs_diff(*b)) / 255.0).sum::<f32>() / got.len() as f32
    };
    let (found, e) = super::applied::search(&[dim("dim"), flip], 1e-3, &err);
    assert!((found[0].values[0] - 0.83).abs() < 0.02 && found[0].on, "{found:?}");
    assert!(!found[1].on && found[1].values == [0.5], "the useless one is off, its slider as it was");
    assert!(e < 5e-3, "{e}");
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

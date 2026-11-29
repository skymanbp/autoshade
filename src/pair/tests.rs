//! The pair core: the loader, the stack pre-flight, the area masks, the
//! measure facts, the refusals' serial form, the user's box on the master
//! frame and the synthetic pair itself.

use std::cell::Cell;

use super::fixtures::{generate, Spec, SyntheticPair};
use super::regions::{mask, Cut, Segmenter};
use super::*;
use crate::render::{BakedGeometry, BasePart};

fn fixture() -> SyntheticPair {
    generate(&Spec::default())
}

/// The largest absolute channel difference between two pixel lists.
fn max_diff(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
    a.iter().zip(b).flat_map(|(p, q)| (0..3).map(move |c| (p[c] - q[c]).abs())).fold(0.0, f32::max)
}

fn geometry(lens: &str) -> BakedGeometry {
    BakedGeometry {
        version: 1,
        lens_profile: lens.to_string(),
        distortion: true,
        ca: false,
        vignette: false,
        manual_distortion: 0.0,
        knots: String::new(),
    }
}

/// Two PNGs of different sizes load at full size as they were written
/// (16-bit, so to within one 16-bit step), each through the one base part,
/// and the working form caps EACH long edge at the cap and keeps each aspect.
#[test]
fn pair_loader_reads_two_sizes_in_full_and_working_form() {
    let fx = fixture();
    let dir = crate::test_dir("pair-load");
    let (a, b) = fx.write_pngs(&dir).unwrap();
    let part = BasePart::default();

    let full = load::load_full(load::Photo::itself(&a), load::Photo::itself(&b), &part).unwrap();
    assert_eq!(full.a.size(), (480, 320));
    assert_eq!(full.b.size(), (500, 360));
    assert_eq!((full.a.baked.clone(), full.b.baked.clone()), (None, None));
    let step = 1.0 / 65535.0;
    assert!(max_diff(&full.a.px, &fx.pair.a.px) <= step, "A reads back as written");
    assert!(max_diff(&full.b.px, &fx.pair.b.px) <= step, "B reads back as written");

    let work = load::load_working(load::Photo::itself(&a), load::Photo::itself(&b), &part, 240).unwrap();
    assert_eq!(work.a.w.max(work.a.h), 240);
    assert_eq!(work.b.w.max(work.b.h), 240);
    let aspect = |f: &Frame| f.w as f32 / f.h as f32;
    assert!((aspect(&work.a) - 1.5).abs() < 0.02, "A keeps its aspect: {:?}", work.a.size());
    assert!((aspect(&work.b) - 500.0 / 360.0).abs() < 0.02, "B keeps its own: {:?}", work.b.size());
    assert_eq!(work.a.px.len(), work.a.w * work.a.h);

    // A cap over the long edge does not enlarge.
    let big = load::load(load::Photo::itself(&a), load::Photo::itself(&b), &part, Some(4000)).unwrap();
    assert_eq!((big.a.size(), big.b.size()), ((480, 320), (500, 360)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The stack pre-flight names the check that fails: the lens frame first, as
/// the stack makes it, then the size; a photo it cannot read is named too.
#[test]
fn pair_stack_compatible_names_the_failing_check() {
    let fx = fixture();
    let (a, b) = (&fx.pair.a, &fx.pair.b);
    assert_eq!(load::stack_compatible(a, a), Ok(()));
    assert_eq!(load::stack_compatible(a, b), Err(Refusal::NotSameSize { a: (480, 320), b: (500, 360) }));
    let lensed = Frame { baked: Some(geometry("camera")), ..a.clone() };
    assert_eq!(load::stack_compatible(a, &lensed), Err(Refusal::NotSameLens));
    let other_lens = Frame { baked: Some(geometry("adobe:Other")), ..lensed.clone() };
    assert_eq!(load::stack_compatible(&lensed, &other_lens), Err(Refusal::NotSameLens));
    let both = Frame { baked: Some(geometry("camera")), ..b.clone() };
    assert_eq!(load::stack_compatible(a, &both), Err(Refusal::NotSameLens), "the lens check comes first");

    let dir = crate::test_dir("pair-preflight");
    let (pa, pb) = fx.write_pngs(&dir).unwrap();
    let part = BasePart::default();
    assert_eq!(load::stack_compatible_files(&pa, &pa, &part), Ok(()));
    assert_eq!(
        load::stack_compatible_files(&pa, &pb, &part),
        Err(Refusal::NotSameSize { a: (480, 320), b: (500, 360) })
    );
    match load::stack_compatible_files(&pa, &dir.join("missing.png"), &part) {
        Err(Refusal::Unreadable { photo, .. }) => assert_eq!(photo, "B"),
        other => panic!("a missing photo is unreadable, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `all`, `box`, `sky` and `ground` are exact against a fake segmenter: all
/// ones, the box's pixel centres, the segmenter's own sky (to its 8-bit
/// step) and one minus it.
#[test]
fn pair_masks_are_exact_against_a_fake_segmenter() {
    let fx = fixture();
    let a = &fx.pair.a;
    let size = (a.w, a.h);
    let seg = fx.segmenter();
    let seg: Option<&Segmenter<'_>> = Some(&*seg);

    let all = mask(a, size, Area::All, None, None).unwrap();
    assert!(all.v.iter().all(|&v| v == 1.0));

    let r = Rect { left: 0.25, top: 0.5, right: 0.5, bottom: 0.75 };
    let boxed = mask(a, size, Area::Box, Some(r), None).unwrap();
    // Centres (x + 0.5) / 480 in [0.25, 0.5] → x in 120..=239; rows 160..=239.
    for y in 0..a.h {
        for x in 0..a.w {
            let want = (120..240).contains(&x) && (160..240).contains(&y);
            assert_eq!(boxed.v[y * a.w + x] == 1.0, want, "box at ({x}, {y})");
        }
    }
    assert!((boxed.share() - 120.0 * 80.0 / (480.0 * 320.0)).abs() < 1e-6);

    let sky = mask(a, size, Area::Sky, None, seg).unwrap();
    let ground = mask(a, size, Area::Ground, None, seg).unwrap();
    for k in 0..a.w * a.h {
        assert!((sky.v[k] - fx.truth.sky_a.v[k]).abs() <= 0.5 / 255.0 + 1e-6, "sky at {k}");
        assert_eq!(ground.v[k], 1.0 - sky.v[k], "ground is 1 − sky at {k}");
    }

    // At another size the segmenter's mask is resized onto it.
    let half = mask(a, (240, 160), Area::Sky, None, seg).unwrap();
    assert_eq!((half.w, half.h, half.v.len()), (240, 160, 240 * 160));
    assert!((half.share() - fx.truth.sky_a.share()).abs() < 0.01);
}

/// Each typed refusal fires: no segmenter for sky, ground and subject; no box
/// drawn; an area under 1 % (a sliver of a box, an empty sky); a segmenter
/// that fails. And sky and ground share one cut.
#[test]
fn pair_masks_refuse_with_their_kind() {
    let fx = fixture();
    let a = &fx.pair.a;
    let size = (a.w, a.h);
    for area in [Area::Sky, Area::Ground, Area::Subject] {
        assert_eq!(mask(a, size, area, None, None), Err(Refusal::NoSegmenter { area }));
    }
    assert_eq!(mask(a, size, Area::Box, None, None), Err(Refusal::NoBox));
    let sliver = Rect { left: 0.0, top: 0.0, right: 0.05, bottom: 0.1 };
    match mask(a, size, Area::Box, Some(sliver), None) {
        Err(Refusal::TooSmall { area: Area::Box, share }) => assert!(share < 0.01 && share > 0.0),
        other => panic!("a sliver is too small, got {other:?}"),
    }
    let empty: Box<Segmenter<'_>> = Box::new(|_, f| Ok(image::GrayImage::new(f.width(), f.height())));
    assert!(matches!(
        mask(a, size, Area::Sky, None, Some(&*empty)),
        Err(Refusal::TooSmall { area: Area::Sky, share }) if share == 0.0
    ));
    let seg = fx.segmenter();
    assert!(matches!(
        mask(a, size, Area::Subject, None, Some(&*seg)),
        Err(Refusal::SegmenterFailed { area: Area::Subject, .. })
    ));

    let calls = Cell::new(0);
    let counting: Box<Segmenter<'_>> = Box::new(|cut, f| {
        calls.set(calls.get() + 1);
        assert_eq!(cut, Cut::Sky);
        (seg)(cut, f)
    });
    let masks = Masks::cut(a, size, &[Area::Sky, Area::Ground, Area::All], None, Some(&*counting)).unwrap();
    assert_eq!(calls.get(), 1, "sky and ground share one cut, all needs none");
    assert!(masks.get(Area::Ground).is_ok());
    assert_eq!(masks.get(Area::Subject), Err(Refusal::NoSegmenter { area: Area::Subject }));
}

/// The measure facts of a three-region alignment and three disagreements,
/// every number at its widest, stay under the transcript's 600-byte cut, and
/// say `covered` only where B misses part of an area.
#[test]
fn pair_measure_facts_stay_under_600_bytes() {
    let fit = |area, tier, covered| RegionFit { area, tier, err_px: 123.456, p90_px: 456.7, covered, share: 0.4567 };
    let align = AlignReport {
        scale: 1.0712345,
        rotation_deg: -12.345,
        size_a: (1600, 1067),
        size_b: (1600, 1200),
        full_scale: 1.0,
        detail: Default::default(),
        regions: vec![
            fit(Area::Sky, Tier::Pixel, 1.0),
            fit(Area::Ground, Tier::Outline, 0.9712),
            fit(Area::Subject, Tier::None, 0.5),
        ],
    };
    let d = |area, kind| Disagreement { area, kind, share: 0.123456, px: 99.876 };
    let check = CheckReport {
        disagree: vec![
            d(Area::Ground, DisagreeKind::Geometry),
            d(Area::Ground, DisagreeKind::Light),
            d(Area::Subject, DisagreeKind::Content),
        ],
        ev: -1.2345,
        replace: vec![Area::Sky, Area::Ground],
        borrow_texture: vec![Area::Sky],
    };
    let facts = align.facts("B", &check);
    let text = facts.to_string();
    assert!(text.len() < 600, "{} bytes: {text}", text.len());
    assert_eq!(facts["scale"], 1.07);
    assert_eq!(facts["rot"], -12.3);
    assert_eq!(facts["regions"][1]["tier"], "outline");
    assert_eq!(facts["regions"][1]["covered"], 0.97);
    assert!(facts["regions"][0].get("covered").is_none(), "a fully covered area says nothing: {text}");
    assert_eq!(facts["disagree"][2]["kind"], "content");
    assert_eq!(facts["can"]["borrow_texture"][0], "sky");

    // An unmeasured error is null, not a number the planner could read.
    let mut nan = align.clone();
    nan.regions[0].err_px = f32::NAN;
    assert!(nan.facts("B", &check)["regions"][0]["err"].is_null());
}

/// Refusals and caveats serialise as the workshop reads them.
#[test]
fn pair_refusals_and_caveats_serialise() {
    let json = serde_json::to_string(&Refusal::TooSmall { area: Area::Box, share: 0.005 }).unwrap();
    assert_eq!(json, r#"{"refused":"too_small","area":"box","share":0.005}"#);
    assert!(Refusal::NoBox.why().contains("box"));
    let caveat = serde_json::to_string(&Caveat::Uncovered { area: Area::Ground, share: 0.25 }).unwrap();
    assert_eq!(caveat, r#"{"caveat":"uncovered","area":"ground","share":0.25}"#);
}

/// The fixture is one pair per seed, and another seed is another pair.
#[test]
fn pair_fixture_is_deterministic() {
    assert_eq!(fixture(), fixture());
    let other = generate(&Spec { seed: 7, ..Spec::default() });
    assert_ne!(other.pair.a.px, fixture().pair.a.px);
}

/// Across the scales the aligner is held to (0.7–1.4), both patches stay
/// whole inside B's view, so a test at any of them can assert against them.
#[test]
fn pair_fixture_patches_stay_in_view_from_scale_0_7_to_1_4() {
    for scale in [0.7, 1.0, 1.4] {
        let mut spec = Spec::default();
        spec.transform.scale = scale;
        let t = generate(&spec).truth;
        for m in [&t.parallax_a, &t.unrelated_a] {
            assert!(m.v.iter().zip(&t.covered_a).all(|(&v, &c)| v == 0.0 || c), "a patch leaves B's view at ×{scale}");
        }
        assert!(t.parallax_b.iter().any(|&p| p) && t.unrelated_b.iter().any(|&p| p));
    }
}

/// The truth is self-consistent: A without grain, resampled into B's frame
/// through the stated transform, reproduces B's radiance outside the two
/// patches — to a median 0.001 and a 99th percentile 0.02 code values (measured
/// 0.0006 and 0.015: the bilinear resampling's own error, largest on the
/// skyline's step) — while inside the
/// parallax and unrelated patches it does not. B is its radiance plus the
/// stated haze plus grain of the stated amplitude, and so is A without haze.
#[test]
fn pair_fixture_truth_is_self_consistent() {
    let fx = fixture();
    let t = &fx.truth;
    let (wb, hb) = t.spec.size_b;
    let warped = fx.a_into_b(&fx.a_clean);
    let near = |mask: &[bool], i: usize, j: usize| {
        let (i, j) = (i as i64, j as i64);
        (-2..=2).any(|dy| {
            (-2..=2).any(|dx| {
                let (x, y) = (i + dx, j + dy);
                x >= 0 && y >= 0 && x < wb as i64 && y < hb as i64 && mask[(y * wb as i64 + x) as usize]
            })
        })
    };
    let err = |k: usize| warped[k].map(|w| (0..3).map(|c| (w[c] - fx.b_clean.px[k][c]).abs()).fold(0.0, f32::max));
    let (mut outside, mut parallax, mut unrelated) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..hb {
        for i in 0..wb {
            let k = j * wb + i;
            let Some(e) = err(k) else { continue };
            if t.parallax_b[k] {
                parallax.push(e);
            } else if t.unrelated_b[k] {
                unrelated.push(e);
            } else if !near(&t.parallax_b, i, j) && !near(&t.unrelated_b, i, j) {
                outside.push(e);
            }
        }
    }
    let quantile = |v: &mut Vec<f32>, q: f32| {
        v.sort_by(|a, b| a.total_cmp(b));
        v[((v.len() - 1) as f32 * q) as usize]
    };
    assert!(outside.len() > wb * hb / 2, "most of B is compared: {}", outside.len());
    let (median, p99) = (quantile(&mut outside, 0.5), quantile(&mut outside, 0.99));
    assert!(median < 0.001 && p99 < 0.02, "outside the patches: median {median}, p99 {p99}");
    let (par, unr) = (quantile(&mut parallax, 0.5), quantile(&mut unrelated, 0.5));
    assert!(par > 10.0 * median && unr > 10.0 * median, "the patches differ: parallax {par}, unrelated {unr}");

    // Both patches lie inside B's view, whole.
    for (m, name) in [(&t.parallax_a, "parallax"), (&t.unrelated_a, "unrelated")] {
        assert!(m.v.iter().zip(&t.covered_a).all(|(&v, &c)| v == 0.0 || c), "the {name} patch is in B's view");
    }

    // The haze round-trips, and B is hazed radiance plus grain of noise_b.
    let back = fx.dehazed_b(&fx.hazed_b(&fx.b_clean));
    assert!(max_diff(&back.px, &fx.b_clean.px) < 1e-5);
    let std = |a: &Frame, b: &Frame| {
        let d: Vec<f64> = a.px.iter().zip(&b.px).flat_map(|(p, q)| (0..3).map(move |c| (p[c] - q[c]) as f64)).collect();
        let mean = d.iter().sum::<f64>() / d.len() as f64;
        ((d.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / d.len() as f64).sqrt()) as f32
    };
    let sigma_b = std(&fx.pair.b, &fx.hazed_b(&fx.b_clean));
    let sigma_a = std(&fx.pair.a, &fx.a_clean);
    assert!((sigma_a / t.spec.noise_a - 1.0).abs() < 0.03, "A's grain {sigma_a}");
    assert!((sigma_b / t.spec.noise_b - 1.0).abs() < 0.03, "B's grain {sigma_b}");
    assert!((sigma_b / sigma_a / t.grain_ratio - 1.0).abs() < 0.05);
    // The haze is there to find on the ground, more of it higher up B's
    // frame; the sky, already the scattered light, takes none.
    let added = |k: usize| linear(fx.pair.b.px[k][2]) - linear(fx.b_clean.px[k][2]);
    let row = |j: usize, ground: bool| {
        let ks: Vec<usize> = (0..wb).map(|i| j * wb + i).filter(|&k| (t.transmission_b[k] < 1.0) == ground).collect();
        (ks.iter().map(|&k| added(k)).sum::<f32>() / ks.len().max(1) as f32, ks.len())
    };
    let first = (0..hb).find(|&j| row(j, true).1 > wb / 2).expect("a row mostly ground");
    assert!(row(first, true).0 > row(hb - 1, true).0 + 0.02, "top {} bottom {}", row(first, true).0, row(hb - 1, true).0);
    assert!(row(0, false).0.abs() < 0.005 && row(0, true).1 == 0, "the sky takes no haze: {:?}", row(0, false));
    // The sky just above the skyline is the haze light (cloud aside), the
    // default's own.
    assert_eq!(t.spec.horizon, t.spec.airlight);
    let (wa, ha) = t.spec.size_a;
    let edge: Vec<usize> = (0..wa * (ha - 1)).filter(|&k| t.sky_a.v[k] == 1.0 && t.sky_a.v[k + wa] < 1.0).collect();
    for c in 0..3 {
        let mean = edge.iter().map(|&k| linear(fx.a_clean.px[k][c])).sum::<f32>() / edge.len() as f32;
        assert!((mean / t.spec.horizon[c] - 1.0).abs() < 0.08, "channel {c}: the sky at the skyline {mean} against the haze light {}", t.spec.horizon[c]);
    }
}

fn linear(v: f32) -> f32 {
    crate::render::srgb_to_linear(v)
}

/// The user's box on A's master frame, from the turned plate (the window's
/// frame) and from the frame the user sees (the CLI's): on a photo turned a
/// quarter clockwise, the plate box's corners come back as `(v, 1 − u)`; a
/// half turn as `(1 − u, 1 − v)`; the seen box through a crop and a
/// straightening, mapped back, holds the master box it was drawn from and
/// is tight around it. Catches: the box read on the turned frame, a turn
/// undone the wrong way, or the crop forgotten.
#[test]
fn pair_the_users_box_lands_on_the_master_frame_of_a_turned_photo() {
    use crate::render::{orient_point, original_to_view_norm, quarter_turn_orientation};
    use crate::recipe::{Crop, EditRecipe};
    let plate = Rect { left: 0.1, top: 0.2, right: 0.5, bottom: 0.6 };
    let near = |a: Rect, b: Rect, tol: f32| [(a.left, b.left), (a.top, b.top), (a.right, b.right), (a.bottom, b.bottom)].iter().all(|(x, y)| (x - y).abs() <= tol);
    let one = regions::plate_box_to_master(plate, 1);
    assert!(near(one, Rect { left: 0.2, top: 0.5, right: 0.6, bottom: 0.9 }, 1e-6), "{one:?}");
    let two = regions::plate_box_to_master(plate, 2);
    assert!(near(two, Rect { left: 0.5, top: 0.4, right: 0.9, bottom: 0.8 }, 1e-6), "{two:?}");
    assert!(near(regions::plate_box_to_master(plate, 0), plate, 0.0));
    // The forward turn takes the master box back onto the plate box.
    let fwd = quarter_turn_orientation(1);
    let (x0, y0) = orient_point(fwd, one.left, one.top);
    let (x1, y1) = orient_point(fwd, one.right, one.bottom);
    assert!(near(Rect { left: x0.min(x1), top: y0.min(y1), right: x0.max(x1), bottom: y0.max(y1) }, plate, 1e-6));

    // Seen through a crop and a 3° straightening on a 3:2 plate turned once.
    let recipe = EditRecipe { quarter_turns: 1, straighten_deg: 3.0, crop: Some(Crop { left: 0.1, top: 0.05, right: 0.9, bottom: 0.95 }), ..EditRecipe::default() };
    let dims = (2.0, 3.0);
    let master = Rect { left: 0.3, top: 0.35, right: 0.55, bottom: 0.6 };
    // The master box as the user sees it: turned onto the plate, into the
    // straightened view, into the crop.
    let corners = [(master.left, master.top), (master.right, master.top), (master.left, master.bottom), (master.right, master.bottom)];
    let seen: Vec<(f32, f32)> = corners
        .iter()
        .map(|&(x, y)| {
            let (px, py) = orient_point(fwd, x, y);
            let (vx, vy) = original_to_view_norm(px, py, dims, recipe.straighten_deg, &crate::render::geometry_profile(&recipe), recipe.lens_distortion);
            ((vx - 0.1) / 0.8, (vy - 0.05) / 0.9)
        })
        .collect();
    let fold = |f: fn(f32, f32) -> f32, init: f32, pick: fn(&(f32, f32)) -> f32| seen.iter().map(pick).fold(init, f);
    let box_seen = Rect { left: fold(f32::min, 1.0, |c| c.0), top: fold(f32::min, 1.0, |c| c.1), right: fold(f32::max, 0.0, |c| c.0), bottom: fold(f32::max, 0.0, |c| c.1) };
    let back = regions::seen_box_to_master(box_seen, &recipe, dims);
    println!("master {master:?} → seen {box_seen:?} → back {back:?}");
    assert!(back.left <= master.left + 1e-4 && back.top <= master.top + 1e-4 && back.right >= master.right - 1e-4 && back.bottom >= master.bottom - 1e-4, "{back:?} holds {master:?}");
    assert!(near(back, master, 0.04), "{back:?} is tight around {master:?}");
}

/// A card's master as A — A's pixels in a 16-bit TIFF beside the photo they
/// were made from — measures as the photo does: the lens and the full size
/// are read from the source (`load::Photo::metadata`), so the frames, the
/// scales, the form and every area's tier and error are the direct run's. A
/// raster of another frame (a crop) speaks for itself. The synthetic photos
/// carry no EXIF, so this shows the routing; the focal prior a RAW's EXIF
/// gives is shown on a real pair. Catches: a master's metadata (none) read
/// for the lens, which turns a RAW pair's rotation form into the planar one.
#[test]
fn pair_a_master_measures_as_the_photo_it_was_made_from() {
    let fx = fixture();
    let dir = crate::test_dir("pair-master");
    let (a, b) = fx.write_pngs(&dir).unwrap();
    let (master, crop) = (dir.join("a-master.tif"), dir.join("a-crop.tif"));
    let png = image::open(&a).unwrap();
    assert!(matches!(png, image::DynamicImage::ImageRgb16(_)), "the photo is 16-bit");
    png.save(&master).unwrap();
    png.crop_imm(0, 0, 300, 300).save(&crop).unwrap();
    assert_eq!(load::Photo { pixels: &master, source: &a }.metadata(), a.as_path(), "a master of the photo's frame reads the photo's metadata");
    assert_eq!(load::Photo { pixels: &crop, source: &a }.metadata(), crop.as_path(), "a raster of another frame reads its own");
    let cfg = crate::config::Config::load();
    let part = BasePart::default();
    // The whole frame needs no segmenter, so nothing here reaches the sidecar.
    let run = |pixels: &std::path::Path| {
        let job = crate::workshop::run::pair::MeasureJob { a: pixels, a_source: &a, b: &b, part: &part, areas: &[Area::All], region: None };
        crate::workshop::run::pair::measure_files(&cfg, crate::diag::stderr(), &job).expect("the pair measures")
    };
    let (direct, mastered) = (run(&a), run(&master));
    let (d, m) = (&direct.align, &mastered.align);
    assert_eq!((m.size_a, m.size_b, m.full_scale), (d.size_a, d.size_b, d.full_scale));
    assert_eq!(m.detail.model.form, d.detail.model.form);
    assert!((m.scale - d.scale).abs() < 1e-4 && (m.rotation_deg - d.rotation_deg).abs() < 1e-3, "{} {} vs {} {}", m.scale, m.rotation_deg, d.scale, d.rotation_deg);
    let fits = |r: &AlignReport| r.regions.iter().map(|f| (f.area, f.tier)).collect::<Vec<_>>();
    assert_eq!(fits(m), fits(d));
    for (fm, fd) in m.regions.iter().zip(&d.regions) {
        assert!((fm.err_px - fd.err_px).abs() < 0.05, "{} px vs {} px", fm.err_px, fd.err_px);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

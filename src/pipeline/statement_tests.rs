//! The statement path, end to end with fakes for the outside world, and ONE
//! run of the real reverse fit on a small synthetic pair.

use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use std::cell::RefCell;

/// A 96x64 frame: a blue-grey sky over a dark ground.
fn frame_image() -> image::DynamicImage {
    image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
        if y < 32 {
            image::Rgb([90 + (x / 3) as u8, 110 + (y / 2) as u8, 150])
        } else {
            image::Rgb([20 + (x / 4) as u8, 18 + ((x + y) % 9) as u8, 12])
        }
    }))
}

fn sky_mask(w: u32, h: u32) -> image::GrayImage {
    image::GrayImage::from_fn(w, h, |_, y| image::Luma([if y < h / 2 { 255 } else { 0 }]))
}

fn statement_reply(areas: &str) -> String {
    let inner = format!(r#"{{"look":"a warm dusk","guides":[1],"areas":{{{areas}}}}}"#);
    serde_json::json!({ "output": [{ "content": [{ "type": "output_text", "text": inner }] }] }).to_string()
}

const SKY_GROUND: &str = r#""sky":{"L":[50,60,70,80,90],"ab_shadows":[5,10],"ab_mids":[8,14],"ab_highlights":[10,20]},"ground":{"L":[5,10,15,20,30],"ab_shadows":[0,0],"ab_mids":[0,0],"ab_highlights":[0,0]}"#;

/// Fakes: the frame above as the plate under a default calibration, the sky
/// fake given, the fit recording the target it was handed and answering a
/// recipe with exposure 0.5 and one note of its own.
fn fakes<'a>(
    sky: MaskFn<'a>,
    seen_target: &'a RefCell<Option<image::DynamicImage>>,
) -> StatementTools<'a> {
    StatementTools {
        source: Box::new(|_, _| Ok((crate::render::Plate::baked(frame_image()), EditRecipe::default()))),
        sky,
        subject: Box::new(|_| anyhow::bail!("no subject in these tests")),
        object: Box::new(|_, _, _| anyhow::bail!("no object in these tests")),
        reference: Box::new(|_| {
            let mut j = Vec::new();
            frame_image().write_to(&mut std::io::Cursor::new(&mut j), image::ImageFormat::Jpeg)?;
            Ok(j)
        }),
        // The target WITH the places' moves (the same as the fit's own target
        // when there are none): what the stated look asked for.
        fit: Box::new(move |_, _, _, _, _, places| {
            *seen_target.borrow_mut() = Some(places.target.clone());
            let mut recipe = EditRecipe { exposure_ev: 0.5, ..Default::default() };
            let mut notes = Vec::new();
            crate::rationale::push_note(&mut recipe.rationale, &mut notes, Note::new(keys::JUDGE_SCORE, vec![("score", "1".into()), ("critique", "fit".into())]));
            Ok(LookFitResult { recipe, notes, err_before: 0.1, err_after: 0.01 })
        }),
        render: Box::new(|_, _| Ok(frame_image())),
        dump: None,
    }
}

fn mean_l(img: &image::DynamicImage, rows: std::ops::Range<u32>) -> f64 {
    let rgb = img.to_rgb8();
    let mut s = 0.0;
    let mut n = 0.0;
    for y in rows {
        for x in 0..rgb.width() {
            s += f64::from(crate::fit::cie_lab(&rgb.get_pixel(x, y).0.map(|c| f32::from(c) / 255.0))[0]);
            n += 1.0;
        }
    }
    s / n
}

/// The path end to end: ONE statement call naming sky and ground with their
/// measured numbers, the fit handed the frame MOVED to the stated numbers (the
/// sky brighter, as stated), and the fit's recipe returned with the stated
/// look and the guide on its rationale.
///
/// MUTATION: hand the fit the neutral frame instead of the moved one — the
/// target's sky is not brighter and this goes red; drop the STATEMENT_LOOK note
/// — the rationale assertion goes red.
#[test]
fn the_statement_path_fits_the_raw_onto_the_frame_moved_to_the_stated_look() {
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", statement_reply(SKY_GROUND))]);
    let cfg = crate::pipeline::advise_test_cfg(&url);
    let target = RefCell::new(None);
    let tools = fakes(Box::new(|f| Ok(sky_mask(f.width() / 2, f.height() / 2))), &target);
    let out = statement_recipe(Path::new("photo.arw"), &cfg, &super::super::GradeRequest::default(), None, &[], &tools, crate::diag::silent())
        .expect("the canned statement path completes");
    join_stub(handle);
    let body: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
    let text = body["input"][0]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(text.contains("- \"sky\" (50% of the frame)") && text.contains("- \"ground\" (50% of the frame)"), "{text}");
    let target = target.borrow().clone().expect("the fit ran");
    assert_eq!((target.width(), target.height()), (96, 64), "the target is the plate's own size");
    let (before, after) = (mean_l(&frame_image(), 0..32), mean_l(&target, 0..32));
    assert!(after > before + 5.0, "the stated sky (median L* 70) is brighter than the frame's: {before:.1} -> {after:.1}");
    assert_eq!(out.recipe.exposure_ev, 0.5, "the fit's recipe");
    assert_eq!(out.look, "a warm dusk");
    assert!(out.recipe.rationale.contains(" [Stated look: a warm dusk]"), "{}", out.recipe.rationale);
    assert!(out.notes.iter().any(|n| n.key == keys::STATEMENT_LOOK));
    assert!(out.notes.iter().any(|n| n.key == keys::JUDGE_SCORE), "the fit's own notes stay first");
    assert!(out.guides.is_empty(), "no reference was carried, so no guide survives");
}

/// Without a sky mask the frame is ONE area named "frame", and a note says why.
///
/// MUTATION: fail the whole path when the segmenter fails — this goes red on
/// the `expect`.
#[test]
fn without_a_sky_mask_the_frame_is_stated_as_one_area() {
    let reply = statement_reply(r#""frame":{"L":[5,20,40,60,85],"ab_shadows":[0,0],"ab_mids":[0,0],"ab_highlights":[0,0]}"#);
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", reply)]);
    let cfg = crate::pipeline::advise_test_cfg(&url);
    let target = RefCell::new(None);
    let tools = fakes(Box::new(|_| Err(anyhow::anyhow!("segmenter unavailable"))), &target);
    let out = statement_recipe(Path::new("photo.arw"), &cfg, &super::super::GradeRequest::default(), None, &[], &tools, crate::diag::silent())
        .expect("the path runs on one area");
    join_stub(handle);
    let body: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
    let text = body["input"][0]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(text.contains("- \"frame\" (100% of the frame)") && !text.contains("- \"sky\" ("), "{text}");
    assert!(out.recipe.rationale.contains("segmenter unavailable"), "{}", out.recipe.rationale);
    assert!(out.notes.iter().any(|n| n.key == keys::STATEMENT_NO_SKY));
}

/// The dump switch: with a directory in `StatementTools::dump` each round
/// writes, in its own folder (`round-1`, `round-2`), the frame it measured,
/// the sky mask at its size, the target and the validated statement beside
/// the measured numbers — and the target file is exactly the frame the fit
/// was handed. A revision round never overwrites the first round's files.
///
/// MUTATION: write the neutral frame as `statement-target.png` (or skip the
/// dump) — the pixel comparison or the existence checks go red; write every
/// round into the same folder — round 1 holds the revision's place mask and
/// its reply, and the round-1 assertions go red.
#[test]
fn the_dump_switch_writes_what_each_statement_round_produced() {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("autoshade-statement-dump-{}-{nanos}", std::process::id()));
    let band = place("band", r#""axis":"vertical","from":0.55,"to":0.7,"feather":0.1"#, 10.0);
    let (url, _seen, handle) = stub_endpoint(vec![
        (200, "application/json", statement_reply(SKY_GROUND)),
        (200, "application/json", reply_with_places(&format!("[{band}]"))),
    ]);
    let cfg = crate::pipeline::advise_test_cfg(&url);
    let target = RefCell::new(None);
    let mut tools = fakes(Box::new(|f| Ok(sky_mask(f.width() / 2, f.height() / 2))), &target);
    tools.dump = Some(dir.clone());
    let req = super::super::GradeRequest::default();
    let session = StatementSession::prepare(Path::new("photo.arw"), &cfg, &req, None, &[], None, &tools, crate::diag::silent())
        .expect("the frame is measured");
    let first = session.round(None).expect("the first round completes");
    let first_target = target.borrow().as_ref().expect("the fit ran").to_rgb8();
    let revision = Revision {
        previous: &first.stated,
        previous_places: &first.places,
        result_jpeg: &[],
        result_areas: &[],
        critique: "the ground is too dark",
        hint: None,
    };
    session.round(Some(revision)).expect("the revision round completes");
    join_stub(handle);
    drop(session);
    let (one, two) = (dir.join("round-1"), dir.join("round-2"));
    for d in [&one, &two] {
        for f in ["statement-frame.png", "statement-sky.png", "statement-target.png", "statement-reply.json"] {
            assert!(d.join(f).is_file(), "{} was not written", d.join(f).display());
        }
    }
    let written = image::open(one.join("statement-target.png")).unwrap().to_rgb8();
    assert_eq!(written, first_target, "round 1 keeps the target its fit received");
    let written = image::open(two.join("statement-target.png")).unwrap().to_rgb8();
    assert_eq!(written, target.borrow().as_ref().expect("the fit ran").to_rgb8(), "round 2 the target its fit received");
    assert!(!one.join("statement-place-1.png").exists() && two.join("statement-place-1.png").is_file(), "each round its own places");
    let sky = image::open(one.join("statement-sky.png")).unwrap();
    assert_eq!((sky.width(), sky.height()), (96, 64), "the mask at the frame's size");
    let read = |d: &Path| -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(d.join("statement-reply.json")).unwrap()).unwrap() };
    let reply = read(&one);
    assert_eq!(reply["look"], "a warm dusk");
    assert_eq!(reply["areas"][0]["area"], "sky");
    assert!(reply["areas"][0]["stated"]["l"].is_array() && reply["areas"][0]["measured"]["l"].is_array(), "{reply}");
    assert_eq!(reply["places"].as_array().map(Vec::len), Some(0), "round 1 named no place");
    assert_eq!(read(&two)["places"].as_array().map(Vec::len), Some(1), "round 2 named one");
    let _ = std::fs::remove_dir_all(dir);
}

fn entry(id: &str, path: &Path) -> crate::library::Entry {
    crate::library::Entry {
        id: id.to_string(),
        path: path.display().to_string(),
        stamp: crate::library::Stamp { len: 1, modified: 2 },
        image: vec![0.0; 4],
        phrases: Some("warm dusk, open shadows".into()),
        settings: None,
        settings_checked: None,
    }
}

/// With the reference-image opt-in on, each hit's picture follows the frame
/// with its measured numbers; its measurement is cached in the store per
/// entry, and the guide the model names reaches the rationale by file stem.
/// With the opt-in off, the same hits go as the phrase block only.
///
/// MUTATION: attach the pictures whatever `send_reference_image` says — the
/// opt-in-off request carries two frames and this goes red.
#[test]
fn reference_pictures_go_only_with_the_opt_in_and_their_numbers_are_cached() {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let id = format!("lanetest{nanos}");
    let reference = std::env::temp_dir().join(format!("ref-{nanos}.jpg"));
    let e = entry(&id, &reference);
    let hits = [crate::library::Hit { entry: &e, scene: 0.9 }];
    for opt_in in [false, true] {
        let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", statement_reply(SKY_GROUND))]);
        let cfg = crate::pipeline::advise_test_cfg(&url);
        let target = RefCell::new(None);
        let tools = fakes(Box::new(|f| Ok(sky_mask(f.width(), f.height()))), &target);
        let req = super::super::GradeRequest { send_reference_image: opt_in, style: 0.5, ..Default::default() };
        let out = statement_recipe(Path::new("photo.arw"), &cfg, &req, None, &hits, &tools, crate::diag::silent()).expect("runs");
        join_stub(handle);
        let body: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        let content = body["input"][0]["content"].as_array().unwrap();
        let frames = content.iter().filter(|c| c["type"] == "input_image").count();
        let text = content[0]["text"].as_str().unwrap();
        assert!(text.contains("warm dusk, open shadows"), "the phrase block always may go: {text}");
        assert_eq!(out.guides, vec![1]);
        assert!(out.recipe.rationale.contains(&format!("ref-{nanos}")), "the guide by stem: {}", out.recipe.rationale);
        if opt_in {
            assert_eq!(frames, 2, "the frame, then the reference picture");
            assert!(text.contains("Finished photograph 1 (IMAGE 2):\n    \"sky\""), "{text}");
            assert!(super::super::statement_cache::load(&e).is_some(), "the measurement is cached by entry id");
        } else {
            assert_eq!(frames, 1, "no picture without the opt-in");
            assert!(!text.contains("Finished photograph"), "{text}");
        }
    }
    let _ = std::fs::remove_file(crate::store::store_root().join("look-cache").join(format!("{id}.json")));
}

/// THE real reverse fit (the production fit tool) on a 192 px synthetic pair:
/// a frame and the frame moved to a stated look. The fitted recipe's render
/// is nearer the target than the frame was.
///
/// MUTATION: hand `run_fit` the neutral frame as its target (or drop the fit
/// and return the calibration recipe) — the render is no nearer and this goes
/// red.
///
/// Ignored by default: the zoned fit with its terminal full-size re-read took
/// about 49 minutes of wall time on this 192 px pair (test profile, a shared
/// machine) — far past a unit test's budget. Run it by name with `--ignored`.
#[test]
#[ignore = "the real zoned reverse fit takes most of an hour even at 192 px; run by name with --ignored"]
fn the_real_reverse_fit_reproduces_a_stated_look_on_a_small_frame() {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("autoshade-statement-fit-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("photo.png");
    image::RgbImage::from_fn(192, 128, |x, y| {
        if y < 60 {
            image::Rgb([80 + (x / 3) as u8, 100 + (y / 2) as u8, 140 + (x / 6) as u8])
        } else {
            image::Rgb([30 + (x / 4) as u8, 26 + ((x * 3 + y) % 23) as u8, 18 + (y / 8) as u8])
        }
    })
    .save(&png)
    .unwrap();
    // No segmenter here (`segment_script` is empty): the zoned fit reads
    // luminance ranges, which is its documented fallback.
    let cfg = crate::pipeline::advise_test_cfg("http://127.0.0.1:1");
    let (mut plate, mut base) = super::super::fit_source(&png).expect("a baked source plate");
    let frame = crate::render::develop_preview(&plate, &base);
    let m = measure_frame(&frame, Some(&sky_mask(frame.width(), frame.height())));
    let stated = vec![
        (AreaName::Sky, look::AreaStatement { l: [45.0, 55.0, 62.0, 68.0, 78.0], ab: [[4.0, 8.0], [8.0, 16.0], [12.0, 22.0]] }),
        (AreaName::Ground, look::AreaStatement { l: [12.0, 18.0, 22.0, 26.0, 34.0], ab: [[2.0, 2.0], [3.0, 4.0], [4.0, 6.0]] }),
    ];
    let moved = look::moved(&m.lab, &m.areas, &stated).unwrap();
    let (w, h) = (frame.width(), frame.height());
    let target = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| image::Rgb(look::rgb8_of(moved[(y * w + x) as usize]))));
    let fitted = production_fit(&cfg, &png, &mut plate, &mut base, &target, LOOK_FIT.regions, &LookPlaces { target: &target, masks: Vec::new() }, crate::diag::silent()).expect("the fit runs");
    let render = crate::render::develop_preview(&plate, &fitted.recipe);
    let de = |a: &image::DynamicImage, b: &image::DynamicImage| {
        let (a, b) = (look::lab_of_image(&a.to_rgb8()), look::lab_of_image(&b.to_rgb8()));
        a.iter().zip(&b).map(|(p, q)| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt() as f64).sum::<f64>() / a.len() as f64
    };
    let (start, end) = (de(&frame, &target), de(&render, &target));
    assert!(end < start * 0.7, "the fit's render is nearer the stated look: mean CIE76 {start:.2} -> {end:.2}");
    super::super::discard_rasters(&fitted.recipe, &EditRecipe::default());
    let _ = std::fs::remove_dir_all(dir);
}

/// The SUBJECT is an area of its own only above its share: a subject covering
/// a fifth of the frame is named in the request beside sky and ground and the
/// fit is given every semantic region; one covering a sliver is not an area
/// and the fit keeps the default regions.
///
/// MUTATION: state the subject whatever its share (drop the
/// `SMALLEST_SUBJECT` filter), or keep the default regions for a stated
/// subject — the sliver run names a subject, or the regions assertion goes red.
#[test]
fn the_subject_is_an_area_only_above_its_share_and_widens_the_fits_regions() {
    let run = |side: u32| {
        let reply = if side > 20 {
            statement_reply(&format!(r#"{SKY_GROUND},"subject":{{"L":[20,30,40,50,60],"ab_shadows":[20,10],"ab_mids":[30,15],"ab_highlights":[25,10]}}"#))
        } else {
            statement_reply(SKY_GROUND)
        };
        let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", reply)]);
        let cfg = crate::pipeline::advise_test_cfg(&url);
        let regions = std::cell::Cell::new(0usize);
        let target = RefCell::new(None);
        let mut tools = fakes(Box::new(|f| Ok(sky_mask(f.width(), f.height()))), &target);
        // A centred square `side` px wide on the 96x64 frame.
        tools.subject = Box::new(move |f| {
            Ok(image::GrayImage::from_fn(f.width(), f.height(), |x, y| {
                let inside = (48 - side / 2..48 + side / 2).contains(&x) && (32 - side / 2..32 + side / 2).contains(&y);
                image::Luma([if inside { 255 } else { 0 }])
            }))
        });
        let regions_seen = &regions;
        tools.fit = Box::new(move |_, _, _, _, r, _| {
            regions_seen.set(r);
            Ok(LookFitResult { recipe: EditRecipe::default(), notes: Vec::new(), err_before: 0.1, err_after: 0.01 })
        });
        statement_recipe(Path::new("photo.arw"), &cfg, &super::super::GradeRequest::default(), None, &[], &tools, crate::diag::silent())
            .expect("the canned statement path completes");
        join_stub(handle);
        let body: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
        (body["input"][0]["content"][0]["text"].as_str().unwrap().to_string(), regions.get())
    };
    // 36 x 36 of 96 x 64 is 21% of the frame; 10 x 10 is 1.6%.
    let (text, regions) = run(36);
    assert!(text.contains("- \"subject\" (21% of the frame)"), "{text}");
    assert!(text.contains("\"sky\"") && text.contains("\"ground\""), "{text}");
    assert_eq!(regions, LOOK_FIT.subject_regions);
    let (text, regions) = run(10);
    assert!(!text.contains("\"subject\""), "{text}");
    assert_eq!(regions, LOOK_FIT.regions);
}

/// A base whose lens profile moves pixels (the knots of the fit's own
/// geometry tests), with the CA correction on too.
fn distorting_base() -> EditRecipe {
    EditRecipe {
        lens_profile: crate::recipe::LensProfile {
            distortion: vec![
                1.0, 1.0002441, 1.0008545, 1.0019531, 1.00354, 1.0054932, 1.0078735, 1.0108643, 1.0143433, 1.0183105,
                1.0228271, 1.027832, 1.0335693, 1.0397949, 1.0466919, 1.0542603,
            ],
            distortion_on: true,
            ca_on: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The stated look keeps the photo's lens corrections: the frame the model is
/// shown and the target is built in are the LENS-CORRECTED frame the
/// deliverable renders, the fit is handed that plate, and the calibration it
/// composes keeps distortion and CA on. (Built on the sensor-frame plate, the
/// target read "as shot" in the fit's geometry measurement — 0.97 against
/// 0.09 on the live cafe and canyon runs — which switched both corrections
/// off the recipe.)
///
/// MUTATION: drop `plate_in_rendered_frame` from the session — the plate the
/// fit receives is in the sensor frame and the first assertion goes red; make
/// `source_frame_target` measure the geometry — the geometry assertion goes red.
#[test]
fn the_stated_look_keeps_the_photos_lens_corrections() {
    let (url, _seen, handle) = stub_endpoint(vec![(200, "application/json", statement_reply(SKY_GROUND))]);
    let cfg = crate::pipeline::advise_test_cfg(&url);
    let target = RefCell::new(None);
    let seen = std::cell::Cell::new((false, false, false));
    let mut tools = fakes(Box::new(|f| Ok(sky_mask(f.width(), f.height()))), &target);
    tools.source = Box::new(|_, _| Ok((crate::render::Plate::baked(frame_image()), distorting_base())));
    let seen_ref = &seen;
    tools.fit = Box::new(move |_, plate, base, _, _, _| {
        seen_ref.set((plate.corrected(), base.lens_profile.distortion_on, base.lens_profile.ca_on));
        Ok(LookFitResult { recipe: base.clone(), notes: Vec::new(), err_before: 0.1, err_after: 0.01 })
    });
    let out = statement_recipe(Path::new("photo.arw"), &cfg, &super::super::GradeRequest::default(), None, &[], &tools, crate::diag::silent())
        .expect("the canned statement path completes");
    join_stub(handle);
    assert_eq!(seen.get(), (true, true, true), "the fit gets the corrected plate and a calibration with both corrections on");
    assert!(out.recipe.lens_profile.distortion_on && out.recipe.lens_profile.ca_on);
    let fitted = crate::pipeline::source_frame_target(&frame_image());
    assert_eq!(fitted.geometry, crate::pipeline::TargetGeometry::SourceFrame);
    let mut report = crate::fit::fit_recipe(&frame_image(), &frame_image());
    let before = report.recipe.rationale.clone();
    crate::pipeline::note_target_geometry(&mut report, fitted.geometry);
    assert_eq!(report.recipe.rationale, before, "a target made in the source frame claims no geometry reading");
}

/// The area masks the move reads are softened the way the zoned fit softens
/// its own planes: across a boundary the picture does not draw (a flat
/// field), the segmenter's hard step becomes a ramp, and the moved frame's
/// largest row-to-row jump there shrinks.
///
/// MUTATION: read the segmenter's alpha as it came (drop `soft_area_mask`) —
/// no pixel lies between the areas and the jump does not shrink.
#[test]
fn area_masks_blend_across_a_boundary_the_picture_does_not_draw() {
    let (w, h) = (256u32, 192u32);
    let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([120, 120, 120])));
    let hard = sky_mask(w, h);
    let soft = soft_area_mask(&flat, &hard);
    let partial = soft.pixels().filter(|p| p.0[0] > 3 && p.0[0] < 252).count();
    assert!(partial > 0, "the hard step became a ramp");
    let stated = vec![
        (AreaName::Sky, look::AreaStatement { l: [70.0, 72.0, 74.0, 76.0, 78.0], ab: [[0.0, -20.0]; 3] }),
        (AreaName::Ground, look::AreaStatement { l: [20.0, 22.0, 24.0, 26.0, 28.0], ab: [[0.0, 20.0]; 3] }),
    ];
    let jump = |mask: &image::GrayImage| {
        let m = measure_frame(&flat, Some(mask));
        let moved = look::moved(&m.lab, &m.areas, &stated).unwrap();
        let lab: Vec<[f32; 3]> = moved.iter().map(crate::fit::cie_lab).collect();
        (1..h as usize).map(|y| (lab[y * w as usize + 5][0] - lab[(y - 1) * w as usize + 5][0]).abs()).fold(0.0f32, f32::max)
    };
    let (step, ramp) = (jump(&hard), jump(&soft));
    assert!(ramp < step * 0.5, "the move blends across the boundary: largest row jump {step:.1} -> {ramp:.1} L*");
}

/// A reply with the base sky and ground and these `places` (a JSON list).
fn reply_with_places(places: &str) -> String {
    let inner = format!(r#"{{"look":"a warm dusk","guides":[],"areas":{{{SKY_GROUND}}},"places":{places}}}"#);
    serde_json::json!({ "output": [{ "content": [{ "type": "output_text", "text": inner }] }] }).to_string()
}

/// One place's JSON: `kind` and its selector fields, a +`dl` L* change.
fn place(kind: &str, fields: &str, dl: f32) -> String {
    let nulls = ["x", "y", "axis", "from", "to", "rx", "ry", "feather"]
        .iter()
        .filter(|k| !fields.contains(&format!("\"{k}\"")))
        .map(|k| format!("\"{k}\":null"))
        .collect::<Vec<_>>()
        .join(",");
    let sep = if fields.is_empty() { "" } else { "," };
    format!(
        r#"{{"name":"the sign","kind":"{kind}",{fields}{sep}{nulls},"within":"any","dL":[{dl},{dl},{dl},{dl},{dl}],"dab_shadows":[0,0],"dab_mids":[0,0],"dab_highlights":[0,0]}}"#
    )
}

/// The target the fit is handed for one canned reply, with an object
/// segmenter that cuts the 16 x 16 square at (40..56, 40..56).
fn target_for(reply: String) -> (image::DynamicImage, StatementOutcome, String) {
    let (url, seen, handle) = stub_endpoint(vec![(200, "application/json", reply)]);
    let cfg = crate::pipeline::advise_test_cfg(&url);
    let target = RefCell::new(None);
    let mut tools = fakes(Box::new(|f| Ok(sky_mask(f.width(), f.height()))), &target);
    tools.object = Box::new(|f, x, y| {
        assert!((x - 0.5).abs() < 1e-6 && (y - 0.75).abs() < 1e-6, "the point the model gave");
        Ok(image::GrayImage::from_fn(f.width(), f.height(), |px, py| {
            image::Luma([if (40..56).contains(&px) && (40..56).contains(&py) { 255 } else { 0 }])
        }))
    });
    let out = statement_recipe(Path::new("photo.arw"), &cfg, &super::super::GradeRequest::default(), None, &[], &tools, crate::diag::silent())
        .expect("the canned statement path completes");
    join_stub(handle);
    let body: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
    let text = body["input"][0]["content"][0]["text"].as_str().unwrap().to_string();
    let t = target.borrow().clone().expect("the fit ran");
    (t, out, text)
}

fn l_at(img: &image::DynamicImage, x: u32, y: u32) -> f32 {
    crate::fit::cie_lab(&img.to_rgb8().get_pixel(x, y).0.map(|c| f32::from(c) / 255.0))[0]
}

/// An OBJECT place moves only that object: inside it the target is
/// brighter by the stated change, and every pixel well away from it is
/// exactly the target without the place. The request tells the model when
/// to use a place, and the note names it.
///
/// MUTATION: lay the place's move without taking its share from the base
/// areas (or measure the base areas on their reduced weights) — pixels far
/// from the object change and the "untouched" assertion goes red.
#[test]
fn an_object_place_moves_only_that_object() {
    let (base, _, _) = target_for(statement_reply(SKY_GROUND));
    let (with, out, text) = target_for(reply_with_places(&format!("[{}]", place("object", r#""x":0.5,"y":0.75"#, 25.0))));
    assert!(text.contains("PLACES.") && text.contains("Do NOT use a place for a mood"), "{text}");
    assert!(l_at(&with, 48, 48) > l_at(&base, 48, 48) + 10.0, "the object is moved");
    for (x, y) in [(5u32, 40u32), (90, 60), (10, 10), (80, 20)] {
        assert_eq!(with.to_rgb8().get_pixel(x, y), base.to_rgb8().get_pixel(x, y), "({x},{y}) is untouched");
    }
    assert_eq!(out.places.len(), 1);
    assert!(out.recipe.rationale.contains("moved 1 place(s) of its own: the sign"), "{}", out.recipe.rationale);
}

/// A BAND place blends at its edge: full change inside, part of it across
/// the feather, none beyond.
///
/// MUTATION: make the band hard (drop its feather) — the ramp row gets the
/// whole change or none and this goes red.
#[test]
fn a_band_place_blends_at_its_edge() {
    let (base, _, _) = target_for(statement_reply(SKY_GROUND));
    let band = place("band", r#""axis":"vertical","from":0.55,"to":0.7,"feather":0.15"#, 30.0);
    let (with, _, _) = target_for(reply_with_places(&format!("[{band}]")));
    let lift = |y: u32| (0..96).map(|x| l_at(&with, x, y) - l_at(&base, x, y)).sum::<f32>() / 96.0;
    let (inside, edge, beyond) = (lift(40), lift(51), lift(62));
    assert!(inside > 15.0, "inside the band: {inside}");
    assert!(edge > 2.0 && edge < inside - 2.0, "across the feather, part of it: {edge} of {inside}");
    assert!(beyond.abs() < 0.5, "beyond the feather, none: {beyond}");
}

/// A place's change is read on top of the areas' move, not against the
/// neutral frame: a place that asks for no change leaves the target as the
/// areas alone made it (the canned ground is darkened from the frame's L*
/// to 5..30), and a +10 place lifts that darkened ground by about 10.
///
/// MUTATION: measure the place on the neutral frame (the rule until
/// 2026-11-22) — the zero-change band comes back at the frame's brightness,
/// tens of L* above the darkened ground, and both assertions go red.
#[test]
fn a_place_changes_the_look_its_areas_were_given() {
    let (base, _, _) = target_for(statement_reply(SKY_GROUND));
    let lift = |with: &image::DynamicImage| (0..96).map(|x| l_at(with, x, 40) - l_at(&base, x, 40)).sum::<f32>() / 96.0;
    let still = place("band", r#""axis":"vertical","from":0.55,"to":0.7,"feather":0.15"#, 0.0);
    let (with, _, _) = target_for(reply_with_places(&format!("[{still}]")));
    assert!(lift(&with).abs() < 1.0, "no change asked, none made: {}", lift(&with));
    let up = place("band", r#""axis":"vertical","from":0.55,"to":0.7,"feather":0.15"#, 10.0);
    let (with, _, _) = target_for(reply_with_places(&format!("[{up}]")));
    assert!((lift(&with) - 10.0).abs() < 2.5, "+10 on the darkened ground: {}", lift(&with));
}

/// A place with a malformed selector is dropped with a note naming why; the
/// statement and its other places stand.
///
/// MUTATION: refuse the whole reply on a bad place — the `expect` fails.
#[test]
fn a_malformed_place_is_dropped_with_a_note_not_a_crash() {
    let bad = place("object", r#""x":0.5"#, 25.0);
    let good = place("radial", r#""x":0.5,"y":0.75,"rx":0.1,"ry":0.1"#, 10.0);
    let (_, out, _) = target_for(reply_with_places(&format!("[{bad},{good}]")));
    assert_eq!(out.places.len(), 1, "the good place stands");
    assert!(out.notes.iter().any(|n| n.key == keys::STATEMENT_PLACE_DROPPED), "{}", out.recipe.rationale);
    assert!(out.recipe.rationale.contains("was not used (the sign: it gives no y)"), "{}", out.recipe.rationale);
}

/// With a place, the fit is handed the frame WITHOUT the place's move as its
/// own target — byte for byte the no-place target — and the place separately,
/// its soft mask and the target with its move, to be solved as a zone of its
/// own; without places the fit's own target IS the stated target and no
/// place is handed over.
///
/// MUTATION: hand the fit the full target (places included) — the colour
/// field and the tiles see the sign's move and smear it — and the first
/// assertion goes red; hand over no mask — the second goes red.
#[test]
fn the_fit_solves_the_frame_without_its_places_and_each_place_on_its_own() {
    type Seen = (Option<image::DynamicImage>, Option<image::DynamicImage>, usize);
    let run = |reply: String| -> Seen {
        let (url, _seen, handle) = stub_endpoint(vec![(200, "application/json", reply)]);
        let cfg = crate::pipeline::advise_test_cfg(&url);
        let target = RefCell::new(None);
        let seen: RefCell<Seen> = RefCell::new((None, None, 0));
        let mut tools = fakes(Box::new(|f| Ok(sky_mask(f.width(), f.height()))), &target);
        tools.object = Box::new(|f, _, _| {
            Ok(image::GrayImage::from_fn(f.width(), f.height(), |px, py| {
                image::Luma([if (40..56).contains(&px) && (40..56).contains(&py) { 255 } else { 0 }])
            }))
        });
        let seen_ref = &seen;
        tools.fit = Box::new(move |_, _, _, own, _, places| {
            *seen_ref.borrow_mut() = (Some(own.clone()), Some(places.target.clone()), places.masks.len());
            Ok(LookFitResult { recipe: EditRecipe::default(), notes: Vec::new(), err_before: 0.1, err_after: 0.01 })
        });
        statement_recipe(Path::new("photo.arw"), &cfg, &super::super::GradeRequest::default(), None, &[], &tools, crate::diag::silent())
            .expect("the canned statement path completes");
        join_stub(handle);
        drop(tools);
        seen.into_inner()
    };
    let (plain_own, plain_full, plain_masks) = run(statement_reply(SKY_GROUND));
    assert_eq!(plain_masks, 0);
    assert_eq!(plain_own.as_ref().unwrap().as_bytes(), plain_full.as_ref().unwrap().as_bytes(), "no place: one target");
    let (own, full, masks) = run(reply_with_places(&format!("[{}]", place("object", r#""x":0.5,"y":0.75"#, 25.0))));
    assert_eq!(own.unwrap().as_bytes(), plain_own.unwrap().as_bytes(), "the fit's own target is the frame without the place");
    assert_eq!(masks, 1, "the place goes to the fit as a zone of its own");
    assert_ne!(full.unwrap().as_bytes(), plain_full.unwrap().as_bytes(), "the place's move rides beside it");
}

/// THE PLACE PROBE (a measurement, not a gate) over a stated-look dump:
/// `AUTOSHADE_PLACE_PROBE_DIR` = a folder holding `statement-frame.png`,
/// `statement-sky.png` (and `statement-subject.png` when the reply has a
/// subject area), `statement-place-<k>.png` and `statement-reply.json` with
/// its `places`. The target is rebuilt from the reply as the CURRENT code
/// builds it (`StatementSession::with_places`' rule, at
/// `AUTOSHADE_PLACE_PROBE_EDGE` px, default 640), then fitted the way
/// `production_fit` fits it — the frame without the places, each place in
/// its own zones. Prints each place zone's dials and, per place, the mean
/// CIE76 distance of the render from the target inside it (the frame's own
/// distance beside it), the render's L* spread over the target's (p10–p90;
/// under 1 is flattening), the share of its pixels above L* 92 (render /
/// target), and the ring 2–6 % of the frame width outside it.
///
/// Ignored: one real zoned fit (CPU only; no segmenter is configured, so the
/// zoned fit reads luminance ranges). Run by name with `--ignored`.
#[test]
#[ignore = "a measurement over a stated-look dump; one real reverse fit"]
fn place_probe_on_a_dump() {
    let Some(dir) = std::env::var_os("AUTOSHADE_PLACE_PROBE_DIR").map(std::path::PathBuf::from) else {
        eprintln!("AUTOSHADE_PLACE_PROBE_DIR not set — nothing to measure");
        return;
    };
    let edge: u32 = std::env::var("AUTOSHADE_PLACE_PROBE_EDGE").ok().and_then(|s| s.parse().ok()).unwrap_or(640);
    let load = |name: &str| image::open(dir.join(name)).ok();
    let frame = load("statement-frame.png").expect("the frame").resize(edge, edge, image::imageops::FilterType::Triangle);
    let (w, h) = (frame.width(), frame.height());
    let gray = |name: &str| load(name).map(|i| image::imageops::resize(&i.to_luma8(), w, h, image::imageops::FilterType::Triangle));
    let reply: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("statement-reply.json")).unwrap()).unwrap();
    let names: Vec<String> = reply["areas"].as_array().unwrap().iter().map(|a| a["area"].as_str().unwrap().to_string()).collect();
    let subject = if names.iter().any(|n| n == "subject") { gray("statement-subject.png") } else { None };
    let m = measure_areas(&frame, gray("statement-sky.png").as_ref(), subject.as_ref());
    let base_stated: Vec<(AreaName, look::AreaStatement)> = m
        .areas
        .iter()
        .map(|a| {
            let r = reply["areas"].as_array().unwrap().iter().find(|r| r["area"] == a.name.as_str()).expect("the reply states every area");
            (a.name, serde_json::from_value(r["stated"].clone()).unwrap())
        })
        .collect();
    let places: Vec<(String, Vec<f32>, crate::advisor::place::PlaceChange)> = reply["places"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter_map(|(k, p)| {
            let mask = gray(&format!("statement-place-{}.png", k + 1))?;
            let c = &p["change"];
            let arr = |v: &serde_json::Value| -> Vec<f32> { v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect() };
            let dl = arr(&c["dl"]);
            let dab: Vec<Vec<f32>> = c["dab"].as_array().unwrap().iter().map(arr).collect();
            let change = crate::advisor::place::PlaceChange {
                dl: std::array::from_fn(|i| dl[i]),
                dab: std::array::from_fn(|i| [dab[i][0], dab[i][1]]),
            };
            Some((p["name"].as_str().unwrap().to_string(), mask.pixels().map(|v| f32::from(v.0[0]) / 255.0).collect(), change))
        })
        .collect();
    assert!(!places.is_empty(), "the dump has places");
    let image_of = |px: Vec<[f32; 3]>| {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| image::Rgb(look::rgb8_of(px[(y * w + x) as usize]))))
    };
    let base_moved = look::moved(&m.lab, &m.areas, &base_stated).unwrap();
    let full = image_of(placed_on(&base_moved, places.iter().map(|(_, wt, c)| (wt.clone(), *c)).collect()).unwrap());
    let base = image_of(base_moved);
    let scratch = std::env::temp_dir().join(format!("autoshade-place-probe-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let png = scratch.join("frame.png");
    frame.to_rgb8().save(&png).unwrap();
    let cfg = crate::pipeline::advise_test_cfg("http://127.0.0.1:1");
    let masks: Vec<image::GrayImage> = places
        .iter()
        .map(|(_, wt, _)| image::GrayImage::from_fn(w, h, |x, y| image::Luma([(wt[(y * w + x) as usize] * 255.0).round() as u8])))
        .collect();
    let started = std::time::Instant::now();
    let (mut plate, mut cal) = super::super::fit_source(&png).expect("a baked plate");
    let look_places = LookPlaces { target: &full, masks: places.iter().zip(&masks).map(|((n, _, _), mk)| (n.clone(), mk)).collect() };
    let r = production_fit(&cfg, &png, &mut plate, &mut cal, &base, LOOK_FIT.regions, &look_places, crate::diag::silent()).expect("fit");
    for mk in r.recipe.masks.iter().filter(|mk| places.iter().any(|(n, _, _)| mk.name.starts_with(n.as_str()))) {
        println!("place probe zone: {} — ev {} gains {:?} sat {} contrast {}", mk.name, mk.exposure_ev, mk.color_gains, mk.saturation, mk.contrast);
    }
    let render = crate::render::develop_preview(&plate, &r.recipe);
    if let Some(out) = std::env::var_os("AUTOSHADE_PLACE_PROBE_OUT").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&out).unwrap();
        full.to_rgb8().save(out.join("probe-target.png")).unwrap();
        render.to_rgb8().save(out.join("probe-render.png")).unwrap();
    }
    let (rl, tl, fl) = (look::lab_of_image(&render.to_rgb8()), look::lab_of_image(&full.to_rgb8()), look::lab_of_image(&frame.to_rgb8()));
    let de = |a: &[[f32; 3]], i: usize| ((a[i][0] - tl[i][0]).powi(2) + (a[i][1] - tl[i][1]).powi(2) + (a[i][2] - tl[i][2]).powi(2)).sqrt();
    let spread = |a: &[[f32; 3]], ix: &[usize]| {
        let mut v: Vec<f32> = ix.iter().map(|&i| a[i][0]).collect();
        v.sort_by(f32::total_cmp);
        v[v.len() * 9 / 10] - v[v.len() / 10]
    };
    for (name, wt, _) in &places {
        let inside: Vec<usize> = (0..wt.len()).filter(|&i| wt[i] > 0.5).collect();
        if inside.is_empty() {
            continue;
        }
        let mean = |a: &[[f32; 3]], ix: &[usize]| ix.iter().map(|&i| de(a, i)).sum::<f32>() / ix.len().max(1) as f32;
        let bright = |a: &[[f32; 3]]| inside.iter().filter(|&&i| a[i][0] > 92.0).count() as f32 / inside.len() as f32;
        // The ring: pixels within 2–6 % of the width of the place, outside it.
        let (r0, r1) = ((0.02 * w as f32) as i64, (0.06 * w as f32) as i64);
        let hard: Vec<bool> = wt.iter().map(|&v| v > 0.5).collect();
        let near = |i: usize, r: i64| {
            let (x, y) = ((i % w as usize) as i64, (i / w as usize) as i64);
            (-r..=r).step_by((r / 4).max(1) as usize).any(|dy| {
                (-r..=r).step_by((r / 4).max(1) as usize).any(|dx| {
                    let (xx, yy) = (x + dx, y + dy);
                    xx >= 0 && yy >= 0 && xx < w as i64 && yy < h as i64 && hard[(yy * w as i64 + xx) as usize]
                })
            })
        };
        let ring: Vec<usize> = (0..wt.len()).filter(|&i| wt[i] < 0.02 && near(i, r1) && !near(i, r0)).collect();
        println!(
            "place probe {name}: inside dE {:.2} (frame {:.2}), L spread render/target {:.2}, L>92 {:.3}/{:.3}, ring dE {:.2} (frame {:.2})",
            mean(&rl, &inside),
            mean(&fl, &inside),
            spread(&rl, &inside) / spread(&tl, &inside).max(1e-3),
            bright(&rl),
            bright(&tl),
            mean(&rl, &ring),
            mean(&fl, &ring)
        );
    }
    println!("place probe: {w}x{h}, {:.0} s", started.elapsed().as_secs_f32());
    let _ = std::fs::remove_dir_all(crate::store::develop_dir(&png));
    let _ = std::fs::remove_dir_all(scratch);
}

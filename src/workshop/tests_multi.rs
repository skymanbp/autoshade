//! Three photos and more in one conversation, headless: measures that run
//! together, one map per photo, composites chained card on card, a pair
//! step on each kind of card the app makes, and the planner's picture
//! budget. A loopback stub of the analysis role and faked or production
//! pair blocks on the synthetic pair — no real model call, no sidecar.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::pictures::{budget, contact_sheet, glyph, glyph_centre, sheet_caption, tile_origin};
use super::run::pair::{Composited, Measured, PairTools};
use super::run::{Card, Session, Tools};
use super::tests::{pair_tools, reply, stub_cfg, tools};
use super::tests_pair::{align_report, check_report, ok, synthetic};
use super::*;
use crate::advisor::tests::{join_stub, stub_endpoint};
use crate::pair::{CompositeReport, GrainReport};
use crate::recipe::EditRecipe;
use serde_json::json;

/// What one faked block call was handed: A's pixels, A's source, B.
type Job = (PathBuf, PathBuf, PathBuf);

/// The jobs the faked blocks were handed, measures and composites apart.
#[derive(Default)]
struct Seen {
    measured: Mutex<Vec<Job>>,
    composited: Mutex<Vec<Job>>,
}

/// A small JPEG of one colour.
fn solid(rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(32, 24, image::Rgb(rgb))).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg).unwrap();
    out
}

/// Each measure's map: a colour of its own, the n-th measure's.
fn nth_map(n: usize) -> Vec<u8> {
    solid([40 + 50 * (n as u8 % 4), 200, 60])
}

/// Faked blocks over `seen`: a measure draws the n-th map, a composite
/// hands back A's own pixels.
fn faked(seen: &Arc<Seen>) -> PairTools<'static> {
    let (m, c) = (Arc::clone(seen), Arc::clone(seen));
    PairTools {
        measure: Box::new(move |job| {
            let mut got = m.measured.lock().unwrap();
            got.push((job.a.to_path_buf(), job.a_source.to_path_buf(), job.b.to_path_buf()));
            Ok(Measured { align: align_report(), check: check_report(), map: Some(nth_map(got.len())) })
        }),
        composite: Box::new(move |job| {
            c.composited.lock().unwrap().push((job.a.to_path_buf(), job.a_source.to_path_buf(), job.b.to_path_buf()));
            let report = CompositeReport {
                align: align_report(),
                check: check_report(),
                replace: Default::default(),
                light: None,
                grain: Some(GrainReport { area: job.params.area, ratio_before: 0.25, ratio_after: 1.02, surround: 0.02, detail: Default::default() }),
                haze: None,
                replaced_share: 0.4,
                seam_de: 1.0,
                clipped_px: 0,
                caveats: Vec::new(),
                fills: Vec::new(),
                fills_refused: Vec::new(),
            };
            Ok(Composited { picture: image::open(job.a)?, baked: None, report, map: None, memory: Default::default() })
        }),
        ..pair_tools()
    }
}

fn tools_with(pair: PairTools<'static>) -> Tools<'static> {
    Tools { pair, ..tools() }
}

/// The synthetic pair and a third photo, C (a copy of B under its own
/// name): (folder, A, B, C).
fn three(tag: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let (dir, a, b) = synthetic(tag);
    let c = dir.join(format!("ws-{tag}-c.png"));
    std::fs::copy(&b, &c).expect("the third photo");
    (dir, a, b, c)
}

fn bytes(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap()
}

fn b64(j: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(j)
}

fn measure(other: &str) -> serde_json::Value {
    json!({"step": "measure", "other": other, "areas": ["sky", "ground"]})
}

/// Two measures in one reply both run, and ONE re-plan follows: 2 planner
/// calls in all, both measures' facts in the conversation and both maps
/// under their captions in the second request, the step after the run
/// dropped and said. Catches: the reply ending at the first measure (C never
/// measured, or a third call), a map kept per turn and not per photo (one
/// map), or the steps after the run run.
#[test]
fn two_measures_in_one_reply_run_together_and_both_reach_one_replan() {
    let (dir, a, b, c) = three("two-measures");
    let first = reply("Let me look at both.", json!([measure("B"), measure("C"), {"step": "set", "values": [{"control": "sharpening", "value": 40}]}]));
    let (url, seen, handle) = stub_endpoint(vec![ok(first), ok(reply("", json!([])))]);
    let fake = Arc::new(Seen::default());
    let mut s = Session::with(&a, vec![b.clone(), c.clone()], EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools_with(faked(&fake)), "put the sky of B and the ground of C in", false, &Cancel::new());
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    assert_eq!((t.planner_calls, bodies.len()), (2, 2));
    let measured: Vec<PathBuf> = fake.measured.lock().unwrap().iter().map(|j| j.2.clone()).collect();
    assert_eq!(measured, [b, c], "both measures ran, in order");
    assert_eq!(t.ran.iter().map(|(st, o)| (st.name(), o.ok)).collect::<Vec<_>>(), [("measure", true), ("measure", true)]);
    assert_eq!(s.card().recipe.sharpening, EditRecipe::default().sharpening, "the set after the run did not run");
    // The first call: canvas, opened, B, C; the second adds both maps.
    assert_eq!(bodies[0].matches("input_image").count(), 4);
    assert_eq!(bodies[1].matches("input_image").count(), 6);
    for (n, who) in [(1, "B"), (2, "C")] {
        assert!(bodies[1].contains(&caption::map("A", who)), "the map of {who} is captioned");
        assert!(bodies[1].contains(&b64(&nth_map(n))), "the map of {who} is sent");
        assert!(bodies[1].contains(&format!(r#"{{\"step\":\"measure\",\"other\":\"{who}\""#)), "the facts of {who}");
    }
    assert!(bodies[1].contains(r#"not run, the reply ended at its measure: {\"step\":\"set\""#), "the dropped step is said");
    assert!(bodies[1].contains("The measure step of your last reply ran"), "one re-plan, cause Measured");
    assert_eq!(t.closing.iter().filter(|l| l.starts_with("Measured photo")).count(), 2, "{:?}", t.closing);
    let _ = std::fs::remove_dir_all(dir);
}

/// One photo measured twice in one run of measures is refused when the reply
/// is parsed; the same photo in two runs, or two photos in one, is not.
/// Catches: the duplicate merged silently, or a check that refuses a
/// re-measure after another step.
#[test]
fn one_photo_twice_in_one_run_of_measures_is_refused_at_parse() {
    let parse = |steps: serde_json::Value| parse_reply(&json!({"say": "", "steps": steps, "ask": null, "cannot": null}).to_string(), &[]);
    let err = parse(json!([measure("B"), measure(" b ")])).expect_err("B twice in one run");
    assert!(err.to_string().contains("photo B is measured twice in one run of measures"), "{err}");
    assert!(parse(json!([measure("B"), {"step": "save"}, measure("B")])).is_ok(), "two runs");
    assert!(parse(json!([measure("B"), measure("C")])).is_ok(), "two photos");
}

/// A later measure of the same photo in the turn replaces its map: the third
/// call carries B's second map and not its first. Catches: maps appended per
/// measure (two maps of B), or the first kept.
#[test]
fn a_later_measure_of_the_same_photo_replaces_its_map() {
    let (dir, a, b) = synthetic("remeasure");
    let (url, seen, handle) = stub_endpoint(vec![ok(reply("", json!([measure("B")]))), ok(reply("Again.", json!([measure("B")]))), ok(reply("", json!([])))]);
    let fake = Arc::new(Seen::default());
    let mut s = Session::with(&a, vec![b], EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools_with(faked(&fake)), "measure B", false, &Cancel::new());
    join_stub(handle);
    let bodies = seen.lock().unwrap().clone();
    assert_eq!((t.planner_calls, bodies.len()), (3, 3));
    assert_eq!(bodies[2].matches(&caption::map("A", "B")).count(), 1, "one map of B");
    assert!(bodies[2].contains(&b64(&nth_map(2))) && !bodies[2].contains(&b64(&nth_map(1))), "the second map, not the first");
    let _ = std::fs::remove_dir_all(dir);
}

/// "Sky from B, ground from C": two composites in one plan card run in
/// order, the second on the card the first made — "Composite 1" then
/// "Composite 2", the second job's A the first card's master, A's source the
/// photograph both times — and the three photos byte for byte as they were.
/// Catches: the second composite run on the photograph (the first's work
/// lost), the lens read from a master, or an input written to.
#[test]
fn two_composites_in_one_plan_chain_card_on_card() {
    let (dir, a, b, c) = three("chain");
    let before = [bytes(&a), bytes(&b), bytes(&c)];
    let steps = json!([
        {"step": "composite", "other": "B", "area": "ground", "light": true, "grain": true, "dehaze": false},
        {"step": "composite", "other": "C", "area": "sky", "light": true, "grain": false, "dehaze": false}
    ]);
    let (url, _seen, handle) = stub_endpoint(vec![ok(reply("The ground from B, then the sky from C.", steps))]);
    let fake = Arc::new(Seen::default());
    let mut s = Session::with(&a, vec![b.clone(), c.clone()], EditRecipe::default());
    let t = s.turn(&stub_cfg(&url), &tools_with(faked(&fake)), "ground from B, sky from C", true, &Cancel::new());
    join_stub(handle);
    assert_eq!(t.planner_calls, 1);
    assert_eq!(s.cards.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["Original", "Composite 1", "Composite 2"]);
    assert_eq!(s.active, 2, "the canvas is on the last card");
    let jobs = fake.composited.lock().unwrap().clone();
    let first = s.cards[1].origin.clone().expect("the first composite's master");
    let second = s.cards[2].origin.clone().expect("the second composite's master");
    assert_eq!(jobs, [(a.clone(), a.clone(), b.clone()), (first.clone(), a.clone(), c.clone())], "the second on the first's master, the lens from the photo");
    assert_ne!(first, second, "a fresh master each");
    assert_eq!([bytes(&a), bytes(&b), bytes(&c)], before, "the inputs are untouched");
    for m in [first, second] {
        let _ = std::fs::remove_file(m);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The production blocks chain too: a composite on the master of a
/// composite reads it and lands as "Composite 2", the photos unchanged. Each
/// puts in a box of the ground, so the skyline the second one aligns on is
/// still A's own (a whole-frame first composite leaves B's warped skyline
/// beside A's where B does not reach, and a copy of B then fits two places).
/// Catches: a master the blocks cannot read back, or a second composite
/// that writes over the first's master.
#[test]
fn the_production_blocks_composite_on_a_composite_card() {
    let (dir, a, b, c) = three("production-chain");
    let before = [bytes(&a), bytes(&b), bytes(&c)];
    let cfg = stub_cfg("http://127.0.0.1:1");
    let tl = Tools { pair: PairTools::production(&cfg, crate::diag::silent()), ..tools() };
    let mut s = Session::with(&a, vec![b.clone(), c.clone()], EditRecipe::default());
    s.region = Some(Region { left: 0.3, top: 0.7, right: 0.7, bottom: 0.95 });
    for (other, card) in [("B", "Composite 1"), ("C", "Composite 2")] {
        let o = s.execute(&cfg, &tl, &Step::Composite { other: other.into(), area: Area::Box, light: true, grain: true, dehaze: false, fill: Vec::new() });
        assert!(o.ok && o.new_card.as_deref() == Some(card), "{other}: {}", english(&o.note));
    }
    let (first, second) = (s.cards[1].origin.clone().unwrap(), s.cards[2].origin.clone().unwrap());
    assert!(first.is_file() && second.is_file() && first != second);
    assert_eq!([bytes(&a), bytes(&b), bytes(&c)], before, "the inputs are untouched");
    for m in [first, second] {
        let _ = std::fs::remove_file(m);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A measure and a composite on each kind of card the app makes — a
/// composite, a stack, a denoise — take the card's master as A and the
/// photograph for the lens and the full size; the composite's new card is
/// made from that master. With the production blocks, a measure on such a
/// master (a 16-bit TIFF) reads it. Catches: A read from the photograph
/// whatever the card, or the master handed over as its own source.
#[test]
fn a_pair_step_on_each_kind_of_made_card_reads_the_cards_master() {
    let (dir, a, b) = synthetic("made-cards");
    let fake = Arc::new(Seen::default());
    let tl = tools_with(faked(&fake));
    let cfg = stub_cfg("http://127.0.0.1:1");
    for kind in ["Composite", "Stacked", "Denoised"] {
        let master = dir.join(format!("{kind}-master.tif"));
        crate::pipeline::save_master(&master, image::open(&a).unwrap(), None).expect("the card's master");
        let mut s = Session::with(&a, vec![b.clone()], EditRecipe::default());
        s.cards.push(Card { name: format!("{kind} 1"), recipe: EditRecipe::default(), origin: Some(master.clone()), generated: false });
        s.active = 1;
        let o = s.execute(&cfg, &tl, &Step::Measure { other: "B".into(), areas: vec![Area::All] });
        assert!(o.ok, "{kind}: {}", english(&o.note));
        let o = s.execute(&cfg, &tl, &Step::Composite { other: "B".into(), area: Area::All, light: false, grain: false, dehaze: false, fill: Vec::new() });
        assert!(o.ok, "{kind}: {}", english(&o.note));
        let want = (master.clone(), a.clone(), b.clone());
        assert_eq!(fake.measured.lock().unwrap().last(), Some(&want), "{kind}: the measure");
        assert_eq!(fake.composited.lock().unwrap().last(), Some(&want), "{kind}: the composite");
        let made = s.card().origin.clone().expect("the new card's master");
        assert!(made != master && s.card().name.starts_with("Composite"), "{kind}: {}", s.card().name);
        let _ = std::fs::remove_file(made);
    }
    let real = Tools { pair: PairTools::production(&cfg, crate::diag::silent()), ..tools() };
    let mut s = Session::with(&a, vec![b.clone()], EditRecipe::default());
    s.cards.push(Card { name: "Denoised 1".into(), recipe: EditRecipe::default(), origin: Some(dir.join("Denoised-master.tif")), generated: false });
    s.active = 1;
    let o = s.execute(&cfg, &real, &Step::Measure { other: "B".into(), areas: vec![Area::All] });
    assert!(o.ok && english(&o.note).starts_with("Measured photo B"), "{}", english(&o.note));
    let _ = std::fs::remove_dir_all(dir);
}

/// The other bench photos of a bench of `n` (labels B, C, …), each a
/// stand-in path.
fn others(n: usize) -> Vec<(String, PathBuf)> {
    (1..n).map(|i| (bench_letter(i), PathBuf::from(format!("bench-{i}")))).collect()
}

fn captions(p: &[(String, Vec<u8>)]) -> Vec<String> {
    p.iter().map(|(c, _)| c.clone()).collect()
}

fn labels(range: std::ops::RangeInclusive<usize>, skip: &[usize]) -> Vec<String> {
    range.filter(|i| !skip.contains(i)).map(bench_letter).collect()
}

/// The planner's picture budget for benches of 2, 5, 13 and 30 photos: at
/// most 8 pictures; with every other photo fitting, each alone (today's
/// pictures); past that, the named photos alone and the rest on contact
/// sheets of 12, each captioned with its labels; maps before the bench.
/// Catches: a bench sent whole (30 pictures), a named photo put on a sheet
/// while room was left, a sheet without its labels, or maps after the bench.
#[test]
fn the_planner_pictures_keep_to_one_budget_for_every_bench_size() {
    let picture = |_: &Path| Ok(solid([120, 140, 170]));
    let run = |n: usize, maps: &[(String, Vec<u8>)], named: &[&str]| {
        let named: Vec<String> = named.iter().map(|s| s.to_string()).collect();
        let o = others(n);
        budget(Pictures { canvas: Some(solid([1, 2, 3])), opened: Some(solid([4, 5, 6])), maps, others: &o, named: &named }, picture).pictures
    };
    let head = [caption::CANVAS.to_string(), caption::OPENED.to_string()];
    let bench = |l: &[String]| l.iter().map(|l| caption::bench(l)).collect::<Vec<_>>();
    // 2 and 5: every other photo alone.
    assert_eq!(captions(&run(2, &[], &[])), [&head[..], &bench(&labels(1..=1, &[]))].concat());
    assert_eq!(captions(&run(5, &[], &[])), [&head[..], &bench(&labels(1..=4, &[]))].concat());
    // 13: C named goes alone, the other 11 share one sheet.
    let got = run(13, &[], &["C"]);
    assert_eq!(captions(&got), [head.to_vec(), bench(&["C".into()]), vec![sheet_caption(&labels(1..=12, &[2]))]].concat());
    // 30: B and D alone, the other 27 on three sheets of 12, 12 and 3.
    let got = run(30, &[], &["B", "D", "a"]);
    let rest = labels(1..=29, &[1, 3]);
    let sheets: Vec<String> = rest.chunks(12).map(sheet_caption).collect();
    assert_eq!(got.len(), PLANNER_PICTURES_MAX - 1);
    assert_eq!(captions(&got), [head.to_vec(), bench(&["B".into(), "D".into()]), sheets].concat());
    // 5 with three maps: the maps after the opened picture, then B alone
    // (named) and the rest on a sheet — 7 pictures.
    let maps: Vec<(String, Vec<u8>)> = ["B", "C", "D"].iter().map(|w| (caption::map("A", w), solid([9, 9, 9]))).collect();
    let got = run(5, &maps, &["B"]);
    let map_captions: Vec<String> = maps.iter().map(|(c, _)| c.clone()).collect();
    assert_eq!(captions(&got), [head.to_vec(), map_captions, bench(&["B".into()]), vec![sheet_caption(&labels(2..=4, &[]))]].concat());
    for n in [2, 5, 13, 30, 60] {
        assert!(run(n, &maps, &[]).len() <= PLANNER_PICTURES_MAX, "{n}");
    }
}

/// Each tile of a contact sheet carries its label, drawn by the program:
/// the glyph's set pixels white and its clear ones black on the tile's
/// label box, the sheet 1024 px wide. Catches: a sheet of unlabelled tiles,
/// or labels drawn on the wrong tile.
#[test]
fn a_contact_sheet_draws_each_tiles_label() {
    let photo = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(300, 200, image::Rgb([120, 120, 120])));
    let tiles: Vec<(String, image::DynamicImage)> = ["B", "C2", "Q"].iter().map(|l| (l.to_string(), photo.clone())).collect();
    let sheet = image::load_from_memory(&contact_sheet(&tiles).unwrap()).unwrap().to_luma8();
    assert_eq!((sheet.width(), sheet.height()), (1024, 256));
    for (k, (label, _)) in tiles.iter().enumerate() {
        let (x, y) = tile_origin(k);
        for (g, ch) in label.chars().enumerate() {
            let rows = glyph(ch).unwrap();
            for (r, bits) in rows.iter().enumerate() {
                for col in 0..5 {
                    let (px, py) = glyph_centre(x, y, g as u32, r as u32, col);
                    let v = sheet.get_pixel(px, py).0[0];
                    if bits & (0b10000 >> col) != 0 {
                        assert!(v > 150, "{label} {ch} row {r} col {col}: {v}");
                    } else {
                        assert!(v < 100, "{label} {ch} row {r} col {col}: {v}");
                    }
                }
            }
        }
    }
}

/// The labels a message names: capitals only, so the article "a" names
/// nothing, and "C2" is one label. Catches: every "a" taken for photo A, or
/// a label cut at its digit.
#[test]
fn a_message_names_bench_photos_by_their_capitals() {
    assert_eq!(mentioned("put B's ground and the sky of C2 in, a little warmer"), ["B", "C2"]);
    assert_eq!(mentioned("把 B 的地面换进来"), ["B"]);
    assert!(mentioned("make it a bit brighter").is_empty());
}

/// What the program does TODAY with a whole-frame composite where B does not
/// reach the whole frame, then a second composite from a copy of B: the
/// second is refused by the aligner, "the skyline fits in more than one
/// place", as an ordinary failed step whose line says so, and no second card
/// is made. The suspected cause — the first card holds B's warped skyline
/// beside A's own where B does not reach, so a copy of B fits two places —
/// is not measured here. Pins the behaviour so a change to it is seen.
#[test]
fn a_second_composite_after_a_whole_frame_one_is_refused_as_ambiguous() {
    let (dir, a, b, c) = three("two-skylines");
    let cfg = stub_cfg("http://127.0.0.1:1");
    let tl = Tools { pair: PairTools::production(&cfg, crate::diag::silent()), ..tools() };
    let mut s = Session::with(&a, vec![b, c], EditRecipe::default());
    let whole = |other: &str| Step::Composite { other: other.into(), area: Area::All, light: true, grain: true, dehaze: false, fill: Vec::new() };
    let o = s.execute(&cfg, &tl, &whole("B"));
    assert!(o.ok && o.new_card.as_deref() == Some("Composite 1"), "{}", english(&o.note));
    let o = s.execute(&cfg, &tl, &whole("C"));
    let line = english(&o.note);
    assert!(!o.ok && o.new_card.is_none(), "{line}");
    assert!(line.starts_with("That did not work: the skyline fits in more than one place"), "{line}");
    assert_eq!(s.cards.len(), 2, "no second card");
    let _ = std::fs::remove_file(s.cards[1].origin.clone().unwrap());
    let _ = std::fs::remove_dir_all(dir);
}

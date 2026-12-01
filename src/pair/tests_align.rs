//! The align and check blocks against the synthetic pair's truth: the
//! mapping's error in textured ground at four scales, the automatic start
//! under a wrong focal prior, its refusals, the tiers of the parallax, the
//! unrelated and a clean patch, and the check's map against the injected
//! disagreement.

use super::fixtures::{generate, Camera, Spec, SyntheticPair};
use super::*;

/// The masks the step would cut on A: the fixture's true sky through its
/// fake segmenter, and the box.
fn masks(fx: &SyntheticPair, areas: &[Area], region: Option<Rect>) -> Masks {
    let seg = fx.segmenter();
    let a = &fx.pair.a;
    Masks::cut(a, (a.w, a.h), areas, region, Some(&*seg)).expect("the fixture's masks")
}

fn params(areas: &[Area]) -> Params {
    Params { areas: areas.to_vec(), ..Params::default() }
}

/// The camera pair at relative scale `s`: a 20 mm-like field on A (f 400 px
/// over 480, ±31°), B turned 1.5° in tilt, 2.5° in pan and 1° in roll.
fn camera_spec(s: f32) -> Spec {
    Spec { camera: Some(Camera { f_a: 400.0, f_b: 400.0 * s, rotation_deg: [-1.5, 2.5, 1.0] }), ..Spec::default() }
}

/// The mapping's error against the truth at A's textured ground: pixel
/// centres on a 4 px grid, wholly ground in the true sky, 8 px clear of
/// both patches, seen by B. (median, p90, count), px.
fn ground_error(fx: &SyntheticPair, d: &AlignDetail) -> (f64, f64, usize) {
    let t = &fx.truth;
    let (w, h) = t.spec.size_a;
    let clear = |m: &SoftMask, x: usize, y: usize| {
        let (x0, y0, x1, y1) = (x.saturating_sub(8), y.saturating_sub(8), (x + 9).min(w), (y + 9).min(h));
        (y0..y1).all(|yy| (x0..x1).all(|xx| m.v[yy * w + xx] == 0.0))
    };
    let mut e = Vec::new();
    for y in (2..h - 2).step_by(4) {
        for x in (2..w - 2).step_by(4) {
            let k = y * w + x;
            if t.sky_a.v[k] > 0.0 || !t.covered_a[k] || !clear(&t.parallax_a, x, y) || !clear(&t.unrelated_a, x, y) {
                continue;
            }
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let Some(truth) = t.spec.a_to_b((px, py)) else { continue };
            let got = d.a_to_b(px as f64, py as f64);
            e.push((got[0] - truth.0 as f64).hypot(got[1] - truth.1 as f64));
        }
    }
    let q = |p: f64| super::align::img::quantile(&e, p);
    (q(0.5), q(0.9), e.len())
}

fn run(fx: &SyntheticPair, areas: &[Area], region: Option<Rect>) -> Result<(Aligned, AlignReport, AlignDetail), Refusal> {
    align(&fx.pair, &masks(fx, areas, region), &params(areas)).map(|(a, r)| {
        let d = r.detail.clone();
        (a, r, d)
    })
}

/// The default pair (a similarity, no focal lengths: the planar form) at
/// ×1.1 and 2°: the mapping is under 0.5 px from the truth in the median
/// over textured ground, the report states the scale and the turn, and B's
/// lateral colour reads as none (the fixture has none).
#[test]
fn pair_align_the_similarity_pair_lands_under_half_a_pixel() {
    let fx = generate(&Spec::default());
    let (aligned, report, d) = run(&fx, &[Area::Sky, Area::Ground], None).expect("the default pair aligns");
    let (med, p90, n) = ground_error(&fx, &d);
    eprintln!("planar x1.1: error median {med:.4} p90 {p90:.4} px over {n}; scale {} rot {}; detail {}", report.scale, report.rotation_deg, serde_json::to_string(&d).unwrap());
    assert!(n > 2000, "{n} ground points");
    assert!(med < 0.5, "median error {med} px");
    assert!((report.scale - 1.1).abs() < 0.01 && (report.rotation_deg - 2.0).abs() < 0.2, "{report:?}");
    assert_eq!((aligned.b_on_a.w, aligned.b_on_a.h), (480, 320));
    assert_eq!(aligned.covered.len(), 480 * 320);
    let lc = d.lateral_colour.expect("measured");
    assert!((lc.s_r - 1.0).abs() < 2e-3 && (lc.s_b - 1.0).abs() < 2e-3, "{lc:?}");
}

/// A pair larger than the working edge (A 2600 px wide): the transform is
/// estimated on the working copies and applied at the frame's size, and
/// the mapping is still under 0.5 FRAME px from the truth in the median;
/// aligned B is A's size and covers what the truth says B sees.
#[test]
fn pair_align_estimates_at_the_working_size_and_applies_at_the_frames() {
    let fx = generate(&Spec { size_a: (2600, 1734), size_b: (2700, 1950), ..Spec::default() });
    let (aligned, _, d) = run(&fx, &[Area::Ground], None).expect("the large pair aligns");
    let (med, p90, n) = ground_error(&fx, &d);
    let agree = aligned.covered.iter().zip(&fx.truth.covered_a).filter(|(a, b)| a == b).count() as f64 / aligned.covered.len() as f64;
    eprintln!("large: working {:?}, {:.3} frame px per working px; error median {med:.4} p90 {p90:.4} px over {n}; coverage agrees on {agree:.4}", d.work_a, d.px_a);
    assert!(d.px_a > 1.0 && d.work_a.0 as usize <= super::align::WORK_EDGE);
    assert_eq!((aligned.b_on_a.w, aligned.b_on_a.h), (2600, 1734));
    assert!(med < 0.5, "median error {med} frame px");
    assert!(agree > 0.99, "coverage agrees on {agree}");
}

/// The camera pair (focal lengths known: the rotation form) at relative
/// scales 0.7, 1.0, 1.1 and 1.4: under 0.5 px from the truth in the median
/// over textured ground at each.
#[test]
fn pair_align_the_camera_pair_lands_under_half_a_pixel_from_0_7_to_1_4() {
    for s in [0.7, 1.0, 1.1, 1.4] {
        let fx = generate(&camera_spec(s));
        let (_, report, d) = run(&fx, &[Area::Ground], None).unwrap_or_else(|e| panic!("x{s}: {e:?}"));
        let (med, p90, n) = ground_error(&fx, &d);
        eprintln!("camera x{s}: error median {med:.4} p90 {p90:.4} px over {n}; scale {}; start {:?}; joint {}", report.scale, d.start, d.joint_used);
        assert!(n > 1000, "x{s}: {n} ground points");
        assert!(med < 0.5, "x{s}: median error {med} px");
    }
}

/// From a focal prior off by ±10 % the start reaches the same solution: the
/// two mappings agree with the true-prior one to a hundredth of a pixel in
/// the median over the ground.
#[test]
fn pair_align_a_focal_prior_off_by_ten_percent_reaches_the_same_solution() {
    let base = generate(&camera_spec(1.1));
    let (_, _, d0) = run(&base, &[Area::Ground], None).expect("the true prior aligns");
    for f in [0.9f32, 1.1] {
        let mut fx = base.clone();
        fx.pair.optics[1].focal_mm = fx.pair.optics[1].focal_mm.map(|v| v * f);
        let (_, _, d) = run(&fx, &[Area::Ground], None).unwrap_or_else(|e| panic!("prior x{f}: {e:?}"));
        let (med, _, _) = ground_error(&fx, &d);
        let t = &fx.truth;
        let (w, h) = t.spec.size_a;
        let diffs: Vec<f64> = (0..h)
            .step_by(8)
            .flat_map(|y| (0..w).step_by(8).map(move |x| (x, y)))
            .filter(|&(x, y)| t.sky_a.v[y * w + x] == 0.0 && t.covered_a[y * w + x])
            .map(|(x, y)| {
                let (p, q) = (d.a_to_b(x as f64 + 0.5, y as f64 + 0.5), d0.a_to_b(x as f64 + 0.5, y as f64 + 0.5));
                (p[0] - q[0]).hypot(p[1] - q[1])
            })
            .collect();
        let dm = super::align::img::median(&diffs);
        let dmax = diffs.iter().fold(0.0f64, |m, v| m.max(*v));
        eprintln!("prior x{f}: start {:?}; vs the true prior median {dm:.4} max {dmax:.4} px; vs truth median {med:.4}", d.start);
        assert!(dm < 0.01, "prior x{f}: the solutions differ by {dm} px in the median");
        assert!(med < 0.5, "prior x{f}: {med} px from the truth");
    }
}

/// An unrelated pair is refused by one of the start's outline rules (which
/// one fires first is the rules' order: edge, similarity, uniqueness),
/// and a pair whose best fit
/// lies past the searched scale (a prior half the truth's focal length off)
/// is refused on the edge; each refusal is its own kind, with its numbers.
#[test]
fn pair_align_refuses_an_unrelated_pair_and_an_optimum_on_the_edge() {
    let fx = generate(&camera_spec(1.0));
    // B mirrored left to right: the same sky and ground, another outline.
    let mut unrelated = fx.clone();
    let b = &mut unrelated.pair.b;
    for y in 0..b.h {
        b.px[y * b.w..(y + 1) * b.w].reverse();
    }
    let e = run(&unrelated, &[Area::Ground], None).expect_err("an unrelated pair");
    eprintln!("unrelated: {e:?}");
    assert!(
        matches!(e, Refusal::SkylinesUnlike { .. } | Refusal::SkylineAmbiguous { .. } | Refusal::SearchEdge { .. }),
        "refused for its outline, got {e:?}"
    );
    assert!(e.why().contains("skyline"), "{}", e.why());

    let mut edge = fx.clone();
    edge.pair.optics[1].focal_mm = edge.pair.optics[1].focal_mm.map(|v| v / 1.6);
    let e = run(&edge, &[Area::Ground], None).expect_err("a scale past the grid");
    eprintln!("edge: {e:?}");
    // Which edge the grid optimum lands on depends on the scene: the scale
    // a prior 1.6 off needs is past the grid, and the best placement left is
    // on an edge of the scale or of the turns.
    match &e {
        Refusal::SearchEdge { params, .. } => assert!(!params.is_empty() && params.iter().all(|p| ["scale", "tilt", "roll"].contains(&p.as_str())), "{params:?}"),
        other => panic!("refused on the edge, got {other:?}"),
    }
    assert!(e.why().contains("edge of what was tried"), "{}", e.why());
}

/// The parallax patch is `Outline` (its content agrees, 6 px over), the
/// unrelated patch `None`, a clean textured patch of ground `Pixel`.
#[test]
fn pair_align_tiers_the_parallax_the_unrelated_and_a_clean_patch() {
    let fx = generate(&Spec::default());
    let s = &fx.truth.spec;
    let clean = Rect { left: 0.38, top: 0.62, right: 0.58, bottom: 0.95 };
    for (rect, want) in [(s.parallax, Tier::Outline), (s.unrelated, Tier::None), (clean, Tier::Pixel)] {
        let (_, report, d) = run(&fx, &[Area::Box], Some(rect)).expect("the default pair aligns");
        eprintln!("box {rect:?}: {:?} — {}", report.regions[0], serde_json::to_string(&d.regions[0]).unwrap());
        assert_eq!(report.regions[0].tier, want, "{rect:?}: {}", d.regions[0].reason);
    }
}

/// The check's map marks the injected disagreement (the parallax and the
/// unrelated patch) with an overlap of at least 0.7, the parallax as
/// Geometry and the unrelated as Content; the measure's facts stay under
/// the transcript's 600 bytes.
#[test]
fn pair_check_maps_the_injected_disagreement() {
    let fx = generate(&Spec::default());
    let areas = [Area::Sky, Area::Ground];
    let m = masks(&fx, &areas, None);
    let p = params(&areas);
    let (aligned, report) = align(&fx.pair, &m, &p).expect("aligns");
    let (map, check) = check(&fx.pair, &aligned, &m, &p).expect("checks");
    let t = &fx.truth;
    let (mut inter, mut union, mut geo_in_par, mut par, mut con_in_unr, mut unr) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    for k in 0..map.w * map.h {
        if !aligned.covered[k] {
            continue;
        }
        let injected = t.parallax_a.v[k] > 0.0 || t.unrelated_a.v[k] > 0.0;
        let flagged = matches!(map.kind[k], Some(DisagreeKind::Geometry | DisagreeKind::Content));
        inter += (injected && flagged) as usize;
        union += (injected || flagged) as usize;
        if t.parallax_a.v[k] > 0.0 {
            par += 1;
            geo_in_par += (map.kind[k] == Some(DisagreeKind::Geometry)) as usize;
        }
        if t.unrelated_a.v[k] > 0.0 {
            unr += 1;
            con_in_unr += (map.kind[k] == Some(DisagreeKind::Content)) as usize;
        }
    }
    let iou = inter as f64 / union.max(1) as f64;
    let facts = report.facts("B", &check).to_string();
    eprintln!("IoU {iou:.3}; parallax as geometry {:.3}; unrelated as content {:.3}; {check:?}; facts {} bytes {facts}", geo_in_par as f64 / par as f64, con_in_unr as f64 / unr as f64, facts.len());
    assert!(iou >= 0.7, "IoU {iou}");
    assert!(geo_in_par * 2 > par, "the parallax reads as geometry");
    assert!(con_in_unr * 2 > unr, "the unrelated patch reads as content");
    assert!(facts.len() < 600, "{} bytes", facts.len());
}

/// Where neither photo has detail above its noise — the lowest rows of A
/// and the rows of B they map to made one flat colour with each photo's own
/// grain — the map says NoDetail and the report names it, while the injected
/// parallax and unrelated patches are still judged. Catches: a tile without
/// signal read as a different picture, or as parallax from a coarser
/// scale's agreement.
#[test]
fn pair_check_says_where_there_is_no_detail_to_compare() {
    let mut fx = generate(&Spec::default());
    let s = fx.truth.spec.clone();
    // Uniform grain of standard deviation `sigma`, one draw per pixel.
    let grain = |k: usize, salt: u64, sigma: f32| {
        let mut z = (k as u64 ^ salt).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z ^= z >> 29;
        z = z.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        ((z >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * sigma * 12f32.sqrt()
    };
    // Each photo's own mean colour there, so the flat rows make no edge.
    let flat = |f: &mut Frame, inside: &dyn Fn(usize) -> bool, sigma: f32, salt: u64| {
        let ks: Vec<usize> = (0..f.w * f.h).filter(|&k| inside(k)).collect();
        let mean: [f32; 3] = std::array::from_fn(|c| ks.iter().map(|&k| f.px[k][c]).sum::<f32>() / ks.len().max(1) as f32);
        for &k in &ks {
            let n = grain(k, salt, sigma);
            f.px[k] = mean.map(|v| v + n);
        }
    };
    let (w, ha, wb) = (s.size_a.0, s.size_a.1, s.size_b.0);
    let from = ha * 3 / 4;
    flat(&mut fx.pair.a, &|k| k / w >= from, s.noise_a, 1);
    // B where it shows A's flat rows.
    flat(&mut fx.pair.b, &|k| s.b_to_a(((k % wb) as f32 + 0.5, (k / wb) as f32 + 0.5)).is_some_and(|(_, y)| y >= from as f32 - 2.0), s.noise_b, 2);
    let areas = [Area::Ground];
    let m = masks(&fx, &areas, None);
    let p = params(&areas);
    let (aligned, _) = align(&fx.pair, &m, &p).unwrap_or_else(|e| panic!("aligns: {e:?}"));
    let (map, check) = check(&fx.pair, &aligned, &m, &p).expect("checks");
    // A's flat rows more than a tile (32 px here) from any texture.
    let deep: Vec<usize> = (0..w * ha).filter(|&k| k / w >= from + 32 && aligned.covered[k]).collect();
    let count = |kind: DisagreeKind| deep.iter().filter(|&&k| map.kind[k] == Some(kind)).count();
    let (none, judged) = (count(DisagreeKind::NoDetail), count(DisagreeKind::Geometry) + count(DisagreeKind::Content));
    eprintln!("{} deep flat px: {none} no detail, {judged} geometry or content; {:?}", deep.len(), check.disagree);
    assert!(deep.len() > 500, "the flat rows: {}", deep.len());
    // The bottom tiles' search windows leave the frame, so they are not
    // measured at all (no kind); every flat pixel that is judged is NoDetail.
    let marked = deep.iter().filter(|&&k| map.kind[k].is_some()).count();
    assert!(none * 2 > deep.len() && none * 10 >= marked * 9, "the flat rows read as no detail: {none} of {} ({marked} marked)", deep.len());
    assert!(judged * 20 <= deep.len(), "and not as a viewpoint or other content: {judged}");
    assert!(check.disagree.iter().any(|d| d.area == Area::Ground && d.kind == DisagreeKind::NoDetail && d.px.is_nan()), "the report names it");
    let par: Vec<usize> = (0..w * ha).filter(|&k| fx.truth.parallax_a.v[k] > 0.0 && aligned.covered[k] && k / w < from).collect();
    let geo = par.iter().filter(|&&k| map.kind[k] == Some(DisagreeKind::Geometry)).count();
    assert!(geo * 2 > par.len(), "the parallax is still judged: {geo} of {}", par.len());
}

/// `frame` averaged 2 × 2 (the last odd row or column dropped).
fn halve(f: &Frame) -> Frame {
    let (w, h) = (f.w / 2, f.h / 2);
    let px = (0..w * h)
        .map(|i| {
            let (x, y) = (2 * (i % w), 2 * (i / w));
            let p = |dx: usize, dy: usize| f.px[(y + dy) * f.w + x + dx];
            std::array::from_fn(|c| (p(0, 0)[c] + p(1, 0)[c] + p(0, 1)[c] + p(1, 1)[c]) / 4.0)
        })
        .collect();
    Frame { px, w, h, baked: None }
}

/// One pair measured at two working sizes — as made (960 px wide) and
/// averaged to half — states the same tiers and, in full-resolution px of
/// A, the same numbers: each area's error, the scale, the parallax's shift
/// (12 px at full size), and the skyline's spread. Catches: a px number
/// reported in the working copy's px (it would come out halved).
#[test]
fn pair_align_reports_full_resolution_px_at_any_working_size() {
    let spec = Spec {
        size_a: (960, 640),
        size_b: (1000, 720),
        transform: super::fixtures::Similarity { scale: 1.1, rotation_deg: 2.0, shift: [24.0, -16.0] },
        parallax_shift: [12.0, 0.0],
        ..Spec::default()
    };
    let big = generate(&spec);
    let areas = [Area::Sky, Area::Ground];
    let full = masks(&big, &areas, None);
    let mut half = big.pair.clone();
    (half.a, half.b, half.full_scale) = (halve(&big.pair.a), halve(&big.pair.b), [2.0, 2.0]);
    let sky = |m: &SoftMask| SoftMask { w: m.w / 2, h: m.h / 2, v: halve(&Frame { px: m.v.iter().map(|&v| [v; 3]).collect(), w: m.w, h: m.h, baked: None }).px.iter().map(|p| p[0]).collect() };
    let halved = Masks { w: half.a.w, h: half.a.h, sky: full.sky.as_ref().map(sky), subject: None, region: None };
    let p = params(&areas);
    let run = |pair: &PairFrames, m: &Masks| {
        let (aligned, rep) = align(pair, m, &p).expect("aligns");
        let (_, check) = check(pair, &aligned, m, &p).expect("checks");
        (rep, check)
    };
    let (ra, ca) = run(&big.pair, &full);
    let (rb, cb) = run(&half, &halved);
    for (r, c, name) in [(&ra, &ca, "full"), (&rb, &cb, "half")] {
        let fits: Vec<String> = r.regions.iter().map(|f| format!("{:?} {:?} err {:.3} p90 {:.3}", f.area, f.tier, f.err_px, f.p90_px)).collect();
        eprintln!("{name}: scale {:.4} rot {:.3} full_scale {}; {}; skyline {:?}; disagree {:?}", r.scale, r.rotation_deg, r.full_scale, fits.join("; "), r.detail.skyline_remeasured, c.disagree);
    }
    assert_eq!((ra.full_scale, rb.full_scale), (1.0, 2.0));
    for (fa, fb) in ra.regions.iter().zip(&rb.regions) {
        assert_eq!(fa.tier, fb.tier, "{:?} is one tier at both sizes", fa.area);
        assert!((fa.err_px - fb.err_px).abs() <= 0.5, "{:?}: err {} against {} full-resolution px", fa.area, fa.err_px, fb.err_px);
    }
    assert!((ra.scale - rb.scale).abs() < 0.005 && (ra.rotation_deg - rb.rotation_deg).abs() < 0.1, "{} / {}", ra.scale, rb.scale);
    let geo = |c: &CheckReport| c.disagree.iter().find(|d| d.area == Area::Ground && d.kind == DisagreeKind::Geometry).map(|d| d.px).expect("the parallax");
    let (ga, gb) = (geo(&ca), geo(&cb));
    assert!((ga - 12.0).abs() < 4.0 && (gb - 12.0).abs() < 4.0, "the parallax's shift {ga} / {gb} full-resolution px, 12 made");
    let (sa, sb) = (ra.detail.skyline_remeasured.median, rb.detail.skyline_remeasured.median);
    assert!((sa - sb).abs() <= 0.5, "skyline median {sa} / {sb}");
}

/// The map and the check cover only what was asked: measuring the sky
/// marks nothing in the unrelated patch deep in the ground and names no
/// ground disagreement, while measuring the ground marks the patch as
/// different content; where B does not reach, the asked-for area is marked
/// as outside it, and nothing far from it is.
#[test]
fn pair_check_marks_only_the_areas_asked_for() {
    let fx = generate(&Spec::default());
    let t = &fx.truth;
    let run = |areas: &[Area]| {
        let m = masks(&fx, areas, None);
        let (aligned, _) = align(&fx.pair, &m, &params(areas)).expect("aligns");
        let (map, report) = check(&fx.pair, &aligned, &m, &params(areas)).expect("checks");
        (map, report)
    };
    let in_patch: Vec<usize> = (0..t.unrelated_a.v.len()).filter(|&k| t.unrelated_a.v[k] > 0.0 && t.covered_a[k]).collect();
    let (sky_map, sky_report) = run(&[Area::Sky]);
    let (ground_map, ground_report) = run(&[Area::Ground]);
    let marked = |map: &Map| in_patch.iter().filter(|&&k| map.kind[k].is_some()).count();
    let deep_ground: Vec<usize> = (0..t.sky_a.v.len()).filter(|&k| t.sky_a.v[k] == 0.0 && k / t.spec.size_a.0 > t.spec.size_a.1 * 7 / 10).collect();
    let deep_sky: Vec<usize> = (0..t.sky_a.v.len()).filter(|&k| t.sky_a.v[k] == 1.0 && k / t.spec.size_a.0 < t.spec.size_a.1 / 5).collect();
    eprintln!("sky asked: {} of {} patch px marked, {:?}; ground asked: {} marked, {:?}", marked(&sky_map), in_patch.len(), sky_report.disagree, marked(&ground_map), ground_report.disagree);
    assert_eq!(marked(&sky_map), 0, "the sky's measure marks nothing in the ground");
    assert!(sky_report.disagree.iter().all(|d| d.area == Area::Sky));
    assert!(!deep_sky.is_empty() && !deep_ground.is_empty());
    assert!(deep_sky.iter().all(|&k| ground_map.kind[k].is_none() && !ground_map.outside[k]), "the ground's measure marks nothing high in the sky");
    assert!(deep_ground.iter().all(|&k| !sky_map.outside[k] && sky_map.kind[k].is_none()), "the sky's measure marks nothing low in the ground");
    assert!(marked(&ground_map) * 2 > in_patch.len(), "the ground's measure marks the patch");
    let outside_ground = (0..t.covered_a.len()).filter(|&k| !t.covered_a[k] && t.sky_a.v[k] == 0.0).count();
    let marked_outside = ground_map.outside.iter().filter(|&&o| o).count();
    assert!(outside_ground > 0 && marked_outside >= outside_ground * 9 / 10, "the ground B misses is marked: {marked_outside} of {outside_ground}");
}

/// A real pair, by hand: `PAIR_A` and `PAIR_B` name the two photos (A the
/// canvas photo); both are read at the measure's working edge through A's
/// base part, aligned over the whole frame (no segmenter: the Otsu sky) and
/// checked, and the detail is printed as JSON. Ignored: it reads files
/// outside the tree.
#[test]
#[ignore]
fn pair_align_a_real_pair_by_hand() {
    let (Ok(a), Ok(b)) = (std::env::var("PAIR_A"), std::env::var("PAIR_B")) else { return };
    let (a, b) = (std::path::PathBuf::from(a), std::path::PathBuf::from(b));
    let part = crate::pipeline::photo_base_part(&a);
    let frames = load::load_working(load::Photo::itself(&a), load::Photo::itself(&b), &part, super::align::WORK_EDGE as u32).expect("both photos read");
    let masks = Masks { w: frames.a.w, h: frames.a.h, ..Masks::default() };
    let p = params(&[Area::All]);
    let t0 = std::time::Instant::now();
    match align(&frames, &masks, &p) {
        Ok((aligned, report)) => {
            let (_, check) = check(&frames, &aligned, &masks, &p).expect("checks");
            println!("PAIR-DETAIL {}", serde_json::json!({"optics": format!("{:?}", frames.optics), "report": report, "check": check, "seconds": t0.elapsed().as_secs_f32()}));
        }
        Err(e) => println!("PAIR-REFUSED {e:?} after {:.1} s", t0.elapsed().as_secs_f32()),
    }
}

/// The aligner hangs on the skyline: a canvas photo whose sky touching the
/// top edge covers under 5 % of the frame is refused as `NoSky`, with its
/// share and the program's sentence, and nothing is aligned; a sky just over
/// 5 % goes on past that rule.
///
/// MUTATION THIS CATCHES: the 5 % floor in `align` lowered or dropped (the
/// thin sky is not refused).
#[test]
fn pair_align_refuses_a_sky_reaching_the_top_edge_over_under_5_percent() {
    let fx = generate(&Spec::default());
    let banded = |share: f32| {
        let mut m = masks(&fx, &[Area::All], None);
        let rows = (m.h as f32 * share).round() as usize;
        m.sky = Some(SoftMask { w: m.w, h: m.h, v: (0..m.w * m.h).map(|k| if k / m.w < rows { 1.0 } else { 0.0 }).collect() });
        m
    };
    match align(&fx.pair, &banded(0.045), &params(&[Area::All])).err() {
        Some(e @ Refusal::NoSky { share }) => {
            assert!(share > 0.03 && share < 0.05, "the share it measured: {share}");
            assert!(e.why().starts_with("this photo has no sky reaching its top edge over 5 % of the frame"), "{}", e.why());
        }
        other => panic!("a 4.5 % sky is refused as NoSky, got {other:?}"),
    }
    let over = align(&fx.pair, &banded(0.055), &params(&[Area::All])).err();
    assert!(!matches!(over, Some(Refusal::NoSky { .. })), "a 5.5 % sky goes on past the floor: {over:?}");
}

/// The refinement needs 12 places along the skyline that match: on one
/// textured picture laid on itself, 11 allowed places refuse with the count
/// and 12 go on, and the refusal says how many matched and how many it needs.
///
/// MUTATION THIS CATCHES: the 12-place floor in `tiles::run` lowered or
/// dropped (11 places are taken).
#[test]
fn pair_align_refuses_under_12_matching_places_and_takes_12() {
    use super::align::img::Plane;
    use super::align::model::{Kind, Model};
    use super::align::tiles::{self, Free, Pyr, Stage};
    let (w, h) = (128usize, 96usize);
    let mut seed = 12_345u32;
    let texture: Vec<f32> = (0..w * h)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 16_777_216.0
        })
        .collect();
    let a = Plane::new(w, h, texture);
    let pyr = Pyr::new(&a, &a, &[1]);
    let stage = Stage { bin: 1, tile: 16, search: 4 };
    let model = Model::zero(Kind::Planar, (w, h), (w, h));
    let free = Free { ka: false, kb: false, tie: false };
    // One allowed pixel at the centre of each of `n` tiles 16 px apart: each
    // touches that tile's central half only.
    let places = |n: usize| {
        let mut allow = vec![false; w * h];
        for (x0, y0) in (0..3).flat_map(|r| (0..6).map(move |c| (20 + 16 * c, 20 + 16 * r))).take(n) {
            allow[(y0 + 8) * w + x0 + 8] = true;
        }
        allow
    };
    let matched = tiles::measure(&pyr, stage, &model, &places(12), w, h).iter().filter(|t| t.peak > 0.6).count();
    assert_eq!(matched, 12, "the premise: each allowed place matches");
    assert_eq!(tiles::run(&pyr, &model, &places(11), w, h, &[stage], free).err(), Some(11), "11 places are refused with their count");
    assert!(tiles::run(&pyr, &model, &places(12), w, h, &[stage], free).is_ok(), "12 places go on");
    assert_eq!(Refusal::FewTiles { good: 11 }.why(), "only 11 places along the skyline could be matched (at least 12 needed)");
}

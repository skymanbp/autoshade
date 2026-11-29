//! The whole chain on the synthetic pair, through the public `composite`:
//! align → check → replace → dehaze → light → grain, against the fixture's
//! truth — the mapping's error, A's bytes outside the area, the haze light
//! the dehaze reads, the grain ratio and the caveats the fixture implies —
//! and the composite's memory budget.

use super::fixtures::{generate, Spec, SyntheticPair};
use super::*;

/// The fixture's own sky as the segmenter would cut it.
fn masks(fx: &SyntheticPair) -> Masks {
    let a = &fx.pair.a;
    Masks { w: a.w, h: a.h, sky: Some(fx.truth.sky_a.clone()), subject: None, region: None }
}

/// The mapping's error against the truth over A's textured ground clear of
/// both patches, px: (median, count).
fn ground_error(fx: &SyntheticPair, rep: &AlignReport) -> (f64, usize) {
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
            let got = rep.detail.a_to_b(px as f64, py as f64);
            e.push((got[0] - truth.0 as f64).hypot(got[1] - truth.1 as f64));
        }
    }
    (super::align::img::median(&e), e.len())
}

fn params(light: bool, grain: bool, dehaze: bool) -> Params {
    Params { areas: vec![Area::Ground], area: Area::Ground, light, grain, dehaze, ..Params::default() }
}

/// The default pair, every stage on: the mapping lands within half a pixel,
/// no pixel outside the ground (and the fill band) differs from A, the
/// grain at matched brightness ends within [0.8, 1.25] of A's in the median
/// cell, and the caveats are the fixture's: the ground at tier `Pixel` (no
/// texture caveat), the parallax patch's share seen from another viewpoint,
/// the share outside B, and the dehaze stopped for too few ground rows (the
/// fixture is 480 px wide).
/// Then, at three times the size, the dehaze alone: the haze light read
/// from B's sky above the horizon is the fixture's own, and where the
/// ground-plane fit stops the block removes nothing and says so.
#[test]
fn pair_the_whole_chain_on_the_fixture_meets_its_truth() {
    let fx = generate(&Spec::default());
    let m = masks(&fx);
    let (work, rep, map) = composite(fx.pair.clone(), Vec::new(), &m, &params(true, true, true)).expect("the chain runs");
    let (err, n) = ground_error(&fx, &rep.align);
    println!("mapping error median {err:.4} px over {n}; map {} x {}", map.w, map.h);
    println!("replace {:?}\nhaze {:?}\nlight {:?}\ngrain {:?}\ncaveats {:?}", rep.replace, rep.haze.as_ref().map(|h| (&h.detail.outcome, h.removed, &h.detail.plane)), rep.light.as_ref().map(|l| (l.gain, &l.detail.choice, l.detail.lights)), rep.grain.as_ref().map(|g| (g.ratio_before, g.ratio_after)), rep.caveats);
    assert!(n > 2000 && err < 0.5, "median error {err} px over {n}");
    assert_eq!(rep.replace.detail.differ_outside, 0, "A's bytes outside the area, after the replace");
    let a = &fx.pair.a;
    let changed_outside = (0..a.px.len()).filter(|&k| work.placed.v[k] <= 0.0 && work.picture.px[k].map(f32::to_bits) != a.px[k].map(f32::to_bits)).count();
    assert!(changed_outside <= rep.replace.detail.fill_px, "only the fill band changes outside the area: {changed_outside} > {}", rep.replace.detail.fill_px);
    // The grain at matched brightness, per channel, band and bin (the
    // contract's measure; the summary ratio is printed beside it).
    let g = rep.grain.as_ref().expect("the grain ran");
    let cells: Vec<f32> = g.detail.ratio_after.iter().flatten().flatten().flatten().copied().collect();
    let (lo, hi) = cells.iter().fold((f32::INFINITY, 0.0f32), |(l, h), &r| (l.min(r), h.max(r)));
    println!("grain: summary {:.3} → {:.3}; {} cells after {lo:.3}–{hi:.3}", g.ratio_before, g.ratio_after, cells.len());
    for c in 0..3 {
        for k in 0..5 {
            let row = |t: &Vec<Vec<Vec<Option<f32>>>>| t[c][k].iter().map(|r| r.map_or("-".into(), |v| format!("{v:.2}"))).collect::<Vec<String>>().join(" ");
            println!("ch {c} band {k}: before {} after {} (target n {:?})", row(&g.detail.ratio_before), row(&g.detail.ratio_after), g.detail.target[c].n);
        }
    }
    let mut sorted = cells.clone();
    let median = super::pixel::quantile(&mut sorted, 0.5);
    // The median cell is held to the contract's [0.8, 1.25]; single cells of
    // the coarser bands in the brightest bin follow the fixture's textures
    // (the unrelated patch's stripes fall there), not its grain, and are
    // printed above.
    assert!(cells.len() >= 3 * 5 * 3 && (0.8..=1.25).contains(&median), "grain after median {median} ({lo}–{hi}) over {} cells", cells.len());
    assert!(g.ratio_after > g.ratio_before, "the grain match adds grain: {} → {}", g.ratio_before, g.ratio_after);
    let parallax = super::tests_blocks::ground_share(&fx, &fx.truth.parallax_a.v);
    // The ground lines up pixel for pixel in the median (the parallax patch
    // is a small part of it), so its texture is not refused.
    assert_eq!(rep.align.regions[0].tier, Tier::Pixel, "{:?}", rep.align.regions);
    assert!(!rep.caveats.contains(&Caveat::NoTexture { area: Area::Ground }), "{:?}", rep.caveats);
    let viewpoint = rep.caveats.iter().find_map(|c| match c { Caveat::Viewpoint { share, .. } => Some(*share), _ => None }).expect("a viewpoint caveat");
    assert!((viewpoint - parallax).abs() < 0.5 * parallax, "viewpoint share {viewpoint} against the patch's {parallax}");
    assert!(rep.caveats.iter().any(|c| matches!(c, Caveat::Uncovered { .. })), "part of the ground lies outside B");

    // The fixture's 480 px rows hold too few ground cells for the ground
    // plane, and the chain says so.
    assert!(rep.caveats.contains(&Caveat::HazeNotRun { area: Area::Ground, why: HazeOutcome::TooFewRows { rows: 0 } }), "{:?}", rep.caveats);

    // The same scene at three times the size, the dehaze alone. The haze
    // light it reads from B's sky above the horizon is the fixture's own (the
    // sky there IS that light). The ground plane it fits to B's dark channel
    // ends on its range's edge here (the fixture's plane vanishes far above
    // its horizon, and `c` and `y0` trade off over its gently curved rows),
    // and the block then removes nothing and says so — measured, not hoped:
    // the picture keeps B's haze and the caveat names the stop.
    let s0 = Spec::default();
    let big = Spec {
        size_a: (1440, 960),
        size_b: (1500, 1080),
        transform: super::fixtures::Similarity { shift: s0.transform.shift.map(|v| 3.0 * v), ..s0.transform },
        parallax_shift: s0.parallax_shift.map(|v| 3.0 * v),
        ..s0
    };
    let fx = generate(&big);
    let m = masks(&fx);
    let (_, rep, _) = composite(fx.pair.clone(), Vec::new(), &m, &params(false, false, true)).expect("the dehaze runs");
    let h = rep.haze.as_ref().expect("the dehaze ran");
    println!("dehaze alone at 3x: {:?}; airlight {:?} against {:?}; plane {:?}", h.detail.outcome, h.airlight, fx.truth.spec.airlight, h.detail.plane);
    for c in 0..3 {
        assert!((h.airlight[c] / fx.truth.spec.airlight[c] - 1.0).abs() < 0.1, "the haze light read {:?} against {:?}", h.airlight, fx.truth.spec.airlight);
    }
    let plane = h.detail.plane.expect("the ground plane was fitted");
    assert!(plane.rows >= 3 && plane.rms < 0.05, "{plane:?}");
    match h.detail.outcome {
        HazeOutcome::FitOnBound { .. } => {
            assert_eq!(h.removed, 0.0);
            assert!(rep.caveats.iter().any(|c| matches!(c, Caveat::HazeNotRun { why: HazeOutcome::FitOnBound { .. }, .. })), "{:?}", rep.caveats);
        }
        other => panic!("the fixture's plane was expected to end on its bound, got {other:?} — if the fit now converges, assert the haze it removes against the truth"),
    }
}

/// The memory budget of a full-size composite: at 61 MP for both photos the
/// replace's peak decides it, 58 bytes a pixel of A.
#[test]
fn pair_the_composite_budget_is_the_replace_peak_at_full_size() {
    let px = 61_000_000u64;
    let mb = composite_peak_mb(px, px, 0);
    println!("61 MP pair: {mb} MB");
    assert_eq!(mb, (58 * px).div_ceil(1 << 20));
    assert!(composite_peak_mb(1_000_000, 1_000_000, 0) >= crate::jobs::PER_PHOTO_PEAK_COMMIT_MB, "a small pair is the develop's floor");
}

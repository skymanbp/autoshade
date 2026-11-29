//! The pixel blocks and the composite against scenes with a known answer:
//! the synthetic pair (`fixtures`) aligned by its true transform, and scenes
//! built here for what the pair does not carry — a haze that follows the
//! contract's ground plane under a sky of pure airlight, buttes for the
//! colour line, and a smooth light difference large enough to cross-validate.

use super::composite::composite_aligned;
use super::dehaze::{dehaze_in, Removal};
use super::fixtures::{generate, sample, Spec, SyntheticPair};
use super::grain::match_grain_in;
use super::light::match_light_in;
use super::pixel::{de76, gauss, lab, lin, Outside};
use super::replace::replace_detail;
use super::*;
use crate::render::linear_to_srgb;

/// B on A's frame through the fixture's TRUE transform (bilinear), A's own
/// pixels where B has none.
pub(super) fn aligned_truth(fx: &SyntheticPair) -> Aligned {
    let s = &fx.truth.spec;
    let (wa, ha) = s.size_a;
    let mut px = fx.pair.a.px.clone();
    let mut covered = vec![false; wa * ha];
    for k in 0..wa * ha {
        let (x, y) = ((k % wa) as f32 + 0.5, (k / wa) as f32 + 0.5);
        let (bx, by) = s.transform.a_to_b((x, y), s.size_a, s.size_b);
        if let Some(p) = sample(&fx.pair.b, bx, by) {
            px[k] = p;
            covered[k] = true;
        }
    }
    Aligned { b_on_a: Frame { px, w: wa, h: ha, baked: None }, covered, residual_px: vec![f32::NAN; wa * ha] }
}

pub(super) fn masks_truth(fx: &SyntheticPair, region: Option<Rect>) -> Masks {
    let a = &fx.pair.a;
    Masks { w: a.w, h: a.h, sky: Some(fx.truth.sky_a.clone()), subject: None, region }
}

pub(super) fn params(area: Area, light: bool, grain: bool, dehaze: bool) -> Params {
    Params { areas: vec![area], area, light, grain, dehaze, ..Params::default() }
}

/// The share of the ground (1 − sky) a mask on A covers.
pub(super) fn ground_share(fx: &SyntheticPair, m: &[f32]) -> f32 {
    let g = |k: usize| 1.0 - fx.truth.sky_a.v[k];
    let (num, den) = (0..m.len()).fold((0.0f64, 0.0f64), |(n, d), k| (n + (g(k) * m[k]) as f64, d + g(k) as f64));
    (num / den) as f32
}

/// The reports lane B's blocks would make on the fixture, from its truth:
/// the ground lines up in outline only (the parallax patch), with a
/// viewpoint disagreement over the patch and a content one over the
/// unrelated patch.
pub(super) fn reports_truth(fx: &SyntheticPair, tier: Tier) -> (AlignReport, CheckReport) {
    let s = &fx.truth.spec;
    let fit = RegionFit { area: Area::Ground, tier, err_px: 0.0, p90_px: 0.0, covered: 1.0, share: 1.0 - fx.truth.sky_a.share() };
    let align = AlignReport { scale: s.transform.scale, rotation_deg: s.transform.rotation_deg, size_a: fx.pair.a.size(), size_b: fx.pair.b.size(), full_scale: 1.0, regions: vec![fit], detail: Default::default() };
    let d = |kind, m: &SoftMask| Disagreement { area: Area::Ground, kind, share: ground_share(fx, &m.v), px: 6.0 };
    let check = CheckReport {
        disagree: vec![d(DisagreeKind::Geometry, &fx.truth.parallax_a), d(DisagreeKind::Content, &fx.truth.unrelated_a)],
        ev: 0.0,
        replace: vec![Area::Ground],
        borrow_texture: Vec::new(),
    };
    (align, check)
}

pub(super) fn bits(p: [f32; 3]) -> [u32; 3] {
    p.map(f32::to_bits)
}

/// Pixels whose bytes differ from A outside the region: nothing of B
/// placed, and not in the fill band (`fill`, where B covers A).
pub(super) fn differ_outside(work: &Work, a: &Frame, fill: &std::collections::HashMap<usize, [f32; 3]>, covered: &[bool]) -> usize {
    (0..a.px.len()).filter(|&k| work.placed.v[k] <= 0.0 && !(covered[k] && fill.contains_key(&k)) && bits(work.picture.px[k]) != bits(a.px[k])).count()
}

/// The layer the stages mix over for `params` on `pair`.
pub(super) fn outside_of<'a>(pair: &'a PairFrames, masks: &Masks, params: &Params) -> Outside<'a> {
    super::edge::outside(&pair.a, masks, params).unwrap().0
}

/// The fixture's ground replaced: before the grain match B's grain is the
/// fixture's ratio below A's; after it, every band, channel and brightness
/// bin the contract measures is within [0.8, 1.25]. One seed is one field.
#[test]
fn pair_grain_matches_every_band_to_a() {
    // No haze, under the sky the fixture had at its skyline before its sky
    // became its haze light: the 8–16 px band of the ground's tiles along the
    // skyline also reads the sky's edge, and this is the edge the block's
    // tolerance was measured against.
    let fx = generate(&Spec { airlight: [0.0; 3], horizon: [0.285, 0.355, 0.55], ..Spec::default() });
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let p = params(Area::Ground, false, true, false);
    let (work, _rep, fill) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let outside = Outside { a: &fx.pair.a, fill };
    let mut out = work.clone();
    let rep = match_grain_in(&fx.pair, &outside, &mut out, &masks, &p, 11).unwrap();
    let det = rep.detail.clone();
    println!("fixture grain ratio {:.3}; report {:?}", fx.truth.grain_ratio, rep);
    let (mut lo, mut hi, mut n) = (f32::INFINITY, 0.0f32, 0);
    for c in 0..3 {
        for k in 0..5 {
            let before: Vec<String> = det.ratio_before[c][k].iter().map(|r| r.map_or("-".into(), |v| format!("{v:.2}"))).collect();
            let after: Vec<String> = det.ratio_after[c][k].iter().map(|r| r.map_or("-".into(), |v| format!("{v:.2}"))).collect();
            println!("ch {c} band {k}: before {} after {}", before.join(" "), after.join(" "));
            for r in det.ratio_after[c][k].iter().flatten() {
                (lo, hi, n) = (lo.min(*r), hi.max(*r), n + 1);
            }
        }
    }
    println!("after: {n} cells, ratio {lo:.3}–{hi:.3}");
    assert!(n >= 3 * 5 * 4, "most cells are measured: {n}");
    assert!(lo >= 0.8 && hi <= 1.25, "ratio after {lo}–{hi}");
    for c in 0..3 {
        for (b, a) in det.ratio_before[c][0].iter().zip(&det.ratio_after[c][0]) {
            if let (Some(b), Some(a)) = (b, a) {
                assert!(*b < 0.85 && (a - 1.0).abs() < (b - 1.0).abs(), "band 0–1 px of channel {c} starts under A's and moves to it: {b} → {a}");
            }
        }
    }
    assert!(rep.ratio_after > rep.ratio_before);
    assert_eq!(differ_outside(&out, &fx.pair.a, &outside.fill, &aligned.covered), 0);
    let mut again = work.clone();
    match_grain_in(&fx.pair, &outside, &mut again, &masks, &p, 11).unwrap();
    assert!(again.picture.px.iter().zip(&out.picture.px).all(|(x, y)| bits(*x) == bits(*y)), "one seed, one field");
    let mut other = work.clone();
    match_grain_in(&fx.pair, &outside, &mut other, &masks, &p, 12).unwrap();
    assert_ne!(other.picture.px, out.picture.px, "another seed, another field");
}

/// Where B's grain already exceeds A's in a band, channel and bin, nothing
/// is added there.
#[test]
fn pair_grain_adds_nothing_where_b_already_exceeds_a() {
    let fx = generate(&Spec { airlight: [0.0; 3], noise_a: 0.006, noise_b: 0.03, ..Spec::default() });
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let p = params(Area::Ground, false, true, false);
    let (work, _rep, fill) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let mut out = work.clone();
    let det = match_grain_in(&fx.pair, &Outside { a: &fx.pair.a, fill }, &mut out, &masks, &p, 11).unwrap().detail;
    println!("held {} of {} cells", det.held.len(), 3 * 5 * det.edges.len().saturating_sub(1));
    assert!(!det.held.is_empty());
    for &(c, k, b) in &det.held {
        assert_eq!(det.added[c][k][b], 0.0, "held ({c}, {k}, {b}) adds nothing");
    }
    for c in 0..3 {
        for k in 0..5 {
            for b in 0..det.edges.len() - 1 {
                if let (Some(e), Some(t)) = (det.before[c].amp[k][b], det.target[c].amp[k][b])
                    && e >= t
                {
                    assert!(det.held.contains(&(c, k, b)));
                }
            }
        }
    }
    if det.added.iter().flatten().flatten().all(|&v| v == 0.0) {
        assert_eq!(out.picture.px, work.picture.px, "nothing added: the picture is unchanged");
    }
}

/// A scene the contract's dehaze is built for, on A's frame: a flat horizon
/// at `hz`, B's sky there pure airlight, ground radiance `J` with a few black
/// patches, haze `h(y) = 1 − exp(−c / (y − y0))` laid ADDITIVELY in linear
/// light, `I = J + A·h`, and grain. Returns (hazed, clean J encoded, sky mask,
/// the truth h per pixel).
fn haze_scene(w: usize, h: usize, hz: usize, buttes: bool) -> (Frame, Frame, SoftMask, Vec<f32>) {
    let air = [0.12f32, 0.13, 0.15];
    let (c, y0) = (10.0f32, hz as f32 - 15.0);
    let mut hazed = Vec::with_capacity(w * h);
    let mut clean = Vec::with_capacity(w * h);
    let mut sky = Vec::with_capacity(w * h);
    let mut truth = Vec::with_capacity(w * h);
    let smooth = |x: usize, y: usize, s: u64| {
        let (gx, gy) = (x as f32 / 6.0, y as f32 / 6.0);
        let (ix, iy) = (gx.floor() as u64, gy.floor() as u64);
        let (fx, fy) = (gx.fract(), gy.fract());
        let at = |i: u64, j: u64| super::pixel::unit(s, i * 100_003 + j) as f32;
        let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * fx;
        let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * fx;
        top + (bottom - top) * fy
    };
    for y in 0..h {
        for x in 0..w {
            let k = (y * w + x) as u64;
            let in_butte = |x0: usize, x1: usize| buttes && (x0..x1).contains(&x) && y + 60 >= hz && y < hz;
            let (j, hh, is_sky) = if in_butte(100, 180) {
                // A face lit by shading only: one colour scaled.
                let s = 0.3 + 0.7 * smooth(x, y, 5);
                ([0.15 * s, 0.09 * s, 0.06 * s], 0.2, false)
            } else if in_butte(400, 480) {
                // A face of independently varying channels: no colour line.
                ([0.02 + 0.2 * smooth(x, y, 6), 0.02 + 0.2 * smooth(x, y, 7), 0.02 + 0.2 * smooth(x, y, 8)], 0.0, false)
            } else if y < hz {
                ([0.0; 3], 1.0, true)
            } else {
                let dark = (x / 16) % 9 == 4;
                let v = smooth(x, y, 1);
                let tint = smooth(x, y, 2);
                let j = if dark { [0.0015, 0.0015, 0.0015] } else { [0.05 + 0.20 * v + 0.03 * tint, 0.045 + 0.16 * v, 0.03 + 0.10 * v - 0.02 * tint] };
                (j, 1.0 - (-c / (y as f32 + 0.5 - y0)).exp(), false)
            };
            let i: [f32; 3] = std::array::from_fn(|ch| j[ch] + air[ch] * hh);
            hazed.push(std::array::from_fn(|ch| linear_to_srgb(i[ch]) + 0.002 * gauss(9 + ch as u64, k)));
            clean.push(j.map(linear_to_srgb));
            sky.push(if is_sky { 1.0 } else { 0.0 });
            truth.push(if is_sky { 0.0 } else { hh });
        }
    }
    let f = |px| Frame { px, w, h, baked: None };
    (f(hazed), f(clean), SoftMask { w, h, v: sky }, truth)
}

/// The dehaze on `scene` by `removal`, the whole frame B's. A is the scene
/// without haze (its sky black, as a night's): the block reads A's sky from
/// A's own light, and a hazed horizon as bright as the sky above it is B's
/// trait, not A's.
fn run_dehaze(scene: &(Frame, Frame, SoftMask, Vec<f32>), removal: Removal) -> (Work, HazeReport, HazeDetail, Option<super::dehaze::HazeField>) {
    let (b, clean, sky, _) = scene;
    let masks = Masks { w: b.w, h: b.h, sky: Some(sky.clone()), subject: None, region: None };
    let mut work = Work { picture: b.clone(), placed: SoftMask { w: b.w, h: b.h, v: vec![1.0; b.w * b.h] }, content_edge: Vec::new() };
    let ok = vec![true; b.w * b.h];
    let outside = Outside { a: clean, fill: Default::default() };
    let (rep, field) = dehaze_in(b, &ok, &outside, &mut work, &masks, &params(Area::All, false, false, true), removal);
    let det = rep.detail.clone();
    (work, rep, det, field)
}

/// ΔE of `out` to the clean picture over ground cells the floor did not
/// limit, below the horizon band: (median, p95, max, n).
fn de_unlimited(out: &Frame, clean: &Frame, det: &HazeDetail, hz: usize) -> (f32, f32, f32, usize) {
    let cw = out.w.div_ceil(8);
    let mut v: Vec<f32> = (0..out.px.len())
        .filter(|&k| {
            let (x, y) = (k % out.w, k / out.w);
            y >= hz + 8 && !det.limited[(y / 8) * cw + x / 8] && !det.limited.get((y / 8) * cw + x / 8 + 1).copied().unwrap_or(false)
        })
        .map(|k| de76(lab(out.px[k]), lab(clean.px[k])))
        .collect();
    let n = v.len();
    let q = |v: &mut Vec<f32>, q: f32| super::pixel::quantile(v, q);
    (q(&mut v, 0.5), q(&mut v, 0.95), q(&mut v, 1.0), n)
}

/// The dehaze recovers the clean picture within ΔE 2 where the noise floor
/// does not bind, leaves (and reports) haze where it does — the black
/// patches — and the same estimate removed in the ENCODED values, or
/// divided out instead of subtracted, does not recover it.
#[test]
fn pair_dehaze_subtracts_in_linear_light_and_reports_what_it_left() {
    let hz = 140;
    let scene = haze_scene(640, 400, hz, false);
    let (work, rep, det, field) = run_dehaze(&scene, Removal::Subtract);
    println!("report {rep:?}");
    println!("plane {:?}; limited {:.3}, left median {:.3} p90 {:.3}; modelled {:.3} removed {:.3} left share {:.3}", det.plane, det.limited_share, det.left_median, det.left_p90, det.modelled_mean, det.removed_mean, det.left_share);
    assert_eq!(det.outcome, HazeOutcome::Removed);
    assert!(field.is_some());
    for c in 0..3 {
        assert!((rep.airlight[c] / [0.12, 0.13, 0.15][c] - 1.0).abs() < 0.03, "airlight {:?}", rep.airlight);
    }
    let (med, p95, max, n) = de_unlimited(&work.picture, &scene.1, &det, hz);
    println!("subtract: ΔE median {med:.2} p95 {p95:.2} max {max:.2} over {n} px");
    assert!(n > 100_000 && p95 <= 2.0, "ΔE p95 {p95}");
    assert!(det.limited_share > 0.0 && det.left_median > 0.0 && det.left_share > 0.0, "the black patches keep haze, reported");
    for removal in [Removal::Encoded, Removal::Divide] {
        let (w2, _, d2, _) = run_dehaze(&scene, removal);
        let (m2, p2, x2, _) = de_unlimited(&w2.picture, &scene.1, &d2, hz);
        println!("{removal:?}: ΔE median {m2:.2} p95 {p2:.2} max {x2:.2}");
        assert!(p2 > 2.0 && p2 > 2.0 * p95, "{removal:?} must fail: p95 {p2}");
    }
}

/// A butte whose face is one colour scaled by shading gets its haze from the
/// colour line; a face of independent channels has no clear minimum, and
/// the block removes nothing there and says so.
#[test]
fn pair_dehaze_colour_line_on_buttes() {
    // Wide enough that each row keeps the contract's 50 cells once the
    // butte columns (each butte's span ± its height) are left out.
    let scene = haze_scene(1280, 400, 140, true);
    let (_, _, det, _) = run_dehaze(&scene, Removal::Subtract);
    for c in &det.components {
        println!("{c:?}");
    }
    let lined = det.components.iter().find(|c| c.x[0] <= 104 && c.x[1] >= 168).expect("the shaded butte is a component");
    let mixed = det.components.iter().find(|c| c.x[0] <= 404 && c.x[1] >= 476).expect("the mixed butte is a component");
    assert!(lined.clear && (lined.h_b - 0.2).abs() <= 0.02, "the colour line finds 0.2: {lined:?}");
    assert!(!mixed.clear && mixed.h_b == 0.0, "no clear minimum, none removed: {mixed:?}");
}

/// Lane A's fixture's sky at the horizon is its own haze light, so the
/// block reads that light from B's sky above the horizon (within 10 %; the
/// sky 8–40 px up is a little bluer); its rows hold fewer than the
/// contract's 50 ground cells, so it removes nothing, leaves the picture as
/// it was, and says why — too few rows for the ground plane.
#[test]
fn pair_dehaze_on_the_lane_a_fixture_reads_its_haze_light_and_says_why_it_stops() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let p = params(Area::Ground, false, false, true);
    let (work, _rep, fill) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let outside = Outside { a: &fx.pair.a, fill };
    let mut out = work.clone();
    let (rep, field) = dehaze_in(&aligned.b_on_a, &aligned.covered, &outside, &mut out, &masks, &p, Removal::Subtract);
    let det = rep.detail.clone();
    println!("fixture airlight {:?}, read {:?}; outcome {:?}, plane {:?}", fx.truth.spec.airlight, det.airlight, det.outcome, det.plane);
    assert_eq!(det.outcome, HazeOutcome::TooFewRows { rows: 0 });
    assert!(field.is_none() && rep.removed == 0.0 && (rep.t_min, rep.t_max) == (1.0, 1.0));
    assert!(out.picture.px.iter().zip(&work.picture.px).all(|(x, y)| bits(*x) == bits(*y)), "the picture is unchanged");
    let read = det.airlight.expect("an airlight is read from the sky above the horizon");
    for c in 0..3 {
        assert!((read[c] / fx.truth.spec.airlight[c] - 1.0).abs() < 0.1, "the fixture's own haze light is read: {read:?}");
    }
}

/// A ground-plane fit that ends on the edge of its searched range is the
/// contract's refusal: with no haze laid on the scene, `c` ends on 0 and
/// nothing is removed.
#[test]
fn pair_dehaze_refuses_a_fit_on_its_bound() {
    let (b, clean, sky, _) = haze_scene(640, 400, 140, false);
    // The same scene with no haze: B is the clean radiance plus grain.
    let b = Frame { px: b.px.iter().zip(&clean.px).enumerate().map(|(k, (_, c))| std::array::from_fn(|ch| c[ch] + 0.002 * gauss(9 + ch as u64, k as u64))).collect(), ..b };
    // Keep B's sky the airlight, as in the hazed scene.
    let b = Frame { px: b.px.iter().zip(&sky.v).map(|(p, &s)| if s >= 1.0 { [0.12f32, 0.13, 0.15].map(linear_to_srgb) } else { *p }).collect(), ..b };
    let (_, rep, det, field) = run_dehaze(&(b, clean, sky, Vec::new()), Removal::Subtract);
    println!("no haze: {:?}, plane {:?}", det.outcome, det.plane);
    assert!(matches!(det.outcome, HazeOutcome::FitOnBound { .. }), "{:?}", det.outcome);
    assert!(field.is_none() && rep.removed == 0.0);
}

/// A light scene for the cross-validation: B a textured picture, A the same
/// picture under `gain(x, y)` per channel, each with its own grain.
pub(super) fn light_scene(gain: &dyn Fn(usize, usize) -> [f32; 3]) -> (PairFrames, Work, Masks) {
    let (w, h) = (1536, 1024);
    let tex = |x: usize, y: usize| {
        let v = super::pixel::unit(3, ((x / 5) * 10_007 + y / 5) as u64) as f32;
        let s = (x as f32 * 0.07).sin() * (y as f32 * 0.05).cos();
        [0.08 + 0.10 * v + 0.03 * s, 0.07 + 0.09 * v + 0.03 * s, 0.05 + 0.07 * v + 0.02 * s]
    };
    let mut a = Vec::with_capacity(w * h);
    let mut b = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let k = (y * w + x) as u64;
            let j = tex(x, y);
            let g = gain(x, y);
            a.push(std::array::from_fn(|c| linear_to_srgb(j[c] * g[c]) + 0.01 * gauss(20 + c as u64, k)));
            b.push(std::array::from_fn(|c| linear_to_srgb(j[c]) + 0.003 * gauss(30 + c as u64, k)));
        }
    }
    let f = |px| Frame { px, w, h, baked: None };
    let pair = PairFrames { a: f(a), b: f(b.clone()), optics: Default::default(), full_scale: [1.0; 2] };
    let work = Work { picture: f(b), placed: SoftMask { w, h, v: vec![1.0; w * h] }, content_edge: Vec::new() };
    (pair, work, Masks { w, h, ..Masks::default() })
}

/// With a smooth light difference the held-out rule picks a scale that
/// beats one ratio per channel, and the result follows A's large-scale
/// light; with one flat ratio per channel, FLAT wins and is used.
#[test]
fn pair_light_picks_its_scale_by_held_out_prediction() {
    let smooth = |x: usize, y: usize| {
        let g = (0.5 * (std::f32::consts::TAU * x as f32 / 1536.0).sin() * (std::f32::consts::PI * y as f32 / 1024.0).cos()).exp();
        [1.1 * g, g, 0.9 * g]
    };
    let (pair, mut work, masks) = light_scene(&smooth);
    let p = params(Area::All, true, false, false);
    let rep = match_light_in(&pair, &outside_of(&pair, &masks, &p), &mut work, &masks, &p, None, true).unwrap();
    let det = rep.detail.clone();
    println!("smooth: {rep:?}\n  chose {:?} {:?}, noise carried {:.4}", det.scale_px, det.choice, det.noise_carried);
    for c in &det.cv {
        println!("  cv {:?}: {:.4} ({} aggregates)", c.scale_px, c.rms_log_err, c.n);
    }
    assert_eq!(det.choice, ScaleChoice::Chosen);
    let flat_err = det.cv.last().unwrap().rms_log_err;
    let best = det.cv.iter().map(|c| c.rms_log_err).fold(f32::INFINITY, f32::min);
    assert!(best < flat_err, "a scale beats FLAT: {best} against {flat_err}");
    // 64 px block means of the output's luminance against A's.
    let lum = |f: &Frame, bx: usize, by: usize| {
        let mut s = 0.0f64;
        for y in by * 64..by * 64 + 64 {
            for x in bx * 64..bx * 64 + 64 {
                s += super::pixel::luma(lin(f.px[y * f.w + x])) as f64;
            }
        }
        s
    };
    let p90 = |f: &Frame| {
        let mut e: Vec<f32> = (0..16).flat_map(|by| (0..24).map(move |bx| (bx, by))).map(|(bx, by)| (lum(f, bx, by) / lum(&pair.a, bx, by)).ln().abs() as f32).collect();
        (super::pixel::quantile(&mut e.clone(), 0.5), super::pixel::quantile(&mut e, 0.9))
    };
    let (before, after) = (p90(&pair.b), p90(&work.picture));
    println!("  |log(· / A)| over 64 px blocks, median and p90: B {before:?}, output {after:?}");
    assert!(after.1 < 0.25 * before.1, "the output follows A's light: p90 {} from {}", after.1, before.1);

    let (pair, mut work, masks) = light_scene(&|_, _| [1.2, 1.0, 0.8]);
    let rep = match_light_in(&pair, &outside_of(&pair, &masks, &p), &mut work, &masks, &p, None, true).unwrap();
    let det = rep.detail.clone();
    println!("flat: {rep:?}\n  chose {:?} {:?}", det.scale_px, det.choice);
    for c in &det.cv {
        println!("  cv {:?}: {:.5} ({} aggregates)", c.scale_px, c.rms_log_err, c.n);
    }
    assert_eq!((det.choice, det.scale_px), (ScaleChoice::FlatWon, None));
    for (c, want) in [1.2f32, 1.0, 0.8].iter().enumerate() {
        assert!((rep.gain[c] / want - 1.0).abs() < 0.01, "gain {:?}", rep.gain);
    }
}

/// The lane A fixture is one 512 px block: too few to fold five ways, so the
/// light match is one ratio per channel, and says why.
#[test]
fn pair_light_on_a_small_frame_is_one_ratio_and_says_why() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let p = params(Area::Ground, true, false, false);
    let (mut work, _rep, fill) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let det = match_light_in(&fx.pair, &Outside { a: &fx.pair.a, fill }, &mut work, &masks, &p, None, true).unwrap().detail;
    assert_eq!((det.choice, det.scale_px, det.cv.len()), (ScaleChoice::TooFewBlocks, None, 0));
}

/// Each option switched off leaves its stage out exactly: the chain with a
/// stage off equals the other stages run by hand in the chain's order, bit
/// for bit, and all three off is the replace alone.
#[test]
fn pair_composite_options_switch_their_stage_off() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let (align, check) = reports_truth(&fx, Tier::Outline);
    let by_hand = |light: bool, grain: bool, dehaze: bool| {
        let p = params(Area::Ground, light, grain, dehaze);
        let (mut work, _rep, fill) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
        let outside = Outside { a: &fx.pair.a, fill };
        let field = if dehaze { dehaze_in(&aligned.b_on_a, &aligned.covered, &outside, &mut work, &masks, &p, Removal::Subtract).1 } else { None };
        if light {
            match_light_in(&fx.pair, &outside, &mut work, &masks, &p, field.as_ref(), true).unwrap();
        }
        if grain {
            match_grain_in(&fx.pair, &outside, &mut work, &masks, &p, super::grain::SEED).unwrap();
        }
        for px in work.picture.px.iter_mut() {
            *px = px.map(|v| v.clamp(0.0, 1.0));
        }
        work.picture.px
    };
    for (light, grain, dehaze) in [(false, false, false), (false, true, true), (true, false, true), (true, true, false), (true, true, true)] {
        let (work, rep) = composite_aligned(&fx.pair, aligned.clone(), align.clone(), check.clone(), &masks, &params(Area::Ground, light, grain, dehaze)).unwrap();
        assert_eq!((rep.light.is_some(), rep.grain.is_some(), rep.haze.is_some()), (light, grain, dehaze));
        let want = by_hand(light, grain, dehaze);
        assert!(work.picture.px.iter().zip(&want).all(|(x, y)| bits(*x) == bits(*y)), "light {light} grain {grain} dehaze {dehaze}");
    }
}

/// The chain on the fixture says what the fixture implies: the ground lines
/// up in outline only (no texture), part of it is seen from another
/// viewpoint (the parallax patch's share), and part lies outside B's frame
/// (the share the truth's coverage gives). A border tier `None` refuses.
#[test]
fn pair_composite_caveats_follow_the_fixture() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let (align, check) = reports_truth(&fx, Tier::Outline);
    let (_, rep) = composite_aligned(&fx.pair, aligned.clone(), align.clone(), check.clone(), &masks, &params(Area::Ground, true, true, true)).unwrap();
    println!("caveats {:?}\nlight {:?}\ngrain {:?}\nhaze {:?}\nclipped {}", rep.caveats, rep.light, rep.grain, rep.haze, rep.clipped_px);
    let parallax = ground_share(&fx, &fx.truth.parallax_a.v);
    let uncovered_truth = ground_share(&fx, &fx.truth.covered_a.iter().map(|&c| if c { 0.0 } else { 1.0 }).collect::<Vec<_>>());
    assert!(rep.caveats.contains(&Caveat::NoTexture { area: Area::Ground }));
    assert!(rep.caveats.contains(&Caveat::Viewpoint { area: Area::Ground, share: parallax, px: 6.0 }));
    assert!(rep.caveats.iter().any(|c| matches!(c, Caveat::OtherDetail { area: Area::Ground, .. })), "the unrelated patch is said as other detail");
    let unc = rep.caveats.iter().find_map(|c| match c { Caveat::Uncovered { area: Area::Ground, share } => Some(*share), _ => None }).expect("an uncovered caveat");
    println!("uncovered: block {unc:.4}, truth {uncovered_truth:.4}");
    assert!(uncovered_truth > 0.005 && (unc - uncovered_truth).abs() < 0.01);
    assert!(!rep.caveats.iter().any(|c| matches!(c, Caveat::Light { .. })), "no light disagreement was reported");
    assert!(rep.replaced_share > 0.4 && rep.light.is_some() && rep.grain.is_some() && rep.haze.is_some());

    let (none, _) = reports_truth(&fx, Tier::None);
    assert_eq!(composite_aligned(&fx.pair, aligned.clone(), none, check.clone(), &masks, &params(Area::Ground, true, true, true)).unwrap_err(), Refusal::NoBorder { area: Area::Ground });
    let (pixel, _) = reports_truth(&fx, Tier::Pixel);
    let (_, rep) = composite_aligned(&fx.pair, aligned, pixel, check, &masks, &params(Area::Ground, false, false, false)).unwrap();
    assert!(!rep.caveats.contains(&Caveat::NoTexture { area: Area::Ground }));
}

/// A stop asked for before the chain starts ends it with `Cancelled`, on the
/// calling thread.
#[test]
fn pair_composite_stops_when_cancelled() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let (align, check) = reports_truth(&fx, Tier::Outline);
    let cancel = crate::advisor::spend::Cancel::new();
    cancel.cancel();
    let out = cancel.scope(|| composite_aligned(&fx.pair, aligned, align, check, &masks, &params(Area::Ground, true, true, true)));
    assert_eq!(out.unwrap_err(), Refusal::Cancelled);
}

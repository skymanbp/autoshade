//! The pixel blocks and the composite against scenes with a known answer:
//! the synthetic pair (`fixtures`) aligned by its true transform, and scenes
//! built here for what the pair does not carry — a haze that follows the
//! contract's ground plane under a sky of pure airlight, buttes for the
//! colour line, and a smooth light difference large enough to cross-validate.

use super::composite::composite_aligned;
use super::dehaze::{dehaze_in, Removal};
use super::fixtures::{generate, sample, Spec, SyntheticPair};
use super::grain::match_grain_in;
use super::light::{match_light_in, ScaleChoice};
use super::pixel::{de76, gauss, lab, lin};
use super::replace::replace_detail;
use super::*;
use crate::render::linear_to_srgb;

/// B on A's frame through the fixture's TRUE transform (bilinear), A's own
/// pixels where B has none.
fn aligned_truth(fx: &SyntheticPair) -> Aligned {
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

fn masks_truth(fx: &SyntheticPair, region: Option<Rect>) -> Masks {
    let a = &fx.pair.a;
    Masks { w: a.w, h: a.h, sky: Some(fx.truth.sky_a.clone()), subject: None, region }
}

fn params(area: Area, light: bool, grain: bool, dehaze: bool) -> Params {
    Params { areas: vec![area], area, light, grain, dehaze, ..Params::default() }
}

/// The share of the ground (1 − sky) a mask on A covers.
fn ground_share(fx: &SyntheticPair, m: &[f32]) -> f32 {
    let g = |k: usize| 1.0 - fx.truth.sky_a.v[k];
    let (num, den) = (0..m.len()).fold((0.0f64, 0.0f64), |(n, d), k| (n + (g(k) * m[k]) as f64, d + g(k) as f64));
    (num / den) as f32
}

/// The reports lane B's blocks would make on the fixture, from its truth:
/// the ground lines up in outline only (the parallax patch), with a
/// viewpoint disagreement over the patch and a content one over the
/// unrelated patch.
fn reports_truth(fx: &SyntheticPair, tier: Tier) -> (AlignReport, CheckReport) {
    let s = &fx.truth.spec;
    let fit = RegionFit { area: Area::Ground, tier, err_px: 0.0, p90_px: 0.0, covered: 1.0, share: 1.0 - fx.truth.sky_a.share() };
    let align = AlignReport { scale: s.transform.scale, rotation_deg: s.transform.rotation_deg, size_a: fx.pair.a.size(), size_b: fx.pair.b.size(), regions: vec![fit] };
    let d = |kind, m: &SoftMask| Disagreement { area: Area::Ground, kind, share: ground_share(fx, &m.v), px: 6.0 };
    let check = CheckReport {
        disagree: vec![d(DisagreeKind::Geometry, &fx.truth.parallax_a), d(DisagreeKind::Content, &fx.truth.unrelated_a)],
        ev: 0.0,
        replace: vec![Area::Ground],
        borrow_texture: Vec::new(),
    };
    (align, check)
}

fn bits(p: [f32; 3]) -> [u32; 3] {
    p.map(f32::to_bits)
}

/// Pixels whose bytes differ from A where nothing of B was placed.
fn differ_outside(work: &Work, a: &Frame) -> usize {
    (0..a.px.len()).filter(|&k| work.placed.v[k] <= 0.0 && bits(work.picture.px[k]) != bits(a.px[k])).count()
}

/// The output is A's size, and every pixel outside the placed area is A's
/// bytes — counted, for a cut area, a box and the whole frame, after replace
/// and after the whole chain.
#[test]
fn pair_replace_keeps_a_bytes_outside_the_area() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let r = Rect { left: 0.2, top: 0.5, right: 0.7, bottom: 0.9 };
    let masks = masks_truth(&fx, Some(r));
    for area in [Area::Ground, Area::Sky, Area::Box, Area::All] {
        let (work, rep, det) = replace_detail(&fx.pair, &aligned, &masks, &params(area, false, false, false)).unwrap();
        assert_eq!((work.picture.w, work.picture.h, work.picture.px.len()), (480, 320, 480 * 320), "{area:?}");
        let n = differ_outside(&work, &fx.pair.a);
        let outside = work.placed.v.iter().filter(|&&p| p <= 0.0).count();
        println!("{area:?}: replaced {:.3}, seam ΔE {:.2}, border {:?}, soft {} unmixed {}, outside {outside} px differing {n}", rep.replaced_share, rep.seam_de, det.border, det.soft_px, det.unmixed_px);
        assert_eq!((n, det.differ_outside), (0, 0), "{area:?}");
        assert!(outside > 0, "{area:?}: some of A stays (B does not cover all of A)");
    }
    let (align, check) = reports_truth(&fx, Tier::Outline);
    let (work, _, _) = composite_aligned(&fx.pair, aligned, align, check, &masks, &params(Area::Ground, true, true, true)).unwrap();
    assert_eq!(differ_outside(&work, &fx.pair.a), 0, "after the whole chain");
}

/// Mean ΔE to A over the soft edge, the block's unmixed output against a
/// plain mix of B over A by the same weight; and the soft and unmixed counts.
fn unmix_against_plain(pair: &PairFrames, aligned: &Aligned, masks: &Masks) -> (f64, f64, usize, super::replace::ReplaceDetail) {
    let (work, _, det) = replace_detail(pair, aligned, masks, &params(Area::Ground, false, false, false)).unwrap();
    let (mut unmixed, mut plain, mut n) = (0.0f64, 0.0f64, 0);
    for k in 0..work.placed.v.len() {
        let p = work.placed.v[k];
        if !(p > 0.0 && p < 1.0) {
            continue;
        }
        let (za, zb) = (lin(pair.a.px[k]), lin(aligned.b_on_a.px[k]));
        let mix: [f32; 3] = std::array::from_fn(|c| linear_to_srgb((1.0 - p) * za[c] + p * zb[c]));
        unmixed += de76(lab(work.picture.px[k]), lab(pair.a.px[k])) as f64;
        plain += de76(lab(mix), lab(pair.a.px[k])) as f64;
        n += 1;
    }
    (unmixed / n.max(1) as f64, plain / n.max(1) as f64, n, det)
}

/// B's soft edge is unmixed: on a ground that is one colour near the edge
/// (the contract's premise: B's edge pixel is a mixture of its two local
/// levels), with B's sky red where A's is blue, a plain mix of B's edge
/// pixels over A drags the red in; the unmixed edge stays near the mix of A
/// with B's true ground by the same weight, `(1 − p)·z_A + p·ground`.
#[test]
fn pair_replace_unmixes_bs_edge() {
    let (w, h) = (480, 320);
    let skyline = |x: usize| 150.0 + 20.0 * (x as f32 * 0.02).sin();
    let mut sky = Vec::new();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for y in 0..h {
        for x in 0..w {
            let k = (y * w + x) as u64;
            // Each pixel's sky share over a 3 px soft edge.
            let s = ((skyline(x) - y as f32) / 3.0 + 0.5).clamp(0.0, 1.0);
            let ground = [0.06, 0.04, 0.025];
            let mixed = |top: [f32; 3], seed: u64| -> [f32; 3] { std::array::from_fn(|c| linear_to_srgb(s * top[c] + (1.0 - s) * ground[c]) + 0.002 * gauss(seed + c as u64, k)) };
            a.push(mixed([0.20, 0.28, 0.55], 40));
            b.push(mixed([0.60, 0.05, 0.05], 50));
            sky.push(s);
        }
    }
    let f = |px| Frame { px, w, h, baked: None };
    let pair = PairFrames { a: f(a), b: f(b.clone()) };
    let aligned = Aligned { b_on_a: f(b), covered: vec![true; w * h], residual_px: vec![f32::NAN; w * h] };
    let masks = Masks { w, h, sky: Some(SoftMask { w, h, v: sky }), subject: None, region: None };
    let (to_a, plain_to_a, n, det) = unmix_against_plain(&pair, &aligned, &masks);
    let (work, _, _) = replace_detail(&pair, &aligned, &masks, &params(Area::Ground, false, false, false)).unwrap();
    let (mut unmixed, mut plain) = (0.0f64, 0.0f64);
    for k in 0..work.placed.v.len() {
        let p = work.placed.v[k];
        if !(p > 0.0 && p < 1.0) {
            continue;
        }
        let (za, zb) = (lin(pair.a.px[k]), lin(aligned.b_on_a.px[k]));
        let ideal: [f32; 3] = std::array::from_fn(|c| linear_to_srgb((1.0 - p) * za[c] + p * [0.06, 0.04, 0.025][c]));
        let mix: [f32; 3] = std::array::from_fn(|c| linear_to_srgb((1.0 - p) * za[c] + p * zb[c]));
        unmixed += de76(lab(work.picture.px[k]), lab(ideal)) as f64;
        plain += de76(lab(mix), lab(ideal)) as f64;
    }
    let (unmixed, plain) = (unmixed / n as f64, plain / n as f64);
    println!("one-colour ground: soft {n}, unmixed {}; mean ΔE to A: unmixed {to_a:.2}, plain {plain_to_a:.2}; to the ideal mix: unmixed {unmixed:.2}, plain {plain:.2}; border {:?}", det.unmixed_px, det.border);
    assert!(n > 500 && det.unmixed_px == n, "the soft edge is there and unmixed: {n}");
    assert!(unmixed < 0.25 * plain, "unmixed {unmixed} against plain {plain}");
}

/// The same comparison on lane A's fixture, whose ground is textured to the
/// finest scale: B's luminance opacity reads texture inside the measured
/// edge band as mixing. Measured and printed for the lane report.
#[test]
fn pair_replace_unmix_on_the_textured_fixture_is_measured() {
    let mut fx = generate(&Spec { airlight: [0.0; 3], noise_a: 0.004, noise_b: 0.004, ..Spec::default() });
    let mut aligned = aligned_truth(&fx);
    for (k, px) in aligned.b_on_a.px.iter_mut().enumerate() {
        let s = fx.truth.sky_a.v[k];
        let z = lin(*px);
        // B's sky share of each pixel, recoloured: red light in place of sky.
        let red = [0.6, 0.05, 0.05];
        *px = std::array::from_fn(|c| linear_to_srgb(z[c] * (1.0 - s) + s * red[c]));
    }
    fx.pair.b = aligned.b_on_a.clone();
    let masks = masks_truth(&fx, None);
    let (unmixed, plain, n, det) = unmix_against_plain(&fx.pair, &aligned, &masks);
    println!("textured fixture: soft {n}, unmixed {}; mean ΔE to A: unmixed {unmixed:.2}, plain mix {plain:.2}; border {:?}", det.unmixed_px, det.border);
    assert!(n > 100 && det.unmixed_px == n);
}

/// The fixture's ground replaced: before the grain match B's grain is the
/// fixture's ratio below A's; after it, every band, channel and brightness
/// bin the contract measures is within [0.8, 1.25]. One seed is one field.
#[test]
fn pair_grain_matches_every_band_to_a() {
    let fx = generate(&Spec { airlight: [0.0; 3], ..Spec::default() });
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let p = params(Area::Ground, false, true, false);
    let (work, _, _) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let mut out = work.clone();
    let (rep, det) = match_grain_in(&fx.pair, &mut out, &masks, &p, 11).unwrap();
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
    assert_eq!(differ_outside(&out, &fx.pair.a), 0);
    let mut again = work.clone();
    match_grain_in(&fx.pair, &mut again, &masks, &p, 11).unwrap();
    assert!(again.picture.px.iter().zip(&out.picture.px).all(|(x, y)| bits(*x) == bits(*y)), "one seed, one field");
    let mut other = work.clone();
    match_grain_in(&fx.pair, &mut other, &masks, &p, 12).unwrap();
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
    let (work, _, _) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let mut out = work.clone();
    let (_, det) = match_grain_in(&fx.pair, &mut out, &masks, &p, 11).unwrap();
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

/// The dehaze on `scene` by `removal`, the whole frame B's.
fn run_dehaze(scene: &(Frame, Frame, SoftMask, Vec<f32>), removal: Removal) -> (Work, HazeReport, super::dehaze::HazeDetail, Option<super::dehaze::HazeField>) {
    let (b, _, sky, _) = scene;
    let masks = Masks { w: b.w, h: b.h, sky: Some(sky.clone()), subject: None, region: None };
    let mut work = Work { picture: b.clone(), placed: SoftMask { w: b.w, h: b.h, v: vec![1.0; b.w * b.h] } };
    let ok = vec![true; b.w * b.h];
    let (rep, det, field) = dehaze_in(b, &ok, b, &mut work, &masks, &params(Area::All, false, false, true), removal);
    (work, rep, det, field)
}

/// ΔE of `out` to the clean picture over ground cells the floor did not
/// limit, below the horizon band: (median, p95, max, n).
fn de_unlimited(out: &Frame, clean: &Frame, det: &super::dehaze::HazeDetail, hz: usize) -> (f32, f32, f32, usize) {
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
    assert_eq!(det.outcome, super::dehaze::HazeOutcome::Removed);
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

/// Lane A's fixture puts bright blue sky above its horizon, not airlight:
/// the contract's airlight rule reads that sky. Measured and printed here
/// (the number goes in the lane report); the block runs and reports.
#[test]
fn pair_dehaze_on_the_lane_a_fixture_reports_what_it_read() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let p = params(Area::Ground, false, false, true);
    let (mut work, _, _) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let (rep, det, _) = dehaze_in(&aligned.b_on_a, &aligned.covered, &fx.pair.a, &mut work, &masks, &p, Removal::Subtract);
    let clean = aligned_truth(&SyntheticPair { pair: PairFrames { a: fx.pair.a.clone(), b: fx.b_clean.clone() }, ..fx.clone() }).b_on_a;
    let mut de: Vec<f32> = (0..work.placed.v.len()).filter(|&k| work.placed.v[k] >= 1.0).map(|k| de76(lab(work.picture.px[k]), lab(clean.px[k]))).collect();
    let mut de0: Vec<f32> = (0..work.placed.v.len()).filter(|&k| work.placed.v[k] >= 1.0).map(|k| de76(lab(aligned.b_on_a.px[k]), lab(clean.px[k]))).collect();
    println!("fixture airlight {:?}, read {:?}; outcome {:?}, plane {:?}", fx.truth.spec.airlight, rep.airlight, det.outcome, det.plane);
    println!("ΔE to B's clean radiance over placed ground: before median {:.2}, after median {:.2}", super::pixel::quantile(&mut de0, 0.5), super::pixel::quantile(&mut de, 0.5));
}

/// A light scene for the cross-validation: B a textured picture, A the same
/// picture under `gain(x, y)` per channel, each with its own grain.
fn light_scene(gain: &dyn Fn(usize, usize) -> [f32; 3]) -> (PairFrames, Work, Masks) {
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
    let pair = PairFrames { a: f(a), b: f(b.clone()) };
    let work = Work { picture: f(b), placed: SoftMask { w, h, v: vec![1.0; w * h] } };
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
    let (rep, det) = match_light_in(&pair, &mut work, &masks, &p, None).unwrap();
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
    let (rep, det) = match_light_in(&pair, &mut work, &masks, &p, None).unwrap();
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
    let (mut work, _, _) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let (_, det) = match_light_in(&fx.pair, &mut work, &masks, &p, None).unwrap();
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
        let (mut work, _, _) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
        let field = if dehaze { dehaze_in(&aligned.b_on_a, &aligned.covered, &fx.pair.a, &mut work, &masks, &p, Removal::Subtract).2 } else { None };
        if light {
            match_light_in(&fx.pair, &mut work, &masks, &p, field.as_ref()).unwrap();
        }
        if grain {
            match_grain_in(&fx.pair, &mut work, &masks, &p, super::grain::SEED).unwrap();
        }
        for px in work.picture.px.iter_mut() {
            *px = px.map(|v| v.clamp(0.0, 1.0));
        }
        work.picture.px
    };
    for (light, grain, dehaze) in [(false, false, false), (false, true, true), (true, false, true), (true, true, false), (true, true, true)] {
        let (work, rep, _) = composite_aligned(&fx.pair, aligned.clone(), align.clone(), check.clone(), &masks, &params(Area::Ground, light, grain, dehaze)).unwrap();
        assert_eq!((rep.light.is_some(), rep.grain.is_some(), rep.haze.is_some()), (light, grain, dehaze));
        let want = by_hand(light, grain, dehaze);
        assert!(work.picture.px.iter().zip(&want).all(|(x, y)| bits(*x) == bits(*y)), "light {light} grain {grain} dehaze {dehaze}");
    }
}

/// The chain on the fixture says what the fixture implies: the ground lines
/// up in outline only (no texture), part of it is seen from another
/// viewpoint (the parallax patch's share), and part lies outside B's frame
/// (the share the truth's coverage gives). A border tier `None` refuses.
/// Through the public path the chain stops at the alignment, which is lane
/// B's and still a stand-in here.
#[test]
fn pair_composite_caveats_follow_the_fixture() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let (align, check) = reports_truth(&fx, Tier::Outline);
    let (_, rep, det) = composite_aligned(&fx.pair, aligned.clone(), align.clone(), check.clone(), &masks, &params(Area::Ground, true, true, true)).unwrap();
    println!("caveats {:?}\nlight {:?}\ngrain {:?}\nhaze {:?}\nclipped {}", rep.caveats, rep.light, rep.grain, rep.haze, det.clipped_px);
    let parallax = ground_share(&fx, &fx.truth.parallax_a.v);
    let uncovered_truth = ground_share(&fx, &fx.truth.covered_a.iter().map(|&c| if c { 0.0 } else { 1.0 }).collect::<Vec<_>>());
    assert!(rep.caveats.contains(&Caveat::NoTexture { area: Area::Ground }));
    assert!(rep.caveats.contains(&Caveat::Viewpoint { area: Area::Ground, share: parallax }));
    let unc = rep.caveats.iter().find_map(|c| match c { Caveat::Uncovered { area: Area::Ground, share } => Some(*share), _ => None }).expect("an uncovered caveat");
    println!("uncovered: block {unc:.4}, truth {uncovered_truth:.4}");
    assert!(uncovered_truth > 0.005 && (unc - uncovered_truth).abs() < 0.01);
    assert!(!rep.caveats.iter().any(|c| matches!(c, Caveat::Light { .. })), "no light disagreement was reported");
    assert!(rep.replaced_share > 0.4 && rep.light.is_some() && rep.grain.is_some() && rep.haze.is_some());

    let (none, _) = reports_truth(&fx, Tier::None);
    assert_eq!(composite_aligned(&fx.pair, aligned.clone(), none, check.clone(), &masks, &params(Area::Ground, true, true, true)).unwrap_err(), Refusal::NoBorder { area: Area::Ground });
    let (pixel, _) = reports_truth(&fx, Tier::Pixel);
    let (_, rep, _) = composite_aligned(&fx.pair, aligned, pixel, check, &masks, &params(Area::Ground, false, false, false)).unwrap();
    assert!(!rep.caveats.contains(&Caveat::NoTexture { area: Area::Ground }));
    assert_eq!(composite(&fx.pair, &masks, &Params::default()).unwrap_err(), Refusal::not_built("align"));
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

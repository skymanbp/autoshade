//! The replace's border against scenes with a known answer: the region's
//! bytes, the soft edge's choice between unmixing and a plain mix, the fill
//! band under a taller silhouette of A; A's own lights in the light fit; and
//! what the standalone dehaze and light calls need.

use std::collections::HashMap;

use super::fixtures::{generate, Spec};
use super::light::match_light_in;
use super::pixel::{de76, gauss, lab, lin, lum121, Outside};
use super::replace::{replace_detail, replace_with, Unmix};
use super::tests_blocks::{aligned_truth, bits, differ_outside, masks_truth, outside_of, params, reports_truth};
use super::*;
use crate::render::linear_to_srgb;

/// The output is A's size, and every pixel outside the region — nothing of
/// B placed, not in the fill band — is A's bytes: counted for a cut area, a
/// box and the whole frame after replace, and after the whole chain.
#[test]
fn pair_replace_keeps_a_bytes_outside_the_region() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let r = Rect { left: 0.2, top: 0.5, right: 0.7, bottom: 0.9 };
    let masks = masks_truth(&fx, Some(r));
    for area in [Area::Ground, Area::Sky, Area::Box, Area::All] {
        let (work, rep, fill) = replace_detail(&fx.pair, &aligned, &masks, &params(area, false, false, false)).unwrap();
        let det = rep.detail.clone();
        assert_eq!((work.picture.w, work.picture.h, work.picture.px.len()), (480, 320, 480 * 320), "{area:?}");
        let n = differ_outside(&work, &fx.pair.a, &fill, &aligned.covered);
        let outside = (0..work.placed.v.len()).filter(|&k| work.placed.v[k] <= 0.0 && !(aligned.covered[k] && fill.contains_key(&k))).count();
        println!("{area:?}: replaced {:.3}, seam ΔE {:.2}, {det:?}; outside {outside} px, differing {n}", rep.replaced_share, rep.seam_de);
        assert_eq!((n, det.differ_outside), (0, 0), "{area:?}");
        assert!(outside > 0, "{area:?}: some of A stays");
    }
    let (align, check) = reports_truth(&fx, Tier::Outline);
    let p = params(Area::Ground, true, true, true);
    let fill = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap().2;
    let (work, _) = super::composite::composite_aligned(&fx.pair, aligned.clone(), align, check, &masks, &p).unwrap();
    assert_eq!(differ_outside(&work, &fx.pair.a, &fill, &aligned.covered), 0, "after the whole chain");
}

/// The soft edge written by `rule`: the mean ΔE of the selected soft pixels
/// to `reference(k, p, z_O)`, how many, and the replace's detail.
fn soft_de(pair: &PairFrames, aligned: &Aligned, masks: &Masks, rule: Unmix, select: &dyn Fn(usize) -> bool, reference: &dyn Fn(usize, f32, [f32; 3]) -> [f32; 3]) -> (f64, usize, ReplaceDetail) {
    soft_de_where(pair, aligned, masks, rule, select, reference, false)
}

/// [`soft_de`], over the soft pixels whose outside layer is A's own pixel
/// only when `a_layer_only` (not in the fill band).
fn soft_de_where(pair: &PairFrames, aligned: &Aligned, masks: &Masks, rule: Unmix, select: &dyn Fn(usize) -> bool, reference: &dyn Fn(usize, f32, [f32; 3]) -> [f32; 3], a_layer_only: bool) -> (f64, usize, ReplaceDetail) {
    let (work, rep_, fill) = replace_with(pair, aligned, masks, &params(Area::Ground, false, false, false), rule).unwrap();
    let det = rep_.detail.clone();
    let outside = Outside { a: &pair.a, fill };
    let (mut sum, mut n) = (0.0f64, 0);
    for k in 0..work.placed.v.len() {
        let p = work.placed.v[k];
        if p > 0.0 && p < 1.0 && select(k) && !(a_layer_only && outside.fill.contains_key(&k)) {
            sum += de76(lab(work.picture.px[k]), lab(reference(k, p, lin(outside.at(k))))) as f64;
            n += 1;
        }
    }
    (sum / n.max(1) as f64, n, det)
}

/// A pair on one frame (identity alignment): each pixel the mix, by its sky
/// share, of a sky and its inside (linear); A's sky blue, B's sky red, the
/// same inside in both, grain on each.
fn edge_pair(w: usize, h: usize, share: &dyn Fn(usize, usize) -> f32, inside: &dyn Fn(usize, usize) -> [f32; 3]) -> (PairFrames, Aligned, Masks) {
    let (mut a, mut b, mut sky) = (Vec::new(), Vec::new(), Vec::new());
    for y in 0..h {
        for x in 0..w {
            let k = (y * w + x) as u64;
            let (s, g) = (share(x, y), inside(x, y));
            let mixed = |top: [f32; 3], seed: u64| -> [f32; 3] { std::array::from_fn(|c| linear_to_srgb(s * top[c] + (1.0 - s) * g[c]) + 0.002 * gauss(seed + c as u64, k)) };
            a.push(mixed([0.20, 0.28, 0.55], 40));
            b.push(mixed([0.60, 0.05, 0.05], 50));
            sky.push(s);
        }
    }
    let f = |px| Frame { px, w, h, baked: None };
    let pair = PairFrames { a: f(a), b: f(b.clone()), optics: Default::default(), full_scale: [1.0; 2] };
    let aligned = Aligned { b_on_a: f(b), covered: vec![true; w * h], residual_px: vec![f32::NAN; w * h] };
    (pair, aligned, Masks { w, h, sky: Some(SoftMask { w, h, v: sky }), subject: None, region: None })
}

/// The composite the soft edge should make, given the block's own weight:
/// `(1 − p)·z_O + p·I` with B's true inside `I`.
fn ideal(inside: &dyn Fn(usize) -> [f32; 3]) -> impl Fn(usize, f32, [f32; 3]) -> [f32; 3] + '_ {
    move |k, p, zo| {
        let i = inside(k);
        std::array::from_fn(|c| linear_to_srgb((1.0 - p) * zo[c] + p * i[c]))
    }
}

/// A rock of one colour against the sky, over a 3 px soft edge: the
/// unmixing's premise holds, and the block's blend stays as good as the
/// unmixing, far better than a plain mix (which drags B's red sky in).
#[test]
fn pair_replace_unmixes_on_a_one_colour_ground() {
    let rock = [0.06, 0.04, 0.025];
    let skyline = |x: usize| 150.0 + 20.0 * (x as f32 * 0.02).sin();
    let (pair, aligned, masks) = edge_pair(480, 320, &|x, y| ((skyline(x) - y as f32) / 3.0 + 0.5).clamp(0.0, 1.0), &|_, _| rock);
    let truth = |_: usize| rock;
    let r = ideal(&truth);
    let all = |_: usize| true;
    let (blend, n, det) = soft_de(&pair, &aligned, &masks, Unmix::Choose, &all, &r);
    let (unmixed, ..) = soft_de(&pair, &aligned, &masks, Unmix::Unmixed, &all, &r);
    let (plain, ..) = soft_de(&pair, &aligned, &masks, Unmix::Plain, &all, &r);
    println!("one-colour ground, {n} soft px: ΔE to the ideal — choice {blend:.3}, unmixed {unmixed:.3}, plain {plain:.3}; unmixed share {:.3} ({} px ≥ ½); {:?}", det.unmixed_share, det.unmixed_px, det.border);
    assert!(n > 500);
    assert!(blend <= unmixed && blend < 0.25 * plain, "choice {blend}, unmixed {unmixed}, plain {plain}");
}

/// The fixture, its ground textured to the finest scale, B recoloured
/// to `(1 − s)·z + s·red` (`z` the pixel as the fixture made it, `s` the sky
/// share): the inside the soft edge should recover is `z`. Against the ideal
/// `(1 − p)·z_O + p·z` the block's choice is far better than the pure
/// unmixing; it is NOT as good as the plain mix here (measured 0.455 against
/// 0.290 ΔE, the unmixing 16.5) — the plain mix is nearly exact on this
/// fixture, whose 1 px edge leaves almost no truly mixed pixel. ΔE to A is
/// printed too; it is not the target, as every soft pixel is mixed over the
/// fill band's reflected sky.
#[test]
fn pair_replace_on_the_textured_fixture_is_far_better_than_unmixing() {
    let mut fx = generate(&Spec { airlight: [0.0; 3], noise_a: 0.004, noise_b: 0.004, ..Spec::default() });
    let mut aligned = aligned_truth(&fx);
    let inside: Vec<[f32; 3]> = aligned.b_on_a.px.iter().map(|&p| lin(p)).collect();
    for (k, px) in aligned.b_on_a.px.iter_mut().enumerate() {
        let s = fx.truth.sky_a.v[k];
        let red = [0.6, 0.05, 0.05];
        *px = std::array::from_fn(|c| linear_to_srgb(inside[k][c] * (1.0 - s) + s * red[c]));
    }
    fx.pair.b = aligned.b_on_a.clone();
    let masks = masks_truth(&fx, None);
    let a = fx.pair.a.clone();
    let to_a = |k: usize, _: f32, _: [f32; 3]| a.px[k];
    let truth = |k: usize| inside[k];
    let to_ideal = ideal(&truth);
    let all = |_: usize| true;
    let run = |rule, r: &dyn Fn(usize, f32, [f32; 3]) -> [f32; 3]| soft_de(&fx.pair, &aligned, &masks, rule, &all, r);
    let ((c_a, n, det), (u_a, ..), (p_a, ..)) = (run(Unmix::Choose, &to_a), run(Unmix::Unmixed, &to_a), run(Unmix::Plain, &to_a));
    let ((choice, ..), (unmixed, ..), (plain, ..)) = (run(Unmix::Choose, &to_ideal), run(Unmix::Unmixed, &to_ideal), run(Unmix::Plain, &to_ideal));
    println!("textured fixture, {n} soft px: ΔE to the ideal — choice {choice:.3}, unmixed {unmixed:.3}, plain {plain:.3}; ΔE to A — choice {c_a:.3}, unmixed {u_a:.3}, plain {p_a:.3}; unmixed share {:.3} ({} px ≥ ½); {:?}", det.unmixed_share, det.unmixed_px, det.border);
    assert!(n > 100);
    assert!(choice < unmixed, "choice {choice}, plain {plain}, unmixed {unmixed}");
}

/// One frame with both: a rock of one colour against the sky on the left
/// (3 px soft edge), a ground textured to 1 px against the sky on the right
/// (1 px edge). Each part gets an edge at least as good as the better of
/// the two estimators there.
#[test]
fn pair_replace_gives_each_part_of_the_edge_the_better_estimate() {
    let (w, h) = (640, 320);
    let rock = [0.06, 0.04, 0.025];
    let tex = |x: usize, y: usize| {
        let v = super::pixel::unit(77, (x * 7919 + y) as u64) as f32;
        [0.03 + 0.12 * v, 0.025 + 0.10 * v, 0.02 + 0.06 * v]
    };
    let left = |x: usize| x < w / 2;
    let share = |x: usize, y: usize| {
        if left(x) { ((120.0 + 10.0 * (x as f32 * 0.03).sin() - y as f32) / 3.0 + 0.5).clamp(0.0, 1.0) } else { (160.0 + 10.0 * (x as f32 * 0.03).sin() - y as f32 + 0.5).clamp(0.0, 1.0) }
    };
    let inside = |x: usize, y: usize| if left(x) { rock } else { tex(x, y) };
    let (pair, aligned, masks) = edge_pair(w, h, &share, &inside);
    let truth = |k: usize| inside(k % w, k / w);
    let r = ideal(&truth);
    let part = |l: bool| move |k: usize| if l { k % w < w / 2 - 20 } else { k % w > w / 2 + 20 };
    for (name, sel) in [("uniform rock", part(true)), ("textured ground", part(false))] {
        let (blend, n, det) = soft_de(&pair, &aligned, &masks, Unmix::Choose, &sel, &r);
        let (unmixed, ..) = soft_de(&pair, &aligned, &masks, Unmix::Unmixed, &sel, &r);
        let (plain, ..) = soft_de(&pair, &aligned, &masks, Unmix::Plain, &sel, &r);
        let better = unmixed.min(plain);
        println!("{name}, {n} soft px: ΔE to the ideal — choice {blend:.3}, unmixed {unmixed:.3}, plain {plain:.3}; whole edge unmixed share {:.3}", det.unmixed_share);
        assert!(n > 200, "{name}: {n}");
        assert!(blend <= better, "{name}: choice {blend}, unmixed {unmixed}, plain {plain}");
    }
}

/// A's silhouette is taller than B's by 8 px (A's ground reaches higher) on
/// a butte standing 60 px over a flat horizon: between the two, B shows its
/// sky and A its ground. The fill band puts A's own sky there, reflected
/// from above the safe margin, so no rim of A's ground shows; below B's
/// silhouette the picture is B's ground. (On the flat horizon itself the
/// far-plain rule holds B to A's step, B's own lying 8 px off, beyond its
/// reach; the butte's outline is no far plain.)
#[test]
fn pair_replace_fills_under_a_taller_silhouette_of_a() {
    let (w, h) = (480, 320);
    let (sky_a, ground_a) = ([0.20f32, 0.28, 0.55], [0.08f32, 0.05, 0.03]);
    let (sky_b, ground_b) = ([0.50f32, 0.10, 0.10], [0.03f32, 0.07, 0.03]);
    let butte = |x: usize| (160..320).contains(&x);
    let line = |x: usize| if butte(x) { 90.0 } else { 150.0 } + 6.0 * (x as f32 * 0.02).sin();
    let share = |x: usize, y: usize, off: f32| ((line(x) + off - y as f32) / 2.0 + 0.5).clamp(0.0, 1.0);
    let frame = |top: [f32; 3], low: [f32; 3], off: f32, seed: u64| -> Vec<[f32; 3]> {
        (0..w * h)
            .map(|k| {
                let s = share(k % w, k / w, off);
                std::array::from_fn(|c| linear_to_srgb(s * top[c] + (1.0 - s) * low[c]) + 0.002 * gauss(seed + c as u64, k as u64))
            })
            .collect()
    };
    let f = |px| Frame { px, w, h, baked: None };
    let (a, b) = (f(frame(sky_a, ground_a, 0.0, 60)), f(frame(sky_b, ground_b, 8.0, 70)));
    let masks = Masks { w, h, sky: Some(SoftMask { w, h, v: (0..w * h).map(|k| share(k % w, k / w, 0.0)).collect() }), subject: None, region: None };
    let aligned = Aligned { b_on_a: b.clone(), covered: vec![true; w * h], residual_px: vec![f32::NAN; w * h] };
    let pair = PairFrames { a, b, optics: Default::default(), full_scale: [1.0; 2] };
    let (work, rep_, fill) = replace_detail(&pair, &aligned, &masks, &params(Area::Ground, false, false, false)).unwrap();
    let det = rep_.detail.clone();
    println!("{det:?}");
    let between: Vec<usize> = (0..w * h).filter(|&k| (k % w) > 190 && (k % w) < 290 && (k / w) as f32 >= line(k % w) + 2.0 && (k / w) as f32 <= line(k % w) + 6.0).collect();
    let mean_de = |ks: &[usize], to: [f32; 3]| ks.iter().map(|&k| de76(lab(work.picture.px[k]), lab(to.map(linear_to_srgb))) as f64).sum::<f64>() / ks.len() as f64;
    let (to_sky, to_ground) = (mean_de(&between, sky_a), mean_de(&between, ground_a));
    let below: Vec<usize> = (0..w * h).filter(|&k| (k / w) as f32 >= line(k % w) + 14.0).collect();
    println!("between the silhouettes, {} px: ΔE to A's sky {to_sky:.2}, to A's ground {to_ground:.2}; below: ΔE to B's ground {:.2}", between.len(), mean_de(&below, ground_b));
    assert!(det.fill_px > 0 && det.silhouette_moved_px > 6 * 160, "{det:?}");
    assert!(to_sky < 3.0 && to_ground > 20.0, "A's sky, not its ground, between the silhouettes");
    assert!(mean_de(&below, ground_b) < 2.0);
    assert_eq!(differ_outside(&work, &pair.a, &fill, &aligned.covered), 0);
}

/// A dark night ground under a smooth light, with the night's own lit
/// patches (a continuum B lacks) and thirty town lights much brighter still:
/// the lights are found and left out of the fit, the gain around the town
/// follows the true light (with the lights left in, it does not), and each
/// light is put back over B.
#[test]
fn pair_light_leaves_out_as_own_lights() {
    let (w, h) = (1536, 1024);
    let gain = |x: usize, y: usize| (0.5 * (std::f32::consts::TAU * x as f32 / 1536.0).sin() * (std::f32::consts::PI * y as f32 / 1024.0).cos()).exp();
    let tex = |x: usize, y: usize| {
        let v = super::pixel::unit(3, ((x / 5) * 10_007 + y / 5) as u64) as f32;
        [0.010 + 0.010 * v, 0.009 + 0.009 * v, 0.007 + 0.007 * v]
    };
    let mut extra: HashMap<usize, f32> = HashMap::new();
    let mut disc = |cx: usize, cy: usize, r: usize, v: f32| {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2)) <= r * r {
                    extra.insert(y * w + x, v);
                }
            }
        }
    };
    for i in 0..300u64 {
        let (cx, cy) = (40 + (super::pixel::unit(5, i) * 1450.0) as usize, 40 + (super::pixel::unit(6, i) * 940.0) as usize);
        disc(cx, cy, 3, 0.04 + 0.04 * super::pixel::unit(7, i) as f32);
    }
    // Thirty lights 25 px apart, 4 px in radius (wider than a hot pixel's
    // 5 × 5 median): each stays one compact component, and they are under a
    // tenth of the candidates, as the outlier rule expects.
    let town: Vec<(usize, usize)> = (0..30).map(|i| (650 + 25 * (i % 6), 450 + 25 * (i / 6))).collect();
    for &(cx, cy) in &town {
        disc(cx, cy, 4, 0.3);
    }
    let (mut a, mut b) = (Vec::with_capacity(w * h), Vec::with_capacity(w * h));
    for y in 0..h {
        for x in 0..w {
            let k = y * w + x;
            let (j, g, e) = (tex(x, y), gain(x, y), extra.get(&k).copied().unwrap_or(0.0));
            a.push(std::array::from_fn(|c| linear_to_srgb(j[c] * g + e) + 0.004 * gauss(20 + c as u64, k as u64)));
            b.push(std::array::from_fn(|c| linear_to_srgb(j[c]) + 0.002 * gauss(30 + c as u64, k as u64)));
        }
    }
    let f = |px| Frame { px, w, h, baked: None };
    let pair = PairFrames { a: f(a), b: f(b.clone()), optics: Default::default(), full_scale: [1.0; 2] };
    let masks = Masks { w, h, ..Masks::default() };
    let p = params(Area::All, true, false, false);
    // The applied gain around the town (a 280 × 220 px window, the lights'
    // discs and the lit patches left out) against the true light.
    let town_err = |work: &Work| {
        let (mut err, mut n) = (0.0f64, 0);
        for y in 420..580 {
            for x in 560..880 {
                let k = y * w + x;
                if extra.contains_key(&k) || town.iter().any(|&(cx, cy)| x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2) <= 400) {
                    continue;
                }
                let applied = lum121(lin(work.picture.px[k])) / lum121(lin(pair.b.px[k]));
                err += (applied / gain(x, y)).ln().abs() as f64;
                n += 1;
            }
        }
        err / n as f64
    };
    let run = |mask: bool| {
        let mut work = Work { picture: f(b.clone()), placed: SoftMask { w, h, v: vec![1.0; w * h] }, content_edge: Vec::new() };
        let det = match_light_in(&pair, &outside_of(&pair, &masks, &p), &mut work, &masks, &p, None, mask).unwrap().detail;
        (town_err(&work), det, work)
    };
    let (on, det_on, work_on) = run(true);
    let (off, det_off, _) = run(false);
    // Each light is put back over B, as the block restores them: at its
    // centre the picture carries A's light (within 20 %).
    for &(cx, cy) in &town {
        let k = cy * w + cx;
        let (got, want) = (lum121(lin(work_on.picture.px[k])), lum121(lin(pair.a.px[k])));
        assert!((got / want - 1.0).abs() <= 0.2, "light at ({cx}, {cy}): {got} against A's {want}");
    }
    println!("lights found {} ({} px masked), scale {:?}; mean |log(gain / truth)| around the town: masked {on:.4}, left in {off:.4} (scale {:?})", det_on.lights, det_on.light_px, det_on.scale_px, det_off.scale_px);
    assert_eq!(det_on.lights, 30);
    assert!(on < 0.5 * off, "masked {on} against left in {off}");
}

/// The standalone dehaze needs A's sky mask and B as a whole on A's frame:
/// without the mask it refuses for the segmenter, with it it aligns B itself
/// and runs. The standalone light match, asked for dehazed work, aligns B
/// itself too, for the haze that was removed.
#[test]
fn pair_standalone_dehaze_and_light_say_what_they_need() {
    let fx = generate(&Spec::default());
    let aligned = aligned_truth(&fx);
    let masks = masks_truth(&fx, None);
    let p = params(Area::Ground, true, false, true);
    let (work, ..) = replace_detail(&fx.pair, &aligned, &masks, &p).unwrap();
    let no_sky = Masks { sky: None, ..masks.clone() };
    assert_eq!(dehaze(&fx.pair, &work, &no_sky, &params(Area::All, false, false, true)).unwrap_err(), Refusal::NoSegmenter { area: Area::Sky });
    let (_, haze) = dehaze(&fx.pair, &work, &masks, &p).expect("the standalone dehaze aligns B itself");
    assert!(haze.removed.is_finite());
    let (_, light) = match_light(&fx.pair, &work, &masks, &p).expect("the standalone light match aligns B itself");
    assert!(light.gain.iter().all(|g| g.is_finite()));
    let undehazed = params(Area::Ground, true, false, false);
    let (out, rep) = match_light(&fx.pair, &work, &masks, &undehazed).unwrap();
    assert!(rep.gain.iter().all(|g| g.is_finite()));
    assert!(out.picture.px.iter().zip(&work.picture.px).any(|(x, y)| bits(*x) != bits(*y)));
}


/// A hazy far horizon in B: sky 0.23 to ground 0.19 (linear) over a ramp of
/// 30 rows, pixel noise 0.01 — a fifth of the contrast, as measured on a
/// 60 MP development pair. B's silhouette is one contour: no pixel of the
/// sky side cut off from the sky, the contour's row moving by at most 2 px
/// from one column to the next in the median, and the soft band no deeper
/// than its two half-widths and a few rows. Catches: the silhouette read
/// pixel by pixel from the unblurred luminance, whose contour wandered over
/// 30 rows and whose soft band followed every wander (a speckled fringe
/// along the whole far skyline).
#[test]
fn pair_b_silhouette_on_a_hazy_horizon_is_one_contour() {
    let (w, h) = (960usize, 240usize);
    let lum = |v: f32| [v; 3].map(|x| super::pixel::enc([x; 3])[0]);
    let b_px: Vec<[f32; 3]> = (0..w * h)
        .map(|k| {
            let y = (k / w) as f32;
            let t = ((y - 85.0) / 30.0).clamp(0.0, 1.0);
            let v = 0.23 - 0.04 * t + 0.01 * gauss(41, k as u64);
            lum(v.max(0.001))
        })
        .collect();
    let b = Frame { px: b_px, w, h, baked: None };
    let hard: Vec<bool> = (0..w * h).map(|k| k / w >= 100).collect();
    let covered = vec![true; w * h];
    let half = 6.0;
    let wt = super::edge::cut_weight(&b, &covered, &hard, half, None);
    // The sky side (false) reaches the top through itself everywhere.
    let mut reached = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).filter(|&k| !wt.sil[k]).collect();
    for &k in &stack {
        reached[k] = true;
    }
    while let Some(k) = stack.pop() {
        let (x, y) = (k % w, k / w);
        for q in [(x > 0).then(|| k - 1), (x + 1 < w).then(|| k + 1), (y > 0).then(|| k - w), (y + 1 < h).then(|| k + w)].into_iter().flatten() {
            if !reached[q] && !wt.sil[q] {
                reached[q] = true;
                stack.push(q);
            }
        }
    }
    assert!((0..w * h).all(|k| wt.sil[k] || reached[k]), "a piece of sky cut off inside the ground");
    let first: Vec<i64> = (20..w - 20).map(|x| (0..h).find(|&y| wt.sil[y * w + x]).unwrap_or(h) as i64).collect();
    let mut steps: Vec<i64> = first.windows(2).map(|p| (p[1] - p[0]).abs()).collect();
    steps.sort_unstable();
    let soft: Vec<usize> = (20..w - 20).map(|x| (0..h).filter(|&y| wt.p[y * w + x] > 0.0 && wt.p[y * w + x] < 1.0).count()).collect();
    let mut s2 = soft.clone();
    s2.sort_unstable();
    println!("contour step median {} p90 {}; soft rows per column median {}", steps[steps.len() / 2], steps[steps.len() * 9 / 10], s2[s2.len() / 2]);
    assert!(steps[steps.len() / 2] <= 2, "the contour wanders: {}", steps[steps.len() / 2]);
    assert!(s2[s2.len() / 2] <= 2 * half as usize + 4, "the soft band is {} rows deep", s2[s2.len() / 2]);
}

/// Two sharp buttes (sky 0.5 over rock 0.05, linear) standing over a broad
/// hazy horizon (0.23 to 0.19 over 30 rows) that is longer than their two
/// outlines together: the edge width is the buttes', the sharp edges, not
/// the haze's ramp. Catches: the width taken over every profile, which the
/// far horizon widened on a 60 MP development pair (p90 11 px, against 8 px
/// on the buttes' outlines alone).
#[test]
fn pair_the_edge_width_is_read_on_the_sharp_edges() {
    let (w, h) = (960usize, 320usize);
    let butte = |x: usize| (150..230).contains(&x) || (600..680).contains(&x);
    let top = |x: usize| if butte(x) { 130 } else { 200 };
    let px: Vec<[f32; 3]> = (0..w * h)
        .map(|k| {
            let (x, y) = (k % w, k / w);
            let v = if butte(x) {
                if y < top(x) { 0.5 } else { 0.05 }
            } else {
                let t = ((y as f32 - 185.0) / 30.0).clamp(0.0, 1.0);
                if y < 185 { 0.5 - 0.27 * (y as f32 / 185.0) } else { 0.23 - 0.04 * t }
            };
            [v + 0.003 * gauss(43, k as u64); 3].map(|z| super::pixel::enc([z.max(0.001); 3])[0])
        })
        .collect();
    let f = Frame { px, w, h, baked: None };
    let hard: Vec<bool> = (0..w * h).map(|k| k / w >= top(k % w)).collect();
    let mut widths = super::edge::edge_widths(&f, &vec![true; w * h], &hard);
    let med = super::pixel::quantile(&mut widths, 0.5);
    let p90 = super::pixel::quantile(&mut widths, 0.9);
    println!("{} widths, median {med:.2}, p90 {p90:.2}", widths.len());
    assert!(med <= 3.0 && p90 <= 5.0, "the width of the sharp edges: median {med}, p90 {p90}");
}

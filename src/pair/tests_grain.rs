//! The grain match measures A where A's own light says its region is, off
//! its rim, and leaves A's own lights out: a guide drawn too high and a town
//! of lights leave its target as it is.

use std::collections::HashMap;

use super::grain::match_grain_in;
use super::pixel::{gauss, Outside};
use super::replace::replace_detail;
use super::tests_blocks::{aligned_truth, masks_truth, params};
use super::*;
use super::fixtures::{generate, Spec};
use crate::render::linear_to_srgb;

/// The largest relative difference of two target tables' measured amplitudes
/// over channels, bands and bins, for bands `bands`.
fn worst(a: &[Table], b: &[Table], bands: std::ops::Range<usize>) -> f32 {
    let mut worst = 0.0f32;
    for c in 0..3 {
        for k in bands.clone() {
            for (x, y) in a[c].amp[k].iter().zip(&b[c].amp[k]) {
                if let (Some(x), Some(y)) = (x, y) {
                    worst = worst.max((x / y - 1.0).abs());
                }
            }
        }
    }
    worst
}

/// A bright orange sky over a dark ground; the guide (the segmenter's sky)
/// drawn with the ground grown 16 px up into the sky. A's target — the
/// grain of A's ground per brightness bin — is the same as with an exact
/// guide, within 10 % in the 4–8 and 8–16 px bands. Catches: the target
/// read from the guide itself, whose brightest bins then hold tiles that
/// straddle the skyline (on a 60 MP development pair the top bin read 3× its
/// first, against 1.5× with the region read from A's light).
#[test]
fn pair_grain_target_does_not_follow_a_guide_drawn_too_high() {
    let fx = generate(&Spec { airlight: [0.0; 3], horizon: [0.6, 0.35, 0.12], ..Spec::default() });
    let (w, h) = (fx.pair.a.w, fx.pair.a.h);
    let aligned = aligned_truth(&fx);
    let exact = masks_truth(&fx, None);
    let p = params(Area::Ground, false, true, false);
    let (work, _, fill) = replace_detail(&fx.pair, &aligned, &exact, &p).unwrap();
    let ground: Vec<bool> = fx.truth.sky_a.v.iter().map(|&s| s < 0.5).collect();
    let to_ground = super::align::img::distance(&ground, w, h);
    let high = Masks { sky: Some(SoftMask { w, h, v: (0..w * h).map(|k| if to_ground[k] <= 16.0 { 0.0 } else { 1.0 }).collect() }), ..exact.clone() };
    let target = |m: &Masks| {
        let mut out = work.clone();
        match_grain_in(&fx.pair, &Outside { a: &fx.pair.a, fill: fill.clone() }, &mut out, m, &p, 11).unwrap().detail.target
    };
    let (t_exact, t_high) = (target(&exact), target(&high));
    let d = worst(&t_high, &t_exact, 3..5);
    println!("target, guide 16 px high against exact: worst relative difference {d:.3}; R band 8-16 exact {:?}, high {:?}", t_exact[0].amp[4], t_high[0].amp[4]);
    assert!(d <= 0.10, "the target follows the guide: {d}");
}

/// A night ground with lit patches and a town of thirty lights in A (none in
/// B): A's target in every band is the target of the same scene without the
/// town, within 5 %, and its tiles are fewer — the discs around the lights
/// are left out. Catches: the lights' tiles read as A's grain.
#[test]
fn pair_grain_target_leaves_out_a_lights() {
    let (w, h) = (1536, 1024);
    let tex = |x: usize, y: usize| {
        let v = super::pixel::unit(3, ((x / 5) * 10_007 + y / 5) as u64) as f32;
        [0.010 + 0.010 * v, 0.009 + 0.009 * v, 0.007 + 0.007 * v]
    };
    let disc = |extra: &mut HashMap<usize, f32>, cx: usize, cy: usize, r: usize, v: f32| {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2)) <= r * r {
                    extra.insert(y * w + x, v);
                }
            }
        }
    };
    let mut patches = HashMap::new();
    for i in 0..300u64 {
        let (cx, cy) = (40 + (super::pixel::unit(5, i) * 1450.0) as usize, 40 + (super::pixel::unit(6, i) * 940.0) as usize);
        disc(&mut patches, cx, cy, 3, 0.04 + 0.04 * super::pixel::unit(7, i) as f32);
    }
    let mut lit = patches.clone();
    for i in 0..30 {
        disc(&mut lit, 650 + 25 * (i % 6), 450 + 25 * (i / 6), 4, 0.3);
    }
    let frame = |extra: &HashMap<usize, f32>, noise: f32, stream: u64| -> Frame {
        let px = (0..w * h).map(|k| {
            let (j, e) = (tex(k % w, k / w), extra.get(&k).copied().unwrap_or(0.0));
            std::array::from_fn(|c| linear_to_srgb(j[c] + e) + noise * gauss(stream + c as u64, k as u64))
        }).collect();
        Frame { px, w, h, baked: None }
    };
    let b = frame(&HashMap::new(), 0.002, 30);
    let masks = Masks { w, h, ..Masks::default() };
    let p = params(Area::All, false, true, false);
    let target = |a: Frame| {
        let pair = PairFrames { a, b: b.clone(), optics: Default::default(), full_scale: [1.0; 2] };
        let mut work = Work { picture: b.clone(), placed: SoftMask { w, h, v: vec![1.0; w * h] }, content_edge: Vec::new() };
        match_grain_in(&pair, &Outside { a: &pair.a, fill: Default::default() }, &mut work, &masks, &p, 11).unwrap().detail.target
    };
    let (with, without) = (target(frame(&lit, 0.004, 20)), target(frame(&patches, 0.004, 20)));
    let tiles = |t: &[Table]| t[1].n.iter().sum::<usize>();
    let d = worst(&with, &without, 0..5);
    println!("target with the town against without: worst relative difference {d:.3}; tiles {} against {}", tiles(&with), tiles(&without));
    assert!(d <= 0.05, "the lights reach the target: {d}");
    assert!(tiles(&with) < tiles(&without), "the discs around the lights are left out");
}

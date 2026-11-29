//! Fill photos in the whole chain: a second photo of B's moment that covers
//! where B does not, a photo block 1 refuses, and the soft edge where the
//! layer ends.

use super::fixtures::{generate, Spec, SyntheticPair};
use super::pixel::{enc, lin};
use super::*;

fn masks(fx: &SyntheticPair) -> Masks {
    let a = &fx.pair.a;
    Masks { w: a.w, h: a.h, sky: Some(fx.truth.sky_a.clone()), subject: None, region: None }
}

/// B narrower than A's view of it (470 px where 528 would reach across A):
/// A's left 15 px and right 37 px are not in B. (Block 1 aligns this; a B
/// moved 30 px or more aside, for the same uncovered share, leaves too
/// little of the fixture's skyline in common and is refused as ambiguous.)
fn narrow_b() -> Spec {
    Spec { size_b: (470, 360), ..Spec::default() }
}

fn params() -> Params {
    Params { areas: vec![Area::Ground], area: Area::Ground, light: false, grain: false, dehaze: false, ..Params::default() }
}

/// B narrower than A, so that it leaves A's sides uncovered, and a fill
/// photo of the same scene, wider and moved left so that it reaches A's
/// right edge (and 1.25× brighter): the fill covers what B misses there,
/// the gain field reads its brightness back (within 5 %), the two line up
/// after the shift field to within 1 px in the median, the ground B missed
/// shrinks to what neither reaches, and the layer weighs the fill only
/// where B ends. A photo of noise next to it is
/// left out with block 1's refusal and the composite goes on. Catches: a
/// fill pasted without its gain (a step in brightness), a fill that
/// overrides B where B reaches, a refused fill that stops the composite.
#[test]
fn pair_a_fill_photo_covers_where_b_does_not_and_a_bad_one_is_left_out() {
    let base = narrow_b();
    let fx = generate(&base);
    let c_spec = Spec { size_b: (500, 360), transform: super::fixtures::Similarity { shift: [-12.0, -8.0], ..base.transform }, ..base.clone() };
    let mut c = generate(&c_spec).pair.b;
    for p in c.px.iter_mut() {
        let z = lin(*p);
        *p = enc(z.map(|v| v * 1.25));
    }
    let noise = Frame { px: (0..c.w * c.h).map(|k| [((k * 7919) % 101) as f32 / 101.0; 3]).collect(), w: c.w, h: c.h, baked: None };
    let fill = |frame: Frame| FillFrame { frame, optics: Optics::default(), full_scale: 1.0 };
    let m = masks(&fx);
    let (work_alone, alone, _) = composite(fx.pair.clone(), Vec::new(), &m, &params()).expect("B alone");
    let (work, rep, _) = composite(fx.pair.clone(), vec![fill(noise), fill(c)], &m, &params()).expect("with the fill photos");
    eprintln!("alone uncovered {:.3}; with fills {:.3}; fills {:?}; refused {:?}", alone.replace.detail.uncovered, rep.replace.detail.uncovered, rep.fills, rep.fills_refused);
    assert_eq!(rep.fills_refused.len(), 1, "the noise photo is left out");
    assert_eq!(rep.fills_refused[0].photo, 0);
    let f = rep.fills.first().expect("the fill photo is used");
    assert_eq!((f.photo, f.side), (1, "right"));
    assert!(f.gain_median.iter().all(|g| (g * 1.25 - 1.0).abs() < 0.05), "gain {:?}", f.gain_median);
    assert!(f.shift_after.n > 0 && f.shift_after.median <= 1.0, "{:?}", f.shift_after);
    assert!(f.shift_after.median <= f.shift_before.median, "the refinement never leaves them farther apart: {f:?}");
    assert!(alone.replace.detail.uncovered > 0.05 && rep.replace.detail.uncovered < alone.replace.detail.uncovered * 0.5, "{} -> {}", alone.replace.detail.uncovered, rep.replace.detail.uncovered);
    assert!(f.supplied > 0.0 && f.supplied < f.newly_covered + 0.05, "{f:?}");
    // In the middle, far from B's coverage edges, the layer is B's alone:
    // where B is placed whole in both runs the picture is the same. (Where
    // its soft edge lies may move: the soft half-width is a statistic over
    // the area's whole border, which the fill photo lengthens.)
    let (w, h) = (fx.pair.a.w, fx.pair.a.h);
    println!("soft edge alone {:?}, with the fill {:?}", alone.replace.detail.border, rep.replace.detail.border);
    let ground_mid = (0..w * h).filter(|&k| (w / 4..w / 2).contains(&(k % w)) && fx.truth.sky_a.v[k] == 0.0).count();
    let far: Vec<usize> = (0..w * h).filter(|&k| (w / 4..w / 2).contains(&(k % w)) && fx.truth.sky_a.v[k] == 0.0 && work.placed.v[k] >= 1.0 && work_alone.placed.v[k] >= 1.0).collect();
    assert!(far.len() * 10 >= ground_mid * 9, "{} of {ground_mid} middle ground pixels placed whole in both", far.len());
    assert!(far.iter().all(|&k| work.picture.px[k] == work_alone.picture.px[k]), "the fill does not touch B where B reaches");
}

/// Where B ends inside the area and no photo fills it, the placement ramps
/// from 0 at the coverage edge to 1 over the area's border width
/// (`p90 + 1` of its measured edge) inside B, as at any other border: no
/// pixel next to an uncovered one is placed whole, and none past the width
/// is placed in part on account of the edge. Catches: a ruler-straight step
/// where B's frame ends.
#[test]
fn pair_where_b_ends_the_placement_ramps_like_any_border() {
    let base = narrow_b();
    let fx = generate(&base);
    let (work, rep, _) = composite(fx.pair.clone(), Vec::new(), &masks(&fx), &params()).expect("B alone");
    let width = match rep.replace.detail.border {
        Border::Measured { half_width, .. } | Border::Fallback { half_width, .. } => 2.0 * half_width,
        other => panic!("a cut area's border: {other:?}"),
    };
    let (w, h) = (fx.pair.a.w, fx.pair.a.h);
    let cov = &fx.truth.covered_a;
    let ground = |k: usize| fx.truth.sky_a.v[k] == 0.0;
    // Ground pixels B covers, by their distance to the nearest pixel it does not.
    let dist = super::align::img::distance(&cov.iter().map(|c| !c).collect::<Vec<_>>(), w, h);
    let edge: Vec<usize> = (0..w * h).filter(|&k| cov[k] && ground(k) && dist[k] <= 1.0).collect();
    let deep: Vec<usize> = (0..w * h).filter(|&k| cov[k] && ground(k) && dist[k] > width + 2.0 && dist[k] < width + 6.0).collect();
    let p = &work.placed.v;
    eprintln!("width {width}; edge {} px, mean p {:.3}; deep {} px", edge.len(), edge.iter().map(|&k| p[k]).sum::<f32>() / edge.len().max(1) as f32, deep.len());
    assert!(!edge.is_empty() && !deep.is_empty());
    assert!(edge.iter().all(|&k| p[k] < 0.5), "next to the edge B is mixed in, not placed whole");
    let whole = deep.iter().filter(|&&k| p[k] >= 1.0).count();
    assert!(whole * 10 >= deep.len() * 9, "past the ramp B is placed whole: {whole} of {}", deep.len());
    // The seam is measured where B ends inside the ground, not across the
    // skyline: the ground's content edge is left out of it.
    assert!(rep.replace.seam_de.is_finite(), "a coverage edge to measure");
    assert!(!work.content_edge.is_empty() && edge.iter().filter(|&&k| work.content_edge[k]).count() * 2 < edge.len(), "B's coverage edge is mostly away from the skyline");
}


/// The fill photo's refinement reads it bicubically, as the script does: on
/// white noise a read half-way between pixels in both directions keeps 0.41
/// of the noise's variance (Catmull-Rom), against 0.25 for a bilinear read,
/// and a read on the pixels keeps it whole. Catches: the bilinear read whose
/// stronger beat puts a grid into the noise the dehaze's floor reads.
#[test]
fn pair_the_fill_refinement_reads_bicubically() {
    let (w, h) = (96, 96);
    let px: Vec<[f32; 3]> = (0..w * h).map(|k| enc([0.3 + 0.05 * super::pixel::gauss(5, k as u64); 3])).collect();
    let var = |off: f32| {
        let v: Vec<f32> = (8..88).flat_map(|y| (8..88).map(move |x| (x, y))).map(|(x, y)| lin(super::fill::resample_cubic(&px, w, h, x as f32 + off, y as f32 + off))[1]).collect();
        let m = v.iter().sum::<f32>() / v.len() as f32;
        v.iter().map(|a| (a - m).powi(2)).sum::<f32>() / v.len() as f32
    };
    let ratio = var(0.5) / var(0.0);
    assert!((0.35..=0.48).contains(&ratio), "variance kept half-way: {ratio}");
}

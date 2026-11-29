//! The dehaze against a known answer: the ground plane's fit on a pair hazed
//! by a known plane, the colour line of a face shaded but not hazed, and
//! the cells of A's sky that B's ground is placed over, and the
//! half-resolution pixels the noise floor reads.

use super::dehaze::{colour_line, estimate, half_means};
use super::fixtures::{generate, Similarity, Spec};
use super::*;

/// A face of one albedo under shading only — each cell the albedo times its
/// own light, no haze — gives no clear colour-line minimum: its colours lie
/// on one line through the origin already. The same face with a haze of
/// 0.3 of the airlight added gives a clear minimum at 0.3. Catches: a face's
/// shading read as haze (the round-3 fault: 0.545 of the airlight taken off
/// a face the prototype leaves at 0, crevice contrast 4.5×).
#[test]
fn pair_colour_line_finds_haze_only_where_there_is_some() {
    let albedo = [0.30f32, 0.12, 0.06];
    let air = [0.21f32, 0.20, 0.23];
    let shading: Vec<f32> = (0..60).map(|i| 0.25 + 0.75 * ((i * 37) % 60) as f32 / 60.0).collect();
    let shaded: Vec<[f32; 3]> = shading.iter().map(|s| albedo.map(|a| a * s)).collect();
    let airs = vec![air; shaded.len()];
    let (clear, h_min, r0, rmin) = colour_line(&shaded, &airs, 0.8);
    eprintln!("shaded: clear {clear}, min at {h_min} ({rmin:e} against {r0:e} at 0)");
    assert!(!clear && h_min < 0.01, "shading alone is no haze: min at {h_min}");
    let hazed: Vec<[f32; 3]> = shaded.iter().map(|c| std::array::from_fn(|i| c[i] * 0.7 + air[i] * 0.3)).collect();
    let (clear, h_min, ..) = colour_line(&hazed, &airs, 0.8);
    assert!(clear && (h_min - 0.3).abs() <= 0.01, "a haze of 0.3: clear {clear}, min at {h_min}");
}

/// B hazed by a known ground plane (`t = exp(−c / (y − y0))`, the fixture's)
/// and seen in A's own frame (no move between them), at three times the
/// fixture's size so a row of cells holds enough ground, and with half the
/// light lost at the horizon (`t_top` 0.5) so the plane bends within the
/// rows it is fitted on: under the default 0.85 the haze runs from 0.12 to
/// 0.05 over them, nearly a straight line, and the fixture's texture (rms
/// 0.007 per row) fits `c`, `y0` and `δ` as well at `y0` = 0 as at the true
/// plane. The fit lands on the true `c` (within 15 %) and `y0` (within
/// 12 px), whether the sky's
/// guide is the true sky or one whose ground reaches 30 px up into the sky
/// (as the segmenter's mask comes on the night pair, its horizon 15–35 px
/// high). Catches: a horizon taken from
/// the guide, whose row profile then starts in the hazy horizon and drives
/// the plane to the end of its range.
#[test]
fn pair_the_ground_plane_fit_lands_on_the_true_plane() {
    let spec = Spec { size_a: (1440, 960), size_b: (1440, 960), transform: Similarity { scale: 1.0, rotation_deg: 0.0, shift: [0.0, 0.0] }, t_top: 0.5, ..Spec::default() };
    let fx = generate(&spec);
    let (w, h) = (fx.pair.a.w, fx.pair.a.h);
    // The fixture's plane, as it builds it (rows of B, here A's).
    let (ys, yb) = (0.4 * h as f64, h as f64 - 0.5);
    let (la, lb) = ((spec.t_top as f64).ln(), (spec.t_bottom as f64).ln());
    let y0 = (ys * la - yb * lb) / (la - lb);
    let c = -la * (ys - y0);
    let ok = vec![true; w * h];
    let placed: Vec<f32> = fx.truth.sky_a.v.iter().map(|s| 1.0 - s).collect();
    let sky = fx.truth.sky_a.clone();
    let grown = {
        let ground: Vec<bool> = sky.v.iter().map(|&s| s < 0.5).collect();
        let to_ground = super::align::img::distance(&ground, w, h);
        SoftMask { w, h, v: (0..w * h).map(|k| if to_ground[k] <= 30.0 { 0.0 } else { 1.0 }).collect() }
    };
    for (name, guide) in [("true", sky), ("grown", grown)] {
        let masks = Masks { w, h, sky: Some(guide), subject: None, region: None };
        let (_, detail, _) = estimate(&fx.pair.a, &fx.pair.b, &ok, &masks, &placed, true);
        let p = detail.plane.unwrap_or_else(|| panic!("{name}: no plane fitted: {:?}", detail.outcome));
        eprintln!("{name}: c {:.1} (true {c:.1}), y0 {:.1} (true {y0:.1}), delta {:.3}, rms {:.4}, rows {}, horizon {:?}, {:?}", p.c_px, p.y0, p.delta, p.rms, p.rows, detail.horizon_row, detail.outcome);
        assert!(((p.c_px as f64) / c - 1.0).abs() <= 0.15, "{name}: c {} against {c}", p.c_px);
        assert!((p.y0 as f64 - y0).abs() <= 12.0, "{name}: y0 {} against {y0}", p.y0);
    }
}

/// B's ground placed 24 px up over A's sky (as the far-plain rule places
/// it below the night's dim horizon): on a ground cut those cells take the
/// ground's haze; with the same placement read as no ground cut (B's sky
/// placed too) they stay sky cells and keep theirs. Catches: B's hazy
/// ground left in cells A's light reads as sky, which the light match's
/// colour gains then turned red (the night pair's left far plain, c5).
#[test]
fn pair_a_cell_of_a_sky_under_b_ground_takes_the_ground_haze() {
    let spec = Spec { size_a: (1440, 960), size_b: (1440, 960), transform: Similarity { scale: 1.0, rotation_deg: 0.0, shift: [0.0, 0.0] }, t_top: 0.5, ..Spec::default() };
    let fx = generate(&spec);
    let (w, h) = (fx.pair.a.w, fx.pair.a.h);
    let sky = fx.truth.sky_a.clone();
    let ground: Vec<bool> = sky.v.iter().map(|&s| s < 0.5).collect();
    let to_ground = super::align::img::distance(&ground, w, h);
    let placed: Vec<f32> = (0..w * h).map(|k| if to_ground[k] <= 24.0 { 1.0 } else { 0.0 }).collect();
    let masks = Masks { w, h, sky: Some(sky.clone()), subject: None, region: None };
    let ok = vec![true; w * h];
    // Band cells: 8–16 px above A's skyline in columns whose skyline lies
    // well below the horizon (the valleys), away from any butte.
    let first: Vec<usize> = (0..w).map(|x| (0..h).find(|&y| ground[y * w + x]).unwrap_or(h)).collect();
    let mut sorted = first.clone();
    sorted.sort_unstable();
    let hz = sorted[w / 2];
    let band: Vec<(usize, usize)> = (0..w).filter(|&x| first[x] > hz + 40 && first[x] < h - 40).map(|x| (x, first[x] - 12)).collect();
    assert!(band.len() > 50, "valley columns: {}", band.len());
    let mean_at = |field: &Option<super::dehaze::HazeField>| field.as_ref().map_or(0.0, |f| band.iter().map(|&(x, y)| f.at(x, y)).sum::<f32>() / band.len() as f32);
    let (cut, _, _) = estimate(&fx.pair.a, &fx.pair.b, &ok, &masks, &placed, true);
    let (not_cut, _, _) = estimate(&fx.pair.a, &fx.pair.b, &ok, &masks, &placed, false);
    let (with, without) = (mean_at(&cut), mean_at(&not_cut));
    eprintln!("haze taken in the band: ground cut {with:.3}, not a cut {without:.3}");
    assert!(with > 0.05 && without < 0.01, "ground cut {with}, not a cut {without}");
}

/// The noise floor's pixels are the cell's 2 × 2 means, as the prototype's
/// half-resolution frame: a checkerboard of 0.1 and 0.3 (linear) reads 0.2
/// in each of the 16 means, not its 0.1 pixels; a quad with an invalid
/// pixel is left out. Catches: the P5 of single pixels, which sits a whole
/// pixel's noise lower and flips the floor from cell to cell.
#[test]
fn pair_the_noise_floor_reads_the_cells_two_by_two_means() {
    let (w, h) = (16, 16);
    let px: Vec<[f32; 3]> = (0..w * h).map(|k| [if (k % w + k / w) % 2 == 0 { 0.1f32 } else { 0.3 }; 3].map(|v| super::pixel::enc([v; 3])[0])).collect();
    let b = Frame { px, w, h, baked: None };
    let mut ok = vec![true; w * h];
    let means = half_means(&b, &ok, 0, 0);
    assert_eq!(means[0].len(), 16);
    assert!(means.iter().flatten().all(|&m| (m - 0.2).abs() < 1e-3), "{:?}", means[0]);
    ok[0] = false;
    assert_eq!(half_means(&b, &ok, 0, 0)[1].len(), 15, "the quad with an invalid pixel is left out");
}

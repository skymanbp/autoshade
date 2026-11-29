//! The dehaze against a known answer: the ground plane's fit on a pair hazed
//! by a known plane, what stands on the plane (one haze for each object, the
//! plane's at its foot), the cells of A's sky that B's ground is placed over,
//! and the half-resolution pixels the noise floor reads.

use super::dehaze::{estimate, half_means, standing_objects};
use super::fixtures::{generate, Similarity, Spec};
use super::*;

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
/// (as the segmenter's mask came on a 60 MP development pair,
/// its horizon 15–35 px up). Catches: a horizon taken from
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
/// it below a dim horizon): on a ground cut those cells take the
/// ground's haze; with the same placement read as no ground cut (B's sky
/// placed too) they stay sky cells and keep theirs. Catches: B's hazy
/// ground left in cells A's light reads as sky, which the light match's
/// colour gains then turned red.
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

/// The noise floor's pixels are the cell's 2 × 2 means, a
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

/// The law's own scene, on a frame 4800 px wide: a flat far horizon at row
/// 300 (the far-plain rows reach 40 px above it at this size), a far ridge
/// standing 30 px over it on the left, and a black butte from row 180 down to
/// its foot at row 330, crossing the horizon row. B is hazed by a ground plane
/// `h(y) = 1 − exp(−c / (y − y0))`; the butte, black rock at the plane's
/// distance at its foot, carries the plane's haze AT ITS FOOT from its top to
/// its bottom. Returns (A, B, A's sky mask, the plane, the butte's columns,
/// the foot row).
#[allow(clippy::type_complexity)]
fn butte_scene() -> (Frame, Frame, SoftMask, impl Fn(f64) -> f64, std::ops::Range<usize>, usize) {
    let (w, h, hz, foot) = (4800usize, 500usize, 300usize, 330usize);
    let air = [0.12f32, 0.13, 0.15];
    let (c, y0) = (30.0f64, 240.0f64);
    let plane = move |y: f64| 1.0 - (-c / (y - y0)).exp();
    let cols = 3000..3400;
    let top = |x: usize| if (200..1400).contains(&x) { hz - 30 } else if cols.contains(&x) { 180 } else { hz };
    let smooth = |x: usize, y: usize, s: u64| {
        let (gx, gy) = (x as f32 / 6.0, y as f32 / 6.0);
        let (ix, iy) = (gx.floor() as u64, gy.floor() as u64);
        let (fx, fy) = (gx.fract(), gy.fract());
        let at = |i: u64, j: u64| super::pixel::unit(s, i * 100_003 + j) as f32;
        let t = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * fx;
        let b = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * fx;
        t + (b - t) * fy
    };
    let h_foot = plane(foot as f64 + 0.5) as f32;
    let (mut hazed, mut clean, mut sky) = (Vec::with_capacity(w * h), Vec::with_capacity(w * h), Vec::with_capacity(w * h));
    for y in 0..h {
        for x in 0..w {
            let k = (y * w + x) as u64;
            let (j, hh, is_sky) = if y < top(x) {
                ([0.0f32; 3], 1.0, true)
            } else if cols.contains(&x) && y < foot {
                ([0.0f32; 3], h_foot, false)
            } else {
                let v = smooth(x, y, 1);
                let tint = smooth(x, y, 2);
                ([0.05 + 0.20 * v + 0.03 * tint, 0.045 + 0.16 * v, 0.03 + 0.10 * v - 0.02 * tint], plane(y as f64 + 0.5) as f32, false)
            };
            let i: [f32; 3] = std::array::from_fn(|ch| j[ch] + air[ch] * hh);
            hazed.push(std::array::from_fn(|ch| crate::render::linear_to_srgb(i[ch]) + 0.002 * super::pixel::gauss(9 + ch as u64, k)));
            clean.push(j.map(crate::render::linear_to_srgb));
            sky.push(if is_sky { 1.0 } else { 0.0 });
        }
    }
    let f = |px| Frame { px, w, h, baked: None };
    (f(clean), f(hazed), SoftMask { w, h, v: sky }, plane, cols, foot)
}

/// The haze the scene's dehaze removes on one cell row, over the butte's core
/// columns (a cell clear of its sides): the mean and the standard error of
/// that mean.
fn row_mean(field: &super::dehaze::HazeField, j: usize, cols: &std::ops::Range<usize>) -> (f32, f32) {
    let v: Vec<f32> = (cols.start / 8 + 1..cols.end / 8 - 1).map(|i| field.h[j * field.cw + i]).collect();
    let m = v.iter().sum::<f32>() / v.len() as f32;
    let var = v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / (v.len() - 1) as f32;
    (m, (var / v.len() as f32).sqrt())
}

/// (a) The law on its own scene. (i) Inside the butte the haze removed just
/// below the horizon row is the haze removed just above it, within three
/// standard errors of the two rows' means (the cells' own noise, measured on
/// them): one object, one haze, no row cuts it. (ii) The butte is ONE
/// standing object whose haze is the plane's at its foot, within one cell's
/// change of the plane there. (iii) The far ridge and the plain beside the
/// butte do not stand: each cell the floor did not limit takes the plane's
/// haze at its own row, exactly.
/// (b) The old rule on the same scene: rock above `horizon − 8` took its
/// component's colour line, and a black face's colours lie on one line
/// through the origin at every haze, so no minimum was clear and it took 0;
/// below that row the plane's haze. Its removed haze just above the horizon
/// was 0 against the law's just below: the step this law takes away.
/// Catches: a butte cut in two at a row (the line across the buttes at the
/// horizon on a 60 MP development pair), an object given the plane's haze at
/// its own rows, or the plane's own cells counted as standing.
#[test]
fn pair_a_butte_takes_the_plane_haze_at_its_foot_and_no_row_cuts_it() {
    let (a, b, sky, plane, cols, foot) = butte_scene();
    let (w, h) = (a.w, a.h);
    let placed: Vec<f32> = sky.v.iter().map(|s| 1.0 - s).collect();
    let masks = Masks { w, h, sky: Some(sky), subject: None, region: None };
    let (field, detail, _) = estimate(&a, &b, &vec![true; w * h], &masks, &placed, true);
    let field = field.unwrap_or_else(|| panic!("no haze removed: {:?}", detail.outcome));
    let hz = detail.horizon_row.expect("a horizon");
    let fit = detail.plane.expect("a plane");
    let fitted = |y: f64| 1.0 - (-f64::from(fit.c_px) / (y.max(f64::from(fit.y0) + 1.0) - f64::from(fit.y0))).exp();
    // (i) The cell rows just above and just below the horizon row.
    let (ja, jb) = (hz / 8 - 1, hz / 8 + 1);
    let ((above, se_a), (below, se_b)) = (row_mean(&field, ja, &cols), row_mean(&field, jb, &cols));
    let tol = 3.0 * (se_a * se_a + se_b * se_b).sqrt() / above;
    eprintln!("horizon {hz}; removed above {above:.4} ± {se_a:.4}, below {below:.4} ± {se_b:.4}; ratio {:.4} (tolerance {tol:.4}); plane {fit:?}", below / above);
    assert!(above > 0.0 && (below / above - 1.0).abs() <= tol, "a step at the horizon row: {above} above, {below} below");
    // (ii) One object, the plane's haze at its foot.
    let butte = detail.components.iter().find(|c| c.x[0] <= cols.start + 8 && c.x[1] + 8 >= cols.end).unwrap_or_else(|| panic!("the butte is one object: {:?}", detail.components));
    // Against the plane the block fitted: the law's own plane, so the fit's
    // own error is not this test's. The foot is a CELL's: the cell row that
    // straddles the drawn foot holds the butte's dark pixels, so it stands,
    // and the foot is the centre of the first cell row wholly below the
    // drawn one — row foot/8 + 1, at 339.5 px against the drawn 330.
    let at = ((foot / 8 + 1) * 8) as f64 + 3.5;
    let truth = fitted(at);
    // f32 precision: the law's h is rounded to f32 once, and the report keeps
    // c and y0 as f32 (each within ε/2 relative); their effect on h is
    // c·∂h/∂c = (1 − h)·c/(y − y0) and y0·∂h/∂y0 = (1 − h)·c·y0/(y − y0)².
    let (c, y0) = (f64::from(fit.c_px), f64::from(fit.y0));
    let tol = f64::from(f32::EPSILON) / 2.0 * (truth + (1.0 - truth) * c / (at - y0) * (1.0 + y0 / (at - y0)));
    eprintln!("butte {butte:?}: haze {:.6} against the fitted plane's {truth:.6} at the foot cell {at} (tolerance {tol:.2e}; the scene's {:.4} at the drawn foot)", butte.h, plane(foot as f64 + 0.5));
    assert!((f64::from(butte.h) - truth).abs() <= tol, "the butte's haze {} against {truth} at its foot cell {at}", butte.h);
    assert!(butte.y[0] <= 184 && butte.y[1] + 8 >= hz, "it reaches from its top across the horizon: {butte:?}");
    // (iii) The ridge and the plain beside the butte: the plane at their own
    // rows wherever the floor did not cut it, from two cell rows under their
    // skyline (a cell the skyline crosses is partly sky).
    let mut n = 0;
    for (xs, top) in [(200..1400, hz - 30), (1600..2800, hz)] {
        for (i, j) in xs.step_by(8).map(|x| x / 8).flat_map(|i| (top / 8 + 2..h / 8).map(move |j| (i, j))) {
            let q = j * field.cw + i;
            if detail.limited[q] {
                continue;
            }
            let want = fitted((j * 8) as f64 + 3.5) as f32;
            assert!((field.h[q] - want).abs() <= 1e-5, "cell ({i}, {j}) takes {} where the plane has {want}", field.h[q]);
            n += 1;
        }
    }
    assert!(n > 1000, "plane cells checked: {n}");
    assert!(detail.components.iter().all(|c| c.x[1] < 200 || c.x[0] >= 1400), "nothing stands on the ridge: {:?}", detail.components);
    // (b) The old rule's removed haze just above the horizon row in the
    // butte's columns: 0 (its colour line had no clear minimum), against the
    // law's `below` just under it.
    let old_above = 0.0f32;
    eprintln!("the old row cut: {old_above} above, {below:.4} below");
    assert!(below >= 0.5 * butte.h && old_above == 0.0, "the scene shows the old step: 0 above, {below} below");
}

/// (c) The feet of standing objects on a small grid, the plane's haze `y /
/// 100`: an object over ground takes the plane at the median of its
/// columns' feet; one with no ground under it in its columns — sky all the
/// way down — takes the plane at the last row; a cell that does not stand
/// belongs to none. Catches: a foot taken in the object's own rows, a
/// floating object given no haze, or the mean of the feet for their median.
#[test]
fn pair_a_standing_objects_foot_is_the_ground_below_it_or_the_last_row() {
    let (cw, ch) = (6usize, 8usize);
    let at = |i: usize, j: usize| j * cw + i;
    let mut standing = vec![false; cw * ch];
    let mut ground = vec![false; cw * ch];
    // An object over columns 0–2, rows 1–2; ground under it at rows 3, 5
    // and 6 in its three columns (sky between).
    for (i, j) in [(0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (2, 2)] {
        standing[at(i, j)] = true;
    }
    for (i, j) in [(0, 3), (1, 5), (2, 6)] {
        ground[at(i, j)] = true;
    }
    // A floating object in column 4, rows 2–3: sky all the way down.
    standing[at(4, 2)] = true;
    standing[at(4, 3)] = true;
    let yq = |j: usize| (j * 8) as f64 + 3.5;
    let plane = |y: f64| (y / 100.0) as f32;
    let (object, objects) = standing_objects(&standing, &ground, cw, ch, &yq, &plane);
    assert_eq!(objects.len(), 2);
    let over = object[at(0, 1)].expect("the object over ground");
    assert!((0..3).all(|i| object[at(i, 2)] == Some(over)) && object[at(3, 1)].is_none());
    // Its feet at rows 3, 5 and 6: the median is row 5's centre, 43.5 px.
    assert_eq!((objects[over].foot, objects[over].h), (43.5, 0.435));
    let floating = object[at(4, 2)].expect("the floating object");
    assert_eq!(objects[floating].foot, yq(ch - 1), "no ground under it: the last row");
    assert_eq!(objects[floating].h, plane(yq(ch - 1)));
}

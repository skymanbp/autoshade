//! A's silhouette read from A's light with a coarse guide, the contour
//! measure between two silhouettes, and B's silhouette on a hazy far plain
//! (lifted to its step, never lowered, never above A's step), and its soft
//! band.

use super::align::img::distance;
use super::fixtures::{generate, Spec};
use super::silhouette::{contour_raised, silhouette};

/// A segmenter's mask as the real one comes: the true ground grown 14 px
/// into the sky, its edge blurred over ±8 px, and a disc of "ground" cut
/// around a point of sky (a star). Read from A's light, the silhouette
/// falls back on the true sky line — fewer than one pixel in error per
/// pixel of border — and the disc is sky again. Catches: the guide's border
/// taken as the area's (a fill band and a safe margin counted from a line
/// tens of px off), or an isolated blob of the guide kept.
#[test]
fn pair_silhouette_reads_the_border_from_the_picture_not_the_guide() {
    let fx = generate(&Spec::default());
    let a = &fx.pair.a;
    let (w, h) = (a.w, a.h);
    let ground_true: Vec<bool> = fx.truth.sky_a.v.iter().map(|&s| s < 0.5).collect();
    let to_ground = distance(&ground_true, w, h);
    // The grown, blurred guide.
    let mut guide: Vec<f32> = to_ground.iter().map(|&d| ((14.0 + 8.0 - d) / 16.0).clamp(0.0, 1.0)).collect();
    // A star of ground high in the sky.
    let star = (0..w * h).find(|&k| k / w == h / 8 && k % w == w / 2).unwrap();
    assert!(!ground_true[star], "the star is in the sky");
    for (k, g) in guide.iter_mut().enumerate() {
        let (dx, dy) = ((k % w) as f32 - (star % w) as f32, (k / w) as f32 - (star / w) as f32);
        if dx.hypot(dy) <= 6.0 {
            *g = 1.0;
        }
    }
    let guided: Vec<bool> = guide.iter().map(|&v| v >= 0.5).collect();
    let read = silhouette(a, &guide);
    let wrong = |m: &[bool]| (0..w * h).filter(|&k| m[k] != ground_true[k]).count();
    let border = (0..w * h).filter(|&k| k % w + 1 < w && ground_true[k] != ground_true[k + 1] || k + w < w * h && ground_true[k] != ground_true[k + w]).count();
    eprintln!("border {border} px; wrong: guide {}, read {}", wrong(&guided), wrong(&read));
    assert!(wrong(&guided) > 10 * border, "the guide is far off: {}", wrong(&guided));
    assert!(wrong(&read) < border, "the read silhouette: {} wrong over {border} px of border", wrong(&read));
    assert!(!read[star], "the star is sky again");
}

/// Two silhouettes, one moved 3 px right and 3 px down (4.24 px): the
/// raised outline's contour distance is the move's part across each edge —
/// 3 px on a level or upright edge, less on a slope along the move, never
/// more than 4.24 px (± the 1 px a border pixel sits on one side) — so its
/// median lies in 2..=4.3 px and its p90 at most 5.3 px; a silhouette
/// against itself is 0.
#[test]
fn pair_contour_measures_the_distance_between_silhouettes() {
    let fx = generate(&Spec::default());
    let (w, h) = (fx.pair.a.w, fx.pair.a.h);
    let a: Vec<bool> = fx.truth.sky_a.v.iter().map(|&s| s < 0.5).collect();
    let b: Vec<bool> = (0..w * h).map(|k| k >= 3 * w && k % w >= 3 && a[k - 3 * w - 3]).collect();
    let covered = vec![true; w * h];
    let same = contour_raised(&a, &a, &covered, w, h).expect("a raised outline");
    let moved = contour_raised(&a, &b, &covered, w, h).expect("a raised outline");
    eprintln!("same {same:?}, moved {moved:?}");
    assert_eq!(same.median, 0.0);
    assert!((2.0..=4.3).contains(&moved.median) && moved.p90 <= 5.3, "{moved:?}");
}

/// B's far plain hazed toward its sky for 24 px below the horizon (brighter
/// than half-way): read from B's levels, B's silhouette
/// drops below the plain's edge on the far-plain columns; with the
/// far-plain rule it stays on the edge (B's own horizon step),
/// within 2 px. Catches: the scalloped band under the far horizon that the
/// fill band then filled with A's sky.
#[test]
fn pair_far_plain_keeps_b_on_its_own_horizon_step() {
    let fx = generate(&Spec::default());
    let mut aligned = super::tests_blocks::aligned_truth(&fx);
    let (w, h) = (fx.pair.a.w, fx.pair.a.h);
    let ground: Vec<bool> = fx.truth.sky_a.v.iter().map(|&s| s < 0.5).collect();
    let first: Vec<usize> = (0..w).map(|x| (0..h).find(|&y| ground[y * w + x]).unwrap_or(h)).collect();
    let mut sorted = first.clone();
    sorted.sort_unstable();
    let hz = sorted[w / 2];
    // The rule's far plain: the first ground row at most 40 px of a 9568 px
    // frame above the horizon and inside the rows it searches (80 above,
    // 160 below, 2 rows in from each end).
    let p = |v: f32| v * w.max(h) as f32 / 9568.0;
    let (r0, r1) = ((hz as f32 - p(80.0)).max(3.0) as usize, (hz as f32 + p(160.0)) as usize);
    let far: Vec<usize> = (0..w).filter(|&x| first[x] as f32 >= hz as f32 - p(40.0) && first[x] >= r0 + 2 && first[x] + 2 < r1).collect();
    assert!(far.len() >= 40, "the fixture has far plain: {} columns", far.len());
    // Haze the plain's first 24 rows toward the sky just above it.
    let b = &mut aligned.b_on_a;
    for &x in &far {
        let sky = super::pixel::lin(b.px[(first[x] - 3) * w + x]);
        for y in first[x]..(first[x] + 24).min(h) {
            let z = super::pixel::lin(b.px[y * w + x]);
            let t = 0.75 * (1.0 - (y - first[x]) as f32 / 24.0);
            b.px[y * w + x] = super::pixel::enc(std::array::from_fn(|c| z[c] * (1.0 - t) + sky[c] * t));
        }
    }
    let off = |far_rule: bool| {
        let rule = far_rule.then_some((&fx.pair.a, true));
        let wt = super::edge::cut_weight(&aligned.b_on_a, &aligned.covered, &ground, 5.0, rule);
        let firsts: Vec<f64> = far.iter().filter_map(|&x| (0..h).find(|&y| wt.sil[y * w + x]).map(|y| (y as f64 - first[x] as f64).abs())).collect();
        super::align::img::median(&firsts)
    };
    let (without, with) = (off(false), off(true));
    eprintln!("far plain: B's edge off by {without} px without the rule, {with} px with it");
    assert!(without >= 4.0, "the hazed plain moves B's silhouette without the rule: {without}");
    assert!(with <= 2.0, "the rule keeps it on the step: {with}");
}

/// A flat horizon at row 100 in both photos; in A's columns 0–29 the
/// horizon's own drop is faint (under the rule's 0.15) and a far ridge's
/// foot 12 rows lower is the first strong drop, so A's step there lies
/// below B's own first ground row. The rule lifts B's silhouette and never
/// lowers it: B keeps its row 100 there, and elsewhere the rule holds it on
/// its step. Catches: the rule lowering B's silhouette to a deeper edge of
/// A's and un-placing a band of B's ground.
#[test]
fn pair_the_far_plain_rule_never_lowers_b_silhouette() {
    let (w, h) = (960, 240);
    let lum = |a: f32| [a; 3].map(|v| super::pixel::enc([v; 3])[0]);
    let a_px: Vec<[f32; 3]> = (0..w * h).map(|k| {
        let (x, y) = (k % w, k / w);
        let faint = x < 30;
        lum(if y < 100 { 0.30 } else if faint && y < 112 { 0.27 } else if faint { 0.04 } else { 0.06 })
    }).collect();
    let b_px: Vec<[f32; 3]> = (0..w * h).map(|k| lum(if k / w < 100 { 0.5 } else { 0.08 })).collect();
    let f = |px| super::types::Frame { px, w, h, baked: None };
    let (a, b) = (f(a_px), f(b_px));
    let side: Vec<bool> = (0..w * h).map(|k| k / w >= 100).collect();
    let mut sil = side.clone();
    let covered = vec![true; w * h];
    super::silhouette::far_plain(&a, &b, &covered, &side, &mut sil, true);
    let first = |x: usize| (0..h).find(|&y| sil[y * w + x]).unwrap_or(h);
    let left: Vec<usize> = (2..28).map(first).collect();
    assert!(left.iter().all(|&y| y == 100), "B's own row 100 where A's step is lower: {left:?}");
    assert!((100..900).step_by(50).all(|x| (99..=101).contains(&first(x))), "the rule holds B on its step elsewhere");
}


/// A far ridge on the horizon: its top (row 100) a strong drop in A except
/// over the 40 columns at the frame's left edge, where it fades below the
/// rule's threshold, while its foot (row 112) stays strong everywhere. B has
/// both edges, and B's silhouette there reads the ridge as sky down to its
/// foot. A's step is held to one contour, re-read near its neighbours' row,
/// so it stays on the ridge's top to the frame's edge, and the rule lifts
/// B's silhouette there to row 100. Catches: a slot in the corner,
/// where the per-column pick fell to the ridge's foot and the running
/// median, its window cut at the edge, kept it.
#[test]
fn pair_the_far_plain_step_stays_on_the_ridge_top_to_the_frame_edge() {
    let (w, h) = (960, 240);
    let lum = |a: f32| [a; 3].map(|v| super::pixel::enc([v; 3])[0]);
    let a_px: Vec<[f32; 3]> = (0..w * h).map(|k| {
        let (x, y) = (k % w, k / w);
        lum(if y < 100 { 0.30 } else if y < 112 { if x < 40 { 0.27 } else { 0.15 } } else { 0.04 })
    }).collect();
    let b_px: Vec<[f32; 3]> = (0..w * h).map(|k| lum(if k / w < 100 { 0.5 } else if k / w < 112 { 0.3 } else { 0.08 })).collect();
    let f = |px| super::types::Frame { px, w, h, baked: None };
    let (a, b) = (f(a_px), f(b_px));
    let side: Vec<bool> = (0..w * h).map(|k| k / w >= 100).collect();
    let mut sil: Vec<bool> = (0..w * h).map(|k| k / w >= if k % w < 40 { 112 } else { 100 }).collect();
    let covered = vec![true; w * h];
    super::silhouette::far_plain(&a, &b, &covered, &side, &mut sil, true);
    let first = |x: usize| (0..h).find(|&y| sil[y * w + x]).unwrap_or(h);
    let edge: Vec<usize> = (0..38).map(first).collect();
    assert!(edge.iter().all(|&y| (99..=101).contains(&y)), "the ridge's top to the frame's edge: {edge:?}");
}

/// A far horizon 4800 px wide (the rule's reach is then 7.5 px), A's step a
/// smooth slow wave around row 200. B's far plain carries weak edges (a log
/// drop of 0.05) placed in alternate 300-column blocks: two straddling A's
/// step (6 rows above it and 1 below), or one alone 5 rows above it; B's
/// silhouette before the rule lies 10 rows below A's step (a hazy plain).
/// B's pick takes the lower edge in the first blocks and the upper one in
/// the others; the contour is the lower of B's row and A's step, so it never
/// stands above A's step (by more than the row A's step reads off by) and
/// never jumps by more than 2 rows (that row and B's 1 row below A's step);
/// with B's row alone the contour stands 5-6 rows above it there.
/// Catches: B's ground placed above A's skyline in blocks wherever B's
/// nearer edge is the upper one (a staircase).
#[test]
fn pair_the_far_plain_contour_never_stands_above_a_step() {
    let (w, h) = (4800, 400);
    let lum = |a: f32| [a; 3].map(|v| super::pixel::enc([v; 3])[0]);
    let noise = |k: usize| 1.0 + 0.004 * ((k.wrapping_mul(2_654_435_761) % 1000) as f32 / 1000.0 - 0.5);
    let a_row = |x: usize| (200.0 + 4.0 * (x as f32 * std::f32::consts::TAU / 2400.0).sin()).round() as usize;
    let two = |x: usize| (x / 300).is_multiple_of(2);
    let a_px: Vec<[f32; 3]> = (0..w * h).map(|k| lum(if k / w < a_row(k % w) { 0.30 } else { 0.04 } * noise(k))).collect();
    let b_px: Vec<[f32; 3]> = (0..w * h)
        .map(|k| {
            let (x, y) = (k % w, k / w);
            let ar = a_row(x);
            let drops = if two(x) { (y >= ar - 6) as i32 + (y > ar) as i32 } else { (y >= ar - 5) as i32 };
            lum(0.5 * (-0.05 * drops as f32).exp() * noise(k + 7))
        })
        .collect();
    let f = |px| super::types::Frame { px, w, h, baked: None };
    let (a, b) = (f(a_px), f(b_px));
    let side: Vec<bool> = (0..w * h).map(|k| k / w >= a_row(k % w)).collect();
    let mut sil: Vec<bool> = (0..w * h).map(|k| k / w >= a_row(k % w) + 10).collect();
    let covered = vec![true; w * h];
    super::silhouette::far_plain(&a, &b, &covered, &side, &mut sil, true);
    let first: Vec<usize> = (0..w).map(|x| (0..h).find(|&y| sil[y * w + x]).unwrap_or(h)).collect();
    let cols = 30..w - 30;
    // A sharp step's 4-row drop peaks equally on its last sky row and its
    // first ground row, so A's step itself reads either: one row of slack.
    let above: Vec<usize> = cols.clone().filter(|&x| first[x] + 1 < a_row(x)).collect();
    assert!(above.is_empty(), "the contour stands above A's step on {} columns, e.g. {:?}", above.len(), &above[..above.len().min(8)]);
    let jump = cols.clone().skip(1).map(|x| first[x].abs_diff(first[x - 1])).max().unwrap();
    assert!(jump <= 2, "largest jump between adjacent columns {jump} rows");
    assert!(cols.filter(|&x| two(x)).all(|x| first[x] <= a_row(x) + 1), "B's lower edge kept where it is lower");
}

/// A's silhouette (the cut's hard side) on a hazy night plain: in alternate
/// 300-column blocks it lies 3 or 25 rows below the far horizon, while B's
/// plain just under its step is as bright as half-way to its sky and fades
/// to its ground over 24 rows. The far-plain rule puts B's silhouette on its
/// step everywhere; the soft band's levels are split by that silhouette and
/// read along it, so every column has soft pixels in its band — no hard
/// column next to a soft one. Catches: the levels read about A's silhouette,
/// which left a band farther than the level box from A's silhouette hard
/// (in blocks).
#[test]
fn pair_the_far_plain_soft_band_runs_along_b_silhouette() {
    let (w, h) = (4800, 400);
    let lum = |a: f32| [a; 3].map(|v| super::pixel::enc([v; 3])[0]);
    let hz = 200;
    let a_px: Vec<[f32; 3]> = (0..w * h).map(|k| lum(if k / w < hz { 0.30 } else { 0.04 })).collect();
    let b_px: Vec<[f32; 3]> = (0..w * h)
        .map(|k| {
            let y = k / w;
            lum(if y < hz { 0.5 } else if y < hz + 24 { 0.29 - 0.21 * (y - hz) as f32 / 24.0 } else { 0.08 })
        })
        .collect();
    let f = |px| super::types::Frame { px, w, h, baked: None };
    let (a, b) = (f(a_px), f(b_px));
    let deep = |x: usize| (x / 300) % 2 == 1;
    let hard: Vec<bool> = (0..w * h).map(|k| k / w >= hz + if deep(k % w) { 25 } else { 3 }).collect();
    let covered = vec![true; w * h];
    let wt = super::edge::cut_weight(&b, &covered, &hard, 3.0, Some((&a, true)));
    let first: Vec<usize> = (0..w).map(|x| (0..h).find(|&y| wt.sil[y * w + x]).unwrap_or(h)).collect();
    let cols: Vec<usize> = (30..w - 30).collect();
    assert!(cols.iter().all(|&x| first[x].abs_diff(hz) <= 1), "B's silhouette on its step: {:?}", cols.iter().map(|&x| first[x]).filter(|&y| y.abs_diff(hz) > 1).take(8).collect::<Vec<_>>());
    let soft = |x: usize| (hz - 4..hz + 4).any(|y| (0.0..1.0).contains(&wt.p[y * w + x]) && wt.p[y * w + x] > 0.0);
    let hard_cols: Vec<usize> = cols.iter().copied().filter(|&x| !soft(x)).collect();
    assert!(hard_cols.is_empty(), "{} columns without a soft band, e.g. {:?} (deep blocks: {})", hard_cols.len(), &hard_cols[..hard_cols.len().min(8)], hard_cols.iter().filter(|&&x| deep(x)).count());
}

/// A butte standing on a hazy far plain, its flank soft on A (the cut's hard
/// side reads A's blurred flank as ground for 8 px beside it, from the
/// butte's top) and sharp on B, beside a horizon of low contrast: B's plain
/// just under its step is 0.9 of its sky and fades to its skirt over 24 rows.
/// The columns beside the butte are no far-plain columns (A's first ground
/// row there is the flank, far above the rows the rule reads), so B's
/// silhouette there was its levels reading. With the horizon line carried
/// through them, B's silhouette is ground on every row from one below the
/// horizon, and every pixel farther below it than the soft band's half
/// width is placed. Catches: a hazy plain beside a butte's base, read as sky
/// against the dark butte down to its skirt — a sky-coloured notch.
#[test]
fn pair_nothing_below_the_horizon_line_beside_a_butte_is_sky() {
    let (w, h) = (4800, 400);
    let lum = |a: f32| [a; 3].map(|v| super::pixel::enc([v; 3])[0]);
    let (hz, top, half) = (200usize, 60usize, 3.0f32);
    let (b0, b1) = (2400usize, 2480usize);
    let butte = |x: usize| (b0..b1).contains(&x);
    // A's flank: the butte's columns blurred across by a Gaussian of 6 px.
    let sigma = 6.0f32;
    let r = (4.0 * sigma).ceil() as i64;
    let kern: Vec<f32> = (-r..=r).map(|d| (-0.5 * (d as f32 / sigma).powi(2)).exp()).collect();
    let ksum: f32 = kern.iter().sum();
    let share: Vec<f32> = (0..w).map(|x| kern.iter().enumerate().map(|(i, kv)| if butte((x as i64 + i as i64 - r).clamp(0, w as i64 - 1) as usize) { *kv } else { 0.0 }).sum::<f32>() / ksum).collect();
    let a_px: Vec<[f32; 3]> = (0..w * h)
        .map(|k| {
            let (x, y) = (k % w, k / w);
            lum(if y >= hz { 0.04 } else if y >= top { share[x] * 0.04 + (1.0 - share[x]) * 0.30 } else { 0.30 })
        })
        .collect();
    let b_px: Vec<[f32; 3]> = (0..w * h)
        .map(|k| {
            let (x, y) = (k % w, k / w);
            lum(if butte(x) && y >= top {
                0.08
            } else if y < hz {
                0.5
            } else if y < hz + 24 {
                0.45 - 0.37 * (y - hz) as f32 / 24.0
            } else {
                0.08
            })
        })
        .collect();
    let f = |px| super::types::Frame { px, w, h, baked: None };
    let (a, b) = (f(a_px), f(b_px));
    let hard: Vec<bool> = (0..w * h).map(|k| k / w >= hz || ((b0 - 8..b1 + 8).contains(&(k % w)) && k / w >= top)).collect();
    let covered = vec![true; w * h];
    let wt = super::edge::cut_weight(&b, &covered, &hard, half, Some((&a, true)));
    let beside: Vec<usize> = (b0 - 8..b0).chain(b1..b1 + 8).collect();
    let sky_below: Vec<(usize, usize)> = beside.iter().flat_map(|&x| (hz + 1..h).map(move |y| (x, y))).filter(|&(x, y)| !wt.sil[y * w + x]).collect();
    assert!(sky_below.is_empty(), "{} pixels of sky below the horizon beside the butte, e.g. {:?}", sky_below.len(), &sky_below[..sky_below.len().min(8)]);
    let low = hz + 1 + half.ceil() as usize;
    let unplaced: Vec<(usize, usize, f32)> = beside.iter().flat_map(|&x| (low..h).map(move |y| (x, y))).map(|(x, y)| (x, y, wt.p[y * w + x])).filter(|&(_, _, p)| p < 0.5).collect();
    assert!(unplaced.is_empty(), "{} pixels under half placed below the band beside the butte, e.g. {:?}", unplaced.len(), &unplaced[..unplaced.len().min(8)]);
}

/// A flat horizon at row 200 in both photos (4800 × 400), B's own first
/// ground row there too — except two stray columns (x 1000, 1001) and a block
/// of ten (x 2000..2009) where it lies 10 rows higher, beyond the reach of
/// A's step (7.5 px), so the "never lower B" guard keeps B's row. B's own row
/// is held to the 9-column median before the guard reads it: the two stray
/// columns take their neighbours' row and the line stays level there; in the
/// block, where B's row is higher over at least 5 of the 9 columns, the
/// guard still keeps it. Catches: B's own first ground row read per column,
/// a stray row putting the contour on itself in that column alone (two
/// columns 15 rows above their neighbours' on a 60 MP development pair).
#[test]
fn pair_the_far_plain_holds_b_own_row_to_its_neighbours() {
    let (w, h, hz) = (4800usize, 400usize, 200usize);
    let lum = |a: f32| [a; 3].map(|v| super::pixel::enc([v; 3])[0]);
    let a_px: Vec<[f32; 3]> = (0..w * h).map(|k| lum(if k / w < hz { 0.30 } else { 0.04 })).collect();
    let b_px: Vec<[f32; 3]> = (0..w * h).map(|k| lum(if k / w < hz { 0.5 } else { 0.08 })).collect();
    let f = |px| super::types::Frame { px, w, h, baked: None };
    let (a, b) = (f(a_px), f(b_px));
    let side: Vec<bool> = (0..w * h).map(|k| k / w >= hz).collect();
    let high = |x: usize| x == 1000 || x == 1001 || (2000..2010).contains(&x);
    let mut sil: Vec<bool> = (0..w * h).map(|k| k / w >= if high(k % w) { hz - 10 } else { hz }).collect();
    let covered = vec![true; w * h];
    super::silhouette::far_plain(&a, &b, &covered, &side, &mut sil, true);
    let first = |x: usize| (0..h).find(|&y| sil[y * w + x]).unwrap_or(h);
    let stray: Vec<(usize, usize)> = [1000, 1001].iter().map(|&x| (x, first(x))).collect();
    assert!(stray.iter().all(|&(_, y)| y == first(999) && y == first(1002)), "the stray columns {stray:?} against their neighbours' {} and {}", first(999), first(1002));
    let block: Vec<usize> = (2000..2010).map(first).collect();
    assert!(block.iter().all(|&y| y == hz - 10), "B's higher row over the block, kept by the guard: {block:?}");
    assert!(first(1999) == first(1998) && first(2010) == first(2011) && first(1999) >= hz - 1, "the block's neighbours: {} {} | {} {}", first(1998), first(1999), first(2010), first(2011));
}

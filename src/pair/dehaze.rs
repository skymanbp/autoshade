//! Additive dehaze: B's haze estimated from B itself and SUBTRACTED, in
//! LINEAR light.
//!
//! Model (Koschmieder), `I = J·t + A·(1 − t)`, haze fraction `h = 1 − t`. The
//! block removes `A·h` — `B − A_B(x)·h` — and never divides by `t`: the
//! attenuation that is left is a gain, which the light match carries.
//!
//! 1. **Airlight** `A_B(x)`: per column, the median of B's sky 8–40 px above
//!    the far horizon (columns whose skyline lies within 40 px of A's horizon
//!    row); other columns interpolated, then smoothed at σ = 256 px.
//! 2. **Ground plane**: on 8 px cells, the per-row 5th percentile of the dark
//!    channel `min_c(I_c / A_c)` below the horizon (butte columns excluded)
//!    is fitted by `D(y) = h + (1 − h)·δ`, `h(y) = 1 − exp(−c / (y − y0))`.
//!    A fit rms over 0.05 removes nothing, and so does a fit whose `c`,
//!    `y0` or `δ` ends on the edge of its searched range (a fit pinned to
//!    the edge of any search range is not trusted).
//!    The rock components above the horizon whose top stands above the rows
//!    the far-plain rule reads (a far ridge whose top lies in them IS the
//!    horizon there, and is ground) mark their columns, ± their height, as
//!    butte columns, which the row profile leaves out.
//! 3. **What stands on the plane**: every non-sky cell with a P5 is
//!    STANDING when `min_c (P5_c + 3·σ_c(P5_c)) / A_c < h_plane(its row)`:
//!    since `I = J·t + A·h ≥ A·h`, a cell whose darkest light, raised by the
//!    noise margin, is under the haze alone the plane has at its row stands
//!    nearer. The 4-connected components of the standing cells are OBJECTS,
//!    each with ONE haze: the plane's at the median, over its columns, of the
//!    FOOT of its lowest cell there (the first cell below that is not sky,
//!    has a P5 and is not standing; the last row when there is none). The
//!    plane's haze belongs to the plane, not to what stands on it: no row
//!    cuts a butte. Every other non-sky cell takes the plane's haze at its
//!    row; a sky cell, none.
//!
//!    On a GROUND CUT each placed pixel takes the haze of its own surface.
//!    A cell holds ground when it holds placed ground (B's placement over
//!    it sums above 0), whatever share of it A reads as sky, and its P5 —
//!    hence its standing test and its noise floor — is read over B's placed
//!    ground only (half-resolution pixels whose four pixels are all placed
//!    at ≥ 0.5): a sliver of ground under a cell of sky speaks for the
//!    ground, not for B's sky. The plane exists only below the rows where
//!    its model is clamped (`y ≤ y0 + 1`): a cell there that does not stand
//!    has no value. A ground cell without a value takes, per surface
//!    (standing, plane), the mean of the nearest ring of cells that have
//!    one. Each PIXEL is then read as standing or plane by the cell's test
//!    at its own half-resolution pixel (above the clamped rows it stands),
//!    and takes, over its four bilinear cells, the haze of the cells of its
//!    own surface; on an edge between the two surfaces, the mix of their
//!    hazes by where its own dark channel lies between the two surfaces'
//!    levels ([`ground`]). Other areas read the cells bilinearly.
//! 4. **Noise floor** (k = 3): per cell `h ≤ min_c (P5_c − 3·σ_c(P5_c)) / A_c`,
//!    P5 the 5th percentile of the cell's 2 × 2 means (half-resolution
//!    pixels), σ B's own pixel noise at that level
//!    ([`super::grain::noise_model`]). The rest of the modelled haze is LEFT
//!    in place and reported.
//!
//! **The sky and the ground the cells read**: A's sky read from A's own
//! light ([`super::silhouette`], with the segmenter's mask as its guide),
//! and the cells average only ground pixels farther than A's safe margin
//! from that sky (`ceil(p90)` of A's 10–90 % edge width). The segmenter's
//! mask itself sat 15–35 px off the skyline on a 60 MP development pair:
//! read directly, its horizon landed 27 px high, so the plane's row
//! profile started in rows of hazy horizon and the fit ran to `h ≈ 0.94` at
//! the horizon (against 0.77 in an independent reference measurement on the
//! same pair).
//!
//! Departures: A's sky stands in for B's silhouette (the block cuts nothing
//! on B), and no haze is removed from sky cells — for a ground cut a cell
//! with no placed ground, for other areas half or more of the cell A's sky —
//! whose plane value above the horizon would be the whole airlight. On a
//! ground cut a cell B's ground is placed over takes the ground's haze
//! wherever A's own sky line runs: where cells of a far plain that A's light
//! reads as sky carry B's placed ground, left with their haze the light
//! match's colour gains turned them red (seen on a 60 MP development pair);
//! and a cell more than half A's sky over the top rows of placed ground,
//! left unremoved, put a bright rim of B's hazy horizon along the whole
//! border (seen on the same pair), as did the cell grid read bilinearly
//! across the outline of a butte standing on the far plain.

use super::types::{Component, HazeDetail, HazeOutcome, PlaneFit};
use super::grain::noise_model;
use super::pixel::{apply_all, blur, cell_bilinear, fit_bounded, lin, quantile, Outside};
use super::types::{Frame, HazeReport, Masks, PairFrames, Params, Refusal, Work};
use crate::render::linear_to_srgb;

mod ground;

/// The cell, px.
pub(super) const CELL: usize = 8;
/// The noise floor's k.
const K_FLOOR: f32 = 3.0;
/// The ground-plane fit's rms above which nothing is removed.
const MAX_FIT_RMS: f32 = 0.05;

/// The haze the block removes, on the cell grid, and the airlight per pixel
/// column (linear); on a ground cut also at every pixel of A's frame
/// (`px`, module docs), which every per-pixel reader takes.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct HazeField {
    pub cw: usize,
    pub ch: usize,
    pub h: Vec<f32>,
    pub airlight: Vec<[f32; 3]>,
    pub px: Option<Vec<f32>>,
}

impl HazeField {
    /// The removed haze fraction at pixel `(x, y)`.
    pub fn at(&self, x: usize, y: usize) -> f32 {
        match &self.px {
            Some(p) => p[y * self.airlight.len() + x],
            None => cell_bilinear(&self.h, self.cw, self.ch, CELL as f32, x, y),
        }
    }
}

impl HazeDetail {
    fn none(outcome: HazeOutcome) -> Self {
        HazeDetail {
            outcome,
            horizon_row: None,
            airlight: None,
            airlight_spread: None,
            plane: None,
            components: Vec::new(),
            limited_share: 0.0,
            left_median: 0.0,
            left_p90: 0.0,
            modelled_mean: 0.0,
            removed_mean: 0.0,
            left_share: 0.0,
            limited: Vec::new(),
        }
    }
}

/// How the haze is taken out. Only [`Removal::Subtract`] is the block; the
/// other two exist so a test can pin that they fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) enum Removal {
    /// `z_B − A·h` in linear light.
    Subtract,
    /// `(z_B − A·h) / (1 − h)`: Koschmieder inverted, dividing by `t`.
    Divide,
    /// `B − enc(A)·h` on the ENCODED values.
    Encoded,
}

fn hmodel(y: f64, c: f64, y0: f64) -> f64 {
    1.0 - (-c / (y - y0).max(1e-3)).exp()
}

/// The 4-connected components of `on` on a `cw × ch` grid.
pub(super) fn components(on: &[bool], cw: usize, ch: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; on.len()];
    let mut out = Vec::new();
    for s in 0..on.len() {
        if !on[s] || seen[s] {
            continue;
        }
        let mut stack = vec![s];
        seen[s] = true;
        let mut comp = Vec::new();
        while let Some(k) = stack.pop() {
            comp.push(k);
            let (x, y) = (k % cw, k / cw);
            let mut push = |q: usize| {
                if on[q] && !seen[q] {
                    seen[q] = true;
                    stack.push(q);
                }
            };
            if x > 0 { push(k - 1) }
            if x + 1 < cw { push(k + 1) }
            if y > 0 { push(k - cw) }
            if y + 1 < ch { push(k + cw) }
        }
        out.push(comp);
    }
    out
}

/// One standing object (module docs, step 3): its cells, the row its
/// columns reach the plane at (px, the median of its feet's cell centres),
/// and its one haze.
pub(super) struct Standing {
    pub cells: Vec<usize>,
    pub foot: f64,
    pub h: f32,
}

/// The standing objects of a `cw × ch` cell grid (module docs, step 3): the
/// 4-connected components of `standing`, each with the plane's haze at the
/// median over its columns of the foot of its lowest cell there — the first
/// `ground` cell below it in the column, the last row when there is none.
/// `yq` is a cell row's centre, px; `plane` the plane's haze at a row. Each
/// cell's object, and the objects.
pub(super) fn standing_objects(standing: &[bool], ground: &[bool], cw: usize, ch: usize, yq: &dyn Fn(usize) -> f64, plane: &dyn Fn(f64) -> f32) -> (Vec<Option<usize>>, Vec<Standing>) {
    // Each cell's foot row: the first ground cell below it, by column.
    let mut foot = vec![ch - 1; cw * ch];
    for i in 0..cw {
        let mut next = ch - 1;
        for j in (0..ch).rev() {
            foot[j * cw + i] = next;
            if ground[j * cw + i] {
                next = j;
            }
        }
    }
    let mut object = vec![None; cw * ch];
    let objects = components(standing, cw, ch)
        .into_iter()
        .enumerate()
        .map(|(o, cells)| {
            // Each column's lowest cell of the object.
            let mut lowest = std::collections::BTreeMap::new();
            for &q in &cells {
                object[q] = Some(o);
                let row = lowest.entry(q % cw).or_insert(q / cw);
                *row = (*row).max(q / cw);
            }
            let mut feet: Vec<f32> = lowest.iter().map(|(&i, &j)| yq(foot[j * cw + i]) as f32).collect();
            let at = f64::from(quantile(&mut feet, 0.5));
            Standing { cells, foot: at, h: plane(at) }
        })
        .collect();
    (object, objects)
}

/// The 2 × 2 means (linear) of `b` over the cell whose top-left pixel is
/// `(x0, y0)`, each from four pixels all `keep` and inside the frame:
/// half-resolution pixels, whose 5th percentile the noise floor reads.
pub(super) fn half_means_where(b: &Frame, keep: &dyn Fn(usize) -> bool, x0: usize, y0: usize) -> [Vec<f32>; 3] {
    let (w, h) = (b.w, b.h);
    let mut out: [Vec<f32>; 3] = Default::default();
    for y in (y0..(y0 + CELL).min(h)).step_by(2) {
        for x in (x0..(x0 + CELL).min(w)).step_by(2) {
            if x + 1 >= w || y + 1 >= h {
                continue;
            }
            let ks = [y * w + x, y * w + x + 1, (y + 1) * w + x, (y + 1) * w + x + 1];
            if !ks.iter().all(|&k| keep(k)) {
                continue;
            }
            let mut m = [0.0f32; 3];
            for &k in &ks {
                for (acc, v) in m.iter_mut().zip(lin(b.px[k])) {
                    *acc += v / 4.0;
                }
            }
            for (list, v) in out.iter_mut().zip(m) {
                list.push(v);
            }
        }
    }
    out
}

/// Estimate B's haze from `b` (B on A's frame, LINEAR conversion inside),
/// valid where `b_ok`, against A's sky read from A (`a`) with the sky in
/// `masks` as its guide (module docs), the removal weighted over `placed`;
/// `ground_cut` when `placed` is a ground cut's (B's ground placed), so that a
/// cell of A's sky B's ground is placed over is no sky cell. `None` field
/// when nothing is removed.
pub(super) fn estimate(a: &Frame, b: &Frame, b_ok: &[bool], masks: &Masks, placed: &[f32], ground_cut: bool) -> (Option<HazeField>, HazeDetail, [f32; 3]) {
    let (w, h) = (b.w, b.h);
    let Some(guide) = masks.sky.as_ref() else { return (None, HazeDetail::none(HazeOutcome::NoSky), [0.0; 3]) };
    let sky_px = super::silhouette::silhouette(a, &guide.v);
    let is_sky = |k: usize| sky_px[k];
    // The ground the cells read: A's ground beyond A's safe margin from its
    // sky.
    let ground: Vec<bool> = sky_px.iter().map(|s| !s).collect();
    let margin = super::edge::safe_margin(a, &ground).unwrap_or(0) as f32;
    let inner = super::edge::off_rim(&ground, w, h, margin);
    drop(ground);
    // A's skyline per column and its horizon row.
    let first: Vec<usize> = (0..w).map(|x| (0..h).find(|&y| !is_sky(y * w + x)).unwrap_or(h)).collect();
    let mut tops: Vec<f32> = first.iter().filter(|&&f| f > 0 && f < h).map(|&f| f as f32).collect();
    if tops.is_empty() {
        return (None, HazeDetail::none(HazeOutcome::NoSky), [0.0; 3]);
    }
    let hz = quantile(&mut tops, 0.5).round() as i64;
    let mut detail = HazeDetail { horizon_row: Some(hz as usize), ..HazeDetail::none(HazeOutcome::Removed) };
    // 1. Airlight: B's sky 8–40 px above the far horizon, per column.
    let mut xs = Vec::new();
    let mut vals: Vec<[f32; 3]> = Vec::new();
    for x in 0..w {
        let f = first[x] as i64;
        if f == 0 || f as usize >= h || f < hz - 40 {
            continue;
        }
        let (r0, r1) = ((f - 40).max(0) as usize, (f - 8).max(0) as usize);
        if r1 < r0 + 8 || !(r0..r1).all(|y| is_sky(y * w + x) && b_ok[y * w + x]) {
            continue;
        }
        let med: [f32; 3] = std::array::from_fn(|c| {
            let mut v: Vec<f32> = (r0..r1).map(|y| lin(b.px[y * w + x])[c]).collect();
            quantile(&mut v, 0.5)
        });
        xs.push(x);
        vals.push(med);
    }
    if xs.is_empty() {
        return (None, HazeDetail { outcome: HazeOutcome::NoAirlight, ..detail }, [0.0; 3]);
    }
    let airlight_med: [f32; 3] = std::array::from_fn(|c| quantile(&mut vals.iter().map(|v| v[c]).collect::<Vec<_>>(), 0.5));
    detail.airlight = Some(airlight_med);
    let spread = |q: f32| std::array::from_fn(|c| quantile(&mut vals.iter().map(|v| v[c]).collect::<Vec<_>>(), q) / airlight_med[c]);
    detail.airlight_spread = Some([spread(0.1), spread(0.9)]);
    let col: [Vec<f32>; 3] = std::array::from_fn(|c| {
        let line: Vec<f32> = (0..w)
            .map(|x| match xs.binary_search(&x) {
                Ok(i) => vals[i][c],
                Err(0) => vals[0][c],
                Err(i) if i >= xs.len() => vals[xs.len() - 1][c],
                Err(i) => {
                    let (x0, x1) = (xs[i - 1] as f32, xs[i] as f32);
                    let t = (x as f32 - x0) / (x1 - x0);
                    vals[i - 1][c] + (vals[i][c] - vals[i - 1][c]) * t
                }
            })
            .collect();
        blur(&line, w, 1, 256.0)
    });
    let airlight: Vec<[f32; 3]> = (0..w).map(|x| [col[0][x], col[1][x], col[2][x]]).collect();

    // 2. Cells: B's mean over B's valid ground pixels, its P5 over the
    // cell's 2 × 2 means of B's valid pixels (the noise floor reads the
    // whole cell at half resolution), and
    // the share of the cell that is A's sky with B's ground not placed over
    // it.
    let (cw, ch) = (w.div_ceil(CELL), h.div_ceil(CELL));
    let nc = cw * ch;
    let mut cnt = vec![0usize; nc];
    let mut area = vec![0usize; nc];
    let mut mean = vec![[0.0f32; 3]; nc];
    let mut p5 = vec![[f32::NAN; 3]; nc];
    let mut skyshare = vec![0.0f32; nc];
    let mut wplaced = vec![0.0f32; nc];
    let mut a_cell = vec![[0.0f32; 3]; nc];
    for j in 0..ch {
        for i in 0..cw {
            let q = j * cw + i;
            let mut px: [Vec<f32>; 3] = Default::default();
            let mut s = 0.0;
            for y in j * CELL..((j + 1) * CELL).min(h) {
                let x0 = i * CELL;
                for (dx, al) in airlight[x0..((i + 1) * CELL).min(w)].iter().enumerate() {
                    let k = y * w + x0 + dx;
                    area[q] += 1;
                    s += (sky_px[k] && !(ground_cut && placed[k] >= 0.5)) as u8 as f32;
                    wplaced[q] += placed[k];
                    for (acc, v) in a_cell[q].iter_mut().zip(al) {
                        *acc += v;
                    }
                    if b_ok[k] && inner[k] {
                        for (list, v) in px.iter_mut().zip(lin(b.px[k])) {
                            list.push(v);
                        }
                    }
                }
            }
            skyshare[q] = s / area[q] as f32;
            a_cell[q] = a_cell[q].map(|v| v / area[q] as f32);
            cnt[q] = px[0].len();
            if cnt[q] > 0 {
                for c in 0..3 {
                    mean[q][c] = px[c].iter().sum::<f32>() / cnt[q] as f32;
                }
            }
            // A ground cut's P5 reads B's placed ground only (module docs).
            let half = half_means_where(b, &|k| b_ok[k] && (!ground_cut || placed[k] >= 0.5), i * CELL, j * CELL);
            if !half[0].is_empty() {
                for (c, mut v) in half.into_iter().enumerate() {
                    p5[q][c] = quantile(&mut v, 0.05);
                }
            }
        }
    }
    let okc: Vec<bool> = (0..nc).map(|q| cnt[q] as f32 > 0.5 * area[q] as f32).collect();
    let yq = |j: usize| (j * CELL) as f64 + 3.5;
    // 3. Rock components above the horizon, and the butte columns the row
    // profile leaves out. A component whose top lies within the rows the
    // far-plain rule reads is a far ridge that IS the horizon there, ground;
    // a butte stands above them and keeps its component whole.
    let rows = super::silhouette::far_rows(hz as f64, w, h);
    let rock: Vec<bool> = (0..nc).map(|q| skyshare[q] < 0.5 && yq(q / cw) < (hz - 8) as f64).collect();
    let comps: Vec<Vec<usize>> = components(&rock, cw, ch)
        .into_iter()
        .filter(|c| c.len() >= 20 && !super::silhouette::in_far_rows(c.iter().map(|q| q / cw).min().unwrap_or(0) * CELL, rows))
        .collect();
    let mut butte = vec![false; cw];
    let span = |c: &[usize]| {
        let (x0, x1) = (c.iter().map(|q| q % cw).min().unwrap_or(0), c.iter().map(|q| q % cw).max().unwrap_or(0));
        let (y0, y1) = (c.iter().map(|q| q / cw).min().unwrap_or(0), c.iter().map(|q| q / cw).max().unwrap_or(0));
        (x0, x1, y0, y1)
    };
    for c in &comps {
        let (x0, x1, y0, y1) = span(c);
        let hgt = y1 - y0 + 1;
        for flag in butte.iter_mut().take((x1 + hgt + 1).min(cw)).skip(x0.saturating_sub(hgt)) {
            *flag = true;
        }
    }
    // 4. The ground-plane fit on the dark channel's row profile.
    let dark: Vec<f32> = (0..nc).map(|q| (0..3).map(|c| mean[q][c] / a_cell[q][c].max(1e-12)).fold(f32::INFINITY, f32::min)).collect();
    let (mut py, mut pd) = (Vec::new(), Vec::new());
    for j in 0..ch {
        if yq(j) < (hz + 8) as f64 {
            continue;
        }
        let mut sel: Vec<f32> = (0..cw).filter(|&i| okc[j * cw + i] && !butte[i]).map(|i| dark[j * cw + i]).collect();
        if sel.len() < 50 {
            continue;
        }
        py.push(yq(j));
        pd.push(quantile(&mut sel, 0.05) as f64);
    }
    if py.len() < 3 {
        return (None, HazeDetail { outcome: HazeOutcome::TooFewRows { rows: py.len() }, ..detail }, airlight_med);
    }
    let res = |p: &[f64]| -> Vec<f64> { py.iter().zip(&pd).map(|(&y, &d)| { let hh = hmodel(y, p[0], p[1]); hh + (1.0 - hh) * p[2] - d }).collect() };
    let hzf = hz as f64;
    let (lo, hi) = ([0.0, hzf - 400.0, -0.5], [5000.0, hzf + 7.0, 0.9]);
    let sol = fit_bounded(&res, &[50.0, hzf - 20.0, 0.1], &lo, &hi);
    let rr = res(&sol);
    let rms = (rr.iter().map(|r| r * r).sum::<f64>() / rr.len() as f64).sqrt() as f32;
    let on_bound = (0..3).find(|&i| (sol[i] - lo[i]).abs() <= 1e-6 * (hi[i] - lo[i]) || (hi[i] - sol[i]).abs() <= 1e-6 * (hi[i] - lo[i]));
    detail.plane = Some(PlaneFit { c_px: sol[0] as f32, y0: sol[1] as f32, delta: sol[2] as f32, rms, rows: py.len() });
    if let Some(i) = on_bound {
        return (None, HazeDetail { outcome: HazeOutcome::FitOnBound { parameter: ["c", "y0", "delta"][i] }, ..detail }, airlight_med);
    }
    if rms.is_nan() || rms > MAX_FIT_RMS {
        return (None, HazeDetail { outcome: HazeOutcome::PoorGroundFit { rms }, ..detail }, airlight_med);
    }
    let (c_f, y0_f) = (sol[0], sol[1]);
    let plane = |y: f64| hmodel(y.max(y0_f + 1.0), c_f, y0_f) as f32;
    // 5. B's own noise at each cell's P5: what the standing test and the
    // floor read.
    let rows = |lo: usize, hi: usize| b.px[lo * w..hi * w].iter().map(|&p| lin(p)).collect::<Vec<_>>();
    let noise = noise_model(w, h, &rows, &|k| b_ok[k] && !is_sky(k));
    // A cell's darkest light over the airlight, its P5 moved by `k` of B's
    // noise there.
    let darkest = |q: usize, k: f32| (0..3).map(|c| (p5[q][c] + k * noise.sigma(c, p5[q][c])) / a_cell[q][c].max(1e-12)).fold(f32::INFINITY, f32::min);
    // 6. What stands nearer than the plane, and its one haze. On a ground
    // cut a cell holds ground when it holds placed ground, and the plane
    // exists only below the rows where its model is clamped (module docs).
    let sky_cell = |q: usize| if ground_cut { wplaced[q] <= 0.0 } else { skyshare[q] >= 0.5 };
    let plane_ok = |q: usize| !ground_cut || yq(q / cw) > y0_f + 1.0;
    let read = |q: usize| !sky_cell(q) && !p5[q][0].is_nan();
    let standing: Vec<bool> = (0..nc).map(|q| read(q) && darkest(q, K_FLOOR) < plane(yq(q / cw))).collect();
    let ground: Vec<bool> = (0..nc).map(|q| read(q) && !standing[q] && plane_ok(q)).collect();
    let (object, objects) = standing_objects(&standing, &ground, cw, ch, &yq, &plane);
    let modelled: Vec<f32> = (0..nc)
        .map(|q| match object[q] {
            _ if sky_cell(q) => 0.0,
            Some(o) => objects[o].h,
            None if plane_ok(q) => plane(yq(q / cw)),
            None => 0.0,
        })
        .collect();
    for o in objects.iter().filter(|o| o.cells.len() >= 20) {
        let (x0, x1, y0, y1) = span(&o.cells);
        detail.components.push(Component { x: [x0 * CELL, x1 * CELL + CELL - 1], y: [y0 * CELL, y1 * CELL + CELL - 1], cells: o.cells.len(), foot: o.foot as f32, h: o.h });
    }
    // 7. The noise floor, from B's own noise at each cell's P5.
    let mut hq = modelled.clone();
    detail.limited = vec![false; nc];
    let (mut lim_n, mut ok_n, mut left) = (0usize, 0usize, Vec::new());
    for q in 0..nc {
        // Every cell with a pixel of B takes the floor.
        if p5[q][0].is_nan() {
            continue;
        }
        let floor = darkest(q, -K_FLOOR).clamp(0.0, 1.0);
        if okc[q] {
            ok_n += 1;
            if floor < hq[q] {
                detail.limited[q] = true;
                lim_n += 1;
                left.push(hq[q] - floor);
            }
        }
        hq[q] = hq[q].min(floor);
    }
    // A ground cut's surfaces: each cell's own value, the nearest ring's for
    // a ground cell without one, and the haze of every placed pixel.
    let px = ground_cut.then(|| {
        let own: Vec<[Option<f32>; 2]> = (0..nc)
            .map(|q| match () {
                _ if !read(q) => [None, None],
                _ if standing[q] => [Some(hq[q]), None],
                _ if plane_ok(q) => [None, Some(hq[q])],
                _ => [None, None],
            })
            .collect();
        let vals = ground::fill_rings(&own, &(0..nc).map(|q| !sky_cell(q)).collect::<Vec<_>>(), cw, ch);
        // The cell grid (the light fit's cells): the mean of a cell's
        // surfaces, 0 for a cell with none.
        for q in 0..nc {
            let v: Vec<f32> = vals[q].iter().flatten().copied().collect();
            hq[q] = if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 };
        }
        let s = ground::Surfaces { b, b_ok, placed, airlight: &airlight, noise: &noise, k: K_FLOOR, plane: &plane, clamp_row: y0_f + 1.0 };
        let lv = ground::levels(&s, cw, ch);
        ground::field(&s, &vals, &lv, cw, ch)
    });
    detail.limited_share = if ok_n > 0 { lim_n as f32 / ok_n as f32 } else { 0.0 };
    detail.left_median = if left.is_empty() { 0.0 } else { quantile(&mut left.clone(), 0.5) };
    detail.left_p90 = if left.is_empty() { 0.0 } else { quantile(&mut left, 0.9) };
    let (mut wm, mut wr, mut ws) = (0.0f64, 0.0f64, 0.0f64);
    for q in 0..nc {
        if okc[q] && !sky_cell(q) && wplaced[q] > 0.0 {
            wm += (wplaced[q] * modelled[q]) as f64;
            wr += (wplaced[q] * hq[q]) as f64;
            ws += wplaced[q] as f64;
        }
    }
    if ws > 0.0 {
        detail.modelled_mean = (wm / ws) as f32;
        detail.removed_mean = (wr / ws) as f32;
        detail.left_share = if wm > 0.0 { (1.0 - wr / wm) as f32 } else { 0.0 };
    }
    if hq.iter().all(|&v| v <= 0.0) {
        detail.outcome = HazeOutcome::NoHaze;
        return (None, detail, airlight_med);
    }
    (Some(HazeField { cw, ch, h: hq, airlight, px }), detail, airlight_med)
}

/// Take `field`'s haze out of the placed layer of `work` by `removal`.
pub(super) fn remove(work: &mut Work, outside: &Outside<'_>, field: &HazeField, removal: Removal) {
    match removal {
        // Subtracted in LINEAR light: z_B → z_B − A(x)·h.
        Removal::Subtract => apply_all(work, outside, |x, y| {
            let hh = field.at(x, y);
            ([1.0; 3], field.airlight[x].map(|v| -v * hh))
        }),
        Removal::Divide => apply_all(work, outside, |x, y| {
            let hh = field.at(x, y).min(0.999);
            let t = 1.0 - hh;
            ([1.0 / t; 3], field.airlight[x].map(|v| -v * hh / t))
        }),
        Removal::Encoded => {
            let w = work.picture.w;
            for (k, px) in work.picture.px.iter_mut().enumerate() {
                let p = work.placed.v[k];
                if p <= 0.0 {
                    continue;
                }
                let (x, y) = (k % w, k / w);
                let hh = field.at(x, y);
                for (v, al) in px.iter_mut().zip(field.airlight[x]) {
                    *v -= p * linear_to_srgb(al) * hh;
                }
            }
        }
    }
}

/// The report of a dehaze over `work`'s placed area, with what the estimate
/// measured (`detail`).
pub(super) fn report(params: &Params, field: Option<&HazeField>, airlight: [f32; 3], placed: &[f32], w: usize, detail: HazeDetail) -> HazeReport {
    let Some(f) = field else { return HazeReport { area: params.area, airlight, t_min: 1.0, t_max: 1.0, removed: 0.0, detail } };
    let (mut tmin, mut tmax, mut sum, mut wsum) = (1.0f32, 0.0f32, 0.0f64, 0.0f64);
    for (k, &p) in placed.iter().enumerate() {
        if p <= 0.0 {
            continue;
        }
        let (x, y) = (k % w, k / w);
        let hh = f.at(x, y);
        tmin = tmin.min(1.0 - hh);
        tmax = tmax.max(1.0 - hh);
        let a = f.airlight[x];
        sum += (p * hh * (a[0] + a[1] + a[2]) / 3.0) as f64;
        wsum += p as f64;
    }
    if wsum == 0.0 {
        tmax = 1.0;
    }
    HazeReport { area: params.area, airlight, t_min: tmin, t_max: tmax, removed: if wsum > 0.0 { (sum / wsum) as f32 } else { 0.0 }, detail }
}

/// [`dehaze`] with what it measured and left, on `work` in place, B read
/// from `b` where `b_ok`, mixed over `outside`.
pub(super) fn dehaze_in(b: &Frame, b_ok: &[bool], outside: &Outside<'_>, work: &mut Work, masks: &Masks, params: &Params, removal: Removal) -> (HazeReport, Option<HazeField>) {
    let (field, detail, airlight) = estimate(outside.a, b, b_ok, masks, &work.placed.v, params.area == super::types::Area::Ground);
    if let Some(f) = &field {
        remove(work, outside, f, removal);
    }
    let rep = report(params, field.as_ref(), airlight, &work.placed.v, work.picture.w, detail);
    (rep, field)
}

/// The haze in the placed area removed ADDITIVELY (module docs).
///
/// The estimate needs B as a whole on A's frame — its own sky above the
/// horizon, which the placed picture holds only when the sky was placed — so
/// the block aligns B itself ([`super::align`]) and refuses with the
/// alignment's refusal when it cannot; and it needs A's sky mask
/// ([`Refusal::NoSegmenter`] without it). `work` is the replace's picture of
/// the same pair and masks.
pub fn dehaze(pair: &PairFrames, work: &Work, masks: &Masks, params: &Params) -> Result<(Work, HazeReport), Refusal> {
    super::replace::check_size(&pair.a, work.picture.w, work.picture.h)?;
    if masks.sky.is_none() {
        return Err(Refusal::NoSegmenter { area: super::types::Area::Sky });
    }
    let (aligned, _) = super::align(pair, masks, params)?;
    let (outside, _, _) = super::edge::outside(&pair.a, masks, params)?;
    let mut out = work.clone();
    let (rep, _) = dehaze_in(&aligned.b_on_a, &aligned.covered, &outside, &mut out, masks, params, Removal::Subtract);
    Ok((out, rep))
}

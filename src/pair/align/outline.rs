//! The automatic start (Block 1, step 1): no feature matches and no
//! hand-picked point — the two photos' sky/land outlines, turned into
//! elevation-against-azimuth profiles, slid against each other over a grid of
//! B's scale correction, tilt and roll (`r4_lib.skyline_profile`,
//! `coarse_search`, `coarse_solution`, `coarse_map_A_to_B`).

use rayon::prelude::*;

use super::img::{sky_otsu, Plane};
use super::model::{mat_mul, mat_vec, rotvec, transpose, Kind, Model};
use super::report::{AlignRefusal, Start};

/// One photo's outline on its outline grid: per column the column centre and
/// the row of the first land pixel below the sky (the boundary between the
/// last sky and the first land row), in the photo's working px; `NaN` where
/// the column has no outline (it starts in land, or holds no land).
pub(crate) struct Outline {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

/// The outline at bin `bin` of the working luminance `l`: Otsu sky on the
/// binned picture (blur 1 px at that bin), first non-sky row per column
/// (`r4_lib.skyline_profile`). The working frames carry no "no data", so the
/// prototype's no-data columns do not arise.
pub(crate) fn skyline(l: &Plane, bin: usize) -> Outline {
    let lb = l.bin(bin);
    let sky = sky_otsu(&lb, 1.0);
    let (w, h) = (lb.w, lb.h);
    let (mut x, mut y) = (Vec::with_capacity(w), Vec::with_capacity(w));
    for c in 0..w {
        x.push((c as f64 + 0.5) * bin as f64);
        let first = (0..h).find(|&r| !sky[r * w + c]);
        let ok = sky[c] && first.is_some();
        y.push(if ok { first.unwrap_or(0) as f64 * bin as f64 } else { f64::NAN });
    }
    Outline { x, y }
}

/// The grid the start searches, as the contract states it.
pub(crate) struct Grid {
    pub scales: Vec<f64>,
    pub tilts: Vec<f64>,
    pub rolls: Vec<f64>,
}

impl Grid {
    /// Scale correction 0.8 … 1.25 of the prior in 12 log steps; tilt
    /// −36° … 36° in 4° steps; roll −12° … 12° in 1.5° steps. In the planar
    /// form a tilt is a pure vertical shift, which the high-passed profiles
    /// cannot see and the median elevation offset measures, so tilt is not
    /// searched there (a grid over it would be a flat cost whose "optimum"
    /// lands anywhere, edges included).
    pub fn contract(kind: Kind) -> Grid {
        let scales = (0..12).map(|i| (0.8f64.ln() + (1.25f64.ln() - 0.8f64.ln()) * i as f64 / 11.0).exp()).collect();
        let tilts = match kind {
            Kind::Rotation { .. } => (0..19).map(|i| (-36.0 + 4.0 * i as f64).to_radians()).collect(),
            Kind::Planar => vec![0.0],
        };
        let rolls = (0..17).map(|i| (-12.0 + 1.5 * i as f64).to_radians()).collect();
        Grid { scales, tilts, rolls }
    }
}

fn rx(t: f64) -> [[f64; 3]; 3] {
    let (s, c) = t.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

fn rz(r: f64) -> [[f64; 3]; 3] {
    let (s, c) = r.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

fn ry(p: f64) -> [[f64; 3]; 3] {
    let (s, c) = p.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

/// Camera axes x right, y down, z forward: azimuth about the camera's y
/// axis, and elevation.
fn az_el(r: [f64; 3]) -> (f64, f64) {
    (r[0].atan2(r[2]), (-r[1]).atan2(r[0].hypot(r[2])))
}

/// The upper envelope of an outline (its highest land point per azimuth bin
/// of `step`) on a regular grid from the first to the last filled bin, gaps
/// linearly interpolated (`r4_lib.profile_on_grid`). Returns the grid's first
/// azimuth and the profile.
fn profile(pts: &[(f64, f64)], step: f64) -> Option<(f64, Vec<f64>)> {
    let lo = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    if !lo.is_finite() {
        return None;
    }
    let idx = |az: f64| ((az - lo) / step).floor() as usize;
    let n = pts.iter().map(|p| idx(p.0)).max()? + 1;
    let mut env = vec![f64::NEG_INFINITY; n];
    for &(az, el) in pts {
        let i = idx(az);
        env[i] = env[i].max(el);
    }
    let filled: Vec<usize> = (0..n).filter(|&i| env[i].is_finite()).collect();
    let (first, last) = (*filled.first()?, *filled.last()?);
    let mut out = Vec::with_capacity(last - first + 1);
    let mut j = 0usize;
    for i in first..=last {
        while filled[j + 1..].first().is_some_and(|&f| f <= i) {
            j += 1;
        }
        let (a, b) = (filled[j], filled.get(j + 1).copied().unwrap_or(filled[j]));
        out.push(if a == b || i == a { env[a] } else { env[a] + (env[b] - env[a]) * (i - a) as f64 / (b - a) as f64 });
    }
    Some((lo + (first as f64 + 0.5) * step, out))
}

/// `p` minus its running median over `win` samples (odd, at least 3; the
/// border replicated, scipy's `mode="nearest"`): outline errors that vary
/// slowly with azimuth go, shapes narrower than the window stay.
fn highpass(p: &[f64], win: usize) -> Vec<f64> {
    let win = (win.max(3)) | 1;
    let r = win / 2;
    let n = p.len();
    let at = |i: isize| p[i.clamp(0, n as isize - 1) as usize];
    let mut sorted: Vec<f64> = (-(r as isize)..=r as isize).map(at).collect();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mut out = Vec::with_capacity(n);
    for (i, &v) in p.iter().enumerate() {
        out.push(v - sorted[r]);
        if i + 1 < n {
            let (gone, come) = (at(i as isize - r as isize), at(i as isize + r as isize + 1));
            let k = sorted.partition_point(|v| *v < gone);
            sorted.remove(k);
            let k = sorted.partition_point(|v| *v < come);
            sorted.insert(k, come);
        }
    }
    out
}

/// One grid point's best placement.
struct Placement {
    s: f64,
    tilt: f64,
    roll: f64,
    pan: f64,
    dtilt: f64,
    cost: f64,
    overlap: f64,
    /// Every placement's pan and cost, for the uniqueness test.
    all: Vec<(f32, f32)>,
}

/// A's outline as profile points in the form's angle (rotation) or px
/// (planar) units.
fn points_a(o: &Outline, kind: Kind, ca: [f64; 2]) -> Vec<(f64, f64)> {
    o.x.iter()
        .zip(&o.y)
        .filter(|(_, y)| y.is_finite())
        .map(|(&x, &y)| match kind {
            Kind::Rotation { fa, .. } => az_el([(x - ca[0]) / fa, (y - ca[1]) / fa, 1.0]),
            Kind::Planar => (x - ca[0], -(y - ca[1])),
        })
        .collect()
}

/// B's outline under the scale correction `s`, tilt `t` and roll `r`.
fn points_b(o: &Outline, kind: Kind, cb: [f64; 2], s: f64, t: f64, r: f64) -> Vec<(f64, f64)> {
    let rot = mat_mul(&rx(t), &rz(r));
    o.x.iter()
        .zip(&o.y)
        .filter(|(_, y)| y.is_finite())
        .map(|(&x, &y)| match kind {
            Kind::Rotation { fb, .. } => az_el(mat_vec(&rot, [(x - cb[0]) / (fb * s), (y - cb[1]) / (fb * s), 1.0])),
            Kind::Planar => {
                // B's point taken back into A's px: turned by −r, divided by s.
                let (sn, c) = r.sin_cos();
                let (dx, dy) = ((x - cb[0]) / s, (y - cb[1]) / s);
                let (px, py) = (c * dx + sn * dy, -sn * dx + c * dy);
                (px, -py)
            }
        })
        .collect()
}

/// The search: every grid point, B's profile slid along A's; cost = 1 − NCC
/// of the high-passed profiles over the overlap (at least `min_overlap` of
/// A's range); the median elevation offset of the best placement kept as
/// the extra tilt. Then the contract's refusals, in its order: an optimum on
/// a searched edge, an outline similarity under 0.8, a placement that is not
/// unique ((1 − NCC) best > 0.5 × that of the best placement whose pan
/// differs by over 10 % of A's azimuth range). No placement with the overlap
/// at all is the overlap refusal.
///
/// `prior` is the planar form's scale prior, B px per A px (the grid's
/// scale corrections multiply it); the rotation form's prior is its focal
/// length `fb`, and `prior` is unused there.
pub(crate) fn search(oa: &Outline, ob: &Outline, kind: Kind, ca: [f64; 2], cb: [f64; 2], out_bin: usize, prior: f64) -> Result<Start, AlignRefusal> {
    const MIN_OVERLAP: f64 = 0.30;
    const HIGHPASS: f64 = 0.25;
    let grid = Grid::contract(kind);
    let step = match kind {
        Kind::Rotation { fa, .. } => (out_bin as f64 / fa).atan(),
        Kind::Planar => out_bin as f64,
    };
    let pa = points_a(oa, kind, ca);
    let (ga0, prof_a) = profile(&pa, step).ok_or(AlignRefusal::Overlap { share: 0.0 })?;
    let na = prof_a.len();
    let win = (HIGHPASS * na as f64) as usize;
    let ha = highpass(&prof_a, win);
    let az_range = pa.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max) - pa.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);

    let (tilts, rolls) = (&grid.tilts, &grid.rolls);
    let points: Vec<(f64, f64, f64)> = grid.scales.iter().flat_map(|&s| tilts.iter().flat_map(move |&t| rolls.iter().map(move |&r| (s, t, r)))).collect();
    let placements: Vec<Placement> = points
        .par_iter()
        .filter_map(|&(s, t, r)| {
            let (gb0, prof_b) = profile(&points_b(ob, kind, cb, s * prior, t, r), step)?;
            let nb = prof_b.len();
            let hb = highpass(&prof_b, win);
            let mut best = (f64::INFINITY, 0isize, 0.0f64);
            let mut all = Vec::new();
            for o in -(nb as isize) + 1..na as isize {
                let (a0, a1) = (o.max(0) as usize, ((o + nb as isize) as usize).min(na));
                if a1 <= a0 || ((a1 - a0) as f64) < MIN_OVERLAP * na as f64 {
                    continue;
                }
                let x = &ha[a0..a1];
                let y = &hb[(a0 as isize - o) as usize..(a1 as isize - o) as usize];
                let n = x.len() as f64;
                let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
                let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
                for (a, b) in x.iter().zip(y) {
                    let (a, b) = (a - mx, b - my);
                    sxy += a * b;
                    sxx += a * a;
                    syy += b * b;
                }
                let den = (sxx * syy).sqrt();
                if den <= 0.0 {
                    continue;
                }
                let cost = 1.0 - sxy / den;
                let pan = ga0 + o as f64 * step - gb0;
                all.push((pan as f32, cost as f32));
                if cost < best.0 {
                    best = (cost, o, (a1 - a0) as f64 / na as f64);
                }
            }
            if !best.0.is_finite() {
                return None;
            }
            let o = best.1;
            let (a0, a1) = (o.max(0) as usize, ((o + nb as isize) as usize).min(na));
            let diff: Vec<f64> = (a0..a1).map(|i| prof_a[i] - prof_b[(i as isize - o) as usize]).collect();
            Some(Placement {
                s,
                tilt: t,
                roll: r,
                pan: ga0 + o as f64 * step - gb0,
                dtilt: super::img::median(&diff),
                cost: best.0,
                overlap: best.2,
                all,
            })
        })
        .collect();
    let best = placements.iter().min_by(|a, b| a.cost.total_cmp(&b.cost)).ok_or(AlignRefusal::Overlap { share: 0.0 })?;
    let alt = placements
        .iter()
        .flat_map(|p| p.all.iter())
        .filter(|(pan, _)| (*pan as f64 - best.pan).abs() > 0.10 * az_range)
        .map(|(_, c)| *c as f64)
        .fold(f64::INFINITY, f64::min);

    let mut edges = Vec::new();
    let on_edge = |v: f64, g: &[f64]| g.len() > 1 && (v == g[0] || v == g[g.len() - 1]);
    if on_edge(best.s, &grid.scales) {
        edges.push("scale".to_string());
    }
    if on_edge(best.tilt, &grid.tilts) {
        edges.push("tilt".to_string());
    }
    if on_edge(best.roll, &grid.rolls) {
        edges.push("roll".to_string());
    }
    let start = Start {
        scale: best.s as f32,
        tilt_deg: matches!(kind, Kind::Rotation { .. }).then(|| (best.tilt + best.dtilt).to_degrees() as f32),
        roll_deg: best.roll.to_degrees() as f32,
        pan: match kind {
            Kind::Rotation { .. } => best.pan.to_degrees() as f32,
            Kind::Planar => best.pan as f32,
        },
        dtilt: best.dtilt as f32,
        outline_ncc: (1.0 - best.cost) as f32,
        alt_ncc: (1.0 - alt) as f32,
        uniqueness: if alt.is_finite() && alt > 0.0 { (best.cost / alt) as f32 } else { 0.0 },
        overlap: best.overlap as f32,
        grid_tilt: best.tilt,
        grid_roll: best.roll,
        pan_raw: best.pan,
        dtilt_raw: best.dtilt,
    };
    if !edges.is_empty() {
        return Err(AlignRefusal::SearchEdge { params: edges, start: Box::new(start) });
    }
    if 1.0 - best.cost < 0.8 {
        return Err(AlignRefusal::OutlineDissimilar { ncc: (1.0 - best.cost) as f32, start: Box::new(start) });
    }
    if alt.is_finite() && best.cost > 0.5 * alt {
        return Err(AlignRefusal::NotUnique { best: best.cost as f32, alt: alt as f32, start: Box::new(start) });
    }
    Ok(start)
}

/// The start as a model with no radial term (`r4_align` step 1.4): the
/// coarse rotation, read straight into the model's own parameters — the
/// prototype fits the same thing by least squares on the outline points,
/// which with the radial terms at zero reproduces it exactly.
///
/// `base` is the model with every parameter at zero, carrying the frames'
/// centres, half diagonals and focal priors.
pub(crate) fn seed(start: &Start, base: &Model, prior: f64) -> Model {
    let mut m = *base;
    let s = start.scale as f64 * if matches!(base.kind, Kind::Planar) { prior } else { 1.0 };
    match base.kind {
        Kind::Rotation { .. } => {
            // B ray → A ray: Rx(dtilt) · Ry(pan) · Rx(tilt) · Rz(roll); the
            // model turns A's ray into B's, so it is the transpose.
            let r = mat_mul(&mat_mul(&rx(start.dtilt_raw), &ry(start.pan_raw)), &mat_mul(&rx(start.grid_tilt), &rz(start.grid_roll)));
            let v = rotvec(&transpose(&r));
            m.p = [v[0], v[1], v[2], s.ln(), 0.0, 0.0];
        }
        Kind::Planar => {
            // Q = cb + s R(roll) ((P − ca) − (pan, −dtilt)).
            let (sn, c) = start.grid_roll.sin_cos();
            let (u, v) = (start.pan_raw, -start.dtilt_raw);
            let shift = [-s * (c * u - sn * v), -s * (sn * u + c * v)];
            m.p = [shift[0], shift[1], start.grid_roll, s.ln(), 0.0, 0.0];
        }
    }
    m
}

//! The refinement (Block 1, steps 2–4): tiles of A matched in B under the
//! current model, each giving a correspondence and a 2 × 2 information
//! matrix from the curvature of its NCC surface; a robust least-squares fit
//! of the model to them; the coarse-to-fine schedule, the final multi-scale
//! fit, the radial-term choice by BIC and the uncertainty of the mapping
//! (`r4_align.tiles`, `fit_p`, `run_fit`, `final_fit`, `map_sigma`;
//! `r4_lib.ncc_shift_info`).
//!
//! Why not `stack::align::solve` for this stage: it solves a free affine plus
//! a smooth local field between two frames of one size by gradient descent
//! on log luma. The contract's model is a camera rotation, a focal ratio and
//! one radial term per lens, fitted to tile matches that each say which
//! direction they constrain — a free affine would absorb what the tiers must
//! measure (a moved viewpoint), and the local field would hide it outright.

use rayon::prelude::*;

use super::img::{bandpass, Plane};
use super::model::{eig_sym, pinv_sym, solve, Kind, Model};
use super::report::{LevelLog, Spread};

/// One refinement stage: a bin of the working copy, and a tile size and a
/// search radius in that bin's px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stage {
    pub bin: usize,
    pub tile: usize,
    pub search: usize,
}

/// The four refinement bins for a working copy whose long edge is `long`
/// px: the coarsest puts the copy at about 598 px wide (the prototype's
/// bin 8 of half resolution on a 9568 px frame), each next one half that,
/// none finer than the copy itself.
pub(crate) fn bins(long: usize) -> [usize; 4] {
    let b0 = ((long as f64 / 598.0).round() as usize).max(1);
    [b0, (b0 / 2).max(1), (b0 / 4).max(1), (b0 / 8).max(1)]
}

/// The prototype's schedule (`SCHED`): three ever-narrower wide searches at
/// the coarsest bin (capture range ±48 coarse px), then two at each finer
/// bin; tiles of 32, 48, 64 and 96 px of their bin.
pub(crate) fn schedule(b: [usize; 4]) -> Vec<Stage> {
    let s = |bin, tile, search| Stage { bin, tile, search };
    vec![s(b[0], 32, 48), s(b[0], 32, 24), s(b[0], 32, 12), s(b[1], 48, 16), s(b[1], 48, 8), s(b[2], 64, 8), s(b[2], 64, 6), s(b[3], 96, 6)]
}

/// The final multi-scale fit's levels (`FINAL_LEVELS`), one per distinct
/// bin: where a small copy makes two bins one, the first (smaller-tile) row
/// is kept — the same pixels measured twice would count twice.
pub(crate) fn final_stages(b: [usize; 4]) -> Vec<Stage> {
    let mut out: Vec<Stage> = Vec::new();
    for (bin, tile) in [(b[0], 32), (b[1], 48), (b[2], 64), (b[3], 96)] {
        if !out.iter().any(|s| s.bin == bin) {
            out.push(Stage { bin, tile, search: 6 });
        }
    }
    out
}

/// A's working luminance band-passed, and B's working luminance, at each
/// bin a schedule uses.
pub(crate) struct Pyr {
    levels: Vec<(usize, Plane, Plane)>,
}

/// The tiles' band-pass, DoG 1/4 px of their bin (the prototype's `s1, s2`).
const BAND: (f32, f32) = (1.0, 4.0);

impl Pyr {
    pub fn new(a: &Plane, b: &Plane, bins: &[usize]) -> Pyr {
        let mut levels: Vec<(usize, Plane, Plane)> = Vec::new();
        for &f in bins {
            if !levels.iter().any(|l| l.0 == f) {
                levels.push((f, bandpass(&a.bin(f), BAND.0, BAND.1), b.bin(f)));
            }
        }
        Pyr { levels }
    }

    fn at(&self, f: usize) -> (&Plane, &Plane) {
        let l = self.levels.iter().find(|l| l.0 == f).expect("a bin the pyramid was built for");
        (&l.1, &l.2)
    }
}

/// One tile's measurement: its centre `p` in A (working px), the point `q`
/// it was found at in B, its NCC peak, and `m` = Lᵀ of its normalised 2 × 2
/// information matrix `W = L Lᵀ` (strong direction weight 1), so `m · e` is
/// a residual `e` along the directions the tile constrains.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tile {
    pub p: [f64; 2],
    pub q: [f64; 2],
    pub peak: f64,
    pub m: [[f64; 2]; 2],
    pub bin: usize,
}

/// The NCC of template `a` (`t × t`) at every offset of the window `b`
/// (`(t + 2s)²`, row-major), OpenCV's `TM_CCOEFF_NORMED`: `(2s + 1)²` values,
/// offset (0, 0) first, row-major.
pub(crate) fn ncc_surface(a: &[f32], t: usize, b: &[f32], s: usize) -> Vec<f32> {
    let bw = t + 2 * s;
    let n = (t * t) as f64;
    let am = a.iter().map(|&v| v as f64).sum::<f64>() / n;
    let ac: Vec<f64> = a.iter().map(|&v| v as f64 - am).collect();
    let saa: f64 = ac.iter().map(|v| v * v).sum();
    // Integral images of the window for its per-offset sums.
    let mut i1 = vec![0f64; (bw + 1) * (bw + 1)];
    let mut i2 = vec![0f64; (bw + 1) * (bw + 1)];
    for y in 0..bw {
        let (mut r1, mut r2) = (0.0, 0.0);
        for x in 0..bw {
            let v = b[y * bw + x] as f64;
            r1 += v;
            r2 += v * v;
            i1[(y + 1) * (bw + 1) + x + 1] = i1[y * (bw + 1) + x + 1] + r1;
            i2[(y + 1) * (bw + 1) + x + 1] = i2[y * (bw + 1) + x + 1] + r2;
        }
    }
    let rect = |i: &[f64], x: usize, y: usize| i[(y + t) * (bw + 1) + x + t] - i[y * (bw + 1) + x + t] - i[(y + t) * (bw + 1) + x] + i[y * (bw + 1) + x];
    let side = 2 * s + 1;
    let mut out = vec![0f32; side * side];
    for oy in 0..side {
        for ox in 0..side {
            let mut num = 0.0f64;
            for y in 0..t {
                let row = &b[(oy + y) * bw + ox..][..t];
                let arow = &ac[y * t..][..t];
                num += arow.iter().zip(row).map(|(p, q)| p * *q as f64).sum::<f64>();
            }
            let (s1, s2) = (rect(&i1, ox, oy), rect(&i2, ox, oy));
            let sbb = (s2 - s1 * s1 / n).max(0.0);
            let den = (saa * sbb).sqrt();
            out[oy * side + ox] = if den > 0.0 { (num / den) as f32 } else { 0.0 };
        }
    }
    out
}

fn argmax(r: &[f32]) -> (usize, f32) {
    r.iter().enumerate().fold((0, f32::MIN), |b, (i, &v)| if v > b.1 { (i, v) } else { b })
}

/// The shift of the NCC peak with its information matrix
/// (`r4_lib.ncc_shift_info`): the negative Hessian of the surface at the
/// peak, eigenvalues clipped at 0, and a Newton step inside the constrained
/// subspace clipped to ±1 px. Along a straight edge one eigenvalue is about
/// 0, so such a tile constrains only the normal direction. `(dx, dy, peak,
/// W, at_edge)`.
pub(crate) fn shift_info(r: &[f32], s: usize) -> (f64, f64, f64, [[f64; 2]; 2], bool) {
    let side = 2 * s + 1;
    let (i, pk) = argmax(r);
    let (x, y) = (i % side, i / side);
    if !(x > 0 && x + 1 < side && y > 0 && y + 1 < side) {
        return (0.0, 0.0, pk as f64, [[0.0; 2]; 2], true);
    }
    let at = |x: usize, y: usize| r[y * side + x] as f64;
    let rxx = at(x - 1, y) - 2.0 * at(x, y) + at(x + 1, y);
    let ryy = at(x, y - 1) - 2.0 * at(x, y) + at(x, y + 1);
    let rxy = 0.25 * (at(x + 1, y + 1) - at(x - 1, y + 1) - at(x + 1, y - 1) + at(x - 1, y - 1));
    let (gx, gy) = (0.5 * (at(x + 1, y) - at(x - 1, y)), 0.5 * (at(x, y + 1) - at(x, y - 1)));
    let (ev, v) = eig_sym(&[-rxx, -rxy, -rxy, -ryy], 2);
    let ev = [ev[0].max(0.0), ev[1].max(0.0)];
    let mut w = [[0.0; 2]; 2];
    let mut d = [0.0; 2];
    for k in 0..2 {
        let col = [v[k], v[2 + k]];
        for a in 0..2 {
            for b in 0..2 {
                w[a][b] += col[a] * ev[k] * col[b];
            }
        }
        if ev[k] > 1e-6 {
            let proj = (col[0] * gx + col[1] * gy) / ev[k];
            d[0] += col[0] * proj;
            d[1] += col[1] * proj;
        }
    }
    let d = [d[0].clamp(-1.0, 1.0), d[1].clamp(-1.0, 1.0)];
    (x as f64 + d[0] - s as f64, y as f64 + d[1] - s as f64, pk as f64, w, false)
}

/// The prototype's per-axis parabolic peak (`r3_lib.ncc_peak`), for the
/// similarity maps: `(peak, dx, dy, at_edge)`.
pub(crate) fn peak_parabolic(r: &[f32], s: usize) -> (f64, f64, f64, bool) {
    let side = 2 * s + 1;
    let (i, pk) = argmax(r);
    let (x, y) = (i % side, i / side);
    let at = |x: usize, y: usize| r[y * side + x] as f64;
    let mut dx = 0.0;
    if x > 0 && x + 1 < side {
        let den = at(x - 1, y) - 2.0 * at(x, y) + at(x + 1, y);
        if den < 0.0 {
            dx = 0.5 * (at(x - 1, y) - at(x + 1, y)) / den;
        }
    }
    let mut dy = 0.0;
    if y > 0 && y + 1 < side {
        let den = at(x, y - 1) - 2.0 * at(x, y) + at(x, y + 1);
        if den < 0.0 {
            dy = 0.5 * (at(x, y - 1) - at(x, y + 1)) / den;
        }
    }
    let edge = x == 0 || y == 0 || x + 1 == side || y + 1 == side;
    (pk as f64, x as f64 + dx - s as f64, y as f64 + dy - s as f64, edge)
}

/// `allow` (on A's working copy, `aw × ah`) as a mask of the bin-`f` grid:
/// a level pixel is allowed when any working pixel under it is.
fn allow_at(allow: &[bool], aw: usize, ah: usize, f: usize) -> Plane {
    Plane::new(aw, ah, allow.iter().map(|&a| if a { 1.0 } else { 0.0 }).collect()).bin(f)
}

/// Every tile of `stage` whose central half touches `allow`, matched in B
/// under `model` (`r4_align.tiles`): B is binned, read onto A's grid of the
/// bin through the model (bilinear; a pixel within one level px of B's edge
/// counts as no data), band-passed like A; a tile is used when 90 % of its
/// search window has data, its peak is inside the search, and it constrains
/// some direction.
pub(crate) fn measure(pyr: &Pyr, stage: Stage, model: &Model, allow: &[bool], aw: usize, ah: usize) -> Vec<Tile> {
    let Stage { bin, tile, search } = stage;
    let (aa, bb) = pyr.at(bin);
    let (w, h) = (aa.w, aa.h);
    let f = bin as f64;
    let warped: Vec<Option<f32>> = (0..w * h)
        .into_par_iter()
        .map(|k| {
            let q = model.map((((k % w) as f64) + 0.5) * f, (((k / w) as f64) + 0.5) * f);
            let (u, v) = (q[0] / f - 0.5, q[1] / f - 0.5);
            if !(u >= 1.0 && v >= 1.0 && u <= bb.w as f64 - 2.0 && v <= bb.h as f64 - 2.0) {
                return None;
            }
            bb.sample(q[0] / f, q[1] / f)
        })
        .collect();
    let n_valid = warped.iter().filter(|v| v.is_some()).count();
    if n_valid == 0 {
        return Vec::new();
    }
    let fill = warped.iter().flatten().map(|&v| v as f64).sum::<f64>() / n_valid as f64;
    let bp = &bandpass(&Plane::new(w, h, warped.iter().map(|v| v.unwrap_or(fill as f32)).collect()), BAND.0, BAND.1);
    let al = allow_at(allow, aw, ah, bin);
    let st = (tile / 2).max(1);
    if h < tile + 2 * search + 1 || w < tile + 2 * search + 1 || al.w < w || al.h < h {
        return Vec::new();
    }
    let ys: Vec<usize> = (search..h - tile - search).step_by(st).collect();
    let xs: Vec<usize> = (search..w - tile - search).step_by(st).collect();
    let spots: Vec<(usize, usize)> = ys.iter().flat_map(|&y| xs.iter().map(move |&x| (x, y))).collect();
    spots
        .par_iter()
        .filter_map(|&(x0, y0)| {
            let central = (y0 + tile / 4..y0 + 3 * tile / 4).any(|y| (x0 + tile / 4..x0 + 3 * tile / 4).any(|x| al.at(x, y) > 0.0));
            if !central {
                return None;
            }
            let ws = tile + 2 * search;
            let (wx, wy) = (x0 - search, y0 - search);
            let valid = (wy..wy + ws).map(|y| (wx..wx + ws).filter(|&x| warped[y * w + x].is_some()).count()).sum::<usize>();
            if (valid as f64) < 0.9 * (ws * ws) as f64 {
                return None;
            }
            let a: Vec<f32> = (y0..y0 + tile).flat_map(|y| (x0..x0 + tile).map(move |x| aa.at(x, y))).collect();
            let b: Vec<f32> = (wy..wy + ws).flat_map(|y| (wx..wx + ws).map(move |x| bp.at(x, y))).collect();
            if !(a.iter().all(|v| v.is_finite()) && b.iter().all(|v| v.is_finite())) {
                return None;
            }
            let am = a.iter().sum::<f32>() / a.len() as f32;
            if a.iter().all(|&v| v == am) {
                return None;
            }
            let r = ncc_surface(&a, tile, &b, search);
            let (dx, dy, pk, wm, edge) = shift_info(&r, search);
            let (ev, v) = eig_sym(&[wm[0][0], wm[0][1], wm[1][0], wm[1][1]], 2);
            let top = ev[1];
            if edge || top <= 0.0 {
                return None;
            }
            // m = Lᵀ of W / top: rows are sqrt(eigenvalue) · eigenvector.
            let m = [0, 1].map(|k| {
                let s = (ev[k].max(0.0) / top).sqrt();
                [s * v[k], s * v[2 + k]]
            });
            let p = [(x0 as f64 + tile as f64 / 2.0) * f, (y0 as f64 + tile as f64 / 2.0) * f];
            let q = model.map(p[0] + dx * f, p[1] + dy * f);
            Some(Tile { p, q, peak: pk, m, bin })
        })
        .collect()
}

/// Which radial terms are free, and whether B's is tied to A's (same lens,
/// same focal length).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Free {
    pub ka: bool,
    pub kb: bool,
    pub tie: bool,
}

/// A finished fit: the model, the robust cost, the raw residuals at the
/// solution, the Jacobian scaled by the robust loss (scipy's `jac`), and the
/// number of free parameters.
pub(crate) struct Fit {
    pub model: Model,
    pub cost: f64,
    pub fun: Vec<f64>,
    pub jac: Vec<f64>,
    pub m: usize,
    pub free: Free,
}

fn pack(model: &Model, free: Free) -> Vec<f64> {
    let mut q = model.p[..4].to_vec();
    if free.ka {
        q.push(model.p[4]);
    }
    if free.kb && !free.tie {
        q.push(model.p[5]);
    }
    q
}

fn unpack(q: &[f64], base: &Model, free: Free) -> Model {
    let mut m = *base;
    m.p[..4].copy_from_slice(&q[..4]);
    let mut i = 4;
    if free.ka {
        m.p[4] = q[i];
        i += 1;
    }
    if free.tie {
        m.p[5] = m.p[4];
    } else if free.kb {
        m.p[5] = q[i];
    }
    m
}

/// The finite-difference step of each packed parameter.
fn steps(kind: Kind, m: usize) -> Vec<f64> {
    (0..m)
        .map(|i| match (kind, i) {
            (Kind::Planar, 0 | 1) => 1e-4,
            (_, 0..=3) => 1e-7,
            _ => 1e-6,
        })
        .collect()
}

/// Per tile: `m · (pred − q)` times `sqrt(w)`.
fn residuals(model: &Model, tiles: &[Tile], w: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(tiles.len() * 2);
    for (t, &wt) in tiles.iter().zip(w) {
        let pr = model.map(t.p[0], t.p[1]);
        let e = [pr[0] - t.q[0], pr[1] - t.q[1]];
        let s = wt.sqrt();
        out.push((t.m[0][0] * e[0] + t.m[0][1] * e[1]) * s);
        out.push((t.m[1][0] * e[0] + t.m[1][1] * e[1]) * s);
    }
    out
}

/// The robust loss's scale, px (scipy `f_scale`).
const F_SCALE: f64 = 3.0;

/// scipy's soft-L1 cost `Σ C² (sqrt(1 + (f/C)²) − 1)`, or half the plain
/// sum of squares.
fn cost_of(f: &[f64], robust: bool) -> f64 {
    if robust {
        f.iter().map(|v| F_SCALE * F_SCALE * ((1.0 + (v / F_SCALE).powi(2)).sqrt() - 1.0)).sum()
    } else {
        0.5 * f.iter().map(|v| v * v).sum::<f64>()
    }
}

fn jacobian(q: &[f64], base: &Model, free: Free, tiles: &[Tile], w: &[f64], f0: &[f64]) -> Vec<f64> {
    let m = q.len();
    let n = f0.len();
    let h = steps(base.kind, m);
    let cols: Vec<Vec<f64>> = (0..m)
        .into_par_iter()
        .map(|j| {
            let mut qq = q.to_vec();
            qq[j] += h[j];
            let f1 = residuals(&unpack(&qq, base, free), tiles, w);
            f1.iter().zip(f0).map(|(a, b)| (a - b) / h[j]).collect()
        })
        .collect();
    let mut jac = vec![0.0; n * m];
    for (j, col) in cols.iter().enumerate() {
        for i in 0..n {
            jac[i * m + j] = col[i];
        }
    }
    jac
}

/// The Jacobian and residuals scaled for the soft-L1 loss the way scipy's
/// `least_squares` scales them, so a Gauss–Newton step on them is the
/// robust problem's step: `J · (1 + z)^(-3/4)`, `f · (1 + z)^(1/4)`,
/// `z = (f / C)²`.
fn robust_scale(jac: &[f64], f: &[f64], m: usize, robust: bool) -> (Vec<f64>, Vec<f64>) {
    if !robust {
        return (jac.to_vec(), f.to_vec());
    }
    let mut js = jac.to_vec();
    let mut fs = f.to_vec();
    for (i, v) in f.iter().enumerate() {
        let z = (v / F_SCALE).powi(2);
        let sj = (1.0 + z).powf(-0.75);
        for k in 0..m {
            js[i * m + k] *= sj;
        }
        fs[i] = v * (1.0 + z).powf(0.25);
    }
    (js, fs)
}

/// The model fitted to `tiles` with weights `w` from `start` by
/// Levenberg–Marquardt, soft-L1 (scale 3 px) when `robust`
/// (`scipy.optimize.least_squares(loss="soft_l1", f_scale=3.0)`).
pub(crate) fn fit(tiles: &[Tile], w: &[f64], start: &Model, free: Free, robust: bool) -> Fit {
    let mut q = pack(start, free);
    let m = q.len();
    let mut f = residuals(start, tiles, w);
    let mut cost = cost_of(&f, robust);
    let mut lambda = 1e-3;
    for _ in 0..200 {
        let jac = jacobian(&q, start, free, tiles, w, &f);
        let (js, fs) = robust_scale(&jac, &f, m, robust);
        let n = fs.len();
        let mut a = vec![0.0; m * m];
        let mut g = vec![0.0; m];
        for i in 0..n {
            for r in 0..m {
                g[r] += js[i * m + r] * fs[i];
                for c in 0..m {
                    a[r * m + c] += js[i * m + r] * js[i * m + c];
                }
            }
        }
        let mut improved = false;
        while lambda < 1e12 {
            let mut damped = a.clone();
            for k in 0..m {
                damped[k * m + k] += lambda * a[k * m + k].max(1e-12);
            }
            let Some(step) = solve(&damped, m, &g.iter().map(|v| -v).collect::<Vec<_>>()) else {
                lambda *= 10.0;
                continue;
            };
            let qn: Vec<f64> = q.iter().zip(&step).map(|(a, b)| a + b).collect();
            let fnew = residuals(&unpack(&qn, start, free), tiles, w);
            let cnew = cost_of(&fnew, robust);
            if cnew < cost {
                let gain = cost - cnew;
                q = qn;
                f = fnew;
                cost = cnew;
                lambda = (lambda / 3.0).max(1e-12);
                improved = gain > 1e-12 * cost.max(1e-300);
                break;
            }
            lambda *= 5.0;
        }
        if !improved {
            break;
        }
    }
    let model = unpack(&q, start, free);
    let jac = jacobian(&q, start, free, tiles, w, &f);
    let (js, _) = robust_scale(&jac, &f, m, robust);
    Fit { model, cost, fun: f, jac: js, m, free }
}

/// The weights of a level's tiles: peak², over bin² in the multi-scale fit
/// (a bin-f measurement is f times coarser).
pub(crate) fn weights(tiles: &[Tile], by_bin: bool) -> Vec<f64> {
    tiles.iter().map(|t| t.peak * t.peak / if by_bin { (t.bin * t.bin) as f64 } else { 1.0 }).collect()
}

/// Each tile's residual along its constrained direction(s) under `model`,
/// unweighted, working px.
pub(crate) fn along(model: &Model, tiles: &[Tile]) -> Vec<f64> {
    let r = residuals(model, tiles, &vec![1.0; tiles.len()]);
    r.chunks(2).map(|c| c[0].abs().max(c[1].abs())).collect()
}

pub(crate) fn spread(v: &[f64], k: f64) -> Spread {
    Spread { n: v.len(), median: (super::img::median(v) * k) as f32, p90: (super::img::quantile(v, 0.9) * k) as f32 }
}

/// The coarse-to-fine refinement (`run_fit`): each stage re-measures under
/// the model so far and refits on the tiles with a peak over 0.6. Fewer than
/// 12 such tiles at the first stage refuses (`Err` with the count); at a
/// later stage the previous fit is kept and the schedule stops there.
pub(crate) fn run(pyr: &Pyr, model: &Model, allow: &[bool], aw: usize, ah: usize, stages: &[Stage], free: Free) -> Result<(Model, Vec<LevelLog>), usize> {
    let mut model = *model;
    let mut log = Vec::new();
    for &st in stages {
        let all = measure(pyr, st, &model, allow, aw, ah);
        let good: Vec<Tile> = all.iter().copied().filter(|t| t.peak > 0.6).collect();
        let mut entry = LevelLog { bin: st.bin, tile: st.tile, search: st.search, tiles: all.len(), good: good.len(), residual: None };
        if good.len() < 12 {
            if log.is_empty() {
                return Err(good.len());
            }
            log.push(entry);
            break;
        }
        let f = fit(&good, &weights(&good, false), &model, free, true);
        model = f.model;
        entry.residual = Some(spread(&along(&model, &good), 1.0));
        log.push(entry);
    }
    Ok((model, log))
}

/// The final multi-scale fit (`final_fit`): every final level re-measured
/// under the current model and fitted together (weight peak² / bin²),
/// `iters` times. Returns the fit, its tiles and their residuals.
#[allow(clippy::too_many_arguments)]
pub(crate) fn final_fit(pyr: &Pyr, model: &Model, allow: &[bool], aw: usize, ah: usize, stages: &[Stage], free: Free, iters: usize) -> Option<(Fit, Vec<Tile>, Vec<f64>)> {
    let mut model = *model;
    let mut last = None;
    for _ in 0..iters {
        let tiles: Vec<Tile> = stages.iter().flat_map(|&st| measure(pyr, st, &model, allow, aw, ah)).filter(|t| t.peak > 0.6).collect();
        if tiles.len() < 3 {
            return None;
        }
        let f = fit(&tiles, &weights(&tiles, true), &model, free, true);
        model = f.model;
        last = Some((f, tiles));
    }
    let (f, tiles) = last?;
    let e = along(&f.model, &tiles);
    Some((f, tiles, e))
}

/// BIC of a fit, `n ln(RSS / n) + m ln n` with RSS = 2 × the robust cost.
pub(crate) fn bic(f: &Fit) -> f64 {
    let n = f.fun.len() as f64;
    n * (2.0 * f.cost / n).max(1e-300).ln() + f.m as f64 * n.ln()
}

/// The 1-sigma displacement of the mapping at each of `pts` (working px),
/// propagated from the full covariance of the free parameters, correlations
/// included (`map_sigma`): `C = pinv(JᵀJ) · Σf² / dof`.
pub(crate) fn sigma(f: &Fit, pts: &[[f64; 2]]) -> Vec<f64> {
    let m = f.m;
    let n = f.fun.len();
    let dof = n.saturating_sub(m).max(1) as f64;
    let s2 = f.fun.iter().map(|v| v * v).sum::<f64>() / dof;
    let mut jtj = vec![0.0; m * m];
    for i in 0..n {
        for r in 0..m {
            for c in 0..m {
                jtj[r * m + c] += f.jac[i * m + r] * f.jac[i * m + c];
            }
        }
    }
    let cov: Vec<f64> = pinv_sym(&jtj, m).iter().map(|v| v * s2).collect();
    let q = pack(&f.model, f.free);
    let base: Vec<[f64; 2]> = pts.iter().map(|p| f.model.map(p[0], p[1])).collect();
    let dq: Vec<f64> = (0..m).map(|i| if i < 4 { 1e-6 } else { 1e-5 }).collect();
    let moved: Vec<Vec<[f64; 2]>> = (0..m)
        .map(|i| {
            let mut qq = q.clone();
            qq[i] += dq[i];
            let mm = unpack(&qq, &f.model, f.free);
            pts.iter().map(|p| mm.map(p[0], p[1])).collect()
        })
        .collect();
    (0..pts.len())
        .map(|k| {
            let jm: Vec<[f64; 2]> = (0..m).map(|i| [(moved[i][k][0] - base[k][0]) / dq[i], (moved[i][k][1] - base[k][1]) / dq[i]]).collect();
            let mut c = [[0.0; 2]; 2];
            for a in 0..2 {
                for b in 0..2 {
                    for i in 0..m {
                        for j in 0..m {
                            c[a][b] += jm[i][a] * cov[i * m + j] * jm[j][b];
                        }
                    }
                }
            }
            let (ev, _) = eig_sym(&[c[0][0], c[0][1], c[1][0], c[1][1]], 2);
            ev[1].max(0.0).sqrt()
        })
        .collect()
}

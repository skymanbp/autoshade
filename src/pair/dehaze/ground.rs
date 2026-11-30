//! A ground cut's haze per pixel (the dehaze's module docs, "Each placed
//! pixel takes the haze of its own surface"). Two SURFACES carry haze: what
//! stands nearer than the plane ([`STANDING`]) and the plane itself
//! ([`PLANE`]). A cell carries the haze of the surfaces it has a value for —
//! its own, or the mean of the nearest ring of cells that have one
//! ([`fill_rings`]); each pixel is read as standing or plane from its own
//! half-resolution pixel, and a pixel on an edge between the two surfaces
//! takes the mix of their hazes by where its dark channel lies between the
//! two surfaces' levels ([`field`]).

use rayon::prelude::*;

use super::super::grain::NoiseModel;
use super::super::pixel::lin;
use super::super::types::Frame;
use super::CELL;

/// The surface of what stands nearer than the plane, and of the plane.
pub(super) const STANDING: usize = 0;
pub(super) const PLANE: usize = 1;

/// Each cell's haze per surface: a cell with a value of its own (`own`)
/// keeps it; a `ground` cell without one takes, per surface, the mean of the
/// cells with a value of that surface on the nearest ring (8-neighbours, ring
/// by ring outward) that holds any value; other cells keep `own`.
pub(super) fn fill_rings(own: &[[Option<f32>; 2]], ground: &[bool], cw: usize, ch: usize) -> Vec<[Option<f32>; 2]> {
    let has = |q: usize| own[q].iter().any(Option::is_some);
    if !(0..cw * ch).any(has) {
        return own.to_vec();
    }
    (0..cw * ch)
        .into_par_iter()
        .map(|q| {
            if has(q) || !ground[q] {
                return own[q];
            }
            let (i, j) = ((q % cw) as i64, (q / cw) as i64);
            for r in 1..=cw.max(ch) as i64 {
                let (mut sum, mut n) = ([0.0f64; 2], [0usize; 2]);
                for dj in -r..=r {
                    for di in -r..=r {
                        if di.abs() != r && dj.abs() != r {
                            continue;
                        }
                        let (ii, jj) = (i + di, j + dj);
                        if ii < 0 || jj < 0 || ii >= cw as i64 || jj >= ch as i64 {
                            continue;
                        }
                        for (s, v) in own[jj as usize * cw + ii as usize].iter().enumerate() {
                            if let Some(v) = v {
                                sum[s] += f64::from(*v);
                                n[s] += 1;
                            }
                        }
                    }
                }
                if n[0] + n[1] > 0 {
                    return [0, 1].map(|s| (n[s] > 0).then(|| (sum[s] / n[s] as f64) as f32));
                }
            }
            own[q]
        })
        .collect()
}

/// What the per-pixel read needs: B on A's frame (`b`, valid where `b_ok`),
/// the placement, the airlight per column, B's noise and the noise margin's
/// k, the plane's haze at a row and the row it is clamped at (`y0 + 1`).
pub(super) struct Surfaces<'a> {
    pub b: &'a Frame,
    pub b_ok: &'a [bool],
    pub placed: &'a [f32],
    pub airlight: &'a [[f32; 3]],
    pub noise: &'a NoiseModel,
    pub k: f32,
    pub plane: &'a (dyn Fn(f64) -> f32 + Sync),
    pub clamp_row: f64,
}

impl Surfaces<'_> {
    /// The top-left pixel of the 2 × 2 quad holding `(x, y)`, inside the frame.
    fn quad(&self, x: usize, y: usize) -> (usize, usize) {
        ((x & !1).min(self.b.w.saturating_sub(2)), (y & !1).min(self.b.h.saturating_sub(2)))
    }

    /// The quad's four pixel indices.
    fn quad_px(&self, x: usize, y: usize) -> [usize; 4] {
        let (qx, qy, w) = (self.quad(x, y).0, self.quad(x, y).1, self.b.w);
        [qy * w + qx, qy * w + qx + 1, (qy + 1) * w + qx, (qy + 1) * w + qx + 1]
    }

    /// The pixel's half-resolution pixel: B's 2 × 2 mean (linear), or the
    /// pixel itself where its quad is not all valid.
    fn half(&self, x: usize, y: usize) -> [f32; 3] {
        let ks = self.quad_px(x, y);
        if !ks.iter().all(|&k| self.b_ok[k]) {
            return lin(self.b.px[y * self.b.w + x]);
        }
        let mut m = [0.0f32; 3];
        for &k in &ks {
            for (acc, v) in m.iter_mut().zip(lin(self.b.px[k])) {
                *acc += v / 4.0;
            }
        }
        m
    }

    /// The dark channel `min_c I_c / A_c` of `i` at column `x`.
    fn dark(&self, i: [f32; 3], x: usize) -> f32 {
        (0..3).map(|c| i[c] / self.airlight[x][c].max(1e-12)).fold(f32::INFINITY, f32::min)
    }

    /// The cell's standing test read at the pixel: above the rows where the
    /// plane is clamped, or its half-resolution pixel `i`, raised by the
    /// noise margin, under the plane's haze alone at its row.
    fn stands(&self, i: [f32; 3], x: usize, y: usize) -> bool {
        let raised = (0..3).map(|c| (i[c] + self.k * self.noise.sigma(c, i[c])) / self.airlight[x][c].max(1e-12)).fold(f32::INFINITY, f32::min);
        y as f64 <= self.clamp_row || raised < (self.plane)(y as f64)
    }
}

/// Per cell and surface, over the cell's placed ground pixels (those whose
/// quad is all placed at ≥ 0.5 and valid): how many, and their mean dark
/// channel.
pub(super) fn levels(s: &Surfaces<'_>, cw: usize, ch: usize) -> Vec<[(f32, f32); 2]> {
    let (w, h) = (s.b.w, s.b.h);
    (0..cw * ch)
        .into_par_iter()
        .map(|q| {
            let (i, j) = (q % cw, q / cw);
            let (mut n, mut sum) = ([0.0f32; 2], [0.0f32; 2]);
            for y in j * CELL..((j + 1) * CELL).min(h) {
                for x in i * CELL..((i + 1) * CELL).min(w) {
                    if !s.quad_px(x, y).iter().all(|&k| s.b_ok[k] && s.placed[k] >= 0.5) {
                        continue;
                    }
                    let px = s.half(x, y);
                    let kind = if s.stands(px, x, y) { STANDING } else { PLANE };
                    n[kind] += 1.0;
                    sum[kind] += s.dark(px, x);
                }
            }
            [0, 1].map(|k| (n[k], if n[k] > 0.0 { sum[k] / n[k] } else { 0.0 }))
        })
        .collect()
}

/// The haze at every placed pixel (0 elsewhere), A's frame: over the
/// pixel's four bilinear cells (the weights of
/// [`super::super::pixel::cell_bilinear`]), each surface's haze is the
/// weighted mean over the cells that carry a value of it (`vals`), and its
/// level the weighted mean of the cells' levels (`lv`) by their pixel
/// counts. With both surfaces and the plane's level above the standing
/// one's, the pixel's share of plane `α` is where its own dark channel lies
/// between the two levels (clamped to 0..1) and its haze `h_s + α·(h_p −
/// h_s)`; with both surfaces and no such levels, the haze of the surface the
/// pixel reads as; with one surface, its haze; with none, 0.
pub(super) fn field(s: &Surfaces<'_>, vals: &[[Option<f32>; 2]], lv: &[[(f32, f32); 2]], cw: usize, ch: usize) -> Vec<f32> {
    let (w, h) = (s.b.w, s.b.h);
    let cell = CELL as f32;
    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let fy = ((y as f32 + 0.5) / cell - 0.5).clamp(0.0, (ch - 1) as f32);
        let iy = (fy as usize).min(ch.saturating_sub(2));
        let ty = fy - iy as f32;
        for (x, v) in row.iter_mut().enumerate() {
            if s.placed[y * w + x] <= 0.0 {
                continue;
            }
            let fx = ((x as f32 + 0.5) / cell - 0.5).clamp(0.0, (cw - 1) as f32);
            let ix = (fx as usize).min(cw.saturating_sub(2));
            let tx = fx - ix as f32;
            let four = [(ix, iy, (1.0 - tx) * (1.0 - ty)), (ix + 1, iy, tx * (1.0 - ty)), (ix, iy + 1, (1.0 - tx) * ty), (ix + 1, iy + 1, tx * ty)];
            let (mut hz, mut hw, mut lz, mut lw) = ([0.0f32; 2], [0.0f32; 2], [0.0f32; 2], [0.0f32; 2]);
            for &(i, j, wt) in &four {
                let q = j.min(ch - 1) * cw + i.min(cw - 1);
                for k in 0..2 {
                    if let Some(val) = vals[q][k] {
                        hz[k] += wt * val;
                        hw[k] += wt;
                    }
                    lz[k] += wt * lv[q][k].0 * lv[q][k].1;
                    lw[k] += wt * lv[q][k].0;
                }
            }
            let has = |k: usize| hw[k] > 0.0;
            let haze = |k: usize| hz[k] / hw[k];
            *v = match (has(STANDING), has(PLANE)) {
                (true, true) => {
                    let px = s.half(x, y);
                    let (ls, lp) = (lz[STANDING] / lw[STANDING].max(f32::MIN_POSITIVE), lz[PLANE] / lw[PLANE].max(f32::MIN_POSITIVE));
                    if lw[STANDING] > 0.0 && lw[PLANE] > 0.0 && lp > ls {
                        let alpha = ((s.dark(px, x) - ls) / (lp - ls)).clamp(0.0, 1.0);
                        haze(STANDING) + alpha * (haze(PLANE) - haze(STANDING))
                    } else if s.stands(px, x, y) {
                        haze(STANDING)
                    } else {
                        haze(PLANE)
                    }
                }
                (true, false) => haze(STANDING),
                (false, true) => haze(PLANE),
                (false, false) => 0.0,
            };
        }
    });
    out
}

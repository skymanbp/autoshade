//! Match grain (contract Block 4, `r4_grain.py` / `r3_grain.py`): measure the
//! grain of A's own region of the same kind as a function of brightness and
//! spatial band, and synthesise to that measurement over the placed area.
//! A's region is read from A's own light and kept off its rim
//! ([`super::edge::a_region`], the script's night ground), and A's own lights
//! (the light block's list) are left out of both sides' statistics within
//! 40 px of a 9568 px frame. Read from the segmenter's mask instead, the
//! brightest bins filled with tiles straddling the skyline, whose 4–16 px
//! amplitude is A's edge, not its grain: the target's top bin rose to 3× its
//! first (the script's 1.5×) and the band 8–16 px noise added there showed
//! as a lattice of blotches under the far horizon.
//!
//! All of it is in LINEAR light ([`lin`]): the signal-dependent grain model
//! lives where raw noise does. Only [`GrainReport`]'s single ratio is taken on
//! sRGB-ENCODED luma, as that type defines grain.
//!
//! **Measurement** (one estimator everywhere): five Difference-of-Gaussians
//! bands, Gaussian scale 0–1, 1–2, 2–4, 4–8 and 8–16 px ([`SIGMAS`]); per
//! 32 × 32 tile, 1.4826 × MAD of the band's coefficients; a tile's brightness
//! is its median of the G channel blurred at 16 px; per brightness bin (6
//! quantile bins over the placed area's range), the 10th percentile over the
//! tiles — texture only adds variance, so the flattest tiles approach grain.
//!
//! **Synthesis**: the variance each band still needs, `max(T² − E², 0)`,
//! through non-negative least squares on the estimator's 5 × 5 leakage matrix
//! (simulated with the same estimator, so its bias cancels); A's 3 × 3
//! channel correlation per band through a Cholesky factor; the amplitude
//! interpolated per pixel by brightness; one closed-loop step rescaling by
//! `(target / measured)²`. Where the placed grain already meets or exceeds
//! A's in a band, channel and bin, that band adds nothing there.
//!
//! **Memory**: everything runs in row strips with a 64 px halo; the one
//! whole-frame buffer is the brightness plane (one `f32` per pixel).

use std::sync::OnceLock;

use rayon::prelude::*;

use super::types::{GrainDetail, Table};
use super::pixel::{apply_rows, blur, cholesky3, gauss, lin, luma, mad_sigma, nnls, quantile, Outside};
use super::types::{GrainReport, Masks, PairFrames, Params, Refusal, Work};
use crate::render::linear_to_srgb;

/// The bands' lower Gaussian scales, px: band `k` is `G(s_k) − G(max(2·s_k, 1))`.
pub(super) const SIGMAS: [f32; 5] = [0.0, 1.0, 2.0, 4.0, 8.0];
/// The tile, px.
pub(super) const TILE: usize = 32;
/// The quantile over tiles.
const Q: f32 = 0.10;
/// A bin's amplitude needs at least this many tiles.
const MIN_TILES: usize = 5;
/// Quantile bins of brightness over the placed area.
const BINS: usize = 6;
/// The brightness blur, px.
const LEVEL_SIGMA: f32 = 16.0;
/// The widest blur's reach (`G(16)` of band 8–16 and the brightness blur).
const HALO: usize = 64;
/// Rows per strip: eight tile rows.
const STRIP: usize = 8 * TILE;

/// The five bands of one plane.
fn bands(x: &[f32], w: usize, h: usize) -> [Vec<f32>; 5] {
    let g: Vec<Vec<f32>> = [1.0, 2.0, 4.0, 8.0, 16.0].iter().map(|&s| blur(x, w, h, s)).collect();
    let diff = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(p, q)| p - q).collect::<Vec<f32>>();
    [diff(x, &g[0]), diff(&g[0], &g[1]), diff(&g[1], &g[2]), diff(&g[2], &g[3]), diff(&g[3], &g[4])]
}

/// The estimator over every tile of a strip: `plane` holds rows `lo..lo +
/// plane.len() / w`, tile row `ty` starts at frame row `ty · TILE`.
fn tile_amp(plane: &[f32], w: usize, lo: usize, ty: usize, tx: usize) -> f32 {
    let mut v = Vec::with_capacity(TILE * TILE);
    for dy in 0..TILE {
        let r = ty * TILE + dy - lo;
        v.extend_from_slice(&plane[r * w + tx * TILE..r * w + tx * TILE + TILE]);
    }
    mad_sigma(&mut v)
}

/// One measurement: per channel and band the tile amplitudes (linear light),
/// the tile's brightness, the type's grain (band 0–1 px of encoded luma) and
/// which tiles lie wholly in the measured region. `NaN` off the region.
pub(super) struct Tiles {
    pub tw: usize,
    pub amps: [[Vec<f32>; 5]; 3],
    pub luma_enc: Vec<f32>,
    pub level: Vec<f32>,
    pub valid: Vec<bool>,
}

type Rows<'a> = dyn Fn(usize, usize) -> Vec<[f32; 3]> + Sync + 'a;

/// Each strip of whole tile rows: `(lo, y0, y1, hi)` as [`super::pixel::strips`].
fn tile_strips(h: usize) -> Vec<(usize, usize, usize, usize)> {
    let top = (h / TILE) * TILE;
    (0..top).step_by(STRIP).map(|y0| {
        let y1 = (y0 + STRIP).min(top);
        (y0.saturating_sub(HALO), y0, y1, (y1 + HALO).min(h))
    }).collect()
}

/// Measure the frame whose LINEAR rows `rows(lo, hi)` gives, over the tiles
/// wholly inside `valid_px`.
pub(super) fn measure(w: usize, h: usize, rows: &Rows<'_>, valid_px: &(dyn Fn(usize) -> bool + Sync)) -> Tiles {
    let (tw, th) = (w / TILE, h / TILE);
    let valid: Vec<bool> = (0..tw * th)
        .into_par_iter()
        .map(|t| {
            let (ty, tx) = (t / tw, t % tw);
            (0..TILE).all(|dy| (0..TILE).all(|dx| valid_px((ty * TILE + dy) * w + tx * TILE + dx)))
        })
        .collect();
    let nan = || vec![f32::NAN; tw * th];
    let mut out = Tiles { tw, amps: std::array::from_fn(|_| std::array::from_fn(|_| nan())), luma_enc: nan(), level: nan(), valid };
    for (lo, y0, y1, hi) in tile_strips(h) {
        let tiles: Vec<(usize, usize)> = (y0 / TILE..y1 / TILE).flat_map(|ty| (0..tw).map(move |tx| (ty, tx))).filter(|&(ty, tx)| out.valid[ty * tw + tx]).collect();
        if tiles.is_empty() {
            continue;
        }
        let px = rows(lo, hi);
        let n = hi - lo;
        let plane = |c: usize| px.iter().map(|p| p[c]).collect::<Vec<f32>>();
        let level = blur(&plane(1), w, n, LEVEL_SIGMA);
        for &(ty, tx) in &tiles {
            let mut v = Vec::with_capacity(TILE * TILE);
            for dy in 0..TILE {
                let r = ty * TILE + dy - lo;
                v.extend_from_slice(&level[r * w + tx * TILE..r * w + tx * TILE + TILE]);
            }
            out.level[ty * tw + tx] = quantile(&mut v, 0.5);
        }
        for c in 0..3 {
            let b = bands(&plane(c), w, n);
            for (k, band) in b.iter().enumerate() {
                let amps: Vec<f32> = tiles.par_iter().map(|&(ty, tx)| tile_amp(band, w, lo, ty, tx)).collect();
                for (&(ty, tx), a) in tiles.iter().zip(amps) {
                    out.amps[c][k][ty * tw + tx] = a;
                }
            }
        }
        let le: Vec<f32> = px.iter().map(|&p| linear_to_srgb(luma(p))).collect();
        let g1 = blur(&le, w, n, 1.0);
        let hp: Vec<f32> = le.iter().zip(&g1).map(|(a, b)| a - b).collect();
        let amps: Vec<f32> = tiles.par_iter().map(|&(ty, tx)| tile_amp(&hp, w, lo, ty, tx)).collect();
        for (&(ty, tx), a) in tiles.iter().zip(amps) {
            out.luma_enc[ty * tw + tx] = a;
        }
    }
    out
}

fn table(t: &Tiles, c: usize, edges: &[f32]) -> Table {
    let mut out = Table { n: Vec::new(), level_median: Vec::new(), amp: std::array::from_fn(|_| Vec::new()) };
    for b in edges.windows(2) {
        let sel: Vec<usize> = (0..t.valid.len()).filter(|&i| t.valid[i] && t.level[i] >= b[0] && t.level[i] < b[1]).collect();
        out.n.push(sel.len());
        let mut lv: Vec<f32> = sel.iter().map(|&i| t.level[i]).collect();
        out.level_median.push((!lv.is_empty()).then(|| quantile(&mut lv, 0.5)));
        for k in 0..5 {
            let mut a: Vec<f32> = sel.iter().map(|&i| t.amps[c][k][i]).collect();
            out.amp[k].push((a.len() >= MIN_TILES).then(|| quantile(&mut a, Q)));
        }
    }
    out
}

/// The 1-D taps `render::gauss_blur_plane` uses for `sigma` (the identity at 0).
fn kernel(sigma: f32) -> Vec<f64> {
    if sigma <= 0.0 {
        return vec![1.0];
    }
    let s = sigma as f64;
    let r = (4.0 * s).ceil() as i64;
    let k: Vec<f64> = (-r..=r).map(|d| (-0.5 * (d as f64 / s).powi(2)).exp()).collect();
    let sum: f64 = k.iter().sum();
    k.into_iter().map(|v| v / sum).collect()
}

/// The standard deviation of band `k` of unit white noise, exactly: the 2-D
/// band kernel is `a⊗a − b⊗b`, whose squared sum is
/// `(Σa²)² − 2(Σab)² + (Σb²)²`.
fn band_std(k: usize) -> f32 {
    let (a, b) = (kernel(SIGMAS[k]), kernel((2.0 * SIGMAS[k]).max(1.0)));
    let n = a.len().max(b.len());
    let pad = |v: &[f64]| {
        let off = (n - v.len()) / 2;
        (0..n).map(|i| if i >= off && i < off + v.len() { v[i - off] } else { 0.0 }).collect::<Vec<f64>>()
    };
    let (a, b) = (pad(&a), pad(&b));
    let (sa, sb, sab) = (a.iter().map(|v| v * v).sum::<f64>(), b.iter().map(|v| v * v).sum::<f64>(), a.iter().zip(&b).map(|(p, q)| p * q).sum::<f64>());
    (sa * sa - 2.0 * sab * sab + sb * sb).sqrt() as f32
}

/// The estimator's leakage: `l[j][k]` = the estimator² of band `j` on band-`k`
/// noise of unit variance (1024² white field, its 960² interior measured, as
/// the prototype simulated it), and each band's exact std on white noise.
pub(super) struct Leak {
    pub l: Vec<Vec<f64>>,
    pub std: [f32; 5],
}

pub(super) fn leak() -> &'static Leak {
    static LEAK: OnceLock<Leak> = OnceLock::new();
    LEAK.get_or_init(|| {
        const N: usize = 1024;
        let std: [f32; 5] = std::array::from_fn(band_std);
        let white: Vec<f32> = (0..N * N).into_par_iter().map(|i| gauss(7, i as u64)).collect();
        let wb = bands(&white, N, N);
        let mut l = vec![vec![0.0f64; 5]; 5];
        let inner = N - 64;
        for k in 0..5 {
            let crop: Vec<f32> = (0..inner).flat_map(|y| wb[k][(y + 32) * N + 32..(y + 32) * N + 32 + inner].iter().map(|v| v / std[k])).collect();
            let cb = bands(&crop, inner, inner);
            let tn = inner / TILE;
            for j in 0..5 {
                let mut amps: Vec<f32> = (0..tn * tn).into_par_iter().map(|t| tile_amp(&cb[j], inner, 0, t / tn, t % tn)).collect();
                l[j][k] = (quantile(&mut amps, Q) as f64).powi(2);
            }
        }
        Leak { l, std }
    })
}

/// A frame's pixel noise σ against its level, per channel, in linear light,
/// measured from the frame itself: per tile the band 0–1 px amplitude and the
/// channel's median, the 10th percentile in 8 quantile bins of that median,
/// and σ = amplitude / (√l₀₀ · std₀) — the estimator's response to white
/// noise of σ. The stand-in for the raw noise model the prototype read.
pub(super) struct NoiseModel {
    pts: [Vec<(f32, f32)>; 3],
}

impl NoiseModel {
    /// σ of channel `c` at linear level `v` (interpolated between bins,
    /// clamped at the ends; 0 when nothing was measured).
    pub fn sigma(&self, c: usize, v: f32) -> f32 {
        interp(&self.pts[c], v)
    }

    /// Whether any bin was measured.
    pub fn measured(&self) -> bool {
        self.pts.iter().all(|p| !p.is_empty())
    }
}

/// numpy's `interp` over `(x, y)` points sorted by x.
fn interp(pts: &[(f32, f32)], v: f32) -> f32 {
    match pts {
        [] => 0.0,
        [p] => p.1,
        _ => {
            if v <= pts[0].0 {
                return pts[0].1;
            }
            for s in pts.windows(2) {
                if v <= s[1].0 {
                    let t = if s[1].0 > s[0].0 { (v - s[0].0) / (s[1].0 - s[0].0) } else { 1.0 };
                    return s[0].1 + (s[1].1 - s[0].1) * t;
                }
            }
            pts[pts.len() - 1].1
        }
    }
}

pub(super) fn noise_model(w: usize, h: usize, rows: &Rows<'_>, valid_px: &(dyn Fn(usize) -> bool + Sync)) -> NoiseModel {
    let (tw, th) = (w / TILE, h / TILE);
    let lk = leak();
    let scale = (lk.l[0][0].sqrt() as f32) * lk.std[0];
    let mut per: [Vec<(f32, f32)>; 3] = std::array::from_fn(|_| Vec::new());
    for ty in 0..th {
        let tiles: Vec<usize> = (0..tw).filter(|&tx| (0..TILE).all(|dy| (0..TILE).all(|dx| valid_px((ty * TILE + dy) * w + tx * TILE + dx)))).collect();
        if tiles.is_empty() {
            continue;
        }
        let (lo, hi) = ((ty * TILE).saturating_sub(4), (ty * TILE + TILE + 4).min(h));
        let px = rows(lo, hi);
        for (c, list) in per.iter_mut().enumerate() {
            let plane: Vec<f32> = px.iter().map(|p| p[c]).collect();
            let g1 = blur(&plane, w, hi - lo, 1.0);
            let hp: Vec<f32> = plane.iter().zip(&g1).map(|(a, b)| a - b).collect();
            for &tx in &tiles {
                let amp = tile_amp(&hp, w, lo, ty, tx);
                let mut v = Vec::with_capacity(TILE * TILE);
                for dy in 0..TILE {
                    let r = ty * TILE + dy - lo;
                    v.extend_from_slice(&plane[r * w + tx * TILE..r * w + tx * TILE + TILE]);
                }
                list.push((quantile(&mut v, 0.5), amp / scale));
            }
        }
    }
    let pts = per.map(|mut list| {
        if list.len() < MIN_TILES {
            return Vec::new();
        }
        let mut lv: Vec<f32> = list.iter().map(|p| p.0).collect();
        let edges: Vec<f32> = (0..=8).map(|i| quantile(&mut lv, i as f32 / 8.0)).collect();
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out = Vec::new();
        for (i, e) in edges.windows(2).enumerate() {
            let last = i == 7;
            let mut sel: Vec<(f32, f32)> = list.iter().copied().filter(|p| p.0 >= e[0] && (p.0 < e[1] || (last && p.0 <= e[1]))).collect();
            if sel.len() < MIN_TILES {
                continue;
            }
            let mut lvl: Vec<f32> = sel.iter().map(|p| p.0).collect();
            let mut amp: Vec<f32> = sel.drain(..).map(|p| p.1).collect();
            out.push((quantile(&mut lvl, 0.5), quantile(&mut amp, Q)));
        }
        out
    });
    NoiseModel { pts }
}

/// The variance-per-band plan the synthesis follows.
struct Synth {
    /// Per brightness point (A's bin medians), the variance per channel and band.
    pts: Vec<(f32, [[f32; 5]; 3])>,
    chol: [[[f32; 3]; 3]; 5],
    seed: u64,
}

impl Synth {
    fn amp(&self, c: usize, k: usize, level: f32) -> f32 {
        let pts: Vec<(f32, f32)> = self.pts.iter().map(|p| (p.0, p.1[c][k])).collect();
        interp(&pts, level).max(0.0).sqrt()
    }

    fn any(&self, k: usize) -> bool {
        self.pts.iter().any(|p| (0..3).any(|c| p.1[c][k] > 0.0))
    }

    /// The grain field of rows `lo..hi` (linear light): per band, three
    /// hashed white planes over the rows and a halo, mixed by A's channel
    /// correlation, band-filtered, scaled to unit variance and by the
    /// amplitude at each pixel's brightness `level`.
    fn field(&self, w: usize, h: usize, level: &[f32], lo: usize, hi: usize) -> Vec<[f32; 3]> {
        let mut out = vec![[0.0f32; 3]; (hi - lo) * w];
        let (lo2, hi2) = (lo.saturating_sub(HALO), (hi + HALO).min(h));
        let n = hi2 - lo2;
        let lk = leak();
        for (k, (&sigma, &std)) in SIGMAS.iter().zip(&lk.std).enumerate() {
            if !self.any(k) {
                continue;
            }
            let white: Vec<Vec<f32>> = (0..3)
                .map(|c| {
                    let stream = self.seed ^ ((k * 3 + c) as u64).wrapping_mul(0x9e37_79b9);
                    (0..n * w).into_par_iter().map(|i| gauss(stream, (lo2 * w + i) as u64)).collect()
                })
                .collect();
            let l = self.chol[k];
            for (c, lc) in l.iter().enumerate() {
                let mixed: Vec<f32> = (0..n * w).map(|i| lc[0] * white[0][i] + lc[1] * white[1][i] + lc[2] * white[2][i]).collect();
                let (sa, sb) = (sigma, (2.0 * sigma).max(1.0));
                let ga = blur(&mixed, w, n, sa);
                let gb = blur(&mixed, w, n, sb);
                out.par_chunks_mut(w).enumerate().for_each(|(j, row)| {
                    let r = lo + j - lo2;
                    for (x, o) in row.iter_mut().enumerate() {
                        let i = r * w + x;
                        o[c] += (ga[i] - gb[i]) / std * self.amp(c, k, level[(lo + j) * w + x]);
                    }
                });
            }
        }
        out
    }
}

/// A's 3 × 3 channel correlation per band, over the pixels of A's flattest
/// valid tiles (G amplitude in the lowest 30 % of that band).
fn channel_corr(w: usize, h: usize, rows: &Rows<'_>, t: &Tiles) -> [[[f64; 3]; 3]; 5] {
    let sel: Vec<Vec<bool>> = (0..5)
        .map(|k| {
            let mut v: Vec<f32> = (0..t.valid.len()).filter(|&i| t.valid[i]).map(|i| t.amps[1][k][i]).collect();
            let thr = quantile(&mut v, 0.3);
            (0..t.valid.len()).map(|i| t.valid[i] && t.amps[1][k][i] <= thr).collect()
        })
        .collect();
    let mut acc = [[[0.0f64; 3]; 3]; 5];
    let mut sum = [[0.0f64; 3]; 5];
    let mut cnt = [0.0f64; 5];
    for (lo, y0, y1, hi) in tile_strips(h) {
        let any = (y0 / TILE..y1 / TILE).any(|ty| (0..t.tw).any(|tx| sel.iter().any(|s| s[ty * t.tw + tx])));
        if !any {
            continue;
        }
        let px = rows(lo, hi);
        let b: Vec<[Vec<f32>; 5]> = (0..3).map(|c| bands(&px.iter().map(|p| p[c]).collect::<Vec<f32>>(), w, hi - lo)).collect();
        for ty in y0 / TILE..y1 / TILE {
            for tx in 0..t.tw {
                for k in 0..5 {
                    if !sel[k][ty * t.tw + tx] {
                        continue;
                    }
                    for dy in 0..TILE {
                        for dx in 0..TILE {
                            let i = (ty * TILE + dy - lo) * w + tx * TILE + dx;
                            let v = [b[0][k][i] as f64, b[1][k][i] as f64, b[2][k][i] as f64];
                            for c in 0..3 {
                                sum[k][c] += v[c];
                                for d in 0..3 {
                                    acc[k][c][d] += v[c] * v[d];
                                }
                            }
                            cnt[k] += 1.0;
                        }
                    }
                }
            }
        }
    }
    std::array::from_fn(|k| {
        if cnt[k] < 2.0 {
            return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        }
        let n = cnt[k];
        let cov = |c: usize, d: usize| acc[k][c][d] / n - sum[k][c] / n * sum[k][d] / n;
        std::array::from_fn(|c| std::array::from_fn(|d| {
            let den = (cov(c, c) * cov(d, d)).sqrt();
            if den > 0.0 { cov(c, d) / den } else if c == d { 1.0 } else { 0.0 }
        }))
    })
}

fn ratios(after: &[Table], target: &[Table]) -> Vec<Vec<Vec<Option<f32>>>> {
    (0..3)
        .map(|c| (0..5).map(|k| after[c].amp[k].iter().zip(&target[c].amp[k]).map(|(a, t)| match (a, t) {
            (Some(a), Some(t)) if *t > 0.0 => Some(a / t),
            _ => None,
        }).collect()).collect())
        .collect()
}

/// The q10 of the type's grain (encoded luma, band 0–1 px) over valid tiles.
fn luma_grain(t: &Tiles) -> f32 {
    let mut v: Vec<f32> = (0..t.valid.len()).filter(|&i| t.valid[i]).map(|i| t.luma_enc[i]).collect();
    if v.len() < MIN_TILES { f32::NAN } else { quantile(&mut v, Q) }
}

/// The radius of the disc left out around each of A's lights, px of a
/// 9568 px frame (`r4_grain.py`: 40 px around the restored lights).
const LIGHT_DISC: f32 = 40.0;

/// The pixels within [`LIGHT_DISC`] (scaled to the frame) of a light centre.
pub(super) fn light_discs(centres: &[[f32; 3]], w: usize, h: usize) -> Vec<bool> {
    let r = LIGHT_DISC * w.max(h) as f32 / 9568.0;
    let ri = r.ceil() as i64;
    let mut out = vec![false; w * h];
    for &[cx, cy, _] in centres {
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                let (x, y) = (cx.round() as i64 + dx, cy.round() as i64 + dy);
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && ((dx * dx + dy * dy) as f32) <= r * r {
                    out[y as usize * w + x as usize] = true;
                }
            }
        }
    }
    out
}

/// The seed the public block synthesises with.
pub(super) const SEED: u64 = 0x6a2a_1e5d_2026_1128;

/// The grain match on `work` in place, mixed over `outside`, the field drawn
/// from `seed`.
pub(super) fn match_grain_in(pair: &PairFrames, outside: &Outside<'_>, work: &mut Work, masks: &Masks, params: &Params, seed: u64) -> Result<GrainReport, Refusal> {
    let (w, h) = (work.picture.w, work.picture.h);
    // A's region read from A's own light, off its rim (the script's night
    // ground `Wg`), and A's own lights left out of both sides' statistics.
    let region = super::edge::a_region(&pair.a, masks, params.area)?;
    let lit = light_discs(&super::light::own_lights(pair, work, masks, params)?, w, h);
    let a = &pair.a;
    let rows_a = |lo: usize, hi: usize| a.px[lo * w..hi * w].iter().map(|&p| lin(p)).collect::<Vec<_>>();
    let in_a = |k: usize| region[k] && !lit[k];
    let target_tiles = measure(w, h, &rows_a, &in_a);
    let (pre, placed_v) = (&work.picture.px, &work.placed.v);
    let in_placed = |k: usize| placed_v[k] >= 1.0 && !lit[k];
    // The picture before grain, as linear rows (encoded → linear here).
    let rows_pre = |lo: usize, hi: usize| pre[lo * w..hi * w].iter().map(|&p| lin(p)).collect::<Vec<_>>();
    let before_tiles = measure(w, h, &rows_pre, &in_placed);

    let mut lv: Vec<f32> = (0..before_tiles.valid.len()).filter(|&i| before_tiles.valid[i]).map(|i| before_tiles.level[i]).collect();
    let mut detail = GrainDetail::default();
    let mut report = GrainReport { area: params.area, ratio_before: f32::NAN, ratio_after: f32::NAN, surround: luma_grain(&target_tiles), detail: GrainDetail::default() };
    report.ratio_before = luma_grain(&before_tiles) / report.surround;
    report.ratio_after = report.ratio_before;
    if lv.len() < MIN_TILES || target_tiles.valid.iter().filter(|&&v| v).count() < MIN_TILES {
        // Too little of either region to measure: nothing is added.
        report.detail = detail;
        return Ok(report);
    }
    let mut edges: Vec<f32> = (0..=BINS).map(|i| quantile(&mut lv, i as f32 / BINS as f32)).collect();
    let span = (edges[BINS] - edges[0]).abs().max(f32::MIN_POSITIVE);
    edges[0] -= 1e-4 * span;
    edges[BINS] += 1e-4 * span;
    let target: Vec<Table> = (0..3).map(|c| table(&target_tiles, c, &edges)).collect();
    let before: Vec<Table> = (0..3).map(|c| table(&before_tiles, c, &edges)).collect();
    let lk = leak();
    let corr = channel_corr(w, h, &rows_a, &target_tiles);
    let mut need = vec![vec![vec![0.0f32; BINS]; 5]; 3];
    for (c, need_c) in need.iter_mut().enumerate() {
        for b in 0..BINS {
            let t: Vec<f64> = (0..5).map(|k| target[c].amp[k][b].unwrap_or(0.0) as f64).collect();
            let e: Vec<f64> = (0..5).map(|k| before[c].amp[k][b].unwrap_or(0.0) as f64).collect();
            let held: Vec<bool> = (0..5).map(|k| e[k] >= t[k]).collect();
            for (k, &hk) in held.iter().enumerate() {
                if hk {
                    detail.held.push((c, k, b));
                }
            }
            let rhs: Vec<f64> = (0..5).map(|k| (t[k] * t[k] - e[k] * e[k]).max(0.0)).collect();
            let s = nnls(&lk.l, &rhs, &held);
            for (row, v) in need_c.iter_mut().zip(&s) {
                row[b] = *v as f32;
            }
        }
    }
    // The brightness plane of the picture before grain (G, linear, blurred
    // at 16 px), strip by strip into one plane.
    let mut level = vec![0.0f32; w * h];
    for (lo, y0, y1, hi) in super::pixel::strips(h, STRIP, HALO) {
        let g: Vec<f32> = pre[lo * w..hi * w].iter().map(|&p| lin(p)[1]).collect();
        let bl = blur(&g, w, hi - lo, LEVEL_SIGMA);
        level[y0 * w..y1 * w].copy_from_slice(&bl[(y0 - lo) * w..(y1 - lo) * w]);
    }
    let mids: Vec<(usize, f32)> = target[1].level_median.iter().enumerate().filter_map(|(b, m)| m.map(|m| (b, m))).collect();
    let plan = |need: &Vec<Vec<Vec<f32>>>| Synth {
        pts: mids.iter().map(|&(b, m)| (m, std::array::from_fn(|c| std::array::from_fn(|k| need[c][k][b])))).collect(),
        chol: corr.map(cholesky3),
        seed,
    };
    // First synthesis, measured as it would land; one closed-loop step.
    let first = plan(&need);
    let rows_first = |lo: usize, hi: usize| {
        let f = first.field(w, h, &level, lo, hi);
        pre[lo * w..hi * w].iter().zip(&f).zip(&placed_v[lo * w..hi * w]).map(|((&p, n), &q)| {
            let z = lin(p);
            [z[0] + q * n[0], z[1] + q * n[1], z[2] + q * n[2]]
        }).collect::<Vec<_>>()
    };
    let first_tiles = measure(w, h, &rows_first, &in_placed);
    let first_after: Vec<Table> = (0..3).map(|c| table(&first_tiles, c, &edges)).collect();
    let r1 = ratios(&first_after, &target);
    for c in 0..3 {
        for k in 0..5 {
            for b in 0..BINS {
                if let Some(r) = r1[c][k][b].filter(|r| *r > 0.0) {
                    need[c][k][b] /= r * r;
                }
            }
        }
    }
    let synth = plan(&need);
    for (_, y0, y1, _) in super::pixel::strips(h, STRIP, 0) {
        if !work.placed.v[y0 * w..y1 * w].iter().any(|&p| p > 0.0) {
            continue;
        }
        let f = synth.field(w, h, &level, y0, y1);
        // Grain is added in LINEAR light: z_B → z_B + n.
        apply_rows(work, outside, y0, y1, |x, y| ([1.0; 3], f[(y - y0) * w + x]));
    }
    let (pic, placed_now) = (&work.picture.px, &work.placed.v);
    let rows_after = |lo: usize, hi: usize| pic[lo * w..hi * w].iter().map(|&p| lin(p)).collect::<Vec<_>>();
    let after_tiles = measure(w, h, &rows_after, &|k: usize| placed_now[k] >= 1.0 && !lit[k]);
    let after: Vec<Table> = (0..3).map(|c| table(&after_tiles, c, &edges)).collect();
    report.ratio_after = luma_grain(&after_tiles) / report.surround;
    detail.ratio_before = ratios(&before, &target);
    detail.ratio_after = ratios(&after, &target);
    detail.edges = edges;
    detail.target = target;
    detail.before = before;
    detail.after = after;
    detail.added = need;
    report.detail = detail;
    Ok(report)
}

/// The placed area's grain matched to A's own region of the same kind
/// ([`match_grain_in`] on a copy, drawn from [`SEED`]).
pub fn match_grain(pair: &PairFrames, work: &Work, masks: &Masks, params: &Params) -> Result<(Work, GrainReport), Refusal> {
    super::replace::check_size(&pair.a, work.picture.w, work.picture.h)?;
    let (outside, _, _) = super::edge::outside(&pair.a, masks, params)?;
    let mut out = work.clone();
    let report = match_grain_in(pair, &outside, &mut out, masks, params, SEED)?;
    Ok((out, report))
}

//! Light dragged along a path: the two primitives behind the `streak` and
//! `rays` functions. Each output pixel is a weighted mean of the plane read
//! along a path that starts at the pixel — a straight line for [`streak`],
//! the line towards a point for [`rays`] — the weight falling with the
//! distance. A dark thing on the path lowers the mean, so it throws a shadow
//! along the beam.
//!
//! The path has [`TAPS`]^[`PASSES`] evenly spaced stops, read in [`PASSES`]
//! passes of [`TAPS`] bilinear reads: pass `j` steps [`TAPS`]^`j` stops at a
//! time, and because the stops compose (offsets add, scales multiply) and the
//! weight is a power of the stop's number, the passes multiply out to the
//! whole path. Reads past the frame take the edge's value.

use rayon::prelude::*;

const TAPS: usize = 8;
const PASSES: u32 = 3;
/// The weight at the far end of the path, against 1 at the pixel.
const END_WEIGHT: f32 = 0.1;

fn stops() -> f32 {
    (TAPS.pow(PASSES) - 1) as f32
}

fn read(p: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, (w - 1) as f32), y.clamp(0.0, (h - 1) as f32));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let top = p[y0 * w + x0] + (p[y0 * w + x1] - p[y0 * w + x0]) * fx;
    let low = p[y1 * w + x0] + (p[y1 * w + x1] - p[y1 * w + x0]) * fx;
    top + (low - top) * fy
}

/// The passes; `at(x, y, k)` is where stop `k` of the path from (x, y) is.
fn smear(src: &[f32], w: usize, h: usize, at: impl Fn(f32, f32, f32) -> (f32, f32) + Sync) -> Vec<f32> {
    if w == 0 || h == 0 {
        return src.to_vec();
    }
    let pass = |from: &[f32], j: u32| {
        let ks: [f32; TAPS] = std::array::from_fn(|i| (i * TAPS.pow(j)) as f32);
        let ws = ks.map(|k| END_WEIGHT.powf(k / stops()));
        let sum: f32 = ws.iter().sum();
        let mut out = vec![0.0f32; w * h];
        out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            for (x, o) in row.iter_mut().enumerate() {
                let mut v = 0.0;
                for (k, weight) in ks.iter().zip(&ws) {
                    let (px, py) = at(x as f32, y as f32, *k);
                    v += weight * read(from, w, h, px, py);
                }
                *o = v / sum;
            }
        });
        out
    };
    let mut buf = pass(src, 0);
    for j in 1..PASSES {
        buf = pass(&buf, j);
    }
    buf
}

/// `src` dragged both ways along `degrees` (0 across, turning
/// anticlockwise), `length` pixels each way.
pub(super) fn streak(src: &[f32], w: usize, h: usize, degrees: f32, length: f32) -> Vec<f32> {
    let (s, c) = degrees.to_radians().sin_cos();
    let step = length / stops();
    let mut out = smear(src, w, h, |x, y, k| (x + c * step * k, y - s * step * k));
    let back = smear(src, w, h, |x, y, k| (x - c * step * k, y + s * step * k));
    out.par_iter_mut().zip(&back).for_each(|(a, b)| *a = 0.5 * (*a + *b));
    out
}

/// `src` dragged away from the point (`cx`, `cy`), fractions of the frame
/// (outside 0..1 is off the frame): each pixel reads `reach` (0..1) of its
/// way towards the point.
pub(super) fn rays(src: &[f32], w: usize, h: usize, cx: f32, cy: f32, reach: f32) -> Vec<f32> {
    let (cx, cy) = (cx * w as f32 - 0.5, cy * h as f32 - 0.5);
    let q = (1.0 - reach).ln() / stops();
    smear(src, w, h, |x, y, k| {
        let s = (q * k).exp();
        (cx + (x - cx) * s, cy + (y - cy) * s)
    })
}

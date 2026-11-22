//! The numbers an AREA of a frame is measured in — what the AI edit shows
//! the vision model and what its dose loop reads back.
//!
//! An area is the sky and the ground, or the whole frame, and the main
//! subject when it covers a meaningful share. What an area measures, in
//! CIELAB:
//!   * L* at five tonal anchors — the 2 / 25 / 50 / 75 / 98 % weighted
//!     quantiles of the area's L*;
//!   * the mean (a*, b*) of its shadows, midtones and highlights — the area's
//!     three L* terciles.
//!
//! The model states the look an area or a mask should have in the same
//! numbers ([`AreaStatement`]); the engine measures the result in them and
//! doses the edits toward it (`pipeline::dose`).
//!
//! Pure: no I/O, no model. Every computation is done in `f64` over the `f32`
//! Lab of [`crate::fit::cie_lab`] (the objective's own conversion), so the sums
//! over a whole plate do not drift.

/// The tonal anchors: the weighted quantiles of an area's L* the statement
/// speaks in.
pub const ANCHOR_QUANTILES: [f64; 5] = [0.02, 0.25, 0.50, 0.75, 0.98];

/// An area whose mean share of the frame is under this has no look of its own
/// to state: the whole frame is then ONE area.
pub const SMALLEST_AREA: f64 = 0.03;

/// A subject whose mean share of the frame is under this has no look of its
/// own to state (it rides the areas around it); one at [`LARGEST_SUBJECT`] or
/// over is the scene, not a subject. Larger than [`SMALLEST_AREA`]: a subject is a selection the
/// fit has to follow with its local zones, and a sliver of the frame is not
/// one the zoned fit can isolate.
pub const SMALLEST_SUBJECT: f64 = 0.05;

/// A "subject" covering this share of the frame or more is not a subject: it
/// is the scene. A subject is an object set against the rest of the picture,
/// so it is smaller than that rest; past half the frame the segmenter has
/// picked the landscape itself, and stating it as the subject leaves the
/// sky and the ground only slivers to carry their looks. Measured on the two
/// live frames of 2026-11-21 (`statement-reply.json` of each dump): the cafe's
/// sign, an object, read 0.115 of the frame; on the canyon the segmenter
/// returned the whole canyon, 0.79, leaving the ground 0.10 — the model's
/// "warm light only on the far mesas" then became a ground-highlights move
/// that painted the whole far plain strip yellow.
pub const LARGEST_SUBJECT: f64 = 0.5;

/// The tercile edges that split an area into shadows / midtones / highlights.
const BAND_EDGES: [f64; 2] = [1.0 / 3.0, 2.0 / 3.0];

/// The name of one stated area. The wire spelling is [`Self::as_str`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AreaName {
    Sky,
    Ground,
    /// The whole frame, when sky or ground is too small to state on its own.
    Frame,
    /// The main subject, as the local segmenter's `subject` target cuts it
    /// (the selection a `kind=ai what=subject` mask uses), when it covers at
    /// least [`SMALLEST_SUBJECT`] of the frame.
    Subject,
    /// Everything but the subject, when the subject is stated and the rest is
    /// too uniform in sky or ground to split.
    Background,
}

impl AreaName {
    pub fn as_str(self) -> &'static str {
        match self {
            AreaName::Sky => "sky",
            AreaName::Ground => "ground",
            AreaName::Frame => "frame",
            AreaName::Subject => "subject",
            AreaName::Background => "background",
        }
    }
}

/// One area of a frame: its name and its per-pixel weight in 0..=1.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub name: AreaName,
    pub weight: Vec<f32>,
}

/// The areas a frame is stated in, from its sky weight (mask / 255, one value
/// per pixel): sky = the weight, ground = 1 − the weight; when either's mean
/// share is under [`SMALLEST_AREA`] (or there are no pixels) the whole frame is
/// ONE area named [`AreaName::Frame`] with weight 1.
pub fn areas_of(sky: &[f32]) -> Vec<Area> {
    let mean = if sky.is_empty() {
        0.0
    } else {
        sky.iter().map(|&w| f64::from(w)).sum::<f64>() / sky.len() as f64
    };
    if mean.min(1.0 - mean) < SMALLEST_AREA {
        return vec![Area { name: AreaName::Frame, weight: vec![1.0; sky.len()] }];
    }
    vec![
        Area { name: AreaName::Sky, weight: sky.to_vec() },
        Area { name: AreaName::Ground, weight: sky.iter().map(|&w| 1.0 - w).collect() },
    ]
}

fn mean_of(w: &[f32]) -> f64 {
    if w.is_empty() { 0.0 } else { w.iter().map(|&v| f64::from(v)).sum::<f64>() / w.len() as f64 }
}

/// The areas a frame is stated in when the local segmenter also cut a SUBJECT
/// (its weight, one value per pixel, 0..=1): the subject is its own area when
/// its share is at least [`SMALLEST_SUBJECT`] and below [`LARGEST_SUBJECT`];
/// the rest of the frame is then split into sky and ground by the sky weight
/// (sky = sky x (1 - subject), ground = (1 - sky) x (1 - subject)), or kept
/// as ONE area named [`AreaName::Background`] when either half is under
/// [`SMALLEST_AREA`]. The weights still sum to 1 at every pixel. Without a
/// subject, or one outside those shares, or one of another size, this is
/// [`areas_of`].
pub fn areas_with_subject(sky: &[f32], subject: Option<&[f32]>) -> Vec<Area> {
    let subject = subject.filter(|s| s.len() == sky.len() && !s.is_empty()).filter(|s| {
        let m = mean_of(s);
        (SMALLEST_SUBJECT..LARGEST_SUBJECT).contains(&m)
    });
    let Some(s) = subject else { return areas_of(sky) };
    let s: Vec<f32> = s.iter().map(|w| w.clamp(0.0, 1.0)).collect();
    let rest: Vec<f32> = s.iter().map(|w| 1.0 - w).collect();
    let sky_part: Vec<f32> = sky.iter().zip(&rest).map(|(k, r)| k.clamp(0.0, 1.0) * r).collect();
    let ground_part: Vec<f32> = sky.iter().zip(&rest).map(|(k, r)| (1.0 - k.clamp(0.0, 1.0)) * r).collect();
    let mut out = vec![Area { name: AreaName::Subject, weight: s }];
    if mean_of(&sky_part).min(mean_of(&ground_part)) < SMALLEST_AREA {
        out.push(Area { name: AreaName::Background, weight: rest });
    } else {
        out.push(Area { name: AreaName::Sky, weight: sky_part });
        out.push(Area { name: AreaName::Ground, weight: ground_part });
    }
    out
}

/// What one area measures: the statement's own unit.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AreaLook {
    /// The area's mean weight: its share of the frame, 0..=1.
    pub share: f32,
    /// L* at the five [`ANCHOR_QUANTILES`].
    pub l: [f32; 5],
    /// The weighted mean L* of the shadows, midtones and highlights.
    pub centres: [f32; 3],
    /// The weighted mean (a*, b*) of the shadows, midtones and highlights.
    pub ab: [[f32; 2]; 3],
}

/// The finished appearance stated for one area, in [`AreaLook`]'s numbers.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AreaStatement {
    /// L* at the five anchors, non-decreasing.
    pub l: [f32; 5],
    /// (a*, b*) of the shadows, midtones and highlights.
    pub ab: [[f32; 2]; 3],
}

/// CIELAB of 8-bit sRGB pixels ([`crate::fit::cie_lab`], D65).
pub fn lab_of_rgb8(pixels: &[[u8; 3]]) -> Vec<[f32; 3]> {
    pixels
        .iter()
        .map(|p| crate::fit::cie_lab(&p.map(|c| f32::from(c) / 255.0)))
        .collect()
}

/// CIELAB of an RGB image, row-major.
pub fn lab_of_image(img: &image::RgbImage) -> Vec<[f32; 3]> {
    img.pixels().map(|p| crate::fit::cie_lab(&p.0.map(|c| f32::from(c) / 255.0))).collect()
}

/// `numpy.interp(q, xp, fp)` for a non-decreasing `xp`, ties included: below
/// the first point the first value, at or above the last the last value, and
/// in between the line through the last point at or below `q` and the next.
fn interp(q: f64, xp: &[f64], fp: &[f64]) -> f64 {
    let n = xp.len();
    let j = xp.partition_point(|&c| c <= q);
    if j == 0 {
        return fp[0];
    }
    if j == n {
        return fp[n - 1];
    }
    let j = j - 1;
    if xp[j] == q {
        return fp[j];
    }
    fp[j] + (fp[j + 1] - fp[j]) * (q - xp[j]) / (xp[j + 1] - xp[j])
}

/// Weighted quantiles: the values sorted, their cumulative weight normalised
/// to end at 1, and the values linearly interpolated over that cumulative
/// weight at each `q` (`numpy.interp(q, cw, xs)`; below the first cumulative
/// weight, the first value). A zero total weight reads every pixel alike
/// (an area is never weightless: [`areas_of`] guarantees a share).
pub fn weighted_quantiles(values: &[f32], weights: &[f32], qs: &[f64]) -> Vec<f64> {
    if values.is_empty() {
        return vec![0.0; qs.len()];
    }
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|&i, &j| values[i].total_cmp(&values[j]));
    let total: f64 = weights.iter().map(|&w| f64::from(w)).sum();
    let uniform = total <= 0.0;
    let mut cw = Vec::with_capacity(order.len());
    let mut acc = 0.0f64;
    for &i in &order {
        acc += if uniform { 1.0 } else { f64::from(weights[i]) };
        cw.push(acc);
    }
    let last = acc;
    for c in &mut cw {
        *c /= last;
    }
    let xs: Vec<f64> = order.iter().map(|&i| f64::from(values[i])).collect();
    qs.iter().map(|&q| interp(q, &cw, &xs)).collect()
}

/// An area's statistics.
struct Measured {
    look: AreaLook,
}

fn measure_full(lab: &[[f32; 3]], weight: &[f32]) -> Measured {
    let l: Vec<f32> = lab.iter().map(|p| p[0]).collect();
    let mut qs = ANCHOR_QUANTILES.to_vec();
    qs.extend_from_slice(&BAND_EDGES);
    let q = weighted_quantiles(&l, weight, &qs);
    let (e0, e1) = (q[5], q[6]);
    let mut sums = [[0.0f64; 4]; 3]; // weight, L*, a*, b*
    for (p, &w) in lab.iter().zip(weight) {
        let lv = f64::from(p[0]);
        let band = if lv <= e0 {
            0
        } else if lv <= e1 {
            1
        } else {
            2
        };
        let w = f64::from(w);
        let s = &mut sums[band];
        s[0] += w;
        s[1] += lv * w;
        s[2] += f64::from(p[1]) * w;
        s[3] += f64::from(p[2]) * w;
    }
    let mut centres = [0.0f32; 3];
    let mut ab = [[0.0f32; 2]; 3];
    for (k, s) in sums.iter().enumerate() {
        let d = s[0].max(1e-9);
        centres[k] = (s[1] / d) as f32;
        ab[k] = [(s[2] / d) as f32, (s[3] / d) as f32];
    }
    let share = if weight.is_empty() {
        0.0
    } else {
        (weight.iter().map(|&w| f64::from(w)).sum::<f64>() / weight.len() as f64) as f32
    };
    Measured { look: AreaLook { share, l: std::array::from_fn(|k| q[k] as f32), centres, ab } }
}

/// What one area measures: its share, L* at the five anchors, and the centre
/// L* and mean (a*, b*) of each of its three L* terciles (the bands are
/// `L ≤ e₁`, `e₁ < L ≤ e₂`, `L > e₂` for the weighted 1/3 and 2/3 quantiles).
pub fn measure(lab: &[[f32; 3]], weight: &[f32]) -> AreaLook {
    measure_full(lab, weight).look
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;

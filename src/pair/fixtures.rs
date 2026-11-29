//! A synthetic pair with its ground truth: the test bench of every pair block.
//!
//! Compiled into the library (not `cfg(test)`) because the window's tests
//! live in the GUI binary, which does not see a dependency's test items. It
//! makes no file unless [`SyntheticPair::write_pngs`] is called.
//!
//! One procedural scene — a sky with faint cloud over a skyline, textured
//! ground below at several scales — is sampled twice, each pixel the mean of
//! a 3 × 3 grid over its footprint (a camera, not a point sampler):
//!
//! * **A** sees the scene directly, with grain of standard deviation
//!   [`Spec::noise_a`].
//! * **B** sees it through a known [`Similarity`] (scale, rotation, shift)
//!   into a frame of its own size, and differs from it in four known ways: a
//!   PARALLAX patch whose content sits [`Spec::parallax_shift`] further over
//!   (so no single transform aligns it pixel for pixel), an UNRELATED patch
//!   of other content, ADDITIVE haze `I = J + airlight · (1 − t)` in linear
//!   light on the ground, its transmission a flat ground plane down B's
//!   frame (`t(y) = exp(−c / (y − y0))`, through [`Spec::t_top`] at the
//!   scene's mean skyline row and [`Spec::t_bottom`] at B's last row: the
//!   farther the ground, the more haze), and grain of standard deviation
//!   [`Spec::noise_b`].
//!
//! The scene is physically consistent with its haze: the sky's colour runs
//! from a light blue at the top to the haze light itself ([`Spec::horizon`],
//! by default [`Spec::airlight`]'s value) at the skyline — the sky at the horizon IS the light the haze scatters — and
//! B's sky takes no haze on top of that (its transmission is 1: it is
//! already the scattered light). A pixel B sees partly as sky takes the haze
//! of its ground part only. So a dehaze that reads the haze light from B's
//! sky just above the horizon reads the fixture's own airlight.
//!
//! Coordinates: pixel `k` covers `[k, k + 1)`, its centre is `k + 0.5`, and a
//! frame's centre is `(w / 2, h / 2)`. (`stack::align::Affine` centres on the
//! same point but indexes pixels by `k`, half a pixel off this convention.)
//! Pixels are sRGB-encoded in 0..=1, as [`Frame`] holds them.
//!
//! Deterministic: everything random is a hash of [`Spec::seed`], so one seed
//! is one pair on every machine.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use image::{DynamicImage, GrayImage};

use super::regions::{Cut, Segmenter};
use super::types::{Frame, Optics, PairFrames, Rect, SoftMask};
use crate::render::{linear_to_srgb, srgb_to_linear};

/// How B sees A: a point `a` of A, in px from A's centre, is seen at
/// `scale · R(θ) · a + shift` in B, in B px from B's centre, with
/// `R(θ) = [[cos θ, −sin θ], [sin θ, cos θ]]` in pixel axes (x right, y
/// down) — a positive angle turns clockwise on screen. The form
/// [`super::AlignReport`] reports.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Similarity {
    /// B px per A px.
    pub scale: f32,
    /// Degrees, positive clockwise on screen.
    pub rotation_deg: f32,
    /// B px.
    pub shift: [f32; 2],
}

impl Similarity {
    /// Where A's point `(x, y)` (absolute A px) is seen in B (absolute B px).
    pub fn a_to_b(&self, (x, y): (f32, f32), size_a: (usize, usize), size_b: (usize, usize)) -> (f32, f32) {
        let (ax, ay) = (x - size_a.0 as f32 * 0.5, y - size_a.1 as f32 * 0.5);
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        let bx = self.scale * (c * ax - s * ay) + self.shift[0];
        let by = self.scale * (s * ax + c * ay) + self.shift[1];
        (bx + size_b.0 as f32 * 0.5, by + size_b.1 as f32 * 0.5)
    }

    /// The inverse: B's point `(x, y)` (absolute B px) in A (absolute A px).
    pub fn b_to_a(&self, (x, y): (f32, f32), size_a: (usize, usize), size_b: (usize, usize)) -> (f32, f32) {
        let bx = x - size_b.0 as f32 * 0.5 - self.shift[0];
        let by = y - size_b.1 as f32 * 0.5 - self.shift[1];
        let (s, c) = self.rotation_deg.to_radians().sin_cos();
        let ax = (c * bx + s * by) / self.scale;
        let ay = (-s * bx + c * by) / self.scale;
        (ax + size_a.0 as f32 * 0.5, ay + size_a.1 as f32 * 0.5)
    }
}

/// B seen through a camera turned about its entrance pupil instead of a
/// [`Similarity`] — the aligner's rotation form, for a test that needs the
/// focal lengths: A's point `(x, y)` is the ray `(x − w/2, y − h/2, f_a)`,
/// turned by the rotation vector `rotation_deg` (degrees; x tilts, y pans,
/// z rolls) and projected at `f_b` about B's centre. No lens distortion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The focal lengths, px of A and of B.
    pub f_a: f32,
    pub f_b: f32,
    pub rotation_deg: [f32; 3],
}

impl Camera {
    fn matrix(&self) -> [[f64; 3]; 3] {
        let r = self.rotation_deg.map(|d| (d as f64).to_radians());
        let th = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        if th == 0.0 {
            return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        }
        let (x, y, z) = (r[0] / th, r[1] / th, r[2] / th);
        let (s, c) = th.sin_cos();
        let t = 1.0 - c;
        [
            [c + x * x * t, x * y * t - z * s, x * z * t + y * s],
            [y * x * t + z * s, c + y * y * t, y * z * t - x * s],
            [z * x * t - y * s, z * y * t + x * s, c + z * z * t],
        ]
    }

    /// Where A's point `(x, y)` is seen in B; `None` behind B's camera.
    pub fn a_to_b(&self, (x, y): (f32, f32), size_a: (usize, usize), size_b: (usize, usize)) -> Option<(f32, f32)> {
        let m = self.matrix();
        let ray = [(x - size_a.0 as f32 * 0.5) as f64, (y - size_a.1 as f32 * 0.5) as f64, self.f_a as f64];
        let r: Vec<f64> = (0..3).map(|i| m[i][0] * ray[0] + m[i][1] * ray[1] + m[i][2] * ray[2]).collect();
        (r[2] > 0.0).then(|| ((size_b.0 as f64 * 0.5 + self.f_b as f64 * r[0] / r[2]) as f32, (size_b.1 as f64 * 0.5 + self.f_b as f64 * r[1] / r[2]) as f32))
    }

    /// The inverse: B's point in A; `None` behind A's camera.
    pub fn b_to_a(&self, (x, y): (f32, f32), size_a: (usize, usize), size_b: (usize, usize)) -> Option<(f32, f32)> {
        let m = self.matrix();
        let ray = [(x - size_b.0 as f32 * 0.5) as f64, (y - size_b.1 as f32 * 0.5) as f64, self.f_b as f64];
        let r: Vec<f64> = (0..3).map(|i| m[0][i] * ray[0] + m[1][i] * ray[1] + m[2][i] * ray[2]).collect();
        (r[2] > 0.0).then(|| ((size_a.0 as f64 * 0.5 + self.f_a as f64 * r[0] / r[2]) as f32, (size_a.1 as f64 * 0.5 + self.f_a as f64 * r[1] / r[2]) as f32))
    }

    /// The focal lengths as metadata would state them, mm, on the 36 mm
    /// long sensor edge the aligner assumes.
    pub fn optics(&self, size_a: (usize, usize), size_b: (usize, usize)) -> [Optics; 2] {
        let mm = |f: f32, (w, h): (usize, usize)| Optics { focal_mm: Some(f * 36.0 / w.max(h) as f32), lens: None };
        [mm(self.f_a, size_a), mm(self.f_b, size_b)]
    }
}

/// What to make. [`Spec::default`] is the pair the spec names: ×1.1, 2°, a
/// shift, B larger than A in pixels and of another aspect.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub seed: u64,
    /// (width, height) of A and of B, px.
    pub size_a: (usize, usize),
    pub size_b: (usize, usize),
    pub transform: Similarity,
    /// The parallax patch on A's frame, and how much further over its
    /// content sits in B, A px (x right, y down).
    pub parallax: Rect,
    pub parallax_shift: [f32; 2],
    /// The patch of unrelated content on A's frame.
    pub unrelated: Rect,
    /// B's haze: the airlight, linear R, G, B, and the transmission of the
    /// ground at the scene's mean skyline row (0.4 of B's height) and at
    /// B's last row, a ground plane between and above them (1 = clear).
    pub airlight: [f32; 3],
    /// The sky's colour at the skyline, linear R, G, B. The default is the
    /// default haze light, as the physics has it; a test that turns the haze
    /// off (`airlight` 0) keeps this sky.
    pub horizon: [f32; 3],
    pub t_top: f32,
    pub t_bottom: f32,
    /// Grain: the standard deviation of the Gaussian noise added to each
    /// channel, sRGB code values (0..1), in A and in B.
    pub noise_a: f32,
    pub noise_b: f32,
    /// When set, B is seen through this camera instead of `transform`, and
    /// the pair carries the focal lengths ([`Camera::optics`]).
    pub camera: Option<Camera>,
}

impl Spec {
    /// Where A's point is seen in B, through the camera when there is one.
    pub fn a_to_b(&self, p: (f32, f32)) -> Option<(f32, f32)> {
        match &self.camera {
            Some(c) => c.a_to_b(p, self.size_a, self.size_b),
            None => Some(self.transform.a_to_b(p, self.size_a, self.size_b)),
        }
    }

    /// B's point in A.
    pub fn b_to_a(&self, p: (f32, f32)) -> Option<(f32, f32)> {
        match &self.camera {
            Some(c) => c.b_to_a(p, self.size_a, self.size_b),
            None => Some(self.transform.b_to_a(p, self.size_a, self.size_b)),
        }
    }
}

impl Default for Spec {
    fn default() -> Self {
        Spec {
            seed: 0x5eed_2026_1128,
            size_a: (480, 320),
            size_b: (500, 360),
            transform: Similarity { scale: 1.1, rotation_deg: 2.0, shift: [12.0, -8.0] },
            parallax: Rect { left: 0.14, top: 0.64, right: 0.34, bottom: 0.86 },
            parallax_shift: [6.0, 0.0],
            unrelated: Rect { left: 0.62, top: 0.62, right: 0.82, bottom: 0.84 },
            // A bright dusk haze: the sky at the skyline is this light, well
            // above the ground, so the skyline keeps its contrast.
            airlight: HAZE_LIGHT,
            horizon: HAZE_LIGHT,
            // Light haze on the ground under a bright sky: B's hazed ground
            // stays well below its sky, as at dusk.
            t_top: 0.85,
            t_bottom: 0.95,
            noise_a: 0.02,
            noise_b: 0.005,
            camera: None,
        }
    }
}

/// The ground truth a block's test asserts against, beside the spec that
/// made it ([`Truth::spec`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Truth {
    pub spec: Spec,
    /// The sky on A's frame: each pixel's share of its footprint above the
    /// skyline.
    pub sky_a: SoftMask,
    /// The two patches on A's frame (1 where a pixel's centre is inside).
    pub parallax_a: SoftMask,
    pub unrelated_a: SoftMask,
    /// The same patches on B's frame: B pixels whose centre maps into them.
    pub parallax_b: Vec<bool>,
    pub unrelated_b: Vec<bool>,
    /// A pixels whose centre B's frame sees.
    pub covered_a: Vec<bool>,
    /// The transmission at each B pixel, 0..=1: the row's on the ground, 1 in
    /// the sky, between on a pixel that is partly both.
    pub transmission_b: Vec<f32>,
    /// B's grain over A's: `noise_b / noise_a`.
    pub grain_ratio: f32,
}

/// The pair, the same two frames before haze and grain, and the truth.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticPair {
    /// A and B as a photographer would hand them over.
    pub pair: PairFrames,
    /// A with no grain.
    pub a_clean: Frame,
    /// B's scene radiance `J`: no haze, no grain, the patches in.
    pub b_clean: Frame,
    pub truth: Truth,
}

/// The scene's layout is in units of A's frame scaled to a 480 px width, so
/// the picture is the same at any A size and its finest texture (about 7
/// units a period) is resolved at the default size.
const SCENE_WIDTH: f32 = 480.0;

/// A 64-bit mix (SplitMix64's finaliser).
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// A uniform value in (0, 1) from the hash of `seed` and `k`.
fn unit(seed: u64, k: u64) -> f64 {
    ((mix(seed ^ mix(k)) >> 11) as f64 + 0.5) / (1u64 << 53) as f64
}

/// A standard Gaussian sample from the hash of `seed` and `k` (Box–Muller).
fn gauss(seed: u64, k: u64) -> f32 {
    let (u1, u2) = (unit(seed, 2 * k), unit(seed, 2 * k + 1));
    ((-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()) as f32
}

/// Value noise in [−1, 1]: hashed lattice values every `cell` units,
/// interpolated with a smoothstep so the field has no kinks.
fn value_noise(seed: u64, x: f32, y: f32, cell: f32) -> f32 {
    let (gx, gy) = (x / cell, y / cell);
    let (ix, iy) = (gx.floor(), gy.floor());
    let (fx, fy) = (gx - ix, gy - iy);
    let at = |dx: f32, dy: f32| {
        let (cx, cy) = ((ix + dx) as i64 as u64, (iy + dy) as i64 as u64);
        unit(seed, cx.wrapping_mul(0x1_0000_0001) ^ cy.wrapping_mul(0x7fff_ffff)) as f32 * 2.0 - 1.0
    };
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (s(fx), s(fy));
    let top = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * sx;
    let bottom = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * sx;
    top + (bottom - top) * sy
}

/// The skyline's height at scene `x`, as a share of the scene's height.
fn skyline(x: f32) -> f32 {
    0.40 + 0.05 * (x * 0.021 + 0.7).sin() + 0.025 * (x * 0.067 + 1.3).sin() + 0.012 * (x * 0.19).sin()
}

/// Whether scene point `(x, y)` of a scene `height` units tall is sky.
fn is_sky(x: f32, y: f32, height: f32) -> bool {
    y / height < skyline(x)
}

/// The sky's colour at the top of the frame, sRGB-encoded: a light blue,
/// near the horizon's brightness, so the sky stays one bright region over
/// the ground.
const SKY_TOP: [f32; 3] = [0.52, 0.62, 0.86];

/// The default haze light, linear R, G, B: a bright dusk haze.
pub const HAZE_LIGHT: [f32; 3] = [0.42, 0.46, 0.55];

/// The scene's radiance at scene point `(x, y)` of a scene `height` units
/// tall, sRGB-encoded, kept inside [0.10, 0.88] so haze and grain have room
/// before anything clips. The sky runs from [`SKY_TOP`] to `horizon` (the
/// haze light, encoded) at the skyline, with faint cloud.
fn scene(seed: u64, x: f32, y: f32, height: f32, horizon: [f32; 3]) -> [f32; 3] {
    let v = y / height;
    let out = if v < skyline(x) {
        let k = (v / skyline(x)).clamp(0.0, 1.0);
        let cloud = 0.02 * value_noise(seed ^ 1, x, y, 40.0);
        std::array::from_fn(|c| SKY_TOP[c] + (horizon[c] - SKY_TOP[c]) * k + cloud)
    } else {
        let tex = 0.10 * (0.9 * x).sin() * (0.7 * y).sin()
            + 0.09 * value_noise(seed ^ 2, x, y, 5.0)
            + 0.06 * (0.21 * x).sin() * (0.13 * y).cos()
            + 0.05 * value_noise(seed ^ 3, x, y, 23.0);
        let tint = 0.03 * value_noise(seed ^ 4, x, y, 31.0);
        [0.36 + tex + tint, 0.31 + tex, 0.23 + 0.8 * tex - tint]
    };
    out.map(|c| c.clamp(0.10, 0.88))
}

/// The unrelated patch's content: stripes of another colour and period.
fn other_scene(x: f32, y: f32) -> [f32; 3] {
    let s = (0.45 * (x + 0.6 * y)).sin();
    [0.55 + 0.25 * s, 0.25 + 0.10 * s, 0.30 - 0.08 * s].map(|c: f32| c.clamp(0.10, 0.88))
}

fn inside(r: &Rect, u: f32, v: f32) -> bool {
    u >= r.left && u <= r.right && v >= r.top && v <= r.bottom
}

/// The 3 × 3 sub-sample offsets over a pixel's footprint.
const SUB: [f32; 3] = [1.0 / 6.0, 0.5, 5.0 / 6.0];

/// Make the pair `spec` describes.
pub fn generate(spec: &Spec) -> SyntheticPair {
    let (wa, ha) = spec.size_a;
    let (wb, hb) = spec.size_b;
    let unit_px = SCENE_WIDTH / wa as f32;
    let height = ha as f32 * unit_px;
    let seed = spec.seed;
    let horizon = spec.horizon.map(linear_to_srgb);
    // A's continuous point → scene radiance, as A sees it.
    let at_a = |x: f32, y: f32| scene(seed, x * unit_px, y * unit_px, height, horizon);
    // A's continuous point → radiance as B sees it there: the patches in.
    let at_b = |x: f32, y: f32| {
        let (u, v) = (x / wa as f32, y / ha as f32);
        if inside(&spec.unrelated, u, v) {
            other_scene(x * unit_px, y * unit_px)
        } else if inside(&spec.parallax, u, v) {
            at_a(x + spec.parallax_shift[0], y + spec.parallax_shift[1])
        } else {
            at_a(x, y)
        }
    };
    let footprint = |i: usize, j: usize, f: &dyn Fn(f32, f32) -> [f32; 3]| {
        let mut acc = [0.0f32; 3];
        for sy in SUB {
            for sx in SUB {
                let p = f(i as f32 + sx, j as f32 + sy);
                for c in 0..3 {
                    acc[c] += p[c] / 9.0;
                }
            }
        }
        acc
    };

    let mut a_clean = Vec::with_capacity(wa * ha);
    let mut sky = Vec::with_capacity(wa * ha);
    let (mut par_a, mut unr_a, mut cov_a) = (Vec::new(), Vec::new(), Vec::new());
    for j in 0..ha {
        for i in 0..wa {
            a_clean.push(footprint(i, j, &at_a));
            let mut above = 0.0;
            for sy in SUB {
                for sx in SUB {
                    if is_sky((i as f32 + sx) * unit_px, (j as f32 + sy) * unit_px, height) {
                        above += 1.0 / 9.0;
                    }
                }
            }
            sky.push(above);
            let (cx, cy) = (i as f32 + 0.5, j as f32 + 0.5);
            let (u, v) = (cx / wa as f32, cy / ha as f32);
            par_a.push(if inside(&spec.parallax, u, v) { 1.0 } else { 0.0 });
            unr_a.push(if inside(&spec.unrelated, u, v) { 1.0 } else { 0.0 });
            cov_a.push(spec.a_to_b((cx, cy)).is_some_and(|(bx, by)| bx >= 0.0 && by >= 0.0 && bx < wb as f32 && by < hb as f32));
        }
    }

    // A point behind A's camera (a camera pair turned past 90°) reads the
    // scene far outside A's frame.
    let to_a = |x: f32, y: f32| spec.b_to_a((x, y)).unwrap_or((-1e6, -1e6));
    let mut b_clean = Vec::with_capacity(wb * hb);
    let mut t_b = Vec::with_capacity(wb * hb);
    let (mut par_b, mut unr_b) = (Vec::new(), Vec::new());
    // The ground plane through the two transmissions: ln t = −c / (y − y0).
    let (ys, yb) = (0.4 * hb as f32, hb as f32 - 0.5);
    let (la, lb) = (spec.t_top.max(1e-6).ln(), spec.t_bottom.max(1e-6).ln());
    let plane = (la - lb).abs() > 1e-9 && la < 0.0 && lb < 0.0;
    let y0 = if plane { (ys * la - yb * lb) / (la - lb) } else { 0.0 };
    let c = -la * (ys - y0);
    let t_row = |y: f32| if !plane { spec.t_bottom } else if y <= y0 { 0.0 } else { (-c / (y - y0)).exp() };
    for j in 0..hb {
        let t = t_row(j as f32 + 0.5);
        for i in 0..wb {
            b_clean.push(footprint(i, j, &|x, y| {
                let (ax, ay) = to_a(x, y);
                at_b(ax, ay)
            }));
            // The haze of the pixel's ground part only: the sky is already
            // the scattered light.
            let mut ground = 0.0;
            for sy in SUB {
                for sx in SUB {
                    let (ax, ay) = to_a(i as f32 + sx, j as f32 + sy);
                    if !is_sky(ax * unit_px, ay * unit_px, height) {
                        ground += 1.0 / 9.0;
                    }
                }
            }
            t_b.push(1.0 - (1.0 - t) * ground);
            let (ax, ay) = to_a(i as f32 + 0.5, j as f32 + 0.5);
            let (u, v) = (ax / wa as f32, ay / ha as f32);
            par_b.push(inside(&spec.parallax, u, v));
            unr_b.push(inside(&spec.unrelated, u, v));
        }
    }

    let grain = |px: &[[f32; 3]], sigma: f32, stream: u64| -> Vec<[f32; 3]> {
        px.iter()
            .enumerate()
            .map(|(k, p)| {
                let mut q = *p;
                for (c, v) in q.iter_mut().enumerate() {
                    let n = gauss(seed ^ mix(stream), (k * 3 + c) as u64);
                    *v = (*v + sigma * n).clamp(0.0, 1.0);
                }
                q
            })
            .collect()
    };
    let hazed = haze(&b_clean, &t_b, spec.airlight, 1.0);
    let a = grain(&a_clean, spec.noise_a, 0xa);
    let b = grain(&hazed, spec.noise_b, 0xb);

    let frame = |px: Vec<[f32; 3]>, w: usize, h: usize| Frame { px, w, h, baked: None };
    let mask = |v: Vec<f32>| SoftMask { w: wa, h: ha, v };
    SyntheticPair {
        pair: PairFrames {
            a: frame(a, wa, ha),
            b: frame(b, wb, hb),
            optics: spec.camera.map_or_else(Default::default, |c| c.optics(spec.size_a, spec.size_b)),
            full_scale: [1.0; 2],
        },
        a_clean: frame(a_clean, wa, ha),
        b_clean: frame(b_clean, wb, hb),
        truth: Truth {
            spec: spec.clone(),
            sky_a: mask(sky),
            parallax_a: mask(par_a),
            unrelated_a: mask(unr_a),
            parallax_b: par_b,
            unrelated_b: unr_b,
            covered_a: cov_a,
            transmission_b: t_b,
            grain_ratio: spec.noise_b / spec.noise_a,
        },
    }
}

/// `airlight · (1 − t)` added to (`sign` 1) or taken from (`sign` −1) each
/// pixel in linear light, per pixel's transmission `t`; the result floored at
/// black and re-encoded.
fn haze(px: &[[f32; 3]], t: &[f32], airlight: [f32; 3], sign: f32) -> Vec<[f32; 3]> {
    px.iter()
        .zip(t)
        .map(|(p, &t)| {
            let mut q = *p;
            for (c, v) in q.iter_mut().enumerate() {
                *v = linear_to_srgb((srgb_to_linear(*v) + sign * airlight[c] * (1.0 - t)).max(0.0));
            }
            q
        })
        .collect()
}

/// `frame` read bilinearly at the continuous point `(x, y)` (pixel centres
/// at `k + 0.5`); `None` outside the span of its pixel centres.
pub fn sample(frame: &Frame, x: f32, y: f32) -> Option<[f32; 3]> {
    let (fx, fy) = (x - 0.5, y - 0.5);
    if fx < 0.0 || fy < 0.0 || fx > (frame.w - 1) as f32 || fy > (frame.h - 1) as f32 {
        return None;
    }
    let (ix, iy) = ((fx as usize).min(frame.w.saturating_sub(2)), (fy as usize).min(frame.h.saturating_sub(2)));
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
    let p = |i: usize, j: usize| frame.px[j * frame.w + i];
    let (p00, p10, p01, p11) = (p(ix, iy), p(ix + 1, iy), p(ix, iy + 1), p(ix + 1, iy + 1));
    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let top = p00[c] + (p10[c] - p00[c]) * tx;
        let bottom = p01[c] + (p11[c] - p01[c]) * tx;
        out[c] = top + (bottom - top) * ty;
    }
    Some(out)
}

impl SyntheticPair {
    /// `frame` of A resampled into B's frame through the true transform —
    /// what B would be with no patches, haze or grain when `frame` is
    /// [`SyntheticPair::a_clean`]. `None` where B sees past A's frame.
    pub fn a_into_b(&self, frame: &Frame) -> Vec<Option<[f32; 3]>> {
        let s = &self.truth.spec;
        let (wb, hb) = s.size_b;
        (0..wb * hb)
            .map(|k| {
                let (x, y) = ((k % wb) as f32 + 0.5, (k / wb) as f32 + 0.5);
                let (ax, ay) = s.b_to_a((x, y))?;
                sample(frame, ax, ay)
            })
            .collect()
    }

    /// B's haze laid on `b` (a frame of B's size) exactly as the generator
    /// lays it: `I = J + airlight · (1 − t)` in linear light, re-encoded.
    pub fn hazed_b(&self, b: &Frame) -> Frame {
        Frame { px: haze(&b.px, &self.truth.transmission_b, self.truth.spec.airlight, 1.0), ..b.clone() }
    }

    /// The inverse: `J = I − airlight · (1 − t)`, floored at black.
    pub fn dehazed_b(&self, b: &Frame) -> Frame {
        Frame { px: haze(&b.px, &self.truth.transmission_b, self.truth.spec.airlight, -1.0), ..b.clone() }
    }

    /// A fake segmenter that answers the true sky of A (at A's size; the
    /// caller resizes) and refuses a subject — the scene has none.
    pub fn segmenter(&self) -> Box<Segmenter<'_>> {
        Box::new(move |cut, _frame: &DynamicImage| match cut {
            Cut::Sky => {
                let m = &self.truth.sky_a;
                Ok(GrayImage::from_fn(m.w as u32, m.h as u32, |x, y| {
                    image::Luma([(m.v[y as usize * m.w + x as usize] * 255.0).round() as u8])
                }))
            }
            Cut::Subject => anyhow::bail!("the synthetic scene has no subject"),
        })
    }

    /// Write A and B as 16-bit PNGs `pair-a.png` and `pair-b.png` into `dir`
    /// (which must exist); their paths, A first.
    pub fn write_pngs(&self, dir: &Path) -> Result<(PathBuf, PathBuf)> {
        let write = |f: &Frame, name: &str| -> Result<PathBuf> {
            let path = dir.join(name);
            f.image().context("the frame does not fit an image")?.save(&path).with_context(|| format!("write {}", path.display()))?;
            Ok(path)
        };
        Ok((write(&self.pair.a, "pair-a.png")?, write(&self.pair.b, "pair-b.png")?))
    }
}

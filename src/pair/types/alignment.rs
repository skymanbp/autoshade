//! What the aligner measured ([`super::super::align`]): the compact
//! [`AlignReport`] the workshop words and the planner reads, and inside it
//! [`AlignDetail`], every number the contract asks the block to report.
//! Pixels are full-resolution px of photo A (the module's units) unless a
//! field says otherwise.

use serde::{Deserialize, Serialize};

use super::{Area, CheckReport, Tier};

/// How well one area of B landed on A after alignment.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RegionFit {
    pub area: Area,
    pub tier: Tier,
    /// The median residual misalignment over the area's textured pixels, px
    /// (module units). `NaN` when the area has no texture to measure on.
    pub err_px: f32,
    /// The 90th percentile of the same residual, px. `NaN` as `err_px`.
    pub p90_px: f32,
    /// The share OF THE AREA (its mask weight) where aligned B has pixels at
    /// all, 0..=1; the rest of the area falls outside B's frame.
    pub covered: f32,
    /// The area's share of A's frame, 0..=1.
    pub share: f32,
}

/// What [`super::super::align`] measured: the global relation of B to A, how
/// well each asked-for area landed, and everything else it measured
/// ([`AlignReport::detail`]).
///
/// The relation is the one [`crate::pair::fixtures::Similarity`] states: a point
/// `a` of A (px from A's centre) is seen at `scale · R(rotation) · a + shift`
/// in B (px from B's centre), `R(θ) = [[cos θ, −sin θ], [sin θ, cos θ]]` in
/// pixel axes (x right, y DOWN), so a positive angle turns B's view of A
/// clockwise on screen.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AlignReport {
    /// B pixels per A pixel along any direction, both at full resolution
    /// (> 1: B sees A's content larger, a longer lens or a closer camera).
    pub scale: f32,
    /// The rotation of B's view of A, degrees, positive clockwise on screen.
    pub rotation_deg: f32,
    /// A's frame as the block saw it, (width, height) px of that frame — the
    /// one size here not in full-resolution px.
    pub size_a: (u32, u32),
    /// B's frame as the block saw it, (width, height) px of that frame.
    pub size_b: (u32, u32),
    /// Full-resolution px of A per px of `size_a` ([`super::PairFrames::full_scale`]):
    /// the factor every px in this report was converted by.
    pub full_scale: f32,
    /// One fit per area the step asked for ([`super::Params::areas`]), in that order.
    pub regions: Vec<RegionFit>,
    /// Everything else the block measured.
    pub detail: AlignDetail,
}

/// `v` rounded to `places` decimals, as the facts print it; non-finite stays
/// non-finite (and becomes JSON `null`).
fn round(v: f32, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (v as f64 * k).round() / k
}

impl AlignReport {
    /// The measure step's facts for the planner: this alignment and `check`
    /// of photo `other`, in the compact form the transcript keeps (it cuts
    /// facts at 600 bytes; three regions and three disagreements come to
    /// about 470). Pixels, the angle and EV at one decimal, the scale and
    /// shares at two; `covered` only where B misses part of the area.
    pub fn facts(&self, other: &str, check: &CheckReport) -> serde_json::Value {
        let regions: Vec<serde_json::Value> = self
            .regions
            .iter()
            .map(|r| {
                let mut o = serde_json::json!({"area": r.area, "tier": r.tier, "err": round(r.err_px, 1)});
                if r.covered < 0.995 {
                    o["covered"] = round(r.covered, 2).into();
                }
                o
            })
            .collect();
        let disagree: Vec<serde_json::Value> = check
            .disagree
            .iter()
            .map(|d| serde_json::json!({"area": d.area, "kind": d.kind, "share": round(d.share, 2), "px": round(d.px, 1)}))
            .collect();
        serde_json::json!({
            "other": other,
            "scale": round(self.scale, 2),
            "rot": round(self.rotation_deg, 1),
            "ev": round(check.ev, 1),
            "regions": regions,
            "disagree": disagree,
            "can": {"replace": check.replace, "borrow_texture": check.borrow_texture},
        })
    }

    /// The share of A's skyline where the alignment had nothing to measure
    /// on, so the position there is the model's estimate: `None` when every
    /// column was measured (within half a per cent) or no skyline was found.
    pub fn skyline_estimated(&self) -> Option<f32> {
        let c = &self.detail.coverage;
        let share = 1.0 - c.measured_share;
        (c.columns > 0 && share >= 0.005).then_some(share)
    }
}

/// The automatic start (step 1). `scale` is the correction to the focal
/// prior; `pan` is in degrees (rotation form) or A px (planar form); `tilt`
/// includes the median elevation offset folded in, and is `None` in the
/// planar form, which does not search it.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Start {
    pub scale: f32,
    pub tilt_deg: Option<f32>,
    pub roll_deg: f32,
    pub pan: f32,
    /// The median elevation offset at the best placement (radians or A px).
    pub dtilt: f32,
    pub outline_ncc: f32,
    pub alt_ncc: f32,
    /// (1 − NCC) best over (1 − NCC) of the best alternative.
    pub uniqueness: f32,
    /// The best placement's overlap, a share of A's azimuth range.
    pub overlap: f32,
    #[serde(skip)]
    pub(crate) grid_tilt: f64,
    #[serde(skip)]
    pub(crate) grid_roll: f64,
    #[serde(skip)]
    pub(crate) pan_raw: f64,
    #[serde(skip)]
    pub(crate) dtilt_raw: f64,
}

/// A median and 90th percentile over `n` values, px.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Spread {
    pub n: usize,
    pub median: f32,
    pub p90: f32,
}

/// One refinement level as it ran.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LevelLog {
    /// Bin of the working copy.
    pub bin: usize,
    pub tile: usize,
    pub search: usize,
    pub tiles: usize,
    pub good: usize,
    /// The residual along each tile's constrained direction after the fit;
    /// `None` when the level stopped (fewer than 12 good tiles, the previous
    /// level's fit kept).
    pub residual: Option<Spread>,
}

/// One candidate of the radial-term selection (step 4).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RadialFit {
    pub k_a_free: bool,
    pub k_b_free: bool,
    pub bic: f64,
    pub n: usize,
    pub m: usize,
    pub k_a: f64,
    pub k_b: f64,
    pub residual: Spread,
}

/// The 1-sigma mapping uncertainty, px: largest on the measured skyline,
/// largest in its unmeasured stretches (`None` when there are none), and at
/// the four corners (top-left, top-right, bottom-left, bottom-right).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Sigma {
    pub skyline_measured_max: f32,
    pub skyline_unmeasured_max: Option<f32>,
    pub corners: [f32; 4],
}

/// Which of A's skyline is measured (step 6): a column is measured when a
/// tile used in the final fit lies within half a coarse tile of it.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Coverage {
    /// The share of A's skyline columns measured, 0..=1; the position in
    /// the rest is carried there by the model, not measured.
    pub measured_share: f32,
    /// A's skyline columns found at all (0: no skyline to speak of).
    pub columns: usize,
    /// The unmeasured stretches, `[x_from, x_to]` px, each at least the half
    /// tile long.
    pub unmeasured_x: Vec<[f32; 2]>,
}

/// B's lateral colour (Block 2 step 1, applied in the warp): channel `c` is
/// read at `C + s_c (u − C)` about B's centre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LateralColour {
    pub s_r: f64,
    pub s_b: f64,
    pub se_r: f64,
    pub se_b: f64,
    pub tiles_r: usize,
    pub tiles_b: usize,
}

/// One scale of an area's similarity (step 7), over its tiles.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScaleStat {
    pub name: &'static str,
    pub n: usize,
    pub ceiling: f32,
    pub norm_peak: f32,
    pub norm_zero: f32,
    /// Over the tiles whose content agrees (normalised peak ≥ 0.8, peak
    /// inside the search), px; `NaN` when none does.
    pub shift_median: f32,
    pub shift_p90: f32,
    pub frac_edge: f32,
}

/// One asked-for area: its tier and the numbers that decided it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegionDetail {
    pub area: Area,
    pub tier: Tier,
    pub reason: String,
    pub finest_usable: Option<&'static str>,
    /// The share of the area's border on A's skyline, and off it.
    pub border_on_skyline: f32,
    pub border_inside: f32,
    /// The largest 1-sigma mapping uncertainty over the area, px.
    pub sigma_max: f32,
    pub scales: Vec<ScaleStat>,
}

/// The fitted model in words: the camera's rotation and the focal ratio
/// (rotation form) or the shift, turn and scale (planar form), and the two
/// radial terms with which of them the selection freed.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct ModelOut {
    pub form: &'static str,
    /// The rotation's angle, degrees (rotation form), or the turn (planar).
    pub rotation_deg: f64,
    /// B's focal length over A's in px (rotation form), or B px per A px.
    pub ratio: f64,
    pub k_a: f64,
    pub k_b: f64,
    pub k_a_free: bool,
    pub k_b_free: bool,
    pub tied: bool,
}

/// Everything [`super::super::align`] measured beyond the fits.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct AlignDetail {
    /// The working copies' sizes, working px, and the frame px per working
    /// px of A and B.
    pub work_a: (u32, u32),
    pub work_b: (u32, u32),
    pub px_a: f64,
    pub px_b: f64,
    /// The focal lengths the start used, each in its own photo's
    /// full-resolution px (`None`: no focal length stated, the planar form).
    pub focal_a_px: Option<f64>,
    pub focal_b_px: Option<f64>,
    pub start: Start,
    pub fit_log: Vec<LevelLog>,
    pub radial: Vec<RadialFit>,
    pub model: ModelOut,
    /// The final fit's skyline tiles (all levels), along each tile's
    /// constrained direction — the prototype's "skyline residual".
    pub skyline_residual: Spread,
    /// The same skyline re-measured on aligned B (what the tiers use, and
    /// what `check` measures again).
    pub skyline_remeasured: Spread,
    /// Contour-to-contour distance of the two skylines (B's sky cut on
    /// aligned B): the parts standing above A's horizon, and all of it.
    pub contour_raised: Spread,
    pub contour_all: Spread,
    /// A's own sky/land edge width, 10–90 %, over its raised outline, px.
    pub edge_width: Spread,
    pub sigma: Sigma,
    pub coverage: Coverage,
    /// The land's content agreed under the skyline model, and the joint
    /// refit with it was kept (its skyline p90 within 1.5 × the skyline-only
    /// one); the joint fit's skyline residual when it ran.
    pub land_agrees: bool,
    pub joint_used: bool,
    pub joint_skyline: Option<Spread>,
    pub lateral_colour: Option<LateralColour>,
    pub regions: Vec<RegionDetail>,
    /// The fitted mapping between the frames as loaded, frame px of A and B.
    #[serde(skip)]
    pub(crate) mapping: Option<crate::pair::align::model::Model>,
}

impl AlignDetail {
    /// Where A's frame point `(x, y)` (pixel centres at `k + 0.5`, px of the
    /// frame as loaded) is seen in B's frame, under the fitted mapping (B's
    /// lateral colour aside: this is green's position); `NaN` with no mapping.
    pub fn a_to_b(&self, x: f64, y: f64) -> [f64; 2] {
        self.mapping.as_ref().map_or([f64::NAN; 2], |m| m.map(x, y))
    }
}

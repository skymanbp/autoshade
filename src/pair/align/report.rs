//! What the aligner measured beyond [`crate::pair::AlignReport`] (whose
//! fields the workshop and the window already read and which stays as it
//! is), and the typed reason it refuses. Pixels are px of the frame the
//! block was handed (`AlignReport::size_a`'s frame for A), unless a field
//! says "working px".

use serde::Serialize;

use crate::pair::{Area, Refusal, Tier};

/// Why the aligner refused, with the contract's numbers (`blocks.md`,
/// "Refusal (numbers)"). Each maps onto one of [`Refusal`]'s existing kinds
/// ([`AlignRefusal::refusal`]) — the kinds the workshop and the window
/// already word — and this keeps the reason itself.
#[derive(Debug, Clone, PartialEq, Serialize, thiserror::Error)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum AlignRefusal {
    /// The coarse optimum sits on the edge of the searched scale, tilt or
    /// roll range.
    #[error("coarse optimum on the edge of the searched range: {}", .params.join(", "))]
    SearchEdge { params: Vec<String>, start: Box<Start> },
    /// The outline similarity (NCC of the high-passed profiles) is under 0.8.
    #[error("outline similarity {ncc:.3} < 0.8")]
    OutlineDissimilar { ncc: f32, start: Box<Start> },
    /// (1 − NCC) of the best placement exceeds half that of the best
    /// placement whose pan differs by over 10 % of A's azimuth range.
    #[error("outline placement not unique: (1-NCC) best {best:.3} > 0.5 x alternative {alt:.3}")]
    NotUnique { best: f32, alt: f32, start: Box<Start> },
    /// No placement overlaps 30 % of A's azimuth range.
    #[error("outline overlap {share:.2} < 0.30 of the frame's azimuth range")]
    Overlap { share: f32 },
    /// Fewer than 12 tiles with an NCC peak over 0.6 at the first
    /// refinement level.
    #[error("first refinement level: {good} tiles with peak > 0.6 (< 12)")]
    FewTiles { good: usize },
    /// No sky component touching the top edge with 5 % of the frame.
    #[error("no sky component touching the top edge with >= 5 % of the frame ({share:.3})")]
    NoSky { share: f32 },
}

impl AlignRefusal {
    /// The workshop's kind: too little overlap is [`Refusal::NoOverlap`];
    /// every other reason is that the sky's border — the outline the whole
    /// alignment hangs on — cannot be placed on the other photo
    /// ([`Refusal::NoBorder`] of the sky).
    pub fn refusal(&self) -> Refusal {
        match self {
            AlignRefusal::Overlap { share } => Refusal::NoOverlap { share: *share },
            _ => Refusal::NoBorder { area: Area::Sky },
        }
    }
}

/// The automatic start (step 1). `scale` is the correction to the focal
/// prior; `pan` is in degrees (rotation form) or A px (planar form); `tilt`
/// includes the median elevation offset folded in, and is `None` in the
/// planar form, which does not search it.
#[derive(Debug, Clone, PartialEq, Serialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sigma {
    pub skyline_measured_max: f32,
    pub skyline_unmeasured_max: Option<f32>,
    pub corners: [f32; 4],
}

/// Which of A's skyline is measured (step 6): a column is measured when a
/// tile used in the final fit lies within half a coarse tile of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Coverage {
    pub measured_share: f32,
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
#[derive(Debug, Clone, PartialEq, Serialize)]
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

/// Everything [`super::align_detailed`] measured.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AlignDetail {
    /// The working copies' sizes, and the frame px per working px of A and B.
    pub work_a: (u32, u32),
    pub work_b: (u32, u32),
    pub px_a: f64,
    pub px_b: f64,
    /// The focal lengths in frame px the start used, and their source
    /// ("metadata", or "none": the planar form).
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
    /// The fitted mapping in frame px of A and B.
    #[serde(skip)]
    pub(crate) mapping: super::model::Model,
}

impl AlignDetail {
    /// Where A's frame point `(x, y)` (pixel centres at `k + 0.5`) is seen in
    /// B's frame, under the fitted mapping (B's lateral colour aside: this is
    /// green's position).
    pub fn a_to_b(&self, x: f64, y: f64) -> [f64; 2] {
        self.mapping.map(x, y)
    }
}

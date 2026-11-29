//! What the pixel stages did: each stage's report with everything it
//! measured in its `detail`, the program's own [`Caveat`]s, and the
//! [`CompositeReport`] that holds them all. Pixels are full-resolution px
//! of photo A (a composite runs at full size); shares are of A's frame
//! unless a field says otherwise.

use serde::Serialize;

use super::{AlignReport, Area, CheckReport};

/// What [`crate::pair::replace`] did.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct ReplaceReport {
    pub area: Area,
    /// The share of A's frame that now carries B's pixels (mask weight).
    pub replaced_share: f32,
    /// The median ΔE across the seam: between the pixels just inside and just
    /// outside the feathered border.
    pub seam_de: f32,
    pub detail: ReplaceDetail,
}

/// What [`crate::pair::match_light`] did to the replaced area.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct LightReport {
    pub area: Area,
    /// The exposure the area was moved by, EV (negative: darkened).
    pub ev: f32,
    /// The per-channel LINEAR gain applied, R, G, B.
    pub gain: [f32; 3],
    /// The median ΔE between the area's border band and A's surround across
    /// it, before and after.
    pub de_before: f32,
    pub de_after: f32,
    pub detail: LightDetail,
}

/// What [`crate::pair::match_grain`] did. Grain is the standard deviation of the
/// high-pass residual of sRGB-encoded luma (0..1 code values).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct GrainReport {
    pub area: Area,
    /// Grain inside the area over grain of A's surround, before.
    pub ratio_before: f32,
    /// The same ratio after: the block's aim is 1.
    pub ratio_after: f32,
    /// The surround's grain, code values.
    pub surround: f32,
    pub detail: GrainDetail,
}

/// What [`crate::pair::dehaze`] removed. The model is ADDITIVE,
/// `I = J + airlight · (1 − t)`, in LINEAR light: the haze is light laid on
/// the scene and is subtracted, never divided out.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct HazeReport {
    pub area: Area,
    /// The airlight estimated, linear R, G, B in 0..=1.
    pub airlight: [f32; 3],
    /// The lowest and highest transmission over the area, 0..=1 (1 = clear).
    pub t_min: f32,
    pub t_max: f32,
    /// The mean linear light removed over the area, 0..=1 of full scale.
    pub removed: f32,
    pub detail: HazeDetail,
}

/// A thing the program says itself after a measure or a composite, from
/// report numbers only. The workshop turns each into a line
/// (`CANNOT_VIEWPOINT` ...).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "caveat", rename_all = "snake_case")]
pub enum Caveat {
    /// The area's texture cannot be borrowed pixel for pixel (tier below
    /// `Pixel`), so only a whole replacement was possible.
    NoTexture { area: Area },
    /// Part of the area was seen from another viewpoint (a `Geometry`
    /// disagreement: its detail found again at a shift of `px`, A's
    /// full-resolution px), which no pixel block undoes. `share` of the area.
    Viewpoint { area: Area, share: f32, px: f32 },
    /// Part of the area shows other detail in B (a `Content` disagreement:
    /// measurable, but no shift finds it). `share` of the area.
    OtherDetail { area: Area, share: f32 },
    /// Part of the area has too little detail above the noise for the two
    /// photos to be compared there (`NoDetail`). `share` of the area.
    NoDetail { area: Area, share: f32 },
    /// Part of the area is lit differently (a `Light` disagreement the light
    /// match cannot reach, such as a moved shadow). `share` of the area.
    Light { area: Area, share: f32 },
    /// Part of the area lies outside B's frame and kept A's pixels. `share`
    /// of the area.
    Uncovered { area: Area, share: f32 },
    /// Part of A's skyline had nothing for the alignment to measure on, so
    /// the position there is the model's estimate. `share` of the skyline.
    SkylineEstimated { share: f32 },
    /// The dehaze left part of the haze it found in place, because removing
    /// more would go below B's noise. `share` of the modelled haze.
    HazeLeft { area: Area, share: f32 },
    /// The dehaze found no haze over the area, so it removed none.
    NoHaze { area: Area },
    /// The dehaze measured no haze on `faces` steep faces above the horizon
    /// (no clear colour-line minimum), so it removed none there.
    FacesKeptHaze { faces: usize },
    /// The dehaze did not run, and why (a [`HazeOutcome`] other than
    /// `Removed` and `NoHaze`).
    HazeNotRun { area: Area, why: HazeOutcome },
    /// The light match fell back to one ratio per channel: a finer scale did
    /// no better on held-out blocks (`flat` and `best` their errors), or the
    /// area held too few blocks to test one (both `None`).
    LightOneRatio { area: Area, flat: Option<f32>, best: Option<f32> },
    /// `count` of A's own lights were kept out of the light match.
    LightsKeptOut { count: usize },
}

/// What [`crate::pair::composite`] did, stage by stage, in the chain's order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CompositeReport {
    pub align: AlignReport,
    pub check: CheckReport,
    pub replace: ReplaceReport,
    /// `None` when the stage was not asked for ([`super::Params`]).
    pub haze: Option<HazeReport>,
    pub light: Option<LightReport>,
    pub grain: Option<GrainReport>,
    /// The share of A's frame that now carries B's pixels.
    pub replaced_share: f32,
    /// The median ΔE across the seam after every stage.
    pub seam_de: f32,
    /// Placed pixels clamped into 0..=1 at the end.
    pub clipped_px: usize,
    pub caveats: Vec<Caveat>,
    /// What each fill photo added to B's layer, in their order, and the fill
    /// photos left out.
    pub fills: Vec<crate::pair::FillReport>,
    pub fills_refused: Vec<super::FillRefused>,
}

/// How the placed area's border was made.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(tag = "border", rename_all = "snake_case")]
pub enum Border {
    /// The whole frame: no border.
    #[default]
    None,
    /// The box: a ramp `px` wide inside its edge.
    Feather { px: f32 },
    /// A cut area, soft inside B's measured edge: `half_width = p90 / 2 + 0.5`.
    Measured { half_width: f32, p90: f32, profiles: usize },
    /// A cut area whose edge on B could not be measured: `feather_px / 2`.
    Fallback { half_width: f32, profiles: usize },
}

/// The counts the contract asks of a replace, beside the replace report.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct ReplaceDetail {
    pub border: Border,
    /// Pixels whose bytes differ from A outside the region (`p = 0` and not
    /// in the fill band): the contract's refusal count, which must be 0.
    pub differ_outside: usize,
    /// Pixels with `0 < p < 1`.
    pub soft_px: usize,
    /// The mean weight the soft edge gave the unmixed estimate over the
    /// plain mix (0 = plain everywhere, 1 = unmixed everywhere), and the
    /// soft pixels weighted at least one half.
    pub unmixed_share: f32,
    pub unmixed_px: usize,
    /// Pixels with `p > 0`.
    pub placed_px: usize,
    /// The fill band: pixels whose A side is A's other side reflected inward
    /// from its safe part, and that safe margin, px (`None`: A's edge could
    /// not be measured, margin 0).
    pub fill_px: usize,
    pub safe_margin: Option<u32>,
    /// Pixels near A's border where B's own silhouette differs from A's.
    pub silhouette_moved_px: usize,
    /// The distance between A's and B's silhouettes along the raised
    /// outline, full-resolution px (`None`: no raised outline both cover).
    pub contour_raised: Option<super::Spread>,
    /// The share of the area (its mask weight) that B does not cover.
    pub uncovered: f32,
}

/// How the dehaze ended.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum HazeOutcome {
    /// Haze was measured and removed (as far as the noise floor allows).
    #[default]
    Removed,
    /// No sky mask was cut on A: no horizon, no airlight; nothing removed.
    NoSky,
    /// No column has B's sky just above the far horizon; nothing removed.
    NoAirlight,
    /// Fewer than 3 rows below the horizon hold 50 ground cells outside the
    /// butte columns: the ground plane cannot be fitted; nothing removed.
    TooFewRows { rows: usize },
    /// The ground-plane fit's rms exceeds 0.05; nothing removed.
    PoorGroundFit { rms: f32 },
    /// A ground-plane parameter ended on the edge of its searched range
    /// (`c`, `y0` or `delta`); nothing removed.
    FitOnBound { parameter: &'static str },
    /// Every cell's modelled haze is 0.
    NoHaze,
}

/// The ground plane fitted to B.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PlaneFit {
    pub c_px: f32,
    /// The plane's vanishing row, A px.
    pub y0: f32,
    pub delta: f32,
    pub rms: f32,
    pub rows: usize,
}

/// One rock component above the horizon and its colour line.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Component {
    /// Its column and row span, A px.
    pub x: [usize; 2],
    pub y: [usize; 2],
    pub cells: usize,
    /// The haze removed on it (0 when the minimum is not clear).
    pub h_b: f32,
    pub clear: bool,
    pub resid_at_0: f32,
    pub resid_at_min: f32,
    pub h_at_min: f32,
}

/// What the dehaze measured, removed and left.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct HazeDetail {
    pub outcome: HazeOutcome,
    /// A's horizon row, px.
    pub horizon_row: Option<usize>,
    /// The airlight read, linear R, G, B, and its column spread (p10 and p90
    /// over the median).
    pub airlight: Option<[f32; 3]>,
    pub airlight_spread: Option<[[f32; 3]; 2]>,
    pub plane: Option<PlaneFit>,
    pub components: Vec<Component>,
    /// The share of ground cells the noise floor limited.
    pub limited_share: f32,
    /// The haze left in limited cells, median and p90 (fraction of airlight).
    pub left_median: f32,
    pub left_p90: f32,
    /// The mean modelled and removed haze fraction over the placed ground
    /// cells, and the share of the modelled haze left in place.
    pub modelled_mean: f32,
    pub removed_mean: f32,
    pub left_share: f32,
    /// Per 8 px cell, whether the noise floor limited it (row-major).
    #[serde(skip)]
    pub limited: Vec<bool>,
}

/// Why the light match's scale is what it is.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScaleChoice {
    /// A scale won the cross-validation.
    #[default]
    Chosen,
    /// FLAT won: one ratio per channel.
    FlatWon,
    /// Too few 512 px blocks with data to fold five ways: one ratio per channel.
    TooFewBlocks,
}

/// One candidate scale's held-out error.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CvPoint {
    /// px; `None` = FLAT.
    pub scale_px: Option<f32>,
    pub rms_log_err: f32,
    pub n: usize,
}

/// What the light match chose and carried.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct LightDetail {
    /// s*, px; `None` = FLAT.
    pub scale_px: Option<f32>,
    pub choice: ScaleChoice,
    pub cv: Vec<CvPoint>,
    /// A's own haze light, the range and the middle used (linear R, G, B).
    pub haze_light_range: [[f32; 3]; 2],
    pub haze_light_used: [f32; 3],
    /// A's noise carried into the gain: median relative luminance noise.
    pub noise_carried: f32,
    /// A's own lights (bright compact patches B does not have) left out of
    /// the fit: how many, and the pixels masked.
    pub lights: usize,
    pub light_px: usize,
}

/// One channel's grain table: per brightness bin, the tile count, the bin's
/// median brightness and per band the 10th-percentile amplitude (`None`
/// under 5 tiles).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Table {
    pub n: Vec<usize>,
    pub level_median: Vec<Option<f32>>,
    pub amp: [Vec<Option<f32>>; 5],
}

/// What the grain match measured and did, per channel (R, G, B), band and
/// brightness bin.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct GrainDetail {
    /// The brightness bins' edges, linear G.
    pub edges: Vec<f32>,
    /// A's own region of the same kind: the target.
    pub target: Vec<Table>,
    pub before: Vec<Table>,
    pub after: Vec<Table>,
    /// Placed ÷ target per channel, band, bin; `None` where either is unmeasured.
    pub ratio_before: Vec<Vec<Vec<Option<f32>>>>,
    pub ratio_after: Vec<Vec<Vec<Option<f32>>>>,
    /// The (channel, band, bin) cells where the placed grain already met A's
    /// and nothing was added (the contract's refusal rule).
    pub held: Vec<(usize, usize, usize)>,
    /// The band variance synthesised per channel, band and bin.
    pub added: Vec<Vec<Vec<f32>>>,
}

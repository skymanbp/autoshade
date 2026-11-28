//! The pair blocks' contract: what goes in, what comes out, and every way a
//! block says no.
//!
//! Units, once for the whole module. **Pixels** (`px`) are pixels of photo A's
//! frame as it was loaded into the [`PairFrames`] the block was handed —
//! [`AlignReport::size_a`] says which size that is, so a number measured on a
//! working copy is never read as a full-size one. **Shares** are fractions in
//! 0..=1, of A's frame unless the field says otherwise; a soft mask counts
//! each pixel by its weight. **ΔE** is CIE76 — the Euclidean distance in
//! CIELAB (D65) of the sRGB-encoded pixels — the distance the zoned fit
//! already reports in. **EV** is log2 of a ratio of LINEAR Rec. 709 luminance
//! (`stack::luma`), positive when B is the brighter.
//!
//! Every report derives `Serialize`: the workshop turns them into the
//! planner's facts ([`AlignReport::facts`] is the compact form for a measure)
//! and into the program's own lines, from these numbers only.

use serde::{Deserialize, Serialize};

/// Where on photo A a block works. Every area is a soft mask on A's frame
/// ([`super::regions`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    /// The whole frame.
    All,
    /// The sky, as the segmenter cuts it on A.
    Sky,
    /// Everything that is not sky: 1 − the sky mask.
    Ground,
    /// The main subject, as the segmenter cuts it on A.
    Subject,
    /// The box the user drew ([`Rect`], carried by [`Masks::region`]).
    Box,
}

impl Area {
    /// The area's name as the planner writes it.
    pub fn name(self) -> &'static str {
        match self {
            Area::All => "all",
            Area::Sky => "sky",
            Area::Ground => "ground",
            Area::Subject => "subject",
            Area::Box => "box",
        }
    }
}

/// A box on A's frame, each edge a fraction 0..=1 of the frame's width
/// (`left`, `right`) or height (`top`, `bottom`), measured from the top-left
/// corner. A pixel is inside when its CENTRE is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// How far an area of B can be trusted to sit on A.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// Pixel for pixel: texture can be borrowed across.
    Pixel,
    /// The outline lines up but the texture does not (parallax, a moved
    /// viewpoint): the area can be replaced whole, never blended pixel-wise.
    Outline,
    /// Not even the outline: the area's border cannot be placed on A.
    None,
}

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

/// What [`super::align`] measured: the global relation of B to A and how well
/// each asked-for area landed.
///
/// The relation is the one [`super::fixtures::Similarity`] states: a point
/// `a` of A (px from A's centre) is seen at `scale · R(rotation) · a + shift`
/// in B (px from B's centre), `R(θ) = [[cos θ, −sin θ], [sin θ, cos θ]]` in
/// pixel axes (x right, y DOWN), so a positive angle turns B's view of A
/// clockwise on screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlignReport {
    /// B pixels per A pixel along any direction (> 1: B sees A's content
    /// larger, a longer lens or a closer camera).
    pub scale: f32,
    /// The rotation of B's view of A, degrees, positive clockwise on screen.
    pub rotation_deg: f32,
    /// A's frame as the block saw it, (width, height) px.
    pub size_a: (u32, u32),
    /// B's frame as the block saw it, (width, height) px of B.
    pub size_b: (u32, u32),
    /// One fit per area the step asked for ([`Params::areas`]), in that order.
    pub regions: Vec<RegionFit>,
}

/// What kind of disagreement a part of the pair shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisagreeKind {
    /// The content is the same but sits elsewhere (parallax, a moved
    /// viewpoint).
    Geometry,
    /// The content is the same and in place but lit differently (a shadow
    /// that moved, a lamp).
    Light,
    /// The content itself differs (something came or went).
    Content,
}

/// One kind of disagreement inside one area.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Disagreement {
    pub area: Area,
    pub kind: DisagreeKind,
    /// The share OF THE AREA flagged with this kind, 0..=1.
    pub share: f32,
    /// The median residual misalignment over the flagged pixels, px.
    pub px: f32,
}

/// What [`super::check`] found: where A and B disagree, and what that leaves
/// possible.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckReport {
    /// Every disagreement over a share worth naming, largest share first.
    pub disagree: Vec<Disagreement>,
    /// B's exposure relative to A over the covered agreeing pixels, EV.
    pub ev: f32,
    /// The areas whose border tier is `Pixel` or `Outline`: B's area can be
    /// put in whole.
    pub replace: Vec<Area>,
    /// The areas at tier `Pixel`: B's texture can be borrowed pixel for pixel.
    pub borrow_texture: Vec<Area>,
}

/// What [`super::replace`] did.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReplaceReport {
    pub area: Area,
    /// The share of A's frame that now carries B's pixels (mask weight).
    pub replaced_share: f32,
    /// The median ΔE across the seam: between the pixels just inside and just
    /// outside the feathered border.
    pub seam_de: f32,
}

/// What [`super::match_light`] did to the replaced area.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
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
}

/// What [`super::match_grain`] did. Grain is the standard deviation of the
/// high-pass residual of sRGB-encoded luma (0..1 code values).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GrainReport {
    pub area: Area,
    /// Grain inside the area over grain of A's surround, before.
    pub ratio_before: f32,
    /// The same ratio after: the block's aim is 1.
    pub ratio_after: f32,
    /// The surround's grain, code values.
    pub surround: f32,
}

/// What [`super::dehaze`] removed. The model is ADDITIVE,
/// `I = J + airlight · (1 − t)`, in LINEAR light: the haze is light laid on
/// the scene and is subtracted, never divided out.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HazeReport {
    pub area: Area,
    /// The airlight estimated, linear R, G, B in 0..=1.
    pub airlight: [f32; 3],
    /// The lowest and highest transmission over the area, 0..=1 (1 = clear).
    pub t_min: f32,
    pub t_max: f32,
    /// The mean linear light removed over the area, 0..=1 of full scale.
    pub removed: f32,
}

/// A thing the program says itself after a composite, from report numbers
/// only. The workshop turns each into a line (`CANNOT_VIEWPOINT` ...).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "caveat", rename_all = "snake_case")]
pub enum Caveat {
    /// The area's texture cannot be borrowed pixel for pixel (tier below
    /// `Pixel`), so only a whole replacement was possible.
    NoTexture { area: Area },
    /// Part of the area was seen from another viewpoint (a `Geometry`
    /// disagreement), which no pixel block undoes. `share` of the area.
    Viewpoint { area: Area, share: f32 },
    /// Part of the area is lit differently (a `Light` disagreement the light
    /// match cannot reach, such as a moved shadow). `share` of the area.
    Light { area: Area, share: f32 },
    /// Part of the area lies outside B's frame and kept A's pixels. `share`
    /// of the area.
    Uncovered { area: Area, share: f32 },
}

/// What [`super::composite`] did, stage by stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompositeReport {
    pub align: AlignReport,
    pub check: CheckReport,
    /// `None` when the stage was not asked for ([`Params`]).
    pub light: Option<LightReport>,
    pub grain: Option<GrainReport>,
    pub haze: Option<HazeReport>,
    /// The share of A's frame that now carries B's pixels.
    pub replaced_share: f32,
    /// The median ΔE across the seam after every stage.
    pub seam_de: f32,
    pub caveats: Vec<Caveat>,
}

/// Why a block, a mask or a pre-flight said no. Typed, so the workshop picks
/// its line from the kind and never parses a message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refusal {
    /// The block's body is not written yet.
    #[error("the {block} block is not built yet")]
    NotBuilt { block: String },
    /// The photo named as the other one is not on the bench.
    #[error("photo {other} is not on the bench")]
    OtherNotOnBench { other: String },
    /// The photo named as the other one is the canvas photo itself.
    #[error("photo {other} is the canvas photo itself")]
    OtherIsCanvas { other: String },
    /// A box was asked for and none is drawn.
    #[error("no box is drawn on the photo")]
    NoBox,
    /// The area needs the segmenter and none was given.
    #[error("the {area:?} area needs the segmenter, and none is available")]
    NoSegmenter { area: Area },
    /// The segmenter ran and failed.
    #[error("the segmenter could not cut the {area:?} area: {why}")]
    SegmenterFailed { area: Area, why: String },
    /// The area covers under 1 % of the frame.
    #[error("the {area:?} area covers only {share:.4} of the frame (under 1 %)")]
    TooSmall { area: Area, share: f32 },
    /// The area's border could not be placed on A (tier `None`).
    #[error("the border of the {area:?} area cannot be placed on the other photo")]
    NoBorder { area: Area },
    /// B covers too little of A for a block to work on.
    #[error("the other photo covers only {share:.3} of this one")]
    NoOverlap { share: f32 },
    /// A stack needs one framing: the two frames differ in size.
    #[error("the frames differ in size ({a:?} and {b:?}) — a stack needs one framing")]
    NotSameSize { a: (u32, u32), b: (u32, u32) },
    /// A stack needs one lens frame: the lens geometry in the pixels differs.
    #[error("the frames are not in one lens frame — a stack needs one frame")]
    NotSameLens,
    /// A photo could not be read.
    #[error("photo {photo} could not be read: {why}")]
    Unreadable { photo: String, why: String },
    /// A stop was asked for between stages.
    #[error("stopped")]
    Cancelled,
}

impl Refusal {
    /// The refusal in one English sentence.
    pub fn why(&self) -> String {
        self.to_string()
    }

    /// [`Refusal::NotBuilt`] for `block`.
    pub fn not_built(block: &str) -> Self {
        Refusal::NotBuilt { block: block.to_string() }
    }
}

/// One photo's pixels: sRGB-ENCODED floats in 0..=1, read through sixteen
/// bits ([`crate::stack::pixels16`], the form the stack merges in), row-major,
/// `w × h`, with the lens geometry baked into them.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub px: Vec<[f32; 3]>,
    pub w: usize,
    pub h: usize,
    /// The lens geometry in the pixels, as [`crate::render::Master::baked`]
    /// reports it; `None` in the sensor frame.
    pub baked: Option<crate::render::BakedGeometry>,
}

impl Frame {
    /// (width, height) as the reports state sizes.
    pub fn size(&self) -> (u32, u32) {
        (self.w as u32, self.h as u32)
    }

    /// The pixels as a 16-bit image ([`crate::stack::image16`]); `None` when
    /// the size does not fit one.
    pub fn image(&self) -> Option<image::DynamicImage> {
        crate::stack::image16(&self.px, self.w, self.h)
    }
}

/// What a photo's metadata says about its lens ([`super::load::optics`]):
/// the focal length, mm, and the lens's name; `None` where it says nothing.
/// The aligner's automatic start takes its focal prior from here.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Optics {
    pub focal_mm: Option<f32>,
    pub lens: Option<String>,
}

/// Photo A (the canvas photo, whose frame every output is in) and photo B
/// (the other one), both through A's base settings ([`super::load`]). The two
/// may differ in size and lens.
#[derive(Debug, Clone, PartialEq)]
pub struct PairFrames {
    pub a: Frame,
    pub b: Frame,
    /// A's and B's [`Optics`], A first.
    pub optics: [Optics; 2],
}

/// A soft mask on A's frame: one weight in 0..=1 per pixel, row-major.
#[derive(Debug, Clone, PartialEq)]
pub struct SoftMask {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
}

impl SoftMask {
    /// The mask's share of its frame: the mean weight, 0..=1.
    pub fn share(&self) -> f32 {
        if self.v.is_empty() {
            return 0.0;
        }
        (self.v.iter().map(|&x| x as f64).sum::<f64>() / self.v.len() as f64) as f32
    }
}

/// The masks a pair block may read, all on A's frame at one size: the two
/// the segmenter cuts (when they were asked for) and the user's box. The
/// other areas are derived from these ([`Masks::get`], in `regions`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Masks {
    pub w: usize,
    pub h: usize,
    pub sky: Option<SoftMask>,
    pub subject: Option<SoftMask>,
    pub region: Option<Rect>,
}

/// What a step asks of the pair blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Params {
    /// The areas [`super::align`] reports a fit for and [`super::check`]
    /// looks in.
    pub areas: Vec<Area>,
    /// The area [`super::replace`] and [`super::composite`] put B's pixels
    /// into.
    pub area: Area,
    /// Run the light match, the grain match and the dehaze in a composite.
    pub light: bool,
    pub grain: bool,
    pub dehaze: bool,
    /// The width of the replaced area's soft border, px.
    pub feather_px: f32,
}

impl Default for Params {
    /// The whole frame measured and replaced, every stage on, an 8 px border.
    fn default() -> Self {
        Params { areas: vec![Area::All], area: Area::All, light: true, grain: true, dehaze: true, feather_px: 8.0 }
    }
}

/// [`super::align`]'s pixels: B resampled onto A's frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Aligned {
    /// B on A's frame, A's size, sRGB-encoded as [`Frame::px`].
    pub b_on_a: Frame,
    /// Where `b_on_a` came from inside B; `false` where B has no pixels and
    /// `b_on_a` holds A's own.
    pub covered: Vec<bool>,
    /// The residual misalignment left at each pixel, px; `NaN` where it
    /// could not be measured (no texture, not covered).
    pub residual_px: Vec<f32>,
}

/// [`super::check`]'s map, on A's frame: the disagreement kind at each pixel,
/// `None` where A and B agree or B does not reach.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub w: usize,
    pub h: usize,
    pub kind: Vec<Option<DisagreeKind>>,
}

/// A pixel block's output: a picture in A's frame and the soft mask of where
/// B's pixels went into it.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    pub picture: Frame,
    pub placed: SoftMask,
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
}

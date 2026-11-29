//! The pair blocks' types: what goes in, what comes out, and every way a
//! block says no.
//!
//! Units, once for the whole module. **Pixels** (`px`) in a report are
//! FULL-RESOLUTION pixels of photo A, whatever size the block was handed:
//! each block converts at the place it measures, by the known scale of the
//! frames it was given ([`PairFrames::full_scale`]), so a measure on a
//! working copy and a composite at full size state one pixel the same way
//! and the tiers' thresholds mean the same at any working size.
//! [`AlignReport::size_a`] is the one size given as seen. **Shares** are fractions in
//! 0..=1, of A's frame unless the field says otherwise; a soft mask counts
//! each pixel by its weight. **ΔE** is CIE76 — the Euclidean distance in
//! CIELAB (D65) of the sRGB-encoded pixels — the distance the zoned fit
//! already reports in. **EV** is log2 of a ratio of LINEAR Rec. 709 luminance
//! (`stack::luma`), positive when B is the brighter.
//!
//! Every report derives `Serialize`: the workshop turns them into the
//! planner's facts ([`AlignReport::facts`] is the compact form for a measure)
//! and into the program's own lines, from these numbers only. A report
//! carries everything its block measured ([`AlignReport::detail`], each
//! stage report's `detail`), so no second channel exists beside it. The
//! alignment's reports are in [`alignment`], the pixel stages' in [`stages`].

use serde::{Deserialize, Serialize};

mod alignment;
mod stages;

pub use alignment::*;
pub use stages::*;

/// Where on photo A a block works. Every area is a soft mask on A's frame
/// ([`super::regions`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    /// The whole frame.
    #[default]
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
    /// The content itself differs (something came or went): measurable,
    /// but no shift finds it again.
    Content,
    /// Neither photo has detail above its noise there, so nothing could be
    /// compared.
    #[serde(rename = "no_detail")]
    NoDetail,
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

/// Why a block, a mask or a pre-flight said no. Typed, so the workshop picks
/// its line from the kind and never parses a message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refusal {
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
    /// The aligner's start: no sky touching the top edge over 5 % of A.
    #[error("this photo has no sky reaching its top edge over 5 % of the frame (only {share:.3}), and the alignment hangs on the skyline")]
    NoSky { share: f32 },
    /// The aligner's start: the best match of the two skylines lies on the
    /// edge of the turns and sizes it tries (`params`: scale, tilt, roll).
    #[error("the two skylines match best at the edge of what was tried ({}), so the match cannot be trusted", .params.join(", "))]
    SearchEdge { params: Vec<String>, similarity: f32 },
    /// The aligner's start: the two skylines' shapes are unlike (normalised
    /// similarity under 0.8).
    #[error("the two skylines do not have the same shape (similarity {similarity:.2}, at least 0.80 needed)")]
    SkylinesUnlike { similarity: f32 },
    /// The aligner's start: another placement explains the skyline nearly as
    /// well — `(1 − similarity)` of the best over half that of the best
    /// other placement.
    #[error("the skyline fits in more than one place (mismatch {best:.3} against {alt:.3} elsewhere; the best must be under half)")]
    SkylineAmbiguous { best: f32, alt: f32 },
    /// The aligner's start: the two skylines overlap over under 30 % of A's
    /// width (as angles).
    #[error("the two skylines overlap over only {share:.2} of this photo's width (at least 0.30 needed)")]
    SkylineOverlap { share: f32 },
    /// The aligner's refinement: under 12 places along the skyline matched.
    #[error("only {good} places along the skyline could be matched (at least 12 needed)")]
    FewTiles { good: usize },
    /// The machine's free memory does not hold what the composite needs at
    /// full size, MB.
    #[error("the composite needs about {need_mb} MB of memory and {free_mb} MB is free")]
    NoMemory { need_mb: u64, free_mb: u64 },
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
    /// Each photo's full-resolution pixels per pixel of its frame here, A
    /// first: 1 at full size, about 4.7 for a 9568 px photo loaded at 2048.
    /// Every px a block reports is multiplied by A's.
    pub full_scale: [f64; 2],
}

/// A fill photo for a composite ([`super::composite`]): its frame through
/// A's base settings, its [`Optics`] and its full-resolution px per px of
/// that frame, as [`PairFrames`] holds B's.
#[derive(Debug, Clone, PartialEq)]
pub struct FillFrame {
    pub frame: Frame,
    pub optics: Optics,
    pub full_scale: f64,
}

/// A fill photo the align block would not place (or that does not reach past B),
/// left out of the composite: its place among the fill photos, from 0, and
/// why.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FillRefused {
    pub photo: usize,
    pub refusal: Refusal,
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
/// `None` where A and B agree, where B does not reach, and outside the
/// asked-for areas and their border band.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub w: usize,
    pub h: usize,
    pub kind: Vec<Option<DisagreeKind>>,
    /// Pixels inside the asked-for areas (or their border band) that B does
    /// not reach.
    pub outside: Vec<bool>,
}

impl Map {
    /// The map with its long edge at most `edge` px, each pixel the nearest
    /// one's: what is kept of a full-size map to draw it.
    pub fn shrunk(&self, edge: usize) -> Map {
        let k = (self.w.max(self.h) as f64 / edge.max(1) as f64).max(1.0);
        let (w, h) = (((self.w as f64 / k).round() as usize).max(1), ((self.h as f64 / k).round() as usize).max(1));
        let at = |i: usize| {
            let (x, y) = ((((i % w) as f64 + 0.5) * k) as usize, (((i / w) as f64 + 0.5) * k) as usize);
            y.min(self.h - 1) * self.w + x.min(self.w - 1)
        };
        Map { w, h, kind: (0..w * h).map(|i| self.kind[at(i)]).collect(), outside: (0..w * h).map(|i| self.outside[at(i)]).collect() }
    }
}

/// A pixel block's output: a picture in A's frame and the soft mask of where
/// B's pixels went into it.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    pub picture: Frame,
    pub placed: SoftMask,
    /// The pixels along a cut area's content border (within reach of B's
    /// soft edge on either side of A's silhouette), which the seam measure
    /// leaves out: across sky and ground the two sides differ by what they
    /// are, not by a fault of the seam. Empty for a box and the whole frame.
    pub content_edge: Vec<bool>,
}


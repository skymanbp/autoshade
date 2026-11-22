//! The STATEMENT path of the analysis: the vision model states the finished
//! LOOK of each area of the frame in CIELAB numbers
//! ([`crate::advisor::statement`]), the frame is moved to those numbers
//! ([`crate::advisor::look::moved`]) — a synthetic target that is the same
//! photograph pixel for pixel — and the ordinary same-scene reverse fit
//! ([`super::fit_run::run_fit`]) finds the recipe that renders it.
//!
//! Two kinds of frame:
//! * a FRESH analysis — the fit's own source developed under the photo's
//!   calibration ("the room the solve runs in"), a camera RAW or a baked file
//!   alike ([`super::fit_source`]);
//! * an ADJUST — the current edit developed on a source built under that
//!   edit's own calibration, so the model sees the photograph as it looks
//!   now and the target is the current look moved. The fit still solves from
//!   the calibration (it takes no user edits as its base), and the edit's
//!   non-look state — framing, manual lens corrections, the photographer's
//!   own masks, the post-crop vignette, retouching, pixel layers and lens
//!   blur — is carried onto the fitted recipe afterwards ([`carry_base_state`]).
//!   So that the carried masks and vignette are not applied twice, the fit's
//!   target is the frame WITHOUT them plus the move the model stated.
//!
//! Everything that touches the outside — the source develop, the segmenter,
//! the reference pictures, the fit, the deliverable render — goes through
//! [`StatementTools`], so the tests drive the path with fakes.

use std::cell::RefCell;
use std::path::Path;

use anyhow::{Context, Result};

use crate::advisor::look::{self, AreaLook, AreaName, AreaStatement};
use crate::advisor::statement::{Revision, ShownReference, Statement, StatementAsk};
use crate::config::Config;
use crate::rationale::{Note, keys};
use crate::recipe::EditRecipe;

/// The reverse fit's settings on the statement path, in ONE place: full
/// strength (the statement already says how far to go), local areas on with
/// the default number of semantic regions — all of them when a subject area
/// was stated, so the subject's own class can be a zone of its own — and no
/// correspondence provider: the target is the same scene pixel for pixel, so
/// there is nothing to pair across content.
pub struct LookFitSettings {
    pub strength: f32,
    pub zoned: bool,
    pub regions: usize,
    pub subject_regions: usize,
}

pub const LOOK_FIT: LookFitSettings = LookFitSettings {
    strength: 1.0,
    zoned: true,
    regions: crate::fit_zoned::semantic::DEFAULT_SEMANTIC_REGIONS,
    subject_regions: crate::fit_zoned::semantic::MAX_SEMANTIC_REGIONS,
};

/// What the fit hands back to the statement path.
pub struct LookFitResult {
    pub recipe: EditRecipe,
    pub notes: Vec<Note>,
    pub err_before: f32,
    pub err_after: f32,
}

type SourceFn<'a> = Box<dyn Fn(&Path, Option<&EditRecipe>) -> Result<(crate::render::Plate, EditRecipe)> + 'a>;
type MaskFn<'a> = Box<dyn Fn(&image::DynamicImage) -> Result<image::GrayImage> + 'a>;
type PointMaskFn<'a> = Box<dyn Fn(&image::DynamicImage, f32, f32) -> Result<image::GrayImage> + 'a>;
type ReferenceFn<'a> = Box<dyn Fn(&Path) -> Result<Vec<u8>> + 'a>;
type FitFn<'a> = Box<
    dyn Fn(&Path, &mut crate::render::Plate, &mut EditRecipe, &image::DynamicImage, usize, &LookPlaces<'_>) -> Result<LookFitResult>
        + 'a,
>;

/// The statement's places as the fit receives them: the target WITH their
/// moves (the fit's own target is the frame without them) and, per place, its
/// display name and its soft mask at the frame's size. Empty without places,
/// when `target` is the fit's own target.
pub struct LookPlaces<'a> {
    pub target: &'a image::DynamicImage,
    pub masks: Vec<(String, &'a image::GrayImage)>,
}
type RenderFn<'a> = Box<dyn Fn(&Path, &EditRecipe) -> Result<image::DynamicImage> + 'a>;

/// The statement path's contact with the outside world.
pub struct StatementTools<'a> {
    /// The fit's source plate and the calibration composed into the solve:
    /// for a fresh analysis [`super::fit_source`]; for an adjust (`Some(base)`)
    /// the same source built under the base's own calibration.
    pub source: SourceFn<'a>,
    /// The sky mask of a frame (any size; resized to the frame), or why not.
    pub sky: MaskFn<'a>,
    /// The main subject's mask of a frame (the segmenter's `subject` target),
    /// or why not.
    pub subject: MaskFn<'a>,
    /// The mask of the object under a point (frame fractions, origin
    /// top-left) — the segmenter's `object` target, as a `kind=ai
    /// what=object` mask cuts it — for a statement's object place.
    pub object: PointMaskFn<'a>,
    /// A reference photograph's picture, a JPEG at the advisor's edge.
    pub reference: ReferenceFn<'a>,
    /// The reverse fit of the plate onto the target under the calibration, as
    /// [`LOOK_FIT`] sets it, with this many semantic regions.
    pub fit: FitFn<'a>,
    /// A recipe rendered from the photo at the advisor's edge.
    pub render: RenderFn<'a>,
    /// Where to write what one statement produced ([`dump`]), or `None`. A
    /// diagnostic switch: production reads `AUTOSHADE_STATEMENT_DUMP` once.
    pub dump: Option<std::path::PathBuf>,
}

impl<'a> StatementTools<'a> {
    /// The production tools: the photo's own develop, the local segmenter, the
    /// library's reference pictures, the shared reverse fit and the export's
    /// render, with progress and disclosures on `sink`.
    pub fn production(cfg: &'a Config, sink: &'a dyn crate::diag::Sink) -> Self {
        StatementTools {
            source: Box::new(|raw, base| match base {
                None => super::fit_source(raw),
                Some(b) => super::fit_source_under(raw, b),
            }),
            sky: Box::new(move |frame| mask_of(&crate::segment::SegmentOpts::from_config(cfg, "sky"), frame, "sky")),
            subject: Box::new(move |frame| mask_of(&crate::segment::SegmentOpts::from_config(cfg, "subject"), frame, "subject")),
            object: Box::new(move |frame, x, y| {
                let opts = crate::segment::SegmentOpts::for_ai_mask(cfg, 0, x, y)
                    .ok_or_else(|| anyhow::anyhow!("the object segmenter is not available"))?;
                mask_of(&opts, frame, "object")
            }),
            reference: Box::new(super::reference_preview),
            fit: Box::new(move |raw, plate, base, target, regions, places| {
                production_fit(cfg, raw, plate, base, target, regions, places, sink)
            }),
            render: Box::new(move |raw, recipe| {
                let _permit = crate::decode::DecodePermit::acquire();
                crate::render::render_to_image_in(
                    raw,
                    recipe,
                    None,
                    Some(super::ADVISOR_PREVIEW_EDGE),
                    crate::render::ExportColorSpace::Srgb,
                    sink,
                )
            }),
            dump: crate::config::live_env_os("AUTOSHADE_STATEMENT_DUMP").map(std::path::PathBuf::from),
        }
    }
}

/// A unique scratch path under the temp root.
fn scratch(tag: &str, ext: &str) -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("autoshade-statement-{tag}-{}-{nanos}-{n}.{ext}", std::process::id()))
}

/// The mask `opts` cuts ("sky", "subject", the object under a point) of
/// `frame` by the local segmenter: the frame staged to a temp PNG, segmented,
/// read back bounded; both temp files removed.
fn mask_of(opts: &crate::segment::SegmentOpts, frame: &image::DynamicImage, tag: &str) -> Result<image::GrayImage> {
    let input = scratch("frame", "png");
    let output = scratch(tag, "png");
    let run = || -> Result<image::GrayImage> {
        frame.to_rgb8().save(&input).context("stage the frame for the segmenter")?;
        crate::segment::segment_file(opts, &input, &output)?;
        Ok(crate::render::open_mask_bounded(&output)?.to_luma8())
    };
    let mask = run();
    // Best effort: a temp file that cannot be removed is left to the OS.
    let _ = std::fs::remove_file(&input);
    let _ = std::fs::remove_file(&output);
    mask
}

/// The production fit: the target put in the source's frame
/// ([`super::fit_target`]), then the shared sequence ([`super::fit_run::run_fit`])
/// with [`LOOK_FIT`]'s settings and `regions` semantic regions; then each of
/// the statement's places solved as a zone of its own inside its mask, on a
/// freshly claimed `mask-zone-place` raster in the source's frame
/// (`fit_zoned::places`).
#[allow(clippy::too_many_arguments)]
fn production_fit(
    cfg: &Config,
    raw: &Path,
    plate: &mut crate::render::Plate,
    base: &mut EditRecipe,
    target: &image::DynamicImage,
    regions: usize,
    places: &LookPlaces<'_>,
    sink: &dyn crate::diag::Sink,
) -> Result<LookFitResult> {
    // The target was built on this plate, in its frame (the rendered one,
    // `plate_in_rendered_frame`): nothing to measure, the profile stays.
    let fitted = super::source_frame_target(target);
    let seg = crate::segment::SegmentOpts::from_config(cfg, "sky");
    let zoned = LOOK_FIT.zoned.then_some(super::fit_run::ZonedRun { photo: raw, seg: &seg, regions });
    let (report, _claimed) = super::fit_run::run_fit(&super::fit_run::FitRun {
        plate,
        target: &fitted,
        base,
        options: crate::fit::FitOptions { strength: crate::recipe::GradeStrength::new(LOOK_FIT.strength), provider: None },
        zoned,
        reread: Some(raw),
        sink,
    })?;
    let mut report = report;
    let mut zones = Vec::with_capacity(places.masks.len());
    for (k, (name, mask)) in places.masks.iter().enumerate() {
        let raster = crate::store::OwnedRaster::claim(raw, "mask-zone-place")?
            .with_frame(crate::render::fit_raster_frame(plate, base));
        super::guard_readonly(raster.path(), raw)?;
        zones.push(crate::fit_zoned::places::PlaceZone { label: format!("place-{}", k + 1), name: name.clone(), mask, raster });
    }
    crate::fit_zoned::places::attach_place_zones(plate, places.target, &mut report, zones);
    Ok(LookFitResult { recipe: report.recipe, notes: report.notes, err_before: report.err_before, err_after: report.err_after })
}

/// What one statement round produced.
pub struct StatementOutcome {
    /// The fitted recipe: the calibration it was composed with, the fit's own
    /// rationale, the statement's notes and (on an adjust) the base's carried
    /// state.
    pub recipe: EditRecipe,
    /// The model's sentence naming the look.
    pub look: String,
    /// The reference numbers the model used as direct guides.
    pub guides: Vec<usize>,
    /// The numbers the model stated, per area.
    pub stated: Vec<(AreaName, AreaStatement)>,
    /// The places the model defined and the engine used.
    pub places: Vec<crate::advisor::place::Place>,
    /// The typed notes rendering the rationale's deterministic suffix.
    pub notes: Vec<Note>,
}

/// A frame's areas and what each measures, plus its Lab (for the move).
struct Measured {
    lab: Vec<[f32; 3]>,
    areas: Vec<look::Area>,
    looks: Vec<(AreaName, AreaLook)>,
}

/// `mask` at `w` x `h` (bilinear when it is another size).
fn mask_at(mask: &image::GrayImage, w: u32, h: u32) -> image::GrayImage {
    if mask.dimensions() == (w, h) {
        mask.clone()
    } else {
        image::imageops::resize(mask, w, h, image::imageops::FilterType::Triangle)
    }
}

/// An area's mask as the stated move reads it: the segmenter's alpha at the
/// frame's size, then the two steps the zoned fit gives its own semantic
/// planes before it persists them — the guided refinement (the alpha follows
/// the frame's own edges) and the smooth-feather widening (the ramp widens
/// exactly where the frame has no edge to hold it). An area's move then
/// blends into its neighbour's across a boundary the picture itself does not
/// draw, and steps only at a real silhouette. Either step that abstains
/// leaves the alpha it was given.
///
/// The segmenter's alphas are close to hard: on the live canyon frame 1.7% of
/// the sky mask's pixels lie strictly between 0 and 1, on the cafe 5.6%, so
/// read as they came, two areas' different moves meet in a line.
fn soft_area_mask(frame: &image::DynamicImage, mask: &image::GrayImage) -> image::GrayImage {
    let m = mask_at(mask, frame.width(), frame.height());
    let m = match crate::mask_refine::guided_refine(
        frame,
        &m,
        crate::fit_zoned::MASK_REFINE_RADIUS,
        crate::fit_zoned::MASK_REFINE_EPSILON,
    ) {
        crate::mask_refine::RefineOutcome::Kept { mask, .. } => mask,
        crate::mask_refine::RefineOutcome::Abstained { .. } => m,
    };
    match crate::mask_refine::widen_smooth_feather(frame, &m) {
        crate::mask_refine::WidenOutcome::Widened { mask, .. } => mask,
        crate::mask_refine::WidenOutcome::Abstained { .. } => m,
    }
}

fn weights_of(mask: &image::GrayImage, w: u32, h: u32) -> Vec<f32> {
    mask_at(mask, w, h).pixels().map(|p| f32::from(p.0[0]) / 255.0).collect()
}

/// Measure `img` in the statement's areas: the sky weight read off `sky`
/// (resized to the image; without one, no sky), the subject off `subject`
/// when it covers a meaningful share ([`look::areas_with_subject`]).
fn measure_areas(img: &image::DynamicImage, sky: Option<&image::GrayImage>, subject: Option<&image::GrayImage>) -> Measured {
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let lab = look::lab_of_image(&rgb);
    let weight = sky.map_or_else(|| vec![0.0; lab.len()], |m| weights_of(m, w, h));
    let subject = subject.map(|m| weights_of(m, w, h));
    let areas = look::areas_with_subject(&weight, subject.as_deref());
    let looks = areas.iter().map(|a| (a.name, look::measure(&lab, &a.weight))).collect();
    Measured { lab, areas, looks }
}

/// [`measure_areas`] with the sky only (the references' measurement).
fn measure_frame(img: &image::DynamicImage, sky: Option<&image::GrayImage>) -> Measured {
    measure_areas(img, sky, None)
}

fn jpeg_of(img: &image::DynamicImage) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    img.to_rgb8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg).context("encode JPEG")?;
    Ok(out)
}

/// One reference prepared for the request: its picture and, when they could
/// be measured, its areas.
struct PreparedReference {
    number: usize,
    jpeg: Vec<u8>,
    areas: Option<Vec<(AreaName, AreaLook)>>,
}

/// The references SHOWN to the model (only when the opt-in is on): each
/// hit's picture, measured in the statement's areas — from the store's cache
/// when its entry was measured before ([`super::statement_cache`]). A
/// reference whose picture cannot be prepared is left out and named in the
/// returned error line; one whose sky cannot be segmented goes without numbers.
fn prepare_references(
    hits: &[crate::library::Hit<'_>],
    tools: &StatementTools<'_>,
) -> (Vec<PreparedReference>, Option<String>) {
    let mut out = Vec::new();
    let mut err: Option<String> = None;
    for (i, h) in hits.iter().enumerate() {
        let jpeg = match (tools.reference)(Path::new(&h.entry.path)) {
            Ok(j) => j,
            Err(e) => {
                err.get_or_insert_with(|| crate::rationale::error_line(&e));
                continue;
            }
        };
        let areas = super::statement_cache::load(h.entry).or_else(|| {
            let img = image::load_from_memory(&jpeg).ok()?;
            let sky = (tools.sky)(&img).ok()?;
            let looks = measure_frame(&img, Some(&sky)).looks;
            super::statement_cache::store(h.entry, &looks);
            Some(looks)
        });
        out.push(PreparedReference { number: i + 1, jpeg, areas });
    }
    (out, err)
}

/// A user's mask (placed, painted or AI-selected), as opposed to a zone the
/// reverse fit made: a fit zone role, or a raster the fit claimed
/// (`mask-zone-*`, `mask-region-*`).
fn photographers_mask(m: &crate::recipe::LocalAdjustment) -> bool {
    let fit_raster = |path: &str| {
        let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.starts_with("mask-zone") || name.starts_with("mask-region")
    };
    !m.role.is_zone() && !matches!(&m.mask, crate::recipe::MaskGeometry::Bitmap { path } if fit_raster(path))
}

/// `r` without its framing (crop, straighten, upright): the fit pairs its
/// source and target pixel for pixel in the uncropped frame, and the revision
/// round measures a result in the frame's own areas.
fn without_framing(r: &EditRecipe) -> EditRecipe {
    EditRecipe { crop: None, straighten_deg: 0.0, upright_transform: Vec::new(), ..r.clone() }
}

/// `r` without the state an adjust CARRIES rather than fits (the
/// photographer's own masks, the post-crop vignette, retouching, pixel layers,
/// lens blur): the frame the fit's target is built on.
fn without_carried(r: &EditRecipe) -> EditRecipe {
    let mut out = r.clone();
    out.masks.retain(|m| !photographers_mask(m));
    out.post_crop_vignette = 0.0;
    out.retouch = Vec::new();
    out.pixel_layers = Vec::new();
    out.lens_blur = None;
    out
}

/// Put the base's non-look state on a recipe fitted for an adjust: its
/// framing, its manual lens corrections and profile toggles, the
/// photographer's own masks (ahead of the fit's zones), the post-crop
/// vignette, the retouching, the pixel layers and the lens blur. The look —
/// tone, colour, the fit's zones and colour field — is the fit's.
pub(crate) fn carry_base_state(recipe: &mut EditRecipe, base: &EditRecipe) {
    recipe.crop = base.crop;
    recipe.straighten_deg = base.straighten_deg;
    recipe.upright_transform = base.upright_transform.clone();
    recipe.crop_constrain_to_warp = base.crop_constrain_to_warp;
    recipe.lens_profile = base.lens_profile.clone();
    recipe.lens_distortion = base.lens_distortion;
    recipe.lens_vignette = base.lens_vignette;
    recipe.lens_vignette_mid = base.lens_vignette_mid;
    recipe.post_crop_vignette = base.post_crop_vignette;
    recipe.post_crop_vignette_mid = base.post_crop_vignette_mid;
    recipe.post_crop_vignette_feather = base.post_crop_vignette_feather;
    recipe.post_crop_vignette_round = base.post_crop_vignette_round;
    recipe.post_crop_vignette_style = base.post_crop_vignette_style;
    recipe.post_crop_vignette_hl = base.post_crop_vignette_hl;
    recipe.retouch = base.retouch.clone();
    recipe.pixel_layers = base.pixel_layers.clone();
    recipe.lens_blur = base.lens_blur.clone();
    let mut masks: Vec<_> = base.masks.iter().filter(|m| photographers_mask(m)).cloned().collect();
    masks.append(&mut recipe.masks);
    recipe.masks = masks;
}

/// A round's result as the revision is shown it: a JPEG and its measured areas.
pub type ResultView = (Vec<u8>, Vec<(AreaName, AreaLook)>);

/// The statement path for ONE photo: the frame developed and measured once,
/// then one or two statement rounds ([`Self::round`]) — the second a revision
/// that sees the first round's result.
pub struct StatementSession<'a> {
    raw: &'a Path,
    cfg: &'a Config,
    req: &'a super::GradeRequest,
    direction: Option<&'a str>,
    hits: &'a [crate::library::Hit<'a>],
    tools: &'a StatementTools<'a>,
    sink: &'a dyn crate::diag::Sink,
    base: Option<&'a EditRecipe>,
    /// The source and calibration the first round fits with (a round consumes
    /// them; a later round develops the source again).
    source: RefCell<Option<(crate::render::Plate, EditRecipe)>>,
    frame: image::DynamicImage,
    /// The frame the fit's target is built on, when it differs from `frame`
    /// (an adjust whose base carries masks or effects): its Lab.
    fit_frame_lab: Option<Vec<[f32; 3]>>,
    sky: Option<image::GrayImage>,
    subject: Option<image::GrayImage>,
    measured: Measured,
    references: Vec<PreparedReference>,
    phrases: Vec<Option<String>>,
    frame_jpeg: Vec<u8>,
    notes: Vec<Note>,
    /// The rounds asked so far: the dump keeps each in its own folder.
    rounds: std::cell::Cell<usize>,
}

impl<'a> StatementSession<'a> {
    /// Develop and measure the frame: the fresh analysis's neutral frame, or
    /// (with `base`) the current edit; its sky and subject; the references
    /// when their pictures go.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        raw: &'a Path,
        cfg: &'a Config,
        req: &'a super::GradeRequest,
        direction: Option<&'a str>,
        hits: &'a [crate::library::Hit<'a>],
        base: Option<&'a EditRecipe>,
        tools: &'a StatementTools<'a>,
        sink: &'a dyn crate::diag::Sink,
    ) -> Result<Self> {
        let mut notes: Vec<Note> = Vec::new();
        let (plate, fit_base) = (tools.source)(raw, base).context("develop the frame for the stated look")?;
        // The frame the photographer sees: lens-corrected when the profile
        // moves pixels, so the model is shown — and the target is built in —
        // the frame the deliverable renders.
        let plate = super::plate_in_rendered_frame(plate, &fit_base);
        let (frame, fit_frame_lab) = match base {
            None => (crate::render::develop_preview(&plate, &fit_base), None),
            Some(b) => {
                let seen = without_framing(b);
                let frame = crate::render::develop_preview(&plate, &seen);
                let bare = without_carried(&seen);
                let lab = (bare != seen).then(|| look::lab_of_image(&crate::render::develop_preview(&plate, &bare).to_rgb8()));
                (frame, lab)
            }
        };
        let sky = match (tools.sky)(&frame) {
            Ok(m) => Some(soft_area_mask(&frame, &m)),
            Err(e) => {
                notes.push(Note::new(keys::STATEMENT_NO_SKY, vec![("e", crate::rationale::error_line(&e))]));
                None
            }
        };
        // A subject the segmenter cannot cut is simply not an area: the sky
        // and ground (or the frame) still carry the look.
        let subject = (tools.subject)(&frame).ok().map(|m| soft_area_mask(&frame, &m));
        let measured = measure_areas(&frame, sky.as_ref(), subject.as_ref());
        let (references, ref_err) =
            if req.send_reference_image && !hits.is_empty() { prepare_references(hits, tools) } else { (Vec::new(), None) };
        if let Some(e) = ref_err {
            notes.push(Note::new(keys::STYLE_REF_IMAGE_FAILED, vec![("e", e)]));
        }
        // Each hit's words in the statement's own voice (never the proposer's
        // reference block, whose steering sentence and settings lines do not
        // belong in a call that chooses no sliders).
        let phrases: Vec<Option<String>> = hits.iter().map(crate::library::phrases_line).collect();
        let edge = super::ADVISOR_PREVIEW_EDGE;
        let frame_jpeg = jpeg_of(&crate::render::thumbnail(&frame, edge, edge))?;
        Ok(StatementSession {
            raw,
            cfg,
            req,
            direction,
            hits,
            tools,
            sink,
            base,
            source: RefCell::new(Some((plate, fit_base))),
            frame,
            fit_frame_lab,
            sky,
            subject,
            measured,
            references,
            phrases,
            frame_jpeg,
            notes,
            rounds: std::cell::Cell::new(0),
        })
    }

    /// The areas the statement speaks in, in order.
    pub fn areas(&self) -> Vec<AreaName> {
        self.measured.looks.iter().map(|(n, _)| *n).collect()
    }

    /// A round's result as the revision is shown it: the recipe rendered
    /// without its framing, as a JPEG at the advisor's edge, and measured —
    /// resampled to the frame's size — in the frame's own areas.
    pub fn result_view(&self, recipe: &EditRecipe) -> Result<ResultView> {
        let img = (self.tools.render)(self.raw, &without_framing(recipe))?;
        let (w, h) = (self.frame.width(), self.frame.height());
        let at = image::imageops::resize(&img.to_rgb8(), w, h, image::imageops::FilterType::Triangle);
        let lab = look::lab_of_image(&at);
        let looks = self.measured.areas.iter().map(|a| (a.name, look::measure(&lab, &a.weight))).collect();
        let edge = super::ADVISOR_PREVIEW_EDGE;
        Ok((jpeg_of(&crate::render::thumbnail(&img, edge, edge))?, looks))
    }

    /// ONE statement round: ask for the look (with the revision's material
    /// when given), move the frame to it, fit the photo onto that target.
    pub fn round(&self, revision: Option<Revision<'_>>) -> Result<StatementOutcome> {
        let diag = crate::diag::Diag::about(self.sink, self.raw);
        let say = |s: &str| diag.emit(crate::diag::Mark::Bare, format!("stated look: {s}"));
        let shown: Vec<ShownReference<'_>> = self
            .references
            .iter()
            .map(|r| ShownReference { number: r.number, areas: r.areas.as_deref(), jpeg: &r.jpeg })
            .collect();
        say(if revision.is_some() {
            "asking the analysis model to state the look again, with the review of the first result"
        } else {
            "asking the analysis model for the finished look of each area"
        });
        let statement: Statement = crate::advisor::statement::ask_statement(
            self.cfg,
            &StatementAsk {
                frame_jpeg: &self.frame_jpeg,
                current: self.base.is_some(),
                areas: &self.measured.looks,
                direction: self.direction,
                adherence: self.req.adherence,
                strength: self.req.strength,
                phrases: &self.phrases,
                shown: &shown,
                revision,
            },
        )
        .map_err(anyhow::Error::from)
        .context("the look statement call")?;
        // The statement's own places, cut on the frame.
        let mut notes = self.notes.clone();
        let (layers, places, masks) = self.with_places(&statement, &mut notes);
        // The synthetic target, at the frame's own size: the frame moved to
        // the stated numbers, the places laid on top of the areas' move — on
        // an adjust that carries masks or effects, the same move laid on the
        // frame without them.
        let base_moved = look::moved(&self.measured.lab, &self.measured.areas, &statement.areas)?;
        // With places, the fit's own target is the frame WITHOUT them (the
        // base areas' move alone), so neither the colour field nor the tiles
        // see a small place's change to smear it into its neighbours; each
        // place is then solved inside its own mask.
        let (target, fit_target) = if places.is_empty() {
            (self.target_of(base_moved), None)
        } else {
            let moved = placed_on(&base_moved, layers)?;
            (self.target_of(moved), Some(self.target_of(base_moved)))
        };
        let round = self.rounds.get() + 1;
        self.rounds.set(round);
        if let Some(dir) = &self.tools.dump
            && let Err(e) = dump(
                &dir.join(format!("round-{round}")),
                &self.frame,
                [self.sky.as_ref(), self.subject.as_ref()],
                &masks,
                &target,
                &statement,
                &self.measured.looks,
            )
        {
            diag.warn(format!("the stated-look dump could not be written ({e:#})"));
        }
        let taken = self.source.borrow_mut().take();
        let (mut plate, mut fit_base) = match taken {
            Some(s) => s,
            None => {
                let (plate, base) = (self.tools.source)(self.raw, self.base).context("develop the frame for the stated look")?;
                (super::plate_in_rendered_frame(plate, &base), base)
            }
        };
        // A stated subject is a local move: the fit may use every semantic
        // region it has to follow it.
        let subject = statement.areas.iter().any(|(n, _)| *n == AreaName::Subject);
        let regions = if subject { LOOK_FIT.subject_regions } else { LOOK_FIT.regions };
        let look_places = LookPlaces {
            target: &target,
            masks: places.iter().zip(&masks).map(|(p, m)| (p.name.clone(), m)).collect(),
        };
        say("reverse-fitting the photo onto the stated look (local compute; this can take many minutes)");
        let fitted = (self.tools.fit)(self.raw, &mut plate, &mut fit_base, fit_target.as_ref().unwrap_or(&target), regions, &look_places)
            .context("the reverse fit onto the stated look")?;
        say(&format!("look error {:.3} -> {:.3}", fitted.err_before, fitted.err_after));
        // The recipe as a fit finishes it — the calibration is composed into
        // the solve, so nothing is stamped afterwards — with the base's carried
        // state on an adjust, and the statement's notes.
        let mut recipe = fitted.recipe;
        if let Some(b) = self.base {
            carry_base_state(&mut recipe, b);
        }
        let mut all_notes = fitted.notes;
        notes.insert(0, Note::new(keys::STATEMENT_LOOK, vec![("look", statement.look.clone())]));
        if !places.is_empty() {
            let names: Vec<&str> = places.iter().map(|p| p.name.as_str()).collect();
            notes.insert(1, Note::new(keys::STATEMENT_PLACES, vec![("n", places.len().to_string()), ("names", names.join(", "))]));
        }
        let files: Vec<String> = statement
            .guides
            .iter()
            .filter_map(|&n| self.hits.get(n - 1))
            .map(|h| super::stem(Path::new(&h.entry.path)).to_string())
            .collect();
        if !files.is_empty() {
            notes.insert(1, Note::new(keys::STATEMENT_GUIDES, vec![("n", files.len().to_string()), ("files", files.join(", "))]));
        }
        for n in notes {
            crate::rationale::push_note(&mut recipe.rationale, &mut all_notes, n);
        }
        Ok(StatementOutcome { recipe, look: statement.look, guides: statement.guides, stated: statement.areas, places, notes: all_notes })
    }

    /// The synthetic target of a moved frame, at the frame's own size — on an
    /// adjust that carries masks or effects, the same move laid on the frame
    /// without them.
    fn target_of(&self, moved: Vec<[f32; 3]>) -> image::DynamicImage {
        let pixels: Vec<[f32; 3]> = match &self.fit_frame_lab {
            None => moved,
            Some(bare) => moved
                .iter()
                .zip(&self.measured.lab)
                .zip(bare)
                .map(|((m, seen), b)| {
                    let m = crate::fit::cie_lab(m);
                    look::srgb_of_lab(std::array::from_fn(|c| f64::from(b[c]) + f64::from(m[c]) - f64::from(seen[c])))
                })
                .collect(),
        };
        let (w, h) = (self.frame.width(), self.frame.height());
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| image::Rgb(look::rgb8_of(pixels[(y * w + x) as usize]))))
    }

    /// The statement's places, cut on the frame: an object by the segmenter,
    /// its alpha softened as the base areas' are; a band or an ellipse by its
    /// own feathered geometry; confined to the sky or the ground when it says
    /// so. Returns each kept place's soft weight with its change (laid on by
    /// [`placed_on`]), the kept places, and their masks. A place that cannot
    /// be cut, or that selects next to nothing, is dropped with a note, as is
    /// every place the reply named and the parser refused.
    #[allow(clippy::type_complexity)]
    fn with_places(
        &self,
        statement: &Statement,
        notes: &mut Vec<Note>,
    ) -> (Vec<(Vec<f32>, crate::advisor::place::PlaceChange)>, Vec<crate::advisor::place::Place>, Vec<image::GrayImage>) {
        use crate::advisor::place::{self, Selector, Within};
        let mut layers = Vec::new();
        let mut kept = Vec::new();
        let mut masks = Vec::new();
        let drop = |notes: &mut Vec<Note>, name: &str, why: String| {
            notes.push(Note::new(keys::STATEMENT_PLACE_DROPPED, vec![("name", name.to_string()), ("why", why)]));
        };
        for d in &statement.dropped {
            drop(notes, &d.name, d.why.clone());
        }
        let (w, h) = (self.frame.width(), self.frame.height());
        let sky = self.sky.as_ref().map(|m| weights_of(m, w, h));
        for p in &statement.places {
            let cut = match p.selector {
                Selector::Object { x, y } => {
                    (self.tools.object)(&self.frame, x, y).map(|m| weights_of(&soft_area_mask(&self.frame, &m), w, h))
                }
                _ => Ok(place::geometric_weight(&p.selector, w, h).unwrap_or_default()),
            };
            let mut weight = match cut {
                Ok(wt) => wt,
                Err(e) => {
                    drop(notes, &p.name, crate::rationale::error_line(&e));
                    continue;
                }
            };
            match (p.within, &sky) {
                (Within::Any, _) => {}
                (Within::Sky, Some(s)) => weight.iter_mut().zip(s).for_each(|(v, k)| *v *= k),
                (Within::Ground, Some(s)) => weight.iter_mut().zip(s).for_each(|(v, k)| *v *= 1.0 - k),
                // No sky mask: the frame is one area, and "within" confines nothing.
                (_, None) => {}
            }
            let share = weight.iter().map(|&v| f64::from(v)).sum::<f64>() / weight.len().max(1) as f64;
            if kept.len() == place::MAX_PLACES {
                break;
            }
            if share < place::MIN_PLACE_SHARE {
                drop(notes, &p.name, format!("it selected {:.2}% of the frame, next to nothing", share * 100.0));
                continue;
            }
            masks.push(image::GrayImage::from_fn(w, h, |x, y| image::Luma([(weight[(y * w + x) as usize] * 255.0).round() as u8])));
            layers.push((weight, p.change));
            kept.push(p.clone());
        }
        (layers, kept, masks)
    }
}

/// The statement's places laid ON TOP of the base areas' move: `base` is the
/// frame moved to the areas' stated numbers (sRGB 0..=1), and each place's
/// relative change is read against what that move made of its pixels — its
/// numbers measured on `base`, the change added (`place::stated_for`), the
/// tone curve and band offsets built from them and laid on with the place's
/// soft weight, every pixel the places leave keeping `base` as it is. A place
/// takes `w` of every pixel from the places before it, so overlapping places
/// share a pixel and never stack.
///
/// Why on top of the base move and not of the frame: a place is a clause of
/// the brief bound to a spot ("the last warm light only on the far mesas"),
/// a deviation from the look its area is given. Read against the neutral
/// frame, the same small change UNDID the area's move inside the place: the
/// live canyon of 2026-11-22 darkened its ground to a blue hour (L* 49 -> 34
/// at the median) and its sky (82 -> 49), and the two places it named — the
/// far mesas' warm light and the horizon haze, changes of a few L* — came
/// back at the neutral frame's brightness, a bright orange band and a pale
/// strip in a dark frame that the fit could reach only with extreme dials.
pub(crate) fn placed_on(
    base: &[[f32; 3]],
    places: Vec<(Vec<f32>, crate::advisor::place::PlaceChange)>,
) -> Result<Vec<[f32; 3]>, look::UnstatedArea> {
    let lab: Vec<[f32; 3]> = base.iter().map(crate::fit::cie_lab).collect();
    let mut areas: Vec<look::Area> = Vec::with_capacity(places.len());
    let mut measured_on: Vec<Vec<f32>> = Vec::with_capacity(places.len());
    let mut stated = Vec::with_capacity(places.len());
    for (k, (weight, change)) in places.into_iter().enumerate() {
        let Some(name) = AreaName::place(k) else { break };
        for a in &mut areas {
            for (v, &q) in a.weight.iter_mut().zip(&weight) {
                *v *= 1.0 - q;
            }
        }
        stated.push((name, crate::advisor::place::stated_for(&look::measure(&lab, &weight), &change)));
        measured_on.push(weight.clone());
        areas.push(look::Area { name, weight });
    }
    let on: Vec<&[f32]> = measured_on.iter().map(Vec::as_slice).collect();
    let moved = look::moved_measured_on(&lab, &areas, &on, &stated)?;
    // A pixel no place touches is the areas' move itself, not its round trip
    // through CIELAB.
    Ok(moved
        .into_iter()
        .enumerate()
        .map(|(i, p)| if areas.iter().all(|a| a.weight[i] <= 0.0) { base[i] } else { p })
        .collect())
}

/// The statement path's first round for ONE fresh analysis: measure the
/// neutral frame, ask for the look, move the frame to it, fit the photo onto
/// that target.
///
/// `hits` are the reference library's results for this develop (empty when
/// the direction guides it or nothing was found); `direction` the
/// photographer's typed words when the direction guides it.
#[allow(clippy::too_many_arguments)]
pub fn statement_recipe(
    raw: &Path,
    cfg: &Config,
    req: &super::GradeRequest,
    direction: Option<&str>,
    hits: &[crate::library::Hit<'_>],
    tools: &StatementTools<'_>,
    sink: &dyn crate::diag::Sink,
) -> Result<StatementOutcome> {
    StatementSession::prepare(raw, cfg, req, direction, hits, None, tools, sink)?.round(None)
}

/// The diagnostic dump (`AUTOSHADE_STATEMENT_DUMP`): what one paid statement
/// round produced, in that round's own folder (`round-1`, `round-2`, so a
/// revision never overwrites the first round), enough to fit it again
/// without paying — the frame that was
/// measured, the sky and subject masks at its size (as the move read them), the synthetic target the fit was
/// handed, and the validated statement with each area's measured numbers
/// beside its stated ones. No file name, no key, no request text.
fn dump(
    dir: &Path,
    frame: &image::DynamicImage,
    [sky, subject]: [Option<&image::GrayImage>; 2],
    places: &[image::GrayImage],
    target: &image::DynamicImage,
    statement: &Statement,
    measured: &[(AreaName, AreaLook)],
) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    frame.to_rgb8().save(dir.join("statement-frame.png"))?;
    if let Some(m) = sky {
        mask_at(m, frame.width(), frame.height()).save(dir.join("statement-sky.png"))?;
    }
    if let Some(m) = subject {
        mask_at(m, frame.width(), frame.height()).save(dir.join("statement-subject.png"))?;
    }
    for (k, m) in places.iter().enumerate() {
        m.save(dir.join(format!("statement-place-{}.png", k + 1)))?;
    }
    target.to_rgb8().save(dir.join("statement-target.png"))?;
    let areas: Vec<serde_json::Value> = statement
        .areas
        .iter()
        .map(|(name, s)| {
            serde_json::json!({
                "area": name.as_str(),
                "stated": s,
                "measured": measured.iter().find(|(n, _)| n == name).map(|(_, m)| m),
            })
        })
        .collect();
    let reply = serde_json::json!({ "look": statement.look, "guides": statement.guides, "areas": areas, "places": statement.places });
    std::fs::write(dir.join("statement-reply.json"), serde_json::to_string_pretty(&reply)?)?;
    Ok(())
}

#[cfg(test)]
#[path = "statement_tests.rs"]
mod tests;

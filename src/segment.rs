//! AI segmentation bridge — Rust side of the sidecar (`python/segment.py`).
//!
//! Same shell-out pattern as [`crate::denoise`] (SCUNet): a local Python
//! process does the model inference and writes an 8-bit grayscale mask PNG
//! (white = selected, soft edges = the model's own alpha), which the app then
//! attaches to the recipe as a [`crate::recipe::MaskGeometry::Bitmap`] local
//! adjustment. The AI picks *where*; every actual edit stays a deterministic
//! recipe slider. Models auto-download on first run — into `python/weights`
//! (BiRefNet, OneFormer, SAM 2.1, each behind a sha256 gate) or `~/.u2net` for
//! the subject fallback tier, which gates its own — no weights in the repo.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use image::GrayImage;

use crate::config::Config;

/// Everything one segmentation run needs; built from [`Config`] like
/// [`crate::denoise::DenoiseOpts`].
pub struct SegmentOpts {
    pub python_bin: String,
    pub script: PathBuf,
    /// `"subject"` (BiRefNet, with U²-Net as the fallback tier), `"sky"`
    /// (OneFormer ADE20K Swin-L), or `"object"` (SAM 2.1). All backends are
    /// licence-pinned on the
    /// Python side — see `python/segment.py`'s module docstring: the sky model
    /// was SegFormer-B0 until R27 Batch-4, whose weights are licensed for
    /// "research or evaluation purposes only", and the subject fallback names
    /// its rembg session explicitly so an upstream default change cannot swap a
    /// pay-to-use model into a public build.
    ///
    /// **`"subject"` has TWO possible backends and the sidecar says which one
    /// ran** (R29 B4): the general BiRefNet checkpoint, or U²-Net when
    /// torchvision/timm/einops are missing or the pinned weights do not verify.
    /// The sidecar prints the backend on stdout and warns on stderr when it
    /// degraded; [`segment_file`] forwards that stderr on the success path so
    /// the two states cannot be read as one.
    pub target: String,
    /// `crs:ReferencePoint` as the sidecar spells it — two space-separated
    /// normalised floats. REQUIRED by `--target object` and ignored by the
    /// other two. A gesture-free object run sends exactly this legacy argv.
    pub reference_point: Option<String>,
    /// The complete positive SAM prompt, ReferencePoint first, followed by
    /// every ordered `d x y` from a subtype-0 gesture. `None` preserves the
    /// legacy process contract; `Some` is staged as a bounded JSON sidecar.
    pub prompt_points: Option<Vec<[f32; 2]>>,
}

/// One validated plane from a multi-class semantic segmentation manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiClassPlane {
    pub class_id: u16,
    pub label: String,
    pub mean_confidence: f32,
    pub share: f32,
    pub path: PathBuf,
    pub mask: GrayImage,
}

/// Validated output of one OneFormer multi-class inference.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiClassManifest {
    pub width: u32,
    pub height: u32,
    pub planes: Vec<MultiClassPlane>,
}

/// Real manifests are a few hundred bytes.  Keep malformed or hostile output
/// from allocating an unbounded buffer before deserialization.
pub const MULTI_MANIFEST_MAX_BYTES: u64 = 64 * 1024;

pub fn read_multi_manifest(path: &Path) -> Result<MultiClassManifest> {
    let len = std::fs::metadata(path)
        .with_context(|| format!("stat semantic manifest {}", path.display()))?
        .len();
    if len > MULTI_MANIFEST_MAX_BYTES {
        bail!("semantic manifest is too large ({} bytes; cap {} bytes)", len, MULTI_MANIFEST_MAX_BYTES);
    }
    let file = std::fs::File::open(path)
        .with_context(|| format!("open semantic manifest {}", path.display()))?;
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(MULTI_MANIFEST_MAX_BYTES + 1).read_to_end(&mut bytes)
        .with_context(|| format!("read semantic manifest {}", path.display()))?;
    if bytes.len() as u64 > MULTI_MANIFEST_MAX_BYTES {
        bail!("semantic manifest exceeded {} bytes", MULTI_MANIFEST_MAX_BYTES);
    }
    let text = std::str::from_utf8(&bytes).context("semantic manifest is not UTF-8")?;
    parse_multi_manifest(text, path.parent().unwrap_or_else(|| Path::new(".")))
}

/// Parse and validate the small JSON manifest emitted by `segment.py --multi`.
/// Plane files are resolved relative to `base_dir`; malformed metadata or any
/// bad raster rejects the complete semantic layer.
pub fn parse_multi_manifest(text: &str, base_dir: &Path) -> Result<MultiClassManifest> {
    #[derive(serde::Deserialize)]
    struct RawManifest { version: u32, width: u32, height: u32, planes: Vec<RawPlane> }
    #[derive(serde::Deserialize)]
    struct RawPlane { class_id: u16, label: String, mean_confidence: f32, share: f32, path: String }
    let raw: RawManifest = serde_json::from_str(text.trim()).context("semantic manifest is not JSON")?;
    if raw.version != 1 { bail!("semantic manifest version {} is unsupported", raw.version); }
    if raw.width == 0 || raw.height == 0 || raw.planes.is_empty()
        || raw.planes.len() > crate::fit_zoned::semantic::MAX_SEMANTIC_REGIONS
    {
        bail!("semantic manifest has invalid dimensions or plane count");
    }
    let mut planes = Vec::with_capacity(raw.planes.len());
    let mut ids = std::collections::HashSet::new();
    for p in raw.planes {
        if !ids.insert(p.class_id) || p.label.len() > 256 || !p.mean_confidence.is_finite()
            || !p.share.is_finite() || !(0.0..=1.0).contains(&p.mean_confidence)
            || !(0.0..=1.0).contains(&p.share) || p.path.is_empty()
        { bail!("semantic manifest contains an invalid plane"); }
        let relative = Path::new(&p.path);
        if relative.components().count() != 1
            || !matches!(relative.components().next(), Some(std::path::Component::Normal(_)))
        {
            bail!("semantic manifest plane path must be one relative file name");
        }
        let path = base_dir.join(relative);
        let metadata = std::fs::symlink_metadata(&path)
            .with_context(|| format!("stat semantic plane {}", path.display()))?;
        if !metadata.file_type().is_file() {
            bail!("semantic plane {} is not a regular file", p.class_id);
        }
        let mask = crate::render::open_mask_bounded(&path)
            .with_context(|| format!("read semantic plane {}", path.display()))?.to_luma8();
        if mask.dimensions() != (raw.width, raw.height) {
            bail!("semantic plane {} has size {:?}, expected {}x{}", p.class_id, mask.dimensions(), raw.width, raw.height);
        }
        // PNG masks are u8 by construction; this explicit walk keeps the
        // bridge contract honest if another decoder is introduced later.
        if mask.pixels().any(|v| !((v.0[0] as f32 / 255.0).is_finite())) {
            bail!("semantic plane {} contains a non-finite value", p.class_id);
        }
        planes.push(MultiClassPlane { class_id: p.class_id, label: p.label, mean_confidence: p.mean_confidence, share: p.share, path, mask });
    }
    planes.sort_by_key(|p| p.class_id);
    Ok(MultiClassManifest { width: raw.width, height: raw.height, planes })
}

/// Run one OneFormer inference and load its multi-plane manifest.  The sidecar
/// writes all plane rasters beside `manifest`; a malformed manifest or plane
/// makes the entire semantic attempt fail-open to the caller.
pub fn segment_multiclass_file(
    opts: &SegmentOpts,
    input: &Path,
    manifest: &Path,
    max_regions: usize,
) -> Result<MultiClassManifest> {
    if opts.target != "sky" {
        bail!("multi-class segmentation requires the sky OneFormer target");
    }
    // The Python side keeps its own 1..4 CLI validation; Rust owns the cap.
    let max_regions = max_regions.clamp(1, crate::fit_zoned::semantic::MAX_SEMANTIC_REGIONS);
    let sidecar = crate::run_model_sidecar_bounded(
        "multi-class segmentation sidecar",
        &opts.python_bin,
        vec![
            "-E".into(), opts.script.clone().into(),
            "--input".into(), input.into(), "--output".into(), manifest.into(),
            "--target".into(), "sky".into(), "--multi".into(),
            "--regions".into(), max_regions.to_string().into(),
        ],
        manifest,
        Some(MULTI_MANIFEST_MAX_BYTES),
    );
    let parsed = sidecar.and_then(|_| read_multi_manifest(manifest));
    cleanup_manifest_planes(manifest);
    parsed
}

/// Remove everything the sidecar wrote beside `manifest` for this call: the
/// class planes (`<stem>.class-<id>.png`) and any atomic-write temporaries a
/// killed sidecar left behind (`<manifest>.<pid>.tmp.json`,
/// `<stem>.class-<id>.png.<pid>.tmp.png`). Only regular files under the
/// manifest's own directory, never through a link.
fn cleanup_manifest_planes(manifest: &Path) {
    let Some(parent) = manifest.parent() else { return };
    let Some(stem) = manifest.file_stem().and_then(|s| s.to_str()) else { return };
    let Some(name) = manifest.file_name().and_then(|s| s.to_str()) else { return };
    let plane_prefix = format!("{stem}.class-");
    let tmp_prefix = format!("{name}.");
    let Ok(entries) = std::fs::read_dir(parent) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let ours = path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with(&plane_prefix) || s.starts_with(&tmp_prefix));
        let regular = std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file());
        if ours && regular {
            let _ = std::fs::remove_file(path);
        }
    }
}

impl SegmentOpts {
    pub fn from_config(cfg: &Config, target: &str) -> Self {
        SegmentOpts {
            python_bin: cfg.python_bin.clone(),
            script: PathBuf::from(&cfg.segment_script),
            target: target.to_string(),
            reference_point: None,
            prompt_points: None,
        }
    }

    /// [`from_config`](SegmentOpts::from_config) for one imported AI mask: the
    /// backend its `crs:MaskSubType` names, initially prompted at its own click.
    /// [`resolve_ai_masks`] adds measured subtype-0 gesture dabs when present.
    ///
    /// The subtype mapping is the measured one — **0 = Object/Background,
    /// 1 = Subject, 2 = Sky** — and the 0 case is where the honesty lives:
    /// Object and Background share that value and the sidecar does not
    /// separate them, so the segmenter is pointed at the object under the
    /// click in both cases and the possibility that the photographer meant its
    /// complement is DISCLOSED rather than guessed at.
    pub fn for_ai_mask(cfg: &Config, subtype: u32, ref_x: f32, ref_y: f32) -> Option<Self> {
        let target = match subtype {
            0 => "object",
            1 => "subject",
            2 => "sky",
            // Not reachable from an imported mask (`xmp::parse_ai_mask`
            // refuses anything else), but this is a public constructor and a
            // subtype we cannot route is not one to guess a backend for.
            _ => return None,
        };
        Some(SegmentOpts {
            python_bin: cfg.python_bin.clone(),
            script: PathBuf::from(&cfg.segment_script),
            target: target.to_string(),
            // Space-separated with 6 decimals: the sidecar's own spelling
            // (`"0.517578 0.260997"`), so the value that reaches the model is
            // the value the file wrote to the precision the file wrote it at.
            reference_point: Some(format!("{ref_x:.6} {ref_y:.6}")),
            prompt_points: None,
        })
    }
}

/// Maximum TOTAL point count in a gesture prompt, including ReferencePoint.
/// The observed corpus gestures are single-Paint and roughly 12 dabs; this is
/// a safety valve, not a sampling policy. Evidence over the bound is refused.
pub const MAX_GESTURE_PROMPT_POINTS: usize = 2048;

/// Prompt mapping and IPC-schema version. It also names the scoped cache-key
/// component, so a future coordinate/label policy cannot reuse today's alpha.
const GESTURE_PROMPT_MAPPING_VERSION: &str = "gp1";
const GESTURE_PROMPT_REFUSAL: &str = "gesture point prompt refused";

/// Build the exact point list sent to SAM, or `None` when the legacy path must
/// remain untouched. Only subtype 0 has measured gesture semantics.
fn gesture_prompt_points(
    subtype: u32,
    ref_x: f32,
    ref_y: f32,
    gesture: &[crate::recipe::BrushStroke],
) -> Result<Option<Vec<[f32; 2]>>> {
    if subtype != 0 {
        return Ok(None);
    }

    let mut dabs = Vec::new();
    for (stroke_i, stroke) in gesture.iter().enumerate() {
        for (token_i, token) in stroke.dabs.split('\n').enumerate() {
            let mut fields = token.split_whitespace();
            match fields.next() {
                Some("d") => {
                    let (Some(x), Some(y)) = (fields.next(), fields.next()) else {
                        bail!(
                            "{GESTURE_PROMPT_REFUSAL}: stroke {} token {} is not `d x y`",
                            stroke_i + 1,
                            token_i + 1
                        );
                    };
                    if fields.next().is_some() {
                        bail!(
                            "{GESTURE_PROMPT_REFUSAL}: stroke {} token {} is not `d x y`",
                            stroke_i + 1,
                            token_i + 1
                        );
                    }
                    let x = x.parse::<f32>().with_context(|| {
                        format!(
                            "{GESTURE_PROMPT_REFUSAL}: stroke {} token {} has a non-numeric x",
                            stroke_i + 1,
                            token_i + 1
                        )
                    })?;
                    let y = y.parse::<f32>().with_context(|| {
                        format!(
                            "{GESTURE_PROMPT_REFUSAL}: stroke {} token {} has a non-numeric y",
                            stroke_i + 1,
                            token_i + 1
                        )
                    })?;
                    if !x.is_finite() || !y.is_finite() {
                        bail!(
                            "{GESTURE_PROMPT_REFUSAL}: stroke {} token {} has a non-finite coordinate",
                            stroke_i + 1,
                            token_i + 1
                        );
                    }
                    if dabs.len() + 1 >= MAX_GESTURE_PROMPT_POINTS {
                        bail!(
                            "{GESTURE_PROMPT_REFUSAL}: {} points exceeds MAX_GESTURE_PROMPT_POINTS={MAX_GESTURE_PROMPT_POINTS}",
                            dabs.len() + 2
                        );
                    }
                    dabs.push([x, y]);
                }
                // These are brush STATE, never SAM evidence. MaskValue, Flow,
                // hardness and Radius likewise stay ignored: no weights,
                // negative labels, boxes, centroids, sampling or dense-mask
                // prompt is established by the Lightroom measurements.
                Some("r" | "f" | "h") => {}
                Some(kind) => bail!(
                    "{GESTURE_PROMPT_REFUSAL}: stroke {} token {} has unknown kind {kind:?}",
                    stroke_i + 1,
                    token_i + 1
                ),
                None => {}
            }
        }
    }
    if dabs.is_empty() {
        return Ok(None);
    }

    // Use the same six-place value the legacy `--reference-point` carries, so
    // the JSON list and its scoped cache identity describe what reaches Python.
    let reference_text = format!("{ref_x:.6} {ref_y:.6}");
    let mut reference = reference_text.split_whitespace().map(str::parse::<f32>);
    let reference = [reference.next().unwrap()?, reference.next().unwrap()?];
    if !reference[0].is_finite() || !reference[1].is_finite() {
        bail!("{GESTURE_PROMPT_REFUSAL}: ReferencePoint has a non-finite coordinate");
    }
    dabs.insert(0, reference);
    Ok(Some(dabs))
}

/// The word the sidecar puts inside [`SegmentReport::backend`] when the run
/// took the fallback tier instead of the model the user ruled for.
///
/// It is `python/segment.py`'s own `U2NET_LABEL`
/// (`"U^2-Net (FALLBACK - BiRefNet did not run)"`), and this matches the ONE
/// word in it that states the condition rather than the model — so a future
/// fallback under a different name still reads as a fallback here.
/// `the_backend_label_survives_the_sidecar_line` pins the pairing from this
/// side; the constant's comment in `segment.py` names this file from the other.
const FALLBACK_MARK: &str = "FALLBACK";

/// What the sidecar said about the run that produced the mask.
///
/// Returned instead of `()` because `--target subject` has TWO possible
/// answers (R29 B4) and every surface downstream — the GUI's status line, the
/// alpha cache's provenance marker — needs to know which one ran. Before this,
/// the only carrier was a stderr line the Rust side forwarded to a console the
/// windowed GUI does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentReport {
    /// The backend named in the sidecar's own brackets, e.g.
    /// `"BiRefNet e2bf8e4460fc"`. EMPTY when the line could not be found —
    /// an older `segment.py` on disk, which this bridge tolerates elsewhere
    /// too (see the `durable_adopt` belt at the end of [`segment_file`]).
    pub backend: String,
    /// Whether BiRefNet's imports resolved on this machine for this run.
    /// `None` for the single-tier backends, which have no such question, and
    /// for a sidecar too old to print the line.
    pub birefnet_deps: Option<bool>,
}

/// Does this backend label name the fallback tier? See [`FALLBACK_MARK`].
///
/// Free-standing so the GUI can ask it of the bare label it carries in
/// `Msg::Segmented` without reconstituting a [`SegmentReport`] — the one
/// definition of "this is a degraded run", used on both sides.
pub fn backend_is_fallback(backend: &str) -> bool {
    backend.contains(FALLBACK_MARK)
}

impl SegmentReport {
    /// Did this run take the fallback tier? See [`backend_is_fallback`].
    pub fn is_fallback(&self) -> bool {
        backend_is_fallback(&self.backend)
    }

    /// Parse the sidecar's stdout. Two lines matter and both are contracts
    /// (`python/segment.py`'s `main`):
    ///
    /// ```text
    /// segment.py: subject mask [BiRefNet e2bf8e4460fc] -> C:\…\mask.png
    /// segment.py: subject backend deps [ok]
    /// ```
    ///
    /// Split on `\r` as well as `\n` for the reason the stderr forwarder does:
    /// a progress bar rewrites one physical line, so a newline-only split can
    /// hand back a single enormous "line".
    ///
    /// A path with a `]` in it cannot confuse the first line — the label is
    /// taken from the FIRST `[` to the FIRST `]` after it, and both sit left of
    /// the ` -> ` the path follows.
    fn parse(stdout: &str) -> SegmentReport {
        let bracketed = |line: &str| -> Option<String> {
            let open = line.find('[')?;
            let rest = &line[open + 1..];
            let close = rest.find(']')?;
            Some(rest[..close].to_string())
        };
        let mut out = SegmentReport { backend: String::new(), birefnet_deps: None };
        for line in stdout.split(['\n', '\r']) {
            let line = line.trim();
            let Some(body) = line.strip_prefix("segment.py:") else { continue };
            let body = body.trim();
            if body.contains(" mask [") {
                if let Some(label) = bracketed(body) {
                    out.backend = label;
                }
            } else if body.starts_with("subject backend deps") {
                out.birefnet_deps = match bracketed(body).as_deref() {
                    Some("ok") => Some(true),
                    Some("missing") => Some(false),
                    // A third word is a sidecar this build does not understand;
                    // "unknown" is the honest answer, not a coin flip.
                    _ => None,
                };
            }
        }
        out
    }
}

#[derive(serde::Serialize)]
struct GesturePromptPayload<'a> {
    version: &'static str,
    points: &'a [[f32; 2]],
}

/// A staged prompt is caller-owned IPC and must never survive the sidecar run.
/// Drop covers spawn, timeout, non-zero exit, output refusal and success paths.
#[derive(Debug)]
struct StagedPromptFile {
    path: PathBuf,
}

impl Drop for StagedPromptFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn parse_reference_point_text(text: &str) -> Option<[f32; 2]> {
    let mut fields = text.split_whitespace();
    let out: [f32; 2] = [fields.next()?.parse().ok()?, fields.next()?.parse().ok()?];
    (fields.next().is_none() && out[0].is_finite() && out[1].is_finite()).then_some(out)
}

fn prompt_staging_path(input: &Path) -> PathBuf {
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "autoshade-ai-prompt-{}-{}-{}.json",
        std::process::id(),
        TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        crate::pipeline::stem(input)
    ))
}

fn stage_prompt_file(opts: &SegmentOpts, input: &Path) -> Result<Option<StagedPromptFile>> {
    let Some(points) = opts.prompt_points.as_deref() else { return Ok(None) };
    if opts.target != "object" {
        bail!("{GESTURE_PROMPT_REFUSAL}: --prompt-file is valid only for target object");
    }
    if !(2..=MAX_GESTURE_PROMPT_POINTS).contains(&points.len()) {
        bail!(
            "{GESTURE_PROMPT_REFUSAL}: point count {} is outside 2..={MAX_GESTURE_PROMPT_POINTS}",
            points.len()
        );
    }
    if points.iter().flatten().any(|v| !v.is_finite()) {
        bail!("{GESTURE_PROMPT_REFUSAL}: prompt contains a non-finite coordinate");
    }
    let reference = opts
        .reference_point
        .as_deref()
        .and_then(parse_reference_point_text)
        .context("gesture point prompt refused: object prompt has no valid ReferencePoint")?;
    if points[0] != reference {
        bail!("{GESTURE_PROMPT_REFUSAL}: first point is not the argv ReferencePoint");
    }

    let path = prompt_staging_path(input);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .with_context(|| format!("stage gesture point prompt {}", path.display()))?;
    // Only arm cleanup after `create_new` proves this process owns the file.
    let staged = StagedPromptFile { path };
    serde_json::to_writer(
        &mut file,
        &GesturePromptPayload { version: GESTURE_PROMPT_MAPPING_VERSION, points },
    )
    .with_context(|| format!("write gesture point prompt {}", staged.path.display()))?;
    file.flush()
        .with_context(|| format!("flush gesture point prompt {}", staged.path.display()))?;
    drop(file);
    Ok(Some(staged))
}

fn append_segment_args(
    cmd: &mut Command,
    opts: &SegmentOpts,
    input: &Path,
    output: &Path,
    prompt_file: Option<&Path>,
) {
    cmd.arg("-E")
        .arg(&opts.script)
        .arg("--input")
        .arg(input)
        .arg("--output")
        .arg(output)
        .arg("--target")
        .arg(&opts.target);
    if let Some(p) = &opts.reference_point {
        cmd.arg("--reference-point").arg(p);
    }
    if let Some(path) = prompt_file {
        cmd.arg("--prompt-file").arg(path);
    }
    // Where the model weights live. Inside a macOS `.app` the script's own
    // directory is signed and read-only, so the sidecar's script-relative
    // default cannot be the answer there (see `config::default_weights_dir`).
    cmd.args(crate::config::Config::load().weights_args());
}

/// Run the sidecar: `input` (any image file) → `output` (8-bit grayscale PNG).
/// The mask is in the INPUT's frame — feed it the original-frame preview so it
/// lands in the same space recipe masks live in.
pub fn segment_file(opts: &SegmentOpts, input: &Path, output: &Path) -> Result<SegmentReport> {
    if !opts.script.exists() {
        bail!(
            "segmentation sidecar not found at {} — run from the project dir or set \
             AUTOSHADE_SEGMENT_SCRIPT.",
            opts.script.display()
        );
    }
    crate::pipeline::ensure_parent(output)?;
    // BEFORE the spawn: both call sites (`store::claim_raster`,
    // `pipeline::unique_out`) reserve the name by CREATING a 0-byte file, so
    // "the mask exists" is true before the sidecar ever runs — the original
    // `exists()` guard here never fired for them.
    let before = crate::artifact_state(output);
    let prompt_file = stage_prompt_file(opts, input)?;
    // `crate::sidecar_command` carries the whole child preamble — the `.env`
    // ALLOWLIST, captured stdio, no console flash, a kill group — shared with
    // the denoise bridge and the backend probe below so none of them can drift.
    let mut cmd = crate::sidecar_command(&opts.python_bin);
    // `-E`: ignore PYTHON* environment variables — the second layer for that
    // family specifically (config.rs protects them too).
    append_segment_args(
        &mut cmd,
        opts,
        input,
        output,
        prompt_file.as_ref().map(|p| p.path.as_path()),
    );
    // Under the model slot: BiRefNet / OneFormer / SAM are VRAM-resident
    // models like every other, and `batch --jobs 3` is three of these at once.
    let run = crate::with_model_slot(|| {
        crate::run_sidecar_child(
            &mut cmd,
            "segmentation sidecar",
            &format!("{} {}", opts.python_bin, opts.script.display()),
            crate::denoise::sidecar_timeout(),
        )
    });
    let out = match run {
        Ok(out) => out,
        Err(error) => {
            crate::denoise::discard_failed_output(output, before);
            return Err(error);
        }
    };
    if !out.status.success() {
        crate::denoise::discard_failed_output(output, before);
        return Err(crate::sidecar_exit_error("segmentation sidecar", &out));
    }
    // Exit 0 alone is not success — THIS run must have produced a non-empty
    // mask (see `crate::sidecar_wrote` for the three refusals).
    if let Err(e) = crate::sidecar_wrote("segmentation sidecar", output, before) {
        crate::denoise::discard_failed_output(output, before);
        return Err(e);
    }
    // Byte-level acceptance is not MASK acceptance (L08-8): a sidecar that
    // wrote garbage (a truncated PNG, an HTML error body) used to be adopted
    // here and persist as the recipe's raster. The product must DECODE as a
    // raster before anything references it.
    if let Err(e) = crate::render::open_mask_bounded(output) {
        crate::denoise::discard_failed_output(output, before);
        return Err(e.context(format!(
            "segmentation sidecar produced an undecodable mask {}",
            output.display()
        )));
    }
    // WHAT THE SIDECAR SAID ON A RUN THAT SUCCEEDED, forwarded instead of
    // discarded (R29 B4). Until now `out.stderr` was read only on the failure
    // path, so a successful run could carry news no surface ever showed — and
    // R29 B4 created news worth showing: `--target subject` degrades to the
    // U²-Net fallback tier when BiRefNet cannot run, and the sidecar announces
    // that degradation here and nowhere else. "BiRefNet rendered this" and
    // "U²-Net rendered this because BiRefNet could not" are two different
    // sentences about the photographer's mask and must not collapse into one.
    // Also surfaces the first-run 444 MB download, which used to look like a
    // hang. Silent when the sidecar was silent.
    //
    // OUR OWN LINES ONLY, and the filter is a contract rather than a guess:
    // every line this sidecar family writes deliberately carries one of two
    // prefixes — `segment.py:` from this script's own `print`/`die`, and
    // `[denoise]` from the shared verified downloader it borrows. Everything
    // else on that stream belongs to a library. Measured, on the object
    // backend: `transformers` writes a 245 KB carriage-return progress bar per
    // mask, which forwarding wholesale would dump on the photographer's console
    // and bury the one line that matters. The failure path is unfiltered and
    // stays that way — a crash's message can come from anywhere.
    //
    // NOT through `sidecar_tail` either: that helper keeps the LAST 400
    // characters, which is right for a crash (the message ends the traceback)
    // and wrong here — a warning puts its headline first, and the 400-character
    // tail cut "WARNING - the BiRefNet subject backend did not run" off the
    // front of the very disclosure this block exists to carry.
    let said = String::from_utf8_lossy(&out.stderr);
    // `\r` as well as `\n`: progress bars rewrite one physical line, so
    // splitting on newlines alone can hand back a single 245 KB "line".
    for line in said.split(['\n', '\r']) {
        let line = line.trim();
        if line.starts_with("segment.py:") || line.starts_with("[denoise]") {
            eprintln!("[segment] {line}");
        }
    }
    // The mask must be durable BEFORE any recipe references it (L03). The
    // sidecar fsyncs before its os.replace now — this adopt is the belt for
    // an older script on disk, at the cost of one flush.
    crate::store::durable_adopt(output)
        .with_context(|| format!("sync segmentation output {}", output.display()))?;
    // STDOUT, which until now was read only to pad a failure message. It
    // carries the one fact the mask itself cannot: which of `--target
    // subject`'s two backends actually answered.
    Ok(SegmentReport::parse(&String::from_utf8_lossy(&out.stdout)))
}

/// Can THIS machine run the BiRefNet subject backend right now?
///
/// `Some(true)` / `Some(false)` from the sidecar's `--probe-backend`, `None`
/// when the question could not be asked at all (no sidecar, no Python, a
/// sidecar too old to know the flag) — and `None` must never be read as "no",
/// because acting on it would recompute alphas on evidence nobody has.
///
/// **Memoised for the process, and the memo is the point.** The probe costs one
/// interpreter start plus three imports: measured 4.3 s where torchvision IS
/// installed (it pulls torch in), ~0.1 s where it is not, against 0.06 s for a
/// bare `python -c pass`. A recipe with four AI masks must pay that at most
/// once, and [`resolve_ai_masks`] spends it at most once per develop — only
/// when a CACHED alpha's marker says it came from the fallback tier on a
/// machine that could not do better. On a machine that never fell back, or one
/// that still cannot, this is never called or returns in ~0.1 s.
///
/// The memo is keyed on nothing: a dependency appearing mid-session is a case
/// the NEXT session picks up, which is the same granularity `resolve_ai_masks`
/// already gives the cache.
fn birefnet_deps_available(opts: &SegmentOpts) -> Option<bool> {
    use std::sync::OnceLock;
    static PROBED: OnceLock<Option<bool>> = OnceLock::new();
    *PROBED.get_or_init(|| {
        if !opts.script.exists() {
            return None;
        }
        // The SAME child discipline as the segmentation spawn, because it is
        // literally the same helper: an allowlisted `.env`, no inherited
        // console, and a kill group so a wedged probe cannot outlive the
        // develop. `-E` is this argv's own second layer against PYTHON*.
        let mut cmd = crate::sidecar_command(&opts.python_bin);
        cmd.arg("-E")
            .arg(&opts.script)
            .arg("--target")
            .arg("subject")
            .arg("--probe-backend")
            .args(crate::config::Config::load().weights_args());
        let out = crate::run_sidecar_child(
            &mut cmd,
            "segmentation backend probe",
            &format!("{} {}", opts.python_bin, opts.script.display()),
            crate::denoise::sidecar_timeout(),
        )
        .ok()?;
        if !out.status.success() {
            return None;
        }
        SegmentReport::parse(&String::from_utf8_lossy(&out.stdout)).birefnet_deps
    })
}

/// The provenance marker written beside one cached AI alpha.
///
/// **Why a sidecar FILE and not a term in the cache key.** The key is spelled
/// by the Rust side BEFORE the sidecar chooses a backend, so it cannot contain
/// the answer — that is exactly the limitation R29 B4 registered and this
/// closes. The marker is written AFTER the run, by the side that has just been
/// told which backend answered.
///
/// It lives at `<alpha>.backend`, i.e. `ai-mask-<hash>.backend` beside
/// `ai-mask-<hash>.png` in the photo's own develop dir, so it is swept, cleared
/// and snapshotted with the alpha it describes and never outlives it in a way
/// that matters (a stray marker with no PNG is simply never read). It is NOT a
/// recipe reference, so nothing relativizes it and no schema grows a field.
///
/// Three lines, `key=value`, version-stamped — the same shape every other
/// small store record in this tree carries:
///
/// ```text
/// autoshade-ai-mask-backend v1
/// backend=U^2-Net (FALLBACK - BiRefNet did not run)
/// birefnet-deps=missing
/// ```
struct BackendMarker {
    backend: String,
    /// The dependency verdict AT THE TIME the alpha was written — not now.
    /// This is what makes the re-derivation rule terminate: see
    /// [`should_renew_cached_alpha`].
    birefnet_deps: Option<bool>,
}

const BACKEND_MARKER_HEADER: &str = "autoshade-ai-mask-backend v1";

/// A marker is three short lines; anything larger is not one. Bounded for the
/// reason every read in the store module is (R28 2a): the develop dir is not
/// always written by this app.
const MAX_BACKEND_MARKER: u64 = 4 * 1024;

fn backend_marker_path(alpha: &Path) -> PathBuf {
    alpha.with_extension("backend")
}

impl BackendMarker {
    fn render(&self) -> String {
        let deps = match self.birefnet_deps {
            Some(true) => "ok",
            Some(false) => "missing",
            None => "unknown",
        };
        format!("{BACKEND_MARKER_HEADER}\nbackend={}\nbirefnet-deps={deps}\n", self.backend)
    }

    fn parse(text: &str) -> Option<BackendMarker> {
        let mut lines = text.lines();
        // The header is a GATE, not decoration: without it this would happily
        // read provenance out of any file that happened to sit at the name.
        if lines.next()?.trim() != BACKEND_MARKER_HEADER {
            return None;
        }
        let mut m = BackendMarker { backend: String::new(), birefnet_deps: None };
        for line in lines {
            if let Some(v) = line.strip_prefix("backend=") {
                m.backend = v.trim_end().to_string();
            } else if let Some(v) = line.strip_prefix("birefnet-deps=") {
                m.birefnet_deps = match v.trim() {
                    "ok" => Some(true),
                    "missing" => Some(false),
                    _ => None,
                };
            }
        }
        Some(m)
    }

    fn read(alpha: &Path) -> Option<BackendMarker> {
        let p = backend_marker_path(alpha);
        let text = crate::store::read_text_capped(&p, MAX_BACKEND_MARKER).ok()?;
        BackendMarker::parse(&text)
    }

    /// Best effort, and deliberately so: the ALPHA is the artifact, the marker
    /// is provenance about it. A marker that could not be written costs one
    /// missed re-derivation opportunity; refusing the mask over it would cost
    /// the photographer their selection.
    fn write(alpha: &Path, report: &SegmentReport) {
        let m = BackendMarker {
            backend: report.backend.clone(),
            birefnet_deps: report.birefnet_deps,
        };
        let _ = crate::store::durable_write(&backend_marker_path(alpha), m.render().as_bytes());
    }
}

/// Should a cache HIT be thrown away and re-segmented?
///
/// Exactly one case says yes, and it is the one R29 B4 registered as missing:
/// **the alpha was produced by the fallback tier BECAUSE this machine could
/// not run BiRefNet, and it now can.** The photographer installed torchvision
/// since; serving them the softer U²-Net edges forever, under a cache key that
/// records neither model, is the cache lying about provenance.
///
/// **Why the recorded verdict and not just "is it a fallback".** A machine that
/// has the dependencies but fails for another reason — a digest mismatch, a
/// card that will not hold the weights — falls back too, and re-running it on
/// every develop would be an infinite retry loop that never improves. Comparing
/// the verdict RECORDED WITH THE ALPHA against today's makes the rule fire only
/// on an actual CHANGE in this machine's capability, so it fires once and then
/// stops: the re-run rewrites the marker with today's verdict either way.
///
/// **NO MARKER means gen-1, and gen-1 is renewed ONCE.** This arm used to
/// leave an unmarked alpha alone, on the premise that the population was empty:
/// "`AI_BACKEND_GENERATION` 2 has not shipped, so every alpha that survives
/// into v0.35.0 re-derives once anyway". That premise was false when it was
/// written — the constant has been 2 since v0.35.0 — so every alpha a v0.35.0
/// build cached BEFORE markers existed is on disk right now under today's
/// generation, with no provenance, and was being served forever with softer
/// edges nobody could see recorded. So the policy reads what is actually on
/// disk: a marker present is trusted; a marker ABSENT means the alpha predates
/// provenance, is treated as gen-1, and is re-derived once. The re-run writes a
/// marker, so it happens once per alpha and never again.
///
/// **And only where a replacement can actually be produced.** The renewal path
/// DELETES the cached alpha before re-running (see `resolve_ai_masks`, which
/// must, or `sidecar_wrote` reads the stale file as this run's output), so
/// renewing on a machine that cannot segment would trade a good mask for an
/// `unresolved`. Both arms therefore require today's probe to say `Some(true)`:
/// an unanswerable probe (no interpreter, no script, a probe that timed out)
/// leaves the cache exactly as it is.
fn should_renew_cached_alpha(alpha: &Path, opts: &SegmentOpts) -> bool {
    let marker = BackendMarker::read(alpha);
    // The MARKER half first, so the 4.3 s probe is never spent on an alpha
    // whose own record already says the answer cannot change.
    if let Some(m) = marker.as_ref()
        && (!backend_is_fallback(&m.backend) || m.birefnet_deps != Some(false))
    {
        return false;
    }
    renewal_verdict(marker.as_ref(), birefnet_deps_available(opts))
}

/// The decision of [`should_renew_cached_alpha`] with today's verdict handed
/// IN, so the rule can be exercised by a test instead of being reachable only
/// through a real interpreter and a process-wide memo — the same split
/// [`ai_cache_key_gen`] makes for the generation term.
///
/// Both branches end in `deps_now == Some(true)` and that is the termination
/// argument: a marked fallback is renewed only on a machine that has GAINED the
/// backend (the re-run rewrites the verdict, so it cannot fire twice), and an
/// unmarked alpha only where a replacement can be produced (the re-run writes
/// the marker, so it cannot fire twice either).
fn renewal_verdict(m: Option<&BackendMarker>, deps_now: Option<bool>) -> bool {
    match m {
        Some(m) => {
            backend_is_fallback(&m.backend)
                && m.birefnet_deps == Some(false)
                && deps_now == Some(true)
        }
        None => deps_now == Some(true),
    }
}

/// What one [`resolve_ai_masks`] pass did, for the disclosure channels.
///
/// Counts, never a boolean: "3 AI masks re-derived, 1 declined" is a different
/// sentence from "some AI masks did not render", and the photographer needs
/// the first one.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AiMaskResolution {
    /// Masks that now have an alpha — cache hits included.
    pub resolved: usize,
    /// Masks reused from the cache without running the model.
    pub cached: usize,
    /// Masks whose CACHED alpha was discarded and re-segmented because this
    /// machine gained the primary backend since it was written
    /// ([`should_renew_cached_alpha`]). Counted separately from `resolved`'s
    /// plain re-derivations: "your machine can now do better, so this mask was
    /// redone" is a different sentence from "this mask had no alpha yet", and
    /// the photographer paying seconds of GPU is owed the first one.
    pub renewed: usize,
    /// Masks with no alpha, each with the reason, in recipe order. These
    /// render INERT and raise [`crate::xmp::MaskImportReason::AiMaskUnresolved`].
    pub unresolved: Vec<(String, String)>,
}

impl AiMaskResolution {
    /// One English line for the CLI, or `None` when there was nothing to say.
    ///
    /// It always names the RECOMPUTATION, never just the count: a
    /// photographer who sees "3 AI masks rendered" and does not see "by the
    /// local segmenter, not Adobe's" has been told the wrong thing.
    pub fn describe(&self) -> Option<String> {
        if self.resolved == 0 && self.unresolved.is_empty() {
            return None;
        }
        let mut s = String::new();
        if self.resolved > 0 {
            s.push_str(&format!(
                "{} AI mask(s) re-derived by the local segmenter (NOT Adobe's own raster — the \
                 sidecar carries no pixels, so the alpha is an approximation of the \
                 photographer's intent)",
                self.resolved
            ));
            if self.cached > 0 {
                s.push_str(&format!("; {} reused from the develop cache", self.cached));
            }
            if self.renewed > 0 {
                s.push_str(&format!(
                    "; {} re-segmented because this machine can now run the BiRefNet subject \
                     backend it previously fell back from",
                    self.renewed
                ));
            }
        }
        for (name, why) in &self.unresolved {
            if !s.is_empty() {
                s.push_str("; ");
            }
            s.push_str(&format!("AI mask \"{name}\" carried but NOT rendered ({why})"));
        }
        Some(s)
    }
}

/// The cache key for one AI mask's recomputed alpha: everything that decides
/// the pixels, and nothing that does not.
///
/// `(photo identity, subtype, reference point, FRAME, backend generation)` plus
/// a scoped `gp1` component only when subtype 0 sends gesture dabs. Thus all
/// unaffected generation-2 keys stay byte-identical, while a changed ordered
/// point list cannot reuse a ReferencePoint-only alpha. The NAME is deliberately
/// absent: it is a localised label the photographer may rename without changing
/// one pixel.
///
/// **The frame term is R28 Batch-3 (adjudication F1-A), and the sentence above
/// was FALSE without it.** The segmenter runs on the frame
/// [`stage_source_frame`] stages, and that frame is chosen by the recipe's
/// `quarter_turns` — so the turn decides the pixels as surely as the click
/// does. A rotate normally moves the click too
/// ([`crate::render::orient_recipe_coords`] turns `ref_x`/`ref_y` with the
/// frame), which hid the omission behind a key that changed anyway — except at
/// the ONE point every quarter turn leaves where it was, the frame centre
/// `(0.5, 0.5)`. A mask clicked there kept its key across a rotate and the
/// cache served the alpha segmented in the OLD frame, sideways, with every
/// surface reporting a normal cache hit.
///
/// **Behaviour disclosure: every alpha cached by v0.33 and earlier re-derives
/// once.** Adding a field re-spells every key, so the first develop after this
/// build runs the segmenter again per mask (seconds of GPU) and reports it
/// through [`AiMaskResolution::describe`] as the re-derivation it is. That is
/// cache invalidation doing its job — the alternative is serving alphas whose
/// frame nobody recorded. The superseded PNGs stay in the develop dir, the
/// same accepted residue as any superseded raster ([`crate::store::claim_raster`]).
///
/// `AI_BACKEND_GENERATION` is bumped whenever the segmenter's own output would
/// change — a model re-pin, a preprocessing change, the mask-size cap. Without
/// it the cache would happily serve an alpha produced by a model this build no
/// longer runs, which is the one way a cache can lie about provenance. It is
/// deliberately NOT bumped for the frame term: the model did not change, the
/// key's shape did, and conflating the two would leave the next reader thinking
/// this build's segmenter differs from v0.33's.
///
/// **Generation 2 (R29 B4, user ruling five of 2026-08-21): the SUBJECT backend
/// is now `ZhengPeng7/BiRefNet` and every subject alpha cached by v0.34 and
/// earlier re-derives once.** This is the case the constant was written for — a
/// model re-pin, measured on the photographer's own library and ruled on rather
/// than guessed. The sky and object backends did not move; they re-derive too,
/// because one constant covers all three, and the alternative (a generation per
/// backend) buys three fields to save one re-run of a model whose alpha is
/// cached beside the develop anyway.
///
/// **The limitation this constant CANNOT express, and where it is handled
/// instead (R29 C3/C4).** Generation 2 means "BiRefNet, or U²-Net if this
/// machine cannot run BiRefNet" — the Rust side spells the key before the
/// sidecar chooses the backend, so no term of this string can record which one
/// answered, and widening the generation would not help: it is one number for
/// every machine, and the fact in question differs per machine. A machine that
/// fell back and LATER installs torchvision used to keep being served its
/// U²-Net alphas forever, with "delete the develop's `ai-mask-*.png`" as the
/// only remedy — a manual step nobody could know they needed. That is now
/// automatic and lives one layer out, in the per-alpha [`BackendMarker`] that
/// [`should_renew_cached_alpha`] reads: provenance belongs beside the artifact,
/// not in its name.
const AI_BACKEND_GENERATION: u32 = 2;

fn ai_cache_key(raw: &Path, subtype: u32, ref_x: f32, ref_y: f32, quarter_turns: u8) -> String {
    ai_cache_key_gen(raw, subtype, ref_x, ref_y, quarter_turns, AI_BACKEND_GENERATION)
}

fn ai_cache_key_with_prompt(
    raw: &Path,
    subtype: u32,
    ref_x: f32,
    ref_y: f32,
    quarter_turns: u8,
    prompt_points: Option<&[[f32; 2]]>,
) -> String {
    let Some(prompt_points) = prompt_points else {
        return ai_cache_key(raw, subtype, ref_x, ref_y, quarter_turns);
    };
    ai_cache_key_gen_scoped(
        raw,
        subtype,
        ref_x,
        ref_y,
        quarter_turns,
        AI_BACKEND_GENERATION,
        Some((prompt_points, GESTURE_PROMPT_MAPPING_VERSION)),
    )
}

/// [`ai_cache_key`] with the generation handed IN, so the term can be exercised
/// by a test instead of being the one field in the identity string that only a
/// release could prove. Nothing but [`ai_cache_key`] and its tests calls it, and
/// nothing but [`AI_BACKEND_GENERATION`] is ever passed in production.
fn ai_cache_key_gen(
    raw: &Path,
    subtype: u32,
    ref_x: f32,
    ref_y: f32,
    quarter_turns: u8,
    generation: u32,
) -> String {
    ai_cache_key_gen_scoped(
        raw,
        subtype,
        ref_x,
        ref_y,
        quarter_turns,
        generation,
        None,
    )
}

fn fnv1a64(bytes: impl IntoIterator<Item = u8>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn gesture_prompt_cache_component(points: &[[f32; 2]], version: &str) -> String {
    // The sent VALUES, not BrushStroke storage: two canonical IEEE-754 words
    // per ordered point. Duplicate points remain duplicate words; r/f/h and
    // value/radius/flow/hardness never enter this stream because Python never
    // receives them. Little-endian fixes the hash across host architectures.
    let bytes = points
        .iter()
        .flat_map(|point| point.iter())
        .flat_map(|value| value.to_bits().to_le_bytes());
    format!("|{version}:{:016x}", fnv1a64(bytes))
}

fn ai_cache_key_gen_scoped(
    raw: &Path,
    subtype: u32,
    ref_x: f32,
    ref_y: f32,
    quarter_turns: u8,
    generation: u32,
    prompt: Option<(&[[f32; 2]], &str)>,
) -> String {
    ai_cache_key_from_photo_key(
        &crate::store::photo_key(raw),
        subtype,
        ref_x,
        ref_y,
        quarter_turns,
        generation,
        prompt,
    )
}

fn ai_cache_key_from_photo_key(
    photo_key: &str,
    subtype: u32,
    ref_x: f32,
    ref_y: f32,
    quarter_turns: u8,
    generation: u32,
    prompt: Option<(&[[f32; 2]], &str)>,
) -> String {
    // FNV-1a over the identity string: small, stable across runs and platforms
    // (unlike `DefaultHasher`, whose output std explicitly does not guarantee
    // between releases — a cache name that moved between builds would silently
    // re-run the model on every upgrade).
    //
    // `% 4` because that is what the RENDER folds the field by
    // (`render::quarter_turn_orientation`): a hand-edited `quarter_turns: 5`
    // renders as one turn, and the key must not invent a second frame for it.
    let mut ident = format!(
        "{photo_key}|{subtype}|{ref_x:.6}|{ref_y:.6}|t{}|{generation}",
        quarter_turns % 4
    );
    if let Some((points, version)) = prompt {
        ident.push_str(&gesture_prompt_cache_component(points, version));
    }
    let h = fnv1a64(ident.bytes());
    format!("ai-mask-{h:016x}")
}

/// Give every [`crate::recipe::MaskGeometry::AiMask`] in `recipe` an alpha,
/// running the segmentation sidecar only for the ones that do not already have
/// a usable cached raster.
///
/// **This is a RECOMPUTATION, not an import, and the whole design turns on
/// that.** Lightroom's `Mask/Image` component carries no raster and no
/// raster geometry — only the intent (`MaskSubType` + `ReferencePoint`), an
/// optional region-hint gesture, and provenance digests. So the only way to
/// render one is to run a segmenter of our own, whose alpha differs from Adobe's
/// at every edge and can differ grossly on a hard scene. Every surface that
/// shows the result must say so;
/// [`AiMaskResolution::describe`] is this function's half of that, and
/// [`crate::xmp::MaskImportReason::AiMaskRecomputed`] is the parser's.
///
/// **Lazy and cached.** Importing a library must not spawn a model run per
/// photo, so nothing happens at parse time; this runs at DEVELOP time, and a
/// cache hit costs one `open_mask_bounded` instead of seconds of GPU. The
/// raster lands in the photo's own develop dir under a name derived from
/// [`ai_cache_key`], so it is swept, snapshotted and relativized with every
/// other mask raster (`LocalAdjustment::bitmap_paths_mut`).
///
/// **A cache hit is not unconditional.** Each alpha carries a
/// [`BackendMarker`] naming the backend that made it, and one written by the
/// fallback tier on a machine that could not run BiRefNet is thrown away once
/// that machine can — see [`should_renew_cached_alpha`] for why that rule
/// terminates instead of retrying forever.
///
/// **TWO paths, and they are not interchangeable (R28 Batch-3, adjudication
/// F1-C).** `raw` is the PHOTO — the identity every cache decision is made on:
/// [`ai_cache_key`] hashes it and [`crate::store::raster_target`] homes the
/// alpha in ITS develop dir, which is what makes the file relativizable,
/// snapshottable and sweepable. `src` is the PIXELS the render will use, and
/// that may be a baked retouch master (`store::render_source_checked`) living
/// somewhere else entirely. Both call sites used to hand the master in as the
/// only argument, so the key and the cache home were computed from the master's
/// path — a develop directory belonging to no photo — and the staging decoder
/// (RAW-only, then) simply failed on it.
///
/// **The frame is the RECIPE's, not the disk's (adjudication F1-B).** The
/// staged frame is decoded at `recipe.quarter_turns`, the same number
/// `render::render_to_image_in` and `render::render_baked_to_image` turn by, so
/// the alpha is segmented in the frame it will be sampled in. Reading the turn
/// back off the SAVED develop instead (`store::saved_quarter_turns`) made a
/// recipe that disagrees with the store — an external `apply`, a rotate not yet
/// saved — segment one frame and render another, and cached the result under a
/// key that recorded neither.
///
/// **Both layers of a two-layer develop** (`EditRecipe::all_masks_mut`, v1.19.4):
/// the engine draws both layers' masks, so an AI mask in either one needs its
/// alpha. The frame and the cache are the card's, the same for both.
///
/// **A failure is never silent and never fatal.** A missing sidecar, a missing
/// dependency, a declined mask (the sidecar's exit 3) or an undecodable output
/// all leave `raster` at `None` — which the render treats as "this mask needs
/// pixels and has none" and SKIPS the whole adjustment rather than applying it
/// at weight 0 (a 0 under `inverted` would apply the edit to the entire
/// frame). The reason is carried out in `unresolved`.
pub fn resolve_ai_masks(
    cfg: &Config,
    raw: &Path,
    src: &Path,
    recipe: &mut crate::recipe::EditRecipe,
) -> AiMaskResolution {
    use crate::recipe::MaskGeometry;

    let mut out = AiMaskResolution::default();
    // Read the frame ONCE, before the mask walk borrows the recipe mutably —
    // and read it from the recipe being resolved, which is the whole point of
    // handing this function the authoritative recipe in the first place.
    let turns = recipe.quarter_turns % 4;
    // The source frame the sidecar segments in. Produced ONCE and only when
    // something actually needs it — a recipe with no unresolved AI mask must
    // not pay a RAW decode.
    let mut preview: Option<Option<PathBuf>> = None;

    for m in recipe.all_masks_mut() {
        let mask_name = if m.name.is_empty() { "unnamed".to_string() } else { m.name.clone() };
        // A ZONE mask arrives with its alpha already in hand and this function
        // must not touch it (`crate::recipe::MaskRole::is_zone`). The zoned
        // reverse-fit renders that alpha itself, claims it beside the develop
        // and then measures the zone's exposure, colour gains and saturation
        // AGAINST IT; re-segmenting would swap the population every one of
        // those numbers was solved on, silently, for a differently-edged sky
        // from a model run that also costs seconds of GPU. It is not a cache
        // and there is nothing to renew.
        //
        // An UNRESOLVED zone still resolves here — that is a rotate having
        // dropped the alpha, and subtype 2 at the turned reference point is
        // exactly the sky this zone means.
        let zone_owns_its_alpha = m.role.is_zone();
        for g in std::iter::once(&mut m.mask).chain(m.components.iter_mut().map(|c| &mut c.geometry))
        {
            let MaskGeometry::AiMask { subtype, ref_x, ref_y, gesture, raster, .. } = g else {
                continue;
            };
            if zone_owns_its_alpha && raster.is_some() {
                // Deliberately uncounted: `resolved` / `cached` are the
                // segmenter's own tallies and `describe` renders them as "N AI
                // mask(s) re-derived by the local segmenter". This mask was not.
                continue;
            }
            let (subtype, rx, ry) = (*subtype, *ref_x, *ref_y);
            let prompt_points = match gesture_prompt_points(subtype, rx, ry, gesture) {
                Ok(points) => points,
                Err(e) => {
                    out.unresolved.push((mask_name.clone(), format!("{e:#}")));
                    continue;
                }
            };
            // KEYED AND HOMED ON THE PHOTO, never on the pixel source (F1-C).
            let target = crate::store::raster_target(
                raw,
                &frame_scoped_key(
                    ai_cache_key_with_prompt(raw, subtype, rx, ry, turns, prompt_points.as_deref()),
                    src,
                ),
            );
            // Built BEFORE the cache probe now, because the probe needs it —
            // `should_renew_cached_alpha` asks the sidecar whether this machine
            // has gained the primary backend. Still cheap (two clones and a
            // format), and a subtype with no backend keeps its old behaviour:
            // the cache still answers for it, and only a MISS reports it.
            let mut opts = SegmentOpts::for_ai_mask(cfg, subtype, rx, ry);
            if let Some(opts) = opts.as_mut() {
                opts.prompt_points = prompt_points;
            }
            // CACHE HIT, and it is checked by DECODING, not by `exists()`: a
            // half-written or truncated PNG on disk is exactly the file a
            // cheap existence test would serve forever.
            let mut renewing = false;
            if target.exists() && crate::render::open_mask_bounded(&target).is_ok() {
                renewing = opts.as_ref().is_some_and(|o| should_renew_cached_alpha(&target, o));
                if !renewing {
                    *raster = Some(target.to_string_lossy().into_owned());
                    out.resolved += 1;
                    out.cached += 1;
                    continue;
                }
                // Cleared BEFORE the re-run, both files. `sidecar_wrote`
                // refuses an output whose length AND mtime are unchanged, so a
                // stale alpha left in place could turn a real re-run into a
                // reported failure; and a marker left behind a re-run that
                // fails would keep claiming a provenance nothing produced.
                let _ = std::fs::remove_file(&target);
                let _ = std::fs::remove_file(backend_marker_path(&target));
            }
            let Some(opts) = opts else {
                out.unresolved.push((mask_name.clone(), format!("no backend for subtype {subtype}")));
                continue;
            };
            if !opts.script.exists() {
                out.unresolved.push((
                    mask_name.clone(),
                    format!("the segmentation sidecar is not at {}", opts.script.display()),
                ));
                continue;
            }
            // The preview, decoded at most once per call — from the RENDER
            // SOURCE's pixels, in the RECIPE's frame.
            let input = preview.get_or_insert_with(|| stage_source_frame(src, turns));
            let Some(input) = input.as_ref() else {
                out.unresolved
                    .push((mask_name.clone(), "the source frame could not be decoded".into()));
                continue;
            };
            match segment_file(&opts, input, &target) {
                Ok(report) => {
                    // The marker lands with the alpha, not before it: a
                    // provenance record for a mask that does not exist would be
                    // read by the next develop and believed.
                    BackendMarker::write(&target, &report);
                    *raster = Some(target.to_string_lossy().into_owned());
                    out.resolved += 1;
                    // Counted on the SUCCESS arm, so `renewed` means "was
                    // re-segmented", which is what the disclosure says. A
                    // renewal whose re-run failed is an `unresolved`, and
                    // claiming it as a re-derivation would be the counter
                    // reporting an intention rather than an outcome.
                    if renewing {
                        out.renewed += 1;
                    }
                }
                Err(e) => {
                    // `segment_file` already discarded whatever it wrote, so
                    // the cache is not poisoned with a failed run.
                    out.unresolved.push((mask_name.clone(), format!("{e:#}")));
                }
            }
        }
    }
    // The staged source frame is an intermediate — the MASKS are the artifacts.
    if let Some(Some(p)) = preview.as_ref() {
        let _ = std::fs::remove_file(p);
    }
    out
}

/// Stage the render source's preview as a PNG for the sidecar, in the frame
/// `quarter_turns` produces — or `None` if it cannot be decoded.
///
/// **The RECIPE's frame, and the same door the render uses.**
/// [`crate::decode::decode_any_turned`] dispatches RAW → `decode_raw_turned`
/// (EXIF composed with the turn) and baked → `decode_baked` + the turn, which
/// is exactly the pair `render::render_to_image_in` / `render::
/// render_baked_to_image` apply — so the frame the segmenter sees IS the frame
/// the alpha will be sampled in, for a camera RAW and for a baked retouch
/// master alike. Before R28 Batch-3 this called the RAW-only decoder with the
/// turn read off the saved develop: a baked master could not be decoded at all
/// (the mask was carried, disclosed, and never rendered), and a recipe whose
/// turn differed from the store's produced a correct-looking alpha in the wrong
/// frame (adjudication F1-B/C).
///
/// A `crs:ReferencePoint` is normalised to the frame the photographer clicked
/// in, and `orient_recipe_coords` turns it with every rotate, so the click and
/// this frame stay in the same space; the mask is sampled in that same
/// normalised space (`render::sample_gray_norm`), so both ends agree without
/// either one knowing the photo's pixel dimensions.
fn stage_source_frame(src: &Path, quarter_turns: u8) -> Option<PathBuf> {
    let frame = mask_source_frame(src, quarter_turns, SEGMENT_FRAME_EDGE)
        .map_err(|e| {
            eprintln!("⚠ AI mask: cannot decode {} for segmentation: {e:#}", src.display());
        })
        .ok()?;
    let out = staging_path(src);
    frame
        .to_rgb8()
        .save(&out)
        .map_err(|e| eprintln!("⚠ AI mask: cannot stage the source frame {}: {e}", out.display()))
        .ok()?;
    Some(out)
}

/// The longest edge a RAW's sensor develop is made at for the segmenter: the
/// alpha is sampled in normalised coordinates at any render size, and the
/// desktop app segments its own working preview, which is no larger.
const SEGMENT_FRAME_EDGE: u32 = 4096;

/// The frame a mask raster is CUT on for `src`, in the recipe's quarter turns,
/// no longer than `max_edge` — shared by the segmenter and the face finder.
///
/// **A RAW's frame is its SENSOR develop, never its embedded preview**
/// (2026-10-26; the v1.2.2 lesson, `fit::same_frame_plausible_dims`). The
/// preview is the camera's choice: a body set to an in-camera aspect (Sony at
/// 4:3) stores a centred 4:3 CROP of the 3:2 sensor, so a mask normalised on
/// it was stretched and shifted on the render, which samples the sensor frame.
/// The neutral develop (`render::render_to_image` of a default recipe in the
/// recipe's turn) IS that frame, and it is the frame the desktop app already
/// segments and finds faces on — so every surface now cuts the same mask for
/// the same photo. A baked source (a retouch master, a JPEG) is its own pixels.
pub(crate) fn mask_source_frame(src: &Path, quarter_turns: u8, max_edge: u32) -> anyhow::Result<image::DynamicImage> {
    mask_source_frame_with(src, quarter_turns, max_edge, |p, turns, edge| {
        crate::render::render_to_image(
            p,
            &crate::recipe::EditRecipe { quarter_turns: turns, ..Default::default() },
            None,
            Some(edge),
        )
    })
}

/// [`mask_source_frame`] with the sensor develop handed in, so the frame RULE
/// is testable without a RAW file.
pub(crate) fn mask_source_frame_with(
    src: &Path,
    quarter_turns: u8,
    max_edge: u32,
    develop: impl FnOnce(&Path, u8, u32) -> anyhow::Result<image::DynamicImage>,
) -> anyhow::Result<image::DynamicImage> {
    if crate::decode::is_raw(src) {
        return develop(src, quarter_turns, max_edge);
    }
    let p = crate::decode::decode_any_turned(src, quarter_turns)?.preview;
    // `thumbnail` also ENLARGES a smaller frame to the box; only shrink.
    Ok(if p.width().max(p.height()) > max_edge { crate::render::thumbnail(&p, max_edge, max_edge) } else { p })
}

/// The cache key of an alpha cut on `src`'s mask frame. A RAW's frame changed
/// on 2026-10-26 from the embedded preview to the sensor develop
/// ([`mask_source_frame`]), so its key carries that frame and an alpha cut on
/// the old frame is never served for the new one; a baked source's frame did
/// not change and its key stays byte-identical.
fn frame_scoped_key(key: String, src: &Path) -> String {
    if !crate::decode::is_raw(src) {
        return key;
    }
    let h = fnv1a64(format!("{key}|frame=sensor-develop").bytes());
    format!("ai-mask-{h:016x}")
}

/// A FRESH temp name for one staged source frame.
///
/// pid + seq + stem, the shape `style::stage_embed_frame` settled on after
/// the pid + tag pair proved insufficient there for exactly this reason.
/// `resolve_ai_masks` has two single-photo callers today (`apply`, `auto`)
/// and neither runs concurrently, so the collision is LATENT
/// rather than live — which is precisely why the sequence belongs here and not
/// in a future incident report: the day a pool calls this (the `--jobs`
/// sequencer already runs `process_one` three-wide) two workers staging the
/// same stem would overwrite each other's frame and each other's cleanup, and
/// the symptom would be one photo's mask computed on another photo's pixels.
/// R28 Batch-3, adjudication F1-D.
fn staging_path(src: &Path) -> PathBuf {
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "autoshade-ai-src-{}-{}-{}.png",
        std::process::id(),
        TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        crate::pipeline::stem(src)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest_fixture(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("autoshade-multi-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p2 = image::GrayImage::from_pixel(2, 2, image::Luma([64]));
        let p5 = image::GrayImage::from_pixel(2, 2, image::Luma([192]));
        p2.save(dir.join("class-2.png")).unwrap();
        p5.save(dir.join("class-5.png")).unwrap();
        (dir.clone(), dir.join("manifest.json"))
    }

    #[test]
    fn multi_class_planes_are_normalised_and_ordered() {
        let (dir, manifest) = manifest_fixture("normalised");
        let text = r#"{"version":1,"width":2,"height":2,"planes":[{"class_id":5,"label":"tree","mean_confidence":0.8,"share":0.75,"path":"class-5.png"},{"class_id":2,"label":"sky","mean_confidence":0.9,"share":0.25,"path":"class-2.png"}]}"#;
        let parsed = parse_multi_manifest(text, &dir).unwrap();
        assert_eq!(parsed.planes.iter().map(|p| p.class_id).collect::<Vec<_>>(), vec![2, 5]);
        assert!(parsed.planes.iter().all(|p| p.mask.pixels().all(|v| (0.0..=1.0).contains(&(v.0[0] as f32 / 255.0)))));
        let _ = std::fs::remove_dir_all(dir);
        let _ = manifest;
    }

    #[test]
    fn single_class_sky_call_is_unchanged() {
        let Some(corpus) = crate::fit::calibration_corpus() else {
            crate::test_skipped(
                "sidecar sky identity test",
                "AUTOSHADE_FIT_CALIBRATION_DIR unset",
            );
            return;
        };
        let cfg = crate::config::Config::load();
        let mut opts = SegmentOpts::from_config(&cfg, "sky");
        opts.script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("python/segment.py");
        if !opts.script.is_file() {
            crate::test_skipped(
                "sidecar sky identity test",
                &format!("segmentation sidecar absent at {}", opts.script.display()),
            );
            return;
        }
        let dir = std::env::temp_dir().join(format!(
            "autoshade-multi-sky-live-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let input = corpus.join("neutral.jpg");
        let target_input = corpus.join("target.jpg");
        let single_path = dir.join("single.png");
        let single_target_path = dir.join("single-target.png");
        let manifest_path = dir.join("multi.json");
        let target_manifest_path = dir.join("multi-target.json");
        segment_file(&opts, &input, &single_path)
            .unwrap_or_else(|e| panic!("single-class sky sidecar must run: {e:#}"));
        let multi = segment_multiclass_file(&opts, &input, &manifest_path, 4)
            .unwrap_or_else(|e| panic!("multi-class sky sidecar must run: {e:#}"));
        let single = crate::render::open_mask_bounded(&single_path).unwrap().to_luma8();
        let sky = multi
            .planes
            .iter()
            .find(|plane| plane.label.trim().eq_ignore_ascii_case("sky"))
            .expect("multi-class manifest must contain the sky plane");
        assert_eq!(single.dimensions(), sky.mask.dimensions());
        let differences = single
            .as_raw()
            .iter()
            .zip(sky.mask.as_raw())
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            differences, 0,
            "multi-class sky plane changed {differences} single-class alpha bytes"
        );
        segment_file(&opts, &target_input, &single_target_path)
            .unwrap_or_else(|e| panic!("single-class target sky sidecar must run: {e:#}"));
        let target_multi = segment_multiclass_file(&opts, &target_input, &target_manifest_path, 4)
            .unwrap_or_else(|e| panic!("multi-class target sky sidecar must run: {e:#}"));
        let single_target = crate::render::open_mask_bounded(&single_target_path).unwrap().to_luma8();
        let target_sky = target_multi
            .planes
            .iter()
            .find(|plane| plane.label.trim().eq_ignore_ascii_case("sky"))
            .expect("target multi-class manifest must contain the sky plane");
        assert_eq!(single_target.dimensions(), target_sky.mask.dimensions());
        let target_differences = single_target
            .as_raw()
            .iter()
            .zip(target_sky.mask.as_raw())
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            target_differences, 0,
            "multi-class target sky plane changed {target_differences} single-class alpha bytes"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn malformed_multi_class_manifest_falls_back_as_one_layer() {
        let (dir, _) = manifest_fixture("bad");
        let bad = r#"{"version":1,"width":2,"height":2,"planes":[{"class_id":2,"label":"sky","mean_confidence":1.5,"share":0.5,"path":"class-2.png"}]}"#;
        assert!(parse_multi_manifest(bad, &dir).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn oversized_multi_manifest_is_refused() {
        let (dir, manifest) = manifest_fixture("oversized");
        let payload = format!("{{\"version\":1,\"padding\":\"{}\"}}", "x".repeat(MULTI_MANIFEST_MAX_BYTES as usize));
        std::fs::write(&manifest, payload).unwrap();
        let err = read_multi_manifest(&manifest).unwrap_err().to_string();
        assert!(err.contains("too large"), "unexpected refusal: {err}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn linked_plane_path_is_refused() {
        let (dir, _manifest) = manifest_fixture("linked");
        let target = dir.join("class-2.png");
        let link = dir.join("linked.png");
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&target, &link).is_ok();
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_file(&target, &link).is_ok();
        if !linked {
            crate::test_skipped(
                "linked_plane_path_is_refused",
                "platform cannot create symlink",
            );
            let _ = std::fs::remove_dir_all(dir);
            return;
        }
        let text = r#"{"version":1,"width":2,"height":2,"planes":[{"class_id":2,"label":"sky","mean_confidence":0.9,"share":0.5,"path":"linked.png"}]}"#;
        let err = parse_multi_manifest(text, &dir).unwrap_err().to_string();
        assert!(err.contains("regular file"), "unexpected refusal: {err}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn multi_sidecar_plane_files_are_removed() {
        let (dir, manifest) = manifest_fixture("cleanup");
        let ours = [
            "manifest.class-13.png",
            "manifest.class-13.png.4242.tmp.png",
            "manifest.json.4242.tmp.json",
        ]
        .map(|n| dir.join(n));
        for p in &ours {
            std::fs::copy(dir.join("class-2.png"), p).unwrap();
        }
        // A neighbour that is not this call's output must survive.
        let other = dir.join("other-manifest.class-2.png");
        std::fs::copy(dir.join("class-2.png"), &other).unwrap();
        cleanup_manifest_planes(&manifest);
        for p in &ours {
            assert!(!p.exists(), "sidecar output survived cleanup: {}", p.display());
        }
        assert!(other.exists(), "cleanup must stay within this call's outputs");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// SINGLE-FLIGHT: BiRefNet / OneFormer / SAM queue on the same
    /// process-wide model slot as every other model sidecar.
    /// MUTATION THIS KILLS: call `crate::run_sidecar_child` in `segment_file`
    /// without `crate::with_model_slot` around it.
    #[test]
    fn segment_file_waits_for_the_model_slot() {
        let dir = std::env::temp_dir().join(format!("autoshade-seg-test-slot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("segment.py");
        std::fs::write(&script, "# stand-in
").unwrap();
        let opts = SegmentOpts {
            python_bin: dir.join("no-such-python").to_string_lossy().into_owned(),
            script,
            target: "sky".into(),
            reference_point: None,
            prompt_points: None,
        };
        let input = dir.join("in.png");
        std::fs::write(&input, b"not-really-a-png").unwrap();
        let output = dir.join("mask.png");
        crate::assert_bridge_waits_for_model_slot(|| {
            assert!(segment_file(&opts, &input, &output).is_err());
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M-S1: the `crate::sidecar_wrote` call removed (or reverted to the old
    /// bare `exists()` guard) — the pre-claimed 0-byte mask file that
    /// `claim_raster`/`unique_out` create must NOT count as a written mask
    /// when the sidecar exits 0 without filling it.
    #[test]
    fn a_preclaimed_empty_mask_the_sidecar_never_fills_is_refused() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-seg-test-claimed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Exits 0, ignores every argument, writes nothing.
        #[cfg(windows)]
        let bin = {
            let p = dir.join("noop.bat");
            std::fs::write(&p, "@exit /b 0\r\n").unwrap();
            p
        };
        #[cfg(not(windows))]
        let bin = {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join("noop.sh");
            std::fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        let script = dir.join("segment.py");
        std::fs::write(&script, "# stand-in\n").unwrap();
        let opts = SegmentOpts {
            python_bin: bin.to_string_lossy().into_owned(),
            script,
            target: "sky".into(),
            reference_point: None,
            prompt_points: None,
        };
        let input = dir.join("in.png");
        std::fs::write(&input, b"not-really-a-png").unwrap();
        let output = dir.join("mask.png");
        std::fs::write(&output, b"").unwrap(); // the claim file

        let err = segment_file(&opts, &input, &output).unwrap_err().to_string();
        assert!(err.contains("is empty"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R29 C3/C4 — the sidecar's stdout is a CONTRACT and this is its parser.
    ///
    /// `--target subject` has two possible backends and until this batch the
    /// only thing that knew which one ran was a stderr line forwarded to a
    /// console the windowed GUI does not have. The two lines parsed here are
    /// written by `python/segment.py`'s `main`; changing either spelling
    /// without changing this test is the drift it exists to catch.
    ///
    /// MUTATION-LINED: taking the label from the LAST `]` instead of the first
    /// fails on the path case; dropping the `\r` from the split fails on the
    /// progress-bar case; treating an unknown deps word as `false` fails the
    /// last case and would silently re-derive every cached alpha.
    #[test]
    fn the_backend_label_survives_the_sidecar_line() {
        let primary = SegmentReport::parse(
            "segment.py: subject mask [BiRefNet e2bf8e4460fc] -> C:\\x\\mask.png\n\
             segment.py: subject backend deps [ok]\n",
        );
        assert_eq!(primary.backend, "BiRefNet e2bf8e4460fc");
        assert_eq!(primary.birefnet_deps, Some(true));
        assert!(!primary.is_fallback(), "the pinned model is not a fallback");

        let fell_back = SegmentReport::parse(
            "segment.py: subject mask [U^2-Net (FALLBACK - BiRefNet did not run)] -> m.png\n\
             segment.py: subject backend deps [missing]\n",
        );
        assert!(fell_back.is_fallback(), "the sidecar's own word for it must read as one here");
        assert_eq!(fell_back.birefnet_deps, Some(false));

        // A path containing a bracket must not eat the label — the label ends
        // at the FIRST `]`, and the path is right of the ` -> `.
        let bracketed = SegmentReport::parse(
            "segment.py: sky mask [OneFormer ADE20K Swin-L 4a5bac8e64f8] -> D:\\a[1]\\m.png\n",
        );
        assert_eq!(bracketed.backend, "OneFormer ADE20K Swin-L 4a5bac8e64f8");
        assert_eq!(bracketed.birefnet_deps, None, "sky has no fallback tier to report");

        // A progress bar rewrites ONE physical line with `\r`, so a
        // newline-only split can hand back a single enormous "line" with the
        // contract line buried inside it.
        let after_bar = SegmentReport::parse(
            "loading 10%\rloading 90%\rsegment.py: object mask [SAM 2.1 Hiera-Large 665f8e2ad61c] -> m.png\r",
        );
        assert_eq!(after_bar.backend, "SAM 2.1 Hiera-Large 665f8e2ad61c");

        // An older sidecar says nothing we understand: that is UNKNOWN, and
        // every consumer must treat unknown as "leave it alone".
        let silent = SegmentReport::parse("some library wrote this\n");
        assert!(silent.backend.is_empty());
        assert_eq!(silent.birefnet_deps, None);
        let odd = SegmentReport::parse("segment.py: subject backend deps [perhaps]\n");
        assert_eq!(odd.birefnet_deps, None, "a word this build does not know is not a verdict");
    }

    /// The label reaches the CALLER, not just the parser — the transport item 1
    /// of R29 C3/C4 needed. A stand-in sidecar prints the contract line and
    /// publishes a real PNG; `segment_file` must hand the bracketed text back.
    ///
    /// MUTATION-LINED: returning `Ok(SegmentReport::default())` instead of
    /// parsing `out.stdout`, or reverting the signature to `Result<()>`, fails
    /// here and in the GUI's `Msg::Segmented` arm.
    #[test]
    fn a_successful_run_hands_the_backend_label_back() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-seg-test-label-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // A REAL 1×1 grey PNG, because `segment_file` decodes before adopting.
        let png = dir.join("seed.png");
        image::GrayImage::from_pixel(1, 1, image::Luma([128u8])).save(&png).unwrap();
        // Windows-only: the batch stub below copies through `%~6`, and a
        // forward slash there is a switch, not a separator. The POSIX stub
        // uses `png` directly, so binding this unconditionally left an
        // unused local on every non-Windows build.
        #[cfg(windows)]
        let png_arg = png.to_string_lossy().replace('/', "\\");

        // Copies the seed PNG over the --output argument, prints the two
        // contract lines, exits 0. Argument 6 is `--output`'s value: the
        // command line is `-E <script> --input <in> --output <out> --target <t>`.
        #[cfg(windows)]
        let bin = {
            let p = dir.join("label.bat");
            std::fs::write(
                &p,
                format!(
                    "@copy /y \"{png_arg}\" \"%~6\" >nul\r\n\
                     @echo segment.py: subject mask [U^^2-Net (FALLBACK - BiRefNet did not run)] -^> %~6\r\n\
                     @echo segment.py: subject backend deps [missing]\r\n\
                     @exit /b 0\r\n"
                ),
            )
            .unwrap();
            p
        };
        #[cfg(not(windows))]
        let bin = {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join("label.sh");
            std::fs::write(
                &p,
                format!(
                    "#!/bin/sh\ncp '{}' \"$6\"\n\
                     echo 'segment.py: subject mask [U^2-Net (FALLBACK - BiRefNet did not run)] -> '\"$6\"\n\
                     echo 'segment.py: subject backend deps [missing]'\nexit 0\n",
                    png.display()
                ),
            )
            .unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        let script = dir.join("segment.py");
        std::fs::write(&script, "# stand-in\n").unwrap();
        let opts = SegmentOpts {
            python_bin: bin.to_string_lossy().into_owned(),
            script,
            target: "subject".into(),
            reference_point: None,
            prompt_points: None,
        };
        let input = dir.join("in.png");
        std::fs::write(&input, b"src bytes").unwrap();
        let output = dir.join("mask.png");

        let report = segment_file(&opts, &input, &output).expect("the stand-in run succeeds");
        assert_eq!(report.backend, "U^2-Net (FALLBACK - BiRefNet did not run)");
        assert!(report.is_fallback(), "the GUI keys its warning on exactly this");
        assert_eq!(report.birefnet_deps, Some(false));

        // And the marker the cache writes from it round-trips.
        BackendMarker::write(&output, &report);
        let back = BackendMarker::read(&output).expect("the marker is readable");
        assert_eq!(back.backend, report.backend);
        assert_eq!(back.birefnet_deps, Some(false));
        assert_eq!(
            backend_marker_path(&output).file_name().unwrap(),
            std::ffi::OsStr::new("mask.backend"),
            "the marker sits beside the alpha, sharing its stem"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The marker's own gate: a file that is not one of ours is not read as
    /// provenance. The develop dir is not always written by this app (R28 2a),
    /// and "no marker" and "a marker saying nothing" must both mean UNKNOWN.
    #[test]
    fn a_foreign_file_at_the_marker_name_is_not_read_as_provenance() {
        assert!(BackendMarker::parse("backend=BiRefNet\nbirefnet-deps=ok\n").is_none(),
            "without the header line this is not a marker");
        assert!(BackendMarker::parse("").is_none());
        let m = BackendMarker::parse(&format!("{BACKEND_MARKER_HEADER}\n")).expect("header alone parses");
        assert!(m.backend.is_empty());
        assert_eq!(m.birefnet_deps, None);
        let m = BackendMarker::parse(&format!(
            "{BACKEND_MARKER_HEADER}\nbackend=BiRefNet e2bf8e4460fc\nbirefnet-deps=ok\n"
        ))
        .expect("a real marker parses");
        assert_eq!(m.backend, "BiRefNet e2bf8e4460fc");
        assert_eq!(m.birefnet_deps, Some(true));
    }

    /// R29 C3/C4 item 2 — the whole decision table for re-deriving a cached
    /// alpha, and the two properties that matter are the ones that are easy to
    /// get wrong: it FIRES on the machine that gained the dependency, and it
    /// TERMINATES on the machine that has the dependency and still falls back.
    ///
    /// MUTATION-LINED: dropping the `birefnet_deps == Some(false)` term (i.e.
    /// renewing on "is it a fallback" alone) turns row 3 true, which is an
    /// infinite re-run loop — a model run per develop, forever, on a machine
    /// where it can never improve. Treating `None` as `true` turns rows 4 and 5
    /// true and re-derives every alpha on a machine that cannot answer.
    #[test]
    fn a_fallback_alpha_is_renewed_only_when_this_machine_gained_the_backend() {
        let marker_is_stale = |m: &BackendMarker, deps_now| renewal_verdict(Some(m), deps_now);
        let mk = |backend: &str, deps: Option<bool>| BackendMarker {
            backend: backend.to_string(),
            birefnet_deps: deps,
        };
        let fallback = "U^2-Net (FALLBACK - BiRefNet did not run)";
        let primary = "BiRefNet e2bf8e4460fc";

        // 1. Fell back for want of the dependency, and the dependency landed.
        assert!(marker_is_stale(&mk(fallback, Some(false)), Some(true)));
        // 2. Same alpha, machine still cannot run it — nothing to gain.
        assert!(!marker_is_stale(&mk(fallback, Some(false)), Some(false)));
        // 3. THE TERMINATION CASE: the deps were there and it fell back anyway
        //    (a digest mismatch, a card that will not hold the weights). The
        //    re-run rewrote the marker with today's verdict, so the next
        //    develop must NOT try again.
        assert!(!marker_is_stale(&mk(fallback, Some(true)), Some(true)));
        // 4. The probe could not run at all: unknown is not "yes".
        assert!(!marker_is_stale(&mk(fallback, Some(false)), None));
        // 5. An older marker with no verdict recorded is likewise not "yes".
        assert!(!marker_is_stale(&mk(fallback, None), Some(true)));
        // 6. The pinned model's own alphas are never thrown away.
        assert!(!marker_is_stale(&mk(primary, Some(true)), Some(true)));
        assert!(!marker_is_stale(&mk(primary, Some(false)), Some(true)));
        // 7. NO MARKER: an alpha cached under today's generation before
        //    provenance existed. Renewed once where a replacement can be
        //    produced — and only there, because the renewal deletes the cached
        //    alpha before re-running.
        assert!(renewal_verdict(None, Some(true)), "an unmarked alpha is gen-1 and re-derives");
        assert!(!renewal_verdict(None, Some(false)), "this machine cannot replace it");
        assert!(!renewal_verdict(None, None), "an unanswerable probe is not a yes");
    }

    /// An unmarked alpha is renewed — but NOT on a machine that cannot produce
    /// a replacement, which is this arm.
    ///
    /// The renewal path deletes the cached alpha before it re-runs, so a
    /// machine with no interpreter and no script would trade the
    /// photographer's mask for an `unresolved`. `birefnet_deps_available`
    /// answers `None` here (the script does not exist, so no probe is spawned)
    /// and the cache stands.
    ///
    /// MUTATION: make the `None` marker arm of `renewal_verdict` return `true`
    /// unconditionally and this fails.
    #[test]
    fn an_unmarked_cached_alpha_is_kept_when_this_machine_cannot_replace_it() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-seg-test-unmarked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let alpha = dir.join("ai-mask-0123456789abcdef.png");
        std::fs::write(&alpha, b"pretend png").unwrap();
        let opts = SegmentOpts {
            // A python_bin that cannot exist, so a probe that DID run would be
            // visible as a hang or a panic rather than passing by accident.
            python_bin: "autoshade-no-such-interpreter".into(),
            script: dir.join("does-not-exist.py"),
            target: "subject".into(),
            reference_point: None,
            prompt_points: None,
        };
        assert!(
            !should_renew_cached_alpha(&alpha, &opts),
            "no way to re-derive ⇒ the cached mask stands"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// L08-8: exit 0 + changed bytes is still not a mask — a sidecar that
    /// writes garbage is refused, and the garbage does not persist.
    #[test]
    fn a_garbage_mask_from_the_sidecar_is_refused() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-seg-test-garbage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Writes non-PNG bytes to the --output argument (%6 / $6) and exits 0.
        #[cfg(windows)]
        let bin = {
            let p = dir.join("garbage.bat");
            std::fs::write(&p, "@echo this is not a png> \"%~6\"\r\n@exit /b 0\r\n").unwrap();
            p
        };
        #[cfg(not(windows))]
        let bin = {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join("garbage.sh");
            std::fs::write(&p, "#!/bin/sh\necho not a png > \"$6\"\nexit 0\n").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        let script = dir.join("segment.py");
        std::fs::write(&script, "# stand-in\n").unwrap();
        let opts = SegmentOpts {
            python_bin: bin.to_string_lossy().into_owned(),
            script,
            target: "sky".into(),
            reference_point: None,
            prompt_points: None,
        };
        let input = dir.join("in.png");
        std::fs::write(&input, b"src bytes").unwrap();
        let output = dir.join("mask.png");
        std::fs::write(&output, b"").unwrap(); // the claim file

        let err = segment_file(&opts, &input, &output).unwrap_err().to_string();
        assert!(err.contains("undecodable mask"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn ai_geometry(subtype: u32, ref_x: f32, ref_y: f32) -> crate::recipe::MaskGeometry {
        crate::recipe::MaskGeometry::AiMask {
            name: "Sky 1".into(),
            subtype,
            ref_x,
            ref_y,
            blend_mode: 0,
            value: 1.0,
            inverted: false,
            mask_version: 1,
            provenance: Vec::new(),
            gesture: Vec::new(),
            raster: None,
        }
    }

    fn ai_recipe(g: crate::recipe::MaskGeometry) -> crate::recipe::EditRecipe {
        crate::recipe::EditRecipe {
            masks: vec![crate::recipe::LocalAdjustment {
                name: "Mask 1".into(),
                mask: g,
                exposure_ev: 0.5,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn gesture(dabs: &str) -> Vec<crate::recipe::BrushStroke> {
        vec![crate::recipe::BrushStroke { dabs: dabs.into(), ..Default::default() }]
    }

    #[test]
    fn subtype_zero_prompt_is_reference_then_every_ordered_dab_only() {
        let strokes = vec![
            crate::recipe::BrushStroke {
                value: 0.2,
                radius: 0.9,
                flow: 0.3,
                center_weight: 0.4,
                dabs: "r 0.8\nd 0.1 0.2\nf 0.6\nh 0.4\nd 0.3 0.4".into(),
                ..Default::default()
            },
            crate::recipe::BrushStroke {
                dabs: "d 0.3 0.4\nd 0.9 0.8".into(),
                ..Default::default()
            },
        ];
        let got = gesture_prompt_points(0, 0.123_456_78, 0.765_432_1, &strokes)
            .unwrap()
            .unwrap();
        assert_eq!(
            got,
            vec![[0.123457, 0.765432], [0.1, 0.2], [0.3, 0.4], [0.3, 0.4], [0.9, 0.8]],
            "ReferencePoint first; stroke/token order and duplicates survive; r/f/h do not"
        );
    }

    #[test]
    fn subtype_and_empty_dab_gates_preserve_every_legacy_prompt_path() {
        let hostile = gesture("d NaN 0.5");
        assert!(
            gesture_prompt_points(1, 0.2, 0.3, &hostile).unwrap().is_none(),
            "Subject gestures have measured zero effect and are not even interpreted"
        );
        assert!(
            gesture_prompt_points(2, 0.2, 0.3, &hostile).unwrap().is_none(),
            "Sky gesture semantics are unestablished"
        );
        assert!(
            gesture_prompt_points(0, 0.2, 0.3, &gesture("r NaN\nf 0.2\nh 0.8"))
                .unwrap()
                .is_none(),
            "state-only content must not engage the prompt-file transport"
        );

        let opts = SegmentOpts {
            python_bin: "python".into(),
            script: PathBuf::from("python/segment.py"),
            target: "object".into(),
            reference_point: Some("0.200000 0.300000".into()),
            prompt_points: None,
        };
        let mut cmd = Command::new("python");
        append_segment_args(&mut cmd, &opts, Path::new("in.png"), Path::new("out.png"), None);
        let argv: Vec<String> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        // The legacy argv, and then whatever the CONFIGURATION appends —
        // `append_segment_args` ends with `Config::load().weights_args()`, so a
        // machine with a weights directory set produces two more arguments and a
        // machine without produces none. Naming the two halves separately is what
        // makes this assertion mean the same thing on both; a flat list meant
        // "the legacy argv" on one machine and "the battery is red" on the other.
        let mut expected: Vec<String> = [
            "-E",
            "python/segment.py",
            "--input",
            "in.png",
            "--output",
            "out.png",
            "--target",
            "object",
            "--reference-point",
            "0.200000 0.300000",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        let weights: Vec<String> = crate::config::Config::load()
            .weights_args()
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        expected.extend(weights.iter().cloned());
        assert_eq!(
            argv, expected,
            "a gesture-free subtype-0 invocation keeps the exact legacy argv, plus \
             only the weights arguments the configuration contributes ({weights:?})"
        );
    }

    #[test]
    fn malformed_or_excessive_gesture_points_are_named_and_leave_the_mask_inert() {
        for dabs in ["d NaN 0.5".to_string(), "d 0.5".to_string(), "q 0.5".to_string()] {
            let err = gesture_prompt_points(0, 0.2, 0.3, &gesture(&dabs)).unwrap_err();
            assert!(format!("{err:#}").contains(GESTURE_PROMPT_REFUSAL), "{err:#}");
        }
        let over = std::iter::repeat_n("d 0 0", MAX_GESTURE_PROMPT_POINTS)
            .collect::<Vec<_>>()
            .join("\n");
        let err = gesture_prompt_points(0, 0.2, 0.3, &gesture(&over)).unwrap_err();
        let why = format!("{err:#}");
        assert!(why.contains(GESTURE_PROMPT_REFUSAL), "{why}");
        assert!(why.contains("2049 points"), "the ReferencePoint counts toward the bound: {why}");
        let at_bound = std::iter::repeat_n("d 0 0", MAX_GESTURE_PROMPT_POINTS - 1)
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            gesture_prompt_points(0, 0.2, 0.3, &gesture(&at_bound))
                .unwrap()
                .unwrap()
                .len(),
            MAX_GESTURE_PROMPT_POINTS
        );

        for prompt_points in [vec![[0.2, 0.3]], vec![[0.2, 0.3], [f32::INFINITY, 0.4]]] {
            let opts = SegmentOpts {
                python_bin: "python".into(),
                script: "python/segment.py".into(),
                target: "object".into(),
                reference_point: Some("0.200000 0.300000".into()),
                prompt_points: Some(prompt_points),
            };
            let err = stage_prompt_file(&opts, Path::new("input.png")).unwrap_err();
            assert!(format!("{err:#}").contains(GESTURE_PROMPT_REFUSAL), "{err:#}");
        }

        let mut geometry = ai_geometry(0, 0.2, 0.3);
        let crate::recipe::MaskGeometry::AiMask { gesture, .. } = &mut geometry else {
            unreachable!()
        };
        *gesture = super::tests::gesture("d inf 0.5");
        let mut recipe = ai_recipe(geometry);
        let got = resolve_ai_masks(
            &Config::load(),
            Path::new("D:/rolls/2024/DSC0001.ARW"),
            Path::new("D:/rolls/2024/DSC0001.ARW"),
            &mut recipe,
        );
        assert_eq!(got.resolved, 0);
        assert_eq!(got.unresolved.len(), 1);
        assert!(got.unresolved[0].1.contains(GESTURE_PROMPT_REFUSAL), "{got:?}");
        let crate::recipe::MaskGeometry::AiMask { raster, .. } = &recipe.masks[0].mask else {
            unreachable!()
        };
        assert!(raster.is_none(), "a refused prompt must leave the adjustment inert");
    }

    #[test]
    fn quarter_turn_moves_reference_and_dabs_together_without_lens_unwarp() {
        let mut geometry = ai_geometry(0, 0.2, 0.3);
        let crate::recipe::MaskGeometry::AiMask { gesture, .. } = &mut geometry else {
            unreachable!()
        };
        *gesture = super::tests::gesture("r 0.2\nd 0.25 0.8");
        let profile = crate::recipe::LensProfile {
            mask_warp: vec![1.2; crate::recipe::MASK_WARP_KNOTS],
            mask_warp_src: crate::recipe::MaskWarpSource::Lcp,
            ..Default::default()
        };
        let mut recipe = ai_recipe(geometry);
        recipe.lens_profile = profile.clone();
        assert!(crate::render::orient_recipe_coords(
            &mut recipe,
            rawler::Orientation::Rotate90,
            crate::render::CoordFrame::new(600.0, 400.0),
        ));
        let crate::recipe::MaskGeometry::AiMask { subtype, ref_x, ref_y, gesture, .. } =
            &recipe.masks[0].mask
        else {
            unreachable!()
        };
        let points = gesture_prompt_points(*subtype, *ref_x, *ref_y, gesture)
            .unwrap()
            .unwrap();
        assert_eq!(points, [[0.7, 0.2], [0.2, 0.25]]);
        let unwarped = crate::render::lr_mask_unwarp_norm(0.2, 0.25, (400.0, 600.0), &profile);
        assert_ne!(unwarped, (points[1][0], points[1][1]), "premise: this profile would move it");
        assert_eq!(
            points[1],
            [0.2, 0.25],
            "the prompt stays in the turned pre-lens recipe frame"
        );
    }

    #[test]
    fn scoped_gesture_cache_identity_tracks_only_exact_sent_points_and_gp_version() {
        let raw = Path::new("D:/rolls/2024/DSC0001.ARW");
        let a = [[0.5, 0.5], [0.1, 0.2], [0.3, 0.4]];
        let reordered = [[0.5, 0.5], [0.3, 0.4], [0.1, 0.2]];
        let duplicated = [[0.5, 0.5], [0.1, 0.2], [0.1, 0.2], [0.3, 0.4]];
        let moved = [[0.5, 0.5], [0.1, 0.21], [0.3, 0.4]];
        let key = ai_cache_key_with_prompt(raw, 0, 0.5, 0.5, 0, Some(&a));
        for points in [&reordered[..], &duplicated[..], &moved[..]] {
            assert_ne!(key, ai_cache_key_with_prompt(raw, 0, 0.5, 0.5, 0, Some(points)));
        }
        let old_version =
            ai_cache_key_gen_scoped(raw, 0, 0.5, 0.5, 0, 2, Some((&a, "gp0")));
        assert_ne!(key, old_version, "the gp mapping version participates in identity");
        let component = gesture_prompt_cache_component(&a, GESTURE_PROMPT_MAPPING_VERSION);
        assert!(component.starts_with("|gp1:"), "{component}");
        assert_eq!(component.len(), "|gp1:".len() + 16, "FNV-1a is fixed-width lowercase hex");
        assert!(component[5..].chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));

        let base = gesture("r 0.8\nf 0.7\nh 0.6\nd 0.1 0.2\nd 0.3 0.4");
        let mut ignored_edits = base.clone();
        ignored_edits[0].value = 0.1;
        ignored_edits[0].radius = 0.2;
        ignored_edits[0].flow = 0.3;
        ignored_edits[0].center_weight = 0.4;
        ignored_edits[0].dabs = "r 0.1\nf 0.2\nh 0.3\nd 0.1 0.2\nd 0.3 0.4".into();
        let p1 = gesture_prompt_points(0, 0.5, 0.5, &base).unwrap().unwrap();
        let p2 = gesture_prompt_points(0, 0.5, 0.5, &ignored_edits).unwrap().unwrap();
        assert_eq!(p1, p2, "ignored brush state cannot change the sent values");
        assert_eq!(
            ai_cache_key_with_prompt(raw, 0, 0.5, 0.5, 0, Some(&p1)),
            ai_cache_key_with_prompt(raw, 0, 0.5, 0.5, 0, Some(&p2))
        );
    }

    #[test]
    fn unaffected_ai_cache_keys_remain_exact_generation_two_bytes() {
        let raw = Path::new("D:/rolls/2024/DSC0001.ARW");
        let legacy = ai_cache_key(raw, 0, 0.5, 0.5, 0);
        assert_eq!(ai_cache_key_with_prompt(raw, 0, 0.5, 0.5, 0, None), legacy);
        assert_eq!(
            ai_cache_key_from_photo_key("photo-key", 0, 0.5, 0.5, 0, 2, None),
            "ai-mask-a253729c2afcc1cf",
            "the no-gesture identity bytes are pinned independently of path spelling"
        );
        assert_eq!(AI_BACKEND_GENERATION, 2);
        for subtype in 0..=2 {
            assert_eq!(
                ai_cache_key_with_prompt(raw, subtype, 0.5, 0.5, 0, None),
                ai_cache_key(raw, subtype, 0.5, 0.5, 0),
                "subtype {subtype} without sent gesture points stays generation-2 exact"
            );
        }
    }

    fn prompt_observer(
        dir: &Path,
        seed: Option<&Path>,
    ) -> (PathBuf, PathBuf, PathBuf) {
        let observed = dir.join("observed-prompt.json");
        let path_record = dir.join("prompt-path.txt");
        #[cfg(windows)]
        let runner = {
            let runner = dir.join("prompt-observer.bat");
            let observed = observed.to_string_lossy().replace('/', "\\");
            let path_record = path_record.to_string_lossy().replace('/', "\\");
            let mut body = "@set \"out=%~6\"\r\n".to_string();
            for _ in 0..10 {
                body.push_str("@shift\r\n");
            }
            body.push_str(&format!(
                "@>\"{path_record}\" echo %~2\r\n@copy /y \"%~2\" \"{observed}\" >nul\r\n"
            ));
            if let Some(seed) = seed {
                let seed = seed.to_string_lossy().replace('/', "\\");
                body.push_str(&format!(
                    "@copy /y \"{seed}\" \"%out%\" >nul\r\n\
                     @echo segment.py: object mask [stand-in] -^> %out%\r\n@exit /b 0\r\n"
                ));
            } else {
                body.push_str("@echo segment.py: gesture stand-in refused 1>&2\r\n@exit /b 7\r\n");
            }
            std::fs::write(&runner, body).unwrap();
            runner
        };
        #[cfg(not(windows))]
        let runner = {
            use std::os::unix::fs::PermissionsExt;
            let runner = dir.join("prompt-observer.sh");
            let finish = if let Some(seed) = seed {
                format!(
                    "cp '{}' \"$6\"\necho 'segment.py: object mask [stand-in] -> ' \"$6\"\nexit 0\n",
                    seed.display()
                )
            } else {
                "echo 'segment.py: gesture stand-in refused' >&2\nexit 7\n".into()
            };
            std::fs::write(
                &runner,
                format!(
                    "#!/bin/sh\nprintf '%s' \"${{12}}\" > '{}'\ncp \"${{12}}\" '{}'\n{finish}",
                    path_record.display(),
                    observed.display()
                ),
            )
            .unwrap();
            std::fs::set_permissions(&runner, std::fs::Permissions::from_mode(0o755)).unwrap();
            runner
        };
        (runner, observed, path_record)
    }

    fn observed_prompt_path(path_record: &Path) -> PathBuf {
        PathBuf::from(std::fs::read_to_string(path_record).unwrap().trim())
    }

    #[test]
    fn prompt_file_payload_is_structured_and_cleaned_after_success() {
        let dir = std::env::temp_dir().join(format!(
            "autoshade-seg-test-prompt-success-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let seed = dir.join("seed.png");
        image::GrayImage::from_pixel(2, 2, image::Luma([128u8])).save(&seed).unwrap();
        let (runner, observed, path_record) = prompt_observer(&dir, Some(&seed));
        let script = dir.join("segment.py");
        std::fs::write(&script, "# stand-in\n").unwrap();
        let points = vec![[0.5, 0.5], [0.1, 0.2], [0.1, 0.2], [0.9, 0.8]];
        let opts = SegmentOpts {
            python_bin: runner.to_string_lossy().into_owned(),
            script,
            target: "object".into(),
            reference_point: Some("0.500000 0.500000".into()),
            prompt_points: Some(points.clone()),
        };
        let input = dir.join("input with spaces.png");
        std::fs::write(&input, b"stand-in input").unwrap();
        let output = dir.join("mask.png");
        segment_file(&opts, &input, &output).expect("the prompt-aware stand-in succeeds");

        let payload: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&observed).unwrap()).unwrap();
        assert_eq!(payload["version"], GESTURE_PROMPT_MAPPING_VERSION);
        assert_eq!(
            payload["points"],
            serde_json::json!([[0.5, 0.5], [0.1, 0.2], [0.1, 0.2], [0.9, 0.8]])
        );
        let staged = observed_prompt_path(&path_record);
        assert!(!staged.exists(), "success leaked staged prompt {}", staged.display());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prompt_file_is_cleaned_and_sidecar_reason_disclosed_after_failure() {
        let dir = std::env::temp_dir().join(format!(
            "autoshade-seg-test-prompt-failure-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (runner, observed, path_record) = prompt_observer(&dir, None);
        let script = dir.join("segment.py");
        std::fs::write(&script, "# stand-in\n").unwrap();
        let opts = SegmentOpts {
            python_bin: runner.to_string_lossy().into_owned(),
            script,
            target: "object".into(),
            reference_point: Some("0.500000 0.500000".into()),
            prompt_points: Some(vec![[0.5, 0.5], [0.2, 0.3]]),
        };
        let input = dir.join("in.png");
        std::fs::write(&input, b"stand-in input").unwrap();
        let output = dir.join("mask.png");
        let err = segment_file(&opts, &input, &output).unwrap_err();
        let why = format!("{err:#}");
        assert!(why.contains("gesture stand-in refused"), "{why}");
        assert!(observed.exists(), "the stand-in must have received and copied the payload");
        let staged = observed_prompt_path(&path_record);
        assert!(!staged.exists(), "failure leaked staged prompt {}", staged.display());
        assert!(!output.exists(), "a failed sidecar cannot leave a cache candidate");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The cache key is exactly the things that decide the PIXELS: the photo,
    /// the subtype (which backend runs), the click (where it is prompted), the
    /// FRAME it is segmented in and the backend generation. Nothing else — the
    /// mask NAME is a localised label the photographer may rename without
    /// changing one pixel.
    ///
    /// MUTATION-LINED. Verified red by dropping `ref_x`/`ref_y` from
    /// `ai_cache_key`'s identity string (transcript in the batch report): two
    /// masks clicked on opposite sides of the same photo then share one cached
    /// alpha, so the second one silently renders the first one's selection.
    #[test]
    fn the_ai_cache_key_covers_the_photo_the_subtype_and_the_click() {
        let a = Path::new("D:/rolls/2024/DSC0001.ARW");
        let b = Path::new("D:/rolls/2024/DSC0002.ARW");
        let base = ai_cache_key(a, 2, 0.5, 0.5, 0);
        assert_eq!(base, ai_cache_key(a, 2, 0.5, 0.5, 0), "the key is stable across calls");
        assert_ne!(base, ai_cache_key(b, 2, 0.5, 0.5, 0), "a different photo, a different alpha");
        assert_ne!(base, ai_cache_key(a, 0, 0.5, 0.5, 0), "a different backend, a different alpha");
        assert_ne!(base, ai_cache_key(a, 2, 0.9, 0.5, 0), "a moved click, a different alpha");
        assert_ne!(base, ai_cache_key(a, 2, 0.5, 0.9, 0), "…in either axis");
        // A plain file name, safe to hand `store::raster_target`.
        assert!(
            base.starts_with("ai-mask-")
                && base[8..].chars().all(|c| c.is_ascii_hexdigit())
                && base.len() == 8 + 16,
            "the key must be a bare, filesystem-safe stem: {base}"
        );
    }

    /// R28 Batch-3 (adjudication F1-A) — THE fixed-point pin.
    ///
    /// A rotate turns the reference point with the frame, so for almost every
    /// click the key moves on its own and the missing frame term stayed
    /// invisible. `(0.5, 0.5)` is the one point all three quarter turns leave
    /// exactly where it is (`render::orient_point`), so a subject clicked at
    /// the frame centre — the default a point-prompted `Mask/Image` lands on —
    /// kept its key across a rotate and the cache served an alpha segmented in
    /// the OLD frame, sideways, reported as an ordinary cache hit.
    ///
    /// MUTATION THIS CATCHES: drop the `t{quarter_turns}` field from
    /// `ai_cache_key`'s identity string and the four keys below collapse into
    /// one.
    #[test]
    fn the_ai_cache_key_separates_the_frames_even_at_the_rotation_fixed_point() {
        let a = Path::new("D:/rolls/2024/DSC0001.ARW");
        // The fixed point of every quarter turn — verified against the
        // coordinate map rather than asserted from memory.
        for t in 1u8..4 {
            let o = crate::render::quarter_turn_orientation(t);
            assert_eq!(crate::render::orient_point(o, 0.5, 0.5), (0.5, 0.5), "{o:?}");
        }
        let keys: Vec<String> = (0u8..4).map(|t| ai_cache_key(a, 2, 0.5, 0.5, t)).collect();
        for i in 0..keys.len() {
            for j in (i + 1)..keys.len() {
                assert_ne!(
                    keys[i], keys[j],
                    "{i} and {j} quarter turns segment different pixels and must not share an alpha"
                );
            }
        }
        // …and the fold matches the render's own `% 4`, so a hand-edited
        // `quarter_turns: 5` cannot mint a second cache entry for one frame.
        assert_eq!(keys[1], ai_cache_key(a, 2, 0.5, 0.5, 5));
    }

    /// R29 B4 — the backend generation is IN the key, and it is 2.
    ///
    /// Two assertions and they catch different mutations. The first pins the
    /// VALUE: the user's ruling five (2026-08-21) swapped the subject backend
    /// from U²-Net to `ZhengPeng7/BiRefNet`, which is exactly the "model re-pin"
    /// [`AI_BACKEND_GENERATION`]'s own doc comment says obliges a bump — and a
    /// swap that shipped without one would serve every v0.34 subject alpha
    /// forever, from a model this build no longer runs, while every surface
    /// reported an ordinary cache hit. The second pins the TERM: drop
    /// `{generation}` from the identity string and the two keys below collapse.
    ///
    /// MUTATIONS THIS CATCHES: `AI_BACKEND_GENERATION = 1` (the swap without
    /// the bump), and `ai_cache_key_gen` ignoring its `generation` argument.
    #[test]
    fn the_backend_generation_is_in_the_key_and_the_birefnet_swap_bumped_it() {
        assert_eq!(
            AI_BACKEND_GENERATION, 2,
            "R29 B4 re-pinned the subject model (BiRefNet), so the generation must be 2"
        );
        let a = Path::new("D:/rolls/2024/DSC0001.ARW");
        let g1 = ai_cache_key_gen(a, 1, 0.5, 0.5, 0, 1);
        let g2 = ai_cache_key_gen(a, 1, 0.5, 0.5, 0, 2);
        assert_ne!(g1, g2, "a re-pinned segmenter must not be served yesterday's alpha");
        // …and the production key IS the generation-2 key, not some third thing.
        assert_eq!(g2, ai_cache_key(a, 1, 0.5, 0.5, 0));
    }

    /// R28 Batch-3 (adjudication F1-D) — two staged frames never share a name.
    ///
    /// LATENT, not live: today's only callers (`apply`, `auto`) run one photo
    /// at a time. The pin is here because the collision is invisible until a
    /// pool calls this, and then it presents as one photo's mask computed on
    /// another photo's pixels.
    ///
    /// MUTATION THIS CATCHES: drop the sequence from `staging_path` and the two
    /// paths below become the same file.
    #[test]
    fn two_staged_source_frames_never_share_a_name() {
        let p = Path::new("D:/rolls/2024/DSC0001.ARW");
        let (a, b) = (staging_path(p), staging_path(p));
        assert_ne!(a, b, "same process, same stem — the names must still differ");
        // Both still name THIS process and THIS photo: the sequence is an
        // addition to the identity, not a replacement for it.
        for path in [&a, &b] {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(name.starts_with(&format!("autoshade-ai-src-{}-", std::process::id())), "{name}");
            assert!(name.ends_with("-DSC0001.png"), "{name}");
        }
    }

    /// A sidecar that cannot run leaves the mask CARRIED and names the reason.
    /// Never a silent zero mask, never a crash, never a failed develop — the
    /// three failure modes this arm is not allowed to have.
    ///
    /// MUTATION-LINED. Verified red by making `resolve_ai_masks` set
    /// `*raster = Some(target)` regardless of the sidecar's verdict
    /// (transcript in the batch report): the mask then points at a 0-byte
    /// claim file and renders as nothing while the report claims a success.
    #[test]
    fn a_failed_segmentation_leaves_the_ai_mask_carried_and_says_why() {
        let mut cfg = Config::load();
        // A script path that does not exist is the FIRST gate — no python is
        // launched, so this test never depends on the machine's interpreter.
        cfg.segment_script = "no-such-segment-script-for-this-test.py".into();
        let mut r = ai_recipe(ai_geometry(2, 0.5, 0.5));
        let raw = Path::new("D:/rolls/2024/DSC0001.ARW");
        let got = resolve_ai_masks(&cfg, raw, raw, &mut r);
        assert_eq!(got.resolved, 0);
        assert_eq!(got.unresolved.len(), 1, "{got:?}");
        assert_eq!(got.unresolved[0].0, "Mask 1", "the sentence names WHICH mask");
        assert!(
            got.unresolved[0].1.contains("no-such-segment-script-for-this-test.py"),
            "and WHY: {got:?}"
        );
        // The geometry is untouched — carried, exactly as it was imported.
        let crate::recipe::MaskGeometry::AiMask { raster, subtype, .. } = &r.masks[0].mask else {
            panic!("the geometry must survive the failure");
        };
        assert!(raster.is_none(), "no alpha, and no pretence of one");
        assert_eq!(*subtype, 2);
        let line = got.describe().unwrap();
        assert!(line.contains("carried but NOT rendered"), "{line}");
    }

    /// Both layers' AI masks of a two-layer develop get their alpha, in either
    /// spelling: each from the photo's cache when it is there (a subtype with no
    /// backend, so nothing asks the machine for one), and each named with the
    /// reason when it cannot be made.
    ///
    /// MUTATION: walk `recipe.masks` alone in `resolve_ai_masks` (the nested
    /// layer's mask keeps no alpha and draws nothing, and nothing says so).
    #[test]
    fn both_layers_ai_masks_get_their_alpha_or_a_reason() {
        let mut cfg = Config::load();
        cfg.segment_script = "no-such-segment-script-for-this-test.py".into();
        let dir = crate::test_dir("segment-two-layers");
        let raw = dir.join("shot.arw");
        let two = |subtype: u32| {
            let mut r = ai_recipe(ai_geometry(subtype, 0.25, 0.5));
            r.push_down();
            r.masks = ai_recipe(ai_geometry(subtype, 0.75, 0.5)).masks;
            r.masks[0].name = "Mask 2".into();
            let mut rotated = r.clone();
            rotated.rotate_layers();
            [("Manual focus", r), ("Base focus", rotated)]
        };
        for (form, mut r) in two(2) {
            let got = resolve_ai_masks(&cfg, &raw, &raw, &mut r);
            let names: Vec<&str> = got.unresolved.iter().map(|(n, _)| n.as_str()).collect();
            assert_eq!(names, ["Mask 1", "Mask 2"], "{form}: both masks are asked for, the base layer's first");
        }
        const NO_BACKEND: u32 = 9;
        let alphas = [0.25, 0.75].map(|x| {
            let key = frame_scoped_key(ai_cache_key_with_prompt(&raw, NO_BACKEND, x, 0.5, 0, None), &raw);
            let at = crate::store::raster_target(&raw, &key);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            image::GrayImage::from_pixel(4, 4, image::Luma([200])).save(&at).unwrap();
            at.to_string_lossy().into_owned()
        });
        for (form, mut r) in two(NO_BACKEND) {
            let got = resolve_ai_masks(&cfg, &raw, &raw, &mut r);
            assert_eq!((got.resolved, got.cached, got.unresolved.len()), (2, 2, 0), "{form}: {got:?}");
            let named: Vec<&str> =
                r.all_masks().filter_map(|m| crate::render::geometry_raster_path(&m.mask)).collect();
            assert_eq!(named, alphas, "{form}: each mask has its own alpha");
        }
        let _ = std::fs::remove_dir_all(crate::store::develop_dir(&raw));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A recipe with no AI mask must not pay a RAW decode — the resolve pass is
    /// lazy in the strong sense, not just cached.
    #[test]
    fn a_recipe_without_an_ai_mask_does_no_work_at_all() {
        let cfg = Config::load();
        let mut r = crate::recipe::EditRecipe {
            masks: vec![crate::recipe::LocalAdjustment {
                mask: crate::recipe::MaskGeometry::Linear {
                    zero_x: 0.5,
                    zero_y: 0.8,
                    full_x: 0.5,
                    full_y: 0.2,
                },
                exposure_ev: 0.5,
                ..Default::default()
            }],
            ..Default::default()
        };
        // The path does not exist: if anything tried to decode it, this would
        // print a warning and still answer "nothing to do".
        let nope = Path::new("D:/nope/nothing-here.ARW");
        let got = resolve_ai_masks(&cfg, nope, nope, &mut r);
        assert_eq!(got, AiMaskResolution::default(), "{got:?}");
        assert!(got.describe().is_none(), "nothing happened, so nothing is claimed");
    }

    /// A ZONE mask arrives with its own alpha and this pass must leave it
    /// exactly where it is.
    ///
    /// The zoned reverse-fit renders that alpha, claims it beside the develop
    /// and then measures the zone's exposure, colour gains and saturation
    /// AGAINST IT. Re-segmenting would swap the population every one of those
    /// numbers was solved on — silently, for a differently-edged sky, at the
    /// price of a model run. It is not a cache and there is nothing to renew,
    /// so it is not counted as `resolved`/`cached` either: those tallies are
    /// the segmenter's own and `describe` renders them as "re-derived by the
    /// local segmenter", which this mask was not.
    ///
    /// MUTATION: drop the `zone_owns_its_alpha` guard and the raster is
    /// re-pointed at a cache key under the (non-existent) photo, so the
    /// assertion below fails.
    #[test]
    fn a_zone_masks_own_alpha_is_never_re_segmented() {
        let cfg = Config::load();
        let mut r = crate::recipe::EditRecipe {
            masks: vec![crate::recipe::LocalAdjustment {
                mask: crate::recipe::MaskGeometry::select_sky(
                    0.5,
                    0.3,
                    true,
                    "mask-zone-sky.png".into(),
                ),
                role: crate::recipe::MaskRole::ZoneLand,
                exposure_ev: -0.5,
                ..Default::default()
            }],
            ..Default::default()
        };
        // A path that does not exist: anything that tried to stage a frame for
        // the segmenter would warn, and the assertion below would catch the
        // raster being replaced or cleared.
        let nope = Path::new("D:/nope/nothing-here.ARW");
        let got = resolve_ai_masks(&cfg, nope, nope, &mut r);
        assert_eq!(got, AiMaskResolution::default(), "nothing was re-derived: {got:?}");
        assert!(got.describe().is_none(), "…so nothing is claimed to the photographer");
        let crate::recipe::MaskGeometry::AiMask { raster, .. } = &r.masks[0].mask else {
            panic!("the geometry must survive untouched");
        };
        assert_eq!(
            raster.as_deref(),
            Some("mask-zone-sky.png"),
            "the fit's own alpha is the one the render must use"
        );

        // …and an UNRESOLVED zone is not exempt: that is a rotate having
        // dropped the alpha, and subtype 2 at the turned click is exactly the
        // sky this zone means. With no sidecar reachable it reports the
        // failure rather than passing silently.
        let crate::recipe::MaskGeometry::AiMask { raster, .. } = &mut r.masks[0].mask else {
            unreachable!()
        };
        *raster = None;
        let got = resolve_ai_masks(&cfg, nope, nope, &mut r);
        assert_ne!(got, AiMaskResolution::default(), "an alpha-less zone still asks: {got:?}");
    }

    /// Tier-3 probe: the REAL SAM 2.1 backend, behind an environment gate like
    /// `AUTOSHADE_RAW_ZOO` / `AUTOSHADE_MB_FIXTURES`. Silent when unset (a bare
    /// `cargo test` must not download 898 MB of weights); LOUD when set and the
    /// backend does not deliver.
    ///
    /// Point `AUTOSHADE_SEG_PROBE` at an image file (the sibling subject/sky
    /// probes use it). This object arm creates its own synthetic fixture and
    /// runs it twice: legacy ReferencePoint-only, then gp1 multi-point. Both
    /// alphas must be soft/nonconstant and they must differ.
    #[test]
    fn seg_probe_object_backend_produces_a_usable_soft_mask() {
        let Some(gate_input) = crate::config::live_env("AUTOSHADE_SEG_PROBE") else { return };
        let gate_input = std::path::PathBuf::from(&gate_input);
        assert!(
            gate_input.is_file(),
            "AUTOSHADE_SEG_PROBE is set but is not a file: {}",
            gate_input.display()
        );
        let cfg = Config::load();
        let single = SegmentOpts::for_ai_mask(&cfg, 0, 0.25, 0.5)
            .expect("subtype 0 must route to a backend");
        assert!(
            single.script.exists(),
            "AUTOSHADE_SEG_PROBE is set but the sidecar is not at {} — set AUTOSHADE_SEGMENT_SCRIPT",
            single.script.display()
        );
        let temp = std::env::temp_dir();
        let input = temp.join(format!("autoshade-seg-probe-synthetic-{}.png", std::process::id()));
        let single_out =
            temp.join(format!("autoshade-seg-probe-single-{}.png", std::process::id()));
        let multi_out = temp.join(format!("autoshade-seg-probe-multi-{}.png", std::process::id()));
        for path in [&input, &single_out, &multi_out] {
            let _ = std::fs::remove_file(path);
        }
        let mut fixture = image::RgbImage::from_pixel(512, 384, image::Rgb([218, 222, 215]));
        for y in 72..312 {
            for x in 48..224 {
                let border = !(60..212).contains(&x) || !(84..300).contains(&y);
                fixture.put_pixel(x, y, if border { image::Rgb([90, 28, 24]) } else { image::Rgb([210, 62, 46]) });
            }
            for x in 288..464 {
                let border = !(300..452).contains(&x) || !(84..300).contains(&y);
                fixture.put_pixel(x, y, if border { image::Rgb([24, 48, 92]) } else { image::Rgb([48, 106, 210]) });
            }
        }
        fixture.save(&input).unwrap();

        let single_report = segment_file(&single, &input, &single_out)
            .expect("the pinned SAM 2.1 backend must produce the one-point mask");
        let mut multi = SegmentOpts::for_ai_mask(&cfg, 0, 0.25, 0.5).unwrap();
        multi.prompt_points = Some(vec![[0.25, 0.5], [0.65, 0.3], [0.78, 0.7]]);
        let multi_report = segment_file(&multi, &input, &multi_out)
            .expect("the pinned SAM 2.1 backend must produce the multi-point mask");
        let expected_backend = "SAM 2.1 Hiera-Large 665f8e2ad61c";
        assert_eq!(single_report.backend, expected_backend);
        assert_eq!(multi_report.backend, expected_backend);

        let read = |path: &Path| {
            crate::render::open_mask_bounded(path)
                .expect("the mask must decode through the budget gate")
                .to_luma8()
        };
        let one = read(&single_out);
        let many = read(&multi_out);
        for (name, img) in [("one-point", &one), ("multi-point", &many)] {
            let (mut lo, mut hi) = (u8::MAX, u8::MIN);
            for pixel in img.pixels() {
                lo = lo.min(pixel.0[0]);
                hi = hi.max(pixel.0[0]);
            }
            let soft = img.pixels().any(|p| (1..=254).contains(&p.0[0]));
            println!(
                "AUTOSHADE_SEG_PROBE object {name} synthetic [{}] -> {}x{} range={lo}..{hi} soft={soft}",
                single_report.backend,
                img.width(),
                img.height()
            );
            assert!(lo < hi, "{name} alpha must be nonconstant");
            assert!(soft, "{name} alpha must retain SAM's soft logits");
        }
        assert_eq!(one.dimensions(), many.dimensions());
        assert_ne!(one.as_raw(), many.as_raw(), "gesture dabs must change the real SAM output");
        for path in [&input, &single_out, &multi_out] {
            let _ = std::fs::remove_file(path);
        }
    }

    /// Tier-3 probe, R29 C3/C4: the REAL sky backend end to end, through the
    /// digest gate this batch put in front of it. Same `AUTOSHADE_SEG_PROBE`
    /// gate and the same silence when unset — a bare `cargo test` must not
    /// fetch 881 MB.
    ///
    /// **This is the live fire that proves the gate rather than the model.**
    /// Set `HF_HUB_OFFLINE=1` alongside the probe and it also proves the
    /// negative: with `local_files_only=True` on both halves AND the class
    /// table read from the verified directory, nothing on this path resolves a
    /// remote name. Before this batch the same run died with
    /// `OfflineModeIsEnabled` on
    /// `datasets/shi-labs/oneformer_demo/resolve/main/ade20k_panoptic.json` —
    /// a second, unpinned repository `SKY_REVISION` never covered.
    ///
    /// R29 收口 (ruling 11) then removed that repository rather than pinning
    /// it: the class table is now `python/ade20k_class_table.json`, rebuilt from
    /// the MIT model repo's own label map and thing/stuff split. **No
    /// `AI_BACKEND_GENERATION` bump goes with it** — the two tables were run
    /// against each other on two photographs and the mask PNGs came out
    /// byte-identical, so no cached alpha changes and none needs re-deriving.
    #[test]
    fn seg_probe_sky_backend_produces_a_usable_soft_mask() {
        let Some(input) = crate::config::live_env("AUTOSHADE_SEG_PROBE") else { return };
        let input = std::path::PathBuf::from(&input);
        assert!(input.is_file(), "AUTOSHADE_SEG_PROBE is set but is not a file: {}", input.display());
        let cfg = Config::load();
        let opts = SegmentOpts::for_ai_mask(&cfg, 2, 0.5, 0.5)
            .expect("subtype 2 must route to a backend");
        assert_eq!(opts.target, "sky", "subtype 2 is Sky");
        assert!(
            opts.script.exists(),
            "AUTOSHADE_SEG_PROBE is set but the sidecar is not at {} — set AUTOSHADE_SEGMENT_SCRIPT",
            opts.script.display()
        );
        let out =
            {
                // Own directory, not the bare temp root (see `fixture_mask_path`).
                let d = std::env::temp_dir()
                    .join(format!("autoshade-seg-probe-sky-{}", std::process::id()));
                std::fs::create_dir_all(&d).unwrap();
                d.join("mask.png")
            };
        let _ = std::fs::remove_file(&out);
        let report = segment_file(&opts, &input, &out).expect("the sky backend must produce a mask");
        assert!(
            report.backend.starts_with("OneFormer ADE20K Swin-L "),
            "the sky run must name the model it used, got {:?}",
            report.backend
        );
        assert_eq!(report.birefnet_deps, None, "sky has no fallback tier to report");
        let img = crate::render::open_mask_bounded(&out)
            .expect("the mask must decode through the budget gate")
            .to_luma8();
        let n = (img.width() as u64) * (img.height() as u64);
        let sum: u64 = img.pixels().map(|p| p.0[0] as u64).sum();
        let coverage = sum as f64 / (n as f64 * 255.0);
        let soft = img.pixels().any(|p| (1..=254).contains(&p.0[0]));
        println!(
            "AUTOSHADE_SEG_PROBE sky — {} -> {}x{} coverage={coverage:.4} soft={soft} [{}]",
            input.display(),
            img.width(),
            img.height(),
            report.backend
        );
        assert!(soft, "the class probability must stay SOFT — the render multiplies it in");
        assert!(img.width().max(img.height()) <= 4096, "the long-edge cap must hold");
        let _ = std::fs::remove_file(&out);
    }

    /// Tier-3 probe, R29 B4: the REAL subject backend end to end through the
    /// bridge. Same gate as the object probe (`AUTOSHADE_SEG_PROBE`), same
    /// silence when it is unset — a bare `cargo test` must not fetch 444 MB.
    ///
    /// This is the arm the batch's live fire ran: point `AUTOSHADE_SEG_PROBE` at
    /// a photograph with a subject in it and `AUTOSHADE_PYTHON` at an
    /// interpreter that has torchvision + timm + einops, and the assertions
    /// below are the contract the render depends on — an 8-bit grey raster,
    /// decodable through the mask budget gate, soft-edged (a hard 0/1 mask
    /// would put a hard edge on every adjustment) and covering neither nothing
    /// nor everything. On an interpreter WITHOUT those packages it still
    /// passes, through the U²-Net fallback tier, and the sidecar's stderr
    /// (forwarded by `segment_file`) is what tells the two runs apart.
    #[test]
    fn seg_probe_subject_backend_produces_a_usable_soft_mask() {
        let Some(input) = crate::config::live_env("AUTOSHADE_SEG_PROBE") else { return };
        let input = std::path::PathBuf::from(&input);
        assert!(input.is_file(), "AUTOSHADE_SEG_PROBE is set but is not a file: {}", input.display());
        let cfg = Config::load();
        // Through `for_ai_mask`, not a hand-built `SegmentOpts`: the route from
        // `MaskSubType = 1` to `--target subject` is half of what this proves.
        let opts = SegmentOpts::for_ai_mask(&cfg, 1, 0.5, 0.5)
            .expect("subtype 1 must route to a backend");
        assert_eq!(opts.target, "subject", "subtype 1 is Subject");
        assert!(
            opts.script.exists(),
            "AUTOSHADE_SEG_PROBE is set but the sidecar is not at {} — set AUTOSHADE_SEGMENT_SCRIPT",
            opts.script.display()
        );
        let out = std::env::temp_dir()
            .join(format!("autoshade-seg-probe-subject-{}.png", std::process::id()));
        let _ = std::fs::remove_file(&out);
        segment_file(&opts, &input, &out).expect("the subject backend must produce a mask");
        let img = crate::render::open_mask_bounded(&out)
            .expect("the mask must decode through the budget gate")
            .to_luma8();
        let n = (img.width() as u64) * (img.height() as u64);
        let sum: u64 = img.pixels().map(|p| p.0[0] as u64).sum();
        let coverage = sum as f64 / (n as f64 * 255.0);
        let soft = img.pixels().any(|p| (1..=254).contains(&p.0[0]));
        println!(
            "AUTOSHADE_SEG_PROBE subject — {} -> {}x{} coverage={coverage:.4} soft={soft}",
            input.display(),
            img.width(),
            img.height()
        );
        assert!(
            (0.0005..0.999).contains(&coverage),
            "a subject segmentation must select SOMETHING and not everything \
             (coverage {coverage:.4})"
        );
        assert!(soft, "the alpha must be SOFT — the render multiplies it in unthresholded");
        assert!(img.width().max(img.height()) <= 4096, "the long-edge cap must hold");
        let _ = std::fs::remove_file(&out);
    }

    /// GROUP B (2026-10-26): a RAW's mask frame is its SENSOR develop — the
    /// frame the render samples the alpha in — and never its embedded preview,
    /// which a body set to an in-camera aspect (Sony at 4:3) stores as a
    /// centred CROP of the 3:2 sensor; an alpha cut on it lands stretched and
    /// shifted on the render. The photo here does not exist, so reading its
    /// preview would fail: the frame can only have come from the develop. A
    /// baked source is its own pixels, turned.
    #[test]
    fn a_raw_sources_mask_frame_is_its_sensor_develop_never_the_embedded_preview() {
        let raw = Path::new("D:/nowhere/_seg_frame_43_body.ARW");
        let frame = mask_source_frame_with(raw, 1, 2048, |p, turns, edge| {
            assert_eq!((p, turns, edge), (raw, 1, 2048), "the develop is asked for the recipe's frame");
            Ok(image::DynamicImage::new_rgb8(300, 200))
        })
        .expect("the sensor develop answers");
        assert_eq!((frame.width(), frame.height()), (300, 200), "the 3:2 sensor frame, not a 4:3 preview");

        let dir = std::env::temp_dir().join(format!("autoshade-seg-frame-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let baked = dir.join("master.png");
        image::RgbImage::new(40, 30).save(&baked).unwrap();
        let frame = mask_source_frame_with(&baked, 1, 2048, |_, _, _| panic!("a baked source is not developed"))
            .unwrap();
        assert_eq!((frame.width(), frame.height()), (30, 40), "its own pixels, in the recipe's turn");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The cache identity follows the frame: an alpha a RAW's mask was cut
    /// on under the old preview frame is not served for the sensor-develop
    /// frame, while a baked source's key — whose frame did not change — stays
    /// byte-identical.
    #[test]
    fn a_raw_sources_ai_cache_key_names_the_sensor_develop_frame() {
        let key = ai_cache_key(Path::new("D:/rolls/2024/roll-0001.ARW"), 2, 0.5, 0.5, 0);
        assert_ne!(frame_scoped_key(key.clone(), Path::new("D:/rolls/2024/roll-0001.ARW")), key);
        assert_eq!(frame_scoped_key(key.clone(), Path::new("D:/masters/roll-0001.heal.png")), key);
    }
}

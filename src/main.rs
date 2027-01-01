//! AutoShade — AI-assisted automatic development of RAW photographs.
//!
//! Architecture in one line: the AI advisor looks at a RAW preview + metadata
//! and emits an [`recipe::EditRecipe`]; a deterministic render engine applies
//! that recipe. See `docs/ARCHITECTURE.md` for the full design. Shared advise +
//! output logic lives in [`pipeline`]; the CLI here and the web UI ([`serve`])
//! both call it.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use image::GenericImageView;

// The engine modules now live in the `autoshade` library crate (src/lib.rs),
// shared with the native GUI binary (src/bin/gui/main.rs and its module tree).
use autoshade::{correspond, decode, denoise, eval, fit, generative, pipeline, render, retouch, serve};
use autoshade::advisor::Verdict;
use autoshade::config::Config;
use autoshade::pipeline::{
    default_out, ensure_parent, find_raws, produce_recipe, stem, write_recipe,
    GradeRequest,
};
use autoshade::recipe::{DirectionAdherence, EditRecipe, GradeStrength};
use autoshade::stack::merge::{MergeOptions, StackKind};

mod cli_module;
mod cli_pair;

#[derive(Parser)]
#[command(
    name = "autoshade",
    version,
    about = "AI-assisted automatic development of RAW photographs",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Decode a supported RAW or baked image and print metadata and histogram.
    /// RAW inputs use their embedded preview; baked inputs use the image pixels.
    /// Embedded-XMP reporting applies to RAW inputs only.
    /// Writes the preview to ./out (never beside the source).
    Decode {
        /// Path to a supported RAW or baked image.
        #[arg(value_name = "SOURCE")]
        raw: PathBuf,
        /// Preview output path (default: ./out/<stem>.preview.jpg).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Decode a RAW, have the analysis model edit the develop's controls, and
    /// write the recipe JSON (no render; an .xmp for Lightroom is written only
    /// by `export-xmp`). This computer renders each edit, measures it and
    /// doses it; the result is checked against the brief, and while it falls
    /// short it is revised, up to three rounds, each from the best develop so
    /// far, stopping early when a check accepts: at most 8 analysis-model
    /// calls. No reverse fit runs. Where the AI edit cannot run (a develop on
    /// generated pixels, or no analysis model set up) the controls analysis
    /// answers instead; `--deep` changes only that one. batch/eval skip the
    /// checks entirely.
    Analyze {
        /// Path to the RAW file.
        raw: PathBuf,
        /// Where to write the recipe JSON (default: this photo's develop-store
        /// dir, printed as `recipe -> …` on completion).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Optional direction for the AI, e.g. "warmer and moodier, lift the
        /// shadows, keep skin natural".
        #[arg(long)]
        guidance: Option<String>,
        /// What guides the AI: `library` (the finished photos in your
        /// reference library closest to this one) or `direction` (the
        /// --guidance text) — one or the other, never both. Omitted: a
        /// --guidance picks `direction`, none picks `library`. `library` with a
        /// --guidance is refused.
        #[arg(long, value_parser = parse_guide)]
        guide: Option<pipeline::Guide>,
        /// How strongly to follow your reference library, 0..1 (needs one built
        /// with `library-build`; read only with `--guide library`). Omit to use
        /// AUTOSHADE_STYLE_STRENGTH (default 0.3). >=0.85 asks for the
        /// reference looks rather than staying within them.
        #[arg(long, value_parser = unit_interval)]
        style: Option<f32>,
        /// How COMMITTED the grade should be, 0..1 — a different axis from
        /// `--style`: 0.5 is the calibrated baseline every guardrail was tuned
        /// at, and the default 0.65 pushes a little further. Above 0.7 the AI is
        /// told to commit; the clipping/white-point safeguards never move.
        #[arg(long, value_parser = unit_interval)]
        strength: Option<f32>,
        /// How closely to follow `--guidance`, 0..1. The value picks a TIER,
        /// and the TIER NAME is what the proposer and the verifier are told:
        /// <=0.40 Hint, 0.40..0.70 Direct, >0.70 Brief. Omitted = 0.65, i.e.
        /// Direct. Prompt intent only — it never moves a render bound — and it
        /// does nothing at all without a direction.
        #[arg(long, value_parser = unit_interval)]
        adherence: Option<f32>,
        /// Let the local SigLIP 2 sidecar measure this photo, so the reference
        /// library can be searched. First run downloads ~1.5 GB of weights into
        /// the models folder (Settings → Models folder, else
        /// AUTOSHADE_WEIGHTS_DIR, else python/weights) and every call re-loads them.
        /// Overrides AUTOSHADE_STYLE_EMBED for this run.
        #[arg(long, conflicts_with = "no_embed")]
        embed: bool,
        /// Refuse the embedding sidecar for this run even if
        /// AUTOSHADE_STYLE_EMBED is set: the develop goes without reference
        /// looks.
        #[arg(long, conflicts_with = "embed")]
        no_embed: bool,
        /// DEEP THINKING: the proposer first states the scene, decides each tool
        /// family explicitly and names the look it is going for, then critiques
        /// its own answer (printed here in full); its reasoning tier goes up one
        /// step, and the visual judge may run up to 2-3 guided rounds instead of
        /// one. It applies only to the controls analysis, the fallback where
        /// the AI edit cannot run: at worst 11 API calls (6 with images, 9
        /// high-detail); with --deep at a committed strength at worst 17 calls
        /// (10 with images, 17 high-detail), plus ~10-20% more output tokens
        /// per proposal. The AI edit makes at most 8 analysis-model calls
        /// whatever this says. `batch` never does this.
        #[arg(long)]
        deep: bool,
        /// SHOW the model the reference photos, not only their look phrases:
        /// the closest finished photos from your reference library ride the
        /// analysis as IMAGE 2 onward. OFF by default — it puts photographs on a
        /// paid vision call, one extra image per reference on every call of the
        /// run. The rationale says how many went. `AUTOSHADE_SEND_REFERENCE_IMAGE=1` makes it
        /// the standing answer.
        #[arg(long)]
        reference_image: bool,
    },
    /// Render an existing EditRecipe onto a RAW and save the developed image.
    /// The recipe may be the JSON `analyze` writes, or a Lightroom / Camera Raw
    /// `.xmp` — read the way the desktop app reads an .xmp you import, with
    /// what the import could not carry said on stderr. Nothing is saved. Like
    /// every develop of a Bayer RAW, it first maps
    /// isolated hot pixels stronger than 20 local sigma.
    Apply {
        /// Path to the RAW file.
        raw: PathBuf,
        /// Path to the recipe JSON produced by `analyze`, or to a Lightroom /
        /// Camera Raw `.xmp` sidecar (imported, with the same disclosure of
        /// anything the import could not carry).
        recipe: PathBuf,
        /// Output image path (extension selects format: .jpg / .png / .tif).
        #[arg(short, long)]
        out: PathBuf,
        /// Export at a SIZE: resize the finished render so its LONG edge is
        /// this many pixels (aspect kept, Lanczos3, NEVER upscaled — a value
        /// past the sensor's own long edge saves at full resolution). 0 or
        /// omitted = full resolution, the same spelling the desktop Export
        /// panel uses. The develop itself always runs at full resolution and
        /// the resize is the last pixel stage, so this changes the SIZE of the
        /// deliverable and not its look.
        #[arg(long)]
        long_edge: Option<u32>,
    },
    /// Export a RAW's SAVED develop as a Lightroom / Camera Raw .xmp. Nothing
    /// else writes one: saving, `analyze`, `auto`, `match` and `batch` keep the
    /// develop in the store only. Refused when the photo has no saved develop,
    /// is not a camera RAW, or its develop sits on AI-generated pixels (no
    /// .xmp can reproduce those). Default destination: ./out/<stem>.xmp.
    ExportXmp {
        /// Path to the RAW file.
        raw: PathBuf,
        /// Write the .xmp to this path instead (never into the photo's own
        /// folder — that is what --beside is for).
        #[arg(short, long, conflicts_with = "beside")]
        out: Option<PathBuf>,
        /// Write it beside the RAW as <name>.xmp, where Lightroom reads it —
        /// merged over an .xmp already there, which is refused unless --force.
        #[arg(long)]
        beside: bool,
        /// With --beside: replace an .xmp already beside the RAW.
        #[arg(long, requires = "beside")]
        force: bool,
    },
    /// End-to-end for one RAW: analyze (recipe) then render an image.
    Auto {
        /// Path to the RAW file.
        raw: PathBuf,
        /// Output image path (default: ./out/<stem>.developed.tif, 16-bit).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Optional direction for the AI (e.g. "warmer and moodier").
        #[arg(long)]
        guidance: Option<String>,
        /// What guides the AI: `library` (the finished photos in your
        /// reference library closest to this one) or `direction` (the
        /// --guidance text) — one or the other, never both. Omitted: a
        /// --guidance picks `direction`, none picks `library`. `library` with a
        /// --guidance is refused.
        #[arg(long, value_parser = parse_guide)]
        guide: Option<pipeline::Guide>,
        /// How strongly to follow your reference library, 0..1 (needs one built
        /// with `library-build`; read only with `--guide library`). Omit for
        /// AUTOSHADE_STYLE_STRENGTH (default 0.3). >=0.85 asks for the
        /// reference looks rather than staying within them.
        #[arg(long, value_parser = unit_interval)]
        style: Option<f32>,
        /// How COMMITTED the grade should be, 0..1 (see `analyze --strength`);
        /// default 0.65, and 0.5 is the calibrated baseline.
        #[arg(long, value_parser = unit_interval)]
        strength: Option<f32>,
        /// How closely to follow `--guidance`, 0..1. The value picks a TIER,
        /// and the TIER NAME is what the proposer and the verifier are told:
        /// <=0.40 Hint, 0.40..0.70 Direct, >0.70 Brief. Omitted = 0.65, i.e.
        /// Direct. Prompt intent only — it never moves a render bound — and it
        /// does nothing at all without a direction.
        #[arg(long, value_parser = unit_interval)]
        adherence: Option<f32>,
        /// Let the local SigLIP 2 sidecar measure this photo, so the reference
        /// library can be searched. First run downloads ~1.5 GB of weights into
        /// the models folder (Settings → Models folder, else
        /// AUTOSHADE_WEIGHTS_DIR, else python/weights) and every call re-loads them.
        /// Overrides AUTOSHADE_STYLE_EMBED for this run.
        #[arg(long, conflicts_with = "no_embed")]
        embed: bool,
        /// Refuse the embedding sidecar for this run even if
        /// AUTOSHADE_STYLE_EMBED is set: the develop goes without reference
        /// looks.
        #[arg(long, conflicts_with = "embed")]
        no_embed: bool,
        /// DEEP THINKING (see `analyze --deep`): structured working + a raised
        /// reasoning tier + a multi-round visual judge, in the controls
        /// analysis only (where the AI edit cannot run). Costs more per photo.
        #[arg(long)]
        deep: bool,
        /// SHOW the model the reference photos, not only their look phrases:
        /// the closest finished photos from your reference library ride the
        /// analysis as IMAGE 2 onward. OFF by default — it puts photographs on a
        /// paid vision call, one extra image per reference on every call of the
        /// run. The rationale says how many went. `AUTOSHADE_SEND_REFERENCE_IMAGE=1` makes it
        /// the standing answer.
        #[arg(long)]
        reference_image: bool,
        /// Run AI denoise (GPU sidecar) before developing — for high-ISO/astro.
        /// A RAW is denoised on its sensor mosaic, before demosaic (DRUNet,
        /// noise level measured on the frame); a baked source takes SCUNet.
        #[arg(long)]
        denoise: bool,
        /// Denoise strength 0..1. RAW: default 0.71; higher removes more luminance grain.
        /// Every positive strength keeps clean colour; 0 leaves the input untouched.
        /// Baked source: luminance blend,
        /// colour noise removed in full from 0.5 up, default 0.5.
        #[arg(long, requires = "denoise", value_parser = unit_interval)]
        denoise_strength: Option<f32>,
        /// SCUNet model for a BAKED source: color_real_psnr (default) /
        /// color_real_gan / color_15|25|50. A RAW's mosaic path has one model.
        #[arg(long, requires = "denoise")]
        denoise_model: Option<String>,
        /// Export at a SIZE (see `apply --long-edge`): long edge in pixels,
        /// aspect kept, Lanczos3, never upscaled. 0 or omitted = full
        /// resolution.
        #[arg(long)]
        long_edge: Option<u32>,
    },
    /// AI-denoise a RAW or an already-baked image (PNG/TIFF/JPEG) into a clean
    /// 16-bit master in ./out. Manual, GPU-accelerated: a RAW is denoised on
    /// its sensor mosaic before demosaic (DRUNet, the noise level measured on
    /// the frame), a baked image through SCUNet. Default off everywhere else —
    /// this is the explicit "denoise now" command.
    Denoise {
        /// RAW (.arw/.dng/...) or image (.png/.tif/.jpg) to denoise.
        input: PathBuf,
        /// Output path (default: ./out/<stem>.denoised.tif).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// Strength 0..1. RAW: default 0.71; higher removes more luminance grain.
        /// Every positive strength keeps clean colour; 0 leaves the input untouched.
        /// Baked image: luminance blend,
        /// colour noise removed in full from 0.5 up, default 0.5.
        #[arg(long, value_parser = unit_interval)]
        strength: Option<f32>,
        /// SCUNet model tier for a BAKED image (see `auto --denoise-model`).
        #[arg(long)]
        model: Option<String>,
    },
    /// Merge several frames of ONE scene into a single 16-bit master in ./out:
    /// an exposure bracket into a frame that holds the whole range (`hdr`) or
    /// into a finished-looking blend (`fuse`), a focus sweep into a frame
    /// sharp throughout (`focus`), or repeated frames into one with less noise
    /// (`noise`). RAWs are developed neutrally first; baked files are read as
    /// they are. Handheld frames are aligned onto the FIRST one; `--no-align`
    /// skips that for a tripod. Deterministic, local, no API key.
    Stack {
        /// The frames, in order. The FIRST is the reference: its framing and
        /// its exposure are what the result is registered to.
        #[arg(required = true, num_args = 2..)]
        inputs: Vec<PathBuf>,
        /// hdr | fuse | focus | noise.
        #[arg(long, default_value = "hdr")]
        kind: String,
        /// Output path (default: ./out/<first stem>.stacked.tif).
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// The frames are already registered (tripod, or a camera that stacked
        /// them): skip the alignment, which on registered frames can only do
        /// harm.
        #[arg(long)]
        no_align: bool,
        /// Merge at a SIZE (see `apply --long-edge`): long edge in pixels,
        /// aspect kept, never upscaled. 0 or omitted = full resolution.
        #[arg(long)]
        long_edge: Option<u32>,
    },
    /// Batch-process every RAW under a folder (resumes by skipping RAWs that
    /// already have a saved develop). Renders go to ./out; develop state goes
    /// to the per-user store — the photo library stays read-only. An .xmp
    /// beside a photo does not count as a develop: such a photo is analyzed
    /// like any other, and the .xmp is left as it is.
    Batch {
        /// Folder to scan recursively for RAW files (24 formats — the same set
        /// `decode::is_raw` defines and the GUI and web open).
        dir: PathBuf,
        /// Also render a 16-bit developed TIFF per RAW (slower, large files).
        #[arg(long)]
        render: bool,
        /// Max RAWs to process this run (cost guard; raise to do more).
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Also process already-baked photos (PNG/TIFF/JPEG/WebP/BMP/GIF), which
        /// the GUI and web open but this scan skips by default. OPT-IN on
        /// purpose: shooting RAW+JPEG is common, and including baked sources by
        /// default would analyze — and BILL — the camera JPEG beside every RAW.
        #[arg(long)]
        include_baked: bool,
        /// Photos to develop CONCURRENTLY. Each photo is dominated by blocking
        /// network round trips, so workers overlap that wait; the default 3 is
        /// the concurrency this command has shipped with since R26. Whatever
        /// you ask for, a memory budget caps it — one 61 MP photo peaks at
        /// ~1.8 GB (`jobs::PER_PHOTO_PEAK_COMMIT_MB`) — and the run says so
        /// when it does.
        #[arg(long, default_value_t = 3)]
        jobs: usize,
        /// Export at a SIZE (see `apply --long-edge`), applied PER PHOTO: long
        /// edge in pixels, aspect kept, Lanczos3, never upscaled, so a folder
        /// of mixed orientations and sensors comes out with one bounded long
        /// edge each rather than one bounded width. 0 = full resolution.
        /// Requires --render, which is what produces the deliverable at all:
        /// without it this run writes recipes and no pixels, and
        /// a size for files that are never written is a typo, not a setting.
        #[arg(long, requires = "render")]
        long_edge: Option<u32>,
    },
    /// Evaluate AI edits against your own: for RAWs that have a sibling .xmp
    /// (your Lightroom/ACR edit), run the AI and report per-field error + bias.
    Eval {
        /// Folder to scan recursively for RAW + .xmp pairs.
        dir: PathBuf,
        /// Folder holding the .xmp sidecars, when they are NOT beside the
        /// RAWs (an exported catalogue, a read-only photo volume). Searched
        /// as a MIRROR of the library tree first
        /// (<xmp-dir>/<subfolder>/<name>.xmp), then flat
        /// (<xmp-dir>/<name>.xmp), then beside the RAW as before. The
        /// extension matches in any case (.xmp / .XMP) on every platform.
        #[arg(long)]
        xmp_dir: Option<PathBuf>,
        /// Max photos to evaluate (cost guard; each one runs the AI).
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Photos to evaluate CONCURRENTLY. Default 1 = the serial harness,
        /// unchanged. Above 1 the per-photo lines are held and printed in index
        /// order, and the report is folded in index order too, so the table and
        /// the gap score do not depend on which photo finished first. A memory
        /// budget caps this — one 61 MP photo peaks at ~1.8 GB — and the run
        /// says so when it does.
        #[arg(long, default_value_t = 1)]
        jobs: usize,
        /// Discard any saved progress for this folder and measure every photo
        /// again. Without it, a rerun folds in the photographs an interrupted
        /// run already measured and spends nothing on them.
        #[arg(long)]
        fresh: bool,
        /// Where to keep this run's resumable progress. Default: a file named
        /// from the folder + --limit under the app's per-user data directory
        /// (never inside your photo library, which stays read-only).
        #[arg(long)]
        state: Option<PathBuf>,
    },
    /// Build or refresh the REFERENCE LIBRARY from a folder of FINISHED photos
    /// (JPEG / TIFF / PNG exports whose look you like). Each develop then
    /// shows the advisor the closest few. A rebuild measures only new or
    /// changed photos. First run downloads the SigLIP 2 weights (~1.5 GB)
    /// into the models folder (Settings → Models folder, else
    /// AUTOSHADE_WEIGHTS_DIR, else python/weights).
    LibraryBuild {
        /// Folder of finished photos, searched recursively.
        dir: PathBuf,
        /// Also write each photo's look as a few short phrases with the local
        /// Qwen3-VL model, so a typed direction can be matched against the
        /// looks (first run downloads ~4.3 GB; adds seconds per photo).
        /// Overrides AUTOSHADE_STYLE_DESCRIBE for this run.
        #[arg(long)]
        describe: bool,
        /// Also look for each finished photo's RAW (same file name, minus any
        /// suffix) under this folder: a RAW whose sidecar .xmp develops to the
        /// finished photo lends that photo its settings, which the AI then
        /// reads beside the reference. Sidecars that do not match are ignored.
        #[arg(long)]
        raw_root: Option<PathBuf>,
    },
    /// Offline search diagnostic: which reference looks a library-guided
    /// develop of this photo would follow, in the search's own numbers — each
    /// hit's scene score and phrases, the block the advisor would receive, and
    /// the note the develop would write. No advisor call, no network, no spend.
    LibrarySearch {
        /// The photo to search with (RAW or a baked image).
        photo: PathBuf,
        /// The Style axis, 0..1 (default 0.3). At >=0.85 the block asks for
        /// the references' look rather than staying within it.
        #[arg(long, value_parser = unit_interval)]
        style: Option<f32>,
    },
    /// EXPERIMENTAL: full-frame generative restyle via OpenAI Images (low-res,
    /// lossy re-render — NOT a master; the XMP/render path is the real workflow).
    Reimagine {
        /// Path to the RAW file.
        raw: PathBuf,
        /// What to do (e.g. "moody cinematic, deepen shadows, warm highlights").
        #[arg(long)]
        prompt: String,
        /// "high" keeps it recognizably the same photo; "low" = free rein.
        #[arg(long, default_value = "high")]
        fidelity: String,
        /// Output quality tier: low | medium | high | auto (higher = more detail,
        /// higher cost). Defaults to AUTOSHADE_IMAGE_QUALITY (config default: high).
        #[arg(long)]
        quality: Option<String>,
        /// Opt-in: when the result's structural divergence D reaches the
        /// reverse-fit threshold, buy ONE more generation (a second billed
        /// image) and keep whichever result measures closer to the input.
        #[arg(long)]
        fidelity_retry: bool,
        /// Output PNG (default: ./out/<stem>.reimagine.png).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Reverse-fit a LOOK into an editable recipe: given the SAME shot twice —
    /// the source and a target rendition (e.g. the `reimagine` output, or any
    /// finished reference of this frame) — solve for the EditRecipe that
    /// reproduces the target through the deterministic engine, and write the
    /// recipe JSON. No pixels are copied, so the result applies
    /// at FULL sensor resolution. Deterministic; no API key needed.
    Match {
        /// Source RAW (or baked image) the look should be fitted onto.
        raw: PathBuf,
        /// The look to match — e.g. ./out/<stem>.reimagine.png.
        target: PathBuf,
        /// Also render the fitted recipe at full resolution
        /// (./out/<stem>.matched.tif, 16-bit).
        #[arg(long)]
        render: bool,
        /// Fit globally, then add semantic bitmap-region corrections when
        /// local segmentation succeeds. If segmentation is disabled or
        /// unavailable, automatically try evidence-gated native luminance
        /// ranges; otherwise retain the global fit. Then automatically try up
        /// to four frozen-evidence 4x4 spatial bitmap tiles with zero frame
        /// regression. Conservative guided mask refinement may abstain. The sky
        /// and land zones ride out as Lightroom's own Select Sky mask
        /// (Lightroom rebuilds its own sky alpha; the raster rendered here is
        /// ours, not Adobe's); spatial tiles and free-form field masks stay
        /// engine-only with a named XMP loss; native ranges project to
        /// Lightroom XMP. No network.
        #[arg(long)]
        zoned: bool,
        /// Maximum accepted semantic class regions for zoned fitting (the
        /// default is the historical two-region path; four is opt-in).
        #[arg(long, default_value_t = autoshade::fit_zoned::semantic::DEFAULT_SEMANTIC_REGIONS)]
        regions: usize,
        /// Also extract a reusable style PROMPT from the pair via the analysis
        /// model (./out/<stem>.style.txt).
        #[arg(long)]
        style_prompt: bool,
        /// R20: after the fit, have the vision model SCORE how faithfully the
        /// fitted render matches the target look (0-100 + critique — LLM as a
        /// judge). One analysis-model call. Informational:
        /// a review failure never fails the fit.
        #[arg(long)]
        ai_judge: bool,
        /// R23-6: let that review ACT — one bounded guided retry, kept only if
        /// it re-scores at least as high (the reviewer picks WHICH of this
        /// app's moves to try, never the values). Implies --ai-judge; up to
        /// two analysis-model calls. Ordering is already correct here: the CLI
        /// has always evaluated before it writes.
        #[arg(long)]
        deep: bool,
        /// The reverse-fit HONESTY BUDGET, 0..1 — the desktop app's own Reverse-fit strength dial.
        /// At or below the default 0.65 the fit is byte-identical to the
        /// calibrated path; above it the Atmosphere budget widens, an
        /// out-of-budget white balance shrinks along its fitted move instead of
        /// staying as-shot, and from 0.85 unsupported movement is DISCLOSED
        /// (confidence capped) rather than withheld.
        #[arg(long, value_parser = unit_interval)]
        strength: Option<f32>,
        /// One of the desktop app's five reverse-fit strength steps, as a
        /// shorthand for --strength / --zoned / --regions / --ai-judge /
        /// --deep (and refused together with any of them): 1 or light =
        /// whole-frame fit at 0.65; 2 or standard = 0.65 with local areas
        /// (the app's default); 3 or strong = 0.85 with local areas; 4 or
        /// full = 1.0 with local areas and up to four semantic regions; 5 or
        /// reviewed = full plus the AI review with one retry (up to two
        /// analysis-model calls).
        #[arg(long, value_name = "1-5|light|standard|strong|full|reviewed",
              conflicts_with_all = ["strength", "zoned", "regions", "ai_judge", "deep"])]
        level: Option<fit::FitLevel>,
        /// Let the fit switch installed plug-ins on by itself (those made in
        /// the Workshop included) when the target is this photo with that
        /// light on it. One switched off in the photo's saved develop stays
        /// off. Without this flag only the plug-ins that are on are used.
        #[arg(long)]
        plug_ins: bool,
        /// Named recipe JSON artifact for `apply` (default:
        /// ./out/<stem>.matched.json). The canonical recipe.json in this
        /// photo's develop store — what the GUI and web restore — is ALWAYS
        /// written too.
        #[arg(short, long)]
        out: Option<PathBuf>,
        /// The RAW a baked SOURCE was made from — a master `denoise` or
        /// `stack` wrote. The photo's calibration (camera base look, lens
        /// profile, as-shot white balance) then composes into the solve
        /// exactly as the desktop app fits its ◈ Denoised card, so the
        /// fit reads the same room the RAW's fit reads and the render
        /// shares the RAW's frame. Refused with a RAW source: a RAW is its
        /// own negative.
        #[arg(long)]
        negative: Option<PathBuf>,
    },
    /// EXPERIMENTAL diagnostic: measure the cross-image CORRESPONDENCE between
    /// two renditions of one frame (DIFT / SD 2.1 python sidecar, local;
    /// ~2.6 GB weight download on first run). Writes a JSON field of per-cell
    /// target coordinates + confidences and prints a summary — the instrument
    /// the reverse-fit's content-divergent mode will read (step 7b). Never
    /// generates pixels; no API key needed.
    Correspond {
        /// Source rendition (RAW or baked image).
        source: PathBuf,
        /// Target rendition of the same frame (RAW or baked image).
        target: PathBuf,
        /// Output JSON (default: ./out/<stem>.correspond.json).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// EXPERIMENTAL: generative object removal via OpenAI Images. The mask is an
    /// RGBA PNG; transparent pixels mark the region to regenerate. Without
    /// `--prompt` the masked content is REMOVED (continued from its surroundings).
    Retouch {
        /// Path to the RAW file.
        raw: PathBuf,
        /// RGBA PNG mask (transparent = region to edit).
        #[arg(long)]
        mask: PathBuf,
        /// What should fill the painted area (e.g. "extend the sky"). Omit it
        /// to REMOVE what the mask covers: the area is continued from its
        /// surroundings and nothing new is put there.
        #[arg(long)]
        prompt: Option<String>,
        /// Output quality tier: low | medium | high | auto (higher = more detail,
        /// higher cost). Defaults to AUTOSHADE_IMAGE_QUALITY (config default: high).
        #[arg(long)]
        quality: Option<String>,
        /// Composite onto the full-sensor develop (e.g. 61 MP) instead of a
        /// ≤2048px develop — the untouched area keeps native resolution. Slow;
        /// the regenerated patch is upscaled. No effect on baked PNG/TIFF sources.
        #[arg(long)]
        full_res: bool,
        /// Output PNG (default: ./out/<stem>.retouch.png).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// OPTIONAL pixel-retouch mode — AI-driven HEAL (spot / blemish / dust
    /// removal) that edits pixels directly by sampling SURROUNDING REAL pixels.
    /// Retouching, NOT generation: no gpt-image, no invented content. Non-XMP;
    /// writes a pixel master to ./out. Targeting is hybrid (AI auto-detect and/or
    /// a painted mask).
    Heal {
        /// RAW or baked image (.png/.tif/.jpg) to retouch.
        src: PathBuf,
        /// Optional painted RGBA mask (transparent = heal here) to ADD manual targets.
        #[arg(long)]
        mask: Option<PathBuf>,
        /// Skip AI auto-detection (heal only the painted mask).
        #[arg(long)]
        no_auto: bool,
        /// Retouch at FULL resolution instead of a ≤2048px base — the
        /// full-sensor develop (e.g. 61 MP) for a RAW, the image itself for
        /// a baked PNG/TIFF. Slow. WITHOUT it a baked input is thumbnailed
        /// to 2048px and the saved master IS that thumbnail.
        #[arg(long)]
        full_res: bool,
        /// Output image (default: ./out/<stem>.heal.png).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// The AI workshop on one photograph, headless: each --say is one
    /// message to the workshop's planner (one analysis-model call, more only
    /// when a step fails, at most three per message). The steps it asks for
    /// run with the same functions as the other subcommands; the develop is
    /// written to the store only by a save step, new masters and exports go
    /// to ./out. Steps that spend a paid call, are slow or make a new master
    /// are listed and NOT run without --yes. Prints what was said, the steps,
    /// how each ended, and the requests sent.
    Workshop {
        /// The photograph (RAW or baked image); it is A on the bench.
        photo: PathBuf,
        /// One message to the workshop; repeat for a conversation.
        #[arg(long = "say", required = true)]
        says: Vec<String>,
        /// Another photograph in play (B, C, … in order), e.g. for a stack.
        #[arg(long)]
        bench: Vec<PathBuf>,
        /// The box on the frame a fill or a heal works on, as left,top,right,bottom fractions 0..1.
        #[arg(long = "box", value_parser = parse_region)]
        region: Option<autoshade::workshop::Region>,
        /// Also run the steps that wait for a confirmation.
        #[arg(long)]
        yes: bool,
        /// The folder an `each` over the folder works through (its photos
        /// other than the photograph).
        #[arg(long)]
        folder: Option<PathBuf>,
        /// Switch the custom modules on for this session: the planner may
        /// make, run and delete them (make_tool, tool, drop_tool).
        #[arg(long)]
        modules: bool,
        /// Let a `fit` step switch installed plug-ins on by itself, as
        /// `match --plug-ins` does.
        #[arg(long)]
        plug_ins: bool,
    },
    /// The workshop's two-photo blocks on their own: measure (B on A, and
    /// where they disagree) or composite (B's area into A as a new master in
    /// ./out). Prints the blocks' reports, as text or --json.
    Pair {
        #[command(subcommand)]
        action: cli_pair::PairCmd,
    },
    /// The Workshop's custom modules on their own: list them, check a script
    /// or a module file, or run a saved module on a photo into a new master
    /// in ./out. No model call.
    Module {
        #[command(subcommand)]
        action: cli_module::ModuleCmd,
    },
    /// Start the local web UI (open the printed URL in a browser).
    Serve {
        /// Photo folder to browse, scanned recursively for the shared 24 RAW and 8 baked extensions.
        dir: PathBuf,
        /// Port to listen on.
        #[arg(short, long, default_value_t = 8080)]
        port: u16,
    },
    /// Print the default EditRecipe as JSON — the exact shape the AI must emit.
    RecipeSchema,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Decode { raw, out } => decode_cmd(&raw, out),
        Command::Analyze { raw, out, guidance, guide, style, strength, adherence, embed, no_embed, deep, reference_image } => {
            let guide = pipeline::Guide::resolve(guide, guidance.as_deref())?;
            let req = GradeRequest { guide, ..analyze_request(style, strength, adherence, deep, reference_image, embed_switch(embed, no_embed), &Config::load()) };
            analyze_cmd(&raw, out, guidance, req)
        }
        Command::Apply { raw, recipe, out, long_edge } => {
            apply_cmd(&raw, &recipe, &out, long_edge)
        }
        Command::ExportXmp { raw, out, beside, force } => {
            export_xmp_cmd(&raw, out.as_deref(), beside, force)
        }
        Command::Auto {
            raw,
            out,
            guidance,
            guide,
            style,
            strength,
            adherence,
            embed,
            no_embed,
            deep,
            reference_image,
            denoise,
            denoise_strength,
            denoise_model,
            long_edge,
        } => {
            let guide = pipeline::Guide::resolve(guide, guidance.as_deref())?;
            auto_cmd(
                &raw, out, guidance, guide, style, strength, adherence, deep, reference_image, denoise,
                denoise_strength, denoise_model, long_edge, embed_switch(embed, no_embed),
            )
        }
        Command::Denoise { input, out, strength, model } => denoise_cmd(&input, out, strength, model),
        Command::Stack { inputs, kind, out, no_align, long_edge } => {
            stack_cmd(&inputs, &kind, out, no_align, long_edge)
        }
        Command::Batch { dir, render, limit, include_baked, jobs, long_edge } => {
            batch_cmd(&dir, render, limit, include_baked, jobs, long_edge)
        }
        Command::Eval { dir, xmp_dir, limit, jobs, fresh, state } => {
            eval::run(&dir, xmp_dir.as_deref(), limit, jobs, fresh, state.as_deref())
        }
        Command::LibraryBuild { dir, describe, raw_root } => {
            // Three-state like `--embed`, minus the negative flag: the phrase
            // pass is off by default, so not passing it already means off.
            library_build_cmd(
                &dir,
                autoshade::library::DescribeSwitch::resolve(describe.then_some(true), false),
                raw_root.as_deref(),
            )
        }
        Command::LibrarySearch { photo, style } => library_search_cmd(&photo, style.unwrap_or(0.3)),
        Command::Reimagine { raw, prompt, fidelity, quality, fidelity_retry, out } => {
            let cfg = Config::load();
            let out = out.unwrap_or_else(|| default_out(&raw, "reimagine", "png"));
            // Full pre-pay preflight (L10 family): the first API call comes
            // only after a full-size decode+resize+encode, so every CERTAIN
            // failure — key, closed-set tiers, output path — refuses first.
            pipeline::preflight_out(&out, &raw)?; // includes the read-only-library guard
            require_choice("--fidelity", &fidelity, &["high", "low"])?;
            let q = quality.unwrap_or_else(|| cfg.openai_image_quality.clone());
            require_choice("--quality (or the configured default)", &q, &["low", "medium", "high", "auto"])?;
            require_image_key(&cfg, "reimagine")?;
            // The report's D lines were already printed by the library
            // (they double as the GUI's progress feed) — nothing to add here.
            generative::reimagine(&cfg, &raw, &prompt, &fidelity, &q, fidelity_retry, &out)
                .map(|_report| ())
        }
        Command::Match { raw, target, render, zoned, regions, style_prompt, ai_judge, deep, strength, level, plug_ins, out, negative } => {
            let k = match_knobs(level, zoned, regions, ai_judge, deep, strength);
            match_cmd(&raw, &target, render, k.zoned, k.regions, style_prompt, k.ai_judge, k.deep, k.strength, plug_ins, out, negative)
        }
        Command::Correspond { source, target, out } => correspond_cmd(&source, &target, out),
        Command::Retouch { raw, mask, prompt, quality, full_res, out } => {
            let cfg = Config::load();
            let out = out.unwrap_or_else(|| default_out(&raw, "retouch", "png"));
            // Full pre-pay preflight — see Reimagine.
            pipeline::preflight_out(&out, &raw)?; // includes the read-only-library guard
            if !mask.is_file() {
                anyhow::bail!(
                    "--mask {} does not exist — checked before any decode or paid call",
                    mask.display()
                );
            }
            let q = quality.unwrap_or_else(|| cfg.openai_image_quality.clone());
            require_choice("--quality (or the configured default)", &q, &["low", "medium", "high", "auto"])?;
            require_image_key(&cfg, "retouch")?;
            // No --prompt = remove: the library resolves the blank to its
            // removal instruction (`generative::fill_prompt`).
            // Composited onto the photo's own base (v1.17.0): the profile its
            // saved or fresh develop starts from.
            let part = pipeline::photo_base_part(&raw);
            generative::retouch(&cfg, &raw, &part, &mask, prompt.as_deref().unwrap_or(""), &q, full_res, &out)
        }
        Command::Heal { src, mask, no_auto, full_res, out } => heal_cmd(&src, mask, no_auto, full_res, out),
        Command::Serve { dir, port } => serve::serve(&dir, port),
        Command::Workshop { photo, says, bench, region, yes, folder, modules, plug_ins } => {
            let cfg = Config::load();
            let tools = autoshade::workshop::run::Tools::production(&cfg, autoshade::diag::stderr());
            let args = autoshade::workshop::run::Args { photo: &photo, says: &says, bench: &bench, yes, region, folder: folder.as_deref(), modules, plug_ins };
            autoshade::workshop::run::cli(&cfg, &tools, &args, &mut std::io::stdout())
        }
        Command::Pair { action } => cli_pair::run(action),
        Command::Module { action } => cli_module::run(action),
        Command::RecipeSchema => {
            let template = EditRecipe::default();
            println!("{}", serde_json::to_string_pretty(&template)?);
            Ok(())
        }
    }
}

fn correspond_cmd(source: &Path, target: &Path, out: Option<PathBuf>) -> Result<()> {
    let cfg = Config::load();
    let out = out.unwrap_or_else(|| default_out(source, "correspond", "json"));
    // Output preflight FIRST (L09#1 ordering): a bad -o must refuse before
    // any decode — and long before a 2.6 GB first-run weight download.
    pipeline::preflight_out(&out, source)?; // includes the read-only-library guard
    let opts = correspond::CorrespondOpts::from_config(&cfg);
    if !opts.available() {
        anyhow::bail!(
            "correspondence sidecar not found at {} — run from the project dir or set \
             AUTOSHADE_CORRESPOND_SCRIPT",
            opts.script.display()
        );
    }
    // Stage both renditions as PNGs the sidecar can read: a RAW goes through
    // its embedded preview — correspondence is about CONTENT, and the sidecar
    // downsizes to 768 px anyway — and a baked image is decoded the same way.
    let staged = |p: &Path, tag: &str| -> Result<PathBuf> {
        let dst = std::env::temp_dir()
            .join(format!("autoshade-correspond-{}-{tag}.png", std::process::id()));
        decode::preview_only(p)?
            .save(&dst)
            .with_context(|| format!("stage {} for the correspondence sidecar", p.display()))?;
        Ok(dst)
    };
    let src_png = staged(source, "src")?;
    let tgt_png = staged(target, "tgt").inspect_err(|_| {
        let _ = std::fs::remove_file(&src_png);
    })?;
    let field = correspond::correspond_file(&opts, &src_png, &tgt_png, &out);
    // The staged PNGs are intermediates whatever the outcome.
    let _ = std::fs::remove_file(&src_png);
    let _ = std::fs::remove_file(&tgt_png);
    let field = field?;
    // The summary 7b's coverage reasoning will read, printed once here.
    let cells = field.confidence.len();
    let mut conf = field.confidence.clone();
    conf.sort_by(|a, b| a.total_cmp(b));
    let mut flow = 0.0f64;
    for i in 0..cells {
        let gx = (i % field.grid_w) as f64;
        let gy = (i / field.grid_w) as f64;
        flow += ((field.map_x[i] as f64 - gx).powi(2) + (field.map_y[i] as f64 - gy).powi(2))
            .sqrt();
    }
    println!(
        "correspondence field -> {} ({}x{} cells, {} @ {})",
        out.display(),
        field.grid_w,
        field.grid_h,
        field.model,
        field.revision.get(..12).unwrap_or(&field.revision)
    );
    println!(
        "  median confidence {:.3} · coverage(conf>=0.5) {:.1}% · mean |flow| {:.2} cells",
        conf[cells / 2],
        100.0 * field.coverage(0.5),
        flow / cells as f64
    );
    Ok(())
}

fn library_build_cmd(dir: &Path, describe: autoshade::library::DescribeSwitch, raw_root: Option<&Path>) -> Result<()> {
    if let Some(r) = raw_root {
        anyhow::ensure!(r.is_dir(), "--raw-root {} is not a folder", r.display());
    }
    let sidecars = autoshade::library::Sidecars::from_config(&Config::load());
    let lib = autoshade::library::rebuild(dir, &sidecars, describe, raw_root, &|p| {
        eprint!("\r{} {}/{}    ", p.stage.label(), p.done, p.total);
    })?;
    eprintln!();
    println!(
        "reference library -> {} ({} finished photos, {} with look phrases, {} with settings)",
        autoshade::library::path().display(),
        lib.entries.len(),
        lib.entries.iter().filter(|e| e.phrases.is_some()).count(),
        lib.entries.iter().filter(|e| e.settings.is_some()).count()
    );
    Ok(())
}

/// `--embed` / `--no-embed` as a VALUE, resolved once at the command's door
/// (see `library::EmbeddingSwitch`).
fn embed_switch(embed: bool, no_embed: bool) -> autoshade::library::EmbeddingSwitch {
    // clap already refuses both at once (`conflicts_with`), so this is a
    // three-state read, not a precedence decision.
    let flag = embed.then_some(true).or(no_embed.then_some(false));
    autoshade::library::EmbeddingSwitch::resolve(flag, false)
}

/// How many of the closest-scene library entries the search diagnostic lists.
const SEARCH_CANDIDATES_SHOWN: usize = 8;

/// The offline search diagnostic: the develop's own search, block and note
/// for one photo, through the same calls `produce_recipe` makes — plus how
/// the closest-scene entries scored on scene and light against the two floors.
fn library_search_cmd(photo: &Path, style: f32) -> Result<()> {
    use autoshade::library;
    let lib = match library::load() {
        library::Loaded::Ready(lib) => lib,
        library::Loaded::Absent => anyhow::bail!("no reference library yet — build one with: autoshade library-build <folder>"),
        library::Loaded::Unusable(why) => anyhow::bail!("reference library unusable: {why}"),
    };
    let opts = autoshade::embed::EmbedOpts::from_config(&Config::load());
    anyhow::ensure!(opts.available(), "the embedding sidecar is not present, so the library cannot be searched");
    let decoded = decode::decode_any(photo)?;
    let image = library::query_vector(&opts, &decoded.preview, &autoshade::store::store_root())?;
    let query = library::Query { image: &image, exclude: Some(photo) };
    let hits = lib.search(&query, library::REFERENCE_COUNT);
    let (light, mut candidates) = lib.candidates(&query);
    // Closest scene first: the order the search used before it asked about
    // light, so the list shows what each floor turned away.
    candidates.sort_by(|a, b| b.scene.total_cmp(&a.scene));
    println!("library: {} ({} finished photos from {})", library::path().display(), lib.entries.len(), lib.dir);
    println!("this photo's light: {}", light.describe());
    println!(
        "floors: scene >= {:.2} and light >= {:.2} (both must pass; references rank by scene x light); closest scenes:",
        library::SCENE_FLOOR,
        library::LIGHT_FLOOR
    );
    let verdict = |ok: bool| if ok { "pass" } else { "FAIL" };
    for c in candidates.iter().take(SEARCH_CANDIDATES_SHOWN) {
        let used = if hits.iter().any(|h| std::ptr::eq(h.entry, c.entry)) { "  <- reference" } else { "" };
        let light_verdict = if c.light_waived() { "(same frame: light floor waived)" } else { verdict(c.light_passes()) };
        println!(
            "  {} scene={:.3} {} light={:.3} {light_verdict} ({}){used}",
            stem(Path::new(&c.entry.path)),
            c.scene,
            verdict(c.scene_passes()),
            c.light_overlap,
            c.light.describe()
        );
    }
    println!("references: {}", hits.len());
    for h in &hits {
        let phrases: String = h.entry.phrases.as_deref().unwrap_or("–").chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        println!("  {} scene={:.3} phrases=\"{phrases}\"", stem(Path::new(&h.entry.path)), h.scene);
    }
    let voice = library::StyleVoice::for_style(style);
    println!("voice: {voice:?} (Style {style:.2})");
    // The SHARED fence constant: the point of printing the block is that it is
    // the advisor's block.
    let block = library::reference_block(&hits, &[], voice);
    println!(
        "reference (advisor block):\n{}",
        block.as_deref().map(|b| format!("{}{b}", autoshade::advisor::FENCE_STYLE_REFERENCE)).unwrap_or_else(|| "(none)".into())
    );
    println!("disclosure notes:");
    let files: Vec<String> = hits.iter().map(|h| stem(Path::new(&h.entry.path)).to_string()).collect();
    if let Some(note) = pipeline::references_note(&files) {
        println!("  {}", autoshade::rationale::render_one(&note).trim());
    }
    if let Some(note) = pipeline::style_gap_note(style, block.as_deref(), None, hits.is_empty()) {
        println!("  {}", autoshade::rationale::render_one(&note).trim());
    }
    Ok(())
}

fn decode_cmd(raw: &Path, out: Option<PathBuf>) -> Result<()> {
    let decoded = decode::decode_any(raw)?;

    let out = out.unwrap_or_else(|| default_out(raw, "preview", "jpg"));
    pipeline::guard_readonly(&out, raw)?;
    ensure_parent(&out)?;
    let preview = decoded.preview_resized(1536);
    let format = image::ImageFormat::from_path(&out)
        .with_context(|| format!("unsupported preview format {}", out.display()))?;
    render::stage_and_publish(&out, |staged| {
        preview
            .save_with_format(staged, format)
            .with_context(|| format!("save preview {}", out.display()))
    })?;
    let (pw, ph) = preview.dimensions();

    let m = &decoded.meta;
    let dash = || "-".to_string();
    println!("source: {}", raw.display());
    println!("  camera : {} {}", m.make, m.model);
    println!("  lens   : {}", m.lens.as_deref().unwrap_or("-"));
    println!(
        "  expo   : ISO {}  {}  f/{}  {}mm  EV{:+.1}",
        m.iso.map(|v| v.to_string()).unwrap_or_else(dash),
        m.shutter.as_deref().unwrap_or("-"),
        m.aperture.map(|v| format!("{v:.1}")).unwrap_or_else(dash),
        m.focal_length_mm.map(|v| format!("{v:.0}")).unwrap_or_else(dash),
        m.exposure_bias_ev.unwrap_or(0.0),
    );
    // R27: `meta.width/height` describe the DELIVERED preview (the L05-6 rule
    // in decode.rs), not the sensor — the old `sensor :` label printed a
    // Pentax as 640 x 424. Labelled for what it is.
    println!("  preview: {} x {}", m.width, m.height);
    println!(
        "  wb     : [{:.3}, {:.3}, {:.3}, {:.3}]",
        m.as_shot_wb_coeffs[0], m.as_shot_wb_coeffs[1], m.as_shot_wb_coeffs[2], m.as_shot_wb_coeffs[3],
    );
    println!("  date   : {}", m.date_time.as_deref().unwrap_or("-"));

    let h = &decoded.histogram;
    println!(
        "  clip   : black {:.2}%   white {:.2}%   ({} px sampled)",
        h.clip_black_pct, h.clip_white_pct, h.sample_pixels,
    );
    println!("  luma   : {}", sparkline(&h.luma));
    println!(
        "  xmp    : {}",
        if decoded.embedded_xmp.is_some() { "embedded packet present" } else { "none" },
    );
    println!("  preview -> {} ({} x {})", out.display(), pw, ph);
    Ok(())
}

/// Clap parser for the 0..=1 strength flags: finite AND in-domain. "NaN"
/// parsed as a valid f32 and silently disabled style; `--style 2` reported
/// 200% while clamping to the same result as 1 (16-lane scan L09).
fn unit_interval(s: &str) -> Result<f32, String> {
    let v: f32 = s.parse().map_err(|_| format!("`{s}` is not a number"))?;
    if !v.is_finite() || !(0.0..=1.0).contains(&v) {
        return Err(format!("`{s}` is outside 0..=1 (a finite fraction)"));
    }
    Ok(v)
}

/// clap value parser for `--guide`: the library's own spelling.
/// `--box l,t,r,b`: four fractions 0..1 of the displayed frame.
fn parse_region(s: &str) -> Result<autoshade::workshop::Region, String> {
    let v: Vec<f32> = s.split(',').map(|p| p.trim().parse::<f32>()).collect::<Result<_, _>>().map_err(|e| format!("{e}"))?;
    let [left, top, right, bottom] = v[..] else { return Err("expected left,top,right,bottom".into()) };
    let r = autoshade::workshop::Region { left, top, right, bottom };
    if r.valid() { Ok(r) } else { Err("the box must lie inside the frame, 0..1, with right > left and bottom > top".into()) }
}

fn parse_guide(s: &str) -> Result<pipeline::Guide, String> {
    pipeline::Guide::parse(s).map_err(|e| e.to_string())
}

/// Same file? canonicalize when it exists (kills case/alias spellings — the
/// dangerous overwrite case implies existence), else lexical absolute. The
/// canonical-vs-`-o` decision must not depend on how the path was spelled.
fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| {
        // Lexical `..` fold + deepest-existing-ancestor canonicalization:
        // plain canonicalize fails when the LEAF is absent (an XMP-only save
        // has no recipe.json yet), and a case-flipped or junction-aliased -o
        // then classified as redirected and bypassed the backup gate.
        pipeline::resolve_existing_pub(&pipeline::normalize_lexical(
            &std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()),
        ))
    };
    let (na, nb) = (n(a), n(b));
    if na == nb {
        return true;
    }
    // Canonicalization fixes casing only for the EXISTING ancestor chain —
    // absent tail components come back spelled verbatim. A case-flipped absent
    // leaf ("Recipe.json" for a first, not-yet-written recipe.json) names the
    // same future file wherever the volume folds case, and classifying it as
    // redirected bypassed the backup gate. The rule is the VOLUME's, asked
    // once per directory (`store::volume_folds_case`), not the platform's:
    // `cfg!(windows)` used to leave the gate bypassable on macOS and on a
    // Linux-mounted exFAT card, and to conflate two genuinely distinct
    // case-variant leaves inside a per-directory case-sensitive NTFS folder.
    if autoshade::store::volume_folds_case(&na) {
        return na.to_string_lossy().to_lowercase() == nb.to_string_lossy().to_lowercase();
    }
    false
}

/// What an .xmp the user named costs on the way IN, as one English
/// sentence, or `None` when nothing was lost.
///
/// R27 (L-07) converts the R25 P9 registration「CLI discloses nothing about
/// mask import loss」into a channel. `xmp::describe_import_losses` had exactly
/// two callers, both under `bin/gui`: a CLI run over a photo whose sidecar
/// holds a brush mask, a Subtract component or a rotation this build cannot
/// fold said nothing at all about it, while the GUI said it on every open.
///
/// The sentence is a property of the FILE, so it is computed from the file the
/// user named (`lr`, its `text`) and printed on the same stderr channel the
/// export-side loss line uses. An .xmp beside the photo that nobody named is
/// never read, so it never speaks here.
fn xmp_import_note(raw: &Path, lr: &Path, text: &str) -> Option<String> {
    let losses = autoshade::xmp::import_losses_for_photo(text, raw);
    // The count the reader WOULD carry — the same number the GUI's open path
    // passes (`bin/gui/export.rs`), so the two surfaces cannot report the same
    // file differently. Taken through the CLAMPED door (R28 2b) because the
    // third sentence below needs what the size caps cut, and re-parsing the
    // document to learn it would be a second producer of one fact.
    let diag = autoshade::diag::photo(raw);
    let (parsed, clamped) = autoshade::xmp::xmp_to_recipe_clamped_with_diag(text, &diag);
    let imported = parsed.masks.len();
    // The mask sentence and the CROP sentence (R27) ride together: a file can
    // lose either, both or neither, and a `?` on the first would have swallowed
    // the second on every sidecar whose masks arrived whole. The CLAMP
    // sentence (R28 2b) joins them on the same terms: `import_losses` reads
    // the DOCUMENT and cannot see what the recipe's own size caps then cut —
    // a 393 KB dab stream truncated to 256 KiB is a real change to the mask
    // this photo will render, and it used to be said nowhere at all.
    // The photo-aware crop door, like the mask door above: an orientation-
    // only sidecar's rectangle is placed in the photograph's frame, which is
    // the frame the reader decoded it in. The UNREADABLE numbers ride too —
    // the GUI's open path has always named them (`persist.rs` `xmp_bad`),
    // and this line was the CLI's only account of the file.
    let bad = autoshade::xmp::unparsable_crs_numbers(text);
    let line = [
        autoshade::xmp::describe_import_losses(imported, &losses),
        autoshade::xmp::crop_import_note_for_photo(text, raw),
        (!clamped.is_empty())
            .then(|| format!("recipe limits then discarded {}", clamped.describe())),
        (!bad.is_empty()).then(|| {
            format!("{} numeric setting(s) unreadable and treated as neutral ({})", bad.len(), bad.join(", "))
        }),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    (!line.is_empty()).then(|| format!("reading {}: {}", lr.display(), line.join("; ")))
}

/// The non-output half of the pre-pay preflight (the L09#1 rule made whole
/// — 16-lane scan, L10 family): a requirement the command is CERTAIN to hit
/// is checked before the first paid call or heavyweight decode.
///
/// This one is IMAGE GENERATION's (reimagine, generative retouch); every
/// other AI call is the analysis role's — [`require_analysis`].
fn require_image_key(cfg: &Config, what: &str) -> Result<()> {
    if cfg.openai_api_key.is_none() {
        anyhow::bail!(
            "{what} needs the image API and no OPENAI_API_KEY (or stored image key) is \
             configured — checked before any decode or paid call"
        );
    }
    Ok(())
}

/// [`require_image_key`] for the analysis role: the AI calls that are not
/// image generation (heal's spot detection) need IT, never the image key.
fn require_analysis(cfg: &Config, what: &str) -> Result<()> {
    if !cfg.analysis_ready() {
        anyhow::bail!(
            "{what} needs the analysis model, and its provider is 'api' with no analysis API key \
             (AUTOSHADE_ANALYSIS_API_KEY or Settings) — checked before any decode or paid call"
        );
    }
    Ok(())
}

/// Closed-set CLI values are refused at the door (L10-10): the server used
/// to reject an unknown tier only AFTER the decode/resize/encode work.
fn require_choice(flag: &str, value: &str, allowed: &[&str]) -> Result<()> {
    if allowed.contains(&value) {
        return Ok(());
    }
    anyhow::bail!("{flag} must be one of {} (got {value:?})", allowed.join("|"))
}

/// The two TASTE dials, resolved from `analyze`/`auto`'s flags — ONE place, so
/// the two single-photo commands can never diverge (R23-3).
///
/// `--style` omitted falls back to the configured `AUTOSHADE_STYLE_STRENGTH`, as
/// it always has. `--strength` omitted is the SHIPPED default (0.65), not the
/// calibration point: `autoshade analyze` and a double-clicked GUI must develop
/// the same photo the same way when neither is told otherwise.
fn analyze_request(
    style: Option<f32>,
    strength: Option<f32>,
    adherence: Option<f32>,
    deep: bool,
    reference_image: bool,
    embed: autoshade::library::EmbeddingSwitch,
    cfg: &Config,
) -> GradeRequest {
    GradeRequest {
        // The caller sets the guide, resolved from --guide and --guidance
        // (`Guide::resolve`); kept out of the arguments like `guidance`.
        guide: pipeline::Guide::default(),
        style: style.unwrap_or(cfg.style_strength),
        // B1: the reference PHOTO is opt-in on every surface, and this is the
        // non-GUI half of that opt-in (the GUI has had its checkbox since
        // R23-2). Flag OR standing preference — either is the user asking, and
        // neither is a default: with both absent this is `false`, which is what
        // keeps the CLI byte-for-byte the text-reference path it has always
        // been. What the rewritten test below still protects is the rule that
        // matters: a photograph is never sent because nobody said not to.
        send_reference_image: reference_image || cfg.send_reference_image,
        strength: GradeStrength::from_optional(strength),
        adherence: adherence.map(DirectionAdherence::new).unwrap_or_default(),
        // The sidecar switch travels WITH the request instead of being read
        // back out of the process environment several frames down (see
        // `library::EmbeddingSwitch`).
        embed,
        // R23-4: opt-in per invocation, and per invocation only — `batch`
        // builds its request through `GradeRequest::with_style`, which has no
        // way to reach this flag.
        think: deep,
    }
}

fn analyze_cmd(raw: &Path, out: Option<PathBuf>, guidance: Option<String>, req: GradeRequest) -> Result<()> {
    let cfg = Config::load();
    if let Some(o) = &out {
        // Full preflight BEFORE the paid propose+verify (L09#1) — an `-o`
        // pointing at a directory used to bill first and bail at
        // write_recipe, losing the recipe entirely. write_recipe keeps its
        // own idempotent checks for the canonical (out = None) branch.
        pipeline::preflight_out(o, raw)?;
    }
    // CLI analyze always proposes from the original (base = None); the refine /
    // "adjust current edit" path is a web-UI affordance. judge = true: an
    // explicitly invoked single-photo analyze gets the visual closed loop
    // (batch passes false — spend never multiplies silently).
    let (recipe, verdict, notes) =
        pipeline::produce_develop(raw, None, &cfg, true, guidance.as_deref(), None, req, true, autoshade::diag::stderr())?;
    // Remember whether -o redirected the recipe. `-o` POINTING AT the
    // canonical path IS a canonical write — out.is_some() alone let that
    // spelling skip the backup gate.
    let redirected =
        out.as_ref().is_some_and(|o| !same_path(o, &autoshade::store::recipe_target(raw)));

    println!("\n--- proposed recipe ---");
    println!("{}", serde_json::to_string_pretty(&recipe)?);
    println!("\n--- verdict: {:?} ---", verdict.decision);
    for reason in &verdict.reasons {
        println!("  - {reason}");
    }
    // A non-Accept CONTROLS verdict may not auto-save (user decision): the
    // verifier itself judged the result not ready, so the canonical develop
    // stays untouched. A stated-look develop is delivered whatever its check
    // says — the verdict rides its rationale (`lands_whatever_the_verdict`).
    // A redirected -o is an explicit destination that never touches the
    // develop — it still writes, whatever the verdict.
    if !redirected
        && verdict.decision != autoshade::advisor::Decision::Accept
        && !pipeline::lands_whatever_the_verdict(&notes)
    {
        println!("\nNOT saved: verdict {:?} — a non-Accept verdict never auto-saves.", verdict.decision);
        println!("  keep it anyway: save the JSON above to a file and render it via  autoshade apply,");
        println!("  or steer with  --guidance \"…\"  and re-run analyze.");
        return Ok(());
    }
    // The v<N> backup gate (store.rs "any surface" contract): a programmatic
    // canonical overwrite snapshots an existing explicit save first and is
    // REFUSED when the snapshot fails — the GUI and web already do this; the
    // CLI used to overwrite ungated. A redirected -o write leaves the
    // canonical develop untouched and needs no gate.
    let save = || -> Result<()> {
    if !redirected
        && let Err(e) = autoshade::store::backup_saved_develop(raw, Some(&recipe))
    {
        anyhow::bail!("refusing to overwrite the saved develop: backing it up failed ({e})");
    }
    // The canonical develop publishes as ONE single-generation commit, the
    // save's (2026-10-26): recipe and strip record together, retiring any
    // projection an earlier build kept. No .xmp is written — that is the
    // explicit `export-xmp`. A redirected -o never touches the develop.
    let recipe_path = if redirected {
        write_recipe(raw, &recipe, out, autoshade::diag::stderr())?
    } else {
        pipeline::commit_analyzed_develop(raw, &recipe, autoshade::diag::stderr())?;
        autoshade::store::recipe_target(raw)
    };
    println!("\nrecipe -> {}", recipe_path.display());
    if redirected {
        // Post-store, ./out is only a legacy read fallback — the place the
        // GUI/web actually restore from is the photo's develop dir, so the
        // hint must name THAT path or following it does nothing.
        println!(
            "  (the GUI/web restore from {} — copy the recipe there to make them see it)",
            autoshade::store::develop_dir(raw).display()
        );
    }
    if decode::is_raw(raw) {
        println!("  (for Lightroom: autoshade export-xmp {} --beside)", raw.display());
    }
    Ok(())
    };

    if redirected {
        save()
    } else {
        autoshade::store::with_develop_lock(
            raw,
            autoshade::store::DevelopLockMode::Wait,
            save,
        )
    }
}

/// The CLI's DELIVERY options, from the one knob the CLI exposes.
///
/// R29 Batch-2. The engine has carried [`render::ExportOpts`] since the gap
/// batches and the desktop Export panel has driven all five of its fields for
/// as long; the CLI passed `None` at every one of its four render sites, so the
/// only way to hand somebody a 2048 px JPEG was to render at full sensor
/// resolution and resize the result in another program — which is what the
/// README's own showcase footnote had to admit.
///
/// **A FLAG, not a recipe field** (user ruling, 2026-08-20). A delivery size is
/// a property of one export, not of the develop: the same recipe legitimately
/// produces a 61 MP master and a 2048 px web copy, and writing the size into
/// `recipe.json` would make those two the same photograph edited two ways.
/// Nothing about the schema moves for this batch.
///
/// `0` is FULL RESOLUTION, not "resize to nothing" — the same spelling the
/// GUI's Export panel uses (`exp_long_edge == 0` → `long_edge: None`,
/// `src/bin/gui/export.rs:445`) and what the engine already does with it
/// (`render::render_to_file`'s `le > 0` guard, `src/render.rs:1560`). The two
/// surfaces must not disagree about what the same number means, so the CLI
/// folds it to `None` HERE rather than leaving one surface's zero to be
/// absorbed by a guard three modules down.
///
/// Every other field stays at its default: this batch adds a size, not a
/// delivery panel, and a flag that silently also moved JPEG quality or the
/// colour space would be a second change wearing the first one's name.
fn export_opts(long_edge: Option<u32>) -> Option<render::ExportOpts> {
    let le = long_edge.filter(|n| *n > 0)?;
    Some(render::ExportOpts { long_edge: Some(le), ..Default::default() })
}

/// Read a recipe FILE, whichever of its two formats it is: the JSON `analyze`
/// writes, or a Lightroom / Camera Raw `.xmp` sidecar.
///
/// The format is DETECTED rather than assumed, and that is the whole point. A
/// sidecar is the artefact this engine spends most of its arithmetic learning
/// to read, and the CLI was the one front end that could not render one: the
/// desktop app and the web UI both reach `xmp::xmp_to_recipe_for_photo` when
/// they open a photo that has a sidecar, while `apply` demanded JSON and
/// answered a parse error.
///
/// Photo-aware, because a sidecar's crop and mask geometry are decoded in the
/// frame the DOCUMENT declares and then moved into the frame this engine
/// renders — that turn needs the photograph. The importer also stamps
/// `coord_era`, so `migrate_recipe_coord_frame` stays inert on this path
/// instead of turning the same numbers a second time.
fn read_recipe_at(recipe_path: &Path, raw: &Path) -> Result<EditRecipe> {
    let text = autoshade::store::read_text_capped(recipe_path, autoshade::store::MAX_STORE_JSON)
        .with_context(|| format!("read recipe {}", recipe_path.display()))?;
    if recipe_path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xmp")) {
        let mut r = autoshade::xmp::xmp_to_recipe_for_photo(&text, raw);
        // The photograph's lens profile, read through the document's own
        // switch — the stamp the desktop app makes when it opens this photo
        // with this sidecar. Without it a `LensProfileEnable="1"` document
        // rendered here in the uncorrected frame while the app and Lightroom
        // rendered it corrected: one sidecar, two geometries.
        r.lens_profile = pipeline::fresh_lens_profile_for_sidecar(raw, Some(&text));
        // …and its as-shot white, the app's import stamp too: a sidecar's
        // Temperature and Tint are moves from it, and without it this render
        // moved them from the legacy 5500 K anchor instead.
        if r.as_shot_k.is_none() {
            (r.as_shot_k, r.as_shot_tint) = pipeline::fresh_as_shot_wb(raw);
        }
        return Ok(r);
    }
    let mut r: EditRecipe = serde_json::from_str(&text)
        .with_context(|| format!("parse recipe {}", recipe_path.display()))?;
    // A recipe FILE may be an older build's, and one that names no
    // `mask_wb_era` states its masks' Temp and Tint on that build's weaker
    // scale (2026-11-19): carried over here, where the file is read, so
    // `apply` renders it as the build that wrote it did. The .xmp arm above
    // is a sidecar's own numbers and is not touched.
    pipeline::convert_legacy_masks(raw, &mut r);
    Ok(r)
}

/// `export-xmp`: the saved develop, through the pipeline's export doors. The
/// merge note and the loss lines go to stderr from the builder, as for every
/// export; this prints where the file landed.
fn export_xmp_cmd(raw: &Path, out: Option<&Path>, beside: bool, force: bool) -> Result<()> {
    let recipe = pipeline::saved_develop_for_xmp_export(raw)?;
    let path = if beside {
        match pipeline::export_xmp_beside(raw, &recipe, force, autoshade::diag::stderr()) {
            Ok(x) => x.path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => anyhow::bail!(
                "an .xmp already sits beside {} — pass --force to replace it (it is merged, \
                 not discarded: what this app does not model in it is kept)",
                raw.display()
            ),
            Err(e) => return Err(e.into()),
        }
    } else {
        let to = out.map_or_else(|| default_out_xmp(raw), Path::to_path_buf);
        pipeline::guard_readonly(&to, raw)?;
        ensure_parent(&to)?;
        pipeline::write_xmp_at(to, &recipe, &autoshade::diag::photo(raw))?.0
    };
    println!("xmp    -> {}", path.display());
    Ok(())
}

/// `<delivery root>/<stem>.xmp`: the name Lightroom pairs with the photo, so
/// copying the file beside the RAW needs no rename.
fn default_out_xmp(raw: &Path) -> std::path::PathBuf {
    autoshade::config::delivery_root().join(format!("{}.xmp", stem(raw)))
}

fn apply_cmd(raw: &Path, recipe_path: &Path, out: &Path, long_edge: Option<u32>) -> Result<()> {
    let mut recipe: EditRecipe = read_recipe_at(recipe_path, raw)?;
    // What the .xmp the user named could not carry (R27 L-07): said on the
    // file the user asked for, the one import this command makes.
    if recipe_path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xmp"))
        && let Ok(text) = pipeline::read_xmp_file(recipe_path)
        && let Some(m) = xmp_import_note(raw, recipe_path, &text)
    {
        eprintln!("⚠ {m}");
    }
    // Store-written recipes reference their rasters by bare file name — anchor
    // them to the recipe's own directory (legacy cwd-relative refs untouched).
    if let Some(base) = recipe_path.parent() {
        autoshade::store::resolve_mask_paths(&mut recipe, base);
    }
    // A recipe FILE may predate the coordinate-frame era, so its crop and
    // masks may be drawn against the sensor frame of a rotated RAW. Migrated
    // HERE, where the file is read — `render_source_checked` below is the
    // shared render funnel and also serves recipes that arrived from a
    // browser (already display-frame), which must never be turned.
    match pipeline::migrate_recipe_coord_frame(raw, &mut recipe) {
        Ok(Some(c)) => println!("note: {}", pipeline::coord_migration_note(c)),
        Err(e) => println!("note: {}", pipeline::coord_migration_failure_note(&e.to_string())),
        Ok(None) => {}
    }
    // Untrusted input, like any other recipe source: an enormous finite
    // exposure (hand-edited JSON) otherwise reaches powf unbounded.
    let dropped = recipe.clamp();
    if !dropped.is_empty() {
        // describe(): only the non-zero losses — a curve-only truncation used
        // to print "0 mask(s) and 0 mask component(s)" (16-lane scan L16).
        eprintln!(
            "warning: importing {} discarded {}",
            recipe_path.display(),
            dropped.describe()
        );
    }
    // The guard FIRST: a refused -o must not pay a RAW decode for the repair
    // below, nor print a disclosure for a render that never runs.
    pipeline::guard_readonly(out, raw)?;
    // The deliverable-format refusal joins it (L10-11, mirroring auto_cmd):
    // `apply -o x.xyz` used to render minutes of full-resolution pixels and
    // only then learn nothing can encode them.
    image::ImageFormat::from_path(out)
        .with_context(|| format!("unsupported output format {}", out.display()))?;
    // Render from the SAME source every other deliverable uses (auto_cmd,
    // serve, the GUI batch): a saved heal/clone or generative master IS this
    // develop's source, and a recorded master that cannot be honoured refuses
    // with the remedy — `apply` was the one surface that rendered the
    // untouched RAW, silently dropping every baked pixel edit while
    // reporting success. The funnel repairs a washed pre-era curve (after its
    // generated strip) and hands the disclosure back, so the note prints
    // exactly when a repaired curve reaches pixels — the advisory peek this
    // replaces re-ran read_pixel_source for the same answer, doubling its
    // stderr warnings and its .bak recovery on the very path that refuses.
    let (src, relook) = autoshade::store::render_source_checked(raw, &mut recipe)
        .map_err(|m| anyhow::anyhow!(m))?;
    if let Some(note) = relook {
        println!("note: {note}");
    }
    if src != raw {
        println!("  (rendering the saved pixel master {})", src.display());
    }
    // AFTER the master check: a refused apply must not leave a freshly
    // created, empty output directory behind.
    ensure_parent(out)?;
    // AI masks are resolved HERE — at develop time, immediately before the
    // render that needs them — not at import. Importing a Lightroom library
    // must not spawn a segmentation model run per photo, and a re-render costs
    // nothing because the alpha is cached in the photo's develop dir
    // (`segment::resolve_ai_masks`). A failure leaves the mask carried and
    // inert, and says so; it never fails the develop.
    //
    // BOTH paths, and they are different things (R28 Batch-3, adjudication
    // F1-C): `raw` is the photo the cache is keyed and homed on, `src` is the
    // pixels the render below will use — a baked retouch master when one is
    // recorded. This site used to pass `src` for both, so a photo with a saved
    // master keyed its alpha on the master's path and looked for the cache in a
    // develop directory belonging to no photo.
    // The face and eye masks a proposal asked for are outlined in the same
    // step (`face::resolve_face_masks`: cached beside the develop; a mask with
    // no face to stand on is taken out and named) — the one step every develop
    // surface shares (`pipeline::resolve_develop_masks`).
    let pipeline::DevelopMasks { ai, faces } =
        pipeline::resolve_develop_masks(&Config::load(), raw, &src, &mut recipe);
    if let Some(line) = ai.describe() {
        println!("ai mask : {line}");
    }
    if let Some(line) = faces.describe() {
        println!("face mask: {line}");
    }
    println!("rendering {} with {} ...", raw.display(), recipe_path.display());
    // The delivery size, if one was asked for. The develop above and the render
    // below are unchanged by it — `render_to_file` resizes the FINISHED pixels
    // as its last stage — so `--long-edge` never buys a different look, only a
    // different file size.
    let export = export_opts(long_edge);
    let (w, h) =
        render::render_to_file(&src, &recipe, out, None, export.as_ref(), autoshade::diag::stderr())?;
    println!("render -> {} ({} x {})", out.display(), w, h);
    Ok(())
}

#[allow(clippy::too_many_arguments)] // one clap subcommand's own flag set
fn auto_cmd(
    raw: &Path,
    out: Option<PathBuf>,
    guidance: Option<String>,
    guide: pipeline::Guide,
    style: Option<f32>,
    strength: Option<f32>,
    adherence: Option<f32>,
    deep: bool,
    reference_image: bool,
    denoise: bool,
    denoise_strength: Option<f32>,
    denoise_model: Option<String>,
    long_edge: Option<u32>,
    embed: autoshade::library::EmbeddingSwitch,
) -> Result<()> {
    let cfg = Config::load();
    // Validate the render target BEFORE the PAID AI call (and before touching
    // the saved develop): the old comment CLAIMED this, but only the
    // read-only guard was hoisted — the directory refusal and the parent
    // creation still ran post-pay, and an ensure_parent failure lost the
    // billed analysis with nothing saved (L09#1). The deliverable-format
    // refusal is hoisted too, mirroring render_to_file's own post-pay
    // check: `auto -o x.xyz` used to pay, save the develop, then fail the
    // render (refuse-not-degrade for deliverables).
    // Default to a 16-bit TIFF master (highest fidelity); pass -o foo.jpg for a
    // smaller 8-bit file.
    let out = out.unwrap_or_else(|| default_out(raw, "developed", "tif"));
    pipeline::preflight_out(&out, raw)?;
    image::ImageFormat::from_path(&out)
        .with_context(|| format!("unsupported output format {}", out.display()))?;
    // Resolved BEFORE the paid call so the banner below can say what is coming
    // (it also costs nothing and cannot fail).
    let export = export_opts(long_edge);
    let req = GradeRequest { guide, ..analyze_request(style, strength, adherence, deep, reference_image, embed, &cfg) };
    // judge = true: `auto` is the explicit one-shot develop of ONE photo —
    // same interactive class as analyze (batch passes false).
    let (recipe, verdict, notes) =
        pipeline::produce_develop(raw, None, &cfg, true, guidance.as_deref(), None, req, true, autoshade::diag::stderr())?;
    // A stated-look develop is delivered whatever its check says; a controls
    // answer saves only on Accept.
    let accepted =
        verdict.decision == autoshade::advisor::Decision::Accept || pipeline::lands_whatever_the_verdict(&notes);
    // Opt-in AI denoise runs inside the render — on the sensor mosaic for a
    // RAW, before demosaic; on the developed pixels for a baked source. An
    // absent strength is the default of that path.
    let mut dn = denoise
        .then(|| {
            denoise::DenoiseOpts::from_config(
                &cfg,
                denoise_model,
                denoise_strength.unwrap_or(denoise::default_strength_for(raw)),
            )
        });
    println!(
        "verdict: {:?}; rendering {} ({}){} ...",
        verdict.decision,
        // The SIZE, honestly: this banner said "full-resolution" unconditionally,
        // and with `--long-edge` in the parser that sentence would have been
        // false for exactly the runs that asked for something else. The develop
        // still runs at full resolution — only the delivered file is bounded —
        // and "at most" is the truth for a frame already smaller than the cap,
        // which `render_to_file` saves untouched rather than upscaling.
        match export.and_then(|o| o.long_edge) {
            Some(le) => format!("to at most {le} px on the long edge"),
            None => "full-resolution".to_string(),
        },
        // Bit depth follows the chosen extension — claiming "16-bit" for a
        // requested .jpg was a lie the line above explicitly disclaims.
        // LOWERCASED first: the renderer matches the extension
        // case-insensitively, so `-o shot.JPG` encoded an 8-bit JPEG while
        // this banner announced a 16-bit TIFF — the one line the photographer
        // reads to know what they are getting.
        match out
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref()
        {
            Some("jpg" | "jpeg") => "8-bit JPEG",
            Some("png") => "16-bit PNG",
            _ => "16-bit TIFF",
        },
        if denoise { " with AI denoise" } else { "" }
    );
    // Render from the SAME source the GUI and web use: a saved heal/clone or
    // generative master IS this develop's source (store::render_source_checked, which
    // also strips calibration for a generated master). Rendering the
    // untouched RAW silently dropped every baked pixel edit and produced a
    // file that disagreed with what reopening the photo shows.
    let mut render_recipe = recipe.clone();
    // ONE lock across the persistence compound — the gate, the recipe commit
    // AND the render-source capture. Each store call locks internally, but
    // separately: another process's save could land between the gate and the
    // write (overwritten unversioned), and the source could change under the
    // multi-minute render. The render itself runs OUTSIDE, on the source
    // captured here.
    // DELIVERABLE: a recorded master that cannot be honoured refuses with the
    // remedy instead of silently rendering the un-retouched RAW (A6).
    let (src, relook) = autoshade::store::with_develop_lock(
        raw,
        autoshade::store::DevelopLockMode::Wait,
        || -> Result<_> {
            if accepted {
                // Same backup gate as analyze: `auto` is a programmatic
                // canonical writer.
                if let Err(e) = autoshade::store::backup_saved_develop(raw, Some(&recipe)) {
                    anyhow::bail!(
                        "refusing to overwrite the saved develop: backing it up failed ({e})"
                    );
                }
            }
            // Recipe and strip record in ONE generation — the save's commit,
            // shared with `analyze` (2026-10-26). No .xmp is written.
            if accepted {
                pipeline::commit_analyzed_develop(raw, &recipe, autoshade::diag::stderr())?;
            }
            let (src, relook) = autoshade::store::render_source_checked(raw, &mut render_recipe)
                .map_err(|m| anyhow::anyhow!(m))?;
            Ok((src, relook))
        },
    )?;
    if let Some(note) = relook {
        // Normally None — produce_recipe already repaired through
        // saved_recipe_snapshot — but a recipe that slipped past still gets
        // its disclosure.
        println!("note: {note}");
    }
    if src != raw {
        println!("  (rendering the saved pixel master {})", src.display());
        // The desktop app's ◈ denoised card IS denoised pixels: a second
        // pass over them only smears what the first kept (the GUI's export
        // sits it out the same way).
        if dn.is_some() && autoshade::store::active_card_is_denoised(raw) {
            dn = None;
            println!("  (this saved card is already AI-denoised — --denoise sits out)");
        }
    }
    // Same develop-time resolution as `apply` (see there, including the
    // photo-vs-pixels split). `render_recipe` is the render's own copy, so the
    // resolved raster paths never reach the saved recipe from here — the cache
    // is keyed by the photo, the intent and the frame, so the next develop
    // finds the same file anyway.
    let pipeline::DevelopMasks { ai, faces } =
        pipeline::resolve_develop_masks(&cfg, raw, &src, &mut render_recipe);
    if let Some(line) = ai.describe() {
        println!("ai mask : {line}");
    }
    if let Some(line) = faces.describe() {
        println!("face mask: {line}");
    }
    let (w, h) = render::render_to_file(
        &src,
        &render_recipe,
        &out,
        dn.as_ref(),
        export.as_ref(),
        autoshade::diag::stderr(),
    )?;
    println!("render -> {} ({} x {})", out.display(), w, h);
    if !accepted {
        // A non-Accept verdict may not auto-save (user decision): the render
        // above is this command's explicit deliverable, but the develop stays
        // untouched. Print the recipe so nothing is lost.
        println!("develop NOT saved: verdict {:?} — a non-Accept verdict never auto-saves.", verdict.decision);
        println!("--- proposed recipe (render it again via  autoshade apply) ---");
        println!("{}", serde_json::to_string_pretty(&recipe)?);
    } else {
        println!("recipe -> {}", autoshade::store::recipe_target(raw).display());
    }
    Ok(())
}

/// Merge several frames of one scene into one master.
///
/// Every frame is developed or loaded at the SAME size before anything else,
/// and a frame that comes out a different size is refused by name rather than
/// resized to fit: two frames of different dimensions are two different
/// framings, and silently scaling one onto the other would hand the aligner a
/// zoom it would faithfully solve for.
fn stack_cmd(
    inputs: &[PathBuf],
    kind: &str,
    out: Option<PathBuf>,
    no_align: bool,
    long_edge: Option<u32>,
) -> Result<()> {
    let kind = StackKind::from_store_str(kind).with_context(|| {
        let all: Vec<&str> = StackKind::ALL.iter().map(|k| k.store_str()).collect();
        format!("unknown stack kind `{kind}` — expected one of {}", all.join(", "))
    })?;
    let out = out.unwrap_or_else(|| default_out(&inputs[0], "stacked", "tif"));
    for f in inputs {
        pipeline::guard_readonly(&out, f)?;
    }
    ensure_parent(&out)?;
    let opts = MergeOptions {
        kind,
        align: (!no_align).then_some(autoshade::stack::align::AlignParams::DEFAULT),
    };
    println!("stacking {} frames ({}) ...", inputs.len(), kind.store_str());
    // The loading, the merge and the master are `stack::stack_files` — the one
    // path the GUI's stack worker takes too. What is left here is the report.
    // Every RAW frame through the reference photo's own base (v1.17.0).
    let part = pipeline::photo_base_part(&inputs[0]);
    let done =
        autoshade::stack::stack_files(inputs, &part, &opts, long_edge.filter(|e| *e > 0), &out)?;
    let (merged, w, h) = (&done.merged, done.width, done.height);
    for (k, (ev, px)) in merged.exposures.iter().zip(&merged.travel).enumerate() {
        println!("  frame {}: {ev:+.2} EV, aligned by {px:.1} px", k + 1);
    }
    if merged.uncovered > 0.0 {
        println!("  {:.2}% of the frame was outside at least one source", 100.0 * merged.uncovered);
    }
    if merged.headroom_ev > 0.0 {
        println!(
            "  recovered {:.2} EV above the first frame's white — saved as HDRMaxValue",
            merged.headroom_ev
        );
    }
    println!("stacked -> {} ({} x {})", out.display(), w, h);
    if merged.headroom_ev > 0.0 {
        let recipe = EditRecipe { hdr_edit: true, hdr_max_ev: merged.headroom_ev, ..Default::default() };
        let rp = write_recipe(
            &inputs[0],
            &recipe,
            Some(default_out(&out, "recipe", "json")),
            autoshade::diag::stderr(),
        )?;
        println!("recipe -> {} (HDR mode on, so the SDR rendition sliders mean something)", rp.display());
    }
    Ok(())
}

/// Standalone AI denoise: RAW → neutral-developed denoised master, or a baked
/// PNG/TIFF/JPEG → denoised copy. Always writes to ./out (library read-only).
///
/// **No `--long-edge` here, and the reason is not "we forgot"** (R29 Batch-2).
/// Two independent ones, either sufficient:
///
/// * This output is a MASTER, not a deliverable — its whole purpose is to be
///   the source of a later develop (`apply`/`auto` read it back through
///   `store::render_source_checked`). Delivering it at 2048 px would hand the
///   next develop a downscaled source and quietly cap every export made from
///   it, which is the opposite of what a master is for.
/// * Only the RAW arm below goes through `render_to_file` at all; the baked arm
///   calls `denoise::denoise_active`, which has no delivery pipeline. A flag on
///   this command would resize `.arw` inputs and silently ignore `.png` ones —
///   one flag with two behaviours decided by a file extension.
///
/// The route for a small denoised deliverable is the honest one: denoise to a
/// master, then `apply … --long-edge N` from it.
fn denoise_cmd(
    input: &Path,
    out: Option<PathBuf>,
    strength: Option<f32>,
    model: Option<String>,
) -> Result<()> {
    let cfg = Config::load();
    let out = out.unwrap_or_else(|| default_out(input, "denoised", "tif"));
    pipeline::guard_readonly(&out, input)?;
    ensure_parent(&out)?;
    let opts = denoise::DenoiseOpts::from_config(
        &cfg,
        model,
        strength.unwrap_or(denoise::default_strength_for(input)),
    );
    if decode::is_raw(input) {
        println!("denoising RAW {} (on the sensor mosaic, then its base develop) ...", input.display());
        // The master is developed through the photo's own base part (v1.17.0,
        // `render::base_develop`): a card over it runs no profile stage.
        let part = pipeline::photo_base_part(input);
        let (w, h) = render::render_master_to_file(input, &part, &out, Some(&opts), autoshade::diag::stderr())?;
        println!("denoised -> {} ({} x {})", out.display(), w, h);
    } else {
        println!("denoising image {} ...", input.display());
        // denoise_active routes baked sources through the oriented
        // load_image working copy — the direct denoise_file path let OpenCV
        // ignore EXIF rotation and drop the tag (permanently sideways out).
        // A baked source is its own pixels; no base part applies to it.
        denoise::denoise_active(&opts, input, &render::BasePart::default(), &out)?;
        println!("denoised -> {}", out.display());
    }
    Ok(())
}

/// What `match` fits, and the calibration composed into its solve — one rule
/// with the desktop app's reverse fit (`src/bin/gui/actions.rs`, where the
/// source and its ◈/▦ negative pick the frame). Every arm composes; nothing
/// is stamped on after the solve, so the residual and the judge describe the
/// render the recipe delivers.
///
/// - A RAW is fitted on `pipeline::fit_source`, a neutral develop of its
///   sensor frame with the photo's calibration composed (the camera's
///   embedded rendition used to be this command's source, and the structural
///   reading the CLI and the app are judged by disagreed across the mode
///   threshold on a real pair; see `fit_source`). It stays the RAW's own
///   frame even when the app has recorded a retouch master for the photo:
///   the publish in `match_cmd` writes the RAW's saved develop and its
///   Lightroom sidecar and CLEARS that link, so what renders afterwards is
///   the RAW, and the fit must describe it.
/// - A master `denoise` or `stack` wrote, named with `--negative`, is fitted
///   on its own pixels under its RAW's calibration, exactly as the app fits a
///   ◈ Denoised or ▦ Stacked card (v1.6.2). Fitted bare, the reference pair's
///   denoised master read its sky at a structural divergence of 0.716 against
///   0.649 from the RAW, crossed the 0.65 zone line into the bounded solver,
///   and rendered without the lens profile.
/// - Any other baked file is fitted on its own pixels under the calibration
///   its OWN saved develop carries (`pipeline::fit_calibration`, the app's
///   rule for a baked source) — none for a file nothing has calibrated, which
///   is then fitted as it stands. This arm used to solve with no calibration
///   and stamp the saved one on afterwards (2026-09-26): once a `--negative`
///   fit had saved the RAW's calibration with its master, a later fit of that
///   master without the flag shipped a camera curve its solve had never seen,
///   and on a real three-frame stack the render came out 50–60 codes per
///   channel brighter than the target.
fn match_source(raw: &Path, negative: Option<&Path>) -> Result<(render::Plate, EditRecipe)> {
    if decode::is_raw(raw) {
        if let Some(n) = negative {
            anyhow::bail!(
                "--negative {} is for a baked master; {} is a RAW and is its own negative",
                n.display(),
                raw.display()
            );
        }
        return pipeline::fit_source(raw);
    }
    if let Some(neg) = negative {
        if !decode::is_raw(neg) {
            anyhow::bail!(
                "--negative must name the RAW this master was made from; {} is not a RAW",
                neg.display()
            );
        }
        println!("  (a master of {}: its calibration composes into the solve)", neg.display());
        let base = pipeline::calibration_recipe(pipeline::fit_calibration(neg));
        let pixels = render::source_pixels(raw, Some(pipeline::FIT_SOURCE_EDGE))?;
        return Ok((pipeline::fit_source_baked(raw, pixels, &base)?, base));
    }
    pipeline::fit_source(raw)
}

/// The five values `match` fits with: a `--level` step's row of
/// [`fit::FitLevel::settings`], else the individual flags (clap refuses the
/// two together).
#[derive(Debug, PartialEq)]
struct MatchKnobs {
    zoned: bool,
    regions: usize,
    ai_judge: bool,
    deep: bool,
    strength: Option<f32>,
}

fn match_knobs(
    level: Option<fit::FitLevel>,
    zoned: bool,
    regions: usize,
    ai_judge: bool,
    deep: bool,
    strength: Option<f32>,
) -> MatchKnobs {
    match level {
        Some(l) => {
            let s = l.settings();
            MatchKnobs { zoned: s.zoned, regions: s.regions, ai_judge: s.ai_judge, deep: s.deep, strength: Some(s.strength) }
        }
        // --deep IS the review, iterated: asking for the loop without the
        // reviewer is not a configuration, it is a typo.
        None => MatchKnobs { zoned, regions, ai_judge: ai_judge || deep, deep, strength },
    }
}

/// Reverse-fit: solve for the EditRecipe that maps `raw`'s look onto `target`'s
/// (the same frame, differently developed — e.g. the reimagine output). The
/// deliverables are parametric (recipe JSON + XMP + optional full-res render),
/// so the low-res generative experiment becomes a real, adjustable develop.
#[allow(clippy::too_many_arguments)] // one flag per CLI switch; a struct would just rename them
fn match_cmd(
    raw: &Path,
    target: &Path,
    render_full: bool,
    zoned: bool,
    regions: usize,
    style_prompt: bool,
    ai_judge: bool,
    deep: bool,
    strength: Option<f32>,
    plug_ins: bool,
    out: Option<PathBuf>,
    negative: Option<PathBuf>,
) -> Result<()> {
    if !(autoshade::fit_zoned::semantic::DEFAULT_SEMANTIC_REGIONS..=autoshade::fit_zoned::semantic::MAX_SEMANTIC_REGIONS).contains(&regions) {
        anyhow::bail!(
            "--regions must be between {} and {}",
            autoshade::fit_zoned::semantic::DEFAULT_SEMANTIC_REGIONS,
            autoshade::fit_zoned::semantic::MAX_SEMANTIC_REGIONS,
        );
    }
    // BEFORE any fitting/segmentation is paid for: `-o` naming the store's
    // XMP slot would put recipe JSON where the readers expect an older
    // build's XMP (16-lane scan L09 found the collision when this command
    // still wrote that file too).
    if decode::is_raw(raw)
        && let Some(o) = out.as_deref()
        && same_path(o, &pipeline::xmp_target(raw))
    {
        anyhow::bail!(
            "-o names this photo's stored XMP ({}) — choose a different output path",
            o.display()
        );
    }
    // The source frame and the calibration composed into the solve — one
    // rule with the desktop app's fit (`match_source`).
    let (mut src, fit_base) = match_source(raw, negative.as_deref())?;
    // THE raw-vs-baked dispatch (R22-1). The target is a finished rendition
    // of this frame — usually a baked file, but "another RAW you developed
    // elsewhere" is a legitimate reference and `decode::load_image` refuses a
    // RAW by name, so it went through this one branch (R23-6, matching the
    // desktop app's reference picker). The cap is comfortably above both
    // consumers (the fit analyses at 384, the judge at 1024) and preserves
    // aspect, which the same-frame check reads.
    const MATCH_REF_EDGE: u32 = 2048;
    let tgt = autoshade::render::source_pixels(target, Some(MATCH_REF_EDGE))?;
    if decode::is_raw(target) {
        // Said out loud, because it is the one way this entry can mislead: a
        // RAW carries no look of its own here. `source_pixels` develops it
        // NEUTRALLY — its sidecar, its Lightroom edits and its develop store
        // are not read — so what is being matched is the camera-neutral
        // render, not "how that photo looks in your catalogue".
        println!(
            "  note: {} is a RAW — it is developed NEUTRALLY as the reference; \
             its own develop settings are not read",
            target.display()
        );
    }
    // The source in the target's frame (`pipeline::fit_target`): the target
    // measured against the source as shot and as its lens profile corrects
    // it, and the source put in the frame the target was exported in. The
    // target itself is paired, judged and described as it was exported.
    let mut fit_base = fit_base;
    let fitted_target =
        pipeline::fit_target(&mut src, decode::is_raw(raw).then_some(raw), &tgt, &mut fit_base)?;
    // The plug-ins as the window's fit has them: the photo's own, and with
    // `--plug-ins` those the fit may switch on by itself.
    fit_base.modules = pipeline::photo_plug_ins(raw);
    let offered = if plug_ins { autoshade::custom::plug_ins() } else { Vec::new() };
    let fit_tgt = &fitted_target.image;
    println!("reverse-fitting {} onto the look of {} …", raw.display(), target.display());
    // 完全自动 (user ruling 2026-08-26): every fit may consult the local DIFT
    // sidecar — the fit's own D gate decides IF (content-divergent pairs
    // only), first-run weight download included. Failures degrade into the
    // rationale, never fail the fit.
    let corr = autoshade::correspond::fit_provider(
        autoshade::correspond::CorrespondOpts::from_config(&Config::load()),
    );
    let fit_options = fit::FitOptions { strength: autoshade::recipe::GradeStrength::from_optional(strength), provider: Some(&corr) };
    println!("  reverse-fit strength: {:.0}%", fit_options.strength.get() * 100.0);
    // ONE fit, the shared sequence (`pipeline::run_fit`). Zoned, the sky mask
    // lands at the GUI's convention (the photo's develop dir, a FRESH claimed
    // `mask-zone-sky*.png` per run — see store::claim_raster: rewriting one
    // fixed name in place left the still-live saved recipe pointing at
    // replaced bytes whenever the canonical write below failed); the GUI shows
    // that raster because the canonical recipe written below REFERENCES this
    // path (masks are attached by reference, never found by filename), so the
    // two must be written together. No pre-fit snapshot: claimed unique
    // rasters mean the fit touches nothing the saved develop references, and
    // the canonical write below gates immediately before writing.
    let run_fit = |seg_on: bool| -> Result<fit::FitReport> {
        let seg = autoshade::segment::SegmentOpts::from_config(&Config::load(), "sky");
        if seg_on {
            println!(
                "  zoned: global -> semantic regions or native luminance ranges -> spatial tiles"
            );
        }
        pipeline::run_fit(&pipeline::FitRun {
            plate: &src,
            target: &fitted_target,
            base: &fit_base,
            options: fit_options,
            offered: &offered,
            zoned: seg_on.then_some(pipeline::ZonedRun { photo: raw, seg: &seg, regions }),
            reread: Some(raw),
            sink: autoshade::diag::stderr(),
        })
        .map(|(r, _claimed)| r)
    };
    let mut rep = run_fit(zoned)?;
    // The solver and the pairing scale, said out loud before any number is
    // printed off them: the mode decides whether white balance, channel
    // curves and the paired estimators exist at all.
    {
        let d = |r: Option<fit::Divergence>| {
            r.map_or_else(|| "unmeasured".to_string(), |r| format!("{:.3}", r.d))
        };
        println!(
            "  solver: {} · paired at {} scale (D {} at pixel scale, {} at layout scale)",
            match rep.mode {
                fit::FitMode::Atmosphere => "Atmosphere (bounded robust controls)",
                fit::FitMode::Full => "full solve",
            },
            rep.pairing.label(),
            d(rep.divergence),
            d(rep.divergence_coarse),
        );
    }
    // R20 opt-in AI review (LLM-as-a-judge). Every source arm composed its
    // calibration into the solve (`match_source`), so develop_preview(src,
    // recipe) is the room the solve ran in and the render the recipe
    // delivers. Informational: a failure warns, never errs.
    const JUDGE_EDGE: u32 = 1024; // detail:high tiles at 512 px — 4 tiles read a grade
    let judge_of = |recipe: &EditRecipe| -> Result<autoshade::advisor::Judgement> {
        let cfg = Config::load();
        let enc = |img: &image::DynamicImage| -> Result<Vec<u8>> {
            let mut j = Vec::new();
            img.write_to(&mut std::io::Cursor::new(&mut j), image::ImageFormat::Jpeg)?;
            Ok(j)
        };
        let fitted =
            autoshade::render::develop_preview(&autoshade::render::Plate::thumbnail_of(&src, JUDGE_EDGE), recipe);
        let fitted = autoshade::custom::applied::render(fitted, &recipe.modules);
        let t = enc(&autoshade::render::thumbnail(&tgt, JUDGE_EDGE, JUDGE_EDGE))?;
        let f = enc(&fitted)?;
        Ok(autoshade::advisor::judge_pair(
            &cfg,
            autoshade::advisor::JudgeImages { reference: &t, candidate: &f },
            autoshade::advisor::JudgeTask::FitMatch,
            None,
            // No grade intent: FitMatch scores how closely two renders
            // MATCH, a question the strength axis cannot change (R23-3).
            None,
        )?)
    };
    let judged = if ai_judge {
        match judge_of(&rep.recipe) {
            // --deep (R23-6): let the review ACT, once, bounded. The ordering
            // question that forced a decision in the GUI does not arise here —
            // this command has always evaluated before it writes (everything
            // below the recipe printout) — so `--deep` only adds the retry.
            // Discipline copied from `pipeline::visual_review_round`: the
            // retry must re-score AT LEAST as high, an action that changes
            // nothing short-circuits before a second call is bought, and every
            // failure keeps the plain solve.
            Ok(first) if deep => {
                let action = autoshade::advisor::hint_action(
                    first.hint.as_deref().unwrap_or(""),
                    !rep.recipe.masks.is_empty(),
                    !zoned,
                );
                println!(
                    "  deep: first review {:.0}/100 — trying: {}",
                    first.score,
                    action.tag()
                );
                let candidate = match action {
                    autoshade::advisor::FitAction::Zoned => run_fit(true).ok(),
                    autoshade::advisor::FitAction::Saturation(d) => {
                        let mut r = rep.recipe.clone();
                        r.saturation += d;
                        r.clamp();
                        // RE-DERIVED from the adjusted recipe, never cloned off
                        // the solve — the same defect and the same fix as the
                        // GUI's deep block (R23 review MED-3): a cloned note
                        // set describes the settings the recipe had BEFORE the
                        // step, and this one is persisted into recipe.json.
                        (r.saturation != rep.recipe.saturation).then(|| {
                            let mut cand = fit::rescore_report(&src, fit_tgt, &r, &fit_base, rep.err_before, &rep.notes);
                            // The candidate takes the same terminal reading
                            // the plain solve took (review D D-4).
                            pipeline::reread_at_full_size(&mut cand, Some(raw), &src, fit_tgt, &fit_base, autoshade::diag::stderr());
                            cand
                        })
                    }
                    autoshade::advisor::FitAction::None => None,
                };
                match candidate {
                    Some(mut cand) => match judge_of(&cand.recipe) {
                        Ok(second) if second.score >= first.score => {
                            autoshade::rationale::push_note(
                                &mut cand.recipe.rationale,
                                &mut cand.notes,
                                autoshade::rationale::Note::new(
                                    autoshade::rationale::keys::FIT_NOTE_DEEP_ADOPTED,
                                    vec![
                                        ("score1", format!("{:.0}", first.score)),
                                        ("score2", format!("{:.0}", second.score)),
                                        ("action", action.tag().to_string()),
                                    ],
                                ),
                            );
                            println!(
                                "  deep: the retry re-scored {:.0}/100 — adopted",
                                second.score
                            );
                            rep = cand;
                            Some(Ok(second))
                        }
                        Ok(second) => {
                            println!(
                                "  deep: the retry re-scored {:.0}/100 (lower) — discarded",
                                second.score
                            );
                            pipeline::discard_rasters(&cand.recipe, &rep.recipe);
                            Some(Ok(first))
                        }
                        Err(e) => {
                            eprintln!("  ⚠ deep: the retry could not be re-judged ({e:#}) — discarded");
                            pipeline::discard_rasters(&cand.recipe, &rep.recipe);
                            Some(Ok(first))
                        }
                    },
                    None => {
                        println!("  deep: nothing to try — the plain fit stands");
                        Some(Ok(first))
                    }
                }
            }
            other => Some(other),
        }
    } else {
        None
    };
    // Every arm composed its calibration into the solve (`match_source`): the
    // recipe carries it by construction and the residual describes the
    // delivered frame — nothing to stamp afterwards, nothing to disclose.
    println!(
        "  look error {:.3} → {:.3}  (0 = identical distributions; masks/local edits are not recoverable)",
        rep.err_before, rep.err_after
    );
    let used: Vec<&str> = rep.recipe.modules.iter().filter(|a| a.on).map(|a| a.module.title.as_str()).collect();
    if !used.is_empty() {
        println!("  plug-ins on in the result: {}", used.join(", "));
    }
    match judged {
        Some(Ok(j)) => println!(
            "  AI review: match {:.0}/100 ({:?}) — {}",
            j.score, j.decision, j.critique
        ),
        Some(Err(e)) => eprintln!("  ⚠ AI review unavailable ({e:#}) — the fit itself stands"),
        None => {}
    }
    println!("--- fitted recipe ---");
    println!("{}", serde_json::to_string_pretty(&rep.recipe)?);

    let out = out.unwrap_or_else(|| default_out(raw, "matched", "json"));
    pipeline::guard_readonly(&out, raw)?;
    // ONE lock across the whole persistence compound (both recipe homes, the
    // pixel-link clear, the XMP): the gates and writers each lock internally
    // but separately, so another process's save could land between a gate and
    // its write and be overwritten unversioned — or leave recipe, master link
    // and sidecar written around a foreign writer's output.
    autoshade::store::with_develop_lock(raw, autoshade::store::DevelopLockMode::Wait, || -> Result<()> {
    // `-o` spelled AS the canonical path is a canonical overwrite: the
    // canonical branch below then SKIPS (recipe_path == canonical), so its
    // gate must run HERE, before the first write destroys the save.
    if same_path(&out, &autoshade::store::recipe_target(raw))
        && let Err(e) = autoshade::store::backup_saved_develop(raw, Some(&rep.recipe))
    {
        anyhow::bail!("refusing to overwrite the saved develop: backing it up failed ({e})");
    }
    // The canonical publish is ONE single-generation commit: recipe + the
    // pixel-link CLEAR (the GUI reverse-fit pairing, L03). This fit was
    // solved from the ORIGINAL source, so it describes the RAW — not a
    // previously saved heal/generative master — and a stale link surviving a
    // kill between the two writes made every later open apply the new look
    // ON TOP of pixels it was never fitted to (16-lane scan L09/L13).
    // No .xmp is written (that is `export-xmp`); the commit retires one an
    // earlier build kept beside the recipe.
    let commit_canonical = || -> Result<()> {
        autoshade::store::commit_develop(
            raw,
            autoshade::store::DevelopCommit {
                recipe: Some(pipeline::recipe_store_bytes(raw, &rep.recipe, autoshade::diag::stderr())?),
                pixels: autoshade::store::CommitMember::Clear,
                // R24-4: `match` publishes a REVERSE-FIT into the active
                // slot, so a strip record left saying 「original」 would
                // reopen the fit in the GUI as 「▣ 原片」. The CLI owns no
                // strip — the shared primitive restates the one fact this
                // write knows and leaves the card's id/name/position alone
                // (and stays `Keep` when the photo has no strip record).
                variants: autoshade::store::variants_member(
                    raw,
                    autoshade::store::ActiveWrite::Kind("fitted"),
                )?,
            },
        )?;
        Ok(())
    };
    let canonical = autoshade::store::recipe_target(raw);
    let recipe_path = if same_path(&out, &canonical) {
        // `-o` spelled AS the canonical path: the gate above already ran, and
        // the commit below IS the canonical write.
        commit_canonical()?;
        canonical.clone()
    } else {
        write_recipe(raw, &rep.recipe, Some(out), autoshade::diag::stderr())?
    };
    println!("recipe -> {}", recipe_path.display());
    // ALSO write the canonical sidecar. The store's recipe.json is the ONLY
    // recipe the GUI (read_saved_develop) and the web (/api/recipe) read back,
    // and the XMP below still omits remaining rasters, colour gains and the
    // colour field despite carrying native composition — without this, `match --zoned`
    // produced a full fit that no surface able to render it could ever load.
    // same_path, not string equality: a case-flipped / junction-aliased -o
    // naming the canonical file already wrote it above — writing it a second
    // time (and printing "overwrites any earlier develop") was the string
    // comparison's misclassification.
    if !same_path(&canonical, &recipe_path) {
        pipeline::guard_readonly(&canonical, raw)?;
        // BOTH fit flavours gate here, immediately before the write — the
        // old pre-fit zoned snapshot left the entire segmentation as a race
        // window for a concurrent save.
        if let Err(e) = autoshade::store::backup_saved_develop(raw, Some(&rep.recipe)) {
            anyhow::bail!("refusing to overwrite the saved develop: backing it up failed ({e})");
        }
        commit_canonical()?;
        println!(
            "sidecar-> {} (what the GUI/web restore; overwrites any earlier develop)",
            canonical.display()
        );
    }
    if decode::is_raw(raw) {
        println!("  (for Lightroom: autoshade export-xmp {} --beside)", raw.display());
    }
    Ok(())
    })?;
    if render_full {
        let img_out = default_out(raw, "matched", "tif");
        pipeline::guard_readonly(&img_out, raw)?;
        ensure_parent(&img_out)?;
        println!("rendering the fitted recipe at full resolution …");
        let (w, h) = render::render_to_file(raw, &rep.recipe, &img_out, None, None, autoshade::diag::stderr())?;
        println!("render -> {} ({w} x {h})", img_out.display());
    }
    if style_prompt {
        let cfg = Config::load();
        let p_out = default_out(raw, "style", "txt");
        pipeline::guard_readonly(&p_out, raw)?;
        ensure_parent(&p_out)?;
        // Small uploads are plenty for a style read (and cheap): ~0.5 MP each.
        let jpg = |img: &image::DynamicImage| -> Result<Vec<u8>> {
            let mut buf = Vec::new();
            image::DynamicImage::ImageRgb8(autoshade::render::thumbnail(img, 768, 768).to_rgb8())
                .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Jpeg)
                .context("encode style-prompt jpeg")?;
            Ok(buf)
        };
        println!("extracting a reusable style prompt ({}) …", autoshade::advisor::analysis::describe(&cfg));
        let prompt = autoshade::advisor::describe_style(&cfg, &jpg(&src)?, &jpg(&tgt)?)?;
        render::stage_and_publish(&p_out, |staged| {
            std::fs::write(staged, &prompt)
                .with_context(|| format!("write {}", p_out.display()))
        })?;
        println!("--- style prompt (reusable as a reimagine Direction) ---");
        println!("{prompt}");
        println!("style  -> {}", p_out.display());
    }
    Ok(())
}

/// OPTIONAL pixel-retouch (heal) mode: AI auto-detects and/or a painted mask, and
/// the deterministic engine heals each spot from surrounding real pixels. Writes
/// a pixel master to ./out — non-XMP (pixel edits don't serialise to ACR).
fn heal_cmd(
    src: &Path,
    mask: Option<PathBuf>,
    no_auto: bool,
    full_res: bool,
    out: Option<PathBuf>,
) -> Result<()> {
    let cfg = Config::load();
    let out = out.unwrap_or_else(|| default_out(src, "heal", "png"));
    // Full pre-pay preflight (L10 family): `heal --mask missing.png` used to
    // run the PAID auto-detect first and die at the mask read; `--no-auto`
    // with no mask decoded the whole photo to conclude "nothing to heal".
    // Every certain failure refuses before the paid call and the decode —
    // the same shape analyze_cmd/auto_cmd already have.
    pipeline::preflight_out(&out, src)?; // includes the read-only-library guard
    // DECODED, not merely present (review R12-06): a corrupt mask billed
    // the auto-detect and then died at its own deterministic read. The mask
    // will be decoded anyway; paying its bounded decode up front converts a
    // certain post-pay failure into a free refusal.
    if let Some(m) = &mask {
        autoshade::render::open_mask_raster(m).with_context(|| {
            format!("--mask {} cannot be used — checked before the paid auto-detect", m.display())
        })?;
    }
    if no_auto && mask.is_none() {
        anyhow::bail!("--no-auto heals only a painted mask, and no --mask was given — nothing to do");
    }
    if !no_auto {
        require_analysis(&cfg, "heal's AI auto-detect (use --no-auto with --mask to heal without it)")?;
    }
    println!(
        "pixel retouch (heal) — {}{} ...",
        if no_auto { "painted mask only" } else { "AI auto-detect" },
        if mask.is_some() && !no_auto { " + painted mask" } else { "" }
    );
    // Healed on the photo's own base (v1.17.0): the profile its saved or
    // fresh develop starts from.
    let part = pipeline::photo_base_part(src);
    let report = retouch::heal(&cfg, src, &part, mask.as_deref(), !no_auto, full_res, None, &out)?;
    if !report.rationale.is_empty() {
        println!("  {}", report.rationale);
    }
    println!(
        "healed {} spot(s) -> {} ({} x {})",
        report.spots, out.display(), report.dims.0, report.dims.1
    );
    Ok(())
}

fn batch_cmd(
    dir: &Path,
    render: bool,
    limit: usize,
    include_baked: bool,
    jobs: usize,
    long_edge: Option<u32>,
) -> Result<()> {
    let cfg = Config::load();
    // PER PHOTO, and it has to be: one `ExportOpts` shared by every worker
    // still bounds each photo's own long edge, because the cap is applied to
    // the frame being rendered — a portrait and a landscape in the same folder
    // both come out at N on THEIR long edge, not at one common width.
    let export = export_opts(long_edge);
    // R27 P1. `batch` is the one of the three scanners where including baked
    // photos is a real feature rather than a policy break — it develops
    // sources, and a PNG/TIFF/JPEG is a source every other surface already
    // opens. It is nevertheless OPT-IN, because the default would be
    // expensive and surprising: RAW+JPEG is a standard camera setting, so a
    // library folder routinely holds a baked twin of every RAW, and each twin
    // is a paid analysis. `eval` does NOT get this flag — see its own call
    // site.
    let raws = if include_baked {
        autoshade::pipeline::find_sources(dir)?
    } else {
        find_raws(dir)?
    };
    println!(
        "found {} {} under {}",
        raws.len(),
        if include_baked { "photo(s)" } else { "RAW(s)" },
        dir.display()
    );
    if !include_baked {
        // Say what was NOT scanned, rather than leaving a folder of exports
        // looking empty (the failure mode the format-support map filed as B1).
        let all = autoshade::pipeline::find_sources(dir).map(|v| v.len()).unwrap_or(raws.len());
        if all > raws.len() {
            println!(
                "  ({} already-baked photo(s) skipped — pass --include-baked to develop them too)",
                all - raws.len()
            );
        }
    }

    // "Pending" = no saved develop anywhere — central store OR legacy ./out,
    // recipe OR an older build's XMP — so an analyzed library is not
    // silently re-analyzed (and re-billed). An .xmp beside the photo is NOT a
    // develop (Q5, 2026-11-18): it is another program's file, which this
    // batch neither reads nor writes, so the photo is analyzed like any other.
    let pending: Vec<&PathBuf> =
        raws.iter().filter(|r| !autoshade::store::has_develop(r)).collect();
    let todo = pending.len();
    let n = todo.min(limit);
    println!("{todo} pending; processing {n} this run (--limit {limit}).");
    if todo > n {
        println!("  {} more remain — raise --limit to process them.", todo - n);
    }

    // The work list is fixed up front — exactly the first `n` pending photos,
    // the same set the old sequential `.take(n)` selected — then a small bounded
    // pool works through it. Each photo is dominated by blocking network round
    // trips (GPT propose + verify, plus revision rounds), so a few workers
    // overlap network wait with CPU renders. The count is `--jobs` (default 3,
    // the concurrency shipped since R26) capped by a MEMORY budget: R27 Batch-7
    // measured one 61 MP photo's pass at ~1.77 GB of peak commit, so three
    // unbudgeted workers could ask a tight machine for ~5.3 GB at once — which
    // is the wall a 147-photo `eval` hit. process_one already runs
    // produce_recipe with verbose=false, so workers write nothing to STDOUT
    // until their one completion line below — which is what lets the
    // sequencer make the parallel transcript byte-identical in order to a
    // serial one.
    //
    // STDERR was NOT covered, and this comment claimed it was until R28 2e
    // (adjudication F6). `verbose` gates the progress chatter, not the
    // warnings: the proposer fallback, the clamp disclosure, the XMP merge and
    // mask-loss notes, the "XMP failed" line in `process_one` below and the
    // render's own ICC / inert-raster warnings were all ungated `eprintln!`s
    // landing in COMPLETION order.
    //
    // R28 Batch-5 5c stamped every one of them that had a photograph in scope
    // with its stem, so a reordered line could at least be attributed, and made
    // this closure render `produce_recipe`'s typed note channel into the photo's
    // own block the way `eval` always did. It registered what a prefix could
    // not do — route, suppress or ORDER — as still open.
    //
    // R29-1 closes it. Each worker below hands `process_one` a
    // `diag::Collector` of its own and drains it into THIS photo's block, so
    // the develop chain's disclosures are released by the sequencer in INDEX
    // order with the rest of the photo's transcript. Two consequences worth
    // stating plainly: those lines now appear on STDOUT inside the block rather
    // than on stderr, and a photo's warnings wait for the block that carries
    // them (a slow photo 1 holds 2..k, exactly as its `[i/n]` line already
    // did). The pure-pixel preview arm is typed rather than un-stamped —
    // `diag::Subject::PixelOnly` — and `batch` never reaches it anyway.
    let work: Vec<&Path> = pending.iter().take(n).map(|p| p.as_path()).collect();
    // Deliverables are stem-keyed and one library can hold two DSC00001.ARW
    // (counter rollover — four review units reported the silent overwrite).
    // Claim every render target UP FRONT in work order, so names stay
    // deterministic regardless of worker scheduling, and disclose the
    // deviations BEFORE the batch runs instead of after a file was destroyed.
    let outs: Vec<Option<PathBuf>> = {
        let mut names = autoshade::pipeline::BatchNames::default();
        let outs: Vec<Option<PathBuf>> = work
            .iter()
            .map(|r| if render { Some(names.claim(r, "developed", "tif")) } else { None })
            .collect();
    // The paid loop must not start against an unusable ./out (review
    // R12-06): ensure_parent used to run per photo AFTER produce_recipe,
    // and its failure threw the billed analysis away. One full preflight of
    // the first claimed name covers the shared parent for the whole run.
    if let (Some(first_out), Some(first_raw)) =
        (outs.iter().flatten().next(), pending.first())
    {
        pipeline::preflight_out(first_out, first_raw)?;
    }

        for line in &names.renamed {
            println!("  same-name RAW keeps a separate deliverable: {line}");
        }
        outs
    };
    // Said UP FRONT, like the same-name deviations above: an unattended run
    // over a library is exactly where a size nobody meant to ask for is
    // expensive to discover afterwards.
    if let Some(le) = export.and_then(|o| o.long_edge) {
        println!("  deliverables capped at {le} px on the long edge (aspect kept, never upscaled).");
    }
    // `plan_for`, not `plan`: `--include-baked` puts Lightroom "Edit in…"
    // exports on this list, and a native-resolution 16-bit TIFF can peak far
    // past the corpus constant on its own (R28 Batch-4 4a). Their headers are
    // free to read, so the budget asks them.
    let plan = autoshade::jobs::plan_for(jobs, &work);
    if let Some(note) = &plan.note {
        println!("{note}");
    }
    // Per-index results: summary counts stay exact and deterministic
    // regardless of completion order.
    #[derive(Clone, Copy, PartialEq)]
    enum Outcome {
        Saved,
        NotAccepted, // produced but NOT saved — a non-Accept verdict never auto-saves
        Failed,
    }
    // Workers write into their own block and the sequencer releases blocks in
    // INDEX order (R27 Batch-7). Before that, each worker took the stdout lock
    // on completion — whole lines, but in whatever order the photos finished,
    // so `[7/50]` could print before `[3/50]` and a re-run of the same folder
    // produced a differently-ordered transcript. A failed photo still reports
    // its error and the batch still continues, exactly as before.
    let results = autoshade::jobs::for_each_indexed(plan.jobs, n, |i, block| {
        use std::fmt::Write;
        let raw = work[i];
        // THIS photo's diagnostics channel (R29-1). One collector per worker is
        // what makes the lines separable at all: a shared sink would hand back
        // three photos' warnings in completion order again, only inside a
        // Vec instead of on a stream.
        let diags = autoshade::diag::Collector::new();
        let res = process_one(raw, &cfg, outs[i].as_deref(), export.as_ref(), &diags);
        let outcome = match &res {
            Ok((v, _)) if v.decision == autoshade::advisor::Decision::Accept => {
                let _ = writeln!(block, "[{}/{n}] {} ... {:?}", i + 1, stem(raw), v.decision);
                Outcome::Saved
            }
            Ok((v, _)) => {
                let _ = writeln!(
                    block,
                    "[{}/{n}] {} ... {:?} — NOT saved (a non-Accept verdict never auto-saves)",
                    i + 1,
                    stem(raw),
                    v.decision
                );
                Outcome::NotAccepted
            }
            Err(e) => {
                let _ = writeln!(block, "[{}/{n}] {} ... FAILED: {e}", i + 1, stem(raw));
                Outcome::Failed
            }
        };
        // The typed note channel, rendered into THIS photo's block — the same
        // thing `eval` does with the same notes (eval.rs, its own worker
        // closure), and what `jobs`' module doc asks every pooled caller to do.
        // Above one job the ⚠ lines these notes mirror (the proposer fallback
        // warn in `pipeline::produce_recipe` and its siblings) arrive on stderr in COMPLETION
        // order; the block is the channel that keeps them attached to the
        // photograph. At `--jobs 1` the transcript gains the same line in the
        // same place, so nothing about a serial run's ordering changes.
        if let Ok((_, notes)) = &res
            && !notes.is_empty()
        {
            let text = autoshade::rationale::render_en(notes);
            let text = text.trim();
            if !text.is_empty() {
                let _ = writeln!(block, "       {text}");
            }
        }
        // …and the DIAGNOSTICS channel, drained into the same block. Both
        // arms are rendered — they are different statements of the same
        // events: a note is the rationale fragment the recipe carries, a
        // diagnostic is the raw failure that produced it, and dropping either
        // would leave a surface with less than it has today.
        autoshade::diag::write_into_block(block, "       ", &diags.take());
        outcome
    });
    let ok = results.iter().filter(|r| **r == Some(Outcome::Saved)).count();
    let skipped = results.iter().filter(|r| **r == Some(Outcome::NotAccepted)).count();
    let fail = results.iter().filter(|r| **r == Some(Outcome::Failed)).count();
    // What LEAVES the pending set is a develop on disk, which is not the
    // same as a success: since a render failure persists the develop it
    // already paid for (so a re-run cannot re-bill it), such a photo is
    // FAILED and no longer pending. Counting `todo - ok` therefore told the
    // user to re-run for photos a re-run would skip. Ask the store instead of
    // inferring, and keep the re-bill promise scoped to what still holds:
    // a non-Accept photo really did leave no sidecar.
    // The SAME predicate as the up-front filter, or the summary contradicts
    // the selection it reports on.
    let still_pending =
        pending.iter().filter(|p| !autoshade::store::has_develop(p.as_path())).count();
    // The remedy note keys on the photos that NEED it, counted directly: a
    // FAILED photo whose develop persisted is exactly what `apply` finishes.
    // The old proxy (`still_pending < fail`) compared the library-wide
    // pending count against this run's failures, so any non-Accept photo
    // left pending — the default outcome of a cautious verdict — masked the
    // note for the failure sitting right next to it.
    let failed_developed = (0..results.len())
        .filter(|&i| results[i] == Some(Outcome::Failed) && autoshade::store::has_develop(work[i]))
        .count();
    println!(
        "\nbatch done: {ok} saved, {skipped} not saved (non-Accept), {fail} failed, {still_pending} still pending.",
    );
    if failed_developed > 0 {
        println!(
            "  note: a photo whose RENDER failed keeps the develop it already paid for, so it is \
             no longer pending — re-run `autoshade apply` for its deliverable."
        );
    }
    // The summary printed FIRST (it names every photo); the exit code then
    // tells scripts/CI the truth — an all-FAILED run used to exit 0
    // (16-lane scan L09).
    if fail > 0 {
        anyhow::bail!("{fail} photo(s) failed — see the FAILED lines above");
    }
    Ok(())
}

/// One batch photo. Returns the verdict AND the deterministic notes
/// `produce_recipe` raised for it (R28 Batch-5 5c).
///
/// The notes used to be dropped on the floor here (`let (.., _notes)`) while
/// `jobs`' module doc told callers to render them into the photo's block, and
/// `eval` — the other pooled caller — did exactly that. So the one surface
/// where a proposer fallback is most likely to happen (an unattended
/// library-sized run) was also the one that threw away the attributed copy of
/// the fact, leaving only the reordered stderr line.
///
/// `sink` is the caller's diagnostics channel for everything this photo's pass
/// raises (R29-1) — the develop chain's, the render's, and the one line this
/// function owns. `batch` passes a per-worker collector; the SUBJECT is bound
/// inside each entry point from `raw`, so nothing here can mis-attribute.
fn process_one(
    raw: &Path,
    cfg: &Config,
    render_to: Option<&Path>,
    export: Option<&render::ExportOpts>,
    sink: &dyn autoshade::diag::Sink,
) -> Result<(Verdict, Vec<autoshade::rationale::Note>)> {
    // Batch uses the configured style strength (AUTOSHADE_STYLE_STRENGTH).
    // judge = false: a library-sized batch must never silently multiply the
    // paid vision calls — the closed loop is for the interactive surfaces
    // (review R20-M2).
    let (recipe, verdict, notes) = produce_recipe(
        raw,
        None,
        cfg,
        false,
        None,
        None,
        GradeRequest::with_style(cfg.style_strength),
        false,
        sink,
    )?;
    // A non-Accept verdict may not auto-save (user decision). In a headless
    // batch that means NO sidecars and NO deliverable: the photo stays
    // pending, the caller's summary names it, and a re-run re-attempts it —
    // the same consequence a failed photo already has.
    if verdict.decision != autoshade::advisor::Decision::Accept {
        return Ok((verdict, notes));
    }
    // Every fallible product BEFORE the completion marker: `has_develop` (the
    // batch resume filter) keys on the stored recipe, so any failure after it
    // lands would leave a photo both "failed" in this run AND skipped by every
    // later resume. The render is idempotent, so a crash after it but before
    // the recipe simply re-renders on retry.
    // Develop persistence, shared by the success path and the failed-render
    // path below: once the verdict is Accept, the PAID analysis must land.
    let persist = |recipe: &EditRecipe| -> Result<()> {
        autoshade::store::with_develop_lock(
            raw,
            autoshade::store::DevelopLockMode::Wait,
            || {
        // Backup gate, same as every surface: cheap Ok(None) in the batch's
        // usual no-develop-yet case, and a save created mid-batch by another
        // process can no longer be silently destroyed.
        if let Err(e) = autoshade::store::backup_saved_develop(raw, Some(recipe)) {
            anyhow::bail!("refusing to overwrite the saved develop: backing it up failed ({e})");
        }
        // The recipe commit ALONE is the saved state, and it writes no .xmp.
        write_recipe(raw, recipe, None, sink)?;
        Ok(())
            },
        )
    };
    if let Some(out) = render_to {
        // 16-bit master at the batch-claimed name — claimed up front by the
        // caller so same-stem photos in one batch each keep a deliverable
        // and worker scheduling cannot reorder the names. `export` is the
        // caller's `--long-edge`, and it bounds THIS photo's own long edge
        // (R29 Batch-2): the develop is unaffected, the delivered file is not.
        ensure_parent(out)?;
        if let Err(e) = render::render_to_file(raw, &recipe, out, None, export, sink) {
            // A render failure must not discard the PAID, verified analysis:
            // with sidecars-last ordering the photo stayed pending and a
            // re-run RE-BILLED it. Persist the develop first — it is
            // independent of the render — then fail the photo loudly; the
            // deliverable re-renders FREE via `autoshade apply`. (A crash
            // mid-render still re-attempts everything: nothing landed.)
            return match persist(&recipe) {
                Ok(()) => Err(e).context(
                    "render failed — the develop WAS saved; re-render it free with \
                     `autoshade apply` (this photo is no longer pending)",
                ),
                Err(pe) => Err(e).context(format!(
                    "render failed, and saving the develop also failed ({pe:#}) — \
                     the photo stays pending"
                )),
            };
        }
    }
    persist(&recipe)?;
    // The notes travel with the SUCCESS arm only. A failed photo returns an
    // `Err` whose message the block already prints, and the render-failure arm
    // above says what happened to the analysis — attaching a proposer-fallback
    // note under a FAILED line would read as a second, unrelated failure.
    Ok((verdict, notes))
}

/// Render a 256-bin histogram as a compact Unicode block sparkline.
fn sparkline(bins: &[u32]) -> String {
    const BLOCKS: [char; 8] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇'];
    let groups = 48usize;
    let per = bins.len().div_ceil(groups);
    let sums: Vec<u32> = bins.chunks(per).map(|c| c.iter().copied().sum()).collect();
    let max = sums.iter().copied().max().unwrap_or(1).max(1);
    sums.iter()
        .map(|&v| {
            let idx = ((v as f64 / max as f64) * (BLOCKS.len() - 1) as f64).round() as usize;
            BLOCKS[idx.min(BLOCKS.len() - 1)]
        })
        .collect()
}

#[cfg(test)]
mod tests {

    /// `workshop` takes its messages, its bench and its box, refuses a run
    /// without a message and a box off the frame. Catches: a flag renamed
    /// away from its documented spelling (`--say`, `--bench`, `--yes`), or a
    /// bad box reaching the executor.
    #[test]
    fn the_workshop_command_parses_its_contract_flags() {
        use clap::Parser;
        let parsed = super::Cli::try_parse_from([
            "autoshade", "workshop", "p.png", "--say", "warmer", "--say", "now export", "--bench", "b.png", "--box", "0.1,0.2,0.6,0.9", "--yes",
        ])
        .expect("the contract's flags parse");
        let super::Command::Workshop { says, bench, region, yes, .. } = parsed.command else { panic!("not the workshop command") };
        assert_eq!(says, ["warmer", "now export"]);
        assert_eq!(bench.len(), 1);
        assert!(yes);
        assert_eq!(region.map(|r| (r.left, r.bottom)), Some((0.1, 0.9)));
        for (args, want) in [(&["--plug-ins"][..], true), (&[], false)] {
            let parsed = super::Cli::try_parse_from([&["autoshade", "workshop", "p.png", "--say", "x"], args].concat()).expect("parses");
            assert!(matches!(parsed.command, super::Command::Workshop { plug_ins, .. } if plug_ins == want), "{args:?}");
        }
        assert!(super::Cli::try_parse_from(["autoshade", "workshop", "p.png"]).is_err(), "no --say");
        assert!(super::Cli::try_parse_from(["autoshade", "workshop", "p.png", "--say", "x", "--box", "0.5,0.5,0.4,0.9"]).is_err(), "a box turned inside out");
    }

    /// A keyless, endpoint-less Config — the shape the preflight tests and the
    /// flag-resolution test both need (no key, so nothing here can reach a
    /// network or bill anything).
    fn cfg_fixture() -> autoshade::config::Config {
        autoshade::config::Config {
            openai_api_key: None,
            openai_base_url: "http://127.0.0.1:1".into(),
            openai_image_model: "m".into(),
            openai_image_quality: "auto".into(),
            openai_image_max_px: 4_000_000,
            image_provider: "api".into(),
            image_gen_endpoint: None,
            analysis_provider: "oauth".into(),
            analysis_model: "opus".into(),
            analysis_effort: None,
            analysis_api_family: "auto".into(),
            claude_bin: "claude".into(),
            analysis_api_key: None,
            analysis_base_url: "http://127.0.0.1:1".into(),
            python_bin: "python".into(),
            denoise_model: "m".into(),
            denoise_script: String::new(),
            denoise_raw_script: String::new(),
            weights_dir: String::new(),
            segment_script: String::new(),
            depth_script: String::new(),
            face_script: String::new(),
            embed_script: String::new(),
            correspond_script: String::new(),
            describe_script: String::new(),
            style_strength: 0.5,
            send_reference_image: false,
        }
    }

    /// L10 preflight family: certain failures refuse at the door.
    #[test]
    fn the_cli_preflights_refuse_certain_failures_before_any_paid_work() {
        // Closed-set values (L10-10).
        assert!(require_choice("--fidelity", "high", &["high", "low"]).is_ok());
        let e = require_choice("--fidelity", "medium", &["high", "low"])
            .unwrap_err()
            .to_string();
        assert!(e.contains("high|low") && e.contains("medium"), "{e}");

        // Missing image key (L10-13) — a config with no key refuses with the
        // reason, not a late server error.
        let cfg = cfg_fixture();
        let e = require_image_key(&cfg, "reimagine").unwrap_err().to_string();
        assert!(e.contains("OPENAI_API_KEY"), "{e}");

        // Heal's spot detection is an ANALYSIS call: an image key alone does
        // not admit it, and the refusal names the analysis key.
        // MUTATION: gate heal on `require_image_key` again — the image-only
        // config below passes and this goes red.
        let mut image_only = cfg_fixture();
        image_only.openai_api_key = Some("image-only".into());
        image_only.analysis_provider = "api".into();
        let e = require_analysis(&image_only, "heal").unwrap_err().to_string();
        assert!(e.contains("AUTOSHADE_ANALYSIS_API_KEY"), "{e}");
        assert!(require_analysis(&cfg_fixture(), "heal").is_ok(), "the OAuth default needs no key");
    }

    /// L10-9 + L10-12: heal refuses a missing mask and a maskless --no-auto
    /// BEFORE the paid auto-detect / the decode (the fixture photo does not
    /// even exist, so reaching either would error differently).
    #[test]
    fn heal_refuses_mask_problems_before_the_paid_auto_detect() {
        let root =
            std::env::temp_dir().join(format!("autoshade-heal-preflight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let src = root.join("library").join("missing.arw");
        std::fs::create_dir_all(src.parent().unwrap()).unwrap();

        let e = heal_cmd(
            &src,
            Some(root.join("no-such-mask.png")),
            false,
            false,
            Some(root.join("exports").join("h.png")),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("--mask") && e.contains("cannot be used"), "{e}");

        let e = heal_cmd(&src, None, true, false, Some(root.join("exports").join("h2.png")))
            .unwrap_err()
            .to_string();
        assert!(e.contains("--no-auto") && e.contains("nothing to do"), "{e}");
        let _ = std::fs::remove_dir_all(&root);
    }

    use super::*;

    /// `match --target` names a finished RENDITION of this frame. Until
    /// R23-6 that meant a baked file only, and a RAW target was refused by
    /// name before the fit was paid for (the refusal replaced "The image
    /// format could not be determined", which reads like a corrupt file
    /// rather than the wrong kind of file).
    ///
    /// R23-6 opens the reference to any file the user names — the desktop
    /// app's new reference picker offers RAWs too, and the two commands must
    /// not disagree about what a reference is — so a RAW now goes through
    /// `render::source_pixels` (developed NEUTRALLY; the caller is told so).
    /// What must NOT regress is the readability of the failure when the file
    /// cannot be decoded at all: it still has to name the file and say what
    /// was wrong with it, before anything is written.
    #[test]
    fn match_names_the_file_when_a_raw_target_cannot_be_decoded() {
        let dir = std::env::temp_dir().join(format!("autoshade-match-rawtgt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The SOURCE is a baked photo so the run reaches the target load at
        // all (a real decode, no API, no writes).
        let src = dir.join("source.png");
        image::RgbImage::from_pixel(8, 6, image::Rgb([120, 120, 120])).save(&src).unwrap();
        let target = dir.join("reference.ARW");
        std::fs::write(&target, b"not really a raw").unwrap();

        let e = format!(
            "{:#}",
            match_cmd(&src, &target, false, false, 4, false, false, false, None, false, None, None)
                .expect_err("an undecodable RAW target must refuse")
        );
        assert!(
            e.contains("reference.ARW"),
            "the refusal must name the file: {e}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// MUTATION: put `cfg!(windows)` back in `same_path` and this fails on any
    /// case-sensitive volume, which is the setup it used to be blind to.
    #[test]
    fn same_path_folds_case_of_an_absent_leaf_where_the_volume_does() {
        let dir = std::env::temp_dir().join(format!("autoshade-cli-same-path-case-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        // The probe needs one existing name to flip; the LEAF under test still
        // must not exist, because only the ancestor chain canonicalizes and
        // equality has to come from the case fold rather than from canonicalize.
        std::fs::write(dir.join("anchor.txt"), b"x").unwrap();
        let folds = autoshade::store::volume_folds_case(&dir.join("recipe.json"));
        assert_eq!(
            same_path(&dir.join("recipe.json"), &dir.join("Recipe.json")),
            folds,
            "the overwrite gate must follow the volume's own case rule"
        );
        // A genuinely different absent leaf stays different on either volume.
        assert!(!same_path(&dir.join("recipe.json"), &dir.join("other.json")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `--negative` (v1.6.2) names the RAW a baked master was made from, so
    /// the photo's calibration composes into the solve as the desktop app
    /// does for a ◈ card. Both misuses refuse before any decode: a RAW
    /// source is its own negative, and a negative must itself be a RAW.
    #[test]
    fn match_negative_refuses_a_raw_source_and_a_baked_negative() {
        let dir = std::env::temp_dir().join(format!("autoshade-match-negative-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("photo.ARW");
        std::fs::write(&raw, b"not really a raw").unwrap();
        let master = dir.join("master.png");
        image::RgbImage::from_pixel(8, 6, image::Rgb([120, 120, 120])).save(&master).unwrap();
        let target = dir.join("target.png");
        image::RgbImage::from_pixel(8, 6, image::Rgb([140, 120, 100])).save(&target).unwrap();
        let e = format!(
            "{:#}",
            match_cmd(&raw, &target, false, false, 2, false, false, false, None, false, None, Some(master.clone()))
                .expect_err("a RAW source is its own negative")
        );
        assert!(e.contains("its own negative") && e.contains("photo.ARW"), "{e}");
        let e = format!(
            "{:#}",
            match_cmd(&master, &target, false, false, 2, false, false, false, None, false, None, Some(target.clone()))
                .expect_err("a negative must be a RAW")
        );
        assert!(e.contains("is not a RAW") && e.contains("target.png"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A baked source is fitted under the calibration its OWN saved develop
    /// carries, composed into the solve (the desktop app's rule). The arm used
    /// to solve with none and stamp the saved camera curve on afterwards, so
    /// after a `--negative` fit had saved its RAW's calibration with a master,
    /// fitting that master again without the flag delivered a curve the solve
    /// had never seen (a real three-frame stack: 50–60 codes per channel too
    /// bright). A master whose saved develop carries a strong camera curve is
    /// fitted onto a target rendered through that curve and a look; the
    /// fitted recipe, rendered, must land on the target.
    /// MUTATION: solve `match_source`'s last arm on `EditRecipe::default()`
    /// and stamp `pipeline::fit_calibration` after the fit — the render
    /// overshoots the target.
    #[test]
    fn match_fits_a_baked_source_under_its_saved_calibration() {
        let root = std::env::temp_dir().join(format!("autoshade-match-saved-cal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let library = root.join("library");
        let outs = root.join("outs");
        std::fs::create_dir_all(&library).unwrap();
        std::fs::create_dir_all(&outs).unwrap();
        let master = library.join("master.png");
        let img = image::RgbImage::from_fn(96, 64, |x, y| {
            let (t, u) = (x as f32 / 95.0, y as f32 / 63.0);
            image::Rgb([
                (30.0 + 180.0 * t) as u8,
                (40.0 + 150.0 * (0.5 * t + 0.5 * u)) as u8,
                (50.0 + 120.0 * u) as u8,
            ])
        });
        img.save(&master).unwrap();
        let dev = autoshade::store::develop_dir(&master);
        let _ = std::fs::remove_dir_all(&dev);
        std::fs::create_dir_all(&dev).unwrap();
        let curve: Vec<[f32; 2]> = vec![[0.0, 0.0], [0.25, 0.42], [0.5, 0.70], [1.0, 1.0]];
        let saved = EditRecipe { base_curve: curve.clone(), ..Default::default() };
        std::fs::write(autoshade::store::recipe_target(&master), serde_json::to_string(&saved).unwrap())
            .unwrap();
        let look = EditRecipe { base_curve: curve.clone(), exposure_ev: 0.3, contrast: 15.0, ..Default::default() };
        let base = image::DynamicImage::ImageRgb8(img);
        let want = autoshade::render::develop_preview(&base, &look).to_rgb8();
        let target = outs.join("target.png");
        want.save(&target).unwrap();
        let fitted = outs.join("fit.json");
        match_cmd(&master, &target, false, false, 2, false, false, false, None, false, Some(fitted.clone()), None)
            .expect("the fit runs");
        let recipe: EditRecipe = serde_json::from_str(&std::fs::read_to_string(&fitted).unwrap()).unwrap();
        assert_eq!(recipe.base_curve, curve, "the saved camera curve rides in the recipe");
        let got = autoshade::render::develop_preview(&base, &recipe).to_rgb8();
        let mad = got
            .pixels()
            .zip(want.pixels())
            .map(|(a, b)| (0..3).map(|c| (a[c] as f32 - b[c] as f32).abs()).sum::<f32>())
            .sum::<f32>()
            / (96.0 * 64.0 * 3.0);
        assert!(mad < 6.0, "the fitted recipe must render onto the target: mean |diff| {mad:.1} codes");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// `match --plug-ins` toward the photo with a glow on it: the recipe it
    /// writes carries the glow plug-in switched on, though the photo had none;
    /// without the flag it carries none; with that plug-in saved on the photo
    /// switched off, it stays off.
    /// Catches: a plug-in the fit switched on lost before the recipe is
    /// written, one switched on without the flag, or the photographer's "off"
    /// not read from the saved develop.
    #[test]
    fn match_switches_a_plug_in_on_and_keeps_one_switched_off() {
        use autoshade::custom::applied::{render, Applied};
        let root = std::env::temp_dir().join(format!("autoshade-match-plug-ins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (library, outs) = (root.join("library"), root.join("outs"));
        std::fs::create_dir_all(&library).unwrap();
        std::fs::create_dir_all(&outs).unwrap();
        let photo = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
            let lamp = [(24i32, 20i32), (60, 36), (80, 16)].iter().any(|(a, b)| (x as i32 - a).pow(2) + (y as i32 - b).pow(2) < 14);
            let v = if lamp { 250 } else { 30 + ((x / 6 + y / 6) % 5) as u8 * 12 };
            image::Rgb([v, v, (f32::from(v) * 0.9) as u8])
        }));
        let glow = Applied::new(autoshade::custom::shipped::find("highlight-bloom").unwrap().clone());
        let (master, target) = (library.join("master.png"), outs.join("target.png"));
        photo.save(&master).unwrap();
        render(photo, std::slice::from_ref(&glow)).save(&target).unwrap();
        let dev = autoshade::store::develop_dir(&master);
        let _ = std::fs::remove_dir_all(&dev);
        let flag = |args: &[&str]| match Cli::try_parse_from([&["autoshade", "match", "a.png", "b.png"], args].concat()).expect("parses").command {
            Command::Match { plug_ins, .. } => plug_ins,
            _ => panic!("not the match command"),
        };
        let (with, without) = (flag(&["--plug-ins"]), flag(&[]));
        let fitted = |plug_ins: bool| -> EditRecipe {
            let out = outs.join("fit.json");
            match_cmd(&master, &target, false, false, 2, false, false, false, None, plug_ins, Some(out.clone()), None).expect("the fit runs");
            serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap()
        };
        assert_eq!(fitted(without).modules, []);
        // That run saved its develop; the next starts from a photo without one.
        let _ = std::fs::remove_dir_all(&dev);
        let on = fitted(with).modules;
        assert!(on.iter().any(|a| a.on && a.module.name == glow.module.name), "{on:?}");
        let off = Applied { on: false, ..glow };
        std::fs::create_dir_all(&dev).unwrap();
        let saved = EditRecipe { modules: vec![off.clone()], ..Default::default() };
        std::fs::write(autoshade::store::recipe_target(&master), serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(fitted(with).modules.iter().find(|a| a.module.name == off.module.name), Some(&off));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// `analyze` has ONE way to answer — the AI edit — so the retired
    /// `--approach` flag is refused with every spelling it took.
    ///
    /// MUTATION: bring the flag back (a second path for the analysis) — the
    /// refusal assertions go red.
    #[test]
    fn the_analyze_command_has_no_approach_flag() {
        let parses = |args: &[&str]| Cli::try_parse_from(args).is_ok();
        assert!(parses(&["autoshade", "analyze", "p.arw"]));
        for a in ["statement", "controls", "both", "auto"] {
            assert!(!parses(&["autoshade", "analyze", "p.arw", "--approach", a]), "--approach {a} is refused");
        }
    }

    #[test]
    fn auto_denoise_operands_are_refused_without_the_denoise_flag() {
        for args in [
            vec!["autoshade", "auto", "photo.arw", "--denoise-strength", "0.5"],
            vec!["autoshade", "auto", "photo.arw", "--denoise-model", "color_real_gan"],
        ] {
            let Err(error) = Cli::try_parse_from(args) else {
                panic!("a denoise operand without --denoise must be refused");
            };
            let message = error.to_string();
            assert!(message.contains("--denoise"), "{message}");
        }
    }

    /// 16-lane scan L09: "--style NaN" parsed as a valid f32 and silently
    /// disabled style; "--style 2" reported 200% while clamping to 1's
    /// effect. The 0..=1 flags refuse out-of-domain input at the parser.
    #[test]
    fn strength_flags_refuse_non_finite_and_out_of_domain_values() {
        for bad in ["NaN", "inf", "2", "-0.1"] {
            assert!(
                Cli::try_parse_from(["autoshade", "analyze", "p.arw", "--style", bad]).is_err(),
                "--style {bad} must be refused"
            );
            assert!(
                Cli::try_parse_from(["autoshade", "denoise", "p.png", "--strength", bad]).is_err(),
                "--strength {bad} must be refused"
            );
        }
        assert!(Cli::try_parse_from(["autoshade", "analyze", "p.arw", "--style", "0.7"]).is_ok());
        assert!(
            Cli::try_parse_from([
                "autoshade", "auto", "p.arw", "--denoise", "--denoise-strength", "1"
            ])
            .is_ok()
        );

        // R23-3: the GRADE strength axis is a THIRD 0..=1 flag on this parser,
        // and it lands on `analyze` and `auto` — the two single-photo commands.
        // Same door as the others (a NaN dial must not read as "most timid").
        for bad in ["NaN", "inf", "2", "-0.1"] {
            for cmd in ["analyze", "auto"] {
                assert!(
                    Cli::try_parse_from(["autoshade", cmd, "p.arw", "--strength", bad]).is_err(),
                    "{cmd} --strength {bad} must be refused"
                );
            }
        }
        for cmd in ["analyze", "auto"] {
            let cli = Cli::try_parse_from(["autoshade", cmd, "p.arw", "--strength", "0.9"])
                .unwrap_or_else(|e| panic!("{cmd} --strength 0.9 must parse: {e}"));
            let got = match cli.command {
                Command::Analyze { strength, .. } | Command::Auto { strength, .. } => strength,
                _ => panic!("`{cmd} --strength` parsed as some other subcommand"),
            };
            assert_eq!(got, Some(0.9), "{cmd} must carry the value, not drop it");
        }
        let cli = Cli::try_parse_from(["autoshade", "match", "source.png", "target.png", "--strength", "0.85"])
            .expect("match --strength must parse");
        match cli.command {
            Command::Match { strength, negative, .. } => {
                assert_eq!(strength, Some(0.85));
                assert_eq!(negative, None, "no --negative means none");
            }
            _ => panic!("match parser returned another command"),
        }
        let cli = Cli::try_parse_from(["autoshade", "match", "master.tif", "target.png", "--negative", "photo.arw"])
            .expect("match --negative must parse");
        match cli.command {
            Command::Match { negative, .. } => {
                assert_eq!(negative.as_deref(), Some(Path::new("photo.arw")))
            }
            _ => panic!("match parser returned another command"),
        }
        // …and the flag actually decides the request `analyze`/`auto` build —
        // the PRODUCTION resolver, shared by both commands.
        let cfg = autoshade::config::Config { style_strength: 0.3, ..cfg_fixture() };
        // The switch is a VALUE these dial assertions are indifferent to, so it
        // is spelled once rather than resolved from the environment per call.
        const OFF: autoshade::library::EmbeddingSwitch = autoshade::library::EmbeddingSwitch::OFF;
        let plain = analyze_request(None, None, None, false, false, OFF, &cfg);
        assert_eq!(plain.style, 0.3, "omitted --style keeps AUTOSHADE_STYLE_STRENGTH");
        assert_eq!(
            plain.strength.get(),
            GradeStrength::DEFAULT,
            "omitted --strength is the SHIPPED default (0.65) — the CLI and a double-clicked \
             GUI must develop the same photo the same way when neither is told otherwise"
        );
        let dialled = analyze_request(Some(0.1), Some(0.9), None, false, false, OFF, &cfg);
        assert_eq!((dialled.style, dialled.strength.get()), (0.1, 0.9), "no axis swap");
        // 0.5 is the calibration point, one flag away.
        assert_eq!(
            analyze_request(None, Some(0.5), None, false, false, OFF, &cfg).strength,
            GradeStrength::calibrated()
        );
        // R23-4: `--deep` is the ONLY way this resolver's thinking flag turns
        // on, and it is a THIRD axis — it must not be confusable with either
        // dial (`batch` never reaches this function at all).
        assert!(!plain.think, "omitted --deep is off, like every paid opt-in");
        assert!(analyze_request(None, None, None, true, false, OFF, &cfg).think, "--deep must reach the request");
        assert!(
            !analyze_request(Some(1.0), Some(1.0), None, false, false, OFF, &cfg).think,
            "pushing both dials to the maximum must not buy the thinking envelope"
        );
    }

    /// B1: the reference PHOTO is OPT-IN on the non-GUI surfaces too — and
    /// opt-in is the whole assertion.
    ///
    /// This replaces `every non-GUI surface stays on the text reference`, which
    /// was the same rule expressed as "there is no way to ask". The rule it was
    /// really protecting is that one of the photographer's own finished
    /// photographs is never put on a paid vision call because nobody said not
    /// to — and that rule survives an opt-in unchanged. Three states, and the
    /// first is the shipped one:
    ///   * nothing asked        -> text reference, byte-for-byte the old path;
    ///   * `--reference-image`  -> on, for this run;
    ///   * `AUTOSHADE_SEND_REFERENCE_IMAGE` -> on, as the standing answer.
    ///
    /// MUTATION: make `analyze_request` hard-code `send_reference_image: true`
    /// (the default arm fails), or `false` (both opt-in arms fail), or drop
    /// either half of the `||` (one arm fails).
    #[test]
    fn the_reference_photo_is_opt_in_on_every_non_gui_surface() {
        const OFF: autoshade::library::EmbeddingSwitch = autoshade::library::EmbeddingSwitch::OFF;
        let quiet = autoshade::config::Config { send_reference_image: false, ..cfg_fixture() };
        assert!(
            !analyze_request(None, None, None, false, false, OFF, &quiet).send_reference_image,
            "with nothing asked, a CLI develop must stay on the TEXT reference — a photograph is \
             never sent because nobody said not to"
        );
        assert!(
            analyze_request(None, None, None, false, true, OFF, &quiet).send_reference_image,
            "--reference-image must reach the request"
        );
        // …and the standing preference, for a user who always wants it. It is
        // read through `Config`, which is where the trust table refuses an
        // ambient photo-pack `.env` the chance to set it.
        let standing = autoshade::config::Config { send_reference_image: true, ..cfg_fixture() };
        assert!(
            analyze_request(None, None, None, false, false, OFF, &standing).send_reference_image,
            "AUTOSHADE_SEND_REFERENCE_IMAGE must reach the request without a flag"
        );
        // The flag never turns it OFF against the standing preference: both are
        // the user asking, and neither is a veto over the other.
        assert!(
            analyze_request(None, None, None, false, true, OFF, &standing).send_reference_image
        );
        // The dial resolver is untouched by it — one axis, one argument.
        let dialled = analyze_request(Some(0.1), Some(0.9), None, false, true, OFF, &quiet);
        assert_eq!((dialled.style, dialled.strength.get()), (0.1, 0.9), "no axis swap");

        // The flag exists on BOTH single-photo commands and nowhere else: the
        // surfaces that must never pay for a second image (`batch`, `eval`,
        // the web handler) build their request through `GradeRequest`'s own
        // constructors, which have no way to reach it.
        for cmd in ["analyze", "auto"] {
            let cli = Cli::try_parse_from(["autoshade", cmd, "p.arw", "--reference-image"])
                .unwrap_or_else(|e| panic!("{cmd} --reference-image must parse: {e}"));
            let got = match cli.command {
                Command::Analyze { reference_image, .. } | Command::Auto { reference_image, .. } => {
                    reference_image
                }
                _ => panic!("`{cmd} --reference-image` parsed as some other subcommand"),
            };
            assert!(got, "{cmd} must carry the flag, not drop it");
            let plain = Cli::try_parse_from(["autoshade", cmd, "p.arw"]).expect("plain parses");
            let off = match plain.command {
                Command::Analyze { reference_image, .. } | Command::Auto { reference_image, .. } => {
                    reference_image
                }
                _ => panic!("`{cmd}` parsed as some other subcommand"),
            };
            assert!(!off, "{cmd} without the flag must be off");
        }
        assert!(
            Cli::try_parse_from(["autoshade", "batch", ".", "--reference-image"]).is_err(),
            "`batch` must have no way to buy a second image per photo"
        );

        // DISCLOSURE. Sending one of the photographer's own photographs is the
        // kind of thing that must never be silent: the rationale names the FILE
        // that went and the extra cost it bought, on every surface that renders
        // a rationale.
        let note = autoshade::rationale::keys::STYLE_REF_IMAGE.replace("{n}", "3");
        assert!(note.contains("3 reference photo(s)"), "the note must COUNT the photos: {note}");
        assert!(note.contains("extra images on each call"), "the cost is disclosed: {note}");
        assert!(!note.contains("{n}"), "every placeholder must be filled: {note}");
        // …and the failure arm says that reference went as words rather than
        // leaving the user to assume a photo went.
        assert!(
            autoshade::rationale::keys::STYLE_REF_IMAGE_FAILED.contains("it went as words only"),
            "{}",
            autoshade::rationale::keys::STYLE_REF_IMAGE_FAILED
        );
    }

    #[test]
    fn cli_match_strength_reaches_the_budget() {
        let cli = Cli::try_parse_from([
            "autoshade",
            "match",
            "source.png",
            "target.png",
            "--strength",
            "1.0",
        ])
        .expect("match strength parses");
        let strength = match cli.command {
            Command::Match { strength, .. } => GradeStrength::from_optional(strength),
            _ => panic!("match parser returned another subcommand"),
        };
        let budget = autoshade::fit::FitBudget::for_strength(strength);
        assert_eq!(budget.ev, 2.5);
        assert_eq!(budget.sat, 60.0);
        assert_eq!(budget.vetoes, autoshade::fit::VetoPolicy::Disclose);
    }
    /// `match --level` is the desktop app's stepped strength: each number and
    /// word parses to its step, the step resolves to exactly the table's row,
    /// it is refused beside any flag it stands for, and without it the
    /// individual flags reach the fit unchanged.
    ///
    /// MUTATION THIS CATCHES: a name dropped from `conflicts_with_all`,
    /// `match_knobs` ignoring the level (or the flags), or `--deep` no
    /// longer implying `--ai-judge`.
    #[test]
    fn match_level_parses_resolves_to_the_table_and_conflicts_with_its_flags() {
        let parse = |extra: &[&str]| {
            let mut args = vec!["autoshade", "match", "source.png", "target.png"];
            args.extend_from_slice(extra);
            Cli::try_parse_from(args)
        };
        let knobs = |extra: &[&str]| match parse(extra).expect("parses").command {
            Command::Match { zoned, regions, ai_judge, deep, strength, level, .. } => {
                (level, match_knobs(level, zoned, regions, ai_judge, deep, strength))
            }
            _ => panic!("match parser returned another command"),
        };
        for l in fit::FitLevel::ALL {
            let s = l.settings();
            let want = MatchKnobs { zoned: s.zoned, regions: s.regions, ai_judge: s.ai_judge, deep: s.deep, strength: Some(s.strength) };
            for spelled in [l.step().to_string(), l.word().to_string()] {
                let (level, k) = knobs(&["--level", &spelled]);
                assert_eq!(level, Some(l), "--level {spelled}");
                assert_eq!(k, want, "--level {spelled}");
            }
        }
        assert!(parse(&["--level", "6"]).is_err() && parse(&["--level", "max"]).is_err());
        for flag in [&["--strength", "0.9"][..], &["--zoned"], &["--regions", "4"], &["--ai-judge"], &["--deep"]] {
            let mut args = vec!["--level", "standard"];
            args.extend_from_slice(flag);
            let err = parse(&args).err().unwrap_or_else(|| panic!("--level with {flag:?} must be refused"));
            assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict, "{flag:?}");
        }
        // Without --level: the flags, unchanged (and --deep brings its review).
        let (level, k) = knobs(&["--zoned", "--regions", "4", "--deep", "--strength", "0.7"]);
        assert_eq!(level, None);
        assert_eq!(k, MatchKnobs { zoned: true, regions: 4, ai_judge: true, deep: true, strength: Some(0.7) });
        let (_, k) = knobs(&[]);
        assert_eq!(
            k,
            MatchKnobs {
                zoned: false,
                regions: autoshade::fit_zoned::semantic::DEFAULT_SEMANTIC_REGIONS,
                ai_judge: false,
                deep: false,
                strength: None,
            },
            "a bare match is the historical global fit"
        );
    }

    /// L09#1 ordering: with a nonexistent RAW, a bad `-o` must fail on the
    /// OUTPUT (pre-pay preflight), never on decode or a paid call.
    #[test]
    fn analyze_and_auto_refuse_a_bad_output_before_the_paid_call() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-prepay-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let off = autoshade::library::EmbeddingSwitch::OFF;
        let req = analyze_request(None, None, None, false, false, off, &cfg_fixture());
        let e = analyze_cmd(Path::new("no-such.arw"), Some(dir.clone()), None, req)
            .unwrap_err()
            .to_string();
        assert!(e.contains("is a directory"), "analyze: {e}");
        let e = auto_cmd(
            Path::new("no-such.arw"),
            Some(dir.join("x.xyz")),
            None,
            pipeline::Guide::Library,
            None,
            None,
            None,
            false,
            false,
            false,
            None,
            None,
            None,
            off,
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("unsupported output format"), "auto: {e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Step 7a, same L09#1 family: `correspond` refuses a bad `-o` on the
    /// OUTPUT — before any decode, and long before the sidecar's first-run
    /// 2.6 GB weight download could start.
    #[test]
    fn correspond_refuses_a_bad_output_before_any_decode() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-corr-prepay-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let e = correspond_cmd(
            Path::new("no-such.arw"),
            Path::new("also-no-such.png"),
            Some(dir.clone()),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("is a directory"), "correspond: {e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R27 Batch-7: `--jobs` exists on both per-photo loops, and its DEFAULT is
    /// each command's pre-Batch-7 concurrency — 1 for `eval` (which was serial)
    /// and 3 for `batch` (which has run a hard-coded three-worker pool since
    /// R26). Anything else would make an unflagged run behave differently from
    /// the release before it, in one direction or the other.
    ///
    /// MUTATION THIS KILLS: copying `default_value_t = 1` onto `batch` (which
    /// reads as the safe choice and silently makes every unflagged library
    /// batch three times slower), or `= 3` onto `eval` (which triples a
    /// measurement run's concurrent spend and peak memory without being asked).
    /// A test that only checked "the flag parses" would pass under both.
    #[test]
    fn jobs_defaults_to_each_commands_existing_concurrency() {
        let jobs_of = |args: [&str; 3]| match Cli::try_parse_from(args)
            .unwrap_or_else(|e| panic!("{args:?} must parse: {e}"))
            .command
        {
            Command::Batch { jobs, .. } | Command::Eval { jobs, .. } => jobs,
            _ => panic!("{args:?} parsed as some other subcommand"),
        };
        assert_eq!(jobs_of(["autoshade", "batch", "dir"]), 3, "batch keeps its R26 pool");
        assert_eq!(jobs_of(["autoshade", "eval", "dir"]), 1, "eval stays serial unless asked");
        // …and the flag is actually wired, on both.
        for cmd in ["batch", "eval"] {
            let cli = Cli::try_parse_from(["autoshade", cmd, "dir", "--jobs", "6"])
                .unwrap_or_else(|e| panic!("{cmd} --jobs 6 must parse: {e}"));
            let got = match cli.command {
                Command::Batch { jobs, .. } | Command::Eval { jobs, .. } => jobs,
                _ => panic!("`{cmd} --jobs` parsed as some other subcommand"),
            };
            assert_eq!(got, 6, "{cmd} must carry --jobs, not drop it");
        }
        // 0 is a typo, not "no workers": the planner floors it at one rather
        // than the parser refusing, so a script that computes the value from
        // `nproc - 1` on a single-core box still runs.
        assert_eq!(autoshade::jobs::plan_with(0, 10, None).jobs, 1);
    }

    /// R29 Batch-2: `--long-edge` is on every command that DELIVERS an image,
    /// and on none that does not.
    ///
    /// The engine has carried `ExportOpts` for several rounds and the desktop
    /// Export panel drove all five of its fields, while all four CLI render
    /// sites passed `None` — so the README had to admit, twice, that resizing
    /// for the web happened in another program. The three commands that hand
    /// the photographer a finished picture (`apply`, `auto`, `batch --render`)
    /// now take the size; `denoise` does not, and `denoise_cmd`'s own doc says
    /// why (its output is a MASTER a later develop reads back, and only its RAW
    /// arm goes through `render_to_file` at all — one flag with two behaviours
    /// decided by a file extension).
    ///
    /// MUTATION THIS KILLS: wiring the flag into the parser and dropping it on
    /// the way to `render_to_file` (every "does it parse" assertion still
    /// passes); folding `0` to `Some(0)` instead of `None`, which the engine
    /// currently absorbs but which makes the CLI and the GUI mean different
    /// things by the same number; letting `--long-edge` also move JPEG quality
    /// or the delivery colour space while wearing the size's name.
    #[test]
    fn long_edge_is_the_export_size_on_the_commands_that_deliver_an_image() {
        let parsed = |args: &[&str]| -> Option<u32> {
            match Cli::try_parse_from(args)
                .unwrap_or_else(|e| panic!("{args:?} must parse: {e}"))
                .command
            {
                Command::Apply { long_edge, .. }
                | Command::Auto { long_edge, .. }
                | Command::Batch { long_edge, .. } => long_edge,
                _ => panic!("{args:?} parsed as some other subcommand"),
            }
        };
        // Carried, not dropped, on all three.
        assert_eq!(
            parsed(&["autoshade", "apply", "p.arw", "r.json", "-o", "x.jpg", "--long-edge", "2048"]),
            Some(2048)
        );
        assert_eq!(parsed(&["autoshade", "auto", "p.arw", "--long-edge", "1600"]), Some(1600));
        assert_eq!(
            parsed(&["autoshade", "batch", "dir", "--render", "--long-edge", "1024"]),
            Some(1024)
        );
        // Omitted stays omitted — an unflagged run is byte-for-byte the run the
        // release before this one made.
        assert_eq!(parsed(&["autoshade", "apply", "p.arw", "r.json", "-o", "x.jpg"]), None);
        assert_eq!(parsed(&["autoshade", "auto", "p.arw"]), None);
        assert_eq!(parsed(&["autoshade", "batch", "dir", "--render"]), None);

        // `batch --long-edge` without `--render` writes no pixels at all, so a
        // size for it is a typo rather than a setting: refused at the parser,
        // the same door `--denoise-strength` without `--denoise` uses.
        let Err(e) = Cli::try_parse_from(["autoshade", "batch", "dir", "--long-edge", "1024"])
        else {
            panic!("a delivery size with no deliverable must be refused");
        };
        let e = e.to_string();
        assert!(e.contains("--render"), "the refusal must name the missing flag: {e}");

        // NOT on `denoise` — see `denoise_cmd`'s doc for the two reasons.
        assert!(
            Cli::try_parse_from(["autoshade", "denoise", "p.arw", "--long-edge", "1024"]).is_err(),
            "denoise delivers a master, not a sized deliverable"
        );

        // A negative size is not a size (u32 at the parser, not a late clamp).
        assert!(Cli::try_parse_from(["autoshade", "auto", "p.arw", "--long-edge", "-1"]).is_err());

        // …and the RESOLUTION of the flag into delivery options, which is the
        // half a parse test cannot see.
        assert_eq!(export_opts(None), None, "omitted = the shipped full-resolution path");
        assert_eq!(
            export_opts(Some(0)),
            None,
            "0 = full resolution, the same spelling the GUI Export panel uses \
             (src/bin/gui/export.rs:445) — not a 0 px deliverable"
        );
        let opts = export_opts(Some(2048)).expect("a positive size is a size");
        assert_eq!(opts.long_edge, Some(2048));
        assert_eq!(
            render::ExportOpts { long_edge: None, ..opts },
            render::ExportOpts::default(),
            "the size flag must move the size and nothing else"
        );
    }

    /// The WIRE, EXECUTED — the one assertion the parse test above cannot make.
    ///
    /// Every assertion in `long_edge_is_the_export_size_…` is satisfied by a
    /// parser that carries the number to a `render_to_file` call still passing
    /// `None`, and that is not hypothetical: dropping `export.as_ref()` in
    /// `apply_cmd` leaves the ENTIRE battery green (measured while writing
    /// this — 749 lib / 13 CLI / 2 / 2 all pass, and only `-D warnings`
    /// notices, because the binding goes unused). So this runs the command and
    /// reads the dimensions off the file it wrote.
    ///
    /// `auto` and `batch --render` build their options through the same
    /// `export_opts` and hand them to the same parameter of the same function;
    /// neither is executable in a test, because both begin with a billed API
    /// call. That is stated rather than papered over.
    #[test]
    fn apply_delivers_at_the_size_it_was_asked_for() {
        let root =
            std::env::temp_dir().join(format!("autoshade-long-edge-wire-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let library = root.join("library");
        std::fs::create_dir_all(&library).unwrap();
        // A baked source: the develop engine takes either, and this keeps the
        // test free of a RAW fixture the repo does not carry.
        let src = library.join("frame.png");
        image::RgbImage::from_fn(400, 300, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 233) as u8])
        })
        .save(&src)
        .unwrap();
        let recipe_p = library.join("r.json");
        std::fs::write(&recipe_p, serde_json::to_string(&EditRecipe::default()).unwrap()).unwrap();

        // The size asked for is the size delivered — 400×300 fitted to a 100 px
        // long edge is 100×75, and the file on disk has to say so.
        let out = root.join("deliver").join("small.png");
        apply_cmd(&src, &recipe_p, &out, Some(100)).unwrap();
        assert_eq!(
            image::image_dimensions(&out).unwrap(),
            (100, 75),
            "--long-edge must reach the engine, not just the parser"
        );

        // …and the three ways of asking for "no resize" all deliver the
        // source's own resolution: omitted, 0, and a cap past the frame.
        for (i, le) in [None, Some(0), Some(9999)].into_iter().enumerate() {
            let p = root.join("deliver").join(format!("full{i}.png"));
            apply_cmd(&src, &recipe_p, &p, le).unwrap();
            assert_eq!(
                image::image_dimensions(&p).unwrap(),
                (400, 300),
                "--long-edge {le:?} must deliver the frame untouched"
            );
        }

        // The store-test pattern: this photo hashes to its own develop dir, and
        // nothing here is entitled to leave one behind.
        let _ = std::fs::remove_dir_all(autoshade::store::develop_dir(&src));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The `--long-edge` help has to answer the three questions a photographer
    /// asks before trusting a resize to a batch they will not watch: which
    /// resampler, does it ever ENLARGE, and what does 0 do. All three are
    /// behaviours this repo already has somewhere else in a different spelling
    /// (`serve`'s preview resizes with `Triangle`, `src/serve.rs:860`), so
    /// "read the code" is not an answer.
    ///
    /// MUTATION THIS KILLS: swapping the export resampler in
    /// `render::render_to_file` without touching the sentence that promises
    /// Lanczos3 — the doc-drift failure `scripts/check_docs.py` exists for,
    /// caught here for a claim that lives in `--help` rather than in a `.md`.
    #[test]
    fn the_long_edge_help_names_the_resampler_and_the_two_edge_cases() {
        use clap::CommandFactory as _;
        let cmd = Cli::command();
        let apply =
            cmd.get_subcommands().find(|c| c.get_name() == "apply").expect("apply subcommand");
        let arg =
            apply.get_arguments().find(|a| a.get_id() == "long_edge").expect("--long-edge arg");
        let help = arg.get_long_help().or_else(|| arg.get_help()).expect("help text").to_string();
        assert!(help.contains("Lanczos3"), "the resampler must be named: {help}");
        assert!(help.contains("upscale"), "the never-enlarge rule must be stated: {help}");
        assert!(help.contains('0'), "what 0 means must be stated: {help}");
    }

    /// L09#4: the `heal --full-res` help names the baked-source downsample
    /// consequence and no longer claims "RAW only" (false since b4c6c30 —
    /// the flag honours baked sources; WITHOUT it a baked input is
    /// thumbnailed to 2048px and saved as the pixel master).
    #[test]
    fn heal_full_res_help_names_the_baked_downsample() {
        use clap::CommandFactory as _;
        let cmd = Cli::command();
        let heal = cmd.get_subcommands().find(|c| c.get_name() == "heal").expect("heal subcommand");
        let arg = heal.get_arguments().find(|a| a.get_id() == "full_res").expect("full-res arg");
        let help = arg.get_long_help().or_else(|| arg.get_help()).expect("help text").to_string();
        assert!(help.contains("baked"), "{help}");
        assert!(help.contains("2048"), "{help}");
        assert!(!help.contains("RAW only"), "{help}");
    }

    /// `apply` takes a Lightroom sidecar, not only the JSON `analyze` writes.
    ///
    /// Every other front end could already render a photographer's own edit:
    /// the desktop app and the web UI import the sidecar when they open a photo
    /// that has one. The CLI could not, which made the one artefact this engine
    /// is built to read the one thing it could not be pointed at — and made the
    /// Lightroom experiment kit unmeasurable, since measuring it means
    /// rendering each case's sidecar and comparing with Lightroom's export of
    /// the same file.
    ///
    /// Both arms are asserted, because the change is a DETECTION: a reader that
    /// took the sidecar branch for everything would pass a one-armed test.
    #[test]
    fn apply_reads_a_lightroom_sidecar_as_well_as_a_recipe_json() {
        let root = std::env::temp_dir()
            .join(format!("autoshade-cli-xmp-recipe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // The photograph need not exist: it is consulted only for the frame
        // turn, and this document declares no orientation of its own.
        let photo = root.join("photo.ARW");

        let side = root.join("edit.xmp");
        std::fs::write(
            &side,
            "\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Adobe XMP Core 5.6-c145\">
 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">
  <rdf:Description rdf:about=\"\"
    xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"
    crs:Version=\"15.5.1\"
    crs:ProcessVersion=\"15.4\"
    crs:Exposure2012=\"+1.50\"
    crs:HasSettings=\"True\"/>
 </rdf:RDF>
</x:xmpmeta>
",
        )
        .unwrap();
        let from_xmp = read_recipe_at(&side, &photo).expect("a sidecar is a recipe file");
        assert!(
            (from_xmp.exposure_ev - 1.5).abs() < 1e-6,
            "the sidecar's +1.50 EV did not arrive: {}",
            from_xmp.exposure_ev
        );

        let js = root.join("recipe.json");
        std::fs::write(&js, "{\"exposure_ev\": -0.75}").unwrap();
        let from_json = read_recipe_at(&js, &photo).expect("the JSON arm still reads");
        assert!(
            (from_json.exposure_ev + 0.75).abs() < 1e-6,
            "the JSON's -0.75 EV did not arrive: {}",
            from_json.exposure_ev
        );

        // An .xmp that is not XMP at all must not be read as one silently: the
        // importer answers a neutral recipe for an unparseable document, which
        // is the disclosed behaviour every other surface already has.
        let junk = root.join("junk.xmp");
        std::fs::write(&junk, "this is not a sidecar").unwrap();
        let neutral = read_recipe_at(&junk, &photo).expect("an unreadable sidecar is not an error");
        assert_eq!(neutral.exposure_ev, EditRecipe::default().exposure_ev);

        let _ = std::fs::remove_dir_all(&root);
    }

    /// 2026-11-19: a recipe FILE handed to `apply` may be an older build's,
    /// whose mask Temp and Tint are on that build's weaker scale: it is
    /// carried over where the file is read, so `apply` renders it as the
    /// build that wrote it did — once, and without touching the file. A
    /// sidecar on the same door is the slider's own numbers and is taken as
    /// it stands.
    ///
    /// MUTATION THIS CATCHES: the carry-over dropped from the JSON arm (the
    /// older file renders its mask Temp about twice as strong), or added to
    /// the sidecar arm.
    #[test]
    fn apply_reads_an_older_builds_recipe_on_this_builds_mask_scale() {
        let root = std::env::temp_dir().join(format!("autoshade-cli-mask-wb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let photo = root.join("photo.ARW"); // need not exist, as above

        let older = r#"{"version":3,"coord_era":2,"schema_era":2,"masks":[{"name":"sky","temperature":48.0,"tint":-20.0}]}"#;
        let js = root.join("older.recipe.json");
        std::fs::write(&js, older).unwrap();
        let read = read_recipe_at(&js, &photo).expect("an older build's recipe reads");
        assert!(
            (read.masks[0].temperature - 25.6).abs() < 1e-4 && read.masks[0].tint == -10.0,
            "{:?}",
            read.masks[0]
        );
        assert_eq!(read.mask_wb_era, autoshade::recipe::MASK_RADIAL_ERA, "no turned radial: stamped current");
        assert_eq!(std::fs::read_to_string(&js).unwrap(), older, "reading a recipe must not rewrite it");
        // Written by this build and read again: nothing moves a second time.
        let current = root.join("current.recipe.json");
        std::fs::write(&current, serde_json::to_string(&read).unwrap()).unwrap();
        assert_eq!(read_recipe_at(&current, &photo).expect("this build's recipe reads"), read);

        let slider = EditRecipe {
            masks: vec![autoshade::recipe::LocalAdjustment {
                name: "sky".into(),
                mask: autoshade::recipe::MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.2, full_x: 0.5, full_y: 0.8 },
                amount: 1.0,
                temperature: 48.0,
                tint: -20.0,
                ..Default::default()
            }],
            ..Default::default()
        };
        let side = root.join("edit.xmp");
        std::fs::write(&side, autoshade::xmp::recipe_to_xmp(&slider)).unwrap();
        let from_xmp = read_recipe_at(&side, &photo).expect("a sidecar is a recipe file");
        assert_eq!(
            (from_xmp.masks[0].temperature, from_xmp.masks[0].tint, from_xmp.mask_wb_era),
            (48.0, -20.0, autoshade::recipe::MASK_RADIAL_ERA),
            "a sidecar's Temp and Tint are taken as they stand"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    /// A sidecar read by `apply` carries the lens profile the desktop app
    /// stamps when it opens the same photo with the same document
    /// (`pipeline::fresh_lens_profile_for_sidecar`), so the switch decides the
    /// GEOMETRY of the render here as it does there. `apply` used to render a
    /// `LensProfileEnable="1"` sidecar with no profile at all — up to ±10 px
    /// off the Lightroom export at 1000 px on a calibration pair.
    ///
    /// Needs a real negative, because with no RAW on disk every toggle is
    /// already off and the stamp would pass whatever it did. Env-gated on the
    /// calibration corpus like every other test of that kind; a JSON recipe
    /// that already carries a profile is read back untouched either way.
    #[test]
    fn apply_stamps_the_sidecar_lens_profile_the_desktop_app_stamps() {
        let root = std::env::temp_dir()
            .join(format!("autoshade-cli-xmp-lens-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let doc = |enable: &str| {
            format!(
                "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">                 <rdf:Description rdf:about=\"\" xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"                  crs:Version=\"15.5.1\" crs:ProcessVersion=\"15.4\" crs:LensProfileEnable=\"{enable}\"                  crs:HasSettings=\"True\"/></rdf:RDF></x:xmpmeta>"
            )
        };

        // The JSON arm: a stamped profile arrives exactly as written.
        let stamped = autoshade::recipe::LensProfile {
            distortion: vec![1.0, 1.01, 1.03],
            distortion_on: true,
            ..Default::default()
        };
        let js = root.join("recipe.json");
        let carried = EditRecipe { lens_profile: stamped.clone(), ..Default::default() };
        std::fs::write(&js, serde_json::to_string(&carried).unwrap()).unwrap();
        let back = read_recipe_at(&js, &root.join("photo.ARW")).expect("the JSON arm reads");
        assert_eq!(back.lens_profile, stamped, "a JSON recipe's own profile is not re-stamped");

        let Some(dir) = autoshade::config::live_env_os("AUTOSHADE_FIT_CALIBRATION_DIR") else {
            eprintln!("skipped: sidecar lens stamp needs AUTOSHADE_FIT_CALIBRATION_DIR");
            let _ = std::fs::remove_dir_all(&root);
            return;
        };
        let raw = std::path::PathBuf::from(dir).join("source.arw");
        if !raw.is_file() {
            eprintln!("skipped: sidecar lens stamp: corpus has no source.arw");
            let _ = std::fs::remove_dir_all(&root);
            return;
        }
        let fresh = pipeline::fresh_lens_profile(&raw);
        assert!(
            fresh.distortion_on && fresh.geometry_active(),
            "premise: the corpus negative carries distortion knots, or the ON arm proves nothing"
        );
        for enable in ["1", "0"] {
            let text = doc(enable);
            let side = root.join(format!("edit-{enable}.xmp"));
            std::fs::write(&side, &text).unwrap();
            let r = read_recipe_at(&side, &raw).expect("a sidecar is a recipe file");
            assert_eq!(
                r.lens_profile,
                pipeline::fresh_lens_profile_for_sidecar(&raw, Some(&text)),
                "LensProfileEnable=\"{enable}\": apply must stamp what the app's open path stamps"
            );
            // The switch decides the profile's distortion; the camera's CA stays
            // either way, as Camera Raw keeps it with the profile off (2026-10-28).
            assert_eq!(
                r.lens_profile.distortion_on,
                enable == "1",
                "LensProfileEnable=\"{enable}\" decides whether the render is distortion-corrected"
            );
            assert_eq!(r.lens_profile.ca_on, fresh.ca_on, "LensProfileEnable=\"{enable}\" leaves the camera's CA");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// R27 L-07. `xmp::describe_import_losses` had two callers and both were
    /// in the GUI: a CLI run that read a Lightroom sidecar holding a brush
    /// mask printed nothing at all about it, while the window said it on
    /// every import. This is the CLI's half of that channel, on the .xmp the
    /// user names to `apply`.
    ///
    /// The fixture is SYNTHETIC (public repo — no user sidecar bytes here).
    /// Its shape follows the reference corpus: a `Correction` whose only
    /// component is a `Mask/Paint`, which Lightroom recomputes from a digest,
    /// so there are no pixels for a third-party reader to take.
    ///
    /// MUTATION THIS CATCHES: drop the `describe_import_losses` call from
    /// `xmp_import_note` and the brush arm goes silent again.
    #[test]
    fn a_lossy_lightroom_sidecar_is_disclosed_on_the_cli() {
        let root = std::env::temp_dir()
            .join(format!("autoshade-cli-import-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        // One correction, one `Mask/Paint` component: `Unrepresentable`.
        let brush = "\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Adobe XMP Core 5.6-c145\">
 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">
  <rdf:Description rdf:about=\"\"
    xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"
    crs:Version=\"15.5.1\"
    crs:ProcessVersion=\"15.4\"
    crs:Exposure2012=\"+0.35\"
    crs:HasSettings=\"True\">
   <crs:MaskGroupBasedCorrections>
    <rdf:Seq>
     <rdf:li>
      <rdf:Description
       crs:What=\"Correction\"
       crs:CorrectionAmount=\"1\"
       crs:CorrectionActive=\"true\"
       crs:CorrectionName=\"Brush 1\"
       crs:LocalExposure2012=\"0.1\">
      <crs:CorrectionMasks>
       <rdf:Seq>
        <rdf:li
         crs:What=\"Mask/Paint\"
         crs:MaskActive=\"true\"
         crs:MaskName=\"Brush 1\"
         crs:MaskBlendMode=\"0\"
         crs:MaskInverted=\"false\"
         crs:MaskValue=\"1\"/>
       </rdf:Seq>
      </crs:CorrectionMasks>
      </rdf:Description>
     </rdf:li>
    </rdf:Seq>
   </crs:MaskGroupBasedCorrections>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
";
        let raw = root.join("lossy.arw");
        std::fs::write(&raw, b"not a real ARW - the note never decodes pixels").unwrap();
        let named = raw.with_extension("xmp");
        let note =
            xmp_import_note(&raw, &named, brush).expect("a brush correction is a disclosed loss");
        assert!(note.contains("Brush 1"), "the sentence must name the correction: {note}");
        assert!(
            note.contains("AI / brush correction(s) skipped"),
            "…and say what it cost: {note}"
        );
        assert!(note.contains("lossy.xmp"), "…and which file it read: {note}");

        // A sidecar with global settings only loses nothing, and says nothing.
        let clean = root.join("clean.arw");
        std::fs::write(&clean, b"stub").unwrap();
        let clean_doc = brush
            .split("   <crs:MaskGroupBasedCorrections>")
            .next()
            .unwrap()
            .to_string()
            + "  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n";
        assert_eq!(
            xmp_import_note(&clean, &clean.with_extension("xmp"), &clean_doc),
            None,
            "a faithful import says nothing"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    /// R28 2b, the CLI half: what the recipe's SIZE CAPS cut on import is
    /// disclosed too, and on its own terms.
    ///
    /// `import_losses` reads the DOCUMENT and cannot see this — the caps run
    /// on the recipe the document produced. The fixture's correction imports
    /// perfectly (an ordinary gradient, no named loss at all), so the only
    /// thing this sentence can be reporting is the clamp; a mask NAME 400
    /// bytes long is the cheapest trip of a size cap there is (`MAX_NAME` =
    /// 256), and the same channel carries the 393 KB dab stream the xmp-side
    /// test exercises.
    ///
    /// MUTATION THIS CATCHES: revert `xmp_import_note` to
    /// `xmp_to_recipe` + a two-element `line`, or revert `xmp_to_recipe`'s
    /// tail to a bare `r.clamp();` — the note goes back to `None` and the
    /// truncation is once again said nowhere.
    #[test]
    fn an_import_truncated_by_the_recipe_caps_is_disclosed_on_the_cli() {
        let root = std::env::temp_dir()
            .join(format!("autoshade-cli-clamp-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let long_name = "N".repeat(400);
        let doc = format!(
            "\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"Adobe XMP Core 5.6-c145\">
 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">
  <rdf:Description rdf:about=\"\"
    xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"
    crs:Version=\"15.5.1\"
    crs:ProcessVersion=\"15.4\"
    crs:HasSettings=\"True\">
   <crs:MaskGroupBasedCorrections>
    <rdf:Seq>
     <rdf:li>
      <rdf:Description
       crs:What=\"Correction\"
       crs:CorrectionAmount=\"1\"
       crs:CorrectionActive=\"true\"
       crs:CorrectionName=\"{long_name}\"
       crs:LocalExposure2012=\"0.1\">
      <crs:CorrectionMasks>
       <rdf:Seq>
        <rdf:li
         crs:What=\"Mask/Gradient\"
         crs:MaskActive=\"true\"
         crs:MaskBlendMode=\"0\"
         crs:MaskInverted=\"false\"
         crs:MaskValue=\"1\"
         crs:ZeroX=\"0.1\" crs:ZeroY=\"0.1\"
         crs:FullX=\"0.9\" crs:FullY=\"0.9\"/>
       </rdf:Seq>
      </crs:CorrectionMasks>
      </rdf:Description>
     </rdf:li>
    </rdf:Seq>
   </crs:MaskGroupBasedCorrections>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"
        );
        let raw = root.join("capped.arw");
        std::fs::write(&raw, b"stub").unwrap();
        std::fs::write(raw.with_extension("xmp"), &doc).unwrap();

        // Premise: nothing about this document is a NAMED import loss, so a
        // sentence here can only come from the clamp.
        assert!(
            autoshade::xmp::import_losses(&doc).is_empty(),
            "premise: the gradient imports whole — {:?}",
            autoshade::xmp::import_losses(&doc)
        );
        let note = xmp_import_note(&raw, &raw.with_extension("xmp"), &doc)
            .expect("a truncated import must not be silent");
        assert!(note.contains("recipe limits then discarded"), "{note}");
        assert!(note.contains("144 string byte(s)"), "400 - 256 = 144: {note}");

        let _ = std::fs::remove_dir_all(&root);
    }

    /// `export-xmp` writes the SAVED develop — not something rebuilt or
    /// guessed — and refuses, each in its own sentence, a photo with nothing
    /// saved, a baked source, and a develop that sits on AI-generated pixels.
    /// `--beside` lands where Lightroom reads it and is never asked about as a
    /// found file afterwards.
    ///
    /// MUTATION THIS CATCHES: export a fresh recipe instead of the saved one,
    /// or drop the AI-pixel refusal from `saved_develop_for_xmp_export`.
    #[test]
    fn export_xmp_writes_the_saved_develop_and_refuses_ai_pixels() {
        let root = std::env::temp_dir()
            .join(format!("autoshade-cli-export-xmp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let photos = root.join("photos");
        let exports = root.join("exports");
        std::fs::create_dir_all(&photos).unwrap();
        let raw = photos.join("export.arw");
        std::fs::write(&raw, b"stub").unwrap();
        let dev = autoshade::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);

        // Nothing saved: refused, nothing written.
        let to = exports.join("export.xmp");
        let err = export_xmp_cmd(&raw, Some(&to), false, false).unwrap_err().to_string();
        assert!(err.contains("no saved develop"), "{err}");
        assert!(!to.exists());

        // A saved develop: exported as saved.
        std::fs::create_dir_all(&dev).unwrap();
        let saved = EditRecipe { exposure_ev: 0.75, ..Default::default() };
        std::fs::write(autoshade::store::recipe_target(&raw), serde_json::to_string(&saved).unwrap())
            .unwrap();
        export_xmp_cmd(&raw, Some(&to), false, false).unwrap();
        let text = std::fs::read_to_string(&to).unwrap();
        assert!(text.contains("crs:Exposure2012=\"0.75\""), "the saved develop: {text}");
        assert!(!raw.with_extension("xmp").exists(), "-o writes nothing beside the photo");

        // --beside: lands where Lightroom reads it, refuses to clobber, and
        // is this app's own file to the detector.
        export_xmp_cmd(&raw, None, true, false).unwrap();
        assert!(raw.with_extension("xmp").exists());
        assert!(matches!(autoshade::store::external_xmp(&raw), autoshade::store::ExternalXmp::None));
        let again = export_xmp_cmd(&raw, None, true, false).unwrap_err().to_string();
        assert!(again.contains("--force"), "{again}");
        export_xmp_cmd(&raw, None, true, true).unwrap();

        // On AI-generated pixels: refused.
        let master = dev.join("generated-1.png");
        std::fs::write(&master, b"png").unwrap();
        autoshade::store::write_pixel_source(&raw, &master, true).unwrap();
        let ai = export_xmp_cmd(&raw, Some(&to), false, false).unwrap_err().to_string();
        assert!(ai.contains("AI-generated pixels"), "{ai}");

        // A baked source: refused.
        let png = photos.join("baked.png");
        std::fs::write(&png, b"png").unwrap();
        let baked = export_xmp_cmd(&png, Some(&to), false, false).unwrap_err().to_string();
        assert!(baked.contains("camera RAW"), "{baked}");

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// Every flag S1 added carries `--help` text, and the library commands say
    /// what they do.
    ///
    /// clap prints a bare `--adherence <ADHERENCE>` for an undocumented flag,
    /// which is indistinguishable from a flag that does nothing. The tiers in
    /// particular cannot be guessed from a 0..1 number: the value picks a NAME
    /// the prompt is told, and the name is not monotone in the way a user would
    /// assume, so the help has to say the bands.
    ///
    /// MUTATION: delete any one of the doc comments on those clap fields and
    /// this fails, naming it.
    #[test]
    fn the_new_cli_surface_documents_itself() {
        use clap::CommandFactory;
        let render = |name: &str| -> String {
            let mut cmd = Cli::command();
            let sub = cmd
                .find_subcommand_mut(name)
                .unwrap_or_else(|| panic!("no `{name}` subcommand"));
            sub.render_long_help().to_string()
        };
        let analyze = render("analyze");
        for (flag, phrase) in [
            ("--guide", "never both"),
            ("--adherence", "Hint"),
            ("--adherence", "Direct"),
            ("--adherence", "Brief"),
            ("--embed", "SigLIP 2 sidecar"),
            ("--no-embed", "without reference"),
        ] {
            assert!(analyze.contains(flag), "analyze must offer {flag}");
            assert!(analyze.contains(phrase), "analyze --help must explain {flag}: missing {phrase:?}");
        }
        // `auto` carries the same three flags and must explain them too.
        let auto = render("auto");
        for phrase in ["Hint", "Direct", "Brief", "SigLIP 2 sidecar", "never both"] {
            assert!(auto.contains(phrase), "auto --help must explain the flag: missing {phrase:?}");
        }
        // `library-build` says what a reference library IS…
        let build = render("library-build");
        assert!(build.contains("FINISHED photos"), "{build}");
        assert!(build.contains("--describe"), "{build}");
        // …and `library-search` says what it prints and that it spends nothing.
        let search = render("library-search");
        for phrase in ["No advisor call", "--style", "library-guided"] {
            assert!(search.contains(phrase), "library-search --help must say {phrase:?}: {search}");
        }
        // No flag on any of them may ship with an empty help line.
        for name in ["analyze", "auto", "library-build", "library-search"] {
            let mut cmd = Cli::command();
            let sub = cmd.find_subcommand_mut(name).unwrap();
            for arg in sub.get_arguments() {
                assert!(
                    arg.get_help().is_some() || arg.get_long_help().is_some(),
                    "`{name} --{}` has no help text",
                    arg.get_id()
                );
            }
        }
    }

    /// The flags reach the REQUEST, as values.
    ///
    /// `--embed` used to be implemented by writing `AUTOSHADE_STYLE_EMBED` into
    /// the process and letting `produce_recipe` read it back, so the flag was a
    /// global side effect and the develop's switch was whatever the last
    /// command (or a parallel test) had written. Now the resolver answers a
    /// value, the request carries it, and the environment is not written at
    /// all — which is what the snapshot below states.
    ///
    /// MUTATION: make `embed_switch` ignore its flag arguments and the
    /// `--no-embed` assertion fails.
    #[test]
    fn cli_adherence_and_embed_flags_reach_the_request() {
        let before = std::env::var_os("AUTOSHADE_STYLE_EMBED");
        let cli = Cli::try_parse_from([
            "autoshade", "analyze", "photo.arw", "--guidance", "warmer",
            "--adherence", "0.2", "--embed",
        ]).expect("the new flags parse");
        match cli.command {
            Command::Analyze { adherence, embed, no_embed, .. } => {
                assert_eq!(adherence, Some(0.2));
                assert!(embed && !no_embed);
                let req = analyze_request(
                    None, None, adherence, false, false, embed_switch(embed, no_embed),
                    &Config::load(),
                );
                assert_eq!(req.adherence.tier(), autoshade::recipe::AdherenceTier::Hint);
                assert!(req.embed.on(), "--embed must reach the request as a value");
            }
            _ => panic!("expected analyze command"),
        }
        // --guide: parsed as the library's spelling; `library` beside a
        // --guidance is refused by the one resolver, not silently dropped.
        let guide_of = |args: &[&str]| match Cli::try_parse_from(args).expect("parses").command {
            Command::Analyze { guide, guidance, .. } | Command::Auto { guide, guidance, .. } => {
                pipeline::Guide::resolve(guide, guidance.as_deref())
            }
            _ => panic!("expected analyze or auto"),
        };
        assert_eq!(guide_of(&["autoshade", "analyze", "p.arw"]).unwrap(), pipeline::Guide::Library);
        assert_eq!(guide_of(&["autoshade", "auto", "p.arw", "--guidance", "warmer"]).unwrap(), pipeline::Guide::Direction);
        assert!(guide_of(&["autoshade", "analyze", "p.arw", "--guide", "library", "--guidance", "warmer"]).is_err());
        assert!(Cli::try_parse_from(["autoshade", "analyze", "p.arw", "--guide", "both"]).is_err());
        // The opposite flag, and the one that used to WRITE the variable.
        let cli = Cli::try_parse_from(["autoshade", "auto", "photo.arw", "--no-embed"])
            .expect("--no-embed parses");
        match cli.command {
            Command::Auto { embed, no_embed, .. } => {
                assert!(!embed && no_embed);
                assert!(
                    !embed_switch(embed, no_embed).on(),
                    "--no-embed must win over whatever the environment says"
                );
            }
            _ => panic!("expected auto command"),
        }
        assert_eq!(
            before,
            std::env::var_os("AUTOSHADE_STYLE_EMBED"),
            "resolving the flags must not write the process environment"
        );
    }

    /// `--describe` reaches the build as a VALUE, and resolving it writes
    /// nothing (S2).
    ///
    /// The phrase pass is a 4.3 GB checkpoint and minutes of GPU time; it must
    /// never start because a stale environment variable said so while the
    /// user typed a plain `library-build`.
    ///
    /// MUTATION THIS KILLS: resolve the switch with `Some(true)` regardless of
    /// the flag (the plain case then comes back on).
    #[test]
    fn cli_describe_flag_reaches_the_build() {
        use autoshade::library::DescribeSwitch;
        let before = std::env::var_os("AUTOSHADE_STYLE_DESCRIBE");
        let switch = |args: &[&str]| -> DescribeSwitch {
            let cli = Cli::try_parse_from(args).expect("the command parses");
            match cli.command {
                // The pref default is FALSE here: the CLI has no preferences file.
                Command::LibraryBuild { describe, .. } => DescribeSwitch::resolve(describe.then_some(true), false),
                _ => panic!("expected library-build"),
            }
        };
        assert!(switch(&["autoshade", "library-build", "finals", "--describe"]).on(), "--describe must reach the build as an ON value");
        assert!(
            !switch(&["autoshade", "library-build", "finals"]).on()
                || autoshade::config::live_env_os("AUTOSHADE_STYLE_DESCRIBE").is_some(),
            "a plain library-build must not describe unless the environment asked for it"
        );
        assert!(!DescribeSwitch::resolve_with(None, false, |_| None).on(), "nothing set: OFF");
        // flag > env > preference, exactly as `AUTOSHADE_STYLE_EMBED` behaves.
        assert!(DescribeSwitch::resolve_with(None, false, |_| Some("1".into())).on(), "an explicit environment override is honoured");
        assert!(!DescribeSwitch::resolve_with(None, true, |_| Some("0".into())).on(), "…and it can turn a stored preference off again");
        assert_eq!(
            before,
            std::env::var_os("AUTOSHADE_STYLE_DESCRIBE"),
            "resolving the switch must not write the process environment"
        );
    }

    /// The search diagnostic prints the develop's own notes through the
    /// pipeline's helpers, not a second spelling of them.
    #[test]
    fn library_search_renders_the_develops_own_notes() {
        let body = include_str!("main.rs")
            .split("fn library_search_cmd(")
            .nth(1)
            .expect("the diagnostic exists")
            .split("\nfn ")
            .next()
            .unwrap();
        for call in ["pipeline::references_note(", "pipeline::style_gap_note(", "library::reference_block(", "lib.search("] {
            assert!(body.contains(call), "the diagnostic must call {call}");
        }
    }

    #[test]
    fn the_manuals_cli_synopsis_matches_every_commands_help() {
        use clap::CommandFactory;
        use std::collections::{BTreeMap, BTreeSet};
        let manual = include_str!("../docs/USER_MANUAL.md");
        let block = manual
            .split("## CLI reference")
            .nth(1)
            .expect("the manual has a CLI reference")
            .split("```text")
            .nth(1)
            .expect("the reference opens a text block")
            .split("```")
            .next()
            .unwrap();
        // A command with commands of its own (`pair measure`, `pair
        // composite`) is compared per nested command, its own flags with
        // each: `autoshade pair measure …` is the line of `pair measure`.
        let cli = Cli::command();
        let flags_of = |c: &clap::Command| -> BTreeSet<String> {
            c.get_arguments()
                .filter(|a| !a.is_hide_set())
                .filter_map(|a| a.get_long())
                .filter(|l| *l != "help" && *l != "version")
                .map(str::to_owned)
                .collect()
        };
        let mut real: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for s in cli.get_subcommands().filter(|s| s.get_name() != "help") {
            let nested: Vec<&clap::Command> = s.get_subcommands().filter(|n| n.get_name() != "help").collect();
            if nested.is_empty() {
                real.insert(s.get_name().to_owned(), flags_of(s));
            }
            for n in nested {
                let mut flags = flags_of(s);
                flags.extend(flags_of(n));
                real.insert(format!("{} {}", s.get_name(), n.get_name()), flags);
            }
        }
        let parents: BTreeSet<&str> = cli.get_subcommands().filter(|s| s.get_subcommands().any(|n| n.get_name() != "help")).map(|s| s.get_name()).collect();
        let mut documented: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for line in block.lines() {
            let mut words = line.split_whitespace();
            if words.next() != Some("autoshade") {
                continue;
            }
            let Some(sub) = words.next() else { continue };
            let key = if parents.contains(sub) { format!("{sub} {}", words.next().unwrap_or_default()) } else { sub.to_owned() };
            let flags = documented.entry(key).or_default();
            for word in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
                if let Some(long) = word.strip_prefix("--").filter(|l| !l.is_empty()) {
                    flags.insert(long.to_owned());
                }
            }
        }
        for (sub, flags) in &real {
            let doc = documented.get(sub).unwrap_or_else(|| panic!("the manual's CLI reference has no `{sub}` line"));
            assert_eq!(doc, flags, "`autoshade {sub}`: the manual's flags against the clap definition");
        }
        for sub in documented.keys() {
            assert!(real.contains_key(sub), "the manual's CLI reference names `{sub}`, which is not a subcommand");
        }
    }
}

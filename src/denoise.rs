//! AI denoise bridge — Rust side of the SCUNet sidecar (`python/denoise.py`).
//!
//! Like [`crate::generative`] (which shells out to OpenAI), this shells out to a
//! local Python process that runs a real-photo denoiser on the GPU. It is a
//! manual, opt-in pixel pre-process for high-ISO / astro / low-light frames — the
//! AI never decides *edits* here, it only removes sensor noise. The deterministic
//! develop pipeline (tone/colour/sharpen) runs in Rust afterward, so denoise
//! always happens BEFORE sharpening (the order that matters).
//!
//! Three entry points:
//!   * [`denoise_mosaic`] — denoise a decoded RAW's SENSOR MOSAIC in place,
//!     before demosaic (`python/denoise_raw.py`, DRUNet, the noise level
//!     measured on the frame; 2026-09-15). The render engine's RAW path.
//!   * [`denoise_buffer`] — denoise an in-memory full-res RGB buffer through
//!     SCUNet (`python/denoise.py`): the baked-source path, and the fallback
//!     for a sensor without a 2×2 Bayer mosaic.
//!   * [`denoise_file`]   — denoise an image file in place to another file (used
//!     when the source is an already-baked PNG/TIFF/JPEG).

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use image::{DynamicImage, GenericImageView, ImageBuffer, Rgb};

use crate::config::Config;

pub(crate) mod hot_pixels;
pub(crate) mod linear_chroma;
pub(crate) mod noise_model;

const SIDECAR_DEFAULT_TIMEOUT_SECS: u64 = 30 * 60;
const SIDECAR_OUTPUT_CAP: usize = 1024 * 1024;

/// Where the SCUNet path starts when nothing chooses a strength — a BAKED
/// source on the CLI's `--strength` / `--denoise-strength`, the web export's
/// `denoise_strength`, and the sidecar's own `--strength` default (pinned to
/// this value textually in the tests below). ONE number for that path.
///
/// 0.5, not 1.0, and the reason is measured (2026-09-13, the user's 61 MP
/// ISO-640 frame): at 1.0 every SCUNet tier the sidecar ships keeps 1–7 % of
/// the frame's high-frequency energy (luma HF std 2.27 → 0.12/255 for
/// `color_real_psnr`) — the rock texture went with the noise. Strength is the
/// sidecar's luma/chroma split (`blend_luma_chroma` in `python/denoise.py`):
/// at 0.5 the colour speckle is gone in full (chroma HF 4.5 → 0.07/255) and
/// half the luminance grain comes back, and the texture with it.
pub const DEFAULT_STRENGTH: f32 = 0.5;

/// RAW luminance-noise removal after demosaic and calibration, in linear
/// light. Every positive value uses the complete clean mosaic at honest sigma;
/// the renderer returns (1-strength) of the original luminance along RGB grey.
/// 0 is the untouched input without a spawn; 1 skips the original's develop.
/// Baked sources keep SCUNet and [`DEFAULT_STRENGTH`].
pub const DEFAULT_STRENGTH_RAW: f32 = 0.71;

/// The default strength for `src`'s path: [`DEFAULT_STRENGTH_RAW`] for a RAW
/// (the mosaic-domain denoiser) and [`DEFAULT_STRENGTH`] for a baked source
/// (SCUNet). The CLI and the web export both answer an absent strength here,
/// so the two surfaces cannot drift.
pub fn default_strength_for(src: &Path) -> f32 {
    if crate::decode::is_raw(src) { DEFAULT_STRENGTH_RAW } else { DEFAULT_STRENGTH }
}

/// The sidecar budget is its OWN variable, not `AUTOSHADE_HTTP_TIMEOUT_SECS`:
/// that one tunes API latency, while a sidecar's first run legitimately spends
/// many minutes downloading a model — a user shortening API timeouts must not
/// silently cap the model download at the same number.
pub(crate) fn sidecar_timeout() -> std::time::Duration {
    // env_or_dotenv: .env-set sidecar budgets kept working when the
    // dotenv stopped writing the process environment (L16#3).
    let seconds = crate::config::env_or_dotenv("AUTOSHADE_SIDECAR_TIMEOUT_SECS")
        .and_then(|s| s.parse().ok())
        .filter(|s: &u64| *s > 0)
        .unwrap_or(SIDECAR_DEFAULT_TIMEOUT_SECS);
    std::time::Duration::from_secs(seconds)
}

/// Wait for a piped child without allowing either time or captured bytes to
/// grow without bound (`Command::output()` offered neither — a stalled helper
/// hung the CLI or GUI worker forever). Keeping the TAIL of each stream
/// preserves the traceback line `sidecar_tail` reports.
///
/// `budget_env` names the env var the timeout message tells the user to
/// raise — hard-coding AUTOSHADE_SIDECAR_TIMEOUT_SECS here sent the claude
/// verifier's users to the wrong knob (it reads AUTOSHADE_HTTP_TIMEOUT_SECS).
/// `group` is the child's [`crate::KillGroup`]: on the kill paths the WHOLE
/// tree dies (before the reaping `wait`, the unix pgid rule), and on every
/// path the group drops here — on Windows that close reaps any straggler
/// still holding the pipes after a normal exit.
pub(crate) fn bounded_child_output(
    mut child: std::process::Child,
    who: &str,
    budget: std::time::Duration,
    budget_env: &str,
    group: Option<crate::KillGroup>,
) -> Result<std::process::Output> {
    fn drain<R: std::io::Read + Send + 'static>(
        reader: Option<R>,
    ) -> std::thread::JoinHandle<(Vec<u8>, bool)> {
        std::thread::spawn(move || {
            let Some(mut reader) = reader else {
                return (Vec::new(), false);
            };
            let mut tail = std::collections::VecDeque::with_capacity(SIDECAR_OUTPUT_CAP);
            // 8 KiB reads: each chunk is far below the cap, so the tail logic
            // below never sees a single over-cap read.
            let mut chunk = [0u8; 8192];
            let mut truncated = false;
            loop {
                let count = match reader.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => count,
                };
                let excess =
                    tail.len().saturating_add(count).saturating_sub(SIDECAR_OUTPUT_CAP);
                if excess > 0 {
                    tail.drain(..excess);
                    truncated = true;
                }
                tail.extend(&chunk[..count]);
            }
            (tail.into_iter().collect(), truncated)
        })
    }

    fn mark_truncated(mut bytes: Vec<u8>, truncated: bool) -> Vec<u8> {
        if !truncated {
            return bytes;
        }
        const MARKER: &[u8] = b"[... output exceeded 1 MiB; tail follows ...]\n";
        let trim = bytes
            .len()
            .saturating_add(MARKER.len())
            .saturating_sub(SIDECAR_OUTPUT_CAP);
        if trim > 0 {
            bytes.drain(..trim);
        }
        let mut marked = Vec::with_capacity(MARKER.len() + bytes.len());
        marked.extend_from_slice(MARKER);
        marked.extend_from_slice(&bytes);
        marked
    }

    // Join a drain thread, but never forever: the DIRECT child being gone
    // does not close the pipes — a descendant it spawned (a launcher script's
    // python, a library worker) inherits them and can hold them open
    // indefinitely, and an unconditional join then hung this caller exactly
    // like the un-deadlined child this function exists to bound. Past the
    // grace the thread is DETACHED (it parks in a blocking read and dies
    // with the pipe or the process); its output is forfeited, disclosed as
    // truncated, to keep the deadline honest. std has no join-with-timeout,
    // so this polls is_finished the same way the try_wait loop below polls
    // the child.
    let join_bounded = |handle: std::thread::JoinHandle<(Vec<u8>, bool)>,
                        stream: &str|
     -> (Vec<u8>, bool) {
        let grace = std::time::Duration::from_secs(2);
        let start = std::time::Instant::now();
        while !handle.is_finished() {
            if start.elapsed() >= grace {
                eprintln!(
                    "⚠ a descendant process still holds the sidecar's {stream} after it exited — \
                     abandoning the drain (output truncated)"
                );
                return (Vec::new(), true);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        handle.join().unwrap_or_default()
    };

    let stdout_thread = drain(child.stdout.take());
    let stderr_thread = drain(child.stderr.take());
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() >= budget => {
                // The TREE first (before the reaping `wait` — the unix pgid
                // rule), then the direct child as the belt.
                if let Some(g) = &group {
                    g.kill_tree();
                }
                let _ = child.kill();
                let _ = child.wait();
                let _ = join_bounded(stdout_thread, "stdout");
                let _ = join_bounded(stderr_thread, "stderr");
                bail!(
                    "{who} timed out after {:.1}s and was killed \
                     (raise {budget_env} if your runs are legitimately slower)",
                    budget.as_secs_f32()
                );
            }
            // A cancel in scope on this thread (`advisor::spend::Cancel`)
            // kills the tree at the next poll, as the deadline does.
            Ok(None) if crate::advisor::spend::cancelled() => {
                if let Some(g) = &group {
                    g.kill_tree();
                }
                let _ = child.kill();
                let _ = child.wait();
                let _ = join_bounded(stdout_thread, "stdout");
                let _ = join_bounded(stderr_thread, "stderr");
                bail!("{who} was stopped: the run was cancelled");
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(200)),
            Err(error) => {
                if let Some(g) = &group {
                    g.kill_tree();
                }
                let _ = child.kill();
                let _ = child.wait();
                let _ = join_bounded(stdout_thread, "stdout");
                let _ = join_bounded(stderr_thread, "stderr");
                return Err(error).with_context(|| format!("poll {who}"));
            }
        }
    };

    let (stdout, stdout_truncated) = join_bounded(stdout_thread, "stdout");
    let (stderr, stderr_truncated) = join_bounded(stderr_thread, "stderr");
    Ok(std::process::Output {
        status,
        stdout: mark_truncated(stdout, stdout_truncated),
        stderr: mark_truncated(stderr, stderr_truncated),
    })
}

/// A failed run may remove a fresh file or a zero-byte claim, but must never
/// delete a pre-existing nonempty deliverable the user could still recover.
pub(crate) fn discard_failed_output(
    output: &Path,
    before: Option<(u64, Option<std::time::SystemTime>)>,
) {
    if matches!(before, None | Some((0, _))) {
        let _ = std::fs::remove_file(output);
    }
}

/// The unique staged sibling a denoise run writes before publishing: the
/// promised deliverable name is shared and deterministic
/// (`out/<stem>.denoised.tif`, keyed by stem alone), so the sidecar must
/// never write it directly. The REAL extension stays LAST — the python
/// sidecar picks cv2's encoder from it. Litter, disclosed: a hard kill can
/// orphan one of these beside the deliverable — the same exposure class as
/// the pre-existing `.part` siblings, and no sweeper exists for either.
fn staged_sibling(out: &Path) -> PathBuf {
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("png");
    let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("denoise");
    out.with_file_name(format!(
        "{stem}.dnstage.{}-{}.{ext}",
        std::process::id(),
        crate::store::next_tmp_seq()
    ))
}

/// Release the caller's 0-byte claim at the promised name — and ONLY a
/// 0-byte claim (the GUI's `unique_out` pre-creates one; failed runs used to
/// eat the 999-name cap). A NONEMPTY file there is a concurrent run's
/// published deliverable and must survive this run's failure — exactly the
/// loss `discard_failed_output` inflicted at the shared name whenever its
/// pre-spawn snapshot predated that publish. The GUI helper's lib-side twin.
///
/// Registered residual (Codex R12 #4): the probe and the remove are two
/// steps, so a concurrent publish renaming onto the name BETWEEN them is
/// still deleted. Closing that fully needs a handle-owned delete
/// disposition, which stable std does not expose on Windows; this window is
/// microseconds where the old shared-name cleanup deleted unconditionally
/// across the whole sidecar runtime.
fn release_empty_claim(p: &Path) {
    if std::fs::metadata(p).is_ok_and(|m| m.len() == 0) {
        let _ = std::fs::remove_file(p);
    }
}

/// Everything the sidecar needs for one run. Built from [`Config`] so the render
/// engine stays decoupled from config/env.
pub struct DenoiseOpts {
    pub python_bin: String,
    /// `python/denoise.py` — SCUNet on developed pixels (the baked-source
    /// path and the non-Bayer fallback).
    pub script: PathBuf,
    /// `python/denoise_raw.py` — DRUNet on the sensor mosaic (the RAW path,
    /// 2026-09-15).
    pub raw_script: PathBuf,
    pub cache: PathBuf,
    /// The SCUNet tier; the mosaic path has one model and ignores it.
    pub model: String,
    /// 0..1, whose LAW depends on the path. On the mosaic ([`denoise_mosaic`])
    /// the renderer returns the original's luminance after demosaic: 0 the
    /// untouched input, every positive value keeps clean chroma, 1 the model's
    /// whole output, default [`DEFAULT_STRENGTH_RAW`]. On developed pixels
    /// ([`denoise_buffer`], since 2026-09-13) the sidecar blends the
    /// LUMINANCE by this amount and takes the model's chroma at
    /// `min(1, 2·strength)` — colour noise is the ugly half and colour detail
    /// is low-frequency, so it goes first (in full from 0.5 up), while
    /// luminance grain returns linearly and brings the texture with it;
    /// default [`DEFAULT_STRENGTH`]. 0 is the identity at every entry (no
    /// spawn; a bare sidecar run reaches the same bytes), 1 the model's whole
    /// output.
    pub strength: f32,
}

impl DenoiseOpts {
    /// `model_override` lets the CLI pick a SCUNet tier; `None` uses the config
    /// default (`color_real_psnr`). Callers with nothing chosen pass
    /// [`DEFAULT_STRENGTH`] — never their own literal.
    pub fn from_config(cfg: &Config, model_override: Option<String>, strength: f32) -> Self {
        DenoiseOpts {
            python_bin: cfg.python_bin.clone(),
            script: PathBuf::from(&cfg.denoise_script),
            raw_script: PathBuf::from(&cfg.denoise_raw_script),
            cache: PathBuf::from(&cfg.weights_dir),
            model: model_override.unwrap_or_else(|| cfg.denoise_model.clone()),
            // clamp KEEPS NaN — a non-finite strength would ship "--strength
            // NaN" to the sidecar instead of honouring the 0..1 contract.
            strength: if strength.is_finite() { strength.clamp(0.0, 1.0) } else { 1.0 },
        }
    }
}

/// Denoise a full-resolution working buffer (sRGB-ENCODED values, nominally
/// `[0,1]` per channel) in place by round-tripping it through the sidecar as
/// a 16-bit PNG (see `temp_path` for why PNG, not TIFF). Boundary, disclosed:
/// the pack clamps to [0,1], so wide-gamut base colours carried as
/// out-of-range values do not survive an AI-denoise round trip — a denoised
/// export of such a photo clips those colours toward sRGB (recorded with the
/// single-working-space item).
pub fn denoise_buffer(opts: &DenoiseOpts, data: &mut [[f32; 3]], w: usize, h: usize) -> Result<()> {
    if data.len() != w * h {
        bail!("denoise_buffer: buffer {} != {}x{}", data.len(), w, h);
    }
    // Strength 0 is the IDENTITY, not "denoise then blend nothing": the
    // 16-bit round trip below clamps to [0,1] and quantises, so a
    // zero-strength pass changed bytes it promised not to touch — wide-gamut
    // values carried out of range were clipped by a no-op (L09-10).
    if opts.strength <= 0.0 {
        return Ok(());
    }
    let tmp_in = temp_path("autoshade_dn_in")?;
    let tmp_out = match temp_path("autoshade_dn_out") {
        Ok(path) => path,
        Err(error) => {
            let _ = std::fs::remove_file(&tmp_in);
            return Err(error);
        }
    };

    // pack [f32;3] -> 16-bit RGB PNG (see temp_path) — clamps to [0,1]
    let mut buf16: Vec<u16> = Vec::with_capacity(w * h * 3);
    for px in data.iter() {
        buf16.push(to_u16(px[0]));
        buf16.push(to_u16(px[1]));
        buf16.push(to_u16(px[2]));
    }
    let img: ImageBuffer<Rgb<u16>, _> = ImageBuffer::from_raw(w as u32, h as u32, buf16)
        .ok_or_else(|| anyhow!("denoise: pack buffer size mismatch"))?;
    let result = (|| -> Result<DynamicImage> {
        DynamicImage::ImageRgb16(img)
            .save(&tmp_in)
            .with_context(|| format!("write denoise input {}", tmp_in.display()))?;
        run_sidecar(opts, &tmp_in, &tmp_out)?;
        // read 16-bit result back into the buffer. The expected dimensions
        // are already known, so derive real limits from them instead of
        // lifting every limit — a wrong-shaped helper output is rejected by
        // the decoder instead of allocated first (the old `no_limits()` let a
        // lying header drive an aborting allocation before the size check).
        let mut reader = image::ImageReader::open(&tmp_out)
            .with_context(|| format!("open denoise output {}", tmp_out.display()))?;
        reader.limits(denoise_output_limits(w, h));
        reader
            .decode()
            .with_context(|| format!("decode denoise output {}", tmp_out.display()))
    })();
    // BOTH temp files go regardless of WHERE the pipeline failed — a partial
    // input/output from a failed save / sidecar / decode used to leak
    // full-resolution frames into the temp dir on every error path.
    let _ = std::fs::remove_file(&tmp_in);
    let _ = std::fs::remove_file(&tmp_out);
    let out = result?;
    let (ow, oh) = out.dimensions();
    if ow as usize != w || oh as usize != h {
        bail!("denoise changed dimensions: {ow}x{oh} != {w}x{h}");
    }
    let rgb16 = out.to_rgb16();
    for (i, px) in rgb16.pixels().enumerate() {
        data[i] = [
            px[0] as f32 / 65535.0,
            px[1] as f32 / 65535.0,
            px[2] as f32 / 65535.0,
        ];
    }
    Ok(())
}

/// Denoise an image file to another file (the sidecar reads/writes the
/// pixels, preserving bit depth). For already-baked PNG/TIFF/JPEG. The
/// input's ICC profile is carried onto the STAGED product before the one
/// publish (review R12-07) — see `carry_icc_onto_staged`.
pub fn denoise_file(opts: &DenoiseOpts, input: &Path, output: &Path) -> Result<()> {
    crate::pipeline::ensure_parent(output)?;
    run_sidecar_carrying(opts, input, output, true, sidecar_timeout())
}

/// The sidecar copies pixel NUMBERS, not colour metadata (its python side
/// has no ICC handling at all) — so a ProPhoto/AdobeRGB input used to come
/// back UNTAGGED and every downstream reader interpreted the wide-gamut
/// numbers as sRGB (L09-11). Re-encodes the already-ACCEPTED decoded pixels
/// onto the STAGED path with the input's profile attached (review R12-07:
/// post-publish re-tagging could fail and leave an untagged product at the
/// promised name). The numbers are still the input-space numbers, so the
/// input's profile is their correct description. `ext` comes from the
/// PROMISED name — the staging sibling's suffix is machinery.
fn carry_icc_onto_staged(
    input: &Path,
    staged: &Path,
    output: &Path,
    img: &image::DynamicImage,
) -> Result<()> {
    use image::ImageEncoder as _;
    let profile = {
        let mut dec = image::ImageReader::open(input)
            .with_context(|| format!("open {}", input.display()))?
            .into_decoder()
            .with_context(|| format!("read image header {}", input.display()))?;
        image::ImageDecoder::icc_profile(&mut dec)
            .with_context(|| format!("read the colour profile of {}", input.display()))?
    };
    let Some(profile) = profile else { return Ok(()) };
    let ext = output.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "tif" | "tiff") {
        eprintln!(
            "⚠ the denoise product .{ext} cannot carry the source ICC profile — its colours \
             may be read as sRGB"
        );
        return Ok(());
    }
    // An encoder that refuses the profile (none of the three does today — the
    // refusal is the trait's default answer, for codecs that cannot carry one)
    // is disclosed the way an incapable extension is above, and the product is
    // still written: the create below truncates `staged`, so bailing here would
    // destroy the very product it was about to re-tag.
    let attach = |refused: Result<(), image::error::UnsupportedError>| {
        if let Err(e) = refused {
            eprintln!(
                "⚠ the denoise product .{ext} cannot carry the source ICC profile ({e}) — its \
                 colours may be read as sRGB"
            );
        }
    };
    let file = std::fs::File::create(staged)
        .with_context(|| format!("re-create {}", staged.display()))?;
    let mut w = std::io::BufWriter::new(file);
    match ext.as_str() {
        "png" => {
            let mut enc = image::codecs::png::PngEncoder::new(&mut w);
            attach(enc.set_icc_profile(profile.clone()));
            enc.write_image(img.as_bytes(), img.width(), img.height(), img.color().into())
                .context("re-encode the denoise product with the source profile")?;
        }
        "jpg" | "jpeg" => {
            let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut w, 95);
            attach(enc.set_icc_profile(profile.clone()));
            enc.write_image(img.as_bytes(), img.width(), img.height(), img.color().into())
                .context("re-encode the denoise product with the source profile")?;
        }
        _ => {
            let mut enc = image::codecs::tiff::TiffEncoder::new(&mut w);
            attach(enc.set_icc_profile(profile.clone()));
            enc.write_image(img.as_bytes(), img.width(), img.height(), img.color().into())
                .context("re-encode the denoise product with the source profile")?;
        }
    }
    use std::io::Write as _;
    w.flush().context("flush the re-encoded product")
}

/// Denoise a source into a full-resolution 16-bit master at `out` (the GUI's
/// 「AI Denoise now」, which lands the master as a new ◈ card, and the CLI's
/// baked arm). A RAW goes through the engine's base develop of `part`
/// (v1.17.0, [`crate::render::base_develop`] — the profile the photograph
/// starts from, which the card's preview develop cannot add later) with the
/// denoise on its sensor mosaic ([`denoise_mosaic`], before demosaic) — the
/// full sensor, always: the ≤2048 px working-copy tier retired on 2026-09-15
/// (user decision), because a master baked from it capped every later export
/// of that card at 2048 px. A baked PNG/TIFF/JPEG is denoised as-is through
/// SCUNet.
pub fn denoise_active(
    opts: &DenoiseOpts,
    input: &Path,
    part: &crate::render::BasePart,
    out: &Path,
) -> Result<()> {
    if crate::decode::is_raw(input) {
        // The only arm that needs no pixels in memory: the full-res develop
        // denoises INSIDE the engine and writes `out` itself (16-bit),
        // stamped with the lens geometry the develop bakes (v1.17.0).
        crate::render::render_master_to_file(
            input,
            part,
            out,
            Some(opts),
            // The shipped channel (R29-1): this is the GUI's interactive
            // "denoise now", one photo at a time on a worker thread of its
            // own — there is no pooled transcript for it to be ordered into.
            crate::diag::stderr(),
        )?;
        return Ok(());
    }
    // A baked source takes the ONE source dispatch (`render::source_pixels`)
    // at its own resolution: decoded rather than handed straight to the
    // sidecar because cv2 ignores EXIF orientation (and imwrite drops the
    // tag), so a portrait phone JPEG came back as a permanently sideways
    // master.
    let img = crate::render::source_pixels(input, None)?;
    let tmp = temp_path("autoshade_denoise_base")?;
    // A DEEP working copy carries the working space's tag
    // (`render::write_working_space`) and the product inherits it
    // (`carry_icc_onto_staged`): `img` is this pipeline's sRGB (the decode
    // transformed any profile the source carried), and an untagged 16-bit
    // master re-read as "16-bit but carries no ICC profile", the warning
    // meant for an editor's ProPhoto export (2026-09-26). An 8-bit copy stays
    // untagged: it reads as sRGB everywhere without one, and carrying a tag
    // onto a JPEG product would re-encode it.
    let deep = !matches!(
        img.color(),
        image::ColorType::Rgb8 | image::ColorType::Rgba8 | image::ColorType::L8 | image::ColorType::La8
    );
    let written = if deep {
        crate::render::write_working_space(&tmp, &img, image::ImageFormat::Png)
    } else {
        img.save(&tmp).map_err(anyhow::Error::from)
    };
    // The working copy carries the source's lens-geometry marker (v1.17.0),
    // which the sidecar's product takes over with its colour profile
    // (`run_sidecar_carrying`): a denoised master is in its source's frame.
    let written = written.and_then(|()| crate::render::carry_baked_geometry(input, &tmp));
    if let Err(e) = written {
        // A failed save can still have created a partial file — don't leak it
        // into the temp dir.
        let _ = std::fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("write denoise input {}", tmp.display()));
    }
    // On disk now: holding the frame through the sidecar kept a second
    // whole-frame copy committed for minutes (2026-09-30, a 60 MP master).
    drop(img);
    let res = denoise_file(opts, &tmp, out);
    let _ = std::fs::remove_file(&tmp);
    res
}

/// What [`denoise_mosaic`] did with a decoded RAW.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MosaicDenoise {
    /// The mosaic was denoised in place — or the strength was 0 and the
    /// identity needed no sidecar.
    Denoised,
    /// This RAW carries no 2×2 Bayer mosaic to denoise (X-Trans, a four-colour
    /// or monochrome sensor, a linear DNG, floating-point samples): the caller
    /// discloses the reason and takes the developed-frame path instead.
    NotApplicable(String),
}

/// The three facts the mosaic sidecar needs about a sensor, read off the
/// decoded RAW by [`mosaic_args`]: the CFA letters at the mosaic origin, the
/// black level under each of those four sites and the white level.
#[derive(Debug, Clone, PartialEq)]
pub struct MosaicArgs {
    /// `RGGB` / `BGGR` / `GRBG` / `GBRG` — the letters at (0,0), (0,1), (1,0), (1,1).
    pub pattern: String,
    /// The black level at each of those four sites, in that order.
    pub black: [f32; 4],
    /// The white level (the smallest, when a file declares one per channel).
    pub white: f32,
}

/// Read the mosaic facts from a RAW's CFA and levels, or say in one sentence
/// why this sensor has no 2×2 Bayer mosaic to pack. Pure, so the refusals are
/// testable without a sensor fixture.
pub fn mosaic_args(
    cfa: &rawler::cfa::CFA,
    black: &rawler::rawimage::BlackLevel,
    white: &rawler::rawimage::WhiteLevel,
) -> std::result::Result<MosaicArgs, String> {
    use rawler::cfa::{CFA_COLOR_B, CFA_COLOR_G, CFA_COLOR_R};
    if (cfa.width, cfa.height) != (2, 2) {
        return Err(format!(
            "a {}×{} {} colour filter array is not a 2×2 Bayer mosaic",
            cfa.width, cfa.height, cfa
        ));
    }
    let mut pattern = String::with_capacity(4);
    for (row, col) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        pattern.push(match cfa.color_at(row, col) {
            c if c == CFA_COLOR_R => 'R',
            c if c == CFA_COLOR_G => 'G',
            c if c == CFA_COLOR_B => 'B',
            _ => return Err(format!("a {cfa} mosaic carries a colour other than R, G and B")),
        });
    }
    let g_on_a_diagonal = {
        let p = pattern.as_bytes();
        (p[0] == b'G' && p[3] == b'G') || (p[1] == b'G' && p[2] == b'G')
    };
    let mut sorted: Vec<char> = pattern.chars().collect();
    sorted.sort_unstable();
    if sorted != ['B', 'G', 'G', 'R'] || !g_on_a_diagonal {
        return Err(format!("a {pattern} mosaic is not one R, one B and two G on a diagonal"));
    }
    // The black level is a `width × height` (× cpp) pattern of its own — one
    // value for the frame, or one per CFA site.
    let bw = black.width.max(1);
    let bh = black.height.max(1);
    let cpp = black.cpp.max(1);
    let level_at = |row: usize, col: usize| -> Option<f32> {
        black
            .levels
            .get(((row % bh) * bw + (col % bw)) * cpp)
            .map(|r| r.as_f32())
    };
    let mut levels = [0.0f32; 4];
    for (i, (row, col)) in [(0, 0), (0, 1), (1, 0), (1, 1)].into_iter().enumerate() {
        levels[i] = level_at(row, col)
            .ok_or_else(|| format!("the file declares no black level for CFA site ({row},{col})"))?;
    }
    let white = white.0.iter().copied().min().ok_or("the file declares no white level")? as f32;
    if levels.iter().any(|b| !b.is_finite() || *b >= white) {
        return Err(format!("the black levels {levels:?} do not sit below the white level {white}"));
    }
    Ok(MosaicArgs { pattern, black: levels, white })
}

/// Cheap applicability check, shared with the renderer BEFORE it develops
/// an original luminance plane. No pixels are copied and no sidecar is run.
pub(crate) fn mosaic_args_for(raw: &rawler::RawImage) -> std::result::Result<MosaicArgs, String> {
    use rawler::rawimage::{RawImageData, RawPhotometricInterpretation as Photo};
    let cfa = match &raw.photometric {
        Photo::Cfa(c) => &c.cfa,
        Photo::LinearRaw => return Err("the file carries demosaiced (linear) data, not a sensor mosaic".into()),
        Photo::BlackIsZero => return Err("a monochrome sensor has no colour mosaic".into()),
    };
    if raw.cpp != 1 {
        return Err(format!("the sensor data has {} samples per pixel, not a mosaic", raw.cpp));
    }
    if !matches!(raw.data, RawImageData::Integer(_)) {
        return Err("the sensor data is floating point".into());
    }
    mosaic_args(cfa, &raw.blacklevel, &raw.whitelevel)
}

/// AI-denoise a decoded RAW's sensor mosaic IN PLACE, before demosaic — the
/// render engine's RAW path (`render_to_image_in`, 2026-09-15).
///
/// Why the mosaic and not the developed frame: measured on the user's
/// ILCE-7RM4A frames, the noise on the mosaic is white per CFA plane and
/// follows `var = a·x + b`, which the sidecar measures on the frame itself
/// (12 000 textureless blocks on a 61 MP frame) and hands to a NON-BLIND
/// model; after demosaic it is spatially correlated, and no sRGB-domain model
/// — the blind SCUNet or a non-blind one — separated it from texture. On the
/// ground-truth benchmark (`scripts/denoise_bench.py`, the measured ISO-640
/// model) this path scored 3.2–4.9 dB above SCUNet 1.0 on the whole frame
/// and 3.1–5.9 dB on the most-detailed blocks.
///
/// The contract with `python/denoise_raw.py` is one 16-bit GRAYSCALE PNG in
/// (the uncropped mosaic, samples as decoded) and one out (same dimensions,
/// same depth), plus the CFA letters and levels from [`mosaic_args`]; the
/// staged-output, exit-0-is-not-success and full-decode acceptance rules are
/// the ones every sidecar bridge follows. Strength 0 is the identity and
/// spawns nothing. A sensor without a 2×2 Bayer mosaic returns
/// [`MosaicDenoise::NotApplicable`] with the reason, and the caller falls back
/// to [`denoise_buffer`] on the developed frame.
pub fn denoise_mosaic(opts: &DenoiseOpts, raw: &mut rawler::RawImage) -> Result<MosaicDenoise> {
    use rawler::rawimage::RawImageData;
    if opts.strength <= 0.0 {
        return Ok(MosaicDenoise::Denoised);
    }
    let args = match mosaic_args_for(raw) {
        Ok(a) => a,
        Err(why) => return Ok(MosaicDenoise::NotApplicable(why)),
    };
    let (w, h) = (raw.width, raw.height);
    let pixels: Vec<u16> = match &raw.data {
        RawImageData::Integer(v) => v.clone(),
        RawImageData::Float(_) => {
            return Ok(MosaicDenoise::NotApplicable("the sensor data is floating point".into()));
        }
    };
    if pixels.len() != w * h {
        bail!("denoise: the mosaic holds {} samples for a {w}x{h} frame", pixels.len());
    }
    if !opts.raw_script.exists() {
        bail!(
            "RAW denoise sidecar not found at {} — run from the project dir or set \
             AUTOSHADE_DENOISE_RAW_SCRIPT.",
            opts.raw_script.display()
        );
    }
    let tmp_in = temp_path("autoshade_dn_mosaic_in")?;
    let staged = match temp_path("autoshade_dn_mosaic_out") {
        Ok(path) => path,
        Err(error) => {
            let _ = std::fs::remove_file(&tmp_in);
            return Err(error);
        }
    };
    // The claim `temp_path` made is a 0-byte file: `sidecar_wrote` reads
    // that snapshot and refuses a run that exited 0 without replacing it.
    let before = crate::artifact_state(&staged);
    let who = "RAW denoise sidecar";
    let result = (|| -> Result<Vec<u16>> {
        let plane = ImageBuffer::<image::Luma<u16>, Vec<u16>>::from_raw(w as u32, h as u32, pixels)
            .ok_or_else(|| anyhow!("denoise: pack mosaic size mismatch"))?;
        DynamicImage::ImageLuma16(plane)
            .save(&tmp_in)
            .with_context(|| format!("write the mosaic {}", tmp_in.display()))?;
        let mut cmd = crate::sidecar_command(&opts.python_bin);
        // `-E`: ignore PYTHON* environment variables (see `run_sidecar_carrying`).
        cmd.arg("-E")
            .arg(&opts.raw_script)
            .arg("--input")
            .arg(&tmp_in)
            .arg("--output")
            .arg(&staged)
            .arg("--pattern")
            .arg(&args.pattern)
            .arg("--black")
            .arg(
                args.black
                    .iter()
                    .map(|b| format!("{b}"))
                    .collect::<Vec<_>>()
                    .join(","),
            )
            .arg("--white")
            .arg(format!("{}", args.white))
            .arg("--strength")
            .arg("1.0000")
            .arg("--cache")
            .arg(&opts.cache);
        // Under the model slot, as every model sidecar (`crate::with_model_slot`).
        let out = crate::with_model_slot(|| {
            crate::run_sidecar_child(
                &mut cmd,
                who,
                &format!("{} {}", opts.python_bin, opts.raw_script.display()),
                sidecar_timeout(),
            )
        })?;
        if !out.status.success() {
            return Err(crate::sidecar_exit_error(who, &out));
        }
        crate::sidecar_wrote(who, &staged, before)?;
        // The product must FULLY decode as a 16-bit grayscale plane of the
        // frame's own dimensions — the same acceptance the developed-frame
        // bridge applies, for the same reason (a header check let a
        // truncated IDAT through).
        let mut reader = image::ImageReader::open(&staged)
            .with_context(|| format!("open the denoised mosaic {}", staged.display()))?;
        reader.limits(denoise_output_limits(w, h));
        let decoded = reader.decode().context("the denoised mosaic does not fully decode")?;
        let DynamicImage::ImageLuma16(plane) = decoded else {
            bail!("the denoised mosaic is not a 16-bit grayscale image ({:?})", decoded.color());
        };
        if (plane.width() as usize, plane.height() as usize) != (w, h) {
            bail!(
                "the denoised mosaic is {}x{} but the frame is {w}x{h}",
                plane.width(),
                plane.height()
            );
        }
        Ok(plane.into_raw())
    })();
    // BOTH temp files go regardless of where the pipeline failed.
    let _ = std::fs::remove_file(&tmp_in);
    let _ = std::fs::remove_file(&staged);
    let pixels = result.with_context(|| format!("{who} product rejected"))?;
    raw.data = RawImageData::Integer(pixels);
    Ok(MosaicDenoise::Denoised)
}

fn run_sidecar(opts: &DenoiseOpts, input: &Path, output: &Path) -> Result<()> {
    run_sidecar_carrying(opts, input, output, false, sidecar_timeout())
}

fn run_sidecar_carrying(
    opts: &DenoiseOpts,
    input: &Path,
    output: &Path,
    carry_icc: bool,
    budget: std::time::Duration,
) -> Result<()> {
    if !opts.script.exists() {
        bail!(
            "denoise sidecar not found at {} — run from the project dir or set \
             AUTOSHADE_DENOISE_SCRIPT.",
            opts.script.display()
        );
    }
    // The sidecar writes a STAGED sibling, never the promised name: that
    // name is shared and deterministic, so two concurrent runs used to
    // interleave into ONE file — and a failing run's cleanup deleted the
    // deliverable a concurrent run had JUST published (the failer's
    // pre-spawn snapshot predated the publish, so it read as removable).
    // The snapshot now guards the staged path — fresh by construction, so
    // the exit-0-no-write refusal keeps its full strength.
    let staged = staged_sibling(output);
    let before = crate::artifact_state(&staged);
    // `crate::sidecar_command` carries the whole child preamble — the `.env`
    // ALLOWLIST, captured stdio, no console flash, a kill group — so this
    // bridge and the three others cannot drift apart. See it for why each of
    // those is not optional.
    let mut cmd = crate::sidecar_command(&opts.python_bin);
    // `-E`: ignore PYTHON* environment variables — a cwd .env's
    // `PYTHONPATH=.` beside a hostile `numpy.py` is code execution at
    // import time (config.rs also protects those vars; two layers).
    cmd.arg("-E")
        .arg(&opts.script)
        .arg("--input")
        .arg(input)
        .arg("--output")
        .arg(&staged)
        .arg("--model")
        .arg(&opts.model)
        .arg("--strength")
        .arg(format!("{:.4}", opts.strength))
        .arg("--cache")
        .arg(&opts.cache);
    // Cost of the shared capture, stated where a reader of THIS bridge will
    // look for it: the CLI no longer sees live model-download progress, only
    // the tail on failure.
    // Under the model slot, as every model sidecar (`crate::with_model_slot`).
    let run = crate::with_model_slot(|| {
        crate::run_sidecar_child(
            &mut cmd,
            "denoise sidecar",
            &format!("{} {}", opts.python_bin, opts.script.display()),
            budget,
        )
    });
    let out = match run {
        Ok(out) => out,
        Err(error) => {
            // A killed/failed run cleans its OWN staging and releases the
            // caller's 0-byte claim at the promised name — never a nonempty
            // file there, which is a concurrent run's published deliverable
            // now that the sidecar cannot write the shared name.
            discard_failed_output(&staged, before);
            release_empty_claim(output);
            return Err(error);
        }
    };
    if !out.status.success() {
        discard_failed_output(&staged, before);
        release_empty_claim(output);
        return Err(crate::sidecar_exit_error("denoise sidecar", &out));
    }
    // Exit 0 alone is NOT success: THIS run must have produced the artifact
    // (`crate::sidecar_wrote`). Without the pre-spawn snapshot, a sidecar
    // that wrote nothing still "succeeded" whenever the deterministic
    // deliverable name already held an EARLIER export — the check passed on
    // the stale file and the CLI presented last week's pixels as this run's.
    let wrote = crate::sidecar_wrote("denoise sidecar", &staged, before);
    if let Err(e) = wrote {
        discard_failed_output(&staged, before);
        release_empty_claim(output);
        return Err(e);
    }
    // A written artifact is still not a DELIVERABLE (L09-12, tightened by
    // review R12-07): the product must FULLY DECODE (a truncated IDAT walks
    // straight past a header check), match the input's dimensions, keep its
    // CHANNEL COUNT (RGB16-for-RGBA16 silently destroys alpha) and its
    // per-channel bit depth. The decoded pixels are reused for the ICC
    // carriage below, so the full decode is not a second pass.
    let accepted = (|| -> Result<image::DynamicImage> {
        let (iw, ih) = image::image_dimensions(input)
            .with_context(|| format!("read dimensions of {}", input.display()))?;
        let img =
            image::open(&staged).context("the denoise product does not fully decode")?;
        if (img.width(), img.height()) != (iw, ih) {
            bail!(
                "the denoise product is {}x{} but the input is {iw}x{ih}",
                img.width(),
                img.height()
            );
        }
        let in_color = {
            let dec = image::ImageReader::open(input)?.into_decoder()?;
            image::ImageDecoder::color_type(&dec)
        };
        let out_color = img.color();
        if out_color.channel_count() < in_color.channel_count() {
            bail!(
                "the denoise product has {} channel(s) where the input has {} — dropped \
                 channels (alpha) must not be published",
                out_color.channel_count(),
                in_color.channel_count()
            );
        }
        let per = |c: image::ColorType| c.bits_per_pixel() / u16::from(c.channel_count());
        if per(out_color) < per(in_color) {
            bail!(
                "the denoise product dropped to {}-bit channels from the input's {}-bit — \
                 the sidecar contract preserves bit depth",
                per(out_color),
                per(in_color)
            );
        }
        Ok(img)
    })();
    let decoded = match accepted {
        Ok(img) => img,
        Err(e) => {
            discard_failed_output(&staged, before);
            release_empty_claim(output);
            return Err(e.context("denoise sidecar product rejected"));
        }
    };
    // ICC carriage happens on the STAGED file, BEFORE the one publish
    // (review R12-07): the old post-publish re-encode could fail and leave
    // an untagged product at the promised name behind an error return.
    if carry_icc
        && let Err(e) = carry_icc_onto_staged(input, &staged, output, &decoded)
    {
        discard_failed_output(&staged, before);
        release_empty_claim(output);
        return Err(e.context("denoise product could not carry the source colour profile"));
    }
    drop(decoded);
    // The lens-geometry marker, on the STAGED file for the same reason
    // (v1.17.0): a denoise is pixel for pixel in its input's frame, and a
    // product published without the marker would be read in the sensor frame.
    if let Err(e) = crate::render::carry_baked_geometry(input, &staged) {
        discard_failed_output(&staged, before);
        release_empty_claim(output);
        return Err(e.context("denoise product could not carry the source's lens geometry"));
    }
    // Publish: ONE rename moves the finished bytes onto the promised name,
    // replacing the caller's 0-byte claim (or an older deliverable) in a
    // single step — concurrent runs can no longer interleave into the
    // shared name, and this run's failure paths never touch it.
    // durable_replace (L03): the staged result is fsynced before the
    // rename and the dir entry after — a denoise master referenced by a
    // durably-saved develop must survive the same power cut the JSON does.
    if let Err(e) = crate::store::durable_replace(&staged, output) {
        // The staged result SURVIVES a failed publish and the error names
        // it (Codex R12 #5): on Windows a viewer holding the destination
        // open without delete sharing fails this rename, and deleting the
        // staging here turned that transient conflict into total loss of a
        // minutes-long GPU result.
        release_empty_claim(output);
        return Err(e).with_context(|| {
            format!(
                "publish denoise output {} — the finished result is kept at {}",
                output.display(),
                staged.display()
            )
        });
    }
    Ok(())
}

fn temp_path(tag: &str) -> Result<PathBuf> {
    for _ in 0..1024 {
        let mut path = std::env::temp_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        // 16-bit PNG interchange: unambiguous for both cv2 and the image crate
        // (no TIFF predictor-tag mismatch), still lossless and full bit depth.
        // `create_new` CLAIMS the name atomically — a predictable PID+counter
        // path in the shared temp dir could be pre-created by another local
        // account (and a crash-orphaned twin from a recycled PID could be
        // read back as this photo's result).
        path.push(format!(
            "{tag}_{}_{}_{}.png",
            std::process::id(),
            stamp,
            unique()
        ));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        match options.open(&path) {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("claim denoise temp {}", path.display()));
            }
        }
    }
    bail!("could not claim a unique denoise temporary file after 1024 attempts")
}

/// Monotonic-ish suffix so two buffers in one process don't collide (no RNG dep).
fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

/// Decoder limits derived from the frame we EXPECT back — a wrong-shaped or
/// lying-header helper output is refused by the decoder instead of allocated.
fn denoise_output_limits(w: usize, h: usize) -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(u32::try_from(w).unwrap_or(u32::MAX));
    limits.max_image_height = Some(u32::try_from(h).unwrap_or(u32::MAX));
    let pixels = u64::try_from(w)
        .unwrap_or(u64::MAX)
        .saturating_mul(u64::try_from(h).unwrap_or(u64::MAX));
    // Six bytes hold RGB16; the remaining allowance covers decoder staging
    // without returning to the old unlimited allocation policy.
    limits.max_alloc = Some(
        pixels
            .saturating_mul(16)
            .saturating_add(16 * 1024 * 1024),
    );
    limits
}

fn to_u16(v: f32) -> u16 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u16
}

#[cfg(test)]
mod tests {

    fn write_png(path: &std::path::Path, w: u32, h: u32) {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([90, 90, 90])))
            .save(path)
            .unwrap();
    }

    /// A stand-in "sidecar" that copies a prepared product onto the staged
    /// path (arg %6 / $6 — python_bin is invoked as
    /// `<bin> -E <script> --input <in> --output <staged> …`).
    fn copying_stand_in(dir: &std::path::Path, product: &str) -> std::path::PathBuf {
        #[cfg(windows)]
        {
            let p = dir.join("copy.bat");
            std::fs::write(
                &p,
                format!("@copy /y \"%~dp0{product}\" \"%~6\" >nul\r\n@exit /b 0\r\n"),
            )
            .unwrap();
            p
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join("copy.sh");
            std::fs::write(
                &p,
                format!("#!/bin/sh\ncp \"$(dirname \"$0\")/{product}\" \"$6\"\nexit 0\n"),
            )
            .unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        }
    }

    fn stand_in_opts(dir: &std::path::Path, bin: std::path::PathBuf) -> DenoiseOpts {
        let script = dir.join("denoise.py");
        std::fs::write(&script, "# stand-in\n").unwrap();
        DenoiseOpts {
            python_bin: bin.to_string_lossy().into_owned(),
            script,
            raw_script: dir.join("denoise_raw.py"),
            cache: dir.join("cache"),
            model: "stand-in".into(),
            strength: 1.0,
        }
    }

    /// R12-07: a product that HEADER-parses but cannot fully decode (a
    /// truncated IDAT) must be refused — header checks alone published it.
    #[test]
    fn a_truncated_denoise_product_is_refused() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-denoise-trunc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A real 8×8 PNG, cut 20 bytes short: the header (and its declared
        // dimensions) survive, the pixel data does not.
        let whole = dir.join("whole.png");
        write_png(&whole, 8, 8);
        let bytes = std::fs::read(&whole).unwrap();
        std::fs::write(dir.join("product.png"), &bytes[..bytes.len() - 20]).unwrap();
        let opts = stand_in_opts(&dir, copying_stand_in(&dir, "product.png"));
        let input = dir.join("in.png");
        write_png(&input, 8, 8);
        let output = dir.join("out.png");

        let err = denoise_file(&opts, &input, &output).unwrap_err();
        assert!(
            format!("{err:#}").contains("fully decode"),
            "the acceptance decodes the whole product: {err:#}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R12-07: a product that silently DROPS channels (RGB for an RGBA
    /// input destroys alpha) must be refused — bits-per-channel alone
    /// compared RGB16 and RGBA16 as equal.
    #[test]
    fn a_channel_dropping_denoise_product_is_refused() {
        let dir = crate::test_dir("denoise-chan");
        write_png(&dir.join("product.png"), 8, 8); // RGB product
        let opts = stand_in_opts(&dir, copying_stand_in(&dir, "product.png"));
        let input = dir.join("in.png"); // RGBA input
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            8,
            8,
            image::Rgba([90, 90, 90, 128]),
        ))
        .save(&input)
        .unwrap();
        let output = dir.join("out.png");

        let err = denoise_file(&opts, &input, &output).unwrap_err();
        assert!(
            format!("{err:#}").contains("channel"),
            "dropped alpha is refused: {err:#}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// L09-10: strength 0 is byte-identical identity — no clamp, no
    /// quantisation, no sidecar (the opts point at nothing runnable, which
    /// would fail loudly if the pipeline ran).
    #[test]
    fn zero_strength_denoise_is_the_identity() {
        let opts = DenoiseOpts {
            python_bin: "definitely-not-a-real-python".into(),
            script: std::path::PathBuf::from("no-such-script.py"),
            raw_script: std::path::PathBuf::from("no-such-raw-script.py"),
            cache: std::path::PathBuf::new(),
            model: "m".into(),
            strength: 0.0,
        };
        let mut data = [[1.2f32, 0.5, -0.1]];
        denoise_buffer(&opts, &mut data, 1, 1).expect("identity needs no sidecar");
        assert_eq!(
            data,
            [[1.2f32, 0.5, -0.1]],
            "out-of-range values survive untouched — nothing was clamped or quantised"
        );
    }

    /// L09-12: a product whose dimensions differ from the input is refused —
    /// a 1×1 PNG must never be published as this photo's master.
    #[test]
    fn a_wrong_size_denoise_product_is_refused() {
        let dir = crate::test_dir("denoise-accept");
        write_png(&dir.join("product.png"), 1, 1);
        let opts = stand_in_opts(&dir, copying_stand_in(&dir, "product.png"));
        let input = dir.join("in.png");
        write_png(&input, 8, 8);
        let output = dir.join("out.png");

        let err = denoise_file(&opts, &input, &output).unwrap_err();
        assert!(
            format!("{err:#}").contains("but the input is 8x8"),
            "the acceptance names the mismatch: {err:#}"
        );
        assert!(
            !output.exists() || std::fs::metadata(&output).unwrap().len() == 0,
            "the wrong-size product was not published"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// L09-11: the input's ICC profile rides onto the product — the sidecar
    /// copies input-space numbers, and untagged wide-gamut numbers read as
    /// sRGB everywhere downstream.
    #[test]
    fn the_denoise_product_carries_the_inputs_icc_profile() {
        use image::ImageEncoder as _;
        let dir =
            std::env::temp_dir().join(format!("autoshade-denoise-icc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The stand-in's product: same dims, NO profile (the sidecar's own
        // output never carries one).
        write_png(&dir.join("product.png"), 8, 8);
        let opts = stand_in_opts(&dir, copying_stand_in(&dir, "product.png"));

        // The input carries a (dummy but structurally present) ICC profile.
        let profile = b"fake-icc-profile-bytes".to_vec();
        let input = dir.join("in.png");
        {
            let file = std::fs::File::create(&input).unwrap();
            let mut enc = image::codecs::png::PngEncoder::new(std::io::BufWriter::new(file));
            enc.set_icc_profile(profile.clone()).unwrap();
            let img = image::RgbImage::from_pixel(8, 8, image::Rgb([90, 90, 90]));
            enc.write_image(img.as_raw(), 8, 8, image::ExtendedColorType::Rgb8).unwrap();
        }
        let output = dir.join("out.png");
        denoise_file(&opts, &input, &output).expect("the stand-in product is accepted");

        let mut dec = image::ImageReader::open(&output)
            .unwrap()
            .into_decoder()
            .unwrap();
        let carried = image::ImageDecoder::icc_profile(&mut dec).unwrap();
        assert_eq!(
            carried.as_deref(),
            Some(profile.as_slice()),
            "the product now carries the input's profile"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A baked source's DEEP working copy is written with the working space's
    /// tag and the master inherits it; it came out untagged and re-read as
    /// "16-bit but carries no ICC profile" (2026-09-26). An 8-bit copy stays
    /// untagged, so a JPEG product is never re-encoded to carry a tag.
    /// MUTATION: write the working copy with `img.save(&tmp)` whatever its
    /// depth (the deep half fails), or through `write_working_space` always
    /// (the 8-bit half fails).
    #[test]
    fn a_deep_baked_denoise_master_carries_the_working_space_tag() {
        let tag_of = |p: &std::path::Path| {
            let mut dec = image::ImageReader::open(p).unwrap().into_decoder().unwrap();
            image::ImageDecoder::icc_profile(&mut dec).unwrap()
        };
        let deep = image::DynamicImage::ImageRgb16(image::ImageBuffer::from_fn(8, 8, |x, y| {
            image::Rgb([(x * 4000) as u16, (y * 4000) as u16, 30000])
        }));
        for (name, img, want) in [
            ("deep", deep.clone(), Some(crate::render::SRGB_ICC)),
            ("flat", image::DynamicImage::ImageRgb8(deep.to_rgb8()), None),
        ] {
            let dir = crate::test_dir(&format!("denoise-tag-{name}"));
            // The stand-in's product: the same frame, untagged, as the
            // sidecar writes it.
            img.save(dir.join("product.png")).unwrap();
            let opts = stand_in_opts(&dir, copying_stand_in(&dir, "product.png"));
            let input = dir.join("in.png");
            img.save(&input).unwrap();
            let out = dir.join("out.png");
            denoise_active(&opts, &input, &crate::render::BasePart::default(), &out).expect("the stand-in product is accepted");
            assert_eq!(tag_of(&out).as_deref(), want, "{name}: the master's tag");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    use super::*;

    /// A unique-per-test fixture dir — `crate::test_dir` carries the
    /// concurrent-test-process rationale.
    fn tdir(tag: &str) -> PathBuf {
        crate::test_dir(&format!("dn-test-{tag}"))
    }

    /// A stand-in "python" that exits 0 and, if `writes`, writes the sidecar's
    /// `--output` argument (argv position 6 — position 1 is the `-E`
    /// isolation flag the real spawn passes). Platform ceremony lives in
    /// `crate::write_stand_in` since step 7a.
    fn stand_in(dir: &Path, writes: bool) -> String {
        if writes {
            crate::write_stand_in(
                dir,
                "writing",
                "@echo denoised-bytes>\"%~6\"\r\n@exit /b 0\r\n",
                "printf denoised-bytes > \"$6\"\nexit 0\n",
            )
        } else {
            crate::write_stand_in(dir, "noop", "@exit /b 0\r\n", "exit 0\n")
        }
    }

    /// A stand-in that models a CONCURRENT publisher: it writes fixed
    /// bytes to the FINAL deliverable name (ignoring the staged `--output`
    /// it was handed) and exits with `code`.
    fn stand_in_publishing(dir: &Path, target: &Path, code: i32) -> String {
        crate::write_stand_in(
            dir,
            &format!("publish{code}"),
            &format!(
                "@echo another runs pixels>\"{}\"\r\n@exit /b {code}\r\n",
                target.display()
            ),
            &format!("printf 'another runs pixels' > \"{}\"\nexit {code}\n", target.display()),
        )
    }

    fn opts_for(dir: &Path, writes: bool) -> DenoiseOpts {
        // The script must merely exist — run_sidecar refuses a missing one
        // before it ever spawns.
        let script = dir.join("denoise.py");
        std::fs::write(&script, "# stand-in\n").unwrap();
        DenoiseOpts {
            python_bin: stand_in(dir, writes),
            script,
            raw_script: dir.join("denoise_raw.py"),
            cache: dir.join("cache"),
            model: "color_real_psnr".into(),
            strength: 1.0,
        }
    }

    /// M-D1: the `crate::sidecar_wrote` call removed from `run_sidecar` — a
    /// sidecar that exits 0 WITHOUT writing must be an error, not
    /// "denoised -> <a file that does not exist>". (Found live by an E2E
    /// canary: the CLI printed success for a file that was never written.)
    #[test]
    fn a_sidecar_that_exits_zero_without_writing_is_refused() {
        let dir = tdir("noop");
        let opts = opts_for(&dir, false);
        let input = dir.join("in.png");
        std::fs::write(&input, b"not-really-a-png").unwrap();

        let err = run_sidecar(&opts, &input, &dir.join("out.png")).unwrap_err().to_string();
        assert!(err.contains("exited 0 but wrote no output"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The MISSING-sidecar arm, pinned as a returned `Err` (R24 batch 2).
    ///
    /// The round's material gathering reported this arm printing `Error: …`
    /// while the process exited 0 — an exit code scripts and CI read as
    /// success. It does not reproduce: `denoise_cmd` propagates both arms with
    /// `?`, `main` returns `anyhow::Result`, and a live run refuses with exit 1
    /// on a baked input and on a RAW, in bash and in PowerShell alike. What
    /// there WAS no coverage for is the property that makes that true, and the
    /// one historical instance of this class in this codebase (`batch_cmd`
    /// swallowing every per-photo failure into exit 0, 16-lane scan L09) was a
    /// missing test, not a missing `?`. So the property is a test now: the
    /// refusal must arrive as `Err` at the PUBLIC entry the CLI calls, not as
    /// an `eprintln` plus `Ok(())` further in.
    #[test]
    fn a_missing_sidecar_script_is_an_error_not_a_printed_warning() {
        let dir = tdir("nosidecar");
        let mut opts = opts_for(&dir, true);
        opts.script = dir.join("this-script-does-not-exist.py");
        let input = dir.join("in.png");
        write_png(&input, 8, 8);
        let out = dir.join("out.png");

        // `denoise_active` is what `main::denoise_cmd`'s baked arm calls…
        let err = denoise_active(&opts, &input, &crate::render::BasePart::default(), &out).unwrap_err().to_string();
        assert!(err.contains("denoise sidecar not found"), "{err}");
        // …and no deliverable may be left behind claiming otherwise.
        assert!(!out.exists(), "a refused denoise must not publish an output");
        // The RAW arm reaches the same refusal through `render_to_file`, so
        // the arm below it is pinned directly rather than through a sensor
        // fixture this repo does not carry.
        assert!(denoise_file(&opts, &input, &out).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M-D4: the check replaced by an unconditional refusal (or pointed at
    /// the wrong path) — a sidecar that DOES write its output must succeed.
    /// Without this positive control the negative tests pass under a mutant
    /// that fails every real denoise.
    #[test]
    fn a_sidecar_that_writes_its_output_succeeds() {
        let dir = tdir("writes");
        // Real images since L09-12: the acceptance now verifies the product
        // decodes and matches the input's dimensions, so the old junk-bytes
        // fixture would (rightly) be refused.
        write_png(&dir.join("product.png"), 8, 8);
        let opts = stand_in_opts(&dir, copying_stand_in(&dir, "product.png"));
        let input = dir.join("in.png");
        write_png(&input, 8, 8);
        let output = dir.join("out.png");

        run_sidecar(&opts, &input, &output).unwrap();
        assert!(std::fs::metadata(&output).unwrap().len() > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M-D3: the pre-spawn snapshot dropped — the CLI's deliverable names are
    /// deterministic (`out/<stem>.denoised.tif`), so an EARLIER export at the
    /// path made the plain existence check "succeed" while the sidecar wrote
    /// nothing, presenting last run's pixels as this run's result.
    #[test]
    fn a_stale_deliverable_cannot_stand_in_for_a_missing_write() {
        let dir = tdir("stale");
        let opts = opts_for(&dir, false);
        let input = dir.join("in.png");
        std::fs::write(&input, b"not-really-a-png").unwrap();
        let output = dir.join("out.png");
        std::fs::write(&output, b"an earlier successful export").unwrap();

        let err = run_sidecar(&opts, &input, &output).unwrap_err().to_string();
        // Staged now: a missing write is refused as "no output" (the staged
        // sibling is fresh by construction) — and the stale deliverable
        // SURVIVES, where the old direct-write cleanup could delete it.
        assert!(err.contains("exited 0 but wrote no output"), "{err}");
        assert!(
            std::fs::read(&output).unwrap().starts_with(b"an earlier successful export"),
            "a failed run must not touch the promised name"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// L01/L10: the promised deliverable name is shared — a concurrent run's
    /// just-published file used to be DELETED by this run's failure cleanup
    /// (the failer's pre-spawn snapshot predated the publish, so it read as
    /// removable), and an exit-0-no-write sidecar had the other run's bytes
    /// accepted as its own result. The "concurrent publisher" is modelled by
    /// a stand-in that writes the FINAL name and fails — no threads, no
    /// timing luck.
    #[test]
    fn another_runs_published_deliverable_survives_this_runs_failure() {
        let dir = tdir("crossrun");
        let output = dir.join("out.png");
        let input = dir.join("in.png");
        std::fs::write(&input, b"not-really-a-png").unwrap();

        let mut opts = opts_for(&dir, false);
        opts.python_bin = stand_in_publishing(&dir, &output, 1);
        assert!(run_sidecar(&opts, &input, &output).is_err());
        assert!(
            std::fs::read(&output).unwrap().starts_with(b"another runs pixels"),
            "a failing run deleted a concurrent run's published deliverable"
        );

        // The exit-0 variant: the other run's bytes must not be presented
        // as THIS run's result — and they still survive the refusal.
        opts.python_bin = stand_in_publishing(&dir, &output, 0);
        let err = run_sidecar(&opts, &input, &output).unwrap_err().to_string();
        assert!(err.contains("exited 0 but wrote no output"), "{err}");
        assert!(std::fs::read(&output).unwrap().starts_with(b"another runs pixels"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// M-D2 at the integration layer: the GUI claims its output name first
    /// (`unique_out` creates a 0-byte file), so the arm a GUI user actually
    /// hits is "exists but empty" — it must refuse too.
    #[test]
    fn a_preclaimed_empty_output_the_sidecar_never_fills_is_refused() {
        let dir = tdir("claimed");
        let opts = opts_for(&dir, false);
        let input = dir.join("in.png");
        std::fs::write(&input, b"not-really-a-png").unwrap();
        let output = dir.join("out.png");
        std::fs::write(&output, b"").unwrap(); // the claim file

        let err = run_sidecar(&opts, &input, &output).unwrap_err().to_string();
        // Staged now: refused as "no output" (the fresh staged sibling was
        // never written), and the 0-byte claim is RELEASED so failed runs
        // stop eating the 999-name cap.
        assert!(err.contains("exited 0 but wrote no output"), "{err}");
        assert!(!output.exists(), "the empty claim must be released on failure");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stalled_sidecar_is_killed_and_its_claim_is_released() {
        let dir = tdir("timeout");
        #[cfg(windows)]
        let stalled = {
            let path = dir.join("stalled.bat");
            std::fs::write(&path, "@echo off\r\n:again\r\ngoto again\r\n").unwrap();
            path.to_string_lossy().into_owned()
        };
        #[cfg(not(windows))]
        let stalled = {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.join("stalled.sh");
            std::fs::write(&path, "#!/bin/sh\nwhile :; do :; done\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path.to_string_lossy().into_owned()
        };

        let mut opts = opts_for(&dir, false);
        opts.python_bin = stalled;
        let input = dir.join("in.png");
        std::fs::write(&input, b"not-really-a-png").unwrap();
        let output = dir.join("out.png");
        std::fs::write(&output, b"").unwrap();

        let started = std::time::Instant::now();
        let error = run_sidecar_carrying(
            &opts,
            &input,
            &output,
            false,
            std::time::Duration::from_millis(100),
        )
        .unwrap_err()
        .to_string();

        assert!(error.contains("timed out"), "{error}");
        // Mechanism, not wall clock (clearing A3): the old `elapsed < 5 s`
        // ceiling measured the scheduler — spawn plus the two 2 s drain
        // graces left ~1 s of headroom and false-redded loaded batteries.
        // The kill itself is structural (kill_tree + kill + wait before the
        // bail) and is proven here by the refusal text and the released
        // claim; what IS deterministic is the lower bound — an instant
        // error would mean the 100 ms deadline never armed.
        assert!(
            started.elapsed() >= std::time::Duration::from_millis(100),
            "the deadline must actually elapse before the kill ({:?})",
            started.elapsed()
        );
        assert!(
            !output.exists(),
            "a killed run must release its unreferenced output claim"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn denoise_decode_limits_are_derived_from_the_expected_frame() {
        let limits = denoise_output_limits(320, 200);
        assert_eq!(limits.max_image_width, Some(320));
        assert_eq!(limits.max_image_height, Some(200));
        assert_eq!(
            limits.max_alloc,
            Some(320u64 * 200 * 16 + 16 * 1024 * 1024)
        );
    }

    #[test]
    fn denoise_temp_paths_are_atomically_claimed() {
        let path = temp_path("autoshade-dn-test-claim").unwrap();
        assert!(path.exists(), "temp_path must return an already-owned claim");
        let error = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        let _ = std::fs::remove_file(path);
    }

    // ── L11 sidecar-hardening source invariants ─────────────────────────────
    // The fixes live in python/denoise.py and this repo has no Python test
    // runner, so the gate is the established source-invariant idiom
    // (include_str! + non-vacuity assertions, as advisor/mod.rs:1344 does for
    // its own file): a regression edit to the sidecar fails a Rust test.
    const SIDECAR_SRC: &str =
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/python/denoise.py"));

    /// Every dict key on the same line as an entry of the named table, e.g.
    /// `"color_25": …` between `NAME = {` and the closing `}`.
    fn py_table_keys(name: &str) -> Vec<String> {
        let start = SIDECAR_SRC
            .find(&format!("{name} = {{"))
            .unwrap_or_else(|| panic!("{name} table missing"));
        let body = &SIDECAR_SRC[start..];
        // The closing brace at line start — an f-string VALUE's own `}`
        // (WEIGHT_URLS embeds {_BASE}) must not truncate the table.
        let end = body.find("\n}").expect("table closes");
        body[..end]
            .lines()
            .filter_map(|l| {
                let l = l.trim();
                let key = l.strip_prefix('"')?;
                Some(key[..key.find('"')?].to_string())
            })
            .collect()
    }

    /// L11#3: every downloadable weight is SHA-256 pinned AND byte-capped —
    /// a partial pin would leave live unpinned download paths reachable from
    /// the --model flag.
    #[test]
    fn scunet_weight_downloads_are_all_sha256_pinned() {
        let urls = py_table_keys("WEIGHT_URLS");
        let pins = py_table_keys("WEIGHT_SHA256");
        let sizes = py_table_keys("WEIGHT_BYTES");
        assert!(urls.len() >= 5, "extractor non-vacuity: {urls:?}");
        assert_eq!(urls, pins, "every URL key has a digest, none extra");
        assert_eq!(urls, sizes, "every URL key has a byte cap, none extra");
        // Every VALUE in the digest table is 64 lowercase hex chars —
        // validated per entry, not filtered by length (a filter let a
        // 63-char typo pass silently; Codex L11-4).
        let start = SIDECAR_SRC.find("WEIGHT_SHA256 = {").unwrap();
        let body = &SIDECAR_SRC[start..];
        let body = &body[..body.find("\n}").unwrap()];
        let mut digests = 0;
        for line in body.lines() {
            let t = line.trim();
            if t.starts_with('"')
                && let Some(v) = t.rsplit('"').nth(1)
                && !pins.iter().any(|k| k == v)
            {
                digests += 1;
                assert_eq!(v.len(), 64, "digest wrong length: {v}");
                assert!(
                    v.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                    "digest not lowercase hex: {v}"
                );
            }
        }
        assert_eq!(digests, pins.len(), "one validated digest per pinned model");
    }

    /// L11#3/#5: no weight ever goes through the raw downloader — the
    /// verified fetch (which also re-hashes an EXISTING cache) is the only
    /// channel, and it carries the byte cap.
    #[test]
    fn the_denoise_sidecar_never_downloads_a_weight_unverified() {
        assert!(
            !SIDECAR_SRC.contains("_download(WEIGHT_URLS["),
            "a weight download bypasses the verified fetch"
        );
        assert!(
            SIDECAR_SRC.matches("_fetch_verified(").count() >= 3,
            "def + the network file + the weights"
        );
        assert!(
            SIDECAR_SRC.contains("def _download(url, dest, max_bytes):"),
            "the downloader takes its cap"
        );
        assert!(
            SIDECAR_SRC.contains("done > max_bytes"),
            "the cap is enforced in-stream"
        );
    }

    /// L11#5: a server that closes early must not publish a SHORT file onto
    /// the cache name — the refusal sits textually BEFORE the publish.
    #[test]
    fn a_truncated_weight_download_is_never_published() {
        let refusal = SIDECAR_SRC
            .find("done != total")
            .expect("the truncation refusal exists");
        let publish = SIDECAR_SRC
            .find("os.replace(tmp, dest)")
            .expect("the publish exists");
        assert!(refusal < publish, "the refusal must guard the publish");
    }

    /// L11#5, the other half: that refusal must compare like with like.
    /// `Content-Length` counts the bytes ON THE WIRE while `iter_content`
    /// yields DECODED ones, so on a compressing host they are different
    /// numbers - raw.githubusercontent.com sends 2908 for the 11445-byte
    /// pinned network file, and v0.23.2 through v1.2.5 refused that correct
    /// download as "stopped at 11445 of 2908 bytes", which is why AI denoise
    /// could not fetch its model onto a cold cache at all. The request asks
    /// for an unencoded body so the header means what the check assumes;
    /// drop the header and the refusal above starts firing on every
    /// compressing endpoint the five sidecars fetch from.
    #[test]
    fn the_sidecar_downloader_asks_for_an_unencoded_body() {
        assert!(
            SIDECAR_SRC.contains("\"Accept-Encoding\": \"identity\""),
            "the downloader must ask for an unencoded body"
        );
        assert!(
            SIDECAR_SRC.contains("Content-Encoding"),
            "a response that arrives encoded anyway must be read as sizeless"
        );
    }

    // ── Our own copy of every pinned download (2026-09-19) ─────────────────
    //
    // Every model here is fetched from somebody else's server at a pinned
    // revision, and a pin is exactly what makes a vanished upstream
    // unrecoverable: nothing else on the internet is that revision. So the
    // pinned bytes also live in repos of ours, and `python/_mirror.py` is the
    // one table that says where. Read as TEXT, like the sidecars themselves:
    // the python suites are local, the Rust battery is what CI runs.

    const MIRROR_SRC: &str =
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/python/_mirror.py"));

    /// The verified fetch tries OUR copy first and the upstream after it.
    /// Both halves matter: the mirror is why a model whose upstream went away
    /// still installs, and the fallback is why a mirror that is stale, wrong
    /// or unreachable costs nothing. The digest is what makes the order a
    /// preference rather than a trust decision — every source is hashed
    /// against the same pin, inside the same loop.
    ///
    /// MUTATION: put the single `url` back in the loop header and this fails.
    #[test]
    fn the_verified_fetch_tries_our_copy_before_the_upstream() {
        assert!(SIDECAR_SRC.contains("import _mirror"), "denoise.py must bind the table");
        assert!(
            SIDECAR_SRC.contains("for source in _mirror.sources(url):"),
            "the verified fetch must walk the source list, not one URL"
        );
        let src = crate::lf_text(SIDECAR_SRC);
        let body = &src[src.find("for source in _mirror.sources(url):").unwrap()..];
        let body = &body[..body.find("\n\ndef ").unwrap_or(body.len())];
        assert!(
            body.contains("got = _sha256(dest)") && body.contains("if got == want_sha256:"),
            "every source is hashed against the same pin, inside the loop"
        );
        assert!(
            MIRROR_SRC.contains("def sources(url):") && MIRROR_SRC.contains("def mirror_of(url):"),
            "python/_mirror.py must expose the two functions the fetch binds"
        );
    }

    /// Every mirror coordinate is a FULL 40-hex commit hash, exactly as the
    /// upstream pins are. A mirror named by a branch would drift out from
    /// under the digest and turn a silent fallback into a download nobody
    /// pinned.
    #[test]
    fn every_mirror_coordinate_is_a_full_commit_hash() {
        let mut n = 0;
        for part in MIRROR_SRC.split("/resolve/").skip(1) {
            let hex: String = part.chars().take_while(|c| *c != '/').collect();
            assert_eq!(hex.len(), 40, "mirror coordinate {hex:?} is not a full commit hash");
            assert!(
                hex.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                "mirror coordinate {hex:?} is not lowercase hex"
            );
            n += 1;
        }
        assert!(n >= 13, "extractor non-vacuity: found {n} coordinates");
    }

    /// The upstream sources this family EXECUTES — SCUNet's network file,
    /// DRUNet's, and the block library it imports — each have a copy of ours
    /// at the same pinned commit. These are the downloads where a dead
    /// upstream is worst: the weights are inert without the architecture that
    /// loads them, and a moving branch is exactly what the commit pin exists
    /// to refuse.
    ///
    /// MUTATION: re-pin either commit without mirroring it and this names the
    /// file and the hash.
    #[test]
    fn every_executed_upstream_source_has_a_copy_of_ours() {
        let mut n = 0;
        for (what, src) in [("denoise.py", SIDECAR_SRC), ("denoise_raw.py", RAW_SIDECAR_SRC)] {
            for line in src.lines() {
                let t = line.trim();
                for key in ["NETWORK_COMMIT = \"", "BASICBLOCK_COMMIT = \""] {
                    let Some(rest) = t.strip_prefix(key) else { continue };
                    let hex: String = rest.chars().take_while(|c| *c != '"').collect();
                    assert_eq!(hex.len(), 40, "{what}: {hex:?} is not a full commit hash");
                    assert!(
                        MIRROR_SRC.contains(&hex),
                        "{what}: the upstream commit {hex} it EXECUTES from has no copy of ours"
                    );
                    n += 1;
                }
            }
        }
        assert_eq!(n, 3, "extractor non-vacuity: two network files and one block library");
        // And the weights beside them: the KAIR v1.0 release assets.
        assert!(
            SIDECAR_SRC.contains("_BASE = \"https://github.com/cszn/KAIR/releases/download/v1.0\""),
            "extractor non-vacuity: denoise.py still fetches the KAIR v1.0 assets"
        );
        assert!(
            MIRROR_SRC.contains("https://github.com/cszn/KAIR/releases/download/v1.0/"),
            "the KAIR release assets have no copy of ours"
        );
    }

    /// The strength's meaning lives in ONE function of the sidecar, and its
    /// default is THE default (2026-09-13): the luma/chroma split is what
    /// makes 0.5 a usable answer (a plain blend at 0.5 left chroma HF at
    /// 2.26/255 — visible colour speckle — where the split leaves 0.07), and
    /// a sidecar default drifting from `DEFAULT_STRENGTH` would make a bare
    /// `python denoise.py` run answer differently from every Rust entry.
    /// `python/test_denoise.py` (local, not CI) pins the arithmetic.
    #[test]
    fn the_sidecar_blends_luma_by_strength_and_takes_chroma_first() {
        assert!(
            SIDECAR_SRC.contains("def blend_luma_chroma(den, rgb, s):"),
            "the split blend law must exist under its documented name"
        );
        assert!(
            SIDECAR_SRC.contains("den = blend_luma_chroma(den, rgb, s)"),
            "main() must route the strength through the split law"
        );
        assert!(
            !SIDECAR_SRC.contains("den = s * den + (1.0 - s) * rgb"),
            "the plain per-channel blend must not come back beside the split"
        );
        let default = format!("ap.add_argument(\"--strength\", type=float, default={DEFAULT_STRENGTH:?},");
        assert!(
            SIDECAR_SRC.contains(&default),
            "the sidecar's own --strength default must be DEFAULT_STRENGTH ({DEFAULT_STRENGTH}): \
             the line was not found as {default:?}"
        );
        assert!(
            (0.0..=1.0).contains(&DEFAULT_STRENGTH) && DEFAULT_STRENGTH == 0.5,
            "the measured default (see its doc) is 0.5"
        );
    }

    /// L11#5: day-old orphaned `.part` files (a hard kill skips the python
    /// `finally`) are reclaimed — on the dest prefix ONLY, so the sweep can
    /// never touch the image-output .part names in the user's out/ dir.
    #[test]
    fn orphaned_download_parts_are_reclaimed() {
        assert!(SIDECAR_SRC.contains("def _reclaim_stale_parts(dest):"));
        assert!(
            // Re-pointed 2026-09-19 with the source list (`_mirror.sources`)
            // and 2026-09-24 with the cached-copy check hoisted above that
            // loop: the rule is that the sweep is the FIRST thing the verified
            // fetch does, and the line that follows it — the check of the
            // cached copy, before any source is asked — is how this file
            // proves it.
            crate::lf_text(SIDECAR_SRC).contains("_reclaim_stale_parts(dest)\n    tried = []\n    if os.path.exists(dest):"),
            "the sweep runs at the top of every verified fetch"
        );
        assert!(
            SIDECAR_SRC.contains("glob.escape(dest)"),
            "globbing on the dest prefix, never a bare *.part"
        );
    }

    /// L11#4: a torch too old for weights_only=True is REFUSED, never
    /// degraded to an unsandboxed pickle load (a log line on a captured
    /// stderr that only surfaces on failure reaches nobody).
    #[test]
    fn denoise_sidecar_never_loads_weights_without_weights_only() {
        let loads: Vec<&str> = SIDECAR_SRC
            .lines()
            .filter(|l| l.contains("torch.load("))
            .collect();
        assert!(!loads.is_empty(), "extractor non-vacuity");
        for l in &loads {
            assert!(l.contains("weights_only=True"), "unsandboxed load: {l}");
        }
        assert!(SIDECAR_SRC.contains("refusing to load the SCUNet weights"));
        assert!(!SIDECAR_SRC.contains("loading the weight pickle unsandboxed"));
    }

    /// L11#7b: every sidecar spawn is wrapped in a kill-group — the timeout
    /// must reap the whole tree (torch workers survived the direct-child
    /// kill), and a NEW spawn site must join the rule.
    ///
    /// The rule is about the SPAWN, not about a spelling. v1.2.4 moved the
    /// ceremony into `crate::sidecar_command` / `crate::run_sidecar_child`, so
    /// the two python bridges stopped spelling it themselves — and this test,
    /// which asked each file for the literal names, failed on the change that
    /// made the rule harder to break. Each spawning file must now do ONE of
    /// two things: go through the shared executor, or arm and assign itself
    /// (`advisor/claude.rs`, whose child is a `claude` CLI rather than a
    /// python sidecar and which reads its stdout as a stream). The executor is
    /// checked for still doing both by `lib::sidecar_executor_tests`.
    ///
    /// MUTATION: replace `crate::sidecar_command(` in `denoise.rs` with
    /// `std::process::Command::new(` and this names the file.
    #[test]
    fn every_sidecar_spawn_is_wrapped_in_a_kill_group() {
        // Assembled needles: denoise.rs scans its own text, so literal
        // needles here would match themselves (the advisor/mod.rs rule).
        let arm = format!("arm{}kill_group", '_');
        let assign = format!("assign{}kill_group", '_');
        let door = format!("crate::sidecar{}command(", '_');
        let run = format!("crate::run{0}sidecar{0}child(", '_');
        for (name, src) in [
            ("denoise.rs", include_str!("denoise.rs")),
            ("segment.rs", include_str!("segment.rs")),
            ("advisor/claude.rs", include_str!("advisor/claude.rs")),
        ] {
            let src = crate::source_before_tests(src);
            let through_the_door = src.contains(&door) && src.contains(&run);
            let by_hand = src.contains(&arm) && src.contains(&assign);
            assert!(
                through_the_door || by_hand,
                "{name} spawns a child without a kill-group: it neither goes through the \
                 shared sidecar executor nor arms and assigns one itself"
            );
        }
    }

    // ── The RAW-mosaic bridge (2026-09-15) ──────────────────────────────────
    // `denoise_mosaic` hands the frame's sensor mosaic to python/denoise_raw.py
    // before demosaic. The refusals and the in-place replacement are testable
    // on a synthetic RawImage with a copying stand-in for the sidecar; the
    // sidecar itself is pinned by its source text, the way denoise.py is.

    const RAW_SIDECAR_SRC: &str =
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/python/denoise_raw.py"));

    /// A synthetic decoded RAW: `w×h` Bayer samples under `pattern`, the
    /// black level(s) given (one for the frame, or one per CFA site) and one
    /// white level — everything the bridge reads.
    pub(super) fn bayer_fixture(pattern: &str, w: usize, h: usize, black: &[u16], white: u32) -> rawler::RawImage {
        use rawler::cfa::{PlaneColor, CFA};
        use rawler::decoders::Camera;
        use rawler::rawimage::{BlackLevel, CFAConfig, RawImageData, RawPhotometricInterpretation, WhiteLevel};
        let data: Vec<u16> = (0..w * h).map(|i| 600 + (i * 37 % 900) as u16).collect();
        let (bw, bh) = if black.len() == 4 { (2, 2) } else { (1, 1) };
        rawler::RawImage::new_with_data(
            Camera::new(),
            RawImageData::Integer(data),
            w,
            h,
            1,
            [1.0, 1.0, 1.0, f32::NAN],
            RawPhotometricInterpretation::Cfa(CFAConfig::new(&CFA::new(pattern), &PlaneColor::new("RGB"))),
            Some(BlackLevel::new(black, bw, bh, 1)),
            Some(WhiteLevel::new(vec![white])),
            false,
        )
    }

    /// [`stand_in_opts`] plus a RAW sidecar script on disk (the bridge refuses
    /// a missing one before it spawns) and the strength under test.
    fn mosaic_opts(dir: &std::path::Path, bin: std::path::PathBuf, strength: f32) -> DenoiseOpts {
        let mut opts = stand_in_opts(dir, bin);
        std::fs::write(&opts.raw_script, "# stand-in\n").unwrap();
        opts.strength = strength;
        opts
    }

    fn samples(raw: &rawler::RawImage) -> Vec<u16> {
        match &raw.data {
            rawler::RawImageData::Integer(v) => v.clone(),
            _ => panic!("integer samples expected"),
        }
    }

    /// Held by every test that makes `autoshade_dn_mosaic_*` temp files
    /// (`cargo test` runs one binary's tests on parallel threads): the
    /// counting test for its whole body, the slot test around its mosaic half,
    /// whose temp file exists for the 300 ms it waits on the slot. A poisoned
    /// lock is recovered so one failure does not cascade into the other.
    static MOSAIC_TEMP: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// How many mosaic temp files THIS PROCESS is holding. Scoped by pid on
    /// purpose: the system temp directory is shared, and the release battery
    /// runs the calibration lane beside the default one, so a bare name match
    /// counts the other lane's in-flight files and the assertion below fails
    /// for a reason that has nothing to do with the code under test.
    /// `temp_path` writes `{tag}_{pid}_{stamp}_{n}.png`, so the pid segment is
    /// the scope; inside one process the tests that make mosaic temp files
    /// hold [`MOSAIC_TEMP`], so none of them is in flight while this counts.
    fn mosaic_temp_files() -> usize {
        let mine = format!("_{}_", std::process::id());
        std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.starts_with("autoshade_dn_mosaic_") && n.contains(&mine)
            })
            .count()
    }

    /// The sidecar's three facts come off the decoded RAW: the CFA letters at
    /// the mosaic origin in row-major order, the black level under each of
    /// those four sites (a per-site pattern read as such, one frame value
    /// repeated) and the smallest declared white level.
    #[test]
    fn mosaic_args_read_the_letters_and_the_per_site_levels() {
        use rawler::cfa::CFA;
        use rawler::rawimage::{BlackLevel, WhiteLevel};
        let one = BlackLevel::new(&[512u16], 1, 1, 1);
        let white = WhiteLevel::new(vec![16383u32]);
        for pattern in ["RGGB", "BGGR", "GRBG", "GBRG"] {
            let args = super::mosaic_args(&CFA::new(pattern), &one, &white).unwrap();
            assert_eq!(args.pattern, pattern);
            assert_eq!(args.black, [512.0; 4]);
            assert_eq!(args.white, 16383.0);
        }
        let sites = BlackLevel::new(&[512u16, 513, 514, 515], 2, 2, 1);
        let args =
            super::mosaic_args(&CFA::new("RGGB"), &sites, &WhiteLevel::new(vec![16383u32, 15000, 16383])).unwrap();
        assert_eq!(args.black, [512.0, 513.0, 514.0, 515.0]);
        assert_eq!(args.white, 15000.0, "the smallest per-channel white level");
    }

    /// No 2×2 Bayer mosaic, no mosaic denoise — each refusal says why, so the
    /// render's fallback to the developed-frame path can disclose it.
    #[test]
    fn mosaic_args_refuse_a_sensor_without_a_bayer_mosaic() {
        use rawler::cfa::CFA;
        use rawler::rawimage::{BlackLevel, WhiteLevel};
        let black = BlackLevel::new(&[512u16], 1, 1, 1);
        let white = WhiteLevel::new(vec![16383u32]);
        // X-Trans: a 6×6 array.
        let xtrans = CFA::new("GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG");
        let why = super::mosaic_args(&xtrans, &black, &white).unwrap_err();
        assert!(why.contains("6×6"), "{why}");
        // Two greens on one row are not a Bayer mosaic even at 2×2.
        let why = super::mosaic_args(&CFA::new("RGBG"), &black, &white).unwrap_err();
        assert!(why.contains("two G on a diagonal"), "{why}");
        // A four-colour (RGBE) array.
        let why = super::mosaic_args(&CFA::new("RGEB"), &black, &white).unwrap_err();
        assert!(why.contains("other than R, G and B"), "{why}");
        // Levels that cannot be right.
        let why = super::mosaic_args(&CFA::new("RGGB"), &BlackLevel::new(&[20000u16], 1, 1, 1), &white)
            .unwrap_err();
        assert!(why.contains("below the white level"), "{why}");
    }

    /// SINGLE-FLIGHT: both denoise bridges — SCUNet on developed pixels and
    /// DRUNet on the mosaic — queue on the process-wide model slot.
    /// MUTATION THIS KILLS: drop `crate::with_model_slot` from either
    /// `run_sidecar_carrying` or `denoise_mosaic`.
    #[test]
    fn both_denoise_bridges_wait_for_the_model_slot() {
        let dir = std::env::temp_dir().join(format!("autoshade-dn-slot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let opts = mosaic_opts(&dir, dir.join("no-such-python"), 1.0);
        let input = dir.join("in.png");
        std::fs::write(&input, b"not-really-a-png").unwrap();
        let output = dir.join("out.png");
        crate::assert_bridge_waits_for_model_slot(|| {
            assert!(super::run_sidecar(&opts, &input, &output).is_err());
        });
        let mut raw = bayer_fixture("RGGB", 8, 6, &[512], 16383);
        {
            let _temps = MOSAIC_TEMP.lock().unwrap_or_else(|e| e.into_inner());
            crate::assert_bridge_waits_for_model_slot(|| {
                assert!(super::denoise_mosaic(&opts, &mut raw).is_err());
            });
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Strength 0 is the identity and spawns nothing — no python, no script,
    /// no temp files; the samples are untouched.
    #[test]
    fn a_zero_strength_mosaic_denoise_spawns_nothing() {
        let dir = std::env::temp_dir().join(format!("autoshade-dn-mosaic-zero-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut raw = bayer_fixture("RGGB", 8, 6, &[512], 16383);
        let before = samples(&raw);
        let mut opts = stand_in_opts(&dir, dir.join("no-such-python"));
        opts.strength = 0.0;
        assert!(!opts.raw_script.exists(), "premise: no sidecar script either");
        assert_eq!(super::denoise_mosaic(&opts, &mut raw).unwrap(), super::MosaicDenoise::Denoised);
        assert_eq!(samples(&raw), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A RAW without a Bayer mosaic is not an error: the bridge says why and
    /// the render takes the developed-frame path. A missing sidecar script on
    /// a real mosaic IS an error, named with its override variable.
    #[test]
    fn a_raw_without_a_bayer_mosaic_takes_the_developed_frame_path() {
        use rawler::rawimage::RawPhotometricInterpretation as Photo;
        let dir = std::env::temp_dir().join(format!("autoshade-dn-mosaic-na-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let opts = stand_in_opts(&dir, dir.join("no-such-python"));
        let not_applicable = |raw: &mut rawler::RawImage| match super::denoise_mosaic(&opts, raw).unwrap() {
            super::MosaicDenoise::NotApplicable(why) => why,
            super::MosaicDenoise::Denoised => panic!("a sensor without a mosaic was 'denoised'"),
        };
        let mut raw = bayer_fixture("RGGB", 8, 6, &[512], 16383);
        raw.photometric = Photo::LinearRaw;
        assert!(not_applicable(&mut raw).contains("linear"));
        raw.photometric = Photo::BlackIsZero;
        assert!(not_applicable(&mut raw).contains("monochrome"));
        let mut raw = bayer_fixture("RGBG", 8, 6, &[512], 16383);
        assert!(not_applicable(&mut raw).contains("two G on a diagonal"));
        let mut raw = bayer_fixture("RGGB", 8, 6, &[512], 16383);
        raw.cpp = 3;
        assert!(not_applicable(&mut raw).contains("samples per pixel"));
        // A real mosaic with no sidecar on disk: an error, not a silent skip.
        let mut raw = bayer_fixture("RGGB", 8, 6, &[512], 16383);
        let err = format!("{:#}", super::denoise_mosaic(&opts, &mut raw).unwrap_err());
        assert!(err.contains("AUTOSHADE_DENOISE_RAW_SCRIPT"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The product replaces the sensor samples in place — and only a product
    /// that fully decodes as a 16-bit grayscale plane of the frame's own
    /// dimensions does; a wrong-size or RGB product is refused with the
    /// samples untouched, and both temp files are gone either way.
    #[test]
    fn a_denoised_mosaic_replaces_the_samples_in_place_or_is_refused() {
        let _temps = MOSAIC_TEMP.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("autoshade-dn-mosaic-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let temps = mosaic_temp_files();
        let (w, h) = (8u32, 6u32);
        let product: Vec<u16> = (0..w * h).map(|i| 1000 + i as u16 * 3).collect();
        let plane = |data: Vec<u16>, h: u32| {
            image::DynamicImage::ImageLuma16(
                image::ImageBuffer::<image::Luma<u16>, _>::from_raw(w, h, data).unwrap(),
            )
        };
        plane(product.clone(), h).save(dir.join("clean.png")).unwrap();
        let stub = copying_stand_in(&dir, "clean.png");
        let body = std::fs::read_to_string(&stub).unwrap();
        #[cfg(windows)]
        let body = format!("@echo %* > \"%~dp0argv.txt\"\r\n{body}");
        #[cfg(not(windows))]
        let body = body.replacen("#!/bin/sh\n", "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$(dirname \"$0\")/argv.txt\"\n", 1);
        std::fs::write(&stub, body).unwrap();
        let opts = mosaic_opts(&dir, stub, 0.37);
        let mut raw = bayer_fixture("RGGB", w as usize, h as usize, &[512], 16383);
        assert_eq!(super::denoise_mosaic(&opts, &mut raw).unwrap(), super::MosaicDenoise::Denoised);
        assert_eq!(samples(&raw), product, "the sidecar's plane is the frame's data now");
        let argv = std::fs::read_to_string(dir.join("argv.txt")).unwrap();
        let args: Vec<_> = argv.split_whitespace().collect();
        let strength = args.iter().position(|a| *a == "--strength").unwrap();
        assert_eq!(args[strength + 1], "1.0000", "the RAW dial must not blend the clean mosaic");
        assert_eq!(mosaic_temp_files(), temps, "both temp files are gone after success");
        // Wrong size: two rows short.
        plane(product[..(w * (h - 2)) as usize].to_vec(), h - 2).save(dir.join("short.png")).unwrap();
        let mut raw = bayer_fixture("RGGB", w as usize, h as usize, &[512], 16383);
        let before = samples(&raw);
        let err = super::denoise_mosaic(&mosaic_opts(&dir, copying_stand_in(&dir, "short.png"), 1.0), &mut raw)
            .unwrap_err();
        let err = format!("{err:#}");
        assert!(err.contains("but the frame is"), "{err}");
        assert_eq!(samples(&raw), before, "a refused product leaves the samples alone");
        // RGB at the right size.
        write_png(&dir.join("rgb.png"), w, h);
        let err = super::denoise_mosaic(&mosaic_opts(&dir, copying_stand_in(&dir, "rgb.png"), 1.0), &mut raw)
            .unwrap_err();
        let err = format!("{err:#}");
        assert!(err.contains("not a 16-bit grayscale"), "{err}");
        assert_eq!(samples(&raw), before);
        assert_eq!(mosaic_temp_files(), temps, "both temp files are gone after a refusal");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The hook sits BEFORE demosaic — the whole point: the noise is white
    /// per CFA plane there and spatially correlated after — and the
    /// developed-frame pass is gated off once the mosaic was denoised.
    /// MUTATION: drop the `denoise_mosaic(` call from `render_to_image_in`,
    /// or move it below `develop_intermediate(`, and this names it.
    #[test]
    fn the_mosaic_denoise_runs_before_demosaic() {
        let engine = crate::render::engine_source();
        let src = crate::source_before_tests(&engine);
        let start = src.find("fn render_to_image_in(").expect("render_to_image_in moved");
        let body = &src[start..];
        let hook = body.find("crate::denoise::denoise_mosaic(").expect("the mosaic hook is gone");
        let demosaic = body.find(".develop_intermediate(").expect("develop_intermediate moved");
        assert!(hook < demosaic, "the mosaic denoise must run before demosaic");
        assert!(
            body.contains("denoise.filter(|_| !mosaic_denoised)"),
            "the developed-frame pass must sit out once the mosaic was denoised"
        );
    }

    /// python/denoise_raw.py is pinned like denoise.py: its weights — OUR
    /// fine-tune since v1.5.0 — and the two KAIR network files each carry a
    /// sha256 and a byte cap and go through `_fetch_verified`; the model is
    /// built `bias=False` (neither the published weights nor the fine-tune of
    /// them carries bias tensors — a biased build fails the strict load) and
    /// loaded `weights_only=True`. Its standalone strength defaults to the
    /// whole clean mosaic; the renderer owns the user-facing RAW default.
    /// MUTATION: drop `bias=False`, and this names it.
    #[test]
    fn the_raw_cleaner_receives_whole_output_and_keeps_the_container_floor() {
        assert!(RAW_SIDECAR_SRC.contains("SIGMA_SCALE = 1.0"));
        assert!(RAW_SIDECAR_SRC.contains("sigma = SIGMA_SCALE / span"));
        assert!(RAW_SIDECAR_SRC.contains("out = x_in + s * (x_den - x_in)"),
            "standalone callers keep their per-plane strength contract");
        assert!(RAW_SIDECAR_SRC.contains("return np.clip(v, 0, white).astype(np.uint16)"),
            "below-black clean samples must not be rectified");
        let source = crate::source_before_tests(include_str!("denoise.rs"));
        let start = source.find("pub fn denoise_mosaic(").unwrap();
        let end = source[start..].find("\nfn run_sidecar(").unwrap() + start;
        let bridge = &source[start..end];
        assert!(bridge.contains(".arg(\"1.0000\")"), "RAW sidecar must receive the whole output");
        assert!(!bridge.contains("format!(\"{:.4}\", opts.strength)"),
            "RAW strength belongs to the renderer");
    }

    #[test]
    fn the_raw_sidecar_is_pinned_and_agrees_on_the_default() {
        for digest in [
            // the fine-tuned weights, released with the version that measured
            // them (`autoshade-raw-denoise-v2.pth`, v1.6.0)
            "ffafa40a53f52092149db2fcf03636117ad6855e1068142d4f6b03b634e9f9c4",
            "8043b6350f1589d5f08892e3be0b4d12c5a502058014285107b7360696d12bf5",
            "48406db8867394ac5ae233ebeec7711ac10acfc3a6bbf0072c33aa77d659b6fd",
        ] {
            assert!(RAW_SIDECAR_SRC.contains(digest), "pin {digest} is gone");
        }
        assert!(RAW_SIDECAR_SRC.contains("\"bytes\": 130590559"), "the weight's byte cap is gone");
        // The weights are OURS and they ride with a RELEASE, not a branch: a
        // moving URL would hand a future network to a build measured on this
        // one, which is the same failure the two commit pins above prevent.
        assert!(
            RAW_SIDECAR_SRC.contains("releases/download/v1.6.0\"")
                && RAW_SIDECAR_SRC.contains("{_AUTOSHADE_RELEASE}/autoshade-raw-denoise-v2.pth"),
            "the fine-tuned weights must come from a pinned release asset"
        );
        // Our own copy of that asset is a second HOST, not a second pin: the
        // mirror table must name the same release prefix, so the digest above
        // is what admits bytes from either.
        assert!(
            MIRROR_SRC.contains("\"https://github.com/skymanbp/autoshade/releases/download/v1.6.0/\":"),
            "the release asset has no copy of ours in python/_mirror.py"
        );
        // The operating point the four acceptance measurements chose
        // (`SIGMA_SCALE`'s own table): a network and its sigma scale are one
        // decision, so a weight swap without one is a silent taste change.
        assert!(
            RAW_SIDECAR_SRC.contains("SIGMA_SCALE = 1.0"),
            "the RAW cleaner must receive honest measured sigma"
        );
        assert!(RAW_SIDECAR_SRC.contains("_fetch_verified("), "the verified fetch is not used");
        assert!(!RAW_SIDECAR_SRC.contains("_download("), "a download bypasses the verified fetch");
        // The CALLS, not the comments about them: the first cut of this pin
        // matched the comment line and let a `bias=True` build through.
        assert!(
            RAW_SIDECAR_SRC.contains("upsample_mode=\"convtranspose\", bias=False)"),
            "DRUNet must be built without bias tensors"
        );
        assert!(
            RAW_SIDECAR_SRC.contains("torch.load(weights, map_location=\"cpu\", weights_only=True)"),
            "weights must load with weights_only=True"
        );
        let default = "\"--strength\", type=float, default=1.0,";
        assert!(
            RAW_SIDECAR_SRC.contains(default),
            "the sidecar must default to the complete clean mosaic"
        );
        assert_eq!(super::default_strength_for(Path::new("frame.ARW")), super::DEFAULT_STRENGTH_RAW);
        assert_eq!(super::default_strength_for(Path::new("master.png")), super::DEFAULT_STRENGTH);
        assert_eq!(super::default_strength_for(Path::new("scan.tif")), super::DEFAULT_STRENGTH);
    }
}

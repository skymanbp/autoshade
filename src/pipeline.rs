//! Shared pipeline core used by both the CLI (`main.rs`) and the web UI
//! (`serve.rs`): run the advise chain for one RAW and write its outputs to the
//! right place. Keeping this in one module means the CLI and the server can
//! never drift apart.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::advisor::{
    Advisor, ClaudeProvider, Decision, HeuristicProposer, Opinions, OpenAiProvider,
    OpenAiVerifier, Preview, Verdict,
};
use crate::config::Config;
use crate::decode;
use crate::recipe::{DirectionAdherence, EditRecipe, GradeStrength, StrengthTier};
use crate::xmp;

// What a revision round of the analysis chain shows the proposer, and how its
// reply is read against the answer it revises.
mod advise;
pub use advise::analysis_fell_back;
// ONE reverse fit run the way every entry runs it (CLI `match`, the desktop
// reverse fit).
mod fit_run;
pub use fit_run::{FitRun, ZonedRun, run_fit};
// AI Analyze and AI adjust: control edits, laid on the start, dosed.
pub mod edit;
pub(crate) mod edit_apply;
mod edit_feather;
mod edit_haze;
// The dose; its one visible step is also the unit the instruction check reads.
pub(crate) mod dose;
mod statement_cache;
mod references;
// The AI edit with its instruction check, and the controls chain where it cannot run.
mod develop;
pub use develop::{EDIT_MAX_CALLS, EDIT_REVISION_ROUNDS, lands_whatever_the_verdict, produce_develop, produce_develop_named};
pub(crate) use develop::{produce_develop_named_with, produce_develop_with};
// The stub config the analysis tests drive the chain with, for the judge's own tests.
#[cfg(test)]
pub(crate) use advise::tests::stub_cfg as advise_test_cfg;

/// The TASTE dials one develop is asked for — the two independent axes plus the
/// reference library's opt-in images.
///
/// A struct rather than more parameters: `produce_recipe` was already at
/// clippy's argument ceiling. It carries both axes because both are per-develop
/// user intent, but they are deliberately SEPARATE fields with separate names:
///   * [`style`](Self::style) = "how much like my reference looks" — how far the
///     proposal follows the finished photos the library returns;
///   * [`strength`](Self::strength) = "how hard to push" — how committed the
///     grade is (R23-3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradeRequest {
    /// What guides this develop: the reference library or the typed direction
    /// ([`Guide`]). With [`Guide::Direction`] the library is not read at all.
    pub guide: Guide,
    /// 0..1 — how far the proposal follows the reference looks (the GUI's
    /// 「Style」 slider, `--style` on the CLI). 0 disables the search entirely;
    /// read only under [`Guide::Library`].
    pub style: f32,
    /// Also SHOW the model the reference photos, as extra input images after
    /// the develop target. Opt-in and off by default: up to
    /// [`crate::library::REFERENCE_COUNT`] extra images on every call of a paid
    /// analysis (the GUI's checkbox discloses the cost).
    pub send_reference_image: bool,
    /// How COMMITTED the grade should be (the GUI's 「Strength」 slider,
    /// `--strength` on the CLI). Defaults to [`GradeStrength::DEFAULT`].
    pub strength: GradeStrength,
    /// DEEP THINKING (R23-4, feedback #13): ask the proposer for its structured
    /// working in the same strict response, raise this run's reasoning tier one
    /// step, and let the visual judge converge over more than one round.
    ///
    /// `false` by DEFAULT and by construction on the unattended surfaces: batch
    /// and eval build their request through [`Self::default`] /
    /// [`Self::with_style`], and `produce_recipe` calls the proposer
    /// unconditionally — before any judge gate — so a thinking chain riding on
    /// `propose` would double a 500-photo batch's spend and stop eval from
    /// measuring the bare proposal the restraint constants were calibrated
    /// against. It is an INTERACTIVE opt-in: the GUI checkbox, `--deep`, the web
    /// body's `deep`.
    pub think: bool,
    /// How closely to follow the optional direction.
    pub adherence: DirectionAdherence,
    /// May the SigLIP sidecar embed this develop's query? A VALUE, not a
    /// process-environment read: the CLI resolves it from `--embed` /
    /// `--no-embed`, the GUI from its own preference, both through
    /// [`crate::library::EmbeddingSwitch::resolve`]. Without it the library
    /// cannot be searched, and the rationale says so.
    pub embed: crate::library::EmbeddingSwitch,
}

impl Default for GradeRequest {
    /// The struct defaults, PLUS the embedding switch, whose default is the
    /// environment's answer — resolved here, once per request, so nothing
    /// downstream reads the process environment again.
    fn default() -> Self {
        GradeRequest {
            guide: Default::default(),
            style: Default::default(),
            send_reference_image: Default::default(),
            strength: Default::default(),
            think: Default::default(),
            adherence: Default::default(),
            embed: crate::library::EmbeddingSwitch::resolve(None, false),
        }
    }
}

impl GradeRequest {
    /// References as words only, at the shipped grade strength — the shape
    /// every non-GUI surface uses unless it says otherwise.
    pub fn with_style(style: f32) -> Self {
        Self { style, ..Self::default() }
    }

    /// The Style value the library is searched at: [`Self::style`] when the
    /// library guides this develop, 0 (no search, nothing to disclose) when
    /// the direction does.
    pub fn library_style(&self) -> f32 {
        match self.guide {
            Guide::Library => self.style,
            Guide::Direction => 0.0,
        }
    }
}

/// What guides one develop: the photographer's reference library OR their
/// typed direction — never both (user ruling 2026-10-14: 「"参考图库"和"提示词"
/// 两者只能二选一」). Two aims in one prompt made the advisor arbitrate between
/// them, and every reviewer downstream had to be told which one won; with one
/// aim per develop there is nothing to arbitrate.
///
/// `Default` is [`Self::Library`]: a develop with no direction typed is the
/// library's (or, at Style 0, nobody's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Guide {
    /// The finished photos the library returns; any typed direction is not sent.
    #[default]
    Library,
    /// The typed direction; the library is not read.
    Direction,
}

impl Guide {
    pub fn as_str(self) -> &'static str {
        match self {
            Guide::Library => "library",
            Guide::Direction => "direction",
        }
    }

    /// The command-line / request spelling.
    pub fn parse(text: &str) -> Result<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "library" => Ok(Guide::Library),
            "direction" => Ok(Guide::Direction),
            other => anyhow::bail!("unknown guide {other:?} — use \"library\" or \"direction\""),
        }
    }

    /// The ONE resolution the command line and the web body share. Unsaid,
    /// a typed direction picks [`Self::Direction`] and no direction picks
    /// [`Self::Library`]. Said as `library` WITH a direction is refused rather
    /// than dropping the photographer's words unseen.
    pub fn resolve(explicit: Option<Guide>, direction: Option<&str>) -> Result<Self> {
        let typed = direction.is_some_and(|d| !d.trim().is_empty());
        match explicit {
            Some(Guide::Library) if typed => anyhow::bail!(
                "a direction was given but the develop is guided by the reference library — \
                 the two are either/or: drop the direction, or guide by the direction"
            ),
            Some(g) => Ok(g),
            None if typed => Ok(Guide::Direction),
            None => Ok(Guide::Library),
        }
    }
}

/// The long edge of the JPEG preview handed to the vision proposer. Named
/// since R23-2 so the opt-in REFERENCE photos go through the same sizing as
/// the photo being developed instead of a second hand-typed number.
pub const ADVISOR_PREVIEW_EDGE: u32 = 1568;

/// The intent every downstream reviewer of one analysis shares (R23-3, B2).
///
/// A FUNCTION and not four inline literals: `produce_recipe` hands this to the
/// verifier, to the first judgement, and to the re-judge inside every
/// hint-guided revision round, and a second construction site is exactly how
/// the revision round would come to judge against a different brief than the
/// round it is revising — which is the mechanism that flattened the look in the
/// first place (six showcase runs, revision hints that were pure subtraction).
///
fn grade_intent<'a>(
    req: &GradeRequest,
    direction: Option<&'a str>,
    style_look: Option<&'a str>,
) -> crate::advisor::GradeIntent<'a> {
    crate::advisor::GradeIntent { strength: req.strength, adherence: req.adherence, direction, style_look }
}

pub fn direction_adherence_tier(
    direction: Option<&str>,
    adherence: DirectionAdherence,
) -> Option<&'static str> {
    direction
        .filter(|text| !text.trim().is_empty())
        .map(|_| adherence.tier().as_str())
}

/// Encode one reference photo as the JPEG preview the vision model receives —
/// the same decode → resize → JPEG path the photo being developed takes
/// ([`ADVISOR_PREVIEW_EDGE`]), so the two frames arrive comparable.
///
/// Takes a decode permit: this is a SECOND full decode inside one analyze, and
/// the process-wide cap exists precisely so concurrent decodes cannot stack
/// their ~180 MB buffers.
fn reference_preview(path: &Path) -> Result<Vec<u8>> {
    let _permit = decode::DecodePermit::acquire();
    let decoded = decode::decode_any(path)
        .with_context(|| format!("decode the reference photo {}", path.display()))?;
    let img = decoded.preview_resized(ADVISOR_PREVIEW_EDGE);
    let mut jpeg = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .context("encode the style reference preview as JPEG")?;
    Ok(jpeg)
}

/// Run the full advise chain for one RAW: decode → propose (GPT or heuristic
/// fallback) → Claude verify → up to two verifier-driven revision rounds →
/// (when `judge`) the visual closed loop, which since R23-4 converges over one
/// to three guided rounds depending on the strength axis and `req.think`.
/// `verbose` prints the proposer/verifier/judge lines and, in thinking mode,
/// the model's full tool plan (CLI uses true, the server uses false).
/// Run the advise chain for one RAW. `guidance` is an optional user direction
/// (a prompt steering the edit, e.g. "warmer and moodier") woven into the GPT
/// prompt.
///
/// `raw` is the PHOTO — what the develop store, the WB anchor and every mask
/// cache are keyed on. `pixels` is the frame the model sees and the render
/// uses when that is not the photo itself: a variant on AI-generated pixels
/// (its ✨ raster), whose look and white balance are baked in, so the anchor
/// is left unread. `None` is the photo, the case every batch surface is.
///
/// With `base` the chain is an ADJUST (the GUI's 「AI adjust the selected
/// variant」, the CLI's and the web's refine): the model sees the base's own
/// render, is handed the request and the base's numbers, and may ask for
/// `ai` masks (sky / subject / object under a point) that
/// [`crate::segment::resolve_ai_masks`] cuts locally before the judge renders.
///
/// `sink` is where this call's DISCLOSURES go (R29-1). The chain raises two
/// ungated lines — the proposer fallback and the reference-search degrade — and
/// until this parameter existed they were hard-coded `eprintln!`s a caller
/// could neither route nor order (see [`crate::diag`]). Pass
/// [`crate::diag::stderr`] for the shipped behaviour; a pooled caller passes a
/// [`crate::diag::Collector`] and renders the lines into the photo's own block.
/// The SUBJECT is bound here from `raw`, so no caller can attribute this
/// photo's warnings to another.
// One advise chain's own inputs — every one of them is a decision a caller
// makes per call (which photo, whose config, how loud, what direction, what
// base, which grade, judge or not, where the disclosures go). Bundling them
// into a struct would move the arity, not remove it, and `GradeRequest`
// already carries the half that groups.
#[allow(clippy::too_many_arguments)]
pub fn produce_recipe(
    raw: &Path,
    pixels: Option<&Path>,
    cfg: &Config,
    verbose: bool,
    guidance: Option<&str>,
    base: Option<&EditRecipe>,
    req: GradeRequest,
    judge: bool,
    sink: &dyn crate::diag::Sink,
) -> Result<(EditRecipe, Verdict, Vec<crate::rationale::Note>)> {
    produce_recipe_judged(raw, pixels, cfg, verbose, guidance, base, req, judge, sink)
        .map(|(recipe, verdict, notes, _)| (recipe, verdict, notes))
}

/// [`produce_recipe`], also answering the visual judge's LAST judgement (score,
/// decision, critique, hint) of the develop it returns — the one the judge
/// loop HOLDS at its end: an adopted revision's re-judgement, the one-look
/// choice's word on a held develop it preferred, else the last absolute
/// judgement. `None` when no judgement of it exists (the judge switched off,
/// no model produced the recipe, the judge unavailable). [`produce_recipe`]
/// is its one caller and drops the judgement.
#[allow(clippy::too_many_arguments)]
pub(crate) fn produce_recipe_judged(
    raw: &Path,
    pixels: Option<&Path>,
    cfg: &Config,
    verbose: bool,
    guidance: Option<&str>,
    base: Option<&EditRecipe>,
    req: GradeRequest,
    judge: bool,
    sink: &dyn crate::diag::Sink,
) -> Result<(EditRecipe, Verdict, Vec<crate::rationale::Note>, Option<crate::advisor::Judgement>)> {
    // The third element (L12#2B): every DETERMINISTIC rationale fragment this
    // call appended, as typed notes rendering the rationale string's SUFFIX
    // (the prefix is the model's own prose). In-process only — the GUI
    // renders them localized; CLI/web/persistence keep the English string.
    //
    // The analysis role answers every AI step of this flow (the proposal,
    // the verify, the judge), so its key is a requirement the flow is CERTAIN
    // to hit — and the old order discovered the verifier's only after the
    // proposal had been billed (L10-8). Checked before even the decode; the
    // OAuth provider needs no key.
    if !cfg.analysis_ready() {
        anyhow::bail!(
            "the analysis provider is 'api' but no analysis API key is configured — the \
             proposal and the verify step need it, and the verify would fail AFTER the paid \
             proposal; set the key in Settings (or AUTOSHADE_ANALYSIS_API_KEY), or switch \
             the analysis provider to oauth"
        );
    }
    // This call's diagnostics channel, bound to the photograph it is about.
    let diag = crate::diag::Diag::about(sink, raw);
    // decode_any: a camera RAW, or an already-baked PNG/TIFF/JPEG (PNG-source mode).
    let decoded = decode::decode_any(pixels.unwrap_or(raw))?;

    // Library OR direction (user ruling 2026-10-14): a library-guided develop
    // sends no direction. The surfaces resolve the choice first
    // (`Guide::resolve`, the desktop switch), so nothing typed is lost here.
    let guidance = match req.guide {
        Guide::Library => None,
        Guide::Direction => guidance,
    };
    // The photographer's OWN words, captured BEFORE the Refine envelope below
    // shadows `guidance` with a whole EditRecipe JSON. Gates 3 and 4 (verifier,
    // visual judge) want the intent, not the recipe they are already reading.
    let user_direction = guidance;

    // ADJUST mode: when `base` (the user's CURRENT edit) is given, the model
    // is shown that edit's render and its numbers and asked for the complete
    // recipe that replaces it. Absent a base, behaviour is unchanged — a
    // fresh proposal from the original.
    //
    // The AI proposes/verifies over the camera's embedded preview, where the
    // base look AND the lens corrections are already IN the pixels — strip
    // both from the copy woven into the prompt and from the render it is
    // shown (either would double-apply). The strip lives HERE, not in the
    // callers: `base` must keep the user's REAL profile so
    // carry_over_unrepresentable below can preserve unsaved lens toggles
    // (pre-stripped callers made every Refine revert them to the saved
    // profile).
    let stripped_base: Option<EditRecipe> = base.map(|b| {
        let mut stripped = b.clone();
        stripped.strip_baked_start();
        stripped
    });
    let refine_owned: Option<String> = stripped_base.as_ref().map(|stripped| {
        adjust_envelope(&advise::prompt_json(stripped), guidance)
    });
    let guidance = refine_owned.as_deref().or(guidance);

    // THE ANALYSIS FRAME. The deliverable is the RAW's neutral develop with
    // the photo's calibration composed under the recipe (stamped at the end of
    // this function), so a fresh analysis of a RAW looks at exactly that
    // picture: the proposer is shown it, its histogram is read off it, and the
    // judge renders the recipe on it. It is built with the reverse fit's rule
    // (`fit_source`): the calibration-only recipe (`calibration_recipe`) of
    // the photo's saved-first calibration — the one the stamp below writes —
    // developed by the export's own path at the advisor's edge, at the as-shot
    // white balance the anchor quotes. Baked sources, an ADJUST and AI pixels
    // keep the frame they had; a develop that fails falls back to the
    // camera's embedded preview, exactly as before, and the rationale says
    // so. (The prompt's calibrated magnitude bands were measured on the
    // embedded preview; they are not re-derived here.)
    let (preview_img, frame_source) = advise::analysis_frame(
        decoded.preview_resized(ADVISOR_PREVIEW_EDGE),
        pixels.is_none() && base.is_none() && decode::is_raw(raw),
        || {
            let _permit = decode::DecodePermit::acquire();
            crate::render::render_to_image_in(
                raw,
                &calibration_recipe(photo_calibration(raw)),
                None,
                Some(ADVISOR_PREVIEW_EDGE),
                crate::render::ExportColorSpace::Srgb,
                sink,
            )
        },
    );
    let calibrated_frame = frame_source == advise::FrameSource::CalibratedDevelop;
    let mut jpeg = Vec::new();
    preview_img
        .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
        .context("encode preview JPEG for advisor")?;
    let preview = Preview { jpeg };
    // The REFERENCE LIBRARY (2026-10-13): the finished looks this develop may
    // follow, when the library guides it. Searched with this photo's image
    // vector, embedded from exactly this preview through the frame a build
    // stages (`library::query_vector`), so a query and a stored vector are
    // comparable. Nothing here can fail the develop: every gap degrades to no
    // references, and the rationale says why (`style_gap_note`).
    let search = references::LibrarySearch::open(cfg, &req, || Ok(std::borrow::Cow::Borrowed(&decoded.preview)), &diag);
    // The full-resolution preview buffer is DEAD from here on — only meta and
    // histogram feed the advise chain, which can stall on the network for
    // minutes. Keeping `decoded` whole pinned hundreds of MB of 61MP pixels
    // for that entire window.
    let decode::Decoded { meta, histogram, .. } = decoded;
    // The numbers describe the picture the model is shown.
    let histogram = if calibrated_frame { decode::histogram_of(&preview_img) } else { histogram };
    let hits: Vec<crate::library::Hit> = search.hits(raw);
    // The library answered and nothing in it shares this photo's scene and
    // light: the develop goes without references and `style_gap_note` says why.
    let searched_none = search.searched_none(&hits);
    // Opt-in: SHOW the model the references, not only their phrases. Each that
    // loads becomes the next image after the develop target; one that does not
    // is named and goes as words, and the rest still go.
    let mut ref_previews: Vec<Preview> = Vec::new();
    let mut image_numbers: Vec<Option<usize>> = Vec::new();
    let mut ref_image_err: Option<String> = None;
    if req.send_reference_image {
        for h in &hits {
            match reference_preview(Path::new(&h.entry.path)) {
                Ok(jpeg) => {
                    ref_previews.push(Preview { jpeg });
                    image_numbers.push(Some(1 + ref_previews.len()));
                }
                Err(e) => {
                    image_numbers.push(None);
                    ref_image_err.get_or_insert_with(|| crate::rationale::error_line(&e));
                }
            }
        }
    }
    let reference =
        crate::library::reference_block(&hits, &image_numbers, crate::library::StyleVoice::for_style(req.style));
    let ref_str = reference.as_deref();
    // B2: the intent every downstream reviewer in this function shares (R23-3).
    // ONE value, spread into the verifier, the first judgement and every
    // hint-guided re-judge below; it carries the look the references name.
    let style_look = crate::library::look_summary(&hits);
    let intent = grade_intent(&req, user_direction, style_look.as_deref());
    let reference_files: Vec<String> = hits.iter().map(|h| stem(Path::new(&h.entry.path)).to_string()).collect();
    if verbose && !hits.is_empty() {
        println!("style    : {} reference look(s) — {}", hits.len(), reference_files.join(", "));
        if !ref_previews.is_empty() {
            println!(
                "style    : {} of them go to the vision model as images (the reference-image option \
                 is on) — extra images on each call of this analysis",
                ref_previews.len()
            );
        }
    }
    if verbose
        && let Some(e) = &ref_image_err
    {
        println!("style    : a reference photo could not be prepared ({e}) — it went as words only");
    }
    if verbose
        && let Some(g) = guidance {
            println!("direction: {g}");
        }

    let (meta, hist) = (&meta, &histogram);

    // The WB anchor, ONE read for all THREE of its consumers (the single-read
    // rule): the PROPOSER's prompt, the visual judge's render clone and the
    // deliverable stamp consume the same values, so they can never disagree
    // across a concurrent writer's retire/publish window.
    //
    // Read HERE, above the propose call, since R23-1: `temperature_k` is an
    // ABSOLUTE Kelvin target and `tint` a shift RELATIVE to the same anchor, so
    // the prompt must state the anchor the deliverable will actually carry
    // (feedback #12) — a second, fresher read at the prompt would re-decode the
    // RAW and could quote the model a different anchor than the render uses.
    // The base-look snapshot deliberately stays where it was (below, after the
    // AI chain): it has ONE consumer, the deliverable stamp, so reading it late
    // keeps it as fresh as it has always been instead of widening its staleness
    // window across minutes of network calls for no gain.
    let (anchor_k, anchor_tint) = if pixels.is_some() {
        // Baked pixels carry their white balance: no anchor to quote or to
        // stamp (the canvas copy of such a card has none either).
        (None, None)
    } else {
        match saved_recipe_snapshot(raw, &crate::diag::Diag::about(sink, raw)) {
            // Saved-first, like the base-look stamp below (a legacy save keeps
            // None -> the 5500 K anchor -> byte-identical rendering of its
            // tuned Kelvin).
            Some(saved) => (saved.as_shot_k, saved.as_shot_tint),
            None => fresh_as_shot_wb(raw),
        }
    };
    // What the PROPOSER sees in adjust mode: the current edit RENDERED — the
    // same render the judge scores (`held_view` strips the same two fields
    // and carries the same anchor) — so the request is answered against the
    // picture the photographer is looking at, not against the straight
    // preview plus a JSON to imagine. A fresh analysis sees the straight
    // analysis frame; the judge's reference stays that straight frame.
    let proposer_preview = match &stripped_base {
        Some(stripped) => {
            let mut shown = stripped.clone();
            shown.as_shot_k = anchor_k;
            shown.as_shot_tint = anchor_tint;
            let mut jpeg = Vec::new();
            crate::render::develop_preview(&preview_img, &shown)
                .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
                .context("encode the current edit's render for the advisor")?;
            Preview { jpeg }
        }
        None => Preview { jpeg: preview.jpeg.clone() },
    };
    // A held recipe as every reviewer of it sees it rendered: an ADJUST's
    // un-returnable state carried from its base (its bitmap masks are part of
    // the look under review — without them the judge once saw the user's sky
    // mask missing and bought a revision to fix what was already fixed, review
    // R20-S1 — and the lens opinion rides for the same reason since R23-1b),
    // the baked start stripped (the analysis frame already CONTAINS the base
    // look and the lens corrections, so base_curve stays empty and the lens
    // profile default: the refine-strip rule) and the hoisted WB anchor the
    // deliverable will carry. ONE closure for its two consumers, which must
    // agree: the visual judge's render, and the frame a revision round shows
    // the proposer of its own previous answer.
    let held_view = |r: &EditRecipe, opinions: Opinions| -> EditRecipe {
        let mut v = r.clone();
        if let Some(b) = base {
            carry_over_unrepresentable(&mut v, b, opinions, None);
        }
        v.strip_baked_start();
        v.as_shot_k = anchor_k;
        v.as_shot_tint = anchor_tint;
        v
    };
    // The `ai` masks a proposal asks for are cut HERE, by the local
    // segmenter, before the verifier, the judge or the deliverable read the
    // recipe: the judge renders the recipe, and an AI mask without its alpha
    // renders as no mask at all. Keyed and homed on the PHOTO, segmented on
    // the pixels the render uses (`segment::resolve_ai_masks`, F1-C). Cheap
    // when nothing asks: a recipe with no unresolved AI mask decodes nothing.
    let cut_ai_masks = |r: &mut EditRecipe, notes: &mut Vec<crate::rationale::Note>| {
        let DevelopMasks { ai: res, faces } = resolve_develop_masks(cfg, raw, pixels.unwrap_or(raw), r);
        if res.resolved > 0 {
            crate::rationale::push_note(
                &mut r.rationale,
                notes,
                crate::rationale::Note::new(
                    crate::rationale::keys::AI_MASKS_SEGMENTED,
                    vec![("n", res.resolved.to_string())],
                ),
            );
        }
        for (name, why) in &res.unresolved {
            crate::rationale::push_note(
                &mut r.rationale,
                notes,
                crate::rationale::Note::new(
                    crate::rationale::keys::AI_MASK_NOT_CUT,
                    vec![("name", name.clone()), ("why", why.clone())],
                ),
            );
        }
        // The Portraits targets `face` / `eyes` (v1.14.0): outlined by the
        // face finder on the same photo/pixels split; a mask it cannot
        // outline is taken out, not carried — it has no raster to render.
        if faces.resolved > 0 {
            crate::rationale::push_note(
                &mut r.rationale,
                notes,
                crate::rationale::Note::new(
                    crate::rationale::keys::FACE_MASKS_OUTLINED,
                    vec![("n", faces.resolved.to_string())],
                ),
            );
        }
        for (name, why) in &faces.dropped {
            crate::rationale::push_note(
                &mut r.rationale,
                notes,
                crate::rationale::Note::new(
                    crate::rationale::keys::FACE_MASK_LEFT_OUT,
                    vec![("name", name.clone()), ("why", why.clone())],
                ),
            );
        }
    };

    // The analysis model's vision when the role can be asked; on failure
    // (quota/network/a missing CLI) warn and fall back
    // to the heuristic so we still produce a recipe (disclosure, not masking).
    let openai = OpenAiProvider::new(cfg);
    // The per-call inputs every propose in this function shares (the revision
    // rounds differ only in `hint`).
    let propose_ctx = crate::advisor::ProposeContext {
        reference: ref_str,
        guidance,
        hint: None,
        as_shot_k: anchor_k,
        // Rides EVERY round of this analysis (the revision rounds spread this
        // struct): a reference the first call saw and the revision did not
        // would make the two rounds answer different questions.
        reference_images: &ref_previews,
        // GATE 1 (prompt) + GATE 2 (`temper`, inside the provider).
        strength: req.strength,
        // R23-4: the structured working + the deepened tier, on EVERY propose
        // this analysis makes (the revision rounds spread this struct) — a
        // first call that planned and a revision that did not would answer two
        // different questions, exactly like the reference image above.
        think: req.think,
        adherence: req.adherence,
        // Only a revision round reads its reply against a held answer.
        held: None,
        // The prompt names the picture IMAGE 1 is.
        calibrated_frame,
    };
    // ONE revision round's proposal, for both revision loops below: the
    // proposer edits its OWN answer while looking at it. IMAGE 1 is the held
    // recipe rendered on the analysis frame (the judge's render, `held_view`),
    // the envelope spells that recipe and carries the render's histogram
    // beside the source's, and the reviewer's note rides `hint`, fenced as
    // always. The protocol is the ADJUST envelope with the held recipe in the
    // place of the photographer's edit (`advise::revision_envelope`).
    //
    // The reply is read against the held answer, never against an ADJUST's
    // base: an absent key keeps the held value (`ProposeContext::held`), a null
    // keeps the held value where the held answer stated one
    // (`advise::inherit_held_opinions`), and a mask name echoed from the
    // rendered view keeps its bytes (the view is the projection's base). The
    // held answer is deliberately NOT a `carry_over_unrepresentable` base: it
    // holds nothing the schema cannot say except masks the model itself chose,
    // and that function's wholesale mask revert would forbid the revision from
    // dropping its own mask. An ADJUST's real base still carries over once, at
    // the end, onto whichever recipe survives.
    let revise = |held: &EditRecipe,
                  held_opinions: Opinions,
                  hint: &str|
     -> Result<crate::advisor::Proposal, crate::advisor::AdvisorError> {
        let view = held_view(held, held_opinions);
        let rendered = crate::render::develop_preview(&preview_img, &view);
        let render_hist = crate::advisor::hist_summary(&decode::histogram_of(&rendered));
        let mut jpeg = Vec::new();
        rendered.write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg).map_err(|e| {
            crate::advisor::AdvisorError::Io(std::io::Error::other(format!("encode the revision render JPEG: {e}")))
        })?;
        let envelope = advise::revision_envelope(
            &advise::prompt_json(&view),
            user_direction,
            &render_hist,
        );
        let ctx = crate::advisor::ProposeContext {
            guidance: Some(&envelope),
            hint: Some(hint),
            held: Some(held),
            ..propose_ctx
        };
        let mut p = openai.propose_planned_with_base(&Preview { jpeg }, meta, hist, &ctx, Some(&view))?;
        p.opinions = advise::inherit_held_opinions(&mut p.recipe, p.opinions, held, held_opinions);
        Ok(p)
    };
    let mut det_notes: Vec<crate::rationale::Note> = Vec::new();
    // The working of the proposal that SURVIVES (R23-4). Every arm that
    // replaces `recipe` wholesale replaces this with it — a plan describing a
    // discarded candidate is worse than none.
    let mut thinking: Option<crate::advisor::Thinking> = None;
    // …and which nullable controls THAT proposal spoke about (R23-1b, the
    // lens trio; 2026-10-21, the effects, B&W and calibration too), tracked
    // the same way and for the same reason: `carry_over_unrepresentable`
    // must not re-impose the base's values over an opinion the surviving
    // recipe actually stated. Nothing stated = the historical behaviour.
    let mut opinions = Opinions::default();
    let (mut recipe, can_revise) = if cfg.analysis_ready() {
        if verbose {
            println!("proposer : {}", crate::advisor::analysis::describe(cfg));
        }
        match openai.propose_planned_with_base(&proposer_preview, meta, hist, &propose_ctx, base) {
            Ok(p) => {
                thinking = p.thinking;
                opinions = p.opinions;
                // The provider's own disclosures are the HEAD of this call's
                // note list (A10): they were appended to the model's prose, so
                // by the suffix contract they are where the notes start.
                det_notes = p.notes;
                let mut asked = p.recipe;
                cut_ai_masks(&mut asked, &mut det_notes);
                (asked, true)
            }
            Err(e) if base.is_some() => {
                // REFINE means "adjust MY edit": the heuristic fallback
                // proposes from scratch and cannot see the base, so falling
                // back here REPLACED the user's current edit with a generic
                // baseline — and an Accept verdict then auto-saved it. A
                // failed refine fails loudly; the edit on screen stays as it
                // was.
                return Err(anyhow::Error::from(e)
                    .context("the AI refine failed — your current edit is unchanged"));
            }
            Err(e) => {
                // THE line `jobs`' module doc names by file:line as the one a
                // parallel batch reorders. R28 Batch-5 5c stamped it with the
                // photograph; R29-1 puts it on the caller's channel, so a
                // pooled caller can also decide WHEN it appears. The same fact
                // rides the typed note channel below — which `batch` used to
                // discard and now renders into the photo's block.
                diag.warn(format!(
                    "AI proposer failed ({e})\n  → falling back to the heuristic baseline."
                ));
                // Hand the REAL cause to the heuristic: this stderr line is
                // invisible in the windowed GUI, so the recipe's rationale is
                // the only place the user can learn why the AI didn't run.
                let heuristic = HeuristicProposer {
                    fallback_reason: Some(crate::rationale::error_line(&anyhow::Error::new(e))),
                };
                let (r, note) = heuristic.propose_noted(hist, req.strength)?;
                det_notes.push(note);
                (r, false)
            }
        }
    } else {
        // Refine is not a proposal — it is "adjust THIS edit". The heuristic
        // cannot do that: it never receives `base` and builds a fresh recipe
        // from the histogram alone, so letting it answer a refine replaces
        // the user's work with a generic baseline AND saves it (the verifier
        // accepts a plain baseline happily). The AI path already refuses for
        // the same reason. (The readiness check at the top of this function
        // makes this branch unreachable today; it stays the honest answer if
        // that check ever moves.)
        if base.is_some() {
            anyhow::bail!(
                "Refine needs the analysis model, and it is not set up — \
                 your current edit is unchanged"
            );
        }
        if verbose {
            println!("proposer : heuristic baseline (set up the analysis model to use AI vision)");
        }
        let heuristic = HeuristicProposer::default();
        let (r, note) = heuristic.propose_noted(hist, req.strength)?;
        det_notes.push(note);
        (r, false)
    };

    // Verifier (analysis role): OAuth `claude` CLI by default, or an
    // OpenAI-compatible API when the analysis provider is set to `api`.
    let verifier: Box<dyn Advisor> = if cfg.analysis_is_api() {
        Box::new(OpenAiVerifier::new(cfg))
    } else {
        Box::new(ClaudeProvider::new(cfg))
    };
    if verbose {
        println!("verifier : {}", crate::advisor::analysis::describe(cfg));
    }
    // A verifier that cannot answer the FIRST round does not throw the paid
    // proposal away (it used to: `?` here failed the whole analysis). The
    // proposal stays, unverified, under a non-Accept verdict — so no surface
    // auto-saves or auto-accepts it — with no revision hint, so the verifier
    // loop below does not run; the judge, which sees pixels, still may. The
    // rationale says why, as the later rounds' failures already do.
    let mut verdict = match verifier.verify(&recipe, meta, hist, &intent) {
        Ok(v) => v,
        Err(e) => {
            let e = crate::rationale::error_line(&anyhow::Error::new(e));
            crate::rationale::push_note(
                &mut recipe.rationale,
                &mut det_notes,
                crate::rationale::Note::new(crate::rationale::keys::VERIFY_FAILED, vec![("e", e.clone())]),
            );
            Verdict {
                decision: Decision::Revise,
                reasons: vec![format!("the verifier could not check this proposal ({e})")],
                revised_hint: None,
            }
        }
    };

    // Bounded verify→revise loop (only if GPT actually produced the recipe). With
    // the now-symmetric verifier — which pushes a too-flat edit to commit AND a
    // too-cooked one to ease — a few rounds converge toward a finished look instead
    // of just ratcheting down. Capped at MAX_REVISIONS to bound cost/latency; we
    // stop early on Accept or when the verifier stops giving a revision hint.
    const MAX_REVISIONS: usize = 2;
    let mut round = 0;
    while can_revise && round < MAX_REVISIONS && verdict.decision != Decision::Accept {
        let Some(hint) = verdict.revised_hint.clone() else { break };
        round += 1;
        if verbose {
            println!("verdict {:?} → revision {round}/{MAX_REVISIONS} (hint: {hint})", verdict.decision);
        }
        // Disclosure, not masking (same policy as the propose fallback above): a
        // transient provider failure in a LATER round must not throw away the
        // already-paid-for, already-VERIFIED recipe from the previous round.
        // Keep that (recipe, verdict) pair — they stay consistent, so the
        // returned verdict still describes the returned recipe — and record why
        // the loop stopped in the rationale, the one channel all three surfaces
        // show (the windowed GUI has no console for the CLI's stderr).
        let mut revised = match revise(&recipe, opinions, &hint) {
            Ok(r) => r,
            Err(e) => {
                crate::rationale::push_note(
                    &mut recipe.rationale,
                    &mut det_notes,
                    crate::rationale::Note::new(
                        crate::rationale::keys::REVISION_FAILED,
                        vec![("round", round.to_string()), ("e", crate::rationale::error_line(&anyhow::Error::new(e)))],
                    ),
                );
                break;
            }
        };
        cut_ai_masks(&mut revised.recipe, &mut revised.notes);
        match verifier.verify(&revised.recipe, meta, hist, &intent) {
            // DO NO HARM: the verifier never sees an image, so its revision
            // replaces the held recipe only when the new verdict ranks
            // STRICTLY higher (Accept > Revise > Reject). On an equal or lower
            // rank the held pair stands and this loop ends — the visual judge
            // below, which looks at pixels, takes over from here.
            Ok(v) if advise::verdict_rank(&v.decision) <= advise::verdict_rank(&verdict.decision) => {
                crate::rationale::push_note(
                    &mut recipe.rationale,
                    &mut det_notes,
                    crate::rationale::Note::new(
                        crate::rationale::keys::REVISION_NOT_BETTER,
                        vec![("round", round.to_string())],
                    ),
                );
                break;
            }
            Ok(v) => {
                recipe = revised.recipe;
                // Fresh model prose — the notes described the DISCARDED
                // recipe's tail, so they reset with it (the suffix contract),
                // to the new proposal's own provider disclosures.
                det_notes = revised.notes;
                // …and the working travels with the proposal it explains.
                thinking = revised.thinking;
                opinions = revised.opinions;
                verdict = v;
            }
            Err(e) => {
                crate::rationale::push_note(
                    &mut recipe.rationale,
                    &mut det_notes,
                    crate::rationale::Note::new(
                        crate::rationale::keys::REVISION_VERIFY_FAILED,
                        vec![("round", round.to_string()), ("e", crate::rationale::error_line(&anyhow::Error::new(e)))],
                    ),
                );
                break;
            }
        }
    }

    // R20: the visual CLOSED LOOP — the first eye laid on the result as a
    // whole. The first proposal's numbers are emitted before any render of
    // them exists (only a revision round shows the proposer its own render)
    // and the verifier judges data-only by contract, so a plausible-but-off
    // develop could sail through both. Render the verified proposal and put it
    // in front of the vision model as a JUDGE; on a revise verdict run ONE
    // guided round, adopted only when the re-judge scores at least as high
    // (do-no-harm — the fit's own rule applied here). Every branch discloses
    // through the rationale; a judge failure degrades, never errors.
    //
    // Placed at the END of the look-mutation chain on purpose (review R20:
    // M1+S1+S2 shared this one upstream cause — the judge used to sit in
    // the middle): the WB anchor is the hoisted one the deliverable will carry (temperature_k is
    // ABSOLUTE Kelvin against it — an unanchored clone rendered a tungsten
    // shot's correction as identity), and a refine's bitmap masks are
    // carried into the render clone. The judged render IS the look the user
    // receives; only the calibration stamp below remains, and the clone
    // deliberately excludes it — the embedded preview already CONTAINS the
    // base look and lens corrections, so the clone keeps base_curve empty
    // and lens_profile default (the refine-strip rule) while carrying the
    // real WB anchor.
    //
    // COST: paid vision calls (1 judge; +1 propose, +1 verify, +1 judge per
    // guided round bought). `judge` is therefore an explicit caller
    // decision: interactive analyze passes true (this closed loop IS the
    // R20 strengthening); batch and eval pass false — a 500-photo batch
    // must not silently multiply spend, and eval measures the RAW proposal
    // (review R20-M2/M3).
    //
    // R23-4 turns the single round into a bounded CONVERGENCE loop
    // (`judge_convergence` / `judge_next_round`): up to 3 rounds, and only
    // where the photographer asked for depth or for a bold grade — every
    // other path keeps exactly the one round R20 shipped. The three R20
    // decisions hold PER ROUND, not once: the fee is the caller's explicit
    // choice (this same `judge` gate), a revision is adopted only when the
    // re-judge holds the score (`visual_review_round`'s `>=`), and an
    // identical revision short-circuits before paying for a verify or a
    // re-judge (that check lives inside `visual_review_round`, so it fires
    // on every round by construction). Worst case for one analyze: 11 API
    // calls (6 carrying images, 9 high-detail frames — a guided round's judge
    // call shows three), 17 with deep thinking at a committed strength (10
    // with images, 17 frames) — the
    // numbers the GUI tooltip and `--deep`'s help quote.
    let mut held_judgement: Option<crate::advisor::Judgement> = None;
    if judge && can_revise {
        // The judge scores the frame the deliverable will BE (`held_view`: an
        // ADJUST's bitmap masks and lens opinion included, the baked start
        // stripped, the real WB anchor) — the same render a revision round
        // shows the proposer.
        let judge_of = |r: &EditRecipe,
                        opinions: Opinions|
         -> Result<crate::advisor::Judgement, crate::advisor::AdvisorError> {
            let rendered = crate::render::develop_preview(&preview_img, &held_view(r, opinions));
            let mut jpeg = Vec::new();
            rendered
                .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
                .map_err(|e| {
                    crate::advisor::AdvisorError::Io(std::io::Error::other(format!(
                        "encode judge render JPEG: {e}"
                    )))
                })?;
            crate::advisor::judge_pair(
                cfg,
                crate::advisor::JudgeImages { reference: &preview.jpeg, candidate: &jpeg },
                crate::advisor::JudgeTask::Develop,
                // Oversize context is OMITTED, not truncated: a cut JSON is
                // a malformed blob to the judge (review R20-N5); judge_pair's
                // own 16 KiB bound stays as the backstop.
                serde_json::to_string(r)
                    .ok()
                    .filter(|s| s.len() <= 16 * 1024)
                    .as_deref(),
                // GATE 4: the judge can BUY a revision, so a rubric that does
                // not know the target strength does not merely mis-report — it
                // re-timid-ifies the develop the user asked to push.
                Some(intent),
            )
        };
        // A guided round's adopt-or-keep question, asked in ONE look
        // (`judge_choice`): the straight frame, the held develop and the
        // candidate, both rendered as the deliverable would be (`held_view`),
        // both recipes as context, the same intent. The candidate is adopted
        // only when the judge prefers it; the first round's absolute score
        // (`judge_of`) is unchanged.
        let choose_of = |held: &EditRecipe,
                         held_opinions: Opinions,
                         candidate: &EditRecipe,
                         candidate_opinions: Opinions|
         -> Result<crate::advisor::Choice, crate::advisor::AdvisorError> {
            let encode = |r: &EditRecipe, o: Opinions| -> Result<Vec<u8>, crate::advisor::AdvisorError> {
                let mut jpeg = Vec::new();
                crate::render::develop_preview(&preview_img, &held_view(r, o))
                    .write_to(&mut std::io::Cursor::new(&mut jpeg), image::ImageFormat::Jpeg)
                    .map_err(|e| {
                        crate::advisor::AdvisorError::Io(std::io::Error::other(format!(
                            "encode judge render JPEG: {e}"
                        )))
                    })?;
                Ok(jpeg)
            };
            let (held_jpeg, candidate_jpeg) = (encode(held, held_opinions)?, encode(candidate, candidate_opinions)?);
            // Oversize context is OMITTED, not truncated (review R20-N5).
            let context = |r: &EditRecipe| serde_json::to_string(r).ok().filter(|s| s.len() <= 16 * 1024);
            crate::advisor::judge_choice(
                cfg,
                crate::advisor::ChoiceImages { reference: &preview.jpeg, held: &held_jpeg, candidate: &candidate_jpeg },
                context(held).as_deref(),
                context(candidate).as_deref(),
                Some(intent),
            )
        };
        // R23-4: how far this analysis may iterate, from ONE pure decision
        // (`judge_convergence`) — the target the rubric already stated in
        // words, and the round cap that keeps it bounded.
        let (target, cap) = judge_convergence(req.strength, req.think);
        // Every note this block writes, HELD until the loop ends. An adopted
        // round replaces `recipe` wholesale and clears `det_notes` with it (the
        // rationale-suffix contract), so a note pushed mid-loop would be
        // dropped by the very round it describes — the same defect R23-2 fixed
        // for the style block by moving it below the judge. Flushed onto the
        // FINAL recipe in order, which on the single-round path is
        // byte-identical to the old inline pushes (nothing is ever dropped
        // there).
        let mut log: Vec<crate::rationale::Note> = Vec::new();
        // The CANDIDATE's lens opinion, written by the propose closure and read
        // by the judge closure inside the same `visual_review_round` call. A
        // `Cell` because those two closures are alive together (one `FnMut`, one
        // `Fn`) and a plain `&mut` capture in the first would forbid the read in
        // the second; `Opinions` is `Copy`, so this is a plain slot, not
        // shared mutability of anything the round can observe out of order — the
        // round always proposes before it judges.
        let candidate_opinions = std::cell::Cell::new(Opinions::default());
        match judge_of(&recipe, opinions) {
            Err(e) => {
                log.push(crate::rationale::Note::new(
                    crate::rationale::keys::JUDGE_UNAVAILABLE,
                    vec![("e", crate::rationale::error_line(&anyhow::Error::new(e)))],
                ));
            }
            Ok(first) => {
                if verbose {
                    println!(
                        "judge    : {:.0}/100 {:?} — {}",
                        first.score, first.decision, first.critique
                    );
                }
                // The judgement describing the recipe currently held, and how
                // many guided rounds have been paid for.
                let mut current = first;
                let mut rounds_done = 0usize;
                loop {
                    // `current` describes the recipe held right now.
                    held_judgement = Some(current.clone());
                    let score1 = format!("{:.0}", current.score);
                    // R20's rule owns round 1 (a non-Accept verdict WITH an
                    // instruction); the target and the cap own every round
                    // after it. See `judge_next_round`.
                    let Some(hint) = judge_next_round(rounds_done, &current, target, cap) else {
                        log.push(crate::rationale::Note::new(
                            crate::rationale::keys::JUDGE_SCORE,
                            vec![("score", score1), ("critique", current.critique.clone())],
                        ));
                        break;
                    };
                    // Short prefix: the whole hint is bounded at 1024 in
                    // the proposer, so every prefix byte comes out of the
                    // judge's own instruction (review R20-N2).
                    let h = format!("visual judge (it SAW your previous render): {hint}");
                    if verbose {
                        println!(
                            "judge    : guided revision {}/{cap} (hint: {h})",
                            rounds_done + 1
                        );
                    }
                    let mut candidate_thinking: Option<crate::advisor::Thinking> = None;
                    let mut candidate_notes: Vec<crate::rationale::Note> = Vec::new();
                    let outcome = visual_review_round(
                        &h,
                        &recipe,
                        |h| {
                            let p = revise(&recipe, opinions, h)?;
                            candidate_thinking = p.thinking;
                            candidate_opinions.set(p.opinions);
                            candidate_notes = p.notes;
                            let mut asked = p.recipe;
                            cut_ai_masks(&mut asked, &mut candidate_notes);
                            Ok(asked)
                        },
                        |r| verifier.verify(r, meta, hist, &intent),
                        // ONE look at both develops: the held recipe under
                        // its own opinions, the candidate (the recipe the
                        // propose closure just returned) under its own.
                        |r| choose_of(&recipe, opinions, r, candidate_opinions.get()),
                    );
                    rounds_done += 1;
                    match outcome {
                        VisualRound::Adopted { recipe: r2, verdict: v2, second } => {
                            recipe = *r2;
                            // Fresh model prose — the notes described the
                            // DISCARDED recipe's tail (the suffix contract),
                            // to this candidate's own provider disclosures.
                            det_notes = std::mem::take(&mut candidate_notes);
                            // …and the working travels with its proposal.
                            thinking = candidate_thinking;
                            opinions = candidate_opinions.get();
                            verdict = v2;
                            held_judgement = Some(second.clone());
                            if verbose {
                                println!(
                                    "judge    : re-scored {:.0}/100 — adopted",
                                    second.score
                                );
                            }
                            let score2 = format!("{:.0}", second.score);
                            // Look ahead with the SAME predicate the loop
                            // head uses: an adoption that is the last word
                            // keeps R20's terminal note (byte-identical on
                            // the single-round path), while one the loop will
                            // iterate past logs the round and moves on.
                            let more =
                                judge_next_round(rounds_done, &second, target, cap).is_some();
                            log.push(crate::rationale::Note::new(
                                if more {
                                    crate::rationale::keys::JUDGE_ROUND
                                } else {
                                    crate::rationale::keys::JUDGE_ADOPTED
                                },
                                if more {
                                    vec![
                                        ("round", rounds_done.to_string()),
                                        ("score1", score1),
                                        ("score2", score2),
                                        ("target", format!("{target:.0}")),
                                    ]
                                } else {
                                    vec![
                                        ("score1", score1),
                                        ("score2", score2),
                                        ("critique", second.critique.clone()),
                                    ]
                                },
                            ));
                            if !more {
                                break;
                            }
                            current = second;
                        }
                        VisualRound::Unchanged => {
                            // The model returned the SAME settings: another
                            // round would ask the same question of the same
                            // recipe and pay for the same answer. (R20 定案 3
                            // — the short-circuit lives inside
                            // `visual_review_round`, so it fires on EVERY
                            // round, not just the first.)
                            log.push(crate::rationale::Note::new(
                                crate::rationale::keys::JUDGE_UNCHANGED,
                                vec![("score", score1), ("critique", current.critique.clone())],
                            ));
                            break;
                        }
                        VisualRound::KeptHeld { held } => {
                            // The one look's word on the develop that stays.
                            held_judgement = Some(held.clone());
                            if verbose {
                                println!(
                                    "judge    : shown both, preferred the held develop ({:.0}/100) — revision discarded",
                                    held.score
                                );
                            }
                            log.push(crate::rationale::Note::new(
                                crate::rationale::keys::JUDGE_PREFERRED_HELD,
                                vec![
                                    ("score1", score1),
                                    ("critique", held.critique.clone()),
                                ],
                            ));
                            break;
                        }
                        VisualRound::RoundFailed { e } => {
                            log.push(crate::rationale::Note::new(
                                crate::rationale::keys::JUDGE_ROUND_FAILED,
                                vec![
                                    ("score", score1),
                                    ("critique", current.critique.clone()),
                                    ("e", crate::rationale::error_line(&anyhow::anyhow!("{}", e))),
                                ],
                            ));
                            break;
                        }
                        VisualRound::RejudgeFailed { e } => {
                            log.push(crate::rationale::Note::new(
                                crate::rationale::keys::JUDGE_REJUDGE_FAILED,
                                vec![
                                    ("score", score1),
                                    ("critique", current.critique.clone()),
                                    ("e", crate::rationale::error_line(&anyhow::anyhow!("{}", e))),
                                ],
                            ));
                            break;
                        }
                    }
                }
            }
        }
        // Onto the recipe that SURVIVED the loop.
        for note in log {
            crate::rationale::push_note(&mut recipe.rationale, &mut det_notes, note);
        }
    }

    // ── R23-4 THINKING disclosure, same placement and same reason ──────────
    // The three single-sentence fields of the working that belongs to the
    // recipe actually being returned. Bounded at the trust boundary already
    // (advisor::THINK_FIELD_MAX_BYTES), so what lands here is three sentences,
    // not a transcript — the plan's per-family reasoning is deliberately NOT in
    // the rationale (it is 9 clauses long, and this string is capped and
    // reprinted on five surfaces); the CLI prints it in full below.
    if let Some(t) = &thinking {
        for (key, arg, text) in [
            (crate::rationale::keys::THINK_SCENE, "scene", &t.scene),
            (crate::rationale::keys::THINK_LOOK, "look", &t.intended_look),
            (crate::rationale::keys::THINK_CRITIQUE, "critique", &t.self_critique),
        ] {
            if !text.is_empty() {
                crate::rationale::push_note(
                    &mut recipe.rationale,
                    &mut det_notes,
                    crate::rationale::Note::new(key, vec![(arg, text.clone())]),
                );
            }
        }
        // R23-1b: the PIXEL-tool suggestions, on the SAME channel and bounded
        // the same way (≤3 entries, each `why` already capped at the trust
        // boundary). One line, because that is all this is: the model naming
        // work the develop cannot do. Nothing is executed and no parameters are
        // implied — a button here would read as "the AI has this configured",
        // and R20 settled that a paid, destructive operation is the explicit
        // caller's decision.
        if !t.pixel_tools.is_empty() {
            let tools = t
                .pixel_tools
                .iter()
                .map(|s| {
                    if s.why.is_empty() {
                        s.tool.wire().to_string()
                    } else {
                        format!("{} ({})", s.tool.wire(), s.why)
                    }
                })
                .collect::<Vec<_>>()
                .join("; ");
            crate::rationale::push_note(
                &mut recipe.rationale,
                &mut det_notes,
                crate::rationale::Note::new(
                    crate::rationale::keys::PIXEL_TOOLS,
                    vec![("tools", tools)],
                ),
            );
        }
        if verbose && !t.tool_plan.is_empty() {
            println!("plan     : the model's tool plan for this photo");
            for step in &t.tool_plan {
                println!(
                    "  {} {:<14} {}",
                    if step.used { "USE " } else { "skip" },
                    step.control,
                    step.why
                );
            }
        }
    }

    // ── R23-2 reference DISCLOSURE, after every wholesale recipe replacement ──
    // The one channel all three surfaces show, written HERE because an adopted
    // visual revision replaces `recipe` wholesale and clears `det_notes` with
    // it. In reading order: which finished photos this develop leaned on, in
    // whether they went as images, and whether the whole mechanism came up
    // empty.
    if let Some(note) = references_note(&reference_files) {
        crate::rationale::push_note(&mut recipe.rationale, &mut det_notes, note);
    }
    if !ref_previews.is_empty() {
        crate::rationale::push_note(
            &mut recipe.rationale,
            &mut det_notes,
            crate::rationale::Note::new(
                crate::rationale::keys::STYLE_REF_IMAGE,
                vec![("n", ref_previews.len().to_string())],
            ),
        );
    }
    if let Some(e) = &ref_image_err {
        crate::rationale::push_note(
            &mut recipe.rationale,
            &mut det_notes,
            crate::rationale::Note::new(
                crate::rationale::keys::STYLE_REF_IMAGE_FAILED,
                vec![("e", e.clone())],
            ),
        );
    }
    if let Some(tier) = direction_adherence_tier(user_direction, req.adherence) {
        crate::rationale::push_note(
            &mut recipe.rationale,
            &mut det_notes,
            crate::rationale::Note::new(
                crate::rationale::keys::ADVISOR_NOTE_DIRECTION_ADHERENCE,
                vec![("tier", tier.into())],
            ),
        );
    }
    if let Some(note) = style_gap_note(req.library_style(), ref_str, search.gap.as_deref(), searched_none) {
        crate::rationale::push_note(&mut recipe.rationale, &mut det_notes, note);
    }
    // Which picture this analysis looked at, when it is not the one the
    // deliverable starts from because the develop failed.
    if let advise::FrameSource::FellBack(e) = &frame_source {
        crate::rationale::push_note(
            &mut recipe.rationale,
            &mut det_notes,
            crate::rationale::Note::new(crate::rationale::keys::ANALYSIS_FRAME_FELL_BACK, vec![("e", e.clone())]),
        );
    }

    // Base look, stamped in ONE place for every surface: the proposal and the
    // verification above both ran over a frame that already CONTAINS the
    // start — the calibrated neutral develop of a RAW, or the camera's
    // embedded preview whose look the curve approximates — so the AI's JSON
    // round-trip never decides it. A saved recipe.json owns its curve verbatim (a legacy save
    // must keep rendering as it was tuned); otherwise a fresh estimate.
    // Without this, a CLI-written analyze recipe carried an empty curve and
    // the open-time "recipe.json keeps its saved curve" rule then pinned the
    // dark pre-base-look rendering onto that photo forever.
    //
    // Its OWN read of the saved recipe (the WB anchor above took an earlier one
    // because the prompt needed it): this stamp is the snapshot's only consumer,
    // so it stays as late — and as fresh — as it has always been.
    match saved_recipe_snapshot(raw, &crate::diag::Diag::about(sink, raw)) {
        Some(saved) => {
            // The era stamp travels WITH the curve (the paste rule): the
            // proposer's recipe is era-2 by Default — or whatever integer the
            // model chose to emit, since the strict schema forces the field —
            // and stamping a saved era-1 curve under either laundered it past
            // every repair permanently, from the very writer (Analyze) that
            // produces the canonical recipe.json.
            recipe.version = saved.version;
            recipe.base_curve = saved.base_curve;
            recipe.lens_profile = saved.lens_profile;
            // v1.17.0: the profile and Look the saved develop starts from
            // are calibration too (a refine's carry-over restates them from
            // its own base below).
            recipe.camera_profile = saved.camera_profile;
            recipe.look = saved.look;
        }
        None => {
            // A fresh start by THIS build — and the stamp is authored here,
            // never by the model: version is provenance, and the response
            // schema makes the model emit SOMETHING for it.
            recipe.version = crate::recipe::CALIB_ERA;
            fresh_canvas_start(raw, &crate::diag::Diag::about(sink, raw)).stamp(&mut recipe);
            recipe.lens_profile = fresh_lens_profile(raw);
        }
    }
    // The as-shot WB anchor is the third calibration half — same saved-first
    // rule, via the ONE early snapshot (the prompt named these very values and
    // the judge above rendered against them, so the anchor the model was told,
    // the anchor it was scored on and the anchor delivered are all one).
    recipe.as_shot_k = anchor_k;
    recipe.as_shot_tint = anchor_tint;
    // The stamp is complete, and every number this call produced -- the fit's
    // residual and the judge's score alike -- was read before it existed. Same
    // disclosure as CLI `match`, from the other production stamper.
    // REFINE means "adjust MY edit", so it must not delete work the model was
    // never able to return. The strict response schema
    // (advisor::catalogue::edit_recipe_schema) can express only LINEAR and RADIAL
    // primary geometry; it carries no components, no enabled toggle, no colour
    // gains and no mask role — so a round-trip silently dropped every bitmap
    // mask (AI-selected sky/subject, painted, reverse-fit zones) with its
    // recolour gains. The result then auto-saves. Carry those back from the base
    // the user actually had — and, for the three manual lens fields the schema
    // DOES carry since R23-1b, keep the photographer's value only where this
    // proposal said nothing about them.
    //
    // On the calibrated analysis frame (a fresh analysis of a RAW, so there is
    // no base to carry from) the judge already read the calibration in the
    // pixels: nothing was read before it existed, and the note is not owed.
    if !calibrated_frame {
        carry_over_then_note_domain(&mut recipe, base, opinions, &mut det_notes);
    }
    Ok((recipe, verdict, det_notes, held_judgement))
}

/// The LAST two steps of [`produce_recipe`]'s stamp, in the one order that is
/// right: the carry-over first, the domain note after it. The carry-over may
/// replace the lens profile the stamp just wrote with the one the
/// photographer's base actually has (its toggles included), and that profile
/// is part of the frame the note describes — so a note read before it could
/// name a domain shift the delivered recipe does not have, or miss one it
/// does. One function, so a test pins the order instead of the position of
/// two lines in a thousand-line body.
fn carry_over_then_note_domain(
    recipe: &mut EditRecipe,
    base: Option<&EditRecipe>,
    opinions: Opinions,
    det_notes: &mut Vec<crate::rationale::Note>,
) {
    if let Some(b) = base {
        carry_over_unrepresentable(recipe, b, opinions, Some(&mut *det_notes));
    }
    let shift = post_stamp_domain_shift(recipe);
    note_post_stamp_domain(&mut recipe.rationale, det_notes, shift);
}

/// "These are the looks it followed" — the transparency half of feedback #6
/// (R23-2). `None` when nothing was found: the gap note below covers that
/// case, and a "referenced 0 photos" line would be noise.
pub fn references_note(files: &[String]) -> Option<crate::rationale::Note> {
    if files.is_empty() {
        return None;
    }
    Some(crate::rationale::Note::new(
        crate::rationale::keys::STYLE_NEIGHBOURS,
        vec![("files", files.join(", ")), ("n", files.len().to_string())],
    ))
}

/// "This develop asked for the reference looks and got NOTHING" — the
/// disclosure that closes feedback #6's silent arms with ONE condition
/// (R23-2): keyed off the FINAL reference, so no library at all and a search
/// that found nothing share one note, while a known cause — an unusable
/// file, embedding switched off, a failed query — names itself. A search
/// that RAN and found no finished photo sharing this photo's scene and light
/// (`searched_none`) is its own cause, and says that instead.
///
/// A pure function so every arm is testable without a paid call — the
/// production path reaches this only after minutes of network work.
pub fn style_gap_note(
    strength: f32,
    reference: Option<&str>,
    load_err: Option<&str>,
    searched_none: bool,
) -> Option<crate::rationale::Note> {
    // Nothing was asked for, or the reference arrived: nothing to disclose.
    // (A claim about a mechanism the user switched off is its own honesty bug.)
    if strength <= 0.0 || reference.is_some() {
        return None;
    }
    Some(match load_err {
        Some(e) => crate::rationale::Note::new(
            crate::rationale::keys::STYLE_UNAVAILABLE,
            vec![("e", crate::rationale::error_line(&anyhow::anyhow!("{}", e)))],
        ),
        None if searched_none => crate::rationale::Note::new(
            crate::rationale::keys::STYLE_NO_SHARED_LIGHT,
            vec![("pct", format!("{:.0}", strength.clamp(0.0, 1.0) * 100.0))],
        ),
        None => crate::rationale::Note::new(
            crate::rationale::keys::STYLE_NO_REFERENCE,
            vec![("pct", format!("{:.0}", strength.clamp(0.0, 1.0) * 100.0))],
        ),
    })
}

// ── judge CONVERGENCE (R23-4, feedback #13) ────────────────────────────────
//
// R20 shipped a loop that could only ask "did that make it worse?"
// (`visual_review_round`'s do-no-harm `>=`). The judge's rubric has stated an
// ABSOLUTE scale since day one — `judge.rs`: 90+ ship as-is, 75-89 good with
// minor polish left, 50-74 clearly improvable — and nothing read it, so a
// develop scored 62 and stopped there as contentedly as one scored 91.
//
// These are the three target scores that scale, one per strength band. They are
// TASTE constants, not measurements: named and adjacent so a retune is one edit
// with the whole ladder visible, and pinned by
// `the_convergence_ladder_is_gated_and_ordered`.
const JUDGE_TARGET_RESTRAINED: f32 = 78.0;
const JUDGE_TARGET_BALANCED: f32 = 82.0;
const JUDGE_TARGET_COMMITTED: f32 = 88.0;

/// The score this analysis iterates toward, and the CAP on guided rounds.
///
/// Both scale with the strength axis: a restrained develop is finished sooner,
/// by definition, than one the photographer asked to commit. The cap is GATED,
/// though — R20's first定案 is that a paid visual round is an explicit caller
/// decision, and multiplying rounds multiplies that spend, so anything past the
/// historical single round needs the user to have asked for depth (`think`) or
/// for a bold grade (the committed band). Everything else keeps exactly the
/// round budget every release since R20 has had.
///
/// The gate is a DISJUNCTION and every cost disclosure has to read that way
/// (R23 review MED-2): `think` alone raises the ceiling, and a Strength above
/// 70% alone raises it too, with no box ticked — the worst case of 17 calls
/// (10 carrying images) belongs to EITHER, not to both together. The GUI's
/// three tooltips and the CLI's `--strength` help all say it disjunctively for
/// that reason.
///
/// `judge = false` (batch, eval) never reaches this: the whole block is behind
/// that gate, so the unattended surfaces cannot iterate at all.
pub(crate) fn judge_convergence(strength: GradeStrength, think: bool) -> (f32, usize) {
    let (target, cap) = match strength.tier() {
        StrengthTier::Restrained => (JUDGE_TARGET_RESTRAINED, 1),
        StrengthTier::Balanced => (JUDGE_TARGET_BALANCED, 2),
        StrengthTier::Committed => (JUDGE_TARGET_COMMITTED, 3),
    };
    let deep = think || strength.tier() == StrengthTier::Committed;
    (target, if deep { cap } else { 1 })
}

/// May the judge buy ANOTHER guided round, and with what instruction?
///
/// `Some(hint)` runs a round; `None` means the reviewed develop stands. The
/// FIRST round's test is R20's, unchanged and unconditional: a non-Accept
/// verdict carrying an instruction. `target` deliberately does NOT apply at
/// `rounds_done == 0` — a default-path analysis must behave exactly as it did
/// before R23-4 whatever the target says, and suppressing the historical round
/// because a 79 already cleared 78 would be a silent behaviour change dressed
/// up as convergence. From the second round on the target IS the stop
/// condition, so the loop finally knows the difference between "not worse" and
/// "good enough".
pub(crate) fn judge_next_round(
    rounds_done: usize,
    j: &crate::advisor::Judgement,
    target: f32,
    cap: usize,
) -> Option<&str> {
    if rounds_done >= cap || (rounds_done > 0 && j.score >= target) {
        return None;
    }
    // An Accept's hint (if any) is advice, not a request — only a
    // revise/reject verdict WITH an instruction buys the round.
    if j.decision == Decision::Accept {
        return None;
    }
    j.hint.as_deref().map(str::trim).filter(|h| !h.is_empty())
}

/// Outcome of one judge-guided visual revision round (R20 closed loop).
pub(crate) enum VisualRound {
    /// Shown both renders, the judge preferred the revision — it replaces the
    /// recipe, `verdict` is the data verifier's fresh word on it and `second`
    /// the judge's word on it (its score is the round's new score).
    Adopted {
        recipe: Box<EditRecipe>,
        verdict: Verdict,
        second: crate::advisor::Judgement,
    },
    /// The revision came back with IDENTICAL settings — nothing to verify or
    /// re-judge (two paid calls saved), and no "was adopted" claim for a
    /// recipe that never changed (review R20-S3).
    Unchanged,
    /// Shown both renders, the judge preferred the HELD develop (a tie
    /// included) — the revision is discarded (do-no-harm). `held` is the
    /// judge's word on the develop it preferred.
    KeptHeld { held: crate::advisor::Judgement },
    /// Propose or verify failed — nothing to compare, keep the reviewed recipe.
    RoundFailed { e: String },
    /// The revision exists but could not be re-judged — an UNCOMPARED swap
    /// would gamble the reviewed recipe on it, so it is discarded.
    RejudgeFailed { e: String },
}

/// ONE guided revision, adopt-or-keep. Factored over closures so the
/// contract — a revision replaces the reviewed recipe only when the judge,
/// shown the held render and the candidate render in ONE look, PREFERS the
/// candidate; an identical revision short-circuits; and every failure keeps
/// the reviewed recipe — is testable without a network (the three steps are
/// remote in production). `choose` is handed the candidate; the held recipe
/// is the caller's to render beside it.
///
/// It used to compare two independent absolute scores (`second >= first`):
/// noisy, and a tie favoured the re-roll. A preference read off one look at
/// both, with a tie resolved to the held develop by the prompt, is neither.
pub(crate) fn visual_review_round(
    hint: &str,
    current: &EditRecipe,
    propose: impl FnOnce(&str) -> Result<EditRecipe, crate::advisor::AdvisorError>,
    verify: impl FnOnce(&EditRecipe) -> Result<Verdict, crate::advisor::AdvisorError>,
    choose: impl FnOnce(&EditRecipe) -> Result<crate::advisor::Choice, crate::advisor::AdvisorError>,
) -> VisualRound {
    let revised = match propose(hint) {
        Ok(r) => r,
        Err(e) => return VisualRound::RoundFailed { e: e.to_string() },
    };
    // SETTINGS equality, not struct equality: the model's prose (rationale,
    // confidence) differs every call, so raw == would never fire — the no-op
    // being caught is "same sliders/curves/masks", the render-identical case.
    let strip = |r: &EditRecipe| {
        let mut c = r.clone();
        c.rationale = String::new();
        c.confidence = 0.0;
        c
    };
    if strip(&revised) == strip(current) {
        return VisualRound::Unchanged;
    }
    let v2 = match verify(&revised) {
        Ok(v) => v,
        Err(e) => return VisualRound::RoundFailed { e: e.to_string() },
    };
    match choose(&revised) {
        Ok(c) if c.prefers_candidate => VisualRound::Adopted {
            recipe: Box::new(revised),
            verdict: v2,
            second: c.winner,
        },
        Ok(c) => VisualRound::KeptHeld { held: c.winner },
        Err(e) => VisualRound::RejudgeFailed { e: e.to_string() },
    }
}

/// The ADJUST envelope: what the model is told when `base` is the edit the
/// photographer is looking at (2026-10-21, replacing the one-line refine
/// envelope). It names the frame it sees, asks for the COMPLETE recipe that
/// replaces the edit, and says how to select a part of the picture — an `ai`
/// mask by content, a `range` to confine it, a gradient for the rest — one
/// mask per named part, an existing mask reused by its byte-exact `name`.
pub(crate) fn adjust_envelope(base_json: &str, request: Option<&str>) -> String {
    format!(
        "ADJUST the photographer's CURRENT edit of this photograph as they ask — do not start \
         over. IMAGE 1 shows the photograph AS IT LOOKS NOW, developed from the negative by the \
         CURRENT EDIT below. Return the COMPLETE EditRecipe that REPLACES that edit — it is \
         applied to the negative, not on top of the picture you see — keeping every value the \
         request does not touch and changing exactly what it implies. Use the whole control \
         set the catalogue lists (tone, white balance, presence, HSL, colour grading, curves, \
         detail, framing) AND the local masks: when the request names a PART of the picture — \
         the sky, the subject, a person, a building, the foreground — put the change on a mask \
         instead of the globals. A kind=ai mask is cut by a local segmenter after you answer: \
         what=sky, what=subject (the main subject), or what=object under the point ref_x/ref_y \
         (0..1 frame coordinates, origin top-left), and for people what=face, what=eyes or \
         what=background (everything but the person), found on the photo itself without a \
         point; add a `range` (luminance or colour) to \
         confine any mask further; use linear and radial masks for gradients and vignettes. \
         One mask per named part: to change a mask the CURRENT EDIT already has, return it \
         with its `name` byte-exact (its selection is kept) rather than adding a second one on \
         the same part, and never stack two masks on one part. CURRENT EDIT (EditRecipe JSON): \
         {base_json}. REQUEST: {}",
        request.unwrap_or("make a small, tasteful improvement")
    )
}

/// Re-attach what the AI's response schema CANNOT express, from the refine
/// base the photographer actually had.
///
/// `advisor::catalogue::edit_recipe_schema` can encode only LINEAR and RADIAL
/// primary geometry; it carries no components, no enabled toggle, no colour
/// gains and no mask role. That loss list is the `engine_only` column of
/// `advisor::catalogue::LOCAL_CONTROLS` / `RECIPE_CONTROLS` plus the Bitmap
/// geometry the schema omits — re-checked at R23-1b, which SHRANK it: the
/// radial `angle` and the three manual lens fields are in the schema now, so
/// neither is carried blindly any more (the lens trio is settled by `lens`
/// below, and a rotated ellipse is simply returned). A missing bitmap mask in
/// the response carries NO intent — the model had no way to return one — yet
/// the refined recipe auto-saves, so every AI-selected sky/subject mask,
/// painted mask and reverse-fit zone (with its recolour gains) silently
/// disappeared the moment the user clicked Refine.
///
/// `opinions` is the set of NULLABLE controls the model actually stated
/// (R23-1b for the three manual lens controls; 2026-10-21 for the post-crop
/// vignette, the grain, the B&W treatment and the Calibration panel). The
/// overwrite below used to be unconditional, with a sound reason at the time
/// — the model never saw those fields, so its zeros meant nothing. Now that it
/// can state them, an unconditional overwrite would make the schema addition
/// a no-op on exactly the path (a refine or an adjust) where a hand-dialled
/// value is most likely to exist; a null is "no opinion" and the base's value
/// is carried, a number is the answer and stands. `Opinions::default()`
/// (nothing stated) reproduces the historical behaviour exactly, which is
/// what every non-schema proposal passes.
pub(crate) fn carry_over_unrepresentable(
    recipe: &mut EditRecipe,
    base: &EditRecipe,
    opinions: Opinions,
    notes: Option<&mut Vec<crate::rationale::Note>>,
) {
    use crate::recipe::{MaskGeometry, MaskRole};

    let schema_loses = |m: &crate::recipe::LocalAdjustment| {
        matches!(&m.mask, MaskGeometry::Bitmap { .. })
            || !m.components.is_empty()
            || !m.enabled
            || m.color_gains.is_some()
            || m.role != MaskRole::Custom
    };

    let mut carried_indices = Vec::new();
    let mut unmatched = false;
    for (base_index, original) in base.masks.iter().enumerate().filter(|(_, m)| schema_loses(m)) {
        let returned_matches: Vec<usize> = recipe
            .masks
            .iter()
            .enumerate()
            .filter_map(|(i, m)| (m.name == original.name).then_some(i))
            .collect();
        let base_name_is_unique = !original.name.is_empty()
            && base.masks.iter().filter(|m| m.name == original.name).count() == 1;

        if base_name_is_unique && returned_matches.len() == 1 {
            let refined = &mut recipe.masks[returned_matches[0]];
            // Only the raster geometry is un-returnable now: the model can
            // state a radial `angle` (R23-1b), so a rotated ellipse it sends
            // back IS its answer and re-imposing the base's rotation would
            // ignore it.
            //
            // RASTER-BACKED, not `Bitmap` (`render::is_raster_backed`): the
            // reverse-fit's sky/land zones are Select Sky components now
            // (`recipe::MaskGeometry::select_sky`), and asking the variant
            // would have let a schema response replace a zone's geometry with
            // whatever shape it named — orphaning the fit's own alpha and
            // putting the zone's dials on a gradient. That is precisely the
            // "the reverse-fit zone silently disappeared the moment the user
            // clicked Refine" defect this function exists for.
            if crate::render::is_raster_backed(&original.mask) {
                refined.mask = original.mask.clone();
            }
            refined.components = original.components.clone();
            refined.enabled = original.enabled;
            refined.color_gains = original.color_gains;
            refined.role = original.role;
        } else if crate::render::is_raster_backed(&original.mask)
            && original.name.is_empty()
        {
            // No schema response can be a round-trip copy of an unnamed raster
            // selection, so preserve the existing prepend behaviour. The zone
            // masks reach this arm exactly as they did as bitmaps: their `name`
            // is empty by construction (the display label comes from
            // `MaskRole::en_name`).
            carried_indices.push(base_index);
        } else {
            // A state-bearing mask the response did not identifiably return.
            // The returned list may hold its RENAMED refined copy — keeping
            // both applies the coverage twice, and a same-name discard only
            // covered the obedient half: a renamed copy sailed through it.
            // No guess is safe, so the wholesale fallback below takes over.
            unmatched = true;
        }
    }

    if unmatched {
        // Conservative wholesale fallback: the base masks stand unchanged and
        // the response's MASK edits are discarded (its global refinements
        // stay). The prompt pins mask names, so this is the disobedient-
        // response path — and the rationale says what happened, because a
        // silent revert here reads as "the model ignored my masks".
        recipe.masks = base.masks.clone();
        let note = crate::rationale::Note::plain(crate::rationale::keys::MASKS_NOT_PRESERVED);
        recipe.rationale.push_str(&crate::rationale::render_one(&note));
        if let Some(v) = notes
            && v.len() < crate::rationale::MAX_NOTES
        {
            v.push(note);
        }
    } else {
        carried_indices.sort_unstable();
        carried_indices.dedup();
        if !carried_indices.is_empty() {
            let proposed = std::mem::take(&mut recipe.masks);
            recipe.masks =
                carried_indices.into_iter().map(|i| base.masks[i].clone()).collect();
            recipe.masks.extend(proposed);
        }
    }
    // Manual lens corrections are geometry the photographer dialled in, and a
    // response that says NOTHING about them (null, or a proposer with no such
    // field at all) must not re-warp the frame by defaulting them. A response
    // that DOES state one is answering the question it was asked — the
    // catalogue tells it null means "no opinion" and 0 means "zero it" — so
    // that value stands.
    // A NULLABLE control is carried only where this proposal said nothing
    // about it: null was "no opinion", a number (or the switch's boolean) is
    // the answer. Pinned by `an_unlocked_control_is_carried_only_where_the_
    // model_said_nothing`, which derives the field list from the registry.
    macro_rules! carry_unless_stated {
        ($($field:ident),* $(,)?) => {
            $( if !opinions.stated(stringify!($field)) { recipe.$field = base.$field; } )*
        };
    }
    carry_unless_stated!(lens_distortion, lens_vignette, lens_vignette_mid);
    // The lens PROFILE (with the user's toggles) rides too — but only when
    // the base actually carries one: a refine caller that still pre-strips
    // it to Default is sending a sentinel, never "the user turned everything
    // off" (a real profile keeps its in-camera data vectors even with every
    // toggle off, and a data-less photo's profile equals Default on both
    // sides). Without this, Refine reverted unsaved lens toggles to the
    // saved profile stamped above.
    if base.lens_profile != Default::default() {
        recipe.lens_profile = base.lens_profile.clone();
    }
    // The nine CARRIED effects (R25 B2) ride too, and they have no other way
    // home: they are `engine_only`, so the response schema cannot restate
    // them, and unlike the calibration nothing re-stamps them per photo. A
    // refine that dropped them would strip the photographer's imported
    // Lightroom grain / post-crop vignette from the recipe AND — because we
    // own those keys now, so the merge strips before rewriting — from the
    // sidecar beside the RAW on the very next save. That is data loss, not a
    // missing feature. `carried_effects_survive_a_refine` re-derives the field
    // list from `Tier::CarriedOnly`, so the B3/B4 rows fail loudly here until
    // this block is widened with them.
    // The colour field rides for the same reason and with the same force
    // (R33 §G): it is `engine_only`, so no response can restate it, and
    // nothing re-stamps it per photo. A refine that dropped it would silently
    // delete a solved field the user can see in the canvas.
    recipe.colour_field = base.colour_field.clone();
    recipe.modules = base.modules.clone();
    // …and so does every other engine-only carrier with no `crs:` key
    // (2026-10-13): the imported spot removals, the generative-fill layers and
    // the AI lens blur. Each is pixels or geometry measured from THIS photo,
    // the schema never asks for them, and the GUI lands a refine by replacing
    // the card's recipe whole — so a refine without these lines silently
    // deleted the removals and the layers. Pinned from the registry by
    // `every_crs_less_engine_carrier_survives_a_refine`.
    recipe.retouch = base.retouch.clone();
    recipe.pixel_layers = base.pixel_layers.clone();
    recipe.lens_blur = base.lens_blur.clone();
    // …and so does the nested layer of a two-layer develop (v1.19.4), untouched:
    // the schema never asks for it, the response edits top-level keys only, and
    // a refine that dropped it would delete a whole layer from the card.
    recipe.base_layer = base.base_layer.clone();
    recipe.manual_layer = base.manual_layer.clone();
    carry_unless_stated!(post_crop_vignette);
    carry_unless_stated!(post_crop_vignette_mid);
    carry_unless_stated!(post_crop_vignette_feather);
    carry_unless_stated!(post_crop_vignette_round);
    carry_unless_stated!(post_crop_vignette_style);
    carry_unless_stated!(post_crop_vignette_hl);
    recipe.lens_profile_distortion_scale = base.lens_profile_distortion_scale;
    recipe.lens_profile_vignetting_scale = base.lens_profile_vignetting_scale;
    // v1.5.0 F6: the Transform panel. Engine-only, so no response restates any
    // of it, and one of them — `upright_transform` — is Adobe's own measurement
    // of this photograph, which nothing on this side could recompute. A refine
    // that dropped these would straighten a building and then un-straighten it
    // on the next save.
    recipe.perspective_vertical = base.perspective_vertical;
    recipe.perspective_horizontal = base.perspective_horizontal;
    recipe.perspective_rotate = base.perspective_rotate;
    recipe.perspective_scale = base.perspective_scale;
    recipe.perspective_aspect = base.perspective_aspect;
    recipe.perspective_x = base.perspective_x;
    recipe.perspective_y = base.perspective_y;
    recipe.perspective_upright = base.perspective_upright;
    recipe.upright_transform = base.upright_transform.clone();
    recipe.crop_constrain_to_warp = base.crop_constrain_to_warp;
    // v1.5.0 F7: which rendering this photograph starts from. Neither is a
    // number the model was asked for, and both are the photographer's own
    // choice made in Lightroom — a refine that dropped them would develop the
    // next save through a different profile than the one on screen.
    recipe.camera_profile = base.camera_profile.clone();
    recipe.look = base.look.clone();
    // The effects, the B&W treatment and the calibration (below) are
    // NULLABLE rows since 2026-10-21: the base's value rides only where the
    // response answered null.
    carry_unless_stated!(grain);
    carry_unless_stated!(grain_size);
    carry_unless_stated!(grain_rough);
    // R25 B3 widened the block by fifteen: the eight detail axes (carried
    // then, rendered since v1.5.0 and engine-only either way), the auto-CA
    // switch and the six de-fringe keys. Same argument, one sharper edge —
    // de-fringe's neutral is ADOBE'S DEFAULT, not zero, so a dropped hue
    // window would not merely lose a value, it would write 0/0 into the
    // sidecar and change what Lightroom renders.
    recipe.sharpen_radius = base.sharpen_radius;
    recipe.sharpen_detail = base.sharpen_detail;
    recipe.sharpen_mask = base.sharpen_mask;
    recipe.nr_detail = base.nr_detail;
    recipe.nr_contrast = base.nr_contrast;
    recipe.color_nr = base.color_nr;
    recipe.color_nr_detail = base.color_nr_detail;
    recipe.color_nr_smooth = base.color_nr_smooth;
    // v1.5.0: which of the carried COMPANIONS hold a real zero rides with
    // them. Engine-only bookkeeping with no `crs:` spelling, so no response
    // restates it — and without it a Detail the photographer set to 0 would
    // come home as "absent" and render at Lightroom's 25.
    recipe.explicit_zero = base.explicit_zero.clone();
    recipe.auto_lateral_ca = base.auto_lateral_ca;
    recipe.defringe_purple = base.defringe_purple;
    recipe.defringe_purple_lo = base.defringe_purple_lo;
    recipe.defringe_purple_hi = base.defringe_purple_hi;
    recipe.defringe_green = base.defringe_green;
    recipe.defringe_green_lo = base.defringe_green_lo;
    recipe.defringe_green_hi = base.defringe_green_hi;
    // The manual CA pair rides too, and it is the ONE pair here that RENDERS.
    // It is `engine_only` for a reason of its own (catalogue.rs: a 1–3 px
    // edge artefact the advisor's ~1024 px preview cannot show), which means
    // the schema never asks for it and it has no other way home — exactly the
    // carried case, minus the tier. `carried_effects_survive_a_refine` covers
    // it explicitly, since the derivation there is by `Tier::CarriedOnly`.
    recipe.ca_r = base.ca_r;
    recipe.ca_b = base.ca_b;
    // v1.5.0: the parametric tone curve rides on the Detail axes' ground — it
    // renders, it is engine-only (the model states the point curve instead),
    // and its keys are owned, so a dropped region would take the
    // photographer's Lightroom curve out of the sidecar on the next save.
    recipe.param_shadows = base.param_shadows;
    recipe.param_darks = base.param_darks;
    recipe.param_lights = base.param_lights;
    recipe.param_highlights = base.param_highlights;
    recipe.param_shadow_split = base.param_shadow_split;
    recipe.param_midtone_split = base.param_midtone_split;
    recipe.param_highlight_split = base.param_highlight_split;
    // v1.5.0: the Calibration panel, the B&W treatment and the point colours
    // ride on the same ground — they render, they are engine-only (the model
    // states colour through the mixer and the grade), and their sidecar
    // properties are owned, so a dropped value would take the photographer's
    // own Lightroom calibration, grey mix or swatches out of the file on the
    // next save.
    carry_unless_stated!(cal_shadow_tint);
    carry_unless_stated!(cal_red_hue);
    carry_unless_stated!(cal_red_sat);
    carry_unless_stated!(cal_green_hue);
    carry_unless_stated!(cal_green_sat);
    carry_unless_stated!(cal_blue_hue);
    carry_unless_stated!(cal_blue_sat);
    carry_unless_stated!(convert_to_grayscale);
    carry_unless_stated!(gray_red);
    carry_unless_stated!(gray_orange);
    carry_unless_stated!(gray_yellow);
    carry_unless_stated!(gray_green);
    carry_unless_stated!(gray_aqua);
    carry_unless_stated!(gray_blue);
    carry_unless_stated!(gray_purple);
    carry_unless_stated!(gray_magenta);
    recipe.point_colors = base.point_colors.clone();
    // v1.5.0 F8: HDR edit mode, its headroom and the seven SDR-rendition
    // controls, on the same ground again — rendered, engine-only, owned keys.
    // The edge here is the MODE: it is the gate the other eight render behind,
    // so a Refine that dropped it would not merely lose a slider, it would
    // switch off a photograph's whole rendition and write that decision back
    // into the sidecar, with the seven still sitting in the file saying
    // otherwise.
    recipe.hdr_edit = base.hdr_edit;
    recipe.hdr_max_ev = base.hdr_max_ev;
    recipe.sdr_blend = base.sdr_blend;
    recipe.sdr_brightness = base.sdr_brightness;
    recipe.sdr_contrast = base.sdr_contrast;
    recipe.sdr_highlights = base.sdr_highlights;
    recipe.sdr_shadows = base.sdr_shadows;
    recipe.sdr_whites = base.sdr_whites;
    recipe.sdr_clarity = base.sdr_clarity;
    // R25 B4: the Transform / profile-name pass-through block rides for the
    // SAME reason and with the sharpest edge of all. It is `EngineCarrier`, so
    // no response can restate it; we now OWN its nine keys, so the next
    // save's merge strips them out of the user's sidecar before rewriting —
    // and the writer emits only what the map holds. A Refine that dropped this
    // map would therefore delete the photographer's Upright correction and
    // camera profile from the file beside their RAW, permanently, without a
    // single control having moved. `carried_effects_survive_a_refine` derives
    // its field list from the tiers that render nothing, so this line is
    // required to exist by the same test the B2/B3 blocks answer to.
    recipe.passthrough = base.passthrough.clone();
    carry_radial_carried_attributes(recipe, base);
    // THE ERA RULE (v1.5.0): the refined recipe is no more current than the
    // base it copied the lines above from. The advisor stamps its response
    // `SCHEMA_ERA` — every number the model returns answers this build's
    // control list — but every engine-only value above is the BASE's, and a
    // base older than a control holds that control's serde default, not a
    // value. Stamped current, that default would OWN its key, and the next
    // save would strip the photographer's own Lightroom value from the sidecar
    // (a v1.4 recipe's Refine deleting its parametric curve). A key the model
    // MOVED still publishes, because the era gate releases any key that left
    // its default (`xmp::unspoken_attr_keys`).
    recipe.schema_era = recipe.schema_era.min(base.schema_era);
    recipe.clamp(); // the size caps still apply after re-attaching
}

/// `crs:Midpoint` and `crs:Version` ride home from the refine base (R27 L-09).
///
/// The two are CARRIED-ONLY radial attributes: Lightroom writes them on every
/// radial, this engine never consults them, and `advisor::catalogue`'s mask
/// geometry schema deliberately omits them — a model cannot know a value it
/// never saw, and a required property is a property it would invent. The cost
/// was that a Refine returned the geometry with both at their serde defaults
/// (50 / 2), so refining an imported Lightroom radial silently rewrote the
/// photographer's Midpoint on the very next save.
///
/// R25 registered this as 「not worth fixing」 on the ground that the fix meant
/// widening `schema_loses` above — the state-bearing predicate that decides
/// which masks take the WHOLESALE-REVERT path. That reasoning stands, so this
/// does not touch it: it is a separate pass over the matched masks, it can
/// neither set `unmatched` nor change which masks are carried, and a base
/// whose masks the response did not identifiably return has already had them
/// restored verbatim by then (making this a self-copy).
///
/// Matching is the SAME rule the block above uses — the base name is unique
/// and exactly one returned mask answers to it — and only Radial → Radial
/// copies: a response that sent back a different geometry KIND is a new shape,
/// with no midpoint of the old one to inherit.
fn carry_radial_carried_attributes(recipe: &mut EditRecipe, base: &EditRecipe) {
    use crate::recipe::MaskGeometry;
    let carried = |g: &MaskGeometry| match g {
        MaskGeometry::Radial { midpoint, mask_version, .. } => Some((*midpoint, *mask_version)),
        _ => None,
    };
    for original in base.masks.iter() {
        let Some((midpoint, mask_version)) = carried(&original.mask) else { continue };
        if original.name.is_empty()
            || base.masks.iter().filter(|m| m.name == original.name).count() != 1
        {
            continue;
        }
        let answers: Vec<usize> = recipe
            .masks
            .iter()
            .enumerate()
            .filter_map(|(i, m)| (m.name == original.name).then_some(i))
            .collect();
        let [i] = answers[..] else { continue };
        if let MaskGeometry::Radial { midpoint: mp, mask_version: mv, .. } =
            &mut recipe.masks[i].mask
        {
            *mp = midpoint;
            *mv = mask_version;
        }
    }
}

/// Was this saved curve estimated by an EARLIER calibration era?
///
/// Every non-empty `base_curve` the store holds was estimated by the build
/// that wrote it (no surface edits one by hand), and the estimator has
/// changed twice: era 1 read a washed working develop, era 2 matched pixel
/// histograms and took the rendition's texture for tone
/// (`render::camera_base_knots`). A curve stamped below [`CALIB_ERA`] is
/// therefore re-estimated on the next open, whatever its shape. Until
/// 2026-09-23 only an era-1 curve that LOOKED washed was (every interior
/// input above the half and the curve darkening somewhere), and an era-2
/// curve never, so a photo saved under either kept its old look for good —
/// the operator ruled that it must not.
///
/// An EMPTY curve is left alone: it is the identity verdict, or a recipe
/// written before base looks existed, and every legacy develop was tuned on
/// exactly that rendering. Endpoints alone (fewer than three knots) are the
/// same nothing.
///
/// [`CALIB_ERA`]: crate::recipe::CALIB_ERA
pub fn base_curve_is_pre_era(version: u32, curve: &[[f32; 2]]) -> bool {
    version < crate::recipe::CALIB_ERA && curve.len() >= 3
}

/// Successful estimates already computed this run, keyed by photo identity —
/// including the EMPTY answer, which is the estimator's identity verdict
/// ("this photo needs no base look"), but never an inability: those must
/// retry once the file is readable again.
///
/// The repair is asked on every open AND, since the render funnel carries it,
/// on every render of an affected photo. Each estimate costs a RAW decode plus
/// a working-resolution develop, and the answer cannot change while the
/// process runs, so paying it once per photo is the difference between a
/// correction and a stall on the UI thread.
///
/// Identity = size + mtime (the thumbnail cache's convention): an in-place
/// replacement is caught whenever it changes either; an equal-size,
/// timestamp-preserving swap is NOT, and content-hashing a 50-120 MB RAW per
/// check would cost the very read this memo exists to avoid.
type CurveMemoKey = (PathBuf, CurveIdent);

fn fresh_curve_memo()
-> &'static std::sync::Mutex<std::collections::HashMap<CurveMemoKey, Vec<[f32; 2]>>> {
    static MEMO: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<CurveMemoKey, Vec<[f32; 2]>>>,
    > = std::sync::OnceLock::new();
    MEMO.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// The (size, mtime) half of the memo key. CAPTURE IT BEFORE READING the
/// file: an answer must be filed under the identity of the content it was
/// computed FROM, so a file replaced mid-read lands under the OLD key and
/// the next reader (new identity) recomputes. The repair does this; primers
/// must too — stat'ing after a multi-second develop filed a mid-open
/// replacement's NEW identity with the OLD content's answer, permanently.
pub type CurveIdent = (u64, Option<std::time::SystemTime>);

pub fn curve_ident(raw: &Path) -> CurveIdent {
    std::fs::metadata(raw).ok().map(|m| (m.len(), m.modified().ok())).unwrap_or((0, None))
}

/// Seed the memo with an ANSWER a caller already computed. The GUI open
/// worker develops the neutral and CDF-matches the camera rendition anyway;
/// discarding that answer made every later repair site (Ctrl+Z's
/// apply_step, a variant switch, Ctrl+S) pay a second full decode + develop
/// on the UI thread. Answers only — an inability must never be primed (it
/// stays uncached so the next reader retries). FIRST ANSWER WINS
/// (`or_insert`): the memo's contract is that the answer cannot change
/// while the process runs, and the GUI's working edge is a user preference
/// — overwriting on a resolution switch would have made the repaired curve
/// a function of that preference. The caller's edge may differ from the
/// repair's 2048 cap; each side is box-binned to <=1024 INDEPENDENTLY (the
/// neutral by `render::camera_base_look`'s cap, the camera side inside
/// `camera_base_knots`), so answers agree within the estimator's documented
/// tolerance — not byte-identically, which is exactly why one answer is
/// recorded and kept.
pub fn prime_curve_memo(raw: &Path, ident: CurveIdent, knots: Vec<[f32; 2]>) {
    if let Ok(mut m) = fresh_curve_memo().lock() {
        m.entry((raw.to_path_buf(), ident)).or_insert(knots);
    }
}

/// Re-estimate a base curve that an earlier calibration era saved, and say
/// so. Returns the disclosure when the curve was replaced.
///
/// The estimate runs on a capped develop ([`photo_base_knots`]), the result
/// is persisted like any user edit, and `build_tone_lut` composes it under
/// the full-resolution render — so an estimator's defect reaches every
/// deliverable of every photo saved under it: era 1's washed working develop
/// rendered several stops dark once batch 43 fixed the sampler (the stored
/// curve was then laid over a correct develop), and era 2's pixel-histogram
/// match put grain back into a night sky. This is the one place a saved
/// curve is replaced, and it replaces only with an ANSWER.
pub fn repair_pre_era_base_curve(raw: &Path, r: &mut EditRecipe) -> Option<String> {
    repair_pre_era_base_curve_in(raw, r, &crate::diag::photo(raw))
}

/// [`repair_pre_era_base_curve`] on a caller-supplied channel.
///
/// The estimator below discloses three separate inabilities, and under a pooled
/// `batch` they used to reach the process stderr in completion order. A caller
/// that owns a transcript block hands its own sink here instead; the wrapper
/// above keeps every GUI/web/store call site on the process default, byte for
/// byte as it was.
pub fn repair_pre_era_base_curve_in(
    raw: &Path,
    r: &mut EditRecipe,
    d: &crate::diag::Diag,
) -> Option<String> {
    if !base_curve_is_pre_era(r.version, &r.base_curve) {
        return None;
    }
    let ident = curve_ident(raw);
    let key = (raw.to_path_buf(), ident);
    let memo = fresh_curve_memo();
    let cached = memo.lock().ok().and_then(|m| m.get(&key).cloned());
    let fresh = match cached {
        Some(c) => Some(c),
        None => {
            let c = photo_base_knots_checked_in(raw, d);
            // ANSWERS are cached — the empty identity verdict included. An
            // inability (`None`) is not: it means the decode, the preview or
            // the neutral develop did not work THIS time (a locked file, a
            // disconnected share), and caching it would leave the photo
            // unrepaired for the rest of the process even after it became
            // readable. FIRST ANSWER WINS here too: the lock was released
            // across the estimate, and the open worker can prime this very
            // key in that gap (the same-path keep-flight is where the two
            // threads meet) — a bare insert would put a different curve in
            // the memo than the one this call installs, so the repair
            // ADOPTS whichever answer won.
            match (c, memo.lock()) {
                (Some(knots), Ok(mut m)) => Some(m.entry(key).or_insert(knots).clone()),
                (c, _) => c,
            }
        }
    };
    // Tri-state, and the difference is the whole repair: an ANSWER replaces
    // the washed curve — the EMPTY answer too, which says "this photo needs
    // no base look" (treating it as a failure left the washed curve rendering
    // stops-dark forever, and re-paid the full decode + develop on every
    // reader, because inabilities are uncached). An INABILITY leaves the
    // curve AND the era-1 stamp alone, so the next reader retries.
    let knots = fresh?;
    r.base_curve = knots;
    r.version = crate::recipe::CALIB_ERA;
    Some(
        "this photo's camera base look was re-estimated: it was saved by an earlier version, \
         whose estimate of the camera's tone this version replaces"
            .to_string(),
    )
}

/// What [`migrate_recipe_coord_frame`] did, for the caller's disclosure —
/// three separate facts, each said in its own sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoordMigration {
    /// The orientation an era-0 recipe's geometry was turned by (EXIF plus
    /// the photographer's turns); `Normal` when the recipe was already in the
    /// display frame.
    pub orientation: rawler::Orientation,
    /// Sensor pixels the geometry was translated by — the develop window's
    /// move of 2026-09-21 ([`crate::decode::SourceWindow::legacy_shift`]);
    /// `(0, 0)` for a photo whose window never moved.
    pub shift: (i32, i32),
    /// Raster mask files re-written into the corrected frame (turned and/or
    /// translated) under names derived from the operation, originals kept.
    /// Until v1.6.0 a raster was the one thing this migration could only
    /// disclose; it is re-written now, so nothing is left to apologise for.
    pub rasters: usize,
}

impl CoordMigration {
    /// Did the geometry TURN (as opposed to only translate)?
    pub fn turned(&self) -> bool {
        !matches!(self.orientation, rawler::Orientation::Normal | rawler::Orientation::Unknown)
    }
}

/// The photo's SOURCE frame and its EXIF turn — [`crate::decode::source_frame`]
/// with a memo, keyed like the curve memo.
///
/// Both halves, not just the orientation: reading either costs a full
/// `RawSource::new` (rawler slurps the whole file, 60–120 MB for a 61 MP ARW),
/// `source_frame` answers both from ONE header walk, and since R29 C1 the
/// migration needs the SIZE as well as the turn — a brush's radii are in width
/// units and a quarter turn rescales them by the frame aspect
/// ([`crate::render::CoordFrame`]). The strip-card and batch-export paths ask
/// per recipe, not per photo, which is what the memo is for.
type SourceFrame = ((usize, usize), rawler::Orientation);

/// The memo holds the WHOLE [`crate::decode::SourceWindow`] — the frame, the
/// turn and, since v1.6.0, the legacy window shift the era-2 migration needs —
/// so its readers still cost one header walk per photo per process.
fn orient_memo(
) -> &'static std::sync::Mutex<std::collections::HashMap<CurveMemoKey, crate::decode::SourceWindow>> {
    static MEMO: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<CurveMemoKey, crate::decode::SourceWindow>>,
    > = std::sync::OnceLock::new();
    MEMO.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// [`orient_memo`]'s reader, and the ONE door to a photograph's un-rotated
/// rectangle plus its own EXIF turn. Inabilities are NOT cached — a locked
/// file must be retried, the same rule the curve memo follows.
///
/// `pub(crate)` since W14: the XMP import needs the EXIF state to solve the
/// sidecar orientation law (`render::quarter_turns_between`), and it needs the
/// rectangle for the same brush rescale [`photo_frame_aspect`] needs it for.
/// Three consumers, one header walk per photo per process — before this the
/// frame supply had a second private memo of its own, so a photo could be
/// walked twice for one fact.
pub(crate) fn source_frame_memo(path: &Path) -> Option<SourceFrame> {
    source_window_memo(path).map(|w| (w.size, w.exif))
}

/// [`source_frame_memo`] with the third answer the era-2 migration reads
/// ([`crate::decode::SourceWindow::legacy_shift`]): the same memo, the same
/// retry-on-inability rule.
pub(crate) fn source_window_memo(path: &Path) -> Option<crate::decode::SourceWindow> {
    let key = (path.to_path_buf(), curve_ident(path));
    if let Some(hit) = orient_memo().lock().ok().and_then(|m| m.get(&key).copied()) {
        return Some(hit);
    }
    let answer = crate::decode::source_window(path).ok()?;
    Some(match orient_memo().lock() {
        Ok(mut m) => *m.entry(key).or_insert(answer),
        Err(_) => answer,
    })
}

/// Bring a saved recipe's geometry into THIS build's display frame — the
/// load-time half of [`crate::recipe::COORD_ERA`], two eras deep.
///
/// **Era 0 → 1 (v0.30.0): the turn.** Every recipe written up to v0.29.x
/// stored its crop rectangle and mask geometries against the frame the app
/// actually drew, and for a rotated/flipped RAW that was the SENSOR frame:
/// rawler 0.7.2 reports `Orientation::Normal` for everything but DNG/QTK, so
/// a portrait ARW was displayed sideways and the user drew on a sideways
/// canvas. Now that `render::orient_f32` turns the frame for real, those
/// coordinates land on the wrong axis unless they are turned with it.
///
/// **Era 1 → 2 (v1.6.0): the translation.** On 2026-09-21 the develop window
/// of a body that declares a crop but no active area moved from the sensor's
/// corner onto the declared origin (`decode::align_default_crop`; the
/// ILCE-7RM4A files: `(32, 20)`). The window kept its size and every stored
/// coordinate is normalised to the frame, so a recipe saved by any earlier
/// release keeps its numbers while the picture under them moved by 0.34 % of
/// the width and 0.32 % of the height. [`crate::decode::SourceWindow::
/// legacy_shift`] says how far, per file; the vector is turned into the
/// display frame by `render::orient_vector` and every coordinate goes through
/// `render::shift_recipe_coords`. Raster masks are FILES and are re-written
/// as translated (and, for an era-0 recipe, turned) files — the gap the first
/// era could only disclose is closed with the same stroke, see
/// [`migrate_raster_file`].
///
/// Tri-state, the [`repair_pre_era_base_curve`] discipline:
///   * already era-current, or a photo whose frame neither turns nor moves →
///     stamp, no note;
///   * turned and/or translated → stamp AND say so;
///   * the frame could NOT be read (unreadable/locked RAW) → `Ok(None)`,
///     nothing stamped, nothing moved, so the next reader retries; a raster
///     that cannot be read or re-written → `Err`, the same nothing-moved
///     state, and the caller says so. Stamping on an inability would declare
///     the coordinates migrated when they are not, and no later reader could
///     tell.
pub fn migrate_recipe_coord_frame(
    raw: &Path,
    r: &mut EditRecipe,
) -> std::io::Result<Option<CoordMigration>> {
    if r.coord_era >= crate::recipe::COORD_ERA {
        return Ok(None);
    }
    // A baked image is not a RAW: `decode::load_image` has applied its EXIF
    // orientation since long before this era, and its window never moved
    // (`legacy_shift` is zero by construction), so its saved coordinates are
    // already display-frame. Stamp and stop — asking rawler would only fail.
    if !crate::decode::is_raw(raw) {
        r.coord_era = crate::recipe::COORD_ERA;
        return Ok(None);
    }
    let Some(window) = source_window_memo(raw) else {
        return Ok(None);
    };
    migrate_recipe_geometry(raw, r, window)
}

/// The frame-independent half of [`migrate_recipe_coord_frame`]: what to do
/// to `r` once the photo's [`crate::decode::SourceWindow`] is known. Split
/// off so the whole path — geometry, rasters, the stamp, the second pass that
/// finds nothing to do, the refusal — is exercised without a decodable RAW.
///
/// **All-or-nothing, in memory AND on disk**, the [`rotate_recipe`] rule:
/// every raster is re-written BEFORE the recipe is touched, and a failure
/// returns with `r` exactly as it was, era stamp included. The files written
/// before the failure are NOT deleted, unlike the rotate's fresh claims: their
/// names are derived from the operation, so the next attempt finds them and
/// goes straight to the one that failed — nothing accumulates.
pub(crate) fn migrate_recipe_geometry(
    src: &Path,
    r: &mut EditRecipe,
    window: crate::decode::SourceWindow,
) -> std::io::Result<Option<CoordMigration>> {
    // The era gate once more, cheaply: the funnel above checks it before it
    // pays for the window, and a caller that has the window in hand (the
    // tests, a future second pass) must find the same wall.
    if r.coord_era >= crate::recipe::COORD_ERA {
        return Ok(None);
    }
    let (sw, sh) = window.size;
    // The composed orientation, not the EXIF one (R27): era 0 means "these
    // numbers are in the SENSOR frame", and the frame they must reach is the
    // one this build DISPLAYS — EXIF plus the photographer's own turns. Today
    // the two are always equal here (`quarter_turns` did not exist before
    // v0.33, and no era-0 recipe can carry one), so this is correctness by
    // construction rather than a behaviour change; writing `raw_orientation`
    // alone would be a latent bug the day a v0.33 recipe is hand-edited to
    // era 0. The era-2 translation, on the other hand, is applied in the
    // DISPLAY frame of an era-1 recipe, which IS this composed state — so the
    // same value serves both halves.
    let orientation = crate::render::compose_orientation(window.exif, r.quarter_turns);
    let turn = (r.coord_era == 0
        && !matches!(orientation, rawler::Orientation::Normal | rawler::Orientation::Unknown))
    .then_some(orientation);
    // The translation: `legacy_shift` is where this build's window sits
    // RELATIVE to the old one, in sensor pixels, so the picture — and every
    // coordinate drawn on it — moves the other way, by that many pixels over
    // the frame's own size, and then into the display frame by the same
    // linear map the pixels take.
    let (dx, dy) = window.legacy_shift;
    let shift = if (dx, dy) == (0, 0) || sw == 0 || sh == 0 {
        (0.0, 0.0)
    } else {
        crate::render::orient_vector(orientation, -(dx as f32) / sw as f32, -(dy as f32) / sh as f32)
    };
    if turn.is_none() && shift == (0.0, 0.0) {
        // The stamp lands once the frame is KNOWN: an unrotated photo whose
        // window never moved is already in this era's frame, and leaving it
        // behind would pay the metadata read again on every future load.
        r.coord_era = crate::recipe::COORD_ERA;
        return Ok(None);
    }

    // --- Phase 1: every raster into its re-written file. Nothing in `r`
    // moves until all of them are on disk.
    //
    // WHICH rasters differs by half. A turn (era 0) walks
    // `turnable_raster_paths_mut`: `orient_recipe_coords` DROPS any other AI
    // mask's cached alpha so the next develop re-segments at the turned
    // point, and re-writing a file phase 2 then forgets is the orphan R28
    // Batch-3 3b closed. A translation alone walks `bitmap_paths_mut`, the
    // caches included: a translated alpha IS the alpha of the translated
    // picture (the same pixels, moved), and keeping it is what leaves the mask
    // working on a machine with no segmentation sidecar to re-derive it.
    let mut rewritten: Vec<(String, String)> = Vec::new();
    {
        let mut probe = r.clone();
        // Both layers' masks of a two-layer develop, as `orient_recipe_coords`
        // and `shift_recipe_coords` move both in phase 2.
        for m in probe.all_masks_mut() {
            let paths = if turn.is_some() { m.turnable_raster_paths_mut() } else { m.bitmap_paths_mut() };
            for path in paths {
                if rewritten.iter().any(|(from, _)| from == path.as_str()) {
                    continue; // one file, several masks — re-write it once
                }
                let to = migrate_raster_file(path.as_str(), src, turn, orientation, shift, (dx, dy))?;
                rewritten.push((path.clone(), to));
            }
        }
    }

    // --- Phase 2: commit. Geometry, then the raster references, then the
    // stamp.
    let mut moved = false;
    if let Some(o) = turn {
        // Era-0 numbers are SENSOR-frame by definition, so the frame the
        // brush rewrite must rescale out of is the source rectangle
        // `source_window` reported — not the display one (R29 C1,
        // `render::CoordFrame`).
        let frame = crate::render::CoordFrame::new(sw as f64, sh as f64);
        moved |= crate::render::orient_recipe_coords(r, o, frame);
    }
    if shift != (0.0, 0.0) {
        moved |= crate::render::shift_recipe_coords(r, shift.0, shift.1);
    }
    for m in r.all_masks_mut() {
        // A superset of both walks phase 1 staged from, so every re-written
        // file is re-pointed and nothing is pointed at a file never made.
        for path in m.bitmap_paths_mut() {
            if let Some((_, to)) = rewritten.iter().find(|(from, _)| from == path.as_str()) {
                *path = to.clone();
            }
        }
    }
    r.coord_era = crate::recipe::COORD_ERA;
    // Nothing to say when nothing moved — a recipe whose only content is
    // global sliders.
    let said = moved && (crate::render::recipe_has_frame_coords(r) || !rewritten.is_empty());
    Ok(said.then_some(CoordMigration {
        orientation: turn.unwrap_or(rawler::Orientation::Normal),
        shift: if shift == (0.0, 0.0) { (0, 0) } else { (dx, dy) },
        rasters: rewritten.len(),
    }))
}

/// The EXIF tag value of an orientation (1..=8; `Unknown` reads as `Normal`),
/// for the raster file names [`migrate_raster_file`] derives.
fn orientation_code(o: rawler::Orientation) -> u8 {
    use rawler::Orientation as O;
    match o {
        O::Normal | O::Unknown => 1,
        O::HorizontalFlip => 2,
        O::Rotate180 => 3,
        O::VerticalFlip => 4,
        O::Transpose => 5,
        O::Rotate90 => 6,
        O::Transverse => 7,
        O::Rotate270 => 8,
    }
}

/// One raster mask brought into the current frame: turned by `turn` when an
/// era-0 recipe sits on a rotated RAW, then translated by `shift` (display
/// frame, normalised — the raster's own pixel count turns it into pixels, so
/// a full-resolution zone alpha moves by exactly the declared origin and a
/// downscaled brush base by the same fraction of ITS width). Returns the
/// path to store in the recipe, spelled like the one it replaces: a bare name
/// stays bare (the store's own convention, and what `serve` hands back
/// byte-for-byte), an absolute path stays absolute.
///
/// **The name is derived from the operation, never claimed fresh**:
/// `<stem>-e2-o<orientation code>[t]-<dx>x<dy>.png` in the photo's develop
/// dir. Every recipe that points at the same raster — the live one, each
/// variant card, each version snapshot — lands on ONE file, and a pass that
/// nothing re-saves (the CLI's every render, the web UI's every `api_recipe`
/// read, an export) finds the file and stops instead of growing a fresh orphan
/// per pass, which a `claim_raster` name would have done. The rewrite goes
/// through a `.part` file and a rename, so a file that exists is complete. The
/// original stays put: version snapshots froze their own copies and a saved
/// recipe elsewhere may still point at it.
///
/// Off-frame samples clamp to the raster's edge: the strip the new window
/// exposes past the old one held no mask, and continuing the edge value is
/// what a gradient that reached the frame's border means there. An integer
/// pixel move is an exact copy; a fractional one (a downscaled raster) is
/// bilinear.
fn migrate_raster_file(
    from: &str,
    src: &Path,
    turn: Option<rawler::Orientation>,
    orientation: rawler::Orientation,
    shift: (f32, f32),
    shift_px: (i32, i32),
) -> std::io::Result<String> {
    let given = Path::new(from);
    let bare = given.is_relative() && given.parent().is_none_or(|p| p.as_os_str().is_empty());
    let from_path = if bare { crate::store::develop_dir(src).join(given) } else { given.to_path_buf() };
    let stem = from_path.file_stem().and_then(|s| s.to_str()).unwrap_or("mask");
    let kind = format!(
        "{stem}-e2-o{}{}-{}x{}",
        orientation_code(orientation),
        if turn.is_some() { "t" } else { "" },
        shift_px.0,
        shift_px.1
    );
    let target = crate::store::raster_target(src, &kind);
    let stored = if bare {
        target.file_name().and_then(|n| n.to_str()).unwrap_or(&kind).to_string()
    } else {
        target.to_string_lossy().into_owned()
    };
    if std::fs::metadata(&target).is_ok_and(|m| m.len() > 0) {
        return Ok(stored);
    }
    // Through THE raster entry: the frame its marker names rides to the
    // rewritten file (`render::stamp_mask_frame` below).
    let raster = crate::render::open_mask_raster(&from_path).map_err(|e| {
        std::io::Error::other(format!("re-write the mask raster {}: {e:#}", from_path.display()))
    })?;
    let (img, frame) = (raster.image, raster.frame);
    let img = match turn {
        Some(o) => crate::render::oriented(img, o),
        None => img,
    };
    let luma = img.to_luma8();
    // A move that is a whole number of pixels to within a thousandth is one —
    // the fraction is f32 rounding of `shift`, and snapping it is what makes
    // the full-resolution case an exact copy rather than a 0.999 blend.
    let snap = |v: f32| if (v - v.round()).abs() < 1e-3 { v.round() } else { v };
    let moved = crate::render::shift_luma_raster(
        &luma,
        snap(shift.0 * luma.width() as f32),
        snap(shift.1 * luma.height() as f32),
    );
    if let Some(par) = target.parent() {
        std::fs::create_dir_all(par)?;
    }
    let part = target.with_extension(format!(
        "part-{}-{}",
        std::process::id(),
        crate::store::next_tmp_seq()
    ));
    if let Err(e) = moved.save_with_format(&part, image::ImageFormat::Png) {
        let _ = std::fs::remove_file(&part);
        return Err(std::io::Error::other(format!("write {}: {e}", part.display())));
    }
    if let Err(e) = crate::render::stamp_mask_frame(&part, frame.as_ref()) {
        let _ = std::fs::remove_file(&part);
        return Err(std::io::Error::other(format!("mark {}: {e:#}", part.display())));
    }
    std::fs::rename(&part, &target)?;
    Ok(stored)
}

/// Everything a saved recipe must be brought through before it becomes a live
/// one — the ONE call every load and every re-save shares, so a new migration
/// cannot be wired into some surfaces and forgotten on others (the defect
/// class `render_source_checked`'s comment describes: two surfaces of the same
/// build disagreeing about the same file).
#[derive(Debug, Clone, Default)]
pub struct LoadMigration {
    /// The washed pre-era base curve was re-estimated; the engine's sentence.
    pub relook: Option<String>,
    /// The geometry was turned and/or translated into this build's frame.
    pub reframe: Option<CoordMigration>,
    /// The reframe could NOT be done (a raster mask unreadable or
    /// unwritable): nothing moved, nothing was stamped, and this is the
    /// reason — said, because the photo then renders with its saved geometry
    /// off the picture until the cause is fixed.
    pub reframe_error: Option<String>,
    /// A mask's Temp or Tint was carried from the scale of v1.18.3 and
    /// earlier onto this build's (`EditRecipe::convert_legacy_mask_wb`,
    /// 2026-11-19). The NUMBERS changed and the picture did not, so this is a
    /// change ([`any`](Self::any)) with nothing to disclose
    /// ([`note`](Self::note) is about what renders differently).
    pub rescaled: bool,
}

impl LoadMigration {
    /// Did anything change? (Drives ● / thumb invalidation at the call sites
    /// that only need "is this recipe different now".) A failed reframe
    /// changed nothing.
    pub fn any(&self) -> bool {
        self.relook.is_some() || self.reframe.is_some() || self.rescaled
    }

    /// The chained ENGINE sentence for the CLI / HTTP surfaces. The GUI has
    /// its own localized set — these facts are disclosed separately
    /// everywhere, because they are unrelated corrections.
    pub fn note(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        if let Some(n) = &self.relook {
            parts.push(n.clone());
        }
        if let Some(c) = &self.reframe {
            parts.push(coord_migration_note(*c));
        }
        if let Some(e) = &self.reframe_error {
            parts.push(coord_migration_failure_note(e));
        }
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// The engine (English, CLI/HTTP) sentences for a coordinate-frame migration
/// — one per fact, joined: a translation and a raster rewrite are each their
/// own sentence rather than a clause buried in the turn's.
pub fn coord_migration_note(c: CoordMigration) -> String {
    let mut parts: Vec<String> = Vec::new();
    if c.turned() {
        parts.push(concat!(
            "this photo's saved crop and masks were moved to match the RAW's EXIF orientation: ",
            "earlier versions displayed rotated RAWs sideways, so their coordinates were stored ",
            "against the sideways frame"
        )
        .to_string());
    }
    if c.shift != (0, 0) {
        parts.push(format!(
            concat!(
                "this photo's saved crop, masks and retouches were moved by ({}, {}) px: earlier ",
                "versions developed this camera's RAWs from the sensor's corner instead of the crop ",
                "the camera declares, so everything drawn on them sat that far off the picture"
            ),
            c.shift.0, c.shift.1
        ));
    }
    if c.rasters > 0 {
        parts.push(format!(
            "{} raster mask file(s) were re-written into the corrected frame; the originals are kept",
            c.rasters
        ));
    }
    parts.join("; ")
}

/// The engine sentence for a coordinate-frame migration that could NOT run.
pub fn coord_migration_failure_note(err: &str) -> String {
    format!(
        concat!(
            "this photo's saved geometry could NOT be brought into the corrected frame ({}): ",
            "it is left as saved and will be tried again on the next open"
        ),
        err
    )
}

/// What a [`rotate_recipe`] call actually did, for the caller's disclosure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RotateOutcome {
    /// The recipe's `quarter_turns` AFTER the turn (0..=3).
    pub quarter_turns: u8,
    /// How many raster masks were re-written, turned, under fresh names — and
    /// then actually RE-ATTACHED to the recipe.
    ///
    /// `Bitmap` masks only. An `AiMask`'s cached alpha used to be counted here
    /// (it rides the storage walk, `recipe::LocalAdjustment::bitmap_paths_mut`)
    /// although phase 2 discards it, so the number promised turned masks the
    /// recipe no longer carried — R28 Batch-3 3b removed it from the walk
    /// rather than from the count, which is the same fix seen from the other
    /// side (adjudication F8-B).
    pub rasters_turned: usize,
}

/// Turn a photo's saved develop by `delta` CLOCKWISE quarter turns: the
/// photographer's rotate action, in one place for every surface.
///
/// Three things move together, and they have to move together or the photo
/// comes back with its masks somewhere else:
///
///  1. **The stored geometry**, through [`crate::render::orient_recipe_coords`]
///     — crop rectangle, every mask geometry, the Range-Mask sample point, the
///     straighten sign, and since R29 C1 every brush DAB (coordinates turned,
///     radii rescaled by the frame aspect; see phase 0 below for where that
///     aspect comes from). That function is the era-0 → era-1 migration's own
///     engine, proven exact for tilted radials by
///     `rotated_radial_mask_covers_the_rotated_pixels`.
///  2. **The raster masks** — really turned: these are our own PNGs and
///     `image`'s `rotate90` is lossless. (The `coord_era` migration could only
///     disclose them until v1.6.0; it re-writes them the same way now, under
///     operation-derived names — [`migrate_raster_file`] says why the two
///     naming rules differ.) Turned copies land under FRESHLY CLAIMED names
///     (`store::claim_raster`) and the old files stay put — version snapshots
///     freeze their own copies and a saved recipe elsewhere may still point at
///     them, so rewriting in place would silently change what an old version
///     renders (the same rule the zoned reverse-fit follows).
///     **`Bitmap` rasters and the zoned fit's own zone alphas**
///     (`LocalAdjustment::turnable_raster_paths_mut`): any OTHER `AiMask`'s
///     alpha is a CACHE this turn invalidates, and item 1 clears it so the next
///     develop re-segments at the turned reference point. A zone's alpha is not
///     a cache — the fit rendered it and solved its dials against it — so it is
///     turned here and item 1 keeps it (`recipe::MaskRole::is_zone`).
///  3. **`quarter_turns` itself**, which is what makes the render, the export
///     and the next load agree with the geometry above.
///
/// **The turn passed to `orient_recipe_coords` is the DELTA, never the composed
/// value.** The stored coordinates are already in the CURRENT display frame;
/// re-applying the accumulated turn would move them a second time. (This is
/// the one hazard the ROADMAP skeleton called out by name.)
///
/// **All-or-nothing, in memory AND on disk.** Every raster is turned into its
/// new file BEFORE the recipe is touched; if one cannot be read or written,
/// nothing changes and the caller gets the error. A half-turned develop —
/// parametric masks moved, a painted mask left behind — is the exact
/// silent-corruption shape `backup_saved_develop` refuses for the same reason.
/// The DISK half is R28 Batch-3 3b (adjudication F8-A): a failure now also
/// deletes the turned copies already written and the claim of the raster that
/// failed, because "nothing was changed" was a sentence the GUI printed
/// (`gui/actions.rs`) over a develop dir that had grown a fresh orphan PNG per
/// attempt.
///
/// `delta` folds `% 4`; `0` is a no-op that still reports the current state.
pub fn rotate_recipe(
    r: &mut EditRecipe,
    src: &Path,
    delta: u8,
) -> std::io::Result<RotateOutcome> {
    let delta = delta % 4;
    if delta == 0 {
        return Ok(RotateOutcome { quarter_turns: r.quarter_turns % 4, rasters_turned: 0 });
    }
    let o = crate::render::quarter_turn_orientation(delta);

    // --- Phase 0: the frame shape, and ONLY when a brush needs it (R29 C1).
    //
    // A brush's radii are in WIDTH units while its dabs are circles in PIXELS,
    // so turning one needs the aspect of the frame the strokes are currently in
    // — the CURRENT display frame, i.e. the source rectangle carried through
    // the EXIF turn AND the quarter turns already applied, which is exactly
    // `frame_size_turned(src, r.quarter_turns)` before the count below moves.
    //
    // Lazily, because the read is a metadata walk of the photo (a `RawSource`
    // slurp for a RAW) and every other geometry this function turns is
    // aspect-free: a develop with no brush must not start paying for one. It
    // runs BEFORE phase 1 so a failure still leaves nothing behind on disk, and
    // it is an ERROR rather than a silent skip because a brush turned without
    // its rescale is a mask drawn in the wrong shape, which is the outcome this
    // batch exists to end.
    let frame = if crate::render::recipe_has_brush_strokes(r) {
        let (w, h) = crate::decode::frame_size_turned(src, r.quarter_turns).map_err(|e| {
            std::io::Error::other(format!(
                "read the frame of {} to turn its brush strokes: {e:#}",
                src.display()
            ))
        })?;
        crate::render::CoordFrame::new(w as f64, h as f64)
    } else {
        None
    };

    // --- Phase 1: turn every raster into a fresh file. Nothing in `r` moves
    // until all of them are on disk.
    //
    // `turnable_raster_paths_mut`, NOT `bitmap_paths_mut`: the storage walk
    // includes an AI mask's cached alpha and this one does not (R28 Batch-3 3b,
    // adjudication F8-B). See that method for why the two sets differ — in
    // short, phase 2 below DROPS the AI cache by design, so turning it produced
    // an orphan file and a `rasters_turned` count that over-promised. The zone
    // masks are the one AI alpha phase 2 KEEPS, so they are in this walk.
    //
    // Both layers' masks of a two-layer develop: the turn is a card fact, and
    // `orient_recipe_coords` below turns both layers' geometry.
    let mut rewritten: Vec<(String, String)> = Vec::new();
    let staged = {
        let mut probe = r.clone();
        (|| -> std::io::Result<()> {
            for m in probe.all_masks_mut() {
                for path in m.turnable_raster_paths_mut() {
                    if rewritten.iter().any(|(from, _)| from == path.as_str()) {
                        continue; // one file, several masks — turn it once
                    }
                    let turned = turn_raster_file(Path::new(path.as_str()), src, o)?;
                    rewritten.push((path.clone(), turned));
                }
            }
            Ok(())
        })()
    };
    if let Err(e) = staged {
        // ALL-OR-NOTHING ON DISK TOO (R28 Batch-3 3b, adjudication F8-A). The
        // in-memory half was already true — `r` has not been touched yet — but
        // the rasters turned BEFORE the failure were finished files in the
        // photo's develop dir that nothing would ever reference again, and the
        // GUI told the photographer "nothing was changed" (`gui/actions.rs`)
        // while they accumulated one per attempt. `turn_raster_file` releases
        // the claim of the raster that failed; these are the ones that
        // succeeded. Best-effort per file, like every other cleanup in the
        // store (`store::detach_rasters`, `gui/masks.rs`): a delete that cannot
        // happen must not replace the real error with a filesystem one.
        for (_, made) in rewritten.iter() {
            let _ = std::fs::remove_file(made);
        }
        return Err(e);
    }

    // --- Phase 2: commit. Geometry, then the raster references, then the
    // turn count.
    crate::render::orient_recipe_coords(r, o, frame);
    for m in r.all_masks_mut() {
        // The SAME walk phase 1 staged from, so a path can never be re-pointed
        // at a file that phase never made.
        for path in m.turnable_raster_paths_mut() {
            if let Some((_, to)) = rewritten.iter().find(|(from, _)| from == path.as_str()) {
                *path = to.clone();
            }
        }
    }
    for a in r.modules.iter_mut() {
        a.turn(o);
    }
    r.quarter_turns = (r.quarter_turns + delta) % 4;
    Ok(RotateOutcome { quarter_turns: r.quarter_turns, rasters_turned: rewritten.len() })
}

/// One raster mask, turned by `o` into a freshly claimed file inside `src`'s
/// develop dir. Returns the new ABSOLUTE path (the frame every live recipe
/// holds; `store::relativize_mask_paths` bares it again at write time).
///
/// The claim prefix is the old file's stem with any `-<n>` claim suffix
/// stripped, so turning `mask-sky-2.png` produces `mask-sky-3.png` rather than
/// `mask-sky-2-2.png` — the same numbering `store::claim_raster` hands out
/// everywhere else.
fn turn_raster_file(
    from: &Path,
    src: &Path,
    o: rawler::Orientation,
) -> std::io::Result<String> {
    // Through THE raster entry: a quarter turn keeps a lens-corrected raster
    // in its frame (the lens map is radial about the centre, its radius the
    // half-diagonal), so the marker rides to the turned file.
    let raster = crate::render::open_mask_raster(from).map_err(|e| {
        std::io::Error::other(format!("turn the mask raster {}: {e:#}", from.display()))
    })?;
    let turned = crate::render::oriented(raster.image, o);
    let stem = from.file_stem().and_then(|s| s.to_str()).unwrap_or("mask");
    let prefix = stem.rsplit_once('-').filter(|(_, n)| n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty()).map_or(stem, |(head, _)| head);
    let target = crate::store::claim_raster(src, prefix)?;
    if let Err(e) = turned.to_luma8().save(&target) {
        // RELEASE THE CLAIM WE COULD NOT FILL — `claim_raster` reserves the
        // name by creating a 0-byte file, so a failed write leaves a file that
        // looks like a mask, decodes as nothing, and burns the name for every
        // later claim. Same rule at the repo's two other claim sites
        // (`store::detach_rasters`, `gui/masks.rs`'s failed segment run), and
        // it is what lets `rotate_recipe`'s caller be told nothing changed.
        let _ = std::fs::remove_file(&target);
        return Err(std::io::Error::other(format!("write {}: {e}", target.display())));
    }
    if let Err(e) = crate::render::stamp_mask_frame(&target, raster.frame.as_ref()) {
        let _ = std::fs::remove_file(&target);
        return Err(std::io::Error::other(format!("mark {}: {e:#}", target.display())));
    }
    Ok(target.to_string_lossy().into_owned())
}

/// THE door every reader of a recipe an older build may have saved goes
/// through for its masks (2026-12-19): the mask white-balance scale and the
/// radial angle's convention, both carried over once
/// ([`EditRecipe::convert_legacy_radials`], `recipe::MASK_RADIAL_ERA`).
/// `true` when a number moved — the picture never does.
///
/// The radials need the SHAPE of the frame the recipe's coordinates are
/// measured against, which only the photo knows: its display frame (the EXIF
/// turn and the photographer's quarter turns folded in), or for a RAW whose
/// recipe still predates the turn (`coord_era` 0) the un-turned sensor frame
/// those coordinates were drawn on — the turn that follows is exact in
/// either convention (`render::orient_recipe_coords`). Only a recipe that
/// holds a turned radial asks; any other is stamped without reading the
/// photo, because an unrotated radial is the same ellipse in both. A photo
/// whose frame cannot be read leaves the radials and the stamp as they were,
/// so the next reader tries again — the coordinate migration's rule.
pub fn convert_legacy_masks(raw: &Path, r: &mut EditRecipe) -> bool {
    let moved = r.convert_legacy_mask_wb();
    if r.mask_wb_era >= crate::recipe::MASK_RADIAL_ERA {
        return moved;
    }
    if !r.has_turned_radial() {
        r.mask_wb_era = crate::recipe::MASK_RADIAL_ERA;
        return moved;
    }
    let Some(((w, h), exif)) = source_frame_memo(raw) else {
        return moved;
    };
    let turn = if r.coord_era == 0 && crate::decode::is_raw(raw) {
        rawler::Orientation::Normal
    } else {
        crate::render::compose_orientation(exif, r.quarter_turns)
    };
    let (w, h) = if crate::decode::orientation_transposes(turn) { (h, w) } else { (w, h) };
    if w == 0 || h == 0 {
        return moved;
    }
    r.convert_legacy_radials((w as f64 / h as f64) as f32) | moved
}

/// [`repair_pre_era_base_curve`] + [`migrate_recipe_coord_frame`], in that
/// order — the load-time migration funnel. Order is not arbitrary: the repair
/// reads the photo's PIXELS (decode + neutral develop) while the reframe reads
/// only its metadata, and the repair's early-out is the cheaper of the two.
///
/// The mask conventions go first ([`convert_legacy_masks`]): the white-balance
/// scale reads nothing but the recipe, and the radials read only the frame's
/// shape, in whichever frame the coordinates still are.
pub fn migrate_loaded_recipe(raw: &Path, r: &mut EditRecipe) -> LoadMigration {
    let rescaled = convert_legacy_masks(raw, r);
    let relook = repair_pre_era_base_curve(raw, r);
    let (reframe, reframe_error) = match migrate_recipe_coord_frame(raw, r) {
        Ok(c) => (c, None),
        Err(e) => (None, Some(e.to_string())),
    };
    LoadMigration { relook, reframe, reframe_error, rescaled }
}

/// The photo's saved recipe (central store first, then legacy), parsed once —
/// the calibration-stamping snapshot both fields must come from.
///
/// The pre-era repair happens HERE, in the one funnel every library consumer
/// shares, so no surface can render a washed-frame curve by forgetting to ask.
pub(crate) fn saved_recipe_snapshot(raw: &Path, d: &crate::diag::Diag) -> Option<EditRecipe> {
    // A crashed publish's survivor is a save like any other — republish it
    // BEFORE reading, or this snapshot returns None inside the retire window
    // and the caller stamps fresh calibration over the survivor's (the same
    // touch-time rule migrate_legacy follows; a failed recovery is re-decided
    // by the backup gate downstream).
    let _ = crate::store::recover_orphan_baks(raw);
    // The store alone decides which develop's calibration carries forward:
    // an .xmp beside the photo is an external source, never a superseding
    // generation of this app's develop (it is imported only when the user
    // asks, and that import stamps its own calibration).
    for p in [crate::store::recipe_target(raw), crate::store::legacy_recipe(raw)] {
        if let Ok(text) = crate::store::read_text_capped(&p, crate::store::MAX_STORE_JSON)
            && let Ok(mut r) = serde_json::from_str::<EditRecipe>(&text)
        {
            // …and the mask white-balance scale (2026-11-19), in the same
            // funnel: today's callers read only the calibration halves off
            // this snapshot, but it is the WHOLE recipe that is handed over,
            // so its masks' Temp and Tint leave here on this build's scale
            // like every other read of the file.
            convert_legacy_masks(raw, &mut r);
            if let Some(note) = repair_pre_era_base_curve_in(raw, &mut r, d) {
                d.warn(note);
            }
            return Some(r);
        }
    }
    None
}

/// The per-photo calibration a programmatic writer stamps — every field from
/// ONE saved-recipe snapshot. The era stamp is a FIELD of it: it describes
/// the curve's provenance, so a writer that stamps the curve without its
/// version launders a saved era-1 curve under its own era-2 recipe (the
/// defect the paste path shipped, then fixed). The two split accessors this
/// replaces (`photo_base_curve`, `photo_lens_profile`) had no remaining
/// callers and re-created both hazards for the next one.
pub struct PhotoCalibration {
    pub version: u32,
    pub base_curve: Vec<[f32; 2]>,
    pub lens_profile: crate::recipe::LensProfile,
    pub as_shot_k: Option<f32>,
    pub as_shot_tint: Option<f32>,
    /// v1.17.0 — the camera profile and creative Look a saved develop names
    /// (a sidecar's own on an import; none on a fresh open). Colour data: it
    /// decides the base develop ([`crate::render::BasePart`]) every surface
    /// shows, fits and bakes from, and never the tone.
    pub camera_profile: String,
    pub look: Option<crate::recipe::CreativeLook>,
}

impl PhotoCalibration {
    /// Every calibration half of a saved recipe, read whole.
    fn of_saved(r: EditRecipe) -> Self {
        Self {
            version: r.version,
            base_curve: r.base_curve,
            lens_profile: r.lens_profile,
            as_shot_k: r.as_shot_k,
            as_shot_tint: r.as_shot_tint,
            camera_profile: r.camera_profile,
            look: r.look,
        }
    }
}

/// What a fresh develop of a photograph starts from: the camera-matched base
/// curve estimated from the embedded preview (empty for a baked image).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CanvasStart {
    pub base_curve: Vec<[f32; 2]>,
}

impl CanvasStart {
    /// Write this start onto `r`.
    pub fn stamp(self, r: &mut EditRecipe) {
        r.base_curve = self.base_curve;
    }
}

/// The base part (v1.17.0, [`crate::render::BasePart`]) of the develop this
/// photograph starts from: its saved develop's, or a fresh start's — the part
/// a surface without a recipe in hand (a CLI retouch, a web pane that has
/// not been sent one) bakes or shows under. A fresh start names no camera
/// profile, so it is the neutral part; that answer needs no estimate.
pub fn photo_base_part(raw: &Path) -> crate::render::BasePart {
    match saved_recipe_snapshot(raw, &crate::diag::photo(raw)) {
        Some(r) => crate::render::BasePart::of(&r),
        None => crate::render::BasePart::default(),
    }
}

/// The plug-ins this photograph's saved develop carries, on or off: what a
/// fit without a card in hand (the CLI's `match`) starts from.
pub fn photo_plug_ins(raw: &Path) -> Vec<crate::custom::applied::Applied> {
    let mut list = saved_recipe_snapshot(raw, &crate::diag::photo(raw)).map_or_else(Vec::new, |r| r.modules);
    crate::custom::applied::clamp(&mut list);
    list
}

/// [`CanvasStart`] for `raw`, its one disclosure on `d`.
pub fn fresh_canvas_start(raw: &Path, d: &crate::diag::Diag) -> CanvasStart {
    fresh_canvas_start_with(raw, d, || photo_base_knots_in(raw, d))
}

/// THE one decision of a fresh start, shared by every fresh-open surface —
/// [`fresh_canvas_start`], the GUI's open worker and the web's fresh payload.
/// `estimate` is the camera-matched base-curve estimate: the two interactive
/// surfaces hand in their own, made on the neutral develop they already
/// hold, so a fresh open still pays one demosaic. `_d` keeps the surfaces'
/// one call shape.
pub fn fresh_canvas_start_with(
    raw: &Path,
    _d: &crate::diag::Diag,
    estimate: impl FnOnce() -> Vec<[f32; 2]>,
) -> CanvasStart {
    if !decode::is_raw(raw) {
        return CanvasStart::default();
    }
    CanvasStart { base_curve: estimate() }
}

/// The start of a develop IMPORTED from a Lightroom document (a sidecar, the
/// saved projection, a RAW's embedded packet): the photo's camera base curve,
/// as a fresh develop's. A camera profile or Look the document names stays
/// on the recipe as colour data (`render::BasePart`); it never changes how a
/// control behaves.
///
/// A fresh start with nothing in it (a baked image, an estimate that found no
/// base look) leaves a curve the document itself brought where it is.
pub fn stamp_import_start(raw: &Path, r: &mut EditRecipe, d: &crate::diag::Diag) {
    fresh_canvas_start(raw, d).stamp_import(r);
}

impl CanvasStart {
    /// Nothing to start from: no curve.
    pub fn is_empty(&self) -> bool {
        self.base_curve.is_empty()
    }

    /// [`stamp_import_start`] with a start the caller already holds (a pack
    /// of imports of one capture estimates it once).
    pub fn stamp_import(&self, r: &mut EditRecipe) {
        if !self.is_empty() {
            self.clone().stamp(r);
        }
    }
}

/// ALL calibration halves from ONE saved-recipe snapshot: independent reads
/// could pair an OLD curve with a NEW profile when a concurrent publish lands
/// between them. (`produce_recipe` is the one stamper that reads the snapshot
/// TWICE — the as-shot anchor early, because its prompt must quote the anchor
/// the deliverable will carry, and the curve, era and profile late, so that
/// stamp stays fresh across minutes of network calls; each half is still
/// read whole from one snapshot.) The fresh arm is era-stamped by
/// construction — those estimates come from THIS build's sampler.
pub fn photo_calibration(raw: &Path) -> PhotoCalibration {
    match saved_recipe_snapshot(raw, &crate::diag::photo(raw)) {
        Some(r) => PhotoCalibration::of_saved(r),
        None => fresh_photo_calibration(raw),
    }
}

/// [`photo_calibration`]'s fresh arm on its own — era-stamped by
/// construction (these estimates come from THIS build's sampler).
pub(crate) fn fresh_photo_calibration(raw: &Path) -> PhotoCalibration {
    let (as_shot_k, as_shot_tint) = fresh_as_shot_wb(raw);
    let start = fresh_canvas_start(raw, &crate::diag::photo(raw));
    PhotoCalibration {
        version: crate::recipe::CALIB_ERA,
        base_curve: start.base_curve,
        lens_profile: fresh_lens_profile(raw),
        as_shot_k,
        as_shot_tint,
        camera_profile: String::new(),
        look: None,
    }
}

/// True when a calibration carries NOTHING the render would act on — no
/// base curve, no camera profile, no active lens component (the recipe's own
/// activity predicates — re-implementing them here is the drift the codebase
/// already fixed once), no as-shot WB anchor.
pub fn calibration_is_neutral(cal: &PhotoCalibration) -> bool {
    cal.base_curve.is_empty()
        && cal.camera_profile.is_empty()
        && cal.look.as_ref().is_none_or(|l| l.base_profile.is_empty())
        && !cal.lens_profile.vignette_active()
        && !cal.lens_profile.geometry_active()
        && cal.as_shot_k.is_none()
}

/// The calibration authority for REVERSE-FIT surfaces (CLI `match` + GUI
/// 反推): saved-first like [`photo_calibration`], but an all-NEUTRAL saved
/// calibration falls through to the fresh estimate. A neutral saved
/// calibration is either a pre-base-curve legacy save or a previous
/// UNSTAMPED fit (the R15 poison: an old fit recipe with an empty curve
/// became the saved-first authority, so every later fit inherited the
/// empty base and the seed never engaged). Falling through is safe for a
/// fit specifically — the solve compensates ON TOP of whatever base it is
/// given, so the final look is unchanged; only the conditioning improves —
/// while ordinary develops keep the legacy render-as-saved contract via
/// [`photo_calibration`].
/// Narrow disclosed edge: a photo whose saved develop turned every lens
/// component OFF and has neither curve nor as-shot anchor reads as
/// "neutral" and a fit re-stamps the fresh all-on profile — a fit is a NEW
/// develop, and all-on matches the in-camera default that stamping always
/// produces. Branching on the snapshot directly keeps the fresh estimate
/// (a demosaic for a RAW) to at most ONE run.
pub fn fit_calibration(raw: &Path) -> PhotoCalibration {
    match saved_recipe_snapshot(raw, &crate::diag::photo(raw)) {
        Some(r) => {
            let cal = PhotoCalibration::of_saved(r);
            if calibration_is_neutral(&cal) { fresh_photo_calibration(raw) } else { cal }
        }
        None => fresh_photo_calibration(raw),
    }
}

/// Stamp a recipe with the photo's calibration (the GUI's snapshot and open
/// stampers cite its era rule, below). No reverse fit stamps after its solve:
/// every fit surface composes the calibration INTO the solve (`fit_source`,
/// the CLI's `match_source`, the GUI's fit arms), because a stamp laid on
/// after the solve is a base the fitted deltas never saw — the CLI's
/// baked-source arm did exactly that until 2026-09-26. The era
/// stamp rides WITH the curve (the paste rule): the fitted recipe is era-2
/// by Default, and stamping a saved era-1 curve under it would launder the
/// provenance the pre-era repair keys on.
pub fn stamp_fit_calibration(recipe: &mut crate::recipe::EditRecipe, cal: PhotoCalibration) {
    recipe.version = cal.version;
    recipe.base_curve = cal.base_curve;
    recipe.lens_profile = cal.lens_profile;
    recipe.as_shot_k = cal.as_shot_k;
    recipe.as_shot_tint = cal.as_shot_tint;
    recipe.camera_profile = cal.camera_profile;
    recipe.look = cal.look;
}

/// What a post-stamp calibration adds to the delivered render, as a phrase --
/// or `None` when it adds nothing and the two frames are already one.
///
/// The production stamper is the inline saved-first stamp inside
/// [`produce_recipe`] (analyze / batch / web): it leaves a recipe whose
/// residual and review score were read BEFORE the calibration existed, so it
/// asks this question. CLI `match` composed its calibration into every solve
/// from 2026-09-26 and has nothing left to disclose.
pub fn post_stamp_domain_shift(recipe: &crate::recipe::EditRecipe) -> Option<String> {
    // The start the render applies: a named camera profile's colour tables
    // and the camera curve.
    let start = match (recipe.names_profile(), !recipe.base_curve.is_empty()) {
        (true, true) => Some("its camera profile and camera curve"),
        (true, false) => Some("its camera profile"),
        (false, true) => Some("its camera curve"),
        (false, false) => None,
    };
    // "Enabled" is the recipe's own activity predicates — the ones the
    // renderer gates each stage on — not the switches alone: a profile whose
    // arrays are populated but all switched off changes no pixel, and neither
    // does a switch that is on over an empty array.
    let lp = &recipe.lens_profile;
    let lens = (lp.vignette_active() || lp.geometry_active()).then_some("its lens profile");
    match (start, lens) {
        (Some(s), Some(l)) => Some(format!("{s} and {l}")),
        (Some(one), None) | (None, Some(one)) => Some(one.to_string()),
        (None, None) => None,
    }
}

/// Takes the PHRASE rather than the recipe: both callers already hold a mutable
/// borrow of the recipe's own rationale when they push.
pub fn note_post_stamp_domain(
    rationale: &mut String,
    notes: &mut Vec<crate::rationale::Note>,
    shift: Option<String>,
) {
    if let Some(what) = shift {
        crate::rationale::push_note(
            rationale,
            notes,
            crate::rationale::Note::new(
                crate::rationale::keys::FIT_RESIDUAL_PRE_CALIBRATION,
                vec![("what", what)],
            ),
        );
    }
}

/// Working edge of the reverse-fit's source frame. Comfortably above both
/// consumers (the fit analyses at 384, the AI judge at 1024) and the same
/// working edge the base-look estimator uses.
pub const FIT_SOURCE_EDGE: u32 = 2048;

/// THE source frame of a reverse fit, and the calibration that solve composes
/// — one function, because the two entry points used to choose differently
/// and the choice decides the answer.
///
/// The desktop app fitted its 1280-px `source_preview`; the CLI fitted the
/// camera's EMBEDDED rendition unless its aspect disagreed with the sensor
/// frame. Those are two different images of one capture — different tone
/// curve, different sharpening, different noise — and
/// [`crate::fit::structure_divergence`] is measured on whichever one the entry
/// chose. On the user's `reimagine-2` pair (2026-09-10) that difference alone
/// decided the SOLVER: the embedded rendition reads D = 0.361 and lands in
/// Atmosphere mode, the 2048-px neutral develop reads D = 0.276 and lands in
/// Full — one threshold, two answers, same photograph. So the composed branch
/// is now unconditional and the embedded-preview branch is gone.
///
/// A bare non-RAW source has no sensor frame to develop and no calibration
/// to compose. A master a denoise or a stack remade the negative into is
/// different: both entries fit its pixels under the PHOTO's calibration —
/// the desktop app through its ◈/▦ card, the CLI through
/// `match --negative <RAW>` (v1.6.2; a bare master used to be fitted with no
/// calibration, which on the reference pair moved the sky's structural
/// reading across the zone line and dropped the lens profile from the render).
///
/// The source is the calibration's own BASE develop (v1.17.0,
/// [`crate::render::base_develop`]): the solve renders every candidate with
/// the preview develop over it, which runs no profile stage, so a source
/// without the profile would be fitted as a different picture from the one
/// the canvas and the export show. It comes as a [`crate::render::Plate`]
/// ([`crate::render::source_plate`]).
///
/// v1.18.0: the plate is the export's own develop of the base with the lens
/// geometry left for later, held decoded through the base's pointwise stages
/// and resampled after them ([`crate::render::source_plate`],
/// `render::canvas::BaseEncoding`) — so a candidate is rendered on the pixels
/// the export develops (capture sharpening included) and the geometry warp and
/// the analysis thumbnail average what the export averages. Before it, the
/// identical pair (the export of the base against the fit's preview of it)
/// read 0.00235 / 0.00285 on p39 / p40 against the `fit::FIT_QUANT` of the
/// day, 0.0018 (1.9e-3 since v1.18.0 on the per-pixel ruler; 2.3e-3 under
/// the pooled one, which the p39 gap cleared by 2 %). The plate also keeps
/// the light the base's own white clamps cut (J151,
/// `render::canvas::BaseEncoding`): the export never makes that cut — it
/// clamps what the photo's own tone leaves — so a channel the base curve
/// lifts past white is there for a candidate to pull down.
///
/// In the FRAME that base develop is in: the sensor frame for a RAW. The fit
/// draws its zone rasters in its source's frame and they say so
/// ([`crate::render::fit_raster_frame`]), so a mask is never resampled from
/// one frame into the other on the way.
///
/// A BAKED file (a JPEG, a PNG — what Normal mode fits) has no sensor frame:
/// it is fitted on its own pixels under the calibration its own saved develop
/// carries (none for a file nothing has calibrated), the rule the CLI's
/// `match_source` applies to it. This function used to send every path into
/// the sensor develop, so a baked source failed in the RAW decoder and the
/// confidence table's neutral row (a calibration JPEG) could not be read
/// through the entry the app fits it with (v1.18.0, R5).
pub fn fit_source(raw: &Path) -> Result<(crate::render::Plate, crate::recipe::EditRecipe)> {
    let base = calibration_recipe(fit_calibration(raw));
    if !crate::decode::is_raw(raw) {
        return Ok((fit_source_baked(raw, crate::decode::preview_only(raw)?, &base)?, base));
    }
    Ok((fit_source_of(raw, &base)?, base))
}

/// [`fit_source`] for an ADJUST: the plate of the photo built under the
/// calibration the edit `base` itself carries (its base curve, camera profile,
/// creative Look, lens profile and as-shot anchors — the edit may have changed
/// any of them since the photo was first calibrated), and that calibration as
/// the solve's base. A RAW develops its sensor frame, a baked file is fitted
/// on its own pixels, as [`fit_source`] does.
pub(crate) fn fit_source_under(raw: &Path, base: &EditRecipe) -> Result<(crate::render::Plate, crate::recipe::EditRecipe)> {
    let cal = calibration_recipe(PhotoCalibration::of_saved(base.clone()));
    if !crate::decode::is_raw(raw) {
        return Ok((fit_source_baked(raw, crate::decode::preview_only(raw)?, &cal)?, cal));
    }
    Ok((fit_source_of(raw, &cal)?, cal))
}

/// [`fit_source`]'s plate of `raw` under `base`.
fn fit_source_of(raw: &Path, base: &EditRecipe) -> Result<crate::render::Plate> {
    crate::render::source_plate(raw, base, FIT_SOURCE_EDGE)
}

/// The fit source of a BAKED file (a master, a bare raster) whose pixels are
/// `image`: a plate in the frame the file's marker says its pixels are in
/// ([`crate::render::SourceFrame::corrected`]), so its candidates read their
/// masks where the pixels are.
pub fn fit_source_baked(path: &Path, image: image::DynamicImage, base: &EditRecipe) -> Result<crate::render::Plate> {
    let corrected = crate::render::SourceFrame::of(path)?.corrected();
    Ok(crate::render::Plate::fit_plate(image, corrected, base))
}

/// A calibration-only [`EditRecipe`] — the `base` the R16 fit composes
/// into its solve (`fit::fit_recipe_from` / `fit_zoned::fit_recipe_zoned_from`).
/// The as-shot WB anchors only RIDE (no temperature is set, so
/// `apply_recipe_wb` never fires — they exist for the develop panel's WB
/// baseline). This retired the v0.24.0 two-pass seed
/// (`fit_calibration_seed`): pre-rendering the calibration clipped
/// saturated channels at the pass boundary (`scale_chroma` clamp order,
/// measured up to ~18.7/255 mean on saturated fixtures), while composing
/// the base INTO the solve makes every candidate render the canvas's own
/// one-pass `user(base(x))` — the gap is gone by construction and the fit's
/// residual numbers describe exactly what the user sees.
pub fn calibration_recipe(cal: PhotoCalibration) -> crate::recipe::EditRecipe {
    crate::recipe::EditRecipe {
        version: cal.version,
        base_curve: cal.base_curve,
        lens_profile: cal.lens_profile,
        as_shot_k: cal.as_shot_k,
        as_shot_tint: cal.as_shot_tint,
        camera_profile: cal.camera_profile,
        look: cal.look,
        ..Default::default()
    }
}

/// What the reverse fit measured about its TARGET's lens geometry, before any
/// pixel was paired.
///
/// The fit pairs its source with the target pixel for pixel, so the two must
/// be in one frame. The source is in the frame of the calibration's base
/// develop — lens-corrected when the camera stage resamples the lens
/// ([`fit_source`]) — and a Lightroom export is in whichever frame it was
/// exported with: the profile on moves its pixels (on one calibration pair,
/// ±10 px at the corners of a 1000-px frame). The fit cannot read the answer
/// off a sidecar (it is never handed one, and one of the calibration targets
/// was exported with the profile off), so it MEASURES it: the target against
/// the source frame as shot and as the profile corrects it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TargetGeometry {
    /// The calibration moves no pixel (no distortion knots, no CA overshoot,
    /// no source with a lens): there is no question to ask, and the target is
    /// paired as it always was.
    Unmoved,
    /// The target was lens-corrected. It is paired as it stands, with the
    /// source in the lens-corrected frame (a source developed in the sensor
    /// frame is moved there by the engine's own geometry stage).
    Corrected { corrected: f32, as_shot: f32 },
    /// The target keeps the uncorrected geometry: it is paired as it stands
    /// with the source in the sensor frame (a corrected RAW source is
    /// developed again without the geometry), and the recipe draws no profile
    /// distortion or CA, so the render keeps the geometry the target was
    /// exported with.
    AsShot { corrected: f32, as_shot: f32 },
    /// Neither frame won by [`GEOMETRY_WIN_RATIO`] and [`GEOMETRY_WIN_MARGIN`]
    /// — or the target reads as shot over a lens-corrected MASTER, which has
    /// no sensor-frame develop to go back to: the profile is left as it was,
    /// the target is paired as it stands with the source in the frame that
    /// profile RENDERS (a source developed in the sensor frame is moved there
    /// by the engine's own geometry stage, as for [`Self::Corrected`]), and it
    /// is said so.
    ///
    /// The fit judges the frame it ships (v1.18.0, J133). Until then an
    /// undecided target was paired with the source as it stood while the
    /// recipe went on drawing the profile, so every candidate was read in one
    /// frame and exported in the other. On the night pair from its master
    /// (0.85; nothing in its repainted sky aligns either way, 0.02 against
    /// 0.03) the export's sky rows sat half an analysis pixel off the rows the
    /// solve had matched, and the horizon glow — up to 0.85 L* a row there —
    /// read 0.3-0.8 L* dark against a target the solve's own frame matched:
    /// the sky's row ripple 1.10 as exported, 0.84 on the frame the solve read
    /// (rel1180 legs/D2 and fieldproto, 2026-11-10). Which frame the target is
    /// really in stays unknown; what is known is the frame the recipe renders,
    /// and a verdict about any other frame is not a verdict about the picture.
    Ambiguous { corrected: f32, as_shot: f32 },
}

/// A photo's plate in the frame the deliverable renders: a plate in the
/// sensor frame is moved through the engine's own geometry stage when
/// `base`'s lens profile (or manual distortion) moves pixels, as the export
/// moves them; otherwise it is returned as it is. The AI edit measures its
/// start and its renders on it, so the areas sit where the photographer sees
/// them.
pub fn plate_in_rendered_frame(plate: crate::render::Plate, base: &EditRecipe) -> crate::render::Plate {
    let geom = crate::render::geometry_profile(base).into_owned();
    if !plate.corrected() && crate::render::geometry_moves_frame(&geom, base.lens_distortion) {
        plate.lens_corrected(&geom, base.lens_distortion)
    } else {
        plate
    }
}

/// The fit's target after [`fit_target`]: the target as it was exported, in
/// the frame the fit's source now is.
pub struct FitTarget {
    pub image: image::DynamicImage,
    pub geometry: TargetGeometry,
}

/// Long edge the geometry probe reads at — the size the alignment instrument
/// was calibrated on: on a lens-corrected calibration target the fit's own
/// final render read peaks 0.48–0.81 and its uncorrected reference frame
/// 0.06–0.17.
const GEOMETRY_PROBE_EDGE: u32 = 1000;
/// Side of one probe patch (a power of two, for the transform).
const GEOMETRY_PATCH: usize = 256;
/// Patch centres as fractions of the frame: the four corner regions and the
/// top centre, where a lens profile moves most, and the centre, where it moves
/// least.
const GEOMETRY_PATCH_CENTRES: [(f32, f32); 6] =
    [(0.14, 0.18), (0.50, 0.20), (0.86, 0.18), (0.14, 0.82), (0.86, 0.82), (0.50, 0.52)];
/// A frame is the target's when its mean peak is at least this multiple of
/// the other's…
pub const GEOMETRY_WIN_RATIO: f32 = 2.0;
/// …and at least this far above it, so two weak readings cannot decide.
pub const GEOMETRY_WIN_MARGIN: f32 = 0.10;

/// Measure the target's geometry against the fit's source frame and put the
/// SOURCE in the target's frame — see [`TargetGeometry`]. The target is never
/// resampled. `src` is the fit's source plate ([`fit_source`],
/// [`fit_source_baked`]); `raw` the RAW it was developed from, when it was, so
/// a corrected source can be developed again in the sensor frame. `base` is the
/// calibration the fit composes; on an as-shot target its profile distortion
/// and CA come off, because the recipe inherits them from it.
pub fn fit_target(
    src: &mut crate::render::Plate,
    raw: Option<&Path>,
    target: &image::DynamicImage,
    base: &mut EditRecipe,
) -> Result<FitTarget> {
    let geom = crate::render::geometry_profile(base).into_owned();
    let amount = base.lens_distortion;
    let as_exported = |geometry| Ok(FitTarget { image: target.clone(), geometry });
    if !crate::render::geometry_moves_frame(&geom, amount) {
        return as_exported(TargetGeometry::Unmoved);
    }
    let src_corrected = src.corrected();
    let (corrected, as_shot) = target_alignment(src, src_corrected, target, base, &geom, amount);
    let wins = |a: f32, b: f32| a >= GEOMETRY_WIN_RATIO * b && a - b >= GEOMETRY_WIN_MARGIN;
    if wins(corrected, as_shot) {
        if !src_corrected {
            // A source developed in the sensor frame (the tail resamples this
            // calibration's lens, or an unmarked master): the engine's own
            // geometry stage moves it into the frame the target was exported
            // in, as the export moves the same pixels.
            *src = src.lens_corrected(&geom, amount);
        }
        return as_exported(TargetGeometry::Corrected { corrected, as_shot });
    }
    if wins(as_shot, corrected) {
        if src_corrected {
            // The source must be in the sensor frame too: a RAW develops again
            // with the geometry off; a corrected master has no such develop.
            let Some(raw) = raw else { return as_exported(TargetGeometry::Ambiguous { corrected, as_shot }) };
            let mut flat = base.clone();
            flat.lens_profile.distortion_on = false;
            flat.lens_profile.ca_on = false;
            *src = fit_source_of(raw, &flat)?;
        }
        base.lens_profile.distortion_on = false;
        base.lens_profile.ca_on = false;
        return as_exported(TargetGeometry::AsShot { corrected, as_shot });
    }
    // Undecided. The profile stays as it was, so the recipe renders the
    // corrected frame, and the source is put there: the frame every candidate
    // is read in is the frame the export shows ([`TargetGeometry::Ambiguous`]).
    if !src_corrected {
        *src = src.lens_corrected(&geom, amount);
    }
    as_exported(TargetGeometry::Ambiguous { corrected, as_shot })
}

/// The verdict, said once per fit in the rationale.
/// The TERMINAL re-read at full size (v1.18.0, R13b). The fit judges every
/// candidate on its preview at the analysis size; the export renders at the
/// working edge and is resampled after. A tone with a clamp does not commute
/// with that average, and measured on the corpus's FINISHED recipes on the
/// clamped plate the search reads (R14) the gap between the two readings of
/// one recipe was 0.0032-0.0214 of J* — above FIT_QUANT on every pair
/// (rel1180 msg8, R14's measurement). So the finished recipe and the
/// calibration-only base are each rendered once as the export renders them,
/// resampled as the fit resamples the target, and read by J* on the frame's
/// own evidence model; the finished recipe ships only when it ships against
/// the base on THAT reading (`fit::ships`), and the report carries it as its
/// residual. One render per side, not a search — and one more per control
/// priced by its reach, each read against its own absence on the same
/// reading (J135, `fit::confirm_at_export`: a mixer band value or a regional
/// wheel is kept for less than FIT_QUANT of the frame, which is less than
/// this gap, so it is confirmed where it ships; what is set back is named
/// in the report). A baked source (a master, a
/// bare raster) renders as its export does, in the frame its marker says
/// (review D D-5: the ship criterion does not depend on the source kind); a
/// source with no file behind it, or an export whose frame does not match
/// the plate's, is left as fitted.
///
/// When the base ships, the report is composed again for the base
/// (`fit::rescore_report`): a rationale written for the solved recipe does
/// not describe a recipe that carries none of it (D-1), the discarded
/// recipe's own rasters are deleted (D-6), and the reading that ships sets
/// the confidence and the far-from-target note (D-2,
/// [`crate::fit::FitReport::set_terminal_reading`]). The line goes to `sink`
/// (D-7, R29-1).
pub fn reread_at_full_size(
    report: &mut crate::fit::FitReport,
    source: Option<&Path>,
    src: &image::DynamicImage,
    target: &image::DynamicImage,
    base: &EditRecipe,
    sink: &dyn crate::diag::Sink,
) {
    use crate::rationale::{Note, keys};
    use image::GenericImageView;
    let Some(path) = source else { return };
    let started = std::time::Instant::now();
    let (s_img, t_img) = crate::fit::analysis_pair(src, target);
    let tp = crate::fit::pixels_of(&t_img);
    let evidence = crate::fit::evidence_model_paired(
        &crate::fit::pixels_of(&s_img),
        &tp,
        crate::fit::presence_of(&t_img).as_deref(),
        s_img.width(),
        s_img.height(),
    );
    let read = |recipe: &EditRecipe| -> Option<f32> {
        let export = export_read(path, recipe, FIT_SOURCE_EDGE, sink)?;
        if export.dimensions() != src.dimensions() {
            return None;
        }
        let (e_img, _) = crate::fit::analysis_pair(&export, target);
        (e_img.dimensions() == s_img.dimensions())
            .then(|| crate::fit::look_err_with_evidence(&crate::fit::pixels_of(&e_img), &tp, &evidence))
    };
    let (Some(full), Some(full_base)) = (read(&report.recipe), read(base)) else { return };
    let three = |v: f32| format!("{v:.4}");
    let base_px = crate::fit::pixels_of(&crate::render::develop_preview(&s_img, base));
    // The controls priced by their reach are confirmed where they ship (J135,
    // `fit::confirm_at_export`). What is set back is named, the sentences
    // that state the mixer and the grade are stated again from the recipe,
    // and the preview's reading is taken again on the recipe that is left.
    let (full, unearned) = crate::fit::confirm_at_export(&mut report.recipe, base, &base_px, full, &read);
    let preview = if unearned.is_empty() {
        report.err_after
    } else {
        report.restate_mixer_and_grade();
        crate::rationale::push_note(
            &mut report.recipe.rationale,
            &mut report.notes,
            Note::new(keys::FIT_TERMINAL_UNEARNED, vec![("controls", unearned.join(", "))]),
        );
        crate::fit::look_err_with_evidence(
            &crate::fit::pixels_of(&crate::render::develop_preview(&s_img, &report.recipe)),
            &tp,
            &report.evidence,
        )
    };
    // The gain the finished recipe owes here is its own price (2026-11-10,
    // `fit::terminal_price`): one quantum for a recipe with a full-reach
    // control or a local layer, as it always was; the reach of its bands and
    // wheels where it carries nothing else.
    let owed = crate::fit::terminal_price(&report.recipe, base, &base_px);
    let ships = full_base - full >= crate::fit::FIT_QUANT * owed;
    crate::diag::Diag::about(sink, path).emit(
        crate::diag::Mark::Bare,
        format!(
            "terminal re-read at full size: J* {} (preview {}), base {} -> {} ({:.1} s)",
            three(full),
            three(preview),
            three(full_base),
            if ships { "ships" } else { "the base ships" },
            started.elapsed().as_secs_f32()
        ),
    );
    let note = if ships {
        report.set_terminal_reading(full);
        Note::new(keys::FIT_TERMINAL_FULL_SIZE, vec![("full", three(full)), ("preview", three(preview)), ("base", three(full_base))])
    } else {
        discard_rasters(&report.recipe, base);
        let notes = std::mem::take(&mut report.notes);
        *report = crate::fit::rescore_report(src, target, base, base, report.err_before, &notes);
        report.set_terminal_reading(full_base);
        Note::new(keys::FIT_TERMINAL_FULL_SIZE_BASE, vec![("full", three(full)), ("base", three(full_base))])
    };
    crate::rationale::push_note(&mut report.recipe.rationale, &mut report.notes, note);
}

/// The export read of a fit source at `edge`, for the terminal reading: a
/// RAW develops as the export develops it; a baked file renders as its
/// export does (`render::export`'s baked arm), in the frame its marker says.
/// `None` when the file cannot be read that way — the fit is then left as
/// fitted, which is what every refusal here means.
fn export_read(path: &Path, recipe: &EditRecipe, edge: u32, sink: &dyn crate::diag::Sink) -> Option<image::DynamicImage> {
    crate::render::render_any(path, recipe, Some(edge), sink).ok()
}

/// The bitmap rasters a discarded fit candidate claimed and `kept` does not
/// reference, deleted (review D D-6): a fit claims a fresh raster per run,
/// so a candidate that does not ship leaves its raster referenced by
/// nothing. Best effort: a failure leaves an inert greyscale PNG.
///
/// `kept` names a raster wherever it does: in either layer of a two-layer
/// develop, in a mask's component, as an AI mask's alpha
/// ([`EditRecipe::raster_paths_mut`], the walk every store door shares). A fit
/// hands this one-layer recipes; a card's develop handed here must not lose a
/// file its other layer draws from.
pub fn discard_rasters(dropped: &EditRecipe, kept: &EditRecipe) {
    use crate::recipe::MaskGeometry;
    let mut kept = kept.clone();
    let named = kept.raster_paths_mut();
    for m in &dropped.masks {
        if let MaskGeometry::Bitmap { path } = &m.mask
            && !named.iter().any(|p| *p == path)
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub fn note_target_geometry(report: &mut crate::fit::FitReport, geometry: TargetGeometry) {
    use crate::rationale::{Note, keys};
    let two = |v: f32| format!("{v:.2}");
    let note = match geometry {
        TargetGeometry::Unmoved => return,
        TargetGeometry::Corrected { corrected, as_shot } => Note::new(
            keys::TARGET_GEOMETRY_CORRECTED,
            vec![("corrected", two(corrected)), ("as_shot", two(as_shot))],
        ),
        TargetGeometry::AsShot { corrected, as_shot } => Note::new(
            keys::TARGET_GEOMETRY_AS_SHOT,
            vec![("corrected", two(corrected)), ("as_shot", two(as_shot))],
        ),
        TargetGeometry::Ambiguous { corrected, as_shot } => Note::new(
            keys::TARGET_GEOMETRY_AMBIGUOUS,
            vec![("corrected", two(corrected)), ("as_shot", two(as_shot))],
        ),
    };
    crate::rationale::push_note(&mut report.recipe.rationale, &mut report.notes, note);
}

/// Mean phase-correlation peaks `(corrected, as_shot)` of the target against
/// the source frame as corrected and as shot, over [`GEOMETRY_PATCH_CENTRES`]
/// at [`GEOMETRY_PROBE_EDGE`]. The source is rendered under the calibration so
/// the two sides share a tone; each patch is high-passed (a 9-px box removed)
/// so the reading is about edges, not brightness.
///
/// The profile is applied to whichever side is in the sensor frame: to the
/// source's render when it is (`src_corrected` false), and to the TARGET when
/// the source is already corrected — the as-shot hypothesis is then that the
/// correction takes the target onto the source. Either way the reading is of
/// an image the geometry stage moved against one it did not.
fn target_alignment(
    src: &image::DynamicImage,
    src_corrected: bool,
    target: &image::DynamicImage,
    base: &EditRecipe,
    geom: &crate::recipe::LensProfile,
    amount: f32,
) -> (f32, f32) {
    let (sw, sh) = (src.width().max(1) as f32, src.height().max(1) as f32);
    let scale = GEOMETRY_PROBE_EDGE as f32 / sw.max(sh);
    let (w, h) = (((sw * scale).round() as u32).max(1), ((sh * scale).round() as u32).max(1));
    if (w as usize) < GEOMETRY_PATCH || (h as usize) < GEOMETRY_PATCH {
        return (0.0, 0.0);
    }
    let filter = image::imageops::FilterType::Lanczos3;
    let look = crate::render::develop_preview(&src.resize_exact(w, h, filter), base);
    let t = target.resize_exact(w, h, filter);
    let mean = |readings: Vec<(f32, i32, i32)>| {
        readings.iter().map(|r| r.0).sum::<f32>() / readings.len().max(1) as f32
    };
    if src_corrected {
        let t_corrected = crate::render::apply_lens_geometry(&t, geom, amount);
        return (mean(patch_alignment(&t, &look)), mean(patch_alignment(&t_corrected, &look)));
    }
    let corrected = crate::render::apply_lens_geometry(&look, geom, amount);
    (mean(patch_alignment(&t, &corrected)), mean(patch_alignment(&t, &look)))
}

/// `(peak, dy, dx)` of `b` against `a` on each of [`GEOMETRY_PATCH_CENTRES`];
/// the two rasters share one size of at least [`GEOMETRY_PATCH`] a side.
fn patch_alignment(a: &image::DynamicImage, b: &image::DynamicImage) -> Vec<(f32, i32, i32)> {
    let (w, h) = (a.width() as usize, a.height() as usize);
    let n = GEOMETRY_PATCH;
    let luma = |img: &image::DynamicImage| -> Vec<f32> {
        img.to_rgb8().pixels().map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect()
    };
    let (la, lb) = (luma(a), luma(b));
    GEOMETRY_PATCH_CENTRES
        .iter()
        .map(|&(fx, fy)| {
            let x0 = ((fx * w as f32) as usize).saturating_sub(n / 2).min(w - n);
            let y0 = ((fy * h as f32) as usize).saturating_sub(n / 2).min(h - n);
            let patch = |plane: &[f32]| -> Vec<f32> {
                let mut p = Vec::with_capacity(n * n);
                for y in y0..y0 + n {
                    p.extend_from_slice(&plane[y * w + x0..y * w + x0 + n]);
                }
                high_pass_9(&p, n)
            };
            phase_correlation(&patch(&la), &patch(&lb), n)
        })
        .collect()
}

/// `p` less its 9×9 box mean, the box mirrored at the patch edge.
fn high_pass_9(p: &[f32], n: usize) -> Vec<f32> {
    let mirror = |i: isize| -> usize {
        let m = n as isize;
        let i = if i < 0 { -i - 1 } else if i >= m { 2 * m - i - 1 } else { i };
        i.clamp(0, m - 1) as usize
    };
    let mut rows = vec![0.0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            rows[y * n + x] = (-4..=4).map(|d| p[y * n + mirror(x as isize + d)]).sum::<f32>() / 9.0;
        }
    }
    let mut out = vec![0.0f32; n * n];
    for y in 0..n {
        for x in 0..n {
            let mean = (-4..=4).map(|d| rows[mirror(y as isize + d) * n + x]).sum::<f32>() / 9.0;
            out[y * n + x] = p[y * n + x] - mean;
        }
    }
    out
}

/// The phase-correlation peak of two `n`×`n` patches and where it sits:
/// height 1.0 for a pure translation of one picture, falling toward 0 as the
/// second stops being a shifted copy of the first; `(dy, dx)` the shift.
fn phase_correlation(a: &[f32], b: &[f32], n: usize) -> (f32, i32, i32) {
    let mut fa: Vec<(f64, f64)> = a.iter().map(|v| (*v as f64, 0.0)).collect();
    let mut fb: Vec<(f64, f64)> = b.iter().map(|v| (*v as f64, 0.0)).collect();
    fft2(&mut fa, n, false);
    fft2(&mut fb, n, false);
    let mut r: Vec<(f64, f64)> = fa
        .iter()
        .zip(&fb)
        .map(|(&(ar, ai), &(br, bi))| {
            let (re, im) = (ar * br + ai * bi, ai * br - ar * bi);
            let m = (re * re + im * im).sqrt() + 1e-9;
            (re / m, im / m)
        })
        .collect();
    fft2(&mut r, n, true);
    let (at, peak) = r
        .iter()
        .enumerate()
        .fold((0, f64::MIN), |best, (i, v)| if v.0 > best.1 { (i, v.0) } else { best });
    let wrap = |v: usize| if v < n / 2 { v as i32 } else { v as i32 - n as i32 };
    (peak as f32, wrap(at / n), wrap(at % n))
}

/// In-place 2-D transform of an `n`×`n` row-major grid (`n` a power of two);
/// `inverse` includes the 1/n² scale.
fn fft2(data: &mut [(f64, f64)], n: usize, inverse: bool) {
    let mut line = vec![(0.0, 0.0); n];
    for y in 0..n {
        line.copy_from_slice(&data[y * n..(y + 1) * n]);
        fft1(&mut line, inverse);
        data[y * n..(y + 1) * n].copy_from_slice(&line);
    }
    for x in 0..n {
        for y in 0..n {
            line[y] = data[y * n + x];
        }
        fft1(&mut line, inverse);
        for y in 0..n {
            data[y * n + x] = line[y];
        }
    }
    if inverse {
        let s = 1.0 / (n * n) as f64;
        data.iter_mut().for_each(|v| *v = (v.0 * s, v.1 * s));
    }
}

/// Iterative radix-2 Cooley–Tukey, unscaled.
fn fft1(a: &mut [(f64, f64)], inverse: bool) {
    let n = a.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = 2.0 * std::f64::consts::PI / len as f64 * if inverse { 1.0 } else { -1.0 };
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (ur, ui) = a[start + k];
                let (xr, xi) = a[start + k + len / 2];
                let (vr, vi) = (xr * cr - xi * ci, xr * ci + xi * cr);
                a[start + k] = (ur + vr, ui + vi);
                a[start + k + len / 2] = (ur - vr, ui - vi);
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

/// Fresh in-camera lens profile for `raw`, stamped "all available components
/// on" (the user's chosen default). What the camera's own rendition shows of
/// them is a separate question, and a measured one: none of ten ILCE-7RM4A
/// embedded previews shows the vignette lift (`render::camera_base_look`).
/// Cheap — one TIFF metadata parse, no decode.
pub fn fresh_lens_profile(raw: &Path) -> crate::recipe::LensProfile {
    fresh_lens_profile_from(raw, &crate::lensmeta::LensQuery::default())
}

/// [`fresh_lens_profile`] with what a sidecar adds to the lookup.
fn fresh_lens_profile_from(raw: &Path, query: &crate::lensmeta::LensQuery) -> crate::recipe::LensProfile {
    let mut p = crate::lensmeta::read_for(raw, query);
    p.vignette_on = !p.vignette.is_empty();
    p.distortion_on = !p.distortion.is_empty();
    p.ca_on = !p.ca_r.is_empty() && !p.ca_b.is_empty();
    p
}

/// [`fresh_lens_profile`] for a photo whose masks came from a SIDECAR — the
/// only form that can answer the mask-warp question correctly (R29 Batch-3).
///
/// `crs:LensProfileEnable="0"` says Lightroom applied no lens correction, so
/// RADIAL geometry stays in its stored frame, and so does LINEAR (v1.17.0,
/// Camera Raw; the 2026-08 H2 rule moved its handles through the camera map).
/// The ordinary `mask_warp` therefore remains identity, and the solved map is
/// set aside in `linear_handle_warp`, which no render path reads.
///
/// **The switch is obeyed** (user ruling 2026-09-17, reversing R29's): a
/// document that says `crs:LensProfileEnable="0"` is a document Lightroom drew
/// with NO lens correction, so this engine draws none either — the three
/// profile toggles come off with the warp.
///
/// R29 left the toggles alone on the ground that they are the photographer's
/// own and Lightroom's switch is about ADOBE's profile, not the camera's
/// knots. Two things answer that now. v1.5.0 renders Adobe's `.lcp` itself
/// ([`crate::lcp::solve`]), so for a body with no in-camera metadata the
/// switch IS about the very knots we are holding. And the old split was
/// INCOHERENT even for a Sony: [`retain_disabled_linear_handle_warp`] already
/// moved the map out of `mask_warp` for this state, so masks were positioned
/// in the uncorrected frame while the pixels beside them were corrected. One
/// switch, one frame.
///
/// The manual pair (`ca_r`/`ca_b`) and the manual Distortion/Vignette sliders
/// are untouched: they are not the profile, and Lightroom's own switch does
/// not turn them off either.
///
/// `None` sidecar, or a document that says nothing, is [`fresh_lens_profile`]
/// unchanged.
pub fn fresh_lens_profile_for_sidecar(
    raw: &Path,
    sidecar: Option<&str>,
) -> crate::recipe::LensProfile {
    // A sidecar of OURS whose lens keys Lightroom left as written carries the
    // develop's own lens profile: that is the authority (`xmp::
    // written_lens_profile`). The switches below are obeyed when they are an
    // edit, or when the document is not ours.
    if let Some(p) = sidecar.and_then(crate::xmp::written_lens_profile) {
        return p;
    }
    let query = sidecar.map_or_else(Default::default, |x| crate::lensmeta::LensQuery {
        named: sidecar_named_profile(x),
        focus_distance_m: crate::xmp::approximate_focus_distance(x),
    });
    let mut p = fresh_lens_profile_from(raw, &query);
    if let Some(x) = sidecar {
        obey_sidecar_lens_switches(&mut p, x, crate::lcp::pool_present());
    }
    p
}

/// The profile a sidecar names, when its setup makes the name count: any
/// stated setup with crs:LensProfileName, and Custom even without one (Camera
/// Raw then resolves nothing). With no setup the name is not read — measured:
/// a name and a strength of 50 with no setup render at 100.
fn sidecar_named_profile(x: &str) -> Option<crate::lensmeta::NamedProfile> {
    use crate::xmp::LensProfileSetup;
    let setup = crate::xmp::lens_profile_setup(x)?;
    let name = crate::xmp::lens_profile_name(x);
    let custom = setup == LensProfileSetup::Custom;
    (name.is_some() || custom).then(|| crate::lensmeta::NamedProfile {
        name: name.unwrap_or_default(),
        filename: crate::xmp::lens_profile_filename(x),
        custom,
    })
}

/// What a sidecar's two lens keys do to the profile's toggles — one function,
/// so the test hands it a profile with every component on and reads the real
/// rule rather than a sketch of it.
///
/// * `crs:LensProfileEnable="0"` → [`obey_disabled_profile_switch`];
/// * `crs:LensProfileSetup="Custom"` → no camera CA: Camera Raw does not apply
///   the camera's CA knots under a hand-picked profile (measured, see
///   [`crate::xmp::LensProfileSetup`]); `LensDefaults`, `Auto` and no setup
///   leave the camera's CA as it is;
/// * Custom naming no profile this machine's pool has (`pool` is
///   [`crate::lcp::pool_present`]) → no profile correction at all, as with
///   the switch off: Camera Raw then renders neither the vignetting nor the
///   distortion (measured: a flat field stays flat and a real frame's geometry
///   is the switched-off one to 0.01 px). With no pool here the name is
///   unknown rather than absent, and the camera's correction stays.
fn obey_sidecar_lens_switches(p: &mut crate::recipe::LensProfile, sidecar: &str, pool: bool) {
    let custom = crate::xmp::lens_profile_setup(sidecar) == Some(crate::xmp::LensProfileSetup::Custom);
    if crate::xmp::lens_profile_enabled(sidecar) == Some(false) || (custom && pool && p.adobe.is_none()) {
        obey_disabled_profile_switch(p);
    }
    if custom {
        p.ca_on = false;
    }
}

/// What `crs:LensProfileEnable="0"` means, as ONE function: Lightroom drew no
/// profile correction, so neither do we — vignetting and distortion off, and
/// the solved camera map moved aside for LINEAR's H2 rule with a stamp saying
/// why.
///
/// The camera's CHROMATIC ABERRATION stays on (2026-10-28): Camera Raw applies
/// the camera's CA knots with the profile switched off, measured on a raw
/// whose CA knots were zeroed and quadrupled — red over green moved by the
/// knots' own polynomial with the switch at "0" exactly as at "1" under
/// `LensDefaults`. CA moves no green pixel, so the mask frame is unaffected.
///
/// A function rather than four lines inline because the state it acts on cannot
/// be reached from a test through [`fresh_lens_profile`]: that reads a RAW, and
/// with no RAW on disk the three toggles are already false, so an assertion on
/// them passed whatever this code did. The test now hands a profile with every
/// component ON to this function — the real one, not a sketch of it.
fn obey_disabled_profile_switch(p: &mut crate::recipe::LensProfile) {
    retain_disabled_linear_handle_warp(p);
    p.vignette_on = false;
    p.distortion_on = false;
}

/// Set the solved camera/LCP map aside across the disabled-sidecar boundary
/// (it was LINEAR H2's; no render path reads it since v1.17.0) so RADIAL's
/// `mask_warp` stays empty. Kept at this upstream boundary so every importer
/// and render surface receives one coherent frame fact.
fn retain_disabled_linear_handle_warp(p: &mut crate::recipe::LensProfile) {
    p.linear_handle_warp = std::mem::take(&mut p.mask_warp);
    p.mask_warp_src = crate::recipe::MaskWarpSource::DisabledInSidecar;
}

/// Fresh as-shot WB anchor for `raw` — the camera's absolute Kelvin + tint
/// from its own metadata (`render::as_shot_wb`; metadata-only decode, no
/// demosaic). `(None, None)` when unavailable (non-RAW, no colour matrix,
/// damaged coefficients): the engine then keeps its historical 5500 K anchor.
pub fn fresh_as_shot_wb(raw: &Path) -> (Option<f32>, Option<f32>) {
    match crate::render::as_shot_wb(raw) {
        Some((k, t)) => (Some(k), Some(t)),
        None => (None, None),
    }
}

/// Fresh camera-matched base-look estimate for `raw`: a neutral develop
/// CDF-matched against the embedded preview (`render::camera_base_knots`).
///
/// Since v1.17.0 it has two readers and no other: the start of a fresh develop
/// on a machine that cannot render Lightroom's canvas ([`fresh_canvas_start`]),
/// and the re-estimate of a curve an earlier era stamped
/// ([`repair_pre_era_base_curve_in`]). A fresh open where Camera Raw is
/// installed starts from the profile instead and never pays this demosaic.
/// Best-effort by design: a develop/decode failure yields "no base look"
/// rather than failing the caller's real operation (whose own render will
/// surface the same error loudly). Callers that must tell that failure apart
/// from the estimator's own empty answer use [`photo_base_knots_checked_in`].
fn photo_base_knots_in(raw: &Path, d: &crate::diag::Diag) -> Vec<[f32; 2]> {
    photo_base_knots_checked_in(raw, d).unwrap_or_default()
}

/// The checked form of [`photo_base_knots_in`]: `None` is an INABILITY (a
/// non-RAW, no embedded preview, a failed read or develop, too few pixels to
/// judge) where the unchecked form hands back an empty curve — the estimator's
/// own empty answer is `Some`. The three disclosures below each name one of
/// those inabilities, and each is about the photograph the channel is bound
/// to — which is why they no longer spell its path themselves: the sink
/// renders the attribution.
pub fn photo_base_knots_checked_in(
    raw: &Path,
    d: &crate::diag::Diag,
) -> Option<Vec<[f32; 2]>> {
    if !decode::is_raw(raw) {
        return None;
    }
    let camera = match decode::embedded_preview(raw) {
        Ok(Some(c)) => c,
        Ok(None) => return None,
        Err(e) => {
            d.warn(format!("base look skipped: the embedded preview could not be read ({e})"));
            return None;
        }
    };
    // The estimate is CDF statistics — a ≤2048 working develop carries the
    // same histogram signal as 61 MP at a fraction of the transients.
    match crate::render::render_to_image(raw, &EditRecipe::default(), None, Some(2048)) {
        Ok(neutral) => {
            // The one entry of the three open paths: the frame the rendition
            // SHOWS (v1.2.2) and the corners it shows (2026-09-21) are both
            // settled there, on the pair itself.
            match crate::render::camera_base_look(&neutral, &fresh_lens_profile(raw), &camera) {
                Some(k) => Some(k),
                None => {
                    // Could not JUDGE (too few pixels on a side) — an
                    // inability like the arms above, never a verdict.
                    d.warn("base look skipped: too few pixels to compare");
                    None
                }
            }
        }
        Err(e) => {
            // Disclosed, not silent: the caller's own render will surface the
            // same failure loudly, but the resulting darker-than-canvas output
            // needs a traceable cause in the log.
            d.warn(format!("base look skipped: the neutral develop failed ({e})"));
            None
        }
    }
}

/// Publish the recipe for `raw`. `sink` receives the clamp disclosure, if the
/// write costs anything (R29-1: it used to be a bare `eprintln!`).
pub fn write_recipe(
    raw: &Path,
    recipe: &EditRecipe,
    out: Option<PathBuf>,
    sink: &dyn crate::diag::Sink,
) -> Result<PathBuf> {
    let out = out.unwrap_or_else(|| crate::store::recipe_target(raw));
    // `-o some_dir` names an existing DIRECTORY: refuse instead of renaming
    // the whole directory to .bak below and publishing a recipe FILE in its
    // place (the user meant "write into it", which this API does not do).
    if out.is_dir() {
        anyhow::bail!(
            "recipe target {} is a directory — pass a file path (e.g. {}/recipe.json)",
            out.display(),
            out.display()
        );
    }
    ensure_parent(&out)?;
    let bytes = recipe_bytes_for(recipe, out.parent(), &crate::diag::Diag::about(sink, raw))?;
    // Never truncate the AUTHORITATIVE file in place: a crash mid-write used
    // to leave a half-written recipe.json (loud Unreadable, but the develop
    // was gone). Both branches publish whole or not at all.
    if out == crate::store::recipe_target(raw) {
        // The canonical recipe is a develop generation like any save's: ONE
        // commit, which retires a projection an earlier build left beside it
        // (an .xmp is written only by an explicit export, and a stale one
        // must not outlive the recipe it described). Strip record and pixel
        // link are untouched — this writer knows nothing about either.
        crate::store::commit_develop(
            raw,
            crate::store::DevelopCommit {
                recipe: Some(bytes),
                pixels: crate::store::CommitMember::Keep,
                variants: crate::store::CommitMember::Keep,
            },
        )
        .with_context(|| format!("publish recipe {}", out.display()))?;
        crate::store::note_source(raw); // breadcrumb for the hashed store dir
    } else {
        // A redirected `-o` (and every v<N> snapshot) is OUTSIDE
        // recover_orphan_baks' pair list: retiring here stranded the old
        // bytes as an unrecoverable `.bak` beside a MISSING live file when a
        // crash hit the retire window — `apply` then saw no recipe at all.
        // Stage+rename replaces the previous bytes atomically instead: no
        // missing-file window, no orphan a reader will never republish.
        crate::store::durable_write(&out, &bytes)
            .with_context(|| format!("publish recipe {}", out.display()))?;
    }
    Ok(out)
}

/// The exact on-disk recipe bytes for `anchor`: a relativized, clamped COPY —
/// the caller's in-memory recipe keeps its absolute paths for rendering.
/// Rasters living beside the recipe are stored by bare file name so the
/// develop dir stays relocatable (store::resolve_mask_paths re-anchors them
/// at load). The size caps belong to the WRITE, not to each caller's memory:
/// every render route clamped its untrusted input and `api_save` — the one
/// that persists — did not, so a hostile body landed on disk as the photo's
/// authoritative recipe.json and was re-parsed by every later reader. The
/// routes that already clamp see a no-op — a floor no future route can
/// forget to stand on.
///
/// `diag` is the caller's channel for the clamp disclosure below, carrying the
/// photograph this recipe belongs to (R28 Batch-5 5c threaded the path;
/// R29-1 threads the whole channel). `anchor` cannot stand in for the
/// photograph: it is a DIRECTORY (the develop dir, or wherever `-o` pointed),
/// so it names the store's hash, not the picture.
fn recipe_bytes_for(
    recipe: &EditRecipe,
    anchor: Option<&std::path::Path>,
    diag: &crate::diag::Diag<'_>,
) -> Result<Vec<u8>> {
    let mut on_disk = recipe.clone();
    let dropped = on_disk.clamp();
    if !dropped.is_empty() {
        // describe(): only the non-zero losses — curve/string truncation was
        // invisible behind a "0 mask(s)" line (16-lane scan L16).
        diag.emit(
            crate::diag::Mark::WarningWord,
            format!("recipe limits discarded {}", dropped.describe()),
        );
    }
    if let Some(parent) = anchor {
        crate::store::relativize_mask_paths(&mut on_disk, parent);
    }
    Ok(serde_json::to_vec_pretty(&on_disk)?)
}

/// The CENTRAL-STORE recipe bytes for `raw` — identical to what a plain
/// [`write_recipe`] publishes — for staging into a
/// [`crate::store::commit_develop`] single-generation save.
pub fn recipe_store_bytes(
    raw: &Path,
    recipe: &EditRecipe,
    sink: &dyn crate::diag::Sink,
) -> Result<Vec<u8>> {
    let target = crate::store::recipe_target(raw);
    recipe_bytes_for(recipe, target.parent(), &crate::diag::Diag::about(sink, raw))
}

/// First FREE pixel-master path for `tag` (`tag`, `tag-2`, … `tag-999`) in
/// the store's masters folder ([`crate::store::masters_dir`], not the
/// delivery folder the user cleans),
/// CLAIMED atomically (`create_new`): pixels.json links these paths, GUI undo
/// history holds them, and a CANCELLED worker may still be running toward the
/// name it probed — an existence probe alone would hand the same name to the
/// replacement task and let the two write over each other. The claimed
/// placeholder is simply overwritten by the worker's save. `None` past the
/// 999 cap (refuse, never alias). Shared by the GUI's five starters and the
/// web fill/heal handlers — a fixed web output name used to overwrite a
/// master an earlier develop still referenced.
pub fn unique_out(path: &Path, tag: &str) -> Option<PathBuf> {
    // n = 0 → "tag"; n = 1..=998 → "tag-2".."tag-999" (never tag-1000).
    for n in 0..=998u32 {
        let t = if n == 0 { tag.to_string() } else { format!("{tag}-{}", n + 1) };
        let cand = crate::store::masters_dir().join(format!("{}.{t}.png", stem(path)));
        if ensure_parent(&cand).is_err() {
            return None;
        }
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&cand) {
            Ok(_) => return Some(cand),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

/// First FREE deliverable path for `out`: `out` itself, then
/// `<stem>-2.<ext>` … `<stem>-999.<ext>` beside it, CLAIMED atomically
/// (`create_new`) the way [`unique_out`] claims a master — so two saves
/// racing for one name cannot both take it, and an existing file is never
/// replaced. The parent folder is made first. The claimed placeholder is
/// empty; the render's staged publish replaces it, and a caller whose render
/// fails removes it. Errors past the 999 cap (refuse, never alias). The GUI's
/// Normal mode saves through this: a second save of one photo lands as
/// `-2`, not as a refusal and not over the first.
pub fn claim_numbered(out: &Path) -> Result<PathBuf> {
    ensure_parent(out)?;
    let parent = out.parent().unwrap_or(Path::new(""));
    let file_stem = out.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = out.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for n in 1..=999u32 {
        let cand = if n == 1 { out.to_path_buf() } else { parent.join(format!("{file_stem}-{n}{ext}")) };
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&cand) {
            Ok(_) => return Ok(cand),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("create {}", cand.display())),
        }
    }
    anyhow::bail!("{} and 998 numbered copies of it already exist — pick another folder", out.display())
}


/// What [`resolve_develop_masks`] did: the AI masks the local segmenter
/// re-derived (or could not), and the face / eyes / skin masks the face finder
/// outlined (or took out).
pub struct DevelopMasks {
    pub ai: crate::segment::AiMaskResolution,
    pub faces: crate::face::FaceMaskResolution,
}

impl DevelopMasks {
    /// The line a surface shows as a WARNING, or `None` when every mask that
    /// asked for a raster got one: the masks left inert or taken out, with the
    /// segmenter's and face finder's own sentences.
    pub fn warning(&self) -> Option<String> {
        let mut lines: Vec<String> = Vec::new();
        if !self.ai.unresolved.is_empty() {
            lines.extend(self.ai.describe());
        }
        if !self.faces.dropped.is_empty() {
            lines.extend(self.faces.describe());
        }
        (!lines.is_empty()).then(|| lines.join("; "))
    }
}

/// THE "resolve before develop" step: give every mask that names no raster
/// yet its raster, immediately before the render that needs it — an AI mask
/// imported from a Lightroom sidecar (`segment::resolve_ai_masks`, which the
/// importer deliberately leaves `raster: None`) and a face / eyes / skin
/// intent (`face::resolve_face_masks`). Cached beside the photo's develop, so
/// a second develop costs a PNG probe.
///
/// `raw` keys and homes the caches; `src` is the render source's pixels (a
/// saved retouch master, when there is one). Until 2026-10-26 only the CLI's
/// `apply` / `auto` and the analysis flow called the two resolvers, so the
/// browser rendered an imported AI mask inert (`render::mask_raster` skips an
/// adjustment whose raster is `None`) while the manual promises it is
/// re-derived locally at develop time. Every develop surface calls this.
pub fn resolve_develop_masks(
    cfg: &crate::config::Config,
    raw: &Path,
    src: &Path,
    recipe: &mut EditRecipe,
) -> DevelopMasks {
    let ai = crate::segment::resolve_ai_masks(cfg, raw, src, recipe);
    let faces = crate::face::resolve_face_masks(cfg, raw, src, recipe);
    DevelopMasks { ai, faces }
}

/// Publish a PROGRAMMATIC develop (Analyze, web and CLI) the way a save
/// publishes one: recipe and strip record in ONE single-generation commit
/// ([`crate::store::commit_develop`]), which also retires any projection an
/// earlier build kept beside the recipe — an .xmp is written only by an
/// explicit export.
///
/// The strip rule is the web save's: the develop sits on the RECORDED
/// generated master when there is one (`ActiveWrite::DevelopOnAiPixels`),
/// else on the source (`ActiveWrite::Unknown`, the record stands); the pixel
/// link is kept. The caller runs the backup gate first, under its develop
/// lock.
pub fn commit_analyzed_develop(
    raw: &Path,
    recipe: &EditRecipe,
    sink: &dyn crate::diag::Sink,
) -> Result<()> {
    let ai_master = crate::store::recorded_pixel_source(raw).and_then(|(o, g)| g.then_some(o));
    let variants = crate::store::variants_member(
        raw,
        match &ai_master {
            Some(m) => crate::store::ActiveWrite::DevelopOnAiPixels { recipe, master: m },
            None => crate::store::ActiveWrite::Unknown,
        },
    )?;
    crate::store::commit_develop(
        raw,
        crate::store::DevelopCommit {
            recipe: Some(recipe_store_bytes(raw, recipe, sink)?),
            pixels: crate::store::CommitMember::Keep,
            variants,
        },
    )?;
    Ok(())
}

/// Why `raw`'s develop cannot be exported as an .xmp, or `None` when it can.
///
/// An .xmp is a parametric description of a camera RAW — the only kind of
/// file Lightroom / Camera Raw pair one with. A develop that sits on
/// AI-generated pixels describes those pixels, which no sidecar can
/// reproduce: exported anyway, Lightroom would apply its settings to the
/// untouched RAW and show something the user never made. Both refusals are
/// plain sentences every surface prints as they are.
pub fn xmp_export_refusal(raw: &Path, on_ai_pixels: bool) -> Option<&'static str> {
    if !crate::decode::is_raw(raw) {
        return Some("an .xmp can only be exported for a camera RAW, and this photo is not one");
    }
    if on_ai_pixels {
        return Some(
            "this develop sits on AI-generated pixels — an .xmp cannot reproduce it, so none is exported",
        );
    }
    None
}

/// The merge base an export writing to `to` starts from: the file it is about
/// to replace. Merge, never regenerate over another program's work (A11): when
/// `to` is Lightroom's own sidecar beside the RAW, its LR-only properties (the
/// camera profile / Look, PointColor, LR lens-profile data, ratings, foreign
/// namespaces) survive the export. A blank file carries nothing to merge and
/// nothing to lose; an unreadable one is a disclosure, never a silent
/// regeneration.
fn export_merge_base(to: &Path) -> (Option<(PathBuf, String)>, Vec<String>) {
    use crate::store::SidecarRead;
    match crate::store::read_sidecar_checked(to) {
        SidecarRead::Ok(t) if !t.trim().is_empty() => (Some((to.to_path_buf(), t)), Vec::new()),
        SidecarRead::Ok(_) | SidecarRead::Missing => (None, Vec::new()),
        SidecarRead::Unreadable(why) => (
            None,
            vec![format!(
                "the existing .xmp at {} could not be used as the merge base ({why}) — \
                 it is replaced by a regenerated file that carries none of its properties",
                to.display()
            )],
        ),
    }
}

/// The bytes an explicit export writes for `raw`'s develop `recipe` at `to`,
/// merged over the file already at `to` ([`export_merge_base`]), with the
/// merge note and the per-mask list of what the .xmp could not carry. Nothing
/// is written: the caller delivers the bytes ([`export_xmp_beside`], or the
/// CLI's `-o` path through [`write_xmp_at`], which builds the same way).
pub fn xmp_export_bytes(
    raw: &Path,
    recipe: &EditRecipe,
    to: &Path,
    sink: &dyn crate::diag::Sink,
) -> Result<(Vec<u8>, Option<String>, Vec<xmp::MaskLoss>)> {
    let (base, notes) = export_merge_base(to);
    let (doc, note, losses) =
        build_xmp_doc(to, recipe, base, &crate::diag::Diag::about(sink, raw), notes)?;
    Ok((doc.into_bytes(), note, losses))
}

/// What an export beside the photo delivered: the file, the merge note and
/// the per-mask losses (the surface says the loss lines; [`xmp_loss_lines`]).
pub struct XmpExport {
    pub path: PathBuf,
    pub note: Option<String>,
    pub losses: Vec<xmp::MaskLoss>,
}

/// THE export door into the photo's own folder: build the .xmp for `recipe`
/// at the moment the user asks, merged over whatever sits beside the RAW, and
/// deliver it there ([`crate::store::deliver_xmp_beside`]: an atomic claim
/// that refuses an existing file unless `overwrite`, then the answered stamp
/// so this file never comes back as "an .xmp was found").
///
/// `io::Result` so a surface keeps its `AlreadyExists` arm — the confirmation
/// before replacing Lightroom's own file. The caller checks
/// [`xmp_export_refusal`] first; this door does not know whether the develop
/// sits on AI pixels.
pub fn export_xmp_beside(
    raw: &Path,
    recipe: &EditRecipe,
    overwrite: bool,
    sink: &dyn crate::diag::Sink,
) -> std::io::Result<XmpExport> {
    let Some(to) = crate::store::xmp_beside_target(raw) else {
        return Err(std::io::Error::other(format!(
            "{} has no containing folder to export into",
            raw.display()
        )));
    };
    let (bytes, note, losses) =
        xmp_export_bytes(raw, recipe, &to, sink).map_err(|e| std::io::Error::other(format!("{e:#}")))?;
    let path = crate::store::deliver_xmp_beside(raw, &bytes, overwrite)?;
    Ok(XmpExport { path, note, losses })
}

/// What reading an .xmp the user chose brought in, and everything the read
/// has to say about it.
pub struct XmpImport {
    /// The develop, calibrated for this photo (see [`import_xmp`]). A no-op
    /// recipe means the file holds nothing this app can read.
    pub recipe: EditRecipe,
    /// The file's content tag ([`crate::store::xmp_tag`]) — what the caller
    /// records as answered once the import lands.
    pub tag: String,
    /// What the recipe's size caps cut on the way in.
    pub clamp: crate::recipe::ClampSummary,
    /// Numeric `crs:` settings that could not be parsed and were read as neutral.
    pub bad_numbers: Vec<String>,
    /// The masks the file names that did not come with it, and how many did:
    /// the `crs:` block's, so the base layer's. A manual layer's masks were
    /// never Lightroom's.
    pub mask_losses: Vec<xmp::MaskImportLoss>,
    pub imported_masks: usize,
    /// Global `crs:` settings the engine keeps but does not render.
    pub carried: Vec<String>,
    /// What placing the file's crop in this photo's frame cost, if anything.
    pub crop_note: Option<String>,
}

/// THE import door: read an .xmp the user asked for into a develop of `raw`.
///
/// The DISCLOSING reader, so an AutoShade payload's mask rasters are placed
/// into the photo's develop dir — the user asked for this file, unlike the
/// detector, which only looks ([`crate::store::external_xmp`]). Then the steps
/// the open path used to take when it adopted a sidecar, so an import renders
/// what it always rendered: the import's start (its own camera profile, else
/// the photo's fresh start), the sidecar-aware lens profile (a Lightroom lens
/// switch is obeyed), and the as-shot white-balance anchor when the file
/// carries none. A no-op read is returned unstamped, so the caller can say
/// "nothing to import" instead of landing a calibration-only develop.
pub fn import_xmp(raw: &Path, text: &str, sink: &dyn crate::diag::Sink) -> XmpImport {
    let start = fresh_canvas_start(raw, &crate::diag::Diag::about(sink, raw));
    import_xmp_onto(raw, text, &start, sink)
}

/// [`import_xmp`] with the photo's fresh start the caller already holds — the
/// desktop app estimated it when the photo opened, and an import must not
/// pay that demosaic a second time on the window's own thread.
pub fn import_xmp_onto(
    raw: &Path,
    text: &str,
    start: &CanvasStart,
    sink: &dyn crate::diag::Sink,
) -> XmpImport {
    let diag = crate::diag::Diag::about(sink, raw);
    let (mut recipe, clamp) = xmp::xmp_to_recipe_clamped_with_diag(text, &diag);
    // The base layer's, as the CLI's note and the window's open path count
    // them: the reader leaves a two-layer develop in Base focus.
    let imported_masks = recipe.masks.len();
    if !recipe.is_noop() {
        start.stamp_import(&mut recipe);
        recipe.lens_profile = fresh_lens_profile_for_sidecar(raw, Some(text));
        if recipe.as_shot_k.is_none() {
            let (k, t) = fresh_as_shot_wb(raw);
            recipe.as_shot_k = k;
            recipe.as_shot_tint = t;
        }
    }
    XmpImport {
        recipe,
        tag: crate::store::xmp_tag(text),
        clamp,
        bad_numbers: xmp::unparsable_crs_numbers(text),
        mask_losses: xmp::import_losses_for_photo(text, raw),
        imported_masks,
        carried: xmp::unmodelled_global_crs(text),
        crop_note: xmp::crop_import_note_for_photo(text, raw),
    }
}

/// Read an .xmp the user named, through the store's bounded sidecar reader. A
/// missing or unreadable file is an error that says which and why.
pub fn read_xmp_file(path: &Path) -> Result<String> {
    use crate::store::SidecarRead;
    match crate::store::read_sidecar_checked(path) {
        SidecarRead::Ok(t) => Ok(t),
        SidecarRead::Missing => anyhow::bail!("{} does not exist", path.display()),
        SidecarRead::Unreadable(why) => anyhow::bail!("could not read {} ({why})", path.display()),
    }
}

/// The develop an explicit export of `raw` describes: what this app SAVED
/// (`recipe.json`, else an older build's stored XMP), with its rasters
/// anchored and its frame migrated the way every reader of a recipe file
/// does. THE door the CLI's `export-xmp` and the web's export share, so the
/// two cannot export different things or refuse differently.
///
/// Every refusal is an error whose message is one plain sentence: not a
/// camera RAW, nothing saved (or only a neutral develop), or a develop that
/// sits on AI-generated pixels. Writes nothing: the existence probe comes
/// first, so a photo the store has never seen gets no develop dir.
pub fn saved_develop_for_xmp_export(raw: &Path) -> Result<EditRecipe> {
    if let Some(why) = xmp_export_refusal(raw, false) {
        anyhow::bail!("{why}");
    }
    let nothing = "this photo has no saved develop to export — save it first";
    if !crate::store::has_develop(raw) {
        anyhow::bail!("{nothing}");
    }
    let snap = crate::store::read_develop_snapshot(raw)?;
    let mut recipe = if let Some((text, from)) = &snap.recipe {
        let mut r: EditRecipe = serde_json::from_str(text)
            .with_context(|| format!("the saved develop {} cannot be read", from.display()))?;
        if let Some(base) = from.parent() {
            crate::store::resolve_mask_paths(&mut r, base);
        }
        migrate_recipe_coord_frame(raw, &mut r)?;
        // The mask white-balance scale, like the frame: an older build's
        // recipe.json is carried over before it is exported, so the document
        // states the numbers this build's sliders show for that develop —
        // smaller than the ones the older build would have written for it.
        convert_legacy_masks(raw, &mut r);
        r
    } else if let Some(err) = &snap.recipe_err {
        anyhow::bail!("the saved develop cannot be read ({err})");
    } else if let Some((text, _)) = &snap.store_xmp {
        let mut r = xmp::xmp_to_recipe_for_photo(text, raw);
        // The store's own .xmp is an older build's save, not a sidecar
        // handed over: carried over once, by the reader or here
        // (`xmp::carry_over_store_xmp`).
        xmp::carry_over_store_xmp(&mut r, text);
        r
    } else {
        anyhow::bail!("{nothing}");
    };
    if recipe.is_noop() {
        anyhow::bail!("the saved develop is neutral — there is nothing to export");
    }
    // Record-level, the save's own rule: a develop over a generated master
    // describes those pixels whether or not the PNG opens right now.
    let on_ai = crate::store::recorded_pixel_source(raw).is_some_and(|(_, generated)| generated);
    if let Some(why) = xmp_export_refusal(raw, on_ai) {
        anyhow::bail!("{why}");
    }
    recipe.clamp();
    Ok(recipe)
}

/// Write the XMP to an EXPLICIT path — the CLI's `-o`. Built exactly as
/// [`xmp_export_bytes`] builds (merged over the file it replaces), then
/// published.
///
/// `diag` carries BOTH halves the old `photo: Option<&Path>` parameter was
/// standing in for (R29-1): the photograph — read back out for the frame
/// aspect — and the channel its disclosures travel on.
pub fn write_xmp_at(
    out: PathBuf,
    recipe: &EditRecipe,
    diag: &crate::diag::Diag<'_>,
) -> Result<(PathBuf, Option<String>, Vec<xmp::MaskLoss>)> {
    let (base, notes) = export_merge_base(&out);
    write_xmp_doc(out, recipe, base, diag, notes)
}

/// Returns the published path and, when the merge could not run, a note naming
/// what that cost.
///
/// A base the splicer cannot account for falls back to a FRESH document rather
/// than failing the save — but that fallback DROPS exactly what the merge
/// exists to protect: the camera profile / creative `Look`, `crs:PointColor`,
/// Lightroom's own lens-profile block, foreign namespaces, the xpacket
/// wrapper. Doing it silently re-entered the A11 data loss through the back
/// door: the user saw a plain "saved" and found their Lightroom work gone the
/// next time they opened the catalog. Everywhere else in this codebase a
/// degraded result is disclosed (`render_source_checked` refuses,
/// `unparsable_crs_numbers` warns about far smaller losses); this now matches.
fn write_xmp_doc(
    out: PathBuf,
    recipe: &EditRecipe,
    merge_base: Option<(PathBuf, String)>,
    diag: &crate::diag::Diag<'_>,
    notes: Vec<String>,
) -> Result<(PathBuf, Option<String>, Vec<xmp::MaskLoss>)> {
    let (doc, note, losses) = build_xmp_doc(&out, recipe, merge_base, diag, notes)?;
    // Stage + rename, never truncate in place: `fs::write` opens the LIVE
    // sidecar with O_TRUNC, so a full disk, an interruption or a competing
    // writer left a truncated file where a valid Lightroom sidecar used to
    // be — the previous projection destroyed by the failed attempt to
    // replace it. (fs::rename replaces the destination on every platform.)
    crate::store::durable_write(&out, doc.as_bytes())
        .with_context(|| format!("publish xmp {}", out.display()))?;
    Ok((out, note, losses))
}

/// What [`build_xmp_doc`] says when the file it replaces keeps settings and
/// this develop has none for Lightroom ([`xmp::export_is_neutral`]). The window
/// says it in its own language, with its "click again to replace it"
/// (`export.rs`).
const XMP_EXPORT_IS_NEUTRAL: &str =
    "Lightroom gets no slider, curve or mask from this develop, so the slider and curve adjustments already in the .xmp are set back to neutral";

/// Would exporting `recipe` for `raw` set the settings of an .xmp already there
/// back to neutral ([`xmp::export_is_neutral`], in the frame the export writes)?
pub fn xmp_export_is_neutral(raw: &Path, recipe: &EditRecipe) -> bool {
    xmp::export_is_neutral(recipe, export_frame(recipe, Some(raw)))
}

/// The frame the geometry projection writes INTO (`xmp::FrameAspect`).
/// A base sidecar that declares its own `tiff:ImageWidth/ImageLength` still
/// wins over this — see `merge_recipe_into_xmp_in_frame`. Unreadable = no
/// frame = the loss is disclosed rather than guessed, the same tri-state
/// `migrate_recipe_coord_frame` takes on the orientation it cannot read.
///
/// R27 WIDENED THE GATE. v0.32.0 paid for this only on a rotated radial,
/// because nothing else in the projection needed an aspect. Two
/// measurements changed that: a tilted CROP is a rotated-corner encoding in
/// the source frame and cannot be written without `W/H`
/// (`P3-cropangle-model.md` §2), and EVERY geometry on a portrait capture
/// has to be turned back into the sensor frame before it is written
/// (`P1-portrait-mask-frame.md` §5). So the gate is now "does this recipe
/// carry frame coordinates at all", which is one memoised metadata read per
/// photo per process — and it is no longer "a cost for nothing".
///
/// R29 C1 widened what that PREDICATE answers rather than the gate itself: a
/// brush group is a frame coordinate now, so a brush-only recipe fetches the
/// aspect where it used to skip it. That is not incidental — `in_source_
/// frame` needs the frame to un-turn the dab stream, and without this the
/// writer would have emitted a portrait capture's brush in the display
/// frame while its `tiff:` block declared the sensor one.
///
/// W14 widened it once more, for the same reason and one field further out:
/// a QUARTER TURN is a frame fact even when the recipe holds no coordinate
/// at all. Without this a photo rotated in AutoShade and saved with nothing
/// else on it wrote a sidecar that declared no orientation, so the rotation
/// never reached Lightroom — the export half of the same law the import
/// half now reads (`render::quarter_turns_between`).
fn export_frame(recipe: &EditRecipe, photo: Option<&Path>) -> Option<xmp::FrameAspect> {
    photo
        .filter(|_| {
            crate::render::recipe_has_frame_coords(recipe)
                || recipe.straighten_deg != 0.0
                || !recipe.quarter_turns.is_multiple_of(4)
        })
        .and_then(|p| photo_frame_aspect(p, recipe.quarter_turns))
}

/// The document half of [`write_xmp_doc`]: the projection's text plus its
/// two disclosures, with nothing written. `out` is only NAMED here — the
/// regenerated-base note says which file lost what — so the same builder
/// serves the direct writer and the export door ([`xmp_export_bytes`]).
fn build_xmp_doc(
    out: &Path,
    recipe: &EditRecipe,
    merge_base: Option<(PathBuf, String)>,
    diag: &crate::diag::Diag<'_>,
    mut notes: Vec<String>,
) -> Result<(String, Option<String>, Vec<xmp::MaskLoss>)> {
    // ONE source for the photograph: the channel this write discloses on. A
    // separate `photo` parameter beside a separate attribution could disagree,
    // and the frame aspect below is decided by the same identity the warnings
    // are attributed to.
    let photo = diag.photo();
    // The same floor `write_recipe` stands on, for the same reason: this is a
    // persistence boundary, the string caps exist because `rationale` is
    // filled from an upstream failure body, and the XMP lands BESIDE THE RAW
    // in the user's library. recipe.json was protected structurally and this
    // half only by the convention that every caller clamps first.
    let mut bounded = recipe.clone();
    bounded.clamp();
    let recipe = &bounded;
    let base_path = merge_base.as_ref().map(|(p, _)| p.clone());
    let frame = export_frame(recipe, photo);
    // The export replaces a file that is there and gives Lightroom no setting
    // in return: said here, before the caller's own refusal or write, in words
    // that are true of both.
    if merge_base.is_some() && xmp::export_is_neutral(recipe, frame) {
        diag.warn(format!("{XMP_EXPORT_IS_NEUTRAL} ({})", out.display()));
    }
    let merged = merge_base.and_then(|(_, b)| {
        xmp::merge_recipe_into_xmp_in_frame_for_photo(&b, recipe, frame, photo)
    });
    // A merge that SUCCEEDED can still have losses it could not avoid (the
    // base's unrepresentable mask block giving way to the recipe's own
    // masks) — its notes ride the same channel as the regeneration note.
    let merged = merged.map(|mut o| {
        notes.append(&mut o.notes);
        (o.doc, o.losses)
    });
    if merged.is_none()
        && let Some(bp) = base_path
    {
        // The note names the file whose properties are LOST — the base — and
        // is honest about what happened to it: a base at the output path is
        // genuinely replaced by the regeneration; a base beside the RAW is
        // not touched at all, only unrepresented in the new file. "The camera
        // creative Look, LR lens-profile data" are EXAMPLES of what a
        // Lightroom base carries, not a claim about this one — a ratings-only
        // sidecar loses its ratings the same way. (Lightroom's Texture used to
        // head that list; R25 B2 models it, so a regenerated file DOES carry
        // it and naming it here would have made the disclosure false. The
        // "camera profile" went the same way in R25 B4: `crs:CameraProfile`
        // and the Transform block ride in `EditRecipe::passthrough` and are
        // rewritten by the regeneration too — the creative `Look` is a NESTED
        // element with no string spelling and is still genuinely lost, which
        // is why it is the example that stayed.)
        notes.push(if bp.as_path() == out {
            format!(
                "the existing sidecar at {} could not be merged — it was regenerated, \
                 so properties it carried (e.g. Lightroom's creative Look, \
                 LR lens-profile data) are not in the new file",
                out.display()
            )
        } else {
            format!(
                "the sidecar at {} could not be merged — the new file at {} was \
                 regenerated without the properties it carried (e.g. Lightroom's \
                 creative Look, LR lens-profile data, ratings); \
                 the sidecar itself is untouched",
                bp.display(),
                out.display()
            )
        });
    }
    // Both disclosure lines in this function travel the caller's channel and
    // carry the photograph when the caller knows one (R28 Batch-5 5c stamped
    // them; R29-1 routes them). The merge/export path had the identity all
    // along and simply did not print it, which is what made a `--jobs 3`
    // transcript unreadable.
    let note = (!notes.is_empty()).then(|| {
        let msg = notes.join("; ");
        diag.warn(msg.clone());
        // The RETURNED note is unprefixed: it travels the structured channel to
        // a caller that already knows which photo it asked about (and the GUI
        // localises it), so stamping it there would print the stem twice.
        msg
    });
    // M6a: the projection's OWN lossy edges (bitmap/muted masks skipped, extra
    // bitmap components omitted, rotation + recolour dropped) — judged by the WRITER on
    // the CLAMPED recipe, i.e. exactly the masks the document carries. The
    // import direction had four disclosure sites and the export direction had
    // none; this is that half. The caller's channel covers every CLI path from
    // here — one line, one place — the same deal the merge note above has;
    // UI/web surfaces localise the structured list they get back.
    //
    // The document and the verdicts arrive TOGETHER (R22 NIT-1): both arms
    // produce the list while emitting the mask block, so this no longer calls
    // `mask_export_losses` and builds that block a second time per save.
    let (doc, mask_losses) = match merged {
        Some(pair) => pair,
        None => xmp::recipe_to_xmp_in_frame_for_photo(recipe, frame, photo),
    };
    for line in xmp_loss_lines(recipe, &mask_losses) {
        diag.warn(line);
    }
    Ok((doc, note, mask_losses))
}

/// What a projection of `recipe` leaves behind, as the English lines a CLI or
/// web surface shows: the mask half (`losses`, the writer's own verdicts) and
/// the GLOBAL half ([`xmp::global_export_losses`] — a lens blur, fill layers,
/// spot removal, a colour field, the camera calibration). Empty = faithful.
///
/// One door for both halves: until 2026-10-26 only the GUI asked the global
/// question, so a recipe saved from the CLI or the browser dropped those
/// controls from the sidecar without a word.
pub fn xmp_loss_lines(recipe: &EditRecipe, losses: &[xmp::MaskLoss]) -> Vec<String> {
    xmp::describe_mask_losses(losses)
        .into_iter()
        .chain(xmp::describe_global_losses(&xmp::global_export_losses(recipe)))
        .collect()
}

/// The photo's own SOURCE frame — un-rotated size plus the turn that carries
/// it to the display frame — through [`source_frame_memo`]: both answers cost
/// the same metadata read, and the strip-card and batch surfaces ask per
/// recipe, not per photo. `None` for a photo whose frame cannot be read; the
/// caller discloses that rather than guessing an aspect.
///
/// **The SOURCE frame, not the display one** (R27 A7). `decode::frame_size`
/// applies the orientation and hands back what the render produces; the frame
/// a `crs:` coordinate is measured against is the one the FILE stores
/// (`P1-portrait-mask-frame.md` §1: a portrait export's mask numbers are
/// fractions of the 9504 × 6336 sensor array even though its pixels are
/// 6336 × 9504). Feeding the display dimensions here inverted the aspect for
/// every portrait capture — the projection's `s = W/H` came out as `H/W`.
///
/// `quarter_turns` is the photographer's own rotation, composed onto the EXIF
/// state, so the declared `tiff:Orientation` describes the frame this build
/// actually displays — closing the Batch-2 registration that a sidecar written
/// for a turned photo described the un-turned frame.
///
/// **This composition IS the export half of the sidecar orientation law**
/// (`render::quarter_turns_between`, which states it and cites the
/// measurement): the reader solves `compose_orientation(EXIF, quarter_turns)
/// == tiff:Orientation` for the turn, and this is the same equation run
/// forwards so the writer declares the frame the render delivers.
fn photo_frame_aspect(photo: &Path, quarter_turns: u8) -> Option<xmp::FrameAspect> {
    let ((w, h), exif) = source_frame_memo(photo)?;
    xmp::FrameAspect::from_size_turned(
        w as f64,
        h as f64,
        crate::render::compose_orientation(exif, quarter_turns),
    )
}

/// Where the .xmp for `raw` goes — the photo's central develop dir (see
/// `store`; the photo library itself stays read-only). Kept here because every
/// surface already imports it from pipeline.
pub fn xmp_target(raw: &Path) -> PathBuf {
    crate::store::xmp_target(raw)
}

/// Fold `.`/`..` LEXICALLY (no filesystem access — the target may not exist
/// yet). Shared by [`guard_readonly`] and the CLI's canonical-path equality
/// check (`-o` spelled with `dir/../` segments must still classify as the
/// canonical file). See the RootDir note inside for the drive-relative trap.
pub fn normalize_lexical(p: &Path) -> PathBuf {
    use std::path::Component;
    let mut n = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => match n.components().next_back() {
                Some(Component::Normal(_)) => {
                    n.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {
                    // The root's parent IS the root: "D:/../lib" folds to
                    // "D:/lib" exactly as the filesystem resolves it.
                    // Popping the root would yield drive-relative "D:lib",
                    // which dodges starts_with checks.
                }
                _ => n.push(".."),
            },
            Component::CurDir => {}
            other => n.push(other.as_os_str()),
        }
    }
    n
}

/// Canonicalize the deepest EXISTING ancestor, then re-attach the
/// not-yet-created tail: junction/subst/symlink aliases and case-flipped
/// spellings resolve to the true on-disk form even when the LEAF is absent.
/// Shared by [`guard_readonly`] and the CLI's canonical-path equality check.
pub fn resolve_existing_pub(p: &Path) -> PathBuf {
    let mut cur = p;
    let mut tail: Vec<&std::ffi::OsStr> = Vec::new();
    loop {
        if let Ok(mut c) = std::fs::canonicalize(cur) {
            for t in tail.iter().rev() {
                c.push(t);
            }
            return c;
        }
        match (cur.parent(), cur.file_name()) {
            (Some(par), Some(name)) if !par.as_os_str().is_empty() => {
                tail.push(name);
                cur = par;
            }
            _ => return p.to_path_buf(),
        }
    }
}

/// By default, AutoShade keeps the source library read-only. If the configured
/// Delivery folder is inside or above a photo’s folder, that delivery subtree is
/// intentionally writable; Settings warns when this removes the folder’s
/// protection. “Export .xmp beside the photo” is the separate, confirmed
/// per-photo sidecar exception.
///
/// The PROJECT's ./out and the store's own areas (the develop dirs and the
/// pixel masters, `store::own_areas_in`) are always writable, even when the
/// source itself lives there (e.g. `match` fitting a look onto a previously
/// exported preview) — the rule protects the photo LIBRARY, not our own
/// output areas. A folder that merely happens to be NAMED "out" inside the
/// library is still refused, and so is a photo folder that merely sits
/// beneath the store root.
pub fn guard_readonly(out: &Path, raw: &Path) -> Result<()> {
    guard_readonly_in(out, raw, &crate::store::store_root(), &crate::config::delivery_root())
}

/// [`guard_readonly`] over an explicit store root and delivery root, so the
/// tests can site both without touching the process-global settings.
pub(crate) fn guard_readonly_in(out: &Path, raw: &Path, store: &Path, delivery: &Path) -> Result<()> {
    use std::path::absolute;
    // Fold `.`/`..` LEXICALLY (no filesystem access — the target may not
    // exist yet): `std::path::absolute` keeps `..` segments, so a path like
    // "out/../<library>/x.tif" used to START WITH ./out for the allow-check
    // while the filesystem resolved it INTO the protected library.
    let normalize = normalize_lexical; // extracted for the CLI's same_path
    // Canonicalize the deepest EXISTING ancestor, then re-attach the
    // not-yet-created tail: a junction / subst / symlink alias or a
    // case-flipped spelling ("d:\photography" for "D:\Photography" — NTFS is
    // case-insensitive, starts_with is not) otherwise denotes the library
    // while failing every lexical comparison below. Canonical paths carry the
    // TRUE on-disk casing and resolved links, and all sides go through the
    // same lens, so the \\?\ verbatim prefix cancels out.
    let resolve_existing = resolve_existing_pub; // extracted for same_path
    let (Ok(out_abs), Ok(raw_abs)) = (absolute(out), absolute(raw)) else {
        return Ok(());
    };
    let (out_abs, raw_abs) =
        (resolve_existing(&normalize(&out_abs)), resolve_existing(&normalize(&raw_abs)));
    // The store's OWN areas, not its whole root: `AUTOSHADE_DATA_DIR` may
    // name a drive root or a library's parent, and allowing everything
    // beneath it made every photo folder there writable. A photo that itself
    // lives in one of these areas (a `match` on a pixel master) writes beside
    // it because that write lands in the same area.
    for area in crate::store::own_areas_in(store) {
        if let Ok(area) = absolute(&area)
            && out_abs.starts_with(resolve_existing(&normalize(&area)))
        {
            return Ok(());
        }
    }
    // OUR own output areas. Two entries, not one: the configured delivery
    // root (M8) and the historical `./out`, which keeps holding the pixel
    // masters an older develop already links to — a user who repoints the
    // root must not find that `match`-ing on one of those old exports is
    // suddenly refused. Both are `Destination`-trusted or literal, so no
    // planted file can widen this allowance (see `config::SETTINGS`).
    //
    // A RELATIVE area inside the photo's own folder is not ours, though
    // (2026-10-26): `./out` resolves against the current directory, so a CLI
    // run from inside the library made it a subfolder of the library and this
    // allowance wrote deliverables there. Such an area grants nothing — the
    // source-folder refusal below answers — unless the photo itself lives in
    // it (a `match` on a file already in our ./out writes beside it). A
    // Delivery folder the user CONFIGURED as an absolute path inside a photo
    // folder stays writable: that is their explicit choice, and Settings
    // warns when it lifts the folder's protection.
    let raw_dir = raw_abs.parent();
    // The relative area the write was aimed at, as configured: the refusal's
    // hint then cannot say "write to ./out" — that is the folder refused.
    let mut relative_inside = None;
    for own in [delivery.to_path_buf(), PathBuf::from(crate::config::DEFAULT_DELIVERY_ROOT)]
    {
        if let Ok(own_out) = absolute(&own) {
            let own_out = resolve_existing(&normalize(&own_out));
            let in_library = own.is_relative()
                && raw_dir.is_some_and(|d| own_out.starts_with(d))
                && !raw_abs.starts_with(&own_out);
            if out_abs.starts_with(&own_out) {
                if !in_library {
                    return Ok(());
                }
                relative_inside = Some(own.clone());
            }
        }
    }
    if let Some(raw_dir) = raw_dir
        && out_abs.starts_with(raw_dir) {
            return Err(SourceFolderRefused {
                dir: raw_dir.to_path_buf(),
                relative_inside,
                delivery: delivery.to_path_buf(),
            }
            .into());
        }
    // NEVER clobber an existing PHOTO outside our own output areas. The rule
    // above guards only the RAW's OWN folder, so a SIBLING folder of the same
    // library (D:/Photos/TripB while the RAW sits in D:/Photos/TripA) was
    // fully writable and `-o` could destroy a library photo. We cannot know
    // where the library ROOT is — there is no such setting — but we do not
    // need to: outside ./out and the store's areas (both allowed above,
    // where overwriting OUR OWN deliverables is the point), refusing to
    // replace an existing image file is stricter than any root guess and
    // needs no configuration. Writing a NEW file elsewhere stays allowed:
    // the user asked for that path, and nothing of theirs is lost.
    if is_source(&out_abs) && out_abs.exists() {
        return Err(OverwriteRefused { path: out_abs, delivery: delivery.to_path_buf() }.into());
    }
    Ok(())
}

/// [`guard_readonly`]'s refusal to replace an existing photo outside our own
/// output areas — typed, so a caller can tell it from the other refusals by
/// `downcast_ref` rather than by its English (the GUI's Normal mode words it
/// plainly). With the default delivery folder the message is the one this
/// refusal has always printed; a configured one is named instead of `./out`.
#[derive(Debug)]
pub struct OverwriteRefused {
    pub path: PathBuf,
    /// The delivery folder in force (`config::delivery_root`), as configured.
    pub delivery: PathBuf,
}

impl std::fmt::Display for OverwriteRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if is_default_delivery(&self.delivery) {
            write!(
                f,
                "refusing to overwrite the existing photo {} — outputs must not replace photos outside ./out. Pick a new name, or write to ./out (the default).",
                self.path.display()
            )
        } else {
            let root = shown_folder(&self.delivery);
            write!(
                f,
                "refusing to overwrite the existing photo {} — outputs must not replace photos outside {root} (the delivery folder). Pick a new name, or write to {root}.",
                self.path.display()
            )
        }
    }
}

impl std::error::Error for OverwriteRefused {}

fn is_default_delivery(p: &Path) -> bool {
    p == Path::new(crate::config::DEFAULT_DELIVERY_ROOT)
}

/// A folder as the hints spell it: a relative one with the `./` that says it
/// resolves against the current directory, an absolute one as it stands.
fn shown_folder(p: &Path) -> String {
    let starts_dotted = matches!(
        p.components().next(),
        Some(std::path::Component::CurDir | std::path::Component::ParentDir)
    );
    if p.is_relative() && !starts_dotted {
        format!("./{}", p.display())
    } else {
        p.display().to_string()
    }
}

/// [`guard_readonly`]'s refusal to write into the photo's own folder —
/// typed for the same reason as [`OverwriteRefused`] (the GUI's Normal mode
/// words it plainly). The message is the one this refusal has always
/// printed, except when the write was aimed at a relative delivery folder
/// (`./out`, or the one Settings configured) that resolved inside the photo's
/// folder (`relative_inside`): "write to ./out" would then name the folder
/// being refused, so the hint says why that folder landed there and what to
/// do instead. A configured delivery folder other than `./out` is the one the
/// ordinary hint names.
#[derive(Debug)]
pub struct SourceFolderRefused {
    pub dir: PathBuf,
    /// The relative delivery folder the refused path was aimed at, as
    /// configured (`out` by default), when it resolved inside the photo's
    /// folder because the current directory is that folder (or inside it).
    pub relative_inside: Option<PathBuf>,
    /// The delivery folder in force (`config::delivery_root`), as configured.
    pub delivery: PathBuf,
}

impl std::fmt::Display for SourceFolderRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "refusing to write into the source RAW's folder ({}) — the photo library is read-only. ", self.dir.display())?;
        if let Some(own) = &self.relative_inside {
            write!(
                f,
                "AutoShade was run from inside the photo's folder, so {} is a folder inside the photos. \
                 Run it from another folder, or pass -o with a folder outside the photos.",
                shown_folder(own)
            )
        } else if is_default_delivery(&self.delivery) {
            f.write_str("Write outputs to ./out (the default) instead.")
        } else {
            write!(f, "Write outputs to {} (the delivery folder) instead.", shown_folder(&self.delivery))
        }
    }
}

impl std::error::Error for SourceFolderRefused {}

#[cfg(test)]
mod visual_round_tests {
    use super::*;
    use crate::advisor::{AdvisorError, Choice, Decision, Judgement};

    fn j(score: f32) -> Judgement {
        Judgement { score, decision: Decision::Revise, critique: "c".into(), hint: None }
    }

    fn pick(candidate: bool, score: f32) -> Choice {
        Choice { prefers_candidate: candidate, winner: j(score) }
    }

    fn accept() -> Verdict {
        Verdict { decision: Decision::Accept, reasons: vec![], revised_hint: None }
    }

    /// The adopt-or-keep contract: the judge sees the held render and the
    /// candidate render in ONE look, and the candidate replaces the recipe
    /// only when the judge PREFERS it — whatever the scores say, and a tie
    /// (which the prompt resolves to the held develop) keeps it.
    ///
    /// MUTATION: adopt on `winner.score >= first_score` (the old two-score
    /// rule) and the "preferred the held one despite a high score" arm adopts.
    #[test]
    fn a_revision_replaces_the_recipe_only_when_the_judge_prefers_it() {
        let cur = EditRecipe::default();
        let revised = || Ok(EditRecipe { exposure_ev: 1.25, ..Default::default() });
        match visual_review_round("h", &cur, |_| revised(), |_| Ok(accept()), |_| Ok(pick(true, 80.0))) {
            VisualRound::Adopted { recipe, second, .. } => {
                assert_eq!(recipe.exposure_ev, 1.25, "the REVISED recipe rides out");
                assert_eq!(second.score, 80.0, "…with the judgement of the winner");
            }
            _ => panic!("a preferred candidate is adopted"),
        }
        assert!(matches!(
            visual_review_round("h", &cur, |_| revised(), |_| Ok(accept()), |_| Ok(pick(false, 95.0))),
            VisualRound::KeptHeld { held } if held.score == 95.0
        ));
        // The judge is shown the REVISED recipe as the candidate, and the
        // proposer receives the hint the judge wrote.
        let mut got = String::new();
        let mut judged = 0.0;
        let _ = visual_review_round(
            "lift shadows",
            &cur,
            |h| {
                got = h.to_string();
                revised()
            },
            |_| Ok(accept()),
            |cand| {
                judged = cand.exposure_ev;
                Ok(pick(true, 90.0))
            },
        );
        assert_eq!(got, "lift shadows");
        assert_eq!(judged, 1.25);
    }

    /// R20-S3: a revision whose SETTINGS are identical short-circuits —
    /// prose differences (rationale/confidence) must not defeat the check,
    /// and neither verify nor the choice may be paid for a no-op.
    #[test]
    fn an_identical_revision_short_circuits_without_paying_for_more_calls() {
        let cur = EditRecipe { exposure_ev: 0.5, rationale: "original prose".into(), ..Default::default() };
        let same_settings = EditRecipe {
            exposure_ev: 0.5,
            rationale: "fresh prose, same sliders".into(),
            confidence: 0.9,
            ..Default::default()
        };
        let out = visual_review_round(
            "h",
            &cur,
            |_| Ok(same_settings),
            |_| panic!("verify must not be paid for a no-op revision"),
            |_| panic!("the choice must not be paid for a no-op revision"),
        );
        assert!(matches!(out, VisualRound::Unchanged));
    }

    /// R23-4 (feedback #13), the loop's own contract: how far one analysis may
    /// iterate, and who is allowed to pay for it.
    ///
    /// Two properties the cost guardrail rests on: the DEFAULT path keeps
    /// exactly R20's single round at every strength (nothing gets more
    /// expensive because a constant moved), and the extra rounds unlock only
    /// where the user asked — deep thinking, or a committed grade.
    #[test]
    fn the_convergence_ladder_is_gated_and_ordered() {
        let at = |s: f32, think: bool| judge_convergence(GradeStrength::new(s), think);
        // Ungated: one round, whatever the band — R20's budget, unchanged.
        for s in [0.0, 0.4, 0.5, GradeStrength::DEFAULT, 0.7] {
            assert_eq!(at(s, false).1, 1, "an unasked-for round must not appear at {s}");
        }
        // The committed band buys its own depth (the user asked for a bold
        // grade, and that is what needs the iterations).
        assert_eq!(at(0.9, false), (JUDGE_TARGET_COMMITTED, 3));
        // Deep thinking buys it in the two lower bands too.
        assert_eq!(at(0.2, true), (JUDGE_TARGET_RESTRAINED, 1), "restrained stays one round");
        assert_eq!(at(GradeStrength::DEFAULT, true), (JUDGE_TARGET_BALANCED, 2));
        assert_eq!(at(0.9, true), (JUDGE_TARGET_COMMITTED, 3));
        // The targets rise with the band — a bolder develop is finished later.
        // (Read through `judge_convergence` rather than the consts directly:
        // clippy refuses a compile-time-constant assertion, and the property
        // that matters is the one the LOOP sees anyway.)
        let targets: Vec<f32> = [0.2, 0.5, 0.9].iter().map(|&s| at(s, true).0).collect();
        assert!(
            targets[0] < targets[1] && targets[1] < targets[2],
            "the ladder must be monotone: a stronger grade cannot have a LOWER bar: {targets:?}"
        );
        // …and every target sits inside judge.rs's stated rubric bands (below
        // 90 "ship as-is", above 75 "minor polish left"), or the loop would
        // either never stop or stop at a develop the rubric calls improvable.
        for t in [JUDGE_TARGET_RESTRAINED, JUDGE_TARGET_BALANCED, JUDGE_TARGET_COMMITTED] {
            assert!((75.0..=90.0).contains(&t), "{t} is outside the judge's own scale");
        }
    }

    /// The round predicate. R20's rule owns round 1 unconditionally; the target
    /// owns every round after it.
    #[test]
    fn the_round_predicate_keeps_r20s_first_round_and_then_converges() {
        let with = |score: f32, decision, hint: Option<&str>| Judgement {
            score,
            decision,
            critique: "c".into(),
            hint: hint.map(str::to_string),
        };
        let revise = |score, hint| with(score, Decision::Revise, hint);

        // Round 1 — exactly R20: a non-Accept verdict WITH an instruction.
        assert_eq!(judge_next_round(0, &revise(60.0, Some("lift")), 82.0, 2), Some("lift"));
        assert_eq!(
            judge_next_round(0, &revise(95.0, Some("lift")), 82.0, 2),
            Some("lift"),
            "the target must NOT suppress the historical first round — that would be a \
             silent behaviour change on the default path"
        );
        assert_eq!(judge_next_round(0, &revise(60.0, None), 82.0, 2), None, "no hint, no round");
        assert_eq!(
            judge_next_round(0, &with(60.0, Decision::Accept, Some("polish")), 82.0, 2),
            None,
            "an Accept's hint is advice, not a request"
        );
        assert_eq!(judge_next_round(0, &revise(60.0, Some("   ")), 82.0, 2), None, "blank hint");

        // Round 2+ — the target is the stop condition, and the cap is absolute.
        assert_eq!(judge_next_round(1, &revise(81.9, Some("more")), 82.0, 2), Some("more"));
        assert_eq!(
            judge_next_round(1, &revise(82.0, Some("more")), 82.0, 2),
            None,
            "at the target the loop stops even with budget left and a hint offered"
        );
        assert_eq!(judge_next_round(2, &revise(10.0, Some("more")), 82.0, 2), None, "cap");
        assert_eq!(judge_next_round(1, &revise(10.0, Some("more")), 82.0, 1), None, "cap");
    }

    /// The production loop's SHAPE, driven over canned score sequences with the
    /// real `visual_review_round` and the real predicate — the part that cannot
    /// be tested through `produce_recipe` without a RAW, a network and money.
    ///
    /// The three R20 decisions must survive multi-round化, and each one is a
    /// COUNT here rather than a claim: the same-settings short-circuit fires on
    /// EVERY round (not just the first), do-no-harm still ends the chain, and
    /// nothing runs at all past the round budget.
    #[test]
    fn a_multi_round_chain_converges_short_circuits_and_does_no_harm() {
        struct Run {
            rounds: usize,
            proposes: usize,
            verifies: usize,
            judges: usize,
            final_exposure: f32,
        }
        // `repeat_at`: the round on which the proposer returns the CURRENT
        // recipe's settings verbatim (the R20-3 short-circuit case).
        let drive = |scores: &[f32], strength: f32, think: bool, repeat_at: Option<usize>| -> Run {
            let (target, cap) = judge_convergence(GradeStrength::new(strength), think);
            let judged = |i: usize| Judgement {
                score: scores[i.min(scores.len() - 1)],
                decision: Decision::Revise,
                critique: "c".into(),
                hint: Some("keep going".into()),
            };
            let (mut proposes, mut verifies, mut judges) = (0usize, 0usize, 0usize);
            let mut recipe = EditRecipe::default();
            let mut current = judged(0);
            let mut rounds = 0usize;
            while let Some(hint) = judge_next_round(rounds, &current, target, cap) {
                assert_eq!(hint, "keep going");
                let next_round = rounds + 1;
                let outcome = visual_review_round(
                    hint,
                    &recipe,
                    |_| {
                        proposes += 1;
                        Ok(if repeat_at == Some(next_round) {
                            // Same SETTINGS, fresh prose — the shape the
                            // short-circuit exists to catch.
                            EditRecipe { rationale: "new words".into(), ..recipe.clone() }
                        } else {
                            EditRecipe { exposure_ev: next_round as f32 * 0.25, ..Default::default() }
                        })
                    },
                    |_| {
                        verifies += 1;
                        Ok(accept())
                    },
                    |_| {
                        judges += 1;
                        let next = judged(next_round);
                        // Shown both, the judge prefers the candidate exactly
                        // when it reads better than the held develop.
                        Ok(if next.score > current.score {
                            Choice { prefers_candidate: true, winner: next }
                        } else {
                            Choice { prefers_candidate: false, winner: current.clone() }
                        })
                    },
                );
                rounds += 1;
                match outcome {
                    VisualRound::Adopted { recipe: r2, second, .. } => {
                        recipe = *r2;
                        current = second;
                    }
                    _ => break,
                }
            }
            Run {
                rounds,
                proposes,
                verifies,
                judges,
                final_exposure: recipe.exposure_ev,
            }
        };

        // Default path (balanced, no深度): ONE round, exactly as R20 shipped —
        // the score sequence would happily support three.
        let r = drive(&[60.0, 70.0, 80.0, 90.0], GradeStrength::DEFAULT, false, None);
        assert_eq!((r.rounds, r.proposes, r.verifies, r.judges), (1, 1, 1, 1));

        // Deep + committed: iterate to the cap while the score stays under the
        // target, adopting each improvement.
        let r = drive(&[60.0, 70.0, 80.0, 86.0], 0.9, true, None);
        assert_eq!((r.rounds, r.proposes, r.verifies, r.judges), (3, 3, 3, 3));
        assert_eq!(r.final_exposure, 0.75, "the last adopted candidate is the one kept");

        // …and it STOPS the moment the target is met, budget unspent.
        let r = drive(&[60.0, 92.0, 95.0, 99.0], 0.9, true, None);
        assert_eq!(
            (r.rounds, r.proposes, r.judges),
            (1, 1, 1),
            "92 clears the 88 target — a second round would be paid for nothing"
        );

        // R20 定案 3, per ROUND: the model repeating itself on round 2 must not
        // buy a verify or a re-judge, and must end the chain.
        let r = drive(&[60.0, 70.0, 80.0, 90.0], 0.9, true, Some(2));
        assert_eq!(
            (r.rounds, r.proposes, r.verifies, r.judges),
            (2, 2, 1, 1),
            "the second round proposed and short-circuited: 2 proposals, but only the \
             FIRST round's verify + re-judge were paid for"
        );

        // R20 定案 2, do-no-harm: a candidate the judge does not prefer ends
        // the chain and keeps the reviewed recipe (exposure stays at the
        // previous round's value).
        let r = drive(&[60.0, 70.0, 55.0, 99.0], 0.9, true, None);
        assert_eq!((r.rounds, r.proposes, r.judges), (2, 2, 2));
        assert_eq!(r.final_exposure, 0.25, "the losing candidate must not survive");
    }

    /// The cost guardrail the consensus called for by name: the unattended
    /// surfaces cannot think, and cannot be made to by a default.
    ///
    /// `produce_recipe` calls the proposer BEFORE any judge gate
    /// (`openai.propose_planned(...)`, unconditional), so `judge: false` alone
    /// does not protect batch or eval from a thinking envelope — only the
    /// request they build does. Both build it here.
    #[test]
    fn the_unattended_surfaces_can_never_think() {
        assert!(!GradeRequest::default().think, "the struct default is the batch default");
        assert!(
            !GradeRequest::with_style(0.3).think,
            "`batch` builds its request through with_style — it has no way to reach the flag"
        );
        // eval's own literal (eval.rs): the calibration point plus struct defaults.
        let eval_req = GradeRequest {
            strength: GradeStrength::calibrated(),
            ..Default::default()
        };
        assert!(!eval_req.think, "eval must keep measuring the BARE proposal");
        assert_eq!(eval_req.strength.get(), GradeStrength::CALIBRATED);
        // And the judge loop cannot iterate for them either: eval/batch pass
        // judge=false, but even if that changed, the ungated cap is 1.
        assert_eq!(judge_convergence(eval_req.strength, eval_req.think).1, 1);
    }

    #[test]
    fn every_failure_keeps_the_reviewed_recipe() {
        let cur = EditRecipe::default();
        // Distinct settings, so the no-op short-circuit never masks the
        // failure arms under test.
        let changed = || Ok(EditRecipe { exposure_ev: 0.5, ..Default::default() });
        let boom = || AdvisorError::Transport("boom".into());
        assert!(matches!(
            visual_review_round("h", &cur, |_| Err(boom()), |_| Ok(accept()), |_| Ok(pick(true, 99.0))),
            VisualRound::RoundFailed { .. }
        ));
        assert!(matches!(
            visual_review_round("h", &cur, |_| changed(), |_| Err(boom()), |_| Ok(pick(true, 99.0))),
            VisualRound::RoundFailed { .. }
        ));
        // A revision that cannot be RE-JUDGED is discarded, not gambled on —
        // its own arm, so the disclosure can say the revision existed.
        assert!(matches!(
            visual_review_round("h", &cur, |_| changed(), |_| Ok(accept()), |_| Err(boom())),
            VisualRound::RejudgeFailed { .. }
        ));
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    #[test]
    fn refine_keeps_what_the_ai_schema_cannot_return() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        // The photographer's edit: an AI-selected sky (bitmap, with recolour
        // gains), a hand-drawn radial, and manual lens corrections.
        let base = EditRecipe {
            masks: vec![
                LocalAdjustment {
                    mask: MaskGeometry::Bitmap { path: "mask-sky.png".into() },
                    color_gains: Some([1.2, 1.0, 0.8]),
                    exposure_ev: -0.5,
                    ..Default::default()
                },
                LocalAdjustment {
                    mask: MaskGeometry::Radial {
                        top: 0.2, left: 0.2, bottom: 0.8, right: 0.8,
                        feather: 0.5, roundness: 0.0, flipped: false, angle: 0.0,
                        midpoint: 50.0, mask_version: 2,
                    },
                    ..Default::default()
                },
            ],
            lens_distortion: -8.0,
            lens_vignette: 30.0,
            lens_vignette_mid: 40.0,
            lens_profile: crate::recipe::LensProfile {
                distortion: vec![1.0, 1.001, 1.002],
                distortion_on: false, // the user's UNSAVED toggle-off
                ..Default::default()
            },
            ..Default::default()
        };
        // What the model can return: parametric masks only, lens fields absent
        // from the schema so they deserialize to their defaults.
        let mut proposed = EditRecipe {
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::Linear {
                    zero_x: 0.5, zero_y: 0.0, full_x: 0.5, full_y: 0.4,
                },
                ..Default::default()
            }],
            ..Default::default()
        };
        carry_over_unrepresentable(&mut proposed, &base, Opinions::default(), None);
        assert_eq!(proposed.masks.len(), 2, "the bitmap mask must survive Refine");
        // (the lens assertions below are the SILENT half of this test: with no
        // opinion stated, every manual correction is still carried back)
        let MaskGeometry::Bitmap { path } = &proposed.masks[0].mask else {
            panic!("the carried mask must come first, got {:?}", proposed.masks[0].mask)
        };
        assert_eq!(path, "mask-sky.png");
        assert_eq!(proposed.masks[0].color_gains, Some([1.2, 1.0, 0.8]), "gains too");
        assert_eq!(proposed.lens_distortion, -8.0, "manual lens correction kept");
        assert_eq!(proposed.lens_vignette, 30.0);
        assert_eq!(proposed.lens_vignette_mid, 40.0);
        assert_eq!(
            proposed.lens_profile, base.lens_profile,
            "the profile (with the user's unsaved toggles) must survive Refine"
        );
        // A STRIPPED-SENTINEL base (Default profile) must NOT overwrite the
        // stamped profile with emptiness.
        let mut stamped = EditRecipe::default();
        stamped.lens_profile.vignette = vec![1.0, 0.9];
        stamped.lens_profile.vignette_on = true;
        carry_over_unrepresentable(&mut stamped, &EditRecipe::default(), Opinions::default(), None);
        assert!(stamped.lens_profile.vignette_on, "sentinel base leaves the stamp alone");
        assert!(!stamped.lens_profile.vignette.is_empty());
        // The model's own proposal is still there, after the carried one.
        assert!(matches!(proposed.masks[1].mask, MaskGeometry::Linear { .. }));
    }

    /// v1.5.0: a companion's EXPLICIT zero survives a Refine with the
    /// companion. The list has no `crs:` key, so the sieve in
    /// `carried_effects_survive_a_refine` cannot reach it — and without it a
    /// Detail the photographer set to 0 would come home as "absent" and render
    /// at Lightroom's 25.
    #[test]
    fn explicit_zeros_survive_a_refine() {
        let mut base = EditRecipe { sharpening: 60.0, ..Default::default() };
        base.set_resolved("sharpen_detail", 0.0);
        assert_eq!(base.resolved("sharpen_detail"), 0.0, "premise: the base holds a real 0");
        let mut refined = EditRecipe { sharpening: 40.0, ..Default::default() };
        assert_eq!(refined.resolved("sharpen_detail"), 25.0, "premise: a response cannot say it");
        carry_over_unrepresentable(&mut refined, &base, Opinions::default(), None);
        assert_eq!(refined.explicit_zero, vec!["sharpen_detail".to_string()]);
        assert_eq!(refined.resolved("sharpen_detail"), 0.0);
        assert_eq!(refined.sharpening, 40.0, "the response's own amount still stands");
    }

    /// v1.5.0, THE ERA RULE: a Refine is no more current than its base. The
    /// advisor stamps every response `SCHEMA_ERA`, but the engine-only values
    /// the carry copies are the base's — on a v1.4 (era-1) base, the serde
    /// defaults of a parametric curve it never had. Stamped current, the
    /// merge would own the parametric keys at those defaults and strip the
    /// photographer's Lightroom curve on the next save; this runs that save.
    ///
    /// MUTATION THIS CATCHES: the `min` line deleted (the refined recipe keeps
    /// the response's stamp, and the sidecar's curve is gone).
    #[test]
    fn a_refine_is_no_more_current_than_its_base() {
        let doc = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
                   \x20<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
                   \x20 <rdf:Description rdf:about=\"\"\n\
                   \x20   xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"\n\
                   \x20   crs:ProcessVersion=\"15.4\"\n\
                   \x20   crs:ParametricShadows=\"0\"\n\
                   \x20   crs:ParametricDarks=\"+40\"\n\
                   \x20   crs:ParametricLights=\"0\"\n\
                   \x20   crs:ParametricHighlights=\"0\"\n\
                   \x20   crs:ParametricShadowSplit=\"25\"\n\
                   \x20   crs:ParametricMidtoneSplit=\"50\"\n\
                   \x20   crs:ParametricHighlightSplit=\"75\"\n\
                   \x20   crs:HasSettings=\"True\"/>\n\
                   \x20</rdf:RDF>\n\
                   </x:xmpmeta>\n";
        // The v1.4 recipe.json beside that sidecar: stamped era 1, and so
        // holding no parametric curve at all.
        let base = EditRecipe { schema_era: 1, exposure_ev: 0.2, ..Default::default() };
        let mut refined = EditRecipe { exposure_ev: 0.5, ..Default::default() };
        assert_eq!(refined.schema_era, crate::recipe::SCHEMA_ERA, "premise: a response is stamped current");
        carry_over_unrepresentable(&mut refined, &base, Opinions::default(), None);
        assert_eq!(refined.schema_era, 1, "the carried defaults are a v1.4 recipe's");
        let out = crate::xmp::merge_recipe_into_xmp(doc, &refined).expect("mergeable");
        assert!(out.doc.contains("crs:ParametricDarks=\"+40\""), "the refine's save deleted the curve: {}", out.doc);
        assert_eq!(refined.exposure_ev, 0.5, "…and the refine itself stands");
        // A current base leaves a current response current.
        let mut fresh = EditRecipe { exposure_ev: 0.5, ..Default::default() };
        carry_over_unrepresentable(&mut fresh, &EditRecipe::default(), Opinions::default(), None);
        assert_eq!(fresh.schema_era, crate::recipe::SCHEMA_ERA);
    }

    /// The `crs:`-less engine carriers survive a refine (2026-10-13). They are
    /// the rows `carried_effects_survive_a_refine` leaves to tests of their
    /// own: no sidecar property, nothing re-stamps them per photo, and the
    /// response schema never names them — the refine's carry-over is their
    /// only way home. Until this test the imported spot removals and the
    /// generative-fill layers had no carry line at all, and an AI refine
    /// deleted them from the card.
    ///
    /// MUTATION: delete any one of the carry lines for `retouch`,
    /// `pixel_layers`, `colour_field`, `lens_blur`, `base_layer` or
    /// `manual_layer` and this names it.
    #[test]
    fn every_crs_less_engine_carrier_survives_a_refine() {
        use crate::advisor::catalogue::{Shape, RECIPE_CONTROLS};
        let all: Vec<&str> = RECIPE_CONTROLS
            .iter()
            .filter(|c| c.engine_only && c.shape == Shape::EngineCarrier && !c.crs.is_owned())
            .map(|c| c.name)
            .collect();
        // The whole class, so a new row fails here until it is placed. Four
        // have a way home of their own: `lens_profile` (honouring the
        // proposal's opinion), `upright_transform` and `explicit_zero` each
        // have a carry line above, and `base_curve` is re-stamped by
        // `produce_recipe` for every photo. The other four are probed below.
        // v1.17.0 moved `look` out: the writer emits `<crs:Look>`, so it is
        // an owned row now and `carried_effects_survive_a_refine` probes it.
        assert_eq!(
            all,
            [
                "upright_transform",
                "explicit_zero",
                "base_curve",
                "lens_profile",
                "retouch",
                "pixel_layers",
                "lens_blur",
                "colour_field",
                "modules",
                // v1.19.4: the nested layer of a two-layer develop, in either
                // spelling; probed below, one base per spelling.
                "base_layer",
                "manual_layer"
            ],
            "a new crs-less carrier needs a carry line and a probe value here"
        );
        let rows = ["retouch", "pixel_layers", "lens_blur", "colour_field", "modules"];
        let base = EditRecipe {
            retouch: vec![crate::retouch::RetouchArea::default()],
            pixel_layers: vec![crate::render::PixelLayer { path: "layer.png".into(), ..Default::default() }],
            lens_blur: Some(crate::render::LensBlur { depth_map: "depth.png".into(), ..Default::default() }),
            colour_field: Some(crate::recipe::ColourField::default()),
            modules: vec![crate::custom::applied::Applied::new(crate::custom::tests::glow("probe"))],
            ..Default::default()
        };
        let field = |r: &EditRecipe, name: &str| serde_json::to_value(r).ok().and_then(|v| v.get(name).cloned());
        let neutral = EditRecipe::default();
        let mut proposed = EditRecipe { exposure_ev: 0.4, ..Default::default() };
        carry_over_unrepresentable(&mut proposed, &base, Opinions::default(), None);
        for name in rows {
            assert_ne!(field(&base, name), field(&neutral, name), "{name}: the probe must move the field");
            assert_eq!(field(&proposed, name), field(&base, name), "{name}: a refine dropped it");
        }
        let layer = || Some(Box::new(EditRecipe { saturation: -100.0, ..Default::default() }));
        for (name, base) in [
            ("base_layer", EditRecipe { base_layer: layer(), ..Default::default() }),
            ("manual_layer", EditRecipe { manual_layer: layer(), ..Default::default() }),
        ] {
            let mut proposed = EditRecipe { exposure_ev: 0.4, ..Default::default() };
            carry_over_unrepresentable(&mut proposed, &base, Opinions::default(), None);
            assert_ne!(field(&base, name), field(&neutral, name), "{name}: the probe must move the field");
            assert_eq!(field(&proposed, name), field(&base, name), "{name}: a refine dropped it");
            assert_eq!(proposed.exposure_ev, 0.4, "{name}: …and the refine itself stands");
        }
    }

    /// R25 B2: every `Tier::CarriedOnly` global survives a Refine.
    ///
    /// These are the one class of recipe value with NO other way back: the
    /// schema never asks the model for them (they are `engine_only`), and
    /// unlike `base_curve` / `lens_profile` / the WB anchor nothing re-stamps
    /// them per photo. Since B2 also made the XMP writer OWN their keys, the
    /// merge strips them from the Lightroom sidecar before rewriting — so a
    /// dropped value is not "the app forgot", it is the photographer's own
    /// grain and post-crop vignette deleted from the file beside their RAW.
    ///
    /// The field list is re-derived from the registry through serde, not
    /// transcribed: the B3/B4 batches add more CarriedOnly rows, and this
    /// fails on the first one that `carry_over_unrepresentable` does not copy.
    #[test]
    fn carried_effects_survive_a_refine() {
        use crate::advisor::catalogue::{Shape, RECIPE_CONTROLS};
        // The CarriedOnly rows, PLUS the two engine-only rows that render
        // (`ca_r`/`ca_b`, R25 B3). The derivation cannot reach those from the
        // tier — they are `Rendered` — but they are in exactly the same
        // position: the schema never asks for them, so this block is their
        // only way home. Naming them here keeps the pair from being the one
        // field the widening test cannot see.
        //
        // R25 B4 widened the SIEVE, not just the list: the filter is now every
        // tier that renders nothing (`CarriedOnly` ∪ `PassThrough`) rather than
        // the one tier B2 happened to create. `passthrough` is the case that
        // proves the point — it is not `CarriedOnly`, it is exactly as
        // un-restatable, and a `CarriedOnly`-only sieve would have let B4 ship
        // with no carry line and no test to say so.
        //
        // v1.5.0 widened it to the law itself — every ENGINE-ONLY row with a
        // sidecar property of its own — because rendering is not what decides
        // the way home. The eight Detail axes started rendering and left
        // `CarriedOnly`; a tier sieve would have dropped them from this test
        // while nothing about their carry changed. The rows without a `crs:`
        // key are re-stamped per photo (the calibration, the era stamps) or
        // have tests of their own (`colour_field`, `explicit_zero` below).
        let carried: Vec<&str> = RECIPE_CONTROLS
            .iter()
            .filter(|c| c.engine_only && c.crs.is_owned())
            .map(|c| c.name)
            .collect();
        assert!(
            carried.contains(&"sharpen_detail") && carried.contains(&"color_nr"),
            "premise: the rendered Detail axes must reach this sieve"
        );
        assert!(carried.len() > 9, "premise: B3 widened the tier past B2's nine");
        assert!(
            carried.contains(&"passthrough"),
            "premise: the B4 PassThrough row must reach this sieve, or the widening was cosmetic"
        );
        for pair in ["ca_r", "ca_b"] {
            assert!(carried.contains(&pair), "the rendered-but-engine-only pair must be probed");
        }
        // A base holding a non-neutral value for every one of them, built
        // through serde so a renamed field cannot slip past. Probed BY SHAPE:
        // B3 put a `Shape::Bool` on the list (`auto_lateral_ca`), and 3.0 is
        // not a value a bool deserialises from.
        let neutral = EditRecipe::default();
        let mut json = serde_json::to_value(&neutral).expect("recipe serialises");
        for name in &carried {
            let shape = RECIPE_CONTROLS
                .iter()
                .find(|c| c.name == *name)
                .map(|c| c.shape)
                .expect("a registry row");
            json[*name] = match shape {
                Shape::Bool => serde_json::json!(true),
                // v1.5.0's carrier is a LIST of swatches, which neither the map
                // below nor `3.0` deserialises into: one swatch with a shift.
                Shape::EngineCarrier if *name == "point_colors" => {
                    serde_json::json!([{ "src_hue": 1.0, "src_sat": 0.5, "src_lum": 0.5, "hue_shift": 0.3 }])
                }
                // v1.17.0's owned Look is a STRUCT: Lightroom's own name for
                // the canvas Look, on the profile it was built for.
                Shape::EngineCarrier if *name == "look" => serde_json::json!({
                    "name": "Adobe Color",
                    "amount": 1.0,
                    "base_profile": "Adobe Standard"
                }),
                // v1.5.0 F7's row is a NAME, and `3.0` is not one. A real
                // Lightroom spelling, because the value rides to the sidecar
                // verbatim and a placeholder would not show that.
                Shape::Text => serde_json::json!("Adobe Standard"),
                // B4's row is a key → verbatim-string MAP, and `3.0` is not a
                // value it deserialises from. One real Lightroom spelling,
                // first-hand from the reference sidecars — an Upright key
                // since v1.5.0 F6, because the Perspective one this used to
                // read is an OWNED control now and would have taught a reader
                // the wrong half of the line.
                Shape::EngineCarrier => {
                    serde_json::json!({ "UprightFocalLength35mm": "15.491801514" })
                }
                _ => serde_json::json!(3.0),
            };
        }
        let mut base: EditRecipe =
            serde_json::from_value(json).expect("the probe values are in range");
        base.clamp();
        // Read through SERDE, not through `global_value`: the latter answers
        // for the scalar shapes, and B4's carrier is a map. Comparing the
        // serialised value covers every shape the sieve can ever hand us — and
        // it is the same "against the DEFAULT, never against zero" rule
        // `global_value` was serving here (de-fringe's neutral is Adobe's own
        // 30/70/40/60, so "moved" cannot mean "non-zero").
        let field = |r: &EditRecipe, name: &str| {
            serde_json::to_value(r).ok().and_then(|v| v.get(name).cloned())
        };
        for name in &carried {
            assert!(
                field(&base, name).is_some(),
                "{name}: the registry names a field serde cannot see"
            );
            assert_ne!(
                field(&base, name),
                field(&neutral, name),
                "{name}: the probe must actually move the control"
            );
        }
        // What the model returns: a fresh recipe with no such fields at all.
        let mut proposed = EditRecipe { exposure_ev: 0.4, ..Default::default() };
        carry_over_unrepresentable(&mut proposed, &base, Opinions::default(), None);
        for name in &carried {
            assert_eq!(
                field(&proposed, name),
                field(&base, name),
                "{name}: a Refine deleted a carried value the model was never asked for"
            );
        }
        assert_eq!(proposed.exposure_ev, 0.4, "…without undoing the refine itself");
    }

    /// 2026-10-21: every NULLABLE control — the lens trio and the twenty-five
    /// unlocked rows — is carried from the base exactly where the model said
    /// nothing, and is the model's answer exactly where it spoke. Derived from
    /// the registry, so a row unlocked later without a carry line fails here.
    ///
    /// MUTATION THIS KILLS: drop one `carry_unless_stated!` line (the base's
    /// value is lost on null), or make one unconditional again (the model's
    /// answer is overwritten).
    #[test]
    fn an_unlocked_control_is_carried_only_where_the_model_said_nothing() {
        use crate::advisor::catalogue::{global_control, nullable_controls, Shape};
        let nullable = nullable_controls();
        assert!(nullable.len() >= 28, "premise: the unlocking happened: {nullable:?}");
        let neutral = EditRecipe::default();
        let field = |r: &EditRecipe, name: &str| serde_json::to_value(r).ok().and_then(|v| v.get(name).cloned());
        // A base with a non-neutral value in every nullable field.
        let mut json = serde_json::to_value(&neutral).expect("recipe serialises");
        for name in &nullable {
            let shape = global_control(name).map(|c| c.shape).expect("a registry row");
            json[*name] = match shape {
                Shape::NullableBool => serde_json::json!(true),
                _ => serde_json::json!(3.0),
            };
        }
        let mut base: EditRecipe = serde_json::from_value(json).expect("the probes are in range");
        base.clamp();
        for name in &nullable {
            assert_ne!(field(&base, name), field(&neutral, name), "{name}: the probe must move the control");
        }
        // Nothing stated: every base value rides.
        let mut silent = EditRecipe { exposure_ev: 0.4, ..Default::default() };
        carry_over_unrepresentable(&mut silent, &base, Opinions::default(), None);
        for name in &nullable {
            assert_eq!(field(&silent, name), field(&base, name), "{name}: a null answer lost the photographer's value");
        }
        // Everything stated (at the neutral): the model's answer stands.
        let all = nullable.iter().fold(Opinions::default(), |o, n| o.with(n));
        let mut spoken = EditRecipe::default();
        carry_over_unrepresentable(&mut spoken, &base, all, None);
        for name in &nullable {
            assert_eq!(field(&spoken, name), field(&neutral, name), "{name}: a stated value was overwritten by the base");
        }
    }

    /// R23-1b: the lens trio is IN the strict schema now, so the carry-over
    /// stopped being unconditional — and both halves of that have to hold at
    /// once, which is exactly what made the change a trap.
    ///
    /// A silent overwrite (the old code) makes the schema addition a no-op on
    /// the Refine path: the model states a correction and it is discarded
    /// before the recipe is saved. Dropping the overwrite entirely re-opens the
    /// bug it was written for: the model says nothing (null, or no such field
    /// at all) and the photographer's hand-dialled correction defaults to 0,
    /// silently re-warping the frame.
    #[test]
    fn a_refine_keeps_the_lens_values_the_model_did_not_speak_about() {
        let base = EditRecipe {
            lens_distortion: -8.0,
            lens_vignette: 30.0,
            lens_vignette_mid: 40.0,
            ..Default::default()
        };
        // The model answered on distortion only; the two vignette fields came
        // back null, which `take_lens_opinion` turned into the engine defaults.
        let stated = Opinions::default().with("lens_distortion");
        let mut proposed =
            EditRecipe { lens_distortion: 12.0, lens_vignette: 0.0, lens_vignette_mid: 50.0, ..Default::default() };
        carry_over_unrepresentable(&mut proposed, &base, stated, None);
        assert_eq!(proposed.lens_distortion, 12.0, "a STATED correction is the model's answer");
        assert_eq!(proposed.lens_vignette, 30.0, "an unstated one keeps the photographer's");
        assert_eq!(proposed.lens_vignette_mid, 40.0);

        // The zero that MEANS zero: the model stated 0, which the catalogue
        // tells it is "clear the manual correction". Indistinguishable from a
        // null without the opinion flag — this is why the flag exists.
        let mut clearing = EditRecipe::default();
        carry_over_unrepresentable(
            &mut clearing,
            &base,
            Opinions::default().with("lens_distortion").with("lens_vignette").with("lens_vignette_mid"),
            None,
        );
        assert_eq!(
            (clearing.lens_distortion, clearing.lens_vignette, clearing.lens_vignette_mid),
            (0.0, 0.0, 50.0),
            "an explicit zero must not be read as 'no opinion'"
        );
    }

    /// R23-1b: a RADIAL mask's rotation entered the schema, so a refine must
    /// return the model's angle instead of having the base's re-imposed on it —
    /// and an angle is no longer a reason to treat the mask as state-bearing
    /// (which used to drag its whole geometry back).
    #[test]
    fn a_refine_takes_the_models_radial_rotation() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let radial = |angle: f32, top: f32| MaskGeometry::Radial {
            top,
            left: 0.2,
            bottom: 0.8,
            right: 0.8,
            feather: 0.5,
            roundness: 0.0,
            flipped: false,
            angle,
            midpoint: 50.0,
            mask_version: 2,
        };
        let base = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject".into(),
                mask: radial(15.0, 0.2),
                ..Default::default()
            }],
            ..Default::default()
        };
        // The model rotated it further AND moved the top edge.
        let mut proposed = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject".into(),
                mask: radial(-40.0, 0.35),
                ..Default::default()
            }],
            ..Default::default()
        };
        carry_over_unrepresentable(&mut proposed, &base, Opinions::default(), None);
        assert_eq!(
            proposed.masks[0].mask,
            radial(-40.0, 0.35),
            "the rotation is the model's to set now — the whole geometry is its answer"
        );
        assert_eq!(proposed.masks.len(), 1, "a rotated ellipse is not 'unrepresentable' any more");
    }

    /// R27 L-09 (user ruling 2026-08-19 =「修」). `crs:Midpoint` and
    /// `crs:Version` are carried-only: the AI schema cannot ask for them, so
    /// every Refine used to hand back 50 / 2 and the next save wrote those
    /// numbers into the photographer's sidecar over whatever Lightroom had
    /// said. The library happens to hold no non-default Midpoint, which is why
    /// it was registered rather than fixed — a zero-instance defect is still a
    /// defect, and the fixture here is the instance.
    ///
    /// The SECOND half is the conservatism the ruling asked for: nothing but
    /// those two fields moves. The model's own answer for the rest of the
    /// geometry — a rotation, a re-drawn box — must survive untouched, or this
    /// pass would have quietly become the wholesale revert R25 declined to
    /// widen into.
    ///
    /// MUTATION THIS CATCHES: delete the `carry_radial_carried_attributes`
    /// call and the first pair of asserts fails at 50 / 2 (the pre-R27 state);
    /// copy the whole `original.mask` instead of the two fields and the angle
    /// assert fails, because the model's rotation would be thrown away.
    #[test]
    fn a_refine_keeps_the_photographers_radial_midpoint() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let radial = |angle: f32, midpoint: f32, mask_version: u32| MaskGeometry::Radial {
            top: 0.2,
            left: 0.2,
            bottom: 0.8,
            right: 0.8,
            feather: 0.5,
            roundness: 0.0,
            flipped: false,
            angle,
            midpoint,
            mask_version,
        };
        // An imported Lightroom radial whose Midpoint the photographer moved.
        let base = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject".into(),
                mask: radial(15.0, 30.0, 3),
                ..Default::default()
            }],
            ..Default::default()
        };
        // What the model returns: the same mask by name, re-rotated, with the
        // two fields at the defaults its schema forces on them.
        let mut proposed = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject".into(),
                mask: radial(-40.0, 50.0, 2),
                exposure_ev: 0.3,
                ..Default::default()
            }],
            ..Default::default()
        };
        carry_over_unrepresentable(&mut proposed, &base, Opinions::default(), None);
        let MaskGeometry::Radial { midpoint, mask_version, angle, top, .. } = proposed.masks[0].mask
        else {
            panic!("expected a radial, got {:?}", proposed.masks[0].mask);
        };
        assert_eq!(midpoint, 30.0, "the photographer's Midpoint must survive a Refine");
        assert_eq!(mask_version, 3, "…and so must Lightroom's own geometry version");
        assert_eq!(angle, -40.0, "but the model's rotation is still the model's answer");
        assert_eq!(top, 0.2, "and nothing else in the geometry moved");
        assert_eq!(proposed.masks[0].exposure_ev, 0.3, "nor anything else in the adjustment");

        // A response that renamed the mask (or sent back two answering to the
        // same name) is not identifiable, so nothing is copied onto a shape
        // that may not be the same shape.
        let mut renamed = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject 2".into(),
                mask: radial(-40.0, 50.0, 2),
                ..Default::default()
            }],
            ..Default::default()
        };
        carry_over_unrepresentable(&mut renamed, &base, Opinions::default(), None);
        let MaskGeometry::Radial { midpoint, .. } = renamed.masks[0].mask else {
            panic!("expected a radial")
        };
        assert_eq!(midpoint, 50.0, "an unmatched name carries nothing");
    }

    #[test]
    fn guard_refuses_to_overwrite_a_photo_in_a_sibling_library_folder() {
        let base = std::env::temp_dir().join(format!("autoshade-guard-sibling-{}", std::process::id()));
        let (a, b) = (base.join("TripA"), base.join("TripB"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let raw = a.join("DSC1.arw");
        let victim = b.join("DSC2.jpg");
        std::fs::write(&raw, b"raw").unwrap();
        std::fs::write(&victim, b"an existing library photo").unwrap();
        // The pre-existing rule (same folder) still holds ...
        assert!(guard_readonly(&a.join("out.tif"), &raw).is_err(), "own folder");
        // ... and a SIBLING folder's existing photo is now protected too.
        assert!(guard_readonly(&victim, &raw).is_err(), "sibling photo must be refused");
        // A NEW file in that sibling folder stays allowed — nothing is lost.
        assert!(guard_readonly(&b.join("brand-new.tif"), &raw).is_ok(), "new file allowed");
        // A non-photo file is not ours to protect.
        let notes = b.join("notes.txt");
        std::fs::write(&notes, b"x").unwrap();
        assert!(guard_readonly(&notes, &raw).is_ok(), "non-photo allowed");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The export merges over the file it replaces: Lightroom's own sidecar
    /// beside the RAW keeps what this app does not model, and our settings
    /// replace theirs rather than doubling them. Exporting writes nothing into
    /// the store but the answered stamp.
    #[test]
    fn the_export_merges_over_the_lightroom_sidecar_it_replaces() {
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-xmp-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_xmp_merge.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        // Lightroom's sidecar beside the RAW, carrying a property we do not
        // model (PointColor) — the exact thing regeneration used to destroy.
        let lr = dir.join("_pipe_xmp_merge.xmp");
        std::fs::write(
            &lr,
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
             <rdf:Description rdf:about=\"\"\n    \
             xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"\n    \
             crs:PointColor=\"0\"\n    crs:Exposure2012=\"+1.00\"\n    \
             crs:HasSettings=\"True\">\n  </rdf:Description>\n \
             </rdf:RDF>\n</x:xmpmeta>\n",
        )
        .unwrap();
        let r = EditRecipe { exposure_ev: 0.75, ..Default::default() };
        let x = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap();
        assert_eq!(x.path, lr, "the export lands on the file Lightroom reads");
        let text = std::fs::read_to_string(&x.path).unwrap();
        assert!(text.contains("crs:PointColor=\"0\""), "LR-only property survives the export");
        assert_eq!(text.matches("crs:Exposure2012=").count(), 1, "ours replaces, never duplicates");
        assert!(text.contains("crs:Exposure2012=\"0.75\""), "…with OUR value");
        assert!(!xmp_target(&raw).exists(), "an export puts no .xmp into the store");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// The export delivers exactly the bytes [`xmp_export_bytes`] builds,
    /// merge base and all; and it is refused wherever no .xmp can describe the
    /// develop: one that sits on AI-generated pixels, or a baked source, which
    /// has no Lightroom-sidecar convention.
    #[test]
    fn the_export_writes_exactly_its_bytes_and_refuses_ai_pixels_and_baked_sources() {
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-xmp-member-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_xmp_member.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        let lr = dir.join("_pipe_xmp_member.xmp");
        std::fs::write(
            &lr,
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
             <rdf:Description rdf:about=\"\"\n    \
             xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"\n    \
             crs:PointColor=\"0\"\n    crs:Exposure2012=\"+1.00\"\n    \
             crs:HasSettings=\"True\">\n  </rdf:Description>\n \
             </rdf:RDF>\n</x:xmpmeta>\n",
        )
        .unwrap();
        let r = EditRecipe { exposure_ev: 0.75, contrast: 9.0, ..Default::default() };
        let (built, _, _) = xmp_export_bytes(&raw, &r, &lr, crate::diag::stderr()).unwrap();
        let x = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap();
        assert_eq!(std::fs::read(&x.path).unwrap(), built, "delivered bytes == built bytes");
        assert!(
            String::from_utf8_lossy(&built).contains("crs:PointColor=\"0\""),
            "…merge base included"
        );

        assert!(xmp_export_refusal(&raw, false).is_none(), "a source develop of a RAW exports");
        let ai = xmp_export_refusal(&raw, true).expect("AI pixels: no .xmp");
        assert!(ai.contains("AI-generated pixels"), "{ai}");
        let png = dir.join("_pipe_xmp_member.png");
        std::fs::write(&png, b"png").unwrap();
        let baked = xmp_export_refusal(&png, false).expect("a baked source: no .xmp");
        assert!(baked.contains("camera RAW"), "{baked}");

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// Exported over an .xmp that is there, a develop with no setting for Lightroom
    /// (its sliders are in the manual layer, over a neutral base) sets that
    /// file's adjustments back to neutral, so the builder says so before the
    /// caller refuses or writes: once, naming the file. Into an empty place there
    /// is nothing to lose, and a base layer with a slider replaces the settings
    /// with its own: neither says it.
    ///
    /// MUTATION: drop the line from `build_xmp_doc`, or say it without asking
    /// for the file or for the base layer.
    #[test]
    fn an_export_that_sets_an_xmps_adjustments_to_neutral_says_so() {
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-xmp-neutral-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_xmp_neutral.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let there = dir.join("_pipe_xmp_neutral.xmp");
        let mut over = EditRecipe::default();
        over.push_down();
        over.contrast = 30.0;
        let mut own = EditRecipe { contrast: 12.0, ..Default::default() };
        own.push_down();
        for (what, recipe, file, said) in [
            ("a neutral base, no file", &over, false, false),
            ("a neutral base over a file", &over, true, true),
            ("a base with a slider over a file", &own, true, false),
        ] {
            let _ = std::fs::remove_file(&there);
            if file {
                std::fs::write(&there, xmp::recipe_to_xmp(&EditRecipe { exposure_ev: 1.0, ..Default::default() })).unwrap();
            }
            let heard = crate::diag::Collector::new();
            let (bytes, _, _) = xmp_export_bytes(&raw, recipe, &there, &heard).unwrap();
            let lines: Vec<String> = heard.take().into_iter().map(|l| l.shipped()).collect();
            let about: Vec<&String> = lines.iter().filter(|l| l.contains(XMP_EXPORT_IS_NEUTRAL)).collect();
            assert_eq!(about.len(), usize::from(said), "{what}: {lines:?}");
            assert!(about.iter().all(|l| l.contains(&there.display().to_string())), "{what}: {lines:?}");
            let written = String::from_utf8(bytes).unwrap();
            assert!(!written.contains("crs:Exposure2012=\"+1.00\""), "{what}: premise: their Exposure is not kept: {written}");
        }
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(crate::store::develop_dir(&raw));
    }

    /// L05#4 end-to-end: an export whose recipe HAS masks over a sidecar
    /// carrying a foreign (brush) mask block writes the develop's own masks
    /// and RETURNS the loss note — before, the file showed the old pass's
    /// masks, suppressed ours, and reported plain success.
    #[test]
    fn an_export_with_own_masks_reports_the_foreign_mask_block_it_replaced() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-xmp-maskintent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_maskintent.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        let lr = dir.join("_pipe_maskintent.xmp");
        std::fs::write(
            &lr,
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
             <rdf:Description rdf:about=\"\"\n    \
             xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"\n    \
             crs:PointColor=\"0\" crs:HasSettings=\"True\">\n   \
             <crs:MaskGroupBasedCorrections><rdf:Seq>\n    \
             <rdf:li><rdf:Description crs:What=\"Correction\" \
             crs:CorrectionActive=\"true\">\n     \
             <crs:CorrectionMasks><rdf:Seq>\n      \
             <rdf:li crs:What=\"Mask/Brush\"/>\n     \
             </rdf:Seq></crs:CorrectionMasks>\n    \
             </rdf:Description></rdf:li>\n   \
             </rdf:Seq></crs:MaskGroupBasedCorrections>\n  \
             </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n",
        )
        .unwrap();
        let mut r = EditRecipe { exposure_ev: 0.75, ..Default::default() };
        r.masks.push(LocalAdjustment {
            mask: MaskGeometry::Radial {
                top: 0.2,
                left: 0.2,
                bottom: 0.8,
                right: 0.8,
                feather: 0.5,
                roundness: 0.0,
                flipped: false,
                angle: 0.0,
                midpoint: 50.0,
                mask_version: 2,
            },
            exposure_ev: 0.4,
            ..Default::default()
        });
        let x = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap();
        let text = std::fs::read_to_string(&x.path).unwrap();
        assert!(text.contains("Mask/CircularGradient"), "the develop's mask is written");
        assert!(!text.contains("Mask/Brush"), "the foreign block is not resurrected");
        assert!(text.contains("crs:PointColor=\"0\""), "LR-only globals still survive");
        let note = x.note.expect("the replaced block must be disclosed");
        assert!(note.contains("mask block carries"), "the note names the loss: {note}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// M6a end-to-end: the export hands its per-mask losses back to the
    /// caller, judged on the CLAMPED recipe it actually wrote. The surface
    /// renders THIS list, so a boundary that dropped it would put every
    /// export-side disclosure back to the silence it was built to end — and no
    /// test of the writer alone would notice.
    #[test]
    fn the_export_hands_back_what_the_xmp_could_not_carry() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-xmp-masklosses-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_masklosses.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        let r = EditRecipe {
            masks: vec![
                LocalAdjustment {
                    mask: MaskGeometry::Bitmap { path: "out/sky.png".into() },
                    name: "sky".into(),
                    exposure_ev: -0.5,
                    ..Default::default()
                },
                // Exportable: nothing about it may reach the list.
                LocalAdjustment { name: "grad".into(), exposure_ev: 0.4, ..Default::default() },
            ],
            ..Default::default()
        };
        let x = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap();
        assert_eq!(
            x.losses,
            vec![
                xmp::MaskLoss { name: "sky".into(), reason: xmp::MaskLossReason::Bitmap },
                // v1.3.1: the payload's own verdict on the same mask — its
                // raster is not on disk, so the file cannot carry it either.
                xmp::MaskLoss { name: "sky".into(), reason: xmp::MaskLossReason::RasterNotEmbedded },
            ],
            "the export must report the raster mask it skipped, and nothing about the other"
        );
        let text = std::fs::read_to_string(&x.path).unwrap();
        assert_eq!(
            text.matches("crs:What=\"Correction\"").count(),
            1,
            "…which is what the written document says too"
        );
        // A faithful export reports an EMPTY list (not a missing one): the
        // surfaces stay silent on that, and an always-non-empty list would make
        // every clean export shout.
        let clean = EditRecipe { masks: vec![r.masks[1].clone()], ..Default::default() };
        let none = export_xmp_beside(&raw, &clean, true, crate::diag::stderr()).unwrap().losses;
        assert!(none.is_empty(), "an exportable develop loses nothing: {none:?}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// The persistence boundary enforces the schema's size caps itself.
    /// `EditRecipe::clamp` names "a hostile POST to the local web server" as
    /// the reason those caps exist, yet the web route that WRITES skipped it:
    /// a 100 000-mask body became the photo's authoritative recipe.json,
    /// re-parsed by every later open and copied into the next version snapshot.
    #[test]
    fn a_persisted_recipe_cannot_exceed_the_schema_caps() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-recipe-caps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_caps.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);

        let hostile = EditRecipe {
            masks: (0..1000)
                .map(|_| LocalAdjustment {
                    mask: MaskGeometry::Radial {
                        top: 0.3,
                        left: 0.3,
                        bottom: 0.7,
                        right: 0.7,
                        feather: 0.5,
                        roundness: 0.0,
                        flipped: false,
                        angle: 0.0,
                        midpoint: 50.0,
                        mask_version: 2,
                    },
                    exposure_ev: 1.0,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let out = write_recipe(&raw, &hostile, None, crate::diag::stderr()).unwrap();
        let on_disk: EditRecipe =
            serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(on_disk.masks.len(), 64, "the file on disk is within the caps");
        // The CALLER's recipe is not mutated — the clamp applies to the copy
        // that is written, so a render in flight keeps its own state.
        assert_eq!(hostile.masks.len(), 1000, "the caller's in-memory recipe is untouched");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// The batch's canonical recipe write is a develop generation like any
    /// save's: it retires a projection an earlier build left beside the
    /// recipe (which the readers would otherwise keep as a stale fallback),
    /// and it writes no .xmp of its own — in the store or beside the photo.
    #[test]
    fn write_recipe_retires_a_stale_projection() {
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-recipe-retire-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_recipe_retire.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        std::fs::create_dir_all(&dev).unwrap();
        std::fs::write(xmp_target(&raw), b"<x:xmpmeta/>").unwrap();
        let r = EditRecipe { exposure_ev: 0.4, ..Default::default() };
        let out = write_recipe(&raw, &r, None, crate::diag::stderr()).unwrap();
        assert_eq!(out, crate::store::recipe_target(&raw));
        let back: EditRecipe = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(back.exposure_ev, 0.4, "the recipe landed");
        assert!(!xmp_target(&raw).exists(), "the stale projection is retired with it");
        assert!(!raw.with_extension("xmp").exists(), "nothing lands beside the photo");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// A sidecar the splicer cannot account for is REGENERATED rather than
    /// merged — which drops the user's Lightroom-only properties. The fallback
    /// itself is correct (never fail an export); doing it silently was the
    /// defect, because the loss only surfaced the next time they opened the
    /// catalog.
    #[test]
    fn an_unmergeable_sidecar_is_regenerated_and_says_so() {
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-xmp-disclose-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_disclose.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        let lr = dir.join("_pipe_disclose.xmp");
        let r = EditRecipe { exposure_ev: 0.75, ..Default::default() };

        // A mergeable base: no note, and the LR-only property survives.
        std::fs::write(
            &lr,
            "<rdf:Description rdf:about=\"\" \
             xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" \
             crs:PointColor=\"0\"></rdf:Description>\n",
        )
        .unwrap();
        let x = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap();
        assert!(x.note.is_none(), "a merge that worked has nothing to disclose: {:?}", x.note);
        assert!(std::fs::read_to_string(&x.path).unwrap().contains("crs:PointColor=\"0\""));

        // An UNTERMINATED description is markup the splicer cannot account
        // for: the export still succeeds, the PointColor is gone, and the
        // caller is told exactly that.
        std::fs::write(
            &lr,
            "<rdf:Description rdf:about=\"\" \
             xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" \
             crs:PointColor=\"0\">\n",
        )
        .unwrap();
        let x = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap();
        let text = std::fs::read_to_string(&x.path).unwrap();
        assert!(text.contains("crs:Exposure2012=\"0.75\""), "the export still happened");
        assert!(!text.contains("crs:PointColor"), "…by regenerating, so the LR property is gone");
        let note = x.note.expect("the loss must be disclosed, not silent");
        assert!(note.contains("regenerated"), "the note names what happened: {note}");
        // R25 B4: the example the note gives used to be "camera profile /
        // Look". `crs:CameraProfile` rides in `EditRecipe::passthrough` now,
        // so a REGENERATED file still carries it and naming it here would
        // make the disclosure false; the creative `Look` is a nested element
        // with no string spelling and is still genuinely lost.
        assert!(note.contains("creative Look"), "…and what it cost: {note}");
        assert!(!note.contains("camera profile"), "…which is no longer the profile: {note}");

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// The disclosure is only worth having if it is TRUE. Three shapes made it
    /// false: a blank sidecar "lost" properties it never had (a note on every
    /// export, forever); a baked photo's neighbouring .xmp — someone else's
    /// file — was read and warned about (a baked photo is now never exported
    /// at all); and a note that named a file other than the one whose
    /// properties were lost.
    #[test]
    fn the_merge_note_fires_only_for_a_real_loss_and_names_the_base_file() {
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-xmp-truthful-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let r = EditRecipe { exposure_ev: 0.75, ..Default::default() };

        // A blank (0-byte) sidecar beside the RAW: nothing to merge, nothing
        // to lose, no note.
        let raw = dir.join("_pipe_note_blank.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        std::fs::write(dir.join("_pipe_note_blank.xmp"), b"").unwrap();
        let note = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap().note;
        assert!(note.is_none(), "an empty sidecar carries nothing to disclose: {note:?}");
        // Whitespace-only is the same emptiness.
        std::fs::write(dir.join("_pipe_note_blank.xmp"), b"  \n\t\n").unwrap();
        let note = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap().note;
        assert!(note.is_none(), "whitespace is not a merge base: {note:?}");
        let _ = std::fs::remove_dir_all(&dev);

        // A baked photo: its neighbouring .xmp is not ours to interpret, and
        // an export for it is refused before anything is read.
        let png = dir.join("_pipe_note_baked.png");
        std::fs::write(&png, b"png").unwrap();
        assert!(xmp_export_refusal(&png, false).is_some(), "a baked photo is never exported");

        // A well-formed RATINGS sidecar (no crs at all) beside the RAW — the
        // population the backlog actually named: exiftool / Bridge / Capture
        // One keywords and stars. There is nothing of ours to splice into, so
        // the old code regenerated and reported the loss every time, with no
        // action the user could take. It is a real merge: the rating
        // survives, our settings land, and there is nothing to disclose.
        let raw2 = dir.join("_pipe_note_ratings.arw");
        std::fs::write(&raw2, b"raw").unwrap();
        let dev2 = crate::store::develop_dir(&raw2);
        let _ = std::fs::remove_dir_all(&dev2);
        let lr2 = dir.join("_pipe_note_ratings.xmp");
        let ratings = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n \
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
             <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
             xmp:Rating=\"5\" xmp:Label=\"Green\"></rdf:Description>\n \
             </rdf:RDF>\n</x:xmpmeta>\n";
        std::fs::write(&lr2, ratings).unwrap();
        let x = export_xmp_beside(&raw2, &r, true, crate::diag::stderr()).unwrap();
        assert!(x.note.is_none(), "a foreign sidecar we CAN merge has no loss to report: {:?}", x.note);
        assert_eq!(x.path, lr2, "the export replaces the file it merged over");
        let merged = std::fs::read_to_string(&x.path).unwrap();
        assert!(merged.contains("xmp:Rating=\"5\""), "the user's rating survives: {merged}");
        assert!(merged.contains("xmp:Label=\"Green\""), "…and their label");
        assert!(merged.contains("crs:Exposure2012=\"0.75\""), "…and our settings landed");
        // Exporting AGAIN must not stack a second Description: the merged file
        // now carries crs, so the ordinary merge path takes over.
        let x = export_xmp_beside(&raw2, &r, true, crate::diag::stderr()).unwrap();
        let again = std::fs::read_to_string(&x.path).unwrap();
        assert!(x.note.is_none(), "the second export has nothing to disclose either: {:?}", x.note);
        assert_eq!(again.matches("crs:Exposure2012=").count(), 1, "one settings block, not two");
        assert!(again.contains("xmp:Rating=\"5\""), "the rating still survives the re-export");
        let _ = std::fs::remove_dir_all(&dev2);

        // …and the splice point must be real MARKUP. A sidecar whose header
        // QUOTES the root tag in a comment used to get the settings block
        // spliced inside that comment: the merge then "succeeded", so no note
        // fired, and the file Lightroom reads carried none of the develop —
        // the same silence this test's sibling exists to end. (`xmp.rs`
        // already pins this property for the close scanner.)
        let raw4 = dir.join("_pipe_note_quoted.arw");
        std::fs::write(&raw4, b"raw").unwrap();
        let dev4 = crate::store::develop_dir(&raw4);
        let _ = std::fs::remove_dir_all(&dev4);
        for quoted in [
            "<!-- template root: <rdf:RDF xmlns:rdf=\"x\"> -->\n",
            "<![CDATA[ sample: <rdf:RDF xmlns:rdf=\"x\"> ]]>\n",
            "<?doc <rdf:RDF xmlns:rdf=\"x\"> ?>\n",
        ] {
            std::fs::write(
                dir.join("_pipe_note_quoted.xmp"),
                format!(
                    "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n{quoted}\
                     <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
                     <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
                     xmp:Rating=\"4\"></rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n"
                ),
            )
            .unwrap();
            let x = export_xmp_beside(&raw4, &r, true, crate::diag::stderr()).unwrap();
            let t = std::fs::read_to_string(&x.path).unwrap();
            let settings = t.find("crs:Exposure2012").expect("our settings landed somewhere");
            let real_root = t.rfind("<rdf:RDF").expect("the real root survives");
            assert!(
                settings > real_root,
                "the settings block was spliced into quoted text, not the document: {t}"
            );
            assert!(t.contains("xmp:Rating=\"4\""), "the user's rating survives: {t}");
            let _ = std::fs::remove_dir_all(&dev4);
        }

        // A base we genuinely CANNOT account for still regenerates and still
        // says so — and the note names that file, the one the export replaced.
        let raw3 = dir.join("_pipe_note_broken.arw");
        std::fs::write(&raw3, b"raw").unwrap();
        let dev3 = crate::store::develop_dir(&raw3);
        let _ = std::fs::remove_dir_all(&dev3);
        let lr3 = dir.join("_pipe_note_broken.xmp");
        std::fs::write(
            &lr3,
            "<rdf:Description rdf:about=\"\" \
             xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" \
             crs:PointColor=\"0\">\n",
        )
        .unwrap();
        let note = export_xmp_beside(&raw3, &r, true, crate::diag::stderr()).unwrap().note;
        let note = note.expect("an unaccountable base is a real loss");
        assert!(note.contains(&lr3.display().to_string()), "the note names the base file: {note}");
        assert!(note.contains("regenerated"), "…and says it was replaced by a regeneration: {note}");
        let _ = std::fs::remove_dir_all(&dev3);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Over the 16 MiB cap the file beside the RAW cannot BE the merge base —
    /// fine — but the refusal must not turn into silence: the export replaces
    /// a file whose properties it could not carry, and that loss is said, with
    /// the file and the reason.
    #[test]
    fn an_oversized_lightroom_sidecar_is_disclosed_not_silently_skipped() {
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-xmp-oversized-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_oversized.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        let lr = dir.join("_pipe_oversized.xmp");

        // The sidecar is past the cap (Lightroom AI masks, or hostile).
        let mut big = String::with_capacity(16 * 1024 * 1024 + 64);
        big.push_str("<x:xmpmeta>");
        while big.len() <= 16 * 1024 * 1024 {
            big.push_str("<!-- pad -->");
        }
        std::fs::write(&lr, &big).unwrap();

        let r = EditRecipe { exposure_ev: 0.75, ..Default::default() };
        let x = export_xmp_beside(&raw, &r, true, crate::diag::stderr()).unwrap();
        // Regenerating is CORRECT — the export must succeed.
        let text = std::fs::read_to_string(&x.path).unwrap();
        assert!(text.contains("crs:Exposure2012=\"0.75\""), "the export still happened");
        // Doing it SILENTLY was the defect.
        let note = x.note.expect("an unreadable file at the target must be disclosed");
        assert!(
            note.contains(&lr.display().to_string()) && note.contains("16 MiB"),
            "the note names the file and the reason: {note}"
        );

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    #[test]
    fn batch_names_keep_same_stem_deliverables_apart() {
        let mut names = BatchNames::default();
        let a = names.claim(Path::new("D:/roll1/DSC00001.ARW"), "developed", "tif");
        let b = names.claim(Path::new("D:/roll2/DSC00001.ARW"), "developed", "tif");
        // Case must fold: the filesystem collides DSC with dsc even though
        // the strings differ.
        let c = names.claim(Path::new("D:/roll3/dsc00001.arw"), "developed", "tif");
        // An un-rooted batch delivers into the configured delivery root, which
        // is `out` only while the machine's settings leave it unset.
        let out = crate::config::delivery_root();
        assert_eq!(a, out.join("DSC00001.developed.tif"));
        assert_eq!(b, out.join("DSC00001 (2).developed.tif"));
        assert_eq!(c, out.join("dsc00001 (3).developed.tif"));
        // Exactly the deviations are disclosed; the first claimant is silent.
        assert_eq!(names.renamed.len(), 2);
        assert!(names.renamed[0].contains("DSC00001 (2).developed.tif"));
        assert!(names.renamed[0].contains("roll2"), "the SOURCE photo is named");
        // A distinct stem stays untouched — bare name, no disclosure.
        let d = names.claim(Path::new("D:/roll1/DSC00002.ARW"), "developed", "tif");
        assert_eq!(d, out.join("DSC00002.developed.tif"));
        assert_eq!(names.renamed.len(), 2);
    }

    /// R22-7: a rooted batch delivers into the root it was GIVEN — including
    /// the same-stem "(2)" arm, which had its own hardcoded `./out` and would
    /// otherwise scatter the second copy of a name back into ./out while its
    /// sibling went to the user's folder. The disclosure line names the real
    /// destination too, or the batch summary would point at a file that is not
    /// there.
    #[test]
    fn batch_names_deliver_into_the_root_they_were_given() {
        let root = PathBuf::from("D:/deliver/tripA");
        let mut names = BatchNames::rooted(root.clone());
        let a = names.claim(Path::new("D:/roll1/DSC00001.ARW"), "developed", "tif");
        let b = names.claim(Path::new("D:/roll2/DSC00001.ARW"), "developed", "tif");
        assert_eq!(a, root.join("DSC00001.developed.tif"));
        assert_eq!(b, root.join("DSC00001 (2).developed.tif"), "the dedup arm is rooted too");
        assert_eq!(names.renamed.len(), 1);
        assert!(
            names.renamed[0].contains(&root.join("DSC00001 (2).developed.tif").display().to_string()),
            "the disclosure names the real destination: {}",
            names.renamed[0]
        );
        // …and the CLI's default is byte-identical to what it always produced.
        let mut plain = BatchNames::default();
        assert_eq!(
            plain.claim(Path::new("D:/roll1/DSC00001.ARW"), "developed", "tif"),
            default_out(Path::new("D:/roll1/DSC00001.ARW"), "developed", "tif"),
            "an un-rooted batch is exactly default_out, as every CLI caller expects"
        );
    }

    /// `claim_numbered` hands out the bare name, then `-2`, `-3` beside it,
    /// each CLAIMED on disk (so a second claim never gets a name the first
    /// took), makes the folder, and never touches a file already there.
    #[test]
    fn claim_numbered_counts_up_beside_the_name_and_never_replaces() {
        let dir = std::env::temp_dir().join(format!("autoshade-claim-numbered-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let out = dir.join("sub").join("photo.developed.jpg");
        let first = claim_numbered(&out).unwrap();
        assert_eq!(first, out, "a free name is the name itself, its folder made");
        std::fs::write(&first, b"first").unwrap();
        let second = claim_numbered(&out).unwrap();
        assert_eq!(second, dir.join("sub").join("photo.developed-2.jpg"));
        let third = claim_numbered(&out).unwrap();
        assert_eq!(third, dir.join("sub").join("photo.developed-3.jpg"), "the empty -2 claim counts as taken");
        assert_eq!(std::fs::read(&first).unwrap(), b"first", "the earlier file is untouched");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// `<delivery root>/<stem>.<kind>.<ext>` — outputs never go beside the source
/// RAW. The root is [`crate::config::delivery_root`] (R24-5 M8), which
/// defaults to the historical `./out`, so an unset setting produces exactly
/// the path this function always produced. THE funnel: every deliverable and
/// every pixel master is named through here or through [`BatchNames`], which
/// itself calls it — so the setting has one consumption point, not five.
pub fn default_out(raw: &Path, kind: &str, ext: &str) -> PathBuf {
    crate::config::delivery_root().join(format!("{}.{kind}.{ext}", stem(raw)))
}

/// Batch-scope deliverable names. `default_out` keys deliverables by STEM
/// alone — deliberate (a re-export replaces its previous deliverable, and
/// user scripts key on the bare name) — but one batch can hold two
/// DSC00001.ARW from different folders (camera counter rollover), and both
/// would then write the SAME file: the second silently destroyed the first.
/// Four review units reported it independently. Within one batch the first
/// claimant keeps the bare name; later same-stem claimants get the import
/// convention `<stem> (2).<kind>.<ext>`, and every deviation is recorded in
/// `renamed` so the batch summary can say WHICH photo took WHICH name.
/// Claims fold case: the filesystem would collide `DSC` with `dsc` even
/// though the strings differ.
#[derive(Default)]
pub struct BatchNames {
    taken: std::collections::HashSet<String>,
    /// Disclosure lines, `"<final deliverable> ← <source photo>"`.
    pub renamed: Vec<String>,
    /// Delivery ROOT for every claim. `None` = whatever [`default_out`] gives
    /// — the CLI's shape, i.e. the configured delivery root (M8), `./out`
    /// unless the user moved it — and what `Default::default()` still
    /// produces byte for byte. The GUI passes the user's export destination
    /// setting here so a batch render lands where its single exports do
    /// (R22-7); the naming and dedup rules are untouched by it.
    root: Option<PathBuf>,
}

impl BatchNames {
    /// A batch that delivers into `dir` instead of the delivery root.
    pub fn rooted(dir: PathBuf) -> Self {
        Self { root: Some(dir), ..Default::default() }
    }

    /// The deliverable path for `raw`, unique within this batch.
    pub fn claim(&mut self, raw: &Path, kind: &str, ext: &str) -> PathBuf {
        let mut out = self.rooted_name(raw, kind, ext, 1);
        let mut n = 1u32;
        while !self.taken.insert(out.to_string_lossy().to_lowercase()) {
            n += 1;
            out = self.rooted_name(raw, kind, ext, n);
        }
        if n > 1 {
            self.renamed.push(format!("{} ← {}", out.display(), raw.display()));
        }
        out
    }

    /// `<root>/<stem>[ (n)].<kind>.<ext>`. `n == 1` is the bare name, and it
    /// comes from [`default_out`] so this type never re-spells the deliverable
    /// convention; only the parent directory is swapped when a root was set.
    fn rooted_name(&self, raw: &Path, kind: &str, ext: &str, n: u32) -> PathBuf {
        let base = if n == 1 {
            default_out(raw, kind, ext)
        } else {
            crate::config::delivery_root()
                .join(format!("{} ({n}).{kind}.{ext}", stem(raw)))
        };
        match (&self.root, base.file_name()) {
            (Some(root), Some(name)) => root.join(name),
            _ => base,
        }
    }
}

/// Write a pixel master: stage under a temporary name, then publish.
///
/// A failed encode must not leave a partial file at the name `pixels.json` and
/// the GUI will link, and a repeat write must not destroy the previous master
/// before the new one is known good. The publish is `store::durable_replace`
/// rather than a bare rename, because that link is durable and the bytes have
/// to be on disk before anything points at them.
///
/// JPEG cannot carry 16 bits or an alpha channel, so a JPEG target is
/// flattened — the caller chose that format, and the alternative is failing a
/// write the caller asked for.
///
/// Tagged with the engine's sRGB profile ([`crate::render::write_working_space`]):
/// a master holds this pipeline's working space by construction, and written
/// untagged a 16-bit one re-read as "16-bit but carries no ICC profile", the
/// warning meant for an editor's ProPhoto export (a real three-frame stack,
/// 2026-09-26).
///
/// It lives HERE, beside [`default_out`] and [`guard_readonly`], because every
/// pixel master goes out the same door: `retouch`'s heal and clone, and the
/// stacked master from [`crate::stack`]. A second copy of this would be a
/// second place for the staging rule to be got wrong.
///
/// `baked` is the lens geometry in the pixels (v1.17.0,
/// [`crate::render::BakedGeometry`]): stamped on the STAGED file, so the
/// master is never published without the frame it is in.
pub fn save_master(
    out: &Path,
    img: image::DynamicImage,
    baked: Option<&crate::render::BakedGeometry>,
) -> Result<()> {
    ensure_parent(out)?;
    let ext = out.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
    let fmt = image::ImageFormat::from_extension(&ext).unwrap_or(image::ImageFormat::Png);
    let img = if fmt == image::ImageFormat::Jpeg {
        image::DynamicImage::ImageRgb8(img.into_rgb8())
    } else {
        img
    };
    let staged = out.with_extension(format!(
        "{ext}.tmp.{}.{}",
        std::process::id(),
        crate::store::next_tmp_seq()
    ));
    if let Err(e) = crate::render::write_working_space(&staged, &img, fmt) {
        let _ = std::fs::remove_file(&staged);
        return Err(e).with_context(|| format!("write {}", staged.display()));
    }
    if let Some(g) = baked
        && let Err(e) = crate::render::stamp_baked_geometry(&staged, g)
    {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }
    if let Err(e) = crate::store::durable_replace(&staged, out) {
        let _ = std::fs::remove_file(&staged);
        return Err(e).with_context(|| format!("publish {}", out.display()));
    }
    Ok(())
}

pub fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create output dir {}", parent.display()))?;
        }
    Ok(())
}

/// The output-path preflight every PAID command runs BEFORE its first API
/// call (L09#1): the read-only-library guard, a directory-target refusal,
/// and the parent directory. An `-o` mistake used to surface only AFTER
/// the analysis / image call had been billed — `autoshade analyze x.arw -o
/// <existing dir>` paid for propose+verify, then write_recipe bailed with
/// nothing saved. Trade-off, stated on purpose: creating the parent
/// up-front can leave an empty directory behind if the paid call then
/// fails — that beats burning the call (a REFUSAL leaving an empty dir is
/// the case main.rs's apply path guards against; here money was spent).
/// For the GUI/web surfaces this is a provable no-op: their `out` comes
/// from `unique_out`, which already ensure_parents and create_new-claims
/// the name.
pub fn preflight_out(out: &Path, src: &Path) -> Result<()> {
    guard_readonly(out, src)?;
    if out.is_dir() {
        anyhow::bail!(
            "output target {} is a directory — pass a file path (e.g. {}/result.png)",
            out.display(),
            out.display()
        );
    }
    ensure_parent(out)?;
    // An EXISTING destination must itself be replaceable (review R12-06):
    // the sibling probe below proves the DIRECTORY writes, not that a
    // read-only file already sitting at the name can be replaced. The GUI's
    // unique_out claims are its own 0-byte files, so this stays a no-op
    // there.
    if out.is_file()
        && let Err(e) = std::fs::OpenOptions::new().write(true).open(out)
    {
        anyhow::bail!(
            "output file {} exists and is not writable ({e}) — checked before the paid call",
            out.display()
        );
    }
    // An EXISTING parent never proved it was writable (L10-7): an ACL-denied
    // export dir used to surface only after the paid call. Probe with a
    // uniquely-named sibling (pid + process-wide seq — the sibling_tmp rule),
    // removed immediately; the refusal names the directory.
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        let probe = parent.join(format!(
            ".autoshade-write-probe.{}.{}",
            std::process::id(),
            crate::store::next_tmp_seq()
        ));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
            Ok(f) => {
                drop(f);
                let _ = std::fs::remove_file(&probe);
            }
            Err(e) => {
                anyhow::bail!(
                    "output directory {} is not writable ({e}) — checked before the paid call",
                    parent.display()
                );
            }
        }
    }
    Ok(())
}

pub fn stem(p: &Path) -> &str {
    p.file_stem().and_then(|s| s.to_str()).unwrap_or("out")
}

/// The `"<stem>: "` the DEFAULT diagnostics sink puts in front of a
/// photograph's message ([`crate::diag::Subject::stamp`]) — a FORMATTING
/// helper, and the only thing left of what used to be the whole mechanism.
///
/// **Why the attribution exists at all.** `batch` defaults to `--jobs 3` and
/// the pool's ordering guarantee covers STDOUT only: workers write into their
/// own block and the sequencer releases blocks in index order, so the
/// transcript is byte-identical to a serial one. STDERR had no such thing —
/// `verbose` gates the progress chatter, not the warnings, so every ungated
/// `eprintln!` in the develop chain landed on a shared stream in COMPLETION
/// order and named no photograph at all. Three photos in flight, three
/// warnings, and nothing said which was which. `jobs`' module doc has always
/// disclosed the block channel; this is the identity the reordering costs,
/// bought back.
///
/// **What changed at R29-1.** R28 Batch-5 5c bought that identity back as a
/// PREFIX and registered the gap a prefix leaves: the deepest root the R27
/// adjudication names (F6) is that the pipeline had no caller-supplied
/// diagnostics channel at all, so the disclosure lines could not be routed,
/// suppressed or ORDERED by anyone who was not the process. [`crate::diag`] is
/// that channel, and it is no longer open: the develop chain's disclosures
/// travel as `diag::Line`s carrying their subject as DATA, and `batch` now
/// renders its workers' lines into the photo's own transcript block, so their
/// order is the sequencer's (index) rather than the scheduler's (completion).
/// Nothing but the default sink calls this function.
pub fn attribution(photo: &Path) -> String {
    format!("{}: ", stem(photo))
}

/// Whether a directory entry is a directory, WITHOUT an extra stat per file:
/// `DirEntry::file_type()` comes free with the directory listing (measurable on
/// large libraries / network shares), and only symlinks fall back to the
/// following `Path::is_dir` so junction/symlink traversal behaves as before.
fn entry_is_dir(entry: &std::fs::DirEntry) -> std::io::Result<bool> {
    let ft = entry.file_type()?;
    Ok(if ft.is_symlink() { entry.path().is_dir() } else { ft.is_dir() })
}

/// Recursively collect every camera RAW under `dir`, sorted.
///
/// "A RAW" has exactly ONE definition app-wide — [`decode::is_raw`] (arw, dng,
/// raw, raf, nef, cr2, cr3, orf, rw2), the same predicate [`find_sources`] and
/// the render/decode path use. This scanner used to accept `.arw` alone, which
/// left `batch` and `eval` blind to libraries the GUI and web
/// open fine.
pub fn find_raws(dir: &Path) -> Result<Vec<PathBuf>> {
    walk_photos(dir, decode::is_raw)
}

/// The shared scanner behind [`find_raws`] / [`find_sources`].
///
/// Cycle-proof by IDENTITY, not just depth: `entry_is_dir` deliberately
/// follows directory symlinks/junctions, and a link back into an ancestor
/// re-enters the same directory under a NEW spelling — the old depth cap
/// turned that into every RAW appearing up to 64× (batch then analyzed AND
/// BILLED each occurrence). Every directory is entered once per canonical
/// identity, and found files are deduped by canonical identity too (a file
/// symlink is the same photo). Resilient per entry: one unreadable
/// SUBDIRECTORY (AV lock, permissions) warns and is skipped instead of
/// aborting the whole scan — only an unreadable ROOT is a real failure. The
/// depth cap stays as a backstop for canonicalize-failing paths, and it is
/// checked before a directory is recorded as visited, so a directory first
/// met past the cap is still scanned when a shallower spelling reaches it.
fn walk_photos(root: &Path, pred: fn(&Path) -> bool) -> Result<Vec<PathBuf>> {
    walk_photos_counted(root, pred).map(|(v, _)| v)
}

/// [`walk_photos`], plus how many entries the scan could not read and skipped.
/// Each skip already warns on stderr AS IT HAPPENS; the count exists so a
/// windowed caller can say so too (L08 — the GUI has no console).
fn walk_photos_counted(
    root: &Path,
    pred: fn(&Path) -> bool,
) -> Result<(Vec<PathBuf>, usize)> {
    fn walk(
        dir: &Path,
        pred: fn(&Path) -> bool,
        out: &mut Vec<PathBuf>,
        visited: &mut std::collections::HashSet<PathBuf>,
        depth: u32,
        is_root: bool,
        skipped: &mut usize,
    ) -> std::io::Result<()> {
        // The backstop is checked BEFORE the identity is recorded: a
        // directory first met past the cap is not read here, and recording
        // it would make a shallower spelling of the same directory skip it as
        // "already scanned" — every RAW under it then went unfound.
        if depth > 64 {
            return Ok(());
        }
        if let Ok(c) = std::fs::canonicalize(dir)
            && !visited.insert(c)
        {
            return Ok(()); // already scanned through another spelling
        }
        let rd = match std::fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(e) if !is_root => {
                crate::diag::run()
                    .warn(format!("skipping unreadable folder {} ({e})", dir.display()));
                *skipped += 1;
                return Ok(());
            }
            Err(e) => return Err(e),
        };
        for entry in rd {
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    crate::diag::run().warn(format!(
                        "skipping unreadable entry under {} ({e})",
                        dir.display()
                    ));
                    *skipped += 1;
                    continue;
                }
            };
            let p = entry.path();
            match entry_is_dir(&entry) {
                Ok(true) => walk(&p, pred, out, visited, depth + 1, false, skipped)?,
                Ok(false) => {
                    if pred(&p) {
                        out.push(p);
                    }
                }
                Err(e) => {
                    crate::diag::run()
                        .warn(format!("skipping unreadable entry {} ({e})", p.display()));
                    *skipped += 1;
                }
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    let mut visited = std::collections::HashSet::new();
    let mut skipped = 0usize;
    walk(root, pred, &mut out, &mut visited, 0, true, &mut skipped)
        .with_context(|| format!("scan {}", root.display()))?;
    out.sort();
    // Canonical-identity dedupe (first occurrence in sorted order wins): two
    // spellings of one file — a file symlink beside its target, or paths via
    // different directory links — are ONE photo, and each duplicate used to
    // bill its own analysis in batch.
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())));
    Ok((out, skipped))
}

/// Every ALREADY-BAKED raster extension the app opens — the counterpart to
/// [`decode::RAW_EXTS`], and the second half of "a photo". One list, because
/// there used to be four hand-typed copies of it (here, `serve::is_baked_ext`,
/// the GUI's `PHOTO_EXTS`, the web `accept` attribute) with nothing pinning
/// them together; the web copy had already drifted, silently refusing `.orf`,
/// `.rw2` and `.raw` uploads that every other surface accepted.
///
/// Bounded by what the `image` crate is compiled to DECODE (`Cargo.toml`'s
/// feature list) — adding an entry here without the matching codec feature
/// would let a file through the dialog and then fail at decode.
pub const BAKED_EXTS: [&str; 8] = ["png", "tif", "tiff", "jpg", "jpeg", "webp", "bmp", "gif"];

/// Does this path name a photo — a camera RAW or an already-baked raster?
/// Shared by the gallery scan and by [`guard_readonly`]'s never-clobber rule.
pub fn is_source(p: &Path) -> bool {
    crate::decode::is_raw(p) || is_baked(p)
}

/// The baked half of [`is_source`], on its own — what the web server's
/// add-path and upload gates ask, and what the GUI's file dialog lists
/// alongside the RAW set.
pub fn is_baked(p: &Path) -> bool {
    p.extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| BAKED_EXTS.iter().any(|b| x.eq_ignore_ascii_case(b)))
}

/// Every extension the app opens, RAW and baked, for the surfaces that need a
/// LIST rather than a predicate (a file dialog's filter, an `<input accept>`).
/// Derived, never typed.
pub fn photo_exts() -> Vec<&'static str> {
    crate::decode::RAW_EXTS.iter().chain(BAKED_EXTS.iter()).copied().collect()
}

/// Like [`find_raws`] but also includes already-baked images (PNG/TIFF/JPEG), so
/// the web UI can browse and edit LR/PS-denoised exports alongside RAWs. Sorted.
pub fn find_sources(dir: &Path) -> Result<Vec<PathBuf>> {
    walk_photos(dir, is_source)
}

/// [`find_sources`], plus the number of unreadable entries the scan skipped —
/// the GUI folder scan consumes the count (stderr already names each one).
pub fn find_sources_counted(dir: &Path) -> Result<(Vec<PathBuf>, usize)> {
    walk_photos_counted(dir, is_source)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **v1.5.0 F5, reversing R29's ruling** (user decision 2026-09-17): the
    /// switch is OBEYED. `crs:LensProfileEnable="0"` is a document Lightroom
    /// drew with no lens correction, so the three profile toggles come off with
    /// the warp.
    ///
    /// R29 left them on because our knots came from the CAMERA and Lightroom's
    /// switch is about ADOBE's profile. Two things answered that: v1.5.0 renders
    /// Adobe's `.lcp` itself, so for a body with no in-camera metadata the
    /// switch is about the very knots we hold; and the old split left the mask
    /// chain in the uncorrected frame (`retain_disabled_linear_handle_warp`)
    /// while the pixels beside it were corrected, which was incoherent whatever
    /// Lightroom did.
    #[test]
    fn a_disabled_sidecar_switches_the_profile_correction_off_too() {
        // A profile with all three components, standing in for the photograph's
        // own metadata — `fresh_lens_profile` cannot read a RAW that is not
        // there, so the toggles are set here and the SIDECAR arm is what is
        // under test.
        let raw = std::env::temp_dir().join("f5-no-such-photo.arw");
        let off = r#"<x:xmpmeta><rdf:RDF><rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:LensProfileEnable="0" crs:Version="15.0"></rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let on = off.replace(r#"crs:LensProfileEnable="0""#, r#"crs:LensProfileEnable="1""#);
        assert_eq!(crate::xmp::lens_profile_enabled(off), Some(false), "premise: the switch reads");

        let stamped = |sidecar: Option<&str>| {
            let mut p = fresh_lens_profile(&raw);
            // The state `fresh_lens_profile` would have reached on a real Sony:
            // knots present, every component on.
            p.vignette = vec![1.0, 1.2];
            p.distortion = vec![1.0, 0.96];
            p.ca_r = vec![1.0005; 4];
            p.ca_b = vec![0.9995; 4];
            p.vignette_on = true;
            p.distortion_on = true;
            p.ca_on = true;
            if let Some(x) = sidecar {
                // The REAL function, not a copy of it — copying it here is what
                // let a mutation of the engine pass this test.
                obey_sidecar_lens_switches(&mut p, x, true);
            }
            p
        };
        // The premise, so the claim below cannot go vacuous: with no sidecar
        // the sketch really does carry all three components ON.
        let armed = stamped(None);
        assert_eq!(
            (armed.vignette_on, armed.distortion_on, armed.ca_on),
            (true, true, true),
            "premise: the probe profile has every component on before the switch is read"
        );
        // And the claim: the same profile, through the switch, has vignetting
        // and distortion off — and the camera's CA ON, as Camera Raw keeps it.
        let disabled = stamped(Some(off));
        assert_eq!(
            (disabled.vignette_on, disabled.distortion_on, disabled.ca_on),
            (false, false, true),
            "a disabled sidecar switches the profile's light and geometry off, not the camera's CA"
        );
        // The lens setup: a hand-picked profile (Custom) takes the camera's CA
        // away, Lightroom's default setup leaves it.
        let custom = on.replace("crs:Version", r#"crs:LensProfileSetup="Custom" crs:Version"#);
        let defaults = on.replace("crs:Version", r#"crs:LensProfileSetup="LensDefaults" crs:Version"#);
        assert!(!stamped(Some(&custom)).ca_on, "Custom: no camera CA");
        assert!(stamped(Some(&defaults)).ca_on, "LensDefaults: the camera's CA");
        let custom_off = custom.replace(r#"crs:LensProfileEnable="1""#, r#"crs:LensProfileEnable="0""#);
        assert!(!stamped(Some(&custom_off)).ca_on, "Custom with the profile off: still none");
        // Custom naming nothing this pool has: no profile correction at all.
        // The probe photo resolves no Adobe profile, so `adobe` is `None` here.
        let c = stamped(Some(&custom));
        assert_eq!((c.vignette_on, c.distortion_on, c.ca_on), (false, false, false), "Custom, unresolved");
        // Resolved, the profile stays and only the camera's CA goes.
        let resolved = |pool: bool, adobe: bool| {
            let mut p = stamped(None);
            p.adobe = adobe.then(|| crate::recipe::AdobeLensProfile { name: "n".into(), filename: "f.lcp".into() });
            obey_sidecar_lens_switches(&mut p, &custom, pool);
            (p.vignette_on, p.distortion_on, p.ca_on)
        };
        assert_eq!(resolved(true, true), (true, true, false), "Custom, resolved");
        assert_eq!(resolved(false, false), (true, true, false), "no pool here: the name is unknown, not absent");
        // The claim, through the real function rather than the sketch above:
        // a document that says nothing, and one that says "1", leave the
        // photograph's own toggles exactly as they were.
        for doc in [None, Some(on.as_str())] {
            let p = fresh_lens_profile_for_sidecar(&raw, doc);
            let fresh = fresh_lens_profile(&raw);
            assert_eq!(
                (p.vignette_on, p.distortion_on, p.ca_on),
                (fresh.vignette_on, fresh.distortion_on, fresh.ca_on),
                "a switch that is absent or ON says nothing about the toggles"
            );
        }
        let p = fresh_lens_profile_for_sidecar(&raw, Some(off));
        assert_eq!(
            (p.vignette_on, p.distortion_on, p.ca_on),
            (false, false, false),
            "the switch is obeyed"
        );
        // And the coherence that was the real defect: the mask frame and the
        // PIXEL frame now say the same thing. With the toggles off there is no
        // geometry to resample, so `MaskFrame::downstream` and the render agree
        // that the stored frame IS the delivered frame.
        let sketch = stamped(Some(off));
        assert!(!sketch.distortion_on, "no distortion, so the green pixels stay in the stored frame");
        assert!(sketch.mask_warp.is_empty(), "…which is exactly what the empty warp asserts");
        assert_eq!(
            sketch.mask_warp_src,
            crate::recipe::MaskWarpSource::DisabledInSidecar,
            "…and the stamp still says WHY it is identity, which is the difference \
             between this state and a lens nobody has a profile for"
        );
        // The manual controls are NOT the profile and are untouched: Lightroom's
        // own switch does not turn its Manual tab off either.
        let manual = EditRecipe {
            ca_r: 8.0,
            lens_distortion: -20.0,
            lens_vignette: 30.0,
            lens_profile: sketch.clone(),
            ..Default::default()
        };
        assert!(
            crate::render::geometry_profile(&manual).ca_on,
            "the manual CA pair still composes its own geometry"
        );
    }

    /// R29 Batch-3. `crs:LensProfileEnable="0"` is a REASON, not an absence:
    /// Lightroom drew no lens correction, so the frame it stored a mask in is
    /// the frame it exported that mask into and an identity warp is CORRECT.
    ///
    /// The distinction is the whole point of the variant — a photographer
    /// looking at `Absent` should go looking for a profile, and one looking at
    /// `DisabledInSidecar` should not.
    #[test]
    fn a_sidecar_that_switched_the_lens_profile_off_names_its_identity_warp() {
        use crate::recipe::MaskWarpSource;
        // No RAW behind it: `fresh_lens_profile` answers `Absent` for a path it
        // cannot read, which is the baseline this test moves off.
        let raw = std::env::temp_dir().join("r29b3-no-such-photo.arw");
        assert_eq!(fresh_lens_profile(&raw).mask_warp_src, MaskWarpSource::Absent);
        assert_eq!(
            fresh_lens_profile_for_sidecar(&raw, None).mask_warp_src,
            MaskWarpSource::Absent,
            "no document = no opinion"
        );
        let off = r#"<x:xmpmeta><rdf:RDF><rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:LensProfileEnable="0" crs:Version="15.0"></rdf:Description></rdf:RDF></x:xmpmeta>"#;
        let on = off.replace(r#"crs:LensProfileEnable="0""#, r#"crs:LensProfileEnable="1""#);
        // PREMISE: the reader really sees the switch, or the assertion below
        // would pass against a document it failed to parse.
        assert_eq!(crate::xmp::lens_profile_enabled(off), Some(false));
        assert_eq!(crate::xmp::lens_profile_enabled(&on), Some(true));
        assert_eq!(
            fresh_lens_profile_for_sidecar(&raw, Some(off)).mask_warp_src,
            MaskWarpSource::DisabledInSidecar
        );
        // ON does NOT overwrite the answer the photograph gave: the switch can
        // only say "the frames coincide", never "a warp exists".
        assert_eq!(
            fresh_lens_profile_for_sidecar(&raw, Some(&on)).mask_warp_src,
            MaskWarpSource::Absent
        );
        // The photographer's own toggles are untouched either way — reading
        // Lightroom's switch as an instruction would silently overwrite them.
        let p = fresh_lens_profile_for_sidecar(&raw, Some(off));
        assert!(p.mask_warp.is_empty() && !p.distortion_on && !p.vignette_on && !p.ca_on);
    }

    #[test]
    fn disabled_sidecar_retains_the_camera_map_only_for_linear_handles() {
        use crate::recipe::{LensProfile, MaskWarpSource, MaskWarpCenter};

        let solved = (0..crate::recipe::MASK_WARP_KNOTS)
            .map(|i| 0.975 + 0.06 * i as f32 / (crate::recipe::MASK_WARP_KNOTS - 1) as f32)
            .collect::<Vec<_>>();
        let centre = MaskWarpCenter {
            stored_px: [4768.0, 3168.0],
            stored_dims: [9504.0, 6336.0],
        };
        let mut profile = LensProfile {
            mask_warp: solved.clone(),
            mask_warp_src: MaskWarpSource::CameraMetadata,
            mask_warp_center: Some(centre),
            ..Default::default()
        };

        retain_disabled_linear_handle_warp(&mut profile);
        profile.clamp();

        assert!(profile.mask_warp.is_empty(), "disabled RADIAL must retain identity");
        assert_eq!(profile.mask_warp_src, MaskWarpSource::DisabledInSidecar);
        assert_eq!(profile.linear_handle_warp(), solved);
        assert_eq!(profile.mask_warp_center, Some(centre));

        // This is a persisted frame fact, not a transient import cache.
        let json = serde_json::to_string(&profile).unwrap();
        assert!(json.contains("\"linear_handle_warp\""), "{json}");
        let reopened: LensProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(reopened, profile);

        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        #[allow(dead_code)]
        struct PreLinearLensProfile {
            vignette: Vec<f32>,
            distortion: Vec<f32>,
            ca_r: Vec<f32>,
            ca_b: Vec<f32>,
            vignette_on: bool,
            distortion_on: bool,
            ca_on: bool,
            mask_warp: Vec<f32>,
            mask_warp_src: MaskWarpSource,
            mask_warp_center: Option<MaskWarpCenter>,
        }
        assert!(
            serde_json::from_str::<PreLinearLensProfile>(&json).is_err(),
            "an older strict reader must refuse the new frame fact"
        );

        let mut legacy_value: serde_json::Value = serde_json::from_str(&json).unwrap();
        legacy_value.as_object_mut().unwrap().remove("linear_handle_warp");
        let legacy: LensProfile = serde_json::from_value(legacy_value).unwrap();
        assert!(legacy.linear_handle_warp.is_empty(), "missing field defaults to legacy identity");
    }

    /// Both reverse-fit entry points take their source frame from ONE
    /// function, and neither re-declares its working edge.
    ///
    /// A source-text pin because there is no runtime seam: the CLI and the
    /// desktop worker each build their own `(source, base)` pair before any
    /// shared code is reached, which is exactly how they came to fit two
    /// different images of one capture — and the structural reading that
    /// picks Full vs Atmosphere is measured on whichever image the entry
    /// chose (real pair, 2026-09-10: embedded rendition 0.361 → Atmosphere,
    /// 2048-px neutral develop 0.276 → Full).
    #[test]
    fn both_reverse_fit_entries_take_their_source_frame_from_one_function() {
        let cli = production_text("src/main.rs");
        let gui = production_text("src/bin/gui/actions.rs");
        // The CLI picks its source arm in `match_source` (2026-09-26): a RAW's
        // frame is `fit_source`'s, and `match_cmd` takes its pair from there.
        assert!(
            cli.contains("return pipeline::fit_source(raw);")
                && cli.contains("let (mut src, fit_base) = match_source(raw, negative.as_deref())?;"),
            "the CLI match command must take its source frame from pipeline::fit_source"
        );
        assert!(
            gui.contains("pipeline::fit_source(p)?"),
            "the desktop reverse-fit must take its source frame from pipeline::fit_source"
        );
        for (name, text) in [("src/main.rs", &cli), ("src/bin/gui/actions.rs", &gui)] {
            assert!(
                !text.contains("SOURCE_EDGE: u32 ="),
                "{name} re-declares the fit's source edge — FIT_SOURCE_EDGE has one home"
            );
        }
        assert_eq!(FIT_SOURCE_EDGE, 2048, "the working edge both entries quote");
    }

    /// A sensor-frame picture with structure at every scale the geometry
    /// probe reads: random blocks of three sizes, deterministic per `seed`.
    fn sensor_texture(w: u32, h: u32, seed: u64) -> image::DynamicImage {
        let mut s = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let mut next = move || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 33) as f32) / (1u64 << 31) as f32
        };
        let grids: Vec<(u32, Vec<f32>)> = [7u32, 19, 53]
            .iter()
            .map(|&b| (b, (0..(w / b + 1) * (h / b + 1) * 3).map(|_| next()).collect()))
            .collect();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(w, h, |x, y| {
            let mut px = [0.0f32; 3];
            for (b, cells) in &grids {
                let i = ((y / b) * (w / b + 1) + x / b) as usize * 3;
                for c in 0..3 {
                    px[c] += cells[i + c] / 3.0;
                }
            }
            image::Rgb(px.map(|v| (40.0 + 180.0 * v).round() as u8))
        }))
    }

    /// The calibration of a lens whose profile moves the frame as much as the
    /// calibration pair that exposed the misalignment (its in-camera knots).
    fn distorting_base() -> EditRecipe {
        EditRecipe {
            lens_profile: crate::recipe::LensProfile {
                distortion: vec![
                    1.0, 1.0002441, 1.0008545, 1.0019531, 1.00354, 1.0054932, 1.0078735, 1.0108643,
                    1.0143433, 1.0183105, 1.0228271, 1.027832, 1.0335693, 1.0397949, 1.0466919,
                    1.0542603,
                ],
                distortion_on: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// A Lightroom-style export of `src` made WITH the profile on: the same
    /// look, moved through the geometry stage the final render runs.
    fn corrected_export(src: &image::DynamicImage, base: &EditRecipe) -> image::DynamicImage {
        let look = crate::render::develop_preview(src, base);
        image::DynamicImage::ImageRgb8(
            crate::render::apply_lens_geometry(&look, &crate::render::geometry_profile(base), 0.0).to_rgb8(),
        )
    }

    /// THE defect: the fit paired a lens-corrected target with its
    /// uncorrected sensor frame, every pixel with a neighbour (on the
    /// calibration pair ±10 px at the corners of 1000 px, alignment peaks
    /// 0.06–0.17). After `fit_target` the SOURCE the fit pairs is in the
    /// target's lens-corrected frame — moved there by the engine's own
    /// geometry stage, the target untouched: every probe patch sits at shift 0
    /// with a high peak, and the structural reading of the pair falls with it.
    #[test]
    fn a_lens_corrected_target_is_paired_in_the_corrected_frame() {
        let pixels = sensor_texture(1200, 800, 39);
        let mut base = distorting_base();
        let target = corrected_export(&pixels, &base);
        let shot = |img: &image::DynamicImage| img.resize_exact(1000, 667, image::imageops::FilterType::Lanczos3);
        let look_base = base.clone();
        let look = |img: &image::DynamicImage| crate::render::develop_preview(&shot(img), &look_base);
        let before = patch_alignment(&shot(&target), &look(&pixels));
        assert!(
            before.iter().any(|r| (r.1, r.2) != (0, 0)),
            "premise: as exported the target is off the sensor frame: {before:?}"
        );
        let mut src = crate::render::Plate::baked(pixels.clone());
        assert!(!src.corrected(), "premise: a sensor-frame source");
        let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");
        let TargetGeometry::Corrected { corrected, as_shot } = fitted.geometry else {
            panic!("a corrected export reads corrected: {:?}", fitted.geometry)
        };
        assert!(corrected >= GEOMETRY_WIN_RATIO * as_shot, "{corrected} vs {as_shot}");
        assert!(base.lens_profile.distortion_on, "the recipe keeps the correction the target was made with");
        assert_eq!(fitted.image.as_bytes(), target.as_bytes(), "the target is paired as it was exported");
        assert!(src.corrected(), "the source now says it is in the corrected frame");
        let after = patch_alignment(&shot(&target), &look(&src));
        for (peak, dy, dx) in &after {
            assert_eq!((*dy, *dx), (0, 0), "every patch aligned: {after:?}");
            assert!(*peak > 0.3, "and by a clear peak: {after:?}");
        }
        let (raw, moved) = (
            crate::fit::fit_recipe_from(&pixels, &target, &base),
            crate::fit::fit_recipe_from(&src, &target, &base),
        );
        let d = |r: &crate::fit::FitReport| r.divergence.map_or(f32::NAN, |d| d.d);
        assert!(
            d(&moved) < d(&raw),
            "the pair the fit reads is structurally closer once aligned: {} -> {}",
            d(&raw),
            d(&moved)
        );
    }

    /// A source ALREADY in the corrected frame (a RAW whose camera stage
    /// resamples the lens, a master marked so) is paired with a corrected
    /// export as both stand: nothing is moved on either side.
    #[test]
    fn a_corrected_source_pairs_a_corrected_target_as_both_stand() {
        let pixels = sensor_texture(1200, 800, 43);
        let mut base = distorting_base();
        let target = corrected_export(&pixels, &base);
        let corrected_pixels = crate::render::apply_lens_geometry(&pixels, &crate::render::geometry_profile(&base), 0.0);
        let mut src = crate::render::Plate::baked_in(corrected_pixels.clone(), true);
        let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");
        assert!(matches!(fitted.geometry, TargetGeometry::Corrected { .. }), "{:?}", fitted.geometry);
        assert!(src.corrected());
        assert_eq!(src.as_bytes(), corrected_pixels.as_bytes(), "the source is not moved again");
        assert_eq!(fitted.image.as_bytes(), target.as_bytes(), "nor is the target");
        assert!(base.lens_profile.distortion_on);
    }

    /// …and an export made with the profile OFF over a corrected MASTER, which
    /// has no sensor-frame develop to go back to, is said to be undecided
    /// rather than paired a lens field off with the profile switched off.
    #[test]
    fn an_uncorrected_target_over_a_corrected_master_is_undecided() {
        let pixels = sensor_texture(1200, 800, 45);
        let mut base = distorting_base();
        let target = crate::render::develop_preview(&pixels, &base);
        let corrected_pixels = crate::render::apply_lens_geometry(&pixels, &crate::render::geometry_profile(&base), 0.0);
        let mut src = crate::render::Plate::baked_in(corrected_pixels, true);
        let was = base.clone();
        let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");
        let TargetGeometry::Ambiguous { corrected, as_shot } = fitted.geometry else {
            panic!("an as-shot export over a corrected master: {:?}", fitted.geometry)
        };
        assert!(as_shot >= GEOMETRY_WIN_RATIO * corrected, "it does read as shot: {as_shot} vs {corrected}");
        assert_eq!(base, was, "the profile is left as it was");
    }

    /// A target the probe cannot place — nothing in it is the source's
    /// structure (a repainted sky, a generated reference) — is undecided, and
    /// the fit then judges the frame it SHIPS (v1.18.0, J133): the profile is
    /// left on, so the recipe renders the corrected frame, and the
    /// sensor-frame source is moved there by the engine's own geometry stage,
    /// exactly as for a target that reads corrected. Until then the source
    /// stayed in the sensor frame: every candidate was read in one frame and
    /// exported in the other. A source already in the corrected frame is not
    /// moved again.
    #[test]
    fn an_undecided_target_is_paired_in_the_frame_the_profile_renders() {
        let pixels = sensor_texture(1200, 800, 47);
        let mut base = distorting_base();
        let was = base.clone();
        let target = sensor_texture(1200, 800, 48);
        let mut src = crate::render::Plate::baked(pixels.clone());
        assert!(!src.corrected(), "premise: a sensor-frame source");
        let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");
        assert!(
            matches!(fitted.geometry, TargetGeometry::Ambiguous { .. }),
            "another scene aligns neither way: {:?}",
            fitted.geometry
        );
        assert_eq!(base, was, "the profile is left as it was");
        assert_eq!(fitted.image.as_bytes(), target.as_bytes(), "the target is paired as it stands");
        assert!(src.corrected(), "the source is in the frame the profile renders");
        let moved = crate::render::apply_lens_geometry(&pixels, &crate::render::geometry_profile(&base), 0.0);
        assert_eq!(src.as_bytes(), moved.as_bytes(), "moved there by the engine's own geometry stage");
        let mut again = crate::render::Plate::baked_in(moved.clone(), true);
        let refit = fit_target(&mut again, None, &target, &mut base).expect("no RAW to develop");
        assert!(matches!(refit.geometry, TargetGeometry::Ambiguous { .. }), "{:?}", refit.geometry);
        assert_eq!(again.as_bytes(), moved.as_bytes(), "a corrected source stays as it stands");
    }

    /// The other answer: a target exported with the profile OFF keeps the
    /// sensor geometry. It is paired byte-for-byte as it stands — no alpha,
    /// so the fit's evidence is the evidence it always was — and the recipe
    /// stops drawing the profile's distortion and CA, so the render keeps the
    /// geometry the target has.
    #[test]
    fn an_uncorrected_target_keeps_its_evidence_and_drops_the_profile_geometry() {
        let src = sensor_texture(1200, 800, 41);
        let mut base = distorting_base();
        base.lens_profile.ca_r = vec![1.0, 1.0002];
        base.lens_profile.ca_b = vec![1.0, 0.9998];
        base.lens_profile.ca_on = true;
        let before_base = base.clone();
        let target = crate::render::develop_preview(&src, &base);
        let mut src = crate::render::Plate::baked(src);
        let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");
        assert!(
            matches!(fitted.geometry, TargetGeometry::AsShot { .. }),
            "an as-shot export reads as shot: {:?}",
            fitted.geometry
        );
        assert_eq!(fitted.image.as_bytes(), target.as_bytes(), "paired as it stands");
        assert!(crate::fit::presence_of(&fitted.image).is_none(), "present everywhere");
        assert!(!base.lens_profile.distortion_on && !base.lens_profile.ca_on);
        assert_eq!(
            EditRecipe { lens_profile: before_base.lens_profile.clone(), ..base.clone() },
            before_base,
            "nothing but the two geometry switches moved"
        );
        assert_eq!(base.lens_profile.vignette_on, before_base.lens_profile.vignette_on);
        let (was, now) = (
            crate::fit::fit_recipe_from(&src, &target, &before_base),
            crate::fit::fit_recipe_from(&src, &fitted.image, &base),
        );
        assert_eq!(was.err_before.to_bits(), now.err_before.to_bits(), "the same evidence, to the bit");
        assert_eq!(was.divergence, now.divergence);
    }

    /// A calibration that moves no pixel asks no question: the target is the
    /// one the fit always had and the base is untouched — the path every RAW
    /// with no distortion knots, and every bare raster, runs.
    #[test]
    fn a_calibration_with_no_geometry_leaves_the_pair_as_it_was() {
        let mut src = crate::render::Plate::baked(sensor_texture(600, 400, 7));
        let target = sensor_texture(600, 400, 8);
        for lens_profile in [
            crate::recipe::LensProfile::default(),
            crate::recipe::LensProfile { vignette: vec![1.0, 1.2], vignette_on: true, ..Default::default() },
        ] {
            let mut base = EditRecipe { lens_profile, ..Default::default() };
            let was = base.clone();
            let fitted = fit_target(&mut src, None, &target, &mut base).expect("no RAW to develop");
            assert_eq!(fitted.geometry, TargetGeometry::Unmoved);
            assert_eq!(fitted.image.as_bytes(), target.as_bytes());
            assert_eq!(base, was);
        }
    }

    /// The ring a corrected target leaves in the sensor frame carries no
    /// evidence. Fill it with a colour the source never has, then with
    /// another: the blind-move audit reads the same either way once presence
    /// rides with the target — and reads the ring as refusers when it does
    /// not.
    #[test]
    fn the_ring_outside_a_moved_target_is_absent_not_a_refuser() {
        let (w, h) = (384u32, 256u32);
        let src = sensor_texture(w, h, 3);
        let ring = |x: u32, y: u32| x < 32 || y < 32 || x >= w - 32 || y >= h - 32;
        let with_ring = |fill: [u8; 3]| {
            let s = src.to_rgb8();
            image::DynamicImage::ImageRgba8(image::RgbaImage::from_fn(w, h, |x, y| {
                let p = s.get_pixel(x, y).0;
                if ring(x, y) { image::Rgba([fill[0], fill[1], fill[2], 0]) } else { image::Rgba([p[0], p[1], p[2], 255]) }
            }))
        };
        let (a, b) = (with_ring([255, 0, 255]), with_ring([0, 255, 0]));
        let sp = crate::fit::pixels_of(&src);
        let lifted: Vec<[f32; 3]> = sp.iter().map(|p| p.map(|v| (v + 0.08).min(1.0))).collect();
        let model = |t: &image::DynamicImage, present: bool| {
            let p = if present { crate::fit::presence_of(t) } else { None };
            crate::fit::evidence_model_paired(&sp, &crate::fit::pixels_of(t), p.as_deref(), w, h)
        };
        let (ea, eb) = (model(&a, true), model(&b, true));
        assert!(ea.presence.is_some(), "premise: the ring is absent");
        let audit = |e: &crate::fit::EvidenceModel| {
            (
                crate::fit::moved_unsupported_luma_range_names(&sp, &lifted, e),
                crate::fit::moved_unsupported_hue_range_names(&sp, &lifted, e),
                crate::fit::withheld_range_names(e),
            )
        };
        assert_eq!(audit(&ea), audit(&eb), "whatever the ring holds, the audit reads the same");
        assert_eq!((audit(&ea).0, audit(&ea).1), (None, None), "and the field the target has pairs: nothing it moves is blind");
        let (na, nb) = (model(&a, false), model(&b, false));
        assert!(
            audit(&na) != audit(&ea) || audit(&nb) != audit(&eb),
            "premise: read as pixels, the ring is evidence — refusers or withheld ranges: {:?} / {:?}",
            audit(&na),
            audit(&nb)
        );
    }

    /// No zone may weigh a pixel the target has no counterpart for: scoped
    /// views of a model with presence give an absent pixel zero membership
    /// and zero weight, and the one place every producer's pair weights enter
    /// a zone's solve reads them through that rule.
    #[test]
    fn no_zone_pair_weight_survives_where_the_target_is_absent() {
        let (w, h) = (96u32, 64u32);
        let src = sensor_texture(w, h, 5);
        let sp = crate::fit::pixels_of(&src);
        let presence: Vec<f32> = (0..w * h).map(|i| f32::from(i % w >= 8)).collect();
        let e = crate::fit::evidence_model_paired(&sp, &sp, Some(&presence), w, h);
        let zone = vec![1.0f32; sp.len()];
        let scoped = e.scoped(&sp, &zone, &zone);
        for (i, p) in presence.iter().enumerate() {
            if *p == 0.0 {
                assert_eq!(scoped.source_membership[i], 0.0);
                assert_eq!(scoped.source_weights[i], 0.0);
                assert_eq!(scoped.target_weights[i], 0.0);
                assert_eq!(e.present_weights(&zone)[i], 0.0);
            }
        }
        let one_zone = production_text("src/fit_zoned/one_zone.rs");
        assert!(
            one_zone.contains("report.evidence.present_weights(&attachment.source_weights)")
                && one_zone.contains("report.evidence.present_weights(&attachment.target_weights)")
                && one_zone.contains("report.evidence.present_weights(&c.source)"),
            "attach_one_zone takes every pair weight through the presence rule"
        );
        assert_eq!(
            one_zone.matches("attachment.target_weights").count(),
            1,
            "…and reads the raw target weights nowhere else"
        );
    }

    /// …and what `fit_source` actually returns, where a RAW is available: the
    /// whole frame at the working edge, in the sensor frame.
    /// Env-gated on the private calibration corpus like every other test that
    /// needs a real negative; it prints its reason and passes when unset.
    #[test]
    fn the_fit_source_is_the_whole_frame_at_the_working_edge() {
        let Some(root) = crate::fit::calibration_corpus() else { return };
        let raw = root.join("source.arw");
        if !raw.is_file() {
            crate::test_skipped("fit_source geometry", "corpus has no source.arw");
            return;
        }
        let (frame, base) = fit_source(&raw).expect("a corpus RAW develops");
        assert_eq!(
            frame.width().max(frame.height()),
            FIT_SOURCE_EDGE,
            "the long edge is the working edge"
        );
        let sensor = crate::decode::frame_size(&raw).expect("sensor frame");
        assert!(
            crate::fit::same_frame_plausible_dims(
                (frame.width(), frame.height()),
                (sensor.0 as u32, sensor.1 as u32)
            ),
            "the fit source IS the whole frame, not an in-camera crop of it"
        );
        assert!(!frame.corrected(), "a RAW's fit source is in the sensor frame");
        assert_eq!(
            base,
            calibration_recipe(fit_calibration(&raw)),
            "…and the base it composes is the photo's calibration, nothing else"
        );
    }

    /// The PRODUCTION text of `rel`, with every `#[cfg(test)]` item removed.
    ///
    /// The cut is deliberately dumb, and reliable here for one stated reason:
    /// every `#[cfg(test)]` in the scanned files sits at column 0, and every
    /// top-level item in this codebase closes with a `}` at column 0 — so
    /// "from the attribute to the next line that is exactly `}`" is the item.
    /// A parser would be more general and would also have to know raw strings,
    /// nested block comments and lifetimes apart from char literals; the pinned
    /// counts below are what actually proves this cut landed where intended (a
    /// mis-cut moves them).
    ///
    /// It is also what lets this gate live inside one of the files it scans:
    /// its own registry table is `#[cfg(test)]`, so the scan cannot find it.
    fn production_text(rel: &str) -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // LF-normalised: this repo has MIXED line endings by design.
        // `src/render.rs` is read as the one text it was before it was split into files.
        let text = crate::lf_text(&if rel == "src/render.rs" {
            crate::render::engine_source()
        } else {
            std::fs::read_to_string(root.join(rel))
                .unwrap_or_else(|e| panic!("{rel}: source readable ({e})"))
        });
        let mut out = String::new();
        let (mut cursor, mut search) = (0usize, 0usize);
        while let Some(rel_at) = text[search..].find("\n#[cfg(test)]\n") {
            let at = search + rel_at + 1;
            let end = text[at..].find("\n}\n").map(|r| at + r + 3).unwrap_or(text.len());
            out.push_str(&text[cursor..at]);
            cursor = end;
            search = end;
        }
        out.push_str(&text[cursor..]);
        out
    }

    /// Every `<call>…;` statement in `text` opened by one of `openers`.
    ///
    /// Statement space, not raw offsets: the question is always "what does the
    /// call around this message look like", and a fragment can sit many lines
    /// below the call that raises it.
    fn statements(text: &str, openers: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for opener in openers {
            let mut from = 0usize;
            while let Some(rel) = text[from..].find(opener) {
                let start = from + rel;
                let end = start + text[start..].find(';').unwrap_or(text[start..].len() - 1);
                out.push(text[start..=end.min(text.len() - 1)].to_string());
                from = start + opener.len();
            }
        }
        out
    }

    /// R29-1 — THE DIAGNOSTICS-SINK GATE (successor of R28 Batch-5 5c's
    /// attribution gate, `every_worker_reachable_warning_names_its_photo`).
    ///
    /// `batch` defaults to `--jobs 3` and the pool orders STDOUT only, so every
    /// ungated `eprintln!` a worker could reach landed on a shared stderr in
    /// completion order. 5c made each of those lines NAME its photograph; that
    /// left the deeper half of adjudication F6 open — the caller could not
    /// route, suppress or order them, because they were hard-coded writes to
    /// the process's own stderr. R29-1 moved them onto [`crate::diag`], and
    /// this gate states the property that replaces "each line names a photo":
    ///
    /// 1. Each registered disclosure is raised through the SINK (`.warn(` /
    ///    `.emit(`), carrying its subject as data.
    /// 2. NONE of them is an `eprintln!` any more — the same fragment scanned
    ///    in `eprintln!` statement space must come back empty.
    /// 3. The develop chain's files hold no OTHER bare `eprintln!` than the
    ///    ones this table names and explains, so a new one cannot be added
    ///    without meeting the gate.
    ///
    /// A source scan, in the idiom this repo already uses for the store's
    /// capped-reader rule and the GUI font gate: the property is "no site
    /// forgot", which no behavioural test over one code path can state. The
    /// behavioural half lives beside it — `crate::diag`'s pool test proves the
    /// ORDER is the caller's, and `render`'s preview test proves the pure-pixel
    /// arm carries `Subject::PixelOnly`.
    ///
    /// Rows whose fragment is the CALL rather than a message ("warn(m)") are
    /// disclosures made of nothing but an interpolated value: there the count is
    /// the assertion, exactly as under 5c.
    #[test]
    fn every_worker_reachable_warning_flows_through_the_sink() {
        // (file, fragment, how many times it must be raised through the sink)
        const SITES: [(&str, &str, usize); 19] = [
            ("src/pipeline.rs", "AI proposer failed", 1),
            ("src/pipeline/references.rs", "reference search unavailable", 1),
            // The run-scoped `Once` line — 5c had to leave this one
            // un-stamped and say so in a comment; `Subject::Run` states it.
            ("src/pipeline/references.rs", "reference library unavailable (", 1),
            ("src/pipeline.rs", "recipe limits discarded {}", 1),
            ("src/pipeline.rs", "warn(msg.clone())", 1),
            // The projection's loss lines, masks and global controls
            // (`xmp_loss_lines`, 2026-10-26).
            ("src/pipeline.rs", "warn(line)", 1),
            // The clamp disclosure 5c's sweep MISSED, because it re-walked
            // three files and this one lives in a fourth.
            ("src/recipe.rs", "truncated {} curve point(s)", 1),

            ("src/render.rs", "could not embed the {space:?} ICC profile", 1),
            ("src/render.rs", "bitmap mask '{path}' could not be loaded", 1),
            ("src/render.rs", "bitmap mask '{path}' exceeds the", 1),
            // Three arms of the same aggregate-budget refusal, one loop.
            ("src/render.rs", "mask raster '{path}' skipped", 3),
            // v1.2.4's second sweep. The base-look family took a `&Diag` on an
            // `_in` form, so `produce_recipe` hands these its own sink and a
            // pooled worker's base-look lines land in that worker's block.
            ("src/pipeline.rs", "warn(note)", 1),
            ("src/pipeline.rs", "base look skipped: the embedded preview", 1),
            ("src/pipeline.rs", "base look skipped: too few pixels", 1),
            ("src/pipeline.rs", "base look skipped: the neutral develop", 1),
            // The folder SCAN. `Subject::Run`, because these happen before any
            // photograph has been identified — the stamp is empty and the bytes
            // on stderr are the ones that shipped.
            ("src/pipeline.rs", "skipping unreadable folder", 1),
            ("src/pipeline.rs", "skipping unreadable entry under", 1),
            ("src/pipeline.rs", "skipping unreadable entry {}", 1),
            // The decoder's approximate-demosaic disclosure.
            ("src/render.rs", "non-Bayer colour filter array", 1),
        ];
        let mut checked = 0usize;
        let mut scanned = 0usize;
        for (rel, fragment, want) in SITES {
            let text = production_text(rel);
            let sunk = statements(&text, &[".warn(", ".emit("]);
            scanned += sunk.len();
            let hits: Vec<&String> = sunk.iter().filter(|s| s.contains(fragment)).collect();
            assert_eq!(
                hits.len(),
                want,
                "{rel}: expected {want} sink call(s) carrying {fragment:?}, found {} — this \
                 gate has gone stale, or a disclosure left the channel and was re-spelled",
                hits.len()
            );
            // …and it must not ALSO still be an eprintln (a half-migrated site
            // would otherwise satisfy the row above and keep printing twice).
            let bare = statements(&text, &["eprintln!("]);
            let leaks: Vec<&String> = bare.iter().filter(|s| s.contains(fragment)).collect();
            assert!(
                leaks.is_empty(),
                "{rel}: {fragment:?} is still raised by a bare eprintln!:\n{}",
                leaks[0]
            );
            checked += hits.len();
        }
        // PREMISE: a scanner that matched nothing would pass vacuously.
        assert_eq!(checked, 21, "every registered site must have been inspected");
        assert!(scanned > 40, "the statement scanner found almost nothing: {scanned}");

        // THE CENSUS. What is left of `eprintln!` in the develop chain's own
        // files, why each survivor is not a sink case, and a pinned count so a
        // new one cannot slip in silently.
        //
        // * `src/diag.rs` = 1: the DEFAULT SINK itself. Every routed line ends
        //   here unless the caller says otherwise, and it is the only write to
        //   the process stderr the develop chain performs.
        // * `src/render.rs` = 4: progress notes of the develop, not
        //   disclosures about a photograph — the hot-pixel count and the three
        //   "AI denoise … on W×H" start lines (`render/source.rs`). They were
        //   `println!` until the pair CLI needed stdout for exactly one JSON
        //   document (`pair --json`), so they moved to stderr as they were.
        //   They say nothing the photographer has to act on, and routing them
        //   through the sink would put them into every collector (the
        //   window's, the batch's), where they have never been. A fifth needs
        //   the same justification, or the sink.
        // * `src/pipeline.rs` = 0, `src/recipe.rs` = 0:
        //   v1.2.4 finished the sweep R29-1 started. The base-look family took
        //   a `&Diag` on an `_in` form with the old signature kept as a
        //   wrapper, so the ~30 GUI/web/store call sites are unchanged while
        //   `produce_recipe` hands down its own sink; the folder scan raises
        //   `Subject::Run` lines (no photograph exists yet, and the empty stamp
        //   keeps the shipped bytes); the decoder's approximate-demosaic
        //   disclosure is bound to its photograph. The last two are routed but
        //   not injectable, which `crate::diag`'s module doc states as the
        //   decision and the reason.
        // * `src/main.rs` = 5: the SERIAL single-photo commands (`apply`'s
        //   clamp line and the import note on the .xmp it was handed;
        //   `match`'s two review lines), plus the line `library-build` ends
        //   its one-line progress meter with. One job, one thread, a printed
        //   header directly above — nothing to order and nobody to route to.
        //   The pooled `batch` worker has none. (No command but `apply`
        //   imports an .xmp, and none but `export-xmp` writes one.)
        const CENSUS: [(&str, usize); 5] = [
            ("src/diag.rs", 1),
            ("src/pipeline.rs", 0),
            ("src/render.rs", 4),
            ("src/main.rs", 5),
            ("src/recipe.rs", 0),
        ];
        for (rel, want) in CENSUS {
            let found = statements(&production_text(rel), &["eprintln!("]).len();
            assert_eq!(
                found,
                want,
                "{rel}: {found} bare eprintln!(s) in production code, registered {want} — a new \
                 one needs a row in this census explaining why it is not a sink case (or it \
                 needs to become one)"
            );
        }
    }

    /// The calibration a programmatic writer carries forward comes from the
    /// store alone: an .xmp beside the photo is an external source, so not
    /// even a NEWER one with a real edit vetoes the stored develop (it used
    /// to, while every open adopted such a file).
    #[test]
    fn saved_calibration_comes_from_the_store_alone() {
        let dir = std::env::temp_dir().join(format!("autoshade-pipeline-test-lr-calib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_lr_calib.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        std::fs::create_dir_all(&dev).unwrap();
        let stored = EditRecipe { exposure_ev: 0.5, ..Default::default() };
        std::fs::write(crate::store::recipe_target(&raw), serde_json::to_string(&stored).unwrap())
            .unwrap();

        // No sidecar: the stored develop answers (the common case).
        assert!(saved_recipe_snapshot(&raw, &crate::diag::photo(&raw)).is_some());

        // A NEWER Lightroom sidecar with a real edit does not veto it.
        let lr = raw.with_extension("xmp");
        std::fs::write(
            &lr,
            crate::xmp::recipe_to_xmp(&EditRecipe { contrast: 33.0, ..Default::default() }),
        )
        .unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&lr)
            .unwrap()
            .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(3600))
            .unwrap();
        let kept = saved_recipe_snapshot(&raw, &crate::diag::photo(&raw))
            .expect("a newer file beside the photo does not supersede the stored develop");
        assert_eq!(kept.exposure_ev, 0.5);

        // An unreadable one is not even looked at, so it says nothing either.
        std::fs::write(&lr, [0xFFu8, 0xFE, 0xC0, 0x00]).unwrap();
        let collector = crate::diag::Collector::new();
        let kept = saved_recipe_snapshot(&raw, &crate::diag::Diag::about(&collector, &raw))
            .expect("the store still answers");
        assert_eq!(kept.exposure_ev, 0.5);
        assert!(collector.take().is_empty(), "nothing to say about a file the store never reads");

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// 2026-11-19: a recipe.json from v1.18.3 or earlier leaves each of this
    /// module's doors with its mask Temp and Tint carried onto this build's
    /// scale — the calibration snapshot, the load funnel the web serves
    /// through, and the export door — and none of them rewrites the file it
    /// read. The import door rides along, both sides of its rule: a sidecar
    /// Lightroom wrote is the slider's own numbers and is NOT carried over;
    /// one an older AutoShade exported carries that build's develop and is.
    ///
    /// MUTATION THIS CATCHES: the carry-over dropped from any one of the
    /// three doors (that door hands Temp 48 on, about twice as strong as
    /// saved), the export door writing the older build's number for a develop
    /// whose slider now reads 25.6, the import door converting Lightroom's
    /// sidecar, or handing an older AutoShade's on as it stands.
    #[test]
    fn an_older_builds_saved_recipe_leaves_every_door_on_this_builds_mask_scale() {
        use crate::recipe::{is_v1_18_3_mask_wb_carried_over, MASK_WB_ERA, V1_18_3_MASK_WB};
        let dir = std::env::temp_dir().join(format!("autoshade-pipeline-test-mask-wb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_pipe_mask_wb.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        std::fs::create_dir_all(&dev).unwrap();
        std::fs::write(crate::store::recipe_target(&raw), V1_18_3_MASK_WB).unwrap();

        let snapshot = saved_recipe_snapshot(&raw, &crate::diag::photo(&raw)).expect("the store answers");
        assert!(is_v1_18_3_mask_wb_carried_over(&snapshot), "the calibration snapshot: {:?}", snapshot.masks);

        let mut loaded: EditRecipe = serde_json::from_str(V1_18_3_MASK_WB).unwrap();
        let first = migrate_loaded_recipe(&raw, &mut loaded);
        assert!(first.rescaled && first.any(), "the load funnel reports the change");
        assert_eq!(first.note(), None, "the picture is what it was: there is nothing to disclose");
        assert!(is_v1_18_3_mask_wb_carried_over(&loaded), "the load funnel: {:?}", loaded.masks);
        let second = migrate_loaded_recipe(&raw, &mut loaded);
        assert!(!second.rescaled && !second.any(), "…once");
        assert!(is_v1_18_3_mask_wb_carried_over(&loaded));

        let exported = saved_develop_for_xmp_export(&raw).expect("a saved develop exports");
        assert!(is_v1_18_3_mask_wb_carried_over(&exported), "the export door: {:?}", exported.masks);
        // The document carries the slider's number as this build shows it.
        let document = crate::xmp::recipe_to_xmp(&exported);
        let read_back = crate::xmp::xmp_to_recipe(&document);
        assert!(is_v1_18_3_mask_wb_carried_over(&read_back), "{:?}", read_back.masks);

        assert_eq!(
            std::fs::read_to_string(crate::store::recipe_target(&raw)).unwrap(),
            V1_18_3_MASK_WB,
            "no door rewrites the file it read"
        );

        // Saved by this build, then read again: every door finds it stamped.
        std::fs::write(crate::store::recipe_target(&raw), serde_json::to_string(&exported).unwrap()).unwrap();
        let reread = saved_recipe_snapshot(&raw, &crate::diag::photo(&raw)).expect("the store answers");
        assert!(is_v1_18_3_mask_wb_carried_over(&reread), "a saved recipe is not carried over twice");
        assert!(is_v1_18_3_mask_wb_carried_over(&saved_develop_for_xmp_export(&raw).unwrap()));

        // A SIDECAR Lightroom wrote (no payload) is not a saved recipe: its
        // Temp and Tint are the slider's numbers and are taken as they stand…
        let wb = |r: &EditRecipe| (r.masks[0].temperature, r.masks[0].tint, r.mask_wb_era);
        let slider = EditRecipe {
            masks: vec![crate::recipe::LocalAdjustment { temperature: 48.0, tint: -20.0, ..Default::default() }],
            ..Default::default()
        };
        let lightrooms = crate::xmp::bare_document(&slider, None);
        assert!(!lightrooms.contains("asr:Recipe="), "premise: no AutoShade payload");
        let (temperature, tint, era) = wb(&import_xmp(&raw, &lightrooms, crate::diag::silent()).recipe);
        // A fresh import is born current: the scale AND the radial convention.
        assert!((temperature - 48.0).abs() < 1e-3 && (tint + 20.0).abs() < 1e-3 && era == crate::recipe::MASK_RADIAL_ERA, "{temperature} {tint}");
        assert!(MASK_WB_ERA < era);
        // …while one an older AutoShade exported carries that build's develop
        // (a payload that names no scale), and imports as that develop's own
        // recipe.json reads: carried over, once (2026-11-20; `xmp::payload`'s
        // own test pins the leaf-by-leaf rule and the picture).
        let mut older = slider.clone();
        older.mask_wb_era = 0;
        let older_export = crate::xmp::recipe_to_xmp(&older);
        assert!(older_export.contains("asr:Recipe="), "premise: the document carries the develop itself");
        let imported = import_xmp(&raw, &older_export, crate::diag::silent()).recipe;
        let mut saved = older.clone();
        assert!(saved.convert_legacy_mask_wb(), "premise: the saved develop's numbers move");
        // It holds no turned radial, so the import stamps it fully current.
        saved.mask_wb_era = crate::recipe::MASK_RADIAL_ERA;
        assert_eq!(wb(&imported), wb(&saved), "the sidecar reads as the develop it was exported from");
        assert!((imported.masks[0].temperature - 25.6).abs() < 1e-3 && (imported.masks[0].tint + 10.0).abs() < 1e-3);

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// The radial half of the load door (2026-12-19): a turned radial an older
    /// build saved is restated in the photo's DISPLAY frame — the header's
    /// shape, turned by the photographer's quarter turns — exactly as
    /// `render::legacy_radial_to_pixel` restates it on that frame; it happens
    /// once; a recipe with no turned radial is stamped without the photo; and
    /// a photo whose frame cannot be read leaves recipe and stamp alone.
    #[test]
    fn the_load_door_restates_an_older_builds_turned_radials_in_the_photos_frame() {
        use crate::recipe::{MaskGeometry, MASK_RADIAL_ERA, MASK_WB_ERA};
        let dir = std::env::temp_dir().join(format!("autoshade-pipeline-test-radial-era-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("wide.png");
        image::RgbImage::from_pixel(300, 200, image::Rgb([90, 90, 90])).save(&photo).unwrap();
        let turned = MaskGeometry::Radial {
            top: 0.2, left: 0.1, bottom: 0.5, right: 0.6, feather: 0.4, roundness: 0.0, flipped: false, angle: 30.0,
            midpoint: 50.0, mask_version: 2,
        };
        let older = |g: MaskGeometry, quarter_turns: u8| EditRecipe {
            mask_wb_era: MASK_WB_ERA,
            quarter_turns,
            masks: vec![crate::recipe::LocalAdjustment { mask: g, ..Default::default() }],
            ..Default::default()
        };
        for (quarter_turns, aspect) in [(0u8, 1.5f32), (1, 200.0 / 300.0)] {
            let mut r = older(turned.clone(), quarter_turns);
            assert!(convert_legacy_masks(&photo, &mut r), "a turned radial moves");
            let mut want = turned.clone();
            crate::render::legacy_radial_to_pixel(&mut want, aspect);
            assert_eq!(r.masks[0].mask, want, "{quarter_turns} quarter turn(s): converted on the {aspect} frame");
            assert_eq!(r.mask_wb_era, MASK_RADIAL_ERA);
            let once = r.clone();
            assert!(!convert_legacy_masks(&photo, &mut r));
            assert_eq!(r, once, "once");
        }
        // Nothing turned: stamped without a photo to read.
        let flat = MaskGeometry::Radial {
            top: 0.2, left: 0.1, bottom: 0.5, right: 0.6, feather: 0.4, roundness: 0.0, flipped: false, angle: 0.0,
            midpoint: 50.0, mask_version: 2,
        };
        let mut r = older(flat.clone(), 0);
        assert!(!convert_legacy_masks(&dir.join("no-such-photo.arw"), &mut r));
        assert_eq!((r.mask_wb_era, &r.masks[0].mask), (MASK_RADIAL_ERA, &flat));
        // A frame that cannot be read: nothing moves, nothing is stamped.
        let mut r = older(turned.clone(), 0);
        assert!(!convert_legacy_masks(&dir.join("no-such-photo.arw"), &mut r));
        assert_eq!((r.mask_wb_era, &r.masks[0].mask), (MASK_WB_ERA, &turned));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn guard_refuses_writes_into_the_source_library() {
        // The library fixture is spelled from the host's own ROOT. `D:/…` is
        // an absolute, prefix-rooted path on Windows and a plain RELATIVE
        // directory literally named `D:` everywhere else — where the
        // root-level `..` case below folds to a cwd sibling instead of
        // bumping against a root, so the regression this test exists for
        // could not even be spelled and the guard (correctly) allowed the
        // write. That is how it failed on both Unix legs of CI run
        // 32398395462. The GUARD is portable as it stands: `normalize_lexical`
        // folds `..` against `Component::RootDir` and `Component::Prefix`
        // alike, which is `/` on Unix and `D:` on Windows — only the fixture
        // spelling was Windows-only.
        #[cfg(windows)]
        const ROOT: &str = "D:/";
        #[cfg(not(windows))]
        const ROOT: &str = "/";
        // A RAW living in the (read-only) photo library.
        let lib = PathBuf::from(ROOT).join("Photography/Raw/2024/Trip");
        let raw = lib.join("DSC0001.ARW");
        // Writing a sibling INTO that folder must be refused.
        let sibling = lib.join("DSC0001.developed.tif");
        assert!(guard_readonly(&sibling, &raw).is_err(), "must refuse a sibling write");
        // A subfolder under the RAW's folder is refused too.
        let under = lib.join("out/DSC0001.tif");
        assert!(guard_readonly(&under, &raw).is_err(), "must refuse a subfolder write");
        // The default ./out (outside the library) is allowed.
        let safe = default_out(&raw, "developed", "tif");
        assert!(guard_readonly(&safe, &raw).is_ok(), "./out must be allowed");
        // A source that itself lives in OUR ./out (e.g. `match` on an exported
        // preview) may be written beside — the guard protects the library only.
        let out_src = Path::new("out/DSC0001.preview.jpg");
        let out_dst = Path::new("out/DSC0001.matched.json");
        assert!(guard_readonly(out_dst, out_src).is_ok(), "our ./out is always writable");
        // A `..` bumping against the ROOT must fold like the filesystem does
        // ("D:/../Photography" = "D:/Photography", "/../Photography" =
        // "/Photography") — popping the root used to produce the
        // drive-relative "D:Photography", which dodged every starts_with
        // check and slipped a library write past the guard.
        //
        // The UNIX half of that fold is provable on any host, and is proven
        // here rather than only in CI: `Path` parses "/x" into RootDir +
        // Normal on Windows too, so `normalize_lexical`'s RootDir arm runs
        // everywhere. The reverse does NOT hold — "D:" is a `Prefix` only on
        // Windows and a plain directory name elsewhere — which is exactly why
        // the fixture above has to be spelled per platform.
        assert_eq!(
            normalize_lexical(Path::new("/../Photography/x")),
            PathBuf::from("/Photography/x"),
            "the root's parent is the root"
        );
        let root_dodge = PathBuf::from(ROOT).join("../Photography/Raw/2024/Trip/DSC0001.x.tif");
        assert!(
            guard_readonly(&root_dodge, &raw).is_err(),
            "a root-level .. must not bypass the library guard"
        );
    }

    /// find_raws must accept EVERY format decode::is_raw does (one definition of
    /// "a RAW" app-wide) and nothing else — a Canon/Nikon library used to scan
    /// as empty for batch/eval.
    ///
    /// R27: the RAW set went from 9 extensions to 24, so the fixture is
    /// GENERATED from `decode::RAW_EXTS` rather than re-typed. A hand-written
    /// list here would only have proven that the test agrees with itself.
    /// Case and recursion are still exercised explicitly.
    ///
    /// MUTATION THIS CATCHES: give `find_raws` its own extension `matches!`
    /// instead of `decode::is_raw` and every format the two disagree on shows
    /// up by name.
    #[test]
    fn find_raws_accepts_every_raw_format_the_app_can_decode() {
        let dir = std::env::temp_dir().join(format!("autoshade_find_raws_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).expect("temp dir");
        // One file per RAW extension, alternating case so a case-sensitive
        // predicate fails on half of them rather than none.
        let mut expected: Vec<String> = Vec::new();
        for (i, ext) in decode::RAW_EXTS.iter().enumerate() {
            let ext = if i % 2 == 0 { ext.to_ascii_uppercase() } else { (*ext).to_string() };
            let name = format!("shot{i}.{ext}");
            // Every other one goes in the subdirectory, so recursion is
            // exercised across the whole set and not just once.
            let at = if i % 3 == 0 { dir.join("sub").join(&name) } else { dir.join(&name) };
            std::fs::write(&at, b"").expect("write");
            expected.push(name.to_lowercase());
        }
        for name in ["note.txt", "baked.png", "export.jpg", "shot.webp", "DSC0001.xmp"] {
            std::fs::write(dir.join(name), b"").expect("write");
        }

        let found = find_raws(&dir).expect("scan");
        let mut names: Vec<String> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_lowercase())
            .collect();
        names.sort();
        expected.sort();
        assert_eq!(
            names, expected,
            "find_raws must see every RAW format (case-insensitive, recursive) and no baked/sidecar files"
        );
        assert!(found.iter().all(|p| decode::is_raw(p)), "one RAW predicate, app-wide");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R27 A2, tier 2 — every extension list in the tree is the SAME two
    /// lists, and the two lists do not overlap.
    ///
    /// Four surfaces used to keep their own hand-typed copy (`is_source`
    /// here, `serve::is_baked_ext`, the GUI's `PHOTO_EXTS`, the web `accept`
    /// attribute) with no test relating any of them; the format-support map
    /// counted the duplication at four and found one already drifted. Three of
    /// the four are now derivations, which makes drift impossible rather than
    /// merely detectable; the fourth (the static HTML) is pinned by
    /// `serve::tests::the_web_accept_list_matches_the_formats_the_app_opens`.
    /// This test guards the properties the derivations rest on.
    ///
    /// MUTATION THIS CATCHES: add `"tif"` to `decode::RAW_EXTS` (the tempting
    /// "fix" for a `.tif`-named DNG — see `decode::raw_in_tiff_clothing` for
    /// why that is the wrong direction) and the disjointness assertion fires
    /// before a single baked TIFF is misrouted into the RAW engine.
    #[test]
    fn one_raw_list_and_one_baked_list_serve_every_surface() {
        // Disjoint: an extension that claimed to be both would make
        // `is_source` true by two routes and `is_raw` decide the dispatch on
        // its own, silently.
        for raw in decode::RAW_EXTS {
            assert!(
                !BAKED_EXTS.contains(&raw),
                "{raw} is in BOTH lists — the raw-vs-baked dispatch would be ambiguous"
            );
        }
        // Lower-case, no dots: every consumer folds case itself and adds its
        // own separator, so a stray "." or "PNG" here would break the derived
        // `accept` string and the dialog filter at once.
        for e in photo_exts() {
            assert!(
                !e.is_empty()
                    && e.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
                "{e:?} must be lower-case alphanumeric with no leading dot"
            );
        }
        // `photo_exts` IS the union — no third list.
        assert_eq!(photo_exts().len(), decode::RAW_EXTS.len() + BAKED_EXTS.len());
        for e in photo_exts() {
            let p = std::path::PathBuf::from(format!("x.{e}"));
            assert!(is_source(&p), "{e} is offered by the dialog but is_source refuses it");
        }
        // …and the predicates partition it.
        for e in decode::RAW_EXTS {
            let p = std::path::PathBuf::from(format!("x.{e}"));
            assert!(decode::is_raw(&p) && !is_baked(&p));
        }
        for e in BAKED_EXTS {
            let p = std::path::PathBuf::from(format!("x.{e}"));
            assert!(is_baked(&p) && !decode::is_raw(&p));
        }
    }

    /// Build a directory link `link` → `target` by ANY unprivileged means:
    /// a real symlink where the process may create one (unix always;
    /// Windows with Developer Mode), else an NTFS junction (`mklink /J`,
    /// no privilege needed — and std's `is_symlink()` is true for mount
    /// points too, so `walk` traverses a junction identically). Ok names
    /// the mechanism used; Err lists EVERY failure.
    fn link_dir_cycle(
        target: &std::path::Path,
        link: &std::path::Path,
    ) -> Result<&'static str, String> {
        #[cfg(not(windows))]
        {
            std::os::unix::fs::symlink(target, link)
                .map(|()| "symlink")
                .map_err(|e| format!("symlink: {e}"))
        }
        #[cfg(windows)]
        {
            let sym = match std::os::windows::fs::symlink_dir(target, link) {
                Ok(()) => return Ok("symlink"),
                Err(e) => e,
            };
            let mut cmd = std::process::Command::new("cmd");
            cmd.arg("/C").arg("mklink").arg("/J").arg(link).arg(target);
            crate::hide_child_console(&mut cmd);
            match cmd.output() {
                Ok(o) if o.status.success() => Ok("junction"),
                Ok(o) => Err(format!(
                    "symlink: {sym}; mklink /J exit {:?}: {}",
                    o.status.code(),
                    String::from_utf8_lossy(&o.stderr).trim()
                )),
                Err(e) => Err(format!("symlink: {sym}; spawn cmd: {e}")),
            }
        }
    }

    #[test]
    fn photo_scan_survives_a_directory_link_cycle_and_finds_each_raw_once() {
        // Per-process name (Codex AL F9): the fixture is MANDATORY, and a
        // shared fixed path let a crashed prior run's junction — or a
        // concurrent test process — fail the setup of an unrelated run.
        let dir = crate::test_dir("scan-cycle");
        std::fs::write(dir.join("a.arw"), b"raw").unwrap();
        // A directory link back to its own parent — the classic cycle. The
        // fixture is MANDATORY: without a link every assertion below holds
        // vacuously, and the old silent-skip variant (an eprintln! cargo
        // swallows) reported green on exactly the machines — stock Windows,
        // unprivileged CI — where the cycle guard went untested. A junction
        // needs no privilege, so no legitimate silent skip remains; a
        // link-hostile filesystem must fix the fixture, not mute the test.
        let kind = link_dir_cycle(&dir, &dir.join("loop")).unwrap_or_else(|e| {
            panic!("cannot build a directory-link cycle, so the cycle guard is UNTESTED: {e}")
        });
        let found = find_raws(&dir).expect("scan");
        assert_eq!(
            found.len(),
            1,
            "one RAW, found ONCE — never once per traversal (cycle via {kind}): {found:?}"
        );
        // Not just deduped by count: the one reported path must be the real
        // spelling, never the alias — a scan that recursed once through the
        // link and deduped by filename would pass the count alone.
        assert!(
            found.iter().all(|p| p.components().all(|c| c.as_os_str() != "loop")),
            "the scan must not report a RAW through the link alias (cycle via {kind}): {found:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The link-free half of the cycle test, split out so a genuinely
    /// link-hostile filesystem still keeps the plain-scan coverage while
    /// the cycle test above fails loudly. Own fixture directory — sharing
    /// one would race under cargo's parallel test threads.
    #[test]
    fn photo_scan_finds_one_raw_once_without_any_link() {
        let dir = std::env::temp_dir().join(format!("autoshade-scan-nolink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.arw"), b"raw").unwrap();
        let found = find_raws(&dir).expect("scan");
        assert_eq!(found.len(), 1, "one RAW in a plain directory: {found:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The depth backstop must not poison the identity set. A directory first
    /// met PAST the cap is not read there, so recording it as visited made a
    /// shallower spelling of the same directory skip it as "already scanned"
    /// — and every RAW under it went unfound. Two shallow folders, each with
    /// a RAW and a chain that reaches the OTHER folder only past the cap:
    /// whatever the listing order, one folder is met deep first and shallow
    /// second, so a poisoned set loses exactly one RAW.
    ///
    /// MUTATION: record the canonical identity before the depth check in
    /// `walk` and one of the two RAWs disappears.
    #[test]
    fn a_directory_first_met_past_the_depth_cap_is_still_scanned_from_a_shallower_path() {
        let dir = crate::test_dir("scan-deep-first");
        let a = dir.join("a");
        let b = dir.join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("a.arw"), b"raw").unwrap();
        std::fs::write(b.join("b.arw"), b"raw").unwrap();
        // `<folder>/d/d/…/d` (63 levels, depth 64) holds the link, which the
        // walk meets at depth 65 — one past the cap.
        let deep_link = |folder: &std::path::Path, target: &std::path::Path| {
            let mut chain = folder.to_path_buf();
            for _ in 0..63 {
                chain.push("d");
            }
            std::fs::create_dir_all(&chain).unwrap();
            link_dir_cycle(target, &chain.join("link")).unwrap_or_else(|e| {
                panic!("cannot build a directory link, so the backstop is UNTESTED: {e}")
            })
        };
        deep_link(&a, &b);
        deep_link(&b, &a);
        let found = find_raws(&dir).expect("scan");
        let names: Vec<&str> =
            found.iter().filter_map(|p| p.file_name().and_then(|n| n.to_str())).collect();
        assert_eq!(names, ["a.arw", "b.arw"], "both RAWs, each once: {found:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_curve_saved_under_an_earlier_era_is_re_estimated_and_an_empty_one_is_not() {
        use crate::recipe::CALIB_ERA;
        // Era 1 (a washed working develop) and era 2 (a pixel-histogram
        // match) each saved curves this build's estimator does not
        // reproduce; whatever the shape, a stamp below the current era is
        // re-estimated. `washed` is era 1's fingerprint (every interior input
        // above the half, darkening); `tuned` is a curve the old fingerprint
        // rule deliberately left alone.
        let washed = vec![[0.0, 0.0], [0.55, 0.10], [0.72, 0.44], [0.96, 0.90], [1.0, 1.0]];
        let tuned = vec![[0.0, 0.0], [0.126, 0.29], [0.31, 0.55], [0.493, 0.78], [1.0, 1.0]];
        assert!(base_curve_is_pre_era(1, &washed));
        assert!(base_curve_is_pre_era(1, &tuned), "the shape no longer decides; the era does");
        assert!(base_curve_is_pre_era(2, &tuned), "an era-2 pixel-histogram estimate too");
        // Era-stamped recipes are never second-guessed, whatever they hold.
        assert!(!base_curve_is_pre_era(CALIB_ERA, &washed), "an era stamp is trusted");
        assert!(!base_curve_is_pre_era(CALIB_ERA + 1, &washed));
        // Nothing to judge: no curve (the identity verdict, or a develop from
        // before base looks existed — tuned on that rendering), or endpoints
        // only.
        assert!(!base_curve_is_pre_era(1, &[]));
        assert!(!base_curve_is_pre_era(2, &[[0.0, 0.0], [1.0, 1.0]]));
    }

    #[test]
    fn repair_adopts_a_cached_identity_answer_and_stamps_the_era() {
        use crate::recipe::CALIB_ERA;
        // Success-EMPTY is an ANSWER, not a failure: seed the process memo
        // exactly as a successful identity estimate would have (the fixture
        // path does not exist, so its identity is the deterministic
        // (0, None) metadata fallback), and the repair must CLEAR the washed
        // curve, stamp the era, and disclose. Before the tri-state split it
        // returned None here — the washed curve kept rendering stops-dark
        // forever, and every reader re-paid the full decode + develop.
        let raw = std::path::PathBuf::from("memo-seeded-identity-fixture.arw");
        let key: CurveMemoKey = (raw.clone(), (0, None));
        fresh_curve_memo().lock().unwrap().insert(key, Vec::new());
        let mut r = EditRecipe {
            version: 1,
            base_curve: vec![[0.0, 0.0], [0.55, 0.10], [0.80, 0.55], [1.0, 1.0]],
            ..Default::default()
        };
        let note = repair_pre_era_base_curve(&raw, &mut r);
        assert!(note.is_some(), "an identity answer must repair, and say so");
        assert!(r.base_curve.is_empty(), "the answer replaces the washed curve");
        assert_eq!(r.version, CALIB_ERA, "and the era stamp travels with it");
    }

    #[test]
    fn repair_leaves_curve_and_stamp_alone_when_no_estimate_can_be_produced() {
        // An unreadable RAW yields NO answer (tri-state None): the washed
        // curve AND the era-1 stamp must both survive untouched, so the next
        // reader retries instead of trusting a laundered stamp — the exact
        // launder the analyze funnel shipped by stamping a curve without its
        // version.
        let raw = std::path::PathBuf::from("no-such-file-ever.arw");
        let washed = vec![[0.0, 0.0], [0.55, 0.10], [0.80, 0.55], [1.0, 1.0]];
        let mut r =
            EditRecipe { version: 1, base_curve: washed.clone(), ..Default::default() };
        assert!(repair_pre_era_base_curve(&raw, &mut r).is_none());
        assert_eq!(r.base_curve, washed, "an inability must not touch the curve");
        assert_eq!(r.version, 1, "nor launder the stamp");
    }

    /// The coordinate-frame migration's three gates, none of which needs a
    /// readable RAW to exercise.
    #[test]
    fn coord_frame_migration_gates() {
        use crate::recipe::{Crop, COORD_ERA};

        // (1) An ERA-CURRENT recipe is never looked at again — not even to
        // stat the photo. This is what keeps a browser- or AI-authored crop,
        // and every recipe this build writes, from being turned twice.
        let mut current = EditRecipe {
            coord_era: COORD_ERA,
            crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
            ..Default::default()
        };
        let before = current.clone();
        assert!(migrate_recipe_coord_frame(Path::new("no-such-file-ever.arw"), &mut current)
            .unwrap()
            .is_none());
        assert_eq!(current, before, "an era-current recipe must be untouched");

        // (2) A BAKED image was oriented at decode long before this era, so
        // its saved coordinates are already display-frame: stamped, silently,
        // without asking rawler anything.
        let mut baked = EditRecipe { coord_era: 0, ..Default::default() };
        assert!(migrate_recipe_coord_frame(Path::new("photo.jpg"), &mut baked).unwrap().is_none());
        assert_eq!(baked.coord_era, COORD_ERA, "a non-RAW is stamped, not left to retry");

        // (3) An UNREADABLE RAW is an inability, not an answer: nothing moves
        // AND nothing is stamped, so the next reader retries. Stamping here
        // would declare the coordinates migrated when they are not, and no
        // later reader could tell.
        let mut legacy = EditRecipe {
            coord_era: 0,
            crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
            ..Default::default()
        };
        let untouched = legacy.clone();
        assert!(migrate_recipe_coord_frame(Path::new("no-such-file-ever.arw"), &mut legacy)
            .unwrap()
            .is_none());
        assert_eq!(legacy, untouched, "an inability must not move or stamp anything");
    }

    /// The era-2 half end to end on a synthetic window: geometry translated,
    /// the raster re-written under a name the second pass finds, the stamp
    /// landing, one file however many recipes point at the raster, and a
    /// raster that cannot be read leaving the recipe exactly as it was.
    #[test]
    fn the_era_two_migration_translates_geometry_and_rewrites_rasters_once() {
        use crate::decode::SourceWindow;
        use crate::recipe::{Crop, LocalAdjustment, MaskGeometry, COORD_ERA};
        let raw = scratch_photo("era2");
        let dir = crate::store::develop_dir(&raw);
        std::fs::create_dir_all(&dir).unwrap();
        // A 40 x 30 mask: black left of x = 20, white from it on.
        let edge = |x: u32| if x >= 20 { 255u8 } else { 0 };
        image::GrayImage::from_fn(40, 30, |x, _| image::Luma([edge(x)]))
            .save(dir.join("mask-sky.png"))
            .unwrap();
        // The window: 400 x 300, developed 40 px right and 30 px down of
        // where v1.5.1 cut it — a tenth of each edge, so the 40 x 30 raster
        // moves by exactly (-4, -3) pixels.
        let window = SourceWindow {
            size: (400, 300),
            exif: rawler::Orientation::Normal,
            legacy_shift: (40, 30),
        };
        let seed = || EditRecipe {
            coord_era: 1,
            crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
            masks: vec![
                LocalAdjustment {
                    mask: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.0, full_x: 0.5, full_y: 0.45 },
                    ..Default::default()
                },
                LocalAdjustment {
                    mask: MaskGeometry::Bitmap { path: "mask-sky.png".into() },
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let mut r = seed();
        let done = migrate_recipe_geometry(&raw, &mut r, window).expect("the raster is readable");
        assert_eq!(
            done,
            Some(CoordMigration { orientation: rawler::Orientation::Normal, shift: (40, 30), rasters: 1 })
        );
        assert_eq!(r.coord_era, COORD_ERA, "stamped");
        let c = r.crop.expect("the crop survives");
        for (got, want, what) in
            [(c.left, 0.0, "left"), (c.top, 0.1, "top"), (c.right, 0.7, "right"), (c.bottom, 0.8, "bottom")]
        {
            assert!((got - want).abs() < 1e-6, "crop {what}: {got} != {want}");
        }
        let MaskGeometry::Linear { zero_x, zero_y, full_x, full_y } = r.masks[0].mask else {
            panic!("linear survives")
        };
        assert!(
            (zero_x - 0.4).abs() < 1e-6
                && (zero_y + 0.1).abs() < 1e-6
                && (full_x - 0.4).abs() < 1e-6
                && (full_y - 0.35).abs() < 1e-6,
            "a gradient handle may leave the frame: {:?}",
            r.masks[0].mask
        );
        let MaskGeometry::Bitmap { path } = &r.masks[1].mask else { panic!("bitmap survives") };
        let path = path.clone();
        assert_eq!(path, "mask-sky-e2-o1-40x30.png", "a bare name stays bare and says what was done");
        let moved = image::open(dir.join(&path)).unwrap().to_luma8();
        assert_eq!(moved.dimensions(), (40, 30));
        for x in 0..40u32 {
            // new[x] = old[x + 4]: the edge sits at 16 now, and past the old
            // right border the edge value continues.
            let want = if x + 4 >= 20 { 255 } else { 0 };
            assert_eq!(moved.get_pixel(x, 7).0[0], want, "column {x}");
        }
        assert!(dir.join("mask-sky.png").is_file(), "the original is kept");
        // Second pass: era-current, nothing looked at, nothing written.
        let before = r.clone();
        let stamp = std::fs::metadata(dir.join(&path)).unwrap().modified().unwrap();
        assert_eq!(migrate_recipe_geometry(&raw, &mut r, window).unwrap(), None);
        assert_eq!(r, before);
        assert_eq!(
            std::fs::metadata(dir.join(&path)).unwrap().modified().unwrap(),
            stamp,
            "the file was reused, not rewritten"
        );
        // A fresh era-1 recipe pointing at the same raster lands on the SAME
        // file — a variant card, a version snapshot, a CLI render.
        let mut again = seed();
        assert_eq!(migrate_recipe_geometry(&raw, &mut again, window).unwrap().map(|c| c.rasters), Some(1));
        assert_eq!(again.masks[1].mask, r.masks[1].mask);
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            2,
            "one original, one re-written file, however many recipes"
        );
        // A window that never moved: stamped, silently, nothing written.
        let mut still = seed();
        let flat = SourceWindow { legacy_shift: (0, 0), ..window };
        assert_eq!(migrate_recipe_geometry(&raw, &mut still, flat).unwrap(), None);
        assert_eq!(still.coord_era, COORD_ERA);
        assert_eq!(still.crop, seed().crop, "nothing moved");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "nothing written");
        // A raster that cannot be read refuses the WHOLE migration: no stamp,
        // no geometry moved, the reason returned.
        let mut broken = seed();
        if let MaskGeometry::Bitmap { path } = &mut broken.masks[1].mask {
            *path = "gone.png".into();
        }
        let err = migrate_recipe_geometry(&raw, &mut broken, window).expect_err("a missing raster is an error");
        assert!(err.to_string().contains("gone.png"), "{err}");
        assert_eq!(broken.coord_era, 1, "not stamped");
        assert_eq!(broken.crop, seed().crop, "not moved");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An era-0 recipe on a rotated RAW whose window also moved: turned and
    /// translated in ONE pass, the raster with it, and the translation applied
    /// in the DISPLAY frame the turn produces.
    #[test]
    fn an_era_zero_recipe_on_a_rotated_raw_turns_and_translates_in_one_pass() {
        use crate::decode::SourceWindow;
        use crate::recipe::{Crop, LocalAdjustment, MaskGeometry, COORD_ERA};
        let raw = scratch_photo("era2-turn");
        let dir = crate::store::develop_dir(&raw);
        std::fs::create_dir_all(&dir).unwrap();
        let edge = |x: u32| if x >= 20 { 255u8 } else { 0 };
        image::GrayImage::from_fn(40, 30, |x, _| image::Luma([edge(x)]))
            .save(dir.join("mask-sky.png"))
            .unwrap();
        let window = SourceWindow {
            size: (400, 300),
            exif: rawler::Orientation::Rotate90,
            legacy_shift: (40, 30),
        };
        let mut r = EditRecipe {
            coord_era: 0,
            crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::Bitmap { path: "mask-sky.png".into() },
                ..Default::default()
            }],
            ..Default::default()
        };
        let done = migrate_recipe_geometry(&raw, &mut r, window).unwrap();
        assert_eq!(
            done,
            Some(CoordMigration { orientation: rawler::Orientation::Rotate90, shift: (40, 30), rasters: 1 })
        );
        assert_eq!(r.coord_era, COORD_ERA);
        // Rotate90 sends (u, v) to (1 - v, u): the crop's corners land at
        // (0.8, 0.1) and (0.1, 0.8); the source move (-40, -30) is (+30, -40)
        // px in the turned 300 x 400 frame, i.e. (+0.1, -0.1).
        let c = r.crop.expect("crop");
        for (got, want, what) in
            [(c.left, 0.2, "left"), (c.right, 0.9, "right"), (c.top, 0.0, "top"), (c.bottom, 0.7, "bottom")]
        {
            assert!((got - want).abs() < 1e-6, "crop {what}: {got} != {want}");
        }
        let MaskGeometry::Bitmap { path } = &r.masks[0].mask else { panic!("bitmap survives") };
        assert_eq!(path, "mask-sky-e2-o6t-40x30.png", "the name carries the turn as well");
        let moved = image::open(dir.join(path)).unwrap().to_luma8();
        assert_eq!(moved.dimensions(), (30, 40), "turned first");
        for y in 0..40u32 {
            // Clockwise, the white right half becomes the bottom half (y >= 20);
            // then new[y] = turned[y + 4], so the edge sits at 16.
            let want = if y + 4 >= 20 { 255 } else { 0 };
            assert_eq!(moved.get_pixel(5, y).0[0], want, "row {y}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A scratch photo path whose develop dir is wiped clean, so a raster
    /// claim starts from `<prefix>.png` every run.
    fn scratch_photo(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("autoshade-rotate-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join(format!("{tag}.arw"));
        std::fs::write(&raw, b"raw").unwrap();
        let _ = std::fs::remove_dir_all(crate::store::develop_dir(&raw));
        raw
    }

    /// THE hazard the ROADMAP skeleton named: the turn handed to
    /// `orient_recipe_coords` is the DELTA, never the accumulated
    /// `quarter_turns`. Stored coordinates already live in the CURRENT display
    /// frame, so re-applying the total moves them a second time.
    ///
    /// Two single turns must land exactly where one double turn does, and
    /// four must return to the start — the group property, checked on real
    /// geometry rather than on the orientation enum.
    ///
    /// MUTATION THIS CATCHES: pass `r.quarter_turns + delta` (the composed
    /// value) to `orient_recipe_coords` instead of `delta`. The first turn
    /// still looks right; the second lands 180° out, which is precisely how a
    /// double-application bug hides.
    #[test]
    fn rotating_turns_the_geometry_by_the_delta_not_by_the_running_total() {
        use crate::recipe::{Crop, LocalAdjustment, MaskGeometry};
        let raw = scratch_photo("delta");
        let seed = EditRecipe {
            crop: Some(Crop { left: 0.10, top: 0.20, right: 0.80, bottom: 0.90 }),
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::Linear {
                    zero_x: 0.25,
                    zero_y: 0.10,
                    full_x: 0.75,
                    full_y: 0.60,
                },
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut once = seed.clone();
        rotate_recipe(&mut once, &raw, 2).unwrap();
        let mut twice = seed.clone();
        rotate_recipe(&mut twice, &raw, 1).unwrap();
        rotate_recipe(&mut twice, &raw, 1).unwrap();
        assert_eq!(twice, once, "two quarter turns must equal one half turn");
        assert_eq!(once.quarter_turns, 2);

        let mut full = seed.clone();
        for _ in 0..4 {
            rotate_recipe(&mut full, &raw, 1).unwrap();
        }
        assert_eq!(full.quarter_turns, 0, "four quarter turns is the identity");
        // The identity in EXACT arithmetic — `orient_point` restricted to the
        // unit square is an isometry — but `1.0 - v` is an f32 subtraction, so
        // four of them drift by an ulp or two (0.2 comes back 0.19999999).
        // That is rounding, not accumulation: the bound below is ~1e-7 and
        // does not grow with more circles. Stated rather than hidden behind a
        // loose epsilon, because "a turn is lossless" is the claim item 7.4
        // rests on and the honest version of it is "lossless in the raster,
        // exact-up-to-f32 in the coordinates".
        let fc = full.crop.unwrap();
        let sc = seed.crop.unwrap();
        for (got, want) in
            [(fc.left, sc.left), (fc.top, sc.top), (fc.right, sc.right), (fc.bottom, sc.bottom)]
        {
            assert!((got - want).abs() < 1e-6, "a full circle moved the crop: {got} != {want}");
        }
        let (crate::recipe::MaskGeometry::Linear { zero_x, zero_y, full_x, full_y }, _) =
            (&full.masks[0].mask, ())
        else {
            panic!("still linear")
        };
        for (got, want) in [(*zero_x, 0.25), (*zero_y, 0.10), (*full_x, 0.75), (*full_y, 0.60)] {
            assert!((got - want).abs() < 1e-6, "a full circle moved the mask: {got} != {want}");
        }
    }

    /// A scratch BAKED photo — a real PNG of `w × h`, whose header
    /// `decode::frame_size_turned` can actually read. [`scratch_photo`]'s
    /// `.arw` is three bytes of nonsense and no decoder will answer a frame out
    /// of it, which is deliberate for every test that does not need one and
    /// useless for the ones that do (R29 C1).
    fn scratch_baked_photo(tag: &str, w: u32, h: u32) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("autoshade-rotate-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("{tag}.png"));
        image::GrayImage::new(w, h).save(&p).unwrap();
        let _ = std::fs::remove_dir_all(crate::store::develop_dir(&p));
        p
    }

    /// One brush group with a single stroke, `radius` and one dab token.
    fn brush_mask(radius: f32, dabs: &str) -> crate::recipe::MaskGeometry {
        crate::recipe::MaskGeometry::Brush {
            name: "Brush 1".into(),
            blend_mode: 0,
            value: 1.0,
            inverted: false,
            strokes: vec![crate::recipe::BrushStroke {
                radius,
                dabs: dabs.into(),
                ..Default::default()
            }],
        }
    }

    /// R29 C1, the rotate half — and the half that needed a NEW input. A brush
    /// dab is a circle in PIXELS while `crs:Radius` is in WIDTH units, so
    /// turning a develop means reading the photo's frame and rescaling by its
    /// aspect. `rotate_recipe` is the one caller that has to fetch that itself.
    ///
    /// 480 × 320 (aspect 1.5): one quarter turn takes the dab from (0.1, 0.8)
    /// to (0.2, 0.1) and the radius from 0.1 to 0.15. A SECOND quarter turn is
    /// what pins that the frame is re-read rather than cached — the photo is
    /// 320 × 480 by then, so the radius must come back to 0.1 and not go to
    /// 0.225.
    ///
    /// MUTATION THIS CATCHES: pass `r.quarter_turns + delta` (or a constant 0)
    /// to `frame_size_turned` — the first turn still looks right and the second
    /// rescales by 1.5 again.
    #[test]
    fn rotating_a_brush_develop_turns_its_dabs_with_the_frame() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let src = scratch_baked_photo("brushturn", 480, 320);
        let mut r = EditRecipe {
            masks: vec![LocalAdjustment {
                mask: brush_mask(0.1, "r 0.100000\nd 0.100000 0.800000"),
                ..Default::default()
            }],
            ..Default::default()
        };
        rotate_recipe(&mut r, &src, 1).unwrap();
        let stream = |r: &EditRecipe| {
            let MaskGeometry::Brush { strokes, .. } = &r.masks[0].mask else { panic!("a brush") };
            (strokes[0].dabs.clone(), strokes[0].radius)
        };
        let (s, rad) = stream(&r);
        assert_eq!(s, "r 0.150000\nd 0.200000 0.100000", "the dab turned and the radius rescaled");
        assert!((rad - 0.15).abs() < 1e-6, "crs:Radius is {rad}, not 0.15");

        rotate_recipe(&mut r, &src, 1).unwrap();
        let (s, rad) = stream(&r);
        assert_eq!(
            s, "r 0.100000\nd 0.900000 0.200000",
            "the second turn must use the 320 × 480 frame, not the 480 × 320 one"
        );
        assert!((rad - 0.1).abs() < 1e-6, "crs:Radius is {rad}, not 0.1");
    }

    /// …and when the frame CANNOT be read, a develop carrying a brush is
    /// refused rather than half-turned. A brush turned without its rescale is a
    /// mask drawn in the wrong SHAPE, which is the outcome R29 C1 exists to
    /// end, so this joins `rotate_recipe`'s existing all-or-nothing rule.
    ///
    /// The same unreadable photo with NO brush still rotates, because nothing
    /// in that recipe needs an aspect — which is what keeps the read lazy and
    /// keeps every other test in this module on a three-byte `.arw`.
    ///
    /// MUTATION THIS CATCHES: drop the `recipe_has_brush_strokes` guard and
    /// read the frame unconditionally — the second half goes red, and every
    /// rotate in the app starts paying a `RawSource` slurp.
    #[test]
    fn a_brush_develop_whose_frame_cannot_be_read_is_refused_not_half_turned() {
        use crate::recipe::{Crop, LocalAdjustment};
        let raw = scratch_photo("brushnoframe");
        let mut r = EditRecipe {
            crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
            masks: vec![LocalAdjustment {
                mask: brush_mask(0.1, "d 0.100000 0.800000"),
                ..Default::default()
            }],
            ..Default::default()
        };
        let before = r.clone();
        assert!(rotate_recipe(&mut r, &raw, 1).is_err(), "no frame, no turn");
        assert_eq!(r, before, "and nothing moved at all");

        let mut plain = EditRecipe { crop: before.crop, ..Default::default() };
        rotate_recipe(&mut plain, &raw, 1).expect("a develop with no brush needs no frame");
        assert_eq!(plain.quarter_turns, 1);
    }

    /// R27 A4 — raster masks are REALLY turned, unlike the `coord_era`
    /// migration, which could only disclose them.
    ///
    /// The turned bytes land under a FRESH claimed name and the old file stays
    /// on disk: version snapshots freeze their own copies and another saved
    /// recipe may still point at the original, so an in-place rewrite would
    /// silently change what an old version renders.
    ///
    /// MUTATION THIS CATCHES: write the turned image back over `from` instead
    /// of `store::claim_raster`'s new name — the old-file assertion fails, and
    /// with it the promise every version snapshot depends on.
    #[test]
    fn rotating_really_turns_a_raster_mask_into_a_fresh_file() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let raw = scratch_photo("raster");
        let original = crate::store::claim_raster(&raw, "mask-sky").unwrap();
        // 4 wide × 2 high, one white pixel at (3,0) — a frame whose turn is
        // unambiguous in both dims and in content.
        let mut g = image::GrayImage::new(4, 2);
        g.put_pixel(3, 0, image::Luma([255]));
        g.save(&original).unwrap();

        let mut r = EditRecipe {
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::Bitmap {
                    path: original.to_string_lossy().into_owned(),
                },
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = rotate_recipe(&mut r, &raw, 1).unwrap();
        assert_eq!(out.rasters_turned, 1);

        let MaskGeometry::Bitmap { path } = &r.masks[0].mask else { panic!("still a bitmap") };
        assert_ne!(
            std::path::Path::new(path),
            original.as_path(),
            "the turned raster must claim a NEW name"
        );
        assert!(original.exists(), "the old raster stays — a version snapshot may share it");
        let turned = image::open(path).unwrap().to_luma8();
        assert_eq!(turned.dimensions(), (2, 4), "a quarter turn transposes the raster");
        // `rotate90` is clockwise: source (x, y) of a W×H frame lands at
        // (H−1−y, x), so (3, 0) → (1, 3).
        assert_eq!(turned.get_pixel(1, 3)[0], 255, "the white pixel moved with the frame");
        assert_eq!(turned.get_pixel(0, 0)[0], 0);
    }

    /// Every file in one develop directory, sorted — the shape a filesystem
    /// assertion needs. Missing directory = no files, so a test may take the
    /// "before" picture before anything has been created.
    fn develop_listing(dir: &std::path::Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    /// R27 A4, the all-or-nothing half: a raster that cannot be read leaves
    /// the recipe COMPLETELY untouched. A half-turned develop — parametric
    /// masks moved, a painted mask left behind — is worse than a refusal,
    /// because nothing downstream can tell.
    ///
    /// IN MEMORY only, which was this test's blind spot until R28 Batch-3 3b:
    /// one mask cannot fail AFTER another has already been turned, so nothing
    /// here could see the orphan files a partial phase 1 left on disk. That is
    /// `a_failed_turn_leaves_nothing_behind_on_disk` below.
    ///
    /// MUTATION THIS CATCHES: move the raster loop after
    /// `orient_recipe_coords` (i.e. turn geometry first, rasters second) and
    /// the crop below comes back moved with the error.
    #[test]
    fn a_raster_that_cannot_be_turned_leaves_the_whole_recipe_untouched() {
        use crate::recipe::{Crop, LocalAdjustment, MaskGeometry};
        let raw = scratch_photo("refuse");
        let mut r = EditRecipe {
            crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::Bitmap { path: "no-such-raster-ever.png".to_string() },
                ..Default::default()
            }],
            ..Default::default()
        };
        let before = r.clone();
        assert!(rotate_recipe(&mut r, &raw, 1).is_err());
        assert_eq!(r, before, "a refused turn must move nothing at all");
    }

    /// R28 Batch-3 3b (adjudication F8-A) — all-or-nothing ON DISK.
    ///
    /// TWO rasters, the first sound and the second unreadable: phase 1 turns
    /// the first into a freshly claimed file and only then fails, which is the
    /// arrangement the single-mask test above cannot produce. Before the fix
    /// that finished file stayed in the photo's develop dir, referenced by
    /// nothing, one more per attempt — while the GUI toast said "nothing was
    /// changed" (`gui/actions.rs`). The assertion is deliberately the whole
    /// directory rather than one name: it also covers the 0-byte
    /// `store::claim_raster` slot, which is the other thing a failed turn can
    /// leave behind.
    ///
    /// MUTATION THIS CATCHES: delete the `rewritten` cleanup loop in
    /// `rotate_recipe`'s error path and `mask-a-2.png` appears in the listing.
    #[test]
    fn a_failed_turn_leaves_nothing_behind_on_disk() {
        use crate::recipe::{Crop, LocalAdjustment, MaskGeometry};
        let raw = scratch_photo("rollback");
        let dev = crate::store::develop_dir(&raw);

        // Mask A: a real 4×2 raster, turnable.
        let good = crate::store::claim_raster(&raw, "mask-a").unwrap();
        let mut g = image::GrayImage::new(4, 2);
        g.put_pixel(3, 0, image::Luma([255]));
        g.save(&good).unwrap();
        // Mask B: a file that EXISTS and is not an image, so the refusal lands
        // in `open_mask_bounded` — after A is already on disk, turned.
        let bad = crate::store::claim_raster(&raw, "mask-b").unwrap();
        std::fs::write(&bad, b"this is not a png").unwrap();

        let before = develop_listing(&dev);
        assert_eq!(before.len(), 2, "the fixture is two rasters: {before:?}");

        let mut r = EditRecipe {
            crop: Some(Crop { left: 0.1, top: 0.2, right: 0.8, bottom: 0.9 }),
            masks: vec![
                LocalAdjustment {
                    mask: MaskGeometry::Bitmap { path: good.to_string_lossy().into_owned() },
                    ..Default::default()
                },
                LocalAdjustment {
                    mask: MaskGeometry::Bitmap { path: bad.to_string_lossy().into_owned() },
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let untouched = r.clone();
        assert!(rotate_recipe(&mut r, &raw, 1).is_err(), "an unreadable raster refuses the turn");
        assert_eq!(r, untouched, "the in-memory half, as before");
        assert_eq!(
            develop_listing(&dev),
            before,
            "a refused turn must leave the develop dir exactly as it found it — no turned copy \
             of the raster that DID succeed, no unfilled claim"
        );
    }

    /// R28 Batch-3 3b (adjudication F8-B) — an AI mask's alpha is a CACHE, and
    /// a turn invalidates it rather than migrating it.
    ///
    /// `orient_recipe_coords` moves the reference point and clears the raster
    /// so the next develop re-segments in the turned frame
    /// (`segment::resolve_ai_masks`, whose key now carries the frame). Phase 1
    /// used to turn the alpha anyway, because it walked the STORAGE set
    /// (`bitmap_paths_mut`) rather than the turnable one: the correctly-turned
    /// file was orphaned the moment phase 2 dropped the reference, and it was
    /// counted in `rasters_turned` as if the recipe still held it.
    ///
    /// MUTATION THIS CATCHES: put `MaskGeometry::AiMask { raster: Some(path) }`
    /// back into `turnable_raster_paths_mut` — a turned copy appears in the
    /// listing and `rasters_turned` reads 1.
    #[test]
    fn rotating_invalidates_an_ai_mask_alpha_instead_of_turning_it() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let raw = scratch_photo("aicache");
        let dev = crate::store::develop_dir(&raw);
        // The name `segment::ai_cache_key` mints, so this is the real file the
        // real cache would have left there.
        let alpha = crate::store::claim_raster(&raw, "ai-mask-0123456789abcdef").unwrap();
        let mut g = image::GrayImage::new(4, 2);
        g.put_pixel(3, 0, image::Luma([255]));
        g.save(&alpha).unwrap();
        let before = develop_listing(&dev);
        let alpha_bytes = std::fs::read(&alpha).unwrap();

        let mut r = EditRecipe {
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::AiMask {
                    name: "Sky 1".into(),
                    subtype: 2,
                    ref_x: 0.25,
                    ref_y: 0.10,
                    blend_mode: 0,
                    value: 1.0,
                    inverted: false,
                    mask_version: 1,
                    provenance: Vec::new(),
                    gesture: Vec::new(),
                    raster: Some(alpha.to_string_lossy().into_owned()),
                },
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = rotate_recipe(&mut r, &raw, 1).unwrap();
        assert_eq!(out.quarter_turns, 1);
        assert_eq!(out.rasters_turned, 0, "a cache is not a raster mask this turn owns");

        let MaskGeometry::AiMask { raster, ref_x, ref_y, .. } = &r.masks[0].mask else {
            panic!("still an AI mask")
        };
        assert!(raster.is_none(), "the stale alpha is dropped, not carried into the new frame");
        // Clockwise: (u, v) → (1−v, u), so (0.25, 0.10) → (0.90, 0.25).
        assert!((*ref_x - 0.90).abs() < 1e-6 && (*ref_y - 0.25).abs() < 1e-6, "{ref_x} {ref_y}");
        assert_eq!(
            develop_listing(&dev),
            before,
            "no turned copy and no fresh claim — the alpha is re-derived, not migrated"
        );
        assert_eq!(std::fs::read(&alpha).unwrap(), alpha_bytes, "and the old file is untouched");
    }

    /// Two masks with a raster of their own, one in each layer of a two-layer
    /// develop, in Manual focus and in Base focus: a painted Bitmap in the base
    /// layer and a reverse fit's zone alpha in the manual one, and the two the
    /// other way round — so each kind is the nested one in some row.
    fn two_layer_rasters(bitmap: &str, zone: &str) -> Vec<(String, EditRecipe)> {
        use crate::recipe::{LocalAdjustment, MaskGeometry, MaskRole};
        let painted = LocalAdjustment {
            name: "painted".into(),
            mask: MaskGeometry::Bitmap { path: bitmap.into() },
            ..Default::default()
        };
        let zone = LocalAdjustment {
            name: "zone".into(),
            mask: MaskGeometry::select_sky(0.25, 0.10, false, zone.into()),
            role: MaskRole::ZoneSky,
            ..Default::default()
        };
        let mut rows = Vec::new();
        for (what, base, manual) in [("painted base", &painted, &zone), ("painted manual", &zone, &painted)] {
            let manual_focus = EditRecipe {
                masks: vec![manual.clone()],
                base_layer: Some(Box::new(EditRecipe { masks: vec![base.clone()], ..Default::default() })),
                ..Default::default()
            };
            let mut base_focus = manual_focus.clone();
            base_focus.rotate_layers();
            rows.push((format!("{what}, Manual focus"), manual_focus));
            rows.push((format!("{what}, Base focus"), base_focus));
        }
        rows
    }

    /// The raster of the card's mask named `name`, whichever layer holds it.
    fn raster_of(r: &EditRecipe, name: &str) -> String {
        let m = r.all_masks().find(|m| m.name == name).expect("the mask is kept");
        crate::render::geometry_raster_path(&m.mask).expect("it names a raster").to_string()
    }

    /// The photographer's quarter turn on a two-layer develop turns BOTH
    /// layers' rasters into fresh files and repoints both, a painted Bitmap and
    /// a zone's own alpha, in either spelling; a file both layers draw from is
    /// turned once; and a nested raster that cannot be turned refuses the whole
    /// turn, leaving nothing behind. Turned at the top level only, the nested
    /// mask's geometry would move (`orient_recipe_coords` reaches both layers)
    /// over a raster still in the old frame.
    ///
    /// MUTATION: walk `r.masks` alone in either phase of `rotate_recipe`.
    #[test]
    fn a_quarter_turn_turns_and_repoints_both_layers_rasters() {
        let raw = scratch_photo("two-layer-turn");
        let dev = crate::store::develop_dir(&raw);
        let make = |name: &str| {
            let p = crate::store::claim_raster(&raw, name).unwrap();
            let mut g = image::GrayImage::new(4, 2);
            g.put_pixel(3, 0, image::Luma([255]));
            g.save(&p).unwrap();
            p.to_string_lossy().into_owned()
        };
        let (painted, zone) = (make("mask-painted"), make("mask-zone"));
        for (form, mut r) in two_layer_rasters(&painted, &zone) {
            let out = rotate_recipe(&mut r, &raw, 1).unwrap();
            assert_eq!((out.quarter_turns, out.rasters_turned), (1, 2), "{form}");
            for (name, from) in [("painted", &painted), ("zone", &zone)] {
                let to = raster_of(&r, name);
                assert_ne!(&to, from, "{form}: {name} names its turned copy");
                let turned = image::open(&to).unwrap().to_luma8();
                assert_eq!((turned.dimensions(), turned.get_pixel(1, 3)[0]), ((2, 4), 255), "{form}: {name}");
            }
            assert!(Path::new(&painted).exists() && Path::new(&zone).exists(), "{form}: the old files stay");
        }
        for (form, mut shared) in two_layer_rasters(&painted, &painted) {
            assert_eq!(rotate_recipe(&mut shared, &raw, 1).unwrap().rasters_turned, 1, "{form}: one file, turned once");
            assert_eq!(raster_of(&shared, "painted"), raster_of(&shared, "zone"), "{form}");
        }
        let before = develop_listing(&dev);
        for (form, mut broken) in two_layer_rasters(&painted, "no-such-raster-ever.png") {
            let untouched = broken.clone();
            assert!(rotate_recipe(&mut broken, &raw, 1).is_err(), "{form}: a raster of either layer refuses the turn");
            assert_eq!(broken, untouched, "{form}: nothing moved");
            assert_eq!(develop_listing(&dev), before, "{form}: nothing left behind");
        }
        let _ = std::fs::remove_dir_all(&dev);
    }

    /// The coordinate-frame migration likewise re-writes and repoints both
    /// layers' rasters, under the top level's era stamp, once. (No build saved a
    /// two-layer develop in an older frame; a file that states one is moved
    /// whole rather than by half.)
    ///
    /// MUTATION: walk `r.masks` alone in either phase of
    /// `migrate_recipe_geometry`.
    #[test]
    fn the_frame_migration_rewrites_and_repoints_both_layers_rasters() {
        use crate::recipe::COORD_ERA;
        let raw = scratch_photo("two-layer-era2");
        let dir = crate::store::develop_dir(&raw);
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["mask-painted.png", "mask-zone.png"] {
            image::GrayImage::from_fn(40, 30, |x, _| image::Luma([if x >= 20 { 255 } else { 0 }]))
                .save(dir.join(n))
                .unwrap();
        }
        let window = crate::decode::SourceWindow {
            size: (400, 300),
            exif: rawler::Orientation::Normal,
            legacy_shift: (40, 30),
        };
        for (form, mut r) in two_layer_rasters("mask-painted.png", "mask-zone.png") {
            r.coord_era = 1;
            let done = migrate_recipe_geometry(&raw, &mut r, window).unwrap().expect("something moved");
            assert_eq!(done.rasters, 2, "{form}");
            for name in ["painted", "zone"] {
                let to = raster_of(&r, name);
                assert_eq!(to, format!("mask-{name}-e2-o1-40x30.png"), "{form}");
                let moved = image::open(dir.join(&to)).unwrap().to_luma8();
                assert_eq!((moved.get_pixel(15, 7)[0], moved.get_pixel(16, 7)[0]), (0, 255), "{form}: {name} moved");
            }
            assert_eq!(r.coord_era, COORD_ERA, "{form}");
            let once = r.clone();
            assert_eq!(migrate_recipe_geometry(&raw, &mut r, window).unwrap(), None, "{form}: once");
            assert_eq!(r, once, "{form}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A discarded fit's rasters are deleted only when nothing the kept recipe
    /// draws names them, in either of its layers.
    ///
    /// MUTATION: ask `kept.masks` alone in `discard_rasters` (the nested
    /// layer's raster goes with the candidate).
    #[test]
    fn a_discarded_candidate_never_takes_a_raster_the_kept_recipes_other_layer_draws() {
        let dir = crate::test_dir("discard-two-layers");
        let file = |n: &str| {
            std::fs::write(dir.join(n), b"x").unwrap();
            dir.join(n).to_string_lossy().into_owned()
        };
        let (painted, zone, loose) = (file("painted.png"), file("zone.png"), file("loose.png"));
        let bitmap = |path: &str| crate::recipe::LocalAdjustment {
            mask: crate::recipe::MaskGeometry::Bitmap { path: path.into() },
            ..Default::default()
        };
        let dropped = EditRecipe { masks: vec![bitmap(&painted), bitmap(&zone), bitmap(&loose)], ..Default::default() };
        for (form, kept) in two_layer_rasters(&painted, &zone) {
            let loose = file("loose.png");
            discard_rasters(&dropped, &kept);
            assert!(Path::new(&painted).exists() && Path::new(&zone).exists(), "{form}: both layers' rasters stay");
            assert!(!Path::new(&loose).exists(), "{form}: the candidate's own goes");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R27 A9 — the crop rectangle and the straighten angle under a quarter
    /// turn, which is where a double application would show up first.
    ///
    /// `Crop` is normalised against the STRAIGHTENED frame, and `inscribed_dims`
    /// is swap-equivariant, so a PURE rotation is exact and leaves the
    /// straighten angle alone (only a MIRROR reverses the sense of a rotation
    /// — R27 Batch-1a's fix, and no quarter turn is a mirror). What must hold:
    /// the rectangle's corners map through `orient_point` and the angle does
    /// NOT change sign.
    ///
    /// MUTATION THIS CATCHES: negate `straighten_deg` on a pure rotation (the
    /// natural over-generalisation of the mirror rule) and the tilt flips,
    /// re-cropping content that has been rotated out from under the box.
    #[test]
    fn a_quarter_turn_moves_the_crop_box_once_and_leaves_the_tilt_alone() {
        use crate::recipe::Crop;
        let raw = scratch_photo("crop");
        let mut r = EditRecipe {
            crop: Some(Crop { left: 0.10, top: 0.20, right: 0.80, bottom: 0.90 }),
            straighten_deg: -3.5,
            ..Default::default()
        };
        rotate_recipe(&mut r, &raw, 1).unwrap();
        // Clockwise: (u, v) → (1−v, u). Corners (0.10,0.20) and (0.80,0.90)
        // land at (0.80,0.10) and (0.10,0.80), re-ordered into a rectangle.
        let c = r.crop.unwrap();
        for (got, want) in [(c.left, 0.10), (c.top, 0.10), (c.right, 0.80), (c.bottom, 0.80)] {
            assert!((got - want).abs() < 1e-6, "crop {got} != {want} ({c:?})");
        }
        assert_eq!(r.straighten_deg, -3.5, "a pure rotation must not touch the tilt");
        assert_eq!(r.quarter_turns, 1);
        // …and the XMP writer's crop pair reads the TURNED rectangle back
        // unchanged, so a round trip cannot apply the turn a second time.
        // The PROJECTION (payload-free, v1.3.1): what classic ACR reads.
        let doc = crate::xmp::bare_document(&r, None);
        assert!(doc.contains("crs:HasCrop=\"True\""), "{doc}");
        // R27: the sidecar's `crs:CropAngle` is the NEGATION of the engine's
        // clockwise straighten, at Lightroom's own six decimals
        // (`P3-cropangle-model.md` §4, §6.4).
        assert!(doc.contains("crs:CropAngle=\"3.500000\""), "{doc}");
        let back = crate::xmp::xmp_to_recipe(&doc);
        let bc = back.crop.expect("the crop survives the sidecar");
        for (got, want) in
            [(bc.left, c.left), (bc.top, c.top), (bc.right, c.right), (bc.bottom, c.bottom)]
        {
            assert!((got - want).abs() < 1e-6, "crop round trip {got} != {want}");
        }
        assert_eq!(
            back.quarter_turns, 0,
            "classic ACR has no place for a quarter turn (`tiff:Orientation` is R27 A8), so a \
             re-import must report NO turn rather than invent one — the crop it carries is \
             already in the turned frame"
        );
        // The whole document (v1.3.1) restores the app's own state — the turn
        // and the crop in the turned frame — which is still ONE application.
        let whole = crate::xmp::xmp_to_recipe(&crate::xmp::recipe_to_xmp(&r));
        assert_eq!(whole.quarter_turns, 1);
        assert_eq!(whole.crop, r.crop);
        assert_eq!(whole.straighten_deg, -3.5);
    }

    /// The two load-time migrations are INDEPENDENT facts and are disclosed
    /// as such — a photo can need one, the other, both or neither, and the
    /// GUI picks a different sentence for each.
    #[test]
    fn load_migration_reports_its_two_halves_separately() {
        let none = LoadMigration::default();
        assert!(!none.any() && none.note().is_none());
        let curve_only = LoadMigration { relook: Some("relooked".into()), ..Default::default() };
        assert!(curve_only.any());
        assert_eq!(curve_only.note().as_deref(), Some("relooked"));
        let frame = CoordMigration {
            orientation: rawler::Orientation::Rotate270,
            shift: (0, 0),
            rasters: 0,
        };
        let both =
            LoadMigration { relook: Some("relooked".into()), reframe: Some(frame), ..Default::default() };
        let note = both.note().expect("a note");
        assert!(note.starts_with("relooked · "), "{note}");
        assert!(note.contains("EXIF orientation"), "{note}");
        // A translation and a raster rewrite are each their OWN sentence,
        // never a clause inside the turn's — and a photo that only translated
        // says nothing about orientation.
        let moved = CoordMigration { orientation: rawler::Orientation::Normal, shift: (32, 20), rasters: 2 };
        let said = coord_migration_note(moved);
        assert!(said.contains("(32, 20) px") && said.contains("2 raster mask file(s)"), "{said}");
        assert!(!said.contains("EXIF orientation"), "{said}");
        assert!(!coord_migration_note(frame).contains("raster"), "{}", coord_migration_note(frame));
        // A reframe that could not run is a fourth fact: nothing changed, and
        // the reason is said.
        let failed = LoadMigration { reframe_error: Some("gone.png".into()), ..Default::default() };
        assert!(!failed.any(), "an inability changes nothing");
        assert!(failed.note().expect("said").contains("gone.png"));
    }

    #[test]
    fn a_primed_answer_is_what_the_repair_consumes() {
        use crate::recipe::CALIB_ERA;
        // Pins the two contracts priming rests on: the primed key is
        // byte-identical to the repair's lookup key, and a primed answer is
        // consumed instead of a fresh estimate. A tuple-shape typo in
        // either would compile, pass clippy and every other test, and
        // silently restore the memo-never-hits behavior priming exists to
        // prevent. (Nonexistent fixture path: curve_ident falls back to the
        // deterministic (0, None).)
        let raw = std::path::PathBuf::from("primed-answer-fixture.arw");
        let primed = vec![[0.0, 0.0], [0.3, 0.55], [1.0, 1.0]];
        prime_curve_memo(&raw, curve_ident(&raw), primed.clone());
        let mut r = EditRecipe {
            version: 1,
            base_curve: vec![[0.0, 0.0], [0.55, 0.10], [0.80, 0.55], [1.0, 1.0]],
            ..Default::default()
        };
        assert!(repair_pre_era_base_curve(&raw, &mut r).is_some());
        assert_eq!(r.base_curve, primed, "the repair consumed the PRIMED answer");
        assert_eq!(r.version, CALIB_ERA);
        // First answer wins: a second prime must not overwrite a live key —
        // the GUI's working edge is a preference, and the memo's contract is
        // that the answer cannot change while the process runs.
        prime_curve_memo(&raw, curve_ident(&raw), Vec::new());
        let mut r2 = EditRecipe {
            version: 1,
            base_curve: vec![[0.0, 0.0], [0.55, 0.10], [0.80, 0.55], [1.0, 1.0]],
            ..Default::default()
        };
        assert!(repair_pre_era_base_curve(&raw, &mut r2).is_some());
        assert_eq!(
            r2.base_curve, primed,
            "prime-side or_insert: the first recorded answer stays (the repair-side \
             adopt arm needs a decodable RAW and is review-verified, not pinned here)"
        );
    }

    #[test]
    fn render_funnel_repairs_with_a_source_and_never_on_a_refusal() {
        use crate::recipe::CALIB_ERA;
        // Process-unique: debug and gui-config `cargo test` runs can overlap,
        // and a shared fixture path lets one process delete the other's probe
        // mid-test — the exact race a round-5 fixture caught.
        let dir = std::env::temp_dir()
            .join(format!("autoshade-pipeline-test-rsc-funnel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_rsc_funnel_probe.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = crate::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        let washed = vec![[0.0, 0.0], [0.55, 0.10], [0.80, 0.55], [1.0, 1.0]];
        // Seed the process memo with the IDENTITY answer under this file's
        // real identity — exactly what a successful estimate would have left.
        let ident = std::fs::metadata(&raw)
            .ok()
            .map(|m| (m.len(), m.modified().ok()))
            .unwrap_or((0, None));
        fresh_curve_memo().lock().unwrap().insert((raw.clone(), ident), Vec::new());
        // No master recorded: the funnel hands back the RAW and must repair
        // AND return the disclosure with it.
        let mut r = EditRecipe { version: 1, base_curve: washed.clone(), ..Default::default() };
        let (src, note) =
            crate::store::render_source_checked(&raw, &mut r).expect("no master recorded");
        assert_eq!(src, raw);
        assert!(note.is_some(), "the disclosure rides the returned source");
        assert_eq!(r.version, CALIB_ERA);
        assert!(r.base_curve.is_empty(), "the identity answer replaced the washed curve");
        // A recorded-but-unloadable master: Err, and the refusal must leave
        // the recipe UNTOUCHED — every deliverable caller aborts on this arm,
        // and funding a RAW decode for a render that never runs is the tax
        // the Ok-only rule exists to avoid (the one caller that renders
        // anyway, the web preview's degraded fallback, repairs for itself).
        let gone = dir.join("gone-master.png");
        std::fs::write(&gone, b"png").unwrap();
        crate::store::write_pixel_source(&raw, &gone, false).unwrap();
        std::fs::remove_file(&gone).unwrap();
        let mut r2 = EditRecipe { version: 1, base_curve: washed.clone(), ..Default::default() };
        assert!(crate::store::render_source_checked(&raw, &mut r2).is_err());
        assert_eq!(r2.version, 1, "a refusal must not launder the stamp");
        assert_eq!(r2.base_curve, washed, "nor touch the curve");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dev);
    }

    #[test]
    fn an_era_stamp_is_provenance_not_an_edit() {
        // A recipe saved by an older build carries version 1. It must still
        // read as "no edits" — otherwise every legacy photo opens with a
        // permanent edited badge and Ctrl+S writes neutral files instead of
        // clearing (the badge trap R4-8 closed).
        let legacy = EditRecipe { version: 1, ..Default::default() };
        assert!(legacy.is_noop(), "an era-1 neutral recipe is still neutral");
        assert!(EditRecipe::default().is_noop());
        // ...while a real edit stays a real edit in either era.
        let edited = EditRecipe { version: 1, exposure_ev: 0.4, ..Default::default() };
        assert!(!edited.is_noop());
    }

    /// R24-5 M8: the delivery root is a SETTING, and every library-side
    /// deliverable name is claimed through the one funnel that reads it.
    ///
    /// This pins the WIRING rather than a folder: it re-derives each name from
    /// `config::delivery_root()` itself, so it holds whatever the setting says
    /// and fails the moment a caller re-introduces a literal `"out"` — which
    /// is exactly how the five hardcoded copies (CLI deliverable, batch
    /// dedup spelling, pixel masters, style prompt, web download) drifted into
    /// existence.
    #[test]
    fn every_deliverable_name_is_claimed_under_the_delivery_root() {
        let root = crate::config::delivery_root();
        let raw = Path::new("D:/Photography/Raw/2024/Trip/DSC0001.ARW");
        // The deliverable, the `match` report, the style prompt and the
        // preview all come off `default_out` — one funnel, one root.
        for (kind, ext) in
            [("developed", "tif"), ("matched", "json"), ("style", "txt"), ("preview", "jpg")]
        {
            assert_eq!(
                default_out(raw, kind, ext),
                root.join(format!("DSC0001.{kind}.{ext}")),
                "{kind}.{ext} must be claimed under the delivery root"
            );
        }
        // The batch dedup spelling is the one place that used to re-spell the
        // parent directory instead of borrowing it (`(2)` names had their own
        // `PathBuf::from("out")`), so a moved root would have split one batch
        // across two folders.
        let mut names = BatchNames::default();
        let a = names.claim(Path::new("D:/roll-a/DSC0001.ARW"), "developed", "tif");
        let b = names.claim(Path::new("D:/roll-b/DSC0001.ARW"), "developed", "tif");
        assert_eq!(a, root.join("DSC0001.developed.tif"));
        assert_eq!(b, root.join("DSC0001 (2).developed.tif"));
        // An explicitly ROOTED batch (the GUI's export destination, R22-7)
        // still overrides both — the setting is the DEFAULT, not a ceiling.
        let mut rooted = BatchNames::rooted(PathBuf::from("D:/deliver"));
        assert_eq!(
            rooted.claim(raw, "developed", "tif"),
            PathBuf::from("D:/deliver").join("DSC0001.developed.tif")
        );
        // And the read-only-library guard still counts the delivery root as
        // ours: a `match` run on a file that lives there may write beside it.
        let src = root.join("DSC0001.preview.jpg");
        let dst = root.join("DSC0001.matched.json");
        assert!(guard_readonly(&dst, &src).is_ok(), "the delivery root is always writable");
    }

    /// User report 2026-10-18: cleaning the delivery folder deleted the
    /// masters cards are built on. Every master claim lands in the store's
    /// masters folder, never the delivery folder, with the old naming
    /// (`<stem>.<tag>.png`, then `-2`). MUTATION: put `default_out(path, &t,
    /// "png")` back in `unique_out` and the first assertion turns red.
    #[test]
    fn pixel_masters_are_claimed_outside_the_delivery_folder() {
        let raw = PathBuf::from(format!("D:/Photography/Raw/_masters_{}.ARW", std::process::id()));
        let first = unique_out(&raw, "denoise").expect("a free master name");
        let second = unique_out(&raw, "denoise").expect("a second free master name");
        for p in [&first, &second] {
            assert!(p.starts_with(crate::store::masters_dir()), "{} is not in the masters folder", p.display());
            assert!(
                !p.starts_with(crate::config::delivery_root()),
                "{} sits in the delivery folder the user cleans",
                p.display()
            );
            assert!(guard_readonly(p, &raw).is_ok(), "the masters folder is ours to write");
        }
        let stem = stem(&raw);
        assert_eq!(first.file_name().unwrap().to_string_lossy(), format!("{stem}.denoise.png"));
        assert_eq!(second.file_name().unwrap().to_string_lossy(), format!("{stem}.denoise-2.png"));
        let _ = std::fs::remove_file(&first);
        let _ = std::fs::remove_file(&second);
    }

    #[test]
    fn outputs_always_default_outside_the_library() {
        let raw = Path::new("D:/Photography/Raw/2024/Trip/DSC0001.ARW");
        // Exports (deliverable images) stay in ./out; develop STATE (recipe +
        // XMP sidecars) lives in the photo's central develop dir, keyed by the
        // absolute path. Neither ever lands beside the RAW — the library stays
        // read-only by construction.
        assert!(default_out(raw, "developed", "tif").starts_with(crate::config::delivery_root()));
        assert_eq!(xmp_target(raw), crate::store::develop_dir(raw).join("DSC0001.xmp"));
        assert!(guard_readonly(&xmp_target(raw), raw).is_ok(), "the store is always writable");
        // Same stem in a DIFFERENT folder → a different develop dir (the
        // cross-clobber the store exists to prevent).
        let other = Path::new("D:/Photography/Raw/2025/DSC0001.ARW");
        assert_ne!(xmp_target(raw), xmp_target(other));
    }

    /// A pixel master written as TIFF or PNG carries the working space's tag
    /// (`render::write_working_space`) and reads back as the pixels written.
    /// Written untagged, a 16-bit master re-read as "16-bit but carries no
    /// ICC profile", the warning meant for an editor's ProPhoto export (a
    /// real three-frame stack, 2026-09-26).
    /// MUTATION: write with `img.save_with_format(&staged, fmt)` again.
    #[test]
    fn a_pixel_master_carries_the_working_space_tag_and_reads_back_exactly() {
        let dir = crate::test_dir("save-master-tag");
        let img = image::DynamicImage::ImageRgb16(image::ImageBuffer::from_fn(64, 48, |x, y| {
            image::Rgb([(x * 1021) as u16, (y * 1361) as u16, ((x + y) * 577) as u16])
        }));
        for name in ["stack.tif", "heal.png"] {
            let out = dir.join(name);
            save_master(&out, img.clone(), None).unwrap();
            // The TIFF tag through the `tiff` crate, as the reader asks it
            // (image's TIFF probe folds a limits error into "no profile").
            let profile = if name.ends_with(".tif") {
                let file = std::io::BufReader::new(std::fs::File::open(&out).unwrap());
                let mut dec = tiff::decoder::Decoder::new(file).unwrap();
                dec.get_tag_u8_vec(tiff::tags::Tag::IccProfile).ok()
            } else {
                let mut dec = image::ImageReader::open(&out).unwrap().into_decoder().unwrap();
                image::ImageDecoder::icc_profile(&mut dec).unwrap()
            };
            assert_eq!(profile.as_deref(), Some(crate::render::SRGB_ICC), "{name} carries the working space's tag");
            // not-a-consumer-call: the writer's own round-trip fixture.
            let back = crate::decode::load_image(&out).unwrap();
            assert!(back.as_bytes() == img.as_bytes(), "{name} reads back as the pixels written");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refine_preserves_engine_only_mask_state_without_blocking_plain_refinement() {
        use crate::recipe::{
            LocalAdjustment, MaskCombine, MaskComponent, MaskGeometry,
        };

        let component = MaskComponent {
            inverted: false,
            geometry: MaskGeometry::Radial {
                top: 0.2,
                left: 0.2,
                bottom: 0.8,
                right: 0.8,
                feather: 0.4,
                roundness: 0.0,
                flipped: false,
                angle: 0.0,
                midpoint: 50.0,
                mask_version: 2,
            },
            mode: MaskCombine::Subtract,
        };
        let base = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject".into(),
                mask: MaskGeometry::Linear {
                    zero_x: 0.0,
                    zero_y: 0.5,
                    full_x: 1.0,
                    full_y: 0.5,
                },
                components: vec![component.clone()],
                enabled: false,
                exposure_ev: 0.25,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut proposed = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject".into(),
                mask: MaskGeometry::Linear {
                    zero_x: 0.1,
                    zero_y: 0.4,
                    full_x: 0.9,
                    full_y: 0.6,
                },
                exposure_ev: 0.75,
                ..Default::default()
            }],
            ..Default::default()
        };
        carry_over_unrepresentable(&mut proposed, &base, Opinions::default(), None);
        assert!(!proposed.masks[0].enabled);
        assert_eq!(proposed.masks[0].components, vec![component]);
        assert_eq!(
            proposed.masks[0].exposure_ev, 0.75,
            "the model's representable slider refinement must survive"
        );

        let plain_base = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "plain".into(),
                exposure_ev: 0.2,
                ..Default::default()
            }],
            ..Default::default()
        };
        let expected = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "plain".into(),
                mask: MaskGeometry::Linear {
                    zero_x: 0.2,
                    zero_y: 0.3,
                    full_x: 0.8,
                    full_y: 0.7,
                },
                exposure_ev: 0.9,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut refined = expected.clone();
        carry_over_unrepresentable(&mut refined, &plain_base, Opinions::default(), None);
        assert_eq!(refined, expected, "plain masks still take the model response exactly");
    }

    #[test]
    fn a_renamed_state_bearing_mask_falls_back_to_the_base_masks() {
        use crate::recipe::{
            LocalAdjustment, MaskCombine, MaskComponent, MaskGeometry,
        };

        // The user's ordered composition must survive a recipe carry-over.
        let base = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject".into(),
                components: vec![MaskComponent {
                    inverted: false,
                    geometry: MaskGeometry::Radial {
                        top: 0.2,
                        left: 0.2,
                        bottom: 0.8,
                        right: 0.8,
                        feather: 0.4,
                        roundness: 0.0,
                        flipped: false,
                        angle: 0.0,
                        midpoint: 50.0,
                        mask_version: 2,
                    },
                    mode: MaskCombine::Subtract,
                }],
                exposure_ev: 0.25,
                ..Default::default()
            }],
            ..Default::default()
        };
        // The model returned its refined copy under a NEW name — the exact
        // case the old same-name discard sailed past: keeping it alongside
        // the carried base would apply the coverage twice.
        let mut proposed = EditRecipe {
            masks: vec![LocalAdjustment {
                name: "subject refined".into(),
                exposure_ev: 0.9,
                ..Default::default()
            }],
            ..Default::default()
        };
        carry_over_unrepresentable(&mut proposed, &base, Opinions::default(), None);
        assert_eq!(
            proposed.masks, base.masks,
            "identity lost ⇒ the base masks stand, the response's mask edits are discarded"
        );
        assert!(
            proposed.rationale.contains("did not preserve mask identities"),
            "the silent revert must be disclosed: {:?}",
            proposed.rationale
        );
    }

    /// R15: the fit calibration stamp copies ALL FIVE fields — era, curve,
    /// lens profile, both as-shot anchors. A partial stamp re-opens the
    /// dark-base disagreement the stamp exists to close.
    /// A residual that names the frame it was measured on.
    ///
    /// The AI-proposal path solves and scores over the camera's embedded
    /// rendition and stamps the photo's calibration on afterwards, so the
    /// delivered render is a different frame -- differing in chroma by
    /// construction, since `camera_base_knots` matches luma only. The domain
    /// is deliberate (the confidence ladder is calibrated on those numbers);
    /// what was missing was any statement of it, so a reader compared a
    /// printed residual against a picture it never saw.
    ///
    /// The production stamper asks it through `post_stamp_domain_shift`:
    /// `produce_recipe` (analyze / batch / web, via its own saved-first
    /// stamp). CLI `match` stamped a baked source's calibration after its
    /// solve until 2026-09-26 and composes it into the solve now.
    ///
    /// MUTATION: make `post_stamp_domain_shift` return `Some` unconditionally
    /// and the no-shift arm fails; make it return `None` unconditionally and
    /// all three positive arms fail; read the three `*_on` switches instead
    /// of the activity predicates and the switch-without-data arm fails.
    #[test]
    fn a_stamped_calibration_says_the_residual_was_read_on_another_frame() {
        let phrase = |r: &EditRecipe| post_stamp_domain_shift(r);

        // Nothing stamped: the fit already saw the delivered frame, and a note
        // here would be its own false claim.
        let bare = EditRecipe::default();
        assert_eq!(phrase(&bare), None, "an unstamped recipe has no domain shift");

        // A camera curve alone.
        let curve_only = EditRecipe {
            base_curve: vec![[0.0, 0.0], [0.4, 0.6], [1.0, 1.0]],
            ..Default::default()
        };
        assert_eq!(phrase(&curve_only).as_deref(), Some("its camera curve"));

        // A lens profile alone -- and only when a switch is actually ON, since
        // populated arrays with every switch off change no pixel.
        let lens_off = EditRecipe {
            lens_profile: crate::recipe::LensProfile {
                vignette: vec![1.0, 1.1],
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(phrase(&lens_off), None, "arrays without a switch move nothing");
        let mut lens_on = lens_off.clone();
        lens_on.lens_profile.vignette_on = true;
        assert_eq!(phrase(&lens_on).as_deref(), Some("its lens profile"));
        // …and a switch over an EMPTY array is not an active stage either: the
        // renderer skips it (`vignette_active` / `geometry_active`), so the
        // delivered frame IS the frame the fit measured on.
        let mut switch_only = EditRecipe::default();
        switch_only.lens_profile.vignette_on = true;
        switch_only.lens_profile.distortion_on = true;
        switch_only.lens_profile.ca_on = true;
        assert_eq!(phrase(&switch_only), None, "a switch without data moves nothing");

        let mut both = curve_only.clone();
        both.lens_profile.distortion = vec![1.0, 0.99];
        both.lens_profile.distortion_on = true;
        assert_eq!(phrase(&both).as_deref(), Some("its camera curve and its lens profile"));

        // And the note actually renders that phrase, without claiming the two
        // frames are the same.
        let mut rationale = String::new();
        let mut notes: Vec<crate::rationale::Note> = Vec::new();
        note_post_stamp_domain(&mut rationale, &mut notes, phrase(&both));
        assert_eq!(notes.len(), 1, "one stamp, one disclosure");
        assert!(rationale.contains("camera curve and its lens profile"), "{rationale}");
        assert!(rationale.contains("embedded rendition"), "{rationale}");

        // Negative arm: no shift, no note.
        let mut quiet = String::new();
        let mut quiet_notes: Vec<crate::rationale::Note> = Vec::new();
        note_post_stamp_domain(&mut quiet, &mut quiet_notes, phrase(&bare));
        assert!(quiet.is_empty() && quiet_notes.is_empty(), "a no-op stamp must stay silent");
    }

    /// The domain note is read AFTER the carry-over, on the recipe that is
    /// delivered. The saved-first stamp writes the SAVED lens profile (every
    /// component on); a Refine base whose photographer switched those
    /// components off then replaces it through `carry_over_unrepresentable`.
    /// A note read between the two would say the residual was measured
    /// without "its lens profile" while the delivered recipe applies none.
    ///
    /// MUTATION: inside `carry_over_then_note_domain`, read `shift` before
    /// the carry-over and the first arm fails (a note about a lens profile
    /// the recipe no longer has).
    #[test]
    fn the_domain_note_describes_the_recipe_after_the_carry_over() {
        let data = crate::recipe::LensProfile { vignette: vec![1.0, 1.1], ..Default::default() };
        // The stamp's profile: the saved one, every available component on.
        let mut stamped = data.clone();
        stamped.vignette_on = true;
        // The photographer's base: the same data, the switch turned off (an
        // unsaved toggle — exactly what the carry-over exists to preserve).
        let base = EditRecipe { lens_profile: data.clone(), ..Default::default() };
        let mut recipe = EditRecipe { lens_profile: stamped.clone(), ..Default::default() };
        let mut notes: Vec<crate::rationale::Note> = Vec::new();
        carry_over_then_note_domain(&mut recipe, Some(&base), Opinions::default(), &mut notes);
        assert!(!recipe.lens_profile.vignette_on, "premise: the carry-over restored the base's toggle");
        assert!(
            notes.iter().all(|n| n.key != crate::rationale::keys::FIT_RESIDUAL_PRE_CALIBRATION),
            "the delivered recipe applies no lens profile, so no shift may be claimed: {}",
            recipe.rationale
        );
        assert!(recipe.rationale.is_empty(), "{}", recipe.rationale);

        // The positive arm through the same door: a base that keeps the
        // component on is carried, and the note is made exactly once.
        let on = EditRecipe { lens_profile: stamped, ..Default::default() };
        let mut recipe = EditRecipe::default();
        let mut notes: Vec<crate::rationale::Note> = Vec::new();
        carry_over_then_note_domain(&mut recipe, Some(&on), Opinions::default(), &mut notes);
        assert!(recipe.lens_profile.vignette_active(), "premise: the base's profile rode along");
        assert_eq!(
            notes.iter().filter(|n| n.key == crate::rationale::keys::FIT_RESIDUAL_PRE_CALIBRATION).count(),
            1,
            "{}",
            recipe.rationale
        );
        assert!(recipe.rationale.contains("its lens profile"), "{}", recipe.rationale);
    }

    #[test]
    fn the_fit_stamp_carries_the_whole_calibration() {
        let cal = PhotoCalibration {
            version: 1,
            base_curve: vec![[0.0, 0.0], [0.4, 0.6], [1.0, 1.0]],
            lens_profile: crate::recipe::LensProfile {
                vignette: vec![1.0, 1.1],
                vignette_on: true,
                ..Default::default()
            },
            as_shot_k: Some(5476.0),
            as_shot_tint: Some(15.2),
            camera_profile: String::new(),
            look: None,
        };
        let mut r = EditRecipe::default();
        stamp_fit_calibration(&mut r, cal);
        assert_eq!(r.version, 1, "the era stamp rides WITH the curve");
        assert_eq!(r.base_curve, vec![[0.0, 0.0], [0.4, 0.6], [1.0, 1.0]]);
        assert!(r.lens_profile.vignette_on && r.lens_profile.vignette == vec![1.0, 1.1]);
        assert_eq!((r.as_shot_k, r.as_shot_tint), (Some(5476.0), Some(15.2)));
    }

    /// R16: `calibration_recipe` carries every calibration half into the
    /// fit base and NOTHING else — a stray user field there would make the
    /// solve start from an edit instead of a calibration.
    #[test]
    fn the_calibration_recipe_is_calibration_only() {
        let cal = PhotoCalibration {
            version: 1,
            base_curve: vec![[0.0, 0.0], [0.25, 0.4], [0.6, 0.8], [1.0, 1.0]],
            lens_profile: crate::recipe::LensProfile {
                vignette: vec![1.0, 1.05],
                vignette_on: true,
                ..Default::default()
            },
            as_shot_k: Some(5476.0),
            as_shot_tint: Some(15.2),
            camera_profile: String::new(),
            look: None,
        };
        let r = calibration_recipe(cal);
        assert_eq!(r.version, 1);
        assert_eq!(r.base_curve.len(), 4);
        assert!(r.lens_profile.vignette_active());
        assert_eq!((r.as_shot_k, r.as_shot_tint), (Some(5476.0), Some(15.2)));
        let stripped = EditRecipe {
            version: EditRecipe::default().version,
            base_curve: Vec::new(),
            lens_profile: Default::default(),
            as_shot_k: None,
            as_shot_tint: None,
            ..r
        };
        assert!(
            serde_json::to_string(&stripped).unwrap()
                == serde_json::to_string(&EditRecipe::default()).unwrap(),
            "beyond the five calibration halves the base must be a default recipe"
        );
    }

    /// A card's calibration is the same whichever form its develop is in, and
    /// neither layer's edits nor a nested layer rides into the solve's base: a
    /// fit solves a one-layer develop of the photo.
    ///
    /// MUTATION: build `calibration_recipe` over the saved recipe instead of
    /// over a default one.
    #[test]
    fn a_two_layer_develops_calibration_is_its_cards_and_carries_no_layer() {
        let one = EditRecipe {
            exposure_ev: 0.7,
            saturation: 12.0,
            temperature_k: Some(4300.0),
            masks: vec![crate::recipe::LocalAdjustment { name: "m".into(), exposure_ev: 0.5, ..Default::default() }],
            base_curve: vec![[0.0, 0.0], [0.4, 0.5], [1.0, 1.0]],
            lens_profile: crate::recipe::LensProfile { vignette: vec![1.0, 1.05], vignette_on: true, ..Default::default() },
            as_shot_k: Some(5476.0),
            as_shot_tint: Some(15.2),
            camera_profile: "Camera Standard".into(),
            ..Default::default()
        };
        let mut manual_focus = one.clone();
        manual_focus.push_down();
        manual_focus.exposure_ev = -0.4;
        let mut base_focus = manual_focus.clone();
        base_focus.rotate_layers();
        let want = calibration_recipe(PhotoCalibration::of_saved(one));
        assert_eq!((want.camera_profile.as_str(), want.as_shot_k), ("Camera Standard", Some(5476.0)), "premise: a calibration is carried");
        assert_eq!(want.layer_content(), EditRecipe::default(), "no edit of the develop is in it");
        for (form, r) in [("Manual focus", manual_focus), ("Base focus", base_focus)] {
            let got = calibration_recipe(PhotoCalibration::of_saved(r));
            assert_eq!(got.layer_focus(), crate::recipe::LayerFocus::Single, "{form}");
            assert_eq!(got, want, "{form}");
        }
    }

    /// R16 pin: the COMPOSED fit (`fit_recipe_from`) starts from the
    /// calibration base and must hand it back untouched — its solve stages
    /// own tone/saturation/curves only. On a target that IS a develop of
    /// the same base plus a representable grade, the solve must close most
    /// of the gap WITHOUT pegging the saturation cap (the R15 murk was
    /// exactly the cap burning on the base look), and the v0.24.0 two-pass
    /// clamp-order gap cannot exist: solve renders and the canvas render
    /// are the same one-pass `user(base(x))` call by construction.
    #[test]
    fn the_composed_fit_preserves_and_solves_on_its_calibration() {
        let src = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
            image::Rgb([
                (40 + x * 2).min(255) as u8,
                (30 + y * 3).min(255) as u8,
                (60 + x + y).min(255) as u8,
            ])
        }));
        let base = calibration_recipe(PhotoCalibration {
            version: crate::recipe::CALIB_ERA,
            base_curve: vec![[0.0, 0.0], [0.22, 0.26], [0.48, 0.74], [1.0, 1.0]],
            lens_profile: Default::default(),
            as_shot_k: Some(5476.0),
            as_shot_tint: Some(15.2),
            camera_profile: String::new(),
            look: None,
        });
        let graded = EditRecipe {
            exposure_ev: 0.3,
            contrast: 20.0,
            saturation: 25.0,
            ..base.clone()
        };
        let target = crate::render::develop_preview(&src, &graded);
        let rep = crate::fit::fit_recipe_from(&src, &target, &base);
        assert_eq!(
            rep.recipe.base_curve, base.base_curve,
            "the solve must not touch the calibration curve"
        );
        assert_eq!(
            (rep.recipe.as_shot_k, rep.recipe.as_shot_tint),
            (Some(5476.0), Some(15.2)),
            "the as-shot anchors ride through the solve"
        );
        // The engine's own do-no-harm promise (an artificial ramp is exactly
        // the content the near-neutral tone gates were never tuned for, so
        // "closes most of the gap" belongs to the real-pair harness, not
        // here — the terminal reset ceiling is the hard contract).
        assert!(
            rep.err_after <= rep.err_before * 1.25 + 1.3e-3,
            "the composed fit broke its own do-no-harm ceiling ({:.4} -> {:.4})",
            rep.err_before,
            rep.err_after
        );
        assert!(
            rep.recipe.saturation.abs() < 60.0,
            "the saturation cap must have slack on a mild grade (got {:+.1})",
            rep.recipe.saturation
        );
        // THE R16 claim, pinned exactly: the reported residual IS the
        // residual of the canvas's DEVELOP pass (the tonal/colour chain;
        // the GUI's later lens-geometry resample is outside the fit's model
        // — pre-existing and second-order). Recompute err_after through the
        // engine's one-pass path at the fit's own analysis scale and demand
        // equality (the v0.24.0 two-pass mechanism failed this by up to
        // 18.7/255 of pixel drift on saturated content).
        let (s_thumb, t_thumb) = crate::fit::analysis_pair(&src, &target);
        let target_px = crate::fit::pixels_of(&t_thumb);
        let canvas_px = crate::fit::pixels_of(&crate::render::develop_preview(&s_thumb, &rep.recipe));
        let canvas_err =
            crate::fit::look_err_with_evidence(&canvas_px, &target_px, &rep.evidence);
        assert!(
            (canvas_err - rep.err_after).abs() < 1e-6,
            "the fit's number must describe the canvas render exactly \
             (reported {:.6}, canvas {:.6})",
            rep.err_after,
            canvas_err
        );
    }

    /// R16 pin: every refusal path still carries the calibration — a
    /// degenerate pair (flat frame) returns the base look, never the bare
    /// dark-neutral default the R15 murk came from. err_after == err_before
    /// by definition (the refusal renders AS the base).
    #[test]
    fn a_degenerate_pair_still_carries_the_calibration() {
        let flat = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            64,
            48,
            image::Rgb([128, 128, 128]),
        ));
        let base = calibration_recipe(PhotoCalibration {
            version: crate::recipe::CALIB_ERA,
            base_curve: vec![[0.0, 0.0], [0.25, 0.4], [0.6, 0.8], [1.0, 1.0]],
            lens_profile: Default::default(),
            as_shot_k: None,
            as_shot_tint: None,
            camera_profile: String::new(),
            look: None,
        });
        let rep = crate::fit::fit_recipe_from(&flat, &flat, &base);
        assert_eq!(
            rep.recipe.base_curve, base.base_curve,
            "the degenerate refusal must keep the camera look"
        );
        assert!(
            (rep.err_after - rep.err_before).abs() < 1e-6,
            "a refusal reports the base look's own error on both sides"
        );
    }

    /// R16 real-pair harness (ignored): set AUTOSHADE_FIT_REPRO_RAW and
    /// AUTOSHADE_FIT_REPRO_TARGET to a photo and a rendition of it, then run
    /// with `-- --ignored r16 --nocapture`. Prints the OLD neutral-source
    /// fit next to the NEW composed-calibration fit. Pure lib calls — the
    /// develop store is read (calibration authority) but never written.
    ///
    /// R24 batch 2 ran this on six real pairs to retire the joint ladder's
    /// "provisional" label (the table is `fit::tests::
    /// joint_family_is_calibrated_on_the_fixture_set`'s doc). Composed-domain
    /// joint reading, base → fitted:
    ///   A1 astro composite   0.402 → 0.064     A4 low-sat  0.082 → 0.060
    ///   A2 vivid warm        0.332 → 0.064     A5 cropped  0.052 → 0.034
    ///   A3 monochrome        0.050 → 0.014     A6 portrait 0.089 → 0.028
    ///
    /// TWO findings that belong with the numbers, because the next person to
    /// run this harness will otherwise re-derive them the hard way:
    ///   * The reading is DOMAIN-DEPENDENT, and this harness's domain is not
    ///     the CLI's. `autoshade match` solves on the embedded preview and
    ///     stamps the calibration afterwards; this solves with the
    ///     calibration COMPOSED in. On A1 the composed solve is genuinely the
    ///     better fit (look error 0.032 vs the CLI's 0.061), and its joint
    ///     reading says so — 0.064 against the CLI's 0.141. The ladder is
    ///     calibrated on the CLI-domain numbers because that is the domain
    ///     the user's failure was reported in; a pair that reads far HERE is
    ///     therefore worse than the constant suggests, not better.
    ///   * Every one of the six improves by far more than
    ///     [`crate::fit_zoned::JOINT_DRIFT_TOL`], so no real pair has yet
    ///     come at that guard from the wrong side.
    #[test]
    #[ignore = "real-photo repro: needs AUTOSHADE_FIT_REPRO_RAW/_TARGET"]
    fn r16_composed_fit_on_a_real_pair() {
        let (Some(raw), Some(tgt)) = (
            crate::config::live_env("AUTOSHADE_FIT_REPRO_RAW"),
            crate::config::live_env("AUTOSHADE_FIT_REPRO_TARGET"),
        ) else {
            panic!("set AUTOSHADE_FIT_REPRO_RAW and AUTOSHADE_FIT_REPRO_TARGET");
        };
        let raw = std::path::PathBuf::from(raw);
        // Developed under the calibration's camera profile, as `fit_source`
        // does: the profile stage only runs inside the RAW develop.
        let neutral = crate::render::base_develop(
            &raw,
            &crate::render::BasePart::of(&calibration_recipe(fit_calibration(&raw))),
            Some(1280),
        )
        .expect("neutral develop");
        let target =
            // baked-by-construction: the repro env var names a finished rendition.
            crate::decode::load_image(std::path::Path::new(&tgt)).expect("target loads");
        let old = crate::fit::fit_recipe(&neutral, &target);
        eprintln!(
            "OLD (neutral source):      err {:.4} -> {:.4}, ev {:+.2}, sat {:+.1}, cast {}",
            old.err_before,
            old.err_after,
            old.recipe.exposure_ev,
            old.recipe.saturation,
            if old.recipe.red_curve.is_empty() { "withheld/empty" } else { "attached" },
        );
        let fit_base = calibration_recipe(fit_calibration(&raw));
        // The tone gate's misprediction reading in THIS (composed) domain —
        // the anchor table at `NEUTRAL_MISPREDICTION_MAX` was measured in
        // the embedded-preview domain; this prints the composed-domain
        // counterpart per pair so both domains stay measured.
        {
            let edge = crate::fit::ANALYZE_EDGE;
            let s_base = crate::render::develop_preview(&crate::render::thumbnail(&neutral, edge, edge), &fit_base);
            let m = crate::fit::neutral_gate_misprediction(
                &crate::fit::pixels_of(&s_base),
                &crate::fit::pixels_of(&crate::render::thumbnail(&target, edge, edge)),
            );
            eprintln!("composed-domain misprediction: {m:.4}");
        }
        let new = crate::fit::fit_recipe_from(&neutral, &target, &fit_base);
        eprintln!(
            "NEW (composed calibration): err {:.4} -> {:.4}, ev {:+.2}, sat {:+.1}, cast {}, base {} pts",
            new.err_before,
            new.err_after,
            new.recipe.exposure_ev,
            new.recipe.saturation,
            if new.recipe.red_curve.is_empty() { "withheld/empty" } else { "attached" },
            new.recipe.base_curve.len(),
        );
        // Optional artifact for visual verification: the composed recipe as
        // JSON, renderable via `autoshade apply` (third repro round on this
        // pair — the eyes keep finding what the scalar cannot). Written
        // BEFORE the comparison assert: the artifact is diagnostics, not a
        // prize for passing.
        if let Some(out) = crate::config::live_env("AUTOSHADE_FIT_REPRO_OUT") {
            std::fs::write(&out, serde_json::to_string_pretty(&new.recipe).unwrap())
                .expect("write repro recipe");
            eprintln!("repro recipe -> {out}");
        }
        // The composed solve pays a small stiffness cost for carrying the
        // calibration (sliders act through the base curve's compression):
        // measured 0.0252 -> 0.0267 (+6% relative) on the live pair after
        // R17 un-poisoned both solves' tone evidence. The bound owed here is
        // "seeding must not MEANINGFULLY regress the fit", expressed as 10%
        // relative plus the additive floor the old absolute bound used —
        // diagnostics against the retired arm, not the contract.
        assert!(
            new.err_after <= old.err_after * 1.10 + 1e-3,
            "seeding must not meaningfully regress the fit ({:.4} vs {:.4})",
            new.err_after,
            old.err_after
        );
        // The contract R17 actually bought, standing on its own: the
        // composed render's luma quantiles sit ON the target's (the murk
        // this pair keeps re-teaching was ~13/255 of mid-band gap while the
        // scalar claimed victory; measured post-R17: 1.6/255 mean).
        let luma_q = |img: &image::DynamicImage| -> Vec<f32> {
            let mut l: Vec<f32> = crate::fit::pixels_of(img)
                .iter()
                .map(|p| 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2])
                .collect();
            l.sort_by(f32::total_cmp);
            [0.05f32, 0.25, 0.50, 0.75, 0.95]
                .iter()
                .map(|&p| l[((l.len() - 1) as f32 * p) as usize])
                .collect()
        };
        let edge = crate::fit::ANALYZE_EDGE;
        let fitted = crate::render::develop_preview(&crate::render::thumbnail(&neutral, edge, edge), &new.recipe);
        let qf = luma_q(&fitted);
        let qt = luma_q(&crate::render::thumbnail(&target, edge, edge));
        let mean_gap: f32 =
            qf.iter().zip(&qt).map(|(a, b)| (a - b).abs()).sum::<f32>() / qf.len() as f32;
        assert!(
            mean_gap <= 6.0 / 255.0,
            "the composed render drifted off the target's tone distribution \
             (mean quantile gap {:.1}/255)",
            mean_gap * 255.0
        );
        // R23-6 E-14: the five global luma quantiles above are the whole
        // contract this harness had, and they are structurally blind to the
        // failure the user reports — a fit whose value ranges are wrong can
        // hold every global quantile. Print the JOINT family per bucket
        // (base vs finished, so the direction is visible, not just the
        // level), and assert the same bounded-drift rule the fit itself
        // applies. The per-bucket ASSERTION stays opt-in until real failure
        // pairs exist to calibrate a per-bucket ceiling against
        // (AUTOSHADE_FIT_REPRO_JOINT_MAX=<f32>) — a number invented here
        // would be a guess wearing a test's clothes.
        let src_px = crate::fit::pixels_of(&crate::render::develop_preview(
            &crate::render::thumbnail(&neutral, edge, edge),
            &fit_base,
        ));
        let tgt_px = crate::fit::pixels_of(&crate::render::thumbnail(&target, edge, edge));
        let fit_px = crate::fit::pixels_of(&fitted);
        for (side, px) in [("base", &src_px), ("fitted", &fit_px)] {
            for b in crate::fit_zoned::joint_buckets(px, &tgt_px) {
                eprintln!(
                    "joint {side:<6} {:<18} err {:.4}  share {:.3}",
                    b.label, b.err, b.share
                );
            }
        }
        let jb = crate::fit_zoned::joint_reading(&src_px, &tgt_px);
        let ja = crate::fit_zoned::joint_reading(&fit_px, &tgt_px);
        eprintln!("joint reading: base {jb:?}\njoint reading: fit  {ja:?}");
        // The LADDER's verdict on this pair, printed beside the raw reading
        // (R24 batch 2): the numbers above are what a calibration round
        // measures, but "does this pair warn, and what does it claim" is what
        // a calibration round DECIDES, and re-deriving it by hand from two
        // constants is how a review misses that the two disagree.
        eprintln!(
            "ladder: confidence {:.3}, joint FAR warning {} (line {}, reading {:.4})",
            new.recipe.confidence,
            if ja.is_some_and(|r| r.weighted >= crate::fit_zoned::JOINT_FAR_ERR) {
                "RAISED"
            } else {
                "silent"
            },
            crate::fit_zoned::JOINT_FAR_ERR,
            ja.map(|r| r.weighted).unwrap_or(f32::NAN),
        );
        eprintln!(
            "ladder: same-frame check {} (source {}x{}, target {}x{})",
            if crate::fit::same_frame_plausible(&neutral, &target) {
                "passed"
            } else {
                "WARNED — the reported confidence is capped"
            },
            neutral.width(),
            neutral.height(),
            target.width(),
            target.height(),
        );
        if let (Some(b), Some(a)) = (jb, ja) {
            assert!(
                a.weighted <= b.weighted + crate::fit_zoned::JOINT_DRIFT_TOL,
                "the fit pushed the joint value-range distributions further \
                 apart than leaving the photo alone ({:.4} -> {:.4})",
                b.weighted,
                a.weighted
            );
            if let Some(max) = crate::config::live_env("AUTOSHADE_FIT_REPRO_JOINT_MAX") {
                let max: f32 = max.trim().parse().expect("AUTOSHADE_FIT_REPRO_JOINT_MAX");
                for bucket in crate::fit_zoned::joint_buckets(&fit_px, &tgt_px) {
                    assert!(
                        bucket.err <= max,
                        "value range {} misses by {:.4} (ceiling {max})",
                        bucket.label,
                        bucket.err
                    );
                }
            }
        }
    }

    /// L09#1: the pre-pay output preflight — a directory target refuses
    /// with a message naming it (the case that used to bill the analysis
    /// first and bail at write_recipe after).
    #[test]
    fn preflight_out_refuses_a_directory_target() {
        let root =
            std::env::temp_dir().join(format!("autoshade-preflight-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // The raw lives in its OWN folder: targeting the raw's folder trips
        // the read-only-library guard first, which is correct but not what
        // this test pins — the directory-shape refusal is.
        let target_dir = root.join("exports");
        std::fs::create_dir_all(&target_dir).unwrap();
        let raw_dir = root.join("library");
        std::fs::create_dir_all(&raw_dir).unwrap();
        let raw = raw_dir.join("photo.arw");
        let e = preflight_out(&target_dir, &raw).unwrap_err().to_string();
        assert!(e.contains("is a directory"), "{e}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// L10-7: the write probe consumes itself — an export dir must not
    /// accumulate probe residue on every preflighted command.
    #[test]
    fn preflight_out_leaves_no_probe_residue() {
        let root =
            std::env::temp_dir().join(format!("autoshade-preflight-probe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let raw_dir = root.join("library");
        std::fs::create_dir_all(&raw_dir).unwrap();
        let raw = raw_dir.join("photo.arw");
        let target = root.join("exports").join("x.png");
        preflight_out(&target, &raw).expect("a writable parent passes");
        let leftovers: Vec<_> = std::fs::read_dir(root.join("exports"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(leftovers.is_empty(), "the probe cleaned up after itself: {leftovers:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// L10-8: a missing analysis key refuses BEFORE the paid proposal (and
    /// before the decode — the fixture path does not even exist).
    #[test]
    fn a_missing_analysis_key_refuses_before_the_paid_proposal() {
        let cfg = crate::config::Config {
            openai_api_key: Some("test-key".into()),
            openai_base_url: "http://127.0.0.1:1".into(),
            openai_image_model: "test-image".into(),
            openai_image_quality: "auto".into(),
            openai_image_max_px: 4_000_000,
            image_provider: "api".into(),
            image_gen_endpoint: None,
            analysis_provider: "api".into(),
            analysis_model: "gpt-5.5".into(),
            analysis_effort: None,
            analysis_api_family: "auto".into(),
            claude_bin: "claude".into(),
            analysis_api_key: None,
            analysis_base_url: "http://127.0.0.1:1".into(),
            python_bin: "python".into(),
            denoise_model: "scunet_color_real_psnr".into(),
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
        };
        let e = produce_recipe(
            Path::new("this-file-does-not-exist.arw"),
            None,
            &cfg,
            false,
            None,
            None,
            GradeRequest::default(),
            false,
            crate::diag::stderr(),
        )
        .expect_err("no analysis key + api provider must refuse up front")
        .to_string();
        assert!(
            e.contains("analysis") && e.contains("AFTER the paid proposal"),
            "the refusal names the reason, not a decode error: {e}"
        );
    }

    /// R23-2, feedback #6: the develop that ASKED for the reference looks and
    /// got none must SAY so — with no library, with a search that found
    /// nothing, and with a known cause. Exercised at the seam they converge on.
    #[test]
    fn every_silent_style_arm_now_discloses_itself() {
        use crate::rationale::{keys, render_one};
        let note = |strength, reference, err| style_gap_note(strength, reference, err, false);

        // Arm (a): no library file at all — `Loaded::Absent`, so no cause,
        // and no reference.
        let a = note(0.65, None, None).expect("a fresh install must not stay silent");
        assert_eq!(a.key, keys::STYLE_NO_REFERENCE);
        let text = render_one(&a);
        assert!(text.contains("65%"), "the slider position the user set: {text}");
        assert!(
            text.contains("Reference library"),
            "and where to fix it, in the GUI the user is looking at: {text}"
        );

        // Arm (b): the library loaded, was searched, and nothing in it shares
        // this photo's scene and light — that is the cause, and it is named.
        // MUTATION: drop the `searched_none` arm (it reads as "no library").
        let b = style_gap_note(0.3, None, None, true).expect("a search that found nothing is not silent");
        assert_eq!(b.key, keys::STYLE_NO_SHARED_LIGHT);
        assert!(render_one(&b).contains("scene and light") && render_one(&b).contains("30%"), "{}", render_one(&b));
        assert!(style_gap_note(0.3, Some("REFERENCE LOOKS — …"), None, true).is_none(), "found ⇒ silent");

        // Arm (c): a known cause — an unusable file, embedding switched off —
        // survives, because it names what to fix.
        let c = note(0.3, None, Some("it is format v0, this build reads v1 — rebuild it"))
            .expect("an unusable library still discloses");
        assert_eq!(c.key, keys::STYLE_UNAVAILABLE);
        assert!(render_one(&c).contains("format v0"), "the cause rides along");

        // …and the two NEGATIVE controls, which is what stops this from
        // becoming a note on every develop: a reference that arrived, and a
        // slider the user turned off.
        assert!(
            note(0.65, Some("REFERENCE LOOKS — …"), None).is_none(),
            "no complaint when the reference is right there"
        );
        assert!(
            note(0.0, None, None).is_none(),
            "style switched OFF is not a failure to disclose"
        );
    }

    /// R23-2, feedback #6's headline ("I have no idea which library it is
    /// referencing"): a develop that found references names them, by file
    /// name and never by folder (the string is persisted and displayed).
    #[test]
    fn a_develop_names_the_reference_looks_it_followed() {
        use crate::rationale::render_one;
        let files: Vec<String> = ["sunset-01", "harbour", "dune-03"].map(String::from).to_vec();
        let text = render_one(&references_note(&files).expect("a search discloses itself"));
        assert!(text.contains("sunset-01, harbour, dune-03"), "the looks by name: {text}");
        assert!(text.contains("the 3 closest"), "…and how many answered: {text}");
        // Nothing found ⇒ no claim (the gap note owns that case).
        assert!(references_note(&[]).is_none());
    }

    /// Library OR direction (user ruling 2026-10-14): unsaid, the words
    /// decide; said, it is obeyed — except `library` with words, which is
    /// refused rather than dropping them. Under `Direction` the library is
    /// not searched and its gap note cannot fire.
    #[test]
    fn a_develop_is_guided_by_the_library_or_the_direction_never_both() {
        assert_eq!(Guide::resolve(None, None).unwrap(), Guide::Library);
        assert_eq!(Guide::resolve(None, Some("   ")).unwrap(), Guide::Library);
        assert_eq!(Guide::resolve(None, Some("warmer")).unwrap(), Guide::Direction);
        assert_eq!(Guide::resolve(Some(Guide::Direction), None).unwrap(), Guide::Direction);
        let err = Guide::resolve(Some(Guide::Library), Some("warmer")).unwrap_err().to_string();
        assert!(err.contains("either/or"), "{err}");
        for g in [Guide::Library, Guide::Direction] {
            assert_eq!(Guide::parse(g.as_str()).unwrap(), g);
            assert_eq!(serde_json::to_string(&g).unwrap(), format!("\"{}\"", g.as_str()));
        }
        assert!(Guide::parse("both").is_err());
        assert_eq!(GradeRequest::default().guide, Guide::Library);

        let lib = GradeRequest::with_style(0.7);
        let dir = GradeRequest { guide: Guide::Direction, ..lib };
        assert_eq!(lib.library_style(), 0.7);
        assert_eq!(dir.library_style(), 0.0, "a direction-guided develop never searches");
        assert!(style_gap_note(dir.library_style(), None, None, true).is_none(), "and claims no missing reference");
        // The wiring the arithmetic above stands for.
        let src = crate::source_before_tests(include_str!("pipeline.rs")).to_string()
            + crate::source_before_tests(include_str!("pipeline/references.rs"));
        for needle in [
            concat!("(req.library_style() > 0.0)", ".then(crate::library::load)"),
            concat!("style_gap_note(req.library_style(), ", "ref_str"),
            concat!("Guide::Library => ", "None,"),
            concat!("Guide::Direction => ", "guidance,"),
        ] {
            assert!(src.contains(needle), "produce_recipe must apply the guide: {needle}");
        }
    }

    /// L09#1: a missing parent is created up-front (the documented
    /// trade-off: an empty dir if the paid call then fails beats burning
    /// the call), and a parent that is a FILE refuses — the exact failure
    /// that used to land after payment.
    #[test]
    fn preflight_out_creates_a_missing_parent_and_refuses_a_file_parent() {
        let root =
            std::env::temp_dir().join(format!("autoshade-preflight-par-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Separate library dir — a target under the raw's own folder is the
        // guard's case, not this test's (see the directory-target test).
        let raw_dir = root.join("library");
        std::fs::create_dir_all(&raw_dir).unwrap();
        let raw = raw_dir.join("photo.arw");
        let target = root.join("exports").join("a").join("c.png");
        preflight_out(&target, &raw).expect("a missing parent chain is created");
        assert!(root.join("exports").join("a").is_dir(), "the parent now exists");
        let f = root.join("f.txt");
        std::fs::write(&f, b"x").unwrap();
        assert!(
            preflight_out(&f.join("x.png"), &raw).is_err(),
            "a file in the parent chain refuses (create_dir_all fails)"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// B2: the style-look summary reaches EVERY reviewer of one analysis —
    /// the verifier, the first judgement, and the re-judge inside every
    /// hint-guided revision round.
    ///
    /// The last of those is the load-bearing one. The judge can BUY a revision,
    /// so a re-judge that did not know the look would spend the revision
    /// removing it — which is the observed behaviour this batch exists to fix.
    /// `produce_recipe` builds ONE `GradeIntent` through `grade_intent` and
    /// every reviewer closure closes over that one value, so the rounds cannot
    /// disagree; the second half of this test is what keeps it that way.
    ///
    /// MUTATION: drop the `style_look` argument from `grade_intent`'s
    /// initializer (the first assert fails), or hand the hint round a freshly
    /// built `GradeIntent` of its own (the source guard fails).
    #[test]
    fn the_style_look_summary_reaches_every_reviewer_including_the_revision_round() {
        let req = GradeRequest {
            strength: crate::recipe::GradeStrength::new(0.9),
            adherence: DirectionAdherence::new(0.2),
            ..GradeRequest::with_style(0.7)
        };
        let intent = grade_intent(&req, None, Some("warm golden tones"));
        assert_eq!(intent.style_look, Some("warm golden tones"), "the look must reach the intent");
        assert_eq!(grade_intent(&req, Some("moodier"), None).direction, Some("moodier"), "and so must a direction");
        assert_eq!(intent.strength.get(), 0.9);
        assert_eq!(intent.adherence.get(), 0.2);
        // No library, no claim: the reviewers are told nothing rather than an
        // empty look.
        assert_eq!(grade_intent(&req, None, None).style_look, None);

        // …and there is exactly ONE place in this file that builds one. A
        // second literal is how the revision round would come to judge against
        // a different brief than the round it is revising — the needle is
        // assembled so this assertion cannot match itself.
        let needle = concat!("GradeIntent", " {");
        assert_eq!(
            include_str!("pipeline.rs").matches(needle).count(),
            1,
            "every reviewer in this file must share `grade_intent`'s one construction"
        );
    }

    /// B2, the search half: `produce_recipe` hands the reviewers the look the
    /// references name (`library::look_summary`). A unit test cannot drive
    /// that path — it needs a library and a paid call — so the wiring is
    /// asserted at the source: without it the field could be pinned to `None`
    /// in production and every behavioural test would stay green.
    #[test]
    fn the_reviewers_are_given_the_look_the_references_name() {
        let src = crate::source_before_tests(include_str!("pipeline.rs"));
        assert!(
            src.contains(concat!("let style_look = crate::library::", "look_summary(&hits);")),
            "produce_recipe must take the reviewers' look from the search's hits"
        );
        assert!(
            src.contains(concat!("grade_intent(&req, user_direction, ", "style_look.as_deref())")),
            "…and hand that look to the one shared intent"
        );
    }

    /// The adjust envelope carries the current edit and the request, asks
    /// for the COMPLETE replacing recipe (not a delta), and names the
    /// content-cut masks by the schema's own target words.
    #[test]
    fn the_adjust_envelope_carries_the_edit_and_the_request() {
        let base = r#"{"exposure_ev":0.25,"masks":[]}"#;
        let text = adjust_envelope(base, Some("darken the sky a little"));
        assert!(text.contains(base), "the current edit rides verbatim");
        assert!(text.ends_with("REQUEST: darken the sky a little"), "the request is the last thing read");
        assert!(text.contains("COMPLETE EditRecipe that REPLACES"), "a full recipe, not a delta");
        for what in crate::advisor::catalogue::AI_MASK_TARGETS {
            assert!(text.contains(&format!("what={what}")), "the envelope names `{what}` as the schema does");
        }
        assert!(text.contains("byte-exact"), "an existing mask is edited by name, not duplicated");
        let plain = adjust_envelope(base, None);
        assert!(plain.ends_with("REQUEST: make a small, tasteful improvement"), "no request → the default");
    }

    #[test]
    fn adherence_note_rides_only_with_a_direction() {
        assert_eq!(direction_adherence_tier(None, DirectionAdherence::default()), None);
        assert_eq!(direction_adherence_tier(Some("   "), DirectionAdherence::default()), None);
        assert_eq!(
            direction_adherence_tier(Some("warmer"), DirectionAdherence::new(0.2)),
            Some("hint")
        );
        assert_eq!(
            direction_adherence_tier(Some("warmer"), DirectionAdherence::default()),
            Some("direct")
        );
        assert_eq!(
            direction_adherence_tier(Some("warmer"), DirectionAdherence::new(0.9)),
            Some("brief")
        );
    }
}

#[cfg(test)]
mod develop_surface_tests {
    use super::*;

    fn scratch_photo(tag: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("autoshade-pipe-surface-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join(format!("_pipe_surface_{tag}.arw"));
        std::fs::write(&raw, b"raw").unwrap();
        let _ = std::fs::remove_dir_all(crate::store::develop_dir(&raw));
        (dir, raw)
    }

    /// GROUP C (2026-10-26): the export says which GLOBAL controls the .xmp
    /// cannot carry, not only which masks — the GUI said both, the other
    /// surfaces only the masks, so a lens blur exported from the CLI vanished
    /// from the file in silence.
    #[test]
    fn the_export_names_the_global_controls_the_xmp_cannot_carry() {
        let (dir, raw) = scratch_photo("globals");
        let to = raw.with_extension("xmp");
        let r = EditRecipe {
            lens_blur: Some(crate::render::LensBlur { depth_map: "depth.png".into(), ..Default::default() }),
            ..Default::default()
        };
        let collector = crate::diag::Collector::new();
        let (_, _, losses) = xmp_export_bytes(&raw, &r, &to, &collector).unwrap();
        let said: Vec<String> = collector.take().into_iter().map(|l| l.text).collect();
        assert!(
            said.iter().any(|t| t.contains("lens blur")),
            "the CLI channel must name the lens blur: {said:?}"
        );
        let lines = xmp_loss_lines(&r, &losses);
        assert!(lines.iter().any(|t| t.contains("lens blur")), "…and so must the lines a web reply carries: {lines:?}");
        let clean = EditRecipe { exposure_ev: 0.3, ..Default::default() };
        let (_, _, none) = xmp_export_bytes(&raw, &clean, &to, &collector).unwrap();
        assert!(xmp_loss_lines(&clean, &none).is_empty(), "a faithful export says nothing");
        let _ = std::fs::remove_dir_all(crate::store::develop_dir(&raw));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The import door is the one that may WRITE: the user asked for this
    /// file, so an AutoShade payload's mask raster is placed into the photo's
    /// develop dir (the detector's silent read never does), the lens profile
    /// follows the file's own switch, the tag is the file's, and what the read
    /// could not parse is handed back. A file with nothing in it comes back
    /// as a no-op, unstamped, so the surface can say so.
    #[test]
    fn import_xmp_places_what_the_user_asked_for_and_says_what_it_cost() {
        use crate::recipe::{LocalAdjustment, MaskGeometry};
        let (dir, raw) = scratch_photo("import");
        let dev = crate::store::develop_dir(&raw);
        let tile = dir.join("tile-import.png");
        std::fs::write(&tile, b"png tile bytes").unwrap();
        let r = EditRecipe {
            exposure_ev: 0.3,
            masks: vec![LocalAdjustment {
                mask: MaskGeometry::Bitmap { path: tile.to_string_lossy().into_owned() },
                exposure_ev: 0.5,
                ..Default::default()
            }],
            ..Default::default()
        };
        let text = xmp::recipe_to_xmp(&r);
        assert!(!dev.exists(), "premise: the photo has no develop dir");
        let imp = import_xmp(&raw, &text, crate::diag::silent());
        assert!(!imp.recipe.is_noop(), "the develop came in");
        assert_eq!(imp.tag, crate::store::xmp_tag(&text));
        assert_eq!(imp.imported_masks, 1);
        assert!(
            std::fs::read_dir(&dev).is_ok_and(|d| d
                .flatten()
                .any(|e| std::fs::read(e.path()).is_ok_and(|b| b == b"png tile bytes"))),
            "the payload's raster is placed into the develop dir"
        );
        assert_eq!(
            imp.recipe.lens_profile,
            fresh_lens_profile_for_sidecar(&raw, Some(&text)),
            "the lens profile is the one the file's own switch decides"
        );

        let bad = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
                   xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description \
                   rdf:about=\"\" xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\" \
                   crs:Contrast2012=\"+20\" crs:Exposure2012=\"lots\"/></rdf:RDF></x:xmpmeta>";
        let imp = import_xmp(&raw, bad, crate::diag::silent());
        assert!(
            imp.bad_numbers.iter().any(|n| n.contains("Exposure2012")),
            "the unparsable number is handed back: {:?}",
            imp.bad_numbers
        );

        let neutral = xmp::recipe_to_xmp(&EditRecipe::default());
        let imp = import_xmp(&raw, &neutral, crate::diag::silent());
        assert!(imp.recipe.is_noop(), "nothing to import comes back as a no-op");
        let _ = std::fs::remove_dir_all(&dev);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The export and import doors over a two-layer develop, in either form:
    /// the file is the same, the surfaces name the manual layer it cannot
    /// carry for Lightroom, and importing it brings back both layers and places
    /// both layers' rasters, while the count of Lightroom masks is the base
    /// layer's, the only ones the `crs:` settings describe.
    ///
    /// MUTATION: count `recipe.all_masks()` in `import_xmp_onto` (two masks are
    /// reported), or drop `base_form` from the writer (two files).
    #[test]
    fn a_two_layer_develop_leaves_and_comes_back_through_the_xmp_in_either_form() {
        use crate::recipe::{LayerFocus, LocalAdjustment, MaskGeometry};
        let (dir, raw) = scratch_photo("two-layer");
        let dev = crate::store::develop_dir(&raw);
        let to = raw.with_extension("xmp");
        let mask = |name: &str, bytes: &[u8]| {
            let at = dir.join(name);
            std::fs::write(&at, bytes).unwrap();
            LocalAdjustment {
                mask: MaskGeometry::Bitmap { path: at.to_string_lossy().into_owned() },
                exposure_ev: 0.5,
                ..Default::default()
            }
        };
        let manual = EditRecipe { saturation: -30.0, masks: vec![mask("tile-manual.png", b"the manual tile")], ..Default::default() };
        let base_focus = EditRecipe {
            exposure_ev: 0.3,
            masks: vec![mask("tile-base.png", b"the base tile")],
            manual_layer: Some(Box::new(manual)),
            ..Default::default()
        };
        let mut manual_focus = base_focus.clone();
        manual_focus.rotate_layers();
        let mut files = Vec::new();
        for (form, r) in [("Manual focus", &manual_focus), ("Base focus", &base_focus)] {
            let collector = crate::diag::Collector::new();
            let (bytes, _, losses) = xmp_export_bytes(&raw, r, &to, &collector).unwrap();
            let said = xmp_loss_lines(r, &losses);
            assert!(said.iter().any(|t| t.contains("the manual layer")), "{form}: {said:?}");
            assert!(collector.take().iter().any(|l| l.text.contains("the manual layer")), "{form}: the CLI's channel says it too");

            let _ = std::fs::remove_dir_all(&dev);
            let imp = import_xmp(&raw, std::str::from_utf8(&bytes).unwrap(), crate::diag::silent());
            assert_eq!((imp.imported_masks, imp.recipe.layer_focus()), (1, LayerFocus::Base), "{form}");
            let manual_saturation = imp.recipe.manual_layer.as_ref().map(|m| m.saturation);
            assert_eq!((imp.recipe.exposure_ev, manual_saturation), (0.3, Some(-30.0)), "{form}: both layers");
            let mut brought = imp.recipe;
            let placed: Vec<Vec<u8>> =
                brought.raster_paths_mut().into_iter().map(|p| std::fs::read(p.as_str()).unwrap_or_default()).collect();
            assert_eq!(placed.len(), 2, "{form}");
            for tile in [b"the base tile".as_slice(), b"the manual tile"] {
                assert!(placed.iter().any(|b| b == tile), "{form}: both layers' rasters, beside the develop");
            }
            files.push(bytes);
        }
        assert_eq!(files[0], files[1], "one develop, one file");
        let _ = std::fs::remove_dir_all(&dev);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Analyze (web and CLI) publishes through the same single-generation
    /// commit as a save, and writes no .xmp: a projection an earlier build
    /// left beside the recipe is retired in that generation, whether the
    /// develop sits on an AI-generated master or on the source.
    #[test]
    fn an_analyzed_develop_writes_no_xmp_and_retires_a_stale_one() {
        let (dir, raw) = scratch_photo("analyze-gen");
        let dev = crate::store::develop_dir(&raw);
        std::fs::create_dir_all(&dev).unwrap();
        let master = dev.join("generated-1.png");
        std::fs::write(&master, b"png").unwrap();
        crate::store::write_pixel_source(&raw, &master, true).unwrap();
        let target = xmp_target(&raw);
        std::fs::write(&target, b"<x:xmpmeta/>").unwrap();
        let r = EditRecipe { exposure_ev: 0.4, ..Default::default() };
        commit_analyzed_develop(&raw, &r, crate::diag::stderr()).unwrap();
        assert!(!target.exists(), "AI pixels: the stale projection is retired in the same generation");
        assert!(crate::store::recipe_target(&raw).exists(), "the recipe landed");

        let (dir2, raw2) = scratch_photo("analyze-src");
        std::fs::create_dir_all(crate::store::develop_dir(&raw2)).unwrap();
        std::fs::write(xmp_target(&raw2), b"<x:xmpmeta/>").unwrap();
        commit_analyzed_develop(&raw2, &r, crate::diag::stderr()).unwrap();
        assert!(!xmp_target(&raw2).exists(), "a source develop retires it too and writes none");
        assert!(!raw2.with_extension("xmp").exists(), "and nothing lands beside the photo");
        assert!(crate::store::recipe_target(&raw2).exists());
        for d in [&dev, &crate::store::develop_dir(&raw2), &dir, &dir2] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    /// GROUP H (2026-10-26): the relative `./out` is ours only when it does
    /// not sit inside the photo's own folder. A CLI run from inside the
    /// library made `./out` a subfolder of it, and the unconditional allowance
    /// wrote deliverables into the read-only library. The photo here does not
    /// need to exist — the guard is lexical over the current directory, which
    /// is where `./out` resolves.
    #[test]
    fn a_relative_out_inside_the_photos_own_folder_is_refused() {
        // The default delivery folder and a private store, never this machine's
        // settings: `guard_readonly` reads the configured delivery folder, and a
        // configured one changes the very hint this test pins.
        let store = std::env::temp_dir().join(format!("_guard_h_store_{}", std::process::id()));
        let guard_readonly = |out: &Path, raw: &Path| guard_readonly_in(out, raw, &store, Path::new("out"));
        let cwd = std::env::current_dir().unwrap();
        let photo = cwd.join("_guard_h_photo.png");
        let err = guard_readonly(Path::new("out/_guard_h_photo.developed.tif"), &photo)
            .expect_err("./out inside the photo's folder is the library, not ours");
        let refused = err.downcast_ref::<SourceFolderRefused>().expect("the typed refusal");
        assert_eq!(refused.relative_inside.as_deref(), Some(Path::new("out")), "aimed at the relative ./out: {err:#}");
        // The hint cannot send the user to ./out — that is the folder refused.
        let hint = err.to_string();
        assert!(!hint.contains("Write outputs to ./out"), "{hint}");
        assert!(
            hint.ends_with(
                "AutoShade was run from inside the photo's folder, so ./out is a folder inside the photos. \
                 Run it from another folder, or pass -o with a folder outside the photos."
            ),
            "{hint}"
        );
        // Any other write into the photo's folder keeps the old hint.
        let beside = guard_readonly(&cwd.join("_guard_h_photo.developed.tif"), &photo).expect_err("beside the photo");
        let beside_refused = beside.downcast_ref::<SourceFolderRefused>().expect("the typed refusal");
        assert!(beside_refused.relative_inside.is_none());
        assert!(beside.to_string().ends_with("Write outputs to ./out (the default) instead."), "{beside}");
        // ./out OUTSIDE the photo's folder stays ours…
        let elsewhere = cwd.parent().unwrap().join("_guard_h_elsewhere").join("p.png");
        assert!(guard_readonly(Path::new("out/p.developed.tif"), &elsewhere).is_ok());
        // …and so does writing beside a photo that itself lives in ./out.
        assert!(guard_readonly(Path::new("out/q.matched.json"), Path::new("out/q.preview.jpg")).is_ok());
    }

    /// A store root ABOVE the photo's folder (`AUTOSHADE_DATA_DIR` set to a
    /// drive root, or to the library's parent) opens none of the library: the
    /// store's allowance covers the areas the store lays out (the develops and
    /// the masters), not every folder that happens to sit beneath its root.
    #[test]
    fn a_store_root_above_the_photos_folder_does_not_open_the_library() {
        let store = std::env::temp_dir().join(format!("_guard_store_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&store);
        let folder = store.join("library").join("roll-0001");
        let photo = folder.join("roll-0001.png");
        let delivery = Path::new("out");
        // (a) -o into the photo's own folder is the library, whoever its parent is.
        let err = guard_readonly_in(&folder.join("roll-0001.developed.tif"), &photo, &store, delivery)
            .expect_err("the photo's folder beneath the store root is still the library");
        assert!(err.downcast_ref::<SourceFolderRefused>().is_some(), "{err:#}");
        // An existing photo in a sibling folder beneath the store is not ours to replace either.
        let sibling = store.join("library").join("roll-0002").join("roll-0002.png");
        std::fs::create_dir_all(sibling.parent().unwrap()).unwrap();
        std::fs::write(&sibling, b"png").unwrap();
        let err = guard_readonly_in(&sibling, &photo, &store, delivery).expect_err("a library photo");
        assert!(err.downcast_ref::<OverwriteRefused>().is_some(), "{err:#}");
        // (c) The store's own areas stay writable for that library photo…
        let develop = store.join("develops").join("roll-0001-key").join("roll-0001.xmp");
        assert!(guard_readonly_in(&develop, &photo, &store, delivery).is_ok(), "its develop dir");
        let master = store.join("masters").join("roll-0001.denoise.png");
        assert!(guard_readonly_in(&master, &photo, &store, delivery).is_ok(), "the masters folder");
        // …even when the store root IS the photo's folder.
        assert!(guard_readonly_in(&folder.join("develops").join("k").join("roll-0001.xmp"), &photo, &folder, delivery).is_ok());
        assert!(guard_readonly_in(&folder.join("roll-0001.developed.tif"), &photo, &folder, delivery).is_err());
        // (b) A photo that itself lives in a store area writes beside it.
        let generated = store.join("develops").join("roll-0001-key").join("generated-1.png");
        let beside = generated.with_file_name("generated-1.matched.json");
        assert!(guard_readonly_in(&beside, &generated, &store, delivery).is_ok(), "beside a develop-dir photo");
        let _ = std::fs::remove_dir_all(&store);
    }

    /// A delivery folder configured as another RELATIVE name is the one the
    /// refusals name: their hints used to promise `./out` whatever the setting.
    #[test]
    fn the_refusal_hints_name_the_configured_delivery_folder() {
        let store = std::env::temp_dir().join(format!("_guard_d_store_{}", std::process::id()));
        let delivery = Path::new("_guard_exports");
        // The relative delivery folder resolved inside the photo's folder.
        let photo = std::env::current_dir().unwrap().join("_guard_d_photo.png");
        let err = guard_readonly_in(&delivery.join("p.developed.tif"), &photo, &store, delivery)
            .expect_err("the delivery folder inside the photo's folder is the library");
        let refused = err.downcast_ref::<SourceFolderRefused>().expect("the typed refusal");
        assert_eq!(refused.relative_inside.as_deref(), Some(delivery));
        let hint = err.to_string();
        assert!(hint.contains("so ./_guard_exports is a folder inside the photos"), "{hint}");
        assert!(!hint.contains("./out"), "{hint}");
        // Any other write into the photo's folder points at the configured folder.
        let folder = std::env::temp_dir().join(format!("_guard_d_lib_{}", std::process::id()));
        let photo = folder.join("roll-0001").join("roll-0001.png");
        let err = guard_readonly_in(&folder.join("roll-0001").join("x.tif"), &photo, &store, delivery)
            .expect_err("beside the photo");
        assert!(err.to_string().ends_with("Write outputs to ./_guard_exports (the delivery folder) instead."), "{err}");
        // Replacing a photo elsewhere: the hint must not promise ./out either.
        let victim = folder.join("roll-0002").join("roll-0002.png");
        std::fs::create_dir_all(victim.parent().unwrap()).unwrap();
        std::fs::write(&victim, b"png").unwrap();
        let err = guard_readonly_in(&victim, &photo, &store, delivery).expect_err("an existing photo");
        let hint = err.to_string();
        assert!(hint.contains("./_guard_exports"), "{hint}");
        assert!(!hint.contains("./out"), "{hint}");
        let _ = std::fs::remove_dir_all(&folder);
    }
}

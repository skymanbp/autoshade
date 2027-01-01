//! GUI data model: view-state types, messages, prefs, constants.

use super::*;

/// How the preview area is laid out. `AfterOnly` gives the edit the whole
/// canvas (hold **B** to flash the source in place — the Lightroom gesture);
/// `SideBySide` keeps the permanent comparison.
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum ViewMode {
    SideBySide,
    AfterOnly,
}

/// A transient corner notification. Errors linger twice as long as successes —
/// a one-line status bar alone is too easy to miss for a failed export.
pub(crate) struct Toast {
    pub(crate) text: String,
    pub(crate) kind: ToastKind,
    pub(crate) born: Instant,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ToastKind {
    Success,
    Error,
}

impl Toast {
    /// Display time scales with READING time (阶段5 手感): a per-kind base
    /// plus 35 ms per char beyond the first 40, capped — a two-line path
    /// list used to vanish before anyone finished it, while "Saved" never
    /// needed its full window. Chars, not bytes: a hanzi is one read unit.
    pub(crate) fn ttl(&self) -> Duration {
        let extra = self.text.chars().count().saturating_sub(40) as u64 * 35;
        let (base, cap) = match self.kind {
            ToastKind::Success => (4_000, 10_000),
            ToastKind::Error => (8_000, 14_000),
        };
        Duration::from_millis((base + extra).min(cap))
    }
}

/// The prefs worth remembering across launches (stored via eframe persistence
/// next to the window geometry). Everything here must stay cheap to re-apply.
/// `serde(default)` so prefs saved by an older build (missing newer keys) still
/// load instead of silently resetting everything.
/// The delivery format+depth the Export panel dials in (round-12 阶段4:
/// the old `save_jpeg` bool could not say PNG, nor 8-bit TIFF). Stored in
/// Prefs as a small integer (`pref_code`); `save_jpeg` is still written
/// alongside for downgrade compatibility and consulted on load only when
/// the new code is absent (a pre-阶段4 prefs file).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ExportFormat {
    Tiff16,
    Tiff8,
    Png16,
    Png8,
    Jpeg,
}

impl ExportFormat {
    pub(crate) const ALL: [ExportFormat; 5] = [
        ExportFormat::Tiff16,
        ExportFormat::Tiff8,
        ExportFormat::Png16,
        ExportFormat::Png8,
        ExportFormat::Jpeg,
    ];

    /// English label — the i18n skeleton key (zh via `tr`; the audit
    /// extracts this fn's literals).
    pub(crate) fn label(self) -> &'static str {
        match self {
            ExportFormat::Tiff16 => "16-bit TIFF",
            ExportFormat::Tiff8 => "8-bit TIFF",
            ExportFormat::Png16 => "16-bit PNG",
            ExportFormat::Png8 => "8-bit PNG",
            ExportFormat::Jpeg => "JPEG",
        }
    }

    pub(crate) fn ext(self) -> &'static str {
        match self {
            ExportFormat::Tiff16 | ExportFormat::Tiff8 => "tif",
            ExportFormat::Png16 | ExportFormat::Png8 => "png",
            ExportFormat::Jpeg => "jpg",
        }
    }

    pub(crate) fn eight_bit(self) -> bool {
        matches!(self, ExportFormat::Tiff8 | ExportFormat::Png8 | ExportFormat::Jpeg)
    }

    pub(crate) fn pref_code(self) -> u8 {
        match self {
            ExportFormat::Tiff16 => 0,
            ExportFormat::Tiff8 => 1,
            ExportFormat::Png16 => 2,
            ExportFormat::Png8 => 3,
            ExportFormat::Jpeg => 4,
        }
    }

    /// Prefs migration: an unknown/absent code (0 is also serde's default)
    /// defers to the legacy `save_jpeg` bool, so a pre-阶段4 prefs file
    /// keeps the format the user had chosen.
    pub(crate) fn from_pref(code: u8, legacy_jpeg: bool) -> Self {
        match code {
            1 => ExportFormat::Tiff8,
            2 => ExportFormat::Png16,
            3 => ExportFormat::Png8,
            4 => ExportFormat::Jpeg,
            _ if legacy_jpeg => ExportFormat::Jpeg,
            _ => ExportFormat::Tiff16,
        }
    }
}

/// WHERE an export lands — the delivery target, promoted to a first-class
/// setting (R22-7). Before this it was not a setting at all: "Export" hardcoded
/// a cwd-relative `./out` and "Download…" always opened a save dialog, and the
/// TARGET was the only difference between those two toolbar buttons. One
/// setting + one split button replaces the pair.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum ExportDest {
    /// The DELIVERY ROOT — what the CLI, the web surface and the batch
    /// renderer all use, and still the default. `./out` beside the working
    /// directory until Settings moves it (R24-5 M8,
    /// [`autoshade::config::delivery_root`]); the label therefore names the
    /// ROLE, and the resolved absolute path is echoed beside it.
    #[default]
    OutFolder,
    /// Wherever the last export landed (`last_export_dir`). With nothing
    /// remembered yet this ASKS once and the answer seeds the memory.
    LastUsed,
    /// Ask every time (the old Download… behaviour, now a setting).
    Ask,
}

impl ExportDest {
    pub(crate) const ALL: [ExportDest; 3] =
        [ExportDest::OutFolder, ExportDest::LastUsed, ExportDest::Ask];

    /// English label — the i18n skeleton key (zh via `tr`; the audit extracts
    /// this fn's literals).
    pub(crate) fn label(self) -> &'static str {
        match self {
            ExportDest::OutFolder => "Delivery folder",
            ExportDest::LastUsed => "Last used folder",
            ExportDest::Ask => "Ask every time",
        }
    }

    pub(crate) fn pref_code(self) -> u8 {
        match self {
            ExportDest::OutFolder => 0,
            ExportDest::LastUsed => 1,
            ExportDest::Ask => 2,
        }
    }

    /// Prefs migration: 0 is also serde's default, so a prefs file written
    /// before R22-7 restores the historical `./out` behaviour, and an unknown
    /// code from a NEWER build degrades to it too rather than to "ask".
    pub(crate) fn from_pref(code: u8) -> Self {
        match code {
            1 => ExportDest::LastUsed,
            2 => ExportDest::Ask,
            _ => ExportDest::OutFolder,
        }
    }
}

/// What the Export button does THIS click, decided before anything is written
/// (R22-7). A separate type rather than an `Option<PathBuf>` so the asking
/// arm is a state a headless test can assert on — the dialog itself cannot be
/// opened from a test, but the decision that leads to it can.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum ExportRoute {
    /// The destination setting resolved to this concrete file.
    Render(PathBuf),
    /// The setting has to ask (Ask, or LastUsed with nothing remembered).
    Ask,
}

/// Persisted preference laws. Add a row and a restore arm for each new era.
///
/// | Era | Migration |
/// | --- | --- |
/// | 1 | The two denoise dials changed law in v1.4.0 (SCUNet split, default 0.5 → RAW-domain blend, default 1.0); a file written by v1.3.4–v1.5.0 carries its old numbers; step 0→1 resets both to the then-default 1.0. |
/// | 2 | Honest sigma and post-demosaic luminance return replace the old operating point; step 1→2 resets the RAW dials to the luminance-grain default and copies the old shared choices into separate baked-source slots. |
pub(crate) const PREFS_ERA: u32 = 2;

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct Prefs {
    /// Missing on disk means era 0, even though a fresh default is current.
    #[serde(default)]
    pub(crate) prefs_era: u32,
    pub(crate) gallery_dir: Option<PathBuf>,
    /// Library OR direction for AI Analyze (2026-10-14). An older prefs file
    /// decodes to the default, `Library` — what an analysis without a typed
    /// direction already was.
    pub(crate) guide: autoshade::pipeline::Guide,
    pub(crate) style_strength: f32,
    /// R23-3: how COMMITTED the AI's grade should be, 0..1 — the second taste
    /// axis. `#[serde(default)]` on the struct would decode an older prefs file
    /// as 0.0, i.e. the MOST timid setting on a dial that exists because the AI
    /// was too timid, so [`Prefs::default`] supplies 0.65 and serde's
    /// struct-level default routes every missing key through it.
    pub(crate) grade_strength: f32,
    /// The reverse-fit's stepped strength ([`autoshade::fit::FitLevel::step`],
    /// 1..=5) — the ONE setting the fold's control writes. 0 (serde's default,
    /// and [`Prefs::default`]'s, so a file written before this key existed
    /// decodes to it) means "derive the step once from the separate switches
    /// below" ([`Prefs::fit_level`]); an unknown code from a newer build does
    /// the same.
    pub(crate) fit_level: u8,
    pub(crate) fit_gpu: bool,
    /// The reverse-fit may switch installed plug-ins on by itself
    /// (`FitRun::offered`). Off in a file written before this key existed.
    pub(crate) fit_plug_ins: bool,
    /// The reverse-fit's own Strength (user decision 2026-09-12). Since the
    /// stepped control this and `zoned_fit` / `zoned_four_regions` /
    /// `fit_ai_judge` / `fit_deep` are WRITTEN from `fit_level`'s row, so an
    /// older build reading a newer file still fits sensibly, and READ only to
    /// derive the step of a file that has none. Routed through
    /// [`Prefs::default`] like `grade_strength`: a prefs file written before
    /// this key existed decodes to the lib's 0.65 — the byte-identical
    /// budget — and never to serde's 0.0.
    pub(crate) fit_strength: f32,
    /// R23-2: the opt-in style REFERENCE photo. `#[serde(default)]` on the
    /// struct means an older prefs file decodes it as `false` — the same
    /// answer as [`Prefs::default`], so an upgrade never silently starts
    /// spending an extra image per analysis.
    pub(crate) send_style_ref_image: bool,
    /// R23-4: deep thinking. `#[serde(default)]` on the struct decodes an older
    /// prefs file as `false` — the same answer [`Prefs::default`] gives, so an
    /// upgrade never silently starts paying for a deeper (and longer) analyze.
    pub(crate) deep_think: bool,
    /// Use SigLIP look embeddings when building and querying the style index.
    #[serde(default)]
    pub(crate) style_embed: bool,
    /// Step 14 / S2: also write a short LOCAL prose description of each
    /// record's grade with Qwen3-VL. `#[serde(default)]` on the struct decodes
    /// an older prefs file as `false` — the same answer [`Prefs::default`]
    /// gives, so an upgrade never silently starts a 4.3 GB download.
    #[serde(default)]
    pub(crate) style_describe: bool,
    /// The folder the reference library was last built from (R23-2), so a
    /// rebuild starts where the last build did.
    pub(crate) style_src_dir: Option<PathBuf>,
    /// The RAW folder for the sidecar settings check (2026-10-14).
    pub(crate) style_raw_dir: Option<PathBuf>,
    /// Direction adherence axis, persisted independently of style strength.
    #[serde(default = "default_adherence")]
    pub(crate) direction_adherence: f32,
    pub(crate) save_jpeg: bool,
    /// [`ExportFormat::pref_code`]; 0 defers to `save_jpeg` (migration).
    pub(crate) exp_format: u8,
    /// [`ExportDest::pref_code`]; 0 (serde's default too) = `./out`.
    pub(crate) exp_dest: u8,
    /// The folder the last export landed in — the target of
    /// [`ExportDest::LastUsed`], and where the ask-dialog reopens.
    pub(crate) last_export_dir: Option<PathBuf>,
    pub(crate) save_denoise: bool,
    /// The Export fold's own denoise strength and the Detail fold's own
    /// (2026-09-13) — two keys for two dials. Routed through
    /// [`Prefs::default`] like `fit_strength`: a prefs file written before
    /// these keys existed decodes to `denoise::DEFAULT_STRENGTH_RAW`, never to
    /// serde's 0.0 (which is the identity — every denoise would silently do
    /// nothing after an upgrade).
    pub(crate) save_denoise_strength: f32,
    pub(crate) denoise_strength: f32,
    /// SCUNet choices are independent of RAW dial-law migrations.
    pub(crate) baked_denoise_strength: f32,
    pub(crate) baked_save_denoise_strength: f32,
    pub(crate) zoned_fit: bool,
    /// Opt-in expansion from the historical two-region sky/land pass.
    pub(crate) zoned_four_regions: bool,
    pub(crate) fit_ai_judge: bool,
    /// R23-6: the DEEP reverse-fit (judge before the persist, bounded guided
    /// rounds). `#[serde(default)]` on the struct decodes an older prefs file
    /// as `false` — the same answer [`Prefs::default`] gives, so an upgrade
    /// never silently starts spending vision calls on every reverse-fit.
    pub(crate) fit_deep: bool,
    /// Step-6: the generation-side fidelity retry — when a reimagine's
    /// structural divergence D reaches the reverse-fit threshold, buy ONE
    /// more generation and keep the closer result. `#[serde(default)]` on
    /// the struct decodes an older prefs file as `false` — the same answer
    /// [`Prefs::default`] gives, so an upgrade never silently starts buying
    /// a second image per reimagine.
    pub(crate) reimagine_retry: bool,
    /// v1.17.0: ask whether to reverse-fit after a whole-frame「AI generate」
    /// lands. Routed through [`Prefs::default`] like `fit_strength`: a prefs
    /// file written before this key existed decodes to `true`, the question
    /// every user is shown first, never to serde's `false`.
    pub(crate) ask_fit_after_generate: bool,
    /// The adjust fold's own quality; old prefs default to high (0).
    pub(crate) adjust_quality: usize,
    pub(crate) view_mode: ViewMode,
    pub(crate) exp_long_edge: u32,
    pub(crate) exp_sharpen: f32,
    pub(crate) exp_quality: f32,
    pub(crate) exp_space: u8,
    pub(crate) preview_edge: u32,
    pub(crate) show_clipping: bool,
    pub(crate) lang: Lang,
    pub(crate) theme: ThemePref,
    pub(crate) accent: AccentPref,
    /// The mode chosen last (`mode.rs`): it only highlights that card on the
    /// mode page, which opens on every launch (user ruling 2026-10-23). An
    /// older prefs file decodes to `Landscape` through the struct's
    /// `#[serde(default)]`, the workspace every user had before.
    pub(crate) mode: Mode,
    /// The update check's switch, last automatic check, skipped and last
    /// found version (`update_check.rs`); an older file loads its defaults.
    pub(crate) update_check: crate::update_check::UpdatePrefs,
    /// The Workshop's custom-modules switch (`workshop_modules.rs`), off by
    /// default; an older file loads it off.
    pub(crate) workshop_modules: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        // Mirror AutoShadeApp's own defaults (see its Default impl) so a pref
        // key missing from an older save degrades to exactly the app default.
        Self {
            prefs_era: PREFS_ERA,
            gallery_dir: None,
            guide: autoshade::pipeline::Guide::default(),
            style_strength: STYLE_STRENGTH_DEFAULT,
            grade_strength: GRADE_STRENGTH_DEFAULT,
            // "Derive from the switches below", which are the default step's
            // own values — so a missing key and a fresh install agree.
            fit_level: 0,
            fit_gpu: false,
            fit_plug_ins: false,
            fit_strength: autoshade::recipe::GradeStrength::DEFAULT,
            // OFF, like every other paid opt-in here (see `fit_ai_judge`).
            send_style_ref_image: false,
            deep_think: false,
            style_embed: false,
            style_describe: false,
            style_src_dir: None,
            style_raw_dir: None,
            direction_adherence: autoshade::recipe::DirectionAdherence::DEFAULT,
            save_jpeg: false,
            exp_format: 0,
            exp_dest: 0, // ./out — the CLI/batch shape, unchanged for old prefs
            last_export_dir: None,
            save_denoise: false,
            save_denoise_strength: autoshade::denoise::DEFAULT_STRENGTH_RAW,
            denoise_strength: autoshade::denoise::DEFAULT_STRENGTH_RAW,
            baked_denoise_strength: autoshade::denoise::DEFAULT_STRENGTH,
            baked_save_denoise_strength: autoshade::denoise::DEFAULT_STRENGTH,
            // Zoned sky reverse-fit ON by default: it degrades gracefully to
            // the plain global fit when segmentation is unavailable.
            zoned_fit: true,
            zoned_four_regions: false,
            // AI review of the fit OFF by default: it is a PAID vision call
            // per fit — spending is the user's opt-in, never a default.
            fit_ai_judge: false,
            // The deep reverse-fit is the same rule and a bigger bill (up to
            // three vision calls per fit), so the same answer.
            fit_deep: false,
            // A second billed generation per diverged reimagine — same rule.
            reimagine_retry: false,
            // Free to answer, and 「Don't ask again」 is one click inside it.
            ask_fit_after_generate: true,
            adjust_quality: 0,
            view_mode: ViewMode::SideBySide,
            exp_long_edge: 0,
            exp_sharpen: 0.0,
            exp_quality: 95.0,
            exp_space: 0,
            preview_edge: PREVIEW_EDGE,
            show_clipping: false,
            lang: Lang::En, // English is the default / skeleton language
            theme: ThemePref::Dark, // the historical look
            accent: AccentPref::Gold,
            mode: Mode::Landscape,
            update_check: crate::update_check::UpdatePrefs::default(),
            workshop_modules: false,
        }
    }
}

impl Prefs {
    /// The reverse-fit step this file stands for: its own `fit_level` when
    /// that names a step, else the step derived from the separate switches a
    /// file written before the stepped control carries
    /// ([`autoshade::fit::FitLevel::from_switches`]).
    pub(crate) fn fit_level(&self) -> autoshade::fit::FitLevel {
        autoshade::fit::FitLevel::from_step(self.fit_level).unwrap_or_else(|| {
            autoshade::fit::FitLevel::from_switches(
                self.fit_strength,
                self.zoned_fit,
                self.zoned_four_regions,
                self.fit_ai_judge,
            )
        })
    }
}

/// Where the personal-style strength starts, what its slider's double-click /
/// right-click reset lands on, and the baseline the AI section's ● compares
/// against ([`AutoShadeApp::ai_section_active`]). ONE definition on purpose
/// (R22 #16): the number was a bare `0.30` in BOTH `Default` impls, so
/// "the user moved it" was a statement no predicate could make without adding a
/// third copy to drift from the other two.
pub(crate) const STYLE_STRENGTH_DEFAULT: f32 = 0.30;

fn default_adherence() -> f32 { autoshade::recipe::DirectionAdherence::DEFAULT }

/// Where the GRADE strength starts, and what its slider's double-click /
/// right-click reset lands on (R23-3; user decision 2026-08-17 ⑦ = 0.65).
///
/// An ALIAS of the library's own constant, never a second literal: the lib uses
/// it for the CLI's omitted `--strength`, the web body's absent field and
/// `GradeStrength::default()`, so a GUI copy would let the desktop app develop a
/// photo differently from `autoshade analyze` on the same untouched settings.
/// `GradeStrength::CALIBRATED` (0.50) is the other named point on this dial —
/// the calibrated guardrail NUMBERS, one drag away. Not the whole pre-R23
/// request: that release's restraint wording is the ≤ 0.40 band's prose (see
/// `GradeStrength::CALIBRATED`).
pub(crate) const GRADE_STRENGTH_DEFAULT: f32 = autoshade::recipe::GradeStrength::DEFAULT;

pub(crate) const PREVIEW_EDGE: u32 = 1280; // working preview size for fast live develop

pub(crate) const THUMB_EDGE: u32 = 160; // decoded gallery-thumbnail long edge

// The GALLERY's thumbnail geometry: decode budget (THUMB_EDGE) → drawn slot
// (THUMB_W × THUMB_H) → row height, one pipeline, which is why these four sit
// together rather than in theme.rs beside the cross-surface spacing/width
// SCALES. The variant strip's own thumb height is a different surface with its
// own arithmetic and lives at its one consumer (`STRIP_THUMB_H` in
// panels/develop.rs::variant_strip, which names this constant back).
pub(crate) const THUMB_W: f32 = 56.0; // displayed thumbnail size in the gallery

pub(crate) const THUMB_H: f32 = 40.0;

pub(crate) const GALLERY_ROW_H: f32 = 50.0; // fixed row height for ScrollArea::show_rows

pub(crate) const MAX_THUMB_INFLIGHT: usize = 6; // cap concurrent thumbnail decodes

// ONE band table (L16-7): the GUI indexes the recipe's HSL arrays with
// this order, so it must BE the recipe's order — a literal copy could be
// reordered on either side and silently mislabel every band.
pub(crate) use autoshade::recipe::HSL_BANDS;

// Representative swatch per HSL band (row markers in the mixer — approximate
// band-centre hues, display-only; the engine's band maths lives in render.rs).
pub(crate) const HSL_SWATCH: [egui::Color32; 8] = [
    egui::Color32::from_rgb(224, 72, 60),  // Red
    egui::Color32::from_rgb(224, 141, 60), // Orange
    egui::Color32::from_rgb(224, 211, 60), // Yellow
    egui::Color32::from_rgb(76, 191, 90),  // Green
    egui::Color32::from_rgb(60, 200, 200), // Aqua
    egui::Color32::from_rgb(76, 120, 224), // Blue
    egui::Color32::from_rgb(142, 90, 217), // Purple
    egui::Color32::from_rgb(208, 82, 184), // Magenta
];


/// The tool a painted area belongs to. Each tool keeps its own strokes
/// (user decision 2026-09-27, 「各区各一块」): the area painted for Heal is
/// not what Fill, the Stamp or Adjust read, and each fold carries its own
/// 「🖌 Paint area」 / 「Clear area」 pair. The canvas (`mask_paint`) holds the
/// selected owner's area; the others wait in `paint_store`. The Local-Masks
/// brush is a SESSION on the canvas, not an owner: its strokes bake into a
/// raster, and the owner's area is stashed for the session's duration
/// (`stash_owner_area` / `unstash_owner_area`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum BrushOwner {
    #[default]
    Fill,
    Heal,
    Stamp,
    Adjust,
}

impl BrushOwner {
    pub(crate) const COUNT: usize = 4;

    /// The store slot of this owner's area while it is off the canvas.
    pub(crate) fn slot(self) -> usize {
        match self {
            BrushOwner::Fill => 0,
            BrushOwner::Heal => 1,
            BrushOwner::Stamp => 2,
            BrushOwner::Adjust => 3,
        }
    }
}

/// One tool's painted area while it is off the canvas: the red display
/// canvas and the same presence memo `has_painted_mask` keeps for the live
/// one (None = one scan is due; a swap back restores it unscanned).
pub(crate) struct PaintArea {
    pub(crate) canvas: image::RgbaImage,
    pub(crate) painted: std::cell::Cell<Option<bool>>,
}

/// How a finished retouch enters the variant strip.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RetouchKind {
    /// A reimagine or adjust → a NEW「AI 生成」variant (its look lives in
    /// the pixels).
    NewGenerated,
    /// A generative fill → a LAYER on the card it was made on (2026-10-01,
    /// user decision; it was a new ✨ card from v1.3.5): the saved RGBA patch
    /// joins that card's `recipe.pixel_layers`, over its base develop, and the
    /// card's own pixels never change (`render::PixelLayer`). A card with one
    /// develop gets its manual layer here (v1.19.4), so what the photographer
    /// does next reaches the patch too.
    Layer,
    /// An AI denoise → a NEW「◈ Denoised negative」card (2026-09-15, user
    /// decision): the saved master is its `origin`, the recipe of the card it
    /// was made from is its recipe, and the card it was made from — the ▣
    /// negative included — keeps its own pixels. An in-place denoise used to
    /// redefine the ▣ card and left the original one Ctrl+Z away, per session.
    NewDenoised,
    /// A stack/merge → a NEW「▦ Stacked」card (v1.5.0 Track S), on exactly the
    /// ◈ card's terms: the merged master is its `origin`, this card's develop
    /// is its recipe, and the frame it was stacked FROM keeps its own pixels.
    /// The two land through one arm, because they are one idea — a new
    /// negative made from the old one, standing beside it.
    NewStacked,
    /// A heal/clone touch-up of the CURRENT rendition → bake into the
    /// active variant's base AND repoint its `origin` at the saved artifact, so
    /// export / reverse-fit / a further retouch all follow the retouched pixels
    /// (WYSIWYG) instead of the pre-retouch source.
    InPlace,
}

/// What one finished retouch DID (L12#4): facts, not prose — the landing
/// renders them in the landing-time language (`render_retouch_note`).
pub(crate) enum RetouchNote {
    /// Generative fill landed at this pixel master — as a NEW ✨ card since
    /// 2026-09-15 (the model is shown the card's picture; see `start_fill`).
    Filled(PathBuf),
    /// A fill with no painted area: the model chose where, and the layer
    /// covers this share of the frame (`generative::auto_fill_onto`).
    FoundFilled { out: PathBuf, coverage: f32 },
    /// An adjust of a generated card: region fills have no whole-frame D.
    Adjusted { out: PathBuf, region: bool, divergence: Option<f32> },
    /// Heal: spot count + artifact + the heal report's rationale split per
    /// the L12#2B suffix contract (AI prose prefix + typed notes). `skipped`
    /// is the engine's own count of planned spots it left untouched because
    /// no donor of that size fit inside the frame (`HealReport::skipped`) —
    /// rendered as its own line, so "healed N" never stands for "asked N".
    /// `in_face`: the heal was held to the face mask (the Portraits panel's
    /// 🤖 Remove blemishes), so `n` counts the spots healed on the face.
    Healed {
        n: usize,
        out: PathBuf,
        ai_prose: String,
        notes: Vec<autoshade::rationale::Note>,
        in_face: bool,
    },
    /// A stack landed as a new ▦ card at this pixel master. Facts, not prose:
    /// which merge ran, how many frames it took, how far the aligner had to
    /// move the worst of them, how much of the frame no source could cover,
    /// and the stops of highlight an HDR merge recovered.
    Stacked {
        out: PathBuf,
        kind: autoshade::stack::merge::StackKind,
        frames: usize,
        travel: f32,
        uncovered: f32,
        headroom_ev: f32,
    },
    /// AI denoise landed as a new ◈ card at this pixel master; `on_mosaic`
    /// says the source was a RAW, denoised on its sensor mosaic before
    /// demosaic (a baked source goes through SCUNet on developed pixels).
    Denoised { out: PathBuf, on_mosaic: bool },
    /// Clone stamp: spot count + artifact.
    Cloned { n: usize, out: PathBuf },
    /// Whole-frame reimagine → a new Generated variant. Carries the
    /// generation-side fidelity reading: the kept result's structural
    /// divergence D, and the discarded attempt's D when the opt-in retry
    /// bought a second generation.
    Reimagined { out: PathBuf, divergence: f32, discarded: Option<f32> },
}

/// The question a whole-frame「AI generate」landing asks (v1.17.0): reverse-fit
/// the new ✨ card, and from which negative (`fit_prompt_layer`).
pub(crate) struct FitPrompt {
    /// The ✨ card the answer is about, by id — the strip switched to it, and
    /// a newer generation landing while the question is up takes it over.
    pub(crate) target: String,
    /// That generation's structural divergence D, for the fidelity line.
    pub(crate) divergence: f32,
    /// The source picked in the prompt's「From:」menu (`None` = Automatic);
    /// it starts on the ▣ original.
    pub(crate) from: Option<String>,
    /// The「Don't ask again」box, written to the pref when the prompt closes.
    pub(crate) dont_ask: bool,
}

/// The question an .xmp that came with the opened photo raises (2026-11-18):
/// read its adjustments in, or not (`xmp_prompt_layer`). An .xmp is an
/// external source — opening never adopts one — so the user decides, once per
/// version of the file (`autoshade::store::answer_external_xmp`).
pub(crate) struct XmpPrompt {
    /// The photo the question is about: an answer must land on that photo or
    /// nowhere, whatever was opened since.
    pub(crate) photo: PathBuf,
    /// The file beside the photo, or `None` for adjustments another program
    /// wrote INTO the RAW (the embedded packet).
    pub(crate) beside: Option<PathBuf>,
    /// The document's text, as the detector read it — what "Read them in"
    /// imports, so the answer is about the very bytes the question was about.
    pub(crate) text: String,
    /// Its content tag, recorded as answered either way.
    pub(crate) tag: String,
}

impl RetouchNote {
    /// The painted area this result consumed, cleared at the landing so the
    /// tool starts clean for its next use; a whole-frame result (reimagine,
    /// denoise, stack) painted nothing and clears nothing.
    pub(crate) fn consumed_area(&self) -> Option<BrushOwner> {
        match self {
            RetouchNote::Filled(_) => Some(BrushOwner::Fill),
            RetouchNote::Adjusted { .. } => Some(BrushOwner::Adjust),
            RetouchNote::Healed { .. } => Some(BrushOwner::Heal),
            RetouchNote::Cloned { .. } => Some(BrushOwner::Stamp),
            RetouchNote::FoundFilled { .. }
            | RetouchNote::Stacked { .. }
            | RetouchNote::Denoised { .. }
            | RetouchNote::Reimagined { .. } => None,
        }
    }
}

/// A finished retouch from the pixel paths (fill/adjust/heal/denoise/stack/
/// clone/reimagine): `(preview of the ./out result, typed note, the saved
/// full-resolution pixel master, kind)`. The saved path becomes the affected
/// variant's `origin` — its export / reverse-fit / next-retouch source.
pub(crate) type RetouchDone =
    anyhow::Result<(image::DynamicImage, RetouchNote, PathBuf, RetouchKind)>;

/// Style-prompt extraction facts (L12#4): whether the ./out copy landed.
pub(crate) enum StyleNote {
    SavedCopy,
    SaveFailed(String),
    NotSaved,
}

/// Export result facts (L12#4) — one message enum for both export shapes.
pub(crate) enum ExportOutcome {
    /// A single render: the deliverable + whether the pre-era base look was
    /// re-estimated on the way + the masks the resolve step could not draw
    /// (`pipeline::DevelopMasks::warning`, library English).
    Single { out: PathBuf, relooked: bool, warn: Option<String> },
    /// A batch: counts + per-photo errors (library English, shown verbatim
    /// as today) + the same-stem rename disclosures + relook count + the
    /// per-photo develop warnings the OPEN path would have surfaced (L16-2),
    /// plus the delivery ROOT this run actually used.
    ///
    /// That root is a FACT the worker carries (L12#4), not something the
    /// landing re-derives: the Destination combo stays reachable for the
    /// minutes a batch runs, and a landing that read the CURRENT setting
    /// would name a folder the files are not in.
    Batch {
        ok: usize,
        errs: Vec<String>,
        renamed: Vec<String>,
        relooked: usize,
        warns: Vec<String>,
        dest: PathBuf,
        /// How many of `errs` are `pipeline::SourceFolderRefused` — counted
        /// by type in the worker, since `errs` carries text only (the
        /// numbered runs never meet `OverwriteRefused`).
        refused: usize,
    },
}

/// How a single delivery treats a file already at its path
/// (`start_render_with`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutName {
    /// A name the app made itself (every mode's save to the destination
    /// folder): never replace a file there — claim the first free `-2`,
    /// `-3`, … beside it, so a second save after more edits keeps the first.
    Numbered,
    /// A file the user picked in the save window, which confirms a replace
    /// itself: theirs to replace, so it is not numbered.
    Chosen,
}

/// Batch recipe-paste facts (L12#4). `errs` non-empty = partial failure —
/// the landing must keep routing that through the error channel.
pub(crate) struct PasteOutcome {
    pub(crate) ok: usize,
    pub(crate) errs: Vec<String>,
    /// The photos whose recipe the paste wrote — the landing drops their
    /// navigation stash, which the written look replaced.
    pub(crate) written: Vec<PathBuf>,
}

/// CPU-built preview frame. Everything expensive is worker-side: engine
/// develop, geometry, the one RGB8 conversion, histogram, clipping pixels and
/// the 96px variant thumbnail. The UI thread only submits the prepared images
/// to egui textures. `base` + `recipe` are identity tags: if either differs
/// when the result arrives, the frame is stale and is discarded (latest wins).
pub(crate) struct PreviewDone {
    pub(crate) base: Arc<image::DynamicImage>,
    pub(crate) recipe: EditRecipe,
    /// Kept AFTER display too (as `last_rgb`) so toggling the clipping layer
    /// can rebuild its overlay without a full redevelop.
    pub(crate) rgb: image::RgbImage,
    /// The texture-ready conversion of `rgb`, built worker-side — the UI
    /// thread's only job is `tex.set` (the RGB→RGBA expansion of a 4-11 MP
    /// frame at 2560/4096 was a 5-15 ms stall per accepted frame).
    pub(crate) after: egui::ColorImage,
    pub(crate) histogram: Vec<[f32; 4]>,
    pub(crate) clipping: Option<egui::ColorImage>,
    pub(crate) thumb: egui::ColorImage,
    /// How long the worker spent building this frame. A photo whose full
    /// develop is slow is drawn in drafts while it is edited (`draft.rs`).
    pub(crate) took: Duration,
    /// The dispatch this frame answers (`draft.rs`): which card, and its place
    /// in the order of dispatch. The default on a frame built by hand.
    pub(crate) tag: FrameTag,
    /// `Some` on a DRAFT (`draft.rs`): the size the full frame has, which is
    /// where the canvas lays this smaller picture out. `None` on a full frame.
    pub(crate) stands_for: Option<egui::Vec2>,
}

/// Coverage-cache identity. Local effect sliders (Exposure/Temp/Saturation/
/// color_gains) are intentionally absent: they change pixels INSIDE a mask,
/// never its coverage. A Range Mask includes its PREFIX reference recipe
/// (earlier masks applied — the engine's stacking rule) because its weight
/// is judged on those developed pixels.
#[derive(Clone, PartialEq)]
pub(crate) struct OverlayKey {
    pub(crate) base: usize,
    pub(crate) target: usize,
    pub(crate) mask: MaskGeometry,
    // Coverage inputs the combined weight adds (v0.22): the component list
    // (each geometry + mode) and the eye toggle — without them an added /
    // re-moded / muted shape reused the stale wash.
    pub(crate) components: Vec<autoshade::recipe::MaskComponent>,
    pub(crate) enabled: bool,
    pub(crate) range: Option<RangeMask>,
    pub(crate) amount: f32,
    pub(crate) inverted: bool,
    pub(crate) reference_recipe: Option<EditRecipe>,
    pub(crate) straighten_deg: f32,
    pub(crate) lens_distortion: f32,
    // The coverage warp also depends on the PROFILE geometry toggles —
    // without them in the key, flipping profile Distortion/CA reused a wash
    // warped under the previous state (knot data only changes per photo,
    // which `base` already keys).
    pub(crate) profile_dist_on: bool,
    pub(crate) profile_ca_on: bool,
    // …and on the MANUAL CA pair (R25 B3), by VALUE. The two bools above say
    // whether the profile's CA is on, never how far anything is turned, and
    // the manual pair rides the same per-channel knots — so without this,
    // dragging Red/cyan re-warped the photo while the coverage wash kept the
    // warp it was built under.
    pub(crate) manual_ca: (f32, f32),
}

/// When the mask overlay steps aside (user 2026-12-19: with 「Show mask
/// overlay」 on, the red wash hid what a slider was doing). An edit that
/// changes the develop while the overlay's coverage stays the same — a slider
/// inside the mask, or any global setting — is about the EFFECT, so the wash
/// is not painted while it happens, while the pointer is still held, and for
/// [`OverlayRest::FOR`] after; then it comes back by itself. An edit that
/// moves WHERE the mask applies (its [`OverlayKey`] changes: a knob, a brush
/// stroke, the range, invert…) or a new hover / selection brings it back at
/// once — shaping a mask needs the red.
#[derive(Default)]
pub(crate) struct OverlayRest {
    /// The develop and the coverage key as the last frame left them.
    recipe: Option<EditRecipe>,
    key: Option<OverlayKey>,
    /// The last effect edit (or the last frame the pointer was still held
    /// after one); `None` = the overlay shows.
    since: Option<std::time::Instant>,
}

impl OverlayRest {
    /// How long the overlay stays away after the last effect edit.
    pub(crate) const FOR: Duration = Duration::from_millis(1000);

    /// One frame: this frame's develop, the coverage key the overlay would be
    /// built under (`None`: no mask to show), whether the pointer is held,
    /// and the time. Returns how much longer the overlay stays hidden, or
    /// `None` when it is painted.
    pub(crate) fn frame(
        &mut self,
        recipe: &EditRecipe,
        key: Option<OverlayKey>,
        held: bool,
        now: std::time::Instant,
    ) -> Option<Duration> {
        // No mask to show: nothing to hide, and no copy of the develop kept
        // (a slider drag would otherwise clone it on every frame).
        if key.is_none() {
            *self = Self::default();
            return None;
        }
        if self.recipe.as_ref() != Some(recipe) {
            let effect = self.recipe.is_some() && key == self.key;
            self.since = effect.then_some(now);
            self.recipe = Some(recipe.clone());
        } else if key != self.key {
            self.since = None;
        }
        self.key = key;
        let since = self.since?;
        if held {
            self.since = Some(now);
            return Some(Self::FOR);
        }
        let left = Self::FOR.saturating_sub(now.saturating_duration_since(since));
        if left.is_zero() {
            self.since = None;
            return None;
        }
        Some(left)
    }
}

/// Messages from worker threads back to the UI. The large payloads are boxed so
/// the channel message stays small (clippy::large_enum_variant).
pub(crate) enum Msg {
    /// Decoded base + the photo's fresh start and the base part it was
    /// developed under (see [`OpenedBase`]).
    Opened(Box<anyhow::Result<OpenedBase>>),
    /// The source base re-developed under another base part (v1.17.0): the
    /// canvas recipe's camera profile or Look changed under a source-based
    /// card, and a preview develop cannot add a profile to pixels that lack
    /// it. Lands only while the photo and the wanted part still match.
    BaseRedeveloped {
        path: PathBuf,
        part: Box<autoshade::render::BasePart>,
        img: Box<anyhow::Result<Arc<image::DynamicImage>>>,
    },
    // (MasterLoaded carries the SPAWN-time edge and file stamp: the landing
    // used to stat and read preferences at completion time, filing the
    // pixels under an identity they never had — L12-2/L12-6.)
    /// A synchronous GUI develop used to block egui's update loop. Preview work
    /// now returns here from a single latest-wins worker.
    Developed(Box<anyhow::Result<PreviewDone>>),
    /// A draft frame (`draft.rs`): the canvas's picture while a slow photo is
    /// being edited, developed from a reduced copy of its base.
    DraftDeveloped(Box<anyhow::Result<DraftDone>>),
    /// Carries the gen_epoch it was started under: Analyze is cancellable
    /// (abandon-only — the advisor has no cancel checkpoints, so ✕ unblocks
    /// the UI now and the network call dies at its stall/progress deadline),
    /// and a cancelled call's late result must be discarded, not installed
    /// and PERSISTED over whatever the user has since done. The third tuple
    /// element is the deterministic-rationale notes (L12#2B) the landing
    /// installs for draw-time localization.
    Analyzed(
        u64,
        Box<
            anyhow::Result<(
                EditRecipe,
                autoshade::advisor::Verdict,
                Vec<autoshade::rationale::Note>,
            )>,
        >,
    ),
    Exported(anyhow::Result<ExportOutcome>),
    /// A folder scan finished: (folder, sorted source paths).
    Folder(Box<anyhow::Result<(PathBuf, Vec<PathBuf>, usize)>>),
    /// A gallery thumbnail decoded. `generation` tags the folder generation so a
    /// folder switch can't insert a stale thumbnail under a reused index.
    Thumb { generation: u64, idx: usize, img: Box<anyhow::Result<image::DynamicImage>> },
    /// A cold-restored variant's retouched MASTER decoded off-thread. The
    /// (photo, origin) pair is the install identity — index-free, so a card
    /// deleted or reordered while the decode ran discards the late pixels
    /// instead of installing them into whatever now sits at the old index.
    MasterLoaded {
        photo: PathBuf,
        origin: PathBuf,
        /// SPAWN-time identity (L12-2/L12-6): the landing files the pixels
        /// under the edge + stamp the decode actually ran with, never under
        /// completion-time preferences or a completion-time stat.
        edge: u32,
        stamp: FileStamp,
        img: Box<anyhow::Result<image::DynamicImage>>,
    },
    /// A generative-fill / heal / clone / reimagine result — see [`RetouchDone`].
    /// The `u64` is the cancel epoch the task was started under: Cancel bumps
    /// the app's epoch, so a cancelled worker's late result arrives with a
    /// stale epoch and is discarded instead of mutating the canvas.
    Retouched(u64, Box<RetouchDone>),
    /// The Workshop's planner answered (`panels/workshop_run.rs`): the turn
    /// it belongs to — a stopped turn's late answer is discarded by it — and
    /// the reply.
    Workshop(u64, Box<crate::panels::workshop_run::Planned>),
    /// A Workshop `measure` or `composite` finished (`panels/workshop_pair.rs`),
    /// under the cancel epoch it was started with, as `Retouched` is.
    WorkshopPair(u64, Box<crate::panels::workshop_pair::PairDone>),
    /// A liveness line from a running generative worker (partial-image
    /// heartbeats, negotiation notes) — mirrored into the status bar. Carries
    /// the worker's cancel epoch: an abandoned task's heartbeat must not
    /// overwrite the status of the task the user started after cancelling.
    Progress(u64, String),
    /// AI segmentation finished: (mask display name, grayscale raster path,
    /// backend label) — attached to the recipe as a `MaskGeometry::Bitmap`
    /// local mask. The third field is `segment::SegmentReport::backend`, the
    /// name the sidecar printed for the model that actually answered; it is
    /// shown and then dropped, never persisted, because it describes the RUN
    /// and the recipe is data. Empty when the sidecar did not say.
    Segmented(anyhow::Result<(String, PathBuf, String)>),
    /// The depth sidecar finished (2026-10-13): the claimed depth PNG for the
    /// AI lens blur, or why not.
    DepthEstimated(anyhow::Result<PathBuf>),
    /// The open card's Lightroom AI masks were re-derived on this computer
    /// (`persist.rs` `start_ai_mask_resolve`): the photo and card they were
    /// cut for, the recipe with the alphas found, and what the segmenter did.
    AiMasksResolved(Box<(PathBuf, String, EditRecipe, autoshade::pipeline::DevelopMasks, crate::persist::FaceOutcomes)>),
    /// Full-res mask refine finished — see [`MaskRefineOutcome`].
    MaskRefined(anyhow::Result<MaskRefineOutcome>),
    /// Batch render advanced: `done` of `total` photos finished (ok or err).
    BatchProgress { done: usize, total: usize },
    /// Reverse-fit finished — see [`FitOutcome`]: FACTS, not prose, so the
    /// landing renders the status in the language live at LANDING time
    /// (L12#4 — the old String was translated inside the spawn closure with
    /// the language captured at spawn, minutes stale by the time it landed).
    Fitted(Box<anyhow::Result<FitOutcome>>),
    /// Settings → "Import develops from an old ./out folder":
    /// (photo count, the folder) — rendered at landing (L12#4).
    LegacyImported(anyhow::Result<(usize, PathBuf)>),
    /// Style-prompt extraction finished: (the reusable prompt text, the
    /// typed fact of whether the .style.txt copy landed).
    Styled(Box<anyhow::Result<(String, StyleNote)>>),
    /// A `GET /models` fetch finished: the account's model ids (Settings
    /// pick-list). Tagged with the ROLE that asked, because the two roles can
    /// point at different endpoints with different catalogues — the analysis
    /// picker used to borrow the image endpoint's ids and offer nothing at all
    /// whenever the two base URLs differed. The `u64` is the catalogue
    /// generation captured at launch ([`ModelCatalogue::gen`]): a completion
    /// is installed only if nothing invalidated the catalogue while it flew.
    Models(ModelRole, u64, anyhow::Result<Vec<autoshade::openai_models::ModelInfo>>),
    /// A batch recipe paste finished — counts and per-photo details,
    /// rendered at landing (L12#4).
    Pasted(anyhow::Result<PasteOutcome>),
    /// A reference-library STATUS read finished (R23-2).
    StyleInfo(Box<autoshade::library::Summary>),
    /// The running reference-library build advanced: `done` of `total` photos
    /// in `stage`. Typed counts, worded at landing (L12#4) — same shape as
    /// [`Msg::BatchProgress`].
    StyleBuildProgress { stage: autoshade::library::BuildStage, done: usize, total: usize },
    /// A reference-library build finished — see [`StyleBuildOutcome`].
    StyleBuilt(Box<StyleBuildOutcome>),
    /// Normal mode's reference folder is being read into its own library
    /// (`panels/normal.rs`): `done` of `total` photos.
    OneClickBuildProgress { done: usize, total: usize },
    /// …and finished: how many photos the library holds, or why it failed.
    /// The landing hands over to the analysis (`on_one_click_built`).
    OneClickBuilt(Result<usize, String>),
    /// The Portraits panel's find step finished (`panels/portrait.rs`): the
    /// subject matte and the faces, as facts for the landing.
    PortraitFound(Box<crate::panels::portrait::PortraitFind>),
}

/// What building the reference library did — FACTS, not prose (L12#4): the
/// build runs for minutes, so its sentence is composed at LANDING in the
/// language live then, never with the language captured at spawn.
pub(crate) enum StyleBuildOutcome {
    /// Built and published: how many finished photos, from where, and how
    /// many carry look phrases (0 when the describe pass was off).
    Saved { total: usize, dir: PathBuf, phrased: usize },
    /// The build or the publish failed; the previous library is untouched.
    Failed { err: String },
}

/// What the full-resolution mask refine did — FACTS, not prose (L12#4, the
/// same rule [`FitOutcome`] follows): the worker runs for as long as a 61 MP
/// develop takes, so the sentence is composed at LANDING in the language live
/// then, never with the language captured at spawn.
pub(crate) enum MaskRefineOutcome {
    /// (the initiating mask index, the stored raster reference the job started
    /// from, the refined raster's path). Landing validates index AND reference
    /// together — the list may have changed mid-flight, and a bare path search
    /// could repoint the WRONG mask when two masks legitimately reference one
    /// raster (Codex R9-1).
    Refined(usize, String, PathBuf),
    /// A raster at the guide's resolution would not be loadable again NEXT TO
    /// this recipe's other active rasters (`render::mask_raster_write_fits_budget`
    /// — the aggregate budget the render's own loader charges, not this file
    /// alone). Refused with NOTHING written; the dimensions ride along because
    /// the refusal has to say which source it is talking about.
    OverBudget { w: u32, h: u32 },
}

/// One reverse-fit landing fact (L12#4): the worker records WHAT happened
/// on the persist path; `render_fit_note` (workers.rs) translates it when
/// the result lands. Owned args only — stringified errors, paths, counts.
pub(crate) enum FitNote {
    /// The finished fit includes a semantic sky/land correction, possibly bands.
    IncludesSkyZone,
    /// The fit contains at least one native range mask.
    IncludesRangeMasks,
    /// This many spatial tiles are present, as native geometry or refined rasters.
    IncludesSpatialTiles(usize),
    /// Complete guided-refinement outcomes across semantic/tile masks.
    MaskRefinement { kept: usize, abstained: usize },
    /// `commit_develop` failed — the fit stays on the canvas unsaved.
    NotPersistedCommit(String),
    /// The previous explicit save was snapshotted as v{n} first.
    BackedUpAs(u32),
    /// The backup gate refused — nothing was written.
    NotPersistedBackup(String),
    /// The develop store lock could not be taken.
    NotPersistedLock(String),
    /// R20 opt-in AI review: the vision judge scored how faithfully the
    /// fitted render matches the target look. Critique is model English
    /// (the rationale contract — args ride verbatim, like error text).
    /// The judgement's accept/revise decision is deliberately NOT carried:
    /// the prompt pins its thresholds to the score (accept = 85+), so the
    /// score already says it — a second word would just need translating.
    ///
    /// `hint` is the reviewer's ONE actionable instruction. R20 dropped it
    /// on the floor — the ROADMAP entry gave a reason for dropping
    /// `decision` and none at all for this — so the user paid for a vision
    /// call and was shown two thirds of what it said. It is displayed, never
    /// executed, on the default path; the deep path (R23-6 D) additionally
    /// uses it to pick an ACTION, never to write a value.
    AiReview { score: f32, critique: String, hint: Option<String> },
    /// The AI review call failed — the fit itself already landed; this is
    /// the informational layer degrading, never the fit erroring.
    AiReviewFailed(String),
    /// R33 §I: which solver ran. The mode decides whether white balance,
    /// channel curves and the paired estimators exist at all, and until now
    /// the status line said nothing about it — two fits of the same pair from
    /// two entry points landed in different modes and read identical.
    SolverMode { atmosphere: bool },
    /// R33 §I: the two structural readings and the pairing scale they bought.
    /// Strings, not floats: they are already formatted (and may read
    /// "unmeasured"), and a landing-time format would be a second rounding.
    SolverPairing { pixel: bool, fine: String, coarse: String },
    /// R23-6 A-3: the terminal do-no-harm fired and the whole recipe was
    /// reset to the calibration base. A rationale line was never enough for
    /// this one — it is the "the reverse-fit did nothing" outcome, and it
    /// belongs in the status line in those words.
    FitReset,
    /// R23-6 B-7: the chosen reference does not look like this frame.
    ReferenceNotSameFrame,
    /// R23-6 D: the deep path ran and this is what it did. `action` names the
    /// move the review's hint selected; [`DeepFitOutcome`] says what became of
    /// it.
    DeepFit { action: &'static str, outcome: DeepFitOutcome },
}

/// What the deep reverse-fit's ONE guided retry came to.
///
/// Four states, not the `{rounds, adopted}` pair this used to be (R23 review
/// LOW-4). `rounds == 0` had THREE producers — the hint named no move the app
/// has, the zoned re-solve failed, or the saturation step clamped to the value
/// the recipe already carried — and all three rendered as "the review found
/// nothing this app can act on", which is only true of the first. The other two
/// are the app failing to carry out a move it DID select, and telling the user
/// the reviewer had no opinion hides that.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum DeepFitOutcome {
    /// The hint named no move this app can make (`FitAction::None`).
    NothingActionable,
    /// A move WAS selected and could not be carried out: the zoned re-solve
    /// errored (no raster home, segmentation unavailable), or the saturation
    /// step landed on the value the recipe already had after clamping. No
    /// second review was bought either way.
    ActionDidNotRun,
    /// The retry was bought and KEPT — it re-scored at least as high.
    Adopted,
    /// The retry was bought and discarded — it re-scored lower.
    Discarded,
}

/// What the reverse-fit's INFORMATIONAL review should do at the end of a run,
/// given whatever the deep path left behind.
///
/// Pure, and named, because what it protects is a SPEND ceiling the surface
/// states as a number: 「deep」's tooltip promises at most two paid vision calls
/// per fit. The deep path's outcome used to be an `Option<Judgement>`, in which
/// "the review ran and FAILED" and "the deep path never ran" were the same
/// `None` — so two failed attempts bought a third, and reported the same
/// failure twice (R23 review LOW-6).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum FitReviewPlan {
    /// The deep path holds the verdict that describes what ships — reuse it,
    /// rather than paying for the same answer.
    Reuse,
    /// The deep path already tried and failed, and disclosed it once.
    Skip,
    /// Nobody has judged this recipe yet — buy the one informational call.
    Call,
}

impl FitReviewPlan {
    pub(crate) fn of<T, E>(deep: &Option<Result<T, E>>) -> Self {
        match deep {
            Some(Ok(_)) => Self::Reuse,
            Some(Err(_)) => Self::Skip,
            None => Self::Call,
        }
    }
}

/// The reverse-fit result: recipe + errors + typed notes. `persisted` is
/// false when the backup gate refused the store write — the ● baseline
/// must NOT be advanced then. `rationale_notes` are the fit rationale's
/// typed copy (L12#2B), installed for draw-time localization. `recipe` is the
/// card's as it was persisted: the look as the base layer, an empty manual
/// layer over it (v1.19.4).
pub(crate) struct FitOutcome {
    pub(crate) recipe: EditRecipe,
    pub(crate) err_before: f32,
    pub(crate) err_after: f32,
    pub(crate) rationale_notes: Vec<autoshade::rationale::Note>,
    pub(crate) status: Vec<FitNote>,
    pub(crate) persisted: bool,
    /// The negative's in-place master the fit was solved on and the persist
    /// linked (`AutoShadeApp::negative_origin` at the click) — the ◭ card
    /// lands hanging off it, so what the fit measured, what the canvas shows
    /// and what `pixels.json` says are one file. `None` = the loaded photo.
    pub(crate) negative: Option<PathBuf>,
}

/// Default endpoint for the image-role OAuth preset: a local Codex bridge
/// (e.g. CLIProxyAPI) that replays a ChatGPT-subscription OAuth token as an
/// OpenAI-compatible API on loopback. Only a default — the field stays editable
/// so a custom host/port works too.
pub(crate) const CODEX_BRIDGE_URL: &str = "http://127.0.0.1:8317/v1";

/// The stock OpenAI endpoint. Used to recognise a stale default when flipping the
/// image role into OAuth mode, so we can swap in the bridge URL automatically.
pub(crate) const OPENAI_DEFAULT_URL: &str = "https://api.openai.com/v1";

/// Which role a `GET /models` probe was run for. The two roles have their own
/// endpoint, their own key, and therefore their own catalogue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ModelRole {
    /// Image generation and edits (`image_base_url`).
    Image,
    /// Every other AI call, in `api` mode (`analysis_base_url`).
    Analysis,
}

/// One endpoint's live pick-lists, as last fetched.
#[derive(Default)]
pub(crate) struct ModelCatalogue {
    /// Text/vision chat ids — the analysis role's pick-list.
    pub(crate) chat: Vec<String>,
    /// Image-generation ids. Only the image role has a use for these; the
    /// analysis catalogue leaves it empty.
    pub(crate) image_gen: Vec<String>,
    /// The reasoning tiers each id takes, for the ids whose listing SAID
    /// (`openai_models::ModelInfo::effort_options`): an empty list is a
    /// model that takes no tier. An id absent here is one the listing said
    /// nothing about, and its picker offers the fixed suggestions.
    pub(crate) efforts: std::collections::HashMap<String, Vec<String>>,
    /// Whether each id accepts an image part, for the ids whose listing said.
    pub(crate) vision: std::collections::HashMap<String, bool>,
    /// A `GET /models` worker is in flight for this role.
    pub(crate) fetching: bool,
    /// The endpoint these ids came FROM. Editing the Base/Bridge URL (or the
    /// provider auto-swap rewriting it) makes them ids of a different server —
    /// the pickers self-invalidate instead of offering stale ids.
    pub(crate) from_base: String,
    /// The listing these ids came from when a custom image template named its
    /// own (`SettingsForm::image_models_path`); `None` is the plain `/models`.
    /// Part of where they came from, like `from_base`; every id in such a
    /// listing is one the template's call takes.
    pub(crate) from_models_path: Option<String>,
    /// A listing has landed since the last [`clear`], even one that named
    /// nothing.
    ///
    /// [`clear`]: ModelCatalogue::clear
    pub(crate) landed: bool,
    /// Validity stamp for in-flight fetches: bumped by every [`clear`], and
    /// captured by `fetch_models` into [`Msg::Models`]. A completion whose
    /// stamp no longer matches was fetched for a world (key, endpoint) that a
    /// mid-flight edit invalidated — installing it would resurrect the OLD
    /// credential's ids under the new one's name. Same claim/installed shape
    /// as serve.rs's folder generations.
    ///
    /// [`clear`]: ModelCatalogue::clear
    pub(crate) generation: u64,
    /// Fingerprint of the credential the ids were fetched WITH (availability
    /// is credential-dependent, not just URL-dependent). Compared on a
    /// Settings reopen, where another surface (the web panel) may have
    /// replaced the saved key since this list was fetched. See
    /// `util::key_fingerprint` — an in-memory staleness stamp, never
    /// persisted, never displayed.
    pub(crate) from_key: u64,
    /// This role's once-per-session convenience probe has been DISPATCHED.
    /// Consumed at dispatch, not at Settings-open: a role that only becomes
    /// eligible later in the session (key added, provider flipped to `api`)
    /// still gets its one auto-fetch, while an already-probed role never
    /// re-probes a metered endpoint on every reopen.
    pub(crate) autofetched: bool,
}

impl ModelCatalogue {
    pub(crate) fn is_empty(&self) -> bool {
        self.chat.is_empty() && self.image_gen.is_empty()
    }

    /// Forget everything fetched. Used when the endpoint or the credential
    /// changes — both decide which ids exist. Bumps `gen`: whatever is still
    /// in flight was fetched for the world this clear just discarded.
    pub(crate) fn clear(&mut self) {
        self.chat.clear();
        self.image_gen.clear();
        self.efforts.clear();
        self.vision.clear();
        self.landed = false;
        self.generation += 1;
    }

    /// Whether what landed describes another listing than the one at
    /// `models_path` (`None`: `/models`) under `base`.
    pub(crate) fn is_stale(&self, base: &str, models_path: Option<&str>) -> bool {
        self.landed && !(same_base(base, &self.from_base) && self.from_models_path.as_deref() == models_path)
    }

    /// The tiers to offer for `id`: what its listing said, when it said
    /// (an empty list for a model that takes none), else `fallback`.
    pub(crate) fn tiers_for<'a>(&'a self, id: &str, fallback: &'a [&'a str]) -> Vec<&'a str> {
        match self.efforts.get(id.trim()) {
            Some(known) => known.iter().map(String::as_str).collect(),
            None => fallback.to_vec(),
        }
    }

    /// `Some(false)` when the listing said this id takes no image — the one
    /// answer worth a warning beside the analysis model's picker (every
    /// analysis call but the verifier sends pictures).
    pub(crate) fn vision_of(&self, id: &str) -> Option<bool> {
        self.vision.get(id.trim()).copied()
    }
}

/// Reasoning-effort tiers offered by the pickers. Suggestions, not a closed
/// set: both pickers sit beside a free-text field, `config::effort` only
/// BOUNDS the value, and an endpoint that rejects a tier is negotiated down
/// (`advisor::post_ai_json`, `claude::cli_rejected_effort`).
///
/// The Claude CLI's list is quoted from `claude --help` on this machine
/// (`--effort <level>  Effort level for the current session (low, medium,
/// high, xhigh, max)`, measured 2026-08-11). OpenAI-compatible endpoints
/// share the first three; anything else goes in the text field.
pub(crate) const EFFORT_TIERS_CLI: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
pub(crate) const EFFORT_TIERS_API: [&str; 3] = ["low", "medium", "high"];

/// The `claude` CLI's model ALIASES, from the same `--help` (`--model
/// <model>  … Provide an alias for the latest model (e.g. 'fable', 'opus', or
/// 'sonnet') …`). Used both as the OAuth picker's list and as the test for
/// "is this id a Claude alias" when the provider radio flips — a hardcoded
/// trio here used to rewrite a legitimate `fable` back to `opus`.
pub(crate) const CLAUDE_ALIASES: [&str; 4] = ["fable", "opus", "sonnet", "haiku"];

/// Editable buffers for the in-app Settings window. Key fields stay blank on
/// load and only overwrite the stored key when non-empty (the form never shows
/// an existing secret) — mirroring the web `/api/settings` contract.
#[derive(Default)]
pub(crate) struct SettingsForm {
    pub(crate) analysis_provider_api: bool, // false = OAuth (claude CLI), true = OpenAI-compatible API
    pub(crate) image_provider_oauth: bool,  // true = Codex bridge (ChatGPT sub), false = OpenAI-compatible API
    pub(crate) analysis_model: String,
    pub(crate) analysis_base_url: String,
    pub(crate) analysis_api_key: String,
    pub(crate) analysis_key_present: bool,
    pub(crate) analysis_effort: String,
    /// `auto` / `responses` / `chat` — the request shape of the analysis
    /// role's API calls (`config::Config::analysis_api_family`); the picker
    /// writes the spelling the settings file stores.
    pub(crate) analysis_api_family: String,
    pub(crate) image_base_url: String,
    pub(crate) image_gen_model: String,
    pub(crate) image_api_key: String,
    pub(crate) image_key_present: bool,
    /// Image-gen API: `false` = OpenAI's `/images/edits`, `true` = the
    /// template below (`config::Config::image_gen_endpoint`).
    pub(crate) image_gen_custom: bool,
    /// The custom template's text, kept while the radio is on OpenAI so a
    /// flip back does not lose it; saved only when `image_gen_custom`.
    pub(crate) image_gen_endpoint: String,
    /// The DELIVERY ROOT as the settings FILE spells it (R24-5 M8) — blank
    /// means "the default `./out`", which is also how a blank SAVES (an
    /// explicitly emptied field silences an `AUTOSHADE_OUT_DIR` in the
    /// environment, the same rule the two effort fields follow). The panel
    /// echoes the RESOLVED absolute path beside it, since that is the fact a
    /// relative root leaves unanswered.
    pub(crate) out_dir: String,
    /// The PYTHON INTERPRETER as the settings FILE spells it (M1-3) — blank
    /// means "the platform default" (`config::default_python_bin`), and a
    /// blank SAVES as blank for the same reason the delivery root does: only
    /// an explicitly stored empty value can undo a path saved earlier.
    ///
    /// The panel echoes the RESOLVED spelling beside it, because a BLANK field
    /// falls through to `AUTOSHADE_PYTHON` and then the platform default: the
    /// box may be empty while an interpreter is in use. (A path saved here
    /// wins over the environment.)
    pub(crate) python_bin: String,
    /// The MODELS FOLDER as the settings FILE spells it — blank means "not
    /// chosen here": `AUTOSHADE_WEIGHTS_DIR`, else the folder beside the
    /// sidecars (`config::default_weights_dir`). Saved blank for the same
    /// reason as the interpreter, and the panel echoes the RESOLVED folder.
    pub(crate) weights_dir: String,
    pub(crate) status: String,
    /// Live pick-lists, one per endpoint (see [`ModelCatalogue`]). Each
    /// carries its own once-per-session auto-fetch guard: one global boolean
    /// here was consumed by the first Settings open even when NO role was
    /// eligible yet, so a key saved later in the session never got its probe.
    pub(crate) image_models: ModelCatalogue,
    pub(crate) analysis_models: ModelCatalogue,
}

/// One deferred action on a variant CARD (R24-5), performed by the single
/// owner `AutoShadeApp::dispatch_variant_action`.
///
/// Every one of these mutates the app while the drawing closures still borrow
/// it, so the widget code returns a value and the caller acts after the
/// layout closes — the strip's original five local `Option`s in one type. A
/// single value also keeps the arms mutually exclusive by construction: one
/// frame cannot switch a card and delete it.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum VariantAction {
    /// Show card `i` on the canvas (lossless — each card keeps its own
    /// base + recipe).
    Switch(usize),
    /// Drop card `i`. Arm-then-confirm lives in `delete_variant` itself.
    Delete(usize),
    /// Copy card `i`'s develop onto the ▣ Original card.
    Apply(usize),
    /// Open the rename box for the card with this ID (never an index: an
    /// async push renumbers the strip under a stale index).
    Rename(String),
    /// Snapshot the LIVE canvas as the next numbered version.
    SaveVersion,
}

/// Pick radius (px) for on-image mask knobs — matches the crop handles' feel.
pub(crate) const HANDLE_HIT: f32 = 12.0;

/// What the next image drag defines (armed by the mask panel's buttons):
/// a brand-new mask, a redraw of one PART of mask `i` (`None` = its base
/// shape, `Some(c)` = its component `c`), or a new COMPONENT appended to mask
/// `i` with the given combine mode.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PlaceTarget {
    NewMask,
    Redraw(usize, Option<usize>),
    Component(usize, autoshade::recipe::MaskCombine),
}

/// Curve-editor channels: label + PLOT draw colour, indexed by `curve_channel`
/// (0 = master, then R/G/B — the recipe's tone/red/green/blue_curve fields).
/// The plot colours are theme-independent — the curve square stays dark on
/// both themes (see [`ThemeColors`]); the PICKER LABELS above the plot sit on
/// panel chrome and take their colours from `ThemeColors::curve_labels`.
// Tone-curve channel picker labels — skeleton keys, localized with `tr` at the
// render site (curve_editor). Colours are the on-curve accent, not localized.
pub(crate) const CURVE_CHANNELS: [(&str, egui::Color32); 4] = [
    ("Master", egui::Color32::from_gray(225)),
    ("Red", egui::Color32::from_rgb(235, 90, 90)),
    ("Green", egui::Color32::from_rgb(90, 205, 90)),
    ("Blue", egui::Color32::from_rgb(90, 130, 240)),
];

/// WHICH four curves the editor is pointed at. The recipe grew a second set in
/// R25 P6 — every mask carries its own master + RGB point curves
/// (`crs:MainCurve` / `RedCurve` / `GreenCurve` / `BlueCurve`) — and the
/// editor is one widget serving both, so the target is a parameter rather than
/// a second copy of 200 lines of plot and gesture code.
///
/// `curve_channel` (which of the four) stays a shared UI preference: it is the
/// picker's position, and Lightroom likewise has one channel picker. The
/// DRAG, by contrast, is scoped to the target it started on (`curve_drag`
/// carries this value), because two editors can be laid out in the same frame
/// and a drag begun on one must not move a point in the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CurveTarget {
    /// The recipe's own global curves (`EditRecipe::tone_curve` …).
    Global,
    /// One mask's curves, by index into `EditRecipe::masks`.
    Mask(usize),
}

/// The lens-geometry half of the view mapping: the in-camera profile (the
/// composed map needs its distortion knots) plus the manual amount. Cloned
/// out of `geom_ctx` per gesture — a few 16-float Vecs, noise next to any
/// develop tick.
#[derive(Clone, Default)]
pub(crate) struct LensArg {
    pub(crate) profile: autoshade::recipe::LensProfile,
    pub(crate) amount: f32,
}

/// Slider feel classes — Lightroom's stepping grammar. `Int`: whole-number
/// domains (the ±100 family, 0..150, hue °); `Fine`: sub-unit precision
/// (Straighten °); `Frac`: small fractional domains (EV, 0..1 amounts);
/// `LogK`: the log-scaled Temp (K) track.
#[derive(Copy, Clone)]
pub(crate) enum SliderFeel {
    Int,
    Fine,
    Frac,
    LogK,
}

/// One undo/redo step: the recipe plus the active variant's pixel identity.
/// A baked pixel retouch (heal / clone / denoise) swaps the variant's
/// base + origin outside the recipe — carrying them here makes Ctrl+Z walk
/// back through retouches too. History is per-variant (reset on switch), so a
/// step's pixels always belong to the variant it was recorded on; the base is
/// compared by `Arc::ptr_eq`, never by pixels.
#[derive(Clone, Default)]
pub(crate) struct UndoStep {
    pub(crate) recipe: EditRecipe,
    pub(crate) base: Option<Arc<image::DynamicImage>>,
    pub(crate) origin: Option<PathBuf>,
    /// The card's "Keep skin natural" switch on this step (Portraits): the
    /// switch-on that brings values back within the limits is a step, and
    /// redoing it has to turn the switch back on with them. A flip that
    /// changes no value records no step and amends the head instead
    /// (`commit_now`). None: no photo was open.
    pub(crate) keep_skin: Option<bool>,
}

impl UndoStep {
    /// The same develop on the same pixels: a step between two such states
    /// moved the focus from one layer to the other and nothing the canvas
    /// shows.
    pub(crate) fn shows_the_same(&self, other: &UndoStep) -> bool {
        self.same_pixels(other) && self.recipe.same_develop(&other.recipe)
    }

    /// Same pixel identity? (Arc pointer + origin path — cheap, exact.)
    pub(crate) fn same_pixels(&self, other: &UndoStep) -> bool {
        let base_eq = match (&self.base, &other.base) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        // Master identity, not string identity: this was the one comparison
        // the batch-80 sweep left on `==`, which made its own "EVERY" false.
        // Benign today — a step's base and origin are always replaced
        // together, so no same-Arc / two-spellings pair can reach here — and
        // `same_master` tries plain equality first, so the common path is
        // unchanged.
        base_eq && same_master_opt(self.origin.as_deref(), other.origin.as_deref())
    }
}

/// One photo the quit dialog would save. Was a positional 4-tuple with a
/// nested pair — six values threaded by position (round-12 结构 cluster).
pub(crate) struct PendingSave {
    pub(crate) photo: PathBuf,
    /// The canvas recipe Save-all writes, exactly like Ctrl+S.
    pub(crate) recipe: EditRecipe,
    /// The canvas's baked pixel identity when one exists:
    /// (master origin, is_generated) — persists the master link.
    pub(crate) pixels: Option<(PathBuf, bool)>,
    /// The photo's strip record (background variants + active kind/position)
    /// when the strip is non-trivial — Save-all persists the WHOLE strip.
    pub(crate) strip: Option<autoshade::store::VariantsRecord>,
    /// Nobody could read this photo's saved develop when it was opened
    /// (`open_unresolved`): kept as a version before Save-all replaces it.
    pub(crate) unread: bool,
}

/// The canvas snapshot navigation stashes for a photo with unsaved work:
/// the recipe PLUS the active variant's pixel identity. A baked in-place
/// retouch is unsaved work too — restoring the recipe alone silently dropped
/// the healed pixels when you navigated away and back. `base` is the
/// preview-res Arc (refcount bump, no copy); `origin` the full-res master.
pub(crate) struct StashEntry {
    pub(crate) recipe: EditRecipe,
    pub(crate) base: Option<Arc<image::DynamicImage>>,
    pub(crate) origin: Option<PathBuf>,
    /// The ACTIVE variant's kind — a plain `generated: bool`
    /// here collapsed `Fitted` onto `Original`, so a 「◭ 反推」 card came back
    /// from navigation renamed 「▣ 原片」 (the strip's only rename bug that
    /// needed no disk at all).
    pub(crate) kind: VariantKind,
    /// The ACTIVE variant's identity + user name (R24-2), carried for the
    /// same reason its `kind` is: a nav round-trip that re-minted the id
    /// would orphan every version snapshot taken from this card.
    pub(crate) id: String,
    pub(crate) name: Option<String>,
    /// The rest of the variant strip (everything but the active variant),
    /// so navigation restores the WHOLE session: a dirty BACKGROUND variant
    /// used to die silently on nav (H4) — the quit dialog discloses that
    /// loss honestly because quitting has nothing to restore into, but
    /// navigation does: this session's stash.
    pub(crate) others: Vec<StashedVariant>,
    /// Where the active variant sat in the strip (`others` = strip minus it).
    pub(crate) active_pos: usize,
    /// The open could not read this photo's saved develop (`open_unresolved`,
    /// which is about the photo on the canvas alone): the first save after it,
    /// from here or from Save-all, still keeps that develop as a version, also
    /// when the file has become readable since.
    pub(crate) unread: bool,
}

/// One background variant in a [`StashEntry`] — thumb-less (textures do not
/// survive a photo switch; they rebuild on the first develop after restore).
pub(crate) struct StashedVariant {
    pub(crate) kind: VariantKind,
    /// Identity + user name travel with the card (R24-2): the stash is one
    /// of the six hops a variant name has to survive, and a re-minted id on
    /// the way back would break every version attributed to this card.
    pub(crate) id: String,
    pub(crate) name: Option<String>,
    pub(crate) recipe: EditRecipe,
    pub(crate) base: Option<Arc<image::DynamicImage>>,
    pub(crate) origin: Option<PathBuf>,
}

/// One rendition in the variant strip — a Lightroom-style virtual copy /
/// Capture One variant, NOT a compositing layer (variants never blend; you
/// switch between them losslessly). A variant is fully defined by its base
/// pixels + its develop recipe.
pub(crate) struct Variant {
    pub(crate) kind: VariantKind,
    /// Stable, opaque identity for THIS card inside THIS photo (R24-2).
    /// Persisted in `variants.json`, so it survives a reopen — that is what
    /// lets a version snapshot say which variant it came from after the
    /// session that took it is gone. Never shown; never parsed. The empty
    /// string is the honest "no identity recorded" value (a legacy strip
    /// record, a test fixture): it matches nothing, rather than matching
    /// every other id-less card.
    pub(crate) id: String,
    /// The user's own name for this rendition. `None` ⇒ the strip shows the
    /// kind label alone. Deliberately NOT part of `EditRecipe`: recipe.json
    /// is the cross-surface develop contract, its bare `PartialEq` is the
    /// backup gate's "already preserved" witness, and `dirty_vs` compares it
    /// field-by-field — a name in there would make renaming a card look like
    /// an edit to every one of them.
    pub(crate) name: Option<String>,
    /// This variant's develop. The ACTIVE variant's recipe is mirrored in
    /// `AutoShadeApp::recipe` (the live working copy the sliders edit); it is
    /// saved back here when you switch away.
    pub(crate) recipe: EditRecipe,
    /// Base pixels this variant develops from. Arc makes variant switches and
    /// background preview dispatch O(1); pixels remain immutable.
    /// `None` ⇒ the shared source neutral (`AutoShadeApp::source_preview`).
    pub(crate) base: Option<Arc<image::DynamicImage>>,
    /// The pixel master behind a raster variant (the reimagine PNG) — the
    /// reverse-fit target and the full-res export source. `None` for
    /// source-based variants.
    pub(crate) origin: Option<PathBuf>,
    /// Small developed thumbnail for the strip (rebuilt for the active variant
    /// on every develop; built once for the others when created / left).
    pub(crate) thumb: Option<egui::TextureHandle>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum VariantKind {
    Original,  // 原片 — the loaded RAW / image, your develop
    Generated, // AI 生成 — a whole-frame gpt-image restyle (look in the pixels)
    Fitted,    // 反推 — the generated look solved back into an editable recipe
    Edited,    // 生图编辑 — the user's own develop over a Generated card's pixels
    Denoised,  // 去噪原片 — the negative AI-denoised into a new master (2026-09-15)
    Stacked,   // 堆栈 — several frames merged into a new master (v1.5.0 Track S)
}

impl VariantKind {
    /// Strip label (icon + English key; localised via `tr` at the render site).
    pub(crate) fn label(self) -> &'static str {
        match self {
            VariantKind::Original => "▣ Original",
            VariantKind::Generated => "✨ AI generated",
            VariantKind::Fitted => "◭ Reverse-fit",
            VariantKind::Edited => "✎ Edited AI image",
            VariantKind::Denoised => "◈ Denoised negative",
            VariantKind::Stacked => "▦ Stacked",
        }
    }

    /// The `variants.json` spelling — persisted, so these strings are a
    /// FORMAT, not display text: never localise or rename them.
    pub(crate) fn store_str(self) -> &'static str {
        match self {
            VariantKind::Original => "original",
            VariantKind::Generated => "generated",
            VariantKind::Fitted => "fitted",
            VariantKind::Edited => "edited",
            VariantKind::Denoised => "denoised",
            VariantKind::Stacked => "stacked",
        }
    }

    pub(crate) fn from_store_str(s: &str) -> Option<Self> {
        match s {
            "original" => Some(VariantKind::Original),
            "generated" => Some(VariantKind::Generated),
            "fitted" => Some(VariantKind::Fitted),
            "edited" => Some(VariantKind::Edited),
            "denoised" => Some(VariantKind::Denoised),
            "stacked" => Some(VariantKind::Stacked),
            _ => None,
        }
    }

    /// The variant taxonomy's ONE binary (R24-1). A photo is *one negative +
    /// N variants + one version history*; every variant is either
    ///
    /// * SOURCE-BASED (`Original`, `Fitted`, `Denoised`, `Stacked`) — the look lives in
    ///   the develop recipe over the photo's own pixels, so it re-renders at
    ///   any resolution, projects to XMP, and carries the camera calibration
    ///   the base-curve estimator repairs. A `Denoised` card (2026-09-15) is
    ///   the negative itself, AI-denoised on its sensor mosaic into a new
    ///   master: its `origin` is that master, its recipe is the develop it was
    ///   made from, and while it exists it is the negative the reverse-fit and
    ///   the reimagine read (`AutoShadeApp::negative_origin`); or
    /// * ON AI PIXELS (`Generated`, `Edited`) — the card develops a
    ///   generated raster. A `Generated` card is the raster itself and is
    ///   IMMUTABLE (2026-09-13, user decision): its recipe is neutral by
    ///   invariant, and an edit made on it continues on an `Edited` card —
    ///   the user's own develop over that same raster
    ///   (`AutoShadeApp::fork_edited_card`). Both carry NO calibration (the
    ///   raster already has the camera look, the lens geometry and a baked
    ///   white balance), neither projects to XMP (no sidecar reproduces AI
    ///   pixels), and only a reverse-fit turns the raster's look back into
    ///   parameters on the negative.
    ///
    /// `origin.is_some()` ("this card hangs off a baked master") is an
    /// ORTHOGONAL second attribute, not this axis: an in-place retouch master
    /// hangs off an *Original* — and off every *Fitted* card solved after it,
    /// which inherits the negative's master (`AutoShadeApp::negative_origin`,
    /// 2026-09-13) and is source-based all the same. The exhaustive match is
    /// the point — a fifth kind must declare which side it lands on instead
    /// of inheriting `!= Generated`.
    ///
    /// The `pixels.json` two-valued `generated` flag IS this axis since the
    /// taxonomy grew its fourth kind: it records that the develop's master
    /// is an AI raster, which an `Edited` card shares with the `Generated`
    /// card it forked from — [`VariantKind::on_ai_pixels`] spells it at every
    /// flag site, so the flag cannot drift from the taxonomy.
    ///
    /// Deliberately NOT collected here (checked site by site, R24-1):
    /// * `fit_target` (canvas.rs) — reads a pristine `Generated` card's
    ///   raster as it is and renders every other card's develop (an `Edited`
    ///   card's included): a question about the one immutable kind, not a
    ///   claim about this axis;
    /// * the `== Original` / `!= Original` branches (the strip-triviality
    ///   judgements, the choice of the base negative —
    ///   [`base_negative_index`], which the strip's ✕ guard asks) — a
    ///   different axis entirely;
    /// * the `== Generated` checks that guard the immutability rule itself
    ///   (the fork, `save_version`'s refusal, the door's normalisation) —
    ///   they ask about the one kind, not the side.
    pub(crate) fn is_source_based(self) -> bool {
        match self {
            VariantKind::Original
            | VariantKind::Fitted
            | VariantKind::Denoised
            | VariantKind::Stacked => true,
            VariantKind::Generated | VariantKind::Edited => false,
        }
    }

    /// Is this card the negative REMADE — a new master of the photograph
    /// itself, standing beside the one it was made from?
    ///
    /// Two kinds are, and for the same reason: a ◈ denoise and a ▦ stack both
    /// produce a new full-resolution master of the SAME scene, which is what
    /// every later stage should read as the negative
    /// (`AutoShadeApp::negative_origin`). A ◭ reverse-fit is source-based too
    /// and is NOT one of these — it carries a recipe, not pixels of its own.
    pub(crate) fn is_remade_negative(self) -> bool {
        matches!(self, VariantKind::Denoised | VariantKind::Stacked)
    }

    /// The other side of [`VariantKind::is_source_based`], named for the
    /// sites that feed the `pixels.json` flag and the calibration strip.
    pub(crate) fn on_ai_pixels(self) -> bool {
        !self.is_source_based()
    }
}

/// The fixed id of a photo's base negative card. A photo has exactly one
/// Original, and the common photo (one card, no `variants.json` at all —
/// the strip record is deliberately not written for a trivial strip) must
/// still keep a STABLE identity across reopens, or every version snapshot
/// taken from it would come back unattributed. Minted ids are for the cards
/// that only exist because something created them.
pub(crate) const ORIGINAL_VARIANT_ID: &str = "original";

/// Which card of `strip` is the photo's base negative — the ONE owner of
/// that choice, shared by the strip's ✕ guard, `original_index` and the
/// door's repair of strips that lost a card's kind
/// (`AutoShadeApp::repair_lost_card_kinds`). A strip has at most one base;
/// a second Original-kind card is a card whose word was lost. The base is
/// the Original-kind card with the fixed [`ORIGINAL_VARIANT_ID`] when there
/// is one, else the first Original-kind card on the photo's own pixels (no
/// master), else the first Original-kind card.
pub(crate) fn base_negative_index(strip: &[Variant]) -> Option<usize> {
    let originals = || strip.iter().enumerate().filter(|(_, v)| v.kind == VariantKind::Original);
    originals()
        .find(|(_, v)| v.id == ORIGINAL_VARIANT_ID)
        .or_else(|| originals().find(|(_, v)| v.origin.is_none()))
        .or_else(|| originals().next())
        .map(|(i, _)| i)
}

/// What `AutoShadeApp::repair_lost_card_kinds` changed in one pass, for the
/// door's one toast.
#[derive(Default, Debug, PartialEq)]
pub(crate) struct LostKindRepair {
    /// The kinds given back to cards whose master named them, in strip order.
    pub(crate) restored: Vec<VariantKind>,
    /// Empty duplicates of the base negative removed.
    pub(crate) removed: usize,
    /// Whether one of those was the active card (the base took its place).
    pub(crate) active_removed: bool,
}

/// The kind a master's own file name says made it: ◈ for a denoise master,
/// ▦ for a stack master, `None` for anything else (a heal, a clone, a
/// reimagine, a file this app did not name). The tags are the store's
/// ([`autoshade::store::DENOISE_MASTER_TAG`] / `STACK_MASTER_TAG`), the same
/// words every writer of such a master names it with, so the two cannot
/// drift.
pub(crate) fn kind_named_by_master(origin: &std::path::Path) -> Option<VariantKind> {
    let name = origin.file_name()?.to_str()?.strip_suffix(".png")?;
    let (_, tag) = name.rsplit_once('.')?;
    // `tag`, or `tag-<n>` for the second and later masters of one photo.
    let tag = match tag.rsplit_once('-') {
        Some((t, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => t,
        _ => tag,
    };
    match tag {
        autoshade::store::DENOISE_MASTER_TAG => Some(VariantKind::Denoised),
        autoshade::store::STACK_MASTER_TAG => Some(VariantKind::Stacked),
        _ => None,
    }
}

/// Is this strip TRIVIAL — fully described by `recipe.json` + `pixels.json`,
/// so a `variants.json` beside them would be pure sidecar noise?
///
/// ONE owner for the judgement (R24-3): `current_strip_record` (the live
/// strip) and `stash_strip_record` (a navigated-away photo's) both answer it,
/// and both must answer the same or a name typed on one path survives a save
/// while the same name on the other does not.
///
/// A lone base negative is trivial only while it carries nothing the record
/// would be the ONLY home for:
/// * a NAME — renameable cards (R24-3) put user text on the one card that
///   used to need no sidecar, and dropping the record would silently discard
///   it;
/// * an IDENTITY other than the fixed [`ORIGINAL_VARIANT_ID`] — a card whose
///   id was minted (it came back from a record, or from a strip that had
///   more cards) is what this photo's version snapshots point AT, so losing
///   it un-attributes them for good. The fixed id needs no record: every
///   reader reconstructs it.
pub(crate) fn strip_is_trivial(
    kind: VariantKind,
    id: &str,
    name: Option<&str>,
    others: usize,
) -> bool {
    others == 0
        && kind == VariantKind::Original
        && name.is_none()
        && (id.is_empty() || id == ORIGINAL_VARIANT_ID)
}

/// A card's id as the strip record spells it: an EMPTY id is "no identity
/// recorded", which the record states by omitting the field rather than by
/// writing `""` (a stored empty string would read back as a real id that
/// happens to equal every other card's).
pub(crate) fn variant_id_field(id: &str) -> Option<String> {
    (!id.is_empty()).then(|| id.to_string())
}

/// The inverse, on the way back in: a record that carries no id gets one
/// MINTED (R24-2). Legacy `variants.json` files predate the field, and a
/// card that stayed id-less could never be named as a version's source.
pub(crate) fn variant_id_or_mint(id: Option<&String>) -> String {
    match id {
        Some(s) if !s.is_empty() => s.clone(),
        _ => new_variant_id(),
    }
}

/// Mint an opaque variant id, unique across processes and calls: pid,
/// wall-clock nanos and a process-local counter. Opaque on purpose — nothing
/// parses it back, so the shape can change without a format bump. (Two
/// AutoShade processes editing the same photo mint from different pids; two
/// cards in one process differ in the counter even inside one nanosecond.)
pub(crate) fn new_variant_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("{:x}-{nanos:x}-{seq:x}", std::process::id())
}

/// The two mask geometries a user can place by dragging.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum MaskKind {
    Linear,
    Radial,
}

/// Export colour-space display names (indices = `exp_space`). Shared by the
/// Export section and the toolbar buttons' delivery-summary hover.
pub(crate) const EXPORT_SPACES: [&str; 3] =
    ["sRGB (universal)", "Display P3 (wide-gamut screens)", "Adobe RGB (print)"];

/// Crop aspect presets. `None` = free; `Some(r)` = width/height in PIXELS
/// (0.0 is the "original" sentinel, resolved against the photo at drag time).
// Display names are English skeleton keys (localised via `tr` at the render
// site); the ratio values are language-neutral. "1:1"…"9:16" have no ZH entry
// and fall back to themselves in both languages.
pub(crate) const CROP_ASPECTS: [(&str, Option<f32>); 11] = [
    ("Free", None),
    ("Original", Some(0.0)),
    ("1:1", Some(1.0)),
    ("3:2", Some(1.5)),
    ("2:3", Some(2.0 / 3.0)),
    ("4:3", Some(4.0 / 3.0)),
    ("3:4", Some(3.0 / 4.0)),
    ("5:4", Some(1.25)),
    ("4:5", Some(0.8)),
    ("16:9", Some(16.0 / 9.0)),
    ("9:16", Some(9.0 / 16.0)),
];

/// Screen ⇄ full-frame-normalized mapping through the visible uv window
/// (committed crop × zoom/pan). ALL image-space state — regions, mask
/// geometry, crop, the paint canvas — lives in full-frame normalized
/// coordinates, so every interaction handler maps through this one struct and
/// zoom/crop can never silently break any of them.
#[derive(Clone, Copy)]
pub(crate) struct ViewXform {
    pub(crate) rect: egui::Rect, // where the (visible part of the) image is drawn
    pub(crate) uv: egui::Rect,   // which full-frame region is visible (texture uv)
}

impl ViewXform {
    pub(crate) fn to_norm(self, p: egui::Pos2) -> (f32, f32) {
        // .max(1e-6), the same floor to_screen uses (L13-11): max(1.0)
        // REPLACED a sub-point rect dimension with a full point, compressing
        // the inverse map's whole axis — an extreme-panorama edge (>600:1)
        // put every crop/mask/brush gesture at the wrong coordinate.
        let fx = ((p.x - self.rect.min.x) / self.rect.width().max(1e-6)).clamp(0.0, 1.0);
        let fy = ((p.y - self.rect.min.y) / self.rect.height().max(1e-6)).clamp(0.0, 1.0);
        (self.uv.min.x + fx * self.uv.width(), self.uv.min.y + fy * self.uv.height())
    }

    pub(crate) fn to_screen(self, nx: f32, ny: f32) -> egui::Pos2 {
        egui::pos2(
            self.rect.min.x
                + (nx - self.uv.min.x) / self.uv.width().max(1e-6) * self.rect.width(),
            self.rect.min.y
                + (ny - self.uv.min.y) / self.uv.height().max(1e-6) * self.rect.height(),
        )
    }
}

/// A file's identity for cache purposes: mtime + size (size joins mtime like
/// the thumbnail key — a same-mtime replacement is otherwise indistinguishable
/// from the cached copy).
pub(crate) type FileStamp = Option<(std::time::SystemTime, u64)>;

/// The BAKED-PIXEL identity a cached base was decoded FOR: which master the
/// develop resolved to, whether it was AI-generated, and that master's own
/// stamp. `None` = a parametric-only develop (no pixels.json).
pub(crate) type PixelIdentity = Option<(PathBuf, bool, FileStamp)>;

/// Decoded-base LRU key: source path + requested preview edge + the source's
/// stamp + the baked-pixel identity.
///
/// The last component is not optional bookkeeping. A develop's pixels can
/// change while the SOURCE file never moves: reverse-fit clears pixels.json,
/// a retouch writes a new master, a save drops the link. `forget_open_base()`
/// exists to evict eagerly at those moments, but three separate review passes
/// found the same class of bug — one call site that forgot it (reverse-fit),
/// after which navigating away and back within the LRU resurrected the old
/// generated master and rendered the new recipe on pixels it was never
/// computed against. Putting the identity IN the key makes a stale hit
/// impossible instead of merely unlikely.
pub(crate) type BaseCacheKey = (PathBuf, u32, FileStamp, PixelIdentity);

/// A persisted baked master restored at open (store `pixels.json`): its
/// preview-res pixels, the full-res path, and whether it is an AI-generated
/// rendition (restores as a Generated variant — no parametric XMP).
pub(crate) type BakedBase = (Arc<image::DynamicImage>, PathBuf, bool);

/// A decoded preview base + the photo's FRESH start and the base part the
/// pixels were developed under (v1.17.0: `pipeline::CanvasStart` — Lightroom's
/// Adobe Color canvas where this machine can render it, else the
/// camera-matched base curve — and `render::BasePart`, which the canvas
/// compares against its recipe's own) + its in-camera lens
/// profile (`pipeline::fresh_lens_profile`; default = none available) + its
/// as-shot WB anchor (`render::as_shot_wb`; None = unknown → 5500 K).
/// The sixth element is the decode's IDENTITY, captured in the worker BEFORE
/// any read (working edge + source stamp + baked-pixel identity):
/// `remember_base` files the entry under it, never under completion-time
/// state — the curve-memo rule.
pub(crate) type OpenedBase = (
    Arc<image::DynamicImage>,
    (autoshade::pipeline::CanvasStart, autoshade::render::BasePart),
    autoshade::recipe::LensProfile,
    Option<(f32, f32)>,
    Option<BakedBase>,
    (u32, FileStamp, PixelIdentity),
    // A baked master that FAILED to decode (the canvas degraded to the
    // un-retouched source): the error detail, surfaced as a landing toast —
    // stderr is invisible in the windowed build (L11-3). Never cached
    // (remember_base stores None), so a revisit does not re-toast.
    Option<String>,
);

/// How many decoded preview bases to keep for instant photo revisits (~3.3 MB
/// each at the default 1280 edge; culling flips between neighbours constantly).
pub(crate) const BASE_CACHE_CAP: usize = 4;

/// How many decoded cold-variant masters to keep, so revisiting a strip card
/// is instant instead of a fresh multi-second decode. Entry-count, not bytes
/// (the same weakness `BASE_CACHE_CAP` carries): ~3.3 MB each at the default
/// 1280 edge but ~33 MB each at 4096, so the resident worst case tracks the
/// px preference.
pub(crate) const MASTER_CACHE_CAP: usize = 3;

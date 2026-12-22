//! The Workshop's STEPS in the window: each step of
//! the planner's reply run through the action the app's own button runs —
//! the AI analysis worker with its judge switch, the retouch panel's
//! starters, the reverse-fit, the export, Ctrl+S, the undo history and the
//! strip — and what each came to as a [`ws::Outcome`]. The driver
//! (`workshop_run.rs`) decides WHEN a step runs; this file only says how.
//!
//! A step the window cannot run fails with its reason, in plain words; none
//! is approximated and none silently succeeds.

use crate::*;
use autoshade::rationale::Note;
use autoshade::recipe::LayerFocus;
use autoshade::workshop::{self as ws, keys, FillTarget, Format, Outcome, Start, Step};

/// How a step started: it is done already (a slider write, the history, a
/// save), or a worker runs it and its landing finishes it.
pub(crate) enum Started {
    Now(Outcome),
    Awaiting(Await),
}

/// The landing a running step waits for. The two analysis and retouch
/// landings carry the cancel epoch they were started under, as a two-photo
/// step's does (`workshop_pair.rs`); a fit and an export are the only one of
/// their kind in flight (the app is busy).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Await {
    Analyzed(u64),
    Retouched(u64),
    Pair(u64),
    Fitted,
    Exported,
}

/// What a landing came to, read off the worker's message before the app's
/// own handler takes it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Facts {
    /// The instruction check's score, when the judged loop ran.
    pub(crate) score: Option<String>,
    /// The analysis fell back to the plain exposure fix: no AI edit.
    pub(crate) fell_back: bool,
    /// The judged loop ran and could not make its check: why.
    pub(crate) unchecked: Option<String>,
    pub(crate) spots: Option<usize>,
    pub(crate) frames: Option<usize>,
    pub(crate) path: Option<PathBuf>,
    /// A stack's numbers for the planner: the worst frame's travel, the
    /// share no source covered, the HDR headroom.
    pub(crate) json: serde_json::Value,
}

pub(crate) type Landed = Result<Facts, String>;

/// What an analysis landing came to: the instruction check's score when the
/// judged loop ran, and whether it fell back to the plain exposure fix.
pub(crate) fn analyzed_facts(res: &anyhow::Result<(EditRecipe, autoshade::advisor::Verdict, Vec<Note>)>) -> Landed {
    match res {
        Ok((_, _, notes)) => Ok(Facts {
            score: notes
                .iter()
                .find(|n| n.key == autoshade::rationale::keys::EDIT_JUDGE)
                .and_then(|n| n.args.iter().find(|(k, _)| *k == "score").map(|(_, v)| v.clone())),
            fell_back: autoshade::pipeline::analysis_fell_back(notes),
            unchecked: notes
                .iter()
                .find(|n| n.key == autoshade::rationale::keys::JUDGE_UNAVAILABLE)
                .and_then(|n| n.args.iter().find(|(k, _)| *k == "e").map(|(_, v)| v.clone())),
            ..Facts::default()
        }),
        Err(e) => Err(format!("{e:#}")),
    }
}

/// What a retouch landing came to: the spots a heal found, the frames a
/// stack merged.
pub(crate) fn retouched_facts(res: &RetouchDone) -> Landed {
    match res {
        Ok((_, note, out, _)) => Ok(Facts {
            spots: match note {
                RetouchNote::Healed { n, .. } => Some(*n),
                _ => None,
            },
            frames: match note {
                RetouchNote::Stacked { frames, .. } => Some(*frames),
                _ => None,
            },
            path: Some(out.clone()),
            json: match note {
                RetouchNote::Stacked { travel, uncovered, headroom_ev, .. } => {
                    let r = |v: f32| (f64::from(v) * 100.0).round() / 100.0;
                    serde_json::json!({"travel_px": r(*travel), "uncovered": r(*uncovered), "headroom_ev": r(*headroom_ev)})
                }
                _ => serde_json::Value::Null,
            },
            ..Facts::default()
        }),
        Err(e) => Err(format!("{e:#}")),
    }
}

fn note(key: &'static str, args: Vec<(&'static str, String)>) -> Note {
    Note::new(key, args)
}

fn failed(why: impl Into<String>) -> Outcome {
    Outcome::failed(note(keys::FAILED, vec![("why", why.into())]))
}

fn refused(why: impl Into<String>) -> Started {
    Started::Now(Outcome::failed(note(keys::REFUSED, vec![("why", why.into())])))
}

/// How a control's slider shows its value: whole numbers, or one decimal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    Whole,
    Tenth,
}

impl Shown {
    /// `value` the way the slider shows it.
    fn of(self, value: f32) -> String {
        match self {
            Shown::Whole => format!("{value:.0}"),
            Shown::Tenth => format!("{value:.1}"),
        }
    }
}

/// The name the app's own slider gives catalogue control `name`, in the app
/// language — with its section where the slider's label alone is shared by
/// another (Contrast, Midpoint, Vertical…) — and how that slider shows its
/// value. `None` for a name with no row here: the test
/// `every_settable_control_has_a_label_in_both_languages` fails on it, so a
/// control `set` gains cannot reach the chat as an identifier.
pub(crate) fn control_label(lang: Lang, name: &str) -> Option<(String, Shown)> {
    use Shown::{Tenth, Whole};
    // The catalogue keys reach `tr` as literals at each row, so the i18n
    // audit sees every one of them.
    let plain = |l: &str, s: Shown| Some((l.to_string(), s));
    let within = |section: &str, l: &str, s: Shown| Some((trf(lang, "{section} · {label}", &[("section", section), ("label", l)]), s));
    match name {
        "sharpening" => plain(tr(lang, "Sharpening"), Whole),
        "sharpen_radius" => plain(tr(lang, "Sharpen radius"), Tenth),
        "sharpen_detail" => plain(tr(lang, "Sharpen detail"), Whole),
        "sharpen_mask" => plain(tr(lang, "Sharpen masking"), Whole),
        "noise_reduction" => plain(tr(lang, "Noise Reduction"), Whole),
        "nr_detail" => plain(tr(lang, "Noise detail"), Whole),
        "nr_contrast" => plain(tr(lang, "Noise contrast"), Whole),
        "color_nr" => plain(tr(lang, "Colour noise reduction"), Whole),
        "color_nr_detail" => plain(tr(lang, "Colour noise detail"), Whole),
        "color_nr_smooth" => plain(tr(lang, "Colour noise smoothness"), Whole),
        "lens_vignette" => plain(tr(lang, "Lens vignetting"), Whole),
        "lens_vignette_mid" => within(tr(lang, "Lens"), tr(lang, "Midpoint"), Whole),
        "lens_distortion" => within(tr(lang, "Lens"), tr(lang, "Distortion"), Whole),
        "lens_profile_distortion_scale" => within(tr(lang, "Lens"), tr(lang, "Distortion amount"), Whole),
        "lens_profile_vignetting_scale" => within(tr(lang, "Lens"), tr(lang, "Vignetting amount"), Whole),
        "perspective_vertical" => within(tr(lang, "Transform"), tr(lang, "Vertical"), Whole),
        "perspective_horizontal" => within(tr(lang, "Transform"), tr(lang, "Horizontal"), Whole),
        "perspective_rotate" => within(tr(lang, "Transform"), tr(lang, "Rotate (°)"), Tenth),
        "perspective_scale" => within(tr(lang, "Transform"), tr(lang, "Transform scale"), Whole),
        "perspective_aspect" => within(tr(lang, "Transform"), tr(lang, "Aspect"), Whole),
        "perspective_x" => within(tr(lang, "Transform"), tr(lang, "X offset"), Tenth),
        "perspective_y" => within(tr(lang, "Transform"), tr(lang, "Y offset"), Tenth),
        "ca_r" => within(tr(lang, "Chromatic aberration (manual)"), tr(lang, "Red / cyan"), Whole),
        "ca_b" => within(tr(lang, "Chromatic aberration (manual)"), tr(lang, "Blue / yellow"), Whole),
        "defringe_purple" => within(tr(lang, "Defringe"), tr(lang, "Purple amount"), Whole),
        "defringe_purple_lo" => within(tr(lang, "Defringe"), tr(lang, "Purple hue low"), Whole),
        "defringe_purple_hi" => within(tr(lang, "Defringe"), tr(lang, "Purple hue high"), Whole),
        "defringe_green" => within(tr(lang, "Defringe"), tr(lang, "Green amount"), Whole),
        "defringe_green_lo" => within(tr(lang, "Defringe"), tr(lang, "Green hue low"), Whole),
        "defringe_green_hi" => within(tr(lang, "Defringe"), tr(lang, "Green hue high"), Whole),
        "post_crop_vignette_round" => plain(tr(lang, "Vignette roundness"), Whole),
        "post_crop_vignette_style" => plain(tr(lang, "Vignette style"), Whole),
        "post_crop_vignette_hl" => plain(tr(lang, "Vignette highlights"), Whole),
        "grain_size" => plain(tr(lang, "Grain size"), Whole),
        "grain_rough" => plain(tr(lang, "Grain roughness"), Whole),
        "sdr_blend" => within(tr(lang, "SDR rendition"), tr(lang, "Blend"), Whole),
        "sdr_brightness" => within(tr(lang, "SDR rendition"), tr(lang, "Brightness"), Whole),
        "sdr_contrast" => within(tr(lang, "SDR rendition"), tr(lang, "Contrast"), Whole),
        "sdr_highlights" => within(tr(lang, "SDR rendition"), tr(lang, "Highlights"), Whole),
        "sdr_shadows" => within(tr(lang, "SDR rendition"), tr(lang, "Shadows"), Whole),
        "sdr_whites" => within(tr(lang, "SDR rendition"), tr(lang, "Whites"), Whole),
        "sdr_clarity" => within(tr(lang, "SDR rendition"), tr(lang, "Clarity"), Whole),
        "param_shadows" => within(tr(lang, "Parametric curve"), tr(lang, "Shadows"), Whole),
        "param_darks" => within(tr(lang, "Parametric curve"), tr(lang, "Darks"), Whole),
        "param_lights" => within(tr(lang, "Parametric curve"), tr(lang, "Lights"), Whole),
        "param_highlights" => within(tr(lang, "Parametric curve"), tr(lang, "Highlights"), Whole),
        _ => None,
    }
}

/// One `set` value as the user reads it: the slider's name and its value
/// the way that slider shows it ("Sharpening to 35", 「锐化 设为 35」).
fn set_words(lang: Lang, values: &[ws::SetValue]) -> String {
    values
        .iter()
        .map(|v| match control_label(lang, &v.control) {
            Some((label, shown)) => trf(lang, "{control} to {value}", &[("control", &label), ("value", &shown.of(v.value))]),
            None => format!("{} {}", v.control.replace('_', " "), v.value),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// [`ws::kept_by_the_base`]'s controls as the user reads them: the slider's name
/// and the base layer's value the way that slider shows it.
fn kept_shown(lang: Lang, kept: &[ws::SetValue]) -> String {
    kept.iter()
        .map(|v| match control_label(lang, &v.control) {
            Some((label, shown)) => trf(lang, "{control} ({value})", &[("control", &label), ("value", &shown.of(v.value))]),
            None => format!("{} ({})", v.control.replace('_', " "), v.value),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A `set` the library refuses for a value outside its control's range, in
/// the sliders' words (the refusal itself names the catalogue control, for the
/// planner). `None` for any other refusal.
fn set_refusal_words(lang: Lang, values: &[ws::SetValue]) -> Option<String> {
    values.iter().find_map(|v| {
        let (lo, hi) = ws::settable(&v.control)?;
        let (label, shown) = control_label(lang, &v.control)?;
        (!v.value.is_finite() || v.value < lo || v.value > hi).then(|| {
            let [value, lo, hi] = [v.value, lo, hi].map(|x| shown.of(x));
            trf(lang, "{control} cannot be {value}: its slider goes from {lo} to {hi}", &[("control", &label), ("value", &value), ("lo", &lo), ("hi", &hi)])
        })
    })
}

/// A step in plain words, for its progress line and the plan card.
pub(crate) fn step_words(lang: Lang, step: &Step) -> String {
    let words = match step {
        Step::Adjust { direction, refine: false, .. } => trf(lang, "Change the look: “{words}”", &[("words", direction)]),
        Step::Adjust { direction, refine: true, .. } => {
            trf(lang, "Change the look, with the AI checking and reworking it: “{words}”", &[("words", direction)])
        }
        Step::Set { values } => trf(lang, "Set {what}", &[("what", &set_words(lang, values))]),
        Step::Frame { .. } => tr(lang, "Change the framing").into(),
        Step::Denoise {} => tr(lang, "Remove the noise with AI, into a new version card").into(),
        Step::Stack { frames, .. } => trf(lang, "Merge this photo with {frames} into a new version card", &[("frames", &frames.join(", "))]),
        Step::Measure { .. } | Step::Composite { .. } => crate::panels::workshop_pair::pair_step_words(lang, step),
        Step::Heal { auto: true } => tr(lang, "Find and heal spots").into(),
        Step::Heal { auto: false } => tr(lang, "Heal the area in the box").into(),
        Step::Fill { prompt: Some(p), .. } if !p.trim().is_empty() => trf(lang, "Have the image model redraw an area: “{words}”", &[("words", p)]),
        Step::Fill { .. } => tr(lang, "Have the image model remove what is in the box").into(),
        Step::Reimagine { prompt, .. } => trf(lang, "Generate a new version of the whole photo: “{words}”", &[("words", prompt)]),
        Step::Fit {} => tr(lang, "Turn the generated look into an editable base layer, in a new version card").into(),
        Step::Export { .. } => tr(lang, "Export a copy").into(),
        Step::Save {} => tr(lang, "Save the develop").into(),
        Step::Undo { n } => trf(lang, "Undo {n} step(s)", &[("n", &n.to_string())]),
        Step::Redo { n } => trf(lang, "Redo {n} step(s)", &[("n", &n.to_string())]),
        Step::UseCard { name } => trf(lang, "Switch to “{card}”", &[("card", name)]),
        Step::Reset {} => tr(lang, "Go back to the photo as it opened").into(),
        Step::Each { .. } | Step::Look {} => crate::panels::workshop_each::each_words(lang, step, None),
        Step::MakeTool { .. } | Step::Tool { .. } | Step::DropTool { .. } => crate::panels::workshop_modules::module_step_words(lang, step),
    };
    crate::panels::workshop_refs::with_refs(lang, step, words)
}

/// A workshop note in the app's language — the window's twin of
/// [`ws::english`], key for key.
pub(crate) fn note_text(lang: Lang, n: &Note) -> String {
    let a = |k: &str| n.args.iter().find(|(name, _)| *name == k).map_or("", |(_, v)| v.as_str());
    match n.key {
        keys::ADJUSTED => tr(lang, "Done: the develop follows your words.").into(),
        keys::ADJUSTED_CHECKED => trf(lang, "Done, and checked against your words ({score}/100).", &[("score", a("score"))]),
        keys::ADJUSTED_UNCHECKED => trf(lang, "Done, but the check against your words could not be made: {why}.", &[("why", a("why"))]),
        keys::SET => match n.args.iter().find(|(k, _)| *k == "shown") {
            Some((_, shown)) => trf(lang, "Changed {what}.", &[("what", shown)]),
            None => trf(lang, "Changed {what}.", &[("what", a("what"))]),
        },
        keys::SET_BASE_KEEPS => {
            let what = n.args.iter().find(|(k, _)| *k == "shown").map_or(a("what"), |(_, shown)| shown.as_str());
            trf(lang, "The base layer keeps its own {what}: the Workshop adjusts the manual layer. Change that on the base layer, in the app's Landscape or Portraits mode.", &[("what", what)])
        }
        keys::FRAMED => tr(lang, "The framing is changed.").into(),
        keys::DENOISED => trf(lang, "Denoised into a new card, \"{card}\".", &[("card", a("card"))]),
        keys::STACKED => trf(lang, "Merged {frames} frames into a new card, \"{card}\".", &[("frames", a("frames")), ("card", a("card"))]),
        keys::HEALED => trf(lang, "Healed {spots} spot(s) into a new card, \"{card}\".", &[("spots", a("spots")), ("card", a("card"))]),
        keys::HEALED_IN_PLACE => trf(lang, "Healed {spots} spot(s) on \"{card}\".", &[("spots", a("spots")), ("card", a("card"))]),
        keys::FILLED => trf(lang, "The area is regenerated in a new card, \"{card}\".", &[("card", a("card"))]),
        keys::FILLED_IN_PLACE => trf(lang, "The area is regenerated on \"{card}\".", &[("card", a("card"))]),
        keys::REIMAGINED => trf(lang, "A generated version is ready as a new card, \"{card}\".", &[("card", a("card"))]),
        keys::FITTED if a("layer") == "base" => {
            trf(lang, "The generated look is now the base layer of a new card, \"{card}\"; the manual layer over it is empty.", &[("card", a("card"))])
        }
        keys::FITTED => trf(lang, "The generated look is now in the sliders, in a new card, \"{card}\".", &[("card", a("card"))]),
        keys::FITTED_NOTHING => trf(lang, "The fit found nothing it could match, so the new card, \"{card}\", is the photo unchanged.", &[("card", a("card"))]),
        keys::EXPORTED => trf(lang, "Exported to {path}.", &[("path", a("path"))]),
        keys::EXPORT_DECLINED => tr(lang, "You closed the save dialog, so nothing was exported.").into(),
        keys::SAVED => tr(lang, "Saved.").into(),
        keys::UNDONE => trf(lang, "Went back {n} step(s).", &[("n", a("n"))]),
        keys::REDONE => trf(lang, "Went forward {n} step(s).", &[("n", a("n"))]),
        keys::CARD => trf(lang, "Now on \"{card}\".", &[("card", a("card"))]),
        keys::RESET => tr(lang, "Back to the photograph as it opened.").into(),
        keys::WAITING => trf(lang, "Waiting for you to confirm: {steps}.", &[("steps", a("steps"))]),
        keys::FAILED => match n.args.iter().find(|(k, _)| *k == "shown") {
            Some((_, shown)) => trf(lang, "That did not work: {why}.", &[("why", shown)]),
            None => trf(lang, "That did not work: {why}.", &[("why", a("why"))]),
        },
        keys::REFUSED => match n.args.iter().find(|(k, _)| *k == "shown") {
            Some((_, shown)) => trf(lang, "That cannot be done as asked: {why}.", &[("why", shown)]),
            None => trf(lang, "That cannot be done as asked: {why}.", &[("why", a("why"))]),
        },
        keys::STOPPED => tr(lang, "Stopped.").into(),
        keys::CALLS_USED_UP => tr(lang, "I stopped here: this message used all the calls it may make.").into(),
        keys::LOOKED | keys::EACH_DONE | keys::EACH_STOPPED | keys::EACH_NO_FOLDER => crate::panels::workshop_each::each_note_text(lang, n),
        keys::TOOLS_OFF | keys::TOOL_MADE | keys::TOOL_RAN | keys::TOOL_NONFINITE | keys::TOOL_DROPPED => crate::panels::workshop_modules::module_note_text(lang, n),
        _ => crate::panels::workshop_pair::pair_note_text(lang, n),
    }
}

impl AutoShadeApp {
    /// The cards as the planner reads them and `use_card` names them: each
    /// card's label, numbered where two share one.
    pub(crate) fn ws_card_names(&self) -> Vec<String> {
        let plain: Vec<String> = (0..self.variants.len()).map(|i| self.variant_label(i)).collect();
        (0..plain.len())
            .map(|i| if plain.iter().filter(|l| **l == plain[i]).count() > 1 { self.numbered_card_label(i) } else { plain[i].clone() })
            .collect()
    }

    /// The card on the canvas, as [`Self::ws_card_names`] names it.
    fn ws_card(&self) -> String {
        self.ws_card_names().get(self.active).cloned().unwrap_or_default()
    }

    /// A starter that refused synchronously leaves the app idle with its
    /// reason on the status line; one that started holds the app busy.
    fn ws_started(&self, wait: Await) -> Started {
        if self.busy {
            Started::Awaiting(wait)
        } else {
            Started::Now(failed(self.status.clone()))
        }
    }

    /// Paint the user's box into `owner`'s area, the way the brush paints
    /// it, so the starter that reads that area finds it. `false` without a
    /// box (or a canvas to paint on). One frame for both: the box (`region`)
    /// is fractions of the PLATE — the photo as turned, uncropped and not
    /// straightened (`view_norm_to_orig` maps the drag there) — and
    /// `mask_paint` is that same plate at its own size (`rebind_paint_canvas`
    /// follows every turn), which is where the brush paints too.
    pub(crate) fn ws_paint_box(&mut self, owner: BrushOwner) -> bool {
        let Some([l, t, r, b]) = self.region else { return false };
        self.select_brush_owner(owner);
        let Some(m) = self.mask_paint.as_mut() else { return false };
        let (w, h) = m.dimensions();
        for (x, y, p) in m.enumerate_pixels_mut() {
            let (fx, fy) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            *p = if fx >= l && fx <= r && fy >= t && fy <= b { image::Rgba([255, 64, 64, 160]) } else { image::Rgba([0, 0, 0, 0]) };
        }
        self.paint_mask_changed(Some(true));
        self.mask_dirty_rect = None;
        true
    }

    /// Run `f` with `slot` set to `value`, then put the old value back: the
    /// starters read their fold's field at the click, and the Workshop has no
    /// fold of its own to leave changed.
    fn ws_with<T: Clone>(&mut self, slot: fn(&mut Self) -> &mut T, value: T, f: impl FnOnce(&mut Self)) {
        let old = std::mem::replace(slot(self), value);
        f(self);
        *slot(self) = old;
    }

    /// Start one step through the app's own action. `adjust_base` is the
    /// develop a Refine re-runs its adjust from (`None`: the canvas's).
    pub(crate) fn ws_start(&mut self, step: &Step, adjust_base: Option<EditRecipe>) -> Started {
        let lang = self.lang;
        if let Some(why) = step.refusal() {
            if let Step::Set { values } = step
                && let Some(shown) = set_refusal_words(lang, values)
            {
                return Started::Now(Outcome::failed(note(keys::REFUSED, vec![("why", why), ("shown", shown)])));
            }
            return refused(why);
        }
        if self.src_path.is_none() {
            return refused(tr(lang, "no photo is open"));
        }
        if self.busy || self.analyze_inflight {
            return Started::Now(failed(tr(lang, "the app is still busy with something else")));
        }
        let ctx = self.egui_ctx.clone();
        match step {
            Step::Adjust { refs, .. } if !refs.is_empty() => self.ws_adjust_named(step, adjust_base),
            Step::Adjust { direction, from, refine, .. } => {
                let Some(path) = self.src_path.clone() else { return refused(tr(lang, "no photo is open")) };
                let current = *from == Start::Current;
                let base = current.then(|| adjust_base.unwrap_or_else(|| self.recipe.clone()));
                let pixels = (current && self.active_on_ai_pixels()).then(|| self.active_variant().and_then(|v| v.origin.clone())).flatten();
                let guide = autoshade::pipeline::Guide::Direction;
                let guidance = self.analysis_guidance(direction.trim(), guide);
                let req = self.grade_request(guide);
                let calls = if *refine { autoshade::pipeline::EDIT_MAX_CALLS } else { 1 };
                self.busy = true;
                self.status = trf(
                    lang,
                    "adjusting the selected variant with AI: control edits, measured and dosed on this computer — at most {n} analysis-model calls",
                    &[("n", &calls.to_string())],
                );
                let epoch = self.spawn_analyze(path, pixels, guidance, base, req, autoshade::library::DEFAULT_NAME, *refine);
                Started::Awaiting(Await::Analyzed(epoch))
            }
            Step::Set { values } => {
                let recipe = match ws::with_values(&self.recipe, values, self.layer_source_is_raw()) {
                    Ok(r) => r,
                    Err(e) => return Started::Now(failed(e.to_string())),
                };
                let kept = ws::kept_by_the_base(&self.recipe, values, self.source_is_raw());
                self.ws_write_recipe(recipe);
                // The note's argument is the catalogue's words, which the
                // planner reads in the transcript; the chat line is the
                // sliders' names (`set_words`, rendered by `note_text`).
                let what = values.iter().map(|s| format!("{} to {}", s.control, s.value)).collect::<Vec<_>>().join(", ");
                let o = Outcome::done(note(keys::SET, vec![("what", what), ("shown", set_words(lang, values))]), serde_json::json!({"set": values}));
                let mut caveats = Vec::new();
                if !kept.is_empty() {
                    caveats.push(note(keys::SET_BASE_KEEPS, vec![("what", ws::kept_words(&kept)), ("shown", kept_shown(lang, &kept))]));
                }
                Started::Now(o.with_caveats(caveats))
            }
            Step::Frame { crop, aspect, straighten_deg, turn } => {
                if let Some(t) = turn.filter(|t| t.rem_euclid(4) != 0) {
                    if !self.can_rotate() {
                        return refused(tr(
                            lang,
                            "rotation is off while this photo carries rendered pixels (retouch / AI rendition) or a tool is armed — its master raster is a file in the frame it was rendered in; turn first, retouch after",
                        ));
                    }
                    self.rotate_photo(t.rem_euclid(4) as u8, &ctx);
                }
                let mut r = self.recipe.clone();
                if let Some(c) = crop {
                    r.crop = Some(autoshade::recipe::Crop { left: c.left, top: c.top, right: c.right, bottom: c.bottom });
                }
                if let Some(a) = aspect.as_deref().and_then(ws::parse_aspect) {
                    let f = self.base_preview.as_ref().map_or(1.5, |b| b.width().max(1) as f32 / b.height().max(1) as f32);
                    let (cw, ch) = if a < f { (a / f, 1.0) } else { (1.0, f / a) };
                    r.crop = Some(autoshade::recipe::Crop { left: (1.0 - cw) / 2.0, top: (1.0 - ch) / 2.0, right: (1.0 + cw) / 2.0, bottom: (1.0 + ch) / 2.0 });
                }
                if let Some(d) = straighten_deg {
                    r.straighten_deg = *d;
                }
                if r != self.recipe {
                    self.ws_write_recipe(r);
                }
                Started::Now(Outcome::done(note(keys::FRAMED, Vec::new()), serde_json::Value::Null))
            }
            Step::Denoise {} => {
                self.start_ai_denoise();
                self.ws_started(Await::Retouched(self.gen_epoch))
            }
            Step::Measure { .. } | Step::Composite { .. } => self.ws_pair_start(step),
            Step::Stack { kind, frames, tripod } => {
                let mut extra = Vec::new();
                for f in frames {
                    let want = f.trim().to_uppercase();
                    let view = &self.workshop.view;
                    let at = crate::panels::workshop_pair::bench_at(view, &want).map(|i| (i, &view.bench[i]));
                    match at {
                        Some((i, p)) if self.workshop.view.active != Some(i) => extra.push(p.path.clone()),
                        Some(_) => return refused(trf(lang, "\"{label}\" is the photo on the canvas itself", &[("label", &want)])),
                        None => return refused(trf(lang, "\"{label}\" is not a photo on the bench", &[("label", &want)])),
                    }
                }
                let kind = kind.kind();
                self.ws_with(|a| &mut a.stack_tripod, *tripod, |a| a.ws_with(|a| &mut a.stack_kind, kind, |a| a.start_stack(extra)));
                self.ws_started(Await::Retouched(self.gen_epoch))
            }
            Step::Heal { auto: true } => {
                self.start_heal(false, None);
                self.ws_started(Await::Retouched(self.gen_epoch))
            }
            Step::Heal { auto: false } => {
                if !self.ws_paint_box(BrushOwner::Heal) {
                    return refused(tr(lang, "there is no box drawn on the canvas to heal"));
                }
                self.start_heal(true, None);
                self.clear_area(BrushOwner::Heal);
                self.ws_started(Await::Retouched(self.gen_epoch))
            }
            Step::Fill { target, prompt, refs } => {
                let reference = match self.ws_image_reference(refs) {
                    Ok(r) => r,
                    Err(o) => return Started::Now(*o),
                };
                let words = prompt.clone().unwrap_or_default();
                match target {
                    FillTarget::Found => {
                        if words.trim().is_empty() {
                            return refused(tr(lang, "a fill without a box needs words saying what to change"));
                        }
                        self.clear_area(BrushOwner::Fill);
                    }
                    FillTarget::Box => {
                        if !self.ws_paint_box(BrushOwner::Fill) {
                            return refused(tr(lang, "there is no box drawn on the canvas to fill"));
                        }
                    }
                    FillTarget::Sky | FillTarget::Subject => self.clear_area(BrushOwner::Fill),
                }
                let area = match target {
                    FillTarget::Sky => Some("sky"),
                    FillTarget::Subject => Some("subject"),
                    FillTarget::Box | FillTarget::Found => None,
                };
                // The reference rides the worker's model scope (`ModelScope::run`).
                self.ws_with(|a| &mut a.workshop_run.reference, reference, |a| a.ws_with(|a| &mut a.fill_prompt, words, |a| a.start_fill_on(area)));
                self.clear_area(BrushOwner::Fill);
                self.ws_started(Await::Retouched(self.gen_epoch))
            }
            Step::Reimagine { prompt, refs } => {
                let reference = match self.ws_image_reference(refs) {
                    Ok(r) => r,
                    Err(o) => return Started::Now(*o),
                };
                self.ws_with(|a| &mut a.workshop_run.reference, reference, |a| a.ws_with(|a| &mut a.reimagine_prompt, prompt.clone(), |a| a.start_reimagine()));
                self.ws_started(Await::Retouched(self.gen_epoch))
            }
            Step::Fit {} => {
                let generated = |a: &Self, i: usize| a.variants[i].kind == VariantKind::Generated && a.variants[i].origin.is_some();
                if !(self.active < self.variants.len() && generated(self, self.active)) {
                    let Some(i) = (0..self.variants.len()).rev().find(|i| generated(self, *i)) else {
                        return refused(tr(lang, "there is no generated version to take the look from"));
                    };
                    self.switch_variant(i, &ctx);
                }
                self.ws_with(|a| &mut a.fit_ref, None, |a| a.ws_with(|a| &mut a.fit_to, None, |a| a.start_fit()));
                self.ws_started(Await::Fitted)
            }
            Step::Export { format, long_edge, quality } => {
                let fmt = match format {
                    None => self.exp_format,
                    Some(Format::Jpeg) => ExportFormat::Jpeg,
                    Some(Format::Png) => ExportFormat::Png8,
                    Some(Format::Tiff) => ExportFormat::Tiff16,
                };
                let mut opts = self.export_opts();
                opts.eight_bit = fmt.eight_bit();
                if let Some(e) = long_edge {
                    opts.long_edge = (*e > 0).then_some(*e);
                }
                if let Some(q) = quality {
                    opts.jpeg_quality = *q;
                }
                let denoise = self.export_denoise_applies().then(|| self.selected_denoise_strength(true));
                let asked = self.save_denoise;
                match self.export_dest_dir() {
                    Some(dir) => {
                        let out = dir.join(self.export_file_name_as(fmt.ext()));
                        self.start_render_with(out, opts, denoise, asked, OutName::Numbered);
                    }
                    // 「Ask every time」: asked, as the toolbar's Export asks.
                    // A closed dialog is the user's answer, not a failure to
                    // route around: it ends the turn (`ws_step_ended`).
                    None => {
                        let Some(out) = self.pick_export_path(fmt.ext()) else {
                            return Started::Now(Outcome::failed(note(keys::EXPORT_DECLINED, Vec::new())));
                        };
                        let dir = out.parent().map(|d| d.to_path_buf());
                        if self.start_render_with(out, opts, denoise, asked, OutName::Chosen) {
                            self.last_export_dir = dir;
                        }
                    }
                }
                self.ws_started(Await::Exported)
            }
            Step::Save {} => {
                self.save_xmp();
                if self.unsaved_marker_dirty() {
                    Started::Now(failed(self.status.clone()))
                } else {
                    Started::Now(Outcome::done(note(keys::SAVED, Vec::new()), serde_json::Value::Null))
                }
            }
            Step::Undo { n } | Step::Redo { n } => {
                let undo = matches!(step, Step::Undo { .. });
                let mut walked = 0u32;
                for _ in 0..*n {
                    let left = if undo { self.undo_stack.len() } else { self.redo_stack.len() };
                    if left == 0 {
                        // A composite card goes back to the card it came from.
                        if undo && self.ws_undo_composite(&ctx) {
                            walked += 1;
                        }
                        break;
                    }
                    if undo {
                        self.undo(&ctx);
                    } else {
                        self.redo(&ctx);
                    }
                    walked += 1;
                }
                if walked == 0 {
                    return refused(if undo { tr(lang, "there is nothing to undo") } else { tr(lang, "there is nothing to redo") });
                }
                let key = if undo { keys::UNDONE } else { keys::REDONE };
                Started::Now(Outcome::done(note(key, vec![("n", walked.to_string())]), serde_json::Value::Null))
            }
            Step::UseCard { name } => {
                let want = name.trim().to_lowercase();
                let names = self.ws_card_names();
                let Some(i) = names.iter().position(|n| n.to_lowercase() == want || n.trim_start_matches(|c: char| !c.is_alphanumeric()).to_lowercase() == want) else {
                    let shown: String = name.chars().take(64).collect();
                    return refused(trf(lang, "there is no card named \"{card}\"", &[("card", &shown)]));
                };
                self.switch_variant(i, &ctx);
                if self.active != i {
                    return Started::Now(failed(self.status.clone()));
                }
                Started::Now(Outcome::done(note(keys::CARD, vec![("card", names[i].clone())]), serde_json::Value::Null))
            }
            Step::Reset {} => {
                // The whole photo, as the planner promises it ("goes back to
                // the photograph as it opened"): the Workshop draws no layer
                // row, so the toolbar's Reset of one layer would leave an AI's
                // look in place with no way to say so.
                self.reset_whole_develop();
                self.commit_now();
                Started::Now(Outcome::done(note(keys::RESET, Vec::new()), serde_json::Value::Null))
            }
            Step::Each { .. } => self.ws_each_start(step),
            Step::Look {} => refused(tr(lang, "a look runs only inside an each")),
            Step::MakeTool { .. } | Step::Tool { .. } | Step::DropTool { .. } => self.ws_module_start(step),
        }
    }

    /// A develop written by a step: one undo step of its own, sealed now (the
    /// rule `rotate_photo` follows — a step is a settled gesture).
    fn ws_write_recipe(&mut self, recipe: EditRecipe) {
        self.commit_now();
        self.recipe = recipe;
        self.dirty = true;
        self.resync_recipe_display();
        self.commit_now();
    }

    /// What a step's landing came to, as its outcome. The card a new master
    /// landed on is the one the landing put on the canvas.
    pub(crate) fn ws_outcome(&self, step: &Step, landed: Landed) -> Outcome {
        let facts = match landed {
            Ok(f) => f,
            Err(why) => return failed(why),
        };
        let card = self.ws_card();
        let with_card = |key: &'static str, more: Vec<(&'static str, String)>| {
            let mut args = more;
            args.push(("card", card.clone()));
            Outcome::done(note(key, args), serde_json::Value::Null).with_card(card.clone())
        };
        match step {
            Step::Adjust { .. } if facts.fell_back => failed(tr(self.lang, "the AI edit could not be used, so only a simple exposure fix was applied")),
            Step::Adjust { refine, .. } => match (facts.score, facts.unchecked) {
                (Some(score), _) => Outcome::done(note(keys::ADJUSTED_CHECKED, vec![("score", score.clone())]), serde_json::json!({"score": score})),
                // Asked for the check, and it could not be made: said, not
                // passed off as a checked result.
                (None, Some(why)) if *refine => Outcome::done(note(keys::ADJUSTED_UNCHECKED, vec![("why", why)]), serde_json::Value::Null),
                _ => Outcome::done(note(keys::ADJUSTED, Vec::new()), serde_json::Value::Null),
            },
            Step::Denoise {} => with_card(keys::DENOISED, Vec::new()),
            Step::Stack { .. } => Outcome { facts: facts.json.clone(), ..with_card(keys::STACKED, vec![("frames", facts.frames.unwrap_or(0).to_string())]) },
            // The window heals into the card's own pixels and fills as a
            // layer of the card's develop: no new card for either.
            Step::Heal { .. } => Outcome::done(note(keys::HEALED_IN_PLACE, vec![("spots", facts.spots.unwrap_or(0).to_string()), ("card", card.clone())]), serde_json::Value::Null),
            Step::Fill { .. } => Outcome::done(note(keys::FILLED_IN_PLACE, vec![("card", card.clone())]), serde_json::Value::Null),
            Step::Reimagine { .. } => with_card(keys::REIMAGINED, Vec::new()),
            // In the window the look is the base layer and the sliders in
            // focus are empty (`start_fit`): the planner reads which. A fit
            // that found no look is one layer, and there is none to speak of.
            Step::Fit {} if !self.recipe.fills_a_base_layer() && self.recipe.layer_focus() == LayerFocus::Single => {
                with_card(keys::FITTED_NOTHING, Vec::new())
            }
            Step::Fit {} => {
                let under = self.recipe.layer_focus() != LayerFocus::Single;
                with_card(keys::FITTED, if under { vec![("layer", "base".to_string())] } else { Vec::new() })
            }
            Step::Export { .. } => {
                let path = facts.path.map(|p| abs_display(&p)).unwrap_or_default();
                Outcome::done(note(keys::EXPORTED, vec![("path", path.clone())]), serde_json::json!({"path": path}))
            }
            // Every other step is done when it starts and never lands.
            _ => failed("the step had no landing"),
        }
    }
}

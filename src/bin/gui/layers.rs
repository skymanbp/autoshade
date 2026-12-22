//! The two layers of a card's develop (v1.19.4): the row that names the layer
//! the panels edit, the switch between them, and what a move from one layer to
//! the other resets.
//!
//! What an AI made — a reverse fit's look, a generative fill — is a card's BASE
//! layer, and the photographer's own develop is a MANUAL layer over the base's
//! finished picture, so the sliders always have the last word (owner's ruling
//! 2026-12-21; `EditRecipe::base_layer`). The panels edit the recipe's
//! top-level fields, so the recipe's own form IS the layer being edited
//! (`EditRecipe::layer_focus`): the window keeps no second record of it, and an
//! undo, a card switch or an install brings its layer along by itself.

use super::*;
use autoshade::recipe::{ClampSummary, LayerFocus};

/// What the layer row offers on the open card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayerRow {
    /// One develop, made by an AI: put it underneath and go on over it.
    EditOnTop,
    /// Two layers: the switch, with the layer now in focus.
    Switch(LayerFocus),
}

/// A develop read from an .xmp, as the card opens on it: with its MANUAL layer
/// in focus, the one the photographer works in. The file spells two layers one
/// way only, base in focus (`crs:` describes the base layer); that is its
/// spelling, not a choice anyone made. A one-layer develop is left as it is,
/// and a saved recipe.json, a version or a paste keeps the layer it was
/// written with.
pub(crate) fn open_on_the_manual_layer(recipe: &mut EditRecipe) {
    if recipe.layer_focus() == LayerFocus::Base {
        recipe.rotate_layers();
    }
}

impl AutoShadeApp {
    /// Is there anything in the live develop for a base layer to hold
    /// (`EditRecipe::fills_a_base_layer`, the question a landing fit is asked)?
    /// Judged once per change of the recipe and remembered: the answer copies
    /// the recipe, and the layer row asks on every frame.
    fn live_develop_fills_a_base(&mut self) -> bool {
        match &self.layer_fills {
            Some((of, fills)) if *of == self.recipe => *fills,
            _ => {
                let fills = self.recipe.fills_a_base_layer();
                self.layer_fills = Some((self.recipe.clone(), fills));
                fills
            }
        }
    }

    /// The layer row of the open card, or `None` where it would say nothing: a
    /// card with one develop that no AI made — an ordinary photo gains no
    /// control — or whose develop has nothing to put underneath. AI-made is a
    /// reverse-fit card, or
    /// any card that carries a colour field or a fill layer (which no empty
    /// develop does).
    pub(crate) fn layer_row(&mut self) -> Option<LayerRow> {
        match self.recipe.layer_focus() {
            LayerFocus::Single => {
                let carries = self.recipe.colour_field.is_some() || !self.recipe.pixel_layers.is_empty();
                let fitted = self.active_variant().is_some_and(|v| v.kind == VariantKind::Fitted);
                (carries || (fitted && self.live_develop_fills_a_base())).then_some(LayerRow::EditOnTop)
            }
            focus => Some(LayerRow::Switch(focus)),
        }
    }

    /// The layer row, where the first panel that edits a layer begins: under
    /// Portraits' own title in Portraits (its skin, eyes and background write
    /// the layer in focus), under Develop's elsewhere. Behind the sections'
    /// mid-open gate, because it moves the open photo's recipe. Laid only where
    /// there is a row, so an ordinary photo's column is exactly what it was.
    pub(crate) fn layer_row_first(&mut self, ui: &mut egui::Ui, in_portraits: bool) {
        if self.mode.shell().portrait_panel == in_portraits
            && let Some(row) = self.layer_row()
        {
            ui.add_enabled_ui(!self.open_in_flight, |ui| self.layer_row_ui(ui, row));
        }
    }

    /// The row itself, first under its panel's title and inset like
    /// the rows of the folds below it (a fold's body is an `indent`), so every
    /// row of the column starts on one x: the two layers as one row of two
    /// cells, the one being edited chosen, and one line that says what the
    /// sliders act on — or the one verb that makes two of one.
    pub(crate) fn layer_row_ui(&mut self, ui: &mut egui::Ui, row: LayerRow) {
        ui.indent("layer_row", |ui| self.layer_row_body(ui, row));
        ui.add_space(SPACE_SM);
    }

    fn layer_row_body(&mut self, ui: &mut egui::Ui, row: LayerRow) {
        let lang = self.lang;
        match row {
            LayerRow::EditOnTop => {
                let hover = tr(lang, "Moves the current develop into a base layer and starts an empty manual layer over it. The picture does not change.");
                if action_row(ui, true, tr(lang, "Edit on top of this look")).on_hover_text(hover).clicked() {
                    self.edit_on_top();
                }
            }
            LayerRow::Switch(focus) => {
                let mut other = false;
                ui.horizontal(|ui| {
                    let cell = columns(ui, 2);
                    for (layer, name) in [(LayerFocus::Manual, tr(lang, "Manual layer")), (LayerFocus::Base, tr(lang, "Base layer"))] {
                        other |= toggle_in(ui, cell, focus == layer, name).clicked() && focus != layer;
                    }
                });
                steady_note(
                    ui,
                    if focus == LayerFocus::Manual {
                        tr(lang, "Adjustments here apply to the finished picture, over the base layer.")
                    } else {
                        tr(lang, "You are adjusting the base layer. The manual layer still applies on top.")
                    },
                );
                if other {
                    self.switch_layer();
                }
            }
        }
    }

    /// Do the panels edit the MANUAL layer, whose input is the base layer's
    /// finished picture and not the card's own pixels? What a control asks
    /// when its default, or the picture it computes from, is its layer's.
    pub(crate) fn over_the_base(&self) -> bool {
        self.recipe.layer_focus() == LayerFocus::Manual
    }

    /// The recipe of the picture the manual layer develops: the base layer's,
    /// without the manual layer and without the lens blur, which is drawn over
    /// both. What the fill model is shown (its patch goes under the blur with
    /// the rest of the photo, so sent blurred it would be blurred twice), and
    /// what a manual layer's white-balance eyedropper reads.
    pub(crate) fn base_picture_recipe(&self) -> EditRecipe {
        EditRecipe { lens_blur: None, ..self.recipe.base_only().into_owned() }
    }

    /// Does the layer in focus develop its picture to black and white? The
    /// camera's creative Look can too, but it is the card's and is drawn in the
    /// base pass alone (`render::develop_layers`): a manual layer mixes greys
    /// only by its own switch.
    pub(crate) fn layer_renders_grayscale(&self) -> bool {
        if self.over_the_base() { self.recipe.convert_to_grayscale } else { self.recipe.renders_grayscale() }
    }

    /// Does the layer in focus develop a RAW's pixels? A manual layer develops
    /// a finished picture, as a baked source's develop does
    /// (`render::develop_layers`), so its Sharpening has no default of its own:
    /// shown as the RAW's 40 it would name a value nothing renders, and one
    /// touch would write it over the base layer's.
    pub(crate) fn layer_source_is_raw(&self) -> bool {
        !self.over_the_base() && self.source_is_raw()
    }

    /// Normal and the Workshop draw no layer row, so nothing there says which
    /// layer a slider or a step writes, or lets the user choose: what they
    /// change is the photographer's own, and goes to the MANUAL layer, whichever
    /// layer the card was left or saved on (owner's ruling 2026-12-21).
    ///
    /// Asked once per frame, for `sync_base_turns`' reason — a mode change, an
    /// open, a card switch, a version and an undo can each bring a card in on
    /// its base — and before each Workshop step. It is a spelling, not an edit:
    /// the head of the history is turned with the recipe, so there is no undo
    /// step and a redo stays. Not under a running job, whose landing indexes the
    /// focused mask list (`move_layers`); the frame after it lands asks again.
    pub(crate) fn keep_the_manual_layer_in_focus(&mut self) {
        if self.busy || self.mode.shell().draws_layer_row() || self.recipe.layer_focus() != LayerFocus::Base {
            return;
        }
        self.commit_pending_names();
        open_on_the_manual_layer(&mut self.recipe);
        open_on_the_manual_layer(&mut self.committed.recipe);
        self.reset_layer_ui();
    }

    /// The one state in which a mode without a layer row holds a card on its
    /// BASE layer: a job is running, so the card cannot be turned
    /// ([`Self::keep_the_manual_layer_in_focus`]). The controls that write a
    /// layer are off for as long — moved now, they would change the AI's look
    /// and not the photographer's own. (The Workshop runs no step while a job
    /// runs: `ws_start`.)
    pub(crate) fn held_on_the_base(&self) -> bool {
        self.busy && !self.mode.shell().draws_layer_row() && self.recipe.layer_focus() == LayerFocus::Base
    }

    /// Put the other layer of a two-layer card under the panels: one undo
    /// step, the same develop. Returns whether it did.
    pub(crate) fn switch_layer(&mut self) -> bool {
        let wait = tr(self.lang, "Wait for the running job to finish before switching between the manual layer and the base layer.");
        self.recipe.layer_focus() != LayerFocus::Single && self.move_layers(wait, EditRecipe::rotate_layers)
    }

    /// 「Edit on top of this look」: the card's develop becomes its base layer
    /// under an empty manual one. One undo step, and a change to save.
    pub(crate) fn edit_on_top(&mut self) -> bool {
        let wait = tr(self.lang, "Wait for the running job to finish first.");
        self.recipe.layer_focus() == LayerFocus::Single && self.move_layers(wait, EditRecipe::push_down)
    }

    /// One move between the layers, as its own undo step — or refused, out
    /// loud (`wait`), while a job runs: a segmentation, a mask refine and a people
    /// search each hold `busy` until they land, and each lands in the top
    /// level's mask list, which is about to be another layer's.
    ///
    /// The picture does not change, so the frame on the canvas stays right and
    /// no develop is asked for here. A develop in flight carries the recipe as
    /// it was spelled before: its landing asks for one more
    /// (`finish_redevelop_at`), and that one is of the live recipe.
    fn move_layers(&mut self, wait: &str, step: impl FnOnce(&mut EditRecipe)) -> bool {
        if self.busy {
            self.status = wait.into();
            self.toast(ToastKind::Error, wait);
            return false;
        }
        // A name still in its box belongs to the layer it was typed on, and an
        // edit still settling is a step of its own.
        self.commit_pending_names();
        self.commit_now();
        step(&mut self.recipe);
        self.reset_layer_ui();
        self.commit_now();
        true
    }

    /// The panels now edit ANOTHER layer: whatever names a mask, a part of one
    /// or a curve point by its place in the layer that left them goes. (What
    /// belongs to the card — the view, the retouch area, the AI's rationale —
    /// stays.) `resync_recipe_display`'s twin for a recipe that is still the
    /// same develop.
    pub(crate) fn reset_layer_ui(&mut self) {
        if self.end_mask_brush() {
            let t = tr(self.lang, "the mask-brush session ended — its unbaked strokes were discarded");
            self.toast(ToastKind::Error, t);
        }
        self.disarm_tools();
        self.mask_name_buf = None;
        self.curve_drag = None;
        self.sel_mask = None;
        self.sel_component = None;
        self.hover_mask = None;
        self.overlay_ref = None;
        self.overlay_stale = true;
    }

    /// The toolbar's Reset names what it resets — the layer in focus on a
    /// two-layer card — as (label, hover text).
    pub(crate) fn reset_words(&self, lang: Lang) -> (&'static str, &'static str) {
        match self.recipe.layer_focus() {
            LayerFocus::Single => (
                tr(lang, "Reset"),
                tr(lang, "Back to this photo's fresh-open look: sliders neutral on the camera's own default colour and tone, like the in-camera JPEG (one undo brings it back)"),
            ),
            LayerFocus::Manual => (
                tr(lang, "Reset manual layer"),
                tr(lang, "Takes every adjustment off the manual layer; the base layer stays as it is, and so do the crop, the grain and the other whole-photo settings (one undo brings it back)"),
            ),
            LayerFocus::Base => (
                tr(lang, "Reset base layer"),
                tr(lang, "Takes the base layer back to this photo's fresh-open look; the crop, the fill layers and the other whole-photo settings are cleared too. The manual layer still applies on top, and a turn of the photo stays (one undo brings it back)"),
            ),
        }
    }

    /// What the recipe's limits cut from a saved develop, one toast per kind
    /// of loss: the counts of masks, parts, curve points and text — of the
    /// restored develop, or (`cards`) of the saved variant cards — and, apart
    /// from them, a develop layer too many. A loss that was a layer alone must
    /// not read as "0 mask(s), 0 component(s)…".
    pub(crate) fn clamp_toasts(&mut self, lang: Lang, cards: bool, cut: &ClampSummary) {
        if !(ClampSummary { dropped_layers: 0, ..*cut }).is_empty() {
            let [n, m, c, s] =
                [cut.dropped_masks, cut.dropped_components, cut.truncated_curve_points, cut.truncated_string_bytes]
                    .map(|k| k.to_string());
            let counts: [(&str, &str); 4] = [("n", &n), ("m", &m), ("c", &c), ("s", &s)];
            let t = if cards {
                trf(lang, "recipe limits discarded {n} mask(s), {m} component(s), {c} curve point(s) and {s} string byte(s) from the saved variant cards — the saved file exceeds the app's caps", &counts)
            } else {
                trf(lang, "recipe limits discarded {n} mask(s), {m} component(s), {c} curve point(s) and {s} string byte(s) on restore — the saved file exceeds the app's caps", &counts)
            };
            self.toast(ToastKind::Error, t);
        }
        if cut.dropped_layers > 0 {
            let t = trf(
                lang,
                "{n} extra develop layer(s) in the saved file were dropped — a develop holds one base layer and one manual layer",
                &[("n", &cut.dropped_layers.to_string())],
            );
            self.toast(ToastKind::Error, t);
        }
    }
}

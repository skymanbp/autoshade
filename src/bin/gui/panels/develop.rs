//! Develop panel: sliders, sections, variant strip.

use crate::*;

// The section ● predicate and the table it reads (R25 P0) — see
// `develop_panel` and `dev_lens`.
use autoshade::advisor::catalogue::{family_is_active, CONTROL_FAMILIES};
use crate::panels::grade_wheel::{grade_wheel, GRADE_VIEWS};

/// The names in front of the Export fold's four dropdowns. `row_label` gives
/// each of them a cell as wide as the widest of the four, so the dropdowns
/// start on one x as well as ending on one.
fn export_row_names(lang: Lang) -> [&'static str; 4] {
    [tr(lang, "Destination"), tr(lang, "Format"), tr(lang, "Long edge"), tr(lang, "Colour space")]
}

/// The names in front of a mask's two dropdowns — one label cell for both.
fn mask_row_names(lang: Lang) -> [&'static str; 2] {
    [tr(lang, "Shapes"), tr(lang, "Range mask")]
}

impl AutoShadeApp {
    /// One labelled slider; double-click resets to `default` (the Lightroom
    /// gesture), hover + ↑/↓ nudges by a domain-appropriate step (Shift ×10 —
    /// LR's arrow grammar; ←/→ stay library navigation). Returns true if the
    /// value changed this frame. Callers pass an already-translated `label`.
    /// Whole-number domains (range ≥ 20: the ±100 family, 0..150, hue °) snap
    /// to integers while dragging, like Lightroom — the web UI already had to
    /// work around raw floats ("13.4849996…" overflowing its value box).
    pub(crate) fn slider(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        default: f32,
    ) -> bool {
        Self::slider_hinted(ui, lang, label, value, min, max, default, "")
    }

    /// [`slider`] plus ONE disclosure line at the head of its tooltip — for a
    /// control whose value is SHARED with another panel, where the tooltip is
    /// the only place that fact can be told. (`slider` returns `bool`, not a
    /// `Response`, so a caller cannot chain its own `on_hover_text`; a second
    /// tooltip on a wrapper rect would just stack two bubbles over one
    /// widget.) The brush radius is the case: one number behind the mask
    /// brush AND Fill / Heal / Stamp.
    #[allow(clippy::too_many_arguments)] // `slider` + the one extra tooltip line
    pub(crate) fn slider_hinted(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        default: f32,
        hint: &str,
    ) -> bool {
        let feel =
            if max - min >= 20.0 { SliderFeel::Int } else { SliderFeel::Frac };
        Self::slider_impl(ui, lang, label, value, min, max, default, feel, hint)
    }

    /// A COMPANION control's slider (`recipe::LR_COMPANION_DEFAULTS`, v1.5.0):
    /// it SHOWS what the engine renders — Lightroom's own default while the
    /// recipe holds no value — and writes back through
    /// `EditRecipe::set_resolved`, so a drag to 0 is a real 0 rather than
    /// "absent". The reset (double- or right-click) and a drag that lands on
    /// the default both return the control to absent, which renders the same
    /// and lets Lightroom keep its own default in the sidecar.
    #[allow(clippy::too_many_arguments)] // `slider_impl`'s track + the recipe and the control name
    pub(crate) fn companion_slider(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        recipe: &mut EditRecipe,
        name: &str,
        min: f32,
        max: f32,
        feel: SliderFeel,
    ) -> bool {
        let default = autoshade::recipe::LR_COMPANION_DEFAULTS
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(0.0, |(_, d)| *d);
        let mut shown = recipe.resolved(name);
        let changed = Self::slider_impl(ui, lang, label, &mut shown, min, max, default, feel, "");
        if changed {
            if shown == default {
                recipe.clear_resolved(name);
            } else {
                recipe.set_resolved(name, shown);
            }
        }
        changed
    }

    /// The Sharpening amount's slider (v1.6.0): a COMPANION whose default is
    /// Lightroom's own FOR THE KIND of source — 40 on a RAW negative, none on
    /// a baked raster — so `raw_source` (`AutoShadeApp::layer_source_is_raw`) picks
    /// the default it shows, resets to and returns to absent on. The value
    /// shown is the one the engine renders (`EditRecipe::capture_sharpening`);
    /// a drag to 0 on a RAW is a real 0, stated in the sidecar.
    pub(crate) fn sharpening_slider(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        recipe: &mut EditRecipe,
        raw_source: bool,
    ) -> bool {
        let default = if raw_source { autoshade::recipe::LR_RAW_SHARPENING } else { 0.0 };
        let mut shown = recipe.capture_sharpening(raw_source);
        let changed = Self::slider_impl(ui, lang, label, &mut shown, 0.0, 150.0, default, SliderFeel::Int, "");
        if changed {
            if shown == default {
                recipe.clear_resolved("sharpening");
            } else {
                recipe.set_resolved("sharpening", shown);
            }
        }
        changed
    }

    /// A 0..=1-stored fraction shown on Lightroom's 0..100 track (Amount,
    /// feathers, range tolerance): the panel used to mix "Amount 0.65" with
    /// "Shadows 40" in one column, which read as two unit systems. Storage
    /// stays the fraction (the XMP contract); only the display scales. The
    /// ×100 track crosses the ≥ 20 width rule above, so these snap to whole
    /// numbers exactly like LR's.
    pub(crate) fn slider_pct(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        value: &mut f32,
        max: f32,
        default: f32,
    ) -> bool {
        Self::slider_pct_hinted(ui, lang, label, value, max, default, "")
    }

    /// [`slider_pct`] plus ONE disclosure line at the head of its tooltip — the
    /// percent-track twin of [`slider_hinted`], same reason (the helpers return
    /// `bool`, so a caller cannot chain its own `on_hover_text`). For a fraction
    /// slider whose meaning cannot be read off its label: the AI 「Style」
    /// strength, which has to say what it leans on and that 0 means "ignore my
    /// habits" (R22 #16 — it was a bare `egui::Slider` carrying that sentence
    /// itself, which is exactly why it had no reset gesture and no ↑/↓ nudge).
    pub(crate) fn slider_pct_hinted(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        value: &mut f32,
        max: f32,
        default: f32,
        hint: &str,
    ) -> bool {
        let mut disp = *value * 100.0;
        let changed = Self::slider_hinted(
            ui,
            lang,
            label,
            &mut disp,
            0.0,
            max * 100.0,
            default * 100.0,
            hint,
        );
        if changed {
            *value = disp / 100.0;
        }
        changed
    }

    /// Sub-unit precision variant (Straighten °): the whole-number snap of the
    /// wide-range class would destroy 0.1° levelling on a ±45 track.
    pub(crate) fn slider_fine(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        default: f32,
    ) -> bool {
        Self::slider_impl(ui, lang, label, value, min, max, default, SliderFeel::Fine, "")
    }

    /// Log-scaled variant for values whose useful band is a small fraction of
    /// the range — Temp (K): 2000–50000 linear puts 4000–8000 K (where nearly
    /// every photo lives) on ~40 px of a 320 px track, making a routine 100 K
    /// nudge sub-pixel.
    pub(crate) fn slider_log(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        default: f32,
    ) -> bool {
        Self::slider_impl(ui, lang, label, value, min, max, default, SliderFeel::LogK, "")
    }

    #[allow(clippy::too_many_arguments)] // private impl detail shared by four thin public shapes
    pub(crate) fn slider_impl(
        ui: &mut egui::Ui,
        lang: Lang,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        default: f32,
        feel: SliderFeel,
        // Prepended to the shared tooltip; "" for every ordinary slider. See
        // `slider_hinted` — the ONE tooltip is the point, not two stacked.
        hint: &str,
    ) -> bool {
        let range = max - min;
        // (drag snap, ↑/↓ nudge, shown decimals) per feel class. Frac's snap
        // matches its 2 shown decimals exactly — egui's fixed_decimals ALSO
        // rounds the stored value (slider.rs), so a finer snap would silently
        // lose to the display rounding. The Frac NUDGE is floored at that
        // same 0.01 grid: a finer step (range < 1) rounds back onto the
        // current value below and the `next != *value` guard drops it —
        // ArrowDown on the 0–0.5 Feather was a permanent no-op (D13).
        // EV: 0.01-drag / 0.1-arrow. LogK's
        // nudge is ~1% of the current Kelvin (≈55 K at 5500) — a fixed step
        // would be sub-pixel at one end of a log track and huge at the other.
        let (snap, nudge, decimals) = match feel {
            SliderFeel::Int => (1.0, 1.0, 0usize),
            SliderFeel::Fine => (0.1, 0.1, 1),
            SliderFeel::Frac => (0.01, (range / 100.0).max(0.01), 2),
            SliderFeel::LogK => (1.0, ((*value).abs() * 0.01).max(1.0).round(), 0),
        };
        let grammar = tr(lang, "double-click / right-click resets · hover + ↑/↓ nudges (Shift ×10)");
        let tip = if hint.is_empty() {
            grammar.to_string()
        } else {
            format!("{hint}\n{grammar}")
        };
        // A slider SHOWS the number it was handed and changes it only when
        // the user moves it (2026-11-20). Not every number sits on the feel's
        // grid: a mask Temp an older build saved is restated on today's
        // scale (48 → 25.6, `EditRecipe::convert_legacy_mask_wb`), and the
        // guarded skin warmth ends at ±10.67. So the box prints such a number
        // with the decimals it needs (up to two — `25.6`, `10.67`, never a
        // rounded `26` or an `11` past the limit), and what a drag, a typed
        // number or a nudge hands back is the feel's grid inside the track
        // plus the track's two ends exactly. (A number OUTSIDE the track is
        // still brought to its nearer end by the box, as it always was.)
        let shown = *value;
        let text = move |v: f64| egui::emath::format_with_decimals_in_range(v, decimals..=decimals.max(2));
        let held = |v: f32| {
            let f = 10f32.powi(decimals as i32);
            ((v * f).round() / f).clamp(min, max)
        };
        // The rail itself runs between grid points: egui counts a rail's
        // steps from its START, so one that began at −10.67 would hand back
        // −9.67, −8.67 … and never reach its far end. A track that ends off
        // the grid gets the next grid point outward as its rail end, and
        // `held` brings the last step back to the track's own end. A track
        // that ends on the grid — every other one — is its own rail.
        let rail_end = |end: f32, outward: fn(f32) -> f32| {
            let step = snap as f32;
            let steps = end / step;
            if (steps - steps.round()).abs() < 1e-3 { end } else { outward(steps) * step }
        };
        let (rail_min, rail_max) = (rail_end(min, f32::floor), rail_end(max, f32::ceil));
        // The value box is egui's DragValue: a button that GROWS with its
        // text, so its width is budgeted at the widest text the track can
        // show (both ends, and the number it holds now) plus the button's
        // padding — the label then truncates into what is left, and a row
        // that fits at its default still fits at either end of a drag (the
        // 2026-09-15 「100」 that ran the panel 4 px wide every frame).
        let value_w = {
            let style = ui.style().drag_value_text_style.resolve(ui.style());
            let widest = ui.fonts(|f| {
                [min, max, shown]
                    .into_iter()
                    .map(|v| f.layout_no_wrap(text(f64::from(v)), style.clone(), egui::Color32::WHITE).size().x)
                    .fold(0.0f32, f32::max)
            });
            (widest + 2.0 * ui.spacing().button_padding.x).max(ui.spacing().interact_size.x)
        };
        // Lightroom / RapidRaw's slider (2026-10-13, user: 「UI 整体还是不够
        // 现代化」): the name on the left and the number on the right of one
        // line, a thin rail the full width of the column under them. egui's
        // stock row — rail, framed number, name trailing on the right — put
        // the eye on the number box and gave every rail a different length.
        // Both lines take exactly the column's width, so no label length can
        // widen the panel (R38's runaway came from a fixed rail beside one).
        // A vertical child, not a scope: a caller that lays the slider in a
        // row (the Style dial and its warning) gets the two lines as one item
        // of that row instead of the rail continuing the row.
        let scope = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.spacing_mut().interact_size.y = SLIDER_LINE_H;
            let full = ui.available_width();
            let head = ui.horizontal(|ui| {
                let name_w = (full - value_w - ui.spacing().item_spacing.x).max(0.0);
                let name = ui
                    .allocate_ui_with_layout(
                        egui::vec2(name_w, SLIDER_LINE_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(name_w);
                            ui.add(
                                egui::Label::new(label)
                                    .truncate()
                                    .sense(egui::Sense::click()),
                            )
                        },
                    )
                    .inner;
                // The number reads as text until it is touched: no frame at
                // rest, egui's own frame on hover / drag / typing.
                let number = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let w = &mut ui.visuals_mut().widgets.inactive;
                    w.weak_bg_fill = egui::Color32::TRANSPARENT;
                    w.bg_stroke = egui::Stroke::NONE;
                    // Hug the text so the digits end where the rail ends.
                    ui.spacing_mut().interact_size.x = 0.0;
                    // …and keep the line one text high: the button's stock
                    // 5 px vertical padding made it 28 px, pushing the rail
                    // a whole row away from its name.
                    ui.spacing_mut().button_padding = egui::vec2(SPACE_XS, 0.0);
                    let speed = if matches!(feel, SliderFeel::LogK) { (*value).abs() * 0.002 } else { range / 300.0 };
                    ui.add(
                        egui::DragValue::new(value)
                            .range(min..=max)
                            .speed(f64::from(speed).max(snap * 0.5))
                            .fixed_decimals(decimals)
                            .custom_formatter(move |v, _| text(v)),
                    )
                });
                (name, number.inner)
            });
            let (name, number) = head.inner;
            ui.spacing_mut().slider_width = full;
            // `SliderClamping::Edits`: egui's default (`Always`) puts the
            // number it is SHOWN through its own step and rounding on every
            // frame and writes the result back, so merely drawing a mask's
            // sliders turned a carried-over 25.6 into 26 and reported the
            // photo as edited. With `Edits` only what the user moves is
            // stepped and rounded.
            let rail = ui.add(
                egui::Slider::new(value, rail_min..=rail_max)
                    .logarithmic(matches!(feel, SliderFeel::LogK))
                    .clamping(egui::SliderClamping::Edits)
                    .step_by(snap)
                    .fixed_decimals(decimals)
                    .show_value(false),
            );
            if *value != shown {
                *value = held(*value);
            }
            paint_slider_knob(ui, &rail, *value, rail_min, rail_max, matches!(feel, SliderFeel::LogK));
            (name, number, rail)
        });
        let (name, number, rail) = scope.inner;
        let name = name.on_hover_text(&tip);
        let rail = rail.on_hover_text(&tip);
        // Double-click (the Lightroom gesture) or right-click resets, on the
        // rail or on the name — LR resets from either.
        if [&name, &rail].iter().any(|r| r.double_clicked() || r.secondary_clicked()) && *value != default {
            *value = default;
            return true;
        }
        // Changed is "the number is another one": a drag held against the
        // track's end hands back the end it already stood on.
        let mut changed = *value != shown;
        // The nudge is gated on "no widget owns the keyboard", so arrows typed
        // into a text field can never double-apply here.
        if (name.hovered() || rail.hovered() || number.hovered()) && ui.memory(|m| m.focused().is_none()) {
            let shift = ui.input(|i| i.modifiers.shift);
            let (up, down) = ui.input_mut(|i| {
                (
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                        || i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowUp),
                    i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                        || i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowDown),
                )
            });
            if up != down {
                let step = nudge * if shift { 10.0 } else { 1.0 };
                // Round to the class's shown decimals — direct assignment
                // bypasses egui's set_value rounding, and an inherited
                // 13.485 must nudge to 14, not to a hidden 14.485.
                let f = 10f32.powi(decimals as i32);
                let next = ((*value + if up { step } else { -step }) * f).round() / f;
                let next = next.clamp(min, max);
                if next != *value {
                    *value = next;
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn develop_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang; // Copy — never borrows self, safe inside egui closures.
        let mut changed = false;
        ui.add_space(SPACE_LG);
        panel_heading(ui, tr(lang, "Develop"), false, |_| {});
        // Which layer everything below edits (`layers.rs`), behind the same
        // mid-open gate as the sections: it moves the open photo's recipe.
        // Laid only where there is a row, so an ordinary photo's column is
        // exactly what it was.
        if let Some(row) = self.layer_row() {
            ui.add_enabled_ui(!self.open_in_flight, |ui| self.layer_row_ui(ui, row));
        }
        // OUTSIDE the editable gate below, deliberately (#4 review point): the
        // histogram is a READOUT. Its only interaction is the pair of clipping
        // triangles, whose click reaches `toggle_clipping` — that writes
        // `show_clipping` + the overlay texture and, on a fresh open with no
        // retained frame, `dirty`. None of those is EDIT state: no recipe field
        // is read into a widget or written back, so the L15-2 input-loss class
        // (edit photo A's sliders while B lands) cannot arise here. The worst
        // mid-open outcome is one preview build whose frame `finish_redevelop`
        // then discards by its base+recipe identity check. Greying the tone
        // readout during every open would be the bigger regression.
        self.histogram_ui(ui);
        ui.add_space(SPACE_SM);

        // Mid-open (decode in flight) these controls would edit the STASHED
        // photo A while B lands and replaces the whole recipe — silent input
        // loss (L15-2). Busy alone must NOT gate here: a 600 s analyze keeps
        // the panel live; only the open transition freezes it.
        // The AI area carries its OWN copy of this gate (panels/ai.rs) — it
        // used to ride inside this closure as `dev_ai`.
        let editable = !self.open_in_flight;
        ui.add_enabled_ui(editable, |ui| {
        // Lightroom-style grouping: a wall of 16 sliders scans terribly; four
        // titled sections (tone open, the rest by activity) scan at a glance.
        // A section whose values are non-neutral shows a ● so a collapsed
        // active adjustment is never invisible. Flags are snapshot up front —
        // Copy bools, so no borrow spans the section closures (E0500).
        //
        // The section predicates are DERIVED from the control registry's families
        // (R25 P0): each was a hand-written field tuple that had to be widened
        // by hand whenever its section gained a control, and R22 #16 had
        // already found four of them one field short. `family_is_active` reads
        // the same table the AI's tool plan is built from, so a control that
        // joins a family joins its dot.
        let (
            presence_active,
            detail_active,
            hsl_active,
            grade_active,
            curves_active,
            effects_active,
            calibration_active,
            transform_active,
            hdr_active,
        ) = {
            let r = &self.recipe;
            let fam = |name: &str| {
                CONTROL_FAMILIES
                    .iter()
                    .find(|f| f.name == name)
                    .is_some_and(|f| family_is_active(f, r))
            };
            (
                fam("presence"),
                // R25 B3: the Detail section holds BOTH halves — the two
                // sliders the AI plans with and the eight carried shaping
                // axes — so its ● is the OR of the two families. They are
                // separate families because one is AI-visible and one is not
                // (see `CONTROL_FAMILIES`), not because the panel splits them.
                fam("detail") || fam("detail_effects"),
                // v1.5.0: the Color Mixer section holds Lightroom's whole
                // mixer — the colour bands, the B&W treatment that replaces
                // them and the point colours — so its ● is the OR of the
                // three families, for the Detail section's reason above.
                fam("hsl") || fam("black_white") || fam("point_color"),
                fam("color_grade"),
                // v1.5.0: the Curves section holds the point curves AND the
                // parametric curve — two families for Detail's reason (one is
                // AI-visible, one is not), one section, so one ● for both.
                fam("curves") || fam("parametric"),
                // R25 B2 made `effects` the first family with no AI-visible
                // member; it is planned with since 2026-10-21, and either
                // way the section's ● comes from the same table.
                fam("effects"),
                fam("calibration"),
                // v1.5.0 F6: the Transform section's own family. It has no
                // AI-visible member either, so like `effects` it exists in the
                // table for exactly this.
                fam("transform"),
                // v1.5.0 F8: likewise — the `hdr` family exists for this ●.
                fam("hdr"),
            )
        };
        changed |= self.dev_tone_wb(ui);
        changed |= self.dev_presence(ui, presence_active);
        changed |= self.dev_curves(ui, curves_active);
        changed |= self.dev_hsl(ui, hsl_active);
        changed |= self.dev_grading(ui, grade_active);
        // v1.5.0: Lightroom's Calibration panel, which Lightroom lists last
        // and this panel closes the colour group with — it is a colour
        // control, and #14b groups by kind.
        changed |= self.dev_calibration(ui, calibration_active);
        changed |= self.dev_detail(ui, detail_active);
        changed |= self.dev_effects(ui, effects_active);
        changed |= self.dev_lens_blur(ui);
        changed |= self.dev_lens(ui);
        // In Lightroom's own panel order (Transform follows Lens Corrections).
        // R25 B4 drew this section read-only because nothing here moved a pixel;
        // v1.5.0 F6 renders all of it, so the sliders are real and only the
        // Upright solver's own bookkeeping is still carried verbatim.
        changed |= self.dev_transform(ui, transform_active);
        changed |= self.dev_crop(ui);
        changed |= self.dev_masks(ui);
        changed |= self.dev_versions(ui);
        // v1.5.0 Track S. Not a develop control at all — a verb that makes a
        // new negative out of several frames — and it sits here, after the
        // version history and before the rendition/delivery pair, for that
        // reason: it belongs to the PHOTOGRAPH's identity, which is what the
        // sections above it are about, rather than to the file that leaves.
        self.dev_stack(ui);
        // v1.5.0 F8, beside Export and not beside Tone: what this section
        // governs is the file that leaves the program. The rendition is the
        // develop's LAST stage (`render::hdr`), and every control in it is
        // about the mapping into SDR rather than about the photograph.
        changed |= self.dev_hdr(ui, hdr_active);
        changed |= self.dev_export(ui);
        });

        if changed {
            self.recipe.clamp();
            self.dirty = true;
        }
    }

    /// The variant strip (版本条): one card per rendition — 原片 / AI 生成 /
    /// 反推 — with a live developed thumbnail. Click a card to switch (lossless;
    /// each variant keeps its own base + recipe), × to drop one. This is the
    /// selector that makes an AI develop a first-class, non-reverting version.
    pub(crate) fn variant_strip(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let accent = self.theme.colors().accent_text; // Copy — safe in closures
        // ONE deferred action for the whole strip (R24-5): the five separate
        // `Option`s this replaced were dispatched by an `else if` chain whose
        // exclusivity was a property of the chain; a single value makes it a
        // property of the TYPE, and it is the same value the edit-state list
        // hands to the same owner. Last writer wins where the chain had a
        // fixed priority — reachable only if two widgets were clicked in one
        // frame, which one pointer cannot do.
        let mut act: Option<VariantAction> = None;
        let busy = self.busy; // Copy — read before the card closures borrow self
        // The card column is centered by an EXPLICIT top pad, not by
        // cross-align: Align::Center positioned the row before its content
        // grew — egui seeds a horizontal row at interact_size.y, centered
        // that 26 px stub in the panel, and the 84 px column then grew
        // downward from it (37 px of air above, 21 px of column OVERFLOW
        // below the panel; R14 user report). The column height is knowable
        // up front — thumb + item gap + label row (egui rows are at least
        // interact_size.y tall) — so the pad is exact and the geometry test
        // asserts the air above equals the air below.
        // Named STRIP_ to stay clear of model.rs's gallery THUMB_H (40.0),
        // which this local used to SHADOW inside variant_strip — one glob
        // import away from a silent geometry swap in either direction.
        const STRIP_THUMB_H: f32 = 52.0;
        let card_h = STRIP_THUMB_H + ui.spacing().item_spacing.y + ui.spacing().interact_size.y;
        #[cfg(test)]
        {
            self.strip_row_rect = Some(ui.max_rect());
            self.strip_card_actions.clear();
        }
        ui.add_space(((ui.available_height() - card_h) / 2.0).max(0.0));
        // LAYOUT INVARIANT (probed, R14+R15): egui places the scroll area
        // centered by its 26 px DECLARED seed against the row's height at
        // placement time, then grows content DOWNWARD — (current−26)/2 of
        // offset. Keeping every child before the scroll area at ZERO height
        // (pure horizontal spacing) pins that offset at exactly 0, which the
        // geometry test asserts. (Every cross-align variant re-broke it,
        // measured 37/29/11.8 px — all equal to (row_height−26)/2.) The
        // title and divider therefore do not participate in layout at all
        // (R16): they are PAINTED at rects computed from the same knowns as
        // the pad — the one way to center them on the card column without
        // re-breaking the row.
        let row_top = ui.cursor().top();
        let strip_left = ui.max_rect().left();
        let title_galley = ui.painter().layout_no_wrap(
            tr(lang, "Variants").to_owned(),
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().strong_text_color(),
        );
        let title_w = title_galley.size().x;
        let title_pos = egui::pos2(
            strip_left + SPACE_SM,
            row_top + (card_h - title_galley.size().y) / 2.0,
        );
        #[cfg(test)]
        {
            self.strip_title_rect =
                Some(egui::Rect::from_min_size(title_pos, title_galley.size()));
        }
        ui.painter().galley(title_pos, title_galley, ui.visuals().strong_text_color());
        // The divider, at full card height — the stock separator filled the
        // 26 px seed, a stub over the card's top third.
        let sep_x = strip_left + SPACE_SM + title_w + SPACE_SM + 3.0;
        ui.painter().vline(
            sep_x,
            egui::Rangef::new(row_top, row_top + card_h),
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        ui.horizontal(|ui| {
            // Horizontal footprint of the PAINTED title + divider: width
            // only, zero height (the invariant above).
            ui.add_space(SPACE_SM + title_w + SPACE_SM + 6.0 + SPACE_SM);
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal(|ui| {
                    for i in 0..self.variants.len() {
                        let active = i == self.active;
                        let kind = self.variants[i].kind;
                        ui.vertical(|ui| {
                            // Developed thumbnail (or a placeholder until the
                            // variant has been developed once).
                            let resp = if let Some(t) = &self.variants[i].thumb {
                                let s = t.size_vec2();
                                let h = STRIP_THUMB_H;
                                let w = (s.x / s.y.max(1.0) * h).clamp(30.0, 104.0);
                                let (rect, resp) =
                                    ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
                                let uv = egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                );
                                // Card chrome tokens (L15-1): the glow is
                                // the chrome accent at low alpha and its
                                // radius is DERIVED — the literal
                                // 0xc9a14a/7.0 copy silently detached from
                                // any theme change.
                                const CARD_RADIUS: f32 = 4.0;
                                const GLOW_EXPAND: f32 = 3.0;
                                let ring = self.theme.colors().accent_fill;
                                if active {
                                    ui.painter().rect_filled(
                                        rect.expand(GLOW_EXPAND),
                                        CARD_RADIUS + GLOW_EXPAND,
                                        egui::Color32::from_rgba_unmultiplied(
                                            ring.r(),
                                            ring.g(),
                                            ring.b(),
                                            46,
                                        ),
                                    );
                                }
                                ui.painter().image(t.id(), rect, uv, egui::Color32::WHITE);
                                if active {
                                    ui.painter().rect_stroke(
                                        rect,
                                        CARD_RADIUS,
                                        egui::Stroke::new(2.0, ring),
                                    );
                                }
                                resp
                            } else {
                                ui.add_sized([64.0, STRIP_THUMB_H], egui::Button::new("…"))
                            };
                            if resp
                                .on_hover_text(tr(
                                    lang,
                                    "Click to switch to this variant (lossless); Ctrl+S saves every card for this photo",
                                ))
                                .clicked()
                            {
                                act = Some(VariantAction::Switch(i));
                            }
                            ui.horizontal(|ui| {
                                let label = egui::RichText::new(tr(lang, kind.label())).small();
                                let label = ui.label(if active { label.strong().color(accent) } else { label });
                                // The immutability rule, said where the card
                                // is (2026-09-13): a ✨ card never takes an
                                // edit — the first one continues on a new ✎
                                // card — so the label says so before the
                                // user wonders where their slider went.
                                if kind == VariantKind::Generated {
                                    label.on_hover_text(tr(
                                        lang,
                                        "A generated image stays as generated: the first edit here continues on a new ✎ Edited AI image card",
                                    ));
                                } else if kind == VariantKind::Stacked {
                                    // The ▦ card (v1.5.0): what it is and what
                                    // a .xmp from it can carry, said where the
                                    // card is.
                                    label.on_hover_text(tr(
                                        lang,
                                        "Several frames of this scene merged into their own master: develop it like the ▣ card, reverse-fit and reimagine read it as the negative while it exists; a .xmp from it carries the sliders only — the merged pixels live in the master beside it",
                                    ));
                                } else if kind == VariantKind::Denoised {
                                    // The ◈ card (2026-09-15): what it is and
                                    // what a .xmp from it can carry, said where
                                    // the card is.
                                    label.on_hover_text(tr(
                                        lang,
                                        "The negative AI-denoised into its own master: develop it like the ▣ card, reverse-fit and reimagine read it as the negative while it exists; a .xmp from it carries the sliders only — run Lightroom's own Denoise there",
                                    ));
                                }
                                // The card's NAME (R24-3), which until now
                                // had a persistence path (variants.json,
                                // R24-2) and no producer. The ACTIVE card
                                // edits it in place — the version rows'
                                // discipline, keyed by the card's own id so a
                                // background push or delete cannot land the
                                // text on a different card; a background card
                                // only DISPLAYS the name it has (offering a
                                // 「Name…」 placeholder on every card would
                                // widen the whole strip for an affordance
                                // that acts on one of them).
                                let card_id = self.variants[i].id.clone();
                                let named = self.variants[i].name.clone();
                                let editing = active
                                    && self.variant_name_buf.as_ref().is_some_and(|(p, id, ..)| {
                                        *id == card_id
                                            && Some(p.as_path()) == self.src_path.as_deref()
                                    });
                                if editing {
                                    let resp = {
                                        let buf =
                                            &mut self.variant_name_buf.as_mut().expect("checked just above").3;
                                        ui.add(
                                            // Keyed by the CARD's id, like
                                            // the buffer: an index key made
                                            // egui hand the box a new
                                            // identity (and drop the caret)
                                            // the moment an async push
                                            // renumbered the strip.
                                            egui::TextEdit::singleline(buf)
                                                .id(ui.make_persistent_id((
                                                    "variant_name",
                                                    card_id.as_str(),
                                                )))
                                                .margin(field_margin(ui))
                                                .desired_width(90.0)
                                                .hint_text(tr(lang, "Name")),
                                        )
                                    };
                                    // The +1 boundary: this box's own
                                    // lost-focus commit (Enter counts as
                                    // losing focus in egui), and the frame it
                                    // appears in has to claim the caret — the
                                    // click that opened it landed on the
                                    // label that used to be here.
                                    #[cfg(test)]
                                    {
                                        self.strip_name_rect = Some(resp.rect);
                                    }
                                    if resp.lost_focus() {
                                        self.commit_variant_name_buf();
                                        self.variant_name_buf = None;
                                    } else if !resp.has_focus() {
                                        resp.request_focus();
                                    }
                                } else if active {
                                    let shown = match &named {
                                        Some(n) => egui::RichText::new(format!("「{n}」")).small(),
                                        None => egui::RichText::new(tr(lang, "Name…").to_string())
                                            .small()
                                            .weak(),
                                    };
                                    let resp = ui
                                        .add(egui::Label::new(shown).sense(egui::Sense::click()))
                                        .on_hover_text(tr(lang, "Name this variant"));
                                    #[cfg(test)]
                                    {
                                        self.strip_name_rect = Some(resp.rect);
                                    }
                                    if resp.clicked() {
                                        act = Some(VariantAction::Rename(card_id.clone()));
                                    }
                                } else if let Some(n) = &named {
                                    steady_note(ui, format!("「{n}」"));
                                }
                                if let Some(a) = self.variant_card_buttons(ui, i, active, busy) {
                                    act = Some(a);
                                }
                            });
                            #[cfg(test)]
                            if i == 0 {
                                self.strip_card_rect = Some(ui.min_rect());
                            }
                        });
                        ui.add_space(SPACE_MD);
                    }
                });
            });
        });
        if let Some(a) = act {
            self.dispatch_variant_action(a, ui.ctx());
        }
    }

    /// The card's ACTION buttons — ＋ archive, ▣ apply-to-Original, ✕ delete
    /// — on the strip's card (R24-5). The strip is the one home of the cards
    /// since 2026-11-18: the Versions section's copy of this list repeated it
    /// and is gone.
    ///
    /// Returns the deferred action; the caller performs it through
    /// `dispatch_variant_action` after the layout closure has released `self`.
    pub(crate) fn variant_card_buttons(
        &mut self,
        ui: &mut egui::Ui,
        i: usize,
        active: bool,
        busy: bool,
    ) -> Option<VariantAction> {
        let lang = self.lang;
        let kind = self.variants[i].kind;
        // The base negative is the one card nothing replaces: never dropped,
        // never the target of its own 「apply to Original」. Asked of the one
        // owner of that choice, not of the kind — a strip that kept a card
        // whose word was lost holds a second Original-kind card, and that one
        // must stay deletable (`repair_lost_card_kinds`, case (c)).
        let is_base = self.original_index() == Some(i);
        let mut act: Option<VariantAction> = None;
        // Which glyphs this card actually laid out — a test seam.
        #[cfg(test)]
        let mut drawn: Vec<&str> = Vec::new();
        // R24-2 (user decision ②, in place of save-as-you-go snapshots): a
        // one-click archive entry point ON the card whose develop it
        // snapshots. Active card only — the button acts on the LIVE canvas,
        // and offering it on a background card would promise a snapshot of
        // something else. A row-height glyph square in the existing label row
        // (R38): the row is already interact_size.y tall, so the strip's
        // card-height arithmetic (and its geometry test) is untouched.
        // Inert (visibly, not silently) while a photo is still opening — the
        // canvas then still holds the OUTGOING photo's develop, and the
        // snapshot would land it in the incoming photo's store. Same rule the
        // Versions section applies to its own copy.
        if active {
            #[cfg(test)]
            drawn.push("＋");
            if glyph(ui, !busy, "＋")
                // The Versions section's 「＋ Save as version」 says the same
                // sentence: one action, one key.
                .on_hover_text(tr(lang, "Save this variant's current adjustments as a numbered version. Ctrl+S saves the whole photo."))
                .clicked()
            {
                act = Some(VariantAction::SaveVersion);
            }
        }
        // R24-3 (#7) 「apply to Original」, on the ACTIVE card for the same
        // reason ＋ is: it copies the LIVE canvas. Two concepts the hover keeps
        // apart — it overwrites the ▣ Original CARD's develop parameters (its
        // pixels stay, this card stays), and Ctrl+S is what afterwards makes
        // that card's develop the photo's SAVED develop.
        // A pixel-state card shows the button DISABLED with the reason rather
        // than hiding it (the R24-2 save_version judgement, same remedy): its
        // look is in its raster, so there is nothing parametric to copy.
        // Hidden entirely when this card IS the negative, or when the strip
        // has no Original card to apply onto.
        if active && !is_base && self.original_index().is_some() {
            let can = kind.is_source_based();
            let hover = if can {
                tr(lang, "Copy this variant's develop onto the ▣ Original card — its baked pixels and this card both stay. One Ctrl+Z undoes it; Ctrl+S then saves it as this photo's develop")
            } else if kind == VariantKind::Edited {
                tr(lang, "This ✎ card's develop is tuned over AI-generated pixels — on the ▣ Original card those sliders would land on the source frame; run 「Reverse-fit」 on the ✨ card first")
            } else {
                tr(lang, "A generated variant's look lives in its pixels — there are no develop parameters to copy onto the ▣ Original card; run 「Reverse-fit」 first")
            };
            let resp = glyph(ui, can && !busy, "▣").on_hover_text(hover);
            #[cfg(test)]
            {
                drawn.push(if can && !busy { "▣" } else { "▣(off)" });
                self.strip_apply = Some((resp.rect, can && !busy));
            }
            if resp.clicked() {
                act = Some(VariantAction::Apply(i));
            }
        }
        // Any card except the base negative can be dropped.
        // ✕ — the ONE close/cancel glyph app-wide (the old bare × was the
        // fourth variant of it). ARMED (R24-4): the first click asks, the
        // second deletes — the button says which, because a deleted card
        // cannot be brought back (unlike a version, whose number the registry
        // keeps burned rather than the card recoverable).
        let armed = self.variant_delete_confirm == Some(i);
        let droppable = self.variants.len() > 1 && !is_base;
        if droppable
            && glyph(ui, true, if armed { "✕?" } else { "✕" })
                .on_hover_text(if armed {
                    tr(lang, "Click again to delete this variant — it cannot be brought back (Ctrl+Z does not cross variants)")
                } else {
                    tr(lang, "Delete this variant")
                })
                .clicked()
        {
            act = Some(VariantAction::Delete(i));
        }
        #[cfg(test)]
        {
            if droppable {
                drawn.push(if armed { "✕?" } else { "✕" });
            }
            self.strip_card_actions.push(format!("{i}:{}", drawn.join("")));
        }
        act
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_tone_wb(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang;
        let mut changed = false;

        // DERIVED from the registry like the five section dots in
        // `develop_panel` (R25 P8 closed the last two hand-written ones). This
        // section holds BOTH the tone family and the white-balance one — the
        // panel groups them, the registry does not — so its ● is the OR, the
        // same shape the Detail and Lens sections already use for their own
        // pairs.
        let tone_active = CONTROL_FAMILIES
            .iter()
            .filter(|f| f.name == "tone" || f.name == "white_balance")
            .any(|f| family_is_active(f, &self.recipe));

        // #14b: the FIRST of the panel's group captions (its air is its own:
        // `headings::group_caption`). The two existing group
        // fences (before Detail, before Local Masks) marked boundaries without
        // ever saying what they divided; the five groups the panel actually has
        // are AI (its own panel above) → tone & colour → detail & lens → local
        // & pixel → versions & export. Captions only: no section moved, no
        // fence rhythm changed.
        group_caption(ui, tr(lang, "Tone & Colour"));
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Tone & WB"), tone_active))
            .id_salt("sec_tone")
            .default_open(true)
            , |ui| {
                // The checkbox on its own line and the eyedropper under it, at
                // EVERY width (2026-11-17). The pair is 351 px, so at the
                // 320 px default the eyedropper already stood under the
                // checkbox — R38 wrapped the row, because a plain `horizontal`
                // widened the panel by 64 px. But a wrapped row un-wraps: near
                // the panel's widest the button jumped up beside the checkbox
                // and every row below rose 32 px under the user's drag. Two
                // rows that never trade places are the same picture as before
                // at the default, and still at any other width.
                {
                    // A nonzero tint IS a WB edit (recipes saved before the
                    // uncheck-zeroes-tint fix can carry one with no Temp) —
                    // showing "off = as-shot" over an active tint, with its
                    // slider disabled, was a lie with no way out.
                    let mut custom_wb =
                        self.recipe.temperature_k.is_some() || self.recipe.tint != 0.0;
                    if check(ui, &mut custom_wb, tr(lang, "Custom white balance (off = as-shot)")).changed() {
                        // Arm AT the as-shot anchor when stamped: checking
                        // the box must not shift the image — the slider then
                        // starts from the camera's real Kelvin, not 5500.
                        self.recipe.temperature_k =
                            if custom_wb { Some(self.recipe.as_shot_k.unwrap_or(5500.0)) } else { None };
                        if !custom_wb {
                            // "As-shot" is the WHOLE white balance: a custom
                            // Tint surviving the un-check kept a WB edit
                            // active behind a label claiming there was none.
                            self.recipe.tint = 0.0;
                        }
                        changed = true;
                    }
                }
                ui.horizontal(|ui| {
                    // One cell of the two-column grid (2026-09-27).
                    let cell = columns(ui, 2);
                    let label = if self.wb_picking { tr(lang, "💧 Click in image…") } else { tr(lang, "💧 Eyedropper") };
                    if action_in(ui, cell, true, label)
                        .on_hover_text(tr(lang,
                            "Click a spot in the image that should be neutral grey/white to auto-solve Temp/Tint (same forward model as the engine). Click again to cancel.",
                        ))
                        .clicked()
                    {
                        let on = !self.wb_picking;
                        self.disarm_tools();
                        self.wb_picking = on;
                        if on {
                            self.status = tr(lang, "WB eyedropper: click a spot that should be neutral grey/white").into();
                        }
                    }
                });
                if let (Some(k), Some(t)) = (self.recipe.as_shot_k, self.recipe.as_shot_tint) {
                    // The camera's own WB in absolute terms — the reference
                    // the Temp slider is anchored on for this photo. BOTH
                    // halves required: the era pin (anchor 5500, tint None)
                    // knows the anchor but NOT the camera, and showing it as
                    // "as shot" would be a false claim.
                    ui.weak(trf(
                        lang,
                        "as shot ≈ {k} K · tint {t}",
                        &[("k", &format!("{k:.0}")), ("t", &format!("{t:+.0}"))],
                    ));
                }
                // Double-click reset lands on the as-shot Kelvin when stamped
                // (the honest "no shift" position), 5500 for legacy recipes.
                let anchor_k = self.recipe.as_shot_k.unwrap_or(5500.0);
                if let Some(mut k) = self.recipe.temperature_k
                    && Self::slider_log(ui, lang, tr(lang, "Temp (K)"), &mut k, 2000.0, 50000.0, anchor_k)
                {
                    self.recipe.temperature_k = Some(k);
                    changed = true;
                }
                let custom_wb = self.recipe.temperature_k.is_some() || self.recipe.tint != 0.0;
                let r = &mut self.recipe;
                // Tint is HALF of the white balance: editable only under
                // Custom WB, or a tint move silently contradicted the
                // checkbox's "off = as-shot" promise. A legacy tint-only
                // recipe counts as Custom (see the checkbox above) so its
                // slider stays reachable.
                ui.add_enabled_ui(custom_wb, |ui| {
                    changed |= Self::slider(ui, lang, tr(lang, "Tint"), &mut r.tint, -150.0, 150.0, 0.0);
                });
                changed |= Self::slider(ui, lang, tr(lang, "Exposure"), &mut r.exposure_ev, -5.0, 5.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Contrast"), &mut r.contrast, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Highlights"), &mut r.highlights, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Shadows"), &mut r.shadows, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Whites"), &mut r.whites, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Blacks"), &mut r.blacks, -100.0, 100.0, 0.0);
            });
        changed
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_presence(&mut self, ui: &mut egui::Ui, presence_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;

        // LR-Basic order (UX batch): Presence sits directly under Tone & WB —
        // the two halves of Lightroom's Basic panel — then Curves, then the
        // two colour sections; Detail moved BELOW them so colour work isn't
        // interrupted by sharpening. add_space fences each header so the ten
        // sections read as groups, not one undivided list.
        ui.add_space(SPACE_MD);
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Presence"), presence_active))
            .id_salt("sec_presence")
            .default_open(true)
            , |ui| {
                let r = &mut self.recipe;
                // Lightroom's Basic-panel order inside Presence is Texture →
                // Clarity → Dehaze, and the engine runs them in that order too
                // (R25 B2 put the global texture stage between clarity and
                // saturation). The label reuses the existing per-mask
                // 「Texture / 纹理」 entry — same operator, same word.
                changed |= Self::slider(ui, lang, tr(lang, "Texture"), &mut r.texture, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Clarity"), &mut r.clarity, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Dehaze"), &mut r.dehaze, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Vibrance"), &mut r.vibrance, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Saturation"), &mut r.saturation, -100.0, 100.0, 0.0);
            });
        changed
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_curves(&mut self, ui: &mut egui::Ui, curves_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;

        ui.add_space(SPACE_MD);
        // --- 曲线: master + RGB tone curves (engine + XMP already apply them,
        // this is purely the editing surface — Lightroom's panel order) --------
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Curves"), curves_active))
            .id_salt("sec_curves")
            .default_open(false)
            , |ui| {
                changed |= self.curve_editor(ui);
                changed |= Self::parametric_curve(ui, lang, &mut self.recipe);
            });
        changed
    }

    /// Lightroom's parametric tone curve (v1.5.0), under the point curve in
    /// the order the engine composes them (`render::build_tone_lut`: the point
    /// curve bends what these regions made). The four regions in the panel's
    /// top-down order, then the three splits — each bounded by its neighbours,
    /// the way Lightroom's own split handles stop short of each other, so a
    /// drag can never cross two splits and the sliders always show the layout
    /// the curve renders (`EditRecipe::parametric_splits`).
    fn parametric_curve(ui: &mut egui::Ui, lang: Lang, r: &mut EditRecipe) -> bool {
        use autoshade::recipe::{PARAMETRIC_SPLITS, PARAMETRIC_SPLIT_GAP};
        sub_caption(ui, tr(lang, "Parametric curve"));
        let mut changed = false;
        changed |= Self::slider(ui, lang, tr(lang, "Highlights"), &mut r.param_highlights, -100.0, 100.0, 0.0);
        changed |= Self::slider(ui, lang, tr(lang, "Lights"), &mut r.param_lights, -100.0, 100.0, 0.0);
        changed |= Self::slider(ui, lang, tr(lang, "Darks"), &mut r.param_darks, -100.0, 100.0, 0.0);
        changed |= Self::slider(ui, lang, tr(lang, "Shadows"), &mut r.param_shadows, -100.0, 100.0, 0.0);
        let gap = PARAMETRIC_SPLIT_GAP;
        let mut splits = r.parametric_splits();
        let mut moved = false;
        let labels = [tr(lang, "Shadow split"), tr(lang, "Midtone split"), tr(lang, "Highlight split")];
        for (i, label) in labels.into_iter().enumerate() {
            let lo = if i == 0 { gap } else { splits[i - 1] + gap };
            let hi = if i == 2 { 100.0 - gap } else { splits[i + 1] - gap };
            // The reset lands inside the room the neighbours leave: a reset
            // must not cross them either (`slider_impl` resets unclamped).
            let reset = PARAMETRIC_SPLITS[i].clamp(lo, hi);
            // Whole numbers whatever the room: the sidecar writes integers,
            // and a narrow range would otherwise pick the fractional feel.
            moved |= Self::slider_impl(ui, lang, label, &mut splits[i], lo, hi, reset, SliderFeel::Int, "");
        }
        if moved {
            r.param_shadow_split = splits[0];
            r.param_midtone_split = splits[1];
            r.param_highlight_split = splits[2];
        }
        changed || moved
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    ///
    /// v1.5.0: the section is Lightroom's WHOLE Color Mixer. The Black & White
    /// switch swaps the colour bands for the grey mix, because the render runs
    /// one or the other (`render::apply_gray_mix` in the colour mixer's place,
    /// as in Lightroom) and showing both would be eight sliders that move no
    /// pixel; the point colours follow the mixer ([`Self::point_color_rows`]).
    fn dev_hsl(&mut self, ui: &mut egui::Ui, hsl_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;
        ui.add_space(SPACE_MD);
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Color Mixer (HSL)"), hsl_active))
            .id_salt("sec_hsl")
            .default_open(false)
            , |ui| {
                changed |= check(ui, &mut self.recipe.convert_to_grayscale, tr(lang, "Black & White"))
                    .changed();
                // What the CANVAS does, not what the checkbox says (v1.5.0 F7):
                // a monochrome creative profile develops the photograph to grey
                // with the photographer's own switch still off, and a panel
                // offering the colour mixer over a grey canvas is a row of
                // sliders that move numbers and no pixels. `render::apply_develop`
                // asks the same question the same way.
                let mono = self.recipe.renders_grayscale();
                // LR's mixer layout: pick ONE property (Hue / Saturation /
                // Luminance) and see all 8 bands at once. The old band picker
                // showed one band at a time — every other band's state was
                // invisible, the opposite of what a mixer is for. The B&W
                // mixer has ONE property (how light each colour turns), so it
                // has no tabs — its caption stands where they do.
                ui.horizontal(|ui| {
                    if mono {
                        steady_note(ui, tr(lang, "B&W mix"));
                    } else {
                        for (i, name) in ["Hue", "Saturation", "Luminance"].iter().enumerate() {
                            if ui.selectable_label(self.hsl_tab == i, tr(lang, name)).clicked() {
                                self.hsl_tab = i;
                            }
                        }
                    }
                    // R38: a glyph square — the same reset in every mixer row;
                    // as a text button it ran the HSL tab row to 318 px at the
                    // 320 px default and widened the auto-fitting panel.
                    if glyph(ui, true, "↺").on_hover_text(tr(lang, "Reset all")).clicked() {
                        if mono {
                            for b in 0..HSL_BANDS.len() {
                                if let Some(v) = self.recipe.gray_mixer_mut(b) {
                                    *v = 0.0;
                                }
                            }
                        } else {
                            self.recipe.hsl = Hsl::default();
                        }
                        changed = true;
                    }
                });
                let tab = self.hsl_tab;
                for (b, name) in HSL_BANDS.iter().enumerate() {
                    // ONE row shape for both mixers: same band, same swatch,
                    // same ±100 track — only the number behind it changes.
                    let v = match (mono, tab) {
                        (true, _) => match self.recipe.gray_mixer_mut(b) {
                            Some(v) => v,
                            None => continue,
                        },
                        (false, 0) => &mut self.recipe.hsl.hue[b],
                        (false, 1) => &mut self.recipe.hsl.saturation[b],
                        (false, _) => &mut self.recipe.hsl.luminance[b],
                    };
                    ui.horizontal(|ui| {
                        // Band swatch so rows scan like LR's mixer.
                        let (rect, _) = ui
                            .allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, HSL_SWATCH[b]);
                        changed |= Self::slider(ui, lang, tr(lang, name), v, -100.0, 100.0, 0.0);
                    });
                }
                changed |= self.point_color_rows(ui);
            });
        changed
    }

    /// Lightroom's Point Color (v1.5.0), under the mixer as in Lightroom: the
    /// 💧 that arms the canvas eyedropper (`canvas::handle_point_color_pick`
    /// makes the swatch), then one block per swatch — the colour it was
    /// sampled from, its three shifts and its Range.
    ///
    /// Disabled under Black & White, where `apply_gray_mix` runs in the
    /// mixer's place and a swatch has no colour left to move.
    ///
    /// The Range slider goes through [`autoshade::recipe::PointColor::set_range`],
    /// which REBUILDS the swatch's three windows: the engine matches pixels
    /// against the stored windows and never reads `range_amount`, so a Range
    /// that only wrote its own number would be a slider that moves no pixel.
    fn point_color_rows(&mut self, ui: &mut egui::Ui) -> bool {
        use autoshade::recipe::MAX_POINT_COLORS;
        let lang = self.lang;
        let mut changed = false;
        ui.add_space(SPACE_SM);
        // Point Color has no colour to act on in black and white, whichever of
        // the two switches produced it (v1.5.0 F7 — see the mixer above).
        ui.add_enabled_ui(!self.recipe.renders_grayscale(), |ui| {
            // The caption on the left and the verb in the grid's right-hand
            // cell (2026-11-17). Placed straight after the caption, the
            // button began wherever the caption's text ended — a different x
            // in each language, on neither column of the rows around it —
            // and as a wrapped row it could change lines with the panel's
            // width.
            ui.horizontal(|ui| {
                let cell = columns(ui, 2);
                steady_note(ui, tr(lang, "Point Color"));
                let label = if self.point_color_picking {
                    tr(lang, "💧 Click in image…")
                } else {
                    tr(lang, "💧 Pick a color")
                };
                let room = self.recipe.point_colors.len() < MAX_POINT_COLORS;
                let pick = ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        action_in(ui, cell, room, label)
                            .on_hover_text(tr(lang,
                                "Click a colour in the image to add a swatch; its sliders then move that colour alone. Click again to cancel.",
                            ))
                            // The limit says itself where the button that hit it
                            // is — the canvas handler repeats it for the click
                            // that arrives after a paste filled the list behind
                            // an armed tool.
                            .on_disabled_hover_text(trf(
                                lang,
                                "Point Color: at most {n} swatches",
                                &[("n", &MAX_POINT_COLORS.to_string())],
                            ))
                    })
                    .inner;
                if pick.clicked() {
                    let on = !self.point_color_picking;
                    self.disarm_tools();
                    self.point_color_picking = on;
                    if on {
                        self.status =
                            tr(lang, "Point Color eyedropper: click the colour to adjust").into();
                    }
                }
            });
            // Deferred like every other list row's ✕ (R24-5): removing inside
            // the loop would invalidate the iterator it is drawn from.
            let mut remove = None;
            for (i, p) in self.recipe.point_colors.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    // The colour the swatch was sampled from, as a chip: the
                    // sliders below say what happens to it, and nothing else
                    // on the row says WHICH colour it is.
                    let rgb = autoshade::render::point_color_rgb(p)
                        .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        rect,
                        2.0,
                        egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                    );
                    ui.label(trf(lang, "Swatch {n}", &[("n", &(i + 1).to_string())]));
                    // 🗑, the vocabulary's DELETE-a-list-row glyph (masks,
                    // versions) — ✕ is "clear / close" and says the wrong thing
                    // about a swatch that is gone for good.
                    if glyph(ui, true, "🗑").on_hover_text(tr(lang, "Remove swatch")).clicked() {
                        remove = Some(i);
                    }
                });
                // Lightroom's ±100 tracks over the stored -1..=1 shifts.
                for (name, shift) in [
                    ("Hue", &mut p.hue_shift),
                    ("Saturation", &mut p.sat_scale),
                    ("Luminance", &mut p.lum_scale),
                ] {
                    let mut shown = *shift * 100.0;
                    if Self::slider(ui, lang, tr(lang, name), &mut shown, -100.0, 100.0, 0.0) {
                        *shift = shown / 100.0;
                        changed = true;
                    }
                }
                let mut range = p.range_amount;
                if Self::slider_pct(ui, lang, tr(lang, "Range"), &mut range, 1.0, 0.5) {
                    p.set_range(range);
                    changed = true;
                }
            }
            if let Some(i) = remove {
                self.recipe.point_colors.remove(i);
                changed = true;
            }
        });
        changed
    }

    /// 校准 — Lightroom's Calibration panel (v1.5.0): the shadows tint and each
    /// primary's hue and saturation.
    ///
    /// Rendered as the develop's FIRST stage (`render::Calibration`), which is
    /// why it is a section of sliders and not a read-out: every other section
    /// works on the colours these seven leave behind. Lightroom writes all
    /// seven keys on nearly every sidecar, so a photo arriving from Lightroom
    /// usually lands here with values already in it.
    fn dev_calibration(&mut self, ui: &mut egui::Ui, calibration_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;
        ui.add_space(SPACE_MD);
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Calibration"), calibration_active))
            .id_salt("sec_calibration")
            .default_open(false)
            , |ui| {
                let r = &mut self.recipe;
                // Lightroom's own order and grouping: the shadows tint first,
                // then a hue + saturation pair per primary.
                steady_note(ui, tr(lang, "Shadows"));
                changed |= Self::slider(
                    ui,
                    lang,
                    tr(lang, "Tint"),
                    &mut r.cal_shadow_tint,
                    -100.0,
                    100.0,
                    0.0,
                );
                for (primary, hue, sat) in [
                    (tr(lang, "Red primary"), &mut r.cal_red_hue, &mut r.cal_red_sat),
                    (tr(lang, "Green primary"), &mut r.cal_green_hue, &mut r.cal_green_sat),
                    (tr(lang, "Blue primary"), &mut r.cal_blue_hue, &mut r.cal_blue_sat),
                ] {
                    ui.add_space(SPACE_XS);
                    steady_note(ui, primary);
                    changed |= Self::slider(ui, lang, tr(lang, "Hue"), hue, -100.0, 100.0, 0.0);
                    changed |= Self::slider(ui, lang, tr(lang, "Saturation"), sat, -100.0, 100.0, 0.0);
                }
            });
        changed
    }

    /// v1.5.0 F8 — Lightroom's HDR edit mode and the SDR rendition it is
    /// published through.
    ///
    /// The switch is drawn FIRST and the seven controls under a heading that
    /// says they need it, because that is the one thing a photographer can get
    /// wrong here: the seven are live widgets whatever the switch says (they
    /// are stored either way, and Lightroom's own sidecars keep them across a
    /// mode change), but nothing they do reaches a pixel while the mode is
    /// off. Greying them out instead would hide values the file really holds.
    fn dev_hdr(&mut self, ui: &mut egui::Ui, hdr_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;
        ui.add_space(SPACE_MD);
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "HDR & SDR"), hdr_active))
            .id_salt("sec_hdr")
            .default_open(false)
            , |ui| {
                if check(ui, &mut self.recipe.hdr_edit, tr(lang, "HDR edit mode"))
                    .on_hover_text(tr(
                        lang,
                        "This photograph was edited above diffuse white. Every file this program writes is SDR, so the rendition below is what gets published.",
                    ))
                    .changed()
                {
                    changed = true;
                }
                let r = &mut self.recipe;
                changed |= Self::slider_fine(
                    ui,
                    lang,
                    tr(lang, "Headroom (stops)"),
                    &mut r.hdr_max_ev,
                    0.0,
                    8.0,
                    0.0,
                );
                ui.add_space(SPACE_SM);
                steady_note(ui, tr(lang, "SDR rendition"));
                steady_note(ui, tr(lang, "renders only in HDR mode"));
                for (label, v) in [
                    (tr(lang, "Blend"), &mut r.sdr_blend),
                    (tr(lang, "Brightness"), &mut r.sdr_brightness),
                    (tr(lang, "Contrast"), &mut r.sdr_contrast),
                    (tr(lang, "Highlights"), &mut r.sdr_highlights),
                    (tr(lang, "Shadows"), &mut r.sdr_shadows),
                    (tr(lang, "Whites"), &mut r.sdr_whites),
                    (tr(lang, "Clarity"), &mut r.sdr_clarity),
                ] {
                    changed |= Self::slider(ui, lang, label, v, -100.0, 100.0, 0.0);
                }
            });
        changed
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_grading(&mut self, ui: &mut egui::Ui, grade_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;

        ui.add_space(SPACE_MD);
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Color Grading"), grade_active))
            .id_salt("sec_grade")
            .default_open(false)
            , |ui| {
                // Lightroom's grading panel (2026-10-13): the 3-way view shows
                // the shadow, midtone and highlight wheels together, each with
                // its luminance under it; Global is one wheel for the whole
                // picture (`panels/grade_wheel.rs`).
                ui.horizontal(|ui| {
                    let gap = ui.spacing().item_spacing.x;
                    let w = ((ui.available_width().min(FIELD_W_MAX) - row_h(ui) - 2.0 * gap) / 2.0).floor();
                    for (i, name) in GRADE_VIEWS.iter().enumerate() {
                        if toggle_in(ui, egui::vec2(w, row_h(ui)), self.grade_region == i, tr(lang, name)).clicked() {
                            self.grade_region = i;
                        }
                    }
                    // R38: a glyph square — the same reset in every mixer row.
                    if glyph(ui, true, "↺").on_hover_text(tr(lang, "Reset all")).clicked() {
                        self.recipe.color_grade = ColorGrade::default();
                        changed = true;
                    }
                });
                ui.add_space(SPACE_SM);
                let cg = &mut self.recipe.color_grade;
                // One wheel `disc` across with its luminance slider, in a
                // column `width` wide. The column stretches with the panel;
                // the disc does NOT (2026-11-17): it is sized from the steady
                // width, so a wheel is the same circle at every width of a
                // drag and the rows under it stay where they are. It used to
                // grow 45 px over the panel's range, twice over in the 3-way
                // view, and slide everything below it by as much.
                let wheel = |ui: &mut egui::Ui, title: &str, width: f32, disc: f32, h: &mut f32, s: &mut f32, l: &mut f32| {
                    let mut c = false;
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        c |= grade_wheel(ui, lang, title, disc, h, s);
                        c |= Self::slider(ui, lang, tr(lang, "Luminance"), l, -100.0, 100.0, 0.0);
                    });
                    c
                };
                let disc_in = |column: f32| (column - 8.0).min(170.0);
                let (avail, steady) = (ui.available_width(), steady_width(ui));
                if self.grade_region == 0 {
                    // Midtones on top, centred; shadows and highlights under it.
                    let gap = ui.spacing().item_spacing.x;
                    let half = ((avail - gap) / 2.0).floor();
                    let disc = disc_in(((steady - gap) / 2.0).floor());
                    ui.horizontal(|ui| {
                        ui.add_space(((avail - half) / 2.0).floor());
                        changed |= wheel(ui, tr(lang, "Midtones"), half, disc, &mut cg.midtone_hue, &mut cg.midtone_sat, &mut cg.midtone_lum);
                    });
                    ui.add_space(SPACE_SM);
                    ui.horizontal(|ui| {
                        changed |= wheel(ui, tr(lang, "Shadows"), half, disc, &mut cg.shadow_hue, &mut cg.shadow_sat, &mut cg.shadow_lum);
                        changed |= wheel(ui, tr(lang, "Highlights"), half, disc, &mut cg.highlight_hue, &mut cg.highlight_sat, &mut cg.highlight_lum);
                    });
                } else {
                    let width = (avail * 0.7).floor();
                    let disc = disc_in((steady * 0.7).floor());
                    ui.horizontal(|ui| {
                        ui.add_space(((avail - width) / 2.0).floor());
                        changed |= wheel(ui, tr(lang, "Global"), width, disc, &mut cg.global_hue, &mut cg.global_sat, &mut cg.global_lum);
                    });
                }
                // Blending/Balance shape the WHOLE grade, not one wheel — a
                // scope caption keeps them from reading as a wheel's own.
                sub_caption(ui, tr(lang, "All regions"));
                changed |= Self::slider(ui, lang, tr(lang, "Blending"), &mut cg.blending, 0.0, 100.0, 50.0);
                changed |= Self::slider(ui, lang, tr(lang, "Balance"), &mut cg.balance, -100.0, 100.0, 0.0);
            });
        changed
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_detail(&mut self, ui: &mut egui::Ui, detail_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;

        // Look ends here — detail, then geometry (lens BEFORE crop: the lens
        // profile / manual distortion redefine the frame the crop sits in).
        // Group boundary: the group head's own air and gold caption (2026-10-01:
        // the full-width hairline that used to fence each group is gone).
        group_caption(ui, tr(lang, "Detail & Lens")); // #14b, group 2 of 4 here
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Detail"), detail_active))
            .id_salt("sec_detail")
            .default_open(false)
            , |ui| {
                {
                    // All eleven controls render since v1.5.0
                    // (`render/detail.rs`), so none carries the "not rendered
                    // here" line any more. The six COMPANIONS (the amount since
                    // v1.6.0 — Lightroom's 40 on a RAW, none on a baked raster —
                    // radius, the three Details, Smoothness) show the value the
                    // engine renders — Lightroom's default while the recipe
                    // holds none — and reset to it (`companion_slider`,
                    // `sharpening_slider`).
                    let raw_source = self.layer_source_is_raw();
                    // The colour noise reduction is the card's, one stage for
                    // both layers, so its rows ask about the card's source.
                    // Its stage (E3 of v1.18.0): over
                    // pixels that carry the linear one (a RAW's base, a marked
                    // master) its only strength is the slider's; Detail and
                    // Smoothness belong to the display-frame pass and are
                    // shown only where it runs.
                    let linear_colour = self.source_frame().is_ok_and(|f| f.colour_nr_in_pixels());
                    let r = &mut self.recipe;
                    changed |= Self::sharpening_slider(ui, lang, tr(lang, "Sharpening"), r, raw_source);
                    // Lightroom's radius band, 0.5..3.0. `Fine` (0.1 snap, one
                    // shown decimal), NOT the width rule's `Frac`: the sidecar
                    // key is written to ONE decimal (`+1.0`), so a 0.01 track
                    // would show a number the file cannot carry and the value
                    // would change under the user on the next read.
                    changed |= Self::companion_slider(ui, lang, tr(lang, "Sharpen radius"), r, "sharpen_radius", 0.5, 3.0, SliderFeel::Fine);
                    changed |= Self::companion_slider(ui, lang, tr(lang, "Sharpen detail"), r, "sharpen_detail", 0.0, 100.0, SliderFeel::Int);
                    changed |= Self::slider(ui, lang, tr(lang, "Sharpen masking"), &mut r.sharpen_mask, 0.0, 100.0, 0.0);
                    ui.add_space(SPACE_SM);
                    changed |=
                        Self::slider(ui, lang, tr(lang, "Noise Reduction"), &mut r.noise_reduction, 0.0, 100.0, 0.0);
                    changed |= Self::companion_slider(ui, lang, tr(lang, "Noise detail"), r, "nr_detail", 0.0, 100.0, SliderFeel::Int);
                    changed |= Self::slider(ui, lang, tr(lang, "Noise contrast"), &mut r.nr_contrast, 0.0, 100.0, 0.0);
                    ui.add_space(SPACE_SM);
                    changed |= Self::slider(ui, lang, tr(lang, "Colour noise reduction"), &mut r.color_nr, 0.0, 100.0, 0.0);
                    if linear_colour {
                        steady_note(ui, tr(lang, "Colour noise: the linear stage has one strength; detail and smoothness apply to sources without a mosaic"));
                    } else {
                        changed |= Self::companion_slider(ui, lang, tr(lang, "Colour noise detail"), r, "color_nr_detail", 0.0, 100.0, SliderFeel::Int);
                        changed |= Self::companion_slider(ui, lang, tr(lang, "Colour noise smoothness"), r, "color_nr_smooth", 0.0, 100.0, SliderFeel::Int);
                    }
                }
                let denoise_raw = self.denoise_uses_raw();
                // AI denoise as an ACTIVE op: run now, see it on canvas —
                // export-time denoise (the Export section toggle) stays for
                // batch/full-res workflows, but nobody should have to export
                // to find out what the denoiser does.
                ui.add_space(SPACE_SM);
                // The verb's OWN dial, directly above it (user decision
                // 2026-09-12: a control belongs to the fold whose function it
                // serves; the Export fold's 「on export」 has a dial of its
                // own, and neither reaches the other). Same helper as the
                // reverse-fit's: 0..100 track, double-click reset, hover nudge.
                Self::slider_pct_hinted(
                    ui,
                    lang,
                    tr(lang, "AI denoise strength"),
                    if denoise_raw { &mut self.denoise_strength } else { &mut self.baked_denoise_strength },
                    1.0,
                    if denoise_raw { autoshade::denoise::DEFAULT_STRENGTH_RAW } else { autoshade::denoise::DEFAULT_STRENGTH },
                    tr(lang,
                        "Detail AI denoise strength, independent of the Export section. On a RAW, the dial removes luminance grain after demosaic in linear light; the default targets Lightroom Denoise 50. Higher is cleaner, 100% is the complete network output. Every positive strength keeps clean colour; exactly 0% leaves the input untouched. Already-rendered images (JPEG, PNG, TIFF, a retouched or AI result) use a different denoiser with its own 50% default. Double-click to reset this source type.",
                    ),
                );
                ui.horizontal(|ui| {
                    // CAPABILITY, not just state — the same rule the two
                    // segmentation buttons follow one panel down (R24 batch 2).
                    // Without `python/denoise.py` on disk this click can only
                    // end in `denoise.rs`'s English "denoise sidecar not found
                    // at …" landing in a status line the rest of the window
                    // renders in the user's language, so the button says so up
                    // front instead of spending the click to find out.
                    let has_helper = denoise_helper_available();
                    let ready = self.src_path.is_some() && !self.busy && has_helper;
                    let missing = tr(lang,
                        "This feature needs AutoShade's Python helpers, which this download does not include. Install the full package, or (advanced) set AUTOSHADE_DENOISE_SCRIPT and AUTOSHADE_DENOISE_RAW_SCRIPT to the paths of denoise.py and denoise_raw.py",
                    );
                    if action_row(ui, ready, tr(lang, "🤖 AI Denoise now"))
                        // 🤖 + the cross-reference line (#4): this verb stays
                        // beside Noise Reduction on purpose, so its tooltip is
                        // where it says the rest of the AI moved to. On the arm
                        // that CANNOT run, the tooltip is about the missing
                        // sidecar and nothing else — same discipline as the
                        // segmentation pair.
                        .on_hover_text(if has_helper { ai_xref(lang, tr(lang,
                            "Denoise this card's pixels at full resolution — a RAW on its sensor mosaic before demosaic, \
                             an already-rendered image through its own denoiser — and land the result as a new ◈ Denoised negative card \
                             carrying this card's develop; the card you started from keeps its pixels (first run \
                             downloads the model)",
                        )) } else { missing.to_string() })
                        .clicked()
                    {
                        self.start_ai_denoise();
                    }
                    // No 「Full-res」 checkbox any more (2026-09-15): the
                    // result is a CARD, and a card baked from a ≤2048 px
                    // working copy capped every later export of it at
                    // 2048 px — the denoise always runs on the full frame.
                });
            });
        changed
    }

    /// ▦ 堆栈 — several frames of one scene merged into a new negative.
    ///
    /// The ACTIVE card's frame is the reference and the picked frames join it;
    /// the result is a new ▦ card. Every input the verb reads is drawn in this
    /// fold (the user decision of 2026-09-12): which merge to run, and whether
    /// the frames are registered already.
    ///
    /// It returns nothing because it changes no recipe field — the merge
    /// writes a master and pushes a card, which is not an edit of the develop
    /// the panel is holding.
    fn dev_stack(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        // The section's ● says this photo HAS a stacked card, which is the
        // only state this fold owns that outlives the click.
        let has = self.variants.iter().any(|v| v.kind == VariantKind::Stacked);
        ui.add_space(SPACE_MD);
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Stack"), has))
            .id_salt("sec_stack")
            .default_open(false)
            , |ui| {
                explainer(ui, lang, tr(lang, "Merge several frames of one scene into a new ▦ negative. This card's frame is the reference — its framing and its exposure are the ones the result keeps — and the frames you pick join it."));
                ui.add_space(SPACE_SM);
                // The kind of merge is the section's one choice, so its
                // dropdown takes the row the way the verb under it does
                // (2026-11-17) — at its text's own width it changed size with
                // every pick and lined up with nothing.
                egui::ComboBox::from_id_salt("stack_kind")
                    .selected_text(tr(lang, self.stack_kind.label()))
                    .width(columns(ui, 1).x)
                    .show_ui(ui, |ui| {
                        for k in autoshade::stack::merge::StackKind::ALL {
                            ui.selectable_value(&mut self.stack_kind, k, tr(lang, k.label()));
                        }
                    })
                    .response
                    .on_hover_text(tr(
                        lang,
                        "HDR merge: an exposure bracket into one frame holding the whole range, with the recovered stops handed to the SDR rendition section. Exposure fusion: the same bracket blended where each frame looks best, with no HDR in between — a finished picture rather than data. Focus stack: a focus sweep into one frame sharp throughout. Noise stack: repeated frames of a still scene averaged, so the signal adds and the noise does not, and anything that moved through one frame is dropped.",
                    ));
                check(ui, &mut self.stack_tripod, tr(lang, "Shot on a tripod (skip alignment)"))
                    .on_hover_text(tr(
                        lang,
                        "Alignment is the expensive half of a stack, and on frames that really are registered there is nothing for it to find — measured on a five-frame noise stack, the grain fell 2.03x with it skipped and 1.97x with it running. Leave it off for handheld frames.",
                    ));
                ui.add_space(SPACE_SM);
                ui.horizontal(|ui| {
                    let ready = self.src_path.is_some() && !self.busy;
                    if action_row(ui, ready, tr(lang, "▦ Stack with other frames…"))
                        .on_hover_text(tr(
                            lang,
                            "Pick the other frames of this scene. They must be the same size as this one; the merge runs at full resolution and lands as a new ▦ card carrying this card's develop, and the frame you started from keeps its pixels.",
                        ))
                        .clicked()
                        && let Some(extra) = photo_files_dialog()
                    {
                        self.start_stack(extra);
                    }
                });
            });
    }

    /// 效果 — Lightroom's post-crop vignette and film grain.
    ///
    /// All nine RENDER since v1.5.0 (`render/finish.rs`, the stage this engine
    /// grew after its crop), so none of them carries the "moves a number and
    /// no pixel" disclosure any more. The five COMPANIONS (Midpoint, Feather,
    /// Style, Grain size and roughness) show the value the engine actually
    /// renders — Lightroom's own default while the recipe holds none — and a
    /// reset returns them to absent (`companion_slider`).
    fn dev_effects(&mut self, ui: &mut egui::Ui, effects_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;

        ui.add_space(SPACE_MD);
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Effects"), effects_active))
            .id_salt("sec_effects")
            .default_open(false)
            , |ui| {
                let r = &mut self.recipe;
                steady_note(ui, tr(lang, "Post-crop vignetting"));
                changed |= Self::slider(ui, lang, tr(lang, "Vignette amount"), &mut r.post_crop_vignette, -100.0, 100.0, 0.0);
                changed |= Self::companion_slider(ui, lang, tr(lang, "Midpoint"), r, "post_crop_vignette_mid", 0.0, 100.0, SliderFeel::Int);
                changed |= Self::companion_slider(ui, lang, tr(lang, "Vignette feather"), r, "post_crop_vignette_feather", 0.0, 100.0, SliderFeel::Int);
                changed |= Self::slider(ui, lang, tr(lang, "Vignette roundness"), &mut r.post_crop_vignette_round, -100.0, 100.0, 0.0);
                // An operator INDEX (1/2/3), not a band: the ≥20-width rule in
                // `slider_hinted` would give this 0.01 steps and two decimals,
                // which is not a thing Adobe's Style can be. The track starts
                // at 1 because 1/2/3 are all the operators there are — 0 is
                // "the sidecar named none", which a reset (double-click) still
                // reaches by landing on the companion default.
                changed |= Self::companion_slider(ui, lang, tr(lang, "Vignette style"), r, "post_crop_vignette_style", 1.0, 3.0, SliderFeel::Int);
                changed |= Self::slider(ui, lang, tr(lang, "Vignette highlights"), &mut r.post_crop_vignette_hl, 0.0, 100.0, 0.0);
                ui.add_space(SPACE_SM);
                steady_note(ui, tr(lang, "Grain"));
                changed |= Self::slider(ui, lang, tr(lang, "Grain amount"), &mut r.grain, 0.0, 100.0, 0.0);
                changed |= Self::companion_slider(ui, lang, tr(lang, "Grain size"), r, "grain_size", 0.0, 100.0, SliderFeel::Int);
                changed |= Self::companion_slider(ui, lang, tr(lang, "Grain roughness"), r, "grain_rough", 0.0, 100.0, SliderFeel::Int);
            });
        changed
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_lens(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang;
        let mut changed = false;

        // --- 镜头校正: in-camera profile + manual corrections -----------------
        ui.add_space(SPACE_MD);
        // Two as-opened states are neutral here: the camera's available
        // components on, or all off with the sidecar's DisabledInSidecar stamp.
        // Neither lights the dot; hand-made all-off and other moves away do.
        // This header rule leaves is_noop's saved-develop precedence and
        // unsaved badge alone. The `lens` / `lens_effects` families still cover
        // manual sliders, including the two profile strengths; `DOT_EXEMPT`
        // keeps midpoints and hue windows quiet with their amounts at rest.
        let lens_active = CONTROL_FAMILIES
            .iter()
            .filter(|f| f.name == "lens" || f.name == "lens_effects")
            .any(|f| family_is_active(f, &self.recipe))
            || !self.recipe.lens_profile.is_as_opened();
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Lens"), lens_active))
            .id_salt("sec_lens")
            .default_open(false)
            , |ui| {
                // In-camera profile corrections (lensmeta): the manufacturer's
                // exact per-shot data read from the RAW itself — no lens
                // database. Toggling a component ON whose data a legacy
                // restore dropped re-fills it from this photo's metadata.
                let photo = self.photo_lens.clone();
                let on_ai_pixels = self.active_on_ai_pixels();
                let lp = &mut self.recipe.lens_profile;
                let has_v = !lp.vignette.is_empty() || !photo.vignette.is_empty();
                let has_d = !lp.distortion.is_empty() || !photo.distortion.is_empty();
                let has_c = (!lp.ca_r.is_empty() || !photo.ca_r.is_empty())
                    && (!lp.ca_b.is_empty() || !photo.ca_b.is_empty());
                if on_ai_pixels && (has_v || has_d || has_c) {
                    // No ticks over an AI image's pixels (v1.19.4). The
                    // profile is this RAW's own calibration, which every such
                    // card is stripped of (`strip_baked_start`: save, reopen,
                    // batch export, Reset), so a tick here rendered on the
                    // canvas and was gone from everything the card became.
                    steady_note(ui, tr(lang, "This card's pixels are an AI image — the camera's lens corrections are not applied to it"));
                    ui.add_space(SPACE_MD);
                } else if has_v || has_d || has_c {
                    steady_label(ui, tr(lang, "Profile corrections (from camera metadata)"));
                    let mut pch = false;
                    // Three own-width switches: a row that wraps, and wraps
                    // where it does at the column's narrowest (2026-11-19). As
                    // one plain row the three English names were 49 px wider
                    // than the column at the default width (the Chinese ones
                    // fit) — and only a RAW with the camera's own lens data
                    // draws this row, so no layout check had laid it.
                    steady_wrapped(ui, |ui| {
                        if check_if(ui, has_v, &mut lp.vignette_on, tr(lang, "Vignetting"))
                            .on_hover_text(tr(lang, "The camera's own falloff map for this shot, applied in linear light"))
                            .changed()
                        {
                            if lp.vignette_on && lp.vignette.is_empty() {
                                lp.vignette = photo.vignette.clone();
                            }
                            pch = true;
                        }
                        if check_if(ui, has_d, &mut lp.distortion_on, tr(lang, "Distortion"))
                            .on_hover_text(tr(lang, "The camera's own geometric correction; masks and crop follow the corrected frame"))
                            .changed()
                        {
                            if lp.distortion_on && lp.distortion.is_empty() {
                                lp.distortion = photo.distortion.clone();
                            }
                            pch = true;
                        }
                        if check_if(ui, has_c, &mut lp.ca_on, tr(lang, "Chromatic aberration"))
                            .on_hover_text(tr(lang, "Per-channel radius correction: removes red/blue colour fringing at edges"))
                            .changed()
                        {
                            if lp.ca_on && (lp.ca_r.is_empty() || lp.ca_b.is_empty()) {
                                // Refill only the MISSING channel(s): `has_c`
                                // accepts the union of saved + photo data, so
                                // replacing BOTH from the photo could erase a
                                // saved channel the photo can't supply and
                                // leave the pair incomplete (CA that renders
                                // nothing — geometry_active needs both).
                                if lp.ca_r.is_empty() {
                                    lp.ca_r = photo.ca_r.clone();
                                }
                                if lp.ca_b.is_empty() {
                                    lp.ca_b = photo.ca_b.clone();
                                }
                            }
                            pch = true;
                        }
                    });
                    if pch {
                        self.overlay_stale = true;
                        changed = true;
                    }
                    ui.add_space(SPACE_MD);
                } else if self.src_path.as_deref().is_some_and(autoshade::decode::is_raw) {
                    steady_note(ui, tr(lang, "No in-camera lens correction data in this file"));
                    ui.add_space(SPACE_MD);
                }
                // 「Lens vignetting」, not 「Vignette」 (R25 B2): the Effects
                // section above now carries Lightroom's POST-CROP vignette,
                // and two sections labelled 暗角 with different operators
                // behind them is a name collision, not a shorthand. This one
                // is a falloff CORRECTION in linear light before any tonal
                // work; that one is a creative darkening after the crop.
                changed |= Self::slider(ui, lang, tr(lang, "Lens vignetting"), &mut self.recipe.lens_vignette, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Midpoint"), &mut self.recipe.lens_vignette_mid, 0.0, 100.0, 50.0);
                changed |= Self::slider(ui, lang, tr(lang, "Distortion"), &mut self.recipe.lens_distortion, -100.0, 100.0, 0.0);
                // --- manual lateral CA (R25 B3) -------------------------
                // RENDERED, so NO disclosure line: these two fold onto the
                // very per-channel radius LUT the profile CA above uses
                // (`render::geometry_profile`), and the preview, the export
                // and the sidecar all agree. The pair sits under the
                // distortion slider because it is the same kind of thing —
                // an optical defect, not a mood.
                // The PROFILE's own two strengths (v1.5.0). They belong with
                // the profile's tick boxes above, not with the manual sliders
                // below: they scale what the profile does, and at 0 they are
                // that component's off switch — which is why they are drawn
                // even when this photo has no profile data, so a recipe
                // imported from Lightroom shows what it carries.
                ui.add_space(SPACE_SM);
                steady_note(ui, tr(lang, "Profile correction strength"));
                {
                    let r = &mut self.recipe;
                    let hint = tr(lang, "100 = exactly what the profile says; 0 switches that component off.");
                    changed |= Self::slider_hinted(ui, lang, tr(lang, "Distortion amount"), &mut r.lens_profile_distortion_scale, 0.0, 200.0, 100.0, hint);
                    changed |= Self::slider_hinted(ui, lang, tr(lang, "Vignetting amount"), &mut r.lens_profile_vignetting_scale, 0.0, 200.0, 100.0, hint);
                }
                ui.add_space(SPACE_SM);
                steady_note(ui, tr(lang, "Chromatic aberration (manual)"));
                {
                    let r = &mut self.recipe;
                    changed |= Self::slider(ui, lang, tr(lang, "Red / cyan"), &mut r.ca_r, -100.0, 100.0, 0.0);
                    changed |= Self::slider(ui, lang, tr(lang, "Blue / yellow"), &mut r.ca_b, -100.0, 100.0, 0.0);
                }
                // …and the rest of the same panel: Adobe's auto switch and the
                // whole de-fringe block. Carried and unrendered until v1.5.0;
                // the switch is an INSTRUCTION, so its tooltip says what the
                // instruction does rather than what the number means.
                if check(ui, &mut self.recipe.auto_lateral_ca, tr(lang, "Auto lateral CA"))
                    .on_hover_text(tr(
                        lang,
                        "Measures this frame's own red/blue misalignment and adds the answer to the manual pair above.",
                    ))
                    .changed()
                {
                    changed = true;
                }
                ui.add_space(SPACE_SM);
                steady_note(ui, tr(lang, "Defringe"));
                {
                    let r = &mut self.recipe;
                    // Adobe's own bands and Adobe's own neutrals: the amounts
                    // rest at 0, the hue windows at 30/70 and 40/60 (this is
                    // the one block in the recipe whose neutral is not zero,
                    // and the reset target has to say so or double-click
                    // would invent a 0..0 window).
                    let window = tr(lang, "A hue window corrects nothing until its Amount is above 0.");
                    changed |= Self::slider(ui, lang, tr(lang, "Purple amount"), &mut r.defringe_purple, 0.0, 20.0, 0.0);
                    changed |= Self::slider_hinted(ui, lang, tr(lang, "Purple hue low"), &mut r.defringe_purple_lo, 0.0, 100.0, 30.0, window);
                    changed |= Self::slider_hinted(ui, lang, tr(lang, "Purple hue high"), &mut r.defringe_purple_hi, 0.0, 100.0, 70.0, window);
                    changed |= Self::slider(ui, lang, tr(lang, "Green amount"), &mut r.defringe_green, 0.0, 20.0, 0.0);
                    changed |= Self::slider_hinted(ui, lang, tr(lang, "Green hue low"), &mut r.defringe_green_lo, 0.0, 100.0, 40.0, window);
                    changed |= Self::slider_hinted(ui, lang, tr(lang, "Green hue high"), &mut r.defringe_green_hi, 0.0, 100.0, 60.0, window);
                }
                ui.add_space(SPACE_SM);
                explainer(ui, lang, tr(lang, "Vignette: positive brightens the corners (compensates falloff), negative darkens; a radial gain in linear light. Distortion: positive fixes barrel (wide-angle bulge), negative fixes pincushion (tele pinch); auto-scales to fill the frame, and masks / brush still position on the corrected image. Preview / export / XMP match. Manual CA, the auto-CA switch and de-fringe all render here too."));
            });
        changed
    }

    /// 变换 — Lightroom's Transform panel, RENDERED since v1.5.0 F6, plus what
    /// is still carried verbatim beside it.
    ///
    /// R25 B4 drew this section read-only, and said why: pass-through meant no
    /// band, no clamp, no neutral and no idea what a value did to a pixel, and a
    /// slider needs all four. F6 supplies all four — the eight `crs:Perspective*`
    /// keys are owned controls with measured neutrals, and
    /// `render::perspective` is the stage that moves the pixels — so the sliders
    /// are now honest. What remains carried is the ASSUMPTIONS Lightroom's own
    /// Upright solver worked from (its version stamp, and the centre and focal
    /// length it took the photograph to have) and the camera profile's name,
    /// and those keep the old treatment: Adobe's own property spelling, and a
    /// sentence saying we do not interpret them. Its cached ANSWER — the
    /// matrices, their count, its preview flag and its staleness digest — is
    /// not carried at all; see [`autoshade::xmp::PASSTHROUGH_CRS`] for why.
    ///
    /// (The Calibration panel used to share this heading. It renders since
    /// v1.5.0 — `dev_calibration` above — and was never in this map: R25
    /// listed seven `CameraCalibration*` keys Lightroom does not write.)
    fn dev_transform(&mut self, ui: &mut egui::Ui, transform_active: bool) -> bool {
        let lang = self.lang;
        let mut changed = false;
        ui.add_space(SPACE_MD);
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Transform"), transform_active))
            .id_salt("sec_transform")
            .default_open(false)
            , |ui| {
                // Upright is a MODE, so a dropdown and not a slider — and the
                // one control in this panel whose answer may come from either
                // side: Lightroom publishes the matrix its own solver found
                // (`crs:UprightTransform_N`), and when the photo carries none
                // for the chosen mode this engine solves it
                // (`render::perspective::solve_upright`).
                const MODES: [&str; 6] =
                    ["Off", "Auto", "Level", "Vertical", "Full", "Guided"];
                let mut mode = self.recipe.perspective_upright.round().clamp(0.0, 5.0) as usize;
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Upright"), &[]);
                    egui::ComboBox::from_id_salt("upright_mode")
                        .selected_text(tr(lang, MODES[mode]))
                        .width(rest_of_row(ui))
                        .show_ui(ui, |ui| {
                            for (i, name) in MODES.iter().enumerate() {
                                ui.selectable_value(&mut mode, i, tr(lang, name));
                            }
                        });
                });
                if mode as f32 != self.recipe.perspective_upright {
                    self.recipe.perspective_upright = mode as f32;
                    changed = true;
                }
                // Which side will answer, said out loud — the difference
                // between "Adobe's numbers to the last digit" and "our own
                // solver, which may differ slightly" is exactly what a
                // photographer comparing the two apps needs to know.
                if mode > 0 {
                    let adobes = self
                        .recipe
                        .upright_transform
                        .get(mode)
                        .is_some_and(|m| *m != [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
                    // Named, in ONE array, for the i18n audit's dynamic-key
                    // registry: a fourth answer added inline would reach the
                    // screen with no zh pair and nothing would say so.
                    const UPRIGHT_NOTES: [&str; 3] = [
                        "Rendering the matrix Lightroom solved for this photo",
                        "Guided needs the guides drawn in Lightroom; only the matrix it wrote can be rendered",
                        "Lightroom solved no matrix for this photo, so AutoShade solves it from the picture's own lines",
                    ];
                    // `upright_note`, not `note`: the i18n audit registers a
                    // dynamic call site by the SPELLING of its argument, and a
                    // bare `note` would have been a pattern wide enough to
                    // accept some future unaudited key somewhere else.
                    let upright_note = if adobes {
                        UPRIGHT_NOTES[0]
                    } else if mode == 5 {
                        UPRIGHT_NOTES[1]
                    } else {
                        UPRIGHT_NOTES[2]
                    };
                    steady_note(ui, tr(lang, upright_note));
                }
                ui.add_space(SPACE_SM);
                changed |= Self::slider(ui, lang, tr(lang, "Vertical"), &mut self.recipe.perspective_vertical, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Horizontal"), &mut self.recipe.perspective_horizontal, -100.0, 100.0, 0.0);
                // DEGREES, unlike every other slider here, and Lightroom's own
                // band is ±10 — so the label says so rather than letting a
                // −100..100 habit read the number wrong.
                changed |= Self::slider(ui, lang, tr(lang, "Rotate (°)"), &mut self.recipe.perspective_rotate, -10.0, 10.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Transform scale"), &mut self.recipe.perspective_scale, 50.0, 150.0, 100.0);
                changed |= Self::slider(ui, lang, tr(lang, "Aspect"), &mut self.recipe.perspective_aspect, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "X offset"), &mut self.recipe.perspective_x, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Y offset"), &mut self.recipe.perspective_y, -100.0, 100.0, 0.0);
                if check(ui, &mut self.recipe.crop_constrain_to_warp, tr(lang, "Constrain crop"))
                    .on_hover_text(tr(lang, "Shrink the crop until it lies inside the warped frame instead of showing the empty corners"))
                    .changed()
                {
                    changed = true;
                }
                ui.add_space(SPACE_SM);
                explainer(ui, lang, tr(lang, "One projective map, after the lens correction and before the straighten. Preview / export / XMP match. Upright renders the matrix Lightroom published when there is one; the sliders were measured against Lightroom's own exports. A keystone frames a little differently — Lightroom also stretches that axis, by an amount its lens sets."));
                // v1.5.0 F7 — WHICH rendering this photograph starts from.
                // Read-only here on purpose: the profile is a file on the
                // photographer's machine and the Look is Adobe's own creative
                // block, so the panel's job is to say what is being used, not
                // to offer a picker for something the sidecar decides.
                let look = self.recipe.look.clone();
                if !self.recipe.camera_profile.is_empty() || look.is_some() {
                    ui.add_space(SPACE_MD);
                    // The value is a name out of a sidecar — any length — so it
                    // is cut to what the row has left, whole under the pointer.
                    let pair = |ui: &mut egui::Ui, label: String, value: &str| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(label).small());
                            cut_text(ui, |ui| ui.label(egui::RichText::new(value).small().strong())).on_hover_text(value);
                        });
                    };
                    if !self.recipe.camera_profile.is_empty() {
                        pair(
                            ui,
                            tr(lang, "Camera profile").to_string(),
                            &self.recipe.camera_profile,
                        );
                    }
                    if let Some(look) = look.as_ref().filter(|l| !l.name.is_empty()) {
                        pair(ui, tr(lang, "Creative profile").to_string(), &look.name);
                        // Named, not hidden: a Look is colour data (v1.17.0) —
                        // its creative colour table renders when Camera Raw's
                        // install carries it (`dcp::find_look_table`,
                        // answered once per process) and the Look is at full
                        // amount, the render's own two conditions; its baked
                        // tone curve and sliders never do. A panel that showed
                        // the name without saying which half arrived would be
                        // claiming the whole profile.
                        let line = if look.table.is_empty() {
                            tr(lang, "Its baked tone curve and sliders do not render")
                        } else if (look.amount - 1.0).abs() <= 1e-3
                            && autoshade::dcp::find_look_table(&look.table).is_ok()
                        {
                            tr(lang, "Its creative colour table renders; its baked tone curve and sliders do not")
                        } else {
                            tr(lang, "Neither its creative colour table nor its baked tone curve and sliders render")
                        };
                        steady_note(ui, line);
                    }
                }
                if self.recipe.passthrough.is_empty() {
                    return;
                }
                ui.add_space(SPACE_MD);
                // In PASSTHROUGH_CRS order (Adobe's own grouping), which is
                // also the order the writer emits — one order everywhere, so
                // the panel and the sidecar read the same way.
                let rows = |ui: &mut egui::Ui, caption: Option<&str>, keys: &[&str]| {
                    let present: Vec<(&str, &str)> = keys
                        .iter()
                        .filter_map(|k| {
                            self.recipe.passthrough.get(*k).map(|v| (*k, v.as_str()))
                        })
                        .collect();
                    if present.is_empty() {
                        return;
                    }
                    if let Some(caption) = caption {
                        steady_note(ui, caption);
                    }
                    for (key, value) in present {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(format!("crs:{key}")).small());
                            cut_text(ui, |ui| ui.label(egui::RichText::new(value).small().strong())).on_hover_text(value);
                        });
                    }
                };
                // Every carried key, in the block's own order. The partition
                // this used to make had two groups because the profile NAME was
                // carried alongside the solver's bookkeeping; F7 made the name
                // an owned control shown above, so what is left is one block
                // with one caption.
                rows(ui, Some(tr(lang, "Upright solver bookkeeping")), &autoshade::xmp::PASSTHROUGH_CRS);
                ui.add_space(SPACE_SM);
                // A `steady_note` like every other note of the column: as a
                // plain label it wrapped at the real width, so it lost a line
                // — and everything under it rose 12 px — as the panel was
                // dragged wider (found 2026-11-19, the first time a layout
                // check laid a recipe with carried keys).
                steady_note(ui, tr(lang, "Carried through to the sidecar unchanged; AutoShade never interprets these"));
            });
        changed
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_crop(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang;
        let mut changed = false;

        // --- 裁剪 + 拉直: recipe.crop / straighten_deg (export + XMP paths) ---
        ui.add_space(SPACE_MD);
        // The `framing` family IS this section — crop rectangle plus
        // straighten angle — so the dot is read straight off the registry
        // (R25 P8, the same derivation as every other section's).
        let crop_active = CONTROL_FAMILIES
            .iter()
            .filter(|f| f.name == "framing")
            .any(|f| family_is_active(f, &self.recipe));
        card_fold(ui, egui::CollapsingHeader::new(section_title(tr(lang, "Crop"), crop_active))
            .id_salt("sec_crop")
            .default_open(false)
            , |ui| {
                // The two verbs share the row as equal cells and the aspect
                // preset sits under them on a captioned row of its own
                // (2026-09-27): a 70 px combo between two own-width verbs was
                // the one three-item row in this panel.
                ui.horizontal(|ui| {
                    let cell = columns(ui, 2);
                    // ✓ (geometric) — same finish-glyph as 「✓ Apply」; the
                    // emoji ✅ was the odd one out of the check family.
                    let label = if self.crop_mode { tr(lang, "✓ Done") } else { tr(lang, "Enter crop") };
                    if action_in(ui, cell, true, label).clicked() {
                        let on = !self.crop_mode;
                        self.disarm_tools();
                        self.set_crop_mode(on);
                    }
                    if action_in(ui, cell, true, tr(lang, "Clear crop")).clicked()
                        && self.recipe.crop.take().is_some()
                    {
                        // Through the panel's own change path: clamp + dirty,
                        // so the crop-restricted histogram/clipping refresh.
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Aspect"), &[]);
                    let prev_aspect = self.crop_aspect;
                    egui::ComboBox::from_id_salt("crop_aspect")
                        .selected_text(tr(lang, CROP_ASPECTS[self.crop_aspect].0))
                        .width(rest_of_row(ui))
                        .show_ui(ui, |ui| {
                            for (i, (name, _)) in CROP_ASPECTS.iter().enumerate() {
                                ui.selectable_value(&mut self.crop_aspect, i, tr(lang, name));
                            }
                        });
                    // LR applies a picked preset to the box IMMEDIATELY — the
                    // combo used to only arm the ratio for the NEXT handle
                    // drag, so the UI said 4:5 while preview/export kept the
                    // old shape (D13). Consumed in handle_crop, where the
                    // view dims live — and armed ONLY while the crop tool is
                    // up: with the tool away the flag would survive until
                    // some later session's crop entry and rewrite the box as
                    // a surprise (Codex batch-38); tool-off keeps the old
                    // arm-for-the-next-drag meaning.
                    if self.crop_aspect != prev_aspect && self.crop_mode {
                        self.crop_aspect_pending = true;
                    }
                });
                // Straighten: rotate + auto-crop (engine rotate_straighten);
                // the preview shows exactly the export geometry. Fine class:
                // levelling needs 0.1°, not the wide-range integer snap.
                changed |= Self::slider_fine(
                    ui,
                    lang,
                    tr(lang, "Straighten (°)"),
                    &mut self.recipe.straighten_deg,
                    -45.0,
                    45.0,
                    0.0,
                );
                explainer(ui, lang, tr(lang, "Once in (R): drag corner/edge handles to resize, drag inside to move, drag OUTSIDE the box (or the canvas border while the box is full-frame) to rotate-straighten; arrows nudge the box, Enter commits; preview, export and XMP all match. Straighten auto-crops the black corners."));
            });
        changed
    }

    /// Does the Local Masks header earn its ●? Exactly the rule the mask ROWS
    /// below use — [`mask_active`], the engine's own non-neutrality test plus the
    /// eye — applied over the list. The header used to carry `n_masks > 0`
    /// instead (R22 #16), which lit the dot for a list of muted or parked masks
    /// and said nothing the「Local Masks ({n})」count did not already say.
    pub(crate) fn masks_section_active(&self) -> bool {
        // R33 §G: the field is in this section and it MOVES PIXELS, so the
        // section's dot has to see it. `renderable()` is the engine's own
        // question, asked here for the same reason `mask_active` is — one
        // rule, so the dot and the render cannot disagree.
        (self.colour_field_row() && self.recipe.colour_field.as_ref().is_some_and(|f| f.renderable()))
            || self.recipe.masks.iter().any(mask_active)
    }

    /// Does Local Masks draw the colour field's row? The field is part of the
    /// base look and renders before the manual layer, so it is not among what
    /// the panels edit while the manual layer is in focus.
    pub(crate) fn colour_field_row(&self) -> bool {
        self.recipe.colour_field.is_some() && !self.over_the_base()
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included). Crate-wide
    /// so a test can drive the mask rows alone, without the column's folds.
    pub(crate) fn dev_masks(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang;
        let mut changed = false;

        // Geometry ends here — local adjustments and management below.
        // (Group boundary — see the Detail section's comment.)
        // #14b, group 3: masks and the pixel-level tools they reach.
        group_caption(ui, tr(lang, "Local & Pixel"));
        // --- 局部调整: manual masks — the SAME recipe.masks the AI writes -----
        let n_masks = self.recipe.masks.len();
        let n_masks_s = n_masks.to_string();
        card_fold(ui, egui::CollapsingHeader::new(section_title(
            &trf(lang, "Local Masks ({n})", &[("n", &n_masks_s)]),
            self.masks_section_active(),
        ))
        .id_salt("sec_local")
        .default_open(false)
        , |ui| {
            // R38: three equal cells — three free-width toggles in a
            // non-wrapping row overran the default panel width in English.
            ui.horizontal(|ui| {
                let cell = columns(ui, 3);
                let lin_armed = matches!(self.placing_mask, Some((MaskKind::Linear, PlaceTarget::NewMask)));
                if toggle_in(ui, cell, lin_armed, tr(lang, "＋ Linear")).on_hover_text(tr(lang, "Drag on the image: start = fully-applied side, end = unaffected side (Shift = horizontal/vertical)")).clicked() {
                    self.disarm_tools();
                    if !lin_armed {
                        self.placing_mask = Some((MaskKind::Linear, PlaceTarget::NewMask));
                        self.status = tr(lang, "Drag on the image to draw a linear gradient (start fully applied → end unaffected; Shift = axis lock)").into();
                    }
                }
                let rad_armed = matches!(self.placing_mask, Some((MaskKind::Radial, PlaceTarget::NewMask)));
                if toggle_in(ui, cell, rad_armed, tr(lang, "＋ Radial")).on_hover_text(tr(lang, "Drag on the image to draw an elliptical area")).clicked() {
                    self.disarm_tools();
                    if !rad_armed {
                        self.placing_mask = Some((MaskKind::Radial, PlaceTarget::NewMask));
                        self.status = tr(lang, "Drag on the image to draw a radial (elliptical) area").into();
                    }
                }
                // LR's most-used local tool, finally: free-form brush →
                // Bitmap mask (the raster carrier + bilinear sampler + cache
                // all pre-existed; this wires the paint canvas into
                // recipe.masks — see start_mask_brush / commit_mask_brush).
                let brush_armed = matches!(self.mask_brush, Some((None, _)));
                if toggle_in(ui, cell, brush_armed, tr(lang, "🖌 Brush"))
                    .on_hover_text(tr(lang, "Paint a free-form mask (drag the 「Brush size」 slider, or press [ / ]); 「Apply」 bakes it into a new mask"))
                    .clicked()
                {
                    if brush_armed {
                        self.disarm_tools();
                    } else if self.base_preview.is_some() {
                        self.start_mask_brush(None);
                    }
                }
            });
            // Brush-session controls (create OR raster-edit): erase toggle +
            // the bake/cancel pair. Lives up here so it is visible whichever
            // row armed the session.
            if let Some((target, erase)) = self.mask_brush {
                ui.horizontal(|ui| {
                    let cell = columns(ui, 3);
                    if toggle_in(ui, cell, erase, tr(lang, "Erase"))
                        .on_hover_text(tr(lang, "Strokes remove from the selection instead of adding"))
                        .clicked()
                    {
                        self.mask_brush = Some((target, !erase));
                    }
                    if primary_in(ui, cell, true, tr(lang, "✓ Apply")).clicked() {
                        self.commit_mask_brush();
                    }
                    if action_in(ui, cell, true, tr(lang, "✕ Cancel")).clicked() {
                        self.disarm_tools();
                    }
                });
                // #9: the radius belongs AT THE TOOL. This is the same
                // `self.brush` the Retouch panel's slider drives (and the
                // `[` / `]` keys) — one session block covers both arms, the
                // 「＋ Brush」 above and 「🖌 Edit raster」 down in the mask row.
                // Outside the row closure: that closure holds `&mut self`.
                self.brush_size_slider(ui);
            }
            // --- AI segmentation → bitmap masks (gap batch A②) ---------------
            ui.horizontal(|ui| {
                // CAPABILITY, not just state: without the python sidecar on
                // disk these two can only fail, so the button says so up front
                // instead of spending the click on a "not found at …" toast.
                let has_helper = segment_helper_available();
                let can_seg = !self.busy && self.base_preview.is_some() && has_helper;
                let cell = columns(ui, 2);
                let missing = tr(lang,
                    "This feature needs AutoShade's Python helper, which this download does not include. Install the full package, or (advanced) set AUTOSHADE_SEGMENT_SCRIPT to the path of segment.py",
                );
                // 🤖 on BOTH (#4): one prefix marks every AI verb app-wide, and
                // 「☁ AI select sky」 was the lone exception — a weather glyph
                // where its twin one row over already wore the robot. The
                // tooltip carries the AI-panel cross-reference, but only on the
                // arm that CAN run: a missing-sidecar message must stay about
                // the missing sidecar.
                if action_in(ui, cell, can_seg, tr(lang, "🤖 Select subject"))
                    // R29 B4: the model, its dependencies and its download size
                    // all changed with the user's ruling of 2026-08-21, and the
                    // FALLBACK is named because a machine without torchvision
                    // gets a materially softer mask and would otherwise have no
                    // way to know which model drew it.
                    .on_hover_text(if has_helper { ai_xref(lang, tr(lang,
                        "BiRefNet salient-subject segmentation → bitmap mask (Python helper: pip install torchvision timm einops; first run auto-downloads a ~444MB model; without them it falls back to U²-Net / pip install rembg, whose edges are softer)",
                    )) } else { missing.to_string() })
                    .clicked()
                {
                    self.start_segment("subject", "Subject");
                }
                if action_in(ui, cell, can_seg, tr(lang, "🤖 Select sky"))
                    .on_hover_text(if has_helper { ai_xref(lang, tr(lang,
                        "OneFormer-ADE20K sky segmentation → bitmap mask (Python helper: pip install transformers; first run auto-downloads a ~880MB model)",
                    )) } else { missing.to_string() })
                    .clicked()
                {
                    self.start_segment("sky", "Sky");
                }
            });
            // Empty state: an open section with zero rows looked like a bug;
            // one quiet line says where masks come from.
            if n_masks == 0 {
                ui.add_space(SPACE_XS);
                steady_note(ui, tr(lang, "No masks yet — draw one with the tools above; AI Analyze adds its own too."));
            }
            // Mask list: click to select (shows overlay + sliders), 🗑 deletes;
            // HOVERING a row previews that mask's coverage without selecting.
            // hover_mask lives ONE frame: update() takes it each frame and this
            // list re-sets it while the cursor is on a row — so leaving the
            // panel, collapsing this section or switching photos all fall back
            // to the selection with no stale index to chase.
            // Reorder is a dedicated ☰ grip per row (the ONLY drag source),
            // NOT the row itself: `dnd_drag_source` overlays its contents with
            // a drag-sensing interact (grab cursor), so wrapping the whole row
            // made the slightest press-move float the row instead of selecting
            // it (user-reported "click moves instead of selects"). Grip drags,
            // row body clicks — the drop TARGET stays the whole row. egui
            // clears the payload on release/Esc itself, and while a drag is in
            // flight `hovered()` is false everywhere, so the hover preview
            // pauses instead of churning the coverage overlay.
            let mut delete: Option<usize> = None;
            let mut toggle_eye: Option<usize> = None;
            let mut dropped: Option<(usize, usize)> = None; // (from, insert-before)
            for i in 0..n_masks {
                let row_resp = ui
                    .horizontal(|ui| {
                        let m = &self.recipe.masks[i];
                        let kind = match m.range {
                            Some(RangeMask::Luminance { .. }) => {
                                tr(self.lang, "Luminance range")
                            }
                            Some(RangeMask::Color { .. }) => tr(self.lang, "Color range"),
                            None => match m.mask {
                                MaskGeometry::Linear { .. } => tr(self.lang, "Linear"),
                                MaskGeometry::Shaped { .. } => tr(self.lang, "Shaped gradient"),
                                MaskGeometry::Radial { .. } => tr(self.lang, "Radial"),
                                MaskGeometry::Bitmap { .. } => tr(self.lang, "Bitmap"),
                                MaskGeometry::Brush { .. } => tr(self.lang, "Brush"),
                                // Named "AI" and never "Sky"/"Subject": the row
                                // must not read as Lightroom's own mask. What it
                                // draws is our segmenter's re-derivation, and the
                                // overlay badge plus the import line carry the
                                // rest of that sentence (R27 Batch-5).
                                MaskGeometry::AiMask { .. } => tr(self.lang, "AI"),
                            },
                        };
                        // A user-given name wins; else a reverse-fit zone shows
                        // its localised role label; else the generic placeholder.
                        let base: &str = if !m.name.is_empty() {
                            m.name.as_str()
                        } else if let Some(en) = m.role.en_name() {
                            tr(self.lang, en)
                        } else {
                            tr(self.lang, "mask")
                        };
                        // The activity dot IS the engine's own rule
                        // (util::mask_active → render::engine_active): a parked
                        // mask looks parked, a working one shows ● — a 64-row
                        // list where the two were indistinguishable was a real
                        // navigation cost. The SECTION header reads the same
                        // helper over the whole list (masks_section_active), so
                        // the two dots cannot drift apart again (R22 #16).
                        let active = mask_active(m);
                        let enabled = m.enabled;
                        // L08: a dead raster renders INERT (the engine skips
                        // it with a stderr-only warning) while this row still
                        // read "enabled" — the ⚠ puts the fact on the row.
                        // Muted/parked masks skip the probe: nothing renders.
                        let dead = if active {
                            autoshade::render::dead_bitmap_rasters(m)
                        } else {
                            Vec::new()
                        };
                        let label = format!("{base} · {kind}");
                        // A muted mask's whole row is dimmed, marks included;
                        // a working one wears its marks in their own colours —
                        // the activity dot in the accent, as the section
                        // header's is, and the warning in the warning colour.
                        let ink = |t: &str, colour: Option<egui::Color32>| {
                            let t = egui::RichText::new(t);
                            match colour {
                                _ if !enabled => t.weak(),
                                Some(c) => t.color(c),
                                None => t,
                            }
                        };
                        let dot_ink = self.theme.colors().accent_text;
                        let warn_ink = ui.visuals().warn_fg_color;
                        let dead_hint = (!dead.is_empty()).then(|| {
                            trf(
                                lang,
                                "bitmap raster unreadable ({list}) — this mask currently has NO effect",
                                &[("list", &dead.join(", "))],
                            )
                        });
                        let selected = self.sel_mask == Some(i);
                        ui.dnd_drag_source(ui.id().with(("mask_row", i)), i, |ui| {
                            ui.label("☰");
                        })
                        .response
                        .on_hover_text(tr(self.lang, "Drag to reorder"));
                        // The eye: Lightroom's lossless mute. Amount-to-0 as a
                        // mute destroyed the tuned value; this keeps it.
                        if glyph_toggle(ui, enabled, "👁")
                            .on_hover_text(tr(
                                self.lang,
                                "Show/mute this mask without losing its settings",
                            ))
                            .clicked()
                        {
                            toggle_eye = Some(i);
                        }
                        // The name takes what the marks and the 🗑 leave, and is
                        // cut there (2026-11-19; `row_ending_in`). The marks
                        // were the tail of the name's own text, so a cut name
                        // would have lost them — and the row was as wide as
                        // its name: with a luminance range the English row
                        // stood 41 px past the column, the Chinese one 12.
                        let (bin, mut row) = row_ending_in(
                            ui,
                            |ui| {
                                let bin = glyph(ui, true, "🗑").on_hover_text(tr(
                                    lang,
                                    "Delete this mask (its stack order shifts the ones below)",
                                ));
                                if let Some(hint) = &dead_hint {
                                    ui.label(ink("⚠", Some(warn_ink))).on_hover_text(hint);
                                }
                                if active {
                                    ui.label(ink("●", Some(dot_ink)));
                                }
                                bin
                            },
                            |ui| ui.selectable_label(selected, ink(&label, None)),
                        );
                        if let Some(hint) = &dead_hint {
                            row = row.on_hover_text(hint);
                        }
                        if row.hovered() {
                            self.hover_mask = Some(i);
                        }
                        if row.clicked() {
                            self.sel_mask =
                                if self.sel_mask == Some(i) { None } else { Some(i) };
                            // Component selection belongs to ONE mask's list.
                            self.sel_component = None;
                            self.overlay_stale = true; // coverage follows the selection
                            // EVERY index-armed tool follows the selection —
                            // the colour sampler was fixed first, then the
                            // same class recurred for ↻ Redraw /
                            // add-component / the raster-edit brush, whose
                            // arming indicators all live inside the
                            // selected-mask block (L06#3). The single owner
                            // sits beside remap_mask_indices; the brush
                            // teardown discards user paint, so it is said.
                            if self.disarm_selection_bound_tools(self.sel_mask) {
                                let t = tr(
                                    self.lang,
                                    "the raster-edit brush session ended — you selected another mask; its unbaked strokes were discarded",
                                );
                                self.toast(ToastKind::Error, t.to_string());
                            }
                        }
                        if bin.clicked() {
                            delete = Some(i);
                        }
                    })
                    .response;
                // A grip being dragged over this row: mark the insertion edge
                // (above/below the row midline) and take the drop. The whole
                // row rect is the drop zone, so aiming needs no precision.
                if let (Some(from), Some(p)) =
                    (row_resp.dnd_hover_payload::<usize>(), ui.ctx().pointer_interact_pos())
                {
                    let below = p.y > row_resp.rect.center().y;
                    let y = if below { row_resp.rect.max.y } else { row_resp.rect.min.y };
                    ui.painter().hline(
                        row_resp.rect.x_range(),
                        y,
                        egui::Stroke::new(2.0, ui.visuals().selection.bg_fill),
                    );
                    let insert = if below { i + 1 } else { i };
                    if row_resp.dnd_release_payload::<usize>().is_some() {
                        dropped = Some((*from, insert));
                    }
                }
            }
            if let Some((from, insert)) = dropped
                // Bounds re-checked at APPLY time: the payload index was
                // captured at drag start, and the list can shrink mid-drag
                // (Ctrl+Z, an async AI result) — a stale `from` would panic
                // in Vec::remove.
                && from < self.recipe.masks.len()
                && insert <= self.recipe.masks.len()
                && insert != from
                && insert != from + 1
            {
                let (to, remap) = reorder_move(from, insert);
                let m = self.recipe.masks.remove(from);
                self.recipe.masks.insert(to, m);
                self.remap_mask_indices(|s| Some(remap(s)));
                self.overlay_stale = true;
                changed = true;
            }
            if let Some(i) = toggle_eye {
                // A recipe mutation like any slider: develop + overlay follow,
                // and commit_if_settled makes it one undo step.
                self.recipe.masks[i].enabled = !self.recipe.masks[i].enabled;
                self.overlay_stale = true;
                changed = true;
            }
            if let Some(i) = delete {
                self.recipe.masks.remove(i);
                self.remap_mask_indices(|s| {
                    if s == i {
                        None
                    } else if s > i {
                        Some(s - 1)
                    } else {
                        Some(s)
                    }
                });
                self.overlay_stale = true;
                changed = true;
            }
            // R33 §G. The colour field, in the Masks section because that is
            // where a photographer looks for "what else is local about this
            // photo" — one row, never a list: a recipe holds at most one.
            //
            // Its own row rather than a mask entry, because it is not a mask:
            // it has no geometry to select, no coverage to preview and no
            // stack position to drag. Three controls, which are the three
            // questions a user actually has about it — is it on, how much of
            // it, and get rid of it.
            if self.colour_field_row() {
                ui.add_space(SPACE_XS);
                let mut remove_field = false;
                ui.horizontal(|ui| {
                    let field = self.recipe.colour_field.as_mut().expect("just checked");
                    if glyph_toggle(ui, field.enabled, "👁")
                        .on_hover_text(tr(
                            lang,
                            "Show/mute the colour field without losing its amount",
                        ))
                        .clicked()
                    {
                        field.enabled = !field.enabled;
                        changed = true;
                    }
                    let label = format!(
                        "▦ {} · {}",
                        tr(lang, "Colour field"),
                        tr(lang, "engine-only"),
                    );
                    let label = if field.enabled {
                        egui::RichText::new(label)
                    } else {
                        egui::RichText::new(label).weak()
                    };
                    // Laid as a mask's row is, so its 🗑 stands under theirs.
                    let (bin, _) = row_ending_in(
                        ui,
                        |ui| glyph(ui, true, "🗑").on_hover_text(tr(lang, "Remove the colour field")),
                        |ui| {
                            ui.label(label).on_hover_text(tr(
                                lang,
                                "A smooth local colour/tone field the reverse fit solved. It renders here and in every export from this app; classic XMP has no way to carry it, so Lightroom sees the rest of this recipe without it.",
                            ))
                        },
                    );
                    if bin.clicked() {
                        remove_field = true;
                    }
                });
                let field = self.recipe.colour_field.as_mut().expect("just checked");
                // Through the shared slider (its look, reset to the solved
                // field's full amount, ↑/↓) — it was the one bare egui slider.
                let enabled = field.enabled;
                if ui
                    .add_enabled_ui(enabled, |ui| {
                        Self::slider_pct(ui, lang, tr(lang, "Amount"), &mut field.amount, 1.0, 1.0)
                    })
                    .inner
                {
                    changed = true;
                }
                if remove_field {
                    self.recipe.colour_field = None;
                    changed = true;
                }
            }
            // Selected mask: its full slider set.
            if let Some(i) = self.sel_mask.filter(|&i| i < self.recipe.masks.len()) {
                ui.add_space(SPACE_MD);
                ui.horizontal(|ui| {
                    // The name edits a LOCAL buffer and commits one recipe
                    // mutation on focus loss (Enter included) — binding the
                    // TextEdit straight to the recipe pushed one undo step per
                    // keystroke, so "sky gradient" burned 12 history slots and
                    // Ctrl+Z walked the name back letter by letter. When the
                    // selection jumps to another row mid-edit, the pending
                    // rename commits to ITS OWN mask first — but only while
                    // that mask's name still equals the seed-time snapshot, so
                    // index shifts (delete/reorder) can never cross-commit.
                    if self.mask_name_buf.as_ref().is_none_or(|(j, ..)| *j != i) {
                        if let Some((j, orig, buf)) = self.mask_name_buf.take()
                            && let Some(prev) = self.recipe.masks.get_mut(j)
                            && prev.name == orig
                            && buf != orig
                        {
                            prev.name = buf;
                            changed = true;
                        }
                        let cur = self.recipe.masks[i].name.clone();
                        self.mask_name_buf = Some((i, cur.clone(), cur));
                    }
                    // R38: the name takes what the row leaves after the three
                    // squares beside it (⬆ ⬇ ⧉), so the row ends where the
                    // grid rows below it end. At a fixed 110 px, with the two
                    // switches also on this row, it ran 100 px past the panel
                    // — and the panel widened to fit, taking every row below
                    // it along.
                    //
                    // Nothing on the row is as wide as a word any more
                    // (2026-11-19): 「↻ Redraw」 stood here too for a linear or
                    // a radial mask, and that 110 was still the name's floor,
                    // so at the default width the row was 19 px wider than
                    // the column in Chinese and 38 in English. The verb has a
                    // row of its own under the switches, and the floor is the
                    // fields' own, which three squares cannot bring the name
                    // down to.
                    let reserve = 3.0 * (crate::buttons::row_h(ui) + ui.spacing().item_spacing.x);
                    // The frame's own margin (egui's 4 px each side) lies
                    // outside `desired_width`, so it comes off the budget too.
                    let name_margin = field_margin(ui);
                    let name_resp = {
                        let buf = &mut self.mask_name_buf.as_mut().expect("seeded above").2;
                        ui.add(
                            egui::TextEdit::singleline(buf)
                                .margin(name_margin)
                                .desired_width(
                                    (ui.available_width() - reserve - name_margin.sum().x).max(FIELD_W_MIN),
                                )
                                .hint_text(tr(lang, "Name")),
                        )
                    };
                    if name_resp.lost_focus()
                        && let Some((_, orig, buf)) = self.mask_name_buf.as_mut()
                        && *buf != self.recipe.masks[i].name
                    {
                        self.recipe.masks[i].name = buf.clone();
                        // Re-baseline the seed: a SECOND rename in this row
                        // must still cross-commit correctly on a row switch.
                        *orig = buf.clone();
                        changed = true;
                    }
                    // Mask ORDER is render semantics (masks stack sequentially;
                    // a later mask's range sees earlier masks' output) — so the
                    // list order is editable, not just cosmetic.
                    if glyph(ui, i > 0, "⬆")
                        .on_hover_text(tr(lang, "Move up (renders earlier)"))
                        .clicked()
                    {
                        self.recipe.masks.swap(i, i - 1);
                        self.remap_mask_indices(|s| {
                            Some(if s == i { i - 1 } else if s == i - 1 { i } else { s })
                        });
                        self.overlay_stale = true;
                        changed = true;
                    }
                    if glyph(ui, i + 1 < self.recipe.masks.len(), "⬇")
                        .on_hover_text(tr(lang, "Move down (renders later)"))
                        .clicked()
                    {
                        self.recipe.masks.swap(i, i + 1);
                        self.remap_mask_indices(|s| {
                            Some(if s == i { i + 1 } else if s == i + 1 { i } else { s })
                        });
                        self.overlay_stale = true;
                        changed = true;
                    }
                    // Duplicate: a second gradient with the same tuned ten
                    // sliders used to mean re-dragging and re-typing every
                    // value. Rasters are DETACHED copies (the version-load
                    // rule), so the twins never share a mutable file.
                    if glyph(ui, true, "⧉")
                        .on_hover_text(tr(lang, "Duplicate this mask (bitmap rasters are copied, so the copies stay independent)"))
                        .clicked()
                    {
                        if self.recipe.masks.len() >= 64 {
                            let t = tr(lang, "mask limit reached (64) — delete one first");
                            self.toast(ToastKind::Error, t.to_string());
                        } else {
                            let mut clone = self.recipe.masks[i].clone();
                            if let Some(p) = self.src_path.as_deref() {
                                let mut tmp = EditRecipe { masks: vec![clone], ..Default::default() };
                                autoshade::store::detach_rasters(p, &mut tmp, "mask-dup");
                                clone = tmp.masks.remove(0);
                            }
                            if !clone.name.is_empty() {
                                clone.name = format!("{} 2", clone.name);
                            }
                            self.recipe.masks.insert(i + 1, clone);
                            self.remap_mask_indices(|s| Some(if s > i { s + 1 } else { s }));
                            self.sel_mask = Some(i + 1);
                            self.sel_component = None;
                            self.overlay_stale = true;
                            // The remap maps an armed Redraw(i)/brush(i) to
                            // ITSELF (s > i is false at s == i) while the
                            // selection jumps to the copy — armed on the
                            // original, pointed at the duplicate (L06#3's
                            // second instance). Selection moved ⇒ same rule.
                            if self.disarm_selection_bound_tools(self.sel_mask) {
                                let t = tr(
                                    self.lang,
                                    "the raster-edit brush session ended — you selected another mask; its unbaked strokes were discarded",
                                );
                                self.toast(ToastKind::Error, t.to_string());
                            }
                            changed = true;
                        }
                    }
                });
                // R38: the two switches on their own row, under the verbs.
                ui.horizontal(|ui| {
                    // Inversion flips the mask's coverage — its Response.changed()
                    // must drive the develop + overlay like every other mask
                    // control (was silently discarded: the toggle mutated the
                    // recipe but never re-rendered until an unrelated edit).
                    if check(ui, &mut self.recipe.masks[i].inverted, tr(lang, "Invert")).changed() {
                        self.overlay_stale = true;
                        changed = true;
                    }
                    // ONE view switch, not a property of this row (R22 #16): it
                    // is the same flag the O key toggles, and
                    // `refresh_mask_overlay` (canvas.rs) always draws whichever
                    // mask is hovered-or-selected. Sitting in the selected-mask
                    // row is right — that IS the mask it draws — but 「Overlay」
                    // beside 「Invert」 (and, before R38, 「↻ Redraw」 and the
                    // ⬆/⬇ order buttons) reads as
                    // per-mask state that would be remembered per mask. The
                    // label now says what it is, in the same words the F1 sheet
                    // uses for the O key ("Toggle mask overlay").
                    if check(ui, &mut self.show_mask_overlay, tr(lang, "Show mask overlay"))
                        .on_hover_text(tr(lang, "One view switch shared by every mask (shortcut O): shows the hovered-or-selected mask's actual coverage as a red semi-transparent overlay (geometry × range × strength)"))
                        .changed()
                    {
                        self.overlay_stale = true;
                    }
                });
                // --- Shapes（组件）: compose extra geometry onto this mask —
                // Lightroom's Add / Subtract / Intersect grammar. Every native
                // shape projects through the same composition spelling; only
                // Bitmap components remain a named geometry loss.
                //
                // Two rows since 2026-11-17: the mode dropdown takes the rest
                // of its label's row, and the two shapes are two cells of the
                // grid under it, armed like the tools above. As one row —
                // label, a 96 px dropdown, two own-width labels — it was the
                // widest row of the column: 5 px past its card in English at
                // the default width, 13 px in Chinese at the old 280 floor,
                // and the two shapes read as plain text beside a control.
                //
                // Since 2026-12-19 the shapes are ONE list of parts — part 1
                // the base shape, then each component — and the geometry
                // controls under the list (↻ Redraw, feather, angle, flip)
                // act on the SELECTED part. Before, they always changed the
                // base: a component's feather / angle / flip was fixed at
                // creation, and the base could not be removed at all.
                {
                    ui.horizontal(|ui| {
                        row_label(ui, tr(lang, "Shapes"), &mask_row_names(lang));
                        let mode_label = |m: autoshade::recipe::MaskCombine| match m {
                            autoshade::recipe::MaskCombine::Add => tr(lang, "＋ Add"),
                            autoshade::recipe::MaskCombine::Subtract => tr(lang, "－ Subtract"),
                            autoshade::recipe::MaskCombine::Intersect => tr(lang, "∩ Intersect"),
                        };
                        egui::ComboBox::from_id_salt("comp_mode")
                            .selected_text(mode_label(self.component_mode))
                            .width(rest_of_row(ui))
                            .show_ui(ui, |ui| {
                                for m in [
                                    autoshade::recipe::MaskCombine::Add,
                                    autoshade::recipe::MaskCombine::Subtract,
                                    autoshade::recipe::MaskCombine::Intersect,
                                ] {
                                    ui.selectable_value(&mut self.component_mode, m, mode_label(m));
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        let cell = columns(ui, 2);
                        let mode = self.component_mode;
                        let lin_armed = matches!(
                            self.placing_mask,
                            Some((MaskKind::Linear, PlaceTarget::Component(j, _))) if j == i
                        );
                        if toggle_in(ui, cell, lin_armed, tr(lang, "Linear"))
                            .on_hover_text(tr(lang, "Drag on the image to add a linear shape to THIS mask"))
                            .clicked()
                        {
                            self.disarm_tools();
                            if !lin_armed {
                                self.placing_mask =
                                    Some((MaskKind::Linear, PlaceTarget::Component(i, mode)));
                                self.status = tr(lang, "Drag on the image: the new shape composes onto this mask").into();
                            }
                        }
                        let rad_armed = matches!(
                            self.placing_mask,
                            Some((MaskKind::Radial, PlaceTarget::Component(j, _))) if j == i
                        );
                        if toggle_in(ui, cell, rad_armed, tr(lang, "Radial"))
                            .on_hover_text(tr(lang, "Drag on the image to add an elliptical shape to THIS mask"))
                            .clicked()
                        {
                            self.disarm_tools();
                            if !rad_armed {
                                self.placing_mask =
                                    Some((MaskKind::Radial, PlaceTarget::Component(i, mode)));
                                self.status = tr(lang, "Drag on the image: the new shape composes onto this mask").into();
                            }
                        }
                    });
                    let kind_label = |g: &MaskGeometry| match g {
                        MaskGeometry::Linear { .. } => tr(lang, "Linear"),
                        MaskGeometry::Shaped { .. } => tr(lang, "Shaped gradient"),
                        MaskGeometry::Radial { .. } => tr(lang, "Radial"),
                        MaskGeometry::Bitmap { .. } => tr(lang, "Bitmap"),
                        MaskGeometry::Brush { .. } => tr(lang, "Brush"),
                        MaskGeometry::AiMask { .. } => tr(lang, "AI"),
                    };
                    let n_comp = self.recipe.masks[i].components.len();
                    // `Some(None)` = delete the base, `Some(Some(c))` = component c.
                    let mut del_part: Option<Option<usize>> = None;
                    // The list shows once there is more than one part: a
                    // one-shape mask IS its row above, and its delete is the
                    // mask's own 🗑.
                    if n_comp > 0 {
                        // Part 1: the base shape. No mode (nothing before it
                        // to combine with) and no Invert of its own here —
                        // the mask's Invert above flips the whole result.
                        ui.horizontal(|ui| {
                            let selected = self.sel_component.is_none_or(|c| c >= n_comp);
                            let promote = mask_without_base(&self.recipe.masks[i]);
                            let (bin, name) = row_ending_in(
                                ui,
                                |ui| {
                                    let bin = glyph(ui, promote.is_ok(), "🗑");
                                    match promote {
                                        Ok(_) => bin.on_hover_text(tr(lang, "Delete this shape: the next shape becomes the first")),
                                        Err(why) => bin.on_disabled_hover_text(tr(lang, why)),
                                    }
                                },
                                |ui| {
                                    ui.selectable_label(selected, format!("1  {}", kind_label(&self.recipe.masks[i].mask)))
                                        .on_hover_text(tr(lang, "Select this shape: its knobs show on the image and the controls below change it"))
                                },
                            );
                            if name.clicked() {
                                self.sel_component = None;
                            }
                            if bin.clicked() {
                                del_part = Some(None);
                            }
                        });
                    }
                    for c in 0..n_comp {
                        ui.horizontal(|ui| {
                            let comp = &self.recipe.masks[i].components[c];
                            // Number and kind only: the mode is the dropdown
                            // beside it, and a ＋/－/∩ in front of the kind cut
                            // the name to 「Lin…」 at the default width.
                            let kind = kind_label(&comp.geometry);
                            let selected = self.sel_component == Some(c);
                            let (mut mode, mut inverted) = (comp.mode, comp.inverted);
                            // The shape's name takes what its controls leave and
                            // is cut there (2026-11-19; `row_ending_in`). Laid
                            // name-first at its own width, the English row put
                            // its 🗑 33 px past the column.
                            let (bin, name) = row_ending_in(
                                ui,
                                |ui| {
                                    let bin = glyph(ui, true, "🗑")
                                        .on_hover_text(tr(lang, "Delete this shape"));
                                    check(ui, &mut inverted, tr(lang, "Invert"));
                                    egui::ComboBox::from_id_salt(("comp_row_mode", c))
                                        .selected_text(match mode {
                                            autoshade::recipe::MaskCombine::Add => tr(lang, "Add"),
                                            autoshade::recipe::MaskCombine::Subtract => tr(lang, "Subtract"),
                                            autoshade::recipe::MaskCombine::Intersect => tr(lang, "Intersect"),
                                        })
                                        .width(88.0)
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut mode, autoshade::recipe::MaskCombine::Add, tr(lang, "Add"));
                                            ui.selectable_value(&mut mode, autoshade::recipe::MaskCombine::Subtract, tr(lang, "Subtract"));
                                            ui.selectable_value(&mut mode, autoshade::recipe::MaskCombine::Intersect, tr(lang, "Intersect"));
                                        });
                                    bin
                                },
                                |ui| {
                                    ui.selectable_label(selected, format!("{}  {kind}", c + 2))
                                        .on_hover_text(tr(lang, "Select this shape: its knobs show on the image and the controls below change it"))
                                },
                            );
                            if name.clicked() {
                                self.sel_component = Some(c);
                            }
                            let comp = &mut self.recipe.masks[i].components[c];
                            if (mode, inverted) != (comp.mode, comp.inverted) {
                                (comp.mode, comp.inverted) = (mode, inverted);
                                self.overlay_stale = true;
                                changed = true;
                            }
                            if bin.clicked() {
                                del_part = Some(Some(c));
                            }
                        });
                    }
                    if let Some(part) = del_part
                        && self.delete_mask_part(i, part)
                    {
                        changed = true;
                    }
                    // A ↻ Redraw armed on another part would rewrite THAT part on
                    // the next drag while this one is highlighted: it dies with
                    // the selection, like an armed tool on another mask.
                    if matches!(
                        self.placing_mask,
                        Some((_, PlaceTarget::Redraw(j, p))) if j == i && p != self.sel_component
                    ) {
                        self.placing_mask = None;
                        self.place_start = None;
                    }
                    if n_comp > 0 {
                        explainer(ui, lang, tr(lang, "Shapes compose in order onto the first one. Select a shape to drag its knobs on the image and change it with the controls below. Linear, radial, brush and AI components export to Lightroom; bitmap components have a named loss."));
                    }
                }
                // The part the geometry controls below act on: the selected
                // component, else the base shape.
                let part = self.sel_component.filter(|&c| c < self.recipe.masks[i].components.len());
                // A linear or a radial mask was placed by a drag, so it can be
                // dragged again — the one verb of its row, filling it
                // (2026-11-19; it stood beside the name until then). The
                // other geometries have nothing to drag: a raster and a brush
                // group are pixels; an AI mask's reference point is a MODEL
                // PROMPT, so "redraw" would mean re-running the segmenter,
                // not moving a shape; a shaped gradient's curve was measured
                // from a target, and redrawing its handles would keep a curve
                // measured for another span.
                let redraw_kind = match self.part_geometry(i, part) {
                    MaskGeometry::Linear { .. } => Some(MaskKind::Linear),
                    MaskGeometry::Radial { .. } => Some(MaskKind::Radial),
                    MaskGeometry::Bitmap { .. }
                    | MaskGeometry::Brush { .. }
                    | MaskGeometry::AiMask { .. }
                    | MaskGeometry::Shaped { .. } => None,
                };
                if let Some(kind) = redraw_kind {
                    let redraw_armed = matches!(
                        self.placing_mask,
                        Some((k, PlaceTarget::Redraw(j, p))) if k == kind && j == i && p == part
                    );
                    let clicked = ui
                        .horizontal(|ui| {
                            let cell = columns(ui, 1);
                            toggle_in(ui, cell, redraw_armed, tr(lang, "↻ Redraw"))
                                .on_hover_text(tr(lang, "Re-drag this mask's area on the image"))
                                .clicked()
                        })
                        .inner;
                    if clicked {
                        self.disarm_tools();
                        if !redraw_armed {
                            self.placing_mask = Some((kind, PlaceTarget::Redraw(i, part)));
                            self.status = tr(lang, "Re-drag this mask's area on the image").into();
                        }
                    }
                }
                // Radial geometry: edge feather (shown 0..100, LR's track) +
                // rotation + inside/outside flip — all engine-rendered.
                // Spelled out rather than through `part_geometry`, so the
                // borrow is of the recipe alone and the flags below stay free.
                let m = &mut self.recipe.masks[i];
                let part_geom = match part {
                    Some(c) => &mut m.components[c].geometry,
                    None => &mut m.mask,
                };
                if let MaskGeometry::Radial { feather, flipped, angle, .. } = part_geom {
                    // Each on a row of its own (2026-11-19). A slider takes the
                    // whole width of the row it is laid in, so 「Flip」 in one
                    // `horizontal` with 「Edge feather」 stood past the column —
                    // 97 px past a 320 px panel — and every row under it took the
                    // wider width: the sliders lost their numbers to the
                    // panel's clip, and the canvas was laid that far away.
                    let mut geo_ch = Self::slider_pct(
                        ui,
                        lang,
                        tr(lang, "Edge feather"),
                        feather,
                        1.0,
                        0.5,
                    );
                    // Rotation: the on-image grip (the knob parked above the
                    // ellipse) drags it too; the slider gives numeric entry.
                    // -179.9: clamp_geometry normalizes to (-180, 180], so a
                    // drag to the very left snapped the knob to +180 — the
                    // ellipse never moved, the knob teleported (L15-6; the
                    // hue-slider rule).
                    geo_ch |= Self::slider(
                        ui,
                        lang,
                        tr(lang, "Angle"),
                        angle,
                        -179.9,
                        180.0,
                        0.0,
                    );
                    geo_ch |= check(ui, flipped, tr(lang, "Flip"))
                        .on_hover_text(tr(
                            lang,
                            "Swap which side of the ellipse the adjustment affects (composes with Invert)",
                        ))
                        .changed();
                    if geo_ch {
                        self.overlay_stale = true;
                        changed = true;
                    }
                }
                // Raster tools: before these, a raster mask was completely
                // un-editable after creation — a clipped treeline's only
                // recourse was re-running the model to get the same raster.
                // Every op BAKES a freshly claimed raster and repoints (never
                // mutates the input file).
                //
                // The gate is "does this mask have PIXELS", not "is it a
                // `Bitmap`": the reverse-fit zones are Select Sky components
                // now and still ride an ordinary claimed PNG, while an AI mask
                // whose alpha has not resolved has nothing to open.
                //
                // They bake into the BASE shape's raster (`bake_mask_raster`,
                // `start_mask_brush`, `start_mask_refine` all name the mask
                // only), so they show while the base is the selected part.
                if part.is_none()
                    && autoshade::render::geometry_raster_path(&self.recipe.masks[i].mask).is_some()
                {
                    // R38: two aligned rows — the pair that opens a session
                    // or a full-size re-cut, then the three one-step
                    // morphologies — instead of five free-width buttons
                    // wrapping wherever the panel width fell.
                    ui.horizontal(|ui| {
                        let cell = columns(ui, 2);
                        let edit_armed = matches!(self.mask_brush, Some((Some(j), _)) if j == i);
                        if toggle_in(ui, cell, edit_armed, tr(lang, "🖌 Edit raster"))
                            .on_hover_text(tr(lang, "Brush-edit this mask: paint adds, 「Erase」 removes, 「Apply」 bakes"))
                            .clicked()
                        {
                            if edit_armed {
                                self.disarm_tools();
                            } else {
                                self.start_mask_brush(Some(i));
                            }
                        }
                        if action_in(ui, cell, !self.busy, tr(lang, "Full-res refine"))
                            .on_hover_text(tr(lang, "Re-cut this mask against the FULL-resolution source (guided filter). Preview-res AI masks smear their boundary at export — this snaps it to real edges. Decodes the full-size source; takes a few seconds."))
                            .clicked()
                        {
                            self.start_mask_refine(i);
                        }
                    });
                    ui.horizontal(|ui| {
                        let cell = columns(ui, 3);
                        if action_in(ui, cell, true, tr(lang, "Soften"))
                            .on_hover_text(tr(lang, "Soften the mask boundary one step (bakes a new raster; repeat for more)"))
                            .clicked()
                        {
                            self.bake_mask_raster(
                                i,
                                |g| {
                                    let s = (g.width().max(g.height()) as f32 / 400.0).max(1.0);
                                    autoshade::render::feather_mask(g, s)
                                },
                                "mask-edit",
                            );
                        }
                        if action_in(ui, cell, true, tr(lang, "Expand"))
                            .on_hover_text(tr(lang, "Grow the selection one step (bakes a new raster)"))
                            .clicked()
                        {
                            self.bake_mask_raster(
                                i,
                                |g| {
                                    let r = (g.width().max(g.height()) / 500).max(2) as i32;
                                    autoshade::render::morph_mask(g, r)
                                },
                                "mask-edit",
                            );
                        }
                        if action_in(ui, cell, true, tr(lang, "Contract"))
                            .on_hover_text(tr(lang, "Shrink the selection one step (bakes a new raster)"))
                            .clicked()
                        {
                            self.bake_mask_raster(
                                i,
                                |g| {
                                    let r = (g.width().max(g.height()) / 500).max(2) as i32;
                                    autoshade::render::morph_mask(g, -r)
                                },
                                "mask-edit",
                            );
                        }
                    });
                }
                // --- Range Mask（LR 范围蒙版）: refines WHERE the geometry applies —
                // final weight = geometry × range, live in preview + export + XMP.
                // Coverage invalidation happens ONCE below (after Amount): any
                // edit up to there can move the wash, and the overlay key
                // compare dedupes rebuilds — the old "range-section-only"
                // tracker went blind whenever an earlier control had already
                // set `changed` in the same frame.
                {
                    let cur = match &self.recipe.masks[i].range {
                        None => 0usize,
                        Some(RangeMask::Luminance { .. }) => 1,
                        Some(RangeMask::Color { .. }) => 2,
                    };
                    let mut sel = cur;
                    ui.horizontal(|ui| {
                        row_label(ui, tr(lang, "Range mask"), &mask_row_names(lang));
                        egui::ComboBox::from_id_salt("range_kind")
                            .selected_text([tr(lang, "None"), tr(lang, "Luminance"), tr(lang, "Color")][sel])
                            .width(rest_of_row(ui))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut sel, 0, tr(lang, "None"));
                                ui.selectable_value(&mut sel, 1, tr(lang, "Luminance"));
                                ui.selectable_value(&mut sel, 2, tr(lang, "Color"));
                            });
                    });
                    if sel != cur {
                        // Leaving Color: the armed sampler goes too, or the
                        // canvas keeps advertising (and dispatching) a colour
                        // pick for a range that no longer exists.
                        if cur == 2 && self.range_picking == Some(i) {
                            self.range_picking = None;
                        }
                        self.recipe.masks[i].range = match sel {
                            // Full range = neutral start; narrow from there.
                            1 => Some(RangeMask::Luminance { lo_outer: 0.0, lo: 0.0, hi: 1.0, hi_outer: 1.0 }),
                            2 => Some(RangeMask::Color { r: 0.5, g: 0.5, b: 0.5, amount: 0.5, px: 0.5, py: 0.5 }),
                            _ => None,
                        };
                        if sel == 2 {
                            // Jump straight into sampling — a colour range without
                            // a picked colour selects nothing useful.
                            self.disarm_tools();
                            self.range_picking = Some(i);
                            self.status = tr(lang, "Color range: click the color to pick in the image").into();
                        }
                        changed = true;
                    }
                    let picking_this = self.range_picking == Some(i);
                    let mut want_pick = false;
                    match &mut self.recipe.masks[i].range {
                        Some(RangeMask::Luminance { lo_outer, lo, hi, hi_outer }) => {
                            // The four numbers under their name, not beside it
                            // (2026-11-19): as one row the pair was 12 px
                            // wider than the column in Chinese at the default
                            // width and 59 in English.
                            steady_note(ui, tr(lang, "Ordered bounds"));
                            ui.monospace(format!(
                                "{lo_outer:.3} <= {lo:.3} <= {hi:.3} <= {hi_outer:.3}"
                            ));
                            // GUI shows lo/hi + one symmetric feather; the recipe keeps
                            // ACR's 4-number trapezoid (asymmetric AI trapezoids show
                            // their averaged feather until a slider is touched).
                            // All three on LR's 0..100 display track (storage
                            // stays the 0..1 fraction — see slider_pct).
                            let mut f = ((*lo - *lo_outer) + (*hi_outer - *hi)) * 0.5;
                            let ch_lo = Self::slider_pct(ui, lang, tr(lang, "Lum. low"), lo, 1.0, 0.0);
                            let ch_hi = Self::slider_pct(ui, lang, tr(lang, "Lum. high"), hi, 1.0, 1.0);
                            let ch_f = Self::slider_pct(ui, lang, tr(lang, "Feather"), &mut f, 0.5, 0.1);
                            if ch_lo || ch_hi || ch_f {
                                // CLAMP the edited endpoint at the other, never
                                // swap: the active slider stays bound to its
                                // field across drag frames, so swapping made
                                // both bounds follow the pointer and converge.
                                if *lo > *hi {
                                    if ch_lo { *lo = *hi } else { *hi = *lo }
                                }
                                *lo_outer = (*lo - f).max(0.0);
                                *hi_outer = (*hi + f).min(1.0);
                                changed = true;
                            }
                        }
                        Some(RangeMask::Color { r, g, b, amount, .. }) => {
                            ui.horizontal(|ui| {
                                let full = columns(ui, 1);
                                let mut c = [*r, *g, *b];
                                let swatch = ui.color_edit_button_rgb(&mut c);
                                if swatch.changed() {
                                    [*r, *g, *b] = [c[0], c[1], c[2]];
                                    changed = true;
                                }
                                // The verb fills the rest of the row after the
                                // swatch (2026-09-27), as the gallery's ✕ row does.
                                let cell = egui::vec2(
                                    (full.x - swatch.rect.width() - ui.spacing().item_spacing.x).max(0.0),
                                    full.y,
                                );
                                let label = if picking_this { tr(lang, "💧 Click in image…") } else { tr(lang, "💧 Sample") };
                                if action_in(ui, cell, true, label).on_hover_text(tr(lang, "Click the color to pick in the image (the same color at other brightnesses is also selected; clicking this button again cancels sampling)")).clicked() {
                                    want_pick = true;
                                }
                            });
                            changed |= Self::slider_pct(ui, lang, tr(lang, "Tolerance"), amount, 1.0, 0.5);
                        }
                        None => {}
                    }
                    if want_pick {
                        self.disarm_tools();
                        if !picking_this {
                            self.range_picking = Some(i);
                            self.status = tr(lang, "Color range: click the color to pick in the image").into();
                        }
                    }
                }
                let m = &mut self.recipe.masks[i];
                // LR's 0..100 display track (storage stays 0..1 — slider_pct).
                changed |= Self::slider_pct(ui, lang, tr(lang, "Amount"), &mut m.amount, 1.0, 1.0);
                // Any edit up to here — geometry, range, Amount — can move the
                // coverage wash (the overlay key carries them all); the key
                // compare inside refresh_mask_overlay dedupes rebuilds, so
                // over-flagging is free. The tone sliders below are not
                // coverage and deliberately stay out.
                if changed {
                    self.overlay_stale = true;
                }
                // Lightroom's own three groups for a mask's adjustments (user
                // decision 8 of the 17-feedback triage): Tone / Detail /
                // Color, weak captions in the Color-Grading "All regions"
                // style. Twelve sliders in one unbroken column is what the
                // grouping replaces — the same reason the global panel is
                // sectioned. `Tone` is our own caption for LR's "Light" group:
                // the key "Light" already means the light THEME.
                let group = |ui: &mut egui::Ui, title: &str| sub_caption(ui, title);
                group(ui, tr(lang, "Tone"));
                changed |= Self::slider(ui, lang, tr(lang, "Exposure"), &mut m.exposure_ev, -5.0, 5.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Contrast"), &mut m.contrast, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Highlights"), &mut m.highlights, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Shadows"), &mut m.shadows, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Whites"), &mut m.whites, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Blacks"), &mut m.blacks, -100.0, 100.0, 0.0);
                // Texture / Clarity / Dehaze come out of the old
                // 「More (XMP/Lightroom only)」 fold: R22-3 put all three ON the
                // engine (render::apply_masks), so that title became a lie and
                // the fold merely hid three working sliders one level deep.
                group(ui, tr(lang, "Detail"));
                changed |= Self::slider(ui, lang, tr(lang, "Texture"), &mut m.texture, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Clarity"), &mut m.clarity, -100.0, 100.0, 0.0);
                changed |= Self::slider(ui, lang, tr(lang, "Dehaze"), &mut m.dehaze, -100.0, 100.0, 0.0);
                // R23-1b. SIGNED, unlike the global 0..150 Sharpening: this is
                // ACR's local band, and its negative half (soften) is what
                // throws a background back — the tooltip says so, because the
                // two controls share a name and not a range.
                changed |= Self::slider_hinted(
                    ui,
                    lang,
                    tr(lang, "Sharpness"),
                    &mut m.sharpness,
                    -100.0,
                    100.0,
                    0.0,
                    tr(lang, "Sharpens inside the mask when positive and SOFTENS when negative (the global 「Sharpening」 has no negative half). Same radius as the global one."),
                );
                changed |= Self::slider(ui, lang, tr(lang, "Noise Reduction"), &mut m.noise_reduction, 0.0, 100.0, 0.0);
                group(ui, tr(lang, "Color"));
                changed |= Self::slider(ui, lang, tr(lang, "Saturation"), &mut m.saturation, -100.0, 100.0, 0.0);
                // R23-1b: a hue ROTATION of everything the mask covers — the
                // one colour move the global 8-band mixer cannot make, because
                // that one acts on a band everywhere in the frame.
                changed |= Self::slider_hinted(
                    ui,
                    lang,
                    tr(lang, "Hue shift"),
                    &mut m.hue,
                    -100.0,
                    100.0,
                    0.0,
                    tr(lang, "Rotates every colour inside the mask (±100 = ±30°) — unlike the global color mixer, which moves one color band across the whole frame."),
                );
                // Engine-rendered since batch #2-B (render.rs apply_masks
                // mirrors the global WB model inside the mask) — live in the
                // preview like the tone sliders above. The ±100 pair is a
                // RELATIVE gel around a fixed anchor, a different axis from
                // the global 「Temp (K)」 absolute Kelvin — two controls named
                // "temp" that answer different questions, so the tooltip
                // carries the engine's OWN conversion (render::
                // local_temp_to_kelvin, not a number retyped here) for the
                // value currently on the slider.
                let temp_k = format!(
                    "{:.0}",
                    autoshade::render::local_temp_to_kelvin(m.temperature)
                );
                let temp_hint = trf(
                    lang,
                    "A RELATIVE warm/cool shift (±100) around a fixed 5500 K anchor, not absolute Kelvin: this value renders like ≈ {k} K. The global 「Temp (K)」 is absolute and anchored at this photo's as-shot value — a different axis.",
                    &[("k", &temp_k)],
                );
                changed |= Self::slider_hinted(ui, lang, tr(lang, "Temp shift"), &mut m.temperature, -100.0, 100.0, 0.0, &temp_hint);
                changed |= Self::slider_hinted(
                    ui,
                    lang,
                    tr(lang, "Tint shift"),
                    &mut m.tint,
                    -100.0,
                    100.0,
                    0.0,
                    tr(lang, "A RELATIVE green/magenta shift (±100) inside the mask — positive goes magenta. Unlike the global 「Tint」 it is not solved against the photo's as-shot tint."),
                );
                // Lightroom's mask "Color" swatch (`crs:LocalToningSaturation`
                // / `LocalToningHue`), as its two numbers: how strongly, then
                // toward which hue. Last in the group because the render
                // applies it last (`render::apply_masks`); engine-rendered and
                // carried by the sidecar, and the hue does nothing at 0.
                changed |= Self::slider_hinted(
                    ui,
                    lang,
                    tr(lang, "Color tint"),
                    &mut m.toning_amount,
                    0.0,
                    100.0,
                    0.0,
                    tr(lang, "Lightroom's mask Color swatch: shifts every colour inside the mask, neutral and coloured alike, toward 「Color tint hue」 — most in the midtones, never brighter or darker. Unlike 「Hue shift」, which turns colours by an angle."),
                );
                changed |= Self::slider_hinted(
                    ui,
                    lang,
                    tr(lang, "Color tint hue"),
                    &mut m.toning_hue,
                    0.0,
                    360.0,
                    0.0,
                    tr(lang, "The hue (0–360°) 「Color tint」 pushes toward, on Lightroom's own wheel. Does nothing until 「Color tint」 is above 0."),
                );
                // Reverse-fit recolour gains: per-channel linear gains no
                // classic-ACR key can express (recipe.rs `color_gains`); the
                // sidecar carries them as the mask's Temp/Tint through Camera
                // Raw's mask white law (`render::gains_as_white`). Not a
                // slider — a disclosure plus the one action that makes sense
                // on a value the user never typed.
                if m.color_gains.is_some() {
                    // The note on its own line and the verb in a cell under it
                    // (2026-11-17): as one wrapped row the verb stood beside
                    // the note or under it depending on the panel's width, so
                    // dragging the panel's edge moved everything below.
                    steady_note(ui, tr(lang, "carries reverse-fit recolour (written to XMP as Temp/Tint)"));
                    ui.horizontal(|ui| {
                        let cell = columns(ui, 2);
                        if action_in(ui, cell, true, tr(lang, "↺ Clear"))
                            .on_hover_text(tr(lang, "Drop this mask's per-channel recolour gains (one Ctrl+Z to undo)"))
                            .clicked()
                        {
                            m.color_gains = None;
                            changed = true;
                        }
                    });
                }
                // R25 P6 — the FOURTH group under Lightroom's three: this
                // mask's own point curves (`crs:MainCurve` / `RedCurve` /
                // `GreenCurve` / `BlueCurve`). The very editor the global
                // Curves section uses, pointed at this mask, so the plot, the
                // click/drag/drag-out gestures and the engine-faithful line
                // stay ONE implementation — a second copy is where the
                // preview line drifts from `render::curve_lut`.
                //
                // Last in the section on purpose: it is the only control here
                // that is not a slider, and it is the tallest.
                group(ui, tr(lang, "Curve"));
                changed |= self.curve_editor_for(ui, CurveTarget::Mask(i));
            } else if n_masks == 0 {
                explainer(ui, lang, tr(lang, "Lightroom-style local adjustments: add a gradient to darken the sky, a radial to brighten the subject. AI Analyze also writes to this list."));
            } else {
                // Masks exist, none is selected — one click on the selected
                // row (it toggles) lands here, and the section then showed a
                // list with no adjustments under it and no reason why.
                ui.add_space(SPACE_XS);
                steady_note(ui, tr(lang, "Select a mask above to edit its adjustments"));
            }
        });
        changed
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_versions(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang;

        // --- 版本: numbered snapshots of a card's develop (gap batch G) ------
        // #14b, group 4 — DELIVERY (versions + export): what leaves the app,
        // as opposed to what is being edited. This boundary gets the same
        // fence + hairline + breather rhythm the other two group fences use
        // (Detail, Local Masks) — the rhythm is completed here, not changed:
        // Versions previously opened with a bare sibling-section fence while
        // being the head of a different KIND of group.
        group_caption(ui, tr(lang, "Versions & Export"));
        let n_ver = self.versions.len();
        let n_ver_s = n_ver.to_string();
        card_fold(ui, egui::CollapsingHeader::new(section_title(&trf(lang, "Versions ({n})", &[("n", &n_ver_s)]), n_ver > 0))
            .id_salt("sec_versions")
            .default_open(false)
            , |ui| {
                // Clearing the list on open (see `open_path`) already stops a
                // STALE row from acting on the incoming photo. This is the
                // second half: while a photo is still decoding, "Save as
                // version" would snapshot the OUTGOING photo's canvas — the
                // fresh recipe has not landed yet — into the incoming photo's
                // develop. Nothing here is meaningful until the open settles,
                // so the whole section goes inert rather than each button
                // carrying its own guard.
                ui.add_enabled_ui(!self.busy, |ui| {
                #[cfg(test)]
                {
                    self.version_rows.clear();
                    self.version_save_rect = None;
                }
                // VERSIONS ONLY (2026-11-18, user: 「这是什么意思，看不懂」,
                // 「这块需要好好整理」). The section used to open with a list
                // of the photo's variant CARDS — the cards the strip under
                // the canvas already shows, with thumbnails — and then named
                // its own subject a third way ("Snapshot history"). The strip
                // is the one home of the cards; this section says in one line
                // what a version is, offers the one verb that makes one, and
                // lists them. The line is always there, not only while the
                // list is empty: it is the answer to "what is this section".
                steady_note(ui, tr(lang, "A version is a saved copy of the current adjustments — load it back whenever you like."));
                let save = action_row(ui, true, tr(lang, "＋ Save as version"))
                    // The strip's ＋ on the active card says the same
                    // sentence: one action, one key.
                    .on_hover_text(tr(lang, "Save this variant's current adjustments as a numbered version. Ctrl+S saves the whole photo."));
                #[cfg(test)]
                {
                    self.version_save_rect = Some(save.rect);
                }
                if save.clicked() {
                    self.save_version();
                }
                // R24-2: a version row is 「v3 「日落偏暖」」 and, under it, which
                // VARIANT the snapshot was taken from. The filter answers "show
                // me only this card's history"; rows it hides are COUNTED
                // below, so a shrinking list is never mistaken for lost
                // versions. Both exist only for a photo with more than one
                // card: with one, every version is that card's, the line would
                // repeat it, and a filter left ticked on another photo must not
                // hide rows behind a control that is not drawn.
                let several_cards = self.variants.len() > 1;
                let active_id = self.active_variant().map(|v| v.id.clone()).unwrap_or_default();
                let active_kind = self.active_variant().map(|v| v.kind);
                if several_cards && !self.versions.is_empty() {
                    check(ui, &mut self.versions_current_only, tr(lang, "Only versions saved from this variant"))
                        .on_hover_text(tr(
                            lang,
                            "Show only the versions saved from the variant you are on. Versions that did not record where they came from are hidden while this is ticked.",
                        ));
                }
                let filter = several_cards && self.versions_current_only;
                let mut load: Option<u32> = None;
                let mut delete: Option<u32> = None;
                let mut rename: Option<u32> = None;
                let mut hidden = 0usize;
                // The list is cloned so the rows may borrow `self` mutably
                // (the rename buffer) — it is a handful of u32.
                let versions = self.versions.clone();
                let photo = self.src_path.clone();
                for n in versions {
                    let meta = self.version_meta.get(&n).cloned();
                    if filter && !Self::version_is_from(meta.as_ref(), &active_id, active_kind) {
                        hidden += 1;
                        continue;
                    }
                    let named = meta.as_ref().and_then(|m| m.name.clone());
                    let editing = self
                        .version_name_buf
                        .as_ref()
                        .is_some_and(|(p, j, ..)| *j == n && Some(p) == photo.as_ref());
                    let field_id = ui.make_persistent_id(("version_name", n));
                    // A TWO-ZONE row of one row's height, as wide as the
                    // 「＋ Save as version」 button above it. The verbs are laid
                    // first, right to left from the row's right edge, so every
                    // row's 🗑 ends where that button ends whatever the name
                    // says; the number and the name take what is left, and the
                    // name CUTS rather than wraps or pushes. A plain
                    // `horizontal` laid them one after another at their own
                    // widths: a long name or provenance pushed 「Load」 and 🗑
                    // past the panel's edge, and that one row widened the
                    // content under every section below it.
                    //
                    // Provenance, only when it was actually recorded — a
                    // version from before this existed says nothing rather
                    // than guessing — on a line of its own under the name.
                    // "from <card>" only when there is more than one card to
                    // tell apart; "auto-archived" whenever it is recorded, as
                    // it says how the version came to be, not where from.
                    let note = meta.as_ref().and_then(|m| {
                        let from = m.from_kind.as_deref().and_then(VariantKind::from_store_str);
                        match (from, m.origin.as_deref()) {
                            // `kind` by name, not `k`: the i18n audit's
                            // dynamic-key registry keys on the receiver
                            // spelling (`kind.label()`), which is how a
                            // new VariantKind without a zh pair is caught.
                            (Some(kind), _) if several_cards => {
                                Some(trf(lang, "from {kind}", &[("kind", tr(lang, kind.label()))]))
                            }
                            (_, Some(autoshade::store::VERSION_ORIGIN_AUTO)) => {
                                Some(tr(lang, "auto-archived").to_string())
                            }
                            _ => None,
                        }
                    });
                    // The row and its line are ONE allocation, the line
                    // `SPACE_XS` under the row: laid as two, the column's
                    // item gap stood both above and below the line, which
                    // left it exactly halfway between its own row and the
                    // next — nobody could tell whose it was. The next row
                    // still starts one item gap below the block.
                    let line_h = ui.text_style_height(&egui::TextStyle::Small);
                    let block_h = row_h(ui) + note.as_ref().map_or(0.0, |_| SPACE_XS + line_h);
                    let (block, _) = ui.allocate_exact_size(egui::vec2(columns(ui, 1).x, block_h), egui::Sense::hover());
                    let row = egui::Rect::from_min_size(block.min, egui::vec2(block.width(), row_h(ui)));
                    let mut verbs = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("version_verbs", n))
                            .max_rect(row)
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    );
                    let bin = glyph(&mut verbs, true, "🗑")
                        .on_hover_text(tr(lang, "Delete this version — it cannot be brought back"));
                    if bin.clicked() {
                        delete = Some(n);
                    }
                    let load_btn = action(&mut verbs, true, tr(lang, "Load"))
                        .on_hover_text(tr(lang, "Replace the current adjustments with this version (one Ctrl+Z undoes it)"));
                    if load_btn.clicked() {
                        load = Some(n);
                    }
                    let name_cell = egui::Rect::from_min_max(
                        row.min,
                        egui::pos2(load_btn.rect.left() - ui.spacing().item_spacing.x, row.max.y),
                    );
                    let mut left = ui.new_child(
                        egui::UiBuilder::new()
                            .id_salt(("version_name_cell", n))
                            .max_rect(name_cell)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    left.set_clip_rect(name_cell.intersect(ui.clip_rect()));
                    left.label(format!("v{n}"));
                    let name_x = left.cursor().left();
                    let name_rect = if editing {
                        let resp = {
                            let buf = &mut self
                                .version_name_buf
                                .as_mut()
                                .expect("checked just above")
                                .3;
                            // The box takes the name's own cell: one row tall
                            // (`field_margin`), so opening it moves nothing.
                            let w = (left.available_width() - 2.0 * crate::util::FIELD_MARGIN_X).max(0.0);
                            left.add(
                                egui::TextEdit::singleline(buf)
                                    .id(field_id)
                                    .margin(field_margin(&left))
                                    .desired_width(w)
                                    .hint_text(tr(lang, "Name")),
                            )
                        };
                        // The +1 boundary: this row's own lost-focus
                        // commit, the twin of the mask panel's (U10).
                        // Enter counts as losing focus in egui. Leaving
                        // the box also leaves EDIT MODE — a row that
                        // stayed a TextEdit forever would keep asking
                        // for focus below and never give it back.
                        if resp.lost_focus() {
                            self.commit_version_name_buf();
                            self.version_name_buf = None;
                        } else if !resp.has_focus() {
                            // The frame the box first appears in: the
                            // click that opened it landed on the LABEL
                            // that used to be here, so the caret has to
                            // be put here explicitly or the user's next
                            // keystroke goes nowhere.
                            resp.request_focus();
                        }
                        resp.rect
                    } else {
                        let shown = match &named {
                            Some(name) => format!("「{name}」"),
                            None => tr(lang, "Name…").to_string(),
                        };
                        let text = match &named {
                            Some(_) => egui::RichText::new(shown),
                            None => egui::RichText::new(shown).weak(),
                        };
                        let resp = left
                            .add(egui::Label::new(text).truncate().sense(egui::Sense::click()))
                            .on_hover_text(tr(lang, "Name this version"));
                        if resp.clicked() {
                            rename = Some(n);
                        }
                        resp.rect
                    };
                    let note_rect = note.map(|note| {
                        let cell = egui::Rect::from_min_max(egui::pos2(name_x, row.bottom() + SPACE_XS), block.max);
                        let mut under = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt(("version_from", n))
                                .max_rect(cell)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        under.add(egui::Label::new(egui::RichText::new(note).weak().small()).truncate()).rect
                    });
                    #[cfg(test)]
                    self.version_rows.push((n, name_rect, load_btn.rect, bin.rect, note_rect));
                    #[cfg(not(test))]
                    let _ = (name_rect, note_rect);
                }
                if hidden > 0 {
                    steady_note(
                        ui,
                        trf(lang, "{n} hidden — saved from another variant", &[("n", &hidden.to_string())]),
                    );
                }
                if let Some(n) = rename
                    && let Some(p) = photo.clone()
                {
                    // Switching rows commits the previous one to ITS OWN
                    // (photo, number) first — the mask panel's cross-commit
                    // rule, made structural by keying on the number.
                    self.commit_version_name_buf();
                    let cur = self
                        .version_meta
                        .get(&n)
                        .and_then(|m| m.name.clone())
                        .unwrap_or_default();
                    self.version_name_buf = Some((p, n, cur.clone(), cur));
                }
                if let Some(n) = load {
                    self.load_version(n);
                }
                if let Some(n) = delete
                    && let Some(src) = self.src_path.clone()
                {
                    // A rename buffer aimed at the row being deleted dies
                    // WITH it (R24-2): committing it afterwards would write a
                    // name for a number that no longer exists and can never
                    // be re-issued — a record only the next delete would
                    // clean up.
                    if self.version_name_buf.as_ref().is_some_and(|(p, j, ..)| *j == n && *p == src)
                    {
                        self.version_name_buf = None;
                    }
                    // NoWait wrapper: delete_version locks internally with
                    // Wait — a foreground 🗑 click must fail into the error
                    // arm when another process holds the develop, not hang.
                    match autoshade::store::with_develop_lock(
                        &src,
                        autoshade::store::DevelopLockMode::NoWait,
                        || autoshade::store::delete_version(&src, n),
                    ) {
                        Ok(()) => {
                            self.refresh_versions();
                            self.status =
                                trf(lang, "Version v{n} deleted", &[("n", &n.to_string())]);
                        }
                        Err(e) => {
                            self.persist_postponed(
                                &e,
                                "Delete v{n} failed: {err}",
                                &[("n", &n.to_string())],
                            );
                        }
                    }
                }
                }); // add_enabled_ui: inert while a photo is still opening
            });
        false
    }

    /// One develop-panel section — body extracted verbatim from
    /// develop_panel (round-12 decomposition; spacing included).
    fn dev_export(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang;

        // --- 导出设置 (UX batch): moved out of the toolbar — touched once per
        // delivery, these are Export-dialog contents, not toolbar chrome. The
        // toolbar keeps the ACTIONS; their hover echoes this section's state.
        ui.add_space(SPACE_MD);
        // Delivery preferences have no per-photo neutral, so this header has
        // no adjustment dot. The toolbar's Export hover carries the summary.
        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Export"))
            .id_salt("sec_export")
            .default_open(false)
            , |ui| {
                // WHERE first (R22-7): the delivery target is now a setting
                // rather than a property of which toolbar button was pressed,
                // and it is the one whose wrong value sends the file somewhere
                // the user has to hunt for — so it leads the section instead of
                // hiding under the encoder dials.
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Destination"), &export_row_names(lang));
                    egui::ComboBox::from_id_salt("exp_dest")
                        .selected_text(tr(lang, self.exp_dest.label()))
                        .width(rest_of_row(ui))
                        .show_ui(ui, |ui| {
                            for d in ExportDest::ALL {
                                ui.selectable_value(&mut self.exp_dest, d, tr(lang, d.label()));
                            }
                        });
                });
                // The RESOLVED target, spelled out: "./out" is relative to
                // whichever directory the app was launched from, and "last used
                // folder" says nothing about which folder that is.
                steady_note(
                    ui,
                    match self.export_dest_dir() {
                        Some(d) => abs_display(&d),
                        None => tr(lang, "a save dialog opens on every export").to_string(),
                    },
                );
                // One setting per row: two label+combo pairs in a non-wrapping
                // horizontal overflowed the 320px panel in Chinese.
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Format"), &export_row_names(lang));
                    egui::ComboBox::from_id_salt("save_fmt")
                        .selected_text(tr(lang, self.exp_format.label()))
                        .width(rest_of_row(ui))
                        .show_ui(ui, |ui| {
                            for f in ExportFormat::ALL {
                                ui.selectable_value(&mut self.exp_format, f, tr(lang, f.label()));
                            }
                        });
                });
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Long edge"), &export_row_names(lang));
                    egui::ComboBox::from_id_salt("exp_long_edge")
                        .selected_text(if self.exp_long_edge == 0 {
                            tr(lang, "Original size").to_string()
                        } else {
                            format!("{} px", self.exp_long_edge)
                        })
                        .width(rest_of_row(ui))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.exp_long_edge, 0, tr(lang, "Original size"));
                            for px in [1600u32, 2048, 2560, 3840, 5120] {
                                ui.selectable_value(&mut self.exp_long_edge, px, format!("{px} px"));
                            }
                        });
                });
                Self::slider(ui, lang, tr(lang, "Output sharpening"), &mut self.exp_sharpen, 0.0, 100.0, 0.0);
                // Always allocated, merely disabled for TIFF — the old
                // appear/disappear reflowed every control to its right.
                ui.add_enabled_ui(self.exp_format == ExportFormat::Jpeg, |ui| {
                    Self::slider(ui, lang, tr(lang, "JPEG quality"), &mut self.exp_quality, 60.0, 100.0, 95.0);
                });
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Colour space"), &export_row_names(lang));
                    egui::ComboBox::from_id_salt("exp_space")
                        .selected_text(tr(lang, EXPORT_SPACES[(self.exp_space as usize).min(2)]))
                        .width(rest_of_row(ui))
                        .show_ui(ui, |ui| {
                            for (i, name) in EXPORT_SPACES.iter().enumerate() {
                                ui.selectable_value(&mut self.exp_space, i as u8, tr(lang, name));
                            }
                        });
                });
                // 「on export」 completes the pair the 🤖 prefix alone could not
                // separate (R22 #16): this checkbox and the Detail section's
                // 「🤖 AI Denoise now」 are two TIMINGS of one denoiser — this one
                // runs inside every full-resolution delivery and touches no
                // pixel until then, that one bakes a clean base into the current
                // variant immediately. Same-named twins in two panels made the
                // difference invisible until an export took minutes.
                check(ui, &mut self.save_denoise, tr(lang, "🤖 AI Denoise on export")).on_hover_text(
                    ai_xref(lang, tr(lang, "AI denoise before developing, at the Export denoise strength below — a RAW on its sensor mosaic, an already-rendered image through its own denoiser — for high-ISO / astro (slow, GPU; needs the python sidecar). Batch render skips it, and so does a ◈ Denoised card, whose master is already denoised.")),
                );
                // The checkbox's OWN dial, directly under it (user decision
                // 2026-09-12): the Detail fold's 「AI Denoise now」 has its own
                // and neither reaches the other. Always allocated, merely
                // disabled while the checkbox is off — the appear/disappear
                // reflow rule the JPEG quality slider above follows.
                let denoise_raw = self.denoise_uses_raw();
                ui.add_enabled_ui(self.save_denoise, |ui| {
                    Self::slider_pct_hinted(
                        ui,
                        lang,
                        tr(lang, "Export denoise strength"),
                        if denoise_raw { &mut self.save_denoise_strength } else { &mut self.baked_save_denoise_strength },
                        1.0,
                        if denoise_raw { autoshade::denoise::DEFAULT_STRENGTH_RAW } else { autoshade::denoise::DEFAULT_STRENGTH },
                        tr(lang,
                            "Export AI denoise strength, independent of the Detail section. On a RAW, the dial removes luminance grain after demosaic in linear light; the default targets Lightroom Denoise 50. Higher is cleaner, 100% is the complete network output. Every positive strength keeps clean colour; exactly 0% leaves the input untouched. Already-rendered images (JPEG, PNG, TIFF, a retouched or AI result) use a different denoiser with its own 50% default. Double-click to reset this source type.",
                        ),
                    );
                });
                explainer(ui, lang, tr(lang, "Applied by 「Export」 in the toolbar (Ctrl+Shift+E, or Ctrl+E) and by 「Render」 in the library. The ▾ beside Export delivers one file to a path you pick without touching the Destination."));
                // --- The .xmp doors (2026-11-18) ---------------------------
                // An .xmp is an external source: the app writes one only
                // here, at the user's click, beside the photo where Lightroom
                // reads it — built from the canvas at that moment — and reads
                // one only through the import below (or the question on
                // open). The two buttons stand as one pair, each a full-width
                // row, so neither label is cut at the narrowest sidebar.
                ui.add_space(SPACE_LG);
                let exportable = self.can_export_xmp_beside();
                let is_raw = self.src_path.as_deref().is_some_and(autoshade::decode::is_raw);
                let label = if self.xmp_beside_confirm {
                    tr(lang, "⚠ Overwrite the .xmp already there")
                } else {
                    tr(lang, "Export .xmp beside the photo")
                };
                let hint = if !is_raw {
                    // The disabled REASON, not a repeat of the label: only a
                    // camera RAW has the sidecar convention, so a baked
                    // PNG/TIFF's neighbouring .xmp belongs to some other
                    // program and must not be written over.
                    tr(lang, "RAW only — a baked PNG/TIFF has no Lightroom sidecar convention, so its neighbouring .xmp belongs to another program")
                } else if !exportable {
                    tr(lang, "This variant's look sits in an AI-generated image — an .xmp cannot carry it")
                } else if self.xmp_beside_confirm {
                    tr(lang, "A .xmp already sits beside this photo (Lightroom's own, or an earlier copy) — clicking again replaces it")
                } else {
                    tr(lang, "Write this variant's current adjustments as an .xmp into the photo's own folder, where Lightroom reads it. Changes you have not saved are included.")
                };
                if action_row(ui, exportable && !self.busy, label)
                    .on_hover_text(hint)
                    .on_disabled_hover_text(hint)
                    .clicked()
                {
                    self.export_xmp_beside();
                }
                let open = self.src_path.is_some();
                let import_hint = if open {
                    tr(lang, "Pick any .xmp file (Lightroom / Camera Raw settings). Its adjustments are read in as one step you can undo; Ctrl+S saves them.")
                } else {
                    tr(lang, "Open a photo first")
                };
                if action_row(ui, open && !self.busy, tr(lang, "Import adjustments from an .xmp…"))
                    .on_hover_text(import_hint)
                    .on_disabled_hover_text(import_hint)
                    .clicked()
                {
                    self.import_xmp_dialog(ui.ctx());
                }
            });
        false
    }
}

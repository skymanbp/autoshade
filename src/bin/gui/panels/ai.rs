//! AI panel: every AI *develop* verb and its output in ONE first-level area.
//!
//! R22 #4. Before this the AI surface was scattered across three panels: the
//! verdict + Direction + Analyze/Refine + Style lived at the top of Develop,
//! whole-image Reimagine and reverse-fit sat in the middle of Retouch (between
//! the brush tools), and reverse-fit's own 「Zoned fit (sky)」 switch was in
//! Settings, two panels away from the button it changes. One AI area —
//! analysis / reference libraries / whole-image generation / generated-image
//! adjustment / reverse-fit — is the whole idea; the panel sits at the TOP of the side
//! panel because it is the headline feature, above the sliders it writes into.
//!
//! What deliberately did NOT move: the PIXEL-level AI verbs (AI select
//! subject / sky in Local Masks, AI Denoise now in Detail, AI heal in Retouch,
//! export-time AI Denoise). Those belong beside the thing they act on; they
//! carry a 🤖 prefix and a cross-reference tooltip (`util::ai_xref`) instead,
//! and the index line at the foot of this panel says where each one is.
//!
//! R23 landed three more controls HERE (locked plan, docs/ROADMAP.md
//! 「第二十二至二十四轮计划」), all analysis-side and so all inside
//! `ai_analysis`, beside the Direction they steer: the style-library entry with
//! its reference-image switch (R23-2), the grade STRENGTH slider (R23-3, beside
//! Style — they are one pair of taste axes, and the reported defect was that
//! only the style half existed), and the 「Deep thinking」 switch (R23-4,
//! feedback #13), which sits under both dials because it reads them: the visual
//! judge's round budget comes off the Strength band directly above it.
//!
//! R30 cut the panel along the line the USER PAYS ON. Each sub-area is its
//! own `CollapsingHeader` whose title carries a COST TAG (`· paid API` /
//! `· local`). The reference library — local disk, CPU and one model download,
//! never an API call — is its own sub-area ([`AutoShadeApp::ai_libraries`]).
//! A library is read only while Style > 0 (`pipeline.rs`'s
//! `(req.style > 0.0).then(library::load)`), so the controls that only feed an
//! analysis go dark at Style 0 while the build side stays live: building a
//! library is not reading one, and greying the build at Style 0 would make the
//! library nobody has yet the one nobody can make.
use crate::*;

impl AutoShadeApp {
    /// Does the AI area carry state worth a ● on its collapsed header?
    ///
    /// Written next to the panel it describes, and enumerating that panel's OWN
    /// field set in reading order: the verdict `ai_analysis` prints and the
    /// Direction it consumes.
    /// R22 #16 added the taste dials on the ground that a non-default dial is
    /// state. On 2026-09-20 they were removed because they are persisted
    /// preferences, so the dot never went out.
    ///
    /// Deliberately NOT in the set: `style_strength`, `grade_strength`, and
    /// `fit_level` are remembered dial preferences, not this photo's state;
    /// `reimagine_prompt`, `ask_fit_after_generate`, and (R23-2)
    /// `send_style_ref_image` / `style_src_dir` are persisted preferences of
    /// paid verbs or library bookkeeping. The dot means "this PHOTO's AI
    /// inputs carry state", and a remembered dial or folder says nothing
    /// about this photo.
    pub(crate) fn ai_section_active(&self) -> bool {
        self.verdict.is_some() || !self.guidance.is_empty()
    }

    /// The AI area — TWO first-level sections (user ruling 2026-10-20: the two
    /// AI paths read as one 「AI」 heap before, and they are different
    /// products): 「AI generation & reverse-fit」 — an image model paints the
    /// look, the fit recovers it as a recipe — and 「AI analysis & auto
    /// develop」 — a vision model proposes or adjusts the recipe directly.
    /// Each is a panel title like Develop's, with its own fold state.
    ///
    /// The editable gate is REBUILT here (L15-2). While a decode is in flight
    /// (`open_in_flight`) these controls would read and write the STASHED photo
    /// A while B lands and replaces the whole recipe — silent input loss. The
    /// analysis half used to inherit `develop_panel`'s `add_enabled_ui`
    /// wrapper; moving it out of that closure without restoring the same gate
    /// here would have re-opened exactly that hole. `busy` alone must NOT gate:
    /// a 600 s analyze keeps the panel live (each verb has its own `ready`
    /// gate) — only the open transition freezes it.
    pub(crate) fn ai_panel(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang; // Copy — never borrows self, safe inside egui closures.
        let editable = !self.open_in_flight;
        // The gate wraps BOTH areas, headers included — exactly how
        // develop_panel wraps its sections, so the three read the same mid-open
        // (greyed) instead of one panel looking live beside a dead one.
        ui.add_enabled_ui(editable, |ui| {
            // ① Generation: the ● means this photo has a generated card in
            // play (the prompt is a remembered preference, not photo state —
            // see `ai_section_active`).
            let generated = self.active_on_ai_pixels();
            self.ai_section(ui, "sec_ai_gen", tr(lang, "AI generation & reverse-fit"), generated, |app, ui| {
                app.ai_generate(ui);
                app.ai_adjust(ui);
                app.ai_reverse_fit(ui);
            });
            ui.add_space(SPACE_MD);
            // ② Analysis: the ● is a verdict or a Direction. Same persistent id
            // as the single heading it grew out of, so an open state a user
            // already has carries over.
            let analysed = self.ai_section_active();
            self.ai_section(ui, "sec_ai", tr(lang, "AI analysis & auto develop"), analysed, |app, ui| {
                #[cfg(test)]
                {
                    // The gate's own witness: a comment cannot keep it here.
                    app.ai_gate_enabled = Some(ui.is_enabled());
                }
                app.ai_analysis(ui);
                app.ai_adjust_edit(ui);
                app.ai_libraries(ui);
            });
        });
        ui.add_space(SPACE_MD); // fence to the Develop heading below
    }

    /// One first-level AI section: a panel title like Develop's and
    /// Retouch's (`panel_heading`), only collapsible. `CollapsingHeader`
    /// indents its body, which set every AI row 18 px right of the other two
    /// panels' rows and cut its cells by 9 px (2026-09-27): the body is laid
    /// UNINDENTED, and the folds inside keep their own indent, so their rows
    /// start where a Develop fold's do. The title is a Heading (2026-10-01:
    /// drawn at fold size, the folds under it read as its siblings).
    fn ai_section(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        title: &str,
        active: bool,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.make_persistent_id(id),
            true,
        );
        let header = panel_heading(ui, title, active, |ui| {
            state.show_toggle_button(ui, paint_chevron);
        })
        .on_hover_cursor(egui::CursorIcon::PointingHand);
        if header.clicked() {
            state.toggle(ui);
        }
        state.show_body_unindented(ui, |ui| body(self, ui));
        state.store(ui.ctx());
    }

    /// Sub-area ① continued — the deep-thinking WORKING as a block of its own.
    ///
    /// User feedback 2026-09-11: listed inline in the rationale sentence, the
    /// three R23-4 sentences and the R23-1b pixel-tool line ran the fold to a
    /// wall of italic text. Here they are a captioned block under the
    /// sentence, one row per note with the note's SUBJECT as a bold lead and
    /// the model's own sentence selectable beside it — the arg text rides
    /// verbatim, exactly as it did inside the sentence (the rationale
    /// contract: model prose is never reworded on a surface). Its height is
    /// bounded by the analysis box it sits in (2026-10-13), not by a scroll
    /// of its own: a scroll inside that box would steal the wheel.
    ///
    /// Drawn only when the caller's split actually took these notes OUT of
    /// the sentence; on the fallback path they are still in it, and drawing
    /// them too would print the working twice.
    fn thinking_notes(&self, ui: &mut egui::Ui, working: &[&autoshade::rationale::Note]) {
        use autoshade::rationale::keys;
        let lang = self.lang;
        ui.add_space(SPACE_SM);
        ui.label(egui::RichText::new(tr(lang, "Deep thinking · its working")).small().strong());
        for n in working {
            // The lead is OURS (one catalogue literal per key, so the i18n
            // audit sees each); the body is the note's single arg, the
            // model's sentence.
            let lead = match n.key {
                keys::THINK_SCENE => tr(lang, "What it saw:"),
                keys::THINK_LOOK => tr(lang, "The look it aimed for:"),
                keys::THINK_CRITIQUE => tr(lang, "Its own critique against your strength target:"),
                keys::PIXEL_TOOLS => tr(lang, "Pixel tools it suggests (nothing was run):"),
                _ => continue,
            };
            let Some((_, body)) = n.args.first() else { continue };
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(lead).strong());
                ui.add(egui::Label::new(body.as_str()).selectable(true));
            });
        }
    }

    /// Whether the last analysis left anything to read.
    fn has_analysis_output(&self) -> bool {
        self.verdict.is_some() || !self.rationale.is_empty()
    }

    /// How tall the analysis text stands when it is wrapped at `width` — a
    /// measurement only. The same drawing code runs on a child that paints
    /// nothing, takes no room in `ui`, and is clipped to nothing, so no
    /// pointer can land on what it laid out.
    fn analysis_height_at(&self, ui: &mut egui::Ui, width: f32) -> f32 {
        let at = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, 0.0));
        let mut probe = ui.new_child(egui::UiBuilder::new().id_salt("analysis_measure").max_rect(at).invisible());
        probe.set_clip_rect(egui::Rect::NOTHING);
        self.analysis_output(&mut probe);
        probe.min_rect().height()
    }

    /// What one Analyze run wrote — the verdict, the rationale sentence and
    /// the deep-thinking working — drawn by both the Analysis fold's bounded
    /// box and the full-text window, so the two can never disagree.
    fn analysis_output(&self, ui: &mut egui::Ui) {
        let lang = self.lang;
        if let Some((d, reasons)) = &self.verdict {
            // Accept reads calm; anything else (Revise/Reject)
            // gets the warn colour so it can't be skimmed past.
            // Matched on the TYPED decision, never its rendered
            // spelling — the old `starts_with("Accept")` sniff
            // would have flipped every verdict to warn the moment
            // the word was translated.
            let col = if matches!(d, autoshade::advisor::Decision::Accept) {
                ui.visuals().strong_text_color()
            } else {
                ui.visuals().warn_fg_color
            };
            let text = trf(
                lang,
                "{decision} — {reasons}",
                &[
                    ("decision", tr(lang, autoshade::advisor::decision_key(d))),
                    ("reasons", &reasons.join("; ")),
                ],
            );
            ui.label(egui::RichText::new(text).color(col));
        }
        // The deterministic tail renders LOCALIZED when its typed
        // notes ride along and still match the string's suffix
        // (L12#2B); any mismatch — a truncation, a disk-restored
        // develop with no notes — shows the raw English instead
        // (silent-English fallback, user decision 2026-08-11).
        //
        // The typed tail splits in two at draw time (user feedback
        // 2026-09-11): the deterministic notes stay in the sentence, the
        // deep-thinking WORKING — the notes only a thinking analysis
        // produces, see `is_working_note` — draws in a box of its own
        // under it. The persisted string is untouched (one suffix, five
        // surfaces); the split is a display decision, and on the fallback
        // path the working is still inside `shown`, so no box is drawn.
        let (working, tail): (Vec<_>, Vec<_>) =
            self.rationale_notes.iter().partition(|n| is_working_note(n.key));
        let localized = (!self.rationale_notes.is_empty())
            .then(|| {
                let det: String = self
                    .rationale_notes
                    .iter()
                    .map(autoshade::rationale::render_one)
                    .collect();
                self.rationale.strip_suffix(det.as_str()).map(|prose| {
                    let mut s = String::from(prose);
                    for n in &tail {
                        let mut n = (*n).clone();
                        if n.key == autoshade::rationale::keys::FIT_MODULES_USED {
                            for (_, v) in n.args.iter_mut().filter(|(k, _)| *k == "modules") {
                                *v = v.split(", ").map(|t| plugin_word(lang, t)).collect::<Vec<_>>().join(", ");
                            }
                        }
                        s.push_str(&trf(lang, n.key, &note_args(&n)));
                    }
                    s
                })
            })
            .flatten();
        let shown = localized.as_deref().unwrap_or(&self.rationale);
        if !shown.is_empty() {
            ui.label(
                egui::RichText::new(format!("“{shown}”"))
                    .italics()
                    .weak(),
            );
        }
        if localized.is_some() && !working.is_empty() {
            self.thinking_notes(ui, &working);
        }
    }

    /// The analysis output's full text in a window of its own: movable,
    /// resizable, scrolling, its text selectable. Not a transient sheet — it
    /// is a reading pane, so the editor's keys stay live beside it. Closes
    /// itself once there is nothing to show (a new photo, a cleared result).
    pub(crate) fn analysis_full_window(&mut self, ctx: &egui::Context) {
        if !self.show_analysis_full {
            return;
        }
        let mut open = self.has_analysis_output();
        egui::Window::new(tr(self.lang, "AI analysis · full text"))
            // Fixed id: the title varies with the language, and egui keys
            // the window's position and size off the id.
            .id(egui::Id::new("analysis_full_window"))
            .collapsible(false)
            .resizable(true)
            .default_size(egui::vec2(520.0, 420.0))
            .open(&mut open)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.analysis_output(ui));
            });
        self.show_analysis_full = open;
    }

    /// Sub-area ① — ANALYSIS (paid API): the verdict and rationale one Analyze
    /// run wrote, the Direction prompt it reads, its two verbs, and the two
    /// taste dials that steer them. Body migrated verbatim from
    /// `develop::dev_ai` (R22 #4); R30 moved the LIBRARY half out of it into
    /// [`AutoShadeApp::ai_libraries`], so this fold is now exactly the controls
    /// that spend money — which is what its 「· paid API」 tag claims while it
    /// is collapsed.
    ///
    /// Default OPEN: it is the panel's first read.
    fn ai_analysis(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Analysis"))
            .id_salt("sec_ai_analysis")
            .default_open(true)
            // Headless layout tests must see these rows — a test frame never
            // clicks a header, and the Direction prompt carries the #14a width
            // rule. Only `cfg(test)` forces it; a real run keeps the user's
            // own fold state.
            .open(fold_open_in_tests())
            , |ui| {
            // The analysis output lives in ONE bounded box (2026-10-13, user:
            // 「思考过程输出有时候太长了会占满屏幕」): the verdict, the rationale
            // sentence and the deep-thinking working scroll inside
            // ANALYSIS_BOX_MAX_H, and once they overflow it a verb opens the
            // whole text in a window of its own (`analysis_full_window`).
            //
            // The box's height, and whether the verb is offered, are decided
            // by how tall the text stands at the panel's NARROWEST width
            // (2026-11-17), not at the width it is drawn at. The box used to
            // shrink to its text and offer the verb on overflow, both read
            // off the drawn frame: a few lines of analysis took one line
            // fewer as the panel's edge was dragged wider, the box lost that
            // line, the verb came and went, and every row below moved. The
            // text still fills the box's real width — a wider box may end
            // with a little air under its last line.
            if self.has_analysis_output() {
                let mut need = 0.0;
                // The box's drawn rect is read by the tests alone, now that
                // the verb below is decided by `need`.
                let _box = egui::Frame::group(ui.style())
                    .show(ui, |ui| {
                        need = self.analysis_height_at(ui, steady_width(ui));
                        egui::ScrollArea::vertical()
                            .id_salt("ai_analysis_box")
                            .max_height(need.min(ANALYSIS_BOX_MAX_H))
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.analysis_output(ui))
                    })
                    .inner;
                #[cfg(test)]
                {
                    self.analysis_box_rect = Some(_box.inner_rect);
                }
                if need > ANALYSIS_BOX_MAX_H + 0.5 && action_row(ui, true, tr(lang, "View full text…")).clicked() {
                    self.show_analysis_full = true;
                }
            }
            // Library OR direction (user ruling 2026-10-14): the switch heads
            // the controls it chooses between, and greys the other side.
            //
            // Each choice's name is a small caption on a line of its own, and
            // its radios stand on one row under it (2026-11-17). With the
            // name in front of the radios, the row wrapped where its labels
            // ran out of room, and on the panel's real width that point came
            // and went as the edge was dragged — the third radio dropped to a
            // line of its own and everything below jumped 32 px. Under their
            // caption the radios fit one row at the panel's narrowest width
            // in both languages, and the two rows begin on one x.
            // `steady_wrapped` stays as the container: a longer translation
            // would wrap at the steady width — one number of lines whatever
            // the panel's width — where a plain row would push the panel
            // wider.
            use autoshade::pipeline::Guide;
            sub_caption(ui, tr(lang, "Guided by"));
            steady_wrapped(ui, |ui| {
                ui.radio_value(&mut self.guide, Guide::Library, tr(lang, "Reference library")).on_hover_text(tr(
                    lang,
                    "The AI follows the finished photos in your reference library closest to this one; the Direction text is not sent.",
                ));
                ui.radio_value(&mut self.guide, Guide::Direction, tr(lang, "Direction")).on_hover_text(tr(
                    lang,
                    "The AI follows the Direction you type; the reference library is not read.",
                ));
            });
            let by_direction = self.guide == Guide::Direction;
            ui.add_enabled_ui(by_direction, |ui| {
                // #14a: was `desired_width(f32::INFINITY)` — a full-panel ribbon on a
                // wide side panel. `prompt_field` caps it, widens while focused and
                // shows the whole text on hover.
                let _field = prompt_field(
                    ui,
                    &mut self.guidance,
                    tr(lang, "e.g. warmer and moodier, lift the shadows"),
                );
                #[cfg(test)]
                {
                    self.prompt_rects.push(_field.rect);
                }
            });
            // The prompt's trigger sits DIRECTLY under it (user feedback:
            // the toolbar Analyze button sat nowhere near the text it
            // consumes). The old 「AI Refine」 beside it is gone (user ruling
            // 2026-10-20): adjusting the edit you are looking at has its own
            // fold with its own request box — `ai_adjust_edit` below.
            //
            // `analyze_inflight` too, or ✕ leaves this ENABLED while
            // `start_analyze` silently refuses (it must refuse — a request
            // the cancelled analysis had already sent may still be on the
            // wire; since 2026-11-28 no further one starts after ✕). A
            // button that looks live and does nothing, with the status
            // line saying the app is free, is worse than one that says why
            // it is greyed.
            let ready = self.src_path.is_some() && !self.busy && !self.analyze_inflight;
            let waiting = self.analyze_inflight && !self.busy;
            let why = |ui: egui::Response| {
                if waiting {
                    ui.on_hover_text(tr(
                        lang,
                        "the cancelled AI analysis is still finishing the request it had already sent — this re-arms when that ends",
                    ))
                } else {
                    ui
                }
            };
            if why(primary_row(ui, ready, tr(lang, "AI Analyze"))
                .on_hover_text(trf(lang,
                    "The AI finishes the photo as you ask: the reference library or the Direction above (the switch \
                     picks one) is the brief, and Strength says how far to go. The analysis model edits the develop \
                     CONTROLS - sliders, colour tools, curves and masks - starting from the photo's initial develop; \
                     this computer renders the result, measures each area against the look the model stated (and the \
                     references' numbers), and scales each group of edits until it gets there. The result is checked \
                     against your brief; while it falls short the edits are revised, up to {rounds} times, each time \
                     from the best result so far, and the best is kept. Written into the sliders and saved whatever \
                     the check says (its verdict is in the rationale) - undoable, and every value can be tweaked by \
                     hand. COST: at most {n} analysis-model calls with images; no reverse fit.",
                    &[("rounds", &autoshade::pipeline::EDIT_REVISION_ROUNDS.to_string()), ("n", &autoshade::pipeline::EDIT_MAX_CALLS.to_string())],
                )))
                .clicked()
            {
                self.start_analyze(None);
            }
            // The two TASTE DIALS get their own lines, below the verbs (R23-3).
            //
            // They used to share the verbs' row, with a note claiming the wrap kept
            // Style on-panel at narrow widths. It did not: `egui::Slider` lays its
            // value box, track and LABEL out in a nested `ui.horizontal`, and a
            // nested row never wraps in a wrapping parent — it overflows and is
            // clipped. At the default 320 px side panel the row drew only Style's
            // value ("30"), with the word "Style" itself off-panel, and a headless
            // frame confirms it. Adding a second dial to that row hid it outright.
            // One dial per line is also what every other slider in this app does.
            ui.add_enabled_ui(!by_direction, |ui| ui.horizontal_wrapped(|ui| {
                #[cfg(test)]
                {
                    self.guide_gate_enabled = Some((by_direction, ui.is_enabled()));
                }
                // #16: the ONE slider in the app that never went through the
                // panel's own helper — a bare `egui::Slider` with `show_value(false)`
                // and a hand-rolled "30%" label beside it, so it alone had no
                // double-click / right-click reset and no hover ↑/↓ nudge, and its
                // 0..1 storage was shown on a scale nothing else in the UI uses.
                // `slider_pct_hinted` puts it on the same 0..100 track as every
                // other stored fraction (Amount, feathers, tolerance), resets to the
                // shared default, and keeps the explanation as the tooltip's first
                // line instead of on a separate label.
                Self::slider_pct_hinted(
                    ui,
                    lang,
                    tr(lang, "Style"),
                    &mut self.style_strength,
                    1.0,
                    STYLE_STRENGTH_DEFAULT,
                    tr(lang, "How far AI proposals follow the looks in your reference library: below 85% they stay within its grading, from 85% they reproduce its look (0 = ignore it). Greyed while the Direction guides."),
                );
                // R23-2: a slider that provably cannot do anything must not read as
                // live. The old one showed 30% and a tooltip about "your past XMP
                // editing habits" on a fresh install with no library at all — a
                // control that was permanently inert with nothing saying so. Only
                // when the status is KNOWN and negative (never while it is still
                // being read, which would flash a false warning every launch).
                if matches!(
                    self.style_info,
                    Some(autoshade::library::Summary::Absent | autoshade::library::Summary::Unusable(_))
                ) {
                    ui.label(
                        egui::RichText::new(tr(lang, "⚠ no library"))
                            .color(ui.visuals().warn_fg_color)
                            .small(),
                    )
                    .on_hover_text(tr(lang,
                        "This slider does nothing until a reference library is built — the 「Reference library」 section below builds one.",
                    ));
                }
            }));
            // R23-3 (feedback #5): the SECOND taste axis, directly under the first —
            // they are a PAIR, and the whole reported problem was that only the style
            // half existed, so "lean on my habits" was the only dial there was and it
            // bought MORE restraint. Same helper as Style, so it gets the same 0..100
            // track, double-click reset and ↑/↓ nudge.
            Self::slider_pct_hinted(
                ui,
                lang,
                tr(lang, "Strength"),
                &mut self.grade_strength,
                1.0,
                GRADE_STRENGTH_DEFAULT,
                tr(lang,
                    "How bold the AI's edit is — a different axis from Style, which asks how closely it copies your references. From 41% up the AI must decide each colour control explicitly; the default 65% (double-click to reset) leans a little bolder. Above 70% it is told to use its controls at a strength a viewer can see, and the visual review may run up to 3 rounds — the same ceiling 「Deep thinking」 raises it to; either one alone makes the worst case 17 API calls (10 carrying images). The clipping and white-point safeguards never loosen.",
                ),
            );
            let has_direction = by_direction && !self.guidance.trim().is_empty();
            ui.add_enabled_ui(has_direction, |ui| {
                #[cfg(test)]
                {
                    // The gate's own witness (same seam as `ai_gate_enabled`): a
                    // comment cannot keep the wrapper here.
                    self.adherence_gate_enabled = Some(ui.is_enabled());
                }
                Self::slider_pct_hinted(
                    ui,
                    lang,
                    tr(lang, "Adherence"),
                    &mut self.direction_adherence,
                    1.0,
                    autoshade::recipe::DirectionAdherence::DEFAULT,
                    tr(lang, "How closely the AI follows your direction; disabled until the Direction guides and has text. At 40% or below it is a Hint; from 40% to 70% it is followed (Direct); above 70% it is a firm Brief. It changes only what the AI is asked, never a slider limit."),
                );
            });
            // R23-4 (feedback #13): the THIRD analysis-side control, under the two
            // dials it modifies — the target score and round budget it unlocks are
            // read off the Strength band directly above it.
            check(ui, &mut self.deep_think, tr(lang, "Deep thinking"))
                .on_hover_text(tr(lang,
                    "For the slider-value analysis only (the fallback where the AI edit cannot run): make the AI show its work and let it iterate. The proposal must first name what it sees, decide EACH tool family (tone / white balance / presence / HSL / colour grading / curves / detail / framing / masks) with a reason, state the look it is going for, and end by critiquing its own answer — those three sentences land in the 「Deep thinking」 box under the rationale. It also asks the analysis model for one step more reasoning effort (only when a tier other than 「provider default」 is set in Settings), and lets the visual judge keep going until it scores well enough: 2 rounds at a balanced Strength, 3 above 70%. COST: that analysis is at worst 11 AI calls (6 with images, 9 high-detail frames); with this box ticked OR Strength above 70% — either one alone is enough — it is at worst 17 calls (10 with images, 17 high-detail), plus roughly 10-20% more output tokens per proposal. Batch and the eval harness never do this.",
                ));
            });
    }

    /// Sub-area ①b — ADJUST THE SELECTED VARIANT (paid API; user ruling
    /// 2026-10-20, replacing 「AI Refine」). The request box and its verb,
    /// together: the AI is shown the selected card AS IT LOOKS NOW and its
    /// recipe, and returns the complete recipe that replaces it — every
    /// develop control, and parts of the picture selected by content through
    /// masks the local segmenter cuts (`pipeline::adjust_envelope`,
    /// `segment::resolve_ai_masks`). Lands like an analysis: into the sliders,
    /// undoable, and on a new ✎ card when the selected card is the pristine ✨.
    fn ai_adjust_edit(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add_space(SPACE_XS);
        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Adjust the selected variant"))
            .id_salt("sec_ai_adjust_edit")
            .default_open(true)
            .open(fold_open_in_tests())
            , |ui| {
                // Where the AI verbs that did NOT move to this panel live.
                explainer(ui, tr(lang, "Pixel-level AI tools stay at their tools: select subject / select sky in Local Masks, denoise in Detail, heal and fill in Retouch."));
                explainer(ui, tr(lang, "Type what to change on the selected card; the AI changes the card's controls toward it and keeps everything else as it is."));
                let _field = prompt_field(
                    ui,
                    &mut self.adjust_edit_prompt,
                    tr(lang, "e.g. darken the sky a little, warm the faces, more texture on the rocks"),
                );
                #[cfg(test)]
                {
                    self.prompt_rects.push(_field.rect);
                }
                let ready = self.src_path.is_some() && !self.busy && !self.analyze_inflight;
                let asked = ready && !self.adjust_edit_prompt.trim().is_empty();
                let resp = primary_row(ui, asked, tr(lang, "🤖 AI adjust"))
                    .on_hover_text(trf(lang,
                        "Adjust the SELECTED card's develop as you ask: the analysis model sees the card as it looks now \
                         with its controls and changes those controls toward your request - sliders, colour tools, \
                         curves, and masks for a part of the picture - keeping every other control as it is; this \
                         computer measures the result and scales the edits until they get there, and the result is \
                         checked against the request and, while it falls short, revised up to {rounds} times from the \
                         best result so far. The card's crop, lens corrections, your own masks and a reverse fit's \
                         work are kept. Written into the sliders - undoable. COST: at most {n} analysis-model calls \
                         with images. Enabled once the request box has text.",
                        &[("rounds", &autoshade::pipeline::EDIT_REVISION_ROUNDS.to_string()), ("n", &autoshade::pipeline::EDIT_MAX_CALLS.to_string())],
                    ));
                #[cfg(test)]
                {
                    self.adjust_edit_btn_enabled = Some(resp.enabled());
                }
                if resp.clicked() {
                    let request = self.adjust_edit_prompt.clone();
                    self.start_analyze(Some(request));
                }
            });
    }

    /// Sub-area ② — the REFERENCE LIBRARY (local): finished photos whose look
    /// an analysis may follow — which library, how to build it, and the two
    /// switches an analysis reads.
    ///
    /// COLLAPSED by default because it is a setup-time surface: built once,
    /// then left alone. The status line is half the feature (R23-2: "I have no
    /// idea which library it is referencing"), so it heads the fold.
    fn ai_libraries(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        // Read the status ONCE per session (cached in `style_info`). OUTSIDE
        // the fold on purpose: the Style slider's own 「⚠ no library」 flag one
        // sub-area up reads this same answer, so a collapsed fold must not
        // starve it. Not in tests: a headless frame would spawn a worker
        // reading the developer's own store; tests set `style_info` directly.
        if !cfg!(test) && self.style_info.is_none() && !self.style_info_loading {
            self.start_style_info();
        }
        ui.add_space(SPACE_XS);
        // Read off the SAME comparison the pipeline makes
        // (`GradeRequest::library_style`), so the two can never disagree
        // about what "reads a library" means.
        let by_direction = self.guide == autoshade::pipeline::Guide::Direction;
        let reads_a_library = !by_direction && self.style_strength > 0.0;
        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Reference library"))
            .id_salt("sec_ai_libraries")
            .default_open(false)
            // Headless layout tests must see these rows: a test frame never
            // clicks a header, and an unopened fold makes an assertion about
            // them silently vacuous instead of red.
            .open(fold_open_in_tests())
            , |ui| {
                self.ai_library_status(ui);
                self.ai_library_build(ui);
                if !reads_a_library {
                    // Outside the disabled scope below: the sentence that
                    // explains a greyed control must not itself be greyed.
                    let why = if by_direction {
                        tr(lang, "Guided by the Direction: the analysis reads no library")
                    } else {
                        tr(lang, "Style is at 0%: the analysis reads no library")
                    };
                    explainer(ui, why);
                }
                ui.add_enabled_ui(reads_a_library, |ui| {
                    #[cfg(test)]
                    {
                        self.ai_library_read_enabled = Some(ui.is_enabled());
                    }
                    self.ai_library_use(ui);
                });
            });
    }

    /// Which library, how big, how old, and where — or why there is none.
    fn ai_library_status(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        // What the hover adds to the short line.
        let mut detail = String::new();
        let line = match &self.style_info {
            Some(autoshade::library::Summary::Built { photos, phrased, with_settings, dir, age }) => {
                let mut t = trf(
                    lang,
                    "{n} finished photos · from {path} · {m} with look phrases",
                    &[("n", &photos.to_string()), ("path", dir), ("m", &phrased.to_string())],
                );
                if *with_settings > 0 {
                    t.push_str(" · ");
                    t.push_str(&trf(lang, "{k} with RAW settings", &[("k", &with_settings.to_string())]));
                }
                if let Some(age) = age {
                    // Coarse buckets, no calendar arithmetic: "how stale is my
                    // library" is answered by hours or days, and both spellings
                    // avoid a plural rule.
                    const HOUR: u64 = 3600;
                    let secs = age.as_secs();
                    t.push_str(" · ");
                    t.push_str(&if secs < 48 * HOUR {
                        trf(lang, "built {hours}h ago", &[("hours", &(secs / HOUR).to_string())])
                    } else {
                        trf(lang, "built {days}d ago", &[("days", &(secs / (24 * HOUR)).to_string())])
                    });
                }
                detail = t;
                egui::RichText::new(trf(lang, "{n} finished photos", &[("n", &photos.to_string())])).small()
            }
            Some(autoshade::library::Summary::Unusable(err)) => egui::RichText::new(trf(
                lang,
                "The reference library could not be read ({err}) — rebuild it below.",
                &[("err", err)],
            ))
            .color(ui.visuals().warn_fg_color)
            .small(),
            Some(autoshade::library::Summary::Absent) => {
                detail = tr(lang,
                    "No reference library yet — the Style slider above has nothing to follow. Pick a folder of finished photos whose look you like (JPEG, TIFF or PNG exports).",
                ).to_string();
                egui::RichText::new(tr(lang, "No reference library yet")).weak().small()
            }
            None => egui::RichText::new(tr(lang, "reading the reference library…")).weak().small(),
        };
        // Wrapped at the steady width, as every note of the column is: the
        // no-library sentence runs to several lines.
        let file = trf(lang, "Library file: {path}", &[("path", &abs_display(&autoshade::library::path()))]);
        steady_label(ui, line).hover_always(if detail.is_empty() { file } else { format!("{detail}\n{file}") });
    }

    /// The folder picker, the build button, the phrase switch and progress —
    /// the BUILD side, live at every Style value; only a running build greys it.
    fn ai_library_build(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let building = self.style_build_inflight;
        let mut pick = false;
        let mut build: Option<PathBuf> = None;
        ui.add_enabled_ui(!building, |ui| {
            #[cfg(test)]
            {
                self.ai_library_build_enabled = Some(ui.is_enabled());
            }
            // 🗂, the same glyph Settings uses for a folder action: the
            // embedded font subset covers it already (📂 is not in it).
            let cell = columns(ui, 2);
            ui.horizontal(|ui| {
            if action_in(ui, cell, true, tr(lang, "🗂 Pick folder…"))
                .on_hover_text(tr(lang,
                    "Choose a folder of finished photos whose look you like — your own exports or anyone's. Nothing reads their .xmp: each photo is measured from its pixels. Building starts as soon as you choose.",
                ))
                .clicked()
            {
                pick = true;
            }
            // Rebuilding needs a folder: the remembered one, or one picked now.
            let have = self.style_src_dir.clone().filter(|d| d.is_dir());
            let label = if building { tr(lang, "building…") } else { tr(lang, "🔄 Build / rebuild") };
            let resp = primary_in(ui, cell, have.is_some(), label).on_hover_text(if have.is_some() {
                tr(lang,
                    "Measure every finished photo in that folder (local compute, no API cost). A rebuild measures only new or changed photos. It cannot be cancelled, and a failed build leaves your existing library untouched.",
                )
            } else {
                tr(lang, "Pick a folder first")
            });
            if resp.clicked() {
                build = have;
            }
            });
            // The RAW folder for the settings check: optional, remembered, and
            // read on the next build.
            let raw_note = match &self.style_raw_dir {
                Some(d) => abs_display(d),
                None => tr(lang, "no RAW folder: references go without settings").to_string(),
            };
            let mut pick_raw = false;
            ui.horizontal(|ui| {
            let has_raw = self.style_raw_dir.is_some();
            let cell = beside_glyphs(ui, usize::from(has_raw));
            if toggle_in(ui, cell, has_raw, tr(lang, "🗂 RAW folder…"))
                .on_hover_text(format!("{raw_note}\n{}", tr(lang,
                    "Optional: the folder your RAWs live in. On the next build each finished photo's RAW is found by its file name; when the RAW's .xmp develops to the finished photo, its settings go to the AI beside that reference. A .xmp that develops to a different picture (an older version, or work done later in Photoshop) is ignored.",
                )))
                .clicked()
            {
                pick_raw = true;
            }
            if has_raw && glyph(ui, true, "✕")
                .on_hover_text(tr(lang, "Stop looking for RAW settings"))
                .clicked()
            {
                self.style_raw_dir = None;
            }
            });
            if pick_raw && let Some(d) = rfd::FileDialog::new().pick_folder() {
                self.style_raw_dir = Some(d);
            }
            check(ui, &mut self.style_describe, tr(lang, "Write look phrases (local model)"))
                .on_hover_text(tr(lang,
                    "A local model (Qwen3-VL-2B, 4.3 GB, downloaded once; builds get slower) writes a few phrases per photo about its GRADE — \"warm, faded, low contrast\" — which go to the AI beside each reference. Nothing leaves this machine and nothing is billed. Off = the references go without words.",
                ));
        });
        if let Some((stage, done, total)) = self.style_build_progress {
            ui.label(
                egui::RichText::new(trf(
                    lang,
                    "{stage}: {done} / {total} photos",
                    &[("stage", tr(lang, stage.label())), ("done", &done.to_string()), ("total", &total.to_string())],
                ))
                .weak()
                .small(),
            );
        }
        // rfd after the row is laid out: the dialog is modal and blocks.
        if pick {
            let mut dialog = rfd::FileDialog::new();
            // Reopen where the last build ran, when that folder still exists.
            if let Some(d) = self.style_src_dir.clone().filter(|d| d.is_dir()) {
                dialog = dialog.set_directory(d);
            }
            if let Some(dir) = dialog.pick_folder() {
                // Remembered on the PICK: a build that then fails must not
                // lose the folder the rebuild button needs.
                self.style_src_dir = Some(dir.clone());
                build = Some(dir);
            }
        }
        if let Some(dir) = build {
            self.start_style_build(dir);
        }
    }

    /// The READ side: whether an analysis searches the library, and whether
    /// the references also go to the model as pictures.
    fn ai_library_use(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        let built = matches!(self.style_info, Some(autoshade::library::Summary::Built { .. }));
        check(ui, &mut self.style_embed, tr(lang, "Search the library when analysing"))
            .on_hover_text(tr(lang,
                "Each analysis measures this photo with a local model (SigLIP 2, 1.5 GB, downloaded once) and picks the closest references. Building a library turns this on, since the build has already downloaded the model.",
            ));
        if built && !self.style_embed {
            steady_label(
                ui,
                egui::RichText::new(tr(lang, "built, but not searched: the switch above is off"))
                    .color(ui.visuals().warn_fg_color)
                    .small(),
            );
        }
        ui.add_enabled_ui(built && self.style_embed, |ui| {
            check(ui, &mut self.send_style_ref_image, tr(lang, "Also show the model the reference photos"))
                .on_hover_text(if built {
                    tr(lang,
                        "WILL UPLOAD UP TO 3 MORE IMAGES per analysis call: the closest reference photos, so the model can match their look by eye as well as by words. COST: each is billed as one more image — and a revision round sends them again. They are never stored by the provider (store:false), and the rationale says how many went. Off = the references go as words only.",
                    )
                } else {
                    tr(lang, "Build a reference library first — there is no reference photo to send")
                });
        });
    }

    /// Sub-area ③ — WHOLE-IMAGE GENERATION (paid API): let gpt-image DIRECTLY produce the
    /// picture (the optional "GPT makes the image" path). Distinct from AI
    /// Analyze, which emits a faithful parametric recipe. The result becomes a
    /// new「AI 生成」variant in the strip below; the reverse-fit sub-area under
    /// this one then closes the loop, adding a「反推」variant whose look lives
    /// in an editable recipe (full-res + XMP). No more "continue from master"
    /// button — each result is its own selectable variant, so a slider edit can
    /// never revert or double-cook it.
    ///
    /// Collapsed by default: this is the OPTIONAL path (and the paid one), so
    /// the analysis sub-area at the top stays the panel's first read. R30 put
    /// the cost in the header text as well — a collapsed fold that says
    /// 「· paid API」 is the only warning a user gets before opening it.
    fn ai_generate(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add_space(SPACE_XS);
        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Generate whole image"))
            .id_salt("sec_ai_reimagine")
            .default_open(false)
            // Headless layout tests must see this row: it carries the R19
            // width arithmetic, and a test frame never clicks a header. Only
            // `cfg(test)` forces it; a real run keeps the user's fold state.
            .open(fold_open_in_tests())
            , |ui| {
                // This entry's OWN style prompt, right next to its trigger
                // (it used to silently borrow the Direction field at the top
                // of the panel — a prompt and its button belong together).
                ui.horizontal_wrapped(|ui| {
                    // The prompt field's width reserve follows the BUTTON'S
                    // localized label, measured — the old fixed 130 px was
                    // one pixel SHORT of the English "✨ Generate image"
                    // (131 px at Button style + padding; the zh label needs
                    // only 103), so the button's text wrapped into two
                    // lines, twice the height of every neighbour (R19 user
                    // report). Extend-mode is the belt to the measured
                    // braces: the button can never wrap internally again —
                    // which is also why the row math must be EXACT, frame
                    // margins included: with Extend, any surplus stops
                    // being absorbed by a wrap and instead widens the
                    // auto-fitting side panel by that surplus EVERY frame
                    // (probed: +8 px/frame runaway when the TextEdit's own
                    // frame margin was left out of the reserve). The margin
                    // is therefore read ONCE here — the app's one field
                    // margin, `util::field_margin` — and handed to the widget,
                    // so the arithmetic and the widget can never disagree.
                    let te_margin = field_margin(ui);
                    let btn_label = tr(lang, "✨ Generate image");
                    let btn_w = ui
                        .painter()
                        .layout_no_wrap(
                            btn_label.to_owned(),
                            egui::TextStyle::Button.resolve(ui.style()),
                            ui.visuals().text_color(),
                        )
                        .size()
                        .x
                        + 2.0 * ui.spacing().button_padding.x;
                    // …and #14a caps the RESULT at FIELD_W_MAX, which only stops
                    // an 800 px panel from drawing an 800 px prompt ribbon —
                    // clamping DOWNWARD cannot feed the runaway above.
                    //
                    // The FLOOR is the honest half: FIELD_W_MIN does ask for
                    // more than a very narrow row has, the shape the runaway
                    // came from. It cannot self-feed the way the runaway did,
                    // because the demand is a CONSTANT 80 px rather than one
                    // defined in terms of `available_width()` — the panel widens
                    // once to fit it and then the surplus is gone. Behaviour is
                    // unchanged from R19 either way: FIELD_W_MIN IS that row's
                    // own `.max(80.0)`, now a named token (theme.rs). Both are
                    // consts with MIN < MAX, so `clamp` cannot hit its panicking
                    // case.
                    let field_w = (ui.available_width()
                        - btn_w
                        - ui.spacing().item_spacing.x
                        - te_margin.sum().x)
                        .clamp(FIELD_W_MIN, FIELD_W_MAX);
                    // The hint ends in 「…」 where the field ends, and an empty
                    // field shows the whole of it on hover (2026-11-17) — it
                    // used to run on under the frame and stop mid-letter.
                    let hint = tr(lang, "style to repaint toward — e.g. golden-hour glow, moody film look");
                    let shown = elided_hint(ui, hint, field_w);
                    let cut = shown.elided && self.reimagine_prompt.is_empty();
                    let _field = ui.add(
                        egui::TextEdit::singleline(&mut self.reimagine_prompt)
                            .margin(te_margin)
                            .desired_width(field_w)
                            .hint_text(shown),
                    );
                    let _field = if cut { _field.on_hover_text(hint) } else { _field };
                    #[cfg(test)]
                    {
                        self.prompt_rects.push(_field.rect);
                    }
                    ui.add_enabled_ui(!self.busy, |ui| {
                        let resp = ui.add(primary_button(btn_label).wrap_mode(egui::TextWrapMode::Extend));
                        #[cfg(test)]
                        {
                            self.reimagine_btn_rect = Some(resp.rect);
                        }
                        if resp
                            .on_hover_text(tr(lang,
                                "Repaint the whole image with gpt-image, styled by the prompt on the left \
                                 (empty = a neutral finished develop). Repainted pixels = not faithful; the \
                                 result is added as an 「AI generated」 variant at the bottom and switched to; \
                                 it stays as generated, and your tweaks continue on an ✎ card beside it. Models that accept any size \
                                 (gpt-image-2) reach ~8MP, others ~1.5K. Needs an image API (OPENAI_API_KEY, or the OAuth image bridge in Settings).",
                            ))
                            .clicked()
                        {
                            self.start_reimagine();
                        }
                    });
                });
                // Its OWN row, deliberately: a fourth item in the wrapped
                // prompt+button row re-opens the R19 width arithmetic.
                check(ui, 
                    &mut self.reimagine_retry,
                    tr(lang, "auto-retry once if the result diverges"),
                )
                .on_hover_text(trf(
                    lang,
                    "After generating, the structural divergence D vs the original is measured. \
                     If D ≥ {limit} (the reverse-fit's atmosphere threshold), buy ONE more \
                     generation — a second paid image — and keep the closer result. \
                     Off = never spend extra.",
                    &[("limit", &format!("{:.2}", autoshade::fit::DIVERGENCE_GLOBAL))],
                ));
                explainer(ui, tr(lang, "After generating, use 「Reverse-fit recipe」 to turn the look into an editable base layer \
                         (the full-resolution way)."));
                // The way back from the fit prompt's 「Don't ask again」
                // (v1.17.0). It sat in the reverse-fit fold until the stepped
                // strength (2026-11-10); it is about what happens AFTER a
                // generation, so it closes this fold. A preference: no gate.
                check(ui, &mut self.ask_fit_after_generate, tr(lang, "Ask after each AI generation"))
                    .on_hover_text(tr(lang,
                        "When 「AI generate」 lands a new ✨ card, ask whether to reverse-fit it and from which negative (the ▣ original unless you pick another).",
                    ));
            });
    }

    /// Adjust owns every input, its painted area included (`BrushOwner::Adjust`).
    /// Generated and Edited both read AI pixels; the negative never does.
    pub(crate) fn can_adjust(&self) -> bool {
        !self.busy && self.active_on_ai_pixels()
            && (self.area_painted(BrushOwner::Adjust) || !self.adjust_prompt.trim().is_empty())
    }

    fn ai_adjust(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add_space(SPACE_XS);
        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Adjust generated image"))
            .id_salt("sec_ai_adjust")
            .default_open(false)
            .open(fold_open_in_tests())
            , |ui| {
                let _field = prompt_field(
                    ui,
                    &mut self.adjust_prompt,
                    tr(lang, "what to change — e.g. make the sky bluer, remove the wires on the left; blank with a painted area = remove"),
                );
                #[cfg(test)]
                {
                    self.prompt_rects.push(_field.rect);
                }
                // One cell of the two-column grid, and it says what it sets
                // (2026-11-17): the bare 「high ▾」 at its text's own width
                // named no setting and lined up with nothing. 「Quality · …」
                // is the Normal panel's own spelling of the same dropdown.
                self.brush_row(ui, BrushOwner::Adjust);
                let note = if !self.active_on_ai_pixels() {
                    tr(lang, "select a ✨ AI generated card (or its ✎ edit) first")
                } else if self.area_painted(BrushOwner::Adjust) {
                    tr(lang, "painted area only")
                } else {
                    tr(lang, "whole image (paint an area to limit it)")
                };
                let resp = ui.horizontal(|ui| {
                let cell = columns(ui, 2);
                egui::ComboBox::from_id_salt("adjust_quality")
                    .selected_text(format!("{} · {}", tr(lang, "Quality"), tr(lang, ["high", "medium", "low"][self.adjust_quality.min(2)])))
                    .width(cell.x)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.adjust_quality, 0, tr(lang, "high"));
                        ui.selectable_value(&mut self.adjust_quality, 1, tr(lang, "medium"));
                        ui.selectable_value(&mut self.adjust_quality, 2, tr(lang, "low"));
                    })
                    .response
                    .on_hover_text(tr(lang, "gpt-image render quality — higher looks better and costs more per image"));
                // This fold's own brush and painted area (2026-09-27): it used
                // to read the Retouch panel's shared mask with no control here.
                primary_in(ui, cell, self.can_adjust(), tr(lang, "✨ Adjust"))
                    .hover_always(format!("{note}\n{}", tr(lang,
                        "Change the generated picture with the prompt: the whole image, or only the painted area when this section's brush has strokes (blank = remove there). One gpt-image call per adjust — costs per image. The result is a new ✨ AI generated card; this card stays as it is; crop / straighten are not carried (set them on the new card). Needs an image API (OPENAI_API_KEY, or the OAuth image bridge in Settings).",
                    )))
                }).inner;
                #[cfg(test)]
                {
                    self.adjust_btn_enabled = Some(resp.enabled());
                }
                if resp.clicked() {
                    self.start_adjust();
                }
            });
    }

    /// Sub-area ⑤ — REVERSE-FIT (local; the AI review is paid): turn the
    /// freshly generated look back into an
    /// editable recipe — how the low-res experiment becomes a full-res, XMP-able
    ///「反推」variant. A PEER of the generation sub-area, not a row inside it:
    /// its own strength (one stepped control since 2026-11-10: the budget,
    /// the local areas and the optional AI review were a slider and four
    /// switches, zoned fit once in Settings two panels away) is a setting for
    /// this verb, and burying it one fold deeper than the verb was the
    /// scattering this panel exists to end.
    ///
    /// R30 gave it a header of its own (it was a `group_caption` under a
    /// separator) and left it OPEN by default: the fit and the extract are
    /// local and free; only the top step (the AI review) is paid, and its
    /// line under the control says so.
    /// What the reverse-fit does, in one sentence: the fold's verb says it on
    /// hover and the fit prompt says it in its body.
    pub(crate) fn fit_explainer(lang: Lang) -> &'static str {
        tr(lang,
            "Statistical fit: reverse the freshly generated look into editable develop params \
             (local, no API cost). The result is the base layer of a new card, and your own \
             sliders over it start at 0; hit Export to render the full-resolution result.",
        )
    }

    fn ai_reverse_fit(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang;
        ui.add_space(SPACE_XS);
        card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Match a look (reverse-fit)"))
            .id_salt("sec_ai_reverse_fit")
            .default_open(true)
            // Same reason as the folds above: a headless frame never clicks a
            // header, and this body carries the row whose width runaway
            // `the_generate_button_stays_one_line_and_the_panel_stays_put`
            // exists to catch.
            .open(fold_open_in_tests())
            , |ui| {
            let can_fit = self.fit_target().is_some() && self.source_preview.is_some();
            // Fitting a card onto itself recovers nothing new: the greyed verbs
            // say so, and where to choose another target.
            let why = {
                if self.source_preview.is_some() && self.fit_target_is_source() {
                    tr(lang,
                        "The target and the starting point are the same card — pick another card under To:, or choose a reference.")
                } else {
                    tr(lang,
                        "Pick a reference below, or choose a card under To:, to reverse-fit a recipe.")
                }
            };
            // ── the SOURCE row (2026-09-30, user decision): which negative the
            // fit solves FROM — the ▣ card or any ◈ / ▦ master — named and
            // choosable. Until then the fold showed the target only, and the
            // source was a rule nobody could see (`negative_index`).
            let (auto, sources) = self.fit_source_menu();
            if !sources.is_empty() {
                let shown = match self.fit_from.as_deref() {
                    Some(id) => sources.iter().find(|(s, _)| s == id).map(|(_, l)| l.clone()),
                    None => None,
                }
                .unwrap_or_else(|| auto.clone());
                let mut pick: Option<Option<String>> = None;
                let busy = self.busy;
                ui.horizontal(|ui| {
                    // The row's width is measured at its start, before the
                    // label, and capped at FIELD_W_MAX (`columns`), so the menu
                    // ends on the same right edge as the buttons under it;
                    // `available_width()` alone stretched it across a wide
                    // panel (2026-10-01 user report).
                    let row = columns(ui, 1).x;
                    // `row_label`: the one look of a name in front of a
                    // dropdown; its cell is the text's width rounded up, which
                    // is what comes off the menu's budget.
                    let label = row_label(ui, tr(lang, "From:"), &[]).rect.width().ceil();
                    let menu = (row - label - ui.spacing().item_spacing.x).max(FIELD_W_MIN);
                    let _menu = ui.add_enabled_ui(!busy, |ui| {
                        egui::ComboBox::from_id_salt("fit_from")
                            .width(menu)
                            .truncate()
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(self.fit_from.is_none(), &auto).clicked() {
                                    pick = Some(None);
                                }
                                for (id, label) in &sources {
                                    let on = self.fit_from.as_deref() == Some(id.as_str());
                                    if ui.selectable_label(on, label).clicked() {
                                        pick = Some(Some(id.clone()));
                                    }
                                }
                            })
                            .response
                            .on_hover_text(tr(lang,
                                "The negative the reverse-fit starts FROM: the ▣ original, or a ◈ denoised / ▦ stacked master. Automatic = the ◈ / ▦ card you stand on, else the first one in the strip, else ▣.",
                            ))
                    });
                    #[cfg(test)]
                    {
                        self.fit_from_rect = Some(_menu.inner.rect);
                    }
                });
                if let Some(p) = pick {
                    self.fit_from = p;
                }
            }
            // ── the TARGET row (2026-12-20, user decision): any card in the
            // strip, built like the From row. Hidden while a reference file
            // is picked — the file is the target then, and the row below
            // names it.
            let (auto_to, targets) = self.fit_target_menu();
            if self.fit_ref.is_none() && !targets.is_empty() {
                let shown = self
                    .fit_to
                    .as_deref()
                    .and_then(|id| targets.iter().find(|(t, _)| t == id).map(|(_, l)| l.clone()))
                    .unwrap_or_else(|| auto_to.clone());
                let mut pick: Option<Option<String>> = None;
                let busy = self.busy;
                ui.horizontal(|ui| {
                    // The From row's width rule, so both menus end on the
                    // verb row's right edge.
                    let row = columns(ui, 1).x;
                    let label = row_label(ui, tr(lang, "To:"), &[]).rect.width().ceil();
                    let menu = (row - label - ui.spacing().item_spacing.x).max(FIELD_W_MIN);
                    let _menu = ui.add_enabled_ui(!busy, |ui| {
                        egui::ComboBox::from_id_salt("fit_to")
                            .width(menu)
                            .truncate()
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(self.fit_to.is_none(), &auto_to).clicked() {
                                    pick = Some(None);
                                }
                                for (id, label) in &targets {
                                    let on = self.fit_to.as_deref() == Some(id.as_str());
                                    if ui.selectable_label(on, label).clicked() {
                                        pick = Some(Some(id.clone()));
                                    }
                                }
                            })
                            .response
                            .on_hover_text(tr(lang,
                                "The card whose look the reverse-fit solves for: any card in the strip, as it would export. Automatic = the card you are on.",
                            ))
                    });
                    #[cfg(test)]
                    {
                        self.fit_to_rect = Some(_menu.inner.rect);
                    }
                });
                if let Some(p) = pick {
                    self.fit_to = p;
                }
            }
            // ── the REFERENCE row (R23-6 B): any finished rendition of this same
            // frame — your own Lightroom export, the camera's JPEG, another RAW
            // developed elsewhere. The generated-variant entry below still works
            // untouched; this one simply stops it from being the only one.
            let mut pick_ref = false;
            let mut clear_ref = false;
            ui.horizontal_wrapped(|ui| {
                // Two cells of the grid, measured at the row's start: the
                // verb, then the file name with its ✕ (2026-09-27, 2026-10-14).
                let cell = columns(ui, 2);
                if action_in(ui, cell, !self.busy, tr(lang, "Choose reference…"))
                    .on_hover_text(tr(lang,
                        "Reverse-fit toward ANY finished version of THIS SAME photo — your own \
                         Lightroom/Capture One export, the camera's JPEG, a TIFF, or another RAW \
                         (developed neutrally first). The fit solves the develop parameters that \
                         reproduce that file's look and leaves your pixels untouched. It must be \
                         the same frame: a different picture is warned about, not refused, and \
                         its result means nothing.",
                    ))
                    .clicked()
                {
                    pick_ref = true;
                }
                if let Some(p) = self.fit_ref.clone() {
                    let name = p
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| p.display().to_string());
                    // The name and its ✕ share the row's second cell, laid
                    // right to left: the ✕ takes the cell's right end and the
                    // name is truncated into what is left (2026-10-14 — a
                    // truncating label took the whole remaining width and
                    // pushed the ✕ onto a line of its own). Truncated, never
                    // wrapped: a file name is one unbreakable word, and egui's
                    // inline layout in a wrapped row ran it past the panel
                    // edge; the full path is on hover.
                    ui.allocate_ui_with_layout(cell, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Bare glyph, not `tr` — the symbol IS the label in
                        // every language (the same rule the variant-strip and
                        // gallery ✕ buttons follow); only the tooltip is
                        // translated.
                        if glyph(ui, true, "✕")
                            .on_hover_text(tr(lang,
                                "Forget this reference and go back to the card chosen under To:",
                            ))
                            .clicked()
                        {
                            clear_ref = true;
                        }
                        ui.add(egui::Label::new(egui::RichText::new(name).weak().small()).truncate())
                            .on_hover_text(p.display().to_string());
                    });
                }
            });
            // rfd OUTSIDE the closure above (it borrows `ui`) and after the row is
            // laid out: the dialog is modal and blocks this thread.
            if pick_ref && let Some(p) = util::photo_file_dialog() {
                self.fit_ref = Some(p);
            }
            if clear_ref {
                self.fit_ref = None;
            }
            // The fit's OWN strength, directly above the verb that reads it (user
            // decision 2026-09-12: a control belongs to the section whose function
            // it serves). Through v1.3.1 the fit silently read the Analysis dial two
            // folds up. Since 2026-11-10 ONE stepped control stands for the budget,
            // the local areas and the paid review (`panels/fit_level.rs`), where a
            // slider and four switches stood. Outside the can_fit gate: it is a
            // persisted preference, not a fit-time verb (review R20-N1), and
            // `start_fit` reads it once when it runs.
            self.fit_level_control(ui);
            self.fit_plug_ins_control(ui);
            ui.add_enabled_ui(!self.busy, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr(lang, "Render device"));
                    ui.radio_value(&mut self.fit_gpu, false, tr(lang, "CPU"));
                    ui.radio_value(&mut self.fit_gpu, true, tr(lang, "GPU")).on_hover_text(tr(lang,
                        "Use the GPU for supported reverse-fit previews. Fall back to CPU automatically.",
                    ));
                });
            });
            // The verb row: two cells today, with room for a third verb in a
            // later version (a wrapped row takes it on the next line).
            ui.horizontal_wrapped(|ui| {
                let cell = columns(ui, 2);
                let can = !self.busy && can_fit;
                if primary_in(ui, cell, can, tr(lang, "Reverse-fit recipe"))
                    .on_hover_text(format!(
                        "{}{}",
                        Self::fit_explainer(lang),
                        tr(lang, " Uses the Reverse-fit strength step above: its budget and the passes it turns on."),
                    ))
                    .hover_greyed(why)
                    .clicked()
                {
                    self.start_fit();
                }
                if action_in(ui, cell, can, tr(lang, "Extract style"))
                    .on_hover_text(tr(lang,
                        "Compare the original / generated images and have the vision model write a reusable \
                         style prompt: auto-fills the Generate image prompt (ready to restyle other photos) and \
                         saves <stem>.style.txt in the delivery folder.",
                    ))
                    .hover_greyed(why)
                    .clicked()
                {
                    self.start_style_prompt();
                }
            });
            });
    }
}

/// Bound on the analysis box's height before it scrolls: about eight body
/// lines — the verdict, a few lines of rationale and the first of the
/// working. The rationale's deterministic tail grows with every note a run
/// raises, so the box used to take whatever the text asked for and an
/// over-long analysis filled the screen (2026-10-13); the rest is one
/// 「View full text…」 away.
pub(crate) const ANALYSIS_BOX_MAX_H: f32 = 160.0;

/// The notes only a DEEP-THINKING analysis produces (`pipeline.rs`, R23-4's
/// three sentences + R23-1b's pixel-tool line): the model's working, as
/// opposed to the deterministic tail every analysis carries. ONE list, so the
/// box and the sentence agree on who takes which note.
fn is_working_note(key: &str) -> bool {
    use autoshade::rationale::keys as k;
    [k::THINK_SCENE, k::THINK_LOOK, k::THINK_CRITIQUE, k::PIXEL_TOOLS].contains(&key)
}

/// A note's args as the `(key, value)` slice `trf` takes.
fn note_args(n: &autoshade::rationale::Note) -> Vec<(&str, &str)> {
    n.args.iter().map(|(k, v)| (*k, v.as_str())).collect()
}

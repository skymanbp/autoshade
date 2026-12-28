// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the AI panel's folds, the reference library, the picker, deep thinking and the library build.

    /// R23-2 (feedback #6): the AI panel OWNS the reference library — its
    /// status, its build entry, and the honesty of the Style slider above it.
    /// All three read the ONE cached status, so this pins the rendered panel in
    /// each state rather than the predicate alone.
    ///
    /// The status is INJECTED: the production panel spawns a worker to read it,
    /// and a headless frame must not go to the developer's own store.
    #[test]
    fn the_ai_panel_says_which_reference_library_it_is_referencing() {
        use autoshade::library::Summary;
        // ── Nothing built: the entry point, the pointer sentence, AND the
        // slider's own warning.
        let mut app = AutoShadeApp { style_info: Some(Summary::Absent), ..Default::default() };
        let mut seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        seen.extend(crate::headings::HOVERS.take());
        for want in ["No reference library yet", "folder of finished photos", "no library", "Pick folder"] {
            assert!(seen.iter().any(|t| t.contains(want)), "missing {want:?}: {seen:?}");
        }

        // ── Built: WHICH library, how big, how old — the answer to "I have no
        // idea which library it is referencing".
        let mut app = AutoShadeApp {
            style_info: Some(Summary::Built {
                photos: 412,
                phrased: 300, with_settings: 0,
                dir: "D:/photos/finished".into(),
                age: Some(std::time::Duration::from_secs(5 * 3600)),
            }),
            ..Default::default()
        };
        let mut seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        seen.extend(crate::headings::HOVERS.take());
        assert!(
            seen.iter().any(|t| t.contains("412") && t.contains("D:/photos/finished") && t.contains("300 with look phrases")),
            "the count, the folder and the phrase coverage: {seen:?}"
        );
        assert!(seen.iter().any(|t| t.contains("built 5h ago")), "and how stale it is: {seen:?}");
        assert!(!seen.iter().any(|t| t.contains("no library")), "no false warning once a library exists: {seen:?}");

        // ── Unusable: the loader's reason, before an analysis is paid for.
        let mut app = AutoShadeApp {
            style_info: Some(Summary::Unusable("it is format v0, this build reads v1".into())),
            ..Default::default()
        };
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(seen.iter().any(|t| t.contains("format v0")), "the cause reaches the user: {seen:?}");
        assert!(seen.iter().any(|t| t.contains("no library")), "and the slider is flagged: {seen:?}");
    }

    /// R30: the AI area is FIVE folds under two section titles (2026-10-21:
    /// generation and reverse-fit first, analysis and auto develop second),
    /// in one order, each saying what it costs in its header — the one thing
    /// a collapsed fold still shows. Both languages, because a tag that only
    /// exists in English is not a disclosure.
    ///
    /// MUTATION THIS KILLS: drop a cost tag or reorder the sub-areas.
    #[test]
    fn the_ai_panel_is_five_folds_that_each_say_what_they_cost() {
        for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Zh] {
            let mut app = AutoShadeApp { lang, ..Default::default() };
            let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
            let want = [
                tr(lang, "AI generation & reverse-fit"),
                tr(lang, "Generate whole image"),
                tr(lang, "Match a look (reverse-fit)"),
                tr(lang, "AI analysis & auto develop"),
                tr(lang, "Analysis"),
                tr(lang, "Adjust the selected variant"),
                tr(lang, "Reference library"),
            ];
            let mut at = 0usize;
            for w in want {
                let i = seen.iter().skip(at).position(|t| t == w).unwrap_or_else(|| {
                    panic!("{lang:?}: {w:?} is missing or out of order in {seen:?}")
                });
                at += i + 1;
            }
        }
    }

    /// R30 gate (a), split the way the user ruled it: only what CONSUMES a
    /// library goes dark at Style 0; the build side stays live. At Style 0 the
    /// pipeline opens no library at all (`(req.style > 0.0).then(library::load)`),
    /// so the two switches that only feed an analysis are decoration there.
    /// Greying the build would make the library nobody has yet the one nobody
    /// can make. The threshold is the PIPELINE'S, so 1% re-arms the read side.
    ///
    /// MUTATION THIS KILLS: widen the read gate over the build row, drop it
    /// from the read switches, widen the comparison to `>= 0.0`, or drop the
    /// sentence that says why.
    #[test]
    fn the_reference_library_builds_at_style_zero_but_is_not_read() {
        let ctx = egui::Context::default();
        crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
        let frame = |app: &mut AutoShadeApp| -> (Option<bool>, Option<bool>) {
            app.ai_library_build_enabled = None; // this frame's evidence only
            app.ai_library_read_enabled = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 900.0))),
                    ..Default::default()
                },
                |ctx| {
                    // egui's own test hook opens every collapsible, so a fold
                    // state cannot make this vacuous.
                    ctx.memory_mut(|m| m.set_everything_is_visible(true));
                    egui::SidePanel::left("controls").default_width(320.0).show(ctx, |ui| {
                        app.ai_panel(ui);
                    });
                },
            );
            (app.ai_library_build_enabled, app.ai_library_read_enabled)
        };
        let mut app = AutoShadeApp::default();
        assert!(app.style_strength > 0.0, "premise: the app ships with Style above 0");
        assert_eq!(frame(&mut app), (Some(true), Some(true)), "above Style 0 a library is buildable and read");
        app.style_strength = 0.0;
        assert_eq!(frame(&mut app), (Some(true), Some(false)), "at Style 0: still buildable, not read");
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(seen.iter().any(|t| t.contains("Style is at 0%")), "a greyed control must say why: {seen:?}");
        assert!(seen.iter().any(|t| t.contains("Build / rebuild")), "the build entry stays at Style 0: {seen:?}");
        app.style_strength = 0.01;
        assert_eq!(frame(&mut app), (Some(true), Some(true)), "any non-zero Style opens a library");
        // Guided by the direction, no library is read whatever Style says —
        // and it is still buildable.
        app.guide = autoshade::pipeline::Guide::Direction;
        assert_eq!(frame(&mut app), (Some(true), Some(false)), "direction-guided: buildable, not read");
    }

    /// A built library whose search switch is off would be read by nothing,
    /// so the panel says so before an analysis is paid for — and the warning
    /// does not outlive its cause.
    #[test]
    fn a_built_library_that_is_not_searched_says_so() {
        let built = Some(autoshade::library::Summary::Built {
            photos: 40,
            phrased: 0, with_settings: 0,
            dir: "D:/photos/finished".into(),
            age: None,
        });
        let warn = "built, but not searched";
        let mut app = AutoShadeApp { style_info: built.clone(), style_embed: false, ..Default::default() };
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(seen.iter().any(|t| t.contains(warn)), "{seen:?}");
        app.style_embed = true;
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(!seen.iter().any(|t| t.contains(warn)), "{seen:?}");
        let mut app = AutoShadeApp { style_info: Some(autoshade::library::Summary::Absent), ..Default::default() };
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(!seen.iter().any(|t| t.contains(warn)), "nothing built, nothing to warn about: {seen:?}");
    }

    /// R23-6 B (user decision 2026-08-17 ⑤): the reverse-fit target used to
    /// be reachable ONLY by generating an image and standing on that variant
    /// — `fit_target`'s `(v.kind == Generated).then(...)`, whose downstream
    /// effect was that "the target is not pixel-aligned" became an axiom of
    /// the method instead of a property of the only target the desktop app
    /// could offer. Any finished version of the same frame is a legitimate
    /// target (the CLI has always accepted one; fit.rs's own doc has always
    /// promised one).
    ///
    /// Red before the change on every assertion below: with no Generated
    /// variant `fit_target()` returned `None` whatever `fit_ref` held, the
    /// panel offered no way to name a file, and its empty state told the user
    /// to go and generate an image.
    #[test]
    fn a_chosen_reference_is_a_reverse_fit_target_without_any_generated_variant() {
        use crate::canvas::FitTarget;
        let reference = std::path::PathBuf::from("D:/exports/P21-lightroom.tif");
        // A stock app: ONE Original variant, nothing generated.
        let mut app = AutoShadeApp::default();
        assert_eq!(app.fit_target(), None, "premise: nothing to fit against yet");
        app.fit_ref = Some(reference.clone());
        assert_eq!(
            app.fit_target(),
            Some(FitTarget::File(reference.clone())),
            "an explicitly chosen reference IS the target"
        );
        // …and it OUTRANKS a generated variant: an explicit choice must not
        // be shadowed by whichever card happens to be active.
        let generated = std::path::PathBuf::from("./out/P21.reimagine.png");
        app.variants.push(Variant {
            id: String::new(),
            name: None,
            kind: VariantKind::Generated,
            recipe: EditRecipe::default(),
            base: None,
            origin: Some(generated.clone()),
            thumb: None,
        });
        app.active = app.variants.len() - 1;
        assert_eq!(app.fit_target(), Some(FitTarget::File(reference)), "the chosen reference wins");
        // Clearing it hands the entry back to the generated variant — both
        // doors stay open, which is the whole shape of this change.
        app.fit_ref = None;
        assert_eq!(app.fit_target(), Some(FitTarget::File(generated)));
    }

    /// The panel half of the same change: the door has to be visible, and the
    /// empty state has to stop naming only the generative path.
    #[test]
    fn the_reverse_fit_area_offers_the_reference_picker() {
        let mut app = AutoShadeApp::default();
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(
            seen.iter().any(|t| t.contains("Choose reference")),
            "the reference entry must exist at all: {seen:?}"
        );
        assert!(
            seen.iter().any(|t| t.contains("Pick a reference below")),
            "the empty state must name BOTH doors, not just the generative one: {seen:?}"
        );
        // The chosen file is shown, so "what am I fitting against" is
        // answerable without opening a dialog again.
        app.fit_ref = Some(std::path::PathBuf::from("D:/exports/P21-lightroom.tif"));
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(
            seen.iter().any(|t| t.contains("P21-lightroom.tif")),
            "the chosen reference must be named on the panel: {seen:?}"
        );
    }

    /// A strip of every kind worth naming, on a photo (`src_path`, a
    /// `source_preview`): ▣ (a develop of its own), ◈ (a master), ✨ and ✎
    /// (one raster), ◭; the ▣ card active with a live develop the slot does
    /// not hold yet. Nothing here touches the disk.
    fn app_with_every_card() -> AutoShadeApp {
        let card = |kind, id: &str, origin: Option<&str>, recipe| Variant {
            kind,
            id: id.into(),
            name: None,
            recipe,
            base: None,
            origin: origin.map(PathBuf::from),
            thumb: None,
        };
        let mut app = AutoShadeApp {
            src_path: Some(PathBuf::from("D:/library/_fit_to.ARW")),
            variants: vec![
                card(VariantKind::Original, ORIGINAL_VARIANT_ID, None, EditRecipe { contrast: 3.0, ..Default::default() }),
                card(VariantKind::Denoised, "dn", Some("out/_fit_to.denoise.png"), EditRecipe::default()),
                card(VariantKind::Generated, "gen", Some("out/_fit_to.reimagine.png"), EditRecipe::default()),
                card(VariantKind::Edited, "ed", Some("out/_fit_to.reimagine.png"), EditRecipe { exposure_ev: 0.4, ..Default::default() }),
                card(VariantKind::Fitted, "fit", None, EditRecipe { saturation: 12.0, ..Default::default() }),
            ],
            active: 0,
            ..Default::default()
        };
        app.recipe = EditRecipe { contrast: 9.0, ..Default::default() };
        app.source_preview = Some(Arc::new(image::DynamicImage::new_rgb8(8, 6)));
        app
    }

    /// 2026-12-20 (the user: 「应该要改成可以选择任意变体作为目标」): the
    /// fold's「To:」menu offers every card in strip order, its Automatic
    /// entry names the active card, and the menu is drawn — and steps aside
    /// for a picked reference file, which is the target then.
    #[test]
    fn the_to_menu_lists_every_card_and_automatic_is_the_active_one() {
        let mut app = app_with_every_card();
        app.active = 3;
        let (auto, cards) = app.fit_target_menu();
        assert_eq!(auto, format!("Automatic · {}", app.numbered_card_label(3)));
        assert_eq!(
            cards.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
            vec![ORIGINAL_VARIANT_ID, "dn", "gen", "ed", "fit"]
        );
        assert_eq!(cards[4].1, app.numbered_card_label(4));
        assert_eq!(app.fit_to_index(), Some(3), "Automatic = the active card");
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(seen.iter().any(|t| t == "To:"), "the To label is drawn: {seen:?}");
        assert!(app.fit_to_rect.is_some(), "…with its menu");
        app.fit_to = Some("fit".into());
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(seen.iter().any(|t| t.contains("Reverse-fit #5")), "showing the pick: {seen:?}");
        app.fit_ref = Some(PathBuf::from("D:/exports/_fit_to-lightroom.tif"));
        app.fit_to_rect = None;
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(!seen.iter().any(|t| t == "To:"), "a picked reference is the target: {seen:?}");
        assert!(app.fit_to_rect.is_none(), "…and the menu steps aside");
    }

    /// Any card is a target — ▣, ◈, ✎, ◭ alike — read as its develop (the
    /// active card's LIVE develop, not its stale slot); only the card the fit
    /// starts FROM is refused, with a line that says so; a picked reference
    /// file still wins; a pick whose card is gone falls back to the active
    /// card.
    #[test]
    fn any_card_but_the_starting_one_is_a_fit_target() {
        use crate::canvas::FitTarget;
        let mut app = app_with_every_card();
        let photo = app.src_path.clone();
        let raw = photo.clone().unwrap();
        // ▣ active, solving from the automatic negative — the ◈ master.
        assert_eq!(app.fit_source_index(), Some(1), "premise: the ◈ card is the automatic source");
        assert_eq!(
            app.fit_target(),
            Some(FitTarget::Card { source: raw.clone(), recipe: Box::new(app.recipe.clone()), photo: photo.clone() }),
            "the active ▣ card, with the canvas's live develop"
        );
        app.fit_to = Some("ed".into());
        assert_eq!(
            app.fit_target(),
            Some(FitTarget::Card {
                source: PathBuf::from("out/_fit_to.reimagine.png"),
                recipe: Box::new(app.variants[3].recipe.clone()),
                photo: photo.clone(),
            })
        );
        app.fit_to = Some("fit".into());
        assert_eq!(
            app.fit_target(),
            Some(FitTarget::Card { source: raw.clone(), recipe: Box::new(app.variants[4].recipe.clone()), photo: photo.clone() })
        );
        app.fit_to = Some("gen".into());
        assert_eq!(app.fit_target(), Some(FitTarget::File(PathBuf::from("out/_fit_to.reimagine.png"))));
        // The ▣ card as the target while not active: its stored develop.
        app.active = 4;
        app.fit_to = Some(ORIGINAL_VARIANT_ID.into());
        assert_eq!(
            app.fit_target(),
            Some(FitTarget::Card { source: raw.clone(), recipe: Box::new(app.variants[0].recipe.clone()), photo: photo.clone() })
        );
        // The target is the source: refused, and the fold says why.
        app.fit_to = Some("dn".into());
        assert!(app.fit_target_is_source());
        assert_eq!(app.fit_target(), None);
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(
            seen.iter().any(|t| t.contains("The target and the starting point are the same card")),
            "{seen:?}"
        );
        // …unless the source moves.
        app.fit_from = Some(ORIGINAL_VARIANT_ID.into());
        assert!(!app.fit_target_is_source());
        assert_eq!(
            app.fit_target(),
            Some(FitTarget::Card {
                source: PathBuf::from("out/_fit_to.denoise.png"),
                recipe: Box::new(app.variants[1].recipe.clone()),
                photo: photo.clone(),
            })
        );
        // A picked reference file wins over any card, even the source card.
        app.fit_from = None;
        let reference = PathBuf::from("D:/exports/_fit_to-lightroom.tif");
        app.fit_ref = Some(reference.clone());
        assert_eq!(app.fit_target(), Some(FitTarget::File(reference)));
        // A pick whose card is gone falls back to the active card.
        app.fit_ref = None;
        app.fit_to = Some("no-such-card".into());
        assert_eq!(app.fit_to_index(), Some(4));
    }

    /// A target card names a card of ONE photo: an open lets it go, with the
    /// picked source card and reference file.
    #[test]
    fn opening_a_photo_forgets_the_picked_target_card() {
        let (mut app, src, _master, _scrub) = saved_strip_fixture("fit-to", "fitted", None);
        app.fit_to = Some("card-b".into());
        app.fit_from = Some(ORIGINAL_VARIANT_ID.into());
        app.fit_ref = Some(PathBuf::from("D:/exports/_fit_to-lightroom.tif"));
        land_cold_open(&mut app, &egui::Context::default(), &src);
        assert_eq!(app.fit_to, None, "{}", app.status);
        assert_eq!(app.fit_from, None);
        assert_eq!(app.fit_ref, None);
    }

    /// Step-6: the generation-side fidelity retry buys a SECOND image per
    /// diverged reimagine, so it is off in BOTH defaults — a fresh install
    /// and an older prefs file must give the same answer — and its switch
    /// renders inside the Reimagine section it governs. Supervisor mutation
    /// ME (the default flipped on) goes red here.
    #[test]
    fn the_reimagine_fidelity_retry_is_off_in_both_defaults() {
        assert!(!AutoShadeApp::default().reimagine_retry, "spending is opt-in");
        assert!(
            !Prefs::default().reimagine_retry,
            "an older prefs file must decode to the same answer"
        );
        let mut app = AutoShadeApp::default();
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(
            seen.iter().any(|t| t.contains("auto-retry")),
            "the switch must exist: {seen:?}"
        );
    }

    /// R23-6 D (user decision 2026-08-17 ⑥): the deep reverse-fit is a PAID
    /// opt-in on top of another paid opt-in, so it must be off in both
    /// defaults — a prefs file written before the stepped control has to
    /// decode to the same answer a fresh install gives — and it must not be
    /// reachable without the review it iterates. Since 2026-11-10 both live
    /// on the strength control's top step, whose line names the cost.
    ///
    /// MUTATION THIS CATCHES: the default step moved to the reviewed one, a
    /// table row with `deep` but not `ai_judge`, or the paid step's line
    /// losing its cost.
    #[test]
    fn the_deep_reverse_fit_is_off_by_default_and_gated_on_the_review() {
        let fresh = AutoShadeApp::default().fit_level.settings();
        assert!(!fresh.deep && !fresh.ai_judge, "spending is opt-in");
        let older = Prefs::default().fit_level().settings();
        assert!(!older.deep && !older.ai_judge, "an older prefs file must decode to the same answer");
        for level in autoshade::fit::FitLevel::ALL {
            let s = level.settings();
            assert!(!s.deep || s.ai_judge, "{level:?}: deep without the review is not a configuration");
        }
        let mut app = AutoShadeApp::default();
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(
            !seen.iter().any(|t| t.contains("up to two AI calls")),
            "the default step names no cost, because it has none: {seen:?}"
        );
        app.fit_level = autoshade::fit::FitLevel::Reviewed;
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(seen.iter().any(|t| t == "5 · Full + AI review"), "the step is named: {seen:?}");
        assert!(
            seen.iter().any(|t| t.contains("up to two AI calls")),
            "the paid step says what it costs under the control: {seen:?}"
        );
    }

    /// R23-2: the reference-PHOTO switch is off by default in BOTH defaults
    /// (the app's and the prefs'), so neither a fresh install nor an upgraded
    /// prefs file silently starts putting a second image on every paid call.
    /// The wire-level proof that the switch is what adds the image lives in
    /// `advisor::openai`'s stub-endpoint test.
    #[test]
    fn the_style_reference_photo_switch_is_off_in_both_defaults() {
        assert!(
            !AutoShadeApp::default().send_style_ref_image,
            "spending is opt-in — a fresh app must not send a second image"
        );
        assert!(
            !Prefs::default().send_style_ref_image,
            "a prefs file written before this key existed must decode to the SAME answer"
        );
        assert_eq!(Prefs::default().style_src_dir, None);
        // …and the request the analyze worker builds carries the flag, so the
        // checkbox cannot become decoration.
        let app = AutoShadeApp { send_style_ref_image: true, ..Default::default() };
        let req = autoshade::pipeline::GradeRequest {
            guide: app.guide,
            style: app.style_strength,
            send_reference_image: app.send_style_ref_image,
            strength: autoshade::recipe::GradeStrength::new(app.grade_strength),
            think: app.deep_think,
            adherence: autoshade::recipe::DirectionAdherence::default(),
            embed: autoshade::library::EmbeddingSwitch::resolve(None, app.style_embed),
        };
        assert!(req.send_reference_image);
        assert!(
            !autoshade::pipeline::GradeRequest::with_style(0.65).send_reference_image,
            "every non-GUI surface sends the references as words only"
        );
    }

    /// W2-2: the panel's 「search the library」 checkbox reaches the DEVELOP.
    ///
    /// `produce_recipe` used to resolve the switch itself, with the preference
    /// hard-coded to `false`, so from the desktop app the search was dead
    /// unless the user happened to set AUTOSHADE_STYLE_EMBED in their
    /// environment. The switch is now a value on the request, read on the UI
    /// thread with the rest of it.
    ///
    /// MUTATION: build the request with `EmbeddingSwitch::OFF`, or make
    /// `produce_recipe` resolve the switch again instead of reading
    /// `req.embed`, and this fails.
    #[test]
    fn gui_embedding_pref_reaches_the_develop_query() {
        // The environment is NOT set here, and is not touched: the preference
        // alone must be enough.
        let on = AutoShadeApp { style_embed: true, ..Default::default() };
        let off = AutoShadeApp { style_embed: false, ..Default::default() };
        let request_from = |app: &AutoShadeApp| autoshade::pipeline::GradeRequest {
            guide: app.guide,
            style: app.style_strength,
            send_reference_image: app.send_style_ref_image,
            strength: autoshade::recipe::GradeStrength::new(app.grade_strength),
            think: app.deep_think,
            adherence: autoshade::recipe::DirectionAdherence::default(),
            embed: autoshade::library::EmbeddingSwitch::resolve_with(None, app.style_embed, |_| None),
        };
        assert!(request_from(&on).embed.on(), "the checkbox must reach the develop's request");
        assert!(!request_from(&off).embed.on(), "…and un-checking it must too");

        // …and the pipeline READS the request instead of resolving its own.
        // A behavioural assertion is out of reach here (the develop path is a
        // paid network chain), so the invariant is that the old door is gone
        // and the new one is the only read.
        // The pipeline and the one reference search both analysis answers share.
        let pipeline = [
            include_str!("../../../pipeline.rs"),
            include_str!("../../../pipeline/references.rs"),
            include_str!("../../../pipeline/develop.rs"),
        ]
        .concat();
        assert!(
            !pipeline.contains("embedding_effective"),
            "the pipeline must not resolve the switch itself"
        );
        assert_eq!(
            pipeline.matches("req.embed.on()").count(),
            1,
            "exactly one read of the request's switch"
        );
        let actions = include_str!("../actions.rs");
        assert_eq!(
            actions.matches("EmbeddingSwitch::resolve(None, self.style_embed)").count(),
            1,
            "the develop request reads the preference"
        );
    }

    /// User feedback 2026-09-11: the deep-thinking working listed INLINE in
    /// the rationale sentence ran the Analysis fold to a wall of text. The
    /// four notes only a thinking analysis produces (R23-4's three sentences
    /// and R23-1b's pixel-tool line) now draw in a framed box of their own
    /// under the sentence, one row each with its subject as the lead, while
    /// the sentence keeps its deterministic tail — nothing the rationale said
    /// is lost, only moved. Both languages, since the leads are ours.
    ///
    /// The split is a DISPLAY decision over the typed notes. A develop whose
    /// string no longer matches its notes (the disk-restored case) shows the
    /// raw English whole, exactly as before — and the box must not print the
    /// working a second time.
    ///
    /// MUTATION THIS KILLS: leaving the working inside the sentence, dropping
    /// a row, or boxing the working on the fallback path too.
    #[test]
    fn the_deep_thinking_working_draws_in_its_own_box_under_the_rationale() {
        use autoshade::rationale::{keys, render_one, Note};
        let notes = vec![
            Note::new(keys::JUDGE_SCORE, vec![("score", "88".into()), ("critique", "balanced".into())]),
            Note::new(keys::THINK_SCENE, vec![("scene", "a harbour at dusk".into())]),
            Note::new(keys::THINK_LOOK, vec![("look", "cool and quiet".into())]),
            Note::new(keys::THINK_CRITIQUE, vec![("critique", "a touch under the target".into())]),
            Note::new(keys::PIXEL_TOOLS, vec![("tools", "denoise (grain in the sky)".into())]),
        ];
        let rationale: String =
            std::iter::once("Prose.".to_string()).chain(notes.iter().map(render_one)).collect();
        let working =
            ["a harbour at dusk", "cool and quiet", "a touch under the target", "denoise (grain in the sky)"];
        for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Zh] {
            let mut app = AutoShadeApp {
                lang,
                rationale: rationale.clone(),
                rationale_notes: notes.clone(),
                ..Default::default()
            };
            app.recipe.rationale = rationale.clone();
            let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
            let sentence = seen
                .iter()
                .find(|t| t.starts_with("“Prose."))
                .unwrap_or_else(|| panic!("{lang:?}: the rationale sentence is missing: {seen:?}"));
            let judge = trf(lang, autoshade::rationale::keys::JUDGE_SCORE, &[("score", "88"), ("critique", "balanced")]);
            assert!(
                sentence.contains(&judge),
                "{lang:?}: the deterministic tail stays in the sentence: {sentence:?}"
            );
            for w in working {
                assert!(!sentence.contains(w), "{lang:?}: the working left the sentence: {sentence:?}");
                assert_eq!(
                    seen.iter().filter(|t| t.contains(w)).count(),
                    1,
                    "{lang:?}: {w:?} is drawn exactly once, in the box: {seen:?}"
                );
            }
            for lead in [
                tr(lang, "Deep thinking · its working"),
                tr(lang, "What it saw:"),
                tr(lang, "The look it aimed for:"),
                tr(lang, "Its own critique against your strength target:"),
                tr(lang, "Pixel tools it suggests (nothing was run):"),
            ] {
                assert!(seen.iter().any(|t| t == lead), "{lang:?}: {lead:?} is missing: {seen:?}");
            }
        }
        // Fallback: no typed notes → the raw English, whole, and no box.
        let mut app = AutoShadeApp { rationale: rationale.clone(), ..Default::default() };
        app.recipe.rationale = rationale.clone();
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        let title = tr(app.lang, "Deep thinking · its working");
        assert!(
            seen.iter().any(|t| t.starts_with("“Prose.") && working.iter().all(|w| t.contains(w))),
            "without notes the working stays inside the raw sentence: {seen:?}"
        );
        assert!(
            !seen.iter().any(|t| t == title),
            "and no box is drawn for a sentence that still carries it: {seen:?}"
        );
    }

    /// R23-4 (feedback #13, "let it think"): the desktop shell of thinking
    /// mode. It is the most expensive switch on the panel, so the properties
    /// that matter are: off in BOTH defaults, drawn beside the dials it reads
    /// (the round budget comes off the Strength band right above it), NOT part
    /// of the section ● (it is a persisted preference of a paid verb, exactly
    /// like the reference-photo switch), and actually present in the request the
    /// analyze worker builds.
    #[test]
    fn the_deep_thinking_switch_is_off_by_default_and_rides_the_request() {
        assert!(
            !AutoShadeApp::default().deep_think,
            "a fresh app must not start paying for a deeper analyze"
        );
        assert!(
            !Prefs::default().deep_think,
            "a prefs file written before this key existed must decode to the SAME answer"
        );
        let mut app = AutoShadeApp::default();
        let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
        assert!(
            seen.iter().any(|t| t == "Deep thinking"),
            "the switch was not drawn in a 320 px panel: {seen:?}"
        );
        // Same rule as `fit_level` / `send_style_ref_image`: a remembered
        // preference is not "this photo's AI inputs carry state".
        app.deep_think = true;
        assert!(!app.ai_section_active(), "a preference must not light the section ●");

        let app = AutoShadeApp { deep_think: true, ..Default::default() };
        let req = autoshade::pipeline::GradeRequest {
            guide: app.guide,
            style: app.style_strength,
            send_reference_image: app.send_style_ref_image,
            strength: autoshade::recipe::GradeStrength::new(app.grade_strength),
            think: app.deep_think,
            adherence: autoshade::recipe::DirectionAdherence::default(),
            embed: autoshade::library::EmbeddingSwitch::resolve(None, app.style_embed),
        };
        assert!(req.think, "the checkbox must reach the worker's request");
        assert!(
            !autoshade::pipeline::GradeRequest::with_style(0.65).think,
            "every unattended surface stays out of thinking mode"
        );
    }

    /// R23-2: the build landing — typed outcome in, sentence + state out
    /// (L12#4). A minutes-long build must re-arm its button in both arms, and
    /// only the SAVED arm may remember the folder, turn the search on or
    /// refresh the status.
    #[test]
    fn a_library_build_lands_as_a_typed_outcome_in_every_arm() {
        let ctx = egui::Context::default();
        let dir = std::path::PathBuf::from("D:/photos/finished");
        let stage = autoshade::library::BuildStage::Images;

        // Saved: success toast, folder remembered, search switched on, and a
        // fresh status read armed.
        let mut app = AutoShadeApp {
            style_build_inflight: true,
            style_build_progress: Some((stage, 7, 9)),
            ..Default::default()
        };
        assert!(!app.style_embed, "premise: the search ships off");
        app.tx
            .send(Msg::StyleBuilt(Box::new(StyleBuildOutcome::Saved { total: 412, dir: dir.clone(), phrased: 0 })))
            .unwrap();
        app.poll_workers(&ctx);
        assert!(!app.style_build_inflight, "the button re-arms");
        assert_eq!(app.style_build_progress, None, "the counter belongs to ONE build");
        assert!(app.status.contains("412") && !app.status.contains("look phrases"), "{}", app.status);
        assert_eq!(app.style_src_dir.as_deref(), Some(dir.as_path()), "the folder is remembered");
        assert!(app.style_embed, "a built library is a searched library");
        // The landing ARMS a fresh status read on a real worker thread, which
        // may already have answered inside this drain: in flight OR answered.
        assert!(app.style_info_loading || app.style_info.is_some(), "a build invalidates the cached status");
        assert!(app.toasts.iter().any(|t| matches!(t.kind, ToastKind::Success)));

        // The phrase coverage is told when there is some, in both languages.
        for (lang, needle) in [(Lang::En, "with look phrases"), (Lang::Zh, "外观短语")] {
            let mut app = AutoShadeApp { style_build_inflight: true, lang, ..Default::default() };
            app.tx
                .send(Msg::StyleBuilt(Box::new(StyleBuildOutcome::Saved { total: 412, dir: dir.clone(), phrased: 400 })))
                .unwrap();
            app.poll_workers(&ctx);
            assert!(app.status.contains("400") && app.status.contains(needle), "{lang:?}: {}", app.status);
        }

        // Failed: the cause, an error toast, button re-armed, nothing else.
        let mut app = AutoShadeApp { style_build_inflight: true, ..Default::default() };
        app.tx
            .send(Msg::StyleBuilt(Box::new(StyleBuildOutcome::Failed { err: "read the folder: access denied".into() })))
            .unwrap();
        app.poll_workers(&ctx);
        assert!(!app.style_build_inflight);
        assert!(app.status.contains("access denied"), "{}", app.status);
        assert!(app.toasts.iter().any(|t| matches!(t.kind, ToastKind::Error)));
        assert!(!app.style_embed && app.style_src_dir.is_none() && !app.style_info_loading, "a failed build changes nothing");

        // Progress ticks land as counts, not as a worker-built sentence.
        let mut app = AutoShadeApp { style_build_inflight: true, ..Default::default() };
        app.tx.send(Msg::StyleBuildProgress { stage, done: 40, total: 300 }).unwrap();
        app.poll_workers(&ctx);
        assert_eq!(app.style_build_progress, Some((stage, 40, 300)));
        assert!(app.status.contains("40") && app.status.contains("300"), "{}", app.status);
    }

    /// R23 review LOW-4: `rounds == 0` had THREE producers and ONE sentence.
    ///
    /// "The review found nothing this app can act on" is the answer to
    /// `FitAction::None` only. A zoned re-solve that errored, and a saturation
    /// step that clamped back to the value in hand, are the app failing to carry
    /// out a move it DID select — and the user has paid for the review either
    /// way, so the two must not read the same. Rendered in BOTH languages,
    /// because the fix is worthless if only the English half distinguishes.
    #[test]
    fn a_deep_fit_that_could_not_run_its_action_does_not_claim_the_review_was_empty() {
        for lang in [Lang::En, Lang::Zh] {
            let render = |outcome| {
                AutoShadeApp::render_fit_note(
                    lang,
                    &FitNote::DeepFit { action: "zoned sky/land pass", outcome },
                )
            };
            let empty = render(DeepFitOutcome::NothingActionable);
            let failed = render(DeepFitOutcome::ActionDidNotRun);
            let kept = render(DeepFitOutcome::Adopted);
            let dropped = render(DeepFitOutcome::Discarded);
            assert_ne!(
                empty, failed,
                "{lang:?}: a selected action that could not run must not read as \
                 'the review had nothing to say'"
            );
            // The three outcomes that FOLLOW a selected action all name it; the
            // empty one has no action to name.
            for (what, s) in [("failed", &failed), ("kept", &kept), ("dropped", &dropped)] {
                assert!(
                    s.contains("zoned sky/land pass"),
                    "{lang:?}: the {what} sentence must name the action it is about: {s}"
                );
            }
            // All four are distinct — no pair collapses into the same sentence.
            let all = [&empty, &failed, &kept, &dropped];
            for i in 0..all.len() {
                for j in (i + 1)..all.len() {
                    assert_ne!(all[i], all[j], "{lang:?}: two deep outcomes render identically");
                }
            }
            // …and the zh half is really translated, not an English fallback.
            if matches!(lang, Lang::Zh) {
                assert!(failed.contains("重试"), "the zh rendering fell back to English: {failed}");
            }
        }
    }

    /// R23 review LOW-6: the reverse-fit's paid-vision ceiling is TWO calls.
    ///
    /// The deep path's leftover used to be an `Option<Judgement>`, in which a
    /// review that ran and FAILED was indistinguishable from one that never ran
    /// — so after two failed attempts the informational block bought a third
    /// and disclosed the same failure twice. The decision is pure, so the
    /// ceiling is pinned here rather than inferred from the closure's shape.
    #[test]
    fn a_failed_deep_review_does_not_buy_a_third_vision_call() {
        type Verdict = Option<Result<u8, String>>;
        // The deep path never ran (「deep」 unticked): the informational review
        // is the run's FIRST call, and it must still happen.
        let none: Verdict = None;
        assert_eq!(FitReviewPlan::of(&none), FitReviewPlan::Call);
        // It ran and produced the verdict that describes what ships: reuse it —
        // a second call would bill the user for the same answer.
        let ok: Verdict = Some(Ok(88));
        assert_eq!(FitReviewPlan::of(&ok), FitReviewPlan::Reuse);
        // It ran and FAILED. This is the arm the defect lived in: the failure
        // was already reported once, and a retry here is the third attempt.
        let failed: Verdict = Some(Err("timed out reading response".into()));
        assert_eq!(FitReviewPlan::of(&failed), FitReviewPlan::Skip);
    }

    /// R27 L-25. `explorer.exe` re-parses its own command line and splits it on
    /// COMMAS — that is why its documented switches are spelled
    /// `/select,<path>`. Rust's `Command::arg` quotes for spaces and quotes
    /// only, so a develop directory carrying a photo stem like `a,b` arrived as
    /// two arguments and opened the wrong window. The path now goes onto the
    /// line in double quotes, verbatim, through `CommandExt::raw_arg`.
    ///
    /// The refusal is the safety half: a raw command line is only safe because
    /// nothing inside the quotes can terminate them, so the builder declines
    /// rather than assume it.
    ///
    /// MUTATION THIS CATCHES: return the bare path instead of the quoted one
    /// and the comma row loses its quotes — the pre-R27 behaviour exactly;
    /// drop the `contains('"')` guard and the last row hands back a fragment
    /// with an unbalanced quote inside it.
    #[test]
    fn the_explorer_argument_survives_a_comma() {
        use std::path::PathBuf;
        let q = |s: &str| crate::util::explorer_quoted_arg(&PathBuf::from(s));
        assert_eq!(
            q(r"C:\Users\me\autoshade\a,b.arw"),
            Some(r#""C:\Users\me\autoshade\a,b.arw""#.to_string()),
            "the comma has to sit INSIDE the quotes"
        );
        // Ordinary paths take the same route — one rule, not a comma special
        // case, or the untested branch would be the common one.
        assert_eq!(q(r"C:\photos\2026"), Some(r#""C:\photos\2026""#.to_string()));
        // Spaces were already fine and stay fine.
        assert_eq!(q(r"C:\my photos"), Some(r#""C:\my photos""#.to_string()));
        // A quote cannot occur in a Windows path; if one ever does, no raw
        // line is built at all and the caller falls back to `Command::arg`.
        assert_eq!(q("C:\\odd\"q"), None);
    }

    /// User report 2026-10-13: 「思考过程输出有时候太长了会占满屏幕」. The verdict,
    /// the rationale and the working share ONE box bounded to
    /// `ANALYSIS_BOX_MAX_H`; past it a 「View full text…」 verb appears, and the
    /// window it opens draws the whole text. A short analysis gets no verb.
    ///
    /// MUTATION THIS CATCHES: the box's `max_height` dropped (the box grows
    /// with the text), or the window drawing a truncated copy.
    #[test]
    fn a_long_analysis_scrolls_in_its_box_and_opens_whole_in_a_window() {
        let long = format!("{}END-OF-RATIONALE", "The sky is lifted and the shadows are opened a little. ".repeat(60));
        for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Zh] {
            let verb = tr(lang, "View full text…");
            let mut app = AutoShadeApp { lang, rationale: long.clone(), ..Default::default() };
            let seen = tall_frame(&mut app, |a, ui| a.ai_panel(ui));
            let rect = app.analysis_box_rect.expect("the analysis box was drawn");
            assert!(
                rect.height() <= crate::panels::ai::ANALYSIS_BOX_MAX_H + 0.5,
                "{lang:?}: the analysis box grew to {:.0} px with its text",
                rect.height()
            );
            assert!(seen.iter().any(|t| t == verb), "{lang:?}: an overflowing analysis offers {verb:?}: {seen:?}");

            app.show_analysis_full = true;
            let ctx = egui::Context::default();
            crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
            // A window spends its first frame measuring itself (egui's sizing
            // pass draws nothing), so the text is read off the third.
            let mut window = Vec::new();
            for i in 0..3 {
                let out = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 20_000.0))),
                        time: Some(f64::from(i) / 60.0),
                        ..Default::default()
                    },
                    |ctx| app.analysis_full_window(ctx),
                );
                window = drawn_texts(&out.shapes);
            }
            assert!(
                window.iter().any(|t| t.contains("END-OF-RATIONALE")),
                "{lang:?}: the window must draw the whole rationale"
            );
            assert!(app.show_analysis_full, "{lang:?}: the window stays open while there is text");

            let mut short = AutoShadeApp { lang, rationale: "Balanced.".into(), ..Default::default() };
            let seen = tall_frame(&mut short, |a, ui| a.ai_panel(ui));
            assert!(!seen.iter().any(|t| t == verb), "{lang:?}: a short analysis offers no {verb:?}");
        }
    }

    /// A card target is really rendered: its develop lands in the pixels the
    /// fit reads (+1 EV reads brighter than the same file read as it is), at
    /// the file's own size when that is under the fit's edge, and the temp
    /// render is gone afterwards.
    #[test]
    fn a_card_target_renders_its_develop_into_the_pixels() {
        use crate::canvas::FitTarget;
        let dir = std::env::temp_dir().join(format!("as_fit_card_target_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("frame.png");
        image::RgbImage::from_fn(300, 200, |x, _| image::Rgb([60 + (x / 10) as u8, 70, 80])).save(&src).unwrap();
        let mean = |img: &image::DynamicImage| {
            let rgb = img.to_rgb8();
            rgb.pixels().map(|p| p.0.iter().map(|&c| c as f64).sum::<f64>()).sum::<f64>() / (3.0 * rgb.pixels().len() as f64)
        };
        let before: Vec<_> = std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("fit_target")).map(|e| e.path()).collect();
        let plain = FitTarget::File(src.clone()).pixels(crate::persist::resolve_ai_masks_locally).unwrap();
        let recipe = EditRecipe { exposure_ev: 1.0, ..Default::default() };
        let card = FitTarget::Card { source: src.clone(), recipe: Box::new(recipe), photo: None }
            .pixels(crate::persist::resolve_ai_masks_locally)
            .unwrap();
        assert_eq!((card.width(), card.height()), (300, 200), "never upscaled to the fit's edge");
        assert!(mean(&card) > mean(&plain) + 10.0, "the card's +1 EV is in the target: {} vs {}", mean(&card), mean(&plain));
        let after: Vec<_> = std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("fit_target")).map(|e| e.path()).filter(|p| !before.contains(p)).collect();
        assert!(after.is_empty(), "the temp render is removed: {after:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

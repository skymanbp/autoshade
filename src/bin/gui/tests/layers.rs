// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the two
// layers of a card's develop (layers.rs, v1.19.4) — the row, the switch, the
// conversion, the unsaved mark across spellings, Reset, the lens ticks of an
// AI-pixel card and the clamp's fifth line.

    use autoshade::recipe::LayerFocus;
    use crate::layers::LayerRow;

    /// This test program's allocator: the system's, counting on each thread
    /// the allocations of at least [`BIG_ALLOC`] bytes — how the tests see a
    /// recipe being COPIED ([`recipe_copies`]) rather than argue that it is not.
    struct CountingAlloc;

    const BIG_ALLOC: usize = 200_000;

    thread_local! {
        static BIG_ALLOCS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    fn note_alloc(size: usize) {
        if size >= BIG_ALLOC {
            // A thread that is ending has no counter left, and nobody reads it.
            let _ = BIG_ALLOCS.try_with(|n| n.set(n.get() + 1));
        }
    }

    // SAFETY: every call is handed to the system allocator unchanged; the
    // counter neither allocates nor touches the memory.
    unsafe impl std::alloc::GlobalAlloc for CountingAlloc {
        unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
            note_alloc(layout.size());
            unsafe { std::alloc::System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
            note_alloc(layout.size());
            unsafe { std::alloc::System.alloc_zeroed(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new_size: usize) -> *mut u8 {
            note_alloc(new_size);
            unsafe { std::alloc::System.realloc(ptr, layout, new_size) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
            unsafe { std::alloc::System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static COUNTING_ALLOC: CountingAlloc = CountingAlloc;

    fn named_radial(name: &str, exposure_ev: f32) -> autoshade::recipe::LocalAdjustment {
        autoshade::recipe::LocalAdjustment {
            mask: part_radial(0.1, 0.1, 0.7, 0.8, 0.5, 0.0),
            components: vec![autoshade::recipe::MaskComponent {
                geometry: part_radial(0.4, 0.4, 0.9, 0.8, 0.9, 0.0),
                mode: autoshade::recipe::MaskCombine::Add,
                inverted: false,
            }],
            name: name.into(),
            exposure_ev,
            ..Default::default()
        }
    }

    /// What a reverse fit leaves on a card: sliders, a mask that recolours, a
    /// colour field, and card facts beside them.
    fn ai_look() -> EditRecipe {
        EditRecipe {
            exposure_ev: 0.3,
            contrast: 20.0,
            saturation: 15.0,
            grain: 10.0,
            crop: Some(autoshade::recipe::Crop { left: 0.1, top: 0.0, right: 0.9, bottom: 1.0 }),
            masks: vec![
                autoshade::recipe::LocalAdjustment { color_gains: Some([1.2, 0.95, 0.7]), ..named_radial("Sky", 0.4) },
                named_radial("Land", -0.2),
            ],
            colour_field: Some(autoshade::recipe::ColourField {
                x: 1,
                y: 1,
                b: 1,
                owners: Vec::new(),
                grid: vec![[0.2, 0.1, 0.0, -0.1, 0.0]],
                amount: 1.0,
                enabled: true,
            }),
            rationale: "a fitted look".into(),
            ..Default::default()
        }
    }

    /// [`ai_look`] with a manual layer of its own over it, manual in focus.
    fn two_layers() -> EditRecipe {
        let point = |input, output| CurvePoint { input, output };
        let mut r = ai_look();
        r.push_down();
        r.saturation = -40.0;
        r.tone_curve = vec![point(0, 0), point(128, 150), point(255, 255)];
        r.masks = vec![named_radial("Mine 1", 0.5), named_radial("Mine 2", 0.25)];
        r
    }

    /// The same develop with the base layer in focus.
    fn two_layers_base_focus() -> EditRecipe {
        let mut r = two_layers();
        r.rotate_layers();
        r
    }

    /// A photo whose strip is a ▣ card and, active, a card of `kind` with
    /// `recipe` — everything saved, the undo history fresh.
    fn layer_app(lang: Lang, kind: VariantKind, recipe: EditRecipe) -> AutoShadeApp {
        let card = |kind, id: &str, recipe: &EditRecipe| Variant {
            kind,
            id: id.into(),
            name: None,
            recipe: recipe.clone(),
            base: None,
            origin: None,
            thumb: None,
        };
        let base = Arc::new(image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(48, 32, |x, y| {
            image::Rgb([(x * 5) as u8, (y * 7) as u8, 120])
        })));
        let mut app = AutoShadeApp {
            lang,
            src_path: Some(PathBuf::from("D:/library/_layers.png")),
            source_preview: Some(base.clone()),
            base_preview: Some(base),
            variants: vec![card(VariantKind::Original, ORIGINAL_VARIANT_ID, &EditRecipe::default()), card(kind, "card-ai", &recipe)],
            active: 1,
            saved_recipe: recipe.clone(),
            recipe,
            ..Default::default()
        };
        app.saved_strip = app.current_strip_record();
        app.reset_history();
        app
    }

    /// One frame of the develop column alone (`develop_panel`) in a 320-point
    /// column, with `events`: what it drew.
    fn develop_events(
        ctx: &egui::Context,
        app: &mut AutoShadeApp,
        frame: &mut usize,
        events: Vec<egui::Event>,
    ) -> Vec<(String, String, egui::Rect)> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 16_000.0))),
            time: Some(*frame as f64 / 2.0),
            events,
            ..Default::default()
        };
        *frame += 1;
        let mut panel = egui::Rect::NOTHING;
        let out = ctx.run(input, |ctx| {
            panel = egui::SidePanel::left("layers").exact_width(320.0).show(ctx, |ui| app.develop_panel(ui)).response.rect;
        });
        probe_items(&out.shapes, panel, None)
    }

    /// Click the text `label` of the develop column: press, then release.
    fn click_develop(ctx: &egui::Context, app: &mut AutoShadeApp, frame: &mut usize, label: &str) {
        let items = develop_events(ctx, app, frame, Vec::new());
        let at = items.iter().find(|(_, t, _)| t == label).unwrap_or_else(|| panic!("{label:?} is not drawn")).2.center();
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [vec![egui::Event::PointerMoved(at), button(true)], vec![button(false)]] {
            develop_events(ctx, app, frame, events);
        }
    }

    /// Every question that decides whether the card counts as unsaved, and
    /// answers that it does.
    fn says_unsaved(app: &AutoShadeApp) -> Vec<&'static str> {
        [
            ("the status bar's mark", app.unsaved_marker_dirty()),
            ("the close guard", app.quit_guard_open_dirty()),
            ("the navigation stash", app.nav_stash_gate_dirty()),
            ("Save all", app.pending_save_gate_dirty()),
        ]
        .into_iter()
        .filter_map(|(what, dirty)| dirty.then_some(what))
        .collect()
    }

    const NOTHING: Vec<&str> = Vec::new();

    fn toast_texts(app: &AutoShadeApp) -> Vec<String> {
        app.toasts.iter().map(|t| t.text.clone()).collect()
    }

    /// The row stands on the cards it is about and on no other, in both
    /// languages: the switch and its one line on a two-layer card, whichever
    /// layer is in focus; the one verb on a card whose single develop an AI
    /// made (a reverse-fit card, or any card with a colour field or a fill
    /// layer); nothing on an ordinary photo, edited or not, on a reverse-fit
    /// card reset to nothing, on the pristine ✨ card or on a ✎ card whose
    /// sliders are the photographer's own.
    ///
    /// MUTATION THIS CATCHES: drop the no-op question from the reverse-fit arm
    /// of `layer_row` (the reset card offers the verb); drop the colour field
    /// or the fill layer from it; draw the row on every one-layer card.
    #[test]
    fn the_layer_row_stands_on_the_cards_it_is_about_and_on_no_other() {
        let sliders = EditRecipe { exposure_ev: 0.4, ..Default::default() };
        let field = EditRecipe { colour_field: ai_look().colour_field, ..Default::default() };
        let layer = autoshade::render::PixelLayer { path: "fill.png".into(), ..Default::default() };
        let filled = EditRecipe { pixel_layers: vec![layer], ..Default::default() };
        let (nothing, over_all) = (|_: Lang| vec![], |lang| {
            vec![tr(lang, "Manual layer"), tr(lang, "Base layer")]
        });
        let verb = |lang| vec![tr(lang, "Edit on top of this look")];
        type Drawn = fn(Lang) -> Vec<&'static str>;
        let cases: Vec<(&str, VariantKind, EditRecipe, Drawn)> = vec![
            ("two layers, the manual one in focus", VariantKind::Fitted, two_layers(), over_all),
            ("two layers, the base in focus", VariantKind::Fitted, two_layers_base_focus(), over_all),
            ("two layers on the negative's own card", VariantKind::Original, two_layers(), over_all),
            ("a reverse fit saved with one layer", VariantKind::Fitted, sliders.clone(), verb),
            ("a colour field on the negative", VariantKind::Original, field, verb),
            ("a fill layer on the negative", VariantKind::Original, filled.clone(), verb),
            ("a fill layer on an edited AI image", VariantKind::Edited, filled, verb),
            ("an ordinary photo", VariantKind::Original, EditRecipe::default(), nothing),
            ("an ordinary edited photo", VariantKind::Original, sliders.clone(), nothing),
            ("a reverse fit reset to nothing", VariantKind::Fitted, EditRecipe::default(), nothing),
            ("the pristine AI image", VariantKind::Generated, EditRecipe::default(), nothing),
            ("an AI image under the user's own sliders", VariantKind::Edited, sliders.clone(), nothing),
            ("a denoised negative", VariantKind::Denoised, sliders, nothing),
        ];
        for lang in [Lang::En, Lang::Zh] {
            for (what, kind, recipe, drawn) in &cases {
                let mut app = layer_app(lang, *kind, recipe.clone());
                let (ctx, mut frame) = (egui::Context::default(), 0);
                crate::theme::install_fonts(&ctx);
                let items = develop_events(&ctx, &mut app, &mut frame, Vec::new());
                let has = |text: &str| items.iter().any(|(_, t, _)| t == text);
                assert!(has(tr(lang, "Develop")), "premise: the column was drawn: {items:?}");
                let drawn = drawn(lang);
                for text in [over_all(lang), verb(lang)].concat() {
                    assert_eq!(has(text), drawn.contains(&text), "{lang:?}, {what}: {text:?}: {items:?}");
                }
                assert_eq!(app.recipe, *recipe, "{what}: drawing it changes nothing");
            }
        }
    }

    /// The two-layer rows, and the lens ticks a RAW's own card draws, fit the
    /// column at its narrowest, in both languages; so does the one-verb row,
    /// which the shared fixture's open card (an AI image with a colour field)
    /// draws.
    ///
    /// MUTATION THIS CATCHES: lay the switch wider than the column
    /// (`segmented_row`), or leave the one-layer row out of `layer_row`.
    #[test]
    fn the_layer_rows_and_the_lens_ticks_fit_the_column() {
        for lang in [Lang::En, Lang::Zh] {
            let mut one = app_with_every_button(lang);
            let verb = tr(lang, "Edit on top of this look");
            let (shapes, _) = opened_column(&mut one, crate::theme::CONTROLS_W_MIN);
            assert!(drawn_texts(&shapes).iter().any(|t| t == verb), "{lang:?}: premise: {verb:?} was drawn");
            let past = past_the_column(&mut one, crate::theme::CONTROLS_W_MIN);
            assert!(past.is_empty(), "{lang:?}, one layer: {past:?}");
            for base_focus in [false, true] {
                let mut app = app_with_every_button(lang);
                app.active = 0;
                app.recipe.push_down();
                if base_focus {
                    app.recipe.rotate_layers();
                }
                let past = past_the_column(&mut app, crate::theme::CONTROLS_W_MIN);
                assert!(past.is_empty(), "{lang:?}, base in focus {base_focus}: {past:?}");
                let (shapes, _) = opened_column(&mut app, crate::theme::CONTROLS_W_MIN);
                let texts = drawn_texts(&shapes);
                for text in [tr(lang, "Base layer"), tr(lang, "Chromatic aberration")] {
                    assert!(texts.iter().any(|t| t == text), "premise: {text:?} was drawn");
                }
            }
        }
    }

    /// The switch, clicked on screen: it puts the other layer under the
    /// panels, as ONE undo step that undo and redo walk both ways; nothing
    /// counts as unsaved and no develop is asked for, because it is the same
    /// develop; and whatever named a mask, a part, a curve point or a tool by
    /// its place in the layer that left is gone — after the click, and after
    /// the undo and the redo that cross it. A click on the layer already in
    /// focus does nothing.
    ///
    /// MUTATION THIS CATCHES: leave `reset_layer_ui` out of `move_layers` or of
    /// `apply_step`; drop either `commit_now` from `move_layers` (no step, or
    /// one step with the edit before it); compare spellings in `dirty_vs`.
    #[test]
    fn the_switch_is_one_undo_step_and_no_unsaved_work() {
        let mut app = layer_app(Lang::En, VariantKind::Fitted, two_layers());
        let (ctx, mut frame) = (egui::Context::default(), 0);
        crate::theme::install_fonts(&ctx);
        // Everything that holds a place in the layer's own lists.
        let hold = |app: &mut AutoShadeApp| {
            app.sel_mask = Some(1);
            app.sel_component = Some(0);
            app.curve_drag = Some((CurveTarget::Mask(1), 0));
            app.range_picking = Some(1);
            app.placing_mask = Some((MaskKind::Radial, PlaceTarget::Redraw(1, None)));
            app.overlay_ref = Some((EditRecipe::default(), image::DynamicImage::new_rgb8(1, 1)));
            app.overlay_stale = false;
        };
        let held = |app: &AutoShadeApp| -> Vec<&str> {
            [
                ("the selected mask", app.sel_mask.is_some()),
                ("the selected part", app.sel_component.is_some()),
                ("the mask name being typed", app.mask_name_buf.is_some()),
                ("the curve point being dragged", app.curve_drag.is_some()),
                ("the colour sampler", app.range_picking.is_some()),
                ("the armed redraw", app.placing_mask.is_some()),
                ("the overlay's reference", app.overlay_ref.is_some()),
                ("the overlay not asked again", !app.overlay_stale),
            ]
            .into_iter()
            .filter_map(|(what, on)| on.then_some(what))
            .collect()
        };
        assert_eq!(says_unsaved(&app), NOTHING, "premise: the card is saved");
        click_develop(&ctx, &mut app, &mut frame, tr(Lang::En, "Manual layer"));
        assert_eq!((app.recipe.clone(), app.undo_stack.len()), (two_layers(), 0), "the layer in focus is already in focus");

        hold(&mut app);
        app.dirty = false;
        click_develop(&ctx, &mut app, &mut frame, tr(Lang::En, "Base layer"));
        assert_eq!(app.recipe, two_layers_base_focus(), "the base layer is under the panels");
        assert_eq!(held(&app), NOTHING, "nothing points into the layer that left");
        assert_eq!(app.undo_stack.len(), 1, "one step");
        assert_eq!(says_unsaved(&app), NOTHING, "which layer is in focus is not an edit");
        assert_eq!(app.open_dirty_variants(), 0);
        assert!(!app.dirty, "the same picture: no develop is asked for");
        app.commit_now();
        assert_eq!(app.undo_stack.len(), 1, "and the next frame adds none");

        for (redo, back) in [(false, two_layers()), (true, two_layers_base_focus())] {
            hold(&mut app);
            if redo {
                app.redo(&ctx);
            } else {
                app.undo(&ctx);
            }
            assert_eq!(app.recipe, back, "redo {redo}: the step across the switch");
            assert_eq!(held(&app), NOTHING, "redo {redo}: nothing points into the layer that left");
        }
        assert_eq!((app.undo_stack.len(), app.redo_stack.len()), (1, 0));

        // A name still in its box, and an edit not settled yet, belong to the
        // layer they were made on and are a step of their own.
        app.undo(&ctx);
        app.recipe.contrast = 9.0;
        app.mask_name_buf = Some((1, "Mine 2".into(), "Hills".into()));
        assert!(app.switch_layer());
        assert_eq!(held(&app), NOTHING);
        let manual = app.recipe.manual_layer.as_deref().expect("Base focus");
        assert_eq!((manual.contrast, manual.masks[1].name.as_str()), (9.0, "Hills"));
        assert_eq!(app.undo_stack.len(), 2, "the edit, then the switch");
        app.undo(&ctx);
        let r = &app.recipe;
        assert_eq!((r.layer_focus(), r.contrast, r.masks[1].name.as_str()), (LayerFocus::Manual, 9.0, "Hills"));
        assert_eq!(says_unsaved(&app).len(), 4, "the edit itself is unsaved work");
    }

    /// A one-layer card has nothing to switch, and a two-layer one nothing to
    /// put underneath again.
    ///
    /// MUTATION THIS CATCHES: drop the focus question from either verb (an
    /// empty undo step, a selection lost for nothing).
    #[test]
    fn a_layer_move_that_does_not_apply_does_nothing() {
        let mut single = layer_app(Lang::En, VariantKind::Fitted, ai_look());
        single.sel_mask = Some(1);
        assert!(!single.switch_layer());
        assert_eq!((single.recipe.clone(), single.undo_stack.len(), single.sel_mask), (ai_look(), 0, Some(1)));
        let mut two = layer_app(Lang::En, VariantKind::Fitted, two_layers());
        two.sel_mask = Some(1);
        assert!(!two.edit_on_top());
        assert_eq!((two.recipe.clone(), two.undo_stack.len(), two.sel_mask), (two_layers(), 0, Some(1)));
    }

    /// Holds [`slow_alpha_runner`] in its job until the test lets it land.
    static LAYER_JOB_MAY_LAND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    fn slow_alpha_runner(
        _photo: &std::path::Path,
        _pixels: &std::path::Path,
        r: &mut EditRecipe,
    ) -> autoshade::pipeline::DevelopMasks {
        while !LAYER_JOB_MAY_LAND.load(std::sync::atomic::Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(5));
        }
        for m in &mut r.masks {
            if let MaskGeometry::AiMask { raster, .. } = &mut m.mask {
                *raster = Some("cut.png".into());
            }
        }
        autoshade::pipeline::DevelopMasks {
            ai: autoshade::segment::AiMaskResolution { resolved: 1, ..Default::default() },
            faces: Default::default(),
        }
    }

    /// Neither move between the layers happens while a job runs: a real mask
    /// job in flight lands in the top level's mask list, and that must still
    /// be the layer it was started on. The refusal changes nothing and says
    /// why on the status line; when the job has landed, the switch works.
    ///
    /// MUTATION THIS CATCHES: drop the `busy` gate from `move_layers`.
    #[test]
    fn the_layers_stay_put_while_a_mask_job_is_in_flight() {
        for lang in [Lang::En, Lang::Zh] {
            LAYER_JOB_MAY_LAND.store(false, std::sync::atomic::Ordering::Release);
            let mut recipe = two_layers();
            recipe.masks[0] = lightroom_sky();
            let mut app = layer_app(lang, VariantKind::Fitted, recipe.clone());
            app.ai_mask_stub = Some(slow_alpha_runner);
            let (ctx, mut frame) = (egui::Context::default(), 0);
            crate::theme::install_fonts(&ctx);
            app.start_ai_mask_resolve(lang);
            assert!(app.busy, "premise: the job is in flight");
            app.sel_mask = Some(1);
            let refusal = tr(lang, "Wait for the running job to finish before switching between the manual layer and the base layer.");
            click_develop(&ctx, &mut app, &mut frame, tr(lang, "Base layer"));
            assert_eq!(app.status, refusal);
            assert!(app.toasts.iter().any(|t| t.text == refusal && t.kind == ToastKind::Error));
            assert_eq!((app.recipe.clone(), app.sel_mask, app.undo_stack.len()), (recipe, Some(1), 0), "nothing moved");

            LAYER_JOB_MAY_LAND.store(true, std::sync::atomic::Ordering::Release);
            let start = Instant::now();
            while app.busy {
                assert!(start.elapsed() < Duration::from_secs(60), "the job never landed");
                std::thread::sleep(Duration::from_millis(5));
                app.poll_workers(&ctx);
            }
            assert!(
                matches!(&app.recipe.masks[0].mask, MaskGeometry::AiMask { raster: Some(r), .. } if r == "cut.png"),
                "it landed in the layer it was started on: {:?}",
                app.recipe.masks[0].mask
            );
            assert!(app.switch_layer(), "{lang:?}: and now the layers move: {}", app.status);
        }
        // The conversion waits the same way.
        let mut app = layer_app(Lang::En, VariantKind::Fitted, ai_look());
        app.busy = true;
        assert!(!app.edit_on_top());
        assert_eq!((app.recipe.clone(), app.undo_stack.len()), (ai_look(), 0));
        assert_eq!(app.status, tr(Lang::En, "Wait for the running job to finish first."), "there is no second layer to name yet");
    }

    /// A brush session on a mask of the layer that leaves ends with it, and its
    /// unbaked strokes are said to be gone.
    ///
    /// MUTATION THIS CATCHES: leave the session armed in `reset_layer_ui` (its
    /// Apply would bake into the other layer's mask), or end it in silence.
    #[test]
    fn a_layer_switch_ends_the_brush_session_and_says_so() {
        let mut app = layer_app(Lang::En, VariantKind::Fitted, two_layers());
        app.start_mask_brush(None);
        assert!(app.mask_brush.is_some(), "premise: a session is armed: {}", app.status);
        assert!(app.switch_layer());
        assert!(app.mask_brush.is_none() && app.mask_brush_gray.is_none() && !app.paint_mode);
        let said = tr(Lang::En, "the mask-brush session ended — its unbaked strokes were discarded");
        assert_eq!(toast_texts(&app), [said]);
    }

    /// 「Edit on top of this look」, clicked on screen: the picture is the one
    /// it was, to the byte, over a RAW's base and a baked one's, and so is the
    /// switch's; the panels show an empty manual layer; the card now differs
    /// from its save; and one undo takes it back.
    ///
    /// MUTATION THIS CATCHES: rotate instead of pushing down (nothing
    /// happens); keep the manual layer out of the unsaved question
    /// (`base_only` on both sides of `dirty_vs`).
    #[test]
    fn editing_on_top_keeps_the_picture_and_zeroes_the_sliders() {
        let mut app = layer_app(Lang::En, VariantKind::Fitted, ai_look());
        let (ctx, mut frame) = (egui::Context::default(), 0);
        crate::theme::install_fonts(&ctx);
        let base = app.base_preview.clone().unwrap();
        let picture = |r: &EditRecipe| {
            [autoshade::render::SourceFrame::Raw { linear_stage: true }, autoshade::render::SourceFrame::Baked(None, None)]
                .map(|source| build_preview(base.clone(), r.clone(), false, None, source).rgb)
        };
        let before = picture(&app.recipe);
        assert!(before[0] != picture(&EditRecipe::default())[0], "premise: the look shows");
        click_develop(&ctx, &mut app, &mut frame, tr(Lang::En, "Edit on top of this look"));
        assert_eq!(app.recipe.layer_focus(), LayerFocus::Manual);
        assert_eq!(app.recipe.layer_content(), EditRecipe::default(), "every slider is at rest, and no mask is listed");
        assert_eq!(app.recipe.base_only().into_owned(), ai_look(), "the look is the base layer");
        assert!(picture(&app.recipe) == before, "the picture did not move");
        assert_eq!(app.undo_stack.len(), 1);
        assert_eq!(says_unsaved(&app).len(), 4, "a develop put underneath is a change to save: {:?}", says_unsaved(&app));

        app.recipe.saturation = -100.0;
        let edited = picture(&app.recipe);
        assert!(edited != before, "premise: a manual slider shows");
        app.commit_now();
        assert!(app.switch_layer());
        assert!(picture(&app.recipe) == edited, "the switch does not move the picture");
        for _ in 0..3 {
            app.undo(&ctx);
        }
        assert_eq!((app.recipe.clone(), app.undo_stack.len()), (ai_look(), 0), "one undo each");
        assert_eq!(says_unsaved(&app), NOTHING);
    }

    /// How many texts of [`BIG_ALLOC`] bytes a [`marked`] recipe carries: one
    /// among the card's facts and one in each layer.
    const RECIPE_MARKS: usize = 3;

    /// [`two_layers`], heavy enough that copying the card's facts or either
    /// layer is an allocation the counter sees.
    fn marked() -> EditRecipe {
        let mut r = two_layers();
        let heavy = || "x".repeat(BIG_ALLOC);
        r.rationale = heavy();
        r.masks[0].name = heavy();
        r.base_layer.as_mut().unwrap().masks[0].name = heavy();
        r
    }

    /// What `f` answers, and how many [`marked`] recipes it copied to answer.
    fn recipe_copies<T>(f: impl FnOnce() -> T) -> (T, usize) {
        let before = BIG_ALLOCS.get();
        let out = f();
        let big = BIG_ALLOCS.get() - before;
        assert_eq!(big % RECIPE_MARKS, 0, "part of a recipe was copied: {big} of its {RECIPE_MARKS} marks");
        (out, big / RECIPE_MARKS)
    }

    /// The unsaved check and the layer row run on every frame, so neither may
    /// copy the card's recipe — masks, brush strokes and colour field with it —
    /// while nothing has changed. COUNTED, not argued: a clean card compared
    /// in the form it was saved in costs no copy, in either focus; only a card
    /// seen in the other focus than its save costs one, and a changed card
    /// never more than the two it cost before there were layers.
    ///
    /// MUTATION THIS CATCHES: write `same_develop` or `dirty_vs` with
    /// `base_form` (a card with its manual layer in focus is copied on every
    /// frame); ask `is_noop` in `layer_row` without remembering the answer;
    /// ask it before the card's kind in `fork_edited_card`.
    #[test]
    fn the_unsaved_check_and_the_layer_row_copy_no_recipe() {
        let manual_focus = marked();
        let mut base_focus = manual_focus.clone();
        base_focus.rotate_layers();
        assert_eq!(recipe_copies(|| manual_focus.clone()).1, 1, "premise: the counter sees a copy");
        for (what, saved) in [("manual", &manual_focus), ("base", &base_focus)] {
            let same = saved.clone();
            assert_eq!(recipe_copies(|| same.same_develop(saved)), (true, 0), "{what}: one form, compared as it is");
            assert_eq!(recipe_copies(|| dirty_vs(&same, saved)), (false, 0), "{what}");
            let mut app = layer_app(Lang::En, VariantKind::Fitted, saved.clone());
            assert_eq!(recipe_copies(|| app.unsaved_marker_dirty()), (false, 0), "{what}: the status bar's question");
            assert_eq!(recipe_copies(|| app.open_dirty_variants()), (0, 0), "{what}: the strip's");
            let switch = Some(LayerRow::Switch(saved.layer_focus()));
            assert_eq!(recipe_copies(|| app.layer_row()), (switch, 0), "{what}: the row's");
            assert_eq!(recipe_copies(|| app.fork_edited_card()), (false, 0), "{what}: the ✨ rule's");
        }
        assert_eq!(recipe_copies(|| manual_focus.same_develop(&base_focus)), (true, 1), "two spellings: one is rotated");
        assert_eq!(recipe_copies(|| dirty_vs(&manual_focus, &base_focus)), (false, 1));
        let moved = EditRecipe { contrast: 5.0, ..manual_focus.clone() };
        assert_eq!(recipe_copies(|| dirty_vs(&moved, &manual_focus)), (true, 2), "as a one-layer card always cost");
        assert_eq!(recipe_copies(|| dirty_vs(&moved, &base_focus)), (true, 2), "and no more across the spellings");

        // A one-layer reverse fit: the row must know that it is not empty.
        let mut single = manual_focus.base_only().into_owned();
        single.colour_field = None;
        single.masks[1].name = "x".repeat(BIG_ALLOC);
        let mut app = layer_app(Lang::En, VariantKind::Fitted, single);
        assert_eq!(app.layer_row(), Some(LayerRow::EditOnTop));
        assert_eq!(recipe_copies(|| app.layer_row()), (Some(LayerRow::EditOnTop), 0), "asked again: remembered");
        app.recipe = EditRecipe::default();
        assert_eq!(app.layer_row(), None, "and asked anew when the develop changes");
    }

    /// The calibration a comparison leaves out is left out across spellings
    /// too, and Normal's 「saved」 mark is about the look, not about which of
    /// its layers is in focus.
    ///
    /// MUTATION THIS CATCHES: compare the camera curve in `dirty_vs`; `*look !=
    /// self.recipe` in `normal_look_mark`.
    #[test]
    fn a_layer_in_focus_changes_no_saved_mark() {
        use crate::panels::normal::LookMark;
        let mut other = two_layers_base_focus();
        other.version = 1;
        other.base_curve = vec![[0.0, 0.0], [1.0, 0.8]];
        assert!(!dirty_vs(&other, &two_layers()), "a calibration difference is no edit in either spelling");
        other.manual_layer.as_mut().unwrap().contrast = 3.0;
        assert!(dirty_vs(&other, &two_layers()), "a manual slider is, whichever layer is in focus");

        let mut app = layer_app(Lang::En, VariantKind::Fitted, two_layers());
        let card = app.active_source_path();
        app.normal.look_mark = Some((app.src_path.clone().unwrap(), card, two_layers(), true));
        assert_eq!(app.normal_look_mark(), Some(LookMark::Saved), "premise");
        assert!(app.switch_layer());
        assert_eq!(app.normal_look_mark(), Some(LookMark::Saved), "the same look");
        app.recipe.contrast += 5.0;
        assert_eq!(app.normal_look_mark(), Some(LookMark::Unsaved));
    }

    /// Reset, clicked in the toolbar, resets the layer in FOCUS, and its name
    /// says which. Manual focus: the manual layer goes neutral; the base, the
    /// card's own facts and the AI's rationale stay. Base focus: the base takes
    /// this photo's fresh-open look, as Reset always gave a card, and the
    /// manual layer stays over it. One undo brings either back. A one-layer
    /// card's Reset is the button it always was.
    ///
    /// MUTATION THIS CATCHES: drop the Manual arm of `reset_develop` (the AI's
    /// look goes with the sliders); drop the manual layer from the fresh
    /// recipe; name the other layer in `reset_words`.
    #[test]
    fn reset_resets_the_layer_in_focus_and_says_which() {
        let names = ["Reset manual layer", "Reset base layer", "Reset"];
        for lang in [Lang::En, Lang::Zh] {
            for (label, before) in names.into_iter().zip([two_layers(), two_layers_base_focus(), ai_look()]) {
                let mut app = layer_app(lang, VariantKind::Fitted, before.clone());
                app.photo_as_shot = Some((5100.0, 4.0));
                app.photo_start.base_curve = vec![[0.0, 0.0], [1.0, 0.9]];
                app.sel_mask = Some(1);
                app.dirty = false;
                let drawn = bar_frame(&mut app, 1400.0, Vec::new());
                for name in names {
                    let there = drawn.iter().any(|d| d.label == tr(lang, name));
                    assert_eq!(there, name == label, "{lang:?}: the button is {label:?}, not {name:?}");
                }
                // Press and release on one context, over the drawn button.
                let at = drawn_rect(&drawn, tr(lang, label)).center();
                let button = |pressed| egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                let ctx = egui::Context::default();
                crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
                let frames = [vec![], vec![egui::Event::PointerMoved(at), button(true)], vec![button(false)]];
                for (frame, events) in frames.into_iter().enumerate() {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0))),
                        time: Some(frame as f64 / 10.0),
                        events,
                        ..Default::default()
                    };
                    let _ = ctx.run(input, |ctx| app.upd_top_bar(ctx));
                }
                let mut fresh = EditRecipe { as_shot_k: Some(5100.0), as_shot_tint: Some(4.0), ..Default::default() };
                app.photo_start.clone().stamp(&mut fresh);
                assert!(!fresh.base_curve.is_empty(), "premise: this photo opens with a start of its own");
                let want = match label {
                    "Reset manual layer" => {
                        let mut r = ai_look();
                        r.push_down();
                        r
                    }
                    "Reset base layer" => EditRecipe { manual_layer: before.manual_layer.clone(), ..fresh },
                    _ => fresh,
                };
                assert_eq!(app.recipe, want, "{lang:?}: {label}");
                assert_eq!(app.sel_mask, None, "{label}: the selection went with its masks");
                assert!(app.dirty, "{label}: the canvas follows");
                app.commit_now();
                app.undo(&ctx);
                assert_eq!(app.recipe, before, "{lang:?}: {label}: one undo brings it back");
            }
        }
    }

    /// Resetting the base layer keeps the manual layer where it is and what it
    /// is: the photo stays turned the way the manual masks were drawn on, and a
    /// manual Temp keeps the white it was measured from, on a card saved before
    /// the photo's own was kept. With no manual Temp the base takes the photo's
    /// own white, as any reset does.
    ///
    /// MUTATION THIS CATCHES: leave `quarter_turns` or the anchor to the fresh
    /// recipe in `reset_develop` (the masks stand on a photo turned back under
    /// them; the colour of the manual layer moves).
    #[test]
    fn resetting_the_base_leaves_the_manual_layer_in_its_own_frame_and_colour() {
        for temperature_k in [Some(5500.0), None] {
            let mut recipe = two_layers();
            recipe.temperature_k = temperature_k;
            recipe.crop = None;
            recipe.base_layer.as_mut().unwrap().masks.clear();
            recipe.rotate_layers();
            let (mut app, _scrub) = layer_photo("reset-turned", VariantKind::Original, recipe);
            app.active = 0;
            app.photo_as_shot = Some((4300.0, 0.0));
            let ctx = egui::Context::default();
            app.rotate_photo(1, &ctx);
            let (turned, plate) = (app.recipe.clone(), app.base_preview.clone().unwrap());
            assert_eq!((turned.quarter_turns, plate.width(), plate.height()), (1, 32, 48), "premise: it turned: {}", app.status);
            assert!(turned.manual_layer.as_ref().unwrap().masks[0] != two_layers().masks[0], "premise: its masks with it");
            app.reset_develop();
            app.sync_base_turns(&ctx);
            let r = &app.recipe;
            assert_eq!(r.manual_layer, turned.manual_layer, "the manual layer is untouched");
            assert_eq!((r.quarter_turns, r.contrast, r.colour_field.is_none()), (1, 0.0, true), "the base is reset, in the frame it is shown in");
            assert_eq!(app.base_preview.as_ref().unwrap().width(), 32, "the plate did not turn back under the masks");
            assert!(app.reset_words(Lang::En).1.contains("a turn of the photo stays"), "and the button's hover says so");
            let white = if temperature_k.is_some() { None } else { Some(4300.0) };
            assert_eq!(r.as_shot_k, white, "manual Temp {temperature_k:?}: the white it is measured from");
        }
    }

    /// Normal and the Workshop draw no layer row, so their sliders and steps
    /// write the MANUAL layer: a card left on its base, from the workspace, a
    /// save or an undo, is on its manual layer by the time a panel is drawn —
    /// no undo step, no redo lost, nothing unsaved, no selection of the layer
    /// that left. The workspaces that draw the row leave the card as it is, and
    /// a running job keeps its layer until it has landed. In Normal a slider
    /// then moves the filled area too, on the canvas's own frame.
    ///
    /// MUTATION THIS CATCHES: drop the call from the frame (the filled area
    /// stays as it is, under the slider's change of the rest); ask it in every
    /// mode; leave `committed` as it was (an undo step nobody made); drop the
    /// `busy` question.
    #[test]
    fn the_modes_without_a_layer_row_work_on_the_manual_layer() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
        let size = egui::vec2(1400.0, 900.0);
        for mode in Mode::ALL {
            let no_row = matches!(mode, Mode::Normal | Mode::Workshop);
            let mut app = layer_app(Lang::En, VariantKind::Fitted, two_layers_base_focus());
            app.normal.key_present = Some(true);
            app.choose_mode(mode);
            app.sel_mask = Some(1);
            app.busy = true;
            app_frame(&ctx, &mut app, size, 0, Vec::new());
            assert_eq!(app.recipe, two_layers_base_focus(), "{mode:?}: not under a running job");
            app.busy = false;
            app_frame(&ctx, &mut app, size, 1, Vec::new());
            let want = if no_row { two_layers() } else { two_layers_base_focus() };
            assert_eq!(app.recipe, want, "{mode:?}");
            assert_eq!(app.sel_mask, (!no_row).then_some(1), "{mode:?}");
            assert_eq!((app.undo_stack.len(), says_unsaved(&app)), (0, NOTHING), "{mode:?}: it is no edit");

            // An undo to a step that had the base in focus, and its redo.
            let head = app.recipe.clone();
            app.undo_stack = vec![UndoStep { recipe: EditRecipe { grain: 3.0, ..two_layers_base_focus() }, base: None, origin: None, keep_skin: None }];
            app.undo(&ctx);
            app_frame(&ctx, &mut app, size, 2, Vec::new());
            let focus = if no_row { LayerFocus::Manual } else { LayerFocus::Base };
            assert_eq!((app.recipe.grain, app.recipe.layer_focus(), app.redo_stack.len()), (3.0, focus, 1), "{mode:?}: the redo is kept");
            app.redo(&ctx);
            assert_eq!(app.recipe, head, "{mode:?}");
        }

        // Normal, on a card left on its base with a patch over its upper half.
        let (mut app, ctx, _scrub) = ws_photo_app("normal-fill", Lang::En, "http://127.0.0.1:1");
        let patch = app.src_path.clone().unwrap().with_file_name("_patch.png");
        image::RgbaImage::from_fn(96, 64, |_, y| image::Rgba([90, 140, 200, if y < 32 { 255 } else { 0 }])).save(&patch).unwrap();
        let layer = autoshade::render::PixelLayer { path: patch.to_string_lossy().into_owned(), ..Default::default() };
        app.recipe.pixel_layers = vec![layer];
        app.recipe.push_down();
        app.recipe.rotate_layers();
        app.commit_now();
        app.normal.key_present = Some(true);
        app.choose_mode(Mode::Normal);
        let mut frame = 0;
        let sky = |img: &image::RgbImage| img.get_pixel(48, 10).0.map(f32::from);
        let filled = sky(&canvas_now(&ctx, &mut app, &mut frame));
        assert!(apart(filled, [90.0, 140.0, 200.0]) <= 2.0, "premise: the patch is on the canvas: {filled:?}");
        app.recipe.exposure_ev = -1.0; // the Brightness slider, as the panel writes it
        let darker = sky(&canvas_now(&ctx, &mut app, &mut frame));
        assert!(apart(darker, filled) > 30.0, "the filled area follows the slider: {filled:?} -> {darker:?}");
    }

    /// A layer switch is an undo step where the row that switches is drawn. In a
    /// mode without that row it is nothing the user can see, so there one undo
    /// takes back one change, one redo brings one back, and the Workshop's own
    /// count and its planner are told of the changes alone — and that there is
    /// nothing to undo when only switches are left.
    ///
    /// MUTATIONS THIS CATCHES: `walk_history` that always walks one entry (the
    /// Workshop reports a step back and the picture stays); one that walks past
    /// a switch in the workspace that draws the row; the planner told the
    /// stack's own length; every entry walked past carried over, the head's own
    /// copy too (a Redo in the workspace that changes nothing).
    #[test]
    fn an_undo_where_no_layer_row_is_drawn_takes_back_a_change() {
        use autoshade::workshop::{keys, Step};
        let ctx = egui::Context::default();
        for mode in Mode::ALL {
            let no_row = matches!(mode, Mode::Normal | Mode::Workshop);
            let start = two_layers();
            let edited = EditRecipe { contrast: 55.0, ..two_layers() };
            let mut app = layer_app(Lang::En, VariantKind::Fitted, start.clone());
            app.recipe = edited.clone();
            app.commit_now();
            assert!(app.switch_layer(), "{mode:?}: premise: the workspace's switch: {}", app.status);
            app.choose_mode(mode);
            app.keep_the_manual_layer_in_focus(); // what every frame asks
            assert_eq!((app.history_steps(true), app.can_undo()), (if no_row { 1 } else { 2 }, true), "{mode:?}");
            if no_row {
                if mode == Mode::Workshop {
                    let undo = |app: &mut AutoShadeApp, n: u32| {
                        let crate::panels::workshop_steps::Started::Now(o) = app.ws_start(&Step::Undo { n }, None) else { panic!("at once") };
                        o
                    };
                    let o = undo(&mut app, 3);
                    assert_eq!((o.ok, o.note.key, o.note.args[0].1.as_str()), (true, keys::UNDONE, "1"), "one change was there to undo");
                    assert_eq!(app.recipe, start);
                    let o = undo(&mut app, 1);
                    let said = crate::panels::workshop_steps::note_text(Lang::En, &o.note);
                    assert!(!o.ok && said.contains(tr(Lang::En, "there is nothing to undo")), "{said}");
                } else {
                    assert!(app.undo(&ctx));
                    assert!(!app.can_undo() && !app.undo(&ctx), "nothing is left to take back");
                }
                assert_eq!(app.recipe, start, "{mode:?}: the change is undone, not the switch");
                assert_eq!((app.history_steps(true), app.history_steps(false)), (0, 1), "{mode:?}");
                assert!(app.redo(&ctx), "{mode:?}");
                assert!(app.recipe.same_develop(&edited), "{mode:?}: and it comes back");
                assert!(!app.can_redo() && !app.redo(&ctx), "{mode:?}");
                // The walk left no copy of the head behind it: back in the
                // workspace, where every entry is a step, there is none to redo.
                app.choose_mode(Mode::Landscape);
                assert_eq!((app.can_redo(), app.history_steps(true)), (false, 1), "{mode:?}: a redo that changes nothing");
                app.choose_mode(mode);
                assert!(app.undo(&ctx) && app.recipe.same_develop(&start), "{mode:?}: the walk goes both ways");
            } else {
                assert!(app.undo(&ctx));
                assert_eq!(app.recipe, edited, "{mode:?}: the switch is a step of its own");
                assert!(app.undo(&ctx));
                assert_eq!(app.recipe, start, "{mode:?}");
                assert_eq!((app.can_undo(), app.history_steps(false)), (false, 2), "{mode:?}");
            }
        }
    }

    /// The line a restored photo opens with says what its Reset does only where
    /// Reset does it: with one develop it returns the photo to neutral; with two
    /// layers the toolbar's button resets the one in focus and names it, so the
    /// line leaves it to the button. A save from before the starting look points
    /// at the reset that stamps it, which on two layers is the base layer's.
    ///
    /// The buttons are drawn for the canvas, so that is what is asked: a photo
    /// left with two layers unsaved comes back on two, over a one-layer file.
    ///
    /// MUTATIONS THIS CATCHES: one line for both cards, in either place; the
    /// older start's asked of the file.
    #[test]
    fn an_opened_two_layer_card_does_not_promise_a_reset_to_neutral() {
        for lang in [Lang::En, Lang::Zh] {
            let (ready, clause) = tr(lang, "ready — restored saved edits ({kind}); Reset returns to neutral").split_once("{kind}").unwrap();
            let (short, end) = tr(lang, "ready — restored saved edits ({kind})").split_once("{kind}").unwrap();
            let one_note = tr(lang, "saved before this version's starting look — renders as originally tuned; Reset switches to the photo's fresh starting look");
            let two_note = tr(lang, "saved before this version's starting look — renders as originally tuned; Reset base layer switches to the photo's fresh starting look");
            assert!(two_note.contains(tr(lang, "Reset base layer")), "{lang:?}: named as the button is");
            let one = EditRecipe { contrast: 20.0, ..Default::default() };
            for (what, recipe, left) in [
                ("one", one.clone(), None),
                ("manual", two_layers(), None),
                ("base", two_layers_base_focus(), None),
                ("filled and left", one, Some(two_layers())),
            ] {
                for older in [false, true] {
                    if left.is_some() && !older {
                        continue; // what is restored then is the stash, with a line of its own
                    }
                    let (seed, _scrub) = layer_photo(&format!("opened-{what}-{older}-{lang:?}"), VariantKind::Original, recipe.clone());
                    let src = seed.src_path.clone().unwrap();
                    std::fs::create_dir_all(autoshade::store::develop_dir(&src)).unwrap();
                    std::fs::write(autoshade::store::recipe_target(&src), serde_json::to_vec(&recipe).unwrap()).unwrap();
                    let ctx = egui::Context::default();
                    let mut app = AutoShadeApp { lang, src_path: Some(src.clone()), ..Default::default() };
                    if let Some(canvas) = &left {
                        let stash = StashEntry {
                            id: ORIGINAL_VARIANT_ID.into(),
                            name: None,
                            recipe: canvas.clone(),
                            base: None,
                            origin: None,
                            kind: VariantKind::Original,
                            others: Vec::new(),
                            active_pos: 0,
                            unread: false,
                        };
                        app.nav_stash.insert(src.clone(), stash);
                    }
                    let start = autoshade::pipeline::CanvasStart { base_curve: if older { vec![[0.0, 0.0], [0.5, 0.62], [1.0, 1.0]] } else { Vec::new() } };
                    app.tx
                        .send(Msg::Opened(Box::new(Ok((Arc::new(image::DynamicImage::new_rgb8(6, 4)), (start, Default::default()), Default::default(), None, None, (1280, None, None), None)))))
                        .unwrap();
                    app.poll_workers(&ctx);
                    assert_eq!(app.recipe.layer_focus(), left.as_ref().unwrap_or(&recipe).layer_focus(), "{lang:?}, {what}: premise: {}", app.status);
                    let said = format!("{} {}", app.status, toast_texts(&app).join(" "));
                    if older {
                        let (has, not) = if what == "one" { (one_note, two_note) } else { (two_note, one_note) };
                        assert!(said.contains(has) && !said.contains(not), "{lang:?}, {what}: {said}");
                    } else if what == "one" {
                        assert!(said.contains(ready) && said.contains(clause), "{lang:?}: {said}");
                    } else {
                        assert!(said.contains(short) && said.contains(end) && !said.contains(clause), "{lang:?}, {what}: {said}");
                    }
                }
            }
        }
    }

    /// The layer row stands above the first panel that edits a layer: in
    /// Portraits under that panel's own title, since its groups write the layer
    /// in focus and send the user to the switch, and not a second time under
    /// Develop; in Landscape under Develop.
    ///
    /// MUTATION THIS CATCHES: drop the mode question from `layer_row_first`
    /// (the row twice), or the call from `portrait_panel`.
    #[test]
    fn the_layer_row_stands_above_the_first_panel_that_edits_a_layer() {
        for lang in [Lang::En, Lang::Zh] {
            for mode in [Mode::Landscape, Mode::Portraits] {
                let mut app = layer_app(lang, VariantKind::Fitted, two_layers());
                app.choose_mode(mode);
                let row = |texts: Vec<String>| texts.iter().filter(|t| *t == tr(lang, "Manual layer")).count();
                let portraits = mode == Mode::Portraits;
                assert_eq!(row(portrait_panel_texts(&mut app)), usize::from(portraits), "{lang:?}, {mode:?}: Portraits' panel");
                assert_eq!(row(tall_frame(&mut app, |a, ui| a.develop_panel(ui))), usize::from(!portraits), "{lang:?}, {mode:?}: Develop's");
            }
        }
    }

    /// No lens-profile tick over an AI image's pixels, where the choice would
    /// be dropped by everything the card becomes: the place says why instead.
    /// A card on the photo's own pixels draws the ticks as before.
    ///
    /// MUTATION THIS CATCHES: drop the AI-pixel arm from `dev_lens`, or key it
    /// on the pristine ✨ card alone (the ✎ card draws them).
    #[test]
    fn an_ai_image_draws_no_lens_profile_ticks() {
        let kinds = [
            (VariantKind::Original, false),
            (VariantKind::Fitted, false),
            (VariantKind::Denoised, false),
            (VariantKind::Generated, true),
            (VariantKind::Edited, true),
        ];
        for lang in [Lang::En, Lang::Zh] {
            let why = tr(lang, "This card's pixels are an AI image — the camera's lens corrections are not applied to it");
            for (kind, on_ai_pixels) in kinds {
                for has_profile in [true, false] {
                    let mut app = layer_app(lang, kind, EditRecipe::default());
                    if has_profile {
                        app.photo_lens = autoshade::recipe::LensProfile {
                            vignette: vec![1.0],
                            distortion: vec![1.0],
                            ca_r: vec![1.0],
                            ca_b: vec![1.0],
                            ..Default::default()
                        };
                    }
                    let texts = tall_frame(&mut app, |a, ui| a.develop_panel(ui));
                    let has = |text: &str| texts.iter().any(|t| t == text);
                    let what = format!("{lang:?} {}, profile {has_profile}", kind.store_str());
                    assert!(has(tr(lang, "Lens vignetting")), "premise: {what}: the Lens section was drawn");
                    for tick in [tr(lang, "Profile corrections (from camera metadata)"), tr(lang, "Chromatic aberration")] {
                        assert_eq!(has(tick), has_profile && !on_ai_pixels, "{what}: {tick:?}");
                    }
                    assert_eq!(has(why), has_profile && on_ai_pixels, "{what}: the reason");
                }
            }
        }
    }

    /// The clamp's fifth loss, a develop layer too many, has a line of its own
    /// at each of the three doors that say what the limits cut — the open, a
    /// version and the saved variant cards — and the four counts are said only
    /// when one of them is not zero.
    ///
    /// MUTATION THIS CATCHES: print the four-count line for any clamp that is
    /// not empty ("0 mask(s), 0 component(s)…" for a layer), or drop the fifth
    /// line at one door.
    #[test]
    fn a_dropped_develop_layer_is_said_in_a_line_of_its_own() {
        let layers = |lang, n: usize| {
            trf(
                lang,
                "{n} extra develop layer(s) in the saved file were dropped — a develop holds one base layer and one manual layer",
                &[("n", &n.to_string())],
            )
        };
        for lang in [Lang::En, Lang::Zh] {
            let args = [("n", "3"), ("m", "0"), ("c", "0"), ("s", "0")];
            let restored = trf(lang, "recipe limits discarded {n} mask(s), {m} component(s), {c} curve point(s) and {s} string byte(s) on restore — the saved file exceeds the app's caps", &args);
            let cards = trf(lang, "recipe limits discarded {n} mask(s), {m} component(s), {c} curve point(s) and {s} string byte(s) from the saved variant cards — the saved file exceeds the app's caps", &args);
            for (of_cards, counts) in [(false, restored), (true, cards)] {
                for (dropped_masks, dropped_layers, want) in [
                    (0, 0, vec![]),
                    (3, 0, vec![counts.clone()]),
                    (0, 2, vec![layers(lang, 2)]),
                    (3, 1, vec![counts.clone(), layers(lang, 1)]),
                ] {
                    let mut app = AutoShadeApp { lang, ..Default::default() };
                    let cut = autoshade::recipe::ClampSummary { dropped_masks, dropped_layers, ..Default::default() };
                    app.clamp_toasts(lang, of_cards, &cut);
                    assert_eq!(toast_texts(&app), want, "{lang:?}, the cards {of_cards}");
                }
            }
        }
        // The three doors, each on a file that names both nested layers.
        let said_once = |app: &AutoShadeApp, door: &str| {
            let texts = toast_texts(app);
            assert_eq!(texts.iter().filter(|t| **t == layers(Lang::En, 1)).count(), 1, "{door}: {texts:?} {}", app.status);
            assert!(!texts.iter().any(|t| t.contains("0 mask(s)")), "{door}: {texts:?}");
        };
        let both = EditRecipe { manual_layer: Some(Box::default()), ..two_layers() };
        let both_json = serde_json::to_string(&both).unwrap();
        let mut strip = autoshade::store::VariantsRecord {
            extra: Default::default(),
            v: 1,
            active_kind: "fitted".into(),
            active_pos: 1,
            active_id: Some("card-b".into()),
            active_name: None,
            others: vec![entry("original", ORIGINAL_VARIANT_ID, EditRecipe { contrast: 4.0, ..Default::default() }, None)],
        };
        let (mut app, src, _scrub) = photo_with_strip_record("layers-clamp", strip.clone());
        let recipe_json = autoshade::store::recipe_target(&src);
        std::fs::write(&recipe_json, &both_json).unwrap();
        let ctx = egui::Context::default();
        land_cold_open(&mut app, &ctx, &src);
        said_once(&app, "the open");
        assert!(app.recipe.base_layer.is_some(), "the base an AI made is the one kept");

        app.toasts.clear();
        std::fs::write(autoshade::store::version_target(&src, 1), &both_json).unwrap();
        app.load_version(1);
        said_once(&app, "a version");

        strip.others[0].recipe = both;
        std::fs::write(&recipe_json, serde_json::to_string(&EditRecipe::default()).unwrap()).unwrap();
        std::fs::write(autoshade::store::variants_path(&src), serde_json::to_string(&strip).unwrap()).unwrap();
        let mut app = AutoShadeApp { src_path: Some(src.clone()), ..Default::default() };
        land_cold_open(&mut app, &ctx, &src);
        said_once(&app, "the saved cards");
    }

    /// What is WRITTEN keeps the form it is given: Ctrl+S with the base layer in
    /// focus writes the develop so spelled, and the card then reads as saved in
    /// either focus — as does a card in the background, whose strip record was
    /// saved in the other one.
    ///
    /// MUTATION THIS CATCHES: compare spellings in `dirty_vs`; rotate the recipe
    /// on its way to disk.
    #[test]
    fn a_save_keeps_the_layer_in_focus_and_reads_as_saved_in_either() {
        let (mut app, src, _, _scrub) = saved_strip_fixture("layers-save", "", None);
        let ctx = egui::Context::default();
        land_cold_open(&mut app, &ctx, &src);
        app.recipe = two_layers();
        assert_eq!(says_unsaved(&app).len(), 4, "premise: an edit to save");
        assert!(app.switch_layer());
        app.save_xmp();
        assert_eq!(app.status, tr(Lang::En, "develop saved"));
        let disk = std::fs::read_to_string(autoshade::store::recipe_target(&src)).unwrap();
        let disk: EditRecipe = serde_json::from_str(&disk).unwrap();
        assert_eq!(disk.layer_focus(), LayerFocus::Base, "written as it stood");
        assert!(disk.same_develop(&app.recipe));
        for focus in [LayerFocus::Base, LayerFocus::Manual] {
            assert_eq!(app.recipe.layer_focus(), focus);
            assert_eq!(says_unsaved(&app), NOTHING, "{focus:?}: saved");
            assert!(app.switch_layer());
        }
        // The same question for a card in the background: the strip's own.
        let mut strip = layer_app(Lang::En, VariantKind::Fitted, two_layers());
        assert!(strip.switch_layer());
        strip.switch_variant(0, &ctx);
        assert_eq!(strip.variants[1].recipe.layer_focus(), LayerFocus::Base, "the strip keeps the form it was given");
        assert_eq!((strip.open_dirty_variants(), says_unsaved(&strip)), (0, NOTHING));
    }

    /// The layer row lines up with its panel, in both modes and both languages:
    /// it starts on the panel title's left edge, ends on the right edge the
    /// panel's other rows end on, and its two segments are equally wide and
    /// hold their names; the one-verb row stands on the same two edges.
    ///
    /// MUTATION THIS CATCHES: lay the row in an `indent` again; size the
    /// segments by their names.
    #[test]
    fn the_layer_row_lines_up_with_its_panel() {
        use crate::buttons::DRAWN;
        for lang in [Lang::En, Lang::Zh] {
            // A full-width row of each panel: the histogram, and the two verbs
            // of Portraits' first group.
            for (mode, title) in [(Mode::Landscape, "Develop"), (Mode::Portraits, "Portraits")] {
                for recipe in [two_layers(), two_layers_base_focus(), ai_look()] {
                    let mut app = layer_app(lang, VariantKind::Fitted, recipe);
                    app.choose_mode(mode);
                    app.histogram = Some(vec![[0.5; 4]; 256]);
                    let ctx = egui::Context::default();
                    crate::theme::install_fonts(&ctx);
                    crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
                    let mut panel = egui::Rect::NOTHING;
                    let mut items = Vec::new();
                    for i in 0..3 {
                        DRAWN.with_borrow_mut(Vec::clear);
                        let input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 9_000.0))),
                            time: Some(i as f64),
                            ..Default::default()
                        };
                        let out = ctx.run(input, |ctx| panel = controls_panel(ctx, &mut app, crate::theme::CONTROLS_W_MIN));
                        items = probe_items(&out.shapes, panel, None);
                    }
                    let drawn = DRAWN.with_borrow(|d| d.clone());
                    let what = format!("{lang:?}, {mode:?}, {:?}", app.layer_row());
                    let title = items.iter().find(|(k, t, _)| k == "text" && t == tr(lang, title)).expect("the title").2;
                    let (left, right) = if mode == Mode::Portraits {
                        let find = drawn_rect(&drawn, tr(lang, "🤖 Find people and faces"));
                        (find.left(), drawn_rect(&drawn, tr(lang, "✨ AI portrait look")).right())
                    } else {
                        let hist = app.histogram_rect.expect("the histogram was drawn");
                        (hist.left(), hist.right())
                    };
                    let near = |a: f32, b: f32| (a - b).abs() < 0.1;
                    let row = match app.layer_row() {
                        Some(LayerRow::EditOnTop) => drawn_rect(&drawn, tr(lang, "Edit on top of this look")),
                        _ => {
                            let named = |text| drawn.iter().find(|d| d.kind == "segment" && d.label == tr(lang, text)).expect("a segment");
                            let (manual, base) = (named("Manual layer"), named("Base layer"));
                            assert!(near(manual.rect.width(), base.rect.width()), "{what}: {manual:?} {base:?}");
                            assert!(manual.fits && base.fits, "{what}: a name is wider than its segment");
                            let track = drawn.iter().find(|d| {
                                d.kind == "segmented" && d.rect.contains_rect(manual.rect) && d.rect.contains_rect(base.rect)
                            });
                            track.expect("one track round both").rect
                        }
                    };
                    assert!(near(row.left(), left) && near(row.right(), right), "{what}: {row:?} against {left}..{right}");
                    assert!((row.left() - title.left()).abs() < 1.0, "{what}: {row:?} under {title:?}");
                }
            }
        }
    }

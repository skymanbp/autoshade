// One part of the GUI's tests (src/bin/gui/tests.rs includes it): what lands
// on a two-layer card and where (v1.19.4) — a reverse fit and a generative
// fill in the base layer, an .xmp on the manual one, an AI adjust in the layer
// in focus, and the mask jobs' results in the layer they were started on.

    /// The picture a fill sent the model: the first PNG of the request's
    /// multipart body (its painted mask, when there is one, comes after).
    fn sent_picture(body: &[u8]) -> image::RgbImage {
        let magic = b"\x89PNG\r\n\x1a\n";
        let at = body.windows(magic.len()).position(|w| w == magic).expect("the request carries a picture");
        image::load_from_memory_with_format(&body[at..], image::ImageFormat::Png).expect("the picture decodes").to_rgb8()
    }

    /// The mean colour of the part of `img` between the two heights (0..1).
    fn band_mean(img: &image::RgbImage, from: f32, to: f32) -> [f32; 3] {
        let (y0, y1) = ((from * img.height() as f32) as u32, (to * img.height() as f32) as u32);
        let band = image::imageops::crop_imm(img, 0, y0, img.width(), y1 - y0).to_image();
        let n = (band.width() * band.height()) as f32;
        let sum = band.pixels().fold([0.0f32; 3], |s, p| std::array::from_fn(|c| s[c] + f32::from(p.0[c])));
        sum.map(|v| v / n)
    }

    /// The largest difference between two colours, in 8-bit steps.
    fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max)
    }

    /// Whole-app polling until the running job has landed.
    fn until_landed(app: &mut AutoShadeApp, ctx: &egui::Context) {
        let start = Instant::now();
        while app.busy {
            assert!(start.elapsed() < Duration::from_secs(120), "the job never landed: {}", app.status);
            std::thread::sleep(Duration::from_millis(10));
            app.poll_workers(ctx);
        }
    }

    /// The canvas's own frame of the live recipe: a develop asked for, run on
    /// the app's worker and landed through its door.
    fn canvas_now(ctx: &egui::Context, app: &mut AutoShadeApp, frame: &mut usize) -> image::RgbImage {
        app.dirty = true;
        ws_canvas_settled(ctx, app, frame);
        app.last_rgb.clone().expect("a frame landed")
    }

    /// The recipe the store holds for `photo`.
    fn stored_recipe(photo: &std::path::Path) -> EditRecipe {
        serde_json::from_str(&std::fs::read_to_string(autoshade::store::recipe_target(photo)).unwrap()).unwrap()
    }

    /// A reverse fit lands as the card's BASE layer under an empty manual layer
    /// that is in focus — from the AI panel and from the Workshop's fit step
    /// alike, through the real worker with a stand-in for the solver's answer
    /// — and the store, the saved recipe and the card hold ONE recipe, which a
    /// reopen brings back as it is, with nothing to save. (The strip's new card
    /// is recorded by the user's own save, as it always was, so the unsaved mark
    /// is lit until then.) What the photographer does next has the last word: Saturation -100 leaves no colour in the fitted picture. The status
    /// line still names the fit's local corrections, and where they are.
    ///
    /// MUTATIONS THIS CATCHES: the worker's `push_down` dropped (one layer);
    /// `push_down` after the persist (the store holds another develop than
    /// the card); the Workshop's note without its layer; the status line
    /// without the sentence that says where the look is.
    #[test]
    fn a_reverse_fit_lands_under_an_empty_manual_layer_and_is_stored_as_the_card_holds_it() {
        for (door, lang) in [("panel", Lang::En), ("workshop", Lang::En), ("workshop", Lang::Zh)] {
            let what = format!("{door}, {lang:?}");
            let script = match door {
                "panel" => Vec::new(),
                _ => vec![ws_reply("I'll turn it into sliders.", serde_json::json!([{"step": "fit"}]))],
            };
            let stub = ws_stub(script, |_| {});
            let (mut app, ctx, _scrub) = ws_photo_app(&format!("fit-{door}-{lang:?}"), lang, &stub.url);
            let photo = app.src_path.clone().unwrap();
            // The finished look the fit is given: this photo, developed.
            let look = EditRecipe { exposure_ev: 0.6, contrast: 15.0, saturation: 25.0, ..Default::default() };
            let finished = photo.with_file_name("_finished.png");
            let picture = autoshade::render::develop_preview(app.source_preview.as_ref().unwrap(), &look);
            picture.save(&finished).unwrap();
            app.fit_stub = Some(EditRecipe { masks: vec![named_radial("Spatial tile r0c0", 0.1)], ..look.clone() });
            let mut frame = 0;
            if door == "panel" {
                app.fit_ref = Some(finished);
                app.start_fit();
                assert!(app.busy, "{what}: the fit runs: {}", app.status);
                until_landed(&mut app, &ctx);
            } else {
                let generated = Variant {
                    kind: VariantKind::Generated,
                    id: new_variant_id(),
                    name: None,
                    recipe: EditRecipe::default(),
                    base: Some(Arc::new(picture)),
                    origin: Some(finished),
                    thumb: None,
                };
                app.push_variant(generated, &ctx);
                ws_say(&ctx, &mut app, &mut frame, "make it editable");
                app.on_workshop_intent(Intent::ConfirmPlan);
                assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{what}: {:?}", app.workshop.view.lines);
                let card = app.ws_card_names()[app.active].clone();
                let line = tr(lang, "The generated look is now the base layer of a new card, \"{card}\"; the manual layer over it is empty.");
                assert_eq!(ws_last_text(&app), line.replace("{card}", &card), "{what}");
            }
            stub.join();
            assert_eq!(app.active_variant().map(|v| v.kind), Some(VariantKind::Fitted), "{what}: {}", app.status);
            assert_eq!(app.recipe.layer_focus(), LayerFocus::Manual, "{what}: the sliders are the photographer's");
            assert!(app.recipe.manual_is_neutral(), "{what}: …and empty");
            let under = app.recipe.base_only().into_owned();
            assert_eq!((under.exposure_ev, under.masks.len()), (0.6, 1), "{what}: the fit is underneath");
            let tile = trf(lang, " · includes {n} spatial tile correction(s) (editable in the base layer's mask panel; native tiles export to XMP, retained rasters have a named loss)", &[("n", "1")]);
            assert!(toast_texts(&app).iter().any(|t| t.contains(&tile)), "{what}: {:?}", toast_texts(&app));
            let where_it_is = tr(lang, " · the look is in the base layer; the manual layer over it is empty");
            assert!(toast_texts(&app).iter().any(|t| t.contains(where_it_is)), "{what}: {:?}", toast_texts(&app));
            assert_eq!(app.layer_row(), Some(LayerRow::Switch(LayerFocus::Manual)), "{what}");

            assert_eq!(app.saved_recipe, app.recipe, "{what}: the saved mark holds the card's own recipe");
            let on_disk = stored_recipe(&photo);
            assert_eq!(on_disk, app.recipe, "{what}: …and so does the store");
            // (The strip has a new card, which only Ctrl+S records: that mark is
            // as it was, and set aside here to ask about the develop alone.)
            app.saved_strip = app.current_strip_record();
            assert_eq!(says_unsaved(&app), NOTHING, "{what}: {}", app.status);

            // The photographer's slider works on the fitted picture.
            let base = app.base_preview.clone().unwrap();
            let shown = |r: &EditRecipe| autoshade::render::develop_preview(&base, r).to_rgb8();
            assert_eq!(shown(&app.recipe), shown(&under), "{what}: the empty layer changes nothing");
            let colour = |img: &image::RgbImage| {
                img.pixels().map(|p| p.0.iter().max().unwrap() - p.0.iter().min().unwrap()).max().unwrap()
            };
            let fitted = colour(&shown(&app.recipe));
            app.recipe.saturation = -100.0;
            let grey = colour(&shown(&app.recipe));
            assert!(fitted > 60 && grey <= 2, "{what}: no colour is left in the fitted picture: {fitted} -> {grey}");

            // Closed and opened again: the same develop, nothing to save.
            let mut again = AutoShadeApp { src_path: Some(photo.clone()), ..Default::default() };
            land_cold_open(&mut again, &ctx, &photo);
            assert_eq!(again.recipe, on_disk, "{what}: it reopens in the layer it was left in");
            assert!(!again.unsaved_marker_dirty(), "{what}: {}", again.status);
        }
    }

    /// A fit that changed nothing lands as ONE layer with empty sliders, from the
    /// AI panel and from the Workshop alike, and neither says that the look is in
    /// a base layer: there is no look, and an empty layer under an empty layer
    /// would be written to the store, counted as a develop and lost by a reader
    /// that knows one layer. The same when the fit carries calibration, which is
    /// no look either: a camera profile read from the photo's .xmp, or a lens
    /// correction switched off for a target exported as shot. The Workshop says
    /// that nothing was found, and the card offers no layer to make of it.
    ///
    /// MUTATIONS THIS CATCHES: ask `is_noop` before `push_down` (calibration is
    /// put underneath), or nothing; the status line's sentence, or the step's
    /// `layer`, without asking the card; the Workshop's "in the sliders" for a
    /// fit that found nothing.
    #[test]
    fn a_fit_that_changed_nothing_lands_as_one_layer() {
        let off = autoshade::recipe::LensProfile { distortion: vec![1.0, 0.99], distortion_on: false, ..Default::default() };
        assert!(!EditRecipe { lens_profile: off.clone(), ..Default::default() }.is_noop(), "premise: it is no no-op");
        let fits = [
            ("nothing", EditRecipe::default()),
            ("a camera profile", EditRecipe { camera_profile: "Camera Neutral".into(), ..Default::default() }),
            ("a lens correction off", EditRecipe { lens_profile: off, ..Default::default() }),
        ];
        for ((carries, found), door) in fits.into_iter().flat_map(|f| ["panel", "workshop"].map(|door| (f.clone(), door))) {
            let what = format!("{door}, {carries}");
            let script = match door {
                "panel" => Vec::new(),
                _ => vec![ws_reply("I'll turn it into sliders.", serde_json::json!([{"step": "fit"}]))],
            };
            let stub = ws_stub(script, |_| {});
            let (mut app, ctx, _scrub) = ws_photo_app(&format!("fit-nothing-{}", what.replace([' ', ','], "-")), Lang::En, &stub.url);
            let photo = app.src_path.clone().unwrap();
            let finished = photo.with_file_name("_finished.png");
            let picture = (**app.source_preview.as_ref().unwrap()).clone();
            picture.save(&finished).unwrap();
            app.fit_stub = Some(found.clone());
            if door == "panel" {
                app.fit_ref = Some(finished);
                app.start_fit();
                assert!(app.busy, "the fit runs: {}", app.status);
                until_landed(&mut app, &ctx);
            } else {
                let generated = Variant {
                    kind: VariantKind::Generated,
                    id: new_variant_id(),
                    name: None,
                    recipe: EditRecipe::default(),
                    base: Some(Arc::new(picture)),
                    origin: Some(finished),
                    thumb: None,
                };
                app.push_variant(generated, &ctx);
                let mut frame = 0;
                ws_say(&ctx, &mut app, &mut frame, "make it editable");
                app.on_workshop_intent(Intent::ConfirmPlan);
                assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
                let card = app.ws_card_names()[app.active].clone();
                let line = tr(Lang::En, "The fit found nothing it could match, so the new card, \"{card}\", is the photo unchanged.");
                assert_eq!(ws_last_text(&app), line.replace("{card}", &card), "{what}");
            }
            stub.join();
            assert_eq!(app.active_variant().map(|v| v.kind), Some(VariantKind::Fitted), "{what}: {}", app.status);
            assert_eq!(app.recipe.layer_focus(), LayerFocus::Single, "{what}");
            assert!(!app.recipe.fills_a_base_layer(), "{what}");
            assert_eq!(
                (&app.recipe.camera_profile, app.recipe.lens_profile.distortion_on),
                (&found.camera_profile, false),
                "{what}: the card keeps its calibration"
            );
            assert_eq!(app.layer_row(), None, "{what}: nothing to edit on top of");
            let said = toast_texts(&app);
            assert!(said.iter().any(|t| t.contains("Reverse-fit done")), "{what}: premise: {said:?}");
            assert!(!said.iter().any(|t| t.contains("base layer")), "{what}: {said:?}");
        }
    }

    /// What a landed fit says about its masks is read from the card, whose fit
    /// masks are the base layer's: the same lines before the fit is put
    /// underneath and after, whichever layer is in focus.
    ///
    /// MUTATION THIS CATCHES: `fit_mask_notes` over the top level's masks (a
    /// fit put underneath says nothing about its sky, its ranges, its tiles).
    #[test]
    fn a_fits_mask_lines_are_the_same_once_it_lies_underneath() {
        use autoshade::recipe::{LocalAdjustment, MaskRole};
        let one = EditRecipe {
            masks: vec![
                LocalAdjustment { role: MaskRole::ZoneSky, mask: MaskGeometry::select_sky(0.5, 0.25, false, "sky.png".into()), ..Default::default() },
                LocalAdjustment { name: "Spatial tile r0c0".into(), ..Default::default() },
                LocalAdjustment { range: Some(autoshade::recipe::RangeMask::Luminance { lo_outer: 0.0, lo: 0.0, hi: 0.4, hi_outer: 0.5 }), ..Default::default() },
            ],
            ..Default::default()
        };
        let mut over = one.clone();
        over.push_down();
        let mut under = over.clone();
        under.rotate_layers();
        let lines = |r: &EditRecipe| fit_mask_notes(r, &[]).iter().map(|n| AutoShadeApp::render_fit_note(Lang::En, n)).collect::<Vec<_>>();
        assert_eq!(lines(&one).len(), 3, "premise: the sky, a range and a tile: {:?}", lines(&one));
        assert_eq!((lines(&over), lines(&under)), (lines(&one), lines(&one)));
    }

    /// A one-layer develop with a slider look and a mask, whose picture keeps
    /// its colours; the same with a manual layer over it that takes them all
    /// away; and that with the base layer in focus.
    fn colours_under_grey() -> [EditRecipe; 3] {
        let one = EditRecipe { exposure_ev: 0.3, saturation: 40.0, masks: vec![named_radial("Mine", 0.2)], ..Default::default() };
        let mut over = one.clone();
        over.push_down();
        (over.saturation, over.exposure_ev) = (-100.0, -0.5);
        over.masks = vec![named_radial("Over", 0.2)];
        let mut under = over.clone();
        under.rotate_layers();
        [one, over, under]
    }

    /// A generative fill, through its real worker with a stand-in for the
    /// segmenter and the image endpoint: the model is sent the BASE layer's
    /// picture — never the manual layer's changes, which would then reach the
    /// patch a second time — and the patch joins the card. A card with one
    /// develop puts it underneath in the SAME undo step: the picture outside
    /// the patch does not move, and one undo gives the card back as it was. A
    /// two-layer card keeps both layers and the one in focus.
    ///
    /// MUTATIONS THIS CATCHES: hand the worker `self.recipe.clone()` (the model
    /// is sent the grey picture); drop the landing's `push_down`; commit
    /// between it and the patch (two undo steps); leave the mask selection on
    /// the layer that went underneath; say nothing about the sliders that
    /// moved under the patch, or say it on a card that had two layers.
    #[test]
    fn a_fill_is_shown_the_base_layer_and_lands_in_it() {
        for (what, before) in ["one layer", "manual in focus", "base in focus"].into_iter().zip(colours_under_grey()) {
            let single = before.layer_focus() == LayerFocus::Single;
            let stub = ws_stub(vec![ws_picture_reply()], |_| {});
            let (mut app, ctx, _scrub) = ws_photo_app(&format!("fill-{}", what.replace(' ', "-")), Lang::En, &stub.url);
            if let Some(cfg) = app.workshop_run.cfg.as_mut() {
                cfg.openai_api_key = Some("test-key".into());
            }
            app.workshop_run.segment = Some(ws_sky_cut);
            app.recipe = before.clone();
            app.commit_now();
            app.sel_mask = Some(0);
            let depth = app.undo_stack.len();
            app.start_fill_on(Some("sky"));
            assert!(app.busy, "{what}: the fill runs: {}", app.status);
            until_landed(&mut app, &ctx);
            let bodies = stub.raw_bodies();
            assert_eq!(bodies.len(), 1, "{what}: one image request: {}", app.status);
            let sent = sent_picture(&bodies[0]);
            stub.join();

            // The picture the model was sent, against the card's two pictures.
            let base = app.base_preview.clone().unwrap();
            let picture = |r: &EditRecipe| autoshade::render::develop_preview(&base, r).to_rgb8();
            let (under, whole) = (picture(&before.base_only()), picture(&before));
            for (from, to) in [(0.0, 0.5), (0.5, 1.0)] {
                let got = band_mean(&sent, from, to);
                assert!(apart(got, band_mean(&under, from, to)) < 6.0, "{what}: the base layer's picture was sent: {got:?}");
                if !single {
                    assert!(apart(got, band_mean(&whole, from, to)) > 15.0, "{what}: premise: the manual layer changes it: {got:?}");
                }
            }

            // Where it landed.
            assert_eq!(app.recipe.pixel_layers.len(), 1, "{what}: {}", app.status);
            let mut expected = before.clone();
            expected.push_down(); // a no-op on two layers
            assert_eq!(EditRecipe { pixel_layers: Vec::new(), ..app.recipe.clone() }, expected, "{what}: nothing else moved");
            assert_eq!(app.recipe.manual_is_neutral(), single, "{what}: a new manual layer is empty, an old one is kept");
            assert_eq!(app.sel_mask, (!single).then_some(0), "{what}: the selection stays only where its layer does");
            assert!(app.unsaved_marker_dirty(), "{what}: a fill is work to save");
            let moved = tr(Lang::En, " · your earlier adjustments are in the base layer too, and the sliders over it start at 0");
            assert_eq!(app.status.contains(moved), single, "{what}: sliders that went to 0 are said to have moved: {}", app.status);
            // The photo's lower edge is far outside the patch and its feather.
            let edge = |img: &image::RgbImage| image::imageops::crop_imm(img, 0, 60, 96, 4).to_image();
            assert_eq!(edge(&picture(&app.recipe)), edge(&whole), "{what}: the picture outside the patch does not move");
            assert_eq!(app.undo_stack.len(), depth + 1, "{what}: one undo step");
            app.undo(&ctx);
            assert_eq!(app.recipe, before, "{what}: and one undo gives the card back");
        }
    }

    /// The model is sent the photo as it is BEFORE the card's lens blur, whichever
    /// layer is in focus: the patch it returns lies under that blur, so a picture
    /// sent blurred would come back blurred and be blurred again.
    ///
    /// MUTATION THIS CATCHES: `base_picture_recipe` leaves the lens blur in.
    #[test]
    fn a_fill_is_shown_the_photo_before_its_lens_blur() {
        // Fine upright stripes: what a blur takes away first.
        let stripes = image::RgbImage::from_fn(96, 64, |x, _| image::Rgb([if x / 2 % 2 == 0 { 200 } else { 60 }; 3]));
        // How far apart the lightest and the darkest of a stretch across the middle are.
        let detail = |img: &image::RgbImage| {
            let row = (img.width() / 4..img.width() * 3 / 4).map(|x| img.get_pixel(x, img.height() / 2).0[1]);
            row.clone().max().unwrap() - row.min().unwrap()
        };
        let one = EditRecipe { exposure_ev: 0.2, ..Default::default() };
        let mut two = one.clone();
        two.push_down();
        two.contrast = 10.0;
        for (what, before) in [("one layer", one), ("manual in focus", two)] {
            let stub = ws_stub(vec![ws_picture_reply()], |_| {});
            let (mut app, ctx, _scrub) = ws_photo_app(&format!("fill-blur-{}", what.replace(' ', "-")), Lang::En, &stub.url);
            let photo = app.src_path.clone().unwrap();
            stripes.save(&photo).unwrap();
            if let Some(cfg) = app.workshop_run.cfg.as_mut() {
                cfg.openai_api_key = Some("test-key".into());
            }
            app.workshop_run.segment = Some(ws_sky_cut);
            app.recipe = EditRecipe { lens_blur: Some(drawn_blur(photo.parent().unwrap())), ..before };
            app.commit_now();
            let plate = image::DynamicImage::ImageRgb8(stripes.clone());
            let shown = detail(&autoshade::render::develop_preview(&plate, &app.recipe).to_rgb8());
            assert!(shown < 60, "{what}: premise: the card's own picture is blurred: {shown}");
            app.start_fill_on(Some("sky"));
            assert!(app.busy, "{what}: the fill runs: {}", app.status);
            until_landed(&mut app, &ctx);
            let bodies = stub.raw_bodies();
            assert_eq!(bodies.len(), 1, "{what}: one image request: {}", app.status);
            let sent = detail(&sent_picture(&bodies[0]));
            stub.join();
            assert!(sent > 100, "{what}: the model is sent the sharp picture: {sent}");
            assert!(app.recipe.lens_blur.is_some(), "{what}: the card keeps its blur");
        }
    }

    /// A slider moved after a fill moves the filled area too, in the canvas's
    /// own frame: the patch is in the base layer and the slider in the manual
    /// layer over it. (The control is the same slider in a one-layer develop
    /// with the same patch, which is what every fill was through v1.19.3: the
    /// patch does not move at all.)
    ///
    /// MUTATION THIS CATCHES: drop the landing's `push_down`.
    #[test]
    fn a_slider_moved_after_a_fill_moves_the_filled_area_on_the_canvas() {
        let (mut app, ctx, _scrub) = ws_photo_app("fill-slider", Lang::En, "http://127.0.0.1:1");
        let patch = app.src_path.clone().unwrap().with_file_name("_patch.png");
        image::RgbaImage::from_fn(96, 64, |_, y| image::Rgba([90, 140, 200, if y < 32 { 255 } else { 0 }])).save(&patch).unwrap();
        app.recipe.contrast = 10.0;
        app.commit_now();
        let epoch = app.gen_epoch;
        let img = image::DynamicImage::new_rgb8(4, 4);
        app.on_retouched(&ctx, Lang::En, epoch, Ok((img, RetouchNote::Filled(patch.clone()), patch, RetouchKind::Layer)));
        let mut frame = 0;
        let filled = canvas_now(&ctx, &mut app, &mut frame);
        let (sky, ground) = ((48, 10), (48, 60));
        let at = |img: &image::RgbImage, (x, y): (u32, u32)| img.get_pixel(x, y).0.map(f32::from);
        assert!(apart(at(&filled, sky), [90.0, 140.0, 200.0]) <= 2.0, "premise: the patch is on the canvas: {:?}", at(&filled, sky));

        app.recipe.exposure_ev = -1.0; // the Exposure slider, as the panel writes it
        let darker = canvas_now(&ctx, &mut app, &mut frame);
        assert!(apart(at(&darker, sky), at(&filled, sky)) > 30.0, "the filled area follows: {:?}", at(&darker, sky));
        assert!(apart(at(&darker, ground), at(&filled, ground)) > 5.0, "…with the rest of the photo");

        let mut one = app.recipe.base_only().into_owned();
        one.exposure_ev = -1.0;
        app.recipe = one;
        let control = canvas_now(&ctx, &mut app, &mut frame);
        assert_eq!(at(&control, sky), at(&filled, sky), "under a one-layer develop the patch covers the slider");
        assert!(apart(at(&control, ground), at(&filled, ground)) > 5.0, "…which moves the rest alone");
    }

    /// An .xmp of this app's that holds two layers opens on the MANUAL one —
    /// from the question at the open, from the Import action, and where an
    /// older build's stored .xmp is the photo's develop — although the file
    /// spells the base first. In everything else the import behaves as a
    /// one-layer file's does: the same line and toasts, one undo step, the
    /// unsaved mark, a save that reads as saved, a reopen on the same layer. Only
    /// the line of the stored one's open differs: it says what Reset does on the
    /// one-layer card alone, because on two layers Reset takes the one in focus.
    ///
    /// MUTATIONS THIS CATCHES: install the reader's spelling (`read_xmp_in` or
    /// `resolve_saved_develop` without `open_on_the_manual_layer`); make the
    /// rotation an undo step of its own; rotate a saved recipe.json too.
    #[test]
    fn a_two_layer_xmp_opens_on_the_manual_layer_and_imports_like_any_other() {
        let mut said = Vec::new();
        for (what, recipe) in [("one", ai_look()), ("two", two_layers())] {
            let two = what == "two";
            let is_it = |r: &EditRecipe| {
                let under = r.base_only();
                assert_eq!(r.layer_focus(), if two { LayerFocus::Manual } else { LayerFocus::Single }, "{what}");
                assert_eq!((under.contrast, under.saturation, under.masks.len()), (20.0, 15.0, 2), "{what}: the base layer");
                assert!(under.colour_field.is_some(), "{what}: and what the card carries");
                if two {
                    assert_eq!((r.saturation, r.masks.len(), r.masks[1].name.as_str()), (-40.0, 2, "Mine 2"), "the manual layer");
                }
            };
            for door in ["question", "import"] {
                let (src, xmp, _dev, _scrub) = xmp_beside_fixture(&format!("layers-{door}"));
                std::fs::write(&xmp, autoshade::xmp::recipe_to_xmp(&recipe)).unwrap();
                let ctx = egui::Context::default();
                let mut app = AutoShadeApp { src_path: Some(src.clone()), ..Default::default() };
                land_cold_open(&mut app, &ctx, &src);
                let (before, depth) = (app.recipe.clone(), app.undo_stack.len());
                app.toasts.clear();
                if door == "question" {
                    assert!(app.xmp_prompt.is_some(), "premise: asked");
                    xmp_prompt_frame(&mut app, &ctx, &[egui::Key::Enter]);
                } else {
                    app.xmp_prompt = None;
                    app.import_xmp_file(&ctx, &xmp);
                }
                is_it(&app.recipe);
                assert_eq!(
                    app.status,
                    trf(app.lang, "Adjustments read in from {file} — not saved yet (Ctrl+S saves, Ctrl+Z undoes)", &[("file", "photo.xmp")]),
                );
                assert!(app.unsaved_marker_dirty(), "{what}, {door}: unsaved work");
                said.push((what, toast_texts(&app)));
                app.commit_if_settled(&ctx);
                app.commit_if_settled(&ctx);
                assert_eq!(app.undo_stack.len(), depth + 1, "{what}, {door}: one undo step");
                let landed = app.recipe.clone();
                app.undo(&ctx);
                assert_eq!(app.recipe, before, "{what}, {door}: one undo returns to the canvas the user had");
                app.redo(&ctx);
                assert_eq!(app.recipe, landed, "{what}, {door}");
                app.save_xmp();
                assert!(!app.unsaved_marker_dirty(), "{what}, {door}: {}", app.status);
                let mut again = AutoShadeApp { src_path: Some(src.clone()), ..Default::default() };
                land_cold_open(&mut again, &ctx, &src);
                is_it(&again.recipe);
                assert!(!again.unsaved_marker_dirty(), "{what}, {door}: {}", again.status);

                // A saved recipe.json keeps the layer it was saved in.
                if two {
                    assert!(app.switch_layer());
                    app.save_xmp();
                    let mut base = AutoShadeApp { src_path: Some(src.clone()), ..Default::default() };
                    land_cold_open(&mut base, &ctx, &src);
                    assert_eq!(base.recipe.layer_focus(), LayerFocus::Base, "{door}: saved in the base layer, opened in it");
                }
            }

            // The .xmp an older build stored as the photo's develop.
            let (src, xmp, dev, _scrub) = xmp_beside_fixture("layers-stored");
            std::fs::remove_file(&xmp).unwrap();
            std::fs::create_dir_all(&dev).unwrap();
            std::fs::write(autoshade::pipeline::xmp_target(&src), autoshade::xmp::recipe_to_xmp(&recipe)).unwrap();
            let ctx = egui::Context::default();
            let mut app = AutoShadeApp { src_path: Some(src.clone()), ..Default::default() };
            land_cold_open(&mut app, &ctx, &src);
            is_it(&app.recipe);
            assert_eq!(says_unsaved(&app), NOTHING, "{what}: an open is no edit: {}", app.status);
            app.commit_if_settled(&ctx);
            assert!(app.undo_stack.is_empty(), "{what}: …and no undo step");
            let line = if two {
                trf(app.lang, "ready — restored saved edits ({kind})", &[("kind", "XMP")])
            } else {
                trf(app.lang, "ready — restored saved edits ({kind}); Reset returns to neutral", &[("kind", "XMP")])
            };
            assert_eq!(app.status, line, "{what}");
        }
        let of = |which: &str| said.iter().filter(|(w, _)| *w == which).map(|(_, t)| t.clone()).collect::<Vec<_>>();
        assert_eq!(of("two"), of("one"), "the same lines for a two-layer file as for a one-layer one");
    }

    /// An AI adjust edits the layer in focus and nothing in the window drops
    /// the other: through the real request (a stand-in answers with one
    /// exposure change), its landing and its save — in the Workshop, which
    /// works on the manual layer, and from the AI panel with the base in focus.
    /// A Refine started after a switch in the workspace runs the same words
    /// from the develop the adjust started from, on the layer it was — and the
    /// mask selection, which named a mask of the other layer, goes.
    ///
    /// MUTATIONS THIS CATCHES: strip the nested layer in `on_analyzed`; send
    /// `base_only()` as the adjust's base (the manual layer is lost).
    #[test]
    fn an_ai_adjust_moves_the_layer_in_focus_and_keeps_the_other() {
        let [_, manual, base] = colours_under_grey();
        for before in [manual, base] {
            let focus = before.layer_focus();
            let in_the_workshop = focus == LayerFocus::Manual;
            let steps = serde_json::json!([{"step": "adjust", "direction": "brighter", "from": "current", "refine": false}]);
            let script = if in_the_workshop { vec![ws_reply("Brighter.", steps), ws_edits()] } else { vec![ws_edits(), ws_check()] };
            let stub = ws_stub(script, |_| {});
            let (mut app, ctx, _scrub) = ws_photo_app(&format!("adjust-layers-{focus:?}"), Lang::En, &stub.url);
            let photo = app.src_path.clone().unwrap();
            app.recipe = before.clone();
            app.commit_now();
            let mut frame = 0;
            if in_the_workshop {
                ws_say(&ctx, &mut app, &mut frame, "make it brighter");
            } else {
                app.choose_mode(Mode::Landscape);
                app.start_analyze(Some("make it brighter".into()));
                until_landed(&mut app, &ctx);
            }
            stub.join();
            let landed = |app: &AutoShadeApp, when: &str| {
                let lines = &app.workshop.view.lines;
                assert_eq!(app.recipe.layer_focus(), focus, "{focus:?}, {when}: {lines:?}");
                assert!(app.recipe.exposure_ev > before.exposure_ev, "{focus:?}, {when}: the edit landed in the layer in focus: {lines:?}");
                let others = |r: &EditRecipe| (r.base_layer.clone(), r.manual_layer.clone());
                assert_eq!(others(&app.recipe), others(&before), "{focus:?}, {when}: the other layer stands");
                assert_eq!(app.saved_recipe, app.recipe, "{focus:?}, {when}: saved as the card holds it: {}", app.status);
                assert_eq!(others(&stored_recipe(&photo)), others(&before), "{focus:?}, {when}: the store holds both layers");
            };
            landed(&app, "adjusted");
            if !in_the_workshop {
                continue;
            }

            assert!(app.switch_layer());
            app.sel_mask = Some(0);
            let stub = ws_stub(vec![ws_edits(), ws_check()], |_| {});
            app.workshop_run.cfg = Some(ws_cfg(&stub.url));
            app.workshop.intents.push(Intent::Refine);
            app_frame(&ctx, &mut app, WS_SIZE, frame, Vec::new());
            frame += 1;
            assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
            stub.join();
            landed(&app, "refined");
            assert_eq!(app.sel_mask, None, "{focus:?}: the selection was the other layer's");
        }
    }

    /// A develop that lands whole puts its own layer in focus, and a selection
    /// made in the other one goes with it; one with the same layer in focus
    /// leaves the selection where it was, as it always did.
    ///
    /// MUTATION THIS CATCHES: drop the layer question from
    /// `resync_recipe_display`.
    #[test]
    fn a_version_with_the_other_layer_in_focus_takes_the_mask_selection_with_it() {
        for (what, version, kept) in
            [("the same layer", two_layers(), Some(1)), ("the other layer", two_layers_base_focus(), None), ("one layer", ai_look(), None)]
        {
            let (mut app, _scrub) = layer_photo("version", VariantKind::Fitted, two_layers());
            let photo = app.src_path.clone().unwrap();
            let at = autoshade::store::version_target(&photo, 1);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, serde_json::to_string(&version).unwrap()).unwrap();
            (app.sel_mask, app.sel_component) = (Some(1), Some(0));
            app.load_version(1);
            assert_eq!(app.recipe.layer_focus(), version.layer_focus(), "{what}: a version is installed as it was saved: {}", app.status);
            assert_eq!((app.sel_mask, app.sel_component), (kept, kept.map(|_| 0)), "{what}");
        }
    }

    /// The jobs that write into the layer in focus when they land — a
    /// segmentation, a mask refine, a people search — and the depth estimate,
    /// a card fact, cannot be handed another layer or another card: each holds
    /// `busy` from its start (read in the starters), and while it does, a card
    /// switch, a card deletion, a layer switch and Ctrl+Z across a layer switch
    /// all refuse and change nothing. Landed, each wrote the layer it was
    /// started on, although the other layer holds a mask of the same file at
    /// the same place; and then the undo works.
    ///
    /// MUTATIONS THIS CATCHES: Ctrl+Z not gated on `busy` in `upd_shortcuts`,
    /// `switch_variant` or `delete_variant` ungated, `move_layers` ungated; a
    /// starter that no longer holds `busy`.
    #[test]
    fn no_mask_job_lands_in_another_layer_or_on_another_card() {
        for (file, head) in [
            (include_str!("../masks.rs"), "pub(crate) fn start_segment("),
            (include_str!("../masks.rs"), "pub(crate) fn start_mask_refine("),
            (include_str!("../panels/portrait.rs"), "pub(crate) fn start_find_people("),
            (include_str!("../panels/lens_blur.rs"), "pub(crate) fn start_depth("),
            (include_str!("../persist.rs"), "pub(crate) fn start_ai_mask_resolve("),
        ] {
            let body = &file[file.find(head).unwrap_or_else(|| panic!("{head} moved"))..];
            let before_the_worker = &body[..body.find("self.spawn_worker").expect("it runs on a worker")];
            assert!(before_the_worker.contains("self.busy = true;"), "{head} does not hold the app busy");
        }

        let same_file = |name: &str| autoshade::recipe::LocalAdjustment {
            mask: MaskGeometry::Bitmap { path: "shared.png".into() },
            ..named_radial(name, 0.3)
        };
        let mut start = two_layers();
        start.masks[0] = same_file("Mine 1");
        start.base_layer.as_mut().unwrap().masks[0] = same_file("Sky");
        let people = crate::panels::portrait::PortraitFind {
            photo: PathBuf::from("D:/library/_layers.png"),
            subject: Ok(PathBuf::from("subject.png")),
            faces: Ok(None),
        };
        let refined = MaskRefineOutcome::Refined(0, "shared.png".into(), PathBuf::from("refined.png"));
        type Landed = fn(&EditRecipe, &EditRecipe) -> bool;
        let jobs: [(&str, Msg, Landed); 4] = [
            ("segment", Msg::Segmented(Ok(("Sky".into(), PathBuf::from("mask-sky.png"), String::new()))), |r, was| {
                r.masks.len() == was.masks.len() + 1 && r.masks[..was.masks.len()] == was.masks[..]
            }),
            ("refine", Msg::MaskRefined(Ok(refined)), |r, was| {
                matches!(&r.masks[0].mask, MaskGeometry::Bitmap { path } if path == "refined.png") && r.masks[1..] == was.masks[1..]
            }),
            ("people", Msg::PortraitFound(Box::new(people)), |r, was| {
                r.masks.len() == was.masks.len() + 1 && r.masks.last().unwrap().role == autoshade::recipe::MaskRole::Background
            }),
            ("depth", Msg::DepthEstimated(Ok(PathBuf::from("depth.png"))), |r, was| {
                r.lens_blur.as_ref().is_some_and(|b| b.depth_map == "depth.png") && r.masks == was.masks
            }),
        ];
        for (what, msg, landed) in jobs {
            let mut app = layer_app(Lang::En, VariantKind::Fitted, start.clone());
            let ctx = egui::Context::default();
            // The history holds a layer switch: one step back is the manual layer.
            assert!(app.switch_layer());
            let was = app.recipe.clone();
            assert_eq!(was.layer_focus(), LayerFocus::Base);
            app.busy = true;
            let undo = |app: &mut AutoShadeApp| {
                let input = egui::RawInput {
                    modifiers: egui::Modifiers::COMMAND,
                    events: vec![key(egui::Key::Z, egui::Modifiers::COMMAND, true)],
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| app.upd_shortcuts(ctx));
            };
            undo(&mut app);
            app.switch_variant(0, &ctx);
            app.delete_variant(1, &ctx);
            app.delete_variant(1, &ctx);
            assert!(!app.switch_layer());
            assert_eq!((app.active, app.variants.len(), &app.recipe, app.undo_stack.len()), (1, 2, &was, 1), "{what}: nothing moves under a running job");

            app.tx.send(msg).unwrap();
            app.poll_workers(&ctx);
            assert!(!app.busy, "{what}: landed: {}", app.status);
            assert!(landed(&app.recipe, &was), "{what}: in the layer it was started on: {:?}", app.recipe.masks);
            assert_eq!(app.recipe.manual_layer, was.manual_layer, "{what}: the other layer is untouched");
            app.commit_now();
            undo(&mut app);
            assert_eq!(app.recipe, was, "{what}: and the undo works again");
            undo(&mut app);
            assert_eq!(app.recipe, start, "{what}: across the layer switch too");
        }
    }

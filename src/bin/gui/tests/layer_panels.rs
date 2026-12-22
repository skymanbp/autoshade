// One part of the GUI's tests (src/bin/gui/tests.rs includes it): what the
// panels show, sample and write on a two-layer card (v1.19.4) — the defaults
// of the layer's own source, the pictures the eyedroppers read, the masks
// copied into every copy of the card, and the sibling panels.

    /// Click `at` (0..1 of the photo) with one of the canvas's click tools: the
    /// photo fills a rect, the press and the release are frames of their own.
    fn click_canvas(
        app: &mut AutoShadeApp,
        at: (f32, f32),
        tool: fn(&mut AutoShadeApp, &egui::Ui, &egui::Response, ViewXform),
    ) {
        let ctx = egui::Context::default();
        let xf = ViewXform {
            rect: egui::Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(480.0, 320.0)),
            uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        };
        let pos = xf.to_screen(at.0, at.1);
        let frames = [vec![], vec![egui::Event::PointerMoved(pos), left_button(pos, true)], vec![left_button(pos, false)]];
        for (i, events) in frames.into_iter().enumerate() {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 340.0))),
                time: Some(i as f64 / 10.0),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let resp = ui.interact(xf.rect, ui.id().with("photo"), egui::Sense::click());
                    tool(app, ui, &resp, xf);
                });
            });
        }
    }

    fn left_button(pos: egui::Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
    }

    /// The one colour of [`layer_photo`]'s plate: a cool grey, so that its own
    /// neutral and the base layer's finished picture's are far apart.
    const PLATE: [u8; 3] = [116, 122, 138];

    /// [`layer_app`] over a photo that is really on disk, plain [`PLATE`].
    fn layer_photo(tag: &str, kind: VariantKind, recipe: EditRecipe) -> (AutoShadeApp, Scrub) {
        let dir = std::env::temp_dir().join(format!("autoshade-gui-layers-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("_layers.png");
        let plate = image::RgbImage::from_pixel(48, 32, image::Rgb(PLATE));
        plate.save(&photo).unwrap();
        let scrub = Scrub(vec![dir, autoshade::store::develop_dir(&photo)]);
        let mut app = layer_app(Lang::En, kind, recipe);
        let base = Arc::new(image::DynamicImage::ImageRgb8(plate));
        app.src_path = Some(photo);
        app.source_preview = Some(base.clone());
        app.base_preview = Some(base);
        (app, scrub)
    }

    /// A lens blur that is really drawn: everything but the left edge is as far
    /// from its focus as a depth map can say. The map is a file in `dir`.
    fn drawn_blur(dir: &std::path::Path) -> autoshade::render::LensBlur {
        let map = dir.join("_depth.png");
        image::ImageBuffer::<image::Luma<u16>, Vec<u16>>::from_fn(96, 64, |x, _| image::Luma([if x < 4 { u16::MAX } else { 0 }])).save(&map).unwrap();
        autoshade::render::LensBlur { depth_map: map.to_string_lossy().into_owned(), amount: 100.0, range: 0.0, focus: [0.0, 0.5], ..Default::default() }
    }

    /// A point inside the masks of [`two_layers`], where the base's sky mask
    /// recolours the plate.
    const PICK: (f32, f32) = (0.4, 0.45);

    /// The colour of the picture `r` makes of the app's plate at [`PICK`].
    fn developed_at(app: &AutoShadeApp, r: &EditRecipe) -> [f32; 3] {
        let base = app.base_preview.as_ref().unwrap();
        crate::util::sample_5x5_mean(&autoshade::render::develop_preview(base, r), PICK.0, PICK.1).unwrap()
    }

    fn spread(px: [f32; 3]) -> f32 {
        px.iter().fold(f32::MIN, |a, &b| a.max(b)) - px.iter().fold(f32::MAX, |a, &b| a.min(b))
    }

    /// The white-balance eyedropper of a MANUAL layer solves on what that layer
    /// develops, the base layer's finished picture: the spot clicked comes out
    /// grey in the picture the card then shows. (Solved on the photo's own
    /// plate, the base's colours would stay in it.) With the base in focus, or
    /// on a one-layer card, it solves on the plate as it always did. The photo
    /// carries its camera's white, which a manual Temperature is measured from,
    /// and a lens blur, which is drawn after the manual layer and is no part of
    /// what that layer develops.
    ///
    /// MUTATIONS THIS CATCHES: sample the plate in Manual focus
    /// (`white_balance_input` without its focus question), or the whole card
    /// (`self.recipe` for `base_only`: the manual sliders are in it twice);
    /// solve from another white than the card's; leave the blur in.
    #[test]
    fn the_eyedropper_over_the_base_makes_the_spot_grey_in_the_finished_picture() {
        let tool = AutoShadeApp::handle_wb_pick;
        let shot = |r: EditRecipe| EditRecipe { as_shot_k: Some(4300.0), ..r };
        let before = shot(two_layers());
        let (mut app, _scrub) = layer_photo("wb-manual", VariantKind::Fitted, before.clone());
        assert!(spread(developed_at(&app, &before)) > 0.08, "premise: the spot has a cast: {:?}", developed_at(&app, &before));
        app.wb_picking = true;
        click_canvas(&mut app, PICK, tool);
        assert!(!app.wb_picking && app.dirty, "the click landed: {}", app.status);
        let grey = developed_at(&app, &app.recipe);
        assert!(spread(grey) < 0.02, "the spot is grey in the picture the card shows: {grey:?}");
        let unmoved = EditRecipe { temperature_k: None, tint: 0.0, ..app.recipe.clone() };
        assert_eq!(unmoved, before, "only the manual layer's white balance moved");
        let picked = (app.recipe.temperature_k, app.recipe.tint);

        let blurred = EditRecipe { lens_blur: Some(drawn_blur(app.src_path.as_ref().unwrap().parent().unwrap())), ..before.clone() };
        app.recipe = blurred.clone();
        let read = app.white_balance_input().unwrap().to_rgb8();
        let under = |r: &EditRecipe| autoshade::render::develop_preview(app.base_preview.as_ref().unwrap(), &r.base_only()).to_rgb8();
        assert_eq!(read, under(&before), "the picture before the blur");
        assert_ne!(read, under(&blurred), "premise: the blur is drawn");

        let plate = autoshade::render::solve_wb_for(PLATE.map(|v| f32::from(v) / 255.0), &shot(EditRecipe::default()));
        for (what, recipe) in [("base in focus", shot(two_layers_base_focus())), ("one layer", shot(ai_look()))] {
            let (mut app, _scrub) = layer_photo("wb-plate", VariantKind::Fitted, recipe);
            app.wb_picking = true;
            click_canvas(&mut app, PICK, tool);
            let k = app.recipe.temperature_k.expect("the click landed");
            assert!((k - plate.0).abs() < 1.0 && (app.recipe.tint - plate.1).abs() < 0.1, "{what}: solved on the plate");
        }
        assert!((picked.0.unwrap() - plate.0).abs() > 500.0, "premise: the two pictures have two neutrals: {picked:?} {plate:?}");
    }

    /// A range mask is judged, and its colour sampled, on the picture that mask
    /// runs on: a manual mask's keeps the whole base layer under the manual
    /// masks before it; a base mask's is the base's alone, exactly the one-layer
    /// develop's; and the geometry is out of it in every form. Nor is what a
    /// layer's masks do not see yet: the lens blur in any form, and — unless the
    /// mask runs over the finished base — the colour field, the SDR rendition and
    /// the fill layers.
    ///
    /// MUTATIONS THIS CATCHES: cut a clone of the recipe instead of
    /// `before_mask` (the manual layer stays in a base mask's reference), or cut
    /// the base's list in Manual focus; leave one of the four in, or take the
    /// three from under a manual mask.
    #[test]
    fn a_range_reference_is_the_picture_before_its_mask_in_its_own_layer() {
        // What the card draws after its masks, all of it.
        let patch = autoshade::render::PixelLayer { path: "_no-such-fill.png".into(), ..Default::default() };
        let after = |r: EditRecipe| EditRecipe { hdr_edit: true, pixel_layers: vec![patch.clone()], ..r };
        let first = |mut r: EditRecipe| {
            r.masks.truncate(1);
            EditRecipe { crop: None, straighten_deg: 0.0, ..r }
        };
        let base_alone = EditRecipe { manual_layer: None, ..two_layers_base_focus() };
        assert_eq!(base_alone, ai_look(), "premise: the base in focus is the develop it was");
        assert!(base_alone.colour_field.is_some(), "premise: with a colour field");
        let not_yet = |r: EditRecipe| EditRecipe { colour_field: None, ..first(r) };
        let blur_dir = Scrub(vec![std::env::temp_dir().join(format!("autoshade-gui-range-blur-{}", std::process::id()))]);
        std::fs::create_dir_all(&blur_dir.0[0]).unwrap();
        let blur = drawn_blur(&blur_dir.0[0]);
        for (what, recipe, want) in [
            ("one layer", after(ai_look()), not_yet(ai_look())),
            ("the base layer", after(two_layers_base_focus()), not_yet(base_alone)),
            ("the manual layer", after(two_layers()), first(after(two_layers()))),
        ] {
            let recipe = EditRecipe { lens_blur: Some(blur.clone()), ..recipe };
            let (mut app, _scrub) = layer_photo("range", VariantKind::Fitted, EditRecipe { straighten_deg: 1.0, ..recipe });
            assert_eq!(app.range_reference_recipe(1), want, "{what}: the masks before it, on what it runs on");
            // The colour sampler reads that very picture.
            app.recipe.straighten_deg = 0.0;
            app.recipe.masks[1].range = Some(RangeMask::Color { r: 0.5, g: 0.5, b: 0.5, amount: 0.5, px: 0.5, py: 0.5 });
            app.range_picking = Some(1);
            let seen = developed_at(&app, &want);
            click_canvas(&mut app, PICK, AutoShadeApp::handle_range_pick);
            assert_eq!(app.range_picking, None, "{what}: the click landed");
            let Some(RangeMask::Color { r, g, b, .. }) = app.recipe.masks[1].range else { panic!("{what}: the range is gone") };
            for (got, want) in [r, g, b].into_iter().zip(seen) {
                assert!((got - want).abs() < 0.01, "{what}: sampled {:?}, the picture is {seen:?}", [r, g, b]);
            }
        }
    }

    /// The number a slider of the develop column shows, and the two ends of its
    /// rail, by the slider's name.
    fn slider_at(items: &[(String, String, egui::Rect)], name: &str) -> (f32, [egui::Pos2; 2]) {
        let label = items.iter().find(|(_, t, _)| t == name).unwrap_or_else(|| panic!("{name:?} is not drawn: {items:?}")).2;
        let (value, rect) = items
            .iter()
            .filter(|(_, _, r)| (r.center().y - label.center().y).abs() < 5.0 && r.left() > label.right())
            .find_map(|(_, t, r)| t.parse::<f32>().ok().map(|v| (v, *r)))
            .unwrap_or_else(|| panic!("{name:?} shows no number: {items:?}"));
        let rail = label.center().y + SLIDER_LINE_H;
        (value, [egui::pos2(label.left() + 1.0, rail), egui::pos2(rect.right() - 1.0, rail)])
    }

    /// Over a RAW, Sharpening shows and writes the default of the picture its
    /// layer develops. The base layer develops the RAW: 40, and a drag to 0 is a
    /// real, stated 0. The manual layer develops a finished picture: 0, a drag
    /// away and back leaves the layer untouched, and nothing is stated for it.
    ///
    /// MUTATION THIS CATCHES: ask `source_is_raw` in `dev_detail` (the manual
    /// layer shows a 40 nothing renders, and 0 becomes a stated edit).
    #[test]
    fn sharpening_shows_and_writes_the_default_of_the_picture_its_layer_develops() {
        let name = tr(Lang::En, "Sharpening");
        let mut over = ai_look();
        over.push_down();
        for (what, recipe, shown) in [("one layer", ai_look(), 40.0), ("manual", over.clone(), 0.0)] {
            let mut app = layer_app(Lang::En, VariantKind::Fitted, recipe);
            app.src_path = Some(PathBuf::from("D:/library/_layers.ARW"));
            assert!(app.source_is_raw(), "premise");
            let (ctx, mut frame) = (egui::Context::default(), 0);
            crate::theme::install_fonts(&ctx);
            click_develop(&ctx, &mut app, &mut frame, tr(Lang::En, "Detail"));
            develop_events(&ctx, &mut app, &mut frame, Vec::new());
            let read = |app: &mut AutoShadeApp, frame: &mut usize| slider_at(&develop_events(&ctx, app, frame, Vec::new()), name);
            assert_eq!(read(&mut app, &mut frame).0, shown, "{what}: the default it shows");
            // Along the rail to its far end, and back to 0.
            for (end, value) in [(1, 150.0), (0, 0.0)] {
                let pos = read(&mut app, &mut frame).1[end];
                for events in [vec![egui::Event::PointerMoved(pos), left_button(pos, true)], vec![left_button(pos, false)]] {
                    develop_events(&ctx, &mut app, &mut frame, events);
                }
                assert_eq!((app.recipe.sharpening, read(&mut app, &mut frame).0), (value, value), "{what}");
            }
            if what == "manual" {
                assert_eq!(app.recipe, over, "there and back is no edit");
                assert!(app.recipe.manual_is_neutral());
            } else {
                assert_eq!(app.recipe.explicit_zero, ["sharpening"], "{what}: a 0 on a RAW is a stated one");
                app.recipe.push_down();
                app.recipe.rotate_layers();
                assert_eq!(read(&mut app, &mut frame).0, 0.0, "the base in focus shows its own 0");
                app.recipe.clear_resolved("sharpening");
                assert_eq!(read(&mut app, &mut frame).0, 40.0, "and the RAW's default when nothing is stated");
            }
        }
    }

    /// Opening every section of every panel and touching nothing writes
    /// nothing: a manual layer nobody has touched stays the default recipe, so
    /// the card is not unsaved and its .xmp export has no manual layer to
    /// report as lost.
    ///
    /// MUTATION THIS CATCHES: any default written while it is drawn
    /// (`set_resolved` outside the slider's `changed`).
    #[test]
    fn opening_every_panel_leaves_an_untouched_manual_layer_neutral() {
        let mut recipe = ai_look();
        recipe.push_down();
        for mode in Mode::ALL {
            let mut app = layer_app(Lang::En, VariantKind::Fitted, recipe.clone());
            app.src_path = Some(PathBuf::from("D:/library/_layers.ARW"));
            app.mode = mode;
            let (items, _) = settled_controls(&mut app, 320.0);
            if mode == Mode::Landscape {
                for text in [tr(Lang::En, "Exposure"), tr(Lang::En, "Shadow split"), tr(Lang::En, "Sharpening"), tr(Lang::En, "Noise detail")] {
                    assert!(items.iter().any(|(_, t, _)| t == text), "premise: the sections are open: {text:?}");
                }
            }
            assert_eq!(app.recipe, recipe, "{mode:?}");
            assert!(app.recipe.manual_is_neutral(), "{mode:?}");
            assert_eq!(says_unsaved(&app), NOTHING, "{mode:?}");
        }
    }

    /// The colour field is part of the base look: its row, and its share of the
    /// section's ●, are there on a one-layer card and with the base layer in
    /// focus, and not over the manual layer, which it is not part of.
    ///
    /// MUTATION THIS CATCHES: draw the row wherever there is a field, or keep
    /// the field in `masks_section_active` in Manual focus (a ● over a list with
    /// nothing in it).
    #[test]
    fn the_colour_field_row_belongs_to_the_base_look() {
        for lang in [Lang::En, Lang::Zh] {
            let row = format!("▦ {} · {}", tr(lang, "Colour field"), tr(lang, "engine-only"));
            let look = EditRecipe { masks: Vec::new(), ..ai_look() };
            let mut over = look.clone();
            over.push_down();
            let mut under = over.clone();
            under.rotate_layers();
            for (what, recipe, there) in [("one layer", look, true), ("base", under, true), ("manual", over, false)] {
                let mut app = layer_app(lang, VariantKind::Fitted, recipe);
                let drawn = settled_controls(&mut app, 320.0).0.iter().any(|(_, t, _)| *t == row);
                assert_eq!(drawn, there, "{lang:?}, {what}");
                assert_eq!(app.masks_section_active(), there, "{lang:?}, {what}: the section's ●");
                assert!(app.recipe.colour_field.is_some(), "the card keeps it");
            }
        }
    }

    /// The alphas and the raster [`both_layers_runner`] hands out.
    const CUT: [&str; 3] = ["base-sky.png", "manual-sky.png", "face.png"];

    /// The library's resolve step over both layers (`segment::resolve_ai_masks`,
    /// `face::resolve_face_masks`): every sky gets its alpha, the first face
    /// intent finds no colour and is taken out, the second gets its raster.
    fn both_layers_runner(
        _photo: &std::path::Path,
        _pixels: &std::path::Path,
        r: &mut EditRecipe,
    ) -> autoshade::pipeline::DevelopMasks {
        for m in r.all_masks_mut() {
            if let MaskGeometry::AiMask { raster, ref_x, .. } = &mut m.mask {
                *raster = Some(CUT[usize::from(*ref_x > 0.6)].into());
            }
        }
        let mut seen = 0;
        for list in r.mask_lists_mut().into_iter().flatten() {
            list.retain_mut(|m| {
                if !autoshade::face::is_face_intent(m) {
                    return true;
                }
                seen += 1;
                m.mask = MaskGeometry::Bitmap { path: CUT[2].into() };
                seen > 1
            });
        }
        autoshade::pipeline::DevelopMasks {
            ai: autoshade::segment::AiMaskResolution { resolved: 2, ..Default::default() },
            faces: autoshade::face::FaceMaskResolution { resolved: 1, ..Default::default() },
        }
    }

    /// [`two_layers`] with masks still to be cut in both: a sky and, last in the
    /// base, a face intent; the same intent first in the manual layer, and
    /// another sky.
    fn uncut_layers() -> EditRecipe {
        let mut other_sky = lightroom_sky();
        if let MaskGeometry::AiMask { ref_x, .. } = &mut other_sky.mask {
            *ref_x = 0.7;
        }
        let mut r = two_layers();
        r.base_layer.as_mut().unwrap().masks = vec![named_radial("Land", -0.2), lightroom_sky(), face_intent()];
        r.masks = vec![face_intent(), other_sky, named_radial("Mine", 0.5)];
        r
    }

    /// Both layers' masks still to be cut are counted, whichever is in focus,
    /// so a card whose open layer has none still starts the job; and what the
    /// job made lands in the live develop, the saved mark, the committed step
    /// and every undo and redo step, though they are held with DIFFERENT layers
    /// in focus — each mask in its own layer, so the card stays saved and an
    /// undo does not take a mask's pixels away.
    ///
    /// MUTATION THIS CATCHES: walk `.masks` alone in `geometries`,
    /// `unresolved_develop_masks`, `fill_face_intents` or `fill_ai_rasters`; read
    /// `face_outcomes` across the two layers as one list (the base's dropped
    /// face takes the manual layer's for its answer).
    #[test]
    fn masks_cut_for_both_layers_land_in_every_copy_whatever_its_focus() {
        let manual_focus = uncut_layers();
        let mut base_focus = manual_focus.clone();
        base_focus.rotate_layers();
        for r in [&manual_focus, &base_focus] {
            let counted = (crate::persist::unresolved_ai_masks(r), crate::persist::unresolved_develop_masks(r));
            assert_eq!(counted, (2, 4), "{:?}", r.layer_focus());
        }
        let mut cut = manual_focus.clone();
        both_layers_runner(std::path::Path::new(""), std::path::Path::new(""), &mut cut);
        let rasters: Vec<Option<&str>> = cut
            .all_masks()
            .map(|m| autoshade::render::geometry_raster_path(&m.mask))
            .collect();
        assert_eq!(rasters, [None, Some(CUT[0]), Some(CUT[2]), Some(CUT[1]), None], "premise: what the job makes");

        for (live, kept) in [(&manual_focus, &base_focus), (&base_focus, &manual_focus)] {
            let step = |r: &EditRecipe, contrast: f32| UndoStep {
                recipe: EditRecipe { contrast, ..r.clone() },
                base: None,
                origin: None,
                keep_skin: None,
            };
            let mut app = layer_app(Lang::En, VariantKind::Fitted, live.clone());
            app.ai_mask_stub = Some(both_layers_runner);
            app.saved_recipe = kept.clone();
            app.variants[1].recipe = kept.clone();
            app.committed = step(live, live.contrast);
            app.undo_stack = vec![step(live, 1.0), step(kept, 2.0)];
            app.redo_stack = vec![step(kept, 3.0)];
            app.start_ai_mask_resolve(Lang::En);
            assert!(app.busy, "premise: the job started");
            let ctx = egui::Context::default();
            let start = Instant::now();
            while app.busy {
                assert!(start.elapsed() < Duration::from_secs(30), "never landed: {}", app.status);
                std::thread::sleep(Duration::from_millis(5));
                app.poll_workers(&ctx);
            }
            let form = live.layer_focus();
            assert_eq!(app.recipe.layer_focus(), form, "the layer in focus stays");
            assert!(app.recipe.same_develop(&cut), "{form:?}: the open card");
            let copies = [("saved", &app.saved_recipe), ("card", &app.variants[1].recipe), ("committed", &app.committed.recipe)];
            for (what, r) in copies {
                assert!(r.same_develop(&cut), "{form:?}: the {what} copy");
            }
            let masks = |r: &EditRecipe| r.all_masks().cloned().collect::<Vec<_>>();
            for s in app.undo_stack.iter().chain(&app.redo_stack) {
                assert_eq!(masks(&s.recipe), masks(&cut), "{form:?}: a history step");
            }
            assert_eq!(app.saved_recipe.layer_focus(), kept.layer_focus(), "each copy keeps its own focus");
            assert!(!app.unsaved_marker_dirty(), "{form:?}: a mask's pixels are not an edit");
        }

        // Only the layer NOT in focus has one: the job starts all the same.
        let mut nested = two_layers();
        nested.base_layer.as_mut().unwrap().masks.push(lightroom_sky());
        let mut app = layer_app(Lang::En, VariantKind::Fitted, nested);
        app.ai_mask_stub = Some(both_layers_runner);
        app.start_ai_mask_resolve(Lang::En);
        assert!(app.busy, "a mask of the base layer is cut too");
    }

    /// One .xmp, one number: the photo's open path and the window's Import
    /// action (`pipeline::import_xmp_onto`) count the same masks of a two-layer
    /// develop — the base layer's, the ones the `crs:` settings describe —
    /// whichever layer was in focus when it was written.
    ///
    /// MUTATION THIS CATCHES: count `all_masks` in `read_saved_develop_locked`.
    #[test]
    fn the_open_path_and_the_import_count_the_same_masks_of_one_xmp() {
        let mut manual_focus = two_layers();
        manual_focus.masks.push(named_radial("Mine 3", 0.1));
        let mut base_focus = manual_focus.clone();
        base_focus.rotate_layers();
        for recipe in [manual_focus, base_focus] {
            let (app, _scrub) = layer_photo("count", VariantKind::Fitted, recipe.clone());
            let photo = app.src_path.clone().unwrap();
            let text = autoshade::xmp::recipe_to_xmp(&recipe);
            let at = autoshade::pipeline::xmp_target(&photo);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(&at, &text).unwrap();
            let opened = crate::persist::read_saved_develop(&photo);
            let SavedDevelop::Restored(back, _) = &opened.saved else { panic!("the .xmp was not read") };
            assert_eq!(back.layer_focus(), LayerFocus::Base, "premise: both layers came back");
            let imported = autoshade::pipeline::import_xmp_onto(&photo, &text, &Default::default(), autoshade::diag::silent());
            assert_eq!((opened.imported_masks, imported.imported_masks), (2, 2), "{:?}", recipe.layer_focus());
        }
    }

    /// The Portraits panel over two layers. Its sliders write the layer in
    /// focus; where the face and the person are is about the photo, so the heal
    /// and the blur find them in either layer; a group whose masks are in the
    /// other layer says so instead of "find them first"; and the switch "Keep
    /// skin natural" is about the picture: its count and its hold are both
    /// layers', in either focus.
    ///
    /// MUTATION THIS CATCHES: read only the top level in `face_raster`,
    /// `subject_raster` or `after_portrait_depth`; clear only the layer in focus
    /// when no face is found; drop the other-layer answer
    /// from `portrait_face_gate` or from the background group, or name the
    /// layer in focus in it.
    #[test]
    fn the_portraits_panel_knows_the_people_found_in_the_other_layer() {
        use crate::panels::portrait::{face_raster, set_soften, skin_target, subject_raster};
        for lang in [Lang::En, Lang::Zh] {
            let elsewhere = tr(lang, "The people were found on the base layer: switch to it to adjust them, or find them again here.");
            let over_it = tr(lang, "The people were found on the manual layer: switch to it to adjust them, or find them again here.");
            let first = tr(lang, "Find the people and faces first (the first group).");
            let mut app = portrait_app(lang, true);
            app.active = 0;
            app.recipe.push_down();
            app.reset_history();
            assert_eq!(app.portrait_face_gate(lang), Some(elsewhere));
            let texts = portrait_panel_texts(&mut app);
            assert_eq!(texts.iter().filter(|t| *t == elsewhere).count(), 3, "{lang:?}: skin, eyes, background: {texts:?}");
            assert!(!texts.iter().any(|t| t == first), "{lang:?}");
            assert_eq!(face_raster(&app.recipe), Some(PathBuf::from("mask-face.png")), "the heal has its face");
            assert_eq!(subject_raster(&app.recipe).as_deref(), Some("mask-subject.png"), "the blur has its person");
            assert!(app.set_keep_person_sharp(true));
            app.portrait.blur_from_panel = true;
            app.after_portrait_depth();
            assert_eq!(app.recipe.lens_blur.as_ref().unwrap().focus, [0.4, 0.3], "and the face to focus on");

            // The other layer's masks, by a switch: the groups work there. (And
            // people found on the manual layer are said to be on that one.)
            assert!(app.switch_layer());
            assert_eq!(app.portrait_face_gate(lang), None);
            let kept = app.recipe.clone();
            app.recipe.manual_layer.as_mut().unwrap().masks = std::mem::take(&mut app.recipe.masks);
            assert_eq!(app.portrait_face_gate(lang), Some(over_it), "{lang:?}");
            app.recipe = kept;

            // Masks of its own: each layer's sliders write that layer's.
            assert!(app.switch_layer());
            app.recipe.masks.extend(found_masks());
            assert_eq!(app.portrait_face_gate(lang), None);
            set_soften(skin_target(&mut app.recipe).unwrap(), 30.0);
            let is_skin = |m: &autoshade::recipe::LocalAdjustment| m.role == autoshade::recipe::MaskRole::Skin;
            let soft: Vec<f32> = app.recipe.all_masks().filter(|m| is_skin(m)).map(|m| m.texture).collect();
            assert_eq!(soft, [0.0, -30.0], "the layer in focus alone");

            // The switch: counted and held in both layers, in either focus.
            for _ in 0..2 {
                app.set_keep_skin(false);
                app.recipe.all_masks_mut().filter(|m| is_skin(m)).for_each(|m| m.saturation = 60.0);
                app.set_keep_skin(true);
                assert_eq!(app.status, trf(lang, "Skin kept natural: {n} values brought back within the limits", &[("n", "2")]));
                assert_eq!(autoshade::face::skin_values_beyond(&app.recipe), 0);
                assert!(app.switch_layer());
            }
        }
        // A search that finds no face takes the face's masks off BOTH layers and
        // says so: a face mask left on the other one would keep changing the
        // picture, and the panel would point the user at it.
        for base_focus in [false, true] {
            let mut app = portrait_app(Lang::En, true);
            app.recipe.push_down();
            app.recipe.masks.extend(found_masks());
            if base_focus {
                app.recipe.rotate_layers();
            }
            let photo = app.src_path.clone().unwrap();
            let faces = [autoshade::recipe::MaskRole::Face, autoshade::recipe::MaskRole::Eyes, autoshade::recipe::MaskRole::Skin];
            let left = |app: &AutoShadeApp| app.recipe.mask_lists().map(|l| (l.len(), l.iter().filter(|m| faces.contains(&m.role)).count()));
            let before = left(&app);
            assert!(before.iter().all(|(_, n)| *n > 0), "premise: a face on both layers: {before:?}");
            app.on_portrait_found(Lang::En, crate::panels::portrait::PortraitFind { photo, subject: Err("not asked".into()), faces: Ok(None) });
            assert_eq!(left(&app), before.map(|(all, n)| (all - n, 0)), "base in focus {base_focus}: the other masks stay");
            assert_eq!(app.portrait_face_gate(Lang::En), Some("No face found in this photo"), "base in focus {base_focus}");
        }
        // Nobody was looked for, in either layer: that is still what is said.
        let mut none = portrait_app(Lang::En, false);
        none.recipe.push_down();
        assert_eq!(none.portrait_face_gate(Lang::En), Some("Find the people and faces first (the first group)."));
    }

    /// Normal's 「back to the one-click result」 puts the look's four values
    /// back on the sliders the look landed on. Over a manual layer those
    /// sliders are another layer's: the look is underneath, whole, and the
    /// button must not lay it on top a second time.
    ///
    /// MUTATION THIS CATCHES: offer it in Manual focus.
    #[test]
    fn the_one_click_result_is_not_put_on_top_of_itself() {
        use crate::panels::normal::FineTune;
        let look = EditRecipe { exposure_ev: 1.0, contrast: 12.0, saturation: 9.0, ..Default::default() };
        let mut over = look.clone();
        over.push_down();
        let mut under = over.clone();
        under.rotate_layers();
        under.contrast = 40.0;
        let moved = EditRecipe { contrast: 40.0, ..look.clone() };
        let label = tr(Lang::En, "Back to the one-click result");
        for (what, recipe, back) in [("one layer", moved, true), ("base", under, true), ("manual", over, false)] {
            let mut app = layer_app(Lang::En, VariantKind::Original, recipe.clone());
            app.mode = Mode::Normal;
            app.normal.key_present = Some(true);
            app.normal.result = Some((app.src_path.clone().unwrap(), FineTune::of(&look)));
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
            let frame = |app: &mut AutoShadeApp, i: usize, events: Vec<egui::Event>| {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 4000.0))),
                    time: Some(i as f64 / 2.0),
                    events,
                    ..Default::default()
                };
                let mut panel = egui::Rect::NOTHING;
                let out = ctx.run(input, |ctx| {
                    panel = egui::SidePanel::left("normal").exact_width(320.0).show(ctx, |ui| app.normal_panel(ui)).response.rect;
                });
                probe_items(&out.shapes, panel, None)
            };
            frame(&mut app, 0, Vec::new());
            let items = frame(&mut app, 1, Vec::new());
            let pos = items.iter().find(|(_, t, _)| t == label).unwrap_or_else(|| panic!("{label:?} is not drawn: {items:?}")).2.center();
            frame(&mut app, 2, vec![egui::Event::PointerMoved(pos), left_button(pos, true)]);
            frame(&mut app, 3, vec![left_button(pos, false)]);
            if back {
                assert_eq!(FineTune::of(&app.recipe), FineTune::of(&look), "{what}: the look's own values are back");
            } else {
                assert_eq!(app.recipe, recipe, "{what}: nothing is laid over the look");
            }
        }
    }

    /// Normal draws no layer row, so its sliders are the manual layer's. A card
    /// left on its base cannot be turned while a job runs, and for as long its
    /// fine-tune sliders are off: a click on the rail changes nothing. With the
    /// manual layer in focus, or no job, the same click moves the slider. The
    /// Workshop, the other mode without a row, starts no step while a job runs.
    ///
    /// MUTATION THIS CATCHES: draw the fine-tune group enabled whatever
    /// `held_on_the_base` says, or ask it of `busy` alone.
    #[test]
    fn normals_sliders_never_move_the_base_layer() {
        use autoshade::workshop::{SetValue, Step};
        for (what, recipe, busy, moves) in [
            ("base, a job running", two_layers_base_focus(), true, false),
            ("manual, a job running", two_layers(), true, true),
            ("one layer, a job running", ai_look(), true, true),
            ("base, nothing running", two_layers_base_focus(), false, true),
        ] {
            let mut app = layer_app(Lang::En, VariantKind::Fitted, recipe.clone());
            app.mode = Mode::Normal;
            app.normal.key_present = Some(true);
            app.busy = busy;
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
            let frame = |app: &mut AutoShadeApp, i: usize, events: Vec<egui::Event>| {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 4000.0))),
                    time: Some(i as f64 / 2.0),
                    events,
                    ..Default::default()
                };
                let mut panel = egui::Rect::NOTHING;
                let out = ctx.run(input, |ctx| {
                    panel = egui::SidePanel::left("normal").exact_width(320.0).show(ctx, |ui| app.normal_panel(ui)).response.rect;
                });
                probe_items(&out.shapes, panel, None)
            };
            frame(&mut app, 0, Vec::new());
            let items = frame(&mut app, 1, Vec::new());
            let pos = slider_at(&items, tr(Lang::En, "Contrast")).1[1];
            frame(&mut app, 2, vec![egui::Event::PointerMoved(pos), left_button(pos, true)]);
            frame(&mut app, 3, vec![left_button(pos, false)]);
            if moves {
                assert_eq!(app.recipe, EditRecipe { contrast: 100.0, ..recipe }, "{what}: the slider of the layer in focus");
            } else {
                assert_eq!(app.recipe, recipe, "{what}: the AI's look is not moved");
                app.mode = Mode::Workshop;
                let step = Step::Set { values: vec![SetValue { control: "sharpening".into(), value: 33.0 }] };
                let crate::panels::workshop_steps::Started::Now(o) = app.ws_start(&step, None) else { panic!("refused at once") };
                assert!(!o.ok, "{what}: no step either");
                assert_eq!(app.recipe, recipe, "{what}");
            }
        }
    }

    /// The Workshop's `set` of Sharpening means what the slider beside it would
    /// show: over a RAW's own develop a 0 is a stated 0 (a bare one renders at
    /// 40), and in the manual layer, which develops a finished picture, it is no
    /// value at all. There the picture still has the sharpening the base layer
    /// gives it, and the step says so in the sliders' words, with the base
    /// layer's own number; a card with one develop says nothing of the kind.
    ///
    /// MUTATIONS THIS CATCHES: write the bare number in the window's `set`, or
    /// ask `source_is_raw` instead of `layer_source_is_raw`; leave the base
    /// layer's sentence out, or say it on every card.
    #[test]
    fn a_workshop_set_of_no_sharpening_is_what_the_slider_would_write() {
        use autoshade::workshop::{SetValue, Step};
        let mut over = ai_look();
        over.push_down();
        let cards = |lang| [(lang, "one layer", ai_look(), 1), (lang, "the manual layer", over.clone(), 0)];
        for (lang, what, recipe, stated) in [Lang::En, Lang::Zh].into_iter().flat_map(cards) {
            let mut app = layer_app(lang, VariantKind::Fitted, recipe);
            app.src_path = Some(PathBuf::from("D:/library/_layers.ARW"));
            assert!(app.source_is_raw(), "premise");
            let step = Step::Set { values: vec![SetValue { control: "sharpening".into(), value: 0.0 }] };
            let crate::panels::workshop_steps::Started::Now(o) = app.ws_start(&step, None) else { panic!("a set is done at once") };
            assert!(o.ok, "{what}");
            assert_eq!((app.recipe.sharpening, app.recipe.explicit_zero.len()), (0.0, stated), "{what}");
            assert_eq!(app.recipe.capture_sharpening(app.layer_source_is_raw()), 0.0, "{what}: what the layer's slider shows");
            let said: Vec<String> = o.caveats.iter().map(|n| crate::panels::workshop_steps::note_text(lang, n)).collect();
            let held = trf(lang, "{control} ({value})", &[("control", tr(lang, "Sharpening")), ("value", "40")]);
            let line = trf(
                lang,
                "The base layer keeps its own {what}: the Workshop adjusts the manual layer. Change that on the base layer, in the app's Landscape or Portraits mode.",
                &[("what", &held)],
            );
            let want = if what == "one layer" { Vec::new() } else { vec![line] };
            assert_eq!(said, want, "{lang:?}, {what}");
        }
    }

    /// Several steps of one reply run in one frame, and an undo among them can
    /// bring back a develop that was left with its base in focus: the step after
    /// it still writes the manual layer.
    ///
    /// MUTATION THIS CATCHES: drop `keep_the_manual_layer_in_focus` from the
    /// Workshop's step loop, which the once-a-frame call does not cover.
    #[test]
    fn a_set_after_an_undo_in_one_reply_writes_the_manual_layer() {
        let steps = serde_json::json!([
            {"step": "undo", "n": 1},
            {"step": "set", "values": [{"control": "sharpening", "value": 33}]}
        ]);
        let stub = ws_stub(vec![ws_reply("Back, and sharper.", steps)], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("undo-then-set", Lang::En, &stub.url);
        app.recipe = two_layers_base_focus();
        app.commit_now();
        app.recipe = EditRecipe { contrast: 55.0, ..two_layers() };
        app.commit_now();
        assert_eq!(app.undo_stack.last().unwrap().recipe.layer_focus(), LayerFocus::Base, "premise: the undo lands on the base");
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "go back one step, and sharpen it");
        stub.join();
        assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Done", "step:Done", "workshop"], "{:?}", app.workshop.view.lines);
        assert_eq!(app.recipe, EditRecipe { sharpening: 33.0, ..two_layers() }, "the base layer is as it was");
    }

    /// The Workshop on a two-layer card: `set` writes the manual layer and keeps
    /// the base, whichever the card was left on; and `reset` is what its
    /// planner and its line say, the photo as it opened — BOTH layers, in one
    /// undo step, the way it took a one-layer card's whole look off. (There is
    /// no layer to name in a chat, and no switch in this mode.)
    ///
    /// MUTATION THIS CATCHES: the toolbar's `reset_develop` for the step (an
    /// empty manual layer is cleared, and the AI's look and the fill stay).
    #[test]
    fn a_workshop_reset_goes_back_to_the_photo_as_it_opened() {
        for lang in [Lang::En, Lang::Zh] {
            for (what, recipe) in [("manual", two_layers()), ("base", two_layers_base_focus()), ("one", ai_look())] {
                let steps = serde_json::json!([
                    {"step": "set", "values": [{"control": "sharpening", "value": 33}]},
                    {"step": "reset"}
                ]);
                let stub = ws_stub(vec![ws_reply("Starting over.", steps)], |_| {});
                let (mut app, ctx, _scrub) = ws_photo_app(&format!("layer-reset-{what}-{lang:?}"), lang, &stub.url);
                let opened = app.recipe.clone();
                app.recipe = recipe.clone();
                app.commit_now();
                let mut frame = 0;
                ws_say(&ctx, &mut app, &mut frame, "start over");
                stub.join();
                let lines = &app.workshop.view.lines;
                let steps: Vec<&str> =
                    lines.iter().filter_map(|l| if let Line::Step { text, .. } = l { Some(text.as_str()) } else { None }).collect();
                assert_eq!(steps.last(), Some(&tr(lang, "Go back to the photo as it opened")), "{lang:?}, {what}: {steps:?}");
                assert!(ws_last_text(&app).contains(tr(lang, "Back to the photograph as it opened.")), "{lang:?}, {what}: {}", ws_last_text(&app));
                assert_eq!(app.recipe, opened, "{lang:?}, {what}: the whole look is off, and the photo is as it opened");
                let mut set = if what == "one" { ai_look() } else { two_layers() };
                set.sharpening = 33.0;
                assert_eq!(app.undo_stack.last().expect("the reset is a step of its own").recipe, set, "{what}: the set wrote the manual layer alone");
                app.undo(&ctx);
                assert_eq!(app.recipe, set, "{what}: one undo brings it back");
            }
        }
    }

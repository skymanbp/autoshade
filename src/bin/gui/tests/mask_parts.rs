// One part of the GUI's tests (src/bin/gui/tests.rs includes it): a mask's
// parts (base shape + components) as one list whose selected part the
// geometry controls act on (2026-12-19).

    /// A radial on box `(l, t, r, b)` at `angle`, feather `f`.
    fn part_radial(l: f32, t: f32, r: f32, b: f32, f: f32, angle: f32) -> MaskGeometry {
        MaskGeometry::Radial {
            top: t, left: l, bottom: b, right: r, feather: f, roundness: 0.0, flipped: false, angle,
            midpoint: 50.0, mask_version: 2,
        }
    }

    /// One frame of the mask section alone (`dev_masks`) in a 320-point
    /// column on a tall screen, with `events`; what it drew and the column's
    /// rect. Not the whole controls column: that one needs egui's
    /// show-everything hook to open its folds, and the hook also pops every
    /// tooltip on top of the rows a click is aimed at.
    fn controls_events(
        ctx: &egui::Context,
        app: &mut AutoShadeApp,
        frame: usize,
        events: Vec<egui::Event>,
    ) -> (Vec<(String, String, egui::Rect)>, egui::Rect) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 16_000.0))),
            // Half a second a frame: every fold animation has ended by the next.
            time: Some(frame as f64 / 2.0),
            events,
            ..Default::default()
        };
        let mut panel = egui::Rect::NOTHING;
        let out = ctx.run(input, |ctx| {
            panel = egui::SidePanel::left("mask_parts")
                .exact_width(320.0)
                .show(ctx, |ui| {
                    app.dev_masks(ui);
                })
                .response
                .rect;
        });
        (probe_items(&out.shapes, panel, None), panel)
    }

    /// Click `button` on the first drawn text that `text` is the start of:
    /// press on one frame, release on the next, then one frame to settle.
    fn click_text(ctx: &egui::Context, app: &mut AutoShadeApp, frame: &mut usize, text: &str, button: egui::PointerButton) {
        let (items, _) = controls_events(ctx, app, *frame, Vec::new());
        *frame += 1;
        let at = items
            .iter()
            .find(|(_, t, _)| t.starts_with(text))
            .unwrap_or_else(|| panic!("{text:?} is not drawn: {:?}", items.iter().map(|i| &i.1).collect::<Vec<_>>()))
            .2
            .center();
        let ev = |pressed| egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE };
        for events in [vec![egui::Event::PointerMoved(at), ev(true)], vec![ev(false)], Vec::new()] {
            controls_events(ctx, app, *frame, events);
            *frame += 1;
        }
    }

    fn feather_angle(g: &MaskGeometry) -> (f32, f32) {
        let MaskGeometry::Radial { feather, angle, .. } = g else { panic!("a radial: {g:?}") };
        (*feather, *angle)
    }

    /// User report 2026-12-19: after Add / Subtract / Intersect a shape could
    /// not be changed — Edge feather, Angle and Flip always moved the BASE.
    /// With a component selected they move that component and leave the base
    /// alone; selecting part 1 points them back at the base. (A right-click
    /// on a slider's name resets it to its default: the one input a headless
    /// frame can aim without knowing the rail's pixels.)
    ///
    /// MUTATION THIS CATCHES: the radial controls reading
    /// `self.recipe.masks[i].mask` again — the component keeps 0.9 / 33°.
    #[test]
    fn the_geometry_controls_change_the_selected_part() {
        let lang = crate::i18n::Lang::En;
        let mut app = app_with_every_button(lang);
        app.recipe.masks = vec![autoshade::recipe::LocalAdjustment {
            mask: part_radial(0.1, 0.1, 0.5, 0.5, 0.2, 12.0),
            components: vec![autoshade::recipe::MaskComponent {
                geometry: part_radial(0.4, 0.4, 0.9, 0.8, 0.9, 33.0),
                mode: autoshade::recipe::MaskCombine::Subtract,
                inverted: false,
            }],
            name: "parts".into(),
            ..Default::default()
        }];
        app.sel_mask = Some(0);
        app.sel_component = Some(0);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut frame = 0;
        // The section opens the way a user opens it: its header.
        click_text(&ctx, &mut app, &mut frame, "Local Masks", egui::PointerButton::Primary);
        click_text(&ctx, &mut app, &mut frame, tr(lang, "Edge feather"), egui::PointerButton::Secondary);
        click_text(&ctx, &mut app, &mut frame, tr(lang, "Angle"), egui::PointerButton::Secondary);
        let m = &app.recipe.masks[0];
        assert_eq!(feather_angle(&m.components[0].geometry), (0.5, 0.0), "the selected component took both resets");
        assert_eq!(feather_angle(&m.mask), (0.2, 12.0), "the base is untouched");
        // Part 1 in the list selects the base, and the same controls follow.
        click_text(&ctx, &mut app, &mut frame, &format!("1  {}", tr(lang, "Radial")), egui::PointerButton::Primary);
        assert_eq!(app.sel_component, None, "part 1 is the base");
        click_text(&ctx, &mut app, &mut frame, tr(lang, "Edge feather"), egui::PointerButton::Secondary);
        assert_eq!(feather_angle(&app.recipe.masks[0].mask), (0.5, 12.0), "now the base takes it");
    }

    /// Deleting the BASE promotes the first component, and the promoted shape
    /// covers exactly what it covered as a component — its `inverted` moved
    /// into a radial's `flipped` — measured on the engine's own coverage.
    /// The rest of the parts keep their order and modes, and the selection
    /// follows them.
    #[test]
    fn deleting_the_base_promotes_the_first_part_with_its_coverage() {
        use autoshade::recipe::{LocalAdjustment, MaskCombine, MaskComponent};
        let first = MaskComponent { geometry: part_radial(0.2, 0.3, 0.7, 0.8, 0.4, 25.0), mode: MaskCombine::Subtract, inverted: true };
        let second = MaskComponent {
            geometry: MaskGeometry::Linear { zero_x: 0.0, zero_y: 0.2, full_x: 0.0, full_y: 0.7 },
            mode: MaskCombine::Intersect,
            inverted: false,
        };
        let m = LocalAdjustment {
            mask: MaskGeometry::Linear { zero_x: 0.1, zero_y: 0.0, full_x: 0.9, full_y: 0.0 },
            components: vec![first.clone(), second.clone()],
            ..Default::default()
        };
        let reference = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(150, 100, image::Rgb([128, 128, 128])));
        let cover = |m: &LocalAdjustment| {
            autoshade::render::mask_coverage(m, &reference, autoshade::render::MaskFrame::AsRendered).into_raw()
        };
        // The component on its own: its geometry, its own inversion.
        let as_component = cover(&LocalAdjustment { mask: first.geometry.clone(), inverted: first.inverted, ..Default::default() });
        let mut app = AutoShadeApp::default();
        app.recipe.masks = vec![m];
        app.sel_mask = Some(0);
        app.sel_component = Some(1);
        assert!(app.delete_mask_part(0, None), "a radial's inversion is expressible on the base");
        let after = &app.recipe.masks[0];
        assert_eq!(cover(&LocalAdjustment { mask: after.mask.clone(), ..Default::default() }), as_component, "the promoted shape covers what it covered");
        assert!(as_component.iter().any(|&v| v > 0) && as_component.contains(&0), "premise: a partial coverage");
        assert_eq!(after.components, vec![second], "the rest keep their order and mode");
        assert_eq!(app.sel_component, Some(0), "the selected part is still the same shape");
    }

    /// The base cannot be deleted when the next shape's inversion has nowhere
    /// to go: a linear has no inversion bit of its own, and an inverted brush
    /// or AI part is refused too (a missing raster is skipped as a part but
    /// silences a whole mask as its base). Nothing changes, and the reason is
    /// a plain sentence with both languages.
    #[test]
    fn a_base_whose_next_part_cannot_carry_its_inversion_is_not_deleted() {
        use autoshade::recipe::{LocalAdjustment, MaskCombine, MaskComponent};
        let brush = MaskGeometry::Brush { name: "Brush 1".into(), blend_mode: 0, value: 1.0, inverted: false, strokes: Vec::new() };
        for geometry in [MaskGeometry::Linear { zero_x: 0.0, zero_y: 0.2, full_x: 0.0, full_y: 0.7 }, brush] {
            let m = LocalAdjustment {
                mask: part_radial(0.1, 0.1, 0.5, 0.5, 0.2, 0.0),
                components: vec![MaskComponent { geometry, mode: MaskCombine::Add, inverted: true }],
                ..Default::default()
            };
            let why = mask_without_base(&m).expect_err("refused");
            for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Zh] {
                assert!(!tr(lang, why).is_empty());
            }
            assert_ne!(tr(crate::i18n::Lang::Zh, why), why, "the reason has its Chinese pair");
            let mut app = AutoShadeApp::default();
            app.recipe.masks = vec![m.clone()];
            assert!(!app.delete_mask_part(0, None));
            assert_eq!(app.recipe.masks[0], m, "nothing changed");
        }
        // The same linear NOT inverted is promotable as it is.
        let m = LocalAdjustment {
            mask: part_radial(0.1, 0.1, 0.5, 0.5, 0.2, 0.0),
            components: vec![MaskComponent {
                geometry: MaskGeometry::Linear { zero_x: 0.0, zero_y: 0.2, full_x: 0.0, full_y: 0.7 },
                mode: MaskCombine::Intersect,
                inverted: false,
            }],
            ..Default::default()
        };
        assert!(mask_without_base(&m).is_ok());
    }

    /// Not a check — the camera. `AUTOSHADE_SHOT_DIR=<dir> cargo test …
    /// mask_parts_screenshot -- --ignored` writes the selected mask's part
    /// list (a base and two parts, the second selected) in both languages.
    #[test]
    #[ignore = "writes PNGs for a person to look at"]
    fn mask_parts_screenshot() {
        use autoshade::recipe::{LocalAdjustment, MaskCombine, MaskComponent};
        let dir = std::path::PathBuf::from(std::env::var("AUTOSHADE_SHOT_DIR").expect("AUTOSHADE_SHOT_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Zh] {
            let mut app = app_with_every_button(lang);
            app.recipe.masks = vec![LocalAdjustment {
                mask: part_radial(0.1, 0.1, 0.6, 0.6, 0.5, 0.0),
                components: vec![
                    MaskComponent {
                        geometry: MaskGeometry::Linear { zero_x: 0.5, zero_y: 0.0, full_x: 0.5, full_y: 0.5 },
                        mode: MaskCombine::Subtract,
                        inverted: false,
                    },
                    MaskComponent { geometry: part_radial(0.4, 0.4, 0.9, 0.8, 0.3, 30.0), mode: MaskCombine::Add, inverted: true },
                ],
                name: "sky".into(),
                ..Default::default()
            }];
            app.sel_mask = Some(0);
            app.sel_component = Some(1);
            let w = 320.0;
            let (img, out, panel) = controls_shot(&mut app, crate::theme::ThemePref::Dark, egui::vec2(w + 40.0, 16_000.0), w, 2.0, 6);
            // From the 「Shapes」 row to the end of the 「Flip」 row.
            let items = probe_items(&out.shapes, panel, None);
            let find = |t: &str| items.iter().find(|(_, s, _)| s == t).unwrap_or_else(|| panic!("{t:?} drawn")).2;
            let top = find(tr(lang, "Shapes")).top() - 8.0;
            let bottom = find(tr(lang, "Flip")).bottom() + 8.0;
            let crop = image::imageops::crop_imm(&img, 0, (top * 2.0) as u32, (panel.right() * 2.0) as u32, ((bottom - top) * 2.0) as u32);
            crop.to_image().save(dir.join(format!("mask-parts-{lang:?}.png"))).unwrap();
        }
    }

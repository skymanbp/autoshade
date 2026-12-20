// One part of the GUI's tests (src/bin/gui/tests.rs includes it): brush clearing, zoom and crop geometry, the canvas panes, retouch artifacts, the export destination and the sidecar hand-off.

    /// L15-8: Clear must clear what Apply BAKES (the greyscale weight
    /// buffer), not only what the canvas shows — the session's own contract
    /// is "bakes exactly what it shows".
    #[test]
    fn clearing_the_brush_clears_what_apply_would_bake() {
        let mut app = AutoShadeApp {
            mask_paint: Some(image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 64, 64, 160]))),
            mask_brush_gray: Some(image::GrayImage::from_pixel(4, 4, image::Luma([255]))),
            ..Default::default()
        };
        app.clear_mask();
        assert!(
            app.mask_brush_gray.unwrap().pixels().all(|p| p[0] == 0),
            "Apply after Clear must bake nothing"
        );
    }

    /// L13-11: the inverse map keeps working on a sub-point drawn rect — the
    /// old max(1.0) floor replaced the tiny dimension with a full point and
    /// compressed the whole axis.
    #[test]
    fn to_norm_survives_a_sub_point_rect() {
        let xf = ViewXform {
            rect: egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(0.5, 300.0)),
            uv: egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        };
        let (nx, _) = xf.to_norm(egui::pos2(0.25, 150.0));
        assert!((nx - 0.5).abs() < 1e-3, "the middle of a 0.5-pt-wide rect is uv 0.5: {nx}");
    }

    /// L13-2: past fit the 4× upscale cap is dropped — a zoomed canvas fills
    /// the pane instead of being re-fit SMALLER as the visible window
    /// shrinks.
    #[test]
    fn a_zoomed_canvas_is_never_re_fit_smaller() {
        let fit = fit_in(egui::vec2(50.0, 50.0), 600.0, 450.0);
        assert_eq!(fit, egui::vec2(200.0, 200.0), "fit view keeps the 4× cap");
        let zoomed = fit_in_capped(egui::vec2(50.0, 50.0), 600.0, 450.0, f32::INFINITY);
        assert_eq!(zoomed, egui::vec2(450.0, 450.0), "a zoomed view fills the pane box");
    }

    /// L13-1: `pan` is stored in the current WINDOW's coordinates, so the
    /// crop-mode flip must rebase the value — not reinterpret it.
    #[test]
    fn entering_crop_mode_rebases_the_pan_it_reinterprets() {
        let mut app = AutoShadeApp::default();
        app.recipe.crop =
            Some(autoshade::recipe::Crop { left: 0.5, top: 0.5, right: 1.0, bottom: 1.0 });
        app.pan = egui::vec2(0.5, 0.5); // centre of the CROP window
        app.set_crop_mode(true);
        assert!(
            (app.pan.x - 0.75).abs() < 1e-4 && (app.pan.y - 0.75).abs() < 1e-4,
            "the same viewport centre, now in full-frame coords: {:?}",
            app.pan
        );
        app.set_crop_mode(false);
        assert!(
            (app.pan.x - 0.5).abs() < 1e-4 && (app.pan.y - 0.5).abs() < 1e-4,
            "leaving the tool rebases back: {:?}",
            app.pan
        );
    }

    /// L12-7: the cancel toast promises "the late result is discarded" — a
    /// late SUCCESS's unreferenced ./out artifact is removed, not
    /// accumulated.
    #[test]
    fn a_cancelled_retouchs_late_artifact_is_discarded_from_disk() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-gui-late-artifact-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let artifact = dir.join("late.retouch.png");
        std::fs::write(&artifact, b"orphan bytes").unwrap();

        let ctx = egui::Context::default();
        // The cancel already bumped past this task's epoch 6.
        let mut app = AutoShadeApp { gen_epoch: 7, ..Default::default() };
        app.on_retouched(
            &ctx,
            Lang::En,
            6,
            Ok((
                image::DynamicImage::ImageRgba8(image::RgbaImage::new(2, 2)),
                RetouchNote::Filled(artifact.clone()),
                artifact.clone(),
                RetouchKind::InPlace,
            )),
        );
        assert!(!artifact.exists(), "the promised discard includes the disk artifact");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// User screenshot 2026-10-18: at a panel dragged to its narrowest, the
    /// reference library's 「🗂 RAW 文件夹…」 grew past its half-row cell and
    /// pushed 「✕ 清除」 out of the card. A cell button truncates its label
    /// instead (`buttons::place`), so no cell button reaches past the panel
    /// at the minimum width, in either language, laid in the app's REAL fonts.
    /// MUTATION, as measured while the minimum was 280 px: drop the
    /// `.truncate()` in `place` and the rows grew that panel to 281 px in
    /// English and 282 px in Chinese — red. Since 2026-11-17 the minimum is
    /// the 320 px design width, where today's labels fit their cells; the
    /// pin now holds the property for whatever label comes later.
    #[test]
    fn no_cell_button_reaches_past_the_narrowest_panel() {
        use crate::buttons::DRAWN;
        for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Zh] {
            let ctx = egui::Context::default();
            crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
            // The REAL fonts (embedded symbols + the system CJK face): egui's
            // bundle lays the Chinese labels narrower than the app draws them,
            // which is how the default-width pins missed this row.
            crate::theme::install_fonts(&ctx);
            let mut app = AutoShadeApp { lang, style_raw_dir: Some("D:/raw".into()), ..Default::default() };
            let mut panel = egui::Rect::NOTHING;
            for _ in 0..3 {
                DRAWN.with_borrow_mut(Vec::clear);
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 20_000.0))),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    ctx.memory_mut(|m| m.set_everything_is_visible(true));
                    panel = egui::SidePanel::left("controls")
                        .exact_width(crate::theme::CONTROLS_W_MIN)
                        .show(ctx, |ui| egui::ScrollArea::vertical().show(ui, |ui| app.ai_panel(ui)))
                        .response
                        .rect;
                });
            }
            let drawn = DRAWN.with_borrow(|d| d.clone());
            assert!(drawn.iter().any(|d| d.label == tr(lang, "🗂 RAW folder…")), "{lang:?}: the library row was drawn");
            // A label wider than its cell widens its button, and the row then
            // widens the panel past its fixed width: the panel is the witness.
            assert!(
                (panel.width() - crate::theme::CONTROLS_W_MIN).abs() <= 0.5,
                "{lang:?}: the panel grew to {:.1} px, a row overflows it",
                panel.width()
            );
            for d in drawn.iter().filter(|d| d.cell) {
                assert!(
                    d.rect.right() <= panel.right() + 0.5,
                    "{lang:?}: {} {:?} ends at {:.1}, past the {:.1} px panel edge",
                    d.kind, d.label, d.rect.right(), panel.right()
                );
            }
        }
    }

    /// User report 2026-10-18: the ▣ card carried an old in-place denoise
    /// master the user had since deleted with the delivery folder, so AI
    /// denoise on 「原片」 failed with "open image …denoise.png: not found".
    /// A master load that fails because the file is GONE drops the ▣ card's
    /// dead link (its pixels are the photo file again); a ◈ card keeps its
    /// link — it has no other pixels — and so does a ▣ master that exists
    /// but will not decode. MUTATION: drop the `v.origin = None` and the
    /// first assertion turns red.
    #[test]
    fn a_vanished_original_master_hands_the_card_back_to_the_photo() {
        use crate::model::{Variant, VariantKind};
        let dir = std::env::temp_dir()
            .join(format!("autoshade-gui-vanished-master-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("_vanished.ARW");
        let gone = dir.join("_vanished.denoise.png"); // never written
        let broken = dir.join("_broken.denoise.png");
        std::fs::write(&broken, b"not a png").unwrap();
        let mk = |kind, origin: &std::path::Path| Variant {
            kind,
            id: crate::model::new_variant_id(),
            name: None,
            recipe: EditRecipe::default(),
            base: None,
            origin: Some(origin.to_path_buf()),
            thumb: None,
        };
        let mut app = AutoShadeApp {
            src_path: Some(photo.clone()),
            variants: vec![mk(VariantKind::Original, &gone), mk(VariantKind::Denoised, &gone)],
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let lost = |o: &std::path::Path| Msg::MasterLoaded {
            photo: photo.clone(),
            origin: o.to_path_buf(),
            edge: 1280,
            stamp: None,
            img: Box::new(Err(anyhow::anyhow!("open image {}: not found", o.display()))),
        };
        app.tx.send(lost(&gone)).unwrap();
        app.poll_workers(&ctx);
        assert_eq!(app.variants[0].origin, None, "the ▣ card let go of the deleted master");
        assert_eq!(app.active_source_path(), Some(photo.clone()), "AI denoise now reads the photo");
        assert_eq!(app.variants[1].origin.as_deref(), Some(gone.as_path()), "a ◈ card keeps its link");

        app.variants[0].origin = Some(broken.clone());
        app.tx.send(lost(&broken)).unwrap();
        app.poll_workers(&ctx);
        assert_eq!(app.variants[0].origin.as_deref(), Some(broken.as_path()), "an undecodable master is kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// L12-2: the master cache keys on the SPAWN-time stamp — a file
    /// rewritten during the decode must MISS on the next probe instead of
    /// serving the old pixels under the new identity.
    #[test]
    fn a_master_rewritten_during_decode_misses_the_cache() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-gui-master-stamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("master.png");
        std::fs::write(&p, b"generation A").unwrap();
        let spawn_stamp = file_stamp(&p);
        // The rewrite that lands while the decode is still running (longer
        // content — the stamp's length half moves even on coarse mtime).
        std::fs::write(&p, b"generation B, longer bytes").unwrap();

        let mut app = AutoShadeApp::default();
        let pixels = std::sync::Arc::new(image::DynamicImage::ImageRgba8(image::RgbaImage::new(2, 2)));
        app.remember_master(&p, 1280, spawn_stamp, pixels);
        assert!(
            app.cached_master(&p, 1280).is_none(),
            "the old pixels were filed under the OLD identity, so the rewritten file misses"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// L14-1: the format dropdown owns the downloaded file's container — a
    /// typed foreign extension is rewritten, a same-container spelling is
    /// kept exactly as typed.
    #[test]
    fn the_format_dropdown_owns_the_downloaded_extension() {
        use std::path::PathBuf;
        let n = |p: &str, ext: &str| normalize_export_target(PathBuf::from(p), ext);
        assert_eq!(n("photo.png", "jpg"), PathBuf::from("photo.jpg"));
        assert_eq!(n("photo", "tif"), PathBuf::from("photo.tif"));
        assert_eq!(n("photo.jpeg", "jpg"), PathBuf::from("photo.jpeg"), "same container, as typed");
        assert_eq!(n("photo.TIFF", "tif"), PathBuf::from("photo.TIFF"));
        assert_eq!(n("photo.developed.png", "png"), PathBuf::from("photo.developed.png"));
    }

    /// R22-7: the Destination setting's three states, plus the fourth case that
    /// only the pure resolver can express — "last used folder" before anything
    /// has been exported. `./out` must stay the default answer (the CLI/batch
    /// root), a remembered folder must be used VERBATIM, and both asking states
    /// must be the SAME `None` so one code path handles them.
    ///
    /// The paths here do not exist, on purpose: the resolver must not stat
    /// anything (the toolbar hover resolves it every frame, and a deleted
    /// folder is re-created by the render rather than turning into a dialog).
    #[test]
    fn the_destination_setting_resolves_to_one_delivery_folder() {
        use std::path::Path;
        let last = Path::new("D:/deliver/tripA");
        // R24-5 M8: this arm resolves to the DELIVERY ROOT setting, not to a
        // literal `./out` — the same one `pipeline::default_out` claims names
        // under, so this window, the CLI, the web download route and a batch
        // render name one folder. Re-derived here rather than spelled, so the
        // assertion holds whatever the setting says (unset ⇒ `out`, which is
        // what this arm always returned).
        // (The default itself — "unset ⇒ ./out" — is pinned as a pure
        // function in `config::the_delivery_root_defaults_to_the_out_folder_it_replaced`;
        // asserting it again HERE would make this test fail for a developer
        // who has AUTOSHADE_OUT_DIR set, which is not what it is about.)
        let root = autoshade::config::delivery_root();
        assert_eq!(
            crate::export::export_dest_dir(ExportDest::OutFolder, None),
            Some(root.clone()),
            "the default is the CLI's and the batch renderer's own root"
        );
        assert_eq!(
            crate::export::export_dest_dir(ExportDest::OutFolder, Some(last)),
            Some(root),
            "…and a remembered folder does not override an explicit delivery root"
        );
        assert_eq!(
            crate::export::export_dest_dir(ExportDest::LastUsed, Some(last)),
            Some(last.to_path_buf()),
            "the remembered folder is used verbatim, not joined onto ./out"
        );
        assert_eq!(
            crate::export::export_dest_dir(ExportDest::LastUsed, None),
            None,
            "nothing remembered yet ⇒ ask once and let the answer seed the memory"
        );
        assert_eq!(crate::export::export_dest_dir(ExportDest::Ask, Some(last)), None);
        // Every code is round-trippable, and an unknown one degrades to ./out
        // rather than to a dialog (a prefs file from a newer build must not turn
        // every export into a prompt).
        for d in ExportDest::ALL {
            assert_eq!(ExportDest::from_pref(d.pref_code()), d);
        }
        assert_eq!(ExportDest::from_pref(0), ExportDest::OutFolder, "serde's default");
        assert_eq!(ExportDest::from_pref(200), ExportDest::OutFolder);
    }

    /// R22-7: 「Ask every time」 must reach the dialog, never a silent write.
    /// The seam under test is the ROUTE — the decision the Export button makes
    /// before anything is written — because the dialog itself cannot be opened
    /// from a headless test. The mutation this catches is the tempting one: an
    /// `unwrap_or_else(|| "out".into())` in the resolver, which would turn every
    /// ask into a silent ./out delivery.
    #[test]
    fn the_ask_destination_routes_to_the_dialog_instead_of_writing() {
        use std::path::PathBuf;
        let src = PathBuf::from("D:/library/DSC00042.ARW");
        let asking = AutoShadeApp {
            src_path: Some(src.clone()),
            exp_dest: ExportDest::Ask,
            exp_format: ExportFormat::Jpeg,
            // A remembered folder is present ON PURPOSE: "ask every time" must
            // outrank it, or the setting silently becomes "last used".
            last_export_dir: Some(PathBuf::from("D:/deliver/tripA")),
            ..Default::default()
        };
        assert_eq!(asking.export_route(), ExportRoute::Ask);
        // The out-folder destination is the configured delivery root, `out`
        // only while the machine's settings leave it unset.
        let candidate = autoshade::config::delivery_root().join("DSC00042.developed.jpg");
        assert!(
            !candidate.exists(),
            "deciding the route must not have created {}",
            candidate.display()
        );
        // The same app with the default destination DOES resolve to a file —
        // without this half the assertion above could pass on a broken route
        // that never renders anything at all.
        let direct = AutoShadeApp {
            src_path: Some(src),
            exp_dest: ExportDest::OutFolder,
            exp_format: ExportFormat::Jpeg,
            ..Default::default()
        };
        assert_eq!(direct.export_route(), ExportRoute::Render(candidate));
    }

    /// R22-7: the landing names an ABSOLUTE path. `./out` is relative to the
    /// directory the app was launched from, so the old message pointed at a
    /// folder the user had to guess at — and a windowed build has no shell to
    /// resolve it in.
    #[test]
    fn a_finished_export_names_an_absolute_path() {
        use std::path::PathBuf;
        let ctx = egui::Context::default();
        let mut app = AutoShadeApp { busy: true, ..Default::default() };
        let rel = PathBuf::from("out").join("_r22_abs.developed.tif");
        let abs = std::path::absolute(&rel).unwrap();
        assert_ne!(abs, rel, "fixture: the path must actually be relative");
        app.tx
            .send(Msg::Exported(Ok(ExportOutcome::Single { out: rel, relooked: false, warn: None })))
            .unwrap();
        app.poll_workers(&ctx);
        assert!(
            app.status.contains(&abs.display().to_string()),
            "the completion message must be actionable: {}",
            app.status
        );
        assert!(
            !app.status.contains(r"\\?\"),
            "…and readable — no canonicalize verbatim prefix: {}",
            app.status
        );
    }

    /// User 2026-12-19: with 「Show mask overlay」 on, the red wash hid what a
    /// slider was doing. An edit of the EFFECT — a slider inside the selected
    /// mask, or a global one — hides the wash while it happens, while the
    /// pointer is still held, and for a second after, then the wash comes
    /// back by itself; an edit of WHERE the mask applies (here its gradient
    /// moved, then inverted), or hovering another mask's row, brings it back
    /// at once. The coverage key is the app's own (`overlay_coverage_key`), so
    /// this also pins which edits count as which.
    ///
    /// MUTATION THIS CATCHES: put a mask's own sliders into `OverlayKey`
    /// (the effect edit reads as a coverage edit and the wash stays), drop
    /// the held-pointer arm (the wash returns mid-drag), drop the timer (it
    /// never returns), or keep resting after a coverage edit or a hover.
    #[test]
    fn the_mask_overlay_steps_aside_while_the_effect_is_edited() {
        use std::time::{Duration, Instant};
        let mut app = AutoShadeApp {
            base_preview: Some(Arc::new(image::DynamicImage::new_rgb8(8, 8))),
            sel_mask: Some(0),
            ..Default::default()
        };
        app.recipe.masks = vec![
            autoshade::recipe::LocalAdjustment::default(),
            autoshade::recipe::LocalAdjustment::default(),
        ];
        let mut rest = OverlayRest::default();
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut frame = |app: &AutoShadeApp, held: bool, ms: u64| {
            let key = app.overlay_coverage_key(app.base_preview.as_ref().unwrap());
            rest.frame(&app.recipe, key, held, at(ms))
        };
        assert_eq!(frame(&app, false, 0), None, "as opened: the wash shows");
        // A slider inside the mask, dragged: hidden while held, even still.
        app.recipe.masks[0].exposure_ev = 0.5;
        assert_eq!(frame(&app, true, 10), Some(OverlayRest::FOR), "an effect edit hides the wash");
        assert_eq!(frame(&app, true, 2000), Some(OverlayRest::FOR), "still held, still hidden");
        // Released: a second more, then back by itself.
        assert!(frame(&app, false, 2500).is_some_and(|d| d <= Duration::from_millis(500)), "back a second after the last held frame");
        assert_eq!(frame(&app, false, 3001), None, "…and then it shows again with no input");
        // A global slider is an effect edit too.
        app.recipe.exposure_ev = 0.3;
        assert!(frame(&app, false, 4000).is_some(), "a global setting hides the wash");
        // Moving the gradient changes WHERE: the wash comes back at once,
        // and stays while the knob is held.
        app.recipe.masks[0].mask = autoshade::recipe::MaskGeometry::Linear { zero_x: 0.2, zero_y: 0.0, full_x: 0.2, full_y: 0.5 };
        assert_eq!(frame(&app, true, 4100), None, "a coverage edit shows the wash");
        assert_eq!(frame(&app, true, 4200), None, "held on the knob, still shown");
        // An effect edit, then invert (a coverage edit): back at once.
        app.recipe.masks[0].contrast = 20.0;
        assert!(frame(&app, false, 5000).is_some());
        app.recipe.masks[0].inverted = true;
        assert_eq!(frame(&app, false, 5100), None, "inverting is about where, not what");
        // An effect edit, then the pointer over another mask's row: its
        // coverage previews at once.
        app.recipe.masks[0].exposure_ev = -0.5;
        assert!(frame(&app, false, 6000).is_some());
        app.hover_mask = Some(1);
        assert_eq!(frame(&app, false, 6100), None, "a hovered row previews as before");
        // No mask to show: nothing to hide.
        app.hover_mask = None;
        app.sel_mask = None;
        app.recipe.exposure_ev = 1.0;
        assert_eq!(frame(&app, false, 7000), None);
    }

    /// A second Export of one photo to the same folder, after more edits,
    /// keeps the first file and lands as `-2` — in our own output folder
    /// too, where the library guard allows a replace (the user's report: the
    /// earlier save was silently replaced). The batch export of that photo
    /// numbers the same way and says so; a file picked in the save window is
    /// replaced, as that window confirmed. Both lines name the file written.
    ///
    /// MUTATION THIS CATCHES: route the destination's Export as `Chosen`
    /// (the first file is replaced), send the batch past `claim_numbered`
    /// (the first file is replaced), or number the picked file (a `-4`
    /// appears), and an assert below fails.
    #[test]
    fn a_second_workspace_export_keeps_the_first_file() {
        fn out_dir() -> PathBuf {
            autoshade::config::delivery_root().join(format!("_gui_export_twice_{}", std::process::id()))
        }
        fn picked() -> Option<PathBuf> {
            Some(out_dir().join("_gui_export_twice.developed.tif"))
        }
        let dir = std::env::temp_dir().join(format!("autoshade-gui-export-twice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("_gui_export_twice.jpg");
        image::RgbImage::from_pixel(32, 24, image::Rgb([90, 110, 130])).save(&src).unwrap();
        let dev = autoshade::store::develop_dir(&src);
        let out = out_dir();
        let _ = std::fs::remove_dir_all(&out);
        let _scrub = Scrub(vec![dir, dev, out.clone()]);
        let mut app = AutoShadeApp {
            src_path: Some(src.clone()),
            exp_dest: ExportDest::LastUsed,
            last_export_dir: Some(out.clone()),
            exp_format: ExportFormat::Tiff16,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let land = |app: &mut AutoShadeApp| {
            let start = std::time::Instant::now();
            while app.busy {
                assert!(start.elapsed() < std::time::Duration::from_secs(60), "never landed: {}", app.status);
                std::thread::sleep(std::time::Duration::from_millis(20));
                app.poll_workers(&ctx);
            }
        };
        let names = ["_gui_export_twice.developed.tif", "_gui_export_twice.developed-2.tif"];
        for (i, name) in names.iter().enumerate() {
            app.recipe.exposure_ev = 0.5 * (i + 1) as f32;
            app.start_export();
            assert!(app.busy && app.status.contains(name), "export {}: {}", i + 1, app.status);
            land(&mut app);
            assert!(app.status.contains(name), "the landing names the file written: {}", app.status);
        }
        let first = std::fs::read(out.join(names[0])).unwrap();
        let second = std::fs::read(out.join(names[1])).unwrap();
        assert_ne!(first, second, "two different looks, both kept");
        // The batch export of the same photo into the same folder: `-3`.
        app.gallery = vec![src.clone()];
        app.multi_sel = [0].into_iter().collect();
        app.start_batch_render();
        land(&mut app);
        let third = out.join("_gui_export_twice.developed-3.tif");
        assert!(third.is_file(), "the batch kept the earlier files: {}", app.status);
        assert!(app.status.contains("given a new name so no earlier file was replaced"), "{}", app.status);
        assert!(app.status.contains("_gui_export_twice.developed-3.tif"), "{}", app.status);
        assert_eq!(std::fs::read(out.join(names[0])).unwrap(), first, "the first file is untouched");
        // A file picked in the save window: replaced, not numbered.
        app.exp_dest = ExportDest::Ask;
        app.recipe.exposure_ev = -1.0;
        crate::export::SAVE_DIALOG.with(|d| d.set(Some(picked)));
        app.start_export();
        crate::export::SAVE_DIALOG.with(|d| d.set(None));
        assert!(app.busy, "the picked export runs: {}", app.status);
        land(&mut app);
        assert_ne!(std::fs::read(out.join(names[0])).unwrap(), first, "the picked file was replaced");
        assert!(!out.join("_gui_export_twice.developed-4.tif").exists(), "a picked file is never numbered");
    }

    /// R22 M1: the batch destination is remembered where the files LAND, not
    /// where the dialog pointed. Picking a folder inside the photo library made
    /// `guard_readonly` refuse every photo — and the old code had already
    /// written that folder into `last_export_dir`, so `ExportDest::LastUsed`
    /// then aimed at a destination that could only ever refuse, permanently.
    #[test]
    fn a_batch_that_delivered_nothing_does_not_become_the_remembered_destination() {
        use std::path::PathBuf;
        let ctx = egui::Context::default();
        let kept = PathBuf::from("D:/deliver/tripA");
        let refused = PathBuf::from("D:/library/2026-08");
        let mut app = AutoShadeApp {
            busy: true,
            last_export_dir: Some(kept.clone()),
            ..Default::default()
        };
        app.tx
            .send(Msg::Exported(Ok(ExportOutcome::Batch {
                ok: 0,
                errs: vec!["the photo library is read-only: D:/library/2026-08".into()],
                renamed: Vec::new(),
                relooked: 0,
                warns: Vec::new(),
                dest: refused.clone(),
                refused: 0,
            })))
            .unwrap();
        app.poll_workers(&ctx);
        assert_eq!(
            app.last_export_dir.as_deref(),
            Some(kept.as_path()),
            "a batch that delivered nothing must leave the memory alone"
        );

        // The other half, or the assertion above would pass on a build that
        // never remembers anything: a batch that DID deliver seeds the memory.
        let landed = PathBuf::from("D:/deliver/tripB");
        let mut ok_app = AutoShadeApp { busy: true, ..Default::default() };
        ok_app
            .tx
            .send(Msg::Exported(Ok(ExportOutcome::Batch {
                ok: 2,
                errs: Vec::new(),
                renamed: Vec::new(),
                relooked: 0,
                warns: Vec::new(),
                dest: landed.clone(),
                refused: 0,
            })))
            .unwrap();
        ok_app.poll_workers(&ctx);
        assert_eq!(
            ok_app.last_export_dir.as_deref(),
            Some(landed.as_path()),
            "the folder the files really landed in becomes ExportDest::LastUsed"
        );
    }

    /// R22-8 / SF8-A: the two-click confirm. An .xmp already beside the photo
    /// (Lightroom's own) ARMS the button instead of being overwritten; the
    /// second click replaces it with the canvas's adjustments and disarms.
    /// Runs against the real develop store for a temp fixture photo, like
    /// every other store-touching GUI test.
    #[test]
    fn handing_the_sidecar_to_lightroom_never_overwrites_in_silence() {
        let dir = std::env::temp_dir()
            .join(format!("autoshade-gui-xmp-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("_r22_handoff.arw");
        std::fs::write(&raw, b"raw").unwrap();
        let dev = autoshade::store::develop_dir(&raw);
        let _ = std::fs::remove_dir_all(&dev);
        let beside = raw.with_extension("xmp");
        let in_file = |p: &std::path::Path| {
            let r = autoshade::xmp::xmp_to_recipe(&std::fs::read_to_string(p).unwrap());
            (r.contrast, r.saturation)
        };

        // The canvas holds an adjustment that was never saved: the export is
        // built from it at the click, not from anything in the store.
        let mut app = AutoShadeApp {
            src_path: Some(raw.clone()),
            recipe: EditRecipe { contrast: 7.0, ..Default::default() },
            ..Default::default()
        };
        assert!(app.can_export_xmp_beside(), "a RAW's adjustments can go out as an .xmp");

        // First export: nothing in the way, so it lands with no confirmation.
        app.export_xmp_beside();
        assert!(!app.xmp_beside_confirm, "an unobstructed export needs no confirm");
        assert_eq!(in_file(&beside), (7.0, 0.0), "the canvas is in the file");
        assert!(
            app.status.contains(&abs_display(&beside)),
            "the status names where it landed: {}",
            app.status
        );

        // Lightroom's own file appears there. One click must ARM, not write.
        let theirs = autoshade::xmp::recipe_to_xmp(&EditRecipe { saturation: 40.0, ..Default::default() });
        std::fs::write(&beside, &theirs).unwrap();
        app.export_xmp_beside();
        assert!(app.xmp_beside_confirm, "the armed state is the confirmation");
        assert_eq!(
            std::fs::read_to_string(&beside).unwrap(),
            theirs,
            "the first click left their file untouched"
        );
        assert!(
            app.toasts.iter().any(|t| matches!(t.kind, ToastKind::Error)),
            "a refusal must be seen, not only appear in a status line"
        );

        // Second click: armed ⇒ overwrite, then disarm.
        app.export_xmp_beside();
        assert!(!app.xmp_beside_confirm, "the arm is spent");
        assert_eq!(in_file(&beside), (7.0, 0.0), "the canvas's adjustments replaced theirs");

        // A non-RAW cannot: its neighbouring .xmp is another program's file.
        let baked = dir.join("_r22_handoff.png");
        std::fs::write(&baked, b"png").unwrap();
        let baked_app = AutoShadeApp { src_path: Some(baked), ..Default::default() };
        assert!(
            !baked_app.can_export_xmp_beside(),
            "only a RAW has the Lightroom sidecar convention"
        );
        assert!(
            !AutoShadeApp::default().can_export_xmp_beside(),
            "…and with no photo open there is nothing to hand over"
        );

        let _ = std::fs::remove_dir_all(&dev);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One frame of the paint canvas (1024 × 768 at the origin of a central
    /// panel) with `events`; the brush cursor drawn as the canvas draws it.
    /// The frame's shapes and the cursor egui was asked for.
    fn paint_frame(
        app: &mut AutoShadeApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        time: f64,
    ) -> (Vec<egui::epaint::ClippedShape>, egui::CursorIcon, egui::Rect) {
        let mut canvas = egui::Rect::NOTHING;
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1100.0, 850.0))),
                events,
                time: Some(time),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(1024.0, 768.0), egui::Sense::click_and_drag());
                    canvas = rect;
                    let xf = ViewXform { rect, uv: egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)) };
                    app.handle_paint(&resp, xf);
                    app.draw_brush_cursor(ui, &resp, rect);
                });
            },
        );
        (out.shapes, out.platform_output.cursor_icon, canvas)
    }

    fn painted_pixels(app: &AutoShadeApp) -> usize {
        app.mask_paint.as_ref().map_or(0, |m| m.pixels().filter(|p| p[3] > 10).count())
    }

    /// User report 2026-10-13: 「操作感觉也不连贯」. A press on the canvas inks
    /// at once — before the pointer moves and before the button comes up —
    /// where egui's drag (≥ 6 px of travel) and click (on release) used to
    /// leave the canvas blank. Space held is the pan chord and must not ink.
    ///
    /// MUTATION THIS CATCHES: the stroke gated on `dragged_by` again.
    #[test]
    fn a_brush_press_inks_before_the_pointer_moves_or_lifts() {
        let fresh = || {
            let mut app = AutoShadeApp { paint_mode: true, ..Default::default() };
            app.mask_paint = Some(image::RgbaImage::new(1024, 768));
            app
        };
        let press = |pos| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        };
        let mut app = fresh();
        let ctx = egui::Context::default();
        let (_, _, canvas) = paint_frame(&mut app, &ctx, vec![], 0.0);
        let at = canvas.center();
        paint_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at), press(at)], 0.1);
        let inked = painted_pixels(&app);
        assert!(inked > 0, "a still press left the canvas blank until release");
        // Moving 3 px — under egui's drag threshold — extends the stroke.
        paint_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at + egui::vec2(40.0, 0.0))], 0.2);
        assert!(painted_pixels(&app) > inked, "the stroke did not follow the pointer");

        let mut app = fresh();
        let ctx = egui::Context::default();
        paint_frame(&mut app, &ctx, vec![], 0.0);
        let space = egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        paint_frame(&mut app, &ctx, vec![space, egui::Event::PointerMoved(at), press(at)], 0.1);
        assert_eq!(painted_pixels(&app), 0, "Space + press is a pan, not a dab");
    }

    /// User report 2026-10-13: 「点了之后不知道大小」. Over the canvas the brush
    /// shows as a ring of its own radius in place of the OS cursor; after a
    /// size change the ring also flashes with the size, at the canvas centre
    /// when the pointer is elsewhere, and goes away after the flash.
    ///
    /// MUTATION THIS CATCHES: the ring drawn at a fixed radius, or the
    /// cursor left as the crosshair.
    #[test]
    fn the_brush_shows_its_size_where_it_will_land() {
        fn rings(shapes: &[egui::epaint::ClippedShape], r: f32) -> Vec<egui::Pos2> {
            fn walk(s: &egui::Shape, r: f32, out: &mut Vec<egui::Pos2>) {
                match s {
                    egui::Shape::Circle(c) if (c.radius - r).abs() < 0.01 && c.stroke.width > 0.0 => out.push(c.center),
                    egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, r, out)),
                    _ => {}
                }
            }
            let mut out = Vec::new();
            shapes.iter().for_each(|c| walk(&c.shape, r, &mut out));
            out
        }
        let mut app = AutoShadeApp { paint_mode: true, ..Default::default() };
        app.mask_paint = Some(image::RgbaImage::new(1024, 768));
        app.set_brush(57.0, 0.0);
        let ctx = egui::Context::default();
        let (_, _, canvas) = paint_frame(&mut app, &ctx, vec![], 0.0);
        let at = canvas.center() + egui::vec2(-100.0, 50.0);
        let (shapes, cursor, _) = paint_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(at)], 0.1);
        assert!(rings(&shapes, 57.0).iter().any(|c| c.distance(at) < 0.5), "no 57 px ring under the pointer");
        assert_eq!(cursor, egui::CursorIcon::None, "the ring replaces the OS cursor over the canvas");
        let texts = drawn_texts(&shapes);
        assert!(texts.iter().any(|t| t.ends_with(" 57")), "the size flashes beside the ring: {texts:?}");

        // Off the canvas, during the flash: the ring at the centre.
        let (shapes, _, _) = paint_frame(&mut app, &ctx, vec![egui::Event::PointerGone], 0.2);
        assert!(rings(&shapes, 57.0).iter().any(|c| c.distance(canvas.center()) < 0.5), "no flash ring at the centre");
        // …and gone after it.
        let (shapes, _, _) = paint_frame(&mut app, &ctx, vec![], 5.0);
        assert!(rings(&shapes, 57.0).is_empty(), "the flash ring outlived its second");
        // The range clamps.
        app.set_brush(10_000.0, 6.0);
        assert_eq!(app.brush, crate::panels::retouch::BRUSH_R_MAX);
    }

    /// User report 2026-10-13: 「UI 现在最上方 -□x 条，太丑了」. On Windows the
    /// toolbar is the title bar; its groups must stop short of the three
    /// window buttons at its right end however narrow the window, and the
    /// window must be undecorated exactly where the toolbar draws them.
    ///
    /// MUTATION THIS CATCHES: the toolbar row taking the full width again
    /// (a group under the window buttons).
    #[test]
    fn the_toolbar_leaves_the_window_buttons_their_corner() {
        use crate::buttons::DRAWN;
        for width in [1400.0f32, 1000.0] {
            let mut app = app_with_every_button(crate::i18n::Lang::Zh);
            let ctx = egui::Context::default();
            crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
            DRAWN.with_borrow_mut(Vec::clear);
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 800.0))),
                    ..Default::default()
                },
                |ctx| app.upd_top_bar(ctx),
            );
            let limit = width - crate::window_chrome::controls_width();
            let drawn = DRAWN.with_borrow(|d| d.clone());
            assert!(!drawn.is_empty(), "the toolbar drew no buttons");
            for d in &drawn {
                assert!(
                    d.rect.right() <= limit + 0.5,
                    "{width} px: {:?} ends at {:.0}, under the window buttons (from {limit:.0})",
                    d.label,
                    d.rect.right()
                );
            }
        }
        let main = include_str!("../main.rs");
        assert!(main.contains(".with_decorations(!window_chrome::CUSTOM_CHROME)"), "the frame and the drawn buttons must agree");
    }

    /// User request 2026-10-13 (画笔羽化 / 流量): Feather fades the disc's
    /// outer part, Flow scales one dab, and the defaults are the old hard
    /// full-strength disc to the pixel — what the fill / heal / stamp areas
    /// and every existing mask were painted with.
    ///
    /// MUTATION THIS CATCHES: the weight ignoring feather or flow, or HARD
    /// no longer landing exactly on the target value.
    #[test]
    fn a_brush_tip_feathers_its_rim_and_scales_by_flow() {
        let red = image::Rgba([255, 64, 64, 160]);
        let alpha = |tip: BrushTip, x: u32| {
            let mut m = image::RgbaImage::new(101, 1);
            stamp_dot_px(&mut m, (50.0, 0.0), 40.0, red, tip);
            m.get_pixel(x, 0)[3]
        };
        // HARD: full target inside, untouched outside — the old disc.
        assert_eq!(alpha(BrushTip::HARD, 50), 160);
        assert_eq!(alpha(BrushTip::HARD, 89), 160);
        assert_eq!(alpha(BrushTip::HARD, 91), 0);
        // Feather 0.5: full out to 20 px, fading over the outer 20.
        let soft = BrushTip { feather: 0.5, flow: 1.0 };
        assert_eq!(alpha(soft, 65), 160, "inside the feather's start");
        let (near, mid, rim) = (alpha(soft, 72), alpha(soft, 80), alpha(soft, 88));
        assert!(160 > near && near > mid && mid > rim && rim > 0, "no fade across the rim: {near} {mid} {rim}");
        // Flow 0.5: one dab lays half; a second over it climbs toward full.
        let half = BrushTip { feather: 0.0, flow: 0.5 };
        assert_eq!(alpha(half, 50), 80);
        let mut m = image::RgbaImage::new(101, 1);
        stamp_dot_px(&mut m, (50.0, 0.0), 40.0, red, half);
        stamp_dot_px(&mut m, (50.0, 0.0), 40.0, red, half);
        assert_eq!(m.get_pixel(50, 0)[3], 120, "flow builds up pass by pass");
        // Erase moves toward clear by the same weights.
        let mut g = image::GrayImage::from_pixel(101, 1, image::Luma([255]));
        stamp_dot_gray(&mut g, (50.0, 0.0), 40.0, 0, half);
        assert_eq!(g.get_pixel(50, 0)[0], 128);
    }

    /// The grading wheel (2026-10-13) maps angle → hue and distance →
    /// saturation and back in the recipe's whole steps: what the puck shows is
    /// what a drag to that spot writes, a centred puck has no hue, and the
    /// rim clamps at 100.
    ///
    /// MUTATION THIS CATCHES: the y axis not flipped (hues mirrored), or
    /// saturation not clamped at the rim.
    #[test]
    fn a_grade_wheel_point_is_the_hue_and_saturation_it_shows() {
        use crate::panels::grade_wheel::{wheel_offset, wheel_value};
        let r = 80.0;
        for (h, s) in [(0.0, 40.0), (30.0, 100.0), (120.0, 25.0), (210.0, 60.0), (300.0, 85.0), (359.0, 50.0)] {
            assert_eq!(wheel_value(wheel_offset(h, s, r), r), (h, s), "round trip of hue {h} sat {s}");
        }
        assert_eq!(wheel_value(egui::vec2(0.0, -40.0), r), (90.0, 50.0), "up is 90° (screen y grows down)");
        assert_eq!(wheel_value(egui::Vec2::ZERO, r), (0.0, 0.0));
        assert_eq!(wheel_value(egui::vec2(500.0, 0.0), r), (0.0, 100.0), "past the rim clamps");
    }

    /// A stand-in for `pipeline::resolve_develop_masks`: every AI mask without
    /// an alpha, and every face intent without a raster, gets an all-white
    /// one (a real PNG, so the render reads it).
    fn white_alpha_runner(
        _photo: &std::path::Path,
        _pixels: &std::path::Path,
        r: &mut EditRecipe,
    ) -> autoshade::pipeline::DevelopMasks {
        let alpha = std::env::temp_dir().join(format!("autoshade-gui-ai-alpha-{}.png", std::process::id()));
        if !alpha.is_file() {
            image::GrayImage::from_pixel(32, 24, image::Luma([255u8])).save(&alpha).unwrap();
        }
        let mut n = 0;
        for m in &mut r.masks {
            if let autoshade::recipe::MaskGeometry::AiMask { raster, .. } = &mut m.mask
                && raster.is_none()
            {
                *raster = Some(alpha.display().to_string());
                n += 1;
            }
        }
        let mut faces = autoshade::face::FaceMaskResolution::default();
        for m in r.masks.iter_mut().filter(|m| autoshade::face::is_face_intent(m)) {
            m.mask = autoshade::recipe::MaskGeometry::Bitmap { path: alpha.display().to_string() };
            faces.resolved += 1;
        }
        autoshade::pipeline::DevelopMasks { ai: autoshade::segment::AiMaskResolution { resolved: n, ..Default::default() }, faces }
    }

    /// A stand-in for a face finder that finds no face: every face intent is
    /// taken out, with the reason, as `face::resolve_face_masks` does.
    fn no_face_runner(
        _photo: &std::path::Path,
        _pixels: &std::path::Path,
        r: &mut EditRecipe,
    ) -> autoshade::pipeline::DevelopMasks {
        let mut faces = autoshade::face::FaceMaskResolution::default();
        r.masks.retain(|m| {
            let intent = autoshade::face::is_face_intent(m);
            if intent {
                faces.dropped.push(("Face".into(), "no face was found in this photo".into()));
            }
            !intent
        });
        autoshade::pipeline::DevelopMasks { ai: Default::default(), faces }
    }

    /// A face mask a proposal asked for, as it arrives: the role, no raster,
    /// two stops up.
    fn face_intent() -> autoshade::recipe::LocalAdjustment {
        autoshade::recipe::LocalAdjustment {
            exposure_ev: 2.0,
            ..autoshade::face::portrait_adjustment(autoshade::recipe::MaskRole::Face, String::new())
        }
    }

    /// A Lightroom "select sky" correction as the sidecar import leaves it:
    /// the intent, no alpha, two stops up.
    fn lightroom_sky() -> autoshade::recipe::LocalAdjustment {
        autoshade::recipe::LocalAdjustment {
            name: "Sky 1".into(),
            mask: autoshade::recipe::MaskGeometry::AiMask {
                name: "Sky 1".into(),
                subtype: 2,
                ref_x: 0.5,
                ref_y: 0.2,
                blend_mode: 0,
                value: 1.0,
                inverted: false,
                mask_version: 1,
                provenance: Vec::new(),
                gesture: Vec::new(),
                raster: None,
            },
            exposure_ev: 2.0,
            ..Default::default()
        }
    }

    /// The desktop app re-derives a Lightroom AI mask, as the CLI does
    /// (USER_MANUAL: re-derived locally at develop time): a photo opened
    /// with one gets its alpha on a worker after the open — into the canvas,
    /// its saved mark and its undo head, so nothing reads as unsaved — and an
    /// export of a card still without one cuts it on the export's own copy,
    /// so the jpg carries the mask instead of skipping it.
    ///
    /// MUTATION THIS CATCHES: drop `start_ai_mask_resolve` from the open
    /// landing (the canvas keeps no alpha) or the export worker's resolve
    /// (the jpg renders as if the mask were not there).
    #[test]
    fn a_lightroom_ai_mask_is_re_derived_on_open_and_on_export() {
        let dir = std::env::temp_dir().join(format!("autoshade-gui-ai-mask-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("_gui_ai_mask.jpg");
        image::RgbImage::from_pixel(32, 24, image::Rgb([60, 60, 60])).save(&src).unwrap();
        let dev = autoshade::store::develop_dir(&src);
        let _ = std::fs::remove_dir_all(&dev);
        std::fs::create_dir_all(&dev).unwrap();
        let out = std::env::temp_dir().join(format!("autoshade-gui-ai-mask-out-{}", std::process::id()));
        std::fs::create_dir_all(&out).unwrap();
        let alpha_png = std::env::temp_dir().join(format!("autoshade-gui-ai-alpha-{}.png", std::process::id()));
        let _scrub = Scrub(vec![dir, dev, out.clone(), alpha_png]);
        let saved = EditRecipe { masks: vec![lightroom_sky()], ..Default::default() };
        std::fs::write(autoshade::store::recipe_target(&src), serde_json::to_string(&saved).unwrap()).unwrap();
        let mut app = AutoShadeApp { ai_mask_stub: Some(white_alpha_runner), ..Default::default() };
        let ctx = egui::Context::default();
        let land = |app: &mut AutoShadeApp| {
            let start = std::time::Instant::now();
            while app.busy || app.open_in_flight {
                assert!(start.elapsed() < std::time::Duration::from_secs(60), "never landed: {}", app.status);
                std::thread::sleep(std::time::Duration::from_millis(20));
                app.poll_workers(&ctx);
            }
        };
        app.open_path(src.clone());
        land(&mut app);
        let alpha = |r: &EditRecipe| match &r.masks.first().map(|m| &m.mask) {
            Some(autoshade::recipe::MaskGeometry::AiMask { raster, .. }) => raster.clone(),
            other => panic!("the sky mask is not there: {other:?}"),
        };
        assert!(alpha(&app.recipe).is_some(), "the open card's AI mask has its alpha: {}", app.status);
        assert_eq!(alpha(&app.saved_recipe), alpha(&app.recipe), "an alpha is not an edit: ● stays dark");
        assert_eq!(alpha(&app.committed.recipe), alpha(&app.recipe), "and Ctrl+Z does not take it away");
        assert_eq!(app.status, trf(Lang::En, "AI masks ×{n} re-derived locally — not Adobe's raster", &[("n", "1")]));
        // Export: a card still without its alpha is cut on the export's copy.
        let mean = |p: &std::path::Path| {
            let img = image::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())).to_luma8();
            img.pixels().map(|px| f64::from(px.0[0])).sum::<f64>() / f64::from(img.width() * img.height())
        };
        let export = |app: &mut AutoShadeApp, recipe: EditRecipe, name: &str| {
            app.recipe = recipe;
            assert!(app.start_render_to(out.join(name), OutName::Numbered), "{}", app.status);
            land(app);
            mean(&out.join(name))
        };
        let plain = export(&mut app, EditRecipe::default(), "plain.jpg");
        let sky = export(&mut app, saved.clone(), "sky.jpg");
        assert!(sky > plain + 30.0, "the export carries the mask, two stops up: {sky} vs {plain}");
    }

    /// A face mask that names no raster yet (a proposal's `face` target) goes
    /// through the same resolve step as a Lightroom AI mask
    /// (`pipeline::resolve_develop_masks`): drawn on a worker after the open —
    /// into the canvas, its saved mark and its undo head — and on an export's
    /// own copy; when no face is found it is taken out and the status line
    /// says why (`DevelopMasks::warning`).
    ///
    /// MUTATION THIS CATCHES: gate the open's resolve on `unresolved_ai_masks`
    /// again (a face intent alone never starts it), drop `fill_face_intents`
    /// from the landing, or the export's face-intent count, and an assertion
    /// below fails.
    #[test]
    fn a_face_intent_without_a_raster_is_resolved_like_an_ai_mask_on_open_and_on_export() {
        let dir = std::env::temp_dir().join(format!("autoshade-gui-face-intent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (src, bare) = (dir.join("_gui_face_intent.jpg"), dir.join("_gui_face_intent_none.jpg"));
        let saved = EditRecipe { masks: vec![face_intent()], ..Default::default() };
        let mut devs = Vec::new();
        for p in [&src, &bare] {
            image::RgbImage::from_pixel(32, 24, image::Rgb([60, 60, 60])).save(p).unwrap();
            let dev = autoshade::store::develop_dir(p);
            let _ = std::fs::remove_dir_all(&dev);
            std::fs::create_dir_all(&dev).unwrap();
            std::fs::write(autoshade::store::recipe_target(p), serde_json::to_string(&saved).unwrap()).unwrap();
            devs.push(dev);
        }
        let out = std::env::temp_dir().join(format!("autoshade-gui-face-intent-out-{}", std::process::id()));
        std::fs::create_dir_all(&out).unwrap();
        let alpha_png = std::env::temp_dir().join(format!("autoshade-gui-ai-alpha-{}.png", std::process::id()));
        let mut scrub = vec![dir, out.clone(), alpha_png];
        scrub.extend(devs);
        let _scrub = Scrub(scrub);
        let mut app = AutoShadeApp { ai_mask_stub: Some(white_alpha_runner), ..Default::default() };
        let ctx = egui::Context::default();
        let land = |app: &mut AutoShadeApp| {
            let start = std::time::Instant::now();
            while app.busy || app.open_in_flight {
                assert!(start.elapsed() < std::time::Duration::from_secs(60), "never landed: {}", app.status);
                std::thread::sleep(std::time::Duration::from_millis(20));
                app.poll_workers(&ctx);
            }
        };
        app.open_path(src.clone());
        land(&mut app);
        let raster = |r: &EditRecipe| match r.masks.first().map(|m| (&m.mask, m.role)) {
            Some((autoshade::recipe::MaskGeometry::Bitmap { path }, autoshade::recipe::MaskRole::Face)) => path.clone(),
            other => panic!("the face mask is not there: {other:?}"),
        };
        assert!(!raster(&app.recipe).is_empty(), "the open card's face mask has its raster: {}", app.status);
        assert_eq!(raster(&app.saved_recipe), raster(&app.recipe), "a raster is not an edit: ● stays dark");
        assert_eq!(raster(&app.committed.recipe), raster(&app.recipe), "and Ctrl+Z does not take it away");
        assert_eq!(app.status, trf(Lang::En, "Face masks ×{n} outlined on this computer", &[("n", "1")]));
        // Export: a card whose face mask still names no raster is drawn on
        // the export's copy, so the jpg carries it.
        let mean = |p: &std::path::Path| {
            let img = image::open(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())).to_luma8();
            img.pixels().map(|px| f64::from(px.0[0])).sum::<f64>() / f64::from(img.width() * img.height())
        };
        let export = |app: &mut AutoShadeApp, recipe: EditRecipe, name: &str| {
            app.recipe = recipe;
            assert!(app.start_render_to(out.join(name), OutName::Numbered), "{}", app.status);
            land(app);
            mean(&out.join(name))
        };
        let plain = export(&mut app, EditRecipe::default(), "plain.jpg");
        let face = export(&mut app, saved.clone(), "face.jpg");
        assert!(face > plain + 30.0, "the export carries the face mask, two stops up: {face} vs {plain}");
        // No face found: the intent is taken out and the line says why.
        let mut app = AutoShadeApp { ai_mask_stub: Some(no_face_runner), ..Default::default() };
        app.open_path(bare.clone());
        land(&mut app);
        assert!(app.recipe.masks.is_empty(), "a face mask with no face to stand on is taken out: {:?}", app.recipe.masks);
        assert!(app.saved_recipe.masks.is_empty(), "from the saved mark too, so ● stays dark");
        let why = "\"Face\" left out (no face was found in this photo)";
        assert!(app.status.contains(why), "the status line names the mask and the reason: {}", app.status);
        assert!(
            app.status.starts_with(&trf(Lang::En, "Some masks could not be drawn, so they are not applied: {why}", &[("why", "")])),
            "{}",
            app.status
        );
    }

    /// The canvas panes of one whole window — bars, strips, both side
    /// panels around the canvas, as the app lays them — `size` big, with an
    /// After texture of `after` px and a Before of `before` px (`None`: not
    /// there yet). The last of three frames' panes, Before first.
    fn canvas_panes(
        app: &mut AutoShadeApp,
        size: egui::Vec2,
        after: Option<[usize; 2]>,
        before: Option<[usize; 2]>,
    ) -> Vec<crate::canvas::PaneDrawn> {
        use crate::canvas::PANES;
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
        let tex = |name: &str, [w, h]: [usize; 2]| {
            let px = vec![egui::Color32::from_rgb(90, 120, 160); w * h];
            ctx.load_texture(name, egui::ColorImage { size: [w, h], pixels: px }, egui::TextureOptions::LINEAR)
        };
        app.after_tex = after.map(|s| tex("after", s));
        app.before_tex = before.map(|s| tex("before", s));
        for _ in 0..3 {
            PANES.with_borrow_mut(Vec::clear);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                app.upd_top_bar(ctx);
                app.upd_status_bar(ctx);
                app.upd_strips_and_side_panels(ctx);
                app.upd_central(ctx);
            });
        }
        let mut panes = PANES.with_borrow(Clone::clone);
        panes.sort_by_key(|p| !p.before);
        panes
    }

    /// Single view: the picture stands in the MIDDLE of its pane — a portrait
    /// in a wide pane centred left to right, a panorama in a tall one top to
    /// bottom — in every mode (they share one canvas, `after_view`), and the
    /// pane is the same box before the first frame lands (the spinner) as
    /// after, so nothing jumps when it does.
    ///
    /// MUTATION THIS CATCHES: the image rect placed at the box's top-left
    /// (`Rect::from_min_size(pane.image_box.min, disp)` — the old
    /// `allocate_exact_size` layout, a portrait glued to the left edge with
    /// the right of the canvas empty) fails the centre checks.
    #[test]
    fn a_picture_stands_centred_in_its_pane_in_single_view() {
        let size = egui::vec2(1400.0, 900.0);
        for mode in Mode::ALL {
            let mut app = app_with_every_button(Lang::En);
            app.mode = mode;
            app.view_mode = ViewMode::AfterOnly;
            for (what, tex) in [("portrait", [400, 600]), ("panorama", [2000, 200])] {
                let panes = canvas_panes(&mut app, size, Some(tex), None);
                let [after] = panes.as_slice() else { panic!("{mode:?} {what}: one pane, got {panes:?}") };
                let (bx, img) = (after.pane.image_box, after.image.expect("the picture was drawn"));
                assert!((img.center().x - bx.center().x).abs() <= 0.5, "{mode:?} {what}: {img:?} is not centred across {bx:?}");
                assert!((img.center().y - bx.center().y).abs() <= 0.5, "{mode:?} {what}: {img:?} is not centred down {bx:?}");
                assert!(bx.expand(0.5).contains_rect(img), "{mode:?} {what}: {img:?} leaves its box {bx:?}");
                if what == "portrait" {
                    assert!(img.width() + 100.0 < bx.width(), "{mode:?}: a portrait leaves room left and right: {img:?} in {bx:?}");
                } else {
                    assert!(img.height() + 100.0 < bx.height(), "{mode:?}: a panorama leaves room above and below: {img:?} in {bx:?}");
                }
                // The first frame still in flight: the same pane, empty.
                let waiting = canvas_panes(&mut app, size, None, None);
                let [w] = waiting.as_slice() else { panic!("{mode:?}: one pane while waiting, got {waiting:?}") };
                assert_eq!(
                    (w.pane.caption, w.pane.image_box),
                    (after.pane.caption, after.pane.image_box),
                    "{mode:?}: the pane moves when the picture lands"
                );
                assert!(w.image.is_none());
            }
        }
    }

    /// Side by side: the Before and the After picture stand at ONE top and
    /// ONE size — in both languages (the After caption's hint and buttons
    /// are much longer than the Before's label), at the narrowest window the
    /// app allows and a wide one, at fit and zoomed in on a texture small
    /// enough for the 4× fit cap to bite, and while a draft texture stands
    /// for a larger full frame. Every caption stays inside its own half.
    ///
    /// MUTATIONS THIS CATCHES: a caption row whose height follows what it
    /// holds (the old Before label vs the After's button row — the After
    /// picture pushed down) fails the top check; the Before sized by
    /// `fit_in` (cap 4× always) while the After drops the cap past fit, or
    /// either laid at its texture's size instead of the frame's, fails the
    /// size check.
    #[test]
    fn the_before_and_after_pictures_stand_at_one_top_and_one_size() {
        // (case, After texture, Before texture, stands for, zoom)
        let cases = [
            ("fit", [1200_usize, 800], [1200_usize, 800], None, 1.0_f32),
            ("small, zoomed in", [60, 40], [60, 40], None, 3.0),
            ("draft", [300, 200], [1200, 800], Some(egui::vec2(1200.0, 800.0)), 1.0),
        ];
        for lang in [Lang::En, Lang::Zh] {
            for size in [egui::vec2(980.0, 620.0), egui::vec2(1800.0, 1100.0)] {
                for (case, after, before, stands_for, zoom) in cases {
                    let at = format!("{lang:?} {}px {case}", size.x);
                    let mut app = app_with_every_button(lang);
                    app.view_mode = ViewMode::SideBySide;
                    app.draft.stands_for = stands_for;
                    (app.zoom, app.zoom_target) = (zoom, zoom);
                    let panes = canvas_panes(&mut app, size, Some(after), Some(before));
                    let [b, a] = panes.as_slice() else { panic!("{at}: two panes, got {panes:?}") };
                    assert!(b.before && !a.before, "{at}: {panes:?}");
                    let (bi, ai) = (b.image.expect("Before drawn"), a.image.expect("After drawn"));
                    assert!((bi.top() - ai.top()).abs() <= 0.5, "{at}: Before top {} vs After top {}", bi.top(), ai.top());
                    assert!((bi.size() - ai.size()).length() <= 0.5, "{at}: Before {:?} vs After {:?}", bi.size(), ai.size());
                    assert_eq!(b.pane.caption.height(), a.pane.caption.height(), "{at}: one caption height");
                    for (name, p, img) in [("Before", b, bi), ("After", a, ai)] {
                        let bx = p.pane.image_box;
                        assert!(bx.expand(0.5).contains_rect(img), "{at}: the {name} picture {img:?} leaves its box {bx:?}");
                        assert!((img.center().x - bx.center().x).abs() <= 0.5, "{at}: the {name} picture is not centred in its half");
                    }
                    // The halves stand side by side inside the window: no
                    // caption pushed one into the other or past the edge.
                    assert!(b.pane.caption.right() < a.pane.caption.left(), "{at}: the halves overlap");
                    assert!(a.pane.caption.right() <= size.x + 0.5, "{at}: the After half ends past the window: {:?}", a.pane.caption);
                    assert!((b.pane.caption.width() - a.pane.caption.width()).abs() <= 0.5, "{at}: the halves differ in width");
                }
            }
        }
    }

    /// The radial's rotation is RIGID in pixels on the canvas too: on a 3:2
    /// view, the outline the canvas draws is where the engine's hard edge
    /// renders, every axis knob sits on that edge, and the grip dragged to a
    /// pixel bearing β sets the angle β + 90 (the grip is parked past the top
    /// end of the second axis).
    ///
    /// Aimed at the old normalised-space rotation in the outline, the knobs
    /// and the grip's `atan2`, which on a 3:2 frame is a shear in pixels.
    #[test]
    fn the_canvas_draws_and_drags_a_turned_radial_in_pixels() {
        let (w, h) = (300u32, 200u32);
        let g = MaskGeometry::Radial {
            top: 0.3, left: 0.25, bottom: 0.6, right: 0.65, feather: 0.0, roundness: 0.0, flipped: false, angle: 40.0,
            midpoint: 50.0, mask_version: 2,
        };
        let frame = autoshade::render::RadialFrame::of(&g, w as f32 / h as f32).unwrap();
        let reference = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([128, 128, 128])));
        let cov = autoshade::render::mask_coverage(
            &autoshade::recipe::LocalAdjustment { mask: g.clone(), ..Default::default() },
            &reference,
            autoshade::render::MaskFrame::AsRendered,
        );
        let at = |(nx, ny): (f32, f32)| cov.get_pixel((nx * w as f32) as u32, (ny * h as f32) as u32)[0];
        let (cx, cy) = frame.centre();
        let toward = |(x, y): (f32, f32), k: f32| (cx + (x - cx) * k, cy + (y - cy) * k);
        for p in radial_outline(frame) {
            assert_eq!(at(toward(p, 0.93)), 255, "just inside the drawn outline at {p:?}");
            assert_eq!(at(toward(p, 1.07)), 0, "just outside the drawn outline at {p:?}");
        }
        // The knobs, through an identity view of the same 3:2 shape.
        let xf = ViewXform {
            rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32)),
            uv: egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
        };
        let knobs = mask_handle_points(&g, w as f32 / h as f32, &|x, y| (x, y), xf);
        assert_eq!(knobs.len(), 6);
        for (id, pos) in &knobs {
            let (u, v) = frame.to_local(pos.x / w as f32, pos.y / h as f32);
            let rho = (u * u + v * v).sqrt();
            match id {
                1..=4 => assert!((rho - 1.0).abs() < 1e-3, "knob {id} at ρ = {rho}"),
                5 => assert!((rho - 1.36).abs() < 1e-3, "the grip at ρ = {rho}"),
                _ => assert!(rho < 1e-4, "the centre knob at ρ = {rho}"),
            }
        }
        for beta in [-150.0f32, -90.0, -20.0, 0.0, 35.0, 90.0, 170.0] {
            let (s, c) = beta.to_radians().sin_cos();
            // 80 px out along the pixel bearing β.
            let p = (cx + 80.0 * c / w as f32, cy + 80.0 * s / h as f32);
            let mut want = (beta + 90.0).rem_euclid(360.0);
            if want > 180.0 {
                want -= 360.0;
            }
            let got = radial_grip_angle(frame, p);
            assert!((got - want).abs() < 1e-3, "bearing {beta}: angle {got}, want {want}");
        }
    }

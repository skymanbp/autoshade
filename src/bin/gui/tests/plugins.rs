    /// A plug-in's switch: on it joins the photo at its defaults, off it
    /// stays with its sliders kept, on again they are back; one more than a
    /// photo takes is refused. Catches: an off switch that forgets the
    /// sliders, or a second copy added on the way back.
    #[test]
    fn a_plugins_switch_keeps_its_sliders() {
        use crate::panels::plugins::switch;
        let module = |name: &str| autoshade::custom::Module {
            format: autoshade::custom::FORMAT,
            name: name.into(),
            title: "Dim".into(),
            description: String::new(),
            params: vec![autoshade::custom::Param { name: "k".into(), title: "How much".into(), lo: 0.0, hi: 1.0, default: 0.5, ..Default::default() }],
            script: "out = src * k".into(),
            made: 1,
        };
        let m = module("dim");
        let mut list = Vec::new();
        assert!(switch(&mut list, &m, true));
        list[0].values[0] = 0.8;
        assert!(switch(&mut list, &m, false));
        assert!(!list[0].on);
        assert!(switch(&mut list, &m, true));
        assert_eq!((list.len(), list[0].on, list[0].values[0]), (1, true, 0.8));
        for i in 1..autoshade::custom::applied::APPLIED_MAX {
            assert!(switch(&mut list, &module(&format!("m{i}")), true));
        }
        assert!(!switch(&mut list, &module("one-more"), true));
    }

    /// The section stands once in each mode's column — Portraits holds the
    /// Develop panel below its own. Catches: a mode left without it, or one
    /// that draws it twice.
    #[test]
    fn the_plugins_section_is_in_every_modes_panel() {
        for mode in [Mode::Landscape, Mode::Portraits, Mode::Normal] {
            let mut app = app_with_every_button(crate::i18n::Lang::En);
            app.mode = mode;
            let texts = tall_frame(&mut app, |a, ui| a.controls_column(ui));
            assert_eq!(texts.iter().filter(|t| t.starts_with("Plug-ins")).count(), 1, "{mode:?}");
        }
    }

    /// A colour taken for a plug-in: its hue lands, a tint of nothing is
    /// raised so the pick is seen, a tint the user set is left alone; a grey
    /// has no hue and keeps the tool in hand. Catches: a pick that changes
    /// nothing on screen, and a grey read as red.
    #[test]
    fn a_picked_colour_reaches_the_plugin() {
        use crate::panels::plugins::hue_of;
        assert_eq!(hue_of([0.5, 0.5, 0.5]), None);
        assert!((hue_of([0.1, 0.2, 0.9]).unwrap() - 232.5).abs() < 0.5);
        let mut app = app_with_plugin();
        app.plugins.picking = Some(("glow".into(), false));
        assert!(app.tool_armed());
        app.pick_plugin_hue([0.4, 0.4, 0.4]);
        assert!(app.plugins.picking.is_some(), "a grey spot keeps the eyedropper");
        app.pick_plugin_hue([0.0, 1.0, 0.0]);
        assert_eq!(app.recipe.modules[0].values[1..3], [120.0, 60.0]);
        assert!(app.plugins.picking.is_none() && app.dirty);
        app.recipe.modules[0].values[2] = 10.0;
        app.plugins.picking = Some(("glow".into(), false));
        app.pick_plugin_hue([1.0, 0.0, 0.0]);
        assert_eq!(app.recipe.modules[0].values[1..3], [0.0, 10.0]);
    }

    fn band_values(around: bool, four: [f64; 4]) -> (autoshade::custom::Band, Vec<f64>) {
        (autoshade::custom::Band { at: 0, around }, four.to_vec())
    }

    /// Each part of a band's strip moves what it stands for: an edge takes its
    /// soft end along and stops at the other, the middle keeps the width and
    /// goes across red, a mark softens its own edge only. Catches: a handle
    /// that moves the other side, and a band torn open at red.
    #[test]
    fn a_bands_handles_move_their_own_part() {
        use crate::panels::band::{around_hue, drag, grip_at, weight, Grip};
        let (lights, start) = band_values(false, [30.0, 40.0, 80.0, 90.0]);
        let moved = |b: &autoshade::custom::Band, v: &[f64], g: Grip, x: f64| {
            let mut v = v.to_vec();
            drag(b, &mut v, g, x);
            v
        };
        assert_eq!(grip_at(&lights, &start, 41.0, 3.0, false), Grip::Edge(false));
        assert_eq!(grip_at(&lights, &start, 60.0, 3.0, false), Grip::Middle(20.0));
        assert_eq!(grip_at(&lights, &start, 88.0, 3.0, true), Grip::Soft(true));
        assert_eq!(moved(&lights, &start, Grip::Edge(false), 60.0), [50.0, 60.0, 80.0, 90.0]);
        assert_eq!(moved(&lights, &start, Grip::Edge(false), 95.0), [70.0, 80.0, 80.0, 90.0]);
        assert_eq!(moved(&lights, &start, Grip::Middle(20.0), 100.0), [50.0, 60.0, 100.0, 100.0]);
        assert_eq!(moved(&lights, &start, Grip::Soft(false), 10.0), [10.0, 40.0, 80.0, 90.0]);
        let (hues, mut red) = band_values(true, [0.0, 0.0, 360.0, 360.0]);
        assert_eq!(moved(&hues, &red, Grip::Edge(true), 60.0), [0.0, 0.0, 60.0, 60.0]);
        assert_eq!((grip_at(&hues, &red, 359.0, 5.0, false), grip_at(&hues, &red, 2.0, 5.0, false)), (Grip::Edge(true), Grip::Edge(false)));
        assert_eq!(weight(&hues, &red, 200.0), 1.0);
        around_hue(&hues, &mut red, 10.0);
        assert_eq!(red, [335.0, 350.0, 30.0, 45.0]);
        assert_eq!((weight(&hues, &red, 5.0), weight(&hues, &red, 180.0)), (1.0, 0.0));
        assert_eq!(grip_at(&hues, &red, 0.0, 5.0, false), Grip::Middle(10.0));
        assert_eq!(moved(&hues, &red, Grip::Middle(10.0), 60.0), [35.0, 50.0, 90.0, 105.0]);
        assert_eq!(moved(&hues, &red, Grip::Soft(true), 100.0), [335.0, 350.0, 30.0, 100.0]);
    }

    /// The eyedropper of the band sets the band and leaves the tint, and the
    /// drawn strip follows the pointer. Catches: the two eyedroppers crossed,
    /// and a strip that cannot be dragged.
    #[test]
    fn a_plugins_band_is_dragged_and_picked() {
        use autoshade::custom::{Param, Role};
        let mut app = app_with_plugin();
        let mut m = app.recipe.modules[0].module.clone();
        for (k, default) in [0.0, 0.0, 360.0, 360.0].into_iter().enumerate() {
            m.params.push(Param { name: format!("h{k}"), title: "Hues".into(), lo: 0.0, hi: 360.0, default, role: Some(Role::Hues), ..Default::default() });
        }
        app.recipe.modules = vec![autoshade::custom::applied::Applied::new(m)];
        app.plugins.picking = Some(("glow".into(), true));
        app.pick_plugin_hue([0.0, 1.0, 0.0]);
        assert_eq!(app.recipe.modules[0].values[1..], [0.0, 0.0, 0.0, 0.0, 0.0, 85.0, 100.0, 140.0, 155.0]);

        let ctx = egui::Context::default();
        let band = autoshade::custom::Band { at: 0, around: false };
        let mut v = vec![0.0, 0.0, 100.0, 100.0];
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 200.0))), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::Area::new("strip".into()).fixed_pos(egui::pos2(0.0, 0.0)).show(ctx, |ui| {
                    crate::panels::band::band_strip(ui, crate::i18n::Lang::En, "Light", &band, &mut v, [0.0, 0.0, 100.0, 100.0], 208.0);
                });
            });
        };
        let at = |x: f32| egui::pos2(4.0 + x * 2.0, 20.0);
        let button = |x: f32, pressed| egui::Event::PointerButton { pos: at(x), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        // An area is laid once unseen before it takes the pointer.
        frame(vec![]);
        frame(vec![egui::Event::PointerMoved(at(1.0))]);
        frame(vec![]);
        frame(vec![button(1.0, true)]);
        frame(vec![egui::Event::PointerMoved(at(20.0))]);
        frame(vec![egui::Event::PointerMoved(at(40.0))]);
        frame(vec![button(40.0, false)]);
        assert_eq!(v, [40.0, 40.0, 100.0, 100.0]);
    }

    /// The point tool sets the plug-in's two sliders to where the photo is
    /// pressed, stays in hand to be moved again, and goes with the other
    /// tools. Catches: across and down swapped, and a tool Esc leaves armed.
    #[test]
    fn a_point_placed_on_the_photo_reaches_the_plugin() {
        let mut app = app_with_plugin();
        app.dirty = false;
        app.plugins.placing = Some("glow".into());
        assert!(app.tool_armed());
        app.place_plugin_point((0.25, 0.75));
        assert_eq!(app.recipe.modules[0].values[4..6], [0.25, 0.75]);
        assert!(app.dirty && app.plugins.placing.is_some());
        app.place_plugin_point((1.0, 0.0));
        assert_eq!(app.recipe.modules[0].values[4..6], [1.0, 0.0]);
        app.disarm_tools();
        assert!(app.plugins.placing.is_none() && !app.tool_armed());
    }

    /// The same through the mouse, on a zoomed canvas: a click puts the point
    /// under the pointer, a drag takes it along. Catches: a point that lands
    /// where the click would be on the whole photo.
    #[test]
    fn a_click_and_a_drag_place_the_point_under_the_pointer() {
        let mut app = app_with_plugin();
        app.plugins.placing = Some("glow".into());
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(400.0, 200.0));
        let xf = ViewXform { rect, uv: egui::Rect::from_min_max(egui::pos2(0.5, 0.0), egui::pos2(1.0, 0.5)) };
        let ctx = egui::Context::default();
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 400.0))), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let resp = ui.interact(rect, ui.id().with("canvas"), egui::Sense::click_and_drag());
                    app.handle_plugin_point(ui, &resp, xf);
                });
            });
            [app.recipe.modules[0].values[4], app.recipe.modules[0].values[5]]
        };
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let (a, b) = (egui::pos2(300.0, 100.0), egui::pos2(400.0, 200.0));
        frame(vec![]);
        assert_eq!(frame(vec![egui::Event::PointerMoved(a)]), [0.0, 0.0], "a hover places nothing");
        frame(vec![button(a, true)]);
        assert_eq!(frame(vec![button(a, false)]), [0.75, 0.125]);
        frame(vec![button(a, true)]);
        assert_eq!(frame(vec![egui::Event::PointerMoved(b)]), [0.875, 0.375]);
    }

    /// The brush session begun for a plug-in ends in its area and in no mask;
    /// begun again it starts from that area; Esc keeps what was there.
    /// Catches: strokes for a plug-in landing in the mask list, and an area
    /// lost by looking at it.
    #[test]
    fn painting_for_a_plugin_makes_its_area_not_a_mask() {
        let mut app = app_with_plugin();
        app.base_preview = Some(std::sync::Arc::new(image::DynamicImage::new_rgb8(64, 48)));
        app.start_plugin_brush("glow");
        assert_eq!(app.plugins.brush.as_deref(), Some("glow"));
        app.mask_brush_gray.as_mut().unwrap().put_pixel(10, 10, image::Luma([255]));
        app.commit_mask_brush();
        assert!(app.recipe.masks.is_empty() && app.mask_brush.is_none() && app.plugins.brush.is_none());
        let area = app.recipe.modules[0].area.clone().expect("an area");
        app.start_plugin_brush("glow");
        assert_eq!(app.mask_brush_gray.as_ref().unwrap().get_pixel(10, 10).0, [255]);
        app.disarm_tools();
        assert!(app.plugins.brush.is_none());
        assert_eq!(app.recipe.modules[0].area.as_ref(), Some(&area));
        app.start_plugin_brush("glow");
        app.mask_brush_gray.as_mut().unwrap().put_pixel(10, 10, image::Luma([0]));
        app.commit_mask_brush();
        assert_eq!(app.recipe.modules[0].area, None, "all erased is the whole photo");
    }

    /// Looking at a plug-in's light alone is a view: it ends with the tools
    /// and asks for the picture again. Catches: a peek that outlives them.
    #[test]
    fn a_peek_ends_with_the_tools() {
        let mut app = app_with_plugin();
        app.plugins.peek = Some("glow".into());
        app.dirty = false;
        app.disarm_tools();
        assert!(app.plugins.peek.is_none() && app.dirty);
        app.dirty = false;
        app.disarm_tools();
        assert!(!app.dirty, "nothing to end asks for nothing");
    }

    fn app_with_plugin() -> AutoShadeApp {
        use autoshade::custom::{Param, Role};
        let mut app = app_with_every_button(crate::i18n::Lang::En);
        app.disarm_tools();
        app.recipe.masks.clear();
        let p = |name: &str, hi: f64, role| Param { name: name.into(), title: name.into(), lo: 0.0, hi, default: 0.0, role, ..Default::default() };
        let m = autoshade::custom::Module {
            format: autoshade::custom::FORMAT,
            name: "glow".into(),
            title: "Glow".into(),
            description: String::new(),
            params: vec![p("k", 1.0, None), p("hue", 360.0, Some(Role::Hue)), p("tint", 100.0, Some(Role::Tint)), p("only", 1.0, Some(Role::Peek)), p("px", 1.0, Some(Role::Across)), p("py", 1.0, Some(Role::Down))],
            script: "out = src * (1 + k + hue + tint + only + px + py)".into(),
            made: 1,
        };
        assert!(crate::panels::plugins::switch(&mut app.recipe.modules, &m, true));
        app
    }

    /// A tool's painted area has its 🗑 beside the brush, and none while there
    /// is nothing to clear. Catches: a clear that cannot be reached, or one
    /// that stands on an empty tool.
    #[test]
    fn a_painted_area_has_its_clear_beside_the_brush() {
        for painted in [false, true] {
            let alpha = if painted { 160 } else { 0 };
            let mut app = AutoShadeApp { paint_owner: BrushOwner::Adjust, ..Default::default() };
            app.mask_paint = Some(image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 64, 64, alpha])));
            app.paint_mask_changed(None);
            crate::buttons::DRAWN.take();
            tall_frame(&mut app, |a, ui| a.brush_row(ui, BrushOwner::Adjust));
            assert_eq!(crate::buttons::DRAWN.take().iter().any(|d| d.label == "🗑"), painted);
        }
    }

    /// No two controls of a mode's window answer to one id: they would share
    /// a hover and a drag. egui says so in words on the picture.
    #[test]
    fn no_two_controls_share_an_id() {
        for mode in [Mode::Landscape, Mode::Portraits, Mode::Normal] {
            let mut app = app_with_every_button(crate::i18n::Lang::En);
            app.mode = mode;
            let ctx = egui::Context::default();
            crate::theme::install_fonts(&ctx);
            crate::theme::install_theme(&ctx, crate::theme::ThemePref::Dark);
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 16_000.0))), ..Default::default() };
                let out = ctx.run(input, |ctx| {
                    crate::side_panel::controls_side_panel(ctx, |ui| app.controls_column(ui));
                });
                let all: Vec<_> = out.shapes.iter().filter_map(|c| if let egui::Shape::Text(t) = &c.shape { Some((t.galley.text(), t.pos)) } else { None }).collect();
                if let Some((what, at)) = all.iter().find(|(t, _)| t.contains("use of widget")) {
                    let near: Vec<_> = all.iter().filter(|(_, p)| (p.y - at.y).abs() < 60.0).collect();
                    panic!("{mode:?}: {what} at {at:?}, among {near:?}");
                }
            }
        }
    }

    /// The plug-ins that come with the app are in the section and in the
    /// Workshop's list, in the window's language, and the Workshop offers no ✕
    /// for them. Catches: an English word in the Chinese window, and a delete
    /// that can only be refused.
    #[test]
    fn the_shipped_plugins_are_listed_in_the_windows_language() {
        use autoshade::custom::shipped;
        let zh = crate::i18n::Lang::Zh;
        for m in shipped::all() {
            let presets = shipped::presets(&m.name).iter().map(|p| &p.title);
            let choices = m.params.iter().flat_map(|p| &p.choices).filter(|c| c.parse::<u32>().is_err());
            for s in [&m.title, &m.description].into_iter().chain(m.params.iter().map(|p| &p.title)).chain(choices).chain(presets) {
                assert_ne!(plugin_word(zh, s), s, "no Chinese for it");
            }
        }
        let mut app = app_with_every_button(zh);
        app.workshop.view.modules.rows = shipped::all().cloned().map(crate::panels::workshop_modules::Row::Ok).collect();
        app.workshop.view.modules.read = true;
        let glow = shipped::find("highlight-bloom").unwrap();
        assert!(crate::panels::plugins::switch(&mut app.recipe.modules, glow, true));
        let texts = tall_frame(&mut app, |a, ui| {
            a.dev_plugins(ui);
        });
        for word in ["高光柔光", "光束", "星芒光条", "发光的亮度", "柔和光晕", "漫射"] {
            assert!(texts.iter().any(|t| t.contains(word)), "{word}: {texts:?}");
        }
        app.workshop.view.modules.on = true;
        for (own, crosses) in [(false, 0), (true, 1)] {
            if own {
                app.workshop.view.modules.rows.push(crate::panels::workshop_modules::Row::Ok(autoshade::custom::Module { title: "Mine".into(), ..glow.clone() }));
            }
            crate::buttons::DRAWN.take();
            tall_frame(&mut app, |a, ui| {
                let now = crate::panels::workshop_builtin::BenchNow { letters: Vec::new(), canvas: None, busy: false };
                crate::panels::workshop_modules::modules_fold(ui, zh, &mut a.workshop.view.modules, &now, &mut Vec::new());
            });
            assert_eq!(crate::buttons::DRAWN.take().iter().filter(|d| d.label == "✕").count(), crosses);
        }
    }

    /// Not a check — the camera: run by name, ignored tests included, with
    /// `AUTOSHADE_SHOT_DIR=<dir>`, it writes the Plug-ins section with one
    /// plug-in on and one off, in both languages.
    #[test]
    #[ignore = "writes PNGs for a person to look at"]
    fn plugins_screenshot() {
        let dir = std::path::PathBuf::from(std::env::var("AUTOSHADE_SHOT_DIR").expect("AUTOSHADE_SHOT_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Zh] {
            let param = |name: &str, title: &str| autoshade::custom::Param { name: name.into(), title: title.into(), lo: 0.0, hi: 1.0, default: 0.5, ..Default::default() };
            let module = |name: &str, title: &str| autoshade::custom::Module {
                format: autoshade::custom::FORMAT,
                name: name.into(),
                title: title.into(),
                description: String::new(),
                params: vec![param("k", "Strength"), param("size", "Glow size")],
                script: "out = src * k * size".into(),
                made: 1,
            };
            let mut app = app_with_every_button(lang);
            // The real module when the shot is asked for one, else a small one.
            let on = std::env::var("AUTOSHADE_SHOT_MODULE")
                .map(|f| serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap())
                .unwrap_or_else(|_| module("glow", "Highlight glow"));
            app.workshop.view.modules.rows = vec![crate::panels::workshop_modules::Row::Ok(on.clone()), crate::panels::workshop_modules::Row::Ok(module("rays", "Light beams"))];
            app.workshop.view.modules.read = true;
            assert!(crate::panels::plugins::switch(&mut app.recipe.modules, &on, true));
            let w = 320.0;
            let (img, out, panel) = controls_shot(&mut app, crate::theme::ThemePref::Dark, egui::vec2(w + 40.0, 16_000.0), w, 2.0, 6);
            let items = probe_items(&out.shapes, panel, None);
            let find = |t: &str| items.iter().find(|(_, s, _)| s.contains(t)).unwrap_or_else(|| panic!("{t:?} drawn")).2;
            let (top, bottom) = (find(tr(lang, "Plug-ins")).top() - 10.0, find(tr(lang, "Lens Blur")).top() - 10.0);
            let crop = image::imageops::crop_imm(&img, 0, (top * 2.0) as u32, (panel.right() * 2.0) as u32, ((bottom - top) * 2.0) as u32);
            crop.to_image().save(dir.join(format!("plugins-{lang:?}.png"))).unwrap();
        }
    }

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
            params: vec![autoshade::custom::Param { name: "k".into(), title: "How much".into(), lo: 0.0, hi: 1.0, default: 0.5 }],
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

    /// The section stands in all three modes' panels, with every module's
    /// name on it. Catches: a mode left without it.
    #[test]
    fn the_plugins_section_is_in_every_modes_panel() {
        for (file, src) in [
            ("develop", include_str!("../panels/develop.rs")),
            ("normal", include_str!("../panels/normal.rs")),
            ("portrait", include_str!("../panels/portrait.rs")),
        ] {
            assert_eq!(src.matches("self.dev_plugins(ui)").count(), 1, "{file}");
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
            let param = |name: &str, title: &str| autoshade::custom::Param { name: name.into(), title: title.into(), lo: 0.0, hi: 1.0, default: 0.5 };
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
            let on = module("glow", "Highlight glow");
            app.workshop.view.modules.rows = vec![crate::panels::workshop_modules::Row::Ok(on.clone()), crate::panels::workshop_modules::Row::Ok(module("rays", "Light beams"))];
            app.workshop.view.modules.read = true;
            assert!(crate::panels::plugins::switch(&mut app.recipe.modules, &on, true));
            let w = 320.0;
            let (img, out, panel) = controls_shot(&mut app, crate::theme::ThemePref::Dark, egui::vec2(w + 40.0, 16_000.0), w, 2.0, 6);
            let items = probe_items(&out.shapes, panel, None);
            let find = |t: &str| items.iter().find(|(_, s, _)| s.contains(t)).unwrap_or_else(|| panic!("{t:?} drawn")).2;
            let (top, bottom) = (find(tr(lang, "Plug-ins")).top() - 10.0, find("Light beams").bottom() + 70.0);
            let crop = image::imageops::crop_imm(&img, 0, (top * 2.0) as u32, (panel.right() * 2.0) as u32, ((bottom - top) * 2.0) as u32);
            crop.to_image().save(dir.join(format!("plugins-{lang:?}.png"))).unwrap();
        }
    }

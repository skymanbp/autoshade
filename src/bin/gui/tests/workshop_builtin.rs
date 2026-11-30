// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the
// Workshop's BUILT-IN modules in the window — the two-photo composite's row
// at the top of the modules fold with the switch off and on, its Run through
// the plan card and its Measure, neither asking the planner nor spending a
// paid call, the line the row says while it cannot run, its words in both
// languages, and its camera. The pair tools faked (`tests/workshop_pair.rs`);
// no planner is reachable (its address refuses), no model, no native dialog.

    use autoshade::custom::builtin as wsb;

    /// The composite's choices as its row starts, with photo B chosen and
    /// `area`.
    fn ws_builtin_choices(area: autoshade::pair::Area) -> wsb::Choices {
        wsb::Choices { photo: Some("B".into()), area, ..wsb::find("composite").unwrap().defaults() }
    }

    /// The step the composite's button `title` builds from `c`.
    fn ws_builtin_step(title: &str, c: &wsb::Choices) -> autoshade::workshop::Step {
        let b = wsb::find("composite").unwrap();
        (b.buttons.iter().find(|x| x.title == title).unwrap().build)(c).expect("a step")
    }

    /// The rows the fold drew at the latest frame.
    fn ws_builtin_rows() -> Vec<String> {
        crate::panels::workshop_modules::FOLD_ROWS.with_borrow(Clone::clone)
    }

    /// The built-in row stands first in the fold with the switch off — the
    /// line saying the written modules are off under it, no written module
    /// read — and first again with the switch on, the written modules after
    /// it. Catches: the built-in hidden behind the switch, or drawn after the
    /// written modules.
    #[test]
    fn ws_builtin_the_row_stands_first_with_the_switch_off_and_on() {
        let m = ws_tool_saved("builtin-first");
        let (mut app, ctx, _scrub, _b) = ws_tool_app("builtin-first", "http://127.0.0.1:1", false);
        let mut frame = 0;
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 2);
        let rows = ws_builtin_rows();
        assert_eq!(rows.first().map(String::as_str), Some("composite"), "{rows:?}");
        assert!(rows.contains(&"switch-off".to_string()) && !rows.contains(&m.0), "off: the line, no written module: {rows:?}");
        app.workshop.view.modules.on = true;
        assert!(ws_until(&ctx, &mut app, &mut frame, |_| ws_builtin_rows().contains(&m.0)), "{:?}", ws_builtin_rows());
        let rows = ws_builtin_rows();
        assert_eq!(rows.first().map(String::as_str), Some("composite"), "on: {rows:?}");
        assert!(!rows.contains(&"switch-off".to_string()));
    }

    /// Run puts the composite on the plan card in the words a planner's
    /// composite gets, nothing before the yes; Continue makes "Composite 1"
    /// with the switches as chosen. No planner call is made (its address
    /// refuses, and no error line stands), the spend count stays 0, and the
    /// transcript holds the program's line of what was run. Catches: a Run
    /// that skips the confirmation, asks the planner, or leaves no trace for
    /// a later message.
    #[test]
    fn ws_builtin_run_goes_through_the_plan_card_and_asks_no_planner() {
        let fake = Arc::new(WsPairFake::default());
        let (mut app, ctx, _scrub, _b) = ws_pair_app("builtin-run", Lang::En, "http://127.0.0.1:1", Some(&fake));
        let mut frame = 0;
        let (masters, cards) = (ws_pair_masters(&app), app.variants.len());
        let mut c = ws_builtin_choices(autoshade::pair::Area::Ground);
        c.switches[2] = false;
        let step = ws_builtin_step("Run…", &c);
        app.on_workshop_intent(Intent::Module(crate::panels::workshop_modules::ModuleIntent::BuiltIn { name: "composite", step: step.clone() }));
        let Some(Line::Plan(card)) = app.workshop.view.lines.last() else { panic!("{:?}", app.workshop.view.lines) };
        assert_eq!(card.steps, [crate::panels::workshop_pair::pair_step_words(Lang::En, &step)]);
        assert_eq!((card.paid_calls, app.variants.len()), (0, cards));
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 2);
        assert!(fake.composited.lock().unwrap().is_empty(), "nothing before the yes");
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        let made: Vec<PathBuf> = ws_pair_masters(&app).into_iter().filter(|p| !masters.contains(p)).collect();
        let _gone = WsPairMasters(made);
        assert_eq!(app.variants.last().and_then(|v| v.name.clone()).as_deref(), Some("Composite 1"), "{:?}", app.workshop.view.lines);
        let (params, _) = fake.composited.lock().unwrap()[0].clone();
        assert_eq!((params.area, params.light, params.grain, params.dehaze), (autoshade::pair::Area::Ground, true, true, false));
        assert!(!ws_kinds(&app).contains(&"error".to_string()), "no planner was asked: {:?}", app.workshop.view.lines);
        assert_eq!(app.workshop_run.spent(), autoshade::workshop::Spend::default(), "no paid call");
        let said = app.workshop_run.transcript_text();
        assert!(said.contains("from the built-in module \"Two-photo composite\" in the modules list"), "{said}");
    }

    /// Measure runs at once: its lines and map in the chat as a typed
    /// measure's, the job naming B and the chosen area, then the turn ends —
    /// no planner asked, no paid call, nothing waiting. Catches: the
    /// Measured re-plan reaching the planner from a button.
    #[test]
    fn ws_builtin_measure_shows_its_lines_and_map_and_asks_no_planner() {
        let fake = Arc::new(WsPairFake::default());
        let (mut app, ctx, _scrub, b) = ws_pair_app("builtin-measure", Lang::En, "http://127.0.0.1:1", Some(&fake));
        let mut frame = 0;
        let step = ws_builtin_step("Measure", &ws_builtin_choices(autoshade::pair::Area::Sky));
        app.on_workshop_intent(Intent::Module(crate::panels::workshop_modules::ModuleIntent::BuiltIn { name: "composite", step }));
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        assert_eq!(ws_kinds(&app), ["step:Done", "workshop", "picture"], "{:?}", app.workshop.view.lines);
        assert_eq!(fake.measured.lock().unwrap().clone(), vec![(b, vec![autoshade::pair::Area::Sky], None)]);
        assert_eq!(app.workshop_run.spent(), autoshade::workshop::Spend::default());
    }

    /// With one photo on the bench the row is still drawn and says what it
    /// needs, in either language; with a plan waiting it says it waits; with
    /// two photos and nothing running it needs nothing. Catches: a row hidden
    /// while it cannot run, or a Run offered that would be refused.
    #[test]
    fn ws_builtin_with_one_photo_the_row_shows_and_says_what_it_needs() {
        let (mut app, ctx, _scrub, _b) = ws_tool_app("builtin-one", "http://127.0.0.1:1", false);
        let mut frame = 0;
        let b = wsb::find("composite").unwrap();
        let now = |a: &AutoShadeApp| crate::panels::workshop_builtin::BenchNow::of(&a.workshop.view);
        assert_eq!(crate::panels::workshop_builtin::needs(Lang::En, b, &now(&app)), None, "two photos, nothing running");
        let open = app.src_path.clone();
        app.workshop.view.bench.retain(|p| Some(&p.path) == open.as_ref());
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 2);
        assert_eq!(ws_builtin_rows().first().map(String::as_str), Some("composite"), "the row is drawn");
        for lang in [Lang::En, Lang::Zh] {
            let need = crate::panels::workshop_builtin::needs(lang, b, &now(&app));
            assert_eq!(need, Some(tr(lang, "Needs a second photo on the bench: add one with + Add photo.")), "{lang:?}");
        }
        app.workshop.view.lines.push(Line::Plan(PlanCard { steps: vec!["x".into()], paid_calls: 0, answer: None }));
        app.workshop.view.bench.push(BenchPhoto { path: std::env::temp_dir().join("ws-builtin-second.jpg") });
        let need = crate::panels::workshop_builtin::needs(Lang::En, b, &now(&app));
        assert_eq!(need, Some("Waits until the Workshop has finished what it is doing."));
    }

    /// Every word of every built-in row — its title, description, switches
    /// and buttons — and the row's own lines read in Chinese, with no
    /// placeholder left. Catches: a built-in added without its Chinese.
    #[test]
    fn ws_builtin_every_word_reads_in_both_languages() {
        let mut words: Vec<&'static str> = vec![
            "built in",
            "Open a photo first.",
            "Needs a second photo on the bench: add one with + Add photo.",
            "Waits until the Workshop has finished what it is doing.",
            "Choose the other photo",
            "Also from, where the other photo does not reach:",
            "Tools the Workshop writes are switched off: the box above turns them on. The built-in ones above work either way.",
        ];
        for b in &wsb::ALL {
            words.extend([b.title, b.description]);
            words.extend(b.buttons.iter().flat_map(|x| [x.title, x.hover]));
            words.extend(b.inputs.iter().filter_map(|i| if let wsb::Input::Switch { title, .. } = i { Some(*title) } else { None }));
        }
        // `name`: the audit's registered spelling for a key read from a list.
        for name in words {
            let zh = tr(Lang::Zh, name);
            assert_ne!(zh, name, "no Chinese for {name:?}");
            assert!(!zh.contains('{'), "{name:?}: {zh}");
        }
        assert_eq!(trf(Lang::Zh, "Photo {letter}", &[("letter", "B")]), "照片 B");
    }

    /// Not a check — the camera for the built-in row:
    /// `AUTOSHADE_SHOT_DIR=<dir> cargo test … ws_builtin_screenshots -- --ignored`.
    /// The modules fold with the composite's row open, photo B chosen:
    /// Chinese on Dark and English on Light.
    #[test]
    #[ignore = "writes PNGs for a person to look at"]
    fn ws_builtin_screenshots() {
        let dir = std::path::PathBuf::from(std::env::var("AUTOSHADE_SHOT_DIR").expect("AUTOSHADE_SHOT_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        for (lang, theme, name) in [(Lang::Zh, crate::theme::ThemePref::Dark, "Zh-Dark"), (Lang::En, crate::theme::ThemePref::Light, "En-Light")] {
            let fake = Arc::new(WsPairFake::default());
            let (mut app, ctx, _scrub, _b) = ws_pair_app(&format!("builtin-shots-{name}"), lang, "http://127.0.0.1:1", Some(&fake));
            app.view_mode = ViewMode::AfterOnly;
            app.workshop.view.modules.open = Some("composite".into());
            app.workshop.view.modules.builtins = vec![ws_builtin_choices(autoshade::pair::Area::Sky)];
            settle(&ctx, &mut app, WS_SIZE, &mut 0, 2);
            full_window_shot(&mut app, theme, egui::vec2(1400.0, 880.0)).save(dir.join(format!("ws-builtin-row-{name}.png"))).unwrap();
        }
    }

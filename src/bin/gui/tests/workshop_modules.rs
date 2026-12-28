// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the
// Workshop's custom modules in the window — the fold lists the saved modules
// under its switch, ✕ deletes one, Run puts a `tool` step on the plan card
// and Continue makes the "<title> 1" card, and with the switch off a module
// step is refused and the planner hears nothing of modules. The planner on a
// loopback stub; no model, no sidecar, no native dialog.

    /// A saved module of its own for the test, removed when it ends.
    struct WsToolModule(String);
    impl Drop for WsToolModule {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(autoshade::custom::path(&self.0));
        }
    }

    fn ws_tool_saved(tag: &str) -> WsToolModule {
        let name = format!("t{}-{tag}", std::process::id());
        let m = autoshade::custom::Module {
            format: autoshade::custom::FORMAT,
            name: name.clone(),
            title: format!("Dim {tag}"),
            description: "Darker by k.".into(),
            params: vec![autoshade::custom::Param { name: "k".into(), title: "Amount".into(), lo: 0.0, hi: 1.0, default: 0.5, ..Default::default() }],
            script: "out = src * k".into(),
            made: 1_764_374_400,
        };
        autoshade::custom::save(&m, true).expect("the test module saves");
        WsToolModule(name)
    }

    fn ws_tool_app(tag: &str, url: &str, on: bool) -> (AutoShadeApp, egui::Context, Scrub, PathBuf) {
        let fake = Arc::new(WsPairFake::default());
        let (mut app, ctx, scrub, b) = ws_pair_app(tag, Lang::En, url, Some(&fake));
        app.workshop.view.modules.on = on;
        (app, ctx, scrub, b)
    }

    /// With the switch on the fold reads the saved modules; ✕ deletes one and
    /// the fold reads them again. With it off nothing is read.
    ///
    /// MUTATIONS THIS CATCHES: rows read with the switch off; a delete that
    /// leaves the file or the row.
    #[test]
    fn ws_tool_the_fold_lists_the_modules_and_the_cross_deletes() {
        let m = ws_tool_saved("fold");
        let (mut app, ctx, _scrub, _b) = ws_tool_app("tool-fold", "http://127.0.0.1:1", false);
        let mut frame = 0;
        let listed = |a: &AutoShadeApp| a.workshop.view.modules.rows.iter().any(|r| matches!(r, crate::panels::workshop_modules::Row::Ok(x) if x.name == m.0));
        app_frame(&ctx, &mut app, WS_SIZE, frame, Vec::new());
        frame += 1;
        assert!(!listed(&app) && !app.workshop.view.modules.read, "nothing read while the switch is off");
        app.workshop.view.modules.on = true;
        assert!(ws_until(&ctx, &mut app, &mut frame, listed), "{:?}", app.workshop.view.modules.rows);
        app.on_workshop_intent(Intent::Module(crate::panels::workshop_modules::ModuleIntent::Drop(m.0.clone())));
        assert!(autoshade::custom::load(&m.0).is_err(), "the file is gone");
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| a.workshop.view.modules.read && !listed(a)), "{:?}", app.workshop.view.modules.rows);
    }

    /// Run puts the `tool` step on the plan card in the planner's words for
    /// it, nothing runs before the yes; Continue runs it on its worker and the
    /// canvas lands on a new "Dim run 1" card with its master.
    ///
    /// MUTATIONS THIS CATCHES: a Run that skips the confirmation; a card named
    /// otherwise; no master behind the card.
    #[test]
    fn ws_tool_run_puts_the_step_on_the_plan_card_and_continue_makes_the_card() {
        let m = ws_tool_saved("run");
        let (mut app, ctx, _scrub, _b) = ws_tool_app("tool-run", "http://127.0.0.1:1", true);
        let mut frame = 0;
        let cards = app.variants.len();
        let area = autoshade::pair::Area::All;
        app.on_workshop_intent(Intent::Module(crate::panels::workshop_modules::ModuleIntent::Run { name: m.0.clone(), values: vec![("k".into(), 0.25)], area }));
        let Some(Line::Plan(card)) = app.workshop.view.lines.last() else { panic!("{:?}", app.workshop.view.lines) };
        let step = autoshade::workshop::Step::Tool { name: m.0.clone(), values: vec![autoshade::workshop::ToolValue { param: "k".into(), value: 0.25 }], area };
        assert_eq!(card.steps, [crate::panels::workshop_modules::module_step_words(Lang::En, &step)]);
        assert_eq!((card.paid_calls, app.variants.len()), (0, cards), "no paid call, nothing ran");
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        let v = app.variants.get(app.active).expect("a card");
        assert_eq!(v.name.as_deref(), Some("Dim run 1"), "{:?}", app.workshop.view.lines);
        let master = v.origin.clone().expect("the card has its master");
        assert!(master.is_file());
        let _ = std::fs::remove_file(master);
    }

    /// With the switch off a planner's `make_tool` is refused with the line
    /// that says where the switch is, and the planner's request carries
    /// neither the module steps nor the modules.
    ///
    /// MUTATIONS THIS CATCHES: the steps offered while off; a module made
    /// with the switch off.
    #[test]
    fn ws_tool_the_switch_off_refuses_and_the_planner_is_told_nothing() {
        let name = format!("t{}-off", std::process::id());
        let make = serde_json::json!({"step": "make_tool", "name": name, "title": "Glow", "description": "A glow.", "params": [], "script": "out = src * 1.1", "replace": false});
        let stub = ws_stub(vec![ws_reply("Making it.", serde_json::json!([make])), ws_reply("It is switched off.", serde_json::json!([]))], |_| {});
        let (mut app, ctx, _scrub, _b) = ws_tool_app("tool-off", &stub.url, false);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "make me a glow tool");
        let seen = stub.bodies();
        stub.join();
        // The first request: the later one carries the reply in its transcript.
        assert!(!seen[0].contains("make_tool") && !seen[0].contains("MODULES"), "the planner is told nothing of modules");
        let text = app.workshop.view.lines.iter().map(|l| format!("{l:?}")).collect::<Vec<_>>().join("\n");
        assert!(text.contains("Custom modules are switched off"), "{text}");
        assert!(!autoshade::custom::path(&name).exists(), "nothing made");
    }

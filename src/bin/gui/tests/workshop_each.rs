// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the
// Workshop's `each` step in the window — the plan card's counts, the
// progress, Stop, the photo with unsaved changes left out, and the export
// folder asked once. The real driver over synthetic photos, the planner on a
// loopback stub, the headless sessions' tools faked; no model, no sidecar,
// no native dialog.

    /// How the faked sessions' photograph reads are held: the photo whose
    /// read waits while `hold` is up, and how many reads have started.
    #[derive(Default)]
    struct WsEachGate {
        hold: std::sync::atomic::AtomicBool,
        at: std::sync::atomic::AtomicUsize,
        started: std::sync::atomic::AtomicUsize,
    }

    /// The headless session's tools over `gate`: the frame and the edit's
    /// renders from the synthetic picture, and a photograph read that waits
    /// (at most 20 s) on the `at`-th photo while the gate is held.
    fn ws_each_tools(fake: &Arc<WsPairFake>, gate: &Arc<WsEachGate>) -> crate::panels::workshop_each::ToolsMaker {
        let (pair, gate) = (ws_pair_maker(fake), Arc::clone(gate));
        Arc::new(move || {
            let gate = Arc::clone(&gate);
            autoshade::workshop::run::Tools {
                frame: Box::new(|_, r| {
                    let mut out = Vec::new();
                    autoshade::render::develop_preview(&ws_picture(), r).to_rgb8().write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg)?;
                    Ok(out)
                }),
                start: Box::new(move |_| {
                    let k = gate.started.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let t = std::time::Instant::now();
                    while k == gate.at.load(std::sync::atomic::Ordering::SeqCst)
                        && gate.hold.load(std::sync::atomic::Ordering::SeqCst)
                        && t.elapsed() < std::time::Duration::from_secs(20)
                    {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Ok(EditRecipe::default())
                }),
                edit: autoshade::pipeline::edit::EditTools {
                    source: Box::new(|_, _| Ok((autoshade::render::Plate::baked(ws_picture()), EditRecipe::default()))),
                    sky: Box::new(|f| Ok(image::GrayImage::new(f.width(), f.height()))),
                    subject: Box::new(|_| anyhow::bail!("no subject in these tests")),
                    reference: Box::new(|_| anyhow::bail!("no references in these tests")),
                    masks: Box::new(|_, _| None),
                    render: Box::new(|_, r| Ok(autoshade::render::develop_preview(&ws_picture(), r))),
                    dump: None,
                },
                pair: pair(),
                sink: autoshade::diag::silent(),
            }
        })
    }

    /// Clears the bench photos' develops from the store when a test ends.
    struct WsEachStore(Vec<PathBuf>);
    impl Drop for WsEachStore {
        fn drop(&mut self) {
            for p in &self.0 {
                let _ = std::fs::remove_dir_all(autoshade::store::develop_dir(p));
            }
        }
    }

    /// The develop saved for `p`, if any.
    fn ws_each_saved(p: &std::path::Path) -> Option<EditRecipe> {
        serde_json::from_str(&std::fs::read_to_string(autoshade::store::recipe_target(p)).ok()?).ok()
    }

    /// The Workshop on A with B, C and D on the bench, the sessions' tools
    /// faked over `gate`, the planner answering `reply`.
    fn ws_each_app(tag: &str, reply: String, gate: &Arc<WsEachGate>) -> (AutoShadeApp, egui::Context, Scrub, Vec<PathBuf>, WsEachStore, WsStub) {
        let fake = Arc::new(WsPairFake::default());
        let stub = ws_stub(vec![reply], |_| {});
        let (mut app, ctx, scrub, bench) = ws_pair_bench(tag, &stub.url, &fake, 2);
        app.workshop_run.each_tools = Some(ws_each_tools(&fake, gate));
        let store = WsEachStore(bench.clone());
        (app, ctx, scrub, bench, store, stub)
    }

    fn ws_each_reply(steps: serde_json::Value) -> String {
        ws_reply("All the other photos.", serde_json::json!([{"step": "each", "over": "bench", "steps": steps}]))
    }

    /// The plan card of an `each` counts its photos — in its words and in its
    /// paid calls (one adjust per photo, three) — and nothing runs before the
    /// yes.
    ///
    /// MUTATIONS THIS CATCHES: one photo's worth of calls on the card; the
    /// card's words without the count; the each run before the yes.
    #[test]
    fn ws_each_the_plan_card_counts_the_photos_and_the_calls() {
        let gate = Arc::new(WsEachGate::default());
        let steps = serde_json::json!([{"step": "adjust", "direction": "brighter", "from": "current", "refine": false}]);
        let (mut app, ctx, _scrub, bench, _store, stub) = ws_each_app("card", ws_each_reply(steps.clone()), &gate);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "make the others brighter");
        stub.join();
        let Some(Line::Plan(card)) = app.workshop.view.lines.last() else { panic!("{:?}", app.workshop.view.lines) };
        let step: autoshade::workshop::Step = serde_json::from_value(serde_json::json!({"step": "each", "over": "bench", "steps": steps})).unwrap();
        assert_eq!(card.steps, [crate::panels::workshop_each::each_words(Lang::En, &step, Some(3))]);
        assert!(card.steps[0].contains("3 other photo(s) on the bench"), "{:?}", card.steps);
        assert_eq!(card.paid_calls, 3);
        assert_eq!(gate.started.load(std::sync::atomic::Ordering::SeqCst), 0, "nothing ran before the yes");
        assert!(bench.iter().all(|p| ws_each_saved(p).is_none()));
    }

    /// Continue runs the `each` on its worker: the batch progress shows
    /// done/total while it runs, every other bench photo ends with the canvas
    /// look saved, the canvas photo is not among them, and the closing line
    /// counts them.
    ///
    /// MUTATIONS THIS CATCHES: no progress while it runs; the look not saved;
    /// the canvas photo's own develop written.
    #[test]
    fn ws_each_runs_with_progress_and_saves_every_other_photo() {
        let gate = Arc::new(WsEachGate::default());
        gate.hold.store(true, std::sync::atomic::Ordering::SeqCst);
        let (mut app, ctx, _scrub, bench, _store, stub) = ws_each_app("run", ws_each_reply(serde_json::json!([{"step": "look"}])), &gate);
        let mut frame = 0;
        app.recipe.exposure_ev = 0.6;
        ws_say(&ctx, &mut app, &mut frame, "give the others this look");
        stub.join();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| a.batch_progress == Some((0, 3)) && a.workshop_run.step_running()));
        gate.hold.store(false, std::sync::atomic::Ordering::SeqCst);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        assert_eq!(app.batch_progress, None, "the bar belongs to the run");
        for p in &bench {
            assert_eq!(ws_each_saved(p).map(|r| r.exposure_ev), Some(0.6), "the canvas look saved");
        }
        assert!(ws_each_saved(app.src_path.as_ref().unwrap()).is_none(), "the canvas photo is not among them");
        assert!(ws_last_text(&app).contains("Done on 3 of 3 photo(s)."), "{}", ws_last_text(&app));
    }

    /// Stop while the second photo opens: the composer is free at once, the
    /// first photo keeps its new develop, the others are untouched, and the
    /// program says how many were done when the worker lands.
    ///
    /// MUTATIONS THIS CATCHES: Stop not reaching the sessions (all three
    /// saved); the late landing dropped without a word.
    #[test]
    fn ws_each_stop_leaves_the_finished_photos_and_says_how_many() {
        let gate = Arc::new(WsEachGate::default());
        gate.at.store(1, std::sync::atomic::Ordering::SeqCst);
        gate.hold.store(true, std::sync::atomic::Ordering::SeqCst);
        let (mut app, ctx, _scrub, bench, _store, stub) = ws_each_app("stop", ws_each_reply(serde_json::json!([{"step": "look"}])), &gate);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "give the others this look");
        stub.join();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |_| gate.started.load(std::sync::atomic::Ordering::SeqCst) == 2));
        app.on_workshop_intent(Intent::Stop);
        assert!(!app.busy && !app.workshop_run.in_turn(), "the composer is free");
        gate.hold.store(false, std::sync::atomic::Ordering::SeqCst);
        let said = |a: &AutoShadeApp| a.workshop.view.lines.iter().any(|l| matches!(l, Line::Workshop { text, .. } if text.contains("Stopped after 1 of 3 photo(s)")));
        assert!(ws_until(&ctx, &mut app, &mut frame, said), "{:?}", app.workshop.view.lines);
        assert!(ws_each_saved(&bench[0]).is_some() && ws_each_saved(&bench[1]).is_none() && ws_each_saved(&bench[2]).is_none());
    }

    /// A bench photo whose unsaved changes the window holds is left out: its
    /// develop is not written, and the closing line counts it.
    ///
    /// MUTATION THIS CATCHES: the held photo overwritten under its unsaved
    /// changes.
    #[test]
    fn ws_each_leaves_out_a_photo_with_unsaved_changes() {
        let gate = Arc::new(WsEachGate::default());
        let (mut app, ctx, _scrub, bench, _store, stub) = ws_each_app("unsaved", ws_each_reply(serde_json::json!([{"step": "look"}])), &gate);
        let held = StashEntry {
            recipe: EditRecipe { exposure_ev: -1.0, ..EditRecipe::default() },
            base: None,
            origin: None,
            kind: VariantKind::Original,
            id: String::new(),
            name: None,
            others: Vec::new(),
            active_pos: 0,
            unread: false,
        };
        app.nav_stash.insert(bench[1].clone(), held);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "give the others this look");
        stub.join();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
        assert!(ws_each_saved(&bench[1]).is_none(), "the held photo is not written");
        assert!(ws_each_saved(&bench[0]).is_some() && ws_each_saved(&bench[2]).is_some());
        let closing = ws_last_text(&app);
        assert!(closing.contains("Done on 2 of 3 photo(s).") && closing.contains("1 left out: they have unsaved changes in the window."), "{closing}");
    }

    thread_local! {
        /// The folder the stand-in dialog answers, and how often it was asked.
        static WS_EACH_DIR: std::cell::RefCell<(Option<PathBuf>, usize)> = const { std::cell::RefCell::new((None, 0)) };
    }

    fn ws_each_dialog() -> Option<PathBuf> {
        WS_EACH_DIR.with_borrow_mut(|(dir, asked)| {
            *asked += 1;
            dir.clone()
        })
    }

    /// Under "Ask every time" an `each` with an export asks for the folder
    /// ONCE, before it runs, and every photo's export lands there; a closed
    /// dialog ends the step as declined and nothing runs.
    ///
    /// MUTATIONS THIS CATCHES: a dialog per photo; the exports written
    /// elsewhere; a closed dialog run on anyway.
    #[test]
    fn ws_each_asks_for_the_export_folder_once() {
        let gate = Arc::new(WsEachGate::default());
        let export = serde_json::json!([{"step": "look"}, {"step": "export", "format": "png", "long_edge": 32, "quality": null}]);
        let (mut app, ctx, _scrub, bench, _store, stub) = ws_each_app("export", ws_each_reply(export.clone()), &gate);
        app.exp_dest = ExportDest::Ask;
        let out = std::env::temp_dir().join(format!("autoshade-gui-each-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(&out).unwrap();
        let _gone = Scrub(vec![out.clone()]);
        WS_EACH_DIR.with_borrow_mut(|d| *d = (Some(out.clone()), 0));
        crate::panels::workshop_each::EACH_FOLDER_DIALOG.with(|c| c.set(Some(ws_each_dialog)));
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "give the others this look and export them");
        stub.join();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        assert_eq!(WS_EACH_DIR.with_borrow(|d| d.1), 1, "asked once");
        assert_eq!(std::fs::read_dir(&out).unwrap().count(), bench.len(), "every photo's export in the folder");
        // A closed dialog: declined, and nothing runs.
        WS_EACH_DIR.with_borrow_mut(|d| *d = (None, 0));
        let started = gate.started.load(std::sync::atomic::Ordering::SeqCst);
        let stub = ws_stub(vec![ws_each_reply(export)], |_| {});
        app.workshop_run.cfg = Some(ws_cfg(&stub.url));
        ws_say(&ctx, &mut app, &mut frame, "and again");
        stub.join();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
        crate::panels::workshop_each::EACH_FOLDER_DIALOG.with(|c| c.set(None));
        assert_eq!(gate.started.load(std::sync::atomic::Ordering::SeqCst), started, "nothing ran");
        assert!(app.workshop.view.lines.iter().any(|l| matches!(l, Line::Step { state: StepState::Failed, .. })));
    }

    /// A `set` run on every photo closes with how many of them have a base layer
    /// that still applies the control, in the slider's words; a run on photos
    /// with one develop says nothing of the kind.
    ///
    /// MUTATION THIS CATCHES: the caveat of the photos' own steps dropped, or
    /// said with the catalogue's name.
    #[test]
    fn ws_each_says_on_how_many_photos_the_base_layer_keeps_a_control() {
        for two in [true, false] {
            let gate = Arc::new(WsEachGate::default());
            let steps = serde_json::json!([{"step": "set", "values": [{"control": "noise_reduction", "value": 0}]}]);
            let (mut app, ctx, _scrub, bench, _store, stub) = ws_each_app(&format!("base-keeps-{two}"), ws_each_reply(steps), &gate);
            for p in bench.iter().take(if two { 2 } else { 0 }) {
                let mut r = EditRecipe { noise_reduction: 30.0, ..EditRecipe::default() };
                r.push_down();
                std::fs::create_dir_all(autoshade::store::develop_dir(p)).unwrap();
                std::fs::write(autoshade::store::recipe_target(p), serde_json::to_vec(&r).unwrap()).unwrap();
            }
            let mut frame = 0;
            ws_say(&ctx, &mut app, &mut frame, "no noise reduction on the others");
            stub.join();
            app.on_workshop_intent(Intent::ConfirmPlan);
            assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
            let closing = ws_last_text(&app);
            assert!(closing.contains("Done on 3 of 3 photo(s)."), "premise: {closing}");
            let slider = crate::panels::workshop_steps::control_label(Lang::En, "noise_reduction").expect("a slider").0;
            let line = trf(
                Lang::En,
                "On {n} photo(s) the base layer keeps its own {what}: the Workshop adjusts the manual layer. Change that on the base layer, in the app's Landscape or Portraits mode.",
                &[("n", "2"), ("what", &slider)],
            );
            assert_eq!((closing.contains(&line), closing.contains("base layer")), (two, two), "{closing}");
        }
    }

    /// The `each` lines read in both languages, no placeholder left.
    ///
    /// MUTATION THIS CATCHES: a new line without its Chinese.
    #[test]
    fn ws_each_lines_read_in_both_languages() {
        use autoshade::workshop::keys;
        let note = |key: &'static str, pairs: &[(&'static str, &str)]| autoshade::rationale::Note::new(key, pairs.iter().map(|(k, v)| (*k, v.to_string())).collect());
        let notes = [
            note(keys::LOOKED, &[]),
            note(keys::EACH_DONE, &[("photos", "5"), ("done", "3"), ("left_out", "1"), ("failed", "1"), ("why", "x")]),
            note(keys::EACH_STOPPED, &[("photos", "5"), ("done", "2")]),
            note(keys::EACH_NO_FOLDER, &[]),
            note(keys::EACH_BASE_KEEPS, &[("n", "2"), ("what", "sharpening, noise_reduction")]),
        ];
        let step: autoshade::workshop::Step = serde_json::from_value(serde_json::json!({"step": "each", "over": "folder", "steps": [{"step": "look"}, {"step": "save"}]})).unwrap();
        let mut lines: Vec<(String, String)> = notes.iter().map(|n| (ws_pair_note(Lang::En, n), ws_pair_note(Lang::Zh, n))).collect();
        for photos in [None, Some(4)] {
            lines.push((crate::panels::workshop_each::each_words(Lang::En, &step, photos), crate::panels::workshop_each::each_words(Lang::Zh, &step, photos)));
        }
        for (en, zh) in &lines {
            assert_ne!(en, zh, "a line without its Chinese: {en}");
            assert!(!en.contains('{') && !zh.contains('{'), "a placeholder left: {en} / {zh}");
        }
    }

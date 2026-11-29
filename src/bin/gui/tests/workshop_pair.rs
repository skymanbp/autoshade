// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the
// Workshop's two-photo steps in the window (spec-phase2.md, lane G,
// 2026-11-28) — measure and composite through FAKED pair tools, the
// planner's captioned pictures, the map in the chat, the typed continue, the
// stack's pre-flight and facts, the bench letters, and the box of a turned
// photo. The real driver over a synthetic photo, the planner on a loopback
// stub (`tests/workshop.rs`); no model, no sidecar, no network.

    use autoshade::pair as wsp;
    use autoshade::workshop::run::pair as wsr;

    /// One measure the fake was asked for: B's file, the areas, the box.
    type WsPairMeasure = (PathBuf, Vec<wsp::Area>, Option<wsp::Rect>);

    /// What the faked pair tools were asked, and the switches a test holds
    /// them with.
    #[derive(Default)]
    struct WsPairFake {
        measured: std::sync::Mutex<Vec<WsPairMeasure>>,
        composited: std::sync::Mutex<Vec<(wsp::Params, Option<wsp::Rect>)>>,
        /// What the stack's pre-flight answers.
        stack: std::sync::Mutex<Option<wsp::Refusal>>,
        /// While raised, a composite waits (at most 20 s).
        hold: std::sync::atomic::AtomicBool,
        entered: std::sync::atomic::AtomicBool,
        left: std::sync::atomic::AtomicBool,
    }

    fn ws_pair_jpeg(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, _| if x < w / 2 { image::Rgb(rgb) } else { image::Rgb([200, 40, 40]) });
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Jpeg).unwrap();
        out
    }

    /// The fake measure's alignment: the sky pixel for pixel, the ground in
    /// outline only and 3 % of it outside B.
    fn ws_pair_align() -> wsp::AlignReport {
        let fit = |area, tier, err_px: f32, covered, share| wsp::RegionFit { area, tier, err_px, p90_px: err_px * 2.0, covered, share };
        wsp::AlignReport {
            scale: 1.07,
            rotation_deg: 0.4,
            size_a: (96, 64),
            size_b: (96, 64),
            full_scale: 1.0,
            detail: Default::default(),
            regions: vec![fit(wsp::Area::Sky, wsp::Tier::Pixel, 0.8, 1.0, 0.5), fit(wsp::Area::Ground, wsp::Tier::Outline, 7.5, 0.97, 0.5)],
        }
    }

    /// The fake check: a viewpoint and a light disagreement on the ground.
    fn ws_pair_check() -> wsp::CheckReport {
        let d = |kind, share| wsp::Disagreement { area: wsp::Area::Ground, kind, share, px: 6.0 };
        wsp::CheckReport {
            disagree: vec![d(wsp::DisagreeKind::Geometry, 0.3), d(wsp::DisagreeKind::Light, 0.12)],
            ev: 0.4,
            replace: vec![wsp::Area::Sky, wsp::Area::Ground],
            borrow_texture: vec![wsp::Area::Sky],
        }
    }

    fn ws_pair_report() -> wsp::CompositeReport {
        wsp::CompositeReport {
            align: ws_pair_align(),
            check: ws_pair_check(),
            replace: Default::default(),
            light: None,
            grain: Some(wsp::GrainReport { area: wsp::Area::Ground, ratio_before: 0.1, ratio_after: 0.98, surround: 0.01, detail: Default::default() }),
            haze: Some(wsp::HazeReport { area: wsp::Area::Ground, airlight: [0.2, 0.2, 0.25], t_min: 0.7, t_max: 0.95, removed: 0.042, detail: Default::default() }),
            replaced_share: 0.48,
            seam_de: 1.2,
            clipped_px: 0,
            caveats: vec![wsp::Caveat::Viewpoint { area: wsp::Area::Ground, share: 0.3, px: 41.0 }],
            fills: Vec::new(),
            fills_refused: Vec::new(),
        }
    }

    /// The faked two-photo tools over `fake`: a landscape 64 x 48 map, a
    /// composite of A's size, a picture of any bench photo.
    fn ws_pair_maker(fake: &Arc<WsPairFake>) -> crate::panels::workshop_pair::PairMaker {
        let fake = Arc::clone(fake);
        Arc::new(move || {
            let (m, c, s) = (Arc::clone(&fake), Arc::clone(&fake), Arc::clone(&fake));
            wsr::PairTools {
                measure: Box::new(move |job: &wsr::MeasureJob<'_>| {
                    m.measured.lock().unwrap().push((job.b.to_path_buf(), job.areas.to_vec(), job.region));
                    Ok(wsr::Measured { align: ws_pair_align(), check: ws_pair_check(), map: Some(ws_pair_jpeg(64, 48, [128, 128, 128])) })
                }),
                composite: Box::new(move |job: &wsr::CompositeJob<'_>| {
                    c.composited.lock().unwrap().push((job.params.clone(), job.region));
                    c.entered.store(true, std::sync::atomic::Ordering::SeqCst);
                    let t = std::time::Instant::now();
                    while c.hold.load(std::sync::atomic::Ordering::SeqCst) && t.elapsed() < std::time::Duration::from_secs(20) {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    let picture = image::DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(96, 64, image::Rgb([30_000u16, 20_000, 10_000])));
                    c.left.store(true, std::sync::atomic::Ordering::SeqCst);
                    Ok(wsr::Composited { picture, baked: None, report: ws_pair_report(), map: None, memory: Default::default() })
                }),
                stack_check: Box::new(move |_: &std::path::Path, _: &std::path::Path, _: &autoshade::render::BasePart| {
                    s.stack.lock().unwrap().clone().map_or(Ok(()), Err)
                }),
                picture: Box::new(|_: &std::path::Path| Ok(ws_pair_jpeg(32, 24, [120, 140, 170]))),
            }
        })
    }

    /// The Workshop on a synthetic photo (A) with a second photo (B) on the
    /// bench beside it, the pair tools faked (`fake`) or the production set
    /// (`None`) — `ws_photo_app`'s fixture, with the photo named after the
    /// test, so the masters it makes in the shared masters folder are its
    /// own. B's file is in the photo's folder, under its guard.
    fn ws_pair_app(tag: &str, lang: Lang, url: &str, fake: Option<&Arc<WsPairFake>>) -> (AutoShadeApp, egui::Context, Scrub, PathBuf) {
        let dir = std::env::temp_dir().join(format!("autoshade-gui-workshop-pair-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join(format!("_ws-pair-{tag}.jpg"));
        ws_picture().save(&photo).unwrap();
        let scrub = Scrub(vec![dir.clone(), autoshade::store::develop_dir(&photo)]);
        let mut app = AutoShadeApp { lang, mode: Mode::Workshop, mode_chosen_this_launch: true, src_path: Some(photo), ..Default::default() };
        app.workshop_run.cfg = Some(ws_cfg(url));
        let ctx = workshop_ctx(&mut app);
        let opened = (Arc::new(ws_picture()), Default::default(), Default::default(), None, None, (1280, None, None), None);
        app.tx.send(Msg::Opened(Box::new(Ok(opened)))).unwrap();
        app.poll_workers(&ctx);
        assert!(app.base_preview.is_some() && !app.variants.is_empty(), "the photo opened: {}", app.status);
        ws_canvas_settled(&ctx, &mut app, &mut 0);
        let b = dir.join("_workshop-other.jpg");
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| image::Rgb([60 + (x / 2) as u8, 70 + (y / 2) as u8, 90]))).save(&b).unwrap();
        app.sync_workshop_bench();
        app.workshop.view.bench.push(BenchPhoto { path: b.clone() });
        app.workshop_run.pair.tools = fake.map(ws_pair_maker);
        (app, ctx, scrub, b)
    }

    fn ws_pair_measure_reply() -> String {
        ws_reply(
            "I'll measure the two photos first.",
            serde_json::json!([
                {"step": "measure", "other": "B", "areas": ["sky", "ground"]},
                {"step": "set", "values": [{"control": "sharpening", "value": 30}]}
            ]),
        )
    }

    fn ws_pair_composite_steps() -> serde_json::Value {
        serde_json::json!([{"step": "composite", "other": "B", "area": "ground", "light": true, "grain": true, "dehaze": true}])
    }

    fn ws_pair_composite_reply() -> String {
        ws_reply("The ground can be put in whole; shall I?", ws_pair_composite_steps())
    }

    fn ws_pair_composite_step() -> autoshade::workshop::Step {
        serde_json::from_value(ws_pair_composite_steps()[0].clone()).unwrap()
    }

    fn ws_pair_note(lang: Lang, n: &autoshade::rationale::Note) -> String {
        crate::panels::workshop_steps::note_text(lang, n)
    }

    /// The masters this test's photo has in the store's masters folder.
    fn ws_pair_masters(app: &AutoShadeApp) -> Vec<PathBuf> {
        let stem = app.src_path.as_ref().unwrap().file_stem().unwrap().to_string_lossy().into_owned();
        let mut out: Vec<PathBuf> = std::fs::read_dir(autoshade::store::masters_dir())
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{stem}.")))).collect())
            .unwrap_or_default();
        out.sort();
        out
    }

    /// Removes the masters a test made, when it ends.
    struct WsPairMasters(Vec<PathBuf>);
    impl Drop for WsPairMasters {
        fn drop(&mut self) {
            for p in &self.0 {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    /// A measure turn sends exactly TWO planner requests: the first with the
    /// bench photo's picture, the second — the Measured re-plan — with the
    /// bench picture AND the map, each under the program's caption, and the
    /// steps after the measure said as not run. In the chat the program's own
    /// lines (the measure's numbers and every caveat, in the app's language)
    /// stand before anything of the second reply, then the map; the `set`
    /// after the measure did not run; the second reply's composite waits on
    /// its card. Both languages.
    ///
    /// MUTATIONS THIS CATCHES: the re-plan not made (one request); the map or
    /// the bench picture left out of the second request; the steps after the
    /// measure run (sharpening 30); the caveats shown after the plan card or
    /// not at all; the zh line rendered from the English.
    #[test]
    fn ws_pair_a_measure_turn_asks_twice_and_its_lines_stand_before_the_next_plan() {
        for lang in [Lang::En, Lang::Zh] {
            let fake = Arc::new(WsPairFake::default());
            let stub = ws_stub(vec![ws_pair_measure_reply(), ws_pair_composite_reply()], |_| {});
            let (mut app, ctx, _scrub, b) = ws_pair_app(&format!("measure-{lang:?}"), lang, &stub.url, Some(&fake));
            let mut frame = 0;
            let sharpening = app.recipe.sharpening;
            ws_say(&ctx, &mut app, &mut frame, "put B's ground into this one, keep the sky");
            let bodies = stub.bodies();
            stub.join();
            assert_eq!(bodies.len(), 2, "{lang:?}: the measure's re-plan, and no more");
            assert!(bodies[0].contains("IMAGE 3 is bench photo B as it opened."), "the first call shows B");
            assert!(bodies[1].contains("IMAGE 3 is bench photo B as it opened."), "the second call still shows B");
            assert!(bodies[1].contains(&format!("IMAGE 4 is {}.", autoshade::workshop::caption::map("A", "B"))), "the map, captioned");
            assert!(bodies[1].contains("The measure step of your last reply ran"), "the Measured cause");
            assert!(bodies[1].contains("not run, the reply ended at its measure"), "the dropped steps are said");
            assert_eq!(app.recipe.sharpening, sharpening, "the set after the measure did not run");
            let measured = fake.measured.lock().unwrap().clone();
            assert_eq!(measured, vec![(b.clone(), vec![wsp::Area::Sky, wsp::Area::Ground], None)], "the job names B and the areas");
            assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Done", "workshop", "picture", "workshop", "workshop", "plan:None"], "{lang:?}");
            let lines = &app.workshop.view.lines;
            let Line::Workshop { text: said, .. } = &lines[3] else { unreachable!() };
            for n in wsr::measure_caveats("B", &ws_pair_align(), &ws_pair_check()) {
                let c = ws_pair_note(lang, &n);
                assert!(said.contains(&c), "{lang:?}: the caveat {c:?} in {said:?}");
            }
            assert_eq!(wsr::measure_caveats("B", &ws_pair_align(), &ws_pair_check()).len(), 4, "no texture, viewpoint, light, uncovered");
            let off = trf(lang, " ({px} px off)", &[("px", "0.8")]);
            let sky = trf(lang, "{area} lines up pixel for pixel{off}", &[("area", tr(lang, "the sky")), ("off", &off)]);
            assert!(said.contains(&sky), "{lang:?}: the measure's numbers in words: {said}");
            let Line::Plan(plan) = &lines[7] else { unreachable!() };
            assert_eq!(plan.steps, [crate::panels::workshop_pair::pair_step_words(lang, &ws_pair_composite_step())]);
            if lang == Lang::Zh {
                assert!(plan.steps[0].contains("地面") && said.contains("地面"), "the area in Chinese: {said}");
            }
        }
    }

    /// Run a measure turn that ends on the composite's plan card.
    fn ws_pair_measure_turn(tag: &str, lang: Lang, fake: &Arc<WsPairFake>) -> (AutoShadeApp, egui::Context, Scrub, PathBuf, usize) {
        let stub = ws_stub(vec![ws_pair_measure_reply(), ws_pair_composite_reply()], |_| {});
        let (mut app, ctx, scrub, b) = ws_pair_app(tag, lang, &stub.url, Some(fake));
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "put B's ground into this one, keep the sky");
        stub.join();
        (app, ctx, scrub, b, frame)
    }

    /// The map's line draws at the chat's width; a click on it shows it large
    /// over the canvas, bigger than in the chat; a click on the large picture
    /// closes it, and so does Esc. Neither touches the photo, its develop, its
    /// cards or the canvas's texture.
    ///
    /// MUTATIONS THIS CATCHES: the line's click not reaching the view (no large
    /// picture); the large picture drawn into the chat column (not larger); a
    /// close that does not clear it; Esc ignored; the open written through
    /// the canvas (the After texture or the recipe would change).
    #[test]
    fn ws_pair_the_map_draws_in_the_chat_opens_large_and_closes() {
        let fake = Arc::new(WsPairFake::default());
        let (mut app, ctx, _scrub, _b, mut frame) = ws_pair_measure_turn("map", Lang::En, &fake);
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 2);
        let at = app.workshop.view.lines.iter().position(|l| matches!(l, Line::Picture(_))).expect("a picture line");
        let Line::Picture(p) = &app.workshop.view.lines[at] else { unreachable!() };
        assert_eq!(p.image.size, [64, 48], "the map's own pixels");
        let line = *chat_laid("picture").first().expect("the picture line was laid");
        let list = *chat_laid("list").first().expect("the list");
        assert!(line.width() > list.width() * 0.8 && line.height() > line.width() * 0.6, "at the chat's width: {line:?} in {list:?}");
        let before = (app.recipe.clone(), app.variants.len(), app.active, app.after_tex.as_ref().map(|t| t.id()), app.src_path.clone());
        click_at(&ctx, &mut app, WS_SIZE, &mut frame, line.center());
        assert_eq!(app.workshop.view.shown, Some(at), "the click opened it");
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 1);
        let large = crate::panels::workshop_picture::LARGE_LAID.with(|l| l.get()).expect("drawn large");
        assert!(large.width() > line.width() * 1.2, "large over the canvas: {large:?} vs {line:?}");
        click_at(&ctx, &mut app, WS_SIZE, &mut frame, large.center());
        assert_eq!(app.workshop.view.shown, None, "a click on it closed it");
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 1);
        assert!(crate::panels::workshop_picture::LARGE_LAID.with(|l| l.get()).is_none());
        app.on_workshop_intent(Intent::ShowPicture(at));
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 1);
        assert!(crate::panels::workshop_picture::LARGE_LAID.with(|l| l.get()).is_some());
        for pressed in [true, false] {
            app_frame(&ctx, &mut app, WS_SIZE, frame, vec![key(egui::Key::Escape, egui::Modifiers::NONE, pressed)]);
            frame += 1;
        }
        assert_eq!(app.workshop.view.shown, None, "Esc closed it");
        let after = (app.recipe.clone(), app.variants.len(), app.active, app.after_tex.as_ref().map(|t| t.id()), app.src_path.clone());
        assert!(before == after, "the photo, its develop and its cards are as they were");
    }

    /// The composite waits on its card; Continue runs it on its worker, and
    /// it lands as a NEW ▦ card "Composite 1" (zh 「合成 1」) whose master is
    /// a fresh file in the store's masters folder, the canvas on it, the
    /// card carrying the live develop; the closing line is the program's own
    /// (the composite, the grain, the haze, the viewpoint it cannot undo); the
    /// two input files are byte for byte as they were.
    ///
    /// MUTATIONS THIS CATCHES: the composite run before the yes; the card not
    /// pushed or not switched to; a master written over an input or outside
    /// the masters folder; another card name or kind; the closing line from
    /// the model.
    #[test]
    fn ws_pair_a_composite_waits_on_its_card_and_lands_as_composite_one() {
        for lang in [Lang::En, Lang::Zh] {
            let fake = Arc::new(WsPairFake::default());
            let (mut app, ctx, _scrub, b, mut frame) = ws_pair_measure_turn(&format!("composite-{lang:?}"), lang, &fake);
            let a = app.src_path.clone().unwrap();
            let (a_bytes, b_bytes) = (std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
            let (masters, cards) = (ws_pair_masters(&app), app.variants.len());
            settle(&ctx, &mut app, WS_SIZE, &mut frame, 3);
            assert!(fake.composited.lock().unwrap().is_empty() && app.variants.len() == cards, "nothing before the yes");
            app.on_workshop_intent(Intent::ConfirmPlan);
            assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
            let made: Vec<PathBuf> = ws_pair_masters(&app).into_iter().filter(|p| !masters.contains(p)).collect();
            let _gone = WsPairMasters(made.clone());
            assert_eq!(app.variants.len(), cards + 1, "{lang:?}: one new card");
            let card = app.variants.last().unwrap();
            let (kind, name, origin) = (card.kind, card.name.clone(), card.origin.clone());
            assert_eq!(app.active, app.variants.len() - 1, "the canvas is on it");
            assert_eq!(kind, VariantKind::Stacked);
            assert_eq!(name.as_deref(), Some(if lang == Lang::Zh { "合成 1" } else { "Composite 1" }));
            assert_eq!(made.len(), 1, "one master");
            assert_eq!(origin.as_ref(), Some(&made[0]), "the card's pixels are the new master");
            assert!(made[0].starts_with(autoshade::store::masters_dir()) && std::fs::metadata(&made[0]).unwrap().len() > 0);
            assert_eq!(card.recipe, app.recipe, "the card carries the live develop");
            assert_eq!((std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap()), (a_bytes, b_bytes), "the inputs are untouched");
            let (params, region) = fake.composited.lock().unwrap()[0].clone();
            assert_eq!((params.area, params.light, params.grain, params.dehaze, region), (wsp::Area::Ground, true, true, true, None));
            let closing = ws_last_text(&app);
            let args = vec![("other", "B".to_string()), ("area", "ground".into()), ("card", name.clone().unwrap()), ("share", "48".into())];
            let mut want = vec![ws_pair_note(lang, &autoshade::rationale::Note::new(autoshade::workshop::keys::COMPOSITED, args))];
            want.extend(wsr::composite_caveats("B", &[], &ws_pair_report()).iter().map(|n| ws_pair_note(lang, n)));
            assert_eq!(want.len(), 4, "the composite, the viewpoint, the grain, the haze");
            for w in &want {
                assert!(closing.contains(w), "{lang:?}: {w:?} in {closing:?}");
            }
            assert!(app.workshop_run.transcript_text().contains("\"replaced\":0.48"), "the facts reach the planner");
        }
    }

    /// Stop while a composite runs: the composer is free at once, the step
    /// line fails, and the worker's late landing is discarded — no card, and
    /// its claimed master removed.
    ///
    /// MUTATIONS THIS CATCHES: the landing applied after Stop (a card); the
    /// late master left in the masters folder; Stop not reaching the worker's
    /// cancel (the app stays busy).
    #[test]
    fn ws_pair_stop_during_a_composite_discards_its_landing() {
        let fake = Arc::new(WsPairFake::default());
        fake.hold.store(true, std::sync::atomic::Ordering::SeqCst);
        let stub = ws_stub(vec![ws_pair_composite_reply()], |_| {});
        let (mut app, ctx, _scrub, _b) = ws_pair_app("stop", Lang::En, &stub.url, Some(&fake));
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "put B's ground in");
        stub.join();
        let (masters, cards) = (ws_pair_masters(&app), app.variants.len());
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |_| fake.entered.load(std::sync::atomic::Ordering::SeqCst)));
        assert!(app.busy && app.workshop_run.step_running());
        app.on_workshop_intent(Intent::Stop);
        assert!(!app.busy && !app.workshop_run.in_turn() && app.workshop.view.activity == Activity::Idle, "the composer is free");
        assert!(app.workshop.view.lines.iter().any(|l| matches!(l, Line::Step { state: StepState::Failed, .. })));
        fake.hold.store(false, std::sync::atomic::Ordering::SeqCst);
        let gone = ws_until(&ctx, &mut app, &mut frame, |a| fake.left.load(std::sync::atomic::Ordering::SeqCst) && ws_pair_masters(a) == masters);
        let _gone = WsPairMasters(ws_pair_masters(&app).into_iter().filter(|p| !masters.contains(p)).collect());
        assert!(gone, "the late master was removed: {:?}", ws_pair_masters(&app));
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 3);
        assert_eq!(app.variants.len(), cards, "the late landing made no card");
    }

    /// Undo after a composite goes back to the card it came from; the
    /// composite card stays in the strip (decision 2).
    ///
    /// MUTATION THIS CATCHES: the composite card's empty history refusing the
    /// undo ("nothing to undo"), or the card deleted.
    #[test]
    fn ws_pair_undo_after_a_composite_returns_to_the_source_card() {
        let fake = Arc::new(WsPairFake::default());
        let stub = ws_stub(vec![ws_pair_composite_reply()], |_| {});
        let (mut app, ctx, _scrub, _b) = ws_pair_app("undo", Lang::En, &stub.url, Some(&fake));
        let mut frame = 0;
        let (source, masters) = (app.active, ws_pair_masters(&app));
        ws_say(&ctx, &mut app, &mut frame, "put B's ground in");
        stub.join();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
        let _gone = WsPairMasters(ws_pair_masters(&app).into_iter().filter(|p| !masters.contains(p)).collect());
        let composite = app.active;
        assert_ne!(composite, source, "on the composite card");
        let cards = app.variants.len();
        let stub = ws_stub(vec![ws_reply("Going back.", serde_json::json!([{"step": "undo", "n": 1}]))], |_| {});
        app.workshop_run.cfg = Some(ws_cfg(&stub.url));
        ws_say(&ctx, &mut app, &mut frame, "undo that");
        stub.join();
        assert_eq!(app.active, source, "back on the card it came from: {:?}", app.workshop.view.lines);
        assert_eq!(app.variants.len(), cards, "the composite card stays");
        assert!(ws_last_text(&app).contains(&trf(Lang::En, "Went back {n} step(s).", &[("n", "1")])));
    }

    /// A typed "continue" while a plan waits: the planner is asked, and when
    /// it re-emits the held steps unchanged and they make no paid call, they
    /// run without the button — the card says go ahead. A held step that can
    /// make a paid call is not confirmed by typing: the old card is dropped
    /// and a new one waits (decision 1).
    ///
    /// MUTATIONS THIS CATCHES: the typed message dropping the plan as before
    /// (no composite); `typed_continue` bypassed for a paid step (the refined
    /// adjust would start, and the stub would see a third request).
    #[test]
    fn ws_pair_typed_continue_confirms_an_unpaid_plan_and_not_a_paid_one() {
        let fake = Arc::new(WsPairFake::default());
        let stub = ws_stub(vec![ws_pair_composite_reply(), ws_reply("Doing it now.", ws_pair_composite_steps())], |_| {});
        let (mut app, ctx, _scrub, _b) = ws_pair_app("typed", Lang::En, &stub.url, Some(&fake));
        let mut frame = 0;
        let masters = ws_pair_masters(&app);
        ws_say(&ctx, &mut app, &mut frame, "put B's ground in");
        ws_say(&ctx, &mut app, &mut frame, "continue");
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
        stub.join();
        let _gone = WsPairMasters(ws_pair_masters(&app).into_iter().filter(|p| !masters.contains(p)).collect());
        assert_eq!(fake.composited.lock().unwrap().len(), 1, "the typed continue ran the held composite: {:?}", app.workshop.view.lines);
        assert_eq!(ws_kinds(&app), ["user", "workshop", "plan:Some(Continued)", "user", "workshop", "step:Done", "workshop"]);
        // A paid one: the refined adjust waits again.
        let refine = serde_json::json!([{"step": "adjust", "direction": "warmer", "from": "current", "refine": true}]);
        let stub = ws_stub(vec![ws_reply("A checked pass.", refine.clone()), ws_reply("Checking it.", refine)], |_| {});
        app.workshop_run.cfg = Some(ws_cfg(&stub.url));
        app.on_workshop_intent(Intent::NewConversation);
        ws_say(&ctx, &mut app, &mut frame, "make it warmer and check it");
        ws_say(&ctx, &mut app, &mut frame, "continue");
        let bodies = stub.bodies();
        stub.join();
        assert_eq!(bodies.len(), 2, "no paid call started");
        assert_eq!(ws_kinds(&app), ["user", "workshop", "plan:Some(Cancelled)", "user", "workshop", "plan:None"]);
        assert!(!app.busy);
    }

    /// A stack whose frames cannot be stacked is refused BEFORE a plan card
    /// shows: the planner's worker runs the pre-flight, the step fails in the
    /// user's words and the planner is asked again with the refusal.
    ///
    /// MUTATION THIS CATCHES: the pre-flight skipped (a plan card for a stack
    /// that would fail after the yes).
    #[test]
    fn ws_pair_an_incompatible_stack_is_refused_before_a_card_shows() {
        let fake = Arc::new(WsPairFake::default());
        *fake.stack.lock().unwrap() = Some(wsp::Refusal::NotSameSize { a: (96, 64), b: (48, 32) });
        let stack = serde_json::json!([{"step": "stack", "kind": "hdr", "frames": ["B"], "tripod": false}]);
        let stub = ws_stub(vec![ws_reply("Merging the bracket.", stack), ws_reply("Those two cannot be merged.", serde_json::json!([]))], |_| {});
        let (mut app, ctx, _scrub, _b) = ws_pair_app("stack-refused", Lang::Zh, &stub.url, Some(&fake));
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "merge A and B");
        let bodies = stub.bodies();
        stub.join();
        assert!(!ws_kinds(&app).iter().any(|k| k.starts_with("plan")), "{:?}", ws_kinds(&app));
        assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Failed", "workshop", "workshop"]);
        assert!(bodies[1].contains("differ in size"), "the planner reads the refusal");
        let words = crate::panels::workshop_pair::refusal_words(Lang::Zh, &wsp::Refusal::NotSameSize { a: (96, 64), b: (48, 32) });
        assert!(app.workshop.view.lines.iter().any(|l| matches!(l, Line::Workshop { text, .. } if text.contains(&words))), "{words}");
    }

    /// A stack's numbers — the worst frame's travel, the uncovered share, the
    /// HDR headroom — reach the transcript the planner reads (they were
    /// dropped before phase 2). A real tripod stack of two same-size frames.
    ///
    /// MUTATION THIS CATCHES: the landing's facts left `null`.
    #[test]
    fn ws_pair_stack_facts_reach_the_transcript() {
        let fake = Arc::new(WsPairFake::default());
        let stack = serde_json::json!([{"step": "stack", "kind": "noise", "frames": ["B"], "tripod": true}]);
        let stub = ws_stub(vec![ws_reply("Merging the two.", stack)], |_| {});
        let (mut app, ctx, _scrub, _b) = ws_pair_app("stack-facts", Lang::En, &stub.url, Some(&fake));
        let mut frame = 0;
        let masters = ws_pair_masters(&app);
        ws_say(&ctx, &mut app, &mut frame, "merge A and B to clean the noise");
        stub.join();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
        let _gone = WsPairMasters(ws_pair_masters(&app).into_iter().filter(|p| !masters.contains(p)).collect());
        let t = app.workshop_run.transcript_text();
        assert!(t.contains("\"travel_px\":") && t.contains("\"uncovered\":") && t.contains("\"headroom_ev\":"), "{t}");
    }

    /// A photo keeps its letter for the life of the conversation: with A, B
    /// and C on the bench and the conversation started, taking B off leaves C
    /// as C — on the bench, for the planner, and for a step that names it — and
    /// a photo added after gets D, never B. A new conversation letters the
    /// bench afresh.
    ///
    /// MUTATION THIS CATCHES: the letter read off the position (C would be B,
    /// and a measure of "C" would refuse).
    #[test]
    fn ws_pair_a_removed_bench_photo_does_not_rename_the_others() {
        let fake = Arc::new(WsPairFake::default());
        let stub = ws_stub(
            vec![
                ws_reply("Noted.", serde_json::json!([])),
                ws_reply("Measuring C.", serde_json::json!([{"step": "measure", "other": "C", "areas": ["all"]}])),
                ws_reply("Done.", serde_json::json!([])),
            ],
            |_| {},
        );
        let (mut app, ctx, _scrub, b) = ws_pair_app("letters", Lang::En, &stub.url, Some(&fake));
        let c = b.with_file_name("_workshop-third.jpg");
        std::fs::copy(&b, &c).unwrap();
        app.workshop.view.bench.push(BenchPhoto { path: c.clone() });
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "what is on the bench?");
        app.on_workshop_intent(Intent::RemovePhoto(1));
        let view = &app.workshop.view;
        assert_eq!(view.bench.len(), 2);
        assert_eq!(crate::panels::workshop_pair::letter(view, 1), "C", "C stays C");
        ws_say(&ctx, &mut app, &mut frame, "measure C on this one");
        let bodies = stub.bodies();
        stub.join();
        assert!(bodies[1].contains("Bench: A (") && bodies[1].contains("; C (image, 96 x 64)") && !bodies[1].contains("; B ("), "{}", bodies[1]);
        assert_eq!(fake.measured.lock().unwrap().first().map(|m| m.0.clone()), Some(c.clone()), "the measure of C reads C's file");
        app.workshop.view.bench.push(BenchPhoto { path: c.with_file_name("_workshop-later.jpg") });
        assert_eq!(crate::panels::workshop_pair::letter(&app.workshop.view, 2), "D", "a new photo never takes B");
        app.on_workshop_intent(Intent::NewConversation);
        assert_eq!(crate::panels::workshop_pair::letter(&app.workshop.view, 1), "B", "a new conversation letters afresh");
    }

    /// The box of a TURNED photo reaches the measure's job in the master
    /// frame — the photo before the photographer's quarter turn — and the map
    /// comes back turned as the canvas shows the photo.
    ///
    /// MUTATIONS THIS CATCHES: the plate-frame box handed over as it is (the
    /// job's box would be the drawn one); the turn undone the wrong way round
    /// (left 0.1, top 0.4 …); the map shown un-turned (64 x 48).
    #[test]
    fn ws_pair_the_box_of_a_turned_photo_reaches_the_job_in_the_master_frame() {
        let fake = Arc::new(WsPairFake::default());
        let measure = serde_json::json!([{"step": "measure", "other": "B", "areas": ["box"]}]);
        let stub = ws_stub(vec![ws_reply("Measuring the box.", measure), ws_reply("Measured.", serde_json::json!([]))], |_| {});
        let (mut app, ctx, _scrub, _b) = ws_pair_app("turned-box", Lang::En, &stub.url, Some(&fake));
        app.rotate_photo(1, &ctx);
        assert_eq!(app.recipe.quarter_turns, 1, "{}", app.status);
        let mut frame = 0;
        ws_canvas_settled(&ctx, &mut app, &mut frame);
        app.region = Some([0.1, 0.5, 0.6, 0.9]);
        ws_say(&ctx, &mut app, &mut frame, "measure the part in the box");
        stub.join();
        let region = fake.measured.lock().unwrap().first().and_then(|m| m.2).expect("the job had a box");
        // A clockwise quarter turn shows master point (u, v) at (1 − v, u):
        // the drawn box's corners come back as (v, 1 − u).
        for (got, want) in [(region.left, 0.5), (region.top, 0.4), (region.right, 0.9), (region.bottom, 0.9)] {
            assert!((got - want).abs() < 1e-6, "{region:?}");
        }
        let Some(Line::Picture(p)) = app.workshop.view.lines.iter().find(|l| matches!(l, Line::Picture(_))) else { panic!("no map line") };
        assert_eq!(p.image.size, [48, 64], "the map is turned with the photo");
    }

    /// With the REAL blocks (no fake), a measure of two photos that cannot be
    /// aligned (B, a gradient, has no outline to slide against A's straight
    /// one, so no placement overlaps) ends as an ordinary failed step whose
    /// words say, in the user's language, that the two skylines overlap over
    /// none of this photo's width — the aligner's own reason, not a folded
    /// one; the planner is asked again and the composer is free.
    ///
    /// MUTATIONS THIS CATCHES: the block's refusal read as a panic or left the
    /// turn running; the line in English in the Chinese UI.
    #[test]
    fn ws_pair_with_the_real_blocks_a_measure_that_cannot_align_fails_cleanly() {
        for lang in [Lang::En, Lang::Zh] {
            let measure = serde_json::json!([{"step": "measure", "other": "B", "areas": ["all"]}]);
            let stub = ws_stub(vec![ws_reply("Measuring.", measure), ws_reply("That is not available yet.", serde_json::json!([]))], |_| {});
            let (mut app, ctx, _scrub, _b) = ws_pair_app(&format!("stand-in-{lang:?}"), lang, &stub.url, None);
            let mut frame = 0;
            ws_say(&ctx, &mut app, &mut frame, "measure B on this one");
            let bodies = stub.bodies();
            stub.join();
            assert!(!app.workshop_run.in_turn() && !app.busy && app.workshop.view.activity == Activity::Idle);
            assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Failed", "workshop", "workshop"], "{lang:?}");
            let refusal = wsp::Refusal::SkylineOverlap { share: 0.0 };
            assert!(bodies[1].contains(&refusal.why()), "the planner reads the refusal: {}", bodies[1].chars().take(4000).collect::<String>());
            let words = crate::panels::workshop_pair::refusal_words(lang, &refusal);
            let closing = ws_last_text(&app);
            assert!(closing.contains(&trf(lang, "That did not work: {why}.", &[("why", &words)])), "{lang:?}: {closing}");
        }
    }

    /// Every new line has its Chinese and its English: each phase-2 note, each
    /// refusal, each area and each step in words differs between the two
    /// languages, leaves no placeholder unfilled, and the areas read 天空 /
    /// 地面 / 主体 / 你画的框 / 整张.
    ///
    /// MUTATION THIS CATCHES: a key without its zh entry (the zh line is the
    /// English), or a placeholder renamed in one language.
    #[test]
    fn ws_pair_every_new_line_reads_in_both_languages() {
        use crate::panels::workshop_pair::{pair_step_words, refusal_words};
        use crate::panels::workshop_pair_words::area_words;
        use autoshade::workshop::keys;
        let note = |key: &'static str, pairs: &[(&'static str, &str)]| autoshade::rationale::Note::new(key, pairs.iter().map(|(k, v)| (*k, v.to_string())).collect());
        let ground = [("other", "B"), ("area", "ground"), ("share", "30")];
        let notes = [
            note(keys::PAIR_MEASURED, &[("other", "B"), ("regions", "the sky lines up"), ("ev", "0.4")]),
            note(keys::PAIR_NO_TEXTURE, &ground),
            note(keys::CANNOT_VIEWPOINT, &ground),
            note(keys::CANNOT_LIGHT, &ground),
            note(keys::PAIR_UNCOVERED, &ground),
            note(keys::COMPOSITED, &[("other", "B"), ("area", "ground"), ("card", "Composite 1"), ("share", "48")]),
            note(keys::GRAIN_MATCHED, &[("area", "ground"), ("before", "0.10"), ("after", "0.98")]),
            note(keys::DEHAZED, &[("area", "ground"), ("removed", "4.2")]),
            note(keys::PAIR_FILL_USED, &[("photo", "C"), ("other", "B"), ("share", "15"), ("joined", "1.2")]),
            note(keys::PAIR_FILL_LEFT_OUT, &[("photo", "D"), ("why", "the two skylines do not look alike"), ("shown_why", "两条天际线不像")]),
        ];
        let mut lines: Vec<(String, String)> = notes.iter().map(|n| (ws_pair_note(Lang::En, n), ws_pair_note(Lang::Zh, n))).collect();
        let refusals = [
            wsp::Refusal::OtherNotOnBench { other: "C".into() },
            wsp::Refusal::OtherIsCanvas { other: "A".into() },
            wsp::Refusal::NoBox,
            wsp::Refusal::NoSegmenter { area: wsp::Area::Sky },
            wsp::Refusal::SegmenterFailed { area: wsp::Area::Subject, why: "x".into() },
            wsp::Refusal::TooSmall { area: wsp::Area::Box, share: 0.004 },
            wsp::Refusal::NoBorder { area: wsp::Area::Ground },
            wsp::Refusal::NoOverlap { share: 0.2 },
            wsp::Refusal::NotSameSize { a: (2, 1), b: (1, 2) },
            wsp::Refusal::NotSameLens,
            wsp::Refusal::Unreadable { photo: "B".into(), why: "x".into() },
            wsp::Refusal::Cancelled,
        ];
        lines.extend(refusals.iter().map(|r| (refusal_words(Lang::En, r), refusal_words(Lang::Zh, r))));
        let measure: autoshade::workshop::Step =
            serde_json::from_value(serde_json::json!({"step": "measure", "other": "b", "areas": ["all", "sky", "ground", "subject", "box"]})).unwrap();
        for step in [measure, ws_pair_composite_step()] {
            lines.push((pair_step_words(Lang::En, &step), pair_step_words(Lang::Zh, &step)));
        }
        for (en, zh) in &lines {
            assert_ne!(en, zh, "a line without its Chinese: {en}");
            assert!(!en.contains('{') && !zh.contains('{'), "a placeholder left: {en} / {zh}");
        }
        let zh_areas: Vec<&str> = ["sky", "ground", "subject", "box", "all"].iter().map(|a| area_words(Lang::Zh, a)).collect();
        assert_eq!(zh_areas, ["天空", "地面", "主体", "你画的框", "整张"]);
        let (en, zh) = &lines[lines.len() - 2];
        assert!(zh.contains("天空、地面、主体、你画的框") && en.contains("photo B"), "{en} / {zh}");
    }

    /// What a stage could not do, as the window says it: every line the
    /// library builds from a composite's caveats and a measure's skyline,
    /// and every aligner refusal, reads in Chinese and in English, each with
    /// its reported number and no placeholder left, and the English with no
    /// jargon ("airlight", "BIC", "NCC").
    ///
    /// MUTATIONS THIS CATCHES: a new key without its Chinese (the zh line is
    /// the English), a number dropped from one language, a refusal folded
    /// into another's words.
    #[test]
    fn ws_pair_what_a_stage_could_not_do_reads_in_both_languages() {
        use crate::panels::workshop_pair::refusal_words;
        use wsp::{Caveat, HazeOutcome};
        let area = wsp::Area::Ground;
        let mut report = ws_pair_report();
        report.replaced_share = 0.42;
        report.grain = None;
        report.haze = None;
        report.caveats = vec![
            Caveat::Viewpoint { area, share: 0.29, px: 58.8 },
            Caveat::OtherDetail { area, share: 0.35 },
            Caveat::NoDetail { area, share: 0.18 },
            Caveat::SkylineEstimated { share: 0.243 },
            Caveat::HazeLeft { area, share: 0.33 },
            Caveat::NoHaze { area },
            Caveat::FacesKeptHaze { faces: 2 },
            Caveat::HazeNotRun { area, why: HazeOutcome::FitOnBound { parameter: "c" } },
            Caveat::HazeNotRun { area, why: HazeOutcome::TooFewRows { rows: 1 } },
            Caveat::HazeNotRun { area, why: HazeOutcome::PoorGroundFit { rms: 0.0712 } },
            Caveat::HazeNotRun { area, why: HazeOutcome::NoAirlight },
            Caveat::HazeNotRun { area, why: HazeOutcome::NoSky },
            Caveat::LightOneRatio { area, flat: Some(0.407), best: Some(0.412) },
            Caveat::LightOneRatio { area, flat: None, best: None },
            Caveat::LightsKeptOut { count: 30 },
        ];
        let numbers = ["59", "35", "18", "24", "33", "", "2", "", "1", "0.071", "B", "", "0.412", "42", "30"];
        let notes = wsr::composite_caveats("B", &[], &report);
        assert_eq!(notes.len(), numbers.len());
        let mut lines: Vec<(String, String)> = Vec::new();
        for (n, num) in notes.iter().zip(numbers) {
            let (en, zh) = (ws_pair_note(Lang::En, n), ws_pair_note(Lang::Zh, n));
            assert!(en.contains(num) && zh.contains(num), "{num:?} in both: {en} / {zh}");
            lines.push((en, zh));
        }
        let mut align = ws_pair_align();
        align.detail.coverage = wsp::Coverage { measured_share: 0.757, columns: 600, unmeasured_x: Vec::new() };
        let sky = wsr::measure_caveats("B", &align, &ws_pair_check()).into_iter().find(|n| n.key == autoshade::workshop::keys::PAIR_SKYLINE_ESTIMATED).expect("the skyline line");
        lines.push((ws_pair_note(Lang::En, &sky), ws_pair_note(Lang::Zh, &sky)));
        let refusals = [
            wsp::Refusal::NoSky { share: 0.01 },
            wsp::Refusal::SearchEdge { params: vec!["roll".into()], similarity: 0.85 },
            wsp::Refusal::SkylinesUnlike { similarity: 0.71 },
            wsp::Refusal::SkylineAmbiguous { best: 0.2, alt: 0.3 },
            wsp::Refusal::SkylineOverlap { share: 0.12 },
            wsp::Refusal::FewTiles { good: 7 },
            wsp::Refusal::NoMemory { need_mb: 3600, free_mb: 2100 },
        ];
        for (r, num) in refusals.iter().zip(["", "", "0.71", "", "12", "7", "3600"]) {
            let (en, zh) = (refusal_words(Lang::En, r), refusal_words(Lang::Zh, r));
            assert!(en.contains(num) && zh.contains(num), "{num:?} in both: {en} / {zh}");
            lines.push((en, zh));
        }
        for (en, zh) in &lines {
            assert_ne!(en, zh, "a line without its Chinese: {en}");
            assert!(!en.contains('{') && !zh.contains('{'), "a placeholder left: {en} / {zh}");
            for jargon in ["airlight", "BIC", "NCC"] {
                assert!(!en.contains(jargon), "{jargon} in: {en}");
            }
        }
    }

    /// Not a check — the camera for the two-photo steps:
    /// `AUTOSHADE_SHOT_DIR=<dir> cargo test … ws_pair_screenshots -- --ignored`.
    /// Chinese, Dark: a measure's result as the real driver leaves it against
    /// a stub and faked pair tools (the program's lines, the map, the plan
    /// card), and the same with the map open large over the canvas.
    #[test]
    #[ignore = "writes PNGs for a person to look at"]
    fn ws_pair_screenshots() {
        let dir = std::path::PathBuf::from(std::env::var("AUTOSHADE_SHOT_DIR").expect("AUTOSHADE_SHOT_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = Arc::new(WsPairFake::default());
        let measure = ws_reply(
            "我先量一下两张照片。",
            serde_json::json!([{"step": "measure", "other": "B", "areas": ["sky", "ground"]}, {"step": "set", "values": [{"control": "sharpening", "value": 30}]}]),
        );
        let composite = ws_reply("地面可以整块换成 B 的，要继续吗？", ws_pair_composite_steps());
        let stub = ws_stub(vec![measure, composite], |_| {});
        let (mut app, ctx, _scrub, _b) = ws_pair_app("shots", Lang::Zh, &stub.url, Some(&fake));
        app.view_mode = ViewMode::AfterOnly;
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "把 B 的地面换进来，天空别动。");
        stub.join();
        for (kind, size) in [("wide", egui::vec2(1400.0, 880.0)), ("980", egui::vec2(980.0, 620.0))] {
            app.workshop.view.shown = None;
            full_window_shot(&mut app, crate::theme::ThemePref::Dark, size).save(dir.join(format!("ws-pair-measure-Zh-Dark-{kind}.png"))).unwrap();
            app.workshop.view.shown = app.workshop.view.lines.iter().position(|l| matches!(l, Line::Picture(_)));
            full_window_shot(&mut app, crate::theme::ThemePref::Dark, size).save(dir.join(format!("ws-pair-map-open-Zh-Dark-{kind}.png"))).unwrap();
        }
    }

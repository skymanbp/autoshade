// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the
// Workshop with three photos and more in the window — measures that run
// together, composites chained card on card, and the planner's picture
// budget on a big bench. The real driver over a synthetic photo, the
// planner on a loopback stub, the pair tools faked (`workshop_pair.rs`'s
// fixtures); no model, no sidecar, no network.

    /// What the chain's faked composite was handed: A's pixels and A's source.
    type WsPairChainSeen = Arc<std::sync::Mutex<Vec<(PathBuf, PathBuf)>>>;

    /// `ws_pair_maker`'s fakes, with a composite that records which file it
    /// read as A and as A's source.
    fn ws_pair_chain_maker(fake: &Arc<WsPairFake>, seen: &WsPairChainSeen) -> crate::panels::workshop_pair::PairMaker {
        let (base, seen) = (ws_pair_maker(fake), Arc::clone(seen));
        Arc::new(move || {
            let seen = Arc::clone(&seen);
            wsr::PairTools {
                composite: Box::new(move |job: &wsr::CompositeJob<'_>| {
                    seen.lock().unwrap().push((job.a.to_path_buf(), job.a_source.to_path_buf()));
                    let picture = image::DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(96, 64, image::Rgb([30_000u16, 20_000, 10_000])));
                    Ok(wsr::Composited { picture, baked: None, report: ws_pair_report(), map: None, memory: Default::default() })
                }),
                ..base()
            }
        })
    }

    /// `ws_pair_app` with `extra` more photos on the bench after B (C, D, …),
    /// each a copy of B under its own name in the photo's folder.
    fn ws_pair_bench(tag: &str, url: &str, fake: &Arc<WsPairFake>, extra: usize) -> (AutoShadeApp, egui::Context, Scrub, Vec<PathBuf>) {
        let (mut app, ctx, scrub, b) = ws_pair_app(tag, Lang::En, url, Some(fake));
        let mut bench = vec![b.clone()];
        for i in 0..extra {
            let p = b.with_file_name(format!("_workshop-more-{i}.jpg"));
            std::fs::copy(&b, &p).unwrap();
            app.workshop.view.bench.push(BenchPhoto { path: p.clone() });
            bench.push(p);
        }
        (app, ctx, scrub, bench)
    }

    /// Two measures in one reply both run in the window, and ONE re-plan
    /// follows with both maps — B's then C's, before the bench photos — each
    /// measure's lines and map in the chat, the step after the run not run
    /// and said.
    ///
    /// MUTATIONS THIS CATCHES: the reply ending at the first measure (C never
    /// measured, a re-plan between the two); one map kept for the turn (the
    /// second request without B's map); the set after the run run.
    #[test]
    fn ws_pair_two_measures_in_one_reply_run_together() {
        let fake = Arc::new(WsPairFake::default());
        let first = ws_reply(
            "I'll measure both.",
            serde_json::json!([
                {"step": "measure", "other": "B", "areas": ["sky"]},
                {"step": "measure", "other": "C", "areas": ["ground"]},
                {"step": "set", "values": [{"control": "sharpening", "value": 30}]}
            ]),
        );
        let stub = ws_stub(vec![first, ws_pair_composite_reply()], |_| {});
        let (mut app, ctx, _scrub, bench) = ws_pair_bench("two-measures", &stub.url, &fake, 1);
        let mut frame = 0;
        let sharpening = app.recipe.sharpening;
        ws_say(&ctx, &mut app, &mut frame, "the sky of B and the ground of C");
        let bodies = stub.bodies();
        stub.join();
        assert_eq!(bodies.len(), 2, "one re-plan after the run");
        let measured: Vec<PathBuf> = fake.measured.lock().unwrap().iter().map(|m| m.0.clone()).collect();
        assert_eq!(measured, bench, "B, then C");
        for (n, caption) in [
            (3, autoshade::workshop::caption::map("A", "B")),
            (4, autoshade::workshop::caption::map("A", "C")),
            (5, autoshade::workshop::caption::bench("B")),
            (6, autoshade::workshop::caption::bench("C")),
        ] {
            assert!(bodies[1].contains(&format!("IMAGE {n} is {caption}.")), "IMAGE {n}: {caption}");
        }
        assert!(bodies[1].contains("not run, the reply ended at its measure"), "the set is said as not run");
        assert_eq!(app.recipe.sharpening, sharpening, "the set after the run did not run");
        assert_eq!(
            ws_kinds(&app),
            ["user", "workshop", "step:Done", "workshop", "picture", "step:Done", "workshop", "picture", "workshop", "workshop", "plan:None"],
            "{:?}",
            app.workshop.view.lines
        );
    }

    /// Two composites on one plan card run in order on Continue, the second
    /// on the card the first made: "Composite 1" then "Composite 2", the
    /// second job's A the first card's master, A's source the photo both
    /// times; the canvas ends on the second card.
    ///
    /// MUTATIONS THIS CATCHES: the second composite run on the photo (its A
    /// the photo); the lens read from a master (its source the master); one
    /// card for the two.
    #[test]
    fn ws_pair_two_composites_chain_card_on_card() {
        let fake = Arc::new(WsPairFake::default());
        let seen: WsPairChainSeen = Default::default();
        let steps = serde_json::json!([
            {"step": "composite", "other": "B", "area": "ground", "light": true, "grain": true, "dehaze": false},
            {"step": "composite", "other": "C", "area": "sky", "light": true, "grain": false, "dehaze": false}
        ]);
        let stub = ws_stub(vec![ws_reply("The ground from B, then the sky from C.", steps)], |_| {});
        let (mut app, ctx, _scrub, _bench) = ws_pair_bench("chain", &stub.url, &fake, 1);
        app.workshop_run.pair.tools = Some(ws_pair_chain_maker(&fake, &seen));
        let mut frame = 0;
        let (photo, masters, cards) = (app.src_path.clone().unwrap(), ws_pair_masters(&app), app.variants.len());
        ws_say(&ctx, &mut app, &mut frame, "ground from B, sky from C");
        stub.join();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        let _gone = WsPairMasters(ws_pair_masters(&app).into_iter().filter(|p| !masters.contains(p)).collect());
        assert_eq!(app.variants.len(), cards + 2, "two new cards");
        let names: Vec<Option<String>> = app.variants[cards..].iter().map(|v| v.name.clone()).collect();
        assert_eq!(names, [Some("Composite 1".to_string()), Some("Composite 2".to_string())]);
        assert_eq!(app.active, cards + 1, "the canvas is on the second");
        let first = app.variants[cards].origin.clone().expect("the first card's master");
        let jobs = seen.lock().unwrap().clone();
        assert_eq!(jobs, [(photo.clone(), photo.clone()), (first, photo)], "the second on the first card's master");
    }

    /// A bench of 13 in the window keeps to the budget: the photo the message
    /// names goes in alone, the other eleven share one contact sheet, four
    /// pictures in all.
    ///
    /// MUTATION THIS CATCHES: every bench photo sent alone (13 pictures).
    #[test]
    fn ws_pair_a_big_bench_goes_on_a_contact_sheet() {
        let fake = Arc::new(WsPairFake::default());
        let stub = ws_stub(vec![ws_reply("Noted.", serde_json::json!([]))], |_| {});
        let (mut app, ctx, _scrub, _bench) = ws_pair_bench("big-bench", &stub.url, &fake, 11);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "which of these has the best sky, C?");
        let bodies = stub.bodies();
        stub.join();
        let rest: Vec<String> = (1..=12).filter(|i| *i != 2).map(autoshade::workshop::bench_letter).collect();
        assert!(bodies[0].contains("IMAGE 3 is bench photo C as it opened."), "C, named, alone");
        let sheet = autoshade::workshop::pictures::sheet_caption(&rest);
        assert!(bodies[0].contains(&format!("IMAGE 4 is {sheet}.")), "the others on one sheet");
        assert_eq!(bodies[0].matches("input_image").count(), 4);
    }

// One part of the GUI's tests (src/bin/gui/tests.rs includes it): reference
// photos in the window — the step lines say them in both languages, an
// adjust after another bench photo sends that photo to the edit call, and a
// fill after one is refused, in the user's words, under a custom image
// template with no place for it. The planner on a loopback stub; no model,
// no sidecar, no native dialog.

    /// The steps' words name the photos they take after, in both languages.
    ///
    /// MUTATION: drop `with_refs` from `step_words` — the lines say no photo.
    #[test]
    fn workshop_a_step_with_refs_says_the_photo_it_takes_after() {
        let adjust = autoshade::workshop::Step::Adjust { direction: "warmer".into(), from: autoshade::workshop::Start::Current, refine: false, refs: vec!["b".into(), "C".into()] };
        assert_eq!(crate::panels::workshop_steps::step_words(Lang::En, &adjust), "Change the look: “warmer”, after B, C");
        assert_eq!(crate::panels::workshop_steps::step_words(Lang::Zh, &adjust), "调整样子：“warmer”，参照 B, C");
        let reimagine = autoshade::workshop::Step::Reimagine { prompt: "a film still".into(), refs: vec!["B".into()] };
        assert_eq!(
            crate::panels::workshop_steps::step_words(Lang::En, &reimagine),
            "Generate a new version of the whole photo: “a film still”, with photo B as the reference"
        );
        let plain = autoshade::workshop::Step::Reimagine { prompt: "a film still".into(), refs: Vec::new() };
        assert_eq!(crate::panels::workshop_steps::step_words(Lang::En, &plain), "Generate a new version of the whole photo: “a film still”");
    }

    /// An adjust after the other bench photo, planned and run in the window:
    /// the edit call carries that photo's picture after the start and names
    /// it a named photograph; the step ends Done; no file name reaches a
    /// request.
    ///
    /// MUTATION: start the adjust through `spawn_analyze` without the refs —
    /// the edit call carries one picture and this goes red.
    #[test]
    fn workshop_an_adjust_after_the_other_bench_photo_sends_it_to_the_edit_call() {
        let steps = serde_json::json!([{"step": "adjust", "direction": "like A", "from": "current", "refine": false, "refs": ["A"]}]);
        let stub = ws_stub(vec![ws_reply("Like A.", steps), ws_edits()], |_| {});
        let (mut app, ctx, scrub) = ws_photo_app("refs-adjust", Lang::En, &stub.url);
        let other = scrub.0[0].join("_workshop-other.jpg");
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(96, 64, image::Rgb([210, 150, 70]))).save(&other).unwrap();
        app.workshop.view.bench = vec![BenchPhoto { path: other.clone() }];
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "make it look like A");
        let bodies = stub.bodies();
        stub.join();
        assert_eq!(app.workshop.view.active, Some(1), "the open photo is B");
        assert_eq!(bodies.len(), 2, "the planner and ONE edit request");
        assert_eq!(bodies[1].matches("input_image").count(), 2, "the start and A");
        assert!(bodies[1].contains("REFERENCES - photographs the photographer NAMED as the look to reach"), "{}", &bodies[1][..400.min(bodies[1].len())]);
        for b in &bodies {
            assert!(!b.contains("_workshop-other") && !b.contains("_workshop-photo"), "no file name reaches a request");
        }
        assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Done", "workshop+refine"], "{:?}", app.workshop.view.lines);
        let _ = std::fs::remove_dir_all(autoshade::store::develop_dir(&other));
    }

    /// A fill after another bench photo, with a custom image template that has
    /// no place for a reference, is refused before anything starts, in the
    /// user's words, the planner reading the English.
    #[test]
    fn workshop_a_fill_after_a_photo_is_refused_under_a_template_without_a_place() {
        let (mut app, _ctx, scrub) = ws_photo_app("refs-fill", Lang::Zh, "http://127.0.0.1:1");
        let other = scrub.0[0].join("_workshop-other.jpg");
        ws_picture().save(&other).unwrap();
        app.workshop.view.bench = vec![BenchPhoto { path: other }, BenchPhoto { path: app.src_path.clone().unwrap() }];
        app.workshop.view.active = Some(1);
        let mut cfg = ws_cfg("http://127.0.0.1:1");
        cfg.image_gen_endpoint = Some(r#"{"path":"/image/edit","body":{"prompt":"{prompt}","images":["{image}"]}}"#.into());
        app.workshop_run.cfg = Some(cfg);
        let step = autoshade::workshop::Step::Fill { target: autoshade::workshop::FillTarget::Found, prompt: Some("the sky of A".into()), refs: vec!["A".into()] };
        let crate::panels::workshop_steps::Started::Now(o) = app.ws_start(&step, None) else { panic!("refused at once") };
        assert!(!o.ok && !app.busy, "nothing started");
        assert!(o.note.args.iter().any(|(k, v)| *k == "why" && v == autoshade::image_endpoint::NO_REFERENCE), "{:?}", o.note);
        let shown = crate::panels::workshop_steps::note_text(Lang::Zh, &o.note);
        assert!(shown.contains("{reference}") && shown.contains("模板"), "{shown}");
    }

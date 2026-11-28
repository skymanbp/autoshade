// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the
// Workshop mode (spec-phase1.md §5, 2026-11-28) — its screen, the chat panel
// as a view over plain data, the intents it emits, and the bench.

    use crate::panels::workshop::{Activity, BenchPhoto, Intent, Line, PlanAnswer, PlanCard, StepState, CHAT_LAID};

    /// The photo open in every Workshop test, and a second one on the bench.
    const WS_PHOTO: &str = "D:/library/_buttons.ARW";
    const WS_OTHER: &str = "D:/library/_evening-02.jpg";

    /// The workspace fixture (`app_with_every_button`: a photo open, two
    /// cards, a mask brush armed) in the Workshop, past the mode page.
    fn workshop_app(lang: Lang) -> AutoShadeApp {
        let mut app = app_with_every_button(lang);
        app.mode = Mode::Workshop;
        app.mode_chosen_this_launch = true;
        app
    }

    /// A key press (or release) with its modifiers.
    fn key(key: egui::Key, modifiers: egui::Modifiers, pressed: bool) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }
    }

    /// A context with the app's fonts and theme, and an After and a Before
    /// texture on the app, so the canvas draws its picture.
    fn workshop_ctx(app: &mut AutoShadeApp) -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::install_theme(&ctx, app.theme);
        let tex = |name: &str| {
            let px = vec![egui::Color32::from_rgb(90, 120, 160); 300 * 200];
            ctx.load_texture(name, egui::ColorImage { size: [300, 200], pixels: px }, egui::TextureOptions::LINEAR)
        };
        app.after_tex = Some(tex("after"));
        app.before_tex = Some(tex("before"));
        ctx
    }

    /// `n` whole-app frames with no input; the last one's output.
    fn settle(ctx: &egui::Context, app: &mut AutoShadeApp, size: egui::Vec2, frame: &mut usize, n: usize) -> egui::FullOutput {
        let mut out = None;
        for _ in 0..n {
            crate::buttons::DRAWN.with_borrow_mut(Vec::clear);
            out = Some(app_frame(ctx, app, size, *frame, Vec::new()));
            *frame += 1;
        }
        out.expect("at least one frame")
    }

    /// The rect a panel of this id stood at in `ctx`'s latest frame.
    fn panel_rect(ctx: &egui::Context, id: &str) -> Option<egui::Rect> {
        egui::containers::panel::PanelState::load(ctx, egui::Id::new(id)).map(|s| s.rect)
    }

    /// What the chat laid this frame, of one kind.
    fn chat_laid(kind: &str) -> Vec<egui::Rect> {
        CHAT_LAID.with_borrow(|l| l.iter().filter(|(k, _)| *k == kind).map(|(_, r)| *r).collect())
    }

    /// The button of this label the last frame drew.
    fn drawn_button(label: &str) -> Option<egui::Rect> {
        crate::buttons::DRAWN.with_borrow(|d| d.iter().find(|b| b.label == label).map(|b| b.rect))
    }

    /// Click into the chat's input box, so it holds the keyboard.
    fn focus_input(ctx: &egui::Context, app: &mut AutoShadeApp, size: egui::Vec2, frame: &mut usize) {
        let input = *chat_laid("input").first().expect("the input box was laid");
        click_at(ctx, app, size, frame, input.center());
        settle(ctx, app, size, frame, 1);
        assert!(
            ctx.memory(|m| m.has_focus(crate::panels::workshop::input_id())),
            "the click put the keyboard in the input box"
        );
    }

    /// A realistic conversation: the user, a reply, steps (done, failed,
    /// running), an error, a long reply, and a plan waiting for an answer.
    fn fake_conversation(lang: Lang) -> Vec<Line> {
        let zh = lang == Lang::Zh;
        let t = |en: &str, zh_text: &str| if zh { zh_text.to_owned() } else { en.to_owned() };
        vec![
            Line::User(t("Make the sky a little darker and leave the rocks as they are.", "天空再暗一点，地面别动。")),
            Line::Step { text: t("Found the sky", "找到了天空"), state: StepState::Done },
            Line::Step { text: t("Darkened the sky", "压暗了天空"), state: StepState::Done },
            Line::Workshop {
                text: t(
                    "Done — the sky is about a third of a stop darker and the rocks are as they were. Say so if you want it darker still.",
                    "好了：天空暗了大约三分之一档，地面没动。还想更暗就说。",
                ),
                refine: true,
            },
            Line::User(t("Take out the power line on the left.", "把左边那条电线去掉。")),
            Line::Step { text: t("Looking for the power line", "正在找电线"), state: StepState::Failed },
            Line::Error(t(
                "The picture service did not answer in time. Nothing was changed; try again in a minute.",
                "生图服务没有按时回应。照片没有改动，过一分钟再试。",
            )),
            Line::Workshop {
                text: t(
                    "I can remove it in two ways. The quick way paints over the line with the sky around it, which works well on a plain sky but can leave a faint smear where the line crosses the clouds. The careful way asks the picture service to redraw that strip of sky, which looks cleaner over clouds but takes about a minute and is one paid call. Either way the rest of the photo is left exactly as it is, and you can undo it.",
                    "可以用两种方式去掉。快的方式是用周围的天空把电线盖掉，天空干净的地方效果好，但电线穿过云的地方可能留下一点淡淡的印子。慢一点的方式是让生图服务把那一条天空重画一遍，穿过云的地方更干净，但要等大约一分钟，算一次付费调用。两种方式都不会动照片的其他地方，也都可以撤销。",
                ),
                refine: false,
            },
            Line::Plan(PlanCard {
                steps: vec![
                    t("Mark the power line on the left", "标出左边的电线"),
                    t("Redraw that strip of sky without it (a new version card)", "把那一条天空重画一遍，不带电线（生成新的版本卡片）"),
                ],
                paid_calls: 1,
                answer: None,
            }),
        ]
    }

    /// The Workshop screen, at the narrowest window and a wide one, in both
    /// languages: the bench on the left, the chat the full height on the
    /// right, the canvas between them with its picture centred, the version
    /// strip under the canvas ending at the chat's edge — and NO controls
    /// column (no panel of that id, and the canvas runs from the bench's edge
    /// to the chat's). The canvas keeps a sane share of the window. The
    /// toolbar is the reduced one the contract lists; the canvas says what a
    /// dragged box is for, and draws no tool hint.
    ///
    /// MUTATIONS THIS CATCHES: the controls column drawn in the Workshop too
    /// (the `chat_panel` branch of `upd_strips_and_side_panels` dropped) —
    /// the controls panel exists and the canvas no longer meets the chat;
    /// the chat registered after the strip — the strip runs under it and its
    /// bottom stops above the strip's; `toolbar_delivery` not read —
    /// Save develop and Export are missing.
    #[test]
    fn the_workshop_screen_is_bench_canvas_chat_and_strip_with_no_controls_column() {
        for lang in [Lang::En, Lang::Zh] {
            for size in [egui::vec2(980.0, 620.0), egui::vec2(1800.0, 1100.0)] {
                let at = format!("{lang:?} {}px", size.x);
                let mut app = workshop_app(lang);
                app.view_mode = ViewMode::AfterOnly;
                app.workshop.view.lines = fake_conversation(lang);
                let ctx = workshop_ctx(&mut app);
                let mut frame = 0;
                crate::canvas::PANES.with_borrow_mut(Vec::clear);
                let out = settle(&ctx, &mut app, size, &mut frame, 4);
                let bench = panel_rect(&ctx, crate::side_panel::BENCH_ID).expect("the bench is drawn");
                let chat = panel_rect(&ctx, crate::side_panel::CHAT_ID).expect("the chat is drawn");
                let strip = panel_rect(&ctx, "variants").expect("the version strip is drawn");
                assert!(panel_rect(&ctx, "controls").is_none(), "{at}: a controls column was drawn");
                assert!(panel_rect(&ctx, "gallery").is_none(), "{at}: the library was drawn in the bench's place");
                // Left to right: bench, canvas, chat.
                assert!(bench.left() <= 1.0 && chat.right() >= size.x - 1.0, "{at}: {bench:?} … {chat:?}");
                let (bw, cw) = (bench.width(), chat.width());
                assert!(
                    (crate::side_panel::BENCH_W_MIN - 1.0..=crate::side_panel::BENCH_W_MAX + 1.0).contains(&bw),
                    "{at}: bench {bw}"
                );
                assert!(
                    (crate::side_panel::CHAT_W_MIN - 1.0..=crate::side_panel::CHAT_W_MAX + 1.0).contains(&cw),
                    "{at}: chat {cw}"
                );
                // The chat runs from under the toolbar to the status bar; the
                // strip stands under the canvas and ends at the chat's edge.
                assert!(chat.bottom() >= strip.bottom() - 0.5, "{at}: the chat stops above the strip: {chat:?} {strip:?}");
                assert!(strip.right() <= chat.left() + 0.5, "{at}: the strip runs under the chat: {strip:?} {chat:?}");
                assert!(strip.left() <= bench.left() + 0.5, "{at}: the strip spans from the window's left: {strip:?}");
                // The canvas pane fills the space between the two columns.
                let panes = crate::canvas::PANES.with_borrow(Clone::clone);
                let pane = panes.last().expect("the canvas drew its pane");
                let bx = pane.pane.image_box;
                assert!(bx.left() - bench.right() < 20.0, "{at}: a gap between the bench and the canvas: {bench:?} {bx:?}");
                assert!(chat.left() - bx.right() < 20.0, "{at}: a gap between the canvas and the chat: {bx:?} {chat:?}");
                assert!(bx.width() >= 0.4 * size.x, "{at}: the canvas is cramped: {bx:?}");
                assert!(bx.bottom() <= strip.top() + 0.5, "{at}: the canvas runs under the strip");
                let img = pane.image.expect("the picture was drawn");
                assert!((img.center().x - bx.center().x).abs() <= 0.5, "{at}: picture not centred across its box");
                assert!((img.center().y - bx.center().y).abs() <= 0.5, "{at}: picture not centred down its box");
                // The toolbar the contract lists, and nothing of the full one.
                let drawn: Vec<String> = crate::buttons::DRAWN.with_borrow(|d| d.iter().map(|b| b.label.clone()).collect());
                for want in [
                    Mode::Workshop.name(lang),
                    tr(lang, "Open photo…"),
                    tr(lang, "↶ Undo"),
                    tr(lang, "↷ Redo"),
                    tr(lang, "◫ Compare"),
                    tr(lang, "Save develop"),
                    bar_label(tr(lang, "Export")),
                    "⚙",
                ] {
                    assert!(drawn.iter().any(|l| l == want), "{at}: the toolbar lacks {want:?}: {drawn:?}");
                }
                for gone in [tr(lang, "Reset"), tr(lang, "⭯ Turn left"), "⌨"] {
                    assert!(!drawn.iter().any(|l| l == gone), "{at}: the toolbar still has {gone:?}");
                }
                let texts = drawn_texts(&out.shapes);
                let hint = tr(lang, "Drag a box to point at an area · scroll to zoom · hold B to see the original");
                assert!(texts.iter().any(|t| t == hint), "{at}: the canvas's Workshop line is missing");
                for tool in [
                    tr(lang, "Mask brush — paint to select · 「Erase」 removes · 「Apply」 bakes · Esc cancels"),
                    tr(lang, "After — drag a box = local AI · scroll to zoom · space/middle-drag to pan · hold B to compare"),
                ] {
                    assert!(!texts.iter().any(|t| t == tool), "{at}: a tool hint is drawn on the Workshop's canvas: {tool:?}");
                }
                for gone in [tr(lang, "Develop"), tr(lang, "Exposure")] {
                    assert!(!texts.iter().any(|t| t == gone), "{at}: a control {gone:?} is drawn");
                }
            }
        }
    }

    /// Choosing the Workshop's card on the mode page enters the Workshop,
    /// whose screen draws the bench and the chat.
    ///
    /// MUTATION THIS CATCHES: `Mode::Workshop` left out of `Mode::ALL` (no
    /// fourth card to click) or its card laid outside the click rects.
    #[test]
    fn choosing_the_workshop_card_enters_the_workshop() {
        let size = egui::vec2(980.0, 620.0);
        let mut app = app_with_every_button(Lang::Zh);
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        app_frame(&ctx, &mut app, size, frame, Vec::new());
        frame += 1;
        let card = app.mode_card_rects.iter().find(|(m, _)| *m == Mode::Workshop).expect("a Workshop card").1;
        click_at(&ctx, &mut app, size, &mut frame, card.center());
        assert!(app.mode_chosen_this_launch && app.mode == Mode::Workshop);
        assert_eq!(app.status, tr(Lang::Zh, "Say what you would like done in the box on the right."));
        settle(&ctx, &mut app, size, &mut frame, 2);
        assert!(panel_rect(&ctx, crate::side_panel::BENCH_ID).is_some() && panel_rect(&ctx, crate::side_panel::CHAT_ID).is_some());
    }

    /// Every kind of line draws, in order, inside the panel: the user's on
    /// the right, the workshop's, the errors and the steps on the left, a
    /// long reply wrapped onto many lines instead of running past the edge —
    /// in both languages (Chinese has no spaces to break at), at the chat's
    /// narrowest and widest.
    ///
    /// MUTATION THIS CATCHES: a bubble laid with `layout_no_wrap` (or its wrap
    /// width taken from the window) runs past the list's right edge; the
    /// user's bubble aligned left like the others fails the side check.
    #[test]
    fn each_kind_of_line_draws_and_wraps_inside_the_chat() {
        for lang in [Lang::En, Lang::Zh] {
            for chat_w in [crate::side_panel::CHAT_W_MIN, crate::side_panel::CHAT_W_MAX] {
                let at = format!("{lang:?} chat {chat_w}");
                let size = egui::vec2(1600.0, 2400.0);
                let mut app = workshop_app(lang);
                app.workshop.view.lines = fake_conversation(lang);
                let ctx = workshop_ctx(&mut app);
                let id = egui::Id::new(crate::side_panel::CHAT_ID);
                let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(chat_w, 100.0));
                ctx.data_mut(|d| d.insert_persisted(id, egui::containers::panel::PanelState { rect }));
                let mut frame = 0;
                settle(&ctx, &mut app, size, &mut frame, 3);
                let kinds: Vec<&str> = CHAT_LAID.with_borrow(|l| {
                    l.iter().map(|(k, _)| *k).filter(|k| !matches!(*k, "list" | "input")).collect()
                });
                assert_eq!(
                    kinds,
                    ["user", "step", "step", "workshop", "user", "step", "error", "workshop", "plan"],
                    "{at}: every line, in order"
                );
                let list = chat_laid("list")[0];
                let gutter = controls_gutter(&ctx.style());
                let body_h = ctx.style().text_styles[&egui::TextStyle::Body].size;
                for (kind, r) in CHAT_LAID.with_borrow(Clone::clone) {
                    if matches!(kind, "list" | "input") {
                        continue;
                    }
                    assert!(r.left() >= list.left() - 0.5, "{at}: a {kind} line starts left of the list: {r:?} {list:?}");
                    assert!(r.right() <= list.right() - gutter + 0.5, "{at}: a {kind} line runs past the list: {r:?} {list:?}");
                }
                let users = chat_laid("user");
                let replies = chat_laid("workshop");
                for u in &users {
                    assert!((u.right() - (list.right() - gutter)).abs() <= 1.0, "{at}: the user's line stands at the right: {u:?}");
                    assert!(u.left() > list.left() + 10.0, "{at}: …and leaves room on its left: {u:?}");
                }
                for r in replies.iter().chain(&chat_laid("error")) {
                    assert!((r.left() - list.left()).abs() <= 1.0, "{at}: the workshop's line stands at the left: {r:?}");
                }
                let long = replies[1];
                assert!(long.height() > 4.0 * body_h, "{at}: the long reply wraps onto many lines: {long:?}");
                // The input box spans the panel too.
                let input = chat_laid("input")[0];
                assert!(input.right() <= list.right() + 0.5 && input.width() > 0.8 * list.width(), "{at}: {input:?} {list:?}");
            }
        }
    }

    /// A long conversation scrolls and stays on its newest line: after many
    /// lines the last one stands inside the list's visible rect, the first
    /// has scrolled out — and a line added later scrolls into view too.
    ///
    /// MUTATION THIS CATCHES: `stick_to_bottom(true)` dropped — the list
    /// stays at its top, the newest line below the visible rect.
    #[test]
    fn a_long_conversation_scrolls_and_sticks_to_the_newest_line() {
        let size = egui::vec2(1200.0, 700.0);
        let mut app = workshop_app(Lang::En);
        for k in 0..30 {
            app.workshop.view.lines.push(Line::User(format!("line {k}: a little warmer, please")));
            app.workshop.view.lines.push(Line::Workshop { text: format!("reply {k}: done, a touch warmer."), refine: false });
        }
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        settle(&ctx, &mut app, size, &mut frame, 6);
        let visible = |at: &str| {
            let list = chat_laid("list")[0];
            let lines: Vec<egui::Rect> = CHAT_LAID.with_borrow(|l| {
                l.iter().filter(|(k, _)| matches!(*k, "user" | "workshop")).map(|(_, r)| *r).collect()
            });
            let last = *lines.last().unwrap();
            assert!(list.contains_rect(last.shrink(0.5)), "{at}: the newest line {last:?} is out of the list {list:?}");
            assert!(lines[0].bottom() < list.top(), "{at}: the first line still shows — nothing scrolled");
        };
        visible("after 60 lines");
        app.workshop.view.lines.push(Line::Workshop { text: "one more reply, added later".into(), refine: false });
        settle(&ctx, &mut app, size, &mut frame, 4);
        visible("after a line was added");
    }

    /// A plan card shows its steps, its paid-call count and both buttons;
    /// each button emits its intent once — the card is marked answered and
    /// its buttons go, so a second click lands on nothing — and the answer
    /// is written on the card.
    ///
    /// MUTATION THIS CATCHES: `on_workshop_intent` no longer marking the plan
    /// answered — the buttons stay and the second click emits a second
    /// ConfirmPlan; the Continue button pushing CancelPlan fails the intent
    /// check.
    #[test]
    fn a_plan_card_shows_its_steps_and_cost_and_each_button_answers_it_once() {
        for (lang, label, intent, answer) in [
            (Lang::En, tr(Lang::En, "Continue"), Intent::ConfirmPlan, PlanAnswer::Continued),
            (Lang::Zh, tr(Lang::Zh, "Cancel"), Intent::CancelPlan, PlanAnswer::Cancelled),
        ] {
            let size = egui::vec2(1400.0, 900.0);
            let mut app = workshop_app(lang);
            app.workshop.view.lines = fake_conversation(lang);
            let ctx = workshop_ctx(&mut app);
            let mut frame = 0;
            let out = settle(&ctx, &mut app, size, &mut frame, 4);
            let texts = drawn_texts(&out.shapes);
            let Some(Line::Plan(plan)) = app.workshop.view.lines.last().cloned() else { unreachable!() };
            for (k, step) in plan.steps.iter().enumerate() {
                let want = format!("{}. {step}", k + 1);
                assert!(texts.contains(&want), "{lang:?}: step {want:?} is not drawn");
            }
            assert!(texts.iter().any(|t| *t == trf(lang, "Paid calls: {n}", &[("n", "1")])), "{lang:?}: the cost");
            assert!(drawn_button(tr(lang, "Continue")).is_some() && drawn_button(tr(lang, "Cancel")).is_some());
            let at = drawn_button(label).unwrap().center();
            click_at(&ctx, &mut app, size, &mut frame, at);
            settle(&ctx, &mut app, size, &mut frame, 2);
            click_at(&ctx, &mut app, size, &mut frame, at);
            let out = settle(&ctx, &mut app, size, &mut frame, 2);
            assert_eq!(app.workshop.emitted, vec![intent.clone()], "{lang:?}: {label} emitted once");
            let Some(Line::Plan(plan)) = app.workshop.view.lines.last() else { unreachable!() };
            assert_eq!(plan.answer, Some(answer), "{lang:?}");
            assert!(drawn_button(tr(lang, "Continue")).is_none(), "{lang:?}: an answered plan has no buttons");
            let said = if answer == PlanAnswer::Continued { tr(lang, "You said go ahead.") } else { tr(lang, "You cancelled this.") };
            assert!(drawn_texts(&out.shapes).iter().any(|t| t == said), "{lang:?}: the answer is written");
        }
    }

    /// Enter sends: the box's text goes out as `Send` and the box is cleared,
    /// and the user's own line is added to the conversation; Shift+Enter
    /// breaks the line and sends nothing; text of spaces and new lines only
    /// is not sent; and the Send button sends like Enter.
    ///
    /// MUTATION THIS CATCHES: the `return_key` left at egui's default — plain
    /// Enter inserts a new line as well as sending, and Shift+Enter inserts
    /// nothing; the `trim().is_empty()` guard dropped — the spaces go out as
    /// a `Send`.
    #[test]
    fn enter_sends_shift_enter_breaks_the_line_and_blank_text_is_not_sent() {
        for lang in [Lang::En, Lang::Zh] {
            let size = egui::vec2(1400.0, 900.0);
            let mut app = workshop_app(lang);
            let ctx = workshop_ctx(&mut app);
            let mut frame = 0;
            settle(&ctx, &mut app, size, &mut frame, 3);
            focus_input(&ctx, &mut app, size, &mut frame);
            let type_ = |app: &mut AutoShadeApp, frame: &mut usize, events: Vec<egui::Event>| {
                app_frame(&ctx, app, size, *frame, events);
                *frame += 1;
            };
            type_(&mut app, &mut frame, vec![egui::Event::Text("warmer".into())]);
            type_(&mut app, &mut frame, vec![key(egui::Key::Enter, egui::Modifiers::SHIFT, true)]);
            type_(&mut app, &mut frame, vec![egui::Event::Text("please".into())]);
            assert_eq!(app.workshop.input, "warmer\nplease", "{lang:?}: Shift+Enter broke the line");
            assert!(app.workshop.emitted.is_empty(), "{lang:?}: Shift+Enter sent: {:?}", app.workshop.emitted);
            type_(&mut app, &mut frame, vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)]);
            assert_eq!(app.workshop.emitted, vec![Intent::Send("warmer\nplease".into())], "{lang:?}");
            assert_eq!(app.workshop.input, "", "{lang:?}: the box is cleared");
            assert_eq!(app.workshop.view.lines, vec![Line::User("warmer\nplease".into())], "{lang:?}: the user's line");
            // Blank text: nothing goes out, by Enter or by the button.
            type_(&mut app, &mut frame, vec![egui::Event::Text("   ".into())]);
            type_(&mut app, &mut frame, vec![key(egui::Key::Enter, egui::Modifiers::SHIFT, true)]);
            type_(&mut app, &mut frame, vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)]);
            settle(&ctx, &mut app, size, &mut frame, 1);
            let send = drawn_button(tr(lang, "Send")).expect("Send is drawn");
            click_at(&ctx, &mut app, size, &mut frame, send.center());
            assert_eq!(app.workshop.emitted.len(), 1, "{lang:?}: blank text was sent: {:?}", app.workshop.emitted);
            // The button sends real text, and gives the box the keyboard back.
            app.workshop.input = "cooler".into();
            settle(&ctx, &mut app, size, &mut frame, 1);
            click_at(&ctx, &mut app, size, &mut frame, send.center());
            assert_eq!(app.workshop.emitted.last(), Some(&Intent::Send("cooler".into())), "{lang:?}: the Send button");
            assert_eq!(app.workshop.input, "");
            settle(&ctx, &mut app, size, &mut frame, 1);
            assert!(ctx.memory(|m| m.has_focus(crate::panels::workshop::input_id())), "{lang:?}: the box has the keyboard back");
        }
    }

    /// While something runs, Stop stands where Send was and emits `Stop`;
    /// Enter sends nothing then and the typed text waits in the box.
    ///
    /// MUTATION THIS CATCHES: Send still drawn while running (or Enter not
    /// gated on `running`) — a second turn starts over the first.
    #[test]
    fn while_running_stop_replaces_send_and_enter_waits() {
        let size = egui::vec2(1400.0, 900.0);
        let mut app = workshop_app(Lang::En);
        app.workshop.view.lines = vec![Line::User("make it warmer".into())];
        app.workshop.view.activity = Activity::Running("Making the photo warmer…".into());
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        let out = settle(&ctx, &mut app, size, &mut frame, 3);
        assert!(drawn_button(tr(Lang::En, "Send")).is_none(), "Send is drawn while running");
        let stop = drawn_button(tr(Lang::En, "Stop")).expect("Stop is drawn while running");
        assert!(drawn_texts(&out.shapes).iter().any(|t| t == "Making the photo warmer…"), "what is running is said");
        focus_input(&ctx, &mut app, size, &mut frame);
        app_frame(&ctx, &mut app, size, frame, vec![egui::Event::Text("and brighter".into())]);
        frame += 1;
        app_frame(&ctx, &mut app, size, frame, vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)]);
        frame += 1;
        assert!(app.workshop.emitted.is_empty(), "Enter sent while running: {:?}", app.workshop.emitted);
        assert_eq!(app.workshop.input, "and brighter", "the text waits in the box (and no new line)");
        click_at(&ctx, &mut app, size, &mut frame, stop.center());
        assert_eq!(app.workshop.emitted, vec![Intent::Stop]);
        // Idle again: Send is back.
        app.workshop.view.activity = Activity::Idle;
        settle(&ctx, &mut app, size, &mut frame, 2);
        assert!(drawn_button(tr(Lang::En, "Send")).is_some() && drawn_button(tr(Lang::En, "Stop")).is_none());
    }

    /// Typing into the chat box types: "b" held does not flash the original,
    /// a space does not pan, "0" does not fit the zoom, "y" and "\" do not
    /// change the comparison, Tab does not hide the panels — every letter
    /// lands in the box instead.
    ///
    /// MUTATION THIS CATCHES: the `focused().is_none()` gate taken off the
    /// shortcut tier (`upd_shortcuts`) — "0" fits the zoom, "y" flips the
    /// view; taken off the hold-B check (`upd_central`) — the Before caption
    /// is drawn while "b" is held.
    #[test]
    fn typing_in_the_chat_box_fires_no_canvas_shortcut() {
        let size = egui::vec2(1400.0, 900.0);
        let mut app = workshop_app(Lang::En);
        app.view_mode = ViewMode::AfterOnly;
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        settle(&ctx, &mut app, size, &mut frame, 3);
        focus_input(&ctx, &mut app, size, &mut frame);
        (app.zoom, app.zoom_target) = (3.0, 3.0);
        app.pan = egui::vec2(0.3, 0.3);
        let before = (app.view_mode, app.before_latch, app.panels_hidden);
        let held_b = tr(Lang::En, "Before (source) — release B to return to editing");
        let mut saw_before = false;
        for (k, text) in [
            (egui::Key::B, "b"),
            (egui::Key::Space, " "),
            (egui::Key::Num0, "0"),
            (egui::Key::Num1, "1"),
            (egui::Key::Y, "y"),
            (egui::Key::Backslash, "\\"),
            (egui::Key::Minus, "-"),
        ] {
            // Pressed and HELD across the frame (the hold-B and Space checks
            // read `key_down`), with the character it types.
            let out = app_frame(&ctx, &mut app, size, frame, vec![key(k, egui::Modifiers::NONE, true), egui::Event::Text(text.into())]);
            frame += 1;
            saw_before |= drawn_texts(&out.shapes).iter().any(|t| t == held_b);
            app_frame(&ctx, &mut app, size, frame, vec![key(k, egui::Modifiers::NONE, false)]);
            frame += 1;
        }
        app_frame(&ctx, &mut app, size, frame, vec![key(egui::Key::Tab, egui::Modifiers::NONE, true)]);
        frame += 1;
        let _ = frame;
        assert!(!saw_before, "holding b while typing flashed the original");
        assert_eq!(app.workshop.input, "b 01y\\-", "every key typed into the box");
        assert!((app.view_mode, app.before_latch, app.panels_hidden) == before, "a view shortcut fired");
        assert_eq!(app.zoom_target, 3.0, "a zoom key fired");
        assert_eq!(app.pan, egui::vec2(0.3, 0.3), "the canvas panned");
        assert!(app.workshop.emitted.is_empty(), "{:?}", app.workshop.emitted);
    }

    /// The spend badge says how many paid calls this conversation has sent,
    /// with the singular for one.
    ///
    /// MUTATION THIS CATCHES: the badge reading a constant, or the plural
    /// used for one.
    #[test]
    fn the_spend_badge_shows_the_count() {
        for lang in [Lang::En, Lang::Zh] {
            for n in [0u32, 1, 7] {
                let size = egui::vec2(1400.0, 900.0);
                let mut app = workshop_app(lang);
                app.workshop.view.paid_calls = n;
                let ctx = workshop_ctx(&mut app);
                let mut frame = 0;
                let texts = drawn_texts(&settle(&ctx, &mut app, size, &mut frame, 3).shapes);
                let want = if n == 1 {
                    tr(lang, "This conversation: 1 paid call").to_owned()
                } else {
                    trf(lang, "This conversation: {n} paid calls", &[("n", &n.to_string())])
                };
                assert!(texts.contains(&want), "{lang:?} {n}: {want:?} not drawn");
            }
        }
    }

    /// The Refine action stands under the last adjust result while nothing
    /// runs and no plan waits, and emits `Refine`.
    ///
    /// MUTATION THIS CATCHES: Refine drawn while a turn runs (`refine_line`
    /// ignoring the activity) or not emitting its intent.
    #[test]
    fn refine_stands_under_the_last_adjust_result_while_idle() {
        let size = egui::vec2(1400.0, 900.0);
        let mut app = workshop_app(Lang::En);
        app.workshop.view.lines = fake_conversation(Lang::En)[..4].to_vec();
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        settle(&ctx, &mut app, size, &mut frame, 3);
        let refine = drawn_button(tr(Lang::En, "Refine")).expect("Refine under the adjust result");
        let reply = chat_laid("workshop")[0];
        assert!(refine.top() >= reply.bottom() - 0.5, "Refine stands under its line");
        click_at(&ctx, &mut app, size, &mut frame, refine.center());
        assert_eq!(app.workshop.emitted, vec![Intent::Refine]);
        app.workshop.view.activity = Activity::Running(String::new());
        settle(&ctx, &mut app, size, &mut frame, 2);
        assert!(drawn_button(tr(Lang::En, "Refine")).is_none(), "Refine while running");
        // The whole conversation ends in an open plan: no Refine either.
        app.workshop.view.activity = Activity::Idle;
        app.workshop.view.lines = fake_conversation(Lang::En);
        settle(&ctx, &mut app, size, &mut frame, 2);
        assert!(drawn_button(tr(Lang::En, "Refine")).is_none(), "Refine while a plan waits");
    }

    /// The bench: the open photo stands on it as A, active and without a ✕;
    /// another photo is B. B's ✕ emits `RemovePhoto(1)` and takes it off;
    /// a click on a row emits `Activate` and opens that photo through the
    /// app's own open path, and the bench follows the canvas; Add photo
    /// emits `AddPhoto`.
    ///
    /// MUTATION THIS CATCHES: `sync_workshop_bench` not run (the open photo
    /// is not on the bench); the ✕ drawn on the active row; Activate not
    /// reaching `open_path`.
    #[test]
    fn the_bench_holds_the_open_photo_and_adds_removes_and_activates() {
        let size = egui::vec2(1400.0, 900.0);
        let mut app = workshop_app(Lang::En);
        app.workshop.view.bench = vec![BenchPhoto { path: PathBuf::from(WS_OTHER) }];
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        let out = settle(&ctx, &mut app, size, &mut frame, 3);
        let names: Vec<PathBuf> = app.workshop.view.bench.iter().map(|p| p.path.clone()).collect();
        assert_eq!(names, vec![PathBuf::from(WS_OTHER), PathBuf::from(WS_PHOTO)], "the open photo joined the bench");
        assert_eq!(app.workshop.view.active, Some(1));
        let texts = drawn_texts(&out.shapes);
        for want in ["A", "B", "_evening-02.jpg", "_buttons.ARW"] {
            assert!(texts.iter().any(|t| t == want), "{want:?} is not drawn: {texts:?}");
        }
        let crosses = crate::buttons::DRAWN.with_borrow(|d| d.iter().filter(|b| b.label == "✕").map(|b| b.rect).collect::<Vec<_>>());
        let bench = panel_rect(&ctx, crate::side_panel::BENCH_ID).unwrap();
        let crosses: Vec<egui::Rect> = crosses.into_iter().filter(|r| bench.contains_rect(*r)).collect();
        assert_eq!(crosses.len(), 1, "a ✕ on the other photo only: {crosses:?}");
        assert!(drawn_button(tr(Lang::En, "+ Add photo…")).is_some(), "Add photo");
        // Activate A (the other photo): the app opens it.
        let row_a = crosses[0].left_center() - egui::vec2(60.0, 0.0);
        click_at(&ctx, &mut app, size, &mut frame, row_a);
        assert_eq!(app.workshop.emitted, vec![Intent::Activate(0)]);
        assert_eq!(app.src_path.as_deref(), Some(std::path::Path::new(WS_OTHER)), "the bench opened the photo");
        settle(&ctx, &mut app, size, &mut frame, 1);
        assert_eq!(app.workshop.view.active, Some(0), "the bench follows the canvas");
        // Now B (the first photo) wears the ✕; remove it.
        settle(&ctx, &mut app, size, &mut frame, 1);
        let cross = crate::buttons::DRAWN
            .with_borrow(|d| d.iter().filter(|b| b.label == "✕" && bench.contains_rect(b.rect)).map(|b| b.rect).next())
            .expect("a ✕ on B");
        click_at(&ctx, &mut app, size, &mut frame, cross.center());
        assert_eq!(app.workshop.emitted[1..], [Intent::RemovePhoto(1)]);
        assert_eq!(app.workshop.view.bench, vec![BenchPhoto { path: PathBuf::from(WS_OTHER) }]);
        // Add photo: the intent. The file dialog itself is never opened in a
        // test: the app is held busy, and the busy guard keeps it shut.
        app.busy = true;
        settle(&ctx, &mut app, size, &mut frame, 1);
        let add = drawn_button(tr(Lang::En, "+ Add photo…")).expect("Add photo");
        click_at(&ctx, &mut app, size, &mut frame, add.center());
        assert_eq!(app.workshop.emitted.last(), Some(&Intent::AddPhoto));
    }

    /// One scene of the Workshop camera: what it puts in the conversation.
    type SceneFill = Box<dyn Fn(&mut AutoShadeApp)>;

    /// Not a check — the camera for the mode page and the Workshop:
    /// `AUTOSHADE_SHOT_DIR=<dir> cargo test … workshop_screenshots -- --ignored`.
    /// Both languages, the Dark and Light themes; the Workshop with a
    /// realistic conversation ending in a plan, one ending in a result that
    /// can be refined, and one with a turn running.
    #[test]
    #[ignore = "writes PNGs for a person to look at"]
    fn workshop_screenshots() {
        let dir = std::path::PathBuf::from(std::env::var("AUTOSHADE_SHOT_DIR").expect("AUTOSHADE_SHOT_DIR"));
        std::fs::create_dir_all(&dir).unwrap();
        for lang in [Lang::En, Lang::Zh] {
            for theme in [crate::theme::ThemePref::Dark, crate::theme::ThemePref::Light] {
                for (size, kind) in [(egui::vec2(1400.0, 880.0), "wide"), (egui::vec2(980.0, 620.0), "980")] {
                    let mut app = AutoShadeApp { lang, theme, mode: Mode::Workshop, ..Default::default() };
                    let ctx = egui::Context::default();
                    crate::theme::install_fonts(&ctx);
                    crate::theme::install_theme(&ctx, theme);
                    let mut tex = ShotTextures::default();
                    let mut out = None;
                    for i in 0..4 {
                        let mut input = egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                            time: Some(i as f64 / 2.0),
                            ..Default::default()
                        };
                        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.5);
                        let o = ctx.run(input, |ctx| app.run_frame(ctx));
                        tex.apply(&o.textures_delta);
                        out = Some(o);
                    }
                    let out = out.unwrap();
                    let prims = ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
                    rasterise(&prims, &tex, size, out.pixels_per_point, egui::Color32::BLACK)
                        .save(dir.join(format!("ws-mode-page-{lang:?}-{theme:?}-{kind}.png")))
                        .unwrap();
                }
                let scenes: [(&str, SceneFill); 3] = [
                    ("plan", Box::new(|app: &mut AutoShadeApp| {
                        app.workshop.view.lines = fake_conversation(app.lang);
                        app.workshop.view.paid_calls = 3;
                    })),
                    ("refine", Box::new(|app: &mut AutoShadeApp| {
                        app.workshop.view.lines = fake_conversation(app.lang)[..4].to_vec();
                        app.workshop.view.paid_calls = 1;
                    })),
                    ("running", Box::new(|app: &mut AutoShadeApp| {
                        let mut lines = fake_conversation(app.lang);
                        if let Some(Line::Plan(p)) = lines.last_mut() {
                            p.answer = Some(PlanAnswer::Continued);
                        }
                        lines.push(Line::Step {
                            text: if app.lang == Lang::Zh { "正在重画那一条天空".into() } else { "Redrawing the strip of sky".into() },
                            state: StepState::Running,
                        });
                        app.workshop.view.lines = lines;
                        app.workshop.view.activity = Activity::Running(String::new());
                        app.workshop.view.paid_calls = 4;
                        app.workshop.input = if app.lang == Lang::Zh { "然后再暖一点".into() } else { "and then a little warmer".into() };
                    })),
                ];
                for (scene, fill) in &scenes {
                    for (size, kind) in [(egui::vec2(1400.0, 880.0), "wide"), (egui::vec2(980.0, 620.0), "980")] {
                        let mut app = workshop_app(lang);
                        app.workshop.view.bench = vec![BenchPhoto { path: PathBuf::from(WS_OTHER) }];
                        fill(&mut app);
                        full_window_shot(&mut app, theme, size)
                            .save(dir.join(format!("ws-{scene}-{lang:?}-{theme:?}-{kind}.png")))
                            .unwrap();
                    }
                }
            }
        }
    }

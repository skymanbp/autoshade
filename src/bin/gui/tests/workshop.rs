// One part of the GUI's tests (src/bin/gui/tests.rs includes it): the
// Workshop mode — its screen, the chat panel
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
    /// toolbar is the reduced Workshop one; the canvas says what a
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
                // The Workshop's toolbar, and nothing of the full one.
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
                assert!(crate::headings::HOVERS.take().iter().any(|t| t == hint), "{at}: the canvas's Workshop line is missing from its ⓘ");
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
            // The Send started a turn (its planner has no endpoint under
            // test): Send comes back when it is over.
            assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{lang:?}: the turn ended");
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
    /// The photo the bench opens is a real file in the test's own folder, and
    /// the test waits for its open to land before it reads the bench: an open
    /// of a file that is not there fails on its worker thread whenever that
    /// thread gets to it, and the failure drops the canvas to no photo, so
    /// the bench then has no active row and a ✕ on every row (seen once on
    /// macOS, 2026-11-30: the ✕ of row 0 was clicked).
    ///
    /// MUTATION THIS CATCHES: `sync_workshop_bench` not run (the open photo
    /// is not on the bench); the ✕ drawn on the active row; Activate not
    /// reaching `open_path`.
    #[test]
    fn the_bench_holds_the_open_photo_and_adds_removes_and_activates() {
        let size = egui::vec2(1400.0, 900.0);
        let dir = std::env::temp_dir().join(format!("autoshade-gui-workshop-bench-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let other = dir.join("_evening-02.jpg");
        ws_picture().save(&other).unwrap();
        let _scrub = Scrub(vec![dir.clone(), autoshade::store::develop_dir(&other)]);
        let mut app = workshop_app(Lang::En);
        app.workshop.view.bench = vec![BenchPhoto { path: other.clone() }];
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        let state = |app: &AutoShadeApp| {
            format!(
                "bench {:?}, active {:?}, src_path {:?}, open_in_flight {}, status {:?}",
                app.workshop.view.bench, app.workshop.view.active, app.src_path, app.open_in_flight, app.status
            )
        };
        let out = settle(&ctx, &mut app, size, &mut frame, 3);
        let names: Vec<PathBuf> = app.workshop.view.bench.iter().map(|p| p.path.clone()).collect();
        assert_eq!(names, vec![other.clone(), PathBuf::from(WS_PHOTO)], "the open photo joined the bench");
        assert_eq!(app.workshop.view.active, Some(1));
        let texts = drawn_texts(&out.shapes);
        for want in ["A", "B", "_evening-02.jpg", "_buttons.ARW"] {
            assert!(texts.iter().any(|t| t == want), "{want:?} is not drawn: {texts:?}");
        }
        let in_bench = |bench: egui::Rect| crate::buttons::DRAWN.with_borrow(|d| d.iter().filter(|b| b.label == "✕" && bench.contains_rect(b.rect)).map(|b| b.rect).collect::<Vec<_>>());
        let bench = panel_rect(&ctx, crate::side_panel::BENCH_ID).unwrap();
        let crosses = in_bench(bench);
        assert_eq!(crosses.len(), 1, "a ✕ on the other photo only: {crosses:?}; {}", state(&app));
        assert!(drawn_button(tr(Lang::En, "+ Add photo…")).is_some(), "Add photo");
        // Activate A (the other photo): the app opens it, and the open lands.
        let row_a = crosses[0].left_center() - egui::vec2(60.0, 0.0);
        click_at(&ctx, &mut app, size, &mut frame, row_a);
        assert_eq!(app.workshop.emitted, vec![Intent::Activate(0)]);
        assert_eq!(app.src_path.as_ref(), Some(&other), "the bench opened the photo");
        let start = std::time::Instant::now();
        while app.busy || app.open_in_flight {
            assert!(start.elapsed() < std::time::Duration::from_secs(60), "the bench's open never landed: {}", state(&app));
            std::thread::sleep(std::time::Duration::from_millis(20));
            settle(&ctx, &mut app, size, &mut frame, 1);
        }
        assert_eq!(app.src_path.as_ref(), Some(&other), "the photo opened: {}", state(&app));
        assert_eq!(app.workshop.view.active, Some(0), "the bench follows the canvas: {}", state(&app));
        // Now B (the first photo, row 1) wears the only ✕; remove it.
        settle(&ctx, &mut app, size, &mut frame, 1);
        let now = in_bench(bench);
        assert_eq!(now.len(), 1, "one ✕, on B only: {now:?}; {}", state(&app));
        assert!(now[0].center().y > crosses[0].center().y, "the ✕ is on row 1, under row 0's: {now:?} against {crosses:?}; {}", state(&app));
        click_at(&ctx, &mut app, size, &mut frame, now[0].center());
        assert_eq!(app.workshop.emitted[1..], [Intent::RemovePhoto(1)], "{}", state(&app));
        assert_eq!(app.workshop.view.bench, vec![BenchPhoto { path: other.clone() }], "{}", state(&app));
        // Add photo: the intent. The Open window itself never opens under
        // test (`util::photos_dialog`), whatever the app is doing.
        settle(&ctx, &mut app, size, &mut frame, 1);
        let add = drawn_button(tr(Lang::En, "+ Add photo…")).expect("Add photo");
        click_at(&ctx, &mut app, size, &mut frame, add.center());
        assert_eq!(app.workshop.emitted.last(), Some(&Intent::AddPhoto));
    }

    // ── the driver end to end: the real `workshop_run.rs` over a
    // synthetic photo on disk, both model roles on a loopback stub. No real
    // model is ever called: the stub is the only endpoint the config names,
    // and its listener closes when its script is used up. ──

    /// A Responses-API body carrying `v` as the structured output.
    fn ws_responses(v: serde_json::Value) -> String {
        serde_json::json!({ "output": [{ "content": [{ "type": "output_text", "text": v.to_string() }] }] }).to_string()
    }

    /// The planner's reply: `say` and `steps`.
    fn ws_reply(say: &str, steps: serde_json::Value) -> String {
        ws_responses(serde_json::json!({"say": say, "steps": steps, "ask": null, "cannot": null}))
    }

    /// One AI edit's answer: one global exposure change.
    fn ws_edits() -> String {
        ws_responses(serde_json::json!({
            "look": "a brighter evening", "guides": [], "global": [{"control": "exposure_ev", "value": 0.5}],
            "curves": [], "masks": [], "expect": [], "departures": []
        }))
    }

    /// The instruction check's answer: accepted.
    fn ws_check() -> String {
        ws_responses(serde_json::json!({
            "carried_out": 90, "technical_ok": true, "defects": null, "score": 90, "decision": "accept",
            "critique": "the evening is brighter", "hint": null, "hint_points": [], "better_than_first": null
        }))
    }

    /// A scripted loopback endpoint: answers `script` in order, recording each
    /// body first; `hook(i)` runs after request `i` is recorded and before it
    /// is answered (a test holds a request there, or raises a cancel).
    struct WsStub {
        url: String,
        seen: Arc<std::sync::Mutex<Vec<Vec<u8>>>>,
        handle: std::thread::JoinHandle<()>,
    }

    fn ws_stub(script: Vec<String>, hook: impl Fn(usize) + Send + 'static) -> WsStub {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap_or_else(|e| panic!("bind the loopback stub: {e}"));
        let url = format!("http://{}", server.server_addr().to_ip().expect("a loopback address"));
        // A reused port inherits no learned request layout.
        autoshade::advisor::forget_learned_family(&url);
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        let handle = std::thread::spawn(move || {
            for (i, body) in script.into_iter().enumerate() {
                let Ok(mut req) = server.recv() else { return };
                let mut raw = Vec::new();
                let _ = std::io::Read::read_to_end(req.as_reader(), &mut raw);
                record.lock().unwrap().push(raw);
                hook(i);
                let header = tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
                let _ = req.respond(tiny_http::Response::from_string(body).with_header(header));
            }
        });
        WsStub { url, seen, handle }
    }

    impl WsStub {
        fn bodies(&self) -> Vec<String> {
            self.raw_bodies().iter().map(|raw| String::from_utf8_lossy(raw).into_owned()).collect()
        }

        /// The requests as they came, for one that carries a picture.
        fn raw_bodies(&self) -> Vec<Vec<u8>> {
            self.seen.lock().unwrap().clone()
        }

        /// The whole script was used, within a bounded wait.
        fn join(self) {
            let t = std::time::Instant::now();
            while !self.handle.is_finished() && t.elapsed() < std::time::Duration::from_secs(5) {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(self.handle.is_finished(), "the stub's script was not used up: {} request(s)", self.seen.lock().unwrap().len());
        }
    }

    /// Both roles on `url` (the analysis role with a placeholder key the stub
    /// never reads; the image role keyless), every sidecar absent.
    fn ws_cfg(url: &str) -> autoshade::config::Config {
        autoshade::config::Config {
            openai_api_key: None,
            openai_base_url: url.to_string(),
            openai_image_model: "test-image".into(),
            openai_image_quality: "auto".into(),
            openai_image_max_px: 4_000_000,
            image_provider: "api".into(),
            image_gen_endpoint: None,
            analysis_provider: "api".into(),
            analysis_model: "test-vision".into(),
            analysis_effort: None,
            analysis_api_family: "auto".into(),
            claude_bin: "claude".into(),
            analysis_api_key: Some("test-key".into()),
            analysis_base_url: url.to_string(),
            python_bin: "python".into(),
            denoise_model: "scunet_color_real_psnr".into(),
            denoise_script: String::new(),
            denoise_raw_script: String::new(),
            weights_dir: String::new(),
            segment_script: String::new(),
            depth_script: String::new(),
            face_script: String::new(),
            embed_script: String::new(),
            correspond_script: String::new(),
            describe_script: String::new(),
            style_strength: 0.5,
            send_reference_image: false,
        }
    }

    /// A sky over a ground, standing in for a photograph.
    fn ws_picture() -> image::DynamicImage {
        image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(96, 64, |x, y| {
            if y < 32 { image::Rgb([90 + (x / 3) as u8, 110, 150]) } else { image::Rgb([40 + (x / 4) as u8, 38, 30]) }
        }))
    }

    /// The Workshop on a synthetic photo written to disk, opened through the
    /// app's own landing, the driver's workers on `url`. Also returns the
    /// guard that removes the photo and its develop folder.
    fn ws_photo_app(tag: &str, lang: Lang, url: &str) -> (AutoShadeApp, egui::Context, Scrub) {
        let dir = std::env::temp_dir().join(format!("autoshade-gui-workshop-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("_workshop-photo.jpg");
        ws_picture().save(&photo).unwrap();
        let scrub = Scrub(vec![dir.clone(), autoshade::store::develop_dir(&photo)]);
        let mut app = AutoShadeApp { lang, mode: Mode::Workshop, mode_chosen_this_launch: true, src_path: Some(photo), ..Default::default() };
        app.workshop_run.cfg = Some(ws_cfg(url));
        let ctx = workshop_ctx(&mut app);
        app.tx
            .send(Msg::Opened(Box::new(Ok((
                Arc::new(ws_picture()),
                Default::default(),
                Default::default(),
                None,
                None,
                (1280, None, None),
                None,
            )))))
            .unwrap();
        app.poll_workers(&ctx);
        assert!(app.base_preview.is_some() && !app.variants.is_empty(), "the photo opened: {}", app.status);
        let mut frame = 0;
        ws_canvas_settled(&ctx, &mut app, &mut frame);
        (app, ctx, scrub)
    }

    /// The After picture as drawn once the canvas is SETTLED, after whole-app
    /// frames: no develop owed or in flight, at least one of the photo's own
    /// frames landed, and two frames in a row drawing the picture at one rect
    /// from one texture size. Until the photo's first develop lands, the
    /// canvas holds `workshop_ctx`'s 300 x 200 placeholder texture, laid out
    /// at another size than the photo's own frame (the 96 x 64 photo under
    /// the 4x magnification cap of `pane_picture`); a test aiming at the
    /// picture before then aims at a rect that moves when the frame lands.
    /// Shared by every test that opens the photo (`ws_photo_app`) and every
    /// one that aims at the picture after changing its frame (`ws_drag_box`).
    fn ws_canvas_settled(ctx: &egui::Context, app: &mut AutoShadeApp, frame: &mut usize) -> egui::Rect {
        let drawn = |app: &AutoShadeApp| {
            let rect = crate::canvas::PANES.with_borrow(|p| p.iter().rev().find(|p| !p.before).and_then(|p| p.image));
            rect.zip(app.after_tex.as_ref().map(|t| t.size()))
        };
        crate::canvas::PANES.with_borrow_mut(Vec::clear);
        let last = std::cell::Cell::new(None);
        let settled = ws_until(ctx, app, frame, |a| {
            let now = drawn(a);
            crate::canvas::PANES.with_borrow_mut(Vec::clear);
            let quiet = a.develop_count > 0 && !a.dirty && !a.develop_inflight;
            quiet && now.is_some() && last.replace(now) == now
        });
        assert!(settled, "the canvas did not settle: {}", app.status);
        last.get().expect("the picture was drawn").0
    }

    const WS_SIZE: egui::Vec2 = egui::vec2(1400.0, 900.0);

    /// Whole-app frames until `done` holds (or 30 s pass); whether it held.
    fn ws_until(ctx: &egui::Context, app: &mut AutoShadeApp, frame: &mut usize, done: impl Fn(&AutoShadeApp) -> bool) -> bool {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_secs(30) {
            app_frame(ctx, app, WS_SIZE, *frame, Vec::new());
            *frame += 1;
            if done(app) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        false
    }

    /// Send `text` as the composer does, and run frames until the turn is
    /// over (or waits on a plan).
    fn ws_say(ctx: &egui::Context, app: &mut AutoShadeApp, frame: &mut usize, text: &str) {
        app.workshop.intents.push(Intent::Send(text.into()));
        app_frame(ctx, app, WS_SIZE, *frame, Vec::new());
        *frame += 1;
        assert!(ws_until(ctx, app, frame, |a| a.workshop.view.activity == Activity::Idle), "the turn did not settle: {:?}", app.workshop.view.lines);
    }

    fn ws_kinds(app: &AutoShadeApp) -> Vec<String> {
        app.workshop
            .view
            .lines
            .iter()
            .map(|l| match l {
                Line::User(_) => "user".to_string(),
                Line::Workshop { refine: true, .. } => "workshop+refine".to_string(),
                Line::Workshop { .. } => "workshop".to_string(),
                Line::Step { state, .. } => format!("step:{state:?}"),
                Line::Error(_) => "error".to_string(),
                Line::Plan(p) => format!("plan:{:?}", p.answer),
                Line::Picture(_) => "picture".to_string(),
            })
            .collect()
    }

    fn ws_last_text(app: &AutoShadeApp) -> String {
        match app.workshop.view.lines.last() {
            Some(Line::Workshop { text, .. } | Line::Error(text) | Line::User(text) | Line::Step { text, .. }) => text.clone(),
            other => format!("{other:?}"),
        }
    }

    /// A message whose reply holds two DIRECT steps — a `set` and a `frame` —
    /// runs both at once through the app's own recipe writes: the develop
    /// changes, each lands as its own undo step, each step line ends Done,
    /// the program's closing line follows, and the spend badge counts exactly
    /// the one request the stub received. In both languages.
    ///
    /// MUTATIONS THIS CATCHES: the steps not run (the recipe stays); a step
    /// written without `commit_now` (no undo step); the closing line from the
    /// model instead of the outcomes (it would be absent, the reply has one
    /// `say`); the badge reading anything but the conversation's ledger.
    #[test]
    fn a_message_with_direct_steps_changes_the_develop_and_closes_with_the_outcomes() {
        for lang in [Lang::En, Lang::Zh] {
            let steps = serde_json::json!([
                {"step": "set", "values": [{"control": "sharpening", "value": 40}]},
                {"step": "frame", "crop": {"left": 0.1, "top": 0.1, "right": 0.9, "bottom": 0.9}, "aspect": null, "straighten_deg": 2.0, "turn": null}
            ]);
            let stub = ws_stub(vec![ws_reply("Sharper, and a little tighter.", steps)], |_| {});
            let (mut app, ctx, _scrub) = ws_photo_app(&format!("direct-{lang:?}"), lang, &stub.url);
            let mut frame = 0;
            let undo_before = app.undo_stack.len();
            ws_say(&ctx, &mut app, &mut frame, "sharpen it and crop it a little");
            stub.join();
            assert_eq!(app.recipe.sharpening, 40.0, "{lang:?}");
            assert_eq!(app.recipe.straighten_deg, 2.0);
            assert!(app.recipe.crop.is_some_and(|c| (c.left - 0.1).abs() < 1e-6 && (c.right - 0.9).abs() < 1e-6));
            assert!(app.undo_stack.len() >= undo_before + 2, "one undo step per step: {} → {}", undo_before, app.undo_stack.len());
            assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Done", "step:Done", "workshop"], "{lang:?}");
            let closing = ws_last_text(&app);
            let shown = trf(lang, "{control} to {value}", &[("control", tr(lang, "Sharpening")), ("value", "40")]);
            let set = trf(lang, "Changed {what}.", &[("what", &shown)]);
            assert!(closing.contains(&set) && closing.contains(tr(lang, "The framing is changed.")), "{lang:?}: {closing}");
            app_frame(&ctx, &mut app, WS_SIZE, frame, Vec::new());
            assert_eq!(app.workshop.view.paid_calls, 1, "the badge counts the one request");
            // Ctrl+Z walks the steps back one at a time.
            app.undo(&ctx);
            assert_eq!(app.recipe.straighten_deg, 0.0, "the frame step undone first");
            assert_eq!(app.recipe.sharpening, 40.0, "…and the set step still there");
        }
    }

    /// A CONFIRM step holds itself and everything after it on ONE plan card —
    /// its steps in plain words and the paid calls they may make — and
    /// nothing of it runs until Continue; Cancel drops it and says so. The
    /// DIRECT step before it ran at once.
    ///
    /// MUTATIONS THIS CATCHES: `Step::weight` not consulted (the denoise starts
    /// at once — the app goes busy and a step line appears); the steps after
    /// the first CONFIRM one run before the yes; CancelPlan running the held
    /// steps anyway.
    #[test]
    fn a_confirm_step_waits_on_one_plan_card_and_cancel_runs_none_of_it() {
        let steps = serde_json::json!([
            {"step": "set", "values": [{"control": "sharpening", "value": 30}]},
            {"step": "denoise"},
            {"step": "save"}
        ]);
        let stub = ws_stub(vec![ws_reply("Sharper first, then a cleaner card.", steps)], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("confirm", Lang::En, &stub.url);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "sharpen it, clean the noise, and save");
        stub.join();
        assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Done", "plan:None"]);
        let Some(Line::Plan(plan)) = app.workshop.view.lines.last().cloned() else { unreachable!() };
        assert_eq!(plan.steps, [tr(Lang::En, "Remove the noise with AI, into a new version card"), tr(Lang::En, "Save the develop")]);
        assert_eq!(plan.paid_calls, 0, "denoise and save make no paid call");
        assert_eq!(app.recipe.sharpening, 30.0, "the DIRECT step before the card ran");
        let cards = app.variants.len();
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 3);
        assert!(!app.busy && app.variants.len() == cards, "nothing of the plan ran before the answer");
        assert!(app.unsaved_marker_dirty(), "…not even the save");
        app.on_workshop_intent(Intent::CancelPlan);
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 3);
        assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Done", "plan:Some(Cancelled)", "workshop", "workshop"]);
        assert!(app.workshop.view.lines.iter().any(|l| matches!(l, Line::Workshop { text, .. } if text == tr(Lang::En, "All right — none of that was done."))));
        assert!(!app.busy && app.variants.len() == cards && app.unsaved_marker_dirty(), "Cancel ran nothing");
        assert!(!app.workshop_run.in_turn());
    }

    /// Continue runs the held steps; a step that fails sends the turn back to
    /// the planner (whose next request reads the failure), and a reply that
    /// keeps failing stops at the cap with an error line in plain words.
    ///
    /// MUTATIONS THIS CATCHES: Continue not reaching the held steps (no step
    /// line); a failure that ends the turn without asking again (one request,
    /// not two); the cap not applied (the stub's closed listener fails a
    /// fourth request, and no error line is drawn).
    #[test]
    fn continue_runs_the_plan_and_a_failing_step_replans_up_to_the_cap() {
        // Fails on any machine: the denoise worker reads `ws_cfg` (blank script,
        // via `worker_config`), not the installed denoiser. The planner re-plans.
        let stub = ws_stub(
            vec![
                ws_reply("A cleaner card.", serde_json::json!([{"step": "denoise"}])),
                ws_reply("The noise removal is not available here.", serde_json::json!([])),
            ],
            |_| {},
        );
        let (mut app, ctx, _scrub) = ws_photo_app("replan", Lang::En, &stub.url);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "clean the noise");
        assert_eq!(ws_kinds(&app), ["user", "workshop", "plan:None"]);
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        let bodies = stub.bodies();
        stub.join();
        assert_eq!(bodies.len(), 2, "the failure was planned again");
        assert!(bodies[1].contains("failed") && bodies[1].contains("denoise"), "the re-plan reads the failed step");
        assert_eq!(ws_kinds(&app), ["user", "workshop", "plan:Some(Continued)", "step:Failed", "workshop", "workshop"]);
        // A step that fails every time: the cap.
        let bad = || ws_reply("Switching.", serde_json::json!([{"step": "use_card", "name": "Nowhere"}]));
        let stub = ws_stub((0..autoshade::workshop::TURN_MAX_PLANNER_CALLS).map(|_| bad()).collect(), |_| {});
        app.workshop_run.cfg = Some(ws_cfg(&stub.url));
        ws_say(&ctx, &mut app, &mut frame, "go to the other card");
        assert_eq!(stub.bodies().len(), autoshade::workshop::TURN_MAX_PLANNER_CALLS);
        stub.join();
        let failed = app.workshop.view.lines.iter().filter(|l| matches!(l, Line::Step { state: StepState::Failed, .. })).count();
        assert_eq!(failed, 1 + autoshade::workshop::TURN_MAX_PLANNER_CALLS, "each try's step failed");
        assert!(matches!(app.workshop.view.lines.last(), Some(Line::Workshop { .. })), "the closing line");
        let cap = tr(Lang::En, "I stopped here: this message used all the calls it may make.");
        assert!(app.workshop.view.lines.iter().any(|l| *l == Line::Error(cap.into())), "{:?}", app.workshop.view.lines);
    }

    /// `adjust` with refine false is ONE edit request and no check, and its
    /// closing line offers Refine; Refine runs the same words again through
    /// the judged loop, from the develop the first adjust started from, and
    /// the progress line names its cost.
    ///
    /// The photo is a JPEG: the judged loop renders its pictures with the
    /// render that reads a RAW or a baked file alike (`render::render_any`),
    /// so the check is SENT and its score closes the turn. A check that
    /// really fails (a malformed answer) is said, not passed off as checked.
    ///
    /// MUTATIONS THIS CATCHES: the refine flag not reaching `spawn_analyze`'s
    /// judge switch (the unjudged pass's note on Refine, or the judged loop's
    /// on the plain adjust); Refine offered on a turn whose adjust was judged;
    /// the production render RAW-only again (no check request, the closing
    /// line unchecked); a failed check passed off as a checked result.
    #[test]
    fn an_adjust_is_one_unjudged_pass_and_refine_runs_the_judged_loop() {
        let steps = serde_json::json!([{"step": "adjust", "direction": "brighter", "from": "current", "refine": false}]);
        let stub = ws_stub(vec![ws_reply("Brighter.", steps), ws_edits()], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("adjust", Lang::En, &stub.url);
        let mut frame = 0;
        let start = app.recipe.clone();
        ws_say(&ctx, &mut app, &mut frame, "make it brighter");
        let bodies = stub.bodies();
        stub.join();
        assert_eq!(bodies.len(), 2, "the planner and ONE edit request");
        assert!(bodies[1].contains("control_edits") && !bodies.iter().any(|b| b.contains("instruction_judgement")), "no check");
        assert!(app.recipe.exposure_ev > start.exposure_ev, "the edit landed on the canvas");
        let keys = |a: &AutoShadeApp| a.rationale_notes.iter().map(|n| n.key).collect::<Vec<_>>();
        assert!(keys(&app).contains(&autoshade::rationale::keys::EDIT_NOT_CHECKED), "the unjudged pass says it was not checked");
        assert_eq!(ws_kinds(&app), ["user", "workshop", "step:Done", "workshop+refine"]);
        assert_eq!(ws_last_text(&app), tr(Lang::En, "Done: the develop follows your words."));
        app_frame(&ctx, &mut app, WS_SIZE, frame, Vec::new());
        assert_eq!(app.workshop.view.paid_calls, 2);
        // Refine: the judged loop — the edit, then the check of it.
        let stub = ws_stub(vec![ws_edits(), ws_check()], |_| {});
        app.workshop_run.cfg = Some(ws_cfg(&stub.url));
        app.workshop.intents.push(Intent::Refine);
        app_frame(&ctx, &mut app, WS_SIZE, frame, Vec::new());
        frame += 1;
        assert!(
            matches!(&app.workshop.view.activity, Activity::Running(t) if t.contains(&autoshade::pipeline::EDIT_MAX_CALLS.to_string())),
            "the progress line names the cost: {:?}",
            app.workshop.view.activity
        );
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
        let bodies = stub.bodies();
        stub.join();
        assert_eq!(bodies.len(), 2, "the edit and its check");
        assert!(bodies[0].contains("control_edits") && bodies[1].contains("instruction_judgement"));
        assert!(!keys(&app).contains(&autoshade::rationale::keys::JUDGE_UNAVAILABLE), "the check was made: {:?}", keys(&app));
        assert!(!keys(&app).contains(&autoshade::rationale::keys::EDIT_NOT_CHECKED), "…by the judged loop, not the unjudged pass");
        assert_eq!(ws_last_text(&app), trf(Lang::En, "Done, and checked against your words ({score}/100).", &[("score", "90")]));
        assert!(!app.workshop.view.lines.iter().any(|l| matches!(l, Line::Workshop { refine: true, .. })), "no Refine after a judged adjust");
        app_frame(&ctx, &mut app, WS_SIZE, frame, Vec::new());
        assert_eq!(app.workshop.view.paid_calls, 4, "the badge counts the conversation's four requests");
        // A check that fails (its answer is malformed): said as unchecked.
        let steps = serde_json::json!([{"step": "adjust", "direction": "warmer", "from": "current", "refine": true}]);
        let stub = ws_stub(vec![ws_reply("Warmer.", steps), ws_edits(), ws_responses(serde_json::json!({}))], |_| {});
        app.workshop_run.cfg = Some(ws_cfg(&stub.url));
        ws_say(&ctx, &mut app, &mut frame, "warmer, and check it");
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        stub.join();
        let closing = ws_last_text(&app);
        let unchecked = tr(Lang::En, "Done, but the check against your words could not be made: {why}.");
        assert!(closing.starts_with(unchecked.split("{why}").next().unwrap()), "said, not passed off as checked: {closing}");
    }

    /// Stop while the planner's request is on the wire: the panel is Idle at
    /// once with a plain "stopped" line, and the reply that arrives after it
    /// starts nothing — no adjust request ever reaches the stub, the develop
    /// stays, and the badge counts the one request.
    ///
    /// MUTATION THIS CATCHES: the late reply not discarded by its turn (the
    /// adjust runs and its edit request reaches the stub's second slot); Stop
    /// leaving the activity Running.
    #[test]
    fn stop_between_calls_starts_no_further_request_and_returns_to_idle() {
        let got = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (g, r) = (Arc::clone(&got), Arc::clone(&release));
        let steps = serde_json::json!([{"step": "adjust", "direction": "brighter", "from": "current", "refine": false}]);
        let stub = ws_stub(vec![ws_reply("Brighter.", steps), ws_edits()], move |i| {
            if i == 0 {
                g.store(true, std::sync::atomic::Ordering::SeqCst);
                let t = std::time::Instant::now();
                while !r.load(std::sync::atomic::Ordering::SeqCst) && t.elapsed() < std::time::Duration::from_secs(20) {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
        });
        let (mut app, ctx, _scrub) = ws_photo_app("stop", Lang::Zh, &stub.url);
        let mut frame = 0;
        let start = app.recipe.clone();
        app.workshop.intents.push(Intent::Send("亮一点".into()));
        assert!(ws_until(&ctx, &mut app, &mut frame, |_| got.load(std::sync::atomic::Ordering::SeqCst)), "the planner's request reached the stub");
        assert!(matches!(app.workshop.view.activity, Activity::Running(_)));
        app.on_workshop_intent(Intent::Stop);
        assert_eq!(app.workshop.view.activity, Activity::Idle, "Idle at once");
        assert_eq!(ws_last_text(&app), tr(Lang::Zh, "Stopped."));
        release.store(true, std::sync::atomic::Ordering::SeqCst);
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_millis(1500) {
            app_frame(&ctx, &mut app, WS_SIZE, frame, Vec::new());
            frame += 1;
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(stub.bodies().len(), 1, "no request after the Stop");
        assert_eq!(app.recipe, start, "the late reply ran nothing");
        assert_eq!(ws_kinds(&app), ["user", "workshop"]);
        assert_eq!(app.workshop.view.paid_calls, 1);
        assert!(!app.busy && !app.workshop_run.in_turn());
    }

    /// Stop while the planner runs on the subscription route KILLS its
    /// `claude` child: the worker answers `Cancelled` long before the slow
    /// stand-in would have finished, its one spawn is counted, and its late
    /// answer adds nothing to the conversation.
    ///
    /// MUTATION THIS CATCHES: the planner's worker run outside the turn's
    /// cancel scope (the child is waited out: the answer takes the stand-in's
    /// full minute and is not `Cancelled`).
    #[test]
    fn stop_kills_the_planners_slow_claude_child() {
        let (mut app, ctx, scrub) = ws_photo_app("slow-claude", Lang::En, "http://127.0.0.1:1");
        let dir = scrub.0[0].clone();
        #[cfg(windows)]
        let bin = {
            let p = dir.join("claude.bat");
            std::fs::write(&p, "@echo off\r\nping -n 60 127.0.0.1 > nul\r\n").unwrap();
            p
        };
        #[cfg(not(windows))]
        let bin = {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join("claude.sh");
            std::fs::write(&p, "#!/bin/sh\nsleep 60\n").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        app.workshop_run.cfg = Some(autoshade::config::Config {
            analysis_provider: "oauth".into(),
            analysis_model: "test-model".into(),
            analysis_api_key: None,
            claude_bin: bin.to_string_lossy().into_owned(),
            ..ws_cfg("http://127.0.0.1:1")
        });
        app.on_workshop_intent(Intent::Send("brighter".into()));
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let stopped = std::time::Instant::now();
        app.on_workshop_intent(Intent::Stop);
        // Other workers' messages (the open's develop) are passed over.
        let (turn, planned) = loop {
            let left = std::time::Duration::from_secs(40).saturating_sub(stopped.elapsed());
            match app.rx.as_ref().unwrap().recv_timeout(left).expect("the planner's worker answered") {
                Msg::Workshop(turn, planned) => break (turn, planned),
                _ => continue,
            }
        };
        let took = stopped.elapsed();
        assert!(matches!(planned.reply, Err(autoshade::advisor::AdvisorError::Cancelled)), "{:?}", planned.reply);
        assert!(took < std::time::Duration::from_secs(20), "the child was killed, not waited out: {took:?}");
        assert_eq!(app.workshop_run.spent().total(), 1, "the one spawn is counted");
        let lines = app.workshop.view.lines.clone();
        app.on_workshop_planned(turn, *planned);
        assert_eq!(app.workshop.view.lines, lines, "the late answer adds nothing");
        let _ = ctx;
    }

    /// The planner is told which label stands on the canvas: with another
    /// photo first on the bench, the open one is B, and the request says so
    /// and lists both.
    ///
    /// MUTATION THIS CATCHES: the driver passing a fixed "A" (or the CLI's
    /// prompt sentence) — the request would name A while B is on the canvas.
    #[test]
    fn the_planner_is_told_the_canvas_label_when_b_is_on_it() {
        let stub = ws_stub(vec![ws_reply("Nothing to do.", serde_json::json!([]))], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("label", Lang::En, &stub.url);
        app.workshop.view.bench = vec![BenchPhoto { path: PathBuf::from(WS_OTHER) }];
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "what can you do with this one?");
        assert_eq!(app.workshop.view.active, Some(1));
        let body = stub.bodies().pop().expect("the planner's request");
        stub.join();
        assert!(body.contains("The photograph on the canvas is B."), "{body}");
        assert!(body.contains("Bench: A (") && body.contains("; B (image, 96 x 64)"), "{body}");
    }

    /// The AI analysis in the Landscape mode stops for real: with ✕'s flag
    /// raised after its first request, the judged loop sends no second one.
    /// Until 2026-11-28 ✕ only abandoned it — the check was still sent, and
    /// billed.
    ///
    /// MUTATION THIS CATCHES: `spawn_analyze`'s body run outside the flag's
    /// `Cancel` scope — the instruction check reaches the stub (two requests).
    #[test]
    fn cancelling_an_ai_analysis_in_landscape_starts_no_further_request() {
        let flag: Arc<std::sync::Mutex<Option<Arc<std::sync::atomic::AtomicBool>>>> = Arc::default();
        let slot = Arc::clone(&flag);
        let stub = ws_stub(vec![ws_edits(), ws_check()], move |i| {
            if i == 0 {
                let t = std::time::Instant::now();
                while t.elapsed() < std::time::Duration::from_secs(10) {
                    if let Some(f) = slot.lock().unwrap().as_ref() {
                        f.store(true, std::sync::atomic::Ordering::SeqCst);
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
        });
        let (mut app, ctx, _scrub) = ws_photo_app("landscape-cancel", Lang::En, &stub.url);
        app.mode = Mode::Landscape;
        app.start_analyze(Some("brighter".into()));
        assert!(app.busy && app.analyze_inflight);
        *flag.lock().unwrap() = app.gen_cancel.clone();
        let mut frame = 0;
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.analyze_inflight), "the analysis landed");
        assert_eq!(stub.bodies().len(), 1, "no request after the cancel");
        assert!(!app.busy);
    }

    /// New conversation clears the lines, what the planner remembers and the
    /// spend count — and leaves the develop and the cards as they are.
    ///
    /// MUTATIONS THIS CATCHES: the transcript kept (the next planner request
    /// would still carry the old lines); the ledger kept (the badge would
    /// still show 1); the develop reset with the conversation; the step's
    /// note said in the transcript again after its step's own line.
    #[test]
    fn a_new_conversation_clears_the_talk_and_keeps_the_photo() {
        let steps = serde_json::json!([{"step": "set", "values": [{"control": "sharpening", "value": 25}]}]);
        let stub = ws_stub(vec![ws_reply("Sharper.", steps)], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("new", Lang::En, &stub.url);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "sharpen it");
        stub.join();
        let talk = app.workshop_run.transcript_text();
        assert!(talk.contains("sharpen it"));
        assert_eq!(talk.matches("Changed ").count(), 1, "the step's note once: {talk}");
        let (recipe, cards) = (app.recipe.clone(), app.variants.len());
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 1);
        let new = drawn_button(tr(Lang::En, "New conversation")).expect("New conversation is drawn");
        click_at(&ctx, &mut app, WS_SIZE, &mut frame, new.center());
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 1);
        assert!(app.workshop.view.lines.is_empty());
        assert_eq!(app.workshop_run.transcript_text(), "");
        assert_eq!((app.workshop.view.paid_calls, app.workshop_run.spent().total()), (0, 0));
        assert_eq!((app.recipe.clone(), app.variants.len()), (recipe, cards), "the photo is untouched");
        assert_eq!(app.recipe.sharpening, 25.0);
    }

    /// While an input method composes, Enter belongs to it: an Enter during
    /// the composition, or beside the Commit that ends it, sends nothing; the
    /// next Enter sends the committed text.
    ///
    /// Headless, egui's own events are fed as `egui-winit` makes them
    /// (Enabled, Preedit, Commit, Disabled). What a given platform's IME
    /// sends around its Enter — whether a key event arrives at all, and in
    /// which frame — cannot be observed without a real window and IME.
    ///
    /// MUTATION THIS CATCHES: the composing guard dropped — the Enter during
    /// the composition sends the half-typed "ni".
    #[test]
    fn enter_during_an_ime_composition_does_not_send() {
        let mut app = workshop_app(Lang::Zh);
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 3);
        focus_input(&ctx, &mut app, WS_SIZE, &mut frame);
        let mut type_ = |app: &mut AutoShadeApp, events: Vec<egui::Event>| {
            app_frame(&ctx, app, WS_SIZE, frame, events);
            frame += 1;
        };
        let ime = |e: egui::ImeEvent| egui::Event::Ime(e);
        type_(&mut app, vec![ime(egui::ImeEvent::Enabled), ime(egui::ImeEvent::Preedit("ni".into()))]);
        type_(&mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)]);
        assert!(app.workshop.emitted.is_empty(), "Enter sent while composing: {:?}", app.workshop.emitted);
        type_(&mut app, vec![ime(egui::ImeEvent::Commit("你".into())), ime(egui::ImeEvent::Disabled), key(egui::Key::Enter, egui::Modifiers::NONE, true)]);
        assert!(app.workshop.emitted.is_empty(), "the Enter beside the Commit sent: {:?}", app.workshop.emitted);
        assert_eq!(app.workshop.input, "你", "the composition committed into the box");
        type_(&mut app, vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)]);
        assert_eq!(app.workshop.emitted, vec![Intent::Send("你".into())], "the next Enter sends");
    }

    /// The conversation's text can be selected and copied: a drag across a
    /// reply selects it, and Copy hands its text to the clipboard.
    ///
    /// MUTATION THIS CATCHES: the bubble's text painted as a bare galley (no
    /// label to select) — nothing is copied.
    #[test]
    fn a_reply_can_be_selected_and_copied() {
        let mut app = workshop_app(Lang::En);
        let text = "Done: the develop follows your words.";
        app.workshop.view.lines = vec![Line::User("brighter".into()), Line::Workshop { text: text.into(), refine: false }];
        let ctx = workshop_ctx(&mut app);
        let mut frame = 0;
        settle(&ctx, &mut app, WS_SIZE, &mut frame, 3);
        let r = chat_laid("workshop")[0];
        let (from, to) = (r.left_top() + egui::vec2(12.0, 10.0), r.right_bottom() - egui::vec2(2.0, 4.0));
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        for events in [
            vec![egui::Event::PointerMoved(from)],
            vec![button(from, true)],
            vec![egui::Event::PointerMoved(from + (to - from) * 0.5)],
            vec![egui::Event::PointerMoved(to)],
            vec![button(to, false)],
        ] {
            app_frame(&ctx, &mut app, WS_SIZE, frame, events);
            frame += 1;
        }
        let out = app_frame(&ctx, &mut app, WS_SIZE, frame, vec![egui::Event::Copy]);
        assert_eq!(out.platform_output.copied_text, text, "the reply was copied");
    }

    // ── control names, fill by name, Ask every time,
    // the box's frame, a worker's panic ──

    /// Every control a `set` step may change has a name the app's own slider
    /// carries, in both languages, and the chat shows that name and the
    /// value as the slider shows it — never the catalogue identifier.
    ///
    /// A value outside the slider's range is refused in the same words.
    ///
    /// MUTATION THIS CATCHES: a control added to `settable_controls` with no
    /// row in `control_label` (its `expect` fails), or `step_words` / the
    /// refusal line printing `v.control` again (the identifier check fails).
    #[test]
    fn every_settable_control_has_a_label_in_both_languages() {
        use crate::panels::workshop_steps::{control_label, step_words};
        for (name, _) in autoshade::workshop::settable_controls() {
            let (en, _) = control_label(Lang::En, name).unwrap_or_else(|| panic!("\"{name}\" has no slider name"));
            let (zh, _) = control_label(Lang::Zh, name).expect("both languages");
            assert!(!en.contains('_') && !zh.contains('_'), "{name}: {en:?} / {zh:?}");
            assert_ne!(en, zh, "{name}: no Chinese for {en:?}");
        }
        let step = autoshade::workshop::Step::Set { values: vec![autoshade::workshop::SetValue { control: "sharpening".into(), value: 35.0 }] };
        for lang in [Lang::En, Lang::Zh] {
            let words = step_words(lang, &step);
            let want = trf(lang, "{control} to {value}", &[("control", tr(lang, "Sharpening")), ("value", "35")]);
            assert!(!words.contains("sharpening") && words.contains(&want), "{lang:?}: {words}");
        }
        let (mut app, _ctx, _scrub) = ws_photo_app("set-range", Lang::Zh, "http://127.0.0.1:1");
        let wild = autoshade::workshop::Step::Set { values: vec![autoshade::workshop::SetValue { control: "sharpening".into(), value: 999.0 }] };
        let crate::panels::workshop_steps::Started::Now(o) = app.ws_start(&wild, None) else { panic!("a refusal is immediate") };
        let line = crate::panels::workshop_steps::note_text(Lang::Zh, &o.note);
        assert!(!o.ok && o.note.args.iter().any(|(k, v)| *k == "why" && v.contains("sharpening")), "the planner still reads the control");
        assert!(line.contains(tr(Lang::Zh, "Sharpening")) && !line.contains("sharpening"), "{line}");
    }

    /// What a test's segmenter stand-in cuts: the top half of the picture.
    fn ws_sky_cut(what: &str, staged: &std::path::Path, cut: &std::path::Path) -> anyhow::Result<()> {
        assert_eq!(what, "sky");
        let img = image::open(staged)?;
        let (w, h) = (img.width(), img.height());
        image::GrayImage::from_fn(w, h, |_, y| image::Luma([if y < h / 2 { 255 } else { 0 }])).save(cut)?;
        Ok(())
    }

    /// A stand-in that finds no sky at all.
    fn ws_no_sky(_: &str, staged: &std::path::Path, cut: &std::path::Path) -> anyhow::Result<()> {
        let img = image::open(staged)?;
        image::GrayImage::new(img.width(), img.height()).save(cut)?;
        Ok(())
    }

    /// An image-endpoint answer: a picture at the size the fill asks a
    /// landscape photo for (1536×1024).
    fn ws_picture_reply() -> String {
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(1536, 1024, image::Rgb([80, 130, 200]))).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        serde_json::json!({"data": [{"b64_json": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, png)}]}).to_string()
    }

    /// A fill of "the sky" in the window: the fill worker cuts the sky with
    /// the segmenter, sends the image model that mask, and lands the result
    /// as a layer of the card; when the segmenter finds no sky, the step
    /// fails with its reason and no image request is made.
    ///
    /// MUTATIONS THIS CATCHES: the window refusing a fill by name again (no
    /// image request, a failed step); the empty cut passed on as a mask (an
    /// image request is made for nothing).
    #[test]
    fn a_fill_of_the_sky_cuts_it_with_the_segmenter_and_fills_it() {
        let steps = serde_json::json!([{"step": "fill", "target": "sky", "prompt": "a clear blue sky"}]);
        let stub = ws_stub(vec![ws_reply("A clearer sky.", steps), ws_picture_reply()], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("fill-sky", Lang::En, &stub.url);
        if let Some(cfg) = app.workshop_run.cfg.as_mut() {
            cfg.openai_api_key = Some("test-key".into());
        }
        app.workshop_run.segment = Some(ws_sky_cut);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "make the sky clear and blue");
        assert_eq!(ws_kinds(&app), ["user", "workshop", "plan:None"]);
        let layers = app.recipe.pixel_layers.len();
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()), "{:?}", app.workshop.view.lines);
        let bodies = stub.bodies();
        stub.join();
        assert_eq!(bodies.len(), 2, "the planner and the image request");
        assert_eq!(ws_kinds(&app), ["user", "workshop", "plan:Some(Continued)", "step:Done", "workshop"], "{:?}", app.workshop.view.lines);
        assert_eq!(app.recipe.pixel_layers.len(), layers + 1, "the fill landed as a layer of the card");
        // No sky found: the segmenter's reason, and the planner is asked again.
        let stub = ws_stub(
            vec![
                ws_reply("A clearer sky.", serde_json::json!([{"step": "fill", "target": "sky", "prompt": null}])),
                ws_reply("There is no sky to change in this photo.", serde_json::json!([])),
            ],
            |_| {},
        );
        app.workshop_run.cfg = Some(autoshade::config::Config { openai_api_key: Some("test-key".into()), ..ws_cfg(&stub.url) });
        app.workshop_run.segment = Some(ws_no_sky);
        ws_say(&ctx, &mut app, &mut frame, "remove the sky");
        app.on_workshop_intent(Intent::ConfirmPlan);
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
        let bodies = stub.bodies();
        stub.join();
        assert_eq!(bodies.len(), 2, "the planner twice, no image request");
        assert!(bodies[1].contains("found no sky"), "the re-plan reads the segmenter's reason");
    }

    /// The export with the destination set to 「Ask every time」 asks: the
    /// save dialog's path receives the file. A closed dialog ends the turn
    /// with a plain line and spends no planner call on it.
    ///
    /// MUTATIONS THIS CATCHES: the step refused under Ask (no file); a closed
    /// dialog sent back to the planner (a second request on a one-answer
    /// stub fails, and the turn shows an error line).
    #[test]
    fn an_export_set_to_ask_opens_the_save_dialog_and_a_closed_one_ends_the_turn() {
        fn chosen() -> Option<PathBuf> {
            Some(std::env::temp_dir().join(format!("autoshade-gui-workshop-asked-to-{}", std::process::id())).join("asked.jpg"))
        }
        fn closed() -> Option<PathBuf> {
            None
        }
        let out = chosen().unwrap();
        let _ = std::fs::create_dir_all(out.parent().unwrap());
        let _guard = Scrub(vec![out.parent().unwrap().to_path_buf()]);
        let steps = serde_json::json!([{"step": "export", "format": "jpeg", "long_edge": 48, "quality": null}]);
        let stub = ws_stub(vec![ws_reply("A small copy.", steps.clone())], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("ask", Lang::En, &stub.url);
        app.exp_dest = ExportDest::Ask;
        crate::export::SAVE_DIALOG.with(|d| d.set(Some(chosen)));
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "export a small copy");
        assert!(ws_until(&ctx, &mut app, &mut frame, |a| !a.workshop_run.in_turn()));
        stub.join();
        let img = image::open(&out).unwrap_or_else(|e| panic!("the file is where the dialog said ({e}): {:?} / {}", app.workshop.view.lines, app.status));
        assert_eq!(img.width().max(img.height()), 48);
        // The dialog closed: one line, no re-plan.
        let stub = ws_stub(vec![ws_reply("A small copy.", steps)], |_| {});
        app.workshop_run.cfg = Some(ws_cfg(&stub.url));
        crate::export::SAVE_DIALOG.with(|d| d.set(Some(closed)));
        ws_say(&ctx, &mut app, &mut frame, "export a small copy");
        let bodies = stub.bodies();
        stub.join();
        crate::export::SAVE_DIALOG.with(|d| d.set(None));
        assert_eq!(bodies.len(), 1, "no planner call for a closed dialog");
        assert!(!app.workshop_run.in_turn());
        assert_eq!(ws_last_text(&app), tr(Lang::En, "You closed the save dialog, so nothing was exported."));
        assert!(!app.workshop.view.lines.iter().any(|l| matches!(l, Line::Error(_))));
    }

    /// Drag a box on the canvas of the open photo from `a` to `b` (fractions
    /// of the picture as drawn); the box the app keeps.
    fn ws_drag_box(ctx: &egui::Context, app: &mut AutoShadeApp, frame: &mut usize, a: (f32, f32), b: (f32, f32)) -> [f32; 4] {
        app.region = None;
        let img = ws_canvas_settled(ctx, app, frame);
        let at = |f: (f32, f32)| egui::pos2(img.left() + f.0 * img.width(), img.top() + f.1 * img.height());
        let (s, e) = (at(a), at(b));
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        for events in [
            vec![egui::Event::PointerMoved(s)],
            vec![button(s, true)],
            vec![egui::Event::PointerMoved(s + (e - s) * 0.5)],
            vec![egui::Event::PointerMoved(e)],
            vec![button(e, false)],
        ] {
            app_frame(ctx, app, WS_SIZE, *frame, events);
            *frame += 1;
        }
        assert_eq!(ws_canvas_settled(ctx, app, frame), img, "the picture stayed where the drag was aimed");
        app.region.expect("the drag left a box")
    }

    /// Is the painted area of `owner` exactly the box `r` of the plate?
    fn ws_painted_matches(app: &mut AutoShadeApp, r: [f32; 4]) {
        let m = app.mask_paint.as_ref().expect("a paint canvas");
        let (w, h) = m.dimensions();
        let base = app.base_preview.as_ref().unwrap();
        assert_eq!((w, h), (base.width(), base.height()), "the paint canvas is the plate");
        for (fx, fy, inside) in [
            ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0, true),
            (r[0] - 0.08, (r[1] + r[3]) / 2.0, false),
            (r[2] + 0.08, (r[1] + r[3]) / 2.0, false),
            ((r[0] + r[2]) / 2.0, r[1] - 0.08, false),
        ] {
            if !(0.0..1.0).contains(&fx) || !(0.0..1.0).contains(&fy) {
                continue;
            }
            let a = m.get_pixel((fx * w as f32) as u32, (fy * h as f32) as u32).0[3];
            assert_eq!(a > 10, inside, "painted at ({fx:.2}, {fy:.2}) is {a}, box {r:?}");
        }
    }

    /// The box against a CROPPED photo and against a TURNED one: the canvas
    /// shows the crop (or the turned plate), the drag is kept in the plate's
    /// frame, and the fill/heal area painted from it covers exactly the
    /// pixels the user boxed. MUTATION THIS CATCHES: the box kept in the
    /// cropped picture's fractions (the crop case lands on the left half of
    /// the plate, not inside the crop), or a paint canvas left at the
    /// un-turned size after a turn.
    #[test]
    fn the_box_covers_the_boxed_pixels_on_a_cropped_and_a_turned_photo() {
        let (mut app, ctx, _scrub) = ws_photo_app("box-frames", Lang::En, "http://127.0.0.1:1");
        let mut frame = 0;
        app.view_mode = ViewMode::AfterOnly;
        app.recipe.crop = Some(autoshade::recipe::Crop { left: 0.5, top: 0.0, right: 1.0, bottom: 1.0 });
        let r = ws_drag_box(&ctx, &mut app, &mut frame, (0.25, 0.25), (0.75, 0.75));
        assert!((r[0] - 0.625).abs() < 0.03 && (r[2] - 0.875).abs() < 0.03, "the box is in the plate's frame: {r:?}");
        assert!((r[1] - 0.25).abs() < 0.03 && (r[3] - 0.75).abs() < 0.03, "{r:?}");
        assert!(app.ws_paint_box(BrushOwner::Fill));
        ws_painted_matches(&mut app, r);
        // A quarter turn: the plate turns, the canvas and the box with it.
        app.recipe.crop = None;
        app.region = None;
        app.rotate_photo(1, &ctx);
        assert_eq!(app.recipe.quarter_turns, 1, "{}", app.status);
        let r = ws_drag_box(&ctx, &mut app, &mut frame, (0.1, 0.5), (0.6, 0.9));
        assert!((r[0] - 0.1).abs() < 0.03 && (r[3] - 0.9).abs() < 0.03, "{r:?}");
        assert!(app.ws_paint_box(BrushOwner::Heal));
        ws_painted_matches(&mut app, r);
    }

    /// A `frame` step that turns and crops to an aspect in one go measures
    /// the aspect on the TURNED plate: a 3:2 landscape turned a quarter is
    /// 2:3, and its 1:1 crop is a band across the middle, full width.
    /// MUTATION THIS CATCHES: the aspect measured on the plate before the
    /// turn (the crop would be a full-height band, left 1/6).
    #[test]
    fn a_frame_step_measures_its_aspect_after_its_turn() {
        let (mut app, _ctx, _scrub) = ws_photo_app("frame-turn", Lang::En, "http://127.0.0.1:1");
        let step = autoshade::workshop::Step::Frame { crop: None, aspect: Some("1:1".into()), straighten_deg: None, turn: Some(1) };
        assert!(matches!(app.ws_start(&step, None), crate::panels::workshop_steps::Started::Now(o) if o.ok));
        let c = app.recipe.crop.expect("a crop");
        assert!((c.left, c.right) == (0.0, 1.0), "{c:?}");
        assert!((c.top - 1.0 / 6.0).abs() < 1e-3 && (c.bottom - 5.0 / 6.0).abs() < 1e-3, "{c:?}");
    }

    /// The box the planner is told is in the frame its crop is written in
    /// (turned and straightened, before the crop): on a straightened photo
    /// it is the drawn box's corners mapped into that frame, and the request
    /// says exactly that box. MUTATION THIS CATCHES: the plate-frame box sent
    /// as it is (it would not contain the mapped corners).
    #[test]
    fn the_planner_is_told_the_box_in_the_crops_frame() {
        let stub = ws_stub(vec![ws_reply("Noted.", serde_json::json!([]))], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("told-box", Lang::En, &stub.url);
        app.recipe.straighten_deg = 10.0;
        let drawn = [0.2, 0.2, 0.5, 0.6];
        app.region = Some(drawn);
        let told = app.ws_told_box().expect("a box");
        let (dims, deg, dist) = app.geom_ctx();
        for (x, y) in [(drawn[0], drawn[1]), (drawn[2], drawn[1]), (drawn[0], drawn[3]), (drawn[2], drawn[3])] {
            let (vx, vy) = orig_norm_to_view(x, y, dims, deg, &dist);
            assert!(vx >= told.left - 1e-4 && vx <= told.right + 1e-4 && vy >= told.top - 1e-4 && vy <= told.bottom + 1e-4, "{told:?}");
        }
        assert!((told.left - drawn[0]).abs() > 1e-3 || (told.top - drawn[1]).abs() > 1e-3, "straightened: the frames differ");
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "what about this part?");
        let body = stub.bodies().pop().unwrap();
        stub.join();
        let want = format!("left {:.3}, top {:.3}, right {:.3}, bottom {:.3}", told.left, told.top, told.right, told.bottom);
        assert!(body.contains(&want), "{want} in {body}");
    }

    /// A step's worker that PANICS still ends the step: the panic's error
    /// closure sends the step's own message, the step line fails, and the turn
    /// goes on to the planner and ends — the composer is not left locked.
    /// MUTATION THIS CATCHES: a landing hook that only reads `Ok` landings
    /// (the turn would stay running forever).
    #[test]
    fn a_panicking_step_worker_ends_the_step_and_frees_the_composer() {
        fn boom(_: &std::path::Path, _: &autoshade::pipeline::GradeRequest) -> anyhow::Result<(EditRecipe, autoshade::advisor::Verdict, Vec<autoshade::rationale::Note>)> {
            panic!("a worker panic, on purpose")
        }
        let steps = serde_json::json!([{"step": "adjust", "direction": "brighter", "from": "current", "refine": false}]);
        let stub = ws_stub(vec![ws_reply("Brighter.", steps), ws_reply("That did not work this time.", serde_json::json!([]))], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("panic", Lang::En, &stub.url);
        app.normal.runner = Some(boom);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "make it brighter");
        stub.join();
        assert!(!app.workshop_run.in_turn() && !app.busy && app.workshop.view.activity == Activity::Idle);
        assert!(app.workshop.view.lines.iter().any(|l| matches!(l, Line::Step { state: StepState::Failed, .. })));
    }

    /// The bubble a planner reply shows, as the one rule states it: `cannot`
    /// over `say`, the question once after a blank line, blank fields absent.
    ///
    /// MUTATIONS THIS CATCHES: `say` kept beside `cannot` (the first case
    /// carries the restated `say`); `ask` appended when the text already holds
    /// it (the third case doubles it); a blank `cannot` winning over `say`
    /// (the fourth case is empty); an empty bubble for an empty reply (the
    /// last case is `Some`).
    #[test]
    fn one_bubble_per_reply_composes_cannot_say_and_ask() {
        use crate::panels::workshop_run::reply_bubble;
        let reply = |say: &str, ask: Option<&str>, cannot: Option<&str>| autoshade::workshop::Reply {
            say: say.into(),
            steps: Vec::new(),
            ask: ask.map(Into::into),
            cannot: cannot.map(Into::into),
        };
        let all = reply("I can't move the sky, but I can paint one.", Some("What does that sky look like?"), Some("Only this photo is open here."));
        assert_eq!(reply_bubble(&all).as_deref(), Some("Only this photo is open here.\n\nWhat does that sky look like?"));
        assert_eq!(reply_bubble(&reply("A warmer look?", Some("Warmer, or cooler?"), None)).as_deref(), Some("A warmer look?\n\nWarmer, or cooler?"));
        assert_eq!(reply_bubble(&reply("Warmer, or cooler?", Some("Warmer, or cooler?"), None)).as_deref(), Some("Warmer, or cooler?"));
        assert_eq!(reply_bubble(&reply("Sharper.", Some("  "), Some(" \n "))).as_deref(), Some("Sharper."));
        assert_eq!(reply_bubble(&reply("Sharper.", None, None)).as_deref(), Some("Sharper."));
        assert_eq!(reply_bubble(&reply(" ", None, Some(""))), None);
    }

    /// A reply that fills `say`, `ask` and `cannot` (what a real model did)
    /// is ONE workshop bubble in the window, while the next
    /// planner request still reads all three; a reply with nothing to say and
    /// no steps draws no bubble and ends the turn.
    ///
    /// MUTATION THIS CATCHES: a line pushed per field again (three workshop
    /// lines); the transcript fed the bubble instead of the reply (the second
    /// request lacks the dropped `say`); an empty bubble drawn for an empty
    /// reply.
    #[test]
    fn one_bubble_per_reply_in_the_window_and_all_three_in_the_transcript() {
        let all = ws_responses(serde_json::json!({
            "say": "I can't move the sky over, but I can paint a new one.",
            "steps": [],
            "ask": "What does that sky look like?",
            "cannot": "I can't take the sky from another photograph."
        }));
        let empty = ws_responses(serde_json::json!({"say": " ", "steps": [], "ask": null, "cannot": ""}));
        let stub = ws_stub(vec![all, empty], |_| {});
        let (mut app, ctx, _scrub) = ws_photo_app("one-bubble", Lang::En, &stub.url);
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, "put the sky from B into this one");
        assert_eq!(ws_kinds(&app), ["user", "workshop"]);
        assert_eq!(ws_last_text(&app), "I can't take the sky from another photograph.\n\nWhat does that sky look like?");
        ws_say(&ctx, &mut app, &mut frame, "hello?");
        let bodies = stub.bodies();
        stub.join();
        assert!(bodies[1].contains("I can't move the sky over"), "the planner still reads its own say");
        assert_eq!(ws_kinds(&app), ["user", "workshop", "user"], "no bubble for an empty reply");
        assert!(!app.workshop_run.in_turn() && app.workshop.view.activity == Activity::Idle);
    }

    /// A Workshop scene made by the REAL driver against a stub: a first
    /// message whose adjust lands (its closing line offers Refine); for
    /// "plan" and "running" a second message — ending on a plan card, or held
    /// while the planner's request is on the wire (`release` lets it go).
    /// The app, the photo's guard, the stubs, and the release flag.
    fn ws_scene(scene: &str, lang: Lang) -> (AutoShadeApp, Scrub, Vec<WsStub>, Arc<std::sync::atomic::AtomicBool>) {
        let zh = lang == Lang::Zh;
        let t = |en: &'static str, zh_text: &'static str| if zh { zh_text } else { en };
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let adjust = serde_json::json!([{"step": "adjust", "direction": t("warmer, and the sky a little darker", "暖一点，天空暗一些"), "from": "current", "refine": false}]);
        let first = ws_stub(vec![ws_reply(t("I'll warm it up and bring the sky down a touch.", "我把整体调暖一点，天空压暗一些。"), adjust), ws_edits()], |_| {});
        let (mut app, ctx, scrub) = ws_photo_app(&format!("shot-{scene}-{lang:?}"), lang, &first.url);
        app.workshop.view.bench = vec![BenchPhoto { path: PathBuf::from(WS_OTHER) }];
        // The camera loads the After picture only: single view, or Before
        // stands empty beside it.
        app.view_mode = ViewMode::AfterOnly;
        let mut frame = 0;
        ws_say(&ctx, &mut app, &mut frame, t("Make it a little warmer and the sky a bit darker.", "暖一点，天空再暗一些。"));
        let mut stubs = vec![first];
        let second = serde_json::json!([
            {"step": "set", "values": [{"control": "sharpening", "value": 35}]},
            {"step": "denoise"}
        ]);
        let say2 = t("I'll sharpen it now; the noise clean-up makes a new card, so I'll ask first.", "先锐化；降噪会生成一张新卡片，所以先问你。");
        match scene {
            "plan" => {
                let s = ws_stub(vec![ws_reply(say2, second)], |_| {});
                app.workshop_run.cfg = Some(ws_cfg(&s.url));
                ws_say(&ctx, &mut app, &mut frame, t("Sharpen it and clean up the noise.", "锐化一下，再降个噪。"));
                stubs.push(s);
            }
            "running" => {
                let (got, r) = (Arc::new(std::sync::atomic::AtomicBool::new(false)), Arc::clone(&release));
                let g = Arc::clone(&got);
                let s = ws_stub(vec![ws_reply(say2, second)], move |_| {
                    g.store(true, std::sync::atomic::Ordering::SeqCst);
                    let t = std::time::Instant::now();
                    while !r.load(std::sync::atomic::Ordering::SeqCst) && t.elapsed() < std::time::Duration::from_secs(60) {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                });
                app.workshop_run.cfg = Some(ws_cfg(&s.url));
                app.workshop.intents.push(Intent::Send(t("Sharpen it and clean up the noise.", "锐化一下，再降个噪。").into()));
                assert!(ws_until(&ctx, &mut app, &mut frame, |_| got.load(std::sync::atomic::Ordering::SeqCst)));
                app.workshop.input = t("and then a little warmer", "然后再暖一点").into();
                stubs.push(s);
            }
            _ => {}
        }
        (app, scrub, stubs, release)
    }

    /// Not a check — the camera for the mode page and the Workshop:
    /// `AUTOSHADE_SHOT_DIR=<dir> cargo test … workshop_screenshots -- --ignored`.
    /// Both languages, the Dark and Light themes; the Workshop in the states
    /// the real driver leaves it in against a stub (`ws_scene`): a result
    /// that can be refined, a plan waiting, and a turn running.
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
                for scene in ["refine", "plan", "running"] {
                    for (size, kind) in [(egui::vec2(1400.0, 880.0), "wide"), (egui::vec2(980.0, 620.0), "980")] {
                        let (mut app, _scrub, stubs, release) = ws_scene(scene, lang);
                        full_window_shot(&mut app, theme, size)
                            .save(dir.join(format!("ws-{scene}-{lang:?}-{theme:?}-{kind}.png")))
                            .unwrap();
                        release.store(true, std::sync::atomic::Ordering::SeqCst);
                        app.on_workshop_intent(Intent::Stop);
                        drop(stubs);
                    }
                }
            }
        }
    }

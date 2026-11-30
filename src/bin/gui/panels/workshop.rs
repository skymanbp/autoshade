//! The Workshop's two columns: the BENCH on
//! the left — the photos in play, called A, B, C… — and the CHAT on the
//! right, around the canvas and the version strip every mode shares.
//!
//! Both are VIEWS over plain data. [`WorkshopView`] is everything the panels
//! show: the conversation's lines (what the user said, what the workshop
//! said, one line per step as it runs, errors), a plan card waiting for a
//! yes, whether something is running, the paid calls this conversation has
//! spent, and the bench. Nothing here knows the library: the driver that
//! talks to the planner and runs the steps (`workshop_run.rs`) fills the view
//! and reads the [`Intent`]s the panels emit — Send, Continue / Cancel on a
//! plan, Refine, Stop, New conversation, and the bench's add / remove /
//! activate.
//!
//! [`AutoShadeApp::on_workshop_intent`] does what needs no model itself — the
//! user's own line is added when it is sent, a plan card is marked answered
//! when one of its buttons is pressed (so a second press cannot answer it
//! twice), the bench opens, adds and drops photos through the app's own
//! open-photo path — and hands the rest to the driver.

use crate::*;

/// How a step's progress line stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StepState {
    Running,
    Done,
    Failed,
}

/// The user's answer to a plan card, once given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlanAnswer {
    Continued,
    Cancelled,
}

/// A plan the workshop wants a yes for before it acts (paid, slow, or a new
/// master — the CONFIRM steps): its steps in plain words and how many
/// paid calls it needs. Its two buttons stand while `answer` is `None`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlanCard {
    pub(crate) steps: Vec<String>,
    pub(crate) paid_calls: u32,
    pub(crate) answer: Option<PlanAnswer>,
}

/// One line of the conversation. Every text is already in the app's
/// language: the driver translates, the panel only lays it out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Line {
    /// What the user typed.
    User(String),
    /// What the workshop said. `refine`: the line closes an adjust result,
    /// and the Refine action stands under it while nothing is running.
    Workshop { text: String, refine: bool },
    /// One step, as it runs and as it ended.
    Step { text: String, state: StepState },
    /// Something went wrong, in plain words.
    Error(String),
    /// A plan waiting for the user's answer.
    Plan(PlanCard),
    /// A picture the program shows (a measure's map), opened large over the
    /// canvas by a click (`workshop_picture.rs`).
    Picture(crate::panels::workshop_picture::ChatPicture),
}

/// Whether the workshop is busy with a turn. `Running` carries what it is
/// doing, in plain words; empty = a generic "working" line.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Activity {
    #[default]
    Idle,
    Running(String),
}

/// One photo on the bench.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BenchPhoto {
    pub(crate) path: PathBuf,
}

impl BenchPhoto {
    /// The name the bench shows: the file's own name.
    pub(crate) fn name(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }
}

/// Everything the Workshop's panels show — the data the driver fills.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WorkshopView {
    pub(crate) lines: Vec<Line>,
    pub(crate) activity: Activity,
    /// Paid model requests this conversation has sent (the spend ledger's
    /// count; calls, not money).
    pub(crate) paid_calls: u32,
    pub(crate) bench: Vec<BenchPhoto>,
    /// The bench photo on the canvas.
    pub(crate) active: Option<usize>,
    /// The picture line shown large over the canvas, by its index.
    pub(crate) shown: Option<usize>,
    /// The letter position each photo was given in this conversation
    /// (`workshop_pair::slots`): a photo keeps it while the others come and
    /// go.
    pub(crate) letters: Vec<(PathBuf, usize)>,
    /// The custom modules' fold (`workshop_modules.rs`).
    pub(crate) modules: crate::panels::workshop_modules::ModulesView,
}

impl WorkshopView {
    /// The plan card still waiting for an answer: the last one, if it has none.
    pub(crate) fn open_plan_mut(&mut self) -> Option<&mut PlanCard> {
        match self.lines.iter_mut().rev().find_map(|l| if let Line::Plan(p) = l { Some(p) } else { None }) {
            Some(p) if p.answer.is_none() => Some(p),
            _ => None,
        }
    }

    /// The line the Refine action stands under: the last workshop line that
    /// offers it, while nothing runs and no plan waits.
    fn refine_line(&self) -> Option<usize> {
        if self.activity != Activity::Idle || self.lines.iter().any(|l| matches!(l, Line::Plan(p) if p.answer.is_none())) {
            return None;
        }
        self.lines.iter().rposition(|l| matches!(l, Line::Workshop { refine: true, .. }))
    }
}

/// What the panels ask for. The app's own handling is
/// [`AutoShadeApp::on_workshop_intent`]; the rest is the driver's.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Intent {
    /// The user sent this text (trimmed, never empty).
    Send(String),
    /// [Continue] on the waiting plan card.
    ConfirmPlan,
    /// [Cancel] on the waiting plan card.
    CancelPlan,
    /// Refine the last adjust result (the judged loop).
    Refine,
    /// Stop what is running.
    Stop,
    /// Add a photo to the bench.
    AddPhoto,
    /// Take bench photo `i` off the bench.
    RemovePhoto(usize),
    /// Put bench photo `i` on the canvas.
    Activate(usize),
    /// Open the picture of line `i` large over the canvas, or close it.
    ShowPicture(usize),
    /// Start the conversation over: its lines, what the planner remembers,
    /// and the spend count. The photo and its cards stay as they are.
    NewConversation,
    /// The custom modules' fold asks (`workshop_modules.rs`).
    Module(crate::panels::workshop_modules::ModuleIntent),
}

/// The Workshop's state on the app: the view, the input box's text, and the
/// intents emitted this frame (drained by [`AutoShadeApp::workshop_intents`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct WorkshopState {
    pub(crate) view: WorkshopView,
    pub(crate) input: String,
    pub(crate) intents: Vec<Intent>,
    /// An input-method composition is in progress in the input box (between
    /// egui's `ImeEvent::Enabled` and `Disabled`): Enter belongs to it.
    pub(crate) composing: bool,
    /// Every intent drained so far, in order — what the tests read after a
    /// whole app frame.
    #[cfg(test)]
    pub(crate) emitted: Vec<Intent>,
}

/// The id of the chat's input box, so the app can tell when it has focus.
pub(crate) fn input_id() -> egui::Id {
    egui::Id::new("workshop-input")
}

#[cfg(test)]
thread_local! {
    /// What the chat laid at this thread's latest frame: each line's kind and
    /// rect (in list order), the list's visible rect ("list") and the input
    /// box ("input"). Read by the layout tests.
    pub(crate) static CHAT_LAID: std::cell::RefCell<Vec<(&'static str, egui::Rect)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn laid(kind: &'static str, rect: egui::Rect) {
    CHAT_LAID.with_borrow_mut(|l| l.push((kind, rect)));
}

/// How far across the list a bubble may reach.
const BUBBLE_FRAC: f32 = 0.86;
/// The air inside a bubble.
const BUBBLE_PAD: egui::Vec2 = egui::vec2(10.0, 7.0);

/// The chat column: its title, the conversation (scrolling, held at the
/// newest line), and under it the input box, the spend badge and Send /
/// Stop.
pub(crate) fn chat_panel(ui: &mut egui::Ui, lang: Lang, c: &ThemeColors, st: &mut WorkshopState) {
    #[cfg(test)]
    CHAT_LAID.with_borrow_mut(Vec::clear);
    // The title shares its row with New conversation, as the library's
    // title does with its verb (`panels/gallery.rs`). Not while a turn
    // runs; a waiting plan is dropped with the rest.
    let row = ui.horizontal(|ui| {
        let title = egui::RichText::new(tr(lang, "Conversation")).heading().strong();
        let left = ui.add(egui::Label::new(title).truncate()).rect.left();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let can = st.view.activity == Activity::Idle && !st.view.lines.is_empty();
            if action(ui, can, tr(lang, "New conversation"))
                .on_hover_text(tr(lang, "Start the conversation over — the photo, its edits and its cards stay as they are"))
                .clicked()
            {
                st.intents.push(Intent::NewConversation);
            }
        });
        left
    });
    title_rule(ui, row.inner, row.response.rect.bottom());
    egui::TopBottomPanel::bottom("workshop-composer")
        .frame(egui::Frame::none().inner_margin(egui::Margin { top: SPACE_MD, ..Default::default() }))
        .show_separator_line(false)
        .resizable(false)
        .show_inside(ui, |ui| composer(ui, lang, st));
    egui::CentralPanel::default().frame(egui::Frame::none()).show_inside(ui, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("workshop-lines")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                #[cfg(test)]
                laid("list", ui.clip_rect());
                // The bar floats over the content (egui 0.29): a gutter its
                // width keeps the bubbles' right edge clear of it.
                egui::Frame::none()
                    .inner_margin(egui::Margin { right: controls_gutter(ui.style()), ..Default::default() })
                    .show(ui, |ui| lines(ui, lang, c, st));
            });
    });
}

/// The conversation, oldest first.
fn lines(ui: &mut egui::Ui, lang: Lang, c: &ThemeColors, st: &mut WorkshopState) {
    ui.spacing_mut().item_spacing.y = SPACE_LG - 2.0;
    let view = &st.view;
    if view.lines.is_empty() && view.activity == Activity::Idle {
        ui.add_space(SPACE_LG);
        ui.label(
            egui::RichText::new(tr(
                lang,
                "Say what you would like done to the photo — for example, “make the sky a little darker”.",
            ))
            .weak(),
        );
    }
    let refine_at = view.refine_line();
    let open_plan = view.lines.iter().rposition(|l| matches!(l, Line::Plan(p) if p.answer.is_none()));
    let body = egui::TextStyle::Body.resolve(ui.style());
    let small = egui::TextStyle::Small.resolve(ui.style());
    let text = ui.visuals().text_color();
    let weak = ui.visuals().weak_text_color();
    for (i, line) in view.lines.iter().enumerate() {
        match line {
            Line::User(t) => {
                let _r = bubble(ui, t, body.clone(), text, c.sel_bg, egui::Stroke::NONE, true);
                #[cfg(test)]
                laid("user", _r);
            }
            Line::Workshop { text: t, .. } => {
                let _r = bubble(ui, t, body.clone(), text, c.card_fill, egui::Stroke::new(1.0, c.card_stroke), false);
                #[cfg(test)]
                laid("workshop", _r);
                if refine_at == Some(i)
                    && action(ui, true, tr(lang, "Refine"))
                        .on_hover_text(tr(
                            lang,
                            "Let the AI look at the result and improve it over a few more rounds — this uses more paid calls",
                        ))
                        .clicked()
                {
                    st.intents.push(Intent::Refine);
                }
            }
            Line::Step { text: t, state } => {
                let (mark, colour) = match state {
                    StepState::Running => ("◌", weak),
                    StepState::Done => ("✓", weak),
                    StepState::Failed => ("✕", ui.visuals().warn_fg_color),
                };
                let _r = step_line(ui, mark, t, small.clone(), colour);
                #[cfg(test)]
                laid("step", _r);
            }
            Line::Error(t) => {
                let _r = bubble(ui, t, body.clone(), c.toast_err_fg, c.toast_err_bg, egui::Stroke::NONE, false);
                #[cfg(test)]
                laid("error", _r);
            }
            Line::Plan(p) => {
                let _r = plan_card(ui, lang, c, p, open_plan == Some(i) && view.activity == Activity::Idle, &mut st.intents);
                #[cfg(test)]
                laid("plan", _r);
            }
            Line::Picture(p) => {
                let (_r, clicked) = crate::panels::workshop_picture::picture_line(ui, lang, c, p, view.shown == Some(i));
                #[cfg(test)]
                laid("picture", _r);
                if clicked {
                    st.intents.push(Intent::ShowPicture(i));
                }
            }
        }
    }
    if let Activity::Running(what) = &view.activity {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(ui.text_style_height(&egui::TextStyle::Body)));
            let what = if what.is_empty() { tr(lang, "Working…") } else { what.as_str() };
            ui.label(egui::RichText::new(what).weak());
        });
    }
}

/// A rounded bubble of wrapped text, at the list's left or (`right`) right
/// edge, at most [`BUBBLE_FRAC`] of its width; the bubble's rect. The text is
/// a selectable label: it can be selected and copied like any text.
fn bubble(
    ui: &mut egui::Ui,
    text: &str,
    font: egui::FontId,
    fg: egui::Color32,
    fill: egui::Color32,
    stroke: egui::Stroke,
    right: bool,
) -> egui::Rect {
    let full = ui.available_width();
    let wrap = (full * BUBBLE_FRAC - 2.0 * BUBBLE_PAD.x).max(24.0);
    let galley = ui.painter().layout(text.to_owned(), font, fg, wrap);
    let size = galley.size() + 2.0 * BUBBLE_PAD;
    let (row, _) = ui.allocate_exact_size(egui::vec2(full, size.y), egui::Sense::hover());
    let left = if right { row.right() - size.x } else { row.left() };
    let rect = egui::Rect::from_min_size(egui::pos2(left, row.top()), size);
    ui.painter().rect(rect, RADIUS_LG, fill, stroke);
    // In a child over the allocated row, so the parent's cursor stays where
    // the row left it.
    let text = egui::Rect::from_min_size(rect.min + BUBBLE_PAD, galley.size());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text));
    child.add(egui::Label::new(egui::WidgetText::Galley(galley)).selectable(true));
    rect
}

/// A step's progress line: its mark, then its text, wrapped under itself.
fn step_line(ui: &mut egui::Ui, mark: &str, text: &str, font: egui::FontId, colour: egui::Color32) -> egui::Rect {
    let full = ui.available_width();
    let p = ui.painter();
    let mark = p.layout_no_wrap(mark.to_owned(), font.clone(), colour);
    let indent = BUBBLE_PAD.x + mark.size().x + SPACE_MD;
    let galley = p.layout(text.to_owned(), font, colour, (full - indent).max(24.0));
    let h = galley.size().y.max(mark.size().y);
    let (row, _) = ui.allocate_exact_size(egui::vec2(full, h), egui::Sense::hover());
    ui.painter().galley(egui::pos2(row.left() + BUBBLE_PAD.x, row.top()), mark, colour);
    let w = galley.size().x;
    ui.painter().galley(egui::pos2(row.left() + indent, row.top()), galley, colour);
    egui::Rect::from_min_size(row.min, egui::vec2(indent + w, h))
}

/// A plan card: what will be done, step by step, how many paid calls it
/// needs, and — while it waits (`open`) — Continue and Cancel; once answered,
/// the answer. The card's rect.
fn plan_card(
    ui: &mut egui::Ui,
    lang: Lang,
    c: &ThemeColors,
    plan: &PlanCard,
    open: bool,
    intents: &mut Vec<Intent>,
) -> egui::Rect {
    egui::Frame::none()
        .fill(c.card_fill)
        .stroke(egui::Stroke::new(1.0, c.card_stroke))
        .rounding(RADIUS_LG)
        .inner_margin(egui::Margin::symmetric(BUBBLE_PAD.x + 2.0, BUBBLE_PAD.y + 3.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = SPACE_MD;
            ui.label(egui::RichText::new(tr(lang, "Here is the plan:")).strong());
            for (k, step) in plan.steps.iter().enumerate() {
                ui.label(format!("{}. {step}", k + 1));
            }
            let paid = match plan.paid_calls {
                0 => tr(lang, "No paid calls").to_owned(),
                n => trf(lang, "Paid calls: {n}", &[("n", &n.to_string())]),
            };
            ui.label(egui::RichText::new(paid).color(c.accent_text));
            match plan.answer {
                None if open => {
                    ui.horizontal(|ui| {
                        if primary(ui, true, tr(lang, "Continue")).clicked() {
                            intents.push(Intent::ConfirmPlan);
                        }
                        if action(ui, true, tr(lang, "Cancel")).clicked() {
                            intents.push(Intent::CancelPlan);
                        }
                    });
                }
                None => {}
                Some(PlanAnswer::Continued) => {
                    ui.label(egui::RichText::new(tr(lang, "You said go ahead.")).weak().small());
                }
                Some(PlanAnswer::Cancelled) => {
                    ui.label(egui::RichText::new(tr(lang, "You cancelled this.")).weak().small());
                }
            }
        })
        .response
        .rect
}

/// The bottom of the chat: the input box, then the spend badge and Send (or
/// Stop while something runs). Enter sends; Shift+Enter breaks the line;
/// text that is only spaces is not sent.
fn composer(ui: &mut egui::Ui, lang: Lang, st: &mut WorkshopState) {
    let id = input_id();
    let running = st.view.activity != Activity::Idle;
    let focused = ui.memory(|m| m.has_focus(id));
    // An input method's composition owns Enter: it picks the candidate (or
    // commits the letters typed), and must not send the half-written line.
    // egui marks a composition with `ImeEvent::Enabled` … `Disabled` (and
    // keeps its own flag private), so the box's state is followed here: an
    // Enter while one is open, or in a frame that carries any IME event (the
    // Enter that confirms a candidate arrives beside its Commit), does not
    // send.
    let composing = focused && (st.composing || ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Ime(_)))));
    if focused {
        ui.input(|i| {
            for e in &i.events {
                match e {
                    egui::Event::Ime(egui::ImeEvent::Enabled | egui::ImeEvent::Preedit(_)) => st.composing = true,
                    egui::Event::Ime(egui::ImeEvent::Commit(_) | egui::ImeEvent::Disabled) => st.composing = false,
                    _ => {}
                }
            }
        });
    } else {
        st.composing = false;
    }
    // Plain Enter is taken off the input before the box sees it: the box
    // breaks the line on Shift+Enter only (its `return_key` below), and an
    // Enter that cannot send (running, empty, composing) is still not a new
    // line. Matched EXACTLY, with no modifier at all: egui's `consume_key`
    // ignores an extra Shift, so it would take Shift+Enter for a send too.
    let enter = focused
        && ui.input_mut(|i| {
            let n = i.events.len();
            i.events.retain(|e| {
                !matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, modifiers, .. } if modifiers.is_none())
            });
            i.events.len() < n
        })
        && !composing;
    let edit = egui::TextEdit::multiline(&mut st.input)
        .id(id)
        .return_key(egui::KeyboardShortcut::new(egui::Modifiers::SHIFT, egui::Key::Enter))
        .desired_rows(3)
        .desired_width(f32::INFINITY)
        .hint_text(tr(lang, "Type here — Enter sends, Shift+Enter starts a new line"));
    let _box = ui.add(edit);
    #[cfg(test)]
    laid("input", _box.rect);
    let mut send = enter;
    ui.horizontal(|ui| {
        let badge = if st.view.paid_calls == 1 {
            tr(lang, "This conversation: 1 paid call").to_owned()
        } else {
            trf(lang, "This conversation: {n} paid calls", &[("n", &st.view.paid_calls.to_string())])
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if running {
                if action(ui, true, tr(lang, "Stop"))
                    .on_hover_text(tr(lang, "Stop what is running now — no more paid calls start after this"))
                    .clicked()
                {
                    st.intents.push(Intent::Stop);
                }
            } else {
                let can = !st.input.trim().is_empty();
                if primary(ui, can, tr(lang, "Send")).clicked() {
                    send = true;
                    // Back to the box, so the next line can be typed at once.
                    ui.memory_mut(|m| m.request_focus(id));
                }
            }
            cut_text(ui, |ui| ui.label(egui::RichText::new(badge).weak().small()));
        });
    });
    if send && !running {
        let text = st.input.trim();
        if !text.is_empty() {
            st.intents.push(Intent::Send(text.to_owned()));
            st.input.clear();
        }
    }
}

/// The bench column: its title, one row per photo (its letter, its name, ✕
/// on every photo but the one on the canvas), and Add photo.
pub(crate) fn bench_panel(ui: &mut egui::Ui, lang: Lang, c: &ThemeColors, st: &mut WorkshopState) {
    panel_heading(ui, tr(lang, "Bench"), false, |_| {})
        .on_hover_text(tr(lang, "The photos this conversation can use — call them A, B, C… when you talk"));
    if st.view.bench.is_empty() {
        ui.add_space(SPACE_MD);
        ui.label(egui::RichText::new(tr(lang, "No photo yet — add one, or open one from the toolbar.")).weak());
    }
    let h = row_h(ui) + SPACE_SM;
    for (i, photo) in st.view.bench.iter().enumerate() {
        let active = st.view.active == Some(i);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
        let fill = if active {
            c.sel_bg
        } else if resp.hovered() {
            c.widget_hover
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, RADIUS_MD, fill);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !active {
            st.intents.push(Intent::Activate(i));
        }
        // The row's own content, laid inside its rect (after the row's sense,
        // so the ✕ is on top of it and takes its own click).
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(SPACE_MD, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let d = row_h(&row) - 6.0;
        let (chip, _) = row.allocate_exact_size(egui::vec2(d, d), egui::Sense::hover());
        row.painter().rect_filled(chip, RADIUS_SM, c.accent_fill);
        row.painter().text(
            chip.center(),
            egui::Align2::CENTER_CENTER,
            crate::panels::workshop_pair::letter(&st.view, i),
            egui::FontId::proportional(12.0),
            PRIMARY_FG,
        );
        row.add_space(SPACE_SM);
        // The name from the left, cut where the ✕ (on every row but the
        // active one) begins.
        let cross = if active { 0.0 } else { row_h(&row) + row.spacing().item_spacing.x };
        let name_w = (row.available_width() - cross).max(0.0);
        row.allocate_ui_with_layout(
            egui::vec2(name_w, row_h(&row)),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_width(name_w);
                cut_text(ui, |ui| ui.add(egui::Label::new(photo.name()).selectable(false)));
            },
        );
        if !active && glyph(&mut row, true, "✕").on_hover_text(tr(lang, "Take this photo off the bench")).clicked() {
            st.intents.push(Intent::RemovePhoto(i));
        }
    }
    ui.add_space(SPACE_MD);
    if action_row(ui, true, tr(lang, "+ Add photo…")).clicked() {
        st.intents.push(Intent::AddPhoto);
    }
    let now = crate::panels::workshop_builtin::BenchNow::of(&st.view);
    crate::panels::workshop_modules::modules_fold(ui, lang, &mut st.view.modules, &now, &mut st.intents);
}

impl AutoShadeApp {
    /// The bench follows the photo on the canvas: a photo opened by any door
    /// (the toolbar, a drop, the bench itself) stands on it, and the active
    /// row is the one on the canvas.
    pub(crate) fn sync_workshop_bench(&mut self) {
        let view = &mut self.workshop.view;
        view.active = None;
        let Some(open) = &self.src_path else { return };
        let at = match view.bench.iter().position(|p| &p.path == open) {
            Some(at) => at,
            None => {
                view.bench.push(BenchPhoto { path: open.clone() });
                view.bench.len() - 1
            }
        };
        view.active = Some(at);
    }

    /// The bench column, in the app.
    pub(crate) fn workshop_bench(&mut self, ui: &mut egui::Ui) {
        self.sync_workshop_bench();
        bench_panel(ui, self.lang, self.theme.colors(), &mut self.workshop);
    }

    /// The chat column, in the app. While a turn runs, the spend badge reads
    /// the conversation's ledger every frame — the model requests its turns
    /// actually sent, as they are sent; a turn's end sets it once more
    /// (`workshop_run.rs`).
    pub(crate) fn workshop_chat(&mut self, ui: &mut egui::Ui) {
        if self.workshop_run.in_turn() {
            self.ws_sync_badge();
        }
        self.ws_pair_frame(ui.ctx());
        chat_panel(ui, self.lang, self.theme.colors(), &mut self.workshop);
    }

    /// Hand this frame's intents to their handler, in the order they came.
    pub(crate) fn workshop_intents(&mut self) {
        for intent in std::mem::take(&mut self.workshop.intents) {
            #[cfg(test)]
            self.workshop.emitted.push(intent.clone());
            self.on_workshop_intent(intent);
        }
        // After the side panels: the canvas's area is what is left.
        self.ws_picture_layer();
    }

    /// An intent: what needs no model is done here, the rest goes to the
    /// driver (`workshop_run.rs`) — the Send to the planner, the plan's
    /// answer to its held steps, Refine, Stop and New conversation to the
    /// turn.
    pub(crate) fn on_workshop_intent(&mut self, intent: Intent) {
        let view = &mut self.workshop.view;
        match intent {
            Intent::Send(text) => {
                view.lines.push(Line::User(text.clone()));
                self.ws_send(text);
            }
            Intent::ConfirmPlan | Intent::CancelPlan => {
                let yes = intent == Intent::ConfirmPlan;
                if let Some(plan) = view.open_plan_mut() {
                    plan.answer = Some(if yes { PlanAnswer::Continued } else { PlanAnswer::Cancelled });
                    self.ws_answer_plan(yes);
                }
            }
            Intent::Refine => self.ws_refine(),
            Intent::Stop => self.workshop_stop(),
            Intent::NewConversation => self.ws_new_conversation(),
            Intent::Module(m) => self.ws_module_intent(m),
            Intent::AddPhoto => {
                if !self.busy
                    && let Some(path) = open_photo_dialog(self.mode)
                {
                    self.selected = None;
                    self.open_path(path);
                }
            }
            Intent::RemovePhoto(i) => {
                // The photo on the canvas stays (its row has no ✕).
                if i < view.bench.len() && view.active != Some(i) {
                    view.bench.remove(i);
                }
            }
            Intent::ShowPicture(i) => view.shown = if view.shown == Some(i) { None } else { Some(i) },
            Intent::Activate(i) => {
                if let Some(photo) = view.bench.get(i)
                    && self.src_path.as_ref() != Some(&photo.path)
                {
                    let path = photo.path.clone();
                    self.selected = None;
                    self.open_path(path);
                }
            }
        }
    }
}

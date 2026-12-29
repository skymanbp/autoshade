//! The Workshop's CUSTOM MODULES in the window (`autoshade::custom`): the
//! fold "Modules" under the bench — the switch for the written modules
//! (the one place "experimental" stands), one row
//! per saved module (its title, its description on hover, ✕ to delete it),
//! and the open row's parameters as sliders, its area, its script read-only
//! and Run — and the three steps' starters and landings.
//!
//! Run puts a `tool` step on the plan card exactly as a planner's `tool`
//! stands: the same confirmation, worker and Stop. `make_tool` and `tool` run
//! on a worker through the library's functions (`custom::make`,
//! `custom::run_files`) under the memory permit, refused first when the
//! machine's free memory is below the estimate (the permit would wait for
//! memory that never comes); a `tool` lands as a ▦ card "<title> n", as a
//! composite does. Off, the three steps are refused with one line that says
//! where the switch is, and the planner is told nothing of modules.
//!
//! The built-in modules (`workshop_builtin.rs`) stand at the top of the fold
//! whether the switch is on or off; the switch is about the written ones.

use crate::panels::workshop::{Intent, Line};
use crate::panels::workshop_pair::PairDone;
use crate::panels::workshop_picture::ChatPicture;
use crate::panels::workshop_steps::{Await, Started};
use crate::*;
use autoshade::custom::{self, Listed, Module, RunJob};
use autoshade::rationale::Note;
use autoshade::workshop::run::tools;
use autoshade::workshop::{keys, Area, Outcome, Step, ToolValue};

/// The areas a module run may take, in the order the fold offers them.
pub(crate) const AREAS: [Area; 5] = [Area::All, Area::Sky, Area::Ground, Area::Subject, Area::Box];

/// One row of the fold: a module, or a file that cannot be used and why.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Row {
    Ok(Module),
    Refused { name: String, why: String },
}

/// What the fold shows: the switch (a preference), the modules as last read
/// from the store, the open row with its slider values, and its area (an
/// index of [`AREAS`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ModulesView {
    pub(crate) on: bool,
    pub(crate) rows: Vec<Row>,
    /// The rows were read since the last change.
    pub(crate) read: bool,
    pub(crate) open: Option<String>,
    pub(crate) values: Vec<f64>,
    pub(crate) area: usize,
    /// The built-in rows' choices, one per built-in, in their order.
    pub(crate) builtins: Vec<autoshade::custom::builtin::Choices>,
}

/// What the fold asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ModuleIntent {
    /// ✕ on a row: delete that module.
    Drop(String),
    /// Run on the open row: a `tool` step on the plan card.
    Run { name: String, values: Vec<(String, f64)>, area: Area },
    /// A built-in's button: its step, run as a plan of one step.
    BuiltIn { name: &'static str, step: Step },
}

#[cfg(test)]
thread_local! {
    /// The rows the fold drew at this thread's latest frame, in order: each
    /// module's name, and "switch-off" where the line saying the switch is
    /// off stands. Read by the window tests.
    pub(crate) static FOLD_ROWS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn fold_row(name: &str) {
    FOLD_ROWS.with_borrow_mut(|r| r.push(name.to_string()));
}

/// The written modules of the store as rows (the built-ins are drawn from
/// their table, `workshop_builtin.rs`).
pub(crate) fn read_rows() -> Vec<Row> {
    custom::list()
        .into_iter()
        .filter_map(|l| match l {
            Listed::BuiltIn(_) => None,
            Listed::Ok(m) => Some(Row::Ok(m)),
            Listed::Refused { name, why } => Some(Row::Refused { name, why }),
        })
        .collect()
}

pub(crate) fn area_word(lang: Lang, a: Area) -> &'static str {
    match a {
        Area::All => tr(lang, "the whole photo"),
        Area::Sky => tr(lang, "the sky"),
        Area::Ground => tr(lang, "the ground"),
        Area::Subject => tr(lang, "the main subject"),
        Area::Box => tr(lang, "the box"),
    }
}

#[cfg(test)]
thread_local! {
    /// The fold's body at this thread's latest frame: the column's inner
    /// right edge as the body found it, and the right edge of everything the
    /// body drew. Read by the layout test: nothing may end right of the
    /// column (a child wider than the column widens the body, and every line
    /// after it then wraps past the column's edge and is cut).
    pub(crate) static FOLD_LAID: std::cell::Cell<Option<(f32, f32)>> = const { std::cell::Cell::new(None) };
    /// How far right the fold's body reached after each of its parts, in
    /// order, so the layout test names the first part past the column.
    pub(crate) static FOLD_REACH: std::cell::RefCell<Vec<(&'static str, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The lines each open parameter's title took, in order: a title is
    /// shown whole, so a long one takes more than one.
    pub(crate) static PARAM_TITLE_LINES: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn fold_reach(ui: &egui::Ui, what: &'static str) {
    FOLD_REACH.with_borrow_mut(|r| r.push((what, ui.min_rect().right())));
}

/// The fold, under the bench: the built-in rows first, then the switch and
/// the written modules under it. Everything stays inside the column: text
/// wraps or is cut short with its full words on hover, and a row's ✕ stands
/// at the right edge, never past it.
pub(crate) fn modules_fold(ui: &mut egui::Ui, lang: Lang, m: &mut ModulesView, now: &crate::panels::workshop_builtin::BenchNow, intents: &mut Vec<Intent>) {
    #[cfg(test)]
    FOLD_ROWS.with_borrow_mut(Vec::clear);
    #[cfg(test)]
    FOLD_REACH.with_borrow_mut(Vec::clear);
    #[cfg(test)]
    PARAM_TITLE_LINES.with_borrow_mut(Vec::clear);
    ui.add_space(SPACE_MD);
    card_fold(ui, egui::CollapsingHeader::new(tr(lang, "Modules")).id_salt("ws-modules").open(fold_open_in_tests()), |ui| {
        #[cfg(test)]
        let right = ui.max_rect().right();
        fold_body(ui, lang, m, now, intents);
        #[cfg(test)]
        FOLD_LAID.with(|l| l.set(Some((right, ui.min_rect().right()))));
    });
}

fn fold_body(ui: &mut egui::Ui, lang: Lang, m: &mut ModulesView, now: &crate::panels::workshop_builtin::BenchNow, intents: &mut Vec<Intent>) {
    crate::panels::workshop_builtin::builtin_rows(ui, lang, &mut m.open, &mut m.builtins, now, intents);
    ui.separator();
    check(ui, &mut m.on, tr(lang, "Let the Workshop write and run its own tools (experimental)"))
        .on_hover_text(format!(
            "{}\n{}",
            tr(lang, "Photo-editing tools the Workshop writes when you ask; they run inside the app, read and write nothing else, and make no paid call when used"),
            tr(lang, "Tools the Workshop writes are switched off: the box above turns them on. The built-in ones above work either way."),
        ));
    if !m.on {
        #[cfg(test)]
        fold_row("switch-off");
        return;
    }
    if !m.read {
        m.rows = read_rows();
        m.read = true;
    }
    let rows = m.rows.clone();
    for row in &rows {
        #[cfg(test)]
        fold_row(match row {
            Row::Ok(module) => &module.name,
            Row::Refused { name, .. } => name,
        });
        // The house row (`row_ending_in`): the ✕ at the right edge, the
        // title in the rest of the row, cut short there (the hover says it
        // whole, with the description).
        match row {
            Row::Ok(module) => {
                let open = m.open.as_deref() == Some(module.name.as_str());
                let title = plugin_word(lang, &module.title);
                let (cross, label) = ui
                    .horizontal(|ui| {
                        row_ending_in(
                            ui,
                            // One that comes with the app stays.
                            |ui| (!custom::shipped::is(module)).then(|| glyph(ui, true, "✕").on_hover_text(tr(lang, "Delete this module — it cannot be brought back; the cards it made stay"))),
                            |ui| ui.selectable_label(open, title).on_hover_text(format!("{title}\n{}", plugin_word(lang, &module.description))),
                        )
                    })
                    .inner;
                if cross.is_some_and(|c| c.clicked()) {
                    intents.push(Intent::Module(ModuleIntent::Drop(module.name.clone())));
                }
                if label.clicked() {
                    m.open = if open { None } else { Some(module.name.clone()) };
                    m.values = module.params.iter().map(|p| p.default).collect();
                }
            }
            Row::Refused { name, why } => {
                cut_text(ui, |ui| ui.label(egui::RichText::new(name).weak()).on_hover_text(trf(lang, "This module cannot be used: {why}", &[("why", why)])));
            }
        }
        #[cfg(test)]
        fold_reach(ui, "a written module's row");
        let Row::Ok(module) = row else { continue };
        if m.open.as_deref() != Some(module.name.as_str()) {
            continue;
        }
        let live: Vec<bool> = (0..module.params.len()).map(|i| module.live(i, &m.values)).collect();
        ui.indent(("ws-module-open", &module.name), |ui| {
            // Each parameter: its title in full on its own line (wrapping if
            // it must — these are the controls a module is worked with), and
            // under it one line holding the number box at the right end and
            // the rail in what the line leaves after the box and the spacing.
            // The box goes first, from the right, so the rail gets the box's
            // real width: egui sizes a number box at its text plus its
            // padding when that is wider than `interact_size.x`, so a rail of
            // `available - interact_size.x - item_spacing.x` would overrun
            // the column whenever the number is. The box drags at the
            // window's own sliders' rate (`develop.rs`: the range over 300).
            for (i, p) in module.params.iter().enumerate() {
                if p.role == Some(custom::Role::Peek) || !live[i] || i >= m.values.len() {
                    continue;
                }
                if let Some(b) = module.bands().into_iter().find(|b| (b.at..b.at + 4).contains(&i)) {
                    if i == b.at && m.values.len() >= i + 4 {
                        ui.label(plugin_word(lang, &p.title));
                        let reset = std::array::from_fn(|k| module.params[i + k].default);
                        let width = ui.available_width();
                        crate::panels::band::band_strip(ui, lang, plugin_word(lang, &p.title), &b, &mut m.values, reset, width);
                    }
                    continue;
                }
                let v = &mut m.values[i];
                if !p.choices.is_empty() {
                    crate::panels::plugins::choice_row(ui, lang, p, v);
                    continue;
                }
                let _title = ui.label(plugin_word(lang, &p.title));
                #[cfg(test)]
                PARAM_TITLE_LINES.with_borrow_mut(|t| t.push((_title.rect.height() / ui.text_style_height(&egui::TextStyle::Body)).round() as usize));
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::DragValue::new(&mut *v).range(p.lo..=p.hi).speed((p.hi - p.lo) / 300.0));
                        ui.spacing_mut().slider_width = ui.available_width();
                        ui.add(egui::Slider::new(v, p.lo..=p.hi).show_value(false));
                    });
                });
                #[cfg(test)]
                fold_reach(ui, "a slider");
            }
            // The picker as the built-in rows' pickers: the column's width,
            // its chosen words cut short there.
            let combo_w = ui.available_width();
            ui.scope(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                egui::ComboBox::from_id_salt(("ws-module-area", &module.name))
                    .width(combo_w)
                    .selected_text(area_word(lang, AREAS[m.area.min(AREAS.len() - 1)]))
                    .show_ui(ui, |ui| {
                        for (i, a) in AREAS.iter().enumerate() {
                            ui.selectable_value(&mut m.area, i, area_word(lang, *a));
                        }
                    });
            });
            #[cfg(test)]
            fold_reach(ui, "the area picker");
            let mut script = module.script.as_str();
            // The column's width, not the text box's default (wider than it).
            ui.add(egui::TextEdit::multiline(&mut script).code_editor().desired_rows(3).desired_width(ui.available_width()).interactive(false));
            #[cfg(test)]
            fold_reach(ui, "the script");
            if action(ui, true, tr(lang, "Run…")).on_hover_text(tr(lang, "Put this module on the plan card; it runs when you continue")).clicked() {
                let values = module.params.iter().zip(&m.values).map(|(p, v)| (p.name.clone(), *v)).collect();
                intents.push(Intent::Module(ModuleIntent::Run { name: module.name.clone(), values, area: AREAS[m.area.min(AREAS.len() - 1)] }));
            }
            #[cfg(test)]
            fold_reach(ui, "Run…");
        });
    }
}

/// A module step in plain words.
pub(crate) fn module_step_words(lang: Lang, step: &Step) -> String {
    match step {
        Step::MakeTool { title, .. } => trf(lang, "Make the module “{title}” and try it on a small copy", &[("title", title)]),
        Step::Tool { name, area, .. } => {
            let title = custom::load(name).map_or_else(|_| name.clone(), |m| plugin_word(lang, &m.title).to_string());
            trf(lang, "Run “{title}” on {area}, into a new version card", &[("title", &title), ("area", area_word(lang, *area))])
        }
        Step::DropTool { name } => trf(lang, "Delete the module “{name}”", &[("name", name)]),
        _ => String::new(),
    }
}

/// The module notes in the app's language — `note_text`'s arms for them.
pub(crate) fn module_note_text(lang: Lang, n: &Note) -> String {
    let a = |k: &str| n.args.iter().find(|(name, _)| *name == k).map_or("", |(_, v)| v.as_str());
    match n.key {
        keys::TOOLS_OFF => tr(lang, "Custom modules are switched off: turn them on under Modules, below the bench.").into(),
        keys::TOOL_MADE => trf(
            lang,
            "Made the module “{title}”; tried on a small copy of this photo it changed {changed} % of the pixels. The photo itself is unchanged.",
            &[("title", a("title")), ("changed", a("changed"))],
        ),
        keys::TOOL_RAN => trf(lang, "Ran “{title}” into a new card, “{card}” ({changed} % of the pixels changed).", &[("title", plugin_word(lang, a("title"))), ("card", a("card")), ("changed", a("changed"))]),
        keys::TOOL_NONFINITE if autoshade::workshop::one(a("count")) => trf(lang, "{n} pixel came out as no number and kept the photo's own value.", &[("n", a("count"))]),
        keys::TOOL_NONFINITE => trf(lang, "{n} pixels came out as no number and kept the photo's own value.", &[("n", a("count"))]),
        keys::TOOL_DROPPED => trf(lang, "Deleted the module “{name}”; the cards it made stay.", &[("name", a("name"))]),
        _ => autoshade::workshop::english(n),
    }
}

/// What a module worker came to: the module, the facts and the program's
/// lines it measured, the share of pixels changed, and either the try
/// (`make_tool`: the JPEG for the planner and its pixels for the chat) or the
/// new master and the picture the canvas shows (`tool`).
pub(crate) struct ModuleGot {
    pub(crate) module: Module,
    pub(crate) facts: serde_json::Value,
    pub(crate) caveats: Vec<Note>,
    pub(crate) changed: f32,
    pub(crate) preview: Option<(Vec<u8>, Arc<egui::ColorImage>)>,
    pub(crate) master: Option<(PathBuf, image::DynamicImage)>,
}

fn refused(why: impl Into<String>) -> Started {
    Started::Now(Outcome::failed(Note::new(keys::REFUSED, vec![("why", why.into())])))
}

fn jpeg_and_pixels(img: &image::DynamicImage) -> Option<(Vec<u8>, Arc<egui::ColorImage>)> {
    let mut j = Vec::new();
    img.to_rgb8().write_to(&mut std::io::Cursor::new(&mut j), image::ImageFormat::Jpeg).ok()?;
    let rgba = img.to_rgba8();
    Some((j, Arc::new(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))))
}

impl AutoShadeApp {
    /// The saved modules for the planner, while the switch is on.
    pub(crate) fn ws_planner_modules(&self) -> Option<Vec<String>> {
        self.workshop.view.modules.on.then(custom::planner_lines)
    }

    /// The fold's asks: a delete at once (the ✕ is the user's own click), a
    /// Run as a `tool` step on the plan card.
    pub(crate) fn ws_module_intent(&mut self, i: ModuleIntent) {
        match i {
            ModuleIntent::Drop(name) => {
                self.status = match custom::delete(&name) {
                    Ok(()) => module_note_text(self.lang, &Note::new(keys::TOOL_DROPPED, vec![("name", name.clone())])),
                    Err(why) => why,
                };
                let m = &mut self.workshop.view.modules;
                m.read = false;
                if m.open.as_deref() == Some(name.as_str()) {
                    m.open = None;
                }
            }
            ModuleIntent::Run { name, values, area } => {
                let values = values.into_iter().map(|(param, value)| ToolValue { param, value }).collect();
                self.ws_run_step(Step::Tool { name, values, area });
            }
            ModuleIntent::BuiltIn { name, step } => self.ws_run_builtin(name, step),
        }
    }

    /// Start `make_tool`, `tool` or `drop_tool`: refused while the switch is
    /// off; a delete at once; the other two on a worker.
    pub(crate) fn ws_module_start(&mut self, step: &Step) -> Started {
        let lang = self.lang;
        if !self.workshop.view.modules.on {
            return Started::Now(Outcome::failed(Note::new(keys::TOOLS_OFF, Vec::new())));
        }
        if let Step::DropTool { name } = step {
            self.workshop.view.modules.read = false;
            return Started::Now(match custom::delete(name) {
                Ok(()) => Outcome::done(Note::new(keys::TOOL_DROPPED, vec![("name", name.clone())]), serde_json::json!({"module": name})),
                Err(why) => Outcome::failed(Note::new(keys::FAILED, vec![("why", why)])),
            });
        }
        let Some(a) = self.active_source_path() else { return refused("no photo is open") };
        let a_source = self.src_path.clone().unwrap_or_else(|| a.clone());
        let part = autoshade::render::BasePart::of(&self.recipe);
        let (module, replace, values, area) = match step {
            Step::MakeTool { replace, .. } => match tools::module_of(step) {
                Some(m) => (m, *replace, Vec::new(), Area::All),
                None => return refused("the step is not a module step"),
            },
            Step::Tool { name, values, area } => {
                let m = match custom::load(name) {
                    Ok(m) => m,
                    Err(why) => return refused(why),
                };
                let v = match m.values(&tools::given(values)) {
                    Ok(v) => v,
                    Err(why) => return refused(why),
                };
                if *area == Area::Box && self.region.is_none() {
                    return refused(tr(Lang::En, "there is no box drawn on the canvas"));
                }
                // The R27 gate a composite takes: the master lands in the
                // un-turned frame.
                if self.refuse_pixel_work_on_a_turned_photo() {
                    let why = tr(Lang::En, "this photo is turned, and pixel repairs still work on the un-turned frame — turn it back to 0 first");
                    return Started::Now(Outcome::failed(Note::new(keys::REFUSED, vec![("why", why.into()), ("shown", self.status.clone())])));
                }
                (m, false, v, *area)
            }
            _ => return refused("the step is not a module step"),
        };
        let checked = match module.check() {
            Ok(c) => c,
            Err(why) => return refused(why),
        };
        let making = matches!(step, Step::MakeTool { .. });
        let px = if making { u64::from(custom::TRY_EDGE).pow(2) } else { autoshade::pair::load::full_pixels(&a).unwrap_or(0) };
        if let Some(why) = custom::memory_refusal(&module, &checked, px) {
            return Started::Now(Outcome::failed(Note::new(keys::FAILED, vec![("why", why)])));
        }
        let out = if making {
            None
        } else {
            match unique_out(&a, autoshade::store::STACK_MASTER_TAG) {
                Some(o) => Some(o),
                None => return refused(tr(lang, "over 999 retouch masters for this photo — clean up the masters folder first")),
            }
        };
        let (region, edge, estimate) = (self.ws_master_box(), self.canvas_edge(), custom::estimate_mb(&checked, px));
        let cfg = self.worker_config();
        self.busy = true;
        self.status = module_step_words(lang, step);
        let (epoch, flag) = self.arm_cancel();
        let scope = self.model_scope(Some(&flag));
        let (done_step, panic_step, out_panic) = (step.clone(), step.clone(), out.clone());
        self.spawn_worker(
            move || {
                let _mem = crate::budget::heavy_permit(estimate);
                let cfg = cfg();
                let got = scope.run(|| -> anyhow::Result<ModuleGot> {
                    let sink = autoshade::diag::stderr();
                    match &out {
                        None => {
                            let ran = custom::make(&cfg, sink, &module, replace, &a, &a_source, &part)?;
                            let preview = jpeg_and_pixels(&ran.picture);
                            Ok(ModuleGot { facts: tools::facts(&module, &ran), caveats: tools::caveats(&ran), changed: ran.changed, preview, master: None, module })
                        }
                        Some(out) => {
                            let mut ran = custom::run_files(&cfg, sink, &module, &checked, &values, &RunJob { a: &a, a_source: &a_source, part: &part, area, region, cap: None })?;
                            let (facts, caveats) = (tools::facts(&module, &ran), tools::caveats(&ran));
                            let picture = std::mem::replace(&mut ran.picture, image::DynamicImage::new_rgb8(0, 0));
                            if let Err(e) = autoshade::pipeline::save_master(out, picture, ran.baked.as_ref()) {
                                let _ = std::fs::remove_file(out);
                                return Err(e);
                            }
                            // baked-by-construction: the PNG master this module run has just written (`unique_out`), never a camera RAW.
                            let img = autoshade::render::thumbnail(&autoshade::decode::load_image(out)?, edge, edge);
                            Ok(ModuleGot { facts, caveats, changed: ran.changed, preview: None, master: Some((out.clone(), img)), module })
                        }
                    }
                });
                if got.is_err()
                    && let Some(o) = &out
                {
                    release_empty_claim(o);
                }
                Msg::WorkshopPair(epoch, Box::new(PairDone::module(done_step, got)))
            },
            move |e| {
                if let Some(o) = &out_panic {
                    release_empty_claim(o);
                }
                Msg::WorkshopPair(epoch, Box::new(PairDone::failed(panic_step, e)))
            },
        );
        Started::Awaiting(Await::Pair(epoch))
    }

    /// A module worker landed: a try shown in the chat, or the new master as a
    /// ▦ card "<title> n" carrying the live develop, the canvas switched to it.
    pub(crate) fn ws_module_landed(&mut self, ctx: &egui::Context, got: ModuleGot) -> Outcome {
        let lang = self.lang;
        self.workshop.view.modules.read = false;
        let ModuleGot { module, facts, caveats, changed, preview, master } = got;
        match master {
            None => {
                let note = Note::new(keys::TOOL_MADE, vec![("title", module.title.clone()), ("name", module.name.clone()), ("changed", format!("{:.1}", changed * 100.0))]);
                let mut o = Outcome::done(note, facts).with_caveats(caveats);
                if let Some((jpeg, image)) = preview {
                    let id = self.workshop_run.pair.next_picture();
                    let caption = trf(lang, "“{title}” tried on a small copy of this photo", &[("title", &module.title)]);
                    self.workshop.view.lines.push(Line::Picture(ChatPicture { id, image, caption }));
                    o.preview = Some(jpeg);
                }
                o
            }
            Some((out, img)) => {
                let title = plugin_word(lang, &module.title);
                let taken = self.variants.iter().filter(|v| v.name.as_deref().is_some_and(|n| n.starts_with(title))).count();
                let name = format!("{title} {}", taken + 1);
                self.push_variant(
                    Variant { kind: VariantKind::Stacked, id: new_variant_id(), name: Some(name.clone()), recipe: self.recipe.clone(), base: Some(Arc::new(img)), origin: Some(out), thumb: None },
                    ctx,
                );
                let mut facts = facts;
                facts["card"] = serde_json::json!(name);
                Outcome::done(tools::ran_note_of(&module, &name, changed), facts).with_card(name).with_caveats(caveats)
            }
        }
    }
}

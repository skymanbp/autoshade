//! The Workshop's BUILT-IN modules in the window
//! (`autoshade::custom::builtin`): their rows at the top of the modules fold,
//! shown whether the custom-modules switch is on or off. Each row is drawn
//! from its descriptor alone — a photo picker, an area picker, the switches,
//! the fill photos, and one button per descriptor button — so the next
//! built-in needs no window code of its own.
//!
//! A button builds exactly the `Step` the planner's JSON would give for the
//! same choices and hands it to the runner as a plan of one step
//! (`ws_run_step`): a composite stops on the same plan card and confirmation,
//! a measure shows its lines and map and asks no planner. The transcript gets
//! one line the program writes, so a later typed sentence finds what was run.
//! No planner call, no paid call. While it cannot run (no photo open, one
//! photo on the bench, something running) the row says what it needs.

use crate::panels::workshop::{Activity, Intent, Line, WorkshopView};
use crate::panels::workshop_modules::{area_word, ModuleIntent, AREAS};
use crate::*;
use autoshade::custom::builtin::{self, BuiltIn, Choices, Input};
use autoshade::workshop::Step;

/// What the bench allows now: its letters in order, the canvas photo's
/// letter, and whether a turn is going (something running, or a plan
/// waiting for its answer).
pub(crate) struct BenchNow {
    pub(crate) letters: Vec<String>,
    pub(crate) canvas: Option<String>,
    pub(crate) busy: bool,
}

impl BenchNow {
    pub(crate) fn of(view: &WorkshopView) -> Self {
        let letters = (0..view.bench.len()).map(|i| crate::panels::workshop_pair::letter(view, i)).collect();
        let canvas = view.active.map(|i| crate::panels::workshop_pair::letter(view, i));
        let waiting = view.lines.iter().any(|l| matches!(l, Line::Plan(p) if p.answer.is_none()));
        BenchNow { letters, canvas, busy: view.activity != Activity::Idle || waiting }
    }

    /// The bench letters a built-in may name: every one but the canvas's.
    fn others(&self) -> Vec<String> {
        self.letters.iter().filter(|l| Some(*l) != self.canvas.as_ref()).cloned().collect()
    }
}

/// What built-in `b` needs before it can run, in the user's language;
/// `None` when it can run now.
pub(crate) fn needs(lang: Lang, b: &BuiltIn, now: &BenchNow) -> Option<&'static str> {
    let wants_photo = b.inputs.iter().any(|i| matches!(i, Input::Photo));
    if now.canvas.is_none() {
        Some(tr(lang, "Open a photo first."))
    } else if wants_photo && now.others().is_empty() {
        Some(tr(lang, "Needs a second photo on the bench: add one with + Add photo."))
    } else if now.busy {
        Some(tr(lang, "Waits until the Workshop has finished what it is doing."))
    } else {
        None
    }
}

/// The choices kept to what the bench holds now: a photo no longer on it, or
/// now on the canvas, is unchosen, and so is a fill photo that is.
fn keep_to_bench(c: &mut Choices, now: &BenchNow) {
    let others = now.others();
    if c.photo.as_ref().is_some_and(|p| !others.contains(p)) {
        c.photo = None;
    }
    let photo = c.photo.clone();
    c.fill.retain(|f| others.contains(f) && Some(f) != photo.as_ref());
}

/// Every button's step from `c` stands (none is refused): a fill photo is
/// offered only while adding it keeps it so, so the row never builds a step
/// the program would refuse.
fn stands(b: &BuiltIn, c: &Choices) -> bool {
    b.buttons.iter().all(|button| (button.build)(c).is_none_or(|s| s.refusal().is_none()))
}

/// The built-in rows, at the top of the modules fold.
pub(crate) fn builtin_rows(ui: &mut egui::Ui, lang: Lang, open: &mut Option<String>, choices: &mut Vec<Choices>, now: &BenchNow, intents: &mut Vec<Intent>) {
    if choices.len() != builtin::ALL.len() {
        *choices = builtin::ALL.iter().map(BuiltIn::defaults).collect();
    }
    let mut toggled = None;
    for (b, c) in builtin::ALL.iter().zip(choices.iter_mut()) {
        keep_to_bench(c, now);
        let is_open = open.as_deref() == Some(b.name);
        #[cfg(test)]
        crate::panels::workshop_modules::fold_row(b.name);
        // Wrapped: the "built in" mark goes under the title when the column
        // is too narrow for both on one line.
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(is_open, tr(lang, b.title)).on_hover_text(tr(lang, b.description)).clicked() {
                toggled = Some(b.name);
            }
            ui.label(egui::RichText::new(tr(lang, "built in")).weak().small());
        });
        let need = needs(lang, b, now);
        if let Some(why) = need {
            ui.label(egui::RichText::new(why).weak());
        }
        if !is_open {
            continue;
        }
        ui.indent(("ws-builtin-open", b.name), |ui| {
            inputs(ui, lang, b, c, now);
            // Wrapped, so a button that does not fit goes to the next line.
            ui.horizontal_wrapped(|ui| {
                for button in b.buttons {
                    let step = (button.build)(c).filter(|s| s.refusal().is_none());
                    if action(ui, need.is_none() && step.is_some(), tr(lang, button.title)).on_hover_text(tr(lang, button.hover)).clicked()
                        && let Some(step) = step
                    {
                        intents.push(Intent::Module(ModuleIntent::BuiltIn { name: b.name, step }));
                    }
                }
            });
        });
    }
    if let Some(name) = toggled {
        *open = if open.as_deref() == Some(name) { None } else { Some(name.to_string()) };
    }
}

/// The open row's inputs, in the descriptor's order.
fn inputs(ui: &mut egui::Ui, lang: Lang, b: &BuiltIn, c: &mut Choices, now: &BenchNow) {
    let others = now.others();
    // A picker never reaches past the column: the column's width, its
    // chosen words cut short there (the switches' words wrap instead).
    let combo_w = ui.available_width();
    let photo_word = |l: &str| trf(lang, "Photo {letter}", &[("letter", l)]);
    let mut switch = 0;
    for input in b.inputs {
        match input {
            Input::Photo => {
                let shown = c.photo.as_deref().map_or_else(|| tr(lang, "Choose the other photo").to_string(), photo_word);
                ui.scope(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    egui::ComboBox::from_id_salt(("ws-builtin-photo", b.name)).width(combo_w).selected_text(shown).show_ui(ui, |ui| {
                        for l in &others {
                            ui.selectable_value(&mut c.photo, Some(l.clone()), photo_word(l));
                        }
                    });
                });
            }
            Input::Area => {
                let mut at = AREAS.iter().position(|a| *a == c.area).unwrap_or(0);
                ui.scope(|ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    egui::ComboBox::from_id_salt(("ws-builtin-area", b.name)).width(combo_w).selected_text(area_word(lang, AREAS[at])).show_ui(ui, |ui| {
                        for (i, a) in AREAS.iter().enumerate() {
                            ui.selectable_value(&mut at, i, area_word(lang, *a));
                        }
                    });
                });
                c.area = AREAS[at];
            }
            Input::Switch { title, .. } => {
                let switch_title = *title;
                if let Some(on) = c.switches.get_mut(switch) {
                    ui.checkbox(on, tr(lang, switch_title));
                }
                switch += 1;
            }
            Input::Fill => {
                let offered: Vec<&String> = others.iter().filter(|l| Some(*l) != c.photo.as_ref()).collect();
                if offered.is_empty() {
                    continue;
                }
                ui.label(egui::RichText::new(tr(lang, "Also from, where the other photo does not reach:")).weak())
                    .on_hover_text(tr(lang, "More photos taken at the same moment that cover an edge of the frame the other photo misses"));
                for l in offered {
                    let mut ticked = c.fill.contains(l);
                    let mut more = c.clone();
                    more.fill.push(l.clone());
                    let can = ticked || stands(b, &more);
                    if ui.add_enabled(can, egui::Checkbox::new(&mut ticked, photo_word(l))).changed() {
                        if ticked {
                            c.fill.push(l.clone());
                        } else {
                            c.fill.retain(|f| f != l);
                        }
                    }
                }
            }
        }
    }
}

impl AutoShadeApp {
    /// A built-in's button: its step as a plan of one step, with no planner
    /// — the transcript told first, in the program's words. Not while a turn
    /// runs, with no photo, or for a step the program would refuse.
    pub(crate) fn ws_run_builtin(&mut self, name: &str, step: Step) {
        let Some(b) = builtin::find(name) else { return };
        if self.workshop_run.in_turn() || self.src_path.is_none() || step.refusal().is_some() {
            return;
        }
        // The letters the row showed are the conversation's from here on,
        // and no map of an earlier turn stands for this one's measure.
        crate::panels::workshop_pair::fix_letters(&mut self.workshop.view);
        self.ws_pair_begin_turn("");
        let json = serde_json::to_string(&step).unwrap_or_else(|_| step.name().to_string());
        self.workshop_run.program_said(&format!("(the photographer ran {json} from the built-in module \"{}\" in the modules list, without a message)", b.title));
        self.ws_run_step(step);
    }
}

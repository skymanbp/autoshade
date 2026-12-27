//! The Plug-ins section: every Workshop module as a control of the open
//! photo, in the Develop, Normal and Portrait panels alike. Each has a switch
//! of its own: on, its sliders show and the photo is drawn with it; off, the
//! photo is drawn without it and the sliders keep their values. The photo
//! carries the module itself (`autoshade::custom::applied`), so one whose
//! file was deleted since still has its row on the photos that use it.

use crate::panels::workshop_modules::{read_rows, Row};
use crate::*;
use autoshade::custom::applied::{Applied, APPLIED_MAX};
use autoshade::custom::Module;

/// One parameter: its title in full, then its number and rail on one line
/// (the module rows' own drawing). `true` when it was changed.
pub(crate) fn param_row(ui: &mut egui::Ui, p: &autoshade::custom::Param, v: &mut f64) -> bool {
    let mut changed = false;
    ui.label(&p.title);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            changed |= ui.add(egui::DragValue::new(&mut *v).range(p.lo..=p.hi).speed((p.hi - p.lo) / 300.0)).changed();
            ui.spacing_mut().slider_width = ui.available_width();
            let rail = ui.add(egui::Slider::new(&mut *v, p.lo..=p.hi).show_value(false));
            if rail.double_clicked() || rail.secondary_clicked() {
                *v = p.default;
                changed = true;
            }
            changed |= rail.changed();
        });
    });
    changed
}

/// Switch `module` on or off in `list`: on for the first time it joins at its
/// defaults; off and on again it comes back with the sliders it had. `false`
/// when the photo carries as many as it can.
pub(crate) fn switch(list: &mut Vec<Applied>, module: &Module, on: bool) -> bool {
    if let Some(a) = list.iter_mut().find(|a| a.module.name == module.name) {
        a.on = on;
        return true;
    }
    if !on || list.len() >= APPLIED_MAX {
        return !on;
    }
    list.push(Applied::new(module.clone()));
    true
}

impl AutoShadeApp {
    /// The section: the photo's own modules and the store's, by title.
    pub(crate) fn dev_plugins(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang;
        let mut changed = false;
        if !self.workshop.view.modules.read {
            self.workshop.view.modules.rows = read_rows();
            self.workshop.view.modules.read = true;
        }
        let mut rows: Vec<Module> = self.recipe.modules.iter().map(|a| a.module.clone()).collect();
        for r in &self.workshop.view.modules.rows {
            if let Row::Ok(m) = r
                && !rows.iter().any(|have| have.name == m.name)
            {
                rows.push(m.clone());
            }
        }
        rows.sort_by(|a, b| (&a.title, &a.name).cmp(&(&b.title, &b.name)));
        let active = self.recipe.modules.iter().any(|a| a.on);
        ui.add_space(SPACE_MD);
        let header = egui::CollapsingHeader::new(section_title(tr(lang, "Plug-ins"), active)).id_salt("sec_plugins").default_open(false);
        card_fold(ui, header, |ui| {
            if rows.is_empty() {
                steady_note(ui, tr(lang, "No plug-ins yet — ask the Workshop to make one."));
            }
            let ready = self.src_path.is_some();
            for m in &rows {
                let mut on = self.recipe.modules.iter().any(|a| a.on && a.module.name == m.name);
                let hover = tr(lang, "On: the photo is drawn with this plug-in. Off: it is drawn without it, and the sliders keep their values.");
                let flipped = check_if(ui, ready, &mut on, &m.title).on_hover_text(format!("{}\n{hover}", m.description)).changed();
                if flipped {
                    if switch(&mut self.recipe.modules, m, on) {
                        changed = true;
                    } else {
                        let text = trf(lang, "One photo takes at most {n} plug-ins", &[("n", &APPLIED_MAX.to_string())]);
                        self.toast(ToastKind::Error, text);
                    }
                }
                let Some(a) = self.recipe.modules.iter_mut().find(|a| a.on && a.module.name == m.name) else { continue };
                ui.indent(("plugin", &m.name), |ui| {
                    for (p, v) in a.module.params.iter().zip(a.values.iter_mut()) {
                        changed |= param_row(ui, p, v);
                    }
                });
            }
            if active {
                steady_note(ui, tr(lang, "Rendered here and in every export from this app; Lightroom's sidecar cannot carry it."));
            }
        });
        changed
    }
}

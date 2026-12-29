//! The Plug-ins section: every Workshop module as a control of the open
//! photo, in the Develop and Normal panels alike (Portraits holds Develop). Each has a switch
//! of its own: on, its sliders show and the photo is drawn with it; off, the
//! photo is drawn without it and the sliders keep their values. The photo
//! carries the module itself (`autoshade::custom::applied`), so one whose
//! file was deleted since still has its row on the photos that use it.

use crate::panels::band;
use crate::panels::workshop_modules::{read_rows, Row};
use crate::*;
use autoshade::custom::applied::{Applied, APPLIED_MAX};
use autoshade::custom::area::Area;
use autoshade::custom::presets::{self, Preset};
use autoshade::custom::{Module, Param, Role};

/// The colour a hue slider stands for, at full strength.
pub(crate) fn hue_colour(deg: f32) -> egui::Color32 {
    egui::ecolor::Hsva::new((deg / 360.0).rem_euclid(1.0), 0.85, 0.95, 1.0).into()
}

/// The hue (0..360) of a sampled colour; `None` for a grey, which has none.
pub(crate) fn hue_of(px: [f32; 3]) -> Option<f64> {
    let c = egui::ecolor::Hsva::from_rgb(px.map(|v| v.clamp(0.0, 1.0)));
    (c.s > 0.04 && c.v > 0.02).then(|| f64::from(c.h) * 360.0)
}

/// A parameter that is one of a few named choices: its title, then the
/// choices as cells of the same row — a dropdown when they are too many for
/// one. `true` when it was changed.
pub(crate) fn choice_row(ui: &mut egui::Ui, lang: Lang, p: &Param, v: &mut f64) -> bool {
    let now = (*v - p.lo).round().max(0.0) as usize;
    let mut next = now;
    ui.horizontal(|ui| {
        row_label(ui, plugin_word(lang, &p.title), &[]);
        if p.choices.len() <= 3 {
            let cell = columns(ui, p.choices.len());
            for (i, c) in p.choices.iter().enumerate() {
                if toggle_in(ui, cell, i == now, plugin_word(lang, c)).clicked() {
                    next = i;
                }
            }
        } else {
            egui::ComboBox::from_id_salt(("plugin-choice", &p.name))
                .width(rest_of_row(ui))
                .selected_text(p.choices.get(now).map_or("", |c| plugin_word(lang, c)))
                .show_ui(ui, |ui| {
                    for (i, c) in p.choices.iter().enumerate() {
                        ui.selectable_value(&mut next, i, plugin_word(lang, c));
                    }
                });
        }
    });
    if next != now {
        *v = p.lo + next as f64;
    }
    next != now
}

/// Set a plug-in's hue from a colour the photographer pointed at. A tint of
/// nothing would leave the pick without effect, so it is raised to be seen.
pub(crate) fn set_hue(a: &mut Applied, deg: f64) {
    let Some(h) = a.module.role(Role::Hue) else { return };
    let p = &a.module.params[h];
    a.values[h] = deg.round().clamp(p.lo, p.hi);
    if let Some(t) = a.module.role(Role::Tint) {
        let p = &a.module.params[t];
        if a.values[t] <= p.lo {
            a.values[t] = p.lo + (p.hi - p.lo) * 0.6;
        }
    }
}

/// The rainbow under a hue slider: a click or a drag picks the hue there.
fn hue_strip(ui: &mut egui::Ui, size: egui::Vec2, now: f32) -> Option<f64> {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let bar = rect.shrink2(egui::vec2(0.0, (rect.height() - 10.0).max(0.0) / 2.0));
    let mut mesh = egui::Mesh::default();
    const STEPS: u32 = 24;
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let x = egui::lerp(bar.x_range(), t);
        mesh.colored_vertex(egui::pos2(x, bar.top()), hue_colour(t * 360.0));
        mesh.colored_vertex(egui::pos2(x, bar.bottom()), hue_colour(t * 360.0));
        if i > 0 {
            let k = i * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    let at = egui::pos2(egui::lerp(bar.x_range(), (now / 360.0).clamp(0.0, 1.0)), bar.center().y);
    ui.painter().circle(at, 7.0, hue_colour(now), egui::Stroke::new(2.0, egui::Color32::WHITE));
    let p = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged())?;
    Some(f64::from(((p.x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0)) * 360.0)
}

/// The mark of a placed point: a ring that reads on light and on dark.
fn point_ring(p: &egui::Painter, c: egui::Pos2) {
    p.circle_stroke(c, 10.0, egui::Stroke::new(3.0, egui::Color32::from_black_alpha(150)));
    p.circle_stroke(c, 10.0, egui::Stroke::new(1.5, egui::Color32::from_white_alpha(235)));
    p.circle_filled(c, 2.0, egui::Color32::WHITE);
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

/// What the section keeps between frames; none of it is in the recipe.
#[derive(Default)]
pub(crate) struct PluginUi {
    /// The plug-in whose own light alone is on the canvas (`Role::Peek`).
    pub(crate) peek: Option<String>,
    /// The plug-in the next click on the photo gives a hue to, and whether it
    /// is the band of hues it works on (`Role::Hues`) or the one it tints with.
    pub(crate) picking: Option<(String, bool)>,
    /// The plug-in whose point a click or a drag on the photo places.
    pub(crate) placing: Option<String>,
    /// The plug-in the live brush session paints the area of.
    pub(crate) brush: Option<String>,
    /// The preset being named: its plug-in and the text so far.
    naming: Option<(String, String)>,
    /// The presets read so far, by plug-in.
    presets: std::collections::HashMap<String, Vec<Preset>>,
}

/// What a row's controls asked for that needs the whole app.
enum Ask {
    Peek,
    /// The eyedropper: for the band of hues, or the tint.
    Pick(bool),
    Place,
    Paint,
    SavePreset(String),
    DropPreset(String),
}

impl AutoShadeApp {
    fn applied_mut(&mut self, name: &str) -> Option<&mut Applied> {
        self.recipe.modules.iter_mut().find(|a| a.on && a.module.name == name)
    }

    /// Paint the area of plug-in `name`: the mask brush's own session, begun
    /// from the area it has.
    pub(crate) fn start_plugin_brush(&mut self, name: &str) {
        let Some(have) = self.applied_mut(name).map(|a| a.area.as_ref().and_then(|x| x.weights_painted())) else { return };
        self.begin_mask_brush(None, have);
        if self.mask_brush.is_some() {
            self.plugins.brush = Some(name.to_string());
        }
    }

    /// The end of that session: what was painted becomes the plug-in's area;
    /// nothing painted is the whole photo again.
    pub(crate) fn commit_plugin_brush(&mut self, name: &str) {
        let Some(gray) = self.mask_brush_gray.clone() else { return };
        if let Some(a) = self.applied_mut(name) {
            let inverted = a.area.as_ref().is_some_and(|x| x.inverted);
            a.area = Area::painted(&gray, inverted);
            self.dirty = true;
        }
        self.end_mask_brush();
        self.status.clear();
    }

    /// The colour under the click becomes the hue of the plug-in picking.
    pub(crate) fn pick_plugin_hue(&mut self, px: [f32; 3]) {
        let Some((name, of_band)) = self.plugins.picking.clone() else { return };
        let Some(deg) = hue_of(px) else {
            self.status = tr(self.lang, "That spot is grey and has no hue — click a coloured one").into();
            return;
        };
        self.plugins.picking = None;
        if let Some(a) = self.applied_mut(&name) {
            match a.module.bands().into_iter().find(|b| b.around) {
                Some(b) if of_band => band::around_hue(&b, &mut a.values, deg),
                _ => set_hue(a, deg),
            }
            self.dirty = true;
        }
    }

    /// Put the point of the plug-in being placed at (`x`, `y`) of the frame
    /// on the canvas, the one the plug-ins are drawn on. The tool stays in
    /// hand, so the point can be moved until it is right.
    pub(crate) fn place_plugin_point(&mut self, (x, y): (f32, f32)) {
        let Some(name) = self.plugins.placing.clone() else { return };
        let Some(a) = self.applied_mut(&name) else { return };
        let Some((i, j)) = a.module.point() else { return };
        for (k, v) in [(i, x), (j, y)] {
            let p = &a.module.params[k];
            a.values[k] = f64::from(v).clamp(p.lo, p.hi);
        }
        self.dirty = true;
    }

    /// The point tool on the canvas: a press or a drag moves the point, a ring
    /// shows where it stands.
    pub(crate) fn handle_plugin_point(&mut self, ui: &egui::Ui, resp: &egui::Response, xf: ViewXform) {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if (resp.clicked() || resp.dragged_by(egui::PointerButton::Primary))
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.place_plugin_point(xf.to_norm(p));
        }
        let Some(name) = self.plugins.placing.clone() else { return };
        let Some(a) = self.applied_mut(&name) else { return };
        let Some((i, j)) = a.module.point() else { return };
        point_ring(&ui.painter_at(xf.rect), xf.to_screen(a.values[i] as f32, a.values[j] as f32));
    }

    /// Show the photo as it is again, not one plug-in's light alone.
    pub(crate) fn end_peek(&mut self) {
        if self.plugins.peek.take().is_some() {
            self.dirty = true;
        }
    }

    fn plugin_presets(&mut self, name: &str) -> Vec<Preset> {
        if let Some(have) = self.plugins.presets.get(name) {
            return have.clone();
        }
        let read = presets::list(name).unwrap_or_else(|why| {
            self.toast(ToastKind::Error, trf(self.lang, "The presets could not be read: {why}", &[("why", &why)]));
            Vec::new()
        });
        self.plugins.presets.insert(name.to_string(), read.clone());
        read
    }

    /// A plug-in's presets: the list, keep these sliders as one, drop the one
    /// they stand at.
    fn plugin_preset_row(ui: &mut egui::Ui, lang: Lang, a: &mut Applied, all: &[Preset], naming: &mut Option<(String, String)>, ask: &mut Option<Ask>) -> bool {
        if let Some((_, text)) = naming.as_mut().filter(|(n, _)| *n == a.module.name) {
            let mut done = None;
            ui.horizontal(|ui| {
                let cell = beside_glyphs(ui, 2);
                let field = ui.add_sized(cell, egui::TextEdit::singleline(text).hint_text(tr(lang, "Preset name")).margin(field_margin(ui)));
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let named = !text.trim().is_empty();
                if glyph(ui, named, "✓").clicked() || (enter && named) {
                    done = Some(Some(text.trim().to_string()));
                }
                if glyph(ui, true, "✕").clicked() {
                    done = Some(None);
                }
            });
            if let Some(name) = done {
                *naming = None;
                *ask = name.map(Ask::SavePreset);
            }
            return false;
        }
        let peek = a.module.role(Role::Peek);
        let same = |p: &Preset| p.on(&a.module).iter().zip(&a.values).enumerate().all(|(i, (x, y))| Some(i) == peek || (x - y).abs() < 1e-6);
        let at = all.iter().position(same);
        let own = at.filter(|&i| !all[i].fixed);
        let mut chosen = None;
        ui.horizontal(|ui| {
            let cell = beside_glyphs(ui, 1 + usize::from(own.is_some()));
            egui::ComboBox::from_id_salt(("plugin-presets", &a.module.name))
                .width(cell.x)
                .selected_text(at.map_or(tr(lang, "Presets"), |i| plugin_word(lang, &all[i].title)))
                .show_ui(ui, |ui| {
                    if all.is_empty() {
                        ui.weak(tr(lang, "None yet"));
                    }
                    for (i, p) in all.iter().enumerate() {
                        if ui.selectable_label(at == Some(i), plugin_word(lang, &p.title)).clicked() {
                            chosen = Some(p.on(&a.module));
                        }
                    }
                });
            if glyph(ui, true, "＋").on_hover_text(tr(lang, "Keep these sliders as a preset")).clicked() {
                *naming = Some((a.module.name.clone(), String::new()));
            }
            if let Some(i) = own
                && glyph(ui, true, "🗑").on_hover_text(tr(lang, "Delete this preset")).clicked()
            {
                *ask = Some(Ask::DropPreset(all[i].title.clone()));
            }
        });
        match chosen {
            Some(v) => {
                a.values = v;
                true
            }
            None => false,
        }
    }

    /// Where a plug-in works: the whole photo, or what is painted.
    fn plugin_area_row(ui: &mut egui::Ui, lang: Lang, a: &mut Applied, painting: bool, ask: &mut Option<Ask>) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            let has = a.area.is_some();
            let mut cell = beside_glyphs(ui, usize::from(has));
            if has {
                cell.x = (cell.x - ui.spacing().item_spacing.x) / 2.0;
            }
            if toggle_in(ui, cell, painting, tr(lang, "🖌 Paint area"))
                .on_hover_text(tr(lang, "Paint where this plug-in works; with nothing painted it works on the whole photo"))
                .clicked()
            {
                *ask = Some(Ask::Paint);
            }
            let Some(x) = a.area.as_mut() else { return };
            if toggle_in(ui, cell, x.inverted, tr(lang, "Invert")).on_hover_text(tr(lang, "Work everywhere except the painted area")).clicked() {
                x.inverted = !x.inverted;
                changed = true;
            }
            if glyph(ui, true, "🗑").on_hover_text(tr(lang, "Drop the painted area: the plug-in works on the whole photo again")).clicked() {
                a.area = None;
                changed = true;
            }
        });
        changed
    }

    /// The controls of one plug-in that is on.
    fn plugin_controls(&mut self, ui: &mut egui::Ui, name: &str) -> bool {
        let lang = self.lang;
        let marks = self.mode.shell().canvas_tool_marks;
        let all = self.plugin_presets(name);
        let painting = self.plugins.brush.as_deref() == Some(name);
        let picking = |of_band: bool| self.plugins.picking.as_ref().is_some_and(|(n, b)| n == name && *b == of_band);
        let placing = self.plugins.placing.as_deref() == Some(name);
        let (pick_band, pick_tint) = (picking(true), picking(false));
        let mut naming = self.plugins.naming.take();
        let mut ask = None;
        let mut changed = false;
        if let Some(a) = self.applied_mut(name) {
            changed |= Self::plugin_preset_row(ui, lang, a, &all, &mut naming, &mut ask);
            for i in 0..a.module.params.len() {
                let p = a.module.params[i].clone();
                let title = plugin_word(lang, &p.title);
                if p.role == Some(Role::Peek) || !a.module.live(i, &a.values) {
                    continue;
                }
                if !p.choices.is_empty() {
                    changed |= choice_row(ui, lang, &p, &mut a.values[i]);
                    continue;
                }
                if let Some(b) = a.module.bands().into_iter().find(|b| (b.at..b.at + 4).contains(&i)) {
                    if i == b.at {
                        let reset = std::array::from_fn(|k| a.module.params[i + k].default);
                        row_label(ui, title, &[]);
                        ui.horizontal(|ui| {
                            let pick = marks && b.around;
                            let width = beside_glyphs(ui, usize::from(pick)).x;
                            changed |= band::band_strip(ui, lang, title, &b, &mut a.values, reset, width);
                            if pick && glyph_toggle(ui, pick_band, "💧").on_hover_text(tr(lang, "Take the colour from the photo: click a spot")).clicked() {
                                ask = Some(Ask::Pick(true));
                            }
                        });
                    }
                    continue;
                }
                let mut v = a.values[i] as f32;
                if Self::slider(ui, lang, title, &mut v, p.lo as f32, p.hi as f32, p.default as f32) {
                    a.values[i] = f64::from(v);
                    changed = true;
                }
                if p.role == Some(Role::Hue) {
                    ui.horizontal(|ui| {
                        let size = beside_glyphs(ui, usize::from(marks));
                        if let Some(deg) = hue_strip(ui, size, a.values[i] as f32) {
                            set_hue(a, deg);
                            changed = true;
                        }
                        if marks && glyph_toggle(ui, pick_tint, "💧").on_hover_text(tr(lang, "Take the colour from the photo: click a spot")).clicked() {
                            ask = Some(Ask::Pick(false));
                        }
                    });
                }
                // Under the second of the two sliders it sets.
                if marks && a.module.point().is_some_and(|(x, y)| i == x.max(y)) {
                    ui.horizontal(|ui| {
                        let cell = beside_glyphs(ui, 0);
                        if toggle_in(ui, cell, placing, tr(lang, "🎯 Place on the photo"))
                            .on_hover_text(tr(lang, "Click or drag on the photo to put this point there; the sliders above reach past its edges"))
                            .clicked()
                        {
                            ask = Some(Ask::Place);
                        }
                    });
                }
            }
            if marks {
                changed |= Self::plugin_area_row(ui, lang, a, painting, &mut ask);
            }
        }
        self.plugins.naming = naming;
        match ask {
            Some(Ask::Pick(of_band)) => {
                let held = if of_band { pick_band } else { pick_tint };
                self.disarm_tools();
                self.plugins.picking = (!held).then(|| (name.to_string(), of_band));
            }
            Some(Ask::Place) => {
                self.disarm_tools();
                self.plugins.placing = (!placing).then(|| name.to_string());
            }
            Some(Ask::Paint) if painting => self.disarm_tools(),
            Some(Ask::Paint) => self.start_plugin_brush(name),
            Some(Ask::SavePreset(title)) => {
                let kept = self.applied_mut(name).map(|a| presets::save(&a.module, &title, &a.values));
                self.presets_changed(name, kept);
            }
            Some(Ask::DropPreset(title)) => self.presets_changed(name, Some(presets::delete(name, &title))),
            Some(Ask::Peek) | None => {}
        }
        if painting {
            self.brush_session(ui);
        }
        changed
    }

    fn presets_changed(&mut self, name: &str, done: Option<Result<(), String>>) {
        self.plugins.presets.remove(name);
        if let Some(Err(why)) = done {
            self.toast(ToastKind::Error, trf(self.lang, "The preset change was not kept: {why}", &[("why", &why)]));
        }
    }

    /// One plug-in's row: its switch and name, and at the right end — while it
    /// is on — its own light alone, and back to its defaults; before them,
    /// while the Workshop has another version (`stored`) than the photo, a
    /// button that takes it.
    fn plugin_row(&mut self, ui: &mut egui::Ui, m: &Module, stored: Option<&Module>) -> bool {
        let lang = self.lang;
        let ready = self.src_path.is_some();
        let mut on = self.recipe.modules.iter().any(|a| a.on && a.module.name == m.name);
        let peeking = self.plugins.peek.as_deref() == Some(m.name.as_str());
        let hover = tr(lang, "On: the photo is drawn with this plug-in. Off: it is drawn without it, and the sliders keep their values.");
        let was = on;
        let newer = stored.filter(|s| self.recipe.modules.iter().any(|a| a.on && a.module.name == m.name && a.outdated(s)));
        let ((reset, ask, renew), flipped) = ui
            .horizontal(|ui| {
                row_ending_in(
                    ui,
                    |ui| {
                        if !was {
                            return (false, None, false);
                        }
                        let reset = glyph(ui, true, "↺").on_hover_text(tr(lang, "Back to this plug-in's defaults")).clicked();
                        let peek = m.role(Role::Peek).is_some()
                            && glyph_toggle(ui, peeking, "👁").on_hover_text(tr(lang, "Show only what this plug-in works from")).clicked();
                        let renew = newer.is_some()
                            && glyph(ui, true, "↻")
                                .on_hover_text(tr(lang, "This photo has another version of the plug-in than the Workshop: take the Workshop's, and keep the sliders both have"))
                                .clicked();
                        (reset, peek.then_some(Ask::Peek), renew)
                    },
                    |ui| check_if(ui, ready, &mut on, plugin_word(lang, &m.title)).on_hover_text(format!("{}\n{hover}", plugin_word(lang, &m.description))).changed(),
                )
            })
            .inner;
        let mut changed = false;
        if ask.is_some() {
            self.plugins.peek = (!peeking).then(|| m.name.clone());
            changed = true;
        }
        if renew {
            // A tool in hand works on the version that goes.
            self.disarm_tools();
        }
        if renew && let (Some(s), Some(a)) = (newer, self.applied_mut(&m.name)) {
            a.renew(s);
            changed = true;
        }
        if reset && let Some(a) = self.applied_mut(&m.name) {
            a.values = a.module.params.iter().map(|p| p.default).collect();
            changed = true;
        }
        if flipped {
            if !on {
                if peeking {
                    self.plugins.peek = None;
                }
                if [&self.plugins.brush, &self.plugins.placing].into_iter().flatten().any(|n| *n == m.name) || self.plugins.picking.as_ref().is_some_and(|(n, _)| *n == m.name) {
                    self.disarm_tools();
                }
            }
            if switch(&mut self.recipe.modules, m, on) {
                changed = true;
            } else {
                let text = trf(lang, "One photo takes at most {n} plug-ins", &[("n", &APPLIED_MAX.to_string())]);
                self.toast(ToastKind::Error, text);
            }
        }
        changed
    }

    /// The section: the photo's own modules, the app's and the store's, by title.
    pub(crate) fn dev_plugins(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang;
        let mut changed = false;
        if !self.workshop.view.modules.read {
            self.workshop.view.modules.rows = read_rows();
            self.workshop.view.modules.read = true;
        }
        let stored: Vec<Module> = self.workshop.view.modules.rows.iter().filter_map(|r| if let Row::Ok(m) = r { Some(m.clone()) } else { None }).collect();
        let mut rows: Vec<Module> = self.recipe.modules.iter().map(|a| a.module.clone()).collect();
        for m in &stored {
            if !rows.iter().any(|have| have.name == m.name) {
                rows.push(m.clone());
            }
        }
        rows.sort_by(|a, b| (&a.title, &a.name).cmp(&(&b.title, &b.name)));
        let active = self.recipe.modules.iter().any(|a| a.on);
        ui.add_space(SPACE_MD);
        let header = egui::CollapsingHeader::new(section_title(tr(lang, "Plug-ins"), active)).id_salt("sec_plugins").default_open(false);
        card_fold(ui, header, |ui| {
            explainer(ui, tr(lang, "Rendered here and in every export from this app; Lightroom's sidecar cannot carry it."));
            for m in &rows {
                changed |= self.plugin_row(ui, m, stored.iter().find(|s| s.name == m.name));
                if self.recipe.modules.iter().any(|a| a.on && a.module.name == m.name) {
                    ui.indent(("plugin", &m.name), |ui| changed |= self.plugin_controls(ui, &m.name));
                }
            }
        });
        changed
    }
}

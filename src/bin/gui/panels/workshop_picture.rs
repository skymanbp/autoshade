//! The Workshop's PICTURE lines (phase 2, lane G, 2026-11-28; spec-phase2.md
//! decision 3): a picture the program shows in the chat — a measure's map —
//! drawn at the chat's width under its caption, and on a click shown large
//! over the canvas until a second click or Esc. The large view is a layer
//! over the canvas: the photo, its develop and its cards are not touched.

use std::sync::Arc;

use crate::panels::workshop::Line;
use crate::*;

/// A picture line of the chat: its pixels, its caption in the app's
/// language, and an id its texture is kept under.
#[derive(Clone)]
pub(crate) struct ChatPicture {
    pub(crate) id: u64,
    pub(crate) image: Arc<egui::ColorImage>,
    pub(crate) caption: String,
}

impl PartialEq for ChatPicture {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.caption == other.caption
    }
}

impl std::fmt::Debug for ChatPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ChatPicture({}, {:?}, {:?})", self.id, self.image.size, self.caption)
    }
}

impl AutoShadeApp {
    /// The frame's context, kept for the large picture (drawn after the side
    /// panels, where the canvas's area is known).
    pub(crate) fn ws_pair_frame(&mut self, ctx: &egui::Context) {
        self.workshop_run.pair.ctx = Some(ctx.clone());
    }

    /// The chat picture the user opened, large over the canvas until a click
    /// on it or Esc closes it. It is a layer over the canvas: the photo, its
    /// develop and its cards are not touched.
    pub(crate) fn ws_picture_layer(&mut self) {
        #[cfg(test)]
        LARGE_LAID.with(|l| l.set(None));
        let Some(at) = self.workshop.view.shown else { return };
        let Some(Line::Picture(p)) = self.workshop.view.lines.get(at).cloned() else {
            self.workshop.view.shown = None;
            return;
        };
        let Some(ctx) = self.workshop_run.pair.ctx.clone().filter(|_| self.mode.shell().chat_panel) else { return };
        if ctx.input(|i| i.key_down(egui::Key::Escape)) {
            self.workshop.view.shown = None;
            return;
        }
        let rect = ctx.available_rect();
        let c = self.theme.colors();
        let (bed, weak) = (c.canvas_bed, ctx.style().visuals.weak_text_color());
        let hint = tr(self.lang, "Click the picture or press Esc to close it");
        let tex = texture(&ctx, &p);
        let clicked = egui::Area::new(egui::Id::new("workshop-picture-large"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(&ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(rect.size(), egui::Sense::click());
                ui.painter().rect_filled(r, 0.0, bed);
                let font = egui::TextStyle::Small.resolve(ui.style());
                let words = ui.painter().layout(format!("{}\n{hint}", p.caption), font, weak, (r.width() - 2.0 * SPACE_LG).max(24.0));
                let room = r.shrink(SPACE_LG);
                let room = egui::Rect::from_min_max(room.min, egui::pos2(room.max.x, room.max.y - words.size().y - SPACE_MD));
                let pic = fit(room, p.image.size);
                ui.painter().image(tex.id(), pic, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                ui.painter().galley(egui::pos2(r.center().x - words.size().x / 2.0, pic.bottom() + SPACE_MD), words, weak);
                #[cfg(test)]
                LARGE_LAID.with(|l| l.set(Some(pic)));
                resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
            })
            .inner;
        if clicked {
            self.workshop.view.shown = None;
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Where the large picture stood at this thread's latest frame.
    pub(crate) static LARGE_LAID: std::cell::Cell<Option<egui::Rect>> = const { std::cell::Cell::new(None) };
}

/// The largest rect of `size`'s aspect centred in `room`.
fn fit(room: egui::Rect, size: [usize; 2]) -> egui::Rect {
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let k = (room.width() / w).min(room.height() / h).max(0.0);
    egui::Rect::from_center_size(room.center(), egui::vec2(w * k, h * k))
}

/// The picture's texture, made once and kept under its id.
fn texture(ctx: &egui::Context, p: &ChatPicture) -> egui::TextureHandle {
    let id = egui::Id::new(("workshop-picture", p.id));
    if let Some(t) = ctx.data_mut(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let t = ctx.load_texture(format!("workshop-picture-{}", p.id), (*p.image).clone(), egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

/// A picture line in the chat: the picture at the list's width, its caption
/// under it, a ring while it is open large; its rect, and whether it was
/// clicked (which opens it large, or closes it).
pub(crate) fn picture_line(ui: &mut egui::Ui, lang: Lang, c: &ThemeColors, p: &ChatPicture, open: bool) -> (egui::Rect, bool) {
    let w = ui.available_width();
    let [pw, ph] = p.image.size;
    let pic_h = (w * ph.max(1) as f32 / pw.max(1) as f32).min(w * 1.5);
    let font = egui::TextStyle::Small.resolve(ui.style());
    let weak = ui.visuals().weak_text_color();
    let words = ui.painter().layout(p.caption.clone(), font, weak, w);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, pic_h + SPACE_SM + words.size().y), egui::Sense::click());
    let pic = egui::Rect::from_min_size(rect.min, egui::vec2(w, pic_h));
    let tex = texture(ui.ctx(), p);
    ui.painter().image(tex.id(), pic, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    let ring = if open { egui::Stroke::new(2.0, c.accent_fill) } else { egui::Stroke::new(1.0, c.card_stroke) };
    ui.painter().rect_stroke(pic, RADIUS_SM, ring);
    ui.painter().galley(egui::pos2(rect.left(), pic.bottom() + SPACE_SM), words, weak);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if open {
        tr(lang, "Click to close the large picture")
    } else {
        tr(lang, "Click to see it large over the photo")
    });
    (rect, resp.clicked())
}

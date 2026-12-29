//! The strip of a plug-in's band (`autoshade::custom::Band`): hues or
//! brightness, with an edge at each side to drag, the middle to move the whole
//! band, and a mark above each edge for how softly it ends there.

use crate::*;
use autoshade::custom::{Band, HUE_SOFT_MAX};

const MARKS_H: f32 = 11.0;
const BAR_H: f32 = 18.0;
/// How near an edge or a mark the pointer takes hold of it, px.
const REACH: f32 = 9.0;

/// What a drag holds, from the press to the release.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Grip {
    /// The soft end of the lower edge, or of the upper one.
    Soft(bool),
    /// The lower edge, or the upper one.
    Edge(bool),
    /// The band whole, held this far above its lower edge.
    Middle(f64),
}

fn span(band: &Band) -> f64 {
    if band.around { 360.0 } else { 100.0 }
}

/// How much of `x` is inside the band `v` (its four values), 0 to 1.
pub(crate) fn weight(band: &Band, v: &[f64], x: f64) -> f64 {
    if band.whole(v) {
        return 1.0;
    }
    let [a, b, c, d] = [v[band.at], v[band.at + 1], v[band.at + 2], v[band.at + 3]];
    let past = |from: f64, to: f64| if band.around { Band::sweep(from, to) } else { to - from };
    let (x, full, up, end) = (past(a, x), past(a, b), past(a, c), past(a, d));
    if x < 0.0 || x > end {
        0.0
    } else if x < full {
        x / full
    } else if x <= up {
        1.0
    } else {
        (end - x) / (end - up)
    }
}

/// What a press at `x` takes hold of: on the marks' line a mark, on the bar an
/// edge when it is near, else the band under it, else the nearer edge.
pub(crate) fn grip_at(band: &Band, v: &[f64], x: f64, reach: f64, on_marks: bool) -> Grip {
    let v4 = &v[band.at..band.at + 4];
    let far = |to: f64| {
        let d = (x - to).abs();
        if band.around { d.min(360.0 - d) } else { d }
    };
    if on_marks {
        return Grip::Soft(far(v4[3]) < far(v4[0]));
    }
    // The whole circle's two edges stand on one hue: the side says which.
    let upper = if band.whole(v) { x > 180.0 } else { far(v4[2]) < far(v4[1]) || (v4[1] == v4[2] && x > v4[2]) };
    let near = far(v4[if upper { 2 } else { 1 }]) <= reach;
    let inside = if band.around { band.whole(v) || Band::sweep(v4[1], x) <= Band::sweep(v4[1], v4[2]) } else { (v4[1]..=v4[2]).contains(&x) };
    if inside && !near {
        Grip::Middle(if band.around { Band::sweep(v4[1], x) } else { x - v4[1] })
    } else {
        Grip::Edge(upper)
    }
}

/// Move what `grip` holds to `x`.
pub(crate) fn drag(band: &Band, v: &mut [f64], grip: Grip, x: f64) {
    let x = x.round();
    let at = band.at;
    let [a, b, c, d] = [v[at], v[at + 1], v[at + 2], v[at + 3]];
    let (low, high) = if band.whole(v) {
        (0.0, 0.0)
    } else if band.around {
        (Band::sweep(a, b), Band::sweep(c, d))
    } else {
        (b - a, d - c)
    };
    let hi = span(band);
    let (mut b, mut c, mut low, mut high) = (b, c, low, high);
    match grip {
        // Around the hues the distance is the shorter way, so a mark dragged
        // past its edge is a hard edge, not a soft one all the way round.
        Grip::Soft(upper) => {
            let out = if upper { x - c } else { b - x };
            let out = if band.around { (out + 180.0).rem_euclid(360.0) - 180.0 } else { out };
            let out = out.clamp(0.0, if band.around { HUE_SOFT_MAX } else { hi });
            *(if upper { &mut high } else { &mut low }) = out;
        }
        // An edge stops at the other one, on the side it is on.
        Grip::Edge(false) => b = if b > c { x.max(c + 1.0).min(hi) } else { x.min(c) },
        Grip::Edge(true) => c = if b > c { x.min(b - 1.0).max(0.0) } else { x.max(b) },
        Grip::Middle(_) if band.whole(v) => return,
        Grip::Middle(held) if band.around => {
            let wide = Band::sweep(b, c);
            b = (x - held).round().rem_euclid(360.0);
            c = (b + wide).rem_euclid(360.0);
        }
        Grip::Middle(held) => {
            let wide = c - b;
            b = (x - held).round().clamp(0.0, hi - wide);
            c = b + wide;
        }
    }
    let wrap = |x: f64| if band.around { x.rem_euclid(360.0) } else { x.clamp(0.0, hi) };
    v[at..at + 4].copy_from_slice(&[wrap(b - low), b, c, wrap(c + high)]);
    band.settle(v);
}

/// The band around a hue taken from the photo.
pub(crate) fn around_hue(band: &Band, v: &mut [f64], hue: f64) {
    let h = hue.round();
    v[band.at..band.at + 4].copy_from_slice(&[h - 35.0, h - 20.0, h + 20.0, h + 35.0].map(|x| x.rem_euclid(360.0)));
}

/// Draw the strip and take the pointer: `true` when it changed `v`. `reset` is
/// the band a double-click goes back to.
pub(crate) fn band_strip(ui: &mut egui::Ui, lang: Lang, title: &str, band: &Band, v: &mut [f64], reset: [f64; 4], width: f32) -> bool {
    let before = v.to_vec();
    let small = egui::TextStyle::Small.resolve(ui.style());
    let text_h = ui.text_style_height(&egui::TextStyle::Small);
    let size = egui::vec2(width, MARKS_H + BAR_H + 2.0 + text_h);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let hint = tr(lang, "Drag an edge, or the middle to move it all; the marks above make each edge softer · double-click resets");
    let resp = resp.on_hover_text(format!("{title}\n{hint}"));
    let bar = egui::Rect::from_min_max(rect.left_top() + egui::vec2(4.0, MARKS_H), egui::pos2(rect.right() - 4.0, rect.top() + MARKS_H + BAR_H));
    let hi = span(band);
    let to_v = |x: f32| f64::from(((x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0)) * hi;
    let to_x = |v: f64| bar.left() + bar.width() * (v / hi) as f32;
    if resp.double_clicked() {
        v[band.at..band.at + 4].copy_from_slice(&reset);
    } else if resp.dragged() {
        // Held from where it was PRESSED: the pointer has moved on by the time
        // the press is known to be a drag.
        if resp.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            let grip = grip_at(band, v, to_v(p.x), f64::from(REACH / bar.width().max(1.0)) * hi, p.y < bar.top());
            ui.data_mut(|d| d.insert_temp(resp.id, grip));
        }
        if let (Some(p), Some(grip)) = (resp.interact_pointer_pos(), ui.data(|d| d.get_temp::<Grip>(resp.id))) {
            drag(band, v, grip, to_v(p.x));
        }
    }

    let painter = ui.painter();
    let dim = ui.visuals().extreme_bg_color;
    let steps = (bar.width() / 2.0).ceil().max(1.0) as u32;
    let mut mesh = egui::Mesh::default();
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let at = f64::from(t) * hi;
        let full = if band.around { crate::panels::plugins::hue_colour(at as f32) } else { egui::Color32::from_gray((t * 255.0).round() as u8) };
        let colour = dim.lerp_to_gamma(full, 0.22 + 0.78 * weight(band, v, at) as f32);
        let x = egui::lerp(bar.x_range(), t);
        mesh.colored_vertex(egui::pos2(x, bar.top()), colour);
        mesh.colored_vertex(egui::pos2(x, bar.bottom()), colour);
        if i > 0 {
            let k = i * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    let [a, b, c, d] = [v[band.at], v[band.at + 1], v[band.at + 2], v[band.at + 3]];
    let white = egui::Stroke::new(1.5, egui::Color32::WHITE);
    let dark = egui::Stroke::new(3.0, egui::Color32::from_black_alpha(130));
    let parts = if b > c { vec![(b, hi), (0.0, c)] } else { vec![(b, c)] };
    for stroke in [dark, white] {
        for (from, to) in &parts {
            painter.rect_stroke(egui::Rect::from_x_y_ranges(to_x(*from)..=to_x(*to), bar.y_range()), RADIUS_SM, stroke);
        }
    }
    let edge = ui.visuals().widgets.inactive.text_color();
    for x in [to_x(b), to_x(c)] {
        let r = egui::Rect::from_center_size(egui::pos2(x, bar.center().y), egui::vec2(5.0, BAR_H - 4.0));
        painter.rect(r, 2.0, egui::Color32::WHITE, egui::Stroke::new(1.0, egui::Color32::from_black_alpha(130)));
    }
    for x in [to_x(a), to_x(d)] {
        let (top, tip) = (rect.top() + 1.0, bar.top() - 1.0);
        let shape = [(-4.0, top), (4.0, top), (4.0, tip - 4.0), (0.0, tip), (-4.0, tip - 4.0)].map(|(dx, y)| egui::pos2(x + dx, y));
        painter.add(egui::Shape::convex_polygon(shape.to_vec(), edge, egui::Stroke::NONE));
    }
    if !band.whole(v) {
        let middle = if band.around { (b + Band::sweep(b, c) / 2.0).rem_euclid(360.0) } else { (b + c) / 2.0 };
        let at = egui::pos2(to_x(middle), bar.center().y);
        painter.circle_stroke(at, 3.5, egui::Stroke::new(3.0, egui::Color32::from_black_alpha(130)));
        painter.circle_stroke(at, 3.5, white);
    }
    let words = bar.bottom() + 2.0;
    let n = |x: f64| format!("{x:.0}");
    painter.text(egui::pos2(bar.left(), words), egui::Align2::LEFT_TOP, format!("{}/{}", n(a), n(b)), small.clone(), edge);
    painter.text(egui::pos2(bar.right(), words), egui::Align2::RIGHT_TOP, format!("{}/{}", n(c), n(d)), small, edge);
    v != &before[..]
}

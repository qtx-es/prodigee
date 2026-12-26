use eframe::egui::*;
use prodigee_core::catalog::{Param, Scale};
use std::f32::consts::PI;

pub const INK: Color32 = Color32::from_rgb(232, 230, 222);
pub const DIM: Color32 = Color32::from_rgb(160, 158, 150);
pub const LIT: Color32 = Color32::from_rgb(255, 176, 46);
pub const PIT: Color32 = Color32::from_rgb(24, 25, 27);

pub fn shade(c: Color32, k: f32) -> Color32 {
    let f = |x: u8| (x as f32 * k).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

pub fn text(ui: &Ui, pos: Pos2, align: Align2, text: impl ToString, size: f32, color: Color32) {
    ui.painter().text(pos, align, text, FontId::proportional(size), color);
}

/// Returns the new value while it is turned.
pub fn knob(ui: &mut Ui, cell: Rect, id: Id, name: &str, p: &Param, value: f32) -> Option<f32> {
    let center = pos2(cell.center().x, cell.top() + 19.0);
    let r = ui.interact(cell, id, Sense::click_and_drag());
    let mut new = None;
    if r.double_clicked() {
        new = Some(p.default);
    } else if r.dragged() {
        let fine = if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 };
        let delta = r.drag_delta();
        if delta != Vec2::ZERO {
            new = Some(p.from_knob(p.to_knob(value) + (delta.x - delta.y) * fine / 180.0));
        }
    }
    let shown = new.unwrap_or(value);
    r.widget_info(|| WidgetInfo::slider(true, shown as f64, name));

    let hot = r.hovered() || r.dragged();
    let at = p.to_knob(shown).clamp(0.0, 1.0);
    let angle = |k: f32| (0.75 + 1.5 * k) * PI;
    let point = |k: f32, radius: f32| center + Vec2::angled(angle(k)) * radius;
    let arc = |from: f32, to: f32| -> Vec<Pos2> { (0..=24).map(|i| point(from + (to - from) * i as f32 / 24.0, 16.0)).collect() };
    let painter = ui.painter();
    painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(2.5, PIT)));
    let zero = if p.min < 0.0 && p.max > 0.0 && p.scale == Scale::Linear && p.unit != "dB" { p.to_knob(0.0) } else { 0.0 };
    painter.add(Shape::line(arc(zero, at), Stroke::new(2.5, LIT)));
    painter.circle_filled(center + vec2(0.0, 1.5), 12.5, Color32::from_black_alpha(90));
    painter.circle_filled(center, 12.0, Color32::from_gray(if hot { 66 } else { 52 }));
    painter.circle_stroke(center, 12.0, Stroke::new(1.0, Color32::from_gray(96)));
    painter.line_segment([point(at, 4.0), point(at, 11.0)], Stroke::new(2.0, INK));
    let label = pos2(cell.center().x, cell.top() + 38.0);
    if hot {
        text(ui, label, Align2::CENTER_TOP, p.show(shown), 10.0, LIT);
    } else {
        text(ui, label, Align2::CENTER_TOP, p.label, 10.0, INK);
    }
    if r.hovered() && !r.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    (new != Some(value)).then_some(new).flatten()
}

/// A little screen with the name of what is chosen; it opens a list.
pub fn selector(ui: &mut Ui, cell: Rect, id: Id, name: &str, p: &Param, value: f32) -> Option<f32> {
    let Scale::Choice(names) = p.scale else { return None };
    let at = (value as usize).min(names.len() - 1);
    let screen = Rect::from_center_size(pos2(cell.center().x, cell.top() + 19.0), vec2(cell.width() - 6.0, 18.0));
    let r = ui.interact(screen, id, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{name}: {}", names[at])));
    let switch = names == ["off", "on"];
    let on = switch && at == 1;
    ui.painter().rect_filled(screen, 3.0, if on { LIT } else { PIT });
    ui.painter().rect_stroke(screen, 3.0, Stroke::new(1.0, if r.hovered() { LIT } else { Color32::from_gray(80) }), StrokeKind::Inside);
    let color = if on { PIT } else { LIT };
    ui.painter().with_clip_rect(screen).text(screen.center(), Align2::CENTER_CENTER, names[at], FontId::proportional(10.0), color);
    text(ui, pos2(cell.center().x, cell.top() + 38.0), Align2::CENTER_TOP, p.label, 10.0, INK);

    let mut new = None;
    if names.len() == 2 {
        if r.clicked() {
            new = Some(1.0 - at as f32);
        }
    } else {
        Popup::menu(&r).show(|ui| {
            for (i, name) in names.iter().enumerate() {
                if ui.selectable_label(i == at, *name).clicked() {
                    new = Some(i as f32);
                }
            }
        });
    }
    new
}

/// From green to red, with the level in decibels.
pub fn meter(ui: &Ui, rect: Rect, level: f32) {
    let db = 20.0 * level.max(1e-5).log10();
    let lit = ((db + 48.0) / 48.0).clamp(0.0, 1.0);
    let n = (rect.width() / 5.0) as usize;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let color = if k > 0.94 { Color32::from_rgb(240, 70, 50) } else if k > 0.75 { LIT } else { Color32::from_rgb(90, 200, 90) };
        let led = Rect::from_min_size(rect.min + vec2(i as f32 * 5.0, 0.0), vec2(4.0, rect.height()));
        ui.painter().rect_filled(led, 1.0, if k < lit { color } else { shade(color, 0.18) });
    }
}

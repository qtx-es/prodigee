use eframe::egui::*;
use prodigee_core::catalog::{Param, Scale};
use std::f32::consts::PI;

pub const INK: Color32 = Color32::from_rgb(232, 230, 222);
pub const DIM: Color32 = Color32::from_rgb(160, 158, 150);
pub const LIT: Color32 = Color32::from_rgb(255, 176, 46);
/// The cap of a knob, when it has no reason to be of another color.
pub const CAP: Color32 = Color32::from_rgb(52, 52, 52);
pub const PIT: Color32 = Color32::from_rgb(24, 25, 27);

pub fn shade(c: Color32, k: f32) -> Color32 {
    let f = |x: u8| (x as f32 * k).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

pub fn text(ui: &Ui, pos: Pos2, align: Align2, text: impl ToString, size: f32, color: Color32) {
    ui.painter().text(pos, align, text, FontId::proportional(size), color);
}

/// The name under a knob, cut if it does not fit.
fn label(ui: &Ui, cell: Rect, y: f32, name: &str) {
    let mut job = epaint::text::LayoutJob::simple_singleline(name.into(), FontId::proportional(10.0), INK);
    job.wrap = epaint::text::TextWrapping::truncate_at_width(cell.width() + 6.0);
    let lines = ui.painter().layout_job(job);
    ui.painter().galley(pos2(cell.center().x - lines.size().x / 2.0, y), lines, INK);
}

/// Returns the new value while it is turned. Its size is that of the cell.
pub fn knob(ui: &mut Ui, cell: Rect, id: Id, name: &str, p: &Param, value: f32, cap: Color32) -> Option<f32> {
    let k = (cell.height() / 54.0).min(1.0);
    let center = pos2(cell.center().x, cell.top() + 19.0 * k);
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
    let point = |at: f32, radius: f32| center + Vec2::angled(angle(at)) * radius * k;
    let arc = |from: f32, to: f32| -> Vec<Pos2> { (0..=24).map(|i| point(from + (to - from) * i as f32 / 24.0, 16.0)).collect() };
    let painter = ui.painter();
    painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(2.5, PIT)));
    let zero = if p.min < 0.0 && p.max > 0.0 && p.scale == Scale::Linear && p.unit != "dB" { p.to_knob(0.0) } else { 0.0 };
    painter.add(Shape::line(arc(zero, at), Stroke::new(2.5, LIT)));
    painter.circle_filled(center + vec2(0.0, 1.5), 12.5 * k, Color32::from_black_alpha(90));
    painter.circle_filled(center, 12.0 * k, if hot { shade(cap, 1.3) } else { cap });
    painter.circle_stroke(center, 12.0 * k, Stroke::new(1.0, Color32::from_gray(96)));
    painter.line_segment([point(at, 4.0), point(at, 11.0)], Stroke::new(2.0, INK));
    let y = cell.top() + 38.0 * k;
    if hot {
        text(ui, pos2(cell.center().x, y), Align2::CENTER_TOP, p.show(shown), 10.0, LIT);
    } else {
        label(ui, cell, y, p.label);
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
    label(ui, cell, cell.top() + 38.0, p.label);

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

/// A button with its name, lit when it is on. Of more than two options, it
/// shows the chosen one and opens a list.
pub fn small_switch(ui: &mut Ui, rect: Rect, id: Id, name: &str, p: &Param, value: f32, color: Color32) -> Option<f32> {
    let Scale::Choice(names) = p.scale else { return None };
    let at = (value as usize).min(names.len() - 1);
    let r = ui.interact(rect, id, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}: {}", names[at])));
    let two = names.len() == 2;
    let on = two && at == 1;
    ui.painter().rect_filled(rect, 3.0, if on { color } else { PIT });
    ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, if r.hovered() { LIT } else { Color32::from_gray(80) }), StrokeKind::Inside);
    let shown = if names[0] == "off" || names[0] == "normal" && names[1] == "inverted" { p.label } else { names[at] };
    ui.painter().with_clip_rect(rect).text(rect.center(), Align2::CENTER_CENTER, shown, FontId::proportional(10.0), if on { PIT } else { INK });
    if two {
        return r.clicked().then_some(1.0 - at as f32);
    }
    let mut new = None;
    Popup::menu(&r.on_hover_text(p.label)).show(|ui| {
        for (i, name) in names.iter().enumerate() {
            if ui.selectable_label(i == at, *name).clicked() {
                new = Some(i as f32);
            }
        }
    });
    new
}

/// More travel near 0 dB, where it matters.
const TAPER: f32 = 1.9;

pub fn fader(ui: &mut Ui, rect: Rect, id: Id, name: &str, p: &Param, value: f32) -> Option<f32> {
    let track = rect.shrink2(vec2(0.0, 12.0));
    let r = ui.interact(rect, id, Sense::click_and_drag());
    let y_of = |v: f32| track.bottom() - p.to_knob(v).clamp(0.0, 1.0).powf(TAPER) * track.height();
    let mut new = None;
    if r.double_clicked() {
        new = Some(p.default);
    } else if r.dragged() {
        let fine = if ui.input(|i| i.modifiers.shift) { 0.1 } else { 1.0 };
        let dy = r.drag_delta().y * fine;
        if dy != 0.0 {
            let at = (p.to_knob(value).powf(TAPER) - dy / track.height()).clamp(0.0, 1.0);
            new = Some(p.from_knob(at.powf(1.0 / TAPER)));
        }
    }
    let shown = new.unwrap_or(value);
    r.widget_info(|| WidgetInfo::slider(true, shown as f64, name));
    let x = rect.right() - 13.0;
    for mark in [12.0, 6.0, 0.0, -6.0, -12.0, -20.0, -40.0] {
        if mark <= p.max {
            let y = y_of(mark);
            ui.painter().hline(x - 11.0..=x + 11.0, y, Stroke::new(1.0, Color32::from_gray(if mark == 0.0 { 150 } else { 85 })));
            text(ui, pos2(x - 13.0, y), Align2::RIGHT_CENTER, format!("{}", mark.abs()), 8.0, DIM);
        }
    }
    ui.painter().vline(x, track.y_range(), Stroke::new(4.0, PIT));
    let cap = Rect::from_center_size(pos2(x, y_of(shown)), vec2(20.0, 26.0));
    ui.painter().rect_filled(cap.translate(vec2(0.0, 3.0)), 3.0, Color32::from_black_alpha(110));
    ui.painter().rect_filled(cap, 3.0, Color32::from_gray(if r.hovered() || r.dragged() { 215 } else { 190 }));
    for dy in [-9.0, -6.0, 6.0, 9.0] {
        ui.painter().hline(cap.x_range(), cap.center().y + dy, Stroke::new(1.0, Color32::from_gray(140)));
    }
    ui.painter().hline(cap.x_range(), cap.center().y, Stroke::new(2.0, Color32::from_gray(30)));
    if r.hovered() || r.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    (new != Some(value)).then_some(new).flatten()
}

/// The same as `meter`, standing up.
pub fn tall_meter(ui: &Ui, rect: Rect, level: f32) {
    let db = 20.0 * level.max(1e-5).log10();
    let lit = ((db + 48.0) / 48.0).clamp(0.0, 1.0);
    let n = (rect.height() / 4.0) as usize;
    for i in 0..n {
        let k = i as f32 / n as f32;
        let color = if k > 0.94 { Color32::from_rgb(240, 70, 50) } else if k > 0.75 { LIT } else { Color32::from_rgb(90, 200, 90) };
        let led = Rect::from_min_size(pos2(rect.left(), rect.bottom() - (i + 1) as f32 * 4.0), vec2(rect.width(), 3.0));
        ui.painter().rect_filled(led, 0.0, if k < lit { color } else { shade(color, 0.18) });
    }
}

/// From the top, how many decibels are being taken away.
pub fn reduction(ui: &Ui, rect: Rect, db: f32) {
    let n = (rect.height() / 4.0) as usize;
    for i in 0..n {
        let led = Rect::from_min_size(pos2(rect.left(), rect.top() + i as f32 * 4.0), vec2(rect.width(), 3.0));
        ui.painter().rect_filled(led, 0.0, if db > i as f32 * 20.0 / n as f32 + 0.3 { Color32::from_rgb(230, 190, 70) } else { Color32::from_rgb(44, 38, 20) });
    }
}

/// The name of a key, with its cents.
pub fn note_name(pitch: f32) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let n = pitch.round() as i32;
    let cents = ((pitch - n as f32) * 100.0).round();
    format!("{}{}{}", NAMES[n.rem_euclid(12) as usize], n.div_euclid(12) - 1, if cents == 0.0 { String::new() } else { format!(" {cents:+} cents") })
}

/// A name for those that read the screen aloud.
pub fn called(r: Response, name: &str) -> Response {
    r.widget_info(|| WidgetInfo::labeled(Role::SpinButton, true, name));
    r
}

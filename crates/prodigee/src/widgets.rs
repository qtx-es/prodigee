use crate::dress;
use crate::hue;
use crate::look;
use crate::picture;
use eframe::egui::*;
use prodigee_core::catalog::{Param, Scale};
use std::f32::consts::PI;


pub fn shade(c: Color32, k: f32) -> Color32 {
    let f = |x: u8| (x as f32 * k).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

pub fn text(ui: &Ui, pos: Pos2, align: Align2, text: impl ToString, size: f32, color: Color32) {
    ui.painter().text(pos, align, text, FontId::proportional(size), color);
}

/// A word in a small place: smaller if it does not fit.
fn fitted(ui: &Ui, rect: Rect, word: &str, color: Color32) {
    let words = |size: f32| ui.painter().layout_no_wrap(word.into(), FontId::proportional(size), color);
    let whole = words(10.5);
    let k = (rect.width() - 5.0) / whole.size().x;
    let words = if k < 1.0 { words((10.5 * k).max(8.0)) } else { whole };
    ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).galley(rect.center() - words.size() / 2.0, words, color);
}

/// The name under a knob, cut if it does not fit.
fn label(ui: &Ui, cell: Rect, y: f32, name: &str, wide: f32) {
    let color = hue::dress().map_or(hue::rgb(214, 214, 212), |d| dress::printed(d.plate));
    let mut job = epaint::text::LayoutJob::simple_singleline(name.into(), FontId::proportional(10.5), color);
    job.wrap = epaint::text::TextWrapping::truncate_at_width(wide);
    let lines = ui.painter().layout_job(job);
    ui.painter().galley(pos2(cell.center().x - lines.size().x / 2.0, y), lines, hue::ink());
}

/// Returns the new value while it is turned. Its size is that of the cell.
pub fn knob(ui: &mut Ui, cell: Rect, id: Id, name: &str, p: &Param, value: f32, cap: Color32) -> Option<f32> {
    knob_as(ui, cell, id, name, p, value, cap, p.label, None)
}

/// A knob with another name under it, and something to say of it beside the pointer.
#[allow(clippy::too_many_arguments)]
pub fn knob_as(ui: &mut Ui, cell: Rect, id: Id, name: &str, p: &Param, value: f32, cap: Color32, under: &str, about: Option<&str>) -> Option<f32> {
    let k = (cell.height() / 54.0).min(1.0);
    let (new, shown, hot) = dial(ui, cell, pos2(cell.center().x, cell.top() + 19.0 * k), k, id, name, p, value, cap);
    let y = cell.top() + 38.0 * k;
    if let Some(r) = hot {
        text(ui, pos2(cell.center().x, y), Align2::CENTER_TOP, p.show(shown), 10.5, hue::dress().map_or(hue::lit(), |d| dress::printed(d.plate)));
        if let Some(about) = about {
            r.show_tooltip_text(about);
        }
    } else {
        // names of things, one beside the other, do not touch
        label(ui, cell, y, under, cell.width() + if about.is_some() { -3.0 } else { 6.0 });
    }
    new
}

/// A small one, for a row where the names are above. It says how much beside the pointer.
pub fn bare_knob(ui: &mut Ui, cell: Rect, id: Id, name: &str, p: &Param, value: f32, cap: Color32) -> Option<f32> {
    let k = (cell.width().min(cell.height()) / 36.0).min(1.0);
    let (new, shown, hot) = dial(ui, cell, cell.center(), k, id, name, p, value, cap);
    if let Some(r) = hot {
        r.show_tooltip_text(format!("{} {}", p.label, p.show(shown)));
    }
    new
}

/// What is turned: the new value, the one that is seen, and the mouse if it is there.
#[allow(clippy::too_many_arguments)]
fn dial(ui: &mut Ui, cell: Rect, center: Pos2, k: f32, id: Id, name: &str, p: &Param, value: f32, cap: Color32) -> (Option<f32>, f32, Option<Response>) {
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
    let arc = |from: f32, to: f32| -> Vec<Pos2> { (0..=32).map(|i| point(from + (to - from) * i as f32 / 32.0, 16.0)).collect() };
    let painter = ui.painter();
    if hue::machine() {
        dress::knob(painter, center, k, at, middle(p), hot, (cap != hue::cap()).then_some(cap));
        if r.hovered() && !r.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        return ((new != Some(value)).then_some(new).flatten(), shown, hot.then_some(r));
    }
    if hue::light() {
        // a ring that is lit up to where it is; those with a color of their own, with it
        let own = if cap == hue::cap() { hue::lit() } else { cap };
        painter.circle(center, 10.6 * k, if hot { hue::raised() } else { hue::cap() }, Stroke::new(1.0, hue::veil(if hot { 60 } else { 18 })));
        painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(1.2 * k, hue::veil(36))));
        let zero = middle(p);
        if (at - zero).abs() > 0.004 {
            look::beam(painter, arc(zero, at), 1.9 * k, own);
        }
        painter.line_segment([point(at, 5.4), point(at, 9.4)], Stroke::new(1.8 * k, hue::ink()));
        if r.hovered() && !r.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        return ((new != Some(value)).then_some(new).flatten(), shown, hot.then_some(r));
    }
    painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(3.0 * k, Color32::from_black_alpha(130))));
    let zero = middle(p);
    if (at - zero).abs() > 0.004 {
        painter.add(Shape::line(arc(zero, at), Stroke::new(3.0 * k, if hot { shade(hue::lit(), 1.15) } else { hue::lit() })));
    }
    // the light comes from above
    painter.circle_filled(center + vec2(0.0, 2.0 * k), 12.0 * k, Color32::from_black_alpha(100));
    painter.circle_filled(center, 11.8 * k, shade(cap, if hot { 1.6 } else { 1.35 }));
    painter.circle_filled(center + vec2(0.0, 0.7 * k), 11.0 * k, if hot { shade(cap, 1.2) } else { cap });
    painter.line_segment([point(at, 4.5), point(at, 10.5)], Stroke::new(2.2 * k, hue::bright()));
    if r.hovered() && !r.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    ((new != Some(value)).then_some(new).flatten(), shown, hot.then_some(r))
}

/// Where the arc of a knob starts: in the middle, if it goes to both sides.
fn middle(p: &Param) -> f32 {
    if p.min < 0.0 && p.max > 0.0 && p.scale == Scale::Linear && p.unit != "dB" { p.to_knob(0.0) } else { 0.0 }
}

/// How round a small screen is.
pub fn round() -> f32 {
    if hue::light() { 9.0 } else { 4.0 }
}

/// A switch that slides, lit when it is on.
fn slide(ui: &Ui, center: Pos2, on: bool, hot: bool) {
    if hue::light() {
        let track = Rect::from_center_size(center, vec2(28.0, 14.0));
        ui.painter().rect(track, 7.0, if on { hue::glow() } else { hue::pit() }, Stroke::new(1.0, if on || hot { hue::lit() } else { hue::veil(46) }), StrokeKind::Inside);
        let at = pos2(if on { track.right() - 7.0 } else { track.left() + 7.0 }, center.y);
        if on {
            ui.painter().circle_filled(at, 7.5, hue::halo().gamma_multiply(0.3));
        }
        ui.painter().circle_filled(at, 3.4, if on { hue::lit() } else { hue::faint() });
        return;
    }
    if hue::machine() {
        // a lever in its slot, with a lamp behind
        let slot = Rect::from_center_size(center, vec2(32.0, 13.0));
        ui.painter().rect(slot, 6.5, if on { hue::lit() } else { hue::deep() }, Stroke::new(1.5, hue::hex(if hot { 0xFFF8EA } else { 0x8F887B })), StrokeKind::Outside);
        let at = pos2(if on { slot.right() - 6.5 } else { slot.left() + 6.5 }, center.y);
        ui.painter().circle_filled(at + vec2(0.0, 1.5), 7.6, Color32::from_black_alpha(110));
        dress::turned(ui.painter(), at, 7.0);
        return;
    }
    let track = Rect::from_center_size(center, vec2(32.0, 16.0));
    ui.painter().rect(track, 8.0, if on { hue::lit() } else { hue::pit() }, Stroke::new(1.0, if hot { hue::lit() } else { hue::veil(34) }), StrokeKind::Inside);
    let at = pos2(if on { track.right() - 8.0 } else { track.left() + 8.0 }, center.y);
    ui.painter().circle_filled(at, 5.2, if on { hue::pit() } else { hue::gray(150) });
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
    if !switch {
        ui.painter().rect_filled(screen, round(), hue::pit());
        ui.painter().rect_stroke(screen, round(), Stroke::new(1.0, if r.hovered() { hue::lit() } else { hue::veil(28) }), StrokeKind::Inside);
    }
    if switch {
        slide(ui, screen.center(), on, r.hovered());
    } else {
        // a wave is known sooner by its shape
        let sign = Rect::from_center_size(screen.left_center() + vec2(13.0, 0.0), vec2(13.0, 8.0));
        let drawn = screen.width() > 58.0 && names.iter().any(|n| ["sine", "saw"].contains(n)) && picture::wave(ui, sign, names[at], hue::lit());
        let open = names.len() > 2 && screen.width() > 50.0;
        if open {
            look::icon(ui.painter(), Rect::from_center_size(screen.right_center() - vec2(8.0, 0.0), Vec2::splat(9.0)), look::Icon::Down, if r.hovered() { hue::lit() } else { hue::faint() });
        }
        fitted(ui, screen.with_min_x(screen.left() + if drawn { 22.0 } else { 0.0 }).with_max_x(screen.right() - if open { 13.0 } else { 0.0 }), names[at], hue::lit());
    }
    label(ui, cell, cell.top() + 38.0, p.label, cell.width() + 6.0);

    let mut new = None;
    if names.len() == 2 {
        if r.clicked() {
            new = Some(1.0 - at as f32);
        }
    } else {
        Popup::menu(&r).show(|ui| {
            for (i, name) in names.iter().enumerate() {
                // its shape beside it, if it is a wave
                let r = ui.add(Button::selectable(i == at, *name).min_size(vec2(118.0, 22.0)));
                _ = names.iter().any(|n| ["sine", "saw"].contains(n)) && picture::wave(ui, Rect::from_center_size(r.rect.right_center() - vec2(18.0, 0.0), vec2(16.0, 9.0)), name, if i == at { hue::lit() } else { hue::dim() });
                if r.clicked() {
                    new = Some(i as f32);
                }
            }
        });
    }
    new
}


/// How far a level goes in a meter, that starts at -48 dB.
fn reach(level: f32) -> f32 {
    ((20.0 * level.max(1e-5).log10() + 48.0) / 48.0).clamp(0.0, 1.0)
}

/// Where each color of a meter starts and ends.
fn zones() -> [(f32, f32, Color32); 3] {
    [(0.0, 0.75, hue::fine()), (0.75, 0.94, hue::warm()), (0.94, 1.0, hue::loud())]
}

/// From green to red, with the level in decibels.
pub fn meter(ui: &Ui, rect: Rect, level: f32) {
    let lit = reach(level);
    // a thread of light, or a bar
    let rect = if hue::light() { Rect::from_center_size(rect.center(), vec2(rect.width(), 2.0)) } else { rect };
    if hue::light() {
        ui.painter().rect_filled(rect, 1.0, hue::veil(26));
        if lit > 0.0 {
            ui.painter().rect_filled(rect.with_max_x(rect.left() + lit * rect.width()).expand(2.0), 3.0, hue::halo().gamma_multiply(0.28));
        }
    }
    ui.painter().rect_filled(rect, rect.height() / 2.0, Color32::from_black_alpha(140));
    for (from, to, color) in zones() {
        let place = |k: f32| rect.left() + k * rect.width();
        ui.painter().rect_filled(Rect::from_x_y_ranges(place(from)..=place(to) - 1.0, rect.y_range()), 1.5, color.gamma_multiply(0.14));
        if lit > from {
            ui.painter().rect_filled(Rect::from_x_y_ranges(place(from)..=place(lit.min(to)) - if lit > to { 1.0 } else { 0.0 }, rect.y_range()), 1.5, color);
        }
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
    let quiet = hue::light();
    ui.painter().rect_filled(rect, if quiet { 6.0 } else { 4.0 }, if on && quiet { look::mix(hue::pit(), color, 0.24) } else if on { color } else { hue::pit() });
    ui.painter().rect_stroke(rect, if quiet { 6.0 } else { 4.0 }, Stroke::new(1.0, if r.hovered() { hue::lit() } else if on && quiet { color } else { hue::veil(24) }), StrokeKind::Inside);
    let shown = if names[0] == "off" || names[0] == "normal" && names[1] == "inverted" { p.label } else { names[at] };
    fitted(ui, rect, shown, if on && quiet { look::mix(color, hue::bright(), 0.4) } else if on { hue::pit() } else { hue::ink() });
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
    let mut last = f32::INFINITY;
    // 0 dB always, and the others if there is room between them
    for mark in [0.0, 12.0, 6.0, -6.0, -12.0, -20.0, -40.0] {
        let y = y_of(mark);
        let far = |other: f32| (y - other).abs() > 9.0;
        if mark <= p.max && (mark == 0.0 || far(y_of(0.0)) && far(last)) {
            last = y;
            ui.painter().hline(x - 11.0..=x + 11.0, y, Stroke::new(1.0, hue::gray(if mark == 0.0 { 150 } else { 85 })));
            text(ui, pos2(x - 13.0, y), Align2::RIGHT_CENTER, format!("{}", mark.abs()), 9.0, hue::faint());
        }
    }
    ui.painter().rect_filled(Rect::from_x_y_ranges(x - 2.0..=x + 2.0, track.y_range()), 2.0, hue::deep());
    let cap = Rect::from_center_size(pos2(x, y_of(shown)), vec2(20.0, 28.0));
    let hot = r.hovered() || r.dragged();
    if hue::light() {
        // what it lets pass is lit, and its cap is a pane with a line
        look::beam(ui.painter(), vec![pos2(x, track.bottom()), pos2(x, cap.center().y)], 1.6, hue::lit());
        let cap = Rect::from_center_size(cap.center(), vec2(22.0, 16.0));
        ui.painter().rect(cap, 5.0, if hot { hue::hot() } else { hue::raised() }, Stroke::new(1.0, if hot { hue::lit() } else { hue::veil(70) }), StrokeKind::Inside);
        ui.painter().hline(cap.x_range().shrink(5.0), cap.center().y, Stroke::new(1.6, hue::bright()));
        if hot {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        return (new != Some(value)).then_some(new).flatten();
    }
    let light = |k: u8| hue::gray(if hot { k.saturating_add(18) } else { k });
    ui.painter().rect_filled(cap.translate(vec2(0.0, 3.0)), 4.0, Color32::from_black_alpha(120));
    ui.painter().rect_filled(cap, 4.0, light(150));
    ui.painter().rect_filled(cap.with_max_y(cap.center().y - 1.0).shrink2(vec2(1.0, 1.0)), 3.0, light(208));
    ui.painter().rect_filled(cap.with_min_y(cap.center().y + 1.0).shrink2(vec2(1.0, 1.0)), 3.0, light(176));
    ui.painter().hline(cap.x_range(), cap.center().y, Stroke::new(2.0, hue::gray(24)));
    if r.hovered() || r.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    (new != Some(value)).then_some(new).flatten()
}

/// The same as `meter`, standing up, with a line where it was the loudest.
pub fn tall_meter(ui: &Ui, rect: Rect, level: f32) {
    let lit = reach(level);
    let y = |k: f32| rect.bottom() - k * rect.height();
    for (from, to, color) in zones() {
        ui.painter().rect_filled(Rect::from_x_y_ranges(rect.x_range(), y(to) + 1.0..=y(from)), 1.0, color.gamma_multiply(0.13));
        if lit > from {
            ui.painter().rect_filled(Rect::from_x_y_ranges(rect.x_range(), y(lit.min(to)) + if lit > to { 1.0 } else { 0.0 }..=y(from)), 1.0, color);
        }
    }
    let key = Id::unique(("loudest", rect.left() as i32, rect.width() as i32));
    let (now, dt) = ui.input(|i| (i.time, i.stable_dt.min(0.1)));
    let (mut most, mut when) = ui.data(|d| d.get_temp::<(f32, f64)>(key)).unwrap_or((0.0, now));
    if lit >= most {
        (most, when) = (lit, now);
    } else if now - when > 1.2 {
        most = (most - 0.5 * dt).max(lit);
    }
    ui.data_mut(|d| d.insert_temp(key, (most, when)));
    if most > 0.01 {
        let color = zones().iter().rfind(|z| most > z.0).map_or(hue::fine(), |z| z.2);
        ui.painter().hline(rect.x_range(), y(most), Stroke::new(1.5, color));
    }
}

/// From the top, how many decibels are being taken away.
pub fn reduction(ui: &Ui, rect: Rect, db: f32) {
    let n = (rect.height() / 4.0) as usize;
    for i in 0..n {
        let led = Rect::from_min_size(pos2(rect.left(), rect.top() + i as f32 * 4.0), vec2(rect.width(), 3.0));
        ui.painter().rect_filled(led, 0.0, if db > i as f32 * 20.0 / n as f32 + 0.3 { hue::rgb(230, 190, 70) } else { hue::rgb(44, 38, 20) });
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

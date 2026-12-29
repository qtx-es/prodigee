//! The operators: who moves whom, in a table that is dragged, and the shape of
//! each one through its envelope.

use crate::hue;
use super::*;
use prodigee_core::modules::operators::{EACH, MATRIX, OPS};

fn moves() -> Color32 {
    hue::rgb(178, 132, 236)
}

pub fn show(s: &mut Screen) {
    let rect = s.rect.with_max_y(s.rect.bottom() - 2.0);
    let chosen = s.page.min(OPS - 1);
    let spec = s.module.spec();
    let side = rect.height() / (OPS + 1) as f32;
    let (table, right) = rect.split_left_right_at_x(rect.left() + 440.0);
    s.painter(rect).rect_filled(table, 3.0, hue::pit());
    let head = 74.0;
    let wide = (table.width() - head) / (OPS + 1) as f32;
    let cell = |row: usize, column: usize| Rect::from_min_size(pos2(table.left() + head + column as f32 * wide, table.top() + row as f32 * side), vec2(wide, side)).shrink(1.5);
    for to in 0..OPS {
        text(s.ui, cell(0, to).center(), Align2::CENTER_CENTER, format!("> {}", to + 1), 10.0, if to == chosen { hue::lit() } else { hue::dim() });
    }
    text(s.ui, cell(0, OPS).center(), Align2::CENTER_CENTER, "out", 10.0, hue::dim());
    for from in 0..OPS {
        let name = Rect::from_min_size(pos2(table.left(), table.top() + (from + 1) as f32 * side), vec2(head, side)).shrink(1.5);
        let r = s.handle(name.center(), name.size(), &format!("operator {}", from + 1));
        if r.clicked() {
            s.choose(from);
        }
        let at = from * EACH;
        let level = s.values[at + 5];
        let base = if from == chosen { shade(hue::full(), 0.8) } else { hue::gray(if r.hovered() { 66 } else { 46 }) };
        s.painter(table).rect_filled(name, 2.0, base);
        let pitch = if s.values[at + 3] > 0.5 { spec.params[at + 4].show(s.values[at + 4]) } else { format!("x {:.2}", s.values[at + 1]) };
        let ink = if from == chosen { hue::pit() } else if level > 0.0 { hue::ink() } else { hue::dim() };
        s.painter(name).text(name.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, from + 1, FontId::proportional(11.0), ink);
        s.painter(name).text(name.right_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER, pitch, FontId::proportional(9.0), ink);
        for to in 0..=OPS {
            // the way down, itself, or what is heard
            let (index, color) = match to {
                OPS => (at + 15, hue::lit()),
                _ if to < from => (MATRIX + from * (from - 1) / 2 + to, moves()),
                _ if to == from => (at + 13, hue::rgb(214, 108, 96)),
                _ => continue,
            };
            let cell = cell(from + 1, to);
            let param = &spec.params[index];
            let value = s.values[index];
            let r = s.handle(cell.center(), cell.size(), param.key);
            if r.double_clicked() {
                let op = s.set(param.key, param.default.min(0.0));
                s.actions.push(Action::Edit(format!("{} of {}", param.label, s.id), vec![op]));
            } else if let Some(by) = s.moved(&r) {
                let op = s.set(param.key, value + (by.x - by.y) / 120.0);
                s.drag(param.label, vec![op]);
            }
            let painter = s.painter(table);
            painter.rect_filled(cell, 2.0, hue::gray(if r.hovered() || r.dragged() { 56 } else { 36 }));
            if value > 0.0 {
                let color = if level > 0.0 { color } else { shade(color, 0.4) };
                painter.rect_filled(cell.with_max_x(cell.left() + cell.width() * value), 2.0, shade(color, 0.75));
                painter.text(cell.center(), Align2::CENTER_CENTER, format!("{:.0}", value * 100.0), FontId::proportional(9.0), hue::ink());
            }
            r.on_hover_text(match to {
                OPS => format!("How much of {} is heard", from + 1),
                _ if to == from => format!("{} moves itself", from + 1),
                _ => format!("{} moves {}", from + 1, to + 1),
            }).on_hover_cursor(CursorIcon::ResizeHorizontal);
        }
    }

    // the six envelopes, one over the other
    let area = right.with_min_x(right.left() + 6.0);
    s.painter(area).rect_filled(area, 3.0, hue::pit());
    let long = 4.0f32;
    let order: Vec<usize> = (0..OPS).filter(|n| *n != chosen).chain([chosen]).collect();
    let painter = s.painter(area);
    for n in order {
        let at = n * EACH;
        let get = |i: usize| s.values[at + i];
        if get(5) <= 0.0 && n != chosen {
            continue;
        }
        let points: Vec<Pos2> = (0..=160).map(|i| {
            let k = i as f32 / 160.0;
            // the short times have more room; the key goes up at two thirds
            let time = long * k * k;
            let up = long * 0.45;
            let level = |t: f32| {
                let t = t - if get(10) > 0.0011 { get(10) } else { 0.0 };
                if t < 0.0 { 0.0 } else if t < get(6) { t / get(6) } else { get(8) + (1.0 - get(8)) * (-4.0 * (t - get(6)) / get(7)).exp() }
            };
            let y = if time < up { level(time) } else { level(up) * (-4.0 * (time - up) / get(9)).exp() };
            pos2(area.left() + 4.0 + k * (area.width() - 8.0), area.bottom() - 6.0 - y * get(5) * (area.height() - 22.0))
        }).collect();
        let color = if n == chosen { hue::lit() } else if get(15) > 0.0 { hue::rgb(150, 124, 74) } else { shade(moves(), 0.55) };
        painter.add(Shape::line(points, Stroke::new(if n == chosen { 2.0 } else { 1.0 }, color)));
    }
    painter.text(area.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, format!("Operator {}", chosen + 1), FontId::proportional(11.0), hue::lit());
}

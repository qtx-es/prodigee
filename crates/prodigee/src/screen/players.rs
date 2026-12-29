//! The screens of what goes before an instrument: steps, a scale, a map of
//! drums, and the keys that go in and come out.

use crate::hue;
use super::samples::button;
use super::*;
use prodigee_core::modules::player::{arp, beat, chords, drummer, four_minds, lanes, lit, low_line, mutator, progress, stacked, steps};

fn coming() -> Color32 {
    hue::rgb(104, 170, 236)
}
const KEYS_TALL: f32 = 40.0;

pub fn height(kind: &str) -> f32 {
    match kind {
        "arp" | "lanes" => 214.0,
        "beat" => 226.0,
        "steps" => 250.0,
        "drummer" => 190.0,
        "stacked" => 326.0,
        "progress" => 206.0,
        "low_line" => 170.0,
        "four_minds" => 196.0,
        "mutator" => 178.0,
        "chords" => 74.0,
        _ => KEYS_TALL + 6.0,
    }
}

pub fn show(s: &mut Screen, project: &Project) {
    let rect = s.rect;
    let (above, below) = rect.split_top_bottom_at_y(rect.bottom() - KEYS_TALL);
    match s.module.kind.as_str() {
        "arp" => arpeggio(s, above.with_max_y(above.bottom() - 6.0)),
        "lanes" => polymeter(s, above.with_max_y(above.bottom() - 6.0)),
        "beat" => buttons(s, above.with_max_y(above.bottom() - 6.0)),
        "steps" => sequence(s, above.with_max_y(above.bottom() - 6.0)),
        "drummer" => map(s, above.with_max_y(above.bottom() - 6.0)),
        "stacked" => stack(s, above.with_max_y(above.bottom() - 6.0)),
        "progress" => cards(s, above.with_max_y(above.bottom() - 6.0)),
        "low_line" => line(s, above.with_max_y(above.bottom() - 6.0)),
        "four_minds" => rings(s, above.with_max_y(above.bottom() - 6.0)),
        "mutator" => thoughts(s, above.with_max_y(above.bottom() - 6.0), project),
        "chords" => scale(s, above.with_max_y(above.bottom() - 4.0)),
        _ => {}
    }
    keys(s, below);
}

fn black(pitch: u8) -> bool {
    [1, 3, 6, 8, 10].contains(&(pitch % 12))
}

/// What goes in, in blue, and what comes out.
fn keys(s: &mut Screen, rect: Rect) {
    let said: Vec<f64> = s.controller.said(s.id).iter().map(|x| *x as f64).collect();
    let painter = s.painter(rect);
    let whites = (12..=108u8).filter(|p| !black(*p)).count() as f32;
    let wide = rect.width() / whites;
    let mut x = rect.left();
    let mut places = Vec::new();
    for pitch in 12..=108u8 {
        if black(pitch) {
            places.push((pitch, Rect::from_min_max(pos2(x - wide * 0.32, rect.top()), pos2(x + wide * 0.32, rect.top() + rect.height() * 0.6))));
        } else {
            places.push((pitch, Rect::from_min_max(pos2(x + 0.5, rect.top()), pos2(x + wide - 0.5, rect.bottom()))));
            x += wide;
        }
    }
    places.sort_by_key(|(p, _)| black(*p));
    for (pitch, key) in places {
        let (out, held) = (lit(&said, pitch), lit(&said[8..], pitch));
        let plain = if black(pitch) { hue::gray(34) } else { hue::gray(196) };
        painter.rect_filled(key, 1.0, if out { hue::lit() } else { plain });
        if held {
            painter.rect_filled(key.with_min_y(key.bottom() - 9.0), 1.0, coming());
        }
        if pitch % 12 == 0 {
            painter.text(key.center_bottom() - vec2(0.0, 1.0), Align2::CENTER_BOTTOM, pitch / 12 - 1, FontId::proportional(8.0), hue::gray(90));
        }
    }
}

fn arpeggio(s: &mut Screen, rect: Rect) {
    s.painter(rect).rect_filled(rect, 3.0, hue::pit());
    let length = s.get("length") as usize;
    let pattern = s.get("order") as usize == 6;
    let now = s.controller.said(s.id)[16] as usize;
    let names = 62.0;
    let wide = (rect.width() - names) / arp::STEPS as f32;
    let bars = 74.0;
    let row = (rect.height() - bars - 4.0) / 4.0;
    for (i, name) in ["Velocity", "Notes", "Move", "Tie"].into_iter().enumerate() {
        let y = if i == 0 { rect.top() + bars / 2.0 } else { rect.top() + bars + [0.0, 0.5 * row, 1.5 * row + 5.0, 2.5 * row + 5.0][i] };
        text(s.ui, pos2(rect.left() + 6.0, y), Align2::LEFT_CENTER, name, 9.5, if i == 0 || pattern || i == 3 { hue::dim() } else { hue::gray(84) });
    }
    for step in 0..arp::STEPS {
        let at = arp::FIRST + step * arp::EACH;
        let values: [f32; arp::EACH] = std::array::from_fn(|i| s.values[at + i]);
        let key = |i: usize| s.module.spec().params[at + i].key;
        let (on, inside) = (values[0] > 0.5, step < length);
        let column = Rect::from_min_size(pos2(rect.left() + names + step as f32 * wide, rect.top()), vec2(wide - 2.0, rect.height())).shrink2(vec2(0.0, 2.0));
        let faint = |c: Color32| if inside { c } else { shade(c, 0.35) };
        if now == step + 1 {
            s.painter(rect).rect_filled(column, 2.0, hue::gray(54));
        } else if step % 4 == 0 {
            s.painter(rect).rect_filled(column, 2.0, hue::gray(32));
        }
        // a click turns it on or off; up and down, its velocity
        let bar = column.with_max_y(column.top() + bars - 6.0).shrink2(vec2(3.0, 0.0));
        let r = s.handle(bar.center(), bar.size(), &format!("step {}", step + 1));
        if r.clicked() {
            let op = s.set(key(0), if on { 0.0 } else { 1.0 });
            s.actions.push(Action::Edit(format!("Step {} of {}", step + 1, s.id), vec![op]));
        } else if r.dragged()
            && let Some(p) = r.interact_pointer_pos()
        {
            let vel = ((bar.bottom() - p.y) / bar.height()).clamp(0.05, 1.0);
            let ops = vec![s.set(key(0), 1.0), s.set(key(1), vel)];
            s.drag(&format!("Velocity of step {}", step + 1), ops);
        }
        let painter = s.painter(rect);
        painter.rect_stroke(bar, 2.0, Stroke::new(1.0, if r.hovered() { hue::lit() } else { faint(hue::gray(76)) }), StrokeKind::Inside);
        if on {
            painter.rect_filled(bar.with_min_y(bar.bottom() - bar.height() * values[1]).shrink(2.0), 1.0, faint(hue::full()));
        }
        // which of the held keys: the lowest, the second…
        let mut y = column.top() + bars;
        for (line, notes) in [(0, [2usize, 3]), (1, [0, 1])] {
            for (k, note) in notes.into_iter().enumerate() {
                let half = (column.width() - 6.0) / 2.0;
                let cell = Rect::from_min_size(pos2(bar.left() + k as f32 * half, y + line as f32 * (row / 2.0 - 1.0) - 2.0), vec2(half - 1.0, row / 2.0 + 1.0)).translate(vec2(0.0, line as f32 * 2.0));
                let mask = values[3] as usize;
                let set = mask >> note & 1 == 1;
                let r = s.handle(cell.center(), cell.size(), &format!("step {} note {}", step + 1, note + 1));
                if r.clicked() {
                    let op = s.set(key(3), (mask ^ 1 << note) as f32);
                    s.actions.push(Action::Edit(format!("Notes of step {} of {}", step + 1, s.id), vec![op]));
                }
                let color = if set { hue::rgb(96, 190, 150) } else { hue::gray(50) };
                let color = if pattern { faint(color) } else { shade(color, 0.5) };
                s.painter(rect).rect_filled(cell.shrink(0.5), 1.0, if r.hovered() { shade(color, 1.4) } else { color });
                s.painter(rect).text(cell.center(), Align2::CENTER_CENTER, note + 1, FontId::proportional(8.0), if set { hue::pit() } else { hue::dim() });
            }
        }
        y += row + 6.0;
        let cell = Rect::from_min_size(pos2(bar.left(), y), vec2(bar.width(), row - 2.0));
        let r = s.handle(cell.center(), cell.size(), &format!("step {} move", step + 1));
        if r.double_clicked() {
            let op = s.set(key(4), 0.0);
            s.actions.push(Action::Edit(format!("Move of step {} of {}", step + 1, s.id), vec![op]));
        } else if r.dragged() {
            // it moves by whole semitones: what is left waits for the next
            let kept = r.id.with("rest");
            let rest = s.ui.data(|d| d.get_temp::<f32>(kept)).filter(|_| !r.drag_started()).unwrap_or(0.0) - r.drag_delta().y / 6.0;
            s.ui.data_mut(|d| d.insert_temp(kept, rest.fract()));
            if rest.trunc() != 0.0 {
                let op = s.set(key(4), values[4] + rest.trunc());
                s.drag(&format!("Move of step {}", step + 1), vec![op]);
            }
        }
        let shown = if values[4] == 0.0 { "0".to_string() } else { format!("{:+}", values[4]) };
        let color = if values[4] == 0.0 { hue::dim() } else { hue::lit() };
        s.painter(rect).text(cell.center(), Align2::CENTER_CENTER, shown, FontId::proportional(10.0), if pattern { faint(color) } else { shade(color, 0.5) });
        let tie = cell.translate(vec2(0.0, row));
        let r = s.handle(tie.center(), tie.size(), &format!("step {} tie", step + 1));
        if r.clicked() {
            let op = s.set(key(2), 1.0 - values[2]);
            s.actions.push(Action::Edit(format!("Tie of step {} of {}", step + 1, s.id), vec![op]));
        }
        let color = if values[2] > 0.5 { hue::rgb(178, 132, 236) } else { hue::gray(50) };
        s.painter(rect).rect_filled(tie.shrink2(vec2(0.0, 2.0)), 2.0, if r.hovered() { shade(color, 1.4) } else { faint(color) });
    }
}

/// Sixteen values that are drawn with the mouse, from the parameter `first` on.
fn bars(s: &mut Screen, row: Rect, name: &str, first: usize, length: usize, now: usize, color: Color32) {
    let spec = s.module.spec();
    let wide = row.width() / 16.0;
    let r = s.handle(row.center(), row.size() - vec2(8.0, 0.0), &format!("lane {name}"));
    let step_at = |x: f32| (((x - row.left()) / wide) as usize).min(15);
    if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged() || r.clicked()) {
        let place = ((row.bottom() - p.y) / row.height()).clamp(0.0, 1.0);
        // all those that the mouse passed by since the last time
        let from = if r.dragged() { p - r.drag_delta() } else { p };
        let (a, b) = (step_at(from.x), step_at(p.x));
        let ops = (a.min(b)..=a.max(b)).map(|i| Op::set(s.id, spec.params[first + i].key, spec.params[first + i].from_knob(place))).collect();
        s.drag(&format!("{name} of the steps"), ops);
    }
    for step in 0..16 {
        let p = &spec.params[first + step];
        let value = p.to_knob(s.values[first + step]);
        let zero = p.to_knob(0.0_f32.max(p.min));
        let cell = Rect::from_min_size(pos2(row.left() + step as f32 * wide, row.top()), vec2(wide, row.height())).shrink2(vec2(1.5, 0.0));
        let y = |k: f32| cell.bottom() - k * cell.height();
        let bar = Rect::from_min_max(pos2(cell.left(), y(value.max(zero)).min(y(zero) - 1.5)), pos2(cell.right(), y(value.min(zero))));
        let on = step < length;
        let here = on && now == step && s.controller.playing();
        let painter = s.painter(row);
        painter.rect_filled(cell, 1.0, hue::gray(if here { 58 } else { 34 }));
        painter.rect_filled(bar, 1.0, if on { shade(color, if here { 1.3 } else { 0.9 }) } else { hue::gray(54) });
        if p.min < 0.0 && on {
            painter.text(cell.center_top() + vec2(0.0, 1.0), Align2::CENTER_TOP, format!("{:+}", s.values[first + step]), FontId::proportional(8.0), hue::ink());
        }
    }
}

/// The letters of the patterns. The one that is looked at is chosen to play too,
/// unless several go in a row. Returns it, and which one sounds.
fn letters(s: &mut Screen, bar: Rect, many: usize, length: usize) -> (usize, Option<usize>) {
    let row = 1 << s.get("chain") as usize;
    let first = s.get("pattern") as usize - 1;
    let shown = s.controller.said(s.id)[16] as usize;
    let sounds = (shown > 0).then(|| (first + (shown - 1) / length.max(1)) % many);
    let mut page = if row == 1 { first } else { s.page.min(many - 1) };
    for i in 0..many {
        let r = Rect::from_min_size(bar.min + vec2(i as f32 * 26.0, 0.0), vec2(23.0, bar.height()));
        let letter = (b'A' + i as u8) as char;
        if button(s, r, &letter.to_string(), &format!("pattern {letter}"), i == page) {
            s.choose(i);
            page = i;
            if row == 1 {
                let op = s.set("pattern", i as f32 + 1.0);
                s.actions.push(Action::Edit(format!("Pattern of {}", s.id), vec![op]));
            }
        }
        // those that will sound have a line, and the one that does, a brighter one
        if (0..row).any(|k| (first + k) % many == i) {
            let line = Rect::from_min_size(r.left_bottom() + vec2(3.0, 1.0), vec2(r.width() - 6.0, 2.0));
            s.painter(bar.expand(4.0)).rect_filled(line, 1.0, if sounds == Some(i) { hue::ink() } else { shade(hue::lit(), 0.6) });
        }
    }
    (page, sounds)
}

/// What is done with a whole pattern: its values are those from `first`, `count`
/// of them. `turn` gives them moved some steps, and `chance` new ones.
fn whole(s: &mut Screen, bar: Rect, first: usize, count: usize, turn: impl Fn(&[f32], i32) -> Vec<f32>, chance: impl Fn(&mut dyn FnMut() -> f32) -> Vec<f32>) {
    let kept = Id::unique(("pattern", &s.module.kind));
    let values = s.values[first..first + count].to_vec();
    let mut x = bar.right();
    for (label, name) in [("Clear", "clear"), ("Paste", "paste"), ("Copy", "copy"), ("Chance", "chance"), (">", "later"), ("<", "sooner")] {
        let wide = if label.len() == 1 { 20.0 } else { 46.0 };
        x -= wide + 3.0;
        if !button(s, Rect::from_min_size(pos2(x, bar.top()), vec2(wide, bar.height())), label, name, false) {
            continue;
        }
        let new = match name {
            // of the stacked ones only the notes go: the rest is how it was at first
            "clear" => (0..count).map(|i| if s.module.kind == "stacked" && i >= stacked::STEPS { s.module.spec().params[first + i].default } else { 0.0 }).collect(),
            "paste" => match s.ui.data(|d| d.get_temp::<Vec<f32>>(kept)) {
                Some(kept) if kept.len() == count => kept,
                _ => continue,
            },
            "copy" => {
                s.ui.data_mut(|d| d.insert_temp(kept, values.clone()));
                continue;
            }
            "chance" => {
                let mut dice = prodigee_core::dsp::Noise::new((s.ui.input(|i| i.time) * 1000.0) as u32 ^ 0x5bd1);
                (0..4).for_each(|_| _ = dice.tick());
                chance(&mut || dice.tick() as f32 * 0.5 + 0.5)
            }
            "later" => turn(&values, 1),
            _ => turn(&values, -1),
        };
        let params = s.module.spec().params;
        let ops = new.iter().zip(&values).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, _))| Op::set(s.id, params[first + i].key, params[first + i].clean(*a))).collect();
        s.actions.push(Action::Edit(format!("Pattern of {}", s.id), ops));
    }
}

fn hits() -> [Color32; 3] {
    [hue::full(), hue::rgb(226, 92, 70), hue::rgb(150, 124, 74)]
}

/// The buttons of a drum machine: a row for each drum.
fn buttons(s: &mut Screen, rect: Rect) {
    let length = s.get("length") as usize;
    let (bar, body) = rect.split_top_bottom_at_y(rect.top() + 23.0);
    let bar = bar.with_max_y(bar.bottom() - 6.0);
    let (page, sounds) = letters(s, bar, beat::PATTERNS, length);
    // what the mouse puts
    let kept = Id::unique(("brush", s.id));
    let mut brush: usize = s.ui.data(|d| d.get_temp(kept)).unwrap_or(0);
    for (i, name) in ["Normal", "Hard", "Soft", "Flam"].into_iter().enumerate() {
        let r = Rect::from_min_size(bar.min + vec2(224.0 + i as f32 * 49.0, 0.0), vec2(46.0, bar.height()));
        if button(s, r, name, &format!("brush {name}"), brush == i) {
            brush = i;
            s.ui.data_mut(|d| d.insert_temp(kept, i));
        }
    }
    let first = beat::drawing(page, 0, 0);
    let turn = |values: &[f32], by: i32| values.iter().map(|v| {
        let (all, v) = ((1u32 << length) - 1, *v as u32);
        let kept = v & !all;
        let v = v & all;
        let new = if by > 0 { v << 1 | v >> (length - 1) } else { v >> 1 | (v & 1) << (length - 1) };
        (new & all | kept) as f32
    }).collect();
    let chance = |dice: &mut dyn FnMut() -> f32| {
        let much = [0.3, 0.16, 0.08, 0.6, 0.08, 0.08, 0.14, 0.02];
        (0..beat::ROWS).flat_map(|row| {
            let mut masks = [0u32; 4];
            for step in 0..16 {
                // on the beat it is likelier for the kick, and off for the snare
                let place = match (row, step % 8) { (0, 0) => 3.0, (1 | 2, 4) => 5.0, (1 | 2, 0) => 0.0, _ => 0.8 };
                if dice() < much[row] * place {
                    masks[if dice() < 0.25 { 2 } else if place > 1.0 { 1 } else { 0 }] |= 1 << step;
                }
            }
            masks.map(|m| m as f32)
        }).collect()
    };
    whole(s, bar, first, beat::ROWS * 4, turn, chance);

    s.painter(body).rect_filled(body, 3.0, hue::pit());
    let names = 62.0;
    let wide = (body.width() - names - 4.0) / beat::STEPS as f32;
    let tall = body.height() / beat::ROWS as f32;
    let shown = s.controller.said(s.id)[16] as usize;
    let now = (sounds == Some(page) && shown > 0).then(|| (shown - 1) % length.max(1));
    let field = Rect::from_min_size(body.min + vec2(names, 0.0), vec2(wide * beat::STEPS as f32, body.height()));
    let touch = s.handle(field.center(), field.size(), "buttons");
    let state = |s: &Screen, row: usize, step: usize| {
        let has = |which: usize| s.values[beat::drawing(page, row, which)] as u32 >> step & 1 == 1;
        (if has(1) { Some(1) } else if has(0) { Some(0) } else if has(2) { Some(2) } else { None }, has(3))
    };
    let place = |p: Pos2| {
        let inside = field.shrink(0.5).clamp(p);
        ((((inside.y - field.top()) / tall) as usize).min(beat::ROWS - 1), (((inside.x - field.left()) / wide) as usize).min(beat::STEPS - 1))
    };
    if (touch.drag_started() || touch.clicked() || touch.dragged())
        && let Some(p) = touch.interact_pointer_pos()
    {
        let start = s.ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
        let (row, origin) = place(start);
        // the first one decides if it puts or takes away, and the row does not change
        let puts = Id::unique(("puts", s.id));
        if touch.drag_started() || touch.clicked() {
            let (hit, flam) = state(s, row, origin);
            s.ui.data_mut(|d| d.insert_temp(puts, if brush == 3 { !flam } else { hit != Some(brush) }));
        }
        let put: bool = s.ui.data(|d| d.get_temp(puts)).unwrap_or(true);
        let last = place(p).1;
        let from = place(if touch.drag_started() { start } else { p - touch.drag_delta() }).1;
        let mask = (from.min(last)..=from.max(last)).fold(0u32, |m, i| m | 1 << i);
        let ops: Vec<Op> = (0..4).filter_map(|which| {
            let index = beat::drawing(page, row, which);
            let old = s.values[index] as u32;
            let new = match which {
                _ if which == brush && put => old | mask,
                // with nothing below there is nothing to repeat
                3 if brush == 3 || !put => old & !mask,
                3 => old,
                _ if brush == 3 => old,
                _ => old & !mask,
            };
            (new != old).then(|| Op::set(s.id, s.module.spec().params[index].key, new as f32))
        }).collect();
        if !ops.is_empty() {
            s.drag("Buttons", ops);
        }
    }
    for row in 0..beat::ROWS {
        let y = body.top() + row as f32 * tall;
        let label = Rect::from_min_size(pos2(body.left() + 2.0, y), vec2(names - 6.0, tall)).shrink2(vec2(0.0, 1.5));
        let note = s.values[beat::NOTES + row];
        let r = s.handle(label.center(), label.size(), &format!("drum {}", row + 1));
        if r.clicked() {
            s.actions.push(Action::Preview(s.id.into(), note as u8));
        }
        s.painter(label).rect_filled(label, 2.0, hue::gray(if r.hovered() { 60 } else { 40 }));
        s.painter(label).text(label.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, s.module.spec().params[beat::NOTES + row].label, FontId::proportional(9.5), hue::ink());
        r.on_hover_text(format!("{}: a click plays it", note_name(note)));
        for step in 0..beat::STEPS {
            let cell = Rect::from_min_size(pos2(field.left() + step as f32 * wide, y), vec2(wide, tall)).shrink(1.5);
            let (hit, flam) = state(s, row, step);
            let base = hue::gray(if now == Some(step) { 74 } else if step / 4 % 2 == 0 { 48 } else { 38 });
            let color = hit.map_or(base, |h| hits()[h]);
            let color = if step < length { color } else { shade(color, 0.4) };
            let painter = s.painter(body);
            painter.rect_filled(cell, 2.0, if now == Some(step) && hit.is_some() { shade(color, 1.3) } else { color });
            if flam {
                painter.circle_filled(cell.right_top() + vec2(-6.0, 6.0), 2.5, if hit.is_some() { hue::pit() } else { hue::dim() });
            }
        }
    }
}

/// Notes, velocities, ties and a curve apart.
fn sequence(s: &mut Screen, rect: Rect) {
    let length = s.get("length") as usize;
    let (bar, body) = rect.split_top_bottom_at_y(rect.top() + 23.0);
    let bar = bar.with_max_y(bar.bottom() - 6.0);
    let (page, sounds) = letters(s, bar, steps::PATTERNS, length);
    let first = steps::place(page, 0, 0);
    let turn = |values: &[f32], by: i32| {
        let mut new = values.to_vec();
        for lane in new.chunks_mut(steps::STEPS) {
            if by > 0 { lane[..length].rotate_right(1) } else { lane[..length].rotate_left(1) }
        }
        new
    };
    let chance = |dice: &mut dyn FnMut() -> f32| {
        // of the minor pentatonic, near the key
        let notes = [0.0, 0.0, 0.0, 3.0, 5.0, 7.0, 7.0, 10.0, 12.0, 12.0, -2.0, -5.0, 15.0];
        let mut new = vec![0.0; steps::STEPS * steps::LANES];
        for step in 0..steps::STEPS {
            new[step] = notes[(dice() * 12.99) as usize];
            new[steps::STEPS + step] = if step > 0 && dice() < 0.25 { 0.0 } else { 0.5 + 0.5 * dice() };
            new[2 * steps::STEPS + step] = (dice() < 0.2) as u8 as f32;
            new[3 * steps::STEPS + step] = dice();
        }
        new
    };
    whole(s, bar, first, steps::STEPS * steps::LANES, turn, chance);

    s.painter(body).rect_filled(body, 3.0, hue::pit());
    let shown = s.controller.said(s.id)[16] as usize;
    let now = if sounds == Some(page) && shown > 0 { (shown - 1) % length.max(1) } else { usize::MAX };
    let names = 62.0;
    let ties = 16.0;
    let part = (body.height() - ties) / 10.0;
    let mut y = body.top();
    let colors = [hue::rgb(96, 190, 150), hue::lit(), hue::rgb(178, 132, 236), coming()];
    for (lane, (name, tall)) in [("Note", part * 4.4), ("Velocity", part * 2.6), ("Tie", ties), ("Curve", part * 3.0)].into_iter().enumerate() {
        let row = Rect::from_min_size(pos2(body.left() + names, y), vec2(body.width() - names - 4.0, tall)).shrink2(vec2(0.0, 2.0));
        y += tall;
        text(s.ui, pos2(body.left() + 6.0, row.center().y), Align2::LEFT_CENTER, name, 9.5, hue::dim());
        let first = first + lane * steps::STEPS;
        if lane != 2 {
            bars(s, row, name, first, length, now, colors[lane]);
            continue;
        }
        let wide = row.width() / steps::STEPS as f32;
        for step in 0..steps::STEPS {
            let cell = Rect::from_min_size(pos2(row.left() + step as f32 * wide, row.top()), vec2(wide, row.height())).shrink2(vec2(1.5, 0.0));
            let on = s.values[first + step] > 0.5;
            let r = s.handle(cell.center(), cell.size(), &format!("tie {}", step + 1));
            if r.clicked() {
                let op = s.set(s.module.spec().params[first + step].key, if on { 0.0 } else { 1.0 });
                s.actions.push(Action::Edit(format!("Tie of {}", s.id), vec![op]));
            }
            let color = if on { colors[2] } else { hue::gray(if r.hovered() { 66 } else { 44 }) };
            s.painter(row).rect_filled(cell, 2.0, if step < length { color } else { shade(color, 0.5) });
        }
    }
}

/// Four lanes that turn by themselves: bars that are drawn with the mouse, and at
/// the end of each one, where it goes back to its start.
fn polymeter(s: &mut Screen, rect: Rect) {
    s.painter(rect).rect_filled(rect, 3.0, hue::pit());
    let now = s.controller.said(s.id)[16] as i64;
    let names = 62.0;
    let wide = (rect.width() - names) / lanes::STEPS as f32;
    let tall = rect.height() / lanes::LANES as f32;
    let colors = [hue::rgb(96, 190, 150), hue::lit(), hue::rgb(178, 132, 236), coming()];
    for (lane, (name, key)) in [("Move", 'n'), ("Velocity", 'v'), ("Length", 'g'), ("Chance", 'c')].into_iter().enumerate() {
        let row = Rect::from_min_size(rect.min + vec2(names, lane as f32 * tall), vec2(rect.width() - names, tall)).shrink2(vec2(0.0, 2.0));
        text(s.ui, pos2(rect.left() + 6.0, row.center().y), Align2::LEFT_CENTER, name, 9.5, hue::dim());
        let length = s.get(&format!("{key}_len")) as usize;
        bars(s, row, name, lanes::FIRST + lane * lanes::STEPS, length, now.rem_euclid(length as i64) as usize, colors[lane]);
        let end = row.left() + length as f32 * wide;
        let r = s.handle(pos2(end, row.center().y), vec2(9.0, row.height()), &format!("end of {name}"));
        s.painter(rect.expand(3.0)).vline(end, row.y_range(), Stroke::new(if r.hovered() || r.dragged() { 3.0 } else { 2.0 }, hue::ink()));
        if r.dragged() && let Some(p) = r.interact_pointer_pos() {
            let new = ((p.x - row.left()) / wide).round().clamp(1.0, lanes::STEPS as f32);
            if new as usize != length {
                let op = s.set(&format!("{key}_len"), new);
                s.drag(&format!("Steps of {name}"), vec![op]);
            }
        }
    }
}

/// The notes of the scale; one's own is made here.
fn scale(s: &mut Screen, rect: Rect) {
    let values: Vec<f64> = s.values.iter().map(|x| *x as f64).collect();
    let mask = chords::mask(&values);
    let root = s.get("key") as usize;
    let custom = s.get("scale") as usize == 15;
    let wide = rect.width().min(420.0) / 12.0;
    for i in 0..12usize {
        let pitch = (root + i) % 12;
        let cell = Rect::from_min_size(pos2(rect.left() + i as f32 * wide, rect.top()), vec2(wide - 3.0, rect.height()));
        let on = mask >> pitch & 1 == 1;
        let r = s.handle(cell.center(), cell.size(), &format!("degree {}", i + 1));
        if r.clicked() {
            // from any other scale, one's own begins as it was
            let mut ops = vec![s.set("scale", 15.0)];
            ops.extend((0..12).map(|k| s.set(&format!("c{k}"), ((mask >> ((root + k) % 12) & 1 == 1) != (k == i)) as u8 as f32)));
            s.actions.push(Action::Edit(format!("Scale of {}", s.id), ops));
        }
        let color = if on { hue::lit() } else { hue::gray(46) };
        s.painter(rect).rect_filled(cell, 3.0, if r.hovered() { shade(color, 1.2) } else { color });
        s.painter(rect).text(cell.center(), Align2::CENTER_CENTER, prodigee_core::catalog::KEYS[pitch], FontId::proportional(11.0), if on { hue::pit() } else { hue::dim() });
        r.on_hover_text(if custom { "In the scale or not" } else { "Make a scale of one's own from this one" });
    }
}

fn map(s: &mut Screen, rect: Rect) {
    let side = rect.height();
    let pad = Rect::from_min_size(rect.min, vec2(side * 1.5, side));
    let painter = s.painter(rect);
    painter.rect_filled(pad, 3.0, hue::pit());
    for (name, x) in [("four on the floor", 0.03), ("hip hop, funk", 0.5), ("breaks", 0.97)] {
        let align = if x < 0.1 { Align2::LEFT_BOTTOM } else if x > 0.9 { Align2::RIGHT_BOTTOM } else { Align2::CENTER_BOTTOM };
        painter.text(pos2(pad.left() + x * pad.width(), pad.bottom() - 3.0), align, name, FontId::proportional(9.0), hue::dim());
    }
    painter.text(pad.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, "busy", FontId::proportional(9.0), hue::dim());
    for i in 1..4 {
        painter.vline(pad.left() + pad.width() * i as f32 / 4.0, pad.y_range(), Stroke::new(1.0, hue::grid()));
        painter.hline(pad.x_range(), pad.top() + pad.height() * i as f32 / 4.0, Stroke::new(1.0, hue::grid()));
    }
    let r = s.handle(pad.center(), pad.size(), "map");
    if (r.dragged() || r.clicked())
        && let Some(p) = r.interact_pointer_pos()
    {
        let ops = vec![s.set("x", ((p.x - pad.left()) / pad.width()).clamp(0.0, 1.0)), s.set("y", ((pad.bottom() - p.y) / pad.height()).clamp(0.0, 1.0))];
        s.drag("Style", ops);
    }
    let at = pos2(pad.left() + s.get("x") * pad.width(), pad.bottom() - s.get("y") * pad.height());
    s.painter(pad).circle(at, 7.0, hue::lit(), Stroke::new(1.5, hue::ink()));

    let grid = rect.with_min_x(pad.right() + 8.0);
    s.painter(rect).rect_filled(grid, 3.0, hue::pit());
    let values: Vec<f64> = s.values.iter().map(|x| *x as f64).collect();
    let now = s.controller.said(s.id)[16] as usize;
    let row = grid.height() / 4.0;
    for (drum, name) in ["kick", "snare", "hat", "perc"].into_iter().enumerate() {
        let hits = drummer::pattern(&values, drum);
        let line = Rect::from_min_size(grid.min + vec2(0.0, drum as f32 * row), vec2(grid.width(), row)).shrink2(vec2(4.0, 3.0));
        let painter = s.painter(grid);
        painter.text(line.left_center(), Align2::LEFT_CENTER, name, FontId::proportional(10.0), hue::ink());
        let field = line.with_min_x(line.left() + 36.0);
        let wide = field.width() / hits.len() as f32;
        for (i, vel) in hits.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(field.left() + i as f32 * wide, field.top()), vec2(wide - 1.5, field.height()));
            painter.rect_filled(cell, 2.0, if now == i + 1 { hue::gray(80) } else { hue::gray(if i % 4 == 0 { 46 } else { 36 }) });
            if *vel > 0.0 {
                painter.rect_filled(cell.with_min_y(cell.bottom() - cell.height() * *vel as f32), 2.0, hue::full());
            }
        }
    }
}

fn green() -> Color32 {
    hue::rgb(96, 190, 150)
}
fn violet() -> Color32 {
    hue::rgb(178, 132, 236)
}

fn doubles(s: &Screen) -> Vec<f64> {
    s.values.iter().map(|x| *x as f64).collect()
}

/// Several notes in each step, and below what each step has.
fn stack(s: &mut Screen, rect: Rect) {
    let length = s.get("length") as usize;
    let (bar, body) = rect.split_top_bottom_at_y(rect.top() + 23.0);
    let bar = bar.with_max_y(bar.bottom() - 6.0);
    let (page, sounds) = letters(s, bar, stacked::PATTERNS, length);
    let first = stacked::place(page, 0, 0);
    let turn = |values: &[f32], by: i32| {
        let mut new = values.to_vec();
        for lane in new.chunks_mut(stacked::STEPS) {
            if by > 0 { lane[..length].rotate_right(1) } else { lane[..length].rotate_left(1) }
        }
        new
    };
    let chance = |dice: &mut dyn FnMut() -> f32| {
        let mut new = Vec::with_capacity(stacked::STEPS * (stacked::LANES + 1));
        let mut root = 0;
        for step in 0..stacked::STEPS {
            if step % 4 == 0 {
                root = (dice() * 6.99) as u32;
            }
            // chords by thirds on some steps, and single notes between them
            let few = dice();
            new.push(if step % 4 == 0 || few < 0.14 { 0b10101 << root } else if few < 0.4 { 1 << (root + 2 * (dice() * 3.99) as u32 + 2) } else { 0 } as f32);
        }
        new.extend((0..stacked::STEPS).map(|i| if i % 4 == 0 { 0.9 } else { 0.45 + 0.4 * dice() }));
        new.extend((0..stacked::STEPS).map(|_| if dice() < 0.25 { 2.0 } else { 1.0 }));
        new.extend((0..stacked::STEPS).map(|_| if dice() < 0.2 { 0.6 } else { 1.0 }));
        new.extend((0..stacked::STEPS).map(|_| if dice() < 0.1 { 2.0 } else { 1.0 }));
        new
    };
    whole(s, bar, first, stacked::STEPS * (stacked::LANES + 1), turn, chance);

    s.painter(body).rect_filled(body, 3.0, hue::pit());
    let names = 62.0;
    let lane = 23.0;
    let grid = Rect::from_min_max(body.min + vec2(names, 2.0), body.max - vec2(4.0, lane * stacked::LANES as f32 + 4.0));
    let (wide, tall) = (grid.width() / stacked::STEPS as f32, grid.height() / stacked::ROWS as f32);
    let shown = s.controller.said(s.id)[16] as usize;
    let now = if sounds == Some(page) && shown > 0 { (shown - 1) % length.max(1) } else { usize::MAX };
    let place = |p: Pos2| {
        let p = grid.shrink(0.5).clamp(p);
        (stacked::ROWS - 1 - (((p.y - grid.top()) / tall) as usize).min(stacked::ROWS - 1), (((p.x - grid.left()) / wide) as usize).min(stacked::STEPS - 1))
    };
    let touch = s.handle(grid.center(), grid.size(), "notes");
    if (touch.drag_started() || touch.clicked() || touch.dragged())
        && let Some(p) = touch.interact_pointer_pos()
    {
        let start = s.ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
        let (row, origin) = place(start);
        // the first one decides if it puts or takes away, and the row does not change
        let puts = Id::unique(("puts", s.id));
        if touch.drag_started() || touch.clicked() {
            let had = s.values[first + origin] as u32 >> row & 1 == 1;
            s.ui.data_mut(|d| d.insert_temp(puts, !had));
        }
        let put: bool = s.ui.data(|d| d.get_temp(puts)).unwrap_or(true);
        let last = place(p).1;
        let from = place(if touch.drag_started() { start } else { p - touch.drag_delta() }).1;
        let ops: Vec<Op> = (from.min(last)..=from.max(last)).filter_map(|step| {
            let old = s.values[first + step] as u32;
            let new = if put { old | 1 << row } else { old & !(1 << row) };
            (new != old).then(|| Op::set(s.id, s.module.spec().params[first + step].key, new as f32))
        }).collect();
        if !ops.is_empty() {
            s.drag("Notes", ops);
        }
    }
    let values = doubles(s);
    let over = touch.hover_pos().map(place);
    let painter = s.painter(body);
    for row in 0..stacked::ROWS {
        let pitch = stacked::row(&values, row);
        let root = pitch.rem_euclid(12) == s.get("key") as i32;
        let y = grid.bottom() - (row + 1) as f32 * tall;
        if root || over.is_some_and(|o| o.0 == row) {
            let color = if over.is_some_and(|o| o.0 == row) { hue::ink() } else { hue::dim() };
            painter.text(pos2(body.left() + 6.0, y + tall / 2.0), Align2::LEFT_CENTER, note_name(pitch as f32), FontId::proportional(9.0), color);
        }
        for step in 0..stacked::STEPS {
            let cell = Rect::from_min_size(pos2(grid.left() + step as f32 * wide, y), vec2(wide, tall)).shrink2(vec2(1.5, 0.75));
            let on = s.values[first + step] as u32 >> row & 1 == 1;
            let here = now == step;
            let gray = hue::gray(if here { 70 } else if root { 50 } else if step / 4 % 2 == 0 { 40 } else { 33 });
            // what is likely to sound is brighter
            let strong = 0.45 + 0.55 * s.values[first + stacked::STEPS + step] * s.values[first + 3 * stacked::STEPS + step];
            let color = if on { shade(hue::lit(), if here { 1.25 } else { strong }) } else { gray };
            painter.rect_filled(cell, 1.5, if step < length { color } else { shade(color, 0.45) });
        }
    }
    let colors = [hue::full(), green(), coming(), violet()];
    for (i, name) in ["Velocity", "Length", "Chance", "Repeats"].into_iter().enumerate() {
        let row = Rect::from_min_size(pos2(grid.left(), grid.bottom() + 4.0 + i as f32 * lane), vec2(grid.width(), lane)).shrink2(vec2(0.0, 1.5));
        text(s.ui, pos2(body.left() + 6.0, row.center().y), Align2::LEFT_CENTER, name, 9.5, hue::dim());
        bars(s, row, name, first + (i + 1) * stacked::STEPS, length, now, colors[i]);
    }
}

const ROMAN: [&str; 8] = ["—", "I", "II", "III", "IV", "V", "VI", "VII"];

/// The chords as cards, as wide as they last, and which ones go well there.
fn cards(s: &mut Screen, rect: Rect) {
    let many = s.get("many") as usize;
    let page = s.page.min(many - 1);
    let values = doubles(s);
    let shown = s.controller.said(s.id)[16] as usize;
    let of = |s: &Screen, slot: usize, what: &str| s.get(&format!("c{}{what}", slot + 1));
    let (scale, mood) = (s.get("scale") as usize, s.get("mood") as usize);

    // one more and one less, at the right
    let (row, below) = rect.split_top_bottom_at_y(rect.top() + 78.0);
    let ends = 26.0;
    let half = vec2(ends - 4.0, 34.0);
    let add = Rect::from_min_size(pos2(row.right() - half.x, row.top()), half);
    if button(s, add, "+", "one more chord", false) && many < progress::SLOTS {
        // the one that goes best after the last one
        let from = (of(s, many - 1, "") as usize).max(1) - 1;
        let goes = progress::next(scale, mood, from);
        let best = (0..7).max_by(|a, b| goes[*a].total_cmp(&goes[*b])).unwrap_or(0);
        let ops = vec![s.set("many", many as f32 + 1.0), s.set(&format!("c{}", many + 1), best as f32 + 1.0)];
        s.actions.push(Action::Edit("One more chord".into(), ops));
        s.choose(many);
    }
    if button(s, add.translate(vec2(0.0, 38.0)), "−", "one chord less", false) && many > 1 {
        let op = s.set("many", many as f32 - 1.0);
        s.actions.push(Action::Edit("One chord less".into(), vec![op]));
        s.choose(page.min(many - 2));
    }
    let row = row.with_max_x(row.right() - ends).with_max_y(row.bottom() - 6.0);
    let beats: f32 = (0..many).map(|k| of(s, k, "_long")).sum();
    // even the shortest has room for its name
    let least = 44.0;
    let room = row.width() - least * many as f32;
    let mut x = row.left();
    for slot in 0..many {
        let wide = least + room * of(s, slot, "_long") / beats;
        let card = Rect::from_min_size(pos2(x, row.top()), vec2(wide - 4.0, row.height()));
        x += wide;
        let r = s.handle(card.center(), card.size(), &format!("chord {}", slot + 1));
        if r.clicked() {
            s.choose(slot);
        }
        let (chosen, sounds) = (slot == page, shown == slot + 1);
        let painter = s.painter(rect);
        painter.rect_filled(card, 5.0, if sounds { shade(hue::full(), 0.75) } else { hue::gray(if r.hovered() { 56 } else { 40 }) });
        painter.rect_stroke(card, 5.0, Stroke::new(if chosen { 2.0 } else { 1.0 }, if chosen { hue::lit() } else { hue::gray(66) }), StrokeKind::Inside);
        let (ink, dim) = if sounds { (hue::pit(), hue::pit()) } else { (hue::ink(), hue::dim()) };
        let name = progress::name(&values, slot);
        let size = (card.width() / name.chars().count().max(2) as f32 * 1.5).clamp(9.0, 19.0);
        let inside = s.painter(card.shrink(2.0));
        inside.text(card.center() - vec2(0.0, 7.0), Align2::CENTER_CENTER, name, FontId::proportional(size), ink);
        inside.text(card.left_top() + vec2(7.0, 5.0), Align2::LEFT_TOP, ROMAN[of(s, slot, "") as usize], FontId::proportional(9.5), dim);
        // its beats, as points
        let long = of(s, slot, "_long") as usize;
        let gap = ((card.width() - 14.0) / long as f32).min(9.0);
        for i in 0..long {
            inside.circle_filled(pos2(card.center().x + (i as f32 - (long as f32 - 1.0) / 2.0) * gap, card.bottom() - 11.0), 2.0, dim);
        }
    }

    s.painter(below).rect_filled(below, 3.0, hue::pit());
    // what goes well after the one before
    let before = (page + many - 1) % many;
    let from = of(s, before, "") as usize;
    let goes = if from == 0 || many == 1 { [0.5; 7] } else { progress::next(scale, mood, from - 1) };
    let said = if from == 0 || many == 1 { "Which one".to_string() } else { format!("After {}", progress::name(&values, before)) };
    text(s.ui, below.left_top() + vec2(8.0, 28.0), Align2::LEFT_CENTER, &said, 10.0, hue::ink());
    text(s.ui, below.left_top() + vec2(8.0, 43.0), Align2::LEFT_CENTER, "fuller, better", 9.0, hue::dim());
    let field = Rect::from_min_max(below.min + vec2(94.0, 6.0), pos2(below.right() - 6.0, below.top() + 54.0));
    let wide = field.width() / 8.0;
    for degree in 0..8usize {
        let cell = Rect::from_min_size(pos2(field.left() + degree as f32 * wide, field.top()), vec2(wide - 4.0, field.height()));
        let r = s.handle(cell.center(), cell.size(), &format!("degree {}", ROMAN[degree]));
        if r.clicked() {
            let op = s.set(&format!("c{}", page + 1), degree as f32);
            s.actions.push(Action::Edit(format!("Chord {}", page + 1), vec![op]));
        }
        let mut other = values.clone();
        let index = s.module.spec().params.iter().position(|p| p.key == format!("c{}", page + 1)).unwrap();
        other[index] = degree as f64;
        // as the scale gives it: the change belongs to the one that was there
        other[index + 2] = 0.0;
        let chosen = of(s, page, "") as usize == degree;
        let painter = s.painter(field.expand(2.0));
        painter.rect_filled(cell, 3.0, hue::gray(if r.hovered() { 58 } else { 38 }));
        if degree > 0 {
            let good = goes[degree - 1] as f32;
            painter.rect_filled(cell.with_min_y(cell.bottom() - cell.height() * good), 3.0, shade(hue::lit(), 0.22 + 0.3 * good));
        }
        painter.rect_stroke(cell, 3.0, Stroke::new(if chosen { 2.0 } else { 1.0 }, if chosen { hue::lit() } else { hue::gray(62) }), StrokeKind::Inside);
        let name = if degree == 0 { "silence".into() } else { progress::name(&other, page) };
        painter.text(cell.center() + vec2(0.0, 6.0), Align2::CENTER_CENTER, name, FontId::proportional(12.0), hue::ink());
        painter.text(cell.left_top() + vec2(5.0, 4.0), Align2::LEFT_TOP, ROMAN[degree], FontId::proportional(9.0), hue::dim());
    }
    let kinds = Rect::from_min_max(pos2(field.left(), field.bottom() + 6.0), pos2(field.right(), below.bottom() - 5.0));
    text(s.ui, pos2(below.left() + 8.0, kinds.center().y), Align2::LEFT_CENTER, "Kind", 10.0, hue::ink());
    let wide = kinds.width() / progress::KINDS.len() as f32;
    for (i, name) in progress::KINDS.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(kinds.left() + i as f32 * wide, kinds.top()), vec2(wide - 4.0, kinds.height()));
        if button(s, cell, name, &format!("kind {name}"), of(s, page, "_kind") as usize == i) {
            let op = s.set(&format!("c{}_kind", page + 1), i as f32);
            s.actions.push(Action::Edit(format!("Chord {}", page + 1), vec![op]));
        }
    }
}

/// The styles, and four bars of the line as it is going to be.
fn line(s: &mut Screen, rect: Rect) {
    let style = s.get("style") as usize;
    let (names, body) = rect.split_left_right_at_x(rect.left() + 176.0);
    let names = names.with_max_x(names.right() - 8.0);
    let tall = names.height() / 6.0;
    for (i, name) in low_line::STYLES.iter().enumerate() {
        let cell = Rect::from_min_size(names.min + vec2((i / 6) as f32 * names.width() / 2.0, (i % 6) as f32 * tall), vec2(names.width() / 2.0 - 3.0, tall - 3.0));
        if button(s, cell, name, &format!("style {name}"), style == i) {
            let op = s.set("style", i as f32);
            s.actions.push(Action::Edit("Style of the line".into(), vec![op]));
        }
    }
    let said: Vec<f64> = s.controller.said(s.id).iter().map(|x| *x as f64).collect();
    let chord: Vec<u8> = (0..128).filter(|k| lit(&said[8..], *k)).take(8).collect();
    let values = doubles(s);
    let every = 64;
    let line: Vec<_> = (0..every).map(|step| low_line::note(&values, step, &chord)).collect();
    let pitches = || line.iter().flatten().map(|n| n.0);
    let (low, high) = (pitches().min().unwrap_or(36) - 1, pitches().max().unwrap_or(48) + 1);
    let painter = s.painter(body);
    painter.rect_filled(body, 3.0, hue::pit());
    let field = body.shrink2(vec2(6.0, 6.0)).with_min_x(body.left() + 28.0);
    let wide = field.width() / every as f32;
    let row = field.height() / (high - low + 1) as f32;
    let root = chord.first().map_or(s.get("key") as i32, |k| *k as i32 % 12);
    for pitch in (low..=high).filter(|p| p.rem_euclid(12) == root) {
        let y = field.bottom() - (pitch - low) as f32 * row;
        painter.rect_filled(Rect::from_min_max(pos2(field.left(), y - row), pos2(field.right(), y)), 0.0, hue::gray(34));
        painter.text(pos2(body.left() + 6.0, y - row / 2.0), Align2::LEFT_CENTER, note_name(pitch as f32), FontId::proportional(8.5), hue::dim());
    }
    for beat in 0..=16 {
        painter.vline(field.left() + beat as f32 * 4.0 * wide, field.y_range(), Stroke::new(if beat % 4 == 0 { 1.5 } else { 0.5 }, hue::grid()));
    }
    let now = said[16] as i64 - 1;
    let every_fill = [0, 2, 4, 8][s.get("fill") as usize];
    for (step, note) in line.iter().enumerate() {
        let Some((pitch, vel, tied)) = note else { continue };
        let y = field.bottom() - (pitch - low + 1) as f32 * row;
        let long = if *vel <= 0.21 { 0.4 } else if *tied { 1.0 } else { s.get("gate") };
        let cell = Rect::from_min_size(pos2(field.left() + step as f32 * wide, y), vec2((wide * long).max(2.0), row)).shrink2(vec2(0.0, (row * 0.12).min(2.0)));
        let fills = every_fill > 0 && (step / 16 + 1) % every_fill == 0 && step % 16 >= 12;
        let color = if fills { violet() } else if *vel <= 0.21 { hue::dim() } else { hue::lit() };
        let here = now == step as i64 % 16 && s.controller.playing();
        painter.rect_filled(cell, 1.5, shade(color, if here { 1.3 } else { 0.45 + 0.55 * *vel as f32 }));
    }
}

fn minds() -> [Color32; 4] {
    [hue::full(), green(), coming(), violet()]
}

/// Each mind is a wheel: its steps around, and the hits as full ones.
fn rings(s: &mut Screen, rect: Rect) {
    s.painter(rect).rect_filled(rect, 3.0, hue::pit());
    let values = doubles(s);
    let said = s.controller.said(s.id).to_vec();
    let wide = rect.width() / four_minds::MINDS as f32;
    let page = s.page.min(four_minds::MINDS - 1);
    for mind in 0..four_minds::MINDS {
        let cell = Rect::from_min_size(rect.min + vec2(mind as f32 * wide, 0.0), vec2(wide, rect.height())).shrink(3.0);
        let key = |what: &str| format!("m{}_{what}", mind + 1);
        let on = s.get(&key("on")) > 0.5;
        let (steps, hits, turned) = (s.get(&key("steps")) as i64, s.get(&key("hits")), s.get(&key("turn")));
        let r = s.handle(cell.center(), cell.size(), &format!("mind {}", mind + 1));
        if r.clicked() || r.drag_started() {
            s.choose(mind);
        }
        if r.dragged() {
            // up there are more hits, and to the side it turns
            let kept = Id::unique(("ring", s.id, mind));
            let from = s.ui.data(|d| d.get_temp::<(f32, f32)>(kept)).filter(|_| !r.drag_started()).unwrap_or((hits.min(steps as f32), turned));
            let moved = r.total_drag_delta().unwrap_or_default();
            s.ui.data_mut(|d| d.insert_temp(kept, from));
            let new = if moved.y.abs() > moved.x.abs() {
                (key("hits"), (from.0 - moved.y / 9.0).round().clamp(0.0, steps as f32), hits)
            } else {
                (key("turn"), (from.1 - moved.x / 12.0).round().rem_euclid(steps as f32), turned)
            };
            if new.1 != new.2 {
                let op = s.set(&new.0, new.1);
                s.drag(&format!("Mind {}", mind + 1), vec![op]);
            }
        }
        let color = if on { minds()[mind] } else { hue::gray(92) };
        let painter = s.painter(rect);
        painter.rect_filled(cell, 5.0, hue::gray(if page == mind { 38 } else if r.hovered() { 32 } else { 25 }));
        if page == mind {
            painter.rect_stroke(cell, 5.0, Stroke::new(1.5, shade(color, 0.8)), StrokeKind::Inside);
        }
        let center = cell.center() + vec2(0.0, 4.0);
        let radius = (cell.width().min(cell.height() - 26.0)) / 2.0 - 10.0;
        painter.circle_stroke(center, radius, Stroke::new(1.0, hue::gray(58)));
        let now = said[16 + mind] as i64 - 1;
        let at = |step: i64| {
            let angle = (step as f32 / steps as f32 - 0.25) * std::f32::consts::TAU;
            center + radius * vec2(angle.cos(), angle.sin())
        };
        // the hits joined show the figure that they make
        let places: Vec<Pos2> = (0..steps).filter(|k| four_minds::hit(&values, mind, *k).is_some()).map(at).collect();
        if places.len() > 1 {
            painter.add(eframe::egui::Shape::closed_line(places, Stroke::new(1.0, shade(color, 0.5))));
        }
        let size = (radius * 2.6 / steps as f32).clamp(2.5, 7.0);
        for step in 0..steps {
            let full = four_minds::hit(&values, mind, step).is_some();
            let here = now == step;
            painter.circle_filled(at(step), if here { size * 1.35 } else if full { size } else { size * 0.5 }, if here && full { hue::ink() } else if full { color } else { hue::gray(if here { 150 } else { 76 }) });
        }
        painter.text(center, Align2::CENTER_CENTER, format!("{} / {steps}", hits.min(steps as f32)), FontId::proportional(13.0), if on { hue::ink() } else { hue::dim() });
        let light = Rect::from_min_size(cell.min + vec2(6.0, 5.0), vec2(30.0, 15.0));
        if button(s, light, if on { "on" } else { "off" }, &format!("switch of mind {}", mind + 1), on) {
            let op = s.set(&key("on"), if on { 0.0 } else { 1.0 });
            s.actions.push(Action::Edit(format!("Mind {}", mind + 1), vec![op]));
            s.choose(mind);
        }
        r.on_hover_text("Drag up for more hits, and to the side to turn them");
    }
}

/// The first clip of the instrument, and what it has become in each turn.
fn thoughts(s: &mut Screen, rect: Rect, project: &Project) {
    let playing = s.controller.playing();
    let sounds = s.controller.said(s.id)[16] as usize;
    let back = [16, 2, 4, 8, 16][s.get("back") as usize];
    let (bar, body) = rect.split_top_bottom_at_y(rect.top() + 24.0);
    let bar = bar.with_max_y(bar.bottom() - 5.0);
    // while it plays it is seen as it sounds, and stopped, the turn that is chosen
    let turn = if playing { sounds } else { s.page.min(back - 1) };
    text(s.ui, bar.left_center() + vec2(2.0, 0.0), Align2::LEFT_CENTER, "Turn", 10.0, hue::dim());
    for i in 0..back {
        let cell = Rect::from_min_size(bar.min + vec2(36.0 + i as f32 * 29.0, 0.0), vec2(26.0, bar.height()));
        if button(s, cell, &(i + 1).to_string(), &format!("turn {}", i + 1), i == turn % back) {
            s.choose(i);
        }
    }
    let painter = s.painter(body);
    painter.rect_filled(body, 3.0, hue::pit());
    let field = body.shrink(6.0);
    let long = [8.0, 16.0, 32.0, 64.0][s.get("long") as usize] as f32;
    let owner = project.modules.iter().find(|m| project.players(&m.id).iter().any(|p| p.id == s.id));
    let notes: Vec<_> = owner
        .and_then(|m| m.clips.iter().find_map(|c| match &c.content {
            prodigee_core::project::Content::Notes(notes) if !notes.is_empty() => Some(notes),
            _ => None,
        }))
        .map(|notes| notes.iter().filter(|n| n.step < long).cloned().collect())
        .unwrap_or_default();
    if notes.is_empty() {
        painter.text(body.center(), Align2::CENTER_CENTER, "Here is seen what the notes of its first clip become", FontId::proportional(11.0), hue::dim());
        return;
    }
    let values = doubles(s);
    let mask = chords::scaled(s.get("scale") as usize, s.get("key") as u32);
    let now: Vec<_> = notes.iter().map(|n| {
        let is = mutator::becomes(&values, n.step.round() as i64 % long as i64, n.pitch, turn as i64);
        (n, is, mutator::pitch(mask, n.pitch, &is))
    }).collect();
    let all = || now.iter().flat_map(|(n, _, p)| [n.pitch as i32, *p]);
    let (low, high) = (all().min().unwrap() - 1, all().max().unwrap() + 1);
    let row = field.height() / (high - low + 1) as f32;
    let wide = field.width() / long;
    for beat in 0..=(long / 4.0) as usize {
        painter.vline(field.left() + beat as f32 * 4.0 * wide, field.y_range(), Stroke::new(if beat % 4 == 0 { 1.5 } else { 0.5 }, hue::grid()));
    }
    let place = |step: f32, pitch: i32, len: f32| {
        let y = field.bottom() - (pitch - low + 1) as f32 * row;
        Rect::from_min_size(pos2(field.left() + step * wide, y), vec2((len * wide - 1.0).max(2.0), (row - 0.5).clamp(1.5, 12.0)))
    };
    for (n, is, pitch) in now {
        let (step, len) = (n.step, n.len);
        let was = place(step, n.pitch as i32, len.min(long - step));
        let changed = pitch != n.pitch as i32;
        if is.gone || changed {
            painter.rect_stroke(was, 1.5, Stroke::new(1.0, hue::gray(84)), StrokeKind::Inside);
        }
        if is.gone {
            continue;
        }
        let vel = (n.vel * is.louder as f32).clamp(0.05, 1.0);
        painter.rect_filled(place(step, pitch, len.min(long - step)), 1.5, shade(if changed { hue::full() } else { green() }, 0.4 + 0.6 * vel));
        for (yes, after) in [(is.twice, 0.5), (is.more, 1.0)] {
            if yes && step + after < long {
                let up = if is.more && after == 1.0 && s.get("pitch") > 0.0 { chords::climb(mask, pitch, 2) } else { pitch };
                painter.rect_filled(place(step + after, up.min(high), 0.4), 1.0, violet());
            }
        }
    }
}

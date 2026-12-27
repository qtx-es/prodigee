//! The screens of what goes before an instrument: steps, a scale, a map of
//! drums, and the keys that go in and come out.

use super::samples::button;
use super::*;
use prodigee_core::modules::player::{arp, beat, chords, drummer, lanes, lit, steps};

const IN: Color32 = Color32::from_rgb(104, 170, 236);
const KEYS_TALL: f32 = 40.0;

pub fn height(kind: &str) -> f32 {
    match kind {
        "arp" | "lanes" => 214.0,
        "beat" => 226.0,
        "steps" => 250.0,
        "drummer" => 190.0,
        "chords" => 74.0,
        _ => KEYS_TALL + 6.0,
    }
}

pub fn show(s: &mut Screen) {
    let rect = s.rect;
    let (above, below) = rect.split_top_bottom_at_y(rect.bottom() - KEYS_TALL);
    match s.module.kind.as_str() {
        "arp" => arpeggio(s, above.with_max_y(above.bottom() - 6.0)),
        "lanes" => polymeter(s, above.with_max_y(above.bottom() - 6.0)),
        "beat" => buttons(s, above.with_max_y(above.bottom() - 6.0)),
        "steps" => sequence(s, above.with_max_y(above.bottom() - 6.0)),
        "drummer" => map(s, above.with_max_y(above.bottom() - 6.0)),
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
        let plain = if black(pitch) { Color32::from_gray(34) } else { Color32::from_gray(196) };
        painter.rect_filled(key, 1.0, if out { LIT } else { plain });
        if held {
            painter.rect_filled(key.with_min_y(key.bottom() - 9.0), 1.0, IN);
        }
        if pitch % 12 == 0 {
            painter.text(key.center_bottom() - vec2(0.0, 1.0), Align2::CENTER_BOTTOM, pitch / 12 - 1, FontId::proportional(8.0), Color32::from_gray(90));
        }
    }
}

fn arpeggio(s: &mut Screen, rect: Rect) {
    s.painter(rect).rect_filled(rect, 3.0, PIT);
    let length = s.get("length") as usize;
    let pattern = s.get("order") as usize == 6;
    let now = s.controller.said(s.id)[16] as usize;
    let names = 62.0;
    let wide = (rect.width() - names) / arp::STEPS as f32;
    let bars = 74.0;
    let row = (rect.height() - bars - 4.0) / 4.0;
    for (i, name) in ["Velocity", "Notes", "Move", "Tie"].into_iter().enumerate() {
        let y = if i == 0 { rect.top() + bars / 2.0 } else { rect.top() + bars + [0.0, 0.5 * row, 1.5 * row + 5.0, 2.5 * row + 5.0][i] };
        text(s.ui, pos2(rect.left() + 6.0, y), Align2::LEFT_CENTER, name, 9.5, if i == 0 || pattern || i == 3 { DIM } else { Color32::from_gray(84) });
    }
    for step in 0..arp::STEPS {
        let at = arp::FIRST + step * arp::EACH;
        let values: [f32; arp::EACH] = std::array::from_fn(|i| s.values[at + i]);
        let key = |i: usize| s.module.spec().params[at + i].key;
        let (on, inside) = (values[0] > 0.5, step < length);
        let column = Rect::from_min_size(pos2(rect.left() + names + step as f32 * wide, rect.top()), vec2(wide - 2.0, rect.height())).shrink2(vec2(0.0, 2.0));
        let faint = |c: Color32| if inside { c } else { shade(c, 0.35) };
        if now == step + 1 {
            s.painter(rect).rect_filled(column, 2.0, Color32::from_gray(54));
        } else if step % 4 == 0 {
            s.painter(rect).rect_filled(column, 2.0, Color32::from_gray(32));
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
        painter.rect_stroke(bar, 2.0, Stroke::new(1.0, if r.hovered() { LIT } else { faint(Color32::from_gray(76)) }), StrokeKind::Inside);
        if on {
            painter.rect_filled(bar.with_min_y(bar.bottom() - bar.height() * values[1]).shrink(2.0), 1.0, faint(LIT));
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
                let color = if set { Color32::from_rgb(96, 190, 150) } else { Color32::from_gray(50) };
                let color = if pattern { faint(color) } else { shade(color, 0.5) };
                s.painter(rect).rect_filled(cell.shrink(0.5), 1.0, if r.hovered() { shade(color, 1.4) } else { color });
                s.painter(rect).text(cell.center(), Align2::CENTER_CENTER, note + 1, FontId::proportional(8.0), if set { PIT } else { DIM });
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
        let color = if values[4] == 0.0 { DIM } else { LIT };
        s.painter(rect).text(cell.center(), Align2::CENTER_CENTER, shown, FontId::proportional(10.0), if pattern { faint(color) } else { shade(color, 0.5) });
        let tie = cell.translate(vec2(0.0, row));
        let r = s.handle(tie.center(), tie.size(), &format!("step {} tie", step + 1));
        if r.clicked() {
            let op = s.set(key(2), 1.0 - values[2]);
            s.actions.push(Action::Edit(format!("Tie of step {} of {}", step + 1, s.id), vec![op]));
        }
        let color = if values[2] > 0.5 { Color32::from_rgb(178, 132, 236) } else { Color32::from_gray(50) };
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
        painter.rect_filled(cell, 1.0, Color32::from_gray(if here { 58 } else { 34 }));
        painter.rect_filled(bar, 1.0, if on { shade(color, if here { 1.3 } else { 0.9 }) } else { Color32::from_gray(54) });
        if p.min < 0.0 && on {
            painter.text(cell.center_top() + vec2(0.0, 1.0), Align2::CENTER_TOP, format!("{:+}", s.values[first + step]), FontId::proportional(8.0), INK);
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
            s.painter(bar.expand(4.0)).rect_filled(line, 1.0, if sounds == Some(i) { INK } else { shade(LIT, 0.6) });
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
            "clear" => vec![0.0; count],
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

const HITS: [Color32; 3] = [LIT, Color32::from_rgb(226, 92, 70), Color32::from_rgb(150, 124, 74)];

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

    s.painter(body).rect_filled(body, 3.0, PIT);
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
        s.painter(label).rect_filled(label, 2.0, Color32::from_gray(if r.hovered() { 60 } else { 40 }));
        s.painter(label).text(label.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, s.module.spec().params[beat::NOTES + row].label, FontId::proportional(9.5), INK);
        r.on_hover_text(format!("{}: a click plays it", note_name(note)));
        for step in 0..beat::STEPS {
            let cell = Rect::from_min_size(pos2(field.left() + step as f32 * wide, y), vec2(wide, tall)).shrink(1.5);
            let (hit, flam) = state(s, row, step);
            let base = Color32::from_gray(if now == Some(step) { 74 } else if step / 4 % 2 == 0 { 48 } else { 38 });
            let color = hit.map_or(base, |h| HITS[h]);
            let color = if step < length { color } else { shade(color, 0.4) };
            let painter = s.painter(body);
            painter.rect_filled(cell, 2.0, if now == Some(step) && hit.is_some() { shade(color, 1.3) } else { color });
            if flam {
                painter.circle_filled(cell.right_top() + vec2(-6.0, 6.0), 2.5, if hit.is_some() { PIT } else { DIM });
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

    s.painter(body).rect_filled(body, 3.0, PIT);
    let shown = s.controller.said(s.id)[16] as usize;
    let now = if sounds == Some(page) && shown > 0 { (shown - 1) % length.max(1) } else { usize::MAX };
    let names = 62.0;
    let ties = 16.0;
    let part = (body.height() - ties) / 10.0;
    let mut y = body.top();
    let colors = [Color32::from_rgb(96, 190, 150), LIT, Color32::from_rgb(178, 132, 236), IN];
    for (lane, (name, tall)) in [("Note", part * 4.4), ("Velocity", part * 2.6), ("Tie", ties), ("Curve", part * 3.0)].into_iter().enumerate() {
        let row = Rect::from_min_size(pos2(body.left() + names, y), vec2(body.width() - names - 4.0, tall)).shrink2(vec2(0.0, 2.0));
        y += tall;
        text(s.ui, pos2(body.left() + 6.0, row.center().y), Align2::LEFT_CENTER, name, 9.5, DIM);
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
            let color = if on { colors[2] } else { Color32::from_gray(if r.hovered() { 66 } else { 44 }) };
            s.painter(row).rect_filled(cell, 2.0, if step < length { color } else { shade(color, 0.5) });
        }
    }
}

/// Four lanes that turn by themselves: bars that are drawn with the mouse, and at
/// the end of each one, where it goes back to its start.
fn polymeter(s: &mut Screen, rect: Rect) {
    s.painter(rect).rect_filled(rect, 3.0, PIT);
    let now = s.controller.said(s.id)[16] as i64;
    let names = 62.0;
    let wide = (rect.width() - names) / lanes::STEPS as f32;
    let tall = rect.height() / lanes::LANES as f32;
    let colors = [Color32::from_rgb(96, 190, 150), LIT, Color32::from_rgb(178, 132, 236), IN];
    for (lane, (name, key)) in [("Move", 'n'), ("Velocity", 'v'), ("Length", 'g'), ("Chance", 'c')].into_iter().enumerate() {
        let row = Rect::from_min_size(rect.min + vec2(names, lane as f32 * tall), vec2(rect.width() - names, tall)).shrink2(vec2(0.0, 2.0));
        text(s.ui, pos2(rect.left() + 6.0, row.center().y), Align2::LEFT_CENTER, name, 9.5, DIM);
        let length = s.get(&format!("{key}_len")) as usize;
        bars(s, row, name, lanes::FIRST + lane * lanes::STEPS, length, now.rem_euclid(length as i64) as usize, colors[lane]);
        let end = row.left() + length as f32 * wide;
        let r = s.handle(pos2(end, row.center().y), vec2(9.0, row.height()), &format!("end of {name}"));
        s.painter(rect.expand(3.0)).vline(end, row.y_range(), Stroke::new(if r.hovered() || r.dragged() { 3.0 } else { 2.0 }, INK));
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
        let color = if on { LIT } else { Color32::from_gray(46) };
        s.painter(rect).rect_filled(cell, 3.0, if r.hovered() { shade(color, 1.2) } else { color });
        s.painter(rect).text(cell.center(), Align2::CENTER_CENTER, prodigee_core::catalog::KEYS[pitch], FontId::proportional(11.0), if on { PIT } else { DIM });
        r.on_hover_text(if custom { "In the scale or not" } else { "Make a scale of one's own from this one" });
    }
}

fn map(s: &mut Screen, rect: Rect) {
    let side = rect.height();
    let pad = Rect::from_min_size(rect.min, vec2(side * 1.5, side));
    let painter = s.painter(rect);
    painter.rect_filled(pad, 3.0, PIT);
    for (name, x) in [("four on the floor", 0.03), ("hip hop, funk", 0.5), ("breaks", 0.97)] {
        let align = if x < 0.1 { Align2::LEFT_BOTTOM } else if x > 0.9 { Align2::RIGHT_BOTTOM } else { Align2::CENTER_BOTTOM };
        painter.text(pos2(pad.left() + x * pad.width(), pad.bottom() - 3.0), align, name, FontId::proportional(9.0), DIM);
    }
    painter.text(pad.left_top() + vec2(5.0, 3.0), Align2::LEFT_TOP, "busy", FontId::proportional(9.0), DIM);
    for i in 1..4 {
        painter.vline(pad.left() + pad.width() * i as f32 / 4.0, pad.y_range(), Stroke::new(1.0, GRID));
        painter.hline(pad.x_range(), pad.top() + pad.height() * i as f32 / 4.0, Stroke::new(1.0, GRID));
    }
    let r = s.handle(pad.center(), pad.size(), "map");
    if (r.dragged() || r.clicked())
        && let Some(p) = r.interact_pointer_pos()
    {
        let ops = vec![s.set("x", ((p.x - pad.left()) / pad.width()).clamp(0.0, 1.0)), s.set("y", ((pad.bottom() - p.y) / pad.height()).clamp(0.0, 1.0))];
        s.drag("Style", ops);
    }
    let at = pos2(pad.left() + s.get("x") * pad.width(), pad.bottom() - s.get("y") * pad.height());
    s.painter(pad).circle(at, 7.0, LIT, Stroke::new(1.5, INK));

    let grid = rect.with_min_x(pad.right() + 8.0);
    s.painter(rect).rect_filled(grid, 3.0, PIT);
    let values: Vec<f64> = s.values.iter().map(|x| *x as f64).collect();
    let now = s.controller.said(s.id)[16] as usize;
    let row = grid.height() / 4.0;
    for (drum, name) in ["kick", "snare", "hat", "perc"].into_iter().enumerate() {
        let hits = drummer::pattern(&values, drum);
        let line = Rect::from_min_size(grid.min + vec2(0.0, drum as f32 * row), vec2(grid.width(), row)).shrink2(vec2(4.0, 3.0));
        let painter = s.painter(grid);
        painter.text(line.left_center(), Align2::LEFT_CENTER, name, FontId::proportional(10.0), INK);
        let field = line.with_min_x(line.left() + 36.0);
        let wide = field.width() / hits.len() as f32;
        for (i, vel) in hits.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(field.left() + i as f32 * wide, field.top()), vec2(wide - 1.5, field.height()));
            painter.rect_filled(cell, 2.0, if now == i + 1 { Color32::from_gray(80) } else { Color32::from_gray(if i % 4 == 0 { 46 } else { 36 }) });
            if *vel > 0.0 {
                painter.rect_filled(cell.with_min_y(cell.bottom() - cell.height() * *vel as f32), 2.0, LIT);
            }
        }
    }
}

//! The screens of what plays many samples: a map of keys and velocities, the
//! shape of the chosen one with its handles, loops with their cuts, and pads.

use crate::hue;
use super::*;
use prodigee_core::library;
use prodigee_core::modules::beat_drum;
use prodigee_core::modules::pads::{EACH, FIRST, PADS};
use prodigee_core::project::{Looping, Zone};
use prodigee_core::take::Take;

fn on() -> Color32 {
    hue::rgb(96, 190, 150)
}
fn place_of() -> Color32 {
    hue::rgb(104, 170, 236)
}
const ROW: f32 = 20.0;

pub fn height(kind: &str) -> f32 {
    match kind {
        "sampler" => 262.0,
        "slicer" => 150.0,
        "elastic" => 164.0,
        "pads" => 168.0,
        _ => 120.0,
    }
}

pub(super) fn show(s: &mut Screen, takes: &Takes) {
    match s.module.kind.as_str() {
        "sampler" => sampler(s, takes),
        "slicer" => slicer(s, takes),
        "elastic" => elastic(s, takes),
        "pads" => pads(s, takes),
        _ => curves(s),
    }
}

/// How new samples enter in a module of zones. `part` is the chosen pad.
pub fn ops_to_add(module: &Module, takes: &Takes, names: &[String], part: usize) -> Vec<Op> {
    let id = &module.id;
    let mut zones = module.zones.clone();
    let mut ops = Vec::new();
    let new = names.iter().filter_map(|name| Some((name.clone(), takes.get(name)?)));
    match module.kind.as_str() {
        "pads" => {
            for (i, (take, _)) in new.enumerate().take_while(|(i, _)| part + i < PADS) {
                let key = FIRST + (part + i) as u8;
                zones.retain(|z| !(z.low == key && z.high == key));
                zones.push(Zone { take, root: key as f32, low: key, high: key, ..Zone::default() });
                ops.push(Op::set(id, &format!("p{}_sound", part + i + 1), 0.0));
            }
        }
        // each one to the piece that its name says, or to the first that has none
        "beat_drum" => {
            for (take, _) in new {
                let mut keys = beat_drum::pieces(&take).to_vec();
                if keys.is_empty() {
                    let free = beat_drum::PADS.iter().find(|p| !zones.iter().any(|z| (z.low..=z.high).contains(&p.1)));
                    keys.extend(free.map(|p| p.1));
                }
                zones.retain(|z| !(z.low == z.high && keys.contains(&z.low)));
                zones.extend(keys.into_iter().map(|key| Zone { take: take.clone(), root: key as f32, low: key, high: key, ..Zone::default() }));
            }
        }
        "slicer" | "elastic" => {
            for (name, take) in new {
                let root = take.pitch().filter(|_| module.kind == "elastic").unwrap_or(60.0);
                let zone = Zone { take: name, root, slices: take.onsets(0.5), ..Zone::default() };
                if zones.len() == 8 {
                    let at = part.min(7);
                    zones[at] = zone;
                } else {
                    zones.push(zone);
                }
            }
            ops.push(Op::set(id, "slot", zones.len() as f32));
        }
        _ => {
            let mut plain = zones.iter().map(|z| z.high.saturating_add(1)).max().unwrap_or(36).clamp(24, 127);
            let mut heard = false;
            for (name, take) in new {
                match take.pitch() {
                    Some(root) => {
                        heard = true;
                        zones.push(Zone { take: name, root, ..Zone::default() });
                    }
                    // what has no note goes to one key
                    None if names.len() > 1 => {
                        zones.push(Zone { take: name, root: plain as f32, low: plain, high: plain, ..Zone::default() });
                        plain = plain.saturating_add(1).min(127);
                    }
                    None => zones.push(Zone { take: name, ..Zone::default() }),
                }
            }
            if heard && zones.len() > 1 {
                spread(&mut zones, takes);
            }
        }
    }
    zones.truncate(module.spec().zones);
    ops.insert(0, Op::Zones { id: id.clone(), zones });
    ops
}

/// Each root takes the keys that are nearer to it than to the others. Those of
/// the same root go by how loud they are or, if they are alike, take turns.
fn spread(zones: &mut [Zone], takes: &Takes) {
    let mut roots: Vec<u8> = zones.iter().map(|z| z.root.round() as u8).collect();
    roots.sort_unstable();
    roots.dedup();
    for (i, root) in roots.iter().enumerate() {
        let low = if i == 0 { 0 } else { (roots[i - 1] + root) / 2 + 1 };
        let high = roots.get(i + 1).map_or(127, |next| (root + next) / 2);
        let mut same: Vec<&mut Zone> = zones.iter_mut().filter(|z| z.root.round() as u8 == *root).collect();
        let loud = |z: &Zone| takes.get(&z.take).map_or(0.0, |t| t.peaks.iter().fold(0f32, |a, b| a.max(*b)));
        same.sort_by(|a, b| loud(a).total_cmp(&loud(b)));
        let n = same.len();
        let apart = n > 1 && loud(same[n - 1]) > loud(same[0]) * 1.2;
        for (k, z) in same.into_iter().enumerate() {
            (z.low, z.high) = (low, high);
            (z.soft, z.hard) = if apart { (k as f32 / n as f32, (k + 1) as f32 / n as f32) } else { (0.0, 1.0) };
            z.turn = (n > 1 && !apart) as u8;
        }
    }
}

/// Without the folder that those of the library have.
fn short(take: &str) -> &str {
    take.strip_prefix(library::MARK).unwrap_or(take)
}

/// What a recording of a kit of the library is.
fn piece(zone: &Zone) -> Option<&'static str> {
    let sound = library::library().sounds.iter().find(|s| s.kit && zone.take.strip_prefix(library::MARK).and_then(|t| t.split('/').next()) == Some(&s.key))?;
    let key = sound.zones.iter().find(|z| z.take == zone.take)?.low;
    sound.pieces.iter().find(|p| p.1 == key).map(|p| p.0.as_str())
}

fn change(s: &mut Screen, what: &str, drag: bool, zones: Vec<Zone>) {
    let ops = vec![Op::Zones { id: s.id.into(), zones }];
    let what = format!("{what} of {}", s.id);
    s.actions.push(if drag { Action::Drag(what, ops) } else { Action::Edit(what, ops) });
}

pub(super) fn button(s: &mut Screen, rect: Rect, label: &str, name: &str, lit: bool) -> bool {
    let r = s.handle(rect.center(), rect.size(), name);
    s.ui.painter().rect_filled(rect, 3.0, if lit { shade(hue::full(), 0.8) } else { Color32::from_black_alpha(140) });
    s.ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, if r.hovered() { hue::lit() } else { hue::gray(80) }), StrokeKind::Inside);
    text(s.ui, rect.center(), Align2::CENTER_CENTER, label, 10.0, if lit { hue::pit() } else { hue::ink() });
    r.clicked()
}

fn wave(s: &Screen, rect: Rect, take: &Take, alpha: u8) {
    let painter = s.painter(rect);
    let n = take.peaks.len() as f32;
    let mut x = rect.left();
    while x < rect.right() {
        let at = |x: f32| ((x - rect.left()) / rect.width() * n) as usize;
        let (from, to) = (at(x), (at(x + 1.0)).max(at(x) + 1));
        // of a short one, its samples: the peaks would be steps
        let one = |x: f32| ((x - rect.left()) / rect.width() * take.left.len() as f32) as usize;
        let peak = if n > 2.0 * rect.width() {
            take.peaks.get(from..to.min(take.peaks.len())).map_or(0.0, |p| p.iter().fold(0f32, |m, x| m.max(*x)))
        } else {
            let every = ((n * 256.0 / rect.width()) as usize / 64).max(1);
            (one(x)..(one(x + 1.0)).max(one(x) + 1).min(take.left.len())).step_by(every).fold(0f32, |m, i| m.max(take.left[i].abs()).max(take.right[i].abs()))
        };
        let tall = (peak.min(1.0).powf(0.7) * rect.height() * 0.46).max(0.5);
        painter.vline(x + 0.5, rect.center().y - tall..=rect.center().y + tall, Stroke::new(1.0, hue::veil(alpha)));
        x += 1.0;
    }
}

/// A line across the sample, to drag. Returns its new place, from 0 to 1.
fn mark(s: &mut Screen, rect: Rect, at: f32, name: &str, color: Color32, top: bool) -> (Option<f32>, Response) {
    let x = rect.left() + at * rect.width();
    let grip = pos2(x, if top { rect.top() + 6.0 } else { rect.bottom() - 6.0 });
    let r = s.handle(grip, vec2(11.0, 13.0), name);
    let hot = r.hovered() || r.dragged();
    let painter = s.painter(rect.expand2(vec2(6.0, 0.0)));
    painter.vline(x, rect.y_range(), Stroke::new(if hot { 2.0 } else { 1.0 }, color));
    painter.rect_filled(Rect::from_center_size(grip, vec2(8.0, 10.0)), 2.0, color);
    let new = s.moved(&r).map(|d| (at + d.x / rect.width()).clamp(0.0, 1.0));
    (new, r.on_hover_cursor(CursorIcon::ResizeHorizontal))
}

/// The shape of a zone with where it starts, ends and goes round.
fn shape(s: &mut Screen, rect: Rect, zones: &[Zone], at: usize, takes: &Takes) {
    s.painter(rect).rect_filled(rect, 3.0, hue::pit());
    let zone = &zones[at];
    let Some(take) = takes.get(&zone.take) else {
        text(s.ui, rect.center(), Align2::CENTER_CENTER, format!("{} is not in this project", zone.take), 11.0, hue::dim());
        return;
    };
    wave(s, rect, take, 170);
    let x = |k: f32| rect.left() + k * rect.width();
    for (a, b) in [(0.0, zone.start), (zone.end, 1.0)] {
        s.painter(rect).rect_filled(Rect::from_x_y_ranges(x(a)..=x(b), rect.y_range()), 0.0, Color32::from_black_alpha(150));
    }
    let mut marks = vec![("start", zone.start, hue::lit(), true), ("end", zone.end, hue::lit(), true)];
    if zone.looping != Looping::Off {
        s.painter(rect).rect_filled(Rect::from_x_y_ranges(x(zone.loop_start)..=x(zone.loop_end), rect.y_range()), 0.0, place_of().gamma_multiply(0.16));
        marks.extend([("loop start", zone.loop_start, place_of(), false), ("loop end", zone.loop_end, place_of(), false)]);
    }
    for (name, value, color, top) in marks {
        if let (Some(new), _) = mark(s, rect, value, &format!("sample {name}"), color, top) {
            let mut zones = zones.to_vec();
            let z = &mut zones[at];
            *match name {
                "start" => &mut z.start,
                "end" => &mut z.end,
                "loop start" => &mut z.loop_start,
                _ => &mut z.loop_end,
            } = new;
            change(s, name, true, zones);
        }
    }
    text(s.ui, rect.left_bottom() + vec2(5.0, -3.0), Align2::LEFT_BOTTOM, format!("{}  {:.2} s", zone.take, take.seconds()), 9.0, hue::dim());
}

/// The numbers of a zone, in a row.
fn fields(s: &mut Screen, rect: Rect, zones: &[Zone], at: usize, keys: bool) {
    let mut zone = zones[at].clone();
    let mut held = false;
    let mut chosen = false;
    {
        let id = s.id;
        let mut x = rect.left();
        let mut number = |ui: &mut Ui, label: &str, wide: f32, drag: DragValue| {
            text(ui, pos2(x, rect.center().y), Align2::LEFT_CENTER, label, 9.0, hue::dim());
            let named = ui.painter().layout_no_wrap(label.into(), FontId::proportional(9.0), hue::dim()).size().x + 3.0;
            let r = ui.push_id((id, label), |ui| ui.put(Rect::from_min_size(pos2(x + named, rect.top()), vec2(wide, rect.height())), drag)).inner;
            x += named + wide + 7.0;
            held |= r.changed();
            called(r, label.trim());
        };
        let ui = &mut *s.ui;
        ui.spacing_mut().interact_size = vec2(20.0, rect.height());
        ui.style_mut().override_font_id = Some(FontId::proportional(10.5));
        let note = |x: f64, _: std::ops::RangeInclusive<usize>| note_name(x as f32);
        if keys {
            number(ui, "Root", 52.0, DragValue::new(&mut zone.root).range(0.0..=127.0).speed(0.05).custom_formatter(note));
            number(ui, "Keys", 34.0, DragValue::new(&mut zone.low).range(0..=127).speed(0.2).custom_formatter(note));
            number(ui, "to", 34.0, DragValue::new(&mut zone.high).range(0..=127).speed(0.2).custom_formatter(note));
            number(ui, "Vel", 34.0, DragValue::new(&mut zone.soft).range(0.0..=1.0).speed(0.005).fixed_decimals(2));
            number(ui, "to ", 34.0, DragValue::new(&mut zone.hard).range(0.0..=1.0).speed(0.005).fixed_decimals(2));
        }
        number(ui, "Gain", 40.0, DragValue::new(&mut zone.gain).range(-60.0..=24.0).speed(0.1).fixed_decimals(1));
        number(ui, "Pan", 38.0, DragValue::new(&mut zone.pan).range(-1.0..=1.0).speed(0.01).fixed_decimals(2));
        if keys {
            number(ui, "Turn", 24.0, DragValue::new(&mut zone.turn).range(0..=32).speed(0.05));
            number(ui, "Choke", 24.0, DragValue::new(&mut zone.choke).range(0..=32).speed(0.05));
        }
        ui.reset_style();
    }
    let right = |n: f32, wide: f32| Rect::from_min_size(pos2(rect.right() - n - wide, rect.top()), vec2(wide, rect.height()));
    let name = match zone.looping {
        Looping::Off => "no loop",
        Looping::Forward => "loop",
        Looping::PingPong => "ping-pong",
        Looping::Held => "until up",
    };
    if button(s, right(54.0, 60.0), name, "sample looping", zone.looping != Looping::Off) {
        zone.looping = match zone.looping {
            Looping::Off => Looping::Forward,
            Looping::Forward => Looping::PingPong,
            Looping::PingPong => Looping::Held,
            Looping::Held => Looping::Off,
        };
        chosen = true;
    }
    if button(s, right(0.0, 50.0), "reverse", "sample reverse", zone.reverse) {
        zone.reverse ^= true;
        chosen = true;
    }
    if held || chosen {
        let mut zones = zones.to_vec();
        zones[at] = zone;
        change(s, "Sample", !chosen, zones);
    }
}

fn empty(s: &mut Screen, rect: Rect, what: &str) {
    s.painter(rect).rect_filled(rect, 3.0, hue::pit());
    text(s.ui, rect.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, what, 12.0, hue::dim());
    let r = Rect::from_center_size(rect.center() + vec2(0.0, 12.0), vec2(90.0, 20.0));
    if button(s, r, "Load a file…", "load", false) {
        s.actions.push(Action::Sample(s.id.into(), Vec::new(), s.page));
    }
}

fn sampler(s: &mut Screen, takes: &Takes) {
    let zones = s.module.zones.clone();
    if zones.is_empty() {
        return empty(s, s.rect, "Drop files here: each one goes to the keys of its note");
    }
    let at = s.page.min(zones.len() - 1);
    let (map, rest) = s.rect.split_top_bottom_at_y(s.rect.top() + 128.0);
    let (bar, rest) = rest.split_top_bottom_at_y(rest.top() + ROW + 8.0);
    s.painter(map).rect_filled(map, 3.0, hue::pit());
    let area = map.with_max_y(map.bottom() - 14.0);
    let wide = area.width() / 128.0;
    let x = |key: f32| area.left() + key * wide;
    for key in 0..128u8 {
        let black = [1, 3, 6, 8, 10].contains(&(key % 12));
        let r = Rect::from_min_max(pos2(x(key as f32) + 0.5, area.bottom() + 1.0), pos2(x(key as f32 + 1.0) - 0.5, map.bottom()));
        s.painter(map).rect_filled(r, 0.0, hue::gray(if black { 50 } else { 180 }));
        if key % 12 == 0 {
            s.painter(map).vline(x(key as f32), area.y_range(), Stroke::new(1.0, hue::grid()));
            s.painter(map).text(pos2(x(key as f32) + 2.0, area.top() + 1.0), Align2::LEFT_TOP, format!("C{}", key as i32 / 12 - 1), FontId::proportional(8.0), hue::gray(100));
        }
    }
    let place = |z: &Zone| Rect::from_min_max(pos2(x(z.low as f32), area.bottom() - z.hard * area.height()), pos2(x(z.high as f32 + 1.0), area.bottom() - z.soft * area.height()));
    // the chosen one is on top of the others
    let order: Vec<usize> = (0..zones.len()).filter(|i| *i != at).chain([at]).collect();
    for i in order {
        let r = place(&zones[i]);
        let chosen = i == at;
        let body = s.handle(r.center(), r.size().max(vec2(4.0, 4.0)), &format!("zone {}", i + 1));
        if body.clicked() || body.drag_started() {
            s.choose(i);
        }
        let color = if chosen { hue::lit() } else { place_of() };
        s.painter(area).rect_filled(r.shrink(0.5), 2.0, color.gamma_multiply(if chosen { 0.35 } else { 0.16 }));
        s.painter(area).rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.0, if body.hovered() { hue::ink() } else { color }), StrokeKind::Inside);
        let root = x(zones[i].root + 0.5);
        s.painter(area.intersect(r)).vline(root, r.y_range(), Stroke::new(1.0, color.gamma_multiply(0.7)));
        if r.width() > 30.0 || chosen {
            s.painter(area.intersect(r)).text(r.left_center() + vec2(3.0, 0.0), Align2::LEFT_CENTER, short(&zones[i].take), FontId::proportional(9.0), hue::ink());
        }
        if chosen {
            // its edges change the keys and the velocities; its middle takes it to others
            let keep = body.id.with("rest");
            let edges = [("low key", r.left_center(), vec2(7.0, r.height())), ("high key", r.right_center(), vec2(7.0, r.height())), ("low velocity", r.center_bottom(), vec2(r.width(), 6.0)), ("high velocity", r.center_top(), vec2(r.width(), 6.0))];
            for (n, (name, pos, size)) in edges.into_iter().enumerate() {
                let e = s.handle(pos, size, name).on_hover_cursor(if n < 2 { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical });
                if e.dragged() && let Some(p) = e.interact_pointer_pos() {
                    let mut zones = zones.clone();
                    let z = &mut zones[i];
                    let key = ((p.x - area.left()) / wide).clamp(0.0, 128.0);
                    let vel = ((area.bottom() - p.y) / area.height()).clamp(0.0, 1.0);
                    match n {
                        0 => z.low = (key.round() as u8).min(z.high),
                        1 => z.high = (key.round() as u8).saturating_sub(1).max(z.low),
                        2 => z.soft = vel.min(z.hard - 0.01).max(0.0),
                        _ => z.hard = vel.max(z.soft + 0.01),
                    }
                    if zones[i] != s.module.zones[i] {
                        change(s, name, true, zones);
                    }
                }
            }
            if body.dragged() {
                let rest = s.ui.data(|d| d.get_temp::<f32>(keep)).filter(|_| !body.drag_started()).unwrap_or(0.0) + body.drag_delta().x / wide;
                let z = &zones[i];
                let by = (rest.trunc() as i32).clamp(-(z.low as i32), 127 - z.high as i32);
                s.ui.data_mut(|d| d.insert_temp(keep, rest - rest.trunc()));
                if by != 0 {
                    let mut zones = zones.clone();
                    let z = &mut zones[i];
                    (z.low, z.high, z.root) = ((z.low as i32 + by) as u8, (z.high as i32 + by) as u8, z.root + by as f32);
                    change(s, "Keys", true, zones);
                }
            }
        }
    }
    let bar = Rect::from_min_size(bar.min + vec2(0.0, 5.0), vec2(bar.width(), ROW - 2.0));
    let mut left = bar.left();
    let mut place = |wide: f32| {
        left += wide + 5.0;
        Rect::from_min_size(pos2(left - wide - 5.0, bar.top()), vec2(wide, bar.height()))
    };
    if button(s, place(80.0), "Add files…", "load", false) {
        s.actions.push(Action::Sample(s.id.into(), Vec::new(), at));
    }
    if button(s, place(110.0), "Spread by its note", "spread", false) {
        let mut zones = zones.clone();
        spread(&mut zones, takes);
        change(s, "Keys", false, zones);
    }
    if button(s, place(64.0), "Hear pitch", "tune", false)
        && let Some(root) = takes.get(&zones[at].take).and_then(|t| t.pitch())
    {
        let mut zones = zones.clone();
        zones[at].root = root;
        change(s, "Root", false, zones);
    }
    if button(s, place(64.0), "Duplicate", "duplicate", false) && zones.len() < s.module.spec().zones {
        let mut zones = zones.clone();
        zones.insert(at + 1, zones[at].clone());
        change(s, "Samples", false, zones);
        s.choose(at + 1);
    }
    if button(s, place(56.0), "Remove", "remove", false) {
        let mut zones = zones.clone();
        zones.remove(at);
        change(s, "Samples", false, zones);
    }
    text(s.ui, bar.right_center(), Align2::RIGHT_CENTER, format!("{} of {}", at + 1, zones.len()), 10.0, hue::dim());
    let rest = rest.with_max_y(rest.bottom() - 2.0);
    let (body, row) = rest.split_top_bottom_at_y(rest.bottom() - ROW);
    shape(s, body.with_max_y(body.bottom() - 4.0), &zones, at, takes);
    fields(s, row, &zones, at, true);
}

/// Eight slots and the cuts of the chosen one. Returns which it is, if there is
/// something to draw below.
fn slots(s: &mut Screen, bar: Rect, zones: &[Zone], takes: &Takes) -> Option<usize> {
    let at = (s.get("slot") as usize - 1).min(zones.len() - 1);
    for i in 0..8 {
        let r = Rect::from_min_size(bar.min + vec2(i as f32 * 27.0, 0.0), vec2(24.0, bar.height() - 2.0));
        if i < zones.len() {
            if button(s, r, &format!("{}", i + 1), &format!("slot {}", i + 1), i == at) {
                let op = s.set("slot", i as f32 + 1.0);
                s.actions.push(Action::Edit(format!("Slot of {}", s.id), vec![op]));
            }
        } else if i == zones.len() && button(s, r, "+", "load", false) {
            s.actions.push(Action::Sample(s.id.into(), Vec::new(), i));
        }
    }
    if button(s, Rect::from_min_size(bar.right_top() - vec2(56.0, 0.0), vec2(56.0, bar.height() - 2.0)), "Remove", "remove", false) {
        let mut zones = zones.to_vec();
        zones.remove(at);
        change(s, "Loops", false, zones);
        return None;
    }
    let Some(take) = takes.get(&zones[at].take) else { return Some(at) };
    let keep = Id::unique(("keen", s.id));
    let mut keen = s.ui.data(|d| d.get_temp::<f32>(keep)).unwrap_or(0.5);
    let r = Rect::from_min_size(bar.min + vec2(232.0, 0.0), vec2(150.0, bar.height() - 2.0));
    let slider = s.ui.put(r, Slider::new(&mut keen, 0.0..=1.0).show_value(false)).on_hover_text("How weak a hit can be to be cut");
    slider.widget_info(|| WidgetInfo::labeled(Role::Slider, true, format!("{} keen", s.id)));
    if slider.changed() {
        s.ui.data_mut(|d| d.insert_temp(keep, keen));
        let mut zones = zones.to_vec();
        zones[at].slices = take.onsets(keen);
        change(s, "Cuts", true, zones);
    }
    for (i, parts) in [8, 16, 32].into_iter().enumerate() {
        let r = Rect::from_min_size(bar.min + vec2(396.0 + i as f32 * 58.0, 0.0), vec2(55.0, bar.height() - 2.0));
        if button(s, r, &format!("{parts} equal"), &format!("{parts} equal"), false) {
            let mut zones = zones.to_vec();
            zones[at].slices = (0..parts).map(|k| k as f32 / parts as f32).collect();
            change(s, "Cuts", false, zones);
        }
    }
    text(s.ui, bar.right_center() - vec2(64.0, 1.0), Align2::RIGHT_CENTER, format!("{} slices", zones[at].slices.len().max(1)), 10.0, hue::dim());
    Some(at)
}

/// The sample of the slot with its ends, its loop and its cuts, and where it is.
fn elastic(s: &mut Screen, takes: &Takes) {
    let zones = s.module.zones.clone();
    if zones.is_empty() {
        return empty(s, s.rect, "Drop a sample here: its time and its pitch go apart");
    }
    let (bar, body) = s.rect.split_top_bottom_at_y(s.rect.top() + ROW);
    let Some(at) = slots(s, bar, &zones, takes) else { return };
    let (body, row) = body.split_top_bottom_at_y(body.bottom() - ROW);
    let body = body.with_max_y(body.bottom() - 3.0);
    shape(s, body, &zones, at, takes);
    fields(s, row, &zones, at, true);
    let painter = s.painter(body);
    if s.get("plays") == 1.0 {
        for cut in &zones[at].slices {
            painter.vline(body.left() + cut * body.width(), body.y_range(), Stroke::new(1.0, place_of().gamma_multiply(0.5)));
        }
    }
    let said = s.controller.said(s.id);
    if said[1] as usize == at + 1 {
        painter.vline(body.left() + said[0] * body.width(), body.y_range(), Stroke::new(2.0, on()));
    }
}

fn slicer(s: &mut Screen, takes: &Takes) {
    let zones = s.module.zones.clone();
    if zones.is_empty() {
        return empty(s, s.rect, "Drop a loop here: it is cut where its hits are");
    }
    let (bar, body) = s.rect.split_top_bottom_at_y(s.rect.top() + ROW);
    let Some(at) = slots(s, bar, &zones, takes) else { return };
    let Some(take) = takes.get(&zones[at].take) else { return shape(s, body, &zones, at, takes) };
    let cuts = zones[at].slices.clone();
    let body = body.with_max_y(body.bottom() - 2.0);
    s.painter(body).rect_filled(body, 3.0, hue::pit());
    let x = |k: f32| body.left() + k * body.width();
    let now = s.controller.said(s.id)[0] as usize;
    let whole = s.handle(body.center(), body.size(), "loop");
    for (i, from) in cuts.iter().enumerate() {
        let r = Rect::from_x_y_ranges(x(*from)..=x(cuts.get(i + 1).copied().unwrap_or(1.0)), body.y_range());
        if now == i + 1 {
            s.painter(body).rect_filled(r, 0.0, on().gamma_multiply(0.4));
        } else if i % 2 == 1 {
            s.painter(body).rect_filled(r, 0.0, hue::veil(8));
        }
    }
    wave(s, body, take, 170);
    // a click hears a slice and a double one cuts it there
    if let Some(p) = whole.interact_pointer_pos() {
        let k = ((p.x - body.left()) / body.width()).clamp(0.0, 1.0);
        if whole.double_clicked() {
            let mut zones = zones.clone();
            zones[at].slices.push(k);
            change(s, "Cuts", false, zones);
        } else if whole.clicked() && s.get("plays") == 0.0 {
            let slice = cuts.iter().filter(|c| **c <= k).count().max(1) - 1;
            s.actions.push(Action::Preview(s.id.into(), (s.get("first") as usize + slice).min(127) as u8));
        }
    }
    for (i, cut) in cuts.iter().enumerate().skip(1) {
        let (new, r) = mark(s, body, *cut, &format!("cut {i}"), hue::lit(), true);
        if let Some(new) = new {
            let mut zones = zones.clone();
            // between those at its sides, which can be very near
            let (a, b) = (cuts[i - 1], cuts.get(i + 1).copied().unwrap_or(1.0));
            let gap = 0.0005f32.min((b - a) / 2.0);
            zones[at].slices[i] = new.min(b - gap).max(a + gap);
            change(s, "Cuts", true, zones);
        } else if r.double_clicked() || r.secondary_clicked() {
            let mut zones = zones.clone();
            zones[at].slices.remove(i);
            change(s, "Cuts", false, zones);
        }
    }
    text(s.ui, body.left_bottom() + vec2(5.0, -3.0), Align2::LEFT_BOTTOM, format!("{}  {:.2} s", zones[at].take, take.seconds()), 9.0, hue::dim());
}

fn pads(s: &mut Screen, takes: &Takes) {
    let at = s.page.min(PADS - 1);
    let said = s.controller.said(s.id);
    let (grid, side) = s.rect.split_left_right_at_x(s.rect.left() + 400.0);
    let cell = vec2(grid.width() / 4.0, (grid.height() - 4.0) / 4.0);
    let spec = s.module.spec();
    let zones = s.module.zones.clone();
    for pad in 0..PADS {
        // the first one is below, at the left
        let r = Rect::from_min_size(grid.min + vec2((pad % 4) as f32 * cell.x, (3 - pad / 4) as f32 * cell.y), cell).shrink(2.0);
        let touch = s.handle(r.center(), r.size(), &format!("pad {}", pad + 1));
        if touch.drag_started() || touch.clicked() {
            s.choose(pad);
            s.actions.push(Action::Preview(s.id.into(), FIRST + pad as u8));
        }
        let glow = said[pad].clamp(0.0, 1.0);
        let base = hue::gray(if touch.hovered() { 66 } else { 52 });
        s.ui.painter().rect_filled(r, 4.0, base.lerp_to_gamma(hue::full(), glow));
        s.ui.painter().rect_stroke(r, 4.0, Stroke::new(if pad == at { 2.0 } else { 1.0 }, if pad == at { hue::lit() } else { hue::gray(90) }), StrokeKind::Inside);
        let sound = s.values[pad * EACH];
        let key = FIRST + pad as u8;
        let name = if sound == 0.0 { zones.iter().find(|z| (z.low..=z.high).contains(&key)).map_or("empty".into(), |z| piece(z).map_or_else(|| short(&z.take).to_string(), str::to_string)) } else { spec.params[pad * EACH].show(sound) };
        let color = if glow > 0.5 { hue::pit() } else { hue::ink() };
        s.painter(r.shrink(4.0)).text(r.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, name, FontId::proportional(11.0), color);
        s.painter(r).text(r.right_bottom() - vec2(5.0, 3.0), Align2::RIGHT_BOTTOM, note_name(key as f32), FontId::proportional(8.5), if glow > 0.5 { hue::pit() } else { hue::dim() });
    }
    let side = side.with_min_x(side.left() + 10.0).with_max_y(side.bottom() - 4.0);
    let key = FIRST + at as u8;
    let own = zones.iter().position(|z| (z.low..=z.high).contains(&key));
    text(s.ui, side.left_top() + vec2(0.0, 8.0), Align2::LEFT_CENTER, format!("Pad {}", at + 1), 13.0, hue::lit());
    if button(s, Rect::from_min_size(side.min + vec2(60.0, 0.0), vec2(80.0, ROW - 2.0)), "Load a file…", "load", false) {
        s.actions.push(Action::Sample(s.id.into(), Vec::new(), at));
    }
    let (body, row) = side.with_min_y(side.top() + ROW + 4.0).split_top_bottom_at_y(side.bottom() - ROW);
    if let Some(zone) = own.filter(|_| s.values[at * EACH] == 0.0) {
        shape(s, body.with_max_y(body.bottom() - 4.0), &zones, zone, takes);
        fields(s, row, &zones, zone, false);
    } else {
        let area = body.with_max_y(side.bottom());
        s.painter(area).rect_filled(area, 3.0, hue::pit());
        text(s.ui, area.center(), Align2::CENTER_CENTER, "Made by calculation. A WAV can be dropped here to play it instead", 11.0, hue::dim());
    }
}

/// Two rows of steps that go up and down from the middle.
fn curves(s: &mut Screen) {
    let now = s.controller.said(s.id)[0] as usize;
    let length = s.get("length") as usize;
    let tall = (s.rect.height() - 6.0) / 2.0;
    for (row, name) in ["a", "b"].into_iter().enumerate() {
        let area = Rect::from_min_size(s.rect.min + vec2(20.0, row as f32 * (tall + 4.0)), vec2(s.rect.width() - 20.0, tall));
        s.painter(area).rect_filled(area, 3.0, hue::pit());
        text(s.ui, area.left_center() - vec2(12.0, 0.0), Align2::CENTER_CENTER, name.to_uppercase(), 13.0, hue::lit());
        let wide = area.width() / 16.0;
        // dragging draws over all the steps that it passes
        let r = s.handle(area.center(), area.size(), &format!("curve {name}"));
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged() || r.clicked()) {
            let from = if r.drag_started() { s.ui.input(|i| i.pointer.press_origin()).unwrap_or(p) } else { p - r.drag_delta() };
            let at = |x: f32| (((x - area.left()) / wide).max(0.0) as usize).min(15);
            // also those that a fast hand jumps over
            let ops = (at(from.x.min(p.x))..=at(from.x.max(p.x))).map(|step| {
                let x = (area.left() + (step as f32 + 0.5) * wide).clamp(from.x.min(p.x), from.x.max(p.x));
                let y = if (p.x - from.x).abs() < 1.0 { p.y } else { from.y + (p.y - from.y) * (x - from.x) / (p.x - from.x) };
                let value = ((area.center().y - y) / (area.height() * 0.46)).clamp(-1.0, 1.0);
                let value = if value.abs() < 0.06 { 0.0 } else { (value * 48.0).round() / 48.0 };
                s.set(&format!("{name}{}", step + 1), value)
            });
            let ops = ops.collect();
            s.drag(&format!("Curve {name}"), ops);
        } else if r.secondary_clicked() && let Some(p) = r.interact_pointer_pos() {
            let step = (((p.x - area.left()) / wide) as usize).min(15);
            let op = s.set(&format!("{name}{}", step + 1), 0.0);
            s.actions.push(Action::Edit(format!("Curve {name} of {}", s.id), vec![op]));
        }
        let painter = s.painter(area);
        for step in 0..16 {
            let value = s.values[row * 16 + step];
            let column = Rect::from_min_size(area.min + vec2(step as f32 * wide, 0.0), vec2(wide, tall)).shrink2(vec2(1.5, 0.0));
            if now == step + 1 {
                painter.rect_filled(column, 0.0, hue::gray(58));
            } else if step % 4 == 0 {
                painter.rect_filled(column, 0.0, hue::gray(34));
            }
            let to = area.center().y - value * area.height() * 0.46;
            let color = if row == 0 { hue::full() } else { place_of() };
            painter.rect_filled(Rect::from_two_pos(pos2(column.left(), area.center().y - 1.0), pos2(column.right(), if value == 0.0 { area.center().y + 1.0 } else { to })), 1.0, if step < length { color } else { shade(color, 0.3) });
        }
    }
}

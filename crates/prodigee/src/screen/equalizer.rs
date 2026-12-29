//! The equalizer: its curve over the sound. Double click where there is nothing
//! to make a band there, drag it, and turn the wheel over it for its Q. With
//! Shift the curve is drawn by hand, and with Ctrl the peaks of the sound can be
//! taken with the mouse.

use crate::hue;
use super::*;
use crate::hand::Now;
use crate::rack::control;
use super::draw::{fit, has_gain, has_slope, ops_to_put, response};
use prodigee_core::modules::equalizer::{BANDS, EACH, OUTPUT, param};
use prodigee_core::take::Takes;

pub const TALL: f32 = 460.0;
const PANEL: f32 = 72.0;
const TOP: f32 = 17.0;
const RANGES: [f32; 4] = [3.0, 6.0, 12.0, 30.0];
type Values = [f32; EACH];

fn color(band: usize) -> Color32 {
    let colors = [
        hue::rgb(228, 92, 78),
        hue::rgb(236, 158, 62),
        hue::rgb(222, 206, 84),
        hue::rgb(118, 204, 112),
        hue::rgb(92, 178, 228),
        hue::rgb(178, 132, 236),
    ];
    colors[band % 6].lerp_to_gamma(hue::bright(), (band / 6) as f32 * 0.2)
}

/// The name of the note nearest to a frequency.
fn note(freq: f32) -> String {
    let near = midi(freq).round() as i32;
    let name = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][near.rem_euclid(12) as usize];
    format!("{name}{}", near.div_euclid(12) - 1)
}

fn midi(freq: f32) -> f32 {
    69.0 + 12.0 * (freq / 440.0).log2()
}

/// What the person sees and has in hand, which is not in the song.
#[derive(Clone)]
struct View {
    chosen: Vec<usize>,
    range: f32,
    before: bool,
    after: bool,
    /// Keeps the highest that sounded.
    freeze: bool,
    piano: bool,
    against: Option<String>,
    /// A curve that is being drawn.
    sketch: Vec<Pos2>,
    /// The corner of a box that is choosing bands.
    corner: Option<Pos2>,
    /// The band that was made from a peak, while the mouse has it.
    grabbed: Option<usize>,
    /// The other of the two versions, and whether what sounds is the second.
    other: Option<Vec<f32>>,
    second: bool,
}

impl Default for View {
    fn default() -> Self {
        View { chosen: Vec::new(), range: 12.0, before: true, after: true, freeze: false, piano: false, against: None, sketch: Vec::new(), corner: None, grabbed: None, other: None, second: false }
    }
}

const IN_HAND: &str = "equalizer in hand";

/// The key Delete takes away the chosen bands. To be called before others can
/// take the key.
pub fn keys(ctx: &Context, project: &Project, actions: &mut Vec<Action>) {
    let Some(id) = ctx.data(|d| d.get_temp::<String>(Id::unique(IN_HAND))) else { return };
    let Some(module) = project.module(&id).filter(|m| m.kind == "equalizer") else { return };
    let view_id = Id::unique(("equalizer view", id.as_str()));
    let Some(mut view) = ctx.data(|d| d.get_temp::<View>(view_id)) else { return };
    view.chosen.retain(|b| module.get(param(*b, 0)) > 0.5);
    if view.chosen.is_empty() || ctx.text_edit_focused() {
        return;
    }
    if crate::keys::hit(ctx, crate::keys::Do::Remove) {
        actions.push(Action::Edit(format!("Remove bands of {id}"), view.chosen.drain(..).map(|b| Op::set(&id, param(b, 0).key, 0.0)).collect()));
        ctx.data_mut(|d| d.insert_temp(view_id, view));
    }
}

/// Peaks of the spectrum: where they are and how wide, in octaves.
fn peaks(levels: &[f32], freqs: &[f32]) -> Vec<(usize, f32)> {
    let mut found: Vec<(usize, f32, f32)> = Vec::new();
    for i in 6..levels.len().saturating_sub(6) {
        let near = &levels[i - 6..=i + 6];
        if levels[i] < -62.0 || near.iter().any(|x| *x > levels[i]) || near[..6].contains(&levels[i]) {
            continue;
        }
        let wide = levels.len() / 14;
        let (from, to) = (i.saturating_sub(wide), (i + wide).min(levels.len()));
        let around = levels[from..to].iter().sum::<f32>() / (to - from) as f32;
        let over = levels[i] - around;
        if over > 4.0 {
            // as wide as where it falls 6 dB
            let left = (0..i).rev().find(|k| levels[*k] < levels[i] - 6.0).unwrap_or(0);
            let right = (i..levels.len()).find(|k| levels[*k] < levels[i] - 6.0).unwrap_or(levels.len() - 1);
            found.push((i, (freqs[right] / freqs[left]).log2(), over));
        }
    }
    found.sort_by(|a, b| b.2.total_cmp(&a.2));
    found.truncate(8);
    found.into_iter().map(|(i, wide, _)| (i, wide)).collect()
}

pub fn show(s: &mut Screen, project: &Project, takes: &Takes) {
    let view_id = Id::unique(("equalizer view", s.id));
    let mut view: View = s.ui.data(|d| d.get_temp(view_id)).unwrap_or_default();
    let had = view.chosen.clone();
    let panel = s.rect.with_min_y(s.rect.bottom() - 2.0 * PANEL - 6.0);
    let all = s.rect.with_max_y(panel.top() - 6.0);
    let rect = if view.piano { all.with_max_y(all.bottom() - 16.0) } else { all };
    let id = s.id.to_string();
    let title = |band: usize| format!("Band {} of {id}", band + 1);
    let set = |band: usize, which: usize, value: f32| {
        let p = param(band, which);
        Op::set(&id, p.key, p.clean(value))
    };
    let put = |band: usize, new: &Values| -> Vec<Op> { (0..EACH).map(|i| set(band, i, new[i])).collect() };
    let values = s.values.clone();
    let of = |band: usize| -> Values { std::array::from_fn(|i| values[band * EACH + i]) };
    let there = |band: usize| values[band * EACH] > 0.5;
    let free = || (0..BANDS).filter(|b| !there(*b));
    let bands: Vec<usize> = (0..BANDS).filter(|b| there(*b)).collect();
    view.chosen.retain(|b| there(*b) || view.grabbed == Some(*b));

    // as much as the highest band needs
    let most = bands.iter().filter(|b| has_gain(of(**b)[1])).map(|b| of(*b)[3].abs()).fold(view.range, f32::max);
    let range = RANGES.into_iter().find(|r| *r >= most).unwrap_or(30.0);
    let width = s.grid(rect);
    let y_of = |db: f32| rect.center().y - db / range * rect.height() / 2.0;
    let gain_at = |y: f32| (rect.center().y - y) / (rect.height() / 2.0) * range;
    let per = 2.0 * range / rect.height();
    let painter = s.painter(rect);
    for i in -3..=3 {
        let db = range * i as f32 / 4.0;
        painter.hline(rect.x_range(), y_of(db), Stroke::new(1.0, if i == 0 { hue::gray(74) } else { hue::grid() }));
    }

    // under the points, all the rest of the screen
    let floor = s.ui.interact(rect, Id::unique(("floor", s.id)), Sense::click_and_drag());
    floor.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} screen")));
    let keys = s.ui.input(|i| i.modifiers);

    let (xs, freqs) = width.points();
    let line = |all: &[f32], y: &dyn Fn(f32) -> f32| -> Vec<Pos2> { xs.iter().zip(all).map(|(x, db)| pos2(*x, y(*db).clamp(rect.top() - 5.0, rect.bottom() + 5.0))).collect() };
    let after = s.falling("after", &s.controller.sound(s.id), &freqs);
    if view.after {
        for (x, db) in xs.windows(2).zip(&after) {
            painter.rect_filled(Rect::from_min_max(pos2(x[0], place(rect, *db)), pos2(x[1], rect.bottom())), 0.0, hue::sound());
        }
    }
    let before = s.falling("before", &s.controller.sound_before(s.id), &freqs);
    if view.before {
        painter.add(Shape::line(line(&before, &|db| place(rect, db)), Stroke::new(1.0, hue::gray(110))));
    }
    let frozen = Id::unique(("frozen", s.id));
    if view.freeze {
        let old: Vec<f32> = s.ui.data(|d| d.get_temp(frozen)).unwrap_or_default();
        let top: Vec<f32> = after.iter().zip(old.iter().chain(std::iter::repeat(&-120.0))).map(|(a, b)| a.max(*b)).collect();
        painter.add(Shape::line(line(&top, &|db| place(rect, db)), Stroke::new(1.3, hue::rgb(110, 190, 220))));
        s.ui.data_mut(|d| d.insert_temp(frozen, top));
    } else {
        s.ui.data_mut(|d| d.remove::<Vec<f32>>(frozen));
    }

    // another track over it, and where they cover each other
    if let Some(other) = view.against.clone().filter(|other| project.module(other).is_some()) {
        let levels = s.falling("against", &s.controller.sound(&other), &freqs);
        for ((x, a), b) in xs.windows(2).zip(&after).zip(&levels) {
            // both loud, and neither far over the other
            let clash = ((a.min(*b) + 46.0) / 14.0).clamp(0.0, 1.0) * (1.0 - (a - b).abs() / 12.0).clamp(0.0, 1.0);
            if clash > 0.02 {
                painter.rect_filled(Rect::from_min_max(pos2(x[0], place(rect, a.min(*b))), pos2(x[1], rect.bottom())), 0.0, hue::rgb(214, 66, 46).gamma_multiply(clash * 0.75));
            }
        }
        painter.add(Shape::line(line(&levels, &|db| place(rect, db)), Stroke::new(1.3, hue::rgb(236, 150, 70))));
    } else {
        view.against = None;
    }

    // where the dynamic bands are now
    let scale = s.get("scale");
    let moves = s.controller.said(s.id);
    let mut now = values.clone();
    (0..BANDS).for_each(|b| now[b * EACH + 3] += moves[b] / scale.max(0.05));
    for &band in &bands {
        let p = of(band);
        let all = response(&now, Some(band), &freqs);
        let picked = view.chosen.contains(&band);
        let tint = if p[0] > 1.5 { hue::gray(110) } else { color(band) };
        if all.iter().any(|db| db.abs() > 0.05) {
            let points = line(&all, &y_of);
            let fill = tint.gamma_multiply(if picked { 0.22 } else { 0.08 });
            for w in points.windows(2) {
                painter.add(Shape::convex_polygon(vec![w[0], w[1], pos2(w[1].x, y_of(0.0)), pos2(w[0].x, y_of(0.0))], fill, Stroke::NONE));
            }
            painter.add(Shape::line(points, Stroke::new(1.0, shade(tint, if picked { 1.0 } else { 0.6 }))));
        }
        if p[6].abs() > 0.05 && has_gain(p[1]) {
            // up to where it can move
            let mut far = values.clone();
            far[band * EACH + 3] += p[6];
            let points = line(&response(&far, Some(band), &freqs), &y_of);
            painter.extend(if p[12] > 0.5 { Shape::dotted_line(&points, tint, 4.0, 1.2) } else { Shape::dashed_line(&points, Stroke::new(1.0, tint), 3.0, 3.0) });
        }
    }
    painter.add(Shape::line(line(&response(&now, None, &freqs), &y_of), Stroke::new(2.0, hue::ink())));
    for i in [-3, -2, -1, 0, 1, 2, 3] {
        let db = range * i as f32 / 4.0;
        painter.text(pos2(rect.right() - 3.0, y_of(db)), Align2::RIGHT_BOTTOM, format!("{db}"), FontId::proportional(9.0), shade(hue::dim(), 0.9));
    }

    // what is done to a band is done to all of those chosen with it
    let with = |view: &View, band: usize| -> Vec<usize> { if view.chosen.contains(&band) { view.chosen.clone() } else { vec![band] } };
    let clipboard = Id::unique("equalizer bands");
    for &band in &bands {
        let p = of(band);
        let gains = has_gain(p[1]);
        let at = pos2(width.x(p[2]), y_of(if gains { p[3] } else { 0.0 }).clamp(rect.top() + 9.0, rect.bottom() - 9.0));
        let r = s.handle(at, Vec2::splat(20.0), &format!("band {}", band + 1));
        let picked = view.chosen.contains(&band);
        let fill = if p[0] > 1.5 { hue::gray(90) } else { color(band) };
        painter.circle(at, if picked { 9.5 } else { 8.0 }, fill, Stroke::new(if picked { 2.5 } else { 1.5 }, if picked || r.hovered() || r.dragged() { hue::ink() } else { hue::pit() }));
        let label = ["", "M", "S", "L", "R"][p[5] as usize];
        painter.text(at, Align2::CENTER_CENTER, format!("{}{label}", band + 1), FontId::proportional(if label.is_empty() { 10.0 } else { 8.5 }), hue::pit());
        if r.clicked() && keys.command {
            if picked { view.chosen.retain(|b| *b != band) } else { view.chosen.push(band) }
        } else if r.clicked() || (r.drag_started() || r.secondary_clicked()) && !picked {
            view.chosen = vec![band];
        }
        let all = with(&view, band);
        if r.double_clicked() {
            s.actions.push(Action::Edit(title(band), vec![set(band, 3, 0.0), set(band, 6, 0.0)]));
        } else if let Some(delta) = s.moved(&r) {
            // to the notes of the piano, if it is there
            let to = width.freq(at.x + delta.x);
            let times = to / p[2];
            let mut ops = Vec::new();
            for &b in &all {
                let q = of(b);
                if keys.alt && has_gain(q[1]) {
                    // how far the sound moves it
                    ops.push(set(b, 6, q[6] - delta.y * per));
                    continue;
                }
                ops.push(set(b, 2, q[2] * times));
                if has_gain(q[1]) {
                    ops.push(set(b, 3, q[3] - delta.y * per));
                }
            }
            s.actions.push(Action::Drag(title(band), ops));
        }
        if r.drag_stopped() && view.piano && !keys.alt {
            let ops = all.iter().map(|b| set(*b, 2, 440.0 * ((midi(of(*b)[2]).round() - 69.0) / 12.0).exp2())).collect();
            s.actions.push(Action::Drag(title(band), ops));
        }
        if r.hovered() {
            // the rack does not move under it
            let turn = s.ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta)).y;
            if turn != 0.0 {
                let ops = all.iter().map(|b| set(*b, 4, of(*b)[4] * (turn / 120.0).exp())).collect();
                s.actions.push(Action::Drag(format!("Q of band {} of {id}", band + 1), ops));
            }
        }
        let loud = freqs.iter().zip(&before).find(|(f, _)| **f >= p[2]).map_or(-30.0, |(f, db)| db - 4.5 * (f / 1000.0).log2());
        r.context_menu(|ui| {
            ui.set_min_width(150.0);
            // to write a number, click on it
            for (which, name) in [(2, "Freq"), (3, "Gain"), (4, "Q")] {
                if which == 3 && !gains {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.label(name);
                    let q = param(band, which);
                    let mut value = p[which];
                    let speed = if which == 3 { 0.1 } else { value as f64 * 0.01 };
                    if ui.add(DragValue::new(&mut value).range(q.min..=q.max).speed(speed).max_decimals(2).suffix(format!(" {}", q.unit))).changed() {
                        s.actions.push(Action::Drag(title(band), vec![set(band, which, value)]));
                    }
                });
            }
            for (which, name) in [(1, "Type"), (8, "Slope"), (5, "Where")] {
                if which == 8 && !has_slope(p[1]) {
                    continue;
                }
                ui.menu_button(name, |ui| {
                    let q = param(band, which);
                    for i in 0..=q.max as usize {
                        if ui.selectable_label(p[which] as usize == i, q.show(i as f32)).clicked() {
                            s.actions.push(Action::Edit(title(band), all.iter().map(|b| set(*b, which, i as f32)).collect()));
                        }
                    }
                });
            }
            ui.separator();
            let mut item = |ui: &mut Ui, name: &str, ops: &mut dyn FnMut() -> Vec<Op>| {
                if ui.button(name).clicked() {
                    s.actions.push(Action::Edit(format!("{name}: {id}"), ops()));
                }
            };
            if gains {
                let toward = if p[3] > 0.0 { 6.0 } else { -6.0 };
                if p[6] == 0.0 {
                    // it listens from a little under how loud the sound is there
                    item(ui, "Make it dynamic", &mut || all.iter().flat_map(|b| [set(*b, 6, toward), set(*b, 7, (loud - 4.0).clamp(-60.0, -6.0))]).collect());
                    item(ui, "Make it spectral", &mut || all.iter().flat_map(|b| [set(*b, 6, toward), set(*b, 12, 1.0), set(*b, 13, 1.0)]).collect());
                } else {
                    item(ui, "Make it still", &mut || all.iter().flat_map(|b| [set(*b, 6, 0.0), set(*b, 12, 0.0)]).collect());
                }
                item(ui, "Turn its gain around", &mut || all.iter().flat_map(|b| [set(*b, 3, -of(*b)[3]), set(*b, 6, -of(*b)[6])]).collect());
            }
            if p[5] == 0.0 && let Some(new) = free().next() {
                for (name, a, b) in [("Split in left and right", 3.0, 4.0), ("Split in middle and sides", 1.0, 2.0)] {
                    item(ui, name, &mut || {
                        let mut copy = p;
                        copy[5] = b;
                        let mut ops = vec![set(band, 5, a)];
                        ops.extend(put(new, &copy));
                        ops
                    });
                }
            }
            item(ui, if p[0] > 1.5 { "Use it" } else { "Bypass" }, &mut || all.iter().map(|b| set(*b, 0, if p[0] > 1.5 { 1.0 } else { 2.0 })).collect());
            if ui.button("Copy").clicked() {
                let copied: Vec<Values> = all.iter().map(|b| of(*b)).collect();
                ui.data_mut(|d| d.insert_temp(clipboard, copied));
            }
            if ui.button("Remove").clicked() {
                s.actions.push(Action::Edit(format!("Remove bands of {id}"), all.iter().map(|b| set(*b, 0, 0.0)).collect()));
            }
        });
        if r.dragged() {
            let below = at.y < rect.center().y;
            let text = format!("{}  {}  {}", param(band, 2).show(p[2]), note(p[2]), param(band, 3).show(p[3]));
            painter.text(at + vec2(0.0, if below { 14.0 } else { -14.0 }), if below { Align2::CENTER_TOP } else { Align2::CENTER_BOTTOM }, text, FontId::proportional(11.0), hue::ink());
        } else {
            r.on_hover_text(format!("{} ({}), {}, Q {}", param(band, 2).show(p[2]), note(p[2]), param(band, 3).show(p[3]), param(band, 4).show(p[4])));
        }
    }

    // over the empty part
    let pointer = s.ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p));
    if (keys.command || view.grabbed.is_some()) && (floor.hovered() || floor.dragged()) {
        let found = peaks(&before, &freqs);
        let near = pointer.and_then(|at| found.iter().copied().filter(|(i, _)| (xs[*i] - at.x).abs() < 24.0).min_by(|a, b| (xs[a.0] - at.x).abs().total_cmp(&(xs[b.0] - at.x).abs())));
        if view.grabbed.is_none() {
            for (i, _) in &found {
                let at = pos2(xs[*i], place(rect, before[*i]));
                painter.circle_stroke(at, if near.is_some_and(|n| n.0 == *i) { 7.0 } else { 4.0 }, Stroke::new(1.5, hue::lit()));
                painter.text(at - vec2(0.0, 8.0), Align2::CENTER_BOTTOM, format!("{:.0}", freqs[*i]), FontId::proportional(9.5), hue::lit());
            }
        }
        if floor.drag_started() && let Some((i, wide)) = near && let Some(band) = free().next() {
            let mut new: Values = std::array::from_fn(|i| param(band, i).default);
            (new[0], new[1], new[2], new[4]) = (1.0, 0.0, freqs[i], (1.4 / wide.max(0.05)).clamp(0.7, 12.0));
            s.actions.push(Action::Drag(format!("Take a peak in {id}"), put(band, &new)));
            (view.grabbed, view.chosen) = (Some(band), vec![band]);
        }
    }
    if let Some(band) = view.grabbed {
        if floor.dragged() && there(band) && floor.drag_delta().y != 0.0 {
            s.actions.push(Action::Drag(format!("Take a peak in {id}"), vec![set(band, 3, of(band)[3] - floor.drag_delta().y * per)]));
        }
        if !floor.dragged() {
            view.grabbed = None;
        }
    } else if let Some(at) = pointer.filter(|_| floor.dragged()) {
        if floor.drag_started() {
            // a drag starts late, when the mouse is already far
            let from = s.ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
            view.sketch = if keys.shift { vec![from] } else { Vec::new() };
            view.corner = (!keys.shift).then_some(from);
        }
        if view.corner.is_none() {
            view.sketch.push(at);
            painter.add(Shape::line(view.sketch.clone(), Stroke::new(3.0, hue::lit())));
        }
    }
    if let Some(corner) = view.corner {
        let to = pointer.unwrap_or(corner);
        let area = Rect::from_two_pos(corner, to);
        painter.rect(area, 0.0, hue::lit().gamma_multiply(0.1), Stroke::new(1.0, hue::lit()), StrokeKind::Inside);
        view.chosen = bands.iter().copied().filter(|b| {
            let p = of(*b);
            area.contains(pos2(width.x(p[2]), y_of(if has_gain(p[1]) { p[3] } else { 0.0 })))
        }).collect();
    }
    if !floor.dragged() {
        view.corner = None;
        let drawn = std::mem::take(&mut view.sketch);
        if drawn.len() > 4 {
            let new = sketched(&drawn, width, &gain_at, &values);
            let places: Vec<usize> = free().collect();
            view.chosen = places.iter().copied().take(new.len()).collect();
            s.actions.push(Action::Edit(format!("Draw the curve of {id}"), ops_to_put(&id, &new, places)));
        }
    }
    if floor.double_clicked()
        && let Some(at) = floor.interact_pointer_pos()
        && let Some(band) = free().next()
    {
        let (freq, gain) = (width.freq(at.x), gain_at(at.y));
        // near the ends, what is usually needed there
        let (kind, slope) = match freq {
            ..35.0 => (3.0, 3.0),
            ..75.0 => (1.0, 1.0),
            17000.0.. => (4.0, 3.0),
            8500.0.. => (2.0, 1.0),
            _ => (0.0, 1.0),
        };
        let mut new: Values = std::array::from_fn(|i| param(band, i).default);
        (new[0], new[1], new[2], new[3], new[4], new[8]) = (1.0, kind, freq, if has_gain(kind) { gain } else { 0.0 }, 0.8, slope);
        s.actions.push(Action::Edit(format!("New band in {id}"), put(band, &new)));
        // it is not there until the next frame
        (view.chosen, view.grabbed) = (vec![band], Some(band));
    } else if floor.clicked() {
        view.chosen.clear();
    }
    floor.context_menu(|ui| {
        let copied: Vec<Values> = ui.data(|d| d.get_temp(clipboard)).unwrap_or_default();
        if ui.add_enabled(!copied.is_empty(), Button::new("Paste bands")).clicked() {
            s.actions.push(Action::Edit(format!("Paste bands in {id}"), copied.iter().zip(free()).flat_map(|(p, b)| put(b, p)).collect()));
        }
        if ui.button("Choose all").clicked() {
            view.chosen = bands.clone();
        }
        if ui.button("Remove all").clicked() {
            s.actions.push(Action::Edit(format!("Remove bands of {id}"), bands.iter().map(|b| set(*b, 0, 0.0)).collect()));
        }
    });
    if bands.is_empty() && view.sketch.is_empty() {
        painter.text(rect.center_top() + vec2(0.0, 40.0), Align2::CENTER_CENTER, "Double click to make a band", FontId::proportional(13.0), hue::dim());
        painter.text(rect.center_top() + vec2(0.0, 58.0), Align2::CENTER_CENTER, "Shift: draw the curve.   Ctrl: take the peaks of the sound", FontId::proportional(11.0), shade(hue::dim(), 0.75));
    }

    if view.piano {
        piano(s, all.with_min_y(rect.bottom() + 1.0), &bands.iter().map(|b| (*b, of(*b)[2])).collect::<Vec<_>>());
    }
    tools(s, rect, &mut view, project, takes);
    controls(s, panel, &mut view, Now::new(project, s.controller));
    // what the key Delete takes away: the bands that were touched last
    let hand = Id::unique(IN_HAND);
    let mine = s.ui.data(|d| d.get_temp::<String>(hand)).as_deref() == Some(s.id);
    if s.ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| s.rect.contains(p))) || !had.iter().all(|b| view.chosen.contains(b)) || had.len() != view.chosen.len() {
        s.ui.data_mut(|d| d.insert_temp(hand, s.id.to_string()));
    } else if mine && s.ui.input(|i| i.pointer.any_pressed()) {
        s.ui.data_mut(|d| d.remove_temp::<String>(hand));
    }
    s.ui.data_mut(|d| d.insert_temp(view_id, view));
}

/// The bands that make the difference between the curve that there is and the one
/// that was drawn by hand. Where nothing was drawn, all stays the same.
fn sketched(drawn: &[Pos2], width: Width, gain_at: &dyn Fn(f32) -> f32, values: &[f32]) -> Vec<[f32; 4]> {
    let mut path: Vec<(f32, f32)> = drawn.iter().map(|p| (p.x, gain_at(p.y))).collect();
    path.sort_by(|a, b| a.0.total_cmp(&b.0));
    let freqs: Vec<f32> = (0..96).map(|i| 22.0 * 860f32.powf(i as f32 / 95.0)).collect();
    let have = response(values, None, &freqs);
    let (want, weight): (Vec<f32>, Vec<f32>) = freqs.iter().zip(have).map(|(f, have)| {
        let x = width.x(*f);
        let after = path.partition_point(|p| p.0 < x);
        if after == 0 || after == path.len() {
            // its ends go on for a little
            let (end, gain) = if after == 0 { path[0] } else { path[path.len() - 1] };
            return if (end - x).abs() < 12.0 { (gain - have, 1.0) } else { (0.0, 0.25) };
        }
        let (a, b) = (path[after - 1], path[after]);
        (a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0).max(1e-3) - have, 1.0)
    }).unzip();
    fit(&freqs, &want, &weight, 8)
}

/// The keys under the frequencies.
fn piano(s: &Screen, rect: Rect, bands: &[(usize, f32)]) {
    let width = Width(rect);
    let painter = s.painter(rect);
    painter.rect_filled(rect, 0.0, hue::gray(205));
    let x = |note: f32| width.x(440.0 * ((note - 69.0) / 12.0).exp2());
    for key in 15..=136 {
        let (a, b) = (x(key as f32 - 0.5), x(key as f32 + 0.5));
        if matches!(key % 12, 1 | 3 | 6 | 8 | 10) {
            painter.rect_filled(Rect::from_min_max(pos2(a, rect.top()), pos2(b, rect.bottom() - 5.0)), 0.0, hue::gray(30));
        } else if matches!(key % 12, 0 | 5) {
            painter.vline(a, rect.y_range(), Stroke::new(1.0, hue::gray(120)));
        }
        if key % 12 == 0 && key >= 24 {
            painter.text(pos2(a + 1.0, rect.bottom()), Align2::LEFT_BOTTOM, format!("C{}", key / 12 - 1), FontId::proportional(7.5), hue::gray(70));
        }
    }
    for (band, freq) in bands {
        painter.circle(pos2(width.x(*freq), rect.center().y), 4.0, color(*band), Stroke::new(1.0, hue::pit()));
    }
}

/// The menus over the curve.
fn tools(s: &mut Screen, rect: Rect, view: &mut View, project: &Project, takes: &Takes) {
    let id = s.id.to_string();
    let mut x = rect.left() + 6.0;
    let mut button = |s: &mut Screen, name: &str, shown: &str, wide: f32, lit: bool| {
        let area = Rect::from_min_size(pos2(x, rect.top() + 5.0), vec2(wide, TOP));
        x += wide + 4.0;
        let r = s.ui.interact(area, Id::unique((name, s.id)), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} {name}")));
        s.ui.painter().rect_filled(area, 3.0, Color32::from_black_alpha(170));
        s.ui.painter().rect_stroke(area, 3.0, Stroke::new(1.0, if r.hovered() { hue::lit() } else { hue::gray(70) }), StrokeKind::Inside);
        s.ui.painter().with_clip_rect(area).text(area.center(), Align2::CENTER_CENTER, shown, FontId::proportional(10.0), if lit { hue::lit() } else { hue::ink() });
        r
    };
    let sounding = |m: &&Module| m.id != id && matches!(m.kind.as_str(), "channel" | "output");
    let shown = view.against.as_ref().map_or("Compare with…".to_string(), |a| format!("against {a}"));
    let r = button(s, "against", &shown, 120.0, view.against.is_some());
    Popup::menu(&r.on_hover_text("Draws another module over this one; in red, where they cover each other")).show(|ui| {
        let mut option = |ui: &mut Ui, name: &str, to: Option<String>| {
            if ui.selectable_label(view.against == to, name).clicked() {
                view.against = to;
            }
        };
        option(ui, "nothing", None);
        if let Some(cable) = project.cable_to(&id, "sidechain") {
            option(ui, &format!("the sidechain, {}", cable.from.module), Some(cable.from.module.clone()));
        }
        for m in project.modules.iter().filter(sounding) {
            option(ui, &m.id, Some(m.id.clone()));
        }
    });
    let r = button(s, "match", "Match…", 58.0, false);
    Popup::menu(&r.on_hover_text("Finds the bands that give this sound the balance of another, instead of those that there are")).show(|ui| {
        ui.label(RichText::new("Sound like").color(hue::dim()).size(11.0));
        let mut option = |ui: &mut Ui, name: &str| {
            if ui.button(name).clicked() {
                s.actions.push(Action::Match(id.clone(), name.into()));
            }
        };
        for m in project.modules.iter().filter(sounding) {
            option(ui, &m.id);
        }
        let mut names: Vec<_> = takes.keys().collect();
        names.sort();
        if !names.is_empty() {
            ui.separator();
        }
        for name in names {
            option(ui, name);
        }
    });
    let r = button(s, "view", "View", 44.0, view.freeze);
    Popup::menu(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.horizontal(|ui| {
            for range in RANGES {
                ui.selectable_value(&mut view.range, range, format!("±{range}"));
            }
        });
        ui.checkbox(&mut view.before, "What comes in");
        ui.checkbox(&mut view.after, "What goes out");
        ui.checkbox(&mut view.freeze, "Keep the highest");
        ui.checkbox(&mut view.piano, "Piano, and points on its notes");
    });
    let (params, values) = (s.module.spec().params, s.values.clone());
    let change = |to: &[f32]| -> Vec<Op> { params.iter().zip(to).zip(&values).filter(|((_, a), b)| a != b).map(|((p, a), _)| Op::set(&id, p.key, *a)).collect() };
    // two versions, to choose with the ears
    let other = view.other.clone();
    let r = button(s, "versions", if view.second { "A  [B]" } else { "[A]  B" }, 44.0, view.second);
    if r.on_hover_text("Two versions of this equalizer: go from one to the other").clicked() {
        let now = view.other.replace(s.values.clone());
        view.second = !view.second;
        if let Some(to) = now {
            let ops = change(&to);
            s.actions.push(Action::Edit(format!("Version {} of {id}", if view.second { "B" } else { "A" }), ops));
        }
    }
    if other.is_some() {
        let r = button(s, "copy version", if view.second { "B to A" } else { "A to B" }, 44.0, false);
        if r.on_hover_text("The other version becomes like this one").clicked() {
            view.other = Some(s.values.clone());
        }
    }
}

/// Those of the band that is chosen, and those of the output.
fn controls(s: &mut Screen, panel: Rect, view: &mut View, now: Now) {
    let params = s.module.spec().params;
    let (upper, lower) = (panel.with_max_y(panel.top() + PANEL), panel.with_min_y(panel.bottom() - PANEL));
    let chosen = view.chosen.first().copied().filter(|b| s.values[b * EACH] > 0.5);
    let name = match (chosen, view.chosen.len()) {
        (None, _) => "NO BAND CHOSEN".to_string(),
        (Some(b), 1) => format!("BAND {}", b + 1),
        (Some(_), n) => format!("{n} BANDS"),
    };
    let cell = |rect: Rect, x: f32, wide: f32| Rect::from_min_size(rect.min + vec2(x, 16.0), vec2(wide, 54.0));
    let plate = |s: &Screen, rect: Rect, name: &str| {
        s.ui.painter().rect_filled(rect, 3.0, Color32::from_black_alpha(50));
        text(s.ui, rect.center_top() + vec2(0.0, 2.0), Align2::CENTER_TOP, name, 9.5, hue::dim());
    };
    let outputs = &params[OUTPUT..];
    let out = lower.with_max_x(lower.left() + outputs.len() as f32 * 62.0 + 8.0);
    plate(s, out, "OUTPUT");
    for (i, p) in outputs.iter().enumerate() {
        control(s.ui, cell(out, 4.0 + i as f32 * 62.0, 62.0), s.module, p, now, s.actions);
    }
    let split = upper.left() + 420.0;
    let (still, dynamic) = (upper.with_max_x(split - 6.0), upper.with_min_x(split));
    plate(s, still, &name);
    plate(s, dynamic, "DYNAMICS");
    let Some(band) = chosen else {
        text(s.ui, still.center() + vec2(0.0, 6.0), Align2::CENTER_CENTER, "Double click over the sound makes a band. Click on one to change it here", 11.0, hue::dim());
        text(s.ui, dynamic.center() + vec2(0.0, 6.0), Align2::CENTER_CENTER, "How a band moves with what sounds", 11.0, hue::dim());
        return;
    };
    s.ui.painter().rect_filled(still.with_max_x(still.left() + 3.0), 1.0, color(band));
    let kind = s.values[band * EACH + 1];
    let (gains, slopes) = (has_gain(kind), has_slope(kind));
    let from = s.actions.len();
    let mut x = 6.0;
    for (which, wide, useful) in [(1, 80.0, true), (8, 54.0, slopes), (5, 64.0, true), (2, 54.0, true), (3, 54.0, gains), (4, 54.0, true)] {
        if useful {
            control(s.ui, cell(still, x, wide), s.module, param(band, which), now, s.actions);
        }
        x += wide;
    }
    x = 4.0;
    let spectral = s.values[band * EACH + 12] > 0.5;
    let auto = s.values[band * EACH + 13] > 0.5;
    for (which, wide, useful) in [(6, 50.0, true), (7, 54.0, !auto), (13, 46.0, true), (9, 48.0, true), (10, 48.0, true), (11, 66.0, !spectral), (12, 52.0, true)] {
        if gains && useful {
            control(s.ui, cell(dynamic, x, wide), s.module, param(band, which), now, s.actions);
        }
        x += wide;
    }
    // what is chosen with it changes with it: a list the same, a knob as much
    let rest: Vec<usize> = view.chosen.iter().copied().filter(|b| *b != band).collect();
    for action in &mut s.actions[from..] {
        let (Action::Edit(_, ops) | Action::Drag(_, ops)) = action else { continue };
        let Some(which) = (0..EACH).find(|w| matches!(ops.first(), Some(Op::Set { params, .. }) if params.contains_key(param(band, *w).key))) else { continue };
        let Some(to) = ops.first().and_then(|op| op.number(param(band, which).key)) else { continue };
        for b in &rest {
            let (p, was, old) = (param(*b, which), s.values[band * EACH + which], s.values[b * EACH + which]);
            let new = match p.scale {
                prodigee_core::catalog::Scale::Choice(_) => to,
                prodigee_core::catalog::Scale::Log => old * to / was,
                _ => old + to - was,
            };
            ops.push(Op::set(s.id, p.key, p.clean(new)));
        }
    }
    let button = Rect::from_min_size(pos2(out.right() + 12.0, lower.top() + 16.0), vec2(70.0, 22.0));
    s.listen(button, band + 1, "Listen");
    let remove = button.translate(vec2(0.0, 28.0));
    let r = s.ui.interact(remove, Id::unique(("remove band", s.id)), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} remove band", s.id)));
    s.ui.painter().rect_filled(remove, 3.0, Color32::from_black_alpha(150));
    text(s.ui, remove.center(), Align2::CENTER_CENTER, "Remove", 9.5, if r.hovered() { hue::lit() } else { hue::ink() });
    if r.clicked() {
        let ops = view.chosen.iter().map(|b| Op::set(s.id, param(*b, 0).key, 0.0)).collect();
        s.actions.push(Action::Edit(format!("Remove bands of {}", s.id), ops));
    }
}

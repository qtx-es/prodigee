//! The equalizer: its curve over the sound. Double click where there is nothing
//! to make a band there, drag it, and turn the wheel over it for its Q.

use super::*;
use crate::rack::control;
use prodigee_core::modules::equalizer::{BANDS, EACH, OUTPUT, has_gain, param, response};

pub const TALL: f32 = 366.0;
const RANGE: f32 = 24.0;
const PANEL: f32 = 74.0;

fn color(band: usize) -> Color32 {
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(228, 92, 78),
        Color32::from_rgb(236, 158, 62),
        Color32::from_rgb(222, 206, 84),
        Color32::from_rgb(118, 204, 112),
        Color32::from_rgb(92, 178, 228),
        Color32::from_rgb(178, 132, 236),
    ];
    if band < 6 { COLORS[band] } else { COLORS[band - 6].lerp_to_gamma(Color32::WHITE, 0.4) }
}

/// The name of a note and how far from it a frequency is.
fn note(freq: f32) -> String {
    let at = 69.0 + 12.0 * (freq / 440.0).log2();
    let near = at.round() as i32;
    let name = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"][near.rem_euclid(12) as usize];
    format!("{name}{}", near.div_euclid(12) - 1)
}

pub fn show(s: &mut Screen, project: &Project) {
    let (rect, panel) = s.rect.split_top_bottom_at_y(s.rect.bottom() - PANEL);
    let rect = rect.with_max_y(rect.bottom() - 6.0);
    let chosen_id = Id::unique(("chosen band", s.id));
    let chosen: Option<usize> = s.ui.data(|d| d.get_temp(chosen_id));
    let mut choose = chosen;
    let id = s.id.to_string();
    let title = |band: usize| format!("Band {} of {id}", band + 1);
    let set = |band: usize, which: usize, value: f32| {
        let p = param(band, which);
        Op::set(&id, p.key, p.clean(value))
    };

    let width = s.grid(rect);
    let y_of = |db: f32| rect.center().y - db / RANGE * rect.height() / 2.0;
    let gain_at = |y: f32| (rect.center().y - y) / (rect.height() / 2.0) * RANGE;
    let painter = s.painter(rect);
    for db in [-18.0, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0] {
        painter.hline(rect.x_range(), y_of(db), Stroke::new(1.0, if db == 0.0 { Color32::from_gray(74) } else { GRID }));
        painter.text(pos2(rect.right() - 3.0, y_of(db)), Align2::RIGHT_BOTTOM, format!("{db}"), FontId::proportional(9.0), shade(DIM, 0.7));
    }

    // under the points, all the rest of the screen
    let floor = s.ui.interact(rect, Id::unique(("floor", s.id)), Sense::click());
    floor.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} screen")));

    let (xs, freqs) = width.points();
    let line = |all: &[f32], y: &dyn Fn(f32) -> f32| -> Vec<Pos2> { xs.iter().zip(all).map(|(x, db)| pos2(*x, y(*db).clamp(rect.top() - 5.0, rect.bottom() + 5.0))).collect() };
    let after = s.falling("after", &s.controller.sound(s.id), &freqs);
    for (x, db) in xs.windows(2).zip(&after) {
        painter.rect_filled(Rect::from_min_max(pos2(x[0], place(rect, *db)), pos2(x[1], rect.bottom())), 0.0, SOUND);
    }
    let before = s.falling("before", &s.controller.sound_before(s.id), &freqs);
    painter.add(Shape::line(line(&before, &|db| place(rect, db)), Stroke::new(1.0, Color32::from_gray(110))));

    // another track over it, and where they cover each other
    let against_id = Id::unique(("against", s.id));
    let against: Option<String> = s.ui.data(|d| d.get_temp(against_id)).flatten();
    let against = against.filter(|other| project.module(other).is_some());
    if let Some(other) = &against {
        let levels = s.falling("against", &s.controller.sound(other), &freqs);
        for ((x, a), b) in xs.windows(2).zip(&after).zip(&levels) {
            // both loud, and neither far over the other
            let clash = ((a.min(*b) + 46.0) / 14.0).clamp(0.0, 1.0) * (1.0 - (a - b).abs() / 12.0).clamp(0.0, 1.0);
            if clash > 0.02 {
                painter.rect_filled(Rect::from_min_max(pos2(x[0], place(rect, a.min(*b))), pos2(x[1], rect.bottom())), 0.0, Color32::from_rgb(214, 66, 46).gamma_multiply(clash * 0.75));
            }
        }
        painter.add(Shape::line(line(&levels, &|db| place(rect, db)), Stroke::new(1.3, Color32::from_rgb(236, 150, 70))));
    }

    // where the dynamic bands are now
    let moves = s.controller.said(s.id);
    let mut now = s.values.clone();
    (0..BANDS).for_each(|b| now[b * EACH + 3] += moves[b]);
    let values = s.values.clone();
    let on = |band: usize| values[band * EACH] > 0.5;
    for band in (0..BANDS).filter(|b| on(*b)) {
        let p = &s.values[band * EACH..][..EACH];
        let all = response(&now, Some(band), &freqs);
        let picked = chosen == Some(band);
        if all.iter().any(|db| db.abs() > 0.1) {
            let points = line(&all, &y_of);
            let fill = color(band).gamma_multiply(if picked { 0.22 } else { 0.08 });
            for w in points.windows(2) {
                painter.add(Shape::convex_polygon(vec![w[0], w[1], pos2(w[1].x, y_of(0.0)), pos2(w[0].x, y_of(0.0))], fill, Stroke::NONE));
            }
            painter.add(Shape::line(points, Stroke::new(1.0, shade(color(band), if picked { 1.0 } else { 0.6 }))));
        }
        if p[6].abs() > 0.05 && has_gain(p[1]) {
            // up to where it can move
            let mut far = s.values.clone();
            far[band * EACH + 3] += p[6];
            painter.extend(Shape::dashed_line(&line(&response(&far, Some(band), &freqs), &y_of), Stroke::new(1.0, color(band)), 3.0, 3.0));
        }
    }
    painter.add(Shape::line(line(&response(&now, None, &freqs), &y_of), Stroke::new(2.0, INK)));

    for band in (0..BANDS).filter(|b| on(*b)) {
        let p: [f32; EACH] = std::array::from_fn(|i| s.values[band * EACH + i]);
        let gains = has_gain(p[1]);
        let at = pos2(width.x(p[2]), y_of(if gains { p[3] } else { 0.0 }).clamp(rect.top() + 9.0, rect.bottom() - 9.0));
        let r = s.handle(at, Vec2::splat(20.0), &format!("band {}", band + 1));
        let picked = chosen == Some(band);
        painter.circle(at, if picked { 9.5 } else { 8.0 }, color(band), Stroke::new(if picked { 2.5 } else { 1.5 }, if picked || r.hovered() || r.dragged() { INK } else { PIT }));
        let label = ["", "M", "S"][p[5] as usize];
        painter.text(at, Align2::CENTER_CENTER, format!("{}{label}", band + 1), FontId::proportional(if label.is_empty() { 10.0 } else { 9.0 }), PIT);
        if r.clicked() || r.drag_started() || r.secondary_clicked() {
            choose = Some(band);
        }
        if r.double_clicked() {
            s.actions.push(Action::Edit(title(band), vec![set(band, 3, 0.0), set(band, 6, 0.0)]));
        } else if let Some(delta) = s.moved(&r) {
            let per = 2.0 * RANGE / rect.height();
            let ops = if s.ui.input(|i| i.modifiers.alt) && gains {
                // how far the sound moves it
                vec![set(band, 6, p[6] - delta.y * per)]
            } else {
                let mut ops = vec![set(band, 2, width.freq(at.x + delta.x))];
                if gains {
                    ops.push(set(band, 3, p[3] - delta.y * per));
                }
                ops
            };
            s.actions.push(Action::Drag(title(band), ops));
        }
        if r.hovered() {
            // the rack does not move under it
            let turn = s.ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta)).y;
            if turn != 0.0 {
                s.actions.push(Action::Drag(format!("Q of band {} of {id}", band + 1), vec![set(band, 4, p[4] * (turn / 120.0).exp())]));
            }
        }
        r.context_menu(|ui| {
            for (which, name) in [(1, "Type"), (5, "Where")] {
                ui.menu_button(name, |ui| {
                    let q = param(band, which);
                    for i in 0..=q.max as usize {
                        if ui.selectable_label(p[which] as usize == i, q.show(i as f32)).clicked() {
                            s.actions.push(Action::Edit(title(band), vec![set(band, which, i as f32)]));
                        }
                    }
                });
            }
            if gains && ui.button(if p[6] == 0.0 { "Make it dynamic" } else { "Make it still" }).clicked() {
                // it listens from a little under how loud the sound is there
                let loud = freqs.iter().zip(&before).find(|(f, _)| **f >= p[2]).map_or(-30.0, |(f, db)| db - 4.5 * (f / 1000.0).log2());
                let ops = if p[6] == 0.0 { vec![set(band, 6, if p[3] > 0.0 { 6.0 } else { -6.0 }), set(band, 7, (loud - 4.0).clamp(-60.0, -6.0))] } else { vec![set(band, 6, 0.0)] };
                s.actions.push(Action::Edit(title(band), ops));
            }
            if ui.button("Remove").clicked() {
                s.actions.push(Action::Edit(format!("Remove band {} of {id}", band + 1), vec![set(band, 0, 0.0)]));
            }
        });
        if !r.dragged() {
            r.on_hover_text(format!("{} ({}), {}, Q {}", param(band, 2).show(p[2]), note(p[2]), param(band, 3).show(p[3]), param(band, 4).show(p[4])));
        } else {
            painter.text(at + vec2(0.0, if at.y > rect.center().y { -14.0 } else { 14.0 }), if at.y > rect.center().y { Align2::CENTER_BOTTOM } else { Align2::CENTER_TOP }, format!("{}  {}  {}", param(band, 2).show(p[2]), note(p[2]), param(band, 3).show(p[3])), FontId::proportional(11.0), INK);
        }
    }

    if floor.double_clicked()
        && let Some(at) = floor.interact_pointer_pos()
        && let Some(band) = (0..BANDS).find(|b| !on(*b))
    {
        let (freq, gain) = (width.freq(at.x), gain_at(at.y));
        // near the ends, what is usually needed there
        let kind = match freq {
            ..35.0 => 4.0,
            ..75.0 => 1.0,
            17000.0.. => 7.0,
            8500.0.. => 2.0,
            _ => 0.0,
        };
        let fresh = [1.0, kind, freq, if has_gain(kind) { gain } else { 0.0 }, 0.8, 0.0, 0.0, -30.0];
        s.actions.push(Action::Edit(format!("New band in {id}"), (0..EACH).map(|i| set(band, i, fresh[i])).collect()));
        choose = Some(band);
    } else if floor.clicked() {
        choose = None;
    }
    if (0..BANDS).all(|b| !on(b)) {
        painter.text(rect.center() - vec2(0.0, 16.0), Align2::CENTER_CENTER, "Double click to make a band", FontId::proportional(13.0), DIM);
    }

    // what to compare it with
    let button = Rect::from_min_size(rect.left_top() + vec2(6.0, 6.0), vec2(132.0, 17.0));
    let r = s.ui.interact(button, Id::unique(("against button", s.id)), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{id} against")));
    s.ui.painter().rect_filled(button, 3.0, Color32::from_black_alpha(150));
    s.ui.painter().rect_stroke(button, 3.0, Stroke::new(1.0, if r.hovered() { LIT } else { Color32::from_gray(70) }), StrokeKind::Inside);
    let shown = against.as_ref().map_or("Compare with…".to_string(), |a| format!("against {a}"));
    s.ui.painter().with_clip_rect(button).text(button.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, shown, FontId::proportional(10.0), if against.is_some() { LIT } else { DIM });
    Popup::menu(&r.on_hover_text("Draws another module over this one; in red, where they cover each other")).show(|ui| {
        let option = |ui: &mut Ui, name: &str, to: Option<String>| {
            if ui.selectable_label(against == to, name).clicked() {
                ui.data_mut(|d| d.insert_temp(against_id, to));
            }
        };
        option(ui, "nothing", None);
        for m in project.modules.iter().filter(|m| m.id != id && matches!(m.kind.as_str(), "channel" | "output")) {
            option(ui, &m.id, Some(m.id.clone()));
        }
    });

    controls(s, panel, choose.filter(|b| on(*b) || chosen != choose));
    if choose != chosen {
        s.ui.data_mut(|d| match choose {
            Some(band) => {
                d.insert_temp(chosen_id, band);
            }
            None => d.remove::<usize>(chosen_id),
        });
    }
}

/// Those of the band that is chosen, and those of the output.
fn controls(s: &mut Screen, panel: Rect, chosen: Option<usize>) {
    let params = s.module.spec().params;
    let outputs = params.len() - OUTPUT;
    let (left, right) = panel.split_left_right_at_x(panel.right() - outputs as f32 * 60.0 - 8.0);
    let left = left.with_max_x(left.right() - 6.0);
    for (rect, name) in [(left, chosen.map_or("NO BAND CHOSEN".into(), |b| format!("BAND {}", b + 1))), (right, "OUTPUT".into())] {
        s.ui.painter().rect_filled(rect, 3.0, Color32::from_black_alpha(50));
        text(s.ui, rect.center_top() + vec2(0.0, 2.0), Align2::CENTER_TOP, name, 9.0, DIM);
    }
    let cell = |rect: Rect, x: f32, wide: f32| Rect::from_min_size(rect.min + vec2(4.0 + x, 17.0), vec2(wide, 54.0));
    for (i, p) in params[OUTPUT..].iter().enumerate() {
        control(s.ui, cell(right, i as f32 * 60.0, 60.0), s.module, p, s.actions);
    }
    let Some(band) = chosen else { return };
    s.ui.painter().rect_filled(left.with_max_x(left.left() + 3.0), 1.0, color(band));
    let mut x = 4.0;
    let useful = has_gain(s.values[band * EACH + 1]);
    for (which, wide) in [(1, 78.0), (5, 62.0), (2, 52.0), (3, 52.0), (4, 52.0), (6, 52.0), (7, 58.0)] {
        if useful || !matches!(which, 3 | 6 | 7) {
            control(s.ui, cell(left, x, wide), s.module, param(band, which), s.actions);
        }
        x += wide;
    }
    let button = Rect::from_min_size(pos2(left.right() - 68.0, left.top() + 20.0), vec2(62.0, 19.0));
    s.listen(button, band + 1, "Listen");
    let remove = button.translate(vec2(0.0, 24.0));
    let r = s.ui.interact(remove, Id::unique(("remove band", s.id)), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} remove band", s.id)));
    s.ui.painter().rect_filled(remove, 3.0, Color32::from_black_alpha(150));
    text(s.ui, remove.center(), Align2::CENTER_CENTER, "Remove", 9.5, if r.hovered() { LIT } else { INK });
    if r.clicked() {
        let op = Op::set(s.id, param(band, 0).key, 0.0);
        s.actions.push(Action::Edit(format!("Remove band {} of {}", band + 1, s.id), vec![op]));
    }
}

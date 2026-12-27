//! The screen of the equalizer: its curve, what each band does and the sound
//! that comes out. Its points are dragged; the wheel over one changes its Q.

use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::catalog::Spec;
use prodigee_core::dsp::fft;
use prodigee_core::engine::SEEN;
use prodigee_core::live::Controller;
use prodigee_core::modules::equalizer::{BANDS, EACH, param, response};
use prodigee_core::ops::Op;
use prodigee_core::project::Module;

const RANGE: f32 = 24.0;
const COLORS: [Color32; BANDS] = [
    Color32::from_rgb(228, 92, 78),
    Color32::from_rgb(236, 158, 62),
    Color32::from_rgb(222, 206, 84),
    Color32::from_rgb(118, 204, 112),
    Color32::from_rgb(92, 178, 228),
    Color32::from_rgb(178, 132, 236),
];

pub fn height(spec: &Spec) -> f32 {
    if spec.kind == "equalizer" { 190.0 } else { 0.0 }
}

/// Decibels of the last sound at each point of the width, higher towards the
/// highs, so that music looks more or less flat.
fn spectrum(sound: &[f32], sr: f32, freqs: &[f32]) -> Vec<f32> {
    let mut re: Vec<f32> = sound.iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SEEN as f32).cos())).collect();
    let mut im = vec![0.0; SEEN];
    fft(&mut re, &mut im);
    let bin = sr / SEEN as f32;
    let power = |i: usize| re.get(i).map_or(0.0, |re| (re * re + im[i] * im[i]) * (4.0 / SEEN as f32).powi(2));
    freqs.windows(2).map(|w| {
        let (a, b) = (w[0] / bin, w[1] / bin);
        let most = if b - a < 1.0 {
            // between two that are far apart, a straight line
            power(a as usize) * (1.0 - a.fract()) + power(a as usize + 1) * a.fract()
        } else {
            (a as usize..=b as usize).map(power).fold(0.0, f32::max)
        };
        10.0 * most.max(1e-12).log10() + 4.5 * (w[0] / 1000.0).log2()
    }).collect()
}

pub fn show(ui: &mut Ui, rect: Rect, module: &Module, controller: &Controller, actions: &mut Vec<Action>) {
    let id = &module.id;
    let values: Vec<f32> = module.spec().params.iter().map(|p| module.get(p)).collect();
    let x_of = |freq: f32| rect.left() + (freq / 20.0).log(1000.0) * rect.width();
    let freq_at = |x: f32| 20.0 * 1000f32.powf(((x - rect.left()) / rect.width()).clamp(0.0, 1.0));
    let y_of = |db: f32| rect.center().y - db / RANGE * rect.height() / 2.0;
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 3.0, PIT);
    for freq in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        painter.vline(x_of(freq), rect.y_range(), Stroke::new(1.0, Color32::from_gray(44)));
        let name = if freq < 1000.0 { format!("{freq}") } else { format!("{}k", freq / 1000.0) };
        painter.text(pos2(x_of(freq) + 3.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, name, FontId::proportional(9.0), shade(DIM, 0.7));
    }
    for db in [-12.0, 0.0, 12.0] {
        painter.hline(rect.x_range(), y_of(db), Stroke::new(1.0, Color32::from_gray(if db == 0.0 { 70 } else { 44 })));
        painter.text(pos2(rect.right() - 3.0, y_of(db)), Align2::RIGHT_BOTTOM, format!("{db}"), FontId::proportional(9.0), shade(DIM, 0.7));
    }

    let points = (rect.width() / 3.0) as usize;
    let xs: Vec<f32> = (0..=points).map(|i| rect.left() + i as f32 * rect.width() / points as f32).collect();
    let freqs: Vec<f32> = xs.iter().map(|x| freq_at(*x)).collect();
    // it falls slowly, to be able to look at it
    let seen = Id::unique(("spectrum", id));
    let new = spectrum(&controller.sound(id), controller.sr, &freqs);
    let old: Vec<f32> = ui.data(|d| d.get_temp(seen)).unwrap_or_else(|| vec![-120.0; new.len()]);
    let fall = 40.0 * ui.input(|i| i.stable_dt).min(0.1);
    let levels: Vec<f32> = new.iter().zip(old.iter().chain(std::iter::repeat(&-120.0))).map(|(n, o)| n.max(o - fall)).collect();
    for (x, db) in xs.iter().zip(&levels) {
        let tall = ((db + 78.0) / 78.0).clamp(0.0, 1.0) * rect.height();
        painter.rect_filled(Rect::from_min_max(pos2(*x, rect.bottom() - tall), pos2(x + rect.width() / points as f32, rect.bottom())), 0.0, Color32::from_rgb(42, 62, 78));
    }
    ui.data_mut(|d| d.insert_temp(seen, levels));

    let line = |all: &[f32]| -> Vec<Pos2> { xs.iter().zip(all).map(|(x, db)| pos2(*x, y_of(*db).clamp(rect.top() - 5.0, rect.bottom() + 5.0))).collect() };
    for (band, color) in COLORS.into_iter().enumerate() {
        let p = &values[band * EACH..];
        if p[0] < 0.5 {
            continue;
        }
        let all = response(&values, Some(band), &freqs);
        if all.iter().any(|db| db.abs() > 0.1) {
            painter.add(Shape::line(line(&all), Stroke::new(1.0, shade(color, 0.6))));
        }
        if p[6].abs() > 0.05 && p[1] < 2.5 {
            // up to where it can move
            let mut moved = values.clone();
            moved[band * EACH + 3] += p[6];
            let dots = Shape::dashed_line(&line(&response(&moved, Some(band), &freqs)), Stroke::new(1.0, color), 3.0, 3.0);
            painter.extend(dots);
        }
    }
    painter.add(Shape::line(line(&response(&values, None, &freqs)), Stroke::new(2.0, INK)));

    for (band, color) in COLORS.into_iter().enumerate() {
        let p = &values[band * EACH..];
        let on = p[0] > 0.5;
        let level = if p[1] < 2.5 { p[3] } else { 0.0 };
        let at = pos2(x_of(p[2]), y_of(level).clamp(rect.top() + 8.0, rect.bottom() - 8.0));
        let r = ui.interact(Rect::from_center_size(at, Vec2::splat(18.0)), Id::unique(("band", id, band)), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} band {}", band + 1)));
        painter.circle(at, 8.0, if on { color } else { Color32::from_gray(60) }, Stroke::new(1.5, if r.hovered() || r.dragged() { INK } else { PIT }));
        painter.text(at, Align2::CENTER_CENTER, band + 1, FontId::proportional(10.0), PIT);
        let set = |which: usize, value: f32| {
            let p = param(band, which);
            Op::set(id, p.key, p.clean(value))
        };
        if r.double_clicked() {
            actions.push(Action::Edit(format!("Band {} of {id}", band + 1), vec![set(3, 0.0), set(6, 0.0)]));
        } else if r.dragged() && r.drag_delta() != Vec2::ZERO {
            let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
            let delta = r.drag_delta() * fine;
            let mut ops = vec![set(0, 1.0), set(2, freq_at(x_of(p[2]) + delta.x))];
            if p[1] < 2.5 {
                ops.push(set(3, p[3] - delta.y / (rect.height() / 2.0) * RANGE));
            }
            actions.push(Action::Drag(format!("Band {} of {id}", band + 1), ops));
        }
        if r.hovered() {
            // the rack does not move under it
            let turn = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta)).y;
            if turn != 0.0 {
                actions.push(Action::Drag(format!("Q of band {} of {id}", band + 1), vec![set(4, p[4] * (turn / 120.0).exp())]));
            }
        }
        r.on_hover_text(format!("{}, {}, Q {}", param(band, 2).show(p[2]), param(band, 3).show(p[3]), param(band, 4).show(p[4])));
    }
}

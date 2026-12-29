//! The sound seen: its spectrum with others over it, how wide it is, how loud,
//! and its notes.

use crate::hue;
use super::samples::button;
use super::*;
use eframe::egui::Shape;
use prodigee_core::catalog::KEYS;
use prodigee_core::engine::LONG;
use prodigee_core::hearing::{self, Chroma};
use prodigee_core::modules::daylight::ALIKE;

/// Those that go over it.
fn other_inks() -> [Color32; 4] {
    [hue::rgb(96, 190, 150), hue::rgb(178, 132, 236), hue::rgb(104, 170, 236), hue::rgb(236, 120, 150)]
}
fn side_ink() -> Color32 {
    hue::rgb(104, 170, 236)
}
fn red() -> Color32 {
    hue::rgb(226, 72, 52)
}

/// What is kept of a line from one moment to the next.
#[derive(Clone, Default)]
struct Line {
    now: Vec<f32>,
    mean: Vec<f32>,
    top: Vec<f32>,
}

/// Decibels at each frequency: the lows from a long part of the sound, and the
/// rest from the last of it, so that it moves in time.
fn levels(sound: &[f32], sr: f32, freqs: &[f32], slope: f32, smooth: f32) -> Vec<f32> {
    if sound.len() != LONG {
        return vec![-160.0; freqs.len()];
    }
    let of = |part: &[f32]| -> Vec<f32> {
        let n = part.len() as f32;
        let x: Vec<f32> = part.iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos())).collect();
        draw::powers(&x).iter().map(|p| p * (4.0 / n).powi(2)).collect()
    };
    let (long, short) = (of(sound), of(&sound[LONG - SEEN..]));
    let step = freqs[1] / freqs[0];
    let wide = smooth.max(step).sqrt();
    freqs.iter().map(|f| {
        let one = |powers: &[f32]| {
            let bin = sr / (2 * powers.len()) as f32 * 2.0;
            let (a, b) = (f / wide / bin, f * wide / bin);
            let get = |i: usize| powers.get(i).copied().unwrap_or(0.0);
            if b - a < 1.5 {
                let at = f / bin;
                get(at as usize) * (1.0 - at.fract()) + get(at as usize + 1) * at.fract()
            } else if smooth > step {
                // what is smooth is the power of the band, as wide as it is
                (a.round() as usize..=b.round() as usize).map(get).sum::<f32>() / 1.5
            } else {
                (a as usize..=b as usize).map(get).fold(0.0, f32::max)
            }
        };
        // from one to the other between 300 and 600 Hz
        let t = ((f / 300.0).log2()).clamp(0.0, 1.0);
        let power = one(&long).max(1e-16).ln() * (1.0 - t) + one(&short).max(1e-16).ln() * t;
        power * 4.342_945 + slope * (f / 1000.0).log2()
    }).collect()
}

fn hertz(f: f32) -> String {
    if f < 1000.0 { format!("{f:.0} Hz") } else { format!("{:.2} kHz", f / 1000.0) }
}

pub fn show(s: &mut Screen, project: &Project) {
    let (main, side) = s.rect.split_left_right_at_x(s.rect.right() - 232.0);
    let main = main.with_max_x(main.right() - 8.0);
    let (bar, body) = main.split_top_bottom_at_y(main.top() + 24.0);
    let others = compare(s, bar.with_max_y(bar.bottom() - 5.0), project);
    let [mid, sides] = s.controller.wide(s.id);
    spectra(s, body, &mid, &sides, &others);

    let (up, notes) = side.split_top_bottom_at_y(side.bottom() - 96.0);
    let (picture, loud) = up.split_top_bottom_at_y(up.top() + 118.0);
    stage(s, picture.with_max_y(picture.bottom() - 6.0), &mid, &sides);
    let said = s.controller.said(s.id);
    super::level::loudness(s, loud.with_max_y(loud.bottom() - 6.0), [said[0], said[1], said[2]], ("Highest peak", if said[3] < -100.0 { -120.0 } else { said[3] }, said[3] > -1.0));
    keys(s, notes, &mid);
}

/// The tracks that go over it are chosen here.
fn compare(s: &mut Screen, bar: Rect, project: &Project) -> Vec<String> {
    let kept = Id::unique(("over", s.id));
    let mut others: Vec<String> = s.ui.data(|d| d.get_temp(kept)).unwrap_or_default();
    others.retain(|o| project.module(o).is_some());
    text(s.ui, bar.left_center(), Align2::LEFT_CENTER, "Over it", 10.0, hue::dim());
    let mut x = bar.left() + 44.0;
    let mut gone = None;
    for (i, id) in others.iter().enumerate() {
        let name = project.module(id).map_or(id.clone(), |m| m.name.clone().unwrap_or_else(|| id.clone()));
        let wide = 26.0 + name.chars().count().min(16) as f32 * 6.2;
        let r = Rect::from_min_size(pos2(x, bar.top()), vec2(wide, bar.height()));
        if button(s, r, "", &format!("without {id}"), false) {
            gone = Some(i);
        }
        let painter = s.painter(r);
        painter.circle_filled(r.left_center() + vec2(9.0, 0.0), 3.5, other_inks()[i % other_inks().len()]);
        painter.text(r.left_center() + vec2(17.0, 0.0), Align2::LEFT_CENTER, name.chars().take(16).collect::<String>(), FontId::proportional(10.0), hue::ink());
        x += wide + 4.0;
    }
    if let Some(i) = gone {
        others.remove(i);
    }
    let add = Rect::from_min_size(pos2(x, bar.top()), vec2(78.0, bar.height()));
    if others.len() < other_inks().len() {
        let mut ui = s.ui.new_child(UiBuilder::new().max_rect(add).layout(Layout::left_to_right(Align::Center)));
        ui.spacing_mut().interact_size.y = add.height();
        ui.spacing_mut().button_padding = vec2(6.0, 0.0);
        ui.menu_button(RichText::new("+ a track").size(10.0), |ui| {
            for m in project.modules.iter().filter(|m| m.id != s.id && !m.spec().player() && m.spec().outputs.first().is_some_and(|o| o.signal == prodigee_core::catalog::SignalKind::Audio)) {
                if !others.contains(&m.id) && ui.button(m.name.clone().unwrap_or_else(|| m.id.clone())).clicked() {
                    others.push(m.id.clone());
                    ui.close();
                }
            }
        });
    }
    let again = Rect::from_min_size(pos2(bar.right() - 62.0, bar.top()), vec2(62.0, bar.height()));
    if button(s, again, "Start again", "start again", false) {
        let id = s.id.to_string();
        s.ui.data_mut(|d| {
            for key in ["own", "sides", "over0", "over1", "over2", "over3"] {
                d.remove::<Line>(Id::unique(("daylight", id.as_str(), key)));
            }
            d.remove::<Vec<f64>>(Id::unique(("notes", id.as_str())));
        });
    }
    s.ui.data_mut(|d| d.insert_temp(kept, others.clone()));
    others
}

fn spectra(s: &mut Screen, rect: Rect, mid: &[f32], sides: &[f32], others: &[String]) {
    let width = s.grid(rect);
    let floor = s.get("floor");
    let top = 6.0;
    let y = |db: f32| rect.top() + (top - db) / (top - floor) * rect.height();
    let painter = s.painter(rect);
    let every = if floor < -90.0 { 24 } else { 12 };
    for db in (0..=120).step_by(every).map(|d| -(d as f32)).filter(|d| *d > floor) {
        painter.hline(rect.x_range(), y(db), Stroke::new(1.0, if db == 0.0 { hue::gray(74) } else { hue::grid() }));
        painter.text(pos2(rect.right() - 3.0, y(db) + 1.0), Align2::RIGHT_TOP, format!("{}", db as i32), FontId::proportional(8.5), shade(hue::dim(), 0.7));
    }
    let n = (rect.width() / 2.0) as usize;
    let xs: Vec<f32> = (0..=n).map(|i| rect.left() + i as f32 * rect.width() / n as f32).collect();
    let freqs: Vec<f32> = xs.iter().map(|x| width.freq(*x)).collect();
    let smooth: f32 = [1.0, 1.0 / 12.0, 1.0 / 6.0, 1.0 / 3.0][s.get("smooth") as usize];
    let smooth = if smooth == 1.0 { 1.0 } else { smooth.exp2() };
    let (slope, fall) = (s.get("slope"), s.get("fall"));
    let dt = s.ui.input(|i| i.stable_dt).min(0.1);
    let playing = s.controller.playing();
    let sr = s.controller.sr;
    let follow = |s: &Screen, key: &str, sound: &[f32]| -> Line {
        let id = Id::unique(("daylight", s.id, key));
        let new = levels(sound, sr, &freqs, slope, smooth);
        let mut line: Line = s.ui.data(|d| d.get_temp(id)).unwrap_or_default();
        if line.now.len() != new.len() {
            line = Line { now: new.clone(), mean: new.clone(), top: new.clone() };
        }
        let loud = new.iter().copied().fold(-160.0, f32::max) > -100.0;
        for i in 0..new.len() {
            line.now[i] = new[i].max(line.now[i] - fall * dt);
            line.top[i] = line.top[i].max(new[i]);
            if loud && playing {
                // of the power, in some seconds
                let power = |db: f32| 10f32.powf(db / 10.0);
                let mean = power(line.mean[i]);
                line.mean[i] = 10.0 * (mean + (power(new[i]) - mean) * (dt / 3.0)).max(1e-16).log10();
            }
        }
        s.ui.data_mut(|d| d.insert_temp(id, line.clone()));
        line
    };
    let path = |all: &[f32]| -> Vec<Pos2> { xs.iter().zip(all).map(|(x, db)| pos2(*x, y(*db).clamp(rect.top() - 4.0, rect.bottom() + 4.0))).collect() };
    let fill = |all: &[f32], color: Color32| {
        for (x, db) in xs.windows(2).zip(all) {
            painter.rect_filled(Rect::from_min_max(pos2(x[0], y(*db).max(rect.top())), pos2(x[1], rect.bottom())), 0.0, color);
        }
    };
    let (first, second) = match s.get("show") as usize {
        1 => (mid.to_vec(), Some(sides.to_vec())),
        2 => (mid.iter().zip(sides).map(|(m, x)| m + x).collect(), Some(mid.iter().zip(sides).map(|(m, x)| m - x).collect())),
        _ => (mid.to_vec(), None),
    };
    let own = follow(s, "own", &first);
    fill(&own.now, hue::sound());
    let second = second.map(|x| follow(s, "sides", &x));
    if let Some(line) = &second {
        fill(&line.now, side_ink().gamma_multiply(0.22));
    }
    for (line, color) in [Some(&own), second.as_ref()].into_iter().flatten().zip([hue::lit(), side_ink()]) {
        if s.get("average") > 0.5 {
            painter.add(Shape::line(path(&line.mean), Stroke::new(1.6, color)));
        }
        if s.get("peaks") > 0.5 {
            painter.add(Shape::line(path(&line.top), Stroke::new(1.0, shade(color, 0.6))));
        }
    }
    if second.is_some() {
        let names = if s.get("show") == 1.0 { ["middle", "sides"] } else { ["left", "right"] };
        for (i, (name, color)) in names.into_iter().zip([hue::lit(), side_ink()]).enumerate() {
            painter.text(rect.left_top() + vec2(8.0, 6.0 + i as f32 * 13.0), Align2::LEFT_TOP, name, FontId::proportional(10.0), color);
        }
    }

    // the others, and where two of them are at the same place
    let lines: Vec<Line> = others.iter().enumerate().map(|(i, id)| follow(s, &format!("over{i}"), &s.controller.wide(id)[0])).collect();
    let mut worst: Option<(f32, usize, usize, usize)> = None;
    let mut cover = vec![(0f32, 0f32); xs.len()];
    for a in 0..lines.len() {
        for b in a + 1..lines.len() {
            for i in 0..xs.len() {
                let (p, q) = (lines[a].now[i], lines[b].now[i]);
                let clash = ((p.min(q) + 50.0) / 14.0).clamp(0.0, 1.0) * (1.0 - (p - q).abs() / 12.0).clamp(0.0, 1.0);
                if clash > cover[i].0 {
                    cover[i] = (clash, p.min(q));
                }
                let long = ((lines[a].mean[i].min(lines[b].mean[i]) + 56.0) / 14.0).clamp(0.0, 1.0) * (1.0 - (lines[a].mean[i] - lines[b].mean[i]).abs() / 12.0).clamp(0.0, 1.0);
                if long > worst.map_or(0.25, |w| w.0) {
                    worst = Some((long, a, b, i));
                }
            }
        }
    }
    for (x, (clash, db)) in xs.windows(2).zip(&cover).filter(|c| c.1.0 > 0.02) {
        painter.rect_filled(Rect::from_min_max(pos2(x[0], y(*db)), pos2(x[1], rect.bottom())), 0.0, red().gamma_multiply(clash * 0.6));
    }
    for (i, line) in lines.iter().enumerate() {
        painter.add(Shape::line(path(&line.now), Stroke::new(1.4, other_inks()[i])));
    }
    if let Some((_, a, b, i)) = worst {
        let label = format!("{} and {} cover each other at {}", others[a], others[b], hertz(freqs[i]));
        painter.text(pos2(rect.center().x, rect.top() + 6.0), Align2::CENTER_TOP, label, FontId::proportional(11.0), red().lerp_to_gamma(hue::bright(), 0.3));
        painter.vline(xs[i], rect.y_range(), Stroke::new(1.0, red().gamma_multiply(0.5)));
    }

    let r = s.handle(rect.center(), rect.size(), "spectrum");
    if let Some(p) = r.hover_pos() {
        let freq = width.freq(p.x);
        let i = xs.partition_point(|x| *x < p.x).min(xs.len() - 1);
        let painter = s.painter(rect);
        painter.vline(p.x, rect.y_range(), Stroke::new(1.0, hue::veil(50)));
        let pitch = 69.0 + 12.0 * (freq / 440.0).log2();
        let side = if p.x > rect.right() - 150.0 { Align2::RIGHT_BOTTOM } else { Align2::LEFT_BOTTOM };
        let by = if p.x > rect.right() - 150.0 { -8.0 } else { 8.0 };
        let label = format!("{}   {} {:+.0} c   {:.1} dB", hertz(freq), note_name(pitch.round()), (pitch - pitch.round()) * 100.0, own.now[i]);
        painter.text(pos2(p.x + by, (p.y - 4.0).max(rect.top() + 16.0)), side, label, FontId::proportional(11.0), hue::ink());
    }
}

/// Where the sound is between both sides, and what mono would lose.
fn stage(s: &mut Screen, rect: Rect, mid: &[f32], sides: &[f32]) {
    let (field, bars) = rect.split_left_right_at_x(rect.left() + rect.height() * 1.02);
    let bars = bars.with_min_x(bars.left() + 6.0);
    let painter = s.painter(field);
    painter.rect_filled(field, 3.0, hue::pit());
    let (center, half) = (field.center(), field.height() / 2.0 - 5.0);
    for turn in [-1.0, 1.0] {
        painter.line_segment([center + vec2(-half * turn, -half) * 0.7, center + vec2(half * turn, half) * 0.7], Stroke::new(1.0, hue::grid()));
    }
    painter.vline(center.x, field.y_range(), Stroke::new(1.0, hue::grid()));
    painter.hline(field.x_range(), center.y, Stroke::new(1.0, hue::grid()));
    let last = mid.len().saturating_sub(2048);
    let most = mid[last..].iter().zip(&sides[last..]).map(|(m, x)| m.abs().max(x.abs())).fold(0.02f32, f32::max);
    // it grows with what is quiet, but not all the way
    let k = half / most.powf(0.75);
    for (m, x) in mid[last..].iter().zip(&sides[last..]).step_by(3) {
        painter.circle_filled(center + vec2(-x * k, -m * k), 0.9, hue::lit().gamma_multiply(0.45));
    }
    painter.text(field.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, "L", FontId::proportional(9.0), hue::dim());
    painter.text(field.right_top() + vec2(-4.0, 3.0), Align2::RIGHT_TOP, "R", FontId::proportional(9.0), hue::dim());
    let said = s.controller.said(s.id);
    let painter = s.painter(bars);
    painter.rect_filled(bars, 3.0, hue::pit());
    painter.text(bars.left_top() + vec2(7.0, 6.0), Align2::LEFT_TOP, "In mono", FontId::proportional(9.5), hue::dim());
    for (i, name) in ["All", "Low", "Mid", "High"].into_iter().enumerate() {
        let alike = said[ALIKE + i];
        let y = bars.top() + 24.0 + i as f32 * 21.0;
        painter.text(pos2(bars.left() + 7.0, y), Align2::LEFT_TOP, name, FontId::proportional(9.5), hue::ink());
        let line = Rect::from_min_size(pos2(bars.left() + 34.0, y + 3.0), vec2(bars.width() - 42.0, 6.0));
        painter.rect_filled(line, 2.0, hue::gray(44));
        let zero = line.center().x;
        let at = zero + alike * line.width() / 2.0;
        let color = if alike < 0.0 { red() } else if alike < 0.25 { hue::rgb(226, 190, 80) } else { other_inks()[0] };
        painter.rect_filled(Rect::from_x_y_ranges(zero.min(at)..=zero.max(at), line.y_range()), 2.0, color);
        painter.vline(zero, line.y_range(), Stroke::new(1.0, hue::dim()));
    }
    let r = s.handle(bars.center(), bars.size(), "mono");
    r.on_hover_text("To the right both sides go together; to the left, in red, one takes away from the other and in mono it is lost");
}

/// The twelve notes, the chord of now and the key of the last seconds.
fn keys(s: &mut Screen, rect: Rect, mid: &[f32]) {
    let painter = s.painter(rect);
    painter.rect_filled(rect, 3.0, hue::pit());
    let now: Chroma = if mid.len() == LONG && mid.iter().any(|x| x.abs() > 1e-4) {
        hearing::chroma_of(&mid.iter().map(|x| *x as f64).collect::<Vec<_>>(), s.controller.sr as f64)
    } else {
        [0.0; 12]
    };
    let id = Id::unique(("notes", s.id));
    let mut kept: Vec<f64> = s.ui.data(|d| d.get_temp(id)).filter(|k: &Vec<f64>| k.len() == 12).unwrap_or_else(|| vec![0.0; 12]);
    let dt = s.ui.input(|i| i.stable_dt).min(0.1) as f64;
    if now.iter().any(|x| *x > 0.0) {
        kept.iter_mut().zip(now).for_each(|(k, x)| *k += (x - *k) * (dt / 8.0).min(1.0));
    }
    let all: Chroma = std::array::from_fn(|i| kept[i]);
    s.ui.data_mut(|d| d.insert_temp(id, kept));
    let most = now.iter().copied().fold(1e-9, f64::max);
    let key = hearing::key(&all, &[]);
    let chord = hearing::chord(&now, &now).filter(|c| c.2 > 0.6);
    let name = key.map_or("—".into(), |k| k.name());
    painter.text(rect.left_top() + vec2(8.0, 7.0), Align2::LEFT_TOP, name, FontId::proportional(13.0), if key.is_some_and(|k| k.sure > 0.3) { hue::lit() } else { hue::dim() });
    let name = chord.map_or(String::new(), |(root, kind, _)| format!("{}{}", KEYS[root as usize], hearing::KINDS[kind].0));
    painter.text(rect.center_top() + vec2(4.0, 7.0), Align2::CENTER_TOP, name, FontId::proportional(13.0), hue::ink());
    let field = Rect::from_min_max(rect.min + vec2(6.0, 28.0), rect.max - vec2(6.0, 16.0));
    let wide = field.width() / 12.0;
    for (i, x) in now.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(field.left() + i as f32 * wide, field.top()), vec2(wide - 2.0, field.height()));
        let black = KEYS[i].len() > 1;
        painter.rect_filled(cell, 1.5, hue::gray(if black { 32 } else { 42 }));
        painter.rect_filled(cell.with_min_y(cell.bottom() - cell.height() * (x / most) as f32), 1.5, shade(hue::lit(), if black { 0.65 } else { 0.9 }));
        painter.text(pos2(cell.center().x, field.bottom() + 2.0), Align2::CENTER_TOP, KEYS[i], FontId::proportional(8.5), hue::dim());
    }
    let ask = Rect::from_min_size(rect.right_top() + vec2(-72.0, 5.0), vec2(66.0, 18.0));
    if button(s, ask, "Whole song", "hear the song", false) {
        s.actions.push(Action::Hear(None));
    }
}

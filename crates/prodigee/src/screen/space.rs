//! What makes space, moves the pitch, turns, and the storm.

use crate::hue;
use super::*;
use crate::look;

fn sky() -> Color32 {
    hue::rgb(142, 160, 244)
}
fn fire() -> Color32 {
    hue::rgb(238, 128, 72)
}
fn sides() -> [Color32; 2] {
    [hue::rgb(170, 146, 240), hue::rgb(110, 206, 196)]
}

fn under(painter: &Painter, curve: &[Pos2], bottom: f32, color: Color32) {
    for w in curve.windows(2) {
        painter.add(Shape::convex_polygon(vec![w[0], w[1], pos2(w[1].x, bottom), pos2(w[0].x, bottom)], color, Stroke::NONE));
    }
}

/// What is left of a hit, as time goes by.
pub fn skies(s: &mut Screen) {
    let rect = s.rect;
    s.painter(rect).rect_filled(rect, 3.0, hue::pit());
    let frozen = s.get("freeze") > 0.5;
    let walls = ["gated", "backwards"].contains(&s.module.spec().param("sky").map(|p| p.show(s.module.get(p))).unwrap_or_default().as_str());
    let (decay, before) = (s.get("decay"), s.get("predelay"));
    // the whole tail is seen, in steps that do not move under the hand
    let lasts = before + if walls { decay.min(2.0) * 1.15 } else { decay * (1.0 + 0.4 * s.get("rise")) };
    let whole = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 90.0].into_iter().find(|w| *w >= lasts).unwrap_or(90.0);
    let x = |t: f32| rect.left() + 8.0 + t / whole * (rect.width() - 16.0);
    let y = |db: f32| rect.top() + 12.0 - db.max(-66.0) / 66.0 * (rect.height() - 26.0);
    let painter = s.painter(rect);
    for n in 0..=4 {
        let t = whole * n as f32 / 4.0;
        painter.vline(x(t), rect.y_range(), Stroke::new(1.0, hue::grid()));
        painter.text(pos2(x(t) + 3.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, if whole < 2.0 { format!("{:.0} ms", t * 1000.0) } else { format!("{t} s") }, FontId::proportional(9.0), shade(hue::dim(), 0.7));
    }
    let n = (rect.width() / 2.0) as usize;
    let values = s.values.clone();
    let curve: Vec<Pos2> = (0..=n).map(|i| whole * i as f32 / n as f32).map(|t| pos2(x(t), y(draw::sky(&values, t)))).collect();
    under(&painter, &curve, rect.bottom(), sky().gamma_multiply(0.12));
    // grains of the tail, always the same ones
    for (i, p) in curve.iter().enumerate().step_by(3) {
        let throw = ((i * 7919) % 101) as f32 / 101.0;
        painter.vline(p.x, p.y + (rect.bottom() - p.y) * throw * 0.7..=rect.bottom(), Stroke::new(1.0, sky().gamma_multiply(0.22)));
    }
    painter.add(Shape::line(curve, Stroke::new(2.0, hue::ink())));
    painter.vline(x(0.0), y(0.0)..=rect.bottom(), Stroke::new(2.0, hue::lit()));
    if frozen {
        painter.text(rect.center(), Align2::CENTER_CENTER, "frozen", FontId::proportional(13.0), hue::lit());
        return;
    }
    // where it is 30 dB lower: it goes with the hand
    let half = if walls { before + decay.min(2.0) } else { lasts - decay * 0.5 };
    let at = pos2(x(half), y(draw::sky(&values, half * 0.999)));
    let r = s.handle(at, Vec2::splat(22.0), "tail");
    if let Some(delta) = s.moved(&r) {
        let op = s.set("decay", decay * (1.0 + delta.x / (at.x - x(before)).max(20.0)));
        s.drag("The tail", vec![op]);
    }
    s.painter(rect).circle(at, 7.0, sky(), Stroke::new(1.5, if r.hovered() || r.dragged() { hue::ink() } else { hue::pit() }));
    r.on_hover_text(format!("{decay:.2} s: to a side it lasts more or less"));
}

/// The repeats of both ladders: when they come and at what pitch.
pub fn ladders(s: &mut Screen) {
    let rect = s.rect;
    s.painter(rect).rect_filled(rect, 3.0, hue::pit());
    let painter = s.painter(rect);
    const LONG: f32 = 2.0;
    let x = |t: f32| rect.left() + 14.0 + t / LONG * (rect.width() - 28.0);
    let y = |semi: f32| rect.center().y - semi / 30.0 * (rect.height() / 2.0 - 8.0);
    for octave in -2..=2 {
        painter.hline(rect.x_range(), y(octave as f32 * 12.0), Stroke::new(1.0, if octave == 0 { hue::gray(74) } else { hue::grid() }));
    }
    for n in 0..=4 {
        painter.text(pos2(x(n as f32 * 0.5), rect.bottom() - 2.0), Align2::CENTER_BOTTOM, format!("{} s", n as f32 * 0.5), FontId::proportional(9.0), shade(hue::dim(), 0.7));
    }
    for (k, name) in ["a", "b"].into_iter().enumerate() {
        let key = |what: &str| format!("{name}_{what}");
        let step = s.get(&key("semi")) + s.get(&key("fine")) / 100.0;
        let synced = s.get(&key("time")) > 0.5;
        // the length of a step of the song is only known there: a 120 to look at
        let time = if synced { [0.0, 0.5, 0.667, 1.0, 1.333, 1.5, 2.0, 2.667, 3.0, 4.0, 6.0, 8.0, 16.0, 32.0, 64.0, 128.0][(s.get(&key("time")) as usize).min(15)] * 0.125 } else { s.get(&key("delay")) };
        let (climb, loud) = (s.get(&key("back")), ((s.get(&key("level")) + 40.0) / 40.0).clamp(0.0, 1.15));
        let mut last = pos2(x(0.0), y(0.0));
        let mut have = loud;
        for n in 1..=24 {
            let at = pos2(x(time * n as f32), y(step * n as f32));
            if have < 0.06 || at.x > rect.right() || !rect.y_range().contains(at.y) {
                break;
            }
            painter.line_segment([last, at], Stroke::new(1.5, sides()[k].gamma_multiply(0.25 + 0.35 * have)));
            painter.circle_filled(at, 2.0 + 4.0 * have, sides()[k].gamma_multiply(0.3 + 0.6 * have.min(1.0)));
            last = at;
            have *= climb;
        }
        let at = pos2(x(time).min(rect.right() - 12.0), y(step).clamp(rect.top() + 8.0, rect.bottom() - 8.0));
        let r = s.handle(at, Vec2::splat(22.0), name);
        // the pitch goes by semitones: what is left of the way waits for the next move
        let waits = Id::unique(("ladder", s.id, name));
        if let Some(delta) = s.moved(&r) {
            let gone = s.ui.data(|d| d.get_temp::<f32>(waits)).unwrap_or(0.0) - delta.y / (rect.height() / 2.0 - 8.0) * 30.0;
            s.ui.data_mut(|d| d.insert_temp(waits, gone.fract()));
            let mut ops = Vec::new();
            if gone.trunc() != 0.0 {
                ops.push(s.set(&key("semi"), s.get(&key("semi")) + gone.trunc()));
            }
            if !synced && delta.x != 0.0 {
                ops.push(s.set(&key("delay"), time + delta.x / (rect.width() - 28.0) * LONG));
            }
            if !ops.is_empty() {
                s.drag(&format!("Ladder {}", name.to_uppercase()), ops);
            }
        }
        if r.drag_stopped() {
            s.ui.data_mut(|d| d.remove::<f32>(waits));
        }
        s.painter(rect).circle(at, 8.5, sides()[k], Stroke::new(1.5, if r.hovered() || r.dragged() { hue::ink() } else { hue::pit() }));
        s.painter(rect).text(at, Align2::CENTER_CENTER, name.to_uppercase(), FontId::proportional(10.0), hue::pit());
        r.on_hover_text(format!("{step:+.2} semitones, {time:.3} s: up its pitch, to a side its delay"));
    }
    s.painter(rect).circle_filled(pos2(x(0.0), y(0.0)), 4.0, hue::lit());
}

/// The horn and the drum from above, as they turn now.
pub fn merry(s: &mut Screen) {
    let rect = s.rect;
    let painter = s.painter(rect);
    painter.rect_filled(rect, 3.0, hue::pit());
    let said = s.controller.said(s.id);
    let far = s.get("far");
    let angle = s.get("angle").to_radians();
    for (k, (name, color)) in [("Horn", hue::rgb(226, 172, 96)), ("Drum", hue::rgb(178, 112, 76))].into_iter().enumerate() {
        let middle = pos2(rect.left() + rect.width() * (0.3 + 0.4 * k as f32), rect.center().y - 4.0);
        let r = rect.height() * 0.33;
        let (turn, speed) = (said[2 * k] * std::f32::consts::TAU, said[2 * k + 1]);
        painter.rect(Rect::from_center_size(middle, Vec2::splat(r * 2.3)), 5.0, look::mix(hue::pit(), color, 0.1), Stroke::new(1.0, look::mix(hue::pit(), color, 0.35)), StrokeKind::Inside);
        painter.circle(middle, r, look::mix(hue::pit(), color, 0.16), Stroke::new(1.0, color.gamma_multiply(0.5)));
        // the mouth opens towards the front
        let to = |a: f32, d: f32| middle + vec2(a.sin(), -a.cos()) * d;
        let open = if k == 0 { 0.32 } else { 0.6 };
        painter.add(Shape::convex_polygon(vec![to(turn + 1.57, r * 0.1), to(turn - 1.57, r * 0.1), to(turn - open, r * 0.94), to(turn + open, r * 0.94)], color.gamma_multiply(0.85), Stroke::NONE));
        if k == 0 {
            // the other mouth is only there for the weight
            painter.add(Shape::convex_polygon(vec![to(turn + 1.57, r * 0.1), to(turn - 1.57, r * 0.1), to(turn + std::f32::consts::PI + open, r * 0.94), to(turn + std::f32::consts::PI - open, r * 0.94)], color.gamma_multiply(0.25), Stroke::NONE));
        }
        painter.circle_filled(middle, r * 0.14, color);
        for side in [-0.5, 0.5] {
            let at = to(side * angle, r * (1.25 + 0.35 * far));
            painter.circle(at, 4.5, hue::ink(), Stroke::new(1.5, hue::pit()));
        }
        painter.text(pos2(middle.x, rect.bottom() - 3.0), Align2::CENTER_BOTTOM, format!("{name}  {speed:.1} Hz"), FontId::proportional(11.0), hue::dim());
    }
    // the speed is what one plays: it is changed here too
    let now = s.get("speed") as usize;
    for (i, name) in ["Stop", "Slow", "Fast"].into_iter().enumerate() {
        let at = pos2(rect.center().x, rect.top() + 34.0 + 32.0 * i as f32);
        let r = s.handle(at, vec2(58.0, 26.0), name);
        if r.clicked() {
            let op = s.set("speed", i as f32);
            s.drag("The speed", vec![op]);
        }
        let on = now == i;
        s.painter(rect).rect_filled(r.rect, 5.0, if on { hue::full() } else if r.hovered() { hue::gray(58) } else { hue::gray(38) });
        s.painter(rect).text(at, Align2::CENTER_CENTER, name, look::strong(12.0), if on { look::ink_on(hue::lit()) } else { hue::ink() });
    }
}

/// The curve of each stage, and where the sound is in it.
pub fn weather(s: &mut Screen) {
    let rect = s.rect;
    let gap = 8.0;
    let wide = (rect.width() - 2.0 * gap) / 3.0;
    let loud = s.controller.said(s.id)[0].clamp(0.0, 1.0);
    let route = s.get("route") as usize;
    let parts = [["1", "2", "3"], ["1", "2", "3"], ["1", "2", "3"], ["1", "2", "3"], ["1 · lows", "2 · mids", "3 · highs"], ["1 · middle", "2 · sides", "3 · both"]][route.min(5)];
    let values = s.values.clone();
    for k in 0..3 {
        let one = Rect::from_min_size(pos2(rect.left() + k as f32 * (wide + gap), rect.top()), vec2(wide, rect.height()));
        let name = ["a", "b", "c"][k];
        let painter = s.painter(one);
        painter.rect_filled(one, 3.0, hue::pit());
        let (cx, cy) = (one.center().x, one.center().y + 4.0);
        let (kx, ky) = (one.width() / 2.0 - 8.0, one.height() / 2.0 - 18.0);
        painter.hline(one.x_range(), cy, Stroke::new(1.0, hue::grid()));
        painter.vline(cx, one.y_range(), Stroke::new(1.0, hue::grid()));
        let n = (one.width() / 2.0) as usize;
        let xs: Vec<f32> = (0..=n).map(|i| i as f32 / n as f32 * 2.0 - 1.0).collect();
        let ys = draw::bent(&values, k, &xs);
        let most = ys.iter().fold(1.0f32, |m, y| m.max(y.abs()));
        let curve: Vec<Pos2> = xs.iter().zip(&ys).map(|(x, y)| pos2(cx + x * kx, cy - y / most * ky)).collect();
        // what is used of it now
        let used: Vec<Pos2> = curve.iter().zip(&xs).filter(|(_, x)| x.abs() <= loud).map(|(p, _)| *p).collect();
        painter.add(Shape::line(curve, Stroke::new(1.5, look::mix(hue::pit(), hue::ink(), 0.6))));
        if used.len() > 1 {
            painter.add(Shape::line(used, Stroke::new(3.0, fire())));
        }
        let shown = s.module.spec().param(&format!("{name}_bend")).map(|p| p.show(s.module.get(p))).unwrap_or_default();
        painter.text(one.left_top() + vec2(7.0, 5.0), Align2::LEFT_TOP, parts[k], look::strong(11.0), hue::dim());
        painter.text(one.right_top() + vec2(-7.0, 5.0), Align2::RIGHT_TOP, shown, FontId::proportional(11.0), hue::ink());
        let key = format!("{name}_drive");
        let r = s.handle(one.center(), one.size(), &key);
        if let Some(delta) = s.moved(&r) {
            let op = s.set(&key, s.get(&key) - delta.y * 0.25 + delta.x * 0.05);
            s.drag(&format!("Stage {}", k + 1), vec![op]);
        }
        if r.hovered() || r.dragged() {
            s.painter(one).rect_stroke(one, 3.0, Stroke::new(1.0, fire().gamma_multiply(0.7)), StrokeKind::Inside);
            s.painter(one).text(one.left_bottom() + vec2(7.0, -5.0), Align2::LEFT_BOTTOM, format!("{:.1} dB", s.get(&key)), FontId::proportional(11.0), fire());
        }
    }
}

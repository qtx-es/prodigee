//! The loudspeaker from above with its two microphones, that are dragged, and what
//! they hear.

use crate::hue;
use super::*;
use crate::look;

fn two() -> [Color32; 2] {
    [hue::rgb(240, 178, 74), hue::rgb(98, 190, 214)]
}
/// From the middle of the cone to its edge, in centimetres, and as far as they go.
const CONE: f32 = 13.0;
const AWAY: f32 = 45.0;

pub fn show(s: &mut Screen) {
    let rect = s.rect.with_max_y(s.rect.bottom() - 6.0);
    let (left, right) = (rect.with_max_x(rect.left() + rect.width() * 0.44), rect.with_min_x(rect.left() + rect.width() * 0.44 + 6.0));
    let none = s.get("cab") < 0.5;
    speaker(s, left, none);
    curves(s, right, none);
}

fn speaker(s: &mut Screen, rect: Rect, none: bool) {
    let painter = s.painter(rect);
    painter.rect_filled(rect, 4.0, hue::pit());
    if none {
        painter.text(rect.center(), Align2::CENTER_CENTER, "No cabinet: it goes out as it is", FontId::proportional(12.0), hue::dim());
        return;
    }
    // the box, cut in two, with its cone inside
    let front = rect.left() + 58.0;
    let (middle, half) = (rect.center().y, rect.height() / 2.0 - 14.0);
    let wood = hue::rgb(74, 52, 36);
    painter.rect_filled(Rect::from_min_max(rect.min, pos2(front, rect.bottom())), 4.0, look::mix(hue::pit(), wood, 0.55));
    for y in [rect.top() + 7.0, rect.bottom() - 7.0] {
        painter.line_segment([pos2(rect.left() + 4.0, y), pos2(front, y)], Stroke::new(5.0, wood));
    }
    let back = front - 32.0;
    painter.rect_filled(Rect::from_center_size(pos2(back - 9.0, middle), vec2(18.0, half * 0.62)), 2.0, hue::gray(64));
    for up in [-1.0, 1.0] {
        let cone = [pos2(front - 2.0, middle + up * half), pos2(front - 7.0, middle + up * half * 0.94), pos2(back + 4.0, middle + up * half * 0.26)];
        painter.line(cone.to_vec(), Stroke::new(3.0, hue::rgb(142, 128, 108)));
    }
    // it moves with what sounds
    let push = s.controller.sound(s.id).iter().rev().take(512).fold(0.0f32, |m, x| m.max(x.abs())).min(1.0) * 4.0;
    let cap: Vec<Pos2> = (0..=12).map(|i| {
        let t = i as f32 / 6.0 - 1.0;
        pos2(back + 4.0 + (9.0 + push) * (1.0 - t * t).max(0.0).sqrt(), middle + t * half * 0.26)
    }).collect();
    painter.line(cap, Stroke::new(2.5, hue::rgb(196, 178, 150)));
    painter.vline(front, rect.y_range(), Stroke::new(1.0, hue::gray(96)));

    // how far they are
    let long = rect.right() - 26.0 - (front + 14.0);
    let x = |far: f32| front + 14.0 + far * long;
    for cm in [0.0, 10.0, 20.0, 30.0, 40.0] {
        let at = x(cm / AWAY);
        painter.vline(at, rect.y_range(), Stroke::new(1.0, hue::grid()));
        painter.text(pos2(at + 3.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, format!("{cm:.0}{}", if cm == 0.0 { "" } else { " cm" }), FontId::proportional(9.0), shade(hue::dim(), 0.7));
    }
    painter.hline(front..=rect.right(), middle, Stroke::new(1.0, hue::grid()));

    let blend = s.get("second");
    // the first one is above the middle of the cone, and the second below, so that
    // both are seen when they are in the same place
    let mics = [("place", "far", "mic", 1.0 - blend, -1.0, "microphone 1"), ("place2", "far2", "mic2", blend, 1.0, "microphone 2")];
    for (n, (place, far, kind, much, side, name)) in mics.into_iter().enumerate() {
        let at = pos2(x(s.get(far)), middle + side * (9.0 + s.get(place) * (half - 12.0)));
        let r = s.handle(at + vec2(8.0, 0.0), vec2(40.0, 22.0), name);
        if let Some(by) = s.moved(&r) {
            let ops = vec![s.set(far, s.get(far) + by.x / long), s.set(place, s.get(place) + side * by.y / (half - 12.0))];
            s.drag(if n == 0 { "Microphone 1" } else { "Microphone 2" }, ops);
        }
        if r.double_clicked() {
            let ops = [far, place].iter().filter_map(|k| s.module.spec().param(k).map(|p| Op::set(s.id, k, p.default))).collect();
            s.drag(name, ops);
        }
        let lit = r.hovered() || r.dragged();
        let color = two()[n].gamma_multiply(if lit { 1.0 } else { 0.35 + 0.65 * much });
        let painter = s.painter(rect);
        // where it looks
        painter.line_segment([pos2(front - 1.0, at.y), at], Stroke::new(1.0, color.gamma_multiply(0.45)));
        microphone(&painter, at, s.get(kind) as usize, color, lit);
        painter.text(at + vec2(26.0, 0.0), Align2::LEFT_CENTER, format!("{}", n + 1), FontId::proportional(11.0), color);
        r.on_hover_cursor(CursorIcon::Grab).on_hover_text(format!("Microphone {}: {:.0} cm from the middle, {:.0} cm away, {:.0} % of the sound\nDrag it. Double click: where it was", n + 1, s.get(place) * CONE, 2.0 + s.get(far) * AWAY, much * 100.0));
    }
}

/// Each kind has its shape.
fn microphone(painter: &Painter, at: Pos2, kind: usize, color: Color32, lit: bool) {
    let edge = Stroke::new(1.2, if lit { hue::ink() } else { shade(color, 0.5) });
    let body = |from: f32, long: f32, tall: f32, round: f32| {
        painter.rect(Rect::from_min_size(at + vec2(from, -tall / 2.0), vec2(long, tall)), round, color, edge, StrokeKind::Inside);
    };
    match kind {
        // a long one without corners
        2 => body(0.0, 9.0, 19.0, 4.0),
        3 => {
            body(8.0, 13.0, 8.0, 2.0);
            painter.circle(at + vec2(5.0, 0.0), 7.0, color, edge);
        }
        4 => {
            body(10.0, 12.0, 11.0, 2.0);
            body(0.0, 13.0, 16.0, 6.0);
        }
        _ => {
            body(7.0, 15.0, 7.0, 2.0);
            body(0.0, 9.0, 11.0, 3.0);
        }
    }
}

fn curves(s: &mut Screen, rect: Rect, none: bool) {
    let width = s.grid(rect);
    if none {
        return;
    }
    let (xs, freqs) = width.points();
    // a real loudspeaker takes a moment to add up, and it only changes with a knob
    let key = Id::unique(("heard", s.id));
    let (was, curves) = s.ui.data(|d| d.get_temp::<(Vec<f32>, std::sync::Arc<[Vec<f32>; 3]>)>(key)).filter(|k| k.0 == s.values && k.1[0].len() == freqs.len()).unwrap_or_else(|| (s.values.clone(), std::sync::Arc::new(draw::heard(&s.values, &freqs))));
    s.ui.data_mut(|d| d.insert_temp(key, (was, curves.clone())));
    // the loudest part of the voice of a guitar goes near the top
    let top = curves.iter().flat_map(|c| c.iter()).copied().fold(-100.0, f32::max) + 4.0;
    let y = |db: f32| rect.top() + 8.0 + (top - db) / 42.0 * (rect.height() - 20.0);
    let painter = s.painter(rect);
    let blend = s.get("second");
    let line = |c: &[f32]| xs.iter().zip(c).map(|(x, db)| pos2(*x, y(*db).min(rect.bottom() + 5.0))).collect::<Vec<_>>();
    if blend > 0.0 {
        for (n, much) in [1.0 - blend, blend].into_iter().enumerate() {
            painter.line(line(&curves[n]), Stroke::new(1.2, two()[n].gamma_multiply(0.25 + 0.45 * much)));
        }
    }
    painter.line(line(&curves[2]), Stroke::new(2.0, if blend > 0.0 { hue::ink() } else { two()[0] }));
    let (says, color) = if blend > 0.0 { ("Both together", hue::ink()) } else { ("Microphone 1", two()[0]) };
    painter.text(rect.right_top() + vec2(-6.0, 5.0), Align2::RIGHT_TOP, says, FontId::proportional(10.0), color);
}

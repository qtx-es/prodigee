//! The synths: what each of their parts is, and which one is being touched.

use crate::hue;
use super::*;
use crate::{look, picture};
use prodigee_core::modules::{neighbours as kit, plush};

fn leaf() -> Color32 {
    hue::rgb(134, 206, 128)
}

/// The turn of each oscillator, bent and split.
pub fn basil(s: &mut Screen) {
    let rect = s.rect;
    let gap = 8.0;
    let wide = (rect.width() - 3.0 * gap) / 4.0;
    let values = s.values.clone();
    for k in 0..4 {
        let one = Rect::from_min_size(pos2(rect.left() + k as f32 * (wide + gap), rect.top()), vec2(wide, rect.height()));
        let painter = s.painter(one);
        painter.rect_filled(one, 3.0, hue::pit());
        let key = |what: &str| format!("o{}_{what}", k + 1);
        let heard = s.get(&key("level")).max(s.get(&key("other")));
        let inside = one.shrink2(vec2(8.0, 18.0));
        painter.hline(inside.x_range(), inside.center().y, Stroke::new(1.0, hue::grid()));
        let n = inside.width() as usize;
        let turns: Vec<f32> = (0..=n).map(|i| i as f32 / n as f32 * 1.999).map(|t| t.fract()).collect();
        let points: Vec<Pos2> = draw::turn(&values, k, &turns).into_iter().enumerate().map(|(i, y)| pos2(inside.left() + i as f32, inside.center().y - y.clamp(-1.0, 1.0) * inside.height() / 2.0)).collect();
        // those that are not heard still can move others
        painter.add(Shape::line(points, Stroke::new(1.8, if heard > 0.0 { leaf() } else { shade(leaf(), 0.5) })));
        painter.text(one.left_top() + vec2(7.0, 4.0), Align2::LEFT_TOP, k + 1, look::strong(11.0), if heard > 0.0 { hue::ink() } else { hue::dim() });
        painter.text(one.right_top() + vec2(-7.0, 4.0), Align2::RIGHT_TOP, format!("bend {:.0} %, splits {:.1}", s.get(&key("much")) * 100.0, s.get(&key("splits"))), FontId::proportional(10.0), hue::dim());
        let r = s.handle(one.center(), one.size(), &format!("turn {}", k + 1));
        if let Some(by) = s.moved(&r) {
            let mut ops = Vec::new();
            if by.x != 0.0 {
                ops.push(s.set(&key("splits"), s.get(&key("splits")) + by.x * 0.05));
            }
            if by.y != 0.0 {
                ops.push(s.set(&key("much"), s.get(&key("much")) - by.y / 90.0));
            }
            s.drag(&format!("Oscillator {}", k + 1), ops);
        }
        if r.hovered() || r.dragged() {
            s.painter(one).rect_stroke(one, 3.0, Stroke::new(1.0, leaf().gamma_multiply(0.6)), StrokeKind::Inside);
        }
        r.on_hover_text("Up its bend, to a side how many times it splits");
    }
}

/// The eight layers: which are on, how loud, and the one whose knobs are below.
pub fn plush(s: &mut Screen) {
    let rect = s.rect;
    let gap = 6.0;
    let wide = (rect.width() - 7.0 * gap) / 8.0;
    let said = s.controller.said(s.id);
    let spec = s.module.spec();
    for k in 0..plush::LAYERS {
        let one = Rect::from_min_size(pos2(rect.left() + k as f32 * (wide + gap), rect.top()), vec2(wide, rect.height() - 4.0));
        let at = k * plush::EACH;
        let (on, level) = (s.values[at + plush::ON] > 0.5, s.values[at + plush::LEVEL]);
        let chosen = s.page == k;
        let r = s.handle(one.center(), one.size(), &format!("layer {}", k + 1));
        if r.clicked() {
            s.choose(k);
        }
        let lamp = pos2(one.left() + 13.0, one.top() + 13.0);
        let light = s.handle(lamp, Vec2::splat(20.0), &format!("layer {} on", k + 1));
        if light.clicked() {
            let op = s.set(spec.params[at + plush::ON].key, if on { 0.0 } else { 1.0 });
            s.actions.push(Action::Edit(format!("Layer {} of {}", k + 1, s.id), vec![op]));
            s.choose(k);
        }
        let color = hue::rgb(222, 128, 196);
        let ink = if on { hue::ink() } else { shade(hue::dim(), 0.8) };
        let painter = s.painter(one);
        painter.rect_filled(one, 5.0, if chosen { look::mix(hue::pit(), color, 0.2) } else if r.hovered() { hue::gray(34) } else { hue::pit() });
        if chosen {
            painter.rect_stroke(one, 5.0, Stroke::new(1.5, hue::lit()), StrokeKind::Inside);
        }
        painter.circle(lamp, 4.5, if on { hue::lit() } else { hue::gray(44) }, Stroke::new(1.0, if light.hovered() { hue::ink() } else { hue::gray(80) }));
        painter.text(lamp + vec2(11.0, 0.0), Align2::LEFT_CENTER, format!("Layer {}", k + 1), look::strong(11.0), ink);
        let wave = &spec.params[at + 1];
        let name = wave.show(s.values[at + 1]);
        painter.text(pos2(one.left() + 9.0, one.top() + 34.0), Align2::LEFT_CENTER, &name, FontId::proportional(11.0), if on { color } else { ink });
        let arp = &spec.params[at + 23];
        if s.values[at + 23] > 0.5 {
            painter.text(pos2(one.left() + 9.0, one.top() + 50.0), Align2::LEFT_CENTER, format!("{} {}", arp.show(s.values[at + 23]), spec.params[at + 24].show(s.values[at + 24])), FontId::proportional(10.0), hue::dim());
        }
        picture::wave(s.ui, Rect::from_center_size(pos2(one.right() - 18.0, one.top() + 33.0), vec2(20.0, 12.0)), &name, ink);
        // how loud it is, and how loud it sounds
        let bar = Rect::from_min_max(pos2(one.left() + 9.0, one.bottom() - 18.0), pos2(one.right() - 9.0, one.bottom() - 12.0));
        let place = |db: f32| bar.left() + ((db + 40.0) / 46.0).clamp(0.0, 1.0) * bar.width();
        let grip = s.handle(bar.center(), vec2(bar.width(), 20.0), &format!("layer {} level", k + 1));
        if grip.clicked() || grip.drag_started() {
            s.choose(k);
        }
        if let Some(by) = s.moved(&grip) {
            let op = s.set(spec.params[at + plush::LEVEL].key, level + by.x / bar.width() * 46.0);
            s.drag(&format!("Layer {}", k + 1), vec![op]);
        }
        let painter = s.painter(one);
        painter.rect_filled(bar, 3.0, hue::gray(40));
        painter.rect_filled(bar.with_max_x(place(level)), 3.0, shade(if on { color } else { hue::dim() }, 0.45));
        if on && said[k] > 1e-3 {
            painter.rect_filled(bar.with_max_x(place(20.0 * said[k].log10() + level).min(place(level))), 3.0, color);
        }
        painter.circle(pos2(place(level), bar.center().y), if grip.hovered() || grip.dragged() { 6.5 } else { 5.0 }, ink, Stroke::new(1.5, hue::pit()));
        grip.on_hover_text(format!("{level:.1} dB"));
    }
}

/// Every sine of a note in the middle of the keyboard, and the lens over them.
pub fn lightyear(s: &mut Screen) {
    let rect = s.rect;
    s.painter(rect).rect_filled(rect, 4.0, hue::pit());
    let inside = rect.shrink2(vec2(10.0, 14.0));
    let x = |f: f32| inside.left() + (f / 40.0).max(1.0).log2() / 500f32.log2() * inside.width();
    let y = |a: f32| inside.bottom() - ((a + 66.0) / 78.0).clamp(0.0, 1.0) * inside.height();
    let painter = s.painter(rect);
    for (f, name) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] {
        painter.vline(x(f), rect.y_range(), Stroke::new(1.0, hue::grid()));
        painter.text(pos2(x(f) + 4.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, name, FontId::proportional(9.0), shade(hue::dim(), 0.8));
    }
    let both = s.get("between") == 0.0;
    let (a, b) = (hue::rgb(126, 176, 255), hue::rgb(255, 178, 116));
    for (i, (f, level)) in draw::stars(&s.values, 48.0).into_iter().enumerate().rev() {
        if level < -66.0 || !(40.0..20000.0).contains(&f) {
            continue;
        }
        let color = if both && i >= 128 { b } else { a };
        let top = pos2(x(f), y(level));
        painter.vline(top.x, top.y..=inside.bottom(), Stroke::new(1.2, color.gamma_multiply(0.5)));
        painter.circle_filled(top, 1.0 + 1.8 * ((level + 50.0) / 50.0).clamp(0.0, 1.0), color);
    }
    painter.text(rect.left_top() + vec2(9.0, 5.0), Align2::LEFT_TOP, "C3, as the knobs are", FontId::proportional(10.0), hue::dim());
    if both {
        painter.text(rect.right_top() + vec2(-26.0, 5.0), Align2::RIGHT_TOP, "A", look::strong(11.0), a);
        painter.text(rect.right_top() + vec2(-10.0, 5.0), Align2::RIGHT_TOP, "B", look::strong(11.0), b);
    }
    if s.get("lens") > 0.0 {
        let (cutoff, peak) = (s.get("cutoff"), s.get("peak"));
        let at = pos2(x(cutoff).min(inside.right()), inside.bottom() - (0.15 + 0.7 * peak) * inside.height());
        let r = s.handle(at, Vec2::splat(24.0), "lens");
        if let Some(by) = s.moved(&r) {
            let mut ops = Vec::new();
            if by.x != 0.0 {
                ops.push(s.set("cutoff", cutoff * (by.x / inside.width() * 500f32.log2()).exp2()));
            }
            if by.y != 0.0 {
                ops.push(s.set("peak", peak - by.y / inside.height() / 0.7));
            }
            s.drag("Lens", ops);
        }
        let painter = s.painter(rect);
        painter.vline(at.x, rect.y_range(), Stroke::new(1.0, hue::lit().gamma_multiply(0.35)));
        painter.circle(at, 7.0, hue::lit(), Stroke::new(1.5, if r.hovered() || r.dragged() { hue::ink() } else { hue::pit() }));
        r.on_hover_text(format!("{cutoff:.0} Hz: to a side the cutoff, up the resonance"));
    }
}

/// The string between the fingers and the bridge, with the bow over it: its
/// place to a side, its weight down.
pub fn rosin(s: &mut Screen) {
    let rect = s.rect;
    let wood = hue::rgb(150, 92, 52);
    let bowed = s.get("bow") < 4.0;
    let long = rect.shrink2(vec2(26.0, 0.0));
    let line = rect.top() + rect.height() * 0.62;
    let painter = s.painter(rect);
    painter.rect_filled(rect, 4.0, hue::pit());
    // the fingerboard at the left and the bridge at the right
    let board = Rect::from_min_max(pos2(rect.left(), line + 8.0), pos2(long.left() + long.width() * 0.6, line + 26.0));
    painter.rect_filled(board, 2.0, hue::rgb(40, 34, 32));
    let bridge = long.right();
    painter.add(Shape::convex_polygon(vec![pos2(bridge - 5.0, line), pos2(bridge + 5.0, line), pos2(bridge + 11.0, rect.bottom()), pos2(bridge - 11.0, rect.bottom())], wood, Stroke::NONE));
    let (place, press) = (s.get("place"), s.get("press"));
    let at = bridge - place * long.width();
    let deep = 3.0 + 11.0 * press;
    let touch = pos2(at, line + if bowed { deep } else { -deep });
    painter.line(vec![pos2(rect.left(), line), touch, pos2(bridge, line), pos2(rect.right(), line + 16.0)], Stroke::new(2.0, hue::rgb(222, 206, 176)));
    for (part, name) in [(0.045, "glass"), (0.12, "full"), (0.26, "flute")] {
        painter.text(pos2(bridge - part * long.width(), rect.bottom() - 5.0), Align2::CENTER_BOTTOM, name, FontId::proportional(9.5), shade(hue::dim(), 0.9));
    }
    let hair = 22.0 + 20.0 * s.get("speed");
    if bowed {
        let top = rect.top() + 12.0;
        // seen from its side: the stick, the hair and what is between them
        painter.rect_filled(Rect::from_min_max(pos2(at - 7.0, top), pos2(at + 7.0, touch.y - 3.0)), 2.0, look::mix(hue::pit(), wood, 0.45));
        painter.rect_filled(Rect::from_center_size(pos2(at, top + 3.0), vec2(hair, 7.0)), 3.0, wood);
        painter.rect_filled(Rect::from_center_size(pos2(at, touch.y - 2.0), vec2(hair * 0.7, 5.0)), 2.0, hue::rgb(236, 228, 208));
    } else {
        painter.circle_filled(touch - vec2(0.0, 9.0), 10.0, look::mix(hue::pit(), wood, 0.8));
    }
    let r = s.handle(touch - vec2(0.0, 16.0), vec2(46.0, 56.0), "bow");
    if let Some(by) = s.moved(&r) {
        let mut ops = Vec::new();
        if by.x != 0.0 {
            ops.push(s.set("place", place - by.x / long.width()));
        }
        if by.y != 0.0 {
            ops.push(s.set("press", press + by.y / 70.0));
        }
        s.drag("Bow", ops);
    }
    let lit = r.hovered() || r.dragged();
    s.painter(rect).circle(touch, 5.0, hue::lit(), Stroke::new(1.5, if lit { hue::ink() } else { hue::pit() }));
    s.painter(rect).text(rect.left_top() + vec2(9.0, 6.0), Align2::LEFT_TOP, format!("weight {:.0} %, at {:.0} % from the bridge", press * 100.0, place * 100.0), FontId::proportional(10.0), hue::dim());
    r.on_hover_text("To a side its place on the string, down its weight");
}

/// The bass from the front: where it is plucked and where the pickup hears.
pub fn low_four(s: &mut Screen) {
    let rect = s.rect;
    let painter = s.painter(rect);
    let wood = hue::rgb(120, 76, 44);
    painter.rect_filled(rect, 4.0, hue::pit());
    let count = if s.get("neck") > 0.5 { 5 } else { 4 };
    let body = rect.left() + rect.width() * 0.56;
    let (nut, bridge) = (rect.left() + 12.0, rect.right() - 30.0);
    let long = bridge - nut;
    let neck = Rect::from_min_max(pos2(rect.left(), rect.top() + 17.0), pos2(body + 34.0, rect.bottom() - 17.0));
    painter.rect_filled(Rect::from_min_max(pos2(body, rect.top()), rect.max), 4.0, look::mix(hue::pit(), wood, 0.5));
    painter.rect_filled(neck, 2.0, hue::rgb(52, 38, 30));
    let fret = |n: f32| bridge - long * (-n / 12.0).exp2();
    for n in 1..=20 {
        painter.vline(fret(n as f32), neck.y_range(), Stroke::new(1.0, hue::gray(112)));
        if [3, 5, 7, 9, 15, 17, 19].contains(&n) {
            painter.circle_filled(pos2((fret(n as f32) + fret(n as f32 - 1.0)) / 2.0, neck.center().y), 2.5, hue::gray(150));
        }
    }
    let hand = s.get("low");
    let span = Rect::from_min_max(pos2(if hand > 0.0 { fret(hand - 1.0) } else { nut }, neck.top()), pos2(fret(hand + 4.0), neck.bottom()));
    painter.rect_filled(span, 2.0, hue::lit().gamma_multiply(0.13));
    let coils: &[f32] = match s.get("pickup") as usize {
        0 => &[0.155],
        1 => &[0.21],
        2 => &[0.075],
        3 => &[0.21, 0.075],
        4 => &[0.095, 0.12],
        _ => &[0.012],
    };
    for at in coils {
        painter.rect(Rect::from_center_size(pos2(bridge - at * long, rect.center().y), vec2(15.0, rect.height() - 30.0)), 3.0, hue::gray(20), Stroke::new(1.0, hue::gray(70)), StrokeKind::Inside);
    }
    painter.rect_filled(Rect::from_center_size(pos2(bridge + 6.0, rect.center().y), vec2(12.0, rect.height() - 34.0)), 2.0, hue::gray(140));
    let place = s.get("place");
    let at = bridge - place * long;
    for n in 0..count {
        let y = rect.top() + 25.0 + (rect.height() - 50.0) * n as f32 / (count - 1) as f32;
        painter.hline(rect.left()..=bridge, y, Stroke::new(1.0 + 0.6 * n as f32, hue::rgb(206, 200, 186)));
    }
    let r = s.handle(pos2(at, rect.center().y), vec2(26.0, rect.height()), "hand");
    if let Some(by) = s.moved(&r).filter(|by| by.x != 0.0) {
        let op = s.set("place", place - by.x / long);
        s.drag("Where it is plucked", vec![op]);
    }
    let lit = r.hovered() || r.dragged();
    let painter = s.painter(rect);
    painter.vline(at, rect.top() + 14.0..=rect.bottom() - 14.0, Stroke::new(if lit { 3.0 } else { 2.0 }, hue::lit()));
    painter.circle(pos2(at, rect.center().y), 7.0, hue::lit(), Stroke::new(1.5, if lit { hue::ink() } else { hue::pit() }));
    r.on_hover_text(format!("Plucked at {:.0} % from the bridge", place * 100.0));
    // and the left hand, along the neck
    let r = s.handle(span.center(), span.size(), "left hand");
    if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged()) {
        let near = (0..=12).min_by(|a, b| {
            let far = |n: &i32| (fret(*n as f32 + 1.5) - p.x).abs();
            far(a).total_cmp(&far(b))
        });
        if let Some(n) = near.filter(|n| *n as f32 != hand) {
            let op = s.set("low", n as f32);
            s.drag("Left hand", vec![op]);
        }
    }
    r.on_hover_text(format!("The hand, at fret {hand:.0}"));
}

fn corners() -> [Color32; 4] {
    [hue::rgb(240, 178, 74), hue::rgb(98, 190, 214), hue::rgb(226, 112, 128), hue::rgb(140, 204, 112)]
}

/// The square with a sound in each corner and the point that goes between them.
pub fn crossroads(s: &mut Screen) {
    let rect = s.rect.with_max_y(s.rect.bottom() - 6.0);
    let square = Rect::from_center_size(rect.center(), Vec2::splat(rect.height()));
    let side = (rect.width() - square.width()) / 2.0 - 12.0;
    let spec = s.module.spec();
    let said = s.controller.said(s.id);
    let (x, y) = (s.get("x"), s.get("y"));
    let painter = s.painter(rect);
    painter.rect_filled(square, 5.0, hue::pit());
    // the light of each corner, as far as it reaches
    const N: usize = 14;
    let cell = square.width() / N as f32;
    for i in 0..N * N {
        let (u, v) = (((i % N) as f32 + 0.5) / N as f32, ((i / N) as f32 + 0.5) / N as f32);
        let parts = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
        let mut color = hue::pit();
        for (k, c) in parts.iter().zip(corners()) {
            color = look::mix(color, c, 0.42 * k * k);
        }
        painter.rect_filled(Rect::from_min_size(square.min + vec2((i % N) as f32 * cell, (i / N) as f32 * cell), Vec2::splat(cell - 1.0)), 1.5, color);
    }
    let r = s.handle(square.center(), square.size(), "square");
    if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged() || r.clicked()) {
        let to = [((p.x - square.left()) / square.width()).clamp(0.0, 1.0), ((p.y - square.top()) / square.height()).clamp(0.0, 1.0)];
        let ops = vec![s.set("x", to[0]), s.set("y", to[1])];
        s.drag("The point", ops);
    }
    let place = |x: f32, y: f32| square.min + vec2(x * square.width(), y * square.height());
    let now = if s.get("path") > 0.0 && said[0] + said[1] > 0.0 { [said[0], said[1]] } else { [x, y] };
    let painter = s.painter(rect.expand(8.0));
    painter.line_segment([place(x, y), place(now[0], now[1])], Stroke::new(1.0, hue::ink().gamma_multiply(0.35)));
    painter.circle_stroke(place(x, y), 9.0, Stroke::new(1.5, hue::ink()));
    painter.circle_filled(place(now[0], now[1]), 5.0, hue::ink());
    r.on_hover_text("Drag the point");
    let weight = [(1.0 - now[0]) * (1.0 - now[1]), now[0] * (1.0 - now[1]), (1.0 - now[0]) * now[1], now[0] * now[1]];
    for k in 0..4 {
        let name = ["a", "b", "c", "d"][k];
        let tall = (rect.height() - 8.0) / 2.0;
        let left = if k % 2 == 0 { rect.left() } else { square.right() + 12.0 };
        let card = Rect::from_min_size(pos2(left, rect.top() + (k / 2) as f32 * (tall + 8.0)), vec2(side, tall));
        let p = spec.param(&format!("{name}_sound")).expect("each corner has one");
        let sound = p.show(s.get(p.key));
        let level = s.get(&format!("{name}_level"));
        let painter = s.painter(card);
        painter.rect_filled(card, 5.0, look::mix(hue::pit(), corners()[k], 0.08));
        painter.rect_filled(card.with_max_x(card.left() + 4.0), 2.0, corners()[k]);
        painter.text(card.left_top() + vec2(15.0, 10.0), Align2::LEFT_TOP, name.to_uppercase(), look::strong(17.0), corners()[k]);
        let kind = if sound.starts_with("wave ") { "calculated" } else if sound == "off" { "" } else { "recorded" };
        painter.text(card.left_top() + vec2(36.0, 9.0), Align2::LEFT_TOP, sound.trim_start_matches("wave "), look::strong(12.5), hue::ink());
        painter.text(card.left_top() + vec2(36.0, 25.0), Align2::LEFT_TOP, kind, FontId::proportional(10.0), hue::dim());
        let bar = Rect::from_min_max(pos2(card.left() + 16.0, card.bottom() - 22.0), pos2(card.right() - 14.0, card.bottom() - 16.0));
        painter.rect_filled(bar, 3.0, hue::gray(42));
        painter.rect_filled(bar.with_max_x(bar.left() + bar.width() * weight[k].max(0.0).sqrt()), 3.0, corners()[k].gamma_multiply(0.75));
        let place = |db: f32| bar.left() + ((db + 40.0) / 46.0).clamp(0.0, 1.0) * bar.width();
        let grip = s.handle(bar.center(), vec2(bar.width(), 22.0), &format!("corner {name} level"));
        if let Some(by) = s.moved(&grip).filter(|by| by.x != 0.0) {
            let op = s.set(&format!("{name}_level"), level + by.x / bar.width() * 46.0);
            s.drag(&format!("Layer {}", name.to_uppercase()), vec![op]);
        }
        let painter = s.painter(card);
        painter.circle(pos2(place(level), bar.center().y), if grip.hovered() || grip.dragged() { 6.5 } else { 5.0 }, hue::ink(), Stroke::new(1.5, hue::pit()));
        painter.text(card.right_top() + vec2(-12.0, 11.0), Align2::RIGHT_TOP, format!("{level:.1} dB"), FontId::proportional(10.0), hue::dim());
        grip.on_hover_text("Its level. What is filled is how much of it the point lets through");
    }
}

/// The kit from above, whose drums are played with a click, and its three
/// microphones.
pub fn neighbours(s: &mut Screen) {
    let rect = s.rect.with_max_y(s.rect.bottom() - 6.0);
    let (floor, desk) = rect.split_left_right_at_x(rect.right() - 330.0);
    let floor = floor.with_max_x(floor.right() - 8.0);
    let said = s.controller.said(s.id);
    s.painter(floor).rect_filled(floor, 5.0, look::mix(hue::pit(), hue::rgb(120, 84, 58), 0.16));
    // where each one is, how big, of which group and what key it plays
    let brass = hue::rgb(206, 166, 82);
    let skin = hue::rgb(226, 220, 206);
    let drums: [(&str, f32, f32, f32, usize, u8); 12] = [
        ("Kick", 0.50, 0.38, 0.23, 0, 36),
        ("Low", 0.72, 0.68, 0.17, 3, 43),
        ("Mid", 0.60, 0.23, 0.125, 3, 47),
        ("High", 0.42, 0.21, 0.115, 3, 50),
        ("Snare", 0.33, 0.66, 0.145, 1, 38),
        ("Side", 0.33, 0.66, 0.06, 1, 37),
        ("Hat", 0.17, 0.62, 0.13, 2, 42),
        ("Open", 0.135, 0.55, 0.055, 2, 46),
        ("Crash", 0.23, 0.22, 0.17, 4, 49),
        ("Ride", 0.80, 0.30, 0.19, 4, 51),
        ("Bell", 0.80, 0.30, 0.06, 4, 53),
        ("Crash 2", 0.93, 0.62, 0.13, 4, 57),
    ];
    let size = floor.height();
    for (name, x, y, r, group, key) in drums {
        let at = pos2(floor.left() + x * floor.width(), floor.top() + y * size);
        let r = r * size;
        let hit = s.handle(at, Vec2::splat(r * 2.0), &format!("drum {name}"));
        if hit.drag_started() || hit.clicked() {
            s.actions.push(Action::Preview(s.id.into(), key));
        }
        let glow = said[group].clamp(0.0, 1.0);
        let metal = group == 2 || group == 4;
        let base = if metal { brass } else { skin };
        let small = matches!(name, "Side" | "Bell" | "Open");
        let fill = shade(base, if small { 0.42 } else { 0.62 } + if hit.hovered() { 0.14 } else { 0.0 });
        let painter = s.painter(floor);
        painter.circle(at, r, fill.lerp_to_gamma(hue::lit(), glow * 0.7), Stroke::new(if metal { 1.0 } else { 4.0 }, if metal { shade(brass, 0.4) } else { hue::rgb(104, 46, 40) }));
        if metal && !small {
            for k in [0.75, 0.5] {
                painter.circle_stroke(at, r * k, Stroke::new(1.0, shade(brass, 0.5)));
            }
        }
        let below = match name { "Ride" => vec2(0.0, r * 0.62), "Snare" => vec2(0.0, r * 0.66), "Hat" => vec2(4.0, r * 0.45), _ => Vec2::ZERO };
        painter.text(at + below, Align2::CENTER_CENTER, name, FontId::proportional(if small { 8.5 } else { 10.0 }), hue::gray(18));
        hit.on_hover_text(kit::PIECES.iter().find(|p| p.1 == key).map_or(name, |p| p.0));
    }
    for (x, y) in [(0.36, 0.44), (0.66, 0.46)] {
        let at = pos2(floor.left() + x * floor.width(), floor.top() + y * size);
        s.painter(floor).circle(at, 4.0, hue::gray(30), Stroke::new(1.5, hue::lit().gamma_multiply(0.8)));
    }
    s.painter(desk).rect_filled(desk, 5.0, hue::pit());
    let wide = desk.width() / 3.0;
    for (k, (key, name, about)) in [("close", "Close", "one in each drum"), ("over", "Over", "two over the drummer"), ("room", "Room", "")].into_iter().enumerate() {
        let one = Rect::from_min_size(desk.min + vec2(k as f32 * wide, 0.0), vec2(wide, desk.height()));
        let level = s.get(key);
        let track = Rect::from_min_max(pos2(one.center().x - 3.0, one.top() + 48.0), pos2(one.center().x + 3.0, one.bottom() - 28.0));
        let y = |db: f32| track.bottom() - ((db + 40.0) / 46.0).clamp(0.0, 1.0) * track.height();
        let r = s.handle(track.center(), vec2(48.0, track.height() + 16.0), &format!("microphone {key}"));
        if let Some(by) = s.moved(&r).filter(|by| by.y != 0.0) {
            let op = s.set(key, level.max(-40.0) - by.y / track.height() * 46.0);
            s.drag(name, vec![op]);
        }
        let painter = s.painter(one);
        painter.text(pos2(one.center().x, one.top() + 15.0), Align2::CENTER_CENTER, name, look::strong(12.0), hue::ink());
        let about = if key == "room" { format!("{:.0} meters away", s.get("r_far")) } else { about.to_string() };
        painter.text(pos2(one.center().x, one.top() + 31.0), Align2::CENTER_CENTER, about, FontId::proportional(9.5), hue::dim());
        for db in [6.0, 0.0, -6.0, -12.0, -24.0, -40.0] {
            painter.hline(track.center().x - 12.0..=track.center().x + 12.0, y(db), Stroke::new(1.0, hue::gray(if db == 0.0 { 110 } else { 56 })));
        }
        painter.rect_filled(track, 3.0, hue::gray(46));
        painter.rect_filled(track.with_min_y(y(level)), 3.0, hue::lit().gamma_multiply(0.7));
        let cap = Rect::from_center_size(pos2(track.center().x, y(level)), vec2(34.0, 15.0));
        painter.rect(cap, 3.0, if r.hovered() || r.dragged() { hue::ink() } else { hue::gray(190) }, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
        painter.hline(cap.x_range().shrink(4.0), cap.center().y, Stroke::new(1.5, hue::gray(40)));
        painter.text(pos2(one.center().x, one.bottom() - 13.0), Align2::CENTER_CENTER, if level < -39.0 { "off".into() } else { format!("{level:.1} dB") }, FontId::proportional(10.0), hue::dim());
    }
}

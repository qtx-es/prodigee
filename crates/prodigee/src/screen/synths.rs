//! The synths: what each of their parts is, and which one is being touched.

use super::*;
use crate::{look, picture};
use prodigee_core::modules::plush;

const LEAF: Color32 = Color32::from_rgb(134, 206, 128);

/// The turn of each oscillator, bent and split.
pub fn basil(s: &mut Screen) {
    let rect = s.rect;
    let gap = 8.0;
    let wide = (rect.width() - 3.0 * gap) / 4.0;
    let values = s.values.clone();
    for k in 0..4 {
        let one = Rect::from_min_size(pos2(rect.left() + k as f32 * (wide + gap), rect.top()), vec2(wide, rect.height()));
        let painter = s.painter(one);
        painter.rect_filled(one, 3.0, PIT);
        let key = |what: &str| format!("o{}_{what}", k + 1);
        let heard = s.get(&key("level")).max(s.get(&key("other")));
        let inside = one.shrink2(vec2(8.0, 18.0));
        painter.hline(inside.x_range(), inside.center().y, Stroke::new(1.0, GRID));
        let n = inside.width() as usize;
        let turns: Vec<f32> = (0..=n).map(|i| i as f32 / n as f32 * 1.999).map(|t| t.fract()).collect();
        let points: Vec<Pos2> = draw::turn(&values, k, &turns).into_iter().enumerate().map(|(i, y)| pos2(inside.left() + i as f32, inside.center().y - y.clamp(-1.0, 1.0) * inside.height() / 2.0)).collect();
        // those that are not heard still can move others
        painter.add(Shape::line(points, Stroke::new(1.8, if heard > 0.0 { LEAF } else { shade(LEAF, 0.5) })));
        painter.text(one.left_top() + vec2(7.0, 4.0), Align2::LEFT_TOP, k + 1, look::strong(11.0), if heard > 0.0 { INK } else { DIM });
        painter.text(one.right_top() + vec2(-7.0, 4.0), Align2::RIGHT_TOP, format!("bend {:.0} %, splits {:.1}", s.get(&key("much")) * 100.0, s.get(&key("splits"))), FontId::proportional(10.0), DIM);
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
            s.painter(one).rect_stroke(one, 3.0, Stroke::new(1.0, LEAF.gamma_multiply(0.6)), StrokeKind::Inside);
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
        let color = Color32::from_rgb(222, 128, 196);
        let ink = if on { INK } else { shade(DIM, 0.8) };
        let painter = s.painter(one);
        painter.rect_filled(one, 5.0, if chosen { look::mix(PIT, color, 0.2) } else if r.hovered() { Color32::from_gray(34) } else { PIT });
        if chosen {
            painter.rect_stroke(one, 5.0, Stroke::new(1.5, LIT), StrokeKind::Inside);
        }
        painter.circle(lamp, 4.5, if on { LIT } else { Color32::from_gray(44) }, Stroke::new(1.0, if light.hovered() { INK } else { Color32::from_gray(80) }));
        painter.text(lamp + vec2(11.0, 0.0), Align2::LEFT_CENTER, format!("Layer {}", k + 1), look::strong(11.0), ink);
        let wave = &spec.params[at + 1];
        let name = wave.show(s.values[at + 1]);
        painter.text(pos2(one.left() + 9.0, one.top() + 34.0), Align2::LEFT_CENTER, &name, FontId::proportional(11.0), if on { color } else { ink });
        let arp = &spec.params[at + 23];
        if s.values[at + 23] > 0.5 {
            painter.text(pos2(one.left() + 9.0, one.top() + 50.0), Align2::LEFT_CENTER, format!("{} {}", arp.show(s.values[at + 23]), spec.params[at + 24].show(s.values[at + 24])), FontId::proportional(10.0), DIM);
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
        painter.rect_filled(bar, 3.0, Color32::from_gray(40));
        painter.rect_filled(bar.with_max_x(place(level)), 3.0, shade(if on { color } else { DIM }, 0.45));
        if on && said[k] > 1e-3 {
            painter.rect_filled(bar.with_max_x(place(20.0 * said[k].log10() + level).min(place(level))), 3.0, color);
        }
        painter.circle(pos2(place(level), bar.center().y), if grip.hovered() || grip.dragged() { 6.5 } else { 5.0 }, ink, Stroke::new(1.5, PIT));
        grip.on_hover_text(format!("{level:.1} dB"));
    }
}

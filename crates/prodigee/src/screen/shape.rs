//! The filters that move, and how the reverb fades.

use super::*;
use prodigee_core::modules::{filter as sound, reverb as space};

const COLORS: [Color32; 2] = [Color32::from_rgb(110, 214, 206), Color32::from_rgb(232, 146, 96)];

pub fn filter(s: &mut Screen) {
    let rect = s.rect;
    let width = s.grid(rect);
    s.sound(rect, "after", &s.controller.sound(s.id), SOUND);
    let said = s.controller.said(s.id);
    let y = |db: f32| rect.top() + (30.0 - db) / 66.0 * rect.height();
    s.painter(rect).hline(rect.x_range(), y(0.0), Stroke::new(1.0, Color32::from_gray(66)));
    let (xs, freqs) = width.points();
    let names = ["a", "b"];
    let kinds = names.map(|f| s.get(&format!("{f}_type")) as usize);
    let parallel = s.get("route") > 0.5 && kinds[0] > 0 && kinds[1] > 0;
    // what both sides do now; before the first block, where the knobs are
    for side in [1, 0] {
        let cutoffs = [0, 1].map(|f| if said[f * 2 + side] > 1.0 { said[f * 2 + side] } else { s.get(&format!("{}_cutoff", names[f])) });
        let curve: Vec<Pos2> = xs.iter().zip(&freqs).map(|(x, freq)| {
            let [a, b] = [0, 1].map(|f| sound::response(kinds[f], cutoffs[f], s.get(&format!("{}_reso", names[f])), *freq));
            let db = if parallel { 10.0 * ((10f32.powf(a / 10.0) + 10f32.powf(b / 10.0)) / 4.0).max(1e-9).log10() } else { a + b };
            pos2(*x, y(db).clamp(rect.top() - 4.0, rect.bottom() + 4.0))
        }).collect();
        s.painter(rect).add(Shape::line(curve, if side == 0 { Stroke::new(2.0, INK) } else { Stroke::new(1.5, Color32::from_gray(130)) }));
    }
    for f in 0..2 {
        if kinds[f] == 0 {
            continue;
        }
        let keys = ["cutoff", "reso", "lfo", "env"].map(|k| format!("{}_{k}", names[f]));
        let (cutoff, reso) = (s.get(&keys[0]), s.get(&keys[1]));
        let at = pos2(width.x(cutoff), rect.bottom() - 18.0 - reso * (rect.height() - 36.0));
        // how far it can be moved
        let far = s.get(&keys[2]).abs();
        let env = s.get(&keys[3]);
        let reach = |octaves: f32| width.x((cutoff * octaves.exp2()).clamp(20.0, 20000.0));
        s.painter(rect).hline(reach(-far + env.min(0.0))..=reach(far + env.max(0.0)), at.y, Stroke::new(3.0, COLORS[f].gamma_multiply(0.4)));
        s.painter(rect).circle_filled(pos2(width.x(said[f * 2].clamp(20.0, 20000.0)), at.y), 3.5, COLORS[f]);
        let r = s.handle(at, Vec2::splat(20.0), names[f]);
        if let Some(delta) = s.moved(&r) {
            let ops = vec![s.set(&keys[0], width.freq(at.x + delta.x)), s.set(&keys[1], reso - delta.y / (rect.height() - 36.0))];
            s.drag(&format!("Filter {}", names[f].to_uppercase()), ops);
        }
        s.painter(rect).circle(at, 8.0, COLORS[f], Stroke::new(1.5, if r.hovered() || r.dragged() { INK } else { PIT }));
        s.painter(rect).text(at, Align2::CENTER_CENTER, names[f].to_uppercase(), FontId::proportional(10.0), PIT);
        r.on_hover_text(format!("{cutoff:.0} Hz: to a side its cutoff, up its resonance"));
    }
}

/// Seconds of the tail at each frequency, over what comes out.
pub fn reverb(s: &mut Screen) {
    let rect = s.rect;
    let width = s.grid(rect);
    s.sound(rect, "after", &s.controller.sound(s.id), SOUND);
    // from a tenth of a second to a minute
    let y = |seconds: f32| rect.bottom() - (seconds / 0.1).max(1e-3).log(600.0).clamp(0.0, 1.0) * rect.height();
    for seconds in [0.3, 1.0, 3.0, 10.0, 30.0] {
        s.painter(rect).hline(rect.x_range(), y(seconds), Stroke::new(1.0, GRID));
        s.painter(rect).text(pos2(rect.right() - 3.0, y(seconds)), Align2::RIGHT_BOTTOM, format!("{seconds} s"), FontId::proportional(9.0), shade(DIM, 0.7));
    }
    let (xs, freqs) = width.points();
    let frozen = s.get("freeze") > 0.5;
    let values = s.values.clone();
    let fade = |freq: f32| if frozen { 60.0 } else { space::fade(&values, freq) };
    let curve: Vec<Pos2> = xs.iter().zip(&freqs).map(|(x, f)| pos2(*x, y(fade(*f)))).collect();
    let color = Color32::from_rgb(156, 164, 240);
    for w in curve.windows(2) {
        s.painter(rect).add(Shape::convex_polygon(vec![w[0], w[1], pos2(w[1].x, rect.bottom()), pos2(w[0].x, rect.bottom())], color.gamma_multiply(0.14), Stroke::NONE));
    }
    s.painter(rect).add(Shape::line(curve, Stroke::new(2.0, INK)));
    if frozen {
        s.painter(rect).text(rect.center(), Align2::CENTER_CENTER, "frozen", FontId::proportional(13.0), LIT);
        return;
    }
    let (decay, low, high, damp) = (s.get("decay"), s.get("low_decay"), s.get("high_decay"), s.get("damp"));
    let middle = (240.0 * damp).sqrt();
    // up a tenth of the screen is always as many times longer
    let times = |delta: Vec2| 600f32.powf(-delta.y / rect.height());
    let last = (damp * 2.5).min(17000.0);
    for (name, freq) in [("lows", 45.0), ("tail", middle), ("highs", last)] {
        let at = pos2(width.x(freq), y(fade(freq)));
        let r = s.handle(at, Vec2::splat(20.0), name);
        if let Some(delta) = s.moved(&r) {
            let ops = match name {
                "lows" => vec![s.set("low_decay", low * times(delta))],
                "tail" => vec![s.set("decay", decay * times(delta))],
                _ => vec![s.set("damp", damp * width.freq(at.x + delta.x) / freq), s.set("high_decay", high * times(delta).powf(1.6))],
            };
            s.drag(&format!("The {name}"), ops);
        }
        s.painter(rect).circle(at, 7.0, color, Stroke::new(1.5, if r.hovered() || r.dragged() { INK } else { PIT }));
        r.on_hover_text(format!("The {name}: {:.2} s at {freq:.0} Hz", fade(freq)));
    }
}

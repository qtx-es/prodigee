//! Those of three bands: the crossovers over the sound, and in each band the line
//! of what it does.

use crate::hue;
use super::level::edge;
use super::*;

const NAMES: [&str; 3] = ["low", "mid", "high"];
fn colors() -> [Color32; 3] {
    [hue::rgb(226, 120, 72), hue::rgb(120, 196, 110), hue::rgb(98, 170, 226)]
}

/// The bands, once the sound and the crossovers are drawn.
fn cut(s: &mut Screen) -> [Rect; 3] {
    let rect = s.rect;
    let width = s.grid(rect);
    s.sound(rect, "after", &s.controller.sound(s.id), hue::sound());
    let (low, high) = (s.get("low_freq"), s.get("high_freq"));
    let [a, b] = [width.x(low), width.x(high)];
    let bands = [(rect.left(), a), (a, b), (b, rect.right())].map(|(from, to)| Rect::from_x_y_ranges(from..=to, rect.y_range()));
    for (k, band) in bands.iter().enumerate() {
        let button = Rect::from_min_size(band.left_top() + vec2(5.0, 5.0), vec2(38.0, 15.0));
        s.listen(button, k + 1, ["Lows", "Mids", "Highs"][k]);
    }
    edge(s, rect, width, "low_freq", low);
    edge(s, rect, width, "high_freq", high);
    bands
}

pub fn multiband(s: &mut Screen) {
    let bands = cut(s);
    let said = s.controller.said(s.id);
    let depth = s.get("depth");
    const RANGE: f32 = 24.0;
    let y = |db: f32| s.rect.center().y - db / RANGE * s.rect.height() / 2.0;
    let lines: Vec<(f32, f32)> = (0..3).map(|k| (y(s.get(&format!("{}_gain", NAMES[k])) * depth), y((s.get(&format!("{}_gain", NAMES[k])) + said[k]) * depth))).collect();
    for (k, band) in bands.into_iter().enumerate() {
        let (still, now) = lines[k];
        let inner = band.shrink2(vec2(6.0, 0.0));
        // where the compressor has it now
        s.painter(band).rect_filled(Rect::from_x_y_ranges(inner.x_range(), still.min(now)..=still.max(now)), 0.0, colors()[k].gamma_multiply(0.35));
        s.painter(band).hline(inner.x_range(), now, Stroke::new(2.0, colors()[k]));
        s.line(inner, &format!("{}_gain", NAMES[k]), still, 2.0 * RANGE / s.rect.height(), shade(colors()[k], 0.8));
        // how loud it is and its threshold, to the right
        let bar = Rect::from_min_max(pos2(band.right() - 15.0, band.top() + 8.0), pos2(band.right() - 9.0, band.bottom() - 14.0));
        let at = |db: f32| bar.bottom() - ((db + 50.0) / 50.0).clamp(0.0, 1.0) * bar.height();
        let threshold = format!("{}_threshold", NAMES[k]);
        let value = s.get(&threshold);
        let r = s.handle(pos2(bar.center().x, at(value)), vec2(18.0, 10.0), &threshold);
        if let Some(delta) = s.moved(&r) {
            let op = s.set(&threshold, value - delta.y * 50.0 / bar.height());
            s.drag(&threshold, vec![op]);
        }
        let painter = s.painter(band);
        painter.rect_filled(bar, 1.0, Color32::from_black_alpha(170));
        painter.rect_filled(bar.with_min_y(at(said[3 + k])), 1.0, colors()[k]);
        painter.hline(bar.expand(4.0).x_range(), at(value), Stroke::new(2.0, if r.hovered() || r.dragged() { hue::lit() } else { hue::ink() }));
        r.on_hover_text(format!("Threshold {value:.1} dB"));
    }
}

pub fn heat(s: &mut Screen) {
    let bands = cut(s);
    let said = s.controller.said(s.id);
    let rect = s.rect;
    let y = |drive: f32| rect.bottom() - 16.0 - drive / 42.0 * (rect.height() - 40.0);
    for (k, band) in bands.into_iter().enumerate() {
        let key = format!("{}_drive", NAMES[k]);
        let drive = s.get(&key);
        let inner = band.shrink2(vec2(2.0, 0.0));
        // it glows with what is being bent
        let hot = (said[k] / 14.0).clamp(0.0, 1.0);
        let fire = hue::rgb(120, 62, 40).lerp_to_gamma(hue::rgb(255, 150, 40), hot);
        s.painter(band).rect_filled(inner.with_min_y(y(drive)), 0.0, fire.gamma_multiply(0.22 + 0.4 * hot));
        s.line(inner, &key, y(drive), 42.0 / (rect.height() - 40.0), fire.lerp_to_gamma(hue::ink(), 0.4));
        let style = s.module.spec().param(&format!("{}_style", NAMES[k])).map(|p| p.show(s.module.get(p))).unwrap_or_default();
        s.painter(band).text(pos2(band.center().x, rect.bottom() - 14.0), Align2::CENTER_BOTTOM, style, FontId::proportional(12.0), hue::ink());
    }
}

//! Those that change the level: the last seconds, what was taken away from them
//! and the threshold over it.

use crate::hue;
use super::*;

fn taken_ink() -> Color32 {
    hue::lit()
}

/// Draws the last seconds in decibels, down to `floor`: what came in behind what
/// went out, and from the top what was taken away. `lift` is added to what came in.
fn past(s: &Screen, rect: Rect, top: f32, floor: f32, lift: f32) -> impl Fn(f32) -> f32 + use<> {
    let y = move |db: f32| rect.top() + ((top - db) / (top - floor)).clamp(0.0, 1.0) * rect.height();
    let painter = s.painter(rect);
    painter.rect_filled(rect, 3.0, hue::pit());
    let step = if top - floor > 40.0 { 12.0 } else { 6.0 };
    let mut db = (top / step).floor() * step;
    while db > floor {
        painter.hline(rect.x_range(), y(db), Stroke::new(1.0, hue::grid()));
        db -= step;
    }
    let to_db = |x: f32| 20.0 * x.max(1e-6).log10();
    let (now, moments) = s.controller.past(s.id);
    let count = (rect.width() / 2.0) as usize;
    // each column always has the same moments, so that nothing trembles
    let odd = now % 2;
    let last = &moments[moments.len().saturating_sub(count * 2 + odd)..moments.len().saturating_sub(odd)];
    let columns: Vec<[f32; 3]> = last.as_chunks::<2>().0.iter().map(|[a, b]| std::array::from_fn(|i| a[i].max(b[i]))).collect();
    let left = rect.right() - columns.len() as f32 * 2.0;
    let mut taken = Vec::with_capacity(columns.len());
    for (i, [before, after, down]) in columns.iter().enumerate() {
        let x = left + i as f32 * 2.0;
        let column = |db: f32| Rect::from_min_max(pos2(x, y(db)), pos2(x + 2.0, rect.bottom()));
        painter.rect_filled(column(to_db(*before) + lift), 0.0, hue::rgb(38, 48, 58));
        painter.rect_filled(column(to_db(*after)), 0.0, hue::rgb(66, 104, 132));
        taken.push(pos2(x, y(top - down)));
        painter.rect_filled(Rect::from_min_max(pos2(x, rect.top()), pos2(x + 2.0, y(top - down))), 0.0, taken_ink().gamma_multiply(0.16));
    }
    painter.add(Shape::line(taken, Stroke::new(1.5, taken_ink())));
    // over the sound, to be read
    let mut db = (top / step).floor() * step - step;
    while db > floor {
        painter.text(pos2(rect.right() - 3.0, y(db)), Align2::RIGHT_BOTTOM, format!("{db}"), FontId::proportional(9.0), hue::ink().gamma_multiply(0.7));
        db -= step;
    }
    y
}

pub fn comp(s: &mut Screen) {
    let (left, right) = s.rect.split_left_right_at_x(s.rect.left() + s.rect.height());
    let right = right.with_min_x(right.left() + 6.0);
    let painter = s.painter(left);
    painter.rect_filled(left, 3.0, hue::pit());
    const FLOOR: f32 = -54.0;
    let at = |into: f32, out: f32| pos2(left.right() + into / -FLOOR * left.width(), left.top() - (out - 6.0) / (6.0 - FLOOR) * left.height());
    for db in [-48.0, -36.0, -24.0, -12.0, 0.0] {
        painter.vline(at(db, 0.0).x, left.y_range(), Stroke::new(1.0, hue::grid()));
        painter.hline(left.x_range(), at(0.0, db).y, Stroke::new(1.0, hue::grid()));
    }
    painter.line_segment([at(FLOOR, FLOOR), at(0.0, 0.0)], Stroke::new(1.0, hue::gray(80)));
    let curve: Vec<Pos2> = (0..=54).map(|i| FLOOR + i as f32).map(|x| at(x, draw::squash(&s.values, x))).collect();
    painter.add(Shape::line(curve, Stroke::new(2.0, hue::ink())));
    let heard = s.controller.said(s.id)[0].clamp(FLOOR, 0.0);
    if heard > FLOOR {
        painter.circle_filled(at(heard, draw::squash(&s.values, heard)), 4.0, taken_ink());
    }
    // to a side its threshold, and up its ratio
    let r = s.handle(left.center(), left.size(), "curve");
    if let Some(delta) = s.moved(&r) {
        let ops = vec![s.set("threshold", s.get("threshold") + delta.x * -FLOOR / left.width()), s.set("ratio", s.get("ratio") * (delta.y * 0.02).exp())];
        s.drag("Curve", ops);
    }
    r.on_hover_text("Drag to a side for the threshold, and up or down for the ratio");
    s.listen(Rect::from_min_size(left.left_top() + vec2(5.0, 5.0), vec2(34.0, 15.0)), 1, "Key");

    let y = past(s, right, 6.0, -54.0, 0.0);
    let threshold = s.get("threshold");
    s.line(right, "threshold", y(threshold), 60.0 / right.height(), hue::ink());
}

pub fn gate(s: &mut Screen) {
    let y = past(s, s.rect, 0.0, -84.0, 0.0);
    let (threshold, hysteresis) = (s.get("threshold"), s.get("hysteresis"));
    let said = s.controller.said(s.id);
    let open = hue::rgb(96, 210, 104);
    let painter = s.painter(s.rect);
    painter.extend(Shape::dashed_line(&[pos2(s.rect.left(), y(threshold - hysteresis)), pos2(s.rect.right(), y(threshold - hysteresis))], Stroke::new(1.0, hue::dim()), 4.0, 4.0));
    s.line(s.rect, "threshold", y(threshold), 84.0 / s.rect.height(), hue::ink());
    let light = s.rect.right_top() + vec2(-44.0, 12.0);
    s.ui.painter().circle_filled(light, 5.0, if said[1] > 0.5 { open } else { hue::gray(54) });
    s.listen(Rect::from_min_size(s.rect.left_top() + vec2(5.0, 5.0), vec2(34.0, 15.0)), 1, "Key");
}

pub fn deesser(s: &mut Screen) {
    let (left, right) = s.rect.split_left_right_at_x(s.rect.left() + s.rect.width() * 0.42);
    let right = right.with_min_x(right.left() + 6.0);
    let width = s.grid(left);
    s.sound(left, "after", &s.controller.sound(s.id), hue::sound());
    let (low, high) = (s.get("low"), s.get("high"));
    let down = s.controller.reduction(s.id) / s.get("range").max(1.0);
    let hears = Rect::from_x_y_ranges(width.x(low)..=width.x(high.max(low)), left.y_range());
    s.painter(left).rect_filled(hears, 0.0, taken_ink().gamma_multiply(0.1 + 0.4 * down.clamp(0.0, 1.0)));
    for (key, freq) in [("low", low), ("high", high)] {
        edge(s, left, width, key, freq);
    }
    s.listen(Rect::from_min_size(left.left_top() + vec2(5.0, 5.0), vec2(46.0, 15.0)), 1, "Esses");
    let _ = past(s, right, 0.0, -48.0, 0.0);
    // how far the esses are from where it starts
    let over = s.controller.said(s.id)[0] - s.get("threshold");
    let bar = Rect::from_min_size(right.left_top() + vec2(8.0, 8.0), vec2(90.0, 6.0));
    s.ui.painter().rect_filled(bar, 1.0, hue::gray(44));
    let lit = ((over + 24.0) / 48.0).clamp(0.0, 1.0);
    s.ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * lit), 1.0, if over > 0.0 { taken_ink() } else { hue::rgb(90, 140, 170) });
    s.ui.painter().vline(bar.center().x, bar.expand(2.0).y_range(), Stroke::new(1.0, hue::ink()));
}

/// A vertical line that changes a frequency.
pub fn edge(s: &mut Screen, rect: Rect, width: Width, key: &str, freq: f32) {
    let x = width.x(freq);
    let r = s.handle(pos2(x, rect.center().y), vec2(10.0, rect.height()), key);
    if let Some(delta) = s.moved(&r) {
        let op = s.set(key, width.freq(x + delta.x));
        s.drag(key, vec![op]);
    }
    let hot = r.hovered() || r.dragged();
    if hot {
        s.ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    let painter = s.painter(rect);
    painter.vline(x, rect.y_range(), Stroke::new(if hot { 2.0 } else { 1.0 }, hue::ink()));
    if hot && let Some(p) = s.module.spec().param(key) {
        painter.text(pos2(x + 5.0, rect.top() + 4.0), Align2::LEFT_TOP, p.show(freq), FontId::proportional(10.0), hue::ink());
    }
}

pub fn limiter(s: &mut Screen) {
    let (left, right) = s.rect.split_left_right_at_x(s.rect.right() - 170.0);
    let left = left.with_max_x(left.right() - 6.0);
    let y = past(s, left, 3.0, -27.0, s.get("gain"));
    let ceiling = s.get("ceiling");
    s.line(left, "ceiling", y(ceiling), 30.0 / left.height(), hue::ink());

    let [momentary, short, whole, peak, ..] = s.controller.said(s.id);
    loudness(s, right, [momentary, short, whole], ("True peak", peak, peak > ceiling + 0.1));
}

/// The end of a chain: what it gives, what each part of it takes away, how loud
/// it is, and the buttons that listen to the song and set it.
pub fn finisher(s: &mut Screen) {
    let (left, right) = s.rect.split_left_right_at_x(s.rect.right() - 170.0);
    let (left, middle) = left.split_left_right_at_x(left.right() - 190.0);
    let left = left.with_max_x(left.right() - 6.0);
    let y = past(s, left, 3.0, -27.0, 0.0);
    let ceiling = s.get("ceiling");
    s.line(left, "ceiling", y(ceiling), 30.0 / left.height(), hue::ink());
    let said = s.controller.said(s.id);
    let middle = middle.with_max_x(middle.right() - 6.0);
    let painter = s.painter(middle);
    painter.rect_filled(middle, 3.0, hue::pit());
    painter.text(middle.left_top() + vec2(10.0, 8.0), Align2::LEFT_TOP, "Taken away", FontId::proportional(9.0), hue::dim());
    for (i, (name, down)) in [("Glue", said[4]), ("Low", said[5]), ("Mid", said[6]), ("High", said[7]), ("Limiter", said[3])].into_iter().enumerate() {
        let at = middle.left_top() + vec2(10.0, 22.0 + i as f32 * 12.0);
        painter.text(at, Align2::LEFT_TOP, name, FontId::proportional(9.5), hue::ink());
        let bar = Rect::from_min_size(at + vec2(44.0, 3.0), vec2(middle.width() - 66.0, 5.0));
        painter.rect_filled(bar, 1.0, hue::gray(44));
        painter.rect_filled(bar.with_max_x(bar.left() + bar.width() * (down / 10.0).clamp(0.0, 1.0)), 1.0, taken_ink());
    }
    painter.text(pos2(middle.left() + 10.0, middle.bottom() - 46.0), Align2::LEFT_TOP, "Listen to the song and set it", FontId::proportional(9.0), hue::dim());
    let wide = (middle.width() - 24.0) / 3.0;
    for (i, (name, lufs)) in [("Quiet", -14.0), ("Song", -10.0), ("Loud", -8.0)].into_iter().enumerate() {
        let at = Rect::from_min_size(pos2(middle.left() + 8.0 + i as f32 * (wide + 4.0), middle.bottom() - 30.0), vec2(wide, 22.0));
        if samples::button(s, at, name, &format!("finish {name}"), false) {
            s.actions.push(Action::Finish(s.id.to_string(), lufs));
        }
    }
    loudness(s, right, [said[0], said[1], said[2]], ("Peak under", ceiling, false));
}

pub(super) fn loudness(s: &Screen, right: Rect, [momentary, short, whole]: [f32; 3], last: (&str, f32, bool)) {
    let painter = s.painter(right);
    painter.rect_filled(right, 3.0, hue::pit());
    let level = |x: f32| if x <= -69.0 { "—".to_string() } else { format!("{x:.1}") };
    painter.text(right.left_top() + vec2(10.0, 8.0), Align2::LEFT_TOP, "Whole song, LUFS", FontId::proportional(9.0), hue::dim());
    painter.text(right.left_top() + vec2(10.0, 19.0), Align2::LEFT_TOP, level(whole), FontId::proportional(28.0), hue::lit());
    for (i, (name, value, bad)) in [("3 seconds", short, false), ("Now", momentary, false), last].into_iter().enumerate() {
        let at = right.left_top() + vec2(10.0, 62.0 + i as f32 * 16.0);
        painter.text(at, Align2::LEFT_TOP, name, FontId::proportional(10.0), hue::dim());
        painter.text(pos2(right.right() - 52.0, at.y), Align2::RIGHT_TOP, if i == 2 && value <= -100.0 { "—".into() } else { level(value) }, FontId::proportional(11.0), if bad { hue::rgb(240, 90, 70) } else { hue::ink() });
    }
    // the three together, from -36 to 0
    for (i, value) in [momentary, short, whole].into_iter().enumerate() {
        let bar = Rect::from_min_size(pos2(right.right() - 40.0 + i as f32 * 11.0, right.top() + 10.0), vec2(8.0, right.height() - 20.0));
        painter.rect_filled(bar, 1.0, hue::gray(40));
        let tall = ((value + 36.0) / 36.0).clamp(0.0, 1.0) * bar.height();
        painter.rect_filled(bar.with_min_y(bar.bottom() - tall), 1.0, if i == 2 { hue::lit() } else { hue::rgb(90, 160, 190) });
    }
}

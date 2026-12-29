//! What a group of knobs does, drawn beside them: the shape of an envelope, the
//! curve of a filter. They are also handles, that move several knobs at once.

use crate::hand::{self, Now};
use crate::look;
use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::catalog::{Param, Scale};
use prodigee_core::ops::Op;
use prodigee_core::project::Module;

/// How wide it is at least.
pub const WIDE: f32 = 104.0;

/// With the place of each knob in its group.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Picture {
    /// Attack, decay, sustain and release.
    Envelope([usize; 4]),
    /// Its kind, if it can be chosen, where it cuts and how much it rings.
    Filter(Option<usize>, usize, usize),
}

/// The picture that these knobs have, if they have one.
pub fn of(params: &[Param]) -> Option<Picture> {
    let named = |names: &[&str]| params.iter().position(|p| names.contains(&p.label));
    if let (Some(a), Some(d), Some(s), Some(r)) = (named(&["Attack"]), named(&["Decay"]), named(&["Sustain"]), named(&["Release"])) {
        return Some(Picture::Envelope([a, d, s, r]));
    }
    let cut = params.iter().position(|p| ["Cutoff", "Freq"].contains(&p.label) && p.unit == "Hz")?;
    let ring = named(&["Reso", "Peak"])?;
    let kind = params.iter().position(|p| ["Type", "Filter"].contains(&p.label) && matches!(p.scale, Scale::Choice(_)));
    Some(Picture::Filter(kind, cut, ring))
}

/// What a filter lets pass, by its name.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Pass {
    Low,
    Band,
    High,
    Notch,
    Comb,
    /// It does something that has no curve to draw.
    Other,
    Off,
}

/// How it passes, and how many times twelve decibels.
fn pass(name: &str) -> (Pass, f32) {
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let steep = if has(&["24"]) || has(&["ladder"]) && !has(&["12"]) { 2.0 } else if name.ends_with(" 6") { 0.5 } else { 1.0 };
    let how = if name == "off" {
        Pass::Off
    } else if has(&["comb"]) {
        Pass::Comb
    } else if name == "lowpass and notch" || has(&["low", "lp", "ladder"]) {
        Pass::Low
    } else if has(&["band", "bp"]) {
        Pass::Band
    } else if has(&["high", "hp"]) {
        Pass::High
    } else if has(&["notch"]) {
        Pass::Notch
    } else {
        Pass::Other
    };
    (how, steep)
}

/// Decibels that a filter gives at `w` times its frequency.
fn gain(how: Pass, steep: f32, ring: f32, w: f32) -> f32 {
    let q = 0.7 * (ring.clamp(0.0, 1.0) * 3.0).exp();
    let under = ((1.0 - w * w).powi(2) + (w / q).powi(2)).max(1e-9);
    let over = match how {
        Pass::Low => 1.0,
        Pass::High => w.powi(4),
        Pass::Band => (w / q).powi(2),
        Pass::Notch => (1.0 - w * w).powi(2) + 1e-4,
        Pass::Comb => return 14.0 * (0.25 + ring * 0.75) * (w * std::f32::consts::TAU).cos(),
        Pass::Other | Pass::Off => return 0.0,
    };
    // only one of its parts rings
    let first = 10.0 * (over / under).max(1e-9).log10();
    let plain = ((1.0 - w * w).powi(2) + (w / 0.6).powi(2)).max(1e-9);
    let rest = 10.0 * (match how { Pass::Low => 1.0, Pass::High => w.powi(4), _ => return first } / plain).max(1e-9).log10();
    first * steep.min(1.0) + rest * (steep - 1.0).max(0.0)
}

pub fn show(ui: &mut Ui, rect: Rect, module: &Module, params: &[Param], picture: Picture, now: Now, actions: &mut Vec<Action>) {
    ui.painter().rect_filled(rect, 4.0, PIT);
    ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, Color32::from_white_alpha(16)), StrokeKind::Inside);
    let value = |ui: &Ui, i: usize| hand::shown(ui, Id::unique(("param", &module.id, params[i].key)), module, &params[i], now);
    let inside = rect.shrink2(vec2(5.0, 6.0));
    // moves two knobs with the two directions of the mouse
    let mut drag = |ui: &mut Ui, r: &Response, across: Option<(usize, f32)>, up: Option<(usize, f32)>| {
        let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
        let delta = r.drag_delta() * fine;
        if !r.dragged() || delta == Vec2::ZERO {
            return;
        }
        let ops: Vec<Op> = [across.map(|(i, wide)| (i, delta.x / wide)), up.map(|(i, tall)| (i, -delta.y / tall))].into_iter().flatten().filter(|(_, by)| *by != 0.0).map(|(i, by)| {
            let p = &params[i];
            Op::set(&module.id, p.key, p.clean(p.from_knob((p.to_knob(module.get(p)) + by).clamp(0.0, 1.0))))
        }).collect();
        if !ops.is_empty() {
            actions.push(Action::Drag(format!("{} of {}", params[0].group, module.id), ops));
        }
    };
    let grab = |ui: &mut Ui, area: Rect, name: &str| {
        let r = ui.interact(area, Id::unique(("picture", &module.id, params[0].key, name)), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {} {name}", module.id, params[0].group)));
        r
    };
    let area = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let fill = |points: &[Pos2]| {
        for pair in points.windows(2) {
            let floor = rect.bottom() - 1.0;
            area.add(Shape::convex_polygon(vec![pair[0], pair[1], pos2(pair[1].x, floor), pos2(pair[0].x, floor)], LIT.gamma_multiply(0.13), Stroke::NONE));
        }
    };
    match picture {
        Picture::Envelope(which) => {
            let k = which.map(|i| params[i].to_knob(value(ui, i)).clamp(0.0, 1.0));
            let part = inside.width() / 4.0;
            let wide = |k: f32| 2.0 + k * (part * 1.12 - 2.0);
            let y = |level: f32| inside.bottom() - level * inside.height();
            let top = pos2(inside.left() + wide(k[0]), y(1.0));
            let knee = pos2(top.x + wide(k[1]), y(k[2]));
            let hold = pos2(inside.right() - part * 1.12, y(k[2]));
            let end = pos2(hold.x + wide(k[3]), y(0.0));
            let mut points = vec![pos2(inside.left(), y(0.0))];
            let mut bend = |from: Pos2, to: Pos2| points.extend((1..=12).map(|i| {
                let t = i as f32 / 12.0;
                let fallen = (1.0 - (-3.5 * t).exp()) / (1.0 - (-3.5f32).exp());
                pos2(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * fallen)
            }));
            bend(pos2(inside.left(), y(0.0)), top);
            bend(top, knee);
            bend(knee, pos2(hold.x.max(knee.x), hold.y));
            bend(pos2(hold.x.max(knee.x), hold.y), pos2(end.x.max(knee.x + 2.0), end.y));
            fill(&points);
            area.add(Shape::line(points, Stroke::new(1.6, LIT)));
            for (name, at, across, up) in [("attack", top, which[0], None), ("decay and sustain", knee, which[1], Some(which[2])), ("release", end, which[3], None)] {
                let r = grab(ui, Rect::from_center_size(at, vec2(18.0, 20.0)).intersect(rect), name);
                drag(ui, &r, Some((across, part * 1.12)), up.map(|i| (i, inside.height())));
                let hot = r.hovered() || r.dragged();
                area.circle(at, if hot { 4.0 } else { 2.6 }, if hot { Color32::WHITE } else { LIT }, Stroke::new(1.0, PIT));
                if hot {
                    ui.ctx().set_cursor_icon(if up.is_some() { CursorIcon::Move } else { CursorIcon::ResizeHorizontal });
                    let say = [Some(across), up].into_iter().flatten().map(|i| format!("{} {}", params[i].label, params[i].show(value(ui, i)))).collect::<Vec<_>>().join("\n");
                    r.show_tooltip_text(say);
                }
            }
        }
        Picture::Filter(kind, cut, ring) => {
            let name = kind.and_then(|i| match params[i].scale { Scale::Choice(names) => names.get(value(ui, i) as usize).copied(), _ => None }).unwrap_or("lp24");
            let (how, steep) = pass(name);
            let (freq, reso) = (value(ui, cut).max(1.0), params[ring].to_knob(value(ui, ring)));
            let x = |f: f32| rect.left() + (f / 20.0).log(1000.0) * rect.width();
            for f in [100.0, 1000.0, 10000.0] {
                area.vline(x(f), rect.y_range(), Stroke::new(1.0, Color32::from_white_alpha(12)));
            }
            let y = |db: f32| rect.top() + rect.height() * 0.42 - db / 52.0 * rect.height();
            let points: Vec<Pos2> = (0..=60).map(|i| {
                let at = i as f32 / 60.0;
                let f = 20.0 * 1000f32.powf(at);
                pos2(rect.left() + at * rect.width(), y(gain(how, steep, reso, f / freq)).clamp(rect.top() + 2.0, rect.bottom() + 4.0))
            }).collect();
            let r = grab(ui, rect, "curve");
            let live = !matches!(how, Pass::Off | Pass::Other);
            let color = if live { LIT } else { look::FAINT };
            if live {
                fill(&points);
            }
            area.add(Shape::line(points, Stroke::new(1.6, color)));
            let hot = r.hovered() || r.dragged();
            if how != Pass::Off {
                let at = pos2(x(freq).clamp(rect.left(), rect.right()), y(gain(how, steep, reso, 1.0)).clamp(rect.top() + 5.0, rect.bottom() - 5.0));
                area.circle(at, if hot { 4.0 } else { 2.6 }, if hot { Color32::WHITE } else { color }, Stroke::new(1.0, PIT));
            }
            drag(ui, &r, Some((cut, rect.width())), Some((ring, rect.height() * 1.6)));
            if hot {
                ui.ctx().set_cursor_icon(CursorIcon::Move);
                r.show_tooltip_text(format!("{} {}\n{} {}", params[cut].label, params[cut].show(freq), params[ring].label, params[ring].show(value(ui, ring))));
            }
        }
    }
}

/// One turn of a wave that is known by its name, from -1 to 1.
fn turn(name: &str) -> Option<fn(f32) -> f32> {
    Some(match name {
        "sine" => |t| (t * std::f32::consts::TAU).sin(),
        "triangle" => |t| 1.0 - 4.0 * ((t + 0.25).fract() - 0.5).abs(),
        "saw" | "saw down" | "down" => |t| 1.0 - 2.0 * t,
        "saw up" | "up" => |t| 2.0 * t - 1.0,
        "square" => |t| if t < 0.5 { 1.0 } else { -1.0 },
        "pulse" => |t| if t < 0.25 { 1.0 } else { -1.0 },
        "random" => |t| [0.4, -0.7, 0.9, -0.2, -0.9][(t * 5.0) as usize % 5],
        "smooth" | "smooth random" => |t| (t * 6.3).sin() * 0.6 + (t * 14.0 + 1.0).sin() * 0.4,
        _ => return None,
    })
}

/// Draws a wave if it is one that is known.
pub fn wave(ui: &Ui, rect: Rect, name: &str, color: Color32) -> bool {
    let Some(turn) = turn(name) else { return false };
    let points = (0..=24).map(|i| {
        let t = i as f32 / 24.0;
        pos2(rect.left() + t * rect.width(), rect.center().y - turn(t.min(0.999)) * rect.height() / 2.0)
    }).collect();
    ui.painter().add(Shape::line(points, Stroke::new(1.3, color)));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodigee_core::catalog::CATALOG;

    fn groups() -> impl Iterator<Item = (&'static str, &'static [Param])> {
        CATALOG.iter().flat_map(|s| s.params.chunk_by(|a, b| a.group == b.group).map(|g| (s.kind, g)))
    }

    #[test]
    fn envelopes_and_filters_have_their_picture() {
        let count = |f: fn(&Picture) -> bool| groups().filter_map(|(_, g)| of(g)).filter(f).count();
        assert!(count(|p| matches!(p, Picture::Envelope(_))) >= 15);
        assert!(count(|p| matches!(p, Picture::Filter(..))) >= 8);
        // each kind of filter is understood
        for (kind, g) in groups() {
            if let Some(Picture::Filter(Some(i), ..)) = of(g) && let Scale::Choice(names) = g[i].scale {
                assert!(names.iter().filter(|n| pass(n).0 == Pass::Other).count() <= 2, "{kind}: {names:?}");
            }
        }
    }

    #[test]
    fn the_curves_are_those_of_a_filter() {
        assert!(gain(Pass::Low, 2.0, 0.0, 0.1).abs() < 1.0);
        let fall = |steep| gain(Pass::Low, steep, 0.0, 4.0) - gain(Pass::Low, steep, 0.0, 8.0);
        assert!((fall(1.0) - 12.0).abs() < 1.5 && (fall(2.0) - 24.0).abs() < 2.5, "{} {}", fall(1.0), fall(2.0));
        assert!(gain(Pass::Low, 1.0, 1.0, 1.0) > gain(Pass::Low, 1.0, 0.0, 1.0) + 15.0);
        assert!(gain(Pass::High, 1.0, 0.0, 0.1) < -30.0 && gain(Pass::Notch, 1.0, 0.0, 1.0) < -20.0);
        assert_eq!(pass("lp24"), (Pass::Low, 2.0));
        assert_eq!(pass("state high"), (Pass::High, 1.0));
    }
}

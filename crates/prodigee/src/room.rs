//! The room seen from above and from behind: each channel is a point, or two,
//! that is taken with the mouse to its place among the loudspeakers.

use crate::hue;
use crate::hand::{self, Now};
use crate::rack::Action;
use crate::sequencer::color_of;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::catalog::Param;
use prodigee_core::live::Controller;
use prodigee_core::ops::{Op, Value};
use prodigee_core::project::{Module, OUT, Project};
use prodigee_core::surround::{self, Speaker};
use std::collections::BTreeMap;

const SIDE: f32 = 236.0;
const BALL: f32 = 11.0;

#[derive(Default)]
pub struct Room {
    chosen: Option<String>,
}

pub fn format(project: &Project) -> usize {
    project.module(OUT).map_or(0, |m| at(m, "format") as usize)
}

fn at(module: &Module, key: &str) -> f32 {
    module.spec().param(key).map_or(0.0, |p| module.get(p))
}

fn moved(id: &str, values: &[(&str, f32)]) -> Vec<Op> {
    vec![Op::Set { id: id.into(), params: values.iter().map(|(k, v)| (k.to_string(), Value::Number(*v))).collect::<BTreeMap<_, _>>() }]
}

/// The name that is read in the desk.
pub fn title(project: &Project, module: &Module) -> String {
    let source = project.cable_to(&module.id, "in").and_then(|c| project.module(&c.from.module));
    let own = module.name.clone().or_else(|| source.and_then(|s| s.name.clone()));
    own.unwrap_or_else(|| module.id.strip_suffix("_ch").unwrap_or(&module.id).to_string())
}

/// The color of a channel, or of what it plays.
pub fn color(project: &Project, module: &Module) -> Color32 {
    let track = |m: &&Module| m.spec().track != prodigee_core::catalog::Track::None && project.channel_of(&m.id).is_some_and(|c| c.id == module.id);
    let source = project.modules.iter().find(track);
    if module.color.is_some() { color_of(module) } else { source.map_or(color_of(module), color_of) }
}

/// Where a sound is in the plan, from the two ends of the room.
fn plan(area: Rect, x: f32, y: f32) -> Pos2 {
    pos2(remap(x, -1.0..=1.0, area.x_range()), remap(y, 1.0..=-1.0, area.y_range()))
}

fn speaker(ui: &Ui, center: Pos2, s: &Speaker, level: f32) {
    let rect = Rect::from_center_size(center, vec2(30.0, 17.0));
    let lit = (level.max(1e-4).log10() * 20.0 / 48.0 + 1.0).clamp(0.0, 1.0);
    ui.painter().rect_filled(rect, 3.0, hue::rgb(52, 55, 62).lerp_to_gamma(hue::lit(), lit));
    text(ui, center, Align2::CENTER_CENTER, s.name, 10.0, if lit > 0.6 { hue::pit() } else { hue::ink() });
}

impl Room {
    pub fn show(&mut self, ui: &mut Ui, project: &Project, controller: &Controller) -> Vec<Action> {
        let mut actions = Vec::new();
        let Some(master) = project.module(OUT) else { return actions };
        let channels: Vec<&Module> = project.modules.iter().filter(|m| m.kind == "channel").collect();
        if self.chosen.as_ref().is_none_or(|id| !channels.iter().any(|m| m.id == *id)) {
            self.chosen = channels.first().map(|m| m.id.clone());
        }
        let now = Now::new(project, controller);
        Panel::right("place").exact_size(SIDE).resizable(false).frame(Frame::new().fill(hue::panel()).inner_margin(10)).show(ui, |ui| {
            let knobs = |ui: &mut Ui, module: &Module, keys: &[&str], actions: &mut Vec<Action>| {
                let (space, _) = ui.allocate_exact_size(vec2(SIDE - 16.0, 62.0 * keys.len().div_ceil(4) as f32), Sense::hover());
                for (i, key) in keys.iter().enumerate() {
                    if let Some(p) = module.spec().param(key) {
                        let cell = Rect::from_min_size(space.min + vec2((i % 4) as f32 * 55.0, (i / 4) as f32 * 62.0), vec2(55.0, 58.0));
                        dial(ui, cell, module, p, now, actions);
                    }
                }
            };
            crate::look::caption(ui, "The room");
            choices(ui, master, "format", &mut actions);
            choices(ui, master, "monitor", &mut actions);
            knobs(ui, master, &["around", "volume"], &mut actions);
            ui.separator();
            // those that are in the same place can also be chosen here
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for m in &channels {
                    if ui.selectable_label(self.chosen.as_ref() == Some(&m.id), RichText::new(title(project, m)).size(11.0)).clicked() {
                        self.chosen = Some(m.id.clone());
                    }
                }
            });
            ui.separator();
            let Some(module) = self.chosen.as_ref().and_then(|id| project.module(id)) else { return };
            ui.label(RichText::new(title(project, module)).size(16.0).color(hue::ink()));
            if let Some(to) = &module.route {
                ui.label(RichText::new(format!("It goes to {to}, which is what has a place")).color(hue::dim()));
                return;
            }
            choices(ui, module, "object", &mut actions);
            knobs(ui, module, &["pan", "y", "z", "spread", "size", "lfe", "level"], &mut actions);
            ui.horizontal(|ui| {
                for (name, about, values) in [
                    ("Pair in front", "As in stereo", [("spread", 1.0), ("pan", 0.0), ("y", 1.0), ("z", 0.0)]),
                    ("Point", "One place, to move it", [("spread", 0.0), ("pan", 0.0), ("y", 1.0), ("z", 0.0)]),
                    ("Around", "The pair in the middle, wide", [("spread", 1.0), ("pan", 0.0), ("y", 0.0), ("z", 0.3)]),
                ] {
                    if ui.button(name).on_hover_text(about).clicked() {
                        actions.push(Action::Edit(format!("Place of {}", module.id), moved(&module.id, &values)));
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Drag a point to move it. With Shift, up and down is its height. The wheel changes its size. While Write is on, what moves stays in the song.").size(11.0).color(hue::dim()));
        });
        let format = format(project);
        let area = ui.available_rect_before_wrap().shrink(28.0);
        // above, the plan; below, what is seen from the back
        let low = (area.height() * 0.24).clamp(60.0, 170.0);
        let side = (area.height() - low - 40.0).min(area.width()).max(120.0);
        let floor = Rect::from_center_size(pos2(area.center().x, area.top() + side / 2.0), Vec2::splat(side));
        let back = Rect::from_min_max(pos2(floor.left(), floor.bottom() + 40.0), pos2(floor.right(), floor.bottom() + 40.0 + low));
        ui.painter().rect_filled(floor.expand(16.0), 8.0, hue::rgb(27, 29, 33));
        ui.painter().rect_filled(back.expand2(vec2(16.0, 12.0)), 8.0, hue::rgb(27, 29, 33));
        for i in 1..4 {
            let k = i as f32 / 4.0;
            let line = Stroke::new(1.0, hue::gray(44));
            ui.painter().hline(floor.x_range(), lerp(floor.y_range(), k), line);
            ui.painter().vline(lerp(floor.x_range(), k), floor.y_range(), line);
        }
        ui.painter().circle_stroke(floor.center(), 13.0, Stroke::new(1.5, hue::dim()));
        text(ui, floor.center(), Align2::CENTER_CENTER, "you", 9.0, hue::dim());
        let levels = controller.said(OUT);
        for s in surround::speakers(format) {
            // the ceiling a little inside, so that nothing covers another
            let k = if s.z > 0.5 { 0.72 } else { 1.0 };
            let place = if s.feed == surround::LFE { plan(floor, 0.45, 1.0) } else { plan(floor, s.x as f32 * k, s.y as f32 * k) };
            speaker(ui, place, s, levels[s.feed]);
        }
        text(ui, back.left_top() + vec2(-8.0, -10.0), Align2::LEFT_TOP, "height", 10.0, hue::dim());
        if format == 0 {
            text(ui, floor.center() + vec2(0.0, side * 0.3), Align2::CENTER_CENTER, "In stereo only left and right count: choose a format", 13.0, hue::lit());
        }
        // the chosen one goes over the others
        let mut written: Vec<Rect> = Vec::new();
        let (first, last): (Vec<&&Module>, Vec<_>) = channels.iter().filter(|m| m.route.is_none()).partition(|m| self.chosen.as_ref() != Some(&m.id));
        for module in first.into_iter().chain(last) {
            let id = &module.id;
            let handle = Id::unique(("room", id));
            let get = |key: &str| module.spec().param(key).map_or(0.0, |p| hand::shown(ui, handle, module, p, now));
            let (pan, y, z, spread, size) = (get("pan"), get("y"), get("z"), get("spread"), get("size"));
            let ends = surround::sides(pan as f64, spread as f64);
            let xs = [ends[0].0 as f32, ends[1].0 as f32];
            let chosen = self.chosen.as_ref() == Some(id);
            let paint = color(project, module);
            let loud = controller.level(id).min(1.0);
            let points = |x: f32| [plan(floor, x, y), pos2(plan(floor, x, 0.0).x, lerp(back.bottom()..=back.top(), z))];
            if spread > 0.01 {
                let (a, b) = (points(xs[0]), points(xs[1]));
                (0..2).for_each(|i| { ui.painter().line_segment([a[i], b[i]], Stroke::new(if chosen { 2.0 } else { 1.0 }, paint)); });
            }
            for (side, x) in xs.into_iter().enumerate().take(if spread > 0.01 { 2 } else { 1 }) {
                for (view, center) in points(x).into_iter().enumerate() {
                    let r = ui.interact(Rect::from_center_size(center, Vec2::splat(BALL * 2.4)), handle.with((side, view)), Sense::click_and_drag());
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} {}{}", if side == 0 { "place" } else { "right place" }, if view == 0 { "" } else { " height" })));
                    if size > 0.0 && view == 0 {
                        ui.painter().circle_filled(center, BALL + size * floor.width() * 0.5, paint.gamma_multiply(0.18));
                    }
                    ui.painter().circle_filled(center, BALL * (0.8 + 0.5 * loud), shade(paint, 0.8 + loud));
                    if chosen || r.hovered() {
                        ui.painter().circle_stroke(center, BALL * 1.3, Stroke::new(2.0, hue::ink()));
                    }
                    if side == 0 || chosen {
                        let words = ui.painter().layout_no_wrap(title(project, module), FontId::proportional(10.5), if chosen { hue::ink() } else { hue::dim() });
                        let place = Rect::from_min_size(center + vec2(-words.size().x / 2.0, BALL + 4.0), words.size());
                        // where many are together, only that of the chosen one
                        if chosen || r.hovered() || !written.iter().any(|w| w.intersects(place)) {
                            if chosen || r.hovered() {
                                ui.painter().rect_filled(place.expand2(vec2(5.0, 2.0)), 4.0, hue::deep());
                            }
                            written.push(place);
                            ui.painter().galley(place.min, words, hue::ink());
                        }
                    }
                    if r.clicked() || r.drag_started() {
                        self.chosen = Some(id.clone());
                    }
                    let wheel = if r.hovered() { ui.input(|i| i.smooth_scroll_delta().y) } else { 0.0 };
                    if wheel != 0.0 {
                        actions.push(Action::Drag(format!("Size of {id}"), moved(id, &[("size", (size + wheel / 600.0).clamp(0.0, 1.0))])));
                    }
                    if !r.dragged() {
                        continue;
                    }
                    let by = r.drag_delta();
                    let mut change = Vec::new();
                    if by.x != 0.0 {
                        let dx = by.x * 2.0 / floor.width();
                        // the ends of a pair open and close it; both of them move with a point
                        if spread > 0.01 && view == 0 {
                            change.push(("spread", (spread + if side == 0 { -dx } else { dx }).clamp(0.02, 1.0)));
                        } else {
                            change.push(("pan", (pan + dx).clamp(-1.0, 1.0)));
                        }
                    }
                    if by.y != 0.0 {
                        if view == 1 || ui.input(|i| i.modifiers.shift) {
                            change.push(("z", (z - by.y / if view == 1 { back.height() } else { 200.0 }).clamp(0.0, 1.0)));
                        } else {
                            change.push(("y", (y - by.y * 2.0 / floor.height()).clamp(-1.0, 1.0)));
                        }
                    }
                    if !change.is_empty() {
                        actions.push(Action::Drag(format!("Place of {id}"), moved(id, &change)));
                    }
                }
            }
        }
        actions
    }
}

fn dial(ui: &mut Ui, cell: Rect, module: &Module, p: &Param, now: Now, actions: &mut Vec<Action>) {
    let id = Id::unique(("place", &module.id, p.key));
    let value = hand::shown(ui, id, module, p, now);
    let new = knob(ui, cell, id, &format!("{} {}", module.id, p.key), p, value, hue::cap());
    actions.extend(new.map(|v| Action::Drag(format!("{} of {}", p.label, module.id), vec![Op::set(&module.id, p.key, v)])));
    hand::menu(ui, id, cell, module, p, now, new, actions);
}

fn choices(ui: &mut Ui, module: &Module, key: &str, actions: &mut Vec<Action>) {
    let Some(p) = module.spec().param(key) else { return };
    let prodigee_core::catalog::Scale::Choice(names) = p.scale else { return };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (i, name) in names.iter().enumerate() {
            if ui.selectable_label(module.get(p) as usize == i, *name).clicked() {
                actions.push(Action::Edit(format!("{} of {}", p.label, module.id), vec![Op::set(&module.id, key, i as f32)]));
            }
        }
    });
}

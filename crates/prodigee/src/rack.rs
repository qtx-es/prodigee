//! The rack: knobs on the front, cables on the back. Everything is drawn from
//! the catalog, so a new module needs nothing here.

use crate::screen;
use crate::widgets::*;
use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::*;
use prodigee_core::catalog::{Param, Place, Port, Scale, SignalKind, Spec};
use prodigee_core::live::Controller;
use prodigee_core::ops::Op;
use prodigee_core::take::Takes;
use prodigee_core::project::{Module, OUT, PortRef, Project};
use std::collections::HashMap;

pub const WIDTH: f32 = 860.0;
const EAR: f32 = 26.0;
const HEAD: f32 = 26.0;
const CELL: Vec2 = vec2(52.0, 54.0);
const GROUP_HEAD: f32 = 15.0;
const GAP: f32 = 6.0;

/// What the person did, to be applied once everything is drawn.
pub enum Action {
    Edit(String, Vec<Op>),
    /// Joins the previous one until the mouse is released.
    Drag(String, Vec<Op>),
    Preview(String, u8),
    /// Give an equalizer the balance of another module or of a recording.
    Match(String, String),
    /// Hear only a part of a module, or all of it with 0.
    Listen(String, usize),
    /// Turn what a module plays into audio.
    Bounce(String),
    /// Choose a WAV for a sampler, or this one that was dropped on it.
    Sample(String, Option<std::path::PathBuf>),
}

#[derive(Default)]
pub struct Rack {
    pub back: bool,
    /// Only the equalizers, as big as they fit.
    pub equalizers: bool,
    /// The end of a cable that is not in the hand, and whether it is an output.
    cable: Option<(PortRef, bool, SignalKind)>,
}

struct Group {
    params: std::ops::Range<usize>,
    rect: Rect,
}

/// Places the groups in rows. Those of many equal groups go as the strips of a
/// mixer, one next to the other.
fn layout(spec: &Spec) -> (Vec<Group>, f32) {
    let above = screen::height(spec);
    if screen::whole(spec) {
        return (Vec::new(), above);
    }
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, p) in spec.params.iter().enumerate() {
        match ranges.last_mut() {
            Some(r) if spec.params[r.start].group == p.group => r.end = i + 1,
            _ => ranges.push(i..i + 1),
        }
    }
    let room = WIDTH - 2.0 * EAR - 2.0 * GAP;
    let wide = room / ranges.len() as f32;
    if ranges.len() >= 6 && wide >= CELL.x {
        let tall = ranges.iter().map(|r| r.len()).max().unwrap_or(0) as f32 * CELL.y + GROUP_HEAD;
        let groups = ranges.into_iter().enumerate().map(|(i, params)| Group { params, rect: Rect::from_min_size(pos2(i as f32 * wide, 0.0), vec2(wide - 4.0, tall)) });
        return (groups.map(|g| Group { rect: g.rect.translate(vec2(0.0, above)), ..g }).collect(), tall + above);
    }
    let (mut x, mut y) = (0.0, above);
    let tall = CELL.y + GROUP_HEAD;
    let mut groups = Vec::new();
    for params in ranges {
        let wide = params.len() as f32 * CELL.x + 8.0;
        if x > 0.0 && x + wide > room {
            (x, y) = (0.0, y + tall + GAP);
        }
        groups.push(Group { params, rect: Rect::from_min_size(pos2(x, y), vec2(wide, tall)) });
        x += wide + GAP;
    }
    (groups, y + tall)
}

fn height(module: &Module, back: bool) -> f32 {
    let front = if module.spec().place == Place::Desk { 0.0 } else { layout(module.spec()).1 };
    // the same on both sides, unless its connectors do not fit
    HEAD + if back { front.max(58.0) } else { front } + 2.0 * GAP
}

fn cable_color(from: &PortRef, signal: SignalKind) -> Color32 {
    const AUDIO: [Color32; 5] = [
        Color32::from_rgb(214, 72, 58),
        Color32::from_rgb(226, 148, 48),
        Color32::from_rgb(208, 92, 140),
        Color32::from_rgb(190, 110, 66),
        Color32::from_rgb(228, 196, 92),
    ];
    match signal {
        SignalKind::Audio => AUDIO[from.module.bytes().map(|b| b as usize).sum::<usize>() % AUDIO.len()],
        SignalKind::Cv => Color32::from_rgb(158, 112, 220),
    }
}

impl Rack {
    pub fn show(&mut self, ui: &mut Ui, project: &Project, takes: &Takes, controller: &Controller) -> Vec<Action> {
        let mut actions = Vec::new();
        ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            let shown: Vec<usize> = (0..project.modules.len()).filter(|i| !self.equalizers || project.modules[*i].kind == "equalizer").collect();
            let wide = if self.equalizers { (ui.available_width() - 16.0).clamp(WIDTH, 1500.0) } else { WIDTH };
            let room = (ui.available_height() - 16.0) / shown.len().max(1) as f32 - 4.0;
            let heights: Vec<f32> = shown.iter().map(|i| height(&project.modules[*i], self.back)).map(|h| if self.equalizers { room.clamp(h, 1.8 * h) } else { h }).collect();
            if shown.is_empty() {
                ui.centered_and_justified(|ui| ui.label(RichText::new("There is no equalizer in the rack: choose a track and add one").color(DIM)));
                return;
            }
            let total = heights.iter().sum::<f32>() + 4.0 * heights.len() as f32 + 40.0;
            let (space, _) = ui.allocate_exact_size(vec2(ui.available_width().max(wide), total), Sense::hover());
            let mut top = pos2((space.center().x - wide / 2.0).round(), space.top() + 8.0);
            let mut jacks = HashMap::new();
            for (at, tall) in shown.into_iter().zip(heights) {
                let module = &project.modules[at];
                let rect = Rect::from_min_size(top, vec2(wide, tall));
                top.y += tall + 4.0;
                // the back is needed whole, for the cables
                if !self.back && !ui.is_rect_visible(rect) {
                    continue;
                }
                let face = self.case(ui, rect, at, project, controller, &mut actions);
                if !self.back {
                    menus(ui, rect, module, takes, &mut actions);
                }
                if self.back {
                    jacks_of(ui, face, module, &mut jacks);
                } else {
                    self.front(ui, face, module, project, takes, controller, &mut actions);
                }
            }
            if self.back {
                self.cables(ui, project, &jacks, &mut actions);
            }
        });
        actions
    }

    /// The box, its name and its buttons. Returns the space that is left.
    #[allow(clippy::too_many_arguments)]
    fn case(&self, ui: &mut Ui, rect: Rect, at: usize, project: &Project, controller: &Controller, actions: &mut Vec<Action>) -> Rect {
        let module = &project.modules[at];
        let count = project.modules.len();
        let spec = module.spec();
        let id = &module.id;
        let [r, g, b] = spec.color;
        let color = if self.back { Color32::from_rgb(52, 53, 56) } else { Color32::from_rgb(r, g, b) };
        ui.painter().rect_filled(rect, 4.0, Color32::from_gray(40));
        for x in [rect.left() + EAR / 2.0, rect.right() - EAR / 2.0] {
            for y in [rect.top() + 12.0, rect.bottom() - 12.0] {
                ui.painter().circle(pos2(x, y), 5.0, Color32::from_gray(120), Stroke::new(1.0, Color32::from_gray(20)));
                ui.painter().line_segment([pos2(x - 3.0, y - 2.0), pos2(x + 3.0, y + 2.0)], Stroke::new(1.5, Color32::from_gray(50)));
            }
        }
        let plate = rect.shrink2(vec2(EAR, 0.0));
        ui.painter().rect_filled(plate, 2.0, color);
        ui.painter().hline(plate.x_range(), plate.top() + 0.5, Stroke::new(1.0, shade(color, 1.5)));
        ui.painter().hline(plate.x_range(), plate.bottom() - 0.5, Stroke::new(1.0, shade(color, 0.5)));
        let (head, face) = plate.split_top_bottom_at_y(plate.top() + HEAD);
        ui.painter().rect_filled(head, 2.0, shade(color, 0.72));
        text(ui, head.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, id, 14.0, INK);
        let x = 16.0 + ui.painter().layout_no_wrap(id.clone(), FontId::proportional(14.0), INK).size().x;
        text(ui, head.left_center() + vec2(x, 1.0), Align2::LEFT_CENTER, spec.title, 10.5, DIM);

        if spec.place == Place::Desk && !self.back {
            text(ui, head.left_center() + vec2(230.0, 1.0), Align2::LEFT_CENTER, "its controls are in the desk (F5)", 10.0, shade(DIM, 0.75));
        }
        if spec.outputs.first().is_none_or(|p| p.signal != SignalKind::Cv) {
            meter(ui, Rect::from_center_size(head.right_center() - vec2(150.0, 0.0), vec2(120.0, 7.0)), controller.level(id));
            // what a compressor is taking away
            let down = controller.reduction(id);
            if down > 0.1 {
                text(ui, head.right_center() - vec2(216.0, 0.0), Align2::RIGHT_CENTER, format!("−{down:.1} dB"), 10.0, LIT);
            }
        }
        let button = |n: f32, icon: &[[f32; 2]], name: &str, enabled: bool| {
            let rect = Rect::from_center_size(head.right_center() - vec2(14.0 + n * 22.0, 0.0), Vec2::splat(18.0));
            let r = ui.interact(rect, Id::unique(("case", id, name)), if enabled { Sense::click() } else { Sense::hover() });
            r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, format!("{name} {id}")));
            let color = if !enabled { Color32::from_white_alpha(30) } else if r.hovered() { LIT } else { DIM };
            let points = icon.iter().map(|&[x, y]| rect.center() + vec2(x, y) * 4.0).collect();
            ui.painter().add(Shape::line(points, Stroke::new(1.8, color)));
            r.on_hover_text(name).clicked()
        };
        if button(2.0, &[[-1.0, 0.5], [0.0, -0.5], [1.0, 0.5]], "Move up", at > 0) {
            actions.push(Action::Edit(format!("Move {id}"), vec![Op::Move { id: id.clone(), index: at - 1 }]));
        }
        if button(1.0, &[[-1.0, -0.5], [0.0, 0.5], [1.0, -0.5]], "Move down", at + 1 < count) {
            actions.push(Action::Edit(format!("Move {id}"), vec![Op::Move { id: id.clone(), index: at + 1 }]));
        }
        if id != OUT && button(0.0, &[[-1.0, -1.0], [1.0, 1.0], [0.0, 0.0], [1.0, -1.0], [-1.0, 1.0]], "Remove", true) {
            actions.push(Action::Edit(format!("Remove {id}"), project.ops_to_remove(id)));
        }
        face.shrink(GAP)
    }

    #[allow(clippy::too_many_arguments)]
    fn front(&self, ui: &mut Ui, face: Rect, module: &Module, project: &Project, takes: &Takes, controller: &Controller, actions: &mut Vec<Action>) {
        let spec = module.spec();
        if spec.place == Place::Desk {
            return;
        }
        let above = screen::height(spec);
        if above > 0.0 {
            // alone, it takes all that there is
            let area = if screen::whole(spec) { face } else { face.with_max_y(face.top() + above - GAP) };
            screen::show(ui, area, module, project, takes, controller, actions);
        }
        let (groups, _) = layout(spec);
        for group in groups {
            let rect = group.rect.translate(face.min.to_vec2());
            let params: &[Param] = &spec.params[group.params];
            ui.painter().rect_filled(rect, 3.0, Color32::from_black_alpha(50));
            text(ui, rect.center_top() + vec2(0.0, 2.0), Align2::CENTER_TOP, params[0].group.to_uppercase(), 9.0, DIM);
            let strip = rect.width() < params.len() as f32 * CELL.x;
            for (i, p) in params.iter().enumerate() {
                let corner = rect.min + vec2(0.0, GROUP_HEAD);
                let cell = if strip {
                    Rect::from_min_size(corner + vec2(0.0, i as f32 * CELL.y), vec2(rect.width(), CELL.y))
                } else {
                    Rect::from_min_size(corner + vec2(4.0 + i as f32 * CELL.x, 0.0), CELL)
                };
                control(ui, cell, module, p, actions);
            }
        }
    }

    fn cables(&mut self, ui: &mut Ui, project: &Project, jacks: &HashMap<(PortRef, bool), Jack>, actions: &mut Vec<Action>) {
        let mut target = None;
        for ((port, output), jack) in jacks {
            let r = ui.interact(Rect::from_center_size(jack.pos, Vec2::splat(24.0)), Id::unique(("jack", port, output)), Sense::drag());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{port} {}", if *output { "output" } else { "input" })));
            if r.drag_started() {
                // an input that is taken gives back its cable
                let taken = if *output { None } else { project.cable_to(&port.module, &port.port) };
                self.cable = Some(match taken {
                    Some(c) => {
                        actions.push(Action::Drag(format!("Cable to {port}"), vec![Op::Disconnect { to: port.clone() }]));
                        (c.from.clone(), true, jack.signal)
                    }
                    None => (port.clone(), *output, jack.signal),
                });
            }
            if let Some((held, held_output, signal)) = &self.cable {
                let fits = *signal == jack.signal && held_output != output && held.module != port.module;
                if fits {
                    ui.painter().circle_stroke(jack.pos, 12.0, Stroke::new(2.0, LIT));
                    if ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| p.distance(jack.pos) < 16.0) {
                        target = Some(port.clone());
                    }
                }
            }
            if r.hovered() && self.cable.is_none() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
        for c in &project.cables {
            if let (Some(a), Some(b)) = (jacks.get(&(c.from.clone(), true)), jacks.get(&(c.to.clone(), false))) {
                hang(ui, a.pos, b.pos, cable_color(&c.from, a.signal));
            }
        }
        if let Some((held, output, signal)) = self.cable.clone() {
            if let (Some(jack), Some(pos)) = (jacks.get(&(held.clone(), output)), ui.input(|i| i.pointer.latest_pos())) {
                hang(ui, jack.pos, pos, cable_color(&held, signal));
            }
            if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) {
                self.cable = None;
                if let Some(port) = target {
                    let (from, to) = if output { (held, port) } else { (port, held) };
                    actions.push(Action::Edit(format!("Cable {from} to {to}"), vec![Op::connect(from, to)]));
                }
            }
        }
    }
}

/// The knob or the list of a parameter.
pub fn control(ui: &mut Ui, cell: Rect, module: &Module, p: &Param, actions: &mut Vec<Action>) {
    let id = Id::unique(("param", &module.id, p.key));
    let name = format!("{} {}", module.id, p.key);
    let value = module.get(p);
    let op = |v| vec![Op::set(&module.id, p.key, v)];
    if matches!(p.scale, Scale::Choice(_)) {
        if let Some(v) = selector(ui, cell, id, &name, p, value) {
            actions.push(Action::Edit(format!("{} of {}", p.label, module.id), op(v)));
        }
    } else if let Some(v) = knob(ui, cell, id, &name, p, value, CAP) {
        actions.push(Action::Drag(format!("{} of {}", p.label, module.id), op(v)));
    }
}

/// In the head of a module, what it can start from: its presets and its sample.
fn menus(ui: &mut Ui, rect: Rect, module: &Module, takes: &Takes, actions: &mut Vec<Action>) {
    let spec = module.spec();
    let id = &module.id;
    let screen = |ui: &mut Ui, x: f32, wide: f32, key: &str, label: &str, shown: &str| {
        let r = Rect::from_center_size(pos2(rect.left() + x + wide / 2.0, rect.top() + HEAD / 2.0), vec2(wide, 18.0));
        let response = ui.interact(r, Id::unique((key, id)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{id} {key}")));
        ui.painter().rect_filled(r, 3.0, PIT);
        ui.painter().rect_stroke(r, 3.0, Stroke::new(1.0, if response.hovered() { LIT } else { Color32::from_gray(80) }), StrokeKind::Inside);
        text(ui, r.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, label, 9.0, DIM);
        ui.painter().with_clip_rect(r.shrink(2.0)).text(r.left_center() + vec2(46.0, 0.0), Align2::LEFT_CENTER, shown, FontId::proportional(11.0), LIT);
        response
    };
    if !spec.presets.is_empty() {
        let now = module.preset();
        let button = screen(ui, 270.0, 160.0, "preset", "Preset", now.unwrap_or("—"));
        Popup::menu(&button).show(|ui| {
            let mut groups: Vec<&str> = spec.presets.iter().map(|p| p.group).collect();
            groups.dedup();
            for group in groups {
                ui.menu_button(group, |ui| {
                    for p in spec.presets.iter().filter(|p| p.group == group) {
                        if ui.selectable_label(now == Some(p.name), p.name).clicked() {
                            actions.push(Action::Edit(format!("Preset {} in {id}", p.name), vec![Op::Preset { id: id.clone(), name: p.name.into() }]));
                        }
                    }
                });
            }
        });
    }
    if spec.sampler {
        let button = screen(ui, 440.0, 160.0, "sample", "Sample", module.sample.as_deref().unwrap_or("none"));
        // dropped from outside, over any part of the module
        let dropped = ui.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()));
        if let Some(path) = dropped && ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| rect.contains(p)) {
            actions.push(Action::Sample(id.clone(), Some(path)));
        }
        Popup::menu(&button.on_hover_text("For the engines sample and grains. A WAV can be dropped here too")).show(|ui| {
            if ui.button("Load WAV…").clicked() {
                actions.push(Action::Sample(id.clone(), None));
            }
            let mut choose = |ui: &mut Ui, label: &str, take: Option<String>| {
                if ui.selectable_label(module.sample == take, label).clicked() {
                    actions.push(Action::Edit(format!("Sample of {id}"), vec![Op::Sample { id: id.clone(), take }]));
                }
            };
            choose(ui, "none", None);
            ui.separator();
            let mut names: Vec<_> = takes.keys().collect();
            names.sort();
            for name in names {
                choose(ui, name, Some(name.clone()));
            }
        });
    }
}

struct Jack {
    pos: Pos2,
    signal: SignalKind,
}

fn jacks_of(ui: &Ui, face: Rect, module: &Module, jacks: &mut HashMap<(PortRef, bool), Jack>) {
    let spec = module.spec();
    let mut draw = |ports: &[Port], output: bool| {
        let step = 58f32.min((face.width() - 24.0) / (spec.inputs.len() + spec.outputs.len()) as f32);
        let wide = ports.len() as f32 * step;
        let left = if output { face.right() - wide - 4.0 } else { face.left() + 4.0 };
        if ports.is_empty() {
            return;
        }
        let y = face.top() + 30.0;
        let frame = Rect::from_min_size(pos2(left, y - 30.0), vec2(wide, 58.0));
        ui.painter().rect_filled(frame, 3.0, Color32::from_black_alpha(if output { 110 } else { 50 }));
        text(ui, frame.center_bottom() - vec2(0.0, 1.0), Align2::CENTER_BOTTOM, if output { "OUT" } else { "IN" }, 8.0, DIM);
        for (i, p) in ports.iter().enumerate() {
            let pos = pos2(left + (i as f32 + 0.5) * step, y);
            let ring = match p.signal {
                SignalKind::Audio => Color32::from_gray(190),
                SignalKind::Cv => Color32::from_rgb(158, 112, 220),
                    };
            ui.painter().circle(pos, 9.0, ring, Stroke::new(1.0, Color32::BLACK));
            ui.painter().circle_filled(pos, 5.0, Color32::BLACK);
            text(ui, pos - vec2(0.0, 13.0), Align2::CENTER_BOTTOM, p.key.replace('_', " "), 9.5, INK);
            jacks.insert((PortRef::new(&module.id, p.key), output), Jack { pos, signal: p.signal });
        }
    };
    draw(spec.inputs, false);
    draw(spec.outputs, true);
}

/// A cable with its weight and its shadow.
fn hang(ui: &Ui, a: Pos2, b: Pos2, color: Color32) {
    let sag = vec2(0.0, 26.0 + 0.22 * a.distance(b).min(500.0));
    let curve = |offset: Vec2, stroke: Stroke| {
        ui.painter().add(CubicBezierShape::from_points_stroke([a + offset, a + sag + offset, b + sag + offset, b + offset], false, Color32::TRANSPARENT, stroke));
    };
    curve(vec2(2.0, 4.0), Stroke::new(5.0, Color32::from_black_alpha(80)));
    curve(Vec2::ZERO, Stroke::new(5.0, shade(color, 0.6)));
    curve(vec2(0.0, -0.8), Stroke::new(2.5, color));
    for p in [a, b] {
        ui.painter().circle(p, 6.0, shade(color, 0.8), Stroke::new(1.0, Color32::BLACK));
    }
}

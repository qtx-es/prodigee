//! What moves the knobs besides the mouse: the song, and a MIDI controller. A
//! right click on any of them has its menu.

use crate::hue;
use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::catalog::{Param, Scale};
use prodigee_core::document::Document;
use prodigee_core::live::Controller;
use prodigee_core::ops::{Op, Value};
use prodigee_core::project::{Control, ControlMode, Module, PRESSURE, Point, Project, WHEEL};
use std::collections::HashMap;
use std::time::Instant;

/// Of the knobs that the song moves.
pub fn moved_ink() -> Color32 {
    hue::rgb(96, 206, 128)
}
/// Of those that obey a controller.
fn tied() -> Color32 {
    hue::rgb(104, 170, 236)
}

/// Of those that a module of knobs moves.
fn linked() -> Color32 {
    hue::rgb(214, 180, 90)
}

/// What a control has to know besides its module.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub project: &'a Project,
    /// Where the song is.
    pub step: f32,
}

impl<'a> Now<'a> {
    pub fn new(project: &'a Project, controller: &Controller) -> Self {
        Now { project, step: controller.step() }
    }
}

/// What a knob shows: where the song has it, unless the mouse is holding it.
pub fn shown(ui: &Ui, id: Id, module: &Module, p: &Param, now: Now) -> f32 {
    let held = ui.ctx().read_response(id).is_some_and(|r| r.dragged());
    let kept = ui.data(|d| d.get_temp::<f32>(id.with("held")));
    match kept.filter(|_| held) {
        Some(value) => value,
        None => now.project.value(module, p, now.step),
    }
}

/// To be called after drawing the control of a parameter: its marks and its menu.
pub fn menu(ui: &mut Ui, id: Id, cell: Rect, module: &Module, p: &Param, now: Now, new: Option<f32>, actions: &mut Vec<Action>) {
    if let Some(new) = new {
        ui.data_mut(|d| d.insert_temp(id.with("held"), new));
    }
    let lane = module.lanes.get(p.key);
    let control = now.project.control(&module.id, p.key);
    if lane.is_some() {
        ui.painter().rect_stroke(cell.shrink(1.0), 3.0, Stroke::new(1.0, moved_ink()), StrokeKind::Inside);
    }
    let link = now.project.link(&module.id, p.key);
    if link.is_some() {
        ui.painter().rect_stroke(cell.shrink(1.0), 3.0, Stroke::new(1.0, linked()), StrokeKind::Inside);
    }
    if control.is_some() {
        ui.painter().circle_filled(cell.right_top() + vec2(-6.0, 6.0), 2.5, tied());
    }
    let Some(r) = ui.ctx().read_response(id) else { return };
    if !r.dragged() && new.is_none() {
        ui.data_mut(|d| d.remove_temp::<f32>(id.with("held")));
    }
    Popup::context_menu(&r).id(id.with("hand")).show(|ui| {
        let value = now.project.value(module, p, now.step);
        let (module_id, key) = (&module.id, p.key);
        ui.label(RichText::new(format!("{module_id}: {} {}", p.label, p.show(value))).color(hue::dim()).size(11.0));
        let mut edit = |label: &str, ops: Vec<Op>| actions.push(Action::Edit(format!("{label} {} of {module_id}", p.label), ops));
        if ui.button("To its usual value").clicked() {
            edit("Reset", vec![Op::set(module_id, key, p.default)]);
        }
        ui.separator();
        if module.spec().movable(p) {
            match lane {
                None => {
                    if ui.button("Automate").on_hover_text("Gives it a lane in the sequencer. Turning it with Write on, while the song plays, does it too").clicked() {
                        edit("Automate", vec![Op::automate(module_id, key, &[Point { step: 0.0, value }], None)]);
                    }
                }
                Some(points) => {
                    if ui.button("A point here").on_hover_text("With what it says now, where the song is").clicked() {
                        edit("Automate", vec![Op::automate(module_id, key, &[Point { step: now.step, value }], Some((now.step, now.step)))]);
                    }
                    if ui.button(format!("Clear its automation ({} points)", points.len())).clicked() {
                        edit("Clear the automation of", vec![Op::automate(module_id, key, &[], None)]);
                    }
                }
            }
        } else {
            ui.add_enabled(false, Button::new("The song cannot move it")).on_disabled_hover_text("It changes how late the sound comes out, and everything else waits for it");
        }
        ui.separator();
        if module.kind == "knobs" {
            for l in now.project.links.iter().filter(|l| l.id == *module_id && l.param == key) {
                let Some(q) = now.project.module(&l.to).and_then(|m| m.spec().param(&l.key)) else { continue };
                if ui.button(format!("Let go of {} {} of {}", q.group, q.label, l.to)).clicked() {
                    edit("Unlink", vec![Op::Unlink { to: l.to.clone(), key: l.key.clone() }]);
                }
            }
        } else if module.spec().movable(p) {
            if let Some(l) = link {
                ui.label(RichText::new(format!("{} of {} moves it, from {} to {}", l.param, l.id, p.show(l.low), p.show(l.high))).color(linked()).size(11.0));
                let again = |low: f32, high: f32| vec![Op::Link { id: l.id.clone(), param: l.param.clone(), to: l.to.clone(), key: l.key.clone(), low: Value::Number(low), high: Value::Number(high) }];
                let (mut low, mut high) = (l.low, l.high);
                ui.horizontal(|ui| {
                    let speed = (p.max - p.min) / 300.0;
                    let a = called(ui.add(DragValue::new(&mut low).range(p.min..=p.max).speed(speed)), "Lowest");
                    let b = called(ui.add(DragValue::new(&mut high).range(p.min..=p.max).speed(speed)), "Highest");
                    if a.changed() || b.changed() {
                        edit("Range of", again(low, high));
                    }
                });
                if ui.button("Turn it the other way").clicked() {
                    edit("Range of", again(l.high, l.low));
                }
                if ui.button("Let go of it").clicked() {
                    edit("Unlink", vec![Op::Unlink { to: module_id.clone(), key: key.into() }]);
                }
            }
            let boxes: Vec<&Module> = now.project.modules.iter().filter(|m| m.kind == "knobs").collect();
            if boxes.is_empty() {
                ui.add_enabled(false, Button::new("Move it with a knob of…")).on_disabled_hover_text("Add a module Knobs first");
            } else {
                ui.menu_button("Move it with a knob of…", |ui| {
                    for m in boxes {
                        ui.menu_button(m.title(), |ui| {
                            for q in m.spec().params {
                                let used = now.project.links.iter().filter(|l| l.id == m.id && l.param == q.key).count();
                                let name = if used > 0 { format!("{} ({used})", q.label) } else { q.label.to_string() };
                                if ui.button(name).clicked() {
                                    // from where it is now to its highest
                                    let low = if value >= p.max { p.min } else { value };
                                    edit("Link", vec![Op::Link { id: m.id.clone(), param: q.key.into(), to: module_id.clone(), key: key.into(), low: Value::Number(low), high: Value::Number(p.max) }]);
                                    ui.close();
                                }
                            }
                        });
                    }
                });
            }
        }
        ui.separator();
        match control {
            None => {
                if ui.button("Tie to a MIDI control…").on_hover_text("Then move one of the controller").clicked() {
                    actions.push(Action::Learn(module_id.clone(), key.into()));
                }
            }
            Some(c) => {
                let place = p.to_knob(value);
                let mut change = |ui: &mut Ui, label: &str, on: bool, new: Control| {
                    if ui.selectable_label(on, label).clicked() {
                        actions.push(Action::Edit(format!("MIDI control of {} of {module_id}", p.label), vec![Op::Control(new)]));
                    }
                };
                ui.label(RichText::new(format!("{}{}", source(c.cc), c.channel.map_or(String::new(), |c| format!(", channel {c}")))).color(tied()).size(11.0));
                if !p.jumps() {
                    for (name, mode) in [("Goes at once", ControlMode::Jump), ("Waits for its value", ControlMode::PickUp), ("Turns without end", ControlMode::Relative)] {
                        change(ui, name, c.mode == mode, Control { mode, ..c.clone() });
                    }
                    change(ui, &format!("Its lowest: {}. Set it here", p.show(p.from_knob(c.from))), false, Control { from: place, ..c.clone() });
                    change(ui, &format!("Its highest: {}. Set it here", p.show(p.from_knob(c.to))), false, Control { to: place, ..c.clone() });
                }
                if ui.button("Tie to another…").clicked() {
                    actions.push(Action::Learn(module_id.clone(), key.into()));
                }
                if ui.button("Untie").clicked() {
                    actions.push(Action::Edit(format!("Untie {} of {module_id}", p.label), vec![Op::Uncontrol { id: module_id.clone(), param: key.into() }]));
                }
            }
        }
    });
}

fn source(cc: u8) -> String {
    match cc {
        WHEEL => "Pitch wheel".into(),
        PRESSURE => "Pressure".into(),
        1 => "Control 1 (modulation wheel)".into(),
        n => format!("Control {n}"),
    }
}

/// A knob that is being moved while the song plays.
struct Move {
    label: String,
    points: Vec<Point>,
    /// The controller has no button to release: it ends when it stays still.
    until: Option<Instant>,
}

#[derive(Default)]
pub struct Hand {
    /// What is moved while the song plays stays in it.
    pub write: bool,
    pub learning: Option<(String, String)>,
    moves: HashMap<(String, String), Move>,
    /// Where each control of the controller was.
    were: HashMap<(u8, u8), f32>,
}

impl Hand {
    /// To be called with what was changed by hand, before changing it.
    pub fn follow(&mut self, label: &str, ops: &[Op], midi: bool, project: &Project, controller: &Controller) {
        if !controller.playing() || !(self.write || controller.recording()) {
            return;
        }
        let step = controller.heard_step();
        for op in ops {
            let Op::Set { id, params } = op else { continue };
            let Some(module) = project.module(id) else { continue };
            for (key, value) in params {
                let Some(p) = module.spec().param(key).filter(|p| module.spec().movable(p)) else { continue };
                let value = match (value, p.scale) {
                    (Value::Number(x), _) => p.clean(*x),
                    (Value::Name(n), Scale::Choice(names)) => names.iter().position(|x| x == n).unwrap_or(0) as f32,
                    _ => continue,
                };
                let first = Point { step, value: module.at(p, step) };
                let m = self.moves.entry((id.clone(), key.clone())).or_insert_with(|| Move { label: label.into(), points: vec![first], until: None });
                m.until = midi.then(Instant::now);
                if m.points.last().is_some_and(|l| l.step <= step) {
                    m.points.push(Point { step, value });
                }
            }
        }
    }

    /// Writes in the song what was let go. To be called on every frame.
    pub fn settle(&mut self, held: bool, document: &mut Document, controller: &Controller) -> Result<(), String> {
        let step = controller.heard_step();
        let playing = controller.playing();
        let mut ready = Vec::new();
        self.moves.retain(|key, m| {
            let last = m.points[m.points.len() - 1];
            // the loop took it back to the start
            let back = step < last.step - 0.01;
            let still = m.until.is_none_or(|t| t.elapsed().as_millis() > 400);
            let done = !playing || still && !(held && m.until.is_none());
            if !back && playing {
                m.points.push(Point { step, value: last.value });
            }
            if back || done {
                ready.push((key.clone(), m.label.clone(), std::mem::take(&mut m.points)));
                m.points = vec![Point { step, value: last.value }];
            }
            !done
        });
        for ((id, key), label, points) in ready {
            let ops = document.project().ops_to_move(&id, &key, &points);
            document.drag(&label, &ops)?;
        }
        Ok(())
    }

    /// What a controller sent: the changes that it asks for, with their names.
    pub fn midi(&mut self, message: [u8; 3], project: &Project, step: f32) -> Vec<(String, Vec<Op>)> {
        let channel = (message[0] & 15) + 1;
        let (cc, place) = match message[0] & 0xf0 {
            0xb0 if message[1] < 120 => (message[1], message[2] as f32 / 127.0),
            0xd0 => (PRESSURE, message[1] as f32 / 127.0),
            0xe0 => (WHEEL, (message[1] as f32 + message[2] as f32 * 128.0) / 16383.0),
            _ => return Vec::new(),
        };
        let was = self.were.insert((channel, cc), place);
        if let Some((id, param)) = self.learning.take() {
            let old = project.control(&id, &param).cloned();
            let new = Control { id: id.clone(), param: param.clone(), cc, channel: None, from: 0.0, to: 1.0, mode: ControlMode::Jump };
            let new = old.map_or(new.clone(), |o| Control { cc, channel: None, ..o });
            return vec![(format!("Tie {param} of {id} to {}", source(cc).to_lowercase()), vec![Op::Control(new)])];
        }
        let tied = project.controls.iter().filter(|c| c.cc == cc && c.channel.is_none_or(|c| c == channel));
        tied.filter_map(|c| {
            let module = project.module(&c.id)?;
            let p = module.spec().param(&c.param)?;
            let now = p.to_knob(module.at(p, step));
            let to = c.from + (c.to - c.from) * place;
            let to = match c.mode {
                _ if p.jumps() => to,
                ControlMode::Jump => to,
                ControlMode::PickUp => {
                    let before = c.from + (c.to - c.from) * was?;
                    let passes = (before - now) * (to - now) <= 0.0 || (before - now).abs() < 0.02;
                    passes.then_some(to)?
                }
                ControlMode::Relative => {
                    // from 64 up, how many clicks to the left
                    let clicks = if message[2] < 64 { message[2] as f32 } else { message[2] as f32 - 128.0 };
                    (now + clicks / 127.0 * (c.to - c.from)).clamp(c.from.min(c.to), c.from.max(c.to))
                }
            };
            Some((format!("{} of {}", p.label, c.id), vec![Op::set(&c.id, p.key, p.clean(p.from_knob(to)))]))
        }).collect()
    }
}

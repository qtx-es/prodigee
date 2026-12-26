//! The notes of a sequencer: rows of pads for drums, piano roll for the rest.

use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::modules::drums::PADS;
use prodigee_core::ops::Op;
use prodigee_core::project::{Module, Note, Pattern, Project};
use std::collections::HashMap;

const ROWS: u8 = 24;
const LENGTHS: [u32; 5] = [8, 16, 32, 64, 128];
const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// A note being drawn.
struct Pencil {
    module: String,
    index: usize,
    /// It was there before the click, so if it does not move it is removed.
    old: bool,
    moved: bool,
}

#[derive(Default)]
pub struct Grids {
    /// The lowest note in view of each sequencer.
    base: HashMap<String, u8>,
    pencil: Option<Pencil>,
}

fn is_drums(project: &Project, id: &str) -> bool {
    project.cables.iter().any(|c| c.from.module == id && project.module(&c.to.module).is_some_and(|m| m.kind == "drums"))
}

pub fn height(project: &Project, module: &Module) -> f32 {
    22.0 + if is_drums(project, &module.id) { PADS.len() as f32 * 15.0 } else { ROWS as f32 * 8.0 }
}

impl Grids {
    pub fn show(&mut self, ui: &mut Ui, area: Rect, project: &Project, module: &Module, step: Option<f32>, actions: &mut Vec<Action>) {
        let id = &module.id;
        let slot = (module.params.get("pattern").copied().unwrap_or(0.0) as usize).min(module.patterns.len() - 1);
        let pattern = &module.patterns[slot];
        let drums = is_drums(project, id);
        let (bar, area) = area.split_top_bottom_at_y(area.top() + 22.0);
        let edit = |pattern: Pattern| Op::Pattern { id: id.clone(), slot, steps: pattern.steps, notes: pattern.notes };

        // length, and height of the view
        let button = |ui: &mut Ui, x: f32, w: f32, name: &str, label: &str, on: bool| {
            let rect = Rect::from_min_size(pos2(bar.left() + x, bar.top() + 1.0), vec2(w, 17.0));
            let r = ui.interact(rect, Id::unique(("grid", id, name)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} {name}")));
            ui.painter().rect_filled(rect, 3.0, if on { LIT } else if r.hovered() { Color32::from_gray(70) } else { PIT });
            text(ui, rect.center(), Align2::CENTER_CENTER, label, 10.0, if on { PIT } else { INK });
            r.clicked()
        };
        text(ui, bar.left_center() + vec2(2.0, -2.0), Align2::LEFT_CENTER, "Steps", 10.0, DIM);
        for (i, n) in LENGTHS.into_iter().enumerate() {
            if button(ui, 38.0 + i as f32 * 30.0, 28.0, &format!("length {n}"), &n.to_string(), n == pattern.steps) && n != pattern.steps {
                let notes = pattern.notes.iter().copied().filter(|x| x.step < n as f32).collect();
                actions.push(Action::Edit(format!("Length of {id}"), vec![edit(Pattern { steps: n, notes })]));
            }
        }
        if button(ui, 200.0, 44.0, "clear", "Clear", false) {
            actions.push(Action::Edit(format!("Clear {id}"), vec![edit(Pattern { steps: pattern.steps, notes: Vec::new() })]));
        }
        let lowest = pattern.notes.iter().map(|n| n.pitch).min().unwrap_or(48);
        let base = self.base.entry(id.clone()).or_insert(lowest / 12 * 12);
        if !drums {
            if button(ui, 256.0, 24.0, "octave down", "−", false) {
                *base = base.saturating_sub(12);
            }
            if button(ui, 284.0, 24.0, "octave up", "+", false) {
                *base = (*base + 12).min(96);
            }
            text(ui, bar.left_center() + vec2(316.0, -2.0), Align2::LEFT_CENTER, "Octave", 10.0, DIM);
        }
        let base = *base;

        // the rows, from the lowest
        let rows: Vec<(u8, String, bool)> = if drums {
            PADS.iter().map(|p| (p.1, p.0.to_string(), false)).collect()
        } else {
            (base..base + ROWS).map(|p| (p, format!("{}{}", NAMES[p as usize % 12], p as i32 / 12 - 1), NAMES[p as usize % 12].len() > 1)).collect()
        };
        let high = area.height() / rows.len() as f32;
        let (keys, field) = area.split_left_right_at_x(area.left() + 56.0);
        let wide = field.width() / pattern.steps as f32;
        let row = |pitch: u8| rows.iter().position(|r| r.0 == pitch);
        let line = |rect: Rect, i: usize| Rect::from_min_size(pos2(rect.left(), rect.bottom() - (i + 1) as f32 * high), vec2(rect.width(), high));

        for (i, (pitch, name, black)) in rows.iter().enumerate() {
            let key = line(keys, i).shrink2(vec2(1.0, 0.5));
            let r = ui.interact(key, Id::unique(("key", id, pitch)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} key {name}")));
            if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
                actions.push(Action::Preview(id.clone(), *pitch));
            }
            let color = if *black { Color32::from_gray(40) } else { Color32::from_gray(205) };
            ui.painter().rect_filled(key, 1.0, if r.hovered() { LIT } else if drums { PIT } else { color });
            if drums {
                text(ui, key.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, name, 10.0, if r.hovered() { PIT } else { INK });
            } else if pitch % 12 == 0 {
                text(ui, key.right_center() - vec2(3.0, 0.0), Align2::RIGHT_CENTER, name, 8.0, PIT);
            }
            ui.painter().rect_filled(line(field, i), 0.0, if *black || (drums && i % 2 == 1) { Color32::from_gray(27) } else { Color32::from_gray(34) });
        }
        for s in 0..=pattern.steps {
            let x = field.left() + s as f32 * wide;
            let color = if s % 16 == 0 { 100 } else if s % 4 == 0 { 66 } else { 42 };
            if wide > 4.0 || s % 4 == 0 {
                ui.painter().vline(x, field.y_range(), Stroke::new(1.0, Color32::from_gray(color)));
            }
        }

        let place = |n: &Note, i: usize| {
            let len = if drums { 0.8 } else { n.len };
            let left = field.left() + n.step * wide;
            let bottom = field.bottom() - i as f32 * high;
            Rect::from_min_max(pos2(left + 0.5, bottom - high + 0.5), pos2((left + len * wide).min(field.right()), bottom - 0.5))
        };
        let (mut above, mut below) = (0, 0);
        for n in &pattern.notes {
            match row(n.pitch) {
                Some(i) => {
                    let rect = place(n, i);
                    ui.painter().rect_filled(rect, 2.0, shade(LIT, 0.35 + 0.65 * n.vel));
                }
                None if n.pitch < base => below += 1,
                None => above += 1,
            }
        }
        for (count, y, align, arrow) in [(above, field.top() + 2.0, Align2::RIGHT_TOP, "above"), (below, field.bottom() - 2.0, Align2::RIGHT_BOTTOM, "below")] {
            if count > 0 && !drums {
                text(ui, pos2(field.right() - 4.0, y), align, format!("{count} {arrow}"), 10.0, LIT);
            }
        }
        if let Some(step) = step {
            let x = field.left() + step % pattern.steps as f32 * wide;
            ui.painter().vline(x, field.y_range(), Stroke::new(1.5, INK));
        }

        // drawing: a click adds or removes, dragging to the right makes it longer,
        // and the other button changes how hard it is played
        let r = ui.interact(field, Id::unique(("field", id)), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, format!("{id} notes")));
        let Some(pos) = r.interact_pointer_pos().or(r.hover_pos()) else { return };
        let time = ((pos.x - field.left()) / wide).clamp(0.0, pattern.steps as f32 - 0.01);
        let i = (((field.bottom() - pos.y) / high).max(0.0) as usize).min(rows.len() - 1);
        let under = pattern.notes.iter().position(|n| n.pitch == rows[i].0 && place(n, i).expand2(vec2(1.0, 0.5)).contains(pos));
        let label = format!("Notes of {id}");
        if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            if let Some(index) = under {
                self.pencil = Some(Pencil { module: id.clone(), index, old: true, moved: false });
            } else {
                let mut new = pattern.clone();
                let note = Note { step: time.floor(), pitch: rows[i].0, len: 1.0, vel: 0.8 };
                // where it will be once they are in order
                let index = new.notes.iter().filter(|n| (n.step, n.pitch) < (note.step, note.pitch)).count();
                new.notes.insert(index, note);
                self.pencil = Some(Pencil { module: id.clone(), index, old: false, moved: false });
                actions.push(Action::Drag(label, vec![edit(new)]));
                actions.push(Action::Preview(id.clone(), note.pitch));
            }
        } else if let Some(pencil) = self.pencil.as_mut().filter(|p| p.module == *id) {
            if r.dragged() && !drums {
                if let Some(note) = pattern.notes.get(pencil.index) {
                    let len = (time - note.step).ceil().max(1.0);
                    pencil.moved |= r.total_drag_delta().is_some_and(|d| d.x.abs() > wide * 0.5);
                    if pencil.moved && len != note.len {
                        let mut new = pattern.clone();
                        new.notes[pencil.index].len = len;
                        actions.push(Action::Drag(label, vec![edit(new)]));
                    }
                }
            } else if r.clicked() && pencil.old && !pencil.moved && pencil.index < pattern.notes.len() {
                let mut new = pattern.clone();
                new.notes.remove(pencil.index);
                actions.push(Action::Edit(label, vec![edit(new)]));
            }
            if ui.input(|i| i.pointer.any_released()) {
                self.pencil = None;
            }
        } else if r.secondary_clicked()
            && let Some(index) = under
        {
            let mut new = pattern.clone();
            let vel = &mut new.notes[index].vel;
            *vel = if *vel > 0.9 { 0.4 } else if *vel > 0.6 { 1.0 } else { 0.75 };
            actions.push(Action::Edit(format!("Velocity in {id}"), vec![edit(new)]));
        }
    }
}

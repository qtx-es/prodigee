//! The notes of a clip: rows of pads for drums, piano roll for the rest.

use crate::hue;
use crate::keys::{self, Do};
use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::modules::kit_of;
use prodigee_core::ops::Op;
use prodigee_core::arrange::Touch;
use prodigee_core::project::{Clip, Module, Note, Project, said};
use std::collections::HashMap;

const ROWS: u8 = 24;
const LENGTHS: [u32; 5] = [8, 16, 32, 64, 128];
const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// In steps.
const GRIDS: [(&str, f32); 7] = [("1/4", 4.0), ("1/8", 2.0), ("1/8T", 4.0 / 3.0), ("1/16", 1.0), ("1/16T", 2.0 / 3.0), ("1/32", 0.5), ("Free", 0.0)];
/// The buttons above.
const BAR: f32 = 28.0;
/// Where the velocities are.
const VELOCITIES: f32 = 40.0;
/// And the words, for what sings.
const LYRICS: f32 = 26.0;

fn sings(module: &Module) -> bool {
    module.kind == "singer"
}

/// A note being drawn.
struct Pencil {
    module: String,
    clip: u32,
    index: usize,
    /// It was there before the click, so if it does not move it is removed.
    old: bool,
    moved: bool,
}

#[derive(Default)]
pub struct Grids {
    /// The lowest note in view of each track.
    base: HashMap<String, u8>,
    pencil: Option<Pencil>,
    /// The mouse chooses and moves instead of writing.
    select: bool,
    grid: Option<usize>,
    /// The notes that are chosen, as they are in the clip.
    chosen: Vec<Note>,
    /// What the mouse has: how the clip was and those that were chosen.
    held: Option<Held>,
    copied: Vec<Note>,
    /// The words that are being written: of which track and clip.
    words: Option<(String, u32, String)>,
}

struct Held {
    old: Vec<Note>,
    chosen: Vec<Note>,
    /// Step and pitch where it was taken, and whether by its end.
    step: f32,
    pitch: i32,
    what: Hold,
}

#[derive(Clone, Copy, PartialEq)]
enum Hold {
    Move,
    End,
    Box,
}

/// How many of the clip are chosen, and which ones.
fn places(notes: &[Note], chosen: &[Note]) -> Vec<usize> {
    (0..notes.len()).filter(|i| chosen.contains(&notes[*i])).collect()
}

/// What it needs: the rest is scrolled.
pub fn min_size(module: &Module, clip: &Clip) -> Vec2 {
    let rows = kit_of(module).map_or(ROWS as f32 * 5.5, |pads| pads.len() as f32 * if pads.len() > 8 { 12.0 } else { 16.0 });
    vec2(56.0 + clip.inside() * 7.0, BAR + rows + VELOCITIES + if sings(module) { LYRICS } else { 0.0 })
}

/// The operation that changes only what it says.
pub fn change(id: &str, clip: u32) -> Op {
    Op::Clip { id: id.into(), clip, start: None, len: None, cycle: None, notes: None, audio: None }
}

fn with_notes(id: &str, clip: u32, new: Vec<Note>) -> Op {
    let mut op = change(id, clip);
    if let Op::Clip { notes, .. } = &mut op {
        *notes = Some(new);
    }
    op
}

impl Grids {
    /// The keys are for the notes, and not for the clip.
    pub fn selecting(&self) -> bool {
        self.select
    }

    fn step(&self) -> f32 {
        GRIDS[self.grid.unwrap_or(3)].1
    }

    fn snapped(&self, x: f32) -> f32 {
        let grid = self.step();
        if grid > 0.0 { (x / grid).round() * grid } else { x }
    }

    /// The menu of what can be done to all of them, or to those that are chosen.
    fn tools(&mut self, ui: &mut Ui, project: &Project, id: &str, clip: &Clip, notes: &[Note], actions: &mut Vec<Action>) {
        let chosen = places(notes, &self.chosen);
        let grid = self.step().max(0.25);
        let mut touch = None;
        ui.label(RichText::new(if chosen.is_empty() { "All the notes".into() } else { format!("{} notes", chosen.len()) }).color(hue::dim()).size(11.0));
        ui.menu_button("Quantize", |ui| {
            for (name, strength, ends) in [("To the grid", 1.0, false), ("75 %", 0.75, false), ("Half of the way", 0.5, false), ("25 %", 0.25, false), ("Starts and ends", 1.0, true)] {
                if ui.button(name).clicked() {
                    touch = Some(Touch::Quantize { grid, strength, ends });
                }
            }
        });
        ui.menu_button("Play like a person", |ui| {
            for (name, time, vel) in [("A little", 0.06, 0.06), ("More", 0.14, 0.12), ("Only when", 0.1, 0.0), ("Only how hard", 0.0, 0.12)] {
                if ui.button(name).clicked() {
                    touch = Some(Touch::Loosen { time, vel });
                }
            }
        });
        ui.menu_button("Velocity", |ui| {
            for (name, t) in [("Softer", Touch::Velocity { times: 0.85, plus: 0.0 }), ("Harder", Touch::Velocity { times: 1.15, plus: 0.0 }), ("All alike", Touch::Velocity { times: 0.0, plus: 0.8 }), ("Growing", Touch::Ramp { from: 0.25, to: 1.0 }), ("Fading", Touch::Ramp { from: 1.0, to: 0.25 })] {
                if ui.button(name).clicked() {
                    touch = Some(t);
                }
            }
        });
        ui.menu_button("Length", |ui| {
            for (name, t) in [("Until the next one", Touch::Legato { gap: 0.0 }), ("Double", Touch::Length { times: 2.0, plus: 0.0 }), ("Half", Touch::Length { times: 0.5, plus: 0.0 }), ("One of the grid", Touch::Length { times: 0.0, plus: grid })] {
                if ui.button(name).clicked() {
                    touch = Some(t);
                }
            }
        });
        ui.menu_button("Pitch", |ui| {
            for (name, t) in [("An octave up", Touch::Transpose(12)), ("A fifth up", Touch::Transpose(7)), ("A semitone up", Touch::Transpose(1)), ("A semitone down", Touch::Transpose(-1)), ("A fifth down", Touch::Transpose(-7)), ("An octave down", Touch::Transpose(-12)), ("Upside down", Touch::Invert)] {
                if ui.button(name).clicked() {
                    touch = Some(t);
                }
            }
        });
        ui.menu_button("Time", |ui| {
            for (name, t) in [("Backwards", Touch::Reverse), ("Twice as fast", Touch::Scale(0.5)), ("Twice as slow", Touch::Scale(2.0))] {
                if ui.button(name).clicked() {
                    touch = Some(t);
                }
            }
        });
        if let Some(touch) = touch {
            actions.push(Action::Edit(format!("Notes of {id}"), project.ops_to_touch(id, clip.clip, &chosen, touch)));
            self.chosen.clear();
            ui.close();
        }
    }

    /// The keys of the notes that are chosen. They go before those of the clips.
    fn keys(&mut self, ui: &Ui, id: &str, clip: &Clip, notes: &[Note], step: Option<f32>, actions: &mut Vec<Action>) {
        if ui.ctx().text_edit_focused() {
            return;
        }
        if keys::hit(ui.ctx(), Do::All) {
            self.chosen = notes.iter().copied().filter(|n| n.step < clip.inside()).collect();
            self.select = true;
        }
        let chosen = places(notes, &self.chosen);
        if chosen.is_empty() {
            if !self.copied.is_empty() && self.select {
                let pasted = ui.input_mut(|i| {
                    let n = i.events.len();
                    i.events.retain(|e| !matches!(e, Event::Paste(t) if t == "prodigee notes"));
                    i.events.len() < n
                });
                if pasted {
                    self.paste(id, clip, notes, step, actions);
                }
            }
            return;
        }
        let (mut copy, mut cut, mut pasted) = (false, false, false);
        ui.input_mut(|i| i.events.retain(|e| match e {
            Event::Copy => { copy = true; false }
            Event::Cut => { cut = true; false }
            Event::Paste(t) if t == "prodigee notes" => { pasted = true; false }
            _ => true,
        }));
        if copy || cut {
            self.copied = chosen.iter().map(|i| notes[*i]).collect();
            ui.ctx().copy_text("prodigee notes".into());
        }
        if pasted {
            return self.paste(id, clip, notes, step, actions);
        }
        let gone = cut || keys::hit(ui.ctx(), Do::Remove);
        let mut new: Vec<Note> = notes.to_vec();
        if !gone && keys::hit(ui.ctx(), Do::Duplicate) {
            // right after them, where the grid says that they end
            let (first, end) = chosen.iter().map(|i| notes[*i]).fold((f32::INFINITY, 0f32), |(a, b), n| (a.min(n.step), b.max(n.step + n.len)));
            let grid = self.step();
            let long = if grid > 0.0 { ((end - first) / grid - 0.01).ceil().max(1.0) * grid } else { end - first };
            let copies: Vec<Note> = chosen.iter().map(|i| notes[*i]).map(|n| Note { step: n.step + long, ..n }).filter(|n| n.step < clip.inside()).collect();
            if copies.is_empty() {
                return;
            }
            new.retain(|n| !copies.iter().any(|c| (c.step - n.step).abs() < 0.01 && c.pitch == n.pitch));
            new.extend(&copies);
            self.chosen = copies;
        } else if gone {
            new.retain(|n| !self.chosen.contains(n));
            self.chosen.clear();
        } else {
            let press = |m, k| ui.input_mut(|i| i.consume_key(m, k)) as i32;
            let up = press(Modifiers::SHIFT, Key::ArrowUp) * 12 - press(Modifiers::SHIFT, Key::ArrowDown) * 12 + press(Modifiers::NONE, Key::ArrowUp) - press(Modifiers::NONE, Key::ArrowDown);
            let by = (press(Modifiers::NONE, Key::ArrowRight) - press(Modifiers::NONE, Key::ArrowLeft)) as f32 * self.step().max(0.125);
            if up == 0 && by == 0.0 {
                return;
            }
            self.chosen = put(&mut new, &self.chosen, clip.inside(), |n| Note { step: n.step + by, pitch: (n.pitch as i32 + up).clamp(0, 127) as u8, ..n });
        }
        actions.push(Action::Edit(format!("Notes of {id}"), vec![with_notes(id, clip.clip, new)]));
    }

    /// At the start of the step where the song is, or right after those copied.
    fn paste(&mut self, id: &str, clip: &Clip, notes: &[Note], step: Option<f32>, actions: &mut Vec<Action>) {
        let first = self.copied.iter().map(|n| n.step).fold(f32::INFINITY, f32::min);
        let end = self.copied.iter().map(|n| n.step + n.len).fold(0.0, f32::max);
        let to = step.map_or(self.snapped(end), |s| self.snapped(s));
        let mut new = notes.to_vec();
        self.chosen = self.copied.iter().map(|n| Note { step: n.step - first + to, ..*n }).filter(|n| n.step < clip.inside()).collect();
        new.retain(|n| !self.chosen.iter().any(|c| (c.step, c.pitch) == (n.step, n.pitch)));
        new.extend(&self.chosen);
        actions.push(Action::Edit(format!("Paste notes in {id}"), vec![with_notes(id, clip.clip, new)]));
    }

    /// `step`: where the song is inside of the clip.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut Ui, area: Rect, project: &Project, module: &Module, clip: &Clip, notes: &[Note], step: Option<f32>, actions: &mut Vec<Action>) {
        let id = &module.id;
        let steps = clip.inside().ceil().max(1.0) as u32;
        let pads = kit_of(module);
        let drums = pads.is_some();
        let (bar, area) = area.split_top_bottom_at_y(area.top() + BAR);
        let (area, below_all) = area.split_top_bottom_at_y(area.bottom() - VELOCITIES);
        let (line, area) = area.split_top_bottom_at_y(area.top() + if sings(module) { LYRICS } else { 0.0 });
        if sings(module) {
            self.lyrics(ui, line, project, id, clip, notes, actions);
        }
        self.keys(ui, id, clip, notes, step, actions);
        let edit = |notes: Vec<Note>| with_notes(id, clip.clip, notes);

        // length, and height of the view
        let button = |ui: &mut Ui, x: f32, w: f32, name: &str, label: &str, on: bool| {
            let rect = Rect::from_min_size(pos2(bar.left() + x, bar.top() + 1.0), vec2(w, 21.0));
            let r = ui.interact(rect, Id::unique(("grid", id, name)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} {name}")));
            ui.painter().rect_filled(rect, 5.0, if on { hue::glow() } else if r.hovered() { hue::hot() } else { hue::raised() });
            text(ui, rect.center(), Align2::CENTER_CENTER, label, 11.0, if on { hue::lit() } else { hue::ink() });
            r.clicked()
        };
        text(ui, bar.left_center() + vec2(2.0, -3.0), Align2::LEFT_CENTER, "Steps", 10.5, hue::faint());
        for (i, n) in LENGTHS.into_iter().enumerate() {
            if button(ui, 38.0 + i as f32 * 30.0, 28.0, &format!("length {n}"), &n.to_string(), n == steps) && n != steps {
                let mut op = change(id, clip.clip);
                if let Op::Clip { len, cycle, .. } = &mut op {
                    *(if clip.cycle.is_some() { cycle } else { len }) = Some(n as f32);
                }
                actions.push(Action::Edit(format!("Length of {id}"), vec![op]));
            }
        }
        if button(ui, 200.0, 44.0, "clear", "Clear", false) {
            actions.push(Action::Edit(format!("Clear {id}"), vec![edit(Vec::new())]));
        }
        let lowest = notes.iter().map(|n| n.pitch).min().unwrap_or(48);
        let base = self.base.entry(id.clone()).or_insert(lowest / 12 * 12);
        if !drums {
            if button(ui, 256.0, 24.0, "octave down", "−", false) {
                *base = base.saturating_sub(12);
            }
            if button(ui, 284.0, 24.0, "octave up", "+", false) {
                *base = (*base + 12).min(96);
            }
            text(ui, bar.left_center() + vec2(316.0, -3.0), Align2::LEFT_CENTER, "Octave", 10.5, hue::faint());
        }
        let base = *base;
        let more = if drums { 256.0 } else { 366.0 };
        for (i, (label, on)) in [("Draw", !self.select), ("Select", self.select)].into_iter().enumerate() {
            if button(ui, more + i as f32 * 46.0, 44.0, &label.to_lowercase(), label, on) {
                self.select = i == 1;
                self.chosen.clear();
            }
        }
        for (i, (label, _)) in GRIDS.iter().enumerate() {
            if button(ui, more + 104.0 + i as f32 * 38.0, 36.0, &format!("grid {label}"), label, self.grid.unwrap_or(3) == i) {
                self.grid = Some(i);
            }
        }
        let tools = Rect::from_min_size(pos2(bar.left() + more + 380.0, bar.top() + 1.0), vec2(64.0, 21.0));
        let r = ui.interact(tools, Id::unique(("grid", id, "change")), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} change")));
        ui.painter().rect_filled(tools, 5.0, if r.hovered() { hue::hot() } else { hue::raised() });
        text(ui, tools.center(), Align2::CENTER_CENTER, "Change…", 11.0, hue::ink());
        Popup::menu(&r).show(|ui| self.tools(ui, project, id, clip, notes, actions));

        // the rows, from the lowest
        let rows: Vec<(u8, String, bool)> = if let Some(pads) = pads {
            pads.iter().map(|p| (p.1, p.0.to_string(), false)).collect()
        } else {
            (base..base + ROWS).map(|p| (p, format!("{}{}", NAMES[p as usize % 12], p as i32 / 12 - 1), NAMES[p as usize % 12].len() > 1)).collect()
        };
        let high = area.height() / rows.len() as f32;
        let (keys, field) = area.split_left_right_at_x(area.left() + 56.0);
        let wide = field.width() / steps as f32;
        let row = |pitch: u8| rows.iter().position(|r| r.0 == pitch);
        let line = |rect: Rect, i: usize| Rect::from_min_size(pos2(rect.left(), rect.bottom() - (i + 1) as f32 * high), vec2(rect.width(), high));

        for (i, (pitch, name, black)) in rows.iter().enumerate() {
            let key = line(keys, i).shrink2(vec2(1.0, 0.5));
            let r = ui.interact(key, Id::unique(("key", id, pitch)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} key {name}")));
            if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
                actions.push(Action::Preview(id.clone(), *pitch));
            }
            let color = if *black { hue::gray(40) } else { hue::gray(200) };
            ui.painter().rect_filled(key, 2.0, if r.hovered() { hue::lit() } else if drums { hue::pit() } else { color });
            if drums {
                text(ui, key.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, name, 10.0, if r.hovered() { hue::pit() } else { hue::ink() });
            } else if pitch % 12 == 0 {
                text(ui, key.right_center() - vec2(3.0, 0.0), Align2::RIGHT_CENTER, name, 8.0, hue::pit());
            }
            ui.painter().rect_filled(line(field, i), 0.0, if *black || (drums && i % 2 == 1) { hue::rgb(24, 25, 28) } else { hue::rgb(32, 33, 37) });
        }
        let meter = project.bars().meter(clip.start as f64);
        let (beat, bar_long) = (meter.beat() as f32, meter.bar() as f32);
        for s in 0..=steps {
            let x = field.left() + s as f32 * wide;
            let color = if s as f32 % bar_long == 0.0 { 100 } else if s as f32 % beat == 0.0 { 66 } else { 42 };
            if wide > 4.0 || s % 4 == 0 {
                ui.painter().vline(x, field.y_range(), Stroke::new(1.0, hue::gray(color)));
            }
        }

        let place = |n: &Note, i: usize| {
            let len = if drums { 0.8 } else { n.len };
            let left = field.left() + n.step * wide;
            let bottom = field.bottom() - i as f32 * high;
            Rect::from_min_max(pos2(left + 0.5, bottom - high + 0.5), pos2((left + len * wide).min(field.right()), bottom - 0.5))
        };
        let (mut above, mut below) = (0, 0);
        for n in notes.iter().filter(|n| n.step < clip.inside()) {
            match row(n.pitch) {
                Some(i) => {
                    let rect = place(n, i);
                    ui.painter().rect_filled(rect, 3.0, shade(hue::lit(), 0.35 + 0.65 * n.vel));
                    if sings(module) && !n.word.is_empty() {
                        // the rows can be too thin to write inside
                        let (at, align, ink) = if high >= 13.0 { (rect.left_center() + vec2(3.0, 0.0), Align2::LEFT_CENTER, if n.vel > 0.35 { hue::pit() } else { hue::ink() }) } else { (rect.left_top() + vec2(2.0, 0.0), Align2::LEFT_BOTTOM, hue::ink()) };
                        ui.painter().with_clip_rect(field).text(at, align, n.word.as_str(), FontId::proportional(11.0), ink);
                    }
                    if self.chosen.contains(n) {
                        ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.5, hue::ink()), StrokeKind::Inside);
                    }
                }
                None if n.pitch < base => below += 1,
                None => above += 1,
            }
        }
        for (count, y, align, arrow) in [(above, field.top() + 2.0, Align2::RIGHT_TOP, "above"), (below, field.bottom() - 2.0, Align2::RIGHT_BOTTOM, "below")] {
            if count > 0 && !drums {
                text(ui, pos2(field.right() - 4.0, y), align, format!("{count} {arrow}"), 10.0, hue::lit());
            }
        }
        if let Some(step) = step {
            let x = field.left() + step % steps as f32 * wide;
            ui.painter().vline(x, field.y_range(), Stroke::new(1.5, hue::ink()));
        }

        self.velocities(ui, below_all.with_min_x(field.left()), id, clip, notes, wide, actions);

        // drawing: a click adds or removes, dragging to the right makes it longer,
        // and the other button changes how hard it is played
        let r = ui.interact(field, Id::unique(("field", id)), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, format!("{id} notes")));
        let Some(pos) = r.interact_pointer_pos().or(r.hover_pos()) else { return };
        let time = ((pos.x - field.left()) / wide).clamp(0.0, steps as f32 - 0.01);
        let grid = self.step();
        let i = (((field.bottom() - pos.y) / high).max(0.0) as usize).min(rows.len() - 1);
        let under = notes.iter().position(|n| n.step < clip.inside() && n.pitch == rows[i].0 && place(n, i).expand2(vec2(1.0, 0.5)).contains(pos));
        let label = format!("Notes of {id}");
        let pitch = if drums { rows[i].0 as i32 } else { base as i32 + ((field.bottom() - pos.y) / high).floor() as i32 };
        if self.select {
            let ctrl = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
                let what = match under {
                    Some(index) => {
                        let n = notes[index];
                        if ctrl {
                            if let Some(at) = self.chosen.iter().position(|c| *c == n) { self.chosen.remove(at); } else { self.chosen.push(n) }
                        } else if !self.chosen.contains(&n) {
                            self.chosen = vec![n];
                        }
                        let end = place(&n, i).right();
                        if !drums && pos.x > end - 6f32.min(n.len * wide * 0.3) { Hold::End } else { Hold::Move }
                    }
                    None => {
                        if !ctrl {
                            self.chosen.clear();
                        }
                        Hold::Box
                    }
                };
                self.held = Some(Held { old: notes.to_vec(), chosen: self.chosen.clone(), step: (pos.x - field.left()) / wide, pitch, what });
            } else if let Some(held) = self.held.as_ref().filter(|_| r.dragged()) {
                let by = (pos.x - field.left()) / wide - held.step;
                if held.what == Hold::Box {
                    let x = |s: f32| field.left() + s * wide;
                    let y = |p: i32| row(p.clamp(0, 127) as u8).map_or(pos.y, |i| field.bottom() - (i as f32 + 0.5) * high);
                    let area = Rect::from_two_pos(pos2(x(held.step), y(held.pitch)), pos);
                    ui.painter().rect(area, 0.0, hue::veil(12), Stroke::new(1.0, hue::ink()), StrokeKind::Inside);
                    let inside = notes.iter().filter(|n| n.step < clip.inside() && row(n.pitch).is_some_and(|i| place(n, i).intersects(area)));
                    self.chosen = held.chosen.iter().chain(inside.filter(|n| !held.chosen.contains(n))).copied().collect();
                } else {
                    let first = held.chosen.iter().map(|n| n.step).fold(f32::INFINITY, f32::min);
                    let by = if grid > 0.0 && !ui.input(|i| i.modifiers.alt) { (by / grid).round() * grid } else { by }.max(-first);
                    let up = if drums { let of = |p: i32| rows.iter().position(|r| r.0 as i32 == p).unwrap_or(0) as i32; of(pitch) - of(held.pitch) } else { pitch - held.pitch };
                    let mut new = held.old.clone();
                    let end = held.what == Hold::End;
                    let least = grid.max(0.125);
                    let chosen = put(&mut new, &held.chosen, clip.inside(), |n| {
                        if end {
                            return Note { len: (n.len + by).max(least), ..n };
                        }
                        let pitch = if drums { row(n.pitch).and_then(|i| rows.get((i as i32 + up).max(0) as usize)).map_or(n.pitch, |r| r.0) } else { (n.pitch as i32 + up).clamp(0, 127) as u8 };
                        Note { step: n.step + by, pitch, ..n }
                    });
                    if chosen != self.chosen {
                        if let (Some(a), Some(b)) = (chosen.first(), self.chosen.first()) && a.pitch != b.pitch {
                            actions.push(Action::Preview(id.clone(), a.pitch));
                        }
                        self.chosen = chosen;
                        actions.push(Action::Drag(label, vec![edit(new)]));
                    }
                }
            }
            if ui.input(|i| i.pointer.any_released()) {
                self.held = None;
            }
            if let Some(p) = r.hover_pos() && under.is_some_and(|k| p.x > place(&notes[k], i).right() - 6f32.min(notes[k].len * wide * 0.3)) && !drums {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            return;
        }
        if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            if let Some(index) = under {
                self.pencil = Some(Pencil { module: id.clone(), clip: clip.clip, index, old: true, moved: false });
            } else {
                let mut new = notes.to_vec();
                let note = Note { step: if grid > 0.0 { (time / grid).floor() * grid } else { time }, pitch: rows[i].0, len: if grid > 0.0 { grid } else { 1.0 }, vel: 0.8, word: Default::default(), hand: None };
                // where it will be once they are in order
                let index = new.iter().filter(|n| (n.step, n.pitch) < (note.step, note.pitch)).count();
                new.insert(index, note);
                self.pencil = Some(Pencil { module: id.clone(), clip: clip.clip, index, old: false, moved: false });
                actions.push(Action::Drag(label, vec![edit(new)]));
                actions.push(Action::Preview(id.clone(), note.pitch));
            }
        } else if let Some(pencil) = self.pencil.as_mut().filter(|p| p.module == *id && p.clip == clip.clip) {
            if r.dragged() && !drums {
                if let Some(note) = notes.get(pencil.index) {
                    let len = if grid > 0.0 { ((time - note.step) / grid).ceil().max(1.0) * grid } else { (time - note.step).max(0.05) };
                    pencil.moved |= r.total_drag_delta().is_some_and(|d| d.x.abs() > wide * 0.5);
                    if pencil.moved && len != note.len {
                        let mut new = notes.to_vec();
                        new[pencil.index].len = len;
                        actions.push(Action::Drag(label, vec![edit(new)]));
                    }
                }
            } else if r.clicked() && pencil.old && !pencil.moved && pencil.index < notes.len() {
                let mut new = notes.to_vec();
                new.remove(pencil.index);
                actions.push(Action::Edit(label, vec![edit(new)]));
            }
            if ui.input(|i| i.pointer.any_released()) {
                self.pencil = None;
            }
        } else if r.secondary_clicked()
            && let Some(index) = under
        {
            let mut new = notes.to_vec();
            let vel = &mut new[index].vel;
            *vel = if *vel > 0.9 { 0.4 } else if *vel > 0.6 { 1.0 } else { 0.75 };
            actions.push(Action::Edit(format!("Velocity in {id}"), vec![edit(new)]));
        }
    }
    /// The words of the clip in a line. They go to their notes when it is left.
    #[allow(clippy::too_many_arguments)]
    fn lyrics(&mut self, ui: &mut Ui, area: Rect, project: &Project, id: &str, clip: &Clip, notes: &[Note], actions: &mut Vec<Action>) {
        // it stays in view when the clip is longer than the window
        let area = area.intersect(ui.clip_rect().with_min_y(area.top()).with_max_y(area.bottom()));
        text(ui, area.left_center() + vec2(2.0, 0.0), Align2::LEFT_CENTER, "Words", 10.0, hue::dim());
        let field = Rect::from_min_max(pos2(area.left() + 56.0, area.top() + 2.0), pos2(area.right() - 4.0, area.bottom() - 3.0));
        let now = said(notes);
        let mut writing = match self.words.take() {
            Some((a, b, words)) if a == id && b == clip.clip => words,
            _ => now.clone(),
        };
        // the last syllables would be lost without a word
        let spare = if writing.trim().is_empty() { 0 } else { project.spare_syllables(id, clip.clip, &writing).unwrap_or(0) };
        let field = field.with_max_x(field.right() - if spare == 0 { 0.0 } else { 190.0 });
        if spare != 0 {
            let many = |n: i32, what: &str| if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") };
            let says = if spare > 0 { format!("{} without a note", many(spare, "syllable")) } else { format!("{} without a word", many(-spare, "note")) };
            ui.put(Rect::from_min_max(pos2(field.right() + 8.0, area.top()), area.max), Label::new(RichText::new(says).size(11.0).color(if spare > 0 { hue::red() } else { hue::dim() })));
        }
        let r = ui.put(field, TextEdit::singleline(&mut writing).id(Id::unique(("words", id, clip.clip))).hint_text("What it sings: a syllable for each note. - holds the last one, ~ joins two words").font(FontId::proportional(12.0)));
        r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, format!("{id} words")));
        if r.has_focus() {
            self.words = Some((id.into(), clip.clip, writing));
        } else if r.lost_focus() && writing != now && !ui.input(|i| i.key_pressed(Key::Escape)) {
            actions.push(Action::Edit(format!("Words of {id}"), vec![Op::Sing { id: id.into(), clip: clip.clip, text: writing }]));
        }
    }

    /// A bar for each note, to draw how hard they are played.
    #[allow(clippy::too_many_arguments)]
    fn velocities(&mut self, ui: &mut Ui, area: Rect, id: &str, clip: &Clip, notes: &[Note], wide: f32, actions: &mut Vec<Action>) {
        let area = area.shrink2(vec2(0.0, 3.0));
        ui.painter().rect_filled(area, 0.0, hue::gray(24));
        text(ui, area.left_center() - vec2(6.0, 0.0), Align2::RIGHT_CENTER, "Velocity", 9.5, hue::dim());
        let x = |n: &Note| area.left() + n.step * wide;
        let r = ui.interact(area, Id::unique(("velocities", id)), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, format!("{id} velocities")));
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged() || r.clicked()) {
            let from = if r.drag_started() { ui.input(|i| i.pointer.press_origin()).unwrap_or(p) } else { p - r.drag_delta() };
            let (a, b) = if from.x < p.x { (from, p) } else { (p, from) };
            let mut new = notes.to_vec();
            let mut same = true;
            for n in &mut new {
                let at = x(n);
                // only of those chosen, if there are
                if at < a.x - 5.0 || at > b.x + 5.0 || !(self.chosen.is_empty() || self.chosen.contains(n)) {
                    continue;
                }
                let k = if b.x - a.x > 1.0 { ((at - a.x) / (b.x - a.x)).clamp(0.0, 1.0) } else { 1.0 };
                let vel = ((area.bottom() - (a.y + (b.y - a.y) * k)) / area.height()).clamp(0.02, 1.0);
                if let Some(c) = self.chosen.iter_mut().find(|c| *c == n) {
                    c.vel = vel;
                }
                n.vel = vel;
                same = false;
            }
            if !same {
                actions.push(Action::Drag(format!("Velocity in {id}"), vec![with_notes(id, clip.clip, new)]));
            }
        }
        for n in notes.iter().filter(|n| n.step < clip.inside()) {
            let top = area.bottom() - n.vel * area.height();
            let lit = self.chosen.contains(n);
            let color = if lit { hue::ink() } else { shade(hue::lit(), 0.35 + 0.65 * n.vel) };
            ui.painter().vline(x(n) + 1.5, top..=area.bottom(), Stroke::new(2.0, color));
            ui.painter().circle_filled(pos2(x(n) + 1.5, top), 3.0, color);
        }
    }
}

/// Changes those that are chosen and leaves out what they fall on. Returns how
/// they are now, inside of the clip.
fn put(notes: &mut Vec<Note>, chosen: &[Note], inside: f32, turn: impl Fn(Note) -> Note) -> Vec<Note> {
    let new: Vec<Note> = chosen.iter().map(|n| turn(*n)).map(|n| Note { step: n.step.clamp(0.0, (inside - 0.05).max(0.0)), ..n }).collect();
    notes.retain(|n| !chosen.contains(n) && !new.iter().any(|m| (m.step - n.step).abs() < 0.01 && m.pitch == n.pitch));
    notes.extend(&new);
    new
}

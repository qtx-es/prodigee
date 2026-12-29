//! The notes of a recording: they are dragged to another pitch or another
//! moment, by their ends they last more, and all of them can go to a scale or
//! to the grid at once.

use crate::hue;
use crate::keys::{self, Do};
use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::melody::{HOP, Kind, Melody, Piece, Shape, Time, put, to_grid, tune};
use prodigee_core::modules::player::chords::{MASKS, SCALES};
use prodigee_core::project::{Clip, Module, Project, Sound};
use prodigee_core::take::{PEAK, Take, Takes};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

const GRIDS: [(&str, f32); 6] = [("1/4", 4.0), ("1/8", 2.0), ("1/8T", 4.0 / 3.0), ("1/16", 1.0), ("1/32", 0.5), ("Free", 0.0)];
const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const KEYS: f32 = 44.0;
/// The least that a semitone takes.
const ROW: f32 = 11.0;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Body,
    Start,
    End,
}

/// What the mouse has: how all of them were when it took one.
struct Held {
    old: Vec<Piece>,
    i: usize,
    part: Part,
    from: Pos2,
    /// Up and down, or to the sides: what it does first.
    upright: Option<bool>,
}

pub struct Tuner {
    /// The take that was listened to, and what was heard.
    heard: Option<(Arc<Take>, Arc<Melody>)>,
    listening: Option<(Arc<Take>, Receiver<Melody>)>,
    /// What was asked for and does not sound yet.
    asked: Option<(String, u32, Shape)>,
    now: Vec<Piece>,
    chosen: Vec<usize>,
    held: Option<Held>,
    corner: Option<Pos2>,
    /// Said by the person, and not by what was heard.
    kind: Option<Kind>,
    grid: usize,
    zoom: f32,
    root: u8,
    scale: usize,
    much: f32,
    /// Something of the notes that is being changed with the mouse.
    turning: Option<(&'static str, f32)>,
    /// The clip that is open.
    of: Option<(String, u32)>,
}

impl Default for Tuner {
    fn default() -> Self {
        Tuner { heard: None, listening: None, asked: None, now: Vec::new(), chosen: Vec::new(), held: None, corner: None, kind: None, grid: 3, zoom: 14.0, root: 0, scale: 14, much: 1.0, turning: None, of: None }
    }
}

impl Tuner {
    /// The keys are for its notes, and not for the clip.
    pub fn selecting(&self) -> bool {
        !self.chosen.is_empty()
    }

    /// What the program made, or could not make, is no longer waited for.
    pub fn done(&mut self) {
        self.asked = None;
    }

    /// Listens to the take, in another thread, if it was not done yet.
    fn melody(&mut self, ctx: &Context, take: &Arc<Take>) -> Option<Arc<Melody>> {
        if let Some((_, melody)) = self.heard.as_ref().filter(|h| Arc::ptr_eq(&h.0, take)) {
            return Some(melody.clone());
        }
        if self.listening.as_ref().is_none_or(|l| !Arc::ptr_eq(&l.0, take)) {
            let (sender, receiver) = channel();
            let (sound, ctx) = (take.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = sender.send(Melody::of(&sound));
                ctx.request_repaint();
            });
            self.listening = Some((take.clone(), receiver));
        }
        let melody = Arc::new(self.listening.as_ref()?.1.try_recv().ok()?);
        self.listening = None;
        self.heard = Some((take.clone(), melody.clone()));
        Some(melody)
    }

    /// `step`: where the song is inside of the clip.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut Ui, project: &Project, module: &Module, clip: &Clip, sound: &Sound, takes: &Takes, step: Option<f32>, actions: &mut Vec<Action>) {
        let id = &module.id;
        let me = (id.clone(), clip.clip);
        if self.of.as_ref() != Some(&me) {
            (self.of, self.asked, self.held, self.kind) = (Some(me), None, None, None);
            self.turning = None;
            self.chosen.clear();
        }
        let source = sound.shape.as_ref().map_or(&sound.take, |s| &s.take);
        let Some(take) = takes.get(source) else {
            let area = ui.available_rect_before_wrap();
            ui.allocate_rect(area, Sense::hover());
            text(ui, area.center(), Align2::CENTER_CENTER, "Its sound is not in the song", 13.0, hue::dim());
            return;
        };
        let Some(melody) = self.melody(ui.ctx(), take) else {
            // the panel keeps the size that it had
            let area = ui.available_rect_before_wrap();
            ui.allocate_rect(area, Sense::hover());
            ui.scope_builder(UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Min)), |ui| {
                ui.spinner();
                ui.label(RichText::new("Listening to its notes…").color(hue::dim()));
            });
            return;
        };
        let shape = self.asked.as_ref().filter(|a| a.0 == *id && a.1 == clip.clip).map(|a| &a.2).or(sound.shape.as_deref()).cloned();
        let kind = self.kind.or(shape.as_ref().map(|s| s.kind())).unwrap_or_else(|| melody.kind());
        let (hits, several) = (kind == Kind::Hits, kind == Kind::Several);
        if self.held.is_none() && self.turning.is_none() {
            self.now = melody.pieces(shape.as_ref(), kind);
        }
        self.chosen.retain(|i| *i < self.now.len());
        let time = Time { project, start: clip.start, offset: sound.offset };
        let long = take.seconds();
        let (first, last) = (sound.offset, time.second(clip.inside()));
        // those that are heard in this clip
        let here: Vec<usize> = (0..self.now.len()).filter(|i| self.now[*i].end > first + 0.002 && self.now[*i].start < last - 0.002).collect();
        let before = self.now.clone();
        let mut commit = None;
        self.bar(ui, project, module, clip, &melody, &here, kind, &time, long, &mut commit, actions);
        self.keys(ui, &here, hits, &mut commit);

        ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            // a little more than what is sung
            let pitches = || here.iter().filter_map(|i| melody.sounds(&before[*i]));
            let (low, high) = (pitches().fold(f32::INFINITY, f32::min), pitches().fold(0.0, f32::max));
            let (low, high) = if low <= high { (low.round() - 3.0, high.round() + 4.0) } else { (57.0, 71.0) };
            let more = (14.0 - (high - low)).max(0.0) / 2.0;
            let (low, high) = ((low - more).floor(), (high + more).ceil());
            let rows = high - low;
            let size = vec2(KEYS + clip.inside() * self.zoom, if hits { 60.0 } else { rows * ROW }).max(ui.available_size());
            let (area, _) = ui.allocate_exact_size(size, Sense::hover());
            let (names, field) = area.split_left_right_at_x(area.left() + KEYS);
            let high_of = field.height() / rows;
            let y = |pitch: f32| field.bottom() - (pitch - low + 0.5) * high_of;
            let wide = field.width() / clip.inside();
            let x = |second: f32| field.left() + time.step(second) * wide;
            let second = |x: f32| time.second((x - field.left()) / wide);
            let painter = ui.painter().clone();
            painter.rect_filled(field, 0.0, hue::gray(30));
            if !hits {
                let inside = |key: i32| MASKS.get(self.scale).is_none_or(|m| m >> (key - self.root as i32).rem_euclid(12) & 1 == 1);
                for key in low as i32..=high as i32 {
                    let row = Rect::from_x_y_ranges(field.x_range(), y(key as f32 + 0.5)..=y(key as f32 - 0.5)).intersect(field);
                    let name = NAMES[key.rem_euclid(12) as usize];
                    painter.rect_filled(row, 0.0, hue::gray(if !inside(key) { 24 } else if name.len() > 1 { 31 } else { 37 }));
                    let key_rect = row.with_min_x(names.left()).with_max_x(names.right() - 2.0).shrink2(vec2(0.0, 0.5));
                    painter.rect_filled(key_rect, 1.0, hue::gray(if name.len() > 1 { 40 } else { 205 }));
                    text(ui, key_rect.right_center() - vec2(3.0, 0.0), Align2::RIGHT_CENTER, format!("{name}{}", key.div_euclid(12) - 1), 8.0, if name.len() > 1 { hue::dim() } else { hue::pit() });
                }
            }
            let meter = project.bars().meter(clip.start as f64);
            let (beat, bar) = (meter.beat() as f32, meter.bar() as f32);
            for s in 0..=clip.inside().ceil() as u32 {
                let color = if s as f32 % bar == 0.0 { 100 } else if s as f32 % beat == 0.0 { 66 } else { 42 };
                if wide > 5.0 || (s as f32 % beat) == 0.0 {
                    painter.vline(field.left() + s as f32 * wide, field.y_range(), Stroke::new(1.0, hue::gray(color)));
                }
            }

            // what is empty chooses with a box
            let floor = ui.interact(field, Id::unique(("tune floor", id)), Sense::click_and_drag());
            floor.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, format!("{id} melody")));
            let modifiers = ui.input(|i| i.modifiers);
            if floor.clicked() {
                self.chosen.clear();
            }
            if floor.drag_started() {
                self.corner = ui.input(|i| i.pointer.press_origin());
            }

            let loudest = melody.loud.iter().copied().fold(1e-6, f32::max);
            for &i in &here {
                let p = self.now[i];
                let pitch = melody.sounds(&p);
                let (left, right) = (x(p.start), x(p.end).max(x(p.start) + 3.0));
                let rect = if hits { Rect::from_x_y_ranges(left..=right, field.y_range()).shrink2(vec2(0.5, 3.0)) } else {
                    let Some(pitch) = pitch else { continue };
                    Rect::from_x_y_ranges(left..=right, y(pitch) - high_of.min(22.0) * 0.5..=y(pitch) + high_of.min(22.0) * 0.5)
                };
                if !rect.is_finite() {
                    continue;
                }
                let picked = self.chosen.contains(&i);
                let body = ui.interact(rect.intersect(field), Id::unique(("tune", id, i)), Sense::click_and_drag());
                body.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} sung {}", i + 1)));
                let side = (rect.width() * 0.25).min(6.0);
                let part_at = |x: f32| if x < rect.left() + side { Part::Start } else if x > rect.right() - side { Part::End } else { Part::Body };
                let over = body.hover_pos().map(|p| part_at(p.x));
                if let Some(over) = over {
                    ui.ctx().set_cursor_icon(if over == Part::Body { CursorIcon::Grab } else { CursorIcon::ResizeHorizontal });
                }
                let base = clip.color.map_or(crate::sequencer::color_of(module), crate::sequencer::paint).lerp_to_gamma(hue::bright(), 0.15);
                let color = if picked { hue::lit() } else if p.changed() { base.lerp_to_gamma(hue::bright(), 0.25) } else { base };
                if p.changed() && !hits && let Some(was) = melody.was(&p) {
                    let old = Rect::from_x_y_ranges(x(p.from)..=x(p.to), y(was) - 3.0..=y(was) + 3.0).intersect(field);
                    painter.rect_stroke(old, 2.0, Stroke::new(1.0, hue::veil(45)), StrokeKind::Inside);
                }
                painter.rect(rect.intersect(field), 3.0, color.gamma_multiply(if body.hovered() || picked { 0.55 } else { 0.38 }), Stroke::new(1.0, color), StrokeKind::Inside);
                let was = |x: f32| p.from + (second(x) - p.start) * (p.to - p.from) / (p.end - p.start).max(1e-4);
                let mut at = rect.left().max(field.left());
                let mut line = Vec::new();
                while at < rect.right().min(field.right()) {
                    let t = was(at);
                    if hits {
                        let k = |t: f32| (t.max(0.0) * take.sr / PEAK as f32) as usize;
                        let top = take.peaks.get(k(t)..(k(was(at + 2.0)).max(k(t)) + 1).min(take.peaks.len())).map_or(0.0, |p| p.iter().fold(0f32, |m, x| m.max(*x)));
                        let tall = top.min(1.0).powf(0.7) * rect.height() * 0.46;
                        painter.vline(at, rect.center().y - tall..=rect.center().y + tall, Stroke::new(1.5, hue::veil(170)));
                    } else if several {
                        // what it has of the sound is not known apart: only how it goes
                        let k = (t as f64 / HOP).round() as usize;
                        let loud = (melody.loud.get(k).copied().unwrap_or(0.0) / loudest).powf(0.6) * rect.height() * 0.3;
                        painter.vline(at, rect.center().y - loud..=rect.center().y + loud, Stroke::new(2.0, color.gamma_multiply(0.5)));
                    } else {
                        let k = (t as f64 / HOP).round() as usize;
                        let loud = (melody.loud.get(k).copied().unwrap_or(0.0) / loudest).powf(0.6) * rect.height() * 0.45;
                        painter.vline(at, rect.center().y - loud..=rect.center().y + loud, Stroke::new(2.0, color.gamma_multiply(0.7)));
                        if let Some(raw) = melody.pitch.get(k).copied().filter(|p| *p > 0.0) && let Some(pitch) = pitch {
                            line.push(pos2(at, y(pitch + (raw + p.pitch - pitch) * (1.0 - p.flat))));
                        }
                    }
                    at += 2.0;
                }
                painter.with_clip_rect(field.intersect(ui.clip_rect())).add(eframe::egui::Shape::line(line, Stroke::new(1.5, hue::ink())));

                if body.clicked() {
                    if modifiers.command {
                        if picked { self.chosen.retain(|c| *c != i) } else { self.chosen.push(i) }
                    } else {
                        self.chosen = vec![i];
                    }
                }
                if body.double_clicked() && !hits {
                    let mut new = before.clone();
                    tune(&mut new, &melody, &[i], 0, 0xfff, 1.0);
                    commit = Some(new);
                }
                if body.drag_started() && let Some(from) = ui.input(|i| i.pointer.press_origin()) {
                    if !picked {
                        self.chosen = vec![i];
                    }
                    self.held = Some(Held { old: before.clone(), i, part: part_at(from.x), from, upright: None });
                }
                if body.secondary_clicked() && !picked {
                    self.chosen = vec![i];
                }
                let click = body.interact_pointer_pos().or(ui.input(|i| i.pointer.press_origin()));
                body.context_menu(|ui| {
                    let mut edit = |ui: &mut Ui, name: &str, about: &str, change: &mut dyn FnMut(&mut Vec<Piece>)| {
                        if ui.button(name).on_hover_text(about).clicked() {
                            let mut new = before.clone();
                            change(&mut new);
                            commit = Some(new);
                            ui.close();
                        }
                    };
                    let chosen = self.chosen.clone();
                    edit(ui, "As it was", "Where it was, with its own pitch", &mut |all| chosen.iter().for_each(|c| all[*c] = all[*c].first()));
                    if !hits {
                        edit(ui, "To the nearest note", "", &mut |all| tune(all, &melody, &chosen, 0, 0xfff, 1.0));
                    }
                    if kind == Kind::Voice {
                        edit(ui, "Straight", "Its pitch does not move", &mut |all| chosen.iter().for_each(|c| all[*c].flat = 1.0));
                        edit(ui, "Without its drift", "It keeps the vibrato", &mut |all| chosen.iter().for_each(|c| all[*c].drift = 1.0));
                        edit(ui, "Without its vibrato", "It keeps how it slides", &mut |all| chosen.iter().for_each(|c| all[*c].vibrato = -1.0));
                        edit(ui, "Its pitch as it was sung", "", &mut |all| chosen.iter().for_each(|c| (all[*c].flat, all[*c].drift, all[*c].vibrato) = (0.0, 0.0, 0.0)));
                    }
                    let silent = chosen.iter().all(|c| before.get(*c).is_some_and(|p| p.gain <= -60.0));
                    edit(ui, if silent { "It sounds again" } else { "Silence it" }, "", &mut |all| chosen.iter().for_each(|c| all[*c].gain = if silent { 0.0 } else { -60.0 }));
                    edit(ui, "Cut it in two here", "", &mut |all| {
                        let half = click.map_or((p.from + p.to) / 2.0, |c| was(c.x)).clamp(p.from + 0.02, (p.to - 0.02).max(p.from + 0.02));
                        let there = p.start + (half - p.from) * (p.end - p.start) / (p.to - p.from);
                        all[i] = Piece { to: half, end: there, ..p };
                        all.insert(i + 1, Piece { from: half, start: there, ..p });
                    });
                    if before.get(i + 1).is_some_and(|n| n.from - p.to < 0.1) {
                        edit(ui, "Join with the next", "", &mut |all| {
                            let next = all.remove(i + 1);
                            (all[i].to, all[i].end) = (next.to, next.end);
                        });
                    }
                });
                if !body.dragged() && self.held.is_none() {
                    let name = pitch.filter(|_| !hits).map_or(String::new(), |p| format!("{}  ", note_name(p)));
                    body.on_hover_text(format!("{name}{:.2} s. Drag it up or to a side, Shift is fine; its ends make it longer; double click, to the nearest note", p.end - p.start));
                }
            }

            // what the mouse has
            if let Some(held) = &mut self.held {
                let now = ui.input(|i| i.pointer.latest_pos()).unwrap_or(held.from);
                let by = now - held.from;
                if held.upright.is_none() && by.length() > 4.0 {
                    held.upright = Some(!hits && held.part == Part::Body && by.y.abs() > by.x.abs());
                }
                let mut new = held.old.clone();
                match held.upright {
                    Some(true) => {
                        // to the notes, and with Shift to anywhere
                        let is = melody.sounds(&held.old[held.i]).unwrap_or(60.0);
                        let raw = -by.y / high_of;
                        let up = if modifiers.shift { raw * 0.25 } else if raw.abs() < 0.3 { 0.0 } else { (is + raw).round() - is };
                        for c in &self.chosen {
                            new[*c].pitch = (held.old[*c].pitch + up).clamp(-24.0, 24.0);
                        }
                        painter.text(now + vec2(14.0, -8.0), Align2::LEFT_BOTTOM, format!("{}  {:+.2}", note_name(is + up), new[held.i].pitch), FontId::proportional(11.0), hue::ink());
                    }
                    Some(false) => {
                        let grid = GRIDS[self.grid].1;
                        let to = |old: f32| {
                            let step = time.step(old) + by.x / wide;
                            let free = grid == 0.0 || modifiers.shift;
                            time.second(if free { step } else { ((step + clip.start) / grid).round() * grid - clip.start })
                        };
                        let p = held.old[held.i];
                        match held.part {
                            Part::Start => put(&mut new, held.i, to(p.start), p.end, long, kind),
                            Part::End => put(&mut new, held.i, p.start, to(p.end), long, kind),
                            Part::Body => {
                                let mut order = self.chosen.clone();
                                order.sort_unstable();
                                let shift = to(p.start) - p.start;
                                // so that they do not find each other in the way
                                if shift > 0.0 {
                                    order.reverse();
                                }
                                for c in order {
                                    let q = held.old[c];
                                    put(&mut new, c, q.start + shift, q.end + shift, long, kind);
                                }
                            }
                        }
                    }
                    None => {}
                }
                if ui.input(|i| i.pointer.any_down()) {
                    self.now = new;
                } else {
                    if held.upright.is_some() && new != held.old {
                        commit = Some(new);
                    }
                    self.held = None;
                }
            }
            if let Some(corner) = self.corner {
                let to = ui.input(|i| i.pointer.latest_pos()).unwrap_or(corner);
                let frame = Rect::from_two_pos(corner, to);
                painter.rect(frame, 0.0, hue::veil(12), Stroke::new(1.0, hue::ink()), StrokeKind::Inside);
                self.chosen = here.iter().copied().filter(|i| {
                    let p = self.now[*i];
                    let tall = if hits { field.y_range() } else { melody.sounds(&p).map_or(Rangef::NOTHING, |k| Rangef::new(y(k) - 6.0, y(k) + 6.0)) };
                    frame.intersects(Rect::from_x_y_ranges(x(p.start)..=x(p.end), tall))
                }).collect();
                if !ui.input(|i| i.pointer.any_down()) {
                    self.corner = None;
                }
            }
            if here.is_empty() {
                text(ui, field.center(), Align2::CENTER_CENTER, if hits { "No hits are heard here" } else { "No notes are heard here: if it is a rhythm, choose Hits" }, 13.0, hue::dim());
            }
            if let Some(step) = step {
                painter.vline(field.left() + step * wide, field.y_range(), Stroke::new(1.5, hue::ink()));
            }
        });

        if let Some(pieces) = commit {
            self.now.clone_from(&pieces);
            let mut new = Shape::new(source.clone(), kind, pieces);
            new.tidy(long);
            self.asked = Some((id.clone(), clip.clip, new.clone()));
            actions.push(Action::Shape(id.clone(), clip.clip, new, melody));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bar(&mut self, ui: &mut Ui, project: &Project, module: &Module, clip: &Clip, melody: &Melody, here: &[usize], kind: Kind, time: &Time, long: f32, commit: &mut Option<Vec<Piece>>, actions: &mut Vec<Action>) {
        // all that is seen, if none is chosen
        let which: Vec<usize> = if self.chosen.is_empty() { here.to_vec() } else { self.chosen.clone() };
        ui.horizontal_wrapped(|ui| {
            let hits = kind == Kind::Hits;
            let kinds = [
                ("Voice", Kind::Voice, "One voice or one instrument: its notes change of pitch and of time"),
                ("Several", Kind::Several, "Several notes at once, as a piano or a guitar: each one moves alone"),
                ("Hits", Kind::Hits, "Drums, or what has no notes: only its time changes"),
            ];
            for (name, on, about) in kinds {
                if ui.selectable_label(kind == on, name).on_hover_text(about).clicked() && kind != on {
                    (self.kind, self.turning) = (Some(on), None);
                    self.chosen.clear();
                }
            }
            ui.separator();
            for (i, (name, _)) in GRIDS.iter().enumerate() {
                if ui.selectable_label(self.grid == i, *name).clicked() {
                    self.grid = i;
                }
            }
            let grid = GRIDS[self.grid].1;
            if ui.add_enabled(grid > 0.0 && !which.is_empty(), Button::new("To the grid")).on_hover_text("The start of each one, as far as Strength says").clicked() {
                let mut new = self.now.clone();
                to_grid(&mut new, &which, grid, self.much, kind, time, long);
                *commit = Some(new);
            }
            if !hits {
                ui.separator();
                ComboBox::from_id_salt("tune root").width(44.0).selected_text(NAMES[self.root as usize]).show_ui(ui, |ui| {
                    for (i, name) in NAMES.iter().enumerate() {
                        ui.selectable_value(&mut self.root, i as u8, *name);
                    }
                });
                ComboBox::from_id_salt("tune scale").width(116.0).height(360.0).selected_text(SCALES[self.scale]).show_ui(ui, |ui| {
                    for (i, name) in SCALES.iter().enumerate().take(MASKS.len()) {
                        ui.selectable_value(&mut self.scale, i, *name);
                    }
                });
                if ui.button("Which?").on_hover_text("Finds the scale that its notes have").clicked() {
                    let mut notes = [0.0; 12];
                    for i in &which {
                        if let Some(pitch) = melody.sounds(&self.now[*i]) {
                            notes[pitch.round().rem_euclid(12.0) as usize % 12] += (self.now[*i].end - self.now[*i].start) as f64;
                        }
                    }
                    if let Some(key) = prodigee_core::hearing::key(&notes, &[]) {
                        (self.root, self.scale) = (key.root, key.minor as usize);
                    }
                }
                if ui.add_enabled(!which.is_empty(), Button::new("In tune")).on_hover_text("Each one to the nearest note of the scale, as far as Strength says").clicked() {
                    let mut new = self.now.clone();
                    tune(&mut new, melody, &which, self.root, MASKS[self.scale], self.much);
                    *commit = Some(new);
                }
            }
            called(ui.add(DragValue::new(&mut self.much).range(0.0..=1.0).speed(0.01).max_decimals(2).prefix("Strength ")), "Strength");
            // of those that are chosen, or for all that is seen
            type Field = (&'static str, std::ops::RangeInclusive<f32>, f32, &'static str, fn(&mut Piece) -> &mut f32, &'static str);
            const FIELDS: [Field; 5] = [
                ("Straight", 0.0..=1.0, 0.01, "", |p| &mut p.flat, "How much of the vibrato and the slides is taken away"),
                ("Drift", 0.0..=1.0, 0.01, "", |p| &mut p.drift, "How much of its slow way up or down is taken away; the vibrato stays"),
                ("Vibrato", -1.0..=3.0, 0.01, "", |p| &mut p.vibrato, "-1 is none, 0 as it was sung and 1 twice as wide"),
                ("Throat", -12.0..=12.0, 0.05, " st", |p| &mut p.formant, "Who sings, smaller or bigger, with the same pitch"),
                ("Level", -60.0..=24.0, 0.1, " dB", |p| &mut p.gain, "-60 is silence"),
            ];
            for (name, range, speed, unit, field, about) in FIELDS {
                if name != "Level" && kind != Kind::Voice {
                    continue;
                }
                let mut value = which.first().map_or(0.0, |i| *field(&mut self.now[*i]));
                let r = called(ui.add_enabled(!which.is_empty(), DragValue::new(&mut value).range(range).speed(speed).max_decimals(2).prefix(format!("{name} ")).suffix(unit)), name).on_hover_text(about);
                if r.changed() {
                    // until it is let go it is only seen
                    self.turning = Some((name, value));
                    which.iter().for_each(|i| *field(&mut self.now[*i]) = value);
                }
                if (r.drag_stopped() || r.lost_focus()) && let Some((_, value)) = self.turning.take_if(|t| t.0 == name) {
                    let mut new = self.now.clone();
                    which.iter().for_each(|i| *field(&mut new[*i]) = value);
                    *commit = Some(new);
                }
            }
            if ui.add_enabled(self.now.iter().any(Piece::changed), Button::new("As it was")).on_hover_text("Those that are chosen, or all").clicked() {
                let mut new = self.now.clone();
                which.iter().for_each(|i| new[*i] = new[*i].first());
                *commit = Some(new);
            }
            if !hits && ui.add_enabled(!here.is_empty(), Button::new("To an instrument")).on_hover_text("Its notes, written in a new track that plays them").clicked() {
                let pieces: Vec<Piece> = here.iter().map(|i| self.now[*i]).collect();
                let notes = melody.written(&pieces, |t| time.step(t)).into_iter().filter(|n| n.step >= -0.5).map(|n| prodigee_core::project::Note { step: n.step.max(0.0), ..n }).collect::<Vec<_>>();
                let song = prodigee_core::smf::Song { tracks: vec![prodigee_core::smf::Part { name: format!("{} notes", module.title()), channel: 0, notes }], tempos: Vec::new(), meters: Vec::new(), markers: Vec::new() };
                let ops = project.ops_to_import(&song, clip.start);
                actions.push(Action::Edit(format!("Notes of {}", module.id), ops));
            }
            ui.separator();
            if ui.button("−").on_hover_text("Zoom out").clicked() {
                self.zoom = (self.zoom / 1.4).max(2.0);
            }
            if ui.button("+").on_hover_text("Zoom in").clicked() {
                self.zoom = (self.zoom * 1.4).min(200.0);
            }
            if self.asked.is_some() {
                ui.spinner();
            }
        });
    }

    fn keys(&mut self, ui: &Ui, here: &[usize], hits: bool, commit: &mut Option<Vec<Piece>>) {
        if ui.ctx().text_edit_focused() {
            return;
        }
        if keys::hit(ui.ctx(), Do::All) {
            self.chosen = here.to_vec();
        }
        if self.chosen.is_empty() {
            return;
        }
        let mut new = self.now.clone();
        if keys::hit(ui.ctx(), Do::Remove) {
            self.chosen.iter().for_each(|i| new[*i] = new[*i].first());
        } else if !hits {
            let press = |m, k| ui.input_mut(|i| i.consume_key(m, k)) as i32 as f32;
            // a tenth of a semitone with Shift
            let up = (press(Modifiers::SHIFT, Key::ArrowUp) - press(Modifiers::SHIFT, Key::ArrowDown)) * 0.1 + press(Modifiers::NONE, Key::ArrowUp) - press(Modifiers::NONE, Key::ArrowDown);
            self.chosen.iter().for_each(|i| new[*i].pitch = (new[*i].pitch + up).clamp(-24.0, 24.0));
        }
        if new != self.now {
            *commit = Some(new);
        }
    }
}

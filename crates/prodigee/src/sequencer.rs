//! The sequencer of the song: a track for each instrument, with its clips. A
//! double click on a clip of notes opens it to edit them.

use crate::grid::{self, Grids, change};
use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::catalog::{Scale, Track};
use prodigee_core::live::Controller;
use prodigee_core::ops::Op;
use prodigee_core::project::{Clip, Content, Module, Project, Sound};
use prodigee_core::take::{PEAK, Take, Takes};
use serde::{Deserialize, Serialize};

const NAMES: f32 = 176.0;
const ROW: f32 = 46.0;
const RULER: f32 = 24.0;
const SNAPS: [(&str, f32); 5] = [("Bar", 16.0), ("1/4", 4.0), ("1/8", 2.0), ("1/16", 1.0), ("Free", 0.0)];

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Whole,
    Start,
    End,
}

/// A clip being moved, as it was at the beginning.
struct Grab {
    id: String,
    clip: Clip,
    part: Part,
    from: f32,
}

pub struct Sequencer {
    /// Points per step, and the step at the left.
    zoom: f32,
    left: f32,
    snap: usize,
    follow: bool,
    pub selected: Option<(String, u32)>,
    /// The track that was touched last: there the keyboard plays and what is copied goes.
    pub chosen: Option<String>,
    copied: Option<Copied>,
    editing: Option<(String, u32)>,
    grab: Option<Grab>,
    grids: Grids,
}

impl Default for Sequencer {
    fn default() -> Self {
        Sequencer { zoom: 2.6, left: 0.0, snap: 1, follow: true, selected: None, chosen: None, copied: None, editing: None, grab: None, grids: Grids::default() }
    }
}

/// A clip in the clipboard, as text: so it can go to another window.
#[derive(Clone, Serialize, Deserialize)]
struct Copied {
    prodigee_track: String,
    clip: Clip,
}

/// What the sequencer asks of the transport.
pub enum Ask {
    Seek(f32),
}

fn moved(id: &str, n: u32, new_start: Option<f32>, new_len: Option<f32>, sound: Option<Sound>) -> Op {
    let mut op = change(id, n);
    if let Op::Clip { start, len, audio, .. } = &mut op {
        (*start, *len, *audio) = (new_start, new_len, sound);
    }
    op
}

/// The copy goes right after it.
fn duplicate(module: &Module, clip: &Clip) -> Action {
    Action::Edit(format!("Duplicate in {}", module.id), vec![Op::CopyClip { id: module.id.clone(), clip: clip.clip, new: module.free_clip(), start: clip.end() }])
}

impl Sequencer {
    fn snapped(&self, step: f32) -> f32 {
        let grid = SNAPS[self.snap].1;
        if grid > 0.0 { (step / grid).round() * grid } else { step }.max(0.0)
    }

    /// The track of notes that was chosen, or the first one.
    pub fn track<'a>(&self, project: &'a Project) -> Option<&'a Module> {
        let notes = |m: &&Module| m.spec().track == Track::Notes;
        match self.chosen.as_ref().and_then(|id| project.module(id)) {
            Some(module) => Some(module).filter(notes),
            None => project.modules.iter().find(notes),
        }
    }

    fn copy(&mut self, ui: &Ui, id: &str, clip: &Clip) {
        let copied = Copied { prodigee_track: id.into(), clip: clip.clone() };
        ui.ctx().copy_text(serde_json::to_string(&copied).expect("a clip is always valid JSON"));
        self.copied = Some(copied);
    }

    /// In the chosen track if it can have it, or else in the one it came from.
    /// With a clip open, its notes are added to those that there are.
    fn paste(&mut self, copied: &Copied, start: f32, project: &Project, actions: &mut Vec<Action>) -> Option<Ask> {
        let Clip { len, cycle, content, .. } = &copied.clip;
        let open = self.editing.as_ref().and_then(|(id, n)| Some((id, project.module(id)?.clip(*n)?)));
        if let (Some((id, clip)), Content::Notes(new)) = (open, content) {
            let Content::Notes(old) = &clip.content else { return None };
            let mut all = old.clone();
            all.extend(new.iter().filter(|n| n.step < clip.inside() && !old.iter().any(|o| (o.step, o.pitch) == (n.step, n.pitch))));
            let mut op = change(id, clip.clip);
            if let Op::Clip { notes, .. } = &mut op {
                *notes = Some(all);
            }
            actions.push(Action::Edit(format!("Paste notes in {id}"), vec![op]));
            return None;
        }
        let wanted = if matches!(content, Content::Notes(_)) { Track::Notes } else { Track::Audio };
        let places = [self.chosen.as_ref(), Some(&copied.prodigee_track)];
        let module = places.into_iter().flatten().filter_map(|id| project.module(id)).find(|m| m.spec().track == wanted);
        let module = module.or_else(|| project.modules.iter().find(|m| m.spec().track == wanted))?;
        let (notes, audio) = match content.clone() {
            Content::Notes(notes) => (Some(notes), None),
            Content::Audio(sound) => (None, Some(sound)),
        };
        let (id, n) = (module.id.clone(), module.free_clip());
        let op = Op::Clip { id: id.clone(), clip: n, start: Some(start), len: Some(*len), cycle: *cycle, notes, audio };
        actions.push(Action::Edit(format!("Paste in {id}"), vec![op]));
        self.chosen = Some(id.clone());
        self.selected = Some((id, n));
        // so that the next one goes after it
        Some(Ask::Seek(start + len))
    }

    /// The keys of the clip that is chosen.
    pub fn keys(&mut self, ui: &Ui, project: &Project, controller: &Controller, actions: &mut Vec<Action>) -> Option<Ask> {
        if ui.ctx().text_edit_focused() {
            return None;
        }
        let (mut copy, mut cut, mut pasted) = (false, false, None);
        ui.input(|i| {
            for event in &i.events {
                match event {
                    Event::Copy => copy = true,
                    Event::Cut => cut = true,
                    Event::Paste(text) => pasted = serde_json::from_str::<Copied>(text).ok(),
                    _ => {}
                }
            }
        });
        if let Some(copied) = pasted {
            let ask = self.paste(&copied, self.snapped(controller.step()), project, actions);
            // while it plays, the song is not moved
            return ask.filter(|_| !controller.playing());
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.editing = None;
        }
        let (id, n) = self.selected.clone()?;
        let Some((module, clip)) = project.module(&id).and_then(|m| Some((m, m.clip(n)?))) else {
            self.selected = None;
            return None;
        };
        if copy || cut {
            self.copy(ui, &id, clip);
        }
        if cut {
            actions.push(Action::Edit(format!("Cut a clip of {id}"), vec![Op::RemoveClip { id, clip: n }]));
            return None;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace)) {
            actions.push(Action::Edit(format!("Remove a clip of {id}"), vec![Op::RemoveClip { id, clip: n }]));
        } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::D)) {
            self.selected = Some((id, module.free_clip()));
            actions.push(duplicate(module, clip));
        }
        None
    }

    pub fn show(&mut self, ui: &mut Ui, project: &Project, takes: &Takes, controller: &Controller, actions: &mut Vec<Action>) -> Option<Ask> {
        let asked = self.keys(ui, project, controller, actions);
        let open = self.editing.clone().and_then(|(id, n)| {
            let module = project.module(&id)?;
            let clip = module.clip(n)?;
            match &clip.content {
                Content::Notes(notes) => Some((module, clip, notes)),
                Content::Audio(_) => None,
            }
        });
        if open.is_none() {
            self.editing = None;
        }
        ui.horizontal(|ui| {
            if let Some((module, clip, _)) = open {
                if ui.button("Back to the song").on_hover_text("Esc").clicked() {
                    self.editing = None;
                }
                ui.label(RichText::new(format!("{}, clip {}", module.id, clip.clip)).color(INK));
                ui.label(RichText::new("click: add or remove · drag: length · right click: velocity").color(DIM).size(11.0));
            } else {
                ui.label(RichText::new("Snap").color(DIM));
                for (i, (name, _)) in SNAPS.iter().enumerate() {
                    if ui.selectable_label(self.snap == i, *name).clicked() {
                        self.snap = i;
                    }
                }
                ui.separator();
                if ui.button("−").on_hover_text("Zoom out (Ctrl and wheel)").clicked() {
                    self.zoom = (self.zoom / 1.4).max(0.3);
                }
                if ui.button("+").on_hover_text("Zoom in (Ctrl and wheel)").clicked() {
                    self.zoom = (self.zoom * 1.4).min(40.0);
                }
                ui.checkbox(&mut self.follow, "Follow");
                let mut swing = project.swing;
                if ui.add(DragValue::new(&mut swing).range(0.0..=1.0).speed(0.005).max_decimals(2).prefix("Swing ")).changed() {
                    actions.push(Action::Drag("Swing".into(), vec![Op::Swing { amount: swing }]));
                }
            }
        });
        if let Some((module, clip, notes)) = open {
            let now = controller.step() - clip.start;
            let step = (controller.playing() && now >= 0.0 && now < clip.len).then(|| now % clip.inside());
            ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                let size = grid::min_size(module, clip).max(ui.available_size());
                let (area, _) = ui.allocate_exact_size(size, Sense::hover());
                self.grids.show(ui, area, module, clip, notes, step, actions);
            });
            return asked;
        }
        self.song(ui, project, takes, controller, actions).or(asked)
    }

    fn song(&mut self, ui: &mut Ui, project: &Project, takes: &Takes, controller: &Controller, actions: &mut Vec<Action>) -> Option<Ask> {
        let mut ask = None;
        let all = ui.available_rect_before_wrap();
        // the panel keeps the size that it is given
        ui.allocate_rect(all, Sense::hover());
        let lanes = all.with_min_x(all.left() + NAMES);
        let wide = lanes.width() / self.zoom;
        let end = (project.end().max(controller.step()) + 64.0).max(wide);

        // wheel and zoom
        if ui.rect_contains_pointer(lanes) {
            let (scroll, zoom, shift) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.shift));
            if zoom != 1.0
                && let Some(p) = ui.input(|i| i.pointer.hover_pos())
            {
                let at = (p.x - lanes.left()) / self.zoom;
                let new = (self.zoom * zoom).clamp(0.3, 40.0);
                self.left += at - at * self.zoom / new;
                self.zoom = new;
            }
            self.left -= (scroll.x + if shift { scroll.y } else { 0.0 }) / self.zoom;
        }
        if self.follow && controller.playing() && self.grab.is_none() {
            let at = controller.step() - self.left;
            if at < 0.0 || at > wide * 0.95 {
                self.left = controller.step() - wide * 0.05;
            }
        }
        self.left = self.left.clamp(0.0, (end - wide).max(0.0));
        let (zoom, left) = (self.zoom, self.left);
        let x_of = move |step: f32| lanes.left() + (step - left) * zoom;
        let step_at = move |x: f32| left + (x - lanes.left()) / zoom;

        // the ruler: a click goes there, and the band above is the loop
        let ruler = Rect::from_min_size(lanes.min, vec2(lanes.width(), RULER));
        let r = ui.interact(ruler, Id::unique("ruler"), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "ruler"));
        let painter = ui.painter().with_clip_rect(ruler);
        painter.rect_filled(ruler, 0.0, Color32::from_gray(38));
        let every = [16.0, 32.0, 64.0, 128.0, 256.0, 512.0].into_iter().find(|b| b * zoom > 34.0).unwrap_or(1024.0);
        let first = (left / every).floor() * every;
        let marks = || (0..).map(move |i| first + i as f32 * every).take_while(move |s| *s < left + wide);
        let looping = project.looping;
        let band = Rect::from_x_y_ranges(x_of(looping.start)..=x_of(looping.end), ruler.top()..=ruler.top() + 8.0);
        painter.rect_filled(band, 2.0, if looping.on { shade(LIT, 0.8) } else { Color32::from_gray(80) });
        for s in marks() {
            painter.vline(x_of(s), ruler.y_range(), Stroke::new(1.0, Color32::from_gray(90)));
            painter.text(pos2(x_of(s) + 3.0, ruler.bottom() - 2.0), Align2::LEFT_BOTTOM, (s / 16.0) as u32 + 1, FontId::proportional(10.0), DIM);
        }
        let mut on_handle = false;
        for (name, at) in [("loop start", looping.start), ("loop end", looping.end)] {
            let handle = Rect::from_center_size(pos2(x_of(at), ruler.top() + 5.0), vec2(10.0, 11.0));
            if !ruler.contains(handle.center()) {
                continue;
            }
            let h = ui.interact(handle, Id::unique(name), Sense::drag());
            h.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            painter.rect_filled(handle, 2.0, if h.hovered() || h.dragged() { LIT } else { INK });
            on_handle |= h.hovered() || h.dragged();
            if h.dragged()
                && let Some(p) = h.interact_pointer_pos()
            {
                let to = self.snapped(step_at(p.x));
                let (start, end) = if name == "loop start" { (to.min(looping.end - 1.0), looping.end) } else { (looping.start, to.max(looping.start + 1.0)) };
                actions.push(Action::Drag("Loop".into(), vec![Op::Loop { on: looping.on, start, end }]));
            }
        }
        if (r.clicked() || r.dragged()) && !on_handle
            && let Some(p) = r.interact_pointer_pos()
        {
            ask = Some(Ask::Seek(self.snapped(step_at(p.x))));
        }

        let bar = Rect::from_min_max(pos2(lanes.left(), all.bottom() - 9.0), all.max);
        let body = Rect::from_min_max(pos2(all.left(), ruler.bottom()), pos2(all.right(), bar.top() - 1.0));
        ui.scope_builder(UiBuilder::new().max_rect(body).id_salt("tracks"), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let tracks: Vec<&Module> = project.modules.iter().filter(|m| m.spec().track != Track::None).collect();
                let tall = (tracks.len() as f32 * ROW).max(ui.available_height());
                let (space, _) = ui.allocate_exact_size(vec2(all.width(), tall), Sense::hover());
                if tracks.is_empty() {
                    text(ui, space.center(), Align2::CENTER_CENTER, "Add an instrument or an audio track and it will have its track here", 13.0, DIM);
                }
                for (i, module) in tracks.into_iter().enumerate() {
                    let row = Rect::from_min_size(space.min + vec2(0.0, i as f32 * ROW), vec2(all.width(), ROW - 2.0));
                    let head = row.with_max_x(row.left() + NAMES - 2.0);
                    let r = ui.interact(head, Id::unique(("head", &module.id)), Sense::click());
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("track {}", module.id)));
                    if r.clicked() {
                        self.chosen = Some(module.id.clone());
                    }
                    if module.spec().track == Track::Notes {
                        r.context_menu(|ui| {
                            if ui.button("Turn it into audio").on_hover_text("What it plays, before the desk, in a new audio track").clicked() {
                                actions.push(Action::Bounce(module.id.clone()));
                            }
                        });
                    }
                    let chosen = self.chosen.as_ref() == Some(&module.id);
                    name(ui, head, project, module, chosen, controller, actions);
                    let lane = row.with_min_x(lanes.left());
                    let painter = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
                    painter.rect_filled(lane, 0.0, Color32::from_gray(28));
                    for s in marks() {
                        painter.vline(x_of(s), lane.y_range(), Stroke::new(1.0, Color32::from_gray(48)));
                    }
                    let mut inner = ui.new_child(UiBuilder::new().max_rect(lane).id_salt(("lane", &module.id)));
                    inner.set_clip_rect(lane.intersect(ui.clip_rect()));
                    self.lane(&mut inner, lane, project, module, takes, controller, &x_of, &step_at, actions);
                }
                let x = x_of(controller.step());
                if lanes.x_range().contains(x) {
                    ui.painter().vline(x, body.y_range(), Stroke::new(1.5, INK));
                }
            });
        });
        let x = x_of(controller.step());
        painter.add(Shape::convex_polygon(vec![pos2(x - 5.0, ruler.bottom() - 7.0), pos2(x + 5.0, ruler.bottom() - 7.0), pos2(x, ruler.bottom())], INK, Stroke::NONE));

        // to move along the song
        ui.painter().rect_filled(bar, 3.0, Color32::from_gray(26));
        let thumb = Rect::from_x_y_ranges(bar.left() + left / end * bar.width()..=bar.left() + ((left + wide) / end).min(1.0) * bar.width(), bar.y_range());
        let r = ui.interact(bar, Id::unique("song scroll"), Sense::drag());
        ui.painter().rect_filled(thumb, 3.0, Color32::from_gray(if r.hovered() || r.dragged() { 110 } else { 74 }));
        if r.dragged() {
            self.left += r.drag_delta().x / bar.width() * end;
            self.follow = false;
        }
        ask
    }

    #[allow(clippy::too_many_arguments)]
    fn lane(
        &mut self,
        ui: &mut Ui,
        lane: Rect,
        project: &Project,
        module: &Module,
        takes: &Takes,
        controller: &Controller,
        x_of: &dyn Fn(f32) -> f32,
        step_at: &dyn Fn(f32) -> f32,
        actions: &mut Vec<Action>,
    ) {
        let id = &module.id;
        let spec = module.spec();
        let step_seconds = 15.0 / project.tempo;
        let back = ui.interact(lane, Id::unique(("lane", id)), Sense::click());
        back.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, format!("{id} track")));
        if back.clicked() || back.secondary_clicked() {
            self.selected = None;
            self.chosen = Some(id.clone());
        }
        // where the button was pressed, and not where the menu is
        let spot = Id::unique(("paste", id));
        if back.secondary_clicked()
            && let Some(p) = back.interact_pointer_pos()
        {
            ui.data_mut(|d| d.insert_temp(spot, self.snapped(step_at(p.x))));
        }
        back.context_menu(|ui| {
            if ui.add_enabled(self.copied.is_some(), Button::new("Paste here")).clicked()
                && let (Some(copied), Some(start)) = (self.copied.clone(), ui.data(|d| d.get_temp(spot)))
            {
                self.paste(&copied, start, project, actions);
            }
        });
        if back.double_clicked()
            && spec.track == Track::Notes
            && let Some(p) = back.interact_pointer_pos()
        {
            let start = (step_at(p.x) / 16.0).floor() * 16.0;
            let n = module.free_clip();
            let clip = Op::Clip { id: id.clone(), clip: n, start: Some(start), len: Some(16.0), cycle: Some(16.0), notes: Some(Vec::new()), audio: None };
            actions.push(Action::Edit(format!("New clip in {id}"), vec![clip]));
            self.selected = Some((id.clone(), n));
        }
        for clip in &module.clips {
            let rect = Rect::from_x_y_ranges(x_of(clip.start)..=x_of(clip.end()).max(x_of(clip.start) + 3.0), lane.y_range()).shrink2(vec2(0.5, 1.0));
            if !rect.intersects(lane) {
                continue;
            }
            let r = ui.interact(rect.intersect(lane), Id::unique(("clip", id, clip.clip)), Sense::click_and_drag());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} clip {}", clip.clip)));
            let chosen = self.selected.as_ref().is_some_and(|s| s.0 == *id && s.1 == clip.clip);
            let [cr, cg, cb] = spec.color;
            let color = Color32::from_rgb(cr, cg, cb);
            ui.painter().rect_filled(rect, 3.0, shade(color, if chosen { 1.25 } else { 0.95 }));
            match &clip.content {
                Content::Notes(notes) => draw_notes(ui, rect, clip, notes),
                Content::Audio(s) => match takes.get(&s.take) {
                    Some(take) => draw_take(ui, rect, lane, clip, s, take, step_seconds),
                    None => text(ui, rect.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, "its sound is missing", 10.0, INK),
                },
            }
            ui.painter().rect_stroke(rect, 3.0, Stroke::new(if chosen { 1.5 } else { 1.0 }, if chosen { INK } else { shade(color, 0.5) }), StrokeKind::Inside);

            // the ends change its length; the rest moves it
            let audio = matches!(clip.content, Content::Audio(_));
            let edge = 7f32.min(rect.width() / 4.0);
            let part_at = |x: f32| {
                if x > rect.right() - edge {
                    Part::End
                } else if audio && clip.cycle.is_none() && x < rect.left() + edge {
                    Part::Start
                } else {
                    Part::Whole
                }
            };
            if let Some(p) = r.hover_pos() {
                ui.ctx().set_cursor_icon(if part_at(p.x) == Part::Whole { CursorIcon::Grab } else { CursorIcon::ResizeHorizontal });
            }
            if r.clicked() || r.drag_started() || r.secondary_clicked() {
                self.selected = Some((id.clone(), clip.clip));
                self.chosen = Some(id.clone());
            }
            if r.double_clicked() && !audio {
                self.editing = Some((id.clone(), clip.clip));
            }
            if r.drag_started()
                && let Some(p) = ui.input(|i| i.pointer.press_origin())
            {
                self.grab = Some(Grab { id: id.clone(), clip: clip.clone(), part: part_at(p.x), from: step_at(p.x) });
            }
            if r.dragged()
                && let (Some(grab), Some(p)) = (&self.grab, r.interact_pointer_pos())
                && grab.id == *id
                && grab.clip.clip == clip.clip
            {
                let by = step_at(p.x) - grab.from;
                let old = &grab.clip;
                let least = SNAPS[self.snap].1.clamp(0.25, old.len.max(0.25));
                let op = match (grab.part, &old.content) {
                    (Part::Whole, _) => moved(id, clip.clip, Some(self.snapped(old.start + by)), None, None),
                    (Part::End, content) => {
                        let mut len = (self.snapped(old.end() + by) - old.start).max(least);
                        if let (Content::Audio(s), None) = (content, old.cycle)
                            && let Some(take) = takes.get(&s.take)
                        {
                            len = len.min((take.seconds() - s.offset) / step_seconds);
                        }
                        moved(id, clip.clip, None, Some(len), None)
                    }
                    (Part::Start, Content::Audio(s)) => {
                        let first = old.start - s.offset / step_seconds;
                        let start = self.snapped(old.start + by).max(first).min(old.end() - least);
                        let offset = s.offset + (start - old.start) * step_seconds;
                        moved(id, clip.clip, Some(start), Some(old.end() - start), Some(Sound { offset, ..s.clone() }))
                    }
                    (Part::Start, _) => continue,
                };
                actions.push(Action::Drag(format!("Move a clip of {id}"), vec![op]));
            }
            if r.drag_stopped() {
                self.grab = None;
            }
            r.context_menu(|ui| {
                if !audio && ui.button("Edit the notes").clicked() {
                    self.editing = Some((id.clone(), clip.clip));
                }
                if !audio {
                    ui.menu_button("Quantize", |ui| {
                        for (name, grid) in [("1/4", 4.0), ("1/8", 2.0), ("1/8 triplet", 4.0 / 3.0), ("1/16", 1.0), ("1/32", 0.5)] {
                            if ui.button(name).clicked() {
                                actions.push(Action::Edit(format!("Quantize in {id}"), project.ops_to_quantize(id, clip.clip, grid)));
                            }
                        }
                    });
                }
                let split = project.ops_to_split(id, clip.clip, controller.step());
                if ui.add_enabled(!split.is_empty(), Button::new("Split where the song is")).clicked() {
                    actions.push(Action::Edit(format!("Split a clip of {id}"), split));
                }
                if ui.button("Copy").clicked() {
                    self.copy(ui, id, clip);
                }
                if ui.button("Duplicate").clicked() {
                    actions.push(duplicate(module, clip));
                }
                let repeats = clip.cycle.is_some();
                if ui.button(if repeats { "Do not repeat its content" } else { "Repeat its content" }).clicked() {
                    let mut op = change(id, clip.clip);
                    if let Op::Clip { cycle, .. } = &mut op {
                        *cycle = Some(if repeats { 0.0 } else { clip.len });
                    }
                    actions.push(Action::Edit(format!("Repeat in {id}"), vec![op]));
                }
                if ui.button("Remove").clicked() {
                    actions.push(Action::Edit(format!("Remove a clip of {id}"), vec![Op::RemoveClip { id: id.clone(), clip: clip.clip }]));
                }
            });
        }
        let armed = spec.param("rec").is_some_and(|p| module.get(p) > 0.5);
        if armed {
            controller.recording_shape(|start, peaks| {
                let steps = (peaks.len() * PEAK) as f32 / controller.sr / step_seconds;
                let rect = Rect::from_x_y_ranges(x_of(start)..=x_of(start + steps), lane.y_range()).shrink2(vec2(0.0, 1.0));
                ui.painter().rect_filled(rect, 2.0, Color32::from_rgb(130, 40, 36));
                wave_shape(ui, rect, lane, |a, b| {
                    let at = |k: f32| (k * peaks.len() as f32) as usize;
                    peaks.get(at(a)..at(b).max(at(a) + 1).min(peaks.len())).map_or(0.0, |p| p.iter().fold(0f32, |m, x| m.max(*x)))
                });
            });
        }
    }
}

fn name(ui: &mut Ui, rect: Rect, project: &Project, module: &Module, chosen: bool, controller: &Controller, actions: &mut Vec<Action>) {
    let [r, g, b] = module.spec().color;
    ui.painter().rect_filled(rect, 2.0, Color32::from_gray(if chosen { 66 } else { 44 }));
    ui.painter().rect_filled(rect.with_max_x(rect.left() + 5.0), 2.0, Color32::from_rgb(r, g, b));
    ui.painter().with_clip_rect(rect.with_max_x(rect.right() - 4.0)).text(rect.min + vec2(12.0, 4.0), Align2::LEFT_TOP, &module.id, FontId::proportional(13.0), INK);
    // while it waits to record, what matters is what comes in
    let armed = module.spec().param("rec").is_some_and(|p| module.get(p) > 0.5);
    meter(ui, Rect::from_min_size(rect.min + vec2(12.0, rect.height() - 11.0), vec2(70.0, 5.0)), if armed { controller.heard() } else { controller.level(&module.id) });
    let mut x = rect.right() - 4.0;
    let mut switch = |ui: &mut Ui, of: &Module, key: &str, letter: &str, color: Color32| {
        let Some(p) = of.spec().param(key) else { return };
        debug_assert!(matches!(p.scale, Scale::Choice(_)));
        let on = of.get(p) > 0.5;
        let spot = Rect::from_min_size(pos2(x - 20.0, rect.bottom() - 21.0), vec2(19.0, 17.0));
        x -= 21.0;
        let r = ui.interact(spot, Id::unique(("track", &of.id, key)), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("track {} {key}", module.id)));
        ui.painter().rect_filled(spot, 3.0, if on { color } else { PIT });
        text(ui, spot.center(), Align2::CENTER_CENTER, letter, 10.0, if on { PIT } else { INK });
        if r.on_hover_text(p.label).clicked() {
            actions.push(Action::Edit(format!("{} of {}", p.label, module.id), vec![Op::set(&of.id, key, if on { 0.0 } else { 1.0 })]));
        }
    };
    if let Some(channel) = project.channel_of(&module.id) {
        switch(ui, channel, "solo", "S", Color32::from_rgb(96, 200, 110));
        switch(ui, channel, "mute", "M", Color32::from_rgb(226, 74, 58));
    }
    switch(ui, module, "monitor", "in", LIT);
    switch(ui, module, "rec", "R", Color32::from_rgb(240, 60, 50));
}

fn draw_notes(ui: &Ui, rect: Rect, clip: &Clip, notes: &[prodigee_core::project::Note]) {
    let low = notes.iter().map(|n| n.pitch).min().unwrap_or(0) as f32;
    let high = notes.iter().map(|n| n.pitch).max().unwrap_or(0) as f32;
    let area = rect.shrink2(vec2(0.0, 6.0));
    let zoom = rect.width() / clip.len;
    let tall = (area.height() / (high - low + 1.0)).clamp(1.5, 5.0);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let turns = (clip.len / clip.inside()).ceil().min(2000.0) as usize;
    for turn in 0..turns {
        let left = rect.left() + turn as f32 * clip.inside() * zoom;
        if left > ui.clip_rect().right() || left + clip.inside() * zoom < ui.clip_rect().left() {
            continue;
        }
        if turn > 0 {
            painter.vline(left, rect.y_range(), Stroke::new(1.0, Color32::from_black_alpha(90)));
        }
        for n in notes.iter().filter(|n| n.step < clip.inside()) {
            let y = area.bottom() - if high > low { (n.pitch as f32 - low) / (high - low) * (area.height() - tall) } else { area.height() / 2.0 } - tall;
            let mark = Rect::from_min_size(pos2(left + n.step * zoom, y), vec2((n.len * zoom - 0.5).max(1.0), tall));
            painter.rect_filled(mark, 0.0, Color32::from_white_alpha((90.0 + 150.0 * n.vel) as u8));
        }
    }
}

/// `peak` gives the highest between two points of the width, from 0 to 1.
fn wave_shape(ui: &Ui, rect: Rect, lane: Rect, peak: impl Fn(f32, f32) -> f32) {
    let seen = rect.intersect(lane).intersect(ui.clip_rect());
    let mut x = seen.left();
    while x < seen.right() && rect.width() > 1.0 {
        let k = |x: f32| ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let tall = (peak(k(x), k(x + 2.0)).min(1.0).powf(0.7) * rect.height() * 0.46).max(0.5);
        ui.painter().vline(x + 0.5, rect.center().y - tall..=rect.center().y + tall, Stroke::new(1.5, Color32::from_white_alpha(190)));
        x += 2.0;
    }
}

fn draw_take(ui: &Ui, rect: Rect, lane: Rect, clip: &Clip, sound: &Sound, take: &Take, step_seconds: f32) {
    let gain = 10f32.powf(sound.gain / 20.0);
    wave_shape(ui, rect, lane, |a, b| {
        let at = |k: f32| ((sound.offset + (k * clip.len) % clip.inside() * step_seconds) * take.sr / PEAK as f32) as usize;
        let from = at(a);
        let to = (at(b).max(from) + 1).min(take.peaks.len());
        take.peaks.get(from..to).map_or(0.0, |p| p.iter().fold(0f32, |m, x| m.max(*x))) * gain
    });
}

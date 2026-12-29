//! The sequencer of the song: a track for each instrument, with its clips. A
//! double click on a clip of notes opens it to edit them.

use crate::hue;
use crate::grid::{self, Grids, change};
use crate::hand::moved_ink;
use crate::keys::{self, Do};
use crate::look::{self, Icon};
use crate::rack::Action;
use crate::tune::Tuner;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::arrange::Touch;
use prodigee_core::blocks::{Block, Placed};
use prodigee_core::catalog::{Param, Scale, Track, log};
use prodigee_core::live::Controller;
use prodigee_core::ops::Op;
use prodigee_core::project::{COLORS, Clip, Content, Marker, Meter, Module, Point, Project, Sound};
use prodigee_core::time::Time;
use prodigee_core::take::{PEAK, Take, Takes};
use serde::{Deserialize, Serialize};

const NAMES: f32 = 204.0;
/// How tall the tracks can be.
const TALLS: [f32; 4] = [28.0, 40.0, 58.0, 92.0];
/// Of a lane of automation.
const LANE: f32 = 40.0;
const RULER: f32 = 36.0;
/// Of the row of the blocks.
const BLOCKS: f32 = 24.0;
const SNAPS: [(&str, f32); 5] = [("Bar", 16.0), ("1/4", 4.0), ("1/8", 2.0), ("1/16", 1.0), ("Free", 0.0)];

/// The tempo as if it were a knob, to draw its lane.
static TEMPO: Param = log("Tempo", "Song", 30.0, 300.0, 120.0, "bpm").key("tempo");

/// The colors that tracks and clips can have.
pub fn paint(color: u8) -> Color32 {
    let hue = (color % 8) as f32 / 8.0 + 0.02;
    let (s, v) = if color < 8 { (0.62, 0.62) } else { (0.36, 0.5) };
    let color: Color32 = ecolor::Hsva::new(hue, s, v, 1.0).into();
    hue::own(color.r(), color.g(), color.b())
}

pub fn color_of(module: &Module) -> Color32 {
    let [r, g, b] = module.spec().color;
    module.color.map_or(hue::own(r, g, b), paint)
}

/// Squares to choose a color; 255 is that of the module.
pub fn palette(ui: &mut Ui, now: Option<u8>) -> Option<u8> {
    let mut chosen = None;
    for row in 0..2 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
            for i in 0..COLORS / 2 {
                let color = row * COLORS / 2 + i;
                let (rect, r) = ui.allocate_exact_size(vec2(17.0, 17.0), Sense::click());
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("color {color}")));
                ui.painter().rect_filled(rect, 3.0, paint(color));
                if now == Some(color) || r.hovered() {
                    ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.5, hue::ink()), StrokeKind::Inside);
                }
                if r.clicked() {
                    chosen = Some(color);
                }
            }
        });
    }
    if now.is_some() && ui.button("Its own color").clicked() {
        chosen = Some(255);
    }
    if chosen.is_some() {
        ui.close();
    }
    chosen
}

/// A text that is sent when it is done. `key` tells it from others.
pub fn named(ui: &mut Ui, key: Id, now: &str) -> Option<String> {
    let mut writing = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| now.to_string());
    let r = ui.add(TextEdit::singleline(&mut writing).desired_width(130.0).hint_text("Name"));
    r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Name"));
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(key));
        ui.close();
        return Some(writing).filter(|w| w != now);
    }
    ui.data_mut(|d| d.insert_temp(key, writing));
    None
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Select,
    Cut,
    Mute,
    Erase,
}

const TOOLS: [(Tool, Icon, &str, &str); 4] = [
    (Tool::Select, Icon::Arrow, "Select", "Moves clips, also to another track; with Ctrl it leaves a copy. Dragging where there is nothing chooses several, and Ctrl adds one more"),
    (Tool::Cut, Icon::Cut, "Cut", "A click cuts a clip there"),
    (Tool::Mute, Icon::Mute, "Mute", "A click silences a clip, or lets it sound again"),
    (Tool::Erase, Icon::Erase, "Erase", "A click removes a clip"),
];

/// What can be done to the sound of a clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rework {
    /// Times longer, and semitones.
    Stretch(f64, f64),
    /// To the tempo of the song.
    Fit,
    Reverse,
    Normalize,
}

/// What there is from top to bottom: tracks, and under each one the knobs that
/// the song moves in it.
enum Row<'a> {
    Tempo,
    Track(&'a Module),
    Knob(&'a Module, &'static Param),
}

fn rows(project: &Project) -> Vec<Row<'_>> {
    let of = |m| -> Vec<Row> {
        let m: &Module = m;
        let track = (m.spec().track != Track::None).then_some(Row::Track(m));
        track.into_iter().chain(m.spec().params.iter().filter(|p| m.lanes.contains_key(p.key)).map(|p| Row::Knob(m, p))).collect()
    };
    let tempo = (!project.tempos.is_empty()).then_some(Row::Tempo);
    tempo.into_iter().chain(project.modules.iter().flat_map(of)).collect()
}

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
    /// The others that go with it, and where each one was.
    others: Vec<(String, u32, f32)>,
    /// The other track where it is now, which can have it.
    over: Option<String>,
}

pub struct Sequencer {
    /// Points per step, and the step at the left.
    zoom: f32,
    left: f32,
    /// Which of `TALLS`.
    tall: usize,
    snap: usize,
    follow: bool,
    pub selected: Option<(String, u32)>,
    /// More clips that are chosen with it.
    also: Vec<(String, u32)>,
    tool: Tool,
    /// Where a box to choose clips started, and those that were chosen already.
    frame: Option<(Pos2, Vec<(String, u32)>)>,
    /// The track that was touched last: there the keyboard plays and what is copied goes.
    pub chosen: Option<String>,
    /// The mixer is what is seen over the tracks, and not the rack.
    pub mixing: bool,
    copied: Option<Copied>,
    editing: Option<(String, u32)>,
    grab: Option<Grab>,
    /// The track that is dragged to another place, and the one that was in view.
    moving: Option<String>,
    seen: Option<String>,
    /// The lane whose point is in the hand, how it was, and which one.
    held: Option<(Id, Vec<Point>, usize)>,
    grids: Grids,
    pub tuner: Tuner,
    /// The block that is put with a double click.
    block: u32,
    /// The place of a block that is chosen, and the one in the hand: as it was,
    /// by which part, and from where.
    place: Option<u32>,
    lifted: Option<(Placed, Part, f32)>,
    /// What the tracks showed the last time, and where the song was.
    view: Option<u32>,
    came: f32,
}

impl Default for Sequencer {
    fn default() -> Self {
        Sequencer { zoom: 2.6, left: 0.0, tall: 1, snap: 1, follow: true, selected: None, also: Vec::new(), tool: Tool::Select, frame: None, chosen: None, mixing: false, copied: None, editing: None, grab: None, moving: None, seen: None, held: None, grids: Grids::default(), tuner: Tuner::default(), block: 1, place: None, lifted: None, view: None, came: 0.0 }
    }
}

/// Clips in the clipboard, as text: so they can go to another window.
#[derive(Clone, Serialize, Deserialize)]
struct Copied {
    prodigee_track: String,
    clip: Clip,
    /// The others that were chosen, with their tracks.
    #[serde(default)]
    more: Vec<(String, Clip)>,
}

/// Which tracks can have it.
fn track_of(content: &Content) -> Track {
    if matches!(content, Content::Notes(_)) { Track::Notes } else { Track::Audio }
}

/// Puts clips in their tracks with numbers that are free. Returns which ones.
fn put(project: &Project, clips: Vec<(String, Clip)>, ops: &mut Vec<Op>) -> Vec<(String, u32)> {
    let mut free: std::collections::HashMap<String, u32> = Default::default();
    let mut new = Vec::new();
    for (id, clip) in clips {
        let Some(module) = project.module(&id) else { continue };
        let n = free.entry(id.clone()).or_insert(module.free_clip());
        ops.extend(Clip { clip: *n, ..clip }.ops_to_write(&id));
        new.push((id, *n));
        *n += 1;
    }
    new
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
    fn snapped(&self, step: f32, project: &Project) -> f32 {
        let grid = SNAPS[self.snap].1;
        if self.snap == 0 {
            return project.bars().nearest(step.max(0.0) as f64) as f32;
        }
        if grid > 0.0 { (step / grid).round() * grid } else { step }.max(0.0)
    }

    /// All the clips that are chosen, and that are still there.
    fn all<'a>(&self, project: &'a Project) -> Vec<(&'a Module, &'a Clip)> {
        self.selected.iter().chain(&self.also).filter_map(|(id, n)| project.module(id).and_then(|m| Some((m, m.clip(*n)?)))).collect()
    }

    fn has(&self, id: &str, n: u32) -> bool {
        self.selected.iter().chain(&self.also).any(|s| s.0 == id && s.1 == n)
    }

    /// Brings a track to view, whatever was open.
    pub fn bring(&mut self, id: String) {
        (self.chosen, self.seen, self.editing) = (Some(id), None, None);
    }

    /// From the tracks to the place that is not seen: the rack or the mixer.
    fn other(&self, id: &str) -> (Icon, &'static str, Action) {
        if self.mixing { (Icon::Rack, "See in the rack", Action::Show(id.into())) } else { (Icon::Mixer, "See in the mixer", Action::Strip(id.into())) }
    }

    /// The track of notes that was chosen, or the first one.
    pub fn track<'a>(&self, project: &'a Project) -> Option<&'a Module> {
        let notes = |m: &&Module| m.spec().track == Track::Notes;
        match self.chosen.as_ref().and_then(|id| project.module(id)) {
            Some(module) => Some(module).filter(notes),
            None => project.modules.iter().find(notes),
        }
    }

    /// With the others that are chosen, if it is one of them.
    fn copy(&mut self, ui: &Ui, project: &Project, id: &str, clip: &Clip) {
        let others = self.all(project).into_iter().filter(|(m, c)| self.has(id, clip.clip) && (m.id != id || c.clip != clip.clip));
        let more = others.map(|(m, c)| (m.id.clone(), c.clone())).collect();
        let copied = Copied { prodigee_track: id.into(), clip: clip.clone(), more };
        ui.ctx().copy_text(serde_json::to_string(&copied).expect("a clip is always valid JSON"));
        self.copied = Some(copied);
    }

    /// In the chosen track if it can have it, or else in the one it came from;
    /// those of several tracks, each one in its own. With a clip open, its notes are added to those that there are.
    fn paste(&mut self, copied: &Copied, start: f32, project: &Project, actions: &mut Vec<Action>) -> Option<Ask> {
        let content = &copied.clip.content;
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
        let can = |id: &String, c: &Clip| project.module(id).is_some_and(|m| m.spec().track == track_of(&c.content));
        let all: Vec<(&String, &Clip)> = std::iter::once((&copied.prodigee_track, &copied.clip)).chain(copied.more.iter().map(|(id, c)| (id, c))).collect();
        let several = all.iter().any(|a| *a.0 != copied.prodigee_track);
        let one = [self.chosen.as_ref(), Some(&copied.prodigee_track)].into_iter().flatten().find(|id| can(id, &copied.clip));
        let one = one.or_else(|| project.modules.iter().map(|m| &m.id).find(|id| can(id, &copied.clip)));
        let first = all.iter().map(|(_, c)| c.start).fold(f32::INFINITY, f32::min);
        let end = all.iter().map(|(_, c)| c.end()).fold(0.0, f32::max);
        let place = |(id, c): &(&String, &Clip)| Some(if several { *id } else { one? }).filter(|id| can(id, c)).map(|id| (id.clone(), Clip { start: start + c.start - first, ..(*c).clone() }));
        let mut ops = Vec::new();
        let mut new = put(project, all.iter().filter_map(place).collect(), &mut ops);
        let last = new.pop()?;
        actions.push(Action::Edit(if several { "Paste clips".into() } else { format!("Paste in {}", last.0) }, ops));
        self.chosen = Some(last.0.clone());
        (self.selected, self.also) = (Some(last), new);
        // so that the next one goes after it
        Some(Ask::Seek(start + end - first))
    }

    /// Those that were dragged go to another track, or leave a copy where they
    /// are now and come back.
    fn dropped(&mut self, project: &Project, grab: &Grab, over: Option<String>, copy: bool) -> Vec<Op> {
        let all = std::iter::once((&grab.id, grab.clip.clip, grab.clip.start)).chain(grab.others.iter().map(|o| (&o.0, o.1, o.2)));
        let (mut ops, mut clips) = (Vec::new(), Vec::new());
        for (id, n, start) in all {
            let Some(clip) = project.module(id).and_then(|m| m.clip(n)) else { continue };
            ops.push(if copy { moved(id, n, Some(start), None, None) } else { Op::RemoveClip { id: id.clone(), clip: n } });
            clips.push((over.as_ref().unwrap_or(id).clone(), clip.clone()));
        }
        let mut new = put(project, clips, &mut ops);
        if !new.is_empty() {
            self.selected = Some(new.remove(0));
        }
        self.also = new;
        self.chosen = over.or(self.chosen.take());
        ops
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
            let ask = self.paste(&copied, self.snapped(controller.step(), project), project, actions);
            // while it plays, the song is not moved
            return ask.filter(|_| !controller.playing());
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.editing = None;
        }
        if let (Some(place), None, None) = (self.place, &self.selected, &self.editing) {
            if keys::hit(ui.ctx(), Do::Remove) {
                actions.push(Action::Edit("Take a block out".into(), vec![Op::Unplace { place }]));
                self.place = None;
            } else if keys::hit(ui.ctx(), Do::Duplicate) && let Some(p) = project.placed.iter().find(|p| p.place == place) {
                actions.push(self.again(project, p));
            }
            return None;
        }
        // with a clip open, these are for its notes
        let audio = self.editing.as_ref().is_some_and(|(id, _)| project.module(id).is_some_and(|m| m.spec().track == Track::Audio));
        if self.editing.is_some() && if audio { self.tuner.selecting() } else { self.grids.selecting() } {
            return None;
        }
        let (id, n) = self.selected.clone()?;
        let Some((module, clip)) = project.module(&id).and_then(|m| Some((m, m.clip(n)?))) else {
            self.selected = None;
            self.also.clear();
            return None;
        };
        let all = self.all(project);
        let gone = |all: &[(&Module, &Clip)]| all.iter().map(|(m, c)| Op::RemoveClip { id: m.id.clone(), clip: c.clip }).collect::<Vec<_>>();
        if copy || cut {
            self.copy(ui, project, &id, clip);
        }
        if cut {
            actions.push(Action::Edit(format!("Cut a clip of {id}"), gone(&all)));
            return None;
        }
        if keys::hit(ui.ctx(), Do::Remove) {
            actions.push(Action::Edit(if all.len() > 1 { "Remove clips".into() } else { format!("Remove a clip of {id}") }, gone(&all)));
        } else if keys::hit(ui.ctx(), Do::Join) {
            actions.push(Action::Edit(format!("Join in {id}"), self.join(project)));
        } else if keys::hit(ui.ctx(), Do::Mute) {
            let mute = !clip.mute;
            actions.push(Action::Edit("Mute clips".into(), all.iter().map(|(m, c)| Op::Mark { id: m.id.clone(), clip: c.clip, name: None, color: None, mute: Some(mute) }).collect()));
        } else if all.len() > 1 && keys::hit(ui.ctx(), Do::Duplicate) {
            actions.push(Action::Edit("Duplicate clips".into(), self.duplicated(project)));
        } else if keys::hit(ui.ctx(), Do::Duplicate) {
            self.selected = Some((id, module.free_clip()));
            actions.push(duplicate(module, clip));
        }
        None
    }

    /// Those that are chosen, each track in one.
    fn join(&self, project: &Project) -> Vec<Op> {
        let all = self.all(project);
        let mut tracks: Vec<&str> = all.iter().map(|(m, _)| m.id.as_str()).collect();
        tracks.sort_unstable();
        tracks.dedup();
        tracks.into_iter().flat_map(|id| project.ops_to_join(id, &all.iter().filter(|(m, _)| m.id == id).map(|(_, c)| c.clip).collect::<Vec<_>>())).collect()
    }

    /// Copies of all of them after the last one, as they are between them.
    fn duplicated(&mut self, project: &Project) -> Vec<Op> {
        let all = self.all(project);
        let first = all.iter().map(|(_, c)| c.start).fold(f32::INFINITY, f32::min);
        let long = all.iter().map(|(_, c)| c.end()).fold(0.0, f32::max) - first;
        let mut free: std::collections::HashMap<&str, u32> = Default::default();
        let mut new = Vec::new();
        let ops = all.iter().map(|(m, c)| {
            let n = free.entry(&m.id).or_insert(m.free_clip());
            *n += 1;
            new.push((m.id.clone(), *n - 1));
            Op::CopyClip { id: m.id.clone(), clip: c.clip, new: *n - 1, start: c.start + long }
        });
        let ops = ops.collect();
        self.selected = new.pop();
        self.also = new;
        ops
    }

    pub fn show(&mut self, ui: &mut Ui, project: &Project, takes: &Takes, controller: &Controller, actions: &mut Vec<Action>) -> Option<Ask> {
        let mut asked = self.keys(ui, project, controller, actions);
        let view = project.viewing().map(|b| b.block);
        if view != self.view {
            // the clips are others, and so is the time
            (self.selected, self.editing, self.grab, self.held, self.place, self.lifted) = (None, None, None, None, None, None);
            self.also.clear();
            asked = Some(Ask::Seek(if view.is_some() { 0.0 } else { self.came }));
            if self.view.is_none() {
                self.came = controller.step();
            }
            (self.view, self.left) = (view, 0.0);
            self.block = view.unwrap_or(self.block);
        }
        let open = self.editing.clone().and_then(|(id, n)| {
            let module = project.module(&id)?;
            Some((module, module.clip(n)?))
        });
        if open.is_none() {
            self.editing = None;
        }
        ui.horizontal(|ui| {
            if let Some((module, clip)) = open {
                if ui.button("Back to the song").on_hover_text("Esc").clicked() {
                    self.editing = None;
                }
                ui.label(RichText::new(format!("{}, clip {}", module.id, clip.clip)).color(hue::ink()));
                if self.mixing || project.channel_of(&module.id).is_some() {
                    let (icon, about, go) = self.other(&module.id);
                    if look::button(ui, icon, about, false, None, true).on_hover_text(about).clicked() {
                        actions.push(go);
                    }
                }
                let audio = matches!(clip.content, Content::Audio(_));
                ui.label(RichText::new(if audio { "drag a note: up its pitch, to a side its time, Shift is fine · double click: in tune · Delete: as it was · right click: cut, join" } else { "draw: click adds or removes, drag gives length, right click velocity · select: arrows, Ctrl+A, Ctrl+D, copy and paste" }).color(hue::dim()).size(11.0));
            } else {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (tool, which, name, about) in TOOLS {
                    if look::button(ui, which, name, false, (self.tool == tool).then_some(look::on()), true).on_hover_text(format!("{name}. {about}")).clicked() {
                        self.tool = tool;
                    }
                }
                ui.separator();
                ui.label(RichText::new("Snap").color(hue::faint()).size(11.0));
                ui.add_space(4.0);
                for (i, (name, _)) in SNAPS.iter().enumerate() {
                    if ui.selectable_label(self.snap == i, *name).clicked() {
                        self.snap = i;
                    }
                }
                ui.separator();
                ui.label(RichText::new("Zoom").color(hue::faint()).size(11.0));
                ui.add_space(4.0);
                if ui.button("−").on_hover_text("Zoom out (Ctrl and wheel)").clicked() {
                    self.zoom = (self.zoom / 1.4).max(0.3);
                }
                if ui.button("+").on_hover_text("Zoom in (Ctrl and wheel)").clicked() {
                    self.zoom = (self.zoom * 1.4).min(40.0);
                }
                if look::button(ui, Icon::Tall, "Height of the tracks", false, None, true).on_hover_text("Taller tracks, and then again the lowest").clicked() {
                    self.tall = (self.tall + 1) % TALLS.len();
                }
                if look::button(ui, Icon::Follow, "Follow", true, self.follow.then_some(look::on()), true).on_hover_text("What is seen goes with the song while it plays").clicked() {
                    self.follow = !self.follow;
                }
                ui.separator();
                let mut swing = project.swing;
                if ui.add(DragValue::new(&mut swing).range(0.0..=1.0).speed(0.005).fixed_decimals(2).prefix("Swing ")).on_hover_text("How late the sixteenths between go").changed() {
                    actions.push(Action::Drag("Swing".into(), vec![Op::Swing { amount: swing }]));
                }
            }
        });
        if let Some((module, clip)) = open {
            let now = controller.step() - clip.start;
            let step = (controller.playing() && now >= 0.0 && now < clip.len).then(|| now % clip.inside());
            let notes = match &clip.content {
                Content::Notes(notes) => notes,
                Content::Audio(sound) => {
                    self.tuner.show(ui, project, module, clip, sound, takes, step, actions);
                    return asked;
                }
            };
            ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                let size = grid::min_size(module, clip).max(ui.available_size());
                let (area, _) = ui.allocate_exact_size(size, Sense::hover());
                self.grids.show(ui, area, project, module, clip, notes, step, actions);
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
        painter.rect_filled(ruler, 0.0, hue::rgb(33, 34, 38));
        // the bars that are seen, without filling it with lines
        let bars = project.bars();
        let every = (0..12).map(|i| 1i64 << i).find(|n| *n as f32 * bars.meter(left as f64).bar() as f32 * zoom > 34.0).unwrap_or(4096);
        let first = (bars.place(left as f64).0 - 1) / every * every;
        let seen: Vec<(f32, i64)> = (0..).map(|i| first + i * every).map(|bar| (bars.step(bar) as f32, bar + 1)).take_while(|s| s.0 < left + wide).collect();
        let marks = || seen.iter().map(|s| s.0);
        let looping = project.looping;
        let band = Rect::from_x_y_ranges(x_of(looping.start)..=x_of(looping.end), ruler.top()..=ruler.top() + 8.0);
        painter.rect_filled(band, 2.0, if looping.on { shade(hue::lit(), 0.8) } else { hue::gray(80) });
        for (s, bar) in &seen {
            painter.vline(x_of(*s), ruler.bottom() - 12.0..=ruler.bottom(), Stroke::new(1.0, hue::gray(72)));
            painter.text(pos2(x_of(*s) + 3.0, ruler.bottom() - 2.0), Align2::LEFT_BOTTOM, bar, FontId::proportional(10.0), hue::dim());
        }
        for m in &project.meters {
            painter.text(pos2(x_of(m.step) + 22.0, ruler.bottom() - 2.0), Align2::LEFT_BOTTOM, format!("{}/{}", m.beats, m.unit), FontId::proportional(10.0), hue::lit());
        }
        for m in &project.markers {
            let at = painter.layout_no_wrap(m.name.clone(), look::strong(10.0), hue::pit());
            let flag = Rect::from_min_size(pos2(x_of(m.step), ruler.top() + 9.0), at.size() + vec2(9.0, 1.0));
            painter.rect_filled(flag, CornerRadius { nw: 0, sw: 0, ne: 3, se: 3 }, shade(hue::lit(), 0.92));
            painter.galley(flag.min + vec2(4.0, 0.5), at, hue::pit());
            painter.vline(x_of(m.step), ruler.top() + 9.0..=ruler.bottom(), Stroke::new(1.5, hue::lit()));
        }
        self.ruler_menu(&r, project, &step_at, actions);
        let mut on_handle = false;
        for (name, at) in [("loop start", looping.start), ("loop end", looping.end)] {
            let handle = Rect::from_center_size(pos2(x_of(at), ruler.top() + 5.0), vec2(10.0, 11.0));
            if !ruler.contains(handle.center()) {
                continue;
            }
            let h = ui.interact(handle, Id::unique(name), Sense::drag());
            h.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            painter.rect_filled(handle, 2.0, if h.hovered() || h.dragged() { hue::lit() } else { hue::ink() });
            on_handle |= h.hovered() || h.dragged();
            if h.dragged()
                && let Some(p) = h.interact_pointer_pos()
            {
                let to = self.snapped(step_at(p.x), project);
                let (start, end) = if name == "loop start" { (to.min(looping.end - 1.0), looping.end) } else { (looping.start, to.max(looping.start + 1.0)) };
                actions.push(Action::Drag("Loop".into(), vec![Op::Loop { on: looping.on, start, end }]));
            }
        }
        if (r.clicked() || r.dragged()) && !on_handle
            && let Some(p) = r.interact_pointer_pos()
        {
            ask = Some(Ask::Seek(self.snapped(step_at(p.x), project)));
        }

        let bar = Rect::from_min_max(pos2(lanes.left(), all.bottom() - 9.0), all.max);
        let row = Rect::from_min_size(pos2(all.left(), ruler.bottom()), vec2(all.width(), BLOCKS - 2.0));
        self.blocks(ui, row, project, controller, &x_of, &step_at, actions);
        let body = Rect::from_min_max(pos2(all.left(), ruler.bottom() + BLOCKS), pos2(all.right(), bar.top() - 1.0));
        let mut under = None;
        ui.scope_builder(UiBuilder::new().max_rect(body).id_salt("tracks"), |ui| {
            ui.set_clip_rect(body.intersect(ui.clip_rect()));
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let rows = rows(project);
                let each = TALLS[self.tall];
                let tall_of = |r: &Row| if matches!(r, Row::Track(_)) { each } else { LANE };
                let tall = rows.iter().map(tall_of).sum::<f32>().max(ui.available_height());
                let (space, _) = ui.allocate_exact_size(vec2(all.width(), tall), Sense::hover());
                if rows.is_empty() {
                    text(ui, space.center(), Align2::CENTER_CENTER, "Add an instrument or an audio track and it will have its track here", 13.0, hue::dim());
                }
                let mut top = space.top();
                let mut tracks: Vec<(String, Rect)> = Vec::new();
                let new = self.chosen.clone().filter(|_| self.chosen != self.seen);
                self.seen = self.chosen.clone();
                for this in rows {
                    let row = Rect::from_min_size(pos2(space.left(), top), vec2(all.width(), tall_of(&this) - 2.0));
                    top += tall_of(&this);
                    let head = row.with_max_x(row.left() + NAMES - 2.0);
                    // the automation of a track goes under it
                    if let (Row::Knob(..), Some(last)) = (&this, tracks.last_mut()) {
                        last.1.max.y = row.bottom();
                    }
                    let module = match this {
                        Row::Track(module) => module,
                        Row::Tempo | Row::Knob(..) => {
                            let lane = row.with_min_x(lanes.left());
                            let painter = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
                            painter.rect_filled(lane, 0.0, hue::rgb(20, 21, 23));
                            for s in marks() {
                                painter.vline(x_of(s), lane.y_range(), Stroke::new(1.0, hue::gray(42)));
                            }
                            let curve = match this {
                                Row::Knob(module, p) => Curve {
                                    key: format!("{} {}", module.id, p.key),
                                    title: format!("{} {}", p.group, p.label),
                                    below: format!("{}  {}", module.title(), p.show(module.at(p, controller.step()))),
                                    p,
                                    points: &module.lanes[p.key],
                                    put: Box::new(|points| vec![Op::automate(&module.id, p.key, points, None)]),
                                },
                                _ => Curve {
                                    key: "song tempo".into(),
                                    title: "Tempo".into(),
                                    below: format!("{:.1} bpm", project.time().bpm(controller.step() as f64)),
                                    p: &TEMPO,
                                    points: &project.tempos,
                                    put: Box::new(|points| if points.is_empty() { vec![Op::Tempo { bpm: project.tempo }] } else { vec![Op::Tempos { points: points.to_vec() }] }),
                                },
                            };
                            self.knob(ui, head, lane, project, curve, &x_of, &step_at, actions);
                            continue;
                        }
                    };
                    let r = ui.interact(head, Id::unique(("head", &module.id)), Sense::click_and_drag());
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("track {}", module.id)));
                    if r.clicked() {
                        self.chosen = Some(module.id.clone());
                    }
                    let other = (self.mixing || project.channel_of(&module.id).is_some()).then(|| self.other(&module.id));
                    if r.double_clicked() && other.is_some() {
                        actions.push(self.other(&module.id).2);
                    }
                    if r.drag_started_by(PointerButton::Primary) {
                        self.moving = Some(module.id.clone());
                    }
                    if new.as_ref() == Some(&module.id) && !ui.clip_rect().contains_rect(head) {
                        ui.scroll_to_rect(row, None);
                    }
                    tracks.push((module.id.clone(), row));
                    r.context_menu(|ui| track_menu(ui, project, module, actions));
                    let chosen = self.chosen.as_ref() == Some(&module.id);
                    name(ui, head, project, module, chosen, other.filter(|_| chosen || ui.rect_contains_pointer(head)), controller, actions);
                    let lane = row.with_min_x(lanes.left());
                    let painter = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
                    painter.rect_filled(lane, 0.0, if chosen { hue::rgb(33, 34, 38) } else { hue::rgb(24, 25, 28) });
                    for s in marks() {
                        painter.vline(x_of(s), lane.y_range(), Stroke::new(1.0, hue::rgb(42, 43, 48)));
                    }
                    let mut inner = ui.new_child(UiBuilder::new().max_rect(lane).id_salt(("lane", &module.id)));
                    inner.set_clip_rect(lane.intersect(ui.clip_rect()));
                    if ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| row.contains(p)) {
                        under = Some(module.id.clone());
                    }
                    if let (Some(grab), Some(p)) = (&mut self.grab, ui.input(|i| i.pointer.latest_pos()))
                        && row.y_range().contains(p.y)
                    {
                        // all of them have to be of the same track to go to another
                        let can = grab.part == Part::Whole && module.id != grab.id && module.spec().track == track_of(&grab.clip.content) && grab.others.iter().all(|o| o.0 == grab.id);
                        grab.over = can.then(|| module.id.clone());
                    }
                    self.lane(&mut inner, lane, project, module, takes, controller, &x_of, &step_at, actions);
                    if let Some(grab) = self.grab.as_ref().filter(|g| g.over.as_ref() == Some(&module.id)) {
                        let all = std::iter::once(grab.clip.clip).chain(grab.others.iter().map(|o| o.1));
                        for c in all.filter_map(|n| project.module(&grab.id)?.clip(n)) {
                            let rect = Rect::from_x_y_ranges(x_of(c.start)..=x_of(c.end()), lane.y_range()).shrink2(vec2(0.5, 1.0));
                            inner.painter().rect(rect, 3.0, hue::veil(30), Stroke::new(1.5, hue::lit()), StrokeKind::Inside);
                        }
                    }
                }
                self.drag_track(ui, project, &tracks, actions);
                // a box over the clips
                if let Some(from) = self.frame.as_ref().map(|f| f.0) {
                    let to = ui.input(|i| i.pointer.latest_pos()).unwrap_or(from);
                    ui.painter().with_clip_rect(body).rect(Rect::from_two_pos(from, to), 0.0, hue::veil(12), Stroke::new(1.0, hue::ink()), StrokeKind::Inside);
                    if ui.input(|i| !i.pointer.any_down()) {
                        self.frame = None;
                    }
                }
                // after its end, a block is not heard
                if let Some(b) = project.viewing() {
                    let after = body.with_min_x(x_of(b.len).max(lanes.left()));
                    if after.width() > 0.0 {
                        ui.painter().rect_filled(after, 0.0, Color32::from_black_alpha(110));
                    }
                }
                let x = x_of(controller.step());
                if lanes.x_range().contains(x) {
                    ui.painter().vline(x, body.y_range(), Stroke::new(1.5, hue::ink()));
                }
            });
        });
        let files = ui.input(crate::rack::dropped);
        if !files.is_empty()
            && let Some(p) = ui.input(|i| i.pointer.latest_pos()).filter(|p| all.contains(*p))
        {
            // where there is no audio track, a new one
            let step = self.snapped(step_at(p.x.max(lanes.left())), project).max(0.0);
            actions.push(Action::Import(files, Some(under.unwrap_or_default()), step));
        }
        let x = x_of(controller.step());
        painter.add(Shape::convex_polygon(vec![pos2(x - 5.0, ruler.bottom() - 7.0), pos2(x + 5.0, ruler.bottom() - 7.0), pos2(x, ruler.bottom())], hue::ink(), Stroke::NONE));

        // to move along the song
        ui.painter().rect_filled(bar, 3.0, hue::gray(26));
        let thumb = Rect::from_x_y_ranges(bar.left() + left / end * bar.width()..=bar.left() + ((left + wide) / end).min(1.0) * bar.width(), bar.y_range());
        let r = ui.interact(bar, Id::unique("song scroll"), Sense::drag());
        ui.painter().rect_filled(thumb, 3.0, hue::gray(if r.hovered() || r.dragged() { 110 } else { 74 }));
        if r.dragged() {
            self.left += r.drag_delta().x / bar.width() * end;
            self.follow = false;
        }
        ask
    }

    /// A track in the hand goes with its chain where the line is.
    fn drag_track(&mut self, ui: &mut Ui, project: &Project, tracks: &[(String, Rect)], actions: &mut Vec<Action>) {
        let Some(id) = &self.moving else { return };
        let (at, pointer) = (tracks.iter().position(|t| t.0 == *id), ui.input(|i| i.pointer.latest_pos()));
        let (Some(at), Some(pointer), false) = (at, pointer, ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))) else { return self.moving = None };
        let gap = tracks.iter().position(|t| pointer.y < t.1.center().y).unwrap_or(tracks.len());
        let goes = gap != at && gap != at + 1;
        if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) {
            let ops = if goes { project.ops_to_move_track(id, tracks.get(gap).map(|t| t.0.as_str())) } else { Vec::new() };
            if !ops.is_empty() {
                actions.push(Action::Edit(format!("Move {id}"), ops));
            }
            return self.moving = None;
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        ui.painter().rect_filled(tracks[at].1, 4.0, hue::deep().gamma_multiply(0.55));
        if goes {
            let y = tracks.get(gap).map_or(tracks[tracks.len() - 1].1.bottom() + 1.0, |t| t.1.top() - 1.0);
            ui.painter().hline(tracks[at].1.x_range(), y, Stroke::new(3.0, hue::lit()));
        }
        let view = ui.clip_rect();
        let over = (view.top() + 24.0 - pointer.y).max(0.0) - (pointer.y - view.bottom() + 24.0).max(0.0);
        if over != 0.0 {
            ui.scroll_with_delta(vec2(0.0, over.clamp(-40.0, 40.0) * 0.3));
            ui.ctx().request_repaint();
        }
    }

    /// A block again, right after one of its places.
    fn again(&mut self, project: &Project, p: &Placed) -> Action {
        let new = project.free_place();
        self.place = Some(new);
        Action::Edit("Duplicate a block".into(), vec![Op::Place { place: new, block: Some(p.block), start: Some(p.end()), len: Some(p.len), offset: Some(p.offset), mute: Some(p.mute.clone()) }])
    }

    /// The row of the blocks: where the song has each one, or the end of the one
    /// that is looked at.
    #[allow(clippy::too_many_arguments)]
    fn blocks(&mut self, ui: &mut Ui, row: Rect, project: &Project, controller: &Controller, x_of: &dyn Fn(f32) -> f32, step_at: &dyn Fn(f32) -> f32, actions: &mut Vec<Action>) {
        let (head, lane) = (row.with_max_x(row.left() + NAMES - 2.0), row.with_min_x(row.left() + NAMES));
        let view = project.viewing();
        let free = !controller.recording();
        ui.painter().rect_filled(head, 4.0, hue::panel());
        let mut inside = ui.new_child(UiBuilder::new().max_rect(head.shrink2(vec2(4.0, 1.0))).layout(Layout::left_to_right(Align::Center)).id_salt("blocks head"));
        inside.spacing_mut().item_spacing.x = 4.0;
        inside.spacing_mut().button_padding = vec2(6.0, 1.0);
        if inside.add_enabled(free, Button::new("Song").selected(view.is_none())).on_hover_text("The tracks show the song").clicked() && view.is_some() {
            actions.push(Action::Look(None));
        }
        let title = view.map_or("Blocks".into(), Block::title);
        let title: String = if title.chars().count() > 11 { title.chars().take(10).chain(['…']).collect() } else { title };
        inside.menu_button(title, |ui| self.blocks_menu(ui, project, free, actions));
        if view.is_none() && !project.placed.is_empty() {
            let r = inside.add(Button::new("M").selected(project.blocks_off)).on_hover_text("Silence all the blocks of the song");
            called(r.clone(), "mute blocks");
            if r.clicked() {
                actions.push(Action::Edit("Silence the blocks".into(), vec![Op::Blocks { on: project.blocks_off }]));
            }
        }

        let painter = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
        painter.rect_filled(lane, 0.0, hue::gray(23));
        if let Some(b) = view {
            let rect = Rect::from_x_y_ranges(x_of(0.0)..=x_of(b.len), lane.y_range()).shrink2(vec2(0.0, 1.0));
            painter.rect_filled(rect, 2.0, shade(paint(b.paint()), 0.9));
            painter.text(pos2(rect.left().max(lane.left()) + 6.0, rect.center().y), Align2::LEFT_CENTER, b.title(), FontId::proportional(11.0), hue::pit());
            let handle = Rect::from_center_size(rect.right_center(), vec2(10.0, rect.height()));
            if lane.contains(handle.center()) {
                let h = ui.interact(handle, Id::unique("block end"), Sense::drag()).on_hover_text("Where it ends, and starts again").on_hover_cursor(CursorIcon::ResizeHorizontal);
                h.widget_info(|| WidgetInfo::labeled(Role::Button, true, "block end"));
                painter.rect_filled(handle, 2.0, if h.hovered() || h.dragged() { hue::lit() } else { hue::ink() });
                if h.dragged() && let Some(p) = h.interact_pointer_pos() {
                    let len = self.snapped(step_at(p.x), project).max(1.0);
                    actions.push(Action::Drag("Length of a block".into(), vec![Op::Block { block: b.block, name: None, color: None, len: Some(len) }]));
                }
            }
            return;
        }

        let back = ui.interact(lane, Id::unique("blocks row"), Sense::click());
        back.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "blocks row"));
        if back.clicked() {
            self.place = None;
        }
        let chosen = project.block(self.block).or(project.blocks.first());
        if project.placed.is_empty() {
            let hint = if chosen.is_some() { "A double click puts a block here" } else { "Parts that are written once and placed many times" };
            painter.text(lane.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, hint, FontId::proportional(10.0), shade(hue::dim(), 0.8));
        }
        if back.double_clicked() && let (Some(b), Some(p)) = (chosen, back.interact_pointer_pos()) {
            let start = project.bars().around(step_at(p.x) as f64).0 as f32;
            let place = project.free_place();
            self.place = Some(place);
            self.selected = None;
            actions.push(Action::Edit(format!("Put {}", b.title()), vec![Op::place(place, b.block, start, b.len)]));
        }
        for p in &project.placed {
            let Some(b) = project.block(p.block) else { continue };
            let rect = Rect::from_x_y_ranges(x_of(p.start)..=x_of(p.end()), lane.y_range()).shrink2(vec2(0.5, 1.0));
            if !rect.intersects(lane) {
                continue;
            }
            let r = ui.interact(rect.intersect(lane), Id::unique(("place", p.place)), Sense::click_and_drag());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("place {}", p.place)));
            let this = self.place == Some(p.place);
            let color = if project.blocks_off { hue::gray(62) } else { paint(b.paint()) };
            painter.rect_filled(rect, 3.0, shade(color, if this { 1.25 } else { 0.95 }));
            let mut turn = p.start - p.offset % b.len + b.len;
            while turn < p.end() - 0.01 {
                if turn > p.start {
                    painter.vline(x_of(turn), rect.y_range(), Stroke::new(1.0, Color32::from_black_alpha(130)));
                }
                turn += b.len;
            }
            painter.with_clip_rect(rect.shrink(2.0).intersect(lane)).text(pos2(rect.left().max(lane.left()) + 6.0, rect.center().y), Align2::LEFT_CENTER, b.title(), FontId::proportional(11.0), hue::pit());
            painter.rect_stroke(rect, 3.0, Stroke::new(if this { 1.5 } else { 1.0 }, if this { hue::ink() } else { shade(color, 0.5) }), StrokeKind::Inside);

            let edge = 7f32.min(rect.width() / 4.0);
            let part_at = |x: f32| if x > rect.right() - edge { Part::End } else if x < rect.left() + edge { Part::Start } else { Part::Whole };
            if let Some(at) = r.hover_pos() {
                ui.ctx().set_cursor_icon(if part_at(at.x) == Part::Whole { CursorIcon::Grab } else { CursorIcon::ResizeHorizontal });
            }
            if r.clicked() || r.drag_started() || r.secondary_clicked() {
                (self.place, self.block, self.selected) = (Some(p.place), p.block, None);
                self.also.clear();
            }
            if r.clicked() && let Some(at) = r.interact_pointer_pos() {
                match self.tool {
                    Tool::Cut => actions.push(Action::Edit("Split a block".into(), project.ops_to_split_place(p.place, self.snapped(step_at(at.x), project)))),
                    Tool::Erase => actions.push(Action::Edit("Take a block out".into(), vec![Op::Unplace { place: p.place }])),
                    _ => {}
                }
            }
            if r.double_clicked() && self.tool == Tool::Select && free {
                actions.push(Action::Look(Some(p.block)));
            }
            if r.drag_started() && let Some(at) = ui.input(|i| i.pointer.press_origin()) {
                self.lifted = Some((p.clone(), part_at(at.x), step_at(at.x)));
            }
            if r.dragged() && let (Some((old, part, from)), Some(at)) = (&self.lifted, r.interact_pointer_pos()) && old.place == p.place {
                let by = step_at(at.x) - from;
                let least = SNAPS[self.snap].1.clamp(0.25, old.len.max(0.25));
                let (start, end) = match part {
                    Part::Whole => {
                        let start = self.snapped(old.start + by, project);
                        (start, start + old.len)
                    }
                    Part::End => (old.start, self.snapped(old.end() + by, project).max(old.start + least)),
                    Part::Start => (self.snapped(old.start + by, project).min(old.end() - least), old.end()),
                };
                // by its start, what sounds stays where it was
                let offset = if *part == Part::Start { old.offset + start - old.start } else { old.offset };
                actions.push(Action::Drag("Move a block".into(), vec![Op::Place { place: p.place, block: None, start: Some(start), len: Some(end - start), offset: Some(offset), mute: None }]));
            }
            if r.drag_stopped() {
                self.lifted = None;
            }
            r.context_menu(|ui| {
                if ui.add_enabled(free, Button::new(format!("Open {}", b.title()))).on_hover_text("Or a double click").clicked() {
                    actions.push(Action::Look(Some(p.block)));
                }
                ui.menu_button("Another block here", |ui| {
                    for other in project.blocks.iter().filter(|o| o.block != p.block) {
                        if ui.button(other.title()).clicked() {
                            actions.push(Action::Edit("Another block".into(), vec![Op::Place { place: p.place, block: Some(other.block), start: None, len: None, offset: None, mute: None }]));
                        }
                    }
                });
                if !p.mute.is_empty() && ui.button("Let all its tracks sound").clicked() {
                    actions.push(Action::Edit("Tracks of a block".into(), vec![Op::Place { place: p.place, block: None, start: None, len: None, offset: None, mute: Some(Vec::new()) }]));
                }
                if ui.button("Write it in the tracks").on_hover_text("As clips of the song, that go over the block").clicked() {
                    actions.push(Action::Edit("Write a block in the tracks".into(), project.ops_to_write_blocks(&[p.place])));
                }
                if ui.button("Duplicate").clicked() {
                    actions.push(self.again(project, p));
                }
                if ui.button("Take it out").clicked() {
                    actions.push(Action::Edit("Take a block out".into(), vec![Op::Unplace { place: p.place }]));
                }
            });
        }
    }

    fn blocks_menu(&mut self, ui: &mut Ui, project: &Project, free: bool, actions: &mut Vec<Action>) {
        let view = project.viewing();
        for b in &project.blocks {
            let (rect, _) = ui.allocate_exact_size(vec2(150.0, 3.0), Sense::hover());
            ui.painter().rect_filled(rect, 1.0, paint(b.paint()));
            if ui.add_enabled(free, Button::new(b.title()).selected(view == Some(b))).clicked() {
                actions.push(Action::Look(Some(b.block)));
                ui.close();
            }
        }
        if !project.blocks.is_empty() {
            ui.separator();
        }
        if let Some(n) = project.free_block() {
            if ui.add_enabled(free, Button::new("New block")).clicked() {
                actions.push(Action::Edit("New block".into(), vec![Op::Block { block: n, name: None, color: None, len: None }]));
                actions.push(Action::Look(Some(n)));
            }
            let l = project.looping;
            if view.is_none() && ui.button("Make one of the loop").on_hover_text("What the tracks have between the two marks of the ruler becomes a block, and stays in its place").clicked() {
                self.block = n;
                actions.push(Action::Edit("Make a block".into(), project.ops_to_make_block(l.start, l.end)));
            }
            if let Some(b) = view && ui.button("New one like this").clicked() {
                actions.push(Action::Edit("Copy a block".into(), vec![Op::CopyBlock { block: b.block, new: n }]));
                actions.push(Action::Look(Some(n)));
            }
        }
        if view.is_none() && !project.placed.is_empty() && ui.button("Write them all in the tracks").on_hover_text("As clips of the song, and the blocks are silenced").clicked() {
            actions.push(Action::Edit("Write the blocks in the tracks".into(), project.ops_to_write_blocks(&[])));
        }
        let Some(b) = view else { return };
        ui.separator();
        let looks = |name, color| Op::Block { block: b.block, name, color, len: None };
        if let Some(name) = named(ui, Id::unique(("name of block", b.block)), b.name.as_deref().unwrap_or("")) {
            actions.push(Action::Edit("Name a block".into(), vec![looks(Some(name), None)]));
        }
        ui.menu_button("Color", |ui| {
            if let Some(color) = palette(ui, b.color) {
                actions.push(Action::Edit("Color of a block".into(), vec![looks(None, Some(color))]));
            }
        });
        if ui.button("Remove this block").on_hover_text("Also from the song").clicked() {
            actions.push(Action::Edit("Remove a block".into(), vec![Op::RemoveBlock { block: b.block }]));
        }
    }

    /// The lane of a knob: a click puts a point, which can be dragged, and a
    /// right click takes it away.
    #[allow(clippy::too_many_arguments)]
    fn knob(&mut self, ui: &mut Ui, head: Rect, lane: Rect, project: &Project, curve: Curve, x_of: &dyn Fn(f32) -> f32, step_at: &dyn Fn(f32) -> f32, actions: &mut Vec<Action>) {
        let Curve { key, title, below, p, points, put } = curve;
        let id = Id::unique(("knob lane", &key));
        let what = format!("Automation of {key}");
        ui.painter().rect_filled(head, 4.0, hue::panel());
        ui.painter().rect_filled(head.with_max_x(head.left() + 5.0), 2.0, shade(moved_ink(), 0.7));
        let write = ui.painter().with_clip_rect(head.with_max_x(head.right() - 24.0));
        write.text(head.min + vec2(12.0, 4.0), Align2::LEFT_TOP, title, FontId::proportional(11.0), hue::ink());
        write.text(head.left_bottom() + vec2(12.0, -4.0), Align2::LEFT_BOTTOM, below, FontId::proportional(10.0), hue::dim());
        let cross = Rect::from_center_size(head.right_center() - vec2(13.0, 0.0), Vec2::splat(17.0));
        let r = ui.interact(cross, id.with("clear"), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("clear automation {key}")));
        look::icon(ui.painter(), cross.shrink(2.0), look::Icon::Close, if r.hovered() { hue::lit() } else { hue::dim() });
        if r.on_hover_text("Take the automation away").clicked() {
            actions.push(Action::Edit(format!("Clear the {what}"), put(&[])));
        }

        let area = lane.shrink2(vec2(0.0, 5.0));
        let y_of = |value: f32| area.bottom() - p.to_knob(value).clamp(0.0, 1.0) * area.height();
        let value_at = |y: f32| p.clean(p.from_knob(((area.bottom() - y) / area.height()).clamp(0.0, 1.0)));
        let r = ui.interact(lane, id, Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, format!("automation {key}")));
        let near = |at: Pos2| {
            let far = |q: &Point| pos2(x_of(q.step), y_of(q.value)).distance(at);
            (0..points.len()).min_by(|a, b| far(&points[*a]).total_cmp(&far(&points[*b]))).filter(|i| far(&points[*i]) < 9.0)
        };
        let press = ui.input(|i| i.pointer.press_origin());
        if r.clicked()
            && let Some(at) = r.interact_pointer_pos()
            && near(at).is_none()
        {
            let mut new = points.to_vec();
            new.push(Point { step: self.snapped(step_at(at.x), project), value: value_at(at.y) });
            actions.push(Action::Edit(what.clone(), put(&new)));
        }
        if r.secondary_clicked()
            && let Some(i) = r.interact_pointer_pos().and_then(near)
        {
            let mut new = points.to_vec();
            new.remove(i);
            actions.push(Action::Edit(what.clone(), put(&new)));
        }
        if r.drag_started()
            && let Some(at) = press
        {
            let mut old = points.to_vec();
            let i = near(at).unwrap_or_else(|| {
                let new = Point { step: self.snapped(step_at(at.x), project), value: value_at(at.y) };
                let i = old.partition_point(|q| q.step <= new.step);
                old.insert(i, new);
                i
            });
            self.held = Some((id, old, i));
        }
        if r.dragged()
            && let (Some((held, old, i)), Some(at)) = (&self.held, r.interact_pointer_pos())
            && *held == id
        {
            // it does not pass over those at its sides
            let mut new = old.clone();
            let from = i.checked_sub(1).map_or(0.0, |i| old[i].step);
            let to = old.get(i + 1).map_or(f32::MAX, |q| q.step);
            new[*i] = Point { step: self.snapped(step_at(at.x), project).clamp(from, to), value: value_at(at.y) };
            actions.push(Action::Drag(what, put(&new)));
        }
        if r.drag_stopped() {
            self.held = None;
        }

        let seen = lane.intersect(ui.clip_rect());
        let painter = ui.painter().with_clip_rect(seen);
        let mut line = vec![pos2(seen.left().min(x_of(points[0].step)), y_of(points[0].value))];
        for q in points {
            let at = pos2(x_of(q.step), y_of(q.value));
            if p.jumps() {
                line.push(pos2(at.x, line[line.len() - 1].y));
            }
            line.push(at);
        }
        line.push(pos2(seen.right().max(line[line.len() - 1].x), line[line.len() - 1].y));
        painter.add(Shape::line(line, Stroke::new(1.5, moved_ink())));
        let hot = r.hover_pos().and_then(near);
        for (i, q) in points.iter().enumerate() {
            let at = pos2(x_of(q.step), y_of(q.value));
            painter.circle(at, if hot == Some(i) { 5.0 } else { 3.5 }, if hot == Some(i) { hue::lit() } else { moved_ink() }, Stroke::new(1.0, hue::pit()));
        }
        if let Some(at) = r.hover_pos().filter(|_| r.dragged() || hot.is_some()) {
            painter.text(at + vec2(10.0, 0.0), Align2::LEFT_CENTER, p.show(value_at(at.y)), FontId::proportional(10.0), hue::lit());
        }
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
        let time = project.time();
        let back = ui.interact(lane, Id::unique(("lane", id)), Sense::click_and_drag());
        back.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, format!("{id} track")));
        if back.clicked() || back.secondary_clicked() {
            self.selected = None;
            self.also.clear();
            self.chosen = Some(id.clone());
        }
        if back.drag_started() && self.tool == Tool::Select {
            if !ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                self.selected = None;
                self.also.clear();
            }
            let before = self.selected.iter().chain(&self.also).cloned().collect();
            self.frame = ui.input(|i| i.pointer.press_origin()).map(|p| (p, before));
        }
        // what the blocks play, under the clips of the song
        let ghosts = if ui.is_rect_visible(lane) { project.from_blocks(id) } else { Vec::new() };
        for (place, c) in &ghosts {
            let rect = Rect::from_x_y_ranges(x_of(c.start)..=x_of(c.end()), lane.y_range()).shrink2(vec2(0.5, 1.0));
            if !rect.intersects(lane) {
                continue;
            }
            let block = project.placed.iter().find(|p| p.place == *place).and_then(|p| project.block(p.block));
            let color = block.map_or(hue::dim(), |b| paint(b.paint()));
            ui.painter().rect_filled(rect, 3.0, color.gamma_multiply(if c.mute { 0.08 } else { 0.32 }));
            ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, color.gamma_multiply(0.6)), StrokeKind::Inside);
            if c.mute {
                text(ui, rect.left_top() + vec2(5.0, 7.0), Align2::LEFT_CENTER, "muted", 10.0, hue::dim());
            } else if let Content::Notes(notes) = &c.content {
                draw_notes(ui, rect, hue::bright(), c, notes);
            } else if let Content::Audio(s) = &c.content && let Some(take) = takes.get(&s.take) {
                draw_take(ui, rect, lane, hue::bright(), c, s, take, &time);
            }
            if self.tool == Tool::Mute {
                let r = ui.interact(rect.intersect(lane), Id::unique(("ghost", id, c.clip)), Sense::click());
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} from block {}", c.clip)));
                if r.clicked() {
                    actions.push(silence(project, *place, id));
                }
            }
        }
        // where the button was pressed, and not where the menu is
        let spot = Id::unique(("paste", id));
        if back.secondary_clicked()
            && let Some(p) = back.interact_pointer_pos()
        {
            ui.data_mut(|d| d.insert_temp(spot, self.snapped(step_at(p.x), project)));
        }
        back.context_menu(|ui| {
            if ui.add_enabled(self.copied.is_some(), Button::new("Paste here")).clicked()
                && let (Some(copied), Some(start)) = (self.copied.clone(), ui.data(|d| d.get_temp(spot)))
            {
                self.paste(&copied, start, project, actions);
            }
            let at: f32 = ui.data(|d| d.get_temp(spot)).unwrap_or(0.0);
            if let Some((place, c)) = ghosts.iter().find(|(_, c)| c.start <= at && at < c.end())
                && ui.button(if c.mute { "Let this track of the block sound" } else { "Silence this track of the block" }).clicked()
            {
                actions.push(silence(project, *place, id));
            }
        });
        if back.double_clicked()
            && spec.track == Track::Notes
            && let Some(p) = back.interact_pointer_pos()
        {
            let (start, end) = project.bars().around(step_at(p.x) as f64);
            let (start, bar) = (start as f32, (end - start) as f32);
            let n = module.free_clip();
            let clip = Op::Clip { id: id.clone(), clip: n, start: Some(start), len: Some(bar), cycle: Some(bar), notes: Some(Vec::new()), audio: None };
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
            if let (Some((from, before)), Some(to)) = (&self.frame, ui.input(|i| i.pointer.latest_pos())) {
                let this = (id.clone(), clip.clip);
                let inside = Rect::from_two_pos(*from, to).intersects(rect) || before.contains(&this);
                match (inside, self.has(id, clip.clip)) {
                    (true, false) if self.selected.is_none() => self.selected = Some(this),
                    (true, false) => self.also.push(this),
                    // the box became smaller
                    (false, true) if self.selected.as_ref() == Some(&this) => self.selected = self.also.pop(),
                    (false, true) => self.also.retain(|s| *s != this),
                    _ => {}
                }
            }
            let chosen = self.has(id, clip.clip);
            let color = clip.color.map_or(color_of(module), paint);
            let color = if clip.mute { hue::gray(58) } else { color };
            // of light: a tint behind, and what is played shines
            let (color, ink) = if hue::light() { (look::mix(hue::deep(), color, if chosen { 0.42 } else { 0.24 }), color) } else { (color, Color32::PLACEHOLDER) };
            let color = shade(color, if chosen { 1.25 } else { 0.95 });
            let ink = if hue::light() { ink } else { look::ink_on(color) };
            ui.painter().rect_filled(rect, 4.0, color);
            match &clip.content {
                Content::Notes(notes) => draw_notes(ui, rect, ink, clip, notes),
                Content::Audio(s) => match takes.get(&s.take) {
                    Some(take) => draw_take(ui, rect, lane, ink, clip, s, take, &time),
                    None => text(ui, rect.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, "its sound is missing", 10.0, hue::ink()),
                },
            }
            ui.painter().rect_stroke(rect, 3.0, Stroke::new(if chosen { 1.5 } else { 1.0 }, if chosen { hue::ink() } else { shade(color, 0.5) }), StrokeKind::Inside);

            if let Some(name) = clip.name.as_deref().or(clip.mute.then_some("muted")) {
                let painter = ui.painter().with_clip_rect(rect.shrink(2.0).intersect(ui.clip_rect()));
                painter.text(rect.min + vec2(5.0, 2.0), Align2::LEFT_TOP, name, look::strong(10.5), if clip.mute { hue::dim() } else { ink });
            }

            // which of the times that it was recorded; a click goes to the next
            if let Content::Audio(s) = &clip.content && s.versions.len() > 1 && rect.width() > 40.0 {
                let n = s.version().unwrap_or(0);
                let chip = Rect::from_min_size(rect.right_top() + vec2(-31.0, 2.0), vec2(24.0, 12.0));
                let r = ui.interact(chip, Id::unique(("version", id, clip.clip)), Sense::click()).on_hover_text("Which of the times that it was recorded. Click: the next one");
                r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} clip {} version", clip.clip)));
                ui.painter().rect_filled(chip, 3.0, if r.hovered() { hue::lit() } else { hue::pit() });
                text(ui, chip.center(), Align2::CENTER_CENTER, format!("{}/{}", n + 1, s.versions.len()), 9.0, if r.hovered() { hue::pit() } else { hue::ink() });
                if r.clicked() && let Some(new) = s.with_version((n + 1) % s.versions.len()) {
                    actions.push(Action::Edit(format!("Another version of a clip of {id}"), vec![moved(id, clip.clip, None, None, Some(new))]));
                }
            }

            // the ends change its length; the rest moves it
            let audio = matches!(clip.content, Content::Audio(_));
            let edge = 7f32.min(rect.width() / 4.0);
            let part_at = |x: f32| {
                if x > rect.right() - edge {
                    Part::End
                } else if !(audio && clip.cycle.is_some()) && x < rect.left() + edge {
                    Part::Start
                } else {
                    Part::Whole
                }
            };
            if let Some(p) = r.hover_pos() {
                ui.ctx().set_cursor_icon(if part_at(p.x) == Part::Whole { CursorIcon::Grab } else { CursorIcon::ResizeHorizontal });
            }
            if self.tool != Tool::Select {
                if r.clicked() && let Some(p) = r.interact_pointer_pos() {
                    let (what, ops) = match self.tool {
                        Tool::Cut => ("Split", project.ops_to_split(id, clip.clip, self.snapped(step_at(p.x), project))),
                        Tool::Mute => ("Mute", vec![Op::Mark { id: id.clone(), clip: clip.clip, name: None, color: None, mute: Some(!clip.mute) }]),
                        _ => ("Remove", vec![Op::RemoveClip { id: id.clone(), clip: clip.clip }]),
                    };
                    actions.push(Action::Edit(format!("{what} a clip of {id}"), ops));
                }
                if self.tool == Tool::Cut && let Some(p) = r.hover_pos() {
                    ui.painter().vline(x_of(self.snapped(step_at(p.x), project)), rect.y_range(), Stroke::new(1.0, hue::ink()));
                }
                continue;
            }
            let this = (id.clone(), clip.clip);
            if r.clicked() && ui.input(|i| i.modifiers.command || i.modifiers.shift) && self.selected.is_some() {
                if self.selected.as_ref() == Some(&this) {
                    self.selected = self.also.pop();
                } else if chosen {
                    self.also.retain(|s| *s != this);
                } else {
                    self.also.push(this);
                }
            } else if r.clicked() || !chosen && (r.drag_started() || r.secondary_clicked()) {
                self.selected = Some(this);
                self.also.clear();
                self.chosen = Some(id.clone());
            }
            if r.double_clicked() {
                self.editing = Some((id.clone(), clip.clip));
            }
            if r.drag_started()
                && let Some(p) = ui.input(|i| i.pointer.press_origin())
            {
                let others = self.all(project).into_iter().filter(|(m, c)| m.id != *id || c.clip != clip.clip).map(|(m, c)| (m.id.clone(), c.clip, c.start)).collect();
                self.grab = Some(Grab { id: id.clone(), clip: clip.clone(), part: part_at(p.x), from: step_at(p.x), others, over: None });
            }
            if r.dragged()
                && let (Some(grab), Some(p)) = (&self.grab, r.interact_pointer_pos())
                && grab.id == *id
                && grab.clip.clip == clip.clip
            {
                let by = step_at(p.x) - grab.from;
                let old = &grab.clip;
                let least = SNAPS[self.snap].1.clamp(0.25, old.len.max(0.25));
                let mut with = Vec::new();
                let seconds = |from: f32, to: f32| (time.seconds(to as f64) - time.seconds(from as f64)) as f32;
                let op = match (grab.part, &old.content) {
                    (Part::Whole, _) => {
                        // all of them the same, and none before the song
                        let first = grab.others.iter().map(|o| o.2).fold(old.start, f32::min);
                        let by = (self.snapped(old.start + by, project) - old.start).max(-first);
                        with = grab.others.iter().map(|(id, n, start)| moved(id, *n, Some(start + by), None, None)).collect();
                        moved(id, clip.clip, Some(old.start + by), None, None)
                    }
                    (Part::End, content) => {
                        let mut len = (self.snapped(old.end() + by, project) - old.start).max(least);
                        if let (Content::Audio(s), None) = (content, old.cycle)
                            && let Some(take) = takes.get(&s.take)
                        {
                            len = len.min(project.steps_of(old.start, take.seconds() - s.offset));
                        }
                        moved(id, clip.clip, None, Some(len), None)
                    }
                    (Part::Start, Content::Audio(s)) => {
                        let first = project.steps_of(old.start, -s.before()) + old.start;
                        let start = self.snapped(old.start + by, project).max(first).min(old.end() - least);
                        moved(id, clip.clip, Some(start), Some(old.end() - start), Some(s.later(seconds(old.start, start))))
                    }
                    (Part::Start, Content::Notes(_)) => {
                        let new = old.starting(self.snapped(old.start + by, project).min(old.end() - least));
                        let Content::Notes(notes) = new.content else { continue };
                        Op::Clip { id: id.clone(), clip: clip.clip, start: Some(new.start), len: Some(new.len), cycle: None, notes: Some(notes), audio: None }
                    }
                };
                with.push(op);
                actions.push(Action::Drag(format!("Move a clip of {id}"), with));
            }
            if r.drag_stopped() && let Some(mut grab) = self.grab.take() {
                let copy = ui.input(|i| i.modifiers.command) && grab.part == Part::Whole && (grab.over.is_some() || clip.start != grab.clip.start);
                let over = grab.over.take();
                if copy || over.is_some() {
                    actions.push(Action::Drag(format!("Move a clip of {id}"), self.dropped(project, &grab, over, copy)));
                }
            }
            if let Content::Audio(sound) = &clip.content {
                self.fades(ui, rect, id, clip, sound, &time, actions);
            }
            r.context_menu(|ui| {
                if let Some(name) = named(ui, r.id.with("name"), clip.name.as_deref().unwrap_or("")) {
                    actions.push(Action::Edit(format!("Name a clip of {id}"), vec![Op::Mark { id: id.clone(), clip: clip.clip, name: Some(name), color: None, mute: None }]));
                }
                let all = self.all(project);
                ui.menu_button("Color", |ui| {
                    if let Some(color) = palette(ui, clip.color) {
                        actions.push(Action::Edit("Color of clips".into(), all.iter().map(|(m, c)| Op::Mark { id: m.id.clone(), clip: c.clip, name: None, color: Some(color), mute: None }).collect()));
                    }
                });
                if ui.button(if clip.mute { "Let it sound (Shift+M)" } else { "Mute (Shift+M)" }).clicked() {
                    actions.push(Action::Edit("Mute clips".into(), all.iter().map(|(m, c)| Op::Mark { id: m.id.clone(), clip: c.clip, name: None, color: None, mute: Some(!clip.mute) }).collect()));
                }
                let many = all.iter().any(|(m, c)| m.id == *id && c.clip != clip.clip) || clip.cycle.is_some();
                if !audio && many && ui.button(if clip.cycle.is_some() { "Join, with its repeats written (Ctrl+J)" } else { "Join (Ctrl+J)" }).clicked() {
                    actions.push(Action::Edit(format!("Join in {id}"), self.join(project)));
                }
                ui.separator();
                if let Content::Audio(sound) = &clip.content {
                    sound_menu(ui, id, clip, sound, actions);
                }
                if ui.button(if audio { "Edit its notes and its time" } else { "Edit the notes" }).clicked() {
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
                    ui.menu_button("Change", |ui| {
                        for (name, touch) in [("Twice as fast", Touch::Scale(0.5)), ("Twice as slow", Touch::Scale(2.0)), ("Backwards", Touch::Reverse), ("An octave up", Touch::Transpose(12)), ("An octave down", Touch::Transpose(-12)), ("Like a person", Touch::Loosen { time: 0.08, vel: 0.08 }), ("Until the next note", Touch::Legato { gap: 0.0 })] {
                            if ui.button(name).clicked() {
                                actions.push(Action::Edit(format!("Change a clip of {id}"), project.ops_to_touch(id, clip.clip, &[], touch)));
                            }
                        }
                    });
                }
                let split = project.ops_to_split(id, clip.clip, controller.step());
                if ui.add_enabled(!split.is_empty(), Button::new("Split where the song is")).clicked() {
                    actions.push(Action::Edit(format!("Split a clip of {id}"), split));
                }
                if ui.button("Copy").clicked() {
                    self.copy(ui, project, id, clip);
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
            controller.recording_shape(&module.id, |start, peaks| {
                let steps = project.steps_of(start, (peaks.len() * PEAK) as f32 / controller.sr);
                let rect = Rect::from_x_y_ranges(x_of(start)..=x_of(start + steps), lane.y_range()).shrink2(vec2(0.0, 1.0));
                ui.painter().rect_filled(rect, 2.0, hue::rgb(130, 40, 36));
                wave_shape(ui, rect, lane, hue::bright(), |a, b| {
                    let at = |k: f32| (k * peaks.len() as f32) as usize;
                    peaks.get(at(a)..at(b).max(at(a) + 1).min(peaks.len())).map_or(0.0, |p| p.iter().fold(0f32, |m, x| m.max(*x)))
                });
            });
        }
    }
}

fn name(ui: &mut Ui, rect: Rect, project: &Project, module: &Module, chosen: bool, other: Option<(Icon, &str, Action)>, controller: &Controller, actions: &mut Vec<Action>) {
    ui.painter().rect_filled(rect, 4.0, if chosen { hue::hot() } else { hue::rgb(35, 36, 40) });
    ui.painter().rect_filled(rect.with_max_x(rect.left() + 4.0), CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, color_of(module));
    // while it waits to record, what matters is what comes in
    let armed = module.spec().param("rec").is_some_and(|p| module.get(p) > 0.5);
    let level = match project.cable_to(&module.id, "in") {
        Some(from) if armed => controller.level(&from.from.module),
        None if armed => controller.heard(),
        _ => controller.level(&module.id),
    };
    // the buttons go beside the name, or under it if the track is tall
    let two = rect.height() > 50.0;
    let line = if two { rect.with_max_y(rect.top() + 30.0) } else { rect.with_max_y(rect.bottom() - if rect.height() > 32.0 { 6.0 } else { 3.0 }) };
    let count = [project.channel_of(&module.id).is_some(), module.spec().param("rec").is_some()].into_iter().filter(|c| *c).count() as f32 * 2.0 + other.is_some() as u8 as f32;
    let words = rect.with_max_x(rect.right() - if two { 6.0 } else { 8.0 + 22.0 * count });
    ui.painter().with_clip_rect(words.intersect(ui.clip_rect())).text(pos2(rect.left() + 12.0, line.center().y), Align2::LEFT_CENTER, module.title(), if chosen { look::strong(12.5) } else { FontId::proportional(12.5) }, if chosen { hue::bright() } else { hue::ink() });
    meter(ui, Rect::from_min_max(pos2(rect.left() + 12.0, rect.bottom() - 5.0), pos2(rect.right() - 6.0, rect.bottom() - 2.0)), level);
    let mut x = rect.right() - 4.0;
    let mut switch = |ui: &mut Ui, of: &Module, key: &str, letter: &str, color: Color32| {
        let Some(p) = of.spec().param(key) else { return };
        debug_assert!(matches!(p.scale, Scale::Choice(_)));
        let on = of.get(p) > 0.5;
        let spot = Rect::from_center_size(pos2(x - 10.0, if two { rect.top() + 42.0 } else { line.center().y }), vec2(20.0, 18.0));
        x -= 22.0;
        let r = ui.interact(spot, Id::unique(("track", &of.id, key)), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("track {} {key}", module.id)));
        ui.painter().rect_filled(spot, 4.0, if on { color } else if r.hovered() { hue::gray(72) } else { hue::pit() });
        text(ui, spot.center(), Align2::CENTER_CENTER, letter, 10.5, if on { hue::pit() } else { hue::dim() });
        if r.on_hover_text(p.label).clicked() {
            actions.push(Action::Edit(format!("{} of {}", p.label, module.id), vec![Op::set(&of.id, key, if on { 0.0 } else { 1.0 })]));
        }
    };
    if let Some(channel) = project.channel_of(&module.id) {
        switch(ui, channel, "solo", "S", hue::rgb(96, 200, 110));
        switch(ui, channel, "mute", "M", hue::rgb(226, 74, 58));
    }
    switch(ui, module, "monitor", "in", hue::lit());
    switch(ui, module, "rec", "R", hue::rgb(240, 60, 50));
    if let Some((icon, about, go)) = other {
        let spot = Rect::from_center_size(pos2(x - 10.0, if two { rect.top() + 42.0 } else { line.center().y }), vec2(20.0, 18.0));
        let r = ui.interact(spot, Id::unique(("track way", &module.id)), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("track {}: {}", module.id, about.to_lowercase())));
        look::icon(ui.painter(), Rect::from_center_size(spot.center(), Vec2::splat(13.0)), icon, if r.hovered() { hue::lit() } else { hue::dim() });
        if r.on_hover_text(format!("{about}. A double click on the name does it too")).clicked() {
            actions.push(go);
        }
    }
}

/// A track of a block sounds in a place, or it does not.
fn silence(project: &Project, place: u32, id: &str) -> Action {
    let mut mute = project.placed.iter().find(|p| p.place == place).map(|p| p.mute.clone()).unwrap_or_default();
    match mute.iter().position(|m| m == id) {
        Some(at) => _ = mute.remove(at),
        None => mute.push(id.into()),
    }
    Action::Edit(format!("Silence {id} in a block"), vec![Op::Place { place, block: None, start: None, len: None, offset: None, mute: Some(mute) }])
}

fn draw_notes(ui: &Ui, rect: Rect, ink: Color32, clip: &Clip, notes: &[prodigee_core::project::Note]) {
    let low = notes.iter().map(|n| n.pitch).min().unwrap_or(0) as f32;
    let high = notes.iter().map(|n| n.pitch).max().unwrap_or(0) as f32;
    // under its name, if there is room for both
    let area = Rect::from_min_max(rect.min + vec2(0.0, if clip.name.is_some() && rect.height() > 30.0 { 15.0 } else { 5.0 }), rect.max - vec2(0.0, 4.0));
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
            painter.rect_filled(mark, 0.0, ink.gamma_multiply(0.4 + 0.55 * n.vel));
        }
    }
}

/// `peak` gives the highest between two points of the width, from 0 to 1.
fn wave_shape(ui: &Ui, rect: Rect, lane: Rect, ink: Color32, peak: impl Fn(f32, f32) -> f32) {
    let seen = rect.intersect(lane).intersect(ui.clip_rect());
    let mut x = seen.left();
    while x < seen.right() && rect.width() > 1.0 {
        let k = |x: f32| ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let tall = (peak(k(x), k(x + 2.0)).min(1.0).powf(0.7) * rect.height() * 0.46).max(0.5);
        ui.painter().vline(x + 0.5, rect.center().y - tall..=rect.center().y + tall, Stroke::new(1.5, ink.gamma_multiply(0.78)));
        x += 2.0;
    }
}

fn draw_take(ui: &Ui, rect: Rect, lane: Rect, ink: Color32, clip: &Clip, sound: &Sound, take: &Take, time: &Time) {
    let gain = 10f32.powf(sound.gain / 20.0);
    let start = time.seconds(clip.start as f64);
    let long = (time.seconds(clip.end() as f64) - start) as f32;
    wave_shape(ui, rect, lane, ink, |a, b| {
        let at = |k: f32| {
            let turn = clip.cycle.map_or(0.0, |c| (k * clip.len / c).floor() * c);
            let now = time.seconds((clip.start + k * clip.len) as f64) - time.seconds((clip.start + turn) as f64);
            ((sound.offset + now as f32) * take.sr / PEAK as f32) as usize
        };
        let from = at(a);
        let to = (at(b).max(from) + 1).min(take.peaks.len());
        let t = a * long;
        let fade = |t: f32, long: f32| if long > 0.0 { (t / long).clamp(0.0, 1.0) } else { 1.0 };
        take.peaks.get(from..to).map_or(0.0, |p| p.iter().fold(0f32, |m, x| m.max(*x))) * gain * fade(t, sound.fade_in) * fade(long - t, sound.fade_out)
    });
}

/// A lane of values along the song: a knob, or the tempo.
struct Curve<'a> {
    key: String,
    title: String,
    below: String,
    p: &'static Param,
    points: &'a [Point],
    put: Box<dyn Fn(&[Point]) -> Vec<Op> + 'a>,
}

impl Sequencer {
    /// Two handles in the top corners of a clip of sound.
    #[allow(clippy::too_many_arguments)]
    fn fades(&self, ui: &mut Ui, rect: Rect, id: &str, clip: &Clip, sound: &Sound, time: &Time, actions: &mut Vec<Action>) {
        if rect.width() < 40.0 {
            return;
        }
        let long = (time.seconds(clip.end() as f64) - time.seconds(clip.start as f64)) as f32;
        let per = long / rect.width();
        for (name, value, side) in [("fade in", sound.fade_in, 1.0), ("fade out", sound.fade_out, -1.0)] {
            let edge = if side > 0.0 { rect.left() } else { rect.right() };
            let x = edge + side * (value / per).min(rect.width());
            let spot = Rect::from_center_size(pos2(x + side * 8.0, rect.top() + 6.0), vec2(11.0, 11.0));
            let r = ui.interact(spot, Id::unique((name, id, clip.clip)), Sense::drag());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} clip {} {name}", clip.clip)));
            let hot = r.hovered() || r.dragged();
            if value > 0.0 {
                ui.painter().line_segment([pos2(edge, rect.bottom()), pos2(x, rect.top())], Stroke::new(1.0, hue::ink()));
            }
            if hot || value > 0.0 {
                ui.painter().rect_filled(spot.shrink(2.0), 2.0, if hot { hue::lit() } else { hue::ink() });
            }
            if r.dragged() {
                let by = r.drag_delta().x * side * per;
                let new = (value + by).clamp(0.0, long);
                let sound = if side > 0.0 { Sound { fade_in: new, ..sound.clone() } } else { Sound { fade_out: new, ..sound.clone() } };
                actions.push(Action::Drag(format!("Fade of {id}"), vec![moved(id, clip.clip, None, None, Some(sound))]));
            }
            if hot {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                text(ui, spot.center() + vec2(side * 10.0, 0.0), if side > 0.0 { Align2::LEFT_CENTER } else { Align2::RIGHT_CENTER }, format!("{value:.2} s"), 10.0, hue::lit());
            }
        }
    }

    /// What the whole song has in a moment: names, bars, tempo and holes.
    fn ruler_menu(&self, r: &Response, project: &Project, step_at: &dyn Fn(f32) -> f32, actions: &mut Vec<Action>) {
        let spot = r.id.with("menu");
        if r.secondary_clicked() && let Some(p) = r.interact_pointer_pos() {
            r.ctx.data_mut(|d| d.insert_temp(spot, step_at(p.x)));
        }
        r.context_menu(|ui| {
            let raw: f32 = ui.data(|d| d.get_temp(spot)).unwrap_or(0.0);
            let bars = project.bars();
            let (at, here) = (self.snapped(raw, project), bars.nearest(raw as f64) as f32);
            let bar = bars.place(here as f64).0;
            ui.label(RichText::new(format!("Bar {bar}")).color(hue::dim()));
            let marker = project.markers.iter().position(|m| (m.step - raw).abs() < bars.meter(raw as f64).bar() as f32 * 0.5);
            ui.menu_button(if marker.is_some() { "Name of this part" } else { "Name this part" }, |ui| {
                let old = marker.map_or("", |i| project.markers[i].name.as_str());
                if let Some(name) = named(ui, spot.with("name"), old) {
                    let mut markers = project.markers.clone();
                    match marker {
                        Some(i) if name.trim().is_empty() => { markers.remove(i); }
                        Some(i) => markers[i].name = name,
                        None => markers.push(Marker { step: at, name }),
                    }
                    actions.push(Action::Edit("Names of the song".into(), vec![Op::Markers { markers }]));
                }
            });
            ui.menu_button("Bars of", |ui| {
                for (beats, unit) in [(4, 4), (3, 4), (2, 4), (5, 4), (6, 8), (7, 8), (9, 8), (12, 8)] {
                    if ui.button(format!("{beats}/{unit}")).clicked() {
                        let mut meters: Vec<Meter> = project.meters.iter().filter(|m| m.step != here).copied().collect();
                        meters.push(Meter { step: here, beats, unit });
                        actions.push(Action::Edit("Bars".into(), vec![Op::Meters { meters }]));
                    }
                }
                if !project.meters.is_empty() && ui.button("Take away all the changes").clicked() {
                    actions.push(Action::Edit("Bars".into(), vec![Op::Meters { meters: Vec::new() }]));
                }
            });
            if ui.button("Change the tempo from here").on_hover_text("It gets a lane with points, over the tracks").clicked() {
                let now = project.time().bpm(at as f64) as f32;
                let mut points = project.tempos.clone();
                if points.is_empty() {
                    points.push(Point { step: 0.0, value: now });
                }
                points.push(Point { step: at, value: now });
                actions.push(Action::Edit("Tempo".into(), vec![Op::Tempos { points }]));
            }
            ui.separator();
            ui.menu_button("Open a hole of", |ui| {
                for n in [1, 2, 4, 8, 16] {
                    if ui.button(format!("{n} {}", if n == 1 { "bar" } else { "bars" })).clicked() {
                        let long = bars.step(bar - 1 + n) as f32 - here;
                        actions.push(Action::Edit("Open a hole in the song".into(), project.ops_to_open(here, long)));
                    }
                }
            });
            let l = project.looping;
            if ui.button("Remove the part of the loop").on_hover_text("From all of the tracks, and what comes after closes the hole").clicked() {
                actions.push(Action::Edit("Remove a part of the song".into(), project.ops_to_close(l.start, l.end)));
            }
        });
    }
}

/// How a clip of sound is played, and what can be done to it.
fn sound_menu(ui: &mut Ui, id: &str, clip: &Clip, sound: &Sound, actions: &mut Vec<Action>) {
    let mut new = sound.clone();
    ui.horizontal(|ui| {
        ui.label("Gain");
        called(ui.add(DragValue::new(&mut new.gain).range(-60.0..=24.0).speed(0.1).fixed_decimals(1).suffix(" dB")), "Gain of the clip");
    });
    ui.horizontal(|ui| {
        ui.label("Fades");
        called(ui.add(DragValue::new(&mut new.fade_in).range(0.0..=60.0).speed(0.01).fixed_decimals(2).suffix(" s")), "Fade in");
        called(ui.add(DragValue::new(&mut new.fade_out).range(0.0..=60.0).speed(0.01).fixed_decimals(2).suffix(" s")), "Fade out");
    });
    if new != *sound {
        actions.push(Action::Drag(format!("Sound of a clip of {id}"), vec![moved(id, clip.clip, None, None, Some(new))]));
    }
    if !sound.versions.is_empty() {
        ui.menu_button("Versions", |ui| {
            for n in 0..sound.versions.len() {
                if ui.selectable_label(sound.version() == Some(n), format!("Version {}", n + 1)).clicked()
                    && let Some(new) = sound.with_version(n)
                {
                    actions.push(Action::Edit(format!("Version {} of a clip of {id}", n + 1), vec![moved(id, clip.clip, None, None, Some(new))]));
                }
            }
            ui.separator();
            if ui.button("Keep only this one").clicked() {
                actions.push(Action::Edit(format!("One version in a clip of {id}"), vec![moved(id, clip.clip, None, None, Some(Sound { versions: Vec::new(), ..sound.clone() }))]));
            }
        }).response.on_hover_text("Cut the clip where you want, and choose for each part the best of the times that it was recorded");
    }
    if ui.button("Key, chords and tempo…").on_hover_text("Listens to it, and says what can be done with that").clicked() {
        actions.push(Action::Hear(Some((id.into(), clip.clip))));
        ui.close();
    }
    let mut ask = |ui: &mut Ui, name: &str, what: Rework| {
        if ui.button(name).clicked() {
            actions.push(Action::Rework(id.into(), clip.clip, what));
        }
    };
    ui.menu_button("Time", |ui| {
        ask(ui, "To the tempo of the song", Rework::Fit);
        for (name, k) in [("Half as long", 0.5), ("2/3 as long", 2.0 / 3.0), ("3/4 as long", 0.75), ("4/3 as long", 4.0 / 3.0), ("3/2 as long", 1.5), ("Twice as long", 2.0)] {
            ask(ui, name, Rework::Stretch(k, 0.0));
        }
    });
    ui.menu_button("Pitch", |ui| {
        for semi in [12, 7, 5, 4, 3, 2, 1, -1, -2, -3, -4, -5, -7, -12] {
            ask(ui, &format!("{semi:+} semitones"), Rework::Stretch(1.0, semi as f64));
        }
    });
    ask(ui, "Backwards", Rework::Reverse);
    ask(ui, "As loud as it can be", Rework::Normalize);
}

/// The menu of a track: its name, its color, how it plays and copies of it.
fn track_menu(ui: &mut Ui, project: &Project, module: &Module, actions: &mut Vec<Action>) {
    let id = &module.id;
    let track = |name, color, groove| Op::Track { id: id.clone(), name, color, groove };
    if let Some(name) = named(ui, Id::unique(("track name", id)), module.name.as_deref().unwrap_or("")) {
        actions.push(Action::Edit(format!("Name of {id}"), vec![track(Some(name), None, None)]));
    }
    ui.menu_button("Color", |ui| {
        if let Some(color) = palette(ui, module.color) {
            actions.push(Action::Edit(format!("Color of {id}"), vec![track(None, Some(color), None)]));
        }
    });
    if module.spec().track == Track::Notes {
        ui.separator();
        ui.label(RichText::new("Groove").color(hue::dim()));
        let mut g = module.groove;
        let mut own = g.swing.is_some();
        ui.horizontal(|ui| {
            if ui.checkbox(&mut own, "Its own swing").changed() {
                g.swing = own.then_some(project.swing);
            }
            if let Some(swing) = &mut g.swing {
                called(ui.add(DragValue::new(swing).range(0.0..=1.0).speed(0.005).fixed_decimals(2)), "Swing of the track");
            }
        });
        for (name, value, range, about) in [
            ("Behind", &mut g.late, -1.0..=1.0, "Steps that it goes after the others, or before them"),
            ("Loose", &mut g.loose, 0.0..=1.0, "How far each note falls from its place"),
            ("Accent", &mut g.accent, 0.0..=1.0, "Louder on the beats, softer between them"),
        ] {
            ui.horizontal(|ui| {
                called(ui.add(DragValue::new(value).range(range).speed(0.005).fixed_decimals(2)), name);
                ui.label(name).on_hover_text(about);
            });
        }
        if g != module.groove {
            actions.push(Action::Drag(format!("Groove of {id}"), vec![track(None, None, Some(g))]));
        }
    }
    ui.separator();
    if ui.button("See it in the rack").clicked() {
        actions.push(Action::Show(id.clone()));
    }
    if project.channel_of(id).is_some() && ui.button("See it in the mixer").clicked() {
        actions.push(Action::Strip(id.clone()));
    }
    ui.separator();
    if ui.button("Duplicate").on_hover_text("With its clips, its players and its channel").clicked() {
        actions.push(Action::Edit(format!("Duplicate {id}"), project.ops_to_duplicate(id)));
    }
    if module.spec().track == Track::Notes && ui.button("Turn it into audio").on_hover_text("What it plays, before the desk, in a new audio track").clicked() {
        actions.push(Action::Bounce(id.clone()));
    }
    if ui.button("Remove").clicked() {
        actions.push(Action::Edit(format!("Remove {id}"), project.ops_to_remove(id)));
    }
}

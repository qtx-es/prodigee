//! The rack: knobs on the front, cables on the back. Everything is drawn from
//! the catalog, so a new module needs nothing here.

use crate::dress;
use crate::hue;
use crate::picture;
use crate::hand::{self, Now};
use crate::look;
use crate::room;
use crate::screen;
use crate::widgets::*;
use eframe::egui::epaint::CubicBezierShape;
use eframe::egui::*;
use prodigee_core::catalog::{Param, Place, Port, Scale, SignalKind, Spec};
use prodigee_core::live::Controller;
use prodigee_core::ops::Op;
use prodigee_core::library;
use prodigee_core::take::Takes;
use prodigee_core::project::{Module, OUT, PortRef, Project};
use std::collections::HashMap;

/// It grows up to `WIDEST` if there is room, so that it is shorter.
const WIDTH: f32 = 860.0;
const WIDEST: f32 = 1200.0;
const EAR: f32 = 16.0;
const HEAD: f32 = 28.0;
const CELL: Vec2 = vec2(52.0, 54.0);
const GROUP_HEAD: f32 = 17.0;
const GAP: f32 = 6.0;

/// What the person did, to be applied once everything is drawn.
pub enum Action {
    Edit(String, Vec<Op>),
    /// Joins the previous one until the mouse is released.
    Drag(String, Vec<Op>),
    Preview(String, u8),
    /// The track where things go is that of this module.
    Choose(String),
    /// The tracks show a block, or the song.
    Look(Option<u32>),
    /// Give an equalizer the balance of another module or of a recording.
    Match(String, String),
    /// Find the key, the chords and the tempo of a clip of sound, or of the song.
    Hear(Option<(String, u32)>),
    /// Set the end of the chain by listening to the song, for this loudness.
    Finish(String, f32),
    /// Hear only a part of a module, or all of it with 0.
    Listen(String, usize),
    /// Write in the clips of an instrument what its players do.
    WriteDown(String),
    /// The next control that is moved in the MIDI controller will move this knob.
    Learn(String, String),
    /// Turn what a module plays into audio.
    Bounce(String),
    /// The notes of a clip of audio go to other places. With what was heard in it.
    Shape(String, u32, prodigee_core::melody::Shape, std::sync::Arc<prodigee_core::melody::Melody>),
    /// Make another sound of that of a clip.
    Rework(String, u32, crate::sequencer::Rework),
    /// The equalizer of a channel over the desk, which is added if it has none.
    Equalizer(String),
    /// An effect in a send of the desk: its kind, which send, and the channel that asks for it.
    Share(&'static str, usize, Option<String>),
    /// Bring a module to view in the rack.
    Show(String),
    /// A plugin that broke, with what the song has of it.
    Restart(String),
    /// Open or close the window of a plugin.
    Window(String),
    /// Keep in a file the chain of a module, or put one that was kept.
    Keep(String),
    /// Files that were dropped on a track, from a step on.
    Import(Vec<std::path::PathBuf>, Option<String>, f32),
    /// Choose files for a sampler, or these that were dropped on it, for the
    /// part of it that is chosen.
    Sample(String, Vec<std::path::PathBuf>, usize),
    /// Bring the voices that sing aside to this computer, or stop bringing them.
    Voices(bool),
    /// A sound of the library of recorded instruments, in a module or in a new one.
    Library(Option<String>, &'static str),
    /// Bring the strip of a module to view in the desk.
    Strip(String),
    /// Bring the track of a module to view in the sequencer.
    Track(String),
}

/// The files that were let go over the window now.
pub fn dropped(i: &InputState) -> Vec<std::path::PathBuf> {
    i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect()
}

#[derive(Default)]
pub struct Rack {
    pub back: bool,
    /// Only the equalizers, as big as they fit.
    pub equalizers: bool,
    /// Those of which only the name is seen.
    folded: std::collections::HashSet<String>,
    /// The end of a cable that is not in the hand, and whether it is an output.
    cable: Option<(PortRef, bool, SignalKind)>,
    /// One that is new: it is brought to view.
    pub bring: Option<String>,
    /// The module that is dragged to another place.
    moving: Option<String>,
    /// The track that was chosen the last time: another one is brought to view.
    seen: Option<String>,
}

/// The recorded instruments, by families. Only those that `fits` says.
pub fn library_menu(ui: &mut Ui, now: Option<&str>, fits: impl Fn(&library::Sound) -> bool) -> Option<&'static str> {
    let mut chosen = None;
    for group in library::groups() {
        let sounds = || library::library().sounds.iter().filter(|s| s.group == group && fits(s));
        if sounds().next().is_none() {
            continue;
        }
        ui.menu_button(group, |ui| {
            for s in sounds() {
                let by: Vec<_> = s.credits.iter().filter_map(|c| library::library().credits.get(c)).map(|c| format!("{} by {}, {}", c.name, c.author, c.license)).collect();
                if ui.selectable_label(now == Some(&s.key), &s.title).on_hover_text(format!("{}\n\n{}", s.about, by.join("\n"))).clicked() {
                    chosen = Some(s.key.as_str());
                    ui.close();
                }
            }
        });
    }
    if library::library().sounds.is_empty() {
        ui.label(RichText::new("Its folder `library` goes beside the program").color(hue::dim()));
    }
    chosen
}

struct Group {
    params: std::ops::Range<usize>,
    rect: Rect,
    /// Its knobs go one under the other.
    strip: bool,
    /// It draws what its knobs do.
    picture: bool,
    /// All of its knobs are as wide as this.
    even: Option<f32>,
}

/// Places the groups in rows. Those of many equal groups go as the strips of a
/// mixer, one next to the other.
fn layout(spec: &Spec, page: usize, wide: f32) -> (Vec<Group>, f32) {
    let above = screen::height(spec);
    if screen::whole(spec) {
        return (Vec::new(), above);
    }
    if spec.plugin.is_some() {
        return even(spec, page, above, wide);
    }
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    for (i, p) in spec.params.iter().enumerate() {
        match ranges.last_mut() {
            Some(r) if spec.params[r.start].group == p.group => r.end = i + 1,
            _ => ranges.push(i..i + 1),
        }
    }
    ranges.retain(|r| !screen::drawn(spec, spec.params[r.start].group, page));
    let room = wide - 2.0 * EAR - 2.0 * GAP;
    // in rows, each group in the first one where it fits
    let tall = CELL.y + GROUP_HEAD;
    let mut free: Vec<f32> = Vec::new();
    let mut groups = Vec::new();
    // some have a picture beside their knobs
    let drawn = |params: &std::ops::Range<usize>| if picture::of(&spec.params[params.clone()]).is_some() && spec.kind != "filter" { picture::WIDE + 4.0 } else { 0.0 };
    let mut place = |params: std::ops::Range<usize>| {
        let picture = drawn(&params) > 0.0;
        let wide = spec.params[params.clone()].iter().map(cell_wide).sum::<f32>() + 8.0 + drawn(&params);
        let row = free.iter().position(|x| x + wide <= room).unwrap_or_else(|| {
            free.push(0.0);
            free.len() - 1
        });
        groups.push(Group { params, rect: Rect::from_min_size(pos2(free[row], above + row as f32 * (tall + GAP)), vec2(wide, tall)), strip: false, even: None, picture });
        free[row] += wide + GAP;
    };
    for r in ranges.iter().cloned() {
        // one that is longer than a row is cut in two
        let mut from = r.start;
        let mut wide = 8.0 + drawn(&r);
        for i in r.clone() {
            let cell = cell_wide(&spec.params[i]);
            if wide + cell > room {
                place(from..i);
                (from, wide) = (i, 8.0);
            }
            wide += cell;
        }
        place(from..r.end);
    }
    // in as many rows, but without one alone in the last
    let wides: Vec<f32> = groups.iter().map(|g: &Group| g.rect.width()).collect();
    if free.len() > 1 && let Some(cuts) = balanced(&wides, free.len(), room) {
        groups.sort_by_key(|g| g.params.start);
        let mut n = 0;
        for (row, end) in cuts.into_iter().enumerate() {
            free[row] = 0.0;
            while n < end {
                let wide = groups[n].rect.width();
                groups[n].rect = Rect::from_min_size(pos2(free[row], above + row as f32 * (tall + GAP)), vec2(wide, tall));
                free[row] += wide + GAP;
                n += 1;
            }
        }
    }
    let rows = free.len() as f32 * (tall + GAP) - GAP;
    // or as the strips of a mixer, if they are not taller
    let wide = room / ranges.len() as f32;
    let most = ranges.iter().map(|r| r.len()).max().unwrap_or(0) as f32 * CELL.y + GROUP_HEAD;
    if ranges.len() >= 6 && wide >= CELL.x && (spec.kind.starts_with("mixer") || most <= rows && spec.params.iter().all(|p| cell_wide(p) <= wide)) {
        let groups = ranges.into_iter().enumerate().map(|(i, params)| Group { params, rect: Rect::from_min_size(pos2(i as f32 * wide, above), vec2(wide - 4.0, most)), strip: true, even: None, picture: false });
        return (groups.collect(), most + above);
    }
    // each row as wide as the module, or almost
    let row_of = |g: &Group| ((g.rect.top() - above) / (tall + GAP)).round() as usize;
    let pictured: Vec<usize> = groups.iter().filter(|g| g.picture).map(row_of).collect();
    for g in &mut groups {
        let row = row_of(g);
        // pictures can take all that is left; knobs that are too far apart are lost
        let k = (room / (free[row] - GAP)).clamp(1.0, if pictured.contains(&row) { 2.4 } else { 2.0 });
        (g.rect.min.x, g.rect.max.x) = (g.rect.min.x * k, g.rect.max.x * k);
    }
    (groups, above + rows.max(0.0))
}

/// Where each row ends, in the order that things have, so that all the rows are
/// as full as they can be; nothing if they do not fit in so many.
fn balanced(wides: &[f32], rows: usize, room: f32) -> Option<Vec<usize>> {
    let n = wides.len();
    // for each number of rows and of things, how much is left and where the last row starts
    let mut best = vec![vec![(f32::INFINITY, 0usize); n + 1]; rows + 1];
    best[0][0].0 = 0.0;
    for row in 1..=rows {
        for end in 1..=n {
            let mut long = -GAP;
            for start in (0..end).rev() {
                long += wides[start] + GAP;
                if long > room {
                    break;
                }
                let left = best[row - 1][start].0 + (room - long).powi(2);
                if left < best[row][end].0 {
                    best[row][end] = (left, start);
                }
            }
        }
    }
    if best[rows][n].0.is_infinite() {
        return None;
    }
    let mut ends = vec![n];
    for row in (2..=rows).rev() {
        ends.push(best[row][*ends.last()?].1);
    }
    ends.reverse();
    Some(ends)
}

/// How many knobs of a plugin are seen at once. They can have thousands.
pub const PAGE: usize = 24;

/// Two rows of knobs, all of them as wide: the names are of others and can be
/// of any length.
fn even(spec: &Spec, page: usize, above: f32, whole: f32) -> (Vec<Group>, f32) {
    let wide = (whole - 2.0 * EAR - 2.0 * GAP) / (PAGE / 2) as f32;
    let tall = CELL.y + GROUP_HEAD;
    let mut groups: Vec<Group> = Vec::new();
    for (n, i) in (page * PAGE..spec.params.len().min((page + 1) * PAGE)).enumerate() {
        let (row, column) = (n / (PAGE / 2), n % (PAGE / 2));
        match groups.last_mut().filter(|g| column > 0 && spec.params[g.params.start].group == spec.params[i].group) {
            Some(g) => {
                g.params.end = i + 1;
                g.rect.max.x += wide;
            }
            None => groups.push(Group { params: i..i + 1, rect: Rect::from_min_size(pos2(column as f32 * wide, above + row as f32 * (tall + GAP)), vec2(wide - 3.0, tall)), strip: false, even: Some(wide), picture: false }),
        }
    }
    // the same for all of its pages
    let rows = spec.params.len().min(PAGE).div_ceil(PAGE / 2) as f32;
    (groups, above + (rows * (tall + GAP) - GAP).max(0.0))
}

/// A list needs room for its longest name.
fn cell_wide(p: &Param) -> f32 {
    match p.scale {
        Scale::Choice(names) => names.iter().map(|n| n.chars().count() as f32 * 6.2 + 14.0).fold(CELL.x, f32::max).min(116.0),
        _ => CELL.x.max(p.label.chars().count() as f32 * 5.7 + 4.0),
    }
}

fn height(module: &Module, back: bool, wide: f32) -> f32 {
    // the back has only its connectors, so that many are seen at once
    if back {
        return HEAD + 60.0 + 2.0 * GAP;
    }
    if module.spec().place == Place::Desk {
        return HEAD;
    }
    HEAD + layout(module.spec(), screen::side(module), wide).1 + 2.0 * GAP
}

fn cable_color(from: &PortRef, signal: SignalKind) -> Color32 {
    let audio = [
        hue::rgb(214, 72, 58),
        hue::rgb(226, 148, 48),
        hue::rgb(208, 92, 140),
        hue::rgb(190, 110, 66),
        hue::rgb(228, 196, 92),
    ];
    match signal {
        SignalKind::Audio => audio[from.module.bytes().map(|b| b as usize).sum::<usize>() % audio.len()],
        SignalKind::Cv => hue::rgb(158, 112, 220),
        SignalKind::Notes => hue::rgb(96, 190, 150),
    }
}

impl Rack {
    pub fn show(&mut self, ui: &mut Ui, project: &Project, takes: &Takes, controller: &Controller, chosen: Option<&str>) -> Vec<Action> {
        let mut actions = Vec::new();
        let bring = self.bring.take();
        let new = bring.as_deref().or(chosen.filter(|c| self.seen.as_deref() != Some(c)));
        self.seen = chosen.map(str::to_string);
        ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            let shown: Vec<usize> = (0..project.modules.len()).filter(|i| !self.equalizers || project.modules[*i].kind == "equalizer").collect();
            let wide = if self.equalizers { (ui.available_width() - 16.0).clamp(WIDTH, 1500.0) } else { (ui.available_width() - 40.0).clamp(WIDTH, WIDEST).round() };
            let room = (ui.available_height() - 16.0) / shown.len().max(1) as f32 - 4.0;
            let heights: Vec<f32> = shown.iter().map(|i| if self.folds(&project.modules[*i]) { HEAD } else { height(&project.modules[*i], self.back, wide) }).map(|h| if self.equalizers { room.clamp(h, 1.8 * h) } else { h }).collect();
            if shown.is_empty() {
                ui.centered_and_justified(|ui| ui.label(RichText::new("There is no equalizer in the rack: choose a track and add one").color(hue::dim())));
                return;
            }
            let total = heights.iter().sum::<f32>() + 4.0 * heights.len() as f32 + 40.0;
            let (space, _) = ui.allocate_exact_size(vec2(ui.available_width().max(wide), total), Sense::hover());
            let mut top = pos2((space.center().x - wide / 2.0).round(), space.top() + 8.0);
            let mut jacks = HashMap::new();
            let mut places = Vec::new();
            let along = chosen.map(|c| project.along(c)).unwrap_or_default();
            for (at, tall) in shown.into_iter().zip(heights) {
                let module = &project.modules[at];
                let rect = Rect::from_min_size(top, vec2(wide, tall));
                top.y += tall + 4.0;
                places.push(rect);
                if new == Some(module.id.as_str()) && !ui.clip_rect().contains_rect(rect) {
                    ui.scroll_to_rect(rect.expand(8.0), Some(Align::TOP));
                }
                // the back is needed whole, for the cables
                if !self.back && !ui.is_rect_visible(rect) {
                    continue;
                }
                // while it is drawn, the lights are its own
                let _worn = hue::put_on(&module.kind);
                let face = self.case(ui, rect, at, project, controller, chosen, along.contains(&module.id.as_str()), &mut actions);
                if !self.back {
                    menus(ui, rect, module, project, takes, &mut actions);
                }
                if self.folds(module) {
                    continue;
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
            self.drag(ui, project, &places, &mut actions);
        });
        actions
    }

    /// Whatever was folded, it is going to be seen.
    pub fn unfold(&mut self, id: &str) {
        self.folded.remove(id);
    }

    /// The back is always whole, for its cables.
    fn folds(&self, module: &Module) -> bool {
        !self.back && !self.equalizers && self.folded.contains(&module.id)
    }

    /// The one that is dragged by its head: where it would go, and there it goes.
    fn drag(&mut self, ui: &mut Ui, project: &Project, places: &[Rect], actions: &mut Vec<Action>) {
        let Some(id) = &self.moving else { return };
        let (at, pointer) = (project.modules.iter().position(|m| m.id == *id), ui.input(|i| i.pointer.latest_pos()));
        let (Some(at), Some(pointer), false) = (at, pointer, ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))) else {
            self.moving = None;
            return;
        };
        let gap = places.iter().position(|r| pointer.y < r.center().y).unwrap_or(places.len());
        let goes = gap != at && gap != at + 1;
        if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) {
            if goes {
                actions.push(Action::Edit(format!("Move {id}"), vec![Op::Move { id: id.clone(), index: if gap > at { gap - 1 } else { gap } }]));
            }
            self.moving = None;
            return;
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        ui.painter().rect_filled(places[at], 6.0, hue::deep().gamma_multiply(0.6));
        if goes {
            let y = places.get(gap).map_or(places[places.len() - 1].bottom() + 2.0, |r| r.top() - 2.0);
            let (left, right) = (places[at].left(), places[at].right());
            ui.painter().hline(left..=right, y, Stroke::new(3.0, hue::lit()));
            for x in [left, right] {
                ui.painter().circle_filled(pos2(x, y), 5.0, hue::lit());
            }
        }
        // near the edges, the rest of the rack comes
        let view = ui.clip_rect();
        let over = (view.top() + 48.0 - pointer.y).max(0.0) - (pointer.y - view.bottom() + 48.0).max(0.0);
        if over != 0.0 {
            ui.scroll_with_delta(vec2(0.0, over.clamp(-60.0, 60.0) * 0.35));
            ui.ctx().request_repaint();
        }
        let module = &project.modules[at];
        let [r, g, b] = module.spec().color;
        let above = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("moving")));
        let words = above.layout_no_wrap(module.title().to_string(), look::strong(13.0), hue::bright());
        let card = Rect::from_min_size(pointer + vec2(12.0, -HEAD / 2.0), vec2(words.size().x + 28.0, HEAD));
        above.rect(card, 5.0, look::mix(hue::own(r, g, b), hue::rgb(40, 42, 47), 0.3), Stroke::new(1.0, hue::lit()), StrokeKind::Inside);
        above.galley(pos2(card.left() + 14.0, card.center().y - words.size().y / 2.0), words, hue::bright());
    }

    /// The box, its name and its buttons. Returns the space that is left. `along`
    /// if the track that is chosen goes through it.
    #[allow(clippy::too_many_arguments)]
    fn case(&mut self, ui: &mut Ui, rect: Rect, at: usize, project: &Project, controller: &Controller, track: Option<&str>, along: bool, actions: &mut Vec<Action>) -> Rect {
        let module = &project.modules[at];
        let count = project.modules.len();
        let spec = module.spec();
        let id = &module.id;
        let chosen = track == Some(id.as_str());
        let [r, g, b] = spec.color;
        let own = hue::own(r, g, b);
        // quiet, so that the eye goes to what is lit
        let color = if self.back { hue::rgb(44, 46, 50) } else { look::mix(own, hue::rgb(40, 42, 46), 0.8) };
        let folds = !self.back && !self.equalizers && spec.place != Place::Desk;
        let light = hue::light();
        let worn = hue::dress();
        if let Some(d) = worn {
            dress::case(ui.painter(), d, rect, EAR, HEAD, chosen, self.back);
        } else if light {
            pane(ui, rect, own, HEAD, chosen);
        } else {
            ui.painter().rect_filled(rect, 6.0, hue::case());
        }
        let solid = !light && worn.is_none();
        for x in if !solid { Vec::new() } else { vec![rect.left() + EAR / 2.0, rect.right() - EAR / 2.0] } {
            for y in if rect.height() < 50.0 { vec![rect.center().y] } else { vec![rect.top() + 14.0, rect.bottom() - 14.0] } {
                ui.painter().rect_filled(Rect::from_center_size(pos2(x, y), vec2(5.0, 9.0)), 2.5, hue::deep());
            }
        }
        let plate = rect.shrink2(vec2(EAR, 0.0));
        if solid {
            ui.painter().rect_filled(plate, 4.0, color);
        }
        let (head, face) = plate.split_top_bottom_at_y(plate.top() + HEAD);
        let round = CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 };
        if solid {
            ui.painter().rect_filled(head, if face.height() < 4.0 { CornerRadius::same(4) } else { round }, if self.back { shade(color, 0.7) } else { look::mix(own, hue::rgb(26, 27, 31), 0.5) });
            ui.painter().rect_filled(Rect::from_min_size(head.min, vec2(4.0, plate.height())), CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 }, look::mix(own, hue::bright(), 0.2));
        }
        if chosen && solid {
            ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.5, hue::lit().gamma_multiply(0.8)), StrokeKind::Outside);
        }
        if along {
            // a thread of light joins all that the chosen track goes through
            ui.painter().rect_filled(Rect::from_min_max(pos2(rect.left() - 8.0, rect.top() + 1.0), pos2(rect.left() - 5.5, rect.bottom() - 1.0)), 1.0, hue::lit().gamma_multiply(0.55));
        }
        // whatever is empty in it, under all of its controls
        let body = ui.interact(rect, Id::unique(("case body", id)), Sense::click());
        let strip = id == OUT || spec.kind == "channel" || project.channel_of(id).is_some();
        if !self.equalizers {
            // under its buttons, which are asked first
            let r = ui.interact(head, Id::unique(("case head", id)), Sense::drag());
            if r.drag_started_by(PointerButton::Primary) {
                self.moving = Some(id.clone());
            } else if r.hovered() && self.moving.is_none() && self.cable.is_none() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
        // on a plate the words are printed, and its lights would not be read
        let under = worn.map(|d| if self.back { d.behind() } else { d.top() });
        let print = under.map(dress::printed);
        let (strong, quiet, hot) = print.map_or((hue::bright(), hue::dim(), hue::lit()), |ink| (ink, look::mix(under.unwrap_or(ink), ink, 0.8), ink));
        if folds {
            let spot = Rect::from_center_size(head.left_center() + vec2(16.0, 0.0), Vec2::splat(18.0));
            let folded = self.folded.contains(id);
            let r = ui.interact(spot, Id::unique(("case fold", id)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {id}", if folded { "Unfold" } else { "Fold" })));
            look::icon(ui.painter(), spot.shrink(2.0), if folded { look::Icon::Right } else { look::Icon::Down }, if r.hovered() { hot } else { quiet });
            if r.on_hover_text(if folded { "Unfold" } else { "Fold" }).clicked() && !self.folded.remove(id) {
                self.folded.insert(id.clone());
            }
        }
        let mut start = if folds { 28.0 } else { 14.0 };
        if let Some(d) = worn {
            dress::sign(ui.painter(), Rect::from_center_size(head.left_center() + vec2(start + 9.0, 0.0), Vec2::splat(19.0)), d.sign, strong);
            start += 27.0;
        }
        let words = ui.painter().layout_no_wrap(module.title().to_string(), look::strong(13.0), strong);
        let x = start + words.size().x.min(150.0) + 8.0;
        let inside = ui.painter().with_clip_rect(head.with_max_x(head.left() + 246.0).intersect(ui.clip_rect()));
        inside.with_clip_rect(head.with_max_x(head.left() + start + 150.0).intersect(ui.clip_rect())).galley(pos2(head.left() + start, head.center().y - words.size().y / 2.0), words, strong);
        let mut said = false;
        if let Some(d) = worn.filter(|_| !self.back) {
            // where nothing else is
            let taken = if spec.sampler { 612.0 } else if spec.player() { 680.0 } else if module.kind == "audio" { 472.0 } else { 446.0 };
            let room = Rect::from_x_y_ranges(head.left() + taken..=head.right() - if spec.outputs.first().is_none_or(|p| p.signal == SignalKind::Audio) { 268.0 } else { 108.0 }, head.y_range());
            said = dress::title(ui.painter(), d, room, spec.title);
        }
        if !said {
            inside.text(head.left_center() + vec2(x, 0.5), Align2::LEFT_CENTER, spec.title, FontId::proportional(11.0), if worn.is_some() { quiet } else { hue::veil(130) });
        }

        let r = ui.interact(head.with_min_x(head.left() + start - 2.0).with_max_x(head.left() + x), Id::unique(("case name", id)), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} name")));
        if (r.clicked() || body.clicked()) && let Some(track) = project.track_of(id, track) {
            // it is where the hand is: the rack does not move
            self.seen = Some(track.id.clone());
            actions.push(Action::Choose(track.id.clone()));
        }
        let named = body.double_clicked() && body.interact_pointer_pos().is_some_and(|p| head.contains(p));
        if strip && (r.double_clicked() || named) {
            actions.push(Action::Strip(id.clone()));
        }
        let config = PopupCloseBehavior::CloseOnClickOutside;
        Popup::context_menu(&r).close_behavior(config).show(|ui| {
            if let Some(name) = crate::sequencer::named(ui, Id::unique(("module name", id)), module.name.as_deref().unwrap_or("")) {
                actions.push(Action::Edit(format!("Name of {id}"), vec![Op::Track { id: id.clone(), name: Some(name), color: None, groove: None }]));
            }
            if strip && ui.button("See it in the mixer").on_hover_text("A double click on its name does it too").clicked() {
                actions.push(Action::Strip(id.clone()));
                ui.close();
            }
            if project.track_of(id, track).is_some() && ui.button("See its track").clicked() {
                actions.push(Action::Track(id.clone()));
                ui.close();
            }
            ui.separator();
            let folded = self.folded.contains(id);
            if ui.button(if folded { "Unfold" } else { "Fold" }).on_hover_text("The arrow beside its name does it too").clicked() {
                if !self.folded.remove(id) {
                    self.folded.insert(id.clone());
                }
                ui.close();
            }
            if ui.button("Fold all the others").clicked() {
                self.folded = project.modules.iter().filter(|m| m.id != *id).map(|m| m.id.clone()).collect();
                ui.close();
            }
            if ui.button("Unfold all").clicked() {
                self.folded.clear();
                ui.close();
            }
            if *id != OUT {
                ui.separator();
                if ui.button("Duplicate").on_hover_text("With its clips and all of its chain").clicked() {
                    actions.push(Action::Edit(format!("Duplicate {id}"), project.ops_to_duplicate(id)));
                    ui.close();
                }
                if ui.button("Keep in a file…").on_hover_text("With the rest of its chain, its samples and the knobs that move it. File, Bring a patch, puts it in any song").clicked() {
                    actions.push(Action::Keep(id.clone()));
                    ui.close();
                }
            }
        });
        r.on_hover_text(if strip { "Click: its track. Double click: the mixer. Drag to move it. Right click for the rest" } else { "Drag to move it. Right click for the rest" });

        if spec.place == Place::Desk && !self.back {
            text(ui, head.left_center() + vec2(250.0, 0.5), Align2::LEFT_CENTER, "its controls are in the mixer", 10.5, if worn.is_some() { quiet } else { hue::faint() });
        }
        if spec.outputs.first().is_none_or(|p| p.signal == SignalKind::Audio) {
            let place = Rect::from_center_size(head.right_center() - vec2(150.0, 0.0), vec2(110.0, 6.0));
            if worn.is_some() {
                dress::along(ui, place.expand2(vec2(0.0, 5.0)), Id::unique(("needle", id)), controller.level(id));
            } else {
                meter(ui, place, controller.level(id));
            }
            // what a compressor is taking away
            let down = controller.reduction(id);
            if down > 0.1 {
                text(ui, head.right_center() - vec2(216.0, 0.0), Align2::RIGHT_CENTER, format!("−{down:.1} dB"), 10.0, hot);
            }
        }
        let button = |n: f32, which: look::Icon, name: &str, enabled: bool| {
            let rect = Rect::from_center_size(head.right_center() - vec2(14.0 + n * 22.0, 0.0), Vec2::splat(18.0));
            let r = ui.interact(rect, Id::unique(("case", id, name)), if enabled { Sense::click() } else { Sense::hover() });
            r.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, format!("{name} {id}")));
            let color = if !enabled { if worn.is_some() { quiet.gamma_multiply(0.3) } else { hue::veil(30) } } else if r.hovered() { hot } else { quiet };
            look::icon(ui.painter(), rect.shrink(2.0), which, color);
            r.on_hover_text(name).clicked()
        };
        if button(2.0, look::Icon::Up, "Move up", at > 0) {
            actions.push(Action::Edit(format!("Move {id}"), vec![Op::Move { id: id.clone(), index: at - 1 }]));
        }
        if button(1.0, look::Icon::Down, "Move down", at + 1 < count) {
            actions.push(Action::Edit(format!("Move {id}"), vec![Op::Move { id: id.clone(), index: at + 1 }]));
        }
        if id != OUT && button(0.0, look::Icon::Close, "Remove", true) {
            actions.push(Action::Edit(format!("Remove {id}"), project.ops_to_remove(id)));
        }
        if strip && (along || ui.rect_contains_pointer(head)) && button(3.0, look::Icon::Mixer, "See in the mixer", true) {
            actions.push(Action::Strip(id.clone()));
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
        let worn = hue::dress();
        if above > 0.0 && worn.is_some() {
            // what is drawn is behind a dark glass, whatever its plate is
            let glass = if screen::whole(spec) { face } else { face.with_max_y(face.top() + above - GAP) };
            ui.painter().rect(glass.expand(2.0), 5.0, hue::pit(), Stroke::new(1.5, Color32::from_black_alpha(150)), StrokeKind::Outside);
            ui.painter().hline(glass.x_range(), glass.bottom() + 4.0, Stroke::new(1.0, Color32::from_white_alpha(40)));
        }
        if spec.kind == "knobs" {
            targets(ui, face, module, project);
        }
        if above > 0.0 {
            // alone, it takes all that there is
            let area = if screen::whole(spec) { face } else { face.with_max_y(face.top() + above - GAP) };
            // while the view changes there can be no room for it
            if area.height() > (above - GAP) * 0.6 {
                screen::show(ui, area, module, project, takes, controller, actions);
            }
        }
        let (groups, _) = layout(spec, screen::page(ui, &module.id).max(screen::side(module)), face.width() + 2.0 * EAR + 2.0 * GAP);
        for group in groups {
            let rect = group.rect.translate(face.min.to_vec2());
            let params: &[Param] = &spec.params[group.params];
            let light = hue::light();
            if let Some(d) = worn {
                dress::frame(ui.painter(), d, rect, params[0].group, group.even.is_some());
            } else if light {
                // a line over them, that starts with the color of the module
                let [r, g, b] = spec.color;
                ui.painter().hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, hue::veil(20)));
                ui.painter().hline(rect.left()..=rect.left() + 14.0, rect.top() + 0.5, Stroke::new(1.0, hue::own(r, g, b)));
            } else {
                ui.painter().rect_filled(rect, 5.0, Color32::from_black_alpha(58));
            }
            if worn.is_some() {
            } else if light && group.even.is_none() {
                ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).text(rect.left_top() + vec2(1.0, 4.0), Align2::LEFT_TOP, params[0].group, look::strong(10.0), hue::faint());
            } else if group.even.is_none() {
                text(ui, rect.center_top() + vec2(0.0, 2.0), Align2::CENTER_TOP, params[0].group.to_uppercase(), 9.5, hue::veil(120));
            } else {
                ui.painter().with_clip_rect(rect).text(rect.left_top() + vec2(5.0, 2.0), Align2::LEFT_TOP, params[0].group.to_uppercase(), FontId::proportional(9.0), hue::dim());
            }
            let mut x = rect.left() + 4.0;
            let cells = params.iter().map(cell_wide).sum::<f32>();
            let mut k = (rect.width() - 8.0) / cells;
            if group.picture && let Some(picture) = picture::of(params) {
                k = ((rect.width() - 12.0 - picture::WIDE) / cells).clamp(0.9, 1.15);
                let area = Rect::from_min_max(pos2(x + 1.0, rect.top() + GROUP_HEAD), pos2(rect.right() - 8.0 - cells * k, rect.bottom() - 6.0));
                picture::show(ui, area, module, params, picture, Now::new(project, controller), actions);
                x = area.right() + 4.0;
            }
            for (i, p) in params.iter().enumerate() {
                let top = rect.top() + GROUP_HEAD;
                let cell = if let Some(wide) = group.even {
                    Rect::from_min_size(pos2(rect.left() + i as f32 * wide, top), vec2(wide - 3.0, CELL.y))
                } else if group.strip {
                    Rect::from_min_size(pos2(rect.left(), top + i as f32 * CELL.y), vec2(rect.width(), CELL.y))
                } else {
                    let wide = cell_wide(p) * k;
                    x += wide;
                    Rect::from_min_size(pos2(x - wide, top), vec2(wide, CELL.y))
                };
                control(ui, cell, module, p, Now::new(project, controller), actions);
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
                    ui.painter().circle_stroke(jack.pos, 12.0, Stroke::new(2.0, hue::lit()));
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
pub fn control(ui: &mut Ui, cell: Rect, module: &Module, p: &Param, now: Now, actions: &mut Vec<Action>) {
    let id = Id::unique(("param", &module.id, p.key));
    let name = format!("{} {}", module.id, p.key);
    let value = hand::shown(ui, id, module, p, now);
    let op = |v| vec![Op::set(&module.id, p.key, v)];
    let new = if matches!(p.scale, Scale::Choice(_)) {
        let new = selector(ui, cell, id, &name, p, value);
        actions.extend(new.map(|v| Action::Edit(format!("{} of {}", p.label, module.id), op(v))));
        new
    } else {
        let new = knob(ui, cell, id, &name, p, value, hue::cap());
        actions.extend(new.map(|v| Action::Drag(format!("{} of {}", p.label, module.id), op(v))));
        new
    };
    hand::menu(ui, id, cell, module, p, now, new, actions);
}

/// Over the knobs that move others, what each one moves.
fn targets(ui: &Ui, face: Rect, module: &Module, project: &Project) {
    let mut all = Vec::new();
    for p in module.spec().params {
        let mut names = project.links.iter().filter(|l| l.id == module.id && l.param == p.key).map(|l| {
            let label = project.module(&l.to).and_then(|m| m.spec().param(&l.key)).map_or("", |q| q.label);
            format!("{} {}", l.to, label.to_lowercase())
        }).peekable();
        if names.peek().is_some() {
            all.push(format!("{}: {}", p.label, names.collect::<Vec<_>>().join(", ")));
        }
    }
    let say = if all.is_empty() { "Right click on any knob of the rack to move it with these".to_string() } else { all.join("   ·   ") };
    let area = face.with_max_y(face.top() + 28.0);
    let lines = ui.painter().layout(say, FontId::proportional(10.5), if all.is_empty() { hue::dim() } else { hue::ink() }, area.width() - 8.0);
    ui.painter().with_clip_rect(area).galley(area.min + vec2(4.0, 2.0), lines, hue::ink());
}

/// In the head of a module, what it can start from: its presets and its sample.
fn menus(ui: &mut Ui, rect: Rect, module: &Module, project: &Project, takes: &Takes, actions: &mut Vec<Action>) {
    let spec = module.spec();
    let id = &module.id;
    if spec.player() {
        let first = project.cable_to(id, "notes").is_none();
        let last = project.cables.iter().any(|c| c.from.module == *id && c.from.port == "notes" && project.module(&c.to.module).is_some_and(|m| m.spec().player())).then(|| project.cables.iter().find(|c| c.from.module == *id && c.from.port == "notes")).flatten();
        let button = |x: f32, wide: f32, label: &str, enabled: bool, about: &str| {
            let r = Rect::from_center_size(pos2(rect.left() + x + wide / 2.0, rect.top() + HEAD / 2.0), vec2(wide, 18.0));
            let response = ui.interact(r, Id::unique((label, id)), if enabled { Sense::click() } else { Sense::hover() });
            response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, format!("{id} {label}")));
            ui.painter().rect_filled(r, 3.0, if hue::machine() { hue::pit().gamma_multiply(if enabled { 1.0 } else { 0.45 }) } else { Color32::from_black_alpha(if enabled { 130 } else { 50 }) });
            text(ui, r.center(), Align2::CENTER_CENTER, label, 10.0, if !enabled { hue::veil(60) } else if response.hovered() { hue::lit() } else { hue::ink() });
            response.on_hover_text(about).clicked()
        };
        if button(440.0, 52.0, "Sooner", !first, "Before the player that it comes after") {
            actions.push(Action::Edit(format!("Move {id}"), project.ops_to_play_sooner(id)));
        }
        if button(496.0, 52.0, "Later", last.is_some(), "After the next player")
            && let Some(cable) = last
        {
            actions.push(Action::Edit(format!("Move {id}"), project.ops_to_play_sooner(&cable.to.module)));
        }
        if let Some(instrument) = project.instrument_of(id)
            && button(552.0, 116.0, "Write in the track", true, "Puts in the clips the notes that the players give, and turns these off")
        {
            actions.push(Action::WriteDown(instrument.id.clone()));
        }
    }
    let screen = |ui: &mut Ui, x: f32, wide: f32, key: &str, label: &str, shown: &str| {
        let r = Rect::from_center_size(pos2(rect.left() + x + wide / 2.0, rect.top() + HEAD / 2.0), vec2(wide, 18.0));
        let response = ui.interact(r, Id::unique((key, id)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, format!("{id} {key}")));
        ui.painter().rect_filled(r, round(), hue::pit());
        ui.painter().rect_stroke(r, round(), Stroke::new(1.0, if response.hovered() { hue::lit() } else { hue::veil(28) }), StrokeKind::Inside);
        text(ui, r.left_center() + vec2(7.0, 0.0), Align2::LEFT_CENTER, label, 9.5, hue::faint());
        ui.painter().with_clip_rect(r.shrink(2.0).with_max_x(r.right() - if key == "preset" { 19.0 } else { 2.0 }).intersect(ui.clip_rect())).text(r.left_center() + vec2(48.0, 0.0), Align2::LEFT_CENTER, shown, FontId::proportional(11.0), hue::lit());
        response
    };
    if module.kind == "audio" {
        let from = project.cable_to(id, "in").map(|c| &c.from);
        let whole = PortRef::new(OUT, "insert_send");
        let shown = match from {
            None => "the sound card".into(),
            Some(from) if *from == whole => "the whole mix".into(),
            Some(from) => project.module(&from.module).map_or(String::new(), |m| if m.kind == "channel" { room::title(project, m) } else { m.id.clone() }),
        };
        let button = screen(ui, 270.0, 190.0, "records", "Records", &shown).on_hover_text("What it records with its R on: what comes in, or what something of the song gives while it plays");
        Popup::menu(&button).show(|ui| {
            let connect = |from: PortRef| vec![Op::connect(from, PortRef::new(id, "in"))];
            if ui.selectable_label(from.is_none(), "The sound card").clicked() && from.is_some() {
                actions.push(Action::Edit(format!("What {id} records"), vec![Op::Disconnect { to: PortRef::new(id, "in") }]));
            }
            if ui.selectable_label(from == Some(&whole), "The whole mix").clicked() {
                actions.push(Action::Edit(format!("What {id} records"), connect(whole.clone())));
            }
            ui.separator();
            let own = project.channel_of(id).map(|m| &m.id);
            for m in project.modules.iter().filter(|m| m.kind == "channel" && Some(&m.id) != own) {
                let port = PortRef::new(&m.id, "out");
                if ui.selectable_label(from == Some(&port), room::title(project, m)).clicked() {
                    actions.push(Action::Edit(format!("What {id} records"), connect(port)));
                }
            }
        });
    }
    if !spec.presets().is_empty() {
        let now = module.preset();
        let button = screen(ui, 258.0, 178.0, "preset", "Preset", now.unwrap_or("—"));
        // one after another, without opening the list
        let at = spec.presets().iter().position(|p| Some(p.name) == now);
        let all = spec.presets().len();
        for (n, (which, name, to)) in [(look::Icon::Up, "previous preset", at.map_or(all - 1, |i| (i + all - 1) % all)), (look::Icon::Down, "next preset", at.map_or(0, |i| (i + 1) % all))].into_iter().enumerate() {
            let spot = Rect::from_min_size(pos2(rect.left() + 417.0, rect.top() + HEAD / 2.0 - 9.0 + n as f32 * 9.0), vec2(17.0, 9.0));
            let r = ui.interact(spot, Id::unique((name, id)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} {name}")));
            look::icon(ui.painter(), Rect::from_center_size(spot.center(), Vec2::splat(11.0)), which, if r.hovered() { hue::lit() } else { hue::dim() });
            if r.clicked() {
                let name = spec.presets()[to].name;
                actions.push(Action::Edit(format!("Preset {name} in {id}"), vec![Op::Preset { id: id.clone(), name: name.into() }]));
            }
        }
        Popup::menu(&button).show(|ui| {
            let mut groups: Vec<&str> = spec.presets().iter().map(|p| p.group).collect();
            groups.dedup();
            for group in groups {
                ui.menu_button(group, |ui| {
                    for p in spec.presets().iter().filter(|p| p.group == group) {
                        if ui.selectable_label(now == Some(p.name), p.name).clicked() {
                            actions.push(Action::Edit(format!("Preset {} in {id}", p.name), vec![Op::Preset { id: id.clone(), name: p.name.into() }]));
                        }
                    }
                });
            }
        });
    }
    if spec.sampler {
        let known = library::of(module);
        let button = screen(ui, 440.0, 160.0, "sample", "Sample", &if let Some(s) = known { s.title.clone() } else { match module.zones.len() {
            0 | 1 => module.zones.first().map_or(module.sample.as_deref(), |z| Some(&z.take)).unwrap_or("none").to_string(),
            n => format!("{n} samples"),
        } });
        let page = screen::page(ui, id);
        // dropped from outside, over any part of the module
        let dropped = ui.input(dropped);
        if !dropped.is_empty() && ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| rect.contains(p)) {
            actions.push(Action::Sample(id.clone(), dropped, page));
        }
        Popup::menu(&button.on_hover_text(if spec.zones > 0 { "Adds a sample. Files can be dropped here too" } else { "For the engines sample and grains. A file can be dropped here too" })).show(|ui| {
            if ui.button("Load a file…").clicked() {
                actions.push(Action::Sample(id.clone(), Vec::new(), page));
            }
            if library::library().sounds.iter().any(|s| library::fits(module, s)) {
                ui.menu_button("Recorded instruments", |ui| {
                    if let Some(sound) = library_menu(ui, known.map(|s| s.key.as_str()), |s| library::fits(module, s)) {
                        actions.push(Action::Library(Some(id.clone()), sound));
                    }
                });
            }
            let mut choose = |ui: &mut Ui, label: &str, take: Option<String>| {
                if ui.selectable_label(module.sample == take, label).clicked() {
                    actions.push(Action::Edit(format!("Sample of {id}"), match take {
                        Some(take) if spec.zones > 0 => screen::samples::ops_to_add(module, takes, &[take], page),
                        None if spec.zones > 0 => vec![Op::Zones { id: id.clone(), zones: Vec::new() }],
                        take => vec![Op::Sample { id: id.clone(), take }],
                    }));
                }
            };
            choose(ui, "none", None);
            ui.separator();
            let mut names: Vec<_> = takes.keys().collect();
            names.retain(|n| !n.starts_with(library::MARK));
            names.sort();
            for name in names {
                choose(ui, name, Some(name.clone()));
            }
        });
    }
}

/// A module of light: a pane of dark glass, a little lit from above, with a thin
/// edge, and a lamp of its color beside its name.
fn pane(ui: &Ui, rect: Rect, own: Color32, head: f32, chosen: bool) {
    let painter = ui.painter();
    if chosen {
        for (more, k) in [(5.0, 0.06), (2.5, 0.12)] {
            painter.rect_filled(rect.expand(more), 12.0 + more, hue::halo().gamma_multiply(k));
        }
    }
    painter.rect_filled(rect, 12.0, hue::case());
    // the light comes from above, and ends soon
    let lit = rect.shrink2(vec2(12.0, 1.0)).with_max_y(rect.bottom().min(rect.top() + 90.0) - 1.0);
    let (top, none) = (hue::veil(9), Color32::TRANSPARENT);
    let mut mesh = Mesh::default();
    for (x, y, color) in [(lit.left(), lit.top(), none), (lit.center().x, lit.top(), top), (lit.right(), lit.top(), none), (lit.left(), lit.bottom(), none), (lit.center().x, lit.bottom(), none), (lit.right(), lit.bottom(), none)] {
        mesh.colored_vertex(pos2(x, y), color);
    }
    for [a, b, c] in [[0, 1, 3], [1, 4, 3], [1, 2, 4], [2, 5, 4]] {
        mesh.add_triangle(a, b, c);
    }
    painter.add(mesh);
    painter.rect_stroke(rect, 12.0, Stroke::new(1.0, if chosen { hue::lit().gamma_multiply(0.75) } else { hue::veil(22) }), StrokeKind::Inside);
    let lamp = Rect::from_center_size(pos2(rect.left() + 10.0, rect.top() + head / 2.0), vec2(2.5, 12.0));
    painter.rect_filled(lamp.expand(3.0), 4.0, own.gamma_multiply(0.18));
    painter.rect_filled(lamp, 1.2, own);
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
        text(ui, frame.center_bottom() - vec2(0.0, 1.0), Align2::CENTER_BOTTOM, if output { "OUT" } else { "IN" }, 8.0, hue::dim());
        for (i, p) in ports.iter().enumerate() {
            let pos = pos2(left + (i as f32 + 0.5) * step, y);
            let ring = match p.signal {
                SignalKind::Audio => hue::gray(190),
                SignalKind::Cv => hue::rgb(158, 112, 220),
                SignalKind::Notes => hue::rgb(96, 190, 150),
            };
            if hue::light() {
                ui.painter().circle(pos, 8.0, hue::pit(), Stroke::new(1.4, ring));
                ui.painter().circle_filled(pos, 2.0, ring);
            } else {
                ui.painter().circle(pos, 9.0, ring, Stroke::new(1.0, Color32::BLACK));
                ui.painter().circle_filled(pos, 5.0, Color32::BLACK);
            }
            text(ui, pos - vec2(0.0, 13.0), Align2::CENTER_BOTTOM, p.key.replace('_', " "), 9.5, hue::ink());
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
    if hue::light() {
        // a fibre with its light inside
        for (wide, k) in [(9.0, 0.09), (4.5, 0.22)] {
            curve(Vec2::ZERO, Stroke::new(wide, color.gamma_multiply(k)));
        }
        curve(Vec2::ZERO, Stroke::new(1.6, look::mix(color, hue::bright(), 0.25)));
        for p in [a, b] {
            ui.painter().circle_filled(p, 6.5, color.gamma_multiply(0.25));
            ui.painter().circle_filled(p, 3.4, look::mix(color, hue::bright(), 0.25));
        }
        return;
    }
    curve(vec2(2.0, 4.0), Stroke::new(5.0, Color32::from_black_alpha(80)));
    curve(Vec2::ZERO, Stroke::new(5.0, shade(color, 0.6)));
    curve(vec2(0.0, -0.8), Stroke::new(2.5, color));
    for p in [a, b] {
        ui.painter().circle(p, 6.0, shade(color, 0.8), Stroke::new(1.0, Color32::BLACK));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_group_is_left_alone() {
        assert_eq!(balanced(&[200.0; 6], 2, 1000.0), Some(vec![3, 6]));
        assert_eq!(balanced(&[600.0, 600.0, 600.0], 2, 1000.0), None);
        for spec in prodigee_core::catalog::CATALOG {
            for wide in [860.0, 1100.0, 1200.0] {
                let (groups, tall) = layout(spec, 0, wide);
                for (i, g) in groups.iter().enumerate() {
                    assert!(g.rect.left() >= -0.1 && g.rect.right() <= wide - 2.0 * EAR - 2.0 * GAP + 0.5 && g.rect.bottom() <= tall + 0.5, "{} {i}: {:?}", spec.kind, g.rect);
                    assert!(groups[..i].iter().all(|o| !o.rect.shrink(0.5).intersects(g.rect.shrink(0.5))), "{} {i} is over another", spec.kind);
                }
            }
        }
    }
}

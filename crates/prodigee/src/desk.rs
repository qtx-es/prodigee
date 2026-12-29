//! The mixing desk: a strip for each channel, with the order of the classic
//! consoles, and the master at the right.

use crate::dress;
use crate::hue;
use crate::hand::{self, Now};
use crate::look;
use crate::rack::Action;
use crate::room::{self, Room};
use crate::sequencer::{named, palette};
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::catalog::{self, Param, Scale, Spec};
use prodigee_core::live::Controller;
use prodigee_core::modules::channel;
use prodigee_core::ops::{Op, Value};
use prodigee_core::project::{Module, OUT, Project};
use std::collections::{BTreeMap, HashSet};

const WIDE: f32 = 96.0;
const MASTER: f32 = 118.0;
const KNOB: f32 = 44.0;
const SWITCH: f32 = 20.0;
const HEAD: f32 = 15.0;
/// From the curve of the tone down: always in view. The fader is what gives.
const FOOT: std::ops::RangeInclusive<f32> = 204.0..=360.0;
/// In a window with room, before the sections above take more.
const EASY: f32 = 300.0;
const CURVE: f32 = 34.0;
/// The equalizer with small knobs, all of it.
const TONE: usize = 3;
const TONE_ROW: f32 = 26.0;
const TONE_TALL: f32 = HEAD + TONE_ROW + 17.0 + 4.0 * TONE_ROW + 3.0;

#[derive(Default)]
pub struct Desk {
    /// Sections that are folded, in all the channels at once.
    folded: HashSet<&'static str>,
    /// Which of `PAGES` is seen above the faders.
    page: usize,
    /// The room is seen instead of the strips.
    pub placing: bool,
    room: Room,
    /// The channel of the track that is chosen, and that track.
    track: Option<String>,
    chosen: Option<String>,
    /// The knobs of a channel, to give them to another.
    copied: Option<BTreeMap<String, f32>>,
    /// What is looked for among the effects for a send.
    wanted: String,
    /// One that was asked for: it is brought to view.
    pub bring: Option<String>,
}

/// Parts of a strip that are seen alone, for the screens where all of it does
/// not fit.
const PAGES: [(&str, &[&str]); 5] = [
    ("All", &[]),
    ("Input", &["Input", "Filters", "Bus compressor"]),
    ("Dynamics", &["Compressor", "Gate", "Bus compressor"]),
    ("EQ", &["Filters", "EQ", "HF", "HMF", "LMF", "LF", "Bus compressor"]),
    ("Sends", &["Sends", "Space", "Returns", "Speakers"]),
];

/// The title of a part of the strips.
fn section(ui: &Ui, head: Rect, group: &str, hot: bool) {
    if !hue::light() {
        ui.painter().rect_filled(head, 3.0, shade(color(group), if hot { 0.95 } else { 0.62 }));
        text(ui, head.center(), Align2::CENTER_CENTER, group.to_uppercase(), 9.5, hue::ink());
        return;
    }
    let own = if color(group) == hue::cap() { hue::lit() } else { color(group) };
    if hot {
        ui.painter().rect_filled(head, 5.0, hue::raised());
    }
    ui.painter().with_clip_rect(head.intersect(ui.clip_rect())).text(head.center(), Align2::CENTER_CENTER, group, look::strong(10.0), own);
    ui.painter().hline(head.x_range().shrink(4.0), head.bottom() - 0.5, Stroke::new(1.0, own.gamma_multiply(0.3)));
}

/// The colors of the caps, so that the eye finds each section.
fn color(group: &str) -> Color32 {
    match group {
        "Compressor" | "Bus compressor" => hue::own(74, 100, 74),
        "Gate" => hue::own(64, 96, 100),
        "Filters" => hue::own(120, 98, 48),
        "HF" => hue::own(150, 54, 46),
        "HMF" => hue::own(62, 116, 66),
        "LMF" => hue::own(50, 88, 144),
        "LF" => hue::own(112, 78, 54),
        "Space" | "Speakers" => hue::own(52, 104, 118),
        "Sends" | "Returns" => hue::own(122, 72, 120),
        _ => hue::cap(),
    }
}

fn groups(module: &Module, wide: bool) -> Vec<&'static [Param]> {
    let hidden = |g: &str| ["Fader", "Master"].contains(&g) || g == "Space" && !wide;
    module.spec().params.chunk_by(|a, b| a.group == b.group).filter(|g| !hidden(g[0].group)).collect()
}

/// What is plugged between the send `n` of the master and its return: its name for
/// under the knobs of both, and all of the way.
pub fn shared(project: &Project, n: usize) -> (String, String) {
    let (send, back) = (format!("send{n}"), format!("return{n}"));
    let name = |id: &str| project.module(id).map_or(id.to_string(), |m| m.name.clone().unwrap_or(m.id.clone()));
    // from the return back, and from the send if nothing comes back
    let mut way: Vec<&str> = Vec::new();
    let mut at = project.cable_to(OUT, &back);
    while let Some(c) = at.filter(|c| c.from.module != OUT && !way.contains(&c.from.module.as_str())) {
        way.insert(0, &c.from.module);
        at = project.cable_to(&c.from.module, "in").or_else(|| project.cables.iter().find(|x| x.to.module == c.from.module && x.from.module == OUT));
    }
    let reaches = at.is_some_and(|c| c.from.module == OUT && c.from.port == send);
    let first: Vec<&str> = project.cables.iter().filter(|c| c.from.module == OUT && c.from.port == send).map(|c| c.to.module.as_str()).collect();
    let under = |ids: &[&str]| match ids {
        [] => format!("{n}"),
        [one] => format!("{n} {}", name(one)),
        [one, rest @ ..] => format!("{n} {} +{}", name(one), rest.len()),
    };
    let names = |ids: &[&str]| ids.iter().map(|id| name(id)).collect::<Vec<_>>().join(" > ");
    match (first.is_empty(), way.is_empty()) {
        (true, true) => (format!("{n}"), format!("Send {n} is free: nothing is plugged in it")),
        (false, false) if reaches => (under(&way), format!("Send {n} > {} > return {n}", names(&way))),
        (true, false) => (under(&way), format!("{} > return {n}. Nothing is plugged in send {n}", names(&way))),
        (_, none) => (under(&first), format!("Send {n} > {}{}", names(&first), if none { format!(". Nothing comes back in return {n}") } else { format!(", and return {n} comes from {}", names(&way)) })),
    }
}

/// The effects of a send, from it to its return, or those that only have one end.
fn between(project: &Project, n: usize) -> Vec<String> {
    let mut way: Vec<String> = Vec::new();
    let mut at = project.cable_to(OUT, &format!("return{n}"));
    while let Some(c) = at.filter(|c| c.from.module != OUT && !way.contains(&c.from.module)) {
        way.insert(0, c.from.module.clone());
        at = project.cable_to(&c.from.module, "in");
    }
    let send = format!("send{n}");
    for c in project.cables.iter().filter(|c| c.from.module == OUT && c.from.port == send) {
        if !way.contains(&c.to.module) {
            way.push(c.to.module.clone());
        }
    }
    way
}

/// Two per row, without mixing switches and knobs. Returns the height.
fn cells(params: &[Param], wide: f32) -> (Vec<Rect>, f32) {
    let switch = |p: &Param| matches!(p.scale, Scale::Choice(_));
    let (mut y, mut i) = (0.0, 0);
    let mut out = Vec::new();
    while i < params.len() {
        let pair = params.get(i + 1).is_some_and(|p| switch(p) == switch(&params[i]));
        let tall = if switch(&params[i]) { SWITCH } else { KNOB };
        let n = if pair { 2 } else { 1 };
        for k in 0..n {
            let w = wide / n as f32;
            out.push(Rect::from_min_size(pos2(k as f32 * w, y), vec2(w, tall)));
        }
        y += tall;
        i += n;
    }
    (out, y)
}

fn control(ui: &mut Ui, rect: Rect, module: &Module, p: &Param, now: Now, cap: Color32, actions: &mut Vec<Action>) {
    control_as(ui, rect, module, p, now, cap, &knob, actions);
}

type Turned<'a> = &'a dyn Fn(&mut Ui, Rect, Id, &str, &Param, f32, Color32) -> Option<f32>;

#[allow(clippy::too_many_arguments)]
fn control_as(ui: &mut Ui, rect: Rect, module: &Module, p: &Param, now: Now, cap: Color32, knob: Turned, actions: &mut Vec<Action>) {
    let id = Id::unique(("desk", &module.id, p.key));
    let name = format!("{} {}", module.id, p.key);
    let value = hand::shown(ui, id, module, p, now);
    let label = format!("{} {} of {}", p.group, p.label, module.id);
    let op = |v| vec![Op::set(&module.id, p.key, v)];
    let new = if matches!(p.scale, Scale::Choice(_)) {
        let lit = match p.key {
            "mute" => hue::rgb(226, 74, 58),
            "solo" => hue::rgb(96, 200, 110),
            _ => hue::lit(),
        };
        let new = small_switch(ui, rect.shrink(1.5), id, &name, p, value, lit);
        actions.extend(new.map(|v| Action::Edit(label, op(v))));
        new
    } else {
        let new = knob(ui, rect, id, &name, p, value, cap);
        actions.extend(new.map(|v| Action::Drag(label, op(v))));
        new
    };
    hand::menu(ui, id, rect, module, p, now, new, actions);
}

/// All the tone of a channel in little room: the filters, and a row for each band.
fn tone(ui: &mut Ui, left: Pos2, module: &Module, now: Now, actions: &mut Vec<Action>) {
    let more = &mut Vec::new();
    let wide = WIDE - 3.0;
    let spec = module.spec();
    let row = |y: f32, tall: f32| Rect::from_min_size(left + vec2(1.0, y), vec2(wide, tall));
    let head = row(0.0, HEAD - 1.0);
    ui.painter().rect_filled(head, 3.0, shade(color("Filters"), 0.62));
    text(ui, head.center(), Align2::CENTER_CENTER, "FILTERS", 9.5, hue::ink());
    ui.painter().rect_filled(row(HEAD, TONE_TALL - HEAD - 3.0), 0.0, hue::rgb(35, 36, 40));
    let mut put = |ui: &mut Ui, rect: Rect, key: &str, cap: Color32| {
        if let Some(p) = spec.param(key) {
            control_as(ui, rect, module, p, now, cap, &bare_knob, actions);
        }
    };
    for (i, (on, freq)) in [("hpf_on", "hpf"), ("lpf_on", "lpf")].into_iter().enumerate() {
        let (turn, name) = Rect::from_min_size(row(HEAD, 0.0).min + vec2(i as f32 * wide / 2.0, 0.0), vec2(wide / 2.0, TONE_ROW)).split_left_right_at_x(left.x + 1.0 + i as f32 * wide / 2.0 + 23.0);
        put(ui, turn, freq, color("Filters"));
        put(ui, name.shrink2(vec2(0.5, 5.0)), on, hue::cap());
    }
    let each = (wide - 26.0) / 3.0;
    let top = row(HEAD + TONE_ROW, 17.0);
    put(ui, top.with_max_x(top.left() + 25.0).shrink(1.0), "eq_on", hue::cap());
    for (i, name) in ["Gain", "Freq", "Q"].into_iter().enumerate() {
        text(ui, pos2(top.left() + 26.0 + (i as f32 + 0.5) * each, top.center().y), Align2::CENTER_CENTER, name, 9.5, hue::dim());
    }
    for (n, (group, keys, bell)) in [
        ("HF", ["hf", "hf_freq", ""], "hf_bell"),
        ("HMF", ["hmf", "hmf_freq", "hmf_q"], ""),
        ("LMF", ["lmf", "lmf_freq", "lmf_q"], ""),
        ("LF", ["lf", "lf_freq", ""], "lf_bell"),
    ].into_iter().enumerate() {
        let line = row(HEAD + TONE_ROW + 17.0 + n as f32 * TONE_ROW, TONE_ROW);
        for (i, key) in keys.into_iter().enumerate() {
            put(ui, Rect::from_min_size(line.min + vec2(26.0 + i as f32 * each, 0.0), vec2(each, TONE_ROW)), key, color(group));
        }
        let name = line.with_max_x(line.left() + 25.0).shrink2(vec2(1.0, 2.0));
        ui.painter().rect_filled(name, 3.0, shade(color(group), 0.62));
        let Some(p) = spec.param(bell) else {
            text(ui, name.center(), Align2::CENTER_CENTER, group, 9.5, hue::ink());
            continue;
        };
        // its shape is drawn: a click changes it
        let bell = shape(ui, name, module, p, now, more);
        text(ui, name.center_top() + vec2(0.0, 2.0), Align2::CENTER_TOP, group, 9.5, hue::ink());
        let (x, y) = (name.center().x, name.bottom() - 4.0);
        let points: &[[f32; 2]] = if bell { &[[-8.0, 0.0], [-3.5, -0.6], [0.0, -5.0], [3.5, -0.6], [8.0, 0.0]] } else if group == "HF" { &[[-8.0, 0.0], [-2.0, 0.0], [2.0, -5.0], [8.0, -5.0]] } else { &[[-8.0, -5.0], [-2.0, -5.0], [2.0, 0.0], [8.0, 0.0]] };
        ui.painter().add(Shape::line(points.iter().map(|p| pos2(x + p[0], y + p[1])).collect(), Stroke::new(1.3, hue::ink())));
    }
    actions.append(more);
    if spec.param("eq_on").is_some_and(|p| module.get(p) < 0.5) {
        ui.painter().rect_filled(row(HEAD + TONE_ROW + 17.0, 4.0 * TONE_ROW), 0.0, hue::shadow());
    }
}

/// A click changes a shelf for a bell. Returns if it is a bell.
fn shape(ui: &mut Ui, rect: Rect, module: &Module, p: &Param, now: Now, actions: &mut Vec<Action>) -> bool {
    let id = Id::unique(("desk", &module.id, p.key));
    let bell = hand::shown(ui, id, module, p, now) > 0.5;
    let name = if bell { "bell" } else { "shelf" };
    let r = ui.interact(rect, id, Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {}: {name}", module.id, p.key)));
    let new = r.clicked().then_some(if bell { 0.0 } else { 1.0 });
    actions.extend(new.map(|v| Action::Edit(format!("Shape of {}", module.id), vec![Op::set(&module.id, p.key, v)])));
    if r.hovered() {
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, hue::lit()), StrokeKind::Inside);
    }
    r.on_hover_text(format!("A {name}. Click to change it"));
    hand::menu(ui, id, rect, module, p, now, new, actions);
    bell
}

/// What the filters and the equalizer of a channel do, from 20 Hz to 20 kHz and
/// 18 dB up and down.
fn curve(ui: &mut Ui, rect: Rect, module: &Module, now: Now) -> Response {
    let r = ui.interact(rect, Id::unique(("desk curve", &module.id)), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} tone", module.id)));
    ui.painter().rect(rect, 4.0, hue::deep(), Stroke::new(1.0, if r.hovered() { hue::lit() } else { hue::edge() }), StrokeKind::Inside);
    let area = rect.shrink(2.0);
    let y = |db: f64| area.center().y - (db / 18.0).clamp(-1.0, 1.0) as f32 * area.height() / 2.0;
    ui.painter().hline(area.x_range(), y(0.0), Stroke::new(1.0, hue::edge()));
    for hertz in [100f32, 1000.0, 10000.0] {
        ui.painter().vline(area.left() + (hertz / 20.0).log10() / 3.0 * area.width(), area.y_range(), Stroke::new(1.0, hue::veil(10)));
    }
    let values: Vec<f64> = module.spec().params.iter().map(|p| if p.group.ends_with('F') || p.group == "EQ" || p.group == "Filters" { hand::shown(ui, Id::unique(("desk", &module.id, p.key)), module, p, now) } else { p.default } as f64).collect();
    const POINTS: usize = 46;
    let freqs: [f64; POINTS] = std::array::from_fn(|i| 20.0 * 1000f64.powf(i as f64 / (POINTS - 1) as f64));
    if let Some(gains) = channel::response(&values, &freqs) {
        let points: Vec<Pos2> = gains.iter().enumerate().map(|(i, db)| pos2(area.left() + i as f32 / (POINTS - 1) as f32 * area.width(), y(*db))).collect();
        // what is taken away and what is added, from the middle
        let mut mesh = Mesh::default();
        for p in &points {
            mesh.colored_vertex(*p, hue::lit().gamma_multiply(0.28));
            mesh.colored_vertex(pos2(p.x, y(0.0)), hue::lit().gamma_multiply(0.05));
        }
        for i in 0..POINTS as u32 - 1 {
            mesh.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
            mesh.add_triangle(2 * i + 1, 2 * i + 2, 2 * i + 3);
        }
        ui.painter().add(Shape::mesh(mesh));
        ui.painter().add(Shape::line(points, Stroke::new(1.5, hue::lit())));
    }
    r
}

impl Desk {
    pub fn show(&mut self, ui: &mut Ui, project: &Project, controller: &Controller, chosen: Option<&str>) -> Vec<Action> {
        if self.placing {
            return self.room.show(ui, project, controller);
        }
        self.chosen = chosen.map(str::to_string);
        let mut actions = Vec::new();
        let channels: Vec<&Module> = project.modules.iter().filter(|m| m.kind == "channel").collect();
        let track = chosen.and_then(|id| project.channel_of(id)).map(|m| m.id.clone());
        let bring = self.bring.take().or(track.clone().filter(|_| track != self.track));
        self.track = track;
        let Some(master) = project.module(OUT) else { return actions };
        Panel::top("pages").exact_size(32.0).resizable(false).frame(Frame::new().fill(hue::panel()).inner_margin(Margin::symmetric(8, 3))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                look::caption(ui, "Strips");
                for (n, (name, _)) in PAGES.iter().enumerate() {
                    let r = ui.selectable_label(self.page == n, *name).on_hover_text("What is seen over the faders");
                    called(r.clone(), &format!("strips {}", name.to_lowercase()));
                    if r.clicked() {
                        self.page = n;
                    }
                }
            });
        });
        Panel::right("master").exact_size(MASTER + 12.0).resizable(false).frame(Frame::new().fill(hue::panel()).inner_margin(4)).show(ui, |ui| {
            let area = ui.available_rect_before_wrap();
            let foot = self.foot_of(area.height(), &channels, project);
            self.strips(ui, area, foot, &[master], MASTER, project, controller, &mut actions);
        });
        if channels.is_empty() {
            ui.centered_and_justified(|ui| ui.label(RichText::new("The mixer has no channels yet. An instrument brings its own: Add, at the top").color(hue::dim())));
            return actions;
        }
        // a bar with its own place, always in view when there are more strips than room
        ui.spacing_mut().scroll = style::ScrollStyle { bar_width: 10.0, bar_inner_margin: 3.0, bar_outer_margin: 2.0, foreground_color: false, dormant_background_opacity: 0.4, dormant_handle_opacity: 0.45, active_handle_opacity: 0.6, ..style::ScrollStyle::solid() };
        ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
            let tall = ui.available_height();
            let (area, _) = ui.allocate_exact_size(vec2(channels.len() as f32 * WIDE, tall), Sense::hover());
            let foot = self.foot_of(tall, &channels, project);
            self.strips(ui, area, foot, &channels, WIDE, project, controller, &mut actions);
            // the strip of the track that is chosen
            if let Some(n) = channels.iter().position(|m| Some(&m.id) == self.track.as_ref()) {
                let strip = Rect::from_min_size(area.min + vec2(n as f32 * WIDE, 0.0), vec2(WIDE - 1.0, tall));
                ui.painter().rect_stroke(strip.with_min_y(strip.bottom() - foot + 1.0).shrink(1.0), 5.0, Stroke::new(1.5, hue::lit().gamma_multiply(0.8)), StrokeKind::Inside);
            }
            if let Some(n) = channels.iter().position(|m| Some(&m.id) == bring.as_ref()) {
                let strip = Rect::from_min_size(area.min + vec2(n as f32 * WIDE, 0.0), vec2(WIDE - 1.0, tall));
                if !(ui.clip_rect().left() <= strip.left() && strip.right() <= ui.clip_rect().right()) {
                    ui.scroll_to_rect(strip, None);
                }
            }
            // the wheel goes along the desk, unless there are sections to go through
            let whole = if self.page == TONE { TONE_TALL } else { self.tall(&self.sections(channels[0], project), WIDE) } <= tall - foot;
            let view = ui.clip_rect();
            let along = if whole { view } else { view.with_min_y(view.bottom() - foot) };
            if ui.rect_contains_pointer(along) {
                let down = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
                if down != 0.0 {
                    ui.scroll_with_delta_animation(vec2(down, 0.0), style::ScrollAnimation::none());
                }
            }
        });
        actions
    }

    /// The sections that are seen of a strip.
    fn sections(&self, module: &Module, project: &Project) -> Vec<&'static [Param]> {
        let page = PAGES[self.page].1;
        let mut sections = groups(module, room::format(project) > 0);
        sections.retain(|g| page.is_empty() || page.contains(&g[0].group));
        sections
    }

    fn tall(&self, sections: &[&[Param]], wide: f32) -> f32 {
        sections.iter().map(|g| HEAD + if self.folded.contains(g[0].group) { 0.0 } else { cells(g, wide).1 + 3.0 }).sum()
    }

    /// The faders are as long as what is over them lets them be.
    fn foot_of(&self, tall: f32, channels: &[&Module], project: &Project) -> f32 {
        let Some(first) = channels.first() else { return EASY.min(tall) };
        let above = if self.page == TONE { TONE_TALL } else { self.tall(&self.sections(first, project), WIDE) };
        let left = tall - above - 2.0;
        if left >= *FOOT.start() { left.min(*FOOT.end()) } else { (tall * 0.55).clamp(*FOOT.start(), EASY) }
    }

    #[allow(clippy::too_many_arguments)]
    fn strips(&mut self, ui: &mut Ui, area: Rect, foot: f32, modules: &[&Module], wide: f32, project: &Project, controller: &Controller, actions: &mut Vec<Action>) {
        let (above, below) = area.split_top_bottom_at_y((area.bottom() - foot).max(area.top()));
        ui.scope_builder(UiBuilder::new().max_rect(above).id_salt(("strips", wide as u32)), |ui| {
            ui.set_clip_rect(above.intersect(ui.clip_rect()));
            ScrollArea::vertical().auto_shrink(false).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                if self.page == TONE && modules[0].id != OUT {
                    let (space, _) = ui.allocate_exact_size(vec2(area.width(), TONE_TALL), Sense::hover());
                    for (n, module) in modules.iter().enumerate() {
                        tone(ui, space.min + vec2(n as f32 * wide, 0.0), module, Now::new(project, controller), actions);
                    }
                    return;
                }
                let sections = self.sections(modules[0], project);
                let tall = self.tall(&sections, wide);
                let shared: Vec<(String, String)> = if sections.iter().any(|g| ["Sends", "Returns"].contains(&g[0].group)) { (1..=8).map(|n| shared(project, n)).collect() } else { Vec::new() };
                let (space, _) = ui.allocate_exact_size(vec2(area.width(), tall), Sense::hover());
                for (n, module) in modules.iter().enumerate() {
                    let left = space.left() + n as f32 * wide;
                    let mut y = space.top();
                    for g in &sections {
                        let group = g[0].group;
                        let folded = self.folded.contains(group);
                        let head = Rect::from_min_size(pos2(left + 1.0, y), vec2(wide - 3.0, HEAD - 1.0));
                        let r = ui.interact(head, Id::unique(("fold", &module.id, group)), Sense::click());
                        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} section {group}", module.id)));
                        section(ui, head, group, r.hovered());
                        if r.clicked() {
                            if folded { self.folded.remove(group) } else { self.folded.insert(group) };
                        }
                        y += HEAD;
                        if folded {
                            continue;
                        }
                        let (places, tall) = cells(g, wide - 4.0);
                        let body = Rect::from_min_size(pos2(left + 1.0, y), vec2(wide - 3.0, tall));
                        ui.painter().rect_filled(body, 0.0, if hue::light() { hue::case() } else { hue::rgb(35, 36, 40) });
                        for (n, (p, cell)) in g.iter().zip(places).enumerate() {
                            if let "Sends" | "Returns" = group {
                                let (under, about) = &shared[n];
                                let cell = cell.translate(body.min.to_vec2());
                                // one that is free asks for something
                                let under = if about.contains("is free") { &format!("{under} +") } else { under };
                                control_as(ui, cell, module, p, Now::new(project, controller), color(group), &|ui, cell, id, name, p, value, cap| knob_as(ui, cell, id, name, p, value, cap, under, Some(about)), actions);
                                self.share(ui, cell.with_min_y(cell.bottom() - 14.0).shrink2(vec2(1.0, 0.0)), module, n + 1, about, project, actions);
                                continue;
                            }
                            control(ui, cell.translate(body.min.to_vec2()), module, p, Now::new(project, controller), color(group), actions);
                        }
                        // what is off is seen at a glance
                        let switch = if group.ends_with('F') { module.spec().param("eq_on") } else { g.iter().find(|p| p.key == "comp_on" || p.key == "gate_on") };
                        if switch.is_some_and(|p| module.get(p) < 0.5) {
                            let top = if group.ends_with('F') { 0.0 } else { SWITCH };
                            ui.painter().rect_filled(body.with_min_y(body.top() + top), 0.0, hue::shadow());
                        }
                        y += tall + 3.0;
                    }
                }
            });
        });
        for (n, module) in modules.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(below.left() + n as f32 * wide, below.top()), vec2(wide - 1.0, below.height()));
            self.foot(ui, rect.shrink(1.0), module, project, controller, actions);
        }
    }

    fn foot(&mut self, ui: &mut Ui, rect: Rect, module: &Module, project: &Project, controller: &Controller, actions: &mut Vec<Action>) {
        if hue::light() {
            ui.painter().rect(rect, 9.0, hue::case(), Stroke::new(1.0, hue::veil(20)), StrokeKind::Inside);
        } else {
            ui.painter().rect_filled(rect, 5.0, hue::rgb(42, 44, 48));
        }
        let id = &module.id;
        let spec = module.spec();
        let master = id == OUT;
        let track = project.track_of(id, self.chosen.as_deref()).map(|m| m.id.clone());
        // whatever is empty in it, under all of its controls
        let body = ui.interact(rect, Id::unique(("strip body", id)), Sense::click());
        let half = rect.width() / 2.0;
        let mut y = rect.top() + 4.0;
        if !master {
            let r = curve(ui, Rect::from_min_size(pos2(rect.left() + 3.0, y), vec2(rect.width() - 6.0, CURVE)), module, Now::new(project, controller));
            let r = r.on_hover_text(if self.page == TONE { "Its tone. Click to see the rest of the strip" } else { "Its tone. Click to change it" });
            if r.clicked() {
                self.page = if self.page == TONE { 0 } else { TONE };
            }
            y += CURVE + 3.0;
            for (keys, tall) in [(["width", "pan"], KNOB), (["mute", "solo"], SWITCH)] {
                for (i, key) in keys.into_iter().enumerate() {
                    if let Some(p) = spec.param(key) {
                        control(ui, Rect::from_min_size(pos2(rect.left() + i as f32 * half, y), vec2(half, tall)), module, p, Now::new(project, controller), hue::cap(), actions);
                    }
                }
                y += tall + 2.0;
            }
        }
        if master && hue::machine() && room::format(project) == 0 && rect.height() > 190.0 {
            let glass = Rect::from_min_size(pos2(rect.left() + 3.0, y), vec2(rect.width() - 6.0, 62.0));
            dress::dial(ui, glass, Id::unique("needle of the master"), controller.level(OUT));
            y += 64.0;
        }
        let Some(p) = spec.param(if master { "volume" } else { "level" }) else { return };
        let handle = Id::unique(("fader", id));
        let now = Now::new(project, controller);
        let value = hand::shown(ui, handle, module, p, now);
        let shown = if value <= p.min { "off".into() } else { format!("{value:.1} dB") };
        let line = Rect::from_min_max(pos2(rect.left() + 3.0, rect.bottom() - 22.0), rect.max - vec2(3.0, 3.0));
        let area = Rect::from_min_max(pos2(rect.left() + 6.0, y), pos2(rect.right() - 6.0, line.top() - 16.0));
        tall_meter(ui, Rect::from_min_size(area.min + vec2(0.0, 8.0), vec2(9.0, area.height() - 10.0)), controller.level(id));
        reduction(ui, Rect::from_min_size(area.min + vec2(12.0, 8.0), vec2(4.0, area.height() * 0.5)), controller.reduction(id));
        let slot = area.with_min_x(area.left() + 20.0);
        let new = fader(ui, slot, handle, &format!("{id} {}", p.key), p, value);
        actions.extend(new.map(|v| Action::Drag(format!("Level of {id}"), vec![Op::set(id, p.key, v)])));
        hand::menu(ui, handle, slot, module, p, now, new, actions);
        text(ui, pos2(rect.center().x, line.top() - 3.0), Align2::CENTER_BOTTOM, shown, 11.0, hue::lit());
        if master && room::format(project) > 0 {
            // the level of each loudspeaker, over the fader
            let (said, speakers) = (controller.said(OUT), prodigee_core::surround::speakers(room::format(project)));
            let each = area.width() / speakers.len() as f32;
            for (i, s) in speakers.iter().enumerate() {
                let bar = Rect::from_min_size(pos2(area.left() + i as f32 * each, rect.top() + 4.0), vec2(each - 1.5, 34.0));
                tall_meter(ui, bar, said[s.feed]);
            }
        }
        // the strip where the engineer writes what each channel is
        let paper = if master { hue::gray(84) } else { room::color(project, module) };
        let (paper, words) = if hue::light() { (look::mix(hue::deep(), paper, 0.2), look::mix(paper, hue::bright(), 0.3)) } else { (paper, look::ink_on(paper)) };
        ui.painter().rect_filled(line, if hue::light() { 7.0 } else { 4.0 }, paper);
        let name = if master { "MASTER".into() } else { room::title(project, module) };
        let arrow = if module.route.is_some() { " >" } else { "" };
        // the way to the rack is seen in the one that is chosen and in the one under the hand
        let way = (!master && (self.track.as_ref() == Some(id) || ui.rect_contains_pointer(rect))).then(|| line.with_min_x(line.right() - 19.0));
        let place = way.map_or(line, |w| line.with_max_x(w.left()));
        ui.painter().with_clip_rect(place).text(place.center(), Align2::CENTER_CENTER, format!("{name}{arrow}"), look::strong(12.0), words);
        if master {
            // what goes for all of the mix
            let r = ui.interact(line, Id::unique(("strip name", id)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "out strip"));
            Popup::menu(&r).show(|ui| {
                if ui.button("Record it in a new track").on_hover_text("An audio track with its R on that listens to the whole mix, before its last effects").clicked() {
                    actions.push(Action::Edit("Record the mix".into(), project.ops_to_record_from(OUT)));
                }
                ui.menu_button("Start from", |ui| presets(ui, module, actions)).response.on_hover_text("Its bus compressor");
                if ui.button(if project.equalizer_of(OUT).is_some() { "Its equalizer" } else { "Add an equalizer" }).clicked() {
                    actions.push(Action::Equalizer(OUT.into()));
                }
            });
            return;
        }
        let r = ui.interact(line, Id::unique(("strip name", id)), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{id} strip")));
        let goes = module.route.as_ref().map_or("To the master".into(), |to| format!("To {to}"));
        let r = r.on_hover_text(format!("{goes}. {}", if track.is_some() { "Click: its track. Double click: the rack. Right click for the rest" } else { "Click for its menu" }));
        if (r.clicked() || body.clicked()) && let Some(track) = &track {
            // it is where the hand is: the desk does not move
            self.track = Some(id.clone());
            actions.push(Action::Choose(track.clone()));
        }
        let mut show = r.double_clicked() && track.is_some();
        if let Some(spot) = way {
            let r = ui.interact(spot, Id::unique(("strip way", id)), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("See in the rack {id}")));
            look::icon(ui.painter(), Rect::from_center_size(spot.center(), Vec2::splat(13.0)), look::Icon::Rack, if r.hovered() { words } else { words.gamma_multiply(0.7) });
            show |= r.on_hover_text("See it in the rack").clicked();
        }
        if show {
            actions.push(Action::Show(track.clone().unwrap_or(id.clone())));
        }
        // where no track comes, there is only its menu
        let open = (r.clicked() && track.is_none() || r.secondary_clicked()).then_some(SetOpenCommand::Toggle);
        Popup::menu(&r).open_memory(open).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.strip_menu(ui, module, project, actions));
    }

    /// The name under a send or a return: what is plugged there, and what can be.
    #[allow(clippy::too_many_arguments)]
    fn share(&mut self, ui: &mut Ui, rect: Rect, module: &Module, n: usize, about: &str, project: &Project, actions: &mut Vec<Action>) {
        let r = ui.interact(rect, Id::unique(("shared", &module.id, n)), Sense::click());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} effects of send {n}", module.id)));
        if r.hovered() {
            ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, hue::lit()), StrokeKind::Inside);
        }
        let r = r.on_hover_text(format!("{about}. Click to add an effect or take it away"));
        if r.clicked() {
            self.wanted.clear();
        }
        Popup::menu(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(300.0);
            for id in between(project, n) {
                let Some(m) = project.module(&id) else { continue };
                ui.horizontal(|ui| {
                    let plugin = m.plugin.is_some();
                    let name = m.name.as_ref().unwrap_or(&m.id);
                    if ui.add(Button::new(RichText::new(name).color(hue::lit())).min_size(vec2(210.0, 0.0))).on_hover_text(if plugin { "Its window" } else { "See it in the rack" }).clicked() {
                        actions.push(if plugin { Action::Window(id.clone()) } else { Action::Show(id.clone()) });
                        ui.close();
                    }
                    let r = ui.button("Take away");
                    called(r.clone(), &format!("take away {id}"));
                    if r.clicked() {
                        actions.push(Action::Edit(format!("Remove {id}"), project.ops_to_remove(&id)));
                    }
                });
            }
            ui.separator();
            ui.add(TextEdit::singleline(&mut self.wanted).hint_text("Add an effect or a plugin").desired_width(f32::INFINITY)).widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Look for an effect"));
            let words: Vec<String> = self.wanted.to_lowercase().split_whitespace().map(str::to_string).collect();
            let has = |s: &Spec| { let text = format!("{} {}", s.title, s.about).to_lowercase(); words.iter().all(|w| text.contains(w)) };
            let mut shelves = crate::app::effects();
            let mut plugins: Vec<&'static Spec> = catalog::plugins().into_iter().filter(|s| !s.title.ends_with("(missing)") && !s.player() && !project.ops_to_share(s.kind, n).is_empty()).collect();
            plugins.sort_by_key(|s| (s.title.to_lowercase(), s.kind));
            shelves.push(("Plugins", plugins));
            let mut some = false;
            ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                for (title, kinds) in shelves {
                    let mut kinds = kinds.into_iter().filter(|s| has(s)).peekable();
                    if kinds.peek().is_some() {
                        look::caption(ui, title);
                    }
                    for s in kinds {
                        some = true;
                        let format = s.plugin.map_or(String::new(), |_| s.kind.split(':').next().unwrap_or("").to_uppercase());
                        let r = ui.add(Button::new(s.title).shortcut_text(format).min_size(vec2(284.0, 0.0))).on_hover_text(s.about);
                        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("add {}", s.title)));
                        if r.clicked() {
                            actions.push(Action::Share(s.kind, n, (module.id != OUT).then(|| module.id.clone())));
                            ui.close();
                        }
                    }
                }
                if !some {
                    ui.label(RichText::new("There is nothing like that").color(hue::dim()));
                }
            });
        });
    }

    /// Where a channel goes, how it is called, and what is done with its knobs.
    fn strip_menu(&mut self, ui: &mut Ui, module: &Module, project: &Project, actions: &mut Vec<Action>) {
        let id = &module.id;
        let track = |name, color| vec![Op::Track { id: id.clone(), name, color, groove: None }];
        if let Some(name) = named(ui, Id::unique(("strip title", id)), module.name.as_deref().unwrap_or("")) {
            actions.push(Action::Edit(format!("Name of {id}"), track(Some(name), None)));
        }
        ui.menu_button("Color", |ui| {
            if let Some(color) = palette(ui, module.color) {
                actions.push(Action::Edit(format!("Color of {id}"), track(None, Some(color))));
            }
        });
        ui.separator();
        ui.menu_button("Goes to", |ui| {
            let route = |to: Option<String>| Op::Route { id: id.clone(), to };
            if ui.selectable_label(module.route.is_none(), "The master").clicked() {
                actions.push(Action::Edit(format!("Route of {id}"), vec![route(None)]));
                ui.close();
            }
            for other in project.modules.iter().filter(|m| m.kind == "channel" && m.id != *id) {
                // it cannot go to those that come to it
                let circle = std::iter::successors(Some(other), |m| m.route.as_ref().and_then(|r| project.module(r))).any(|m| m.id == *id);
                if ui.add_enabled(!circle, Button::selectable(module.route.as_ref() == Some(&other.id), room::title(project, other))).clicked() {
                    actions.push(Action::Edit(format!("Route of {id}"), vec![route(Some(other.id.clone()))]));
                    ui.close();
                }
            }
            if ui.button("A new group").on_hover_text("A channel for this one and those that you send to it").clicked() {
                let new = free(project, "group");
                let at = project.modules.iter().position(|m| m.id == OUT).unwrap_or(project.modules.len());
                actions.push(Action::Edit("New group".into(), vec![Op::Add { kind: "channel".into(), id: new.clone(), params: Default::default() }, Op::Move { id: new.clone(), index: at }, route(Some(new))]));
                ui.close();
            }
        });
        let track = project.track_of(id, self.chosen.as_deref()).map(|m| m.id.clone());
        if ui.button("See it in the rack").clicked() {
            actions.push(Action::Show(track.clone().unwrap_or(id.clone())));
            ui.close();
        }
        if let Some(track) = track && ui.button("See its track").clicked() {
            actions.push(Action::Track(track));
            ui.close();
        }
        ui.separator();
        if ui.button("Parallel channel").on_hover_text("Another channel with the same sound, to crush it and add it below").clicked() {
            if let Some(from) = project.cable_to(id, "in") {
                let new = free(project, &format!("{}_par", id.strip_suffix("_ch").unwrap_or(id)));
                let at = project.modules.iter().position(|m| m.id == *id).unwrap_or(0) + 1;
                actions.push(Action::Edit(format!("Parallel of {id}"), vec![
                    Op::Add { kind: "channel".into(), id: new.clone(), params: Default::default() },
                    Op::Move { id: new.clone(), index: at },
                    Op::connect(from.from.clone(), prodigee_core::project::PortRef::new(&new, "in")),
                    Op::Route { id: new, to: module.route.clone() },
                ]));
            }
            ui.close();
        }
        if ui.button("Record it in a new track").on_hover_text("An audio track with its R on that listens to this channel: press Record").clicked() {
            actions.push(Action::Edit(format!("Record {id}"), project.ops_to_record_from(id)));
            ui.close();
        }
        if ui.button(if project.equalizer_of(id).is_some() { "Its equalizer" } else { "Add an equalizer" }).on_hover_text("The big one, over the desk").clicked() {
            actions.push(Action::Equalizer(id.clone()));
            ui.close();
        }
        ui.separator();
        ui.menu_button("Start from", |ui| presets(ui, module, actions)).response.on_hover_text("Its dynamics and its tone. The fader, the pan and the sends stay as they are");
        let set = |values: BTreeMap<String, f32>| vec![Op::Set { id: id.clone(), params: values.into_iter().map(|(k, v)| (k, Value::Number(v))).collect() }];
        if ui.button("Copy its knobs").clicked() {
            self.copied = Some(module.spec().params.iter().filter(|p| !["mute", "solo"].contains(&p.key)).map(|p| (p.key.to_string(), module.get(p))).collect());
            ui.close();
        }
        if ui.add_enabled(self.copied.is_some(), Button::new("Paste them here")).clicked() {
            actions.push(Action::Edit(format!("Knobs of {id}"), set(self.copied.clone().unwrap_or_default())));
            ui.close();
        }
        if ui.button("Put them as new").clicked() {
            actions.push(Action::Edit(format!("Knobs of {id}"), set(module.spec().params.iter().map(|p| (p.key.to_string(), p.default)).collect())));
            ui.close();
        }
        if ui.button("Remove the channel").clicked() {
            actions.push(Action::Edit(format!("Remove {id}"), project.ops_to_remove(id)));
            ui.close();
        }
    }
}

/// The presets of a strip, by groups.
fn presets(ui: &mut Ui, module: &Module, actions: &mut Vec<Action>) {
    let mut group = "";
    for p in module.spec().presets() {
        if p.group != group {
            group = p.group;
            look::caption(ui, group);
        }
        if ui.selectable_label(module.preset() == Some(p.name), p.name).clicked() {
            actions.push(Action::Edit(format!("{} in {}", p.name, module.id), vec![Op::Preset { id: module.id.clone(), name: p.name.into() }]));
            ui.close();
        }
    }
}

fn free(project: &Project, stem: &str) -> String {
    let stem = &stem[..stem.len().min(20)];
    (1..).map(|n| format!("{stem}{n}")).find(|id| project.module(id).is_none()).unwrap_or_default()
}

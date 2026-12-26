//! The mixing desk: a strip for each channel, with the order of the classic
//! consoles, and the master at the right.

use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::catalog::{Param, Scale};
use prodigee_core::live::Controller;
use prodigee_core::ops::Op;
use prodigee_core::project::{Module, OUT, Project};
use std::collections::HashSet;

const WIDE: f32 = 96.0;
const MASTER: f32 = 118.0;
const KNOB: f32 = 44.0;
const SWITCH: f32 = 20.0;
const HEAD: f32 = 15.0;
/// From the pan down: always in view.
const FOOT: f32 = 262.0;

#[derive(Default)]
pub struct Desk {
    /// Sections that are folded, in all the channels at once.
    folded: HashSet<&'static str>,
}

/// The colors of the caps, so that the eye finds each section.
fn color(group: &str) -> Color32 {
    match group {
        "Compressor" | "Bus compressor" => Color32::from_rgb(74, 100, 74),
        "Gate" => Color32::from_rgb(64, 96, 100),
        "Filters" => Color32::from_rgb(120, 98, 48),
        "HF" => Color32::from_rgb(150, 54, 46),
        "HMF" => Color32::from_rgb(62, 116, 66),
        "LMF" => Color32::from_rgb(50, 88, 144),
        "LF" => Color32::from_rgb(112, 78, 54),
        "Sends" | "Returns" => Color32::from_rgb(122, 72, 120),
        _ => CAP,
    }
}

fn groups(module: &Module) -> Vec<&'static [Param]> {
    module.spec().params.chunk_by(|a, b| a.group == b.group).filter(|g| !["Fader", "Master"].contains(&g[0].group)).collect()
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

fn control(ui: &mut Ui, rect: Rect, module: &Module, p: &Param, cap: Color32, actions: &mut Vec<Action>) {
    let id = Id::unique(("desk", &module.id, p.key));
    let name = format!("{} {}", module.id, p.key);
    let value = module.get(p);
    let label = format!("{} {} of {}", p.group, p.label, module.id);
    let op = |v| vec![Op::set(&module.id, p.key, v)];
    if matches!(p.scale, Scale::Choice(_)) {
        let lit = match p.key {
            "mute" => Color32::from_rgb(226, 74, 58),
            "solo" => Color32::from_rgb(96, 200, 110),
            _ => LIT,
        };
        if let Some(v) = small_switch(ui, rect.shrink(1.5), id, &name, p, value, lit) {
            actions.push(Action::Edit(label, op(v)));
        }
    } else if let Some(v) = knob(ui, rect, id, &name, p, value, cap) {
        actions.push(Action::Drag(label, op(v)));
    }
}

impl Desk {
    pub fn show(&mut self, ui: &mut Ui, project: &Project, controller: &Controller) -> Vec<Action> {
        let mut actions = Vec::new();
        let channels: Vec<&Module> = project.modules.iter().filter(|m| m.kind == "channel").collect();
        let Some(master) = project.module(OUT) else { return actions };
        Panel::right("master").exact_size(MASTER + 12.0).resizable(false).frame(Frame::new().fill(Color32::from_rgb(26, 27, 30)).inner_margin(4)).show(ui, |ui| {
            let area = ui.available_rect_before_wrap();
            self.strips(ui, area, &[master], MASTER, project, controller, &mut actions);
        });
        if channels.is_empty() {
            ui.centered_and_justified(|ui| ui.label("The desk has no channels. An instrument brings its own: Add, at the top."));
            return actions;
        }
        ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
            let tall = ui.available_height() - 4.0;
            let (area, _) = ui.allocate_exact_size(vec2(channels.len() as f32 * WIDE, tall), Sense::hover());
            self.strips(ui, area, &channels, WIDE, project, controller, &mut actions);
        });
        actions
    }

    #[allow(clippy::too_many_arguments)]
    fn strips(&mut self, ui: &mut Ui, area: Rect, modules: &[&Module], wide: f32, project: &Project, controller: &Controller, actions: &mut Vec<Action>) {
        let (above, below) = area.split_top_bottom_at_y((area.bottom() - FOOT).max(area.top()));
        ui.scope_builder(UiBuilder::new().max_rect(above).id_salt(("strips", wide as u32)), |ui| {
            ui.set_clip_rect(above.intersect(ui.clip_rect()));
            ScrollArea::vertical().auto_shrink(false).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                let sections = groups(modules[0]);
                let tall: f32 = sections.iter().map(|g| HEAD + if self.folded.contains(g[0].group) { 0.0 } else { cells(g, wide).1 + 3.0 }).sum();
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
                        ui.painter().rect_filled(head, 2.0, shade(color(group), if r.hovered() { 0.95 } else { 0.7 }));
                        text(ui, head.center(), Align2::CENTER_CENTER, group.to_uppercase(), 9.0, INK);
                        if r.clicked() {
                            if folded { self.folded.remove(group) } else { self.folded.insert(group) };
                        }
                        y += HEAD;
                        if folded {
                            continue;
                        }
                        let (places, tall) = cells(g, wide - 4.0);
                        let body = Rect::from_min_size(pos2(left + 1.0, y), vec2(wide - 3.0, tall));
                        ui.painter().rect_filled(body, 0.0, Color32::from_rgb(48, 50, 55));
                        for (p, cell) in g.iter().zip(places) {
                            control(ui, cell.translate(body.min.to_vec2()), module, p, color(group), actions);
                        }
                        // what is off is seen at a glance
                        let switch = if group.ends_with('F') { module.spec().param("eq_on") } else { g.iter().find(|p| p.key == "comp_on" || p.key == "gate_on") };
                        if switch.is_some_and(|p| module.get(p) < 0.5) {
                            let top = if group.ends_with('F') { 0.0 } else { SWITCH };
                            ui.painter().rect_filled(body.with_min_y(body.top() + top), 0.0, Color32::from_rgba_unmultiplied(40, 42, 46, 130));
                        }
                        y += tall + 3.0;
                    }
                }
            });
        });
        for (n, module) in modules.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(below.left() + n as f32 * wide, below.top()), vec2(wide - 1.0, below.height()));
            foot(ui, rect.shrink(1.0), module, project, controller, actions);
        }
    }
}

fn foot(ui: &mut Ui, rect: Rect, module: &Module, project: &Project, controller: &Controller, actions: &mut Vec<Action>) {
    ui.painter().rect_filled(rect, 3.0, Color32::from_rgb(58, 60, 66));
    let id = &module.id;
    let spec = module.spec();
    let master = id == OUT;
    let half = rect.width() / 2.0;
    let mut y = rect.top() + 4.0;
    if !master {
        for (keys, tall) in [(["width", "pan"], KNOB), (["mute", "solo"], SWITCH)] {
            for (i, key) in keys.into_iter().enumerate() {
                if let Some(p) = spec.param(key) {
                    control(ui, Rect::from_min_size(pos2(rect.left() + i as f32 * half, y), vec2(half, tall)), module, p, CAP, actions);
                }
            }
            y += tall + 2.0;
        }
    }
    let Some(p) = spec.param(if master { "volume" } else { "level" }) else { return };
    let value = module.get(p);
    let shown = if value <= p.min { "off".into() } else { format!("{value:.1} dB") };
    let line = Rect::from_min_max(pos2(rect.left() + 3.0, rect.bottom() - 22.0), rect.max - vec2(3.0, 3.0));
    let area = Rect::from_min_max(pos2(rect.left() + 6.0, y), pos2(rect.right() - 6.0, line.top() - 16.0));
    tall_meter(ui, Rect::from_min_size(area.min + vec2(0.0, 8.0), vec2(9.0, area.height() - 10.0)), controller.level(id));
    reduction(ui, Rect::from_min_size(area.min + vec2(12.0, 8.0), vec2(4.0, area.height() * 0.5)), controller.reduction(id));
    let slot = area.with_min_x(area.left() + 20.0);
    if let Some(v) = fader(ui, slot, Id::unique(("fader", id)), &format!("{id} {}", p.key), p, value) {
        actions.push(Action::Drag(format!("Level of {id}"), vec![Op::set(id, p.key, v)]));
    }
    text(ui, pos2(rect.center().x, line.top() - 3.0), Align2::CENTER_BOTTOM, shown, 10.0, LIT);
    // the strip where the engineer writes what each channel is
    let source = project.cable_to(id, "in").and_then(|c| project.module(&c.from.module));
    let [r, g, b] = source.map_or(spec.color, |m| m.spec().color);
    ui.painter().rect_filled(line, 2.0, if master { Color32::from_gray(90) } else { shade(Color32::from_rgb(r, g, b), 1.1) });
    let name = if master { "MASTER" } else { id.strip_suffix("_ch").unwrap_or(id) };
    ui.painter().with_clip_rect(line).text(line.center(), Align2::CENTER_CENTER, name, FontId::proportional(12.0), INK);
}

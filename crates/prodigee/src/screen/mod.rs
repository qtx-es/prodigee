//! The screens of the effects: what goes through them, what they do to it, and
//! handles to change it there. Each one draws over its own module.

mod amp;
mod bands;
mod daylight;
mod draw;
mod equalizer;
mod level;
mod operators;
mod players;
mod plugin;
pub mod samples;
mod shape;
pub mod singer;
mod space;
mod synths;

pub use equalizer::keys;

use crate::rack::Action;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::catalog::Spec;
use prodigee_core::engine::SEEN;
use prodigee_core::live::Controller;
use prodigee_core::ops::Op;
use prodigee_core::project::{Module, Project};
use prodigee_core::take::Takes;

/// How tall its screen is. That of the equalizer has all of its controls.
pub fn height(spec: &Spec) -> f32 {
    match spec.kind {
        "equalizer" => equalizer::TALL,
        "knobs" => 34.0,
        "operators" => 156.0,
        _ if spec.plugin.is_some() => 34.0,
        "daylight" => 336.0,
        "amp" => 158.0,
        "comp" | "limiter" | "gate" | "deesser" | "finisher" => 136.0,
        "multiband" | "heat" => 176.0,
        "filter" | "reverb" => 146.0,
        "organ" => 150.0,
        "basil" => 96.0,
        "plush" => 92.0,
        "lightyear" => 150.0,
        "rosin" => 118.0,
        "singer" => singer::TALL,
        "low_four" => 112.0,
        "crossroads" => 216.0,
        "neighbours" => 226.0,
        "weather" => 150.0,
        "skies" | "ladders" => 120.0,
        "merry" => 150.0,
        "sampler" | "slicer" | "elastic" | "pads" | "curve" => samples::height(spec.kind) + 6.0,
        kind if spec.player() => players::height(kind) + 6.0,
        _ => 0.0,
    }
}

/// It does not need the knobs below.
pub fn whole(spec: &Spec) -> bool {
    spec.kind == "equalizer"
}

/// The part of a module that is chosen in its screen: a pad, or a sample.
pub fn page(ui: &Ui, id: &str) -> usize {
    ui.data(|d| d.get_temp(Id::unique(("page", id)))).unwrap_or(0)
}

/// The page of a module that does not depend on what is chosen in its screen: what
/// is sung aside and what is sung as it is played have other knobs.
pub fn side(module: &Module) -> usize {
    (module.kind == "singer" && !prodigee_core::sung::studio(module)) as usize
}

/// This group of knobs is already in the screen, or belongs to another page.
pub fn drawn(spec: &Spec, group: &str, page: usize) -> bool {
    if spec.kind == "pads" {
        return group.strip_prefix("Pad ").is_some_and(|n| n != (page + 1).to_string());
    }
    if spec.kind == "plush" {
        return group.rsplit_once(' ').and_then(|(_, n)| n.parse::<usize>().ok()).is_some_and(|n| n != page + 1);
    }
    if spec.kind == "operators" {
        // only the chosen one, and the matrix is the screen
        let own = group.rsplit_once(' ').and_then(|(_, n)| n.parse::<usize>().ok());
        return own.is_some_and(|n| n != page + 1) || group == "Who moves whom";
    }
    if ["progress", "four_minds"].contains(&spec.kind) {
        // the chord, or the mind, that is chosen
        return group.rsplit_once(' ').and_then(|(_, n)| n.parse::<usize>().ok()).is_some_and(|n| n != page + 1);
    }
    if ["beat", "steps", "stacked"].contains(&spec.kind) {
        return group.starts_with("Pattern ") || ["A ", "B ", "C ", "D "].iter().any(|p| group.starts_with(p));
    }
    if spec.kind == "singer" {
        return if page == 0 { ["Throat", "Line", "Vibrato", "Words"].contains(&group) } else { group == "Studio" };
    }
    if spec.kind == "organ" {
        return group == "Bars";
    }
    if spec.kind == "curve" {
        return group.starts_with("Curve");
    }
    spec.kind == "lanes" && ["Move", "Velocity", "Length", "Chance"].contains(&group) || spec.kind == "arp" && group.starts_with("Step ") || spec.kind == "chords" && group == "Custom scale"
}

pub fn show(ui: &mut Ui, rect: Rect, module: &Module, project: &Project, takes: &Takes, controller: &Controller, actions: &mut Vec<Action>) {
    let values: Vec<f32> = module.spec().params.iter().map(|p| module.get(p)).collect();
    let page = page(ui, &module.id);
    let mut s = Screen { ui, rect, id: &module.id, module, values, controller, actions, page };
    match module.kind.as_str() {
        "knobs" => {}
        _ if module.spec().plugin.is_some() => plugin::show(&mut s),
        "equalizer" => equalizer::show(&mut s, project, takes),
        "operators" => operators::show(&mut s),
        "comp" => level::comp(&mut s),
        "limiter" => level::limiter(&mut s),
        "finisher" => level::finisher(&mut s),
        "daylight" => daylight::show(&mut s, project),
        "amp" => amp::show(&mut s),
        "gate" => level::gate(&mut s),
        "deesser" => level::deesser(&mut s),
        "multiband" => bands::multiband(&mut s),
        "heat" => bands::heat(&mut s),
        "filter" => shape::filter(&mut s),
        "organ" => shape::bars(&mut s),
        "weather" => space::weather(&mut s),
        "basil" => synths::basil(&mut s),
        "plush" => synths::plush(&mut s),
        "lightyear" => synths::lightyear(&mut s),
        "rosin" => synths::rosin(&mut s),
        "singer" => singer::show(&mut s),
        "low_four" => synths::low_four(&mut s),
        "crossroads" => synths::crossroads(&mut s),
        "neighbours" => synths::neighbours(&mut s),
        "skies" => space::skies(&mut s),
        "ladders" => space::ladders(&mut s),
        "merry" => space::merry(&mut s),
        "sampler" | "slicer" | "elastic" | "pads" | "curve" => samples::show(&mut s, takes),
        _ if module.spec().player() => players::show(&mut s, project),
        _ => shape::reverb(&mut s),
    }
}

const GRID: Color32 = Color32::from_rgb(40, 42, 46);
const SOUND: Color32 = Color32::from_rgb(46, 70, 90);

struct Screen<'a> {
    ui: &'a mut Ui,
    rect: Rect,
    id: &'a str,
    module: &'a Module,
    /// The parameters, in the order of the catalog.
    values: Vec<f32>,
    controller: &'a Controller,
    actions: &'a mut Vec<Action>,
    page: usize,
}

/// Where each frequency is in a screen.
#[derive(Clone, Copy)]
struct Width(Rect);

impl Width {
    fn x(self, freq: f32) -> f32 {
        self.0.left() + (freq / 20.0).log(1000.0) * self.0.width()
    }
    fn freq(self, x: f32) -> f32 {
        20.0 * 1000f32.powf(((x - self.0.left()) / self.0.width()).clamp(0.0, 1.0))
    }
    /// Places to draw a curve, and their frequencies.
    fn points(self) -> (Vec<f32>, Vec<f32>) {
        let n = (self.0.width() / 3.0) as usize;
        let xs: Vec<f32> = (0..=n).map(|i| self.0.left() + i as f32 * self.0.width() / n as f32).collect();
        let freqs = xs.iter().map(|x| self.freq(*x)).collect();
        (xs, freqs)
    }
}

/// Decibels of the last sound at each point of the width, higher towards the
/// highs, so that music looks more or less flat.
fn spectrum(sound: &[f32], sr: f32, freqs: &[f32]) -> Vec<f32> {
    if sound.len() != SEEN {
        return vec![-120.0; freqs.len() - 1];
    }
    let windowed: Vec<f32> = sound.iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SEEN as f32).cos())).collect();
    let powers = draw::powers(&windowed);
    let bin = sr / SEEN as f32;
    let power = |i: usize| powers.get(i).map_or(0.0, |p| p * (4.0 / SEEN as f32).powi(2));
    freqs.windows(2).map(|w| {
        let (a, b) = (w[0] / bin, w[1] / bin);
        let most = if b - a < 1.0 {
            // between two that are far apart, a straight line
            power(a as usize) * (1.0 - a.fract()) + power(a as usize + 1) * a.fract()
        } else {
            (a as usize..=b as usize).map(power).fold(0.0, f32::max)
        };
        10.0 * most.max(1e-12).log10() + 4.5 * (w[0] / 1000.0).log2()
    }).collect()
}

impl Screen<'_> {
    fn painter(&self, rect: Rect) -> Painter {
        self.ui.painter().with_clip_rect(rect.intersect(self.ui.clip_rect()))
    }

    fn get(&self, key: &str) -> f32 {
        self.module.spec().param(key).map_or(0.0, |p| self.module.get(p))
    }

    fn set(&self, key: &str, value: f32) -> Op {
        Op::set(self.id, key, self.module.spec().param(key).map_or(value, |p| p.clean(value)))
    }

    fn drag(&mut self, what: &str, ops: Vec<Op>) {
        self.actions.push(Action::Drag(format!("{what} of {}", self.id), ops));
    }

    /// The pit of a screen, with its frequencies.
    fn grid(&self, rect: Rect) -> Width {
        let width = Width(rect);
        let painter = self.painter(rect);
        painter.rect_filled(rect, 3.0, PIT);
        for freq in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
            painter.vline(width.x(freq), rect.y_range(), Stroke::new(1.0, GRID));
            let name = if freq < 1000.0 { format!("{freq}") } else { format!("{}k", freq / 1000.0) };
            painter.text(pos2(width.x(freq) + 3.0, rect.bottom() - 2.0), Align2::LEFT_BOTTOM, name, FontId::proportional(9.0), shade(DIM, 0.7));
        }
        width
    }

    /// The spectrum of a sound, that falls slowly to be able to look at it.
    /// `key` tells it from others.
    fn falling(&self, key: &str, sound: &[f32], freqs: &[f32]) -> Vec<f32> {
        let seen = Id::unique(("spectrum", key, self.id));
        let new = spectrum(sound, self.controller.sr, freqs);
        let old: Vec<f32> = self.ui.data(|d| d.get_temp(seen)).unwrap_or_default();
        let fall = 40.0 * self.ui.input(|i| i.stable_dt).min(0.1);
        let levels: Vec<f32> = new.iter().zip(old.iter().chain(std::iter::repeat(&-120.0))).map(|(n, o)| n.max(o - fall)).collect();
        self.ui.data_mut(|d| d.insert_temp(seen, levels.clone()));
        levels
    }

    /// Fills the screen with what sounds.
    fn sound(&self, rect: Rect, key: &str, sound: &[f32], color: Color32) {
        let (xs, freqs) = Width(rect).points();
        let levels = self.falling(key, sound, &freqs);
        let painter = self.painter(rect);
        for (x, db) in xs.windows(2).zip(&levels) {
            painter.rect_filled(Rect::from_min_max(pos2(x[0], place(rect, *db)), pos2(x[1], rect.bottom())), 0.0, color);
        }
    }

    fn choose(&mut self, page: usize) {
        self.page = page;
        self.ui.data_mut(|d| d.insert_temp(Id::unique(("page", self.id)), page));
    }

    /// Something to drag. Returns what it answers.
    fn handle(&mut self, at: Pos2, size: Vec2, name: &str) -> Response {
        let r = self.ui.interact(Rect::from_center_size(at, size), Id::unique(("handle", self.id, name)), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} {name}", self.id)));
        r
    }

    /// How far it was dragged; slower with shift.
    fn moved(&self, r: &Response) -> Option<Vec2> {
        let fine = if self.ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
        (r.dragged() && r.drag_delta() != Vec2::ZERO).then(|| r.drag_delta() * fine)
    }

    /// A horizontal line that changes a level. `y` gives the place of a value and
    /// `per` the value of a pixel.
    fn line(&mut self, rect: Rect, key: &str, y: f32, per: f32, color: Color32) {
        let r = self.handle(pos2(rect.center().x, y), vec2(rect.width(), 9.0), key);
        if let Some(delta) = self.moved(&r) {
            let value = self.get(key) - delta.y * per;
            let op = self.set(key, value);
            self.drag(key, vec![op]);
        }
        let hot = r.hovered() || r.dragged();
        if hot {
            self.ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        }
        let painter = self.painter(rect);
        painter.hline(rect.x_range(), y, Stroke::new(if hot { 2.0 } else { 1.0 }, color));
        let p = self.module.spec().param(key);
        let name = p.map_or(String::new(), |p| if hot { format!("{} {}", p.label, p.show(self.get(key))) } else { p.label.to_string() });
        painter.text(pos2(rect.left() + 4.0, y - 1.0), Align2::LEFT_BOTTOM, name, FontId::proportional(9.0), color);
    }

    /// While it is held, only a part of the module is heard.
    fn listen(&mut self, rect: Rect, part: usize, name: &str) {
        let r = self.ui.interact(rect, Id::unique(("listen", self.id, part)), Sense::click_and_drag());
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{} listen {part}", self.id)));
        let down = r.is_pointer_button_down_on();
        let key = r.id.with("down");
        if down != self.ui.data(|d| d.get_temp(key)).unwrap_or(false) {
            self.ui.data_mut(|d| d.insert_temp(key, down));
            self.actions.push(Action::Listen(self.id.into(), if down { part } else { 0 }));
        }
        self.ui.painter().rect_filled(rect, 3.0, if down { LIT } else { Color32::from_black_alpha(150) });
        self.ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, if r.hovered() { LIT } else { Color32::from_gray(80) }), StrokeKind::Inside);
        text(self.ui, rect.center(), Align2::CENTER_CENTER, name, 9.5, if down { PIT } else { INK });
        r.on_hover_text("Hold it to hear only this");
    }
}

/// Where a level of a spectrum goes.
fn place(rect: Rect, db: f32) -> f32 {
    rect.bottom() - ((db + 78.0) / 78.0).clamp(0.0, 1.0) * rect.height()
}

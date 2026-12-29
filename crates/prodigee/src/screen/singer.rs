//! Who sings: one card for each voice, and how what is sung aside goes.

use crate::hue;
use super::*;
use crate::look;
use prodigee_core::lyrics::Tongue;
use prodigee_core::voice::{self, low};
use prodigee_core::sung;

pub const TALL: f32 = 156.0;

/// How it goes, for all the singers of the rack. The app writes it here.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct State {
    /// The voices are in this computer.
    pub here: bool,
    /// How much of them has come, while they do.
    pub comes: Option<f32>,
    /// Phrases of the song, and those that are still to be sung.
    pub all: usize,
    pub left: usize,
    /// Those that are heard as a sketch.
    pub rough: usize,
}

impl State {
    pub fn put(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("who sings aside"), self));
    }

    fn get(ui: &Ui) -> State {
        ui.data(|d| d.get_temp(Id::unique("who sings aside"))).unwrap_or_default()
    }
}

pub(super) fn show(s: &mut Screen) {
    let rect = s.rect;
    s.painter(rect).rect_filled(rect, 4.0, hue::pit());
    let inside = rect.shrink2(vec2(8.0, 7.0));
    let (cards, below) = (inside.with_max_y(inside.top() + 108.0), inside.with_min_y(inside.top() + 114.0));
    let now = voice::which(s.get("voice") as f64);
    // by languages, and one's own at the end
    let mut order: Vec<usize> = (0..voice::NAMES.len()).collect();
    order.sort_by_key(|v| (voice::mine(*v as f64), voice::tongue(*v as f64) == Tongue::English));
    let row = order.len().div_ceil(2);
    let wide = cards.width() / row as f32;
    for (k, which) in order.into_iter().enumerate() {
        let card = Rect::from_min_size(cards.min + vec2((k % row) as f32 * wide, (k / row) as f32 * 56.0), vec2(wide - 4.0, 52.0));
        let here = !voice::mine(which as f64) || voice::voice(which as f64).is_some();
        let r = s.handle(card.center(), card.size(), voice::NAMES[which]);
        if r.clicked() && which != now {
            let mut ops = vec![s.set("voice", which as f32)];
            // the same melody where the new one is at ease
            if low(which) != low(now) && !voice::mine(which as f64) && !voice::mine(now as f64) {
                ops.push(s.set("oct", (s.get("oct") + if low(which) { -1.0 } else { 1.0 }).clamp(-2.0, 2.0)));
            }
            s.actions.push(Action::Edit(format!("Voice of {}", s.id), ops));
        }
        let tint = if voice::mine(which as f64) { hue::rgb(170, 150, 210) } else if low(which) { hue::rgb(112, 156, 214) } else { hue::rgb(226, 132, 146) };
        let chosen = which == now;
        let ink = if chosen { hue::ink() } else if here { shade(hue::ink(), 0.72) } else { shade(hue::dim(), 0.7) };
        let painter = s.painter(card);
        painter.rect_filled(card, 4.0, look::mix(hue::pit(), tint, if chosen { 0.34 } else if r.hovered() { 0.16 } else { 0.07 }));
        if chosen {
            painter.rect_stroke(card, 4.0, Stroke::new(1.2, tint), StrokeKind::Inside);
        }
        // a head and shoulders
        let at = pos2(card.left() + 15.0, card.top() + 18.0);
        let color = if here { look::mix(hue::pit(), tint, if chosen { 1.0 } else { 0.6 }) } else { shade(hue::dim(), 0.4) };
        painter.circle_filled(at, 5.0, color);
        painter.add(Shape::convex_polygon((0..=12).map(|i| at + vec2(-9.0 * (i as f32 / 12.0 * std::f32::consts::PI).cos(), 16.0 - 9.0 * (i as f32 / 12.0 * std::f32::consts::PI).sin())).collect(), color, Stroke::NONE));
        let text = painter.with_clip_rect(card.shrink(2.0).intersect(painter.clip_rect()));
        text.text(pos2(card.left() + 29.0, card.top() + 10.0), Align2::LEFT_TOP, voice::NAMES[which], look::strong(12.0), ink);
        let about = match (here, voice::tongue(which as f64)) {
            (false, _) => "not made",
            (_, Tongue::Spanish) => "español",
            _ if voice::metal(which as f64) => "english, metal",
            _ => "english",
        };
        text.text(pos2(card.left() + 29.0, card.top() + 27.0), Align2::LEFT_TOP, about, FontId::proportional(10.0), shade(ink, 0.75));
        r.on_hover_text(if voice::mine(which as f64) { "Your own voice: it is made in the menu Audio" } else if low(which) { "A man: he is at ease from E2 to E4. He sings in the language of the words" } else { "A woman: she is at ease from A3 to E5. She sings in the language of the words" });
    }
    let state = State::get(s.ui);
    let line = |s: &Screen, color: Color32, text: &str| {
        s.painter(below).text(below.left_center(), Align2::LEFT_CENTER, text, FontId::proportional(11.5), color);
    };
    if !sung::studio(s.module) {
        let why = if voice::mine(now as f64) { "Your own voice is sung as it is played" } else { "Sung as it is played, at once: for playing with the keyboard. With the engine in studio it sounds as a person" };
        return line(s, hue::dim(), why);
    }
    if let Some(part) = state.comes {
        let bar = Rect::from_min_max(pos2(below.left() + 170.0, below.center().y - 3.0), pos2(below.right() - 84.0, below.center().y + 3.0));
        line(s, hue::ink(), &format!("Bringing the voices… {:.0} %", part * 100.0));
        let painter = s.painter(below);
        painter.rect_filled(bar, 3.0, hue::gray(40));
        painter.rect_filled(bar.with_max_x(bar.left() + bar.width() * part), 3.0, hue::lit());
        if push(s, below, "Stop", 70.0) {
            s.actions.push(Action::Voices(false));
        }
        return;
    }
    if state.left > 0 && state.here {
        let done = state.all.saturating_sub(state.left);
        line(s, hue::lit(), &format!("Singing… {done} of {} phrases. Until then, those that are left are a sketch", state.all));
        return s.ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
    }
    if state.here {
        return line(s, hue::dim(), if state.all == 0 { "Write notes and their words: each phrase is sung aside, and sounds when it is ready" } else { "All of it is sung. Another take sings it in another way" });
    }
    let sketch = format!("{} of {} phrases are a sketch, that sounds as a machine: their voices are not in this computer", state.rough, state.all);
    line(s, if state.rough > 0 { hue::lit() } else { hue::ink() }, if state.rough > 0 { &sketch } else { "To change what they sing or who does, bring their voices to this computer" });
    if push(s, below, "Bring them: 2.8 GB, and 1 GB stays", 236.0) {
        s.actions.push(Action::Voices(true));
    }
}

/// A button at the right of the line of below.
fn push(s: &mut Screen, below: Rect, name: &str, wide: f32) -> bool {
    let at = Rect::from_min_max(pos2(below.right() - wide, below.top() + 2.0), below.right_bottom());
    let r = s.handle(at.center(), at.size(), name);
    let painter = s.painter(below);
    painter.rect_filled(at, 4.0, if r.hovered() { shade(hue::lit(), 1.1) } else { hue::lit() });
    painter.text(at.center(), Align2::CENTER_CENTER, name, look::strong(11.5), look::ink_on(hue::lit()));
    r.clicked()
}

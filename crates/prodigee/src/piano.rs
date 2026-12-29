//! A keyboard to play in the chosen track, with the mouse or with the keys of
//! the computer: the row of the Z is an octave, and that of the Q the next.

use crate::hue;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::live::Controller;
use prodigee_core::project::Module;

/// From the lowest note, one for each semitone.
const LOW: [Key; 12] = [Key::Z, Key::S, Key::X, Key::D, Key::C, Key::V, Key::G, Key::B, Key::H, Key::N, Key::J, Key::M];
const HIGH: [Key; 17] = [
    Key::Q, Key::Num2, Key::W, Key::Num3, Key::E, Key::R, Key::Num5, Key::T, Key::Num6, Key::Y, Key::Num7, Key::U, Key::I, Key::Num9, Key::O, Key::Num0, Key::P,
];
/// Three octaves and the last C.
const KEYS: u8 = 37;
pub const TALL: f32 = 122.0;
const GRIDS: [(&str, f32); 5] = [("As played", 0.0), ("1/8", 2.0), ("1/8 triplet", 4.0 / 3.0), ("1/16", 1.0), ("1/32", 0.5)];

#[derive(Clone, Copy, PartialEq)]
enum Finger {
    Key(Key),
    Mouse,
}

pub struct Piano {
    pub open: bool,
    base: u8,
    vel: f32,
    /// Which of `GRIDS` moves what is recorded.
    grid: usize,
    /// What is being held, and in which track.
    held: Vec<(Finger, String, u8)>,
}

impl Default for Piano {
    fn default() -> Self {
        Piano { open: false, base: 48, vel: 0.8, grid: 0, held: Vec::new() }
    }
}

fn black(pitch: u8) -> bool {
    matches!(pitch % 12, 1 | 3 | 6 | 8 | 10)
}

fn semitone(key: Key) -> Option<u8> {
    let at = |row: &[Key]| row.iter().position(|k| *k == key).map(|i| i as u8);
    at(&LOW).or_else(|| at(&HIGH).map(|i| i + 12))
}

impl Piano {
    /// In steps; 0 leaves the notes where they were played.
    pub fn grid(&self) -> f32 {
        GRIDS[self.grid].1
    }

    fn press(&mut self, finger: Finger, track: &str, pitch: u8, controller: &mut Controller) {
        self.lift(finger, controller);
        if pitch < 128 {
            controller.key(track, pitch, self.vel);
            self.held.push((finger, track.into(), pitch));
        }
    }

    fn lift(&mut self, finger: Finger, controller: &mut Controller) {
        self.held.retain(|(f, track, pitch)| {
            if *f == finger {
                controller.key(track, *pitch, 0.0);
            }
            *f != finger
        });
    }

    pub fn silence(&mut self, controller: &mut Controller) {
        for (_, track, pitch) in self.held.drain(..) {
            controller.key(&track, pitch, 0.0);
        }
    }

    pub fn toggle(&mut self, controller: &mut Controller) {
        self.open = !self.open;
        self.silence(controller);
    }

    /// Before the shortcuts: while it is open, the letters are notes.
    pub fn keys(&mut self, ctx: &Context, track: Option<&str>, controller: &mut Controller) {
        if !self.open {
            return;
        }
        if !ctx.input(|i| i.focused) {
            // the key would go up in another window
            self.silence(controller);
        }
        let writing = ctx.text_edit_focused();
        let mut played = Vec::new();
        ctx.input_mut(|i| {
            i.events.retain(|event| {
                let Event::Key { key, physical_key, pressed, repeat, modifiers } = event else { return true };
                let key = physical_key.unwrap_or(*key);
                let mine = semitone(key).is_some() || matches!(key, Key::ArrowLeft | Key::ArrowRight);
                // going up always counts, whatever happened since it went down
                if !mine || (*pressed && (writing || modifiers.command || modifiers.ctrl || modifiers.alt)) {
                    return true;
                }
                if !repeat {
                    played.push((key, *pressed));
                }
                writing
            });
        });
        for (key, down) in played {
            match (semitone(key), track) {
                (Some(n), Some(track)) if down => self.press(Finger::Key(key), track, self.base + n, controller),
                (Some(_), _) => self.lift(Finger::Key(key), controller),
                (None, _) if down => self.octave(key == Key::ArrowRight),
                _ => {}
            }
        }
    }

    fn octave(&mut self, up: bool) {
        self.base = if up { (self.base + 12).min(84) } else { self.base.saturating_sub(12) };
    }

    pub fn show(&mut self, ui: &mut Ui, track: Option<&Module>, controller: &mut Controller) {
        ui.horizontal(|ui| {
            let Some(module) = track else {
                ui.label(RichText::new("Choose a track of an instrument in the sequencer").color(hue::dim()));
                return;
            };
            ui.label(RichText::new(&module.id).color(hue::lit()));
            ui.label(RichText::new("plays with Z… and Q…").color(hue::dim()).size(11.0));
            if ui.button("−").on_hover_text("Octave down (left arrow)").clicked() {
                self.octave(false);
            }
            ui.label(RichText::new(format!("C{}", self.base as i32 / 12 - 1)).color(hue::ink()));
            if ui.button("+").on_hover_text("Octave up (right arrow)").clicked() {
                self.octave(true);
            }
            ui.add(Slider::new(&mut self.vel, 0.05..=1.0).text("Velocity").max_decimals(2));
            ui.separator();
            ui.label(RichText::new("Record").color(hue::dim()));
            for (i, (name, _)) in GRIDS.iter().enumerate() {
                if ui.selectable_label(self.grid == i, *name).on_hover_text("Where the notes go when they are recorded").clicked() {
                    self.grid = i;
                }
            }
        });
        let (area, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let whites = (0..KEYS).filter(|n| !black(*n)).count() as f32;
        let wide = (area.width() / whites).min(44.0);
        let left = area.center().x - wide * whites / 2.0;
        let place = |n: u8| {
            let before = (0..n).filter(|n| !black(*n)).count() as f32;
            if black(n) {
                Rect::from_min_size(pos2(left + (before - 0.3) * wide, area.top()), vec2(wide * 0.6, area.height() * 0.6))
            } else {
                Rect::from_min_size(pos2(left + before * wide, area.top()), vec2(wide - 1.0, area.height()))
            }
        };
        // the black ones are over the white ones
        let order = || (0..KEYS).filter(|n| !black(*n)).chain((0..KEYS).filter(|n| black(*n)));
        let under = r.interact_pointer_pos().and_then(|p| order().rfind(|n| place(*n).contains(p)));
        match (track, under.filter(|_| r.is_pointer_button_down_on())) {
            (Some(module), Some(n)) => {
                let pitch = self.base + n;
                // the finger slides from one key to another
                if !self.held.iter().any(|h| h.0 == Finger::Mouse && h.2 == pitch) {
                    self.press(Finger::Mouse, &module.id, pitch, controller);
                }
            }
            _ => self.lift(Finger::Mouse, controller),
        }
        for n in order().filter(|n| self.base + n < 128) {
            let key = place(n);
            let pitch = self.base + n;
            let down = self.held.iter().any(|h| h.2 == pitch);
            let name = format!("piano {pitch}{}", if down { " down" } else { "" });
            ui.interact(key, Id::unique(("piano", n)), Sense::hover()).widget_info(|| WidgetInfo::labeled(Role::Button, track.is_some(), &name));
            let color = if down { hue::lit() } else if black(n) { hue::gray(30) } else { hue::gray(if track.is_some() { 215 } else { 120 }) };
            ui.painter().rect_filled(key, 2.0, color);
            let letter = LOW.get(n as usize).or_else(|| HIGH.get((n as usize).wrapping_sub(12)));
            if let Some(letter) = letter {
                let ink = if black(n) && !down { hue::dim() } else { hue::gray(70) };
                text(ui, key.center_bottom() - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, letter.symbol_or_name(), 10.0, ink);
            }
        }
    }
}

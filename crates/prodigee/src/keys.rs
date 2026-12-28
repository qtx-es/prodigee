//! The keys of the commands, which the person can change.

use crate::look;
use crate::widgets::*;
use eframe::egui::*;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// What a key can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Do {
    Play,
    Start,
    Record,
    Write,
    Loop,
    Click,
    Reset,
    Undo,
    Redo,
    Save,
    SaveAs,
    Open,
    Mixer,
    Rack,
    Sequencer,
    Equalizers,
    Room,
    Turn,
    Piano,
    Chat,
    Add,
    Remove,
    Duplicate,
    Join,
    Mute,
    All,
}

struct Command {
    what: Do,
    /// In the file, where it cannot change.
    id: &'static str,
    title: &'static str,
    group: &'static str,
    keys: &'static [(Modifiers, Key)],
}

const NO: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::COMMAND;
const BOTH: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };

const fn command(what: Do, id: &'static str, title: &'static str, group: &'static str, keys: &'static [(Modifiers, Key)]) -> Command {
    Command { what, id, title, group, keys }
}

/// In the order of `Do`.
static ALL: [Command; 26] = [
    command(Do::Play, "play", "Play and stop", "Song", &[(NO, Key::Space)]),
    command(Do::Start, "start", "To the start", "Song", &[(NO, Key::Home)]),
    command(Do::Record, "record", "Record", "Song", &[(CTRL, Key::Enter)]),
    command(Do::Write, "write", "Write what the knobs do", "Song", &[(NO, Key::W)]),
    command(Do::Loop, "loop", "Loop", "Song", &[(NO, Key::L)]),
    command(Do::Click, "click", "Click", "Song", &[(NO, Key::C)]),
    command(Do::Reset, "reset", "Reset the sound engine", "Song", &[(BOTH, Key::R)]),
    command(Do::Undo, "undo", "Undo", "Song", &[(CTRL, Key::Z)]),
    command(Do::Redo, "redo", "Redo", "Song", &[(BOTH, Key::Z), (CTRL, Key::Y)]),
    command(Do::Save, "save", "Save", "Song", &[(CTRL, Key::S)]),
    command(Do::SaveAs, "save_as", "Save as", "Song", &[(BOTH, Key::S)]),
    command(Do::Open, "open", "Open", "Song", &[(CTRL, Key::O)]),
    command(Do::Mixer, "mixer", "Mixer", "What is seen", &[(NO, Key::F5)]),
    command(Do::Rack, "rack", "Rack", "What is seen", &[(NO, Key::F6)]),
    command(Do::Sequencer, "sequencer", "Sequencer", "What is seen", &[(NO, Key::F7)]),
    command(Do::Equalizers, "equalizers", "All the equalizers", "What is seen", &[(NO, Key::F8)]),
    command(Do::Room, "room", "Room", "What is seen", &[(NO, Key::F9)]),
    command(Do::Turn, "turn", "Turn the rack around", "What is seen", &[(NO, Key::Tab)]),
    command(Do::Piano, "keyboard", "Keyboard to play", "What is seen", &[(NO, Key::F4)]),
    command(Do::Chat, "chat", "The chat with Claude", "What is seen", &[(NO, Key::F10)]),
    command(Do::Add, "add", "Add an instrument, an effect or a sound", "What is seen", &[(NO, Key::A)]),
    command(Do::Remove, "remove", "Remove what is chosen", "Clips, notes and bands", &[(NO, Key::Delete), (NO, Key::Backspace)]),
    command(Do::Duplicate, "duplicate", "Duplicate", "Clips, notes and bands", &[(CTRL, Key::D)]),
    command(Do::Join, "join", "Join clips", "Clips, notes and bands", &[(CTRL, Key::J)]),
    command(Do::Mute, "mute", "Mute clips", "Clips, notes and bands", &[(Modifiers::SHIFT, Key::M)]),
    command(Do::All, "all", "Choose all the notes", "Clips, notes and bands", &[(CTRL, Key::A)]),
];

/// Those of the person; the others are as they came.
#[derive(Clone, Default)]
pub struct Keys {
    mine: BTreeMap<String, Vec<(Modifiers, Key)>>,
}

fn write((m, key): (Modifiers, Key)) -> String {
    let mut text = String::new();
    for (on, name) in [(m.command || m.ctrl, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] {
        if on {
            text += name;
        }
    }
    text + key.name()
}

fn read(text: &str) -> Option<(Modifiers, Key)> {
    let (before, key) = text.rsplit_once('+').unwrap_or(("", text));
    let has = |name| before.split('+').any(|m| m == name);
    let m = Modifiers { alt: has("Alt"), shift: has("Shift"), ctrl: false, mac_cmd: false, command: false };
    Some((if has("Ctrl") { m | Modifiers::COMMAND } else { m }, Key::from_name(key)?))
}

fn same(a: Modifiers, b: Modifiers) -> bool {
    (a.alt, a.shift, a.command || a.ctrl) == (b.alt, b.shift, b.command || b.ctrl)
}

fn file() -> Option<PathBuf> {
    Some(crate::app::config_folder()?.join("keys.json"))
}

impl Keys {
    /// Those of the last time.
    pub fn kept() -> Keys {
        file().and_then(|f| std::fs::read_to_string(f).ok()).map_or_else(Keys::default, |text| Keys::from_text(&text))
    }

    /// What is not understood stays as it came.
    fn from_text(text: &str) -> Keys {
        let all: BTreeMap<String, Vec<String>> = serde_json::from_str(text).unwrap_or_default();
        let mine = all.into_iter().filter(|(id, _)| ALL.iter().any(|c| c.id == id)).filter_map(|(id, keys)| Some((id, keys.iter().map(|k| read(k)).collect::<Option<_>>()?))).collect();
        Keys { mine }
    }

    fn text(&self) -> String {
        let all: BTreeMap<&String, Vec<String>> = self.mine.iter().map(|(id, keys)| (id, keys.iter().copied().map(write).collect())).collect();
        serde_json::to_string_pretty(&all).unwrap_or_default()
    }

    fn keep(&self) -> Result<(), String> {
        let Some(file) = file() else { return Ok(()) };
        let folder = file.parent().unwrap_or(&file);
        std::fs::create_dir_all(folder).and_then(|()| std::fs::write(&file, self.text())).map_err(|e| format!("The keys are not kept: {}: {e}", file.display()))
    }

    fn of(&self, command: &Command) -> &[(Modifiers, Key)] {
        self.mine.get(command.id).map_or(command.keys, |k| k)
    }

    /// Those who had it lose it. Returns their names.
    fn give(&mut self, what: Do, key: (Modifiers, Key)) -> Vec<&'static str> {
        let mut lost = Vec::new();
        for c in ALL.iter().filter(|c| c.what != what) {
            let left: Vec<_> = self.of(c).iter().copied().filter(|k| !(k.1 == key.1 && same(k.0, key.0))).collect();
            if left.len() < self.of(c).len() {
                self.mine.insert(c.id.into(), left);
                lost.push(c.title);
            }
        }
        self.mine.insert(ALL[what as usize].id.into(), vec![key]);
        lost
    }

    /// So that all the parts of the program see them.
    pub fn share(&self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("keys"), Arc::new(self.clone())));
    }
}

fn shared(ctx: &Context) -> Arc<Keys> {
    ctx.data(|d| d.get_temp(Id::unique("keys"))).unwrap_or_default()
}

/// How the keys of a command are written, to tell them where it is seen.
pub fn text(ctx: &Context, what: Do) -> String {
    shared(ctx).of(&ALL[what as usize]).iter().copied().map(write).collect::<Vec<_>>().join(", ")
}

/// Its key was pressed now, and nobody else will have it.
pub fn hit(ctx: &Context, what: Do) -> bool {
    let keys = shared(ctx);
    let typing = ctx.text_edit_focused();
    // what is done with the song is not what is done with the text
    let of_text = what == Do::Undo || what == Do::Redo || what as usize >= Do::Remove as usize;
    let wanted = keys.of(&ALL[what as usize]);
    ctx.input_mut(|i| {
        let mut found = false;
        i.events.retain(|e| {
            let Event::Key { key, pressed: true, repeat, modifiers, .. } = e else { return true };
            let function = key.name().len() > 1 && key.name().starts_with('F') || *key == Key::Tab;
            let free = !typing || !of_text && (modifiers.command || modifiers.ctrl || modifiers.alt || function);
            let is = free && wanted.iter().any(|k| k.1 == *key && same(k.0, *modifiers));
            // one that is held undoes many, but does not stop and play
            found |= is && (!repeat || of_text);
            !is
        });
        found
    })
}

/// The window where they are chosen.
#[derive(Default)]
pub struct Chooser {
    pub open: bool,
    waiting: Option<Do>,
    wanted: String,
    said: String,
}

impl Chooser {
    /// Before anybody else: the next key is for the command that waits for it.
    pub fn listen(&mut self, ctx: &Context, keys: &mut Keys, keep: bool) {
        let Some(what) = self.waiting else { return };
        let pressed = ctx.input_mut(|i| {
            let mut found = None;
            i.events.retain(|e| {
                if let Event::Key { key, pressed: true, modifiers, .. } = e {
                    found.get_or_insert((*modifiers, *key));
                    return false;
                }
                // those that the system has for itself
                !matches!(e, Event::Text(_))
            });
            found
        });
        let Some((modifiers, key)) = pressed else { return };
        self.waiting = None;
        if key == Key::Escape {
            return;
        }
        let m = Modifiers { alt: modifiers.alt, shift: modifiers.shift, ..Default::default() };
        let m = if modifiers.command || modifiers.ctrl { m | Modifiers::COMMAND } else { m };
        let lost = keys.give(what, (m, key));
        self.said = if lost.is_empty() { String::new() } else { format!("{} had it, and now has another or none", lost.join(", ")) };
        self.changed(ctx, keys, keep);
    }

    fn changed(&mut self, ctx: &Context, keys: &Keys, keep: bool) {
        keys.share(ctx);
        if keep && let Err(e) = keys.keep() {
            self.said = e;
        }
    }

    pub fn show(&mut self, ctx: &Context, keys: &mut Keys, keep: bool) {
        let mut open = self.open;
        look::window(ctx, "Keys of the commands", &mut open).show(ctx, |ui| {
            ui.set_width(500.0);
            ui.horizontal(|ui| {
                let r = ui.add(TextEdit::singleline(&mut self.wanted).hint_text("Look for a command or a key").desired_width(240.0).margin(vec2(8.0, 6.0)));
                r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Look for a command"));
                look::hint(ui, "Click on a key and press another. Esc leaves it as it was");
            });
            ui.add_space(6.0);
            let mut changed = false;
            let words = self.wanted.to_lowercase();
            let is = |c: &Command, keys: &Keys| words.split_whitespace().all(|w| c.title.to_lowercase().contains(w) || keys.of(c).iter().any(|k| write(*k).to_lowercase().contains(w)));
            let tall = (ctx.content_rect().height() - 240.0).clamp(160.0, 520.0);
            ScrollArea::vertical().max_height(tall).min_scrolled_height(tall).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut none = true;
                for group in ALL.chunk_by(|a, b| a.group == b.group) {
                    let seen: Vec<&Command> = group.iter().filter(|c| is(c, keys)).collect();
                    if seen.is_empty() {
                        continue;
                    }
                    none = false;
                    ui.add_space(8.0);
                    look::caption(ui, &group[0].group.to_uppercase());
                    ui.add_space(4.0);
                    for (i, c) in seen.into_iter().enumerate() {
                        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 30.0), Sense::hover());
                        let fill = if ui.rect_contains_pointer(row) { look::RAISED } else if i % 2 == 0 { Color32::from_rgb(36, 37, 41) } else { Color32::TRANSPARENT };
                        ui.painter().rect_filled(row, 5.0, fill);
                        crate::widgets::text(ui, row.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, c.title, 12.5, INK);
                        let own = keys.of(c).to_vec();
                        let written = own.iter().copied().map(write).collect::<Vec<_>>().join(", ");
                        let waits = self.waiting == Some(c.what);
                        // each key is a cap, from the right
                        let mut right = row.right() - 34.0;
                        let spot = Rect::from_min_max(pos2(row.right() - 214.0, row.top() + 2.0), pos2(right, row.bottom() - 2.0));
                        let r = ui.interact(spot, Id::unique(("key", c.id)), Sense::click());
                        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("key of {}", c.id)));
                        let caps = if waits { vec!["press a key…".to_string()] } else if own.is_empty() { vec!["none".into()] } else { own.iter().rev().copied().map(write).collect() };
                        for cap in caps {
                            let ink = if waits { LIT } else if own.is_empty() { look::FAINT } else { INK };
                            let words = ui.painter().layout_no_wrap(cap, FontId::monospace(11.5), ink);
                            let key = Rect::from_min_size(pos2(right - words.size().x - 16.0, row.top() + 4.0), vec2(words.size().x + 16.0, 22.0));
                            ui.painter().rect(key, 5.0, if waits { look::GLOW } else if r.hovered() { look::HOT } else { look::DEEP }, Stroke::new(1.0, if waits || r.hovered() { LIT } else { look::EDGE }), StrokeKind::Inside);
                            ui.painter().galley(key.center() - words.size() / 2.0, words, ink);
                            right = key.left() - 5.0;
                        }
                        if r.on_hover_text("Click to give it another key").clicked() {
                            self.waiting = if waits { None } else { Some(c.what) };
                            self.said.clear();
                        }
                        if !written.is_empty() {
                            let cross = Rect::from_center_size(pos2(row.right() - 17.0, row.center().y), Vec2::splat(18.0));
                            let r = ui.interact(cross, Id::unique(("no key", c.id)), Sense::click());
                            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("no key for {}", c.id)));
                            look::icon(ui.painter(), cross.shrink(2.0), look::Icon::Close, if r.hovered() { LIT } else { look::FAINT });
                            if r.on_hover_text("Without a key").clicked() {
                                keys.mine.insert(c.id.into(), Vec::new());
                                changed = true;
                            }
                        }
                    }
                }
                if none {
                    ui.add_space(20.0);
                    look::hint(ui, "No command has that");
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.add_enabled(!keys.mine.is_empty(), Button::new("All as they came")).clicked() {
                    keys.mine.clear();
                    self.said.clear();
                    changed = true;
                }
                if self.said.is_empty() {
                    look::hint(ui, "While the keyboard to play is open, its letters are notes");
                } else {
                    ui.add(Label::new(RichText::new(&self.said).color(LIT)).wrap());
                }
            });
            if changed {
                self.changed(ctx, keys, keep);
            }
        });
        if !open {
            self.waiting = None;
        }
        self.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_kept_as_they_were_written() {
        for (i, c) in ALL.iter().enumerate() {
            assert_eq!(c.what as usize, i);
            assert_eq!(ALL.iter().filter(|o| o.id == c.id).count(), 1);
            for k in c.keys {
                let back = read(&write(*k)).unwrap();
                assert!(back.1 == k.1 && same(back.0, k.0), "{}", write(*k));
                assert_eq!(ALL.iter().flat_map(|o| o.keys).filter(|o| o.1 == k.1 && same(o.0, k.0)).count(), 1);
            }
        }
        let mut keys = Keys::default();
        assert_eq!(keys.give(Do::Play, (CTRL, Key::Y)), ["Redo"]);
        let back = Keys::from_text(&keys.text());
        assert_eq!(back.mine, keys.mine);
        assert_eq!(back.of(&ALL[Do::Redo as usize]).len(), 1);
        // one that is not understood is as it came
        let odd = Keys::from_text(r#"{"play": ["Hyper"], "gone": ["F1"], "loop": []}"#);
        assert_eq!(odd.of(&ALL[0]), ALL[0].keys);
        assert!(odd.of(&ALL[Do::Loop as usize]).is_empty());
    }
}

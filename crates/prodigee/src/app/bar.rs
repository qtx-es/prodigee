//! The bar at the top, the browser of what can be added, the line of news at
//! the bottom, and what is seen while the song is empty.

use crate::hue;
use super::*;
use crate::look::{self, Icon, Tint, button, caption, icon, strong};

/// The browser: columns, and in each one its shelves. What is in none of them
/// goes to the last one, so that a new module needs nothing here.
const SHELVES: [&[(&str, &[&str])]; 5] = [
    &[("Synthesizers", &["synth", "twin", "modular", "graintable", "prism", "donna", "steeple", "plush", "basil", "lightyear", "crossroads", "bassline", "layers", "operators", "object"]), ("Samplers", &["sampler", "elastic", "slicer"])],
    &[("Keyboards and strings", &["piano", "electric", "organ", "real_guitar", "guitar", "low_four", "rosin", "mallets", "world"]), ("Voice", &["singer", "choir", "tuner", "harmony"]), ("Drums", &["neighbours", "beat_drum", "drums_808", "drums", "pads"]), ("Sound and MIDI", &["audio", "midi_out"])],
    &[(BEFORE, &["arp", "chords", "note_echo", "note_tool", "chance", "drummer", "lanes", "beat", "steps", "stacked", "progress", "low_line", "four_minds", "mutator"]), ("Control", &["lfo", "twolfo", "curve", "blend", "knobs"]), (OTHERS, &["channel", "mixer", "mixer14"])],
    &[("Tone", &["equalizer", "eq", "filter", "stereo", "mic"]), ("Dynamics", &["finisher", "comp", "multiband", "limiter", "gate", "deesser", "transient", "drum_bus", "density", "pump", "gain"]), ("Dirt", &["amp", "preamp", "heater", "exciter", "saturator", "tape", "drive", "heat", "weather"])],
    &[("Space and time", &["reverb", "skies", "space", "delay", "echo", "ladders"]), ("Movement", &["modulation", "merry", "sweeper", "quartet", "unison"]), ("Strange", &["vocoder", "trigate", "grinder", "curves", "retro"]), ("To look", &["daylight"])],
];
const BEFORE: &str = "Before an instrument";
const OTHERS: &str = "Mixers and others";

/// The effects by shelves, first those that are usually shared by many channels.
pub(crate) fn effects() -> Vec<(&'static str, Vec<&'static Spec>)> {
    let mut all: Vec<(&str, Vec<&Spec>)> = SHELVES[3..].iter().rev().flat_map(|c| c.iter()).map(|(title, kinds)| (*title, kinds.iter().filter_map(|k| CATALOG.iter().copied().find(|s| s.kind == *k && effect(s))).collect())).collect();
    all.retain(|(title, _)| *title != "To look");
    all
}

/// What the person likes of the window, for other days.
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
#[serde(default)]
pub(super) struct Taste {
    pub size: f32,
    /// Samples that the card asks for each time.
    pub buffer: Option<u32>,
    /// How everything looks, by its name.
    pub theme: String,
}

impl Default for Taste {
    fn default() -> Self {
        Taste { size: 1.0, buffer: None, theme: hue::DEFAULT.into() }
    }
}

impl Taste {
    fn file() -> Option<PathBuf> {
        Some(config_folder()?.join("look.json"))
    }

    pub fn kept() -> Self {
        let text = Self::file().and_then(|f| std::fs::read(f).ok());
        text.and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    fn keep(&self) {
        // it is not worth to tell if it cannot
        if let (Some(file), Ok(text)) = (Self::file(), serde_json::to_vec_pretty(self)) {
            let _ = file.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(file, text);
        }
    }
}

/// What was chosen in the browser.
enum Pick {
    Module(&'static str),
    Sound(&'static str),
}

/// One line of the browser, with the color of its module.
fn row(ui: &mut Ui, title: &str, about: &str, color: Color32, note: &str, first: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
    let hot = r.hovered() || r.has_focus();
    if hot || first {
        ui.painter().rect_filled(rect, 5.0, if hot { hue::hot() } else { hue::glow() });
    }
    ui.painter().rect_filled(Rect::from_center_size(rect.left_center() + vec2(10.0, 0.0), vec2(4.0, 12.0)), 2.0, look::mix(color, hue::bright(), 0.25));
    let ink = if hot { hue::bright() } else { hue::ink() };
    let end = ui.painter().with_clip_rect(rect).text(rect.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, title, FontId::proportional(12.5), ink).right();
    if !note.is_empty() {
        ui.painter().with_clip_rect(rect.with_min_x(end)).text(pos2(end + 10.0, rect.center().y), Align2::LEFT_CENTER, note, FontId::proportional(11.0), hue::faint());
    }
    if about.is_empty() { r } else { r.on_hover_text(about) }.clicked()
}

/// The first thing that is told of a module.
fn first_words(about: &str) -> String {
    let line = about.lines().next().unwrap_or("");
    line.split(". ").next().unwrap_or(line).replace('`', "")
}

fn color_of(spec: &Spec) -> Color32 {
    let [r, g, b] = spec.color;
    hue::own(r, g, b)
}

fn effect(s: &Spec) -> bool {
    s.track == Track::None && s.inputs.iter().any(|p| p.key == "in") && s.outputs.iter().any(|p| p.key == "out")
}

impl App {
    pub(super) fn keep_taste(&self) {
        if self.keep {
            self.taste.keep();
        }
    }

    fn resize(&mut self, ctx: &Context, size: f32) {
        self.taste.size = (size * 20.0).round().clamp(12.0, 50.0) / 20.0;
        ctx.set_zoom_factor(self.taste.size);
        self.keep_taste();
    }

    /// Ctrl and + or − do it too, without asking here.
    pub(super) fn watch_size(&mut self, ctx: &Context) {
        if (ctx.zoom_factor() - self.taste.size).abs() > 0.01 {
            self.taste.size = ctx.zoom_factor();
            self.keep_taste();
        }
    }

    pub(super) fn bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let say = |what: &str, command: Do| match keys::text(&ctx, command) {
            key if key.is_empty() => what.to_string(),
            key => format!("{what} ({key})"),
        };
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
        // what fits, from what matters most to what matters least
        let room = all.width();
        let named = room > 1380.0;
        let measured = room > 1230.0;
        let timed = room > 1080.0;
        let whole = room > 960.0;
        let mut area = all;
        let split = |ui: &mut Ui, rect: Rect, layout: Layout| {
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
            child.spacing_mut().item_spacing.x = 2.0;
            child
        };

        // at the left, the song and where it is seen
        let mut left = split(ui, area, Layout::left_to_right(Align::Center));
        {
            let ui = &mut left;
            ui.spacing_mut().button_padding = vec2(9.0, 6.0);
            ui.menu_button("File", |ui| self.file_menu(ui));
            self.adder(ui, &say);
            let config = containers::menu::MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            let (menu, _) = containers::menu::MenuButton::new("Audio").config(config).ui(ui, |ui| self.audio_menu(ui));
            if menu.clicked() {
                self.devices = audio::devices();
                self.outputs = self.midi.outputs();
            }
            ui.menu_button("View", |ui| self.view_menu(ui));
            ui.add_space(if named { 10.0 } else { 4.0 });
            for (which, name, mixing, equalizers, key) in [
                (Icon::Rack, "Rack", false, false, (Do::Rack, "The modules")),
                (Icon::Mixer, "Mixer", true, false, (Do::Mixer, "The desk")),
                (Icon::Curve, "EQs", false, true, (Do::Equalizers, "All the equalizers, big")),
            ] {
                let on = self.mixing == mixing && if mixing { !self.desk.placing } else { self.rack.equalizers == equalizers };
                if button(ui, which, name, named, on.then_some(look::on()), true).on_hover_text(say(key.1, key.0)).clicked() {
                    (self.mixing, self.rack.equalizers, self.desk.placing) = (mixing, equalizers, false);
                    self.rack.back &= !equalizers;
                }
            }
            if button(ui, Icon::Room, "Room", named, (self.mixing && self.desk.placing).then_some(look::on()), true).on_hover_text(say("Where each channel sounds from, with loudspeakers around", Do::Room)).clicked() {
                (self.mixing, self.desk.placing) = (true, true);
            }
            area.min.x = ui.min_rect().right() + 8.0;
        }

        // at the right, the panels and how the machine is
        let mut right = split(ui, area, Layout::right_to_left(Align::Center));
        {
            let ui = &mut right;
            if button(ui, Icon::Keys, "Keys", false, self.piano.open.then_some(look::on()), true).on_hover_text(say("Play in the chosen track", Do::Piano)).clicked() {
                self.piano.toggle(&mut self.audio.controller);
            }
            if button(ui, Icon::Tracks, "Sequencer", false, self.arranging.then_some(look::on()), true).on_hover_text(say("The tracks", Do::Sequencer)).clicked() {
                self.arranging = !self.arranging;
            }
            let turns = !self.mixing && !self.rack.equalizers;
            if button(ui, Icon::Cables, "Cables", false, (turns && self.rack.back).then_some(look::on()), turns).on_hover_text(say("Turn the rack around", Do::Turn)).clicked() {
                self.rack.back = !self.rack.back;
            }
            ui.add_space(8.0);
            if button(ui, Icon::Power, "Reset", false, None, true).on_hover_text(say("Stops the sound engine and starts it again, with its card: if something is left sounding or there is no sound. The song does not change", Do::Reset)).clicked() {
                self.reset();
            }
            if measured {
                self.gauges(ui);
            }
            area.max.x = ui.min_rect().left() - 8.0;
        }

        // and between them the transport, in the middle of what is left
        let wide = 224.0 + if timed { 256.0 } else { 174.0 } + if self.count_in && timed { 28.0 } else { 0.0 } + if whole { 102.0 } else { 0.0 };
        let start = area.left() + ((area.width() - wide) / 2.0).max(0.0);
        let mut middle = split(ui, area.with_min_x(start), Layout::left_to_right(Align::Center));
        let ui = &mut middle;
        let playing = self.audio.controller.playing();
        if button(ui, Icon::Start, "To start", false, None, true).on_hover_text(say("Back to the start", Do::Start)).clicked() {
            if playing { self.audio.controller.seek(0.0) } else { self.audio.controller.stop() }
        }
        let go = Tint { fill: hue::rgb(34, 74, 46), ink: hue::green() };
        if button(ui, if playing { Icon::Stop } else { Icon::Play }, if playing { "Stop" } else { "Play" }, false, playing.then_some(go), true).on_hover_text(say("The song", Do::Play)).clicked() {
            self.toggle_play();
        }
        let recording = self.audio.controller.recording();
        let taking = if recording { Tint { fill: hue::red(), ink: hue::bright() } } else { Tint { fill: Color32::TRANSPARENT, ink: hue::red() } };
        if button(ui, Icon::Record, "Record", false, Some(taking), true).on_hover_text(say("What you play in the chosen track, and what comes in to the audio tracks with their R on", Do::Record)).clicked() {
            self.toggle_record();
        }
        ui.add_space(4.0);
        self.display(ui, timed);
        ui.add_space(4.0);
        let looping = self.project().looping.on;
        if button(ui, Icon::Loop, "Loop", false, looping.then_some(look::on()), true).on_hover_text(say("Between the two marks of the ruler", Do::Loop)).clicked() {
            self.toggle_loop();
        }
        let click = self.audio.controller.click;
        if button(ui, Icon::Click, "Click", false, click.then_some(look::on()), true).on_hover_text(say("The metronome", Do::Click)).clicked() {
            self.audio.controller.set_click(!click);
        }
        if whole && button(ui, Icon::CountIn, "Count-in", false, self.count_in.then_some(look::on()), true).on_hover_text("Click before recording, and how many bars").clicked() {
            self.count_in = !self.count_in;
        }
        if self.count_in && timed {
            called(ui.add_sized(vec2(24.0, 22.0), DragValue::new(&mut self.count).range(1..=4).speed(0.03)), "Bars of count-in").on_hover_text("Bars of click before recording");
        }
        let write = self.hand.write;
        let writes = Tint { fill: hue::rgb(84, 36, 32), ink: hue::rgb(255, 130, 112) };
        if button(ui, Icon::Write, "Write", false, write.then_some(writes), true).on_hover_text(say("The knobs that are moved while the song plays, with the mouse or a MIDI controller, stay in the song", Do::Write)).clicked() {
            self.hand.write = !write;
        }
        if !whole {
            return;
        }
        ui.add_space(4.0);
        let undo = self.document.undo_label().map(|l| say(&format!("Undo: {l}"), Do::Undo));
        if button(ui, Icon::Undo, "Undo", false, None, undo.is_some()).on_hover_text(undo.unwrap_or("Nothing to undo".into())).clicked() {
            self.document.undo();
        }
        let redo = self.document.redo_label().map(|l| say(&format!("Redo: {l}"), Do::Redo));
        if button(ui, Icon::Redo, "Redo", false, None, redo.is_some()).on_hover_text(redo.unwrap_or("Nothing to redo".into())).clicked() {
            self.document.redo();
        }
    }

    /// Where the song is and how fast it goes.
    fn display(&mut self, ui: &mut Ui, timed: bool) {
        let aside = if timed { 76.0 } else { 0.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(172.0 + aside, 34.0), Sense::hover());
        look::well(ui, rect);
        let step = self.audio.controller.step() as f64;
        let (bar, beat, part) = self.project().bars().place(step);
        let seconds = self.project().time().seconds(step).max(0.0);
        let painter = ui.painter();
        painter.text(rect.left_center() + vec2(76.0, 0.0), Align2::RIGHT_CENTER, format!("{bar}.{beat}.{part}"), FontId::monospace(17.0), hue::lit());
        if timed {
            painter.text(rect.left_center() + vec2(142.0, 0.0), Align2::RIGHT_CENTER, format!("{}:{:04.1}", (seconds / 60.0) as u32, seconds % 60.0), FontId::monospace(12.0), hue::dim());
        }
        painter.vline(rect.left() + 82.0 + aside, rect.shrink(8.0).y_range(), Stroke::new(1.0, hue::edge()));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(rect.with_min_x(rect.left() + 86.0 + aside)).layout(Layout::left_to_right(Align::Center)));
        let ui = &mut inside;
        ui.spacing_mut().button_padding = vec2(5.0, 3.0);
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        let mut tempo = self.project().tempo;
        if self.audio.controller.following() {
            let said = self.audio.controller.outside().map_or("waits for the clock".into(), |bpm| format!("follows {bpm:.1} bpm"));
            ui.add(Label::new(RichText::new(said).color(hue::lit()).size(11.0)).truncate()).on_hover_text(self.midi.follows.clone().unwrap_or_default());
        } else if !self.project().tempos.is_empty() {
            ui.add_space(5.0);
            ui.label(RichText::new(format!("{:.1} bpm", self.project().time().bpm(step))).color(hue::ink())).on_hover_text("The song has its own curve of tempo: its lane is over the tracks");
        } else if ui.add(DragValue::new(&mut tempo).range(30.0..=300.0).speed(0.25).fixed_decimals(1).suffix(" bpm")).on_hover_text("The tempo: drag it, or click and write it").changed() {
            let _ = self.document.drag("Tempo", &[Op::Tempo { bpm: tempo }]);
        }
    }

    /// The level of the song, and what the sound takes of the machine.
    fn gauges(&mut self, ui: &mut Ui) {
        let load = |x: f32| format!("{:.0} %", x * 100.0);
        let costs = self.audio.controller.costs();
        let all = self.audio.controller.load();
        let (rect, r) = ui.allocate_exact_size(vec2(118.0, 34.0), Sense::hover());
        r.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("load {}", load(all))));
        let color = if all > 0.85 { hue::red() } else if all > 0.7 { hue::lit() } else { hue::dim() };
        text(ui, rect.left_top() + vec2(0.0, 5.0), Align2::LEFT_TOP, "OUT", 9.5, hue::faint());
        meter(ui, Rect::from_min_size(rect.min + vec2(28.0, 8.0), vec2(90.0, 6.0)), self.audio.controller.level(OUT));
        text(ui, rect.left_top() + vec2(0.0, 19.0), Align2::LEFT_TOP, "CPU", 9.5, hue::faint());
        let bar = Rect::from_min_size(rect.min + vec2(28.0, 23.0), vec2(56.0, 4.0));
        ui.painter().rect_filled(bar, 2.0, hue::raised());
        ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * all.clamp(0.0, 1.0)), 2.0, color);
        text(ui, pos2(rect.right(), bar.center().y), Align2::RIGHT_CENTER, load(all), 10.0, color);
        r.on_hover_ui(|ui| {
            ui.set_max_width(300.0);
            ui.label("What the sound takes of the time that it has. Near 100 % it breaks up. In a large song several cores share it. The heaviest, each one in its core:");
            for (id, cost) in costs.iter().take(8).filter(|c| c.1 >= 0.005) {
                ui.label(format!("{id}: {}", load(*cost)));
            }
        });
    }

    fn theme_menu(&mut self, ui: &mut Ui) {
        caption(ui, "Theme");
        let ctx = ui.ctx().clone();
        for theme in self.themes.clone() {
            let r = ui.add(Button::selectable(theme.name == self.taste.theme, &theme.name).min_size(vec2(230.0, 24.0)));
            for (i, color) in theme.sample().into_iter().enumerate() {
                ui.painter().circle(r.rect.right_center() - vec2(12.0 + (3 - i) as f32 * 13.0, 0.0), 4.5, color, Stroke::new(1.0, hue::veil(50)));
            }
            if if theme.about.is_empty() { r } else { r.on_hover_text(&theme.about) }.clicked() {
                self.wear(&ctx, &theme.name);
                self.keep_taste();
            }
        }
        ui.menu_button("Your own themes", |ui| {
            if ui.button("Make one from this").on_hover_text("Writes this theme in a file, with all of its colors, to change them").clicked() {
                self.notice = Some(self.write_theme().unwrap_or_else(|e| format!("The theme could not be written: {e}")));
                ui.close();
            }
            if ui.button("Read them again").on_hover_text("After changing a file: it is seen at once").clicked() {
                let wrong = self.read_themes(&ctx);
                self.notice = Some(if wrong.is_empty() { format!("{} themes", self.themes.len()) } else { wrong.join("; ") });
                ui.close();
            }
        });
    }

    /// Everything looks as that theme from now on, or as Default if it is not there.
    pub fn wear(&mut self, ctx: &Context, name: &str) {
        let Some(theme) = self.themes.iter().find(|t| t.name == name).or(self.themes.first()) else { return };
        self.taste.theme = name.into();
        self.theme = theme;
        hue::wear(theme);
        look::dress(ctx);
        ctx.request_repaint();
    }

    fn themes_folder(&self) -> Option<PathBuf> {
        config_folder().filter(|_| self.keep).map(|f| f.join("themes"))
    }

    /// Those of the program and those of the person. Returns what is wrong in the files.
    pub(super) fn read_themes(&mut self, ctx: &Context) -> Vec<String> {
        let (themes, wrong) = hue::all(self.themes_folder().as_deref());
        self.themes = themes;
        self.wear(ctx, &self.taste.theme.clone());
        wrong
    }

    fn write_theme(&mut self) -> Result<String, String> {
        let folder = self.themes_folder().ok_or("there is no folder for them")?;
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        // never over another one
        let (name, file) = (1..).map(|n| format!("Mine {n}")).map(|name| (name.clone(), folder.join(format!("{}.json", name.to_lowercase().replace(' ', "-"))))).find(|(name, file)| !file.exists() && !self.themes.iter().any(|t| t.name == *name)).ok_or("there is no name left")?;
        std::fs::write(&file, self.theme.written(&name)).map_err(|e| e.to_string())?;
        Ok(format!("{name} is in {}. Change it, and then View, Your own themes, Read them again", file.display()))
    }

    fn view_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(230.0);
        let ctx = ui.ctx().clone();
        let line = |ui: &mut Ui, on: bool, name: &str, key: Option<Do>| ui.add(Button::selectable(on, name).shortcut_text(key.map_or(String::new(), |k| keys::text(&ctx, k))).min_size(vec2(230.0, 24.0))).clicked();
        caption(ui, "In the middle");
        let (rack, placing) = (!self.mixing, self.desk.placing);
        if line(ui, rack && !self.rack.equalizers && !self.rack.back, "The rack", Some(Do::Rack)) {
            (self.mixing, self.rack.equalizers, self.rack.back) = (false, false, false);
        }
        if line(ui, rack && self.rack.back, "The cables of the rack", Some(Do::Turn)) {
            (self.mixing, self.rack.equalizers, self.rack.back) = (false, false, true);
        }
        if line(ui, !rack && !placing, "The mixer", Some(Do::Mixer)) {
            (self.mixing, self.desk.placing) = (true, false);
        }
        if line(ui, rack && self.rack.equalizers, "The equalizers", Some(Do::Equalizers)) {
            (self.mixing, self.rack.equalizers, self.rack.back) = (false, true, false);
        }
        if line(ui, !rack && placing, "The room", Some(Do::Room)) {
            (self.mixing, self.desk.placing) = (true, true);
        }
        ui.separator();
        caption(ui, "Around it");
        if line(ui, self.arranging, "The tracks", Some(Do::Sequencer)) {
            self.arranging = !self.arranging;
        }
        if line(ui, self.piano.open, "The keyboard to play", Some(Do::Piano)) {
            self.piano.toggle(&mut self.audio.controller);
        }
        ui.separator();
        self.theme_menu(ui);
        ui.separator();
        caption(ui, "Size of everything");
        ui.horizontal(|ui| {
            let now = self.taste.size;
            for size in [0.8, 1.0, 1.25, 1.5, 2.0] {
                if ui.selectable_label((now - size).abs() < 0.02, format!("{:.0} %", size * 100.0)).clicked() {
                    self.resize(ui.ctx(), size);
                }
            }
        });
        ui.separator();
        if ui.button("Keys of the commands…").clicked() {
            self.chooser.open = true;
            ui.close();
        }
    }

    /// The button of the browser, and the browser.
    fn adder(&mut self, ui: &mut Ui, say: &dyn Fn(&str, Do) -> String) {
        let r = ui.button("Add").on_hover_text(say("Instruments, effects and sounds", Do::Add));
        let open = (r.clicked() || std::mem::take(&mut self.adds)).then_some(SetOpenCommand::Toggle);
        // it stays open while where the effects go is chosen
        let shown = Popup::menu(&r).open_memory(open).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            let starts = !std::mem::replace(&mut self.adding, true);
            if starts {
                self.wanted.clear();
            }
            self.browser(ui, starts);
        });
        self.adding = shown.is_some();
    }

    fn browser(&mut self, ui: &mut Ui, starts: bool) {
        let mut picked = None;
        let screen = ui.ctx().content_rect().size();
        let wide = 158f32;
        ui.set_width((5.0 * (wide + 10.0)).min(screen.x - 90.0));
        ui.horizontal(|ui| {
            let r = ui.add(TextEdit::singleline(&mut self.wanted).hint_text("Look for an instrument, an effect or a sound").desired_width(330.0).margin(Margin::symmetric(9, 6)));
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Look for something to add"));
            if starts {
                r.request_focus();
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Effects go to").color(hue::dim()));
            let track = self.sequencer.chosen.clone().unwrap_or("no track".into());
            for (name, master) in [(track.as_str(), false), ("the master", true)] {
                if ui.selectable_label(self.to_master == master, name).on_hover_text("Choose a track by its name in the sequencer").clicked() {
                    self.to_master = master;
                }
            }
        });
        ui.add_space(4.0);
        let high = screen.y - 130.0;
        if self.wanted.trim().is_empty() {
            ui.horizontal(|ui| {
                ui.menu_button("Recorded instruments", |ui| {
                    if let Some(sound) = crate::rack::library_menu(ui, None, |_| true) {
                        picked = Some(Pick::Sound(sound));
                    }
                }).response.on_hover_text("Pianos, guitars, basses, drums and all of an orchestra, recorded from the real ones");
                ui.menu_button("Plugins", |ui| self.plugins_menu(ui)).response.on_hover_text("Those of this computer: CLAP, VST3, VST2, LV2 and LADSPA");
            });
            ui.separator();
            let before = self.sequencer.track(self.document.project()).map(|m| format!("Before {}", m.id));
            ScrollArea::both().max_height(high).min_scrolled_height(high.min(560.0)).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
                    for column in SHELVES {
                        ui.vertical(|ui| {
                            ui.set_width(wide);
                            for (n, (title, kinds)) in column.iter().enumerate() {
                                ui.add_space(if n > 0 { 10.0 } else { 0.0 });
                                caption(ui, before.as_deref().filter(|_| *title == BEFORE).unwrap_or(title));
                                ui.add_space(3.0);
                                let known = kinds.iter().filter_map(|k| CATALOG.iter().copied().find(|s| s.kind == *k));
                                let others = CATALOG.iter().copied().filter(|s| *title == OTHERS && s.kind != "output" && !SHELVES.iter().flat_map(|c| c.iter()).any(|s2| s2.1.contains(&s.kind)));
                                for spec in known.chain(others) {
                                    if row(ui, spec.title, spec.about, color_of(spec), "", false) {
                                        picked = Some(Pick::Module(spec.kind));
                                    }
                                }
                            }
                        });
                    }
                });
            });
        } else {
            ui.separator();
            let found = self.found();
            // Enter takes the first one
            if ui.input(|i| i.key_pressed(Key::Enter)) && let Some(first) = found.first() {
                picked = Some(match first.0 {
                    Pick::Module(kind) => Pick::Module(kind),
                    Pick::Sound(key) => Pick::Sound(key),
                });
            }
            ScrollArea::vertical().max_height(high.min(560.0)).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if found.is_empty() {
                    ui.label(RichText::new("There is nothing like that. Plugins have their own list").color(hue::dim()));
                }
                for (n, (pick, title, note, color)) in found.into_iter().enumerate() {
                    if row(ui, &title, "", color, &note, n == 0) {
                        picked = Some(pick);
                    }
                }
            });
        }
        match picked {
            Some(Pick::Module(kind)) => self.add(kind),
            Some(Pick::Sound(sound)) => self.library(ui.ctx(), None, sound),
            None => return,
        }
        ui.close();
    }

    /// What has all the words that were written: first those that have them in
    /// their name.
    fn found(&self) -> Vec<(Pick, String, String, Color32)> {
        let words: Vec<String> = self.wanted.to_lowercase().split_whitespace().map(str::to_string).collect();
        let has = |text: &str| { let text = text.to_lowercase(); words.iter().all(|w| text.contains(w)) };
        let starts = |title: &str| title.to_lowercase().split_whitespace().any(|t| t.starts_with(&words[0]));
        let mut all = Vec::new();
        for s in CATALOG.iter().filter(|s| s.kind != "output") {
            let presets = s.presets().iter().any(|p| has(p.name));
            if has(&format!("{} {}", s.title, s.about)) || presets {
                let rank = if has(s.title) { if starts(s.title) { 0 } else { 1 } } else if presets { 4 } else { 3 };
                all.push((rank, (Pick::Module(s.kind), s.title.to_string(), first_words(s.about), color_of(s))));
            }
        }
        for s in &library::library().sounds {
            if has(&format!("{} {} {}", s.title, s.group, s.about)) {
                let rank = if has(&s.title) { 2 } else { 5 };
                all.push((rank, (Pick::Sound(&s.key), s.title.clone(), format!("Recorded · {} · {}", s.group, s.about), hue::lit())));
            }
        }
        all.sort_by_key(|a| a.0);
        all.truncate(60);
        all.into_iter().map(|a| a.1).collect()
    }

    /// The line at the bottom: the news, and at the right what song it is.
    pub(super) fn news(&mut self, ui: &mut Ui) {
        let all = ui.available_rect_before_wrap();
        let name = self.name().unwrap_or("untitled".into());
        let project = self.project();
        let tracks = project.modules.iter().filter(|m| m.spec().track != Track::None).count();
        let said = format!("{name}{}", if self.document.dirty { " •" } else { "" });
        let right = ui.painter().text(all.right_center(), Align2::RIGHT_CENTER, format!("{said}   ·   {tracks} tracks   ·   {:.0} kHz", self.audio.controller.sr / 1000.0), FontId::proportional(11.0), hue::dim());
        let title = format!("{said} · prodigee");
        if self.title != title {
            ui.ctx().send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        let place = all.with_max_x(right.left() - 16.0);
        let mut line = ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center)));
        match &self.notice {
            Some(notice) => {
                line.painter().circle_filled(place.left_center() + vec2(3.0, 0.0), 3.0, hue::lit());
                line.add_space(14.0);
                let r = line.add(Label::new(RichText::new(notice).color(hue::ink()).size(12.0)).truncate().sense(Sense::click()));
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.notice = None;
                }
            }
            None => {
                let ctx = line.ctx().clone();
                let hints: Vec<String> = [("plays", Do::Play), ("records", Do::Record), ("adds", Do::Add), ("the mixer", Do::Mixer), ("the cables", Do::Turn), ("the keyboard", Do::Piano)].iter().map(|(what, k)| (keys::text(&ctx, *k), what)).filter(|h| !h.0.is_empty()).map(|(k, what)| format!("{} {what}", k.split(',').next().unwrap_or(""))).collect();
                line.add(Label::new(RichText::new(hints.join("    ")).color(hue::faint()).size(11.0)).truncate());
            }
        }
    }

    /// While there is nothing in the rack: ways to start.
    pub(super) fn welcome(&mut self, ui: &mut Ui) {
        let all = ui.available_rect_before_wrap();
        let mut child = ui.new_child(UiBuilder::new().max_rect(all).layout(Layout::top_down(Align::Center)));
        let ui = &mut child;
        let tall = 360.0;
        ui.add_space(((all.height() - tall) / 2.0).max(12.0));
        ui.label(RichText::new("What do you want to start with?").font(strong(20.0)).color(hue::ink()));
        ui.add_space(4.0);
        ui.label(RichText::new("All of it can be changed later, and undone").color(hue::dim()));
        ui.add_space(20.0);
        let card = |ui: &mut Ui, which: Icon, title: &str, about: &str| {
            let (rect, r) = ui.allocate_exact_size(vec2(160.0, 116.0), Sense::click());
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
            let hot = r.hovered() || r.has_focus();
            ui.painter().rect(rect, 10.0, if hot { hue::raised() } else { hue::panel() }, Stroke::new(1.0, if hot { hue::lit() } else { hue::edge() }), StrokeKind::Inside);
            icon(ui.painter(), Rect::from_center_size(rect.center_top() + vec2(0.0, 32.0), Vec2::splat(26.0)), which, hue::lit());
            ui.painter().text(rect.center_top() + vec2(0.0, 58.0), Align2::CENTER_TOP, title, strong(13.0), hue::ink());
            let lines = ui.painter().layout(about.into(), FontId::proportional(11.0), hue::dim(), rect.width() - 20.0);
            ui.painter().galley(pos2(rect.center().x - lines.size().x / 2.0, rect.top() + 78.0), lines, hue::dim());
            r.on_hover_cursor(CursorIcon::PointingHand).clicked()
        };
        let mut picked = None;
        let narrow = all.width() < 700.0;
        let left = ((all.width() - if narrow { 326.0 } else { 658.0 }) / 2.0).max(8.0);
        let cards = [(Icon::Drum, "A beat", "Drums that were recorded"), (Icon::Keys, "A piano", "A grand, key by key"), (Icon::Rack, "A new sound", "The hybrid synthesizer"), (Icon::Wave, "My voice", "A track to record")];
        for (n, line) in cards.chunks(if narrow { 2 } else { 4 }).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.add_space(left);
                for (i, (which, title, about)) in line.iter().enumerate() {
                    if card(ui, *which, title, about) {
                        picked = Some(n * 2 + i);
                    }
                }
            });
        }
        let sound = |words: &[&str]| library::library().sounds.iter().find(|s| words.iter().any(|w| s.key == *w)).map(|s| s.key.as_str());
        match picked {
            Some(0) => match sound(&["rock"]) { Some(s) => self.library(ui.ctx(), None, s), None => self.add("beat_drum") },
            Some(1) => match sound(&["grand"]) { Some(s) => self.library(ui.ctx(), None, s), None => self.add("piano") },
            Some(2) => self.add("prism"),
            Some(_) => self.add("audio"),
            None => {}
        }
        ui.add_space(18.0);
        ui.label(RichText::new("or listen to a song that is made").color(hue::dim()));
        ui.add_space(6.0);
        let wide = |s: &DemoSong| ui.painter().layout_no_wrap(s.name.into(), FontId::proportional(12.5), hue::ink()).size().x + 26.0;
        // as many lines as they need, none much shorter than the others
        let widths: Vec<f32> = SONGS.iter().map(wide).collect();
        let whole: f32 = widths.iter().sum();
        let lines = (whole / (all.width() - 120.0).clamp(200.0, 900.0)).ceil().max(1.0);
        let mut rows: Vec<(f32, Vec<&DemoSong>)> = vec![Default::default()];
        for (song, width) in SONGS.iter().zip(widths) {
            if rows[rows.len() - 1].0 + width / 2.0 > whole / lines {
                rows.push(Default::default());
            }
            let row = rows.last_mut().expect("it has one");
            row.0 += width;
            row.1.push(song);
        }
        for (width, songs) in rows {
            ui.horizontal(|ui| {
                ui.add_space(((all.width() - width) / 2.0).max(8.0));
                for song in songs {
                    let r = ui.button(song.name).on_hover_text(song.about);
                    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Open {}", song.name)));
                    if r.clicked() && self.can_leave() {
                        self.open_demo(song);
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_in_the_shelves_exists_and_once() {
        let all: Vec<&str> = SHELVES.iter().flat_map(|c| c.iter()).flat_map(|s| s.1.iter().copied()).collect();
        for (i, kind) in all.iter().enumerate() {
            assert!(CATALOG.iter().any(|s| s.kind == *kind), "{kind}");
            assert!(!all[..i].contains(kind), "{kind} is twice");
        }
        // those that go before an instrument are together
        for s in CATALOG.iter().filter(|s| s.player()) {
            assert!(SHELVES[2][0].1.contains(&s.kind), "{}", s.kind);
        }
        for s in CATALOG.iter().filter(|s| effect(s)) {
            assert!(SHELVES[3..].iter().flat_map(|c| c.iter()).any(|x| x.1.contains(&s.kind)) || SHELVES[2][2].1.contains(&s.kind), "{} is an effect", s.kind);
        }
    }
}

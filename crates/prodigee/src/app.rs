use crate::audio::{self, Audio};
use crate::chat::Chat;
use crate::desk::Desk;
use crate::piano::{self, Piano};
use crate::rack::{Action, Rack};
use crate::sequencer::{Ask, Sequencer};
use crate::widgets::*;
use eframe::egui::*;
use prodigee_ai::Assistant;
use prodigee_core::catalog::{CATALOG, Track};
use prodigee_core::document::Document;
use prodigee_core::ops::{Op, Value};
use prodigee_core::live::Recorded;
use prodigee_core::project::{OUT, Project, Sound};
use prodigee_core::take::{Take, Takes};
use prodigee_core::{analysis, file, wav};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

pub struct App {
    document: Document,
    path: Option<PathBuf>,
    audio: Audio,
    rack: Rack,
    desk: Desk,
    sequencer: Sequencer,
    piano: Piano,
    /// In the middle, the desk or the rack.
    mixing: bool,
    /// Below, the sequencer.
    arranging: bool,
    /// A bar of click before recording.
    count_in: bool,
    chat: Chat,
    /// The last thing worth telling, at the bottom.
    notice: Option<String>,
    export: Option<Receiver<Result<(), String>>>,
}

/// Writes from the start, and the two seconds and a half that its echoes last.
/// `bars`: how many, if not the whole song.
pub fn export(project: &Project, takes: &Takes, path: &Path, bars: Option<f32>) -> Result<(), String> {
    let steps = bars.map_or(project.end(), |b| b * 16.0);
    if steps <= 0.0 {
        return Err("the song is empty".into());
    }
    let render = analysis::render(project, takes, 48000.0, 0.0, steps, 2.5, &[OUT]);
    let [l, r] = &render.tracks[OUT];
    let mut data = Vec::new();
    wav::write(&mut data, 48000, l, r).and_then(|()| std::fs::write(path, data)).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn load(path: &Path) -> Result<(Project, Takes), String> {
    std::fs::read(path).map_err(|e| e.to_string()).and_then(|data| file::load(&data)).map_err(|e| format!("{}: {e}", path.display()))
}

/// So that opening a song never opens the microphone.
fn disarmed(mut project: Project) -> Project {
    for module in project.modules.iter_mut().filter(|m| m.kind == "audio") {
        module.params.insert("rec".into(), 0.0);
        module.params.insert("monitor".into(), 0.0);
    }
    project
}

fn note_name(pitch: f32) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let n = pitch.round() as i32;
    let cents = ((pitch - n as f32) * 100.0).round();
    format!("{}{}{}", NAMES[n.rem_euclid(12) as usize], n.div_euclid(12) - 1, if cents == 0.0 { String::new() } else { format!(" {cents:+} cents") })
}

fn on(project: &Project, id: &str, key: &str) -> bool {
    project.module(id).and_then(|m| Some(m.get(m.spec().param(key)?))).is_some_and(|v| v > 0.5)
}

impl App {
    pub fn new(ctx: &Context, project: Project, takes: Takes, path: Option<PathBuf>) -> Self {
        Self::with(ctx, project, takes, path, Chat::new(ctx))
    }

    pub fn with_assistant(ctx: &Context, project: Project, assistant: Assistant) -> Self {
        Self::with(ctx, project, Takes::new(), None, Chat::with(assistant))
    }

    fn with(ctx: &Context, project: Project, takes: Takes, path: Option<PathBuf>, chat: Chat) -> Self {
        ctx.set_theme(Theme::Dark);
        ctx.style_mut_of(Theme::Dark, |style| {
            style.visuals.panel_fill = Color32::from_rgb(30, 31, 34);
            style.visuals.selection.bg_fill = shade(LIT, 0.55);
        });
        let project = disarmed(project);
        let audio = audio::start(&project, &takes);
        App {
            notice: audio.problem.clone(),
            audio,
            document: Document::new(project, takes),
            path,
            rack: Rack::default(),
            desk: Desk::default(),
            sequencer: Sequencer::default(),
            piano: Piano::default(),
            mixing: false,
            arranging: true,
            count_in: true,
            chat,
            export: None,
        }
    }

    pub fn project(&self) -> &Project {
        self.document.project()
    }

    fn edit(&mut self, label: &str, ops: &[Op]) {
        if let Err(e) = self.document.edit(label, ops) {
            self.notice = Some(e);
        }
    }

    fn replace(&mut self, project: Project, takes: Takes, path: Option<PathBuf>) {
        if self.audio.controller.playing() {
            self.audio.controller.stop();
        }
        self.piano.silence(&mut self.audio.controller);
        self.audio.controller.seek(0.0);
        self.document = Document::new(disarmed(project), takes);
        self.sequencer = Sequencer::default();
        self.path = path;
        self.notice = None;
    }

    /// True if there is nothing to lose, or the person does not mind.
    fn can_leave(&self) -> bool {
        !self.document.dirty
            || rfd::MessageDialog::new()
                .set_title("prodigee")
                .set_description("The project has changes that are not saved. Discard them?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes
    }

    fn open(&mut self) {
        if !self.can_leave() {
            return;
        }
        let Some(path) = rfd::FileDialog::new().add_filter("prodigee", &["prodigee"]).pick_file() else { return };
        match load(&path) {
            Ok((project, takes)) => self.replace(project, takes, Some(path)),
            Err(e) => self.notice = Some(e),
        }
    }

    fn save(&mut self, ask: bool) {
        let known = self.path.clone().filter(|_| !ask);
        let Some(path) = known.or_else(|| rfd::FileDialog::new().add_filter("prodigee", &["prodigee"]).set_file_name("song.prodigee").save_file()) else { return };
        // to one side first, so that a failure does not leave half a file
        let aside = path.with_extension("prodigee.tmp");
        let data = file::save(self.project(), self.document.takes());
        match data.and_then(|data| std::fs::write(&aside, data).and_then(|()| std::fs::rename(&aside, &path)).map_err(|e| e.to_string())) {
            Ok(()) => {
                self.notice = Some(format!("Saved in {}", path.display()));
                self.path = Some(path);
                self.document.dirty = false;
            }
            Err(e) => self.notice = Some(format!("Not saved: {}: {e}", path.display())),
        }
    }

    fn export(&mut self, ctx: &Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).set_file_name("song.wav").save_file() else { return };
        let (sender, receiver) = channel();
        let (project, takes, ctx) = (self.project().clone(), self.document.takes().clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = sender.send(export(&project, &takes, &path, None));
            ctx.request_repaint();
        });
        self.export = Some(receiver);
        self.notice = Some("Exporting…".into());
    }

    fn import(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).pick_file() else { return };
        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|data| wav::read(&data)) {
            Ok(take) => self.import_take(take),
            Err(e) => self.notice = Some(format!("{}: {e}", path.display())),
        }
    }

    fn sample(&mut self, id: &str, path: Option<PathBuf>) {
        let Some(path) = path.or_else(|| rfd::FileDialog::new().add_filter("WAV", &["wav"]).pick_file()) else { return };
        let name = path.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|data| wav::read(&data)) {
            Ok(take) => self.load_sample(id, &name, take),
            Err(e) => self.notice = Some(format!("{}: {e}", path.display())),
        }
    }

    /// Gives it to a sampler, in tune if its pitch can be heard, and turns an
    /// oscillator to it if none was.
    pub fn load_sample(&mut self, id: &str, name: &str, take: Take) {
        if take.left.is_empty() {
            self.notice = Some(format!("{name} is empty"));
            return;
        }
        let pitch = take.pitch();
        let take = self.document.add_sample(name, take);
        let mut ops = vec![Op::Sample { id: id.into(), take: Some(take.clone()) }];
        ops.push(Op::set(id, "root", pitch.unwrap_or(60.0)));
        let plays = |key: &str| self.project().module(id).and_then(|m| Some(m.spec().param(key)?.show(*m.params.get(key)?))).is_some_and(|e| e == "sample" || e == "grains");
        if !plays("a_engine") && !plays("b_engine") {
            ops.push(Op::Set { id: id.into(), params: [("a_engine".to_string(), Value::Name("sample".into())), ("a_shape".to_string(), Value::Number(0.0))].into() });
        }
        self.edit(&format!("Sample {take}"), &ops);
        self.notice = Some(pitch.map_or_else(|| format!("{take}: no clear pitch, so it sounds as it is at C4"), |p| format!("{take}: its pitch is {}", note_name(p))));
    }

    /// Puts it where the song is, in the chosen audio track or in a new one.
    pub fn import_take(&mut self, take: Take) {
        let chosen = self.sequencer.selected.as_ref().and_then(|(id, _)| self.project().module(id));
        let track = chosen.into_iter().chain(&self.project().modules).find(|m| m.spec().track == Track::Audio).map(|m| m.id.clone());
        let track = track.or_else(|| {
            self.add("audio");
            self.project().modules.iter().find(|m| m.kind == "audio").map(|m| m.id.clone())
        });
        let Some(track) = track else { return };
        let start = self.audio.controller.step();
        self.place(vec![(track, take)], start, 0.0);
    }

    /// Each take in its track, over what there was.
    fn place(&mut self, takes: Vec<(String, Take)>, start: f32, offset: f32) {
        let mut ops = Vec::new();
        for (id, take) in takes {
            let len = (take.seconds() - offset) * self.project().tempo / 15.0;
            if len < 0.25 {
                self.notice = Some("Too short: nothing was kept".into());
                continue;
            }
            let clear = self.project().ops_to_clear(&id, start, start + len);
            // after those that are made by the cuts
            let made = clear.iter().filter_map(|op| if let Op::Clip { clip, .. } = op { Some(clip + 1) } else { None });
            let clip = made.chain(self.project().module(&id).map(|m| m.free_clip())).max().unwrap_or(1);
            ops.extend(clear);
            let sound = Sound { take: self.document.add_take(take), offset, gain: 0.0 };
            ops.push(Op::Clip { id: id.clone(), clip, start: Some(start), len: Some(len), cycle: None, notes: None, audio: Some(sound) });
            self.sequencer.selected = Some((id, clip));
        }
        if !ops.is_empty() {
            self.edit("Record", &ops);
        }
    }

    fn armed(&self) -> Vec<String> {
        self.project().modules.iter().filter(|m| m.kind == "audio" && on(self.project(), &m.id, "rec")).map(|m| m.id.clone()).collect()
    }

    fn keep(&mut self, recorded: &Recorded) {
        let takes: Vec<_> = self.armed().into_iter().map(|id| {
            let input = self.project().module(&id).and_then(|m| m.params.get("input").copied()).unwrap_or(0.0);
            (id, recorded.take(input))
        }).collect();
        self.place(takes, recorded.start, recorded.delay);
    }

    fn toggle_play(&mut self) {
        if self.audio.controller.playing() {
            self.audio.controller.stop();
        } else {
            self.audio.controller.play();
        }
    }

    fn toggle_record(&mut self) {
        if self.audio.controller.recording() {
            self.audio.controller.punch_out();
        } else if self.armed().is_empty() {
            self.notice = Some("To record, turn on the R of an audio track (Add, Audio Track)".into());
        } else {
            self.audio.controller.record(if self.count_in { 16.0 } else { 0.0 });
        }
    }

    fn toggle_loop(&mut self) {
        let l = self.project().looping;
        self.edit("Loop", &[Op::Loop { on: !l.on, start: l.start, end: l.end }]);
    }

    fn add(&mut self, kind: &str) {
        let mut ops = self.project().ops_to_add(kind);
        // the output likes to be the last one
        ops.push(Op::Move { id: OUT.into(), index: usize::MAX });
        self.edit(&format!("Add {kind}"), &ops);
    }

    fn shortcuts(&mut self, ui: &Ui) {
        let ctx = ui.ctx();
        let track = self.sequencer.track(self.document.project()).map(|m| m.id.clone());
        self.piano.keys(ctx, track.as_deref(), &mut self.audio.controller);
        let hit = |m, k| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
        if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            self.save(true);
        }
        if hit(Modifiers::COMMAND, Key::S) {
            self.save(false);
        }
        if hit(Modifiers::COMMAND, Key::O) {
            self.open();
        }
        if hit(Modifiers::NONE, Key::Tab) {
            ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
            self.rack.back = !self.rack.back;
            self.mixing = false;
        }
        if hit(Modifiers::NONE, Key::F4) {
            self.piano.toggle(&mut self.audio.controller);
        }
        if hit(Modifiers::NONE, Key::F5) {
            self.mixing = true;
        }
        if hit(Modifiers::NONE, Key::F6) {
            self.mixing = false;
        }
        if hit(Modifiers::NONE, Key::F7) {
            self.arranging = !self.arranging;
        }
        if hit(Modifiers::COMMAND, Key::Enter) {
            self.toggle_record();
        }
        // while writing, these keys belong to the text
        if !ctx.text_edit_focused() {
            if hit(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || hit(Modifiers::COMMAND, Key::Y) {
                self.document.redo();
            }
            if hit(Modifiers::COMMAND, Key::Z) {
                self.document.undo();
            }
            if hit(Modifiers::NONE, Key::Space) {
                self.toggle_play();
            }
            if hit(Modifiers::NONE, Key::L) {
                self.toggle_loop();
            }
            if hit(Modifiers::NONE, Key::C) {
                let on = self.audio.controller.click;
                self.audio.controller.set_click(!on);
            }
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(9.0, 5.0);
            ui.menu_button("File", |ui| {
                if ui.button("New").clicked() && self.can_leave() {
                    self.replace(Project::default(), Takes::new(), None);
                }
                if ui.button("Open…").clicked() {
                    self.open();
                }
                if ui.button("Save").clicked() {
                    self.save(false);
                }
                if ui.button("Save as…").clicked() {
                    self.save(true);
                }
                ui.separator();
                if ui.button("Import WAV…").on_hover_text("Where the song is, in an audio track").clicked() {
                    self.import();
                }
                if ui.button("Export WAV…").on_hover_text("The whole song").clicked() {
                    self.export(ui.ctx());
                }
            });
            ui.menu_button("Add", |ui| {
                for spec in CATALOG.iter().filter(|s| s.kind != "output") {
                    if ui.button(spec.title).on_hover_text(spec.about).clicked() {
                        self.add(spec.kind);
                    }
                }
            });
            for (name, this, key) in [("Mixer", true, "F5"), ("Rack", false, "F6")] {
                if ui.add(Button::new(name).selected(self.mixing == this)).on_hover_text(key).clicked() {
                    self.mixing = this;
                }
            }
            if ui.add(Button::new("Sequencer").selected(self.arranging)).on_hover_text("F7").clicked() {
                self.arranging = !self.arranging;
            }
            if ui.add(Button::new("Keys").selected(self.piano.open)).on_hover_text("Play in the chosen track (F4)").clicked() {
                self.piano.toggle(&mut self.audio.controller);
            }
            ui.separator();
            let playing = self.audio.controller.playing();
            if ui.add(Button::new(if playing { "Stop" } else { "Play" }).min_size(vec2(68.0, 0.0)).selected(playing)).on_hover_text("Space").clicked() {
                self.toggle_play();
            }
            if !playing && ui.button("To start").clicked() {
                self.audio.controller.stop();
            }
            let recording = self.audio.controller.recording();
            let record = Button::new(RichText::new("Record").color(if recording { PIT } else { INK })).fill(if recording { Color32::from_rgb(240, 60, 50) } else { Color32::from_rgb(92, 36, 34) });
            if ui.add(record).on_hover_text("In the audio tracks with their R on (Ctrl Enter)").clicked() {
                self.toggle_record();
            }
            let looping = self.project().looping.on;
            if ui.add(Button::new("Loop").selected(looping)).on_hover_text("L").clicked() {
                self.toggle_loop();
            }
            let click = self.audio.controller.click;
            if ui.add(Button::new("Click").selected(click)).on_hover_text("C").clicked() {
                self.audio.controller.set_click(!click);
            }
            ui.checkbox(&mut self.count_in, "Count-in").on_hover_text("A bar of click before recording");
            let step = self.audio.controller.step() as u32;
            ui.label(RichText::new(format!("{:>3}.{}.{}", step / 16 + 1, step / 4 % 4 + 1, step % 4 + 1)).monospace().color(LIT));
            let mut tempo = self.project().tempo;
            if ui.add(DragValue::new(&mut tempo).range(30.0..=300.0).speed(0.25).max_decimals(1).suffix(" bpm")).changed() {
                let _ = self.document.drag("Tempo", &[Op::Tempo { bpm: tempo }]);
            }
            ui.separator();
            let undo = self.document.undo_label().map(|l| format!("Undo: {l}"));
            if ui.add_enabled(undo.is_some(), Button::new("Undo")).on_hover_text(undo.unwrap_or_default()).clicked() {
                self.document.undo();
            }
            let redo = self.document.redo_label().map(|l| format!("Redo: {l}"));
            if ui.add_enabled(redo.is_some(), Button::new("Redo")).on_hover_text(redo.unwrap_or_default()).clicked() {
                self.document.redo();
            }
            if !self.mixing && ui.add(Button::new("Cables").selected(self.rack.back)).on_hover_text("Turn the rack around (Tab)").clicked() {
                self.rack.back = !self.rack.back;
            }
            ui.separator();
            let (rect, _) = ui.allocate_exact_size(vec2(120.0, 10.0), Sense::hover());
            meter(ui, rect, self.audio.controller.level(OUT));
            let name = self.path.as_ref().and_then(|p| p.file_stem()).map_or("untitled".into(), |n| n.to_string_lossy());
            ui.label(RichText::new(format!("{name}{}", if self.document.dirty { " •" } else { "" })).color(DIM));
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.shortcuts(ui);
        self.chat.attend(&mut self.document);
        if let Some(Ok(result)) = self.export.as_ref().map(|e| e.try_recv()) {
            self.notice = Some(result.map_or_else(|e| format!("Not exported: {e}"), |()| "Exported".into()));
            self.export = None;
        }
        if self.audio.lost.swap(false, Relaxed) {
            let (playing, step, click) = (self.audio.controller.playing(), self.audio.controller.step(), self.audio.controller.click);
            // what was being recorded is not lost with the device
            if self.audio.controller.recording() {
                self.audio.controller.punch_out();
            }
            self.piano.silence(&mut self.audio.controller);
            let cut = self.audio.controller.cut();
            self.audio = audio::start(self.document.project(), self.document.takes());
            self.audio.controller.seek(step);
            self.audio.controller.set_click(click);
            if playing && cut.is_none() {
                self.audio.controller.play();
            }
            self.notice = self.audio.problem.clone();
            if let Some(recorded) = cut {
                self.keep(&recorded);
            }
        }
        if let Some(recorded) = self.audio.controller.recorded() {
            self.keep(&recorded);
        }
        let wanted = self.project().modules.iter().any(|m| m.kind == "audio" && (on(self.project(), &m.id, "rec") || on(self.project(), &m.id, "monitor")));
        if let Err(e) = self.audio.listen(wanted) {
            self.notice = Some(e);
        }

        Panel::top("bar").frame(Frame::side_top_panel(ui.style()).inner_margin(8)).show(ui, |ui| self.bar(ui));
        Panel::right("chat").default_size(320.0).min_size(240.0).show(ui, |ui| self.chat.show(ui, &self.document));
        // always there, so that nothing moves when there is something to tell
        Panel::bottom("notice").exact_size(20.0).resizable(false).frame(Frame::new().fill(PIT).inner_margin(Margin::symmetric(8, 2))).show(ui, |ui| {
            let notice = self.notice.as_deref().unwrap_or_default();
            ui.add(Label::new(RichText::new(notice).color(LIT).size(12.0)).truncate());
        });
        let mut actions = Vec::new();
        let dark = Frame::new().fill(Color32::from_rgb(18, 18, 20));
        if self.arranging {
            let tall = ui.available_height();
            let ask = Panel::bottom("sequencer")
                .default_size(250.0)
                .size_range(120.0..=(tall - 160.0).max(140.0))
                .resizable(true)
                .frame(Frame::new().fill(Color32::from_rgb(34, 35, 39)).inner_margin(6))
                .show(ui, |ui| self.sequencer.show(ui, self.document.project(), self.document.takes(), &self.audio.controller, &mut actions))
                .inner;
            if let Some(Ask::Seek(step)) = ask {
                self.audio.controller.seek(step);
            }
        }
        if self.piano.open {
            Panel::bottom("piano").exact_size(piano::TALL).resizable(false).frame(Frame::new().fill(Color32::from_rgb(26, 27, 30)).inner_margin(6)).show(ui, |ui| {
                self.piano.show(ui, self.sequencer.track(self.document.project()), &mut self.audio.controller);
            });
        }
        let middle = CentralPanel::default().frame(dark).show(ui, |ui| {
            if self.mixing { self.desk.show(ui, self.document.project(), &self.audio.controller) } else { self.rack.show(ui, self.document.project(), self.document.takes(), &self.audio.controller) }
        });
        actions.extend(middle.inner);
        for action in actions {
            match action {
                Action::Edit(label, ops) => self.edit(&label, &ops),
                Action::Drag(label, ops) => {
                    if let Err(e) = self.document.drag(&label, &ops) {
                        self.notice = Some(e);
                    }
                }
                Action::Sample(id, path) => self.sample(&id, path),
                Action::Preview(id, pitch) => self.audio.controller.preview(&id, pitch),
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.document.seal();
        }
        self.audio.controller.sync(self.document.project(), self.document.takes());

        if ui.input(|i| i.viewport().close_requested()) && !self.can_leave() {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
        }
        // the meters and the position move by themselves
        let pace = if self.audio.controller.playing() { 16 } else { 100 };
        ui.ctx().request_repaint_after(Duration::from_millis(pace));
    }
}

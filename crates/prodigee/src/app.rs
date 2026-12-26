use crate::audio::{self, Audio};
use crate::chat::Chat;
use crate::rack::{Action, Rack};
use crate::widgets::*;
use eframe::egui::*;
use prodigee_ai::Assistant;
use prodigee_core::catalog::CATALOG;
use prodigee_core::document::Document;
use prodigee_core::ops::Op;
use prodigee_core::project::{OUT, Project};
use prodigee_core::{analysis, wav};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

pub struct App {
    document: Document,
    path: Option<PathBuf>,
    audio: Audio,
    rack: Rack,
    chat: Chat,
    /// The last thing worth telling, at the top.
    notice: Option<String>,
    export: Option<Receiver<Result<(), String>>>,
}

/// Writes the song and the two seconds and a half that its echoes last.
pub fn export(project: &Project, path: &Path, bars: f32) -> Result<(), String> {
    let render = analysis::render(project, 48000.0, bars, 2.5, &[OUT]);
    let [l, r] = &render.tracks[OUT];
    let mut data = Vec::new();
    wav::write(&mut data, 48000, l, r).and_then(|()| std::fs::write(path, data)).map_err(|e| format!("{}: {e}", path.display()))
}

impl App {
    pub fn new(ctx: &Context, project: Project, path: Option<PathBuf>) -> Self {
        Self::with(ctx, project, path, Chat::new(ctx))
    }

    pub fn with_assistant(ctx: &Context, project: Project, assistant: Assistant) -> Self {
        Self::with(ctx, project, None, Chat::with(assistant))
    }

    fn with(ctx: &Context, project: Project, path: Option<PathBuf>, chat: Chat) -> Self {
        ctx.set_theme(Theme::Dark);
        ctx.style_mut_of(Theme::Dark, |style| {
            style.visuals.panel_fill = Color32::from_rgb(30, 31, 34);
            style.visuals.selection.bg_fill = shade(LIT, 0.55);
        });
        let audio = audio::start(&project);
        App { notice: audio.problem.clone(), audio, document: Document::new(project), path, rack: Rack::default(), chat, export: None }
    }

    pub fn project(&self) -> &Project {
        self.document.project()
    }

    fn edit(&mut self, label: &str, ops: &[Op]) {
        if let Err(e) = self.document.edit(label, ops) {
            self.notice = Some(e);
        }
    }

    fn replace(&mut self, project: Project, path: Option<PathBuf>) {
        self.audio.controller.play(false);
        self.document = Document::new(project);
        self.rack.grids = Default::default();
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
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| Project::from_json(&text)) {
            Ok(project) => self.replace(project, Some(path)),
            Err(e) => self.notice = Some(format!("{}: {e}", path.display())),
        }
    }

    fn save(&mut self, ask: bool) {
        let known = self.path.clone().filter(|_| !ask);
        let Some(path) = known.or_else(|| rfd::FileDialog::new().add_filter("prodigee", &["prodigee"]).set_file_name("song.prodigee").save_file()) else { return };
        // to one side first, so that a failure does not leave half a file
        let aside = path.with_extension("prodigee.tmp");
        match std::fs::write(&aside, self.project().to_json()).and_then(|()| std::fs::rename(&aside, &path)) {
            Ok(()) => {
                self.notice = Some(format!("Saved in {}", path.display()));
                self.path = Some(path);
                self.document.dirty = false;
            }
            Err(e) => self.notice = Some(format!("Not saved: {}: {e}", path.display())),
        }
    }

    fn export(&mut self, bars: f32, ctx: &Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).set_file_name("song.wav").save_file() else { return };
        let (sender, receiver) = channel();
        let (project, ctx) = (self.project().clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = sender.send(export(&project, &path, bars));
            ctx.request_repaint();
        });
        self.export = Some(receiver);
        self.notice = Some("Exporting…".into());
    }

    fn toggle_play(&mut self) {
        let playing = self.audio.controller.playing();
        self.audio.controller.play(!playing);
    }

    fn shortcuts(&mut self, ui: &Ui) {
        let ctx = ui.ctx();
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
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding = vec2(9.0, 5.0);
            ui.menu_button("File", |ui| {
                if ui.button("New").clicked() && self.can_leave() {
                    let mut project = Project::default();
                    let ops = project.ops_to_add("mixer");
                    project.apply(&ops).expect("an empty project takes a mixer");
                    project.modules.reverse();
                    self.replace(project, None);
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
                ui.menu_button("Export WAV", |ui| {
                    for bars in [4, 8, 16, 32, 64] {
                        if ui.button(format!("{bars} bars")).clicked() {
                            self.export(bars as f32, ui.ctx());
                        }
                    }
                });
            });
            ui.menu_button("Add", |ui| {
                for spec in CATALOG.iter().filter(|s| s.kind != "output") {
                    if ui.button(spec.title).on_hover_text(spec.about).clicked() {
                        let mut ops = self.project().ops_to_add(spec.kind);
                        // above the output, which likes to be the last one
                        if let Some(Op::Add { id, .. }) = ops.first() {
                            let last = self.project().modules.iter().position(|m| m.id == OUT).unwrap_or(0);
                            ops.push(Op::Move { id: id.clone(), index: last });
                        }
                        self.edit(&format!("Add {}", spec.title), &ops);
                    }
                }
            });
            ui.separator();
            let playing = self.audio.controller.playing();
            if ui.add(Button::new(if playing { "Stop" } else { "Play" }).min_size(vec2(68.0, 0.0)).selected(playing)).on_hover_text("Space").clicked() {
                self.toggle_play();
            }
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
            if ui.add(Button::new("Cables").selected(self.rack.back)).on_hover_text("Turn the rack around (Tab)").clicked() {
                self.rack.back = !self.rack.back;
            }
            ui.separator();
            let (rect, _) = ui.allocate_exact_size(vec2(120.0, 10.0), Sense::hover());
            meter(ui, rect, self.audio.controller.level(OUT));
            let name = self.path.as_ref().and_then(|p| p.file_stem()).map_or("untitled".into(), |n| n.to_string_lossy());
            ui.label(RichText::new(format!("{name}{}", if self.document.dirty { " •" } else { "" })).color(DIM));
            if let Some(notice) = &self.notice {
                ui.add(Label::new(RichText::new(notice).color(LIT)).truncate()).on_hover_text(notice);
            }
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
            let playing = self.audio.controller.playing();
            self.audio = audio::start(self.document.project());
            self.audio.controller.play(playing);
            self.notice = self.audio.problem.clone();
        }

        Panel::top("bar").frame(Frame::side_top_panel(ui.style()).inner_margin(8)).show(ui, |ui| self.bar(ui));
        Panel::right("chat").default_size(320.0).min_size(240.0).show(ui, |ui| self.chat.show(ui, &self.document));
        let actions = CentralPanel::default()
            .frame(Frame::new().fill(Color32::from_rgb(18, 18, 20)))
            .show(ui, |ui| self.rack.show(ui, self.document.project(), &self.audio.controller))
            .inner;
        for action in actions {
            match action {
                Action::Edit(label, ops) => self.edit(&label, &ops),
                Action::Drag(label, ops) => {
                    if let Err(e) = self.document.drag(&label, &ops) {
                        self.notice = Some(e);
                    }
                }
                Action::Preview(id, pitch) => self.audio.controller.preview(&id, pitch),
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.document.seal();
        }
        self.audio.controller.sync(self.document.project());

        if ui.input(|i| i.viewport().close_requested()) && !self.can_leave() {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
        }
        // the meters and the position move by themselves
        let pace = if self.audio.controller.playing() { 16 } else { 100 };
        ui.ctx().request_repaint_after(Duration::from_millis(pace));
    }
}

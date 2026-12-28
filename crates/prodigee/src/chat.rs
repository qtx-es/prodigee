use crate::look::{self, Icon};
use crate::widgets::*;
use eframe::egui::*;
use prodigee_ai::{Assistant, Event};
use prodigee_core::document::Document;

enum Line {
    Person(String),
    Claude(String),
    Edit(String),
    Error(String),
}

pub struct Chat {
    assistant: Assistant,
    lines: Vec<Line>,
    draft: String,
    /// What it is doing, while the turn lasts.
    working: Option<String>,
}

const IDEAS: [&str; 3] = ["Make the bass dirtier and vary it at the end", "Add an arpeggio on top of the chords", "Listen to the mix and fix what is wrong"];

impl Chat {
    pub fn new(ctx: &Context) -> Self {
        let ctx = ctx.clone();
        Self::with(Assistant::new(move || ctx.request_repaint()))
    }

    pub fn with(assistant: Assistant) -> Self {
        Chat { assistant, lines: Vec::new(), draft: String::new(), working: None }
    }

    /// Does what the assistant asks for. To be called on every frame.
    pub fn attend(&mut self, document: &mut Document) {
        while let Ok(event) = self.assistant.events.try_recv() {
            self.one(event, document);
        }
    }

    /// What another program asks for, which is seen here too.
    pub fn from_outside(&mut self, event: Event, document: &mut Document) {
        if !matches!(event, Event::Working(_)) {
            self.one(event, document);
        }
    }

    fn one(&mut self, event: Event, document: &mut Document) {
        match event {
            Event::Text(text) => match self.lines.last_mut() {
                Some(Line::Claude(last)) => last.push_str(&text),
                _ => self.lines.push(Line::Claude(text)),
            },
            Event::Working(what) => self.working = Some(what.into()),
            Event::Edit { summary, ops, reply } => {
                let result = document.edit(&summary, &ops);
                if result.is_ok() {
                    self.lines.push(Line::Edit(summary));
                }
                let _ = reply.send(result);
            }
            Event::Take { take, reply } => {
                let _ = reply.send(document.add_take(take));
            }
            Event::Snapshot(reply) => {
                let _ = reply.send((document.project().clone(), document.takes().clone()));
            }
            Event::Error(text) => self.lines.push(Line::Error(text)),
            Event::Done => self.working = None,
        }
    }

    fn send(&mut self, text: String, document: &Document) {
        self.assistant.ask(&text, document.project());
        self.lines.push(Line::Person(text));
        self.working = Some("Thinking".into());
    }

    pub fn show(&mut self, ui: &mut Ui, document: &Document) {
        ui.add_space(4.0);
        ui.label(RichText::new("Claude").font(look::strong(14.0)).color(INK));
        ui.add_space(4.0);
        Panel::bottom("draft").show_separator_line(false).show(ui, |ui| {
            ui.add_space(4.0);
            let hint = "Ask for a sound, a pattern, a change…";
            let enter = ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
            let edit = TextEdit::multiline(&mut self.draft).id_salt("message").hint_text(hint).desired_rows(3).margin(Margin::symmetric(10, 8)).desired_width(f32::INFINITY).return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
            let r = ui.add(edit);
            ui.horizontal(|ui| {
                if let Some(what) = &self.working {
                    ui.spinner();
                    ui.label(format!("{what}…"));
                    if ui.button("Cancel").clicked() {
                        self.assistant.cancel();
                    }
                } else {
                    let ready = !self.draft.trim().is_empty();
                    let sent = look::button(ui, Icon::Send, "Send", true, ready.then_some(look::Tint { fill: LIT, ink: PIT }), ready).clicked();
                    ui.label(RichText::new("Enter sends, Shift+Enter: new line").color(look::FAINT).size(10.5));
                    if ready && (sent || (enter && r.has_focus())) {
                        let text = std::mem::take(&mut self.draft).trim().to_string();
                        self.send(text, document);
                    }
                }
            });
            ui.add_space(4.0);
        });
        ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            if self.lines.is_empty() {
                ui.label(RichText::new("It sees the rack, moves the same knobs as you, arranges the song and measures the mix. Everything it does can be undone.").color(DIM));
                ui.add_space(8.0);
                for idea in IDEAS {
                    if ui.add(Button::new(idea).wrap().min_size(vec2(ui.available_width(), 32.0))).clicked() {
                        self.send(idea.into(), document);
                    }
                }
            }
            for line in &self.lines {
                ui.add_space(4.0);
                match line {
                    Line::Person(text) => {
                        Frame::new().fill(look::RAISED).corner_radius(8).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(text).color(INK));
                        });
                    }
                    Line::Claude(text) => {
                        ui.add(Label::new(RichText::new(text).color(INK)).wrap());
                    }
                    Line::Edit(text) => {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("»").color(LIT));
                            ui.label(RichText::new(text).color(DIM));
                        });
                    }
                    Line::Error(text) => {
                        ui.label(RichText::new(text).color(Color32::from_rgb(240, 120, 100)));
                    }
                }
            }
        });
    }
}

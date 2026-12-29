//! Where a person reads some sentences, and the Singer gets their voice. All of
//! it stays in this computer: the recordings too, so that it can go on another
//! day, until they are erased here.

use crate::hue;
use crate::audio::{Booth, Choice};
use crate::look;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::lyrics::Tongue;
use prodigee_core::{own, voice, wav};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};

type Verdict = Result<(), &'static str>;

struct Read {
    sound: Arc<Vec<f32>>,
    sr: f64,
    /// None while it is looked at.
    verdict: Option<Verdict>,
}

#[derive(Default)]
pub struct Studio {
    open: bool,
    english: bool,
    at: usize,
    reads: [Vec<Option<Read>>; 2],
    booth: Option<Booth>,
    /// What is being read now.
    rolling: Option<Vec<f32>>,
    level: f32,
    checking: Vec<(usize, usize, Receiver<Verdict>)>,
    making: Option<(usize, Receiver<Result<(), String>>)>,
    done: Arc<AtomicU32>,
    says: Option<String>,
    /// The voice was made since it was opened.
    ready: [bool; 2],
    sure: bool,
}

const WIDE: f32 = 600.0;

/// A sentence does not last more than this, in seconds.
const MOST: f64 = 20.0;

fn folder(k: usize) -> Option<PathBuf> {
    Some(voice::folder()?.join(voice::MINE[k]))
}

fn tongue(k: usize) -> Tongue {
    [Tongue::Spanish, Tongue::English][k]
}

impl Studio {
    pub fn open(&mut self) {
        self.open = true;
        self.sure = false;
        self.says = None;
        for k in 0..2 {
            if self.reads[k].is_empty() {
                // what was read another day
                self.reads[k] = (0..own::lines(tongue(k)).len()).map(|i| {
                    let take = wav::read(&std::fs::read(folder(k)?.join(format!("{:02}.wav", i + 1))).ok()?).ok()?;
                    Some(Read { sound: Arc::new(take.left.to_vec()), sr: take.sr as f64, verdict: Some(Ok(())) })
                }).collect();
            }
        }
        self.at = self.next(self.english as usize, 0);
    }

    /// The first one that is not read, from one on.
    fn next(&self, k: usize, from: usize) -> usize {
        let n = self.reads[k].len();
        (0..n).map(|i| (from + i) % n).find(|i| self.reads[k][*i].is_none()).unwrap_or(from.min(n.saturating_sub(1)))
    }

    pub fn rolling(&self) -> bool {
        self.rolling.is_some()
    }

    /// The space bar is for reading while this is open: before anybody else sees it.
    pub fn keys(&mut self, ctx: &Context) {
        if self.open && self.making.is_none() && !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space)) {
            self.press();
        }
    }

    fn press(&mut self) {
        match self.rolling.take() {
            Some(sound) => {
                let sr = self.booth.as_ref().map_or(48000.0, |b| b.sr);
                self.take(sound, sr);
            }
            None => {
                self.says = None;
                // what was heard before is of no use
                if let Some(booth) = &mut self.booth {
                    while booth.sound.pop().is_ok() {}
                }
                self.rolling = Some(Vec::new());
            }
        }
    }

    /// The sentence that was asked for, as it was read.
    pub fn take(&mut self, sound: Vec<f32>, sr: f64) {
        let (k, at) = (self.english as usize, self.at);
        if at >= self.reads[k].len() {
            return;
        }
        let sound = Arc::new(sound);
        let (send, verdict) = channel();
        let heard = sound.clone();
        std::thread::spawn(move || send.send(own::check(&heard, sr, at, tongue(k))));
        self.checking.push((k, at, verdict));
        self.reads[k][at] = Some(Read { sound, sr, verdict: None });
        self.at = self.next(k, at);
    }

    fn look(&mut self, ctx: &Context, choice: &Choice) {
        if self.rolling.is_some() && self.booth.is_none() {
            match Booth::open(choice) {
                Ok(booth) => self.booth = Some(booth),
                Err(e) => {
                    self.rolling = None;
                    self.says = Some(format!("Nothing to record from: {e}"));
                }
            }
        }
        if let Some(booth) = &mut self.booth {
            let mut level = 0f32;
            while let Ok(x) = booth.sound.pop() {
                level = level.max(x.abs());
                if let Some(sound) = &mut self.rolling {
                    sound.push(x);
                }
            }
            self.level = level.max(self.level * 0.85);
            let long = self.rolling.as_ref().is_some_and(|s| s.len() as f64 > MOST * booth.sr);
            if booth.lost.load(Relaxed) {
                (self.booth, self.rolling) = (None, None);
                self.says = Some("The input is gone: that sentence was not kept".into());
            } else if long {
                self.press();
            }
            ctx.request_repaint();
        }
        let mut bad = None;
        let reads = &mut self.reads;
        self.checking.retain(|(k, at, verdict)| {
            let Ok(verdict) = verdict.try_recv() else { return true };
            if verdict.is_err() {
                bad = Some((*k, *at));
            }
            if let Some(read) = &mut reads[*k][*at] {
                read.verdict = Some(verdict);
                if let (Ok(()), Some(folder)) = (verdict, folder(*k)) {
                    let mut data = Vec::new();
                    let kept = wav::write(&mut data, read.sr as u32, &read.sound, &read.sound, wav::Format::Bits24).and_then(|_| std::fs::create_dir_all(&folder)).and_then(|_| std::fs::write(folder.join(format!("{:02}.wav", at + 1)), data));
                    if let Err(e) = kept {
                        self.says = Some(format!("This sentence is only here until you close: {e}"));
                    }
                }
            }
            false
        });
        // back to the one that was not good, if nobody is reading
        if let Some((k, at)) = bad
            && self.rolling.is_none()
            && k == self.english as usize
        {
            self.at = at;
        }
        if let Some((k, made)) = &self.making
            && let Ok(made) = made.try_recv()
        {
            self.ready[*k] = made.is_ok();
            self.says = Some(made.map_or_else(|e| format!("Not made: {e}"), |_| format!("Done. It is the voice “{}” of the Singer", voice::NAMES[voice::FILES.len() + *k])));
            self.making = None;
        }
        if self.making.is_some() || !self.checking.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn good(&self, k: usize) -> usize {
        self.reads[k].iter().flatten().filter(|r| r.verdict == Some(Ok(()))).count()
    }

    fn make(&mut self) {
        let k = self.english as usize;
        let lines = own::lines(tongue(k));
        let read: Vec<(String, Arc<Vec<f32>>, f64)> = self.reads[k].iter().zip(lines).filter_map(|(r, l)| r.as_ref().filter(|r| r.verdict == Some(Ok(()))).map(|r| (l.to_string(), r.sound.clone(), r.sr))).collect();
        let (send, made) = channel();
        self.done.store(0f32.to_bits(), Relaxed);
        let done = self.done.clone();
        self.says = None;
        std::thread::spawn(move || {
            let read: Vec<_> = read.into_iter().map(|(l, s, sr)| (l, s.to_vec(), sr)).collect();
            let bases: Vec<&voice::Voice> = (0..voice::FILES.len()).map(|v| v as f64).filter(|v| voice::tongue(*v) == tongue(k)).filter_map(voice::voice).collect();
            let made = own::make(&read, &bases, &|x| done.store((x as f32).to_bits(), Relaxed)).and_then(|(v, _)| voice::keep(v).map_err(|e| e.to_string()));
            let _ = send.send(made);
        });
        self.making = Some((k, made));
    }

    /// The recordings and the voice of this language.
    fn erase(&mut self) {
        let k = self.english as usize;
        let mut said = Ok(());
        if let Some(folder) = folder(k) {
            // only what this made
            for i in 0..self.reads[k].len() {
                said = said.and(gone(std::fs::remove_file(folder.join(format!("{:02}.wav", i + 1)))));
            }
            let _ = std::fs::remove_dir(&folder);
            said = said.and(gone(voice::forget(tongue(k))));
        }
        self.checking.retain(|c| c.0 != k);
        self.reads[k].iter_mut().for_each(|r| *r = None);
        (self.at, self.ready[k]) = (0, false);
        self.says = Some(said.map_or_else(|e| format!("Not all of it was erased: {e}"), |_| "The recordings and the voice are erased".into()));
    }

    /// The name of a voice, if a Singer with it is wanted.
    pub fn show(&mut self, ctx: &Context, choice: &Choice) -> Option<&'static str> {
        if !self.open {
            return None;
        }
        self.look(ctx, choice);
        let mut open = true;
        let mut wanted = None;
        look::window(ctx, "Your own voice", &mut open).show(ctx, |ui| {
            ui.set_width(WIDE);
            ui.spacing_mut().item_spacing.y = 8.0;
            let busy = self.rolling.is_some() || self.making.is_some();
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    if look::segments(ui, &mut self.english, &[("Español", false), ("English", true)]) {
                        self.at = self.next(self.english as usize, 0);
                        self.sure = false;
                    }
                });
                look::hint(ui, "Read as you speak, without hurry, in a quiet room and at a hand from the microphone. Nothing leaves this computer");
            });
            let k = self.english as usize;
            let lines = own::lines(tongue(k));
            let read = self.reads[k].get(self.at).and_then(|r| r.as_ref()).map(|r| r.verdict);
            let rolling = self.rolling.is_some();
            let edge = if rolling { hue::red() } else { hue::edge() };
            Frame::new().fill(hue::deep()).stroke(Stroke::new(1.0, edge)).corner_radius(10).inner_margin(20).show(ui, |ui| {
                ui.set_width(WIDE - 42.0);
                ui.horizontal(|ui| {
                    look::caption(ui, &format!("SENTENCE {} OF {}", self.at + 1, lines.len()));
                    let (says, color) = match read {
                        _ if rolling => ("reading", hue::red()),
                        Some(None) => ("listening to it…", hue::lit()),
                        Some(Some(Ok(()))) => ("read", hue::green()),
                        Some(Some(Err(_))) => ("again, please", hue::red()),
                        None => ("", hue::dim()),
                    };
                    ui.label(RichText::new(says).size(11.0).color(color));
                });
                ui.add_space(4.0);
                // the same height for all of them, so that nothing jumps
                ui.allocate_ui(vec2(ui.available_width(), 84.0), |ui| {
                    ui.set_min_height(84.0);
                    ui.label(RichText::new(lines[self.at]).size(23.0).line_height(Some(31.0)).color(if rolling { hue::lit() } else { hue::bright() }));
                });
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                meter(ui, r, if self.booth.is_some() { self.level } else { 0.0 });
            });
            ui.horizontal(|ui| {
                ui.add_enabled_ui(self.making.is_none(), |ui| {
                    let name = if rolling { "Stop (space)" } else { "Record (space)" };
                    let (fill, ink) = if rolling { (hue::red(), hue::bright()) } else { (hue::rgb(116, 40, 34), hue::bright()) };
                    if ui.add(Button::new(RichText::new(name).font(look::strong(13.0)).color(ink)).min_size(vec2(150.0, 34.0)).fill(fill)).clicked() {
                        self.press();
                    }
                });
                ui.add_enabled_ui(!busy, |ui| {
                    if ui.add_enabled(self.at > 0, Button::new("Before").min_size(vec2(0.0, 34.0))).clicked() {
                        self.at -= 1;
                    }
                    if ui.add_enabled(self.at + 1 < lines.len(), Button::new("After").min_size(vec2(0.0, 34.0))).clicked() {
                        self.at += 1;
                    }
                });
                let told = match (&self.says, read) {
                    (Some(says), _) => says.clone(),
                    _ if rolling => "Press again when the sentence is over".into(),
                    (_, Some(Some(Err(e)))) => e.into(),
                    (_, Some(Some(Ok(())))) => "Record it again if you want".into(),
                    _ => String::new(),
                };
                ui.add(Label::new(RichText::new(told).color(hue::lit())).wrap());
            });
            ui.add_space(4.0);
            // one mark for each: read, wrong, or not yet
            let good = self.good(k);
            let (r, response) = ui.allocate_exact_size(vec2(WIDE, 16.0), Sense::click());
            let wide = r.width() / lines.len() as f32;
            for i in 0..lines.len() {
                let cell = Rect::from_min_size(r.min + vec2(i as f32 * wide, 0.0), vec2(wide - 1.5, 16.0));
                let color = match self.reads[k].get(i).and_then(|r| r.as_ref()).map(|r| r.verdict) {
                    Some(Some(Ok(()))) => look::mix(hue::green(), hue::deep(), 0.3),
                    Some(Some(Err(_))) => look::mix(hue::red(), hue::deep(), 0.2),
                    Some(None) => look::mix(hue::lit(), hue::deep(), 0.4),
                    None => hue::hot(),
                };
                ui.painter().rect_filled(cell, 2.0, color);
                if i == self.at {
                    ui.painter().rect_stroke(cell.expand(1.0), 2.0, Stroke::new(1.5, hue::bright()), StrokeKind::Outside);
                }
            }
            if let Some(p) = response.interact_pointer_pos().filter(|_| response.clicked() && !busy) {
                self.at = (((p.x - r.left()) / wide) as usize).min(lines.len() - 1);
            }
            response.on_hover_text("Each mark is a sentence: click to go to it");
            look::hint(ui, if good < own::FEW { format!("{good} read. With {} there is a voice, with {} it is much better", own::FEW, own::ENOUGH) } else if good < own::ENOUGH { format!("{good} read: enough for a voice. With {} it is better", own::ENOUGH) } else { format!("{good} read: it has nearly all of the sounds") });
            ui.separator();
            ui.horizontal(|ui| {
                if self.making.is_some() {
                    ui.add(ProgressBar::new(f32::from_bits(self.done.load(Relaxed))).desired_width(WIDE - 120.0).fill(hue::lit()));
                    ui.label(RichText::new("Making it…").color(hue::dim()));
                    return;
                }
                if look::primary(ui, "Make the voice", good >= own::FEW && !busy && self.checking.is_empty()).clicked() {
                    self.make();
                }
                if self.ready[k] && ui.add(Button::new("Add a Singer with it").min_size(vec2(0.0, 32.0))).clicked() {
                    wanted = Some(voice::NAMES[voice::FILES.len() + k]);
                }
                let some = self.reads[k].iter().any(|r| r.is_some()) || voice::voice((voice::FILES.len() + k) as f64).is_some();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add_enabled_ui(some && !busy, |ui| {
                    if self.sure {
                        if ui.button("No").clicked() {
                            self.sure = false;
                        }
                        if ui.button(RichText::new("Yes, erase what I read and the voice").color(hue::red())).clicked() {
                            self.sure = false;
                            self.erase();
                        }
                    } else if ui.button("Erase…").clicked() {
                        self.sure = true;
                    }
                }));
            });
        });
        if !open {
            // the microphone is let go
            (self.open, self.booth, self.rolling) = (false, None, None);
        }
        wanted
    }
}

/// What was not there is erased too.
fn gone(r: std::io::Result<()>) -> std::io::Result<()> {
    r.or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
}

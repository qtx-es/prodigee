//! What is written out: which part, in which kind of file and how loud.

use crate::hue;
use crate::app::whole;
use crate::look;
use crate::widgets::*;
use eframe::egui::*;
use prodigee_core::analysis::{self, measure};
use prodigee_core::project::{OUT, Project};
use prodigee_core::take::Takes;
use prodigee_core::{flac, wav};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Wav(wav::Format),
    /// With 24 bits, or 16.
    Flac(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    /// As it comes out of the desk.
    Same,
    /// Its highest peak, in dB.
    Peak(f64),
    /// In LUFS, or as near as its peaks allow.
    Loud(f64),
}

/// Peaks are left under this when it is turned up, in dB.
const TOP: f64 = -1.0;

const LEVELS: [(&str, Level, &str); 5] = [
    ("As it is", Level::Same, "As it comes out of the desk"),
    ("Peak −1 dB", Level::Peak(TOP), "As loud as it can be without touching how it sounds"),
    ("−14 LUFS", Level::Loud(-14.0), "What the music services play at"),
    ("−16 LUFS", Level::Loud(-16.0), "For podcasts"),
    ("−23 LUFS", Level::Loud(-23.0), "For television"),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choices {
    /// In steps; without it, all of the song.
    pub part: Option<(f32, f32)>,
    pub kind: Kind,
    pub sr: u32,
    pub level: Level,
    /// Seconds more, for the echoes.
    pub tail: f32,
}

impl Default for Choices {
    fn default() -> Self {
        Choices { part: None, kind: Kind::Wav(wav::Format::Bits24), sr: 48000, level: Level::Same, tail: 2.5 }
    }
}

impl Choices {
    pub fn ending(&self) -> &'static str {
        if matches!(self.kind, Kind::Flac(_)) { "flac" } else { "wav" }
    }

    /// How much room it takes, more or less.
    fn size(&self, seconds: f64, files: usize) -> String {
        let (bytes, packed) = match self.kind {
            Kind::Wav(wav::Format::Bits16) => (2.0, 1.0),
            Kind::Wav(wav::Format::Bits24) => (3.0, 1.0),
            Kind::Wav(wav::Format::Float) => (4.0, 1.0),
            Kind::Flac(deep) => (if deep { 3.0 } else { 2.0 }, 0.6),
        };
        let mega = (seconds + self.tail as f64 * files as f64) * self.sr as f64 * 2.0 * bytes * packed / 1e6;
        if mega < 1000.0 { format!("about {:.0} MB", mega.max(1.0)) } else { format!("about {:.1} GB", mega / 1000.0) }
    }

    fn write(&self, [l, r]: &[Vec<f64>; 2], path: &Path) -> Result<(), String> {
        let data = match self.kind {
            Kind::Flac(deep) => flac::write(self.sr, l, r, deep),
            Kind::Wav(format) => {
                let mut data = Vec::new();
                wav::write(&mut data, self.sr, l, r, format).map_err(|e| e.to_string())?;
                data
            }
        };
        std::fs::write(path, data).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn steps(&self, project: &Project) -> Result<(f32, f32), String> {
        let (from, to) = self.part.unwrap_or((0.0, project.end()));
        if project.end() <= 0.0 || to <= from { Err("the song is empty".into()) } else { Ok((from, to - from)) }
    }
}

/// The mix in one file. Says how loud it is.
pub fn mix(project: &Project, takes: &Takes, path: &Path, how: &Choices) -> Result<String, String> {
    let (from, steps) = how.steps(project)?;
    prodigee_voice::choir::all(project, &|_| true)?;
    let before = prodigee_plugins::lost();
    let mut render = analysis::render(project, takes, how.sr as f64, from, steps, how.tail, &[OUT]);
    let mut track = render.tracks.remove(OUT).ok_or("nothing sounds")?;
    let was = measure(&track, how.sr as f64);
    let gain = if was.peak_db < -90.0 { 0.0 } else {
        match how.level {
            Level::Same => 0.0,
            Level::Peak(db) => db - was.peak_db,
            Level::Loud(lufs) => (lufs - was.loudness_lufs).min((TOP - was.peak_db).max(0.0)),
        }
    };
    if gain != 0.0 {
        let k = 10f64.powf(gain / 20.0);
        track.iter_mut().flatten().for_each(|x| *x *= k);
    }
    how.write(&track, path)?;
    whole(before)?;
    let loud = was.loudness_lufs + gain;
    let short = if let Level::Loud(lufs) = how.level && loud < lufs - 0.15 { format!(". Its peaks do not let it be at {lufs:.0}: turn up the limiter of the master for that") } else { String::new() };
    Ok(format!("Exported: {loud:.1} LUFS, peak {:.1} dB{short}", was.peak_db + gain))
}

/// Each channel of the desk in its own file, to mix them in another place: all
/// start at the same time, and as loud as they are in the desk.
pub fn stems(project: &Project, takes: &Takes, folder: &Path, how: &Choices) -> Result<String, String> {
    let channels: Vec<&str> = project.modules.iter().filter(|m| m.kind == "channel").map(|m| m.id.as_str()).collect();
    if channels.is_empty() {
        return Err("the desk has no channels".into());
    }
    let (from, steps) = how.steps(project)?;
    prodigee_voice::choir::all(project, &|_| true)?;
    let before = prodigee_plugins::lost();
    let render = analysis::render(project, takes, how.sr as f64, from, steps, how.tail, &channels);
    render.tracks.iter().try_for_each(|(id, track)| how.write(track, &folder.join(format!("{id}.{}", how.ending()))))?;
    whole(before)?;
    Ok(format!("Exported: {} channels in {}", render.tracks.len(), folder.display()))
}

/// The window where all of that is chosen.
#[derive(Default)]
pub struct Exporter {
    pub open: bool,
    looped: bool,
    stems: bool,
    how: Choices,
}

impl Exporter {
    /// Returns what to export, and if it is each channel, when it is asked for.
    pub fn show(&mut self, ctx: &Context, project: &Project, busy: bool) -> Option<(Choices, bool)> {
        let (mut open, mut asked) = (self.open, None);
        look::window(ctx, "Export", &mut open).show(ctx, |ui| {
            ui.set_width(470.0);
            let part = project.looping;
            let clock = project.time();
            let long = |from: f32, to: f32| (clock.seconds(to as f64) - clock.seconds(from as f64)).max(0.0);
            let end = project.end();
            let clocked = |s: f64| format!("{}:{:02}", s as u64 / 60, s as u64 % 60);
            let row = |ui: &mut Ui, name: &str, add: &mut dyn FnMut(&mut Ui)| {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(64.0, 28.0), Sense::hover());
                    text(ui, r.left_center(), Align2::LEFT_CENTER, name, 12.0, hue::dim());
                    ui.vertical(add);
                });
                ui.add_space(6.0);
            };
            row(ui, "What", &mut |ui| {
                look::segments(ui, &mut self.stems, &[("The mix", false), ("Each channel", true)]);
                if self.stems {
                    look::hint(ui, "A file for each channel of the desk, to mix them in another place");
                }
            });
            row(ui, "Part", &mut |ui| {
                let (whole, looped) = (format!("The whole song  {}", clocked(long(0.0, end))), format!("The loop  {}", clocked(long(part.start, part.end))));
                look::segments(ui, &mut self.looped, &[(whole.as_str(), false), (looped.as_str(), true)]);
            });
            row(ui, "File", &mut |ui| {
                ui.horizontal(|ui| {
                    let mut packed = matches!(self.how.kind, Kind::Flac(_));
                    if look::segments(ui, &mut packed, &[("WAV", false), ("FLAC", true)]) {
                        self.how.kind = match self.how.kind {
                            Kind::Wav(format) => Kind::Flac(format != wav::Format::Bits16),
                            Kind::Flac(deep) => Kind::Wav(if deep { wav::Format::Bits24 } else { wav::Format::Bits16 }),
                        };
                    }
                    let kinds: &[(&str, Kind)] = if packed { &[("16 bits", Kind::Flac(false)), ("24 bits", Kind::Flac(true))] } else { &[("16 bits", Kind::Wav(wav::Format::Bits16)), ("24 bits", Kind::Wav(wav::Format::Bits24)), ("32 float", Kind::Wav(wav::Format::Float))] };
                    look::segments(ui, &mut self.how.kind, kinds);
                });
                look::hint(ui, match self.how.kind {
                    Kind::Flac(_) => "The same sound as a WAV, in some half of the space",
                    Kind::Wav(wav::Format::Float) => "To go on in another program: it cannot clip",
                    Kind::Wav(wav::Format::Bits16) => "What a CD has",
                    _ => "What the studios and the shops of music ask for",
                });
            });
            row(ui, "Rate", &mut |ui| {
                ui.horizontal(|ui| {
                    look::segments(ui, &mut self.how.sr, &[("44.1", 44100), ("48", 48000), ("88.2", 88200), ("96", 96000)]);
                    ui.label(RichText::new("kHz").color(hue::dim()));
                });
            });
            row(ui, "Level", &mut |ui| {
                if self.stems {
                    look::hint(ui, "Each channel is as loud as in the desk");
                    return;
                }
                look::segments(ui, &mut self.how.level, &LEVELS.map(|(name, level, _)| (name, level)));
                look::hint(ui, LEVELS.iter().find(|l| l.1 == self.how.level).map_or("", |l| l.2));
            });
            row(ui, "Echoes", &mut |ui| {
                ui.horizontal(|ui| {
                    called(ui.add(DragValue::new(&mut self.how.tail).range(0.0..=30.0).speed(0.05).fixed_decimals(1).suffix(" s")), "Seconds after the end");
                    look::hint(ui, "more after the end. With 0, a loop has no gap");
                });
            });
            // some of the recorded instruments are free, but ask for it
            let credits = prodigee_core::library::credits(project);
            if !credits.is_empty() {
                Frame::new().fill(hue::glow().gamma_multiply(0.5)).corner_radius(6).inner_margin(10).show(ui, |ui| {
                    ui.set_width(450.0);
                    look::hint(ui, format!("If you publish it, say: with samples of {}", credits.join(" and ")));
                });
            }
            ui.separator();
            ui.horizontal(|ui| {
                let (from, to) = if self.looped { (part.start, part.end) } else { (0.0, end) };
                let files = if self.stems { project.modules.iter().filter(|m| m.kind == "channel").count() } else { 1 };
                let name = if busy { "Exporting…" } else if self.stems { "Choose the folder…" } else { "Choose the file…" };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if look::primary(ui, name, !busy && to > from && files > 0).clicked() {
                        asked = Some((Choices { part: self.looped.then_some((part.start, part.end)), ..self.how }, self.stems));
                    }
                    let says = if to <= from { "The song is empty".into() } else { format!("{}, {}", if files == 1 { "1 file".into() } else { format!("{files} files") }, self.how.size(long(from, to) * files as f64, files)) };
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.label(RichText::new(says).color(hue::dim())));
                });
            });
        });
        self.open = open && asked.is_none();
        asked
    }
}

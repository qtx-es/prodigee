//! What is written out: which part, in which kind of file and how loud.

use crate::app::whole;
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

const KINDS: [(&str, Kind); 5] = [
    ("WAV 24 bits", Kind::Wav(wav::Format::Bits24)),
    ("WAV 16 bits", Kind::Wav(wav::Format::Bits16)),
    ("WAV 32 bits float", Kind::Wav(wav::Format::Float)),
    ("FLAC 24 bits", Kind::Flac(true)),
    ("FLAC 16 bits", Kind::Flac(false)),
];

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

const LEVELS: [(&str, Level); 5] = [
    ("As it is", Level::Same),
    ("Its peak at -1 dB", Level::Peak(TOP)),
    ("-14 LUFS, streaming", Level::Loud(-14.0)),
    ("-16 LUFS, podcasts", Level::Loud(-16.0)),
    ("-23 LUFS, television", Level::Loud(-23.0)),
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
        Choices { part: None, kind: KINDS[0].1, sr: 48000, level: Level::Same, tail: 2.5 }
    }
}

impl Choices {
    pub fn ending(&self) -> &'static str {
        if matches!(self.kind, Kind::Flac(_)) { "flac" } else { "wav" }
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
        Window::new("Export").default_pos(ctx.content_rect().center_top() + vec2(-190.0, 80.0)).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            Grid::new("export").num_columns(2).spacing(vec2(16.0, 8.0)).show(ui, |ui| {
                ui.label("What");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.stems, false, "The mix");
                    ui.selectable_value(&mut self.stems, true, "Each channel").on_hover_text("Each one in its file, to mix them in another place");
                });
                ui.end_row();
                ui.label("From");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.looped, false, "The whole song");
                    ui.selectable_value(&mut self.looped, true, "The loop").on_hover_text("What is between the two marks of the ruler");
                });
                ui.end_row();
                ui.label("File");
                let name = KINDS.iter().find(|k| k.1 == self.how.kind).map_or("", |k| k.0);
                ComboBox::from_id_salt("export kind").width(190.0).selected_text(name).show_ui(ui, |ui| {
                    for (name, kind) in KINDS {
                        ui.selectable_value(&mut self.how.kind, kind, name);
                    }
                });
                ui.end_row();
                ui.label("Rate");
                ui.horizontal(|ui| {
                    for sr in [44100, 48000, 88200, 96000] {
                        ui.selectable_value(&mut self.how.sr, sr, format!("{}", sr as f32 / 1000.0));
                    }
                    ui.label(RichText::new("kHz").color(DIM));
                });
                ui.end_row();
                ui.label("Level");
                let name = LEVELS.iter().find(|l| l.1 == self.how.level).map_or("", |l| l.0);
                ui.add_enabled_ui(!self.stems, |ui| {
                    ComboBox::from_id_salt("export level").width(190.0).selected_text(if self.stems { "As it is" } else { name }).show_ui(ui, |ui| {
                        for (name, level) in LEVELS {
                            ui.selectable_value(&mut self.how.level, level, name);
                        }
                    });
                });
                ui.end_row();
                ui.label("Echoes");
                called(ui.add(DragValue::new(&mut self.how.tail).range(0.0..=30.0).speed(0.05).fixed_decimals(1).suffix(" s")), "Seconds after the end").on_hover_text("Seconds more after the end. Without them a loop goes around without a gap");
                ui.end_row();
            });
            // some of the recorded instruments are free, but ask for it
            let credits = prodigee_core::library::credits(project);
            if self.open && !credits.is_empty() {
                ui.add(Label::new(RichText::new(format!("If you publish it, say: with samples of {}", credits.join(" and "))).color(DIM).size(11.0)).wrap());
            }
            let part = project.looping;
            let empty = project.end() <= 0.0;
            if ui.add_enabled(!busy && !empty, Button::new(if busy { "Exporting…" } else if self.stems { "Choose the folder…" } else { "Choose the file…" })).clicked() {
                asked = Some((Choices { part: self.looped.then_some((part.start, part.end)), ..self.how }, self.stems));
            }
        });
        self.open = open && asked.is_none();
        asked
    }
}

//! Plugins that others made, as modules of the rack: CLAP, VST3, VST2, LV2 and
//! LADSPA.

mod apart;
mod clap;
pub mod home;
mod instance;
mod ladspa;
mod lines;
mod lv2;
mod scan;
mod vst2;
mod vst3;
mod window;
mod wired;

pub use apart::{host, serve};
pub use instance::{News, close, gather, is_broken, is_open, lost, news, open, problems, restart, tidy};
pub use scan::{answer, broken, folders, look, looking, register, revision, start};

use prodigee_core::engine::NoteEvent;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Clap,
    Vst3,
    Vst2,
    Lv2,
    Ladspa,
}

impl Format {
    pub const ALL: [Format; 5] = [Format::Clap, Format::Vst3, Format::Vst2, Format::Lv2, Format::Ladspa];

    /// How the kind of its modules starts.
    pub fn key(self) -> &'static str {
        ["clap", "vst3", "vst2", "lv2", "ladspa"][self as usize]
    }

    pub fn title(self) -> &'static str {
        ["CLAP", "VST3", "VST2", "LV2", "LADSPA"][self as usize]
    }
}

/// What is known of a plugin without having it open.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub format: Format,
    pub path: PathBuf,
    /// Which one of those of its file.
    pub id: String,
    pub name: String,
    pub vendor: String,
    /// It is played with notes.
    pub notes: bool,
    /// It gives notes to others, besides its sound.
    #[serde(default)]
    pub sends: bool,
    /// It goes before an instrument, for its notes.
    #[serde(default)]
    pub player: bool,
    /// Channels of each bus.
    pub inputs: Vec<usize>,
    pub outputs: Vec<usize>,
    pub knobs: Vec<Knob>,
    /// It has a window of its own.
    pub window: bool,
}

impl Found {
    pub fn kind(&self) -> String {
        let kind = match self.format {
            // some makers give the same id to all of theirs
            Format::Clap | Format::Vst2 => format!("{}:{}/{}", self.format.key(), self.id, self.name),
            _ => format!("{}:{}", self.format.key(), self.id),
        };
        // the same one, for its notes instead of its sound
        if self.player && self.sends { kind + NOTES } else { kind }
    }
}

/// How the kind of one that is used for its notes ends.
const NOTES: &str = "#notes";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Knob {
    pub key: String,
    pub name: String,
    pub group: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub unit: String,
    pub log: bool,
    pub whole: bool,
    /// The names of its values, from the first to the last.
    pub names: Vec<String>,
    /// How it writes some of its values, from one end to the other.
    pub texts: Vec<String>,
}

thread_local! {
    /// It is being looked at, and all has to be asked. To make it sound it is
    /// not needed, and with some it takes long.
    pub(crate) static LOOKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How many values of a knob are asked how they are written.
pub(crate) const TEXTS: usize = 65;

impl Knob {
    /// Fills in the names or the texts, if it knows how to write them.
    pub(crate) fn write(&mut self, text: impl Fn(f64) -> Option<String>) {
        if !LOOKING.get() {
            return;
        }
        let steps = (self.max - self.min).round() as usize;
        if self.whole && steps < 128 {
            let names: Vec<_> = (0..=steps).map_while(|i| text(self.min + i as f64)).collect();
            // numbers do not need to be written by it
            let plain = names.iter().enumerate().all(|(i, n)| n.trim().parse::<f64>() == Ok(self.min + i as f64));
            if names.len() == steps + 1 && !plain {
                self.names = names;
            }
        } else if !self.whole {
            let at = |i: usize| self.min + (self.max - self.min) * i as f64 / (TEXTS - 1) as f64;
            let texts: Vec<_> = (0..TEXTS).map_while(|i| text(at(i))).collect();
            if texts.len() == TEXTS && texts.iter().any(|t| !t.trim().is_empty()) {
                self.texts = texts;
            }
        }
    }
}

/// What the plugin says by itself, from any thread, without waiting.
pub(crate) struct Moved {
    values: Box<[AtomicU64]>,
    /// For the panel, and for the side that makes the sound.
    app: Box<[AtomicBool]>,
    sound: Box<[AtomicBool]>,
    any: [AtomicBool; 2],
    /// Many knobs changed at once: they have to be read again.
    pub again: AtomicBool,
    /// It wants to be stopped and started: it may take longer now.
    pub restart: AtomicBool,
    pub changed: AtomicBool,
    /// It wants to be called in its thread.
    pub call: AtomicBool,
}

impl Moved {
    pub fn new(knobs: usize) -> Arc<Moved> {
        let flags = || (0..knobs).map(|_| AtomicBool::new(false)).collect();
        Arc::new(Moved { values: (0..knobs).map(|_| AtomicU64::new(0)).collect(), app: flags(), sound: flags(), any: Default::default(), again: Default::default(), restart: Default::default(), changed: Default::default(), call: Default::default() })
    }

    /// Its own window moved a knob.
    pub fn turn(&self, knob: usize, value: f64) {
        if let Some(v) = self.values.get(knob) {
            v.store(value.to_bits(), Relaxed);
            for (flags, any) in [(&self.app, &self.any[0]), (&self.sound, &self.any[1])] {
                flags[knob].store(true, Relaxed);
                any.store(true, Relaxed);
            }
            self.changed.store(true, Relaxed);
        }
    }

    /// `side`: 0 the panel, 1 the sound.
    pub fn each(&self, side: usize, mut f: impl FnMut(usize, f64)) {
        if self.any[side].swap(false, Relaxed) {
            let flags = if side == 0 { &self.app } else { &self.sound };
            for (i, flag) in flags.iter().enumerate() {
                if flag.swap(false, Relaxed) {
                    f(i, f64::from_bits(self.values[i].load(Relaxed)));
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    On(u8, f64),
    Off(u8),
    /// From -1 to 1.
    Bend(f64),
    /// From 0 to 1.
    Wheel(f64),
    Pressure(f64),
}

impl What {
    pub fn midi(self) -> [u8; 3] {
        let seven = |x: f64| (x * 127.0).round().clamp(0.0, 127.0) as u8;
        match self {
            What::On(pitch, vel) => [0x90, pitch, seven(vel).max(1)],
            What::Off(pitch) => [0x80, pitch, 0],
            What::Bend(x) => {
                let x = (8192.0 + x * 8192.0).round().clamp(0.0, 16383.0) as u16;
                [0xe0, (x & 127) as u8, (x >> 7) as u8]
            }
            What::Wheel(x) => [0xb0, 1, seven(x)],
            What::Pressure(x) => [0xd0, seven(x), 0],
        }
    }
}

/// Where the song is.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub(crate) struct Moment {
    pub sr: f64,
    pub playing: bool,
    pub bpm: f64,
    /// In quarter notes, from the start of the song and of its bar.
    pub beat: f64,
    pub bar: f64,
    pub number: i32,
    pub meter: (u16, u16),
    /// Samples since it was started.
    pub steady: i64,
}

pub(crate) struct Block<'a> {
    pub inputs: &'a [lines::Pair<'a>],
    pub outs: &'a mut [prodigee_core::engine::Signal],
    pub events: &'a [(usize, What)],
    /// Knobs with their new values.
    pub changes: &'a [(usize, f64)],
    pub now: Moment,
    /// The notes that it gives.
    pub given: &'a mut Vec<NoteEvent>,
}

/// Notes that a plugin can give in a block.
pub(crate) const GIVEN: usize = 1024;

/// Keeps one, if there is room. 0 as `vel` is its end.
pub(crate) fn give(given: &mut Vec<NoteEvent>, at: i64, pitch: i64, vel: f64) {
    if given.len() < GIVEN.min(given.capacity()) && (0..128).contains(&pitch) {
        given.push(NoteEvent { at: at.clamp(0, prodigee_core::engine::BLOCK as i64 - 1) as usize, pitch: pitch as u8, vel: if vel.is_finite() { vel.clamp(0.0, 1.0) } else { 0.0 }, ..Default::default() });
    }
}

/// The same, as MIDI.
pub(crate) fn give_midi(given: &mut Vec<NoteEvent>, at: i64, message: &[u8]) {
    match message {
        [status, pitch, vel, ..] if status & 0xf0 == 0x90 => give(given, at, *pitch as i64, *vel as f64 / 127.0),
        [status, pitch, ..] if status & 0xf0 == 0x80 => give(given, at, *pitch as i64, 0.0),
        _ => {}
    }
}

/// A plugin of any format. All is called at home except `sound`; while that one
/// is being called, only `value`, `text`, `save` and what is of the window can be.
pub(crate) trait Plugin {
    fn found(&self) -> &Found;
    fn moved(&self) -> &Arc<Moved>;
    fn start(&self, sr: f64, live: bool) -> Result<(), String>;
    fn stop(&self);
    /// `false` if nothing came out of it.
    fn sound(&self, block: &mut Block) -> bool;
    fn value(&self, knob: usize) -> f64;
    /// Tells it a value out of the sound, while it is stopped.
    fn set(&self, knob: usize, value: f64);
    fn latency(&self) -> usize;
    fn save(&self) -> Vec<u8>;
    fn load(&self, state: &[u8]) -> bool;
    /// Draws itself in a window: `parent` is told how big it is wanted, and
    /// gives its number.
    fn show(&self, parent: &mut dyn FnMut((u32, u32)) -> Result<u32, String>) -> Result<(), String>;
    fn hide(&self);
    /// Called often while its window is open; `false` when it closed it itself.
    fn idle(&self) -> bool {
        true
    }
    /// The person changed the size of the window.
    fn sized(&self, _: u32, _: u32) {}

    // of those that are in a process of their own

    /// Brings what it did by itself to `moved`.
    fn pump(&self) {}
    fn broken(&self) -> bool {
        false
    }
    /// Of all the knobs at once.
    fn values(&self) -> Option<Vec<f64>> {
        None
    }
    /// It has its window there: `None` if it has to be made here.
    fn open(&self, _title: &str) -> Option<Result<(), String>> {
        None
    }
    fn close(&self) {}
    fn shown(&self) -> bool {
        false
    }
}

pub(crate) fn make(format: Format, path: &Path, id: &str) -> Result<Box<dyn Plugin>, String> {
    match format {
        Format::Clap => clap::make(path, id),
        Format::Vst3 => vst3::make(path, id),
        Format::Vst2 => vst2::make(path, id),
        Format::Lv2 => lv2::make(path, id),
        Format::Ladspa => ladspa::make(path, id),
    }
}

/// The libraries stay loaded: many plugins do not survive being taken out.
pub(crate) fn library(path: &Path) -> Result<&'static libloading::Library, String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static ALL: OnceLock<Mutex<HashMap<PathBuf, &'static libloading::Library>>> = OnceLock::new();
    let mut all = ALL.get_or_init(Default::default).lock().map_err(|e| e.to_string())?;
    if let Some(library) = all.get(path) {
        return Ok(library);
    }
    // SAFETY: this runs its code, which is what the person installed it for
    let library = unsafe { libloading::Library::new(path) }.map_err(|e| {
        // the reason is inside: what library is missing
        std::error::Error::source(&e).map_or_else(|| e.to_string(), |why| why.to_string())
    })?;
    let library: &'static _ = Box::leak(Box::new(library));
    all.insert(path.into(), library);
    Ok(library)
}

/// # Safety
/// It points to a text that ends in zero, or to nothing.
pub(crate) unsafe fn text(p: *const std::ffi::c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy().trim().to_string() }
}

/// The same with a limit, for those that forget the zero.
pub(crate) fn chars(text: &[std::ffi::c_char]) -> String {
    let bytes: Vec<u8> = text.iter().map(|c| *c as u8).take_while(|c| *c != 0).collect();
    String::from_utf8_lossy(&bytes).trim().to_string()
}

//! Every kind of module describes itself here. The panel, the back of the rack
//! and what the AI knows are all derived from these descriptions.

use crate::engine::Processor;
use crate::modules;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalKind {
    /// Stereo sound.
    Audio,
    /// A slow control signal, usually from -1 to 1.
    Cv,
}

/// What its track in the sequencer has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    None,
    Notes,
    Audio,
}

/// Where its controls are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Rack,
    /// In the mixing desk; in the rack there is only a box with its connectors.
    Desk,
}

#[derive(Clone, Copy, Debug)]
pub struct Port {
    pub key: &'static str,
    pub signal: SignalKind,
}

pub const fn audio(key: &'static str) -> Port {
    Port { key, signal: SignalKind::Audio }
}
pub const fn cv(key: &'static str) -> Port {
    Port { key, signal: SignalKind::Cv }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    Linear,
    Log,
    /// The value is the index of one of these names.
    Choice(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub key: &'static str,
    pub label: &'static str,
    /// Parameters of the same group are drawn together.
    pub group: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub scale: Scale,
    pub unit: &'static str,
}

pub const fn lin(label: &'static str, group: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> Param {
    Param { key: "", label, group, min, max, default, scale: Scale::Linear, unit }
}
pub const fn log(label: &'static str, group: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> Param {
    Param { key: "", label, group, min, max, default, scale: Scale::Log, unit }
}
pub const fn choice(label: &'static str, group: &'static str, names: &'static [&'static str], default: usize) -> Param {
    Param { key: "", label, group, min: 0.0, max: (names.len() - 1) as f32, default: default as f32, scale: Scale::Choice(names), unit: "" }
}

impl Param {
    pub const fn key(mut self, key: &'static str) -> Self {
        self.key = key;
        self
    }

    pub fn clean(&self, value: f32) -> f32 {
        let value = value.clamp(self.min, self.max);
        if matches!(self.scale, Scale::Choice(_)) { value.round() } else { value }
    }

    /// Position of the knob, from 0 to 1.
    pub fn to_knob(&self, value: f32) -> f32 {
        match self.scale {
            Scale::Log => (value / self.min).ln() / (self.max / self.min).ln(),
            _ => (value - self.min) / (self.max - self.min),
        }
    }

    pub fn from_knob(&self, knob: f32) -> f32 {
        let knob = knob.clamp(0.0, 1.0);
        match self.scale {
            Scale::Log => self.min * (self.max / self.min).powf(knob),
            _ => self.min + (self.max - self.min) * knob,
        }
    }

    pub fn show(&self, value: f32) -> String {
        match self.scale {
            Scale::Choice(names) => names[(value.round() as usize).min(names.len() - 1)].to_string(),
            _ if value.abs() >= 100.0 => format!("{value:.0} {}", self.unit),
            _ if value.abs() >= 10.0 => format!("{value:.1} {}", self.unit),
            _ => format!("{value:.2} {}", self.unit),
        }
        .trim_end()
        .to_string()
    }
}

/// Declares the parameters of a module and an enum `P` with their positions, so
/// that the sound code cannot disagree with the description.
#[macro_export]
macro_rules! params {
    ($($id:ident: $param:expr),* $(,)?) => {
        #[allow(dead_code, non_camel_case_types, clippy::upper_case_acronyms)]
        #[derive(Clone, Copy)]
        enum P { $($id),* }
        static PARAMS: &[$crate::catalog::Param] = &[$($param.key(stringify!($id))),*];
    };
}

/// A sound to start from.
pub struct Preset {
    pub name: &'static str,
    /// Those of the same group go together in the list.
    pub group: &'static str,
    /// As `key=value key=value`; what is missing goes back to its default.
    pub params: &'static str,
}

/// What belongs to the sample and not to the sound: presets leave it as it is.
pub const SAMPLE_GROUP: &str = "Sample";

pub struct Spec {
    pub kind: &'static str,
    pub title: &'static str,
    /// For the person and for the AI: what it does and how to use it.
    pub about: &'static str,
    pub color: [u8; 3],
    pub params: &'static [Param],
    pub inputs: &'static [Port],
    pub outputs: &'static [Port],
    pub track: Track,
    pub place: Place,
    /// Outputs without a connector, which come after the others: those of a
    /// channel go to the master by themselves.
    pub buses: usize,
    pub presets: &'static [Preset],
    /// It can be given a sample to play.
    pub sampler: bool,
    /// Samples that its sound comes out late, with these parameters. The engine
    /// delays the others to match.
    pub latency: fn(&[f32]) -> usize,
    pub build: fn(sample_rate: f32) -> Box<dyn Processor>,
}

impl Spec {
    pub fn param(&self, key: &str) -> Option<&'static Param> {
        self.params.iter().find(|p| p.key == key)
    }

    /// All the parameters that a preset decides, with their values.
    pub fn preset(&self, name: &str) -> Result<Vec<(&'static Param, f32)>, String> {
        let preset = self.presets.iter().find(|p| p.name == name).ok_or_else(|| {
            let names: Vec<_> = self.presets.iter().map(|p| p.name).collect();
            format!("`{}` has no preset `{name}`; it has: {}", self.kind, if names.is_empty() { "none".into() } else { names.join(", ") })
        })?;
        let mut values: Vec<_> = self.params.iter().filter(|p| p.group != SAMPLE_GROUP).map(|p| (p, p.default)).collect();
        for word in preset.params.split_whitespace() {
            let (key, value) = word.split_once('=').ok_or_else(|| format!("`{word}` is not key=value"))?;
            let (p, slot) = values.iter_mut().find(|(p, _)| p.key == key).ok_or_else(|| format!("there is no parameter `{key}`"))?;
            *slot = match p.scale {
                // a space is written as _
                Scale::Choice(names) => names.iter().position(|n| n.replace(' ', "_") == value).map(|i| i as f32),
                _ => value.parse().ok().filter(|v| (p.min..=p.max).contains(v)),
            }
            .ok_or_else(|| format!("`{value}` is not a value for `{key}`"))?;
        }
        Ok(values)
    }
}

/// To add a module to prodigee, write its file and add it here.
pub static CATALOG: &[&Spec] = &[
    &modules::synth::SPEC,
    &modules::prism::SPEC,
    &modules::drums::SPEC,
    &modules::audio::SPEC,
    &modules::channel::SPEC,
    &modules::mixer::SPEC,
    &modules::lfo::SPEC,
    &modules::eq::SPEC,
    &modules::equalizer::SPEC,
    &modules::comp::SPEC,
    &modules::multiband::SPEC,
    &modules::deesser::SPEC,
    &modules::gate::SPEC,
    &modules::limiter::SPEC,
    &modules::transient::SPEC,
    &modules::saturator::SPEC,
    &modules::tape::SPEC,
    &modules::drive::SPEC,
    &modules::heat::SPEC,
    &modules::filter::SPEC,
    &modules::modulation::SPEC,
    &modules::delay::SPEC,
    &modules::reverb::SPEC,
    &modules::stereo::SPEC,
    &modules::output::SPEC,
];

pub fn spec(kind: &str) -> Option<&'static Spec> {
    CATALOG.iter().copied().find(|s| s.kind == kind)
}

/// The whole catalog as text, for the AI. Always the same, so it can be cached.
pub fn describe() -> String {
    let mut out = String::new();
    let ports = |ports: &[Port]| {
        let list: Vec<_> = ports.iter().map(|p| format!("{} ({:?})", p.key, p.signal).to_lowercase()).collect();
        if list.is_empty() { "none".into() } else { list.join(", ") }
    };
    for s in CATALOG {
        let _ = writeln!(out, "## {}\n{}\ntrack: {}\ninputs: {}\noutputs: {}", s.kind, s.about, format!("{:?}", s.track).to_lowercase(), ports(s.inputs), ports(s.outputs));
        for p in s.params {
            // equal bands are told once
            if p.key.starts_with("b2_on") {
                let _ = writeln!(out, "- b2_…, b3_… up to b24_…: the same for the other bands; give them their type and freq");
            }
            if p.key.starts_with('b') && p.key[1..].starts_with(|c: char| c.is_ascii_digit()) && !p.key.starts_with("b1_") {
                continue;
            }
            let _ = match p.scale {
                Scale::Choice(names) => writeln!(out, "- {}: one of {} (default {})", p.key, names.join(" | "), p.show(p.default)),
                _ => writeln!(out, "- {}: {} to {} {} (default {})", p.key, p.min, p.max, p.unit, p.default),
            };
        }
        if !s.presets.is_empty() {
            let names: Vec<_> = s.presets.iter().map(|p| p.name).collect();
            let _ = writeln!(out, "presets: {}", names.join(" | "));
        }
        out.push('\n');
    }
    out
}

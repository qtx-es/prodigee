//! Every kind of module describes itself here. The panel, the back of the rack
//! and what the AI knows are all derived from these descriptions.

use std::collections::HashMap;
use std::sync::OnceLock;
use crate::engine::Processor;
use crate::modules;
use crate::project::Module;
use std::fmt::Write;
use std::sync::RwLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalKind {
    /// Stereo sound.
    Audio,
    /// A slow control signal, usually from -1 to 1.
    Cv,
    /// What is played, before it is sound.
    Notes,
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

pub const fn notes(key: &'static str) -> Port {
    Port { key, signal: SignalKind::Notes }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scale {
    Linear,
    Log,
    /// The value is the index of one of these names.
    Choice(&'static [&'static str]),
    /// Without decimals.
    Whole,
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
    /// How a plugin writes its values, from one end of the knob to the other.
    pub texts: &'static [&'static str],
}

pub const fn lin(label: &'static str, group: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> Param {
    Param { key: "", label, group, min, max, default, scale: Scale::Linear, unit, texts: &[] }
}
pub const fn log(label: &'static str, group: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> Param {
    Param { key: "", label, group, min, max, default, scale: Scale::Log, unit, texts: &[] }
}
pub const fn whole(label: &'static str, group: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> Param {
    Param { key: "", label, group, min, max, default, scale: Scale::Whole, unit, texts: &[] }
}
pub const fn choice(label: &'static str, group: &'static str, names: &'static [&'static str], default: usize) -> Param {
    Param { key: "", label, group, min: 0.0, max: (names.len() - 1) as f32, default: default as f32, scale: Scale::Choice(names), unit: "", texts: &[] }
}

impl Param {
    pub const fn key(mut self, key: &'static str) -> Self {
        self.key = key;
        self
    }

    pub fn clean(&self, value: f32) -> f32 {
        let value = value.clamp(self.min, self.max);
        if self.jumps() { value.round() } else { value }
    }

    /// It goes from one value to another without passing through those between.
    pub fn jumps(&self) -> bool {
        matches!(self.scale, Scale::Choice(_) | Scale::Whole)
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
        if self.texts.len() > 1 {
            return between(self.texts, self.to_knob(value));
        }
        match self.scale {
            Scale::Choice(names) => names[(value.round() as usize).min(names.len() - 1)].to_string(),
            Scale::Whole if self.unit == PITCH => pitch_name(value),
            Scale::Whole => format!("{:.0} {}", value.round(), self.unit),
            _ if value.abs() >= 100.0 => format!("{value:.0} {}", self.unit),
            _ if value.abs() >= 10.0 => format!("{value:.1} {}", self.unit),
            _ => format!("{value:.2} {}", self.unit),
        }
        .trim_end()
        .to_string()
    }
}

/// The unit of a parameter that is a key, which is shown with its name.
pub const PITCH: &str = "key";
pub const KEYS: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

pub fn pitch_name(pitch: f32) -> String {
    let pitch = pitch.round() as i32;
    format!("{}{}", KEYS[pitch.rem_euclid(12) as usize], pitch.div_euclid(12) - 1)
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

/// The files of presets: `# kind`, `= Group` and `Name: key=value key=value`.
const WRITTEN: &[&str] = &[include_str!("../presets/synths.txt"), include_str!("../presets/played.txt"), include_str!("../presets/large.txt"), include_str!("../presets/effects.txt"), include_str!("../presets/notes.txt")];

fn presets() -> HashMap<&'static str, Vec<Preset>> {
    let mut all: HashMap<&'static str, Vec<Preset>> = HashMap::new();
    let (mut kind, mut group) = ("", "");
    for line in WRITTEN.iter().flat_map(|f| f.lines()) {
        if let Some(k) = line.strip_prefix("# ") {
            kind = k;
            let own = CATALOG.iter().find(|s| s.kind == k).map_or(&[][..], |s| s.presets);
            all.entry(kind).or_insert_with(|| own.iter().map(|p| Preset { ..*p }).collect());
        } else if let Some(g) = line.strip_prefix("= ") {
            group = g;
        } else if let (Some((name, params)), Some(of)) = (line.split_once(':'), all.get_mut(kind)) {
            // next to those of its group
            let at = of.iter().rposition(|p| p.group == group).map_or(of.len(), |i| i + 1);
            of.insert(at, Preset { name, group, params: params.trim() });
        }
    }
    all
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
    /// Those of its own file. `presets()` gives all of them.
    pub presets: &'static [Preset],
    /// It can be given a sample to play.
    pub sampler: bool,
    /// How many samples it can have at once, each one with its keys: `sampler`
    /// is for those that have only one.
    pub zones: usize,
    /// Samples that its sound comes out late, with these parameters. The engine
    /// delays the others to match.
    pub latency: fn(&[f64]) -> usize,
    /// Another program makes the sound, and `build` is not called.
    pub plugin: Option<&'static dyn Maker>,
    pub build: fn(sample_rate: f64) -> Box<dyn Processor>,
}

/// Makes the sound of the modules that are plugins.
pub trait Maker: Sync {
    /// `live`: the one that the person hears, whose window can be open. The
    /// others are for writing files and end with them.
    fn build(&self, module: &Module, sr: f64, live: bool) -> Box<dyn Processor>;
    /// The one that is live has already the state of this module.
    fn has(&self, _: &Module) -> bool {
        false
    }
    /// What will be kept in the song to find it again.
    fn card(&self) -> crate::project::Plugin;
}

impl Spec {
    /// It goes before an instrument and changes what is played.
    pub fn player(&self) -> bool {
        self.outputs.iter().any(|p| p.signal == SignalKind::Notes)
    }

    /// The input where it takes notes from a player.
    pub fn takes_notes(&self) -> Option<usize> {
        self.inputs.iter().position(|p| p.signal == SignalKind::Notes)
    }

    pub fn param(&self, key: &str) -> Option<&'static Param> {
        self.params.iter().find(|p| p.key == key)
    }

    /// The first of a row of equal parameters to which this one belongs, if it is
    /// not the first itself: `b1_gain` for `b7_gain`, or `a_freq` for `b_freq`.
    pub fn twin(&self, param: &Param) -> Option<&'static Param> {
        if self.plugin.is_some() {
            return None;
        }
        let alike = |key: String| self.param(&key).filter(|p| p.key != param.key && p.label.trim_end_matches(|c: char| c.is_ascii_digit()) == param.label.trim_end_matches(|c: char| c.is_ascii_digit()) && (p.min, p.max) == (param.min, param.max));
        let digits = param.key.find(|c: char| c.is_ascii_digit());
        if let Some(from) = digits {
            let to = param.key[from..].find(|c: char| !c.is_ascii_digit()).map_or(param.key.len(), |n| from + n);
            if let Some(p) = alike(format!("{}1{}", &param.key[..from], &param.key[to..])) {
                return Some(p);
            }
        }
        param.key.strip_prefix("b_").and_then(|rest| alike(format!("a_{rest}")))
    }

    /// The song can move it: not those that change how late the sound comes out,
    /// because everything else waits for it.
    pub fn movable(&self, param: &Param) -> bool {
        if self.plugin.is_some() {
            return true;
        }
        let values: Vec<f64> = self.params.iter().map(|p| p.default as f64).collect();
        let Some(at) = self.params.iter().position(|p| p.key == param.key) else { return false };
        let late = |with: Option<(usize, f32)>| {
            let mut first = None;
            // one with thousands of values is a drawing: its ends are enough
            let top = if param.jumps() && param.max - param.min < 256.0 { (param.max - param.min) as usize } else { 1 };
            (0..=top).all(|i| {
                let mut values = values.clone();
                if let Some((at, value)) = with {
                    values[at] = value as f64;
                }
                values[at] = param.from_knob(i as f32 / top as f32) as f64;
                let late = (self.latency)(&values);
                *first.get_or_insert(late) == late
            })
        };
        // some only count when another one says so
        let others = self.params.iter().enumerate().filter(|(i, p)| *i != at && p.jumps() && p.max - p.min < 12.0 && !p.key.starts_with(|c: char| c == 'b' && !param.key.starts_with('b')));
        late(None) && others.flat_map(|(i, p)| (0..=(p.max - p.min) as usize).map(move |v| (i, p.min + v as f32))).all(|with| late(Some(with)))
    }

    /// What is of the mix and not of the sound of a channel or of the master: how loud,
    /// where, and what goes to the effects. Presets leave it as it is.
    fn of_the_mix(&self, p: &Param) -> bool {
        match self.kind {
            "channel" => matches!(p.group, "Sends" | "Space" | "Fader") || matches!(p.key, "mute" | "solo" | "level" | "pan" | "width"),
            "output" => p.group != "Bus compressor",
            _ => false,
        }
    }

    /// Its presets: first those of its own file, and after them those of the folder
    /// `presets`, each one with its group.
    pub fn presets(&self) -> &'static [Preset] {
        static ALL: OnceLock<HashMap<&'static str, Vec<Preset>>> = OnceLock::new();
        if self.plugin.is_some() {
            return self.presets;
        }
        ALL.get_or_init(presets).get(self.kind).map_or(self.presets, |p| p)
    }

    /// All the parameters that a preset decides, with their values.
    pub fn preset(&self, name: &str) -> Result<Vec<(&'static Param, f32)>, String> {
        let preset = self.presets().iter().find(|p| p.name == name).ok_or_else(|| {
            let names: Vec<_> = self.presets().iter().map(|p| p.name).collect();
            format!("`{}` has no preset `{name}`; it has: {}", self.kind, if names.is_empty() { "none".into() } else { names.join(", ") })
        })?;
        // the key of the song only changes if the preset says one
        let says = |key: &str| preset.params.split_whitespace().any(|w| w.split_once('=').is_some_and(|(k, _)| k == key));
        let song = |p: &Param| (p.key == "key" || self.kind == "tuner" && p.key == "root") && !says(p.key);
        let mut values: Vec<_> = self.params.iter().filter(|p| p.group != SAMPLE_GROUP && !self.of_the_mix(p) && !song(p)).map(|p| (p, p.default)).collect();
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
    &modules::twin::SPEC,
    &modules::modular::SPEC,
    &modules::graintable::SPEC,
    &modules::bassline::SPEC,
    &modules::layers::SPEC,
    &modules::operators::SPEC,
    &modules::object::SPEC,
    &modules::piano::SPEC,
    &modules::electric::SPEC,
    &modules::real_guitar::SPEC,
    &modules::guitar::SPEC,
    &modules::organ::SPEC,
    &modules::acoustic::MALLETS,
    &modules::acoustic::WORLD,
    &modules::acoustic::CHOIR,
    &modules::singer::SPEC,
    &modules::sampler::SPEC,
    &modules::elastic::SPEC,
    &modules::slicer::SPEC,
    &modules::pads::SPEC,
    &modules::prism::SPEC,
    &modules::donna::SPEC,
    &modules::steeple::SPEC,
    &modules::basil::SPEC,
    &modules::plush::SPEC,
    &modules::lightyear::SPEC,
    &modules::rosin::SPEC,
    &modules::low_four::SPEC,
    &modules::crossroads::SPEC,
    &modules::neighbours::SPEC,
    &modules::drums::SPEC,
    &modules::drums_808::SPEC,
    &modules::beat_drum::SPEC,
    &modules::audio::SPEC,
    &modules::channel::SPEC,
    &modules::mixer::SPEC,
    &modules::lfo::SPEC,
    &modules::vocoder::SPEC,
    &modules::tuner::SPEC,
    &modules::sculptor::TRIGATE,
    &modules::sculptor::GRINDER,
    &modules::sculptor::CURVES,
    &modules::sculptor::RETRO,
    &modules::amp::SPEC,
    &modules::space::SPEC,
    &modules::echo::SPEC,
    &modules::unison::SPEC,
    &modules::sweeper::SPEC,
    &modules::quartet::SPEC,
    &modules::utility::twins::SPEC,
    &modules::utility::curve::SPEC,
    &modules::utility::blend::SPEC,
    &modules::utility::gain::SPEC,
    &modules::utility::pump::SPEC,
    &modules::utility::big_mixer::SPEC,
    &modules::arp::SPEC,
    &modules::chords::SPEC,
    &modules::note_echo::SPEC,
    &modules::note_tool::SPEC,
    &modules::chance::SPEC,
    &modules::drummer::SPEC,
    &modules::lanes::SPEC,
    &modules::beat::SPEC,
    &modules::steps::SPEC,
    &modules::stacked::SPEC,
    &modules::progress::SPEC,
    &modules::low_line::SPEC,
    &modules::four_minds::SPEC,
    &modules::mutator::SPEC,
    &modules::knobs::SPEC,
    &modules::midi_out::SPEC,
    &modules::eq::SPEC,
    &modules::equalizer::SPEC,
    &modules::comp::SPEC,
    &modules::multiband::SPEC,
    &modules::deesser::SPEC,
    &modules::gate::SPEC,
    &modules::limiter::SPEC,
    &modules::transient::SPEC,
    &modules::finisher::SPEC,
    &modules::daylight::SPEC,
    &modules::density::SPEC,
    &modules::drum_bus::SPEC,
    &modules::exciter::SPEC,
    &modules::preamp::SPEC,
    &modules::heater::SPEC,
    &modules::saturator::SPEC,
    &modules::tape::SPEC,
    &modules::drive::SPEC,
    &modules::heat::SPEC,
    &modules::weather::SPEC,
    &modules::filter::SPEC,
    &modules::modulation::SPEC,
    &modules::delay::SPEC,
    &modules::ladders::SPEC,
    &modules::merry::SPEC,
    &modules::reverb::SPEC,
    &modules::skies::SPEC,
    &modules::stereo::SPEC,
    &modules::output::SPEC,
    &modules::mic::SPEC,
    &modules::harmony::SPEC,
];

pub fn spec(kind: &str) -> Option<&'static Spec> {
    // those of plugins are like `vst3:…`
    if kind.contains(':') {
        return PLUGINS.read().ok()?.iter().copied().find(|s| s.kind == kind);
    }
    CATALOG.iter().copied().find(|s| s.kind == kind)
}

static PLUGINS: RwLock<Vec<&'static Spec>> = RwLock::new(Vec::new());

/// The plugins that were found, and those that a song asks for and are not here.
pub fn plugins() -> Vec<&'static Spec> {
    PLUGINS.read().map(|p| p.clone()).unwrap_or_default()
}

/// Descriptions are never thrown away: the engine may be using them. That of the
/// same kind is replaced.
pub fn register(spec: Spec) -> &'static Spec {
    let spec: &'static Spec = Box::leak(Box::new(spec));
    let mut all = PLUGINS.write().unwrap_or_else(|e| e.into_inner());
    all.retain(|s| s.kind != spec.kind);
    all.push(spec);
    spec
}

/// One that is not in this computer: it keeps its place, its knobs and its
/// state, and lets the sound through.
pub struct Missing(crate::project::Plugin);

struct Through;

/// The notes as they came.
pub fn pass(cx: &crate::engine::Context, out: &mut Vec<crate::engine::NoteEvent>) {
    let room = out.capacity() - out.len();
    out.extend(cx.notes.iter().take(room));
}

/// What one that goes before an instrument gives.
pub const PLAYS: &[Port] = &[notes("notes")];

impl Processor for Through {
    fn gone(&self) -> bool {
        true
    }
    fn play(&mut self, cx: &crate::engine::Context, _: &[f64], out: &mut Vec<crate::engine::NoteEvent>) {
        pass(cx, out);
    }
    fn process(&mut self, _: &crate::engine::Context, _: &[f64], inputs: &crate::engine::Inputs, outs: &mut [crate::engine::Signal]) {
        for (i, out) in outs.iter_mut().enumerate() {
            if i == 0 && inputs.ports() > 0 {
                let (l, r) = inputs.audio(0);
                (out.l, out.r) = (*l, *r);
            } else {
                (out.l, out.r) = ([0.0; crate::engine::BLOCK], [0.0; crate::engine::BLOCK]);
            }
        }
    }
}

impl Maker for Missing {
    fn build(&self, _: &Module, _: f64, _: bool) -> Box<dyn Processor> {
        Box::new(Through)
    }
    fn card(&self) -> crate::project::Plugin {
        self.0.clone()
    }
}

pub fn leak(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

pub fn missing(module: &Module, card: &crate::project::Plugin) -> &'static Spec {
    let knob = |(key, value): (&String, &f32)| lin(leak(key), "What it had", value.min(0.0), value.max(1.0), *value, "").key(leak(key));
    let card = crate::project::Plugin { state: "".into(), ..card.clone() };
    register(Spec {
        kind: leak(&module.kind),
        title: leak(&format!("{} (missing)", card.name)),
        about: "This plugin is not in this computer. What it had is kept.",
        color: [90, 60, 60],
        params: module.params.iter().map(knob).collect::<Vec<_>>().leak(),
        inputs: if card.player { plugin_inputs(0, true) } else { plugin_inputs(card.inputs, card.notes) },
        outputs: if card.player { PLAYS } else { plugin_outputs(card.outputs) },
        track: if card.notes && !card.player { Track::Notes } else { Track::None },
        place: Place::Rack,
        buses: 0,
        presets: &[],
        sampler: false,
        zones: 0,
        latency: |_| 0,
        plugin: Some(Box::leak(Box::new(Missing(card)))),
        build: |_| Box::new(Through),
    })
}

/// Pairs of sound: the first is what an effect works on, the second its key.
pub fn plugin_inputs(pairs: u8, played: bool) -> &'static [Port] {
    let mut all = Vec::new();
    all.extend([audio("in"), audio("sidechain")].into_iter().take(pairs as usize));
    if played {
        all.push(notes("notes"));
    }
    all.leak()
}

pub const PLUGIN_OUTS: u8 = 16;

pub fn plugin_outputs(pairs: u8) -> &'static [Port] {
    (0..pairs.clamp(1, PLUGIN_OUTS)).map(|i| audio(if i == 0 { "out" } else { leak(&format!("out{}", i + 1)) })).collect::<Vec<_>>().leak()
}

/// What a value is called when only some of them are known: between two numbers
/// there is another number.
fn between(texts: &[&str], knob: f32) -> String {
    let at = knob.clamp(0.0, 1.0) * (texts.len() - 1) as f32;
    let (i, part) = (at as usize, at.fract());
    let near = texts[at.round() as usize];
    let number = |text: &str| {
        let text = text.trim();
        let end = text.char_indices().find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || *i == 0 && (*c == '-' || *c == '+'))).map_or(text.len(), |(i, _)| i);
        let decimals = text[..end].split_once('.').map_or(0, |(_, d)| d.len());
        Some((text[..end].parse::<f64>().ok()?, decimals, text[end..].to_string()))
    };
    if part < 0.001 || part > 0.999 {
        // some write all that they have
        return match number(near) {
            Some((x, decimals, rest)) if decimals > 3 => format!("{x:.2}{rest}"),
            _ => near.trim().to_string(),
        };
    }
    match (number(texts[i]), number(texts[i + 1])) {
        (Some((a, da, rest)), Some((b, db, other))) if rest == other => {
            let decimals = if da.max(db) > 3 { 2 } else { da.max(db) };
            let value = a + (b - a) * part as f64;
            format!("{value:.decimals$}{rest}")
        }
        _ => near.trim().to_string(),
    }
}

/// The whole catalog as text, for the AI. Always the same, so it can be cached.
pub fn describe() -> String {
    describe_these(CATALOG.iter().copied())
}

pub fn describe_these(specs: impl Iterator<Item = &'static Spec>) -> String {
    let mut out = String::new();
    let ports = |ports: &[Port]| {
        let list: Vec<_> = ports.iter().map(|p| format!("{} ({:?})", p.key, p.signal).to_lowercase()).collect();
        if list.is_empty() { "none".into() } else { list.join(", ") }
    };
    for s in specs {
        let _ = writeln!(out, "## {}\n{}\ntrack: {}\ninputs: {}\noutputs: {}", s.kind, s.about, format!("{:?}", s.track).to_lowercase(), ports(s.inputs), ports(s.outputs));
        for p in s.params {
            // what is repeated is told once
            if s.twin(p).is_some() {
                continue;
            }
            let same: Vec<_> = s.params.iter().filter(|o| s.twin(o).is_some_and(|t| t.key == p.key)).map(|o| o.key).collect();
            let more = match same[..] {
                [] => String::new(),
                [one] => format!("; the same for {one}"),
                [first, .., last] => format!("; the same for {first} to {last}"),
            };
            let _ = match p.scale {
                // the keys of a plugin say nothing
                _ if !p.texts.is_empty() => writeln!(out, "- {} ({}): {} to {}, which is {} to {}", p.key, p.label, p.min, p.max, p.show(p.min), p.show(p.max)),
                Scale::Choice(names) if s.plugin.is_some() => writeln!(out, "- {} ({}): one of {}", p.key, p.label, names.join(" | ")),
                _ if s.plugin.is_some() => writeln!(out, "- {} ({}): {} to {} {}", p.key, p.label, p.min, p.max, p.unit),
                Scale::Choice(names) => writeln!(out, "- {}: one of {} (default {}){more}", p.key, names.join(" | "), p.show(p.default)),
                _ => writeln!(out, "- {}: {} to {} {} (default {}){more}", p.key, p.min, p.max, p.unit, p.default),
            };
        }
        if !s.presets().is_empty() {
            let names: Vec<_> = s.presets().iter().map(|p| p.name).collect();
            let _ = writeln!(out, "presets: {}", names.join(" | "));
        }
        out.push('\n');
    }
    out
}

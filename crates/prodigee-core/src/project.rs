//! What is saved in a file: modules, cables and the clips of the song.

use crate::lyrics::Word;
use crate::blocks::{Aside, Block, Placed};
use crate::catalog::{self, Param, SignalKind, Spec, Track};
use crate::melody::Shape;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

pub const VERSION: u32 = 4;
/// The module that is always there, and where the sound leaves.
pub const OUT: &str = "out";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub tempo: f32,
    /// How late the even sixteenths go, from 0 to 1.
    #[serde(default)]
    pub swing: f32,
    #[serde(default, rename = "loop")]
    pub looping: Loop,
    /// In the order of the rack, from top to bottom, which is also that of the
    /// tracks and of the channels of the desk.
    pub modules: Vec<Module>,
    pub cables: Vec<Cable>,
    /// The tempo along the song, in bpm: straight lines between points. Without
    /// them it is always `tempo`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tempos: Vec<Point>,
    /// Where the bars change. Until the first one they are of 4/4.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meters: Vec<Meter>,
    /// Names for moments of the song.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    /// Which knobs of a MIDI controller move which knobs of the rack.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<Control>,
    /// The knobs of a module that move those of others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// Parts that are written once, and where the song has them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<Block>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placed: Vec<Placed>,
    /// They are there, but they do not sound.
    #[serde(default, skip_serializing_if = "plain")]
    pub blocks_off: bool,
    /// What the song has in its tracks, while they show a block.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aside: Option<Box<Aside>>,
}

/// A value of a knob at a moment of the song.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub step: f32,
    pub value: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Meter {
    pub step: f32,
    pub beats: u8,
    /// 4 is a quarter, 8 an eighth.
    pub unit: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub step: f32,
    pub name: String,
}

/// How a track plays its notes, without changing them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Groove {
    /// Its own swing instead of that of the song.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swing: Option<f32>,
    /// Steps that it goes behind the others, or before them.
    pub late: f32,
    /// From 0 to 1: how far each note can fall from its place.
    pub loose: f32,
    /// From 0 to 1: louder on the beats, softer between them.
    pub accent: f32,
}

impl Groove {
    pub fn tidy(self) -> Self {
        let part = |x: f32, low: f32| if x.is_finite() { x.clamp(low, 1.0) } else { 0.0 };
        Groove { swing: self.swing.map(|x| part(x, 0.0)), late: part(self.late, -1.0), loose: part(self.loose, 0.0), accent: part(self.accent, 0.0) }
    }
}

/// How many colors a track or a clip can have.
pub const COLORS: u8 = 16;

fn plain<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

/// A knob of `id` moves one of `to`, from `low` to `high`, which are its values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub id: String,
    pub param: String,
    pub to: String,
    pub key: String,
    pub low: f32,
    pub high: f32,
}

/// What a MIDI controller sends that is not a `Control` number.
pub const WHEEL: u8 = 128;
pub const PRESSURE: u8 = 129;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Control {
    pub id: String,
    pub param: String,
    /// 0 to 127, or `WHEEL` or `PRESSURE`.
    pub cc: u8,
    /// 1 to 16; without it, any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<u8>,
    /// Places of the knob, from 0 to 1, at both ends. They can be the other way
    /// around.
    #[serde(default)]
    pub from: f32,
    #[serde(default = "one")]
    pub to: f32,
    #[serde(default)]
    pub mode: ControlMode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlMode {
    /// The knob goes at once to where the controller is.
    #[default]
    Jump,
    /// It waits until the controller passes by its value.
    PickUp,
    /// For knobs without end, which say how much they turned.
    Relative,
}

/// The part of the song that repeats, in steps.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loop {
    pub on: bool,
    pub start: f32,
    pub end: f32,
}

impl Default for Loop {
    fn default() -> Self {
        Loop { on: false, start: 0.0, end: 64.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub id: String,
    pub kind: String,
    /// What the person calls it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u8>,
    #[serde(default, skip_serializing_if = "plain")]
    pub groove: Groove,
    /// The channel that this one goes to, instead of to the master.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
    /// What is needed to find it again, if it is a plugin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<Plugin>,
    /// The take that it plays with its notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
    /// For those that play many samples.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Zone>,
    /// Its track in the sequencer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<Clip>,
    /// The knobs that the song moves: straight lines between points, or steps
    /// where the values are choices.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lanes: BTreeMap<String, Vec<Point>>,
}

/// A module that is another program. The song can be opened without it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plugin {
    pub name: String,
    pub vendor: String,
    /// It is played.
    pub notes: bool,
    /// Pairs of sound that go in and out.
    pub inputs: u8,
    pub outputs: u8,
    /// It gives notes, and goes before an instrument.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub player: bool,
    /// All that it keeps, as it gives it, in base 64. Empty is as it comes. It
    /// can be long, and undo has many projects: they share it.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub state: std::sync::Arc<str>,
}

/// A sample with the keys and the velocities that play it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zone {
    pub take: String,
    /// The key at which it sounds as it is, with decimals.
    pub root: f32,
    pub low: u8,
    pub high: u8,
    /// Velocities, from 0 to 1.
    pub soft: f32,
    pub hard: f32,
    /// In dB.
    pub gain: f32,
    pub pan: f32,
    /// Parts of the take, from 0 to 1.
    pub start: f32,
    pub end: f32,
    pub looping: Looping,
    pub loop_start: f32,
    pub loop_end: f32,
    pub reverse: bool,
    /// Those of the same one take turns when several could sound. 0 is none.
    pub turn: u8,
    /// Those of the same one stop each other, as an open and a closed hat. 0 is none.
    pub choke: u8,
    /// For the instruments that take several sounds of the library.
    #[serde(skip)]
    pub layer: u8,
    /// Where its slices start, in parts of the take.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slices: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Looping {
    #[default]
    Off,
    Forward,
    PingPong,
    /// Until the key is up.
    Held,
}

impl Default for Zone {
    fn default() -> Self {
        Zone {
            take: String::new(),
            root: 60.0,
            low: 0,
            high: 127,
            soft: 0.0,
            hard: 1.0,
            gain: 0.0,
            pan: 0.0,
            start: 0.0,
            end: 1.0,
            looping: Looping::Off,
            loop_start: 0.0,
            loop_end: 1.0,
            reverse: false,
            turn: 0,
            choke: 0,
            layer: 0,
            slices: Vec::new(),
        }
    }
}

impl Zone {
    /// With everything in its place: what comes from outside may be anything.
    pub fn tidy(mut self) -> Self {
        let part = |x: f32, or: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { or };
        self.root = if self.root.is_finite() { self.root.clamp(0.0, 127.0) } else { 60.0 };
        (self.low, self.high) = (self.low.min(self.high).min(127), self.high.max(self.low).min(127));
        (self.soft, self.hard) = (part(self.soft, 0.0), part(self.hard, 1.0));
        self.gain = if self.gain.is_finite() { self.gain.clamp(-60.0, 24.0) } else { 0.0 };
        self.pan = if self.pan.is_finite() { self.pan.clamp(-1.0, 1.0) } else { 0.0 };
        self.start = part(self.start, 0.0).min(0.9999);
        self.end = part(self.end, 1.0).max(self.start + 0.0001);
        self.loop_start = part(self.loop_start, 0.0).clamp(self.start, self.end);
        self.loop_end = part(self.loop_end, 1.0).clamp(self.loop_start, self.end);
        self.slices.retain(|x| (0.0..1.0).contains(x));
        self.slices.sort_by(f32::total_cmp);
        self.slices.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        self.slices.truncate(128);
        self
    }
}

/// A piece of a track. All times are in steps: sixteenth notes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    /// To talk about it: unique in its track, and it does not change.
    pub clip: u32,
    pub start: f32,
    pub len: f32,
    /// If it is there, what is inside repeats every so many steps until `len`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u8>,
    /// It is there, but it does not sound.
    #[serde(default, skip_serializing_if = "plain")]
    pub mute: bool,
    #[serde(flatten)]
    pub content: Content,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Content {
    /// Their steps count from the start of the clip.
    Notes(Vec<Note>),
    Audio(Sound),
}

/// A part of a take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub take: String,
    /// Seconds of the take that are skipped.
    #[serde(default)]
    pub offset: f32,
    /// In dB.
    #[serde(default)]
    pub gain: f32,
    /// Seconds that it takes to come in and to go out.
    #[serde(default, skip_serializing_if = "plain")]
    pub fade_in: f32,
    #[serde(default, skip_serializing_if = "plain")]
    pub fade_out: f32,
    /// The times that it was recorded, this one too, in order: each part of the
    /// song can have the best one. Empty if there is only one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<Version>,
    /// How `take` was made from another one, whose notes were moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Box<Shape>>,
}

/// One of the times that something was recorded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub take: String,
    pub offset: f32,
}

/// How many are kept in a clip.
pub const VERSIONS: usize = 64;

impl Sound {
    /// Which of its versions sounds.
    pub fn version(&self) -> Option<usize> {
        self.versions.iter().position(|v| v.take == self.take && (v.offset - self.offset).abs() < 1e-3)
    }

    /// Another of its versions, at the same place of the song.
    pub fn with_version(&self, n: usize) -> Option<Sound> {
        let v = self.versions.get(n)?;
        Some(Sound { take: v.take.clone(), offset: v.offset, shape: None, ..self.clone() })
    }

    /// The same sound from some seconds later, or sooner: all of its versions
    /// move together.
    pub fn later(&self, seconds: f32) -> Sound {
        let mut new = self.clone();
        new.offset = (new.offset + seconds).max(0.0);
        for v in &mut new.versions {
            v.offset = (v.offset + seconds).max(0.0);
        }
        new
    }

    /// How much sooner it can start, in seconds.
    pub fn before(&self) -> f32 {
        self.versions.iter().map(|v| v.offset).fold(self.offset, f32::min)
    }
}

impl Sound {
    pub fn new(take: &str, offset: f32) -> Self {
        Sound { take: take.into(), offset, gain: 0.0, fade_in: 0.0, fade_out: 0.0, versions: Vec::new(), shape: None }
    }
}

impl Clip {
    pub fn end(&self) -> f32 {
        self.start + self.len
    }

    /// Length of what is inside.
    pub fn inside(&self) -> f32 {
        self.cycle.filter(|c| *c > 0.0).unwrap_or(self.len)
    }

    fn clean(&mut self) -> Result<(), String> {
        let numbers = [self.start, self.len, self.cycle.unwrap_or(1.0)];
        if numbers.iter().any(|x| !x.is_finite()) || !(0.0..=100_000.0).contains(&self.start) || !(0.0..=100_000.0).contains(&self.len) {
            return Err(format!("clip {} starts at {} and lasts {}, which cannot be", self.clip, self.start, self.len));
        }
        self.len = self.len.max(0.05);
        self.cycle = self.cycle.filter(|c| *c > 0.0).map(|c| c.max(0.25));
        match &mut self.content {
            Content::Notes(notes) => {
                if notes.len() > 4096 {
                    return Err("a clip has at most 4096 notes".into());
                }
                for n in notes.iter_mut() {
                    if !(n.step.is_finite() && n.len.is_finite() && n.vel.is_finite()) || !(0.0..100_000.0).contains(&n.step) {
                        return Err(format!("clip {} has a note at step {}, which cannot be", self.clip, n.step));
                    }
                    n.pitch = n.pitch.min(127);
                    n.len = n.len.clamp(0.05, 100_000.0);
                    n.vel = n.vel.clamp(0.01, 1.0);
                }
                notes.sort_by(|a, b| a.step.total_cmp(&b.step).then(a.pitch.cmp(&b.pitch)));
            }
            Content::Audio(s) => {
                if !(s.offset.is_finite() && s.gain.is_finite()) {
                    return Err(format!("clip {} has a number that is not one", self.clip));
                }
                s.offset = s.offset.max(0.0);
                if s.versions.len() > VERSIONS || s.versions.iter().any(|v| !v.offset.is_finite() || v.offset < 0.0) {
                    return Err(format!("the versions of clip {} cannot be", self.clip));
                }
                if let Some(shape) = &mut s.shape {
                    shape.tidy(1e6);
                }
                s.gain = s.gain.clamp(-60.0, 24.0);
                let fade = |x: f32| if x.is_finite() { x.clamp(0.0, 600.0) } else { 0.0 };
                (s.fade_in, s.fade_out) = (fade(s.fade_in), fade(s.fade_out));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub step: f32,
    pub pitch: u8,
    #[serde(default = "one")]
    pub len: f32,
    #[serde(default = "velocity")]
    pub vel: f32,
    /// Its syllable, for what sings.
    #[serde(default, skip_serializing_if = "Word::is_empty")]
    pub word: Word,
    /// How somebody played it, for the recorded guitar. Without it, its own dice say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<Hand>,
}

/// What a hand did with a note, over what is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hand {
    /// Seconds after the first string of its stroke.
    pub strum: f32,
    /// dB over what its velocity says.
    pub force: f32,
    /// How far from the exact pitch the finger leaves it.
    pub cents: f32,
}

/// What some notes say, as a text that can be written again in them.
pub fn said(notes: &[Note]) -> String {
    let mut order: Vec<&Note> = notes.iter().collect();
    order.sort_by(|a, b| a.step.total_cmp(&b.step));
    order.dedup_by(|b, a| b.step - a.step <= 0.01);
    if order.iter().all(|n| n.word.is_empty()) {
        return String::new();
    }
    crate::lyrics::text(order.iter().map(|n| n.word))
}

fn one() -> f32 {
    1.0
}
fn velocity() -> f32 {
    0.8
}

/// An input takes one cable; an output, as many as needed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cable {
    pub from: PortRef,
    pub to: PortRef,
}

/// Written as `module.port`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PortRef {
    pub module: String,
    pub port: String,
}

impl PortRef {
    pub fn new(module: &str, port: &str) -> Self {
        PortRef { module: module.into(), port: port.into() }
    }
}

impl TryFrom<String> for PortRef {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        let (module, port) = s.split_once('.').ok_or_else(|| format!("`{s}` is not written as module.port"))?;
        Ok(PortRef::new(module, port))
    }
}

impl From<PortRef> for String {
    fn from(p: PortRef) -> String {
        p.to_string()
    }
}

impl fmt::Display for PortRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.module, self.port)
    }
}

/// What a curve, which has points, says at a moment.
pub(crate) fn along(points: &[Point], param: &Param, step: f32) -> f32 {
    let next = points.partition_point(|p| p.step <= step);
    let last = points[next.saturating_sub(1)];
    match points.get(next) {
        Some(next) if next.step > step && last.step <= step && !param.jumps() => {
            let (a, b) = (param.to_knob(last.value), param.to_knob(next.value));
            param.clean(param.from_knob(a + (b - a) * (step - last.step) / (next.step - last.step)))
        }
        _ => last.value,
    }
}

impl Module {
    pub fn new(id: &str, spec: &Spec) -> Self {
        let mut module = Module { id: id.into(), kind: spec.kind.into(), name: None, color: None, route: None, groove: Groove::default(), params: BTreeMap::new(), plugin: spec.plugin.map(|p| p.card()), sample: None, zones: Vec::new(), clips: Vec::new(), lanes: BTreeMap::new() };
        module.complete(spec);
        module
    }

    /// Its name, or what it is.
    pub fn title(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    /// Fills in what is missing, for files older than the module, and drops
    /// what the module no longer has.
    fn complete(&mut self, spec: &Spec) {
        if spec.kind == "equalizer" && !self.params.is_empty() {
            crate::modules::equalizer::renew(&mut self.params);
        }
        self.params.retain(|key, _| spec.param(key).is_some());
        for p in spec.params {
            let value = self.params.entry(p.key.into()).or_insert(p.default);
            *value = if value.is_finite() { p.clean(*value) } else { p.default };
        }
        self.lanes.retain(|key, points| {
            points.retain(|p| p.step.is_finite() && p.value.is_finite());
            !points.is_empty() && spec.param(key).is_some_and(|p| spec.movable(p))
        });
        let keys: Vec<String> = self.lanes.keys().cloned().collect();
        for key in keys {
            self.settle_lane(&key);
        }
    }

    /// In order, with values that the knob can have.
    pub fn settle_lane(&mut self, key: &str) {
        let (Some(p), Some(points)) = (self.spec().param(key), self.lanes.get_mut(key)) else { return };
        for point in points.iter_mut() {
            *point = Point { step: point.step.clamp(0.0, 100_000.0), value: p.clean(point.value) };
        }
        points.sort_by(|a, b| a.step.total_cmp(&b.step));
        // of those at the same moment, where it comes from and where it goes
        let old = std::mem::take(points);
        for (i, point) in old.iter().enumerate() {
            let same = |other: Option<&Point>| other.is_some_and(|o| o.step == point.step);
            if !(same(i.checked_sub(1).and_then(|i| old.get(i))) && same(old.get(i + 1))) {
                points.push(*point);
            }
        }
        if points.is_empty() {
            self.lanes.remove(key);
        }
    }

    /// What a knob says at a moment of the song: that of its lane, if it has one.
    pub fn at(&self, param: &Param, step: f32) -> f32 {
        self.lanes.get(param.key).filter(|p| !p.is_empty()).map_or_else(|| self.get(param), |points| along(points, param, step))
    }

    /// What comes from a file.
    pub(crate) fn check(&mut self) -> Result<(), String> {
        self.complete(self.spec());
        self.settle()?;
        let numbers: std::collections::HashSet<_> = self.clips.iter().map(|c| c.clip).collect();
        if numbers.len() != self.clips.len() {
            return Err(format!("two clips of `{}` have the same number", self.id));
        }
        Ok(())
    }

    /// Orders the clips and checks that they are of the kind of the track.
    pub fn settle(&mut self) -> Result<(), String> {
        let track = self.spec().track;
        for clip in &mut self.clips {
            clip.clean()?;
            let fits = matches!((&clip.content, track), (Content::Notes(_), Track::Notes) | (Content::Audio(_), Track::Audio));
            if !fits {
                return Err(format!("`{}` ({}) cannot have a clip like that: its track is of {track:?}", self.id, self.kind).to_lowercase());
            }
        }
        self.clips.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.clip.cmp(&b.clip)));
        if self.clips.len() > 1000 {
            return Err("a track has at most 1000 clips".into());
        }
        Ok(())
    }

    pub fn clip(&self, n: u32) -> Option<&Clip> {
        self.clips.iter().find(|c| c.clip == n)
    }

    /// A number for a new clip.
    pub fn free_clip(&self) -> u32 {
        self.clips.iter().map(|c| c.clip + 1).max().unwrap_or(1)
    }

    /// Its kind was checked when it was added or loaded.
    pub fn spec(&self) -> &'static Spec {
        catalog::spec(&self.kind).expect("unknown kinds are refused when loading")
    }

    /// The preset that it has, while nobody touches it.
    pub fn preset(&self) -> Option<&'static str> {
        let spec = self.spec();
        spec.presets().iter().map(|p| p.name).find(|name| spec.preset(name).is_ok_and(|values| values.iter().all(|(p, v)| (self.get(p) - v).abs() < 1e-6)))
    }

    pub fn get(&self, param: &Param) -> f32 {
        self.params.get(param.key).copied().unwrap_or(param.default)
    }
}

impl Default for Project {
    fn default() -> Self {
        Project {
            version: VERSION,
            tempo: 120.0,
            swing: 0.0,
            looping: Loop::default(),
            modules: vec![Module::new(OUT, catalog::spec("output").expect("in the catalog"))],
            cables: Vec::new(),
            tempos: Vec::new(),
            meters: Vec::new(),
            markers: Vec::new(),
            controls: Vec::new(),
            links: Vec::new(),
            blocks: Vec::new(),
            placed: Vec::new(),
            blocks_off: false,
            aside: None,
        }
    }
}

impl Project {
    /// A new song: the desk already has its bus compressor at work, softly.
    pub fn fresh() -> Self {
        let mut project = Project::default();
        let ops = serde_json::json!([{"op": "set", "id": OUT, "params": {"comp_on": "on", "comp_threshold": -14, "comp_ratio": "2:1", "comp_attack": "10 ms", "comp_release": "auto", "comp_cut": 90}}]);
        project.apply(&serde_json::from_value::<Vec<crate::ops::Op>>(ops).expect("well written")).expect("the desk has it");
        project
    }

    pub fn module(&self, id: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.id == id)
    }

    /// Where the last clip ends, in steps; or the block that is looked at.
    pub fn end(&self) -> f32 {
        if let Some(block) = self.viewing() {
            return block.len;
        }
        let placed = self.placed.iter().filter(|_| !self.blocks_off).map(Placed::end);
        self.modules.iter().flat_map(|m| &m.clips).map(Clip::end).chain(placed).fold(0.0, f32::max)
    }

    /// What goes before an instrument, from the first to the last.
    pub fn players(&self, id: &str) -> Vec<&Module> {
        let mut list = Vec::new();
        let mut at = id;
        while let Some(module) = self.cable_to(at, "notes").and_then(|c| self.module(&c.from.module)).filter(|_| list.len() < self.modules.len()) {
            list.push(module);
            at = &module.id;
        }
        list.reverse();
        list
    }

    /// The instrument that a player ends in.
    pub fn instrument_of(&self, id: &str) -> Option<&Module> {
        let mut at = self.module(id)?;
        for _ in 0..self.modules.len() {
            if at.spec().track == Track::Notes {
                return Some(at);
            }
            at = self.cables.iter().find(|c| c.from.module == at.id && c.from.port == "notes").and_then(|c| self.module(&c.to.module))?;
        }
        None
    }

    /// What moves a parameter, if another knob does.
    pub fn link(&self, to: &str, key: &str) -> Option<&Link> {
        self.links.iter().find(|l| l.to == to && l.key == key)
    }

    /// What a parameter has at a moment, also if another knob moves it.
    pub fn value(&self, module: &Module, p: &Param, step: f32) -> f32 {
        let linked = self.link(&module.id, p.key).and_then(|l| {
            let from = self.module(&l.id)?;
            let q = from.spec().param(&l.param)?;
            let place = q.to_knob(from.at(q, step));
            let (low, high) = (p.to_knob(l.low), p.to_knob(l.high));
            Some(p.clean(p.from_knob(low + (high - low) * place)))
        });
        linked.unwrap_or_else(|| module.at(p, step))
    }

    /// A knob moves only one way, and none is moved by two.
    pub fn set_link(&mut self, link: Link) -> Result<(), String> {
        let find = |id: &str, key: &str| {
            let module = self.module(id).ok_or_else(|| format!("there is no module `{id}`"))?;
            Ok::<_, String>((module, module.spec().param(key).ok_or_else(|| format!("`{id}` ({}) has no parameter `{key}`", module.kind))?))
        };
        let (from, _) = find(&link.id, &link.param)?;
        if from.kind != "knobs" {
            return Err(format!("only a module `knobs` moves others, and `{}` is a `{}`", link.id, from.kind));
        }
        let (module, p) = find(&link.to, &link.key)?;
        if module.kind == "knobs" {
            return Err("the knobs of a `knobs` cannot move those of another".into());
        }
        if !module.spec().movable(p) {
            return Err(format!("`{}` of `{}` changes how late the sound comes out: nothing can move it while it plays", link.key, link.to));
        }
        if !(link.low.is_finite() && link.high.is_finite()) {
            return Err("`low` and `high` are values of the parameter".into());
        }
        let link = Link { low: p.clean(link.low), high: p.clean(link.high), ..link };
        self.links.retain(|l| l.to != link.to || l.key != link.key);
        self.links.push(link);
        Ok(())
    }

    pub fn control(&self, id: &str, param: &str) -> Option<&Control> {
        self.controls.iter().find(|c| c.id == id && c.param == param)
    }

    /// The channel of the desk that a module goes to, directly or through effects.
    pub fn channel_of(&self, id: &str) -> Option<&Module> {
        let mut at = id;
        // no longer than the rack, in case the cables go in circles
        for _ in 0..self.modules.len() {
            // one that is only being recorded does not go there
            let recorded = |to: &PortRef| self.module(&to.module).is_some_and(|m| m.kind == "audio");
            let mut next = self.cables.iter().filter(|c| c.from.module == at && c.to.port != "sidechain" && !recorded(&c.to)).map(|c| &c.to);
            let to = next.find(|to| matches!(self.signal(to, false), Ok(SignalKind::Audio | SignalKind::Notes)))?;
            let module = self.module(&to.module)?;
            if module.kind == "channel" {
                return Some(module);
            }
            at = &module.id;
        }
        None
    }

    pub fn cable_to(&self, module: &str, port: &str) -> Option<&Cable> {
        self.cables.iter().find(|c| c.to.module == module && c.to.port == port)
    }

    pub fn signal(&self, port: &PortRef, output: bool) -> Result<SignalKind, String> {
        let module = self.module(&port.module).ok_or_else(|| format!("there is no module `{}`", port.module))?;
        let spec = module.spec();
        let ports = if output { spec.outputs } else { spec.inputs };
        ports.iter().find(|p| p.key == port.port).map(|p| p.signal).ok_or_else(|| {
            let names: Vec<_> = ports.iter().map(|p| p.key).collect();
            format!("`{}` ({}) has no {} `{}`; it has: {}", module.id, spec.kind, if output { "output" } else { "input" }, port.port, names.join(", "))
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a project is always valid JSON")
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let mut project: Project = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if project.version > VERSION {
            return Err(format!("the file is from a newer prodigee (format {})", project.version));
        }
        if project.version < 2 {
            return Err("the file is from before the song had a single sequencer (format 1), and it cannot be opened".into());
        }
        project.version = VERSION;
        // it opens in the song
        project.look(None)?;
        project.tempo = clean_tempo(project.tempo)?;
        project.swing = project.swing.clamp(0.0, 1.0);
        clean_loop(&project.looping)?;
        (project.tempos, project.meters, project.markers) = (clean_tempos(&project.tempos)?, clean_meters(&project.meters)?, clean_markers(&project.markers)?);
        for (i, module) in project.modules.iter_mut().enumerate() {
            // the name that it had at first
            if module.kind == "linn_drum" {
                module.kind = "beat_drum".into();
            }
            catalog::spec(&module.kind)
                .or_else(|| module.plugin.as_ref().filter(|_| module.kind.contains(':')).map(|card| catalog::missing(module, card)))
                .ok_or_else(|| format!("module {i} is of an unknown kind: `{}`", module.kind))?;
            check_id(&module.id)?;
            module.groove = module.groove.tidy();
            module.check()?;
        }
        let ids: std::collections::HashSet<_> = project.modules.iter().map(|m| &m.id).collect();
        if ids.len() != project.modules.len() {
            return Err("two modules have the same id".into());
        }
        if project.modules.iter().filter(|m| m.kind == "output").count() != 1 || project.module(OUT).is_none_or(|m| m.kind != "output") {
            return Err("a project needs exactly one output, called `out`".into());
        }
        project.check_blocks()?;
        for cable in std::mem::take(&mut project.cables) {
            project.connect(cable.from, cable.to)?;
        }
        for control in std::mem::take(&mut project.controls) {
            // one that is no longer there is not worth losing the song
            let _ = project.set_control(control);
        }
        for link in std::mem::take(&mut project.links) {
            let _ = project.set_link(link);
        }
        for (id, to) in project.modules.iter().filter_map(|m| Some((m.id.clone(), m.route.clone()?))).collect::<Vec<_>>() {
            // through the operation, which knows what makes sense
            if let Some(m) = project.modules.iter_mut().find(|m| m.id == id) {
                m.route = None;
            }
            let _ = project.apply(&[crate::ops::Op::Route { id, to: Some(to) }]);
        }
        Ok(project)
    }

    pub fn connect(&mut self, from: PortRef, to: PortRef) -> Result<(), String> {
        let (a, b) = (self.signal(&from, true)?, self.signal(&to, false)?);
        if a != b {
            return Err(format!("{from} is {a:?} and {to} is {b:?}: they cannot be connected").to_lowercase());
        }
        if from.module == to.module {
            return Err(format!("{from} and {to} are of the same module"));
        }
        if a == SignalKind::Notes && self.players(&from.module).iter().any(|m| m.id == to.module) {
            return Err(format!("{from} already takes the notes of {}: they would go in circles", to.module));
        }
        self.cables.retain(|c| c.to != to);
        self.cables.push(Cable { from, to });
        Ok(())
    }
}

impl Project {
    /// A knob of the rack obeys one of the controller; one of these can move
    /// several.
    pub fn set_control(&mut self, control: Control) -> Result<(), String> {
        let module = self.module(&control.id).ok_or_else(|| format!("there is no module `{}`", control.id))?;
        module.spec().param(&control.param).ok_or_else(|| format!("`{}` has no parameter `{}`", control.id, control.param))?;
        if control.cc > PRESSURE || control.channel.is_some_and(|c| !(1..=16).contains(&c)) || !control.from.is_finite() || !control.to.is_finite() {
            return Err("a control goes from 0 to 129 and its channel from 1 to 16".into());
        }
        self.controls.retain(|c| (&c.id, &c.param) != (&control.id, &control.param));
        self.controls.push(Control { from: control.from.clamp(0.0, 1.0), to: control.to.clamp(0.0, 1.0), ..control });
        Ok(())
    }
}

pub fn check_id(id: &str) -> Result<(), String> {
    let good = !id.is_empty() && id.len() <= 24 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if good { Ok(()) } else { Err(format!("`{id}` is not a valid id: use up to 24 of a-z, 0-9 and _")) }
}

pub fn clean_tempo(bpm: f32) -> Result<f32, String> {
    if bpm.is_finite() { Ok(bpm.clamp(30.0, 300.0)) } else { Err("the tempo is not a number".into()) }
}

pub fn clean_tempos(points: &[Point]) -> Result<Vec<Point>, String> {
    if points.len() > 20_000 {
        return Err("the tempo has at most 20000 points".into());
    }
    let mut points = points.iter().map(|p| if p.step.is_finite() { Ok(Point { step: p.step.clamp(0.0, 100_000.0), value: clean_tempo(p.value)? }) } else { Err("a point of the tempo has no step".into()) }).collect::<Result<Vec<_>, String>>()?;
    points.sort_by(|a, b| a.step.total_cmp(&b.step));
    Ok(points)
}

pub fn clean_meters(meters: &[Meter]) -> Result<Vec<Meter>, String> {
    let mut meters = meters.to_vec();
    if meters.len() > 1000 || meters.iter().any(|m| !(0.0..=100_000.0).contains(&m.step) || !(1..=32).contains(&m.beats) || ![1, 2, 4, 8, 16].contains(&m.unit)) {
        return Err("a bar has from 1 to 32 beats of 1, 2, 4, 8 or 16, and starts at a step of the song".into());
    }
    // the last one that was put in a place is the one that stays
    meters.reverse();
    meters.sort_by(|a, b| a.step.total_cmp(&b.step));
    meters.dedup_by(|a, b| a.step == b.step);
    Ok(meters)
}

pub fn clean_markers(markers: &[Marker]) -> Result<Vec<Marker>, String> {
    let mut markers: Vec<Marker> = markers.iter().map(|m| Marker { step: m.step, name: clean_name(&m.name) }).collect();
    if markers.len() > 1000 || markers.iter().any(|m| !(0.0..=100_000.0).contains(&m.step)) {
        return Err("a marker is not in the song".into());
    }
    markers.sort_by(|a, b| a.step.total_cmp(&b.step));
    Ok(markers)
}

pub fn clean_name(name: &str) -> String {
    name.trim().chars().filter(|c| !c.is_control()).take(48).collect()
}

pub fn clean_loop(l: &Loop) -> Result<(), String> {
    if l.start >= 0.0 && l.end <= 100_000.0 && l.end - l.start >= 1.0 { Ok(()) } else { Err("the loop has to last at least one step".into()) }
}

//! What is saved in a file: modules, cables and the clips of the song.

use crate::catalog::{self, Param, SignalKind, Spec, Track};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

pub const VERSION: u32 = 2;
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
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
    /// The take that it plays with its notes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
    /// Its track in the sequencer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<Clip>,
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
}

impl Clip {
    pub fn end(&self) -> f32 {
        self.start + self.len
    }

    /// Length of what is inside.
    pub fn inside(&self) -> f32 {
        self.cycle.unwrap_or(self.len)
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
                s.gain = s.gain.clamp(-60.0, 24.0);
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

impl Module {
    pub fn new(id: &str, spec: &Spec) -> Self {
        let mut module = Module { id: id.into(), kind: spec.kind.into(), params: BTreeMap::new(), sample: None, clips: Vec::new() };
        module.complete(spec);
        module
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
        spec.presets.iter().map(|p| p.name).find(|name| spec.preset(name).is_ok_and(|values| values.iter().all(|(p, v)| (self.get(p) - v).abs() < 1e-6)))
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
        }
    }
}

impl Project {
    pub fn module(&self, id: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.id == id)
    }

    /// Where the last clip ends, in steps.
    pub fn end(&self) -> f32 {
        self.modules.iter().flat_map(|m| &m.clips).map(Clip::end).fold(0.0, f32::max)
    }

    /// The channel of the desk that a module goes to, directly or through effects.
    pub fn channel_of(&self, id: &str) -> Option<&Module> {
        let mut at = id;
        // no longer than the rack, in case the cables go in circles
        for _ in 0..self.modules.len() {
            let mut next = self.cables.iter().filter(|c| c.from.module == at && c.to.port != "sidechain").map(|c| &c.to);
            let to = next.find(|to| self.signal(to, false) == Ok(SignalKind::Audio))?;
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
        if project.version < VERSION {
            return Err("the file is from before the song had a single sequencer (format 1), and it cannot be opened".into());
        }
        project.tempo = clean_tempo(project.tempo)?;
        project.swing = project.swing.clamp(0.0, 1.0);
        clean_loop(&project.looping)?;
        for (i, module) in project.modules.iter_mut().enumerate() {
            let spec = catalog::spec(&module.kind).ok_or_else(|| format!("module {i} is of an unknown kind: `{}`", module.kind))?;
            check_id(&module.id)?;
            module.complete(spec);
            module.settle()?;
            let numbers: std::collections::HashSet<_> = module.clips.iter().map(|c| c.clip).collect();
            if numbers.len() != module.clips.len() {
                return Err(format!("two clips of `{}` have the same number", module.id));
            }
        }
        let ids: std::collections::HashSet<_> = project.modules.iter().map(|m| &m.id).collect();
        if ids.len() != project.modules.len() {
            return Err("two modules have the same id".into());
        }
        if project.modules.iter().filter(|m| m.kind == "output").count() != 1 || project.module(OUT).is_none_or(|m| m.kind != "output") {
            return Err("a project needs exactly one output, called `out`".into());
        }
        for cable in std::mem::take(&mut project.cables) {
            project.connect(cable.from, cable.to)?;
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
        self.cables.retain(|c| c.to != to);
        self.cables.push(Cable { from, to });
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

pub fn clean_loop(l: &Loop) -> Result<(), String> {
    if l.start >= 0.0 && l.end <= 100_000.0 && l.end - l.start >= 1.0 { Ok(()) } else { Err("the loop has to last at least one step".into()) }
}

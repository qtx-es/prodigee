//! What is saved in a file: modules, cables and patterns.

use crate::catalog::{self, Param, SignalKind, Spec};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

pub const VERSION: u32 = 1;
/// The module that is always there, and where the sound leaves.
pub const OUT: &str = "out";
pub const PATTERNS: usize = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub tempo: f32,
    /// In the order of the rack, from top to bottom.
    pub modules: Vec<Module>,
    pub cables: Vec<Cable>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<Pattern>,
}

/// Times are in steps: sixteenth notes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
    pub steps: u32,
    pub notes: Vec<Note>,
}

impl Default for Pattern {
    fn default() -> Self {
        Pattern { steps: 16, notes: Vec::new() }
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
        let mut module = Module { id: id.into(), kind: spec.kind.into(), params: BTreeMap::new(), patterns: Vec::new() };
        module.complete(spec);
        module
    }

    /// Fills in what is missing, for files older than the module, and drops
    /// what the module no longer has.
    fn complete(&mut self, spec: &Spec) {
        self.params.retain(|key, _| spec.param(key).is_some());
        for p in spec.params {
            let value = self.params.entry(p.key.into()).or_insert(p.default);
            *value = if value.is_finite() { p.clean(*value) } else { p.default };
        }
        if spec.kind == "sequencer" {
            self.patterns.resize_with(PATTERNS, Pattern::default);
        } else {
            self.patterns.clear();
        }
    }

    /// Its kind was checked when it was added or loaded.
    pub fn spec(&self) -> &'static Spec {
        catalog::spec(&self.kind).expect("unknown kinds are refused when loading")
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
            modules: vec![Module::new(OUT, catalog::spec("output").expect("in the catalog"))],
            cables: Vec::new(),
        }
    }
}

impl Project {
    pub fn module(&self, id: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.id == id)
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
        project.version = VERSION;
        project.tempo = clean_tempo(project.tempo)?;
        for (i, module) in project.modules.iter_mut().enumerate() {
            let spec = catalog::spec(&module.kind).ok_or_else(|| format!("module {i} is of an unknown kind: `{}`", module.kind))?;
            check_id(&module.id)?;
            module.complete(spec);
            for pattern in &mut module.patterns {
                clean_pattern(pattern)?;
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

pub fn clean_pattern(pattern: &mut Pattern) -> Result<(), String> {
    if !(1..=128).contains(&pattern.steps) {
        return Err(format!("a pattern has from 1 to 128 steps, not {}", pattern.steps));
    }
    if pattern.notes.len() > 512 {
        return Err("a pattern has at most 512 notes".into());
    }
    for n in &mut pattern.notes {
        if !(n.step.is_finite() && n.len.is_finite() && n.vel.is_finite()) || n.step < 0.0 || n.step >= pattern.steps as f32 {
            return Err(format!("the note at step {} is outside of the pattern: steps go from 0 to {}", n.step, pattern.steps - 1));
        }
        n.pitch = n.pitch.min(127);
        n.len = n.len.clamp(0.05, pattern.steps as f32);
        n.vel = n.vel.clamp(0.01, 1.0);
    }
    pattern.notes.sort_by(|a, b| a.step.total_cmp(&b.step).then(a.pitch.cmp(&b.pitch)));
    Ok(())
}

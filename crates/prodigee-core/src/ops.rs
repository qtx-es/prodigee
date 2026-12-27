//! The only way to change a project. The person, through the panel, and the AI,
//! through its tool, use the same operations.

use crate::catalog::{self, Scale, Track};
use crate::project::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Add {
        kind: String,
        id: String,
        #[serde(default)]
        params: BTreeMap<String, Value>,
    },
    Remove { id: String },
    Set { id: String, params: BTreeMap<String, Value> },
    /// All the knobs to those of a preset.
    Preset { id: String, name: String },
    /// The take that a sampler plays; without it, none.
    Sample {
        id: String,
        #[serde(default)]
        take: Option<String>,
    },
    Connect { from: PortRef, to: PortRef },
    Disconnect { to: PortRef },
    /// Creates the clip, or changes what is given of one that exists.
    Clip {
        id: String,
        clip: u32,
        #[serde(default)]
        start: Option<f32>,
        #[serde(default)]
        len: Option<f32>,
        /// 0 so that it does not repeat.
        #[serde(default)]
        cycle: Option<f32>,
        #[serde(default)]
        notes: Option<Vec<Note>>,
        #[serde(default)]
        audio: Option<Sound>,
    },
    CopyClip { id: String, clip: u32, new: u32, start: f32 },
    RemoveClip { id: String, clip: u32 },
    Tempo { bpm: f32 },
    Swing { amount: f32 },
    Loop { on: bool, start: f32, end: f32 },
    Move { id: String, index: usize },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Number(f32),
    Name(String),
}

impl Op {
    pub fn set(id: &str, param: &str, value: f32) -> Op {
        Op::Set { id: id.into(), params: [(param.to_string(), Value::Number(value))].into() }
    }

    /// What it sets a parameter to, if it does and it is a number.
    pub fn number(&self, param: &str) -> Option<f32> {
        match self {
            Op::Set { params, .. } => match params.get(param)? {
                Value::Number(x) => Some(*x),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn connect(from: PortRef, to: PortRef) -> Op {
        Op::Connect { from, to }
    }
}

impl Project {
    /// All of them or none: if one fails the project stays as it was.
    pub fn apply(&mut self, ops: &[Op]) -> Result<(), String> {
        let mut next = self.clone();
        for (i, op) in ops.iter().enumerate() {
            next.apply_one(op).map_err(|e| format!("operation {i}: {e}. Nothing was changed"))?;
        }
        *self = next;
        Ok(())
    }

    fn position(&self, id: &str) -> Result<usize, String> {
        self.modules.iter().position(|m| m.id == id).ok_or_else(|| {
            let ids: Vec<_> = self.modules.iter().map(|m| m.id.as_str()).collect();
            format!("there is no module `{id}`; there are: {}", ids.join(", "))
        })
    }

    fn set(&mut self, id: &str, params: &BTreeMap<String, Value>) -> Result<(), String> {
        let at = self.position(id)?;
        let module = &mut self.modules[at];
        let spec = module.spec();
        for (key, value) in params {
            let p = spec.param(key).ok_or_else(|| {
                let keys: Vec<_> = spec.params.iter().map(|p| p.key).collect();
                format!("`{id}` ({}) has no parameter `{key}`; it has: {}", spec.kind, keys.join(", "))
            })?;
            let value = match (value, p.scale) {
                (Value::Number(n), _) if n.is_finite() => *n,
                (Value::Name(name), Scale::Choice(names)) => {
                    names.iter().position(|n| n == name).ok_or_else(|| format!("`{key}` is one of {}, not `{name}`", names.join(", ")))? as f32
                }
                _ => return Err(format!("`{key}` needs a number from {} to {}", p.min, p.max)),
            };
            module.params.insert(key.clone(), p.clean(value));
        }
        Ok(())
    }

    fn apply_one(&mut self, op: &Op) -> Result<(), String> {
        match op {
            Op::Add { kind, id, params } => {
                let spec = catalog::spec(kind).ok_or_else(|| {
                    let kinds: Vec<_> = catalog::CATALOG.iter().map(|s| s.kind).collect();
                    format!("there is no kind `{kind}`; there are: {}", kinds.join(", "))
                })?;
                check_id(id)?;
                if kind == "output" {
                    return Err("there is already an output, `out`".into());
                }
                if self.module(id).is_some() {
                    return Err(format!("there is already a module `{id}`"));
                }
                self.modules.push(Module::new(id, spec));
                self.set(id, params)
            }
            Op::Remove { id } => {
                let at = self.position(id)?;
                if id == OUT {
                    return Err("the output cannot be removed".into());
                }
                self.modules.remove(at);
                self.cables.retain(|c| c.from.module != *id && c.to.module != *id);
                Ok(())
            }
            Op::Set { id, params } => self.set(id, params),
            Op::Preset { id, name } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                for (p, value) in module.spec().preset(name)? {
                    module.params.insert(p.key.into(), value);
                }
                Ok(())
            }
            Op::Sample { id, take } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                if !module.spec().sampler {
                    return Err(format!("`{id}` ({}) does not play samples", module.kind));
                }
                module.sample = take.clone();
                Ok(())
            }
            Op::Connect { from, to } => self.connect(from.clone(), to.clone()),
            Op::Disconnect { to } => {
                self.signal(to, false)?;
                self.cables.retain(|c| c.to != *to);
                Ok(())
            }
            Op::Clip { id, clip, start, len, cycle, notes, audio } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                let had = |n: &Note| matches!(module.clip(*clip).map(|c| &c.content), Some(Content::Notes(old)) if old.contains(n));
                // a clip that was made shorter keeps the notes that do not fit
                let new: Vec<Note> = notes.iter().flatten().copied().filter(|n| !had(n)).collect();
                let content = match (notes, audio) {
                    (Some(_), Some(_)) => return Err("a clip has notes or audio, not both".into()),
                    (Some(notes), None) => Some(Content::Notes(notes.clone())),
                    (None, Some(sound)) => Some(Content::Audio(sound.clone())),
                    (None, None) => None,
                };
                if let Some(old) = module.clips.iter_mut().find(|c| c.clip == *clip) {
                    old.start = start.unwrap_or(old.start);
                    old.len = len.unwrap_or(old.len);
                    old.cycle = cycle.or(old.cycle);
                    if let Some(content) = content {
                        old.content = content;
                    }
                } else {
                    let (Some(start), Some(len), Some(content)) = (start, len, content) else {
                        let have: Vec<_> = module.clips.iter().map(|c| c.clip.to_string()).collect();
                        return Err(format!("`{id}` has no clip {clip} (it has: {}), and a new one needs start, len and its content", have.join(", ")));
                    };
                    module.clips.push(Clip { clip: *clip, start: *start, len: *len, cycle: *cycle, content });
                }
                if let Some(c) = module.clip(*clip)
                    && let Some(n) = new.iter().find(|n| n.step >= c.inside())
                {
                    return Err(format!("the note at step {} is outside of clip {clip}, whose content lasts {} steps: they count from the start of the clip", n.step, c.inside()));
                }
                module.settle()
            }
            Op::CopyClip { id, clip, new, start } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                let mut copy = module.clip(*clip).ok_or_else(|| format!("`{id}` has no clip {clip}"))?.clone();
                if module.clip(*new).is_some() {
                    return Err(format!("`{id}` already has a clip {new}"));
                }
                (copy.clip, copy.start) = (*new, *start);
                module.clips.push(copy);
                module.settle()
            }
            Op::RemoveClip { id, clip } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                module.clip(*clip).ok_or_else(|| format!("`{id}` has no clip {clip}"))?;
                module.clips.retain(|c| c.clip != *clip);
                Ok(())
            }
            Op::Swing { amount } => {
                if !amount.is_finite() {
                    return Err("the swing goes from 0 to 1".into());
                }
                self.swing = amount.clamp(0.0, 1.0);
                Ok(())
            }
            Op::Loop { on, start, end } => {
                let looping = Loop { on: *on, start: *start, end: *end };
                clean_loop(&looping)?;
                self.looping = looping;
                Ok(())
            }
            Op::Tempo { bpm } => {
                self.tempo = clean_tempo(*bpm)?;
                Ok(())
            }
            Op::Move { id, index } => {
                let module = { let at = self.position(id)?; self.modules.remove(at) };
                self.modules.insert((*index).min(self.modules.len()), module);
                Ok(())
            }
        }
    }

    /// What the panel does when a module is added by hand: gives it a free id
    /// and, if it makes sound by itself, its channel in the desk.
    pub fn ops_to_add(&self, kind: &str) -> Vec<Op> {
        let Some(spec) = catalog::spec(kind) else { return Vec::new() };
        let free = |id: &String| self.module(id).is_none() && self.module(&format!("{id}_ch")).is_none();
        let id = (1..).map(|n| format!("{kind}{n}")).find(free).expect("numbers do not end");
        let add = |kind: &str, id: &str| Op::Add { kind: kind.into(), id: id.into(), params: BTreeMap::new() };
        let mut ops = vec![add(kind, &id)];
        if spec.track != Track::None {
            let channel = format!("{id}_ch");
            ops.push(add("channel", &channel));
            ops.push(Op::connect(PortRef::new(&id, "out"), PortRef::new(&channel, "in")));
        }
        ops
    }

    /// Adds an effect at the end of what a track goes through, just before its
    /// channel. With `out`, at the end of the insert of the master. Nothing if it
    /// is not an effect or the track has no channel.
    pub fn ops_to_insert(&self, kind: &str, track: &str) -> Vec<Op> {
        let effect = |s: &catalog::Spec| {
            let first = |ports: &[catalog::Port], key| ports.iter().any(|p| p.key == key && p.signal == catalog::SignalKind::Audio);
            s.track == Track::None && s.place == catalog::Place::Rack && first(s.inputs, "in") && first(s.outputs, "out")
        };
        if !catalog::spec(kind).is_some_and(effect) {
            return Vec::new();
        }
        let cable = if track == OUT {
            let to = PortRef::new(OUT, "insert_return");
            Some(self.cable_to(OUT, "insert_return").cloned().unwrap_or(Cable { from: PortRef::new(OUT, "insert_send"), to }))
        } else {
            self.channel_of(track).and_then(|c| self.cable_to(&c.id, "in")).cloned()
        };
        let Some(cable) = cable else { return Vec::new() };
        let mut ops = self.ops_to_add(kind);
        let Some(Op::Add { id, .. }) = ops.first() else { return Vec::new() };
        let id = id.clone();
        ops.push(Op::connect(cable.from.clone(), PortRef::new(&id, "in")));
        ops.push(Op::connect(PortRef::new(&id, "out"), cable.to.clone()));
        if let Some(at) = self.modules.iter().position(|m| m.id == cable.from.module) {
            // those of the master, over it
            ops.push(Op::Move { id, index: if cable.from.module == OUT { at } else { at + 1 } });
        }
        ops
    }

    /// Takes with it its channel, if nothing else uses it. When it is an effect,
    /// what came in goes on to where it went.
    pub fn ops_to_remove(&self, id: &str) -> Vec<Op> {
        let mut ops = vec![Op::Remove { id: id.into() }];
        if let Some(source) = self.cable_to(id, "in") {
            let next = self.cables.iter().filter(|c| c.from == PortRef::new(id, "out") && c.to.module != source.from.module);
            let healed: Vec<Op> = next.map(|c| Op::connect(source.from.clone(), c.to.clone())).collect();
            if !healed.is_empty() {
                ops.extend(healed);
                return ops;
            }
        }
        for c in self.cables.iter().filter(|c| c.from.module == id && c.to.port == "in") {
            if self.module(&c.to.module).is_some_and(|m| m.kind == "channel") {
                ops.push(Op::Remove { id: c.to.module.clone() });
            }
        }
        ops
    }

    /// Makes room in a track, as when recording over what there was.
    pub fn ops_to_clear(&self, id: &str, from: f32, to: f32) -> Vec<Op> {
        let mut project = self.clone();
        let mut all = Vec::new();
        for at in [from, to] {
            let clips: Vec<u32> = project.module(id).into_iter().flat_map(|m| &m.clips).map(|c| c.clip).collect();
            for clip in clips {
                let ops = project.ops_to_split(id, clip, at);
                if project.apply(&ops).is_ok() {
                    all.extend(ops);
                }
            }
        }
        let inside = |c: &&Clip| c.start >= from - 0.06 && c.end() <= to + 0.06;
        all.extend(project.module(id).into_iter().flat_map(|m| &m.clips).filter(inside).map(|c| Op::RemoveClip { id: id.into(), clip: c.clip }));
        all
    }

    /// Cuts a clip in two at a step of the song.
    pub fn ops_to_split(&self, id: &str, clip: u32, at: f32) -> Vec<Op> {
        let Some((module, c)) = self.module(id).and_then(|m| Some((m, m.clip(clip)?))) else { return Vec::new() };
        let first = at - c.start;
        if first <= 0.05 || first >= c.len - 0.05 {
            return Vec::new();
        }
        let new = module.free_clip();
        let part = |clip, start, len, content: Content| {
            let (notes, audio) = match content {
                Content::Notes(n) => (Some(n), None),
                Content::Audio(a) => (None, Some(a)),
            };
            Op::Clip { id: id.into(), clip, start: Some(start), len: Some(len), cycle: Some(c.cycle.unwrap_or(0.0)), notes, audio }
        };
        let second = match &c.content {
            Content::Audio(s) => {
                let seconds = first % c.inside() * 15.0 / self.tempo;
                Content::Audio(Sound { offset: s.offset + seconds, ..s.clone() })
            }
            Content::Notes(notes) => {
                // what repeats is turned around, so that it goes on where it was
                let turn = |n: &Note| if c.cycle.is_some() { (n.step - first).rem_euclid(c.inside()) } else { n.step - first };
                let inside = |n: &&Note| c.cycle.is_none_or(|cycle| n.step < cycle);
                let notes = notes.iter().filter(inside).map(|n| Note { step: turn(n), ..*n });
                Content::Notes(notes.filter(|n| n.step >= 0.0 && n.step < c.cycle.unwrap_or(c.len - first)).collect())
            }
        };
        if matches!(c.content, Content::Audio(_)) && c.cycle.is_some() {
            // a repeated take cannot start in the middle: each half keeps its whole turns
            return Vec::new();
        }
        vec![Op::Clip { id: id.into(), clip, start: None, len: Some(first), cycle: None, notes: None, audio: None }, part(new, at, c.len - first, second)]
    }
}

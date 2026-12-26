//! The only way to change a project. The person, through the panel, and the AI,
//! through its tool, use the same operations.

use crate::catalog::{self, Scale, SignalKind};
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
    Connect { from: PortRef, to: PortRef },
    Disconnect { to: PortRef },
    Pattern {
        id: String,
        #[serde(default)]
        slot: usize,
        steps: u32,
        notes: Vec<Note>,
    },
    Tempo { bpm: f32 },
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
            Op::Connect { from, to } => self.connect(from.clone(), to.clone()),
            Op::Disconnect { to } => {
                self.signal(to, false)?;
                self.cables.retain(|c| c.to != *to);
                Ok(())
            }
            Op::Pattern { id, slot, steps, notes } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                if module.patterns.is_empty() {
                    return Err(format!("`{id}` is a {}, only a sequencer has patterns", module.kind));
                }
                let mut pattern = Pattern { steps: *steps, notes: notes.clone() };
                clean_pattern(&mut pattern)?;
                *module.patterns.get_mut(*slot).ok_or_else(|| format!("slots go from 0 to {}", PATTERNS - 1))? = pattern;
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
    /// and plugs its cables where they usually go.
    pub fn ops_to_add(&self, kind: &str) -> Vec<Op> {
        let Some(spec) = catalog::spec(kind) else { return Vec::new() };
        let id = (1..).map(|n| format!("{kind}{n}")).find(|id| self.module(id).is_none()).expect("numbers do not end");
        let mut ops = vec![Op::Add { kind: kind.into(), id: id.clone(), params: BTreeMap::new() }];
        let free = |signal: SignalKind, only: &dyn Fn(&Module) -> bool| {
            self.modules.iter().filter(|m| only(m)).find_map(|m| {
                let port = m.spec().inputs.iter().find(|p| p.signal == signal && self.cable_to(&m.id, p.key).is_none())?;
                Some(PortRef::new(&m.id, port.key))
            })
        };
        // effects wait for the person to say where they go
        let source = !spec.inputs.iter().any(|p| p.signal == SignalKind::Audio);
        let target = match spec.outputs.first().map(|p| p.signal) {
            Some(SignalKind::Notes) => free(SignalKind::Notes, &|_| true),
            Some(SignalKind::Audio) if kind == "mixer" => free(SignalKind::Audio, &|m| m.id == OUT),
            Some(SignalKind::Audio) if source => free(SignalKind::Audio, &|m| m.kind == "mixer").or_else(|| free(SignalKind::Audio, &|m| m.id == OUT)),
            _ => None,
        };
        if let Some(to) = target {
            ops.push(Op::connect(PortRef::new(&id, spec.outputs[0].key), to));
        }
        ops
    }
}

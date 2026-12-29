//! The only way to change a project. The person, through the panel, and the AI,
//! through its tool, use the same operations.

use crate::lyrics::{Tongue, Word};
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
    /// What a plugin keeps, as it gave it, in base 64.
    State { id: String, state: std::sync::Arc<str> },
    /// The take that a sampler plays; without it, none.
    Sample {
        id: String,
        #[serde(default)]
        take: Option<String>,
    },
    /// All the samples of a module that plays many: these take the place of
    /// those that it had.
    Zones { id: String, zones: Vec<Zone> },
    /// A sound of the library of recorded instruments, with its knobs.
    Library { id: String, sound: String },
    /// The words of a clip, a syllable for each note in the order in which they
    /// start. What is left over is not sung, and the notes that are left over
    /// say nothing.
    Sing { id: String, clip: u32, text: String },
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
    /// The look of a clip and whether it sounds, only what is given. An empty
    /// name or a color of 255 takes it away.
    Mark {
        id: String,
        clip: u32,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        color: Option<u8>,
        #[serde(default)]
        mute: Option<bool>,
    },
    /// The same for a module and its track, and how it plays its notes.
    Track {
        id: String,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        color: Option<u8>,
        #[serde(default)]
        groove: Option<Groove>,
    },
    /// A channel goes to another one, which is then their group, or to the master.
    Route {
        id: String,
        #[serde(default)]
        to: Option<String>,
    },
    /// The tempo of the whole song. It takes away its curve.
    Tempo { bpm: f32 },
    /// The tempo along the song; without points it does not change.
    Tempos { points: Vec<Point> },
    /// All the changes of the bars.
    Meters { meters: Vec<Meter> },
    /// All the names of moments of the song.
    Markers { markers: Vec<Marker> },
    Swing { amount: f32 },
    /// Makes a block, or changes what is given of one that exists.
    Block {
        block: u32,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        color: Option<u8>,
        #[serde(default)]
        len: Option<f32>,
    },
    CopyBlock { block: u32, new: u32 },
    RemoveBlock { block: u32 },
    /// A new block with what the tracks have in a part of the song.
    GatherBlock { block: u32, from: f32, to: f32 },
    /// The tracks have the clips of a block from here on; without it, those of
    /// the song.
    Look {
        #[serde(default)]
        block: Option<u32>,
    },
    /// Puts a block in the song, or changes what is given of one of its places.
    Place {
        place: u32,
        #[serde(default)]
        block: Option<u32>,
        #[serde(default)]
        start: Option<f32>,
        #[serde(default)]
        len: Option<f32>,
        #[serde(default)]
        offset: Option<f32>,
        #[serde(default)]
        mute: Option<Vec<String>>,
    },
    Unplace { place: u32 },
    /// Whether the blocks sound in the song.
    Blocks { on: bool },
    Loop { on: bool, start: f32, end: f32 },
    Move { id: String, index: usize },
    /// The song moves a knob. These points take the place of those that there
    /// were from `from` to `to`, or of all; without points, they are taken away.
    Automate {
        id: String,
        param: String,
        points: Vec<Dot>,
        #[serde(default)]
        from: Option<f32>,
        #[serde(default)]
        to: Option<f32>,
    },
    /// A knob of a MIDI controller moves one of the rack.
    Control(Control),
    Uncontrol { id: String, param: String },
    /// A knob of a module `knobs` moves one of another. The values can be names.
    Link { id: String, param: String, to: String, key: String, low: Value, high: Value },
    Unlink { to: String, key: String },
}

/// A point of a lane, which can say the name of a choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dot {
    pub step: f32,
    pub value: Value,
}

impl From<Point> for Dot {
    fn from(p: Point) -> Dot {
        Dot { step: p.step, value: Value::Number(p.value) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Number(f32),
    Name(String),
}

impl Value {
    fn of(&self, p: &catalog::Param) -> Result<f32, String> {
        let value = match (self, p.scale) {
            (Value::Number(n), _) if n.is_finite() => *n,
            (Value::Name(name), Scale::Choice(names)) => {
                names.iter().position(|n| n == name).ok_or_else(|| format!("`{}` is one of {}, not `{name}`", p.key, names.join(", ")))? as f32
            }
            _ => return Err(format!("`{}` needs a number from {} to {}", p.key, p.min, p.max)),
        };
        Ok(p.clean(value))
    }
}

impl Op {
    /// Takes the place of what a lane had between two moments.
    pub fn automate(id: &str, param: &str, points: &[Point], between: Option<(f32, f32)>) -> Op {
        let points = points.iter().map(|p| Dot::from(*p)).collect();
        Op::Automate { id: id.into(), param: param.into(), points, from: between.map(|b| b.0), to: between.map(|b| b.1) }
    }

    pub fn place(place: u32, block: u32, start: f32, len: f32) -> Op {
        Op::Place { place, block: Some(block), start: Some(start), len: Some(len), offset: None, mute: None }
    }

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

pub(crate) fn look(name: &mut Option<String>, color: &mut Option<u8>, new: &Option<String>, paint: &Option<u8>) {
    if let Some(new) = new {
        *name = Some(clean_name(new)).filter(|n| !n.is_empty());
    }
    if let Some(paint) = paint {
        *color = Some(*paint).filter(|c| *c < COLORS);
    }
}

/// How a text is cut: by its own language, and if it could be any, by that of who sings.
fn tongue(sings: bool, voice: f32, text: &str) -> Tongue {
    crate::lyrics::guess(text.split_whitespace()).unwrap_or(if sings { crate::voice::tongue(voice as f64) } else { Tongue::Spanish })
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
            module.params.insert(key.clone(), value.of(p)?);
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
                let mut module = Module::new(id, spec);
                if kind == "real_guitar" {
                    // a new one is played by somebody; those of old songs say nothing, and go on as they were
                    module.params.insert("person".into(), 1.0);
                }
                self.modules.push(module);
                self.set(id, params)
            }
            Op::Remove { id } => {
                let at = self.position(id)?;
                if id == OUT {
                    return Err("the output cannot be removed".into());
                }
                self.modules.remove(at);
                self.cables.retain(|c| c.from.module != *id && c.to.module != *id);
                self.controls.retain(|c| c.id != *id);
                self.links.retain(|l| l.id != *id && l.to != *id);
                self.forget_in_blocks(id);
                for m in self.modules.iter_mut().filter(|m| m.route.as_ref() == Some(id)) {
                    m.route = None;
                }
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
            Op::State { id, state } => {
                let at = self.position(id)?;
                let plugin = self.modules[at].plugin.as_mut().ok_or_else(|| format!("`{id}` is not a plugin"))?;
                plugin.state.clone_from(state);
                Ok(())
            }
            Op::Sample { id, take } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                if module.spec().zones > 0 {
                    module.zones = take.iter().map(|take| Zone { take: take.clone(), ..Zone::default() }).collect();
                    return Ok(());
                }
                if !module.spec().sampler {
                    return Err(format!("`{id}` ({}) does not play samples", module.kind));
                }
                module.sample = take.clone();
                Ok(())
            }
            Op::Zones { id, zones } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                let most = module.spec().zones;
                if most == 0 {
                    return Err(format!("`{id}` ({}) does not play many samples", module.kind));
                }
                if zones.len() > most {
                    return Err(format!("`{id}` ({}) has room for {most} samples", module.kind));
                }
                module.zones = zones.iter().cloned().map(Zone::tidy).collect();
                Ok(())
            }
            Op::Library { id, sound } => {
                let at = self.position(id)?;
                crate::library::put(&mut self.modules[at], sound)
            }
            Op::Sing { id, clip, text } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                let voice = module.params.get("voice").copied().unwrap_or(0.0);
                let tongue = tongue(module.kind == "singer", voice, text);
                let have: Vec<_> = module.clips.iter().map(|c| c.clip.to_string()).collect();
                let Some(Content::Notes(notes)) = module.clips.iter_mut().find(|c| c.clip == *clip).map(|c| &mut c.content) else {
                    return Err(format!("`{id}` has no clip {clip} with notes (it has: {})", have.join(", ")));
                };
                let mut words = crate::lyrics::syllables(text, tongue).into_iter();
                let mut order: Vec<usize> = (0..notes.len()).collect();
                order.sort_by(|a, b| notes[*a].step.total_cmp(&notes[*b].step));
                let (mut last, mut word) = (f32::NEG_INFINITY, Word::default());
                for i in order {
                    // those of a chord say the same
                    if notes[i].step - last > 0.01 {
                        (last, word) = (notes[i].step, words.next().unwrap_or_default());
                    }
                    notes[i].word = word;
                }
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
                    module.clips.push(Clip { clip: *clip, start: *start, len: *len, cycle: *cycle, name: None, color: None, mute: false, content });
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
            Op::Mark { id, clip, name, color, mute } => {
                let at = self.position(id)?;
                let c = self.modules[at].clips.iter_mut().find(|c| c.clip == *clip).ok_or_else(|| format!("`{id}` has no clip {clip}"))?;
                look(&mut c.name, &mut c.color, name, color);
                c.mute = mute.unwrap_or(c.mute);
                Ok(())
            }
            Op::Track { id, name, color, groove } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                look(&mut module.name, &mut module.color, name, color);
                module.groove = groove.map_or(module.groove, Groove::tidy);
                Ok(())
            }
            Op::Route { id, to } => {
                let at = self.position(id)?;
                let mut next = to.as_ref().filter(|to| *to != OUT);
                for id in [Some(id), next].into_iter().flatten() {
                    if self.modules[self.position(id)?].kind != "channel" {
                        return Err(format!("`{id}` is not a channel of the desk"));
                    }
                }
                let to = next.cloned();
                while let Some(now) = next {
                    if now == id {
                        return Err(format!("`{id}` would go to itself"));
                    }
                    next = self.module(now).and_then(|m| m.route.as_ref());
                }
                self.modules[at].route = to;
                Ok(())
            }
            Op::Tempos { .. } | Op::Meters { .. } | Op::Markers { .. } if self.aside.is_some() => Err("the names, the bars and the curve of the tempo are of the song, and what is looked at is a block: go back to the song first".into()),
            Op::Block { block, name, color, len } => self.set_block(*block, name, *color, *len),
            Op::CopyBlock { block, new } => self.copy_block(*block, *new),
            Op::RemoveBlock { block } => self.remove_block(*block),
            Op::GatherBlock { block, from, to } => self.gather_block(*block, *from, *to),
            Op::Look { block } => self.look(*block),
            Op::Place { place, block, start, len, offset, mute } => {
                let old = self.placed.iter().find(|p| p.place == *place).cloned();
                let (Some(block), Some(start), Some(len)) = (block.or(old.as_ref().map(|o| o.block)), start.or(old.as_ref().map(|o| o.start)), len.or(old.as_ref().map(|o| o.len))) else {
                    return Err(format!("no block is in the place {place}, and a new one needs block, start and len"));
                };
                let offset = offset.or(old.as_ref().map(|o| o.offset)).unwrap_or(0.0);
                let mute = mute.clone().or(old.map(|o| o.mute)).unwrap_or_default();
                self.set_place(crate::blocks::Placed { place: *place, block, start, len, offset, mute })
            }
            Op::Unplace { place } => {
                let many = self.placed.len();
                self.placed.retain(|p| p.place != *place);
                if self.placed.len() == many { Err(format!("no block is in the place {place}")) } else { Ok(()) }
            }
            Op::Blocks { on } => {
                self.blocks_off = !on;
                Ok(())
            }
            Op::Tempos { points } => {
                self.tempos = clean_tempos(points)?;
                Ok(())
            }
            Op::Meters { meters } => {
                self.meters = clean_meters(meters)?;
                Ok(())
            }
            Op::Markers { markers } => {
                self.markers = clean_markers(markers)?;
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
                self.forget_tempos();
                Ok(())
            }
            Op::Automate { id, param, points, from, to } => {
                let at = self.position(id)?;
                let module = &mut self.modules[at];
                let spec = module.spec();
                let p = spec.param(param).ok_or_else(|| format!("`{id}` ({}) has no parameter `{param}`", spec.kind))?;
                if !spec.movable(p) {
                    return Err(format!("the song cannot move `{param}` of `{id}`: it changes how late its sound is"));
                }
                let (from, to) = (from.unwrap_or(0.0), to.unwrap_or(f32::INFINITY));
                let points = points.iter().map(|d| Ok(Point { step: if d.step.is_finite() { d.step } else { return Err("a point has no step".to_string()) }, value: d.value.of(p)? })).collect::<Result<Vec<_>, _>>()?;
                let lane = module.lanes.entry(param.clone()).or_default();
                lane.retain(|p| p.step < from || p.step > to);
                lane.extend(points);
                if lane.len() > 20_000 {
                    return Err("a lane has at most 20000 points".into());
                }
                module.settle_lane(param);
                Ok(())
            }
            Op::Link { id, param, to, key, low, high } => {
                let module = self.module(to).ok_or_else(|| format!("there is no module `{to}`"))?;
                let p = module.spec().param(key).ok_or_else(|| format!("`{to}` ({}) has no parameter `{key}`", module.kind))?;
                let (low, high) = (low.of(p)?, high.of(p)?);
                self.set_link(crate::project::Link { id: id.clone(), param: param.clone(), to: to.clone(), key: key.clone(), low, high })
            }
            Op::Unlink { to, key } => {
                self.links.retain(|l| l.to != *to || l.key != *key);
                Ok(())
            }
            Op::Control(control) => self.set_control(control.clone()),
            Op::Uncontrol { id, param } => {
                self.controls.retain(|c| (&c.id, &c.param) != (id, param));
                Ok(())
            }
            Op::Move { id, index } => {
                let module = { let at = self.position(id)?; self.modules.remove(at) };
                self.modules.insert((*index).min(self.modules.len()), module);
                Ok(())
            }
        }
    }

    /// A track and what goes with it in the rack: the players just before that
    /// feed it, and what comes just after along its cables.
    fn train(&self, at: usize) -> std::ops::Range<usize> {
        let tied = |from: &str, to: &str| self.cables.iter().any(|c| c.from.module == from && c.to.module == to);
        // all that its sound goes through, in whatever order they are in the rack
        let mut after = vec![self.modules[at].id.as_str()];
        let mut k = 0;
        while k < after.len() {
            let from = after[k];
            for c in self.cables.iter().filter(|c| c.from.module == from && c.to.port != "sidechain") {
                if !after.contains(&c.to.module.as_str()) {
                    after.push(&c.to.module);
                }
            }
            k += 1;
        }
        let goes = |m: &Module| m.id != OUT && m.spec().track == Track::None && after.contains(&m.id.as_str());
        let (mut start, mut end) = (at, at + 1);
        while self.modules.get(end).is_some_and(goes) {
            end += 1;
        }
        while start > 0 && self.modules[start - 1].spec().player() && tied(&self.modules[start - 1].id, &self.modules[start].id) {
            start -= 1;
        }
        start..end
    }

    /// Takes a track, with its chain, before another one, or after all of them.
    pub fn ops_to_move_track(&self, id: &str, before: Option<&str>) -> Vec<Op> {
        let place = |id: &str| self.modules.iter().position(|m| m.id == id);
        let Some(from) = place(id).map(|at| self.train(at)) else { return Vec::new() };
        let to = match before {
            Some(other) => place(other).map(|at| self.train(at).start),
            None => self.modules.iter().rposition(|m| m.spec().track != Track::None).map(|at| self.train(at).end),
        };
        let Some(to) = to.filter(|to| *to < from.start || *to > from.end) else { return Vec::new() };
        self.modules[from.clone()].iter().enumerate().map(|(k, m)| Op::Move { id: m.id.clone(), index: if to < from.start { to + k } else { to - 1 } }).collect()
    }

    /// The syllables of a text that have no note in a clip, or with less than 0
    /// the notes that are left without any.
    pub fn spare_syllables(&self, id: &str, clip: u32, text: &str) -> Option<i32> {
        let module = self.module(id)?;
        let Content::Notes(notes) = &module.clips.iter().find(|c| c.clip == clip)?.content else { return None };
        let tongue = tongue(module.kind == "singer", module.params.get("voice").copied().unwrap_or(0.0), text);
        let mut steps: Vec<f32> = notes.iter().map(|n| n.step).collect();
        steps.sort_by(f32::total_cmp);
        // those of a chord say the same
        let (mut last, mut places) = (f32::NEG_INFINITY, 0);
        for step in steps {
            if step - last > 0.01 {
                (last, places) = (step, places + 1);
            }
        }
        Some(crate::lyrics::syllables(text, tongue).len() as i32 - places)
    }

    /// What the panel does when a module is added by hand: gives it a free id
    /// and, if it makes sound by itself, its channel in the desk.
    pub fn ops_to_add(&self, kind: &str) -> Vec<Op> {
        let title = catalog::spec(kind).filter(|s| s.plugin.is_some()).map(|s| slug(s.title));
        self.ops_to_add_as(kind, title.as_deref().unwrap_or(kind))
    }

    /// The same, with a name that starts so.
    pub fn ops_to_add_as(&self, kind: &str, stem: &str) -> Vec<Op> {
        let Some(spec) = catalog::spec(kind) else { return Vec::new() };
        let free = |id: &String| self.module(id).is_none() && self.module(&format!("{id}_ch")).is_none();
        // a name that ends in a number keeps it apart: drums_808_1
        let gap = if stem.ends_with(|c: char| c.is_ascii_digit()) { "_" } else { "" };
        let id = (1..).map(|n| format!("{stem}{gap}{n}")).find(free).expect("numbers do not end");
        let add = |kind: &str, id: &str| Op::Add { kind: kind.into(), id: id.into(), params: BTreeMap::new() };
        let mut ops = vec![add(kind, &id)];
        if spec.track != Track::None && spec.outputs.iter().any(|p| p.key == "out") {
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
        if catalog::spec(kind).is_some_and(|s| s.player()) {
            return self.ops_to_play_through(kind, track);
        }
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

    /// An effect in the send `n` of the desk, after those that it has, and back by its
    /// return. It gives only what it makes: the sound as it was is in the channels.
    pub fn ops_to_share(&self, kind: &str, n: usize) -> Vec<Op> {
        let Some(spec) = catalog::spec(kind) else { return Vec::new() };
        let audio = |ports: &[catalog::Port], key| ports.iter().any(|p| p.key == key && p.signal == catalog::SignalKind::Audio);
        if spec.track != Track::None || spec.place != catalog::Place::Rack || !audio(spec.inputs, "in") || !audio(spec.outputs, "out") {
            return Vec::new();
        }
        let back = PortRef::new(OUT, &format!("return{n}"));
        let from = self.cable_to(OUT, &back.port).map_or(PortRef::new(OUT, &format!("send{n}")), |c| c.from.clone());
        let mut ops = self.ops_to_add(kind);
        let Some(Op::Add { id, .. }) = ops.first().cloned() else { return Vec::new() };
        if spec.plugin.is_none() && spec.param("mix").is_some() {
            ops.push(Op::set(&id, "mix", 1.0));
        }
        ops.push(Op::connect(from, PortRef::new(&id, "in")));
        ops.push(Op::connect(PortRef::new(&id, "out"), back));
        ops.push(Op::Move { id: OUT.into(), index: usize::MAX });
        ops
    }

    /// A new audio track that is ready to record what a channel gives.
    pub fn ops_to_record_from(&self, channel: &str) -> Vec<Op> {
        let mut ops = self.ops_to_add("audio");
        let Some(Op::Add { id, .. }) = ops.first().cloned() else { return Vec::new() };
        ops.push(Op::connect(if channel == OUT { PortRef::new(OUT, "insert_send") } else { PortRef::new(channel, "out") }, PortRef::new(&id, "in")));
        ops.push(Op::set(&id, "rec", 1.0));
        ops.push(Op::Move { id: OUT.into(), index: usize::MAX });
        ops
    }

    /// The last equalizer that a channel has before it.
    pub fn equalizer_of(&self, channel: &str) -> Option<&Module> {
        let mut at = self.module(channel)?;
        for _ in 0..self.modules.len() {
            let port = if at.id == OUT { "insert_return" } else { "in" };
            at = self.module(&self.cable_to(&at.id, port)?.from.module)?;
            if at.kind == "equalizer" {
                return Some(at);
            }
        }
        None
    }

    /// An equalizer just before a channel, or in the master.
    pub fn ops_to_equalize(&self, channel: &str) -> Vec<Op> {
        if channel == OUT {
            return self.ops_to_insert("equalizer", OUT);
        }
        let Some(from) = self.cable_to(channel, "in").map(|c| c.from.clone()) else { return Vec::new() };
        let mut ops = self.ops_to_add("equalizer");
        let Some(Op::Add { id, .. }) = ops.first().cloned() else { return Vec::new() };
        let at = self.modules.iter().position(|m| m.id == from.module).map_or(usize::MAX, |i| i + 1);
        ops.extend([Op::connect(from, PortRef::new(&id, "in")), Op::connect(PortRef::new(&id, "out"), PortRef::new(channel, "in")), Op::Move { id, index: at }]);
        ops
    }

    /// Adds a player just before an instrument, after the others that it has.
    fn ops_to_play_through(&self, kind: &str, track: &str) -> Vec<Op> {
        let Some(instrument) = self.instrument_of(track) else { return Vec::new() };
        let mut ops = self.ops_to_add(kind);
        let Some(Op::Add { id, .. }) = ops.first() else { return Vec::new() };
        let id = id.clone();
        let mut at = &instrument.id;
        if let Some(cable) = self.cable_to(at, "notes") {
            at = &cable.from.module;
            ops.push(Op::connect(cable.from.clone(), PortRef::new(&id, "notes")));
        }
        ops.push(Op::connect(PortRef::new(&id, "notes"), PortRef::new(&instrument.id, "notes")));
        let at = self.modules.iter().position(|m| m.id == *at).unwrap_or(0);
        ops.push(Op::Move { id, index: if at < self.modules.len() && self.modules[at].id != instrument.id { at + 1 } else { at } });
        ops
    }

    /// Changes a player with the one that it has before. Nothing if it is the first.
    pub fn ops_to_play_sooner(&self, id: &str) -> Vec<Op> {
        let Some(before) = self.cable_to(id, "notes").map(|c| &c.from.module) else { return Vec::new() };
        let notes = |id: &str| PortRef::new(id, "notes");
        let mut ops = match self.cable_to(before, "notes") {
            Some(first) => vec![Op::connect(first.from.clone(), notes(id))],
            None => vec![Op::Disconnect { to: notes(id) }],
        };
        ops.push(Op::Disconnect { to: notes(before) });
        ops.extend(self.cables.iter().filter(|c| c.from == notes(id)).map(|c| Op::connect(notes(before), c.to.clone())));
        ops.push(Op::connect(notes(id), notes(before)));
        if let Some(index) = self.modules.iter().position(|m| m.id == *before) {
            ops.push(Op::Move { id: id.into(), index });
        }
        ops
    }

    /// Takes with it its channel, if nothing else uses it. When it is an effect,
    /// what came in goes on to where it went.
    pub fn ops_to_remove(&self, id: &str) -> Vec<Op> {
        let mut ops = vec![Op::Remove { id: id.into() }];
        if self.module(id).is_some_and(|m| m.spec().player()) {
            if let Some(source) = self.cable_to(id, "notes") {
                let next = self.cables.iter().filter(|c| c.from.module == id);
                ops.extend(next.map(|c| Op::connect(source.from.clone(), c.to.clone())));
            }
            return ops;
        }
        // the players that were only for it
        let alone = |p: &&&Module| self.cables.iter().filter(|c| c.from.module == p.id).count() == 1;
        ops.extend(self.players(id).iter().rev().take_while(alone).map(|p| Op::Remove { id: p.id.clone() }));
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
                let time = self.time();
                let seconds = time.seconds(at as f64) - time.seconds(c.start as f64);
                Content::Audio(Sound { fade_in: 0.0, ..s.later(seconds as f32) })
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
        let audio = if let Content::Audio(s) = &c.content { Some(Sound { fade_out: 0.0, ..s.clone() }) } else { None };
        let mut ops = vec![Op::Clip { id: id.into(), clip, start: None, len: Some(first), cycle: None, notes: None, audio }, part(new, at, c.len - first, second)];
        if c.name.is_some() || c.color.is_some() || c.mute {
            ops.push(Op::Mark { id: id.into(), clip: new, name: c.name.clone(), color: c.color, mute: Some(c.mute) });
        }
        ops
    }
}

/// An id out of the name of a plugin.
fn slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.get(..18).unwrap_or(&out).trim_end_matches(|c: char| c == '_' || c.is_ascii_digit());
    // `3BandEQ` cannot start by its number
    match out.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_') {
        "" => "plugin".into(),
        name => name.into(),
    }
}

//! Turns a project into sound, in blocks of 64 samples.
//!
//! A `Plan` is the project ready to play. It is built outside of the audio
//! thread; when it arrives, the modules that were already sounding move into it
//! with their voices and echoes. Nothing here allocates while it plays.

use crate::catalog::{Scale, SignalKind};
use crate::dsp::pole;
use crate::project::{OUT, Pattern, Project};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub const BLOCK: usize = 64;
const MAX_EVENTS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteEvent {
    /// Sample of the block at which it happens.
    pub at: usize,
    pub pitch: u8,
    /// 0 is the end of the note.
    pub vel: f32,
}

/// What an output gives in a block. A CV goes in `l`.
pub struct Signal {
    pub l: [f32; BLOCK],
    pub r: [f32; BLOCK],
    pub notes: Vec<NoteEvent>,
}

impl Signal {
    fn new() -> Self {
        Signal { l: [0.0; BLOCK], r: [0.0; BLOCK], notes: Vec::with_capacity(MAX_EVENTS) }
    }

    pub fn note(&mut self, event: NoteEvent) {
        if self.notes.len() < MAX_EVENTS {
            self.notes.push(event);
        }
    }
}

pub struct Context<'a> {
    pub sr: f32,
    pub playing: bool,
    /// Where the song is, in steps, when the block starts and when it ends.
    pub from: f64,
    pub to: f64,
    pub step_seconds: f32,
    pub patterns: &'a [Pattern],
}

pub trait Processor: Send {
    /// `p` are the parameters in the order of the catalog. It has to fill every
    /// audio and CV output; `notes` arrive empty.
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]);
    /// The source of its notes changed: let go of the ones that are held.
    fn release(&mut self) {}
    /// Plays a note asked for from the panel.
    fn preview(&mut self, _pitch: u8) {}
}

pub struct Inputs<'a> {
    before: &'a [Node],
    after: &'a [Node],
    wires: &'a [Option<(usize, usize)>],
}

impl<'a> Inputs<'a> {
    /// A cable that goes back up closes a loop: it brings the previous block.
    pub fn get(&self, port: usize) -> Option<&'a Signal> {
        let (node, out) = self.wires[port]?;
        let at = self.before.len();
        let node = if node < at { &self.before[node] } else { &self.after[node - at - 1] };
        Some(&node.outs[out])
    }

    pub fn audio(&self, port: usize) -> (&'a [f32; BLOCK], &'a [f32; BLOCK]) {
        static SILENCE: [f32; BLOCK] = [0.0; BLOCK];
        self.get(port).map_or((&SILENCE, &SILENCE), |s| (&s.l, &s.r))
    }

    pub fn cv(&self, port: usize) -> f32 {
        self.get(port).map_or(0.0, |s| s.l[0])
    }
}

/// Level of a module for the panel; it falls slowly.
pub type Meter = Arc<AtomicU32>;

pub fn read_meter(meter: &Meter) -> f32 {
    f32::from_bits(meter.load(Relaxed))
}

struct Node {
    id: String,
    kind: &'static str,
    proc: Box<dyn Processor>,
    params: Vec<f32>,
    /// What sounds, which goes after `params` without jumps.
    smooth: Vec<f32>,
    steps: Vec<bool>,
    wires: Vec<Option<(usize, usize)>>,
    note_source: Option<String>,
    patterns: Vec<Pattern>,
    outs: Vec<Signal>,
    has_notes: bool,
    meter: Meter,
}

pub struct Plan {
    nodes: Vec<Node>,
    out: usize,
    tempo: f32,
}

impl Plan {
    pub fn new(project: &Project, sr: f32, mut meter: impl FnMut(&str) -> Meter) -> Plan {
        let order = order(project);
        let place = |id: &str| order.iter().position(|&m| project.modules[m].id == id);
        let nodes: Vec<Node> = order
            .iter()
            .map(|&m| {
                let module = &project.modules[m];
                let spec = module.spec();
                let params: Vec<f32> = spec.params.iter().map(|p| module.get(p)).collect();
                let wire = |port: &str| {
                    let from = &project.cable_to(&module.id, port)?.from;
                    let source = place(&from.module)?;
                    let out = project.modules[order[source]].spec().outputs.iter().position(|p| p.key == from.port)?;
                    Some((source, out))
                };
                Node {
                    id: module.id.clone(),
                    kind: spec.kind,
                    proc: (spec.build)(sr),
                    smooth: params.clone(),
                    params,
                    steps: spec.params.iter().map(|p| matches!(p.scale, Scale::Choice(_))).collect(),
                    wires: spec.inputs.iter().map(|p| wire(p.key)).collect(),
                    note_source: spec
                        .inputs
                        .iter()
                        .find(|p| p.signal == SignalKind::Notes)
                        .and_then(|p| project.cable_to(&module.id, p.key))
                        .map(|c| c.from.to_string()),
                    patterns: module.patterns.clone(),
                    outs: (0..spec.outputs.len().max(1)).map(|_| Signal::new()).collect(),
                    has_notes: spec.outputs.first().is_some_and(|p| p.signal == SignalKind::Notes),
                    meter: meter(&module.id),
                }
            })
            .collect();
        let out = nodes.iter().position(|n| n.id == OUT).expect("every project has an output");
        Plan { nodes, out, tempo: project.tempo }
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }
}

/// Each module after those that feed it, except where the cables make a loop.
fn order(project: &Project) -> Vec<usize> {
    fn visit(project: &Project, m: usize, seen: &mut [bool], order: &mut Vec<usize>) {
        if std::mem::replace(&mut seen[m], true) {
            return;
        }
        for cable in project.cables.iter().filter(|c| c.to.module == project.modules[m].id) {
            if let Some(from) = project.modules.iter().position(|x| x.id == cable.from.module) {
                visit(project, from, seen, order);
            }
        }
        order.push(m);
    }
    let mut seen = vec![false; project.modules.len()];
    let mut order = Vec::new();
    // from the output backwards, so that a loop is always cut at the same place
    let out = project.modules.iter().position(|m| m.id == OUT);
    for m in out.into_iter().chain(0..project.modules.len()) {
        visit(project, m, &mut seen, &mut order);
    }
    order
}

pub enum Message {
    Plan(Box<Plan>),
    Param { node: usize, param: usize, value: f32 },
    Tempo(f32),
    Play,
    Stop,
    Preview { node: usize, pitch: u8 },
}

pub struct Engine {
    plan: Box<Plan>,
    sr: f32,
    pub playing: bool,
    pub step: f64,
    glide: f32,
    fall: f32,
    /// What is left of the last block when the sound card asks for less.
    spare: usize,
}

impl Engine {
    pub fn new(plan: Box<Plan>, sr: f32) -> Self {
        Engine {
            plan,
            sr,
            playing: false,
            step: 0.0,
            glide: pole(0.01, sr / BLOCK as f32),
            fall: (-(BLOCK as f32) / (0.25 * sr)).exp(),
            spare: 0,
        }
    }

    /// Returns the plan that it stops using, to be freed somewhere else.
    pub fn handle(&mut self, message: Message) -> Option<Box<Plan>> {
        match message {
            Message::Plan(mut plan) => {
                for new in &mut plan.nodes {
                    if let Some(old) = self.plan.nodes.iter_mut().find(|n| n.id == new.id && n.kind == new.kind) {
                        std::mem::swap(&mut new.proc, &mut old.proc);
                        std::mem::swap(&mut new.smooth, &mut old.smooth);
                        std::mem::swap(&mut new.outs, &mut old.outs);
                        if new.note_source != old.note_source {
                            new.proc.release();
                        }
                    }
                }
                std::mem::swap(&mut self.plan, &mut plan);
                return Some(plan);
            }
            Message::Param { node, param, value } => {
                if let Some(p) = self.plan.nodes.get_mut(node).and_then(|n| n.params.get_mut(param)) {
                    *p = value;
                }
            }
            Message::Tempo(bpm) => self.plan.tempo = bpm,
            Message::Play => self.playing = true,
            Message::Stop => {
                self.playing = false;
                self.step = 0.0;
            }
            Message::Preview { node, pitch } => {
                if let Some(node) = self.plan.nodes.get_mut(node) {
                    node.proc.preview(pitch);
                }
            }
        }
        None
    }

    fn block(&mut self) {
        let per_sample = self.plan.tempo as f64 * 4.0 / 60.0 / self.sr as f64;
        let from = self.step;
        if self.playing {
            self.step += per_sample * BLOCK as f64;
        }
        for i in 0..self.plan.nodes.len() {
            let (before, rest) = self.plan.nodes.split_at_mut(i);
            let (node, after) = rest.split_first_mut().expect("i is inside");
            for ((s, &p), &jumps) in node.smooth.iter_mut().zip(&node.params).zip(&node.steps) {
                *s = if jumps { p } else { *s + (p - *s) * self.glide };
            }
            for out in &mut node.outs {
                out.notes.clear();
            }
            let cx = Context {
                sr: self.sr,
                playing: self.playing,
                from,
                to: self.step,
                step_seconds: (1.0 / (per_sample * self.sr as f64)) as f32,
                patterns: &node.patterns,
            };
            node.proc.process(&cx, &node.smooth, &Inputs { before, after, wires: &node.wires }, &mut node.outs);

            let first = &mut node.outs[0];
            let peak = if node.has_notes {
                first.notes.iter().fold(0.0, |m: f32, n| m.max(n.vel))
            } else {
                first.l.iter().chain(&first.r).fold(0.0, |m: f32, x| m.max(x.abs()))
            };
            if !peak.is_finite() || peak > 1000.0 {
                // a loop that got out of hand
                first.l.fill(0.0);
                first.r.fill(0.0);
            } else {
                let last = f32::from_bits(node.meter.load(Relaxed));
                node.meter.store(peak.max(last * self.fall).to_bits(), Relaxed);
            }
        }
    }

    /// Fills `left` and `right`, of any length. Before each block it calls
    /// `messages`, which can use `handle`.
    pub fn render(&mut self, frames: &mut dyn Iterator<Item = (&mut f32, &mut f32)>, messages: &mut dyn FnMut(&mut Self)) {
        for (l, r) in frames {
            if self.spare == 0 {
                messages(self);
                self.block();
                self.spare = BLOCK;
            }
            let out = &self.plan.nodes[self.plan.out].outs[0];
            (*l, *r) = (out.l[BLOCK - self.spare], out.r[BLOCK - self.spare]);
            self.spare -= 1;
        }
    }

    /// For rendering without a sound card: one block of every module.
    pub fn step_block(&mut self, mut each: impl FnMut(&str, &Signal)) {
        self.block();
        for node in self.plan.nodes.iter().filter(|n| !n.has_notes) {
            each(&node.id, &node.outs[0]);
        }
    }
}

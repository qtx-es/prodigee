//! Turns a project into sound, in blocks of 64 samples.
//!
//! A `Plan` is the project ready to play. It is built outside of the audio
//! thread; when it arrives, the modules that were already sounding move into it
//! with their voices and echoes. Nothing here allocates while it plays.

use crate::catalog::{Scale, Track};
use crate::dsp::{Delay, pole};
use crate::modules::channel::{self, SENDS};
use crate::project::{Content, Loop, Note, OUT, Project};
use crate::take::{Take, Takes};
use rtrb::{Consumer, Producer};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

pub const BLOCK: usize = 64;
const MAX_EVENTS: usize = 256;
const MAX_HELD: usize = 64;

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
}

const SILENCE: Signal = Signal { l: [0.0; BLOCK], r: [0.0; BLOCK] };

/// A stretch of the song inside of a block. There are two when the loop goes
/// back to its start.
#[derive(Clone, Copy)]
pub struct Span {
    /// In steps.
    pub from: f64,
    pub to: f64,
    /// First sample, and how many.
    pub at: usize,
    pub n: usize,
}

pub enum Sound {
    Notes(Vec<Note>),
    Audio { take: Option<Arc<Take>>, offset: f64, gain: f32 },
}

/// A clip ready to play, in steps.
pub struct PlanClip {
    pub start: f64,
    pub len: f64,
    pub cycle: Option<f64>,
    pub sound: Sound,
}

pub struct Context<'a> {
    pub sr: f32,
    pub playing: bool,
    /// Where the song is, in steps, when the block starts.
    pub from: f64,
    pub spans: &'a [Span],
    /// Steps that the song advances.
    pub per_sample: f64,
    pub step_seconds: f32,
    /// What its track plays in this block, in order.
    pub notes: &'a [NoteEvent],
    pub clips: &'a [PlanClip],
    /// What a sampler plays.
    pub sample: Option<&'a Take>,
    /// What comes from the sound card.
    pub input: (&'a [f32; BLOCK], &'a [f32; BLOCK]),
    /// Some channel is in solo.
    pub soloing: bool,
}

pub trait Processor: Send {
    /// `p` are the parameters in the order of the catalog. It has to fill all
    /// of its outputs.
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]);
    /// What it wants to show in its screen, whatever it is.
    fn tell(&self, _: &mut [f32; SAID]) {}
    /// The person wants to hear only a part of it, from 1; 0 is all.
    fn listen(&mut self, _: usize) {}
    /// Decibels that it is turning down, for the panel.
    fn reduction(&self) -> f32 {
        0.0
    }
    /// Gain of the safety limiter: 1 when it does nothing.
    fn limiting(&self) -> f32 {
        1.0
    }
}

pub struct Inputs<'a> {
    before: &'a [Node],
    after: &'a [Node],
    wires: &'a [Option<(usize, usize)>],
    channels: &'a [usize],
    late: &'a [Option<Late>],
}

impl<'a> Inputs<'a> {
    fn node(&self, node: usize) -> &'a Node {
        let at = self.before.len();
        if node < at { &self.before[node] } else { &self.after[node - at - 1] }
    }

    /// A cable that goes back up closes a loop: it brings the previous block.
    pub fn get(&self, port: usize) -> Option<&'a Signal> {
        if let Some(late) = &self.late[port] {
            return Some(&late.out);
        }
        let (node, out) = self.wires[port]?;
        Some(&self.node(node).outs[out])
    }

    pub fn audio(&self, port: usize) -> (&'a [f32; BLOCK], &'a [f32; BLOCK]) {
        static NOTHING: Signal = SILENCE;
        let signal = self.get(port).unwrap_or(&NOTHING);
        (&signal.l, &signal.r)
    }

    pub fn cv(&self, port: usize) -> f32 {
        self.get(port).map_or(0.0, |s| s.l[0])
    }

    /// Only for the master: what each channel of the desk gives, and its sends.
    pub fn channels(&self) -> impl Iterator<Item = [&'a Signal; 1 + SENDS]> {
        let (first, late) = (self.wires.len(), self.late);
        self.channels.iter().enumerate().map(move |(c, &n)| {
            let outs = &self.node(n).outs;
            std::array::from_fn(|i| late[first + c * (1 + SENDS) + i].as_ref().map_or(&outs[i], |l| &l.out))
        })
    }
}

/// What a module tells the panel.
#[derive(Default)]
pub struct Gauge {
    peak: AtomicU32,
    reduction: AtomicU32,
    /// Its last sound, only if somebody asked for it.
    scope: OnceLock<Scope>,
    at: AtomicUsize,
    said: [AtomicU32; SAID],
}

/// Numbers that a module can tell to its screen.
pub const SAID: usize = 16;

/// What the screens of the modules draw.
struct Scope {
    before: Box<[AtomicU32]>,
    after: Box<[AtomicU32]>,
    /// For each moment: the peak that came in, the one that went out and what was
    /// taken away, in dB.
    past: Box<[[AtomicU32; 3]]>,
    /// Moments that went by.
    now: AtomicUsize,
}

/// Samples of each moment, and how many are kept.
pub const MOMENT: usize = 4 * BLOCK;
pub const MOMENTS: usize = 1024;

/// Samples that the panel can see.
pub const SEEN: usize = 4096;

pub type Meter = Arc<Gauge>;

impl Gauge {
    /// Its level, which falls slowly.
    pub fn peak(&self) -> f32 {
        f32::from_bits(self.peak.load(Relaxed))
    }
    pub fn reduction(&self) -> f32 {
        f32::from_bits(self.reduction.load(Relaxed))
    }
    /// The last `SEEN` samples, both sides together. The first time there is
    /// only silence.
    pub fn sound(&self) -> Vec<f32> {
        self.line(&self.scope().after)
    }
    /// The same of what came in.
    pub fn sound_before(&self) -> Vec<f32> {
        self.line(&self.scope().before)
    }
    fn scope(&self) -> &Scope {
        let line = || (0..SEEN).map(|_| AtomicU32::new(0)).collect();
        self.scope.get_or_init(|| Scope { before: line(), after: line(), past: (0..MOMENTS).map(|_| Default::default()).collect(), now: AtomicUsize::new(0) })
    }
    fn line(&self, line: &[AtomicU32]) -> Vec<f32> {
        let at = self.at.load(Relaxed);
        (0..SEEN).map(|i| f32::from_bits(line[(at + i) % SEEN].load(Relaxed))).collect()
    }
    /// How many moments went by, and the last ones: peak before, peak after and
    /// decibels taken away.
    pub fn past(&self) -> (usize, Vec<[f32; 3]>) {
        let scope = self.scope();
        let now = scope.now.load(Relaxed);
        // the one that is being written is not whole
        (now, (1..MOMENTS).map(|i| scope.past[(now + i) % MOMENTS].each_ref().map(|x| f32::from_bits(x.load(Relaxed)))).collect())
    }
    pub fn said(&self) -> [f32; SAID] {
        self.said.each_ref().map(|x| f32::from_bits(x.load(Relaxed)))
    }

    /// From the audio thread, after each block.
    fn look(&self, before: Option<&Signal>, after: &Signal, reduction: f32) {
        let Some(scope) = self.scope.get() else { return };
        let at = self.at.load(Relaxed);
        let mut peaks = [0f32, 0.0, reduction];
        for (k, (line, signal)) in [(&scope.before, before), (&scope.after, Some(after))].into_iter().enumerate() {
            for i in 0..BLOCK {
                let (l, r) = signal.map_or((0.0, 0.0), |s| (s.l[i], s.r[i]));
                peaks[k] = peaks[k].max(l.abs()).max(r.abs());
                line[(at + i) % SEEN].store(((l + r) * 0.5).to_bits(), Relaxed);
            }
        }
        self.at.store((at + BLOCK) % SEEN, Relaxed);
        let now = scope.now.load(Relaxed);
        let first = at.is_multiple_of(MOMENT);
        for (slot, x) in scope.past[now % MOMENTS].iter().zip(peaks) {
            let old = if first { 0.0 } else { f32::from_bits(slot.load(Relaxed)) };
            slot.store(old.max(x).to_bits(), Relaxed);
        }
        if (at + BLOCK).is_multiple_of(MOMENT) {
            scope.now.store(now + 1, Relaxed);
        }
    }
}

/// A signal that waits for others that take longer to arrive.
struct Late {
    /// In samples, at least 1.
    by: usize,
    line: Vec<[f32; 2]>,
    at: usize,
    out: Signal,
}

impl Late {
    fn new(by: usize) -> Option<Late> {
        (by > 0).then(|| Late { by, line: vec![[0.0; 2]; by], at: 0, out: SILENCE })
    }

    fn pass(&mut self, x: &Signal) {
        for i in 0..BLOCK {
            [self.out.l[i], self.out.r[i]] = std::mem::replace(&mut self.line[self.at], [x.l[i], x.r[i]]);
            self.at = (self.at + 1) % self.by;
        }
    }
}

struct Held {
    pitch: u8,
    /// In steps of the song.
    until: f64,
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
    channels: Vec<usize>,
    /// For each wire, and after them for each output of each channel.
    late: Vec<Option<Late>>,
    /// Samples that its sound is behind the song.
    behind: usize,
    clips: Vec<PlanClip>,
    sample: Option<Arc<Take>>,
    held: Vec<Held>,
    notes: Vec<NoteEvent>,
    /// Pitch, blocks left, and whether it has to start.
    preview: Option<(u8, u32, bool)>,
    /// Keys that were pressed or let go since the last block.
    keys: Vec<(u8, f32)>,
    outs: Vec<Signal>,
    /// The output that represents it in meters and measurements.
    main: usize,
    meter: Meter,
}

impl Node {
    fn note(&mut self, at: usize, pitch: u8, vel: f32) {
        if self.notes.len() < MAX_EVENTS {
            self.notes.push(NoteEvent { at, pitch, vel });
        }
    }

    fn release(&mut self, at: usize) {
        while let Some(h) = self.held.pop() {
            self.note(at, h.pitch, 0.0);
        }
    }

    /// Finds the notes of its track that start or end in the block.
    fn sequence(&mut self, spans: &[Span], per_sample: f64, swing: f64) {
        self.notes.clear();
        for i in 0..self.keys.len() {
            let (pitch, vel) = self.keys[i];
            // one that is let go in the same block goes after it was pressed
            let quick = vel == 0.0 && self.notes.iter().any(|n| n.pitch == pitch && n.vel > 0.0);
            self.note(if quick { BLOCK - 1 } else { 0 }, pitch, vel);
        }
        self.keys.clear();
        if let Some((pitch, left, start)) = self.preview {
            if start {
                self.note(0, pitch, 0.8);
            } else if left == 0 {
                self.note(0, pitch, 0.0);
            }
            self.preview = (left > 0).then(|| (pitch, left - 1, false));
        }
        if spans.is_empty() {
            self.release(0);
        }
        for (n, span) in spans.iter().enumerate() {
            if n > 0 {
                self.release(span.at);
            }
            let place = |time: f64| span.at + (((time - span.from) / per_sample) as usize).min(span.n - 1);
            let mut i = 0;
            while i < self.held.len() {
                if self.held[i].until < span.to {
                    let h = self.held.swap_remove(i);
                    self.note(place(h.until), h.pitch, 0.0);
                } else {
                    i += 1;
                }
            }
            let clips = std::mem::take(&mut self.clips);
            for clip in clips.iter().filter(|c| c.start < span.to && c.start + c.len > span.from) {
                let Sound::Notes(notes) = &clip.sound else { continue };
                for note in notes {
                    let late = if note.step as u32 % 2 == 1 { swing } else { 0.0 };
                    let first = clip.start + note.step as f64 + late;
                    let (turn, turns) = match clip.cycle {
                        Some(cycle) if note.step as f64 >= cycle => continue,
                        Some(cycle) => (((span.from - first) / cycle).floor().max(0.0), 2),
                        None => (0.0, 1),
                    };
                    for k in 0..turns {
                        // always the same number for the same note, whatever the
                        // block: so it sounds exactly once
                        let time = first + (turn + k as f64) * clip.cycle.unwrap_or(0.0);
                        if time < span.from || time >= span.to || time >= clip.start + clip.len {
                            continue;
                        }
                        let at = place(time);
                        if let Some(old) = self.held.iter().position(|h| h.pitch == note.pitch) {
                            self.held.swap_remove(old);
                            self.note(at, note.pitch, 0.0);
                        }
                        if self.held.len() < MAX_HELD {
                            self.note(at, note.pitch, note.vel);
                            self.held.push(Held { pitch: note.pitch, until: (time + note.len as f64).min(clip.start + clip.len) });
                        }
                    }
                }
            }
            self.clips = clips;
        }
        // where they coincide, first the ones that end
        self.notes.sort_unstable_by(|a, b| a.at.cmp(&b.at).then((a.vel > 0.0).cmp(&(b.vel > 0.0))));
    }
}

pub struct Plan {
    nodes: Vec<Node>,
    out: usize,
    tempo: f32,
    swing: f32,
    looping: Loop,
    /// Samples that the song comes out late.
    latency: usize,
}

impl Plan {
    pub fn new(project: &Project, takes: &Takes, sr: f32, mut meter: impl FnMut(&str) -> Meter) -> Plan {
        let order = order(project);
        let place = |id: &str| order.iter().position(|&m| project.modules[m].id == id);
        let channels: Vec<usize> = (0..order.len()).filter(|&i| project.modules[order[i]].kind == "channel").collect();
        let mut nodes: Vec<Node> = order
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
                let clip = |c: &crate::project::Clip| PlanClip {
                    start: c.start as f64,
                    len: c.len as f64,
                    cycle: c.cycle.map(f64::from),
                    sound: match &c.content {
                        Content::Notes(notes) => Sound::Notes(notes.clone()),
                        Content::Audio(s) => Sound::Audio { take: takes.get(&s.take).map(|t| Take::at_rate(t, sr)), offset: s.offset as f64, gain: crate::dsp::db(s.gain) },
                    },
                };
                Node {
                    id: module.id.clone(),
                    kind: spec.kind,
                    proc: (spec.build)(sr),
                    smooth: params.clone(),
                    params,
                    steps: spec.params.iter().map(|p| matches!(p.scale, Scale::Choice(_))).collect(),
                    wires: spec.inputs.iter().map(|p| wire(p.key)).collect(),
                    channels: if module.id == OUT { channels.clone() } else { Vec::new() },
                    late: Vec::new(),
                    behind: 0,
                    clips: module.clips.iter().map(clip).collect(),
                    sample: module.sample.as_ref().and_then(|s| takes.get(s)).inspect(|t| t.prepare()).cloned(),
                    held: Vec::with_capacity(MAX_HELD),
                    notes: Vec::with_capacity(if spec.track == Track::Notes { MAX_EVENTS } else { 0 }),
                    preview: None,
                    keys: Vec::with_capacity(MAX_HELD),
                    outs: (0..spec.outputs.len() + spec.buses).map(|_| SILENCE).collect(),
                    main: if spec.buses > 0 { spec.outputs.len() } else { 0 },
                    meter: meter(&module.id),
                }
            })
            .collect();
        let out = nodes.iter().position(|n| n.id == OUT).expect("every project has an output");
        let latency = align(&mut nodes, out);
        Plan { nodes, out, tempo: project.tempo, swing: project.swing, looping: project.looping, latency }
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }
}

/// Delays what arrives early, so that everything that is added was played at the
/// same time. Returns how late the song comes out.
fn align(nodes: &mut [Node], out: usize) -> usize {
    let latency = |n: &Node| crate::catalog::spec(n.kind).map_or(0, |s| (s.latency)(&n.params));
    // what comes from the sends of the master went through the desk already, and
    // what comes from its insert, also through the returns
    let mut round = vec![0; nodes.len()];
    for i in (0..nodes.len()).filter(|&i| i != out) {
        round[i] = nodes[i].wires.iter().flatten().map(|&(from, port)| match port {
            _ if from == out => if port < SENDS { 1 } else { 2 },
            _ if from < i => round[from],
            _ => 0,
        }).max().unwrap_or(0);
    }
    // how late what each one gives is
    let mut gives = vec![0; nodes.len()];
    let arrive = |nodes: &mut [Node], gives: &mut [usize], i: usize, desk: usize, mix: usize| {
        // other cables that go back up are left as they are
        let from: Vec<Option<usize>> = nodes[i].wires.iter().map(|w| match *w {
            Some((from, port)) if from == out => Some(BLOCK + if port < SENDS { desk } else { mix }),
            Some((from, _)) if from < i => Some(gives[from]),
            _ => None,
        }).collect();
        let last = from.iter().flatten().copied().max().unwrap_or(0);
        nodes[i].late = from.iter().map(|f| f.and_then(|f| Late::new(last - f))).collect();
        gives[i] = last + latency(&nodes[i]);
        nodes[i].behind = gives[i];
    };
    let channels = nodes[out].channels.clone();
    let (mut desk, mut mix) = (0, 0);
    for now in 0..3 {
        for i in (0..nodes.len()).filter(|&i| i != out && round[i] == now) {
            arrive(nodes, &mut gives, i, desk, mix);
        }
        let all = channels.iter().filter(|&&c| round[c] <= now).map(|&c| gives[c]).max().unwrap_or(0);
        if now == 0 {
            desk = all;
        } else if now == 1 {
            let returns = nodes[out].wires[..SENDS].iter().flatten().filter(|w| w.0 < out && round[w.0] < 2).map(|w| gives[w.0]);
            mix = returns.max().unwrap_or(0).max(all);
        }
    }
    let mut late: Vec<Option<Late>> = nodes[out].wires.iter().enumerate().map(|(port, w)| {
        let (from, _) = (*w)?;
        if port < SENDS && from < out { Late::new(mix.saturating_sub(gives[from])) } else { None }
    }).collect();
    for c in channels {
        late.push(Late::new(mix.saturating_sub(gives[c])));
        late.extend((0..SENDS).map(|_| Late::new(desk.saturating_sub(gives[c]))));
    }
    let insert = nodes[out].wires[SENDS].filter(|w| w.0 < out).map(|w| gives[w.0]);
    nodes[out].late = late;
    nodes[out].behind = insert.unwrap_or(mix).max(mix) + latency(&nodes[out]);
    nodes[out].behind
}

/// Each module after those that feed it, except where the cables make a loop.
fn order(project: &Project) -> Vec<usize> {
    fn visit(project: &Project, m: usize, seen: &mut [bool], order: &mut Vec<usize>) {
        if std::mem::replace(&mut seen[m], true) {
            return;
        }
        let module = &project.modules[m];
        for (i, other) in project.modules.iter().enumerate() {
            let cable = project.cables.iter().any(|c| c.to.module == module.id && c.from.module == other.id);
            if cable || (module.id == OUT && other.kind == "channel") {
                visit(project, i, seen, order);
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

pub type Frame = [f32; 2];

pub enum Message {
    Plan(Box<Plan>),
    Param { node: usize, param: usize, value: f32 },
    Tempo { bpm: f32, swing: f32 },
    Loop(Loop),
    Play,
    Stop,
    Seek(f64),
    /// Plays and gives what comes in, after waiting for some steps with the click.
    /// Without a sink, only the keys are told, and the loop goes on turning.
    Record { sink: Option<Producer<Frame>>, wait: f64 },
    /// Goes on playing, without recording.
    PunchOut,
    Click(bool),
    /// Where the sound card leaves what it hears.
    Input(Option<Consumer<Frame>>),
    Preview { node: usize, pitch: u8 },
    /// Hear only a part of a module.
    Listen { node: usize, part: usize },
    /// A key that somebody presses, or lets go with a velocity of 0.
    Key { node: usize, tag: u16, pitch: u8, vel: f32 },
    /// A MIDI keyboard, and which module it plays.
    Keyboard(Option<Consumer<[u8; 3]>>),
    Aim(Option<(usize, u16)>),
}

/// What the engine no longer needs, to be freed in another thread.
pub enum Garbage {
    Plan(Box<Plan>),
    Sink(Producer<Frame>),
    Input(Consumer<Frame>),
    Keyboard(Consumer<[u8; 3]>),
}

/// A key that was played by hand while recording, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The one that came with the message or the aim.
    pub tag: u16,
    pub pitch: u8,
    pub vel: f32,
    pub step: f64,
}

/// As the tag of a hit: the recording is over.
pub const OVER: u16 = u16::MAX;

/// The metronome.
struct Click {
    on: bool,
    freq: f32,
    /// Seconds since it was hit.
    t: f32,
    out: [f32; BLOCK],
}

impl Click {
    fn block(&mut self, from: f64, per_sample: f64, sounding: bool, sr: f32) {
        let beat = (from / 4.0).ceil() * 4.0;
        let at = ((beat - from) / per_sample) as usize;
        for (i, out) in self.out.iter_mut().enumerate() {
            if sounding && i == at {
                self.t = 0.0;
                self.freq = if beat.rem_euclid(16.0) < 0.5 { 1760.0 } else { 1175.0 };
            }
            *out = if self.t < 0.08 && self.freq > 0.0 { (self.t * self.freq * std::f32::consts::TAU).sin() * (-self.t / 0.012).exp() * 0.35 } else { 0.0 };
            self.t += 1.0 / sr;
        }
    }
}

pub struct Engine {
    plan: Box<Plan>,
    sr: f32,
    pub playing: bool,
    pub step: f64,
    /// Steps left before it starts to record.
    wait: f64,
    sink: Option<Producer<Frame>>,
    recording: bool,
    /// Where to tell the keys that are played.
    pub hits: Option<Producer<Hit>>,
    keyboard: Option<Consumer<[u8; 3]>>,
    aim: Option<(usize, u16)>,
    /// Keys of the MIDI keyboard that sound, and those that only the pedal holds.
    down: [bool; 128],
    held: [bool; 128],
    pedal: bool,
    /// The loudest that came in, which falls slowly.
    pub heard: f32,
    ticks: Delay,
    source: Option<Consumer<Frame>>,
    /// It has enough stored not to run out at once.
    primed: bool,
    input: Signal,
    click: Click,
    glide: f32,
    fall: f32,
    /// What is left of the last block when the sound card asks for less.
    spare: usize,
}

/// Frames that wait between the input and the engine, whose clocks differ.
const CUSHION: usize = 768;

impl Engine {
    pub fn new(plan: Box<Plan>, sr: f32) -> Self {
        Engine {
            plan,
            sr,
            playing: false,
            step: 0.0,
            wait: 0.0,
            sink: None,
            recording: false,
            hits: None,
            keyboard: None,
            aim: None,
            down: [false; 128],
            held: [false; 128],
            pedal: false,
            heard: 0.0,
            ticks: Delay::new(1 << 14),
            source: None,
            primed: false,
            input: SILENCE,
            click: Click { on: false, freq: 0.0, t: 0.0, out: [0.0; BLOCK] },
            glide: pole(0.01, sr / BLOCK as f32),
            fall: (-(BLOCK as f32) / (0.25 * sr)).exp(),
            spare: 0,
        }
    }

    pub fn sr(&self) -> f32 {
        self.sr
    }

    /// Samples that the song comes out late.
    pub fn latency(&self) -> usize {
        self.plan.latency
    }

    /// The same for a module.
    pub fn behind(&self, id: &str) -> usize {
        self.plan.nodes.iter().find(|n| n.id == id).map_or(0, |n| n.behind)
    }

    fn tell(&mut self, tag: u16, pitch: u8, vel: f32) {
        if self.recording && let Some(hits) = &mut self.hits {
            let _ = hits.push(Hit { tag, pitch, vel, step: self.step - self.wait.max(0.0) });
        }
    }

    fn end_recording(&mut self) -> Option<Garbage> {
        self.tell(OVER, 0, 0.0);
        self.recording = false;
        self.sink.take().map(Garbage::Sink)
    }

    fn key(&mut self, node: usize, tag: u16, pitch: u8, vel: f32) {
        if let Some(node) = self.plan.nodes.get_mut(node)
            && node.keys.len() < node.keys.capacity()
        {
            node.keys.push((pitch, vel));
            self.tell(tag, pitch, vel);
        }
    }

    /// What was played in the MIDI keyboard since the last block.
    fn read_keyboard(&mut self) {
        while let Some(Ok([status, a, b])) = self.keyboard.as_mut().map(|k| k.pop()) {
            let pitch = a as usize & 127;
            match (status & 0xf0, b) {
                (0x90, 1..) => {
                    self.held[pitch] = false;
                    if std::mem::replace(&mut self.down[pitch], true) {
                        self.played(a, 0.0);
                    }
                    self.played(a, b as f32 / 127.0);
                }
                (0x80 | 0x90, _) if self.pedal => self.held[pitch] = true,
                (0x80 | 0x90, _) => self.lift(pitch),
                (0xb0, _) if a == 64 => {
                    self.pedal = b >= 64;
                    if !self.pedal {
                        for pitch in 0..128 {
                            if self.held[pitch] {
                                self.lift(pitch);
                            }
                        }
                    }
                }
                (0xb0, _) if a == 123 || a == 120 => self.lift_all(),
                _ => {}
            }
        }
    }

    fn played(&mut self, pitch: u8, vel: f32) {
        if let Some((node, tag)) = self.aim {
            self.key(node, tag, pitch & 127, vel);
        }
    }

    fn lift(&mut self, pitch: usize) {
        self.held[pitch] = false;
        if std::mem::take(&mut self.down[pitch]) {
            self.played(pitch as u8, 0.0);
        }
    }

    fn lift_all(&mut self) {
        self.pedal = false;
        (0..128).for_each(|pitch| self.lift(pitch));
    }

    /// Frames of the input that are waiting: part of the delay of a recording.
    pub fn backlog(&self) -> usize {
        self.source.as_ref().map_or(0, |s| s.slots())
    }

    fn release(&mut self) {
        // `sequence` lets go of everything that ends before now
        for h in self.plan.nodes.iter_mut().flat_map(|n| &mut n.held) {
            h.until = f64::NEG_INFINITY;
        }
    }

    pub fn handle(&mut self, message: Message) -> Option<Garbage> {
        match message {
            Message::Plan(mut plan) => {
                self.aim = self.aim.and_then(|(node, tag)| Some((plan.find(&self.plan.nodes.get(node)?.id)?, tag)));
                for new in &mut plan.nodes {
                    if let Some(old) = self.plan.nodes.iter_mut().find(|n| n.id == new.id && n.kind == new.kind) {
                        std::mem::swap(&mut new.proc, &mut old.proc);
                        std::mem::swap(&mut new.smooth, &mut old.smooth);
                        std::mem::swap(&mut new.outs, &mut old.outs);
                        std::mem::swap(&mut new.held, &mut old.held);
                        std::mem::swap(&mut new.keys, &mut old.keys);
                        new.preview = old.preview;
                        for (new, old) in new.late.iter_mut().zip(&mut old.late) {
                            if let (Some(new), Some(old)) = (new, old) && new.by == old.by {
                                std::mem::swap(new, old);
                            }
                        }
                    }
                }
                std::mem::swap(&mut self.plan, &mut plan);
                return Some(Garbage::Plan(plan));
            }
            Message::Param { node, param, value } => {
                if let Some(p) = self.plan.nodes.get_mut(node).and_then(|n| n.params.get_mut(param)) {
                    *p = value;
                }
            }
            Message::Tempo { bpm, swing } => {
                self.plan.tempo = bpm;
                self.plan.swing = swing;
            }
            Message::Loop(looping) => self.plan.looping = looping,
            Message::Play => self.playing = true,
            Message::Stop => {
                self.playing = false;
                let sink = self.end_recording();
                self.wait = 0.0;
                return sink;
            }
            Message::Seek(step) => {
                self.step = step.max(0.0);
                self.release();
            }
            Message::Record { sink, wait } => {
                self.playing = true;
                self.wait = wait;
                self.recording = true;
                return std::mem::replace(&mut self.sink, sink).map(Garbage::Sink);
            }
            Message::PunchOut => return self.end_recording(),
            Message::Click(on) => self.click.on = on,
            Message::Input(source) => {
                self.primed = false;
                return std::mem::replace(&mut self.source, source).map(Garbage::Input);
            }
            Message::Listen { node, part } => {
                if let Some(node) = self.plan.nodes.get_mut(node) {
                    node.proc.listen(part);
                }
            }
            Message::Key { node, tag, pitch, vel } => self.key(node, tag, pitch, vel),
            Message::Keyboard(keyboard) => {
                self.lift_all();
                return std::mem::replace(&mut self.keyboard, keyboard).map(Garbage::Keyboard);
            }
            Message::Aim(aim) => {
                self.lift_all();
                self.aim = aim;
            }
            Message::Preview { node, pitch } => {
                if let Some(node) = self.plan.nodes.get_mut(node) {
                    if let Some((old, ..)) = node.preview {
                        // let go of the last one in the next block
                        node.held.push(Held { pitch: old, until: f64::NEG_INFINITY });
                    }
                    node.preview = Some((pitch, 200, true));
                }
            }
        }
        None
    }

    fn read_input(&mut self) {
        self.input = SILENCE;
        let Some(source) = &mut self.source else { return };
        let ready = source.slots();
        self.primed = if self.primed { ready >= BLOCK } else { ready >= CUSHION };
        if !self.primed {
            return;
        }
        // the input runs faster, or it was late and now it comes all together
        for _ in 0..if ready > CUSHION * 6 { ready - CUSHION } else { 0 } {
            let _ = source.pop();
        }
        for (l, r) in self.input.l.iter_mut().zip(&mut self.input.r) {
            [*l, *r] = source.pop().unwrap_or_default();
        }
        let peak = self.input.l.iter().chain(&self.input.r).fold(0f32, |m, x| m.max(x.abs()));
        self.heard = peak.max(self.heard * self.fall);
    }

    fn block(&mut self) {
        self.heard = if self.source.is_some() { self.heard } else { 0.0 };
        self.read_input();
        self.read_keyboard();
        let per_sample = self.plan.tempo as f64 * 4.0 / 60.0 / self.sr as f64;
        let ahead = per_sample * BLOCK as f64;
        let from = self.step;
        let mut spans = [Span { from, to: from + ahead, at: 0, n: BLOCK }; 2];
        let mut count = 0;
        let waiting = self.playing && self.wait > 0.0;
        self.click.block(if waiting { -self.wait } else { from }, per_sample, self.playing && (self.click.on || waiting), self.sr);
        if waiting {
            self.wait -= ahead;
        } else if self.playing {
            count = 1;
            self.step = spans[0].to;
            let Loop { on, start, end } = self.plan.looping;
            let (start, end) = (start as f64, end as f64);
            // a recording goes straight on
            if on && self.sink.is_none() && from < end && self.step >= end {
                let n = (((end - from) / per_sample).ceil() as usize).clamp(1, BLOCK);
                spans[0] = Span { from, to: end, at: 0, n };
                self.step = start + (BLOCK - n) as f64 * per_sample;
                if n < BLOCK {
                    spans[1] = Span { from: start, to: self.step, at: n, n: BLOCK - n };
                    count = 2;
                } else {
                    self.release();
                }
            }
            if let Some(sink) = &mut self.sink {
                for (l, r) in self.input.l.iter().zip(&self.input.r) {
                    let _ = sink.push([*l, *r]);
                }
            }
        }
        let spans = &spans[..count];
        let soloing = self.plan.nodes.iter().any(|n| n.kind == "channel" && n.params[channel::SOLO] > 0.5);
        for i in 0..self.plan.nodes.len() {
            let (before, rest) = self.plan.nodes.split_at_mut(i);
            let (node, after) = rest.split_first_mut().expect("i is inside");
            for ((s, &p), &jumps) in node.smooth.iter_mut().zip(&node.params).zip(&node.steps) {
                *s = if jumps { p } else { *s + (p - *s) * self.glide };
            }
            if node.notes.capacity() > 0 {
                node.sequence(spans, per_sample, self.plan.swing as f64 * 0.5);
            }
            let cx = Context {
                sr: self.sr,
                playing: count > 0,
                from,
                spans,
                per_sample,
                step_seconds: (1.0 / (per_sample * self.sr as f64)) as f32,
                notes: &node.notes,
                clips: &node.clips,
                sample: node.sample.as_deref(),
                input: (&self.input.l, &self.input.r),
                soloing,
            };
            let source = |(from, out): (usize, usize)| &if from < i { &before[from] } else { &after[from - i - 1] }.outs[out];
            let wires = node.wires.len();
            let (inputs, desk) = node.late.split_at_mut(wires);
            for (late, wire) in inputs.iter_mut().zip(&node.wires) {
                if let (Some(late), Some(wire)) = (late, wire) {
                    late.pass(source(*wire));
                }
            }
            for (late, &channel) in desk.as_chunks_mut::<{ 1 + SENDS }>().0.iter_mut().zip(&node.channels) {
                for (out, late) in late.iter_mut().enumerate() {
                    if let Some(late) = late {
                        late.pass(source((channel, out)));
                    }
                }
            }
            let inputs = Inputs { before, after, wires: &node.wires, channels: &node.channels, late: &node.late };
            node.proc.process(&cx, &node.smooth, &inputs, &mut node.outs);

            let main = &node.outs[node.main];
            let peak = main.l.iter().chain(&main.r).fold(0.0, |m: f32, x| if x.is_finite() { m.max(x.abs()) } else { f32::INFINITY });
            if peak > 1000.0 {
                // a loop that got out of hand
                node.outs.fill_with(|| SILENCE);
            } else {
                node.meter.peak.store(peak.max(node.meter.peak() * self.fall).to_bits(), Relaxed);
                node.meter.reduction.store(node.proc.reduction().to_bits(), Relaxed);
                let before = if node.wires.is_empty() { None } else { inputs.get(0) };
                node.meter.look(before, main, node.proc.reduction());
                let mut said = [0.0; SAID];
                node.proc.tell(&mut said);
                node.meter.said.iter().zip(said).for_each(|(slot, x)| slot.store(x.to_bits(), Relaxed));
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
            let i = BLOCK - self.spare;
            let node = &self.plan.nodes[self.plan.out];
            let out = &node.outs[node.main];
            // the click waits for the song
            self.ticks.push(self.click.out[i]);
            let tick = self.ticks.read(self.plan.latency as f32);
            (*l, *r) = (out.l[i] + tick, out.r[i] + tick);
            self.spare -= 1;
        }
    }

    /// For rendering without a sound card: one block of every module, and the
    /// gain of the limiter of the master.
    pub fn step_block(&mut self, mut each: impl FnMut(&str, &Signal)) -> f32 {
        self.block();
        for node in &self.plan.nodes {
            each(&node.id, &node.outs[node.main]);
        }
        self.plan.nodes[self.plan.out].proc.limiting()
    }
}

//! Turns a project into sound, in blocks of 64 samples.
//!
//! A `Plan` is the project ready to play. It is built outside of the audio
//! thread; when it arrives, the modules that were already sounding move into it
//! with their voices and echoes. Nothing here allocates while it plays.

use crate::lyrics::Sung;
use crate::catalog::{Param, SignalKind, Spec, Track};
use crate::crew::{Crew, Needs};
use crate::dsp::{Delay, pole};
use crate::modules::channel::{self, OUTS, SENDS, SOURCE};
use crate::modules::output;
use crate::modules::hand::{self, Hand, Played};
use crate::project::{Content, Groove, Loop, Module, Note, OUT, Project, Zone};
use crate::time::{Bars, Time};
use crate::take::{COPIES, Take, Takes};
use crate::follow::{Follow, Turn};
use rtrb::{Consumer, Producer};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

pub const BLOCK: usize = 64;
/// Notes that can start in a block; those that end have as much room again.
pub const MAX_EVENTS: usize = 256;
const MAX_HELD: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoteEvent {
    /// Sample of the block at which it happens.
    pub at: usize,
    pub pitch: u8,
    /// 0 is the end of the note.
    pub vel: f64,
    /// What it says, for what sings.
    pub word: Sung,
    /// How somebody played it, for the recorded guitar.
    pub hand: Option<[Hand; 2]>,
}

/// What an output gives in a block. A CV goes in `l`.
pub struct Signal {
    pub l: [f64; BLOCK],
    pub r: [f64; BLOCK],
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
    /// And what each one says, if somebody wrote it.
    Notes(Vec<Note>, Vec<Sung>),
    /// The fades, in seconds.
    Audio { take: Option<Arc<Take>>, offset: f64, gain: f64, fades: (f64, f64) },
    /// Phrases that somebody sang: the seconds after the start of the clip, which
    /// of the singers it is, and their sound.
    Sung(Vec<(f64, usize, Arc<Take>)>),
}

/// A clip ready to play, in steps.
pub struct PlanClip {
    pub start: f64,
    pub len: f64,
    pub cycle: Option<f64>,
    pub sound: Sound,
    /// How somebody plays each of its notes, if somebody does.
    pub hands: Vec<Option<Played>>,
}

pub struct Context<'a> {
    pub sr: f64,
    pub playing: bool,
    /// Where the song is, in steps, when the block starts.
    pub from: f64,
    pub spans: &'a [Span],
    /// Steps that the song advances.
    pub per_sample: f64,
    pub step_seconds: f64,
    /// The tempo along the song.
    pub time: &'a Time,
    pub bars: &'a Bars,
    /// How late the odd steps go, in steps.
    pub swing: f64,
    /// Semitones that the wheel of the keyboard moves the pitch.
    pub bend: f64,
    /// The modulation wheel and how hard the keys are pressed, from 0 to 1.
    pub wheel: f64,
    pub pressure: f64,
    /// What its track plays in this block, in order.
    pub notes: &'a [NoteEvent],
    pub clips: &'a [PlanClip],
    /// What a sampler plays.
    pub sample: Option<&'a Take>,
    pub zones: &'a [(Zone, Arc<Take>)],
    /// What comes from the sound card.
    pub input: (&'a [f64; BLOCK], &'a [f64; BLOCK]),
    /// Some channel is in solo.
    pub soloing: bool,
}

/// A MIDI message.
pub type Sent = [u8; 3];

pub trait Processor: Send {
    /// `p` are the parameters in the order of the catalog. It has to fill all
    /// of its outputs.
    fn process(&mut self, _: &Context, _: &[f64], _: &Inputs, _: &mut [Signal]) {}
    /// What goes before an instrument does this instead: with the notes of `cx`
    /// it makes others. `out` has room and must not grow.
    fn play(&mut self, _: &Context, _: &[f64], _: &mut Vec<NoteEvent>) {}
    /// MIDI for the outside, each message with its sample of the block.
    fn send(&mut self, _: &Context, _: &[f64], _: &mut dyn FnMut(usize, Sent)) {}
    /// What it wants to show in its screen, whatever it is.
    fn tell(&self, _: &mut [f64; SAID]) {}
    /// The person wants to hear only a part of it, from 1; 0 is all.
    fn listen(&mut self, _: usize) {}
    /// Samples that it takes, besides what the catalog says.
    fn latency(&self) -> usize {
        0
    }
    /// Decibels that it is turning down, for the panel.
    fn reduction(&self) -> f64 {
        0.0
    }
    /// It has nothing worth keeping: the one of the next plan takes its place.
    fn gone(&self) -> bool {
        false
    }
    /// Gain of the safety limiter: 1 when it does nothing.
    fn limiting(&self) -> f64 {
        1.0
    }
}

pub struct Inputs<'a> {
    /// All of them. Only those that this one is wired to can be read: the others
    /// can be at work in another thread.
    nodes: *const Node,
    of: PhantomData<&'a Node>,
    wires: &'a [Option<(usize, usize)>],
    channels: &'a [usize],
    late: &'a [Option<Late>],
    /// Who it is itself.
    me: usize,
}

impl<'a> Inputs<'a> {
    fn node(&self, node: usize) -> &'a Node {
        // SAFETY: `node` comes from the wires or the channels of this module, which
        // are places of the plan, and `needs` keeps it still while this one works.
        unsafe { &*self.nodes.add(node) }
    }

    /// A cable that goes back up closes a loop: it brings the previous block.
    pub fn get(&self, port: usize) -> Option<&'a Signal> {
        if let Some(late) = &self.late[port] {
            return Some(&late.out);
        }
        let (node, out) = self.wires[port]?;
        Some(&self.node(node).outs[out])
    }

    pub fn audio(&self, port: usize) -> (&'a [f64; BLOCK], &'a [f64; BLOCK]) {
        static NOTHING: Signal = SILENCE;
        let signal = self.get(port).unwrap_or(&NOTHING);
        (&signal.l, &signal.r)
    }

    /// How many it has, with cable or without.
    pub fn ports(&self) -> usize {
        self.wires.len()
    }

    pub fn cv(&self, port: usize) -> f64 {
        self.get(port).map_or(0.0, |s| s.l[0])
    }

    /// For the master, all the channels of the desk: what each one gives, its
    /// sends, what it had before its place was given, and its knobs. For a
    /// channel, those that go to it. The first and the last say nothing to the
    /// master if they go to another channel.
    pub fn channels(&self) -> impl Iterator<Item = ([&'a Signal; OUTS], &'a [f64])> {
        static NOTHING: Signal = SILENCE;
        let (first, late) = (self.wires.len(), self.late);
        self.channels.iter().enumerate().map(move |(c, &n)| {
            let node = self.node(n);
            let away = node.route.is_some_and(|to| to != self.me);
            let outs = std::array::from_fn(|i| {
                if away && (i == 0 || i == SOURCE) {
                    return &NOTHING;
                }
                late[first + c * OUTS + i].as_ref().map_or(&node.outs[i], |l| &l.out)
            });
            (outs, &node.smooth[..])
        })
    }
}

/// What a module tells the panel.
#[derive(Default)]
pub struct Gauge {
    peak: AtomicU32,
    reduction: AtomicU32,
    cost: AtomicU32,
    /// Its last sound, only if somebody asked for it.
    scope: OnceLock<Scope>,
    at: AtomicUsize,
    said: [AtomicU32; SAID],
}

/// Numbers that a module can tell to its screen.
pub const SAID: usize = 32;

/// What the screens of the modules draw.
struct Scope {
    before: Box<[AtomicU32]>,
    after: Box<[AtomicU32]>,
    /// Half of what one side has over the other.
    sides: Box<[AtomicU32]>,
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
/// And those that are kept, for who wants to see the lows well.
pub const LONG: usize = 4 * SEEN;

pub type Meter = Arc<Gauge>;

impl Gauge {
    /// Its level, which falls slowly.
    pub fn peak(&self) -> f32 {
        f32::from_bits(self.peak.load(Relaxed))
    }
    pub fn reduction(&self) -> f32 {
        f32::from_bits(self.reduction.load(Relaxed))
    }
    /// How much of a core it takes, from 0 to 1, on average.
    pub fn cost(&self) -> f32 {
        f32::from_bits(self.cost.load(Relaxed))
    }
    /// The last `SEEN` samples, both sides together. The first time there is
    /// only silence.
    pub fn sound(&self) -> Vec<f32> {
        self.line(&self.scope().after, SEEN)
    }
    /// The same of what came in.
    pub fn sound_before(&self) -> Vec<f32> {
        self.line(&self.scope().before, SEEN)
    }
    /// The last `LONG` samples of its middle and of its sides.
    pub fn wide(&self) -> [Vec<f32>; 2] {
        [self.line(&self.scope().after, LONG), self.line(&self.scope().sides, LONG)]
    }
    fn scope(&self) -> &Scope {
        let line = || (0..LONG).map(|_| AtomicU32::new(0)).collect();
        self.scope.get_or_init(|| Scope { before: line(), after: line(), sides: line(), past: (0..MOMENTS).map(|_| Default::default()).collect(), now: AtomicUsize::new(0) })
    }
    fn line(&self, line: &[AtomicU32], last: usize) -> Vec<f32> {
        let at = self.at.load(Relaxed) + LONG - last;
        (0..last).map(|i| f32::from_bits(line[(at + i) % LONG].load(Relaxed))).collect()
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
    fn look(&self, before: Option<&Signal>, after: &Signal, reduction: f64) {
        let Some(scope) = self.scope.get() else { return };
        let at = self.at.load(Relaxed);
        let mut peaks = [0f32, 0.0, reduction as f32];
        for (k, (line, signal)) in [(&scope.before, before), (&scope.after, Some(after))].into_iter().enumerate() {
            for i in 0..BLOCK {
                let (l, r) = signal.map_or((0.0, 0.0), |s| (s.l[i] as f32, s.r[i] as f32));
                peaks[k] = peaks[k].max(l.abs()).max(r.abs());
                line[(at + i) % LONG].store(((l + r) * 0.5).to_bits(), Relaxed);
                if k == 1 {
                    scope.sides[(at + i) % LONG].store(((l - r) * 0.5).to_bits(), Relaxed);
                }
            }
        }
        self.at.store((at + BLOCK) % LONG, Relaxed);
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
    line: Vec<[f64; 2]>,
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

/// A knob that the song moves.
struct Lane {
    at: usize,
    param: &'static Param,
    /// Steps and places of the knob, in order. There is at least one.
    points: Vec<(f64, f64)>,
    /// Somebody moved it by hand, until the song starts again.
    over: bool,
}

impl Lane {
    fn value(&self, step: f64) -> f64 {
        let next = self.points.partition_point(|p| p.0 <= step);
        let last = self.points[next.saturating_sub(1)];
        let place = match self.points.get(next) {
            Some(next) if next.0 > step && last.0 <= step && !self.param.jumps() => last.1 + (next.1 - last.1) * ((step - last.0) / (next.0 - last.0)),
            _ => last.1,
        };
        self.param.clean(self.param.from_knob(place as f32)) as f64
    }
}

/// A module that has nothing to do does not work: when neither what comes in
/// nor what goes out has sounded for a while, it is left alone until something
/// comes. It is how a large song fits in a small computer.
struct Rest {
    /// Blocks of silence after which nothing can be left inside; 0 is never.
    after: u32,
    still: u32,
    /// While this knob is over this it goes on: it has an echo, or its own noise.
    unless: Option<(usize, f64)>,
    /// Which of its inputs are sound.
    sound: u64,
}

impl Rest {
    fn new(spec: &Spec, sr: f64) -> Rest {
        let seconds = match spec.kind {
            // its response can start with seconds of nothing
            "space" => 8.0,
            "amp" | "tape" | "heat" | "reverb" | "vocoder" | "unison" | "sweeper" | "quartet" | "limiter" | "saturator" | "drive" | "filter" | "modulation" | "multiband" | "deesser" | "comp" | "gate" | "transient" | "channel" | "equalizer" | "eq" | "stereo" => 3.0,
            "synth" | "donna" | "steeple" | "basil" | "lightyear" | "crossroads" | "rosin" | "low_four" | "neighbours" | "twin" | "modular" | "graintable" | "bassline" | "layers" | "operators" | "object" | "electric" | "guitar" | "real_guitar" | "organ" | "elastic" | "piano" | "mallets" | "world" | "choir" | "sampler" | "pads" | "prism" | "drums" | "drums_808" | "beat_drum" | "singer" => 2.0,
            _ => 0.0,
        };
        let knob = match spec.kind {
            "bassline" => Some(("delay", 0.0)),
            "layers" | "donna" | "steeple" | "basil" | "lightyear" | "crossroads" | "prism" | "mallets" | "world" | "choir" => Some(("echo", 0.0)),
            "tape" => Some(("hiss", -89.5)),
            _ => None,
        };
        let after = (seconds * sr / BLOCK as f64) as u32;
        Rest {
            after,
            // a new one has nothing inside, but its knobs have to reach their place
            still: after.saturating_sub((0.5 * sr / BLOCK as f64) as u32),
            unless: knob.and_then(|(key, over)| Some((spec.params.iter().position(|p| p.key == key)?, over))),
            sound: spec.inputs.iter().enumerate().filter(|(_, p)| p.signal == SignalKind::Audio).fold(0, |all, (i, _)| all | 1 << i),
        }
    }

    fn sleeps(&mut self, p: &[f64], notes: &[NoteEvent], down: &[bool; 128], inputs: &Inputs) -> bool {
        // it is only looked at when it has been silent
        if self.after == 0 || self.still == 0 {
            return false;
        }
        let busy = !notes.is_empty()
            || self.unless.is_some_and(|(knob, over)| p[knob] > over)
            || (0..inputs.ports()).any(|i| self.sound >> i & 1 == 1 && inputs.get(i).is_some_and(|s| !silent(s)))
            || inputs.channels().any(|(outs, _)| !silent(outs[0]))
            || down.contains(&true);
        if busy {
            self.still = 0;
        }
        self.still >= self.after
    }

    fn after(&mut self, outs: &mut [Signal]) {
        if self.after == 0 {
            return;
        }
        self.still = if outs.iter().all(silent) { self.still + 1 } else { 0 };
        if self.still == self.after {
            outs.fill_with(|| SILENCE);
        }
    }
}

/// 180 dB under the top.
fn silent(s: &Signal) -> bool {
    s.l.iter().chain(&s.r).all(|x| x.abs() < 1e-9)
}

struct Node {
    id: String,
    kind: &'static str,
    proc: Box<dyn Processor>,
    params: Vec<f64>,
    /// What sounds, which goes after `params` without jumps.
    smooth: Vec<f64>,
    steps: Vec<bool>,
    wires: Vec<Option<(usize, usize)>>,
    channels: Vec<usize>,
    /// The channel that it goes to, if it is not the master.
    route: Option<usize>,
    /// Those whose solo lets this one be heard.
    family: Vec<usize>,
    /// Another one has the solo in this block.
    hidden: bool,
    /// For each wire, and after them for each output of each channel.
    late: Vec<Option<Late>>,
    /// Of an audio track, how late what comes to it by its cable is.
    heard: usize,
    /// Samples that its sound is behind the song, and those that it adds itself.
    behind: usize,
    own: usize,
    lanes: Vec<Lane>,
    /// The player whose notes it takes, and for an instrument the first of them,
    /// where its track goes.
    before: Option<usize>,
    head: Option<usize>,
    /// Who sends it notes: if they change, those that sound have to end.
    feeds: u64,
    hush: bool,
    /// The keys that it has down.
    down: [bool; 128],
    /// What a player gives.
    sent: Vec<NoteEvent>,
    bend: f64,
    groove: Groove,
    clips: Vec<PlanClip>,
    sample: Option<Arc<Take>>,
    zones: Vec<(Zone, Arc<Take>)>,
    held: Vec<Held>,
    /// The step where the last block ended: if this one starts at another, somebody jumped.
    reached: f64,
    notes: Vec<NoteEvent>,
    /// Pitch, blocks left, and whether it has to start.
    preview: Option<(u8, u32, bool)>,
    /// Keys that were pressed or let go since the last block.
    keys: Vec<(u8, f64)>,
    outs: Vec<Signal>,
    rest: Rest,
    /// The part of the time of the last block that it took.
    took: f64,
    /// The output that represents it in meters and measurements.
    main: usize,
    meter: Meter,
}

impl Node {
    fn note(&mut self, at: usize, pitch: u8, vel: f64) {
        self.sing(at, pitch, vel, Sung::default(), None);
    }

    fn sing(&mut self, at: usize, pitch: u8, vel: f64, word: Sung, hand: Option<[Hand; 2]>) {
        if self.notes.len() < if vel > 0.0 { MAX_EVENTS } else { 2 * MAX_EVENTS } {
            self.notes.push(NoteEvent { at, pitch, vel, word, hand });
        }
    }

    fn release(&mut self, at: usize) {
        while let Some(h) = self.held.pop() {
            self.note(at, h.pitch, 0.0);
        }
    }

    /// Finds the notes of its track that start or end in the block.
    fn sequence(&mut self, spans: &[Span], per_sample: f64, swing: f64, looping: Loop) {
        // a note can be before its clip, but not far
        const EARLY: f64 = 1.5;
        let groove = self.groove;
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
            // at first it is no number, and that is a jump too
            let jumped = !((span.from - self.reached).abs() <= 1e-6);
            self.reached = span.to;
            // what comes early to the end of a loop is of what goes after it
            let wrap = if looping.on && span.from < looping.end as f64 { looping.end as f64 - 1e-6 } else { f64::INFINITY };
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
            for clip in clips.iter().filter(|c| c.start - EARLY < span.to && c.start + c.len + EARLY > span.from) {
                let Sound::Notes(notes, words) = &clip.sound else { continue };
                for (which, note) in notes.iter().enumerate() {
                    let first = clip.start + note.step as f64 + groove.late as f64;
                    let (turn, turns) = match clip.cycle {
                        Some(cycle) if note.step as f64 >= cycle => continue,
                        Some(cycle) => (((span.from - first - swing - if groove.loose > 0.0 { 0.25 } else { 0.0 }) / cycle).floor().max(0.0), 3 + (swing / cycle) as usize),
                        None => (0.0, 1),
                    };
                    for k in 0..turns {
                        // always the same number for the same note, whatever the
                        // block: so it sounds exactly once
                        let sure = first + (turn + k as f64) * clip.cycle.unwrap_or(0.0);
                        // the swing is of the song, wherever the clip starts
                        let odd = (sure - groove.late as f64 + 1e-3).floor().rem_euclid(2.0) == 1.0;
                        let late = if odd { swing } else { 0.0 };
                        let sure = sure + late;
                        let mut time = sure;
                        let mut vel = note.vel as f64;
                        if groove.loose > 0.0 {
                            let seed = (which as u32).wrapping_mul(7919) ^ ((sure * 64.0) as u32).wrapping_mul(104_729) | 1;
                            let mut dice = crate::dsp::Noise::new(seed);
                            dice.tick();
                            time += dice.tick() * groove.loose as f64 * 0.2;
                            vel = (vel + dice.tick() * groove.loose as f64 * 0.2).clamp(0.02, 1.0);
                        }
                        if groove.accent > 0.0 {
                            let beat = (sure - late - groove.late as f64 + 0.01).rem_euclid(4.0);
                            vel = (vel * (1.0 + groove.accent as f64 * if beat < 0.5 { 0.3 } else if (beat - 2.0).abs() < 0.5 { -0.15 } else { -0.45 })).clamp(0.02, 1.0);
                        }
                        let played = clip.hands.get(which).copied().flatten();
                        if let Some(p) = played {
                            time += p.shift;
                            if p.shift < 0.0 {
                                if sure >= wrap && time < wrap {
                                    continue;
                                }
                                // who starts here does not miss what was going to come a little before
                                if jumped && time < span.from && sure >= span.from - 1e-6 {
                                    time = span.from;
                                }
                            }
                        }
                        // nothing sounds before the song
                        let time = time.max(0.0);
                        if time < span.from || time >= span.to || sure - groove.late as f64 >= clip.start + clip.len {
                            continue;
                        }
                        let at = place(time);
                        if let Some(old) = self.held.iter().position(|h| h.pitch == note.pitch) {
                            self.held.swap_remove(old);
                            self.note(at, note.pitch, 0.0);
                        }
                        if self.held.len() < MAX_HELD {
                            self.sing(at, note.pitch, vel, words.get(which).copied().unwrap_or_default(), played.map(|p| p.hands));
                            self.held.push(Held { pitch: note.pitch, until: (time + played.map_or(note.len as f64, |p| p.len)).min(clip.start + clip.len + groove.late.max(0.0) as f64).max(time + 0.01) });
                        }
                    }
                }
            }
            self.clips = clips;
        }
    }

    /// Once it has the notes of everybody: in order, and only what makes sense.
    fn settle(&mut self) {
        // where they coincide, first the ones that end
        self.notes.sort_unstable_by(|a, b| a.at.cmp(&b.at).then((a.vel > 0.0).cmp(&(b.vel > 0.0))));
        let down = &mut self.down;
        // the end of what does not sound says nothing, and neither does striking
        // twice the same key at once: a note that lasts nothing would never end
        let mut struck = [usize::MAX; 128];
        self.notes.retain(|n| {
            let key = n.pitch as usize & 127;
            let was = std::mem::replace(&mut down[key], n.vel > 0.0);
            if n.vel > 0.0 { std::mem::replace(&mut struck[key], n.at) != n.at } else { was }
        });
    }

    fn take(&mut self, notes: &[NoteEvent]) {
        for n in notes {
            if self.notes.len() < self.notes.capacity() {
                self.notes.push(*n);
            }
        }
    }

    /// Before anything else in the block: what sounds came from somebody that
    /// is no longer there.
    fn hush(&mut self) {
        if std::mem::take(&mut self.hush) {
            self.notes.extend((0..128u8).filter(|p| self.down[*p as usize]).map(|pitch| NoteEvent { at: 0, pitch, ..Default::default() }));
        }
    }
}

/// A knob that moves another: the node and the parameter of both, and the places
/// of the second.
struct Tied {
    from: (usize, usize, &'static Param),
    to: (usize, usize, &'static Param),
    low: f64,
    high: f64,
}

/// What is said in the notes of a clip, if anything is.
pub(crate) fn words(notes: &[Note]) -> Vec<Sung> {
    if notes.iter().all(|n| n.word.is_empty()) {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by(|a, b| notes[*a].step.total_cmp(&notes[*b].step));
    let said: Vec<_> = order.iter().enumerate().map(|(k, i)| (notes[*i].word, k == 0 || { let before = notes[order[k - 1]]; before.step + before.len < notes[*i].step - 0.3 })).collect();
    let mut all = vec![Sung::default(); notes.len()];
    for (i, sung) in order.into_iter().zip(crate::lyrics::read(&said)) {
        all[i] = sung;
    }
    all
}

/// If somebody plays it, how: and no turn of what repeats is played as the one before.
fn played(module: &Module, clips: &mut [PlanClip], time: &Time) {
    if hand::asks(module)[0] <= 0.0 {
        return;
    }
    let mut all = Vec::new();
    for c in clips.iter_mut() {
        let Sound::Notes(notes, words) = &mut c.sound else { return };
        if let Some(cycle) = c.cycle.filter(|y| *y > 0.0 && words.is_empty() && notes.len() as f64 * c.len / y < 20_000.0) {
            let turns = (c.len / cycle).ceil() as usize;
            *notes = (0..turns).flat_map(|k| notes.iter().filter(|n| (n.step as f64) < cycle).map(move |n| Note { step: (n.step as f64 + k as f64 * cycle) as f32, ..*n })).filter(|n| (n.step as f64) < c.len).collect();
            c.cycle = None;
        }
        all.push((c.start, notes.clone()));
    }
    for (c, hands) in clips.iter_mut().zip(hand::play(module, &all, time)) {
        c.hands = hands;
    }
}

/// A clip of who sings aside: the phrases that are ready, and the notes of the others
/// to be sung as they are played.
fn sung(project: &Project, module: &Module, c: &crate::project::Clip, sr: f64) -> Vec<PlanClip> {
    let Content::Notes(notes) = &c.content else { return Vec::new() };
    let said = words(notes);
    let time = project.time();
    let mut left = vec![true; notes.len()];
    let mut parts = Vec::new();
    for (who, turn) in crate::sung::turns(module).into_iter().enumerate() {
        for phrase in crate::sung::phrases(project, &time, module, c, &said, turn) {
            let Some(take) = crate::sung::get(phrase.key).or_else(|| crate::sung::sketch(phrase.key)) else { continue };
            parts.push((phrase.start, who, Take::at_rate(&take, sr as f32)));
            // the notes that it left out, of a chord, are not sung either
            let (first, last) = (notes[phrase.from[0]].step, notes[phrase.from[phrase.from.len() - 1]].step);
            notes.iter().zip(&mut left).filter(|(n, _)| (first..last + 0.05).contains(&n.step)).for_each(|(_, l)| *l = false);
        }
    }
    let clip = |sound| PlanClip { start: c.start as f64, len: c.len as f64, cycle: c.cycle.map(f64::from), sound, hands: Vec::new() };
    let mut all = Vec::new();
    if left.contains(&true) {
        let some = |i: &usize| left[*i];
        all.push(clip(Sound::Notes((0..notes.len()).filter(some).map(|i| notes[i]).collect(), if said.is_empty() { said } else { (0..notes.len()).filter(some).map(|i| said[i]).collect() })));
    }
    if !parts.is_empty() {
        all.push(clip(Sound::Sung(parts)));
    }
    all
}

/// A phrase as it is sung live, from its start.
pub(crate) fn sketch(p: &crate::sung::Phrase) -> Take {
    const SR: f64 = 48000.0;
    let mut project = Project::default();
    let way = &p.way;
    let force = [0.2, 0.5, 0.8][way.force.min(2) as usize];
    // the words before the person: those who read English say Spanish badly
    let voice = if crate::voice::tongue(p.voice as f64) == p.tongue { p.voice } else { crate::voice::low(p.voice) as usize + if p.tongue == crate::lyrics::Tongue::English { 2 } else { 0 } };
    // its turn moves it a little, so that two that double are not one
    let params = serde_json::json!({"engine": 1, "voice": voice, "force": force, "glide": way.glide, "scoop": way.scoop, "human": way.human, "vibrato": way.vibrato, "rate": way.rate * (1.0 + (p.turn % 7) as f64 * 0.01), "wait": way.wait, "vel": way.vel, "rough": way.rough, "breath": 0.15 + 0.6 * way.whisper, "tune": (p.turn * 5 % 13) as f64 - 5.0});
    let ops = serde_json::json!([{"op": "tempo", "bpm": 120}, {"op": "add", "kind": "singer", "id": "s", "params": params}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": (p.len * 8.0).ceil(), "notes": []}]);
    let done = serde_json::from_value::<Vec<crate::ops::Op>>(ops).map_err(|e| e.to_string()).and_then(|ops| project.apply(&ops).map(|_| ()));
    debug_assert!(done.is_ok(), "{done:?}");
    let mut plan = Plan::new(&project, &Takes::new(), SR, |_| Default::default());
    // a step is an eighth of a second
    let notes = p.mouths.iter().zip(&p.notes).map(|((at, end, _), n)| Note { step: (at * 8.0) as f32, len: ((end - at) * 8.0) as f32, pitch: n.pitch, vel: n.vel, word: Default::default() }).collect();
    if let Some(clip) = plan.nodes.iter_mut().find(|n| n.id == "s").and_then(|n| n.clips.first_mut()) {
        clip.sound = Sound::Notes(notes, p.mouths.iter().map(|m| m.2).collect());
    }
    let mut render = crate::analysis::run(Engine::new(Box::new(plan), SR), &project.time(), 0.0, (p.len * 8.0) as f32, 0.3, &["s"]);
    let [l, r] = render.tracks.remove("s").unwrap_or_default();
    Take::of(SR, &l, &r)
}

pub struct Plan {
    nodes: Vec<Node>,
    needs: Needs,
    tied: Vec<Tied>,
    out: usize,
    time: Time,
    bars: Bars,
    swing: f64,
    looping: Loop,
    /// Samples that the song comes out late.
    latency: usize,
}

/// How many copies of a take, each with half of its samples, a zone can need:
/// what is hardly played higher than it was recorded needs none, and that is
/// less memory for an instrument of many samples.
pub fn copies(project: &Project, module: &Module, zone: &Zone, take: &Take, sr: f64) -> usize {
    // what they are moved by hand and by the arpeggio, and a bit of a wheel
    match module.kind.as_str() {
        "neighbours" => return 1,
        "crossroads" => {
            let up = ["a_semi", "b_semi", "c_semi", "d_semi"].iter().filter_map(|k| Some(module.get(module.spec().param(k)?))).fold(0.0, f32::max) + (zone.high as f32 - zone.root).max(0.0) + 2.0;
            return (up as f64 / 12.0 + (take.sr as f64 / sr).log2() - 0.5).ceil().clamp(0.0, COPIES as f64) as usize;
        }
        _ => {}
    }
    if module.kind != "sampler" || project.cable_to(&module.id, "pitch_cv").is_some() {
        return COPIES;
    }
    let get = |key: &str| module.spec().param(key).map_or(0.0, |p| module.get(p));
    let up = (zone.high as f32 - zone.root).max(0.0) + get("semi").max(0.0) + get("range") + get("p_env").abs() + 12.0 * (get("p_lfo").powi(3) + get("lfo2_pitch").powi(3));
    (up as f64 / 12.0 + (take.sr as f64 / sr).log2() - 0.5).ceil().clamp(0.0, COPIES as f64) as usize
}

impl Plan {
    pub fn new(project: &Project, takes: &Takes, sr: f64, meter: impl FnMut(&str) -> Meter) -> Plan {
        Plan::of(project, takes, sr, false, meter)
    }

    /// `live`: for the sound card, with the plugins whose windows are seen.
    pub fn of(project: &Project, takes: &Takes, sr: f64, live: bool, mut meter: impl FnMut(&str) -> Meter) -> Plan {
        // with what the blocks have
        let heard = project.heard();
        let project = &*heard;
        let order = order(project);
        let place = |id: &str| order.iter().position(|&m| project.modules[m].id == id);
        let channels: Vec<usize> = (0..order.len()).filter(|&i| project.modules[order[i]].kind == "channel").collect();
        let time = project.time();
        let mut nodes: Vec<Node> = order
            .iter()
            .map(|&m| {
                let module = &project.modules[m];
                let spec = module.spec();
                let params: Vec<f64> = spec.params.iter().map(|p| module.get(p) as f64).collect();
                let wire = |port: &str| {
                    let from = &project.cable_to(&module.id, port)?.from;
                    let source = place(&from.module)?;
                    let out = project.modules[order[source]].spec().outputs.iter().position(|p| p.key == from.port)?;
                    Some((source, out))
                };
                let clip = |c: &crate::project::Clip| if crate::sung::studio(module) { sung(project, module, c, sr) } else { vec![PlanClip {
                    start: c.start as f64,
                    len: c.len as f64,
                    cycle: c.cycle.map(f64::from),
                    sound: match &c.content {
                        Content::Notes(notes) => Sound::Notes(notes.clone(), words(notes)),
                        Content::Audio(s) => Sound::Audio { take: takes.get(&s.take).map(|t| Take::at_rate(t, sr as f32)), offset: s.offset as f64, gain: crate::dsp::db(s.gain as f64), fades: (s.fade_in as f64, s.fade_out as f64) },
                    },
                    hands: Vec::new(),
                }] };
                let mut clips: Vec<PlanClip> = module.clips.iter().filter(|c| !c.mute).flat_map(clip).collect();
                played(module, &mut clips, &time);
                Node {
                    id: module.id.clone(),
                    kind: spec.kind,
                    proc: match spec.plugin {
                        Some(plugin) => plugin.build(module, sr, live),
                        None => (spec.build)(sr),
                    },
                    smooth: params.clone(),
                    params,
                    steps: spec.params.iter().map(|p| p.jumps()).collect(),
                    wires: spec.inputs.iter().map(|p| wire(p.key)).collect(),
                    channels: if module.id == OUT { channels.clone() } else { channels.iter().copied().filter(|&c| project.modules[order[c]].route.as_ref() == Some(&module.id)).collect() },
                    route: module.route.as_ref().and_then(|r| place(r)),
                    family: Vec::new(),
                    hidden: false,
                    late: Vec::new(),
                    heard: 0,
                    behind: 0,
                    own: 0,
                    lanes: lanes(module),
                    before: None,
                    head: None,
                    feeds: 0,
                    hush: false,
                    down: [false; 128],
                    sent: Vec::with_capacity(if spec.player() { 2 * MAX_EVENTS } else { 0 }),
                    bend: 0.0,
                    groove: module.groove,
                    clips,
                    sample: module.sample.as_ref().and_then(|s| takes.get(s)).inspect(|t| t.prepare()).cloned(),
                    zones: crate::library::zones(module).iter().filter_map(|z| Some((z.clone(), takes.get(&z.take)?.clone()))).inspect(|(z, t)| t.prepare_up_to(copies(project, module, z, t, sr))).collect(),
                    held: Vec::with_capacity(MAX_HELD),
                    reached: f64::NAN,
                    notes: Vec::with_capacity(if spec.track == Track::Notes || spec.player() { 5 * MAX_EVENTS } else { 0 }),
                    preview: None,
                    keys: Vec::with_capacity(MAX_HELD),
                    rest: Rest::new(spec, sr),
                    took: 0.0,
                    outs: (0..spec.outputs.len() + spec.buses).map(|_| SILENCE).collect(),
                    main: if module.id == OUT { spec.outputs.len() } else { 0 },
                    meter: meter(&module.id),
                }
            })
            .collect();
        let out = nodes.iter().position(|n| n.id == OUT).expect("every project has an output");
        let latency = align(&mut nodes, out);
        for &c in &channels {
            // the way of each one to the master
            for up in std::iter::successors(Some(c), |&n| nodes[n].route).take(nodes.len()).collect::<Vec<_>>() {
                nodes[c].family.push(up);
                if up != c {
                    nodes[up].family.push(c);
                }
            }
        }
        for i in 0..nodes.len() {
            let port = |n: &Node| crate::catalog::spec(n.kind).and_then(|s| s.inputs.iter().position(|p| p.signal == SignalKind::Notes));
            let source = |n: &Node| port(n).and_then(|p| n.wires[p]).map(|w| w.0);
            nodes[i].before = source(&nodes[i]).filter(|&b| b < i);
            if nodes[i].sent.capacity() == 0 {
                nodes[i].head = std::iter::successors(nodes[i].before, |&n| source(&nodes[n])).take(nodes.len()).last();
            }
        }
        for i in 0..nodes.len() {
            let mut feeds = 0xcbf2_9ce4_8422_2325u64;
            let sources = nodes[i].before.into_iter().chain((0..nodes.len()).filter(|&n| nodes[n].head == Some(i)));
            for byte in sources.flat_map(|n| nodes[n].id.bytes().chain([0])) {
                feeds = (feeds ^ byte as u64).wrapping_mul(0x100_0000_01b3);
            }
            nodes[i].feeds = feeds;
        }
        let find = |id: &str, key: &str| {
            let node = nodes.iter().position(|n| n.id == id)?;
            let params = crate::catalog::spec(nodes[node].kind)?.params;
            let at = params.iter().position(|p| p.key == key)?;
            Some((node, at, &params[at]))
        };
        let tie = |l: &crate::project::Link| {
            let to = find(&l.to, &l.key)?;
            Some(Tied { from: find(&l.id, &l.param)?, to, low: to.2.to_knob(l.low) as f64, high: to.2.to_knob(l.high) as f64 })
        };
        let tied = project.links.iter().filter_map(tie).collect();
        let needs = needs(&nodes);
        Plan { nodes, needs, tied, out, time, bars: project.bars(), swing: project.swing as f64, looping: project.looping, latency }
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }
}

fn lanes(module: &crate::project::Module) -> Vec<Lane> {
    let spec = module.spec();
    let lane = |(key, points): (&String, &Vec<crate::project::Point>)| {
        let at = spec.params.iter().position(|p| p.key == key)?;
        let param = &spec.params[at];
        let points: Vec<_> = points.iter().map(|p| (p.step as f64, param.to_knob(p.value) as f64)).collect();
        (!points.is_empty()).then_some(Lane { at, param, points, over: false })
    };
    module.lanes.iter().filter_map(lane).collect()
}

/// Who has to wait for whom, so that in any order each one hears the same: what
/// feeds it goes before, and what brings it the previous block, after.
fn needs(nodes: &[Node]) -> Needs {
    let reads = nodes.iter().enumerate().flat_map(|(i, n)| n.wires.iter().flatten().map(|w| w.0).chain(n.channels.iter().copied()).chain(n.before).map(move |from| (from.min(i), from.max(i))));
    // what goes out by MIDI is a single line
    let outside: Vec<usize> = (0..nodes.len()).filter(|&i| nodes[i].kind == "midi_out").collect();
    Needs::new(nodes.len(), reads.filter(|(a, b)| a != b).chain(outside.windows(2).map(|w| (w[0], w[1]))))
}

/// Delays what arrives early, so that everything that is added was played at the
/// same time. Returns how late the song comes out.
fn align(nodes: &mut [Node], out: usize) -> usize {
    let latency = |n: &Node| crate::catalog::spec(n.kind).map_or(0, |s| (s.latency)(&n.params)) + n.proc.latency();
    // what comes from the sends of the master went through the desk already, and
    // what comes from its insert, also through the returns
    let mut round = vec![0; nodes.len()];
    for i in (0..nodes.len()).filter(|&i| i != out) {
        round[i] = nodes[i].wires.iter().flatten().map(|&(from, port)| match port {
            // it only records it: what it plays does not wait for it
            _ if nodes[i].kind == "audio" => 0,
            _ if from == out => if port < SENDS { 1 } else { 2 },
            _ if from < i => round[from],
            _ => 0,
        }).chain(nodes[i].channels.iter().map(|&c| if c < i { round[c] } else { 0 })).max().unwrap_or(0);
    }
    // how late what each one gives is
    let mut gives = vec![0; nodes.len()];
    let arrive = |nodes: &mut [Node], gives: &mut [usize], i: usize, desk: usize, mix: usize| {
        // other cables that go back up are left as they are
        let from: Vec<Option<usize>> = nodes[i].wires.iter().map(|w| match *w {
            Some(_) if nodes[i].kind == "audio" => None,
            Some((from, port)) if from == out => Some(BLOCK + if port < SENDS { desk } else { mix }),
            Some((from, _)) if from < i => Some(gives[from]),
            _ => None,
        }).collect();
        let last = from.iter().flatten().copied().chain(nodes[i].channels.iter().map(|&c| gives[c])).max().unwrap_or(0);
        nodes[i].late = from.iter().map(|f| f.and_then(|f| Late::new(last - f))).collect();
        for c in nodes[i].channels.clone() {
            // of a channel that comes to another, only its sound
            let first = Late::new(last - gives[c]);
            nodes[i].late.extend([first].into_iter().chain((1..OUTS).map(|_| None)));
        }
        nodes[i].own = latency(&nodes[i]);
        gives[i] = last + nodes[i].own;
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
    for i in 0..nodes.len() {
        if let Some(&(from, port)) = nodes[i].wires.first().and_then(Option::as_ref).filter(|_| nodes[i].kind == "audio") {
            nodes[i].heard = if from != out { gives[from] } else if port < SENDS { desk } else { mix };
        }
    }
    let mut late: Vec<Option<Late>> = nodes[out].wires.iter().enumerate().map(|(port, w)| {
        let (from, _) = (*w)?;
        if port < SENDS && from < out { Late::new(mix.saturating_sub(gives[from])) } else { None }
    }).collect();
    for c in channels {
        late.push(Late::new(mix.saturating_sub(gives[c])));
        late.extend((0..SENDS).map(|_| Late::new(desk.saturating_sub(gives[c]))));
        late.push(Late::new(mix.saturating_sub(gives[c])));
    }
    let insert = nodes[out].wires[SENDS].filter(|w| w.0 < out).map(|w| gives[w.0]);
    nodes[out].late = late;
    nodes[out].own = latency(&nodes[out]);
    nodes[out].behind = insert.unwrap_or(mix).max(mix) + nodes[out].own;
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
            if cable || (module.id == OUT && other.kind == "channel") || other.route.as_ref() == Some(&module.id) {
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

pub type Frame = [f64; 2];
/// What comes from the sound card, or goes to it.
pub type Heard = [f32; 2];

/// Where what is recorded goes.
pub struct Sink {
    /// The audio track whose cable is recorded, or what comes from the card.
    pub from: Option<usize>,
    pub to: Producer<Heard>,
    /// Samples that it is late.
    pub late: Arc<AtomicU32>,
}

pub enum Message {
    Plan(Box<Plan>),
    Param { node: usize, param: usize, value: f64 },
    Tempo { time: Box<Time>, swing: f64 },
    Loop(Loop),
    Play,
    Stop,
    Seek(f64),
    /// Plays and gives what comes in, after waiting for some steps with the click.
    /// Without sinks, only the keys are told.
    Record { sinks: Vec<Sink>, wait: f64 },
    /// Goes on playing, without recording.
    PunchOut,
    /// How loud it is; 0 is off.
    Click(f64),
    /// How loud it is while it counts before recording.
    Count(f64),
    /// Where the sound card leaves what it hears.
    Input(Option<Consumer<Heard>>),
    Preview { node: usize, pitch: u8 },
    /// Hear only a part of a module.
    Listen { node: usize, part: usize },
    /// A key that somebody presses, or lets go with a velocity of 0.
    Key { node: usize, tag: u16, pitch: u8, vel: f64 },
    /// A MIDI keyboard, and which module it plays.
    Keyboard(Option<Consumer<[u8; 3]>>),
    /// Where the notes for other synthesizers go, with the sample since the
    /// engine started in which each one happens.
    MidiOut(Option<Producer<(u64, Sent)>>),
    Aim(Option<(usize, u16)>),
    /// The clock of another machine rules the song.
    Follow(Option<Box<Follow>>),
}

/// What the engine no longer needs, to be freed in another thread.
pub enum Garbage {
    Plan(Box<Plan>),
    Time(Box<Time>),
    Sinks(Vec<Sink>),
    Follow(Box<Follow>),
    Input(Consumer<Heard>),
    Keyboard(Consumer<[u8; 3]>),
    MidiOut(Producer<(u64, Sent)>),
}

/// A key that was played by hand while recording, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The one that came with the message or the aim.
    pub tag: u16,
    pub pitch: u8,
    pub vel: f64,
    pub step: f64,
}

/// As the tag of a hit: the recording is over.
pub const OVER: u16 = u16::MAX;

/// Among the frames of a recording, that the loop started again: at the step
/// that goes at its right.
pub const TURN: f32 = f32::NEG_INFINITY;

/// The metronome.
struct Click {
    level: f64,
    /// When it counts before recording.
    count: f64,
    freq: f64,
    /// Seconds since it was hit.
    t: f64,
    out: [f64; BLOCK],
}

impl Click {
    /// `wait`: steps that are left until the song starts, below 0.
    fn block(&mut self, bars: &Bars, (from, wait): (f64, f64), per_sample: f64, sounding: bool, sr: f64) {
        let (ahead, strong) = if wait < 0.0 {
            let meter = bars.meter(from);
            let beat = (wait / meter.beat()).ceil();
            (beat * meter.beat() - wait, (beat as i64).rem_euclid(meter.beats as i64) == 0)
        } else {
            let (at, strong) = bars.beat(from);
            (at - from, strong)
        };
        let at = (ahead / per_sample) as usize;
        for (i, out) in self.out.iter_mut().enumerate() {
            if sounding && i == at {
                self.t = 0.0;
                self.freq = if strong { 1760.0 } else { 1175.0 };
            }
            let level = if wait < 0.0 { self.count } else { self.level };
            *out = level * if self.t < 0.08 && self.freq > 0.0 { (self.t * self.freq * std::f64::consts::TAU).sin() * (-self.t / 0.012).exp() * 0.35 } else { 0.0 };
            self.t += 1.0 / sr;
        }
    }
}

/// What is the same for all the modules in a block.
struct Moment<'a> {
    sr: f64,
    playing: bool,
    from: f64,
    spans: &'a [Span],
    per_sample: f64,
    step_seconds: f64,
    time: &'a Time,
    bars: &'a Bars,
    swing: f64,
    /// The one that the keyboard plays, its wheel and how hard the keys are pressed.
    aim: Option<(usize, f64, f64)>,
    input: (&'a [f64; BLOCK], &'a [f64; BLOCK]),
    glide: f64,
    fall: f64,
    frame: u64,
    nodes: *mut Node,
    midi_out: *mut Option<Producer<(u64, Sent)>>,
}

// SAFETY: each thread only changes the module that it was given, and `needs` does
// not give one while another that reads it is at work, nor two that send MIDI.
unsafe impl Sync for Moment<'_> {}

impl Moment<'_> {
    /// The work of a module in this block.
    fn node(&self, i: usize) {
        // each one, as any thread can do it and all of them have to give the same
        let _quiet = crate::dsp::Quiet::new();
        let nodes: *const Node = self.nodes;
        // SAFETY: each one is given once in a block, to a single thread.
        let node = unsafe { &mut *self.nodes.add(i) };
        for ((s, &p), &jumps) in node.smooth.iter_mut().zip(&node.params).zip(&node.steps) {
            *s = if jumps { p } else { *s + (p - *s) * self.glide };
        }
        if node.notes.capacity() > 0 {
            if let Some(player) = node.before {
                // SAFETY: as in `Inputs`.
                node.take(unsafe { &(*nodes.add(player)).sent });
            }
            node.settle();
        }
        let (wheel, pressure) = self.aim.filter(|a| a.0 == i).map_or((0.0, 0.0), |a| (a.1, a.2));
        let cx = Context {
            sr: self.sr,
            playing: self.playing,
            from: self.from,
            spans: self.spans,
            per_sample: self.per_sample,
            step_seconds: self.step_seconds,
            time: self.time,
            bars: self.bars,
            swing: node.groove.swing.map_or(self.swing, |s| s as f64 * 0.5),
            bend: node.bend,
            wheel,
            pressure,
            notes: &node.notes,
            clips: &node.clips,
            sample: node.sample.as_deref(),
            zones: &node.zones,
            input: self.input,
            soloing: node.hidden,
        };
        if node.sent.capacity() > 0 {
            node.sent.clear();
            node.proc.play(&cx, &node.smooth, &mut node.sent);
            let mut said = [0.0; SAID];
            node.proc.tell(&mut said);
            node.meter.said.iter().zip(said).for_each(|(slot, x)| slot.store((x as f32).to_bits(), Relaxed));
            // some of them also have a signal to move knobs
            if node.outs.len() > 1 {
                let inputs = Inputs { nodes, of: PhantomData, wires: &node.wires, channels: &node.channels, late: &node.late, me: i };
                node.proc.process(&cx, &node.smooth, &inputs, &mut node.outs);
            }
            return;
        }
        // SAFETY: as in `Inputs`.
        let source = |(from, out): (usize, usize)| unsafe { &(&(*nodes.add(from)).outs)[out] };
        let wires = node.wires.len();
        let (inputs, desk) = node.late.split_at_mut(wires);
        for (late, wire) in inputs.iter_mut().zip(&node.wires) {
            if let (Some(late), Some(wire)) = (late, wire) {
                late.pass(source(*wire));
            }
        }
        for (late, &channel) in desk.as_chunks_mut::<OUTS>().0.iter_mut().zip(&node.channels) {
            for (out, late) in late.iter_mut().enumerate() {
                if let Some(late) = late {
                    late.pass(source((channel, out)));
                }
            }
        }
        let inputs = Inputs { nodes, of: PhantomData, wires: &node.wires, channels: &node.channels, late: &node.late, me: i };
        let mut cost = 0.0;
        // what was sung aside comes without notes
        let aside = |c: &PlanClip| matches!(c.sound, Sound::Sung(_)) && cx.spans.iter().any(|s| s.to > c.start - 1.0 / cx.step_seconds && s.from < c.start + c.len + 1.0 / cx.step_seconds);
        if node.kind == "singer" && node.clips.iter().any(aside) {
            node.rest.still = 0;
        }
        if !node.rest.sleeps(&node.smooth, &node.notes, &node.down, &inputs) {
            let start = Instant::now();
            node.proc.process(&cx, &node.smooth, &inputs, &mut node.outs);
            cost = start.elapsed().as_secs_f64() * self.sr / BLOCK as f64;
            node.rest.after(&mut node.outs);
        }
        node.took = cost;
        // half a second, more or less
        let known = node.meter.cost() as f64;
        node.meter.cost.store(((known + (cost - known) * 0.003) as f32).to_bits(), Relaxed);
        // SAFETY: only these touch it, and `needs` puts them in a row.
        if node.kind == "midi_out"
            && let Some(out) = unsafe { &mut *self.midi_out }
        {
            node.proc.send(&cx, &node.smooth, &mut |at, message| {
                let _ = out.push((self.frame + at as u64, message));
            });
        }

        let Some(main) = node.outs.get(node.main) else { return };
        let peak = main.l.iter().chain(&main.r).fold(0.0, |m: f64, x| if x.is_finite() { m.max(x.abs()) } else { f64::INFINITY });
        if peak > 1000.0 {
            // a loop that got out of hand
            node.outs.fill_with(|| SILENCE);
        } else {
            node.meter.peak.store((peak as f32).max(node.meter.peak() * self.fall as f32).to_bits(), Relaxed);
            node.meter.reduction.store((node.proc.reduction() as f32).to_bits(), Relaxed);
            let before = if node.wires.is_empty() { None } else { inputs.get(0) };
            node.meter.look(before, main, node.proc.reduction());
            let mut said = [0.0; SAID];
            node.proc.tell(&mut said);
            node.meter.said.iter().zip(said).for_each(|(slot, x)| slot.store((x as f32).to_bits(), Relaxed));
        }
    }
}

pub struct Engine {
    /// Others that share the work.
    pub crew: Option<Crew>,
    helped: bool,
    load: f64,
    /// The part of its time that a block takes, all together, on average.
    pub busy: f64,
    plan: Box<Plan>,
    sr: f64,
    pub playing: bool,
    pub step: f64,
    /// It was stopped until now: the knobs start where the song says.
    starting: bool,
    /// Steps left before it starts to record.
    wait: f64,
    sinks: Vec<Sink>,
    /// The next frame that is recorded is the first of a turn.
    turn: Option<f64>,
    follow: Option<Box<Follow>>,
    /// The song with the tempo of the other machine.
    outside: Time,
    recording: bool,
    /// Where to tell the keys that are played.
    pub hits: Option<Producer<Hit>>,
    keyboard: Option<Consumer<[u8; 3]>>,
    midi_out: Option<Producer<(u64, Sent)>>,
    /// Samples since it started.
    frame: u64,
    aim: Option<(usize, u16)>,
    /// Keys of the MIDI keyboard that sound, and those that only the pedal holds.
    down: [bool; 128],
    held: [bool; 128],
    pedal: bool,
    /// Semitones.
    bend: f64,
    wheel: f64,
    pressure: f64,
    /// The loudest that came in, which falls slowly.
    pub heard: f64,
    ticks: Delay,
    source: Option<Consumer<Heard>>,
    /// It has enough stored not to run out at once.
    primed: bool,
    /// Samples since the sound card asked for more, and the most that it asked
    /// for at once.
    since: usize,
    most: usize,
    input: Signal,
    click: Click,
    glide: f64,
    fall: f64,
    /// What is left of the last block when the sound card asks for less.
    spare: usize,
}

/// Semitones that the wheel moves the pitch, up and down.
const BEND: f64 = 2.0;

/// Frames that wait between the input and the engine, whose clocks differ.
const CUSHION: usize = 768;

impl Engine {
    pub fn new(plan: Box<Plan>, sr: f64) -> Self {
        crate::dsp::prepare_fft();
        Engine {
            plan,
            sr,
            playing: false,
            step: 0.0,
            starting: false,
            wait: 0.0,
            sinks: Vec::new(),
            turn: None,
            follow: None,
            outside: Time::steady(120.0),
            recording: false,
            crew: None,
            helped: false,
            load: 0.0,
            busy: 0.0,
            hits: None,
            keyboard: None,
            midi_out: None,
            frame: 0,
            aim: None,
            down: [false; 128],
            held: [false; 128],
            pedal: false,
            bend: 0.0,
            wheel: 0.0,
            pressure: 0.0,
            heard: 0.0,
            ticks: Delay::new(1 << 14),
            source: None,
            primed: false,
            since: 0,
            most: 0,
            input: SILENCE,
            click: Click { level: 0.0, count: 1.0, freq: 0.0, t: 0.0, out: [0.0; BLOCK] },
            glide: pole(0.01, sr / BLOCK as f64),
            fall: (-(BLOCK as f64) / (0.25 * sr)).exp(),
            spare: 0,
        }
    }

    /// Where a module is, for the messages.
    pub fn find(&self, id: &str) -> Option<usize> {
        self.plan.find(id)
    }

    pub fn sr(&self) -> f64 {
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

    fn tell(&mut self, tag: u16, pitch: u8, vel: f64) {
        if self.recording && (self.playing || tag == OVER) && let Some(hits) = &mut self.hits {
            let _ = hits.push(Hit { tag, pitch, vel, step: self.step - self.wait.max(0.0) });
        }
    }

    fn end_recording(&mut self) -> Option<Garbage> {
        self.tell(OVER, 0, 0.0);
        self.recording = false;
        self.turn = None;
        Some(std::mem::take(&mut self.sinks)).filter(|s| s.capacity() > 0).map(Garbage::Sinks)
    }

    fn key(&mut self, node: usize, tag: u16, pitch: u8, vel: f64) {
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
                    self.played(a, b as f64 / 127.0);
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
                (0xe0, _) => self.bend = ((b as i32 & 127) * 128 + (a as i32 & 127) - 8192) as f64 / 8192.0 * BEND,
                (0xb0, _) if a == 1 => self.wheel = b as f64 / 127.0,
                (0xd0, _) => self.pressure = a as f64 / 127.0,
                (0xb0, _) if a == 123 || a == 120 => self.lift_all(),
                _ => {}
            }
        }
    }

    fn played(&mut self, pitch: u8, vel: f64) {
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

    /// The knobs that were moved by hand go back to what the song says.
    fn obey(&mut self, starting: bool) {
        self.starting |= starting;
        for lane in self.plan.nodes.iter_mut().flat_map(|n| &mut n.lanes) {
            lane.over = false;
        }
    }

    pub fn handle(&mut self, message: Message) -> Option<Garbage> {
        match message {
            Message::Plan(mut plan) => {
                for sink in &mut self.sinks {
                    // one that is gone goes on in silence, so that nothing moves
                    sink.from = sink.from.map(|n| self.plan.nodes.get(n).and_then(|n| plan.find(&n.id)).unwrap_or(usize::MAX));
                }
                self.aim = self.aim.and_then(|(node, tag)| Some((plan.find(&self.plan.nodes.get(node)?.id)?, tag)));
                for new in &mut plan.nodes {
                    if let Some(old) = self.plan.nodes.iter_mut().find(|n| n.id == new.id && n.kind == new.kind) {
                        if !old.proc.gone() {
                            std::mem::swap(&mut new.proc, &mut old.proc);
                            new.rest.still = old.rest.still;
                        }
                        std::mem::swap(&mut new.smooth, &mut old.smooth);
                        std::mem::swap(&mut new.outs, &mut old.outs);
                        std::mem::swap(&mut new.held, &mut old.held);
                        new.reached = old.reached;
                        std::mem::swap(&mut new.keys, &mut old.keys);
                        new.down = old.down;
                        new.bend = old.bend;
                        new.hush = old.hush || new.feeds != old.feeds;
                        for lane in &mut new.lanes {
                            lane.over = old.lanes.iter().any(|l| l.over && l.at == lane.at && l.points == lane.points);
                            if lane.over {
                                // it stays where the hand left it
                                new.params[lane.at] = old.params[lane.at];
                            }
                        }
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
                let node = self.plan.nodes.get_mut(node)?;
                if let Some(p) = node.params.get_mut(param) {
                    *p = value;
                }
                if let Some(lane) = node.lanes.iter_mut().find(|l| l.at == param) {
                    lane.over = true;
                }
            }
            Message::Tempo { mut time, swing } => {
                self.plan.swing = swing;
                std::mem::swap(&mut self.plan.time, &mut time);
                return Some(Garbage::Time(time));
            }
            Message::Loop(looping) => self.plan.looping = looping,
            Message::Play if self.follow.is_some() => self.follow.iter_mut().for_each(|f| f.held = false),
            Message::Play => {
                self.obey(!self.playing);
                self.playing = true;
            }
            Message::Stop => {
                if let Some(f) = &mut self.follow {
                    (f.playing, f.held) = (false, true);
                }
                return self.stop();
            }
            Message::Follow(follow) => {
                self.outside.become_steady(self.plan.time.bpm(self.step));
                return std::mem::replace(&mut self.follow, follow).map(Garbage::Follow);
            }
            Message::Seek(step) => {
                self.step = step.max(0.0);
                self.release();
                self.obey(false);
            }
            Message::Record { sinks, wait } => {
                self.recording = true;
                if self.follow.is_none() {
                    self.obey(!self.playing);
                    self.playing = true;
                    self.wait = wait;
                }
                // the panel only knows more or less where it was
                self.turn = self.playing.then_some(self.step);
                return Some(std::mem::replace(&mut self.sinks, sinks)).filter(|s| s.capacity() > 0).map(Garbage::Sinks);
            }
            Message::PunchOut => return self.end_recording(),
            Message::Click(level) => self.click.level = level,
            Message::Count(level) => self.click.count = level,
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
            Message::MidiOut(out) => return std::mem::replace(&mut self.midi_out, out).map(Garbage::MidiOut),
            Message::Aim(aim) => {
                self.lift_all();
                self.aim = aim;
            }
            Message::Preview { node, pitch } => {
                if let Some(node) = self.plan.nodes.get_mut(node) {
                    if let Some((old, ..)) = node.preview.filter(|_| node.held.len() < node.held.capacity()) {
                        // let go of the last one in the next block
                        node.held.push(Held { pitch: old, until: f64::NEG_INFINITY });
                    }
                    node.preview = Some((pitch, 200, true));
                }
            }
        }
        None
    }

    fn stop(&mut self) -> Option<Garbage> {
        self.playing = false;
        self.obey(false);
        let sinks = self.end_recording();
        self.wait = 0.0;
        sinks
    }

    /// Seconds of sound that were made.
    fn made(&self) -> f64 {
        self.frame as f64 / self.sr
    }

    /// The sound card asks for more, at `now`; `late` is what it takes until it
    /// is heard. To follow others, and to know how much of the input has to wait.
    pub fn wake(&mut self, now: f64, late: f64) {
        if self.since > self.most {
            self.most = self.since.min(8192);
            // what waits is little for so many: better a hole now than later
            self.primed &= self.recording;
        }
        self.since = 0;
        let made = self.made() - self.spare as f64 / self.sr;
        if let Some(f) = &mut self.follow {
            f.wake(now, made, late);
        }
    }

    /// Before each block, what the other machine says.
    pub fn attend(&mut self) -> Option<Garbage> {
        let (made, latency) = (self.made(), self.plan.latency as f64 / self.sr);
        let follow = self.follow.as_mut()?;
        let turn = follow.attend(made, latency);
        if follow.told > 0.0 && follow.told != self.outside.bpm(0.0) {
            self.outside.become_steady(follow.told);
        }
        match turn {
            Turn::Nothing => None,
            Turn::Stop => self.stop(),
            Turn::Play(step) | Turn::Jump(step) => {
                self.obey(!self.playing);
                self.playing = true;
                self.step = step;
                self.release();
                self.turn = self.recording.then_some(step);
                None
            }
        }
    }

    /// The tempo of the other machine, once it is known.
    pub fn outside(&self) -> Option<f64> {
        self.follow.as_ref().map(|f| f.told).filter(|t| *t > 0.0)
    }

    fn read_input(&mut self) {
        self.input = SILENCE;
        let Some(source) = &mut self.source else { return };
        let ready = source.slots();
        let cushion = CUSHION.max(self.most + self.most / 2);
        self.primed = if self.primed { ready >= BLOCK } else { ready >= cushion };
        if !self.primed {
            return;
        }
        // the input runs faster, or it was late and now it comes all together
        for _ in 0..if ready > (cushion * 3).clamp(CUSHION * 6, 15_000) { ready - cushion } else { 0 } {
            let _ = source.pop();
        }
        for (l, r) in self.input.l.iter_mut().zip(&mut self.input.r) {
            [*l, *r] = source.pop().unwrap_or_default().map(|x| if x.is_finite() { x as f64 } else { 0.0 });
        }
        let peak = self.input.l.iter().chain(&self.input.r).fold(0f64, |m, x| m.max(x.abs()));
        self.heard = peak.max(self.heard * self.fall);
    }

    fn block(&mut self) {
        let start = Instant::now();
        self.heard = if self.source.is_some() { self.heard } else { 0.0 };
        self.read_input();
        self.read_keyboard();
        let from = self.step;
        let (made, latency) = (self.made(), self.plan.latency as f64 / self.sr);
        let mut others = self.follow.as_mut().filter(|f| f.told > 0.0);
        let followed = others.is_some();
        let time = if followed { &self.outside } else { &self.plan.time };
        let per_sample = if let Some(f) = others.as_mut().filter(|f| f.playing) {
            f.advance(made, latency, self.sr, BLOCK)
        } else if time.moves() {
            // so that at the end of each block it is exactly where it has to be
            (time.step(time.seconds(from) + BLOCK as f64 / self.sr) - from) / BLOCK as f64
        } else {
            time.bpm(from) * 4.0 / 60.0 / self.sr
        };
        let ahead = per_sample * BLOCK as f64;
        let mut spans = [Span { from, to: from + ahead, at: 0, n: BLOCK }; 2];
        let mut count = 0;
        let mut turned = None;
        let waiting = self.playing && self.wait > 0.0;
        self.click.block(&self.plan.bars, if waiting { (from, -self.wait) } else { (from, 0.0) }, per_sample, self.playing && (self.click.level > 0.0 || waiting), self.sr);
        if waiting {
            self.wait -= ahead;
        } else if self.playing {
            count = 1;
            self.step = spans[0].to;
            let Loop { on, start, end } = self.plan.looping;
            let (start, end) = (start as f64, end as f64);
            // sums are never exact: without a margin, a turn could last one more
            let margin = 1e-6 * per_sample;
            if on && from < end && self.step >= end - margin {
                let n = (((end - from - margin) / per_sample).ceil() as usize).clamp(1, BLOCK);
                spans[0] = Span { from, to: end, at: 0, n };
                self.step = start + (BLOCK - n) as f64 * per_sample;
                if n < BLOCK {
                    spans[1] = Span { from: start, to: self.step, at: n, n: BLOCK - n };
                    count = 2;
                } else {
                    self.release();
                }
                turned = Some(n);
            }
        }
        let spans = &spans[..count];
        let time = if followed { &self.outside } else { &self.plan.time };
        let swing = self.plan.swing * 0.5;
        let looping = self.plan.looping;
        for node in &mut self.plan.nodes {
            // its sound is that of a while ago, and so are its knobs
            let mut then = from - (node.behind - node.own) as f64 * per_sample;
            if count > 0 && looping.on && from >= looping.start as f64 && from < looping.end as f64 && then < looping.start as f64 {
                then += (looping.end - looping.start) as f64;
            }
            for lane in node.lanes.iter().filter(|l| !l.over) {
                node.params[lane.at] = lane.value(then);
                if self.starting {
                    node.smooth[lane.at] = node.params[lane.at];
                }
            }
            if node.notes.capacity() > 0 {
                node.sequence(spans, per_sample, node.groove.swing.map_or(swing, |s| s as f64 * 0.5), looping);
            }
            node.bend *= 1.0 - self.glide;
        }
        for t in &self.plan.tied {
            let place = t.from.2.to_knob(self.plan.nodes[t.from.0].params[t.from.1] as f32) as f64;
            let value = t.to.2.clean(t.to.2.from_knob((t.low + (t.high - t.low) * place) as f32)) as f64;
            let node = &mut self.plan.nodes[t.to.0];
            node.params[t.to.1] = value;
            if self.starting {
                node.smooth[t.to.1] = value;
            }
        }
        if let Some(node) = self.aim.and_then(|a| self.plan.nodes.get_mut(a.0)) {
            node.bend += self.bend * self.glide;
        }
        for i in 0..self.plan.nodes.len() {
            // the track of an instrument goes through what it has before
            if let Some(head) = self.plan.nodes[i].head {
                let (first, rest) = self.plan.nodes.split_at_mut(i);
                first[head].take(&rest[0].notes);
                rest[0].notes.clear();
            }
        }
        for node in &mut self.plan.nodes {
            node.hush();
        }
        self.starting = false;
        let soloing = self.plan.nodes.iter().any(|n| n.kind == "channel" && n.params[channel::SOLO] > 0.5);
        for i in 0..self.plan.nodes.len() {
            self.plan.nodes[i].hidden = soloing && !self.plan.nodes[i].family.iter().any(|&n| self.plan.nodes[n].params[channel::SOLO] > 0.5);
        }
        // at once when there is more, slowly when there is less
        self.load = self.plan.nodes.iter().map(|n| n.took).sum::<f64>().max(self.load * 0.99);
        let moment = Moment {
            sr: self.sr,
            playing: count > 0,
            from,
            spans,
            per_sample,
            // what follows another is not told each small correction
            step_seconds: if followed { 15.0 / time.bpm(from) } else { 1.0 / (per_sample * self.sr) },
            time,
            bars: &self.plan.bars,
            swing,
            aim: self.aim.map(|a| (a.0, self.wheel, self.pressure)),
            input: (&self.input.l, &self.input.r),
            glide: self.glide,
            fall: self.fall,
            frame: self.frame,
            nodes: self.plan.nodes.as_mut_ptr(),
            midi_out: &raw mut self.midi_out,
        };
        // in a small song they would cost more than they give
        match &mut self.crew {
            Some(crew) if self.load > if self.helped { 0.12 } else { 0.18 } => {
                self.helped = true;
                crew.run(&self.plan.needs, &|i| moment.node(i));
            }
            _ => {
                self.helped = false;
                (0..self.plan.nodes.len()).for_each(|i| moment.node(i));
            }
        }
        if count > 0 && !self.sinks.is_empty() {
            self.write_down(turned);
        }
        self.frame += BLOCK as u64;
        self.since += BLOCK;
        self.busy += (start.elapsed().as_secs_f64() * self.sr / BLOCK as f64 - self.busy) * 0.003;
    }

    /// Gives what is recorded of this block. `turned`: the sample at which the
    /// loop started again.
    fn write_down(&mut self, turned: Option<usize>) {
        static NOTHING: Signal = SILENCE;
        let first = self.turn.take();
        let start = self.plan.looping.start;
        for sink in &mut self.sinks {
            let signal = match sink.from {
                None => &self.input,
                Some(n) => {
                    let node = self.plan.nodes.get(n);
                    sink.late.store(node.map_or(0, |n| n.heard) as u32, Relaxed);
                    node.and_then(|n| *n.wires.first()?).map_or(&NOTHING, |(from, out)| &self.plan.nodes[from].outs[out])
                }
            };
            if let Some(step) = first {
                let _ = sink.to.push([TURN, step as f32]);
            }
            for i in 0..=BLOCK {
                if turned == Some(i) {
                    let _ = sink.to.push([TURN, start]);
                }
                if i < BLOCK {
                    let _ = sink.to.push([signal.l[i] as f32, signal.r[i] as f32]);
                }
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
            let tick = self.ticks.read(self.plan.latency as f64);
            (*l, *r) = ((out.l[i] + tick) as f32, (out.r[i] + tick) as f32);
            self.spare -= 1;
        }
    }

    /// See `Player::render_all`.
    pub fn render_all(&mut self, data: &mut [f32], channels: usize, messages: &mut dyn FnMut(&mut Self)) {
        for frame in data.chunks_mut(channels.max(1)) {
            let (mut l, mut r) = (0.0, 0.0);
            self.render(&mut std::iter::once((&mut l, &mut r)), messages);
            let node = &self.plan.nodes[self.plan.out];
            let speakers = crate::surround::speakers(node.params[output::FORMAT] as usize);
            if node.params[output::FORMAT] > 0.5 && node.params[output::EARS] < 0.5 && frame.len() >= speakers.len() {
                let i = BLOCK - self.spare - 1;
                // the click goes where the song has the least: in front, alone
                let click = l - node.outs[node.main].l[i] as f32;
                frame.fill(0.0);
                for (to, s) in frame.iter_mut().zip(speakers) {
                    let pair = &node.outs[node.main + 1 + s.feed / 2];
                    *to = if s.feed % 2 == 0 { pair.l[i] } else { pair.r[i] } as f32 + if s.feed == 2 { click } else { 0.0 };
                }
                continue;
            }
            match frame {
                [one] => *one = (l + r) * 0.5,
                [left, right, others @ ..] => {
                    (*left, *right) = (l, r);
                    others.fill(0.0);
                }
                [] => {}
            }
        }
    }

    /// The outputs of a module in the last block, and its knobs. After those of
    /// its cables, those that only the desk sees.
    pub fn outs(&self, id: &str) -> Option<(&[Signal], &[f64])> {
        self.plan.nodes.iter().find(|n| n.id == id).map(|n| (&n.outs[..], &n.smooth[..]))
    }

    /// What a module played in the last block.
    pub fn notes(&self, id: &str) -> &[NoteEvent] {
        self.plan.nodes.iter().find(|n| n.id == id).map_or(&[], |n| &n.notes)
    }

    /// What each module takes of a core, from 0 to 1.
    pub fn costs(&self) -> impl Iterator<Item = (&str, f32)> {
        self.plan.nodes.iter().map(|n| (n.id.as_str(), n.meter.cost()))
    }

    /// For rendering without a sound card: one block of every module, and the
    /// gain of the limiter of the master.
    pub fn step_block(&mut self, mut each: impl FnMut(&str, &Signal)) -> f64 {
        self.block();
        for node in &self.plan.nodes {
            if let Some(main) = node.outs.get(node.main) {
                each(&node.id, main);
            }
        }
        self.plan.nodes[self.plan.out].proc.limiting()
    }
}

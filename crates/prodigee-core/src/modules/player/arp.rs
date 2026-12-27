use super::{Base, LENGTHS, Later, Pulse, Queue, RATES, Turn, dice};
use crate::catalog::{PITCH, Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{BLOCK, Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];
/// Which of the keys that are held, from the lowest: each is a bit.
const ROWS: &[&str] = &["none", "1", "2", "1+2", "3", "1+3", "2+3", "1+2+3", "4", "1+4", "2+4", "1+2+4", "3+4", "1+3+4", "2+3+4", "1+2+3+4"];

crate::params! {
    on: choice("On", "Arpeggio", SWITCH, 1),
    rate: choice("Rate", "Arpeggio", RATES, 4),
    order: choice("Order", "Arpeggio", &["up", "down", "up down", "random", "as played", "chord", "pattern"], 0),
    octaves: whole("Octaves", "Arpeggio", 1.0, 4.0, 1.0, ""),
    repeat: whole("Repeat", "Arpeggio", 1.0, 8.0, 1.0, "x"),
    gate: lin("Gate", "Arpeggio", 0.05, 4.0, 0.7, "x"),
    shuffle: lin("Shuffle", "Arpeggio", 0.0, 1.0, 0.0, ""),
    hold: choice("Hold", "Arpeggio", SWITCH, 0),
    transpose: whole("Transpose", "Arpeggio", -24.0, 24.0, 0.0, "st"),
    start: choice("Start", "Steps", &["keys", "song"], 0),
    length: whole("Steps", "Steps", 1.0, 16.0, 16.0, ""),
    accent: lin("Accent", "Steps", 0.0, 1.0, 0.5, ""),
    low: whole("Lowest", "Keys", 0.0, 127.0, 0.0, PITCH),
    high: whole("Highest", "Keys", 0.0, 127.0, 127.0, PITCH),
    s1_on: choice("On", "Step 1", SWITCH, 1),
    s1_vel: lin("Velocity", "Step 1", 0.05, 1.0, 0.8, ""),
    s1_tie: choice("Tie", "Step 1", SWITCH, 0),
    s1_notes: choice("Notes", "Step 1", ROWS, 1),
    s1_move: whole("Move", "Step 1", -24.0, 24.0, 0.0, "st"),
    s2_on: choice("On", "Step 2", SWITCH, 1),
    s2_vel: lin("Velocity", "Step 2", 0.05, 1.0, 0.8, ""),
    s2_tie: choice("Tie", "Step 2", SWITCH, 0),
    s2_notes: choice("Notes", "Step 2", ROWS, 2),
    s2_move: whole("Move", "Step 2", -24.0, 24.0, 0.0, "st"),
    s3_on: choice("On", "Step 3", SWITCH, 1),
    s3_vel: lin("Velocity", "Step 3", 0.05, 1.0, 0.8, ""),
    s3_tie: choice("Tie", "Step 3", SWITCH, 0),
    s3_notes: choice("Notes", "Step 3", ROWS, 4),
    s3_move: whole("Move", "Step 3", -24.0, 24.0, 0.0, "st"),
    s4_on: choice("On", "Step 4", SWITCH, 1),
    s4_vel: lin("Velocity", "Step 4", 0.05, 1.0, 0.8, ""),
    s4_tie: choice("Tie", "Step 4", SWITCH, 0),
    s4_notes: choice("Notes", "Step 4", ROWS, 2),
    s4_move: whole("Move", "Step 4", -24.0, 24.0, 0.0, "st"),
    s5_on: choice("On", "Step 5", SWITCH, 1),
    s5_vel: lin("Velocity", "Step 5", 0.05, 1.0, 0.8, ""),
    s5_tie: choice("Tie", "Step 5", SWITCH, 0),
    s5_notes: choice("Notes", "Step 5", ROWS, 1),
    s5_move: whole("Move", "Step 5", -24.0, 24.0, 0.0, "st"),
    s6_on: choice("On", "Step 6", SWITCH, 1),
    s6_vel: lin("Velocity", "Step 6", 0.05, 1.0, 0.8, ""),
    s6_tie: choice("Tie", "Step 6", SWITCH, 0),
    s6_notes: choice("Notes", "Step 6", ROWS, 2),
    s6_move: whole("Move", "Step 6", -24.0, 24.0, 0.0, "st"),
    s7_on: choice("On", "Step 7", SWITCH, 1),
    s7_vel: lin("Velocity", "Step 7", 0.05, 1.0, 0.8, ""),
    s7_tie: choice("Tie", "Step 7", SWITCH, 0),
    s7_notes: choice("Notes", "Step 7", ROWS, 4),
    s7_move: whole("Move", "Step 7", -24.0, 24.0, 0.0, "st"),
    s8_on: choice("On", "Step 8", SWITCH, 1),
    s8_vel: lin("Velocity", "Step 8", 0.05, 1.0, 0.8, ""),
    s8_tie: choice("Tie", "Step 8", SWITCH, 0),
    s8_notes: choice("Notes", "Step 8", ROWS, 2),
    s8_move: whole("Move", "Step 8", -24.0, 24.0, 0.0, "st"),
    s9_on: choice("On", "Step 9", SWITCH, 1),
    s9_vel: lin("Velocity", "Step 9", 0.05, 1.0, 0.8, ""),
    s9_tie: choice("Tie", "Step 9", SWITCH, 0),
    s9_notes: choice("Notes", "Step 9", ROWS, 1),
    s9_move: whole("Move", "Step 9", -24.0, 24.0, 0.0, "st"),
    s10_on: choice("On", "Step 10", SWITCH, 1),
    s10_vel: lin("Velocity", "Step 10", 0.05, 1.0, 0.8, ""),
    s10_tie: choice("Tie", "Step 10", SWITCH, 0),
    s10_notes: choice("Notes", "Step 10", ROWS, 2),
    s10_move: whole("Move", "Step 10", -24.0, 24.0, 0.0, "st"),
    s11_on: choice("On", "Step 11", SWITCH, 1),
    s11_vel: lin("Velocity", "Step 11", 0.05, 1.0, 0.8, ""),
    s11_tie: choice("Tie", "Step 11", SWITCH, 0),
    s11_notes: choice("Notes", "Step 11", ROWS, 4),
    s11_move: whole("Move", "Step 11", -24.0, 24.0, 0.0, "st"),
    s12_on: choice("On", "Step 12", SWITCH, 1),
    s12_vel: lin("Velocity", "Step 12", 0.05, 1.0, 0.8, ""),
    s12_tie: choice("Tie", "Step 12", SWITCH, 0),
    s12_notes: choice("Notes", "Step 12", ROWS, 2),
    s12_move: whole("Move", "Step 12", -24.0, 24.0, 0.0, "st"),
    s13_on: choice("On", "Step 13", SWITCH, 1),
    s13_vel: lin("Velocity", "Step 13", 0.05, 1.0, 0.8, ""),
    s13_tie: choice("Tie", "Step 13", SWITCH, 0),
    s13_notes: choice("Notes", "Step 13", ROWS, 1),
    s13_move: whole("Move", "Step 13", -24.0, 24.0, 0.0, "st"),
    s14_on: choice("On", "Step 14", SWITCH, 1),
    s14_vel: lin("Velocity", "Step 14", 0.05, 1.0, 0.8, ""),
    s14_tie: choice("Tie", "Step 14", SWITCH, 0),
    s14_notes: choice("Notes", "Step 14", ROWS, 2),
    s14_move: whole("Move", "Step 14", -24.0, 24.0, 0.0, "st"),
    s15_on: choice("On", "Step 15", SWITCH, 1),
    s15_vel: lin("Velocity", "Step 15", 0.05, 1.0, 0.8, ""),
    s15_tie: choice("Tie", "Step 15", SWITCH, 0),
    s15_notes: choice("Notes", "Step 15", ROWS, 4),
    s15_move: whole("Move", "Step 15", -24.0, 24.0, 0.0, "st"),
    s16_on: choice("On", "Step 16", SWITCH, 1),
    s16_vel: lin("Velocity", "Step 16", 0.05, 1.0, 0.8, ""),
    s16_tie: choice("Tie", "Step 16", SWITCH, 0),
    s16_notes: choice("Notes", "Step 16", ROWS, 2),
    s16_move: whole("Move", "Step 16", -24.0, 24.0, 0.0, "st"),
}

pub const STEPS: usize = 16;
/// Parameters of each step, and where the first one starts.
pub const EACH: usize = 5;
pub const FIRST: usize = P::s1_on as usize;

const PRESETS: &[Preset] = &[
    Preset { name: "Up", group: "Simple", params: "" },
    Preset { name: "Two octaves", group: "Simple", params: "octaves=2 order=up_down gate=0.5" },
    Preset { name: "Eighths", group: "Simple", params: "rate=1/8 gate=0.9" },
    Preset { name: "Triplets", group: "Simple", params: "rate=1/8T octaves=2 gate=0.6" },
    Preset { name: "Random", group: "Simple", params: "order=random octaves=3 gate=0.4" },
    Preset { name: "Trance", group: "Rhythm", params: "octaves=2 gate=0.45 accent=0.8 s1_vel=1 s2_vel=0.5 s3_vel=0.7 s4_vel=0.95 s5_vel=0.5 s6_vel=0.6 s7_vel=1 s8_vel=0.5 s9_vel=0.6 s10_vel=0.95 s11_vel=0.5 s12_vel=0.7 s13_vel=1 s14_vel=0.5 s15_vel=0.9 s16_vel=0.6" },
    Preset { name: "Acid line", group: "Rhythm", params: "order=as_played gate=0.6 accent=0.9 s2_on=off s4_move=12 s5_tie=on s7_on=off s8_vel=1 s10_move=12 s11_on=off s12_move=-12 s14_tie=on s16_move=7" },
    Preset { name: "Stabs", group: "Rhythm", params: "order=chord gate=0.35 accent=0.7 s1_vel=1 s2_on=off s3_on=off s4_vel=0.9 s5_on=off s6_on=off s7_vel=0.95 s8_on=off s9_on=off s10_on=off s11_vel=1 s12_on=off s13_on=off s14_vel=0.7 s15_on=off s16_on=off" },
    Preset { name: "Broken chord", group: "Pattern", params: "order=pattern gate=1.2 rate=1/16 s1_notes=1 s2_notes=3 s3_notes=2 s4_notes=3 s5_notes=1 s6_notes=3 s7_notes=2 s8_notes=3 s9_notes=1 s10_notes=3 s11_notes=2 s12_notes=3 s13_notes=1 s14_notes=3 s15_notes=2 s16_notes=3" },
    Preset { name: "Picked guitar", group: "Pattern", params: "order=pattern gate=3 accent=0.7 length=8 rate=1/8 s1_notes=1 s1_vel=1 s2_notes=3 s2_vel=0.6 s3_notes=2 s3_vel=0.7 s4_notes=4 s4_vel=0.8 s5_notes=1 s5_vel=0.9 s6_notes=3 s6_vel=0.6 s7_notes=2 s7_vel=0.7 s8_notes=3 s8_vel=0.6" },
    Preset { name: "Off beats", group: "Pattern", params: "order=pattern gate=0.8 rate=1/8 length=8 s1_notes=1 s2_notes=2+3+4 s3_notes=1 s4_notes=2+3+4 s5_notes=1 s6_notes=2+3+4 s7_notes=1 s8_notes=2+3+4" },
];

pub static SPEC: Spec = Spec {
    kind: "arp",
    title: "Arpeggiator",
    about: "Before an instrument: plays one after another the notes that are held together, so the clip only has long chords. Connect arp.notes -> instrument.notes; the track of the instrument then goes through it by itself. `order` pattern plays in each step the held notes that `sN_notes` says, from the lowest (those that are missing are taken an octave higher). `length` is how many of the 16 steps are used; a step that is off is a rest, `tie` makes the last note longer instead of playing, `move` transposes that step, and `accent` is how much the velocity of the steps replaces that of the keys. `gate` is the length of the notes in beats. `hold` goes on after the keys go up, until others are pressed or the song stops. Keys outside of `low`…`high` pass as they are.",
    color: [70, 96, 92],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[notes("notes")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Arp { base: Base::default(), pulse: Pulse::default(), held: Vec::with_capacity(MOST), down: [false; 128], ends: Queue::new(256), count: 0, step: 0, last: 0, shown: 0 }),
};

/// Keys that it takes into account.
const MOST: usize = 32;

struct Arp {
    base: Base,
    pulse: Pulse,
    /// In the order in which they were pressed.
    held: Vec<(u8, f64)>,
    down: [bool; 128],
    ends: Queue,
    /// Notes that it played, and beats that passed, since the first key.
    count: usize,
    step: usize,
    /// The one before, so as not to repeat it by chance.
    last: usize,
    shown: usize,
}

impl Arp {
    fn beat(&mut self, cx: &Context, p: &[f64], at: usize, beat: i64, out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        let length = g(P::length) as usize;
        let step = if g(P::start) > 0.5 && cx.playing { beat.rem_euclid(length as i64) as usize } else { self.step % length };
        self.step += 1;
        self.shown = step + 1;
        let own = &p[FIRST + step * EACH..][..EACH];
        let (on, vel, tie, rows, by) = (own[0] > 0.5, own[1], own[2] > 0.5, own[3] as usize, own[4] as i32);
        if !on || self.held.is_empty() || self.ends.room() < 2 * MOST {
            return;
        }
        let long = (LENGTHS[g(P::rate) as usize] * g(P::gate) / cx.per_sample).max(1.0);
        if tie && self.ends.0.iter().any(|e| e.left > at as f64 - 1.0) {
            self.ends.0.iter_mut().for_each(|e| e.left = e.left.max(at as f64 + long));
            return;
        }
        let mut sorted = [(0u8, 0f64); MOST];
        let n = self.held.len();
        sorted[..n].copy_from_slice(&self.held);
        let order = g(P::order) as usize;
        if order != 4 {
            sorted[..n].sort_unstable_by_key(|h| h.0);
        }
        let octaves = g(P::octaves) as usize;
        let turn = self.count / g(P::repeat) as usize;
        let all = n * octaves;
        let mut play = |arp: &mut Arp, which: usize| {
            let (pitch, touch) = sorted[which % n];
            let pitch = pitch as i32 + 12 * (which / n) as i32 + g(P::transpose) as i32 + by;
            arp.base.made.on(out, at, pitch, touch + (vel - touch) * g(P::accent));
            arp.ends.push(Later { left: at as f64 + long, pitch, vel: 0.0, key: 0 });
        };
        match order {
            5 => (0..n).for_each(|i| play(self, i + n * (turn % octaves))),
            6 => {
                let octave = turn / length % octaves;
                (0..4).filter(|row| rows >> row & 1 == 1).for_each(|row| play(self, row + n * octave));
                if rows == 0 {
                    return;
                }
            }
            _ => {
                let which = match order {
                    1 => all - 1 - turn % all,
                    2 if all > 1 => {
                        let there = turn % (2 * all - 2);
                        if there < all { there } else { 2 * all - 2 - there }
                    }
                    3 if all > 1 => {
                        let place = if cx.playing { beat } else { self.step as i64 };
                        // one of the others
                        let other = (dice([place, n as i64, 3]) * (all - 1) as f64) as usize;
                        if self.count > 0 && other >= self.last { other + 1 } else { other }
                    }
                    _ => turn % all,
                };
                self.last = which;
                play(self, which);
            }
        }
        self.count += 1;
    }

    fn forget(&mut self) {
        self.held.clear();
        self.ends.0.clear();
        self.down = [false; 128];
        self.shown = 0;
    }
}

impl Processor for Arp {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        let stopped = match self.base.begin(cx, g(P::on) > 0.5, out) {
            Turn::Bypassed { now } => {
                if now {
                    self.forget();
                }
                return;
            }
            Turn::Work { stopped } => stopped,
        };
        let hold = g(P::hold) > 0.5;
        let (rate, shuffle) = (LENGTHS[g(P::rate) as usize], g(P::shuffle));
        let mut next = 0;
        for at in 0..BLOCK {
            while let Some((_, end)) = self.ends.due(at + 1) {
                self.base.made.off(out, at, end.pitch);
            }
            let mut now = None;
            while let Some(e) = cx.notes.get(next).filter(|e| e.at <= at) {
                next += 1;
                if self.base.ends_through(e, out) {
                    continue;
                }
                if !(g(P::low)..=g(P::high)).contains(&(e.pitch as f64)) {
                    if e.vel > 0.0 {
                        self.base.pass(e, out);
                    }
                    continue;
                }
                if e.vel == 0.0 {
                    self.down[e.pitch as usize & 127] = false;
                    if !hold {
                        self.held.retain(|h| h.0 != e.pitch);
                    }
                    continue;
                }
                if hold && !self.down.contains(&true) {
                    self.held.clear();
                }
                let first = self.held.is_empty();
                self.down[e.pitch as usize & 127] = true;
                self.held.retain(|h| h.0 != e.pitch);
                if self.held.len() < MOST {
                    self.held.push((e.pitch, e.vel));
                }
                if first {
                    (self.count, self.step) = (0, 0);
                    if !cx.playing {
                        self.pulse.restart(cx, at);
                    }
                    // a bit late for the last beat, but it was for that one
                    let beats = self.pulse.beats(cx, self.pulse.time(cx, at), rate, shuffle);
                    if beats - beats.floor() < 0.5 {
                        now = Some(beats.floor() as i64);
                    }
                }
            }
            if self.held.is_empty() {
                continue;
            }
            if let Some(beat) = self.pulse.tick(cx, at, rate, shuffle).or(now) {
                self.beat(cx, p, at, beat, out);
            }
        }
        if !hold || stopped {
            let down = &self.down;
            self.held.retain(|h| down[h.0 as usize]);
        }
        if self.held.is_empty() {
            self.shown = 0;
        }
        self.ends.next();
        self.pulse.next(cx);
    }

    /// After the keys: the step that sounds, from 1.
    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
        said[16] = self.shown as f64;
    }
}

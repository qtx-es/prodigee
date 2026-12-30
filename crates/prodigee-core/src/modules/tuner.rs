use super::player::chords::{MASKS, SCALES};
use crate::catalog::{KEYS, Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::f64::consts::PI;

/// Samples kept, and how late it comes out: two turns of the lowest note.
const SIZE: usize = 8192;
pub(super) const LATE: usize = 1536;
const LOWEST: f64 = 70.0;
const HIGHEST: f64 = 1000.0;
const VOICES: usize = 4;

crate::params! {
    root: choice("Key", "Scale", &KEYS, 0),
    scale: choice("Scale", "Scale", SCALES, 0),
    amount: lin("Amount", "Correction", 0.0, 1.0, 1.0, ""),
    speed: log("Time", "Correction", 0.001, 0.6, 0.03, "s"),
    keep: lin("Keep vibrato", "Correction", 0.0, 1.0, 0.3, ""),
    move_: whole("Transpose", "Pitch", -24.0, 24.0, 0.0, "st"),
    fine: lin("Fine", "Pitch", -50.0, 50.0, 0.0, "ct"),
    formant: lin("Formant", "Pitch", -12.0, 12.0, 0.0, "st"),
    notes: choice("Notes", "Voices", &["choose the pitch", "add voices"], 0),
    voices: lin("Voices", "Voices", -60.0, 6.0, -3.0, "dB"),
    spread: lin("Spread", "Voices", 0.0, 1.0, 0.6, ""),
    dry: lin("Dry", "Output", -60.0, 6.0, -60.0, "dB"),
    level: lin("Corrected", "Output", -60.0, 6.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "tuner",
    title: "Pitch Corrector",
    about: "Puts a voice, or anything with one note at a time, in tune: to the nearest note of the scale, faster or slower (`speed`; almost 0 is the hard effect). `keep` leaves the vibrato. `move_` and `formant` change the pitch and the size of the singer apart from each other. With notes from a player it goes to them, or it makes up to four more voices that sing them.",
    color: [52, 84, 86],
    params: PARAMS,
    inputs: &[audio("in"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out"), cv("pitch")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Nobody notices", group: "Correction", params: "speed=0.12 keep=0.8 amount=0.8" },
        Preset { name: "In its place", group: "Correction", params: "" },
        Preset { name: "The hard effect", group: "Correction", params: "speed=0.001 keep=0" },
        Preset { name: "Choir from the keys", group: "Voices", params: "notes=add_voices dry=-60 voices=0" },
        Preset { name: "Giant", group: "Voices", params: "move_=-7 formant=-5" },
        Preset { name: "Small and high", group: "Voices", params: "move_=7 formant=5" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| LATE,
    plugin: None,
    build: |_| {
        Box::new(Tuner {
            ear: Ear::new(),
            smooth: 0.0,
            target: 0.0,
            now: 0.0,
            singers: [Singer::default(); VOICES + 1],
            held: Vec::with_capacity(32),
            level: Ramp::default(),
        })
    },
};

/// Something that puts grains, each one of two turns of the voice.
#[derive(Clone, Copy, Default)]
struct Singer {
    on: bool,
    key: u8,
    /// Samples until the next grain.
    wait: f64,
    grains: [Grain; 4],
    level: f64,
}

#[derive(Clone, Copy, Default)]
struct Grain {
    /// The mark at its middle, in samples since the start, and its half length.
    middle: f64,
    half: f64,
    /// From -1 to 1; out of that it does not sound.
    turn: f64,
    by: f64,
    on: bool,
}

/// What is known of a voice while it sings: where each of its turns is.
pub(super) struct Ear {
    data: Vec<[f64; 2]>,
    /// Samples since the start.
    pub at: usize,
    /// The last marks, one in each turn of the voice.
    marks: [f64; 64],
    marked: usize,
    /// In samples; 0 when it has no pitch.
    pub period: f64,
    sure: f64,
    since: usize,
}

struct Tuner {
    ear: Ear,
    /// The pitch that is sung, without its vibrato.
    smooth: f64,
    target: f64,
    now: f64,
    singers: [Singer; VOICES + 1],
    held: Vec<u8>,
    level: Ramp,
}

impl Ear {
    pub fn new() -> Ear {
        Ear { data: vec![[0.0; 2]; SIZE], at: 0, marks: [0.0; 64], marked: 0, period: 0.0, sure: 0.0, since: 0 }
    }

    /// Takes a block and says when it started, and how long is a turn: that of
    /// the voice, or any if it has none.
    pub fn listen(&mut self, l: &[f64; BLOCK], r: &[f64; BLOCK], sr: f64) -> (usize, f64) {
        for i in 0..BLOCK {
            self.data[(self.at + i) % SIZE] = [l[i], r[i]];
        }
        let start = self.at;
        self.at += BLOCK;
        self.since += BLOCK;
        if self.since >= 256 {
            self.since = 0;
            self.hear(sr);
        }
        // a mark in each turn, where the voice is the loudest near where it should be
        let period = if self.period > 0.0 { self.period } else { sr / 150.0 };
        while self.marks[self.marked] + period * 1.5 < self.at as f64 {
            let next = (self.marks[self.marked] + period).max(self.at as f64 - 3.0 * period);
            let wide = if self.period > 0.0 { period * 0.2 } else { 0.0 };
            let from = (next - wide).max(0.0) as usize;
            let mark = (from..=(next + wide) as usize).max_by(|a, b| self.mono(*a).total_cmp(&self.mono(*b))).unwrap_or(next as usize) as f64;
            // it does not jump: half of the way
            let mark = if self.period > 0.0 { next + (mark - next) * 0.5 } else { next };
            self.marked = (self.marked + 1) % self.marks.len();
            self.marks[self.marked] = mark;
        }
        (start, period)
    }

    /// The pitch that is sung, as a note.
    pub fn sung(&self, sr: f64) -> f64 {
        if self.period > 0.0 { 69.0 + 12.0 * (sr / self.period / 440.0).log2() } else { 0.0 }
    }

    /// What came in some samples ago.
    pub fn ago(&self, at: usize) -> [f64; 2] {
        self.data[(at + SIZE - LATE) % SIZE]
    }

    fn mono(&self, at: usize) -> f64 {
        let x = self.data[at % SIZE];
        x[0] + x[1]
    }

    /// The length of a turn, by how much it is like itself some samples later:
    /// first with one of each four samples, and then near the best with all.
    fn hear(&mut self, sr: f64) {
        const STEP: usize = 4;
        let longest = ((sr / LOWEST) as usize).min(SIZE / 6);
        let shortest = (sr / HIGHEST) as usize;
        let n = longest * 2;
        if self.at < 3 * longest + STEP {
            return;
        }
        let from = self.at - 3 * longest;
        // the difference over the energy: 0 is the same, 1 nothing to do with it
        let unlike = |this: &Self, lag: usize, step: usize| {
            let (mut d, mut e) = (0.0, 1e-9);
            for i in (0..n).step_by(step) {
                let (a, b) = (this.mono(from + longest + i - longest / 2), this.mono(from + longest + i - longest / 2 - lag.min(from + longest / 2)));
                d += (a - b) * (a - b);
                e += a * a + b * b;
            }
            (d / e, e)
        };
        let mut best = (f64::MAX, 0);
        let mut least = f64::MAX;
        let mut last = (f64::MAX, f64::MAX);
        let mut lag = shortest;
        while lag <= longest {
            let (d, e) = unlike(self, lag, STEP);
            if e < 1e-4 * n as f64 / STEP as f64 * 0.01 {
                (self.period, self.sure) = (0.0, 0.0);
                return;
            }
            // the first valley that is almost as deep as the deepest one
            if last.0 < last.1 && last.0 <= d && last.0 < least * 0.6 && last.0 < 0.25 {
                least = last.0;
                best = (last.0, lag - STEP / 2);
            }
            last = (d, last.0);
            lag += STEP / 2;
        }
        if best.1 == 0 {
            self.sure *= 0.5;
            if self.sure < 0.1 {
                self.period = 0.0;
            }
            return;
        }
        let near: [f64; 7] = std::array::from_fn(|i| unlike(self, best.1 + i - 3, 2).0);
        let i = (1..6).min_by(|a, b| near[*a].total_cmp(&near[*b])).unwrap();
        let (a, b, c) = (near[i - 1], near[i], near[i + 1]);
        let bend = a - 2.0 * b + c;
        let exact = (best.1 + i - 3) as f64 + if bend > 1e-12 { (0.5 * (a - c) / bend).clamp(-1.0, 1.0) } else { 0.0 };
        self.period = exact;
        self.sure = 1.0 - best.0;
    }

    /// The mark that is nearest to a place.
    pub fn near(&self, at: f64) -> f64 {
        self.marks.iter().copied().min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs())).unwrap_or(at)
    }

    pub fn read(&self, at: f64) -> [f64; 2] {
        if at < 2.0 {
            return [0.0; 2];
        }
        let (i, t) = (at as usize, at.fract());
        let get = |i: usize| self.data[i % SIZE];
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        [0, 1].map(|s| b[s] + 0.5 * t * (c[s] - a[s] + t * (2.0 * a[s] - 5.0 * b[s] + 4.0 * c[s] - d[s] + t * (3.0 * (b[s] - c[s]) + d[s] - a[s]))))
    }
}

/// The nearest note of the scale.
pub(super) fn nearest(pitch: f64, root: usize, scale: usize) -> f64 {
    // the one that has no notes of its own has them all
    let mask = MASKS.get(scale).copied().unwrap_or(0xfff);
    let middle = pitch.round() as i32;
    (middle - 6..=middle + 6).filter(|n| mask >> (n - root as i32).rem_euclid(12) & 1 == 1).map(|n| n as f64).min_by(|a, b| (a - pitch).abs().total_cmp(&(b - pitch).abs())).unwrap_or(middle as f64)
}

impl Processor for Tuner {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (l, r) = inputs.audio(0);
        for e in cx.notes {
            self.held.retain(|k| *k != e.pitch);
            if e.vel > 0.0 && self.held.len() < 32 {
                self.held.push(e.pitch);
            }
            let singers = &mut self.singers[1..];
            if e.vel > 0.0 {
                if let Some(i) = singers.iter().position(|s| !s.on || s.key == e.pitch).or(Some(0)) {
                    singers[i] = Singer { on: true, key: e.pitch, ..singers[i] };
                }
            } else {
                singers.iter_mut().filter(|s| s.key == e.pitch).for_each(|s| s.on = false);
            }
        }
        let (start, period) = self.ear.listen(l, r, cx.sr);
        let block = BLOCK as f64 / cx.sr;
        let mut sung = 0.0;
        if self.ear.period > 0.0 {
            sung = self.ear.sung(cx.sr);
            if (sung - self.smooth).abs() > 1.0 {
                self.smooth = sung;
            }
            self.smooth += (sung - self.smooth) * (1.0 - (-block / 0.12).exp());
            let goal = match self.held.last() {
                Some(key) if g(P::notes) < 0.5 => *key as f64,
                _ => {
                    // it does not doubt between two notes
                    let new = nearest(self.smooth, g(P::root) as usize, g(P::scale) as usize);
                    if (new - self.smooth).abs() + 0.15 < (self.target - self.smooth).abs() { new } else { self.target }
                }
            };
            self.target = goal;
            let want = (self.target - self.smooth) * g(P::amount) + (self.smooth - sung) * g(P::amount) * (1.0 - g(P::keep));
            self.now += (want - self.now) * (1.0 - (-block / g(P::speed)).exp());
        }
        let formant = (g(P::formant) / 12.0).exp2();
        let shift = self.now + g(P::move_) + g(P::fine) / 100.0 + cx.bend + inputs.cv(1);
        let adding = g(P::notes) > 0.5;
        let quick = pole(0.015, cx.sr);
        let (dry, main, voices) = (g(P::dry), g(P::level), g(P::voices));
        let loud = |x: f64| if x <= -59.9 { 0.0 } else { db(x) };
        let mut y = [[0.0; BLOCK]; 2];
        for n in 0..self.singers.len() {
            let mut s = self.singers[n];
            let up = if n == 0 { shift } else { s.key as f64 - sung + cx.bend };
            let ratio = if self.ear.period > 0.0 { (up / 12.0).exp2().clamp(0.2, 5.0) } else { 1.0 };
            let goal = if n == 0 { loud(main) } else if adding && s.on && self.ear.period > 0.0 { loud(voices) } else { 0.0 };
            if n > 0 && goal == 0.0 && s.level < 1e-4 {
                continue;
            }
            let pan = if n == 0 { 0.0 } else { g(P::spread) * [-0.7, 0.7, -0.35, 0.35][n - 1] };
            let every = period / ratio;
            for i in 0..BLOCK {
                s.level += (goal - s.level) * quick;
                s.wait -= 1.0;
                if s.wait <= 0.0 {
                    s.wait += every.max(8.0);
                    let slot = s.grains.iter().position(|g| !g.on).unwrap_or(0);
                    // the one that goes through the exit at this moment
                    let middle = self.ear.near((start + i) as f64 - LATE as f64);
                    let half = period.min(LATE as f64 * 0.62 / formant.max(1.0));
                    s.grains[slot] = Grain { middle, half, turn: -1.0, by: 1.0 / half, on: true };
                }
                let mut sum = [0.0; 2];
                for grain in s.grains.iter_mut().filter(|g| g.on) {
                    let w = 0.5 + 0.5 * (grain.turn * PI).cos();
                    let x = self.ear.read(grain.middle + grain.turn * grain.half * formant);
                    sum = [sum[0] + x[0] * w, sum[1] + x[1] * w];
                    grain.turn += grain.by;
                    grain.on = grain.turn < 1.0;
                }
                // more grains at once are louder
                let k = s.level / ratio.max(1.0).sqrt();
                y[0][i] += sum[0] * k * (1.0 - pan);
                y[1][i] += sum[1] * k * (1.0 + pan);
            }
            self.singers[n] = s;
        }
        for (i, dry) in self.level.to(loud(dry), BLOCK).enumerate() {
            let own = self.ear.ago(start + i);
            (out[0].l[i], out[0].r[i]) = (y[0][i] + own[0] * dry, y[1][i] + own[1] * dry);
        }
        let cv = if self.ear.period > 0.0 { sung - 60.0 } else { 0.0 };
        out[1].l.fill(cv);
        out[1].r.fill(cv);
    }

    /// What is sung and where it goes, as notes.
    fn tell(&self, said: &mut [f64; SAID]) {
        if self.ear.period > 0.0 {
            (said[0], said[1]) = (self.smooth, self.target);
        }
    }
}

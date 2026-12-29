//! What the instruments share: who plays each key, how the pitch slides, slow
//! waves in time with the song, and the voices at twice the sample rate.

use crate::dsp::{AdsrCoef, Delay, Half, Noise, pole};
use crate::engine::{BLOCK, Context, NoteEvent};

/// The notes and the knobs are looked at every so many samples: a third of a
/// millisecond.
pub const PART: usize = 16;

#[derive(Clone, Copy, Default)]
pub struct Key {
    pub note: u8,
    /// Where the pitch is, and where it goes.
    pub pitch: f64,
    pub target: f64,
    pub vel: f64,
    pub gate: bool,
    /// When it started, counting notes. 0 for those that never sounded.
    pub age: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    /// A key that comes while others are down starts again.
    Retrig,
    /// It only moves the pitch, when there are no more voices.
    Legato,
}

pub const MODES: &[&str] = &["poly", "mono", "legato"];

/// Voices and way of playing for a choice of `MODES`.
pub fn mode(choice: f64, voices: usize) -> (usize, Mode) {
    match choice as usize {
        0 => (voices, Mode::Retrig),
        1 => (1, Mode::Retrig),
        _ => (1, Mode::Legato),
    }
}

/// Gives the notes to the voices.
pub struct Keys {
    pub keys: Vec<Key>,
    /// Those that are down, the last one at the end.
    held: Vec<(u8, f64)>,
    clock: u64,
}

impl Keys {
    pub fn new(voices: usize) -> Self {
        Keys { keys: vec![Key::default(); voices], held: Vec::with_capacity(128), clock: 0 }
    }

    /// Returns the voice that has to start. `sounds` says how loud each one still is.
    pub fn hear(&mut self, e: &NoteEvent, voices: usize, mode: Mode, sounds: impl Fn(usize) -> f64) -> Option<usize> {
        self.clock += 1;
        let voices = voices.clamp(1, self.keys.len());
        self.held.retain(|h| h.0 != e.pitch);
        if e.vel <= 0.0 {
            for (i, key) in self.keys.iter_mut().enumerate().filter(|(_, k)| k.gate && k.note == e.pitch) {
                // with one voice, it goes back to the key that is still down
                match self.held.last() {
                    Some(&(note, vel)) if voices == 1 => {
                        (key.note, key.target) = (note, note as f64);
                        if mode == Mode::Retrig {
                            (key.vel, key.age) = (vel, self.clock);
                            return Some(i);
                        }
                    }
                    _ => key.gate = false,
                }
            }
            return None;
        }
        if self.held.len() < self.held.capacity() {
            self.held.push((e.pitch, e.vel));
        }
        let last = self.keys.iter().max_by_key(|k| k.age).filter(|k| k.age > 0).map_or(e.pitch as f64, |k| k.target);
        let order = |i: usize| {
            let k = &self.keys[i];
            // a free one, or the one that was released first, or the oldest
            (k.gate, if k.gate { 0 } else { (sounds(i) > 1e-4) as u8 }, k.age)
        };
        let i = (0..voices).min_by_key(|i| order(*i))?;
        let key = &mut self.keys[i];
        let slide = key.gate && mode == Mode::Legato;
        (key.note, key.target) = (e.pitch, e.pitch as f64);
        if slide {
            return None;
        }
        *key = Key { note: e.pitch, pitch: last, target: e.pitch as f64, vel: e.vel, gate: true, age: self.clock };
        Some(i)
    }

    /// Moves the pitches. `glide` in seconds; to be called on every part.
    pub fn slide(&mut self, glide: f64, sr: f64) {
        let k = if glide <= 0.0011 { 1.0 } else { pole(glide / 3.0, sr / PART as f64) };
        for key in &mut self.keys {
            key.pitch += (key.target - key.pitch) * k;
        }
    }
}

pub fn hertz(pitch: f64) -> f64 {
    440.0 * ((pitch - 69.0) / 12.0).exp2()
}

/// An envelope whose times are knobs from 0 to 10 seconds or more.
pub fn adsr(p: &[f64], sr: f64) -> AdsrCoef {
    AdsrCoef::new(p[0], p[1], p[2], p[3], sr)
}

pub const SYNCS: &[&str] = &["free", "1/32", "1/16T", "1/16", "1/8T", "1/16.", "1/8", "1/4T", "1/8.", "1/4", "1/4.", "1/2", "1 bar", "2 bars", "4 bars", "8 bars"];
const STEPS: [f64; 16] = [0.0, 0.5, 2.0 / 3.0, 1.0, 4.0 / 3.0, 1.5, 2.0, 8.0 / 3.0, 3.0, 4.0, 6.0, 8.0, 16.0, 32.0, 64.0, 128.0];

/// Steps of the song that a choice of `SYNCS` lasts; 0 for the first one.
pub fn steps(sync: f64) -> f64 {
    STEPS[(sync as usize).min(STEPS.len() - 1)]
}

/// Cycles per second of a slow wave.
pub fn rate(sync: f64, hertz: f64, cx: &Context) -> f64 {
    let steps = steps(sync);
    if steps > 0.0 { 1.0 / (steps * cx.step_seconds) } else { hertz }
}

pub const SLOW: &[&str] = &["triangle", "sine", "saw up", "saw down", "square", "random", "smooth random"];

#[derive(Clone, Copy)]
pub struct Slow {
    pub phase: f64,
    from: f64,
    to: f64,
    noise: Noise,
}

impl Slow {
    pub fn new(seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        Slow { phase: 0.0, from: noise.tick(), to: noise.tick(), noise }
    }

    /// Advances so many cycles. From -1 to 1.
    pub fn tick(&mut self, shape: usize, by: f64) -> f64 {
        let x = self.phase + by;
        self.phase = x.fract();
        if x >= 1.0 {
            (self.from, self.to) = (self.to, self.noise.tick());
        }
        self.value(shape)
    }

    /// Where the song has it, so that it always falls in the same place.
    pub fn follow(&mut self, shape: usize, sync: f64, hertz: f64, cx: &Context) -> f64 {
        let steps = steps(sync);
        if steps > 0.0 && cx.playing {
            let new = (cx.from / steps).fract();
            let by = if new < self.phase { new + 1.0 - self.phase } else { new - self.phase };
            return self.tick(shape, by);
        }
        self.tick(shape, rate(sync, hertz, cx) * BLOCK as f64 / cx.sr)
    }

    pub fn value(&self, shape: usize) -> f64 {
        let x = self.phase;
        match shape {
            // from 0, so that a note starts in tune
            0 => 1.0 - 4.0 * ((x + 0.25).fract() - 0.5).abs(),
            1 => (x * std::f64::consts::TAU).sin(),
            2 => 2.0 * x - 1.0,
            3 => 1.0 - 2.0 * x,
            4 => if x < 0.5 { 1.0 } else { -1.0 },
            5 => self.from,
            _ => self.from + (self.to - self.from) * x * x * (3.0 - 2.0 * x),
        }
    }
}

pub type Double = [[f64; BLOCK * 2]; 2];

/// From twice the sample rate to the normal one, for what makes harmonics that
/// do not fit.
#[derive(Default)]
pub struct Twice([Half<47>; 2]);


impl Twice {
    pub const LATE: usize = 24;

    pub fn down(&mut self, fine: &Double) -> [[f64; BLOCK]; 2] {
        std::array::from_fn(|c| {
            let pairs = fine[c].as_chunks::<2>().0;
            std::array::from_fn(|i| self.0[c].down(pairs[i]))
        })
    }
}

/// The chorus and the echo at the end of an instrument.
pub struct Tail {
    chorus: [Delay; 2],
    turn: f64,
    echo: [Delay; 2],
    time: f64,
    damp: [f64; 2],
}

impl Tail {
    pub fn new(sr: f64) -> Self {
        Tail { chorus: std::array::from_fn(|_| Delay::new((sr * 0.05) as usize)), turn: 0.0, echo: std::array::from_fn(|_| Delay::new((sr * 3.0) as usize)), time: 0.3 * sr, damp: [0.0; 2] }
    }

    pub fn chorus(&mut self, both: &mut [[f64; BLOCK]; 2], hertz: f64, mix: f64, sr: f64) {
        for i in 0..BLOCK {
            self.turn = (self.turn + hertz / sr).fract();
            for (s, line) in self.chorus.iter_mut().enumerate() {
                let x = both[s][i];
                line.push(x);
                let at = |k: f64| (0.009 + 0.004 * ((self.turn + k + s as f64 * 0.25) * std::f64::consts::TAU).sin()) * sr;
                let wet = (line.read_smooth(at(0.0)) + line.read_smooth(at(0.5) * 1.31)) * 0.7;
                both[s][i] = x * (1.0 - 0.5 * mix) + wet * mix * 0.7;
            }
        }
    }

    /// From one side to the other, each time darker. `time` is in samples.
    pub fn echo(&mut self, both: &mut [[f64; BLOCK]; 2], time: f64, back: f64, mix: f64, sr: f64) {
        let time = time.clamp(40.0, sr * 2.9);
        for i in 0..BLOCK {
            self.time += (time - self.time) * 0.0002;
            let old = [0, 1].map(|s| self.echo[s].read_smooth(self.time));
            for s in 0..2 {
                self.damp[s] += (old[1 - s] - self.damp[s]) * 0.45;
                self.echo[s].push(both[s][i] * if s == 0 { 1.0 } else { 0.3 } + self.damp[s] * back);
                both[s][i] += old[s] * mix;
            }
        }
    }
}

/// Eight delays that go into each other: the room of an instrument.
pub struct Hall {
    lines: [(Delay, f64, f64); 8],
}

impl Hall {
    pub fn new(sr: f64) -> Self {
        let times = [0.0297, 0.0371, 0.0411, 0.0437, 0.0533, 0.0613, 0.0677, 0.0731];
        Hall { lines: times.map(|t| (Delay::new((sr * 0.1) as usize), sr * t, 0.0)) }
    }

    /// What it answers; `size` from 0 to 1.
    pub fn tick(&mut self, x: [f64; 2], size: f64) -> [f64; 2] {
        let old: [f64; 8] = std::array::from_fn(|n| self.lines[n].0.read(self.lines[n].1));
        let sum = old.iter().sum::<f64>() * 0.25;
        let mut wet = [0.0; 2];
        for (n, (line, _, damp)) in self.lines.iter_mut().enumerate() {
            *damp += (old[n] - sum - *damp) * 0.42;
            line.push(x[n % 2] * 0.35 + *damp * (0.62 + 0.28 * size));
            wet[n % 2] += old[n];
        }
        wet
    }
}

pub const ARPS: &[&str] = &["off", "up", "down", "up and down", "random", "as played", "all"];

/// The keys that are down, played one after another.
pub struct Arp {
    /// In the order in which they came.
    pub held: Vec<(u8, f64)>,
    /// Samples until the next step, which one it is, and those that sound.
    wait: f64,
    step: usize,
    sounding: Vec<u8>,
    ends: f64,
    noise: Noise,
}

/// How an arpeggio goes: its order in `ARPS`, how many octaves, samples of
/// each step, how much of it sounds, and which of every so many it plays.
#[derive(Clone, Copy)]
pub struct ArpWay {
    pub order: usize,
    pub octaves: usize,
    pub step: f64,
    pub gate: f64,
    pub of: usize,
    pub late: usize,
}

impl Arp {
    pub fn new(seed: u32) -> Self {
        Arp { held: Vec::with_capacity(32), wait: 0.0, step: 0, sounding: Vec::with_capacity(32), ends: 0.0, noise: Noise::new(seed) }
    }

    /// A key that goes down or up.
    pub fn hold(&mut self, e: &NoteEvent) {
        self.held.retain(|h| h.0 != e.pitch);
        if e.vel > 0.0 && self.held.len() < 32 {
            self.held.push((e.pitch, e.vel));
        }
    }

    pub fn quiet(&mut self, mut out: impl FnMut(NoteEvent)) {
        while let Some(pitch) = self.sounding.pop() {
            out(NoteEvent { pitch, ..Default::default() });
        }
    }

    /// What it plays in this `PART`.
    pub fn go(&mut self, way: &ArpWay, mut out: impl FnMut(NoteEvent)) {
        self.ends -= PART as f64;
        if self.ends <= 0.0 {
            self.quiet(&mut out);
        }
        if self.held.is_empty() {
            self.quiet(&mut out);
            (self.wait, self.step) = (0.0, 0);
            return;
        }
        if self.wait > 0.0 {
            self.wait -= PART as f64;
            return;
        }
        self.wait += way.step - PART as f64;
        let now = self.step;
        self.step += 1;
        let of = way.of.max(1);
        if now % of != way.late % of {
            return;
        }
        self.quiet(&mut out);
        let turn = now / of;
        let mut order = [(0u8, 0.0); 32];
        let n = self.held.len().min(32);
        order[..n].copy_from_slice(&self.held[..n]);
        if way.order != 5 {
            order[..n].sort_unstable_by_key(|h| h.0);
        }
        let all = n * way.octaves.max(1);
        self.ends = way.step * way.gate;
        let i = match way.order {
            2 => all - 1 - turn % all,
            3 => {
                let round = (2 * all).saturating_sub(2).max(1);
                let i = turn % round;
                if i < all { i } else { round - i }
            }
            4 => ((self.noise.tick() * 0.5 + 0.5) * all as f64) as usize % all,
            _ => turn % all,
        };
        for i in if way.order == 6 { 0..n } else { i..i + 1 } {
            let (note, vel) = order[i % n];
            let pitch = (note as usize + 12 * (i / n)).min(127) as u8;
            self.sounding.push(pitch);
            out(NoteEvent { pitch, vel, ..Default::default() });
        }
    }
}

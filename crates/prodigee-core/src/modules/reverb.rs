use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Delay, Noise, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

crate::params! {
    space: choice("Space", "Space", &["hall", "room", "plate", "chamber", "cathedral"], 0),
    predelay: lin("Predelay", "Space", 0.0, 0.25, 0.015, "s"),
    size: lin("Size", "Space", 0.3, 1.5, 1.0, ""),
    early: lin("Early", "Space", 0.0, 1.0, 0.4, ""),
    diffusion: lin("Diffusion", "Space", 0.0, 1.0, 0.8, ""),
    decay: log("Decay", "Tail", 0.2, 30.0, 2.2, "s"),
    low_decay: log("Low decay", "Tail", 0.25, 2.5, 1.0, "x"),
    damp: log("Damp", "Tail", 500.0, 16000.0, 5000.0, "Hz"),
    high_decay: log("High decay", "Tail", 0.05, 1.0, 0.3, "x"),
    moving: lin("Movement", "Tail", 0.0, 1.0, 0.35, ""),
    freeze: choice("Freeze", "Tail", &["off", "on"], 0),
    shimmer: lin("Shimmer", "Tail", 0.0, 1.0, 0.0, ""),
    interval: choice("Interval", "Tail", &["octave", "fifth", "octave down"], 0),
    low_cut: log("Low cut", "Output", 10.0, 1000.0, 60.0, "Hz"),
    high_cut: log("High cut", "Output", 1000.0, 20000.0, 14000.0, "Hz"),
    width: lin("Width", "Output", 0.0, 1.5, 1.0, ""),
    duck: lin("Duck", "Output", 0.0, 24.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.3, ""),
}

pub static SPEC: Spec = Spec {
    kind: "reverb",
    title: "Reverb",
    about: "A space made of sixteen echoes that feed each other without coloring, with early reflections of their own for each `space`. `decay` is how long the middle takes to fade 60 dB; `low_decay` and `high_decay` are the part of that time that the lows and the highs last, and `damp` where the highs begin. `moving` keeps the tail from ringing. `duck` turns it down while something sounds, so that it is only heard in the gaps. `shimmer` feeds the tail back an `interval` higher; `freeze` holds it forever. In the sends of the desk, with mix 1; as an insert, 0.1 to 0.35.",
    color: [70, 78, 134],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Reverb::new(sr)),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Large hall", group: "Halls", params: "space=hall predelay=0.028 size=1.15 decay=2.9 low_decay=1.15 damp=4500 early=0.3 mix=1" },
    Preset { name: "Dark hall", group: "Halls", params: "space=hall predelay=0.04 size=1.2 decay=3.8 low_decay=1.3 damp=2200 high_decay=0.2 high_cut=7000 mix=1" },
    Preset { name: "Cathedral", group: "Halls", params: "space=cathedral predelay=0.05 size=1.3 decay=7.5 damp=3500 early=0.25 moving=0.45 mix=1" },
    Preset { name: "Small room", group: "Rooms", params: "space=room predelay=0.002 size=0.6 decay=0.45 damp=6000 high_decay=0.5 early=0.8 moving=0.15 mix=1" },
    Preset { name: "Drum room", group: "Rooms", params: "space=room predelay=0.005 size=1 decay=0.9 low_decay=0.7 damp=7000 high_decay=0.5 early=0.9 low_cut=90 mix=1" },
    Preset { name: "Chamber", group: "Rooms", params: "space=chamber predelay=0.012 size=0.9 decay=1.5 damp=6500 early=0.5 mix=1" },
    Preset { name: "Bright plate", group: "Plates", params: "space=plate predelay=0.01 size=0.9 decay=1.9 low_decay=0.7 damp=9000 high_decay=0.6 diffusion=1 early=0 low_cut=180 mix=1" },
    Preset { name: "Voice plate", group: "Plates", params: "space=plate predelay=0.045 decay=1.6 low_decay=0.6 damp=6000 high_decay=0.4 diffusion=1 early=0.1 low_cut=250 high_cut=9000 duck=6 mix=1" },
    Preset { name: "Shimmer", group: "Unreal", params: "space=cathedral predelay=0.03 size=1.3 decay=7 damp=6000 shimmer=0.6 moving=0.6 early=0.1 low_cut=200 mix=1" },
    Preset { name: "Undertow", group: "Unreal", params: "space=cathedral size=1.5 decay=9 damp=2500 shimmer=0.55 interval=octave_down moving=0.7 low_cut=40 high_cut=6000 mix=1" },
    Preset { name: "Behind the voice", group: "Unreal", params: "space=hall predelay=0.02 decay=4.5 duck=16 low_cut=200 high_cut=8000 mix=1" },
];

/// Seconds that each frequency takes to fade 60 dB, for drawing it.
pub fn fade(values: &[f64], freq: f64) -> f64 {
    let g = |i: P| values[i as usize];
    // a line as long as most: the lows, the mids and the highs lose different
    // parts, with two filters of a pole between them
    const SECONDS: f64 = 0.05;
    let loss = |part: f64| 10f64.powf(-3.0 * SECONDS / (g(P::decay) * part).max(0.05));
    let (low, mid, high) = (loss(g(P::low_decay)), loss(1.0), loss(g(P::high_decay)));
    let pole = |at: f64| {
        let w = freq / at;
        (1.0 / (1.0 + w * w), -w / (1.0 + w * w))
    };
    let (a, b) = (pole(240.0), pole(g(P::damp)));
    let re = a.0 * low + (b.0 - a.0) * mid + (1.0 - b.0) * high;
    let im = a.1 * low + (b.1 - a.1) * mid - b.1 * high;
    -3.0 * SECONDS / re.hypot(im).min(0.99999).log10()
}

const LINES: usize = 16;
/// Milliseconds of each echo, without common divisors that would make it ring.
const LENGTHS: [f64; LINES] = [23.17, 26.51, 29.83, 31.37, 34.61, 37.99, 41.27, 44.21, 47.89, 51.43, 55.31, 58.97, 63.59, 68.23, 73.73, 79.39];
/// Inside of each one, another that spreads it.
const SPREAD: [f64; LINES] = [3.17, 4.51, 2.83, 5.37, 6.61, 3.99, 7.27, 5.93, 4.21, 8.43, 6.31, 7.87, 9.59, 5.23, 8.89, 10.39];
const AT_FIRST: [[f64; 4]; 2] = [[4.77, 3.59, 12.73, 9.31], [4.93, 3.41, 12.11, 9.67]];
const EARLY: usize = 14;

/// How the lengths, the early reflections and the spread of each space are.
const SPACES: [(f64, f64, f64); 5] = [(1.0, 62.0, 1.0), (0.45, 28.0, 0.8), (0.55, 9.0, 1.15), (0.7, 40.0, 1.0), (1.45, 95.0, 1.1)];

struct Reverb {
    pre: [Delay; 2],
    first: [[Delay; 4]; 2],
    lines: [Delay; LINES],
    spread: [Delay; LINES],
    low: [f64; LINES],
    high: [f64; LINES],
    turn: [f64; LINES],
    size: f64,
    /// Place from 0 to 1 and gain of each early reflection, for each side.
    early: [[(f64, f64); EARLY]; 2],
    /// Two hands that read a loop faster than it is written.
    pitch: Delay,
    hand: f64,
    back: f64,
    cuts: [[BiquadState; 2]; 2],
    loud: f64,
    ducked: f64,
    soft: f64,
}

impl Reverb {
    fn new(sr: f64) -> Self {
        let line = |ms: f64| Delay::new((sr * ms / 1000.0) as usize + 64);
        let mut noise = Noise::new(0x1d0c);
        // sparse and without an order, as velvet noise: each one in its cell
        let early = [0, 1].map(|_| std::array::from_fn(|i| {
            let place = (i as f64 + 0.5 + 0.45 * noise.tick()) / EARLY as f64;
            let sign = if noise.tick() > 0.0 { 1.0 } else { -1.0 };
            (place.max(0.01), sign * (1.0 - 0.75 * place))
        }));
        Reverb {
            pre: [line(420.0), line(420.0)],
            first: AT_FIRST.map(|side| side.map(|ms| line(ms * 1.8))),
            lines: LENGTHS.map(|ms| line(ms * 1.45 * 1.5 + 4.0)),
            spread: SPREAD.map(|ms| line(ms * 1.5)),
            low: [0.0; LINES],
            high: [0.0; LINES],
            turn: std::array::from_fn(|i| (i as f64 * 0.618_034).fract()),
            size: 0.0,
            early,
            pitch: line(120.0),
            hand: 0.0,
            back: 0.0,
            cuts: Default::default(),
            loud: 0.0,
            ducked: 0.0,
            soft: 0.0,
        }
    }
}

/// An echo that only changes the phase.
pub(super) fn pass(line: &mut Delay, x: f64, delay: f64, k: f64) -> f64 {
    let old = line.read(delay - 1.0);
    let new = x - k * old;
    line.push(new);
    old + k * new
}

/// Mixes all with all, without losing nor adding anything.
pub(super) fn hadamard(x: &mut [f64; LINES]) {
    let mut half = LINES / 2;
    while half > 0 {
        for i in (0..LINES).filter(|i| i & half == 0) {
            (x[i], x[i + half]) = (x[i] + x[i + half], x[i] - x[i + half]);
        }
        half /= 2;
    }
    x.iter_mut().for_each(|x| *x *= 0.25);
}

/// The same with a block of each one, that goes much faster.
pub(super) fn hadamard_all(x: &mut [[f64; BLOCK]; LINES]) {
    let mut half = LINES / 2;
    while half > 0 {
        for pairs in x.chunks_exact_mut(half * 2) {
            let (a, b) = pairs.split_at_mut(half);
            for (a, b) in a.iter_mut().zip(b) {
                for (a, b) in a.iter_mut().zip(b) {
                    (*a, *b) = (*a + *b, *a - *b);
                }
            }
        }
        half /= 2;
    }
    x.as_flattened_mut().iter_mut().for_each(|x| *x *= 0.25);
}

impl Processor for Reverb {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (scale, early_ms, spreading) = SPACES[g(P::space) as usize];
        let frozen = g(P::freeze) > 0.5;
        let size = g(P::size) * scale;
        if self.size == 0.0 {
            self.size = size;
        }
        let glide = pole(0.15, cx.sr);
        let decay = g(P::decay);
        let turning = self.size;
        // each line loses what corresponds to its length, for each part of the spectrum
        let seconds: [f64; LINES] = std::array::from_fn(|i| (LENGTHS[i] * turning + SPREAD[i]) / 1000.0);
        let loss = |part: f64| seconds.map(|s| if frozen { 1.0 } else { 10f64.powf(-3.0 * s / (decay * part).max(0.05)) });
        let (lows, mids, highs) = (loss(g(P::low_decay)), loss(1.0), loss(g(P::high_decay)));
        let (low, high) = (pole(1.0 / (TAU * 240.0), cx.sr), pole(1.0 / (TAU * g(P::damp)), cx.sr));
        let diffusion = g(P::diffusion);
        let (k_first, k_spread) = ((0.72 * diffusion * spreading).min(0.78), (0.55 * diffusion * spreading).min(0.62));
        let depth = g(P::moving) * 0.00042 * cx.sr;
        let rates: [f64; LINES] = std::array::from_fn(|i| (0.13 + 0.061 * i as f64) / cx.sr);
        let mean = mids.iter().sum::<f64>() / LINES as f64;
        // the longer it lasts the more it adds up: half of that is taken back
        let make = if frozen { 1.0 } else { (1.0 - mean * mean).max(1e-3).powf(0.3) } * 0.85;
        let shimmer = if frozen { 0.0 } else { g(P::shimmer) * 1.6 * (1.0 - mean * mean).max(0.0).sqrt() };
        let ratio = [2.0, 1.498_307, 0.5][g(P::interval) as usize];
        let hand_step = (ratio - 1.0) / (0.08 * cx.sr);
        let (early, width, mix) = (g(P::early) * 0.55, g(P::width), g(P::mix));
        let cuts = [Biquad::highpass(g(P::low_cut), 0.707, cx.sr), Biquad::lowpass(g(P::high_cut), 0.707, cx.sr)];
        let predelay = g(P::predelay) * cx.sr;
        let reflections = self.early.map(|side| side.map(|(at, k)| (predelay + at * early_ms * g(P::size) / 1000.0 * cx.sr, k)));
        let (up, down) = (pole(0.005, cx.sr), pole(0.25, cx.sr));
        let duck = g(P::duck);
        let entrance = if frozen { 0.0 } else { 0.42 };
        let gate = pole(0.02, cx.sr);
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            self.size += (size - self.size) * glide;
            self.soft += (entrance - self.soft) * gate;
            let x = [l[i], r[i]];
            let mut near = [0.0; 2];
            let mut enter = [0.0; 2];
            for c in 0..2 {
                self.pre[c].push(x[c]);
                near[c] = reflections[c].iter().map(|(at, k)| self.pre[c].read(*at) * k).sum::<f64>() * early;
                let mut y = self.pre[c].read(predelay);
                for (line, ms) in self.first[c].iter_mut().zip(AT_FIRST[c]) {
                    y = pass(line, y, ms / 1000.0 * cx.sr, k_first);
                }
                enter[c] = y + near[c] * 0.4;
            }
            // what goes back up an octave comes in again
            if shimmer > 0.0 {
                self.hand = (self.hand + hand_step).rem_euclid(1.0);
                let mut lifted = 0.0;
                for t in [self.hand, (self.hand + 0.5).fract()] {
                    let window = (t * std::f64::consts::PI).sin().powi(2);
                    lifted += self.pitch.read_smooth(2.0 + (1.0 - t) * 0.08 * cx.sr) * window;
                }
                self.back = lifted * shimmer;
            } else {
                self.back = 0.0;
            }
            let back = self.back.tanh();
            let mut echoes = [0.0; LINES];
            for (k, echo) in echoes.iter_mut().enumerate() {
                self.turn[k] = (self.turn[k] + rates[k]).fract();
                // a parabola is as good as a sine here
                let t = self.turn[k] * 2.0 - 1.0;
                let moved = 4.0 * t * (1.0 - t.abs()) * depth;
                let y = self.lines[k].read_smooth(LENGTHS[k] * self.size / 1000.0 * cx.sr + moved + depth + 1.0);
                self.low[k] += (y - self.low[k]) * low;
                self.high[k] += (y - self.high[k]) * high;
                let y = self.low[k] * lows[k] + (self.high[k] - self.low[k]) * mids[k] + (y - self.high[k]) * highs[k];
                *echo = pass(&mut self.spread[k], y, SPREAD[k] / 1000.0 * cx.sr, k_spread);
            }
            // two mixes of all the lines that have nothing in common
            let mut tail = [0.0; 2];
            for (k, e) in echoes.iter().enumerate() {
                tail[0] += if k & 1 == 0 { *e } else { 0.0 } * if k & 4 == 0 { 1.0 } else { -1.0 };
                tail[1] += if k & 1 == 1 { *e } else { 0.0 } * if k & 8 == 0 { 1.0 } else { -1.0 };
            }
            self.pitch.push((tail[0] + tail[1]) * 0.5);
            hadamard(&mut echoes);
            for (k, (line, e)) in self.lines.iter_mut().zip(echoes).enumerate() {
                let sign = if k & 2 == 0 { 1.0 } else { -1.0 };
                line.push(e + enter[k & 1] * self.soft * sign + back * 0.35);
            }
            let mut wet = [0, 1].map(|c| tail[c] * make + near[c]);
            let (middle, side) = ((wet[0] + wet[1]) * 0.5, (wet[0] - wet[1]) * 0.5 * width);
            wet = [middle + side, middle - side];
            for (wet, states) in wet.iter_mut().zip(&mut self.cuts) {
                let y = cuts[0].tick(&mut states[0], *wet);
                *wet = cuts[1].tick(&mut states[1], y);
            }
            let mut gain = 1.0;
            if duck > 0.0 {
                let level = x[0].abs().max(x[1].abs());
                self.loud += (level - self.loud) * if level > self.loud { up } else { down };
                let want = ((to_db(self.loud) + 40.0) / 24.0).clamp(0.0, 1.0) * duck;
                self.ducked += (want - self.ducked) * up;
                gain = db(-self.ducked);
            }
            out.l[i] = x[0] + (wet[0] * gain - x[0]) * mix;
            out.r[i] = x[1] + (wet[1] * gain - x[1]) * mix;
        }
    }

    fn reduction(&self) -> f64 {
        self.ducked
    }
}

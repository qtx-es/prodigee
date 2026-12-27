use super::voices::*;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const VOICES: usize = 12;
/// Delays of each object, and modes of the last one.
const LINES: usize = 8;
const MODES_OF: usize = 20;
const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    impact: lin("Impact", "What hits", 0.0, 1.0, 0.8, ""),
    hard: lin("Hardness", "What hits", 0.0, 1.0, 0.5, ""),
    v_hard: lin("Vel > hard", "What hits", 0.0, 1.0, 0.5, ""),
    noise: lin("Noise", "What hits", 0.0, 1.0, 0.0, ""),
    color: lin("Color", "What hits", 0.0, 1.0, 0.6, ""),
    n_attack: log("Attack", "What hits", 0.001, 10.0, 0.002, "s"),
    n_decay: log("Decay", "What hits", 0.002, 20.0, 0.1, "s"),
    n_sustain: lin("Sustain", "What hits", 0.0, 1.0, 0.0, ""),
    n_release: log("Release", "What hits", 0.005, 10.0, 0.1, "s"),
    dry: lin("Itself", "What hits", 0.0, 1.0, 0.0, ""),
    a_shape: lin("Shape", "Object 1", 0.0, 5.0, 0.0, ""),
    a_tune: lin("Pitch", "Object 1", -24.0, 24.0, 0.0, "st"),
    a_spread: lin("Spread", "Object 1", 0.0, 1.0, 0.15, ""),
    a_tube: choice("Tube", "Object 1", SWITCH, 0),
    a_decay: log("Decay", "Object 1", 0.02, 30.0, 3.0, "s"),
    a_bright: lin("Bright", "Object 1", 0.0, 1.0, 0.7, ""),
    a_place: lin("Place", "Object 1", 0.03, 0.5, 0.25, ""),
    a_level: lin("Level", "Object 1", 0.0, 1.0, 0.8, ""),
    b_shape: lin("Shape", "Object 2", 0.0, 5.0, 2.0, ""),
    b_tune: lin("Pitch", "Object 2", -24.0, 24.0, 0.0, "st"),
    b_spread: lin("Spread", "Object 2", 0.0, 1.0, 0.2, ""),
    b_tube: choice("Tube", "Object 2", SWITCH, 0),
    b_decay: log("Decay", "Object 2", 0.02, 30.0, 1.0, "s"),
    b_bright: lin("Bright", "Object 2", 0.0, 1.0, 0.5, ""),
    b_place: lin("Place", "Object 2", 0.03, 0.5, 0.3, ""),
    b_level: lin("Level", "Object 2", 0.0, 1.0, 0.0, ""),
    feeds: lin("1 > 2", "Object 2", 0.0, 1.0, 0.5, ""),
    c_shape: lin("Shape", "Body", 0.0, 5.0, 1.0, ""),
    c_tune: lin("Pitch", "Body", -24.0, 24.0, 0.0, "st"),
    c_kbd: lin("Keyboard", "Body", 0.0, 1.0, 1.0, ""),
    c_decay: log("Decay", "Body", 0.01, 30.0, 1.0, "s"),
    c_bright: lin("Bright", "Body", 0.0, 1.0, 0.5, ""),
    c_place: lin("Place", "Body", 0.03, 0.5, 0.3, ""),
    c_level: lin("Level", "Body", 0.0, 1.0, 0.0, ""),
    c_feeds: lin("Objects > body", "Body", 0.0, 1.0, 0.2, ""),
    damp: lin("Let ring", "Play", 0.0, 1.0, 0.25, ""),
    vel: lin("Velocity", "Play", 0.0, 1.0, 0.6, ""),
    keys: choice("Keys", "Play", MODES, 0),
    glide: log("Slide", "Play", 0.001, 2.0, 0.001, "s"),
    range: whole("Bend", "Play", 0.0, 24.0, 2.0, "st"),
    rate: log("Rate", "Vibrato", 0.05, 30.0, 5.0, "Hz"),
    vibrato: lin("Vibrato", "Vibrato", 0.0, 1.0, 0.0, ""),
    w_vibrato: lin("Wheel", "Vibrato", 0.0, 1.0, 0.3, ""),
    drive: lin("Drive", "Output", 0.0, 24.0, 0.0, "dB"),
    hall: lin("Hall", "Output", 0.0, 1.0, 0.15, ""),
    level: lin("Level", "Output", -60.0, 6.0, 0.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Plucked wire", group: "Strings", params: "hard=0.7 a_decay=5 a_bright=0.85 a_spread=0.12 a_place=0.12 c_level=0.25 c_feeds=0.3 c_shape=3 c_kbd=0 c_tune=-7 c_decay=0.15" },
    Preset { name: "Felt strings", group: "Strings", params: "hard=0.25 a_decay=7 a_bright=0.6 a_spread=0.22 b_level=0.4 b_shape=0 b_tune=12 b_decay=3 feeds=0.4 hall=0.3 level=-9" },
    Preset { name: "Bowed glass", group: "Strings", params: "impact=0 noise=0.6 n_attack=0.4 n_decay=1 n_sustain=0.7 n_release=0.4 color=0.4 a_decay=2.5 a_bright=0.55 a_level=0.5 c_level=0.7 c_shape=2 c_decay=2.5 c_feeds=0.5 vibrato=0.06 damp=0.4 hall=0.45 level=-14" },
    Preset { name: "Wooden bars", group: "Bars", params: "hard=0.45 a_level=0 c_level=1 c_shape=1 c_decay=0.7 c_bright=0.4 c_feeds=0 b_level=0.3 b_tube=on b_shape=0 b_decay=0.25 b_bright=0.3 feeds=0 level=-6" },
    Preset { name: "Metal bars", group: "Bars", params: "hard=0.7 a_level=0 c_level=1 c_shape=2 c_decay=7 c_bright=0.8 c_feeds=0 damp=1 hall=0.35 level=-14" },
    Preset { name: "Bottle", group: "Tubes", params: "impact=0.2 noise=0.5 n_attack=0.04 n_decay=0.3 n_sustain=0.5 n_release=0.12 color=0.5 a_tube=on a_shape=0 a_spread=0 a_decay=0.5 a_bright=0.4 a_place=0.4 dry=0.05 keys=legato glide=0.03 damp=0.3 hall=0.3 level=-3" },
    Preset { name: "Rubber tubes", group: "Tubes", params: "hard=0.3 a_tube=on a_shape=0 a_spread=0.05 a_decay=0.35 a_bright=0.35 b_tube=on b_shape=1 b_decay=0.2 b_level=0.4 level=4" },
    Preset { name: "Frame drum", group: "Skins", params: "hard=0.35 a_level=0 c_shape=4 c_level=1 c_decay=0.5 c_bright=0.35 c_feeds=0 noise=0.25 n_decay=0.03 dry=0.1 damp=1 level=-10" },
    Preset { name: "Tin skins", group: "Skins", params: "hard=0.8 a_shape=4 a_decay=0.6 a_bright=0.7 a_spread=0.4 b_shape=3 b_level=0.5 b_decay=0.4 feeds=0.7 noise=0.3 n_decay=0.05 damp=1 drive=4" },
    Preset { name: "Broken bell", group: "Bells", params: "hard=0.75 a_shape=5 a_decay=8 a_bright=0.75 a_level=0.5 c_shape=5 c_level=0.7 c_decay=9 c_bright=0.6 c_feeds=0.1 damp=1 hall=0.5 level=-9" },
    Preset { name: "Ice field", group: "Bells", params: "hard=0.9 a_shape=2.5 a_decay=10 a_bright=0.9 a_spread=0.5 a_level=0.5 b_shape=1.5 b_tune=12 b_level=0.5 b_decay=6 b_bright=0.8 feeds=0.6 damp=0.9 hall=0.7 level=-11" },
    Preset { name: "Breath on wires", group: "Pads", params: "impact=0 noise=0.5 n_attack=1.2 n_decay=2 n_sustain=0.8 n_release=1.5 color=0.55 a_decay=5 a_bright=0.6 a_spread=0.35 b_level=0.5 b_shape=0 b_tune=12 b_decay=4 b_spread=0.4 feeds=0.5 damp=0.6 hall=0.6 level=-9" },
];

pub static SPEC: Spec = Spec {
    kind: "object",
    title: "Object Synth",
    about: "Things that are hit, plucked, rubbed or blown, by calculation. What hits is an impact, softer or harder, and a noise with its envelope: with sustain it rubs or blows. It goes into object 1, made of eight loops tuned as its `shape` says, from there to object 2 (`feeds`; the rest of it gets the hit itself) and to the body, twenty modes that ring (`c_feeds`). Shapes melt into each other: 0 string, 1 wood bar, 2 metal bar, 3 plate, 4 skin, 5 bell. `spread` is how far apart the loops are: little is a chorus of strings, much a cluster. `tube` has only odd harmonics, as a closed pipe. `place` is where it is hit and heard, and takes harmonics away. `c_kbd` 0 leaves the body the same in all the keys, as the box of a guitar. `damp` is how long it goes on when the key is up: at 1 it rings to its end.",
    color: [92, 82, 58],
    params: PARAMS,
    inputs: &[cv("hard_cv"), cv("pitch_cv"), audio("hit"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Objects { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), lfo: Slow::new(77), hall: Hall::new(sr), level: Ramp::default() }),
};

/// Frequencies of the modes of each shape: the first eight are for the loops too.
const SHAPES: [[f64; MODES_OF]; 6] = [
    [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0],
    [1.0, 3.93, 9.2, 10.4, 15.2, 16.3, 21.0, 24.2, 27.1, 30.0, 33.2, 36.1, 40.0, 43.3, 46.1, 50.2, 54.0, 58.1, 62.3, 66.0],
    [1.0, 2.756, 5.404, 8.933, 11.34, 13.34, 15.8, 18.64, 21.3, 24.81, 28.0, 31.87, 35.6, 39.81, 44.0, 48.63, 53.0, 58.33, 63.0, 68.91],
    [1.0, 1.594, 2.081, 2.757, 3.04, 3.733, 4.106, 4.747, 5.404, 5.98, 6.51, 7.12, 7.83, 8.41, 8.933, 9.6, 10.31, 11.02, 11.78, 12.5],
    [1.0, 1.594, 2.136, 2.296, 2.653, 2.918, 3.156, 3.501, 3.6, 3.652, 4.06, 4.154, 4.231, 4.602, 4.832, 4.903, 5.131, 5.412, 5.54, 5.977],
    [1.0, 2.0, 2.4, 3.0, 4.0, 5.33, 6.67, 8.0, 8.92, 10.67, 11.7, 13.3, 14.6, 16.0, 17.8, 19.1, 21.3, 23.4, 25.2, 27.9],
];

/// The ratio of a mode between two shapes.
fn ratio(shape: f64, mode: usize) -> f64 {
    let first = (shape as usize).min(4);
    let t = shape - first as f64;
    SHAPES[first][mode].powf(1.0 - t) * SHAPES[first + 1][mode].powf(t)
}

/// Loops of a string all have its note; in the other shapes, each one its own.
fn line(shape: f64, spread: f64, n: usize) -> f64 {
    const APART: [f64; LINES] = [0.0, 0.31, -0.43, 0.62, -0.71, 0.87, -0.95, 1.0];
    let first = if shape < 1.0 { ratio(1.0, n).powf(shape) } else { ratio(shape, n) };
    first * (APART[n] * spread * spread * 3.0 / 12.0).exp2()
}

#[derive(Default, Clone, Copy)]
struct Loop {
    delay: f64,
    gain: f64,
    dark: f64,
    /// What the filter of the loop remembers.
    last: f64,
}

struct Object {
    lines: [Delay; LINES],
    loops: [Loop; LINES],
}

/// How an object is in this part of the block.
struct Shape {
    freq: f64,
    shape: f64,
    spread: f64,
    tube: bool,
    decay: f64,
    bright: f64,
}

impl Object {
    fn new(sr: f64) -> Self {
        Object { lines: std::array::from_fn(|_| Delay::new((sr / 12.0) as usize)), loops: Default::default() }
    }

    fn clear(&mut self) {
        self.lines.iter_mut().for_each(Delay::clear);
        self.loops = Default::default();
    }

    fn set(&mut self, s: &Shape, sr: f64) {
        for (n, l) in self.loops.iter_mut().enumerate() {
            let freq = s.freq * line(s.shape, s.spread, n);
            // over this there is nothing left to go round
            if freq > sr * 0.2 {
                l.gain = 0.0;
                continue;
            }
            // a closed end turns it over: half of the way is enough
            let period = sr / freq / if s.tube { 2.0 } else { 1.0 };
            let k = 1.0 - (-TAU * (freq * (1.0 + 40.0 * s.bright * s.bright) + 600.0 * s.bright).min(sr * 0.45) / sr).exp();
            let w = TAU * freq / sr;
            let (re, im) = (1.0 - (1.0 - k) * w.cos(), (1.0 - k) * w.sin());
            let late = im.atan2(re) / w;
            let loss = k / re.hypot(im);
            let gain = 10f64.powf(-3.0 * sr / freq / if s.tube { 2.0 } else { 1.0 } / (s.decay * sr));
            l.gain = (gain / loss).min(0.99985) * if s.tube { -1.0 } else { 1.0 };
            l.dark = k;
            // what is read was written before this sample
            l.delay = (period - late - 1.0).clamp(1.0, sr / 12.0);
        }
    }

    #[inline]
    fn tick(&mut self, x: f64, place: f64) -> [f64; 2] {
        let mut both = [0.0; 2];
        for (n, (line, l)) in self.lines.iter_mut().zip(&mut self.loops).enumerate() {
            if l.gain == 0.0 {
                continue;
            }
            let y = line.read_smooth(l.delay);
            let heard = y - line.read(l.delay * place);
            l.last += (y - l.last) * l.dark;
            line.push(x + l.last * l.gain);
            // the odd ones more to one side
            both[n & 1] += heard;
            both[1 - (n & 1)] += heard * 0.45;
        }
        both.map(|x| x * 0.22)
    }
}

#[derive(Clone, Copy, Default)]
struct Mode {
    re: f64,
    im: f64,
    cos: f64,
    sin: f64,
    gain: f64,
}

struct Voice {
    objects: [Object; 2],
    modes: [Mode; MODES_OF],
    /// Where the impact is, from 0 to 1, and how much it advances.
    strike: f64,
    step: f64,
    amount: f64,
    env: Adsr,
    noise: Noise,
    dark: f64,
    steady: [f64; 2],
    /// How loud it was in the last part.
    sounds: f64,
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        Voice { objects: [Object::new(sr), Object::new(sr)], modes: Default::default(), strike: 1.0, step: 0.0, amount: 0.0, env: Adsr::default(), noise: Noise::new(i * 331 + 7), dark: 0.0, steady: [0.0; 2], sounds: 0.0 }
    }
}

struct Objects {
    keys: Keys,
    voices: Vec<Voice>,
    lfo: Slow,
    hall: Hall,
    level: Ramp,
}

impl Processor for Objects {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let lfo = self.lfo.follow(1, 0.0, g(P::rate), cx);
        let bend = inputs.cv(1) + cx.bend * g(P::range) / 2.0 + lfo * (g(P::vibrato) + cx.wheel * g(P::w_vibrato)).powi(2) * 3.0;
        let (count, mode) = mode(g(P::keys), VOICES);
        let env = adsr(&p[P::n_attack as usize..], sr);
        let dark = pole(1.0 / (TAU * 150.0 * 100f64.powf(g(P::color))), sr);
        let bright = 1.0 / (0.25 + g(P::color) * 0.75);
        let (hl, hr) = inputs.audio(2);
        let mut both = [[0.0; BLOCK]; 2];
        let mut next = 0;
        let steady = pole(0.03, sr);
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let voices = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], count, mode, |i| voices[i].sounds) {
                    let vel = cx.notes[next].vel;
                    let v = &mut voices[i];
                    if v.sounds < 1e-4 {
                        v.objects.iter_mut().for_each(Object::clear);
                        v.modes = Default::default();
                    }
                    let hard = (g(P::hard) + inputs.cv(0) + g(P::v_hard) * (vel - 0.7)).clamp(0.0, 1.0);
                    // from 8 ms, as felt, to a twentieth, as steel
                    v.step = 1.0 / (0.008 * 0.006f64.powf(hard) * sr).max(1.5);
                    (v.strike, v.amount) = (0.0, 1.0 - g(P::vel) * (1.0 - vel * vel));
                    v.env.trigger();
                    v.sounds = 1.0;
                }
                next += 1;
            }
            self.keys.slide(g(P::glide), sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if v.sounds < 1e-5 && !key.gate {
                    continue;
                }
                let up = if key.gate { 1.0 } else { 0.02 * 50f64.powf(g(P::damp)) };
                let pitch = key.pitch + bend;
                for (n, first) in [P::a_shape, P::b_shape].into_iter().enumerate() {
                    let q = &p[first as usize..];
                    v.objects[n].set(&Shape { freq: hertz(pitch + q[1]), shape: q[0], spread: q[2], tube: q[3] > 0.5, decay: q[4] * up, bright: q[5] }, sr);
                }
                let body = hertz(60.0 + (pitch - 60.0) * g(P::c_kbd) + g(P::c_tune));
                let rings = g(P::c_level) > 0.0;
                if rings {
                    for (n, m) in v.modes.iter_mut().enumerate() {
                        let freq = body * ratio(g(P::c_shape), n);
                        if freq > sr * 0.45 {
                            m.gain = 0.0;
                            continue;
                        }
                        // the high ones last less, the more the darker
                        let long = g(P::c_decay) * up / (1.0 + (freq / body - 1.0) * (1.0 - g(P::c_bright)).powi(2) * 1.5);
                        let r = 10f64.powf(-3.0 / (long * sr).max(1.0));
                        (m.sin, m.cos) = (TAU * freq / sr).sin_cos();
                        (m.sin, m.cos) = (m.sin * r, m.cos * r);
                        m.gain = ((n + 1) as f64 * g(P::c_place) * TAU * 0.5).sin() * (freq / body).powf(-0.6 + 0.5 * g(P::c_bright));
                    }
                }
                let (impact, noise, feeds, into) = (g(P::impact) * v.amount, g(P::noise) * v.amount, g(P::feeds), g(P::c_feeds));
                // one that is long and one that is short push nearly as much
                let hit = impact * v.step.powf(0.8) * 9.0;
                // what goes on for long adds up in what rings for long
                let held = 1.0 / (1.0 + 30.0 * g(P::c_decay)).sqrt();
                let levels = [g(P::a_level), g(P::b_level), g(P::c_level), g(P::dry)];
                let places = [g(P::a_place), g(P::b_place)];
                let two = levels[1] > 0.0;
                let mut most: f64 = 0.0;
                for i in from..from + PART {
                    let (mut x, mut push) = (0.0, 0.0);
                    if v.strike < 1.0 {
                        push = (0.5 - 0.5 * (v.strike * TAU).cos()) * hit;
                        v.strike += v.step;
                    }
                    let e = v.env.tick(key.gate, &env);
                    if noise > 0.0 && e > 1e-6 {
                        v.dark += (v.noise.tick() - v.dark) * dark;
                        x += v.dark * bright * e * noise * 0.35;
                    }
                    x += (hl[i] + hr[i]) * 0.25;
                    let body = (push + x * held) * (1.0 - into);
                    x += push;
                    // a push that always goes to the same side would stay inside
                    v.steady[0] += (x - v.steady[0]) * steady;
                    let x = x - v.steady[0];
                    let a = v.objects[0].tick(x, places[0]);
                    let b = if two { v.objects[1].tick(x * (1.0 - feeds) + (a[0] + a[1]) * 0.5 * feeds, places[1]) } else { [0.0; 2] };
                    let mut c = [0.0; 2];
                    if rings {
                        let x = body + (a[0] + a[1] + b[0] + b[1]) * 0.25 * into * held;
                        for (n, m) in v.modes.iter_mut().enumerate() {
                            let re = m.re * m.cos - m.im * m.sin + x;
                            m.im = m.re * m.sin + m.im * m.cos;
                            m.re = re;
                            let y = m.im * m.gain;
                            c[n & 1] += y;
                            c[1 - (n & 1)] += y * 0.6;
                        }
                    }
                    for s in 0..2 {
                        let y = a[s] * levels[0] + b[s] * levels[1] + c[s] * 0.12 * levels[2] + x * levels[3];
                        most = most.max(y.abs());
                        both[s][i] += y;
                    }
                }
                v.sounds = if v.strike < 1.0 || v.env.level > 1e-4 { 1.0 } else { most.max(v.sounds * 0.97) };
            }
        }
        let drive = db(g(P::drive));
        let hall = g(P::hall);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = [both[0][i], both[1][i]].map(|x| if drive > 1.001 { (x * drive).tanh() / drive.sqrt() } else { x });
            let wet = if hall > 0.0 { self.hall.tick(x, 0.4 + hall * 0.6) } else { [0.0; 2] };
            (out[0].l[i], out[0].r[i]) = ((x[0] + wet[0] * hall * 0.6) * level, (x[1] + wet[1] * hall * 0.6) * level);
        }
    }
}

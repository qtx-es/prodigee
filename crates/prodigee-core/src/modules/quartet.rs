use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const GRAINS: usize = 12;
const MOST: usize = 4096;

crate::params! {
    mode: choice("Way", "Ensemble", &["chorus", "buckets", "spectral", "grains"], 1),
    depth: lin("Depth", "Ensemble", 0.0, 1.0, 0.5, ""),
    delay: log("Delay", "Chorus, buckets", 1.0, 30.0, 9.0, "ms"),
    rate: log("Rate", "Chorus, buckets", 0.05, 10.0, 0.6, "Hz"),
    feedback: lin("Feedback", "Chorus, buckets", 0.0, 0.95, 0.0, ""),
    dust: lin("Sparkle", "Chorus, buckets", 0.0, 1.0, 0.1, ""),
    size: whole("Size", "Spectral", 1.0, 4.0, 3.0, ""),
    low: log("From", "Spectral", 20.0, 20000.0, 20.0, "Hz"),
    high: log("To", "Spectral", 20.0, 20000.0, 20000.0, "Hz"),
    grain: log("Size", "Grains", 0.01, 0.2, 0.07, "s"),
    jitter: lin("Jitter", "Grains", 0.0, 1.0, 0.4, ""),
    density: lin("Overlap", "Grains", 1.0, 10.0, 5.0, ""),
    phase: lin("Bubbles", "Grains", 0.0, 1.0, 0.0, ""),
    width: lin("Width", "Output", 0.0, 1.0, 1.0, ""),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.5, ""),
    level: lin("Level", "Output", -60.0, 12.0, 0.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Plain chorus", group: "Chorus", params: "mode=chorus delay=8 rate=0.5 depth=0.45" },
    Preset { name: "Nearly a flanger", group: "Chorus", params: "mode=chorus delay=2 rate=0.2 depth=0.6 feedback=0.6" },
    Preset { name: "String machine", group: "Buckets", params: "mode=buckets delay=6 rate=0.55 depth=0.6 dust=0.15 mix=0.75" },
    Preset { name: "Leaky buckets", group: "Buckets", params: "mode=buckets delay=18 rate=0.9 depth=0.4 dust=0.6 feedback=0.25" },
    Preset { name: "A hundred players", group: "Spectral", params: "mode=spectral size=4 depth=0.7 mix=0.85" },
    Preset { name: "Air over it", group: "Spectral", params: "mode=spectral size=3 low=2500 depth=0.9 mix=0.8" },
    Preset { name: "Quick crowd", group: "Spectral", params: "mode=spectral size=2 depth=0.55 mix=0.7" },
    Preset { name: "Soft grains", group: "Grains", params: "mode=grains grain=0.12 density=8 depth=0.35 mix=0.6" },
    Preset { name: "Under water", group: "Grains", params: "mode=grains grain=0.05 density=3 depth=0.6 jitter=0.2 phase=1 mix=0.7" },
];

pub static SPEC: Spec = Spec {
    kind: "quartet",
    title: "Quartet",
    about: "Four ways to make many out of one. `chorus` is a delay that moves, for each side, with feedback; `buckets` three at once of the old chips, dark and with their sparkle (`dust`), for strings and pads; `spectral` takes the sound apart and moves each of its partials by itself, between `low` and `high`: an ensemble without the waves of a chorus (with `size` 4 it hears the lowest notes and with 1 it keeps the hits); `grains` takes small pieces of the last tenth of a second, each a little out of tune. `width` is how different both sides are.",
    color: [66, 70, 120],
    params: PARAMS,
    inputs: &[audio("in"), cv("depth_cv")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: late,
    plugin: None,
    build: |sr| {
        prepare_fft();
        Box::new(Quartet {
            lines: [(); 2].map(|_| Delay::new((sr * 0.5) as usize)),
            turn: 0.0,
            fast: 0.0,
            dark: Default::default(),
            back: [0.0; 2],
            noise: Noise::new(91),
            slow: [0.0; 2],
            long: 0,
            past: [vec![0.0; MOST], vec![0.0; MOST]],
            sum: [vec![0.0; MOST], vec![0.0; MOST]],
            at: 0,
            work: [vec![0.0; MOST], vec![0.0; MOST]],
            moves: vec![[0.0; 4]; MOST / 2 + 1],
            grains: [Grain::default(); GRAINS],
            wait: 0.0,
            level: Ramp::default(),
        })
    },
};

fn long(p: &[f64]) -> usize {
    MOST >> (4 - p[P::size as usize] as usize)
}

/// Only the spectral way has to wait for the sound.
fn late(p: &[f64]) -> usize {
    if p[P::mode as usize] as usize == 2 { long(p) } else { 0 }
}

#[derive(Clone, Copy, Default)]
struct Grain {
    delay: f64,
    by: f64,
    turn: f64,
    step: f64,
    sides: [[f64; 2]; 2],
}

struct Quartet {
    lines: [Delay; 2],
    turn: f64,
    fast: f64,
    dark: [[f64; 2]; 2],
    back: [f64; 2],
    noise: Noise,
    slow: [f64; 2],
    /// Of the spectral way: how long its pieces are now, the last sound, what
    /// goes out, and where each partial has been taken, for both sides.
    long: usize,
    past: [Vec<f64>; 2],
    sum: [Vec<f64>; 2],
    at: usize,
    work: [Vec<f64>; 2],
    moves: Vec<[f64; 4]>,
    grains: [Grain; GRAINS],
    wait: f64,
    level: Ramp,
}

impl Quartet {
    fn piece(&mut self, depth: f64, width: f64, bins: (f64, f64)) {
        let n = self.long;
        let window = |i: usize| 0.5 - 0.5 * sine(i as f64 / n as f64 + 0.25);
        for s in 0..2 {
            for i in 0..n {
                self.work[s][i] = self.past[s][(self.at + i) % n] * window(i);
            }
        }
        let [re, im] = &mut self.work;
        let (re, im) = (&mut re[..n], &mut im[..n]);
        fft(re, im);
        // each partial wanders by itself, slower the longer the pieces are
        let stay: f64 = 0.72;
        let push = (1.0 - stay * stay).sqrt() * 1.1;
        for k in 1..n / 2 {
            let m = &mut self.moves[k];
            m.iter_mut().for_each(|x| *x = *x * stay + self.noise.tick() * push);
            if (k as f64) < bins.0 || k as f64 > bins.1 {
                continue;
            }
            let o = n - k;
            let sides = [[(re[k] + re[o]) * 0.5, (im[k] - im[o]) * 0.5], [(im[k] + im[o]) * 0.5, (re[o] - re[k]) * 0.5]];
            let turned: [[f64; 2]; 2] = std::array::from_fn(|s| {
                // both sides share as much of the movement as they are narrow
                let (a, b) = if s == 0 { (m[0], m[1]) } else { (m[0] * (1.0 - width) + m[2] * width, m[1] * (1.0 - width) + m[3] * width) };
                let (x, y) = (1.0 - depth * 0.6 + a * depth, b * depth);
                [sides[s][0] * x - sides[s][1] * y, sides[s][0] * y + sides[s][1] * x]
            });
            let [l, r] = turned;
            (re[k], im[k]) = (l[0] - r[1], l[1] + r[0]);
            (re[o], im[o]) = (l[0] + r[1], r[0] - l[1]);
        }
        fft(im, re);
        for s in 0..2 {
            for i in 0..n {
                self.sum[s][(self.at + i) % n] += self.work[s][i] * window(i) / (1.5 * n as f64);
            }
        }
    }
}

impl Processor for Quartet {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let mode = g(P::mode) as usize;
        let depth = (g(P::depth) + inputs.cv(1)).clamp(0.0, 1.0);
        let width = g(P::width);
        let (l, r) = inputs.audio(0);
        let n = long(p);
        if mode == 2 && self.long != n {
            self.long = n;
            self.at = 0;
            self.past.iter_mut().chain(&mut self.sum).for_each(|x| x.fill(0.0));
        }
        let ms = sr / 1000.0;
        let base = g(P::delay);
        // so that the pitch moves the same at any rate
        let far = depth * (base * 0.8).min(3.5) / (1.0 + g(P::rate) * 0.35);
        let dark = pole(1.0 / (std::f64::consts::TAU * (9000.0 / (1.0 + base * 0.08))), sr);
        let slow = pole(1.0 / (std::f64::consts::TAU * 60.0), sr);
        let bins = (g(P::low) * n as f64 / sr, g(P::high) * n as f64 / sr);
        let mix = g(P::mix);
        let (dry, wet) = (((1.0 - mix) * 2.0).min(1.0), (mix * 2.0).min(1.0));
        let trim = 1.0 - 0.29 * dry * wet;
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = [l[i], r[i]];
            self.turn = (self.turn + g(P::rate) / sr).fract();
            self.fast = (self.fast + g(P::rate) * 9.7 / sr).fract();
            let mut plain = x;
            let y: [f64; 2] = match mode {
                0 => std::array::from_fn(|s| {
                    let y = self.lines[s].read_smooth((base + far * sine(self.turn + s as f64 * 0.25 * width)) * ms);
                    self.lines[s].push(x[s] + 2.0 * (y * g(P::feedback) * 0.5).tanh());
                    y
                }),
                1 => std::array::from_fn(|s| {
                    let side = s as f64 * width / 6.0;
                    let tap = |k: f64| (base * (1.0 + k * 0.23) + far * (sine(self.turn + k / 3.0 + side) + 0.14 * sine(self.fast + k / 3.0 + side))) * ms;
                    let line = &self.lines[s];
                    let y = (line.read_smooth(tap(0.0)) + line.read_smooth(tap(1.0)) + line.read_smooth(tap(2.0))) * 0.577;
                    // the filters of the chips, and the hiss that goes with what sounds
                    let [a, b] = &mut self.dark[s];
                    *a += (y - *a) * dark;
                    *b += (*a - *b) * dark;
                    self.slow[s] += (self.noise.tick() - self.slow[s]) * slow;
                    let y = *b * (1.0 + g(P::dust) * self.slow[s] * 9.0);
                    self.back[s] = y;
                    self.lines[s].push(1.4 * ((x[s] + self.back[s] * g(P::feedback) * 0.8) / 1.4).tanh());
                    y
                }),
                2 => {
                    let k = self.at;
                    let y = [self.sum[0][k], self.sum[1][k]];
                    // what was there is as late as what comes out
                    plain = [self.past[0][k], self.past[1][k]];
                    for s in 0..2 {
                        self.sum[s][k] = 0.0;
                        self.past[s][k] = x[s];
                    }
                    self.at = (k + 1) % n;
                    if self.at % (n / 4) == 0 {
                        self.piece(depth, width, bins);
                    }
                    y
                }
                _ => {
                    self.lines[0].push(x[0]);
                    self.lines[1].push(x[1]);
                    self.wait -= 1.0;
                    if self.wait <= 0.0 && let Some(grain) = self.grains.iter_mut().find(|g| g.turn >= 1.0 || g.step == 0.0) {
                        let size = g(P::grain) * sr;
                        let mut throw = || self.noise.tick();
                        let by = (throw() * depth * 0.35 / 12.0).exp2();
                        // one that goes faster has to start from further back
                        let delay = 2.0 + (by - 1.0).max(0.0) * size + (throw() * 0.5 + 0.5) * g(P::jitter) * 0.09 * sr;
                        let pan = throw() * width;
                        let sign = if throw() * 0.5 + 0.5 < g(P::phase) * 0.5 { -1.0 } else { 1.0 };
                        let k = sign * 1.5 / g(P::density).max(1.0).sqrt();
                        *grain = Grain { delay, by: 1.0 - by, turn: 0.0, step: 1.0 / size, sides: [[k * (1.0 - pan).min(1.0), k * (-pan).max(0.0) * 0.5], [k * pan.max(0.0) * 0.5, k * (1.0 + pan).min(1.0)]] };
                        self.wait += size / g(P::density) * (1.0 + throw() * 0.3);
                        self.wait = self.wait.max(0.0);
                    }
                    let mut y = [0.0; 2];
                    for grain in self.grains.iter_mut().filter(|g| g.turn < 1.0 && g.step > 0.0) {
                        let window = 0.5 - 0.5 * sine(grain.turn + 0.25);
                        let x = [0, 1].map(|s| self.lines[s].read_smooth(grain.delay.max(1.0)) * window);
                        y[0] += x[0] * grain.sides[0][0] + x[1] * grain.sides[0][1];
                        y[1] += x[0] * grain.sides[1][0] + x[1] * grain.sides[1][1];
                        grain.delay += grain.by;
                        grain.turn += grain.step;
                    }
                    y
                }
            };
            let k = trim * level;
            (out[0].l[i], out[0].r[i]) = ((plain[0] * dry + y[0] * wet) * k, (plain[1] * dry + y[1] * wet) * k);
        }
    }
}

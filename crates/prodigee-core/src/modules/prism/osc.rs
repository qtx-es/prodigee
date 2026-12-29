//! The oscillator of Prism: six ways to make a tone behind the same knobs.

use super::neural::{BANDS, HARMONICS, Model};
use super::tables::{FRAMES, PARTIALS, Tables, wrap};
use crate::dsp::{Delay, Noise, Svf, SvfCoef, pole};
use crate::take::Take;
use std::f64::consts::{PI, TAU};

pub const ENGINES: &[&str] = &["wavetable", "spectral", "cloud", "modal", "string", "noise", "sample", "grains", "neural", "own table"];
pub const WARPS: &[&str] = &["none", "bend", "sync", "formant", "fm", "self", "fold", "ring"];
/// What a wave can go through after its warp.
pub const AFTERS: &[&str] = &["none", "fold", "ring", "push"];
/// Samples of each cycle in a take that is a table.
const CYCLE: usize = 2048;
pub const COPIES: usize = 16;
pub const LOOPS: &[&str] = &["off", "on", "both ways"];

/// What the knobs and the modulation ask for, for a few samples.
pub struct Shape<'a> {
    pub engine: usize,
    pub table: usize,
    pub shape: f64,
    pub warp: usize,
    pub amount: f64,
    pub after: usize,
    pub after_much: f64,
    /// Cycles per sample.
    pub dt: f64,
    pub copies: usize,
    /// In semitones, to each side.
    pub detune: f64,
    pub spread: f64,
    pub stretch: f64,
    pub bright: f64,
    pub decay: f64,
    pub bow: f64,
    pub spot: f64,
    /// Seconds of a grain, and how fast the grains go through the sample.
    pub grain: f64,
    pub scan: f64,
    pub sample: Option<&'a Take>,
    /// Frequency at which the sample sounds as it is.
    pub root: f64,
    pub looping: usize,
    /// From 0 to 1.
    pub loop_range: [f64; 2],
    /// Of the note, as a MIDI number, and its velocity.
    pub pitch: f64,
    pub vel: f64,
    pub gate: bool,
    pub sr: f64,
    /// Samples that it will be used for.
    pub n: usize,
}

struct Partials {
    re: [f64; PARTIALS],
    im: [f64; PARTIALS],
    cos: [f64; PARTIALS],
    sin: [f64; PARTIALS],
    gain: [[f64; PARTIALS]; 2],
    step: [[f64; PARTIALS]; 2],
}

pub struct Osc {
    noise: Noise,
    /// Per copy or grain: its phase, how much it advances and its gain in each side.
    phase: [f64; COPIES],
    dt: [f64; COPIES],
    pan: [[f64; 2]; COPIES],
    /// Per grain: how far it is in its life, how fast it goes, and what sets it
    /// apart in pitch, side and shape.
    life: [f64; COPIES],
    speed: [f64; COPIES],
    chance: [[f64; 3]; COPIES],
    at: f64,
    at_step: f64,
    mips: [usize; 2],
    partials: Partials,
    /// How far the strike is, from 0 to 1.
    strike: f64,
    strike_step: f64,
    string: Delay,
    loss: f64,
    hum: f64,
    stiff: [[f64; 2]; 4],
    pick: f64,
    coef: StringCoef,
    band: [Svf; 2],
    band_coef: SvfCoef,
    band_gain: f64,
    /// Seconds of the sample where each copy or grain is.
    place: [f64; COPIES],
    /// Those of the head that the grains follow.
    head: f64,
    /// Samples since the note started.
    age: f64,
    octave: usize,
    /// How many times faster than the note a warp reads.
    steep: f64,
    /// What the network said the last time, and parts until the next.
    heard: [f64; HARMONICS],
    wait: u32,
    air: [Svf; BANDS + 1],
    air_coef: [SvfCoef; BANDS + 1],
    /// What it is, and how much it changes in each sample.
    air_gain: [[f64; 2]; BANDS + 1],
    /// Before folding, once and again.
    last: [f64; 2],
    push: [f64; 2],
    /// The two last samples, for the feedback.
    fed: [f64; 2],
}

#[derive(Default)]
struct StringCoef {
    delay: f64,
    gain: f64,
    loss: f64,
    hum: f64,
    stiff: f64,
    pick: f64,
    taps: [f64; 2],
}

/// What is missing, `t` samples away from a jump of 1 in the value and in the
/// slope, to have no more harmonics than a cubic spline.
fn rounding(t: f64) -> (f64, f64) {
    let (t2, t4) = (t * t, t * t * t * t);
    if t < 1.0 {
        (0.5 - t / 1.5 + t2 * t / 3.0 - t4 / 8.0, 7.0 / 30.0 - t / 2.0 + t2 / 3.0 - t4 / 12.0 + t4 * t / 40.0)
    } else {
        let far = 2.0 - t;
        let far4 = far * far * far * far;
        (far4 / 24.0, far4 * far / 120.0)
    }
}

/// Centers of the bands of the network, and one more over what it heard: the
/// recordings that it learned from end at 8 kHz.
const AIR: [f64; BANDS + 1] = [125.0, 354.0, 671.0, 1162.0, 1897.0, 2939.0, 4327.0, 6286.0, 10500.0];
const AIR_Q: f64 = 1.8;

fn window(x: f64) -> f64 {
    let y = 4.0 * x * (1.0 - x);
    y * y
}

/// Between -1 and 1, and very near to the real one.
pub fn tanh(x: f64) -> f64 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// The mean of the folder between one sample and the next, from its
/// antiderivative: it aliases much less than its value.
fn fold(mut y: [f64; 2], much: f64, last: &mut [f64; 2]) -> [f64; 2] {
    let g = PI / 2.0 * (1.0 + 7.0 * much);
    for (y, last) in y.iter_mut().zip(last) {
        let (x, d) = (*y, *y - *last);
        *y = 0.7 * if d.abs() < 2e-3 { (g * (x + *last) * 0.5).sin() } else { ((g * *last).cos() - (g * x).cos()) / (g * d) };
        *last = x;
    }
    y
}

impl Osc {
    pub fn new(seed: u32, sr: f64) -> Self {
        let mut noise = Noise::new(seed);
        let zero = [0.0; PARTIALS];
        Osc {
            phase: std::array::from_fn(|_| wrap(noise.tick())),
            noise,
            dt: [0.0; COPIES],
            pan: [[0.0; 2]; COPIES],
            life: [1.0; COPIES],
            speed: [0.0; COPIES],
            chance: [[0.0; 3]; COPIES],
            at: 0.0,
            at_step: 0.0,
            mips: [0; 2],
            partials: Partials { re: zero, im: zero, cos: zero, sin: zero, gain: [zero; 2], step: [zero; 2] },
            strike: 1.0,
            strike_step: 0.0,
            // down to 10 Hz
            string: Delay::new((sr / 10.0) as usize),
            loss: 0.0,
            hum: 0.0,
            stiff: [[0.0; 2]; 4],
            pick: 0.0,
            coef: StringCoef::default(),
            band: Default::default(),
            band_coef: SvfCoef::new(1000.0, 0.7, sr),
            band_gain: 1.0,
            place: [0.0; COPIES],
            head: 0.0,
            age: 0.0,
            octave: 0,
            steep: 1.0,
            heard: [0.0; HARMONICS],
            wait: 0,
            air: Default::default(),
            air_coef: AIR.map(|f| SvfCoef::new(f, AIR_Q, sr)),
            air_gain: [[0.0; 2]; BANDS + 1],
            last: [0.0; 2],
            push: [0.0; 2],
            fed: [0.0; 2],
        }
    }

    /// A note starts. `fresh` if the voice was silent.
    pub fn strike(&mut self, s: &Shape, fresh: bool) {
        self.strike = 0.0;
        (self.age, self.wait, self.head) = (0.0, 0, 0.0);
        if let (6, Some(take)) = (s.engine, s.sample) {
            self.place = [(s.shape * take.seconds() as f64); COPIES];
        }
        if !fresh {
            return;
        }
        // one copy starts always the same, so that a bass hits always the same
        for (i, p) in self.phase.iter_mut().enumerate() {
            *p = if s.copies == 1 { 0.0 } else { wrap(self.noise.tick() + i as f64 * 0.382) };
        }
        self.at = s.shape * (FRAMES - 1) as f64;
        // the grains start at different moments of their lives
        for i in 0..COPIES {
            self.grain(i, s);
            self.life[i] = wrap(i as f64 * 0.618);
        }
        let p = &mut self.partials;
        p.gain = [[0.0; PARTIALS]; 2];
        for i in 0..PARTIALS {
            let (sin, cos) = if matches!(s.engine, 1 | 8) { (TAU * wrap(self.noise.tick())).sin_cos() } else { (0.0, 0.0) };
            (p.re[i], p.im[i]) = (cos, sin);
        }
        if s.engine == 4 {
            self.string.clear();
        }
        (self.loss, self.hum, self.pick) = (0.0, 0.0, 0.0);
        self.stiff = Default::default();
        self.band = Default::default();
        self.air = Default::default();
        self.air_gain = [[0.0; 2]; BANDS + 1];
        (self.last, self.push, self.fed) = ([0.0; 2], [0.0; 2], [0.0; 2]);
    }

    fn grain(&mut self, i: usize, s: &Shape) {
        self.life[i] = 0.0;
        self.speed[i] = 1.0 / (s.sr * s.grain * (1.0 + 0.5 * self.noise.tick()));
        self.chance[i] = std::array::from_fn(|_| self.noise.tick());
        if let (7, Some(take)) = (s.engine, s.sample) {
            let long = take.seconds() as f64;
            let at = (s.shape + self.chance[i][2] * s.spot * 0.25) * long + self.head;
            self.place[i] = at.rem_euclid(long.max(1e-3));
        }
    }

    /// Gets ready for the next `s.n` samples.
    pub fn prepare(&mut self, s: &Shape, tables: &Tables, model: &Model) {
        self.at_step = (s.shape * (FRAMES - 1) as f64 - self.at) / s.n as f64;
        // a strike goes from a soft mallet to a hard one
        self.strike_step = 1.0 / (s.sr * 0.006 * 0.08f64.powf(s.bright));
        match s.engine {
            0 | 2 => self.waves(s),
            9 => {
                self.waves(s);
                // as many copies down as the warp goes fast
                let long = s.sample.map_or(CYCLE, |t| t.left.len().min(CYCLE)) as f64;
                self.octave = (s.dt * (s.detune / 12.0).exp2() * self.steep * long / 1.5).max(1.0).log2().ceil() as usize;
            }
            6 | 7 => {
                self.waves(s);
                // the copy of the sample whose highs do not come back as something else
                let rate = s.sample.map_or(1.0, |t| s.dt / s.root * t.sr as f64);
                self.octave = (rate / 1.5).max(1.0).log2().ceil() as usize;
            }
            1 | 3 => {
                let partials = tables.partials(s.table, s.shape * (FRAMES - 1) as f64);
                self.bank(s, partials);
            }
            8 => self.play(s, model),
            4 => self.tune_string(s),
            _ => {
                let q = 0.5 * 160f64.powf(s.shape);
                self.band_coef = SvfCoef::new((s.dt * s.sr).min(18000.0), q, s.sr);
                // what is lost when the band gets narrow
                self.band_gain = 0.5 * (s.sr / 96000.0 * 48000.0 / (s.dt * s.sr).clamp(60.0, 18000.0) / q).sqrt().min(12.0);
            }
        }
    }

    fn waves(&mut self, s: &Shape) {
        let n = s.copies as f64;
        let gain = 1.0 / n.sqrt();
        for i in 0..s.copies {
            let side = if s.copies == 1 { 0.0 } else { 2.0 * i as f64 / (n - 1.0) - 1.0 };
            let (tune, side) = if matches!(s.engine, 2 | 7) {
                (self.chance[i][0], self.chance[i][1])
            } else {
                // not evenly, so that they do not beat together; neighbours go to opposite sides
                (side * (0.8 + 0.2 * side.abs()), if i % 2 == 0 { side } else { -side })
            };
            self.dt[i] = (s.dt * ((tune * s.detune) / 12.0).exp2()).min(0.24);
            let turn = (1.0 + side * s.spread) * PI / 4.0;
            self.pan[i] = [turn.cos() * 1.414 * gain, turn.sin() * 1.414 * gain];
        }
        let k = 0.5 - 0.48 * s.amount;
        // a warp reads the table faster, so it needs a copy with fewer harmonics;
        // what comes back over 0.5 stays where nobody hears it, until 0.75
        let (slopes, limit) = match s.warp {
            1 => ([0.5 / k, 0.5 / (1.0 - k)], 0.7),
            2 => ([1.0 + 7.0 * s.amount; 2], 0.7),
            3 => ([1.0 + 11.0 * s.amount; 2], 0.7),
            4 => ([1.0 + 5.0 * s.amount * s.amount; 2], 0.7),
            5 => ([1.0 + 2.0 * s.amount; 2], 0.7),
            _ => ([1.0; 2], 0.5),
        };
        self.steep = slopes[0].max(slopes[1]);
        let fastest = s.dt * (s.detune / 12.0).exp2();
        self.mips = slopes.map(|x| Tables::mip(fastest * x, limit));
    }

    /// Asks the network, not in every part: an instrument does not change so fast.
    fn play(&mut self, s: &Shape, model: &Model) {
        if self.wait == 0 {
            self.wait = 6;
            // `decay` stretches the time of the note; at 2 it is the real one
            let seconds = 0.012 + self.age / s.sr * 2.0 / s.decay;
            let out = model.frame(s.shape, s.spot, s.pitch, s.vel, seconds);
            self.heard.copy_from_slice(&out[..HARMONICS]);
            // over 7 kHz it did not hear anything: they go on falling from the last ones
            let last = (7000.0 / (s.dt * s.sr)) as usize;
            if (1..HARMONICS).contains(&last) {
                let from = last.saturating_sub(3);
                let level = self.heard[from..last].iter().sum::<f64>() / (last - from) as f64;
                for (i, g) in self.heard.iter_mut().enumerate().skip(last) {
                    *g = level * (last as f64 / (i + 1) as f64).powi(3);
                }
            }
            let steps = (self.wait * s.n as u32) as f64;
            for (i, gain) in self.air_gain.iter_mut().enumerate() {
                let level = if i < BANDS { out[HARMONICS + i] } else { out[HARMONICS + BANDS - 1] * 0.5 };
                // the noise of a band of this width, compared with the white one
                let through = 0.577 * (PI / 2.0 * AIR[i] / AIR_Q / (s.sr / 2.0)).sqrt() * AIR_Q;
                gain[1] = (level * 0.4 / through - gain[0]) / steps;
            }
        }
        self.wait -= 1;
        self.bank(s, self.heard);
    }

    fn bank(&mut self, s: &Shape, mut gains: [f64; PARTIALS]) {
        let (rings, neural) = (s.engine == 3, s.engine == 8);
        // from the harmonics of a string to those of a bar
        let bend = 0.4 * s.stretch * s.stretch * s.stretch;
        // the network knows its own brightness: there, the default changes nothing
        let tilt = (if neural { 0.6 } else { 0.5 } - s.bright) * 2.0;
        let mut power = 1e-9;
        for (i, g) in gains.iter_mut().enumerate() {
            let n = (i + 1) as f64;
            let ratio = n * ((1.0 + bend * n * n) / (1.0 + bend)).sqrt();
            let shimmer = (((i * 7 + 3) % 11) as f64 / 5.0 - 1.0) * s.detune / 12.0;
            let dt = s.dt * ratio * if i > 0 { shimmer.exp2() } else { 1.0 };
            let radius = if rings {
                let seconds = s.decay / (1.0 + (1.0 - s.bright).powi(2) * 0.8 * (ratio - 1.0));
                (-6.9 / (seconds * s.sr)).exp()
            } else {
                1.0
            };
            let (sin, cos) = (TAU * dt.min(0.5)).sin_cos();
            (self.partials.cos[i], self.partials.sin[i]) = (cos * radius, sin * radius);
            // where it is struck, the partials that do not move there are missing
            let spot = if neural { 1.0 } else { (PI * n * (0.5 - 0.48 * s.spot)).sin().abs() };
            // up to 20 kHz, and leaving little by little
            let edge = ((0.21 - dt) / 0.03).clamp(0.0, 1.0);
            *g = if rings { g.sqrt() * n.powf(-0.4) } else { *g * n.powf(-tilt) } * spot;
            power += *g * *g;
            *g *= edge;
        }
        let level = if neural { 0.45 } else { (if rings { 1.1 } else { 0.64 }) / power.sqrt() };
        for (i, g) in gains.iter().enumerate() {
            let side = if i == 0 { 0.0 } else if i % 2 == 1 { s.spread } else { -s.spread } * 0.8;
            for c in 0..2 {
                let target = g * level * if c == 0 { 1.0 - side } else { 1.0 + side };
                self.partials.step[c][i] = (target - self.partials.gain[c][i]) / s.n as f64;
            }
        }
        if !rings {
            // the rounding does not make them grow nor fade
            for (re, im) in self.partials.re.iter_mut().zip(&mut self.partials.im) {
                let k = 1.5 - 0.5 * (*re * *re + *im * *im);
                (*re, *im) = (*re * k, *im * k);
            }
        }
    }

    fn tune_string(&mut self, s: &Shape) {
        let w = TAU * s.dt.min(0.2);
        let period = TAU / w;
        // the samples that each piece of the loop delays the fundamental
        let p = (0.75 * (1.0 - s.bright)).min(period * 0.05);
        let low = (p * w.sin()).atan2(1.0 - p * w.cos()) / w;
        let weight = (1.0 - p) / (1.0 - 2.0 * p * w.cos() + p * p).sqrt();
        let hum = w / 200.0;
        let high = -(hum / w).atan() / w;
        let mut a = -0.85 * s.stretch;
        let each = |a: f64| 1.0 - 2.0 * (a * w.sin()).atan2(1.0 + a * w.cos()) / w;
        while each(a) * 4.0 > period * 0.6 && a < -0.01 {
            a *= 0.8;
        }
        let stiff = if each(a) * 4.0 > period * 0.6 { 0.0 } else { each(a) * 4.0 };
        let mut gain = ((-6.9 * period / (s.decay * s.sr)).exp() / weight).min(0.9999);
        if s.gate && s.bow > 0.0 {
            // a bow gives back more than what is lost, until the string cannot move more
            gain += (1.03 / weight - gain) * s.bow.sqrt();
        }
        let delay = (period - low - high - stiff - 1.0).max(1.0);
        self.coef = StringCoef {
            delay,
            gain,
            loss: 1.0 - p,
            hum,
            stiff: if stiff > 0.0 { a } else { 2.0 },
            pick: pole(0.0004 * 0.02f64.powf(s.shape), s.sr),
            taps: [-1.0, 1.0].map(|side| delay * (0.5 - 0.44 * s.spot + side * 0.05 * s.spread)),
        };
    }

    /// `other` is what the other oscillator gave.
    pub fn tick(&mut self, s: &Shape, tables: &Tables, other: f64) -> [f64; 2] {
        self.at += self.at_step;
        self.age += 1.0;
        let mut y = match s.engine {
            0 | 9 => {
                let mut y = [0.0; 2];
                for i in 0..s.copies {
                    let x = self.wave(i, s, tables, self.at, other);
                    y = [y[0] + x * self.pan[i][0], y[1] + x * self.pan[i][1]];
                }
                y
            }
            2 => {
                let mut y = [0.0; 2];
                for i in 0..s.copies {
                    let at = (self.at + self.chance[i][2] * s.spot * 4.0).clamp(0.0, (FRAMES - 1) as f64);
                    let x = self.wave(i, s, tables, at, other) * window(self.life[i]) * 1.6;
                    y = [y[0] + x * self.pan[i][0], y[1] + x * self.pan[i][1]];
                    self.life[i] += self.speed[i];
                    if self.life[i] >= 1.0 {
                        self.grain(i, s);
                    }
                }
                y
            }
            6 => self.sampler(s),
            7 => self.grains(s),
            1 | 3 | 8 => {
                let x = if s.engine == 3 { self.exciter(s) } else { 0.0 };
                let p = &mut self.partials;
                // in lanes, so that the compiler does several at once
                let mut sum = [[0.0f64; 4]; 2];
                for from in (0..PARTIALS).step_by(4) {
                    for k in 0..4 {
                        let i = from + k;
                        let re = p.re[i] * p.cos[i] - p.im[i] * p.sin[i] + x;
                        let im = p.re[i] * p.sin[i] + p.im[i] * p.cos[i];
                        (p.re[i], p.im[i]) = (re, im);
                        p.gain[0][i] += p.step[0][i];
                        p.gain[1][i] += p.step[1][i];
                        sum[0][k] += im * p.gain[0][i];
                        sum[1][k] += im * p.gain[1][i];
                    }
                }
                let mut y = sum.map(|s| s.iter().sum::<f64>());
                if s.engine == 8 {
                    let x = self.noise.tick();
                    for (i, (svf, gain)) in self.air.iter_mut().zip(&mut self.air_gain).enumerate() {
                        gain[0] += gain[1];
                        let x = svf.tick(x, &self.air_coef[i]).1 * gain[0];
                        let side = if i % 2 == 0 { 0.5 } else { -0.5 } * s.spread;
                        y = [y[0] + x * (1.0 - side), y[1] + x * (1.0 + side)];
                    }
                }
                if s.engine == 3 { y.map(|y| tanh(y * 0.5) * 2.0) } else { y }
            }
            4 => self.pluck(s),
            _ => std::array::from_fn(|c| {
                let x = self.noise.tick();
                let band = self.band[c].tick(x, &self.band_coef).1;
                // open, it is white
                let k = (s.shape * 4.0).min(1.0);
                x * 0.6 * (1.0 - k) + tanh(band * self.band_gain) * k
            }),
        };
        match s.warp {
            6 => y = fold(y, s.amount, &mut self.last),
            7 => y = y.map(|y| y * (1.0 - s.amount + s.amount * other * 1.8)),
            _ => {}
        }
        match s.after {
            1 => y = fold(y, s.after_much, &mut self.push),
            2 => y = y.map(|y| y * (1.0 - s.after_much + s.after_much * other * 1.8)),
            3 => {
                // from the integral, as the folder
                let g = 1.0 + 11.0 * s.after_much * s.after_much;
                let area = |x: f64| { let x = (g * x).abs(); (x + (-2.0 * x).exp().ln_1p()) / g };
                for (y, last) in y.iter_mut().zip(&mut self.push) {
                    let (x, d) = (*y, *y - *last);
                    *y = if d.abs() < 1e-3 { tanh(g * (x + *last) * 0.5) } else { (area(x) - area(*last)) / d } / g.sqrt();
                    *last = x;
                }
            }
            _ => {}
        }
        self.fed = [(y[0] + y[1]) * 0.5, self.fed[0]];
        y
    }

    fn sampler(&mut self, s: &Shape) -> [f64; 2] {
        let Some(take) = s.sample else { return [0.0; 2] };
        let long = take.seconds() as f64;
        let [from, to] = s.loop_range.map(|x| x * long);
        let inside = to - from;
        // too short to be a loop
        let looping = if inside > 0.0005 { s.looping } else { 0 };
        // around the jump, what is before the loop comes in little by little
        let fade = (inside / 4.0).min(0.01).min(from);
        let mut y = [0.0; 2];
        for i in 0..s.copies {
            let place = &mut self.place[i];
            let mut at = *place;
            if looping == 2 && at > to {
                // the way back: `place` goes on, and what is read is its reflection
                let turn = (at - to).rem_euclid(inside * 2.0);
                at = if turn < inside { to - turn } else { from + turn - inside };
            }
            let mut x = take.read_octave(self.octave, at);
            if looping == 1 && fade > 0.0 && at > to - fade {
                let k = (at - (to - fade)) / fade;
                let other = take.read_octave(self.octave, at - inside);
                x = [x[0] + (other[0] - x[0]) * k, x[1] + (other[1] - x[1]) * k];
            }
            y = [y[0] + x[0] * self.pan[i][0], y[1] + x[1] * self.pan[i][1]];
            *place += self.dt[i] / s.root;
            if looping == 1 && *place >= to {
                *place = from + (*place - to).rem_euclid(inside);
            }
        }
        // starting in the middle of a wave does not click
        let k = if s.shape > 0.0 { (self.age / (0.001 * s.sr)).min(1.0) } else { 1.0 };
        y.map(|y| y * k)
    }

    fn grains(&mut self, s: &Shape) -> [f64; 2] {
        let Some(take) = s.sample else { return [0.0; 2] };
        self.head += s.scan / s.sr;
        let mut y = [0.0; 2];
        for i in 0..s.copies {
            let x = take.read_octave(self.octave, self.place[i]);
            let k = window(self.life[i]) * 1.6;
            y = [y[0] + x[0] * self.pan[i][0] * k, y[1] + x[1] * self.pan[i][1] * k];
            self.place[i] += self.dt[i] / s.root;
            self.life[i] += self.speed[i];
            if self.life[i] >= 1.0 {
                self.grain(i, s);
            }
        }
        y
    }

    pub fn heard(&self) -> f64 {
        self.fed[0]
    }

    fn wave(&mut self, i: usize, s: &Shape, tables: &Tables, at: f64, other: f64) -> f64 {
        let (phase, dt) = (self.phase[i], self.dt[i]);
        self.phase[i] = wrap(phase + dt);
        let octave = self.octave;
        let read = |mip: usize, phase: f64| {
            if s.engine != 9 {
                return tables.read(s.table, mip, at, phase);
            }
            let Some(take) = s.sample else { return 0.0 };
            let long = take.left.len().min(CYCLE);
            let all = (take.left.len() / long.max(1)).max(1);
            let place = at / (FRAMES - 1) as f64 * (all - 1) as f64;
            let frame = (place as usize).min(all - 1);
            let one = |frame: usize| take.read_fine(octave, ((frame * long) as f64 + phase * long as f64).min(take.left.len() as f64 - 1.0))[0];
            let k = place - frame as f64;
            if k > 0.0 && frame + 1 < all { one(frame) * (1.0 - k) + one(frame + 1) * k } else { one(frame) }
        };
        let [first, second] = self.mips;
        match s.warp {
            1 => {
                let k = 0.5 - 0.48 * s.amount;
                if phase < k { read(first, phase * 0.5 / k) } else { read(second, 0.5 + (phase - k) * 0.5 / (1.0 - k)) }
            }
            2 => {
                let ratio = 1.0 + 7.0 * s.amount;
                let mut y = read(first, wrap(phase * ratio));
                let away = if phase < 0.5 { phase } else { phase - 1.0 } / dt;
                if away.abs() < 2.0 {
                    // when it starts again both the value and the slope jump: they
                    // are rounded along four samples
                    let step = dt * ratio;
                    let (from, to) = (read(first, wrap(ratio)), read(first, 0.0));
                    let slope = (read(first, wrap(step * 0.5)) - read(first, wrap(1.0 - step * 0.5))) - (read(first, wrap(ratio + step * 0.5)) - read(first, wrap(ratio - step * 0.5)));
                    let (jump, bend) = rounding(away.abs());
                    y += (to - from) * if away < 0.0 { jump } else { -jump } + slope * bend;
                }
                y
            }
            3 => read(first, wrap(phase * (1.0 + 11.0 * s.amount))) * window(phase) * 1.6,
            4 => read(first, wrap(phase + s.amount * s.amount * other)),
            5 => read(first, wrap(phase + s.amount * 0.17 * (self.fed[0] + self.fed[1]))),
            _ => read(first, phase),
        }
    }

    /// What hits a body, or rubs it while the key is down.
    fn exciter(&mut self, s: &Shape) -> f64 {
        let mut x = 0.0;
        if self.strike < 1.0 {
            x = window(self.strike) * self.strike_step * 1.9 * (1.0 + 0.5 * self.noise.tick()) * (1.0 - s.bow);
            self.strike += self.strike_step;
        }
        if s.gate && s.bow > 0.0 {
            // more, the less that the body keeps
            x += self.noise.tick() * s.bow * (14.0 / (s.decay * s.sr)).sqrt().min(0.05);
        }
        x
    }

    fn pluck(&mut self, s: &Shape) -> [f64; 2] {
        let c = &self.coef;
        let mut x = self.string.read_smooth(c.delay);
        if c.stiff < 1.0 {
            for [a, b] in &mut self.stiff {
                let y = c.stiff * (x - *b) + *a;
                (*a, *b) = (x, y);
                x = y;
            }
        }
        self.loss += (x - self.loss) * c.loss;
        self.hum += (self.loss - self.hum) * c.hum;
        let mut x = (self.loss - self.hum) * c.gain;
        let mut push = 0.0;
        if self.strike < 1.0 {
            // the finger is on the string during a period
            push = self.noise.tick() * 1.5 * (1.0 - 0.8 * s.bow);
            self.strike += s.dt.min(1.0);
        } else if s.gate && s.bow > 0.0 {
            push = self.noise.tick() * 0.02 * s.bow;
        }
        self.pick += (push - self.pick) * c.pick;
        x += self.pick;
        self.string.push(if s.bow > 0.0 || x.abs() > 1.0 { tanh(x * 0.8) * 1.25 } else { x });
        let x = self.string.read(0.0);
        // it is heard at a point: what goes and what comes back
        c.taps.map(|tap| (x - self.string.read(tap)) * 0.8)
    }
}

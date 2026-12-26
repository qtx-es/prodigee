//! The oscillator of Prism: six ways to make a tone behind the same knobs.

use super::tables::{FRAMES, PARTIALS, Tables, wrap};
use crate::dsp::{Delay, Noise, Svf, SvfCoef, pole};
use std::f32::consts::{PI, TAU};

pub const ENGINES: &[&str] = &["wavetable", "spectral", "cloud", "modal", "string", "noise"];
pub const WARPS: &[&str] = &["none", "bend", "sync", "formant", "fm", "self", "fold", "ring"];
pub const COPIES: usize = 8;

/// What the knobs and the modulation ask for, for a few samples.
pub struct Shape {
    pub engine: usize,
    pub table: usize,
    pub shape: f32,
    pub warp: usize,
    pub amount: f32,
    /// Cycles per sample.
    pub dt: f32,
    pub copies: usize,
    /// In semitones, to each side.
    pub detune: f32,
    pub spread: f32,
    pub stretch: f32,
    pub bright: f32,
    pub decay: f32,
    pub bow: f32,
    pub spot: f32,
    pub gate: bool,
    pub sr: f32,
    /// Samples that it will be used for.
    pub n: usize,
}

struct Partials {
    re: [f32; PARTIALS],
    im: [f32; PARTIALS],
    cos: [f32; PARTIALS],
    sin: [f32; PARTIALS],
    gain: [[f32; PARTIALS]; 2],
    step: [[f32; PARTIALS]; 2],
}

pub struct Osc {
    noise: Noise,
    /// Per copy or grain: its phase, how much it advances and its gain in each side.
    phase: [f32; COPIES],
    dt: [f32; COPIES],
    pan: [[f32; 2]; COPIES],
    /// Per grain: how far it is in its life, how fast it goes, and what sets it
    /// apart in pitch, side and shape.
    life: [f32; COPIES],
    speed: [f32; COPIES],
    chance: [[f32; 3]; COPIES],
    at: f32,
    at_step: f32,
    mips: [usize; 2],
    partials: Partials,
    /// How far the strike is, from 0 to 1.
    strike: f32,
    strike_step: f32,
    string: Delay,
    loss: f32,
    hum: f32,
    stiff: [[f32; 2]; 4],
    pick: f32,
    coef: StringCoef,
    band: [Svf; 2],
    band_coef: SvfCoef,
    band_gain: f32,
    /// Before folding.
    last: [f32; 2],
    /// The two last samples, for the feedback.
    fed: [f32; 2],
}

#[derive(Default)]
struct StringCoef {
    delay: f32,
    gain: f32,
    loss: f32,
    hum: f32,
    stiff: f32,
    pick: f32,
    taps: [f32; 2],
}

/// What is missing, `t` samples away from a jump of 1 in the value and in the
/// slope, to have no more harmonics than a cubic spline.
fn rounding(t: f32) -> (f32, f32) {
    let (t2, t4) = (t * t, t * t * t * t);
    if t < 1.0 {
        (0.5 - t / 1.5 + t2 * t / 3.0 - t4 / 8.0, 7.0 / 30.0 - t / 2.0 + t2 / 3.0 - t4 / 12.0 + t4 * t / 40.0)
    } else {
        let far = 2.0 - t;
        let far4 = far * far * far * far;
        (far4 / 24.0, far4 * far / 120.0)
    }
}

fn window(x: f32) -> f32 {
    let y = 4.0 * x * (1.0 - x);
    y * y
}

/// Between -1 and 1, and very near to the real one.
pub fn tanh(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

impl Osc {
    pub fn new(seed: u32, sr: f32) -> Self {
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
            last: [0.0; 2],
            fed: [0.0; 2],
        }
    }

    /// A note starts. `fresh` if the voice was silent.
    pub fn strike(&mut self, s: &Shape, fresh: bool) {
        self.strike = 0.0;
        if !fresh {
            return;
        }
        // one copy starts always the same, so that a bass hits always the same
        for (i, p) in self.phase.iter_mut().enumerate() {
            *p = if s.copies == 1 { 0.0 } else { wrap(self.noise.tick() + i as f32 * 0.382) };
        }
        self.at = s.shape * (FRAMES - 1) as f32;
        // the grains start at different moments of their lives
        for i in 0..COPIES {
            self.grain(i, s);
            self.life[i] = wrap(i as f32 * 0.618);
        }
        let p = &mut self.partials;
        p.gain = [[0.0; PARTIALS]; 2];
        for i in 0..PARTIALS {
            let (sin, cos) = if s.engine == 1 { (TAU * wrap(self.noise.tick())).sin_cos() } else { (0.0, 0.0) };
            (p.re[i], p.im[i]) = (cos, sin);
        }
        if s.engine == 4 {
            self.string.clear();
        }
        (self.loss, self.hum, self.pick) = (0.0, 0.0, 0.0);
        self.stiff = Default::default();
        self.band = Default::default();
        (self.last, self.fed) = ([0.0; 2], [0.0; 2]);
    }

    fn grain(&mut self, i: usize, s: &Shape) {
        self.life[i] = 0.0;
        self.speed[i] = 1.0 / (s.sr * (0.09 + 0.05 * self.noise.tick()));
        self.chance[i] = std::array::from_fn(|_| self.noise.tick());
    }

    /// Gets ready for the next `s.n` samples.
    pub fn prepare(&mut self, s: &Shape, tables: &Tables) {
        self.at_step = (s.shape * (FRAMES - 1) as f32 - self.at) / s.n as f32;
        // a strike goes from a soft mallet to a hard one
        self.strike_step = 1.0 / (s.sr * 0.006 * 0.08f32.powf(s.bright));
        match s.engine {
            0 | 2 => self.waves(s),
            1 | 3 => self.bank(s, tables),
            4 => self.tune_string(s),
            _ => {
                let q = 0.5 * 160f32.powf(s.shape);
                self.band_coef = SvfCoef::new((s.dt * s.sr).min(18000.0), q, s.sr);
                // what is lost when the band gets narrow
                self.band_gain = 0.5 * (s.sr / 96000.0 * 48000.0 / (s.dt * s.sr).clamp(60.0, 18000.0) / q).sqrt().min(12.0);
            }
        }
    }

    fn waves(&mut self, s: &Shape) {
        let n = s.copies as f32;
        let gain = 1.0 / n.sqrt();
        for i in 0..s.copies {
            let side = if s.copies == 1 { 0.0 } else { 2.0 * i as f32 / (n - 1.0) - 1.0 };
            let (tune, side) = if s.engine == 2 {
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
        let fastest = s.dt * (s.detune / 12.0).exp2();
        self.mips = slopes.map(|x| Tables::mip(fastest * x, limit));
    }

    fn bank(&mut self, s: &Shape, tables: &Tables) {
        let rings = s.engine == 3;
        let mut gains = tables.partials(s.table, s.shape * (FRAMES - 1) as f32);
        // from the harmonics of a string to those of a bar
        let bend = 0.4 * s.stretch * s.stretch * s.stretch;
        let tilt = (0.5 - s.bright) * 2.0;
        let mut power = 1e-9;
        for (i, g) in gains.iter_mut().enumerate() {
            let n = (i + 1) as f32;
            let ratio = n * ((1.0 + bend * n * n) / (1.0 + bend)).sqrt();
            let shimmer = (((i * 7 + 3) % 11) as f32 / 5.0 - 1.0) * s.detune / 12.0;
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
            let spot = (PI * n * (0.5 - 0.48 * s.spot)).sin().abs();
            // up to 20 kHz, and leaving little by little
            let edge = ((0.21 - dt) / 0.03).clamp(0.0, 1.0);
            *g = if rings { g.sqrt() * n.powf(-0.4) } else { *g * n.powf(-tilt) } * spot;
            power += *g * *g;
            *g *= edge;
        }
        let level = if rings { 1.1 } else { 0.64 } / power.sqrt();
        for (i, g) in gains.iter().enumerate() {
            let side = if i == 0 { 0.0 } else if i % 2 == 1 { s.spread } else { -s.spread } * 0.8;
            for c in 0..2 {
                let target = g * level * if c == 0 { 1.0 - side } else { 1.0 + side };
                self.partials.step[c][i] = (target - self.partials.gain[c][i]) / s.n as f32;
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
        let each = |a: f32| 1.0 - 2.0 * (a * w.sin()).atan2(1.0 + a * w.cos()) / w;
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
            pick: pole(0.0004 * 0.02f32.powf(s.shape), s.sr),
            taps: [-1.0, 1.0].map(|side| delay * (0.5 - 0.44 * s.spot + side * 0.05 * s.spread)),
        };
    }

    /// `other` is what the other oscillator gave.
    pub fn tick(&mut self, s: &Shape, tables: &Tables, other: f32) -> [f32; 2] {
        self.at += self.at_step;
        let mut y = match s.engine {
            0 => {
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
                    let at = (self.at + self.chance[i][2] * s.spot * 4.0).clamp(0.0, (FRAMES - 1) as f32);
                    let x = self.wave(i, s, tables, at, other) * window(self.life[i]) * 1.6;
                    y = [y[0] + x * self.pan[i][0], y[1] + x * self.pan[i][1]];
                    self.life[i] += self.speed[i];
                    if self.life[i] >= 1.0 {
                        self.grain(i, s);
                    }
                }
                y
            }
            1 | 3 => {
                let x = if s.engine == 3 { self.exciter(s) } else { 0.0 };
                let p = &mut self.partials;
                // in lanes, so that the compiler does several at once
                let mut sum = [[0.0f32; 4]; 2];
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
                let y = sum.map(|s| s.iter().sum::<f32>());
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
            6 => {
                // the mean of the folder between one sample and the next, from its
                // antiderivative: it aliases much less than its value
                let g = PI / 2.0 * (1.0 + 7.0 * s.amount);
                for (y, last) in y.iter_mut().zip(&mut self.last) {
                    let (x, d) = (*y, *y - *last);
                    *y = 0.7 * if d.abs() < 2e-3 { (g * (x + *last) * 0.5).sin() } else { ((g * *last).cos() - (g * x).cos()) / (g * d) };
                    *last = x;
                }
            }
            7 => y = y.map(|y| y * (1.0 - s.amount + s.amount * other * 1.8)),
            _ => {}
        }
        self.fed = [(y[0] + y[1]) * 0.5, self.fed[0]];
        y
    }

    pub fn heard(&self) -> f32 {
        self.fed[0]
    }

    fn wave(&mut self, i: usize, s: &Shape, tables: &Tables, at: f32, other: f32) -> f32 {
        let (phase, dt) = (self.phase[i], self.dt[i]);
        self.phase[i] = wrap(phase + dt);
        let read = |mip: usize, phase: f32| tables.read(s.table, mip, at, phase);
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
    fn exciter(&mut self, s: &Shape) -> f32 {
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

    fn pluck(&mut self, s: &Shape) -> [f32; 2] {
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

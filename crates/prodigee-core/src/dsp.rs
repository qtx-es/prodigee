//! Small pieces that the modules share.

use std::f32::consts::{PI, TAU};

pub fn db(value: f32) -> f32 {
    if value <= -60.0 { 0.0 } else { 10f32.powf(value / 20.0) }
}

pub fn to_db(gain: f32) -> f32 {
    20.0 * gain.max(1e-6).log10()
}

/// Coefficient of a one pole filter that covers 63% of the way in `seconds`.
pub fn pole(seconds: f32, sr: f32) -> f32 {
    1.0 - (-1.0 / (seconds.max(1e-5) * sr)).exp()
}

/// A gain that goes from its last value to the new one along a block.
#[derive(Default)]
pub struct Ramp(f32);

impl Ramp {
    pub fn to(&mut self, target: f32, n: usize) -> impl Iterator<Item = f32> + use<> {
        let (from, step) = (self.0, (target - self.0) / n as f32);
        self.0 = target;
        (1..=n).map(move |i| from + step * i as f32)
    }
}

pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Noise(seed | 1)
    }
    pub fn tick(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as i32 as f32 / i32::MAX as f32
    }
}

fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

/// saw, square, triangle, sine; `phase` goes from 0 to 1 and `dt` is what it
/// advances per sample. The corners are rounded so that they do not alias.
pub fn wave(shape: usize, phase: f32, dt: f32) -> f32 {
    match shape {
        0 => 2.0 * phase - 1.0 - blep(phase, dt),
        1 => {
            let half = (phase + 0.5).fract();
            (if phase < 0.5 { 1.0 } else { -1.0 }) + blep(phase, dt) - blep(half, dt)
        }
        2 => 1.0 - 4.0 * (phase - 0.5).abs(),
        _ => (phase * TAU).sin(),
    }
}

/// State variable filter, trapezoidal: stable when the cutoff moves.
#[derive(Default, Clone, Copy)]
pub struct Svf {
    a: f32,
    b: f32,
}

#[derive(Clone, Copy)]
pub struct SvfCoef {
    g: f32,
    k: f32,
    d: f32,
}

impl SvfCoef {
    /// `q` of 0.707 is flat.
    pub fn new(cutoff: f32, q: f32, sr: f32) -> Self {
        let g = (PI * (cutoff / sr).clamp(0.0001, 0.48)).tan();
        let k = 1.0 / q;
        SvfCoef { g, k, d: 1.0 / (1.0 + g * (g + k)) }
    }
}

impl Svf {
    /// Low, band and high pass.
    pub fn tick(&mut self, x: f32, c: &SvfCoef) -> (f32, f32, f32) {
        let high = (x - (c.g + c.k) * self.a - self.b) * c.d;
        let band = c.g * high + self.a;
        self.a = c.g * high + band;
        let low = c.g * band + self.b;
        self.b = c.g * band + low;
        (low, band, high)
    }
}

#[derive(Clone, Copy, Default)]
pub struct AdsrCoef {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

impl AdsrCoef {
    pub fn new(a: f32, d: f32, s: f32, r: f32, sr: f32) -> Self {
        AdsrCoef { attack: 1.0 / (a * sr).max(1.0), decay: pole(d / 4.0, sr), sustain: s, release: pole(r / 4.0, sr) }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Adsr {
    pub level: f32,
    attacking: bool,
}

impl Adsr {
    /// It starts from where it was, so a repeated note does not click.
    pub fn trigger(&mut self) {
        self.attacking = true;
    }

    pub fn tick(&mut self, gate: bool, c: &AdsrCoef) -> f32 {
        if !gate {
            self.attacking = false;
            self.level -= self.level * c.release;
        } else if self.attacking {
            self.level += c.attack;
            if self.level >= 1.0 {
                self.level = 1.0;
                self.attacking = false;
            }
        } else {
            self.level += (c.sustain - self.level) * c.decay;
        }
        self.level
    }
}

/// The part of a compressor that decides how much to turn down.
#[derive(Default)]
pub struct Squash {
    /// Decibels that it is taking away.
    pub down: f32,
}

impl Squash {
    pub fn tick(&mut self, level: f32, threshold: f32, ratio: f32, attack: f32, release: f32) -> f32 {
        let want = (to_db(level) - threshold).max(0.0) * (1.0 - 1.0 / ratio);
        self.down += (want - self.down) * if want > self.down { attack } else { release };
        10f32.powf(-self.down / 20.0)
    }
}

/// Second order filters from Robert Bristow-Johnson's formulas.
#[derive(Clone, Copy)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
}

#[derive(Clone, Copy, Default)]
pub struct BiquadState([f32; 2]);

impl Biquad {
    fn new(b: [f32; 3], a: [f32; 3]) -> Self {
        Biquad { b: b.map(|x| x / a[0]), a: [a[1] / a[0], a[2] / a[0]] }
    }

    pub fn highpass(freq: f32, q: f32, sr: f32) -> Self {
        let (sin, cos) = (TAU * freq / sr).sin_cos();
        let alpha = sin / (2.0 * q);
        Self::new([(1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    pub fn lowpass(freq: f32, q: f32, sr: f32) -> Self {
        let (sin, cos) = (TAU * (freq / sr).min(0.49)).sin_cos();
        let alpha = sin / (2.0 * q);
        Self::new([(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0], [1.0 + alpha, -2.0 * cos, 1.0 - alpha])
    }

    pub fn peak(freq: f32, q: f32, gain_db: f32, sr: f32) -> Self {
        let (sin, cos) = (TAU * freq / sr).sin_cos();
        let (alpha, a) = (sin / (2.0 * q), 10f32.powf(gain_db / 40.0));
        Self::new([1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a], [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a])
    }

    /// `side` is 1 for the low shelf and -1 for the high one.
    pub fn shelf(side: f32, freq: f32, gain_db: f32, sr: f32) -> Self {
        let (sin, cos) = (TAU * freq / sr).sin_cos();
        let cos = cos * side;
        let a = 10f32.powf(gain_db / 40.0);
        let r = 2.0 * a.sqrt() * sin / 2f32.sqrt();
        let (p, m) = (a + 1.0, a - 1.0);
        Self::new(
            [a * (p - m * cos + r), side * 2.0 * a * (m - p * cos), a * (p - m * cos - r)],
            [p + m * cos + r, side * -2.0 * (m + p * cos), p + m * cos - r],
        )
    }

    pub fn tick(&self, s: &mut BiquadState, x: f32) -> f32 {
        let y = self.b[0] * x + s.0[0];
        s.0[0] = self.b[1] * x - self.a[0] * y + s.0[1];
        s.0[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

pub struct Delay {
    data: Vec<f32>,
    at: usize,
}

impl Delay {
    pub fn new(max: usize) -> Self {
        Delay { data: vec![0.0; (max + 4).next_power_of_two()], at: 0 }
    }

    pub fn push(&mut self, x: f32) {
        self.at = (self.at + 1) & (self.data.len() - 1);
        self.data[self.at] = x;
    }

    pub fn clear(&mut self) {
        self.data.fill(0.0);
    }

    /// The same as `read` with a cubic, which keeps the highs: for loops that
    /// go through it many times. `delay` is at least 1.
    pub fn read_smooth(&self, delay: f32) -> f32 {
        let delay = delay.clamp(1.0, (self.data.len() - 4) as f32);
        let (whole, t) = (delay as usize, delay.fract());
        let mask = self.data.len() - 1;
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| self.data[self.at.wrapping_sub(whole + i).wrapping_add(1) & mask]);
        // Lagrange, between `b` and `c`
        let (u, v, w) = (t + 1.0, t - 1.0, t - 2.0);
        -a * t * v * w / 6.0 + b * u * v * w / 2.0 - c * u * t * w / 2.0 + d * u * t * v / 6.0
    }

    /// What was pushed `delay` samples ago; 0 is the last one.
    pub fn read(&self, delay: f32) -> f32 {
        let delay = delay.clamp(0.0, (self.data.len() - 2) as f32);
        let (whole, part) = (delay as usize, delay.fract());
        let mask = self.data.len() - 1;
        let a = self.data[self.at.wrapping_sub(whole) & mask];
        let b = self.data[self.at.wrapping_sub(whole + 1) & mask];
        a + (b - a) * part
    }
}

/// In place, for lengths that are a power of two.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        for k in 0..len / 2 {
            let (sin, cos) = (-TAU * k as f32 / len as f32).sin_cos();
            for i in (k..n).step_by(len) {
                let m = i + len / 2;
                let (x, y) = (re[m] * cos - im[m] * sin, re[m] * sin + im[m] * cos);
                (re[m], im[m]) = (re[i] - x, im[i] - y);
                re[i] += x;
                im[i] += y;
            }
        }
        len *= 2;
    }
}

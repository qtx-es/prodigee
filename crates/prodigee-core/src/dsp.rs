//! Small pieces that the modules share.

use crate::engine::{BLOCK, Frame};
use std::sync::LazyLock;
use std::f64::consts::{PI, TAU};

pub fn db(value: f64) -> f64 {
    if value <= -60.0 { 0.0 } else { 10f64.powf(value / 20.0) }
}

pub fn to_db(gain: f64) -> f64 {
    20.0 * gain.max(1e-6).log10()
}

/// The sine of an angle in turns, from -64 up: exact to 140 dB and several times
/// faster than the one of the library.
#[inline]
pub fn sine(turns: f64) -> f64 {
    let x = turns + 64.5;
    let x = x - x as i64 as f64 - 0.5;
    let x = if x > 0.25 { 0.5 - x } else if x < -0.25 { -0.5 - x } else { x } * TAU;
    let y = x * x;
    x * (1.0 - y / 6.0 * (1.0 - y / 20.0 * (1.0 - y / 42.0 * (1.0 - y / 72.0 * (1.0 - y / 110.0)))))
}

/// Coefficient of a one pole filter that covers 63% of the way in `seconds`.
pub fn pole(seconds: f64, sr: f64) -> f64 {
    1.0 - (-1.0 / (seconds.max(1e-5) * sr)).exp()
}

/// A gain that goes from its last value to the new one along a block.
#[derive(Default)]
pub struct Ramp(f64);

impl Ramp {
    /// Without a way until there.
    pub fn jump(&mut self, to: f64) {
        self.0 = to;
    }

    pub fn to(&mut self, target: f64, n: usize) -> impl Iterator<Item = f64> + use<> {
        let (from, step) = (self.0, (target - self.0) / n as f64);
        self.0 = target;
        (1..=n).map(move |i| from + step * i as f64)
    }
}

#[derive(Clone, Copy)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Noise(seed | 1)
    }
    pub fn tick(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as i32 as f64 / i32::MAX as f64
    }
}

fn blep(t: f64, dt: f64) -> f64 {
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
pub fn wave(shape: usize, phase: f64, dt: f64) -> f64 {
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
    a: f64,
    b: f64,
}

#[derive(Clone, Copy)]
pub struct SvfCoef {
    g: f64,
    k: f64,
    d: f64,
}

impl SvfCoef {
    /// `q` of 0.707 is flat.
    pub fn new(cutoff: f64, q: f64, sr: f64) -> Self {
        let g = (PI * (cutoff / sr).clamp(0.0001, 0.48)).tan();
        let k = 1.0 / q;
        SvfCoef { g, k, d: 1.0 / (1.0 + g * (g + k)) }
    }
}

impl Svf {
    /// Low, band and high pass.
    pub fn tick(&mut self, x: f64, c: &SvfCoef) -> (f64, f64, f64) {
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
    pub attack: f64,
    pub decay: f64,
    pub sustain: f64,
    pub release: f64,
}

impl AdsrCoef {
    pub fn new(a: f64, d: f64, s: f64, r: f64, sr: f64) -> Self {
        AdsrCoef { attack: 1.0 / (a * sr).max(1.0), decay: pole(d / 4.0, sr), sustain: s, release: pole(r / 4.0, sr) }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Adsr {
    pub level: f64,
    attacking: bool,
}

impl Adsr {
    /// It starts from where it was, so a repeated note does not click.
    pub fn trigger(&mut self) {
        self.attacking = true;
    }

    pub fn tick(&mut self, gate: bool, c: &AdsrCoef) -> f64 {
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

/// Without the floor of `db`, which is silence.
pub fn db_gain(x: f64) -> f64 {
    (x * 0.115_129_254_649_702_3).exp()
}

/// A round curve that gives nothing for nothing, with a slope of 1 there. The
/// more it leans, the more even harmonics.
pub fn bend(x: f64, lean: f64) -> f64 {
    let at = |x: f64| x / (1.0 + x * x).sqrt();
    (at(x + lean) - at(lean)) * (1.0 + lean * lean).powf(1.5)
}

/// The part of a compressor that decides how much to turn down.
#[derive(Default)]
pub struct Squash {
    /// Decibels that it is taking away.
    pub down: f64,
}

impl Squash {
    pub fn tick(&mut self, level: f64, threshold: f64, ratio: f64, attack: f64, release: f64) -> f64 {
        self.go((to_db(level) - threshold).max(0.0) * (1.0 - 1.0 / ratio), attack, release)
    }

    /// Decibels to take away, and the gain that does it.
    pub fn go(&mut self, want: f64, attack: f64, release: f64) -> f64 {
        self.down += (want - self.down) * if want > self.down { attack } else { release };
        10f64.powf(-self.down / 20.0)
    }
}

/// Second order filters whose response is that of the analog ones up to the end
/// of the spectrum, without the narrowing of the bilinear transform: the poles
/// of the analog filter, and the zeros that match its gain at three frequencies.
/// After Martin Vicanek, "Matched Second Order Digital Filters" (2016).
#[derive(Clone, Copy, PartialEq)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
}

#[derive(Clone, Copy, Default)]
pub struct BiquadState([f64; 2]);

impl Default for Biquad {
    /// It does nothing.
    fn default() -> Self {
        Biquad { b: [1.0, 0.0, 0.0], a: [0.0; 2] }
    }
}

/// An analog filter, with its frequencies relative to that of its poles.
pub struct Analog {
    pub b: [f64; 3],
    /// That of the middle one; the others are 1.
    pub a: f64,
}

impl Analog {
    /// Square of the gain.
    fn power(&self, w: f64) -> f64 {
        let part = |[a, b, c]: [f64; 3]| (c - a * w * w).powi(2) + (b * w).powi(2);
        part(self.b) / part([1.0, self.a, 1.0])
    }
}

impl Biquad {
    pub fn matched(freq: f64, sr: f64, analog: Analog) -> Self {
        let w = std::f64::consts::TAU * (freq / sr).clamp(1e-5, 0.497);
        let q = analog.a / 2.0;
        let turn = if q <= 1.0 { ((1.0 - q * q).sqrt() * w).cos() } else { ((q * q - 1.0).sqrt() * w).cosh() };
        let a = [-2.0 * (-q * w).exp() * turn, (-2.0 * q * w).exp()];
        // the square of the gain is a mix of these three curves
        let curves = |w: f64| {
            let p = (w / 2.0).sin().powi(2);
            [1.0 - p, p, 4.0 * p * (1.0 - p)]
        };
        let below = [(1.0 + a[0] + a[1]).powi(2), (1.0 - a[0] + a[1]).powi(2), -4.0 * a[1]];
        let wanted = |x: f64| curves(x).iter().zip(below).map(|(c, a)| c * a).sum::<f64>() * analog.power(x / w);
        // over it, there is no room to tell this frequency from the end
        let at = w.min(2.4);
        let p = curves(at);
        if analog.b[1] == 0.0 && analog.b[2] == 0.0 {
            // a high pass needs its two zeros at the bottom
            let k = (wanted(at) / (16.0 * p[1] * p[1])).sqrt();
            return Biquad { b: [k, -2.0 * k, k], a };
        }
        let (low, high) = (wanted(0.0), wanted(std::f64::consts::PI));
        let middle = (wanted(at) - low * p[0] - high * p[1]) / p[2];
        let side = (low.sqrt() + high.sqrt()) / 2.0;
        let b0 = (side + (side * side + middle).max(0.0).sqrt()) / 2.0;
        Biquad { b: [b0, (low.sqrt() - high.sqrt()) / 2.0, -middle / (4.0 * b0)], a }
    }

    pub fn highpass(freq: f64, q: f64, sr: f64) -> Self {
        Self::matched(freq, sr, Analog { b: [1.0, 0.0, 0.0], a: 1.0 / q })
    }

    pub fn lowpass(freq: f64, q: f64, sr: f64) -> Self {
        Self::matched(freq, sr, Analog { b: [0.0, 0.0, 1.0], a: 1.0 / q })
    }

    /// Only what is around `freq`, at 0 dB.
    pub fn band(freq: f64, q: f64, sr: f64) -> Self {
        let a = 1.0 / q;
        Self::matched(freq, sr, Analog { b: [0.0, a, 0.0], a })
    }

    /// The opposite.
    pub fn notch(freq: f64, q: f64, sr: f64) -> Self {
        Self::matched(freq, sr, Analog { b: [1.0, 0.0, 1.0], a: 1.0 / q })
    }

    /// The one that undoes it, and a gain. Boosts match much better than cuts, so
    /// cuts are boosts the other way around.
    pub fn inverse(self, gain: f64) -> Self {
        let [a, b, c] = self.b;
        Biquad { b: [gain / a, gain * self.a[0] / a, gain * self.a[1] / a], a: [b / a, c / a] }
    }

    pub fn peak(freq: f64, q: f64, gain_db: f64, sr: f64) -> Self {
        let (a, q) = (10f64.powf(gain_db.abs() / 40.0), q);
        let boost = Self::matched(freq, sr, Analog { b: [1.0, a / q, 1.0], a: 1.0 / (a * q) });
        if gain_db < 0.0 { boost.inverse(1.0) } else { boost }
    }

    /// `side` is 1 for the low shelf and -1 for the high one.
    pub fn shelf(side: f64, freq: f64, gain_db: f64, sr: f64) -> Self {
        Self::shelf_q(side, freq, std::f64::consts::FRAC_1_SQRT_2, gain_db, sr)
    }

    /// With more `q` it is steeper, and over 0.7 it goes past. Up to 1.4.
    pub fn shelf_q(side: f64, freq: f64, q: f64, gain_db: f64, sr: f64) -> Self {
        let a = 10f64.powf(gain_db.abs() / 40.0);
        let q = q.min(1.4);
        // the poles of a shelf are to a side of its middle
        let low = Self::matched(freq / a.sqrt(), sr, Analog { b: [1.0, a / q, a * a], a: 1.0 / q });
        let scaled = |k: f64| Biquad { b: low.b.map(|b| b * k), a: low.a };
        // a high shelf is a gain without its low shelf
        match (side > 0.0, gain_db >= 0.0) {
            (true, true) => low,
            (true, false) => low.inverse(1.0),
            (false, true) => low.inverse(a * a),
            (false, false) => scaled(1.0 / (a * a)),
        }
    }

    pub fn raw(b: [f64; 3], a: [f64; 2]) -> Self {
        Biquad { b, a }
    }

    pub fn poles(&self) -> [f64; 2] {
        self.a
    }

    pub fn times(self, k: f64) -> Self {
        Biquad { b: self.b.map(|b| b * k), a: self.a }
    }

    pub fn tick(&self, s: &mut BiquadState, x: f64) -> f64 {
        let x = x;
        let y = self.b[0] * x + s.0[0];
        s.0[0] = self.b[1] * x - self.a[0] * y + s.0[1];
        s.0[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// What it does to a frequency, as a complex number.
    pub fn turn(&self, freq: f64, sr: f64) -> [f64; 2] {
        let (sin, cos) = (std::f64::consts::TAU * freq / sr).sin_cos();
        let part = |[a, b, c]: [f64; 3]| [(a + c) * cos + b, (a - c) * sin];
        let ([a, b], [c, d]) = (part(self.b), part([1.0, self.a[0], self.a[1]]));
        let all = c * c + d * d;
        [(a * c + b * d) / all, (b * c - a * d) / all]
    }

    /// Gain at a frequency.
    pub fn gain(&self, freq: f64, sr: f64) -> f64 {
        let (sin, cos) = (std::f64::consts::TAU * freq / sr).sin_cos();
        let part = |[a, b, c]: [f64; 3]| ((a + c) * cos + b).powi(2) + ((a - c) * sin).powi(2);
        (part(self.b) / part([1.0, self.a[0], self.a[1]])).sqrt()
    }
}

/// Passes a block through a curve at four times the rate, so that the harmonics
/// that do not fit do not fold back. The filters are of linear phase: all that
/// it adds is `Quad::LATE` samples.
pub struct Quad {
    up: [Half<47>; 2],
    /// For the second step, which has more room.
    up2: [Half<11>; 2],
    down: [Half<47>; 2],
    down2: [Half<11>; 2],
    /// So that the delay is a whole number of samples.
    pad: [f64; 2],
}

pub type Fine = [[f64; BLOCK * 4]; 2];

/// Half of the band. `SIDE` samples at each side of the middle one, at the
/// higher rate; every other one is zero.
pub struct Half<const SIDE: usize> {
    taps: Vec<f64>,
    /// The last ones, twice.
    even: Vec<f64>,
    odd: Vec<f64>,
    at: usize,
}

impl<const SIDE: usize> Default for Half<SIDE> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const SIDE: usize> Half<SIDE> {
    pub fn new() -> Self {
        let n = SIDE + 1;
        let row: Vec<f64> = (0..n).map(|i| (2 * i) as f64 - SIDE as f64).map(|x| sinc(x, 0.25) * kaiser(x / (SIDE + 1) as f64, 9.6)).collect();
        let sum: f64 = row.iter().sum();
        Half { taps: row.iter().map(|x| x / sum).collect(), even: vec![0.0; 2 * n], odd: vec![0.0; 2 * n], at: 0 }
    }

    fn store(line: &mut [f64], at: usize, x: f64) {
        let n = line.len() / 2;
        line[at] = x;
        line[at + n] = x;
    }

    fn sum(&self, line: &[f64]) -> f64 {
        let n = SIDE + 1;
        line[self.at..self.at + n].iter().zip(&self.taps).map(|(x, k)| x * k).sum()
    }

    /// Two for each one.
    pub fn up(&mut self, x: f64) -> [f64; 2] {
        let n = SIDE + 1;
        Self::store(&mut self.even, self.at, x);
        self.at = (self.at + 1) % n;
        // the middle one passes as it is
        [self.sum(&self.even), self.even[self.at + n / 2]]
    }

    pub fn down(&mut self, [a, b]: [f64; 2]) -> f64 {
        let n = SIDE + 1;
        Self::store(&mut self.even, self.at, a);
        Self::store(&mut self.odd, self.at, b);
        self.at = (self.at + 1) % n;
        0.5 * (self.sum(&self.even) + self.odd[self.at + n / 2 - 1])
    }
}

impl Default for Quad {
    fn default() -> Self {
        Quad { up: [Half::new(), Half::new()], up2: [Half::new(), Half::new()], down: [Half::new(), Half::new()], down2: [Half::new(), Half::new()], pad: [0.0; 2] }
    }
}

impl Quad {
    pub const LATE: usize = 53;

    pub fn up(&mut self, l: &[f64; BLOCK], r: &[f64; BLOCK]) -> Fine {
        let mut fine = [[0.0; BLOCK * 4]; 2];
        for (c, x) in [l, r].into_iter().enumerate() {
            for (x, four) in x.iter().zip(fine[c].as_chunks_mut::<4>().0) {
                let [a, b] = self.up[c].up(*x);
                [[four[0], four[1]], [four[2], four[3]]] = [self.up2[c].up(a), self.up2[c].up(b)];
            }
        }
        fine
    }

    pub fn down(&mut self, fine: &Fine) -> [[f64; BLOCK]; 2] {
        let mut out = [[0.0; BLOCK]; 2];
        for c in 0..2 {
            for (y, four) in out[c].iter_mut().zip(fine[c].as_chunks::<4>().0) {
                let a = self.down2[c].down([four[0], four[1]]);
                let b = self.down2[c].down([four[2], four[3]]);
                *y = self.down[c].down([std::mem::replace(&mut self.pad[c], b), a]);
            }
        }
        out
    }
}

/// The sound as it came in, late to be mixed with what an effect made of it.
pub struct Dry {
    line: Vec<Frame>,
    at: usize,
}

impl Dry {
    pub fn new(late: usize) -> Self {
        Dry { line: vec![[0.0; 2]; late.max(1)], at: 0 }
    }

    pub fn tick(&mut self, l: f64, r: f64) -> Frame {
        let old = std::mem::replace(&mut self.line[self.at], [l, r]);
        self.at = (self.at + 1) % self.line.len();
        old
    }
}

#[derive(Clone)]
pub struct Delay {
    data: Vec<f64>,
    at: usize,
}

impl Delay {
    pub fn new(max: usize) -> Self {
        Delay { data: vec![0.0; (max + 4).next_power_of_two()], at: 0 }
    }

    pub fn push(&mut self, x: f64) {
        self.at = (self.at + 1) & (self.data.len() - 1);
        self.data[self.at] = x;
    }

    pub fn clear(&mut self) {
        self.data.fill(0.0);
    }

    /// The same as `read` with a cubic, which keeps the highs: for loops that
    /// go through it many times. `delay` is at least 1.
    pub fn read_smooth(&self, delay: f64) -> f64 {
        self.read_later(0, delay)
    }

    /// What `read_smooth` will give after `later` more are pushed, which are not
    /// needed yet: `delay` is longer than that.
    #[inline(always)]
    pub fn read_later(&self, later: usize, delay: f64) -> f64 {
        let delay = delay.clamp(1.0, (self.data.len() - 4) as f64);
        let (whole, t) = (delay as usize, delay.fract());
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| self.one((self.at + later).wrapping_sub(whole + i).wrapping_add(1)));
        // Lagrange, between `b` and `c`
        let (u, v, w) = (t + 1.0, t - 1.0, t - 2.0);
        -a * t * v * w / 6.0 + b * u * v * w / 2.0 - c * u * t * w / 2.0 + d * u * t * v / 6.0
    }

    /// What was pushed `delay` samples ago; 0 is the last one.
    pub fn read(&self, delay: f64) -> f64 {
        let delay = delay.clamp(0.0, (self.data.len() - 2) as f64);
        let (whole, part) = (delay as usize, delay.fract());
        let a = self.one(self.at.wrapping_sub(whole));
        let b = self.one(self.at.wrapping_sub(whole + 1));
        a + (b - a) * part
    }

    /// Adds to `out` what `read` gave while the last ones were pushed, as many as
    /// `out` has.
    pub fn add(&self, delay: f64, k: f64, out: &mut [f64]) {
        let n = out.len();
        let delay = delay.clamp(0.0, (self.data.len() - 2 - n) as f64);
        let (whole, part) = (delay as usize, delay.fract());
        let (new, old) = (k * (1.0 - part), k * part);
        let start = self.at.wrapping_sub(whole + n) & (self.data.len() - 1);
        if let Some(row) = self.data.get(start..=start + n) {
            for ((o, a), b) in out.iter_mut().zip(&row[1..]).zip(row) {
                *o += a * new + b * old;
            }
        } else {
            for (i, o) in out.iter_mut().enumerate() {
                *o += self.one(start + i + 1) * new + self.one(start + i) * old;
            }
        }
    }

    #[inline(always)]
    fn one(&self, place: usize) -> f64 {
        // SAFETY: it is made with a length that is a power of two, and it never
        // changes: with this mask no place falls outside.
        unsafe { *self.data.get_unchecked(place & (self.data.len() - 1)) }
    }
}

/// While it is there the numbers that are too small to be heard, those of a tail
/// that never ends, are 0: a processor takes a hundred times longer with them.
pub struct Quiet(#[allow(dead_code)] u64);

impl Quiet {
    #[inline]
    pub fn new() -> Quiet {
        #[cfg(target_arch = "x86_64")]
        {
            let mut old = 0u32;
            // SAFETY: it only changes how this thread rounds what is almost 0, and
            // what there was comes back at the end.
            unsafe {
                std::arch::asm!("stmxcsr [{}]", in(reg) &raw mut old, options(nostack, preserves_flags));
                let new = old | 0x8040;
                std::arch::asm!("ldmxcsr [{}]", in(reg) &raw const new, options(nostack, preserves_flags));
            }
            Quiet(old as u64)
        }
        #[cfg(target_arch = "aarch64")]
        {
            let old: u64;
            // SAFETY: the same.
            unsafe {
                std::arch::asm!("mrs {}, fpcr", out(reg) old, options(nomem, nostack, preserves_flags));
                std::arch::asm!("msr fpcr, {}", in(reg) old | 1 << 24, options(nomem, nostack, preserves_flags));
            }
            Quiet(old)
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        Quiet(0)
    }
}

impl Default for Quiet {
    fn default() -> Self {
        Quiet::new()
    }
}

impl Drop for Quiet {
    #[inline]
    fn drop(&mut self) {
        #[cfg(target_arch = "x86_64")]
        // SAFETY: it is what there was.
        unsafe {
            let old = self.0 as u32;
            std::arch::asm!("ldmxcsr [{}]", in(reg) &raw const old, options(nostack, preserves_flags));
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: it is what there was.
        unsafe {
            std::arch::asm!("msr fpcr, {}", in(reg) self.0, options(nomem, nostack, preserves_flags));
        }
    }
}

/// Bessel function of the window of Kaiser.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..40 {
        term *= (x / (2.0 * k as f64)).powi(2);
        sum += term;
    }
    sum
}

/// `at` goes from -1 to 1.
fn kaiser(at: f64, beta: f64) -> f64 {
    bessel(beta * (1.0 - at * at).max(0.0).sqrt()) / bessel(beta)
}

/// A low pass cut to a finite length: `cut` is a fraction of the sample rate.
fn sinc(at: f64, cut: f64) -> f64 {
    let x = 2.0 * std::f64::consts::PI * cut * at;
    if x.abs() < 1e-9 { 2.0 * cut } else { 2.0 * cut * x.sin() / x }
}

/// From a sample rate to another, with 90 dB of silence where there was nothing.
pub struct Resampler {
    ratio: f64,
    /// Where the next frame falls after the one in the middle.
    at: f64,
    half: usize,
    /// For each of the 512 places between two samples, and the next one.
    table: Vec<f64>,
    /// Twice the same, so that it can always be read in a row.
    last: Vec<Frame>,
    place: usize,
}

const PLACES: usize = 512;

impl Resampler {
    /// Frames that come in for each one that goes out.
    pub fn new(ratio: f64) -> Self {
        let half = (32.0 * ratio.max(1.0)).ceil() as usize;
        let cut = 0.5 * 0.955 / ratio.max(1.0);
        let taps = 2 * half;
        let mut table = Vec::with_capacity((PLACES + 1) * taps);
        for place in 0..=PLACES {
            let t = place as f64 / PLACES as f64;
            let row: Vec<f64> = (0..taps).map(|i| i as f64 - (half - 1) as f64 - t).map(|x| sinc(x, cut) * kaiser(x / half as f64, 9.0)).collect();
            let sum: f64 = row.iter().sum();
            table.extend(row.iter().map(|x| x / sum));
        }
        Resampler { ratio, at: 0.0, half, table, last: vec![[0.0; 2]; 2 * taps], place: 0 }
    }

    /// For a sound that is known whole: what comes out starts when it does.
    pub fn whole(ratio: f64) -> Self {
        let mut new = Self::new(ratio);
        new.at = new.late();
        new
    }

    /// Frames of the input that it needs to see after each one.
    pub fn late(&self) -> f64 {
        if self.ratio == 1.0 { 0.0 } else { self.half as f64 }
    }

    pub fn push(&mut self, frame: Frame, mut out: impl FnMut(Frame)) {
        if self.ratio == 1.0 {
            return out(frame);
        }
        let taps = 2 * self.half;
        self.last[self.place] = frame;
        self.last[self.place + taps] = frame;
        self.place = (self.place + 1) % taps;
        let last = &self.last[self.place..self.place + taps];
        while self.at < 1.0 {
            let x = self.at * PLACES as f64;
            let (row, t) = (x as usize * taps, x.fract());
            let (a, b) = (&self.table[row..row + taps], &self.table[row + taps..row + 2 * taps]);
            let mut sum = [0.0; 2];
            for ((frame, a), b) in last.iter().zip(a).zip(b) {
                let k = a + (b - a) * t;
                sum[0] += frame[0] * k;
                sum[1] += frame[1] * k;
            }
            out(sum);
            self.at += self.ratio;
        }
        self.at -= 1.0;
    }
}

/// The longest transform whose tables are kept.
const TURN: usize = 1 << 16;

/// Cosines and sines of a transform: from `h` on, the `h` ones for joining halves
/// of that length, one after another.
static TURNS: LazyLock<Box<[Vec<f64>; 2]>> = LazyLock::new(|| {
    let angle = |i: usize| {
        let half = 1usize << i.max(1).ilog2();
        -TAU * (i - half.min(i)) as f64 / (2 * half) as f64
    };
    Box::new([(0..TURN).map(|i| angle(i).cos()).collect(), (0..TURN).map(|i| angle(i).sin()).collect()])
});

/// So that the first transform does not have to make its tables: to be called
/// outside of the thread of the audio.
pub fn prepare_fft() {
    LazyLock::force(&TURNS);
}

/// In place, for lengths that are a power of two. Up to 65536 it asks for no memory.
pub fn fft(re: &mut [f64], im: &mut [f64]) {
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
    let [cos, sin] = &**TURNS;
    let mut half = 1;
    while half < n {
        let longer;
        let (cos, sin) = if 2 * half <= TURN {
            (&cos[half..2 * half], &sin[half..2 * half])
        } else {
            let (sin, cos): (Vec<f64>, Vec<f64>) = (0..half).map(|k| (-TAU * k as f64 / (2 * half) as f64).sin_cos()).unzip();
            longer = [cos, sin];
            (&longer[0][..], &longer[1][..])
        };
        for (re, im) in re.chunks_exact_mut(2 * half).zip(im.chunks_exact_mut(2 * half)) {
            let ((ar, br), (ai, bi)) = (re.split_at_mut(half), im.split_at_mut(half));
            for k in 0..half {
                let (x, y) = (br[k] * cos[k] - bi[k] * sin[k], br[k] * sin[k] + bi[k] * cos[k]);
                (br[k], bi[k]) = (ar[k] - x, ai[k] - y);
                ar[k] += x;
                ai[k] += y;
            }
        }
        half *= 2;
    }
}

/// First order antialiasing of a curve, by means of its integral: what it gives
/// is the mean of the curve between a sample and the last one.
#[derive(Default, Clone, Copy)]
pub struct Smooth {
    x: f64,
    whole: f64,
}

impl Smooth {
    pub fn tick(&mut self, x: f64, curve: impl Fn(f64) -> f64, integral: impl Fn(f64) -> f64) -> f64 {
        let (old, whole) = (self.x, integral(x));
        let y = if (x - old).abs() < 1e-4 { curve((x + old) * 0.5) } else { (whole - self.whole) / (x - old) };
        (self.x, self.whole) = (x, whole);
        y
    }
}

/// Takes away what does not move.
#[derive(Default, Clone, Copy)]
pub struct Still {
    x: f64,
    y: f64,
}

impl Still {
    /// It was always at `x`: what is born with a constant does not jump.
    pub fn rest(&mut self, x: f64) {
        (self.x, self.y) = (x, 0.0);
    }

    /// `k` is near 1: what stays of the last output.
    pub fn tick(&mut self, x: f64, k: f64) -> f64 {
        self.y = x - self.x + k * self.y;
        self.x = x;
        self.y
    }
}

/// The function of Langevin and its derivative, already made: they are asked for
/// more than a million times per second.
pub struct Langevin(Vec<[f64; 2]>);

impl Langevin {
    const TOP: f64 = 16.0;
    const STEPS: f64 = 256.0;

    /// The first time it has to be made: not in the thread of the audio.
    pub fn get() -> &'static Langevin {
        static TABLE: std::sync::OnceLock<Langevin> = std::sync::OnceLock::new();
        TABLE.get_or_init(|| {
            Langevin((0..=(Self::TOP * Self::STEPS) as usize + 1).map(|i| i as f64 / Self::STEPS).map(|q| {
                if q < 0.05 {
                    return [q / 3.0 - q * q * q / 45.0, 1.0 / 3.0 - q * q / 15.0];
                }
                let coth = 1.0 / q.tanh();
                [coth - 1.0 / q, 1.0 / (q * q) - coth * coth + 1.0]
            }).collect())
        })
    }

    fn at(&self, q: f64) -> (f64, f64) {
        let far = q.abs();
        if far >= Self::TOP {
            return ((1.0 - 1.0 / far).copysign(q), 1.0 / (q * q));
        }
        let (i, t) = ((far * Self::STEPS) as usize, (far * Self::STEPS).fract());
        let ([a, da], [b, db]) = (self.0[i], self.0[i + 1]);
        ((a + (b - a) * t).copysign(q), da + (db - da) * t)
    }
}

/// How a magnetic material answers to a field, with its memory: the model of
/// Jiles and Atherton, solved as in Chowdhury, "Real-time Physical Modelling for
/// Analog Tape Machines" (DAFx 2019). In units in which a small signal passes
/// as it is and the material is full at 1.
#[derive(Default, Clone, Copy)]
pub struct Magnet {
    m: f64,
    h: f64,
    dh: f64,
}

impl Magnet {
    /// `free`: from 0 to 1, how much of it goes back by itself. A tape with
    /// enough bias is near 1; without it, the signal has to drag the domains.
    pub fn tick(&mut self, h: f64, free: f64, table: &Langevin) -> f64 {
        const A: f64 = 1.0 / 3.0;
        const K: f64 = 0.35;
        const ALPHA: f64 = 1.6e-3;
        let slope = |m: f64, h: f64, dh: f64| {
            let q = (h + ALPHA * m) / A;
            let (l, dl) = table.at(q);
            let far = l - m;
            let drag = if (dh >= 0.0) == (far >= 0.0) { (1.0 - free) * far / ((1.0 - free) * K * dh.signum() - ALPHA * far) } else { 0.0 };
            let back = free / A * dl;
            (drag + back) / (1.0 - ALPHA * back) * dh
        };
        let dh = h - self.h;
        let half = self.h + 0.5 * dh;
        let a = slope(self.m, self.h, dh);
        let b = slope(self.m + 0.5 * a, half, dh);
        let c = slope(self.m + 0.5 * b, half, dh);
        let d = slope(self.m + c, h, dh);
        self.m = (self.m + (a + 2.0 * b + 2.0 * c + d) / 6.0).clamp(-1.2, 1.2);
        (self.h, self.dh) = (h, dh);
        self.m
    }
}

/// How high the sound gets between the samples, as in ITU BS.1770 but with
/// longer filters. It is `TruePeak::LATE` samples late.
#[derive(Clone)]
pub struct TruePeak {
    taps: [[f64; 24]; 3],
    last: [f64; 48],
    at: usize,
    /// The two before, at the higher rate.
    a: f64,
    b: f64,
}

impl Default for TruePeak {
    fn default() -> Self {
        let taps = [0.25, 0.5, 0.75].map(|t| {
            let row: [f64; 24] = std::array::from_fn(|i| i as f64 - 11.0 - t).map(|x| sinc(x, 0.5) * kaiser(x / 12.0, 6.0));
            let sum: f64 = row.iter().sum();
            row.map(|x| (x / sum) as f64)
        });
        TruePeak { taps, last: [0.0; 48], at: 0, a: 0.0, b: 0.0 }
    }
}

impl TruePeak {
    pub const LATE: usize = 13;

    pub fn tick(&mut self, x: f64) -> f64 {
        self.last[self.at] = x;
        self.last[self.at + 24] = x;
        self.at = (self.at + 1) % 24;
        let last = &self.last[self.at..self.at + 24];
        let between = self.taps.each_ref().map(|t| t.iter().zip(last).map(|(k, x)| k * x).sum::<f64>());
        let mut most = 0f64;
        for c in [last[11], between[0], between[1], between[2]] {
            let (a, b) = (self.a, self.b);
            // the top of the parabola through three of them
            let bend = a - 2.0 * b + c;
            let top = if (b - a) * (b - c) > 0.0 && bend.abs() > 1e-9 { b - (a - c) * (a - c) / (8.0 * bend) } else { b };
            most = most.max(top.abs()).max(c.abs());
            (self.a, self.b) = (b, c);
        }
        most
    }
}

/// A limiter that sees what comes, also between samples: its gain gets where it
/// has to before the peak does, and nothing goes over the ceiling.
pub struct Limiter {
    peaks: [TruePeak; 2],
    line: Dry,
    hold: Hold,
    /// The gain of the last sample.
    pub now_gain: f64,
}

/// What a limiter does with the peaks: its gain, `AHEAD - 1` samples after.
pub struct Hold {
    /// The lowest gain of the last ones: each with when it leaves.
    low: [(f64, u32); Self::AHEAD],
    first: usize,
    count: usize,
    now: u32,
    gain: f64,
    /// What it has been doing for a while, from which it comes back slowly.
    deep: f64,
    boxes: [(usize, f64); 2],
    old: [[f64; 33]; 2],
}

impl Default for Limiter {
    fn default() -> Self {
        Limiter { peaks: Default::default(), line: Dry::new(Self::LATE), hold: Hold::default(), now_gain: 1.0 }
    }
}

impl Default for Hold {
    fn default() -> Self {
        Hold {
            low: [(1.0, 0); Self::AHEAD],
            first: 0,
            count: 0,
            now: 0,
            gain: 1.0,
            deep: 1.0,
            boxes: [(0, 33.0), (0, 32.0)],
            old: [[1.0; 33]; 2],
        }
    }
}

impl Limiter {
    pub const LATE: usize = TruePeak::LATE + Hold::AHEAD - 1;

    /// `fast` and `slow` are the poles of its two releases.
    pub fn tick(&mut self, [l, r]: Frame, ceiling: f64, fast: f64, slow: f64) -> Frame {
        let peak = self.peaks[0].tick(l).max(self.peaks[1].tick(r));
        let gain = self.hold.tick(peak, ceiling, fast, slow);
        self.now_gain = gain;
        self.line.tick(l, r).map(|y| (y * gain).clamp(-ceiling, ceiling))
    }
}

impl Hold {
    const AHEAD: usize = 64;

    pub fn tick(&mut self, peak: f64, ceiling: f64, fast: f64, slow: f64) -> f64 {
        // what the filters of the peaks do not see of the last octave
        let safe = ceiling * 0.976;
        let need = safe / peak.max(safe);
        self.now = self.now.wrapping_add(1);
        // the smallest of a window: those that can no longer be it are dropped
        while self.count > 0 && self.low[(self.first + self.count - 1) % Self::AHEAD].0 >= need {
            self.count -= 1;
        }
        if self.count > 0 && self.now.wrapping_sub(self.low[self.first].1) >= Self::AHEAD as u32 {
            self.first = (self.first + 1) % Self::AHEAD;
            self.count -= 1;
        }
        self.low[(self.first + self.count) % Self::AHEAD] = (need, self.now);
        self.count += 1;
        let low = self.low[self.first].0;
        self.deep += (low - self.deep) * slow;
        // a short peak comes back at once; after a long one, little by little
        let back = self.gain + (self.deep.max(self.gain).max(0.0) - self.gain) * fast + (1.0 - self.gain) * slow;
        self.gain = back.min(low);
        // two means in a row that last as long as the window: no corners
        let mut x = self.gain;
        for (((at, sum), old), n) in self.boxes.iter_mut().zip(&mut self.old).zip([33usize, 32]) {
            *sum += x - old[*at];
            old[*at] = x;
            *at = (*at + 1) % n;
            x = *sum / n as f64;
        }
        x
    }
}

/// Passes the two sides through long filters. It does it in parts of a block, so
/// that it adds no delay to that of the filters.
pub struct Convolver {
    /// The last blocks that came in, already transformed, the two together.
    past: Vec<[f64; 4 * BLOCK]>,
    at: usize,
    last: [[f64; BLOCK]; 2],
    now: Vec<Part>,
    next: Vec<Part>,
    /// How many parts the filters have.
    parts: usize,
    /// Something goes from a side to the other, in each of them.
    crossed: [bool; 2],
    pub ready: bool,
    /// The next one is whole, and in the following block it takes over.
    turn: bool,
}

/// A piece of the filters, transformed: real and imaginary parts of left to left,
/// right to right, right to left and left to right.
type Part = [[f64; BLOCK + 1]; 8];

impl Convolver {
    pub fn new(most: usize) -> Self {
        let parts = most / BLOCK;
        let room = || vec![[[0.0; BLOCK + 1]; 8]; parts];
        Convolver { past: vec![[0.0; 4 * BLOCK]; parts], at: 0, last: [[0.0; BLOCK]; 2], now: room(), next: room(), parts, crossed: [false; 2], ready: false, turn: false }
    }

    /// Starts again, with filters of another length.
    pub fn clear(&mut self, parts: usize) {
        self.parts = parts;
        self.past[..parts].fill([0.0; 4 * BLOCK]);
        self.last = [[0.0; BLOCK]; 2];
        (self.at, self.ready, self.turn) = (0, false, false);
    }

    /// Leaves a part of the next filters.
    pub fn load(&mut self, part: usize, taps: &[[f64; BLOCK]; 4], crossed: bool) {
        const N: usize = 2 * BLOCK;
        self.crossed[1] = crossed;
        for pair in 0..1 + crossed as usize {
            let (mut re, mut im) = ([0.0; N], [0.0; N]);
            re[..BLOCK].copy_from_slice(&taps[pair * 2]);
            im[..BLOCK].copy_from_slice(&taps[pair * 2 + 1]);
            fft(&mut re, &mut im);
            for k in 0..=BLOCK {
                // two real signals in one transform come apart by their symmetry
                let m = (N - k) % N;
                let row = [(re[k] + re[m]) * 0.5, (im[k] - im[m]) * 0.5, (im[k] + im[m]) * 0.5, (re[m] - re[k]) * 0.5];
                for (to, x) in self.next[part][pair * 4..].iter_mut().zip(row) {
                    to[k] = x;
                }
            }
        }
    }

    /// The parts that were loaded are all of them.
    pub fn change(&mut self) {
        if self.ready {
            self.turn = true;
        } else {
            self.swap();
            self.ready = true;
        }
    }

    fn swap(&mut self) {
        std::mem::swap(&mut self.now, &mut self.next);
        self.crossed.swap(0, 1);
    }

    fn run(&self, filter: &[Part], crossed: bool) -> [[f64; BLOCK]; 2] {
        const N: usize = 2 * BLOCK;
        let mut sum = [[0.0; BLOCK + 1]; 4];
        for (i, h) in filter[..self.parts].iter().enumerate() {
            let x = &self.past[(self.at + self.parts - i) % self.parts];
            for way in 0..2 + 2 * crossed as usize {
                // the last two take the other side
                let (to, from) = (way % 2, if way < 2 { way } else { 3 - way });
                let (xr, xi) = (&x[from * N..][..BLOCK], &x[from * N + BLOCK..][..BLOCK]);
                let (hr, hi) = (&h[way * 2], &h[way * 2 + 1]);
                for k in 0..BLOCK {
                    sum[to * 2][k] += xr[k] * hr[k] - xi[k] * hi[k];
                    sum[to * 2 + 1][k] += xr[k] * hi[k] + xi[k] * hr[k];
                }
                // the last one, which is real, is kept in the place of the imaginary
                // part of the first
                sum[to * 2][BLOCK] += xi[0] * hr[BLOCK];
            }
        }
        (sum[1][0], sum[3][0]) = (0.0, 0.0);
        // back, conjugated, the two together again
        let (mut re, mut im) = ([0.0; N], [0.0; N]);
        for k in 0..=BLOCK {
            let [ar, ai, br, bi] = [sum[0][k], sum[1][k], sum[2][k], sum[3][k]];
            (re[k], im[k]) = (ar - bi, -(ai + br));
            if k > 0 && k < BLOCK {
                (re[N - k], im[N - k]) = (ar + bi, ai - br);
            }
        }
        fft(&mut re, &mut im);
        let k = 1.0 / N as f64;
        [std::array::from_fn(|i| re[BLOCK + i] * k), std::array::from_fn(|i| -im[BLOCK + i] * k)]
    }

    pub fn tick(&mut self, x: &mut [[f64; BLOCK]; 2]) {
        const N: usize = 2 * BLOCK;
        let (mut re, mut im) = ([0.0; N], [0.0; N]);
        for (whole, (last, x)) in [&mut re, &mut im].into_iter().zip(self.last.iter_mut().zip(x.iter())) {
            whole[..BLOCK].copy_from_slice(last);
            whole[BLOCK..].copy_from_slice(x);
            *last = *x;
        }
        fft(&mut re, &mut im);
        self.at = (self.at + 1) % self.parts;
        let to = &mut self.past[self.at];
        for k in 0..BLOCK {
            let m = (N - k) % N;
            to[k] = (re[k] + re[m]) * 0.5;
            to[BLOCK + k] = (im[k] - im[m]) * 0.5;
            to[N + k] = (im[k] + im[m]) * 0.5;
            to[N + BLOCK + k] = (re[m] - re[k]) * 0.5;
        }
        (to[BLOCK], to[N + BLOCK]) = (re[BLOCK], im[BLOCK]);
        let old = self.run(&self.now, self.crossed[0]);
        if std::mem::take(&mut self.turn) {
            let new = self.run(&self.next, self.crossed[1]);
            for c in 0..2 {
                for i in 0..BLOCK {
                    x[c][i] = old[c][i] + (new[c][i] - old[c][i]) * (i + 1) as f64 / BLOCK as f64;
                }
            }
            self.swap();
        } else {
            *x = old;
        }
    }
}

/// The loudness of ITU BS.1770 and EBU R128 while it sounds, in LUFS.
pub struct Loudness {
    weight: [Biquad; 2],
    states: [[BiquadState; 2]; 2],
    sum: f64,
    count: usize,
    /// Power of the last 3 seconds, in parts of a tenth.
    parts: [f64; 30],
    at: usize,
    full: usize,
    /// How many windows had each loudness, in tenths from -70, and their power.
    seen: Vec<(u32, f64)>,
    pub momentary: f64,
    pub short: f64,
    pub whole: f64,
}

impl Loudness {
    pub fn new(sr: f64) -> Self {
        let weight = [Biquad::shelf(-1.0, 1500.0, 4.0, sr), Biquad::highpass(38.0, 0.5, sr)];
        Loudness { weight, states: Default::default(), sum: 0.0, count: 0, parts: [0.0; 30], at: 0, full: 0, seen: vec![(0, 0.0); 900], momentary: -70.0, short: -70.0, whole: -70.0 }
    }

    /// What it measured from the start is forgotten.
    pub fn reset(&mut self) {
        self.seen.fill((0, 0.0));
        (self.whole, self.full) = (-70.0, 0);
    }

    pub fn tick(&mut self, frame: Frame, sr: f64) {
        for (x, s) in frame.into_iter().zip(&mut self.states) {
            let bright = self.weight[0].tick(&mut s[0], x);
            let y = self.weight[1].tick(&mut s[1], bright);
            self.sum += y * y;
        }
        self.count += 1;
        if self.count < (0.1 * sr) as usize {
            return;
        }
        let lufs = |power: f64| (-0.691 + 10.0 * power.max(1e-12).log10()).max(-70.0);
        self.parts[self.at] = self.sum / self.count as f64;
        (self.sum, self.count) = (0.0, 0);
        let mean = |n: usize| (0..n).map(|i| self.parts[(self.at + 30 - i) % 30]).sum::<f64>() / n as f64;
        let power = mean(4);
        (self.momentary, self.short) = (lufs(power), lufs(mean(30)));
        self.at = (self.at + 1) % 30;
        self.full += 1;
        if self.full >= 4 && self.momentary > -70.0 {
            let slot = &mut self.seen[(((self.momentary + 70.0) * 10.0) as usize).min(899)];
            *slot = (slot.0 + 1, slot.1 + power);
        }
        let over = |from: usize| {
            let (n, power) = self.seen[from..].iter().fold((0, 0.0), |(n, p), s| (n + s.0, p + s.1));
            if n == 0 { 0.0 } else { power / n as f64 }
        };
        // the gate is 10 LU under the mean of what is not silence
        let gate = (lufs(over(0)) - 10.0 + 70.0).max(0.0) * 10.0;
        self.whole = lufs(over(gate as usize));
    }
}

/// Three bands that, added, give the same with only its phase turned.
#[derive(Default)]
pub struct Split {
    /// For each side: two for the lows, two for the rest, two and two for the mids
    /// and the highs, and one that turns the lows as the other crossover does.
    states: [[Svf; 9]; 2],
}

impl Split {
    /// Where it is cut, for `tick`.
    pub fn at(low: f64, high: f64, sr: f64) -> [SvfCoef; 2] {
        [low, high].map(|f| SvfCoef::new(f, std::f64::consts::FRAC_1_SQRT_2, sr))
    }

    /// For each band, its two sides.
    pub fn tick(&mut self, x: Frame, [a, b]: &[SvfCoef; 2]) -> [Frame; 3] {
        let mut parts = [[0.0; 2]; 3];
        for (c, x) in x.into_iter().enumerate() {
            let s = &mut self.states[c];
            // two in a row on each side: added, they only turn the phase
            let first = s[0].tick(x, a).0;
            let low = s[1].tick(first, a).0;
            let first = s[2].tick(x, a).2;
            let rest = s[3].tick(first, a).2;
            let first = s[4].tick(rest, b).0;
            parts[1][c] = s[5].tick(first, b).0;
            let first = s[6].tick(rest, b).2;
            parts[2][c] = s[7].tick(first, b).2;
            let (lo, band, hi) = s[8].tick(low, b);
            parts[0][c] = lo - band * std::f64::consts::SQRT_2 + hi;
        }
        parts
    }
}

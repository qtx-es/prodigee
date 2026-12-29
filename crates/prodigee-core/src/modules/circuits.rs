//! What the analog synths are made of: oscillators whose steps are rounded to a
//! fraction of a sample, also when another one makes them start again, and
//! filters whose loop has no delay and whose stages saturate one by one.

use crate::dsp::{Delay, Noise, Svf, SvfCoef};
use std::f64::consts::{PI, TAU};

pub const SHAPES: &[&str] = &["triangle", "saw", "pulse", "saw and pulse", "sine", "swarm"];

#[derive(Clone, Copy, Default)]
pub struct Osc {
    phase: f64,
    /// It comes out one sample late: a step changes also the one before it.
    held: f64,
}

fn plain(shape: usize, p: f64, width: f64) -> f64 {
    match shape {
        0 => 1.0 - 4.0 * (p - 0.5).abs(),
        1 => 2.0 * p - 1.0,
        // the wider, the higher it would stand
        2 => (if p < width { 1.0 } else { -1.0 }) - (2.0 * width - 1.0),
        3 => 0.5 * (2.0 * p - 1.0 + if p < width { 1.0 } else { -1.0 } - (2.0 * width - 1.0)),
        _ => (p * TAU).sin(),
    }
}

/// How much it jumps when it starts again, and in the middle.
const JUMPS: [(f64, f64); 5] = [(0.0, 0.0), (-2.0, 0.0), (2.0, -2.0), (0.0, -1.0), (0.0, 0.0)];

impl Osc {
    pub fn at(phase: f64) -> Self {
        Osc { phase, held: 0.0 }
    }

    /// `again`: the part of a sample that went by since another one made it start
    /// again. Returns also when this one turned.
    pub fn tick(&mut self, shape: usize, dt: f64, width: f64, again: Option<f64>) -> (f64, Option<f64>) {
        let (mut now, mut before) = (0.0, 0.0);
        let mut step = |t: f64, high: f64| {
            now -= 0.5 * (1.0 - t) * (1.0 - t) * high;
            before += 0.5 * t * t * high;
        };
        let old = self.phase;
        let mut turned = None;
        if let Some(t) = again {
            let at = (old + dt * (1.0 - t)).fract();
            self.phase = t * dt;
            step(t, plain(shape, self.phase, width) - plain(shape, at, width));
        } else {
            self.phase = old + dt;
            if self.phase >= 1.0 {
                self.phase = (self.phase - 1.0).min(0.999_999);
                turned = Some((self.phase / dt).clamp(0.0, 1.0));
                step((self.phase / dt).clamp(0.0, 1.0), JUMPS[shape].0);
            } else if old < width && self.phase >= width {
                step(((self.phase - width) / dt).clamp(0.0, 1.0), JUMPS[shape].1);
            }
        }
        let y = self.held + before;
        self.held = plain(shape, self.phase, width) + now;
        (y, turned)
    }
}

/// Up to nine saws, each one somewhere near the note, that go to each side.
#[derive(Clone, Copy)]
pub struct Swarm(pub [f64; 9]);

impl Swarm {
    /// Each one starts where it wants, or all at once if they are to hit.
    pub fn start(noise: &mut Noise, together: bool) -> Self {
        Swarm(std::array::from_fn(|_| if together { 0.0 } else { noise.tick() * 0.5 + 0.5 }))
    }

    /// How far each of `n` is, not all at the same distance: they would beat.
    pub fn spots(n: usize) -> [f64; 9] {
        const UNEVEN: [f64; 9] = [0.0, 0.11, -0.13, 0.05, -0.07, 0.09, -0.03, 0.12, -0.1];
        std::array::from_fn(|i| if n < 2 { 0.0 } else { (i as f64 / (n - 1) as f64 * 2.0 - 1.0) * (1.0 + UNEVEN[i]) })
    }

    pub fn tick(&mut self, n: usize, shape: usize, steps: &[f64; 9], pans: &[[f64; 2]; 9], width: f64) -> [f64; 2] {
        let mut y = [0.0; 2];
        for i in 0..n {
            let dt = steps[i];
            self.0[i] += dt;
            if self.0[i] >= 1.0 {
                self.0[i] -= 1.0;
            }
            let x = match shape {
                2 => {
                    let half = if self.0[i] + 1.0 - width >= 1.0 { self.0[i] - width } else { self.0[i] + 1.0 - width };
                    0.5 * (crate::dsp::wave(0, self.0[i], dt) - crate::dsp::wave(0, half, dt))
                }
                1 | 3 | 5 => crate::dsp::wave(0, self.0[i], dt),
                0 => plain(0, self.0[i], 0.5),
                _ => crate::dsp::sine(self.0[i]),
            };
            y[0] += x * pans[i][0];
            y[1] += x * pans[i][1];
        }
        y
    }
}

pub const SIEVES: &[&str] = &["off", "ladder 24", "ladder 12", "cascade low 24", "cascade low 12", "bite low", "bite high", "low 12", "low 24", "band", "high", "notch", "comb", "vowel"];

#[derive(Clone, Copy)]
pub struct SieveCoef {
    kind: usize,
    f: f64,
    back: f64,
    drive: f64,
    undo: f64,
    svf: SvfCoef,
    flat: SvfCoef,
    q: f64,
    delay: f64,
    mouth: [SvfCoef; 3],
    loud: [f64; 3],
}

/// The three hills of the vowels, and how high they are.
const VOWELS: [[[f64; 2]; 3]; 5] = [
    [[325.0, 1.0], [700.0, 0.35], [2530.0, 0.05]],
    [[450.0, 1.0], [800.0, 0.5], [2830.0, 0.1]],
    [[800.0, 1.0], [1150.0, 0.6], [2900.0, 0.2]],
    [[400.0, 1.0], [1700.0, 0.35], [2600.0, 0.3]],
    [[270.0, 1.0], [2140.0, 0.25], [2950.0, 0.25]],
];

impl SieveCoef {
    /// `reso` from 0 to 1, where most of them sing by themselves; `drive` is a gain.
    pub fn new(kind: usize, cutoff: f64, reso: f64, drive: f64, sr: f64) -> Self {
        let cutoff = cutoff.clamp(18.0, (sr * 0.42).min(20000.0));
        let reso = reso.clamp(0.0, 1.0);
        let q = 0.6 * 40f64.powf(reso);
        let f = (PI * cutoff / sr).tan();
        let svf = SvfCoef::new(cutoff, q, sr);
        let (mut mouth, mut loud) = ([svf; 3], [0.0; 3]);
        if kind == 13 {
            let at = ((cutoff / 120.0).log(60.0).clamp(0.0, 0.9999)) * 4.0;
            let (i, t) = (at as usize, at.fract());
            for k in 0..3 {
                let [a, b] = [VOWELS[i][k], VOWELS[i + 1][k]];
                mouth[k] = SvfCoef::new(a[0] * (b[0] / a[0]).powf(t), 5.0 + 9.0 * reso, sr);
                loud[k] = (a[1] + (b[1] - a[1]) * t) * 1.4;
            }
        }
        SieveCoef { kind, f, back: reso, drive, undo: drive.max(1.0).powf(-0.55), svf, flat: SvfCoef::new(cutoff, 0.6, sr), q, delay: sr / cutoff - 1.0, mouth, loud }
    }
}

/// How much a sound of 1 fills a circuit.
const ROOM: f64 = 0.5;

pub struct Sieve {
    s: [f64; 4],
    last: [f64; 5],
    svf: [Svf; 3],
    /// Only for the comb: it is not made while a note sounds.
    comb: Delay,
}

/// How much less than a straight line it gives: `tanh(x) / x`.
fn less(x: f64) -> f64 {
    let a = x * x;
    // both meet there: a step would sound
    if a > 13.33 { 1.0 / a.sqrt() } else { ((a + 105.0) * a + 945.0) / ((15.0 * a + 420.0) * a + 945.0) }
}

pub fn soft(x: f64) -> f64 {
    x * less(x)
}

impl Sieve {
    pub fn new(sr: f64) -> Self {
        Sieve { s: [0.0; 4], last: [0.0; 5], svf: Default::default(), comb: Delay::new((sr / 18.0) as usize) }
    }

    pub fn clear(&mut self) {
        (self.s, self.last, self.svf) = ([0.0; 4], [0.0; 5], Default::default());
        self.comb.clear();
    }

    pub fn tick(&mut self, x: f64, c: &SieveCoef) -> f64 {
        let x = x * c.drive;
        let y = match c.kind {
            0 => return if c.drive > 1.01 { soft(x) * c.undo } else { x },
            1 | 2 => {
                // four pairs of transistors, one over another. What each one lets pass
                // depends on how much goes through it: that is taken from the sample
                // before, and with that the whole loop is solved at once
                let r = c.back * 4.4;
                // a usual sound only touches the edge: the drive is for more
                let x = x * ROOM * (1.0 + 0.35 * r);
                let s = &mut self.s;
                let t0 = less(0.5 * (x + self.last[0]) - r * s[3]);
                let [t1, t2, t3, t4] = s.map(less);
                let f = c.f;
                let (g0, g1, g2, g3) = (1.0 / (1.0 + f * t1), 1.0 / (1.0 + f * t2), 1.0 / (1.0 + f * t3), 1.0 / (1.0 + f * t4));
                let f3 = f * t3 * g3;
                let f2 = f * t2 * g2 * f3;
                let f1 = f * t1 * g1 * f2;
                let f0 = f * t0 * g0 * f1;
                let y3 = (g3 * s[3] + f3 * g2 * s[2] + f2 * g1 * s[1] + f1 * g0 * s[0] + f0 * x) / (1.0 + r * f0);
                let xx = t0 * (x - r * y3);
                let y0 = t1 * g0 * (s[0] + f * xx);
                let y1 = t2 * g1 * (s[1] + f * y0);
                let y2 = t3 * g2 * (s[2] + f * y1);
                s[0] += 2.0 * f * (xx - y0);
                s[1] += 2.0 * f * (y0 - y1);
                s[2] += 2.0 * f * (y1 - y2);
                s[3] += 2.0 * f * (y2 - t4 * y3);
                self.last[0] = x;
                (if c.kind == 1 { y3 } else { y1 }) / ROOM
            }
            3 | 4 => {
                // amplifiers that charge a capacitor: each one gives in when what
                // comes in is far from what it has. The loop closes with two diodes
                let k = c.back * 4.3;
                let l = self.last;
                let g: [f64; 4] = std::array::from_fn(|i| {
                    let f = c.f * less((l[i] - l[i + 1]) * 0.8);
                    f / (1.0 + f)
                });
                let s = &mut self.s;
                let rest: [f64; 4] = std::array::from_fn(|i| s[i] * (1.0 - g[i]));
                let held = ((rest[0] * g[1] + rest[1]) * g[2] + rest[2]) * g[3] + rest[3];
                let k = k * less(l[4] * 0.9);
                let input = x * ROOM * (1.0 + 0.45 * k);
                let u = (input - k * held) / (1.0 + k * g[0] * g[1] * g[2] * g[3]);
                let mut y = u;
                self.last[0] = u;
                for i in 0..4 {
                    y = g[i] * y + rest[i];
                    s[i] = 2.0 * y - s[i];
                    self.last[i + 1] = y;
                }
                (if c.kind == 3 { y } else { self.last[2] }) / ROOM
            }
            5 | 6 => {
                // two poles with diodes in their loop: they shout before they sing
                let high = c.kind == 6;
                let k = 2.0 * (1.0 - 1.12 * c.back * less(self.last[1] * 1.6)) + 0.35 * (self.last[1] * self.last[1]).min(4.0);
                let g = c.f;
                let x = soft(x * 0.8) * 1.25;
                let d = 1.0 / (1.0 + g * (g + k));
                let h = (x - (g + k) * self.s[0] - self.s[1]) * d;
                let b = g * h + self.s[0];
                self.s[0] = g * h + b;
                let low = g * b + self.s[1];
                self.s[1] = g * b + low;
                self.last[1] = b;
                soft((if high { h } else { low }) * 0.55) * 1.82
            }
            7 => self.svf[0].tick(x, &c.svf).0,
            8 => {
                let y = self.svf[0].tick(x, &c.flat).0;
                self.svf[1].tick(y, &c.svf).0
            }
            9 => self.svf[0].tick(x, &c.svf).1 / c.q.max(1.0).powf(0.7),
            10 => self.svf[0].tick(x, &c.svf).2,
            11 => {
                let (low, _, high) = self.svf[0].tick(x, &c.svf);
                low + high
            }
            12 => {
                let back = self.comb.read_smooth(c.delay.max(1.0));
                self.s[0] += (back - self.s[0]) * 0.55;
                let y = soft((x + self.s[0] * c.back * 0.985) * 0.5) * 2.0;
                self.comb.push(y);
                y * (1.0 - 0.5 * c.back)
            }
            _ => c.mouth.iter().zip(&c.loud).zip(&mut self.svf).map(|((mouth, loud), svf)| svf.tick(x, mouth).1 * loud * 0.35).sum(),
        };
        soft(y * 0.4) * 2.5 * c.undo
    }
}

pub const ENVELOPES: &[&str] = &["analog", "snappy", "digital"];

/// How fast each part of an envelope goes, and its curve.
#[derive(Clone, Copy)]
pub struct EnvCoef {
    kind: usize,
    up: f64,
    down: f64,
    hold: f64,
    end: f64,
}

impl EnvCoef {
    /// `p` starts at the attack; `sr` is how many times in a second it is asked.
    pub fn new(kind: usize, p: &[f64], faster: f64, sr: f64) -> Self {
        let line = |s: f64| 1.0 / (s * faster * sr).max(1.0);
        let curve = |s: f64| 1.0 - (-4.0 / (s * faster * sr).max(1.0)).exp();
        match kind {
            // it charges towards somewhere over the end, and gets there on time
            0 => EnvCoef { kind, up: 1.0 - (-1.466 / (p[0] * faster * sr).max(1.0)).exp(), down: curve(p[1]), hold: p[2], end: curve(p[3]) },
            1 => EnvCoef { kind, up: line(p[0]), down: curve(p[1]), hold: p[2], end: curve(p[3]) },
            _ => EnvCoef { kind, up: line(p[0]), down: line(p[1]), hold: p[2], end: line(p[3]) },
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Env {
    pub level: f64,
    rising: bool,
}

impl Env {
    pub fn trigger(&mut self) {
        self.rising = true;
    }

    pub fn tick(&mut self, gate: bool, c: &EnvCoef) -> f64 {
        if !gate {
            self.rising = false;
            self.level = if c.kind == 2 { (self.level - c.end).max(0.0) } else { self.level * (1.0 - c.end) };
        } else if self.rising {
            self.level += if c.kind == 0 { (1.3 - self.level) * c.up } else { c.up };
            if self.level >= 1.0 {
                (self.level, self.rising) = (1.0, false);
            }
        } else if c.kind == 2 {
            self.level = if self.level > c.hold { (self.level - c.down).max(c.hold) } else { (self.level + c.down).min(c.hold) };
        } else {
            self.level += (c.hold - self.level) * c.down;
        }
        self.level
    }
}

/// Two gains whose power is always the same. From -1 to 1.
pub fn pan(at: f64) -> [f64; 2] {
    let turn = (at.clamp(-1.0, 1.0) + 1.0) * TAU / 8.0;
    [turn.cos() * std::f64::consts::SQRT_2, turn.sin() * std::f64::consts::SQRT_2]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 96000.0;

    fn level(kind: usize, cutoff: f64, reso: f64, freq: f64, loud: f64) -> f64 {
        let (mut f, c) = (Sieve::new(SR), SieveCoef::new(kind, cutoff, reso, 1.0, SR));
        let mut sum = 0.0;
        for i in 0..48000 {
            let y = f.tick(loud * (TAU * freq * i as f64 / SR).sin(), &c);
            assert!(y.is_finite() && y.abs() < 6.0);
            if i >= 24000 {
                sum += y * y;
            }
        }
        10.0 * (sum / 24000.0 * 2.0 / (loud * loud)).log10()
    }

    #[test]
    fn each_filter_falls_as_its_name_says() {
        for (kind, slope) in [(1, 24.0), (2, 12.0), (3, 24.0), (4, 12.0), (5, 12.0), (7, 12.0), (8, 24.0)] {
            let (low, a, b) = (level(kind, 800.0, 0.0, 50.0, 0.02), level(kind, 800.0, 0.0, 6400.0, 0.02), level(kind, 800.0, 0.0, 12800.0, 0.02));
            println!("{}: {low:.1} {a:.1} {b:.1}", SIEVES[kind]);
            assert!(low.abs() < 1.5 && (a - b - slope).abs() < 4.5, "{}: {low} {a} {b}", SIEVES[kind]);
        }
        for kind in [6, 10] {
            assert!(level(kind, 800.0, 0.0, 100.0, 0.02) < -30.0 && level(kind, 800.0, 0.0, 9000.0, 0.02).abs() < 2.0);
        }
    }

    #[test]
    fn they_ring_where_they_are_told_and_hold() {
        for kind in 1..SIEVES.len() {
            for cutoff in [40.0, 600.0, 9000.0, 19000.0] {
                level(kind, cutoff, 1.0, 220.0, 2.0);
            }
            if (1..=8).contains(&kind) {
                let (at, under) = (level(kind, 1000.0, 0.85, 1000.0, 0.02), level(kind, 1000.0, 0.85, if kind == 6 { 4000.0 } else { 250.0 }, 0.02));
                assert!(at > under + 5.0, "{}: {at} {under}", SIEVES[kind]);
            }
        }
    }

    #[test]
    fn a_forced_start_does_not_fold_back() {
        // one at 1000 Hz that another at 700 makes start again: all belongs to 700
        const N: usize = 1 << 15;
        let (mut a, mut b) = (Osc::default(), Osc::default());
        let mut re: Vec<f64> = (0..N).map(|i| {
            let (_, turned) = a.tick(1, 703.125 / SR, 0.5, None);
            let w = 0.5 - 0.5 * (TAU * i as f64 / N as f64).cos();
            b.tick(1, 1730.0 / SR, 0.5, turned).0 * w
        }).collect();
        let mut im = vec![0.0; N];
        crate::dsp::fft(&mut re, &mut im);
        let (mut right, mut wrong) = (0f64, 0f64);
        for i in 20..N / 5 {
            let k = i as f64 / (703.125 * N as f64 / SR);
            let near = (k - k.round()).abs() * 240.0 < 4.0;
            let have = re[i].hypot(im[i]);
            if near { right = right.max(have) } else { wrong = wrong.max(have) }
        }
        assert!(20.0 * (wrong / right).log10() < -50.0, "{}", 20.0 * (wrong / right).log10());
    }
}

//! Waves of one cycle, with a copy for each octave that has only the harmonics
//! that fit in it.

use crate::dsp::fft;
use std::sync::LazyLock;

const SIZE: usize = 2048;
const HARMONICS: usize = 512;
const MIPS: usize = 10;

pub struct Cycle {
    mips: Vec<f64>,
}

/// Goes from 0 to 1.
pub fn wrap(x: f64) -> f64 {
    let y = x - x as i64 as f64;
    if y < 0.0 { y + 1.0 } else { y }
}

impl Cycle {
    /// From the sine and the cosine of each harmonic, the first one the
    /// fundamental. It comes out with a peak of 1.
    pub fn new(harmonics: &[[f64; 2]]) -> Self {
        let mut mips = Vec::with_capacity(SIZE * MIPS);
        for mip in 0..MIPS {
            let (mut re, mut im) = (vec![0.0; SIZE], vec![0.0; SIZE]);
            for (i, [s, c]) in harmonics.iter().enumerate().take(HARMONICS >> mip) {
                // of the inverse transform, only the real part is kept
                (re[i + 1], im[i + 1]) = (*c, *s);
            }
            fft(&mut re, &mut im);
            mips.extend(re);
        }
        let top = mips[..SIZE].iter().fold(1e-9f64, |m, x| m.max(x.abs()));
        mips.iter_mut().for_each(|x| *x /= top);
        Cycle { mips }
    }

    /// The copy for a wave that advances `dt` per sample, where nothing goes
    /// over `limit`, which is 0.5 for half of the sample rate.
    pub fn mip(dt: f64, limit: f64) -> usize {
        ((HARMONICS as f64 * dt / limit).max(1.0).log2().ceil() as usize).min(MIPS - 1)
    }

    pub fn read(&self, mip: usize, phase: f64) -> f64 {
        let x = phase * SIZE as f64;
        let i = x as usize;
        let t = x - i as f64;
        let line = &self.mips[mip * SIZE..(mip + 1) * SIZE];
        let get = |n: usize| line[(i + SIZE + n - 1) & (SIZE - 1)];
        let (a, b, c, d) = (get(0), get(1), get(2), get(3));
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    }
}

pub const NAMES: &[&str] = &[
    "saw", "square", "triangle", "sine", "bright", "piano", "glass", "harpsichord", "bass", "sub", "voice", "metal", "organ", "bright organ", "strings 1", "strings 2", "strings 3", "steel guitar",
    "brass", "muted brass", "sax", "trumpet", "marimba 1", "marimba 2", "guitar", "harp", "vibes 1", "vibes 2", "bell 1", "bell 2", "rough 1", "rough 2",
];

/// How strong is harmonic `n` of each wave.
fn strength(wave: usize, n: usize) -> f64 {
    let k = n as f64;
    // a hill in the harmonics, around one of them
    let hill = |at: f64, wide: f64| (-((k - at) / wide).powi(2)).exp();
    let list = |all: &[f64]| all.get(n - 1).copied().unwrap_or(0.0);
    let odd = if n % 2 == 1 { 1.0 } else { 0.0 };
    // what a string gives when it is plucked at a part of its length
    let pluck = |at: f64, fall: f64| (k * std::f64::consts::PI * at).sin().abs() / k.powf(fall);
    let dice = |seed: u64| (((n as u64 * 2654435761 + seed * 40503) ^ ((n as u64 * seed) << 7)) % 1009) as f64 / 1009.0;
    match wave {
        0 => 1.0 / k,
        1 => odd / k,
        2 => odd / (k * k),
        3 => list(&[1.0]),
        4 => k.powf(-0.75) * if n < 3 { 0.6 } else { 1.0 } * (-k / 160.0).exp(),
        5 => pluck(0.12, 1.1) * (-k / 24.0).exp() * (1.0 + 0.4 * dice(3)),
        6 => list(&[1.0, 0.05, 0.0, 0.32, 0.0, 0.03, 0.12, 0.0, 0.0, 0.05, 0.0, 0.0, 0.06]),
        7 => pluck(0.07, 0.55) * (-k / 70.0).exp(),
        8 => 1.0 / k.powf(1.5) * (-k / 14.0).exp() + 0.12 * hill(5.0, 1.5),
        9 => list(&[1.0, 0.22, 0.07, 0.02]),
        10 => 0.4 / k + 0.9 * hill(5.0, 1.4) + 0.5 * hill(9.0, 1.5) + 0.22 * hill(20.0, 3.0),
        11 => (0.25 + dice(11)) * if n.is_multiple_of(3) || n.is_multiple_of(7) { 1.0 } else { 0.12 } / k.powf(0.35) * (-k / 60.0).exp(),
        12 => list(&[1.0, 0.8, 0.55, 0.45, 0.0, 0.25, 0.0, 0.3]),
        13 => list(&[0.9, 1.0, 0.7, 0.8, 0.3, 0.6, 0.0, 0.7, 0.0, 0.35, 0.0, 0.35, 0.0, 0.0, 0.0, 0.45]),
        14 => (1.0 + 0.8 * hill(3.0, 1.0) + 0.9 * hill(8.0, 3.0)) / k.powf(1.15) * (-k / 90.0).exp(),
        15 => (1.0 + 1.2 * hill(2.0, 0.8) + 1.0 * hill(12.0, 4.0)) / k.powf(1.25) * (0.6 + 0.8 * dice(5)) * (-k / 110.0).exp(),
        16 => (1.0 + 1.6 * hill(5.0, 2.0) + 0.9 * hill(18.0, 6.0)) / k.powf(1.1) * (0.5 + dice(8)) * (-k / 70.0).exp(),
        17 => pluck(0.09, 0.8) * (0.7 + 0.6 * dice(2)) * (-k / 90.0).exp(),
        18 => (0.5 + 1.0 * hill(4.0, 3.0)) / k.powf(0.5) * (-k / 13.0).exp(),
        19 => (0.35 + 1.4 * hill(9.0, 4.0)) / k.powf(0.45) * (-k / 22.0).exp(),
        20 => (0.8 + 1.1 * hill(3.0, 1.6) + 0.5 * hill(10.0, 3.0)) / k.powf(0.8) * (0.6 + 0.6 * dice(4)) * (-k / 28.0).exp(),
        21 => (0.4 + 1.3 * hill(5.0, 4.0)) / k.powf(0.3) * (-k / 16.0).exp(),
        22 => list(&[1.0, 0.0, 0.0, 0.35, 0.0, 0.0, 0.0, 0.0, 0.0, 0.08]),
        23 => list(&[1.0, 0.0, 0.03, 0.5, 0.02, 0.0, 0.0, 0.0, 0.12, 0.2]),
        24 => pluck(0.18, 1.25) * (-k / 30.0).exp(),
        25 => pluck(0.4, 1.35) * (-k / 40.0).exp(),
        26 => list(&[1.0, 0.0, 0.0, 0.55, 0.0, 0.0, 0.0, 0.0, 0.0, 0.3]),
        27 => list(&[1.0, 0.04, 0.0, 0.7, 0.0, 0.05, 0.0, 0.0, 0.0, 0.42, 0.0, 0.0, 0.1]),
        28 => list(&[0.3, 0.0, 1.0, 0.0, 0.5, 0.0, 0.0, 0.75, 0.0, 0.0, 0.6, 0.0, 0.0, 0.45, 0.0, 0.0, 0.0, 0.0, 0.35]),
        29 => list(&[0.2, 0.6, 0.0, 0.0, 1.0, 0.0, 0.55, 0.0, 0.0, 0.0, 0.0, 0.7, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0, 0.3]),
        30 => dice(17) * (-k / 220.0).exp(),
        _ => dice(29) * dice(31) * if n.is_multiple_of(2) { 1.3 } else { 0.5 },
    }
}

/// The 32 waves of the classic, in order of `NAMES`.
pub static WAVES: LazyLock<Vec<Cycle>> = LazyLock::new(|| {
    (0..NAMES.len()).map(|w| {
        let harmonics: Vec<[f64; 2]> = (1..HARMONICS).map(|n| {
            let a = strength(w, n);
            match w {
                // the corners of the simple ones stay corners
                0 | 1 | 3 => [a, 0.0],
                2 => [if n % 4 == 1 { a } else { -a }, 0.0],
                // the others would have a peak that is too high with all in phase
                _ => {
                    let turn = std::f64::consts::TAU * (n * n) as f64 * 0.0137;
                    [a * turn.cos(), a * turn.sin()]
                }
            }
        }).collect();
        Cycle::new(&harmonics)
    }).collect()
});

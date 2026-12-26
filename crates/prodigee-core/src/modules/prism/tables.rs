//! The wavetables. They are described by their harmonics, so each octave can
//! have a copy with only those that fit in it.

use crate::dsp::{Noise, fft};
use std::f32::consts::{PI, TAU};
use std::sync::LazyLock;

pub const NAMES: &[&str] = &["classic", "pulse", "vocal", "organ", "metal", "comb", "sweep", "chaos"];
pub const FRAMES: usize = 9;
/// The first copy has `HARMONICS`, and each of the others half of the one before.
const MIPS: usize = 10;
const HARMONICS: usize = 512;
const SIZE: usize = 2048;
/// Partials of the engines that add them one by one.
pub const PARTIALS: usize = 48;

pub struct Tables {
    waves: Vec<f32>,
    partials: Vec<[f32; PARTIALS]>,
}

pub static TABLES: LazyLock<Tables> = LazyLock::new(Tables::new);

/// Goes from 0 to 1. Without `floor`, which is a call to a function in old processors.
pub fn wrap(x: f32) -> f32 {
    let x = x - (x as i32) as f32;
    if x < 0.0 { x + 1.0 } else { x }
}

/// Harmonics of a frame: sines and cosines.
type Harmonics = [[f32; HARMONICS + 1]; 2];

fn harmonics(table: usize, frame: usize) -> Harmonics {
    let mut h = [[0.0; HARMONICS + 1]; 2];
    let t = frame as f32 / (FRAMES - 1) as f32;
    let mut noise = Noise::new(7919 * (frame as u32 + 1));
    if table == 4 {
        // two operators, that get brighter
        let wave = |x: f32| (TAU * x + (0.2 + 5.0 * t) * (TAU * 3.0 * x + 1.5 * t * (TAU * 7.0 * x).sin()).sin()).sin();
        let mut re: Vec<f32> = (0..SIZE).map(|i| wave(i as f32 / SIZE as f32)).collect();
        let mut im = vec![0.0; SIZE];
        fft(&mut re, &mut im);
        for n in 1..=HARMONICS {
            (h[0][n], h[1][n]) = (-im[n], re[n]);
        }
        return h;
    }
    for n in 1..=HARMONICS {
        let x = n as f32;
        let odd = n % 2 == 1;
        let bump = |center: f32, wide: f32| (-((x - center) / wide).powi(2)).exp();
        (h[0][n], h[1][n]) = match table {
            // sine, triangle, saw, square
            0 => {
                let shapes = [
                    if n == 1 { 1.0 } else { 0.0 },
                    if odd { 0.81 / (x * x) * if n % 4 == 1 { 1.0 } else { -1.0 } } else { 0.0 },
                    0.64 / x,
                    if odd { 0.9 / x } else { 0.0 },
                ];
                let at = (t * 3.0).min(2.999);
                let (i, k) = (at as usize, at.fract());
                (shapes[i] * (1.0 - k) + shapes[i + 1] * k, 0.0)
            }
            1 => (0.0, (PI * x * (0.5 - 0.47 * t)).sin() / x),
            // a e i o u over a voice of 110 Hz
            2 => {
                const VOWELS: [[f32; 3]; 5] = [[730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [270.0, 2290.0, 3010.0], [570.0, 840.0, 2410.0], [300.0, 870.0, 2240.0]];
                let at = (t * 4.0).min(3.999);
                let (i, k) = (at as usize, at.fract());
                let gains = [1.0, 0.6, 0.3];
                let voice: f32 = (0..3).map(|f| gains[f] * bump((VOWELS[i][f] * (1.0 - k) + VOWELS[i + 1][f] * k) / 110.0, 1.2 + f as f32 * 0.6)).sum();
                (voice + 0.12 / x, 0.0)
            }
            // drawbars, that are pulled one after the other
            3 => {
                let bars = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0];
                let bar = bars.iter().position(|b| *b == x);
                (bar.map_or(0.0, |i| (t * 8.0 + 1.0 - i as f32).clamp(0.0, 1.0) * 0.9f32.powi(i as i32)), 0.0)
            }
            5 => ((PI * x * (0.5 + 5.0 * t) / 12.0).cos().abs() / x, 0.0),
            6 => {
                let center = 64f32.powf(t);
                ((0.35 + 5.0 * bump(center, 0.6 + center * 0.12)) / x.powf(0.8) * (1.0 / (1.0 + (x / center / 1.5).powi(4))), 0.0)
            }
            _ => {
                let (a, b) = (noise.tick(), noise.tick());
                let tilt = x.powf(1.6 - 0.9 * t);
                (a / tilt + if n == 1 { 1.0 } else { 0.0 }, b / tilt)
            }
        };
    }
    h
}

impl Tables {
    fn new() -> Self {
        let mut waves = Vec::with_capacity(NAMES.len() * FRAMES * MIPS * SIZE);
        let mut partials = Vec::new();
        for table in 0..NAMES.len() {
            for frame in 0..FRAMES {
                let h = harmonics(table, frame);
                let mut gain = 1.0;
                for mip in 0..MIPS {
                    let (mut re, mut im) = (vec![0.0; SIZE], vec![0.0; SIZE]);
                    let top = HARMONICS >> mip;
                    re[1..=top].copy_from_slice(&h[1][1..=top]);
                    im[1..=top].copy_from_slice(&h[0][1..=top]);
                    fft(&mut re, &mut im);
                    if mip == 0 {
                        // all with the same loudness, if their peaks allow it
                        let rms = (re.iter().map(|x| x * x).sum::<f32>() / SIZE as f32).sqrt();
                        let peak = re.iter().fold(0f32, |m, x| m.max(x.abs()));
                        gain = (0.45 / rms).min(1.0 / peak);
                    }
                    waves.extend(re.iter().map(|x| x * gain));
                }
                let mut p: [f32; PARTIALS] = std::array::from_fn(|i| h[0][i + 1].hypot(h[1][i + 1]));
                let power = p.iter().map(|x| x * x).sum::<f32>().sqrt();
                p.iter_mut().for_each(|x| *x /= power);
                partials.push(p);
            }
        }
        Tables { waves, partials }
    }

    /// The copy for a wave that advances `dt` per sample and may reach `limit`,
    /// where 0.5 is half of the sample rate.
    pub fn mip(dt: f32, limit: f32) -> usize {
        ((HARMONICS as f32 * dt / limit).max(1.0).log2().ceil() as usize).min(MIPS - 1)
    }

    /// `at` is the frame, with decimals.
    pub fn read(&self, table: usize, mip: usize, at: f32, phase: f32) -> f32 {
        let frame = (at as usize).min(FRAMES - 2);
        let k = at - frame as f32;
        let x = phase * SIZE as f32;
        let i = x as usize;
        let t = x - i as f32;
        // cubic of Hermite
        let (a, b) = (t * t, t * t * t);
        let w = [-0.5 * b + a - 0.5 * t, 1.5 * b - 2.5 * a + 1.0, -1.5 * b + 2.0 * a + 0.5 * t, 0.5 * b - 0.5 * a];
        let from = ((table * FRAMES + frame) * MIPS + mip) * SIZE;
        let one = &self.waves[from..from + SIZE];
        let two = &self.waves[from + MIPS * SIZE..from + (MIPS + 1) * SIZE];
        let mut y = 0.0;
        for (n, w) in w.into_iter().enumerate() {
            let j = (i + SIZE + n - 1) & (SIZE - 1);
            y += (one[j] + (two[j] - one[j]) * k) * w;
        }
        y
    }

    /// How strong is each partial, with a total power of 1.
    pub fn partials(&self, table: usize, at: f32) -> [f32; PARTIALS] {
        let frame = (at as usize).min(FRAMES - 2);
        let k = at - frame as f32;
        let (a, b) = (&self.partials[table * FRAMES + frame], &self.partials[table * FRAMES + frame + 1]);
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
    }
}

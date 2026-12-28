//! The voices of the Singer: how a throat goes from each sound to the next one,
//! taken from people who read sentences. See `tools/voices/build.py` for how the
//! files are made, and `library/voices/CREDITS.md` for whose they are.

use crate::lyrics::Tongue;
use std::sync::OnceLock;

/// Their files, in the order of the parameter.
pub const FILES: [&str; 4] = ["alba", "bruno", "skye", "cole"];
pub const NAMES: &[&str] = &["Alba", "Bruno", "Skye", "Cole"];
/// Seconds of each frame.
pub const HOP: f64 = 0.005;
/// Of the envelope, and of the air.
pub const POINTS: usize = 100;
pub const BANDS: usize = 5;
pub const NONE: u16 = u16::MAX;

/// Frames of the file, and where in them the second sound starts.
#[derive(Clone, Copy, Default)]
pub struct Unit {
    pub at: usize,
    pub len: usize,
    pub cut: usize,
}

pub struct Voice {
    pub tongue: Tongue,
    pub about: String,
    sounds: Vec<u8>,
    /// The place of each byte in `sounds`.
    place: [u8; 256],
    vowels: Vec<u8>,
    /// How loud its vowels are, in dB under the loudest of all.
    pub level: f64,
    table: Vec<u16>,
    units: Vec<Unit>,
    env: Vec<u8>,
    air: Vec<u8>,
    voiced: Vec<u8>,
}

/// How the throat is in a moment: decibels along `hertz`, the part of air in
/// each band, in decibels too, and whether the cords move.
#[derive(Clone, Copy)]
pub struct Frame {
    pub env: [f64; POINTS],
    pub air: [f64; BANDS],
    pub voiced: f64,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { env: [-130.0; POINTS], air: [0.0; BANDS], voiced: 0.0 }
    }
}

impl Frame {
    pub fn add(&mut self, other: &Frame, k: f64) {
        self.env.iter_mut().zip(&other.env).for_each(|(a, b)| *a += b * k);
        self.air.iter_mut().zip(&other.air).for_each(|(a, b)| *a += b * k);
        self.voiced += other.voiced * k;
    }
}

/// Where the points of the envelope are, as a number of point for a frequency.
pub fn point(hertz: f64) -> f64 {
    (hertz / 700.0).ln_1p() / (20000f64 / 700.0).ln_1p() * (POINTS - 1) as f64
}

impl Voice {
    pub fn read(data: &[u8]) -> Option<Voice> {
        let mut at = 0;
        let mut take = |n: usize| {
            at += n;
            data.get(at - n..at)
        };
        let two = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]) as usize;
        if take(8)? != b"PRODVOX1" {
            return None;
        }
        let [head, points, bands, units] = std::array::from_fn(|_| take(2).map(two).unwrap_or(0));
        let frames = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
        if points != POINTS || bands != BANDS {
            return None;
        }
        let head = std::str::from_utf8(take(head)?).ok()?;
        let [_, tongue, about, sounds, vowels] = head.split('\t').collect::<Vec<_>>().try_into().ok()?;
        let level = f32::from_le_bytes(take(4)?.try_into().ok()?) as f64;
        let mut place = [u8::MAX; 256];
        sounds.bytes().enumerate().for_each(|(i, s)| place[s as usize] = i as u8);
        let n = sounds.len();
        let table: Vec<u16> = take(n * n * 2)?.chunks_exact(2).map(|b| two(b) as u16).collect();
        let units: Vec<Unit> = take(units * 8)?.chunks_exact(8).map(|b| Unit { at: u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize, len: two(&b[4..]), cut: two(&b[6..]) }).collect();
        let good = units.iter().all(|u| u.len > 0 && u.at + u.len <= frames) && table.iter().all(|t| *t == NONE || (*t as usize) < units.len());
        let (env, air, voiced) = (take(frames * points)?.to_vec(), take(frames * bands)?.to_vec(), take(frames)?.to_vec());
        good.then(|| Voice {
            tongue: if tongue == "en" { Tongue::English } else { Tongue::Spanish },
            about: about.into(),
            sounds: sounds.into(),
            place,
            vowels: vowels.into(),
            level,
            table,
            units,
            env,
            air,
            voiced,
        })
    }

    pub fn has(&self, sound: u8) -> bool {
        self.place[sound as usize] != u8::MAX
    }

    pub fn is_vowel(&self, sound: u8) -> bool {
        self.vowels.contains(&sound)
    }

    pub fn sounds(&self) -> &[u8] {
        &self.sounds
    }

    /// From one sound to another, or how one is when it lasts.
    pub fn unit(&self, from: u8, to: u8) -> Option<u16> {
        let (a, b) = (self.place[from as usize], self.place[to as usize]);
        if a == u8::MAX || b == u8::MAX {
            return None;
        }
        Some(self.table[a as usize * self.sounds.len() + b as usize]).filter(|u| *u != NONE)
    }

    pub fn about(&self, unit: u16) -> Unit {
        self.units[unit as usize]
    }

    /// Between two of its frames.
    pub fn frame(&self, unit: u16, at: f64) -> Frame {
        let u = self.units[unit as usize];
        let at = at.clamp(0.0, (u.len - 1) as f64);
        let (i, t) = (at as usize, at.fract());
        let j = (i + 1).min(u.len - 1);
        let mix = |data: &[u8], n: usize, k: usize, step: f64| {
            let (a, b) = (data[(u.at + i) * n + k] as f64, data[(u.at + j) * n + k] as f64);
            (a + (b - a) * t) * step
        };
        Frame {
            env: std::array::from_fn(|k| mix(&self.env, POINTS, k, -0.5)),
            air: std::array::from_fn(|k| mix(&self.air, BANDS, k, -0.25)),
            voiced: mix(&self.voiced, 1, 0, 1.0 / 255.0),
        }
    }
}

/// All of them, or nothing for those that are not in this computer. The first
/// time it reads files: not in the audio thread.
pub fn voices() -> &'static [Option<Voice>; 4] {
    static VOICES: OnceLock<[Option<Voice>; 4]> = OnceLock::new();
    VOICES.get_or_init(|| FILES.map(|f| Voice::read(&crate::library::file(&format!("voices/{f}.voice"))?)))
}

pub fn voice(which: f64) -> Option<&'static Voice> {
    voices()[(which.max(0.0) as usize).min(FILES.len() - 1)].as_ref()
}

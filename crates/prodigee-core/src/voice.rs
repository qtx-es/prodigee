//! The voices of the Singer: how a throat goes from each sound to the next one,
//! taken from people who read sentences. See `tools/voices/build.py` for how the
//! files are made, and `library/voices/CREDITS.md` for whose they are.

use crate::lyrics::Tongue;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering::{Acquire, Release}};

/// Their files, in the order of the parameter.
pub const FILES: [&str; 4] = ["alba", "bruno", "skye", "cole"];
pub const NAMES: &[&str] = &["Alba", "Bruno", "Skye", "Cole", "Mine", "My English", "Vera", "Hugo", "June", "Reed", "Knox", "Dax", "Ivor", "Raven"];
/// Those of the files and those that are made here: the others only sing aside, and
/// one of these does it while they are not ready.
const LIVE: usize = FILES.len() + MINE.len();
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

    /// One with the same sounds as another.
    pub(crate) fn of(other: &Voice, level: f64, table: Vec<u16>, units: Vec<Unit>, env: Vec<u8>, air: Vec<u8>, voiced: Vec<u8>) -> Option<Voice> {
        let good = units.len() < NONE as usize && units.iter().all(|u| u.len > 0 && u.cut <= u.len && u.at + u.len <= voiced.len());
        good.then(|| Voice { tongue: other.tongue, about: "made here".into(), sounds: other.sounds.clone(), place: other.place, vowels: other.vowels.clone(), level, table, units, env, air, voiced })
    }

    /// As a file.
    pub fn write(&self) -> Vec<u8> {
        let text = |x: &[u8]| String::from_utf8_lossy(x).into_owned();
        let head = ["Mine", if self.tongue == Tongue::English { "en" } else { "es" }, &self.about, &text(&self.sounds), &text(&self.vowels)].join("\t");
        let mut out = b"PRODVOX1".to_vec();
        for n in [head.len(), POINTS, BANDS, self.units.len()] {
            out.extend((n as u16).to_le_bytes());
        }
        out.extend((self.voiced.len() as u32).to_le_bytes());
        out.extend(head.as_bytes());
        out.extend((self.level as f32).to_le_bytes());
        self.table.iter().for_each(|t| out.extend(t.to_le_bytes()));
        for u in &self.units {
            out.extend((u.at as u32).to_le_bytes());
            out.extend((u.len as u16).to_le_bytes());
            out.extend((u.cut as u16).to_le_bytes());
        }
        [&self.env, &self.air, &self.voiced].iter().for_each(|x| out.extend(*x));
        out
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

/// The voices that somebody made here, one for each language, after the others.
pub const MINE: [&str; 2] = ["mine_es", "mine_en"];

/// Which one it is, in order.
pub fn which(voice: f64) -> usize {
    (voice.max(0.0) as usize).min(NAMES.len() - 1)
}

/// The language of each one, also of those that are not here.
pub fn tongue(voice: f64) -> Tongue {
    if matches!(which(voice), 2 | 3 | 5 | 8..) { Tongue::English } else { Tongue::Spanish }
}

/// It is a man, who is at ease an octave lower.
pub fn low(which: usize) -> bool {
    matches!(NAMES[which.min(NAMES.len() - 1)], "Bruno" | "Hugo" | "Cole" | "Reed" | "Knox" | "Dax" | "Ivor")
}

/// Somebody who comes from metal: they rap and shout.
pub fn metal(voice: f64) -> bool {
    matches!(NAMES[which(voice)], "Knox" | "Dax" | "Ivor" | "Raven")
}

/// Somebody sings with it aside, and not only as it is played.
pub fn person(voice: f64) -> bool {
    !mine(voice)
}

/// It is made here, from what the person reads.
pub fn mine(voice: f64) -> bool {
    (FILES.len()..LIVE).contains(&which(voice))
}

/// Where the ones that are made here are kept: only in this computer.
pub fn folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("PRODIGEE_VOICES") {
        return Some(folder.into());
    }
    let home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?;
    Some(home.join("prodigee/voices"))
}

/// All of them, or nothing for those that are not in this computer. The ones
/// that are made here can change while they sound: the old one is never freed,
/// because the audio thread can be looking at it, and they are few.
fn places() -> &'static [AtomicPtr<Voice>; LIVE] {
    static VOICES: OnceLock<[AtomicPtr<Voice>; LIVE]> = OnceLock::new();
    VOICES.get_or_init(|| {
        let mut all = std::array::from_fn(|_| AtomicPtr::default());
        let given = FILES.iter().map(|f| crate::library::file(&format!("voices/{f}.voice")));
        let made = MINE.iter().map(|f| std::fs::read(folder()?.join(format!("{f}.voice"))).ok());
        for ((i, place), data) in all.iter_mut().enumerate().zip(given.chain(made)) {
            if let Some(voice) = data.and_then(|d| Voice::read(&d)).filter(|v| v.tongue == tongue(i as f64)) {
                *place.get_mut() = Box::leak(Box::new(voice));
            }
        }
        all
    })
}

/// The first time it reads files: not in the audio thread.
pub fn load() {
    places();
}

pub fn voice(which_one: f64) -> Option<&'static Voice> {
    let which = which(which_one);
    // who only sings aside has somebody of the same language and as high
    let which = match which {
        0..LIVE => which,
        _ => 2 * (tongue(which as f64) == Tongue::English) as usize + low(which) as usize,
    };
    // SAFETY: what is put there is leaked, and nobody changes it after
    unsafe { places()[which].load(Acquire).as_ref() }
}

/// Puts one that was made here in its place, and it sounds from now on.
pub fn keep(voice: Voice) -> std::io::Result<()> {
    let k = (voice.tongue == Tongue::English) as usize;
    let folder = folder().ok_or_else(|| std::io::Error::other("there is no folder for it"))?;
    std::fs::create_dir_all(&folder)?;
    // whole or not at all
    let (new, file) = (folder.join(format!("{}.new", MINE[k])), folder.join(format!("{}.voice", MINE[k])));
    std::fs::write(&new, voice.write())?;
    std::fs::rename(&new, &file)?;
    places()[FILES.len() + k].store(Box::leak(Box::new(voice)), Release);
    Ok(())
}

/// Takes away the one that was made here.
pub fn forget(tongue: Tongue) -> std::io::Result<()> {
    let k = (tongue == Tongue::English) as usize;
    places()[FILES.len() + k].store(std::ptr::null_mut(), Release);
    std::fs::remove_file(folder().ok_or_else(|| std::io::Error::other("there is no folder for it"))?.join(format!("{}.voice", MINE[k])))
}

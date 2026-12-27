//! Sound around the listener: the loudspeakers of each format, how a sound is
//! placed between them, and how they are heard in two or with headphones.
//!
//! Places go from -1 to 1: `x` from left to right, `y` from the back to the
//! front, and `z` from the ears, 0, to the ceiling, 1.

use crate::dsp::Resampler;
use crate::engine::{BLOCK, Frame, Signal};

/// All the loudspeakers that some format has, in pairs: front, center and
/// subwoofer, sides, back, and the ceiling in front and behind.
pub const FEEDS: usize = 12;
pub const PAIRS: usize = FEEDS / 2;
pub const LFE: usize = 3;
pub const FORMATS: &[&str] = &["stereo", "5.1", "7.1", "5.1.4", "7.1.2", "7.1.4"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speaker {
    pub name: &'static str,
    /// Which of the `FEEDS` it plays.
    pub feed: usize,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Its place in the mask of a WAV, whose order all of them follow.
    pub bit: u32,
}

const fn at(name: &'static str, feed: usize, x: f64, y: f64, z: f64, bit: u32) -> Speaker {
    Speaker { name, feed, x, y, z, bit }
}

/// Where those at the sides are in formats that have none at the back.
const BEHIND: f64 = -0.36397;

const L: Speaker = at("L", 0, -1.0, 1.0, 0.0, 0x1);
const R: Speaker = at("R", 1, 1.0, 1.0, 0.0, 0x2);
const C: Speaker = at("C", 2, 0.0, 1.0, 0.0, 0x4);
const SUB: Speaker = at("LFE", LFE, 0.0, 1.0, 0.0, 0x8);
const LS: Speaker = at("Ls", 4, -1.0, BEHIND, 0.0, 0x10);
const RS: Speaker = at("Rs", 5, 1.0, BEHIND, 0.0, 0x20);
const LRS: Speaker = at("Lrs", 6, -1.0, -1.0, 0.0, 0x10);
const RRS: Speaker = at("Rrs", 7, 1.0, -1.0, 0.0, 0x20);
const LSS: Speaker = at("Lss", 4, -1.0, 0.0, 0.0, 0x200);
const RSS: Speaker = at("Rss", 5, 1.0, 0.0, 0.0, 0x400);
const LTF: Speaker = at("Ltf", 8, -1.0, 1.0, 1.0, 0x1000);
const RTF: Speaker = at("Rtf", 9, 1.0, 1.0, 1.0, 0x4000);
const LTR: Speaker = at("Ltr", 10, -1.0, -1.0, 1.0, 0x8000);
const RTR: Speaker = at("Rtr", 11, 1.0, -1.0, 1.0, 0x20000);
// two alone are over the ears; the mask has no name for them
const LTM: Speaker = at("Lts", 8, -1.0, 0.0, 1.0, 0x1000);
const RTM: Speaker = at("Rts", 9, 1.0, 0.0, 1.0, 0x4000);

/// Of each one of the `FORMATS`.
pub fn speakers(format: usize) -> &'static [Speaker] {
    match format {
        1 => &[L, R, C, SUB, LS, RS],
        2 => &[L, R, C, SUB, LRS, RRS, LSS, RSS],
        3 => &[L, R, C, SUB, LS, RS, LTF, RTF, LTR, RTR],
        4 => &[L, R, C, SUB, LRS, RRS, LSS, RSS, LTM, RTM],
        5 => &[L, R, C, SUB, LRS, RRS, LSS, RSS, LTF, RTF, LTR, RTR],
        _ => &[L, R],
    }
}

/// The two that are at each side of `v`, and how much of the second.
fn between(places: impl Iterator<Item = f64>, v: f64) -> (f64, f64, f64) {
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    let (mut first, mut last) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in places {
        if p <= v {
            low = low.max(p);
        }
        if p >= v {
            high = high.min(p);
        }
        (first, last) = (first.min(p), last.max(p));
    }
    if low == f64::NEG_INFINITY {
        return (first, first, 0.0);
    }
    if high == f64::INFINITY {
        return (last, last, 0.0);
    }
    (low, high, if high > low { (v - low) / (high - low) } else { 0.0 })
}

/// Of the power, how much goes to each side.
fn share(t: f64) -> [f64; 2] {
    let (s, c) = (t * std::f64::consts::FRAC_PI_2).sin_cos();
    [c * c, s * s]
}

/// The power that a point gives to each feed. First between the ears and the
/// ceiling, then between the rows, and last inside of each row.
fn point(speakers: &[Speaker], [x, y, z]: [f64; 3], much: f64, out: &mut [f64; FEEDS]) {
    let all = || speakers.iter().filter(|s| s.feed != LFE);
    let (low, high, t) = between(all().map(|s| s.z), z);
    for (z, layer) in [low, high].into_iter().zip(share(t)).filter(|l| l.1 > 1e-9) {
        let (back, front, t) = between(all().filter(|s| s.z == z).map(|s| s.y), y);
        for (y, row) in [back, front].into_iter().zip(share(t)).filter(|r| r.1 > 1e-9) {
            let line = || all().filter(|s| s.z == z && s.y == y);
            let (left, right, t) = between(line().map(|s| s.x), x);
            for (x, side) in [left, right].into_iter().zip(share(t)).filter(|s| s.1 > 1e-9) {
                if let Some(s) = line().find(|s| s.x == x) {
                    out[s.feed] += much * layer * row * side;
                }
            }
        }
    }
}

/// The gain of a sound to each feed. A `size` over 0 makes it reach more of them;
/// its power is always the same.
pub fn gains(format: usize, place: [f64; 3], size: f64) -> [f64; FEEDS] {
    let speakers = speakers(format);
    let mut out = [0.0; FEEDS];
    if size < 0.005 {
        point(speakers, place, 1.0, &mut out);
    } else {
        for i in 0..27 {
            let by = |axis: usize| (i / 3usize.pow(axis as u32) % 3) as f64 - 1.0;
            let [x, y, z] = place;
            let near = [(x + by(0) * size).clamp(-1.0, 1.0), (y + by(1) * size).clamp(-1.0, 1.0), (z + by(2) * size).clamp(0.0, 1.0)];
            point(speakers, near, 1.0 / 27.0, &mut out);
        }
    }
    out.map(f64::sqrt)
}

/// A channel of the desk seen from above: where its two sides are, and their
/// gain. With `spread` at 1 they are the two of the front, and `pan` their
/// balance, as in stereo; at 0 both are the same point, which `pan` moves.
pub fn sides(pan: f64, spread: f64) -> [(f64, f64); 2] {
    let center = pan * (1.0 - spread);
    const HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;
    let near = HALF + (1.0 - HALF) * spread;
    let balance = |side: f64| (1.0 + side * pan * spread).min(1.0) * near;
    [((center - spread).clamp(-1.0, 1.0), balance(-1.0)), ((center + spread).clamp(-1.0, 1.0), balance(1.0))]
}

/// In two loudspeakers: what is not in front loses 3 dB, and there is no
/// subwoofer.
pub fn fold(feeds: &[Signal], main: &mut Signal) {
    const LESS: f64 = std::f64::consts::FRAC_1_SQRT_2;
    (main.l, main.r) = (feeds[0].l, feeds[0].r);
    for i in 0..BLOCK {
        let center = feeds[1].l[i] * LESS;
        main.l[i] += center;
        main.r[i] += center;
        for pair in &feeds[2..PAIRS] {
            main.l[i] += pair.l[i] * LESS;
            main.r[i] += pair.r[i] * LESS;
        }
    }
}

const TAPS: usize = 192;

/// The same loudspeakers around a head, for two ears. The responses are those
/// that Bill Gardner and Keith Martin measured in the MIT Media Lab; see
/// `assets/README.md`.
pub struct Binaural {
    /// For each place, that of the far ear and that of the near one.
    ears: Vec<[[f64; TAPS]; 2]>,
    past: Vec<[f64; TAPS + BLOCK]>,
}

impl Binaural {
    pub fn new(sr: f64) -> Self {
        let data = include_bytes!("../assets/head.bin");
        let mut ears = Vec::new();
        for place in data.as_chunks::<512>().0 {
            let frames = place.as_chunks::<4>().0.iter().map(|f| [i16::from_le_bytes([f[0], f[1]]) as f64 / 32768.0, i16::from_le_bytes([f[2], f[3]]) as f64 / 32768.0]);
            let mut resampler = Resampler::new(44100.0 / sr);
            let late = (resampler.late() * sr / 44100.0) as usize;
            let mut out: Vec<Frame> = Vec::new();
            for f in frames.chain([[0.0; 2]; 80]) {
                // the same energy at any rate
                resampler.push(f, |f| out.push(f.map(|x| x * 44100.0 / sr)));
            }
            ears.push(std::array::from_fn(|e| std::array::from_fn(|i| out.get(i + late).map_or(0.0, |f| f[e]))));
        }
        // the two of the front, as loud as without a head
        let power: f64 = ears.get(1).map_or(1.0, |e| e.iter().flatten().map(|x| x * x).sum());
        let gain = (1.0 / power).sqrt();
        ears.iter_mut().flatten().flatten().for_each(|x| *x *= gain);
        Binaural { ears, past: vec![[0.0; TAPS + BLOCK]; FEEDS] }
    }

    /// The response for a loudspeaker, by its angle.
    fn ear(s: &Speaker) -> usize {
        match (s.z > 0.5, s.x == 0.0, s.y) {
            (_, true, _) => 0,
            (false, _, 1.0) => 1,
            (false, _, 0.0) => 2,
            (false, _, -1.0) => 4,
            (false, ..) => 3,
            (true, _, 1.0) => 5,
            (true, _, 0.0) => 6,
            (true, ..) => 7,
        }
    }

    pub fn process(&mut self, format: usize, feeds: &[Signal], main: &mut Signal) {
        main.l.fill(0.0);
        main.r.fill(0.0);
        for s in speakers(format).iter().filter(|s| s.feed != LFE) {
            let from = &feeds[s.feed / 2];
            let past = &mut self.past[s.feed];
            past.copy_within(BLOCK.., 0);
            past[TAPS..].copy_from_slice(if s.feed % 2 == 0 { &from.l } else { &from.r });
            if past.iter().all(|x| *x == 0.0) {
                continue;
            }
            let [far, near] = &self.ears[Self::ear(s)];
            let (l, r) = if s.x < 0.0 { (near, far) } else { (far, near) };
            for (ear, out) in [(l, &mut main.l), (r, &mut main.r)] {
                for (k, gain) in ear.iter().enumerate() {
                    for (y, x) in out.iter_mut().zip(&past[TAPS - k..]) {
                        *y += x * gain;
                    }
                }
            }
        }
    }
}

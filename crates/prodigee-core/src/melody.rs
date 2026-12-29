//! The notes of something that was recorded: where each one is and its pitch,
//! and the same sound with them moved, in time and in pitch. What is sung keeps
//! its timbre, because its waves are put nearer or farther without changing
//! their shape. What was not moved stays as it was, sample by sample.

use crate::dsp::fft;
use crate::project::{Note, Project};
use crate::stretch::warped;
use crate::take::Take;
use serde::{Deserialize, Serialize};

/// Seconds between one measure of the pitch and the next.
pub const HOP: f64 = 0.01;
/// The pitches that are looked for, in Hz.
const LOWEST: f64 = 65.0;
const HIGHEST: f64 = 1400.0;
/// The most pieces that a sound can have.
pub const PIECES: usize = 8192;
/// The shortest one, in seconds.
pub const SHORTEST: f32 = 0.03;

/// What a sound is taken for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One voice, or one instrument that plays one note after another.
    Voice,
    /// Several notes at once.
    Several,
    /// What has no notes: only its time changes.
    Hits,
}

/// How a sound was changed: from which one, and which parts of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    /// As it was recorded.
    pub take: String,
    /// It is not one voice, so only its time changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hits: bool,
    /// Several of its notes sound at once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub several: bool,
    pub pieces: Vec<Piece>,
}

/// A note. All times are in seconds of the take, which always lasts the same.
/// What there is between two of them stretches to fill the hole.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// Where it was.
    pub from: f32,
    pub to: f32,
    /// Where it is.
    pub start: f32,
    pub end: f32,
    /// Semitones up.
    #[serde(default)]
    pub pitch: f32,
    /// How much of what its pitch moves is taken away: with 1 it is a machine.
    #[serde(default)]
    pub flat: f32,
    /// How much of its slow way from one side to the other is taken away.
    #[serde(default, skip_serializing_if = "none")]
    pub drift: f32,
    /// Its vibrato: -1 is without it, 0 as it was, and 1 twice as wide.
    #[serde(default, skip_serializing_if = "none")]
    pub vibrato: f32,
    /// Semitones that its timbre goes up, without its pitch: the size of who sings.
    #[serde(default, skip_serializing_if = "none")]
    pub formant: f32,
    /// Decibels; -60 is silence.
    #[serde(default, skip_serializing_if = "none")]
    pub gain: f32,
    /// If several sound at once, the pitch that it had: it says which one it is.
    #[serde(default, skip_serializing_if = "none")]
    pub key: f32,
}

fn none(x: &f32) -> bool {
    *x == 0.0
}

impl Piece {
    pub fn still(from: f32, to: f32) -> Piece {
        Piece { from, to, start: from, end: to, pitch: 0.0, flat: 0.0, drift: 0.0, vibrato: 0.0, formant: 0.0, gain: 0.0, key: 0.0 }
    }

    /// As it was recorded.
    pub fn first(&self) -> Piece {
        Piece { key: self.key, ..Piece::still(self.from, self.to) }
    }

    pub fn changed(&self) -> bool {
        *self != self.first()
    }

    /// Something of it is another, besides its place.
    fn bent(&self) -> bool {
        [self.pitch, self.flat, self.drift, self.vibrato, self.formant, self.gain].iter().any(|x| *x != 0.0)
    }
}

impl Shape {
    /// Each one after the other, without holes that cannot be. `long`: seconds
    /// of the take.
    pub fn tidy(&mut self, long: f32) {
        self.pieces.retain(|p| [p.from, p.to, p.start, p.end, p.pitch, p.flat, p.drift, p.vibrato, p.formant, p.gain, p.key].iter().all(|x| x.is_finite()) && p.to > p.from && p.from >= 0.0 && p.from < long);
        self.pieces.sort_by(|a, b| a.from.total_cmp(&b.from));
        self.pieces.truncate(PIECES);
        for p in &mut self.pieces {
            p.pitch = p.pitch.clamp(-24.0, 24.0);
            p.flat = p.flat.clamp(0.0, 1.0);
            p.drift = p.drift.clamp(0.0, 1.0);
            p.vibrato = p.vibrato.clamp(-1.0, 3.0);
            p.formant = p.formant.clamp(-12.0, 12.0);
            p.gain = p.gain.clamp(-60.0, 24.0);
            p.key = p.key.clamp(0.0, 127.0);
        }
        if self.several {
            // they do not find each other in the way
            self.pieces.retain_mut(|p| {
                p.to = p.to.min(long);
                p.start = p.start.clamp(0.0, (long - SHORTEST).max(0.0));
                p.end = p.end.min(long).max(p.start + SHORTEST);
                p.to - p.from >= 0.005
            });
            return;
        }
        let mut before = (0.0, 0.0);
        self.pieces.retain_mut(|p| {
            p.from = p.from.max(before.0);
            p.to = p.to.min(long);
            if p.to - p.from < 0.005 {
                return false;
            }
            // there has to be place for it and for those after it
            p.start = p.start.max(before.1).min(long - 0.005);
            p.end = p.end.max(p.start + SHORTEST.min(p.to - p.from)).min(long);
            before = (p.to, p.end);
            p.end - p.start > 0.002
        });
    }

    pub fn changed(&self) -> bool {
        self.pieces.iter().any(Piece::changed)
    }

    pub fn kind(&self) -> Kind {
        if self.hits { Kind::Hits } else if self.several { Kind::Several } else { Kind::Voice }
    }

    pub fn new(take: String, kind: Kind, pieces: Vec<Piece>) -> Shape {
        Shape { take, hits: kind == Kind::Hits, several: kind == Kind::Several, pieces }
    }
}

/// A part of the sound that is one note, or one hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub from: f32,
    pub to: f32,
    /// As a MIDI number with decimals.
    pub pitch: Option<f32>,
    /// From 0 to 1.
    pub loud: f32,
}

/// What is heard in a take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Melody {
    /// Every `HOP` seconds, as a MIDI number; 0 where there is none.
    pub pitch: Vec<f32>,
    /// The same, how loud.
    pub loud: Vec<f32>,
    pub notes: Vec<Heard>,
    pub hits: Vec<Heard>,
    /// Those that are heard if several can sound at once.
    pub several: Vec<Heard>,
    /// It seems to be a single voice.
    pub sung: bool,
}

impl Melody {
    pub fn of(take: &Take) -> Melody {
        let (pitch, loud) = follow(take);
        let notes = notes(&pitch, &loud);
        let onsets = take.onsets_in(0.6, PIECES);
        let long = take.seconds();
        let level = |from: f32, to: f32| {
            let at = |t: f32| (t as f64 / HOP) as usize;
            loud.iter().take(at(to).max(at(from) + 1)).skip(at(from)).take(12).copied().fold(0.0, f32::max)
        };
        let hits: Vec<Heard> = onsets.iter().enumerate().map(|(i, x)| {
            let (from, to) = (x * long, onsets.get(i + 1).copied().unwrap_or(1.0) * long);
            Heard { from, to, pitch: None, loud: level(from, to) }
        }).collect();
        // a drum can have a pitch, but it does not last
        let most = loud.iter().copied().fold(0.0, f32::max);
        let sounds = |l: &&f32| **l > most * 0.1;
        let held: usize = notes.iter().map(|n| {
            let part = &loud[(n.from as f64 / HOP) as usize..((n.to as f64 / HOP) as usize).min(loud.len())];
            let long = part.iter().filter(|l| **l > n.loud * 0.35).count() >= 9;
            if long { part.iter().filter(sounds).count() } else { 0 }
        }).sum();
        let sung = held * 2 > loud.iter().filter(sounds).count();
        let several = crate::several::notes(take);
        Melody { pitch, loud, notes, hits, several, sung }
    }

    /// What it seems to be.
    pub fn kind(&self) -> Kind {
        // where something is heard, how many notes that last
        let most = self.loud.iter().copied().fold(0.0, f32::max);
        let mut held = vec![0u8; self.loud.len()];
        for h in self.several.iter().filter(|h| h.to - h.from > 0.18) {
            let at = |t: f32| (t as f64 / HOP) as usize;
            held.iter_mut().take(at(h.to)).skip(at(h.from)).for_each(|x| *x += 1);
        }
        let (mut all, mut with, mut chords) = (0, 0, 0);
        for (_, held) in self.loud.iter().zip(held).filter(|(l, _)| **l > most * 0.1) {
            all += 1;
            with += (held > 0) as usize;
            chords += (held > 1) as usize;
        }
        // a chord has a pitch too, but often that of none of its notes
        let pitches = self.pitch.iter().enumerate().filter(|p| *p.1 > 0.0);
        let is = |i: usize, p: f32| {
            let at = (i as f64 * HOP) as f32;
            self.several.iter().any(|h| h.from <= at + 0.03 && h.to > at - 0.03 && h.pitch.is_some_and(|x| (x - p).abs() < 1.0))
        };
        let (sum, one) = pitches.fold((0, 0), |(n, one), (i, p)| (n + 1, one + is(i, *p) as usize));
        if self.sung && (chords * 2 < all || one * 100 > sum * 93) {
            return Kind::Voice;
        }
        if with * 10 > all * 8 && chords * 4 > all { Kind::Several } else { Kind::Hits }
    }

    /// The one in the middle of those of a part.
    pub fn pitch_in(&self, from: f32, to: f32) -> Option<f32> {
        let at = |t: f32| (t.max(0.0) as f64 / HOP).round() as usize;
        let mut all: Vec<f32> = self.pitch.iter().take(at(to) + 1).skip(at(from)).copied().filter(|p| *p > 0.0).collect();
        all.sort_by(f32::total_cmp);
        (!all.is_empty()).then(|| all[all.len() / 2])
    }

    /// All the notes with what was changed of some of them.
    pub fn pieces(&self, shape: Option<&Shape>, kind: Kind) -> Vec<Piece> {
        let mut all: Vec<Piece> = shape.filter(|s| s.kind() == kind).map_or(Vec::new(), |s| s.pieces.clone());
        let known = all.len();
        let several = kind == Kind::Several;
        for h in match kind { Kind::Hits => &self.hits, Kind::Voice => &self.notes, Kind::Several => &self.several } {
            let key = h.pitch.filter(|_| several).unwrap_or(0.0);
            // those that were changed go first
            if !all[..known].iter().any(|p| p.from < h.to - 0.004 && p.to > h.from + 0.004 && (p.key - key).abs() < 0.6) {
                all.push(Piece { key, ..Piece::still(h.from, h.to) });
            }
        }
        all.sort_by(|a, b| a.from.total_cmp(&b.from));
        all
    }

    /// The pitch that a piece has now.
    pub fn sounds(&self, p: &Piece) -> Option<f32> {
        self.was(p).map(|x| x + p.pitch)
    }

    /// The one that it had.
    pub fn was(&self, p: &Piece) -> Option<f32> {
        if p.key > 0.0 { Some(p.key) } else { self.pitch_in(p.from, p.to) }
    }

    /// To be played by an instrument. `step`: that of a second of the take.
    pub fn written(&self, pieces: &[Piece], step: impl Fn(f32) -> f32) -> Vec<Note> {
        let most = self.loud.iter().copied().fold(1e-6, f32::max);
        pieces.iter().filter_map(|p| {
            let pitch = self.sounds(p)?.round().clamp(0.0, 127.0) as u8;
            let at = |t: f32| (t as f64 / HOP) as usize;
            let loud = self.loud.iter().take(at(p.to).max(at(p.from) + 1)).skip(at(p.from)).copied().fold(0.0, f32::max) / most;
            // 40 dB are all that a key has
            let vel = (1.0 + loud.max(1e-4).log10() / 2.0).clamp(0.1, 1.0);
            let start = step(p.start);
            Some(Note { step: start, pitch, len: (step(p.end) - start).max(0.1), vel, word: Default::default(), hand: None })
        }).collect()
    }
}

/// The pitch and the loudness along the sound.
fn follow(take: &Take) -> (Vec<f32>, Vec<f32>) {
    let sr = take.sr as f64;
    let x: Vec<f64> = take.left.iter().zip(&take.right).map(|(l, r)| (*l as f64 + *r as f64) * 0.5).collect();
    let count = (x.len() as f64 / sr / HOP).ceil() as usize;
    let window = (sr / 40.0) as usize;
    let (short, long) = ((sr / HIGHEST) as usize, (sr / LOWEST) as usize + 2);
    let size = (window + long).next_power_of_two();
    // of each moment, the pitches that it could have with what each one costs
    let one = |i: usize| -> (f32, Vec<(f64, f64)>) {
        let from = (i as f64 * HOP * sr) as i64 - ((window + long) / 2) as i64;
        let get = |j: usize| usize::try_from(from + j as i64).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0);
        let y: Vec<f64> = (0..window + long).map(get).collect();
        let mid = &y[long / 2..long / 2 + window];
        let loud = (mid.iter().map(|x| x * x).sum::<f64>() / window as f64).sqrt();
        if loud < 1e-4 {
            return (loud as f32, Vec::new());
        }
        // how alike it is to itself some samples later: both transforms in one
        let mut re = vec![0.0; size];
        let mut im = vec![0.0; size];
        re[..window].copy_from_slice(&y[..window]);
        im[..window + long].copy_from_slice(&y);
        fft(&mut re, &mut im);
        let (mut cr, mut ci) = (vec![0.0; size], vec![0.0; size]);
        for k in 0..size {
            let m = (size - k) % size;
            let (ar, ai) = ((re[k] + re[m]) * 0.5, (im[k] - im[m]) * 0.5);
            let (br, bi) = ((im[k] + im[m]) * 0.5, (re[m] - re[k]) * 0.5);
            // the conjugate of that product, to go back with the same transform
            (cr[k], ci[k]) = (ar * br + ai * bi, -(ar * bi - ai * br));
        }
        fft(&mut cr, &mut ci);
        let start: f64 = y[..window].iter().map(|x| x * x).sum();
        let mut later = start;
        let mut sum = 0.0;
        let mut d = vec![1.0; long];
        for lag in 1..long {
            later += y[window + lag - 1].powi(2) - y[lag - 1].powi(2);
            let diff = (start + later - 2.0 * cr[lag] / size as f64).max(0.0);
            sum += diff;
            d[lag] = if sum > 1e-12 { diff * lag as f64 / sum } else { 1.0 };
        }
        let mut found: Vec<(f64, f64)> = (short.max(2)..long - 1).filter(|&l| d[l] < 0.65 && d[l] <= d[l - 1] && d[l] < d[l + 1]).map(|l| {
            let (a, b, c) = (d[l - 1], d[l], d[l + 1]);
            let bend = a - 2.0 * b + c;
            let lag = l as f64 + if bend > 1e-12 { 0.5 * (a - c) / bend } else { 0.0 };
            // twice the period is as alike as the period: the shorter one
            (69.0 + 12.0 * (sr / lag / 440.0).log2(), b + 0.06 * (lag / short as f64).log2())
        }).collect();
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        found.truncate(5);
        (loud as f32, found)
    };
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let part = count.div_ceil(cores).max(1);
    let all: Vec<(f32, Vec<(f64, f64)>)> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..count).step_by(part).map(|from| s.spawn(move || (from..(from + part).min(count)).map(one).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
    });
    let most = all.iter().map(|a| a.0).fold(0.0, f32::max);
    // the way through all of them that costs the least: a voice does not jump
    // for a moment, and where nothing is clear there is no pitch
    const NONE: f64 = 0.55;
    const CHANGE: f64 = 0.18;
    let mut costs = vec![0.0f64];
    let mut ways: Vec<Vec<usize>> = Vec::with_capacity(count);
    let mut last: Vec<f64> = vec![0.0];
    let choices: Vec<Vec<(f64, f64)>> = all.iter().map(|(loud, found)| {
        let mut c = vec![(0.0, NONE)];
        if *loud > most * 0.012 {
            c.extend(found);
        }
        c
    }).collect();
    for c in &choices {
        let mut now = Vec::with_capacity(c.len());
        let mut way = Vec::with_capacity(c.len());
        for (pitch, cost) in c {
            let (from, least) = last.iter().zip(&costs).map(|(p, k)| k + match (*p > 0.0, *pitch > 0.0) {
                (true, true) => ((p - pitch).abs() / 12.0).min(1.0) * 1.2,
                (false, false) => 0.0,
                _ => CHANGE,
            }).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).expect("one at least");
            now.push(least + cost);
            way.push(from);
        }
        ways.push(way);
        costs = now;
        last = c.iter().map(|c| c.0).collect();
    }
    let mut at = costs.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |c| c.0);
    let mut pitch = vec![0.0f32; count];
    for i in (0..count).rev() {
        pitch[i] = choices[i][at].0 as f32;
        at = ways[i][at];
    }
    (pitch, all.into_iter().map(|a| a.0).collect())
}

/// Joins the moments in notes: a vibrato is one, and a step of a semitone two.
fn notes(pitch: &[f32], loud: &[f32]) -> Vec<Heard> {
    // how far from the keys it was tuned
    let (s, c) = pitch.iter().zip(loud).filter(|p| *p.0 > 0.0).fold((0f64, 0f64), |(s, c), (p, l)| {
        let a = *p as f64 * std::f64::consts::TAU;
        (s + a.sin() * *l as f64, c + a.cos() * *l as f64)
    });
    let tuned = s.atan2(c) / std::f64::consts::TAU;
    let mut all = Vec::new();
    let mut i = 0;
    while i < pitch.len() {
        if pitch[i] <= 0.0 {
            i += 1;
            continue;
        }
        let run = i + pitch[i..].iter().position(|p| *p <= 0.0).unwrap_or(pitch.len() - i);
        let part = &pitch[i..run];
        // each moment goes to a key, and it costs to change of key
        const SWITCH: f64 = 6.0;
        let low = part.iter().copied().fold(f32::INFINITY, f32::min).floor() as i32 - 1;
        let keys = part.iter().copied().fold(0.0, f32::max).ceil() as i32 + 2 - low;
        let mut costs = vec![0.0f64; keys as usize];
        let mut ways: Vec<Vec<u16>> = Vec::with_capacity(part.len());
        for p in part {
            let (best, least) = costs.iter().copied().enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).expect("some");
            let mut way = Vec::with_capacity(costs.len());
            for (k, cost) in costs.iter_mut().enumerate() {
                let stay = *cost <= least + SWITCH;
                way.push(if stay { k } else { best } as u16);
                let off = *p as f64 - (low as f64 + k as f64 + tuned);
                *cost = if stay { *cost } else { least + SWITCH } + (off * off).min(4.0);
            }
            ways.push(way);
        }
        let mut key = costs.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |c| c.0);
        let mut path = vec![0usize; part.len()];
        for k in (0..part.len()).rev() {
            path[k] = key;
            key = ways[k][key] as usize;
        }
        // the same key again, if it was quieter in the middle
        let l = &loud[i..run];
        let dip = |k: usize| {
            let near = |from: usize, to: usize| l[from..to].iter().copied().fold(0.0, f32::max);
            k > 5 && k + 6 < l.len() && l[k] <= l[k - 1] && l[k] < l[k + 1] && l[k] < 0.4 * near(k.saturating_sub(12), k).min(near(k + 1, (k + 13).min(l.len())))
        };
        let mut from = 0;
        for k in 1..=part.len() {
            if k == part.len() || path[k] != path[k - 1] || dip(k) {
                all.push((i + from, i + k));
                from = k;
            }
        }
        i = run;
    }
    // what is too short goes with the one that it touches, or is nothing
    let mut joined: Vec<(usize, usize)> = Vec::new();
    for (from, to) in all {
        match joined.last_mut() {
            Some(l) if l.1 == from && (to - from < 6 || l.1 - l.0 < 6) => l.1 = to,
            _ => joined.push((from, to)),
        }
    }
    joined.retain(|(from, to)| to - from >= 5);
    joined.into_iter().map(|(from, to)| {
        let mut p: Vec<f32> = pitch[from..to].to_vec();
        p.sort_by(f32::total_cmp);
        let at = |i: usize| ((i as f64 - 0.5).max(0.0) * HOP) as f32;
        Heard { from: at(from), to: at(to), pitch: Some(p[p.len() / 2]), loud: loud[from..to].iter().copied().fold(0.0, f32::max) }
    }).collect()
}

/// Straight lines from where things were to where they are, in samples.
struct Lines(Vec<(f64, f64)>);

impl Lines {
    fn new(shape: &Shape, sr: f64, n: f64) -> Lines {
        let mut all = vec![(0.0, 0.0)];
        for p in &shape.pieces {
            for (from, to) in [(p.from, p.start), (p.to, p.end)] {
                let (from, to) = ((from as f64 * sr).round(), (to as f64 * sr).round());
                let last = all[all.len() - 1];
                if from > last.0 && to > last.1 && from < n && to < n {
                    all.push((from, to));
                }
            }
        }
        all.push((n, n));
        Lines(all)
    }

    /// Where what now sounds at a moment was.
    fn back(&self, at: f64) -> f64 {
        let i = self.0.partition_point(|p| p.1 <= at).clamp(1, self.0.len() - 1);
        let (a, b) = (self.0[i - 1], self.0[i]);
        a.0 + (at - a.1) * (b.0 - a.0) / (b.1 - a.1)
    }

    /// The parts that are not as they were: in the new time, which at both of
    /// their ends is the old one.
    fn moved(&self, shape: &Shape, sr: f64) -> Vec<(f64, f64)> {
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for w in self.0.windows(2) {
            let mid = (w[0].0 + w[1].0) / 2.0 / sr;
            let bent = shape.pieces.iter().any(|p| p.bent() && p.from as f64 <= mid && mid < p.to as f64);
            if w[0].0 != w[0].1 || w[1].0 != w[1].1 || bent {
                match spans.last_mut() {
                    Some(s) if s.1 >= w[0].1 => s.1 = w[1].1,
                    _ => spans.push((w[0].1, w[1].1)),
                }
            }
        }
        spans
    }
}

/// Between two samples, with sixteen of them.
fn between(x: &[f32], at: f64) -> f64 {
    let (i, t) = (at.floor() as i64, at - at.floor());
    let get = |k: i64| usize::try_from(k).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0) as f64;
    if t < 1e-6 {
        return get(i);
    }
    let turn = (std::f64::consts::PI * t).sin() / std::f64::consts::PI;
    (-7..=8).map(|k| {
        let d = t - k as f64;
        let window = 0.5 + 0.5 * (std::f64::consts::PI * d / 8.5).cos();
        get(i + k) * window * if k & 1 == 0 { turn } else { -turn } / d
    }).sum()
}

impl Take {
    /// With its notes where `shape` says. It takes its time: not for the thread
    /// of the audio.
    pub fn shaped(&self, melody: &Melody, shape: &Shape) -> Take {
        let mut shape = shape.clone();
        shape.tidy(self.seconds());
        let (sr, n) = (self.sr as f64, self.left.len());
        if shape.several {
            return crate::several::shaped(self, &shape);
        }
        let lines = Lines::new(&shape, sr, n as f64);
        let spans = lines.moved(&shape, sr);
        if spans.is_empty() {
            return Take::new(self.sr, self.left.to_vec(), self.right.to_vec());
        }
        if !shape.hits {
            return self.sung(melody, &shape, &lines, &spans);
        }
        let mut out = [self.left.to_vec(), self.right.to_vec()];
        for (from, to) in spans {
            let (a, b) = (from as usize, (to as usize).min(n));
            let new = warped([&self.left, &self.right], a, b, &|t| lines.back(t));
            let fade = ((0.004 * sr) as usize).min((b - a) / 2).max(1);
            for (out, new) in out.iter_mut().zip(new) {
                for (i, x) in new.into_iter().enumerate() {
                    // what is at both sides is the sound as it was
                    let edge = if (a == 0 || i >= fade) && (b == n || i + fade <= b - a) { 1.0 } else { (i.min(b - a - i) as f32 / fade as f32).min(1.0) };
                    out[a + i] = out[a + i] * (1.0 - edge) + x * edge;
                }
            }
        }
        for p in shape.pieces.iter().filter(|p| p.gain != 0.0) {
            let (a, b) = ((p.start as f64 * sr) as usize, ((p.end as f64 * sr) as usize).min(n));
            let k = if p.gain <= -60.0 { 0.0 } else { 10f32.powf(p.gain / 20.0) };
            let fade = ((0.003 * sr) as usize).min(b.saturating_sub(a) / 2).max(1);
            for x in &mut out {
                for i in a..b {
                    // its start is what a hit has: it is soon there
                    let edge = ((i - a + 1).min(b - i) as f32 / fade as f32).min(1.0);
                    x[i] *= 1.0 + (k - 1.0) * edge;
                }
            }
        }
        let [l, r] = out;
        Take::new(self.sr, l, r)
    }

    /// Where each wave of the voice is, one after another, and every few
    /// milliseconds where there is no pitch.
    fn waves(&self, melody: &Melody) -> Vec<(usize, bool)> {
        let sr = self.sr as f64;
        let n = self.left.len();
        let x: Vec<f32> = self.left.iter().zip(&self.right).map(|(l, r)| l + r).collect();
        let period = |at: usize| {
            let p = melody.pitch.get((at as f64 / sr / HOP).round() as usize).copied().unwrap_or(0.0);
            (p > 0.0).then(|| sr / (440.0 * ((p as f64 - 69.0) / 12.0).exp2()))
        };
        let mut found: Vec<(usize, bool)> = Vec::new();
        let mut i = 0;
        while i < melody.pitch.len() {
            if melody.pitch[i] <= 0.0 {
                i += 1;
                continue;
            }
            let end = i + melody.pitch[i..].iter().position(|p| *p <= 0.0).unwrap_or(melody.pitch.len() - i);
            let place = |k: usize| ((k as f64 * HOP * sr) as usize).min(n);
            let (from, to) = (place(i), place(end));
            i = end;
            // from its loudest point to both sides, each one the most like the last
            let Some(top) = (from..to).max_by(|a, b| x[*a].abs().total_cmp(&x[*b].abs())) else { continue };
            let next = |at: usize, side: i64| -> Option<usize> {
                let t = period(at)?;
                let half = (t * 0.5) as i64;
                let like = |d: i64| -> f32 {
                    let (mut both, mut power) = (0.0, 1e-9);
                    for k in -half..=half {
                        let get = |p: i64| usize::try_from(p).ok().and_then(|p| x.get(p)).copied().unwrap_or(0.0);
                        let (a, b) = (get(at as i64 + k), get(at as i64 + d + k));
                        both += a * b;
                        power += b * b;
                    }
                    both / power.sqrt()
                };
                let (near, far) = ((t * 0.85) as i64, (t * 1.15) as i64 + 1);
                let d = (near..=far).map(|d| d * side).max_by(|a, b| like(*a).total_cmp(&like(*b)))?;
                usize::try_from(at as i64 + d).ok().filter(|p| (from..to).contains(p))
            };
            let mut run: Vec<usize> = std::iter::successors(Some(top), |p| next(*p, -1)).collect();
            run.reverse();
            run.extend(std::iter::successors(Some(top), |p| next(*p, 1)).skip(1));
            found.extend(run.into_iter().map(|p| (p, true)));
        }
        let mut all: Vec<(usize, bool)> = vec![(0, false)];
        for mark in found.into_iter().chain([(n, false)]) {
            let last = all[all.len() - 1].0;
            if mark.0 <= last {
                continue;
            }
            let gap = mark.0 - last;
            let parts = (gap as f64 / (0.005 * sr)).round().max(1.0) as usize;
            // inside of the voice there are no holes
            if gap as f64 > 0.018 * sr || !mark.1 || !all[all.len() - 1].1 {
                all.extend((1..parts).map(|k| (last + gap * k / parts, false)));
            }
            all.push(mark);
        }
        all
    }

    fn sung(&self, melody: &Melody, shape: &Shape, lines: &Lines, spans: &[(f64, f64)]) -> Take {
        let sr = self.sr as f64;
        let n = self.left.len();
        let marks = self.waves(melody);
        let middles: Vec<f32> = shape.pieces.iter().map(|p| melody.pitch_in(p.from, p.to).unwrap_or(0.0)).collect();
        let pitch = |at: f64| -> Option<f64> {
            let k = at / sr / HOP;
            let get = |i: usize| melody.pitch.get(i).copied().filter(|p| *p > 0.0).map(|p| p as f64);
            match (get(k as usize), get(k as usize + 1)) {
                (Some(a), Some(b)) if (a - b).abs() < 2.0 => Some(a + (b - a) * k.fract()),
                (a, b) => if k.fract() < 0.5 { a.or(b) } else { b.or(a) },
            }
        };
        // the pitch without what goes and comes several times in a second
        let slow: Vec<f32> = (0..melody.pitch.len()).map(|k| {
            let here = melody.pitch[k];
            if here <= 0.0 {
                return 0.0;
            }
            let same = |i: &usize| melody.pitch[*i] > 0.0 && (melody.pitch[*i] - here).abs() < 2.5;
            // as far to one side as to the other, so that it does not lean
            let far = (1..=12).take_while(|d| k >= *d && k + d < melody.pitch.len() && same(&(k - d)) && same(&(k + d))).count();
            let (mut sum, mut all) = (0.0, 0.0);
            for i in k - far..=k + far {
                let w = 1.0 + (std::f32::consts::PI * (i as f32 - k as f32) / (far + 1) as f32).cos();
                sum += w * melody.pitch[i];
                all += w;
            }
            sum / all
        }).collect();
        // semitones to add at a moment, without a jump between two notes
        let bend = |at: f64| -> f64 {
            let one = |at: f64| {
                let t = (at / sr) as f32;
                let i = shape.pieces.partition_point(|p| p.from <= t);
                let Some((p, middle)) = i.checked_sub(1).map(|i| (&shape.pieces[i], middles[i])).filter(|(p, _)| t < p.to) else { return 0.0 };
                let Some(is) = pitch(at) else { return p.pitch as f64 };
                let slow = slow.get((at / sr / HOP).round() as usize).copied().filter(|s| *s > 0.0).map_or(is, |s| s as f64);
                // what is left of its movement, and how it is changed
                let rest = 1.0 - p.flat as f64;
                p.pitch as f64 - p.flat as f64 * (is - middle as f64) - rest * p.drift as f64 * (slow - middle as f64) + rest * p.vibrato as f64 * (is - slow)
            };
            let side = 0.007 * sr;
            (one(at - side) + 2.0 * one(at) + one(at + side)) / 4.0
        };
        // which wave sounds at each moment
        let mut plan: Vec<(f64, usize, bool)> = Vec::with_capacity(marks.len());
        let gap = |i: usize| (marks[(i + 1).min(marks.len() - 1)].0 - marks[i].0).max(1) as f64;
        let mut next = 0;
        for (from, to) in spans.iter().copied().chain([(f64::INFINITY, f64::INFINITY)]) {
            // up to there, all as it was
            while next < marks.len() && (marks[next].0 as f64) < from {
                let at = marks[next].0 as f64;
                if plan.last().is_none_or(|l| at > l.0 + 0.5 * gap(next.saturating_sub(1))) {
                    plan.push((at, next, false));
                }
                next += 1;
            }
            if from.is_infinite() {
                break;
            }
            let step = |i: usize, was: f64| match pitch(was).filter(|_| marks[i].1) {
                Some(p) => sr / (440.0 * ((p + bend(was) - 69.0) / 12.0).exp2()),
                None => gap(i),
            };
            let mut at = plan.last().map_or(0.0, |l| l.0 + step(l.1, l.0));
            while at < to {
                let was = lines.back(at);
                let i = marks.partition_point(|m| (m.0 as f64) < was);
                let i = if i == marks.len() || i > 0 && was - marks[i - 1].0 as f64 <= marks[i].0 as f64 - was { i - 1 } else { i };
                // the same noise again would be a tone
                let turned = !marks[i].1 && plan.last().is_some_and(|l| l.1 == i && !l.2);
                plan.push((at, i, turned));
                at += step(i, was).max(8.0);
            }
            while next < marks.len() && (marks[next].0 as f64) < to {
                next += 1;
            }
        }
        let mut out = [vec![0f64; n], vec![0f64; n]];
        let mut weight = vec![0f64; n];
        for (at, i, turned) in plan {
            let mid = marks[i].0 as f64;
            let before = if i > 0 { gap(i - 1) } else { 1.0 };
            let after = if i + 1 < marks.len() { gap(i) } else { 1.0 };
            let (before, after) = if turned { (after, before) } else { (before, after) };
            // which note it belongs to: its own voice, and how loud
            let t = (lines.back(at) / sr) as f32;
            let of = shape.pieces.partition_point(|p| p.from <= t).checked_sub(1).map(|i| shape.pieces[i]).filter(|p| t < p.to);
            let throat = of.map_or(1.0, |p| (p.formant as f64 / 12.0).exp2());
            let gain = of.map_or(1.0, |p| if p.gain <= -60.0 { 0.0 } else { 10f64.powf(p.gain as f64 / 20.0) });
            for k in (at - before).ceil().max(0.0) as usize..((at + after).ceil() as usize).min(n) {
                let d = k as f64 - at;
                let part = if d < 0.0 { -d / before } else { d / after };
                let w = 0.5 + 0.5 * (std::f64::consts::PI * part.min(1.0)).cos();
                let from = if turned { mid - d * throat } else { mid + d * throat };
                out[0][k] += between(&self.left, from) * w * gain;
                out[1][k] += between(&self.right, from) * w * gain;
                weight[k] += w;
            }
        }
        let mut sides = out.into_iter().zip([&self.left, &self.right]).map(|(new, old)| {
            let mut x: Vec<f32> = new.iter().zip(&weight).map(|(x, w)| (x / w.max(1.0)) as f32).collect();
            // where nothing was moved, the samples themselves
            let far = (0.03 * sr) as usize;
            let mut from = 0;
            for (a, b) in spans.iter().map(|s| (s.0 as usize, s.1 as usize)).chain([(n + far, n)]) {
                let to = a.saturating_sub(far).min(n);
                if from < to {
                    x[from..to].copy_from_slice(&old[from..to]);
                }
                from = b + far;
            }
            x
        });
        let (l, r) = (sides.next().unwrap_or_default(), sides.next().unwrap_or_default());
        Take::new(self.sr, l, r)
    }
}

/// The same as `place`, but if several can sound at once it goes where it is told.
pub fn put(pieces: &mut [Piece], i: usize, start: f32, end: f32, long: f32, kind: Kind) {
    if kind != Kind::Several {
        return place(pieces, i, start, end, long);
    }
    let wide = (end - start).clamp(SHORTEST, long);
    let start = start.clamp(0.0, long - wide);
    (pieces[i].start, pieces[i].end) = (start, start + wide);
}

/// Moves one of them. Those that it touches stay together with it, and give or
/// take its time.
pub fn place(pieces: &mut [Piece], i: usize, start: f32, end: f32, long: f32) {
    let near = |a: f32, b: f32| (a - b).abs() < 0.012;
    let old = pieces[i];
    let before = i.checked_sub(1).map(|k| pieces[k]);
    let after = pieces.get(i + 1).copied();
    let held = before.is_some_and(|b| near(b.end, old.start));
    let holds = after.is_some_and(|a| near(a.start, old.end));
    let low = before.map_or(0.0, |b| if held { b.start + SHORTEST } else { b.end });
    let high = after.map_or(long, |a| if holds { a.end - SHORTEST } else { a.start });
    if high - low < SHORTEST {
        return;
    }
    // the whole of it, or only one of its ends
    let (start, end) = if near(end - start, old.end - old.start) && !near(start, old.start) {
        let wide = (end - start).min(high - low);
        let start = start.clamp(low, high - wide);
        (start, start + wide)
    } else {
        let start = start.max(low).min(high - SHORTEST);
        (start, end.min(high).max(start + SHORTEST))
    };
    if held && start != old.start {
        pieces[i - 1].end = start;
    }
    if holds && end != old.end {
        pieces[i + 1].start = end;
    }
    (pieces[i].start, pieces[i].end) = (start, end);
}

/// Takes them to the nearest note of a scale: `mask` has a bit for each one from
/// `root`. `much`: how far on the way, from 0 to 1.
pub fn tune(pieces: &mut [Piece], melody: &Melody, which: &[usize], root: u8, mask: u16, much: f32) {
    for i in which {
        let Some(p) = pieces.get_mut(*i) else { continue };
        let Some(is) = melody.sounds(p) else { continue };
        let inside = |key: i32| mask >> (key - root as i32).rem_euclid(12) & 1 == 1;
        let near = (-7..=7).map(|k| is.round() as i32 + k).filter(|k| inside(*k)).min_by(|a, b| (*a as f32 - is).abs().total_cmp(&(*b as f32 - is).abs()));
        if let Some(near) = near {
            p.pitch = (p.pitch + (near as f32 - is) * much).clamp(-24.0, 24.0);
        }
    }
}

/// Seconds of the take at each step of the clip, and back.
pub struct Time<'a> {
    pub project: &'a Project,
    /// The step where the clip starts, and the second of the take that it has there.
    pub start: f32,
    pub offset: f32,
}

impl Time<'_> {
    pub fn second(&self, step: f32) -> f32 {
        let time = self.project.time();
        self.offset + (time.seconds((self.start + step) as f64) - time.seconds(self.start as f64)) as f32
    }
    pub fn step(&self, second: f32) -> f32 {
        let time = self.project.time();
        (time.step(time.seconds(self.start as f64) + (second - self.offset) as f64) - self.start as f64) as f32
    }
}

/// Takes the start of each one to the nearest of `grid` steps of the song.
/// `much`: how far on the way, from 0 to 1.
pub fn to_grid(pieces: &mut [Piece], which: &[usize], grid: f32, much: f32, kind: Kind, time: &Time, long: f32) {
    let mut which = which.to_vec();
    which.retain(|i| *i < pieces.len());
    which.sort_unstable();
    for i in which {
        let p = pieces[i];
        let step = time.step(p.start) + time.start;
        let to = time.second(step + ((step / grid).round() * grid - step) * much - time.start);
        // a hit gives its time to the one before, and a note keeps its own
        put(pieces, i, to, if kind == Kind::Hits { p.end } else { p.end + to - p.start }, long, kind);
    }
}

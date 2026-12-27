//! Recorded sound. A take never changes once it is made: clips say which part
//! of it sounds and where.

use crate::dsp::Resampler;
use crate::project::{Content, Project};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Samples that each value of `peaks` covers.
pub const PEAK: usize = 256;

#[derive(Debug)]
pub struct Take {
    pub sr: f32,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    /// For drawing it.
    pub peaks: Vec<f32>,
    /// Copies with half of the samples each, for playing it higher.
    octaves: OnceLock<Vec<Octave>>,
    /// Copies at the rate of the engine.
    rates: Mutex<Vec<Arc<Take>>>,
}

impl PartialEq for Take {
    fn eq(&self, other: &Self) -> bool {
        (self.sr, &self.left, &self.right) == (other.sr, &other.left, &other.right)
    }
}

pub type Octave = [Vec<f32>; 2];

/// Four points of a side, and the curve of Hermite through them.
fn curve(x: &[f32], i: usize, t: f32) -> f32 {
    let get = |i: usize| x.get(i).copied().unwrap_or(0.0);
    let (a, b, c, d) = (if i > 0 { get(i - 1) } else { 0.0 }, get(i), get(i + 1), get(i + 2));
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

impl Take {
    pub fn new(sr: f32, left: Vec<f32>, right: Vec<f32>) -> Self {
        let peaks = left.chunks(PEAK).zip(right.chunks(PEAK)).map(|(l, r)| l.iter().chain(r).fold(0f32, |m, x| m.max(x.abs()))).collect();
        Take { sr, left, right, peaks, octaves: OnceLock::new(), rates: Mutex::default() }
    }

    pub fn seconds(&self) -> f32 {
        self.left.len() as f32 / self.sr
    }

    /// The same sound with other samples per second. It is kept, so it only takes
    /// its time once: not for the thread of the audio.
    pub fn at_rate(this: &Arc<Take>, sr: f32) -> Arc<Take> {
        if (this.sr - sr).abs() < 0.5 {
            return this.clone();
        }
        let mut rates = this.rates.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(take) = rates.iter().find(|t| t.sr == sr) {
            return take.clone();
        }
        let (mut left, mut right) = (Vec::new(), Vec::new());
        let mut resampler = Resampler::whole(this.sr as f64 / sr as f64);
        let frames = this.left.iter().zip(&this.right).map(|(l, r)| [*l, *r]);
        for frame in frames.chain(std::iter::repeat_n([0.0; 2], resampler.late() as usize + 2)) {
            resampler.push(frame, |[l, r]| {
                left.push(l);
                right.push(r);
            });
        }
        let n = (this.left.len() as f64 * sr as f64 / this.sr as f64).ceil() as usize;
        for x in [&mut left, &mut right] {
            x.truncate(n);
        }
        let take = Arc::new(Take::new(sr, left, right));
        rates.push(take.clone());
        take
    }

    /// The nearest sample: at the rate of the engine, what was recorded comes
    /// out untouched.
    pub fn at(&self, seconds: f64) -> (f32, f32) {
        // not a half, where a rounding error would repeat one and skip another
        let i = seconds * self.sr as f64 + 0.5137;
        if i < 0.0 {
            return (0.0, 0.0);
        }
        let get = |x: &[f32]| x.get(i as usize).copied().unwrap_or(0.0);
        (get(&self.left), get(&self.right))
    }

    /// Between samples it follows a smooth curve through four of them.
    pub fn read(&self, seconds: f64) -> (f32, f32) {
        let at = seconds * self.sr as f64;
        if at < 0.0 || at >= self.left.len() as f64 {
            return (0.0, 0.0);
        }
        let (i, t) = (at as usize, at.fract() as f32);
        (curve(&self.left, i, t), curve(&self.right, i, t))
    }

    /// Makes the copies for `read_octave`. It takes its time: not for the
    /// thread of the audio.
    pub fn prepare(&self) {
        self.octaves.get_or_init(|| {
            let mut octaves: Vec<Octave> = Vec::new();
            for _ in 0..6 {
                let last = octaves.last().map_or([&self.left, &self.right], |[l, r]| [l, r]);
                if last[0].len() < 64 {
                    break;
                }
                let next = last.map(|x| halve(x));
                octaves.push(next);
            }
            octaves
        });
    }

    /// As `read`, from the copy that has half of the samples `octave` times.
    pub fn read_octave(&self, octave: usize, seconds: f64) -> [f32; 2] {
        let octaves = self.octaves.get().map_or(&[][..], |o| &o[..]);
        let octave = octave.min(octaves.len());
        let at = seconds * self.sr as f64 / (1u32 << octave) as f64;
        if at < 0.0 {
            return [0.0; 2];
        }
        let (i, t) = (at as usize, (at - at as usize as f64) as f32);
        match octave {
            0 => [curve(&self.left, i, t), curve(&self.right, i, t)],
            n => [curve(&octaves[n - 1][0], i, t), curve(&octaves[n - 1][1], i, t)],
        }
    }

    /// The pitch of what sounds after the attack, as a MIDI number with
    /// decimals, if it has one.
    pub fn pitch(&self) -> Option<f32> {
        let loudest = self.peaks.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?.0 * PEAK;
        let from = (loudest + (0.05 * self.sr) as usize).min(self.left.len().saturating_sub((0.15 * self.sr) as usize));
        let x: Vec<f32> = self.left.iter().zip(&self.right).skip(from).take((0.15 * self.sr) as usize).map(|(l, r)| l + r).collect();
        // YIN: how different it is from itself some samples later, compared with
        // the mean of the shorter delays
        let longest = ((self.sr / 40.0) as usize).min(x.len() / 2);
        let n = x.len() - longest;
        let mut sum = 0.0;
        let mut d = vec![1.0; longest];
        for lag in 1..longest {
            let diff: f32 = (0..n).map(|i| (x[i] - x[i + lag]).powi(2)).sum();
            sum += diff;
            d[lag] = if sum > 1e-9 { diff * lag as f32 / sum } else { 1.0 };
        }
        let shortest = (self.sr / 2000.0) as usize;
        let mut lag = (shortest.max(2)..longest.saturating_sub(1)).find(|&i| d[i] < 0.15)?;
        while lag + 2 < longest && d[lag + 1] < d[lag] {
            lag += 1;
        }
        let (a, b, c) = (d[lag - 1], d[lag], d[lag + 1]);
        let bend = a - 2.0 * b + c;
        let exact = lag as f32 + if bend > 1e-9 { 0.5 * (a - c) / bend } else { 0.0 };
        Some(69.0 + 12.0 * (self.sr / exact / 440.0).log2())
    }
}

/// Half of the samples, without what does not fit in them.
fn halve(x: &[f32]) -> Vec<f32> {
    const SIDE: isize = 23;
    let taps: Vec<f32> = (-SIDE..=SIDE).map(|n| {
        let t = n as f32 * std::f32::consts::PI;
        let sinc = if n == 0 { 0.5 } else { (t / 2.0).sin() / t };
        sinc * (0.42 + 0.5 * (t / (SIDE + 1) as f32).cos() + 0.08 * (2.0 * t / (SIDE + 1) as f32).cos())
    }).collect();
    let get = |i: isize| if i >= 0 { x.get(i as usize).copied().unwrap_or(0.0) } else { 0.0 };
    (0..x.len().div_ceil(2) as isize).map(|i| taps.iter().zip(-SIDE..).map(|(w, n)| w * get(2 * i + n)).sum()).collect()
}

pub type Takes = HashMap<String, Arc<Take>>;

/// Those that some clip or sampler uses.
pub fn used<'a>(project: &'a Project, takes: &'a Takes) -> impl Iterator<Item = (&'a String, &'a Arc<Take>)> {
    takes.iter().filter(|(name, _)| {
        project.modules.iter().any(|m| m.sample.as_ref() == Some(*name)) || project.modules.iter().flat_map(|m| &m.clips).any(|c| matches!(&c.content, Content::Audio(s) if s.take == **name))
    })
}

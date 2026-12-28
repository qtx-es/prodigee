//! Recorded sound. A take never changes once it is made: clips say which part
//! of it sounds and where.

use crate::dsp::Resampler;
use crate::project::{Content, Project};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

/// Samples that each value of `peaks` covers.
pub const PEAK: usize = 256;

/// How many copies there can be, each with half of the samples of the one before.
pub const COPIES: usize = 6;

/// Points around that `read_fine` looks at, and the places between two of them
/// that are calculated: in between, a line.
pub(crate) const WIDE: usize = 16;
const PLACES: usize = 256;

/// A sinc through a window of Kaiser.
static SINC: LazyLock<Vec<[f32; WIDE]>> = LazyLock::new(|| {
    let bessel = |x: f64| {
        let (mut sum, mut term) = (1.0, 1.0);
        for k in 1..30 {
            term *= (x / 2.0 / k as f64).powi(2);
            sum += term;
        }
        sum
    };
    (0..=PLACES).map(|p| {
        let mut row = [0f64; WIDE];
        for (i, y) in row.iter_mut().enumerate() {
            let x = i as f64 - (WIDE / 2 - 1) as f64 - p as f64 / PLACES as f64;
            let sinc = if x.abs() < 1e-9 { 1.0 } else { (x * std::f64::consts::PI).sin() / (x * std::f64::consts::PI) };
            let r = x / (WIDE / 2) as f64;
            *y = sinc * bessel(7.0 * (1.0 - r * r).max(0.0).sqrt()) / bessel(7.0);
        }
        let sum: f64 = row.iter().sum();
        row.map(|y| (y / sum) as f32)
    }).collect()
});

/// Between the two of the middle of `WIDE` whole samples.
#[inline]
pub(crate) fn fine(x: &[i16], t: f32) -> f32 {
    let t = t * PLACES as f32;
    let p = (t as usize).min(PLACES - 1);
    let t = t - p as f32;
    let mut sums = [0f32; 4];
    for ((x, a), b) in x.chunks_exact(4).zip(SINC[p].chunks_exact(4)).zip(SINC[p + 1].chunks_exact(4)) {
        for k in 0..4 {
            sums[k] += x[k] as f32 * (a[k] + (b[k] - a[k]) * t);
        }
    }
    sums.iter().sum()
}

#[derive(Debug)]
pub struct Take {
    pub sr: f32,
    /// The same one twice if it is mono.
    pub left: Side,
    pub right: Side,
    /// For drawing it.
    pub peaks: Vec<f32>,
    /// Copies with half of the samples each, for playing it higher.
    octaves: [OnceLock<Octave>; COPIES],
    /// Copies at the rate of the engine.
    rates: Mutex<Vec<Arc<Take>>>,
}

impl PartialEq for Take {
    fn eq(&self, other: &Self) -> bool {
        (self.sr, &self.left, &self.right) == (other.sr, &other.left, &other.right)
    }
}

/// The samples of the left or of the right, which can be the same ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Side(Arc<Vec<f32>>);

impl Side {
    fn new(x: Vec<f32>) -> Self {
        Side(Arc::new(x))
    }

    fn same(&self, other: &Side) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::ops::Deref for Side {
    type Target = Vec<f32>;
    fn deref(&self) -> &Vec<f32> {
        &self.0
    }
}

impl<'a> IntoIterator for &'a Side {
    type Item = &'a f32;
    type IntoIter = std::slice::Iter<'a, f32>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

pub type Octave = [Side; 2];

fn sides(left: Vec<f32>, right: Vec<f32>) -> Octave {
    let left = Side::new(left);
    [left.clone(), if *left == right { left } else { Side::new(right) }]
}

/// Four points of a side, and the curve of Hermite through them.
fn curve(x: &[f32], i: usize, t: f64) -> f64 {
    let get = |i: usize| x.get(i).copied().unwrap_or(0.0) as f64;
    let (a, b, c, d) = (if i > 0 { get(i - 1) } else { 0.0 }, get(i), get(i + 1), get(i + 2));
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

impl Take {
    pub fn new(sr: f32, left: Vec<f32>, right: Vec<f32>) -> Self {
        let peaks = left.chunks(PEAK).zip(right.chunks(PEAK)).map(|(l, r)| l.iter().chain(r).fold(0f32, |m, x| m.max(x.abs()))).collect();
        let [left, right] = sides(left, right);
        Take { sr, left, right, peaks, octaves: Default::default(), rates: Mutex::default() }
    }

    /// From what the engine gives.
    pub fn of(sr: f64, left: &[f64], right: &[f64]) -> Self {
        let [left, right] = [left, right].map(|x| x.iter().map(|x| *x as f32).collect());
        Take::new(sr as f32, left, right)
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
        let frames = this.left.iter().zip(&this.right).map(|(l, r)| [*l as f64, *r as f64]);
        for frame in frames.chain(std::iter::repeat_n([0.0; 2], resampler.late() as usize + 2)) {
            resampler.push(frame, |[l, r]| {
                left.push(l as f32);
                right.push(r as f32);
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
    pub fn at(&self, seconds: f64) -> (f64, f64) {
        // not a half, where a rounding error would repeat one and skip another
        let i = seconds * self.sr as f64 + 0.5137;
        if i < 0.0 {
            return (0.0, 0.0);
        }
        let get = |x: &[f32]| x.get(i as usize).copied().unwrap_or(0.0) as f64;
        (get(&self.left), get(&self.right))
    }

    /// Between samples it follows a smooth curve through four of them.
    pub fn read(&self, seconds: f64) -> (f64, f64) {
        let at = seconds * self.sr as f64;
        if at < 0.0 || at >= self.left.len() as f64 {
            return (0.0, 0.0);
        }
        let (i, t) = (at as usize, at.fract());
        (curve(&self.left, i, t), curve(&self.right, i, t))
    }

    /// Makes the copies for `read_octave`. It takes its time: not for the
    /// thread of the audio.
    pub fn prepare(&self) {
        self.prepare_up_to(COPIES);
    }

    /// Only the first ones, for what is not played much higher than it is.
    pub fn prepare_up_to(&self, copies: usize) {
        LazyLock::force(&SINC);
        for i in 0..copies.min(COPIES) {
            let last = match i {
                0 => [&self.left, &self.right],
                _ => self.octaves[i - 1].get().map(|[l, r]| [l, r]).expect("the one before is made first"),
            };
            if last[0].len() < 64 {
                break;
            }
            self.octaves[i].get_or_init(|| {
                let left = Side::new(halve(last[0]));
                [left.clone(), if last[0].same(last[1]) { left } else { Side::new(halve(last[1])) }]
            });
        }
    }

    /// The copy to read, if it exists, and how many times it was halved.
    fn copy(&self, octave: usize) -> ([&[f32]; 2], usize) {
        (0..octave.min(COPIES)).rev().find_map(|i| self.octaves[i].get().map(|[l, r]| ([&l[..], &r[..]], i + 1))).unwrap_or(([&self.left, &self.right], 0))
    }

    /// As `read`, from the copy that has half of the samples `octave` times.
    pub fn read_octave(&self, octave: usize, seconds: f64) -> [f64; 2] {
        let (copy, octave) = self.copy(octave);
        let at = seconds * self.sr as f64 / (1u32 << octave) as f64;
        if at < 0.0 {
            return [0.0; 2];
        }
        let (i, t) = (at as usize, at - at as usize as f64);
        copy.map(|x| curve(x, i, t))
    }

    /// The same, with all of its treble and without what it did not have. `at`
    /// in samples.
    pub fn read_fine(&self, octave: usize, at: f64) -> [f64; 2] {
        let (copy, octave) = self.copy(octave);
        let at = at / (1u32 << octave) as f64;
        if at < 0.0 {
            return [0.0; 2];
        }
        let (i, t) = (at as usize, (at - at as usize as f64) * PLACES as f64);
        let (p, t) = (t as usize, (t - t as usize as f64) as f32);
        let (a, b) = (&SINC[p], &SINC[(p + 1).min(PLACES)]);
        let mut w = [0f32; WIDE];
        for (w, (a, b)) in w.iter_mut().zip(a.iter().zip(b)) {
            *w = a + (b - a) * t;
        }
        copy.map(|x| {
            let from = (i + 1).wrapping_sub(WIDE / 2);
            if let Some(x) = x.get(from..from.wrapping_add(WIDE)) {
                // in four sums, which the processor does at once
                let mut sums = [0f32; 4];
                for (x, w) in x.chunks_exact(4).zip(w.chunks_exact(4)) {
                    for k in 0..4 {
                        sums[k] += x[k] * w[k];
                    }
                }
                return sums.iter().sum::<f32>() as f64;
            }
            w.iter().enumerate().map(|(k, w)| (i + 1 + k).checked_sub(WIDE / 2).and_then(|n| x.get(n)).copied().unwrap_or(0.0) * w).sum::<f32>() as f64
        })
    }

    /// Where something new sounds, in parts of the whole: it starts with 0. The
    /// more `keen`, from 0 to 1, the weaker the hits that count.
    pub fn onsets(&self, keen: f32) -> Vec<f32> {
        self.onsets_in(keen, 128)
    }

    /// The same, up to so many.
    pub fn onsets_in(&self, keen: f32, most_of_them: usize) -> Vec<f32> {
        const SIZE: usize = 1024;
        const HOP: usize = 256;
        let n = self.left.len();
        let mut last = vec![0.0f64; SIZE / 2];
        let mut flux = Vec::with_capacity(n / HOP + 1);
        for from in (0..n).step_by(HOP) {
            let mut re: Vec<f64> = (0..SIZE).map(|i| {
                let get = |x: &[f32]| (from + i).checked_sub(SIZE / 2).and_then(|i| x.get(i)).copied().unwrap_or(0.0) as f64;
                let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / SIZE as f64).cos();
                (get(&self.left) + get(&self.right)) * w
            }).collect();
            let mut im = vec![0.0; SIZE];
            crate::dsp::fft(&mut re, &mut im);
            // how much each band has grown, as the ear does: by proportion
            let mut sum = 0.0;
            for (i, old) in last.iter_mut().enumerate() {
                let now = (1.0 + 20.0 * re[i].hypot(im[i])).ln();
                sum += (now - *old).max(0.0);
                *old = now;
            }
            flux.push(sum / (SIZE / 2) as f64);
        }
        let most = flux.iter().copied().fold(1e-9, f64::max);
        let least = most * (0.5 - 0.47 * keen.clamp(0.0, 1.0) as f64);
        let gap = (0.045 * self.sr as f64 / HOP as f64) as usize;
        let mut found: Vec<f32> = vec![0.0];
        let mut before = 0;
        for i in 1..flux.len().saturating_sub(1) {
            let near = &flux[i.saturating_sub(6)..(i + 7).min(flux.len())];
            let mean = near.iter().sum::<f64>() / near.len() as f64;
            if flux[i] >= least && flux[i] > mean * 1.4 && near.iter().all(|x| *x <= flux[i]) && i > before + gap {
                before = i;
                // back to where the hit starts: the quietest point just before
                let at = i * HOP;
                let from = at.saturating_sub(SIZE / 2);
                let block = 32;
                let loud = |k: usize| self.left[k..(k + block).min(n)].iter().zip(&self.right[k..]).map(|(l, r)| l * l + r * r).sum::<f32>();
                let peak = (from..(at + SIZE / 2).min(n)).step_by(block).map(loud).fold(0.0, f32::max);
                let start = (from..(at + SIZE / 2).min(n)).step_by(block).find(|&k| loud(k) > peak * 0.03).unwrap_or(at);
                let part = start as f32 / n as f32;
                if part - found[found.len() - 1] > 0.02 * self.sr / n as f32 {
                    found.push(part);
                }
            }
        }
        found.truncate(most_of_them);
        found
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

/// Those that some clip or sampler uses and have to be kept with the song: not
/// those of the library.
pub fn used<'a>(project: &'a Project, takes: &'a Takes) -> impl Iterator<Item = (&'a String, &'a Arc<Take>)> {
    takes.iter().filter(|(name, _)| !name.starts_with(crate::library::MARK)).filter(|(name, _)| {
        project.modules.iter().any(|m| m.sample.as_ref() == Some(*name) || m.zones.iter().any(|z| z.take == **name)) || project.every_clip().any(|c| matches!(&c.content, Content::Audio(s) if s.take == **name || s.shape.as_ref().is_some_and(|x| x.take == **name) || s.versions.iter().any(|v| v.take == **name)))
    })
}

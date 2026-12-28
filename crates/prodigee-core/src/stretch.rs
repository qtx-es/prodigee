//! Changes how long a take lasts, or its pitch, each one without the other: a
//! phase vocoder that keeps together what belongs to each peak, and that starts
//! again at the hits so that they stay sharp.

use crate::dsp::fft;
use crate::take::Take;
use std::f64::consts::TAU;

const SIZE: usize = 4096;
const HOP: usize = SIZE / 8;

fn wrap(x: f64) -> f64 {
    x - (x / TAU).round() * TAU
}

/// `times` longer, with the same pitch.
fn longer(channels: [&[f32]; 2], times: f64) -> [Vec<f32>; 2] {
    let long = (channels[0].len() as f64 * times).round() as usize;
    warped(channels, 0, long, &|t| t / times)
}

/// The samples of a part of a sound whose time was changed: `back` says where
/// each moment was.
pub(crate) fn warped(channels: [&[f32]; 2], from: usize, to: usize, back: &dyn Fn(f64) -> f64) -> [Vec<f32>; 2] {
    let long = to - from;
    let window: Vec<f64> = (0..SIZE).map(|i| 0.5 - 0.5 * (TAU * i as f64 / SIZE as f64).cos()).collect();
    let half = SIZE / 2 + 1;
    // both sides together: the phases of one are those of the other plus their
    // difference, so that the image does not move
    let frame = |at: f64| -> ([Vec<f64>; 2], [Vec<f64>; 2]) {
        let start = at.round() as i64 - SIZE as i64 / 2;
        let get = |x: &[f32], i: usize| usize::try_from(start + i as i64).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0) as f64;
        let mut re: Vec<f64> = (0..SIZE).map(|i| get(channels[0], i) * window[i]).collect();
        let mut im: Vec<f64> = (0..SIZE).map(|i| get(channels[1], i) * window[i]).collect();
        fft(&mut re, &mut im);
        let mut sides = ([vec![0.0; half], vec![0.0; half]], [vec![0.0; half], vec![0.0; half]]);
        for k in 0..half {
            let m = (SIZE - k) % SIZE;
            let (lr, li) = ((re[k] + re[m]) * 0.5, (im[k] - im[m]) * 0.5);
            let (rr, ri) = ((im[k] + im[m]) * 0.5, (re[m] - re[k]) * 0.5);
            (sides.0[0][k], sides.1[0][k]) = (lr.hypot(li), li.atan2(lr));
            (sides.0[1][k], sides.1[1][k]) = (rr.hypot(ri), ri.atan2(rr));
        }
        sides
    };
    let mut out = [vec![0.0f64; long + 2 * SIZE], vec![0.0f64; long + 2 * SIZE]];
    let mut weight = vec![0.0f64; long + 2 * SIZE];
    let mut phase = vec![0.0f64; half];
    let mut turned = vec![0.0f64; half];
    let mut last: Option<Vec<f64>> = None;
    let mut quiet = 0.0;
    for k in 0..=(long + SIZE / 2) / HOP {
        let to = k * HOP;
        let at = back((from + to) as f64);
        let (mags, args) = frame(at);
        let mid: Vec<f64> = (0..half).map(|k| mags[0][k] + mags[1][k]).collect();
        // that of the louder side in each place
        let own = |mags: &[Vec<f64>; 2], args: &[Vec<f64>; 2], k: usize| if mags[0][k] >= mags[1][k] { args[0][k] } else { args[1][k] };
        // how much more there is than a moment ago
        let rise = last.as_ref().map_or(f64::INFINITY, |l| mid.iter().zip(l).map(|(a, b)| (a - b).max(0.0)).sum::<f64>() / l.iter().sum::<f64>().max(1e-9));
        let hit = rise > 0.5 && rise > quiet * 2.5;
        quiet = if rise.is_finite() { quiet * 0.8 + rise * 0.2 } else { 0.0 };
        if hit || last.is_none() {
            (0..half).for_each(|k| phase[k] = own(&mags, &args, k));
        } else {
            let (_, before) = {
                let (m, a) = frame(at - HOP as f64);
                let merged: Vec<f64> = (0..half).map(|k| if mags[0][k] >= mags[1][k] { a[0][k] } else { a[1][k] }).collect();
                (m, merged)
            };
            let now: Vec<f64> = (0..half).map(|k| own(&mags, &args, k)).collect();
            // each peak goes on as its pitch says, and what is around goes with it
            let peaks: Vec<usize> = (2..half - 2).filter(|&k| mid[k] > mid[k - 1] && mid[k] >= mid[k + 1] && mid[k] > mid[k - 2] && mid[k] >= mid[k + 2]).collect();
            turned.copy_from_slice(&phase);
            let next = |k: usize| {
                let own = TAU * k as f64 * HOP as f64 / SIZE as f64;
                turned[k] + own + wrap(now[k] - before[k] - own)
            };
            if peaks.is_empty() {
                (0..half).for_each(|k| phase[k] = next(k));
            } else {
                for (i, &p) in peaks.iter().enumerate() {
                    let from = if i == 0 { 0 } else { (peaks[i - 1] + p) / 2 + 1 };
                    let to = peaks.get(i + 1).map_or(half - 1, |n| (p + n) / 2);
                    let turn = next(p) - now[p];
                    (from..=to).for_each(|k| phase[k] = now[k] + turn);
                }
            }
        }
        // back to sound, both sides in one transform
        let (mut re, mut im) = (vec![0.0; SIZE], vec![0.0; SIZE]);
        for k in 0..half {
            let base = own(&mags, &args, k);
            let part = |s: usize| {
                let a = phase[k] + args[s][k] - base;
                (mags[s][k] * a.cos(), mags[s][k] * a.sin())
            };
            let ((lr, li), (rr, ri)) = (part(0), part(1));
            // the conjugate goes forward: the result comes conjugated
            (re[k], im[k]) = (lr - ri, -(li + rr));
            if k > 0 && k < SIZE / 2 {
                (re[SIZE - k], im[SIZE - k]) = (lr + ri, li - rr);
            }
        }
        fft(&mut re, &mut im);
        for i in 0..SIZE {
            let w = window[i] / SIZE as f64;
            if let Some(j) = (to + i).checked_sub(SIZE / 2).filter(|j| *j < weight.len()) {
                out[0][j] += re[i] * w;
                out[1][j] -= im[i] * w;
                weight[j] += window[i] * window[i];
            }
        }
        last = Some(mid);
    }
    out.map(|x| x.iter().zip(&weight).take(long).map(|(x, w)| (x / w.max(0.1)) as f32).collect())
}

impl Take {
    /// `times` longer, and its pitch moved by some semitones.
    pub fn stretched(&self, times: f64, semitones: f64) -> Take {
        let times = times.clamp(0.1, 10.0);
        let up = (semitones.clamp(-36.0, 36.0) / 12.0).exp2();
        let k = times * up;
        let [l, r] = if (k - 1.0).abs() < 1e-9 { [self.left.to_vec(), self.right.to_vec()] } else { longer([&self.left, &self.right], k) };
        if (up - 1.0).abs() < 1e-9 {
            return Take::new(self.sr, l, r);
        }
        // read faster: as if it had been recorded at another rate
        let fast = Take::new(self.sr * up as f32, l, r);
        let n = (self.left.len() as f64 * times).round() as usize;
        let at = Take::at_rate(&std::sync::Arc::new(fast), self.sr);
        let cut = |x: &[f32]| (0..n).map(|i| x.get(i).copied().unwrap_or(0.0)).collect();
        Take::new(self.sr, cut(&at.left), cut(&at.right))
    }

    pub fn reversed(&self) -> Take {
        let turn = |x: &[f32]| x.iter().rev().copied().collect();
        Take::new(self.sr, turn(&self.left), turn(&self.right))
    }

    /// As loud as it can be with its peak at so many decibels.
    pub fn normalized(&self, db: f32) -> Take {
        let peak = self.left.iter().chain(&self.right).fold(0f32, |m, x| m.max(x.abs()));
        let k = if peak > 0.0 { 10f32.powf(db / 20.0) / peak } else { 1.0 };
        let turn = |x: &[f32]| x.iter().map(|x| x * k).collect();
        Take::new(self.sr, turn(&self.left), turn(&self.right))
    }

    /// The tempo of a loop: the whole number of beats that is nearest to a usual one.
    pub fn tempo(&self, near: f32) -> f32 {
        let beats = (self.seconds() * near / 60.0).max(0.01).log2().round().exp2().max(1.0);
        beats * 60.0 / self.seconds().max(0.01)
    }
}

//! Dynamic bands that do not move as a whole: each frequency inside of them goes
//! down, or up, only when it jumps out itself.

use super::band::sections;
use super::{BANDS, EACH, active, has_gain};
use crate::dsp::{fft, pole, to_db};
use crate::engine::BLOCK;

const N: usize = 2048;
const HOP: usize = N / 4;
const BINS: usize = N / 2 + 1;

pub const LATE: usize = N - BLOCK;

pub fn is_spectral(p: &[f32]) -> bool {
    active(p) && p[12] > 0.5 && p[6].abs() > 0.05 && has_gain(p[1])
}

pub struct Spectral {
    window: Vec<f32>,
    before: [Vec<f32>; 2],
    after: [Vec<f32>; 2],
    at: usize,
    re: Vec<f32>,
    im: Vec<f32>,
    /// Of each band: how much of its range each frequency gets, and what it has.
    shape: Vec<f32>,
    moved: Vec<f32>,
    /// The parameters that the shapes were made with.
    made: [[f32; 5]; BANDS],
    level: Vec<f32>,
    sum: Vec<f32>,
    want: Vec<f32>,
}

impl Spectral {
    pub fn new() -> Self {
        let room = |n: usize| vec![0.0; n];
        Spectral {
            window: (0..N).map(|i| (std::f32::consts::PI * i as f32 / N as f32).sin()).collect(),
            before: [room(N), room(N)],
            after: [room(N), room(N)],
            at: 0,
            re: room(N),
            im: room(N),
            shape: room(BINS * BANDS),
            moved: room(BINS * BANDS),
            made: [[0.0; 5]; BANDS],
            level: room(BINS),
            sum: room(BINS + 1),
            want: room(BINS),
        }
    }

    pub fn clear(&mut self) {
        for line in self.before.iter_mut().chain(&mut self.after) {
            line.fill(0.0);
        }
        self.moved.fill(0.0);
    }

    /// `told` gets the farthest that each band moved something.
    pub fn tick(&mut self, x: &mut [[f32; BLOCK]; 2], p: &[f32], scale: f32, sr: f32, told: &mut [f32; BANDS]) {
        for (line, x) in self.before.iter_mut().zip(x.iter()) {
            line[self.at..self.at + BLOCK].copy_from_slice(x);
        }
        let next = (self.at + BLOCK) % N;
        if next.is_multiple_of(HOP) {
            self.frame(next, p, scale, sr, told);
        }
        for (line, x) in self.after.iter_mut().zip(x.iter_mut()) {
            let part = &mut line[next..next + BLOCK];
            x.copy_from_slice(part);
            part.fill(0.0);
        }
        self.at = next;
    }

    /// `first` is the oldest sample.
    fn frame(&mut self, first: usize, p: &[f32], scale: f32, sr: f32, told: &mut [f32; BANDS]) {
        for i in 0..N {
            let w = self.window[i];
            self.re[i] = self.before[0][(first + i) % N] * w;
            self.im[i] = self.before[1][(first + i) % N] * w;
        }
        fft(&mut self.re, &mut self.im);
        for (band, p) in p.as_chunks::<EACH>().0.iter().take(BANDS).enumerate() {
            let moved = &mut self.moved[band * BINS..][..BINS];
            if !is_spectral(p) {
                if told[band] != 0.0 {
                    moved.fill(0.0);
                    told[band] = 0.0;
                }
                continue;
            }
            let range = p[6] * scale;
            let shape = &mut self.shape[band * BINS..][..BINS];
            let now = [p[1], p[2], p[4], p[8], range.signum()];
            if now != self.made[band] {
                self.made[band] = now;
                let filters = sections(p, 12.0 * now[4]);
                for (k, s) in shape.iter_mut().enumerate() {
                    *s = (to_db(filters.at(k as f64 * sr as f64 / N as f64).size() as f32) / (12.0 * now[4])).clamp(-1.0, 1.0);
                }
            }
            let side = p[5] as usize;
            // a full sine is 0 dB
            const FULL: f32 = 4.0 / N as f32 / (4.0 / std::f32::consts::PI);
            for k in 0..BINS {
                let m = (N - k) % N;
                let (lr, li) = ((self.re[k] + self.re[m]) * 0.5, (self.im[k] - self.im[m]) * 0.5);
                let (rr, ri) = ((self.im[k] + self.im[m]) * 0.5, (self.re[m] - self.re[k]) * 0.5);
                let power = match side {
                    0 => (lr * lr + li * li).max(rr * rr + ri * ri),
                    1 => ((lr + rr).powi(2) + (li + ri).powi(2)) * 0.25,
                    2 => ((lr - rr).powi(2) + (li - ri).powi(2)) * 0.25,
                    3 => lr * lr + li * li,
                    _ => rr * rr + ri * ri,
                };
                self.level[k] = 10.0 * (power * FULL * FULL).max(1e-12).log10();
                self.sum[k + 1] = self.sum[k] + self.level[k];
            }
            let auto = p[13] > 0.5;
            for k in 0..BINS {
                let over = if auto {
                    // over what is around it, a third of an octave to each side
                    let (a, b) = ((k as f32 * 0.79) as usize, ((k as f32 * 1.26) as usize + 2).min(BINS));
                    let around = (self.sum[b] - self.sum[a]) / (b - a) as f32;
                    if self.level[k] < -85.0 { 0.0 } else { (self.level[k] - around - 5.0) / 8.0 }
                } else {
                    (self.level[k] - p[7]) / 10.0
                };
                self.want[k] = range * shape[k] * over.clamp(0.0, 1.0);
            }
            let hop = sr / HOP as f32;
            let (up, down) = (pole(0.006 * p[9], hop), pole(0.12 * p[10], hop));
            let mut far = 0f32;
            for k in 0..BINS {
                let near = (self.want[k.saturating_sub(1)] + 2.0 * self.want[k] + self.want[(k + 1).min(BINS - 1)]) * 0.25;
                // a peak keeps all that it needs
                let want = if near.abs() > self.want[k].abs() { near } else { self.want[k] };
                moved[k] += (want - moved[k]) * if want.abs() > moved[k].abs() { up } else { down };
                if moved[k].abs() > far.abs() {
                    far = moved[k];
                }
            }
            told[band] = far;
            for k in 0..BINS {
                if moved[k].abs() < 0.01 {
                    continue;
                }
                let m = (N - k) % N;
                let gain = 10f32.powf(moved[k] / 20.0);
                let (l, r) = ([(self.re[k] + self.re[m]) * 0.5, (self.im[k] - self.im[m]) * 0.5], [(self.im[k] + self.im[m]) * 0.5, (self.re[m] - self.re[k]) * 0.5]);
                let (l, r) = match side {
                    0 => (l.map(|x| x * gain), r.map(|x| x * gain)),
                    3 => (l.map(|x| x * gain), r),
                    4 => (l, r.map(|x| x * gain)),
                    _ => {
                        let part = |i: usize| {
                            let (mid, dif) = ((l[i] + r[i]) * 0.5, (l[i] - r[i]) * 0.5);
                            let (mid, dif) = if side == 1 { (mid * gain, dif) } else { (mid, dif * gain) };
                            (mid + dif, mid - dif)
                        };
                        let (a, b) = (part(0), part(1));
                        ([a.0, b.0], [a.1, b.1])
                    }
                };
                (self.re[k], self.im[k]) = (l[0] - r[1], l[1] + r[0]);
                if m != k {
                    (self.re[m], self.im[m]) = (l[0] + r[1], r[0] - l[1]);
                }
            }
        }
        // back: conjugated on both ways
        self.im.iter_mut().for_each(|x| *x = -*x);
        fft(&mut self.re, &mut self.im);
        for i in 0..N {
            // the squares of four windows add up to 2
            let w = self.window[i] / (2 * N) as f32;
            self.after[0][(first + i) % N] += self.re[i] * w;
            self.after[1][(first + i) % N] -= self.im[i] * w;
        }
    }
}

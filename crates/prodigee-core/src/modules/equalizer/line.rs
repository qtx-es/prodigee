//! The curve as one long filter: of linear phase, or with the phase of the analog
//! filters up to the end. A new one is made little by little while the last one
//! sounds.

use super::band::{Complex, Sections, sections, straight};
use super::{EACH, OUTPUT, active, gain_of};
use crate::dsp::{Convolver, fft};
use crate::engine::BLOCK;

/// The ways of the parameter `phase`.
pub const LIVE: usize = 0;
const NATURAL: usize = 2;
/// For each way: how long the filter is, and where its middle is.
const SHAPES: [(usize, usize); 5] = [(64, 0), (4096, 2048), (4096, 512), (1024, 512), (16384, 8192)];

pub fn late(phase: usize) -> usize {
    SHAPES[phase].1
}

pub struct Line {
    convolver: Convolver,
    way: usize,
    /// The parameters that it has, or is getting.
    made: Vec<f32>,
    scale: f32,
    done: usize,
    working: bool,
    bands: Vec<(usize, Sections)>,
    /// Two pairs of filters: what each side leaves of itself, and what goes from
    /// one to the other.
    re: [Vec<f32>; 2],
    im: [Vec<f32>; 2],
    /// Some band works in the middle or in the sides.
    crossed: bool,
}

const STEPS: usize = 32;

impl Line {
    pub fn new() -> Self {
        let most = SHAPES[4].0;
        let room = || [vec![0.0; most], vec![0.0; most]];
        Line { convolver: Convolver::new(most), way: LIVE, made: vec![0.0; OUTPUT], scale: 1.0, done: 0, working: false, bands: Vec::with_capacity(super::BANDS), re: room(), im: room(), crossed: false }
    }

    pub fn ready(&self) -> bool {
        self.convolver.ready
    }

    pub fn turn_to(&mut self, way: usize) {
        self.way = way;
        self.working = false;
        self.convolver.clear(SHAPES[way].0 / BLOCK);
    }

    /// What a frequency becomes: left to left, left to right, right to left and
    /// right to right.
    fn matrix(&self, freq: f64) -> [Complex; 4] {
        let none = Complex(0.0, 0.0);
        let mut m = [Complex::ONE, none, none, Complex::ONE];
        for (band, filters) in &self.bands {
            let p = &self.made[band * EACH..][..EACH];
            let h = if self.way == NATURAL { filters.at(freq) } else { Complex(straight(p, filters, freq), 0.0) };
            let (same, cross) = (h.plus(Complex::ONE).scaled(0.5), h.plus(Complex(-1.0, 0.0)).scaled(0.5));
            let b = match p[5] as usize {
                0 => {
                    m = m.map(|x| x.times(h));
                    continue;
                }
                1 => [same, cross, cross, same],
                2 => [same, cross.scaled(-1.0), cross.scaled(-1.0), same],
                3 => [h, none, none, Complex::ONE],
                _ => [Complex::ONE, none, none, h],
            };
            m = [
                m[0].times(b[0]).plus(m[1].times(b[2])),
                m[0].times(b[1]).plus(m[1].times(b[3])),
                m[2].times(b[0]).plus(m[3].times(b[2])),
                m[2].times(b[1]).plus(m[3].times(b[3])),
            ];
        }
        m
    }

    /// Goes on with the next filter, if the parameters changed.
    pub fn step(&mut self, p: &[f32], sr: f32) {
        let (n, middle) = SHAPES[self.way];
        if !self.working {
            // those of the dynamic part are not here
            let fixed = |i: usize| i % EACH < 6 || i % EACH == 8;
            let scale = p[super::SCALE];
            if self.convolver.ready && scale == self.scale && self.made.iter().zip(p).enumerate().all(|(i, (a, b))| a == b || !fixed(i)) {
                return;
            }
            self.made.copy_from_slice(&p[..OUTPUT]);
            self.scale = scale;
            self.bands.clear();
            for (i, band) in p[..OUTPUT].as_chunks::<EACH>().0.iter().enumerate().filter(|(_, b)| active(*b)) {
                self.bands.push((i, sections(band, gain_of(band, scale))));
            }
            self.crossed = self.bands.iter().any(|(i, _)| matches!(self.made[i * EACH + 5] as usize, 1 | 2));
            (self.working, self.done) = (true, 0);
        }
        let part = n / 2 / STEPS;
        match self.done {
            0..STEPS => {
                let from = self.done * part;
                for k in from..from + part + (self.done == STEPS - 1) as usize {
                    let m = self.matrix(k as f64 * sr as f64 / n as f64);
                    // where the middle of the filter goes
                    let turn = -std::f64::consts::TAU * (k * middle % n) as f64 / n as f64;
                    let turn = Complex(turn.cos(), turn.sin());
                    let m = m.map(|x| x.times(turn));
                    for (pair, (a, b)) in [(m[0], m[3]), (m[2], m[1])].into_iter().enumerate() {
                        // two real filters in one: a + ib, and conjugated to come back
                        let (re, im) = (&mut self.re[pair], &mut self.im[pair]);
                        if k == 0 || k == n / 2 {
                            (re[k], im[k]) = (a.0 as f32, -b.0 as f32);
                        } else {
                            (re[k], im[k]) = ((a.0 - b.1) as f32, -(a.1 + b.0) as f32);
                            (re[n - k], im[n - k]) = ((a.0 + b.1) as f32, (a.1 - b.0) as f32);
                        }
                    }
                }
            }
            STEPS => fft(&mut self.re[0][..n], &mut self.im[0][..n]),
            now if now == STEPS + 1 => {
                if self.crossed {
                    fft(&mut self.re[1][..n], &mut self.im[1][..n]);
                } else {
                    self.re[1][..n].fill(0.0);
                    self.im[1][..n].fill(0.0);
                }
            }
            _ => {
                let parts = n / BLOCK;
                let each = parts.div_ceil(16);
                let from = (self.done - STEPS - 2) * each;
                for part in from..(from + each).min(parts) {
                    let mut taps = [[0.0; BLOCK]; 4];
                    for i in 0..BLOCK {
                        let at = part * BLOCK + i;
                        let w = window(at, n, middle) / n as f32;
                        taps[0][i] = self.re[0][at] * w;
                        taps[1][i] = -self.im[0][at] * w;
                        taps[2][i] = self.re[1][at] * w;
                        taps[3][i] = -self.im[1][at] * w;
                    }
                    self.convolver.load(part, &taps, self.crossed);
                }
                if from + each >= parts {
                    self.convolver.change();
                    self.working = false;
                    return;
                }
            }
        }
        self.done += 1;
    }

    pub fn tick(&mut self, x: &mut [[f32; BLOCK]; 2]) {
        self.convolver.tick(x);
    }
}

/// The ends of the filter fade away.
fn window(at: usize, n: usize, middle: usize) -> f32 {
    use std::f32::consts::{PI, TAU};
    if middle == n / 2 {
        let t = TAU * at as f32 / n as f32;
        return 0.42 - 0.5 * t.cos() + 0.08 * (2.0 * t).cos();
    }
    // what goes before is short, and what rings after it is long
    let (up, down) = (middle * 3 / 4, n / 4);
    if at < up {
        0.5 - 0.5 * (PI * at as f32 / up as f32).cos()
    } else if at >= n - down {
        0.5 - 0.5 * (PI * (n - at) as f32 / down as f32).cos()
    } else {
        1.0
    }
}

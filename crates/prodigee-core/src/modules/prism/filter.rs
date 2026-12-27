//! The filters of Prism, for one side of the sound.

use super::osc::tanh;
use crate::dsp::{Delay, Svf, SvfCoef};
use std::f64::consts::PI;

pub const TYPES: &[&str] = &["off", "ladder", "lp24", "lp12", "bp", "hp", "notch", "comb", "disperse"];

pub struct FilterCoef {
    kind: usize,
    svf: SvfCoef,
    flat: SvfCoef,
    q: f64,
    /// Of the ladder: gain of a stage, and of the four with the feedback.
    g: f64,
    k: f64,
    delay: f64,
    drive: f64,
}

impl FilterCoef {
    pub fn new(kind: usize, cutoff: f64, reso: f64, drive: f64, sr: f64) -> Self {
        let cutoff = cutoff.clamp(20.0, 20000.0);
        let reso = reso.clamp(0.0, 1.0);
        let q = if kind == 8 { 0.5 + 3.5 * reso } else { 0.6 * 40f64.powf(reso) };
        let g = (PI * cutoff / sr).tan();
        FilterCoef { kind, svf: SvfCoef::new(cutoff, q, sr), flat: SvfCoef::new(cutoff, 0.6, sr), q, g: g / (1.0 + g), k: 4.15 * reso, delay: sr / cutoff - 1.0, drive }
    }
}

pub struct Filter {
    svf: [Svf; 6],
    stages: [f64; 4],
    comb: Delay,
    damp: f64,
}

impl Filter {
    pub fn new(sr: f64) -> Self {
        Filter { svf: Default::default(), stages: [0.0; 4], comb: Delay::new((sr / 20.0) as usize), damp: 0.0 }
    }

    pub fn clear(&mut self, c: &FilterCoef) {
        self.svf = Default::default();
        self.stages = [0.0; 4];
        if c.kind == 7 {
            self.comb.clear();
        }
        self.damp = 0.0;
    }

    pub fn tick(&mut self, x: f64, c: &FilterCoef) -> f64 {
        if c.kind == 0 {
            return x;
        }
        let x = if c.drive > 1.001 { tanh(x * c.drive) } else { x };
        let y = match c.kind {
            1 => {
                // four stages of a transistor ladder. The feedback has no delay: it
                // is solved for this same sample, and then the input saturates
                let g = c.g;
                let s = &mut self.stages;
                let held = (1.0 - g) * (((s[0] * g + s[1]) * g + s[2]) * g + s[3]);
                let g4 = g * g * g * g;
                let mut y = tanh((x * (1.0 + 0.5 * c.k) - c.k * held) / (1.0 + c.k * g4));
                for s in s {
                    let v = (y - *s) * g;
                    y = v + *s;
                    *s = y + v;
                }
                return y * 1.3;
            }
            2 => {
                let y = self.svf[0].tick(x, &c.flat).0;
                self.svf[1].tick(y, &c.svf).0
            }
            3 => self.svf[0].tick(x, &c.svf).0,
            4 => self.svf[0].tick(x, &c.svf).1 / c.q.max(1.0),
            5 => self.svf[0].tick(x, &c.svf).2,
            6 => {
                let (low, _, high) = self.svf[0].tick(x, &c.svf);
                low + high
            }
            7 => {
                let back = self.comb.read_smooth(c.delay);
                self.damp += (back - self.damp) * 0.6;
                let k = c.k / 4.15;
                let y = tanh((x + self.damp * k * 0.985) * 0.5) * 2.0;
                self.comb.push(y);
                return y * (1.0 - 0.5 * k);
            }
            _ => {
                // each one turns the phase without touching the level: the attack
                // opens into a chirp
                return self.svf.iter_mut().fold(x, |x, svf| {
                    let (low, _, high) = svf.tick(x, &c.svf);
                    2.0 * (low + high) - x
                });
            }
        };
        // the peak of the resonance saturates instead of hurting
        tanh(y * 0.5) * 2.0
    }
}

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Dry, Noise, Quad, Svf, SvfCoef, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::f64::consts::TAU;

const TYPES: &[&str] = &["off", "low 12", "low 24", "band", "high 12", "high 24", "notch"];

crate::params! {
    a_type: choice("Type", "Filter A", TYPES, 2),
    a_cutoff: log("Cutoff", "Filter A", 20.0, 20000.0, 1200.0, "Hz"),
    a_reso: lin("Reso", "Filter A", 0.0, 1.0, 0.2, ""),
    a_lfo: lin("LFO", "Filter A", -5.0, 5.0, 0.0, "oct"),
    a_env: lin("Env", "Filter A", -5.0, 5.0, 0.0, "oct"),
    b_type: choice("Type", "Filter B", TYPES, 0),
    b_cutoff: log("Cutoff", "Filter B", 20.0, 20000.0, 200.0, "Hz"),
    b_reso: lin("Reso", "Filter B", 0.0, 1.0, 0.2, ""),
    b_lfo: lin("LFO", "Filter B", -5.0, 5.0, 0.0, "oct"),
    b_env: lin("Env", "Filter B", -5.0, 5.0, 0.0, "oct"),
    route: choice("Route", "Output", &["serial", "parallel"], 0),
    drive: lin("Drive", "Output", 0.0, 30.0, 0.0, "dB"),
    level: lin("Level", "Output", -24.0, 24.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
    shape: choice("Shape", "LFO", &["sine", "triangle", "saw", "square", "random", "smooth"], 0),
    sync: choice("Sync", "LFO", &["free", "1/16", "1/8t", "1/8", "1/4", "1/2", "1 bar", "2 bars", "4 bars", "8 bars"], 0),
    rate: log("Rate", "LFO", 0.02, 30.0, 0.5, "Hz"),
    spread: lin("Spread", "LFO", 0.0, 0.5, 0.0, ""),
    attack: log("Attack", "Envelope", 0.0005, 0.5, 0.005, "s"),
    release: log("Release", "Envelope", 0.01, 3.0, 0.15, "s"),
    sense: lin("Sense", "Envelope", -24.0, 24.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "filter",
    title: "Moving Filter",
    about: "Two filters that move, in a row or side by side, at four times the sample rate. The LFO (free or in time with the song, with its two sides apart by `spread`) and the envelope, which follows how loud the sound is, push each cutoff up or down by so many octaves. For an auto-wah, `a_env` 2 to 3 with band or low 24; for sweeps of four bars, `a_lfo` with sync; for rhythm on a pad, square or saw at 1/8. With something in `sidechain`, the envelope follows that.",
    color: [44, 96, 108],
    params: PARAMS,
    inputs: &[audio("in"), audio("sidechain")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |_| Box::new(Filter { quad: Quad::default(), dry: Dry::new(Quad::LATE), states: Default::default(), phase: 0.0, random: [0.0; 2], noise: Noise::new(0x5eed), wave: [0.0; 2], env: 0.0, cutoffs: [[0.0; 2]; 2] }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Slow sweep", group: "In time", params: "a_type=low_24 a_cutoff=900 a_reso=0.35 a_lfo=2 sync=4_bars spread=0.08" },
    Preset { name: "Chopped pad", group: "In time", params: "a_type=low_24 a_cutoff=700 a_reso=0.3 a_lfo=2.2 shape=saw sync=1/8 drive=4 level=-1" },
    Preset { name: "Steps at random", group: "In time", params: "a_type=band a_cutoff=1000 a_reso=0.55 a_lfo=2 shape=random sync=1/16 spread=0.25 level=15 mix=0.8" },
    Preset { name: "Auto-wah", group: "Follows", params: "a_type=band a_cutoff=450 a_reso=0.5 a_env=2.6 attack=0.004 release=0.18 level=14" },
    Preset { name: "Opens with the hit", group: "Follows", params: "a_type=low_24 a_cutoff=500 a_reso=0.25 a_env=3.5 attack=0.001 release=0.12 drive=5" },
    Preset { name: "Vowels", group: "Still", params: "a_type=band a_cutoff=620 a_reso=0.6 a_lfo=0.5 b_type=band b_cutoff=1350 b_reso=0.64 b_lfo=-0.7 route=parallel rate=0.25 shape=smooth level=19" },
    Preset { name: "Old radio", group: "Still", params: "a_type=high_24 a_cutoff=380 a_reso=0.35 b_type=low_24 b_cutoff=2800 b_reso=0.4 drive=14 level=1" },
];

fn quality(reso: f64) -> f64 {
    0.707 * 24f64.powf(reso)
}

/// Decibels of a filter, for drawing it.
pub fn response(kind: usize, cutoff: f64, reso: f64, freq: f64) -> f64 {
    let (w, k) = (freq / cutoff.max(1.0), 1.0 / quality(reso));
    let below = ((1.0 - w * w).powi(2) + (k * w).powi(2)).max(1e-12);
    let flat = ((1.0 - w * w).powi(2) + (w / 0.707).powi(2)).max(1e-12);
    let power = match kind {
        0 => 1.0,
        1 => 1.0 / below,
        2 => 1.0 / below / flat,
        3 => (k * w).powi(2) / below,
        4 => w.powi(4) / below,
        5 => w.powi(8) / below / flat,
        _ => (1.0 - w * w).powi(2) / below,
    };
    to_db(power.sqrt())
}

struct Filter {
    quad: Quad,
    dry: Dry,
    /// Of each filter, each side: two in a row.
    states: [[[Svf; 2]; 2]; 2],
    phase: f64,
    /// The last value at random, and the one before.
    random: [f64; 2],
    noise: Noise,
    wave: [f64; 2],
    env: f64,
    cutoffs: [[f64; 2]; 2],
}

impl Processor for Filter {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        const PART: usize = 16;
        let g = |i: P| p[i as usize];
        let steps = [0.0, 1.0, 4.0 / 3.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0][g(P::sync) as usize];
        let rate = if steps > 0.0 { 1.0 / (steps * cx.step_seconds) } else { g(P::rate) };
        if steps > 0.0 && cx.playing {
            // the cutoffs always fall in the same place of the song
            let now = (cx.from / steps).fract();
            if now < self.phase - 0.5 {
                self.random = [self.noise.tick(), self.random[0]];
            }
            self.phase = now;
        }
        let shape = g(P::shape) as usize;
        let (l, r) = inputs.audio(0);
        let key = inputs.audio(if inputs.get(1).is_some() { 1 } else { 0 });
        let mut fine = self.quad.up(l, r);
        let sr = cx.sr * 4.0;
        let (attack, release) = (pole(g(P::attack), cx.sr), pole(g(P::release), cx.sr));
        let sense = db(g(P::sense)) * 2.0;
        let drive = 10f64.powf(g(P::drive) / 20.0);
        let driving = g(P::drive) > 0.05;
        let types = [g(P::a_type) as usize, g(P::b_type) as usize];
        let parallel = g(P::route) > 0.5;
        // the corners of the waves take a moment, so that they do not click
        let round = pole(0.0015, cx.sr / PART as f64);
        for from in (0..BLOCK).step_by(PART) {
            for i in from..from + PART {
                let level = key.0[i].abs().max(key.1[i].abs()) * sense;
                self.env += (level.min(1.5) - self.env) * if level > self.env { attack } else { release };
            }
            let next = self.phase + rate * PART as f64 / cx.sr;
            if next >= 1.0 {
                self.random = [self.noise.tick(), self.random[0]];
            }
            self.phase = next.fract();
            for c in 0..2 {
                let x = (self.phase + c as f64 * g(P::spread)).fract();
                let wave = match shape {
                    0 => (x * TAU).sin(),
                    1 => 1.0 - 4.0 * (x - 0.5).abs(),
                    2 => 1.0 - 2.0 * x,
                    3 => if x < 0.5 { 1.0 } else { -1.0 },
                    4 => self.random[0],
                    _ => self.random[1] + (self.random[0] - self.random[1]) * x * x * (3.0 - 2.0 * x),
                };
                self.wave[c] += (wave - self.wave[c]) * round;
            }
            let coefs: [[SvfCoef; 2]; 2] = std::array::from_fn(|f| {
                let q = &p[5 * f..];
                std::array::from_fn(|c| {
                    let cutoff = (q[1] * (q[3] * self.wave[c] + q[4] * self.env).exp2()).clamp(16.0, 21000.0);
                    self.cutoffs[f][c] = cutoff;
                    SvfCoef::new(cutoff, quality(q[2]), sr)
                })
            });
            let second: [[SvfCoef; 2]; 2] = std::array::from_fn(|f| self.cutoffs[f].map(|cutoff| SvfCoef::new(cutoff, 0.707, sr)));
            for c in 0..2 {
                for x in &mut fine[c][from * 4..(from + PART) * 4] {
                    let mut pass = |f: usize, x: f64| {
                        let [one, two] = &mut self.states[f][c];
                        let (low, band, high) = one.tick(x, &coefs[f][c]);
                        match types[f] {
                            0 => x,
                            1 => low,
                            2 => two.tick(low, &second[f][c]).0,
                            3 => band / quality(p[5 * f + 2]),
                            4 => high,
                            5 => two.tick(high, &second[f][c]).2,
                            _ => low + high,
                        }
                    };
                    if driving {
                        *x = (*x * drive).tanh() / drive.sqrt();
                    }
                    *x = if parallel && types[0] > 0 && types[1] > 0 {
                        (pass(0, *x) + pass(1, *x)) * 0.5
                    } else {
                        let y = pass(0, *x);
                        pass(1, y)
                    };
                }
            }
        }
        let y = self.quad.down(&fine);
        let (level, mix) = (db(g(P::level)), g(P::mix));
        let out = &mut out[0];
        for i in 0..BLOCK {
            let x = self.dry.tick(l[i], r[i]);
            (out.l[i], out.r[i]) = (x[0] + (y[0][i] * level - x[0]) * mix, x[1] + (y[1][i] * level - x[1]) * mix);
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        let [[a, b], [c, d]] = self.cutoffs;
        said[..6].copy_from_slice(&[a, b, c, d, self.wave[0], self.env]);
    }
}

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin};
use crate::dsp::{Biquad, BiquadState, Delay, Dry, Langevin, Magnet, Noise, Quad, Ramp, db, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

crate::params! {
    speed: choice("Speed", "Tape", &["3.75 ips", "7.5 ips", "15 ips", "30 ips"], 2),
    drive: lin("Drive", "Tape", -6.0, 24.0, 4.0, "dB"),
    bias: lin("Bias", "Tape", 0.0, 1.0, 0.75, ""),
    bump: lin("Head bump", "Tape", 0.0, 1.0, 0.5, ""),
    wear: lin("Wear", "Tape", 0.0, 1.0, 0.15, ""),
    wow: lin("Wow", "Transport", 0.0, 1.0, 0.15, ""),
    flutter: lin("Flutter", "Transport", 0.0, 1.0, 0.15, ""),
    hiss: lin("Hiss", "Transport", -90.0, -30.0, -90.0, "dB"),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

/// Each side of the filter of what the head loses.
const SIDE: usize = 32;
/// Where the head reads when the speed is right.
const REST: usize = 120;
const LATE: usize = Quad::LATE + SIDE + REST;

pub static SPEC: Spec = Spec {
    kind: "tape",
    title: "Tape Machine",
    about: "A tape recorder, from its physics: the hysteresis of the tape (Jiles and Atherton) at four times the sample rate, what is lost by the gap of the head, its distance and the thickness of the tape, the bump of the lows, and a motor that is not perfect. Slower `speed` is darker and with a lower bump. With little `bias` it gets rough. `wear` separates the tape from the head: fewer highs. On a group or the whole mix, drive 2 to 6 with wow and flutter near 0; it tames peaks and keeps the level. With high wow and flutter, an old cassette.",
    color: [104, 74, 58],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| LATE,
    plugin: None,
    build: |sr| {
        Langevin::get();
        Box::new(Tape {
            quad: Quad::default(),
            dry: Dry::new(LATE),
            magnets: Default::default(),
            taps: [0.0; SIDE + 1],
            made: [f64::NAN; 2],
            past: [[0.0; 4 * SIDE + 2]; 2],
            at: 0,
            bump: Default::default(),
            lines: [Delay::new((sr * 0.02) as usize), Delay::new((sr * 0.02) as usize)],
            turn: [0.0, 0.3, 0.7],
            drift: 0.0,
            drift_to: 0.0,
            noise: Noise::new(0x7a9e),
            hiss: [0.0; 2],
            gain: Ramp::default(),
        })
    },
};

const PRESETS: &[Preset] = &[
    Preset { name: "Studio, 30 ips", group: "Mix", params: "speed=30_ips drive=4 bias=0.85 bump=0.4 wear=0 wow=0.02 flutter=0.03" },
    Preset { name: "Studio, 15 ips", group: "Mix", params: "speed=15_ips drive=5 bias=0.8 bump=0.6 wear=0.05 wow=0.03 flutter=0.05" },
    Preset { name: "Drums to tape", group: "Tracks", params: "speed=15_ips drive=9 bias=0.7 bump=0.8 wear=0.1 wow=0.02 flutter=0.05" },
    Preset { name: "Under bias", group: "Tracks", params: "speed=7.5_ips drive=10 bias=0.25 bump=0.5 wear=0.1 wow=0.1 flutter=0.15" },
    Preset { name: "Home recorder", group: "Old", params: "speed=7.5_ips drive=8 bias=0.6 bump=0.7 wear=0.35 wow=0.3 flutter=0.3 hiss=-68" },
    Preset { name: "Worn cassette", group: "Old", params: "speed=3.75_ips drive=10 bias=0.5 bump=0.6 wear=0.6 wow=0.65 flutter=0.5 hiss=-58" },
];

struct Tape {
    quad: Quad,
    dry: Dry,
    magnets: [Magnet; 2],
    /// The filter is symmetric: from the middle to a side.
    taps: [f64; SIDE + 1],
    /// Speed and wear for which it was made.
    made: [f64; 2],
    past: [[f64; 4 * SIDE + 2]; 2],
    at: usize,
    bump: [[BiquadState; 2]; 2],
    lines: [Delay; 2],
    turn: [f64; 3],
    drift: f64,
    drift_to: f64,
    noise: Noise,
    hiss: [f64; 2],
    gain: Ramp,
}

impl Tape {
    /// What is lost at each frequency, for a gap, a distance and a thickness of
    /// the tape: the formulas of Bertram, "Theory of Magnetic Recording".
    fn make(&mut self, speed: f64, wear: f64, sr: f64) {
        // inches to micrometers
        let speed_um = speed * 25_400.0;
        let (gap, thick, far) = (2.5, 6.0, 0.2 + 9.0 * wear * wear);
        let lost = |freq: f64| {
            let k = TAU * freq / speed_um;
            let gap = if k * gap / 2.0 < 1e-4 { 1.0 } else { ((k * gap / 2.0).sin() / (k * gap / 2.0)).abs() };
            let depth = if k * thick < 1e-3 { 1.0 } else { (1.0 - (-k * thick).exp()) / (k * thick) };
            // a machine is set up to give back what a new tape loses
            let new = {
                let d = if k * thick < 1e-3 { 1.0 } else { (1.0 - (-k * thick).exp()) / (k * thick) };
                1.0 / (d * (-k * 0.2).exp()).max(0.12)
            };
            (-k * far).exp() * depth * gap * new
        };
        const N: usize = 64;
        let mut wanted = [0.0; N];
        for (i, w) in wanted.iter_mut().enumerate() {
            *w = lost((i as f64 + 0.5) / N as f64 * sr / 2.0);
        }
        for (n, tap) in self.taps.iter_mut().enumerate() {
            let sum: f64 = wanted.iter().enumerate().map(|(i, w)| w * (std::f64::consts::PI * (i as f64 + 0.5) / N as f64 * n as f64).cos()).sum();
            let hann = 0.5 + 0.5 * (std::f64::consts::PI * n as f64 / (SIDE + 1) as f64).cos();
            *tap = sum / N as f64 * hann;
        }
    }
}

impl Processor for Tape {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let speed = [3.75, 7.5, 15.0, 30.0][g(P::speed) as usize];
        let wear = (g(P::wear) * 100.0).round() / 100.0;
        if self.made != [speed, wear] {
            self.make(speed, wear, cx.sr);
            self.made = [speed, wear];
        }
        let free = 0.35 + 0.6 * g(P::bias);
        let (mix, level) = (g(P::mix), db(g(P::level)));
        // the bump follows the speed, with a dip over it
        let low = 3.6 * speed;
        let bump = [Biquad::peak(low.max(25.0), 1.1, g(P::bump) * 4.0, cx.sr), Biquad::peak((low * 2.2).max(50.0), 1.2, -g(P::bump) * 1.6, cx.sr)];
        let (l, r) = inputs.audio(0);
        let table = Langevin::get();
        let mut fine = self.quad.up(l, r);
        let mut gains = [0.0; BLOCK];
        gains.iter_mut().zip(self.gain.to(10f64.powf(g(P::drive) / 20.0), BLOCK)).for_each(|(g, new)| *g = new);
        // what drags less gives less for a small signal
        let make = 1.0 / (free + (1.0 - free) * 0.35);
        for (x, magnet) in fine.iter_mut().zip(&mut self.magnets) {
            for (i, x) in x.iter_mut().enumerate() {
                let gain = gains[i / 4];
                *x = magnet.tick(*x * gain, free, table) * make / gain;
            }
        }
        let y = self.quad.down(&fine);

        // the motor: it goes around, it slips, and it also drifts by itself
        self.drift_to = (self.drift_to + self.noise.tick() * 0.12).clamp(-1.0, 1.0) * 0.995;
        let wow = g(P::wow).powi(2) * 0.0011 * cx.sr;
        let flutter = g(P::flutter).powi(2) * 0.00011 * cx.sr;
        let steps = [0.55 * (speed / 15.0).sqrt(), 6.1 * (speed / 15.0).sqrt(), 14.7 * (speed / 15.0).sqrt()].map(|f| f / cx.sr);
        let slow = pole(0.25, cx.sr);
        let hiss = if g(P::hiss) <= -89.5 { 0.0 } else { 10f64.powf(g(P::hiss) / 20.0) * 2.0 };
        let soft = pole(1.0 / (TAU * 7000.0), cx.sr);
        const N: usize = 2 * SIDE + 1;
        let out = &mut out[0];
        for i in 0..BLOCK {
            for (t, s) in self.turn.iter_mut().zip(steps) {
                *t = (*t + s).fract();
            }
            self.drift += (self.drift_to - self.drift) * slow;
            let turn = self.turn.map(|t| (t * TAU).sin());
            let moved = (turn[0] * 0.7 + self.drift * 0.6) * wow + (turn[1] * 0.7 + turn[2] * 0.3) * flutter;
            let place = (REST as f64 + moved).max(2.0);
            let x = self.dry.tick(l[i], r[i]);
            let mut wet = [0.0; 2];
            for c in 0..2 {
                self.hiss[c] += (self.noise.tick() - self.hiss[c]) * soft;
                let past = &mut self.past[c];
                past[self.at] = y[c][i] + self.hiss[c] * hiss;
                past[self.at + N] = past[self.at];
                let past = &past[self.at + 1..self.at + 1 + N];
                let mut sum = past[SIDE] * self.taps[0];
                for n in 1..=SIDE {
                    sum += (past[SIDE - n] + past[SIDE + n]) * self.taps[n];
                }
                self.lines[c].push(sum);
                let read = self.lines[c].read_smooth(place);
                let y = bump[0].tick(&mut self.bump[c][0], read);
                wet[c] = bump[1].tick(&mut self.bump[c][1], y);
            }
            self.at = (self.at + 1) % N;
            out.l[i] = x[0] + (wet[0] * level - x[0]) * mix;
            out.r[i] = x[1] + (wet[1] * level - x[1]) * mix;
        }
    }
}

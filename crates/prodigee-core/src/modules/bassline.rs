use super::voices::*;
use super::waves::{Cycle, WAVES, wrap};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const SHAPES: &[&str] = &["saw", "square", "pulse", "triangle", "sine", "saw and sub"];

crate::params! {
    wave: choice("Wave", "Oscillator", SHAPES, 0),
    oct: whole("Octave", "Oscillator", -2.0, 2.0, 0.0, ""),
    mix: lin("Osc mix", "Oscillator", 0.0, 1.0, 0.5, ""),
    noise: lin("Noise", "Oscillator", 0.0, 1.0, 0.0, ""),
    detune: lin("Detune", "Oscillator", 0.0, 50.0, 8.0, "ct"),
    lfo_pitch: lin("LFO", "Oscillator", 0.0, 1.0, 0.0, ""),
    fm: lin("FM env", "Oscillator", 0.0, 1.0, 0.0, ""),
    semi: whole("Osc 2 semi", "Oscillator", -24.0, 24.0, 0.0, "st"),
    drive: lin("Drive", "Filter", 0.0, 30.0, 6.0, "dB"),
    cutoff: log("Freq", "Filter", 20.0, 18000.0, 500.0, "Hz"),
    reso: lin("Reso", "Filter", 0.0, 1.0, 0.3, ""),
    env: lin("Env", "Filter", -8.0, 8.0, 3.0, "oct"),
    kbd: lin("Key", "Filter", 0.0, 1.0, 0.3, ""),
    lfo_filter: lin("LFO", "Filter", 0.0, 1.0, 0.0, ""),
    a_attack: log("Attack", "Amp", 0.001, 10.0, 0.002, "s"),
    a_decay: log("Decay", "Amp", 0.005, 20.0, 0.8, "s"),
    a_sustain: lin("Sustain", "Amp", 0.0, 1.0, 0.7, ""),
    a_release: log("Release", "Amp", 0.005, 20.0, 0.1, "s"),
    a_vel: lin("Vel", "Amp", 0.0, 1.0, 0.4, ""),
    chorus: lin("Amount", "Chorus", 0.0, 1.0, 0.0, ""),
    chorus_rate: log("Rate", "Chorus", 0.05, 8.0, 0.7, "Hz"),
    chorus_spread: lin("Spread", "Chorus", 0.0, 1.0, 1.0, ""),
    delay: lin("Amount", "Delay", 0.0, 1.0, 0.0, ""),
    delay_time: choice("Time", "Delay", SYNCS, 8),
    delay_back: lin("Feedback", "Delay", 0.0, 0.95, 0.35, ""),
    ping: choice("Ping pong", "Delay", &["off", "on"], 1),
    lfo_sync: choice("Sync", "LFO", SYNCS, 0),
    lfo_rate: log("Rate", "LFO", 0.05, 50.0, 5.0, "Hz"),
    lfo_shape: choice("Shape", "LFO", SLOW, 0),
    attack: log("Attack", "Envelope", 0.001, 10.0, 0.001, "s"),
    decay: log("Decay", "Envelope", 0.005, 20.0, 0.3, "s"),
    sustain: lin("Sustain", "Envelope", 0.0, 1.0, 0.1, ""),
    release: log("Release", "Envelope", 0.005, 20.0, 0.2, "s"),
    vel: lin("Vel", "Envelope", 0.0, 1.0, 0.4, ""),
    porta: log("Slide", "Play", 0.001, 2.0, 0.04, "s"),
    retrig: choice("Retrig", "Play", &["off", "on"], 0),
    range: whole("Bend", "Play", 0.0, 24.0, 2.0, "st"),
    wheel: lin("Wheel", "Play", 0.0, 1.0, 0.0, ""),
    level: lin("Level", "Play", -60.0, 6.0, -6.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Round", group: "Basses", params: "wave=triangle semi=-12 cutoff=700 env=1.5 drive=9 a_sustain=0.8" },
    Preset { name: "Fat saws", group: "Basses", params: "detune=14 cutoff=380 env=3.2 reso=0.25 drive=10 chorus=0.35" },
    Preset { name: "Rave", group: "Basses", params: "wave=square cutoff=180 reso=0.8 env=5 decay=0.18 sustain=0 drive=14 a_decay=0.4 a_sustain=0.3 porta=0.06" },
    Preset { name: "Sub and click", group: "Basses", params: "wave=sine fm=0.35 decay=0.03 sustain=0 cutoff=2500 env=0 drive=3 a_sustain=1" },
    Preset { name: "Hollow", group: "Basses", params: "wave=pulse semi=7 mix=0.35 cutoff=450 env=2.4 decay=0.5 reso=0.45" },
    Preset { name: "Dub echo", group: "Basses", params: "wave=saw_and_sub cutoff=250 env=2 decay=0.25 delay=0.35 delay_back=0.5 a_decay=0.4 a_sustain=0.2" },
    Preset { name: "Wobble", group: "Basses", params: "wave=saw detune=20 cutoff=220 env=0 reso=0.5 lfo_filter=0.75 lfo_sync=1/8T drive=14 a_sustain=1" },
    Preset { name: "Knock", group: "Basses", params: "wave=sine oct=-1 fm=0.7 decay=0.08 sustain=0 cutoff=5000 env=0 a_decay=0.35 a_sustain=0 noise=0.08" },
];

pub static SPEC: Spec = Spec {
    kind: "bassline",
    title: "Mono Bass",
    about: "One voice made for basses: two oscillators of the same `wave`, the second one `semi` away, into a driven ladder filter, a chorus and a delay. `fm` gives the start of the note a bite, because the envelope makes one oscillator move the other. Notes that overlap slide, and with `retrig` they also start the envelopes again. The wheel brings vibrato.",
    color: [58, 60, 66],
    params: PARAMS,
    inputs: &[cv("cutoff_cv"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |sr| {
        std::sync::LazyLock::force(&WAVES);
        Box::new(Bassline {
            keys: Keys::new(1),
            phase: [0.0; 3],
            amp: Adsr::default(),
            env: Adsr::default(),
            slow: Slow::new(2),
            noise: Noise::new(8),
            ladder: Ladder::default(),
            loud: 0.0,
            quad: Quad::default(),
            chorus: Delay::new((sr * 0.05) as usize),
            turn: 0.0,
            lines: std::array::from_fn(|_| Delay::new((sr * 3.0) as usize)),
            damp: [0.0; 2],
            level: Ramp::default(),
        })
    },
};

/// Four poles in a row whose resonance saturates, solved without delay.
#[derive(Default, Clone, Copy)]
pub struct Ladder([f64; 4]);

impl Ladder {
    /// `g` is the tangent of the cutoff over `1 + g`, and `k` goes up to 4.
    pub fn tick(&mut self, x: f64, g: f64, k: f64) -> f64 {
        let h = 1.0 - g;
        let s = &mut self.0;
        let rest = h * (s[3] + g * (s[2] + g * (s[1] + g * s[0])));
        let g4 = g * g * g * g;
        let y = (x * (1.0 + 0.6 * k) - k * rest) / (1.0 + k * g4);
        let mut u = y.tanh();
        for s in s.iter_mut() {
            let v = (u - *s) * g;
            let y = v + *s;
            *s = y + v;
            u = y;
        }
        u
    }

    pub fn coef(freq: f64, sr: f64) -> f64 {
        let g = (std::f64::consts::PI * (freq / sr).clamp(0.0001, 0.45)).tan();
        g / (1.0 + g)
    }
}

struct Bassline {
    keys: Keys,
    phase: [f64; 3],
    amp: Adsr,
    env: Adsr,
    slow: Slow,
    noise: Noise,
    ladder: Ladder,
    loud: f64,
    quad: Quad,
    chorus: Delay,
    turn: f64,
    lines: [Delay; 2],
    damp: [f64; 2],
    level: Ramp,
}

impl Processor for Bassline {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let fast = cx.sr * 4.0;
        let mode = if g(P::retrig) > 0.5 { Mode::Retrig } else { Mode::Legato };
        let slow = self.slow.follow(g(P::lfo_shape) as usize, g(P::lfo_sync), g(P::lfo_rate), cx);
        let amp = adsr(&p[P::a_attack as usize..], fast);
        let env = adsr(&p[P::attack as usize..], fast);
        let wheel = (g(P::wheel) + cx.wheel).min(1.0);
        let shape = g(P::wave) as usize;
        let drive = db(g(P::drive));
        let mut fine: Fine = [[0.0; BLOCK * 4]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let level = self.amp.level;
                if self.keys.hear(&cx.notes[next], 1, mode, |_| level).is_some() {
                    self.amp.trigger();
                    self.env.trigger();
                    // the slide is only between notes that touch
                    if level < 1e-3 {
                        self.keys.keys[0].pitch = self.keys.keys[0].target;
                        self.phase = [0.0; 3];
                    }
                }
                next += 1;
            }
            self.keys.slide(g(P::porta), cx.sr);
            let key = self.keys.keys[0];
            if !key.gate && self.amp.level < 1e-6 {
                continue;
            }
            let hard = 1.0 - g(P::vel) + g(P::vel) * key.vel;
            let bite = g(P::fm) * g(P::fm) * 6.0 * hard;
            let pitch = key.pitch + g(P::oct) * 12.0 + cx.bend * g(P::range) / 2.0 + inputs.cv(1) + slow * (g(P::lfo_pitch).powi(3) * 12.0 + wheel * 0.5);
            let apart = g(P::detune) / 200.0;
            let dt = [hertz(pitch - apart) / fast, hertz(pitch + g(P::semi) + apart) / fast, hertz(pitch - 12.0) / fast].map(|d| d.min(0.12));
            let mips = dt.map(|d| Cycle::mip(d, 1.0));
            let octaves = self.env.level * g(P::env) * hard + (key.pitch - 60.0) / 12.0 * g(P::kbd) + slow * g(P::lfo_filter) * 3.0 + inputs.cv(0) * 4.0;
            let cut = Ladder::coef((g(P::cutoff) * octaves.exp2()).clamp(20.0, 20000.0), fast);
            let k = g(P::reso) * 4.1;
            let mix = g(P::mix);
            let gains = [(1.0 - mix).min(0.5) * 2.0, mix.min(0.5) * 2.0];
            let loud = 1.0 - g(P::a_vel) + g(P::a_vel) * key.vel;
            let step = (loud - self.loud) / (PART * 4) as f64;
            let read = |o: usize, phase: f64| match shape {
                0 | 5 => WAVES[0].read(mips[o], phase),
                1 => WAVES[1].read(mips[o], phase),
                2 => 0.6 * (WAVES[0].read(mips[o], phase) - WAVES[0].read(mips[o], wrap(phase + 0.2))),
                3 => WAVES[2].read(mips[o], phase),
                _ => (phase * TAU).sin(),
            };
            for y in &mut fine[0][from * 4..(from + PART) * 4] {
                let e = self.env.tick(key.gate, &env);
                let two = read(1, self.phase[1]);
                let one = read(0, wrap(self.phase[0] + two * bite * e / TAU));
                let mut x = one * gains[0] + two * gains[1];
                if shape == 5 {
                    x = x * 0.7 + WAVES[1].read(mips[2], self.phase[2]) * 0.6;
                }
                x += self.noise.tick() * g(P::noise);
                for (phase, dt) in self.phase.iter_mut().zip(dt) {
                    *phase = wrap(*phase + dt);
                }
                let z = self.ladder.tick(x * 0.4 * drive, cut, k);
                self.loud += step;
                *y = z * self.amp.tick(key.gate, &amp) * self.loud * 0.5;
            }
        }
        let [x, _] = self.quad.down(&fine);
        let time = (1.0 / rate(g(P::delay_time), 3.0, cx) * cx.sr).clamp(40.0, cx.sr * 2.9);
        let ping = g(P::ping) > 0.5;
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = x[i];
            self.turn = wrap(self.turn + g(P::chorus_rate) / cx.sr);
            self.chorus.push(x);
            let at = |k: f64| (0.011 + 0.004 * ((self.turn + k) * TAU).sin()) * cx.sr;
            let (a, b) = (self.chorus.read_smooth(at(0.0)), self.chorus.read_smooth(at(0.5)));
            let k = g(P::chorus);
            let wide = g(P::chorus_spread) * 0.5;
            let mut y = [x + k * (a * (0.5 + wide) + b * (0.5 - wide)), x + k * (a * (0.5 - wide) + b * (0.5 + wide))].map(|y| y / (1.0 + 0.5 * k));
            if g(P::delay) > 0.0 {
                let old = [0, 1].map(|s| self.lines[s].read_smooth(time));
                for s in 0..2 {
                    let from = if ping { old[1 - s] } else { old[s] };
                    self.damp[s] += (from - self.damp[s]) * 0.4;
                    let new = if ping && s == 1 { 0.0 } else { y[s] };
                    self.lines[s].push(new + self.damp[s] * g(P::delay_back));
                }
                y = [y[0] + old[0] * g(P::delay), y[1] + old[1] * g(P::delay)];
            }
            (out[0].l[i], out[0].r[i]) = (y[0] * level, y[1] * level);
        }
    }
}

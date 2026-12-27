use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Delay};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::{PI, TAU};

crate::params! {
    mode: choice("Mode", "Modulation", &["chorus", "ensemble", "flanger", "phaser", "vibrato", "tremolo"], 0),
    rate: log("Rate", "Modulation", 0.02, 12.0, 0.6, "Hz"),
    depth: lin("Depth", "Modulation", 0.0, 1.0, 0.5, ""),
    center: lin("Center", "Modulation", 0.0, 1.0, 0.4, ""),
    feedback: lin("Feedback", "Modulation", -0.95, 0.95, 0.0, ""),
    stages: choice("Stages", "Modulation", &["4", "6", "8", "12"], 1),
    spread: lin("Spread", "Output", 0.0, 1.0, 0.5, ""),
    low_cut: log("Low cut", "Output", 10.0, 800.0, 10.0, "Hz"),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.5, ""),
}

pub static SPEC: Spec = Spec {
    kind: "modulation",
    title: "Modulation",
    about: "Chorus, ensemble (three voices with two movements each, as in string machines), flanger, phaser with 4 to 12 stages, vibrato and tremolo. `center` is where the delay or the notches move around, `spread` how different the sides are, and `low_cut` keeps the lows out of it, for basses.",
    color: [84, 58, 110],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Modulation { lines: [(); 2].map(|_| Delay::new((sr * 0.05) as usize)), turn: 0.0, fast: 0.0, pass: [[0.0; 12]; 2], back: [0.0; 2], cut: Default::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Eighties chorus", group: "Chorus", params: "mode=chorus rate=0.55 depth=0.5 center=0.35 spread=1 mix=0.5" },
    Preset { name: "String machine", group: "Chorus", params: "mode=ensemble rate=0.6 depth=0.55 center=0.4 spread=0.8 mix=0.8" },
    Preset { name: "Wide bass", group: "Chorus", params: "mode=chorus rate=0.3 depth=0.35 spread=1 low_cut=250 mix=0.4" },
    Preset { name: "Jet", group: "Flanger", params: "mode=flanger rate=0.12 depth=0.9 center=0.3 feedback=0.75 spread=0.3 mix=0.5" },
    Preset { name: "Hollow", group: "Flanger", params: "mode=flanger rate=0.25 depth=0.5 center=0.5 feedback=-0.7 spread=0.6 mix=0.5" },
    Preset { name: "Slow phase", group: "Phaser", params: "mode=phaser rate=0.15 depth=0.7 center=0.45 feedback=0.5 stages=6 spread=0.4 mix=0.5" },
    Preset { name: "Electric piano", group: "Phaser", params: "mode=phaser rate=0.9 depth=0.5 center=0.4 feedback=0.2 stages=4 spread=0.2 mix=0.5" },
    Preset { name: "Old tape", group: "Others", params: "mode=vibrato rate=1.1 depth=0.2 spread=0 mix=1" },
    Preset { name: "From side to side", group: "Others", params: "mode=tremolo rate=3.5 depth=0.6 spread=1 mix=1" },
];

struct Modulation {
    lines: [Delay; 2],
    turn: f64,
    fast: f64,
    pass: [[f64; 12]; 2],
    back: [f64; 2],
    cut: [BiquadState; 2],
}

impl Processor for Modulation {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let mode = g(P::mode) as usize;
        let (depth, center, spread) = (g(P::depth), g(P::center), g(P::spread));
        // a loop of a delay without filters would go on for ever
        let feedback = g(P::feedback) * if mode == 2 || mode == 3 { 1.0 } else { 0.0 };
        let stages = [4, 6, 8, 12][g(P::stages) as usize];
        let mix = g(P::mix);
        let step = g(P::rate) / cx.sr;
        let cut = Biquad::highpass(g(P::low_cut), 0.707, cx.sr);
        let ms = cx.sr / 1000.0;
        let wave = |turn: f64| (turn * TAU).sin();
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            self.turn = (self.turn + step).fract();
            self.fast = (self.fast + 9.3 * step).fract();
            for (c, x) in [l[i], r[i]].into_iter().enumerate() {
                let turn = self.turn + c as f64 * spread * if mode == 5 { 0.5 } else { 0.25 };
                let high = cut.tick(&mut self.cut[c], x);
                let low = x - high;
                let y = match mode {
                    0 | 1 | 4 => {
                        self.lines[c].push(high);
                        let line = &self.lines[c];
                        match mode {
                            0 => {
                                let around = 4.0 + 16.0 * center;
                                let far = depth * (around - 1.0).min(4.0);
                                let voice = |t: f64| line.read_smooth((around + far * wave(t)) * ms);
                                (voice(turn) + voice(turn + 0.5)) * 0.707
                            }
                            1 => {
                                let around = 5.0 + 12.0 * center;
                                let voice = |t: f64| line.read_smooth((around + depth * (3.2 * wave(turn + t) + 0.45 * wave(self.fast + t))) * ms);
                                (voice(0.0) + voice(1.0 / 3.0) + voice(2.0 / 3.0)) * 0.577
                            }
                            // deep enough for the same pitch at any rate
                            _ => line.read_smooth((6.0 + 5.0 * depth * (1.0 / (1.0 + g(P::rate) * 0.8)) * wave(turn)) * ms),
                        }
                    }
                    2 => {
                        let around = 0.3 + 6.0 * center * center;
                        let far = around * depth * 0.95;
                        let y = self.lines[c].read_smooth(((around + far * wave(turn)) * ms).max(1.0));
                        self.lines[c].push(high + (y * feedback).clamp(-4.0, 4.0));
                        y
                    }
                    3 => {
                        let freq = 200.0 * 20f64.powf(center) * 2f64.powf(2.2 * depth * wave(turn));
                        let t = (PI * (freq / cx.sr).min(0.45)).tan();
                        let k = (t - 1.0) / (t + 1.0);
                        let mut y = high + self.back[c] * feedback;
                        for (n, state) in self.pass[c][..stages].iter_mut().enumerate() {
                            // not all at the same place, as in the ones of glass and light
                            let k = (k + (n as f64 / stages as f64 - 0.5) * 0.08).clamp(-0.995, 0.9);
                            let new = k * y + *state;
                            *state = y - k * new;
                            y = new;
                        }
                        self.back[c] = y.clamp(-4.0, 4.0);
                        y
                    }
                    _ => high * (1.0 - depth * (0.5 + 0.5 * wave(turn))),
                };
                // half and half is where the notches are deepest
                let y = if mode <= 1 || mode == 2 || mode == 3 {
                    let (dry, wet) = (((1.0 - mix) * 2.0).min(1.0), (mix * 2.0).min(1.0));
                    (high * dry + y * wet) * (1.0 - 0.29 * dry * wet)
                } else {
                    high + (y - high) * mix
                };
                if c == 0 { out.l[i] = low + y } else { out.r[i] = low + y }
            }
        }
    }
}

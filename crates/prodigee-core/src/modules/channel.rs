use crate::catalog::{Place, Spec, Track, audio, choice, lin, log};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const SWITCH: &[&str] = &["off", "on"];
pub const SENDS: usize = 8;

crate::params! {
    gain: lin("Gain", "Input", -18.0, 18.0, 0.0, "dB"),
    phase: choice("Phase", "Input", &["normal", "inverted"], 0),
    comp_on: choice("On", "Compressor", SWITCH, 0),
    comp_attack: choice("Attack", "Compressor", &["normal", "fast"], 0),
    comp_threshold: lin("Thresh", "Compressor", -50.0, 0.0, -18.0, "dB"),
    comp_ratio: log("Ratio", "Compressor", 1.0, 20.0, 3.0, ":1"),
    comp_release: log("Release", "Compressor", 0.05, 4.0, 0.2, "s"),
    comp_makeup: lin("Makeup", "Compressor", 0.0, 24.0, 0.0, "dB"),
    gate_on: choice("On", "Gate", SWITCH, 0),
    gate_threshold: lin("Thresh", "Gate", -70.0, 0.0, -45.0, "dB"),
    gate_range: lin("Range", "Gate", 0.0, 60.0, 40.0, "dB"),
    gate_hold: log("Hold", "Gate", 0.005, 2.0, 0.05, "s"),
    gate_release: log("Release", "Gate", 0.01, 4.0, 0.15, "s"),
    hpf_on: choice("HPF", "Filters", SWITCH, 0),
    lpf_on: choice("LPF", "Filters", SWITCH, 0),
    hpf: log("HPF", "Filters", 20.0, 3000.0, 80.0, "Hz"),
    lpf: log("LPF", "Filters", 200.0, 20000.0, 15000.0, "Hz"),
    eq_on: choice("EQ", "EQ", SWITCH, 1),
    hf_bell: choice("HF", "HF", &["shelf", "bell"], 0),
    hf: lin("Gain", "HF", -18.0, 18.0, 0.0, "dB"),
    hf_freq: log("Freq", "HF", 1500.0, 16000.0, 8000.0, "Hz"),
    hmf: lin("Gain", "HMF", -18.0, 18.0, 0.0, "dB"),
    hmf_freq: log("Freq", "HMF", 600.0, 7000.0, 2500.0, "Hz"),
    hmf_q: log("Q", "HMF", 0.4, 6.0, 1.0, ""),
    lmf: lin("Gain", "LMF", -18.0, 18.0, 0.0, "dB"),
    lmf_freq: log("Freq", "LMF", 200.0, 2500.0, 500.0, "Hz"),
    lmf_q: log("Q", "LMF", 0.4, 6.0, 1.0, ""),
    lf_bell: choice("LF", "LF", &["shelf", "bell"], 0),
    lf: lin("Gain", "LF", -18.0, 18.0, 0.0, "dB"),
    lf_freq: log("Freq", "LF", 30.0, 450.0, 100.0, "Hz"),
    send1: lin("1", "Sends", -60.0, 6.0, -60.0, "dB"),
    send2: lin("2", "Sends", -60.0, 6.0, -60.0, "dB"),
    send3: lin("3", "Sends", -60.0, 6.0, -60.0, "dB"),
    send4: lin("4", "Sends", -60.0, 6.0, -60.0, "dB"),
    send5: lin("5", "Sends", -60.0, 6.0, -60.0, "dB"),
    send6: lin("6", "Sends", -60.0, 6.0, -60.0, "dB"),
    send7: lin("7", "Sends", -60.0, 6.0, -60.0, "dB"),
    send8: lin("8", "Sends", -60.0, 6.0, -60.0, "dB"),
    width: lin("Width", "Fader", 0.0, 1.0, 1.0, ""),
    pan: lin("Pan", "Fader", -1.0, 1.0, 0.0, ""),
    level: lin("Level", "Fader", -60.0, 12.0, 0.0, "dB"),
    mute: choice("Mute", "Fader", SWITCH, 0),
    solo: choice("Solo", "Fader", SWITCH, 0),
}

pub static SPEC: Spec = Spec {
    kind: "channel",
    title: "Mix Channel",
    about: "A channel of the mixing desk. It goes to the master by itself, without a cable: only connect the sound to its `in`. In order: input gain, compressor, gate, filters, four band EQ, fader, pan, and eight sends after the fader (-60 is off) that come out at out.send1 to out.send8. `sidechain` makes the compressor obey another sound. Sections with `_on` do nothing while they are off. One channel per instrument, called as it with _ch at the end: bass, bass_ch.",
    color: [66, 70, 78],
    params: PARAMS,
    inputs: &[audio("in"), audio("sidechain")],
    outputs: &[],
    track: Track::None,
    place: Place::Desk,
    // the sound and the sends
    buses: 1 + SENDS,
    presets: &[],
    sampler: false,
    latency: |_| 0,
    build: |_| Box::new(Channel::default()),
};

pub const SOLO: usize = P::solo as usize;

#[derive(Default)]
struct Channel {
    comp: Squash,
    /// Decibels that the gate takes away, and the seconds left before it closes.
    gate: f32,
    hold: f32,
    filters: [[BiquadState; 6]; 2],
    left: Ramp,
    right: Ramp,
    sends: [Ramp; SENDS],
}

impl Processor for Channel {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let on = |i: P| p[i as usize] > 0.5;
        let input = db(g(P::gain)) * if on(P::phase) { -1.0 } else { 1.0 };
        let (l, r) = inputs.audio(0);
        let mut x = [l.map(|x| x * input), r.map(|x| x * input)];

        if on(P::comp_on) {
            let key = if inputs.get(1).is_some() { inputs.audio(1) } else { (&x[0], &x[1]) };
            let levels: [f32; BLOCK] = std::array::from_fn(|i| key.0[i].abs().max(key.1[i].abs()));
            let attack = pole(if on(P::comp_attack) { 0.001 } else { 0.015 }, cx.sr);
            let release = pole(g(P::comp_release), cx.sr);
            let makeup = db(g(P::comp_makeup));
            for (i, level) in levels.into_iter().enumerate() {
                let gain = self.comp.tick(level, g(P::comp_threshold), g(P::comp_ratio), attack, release) * makeup;
                x[0][i] *= gain;
                x[1][i] *= gain;
            }
        } else {
            self.comp.down = 0.0;
        }

        if on(P::gate_on) {
            let (open, close) = (pole(0.001, cx.sr), pole(g(P::gate_release), cx.sr));
            let threshold = db(g(P::gate_threshold));
            for i in 0..BLOCK {
                if x[0][i].abs().max(x[1][i].abs()) >= threshold {
                    self.hold = g(P::gate_hold);
                }
                self.hold -= 1.0 / cx.sr;
                let (want, speed) = if self.hold > 0.0 { (0.0, open) } else { (g(P::gate_range), close) };
                self.gate += (want - self.gate) * speed;
                let gain = 10f32.powf(-self.gate / 20.0);
                x[0][i] *= gain;
                x[1][i] *= gain;
            }
        } else {
            self.gate = 0.0;
        }

        let eq = on(P::eq_on);
        let end = |bell: P, side: f32, at: P, boost: P| {
            if on(bell) { Biquad::peak(g(at), 0.8, g(boost), cx.sr) } else { Biquad::shelf(side, g(at), g(boost), cx.sr) }
        };
        let used = |boost: P| eq && g(boost).abs() > 0.05;
        let bands = [
            on(P::hpf_on).then(|| Biquad::highpass(g(P::hpf), 0.707, cx.sr)),
            on(P::lpf_on).then(|| Biquad::lowpass(g(P::lpf), 0.707, cx.sr)),
            used(P::hf).then(|| end(P::hf_bell, -1.0, P::hf_freq, P::hf)),
            used(P::hmf).then(|| Biquad::peak(g(P::hmf_freq), g(P::hmf_q), g(P::hmf), cx.sr)),
            used(P::lmf).then(|| Biquad::peak(g(P::lmf_freq), g(P::lmf_q), g(P::lmf), cx.sr)),
            used(P::lf).then(|| end(P::lf_bell, 1.0, P::lf_freq, P::lf)),
        ];
        for (x, states) in x.iter_mut().zip(&mut self.filters) {
            for (band, state) in bands.iter().zip(states) {
                match band {
                    Some(band) => x.iter_mut().for_each(|x| *x = band.tick(state, *x)),
                    None => *state = BiquadState::default(),
                }
            }
        }

        let quiet = on(P::mute) || (cx.soloing && !on(P::solo));
        let level = if quiet { 0.0 } else { db(g(P::level)) };
        let pan = g(P::pan);
        let narrow = (1.0 - g(P::width)) * 0.5;
        let left = self.left.to(level * (1.0 - pan).min(1.0), BLOCK);
        let right = self.right.to(level * (1.0 + pan).min(1.0), BLOCK);
        let [main, sends @ ..] = out else { return };
        for (i, (left, right)) in left.zip(right).enumerate() {
            let (l, r) = (x[0][i], x[1][i]);
            main.l[i] = (l + (r - l) * narrow) * left;
            main.r[i] = (r + (l - r) * narrow) * right;
        }
        for (n, (send, ramp)) in sends.iter_mut().zip(&mut self.sends).enumerate() {
            for (i, gain) in ramp.to(db(p[P::send1 as usize + n]), BLOCK).enumerate() {
                send.l[i] = main.l[i] * gain;
                send.r[i] = main.r[i] * gain;
            }
        }
    }

    fn reduction(&self) -> f32 {
        self.comp.down + self.gate
    }
}

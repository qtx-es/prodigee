use crate::catalog::{Place, Spec, Track, audio, choice, lin, log};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const SWITCH: &[&str] = &["off", "on"];
pub const SENDS: usize = 8;
/// What it gives to the desk: its sound, the sends, and the sound before `pan`,
/// for a master with more than two loudspeakers.
pub const OUTS: usize = SENDS + 2;
pub const SOURCE: usize = OUTS - 1;

crate::params! {
    gain: lin("Gain", "Input", -18.0, 18.0, 0.0, "dB"),
    phase: choice("Phase", "Input", &["normal", "inverted"], 0),
    order: choice("Order", "Input", &["dynamics", "eq first", "eq middle"], 0),
    comp_on: choice("On", "Compressor", SWITCH, 0),
    comp_attack: choice("Attack", "Compressor", &["normal", "fast"], 0),
    comp_peak: choice("Senses", "Compressor", &["peaks", "average"], 0),
    comp_auto: choice("Auto", "Compressor", SWITCH, 0),
    comp_threshold: lin("Thresh", "Compressor", -50.0, 0.0, -18.0, "dB"),
    comp_ratio: log("Ratio", "Compressor", 1.0, 20.0, 3.0, ":1"),
    comp_release: log("Release", "Compressor", 0.05, 4.0, 0.2, "s"),
    comp_makeup: lin("Makeup", "Compressor", 0.0, 24.0, 0.0, "dB"),
    gate_on: choice("On", "Gate", SWITCH, 0),
    gate_mode: choice("Mode", "Gate", &["gate", "expander"], 0),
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
    object: choice("Goes as", "Space", &["object", "bed"], 0),
    y: lin("Front", "Space", -1.0, 1.0, 1.0, ""),
    z: lin("Height", "Space", 0.0, 1.0, 0.0, ""),
    spread: lin("Spread", "Space", 0.0, 1.0, 1.0, ""),
    size: lin("Size", "Space", 0.0, 1.0, 0.0, ""),
    lfe: lin("Sub", "Space", -60.0, 6.0, -60.0, "dB"),
    width: lin("Width", "Fader", 0.0, 1.0, 1.0, ""),
    pan: lin("Pan", "Fader", -1.0, 1.0, 0.0, ""),
    level: lin("Level", "Fader", -60.0, 12.0, 0.0, "dB"),
    mute: choice("Mute", "Fader", SWITCH, 0),
    solo: choice("Solo", "Fader", SWITCH, 0),
}

pub static SPEC: Spec = Spec {
    kind: "channel",
    title: "Mix Channel",
    about: "A channel of the mixing desk. It goes to the master by itself, without a cable: only connect the sound to its `in`. In order: input gain, compressor, gate, filters, four band EQ (`order` puts filters and EQ first, or between compressor and gate), fader, pan, and eight sends after the fader (-60 is off) that come out at out.send1 to out.send8. Its `out` is what it gives to the desk, only to record it in an audio track or to move something else with it: never connect it to another channel. `sidechain` makes the compressor obey another sound. Sections with `_on` do nothing while they are off. One channel per instrument, called as it with _ch at the end: bass, bass_ch. The operation `route` sends a channel to another one, which is then the group of those that go to it. The knobs of Space only matter when the `format` of the master has loudspeakers around: `y` goes from the front, 1, to the back, -1, `z` from the ears to the ceiling, `pan` from left to right, and `spread` 0 makes of the sound one point that can be placed anywhere; `lfe` is a send to the subwoofer.",
    color: [66, 70, 78],
    params: PARAMS,
    inputs: &[audio("in"), audio("sidechain")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Desk,
    // the first of all is `out`
    buses: OUTS - 1,
    presets: &[],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Channel::default()),
};

pub const SOLO: usize = P::solo as usize;
const SPACE: [usize; 7] = [P::pan as usize, P::y as usize, P::z as usize, P::spread as usize, P::size as usize, P::lfe as usize, P::object as usize];

/// Where a channel is, from its knobs.
pub struct Spot {
    pub pan: f64,
    pub y: f64,
    pub z: f64,
    pub spread: f64,
    pub size: f64,
    /// In dB.
    pub lfe: f64,
    pub object: bool,
}

impl Spot {
    pub fn of(p: &[f64]) -> Spot {
        let [pan, y, z, spread, size, lfe, object] = SPACE.map(|i| p[i]);
        Spot { pan, y, z, spread, size, lfe, object: object < 0.5 }
    }
}

#[derive(Default)]
struct Channel {
    comp: Squash,
    /// Decibels that the gate takes away, and the seconds left before it closes.
    gate: f64,
    hold: f64,
    filters: [[BiquadState; 6]; 2],
    left: Ramp,
    right: Ramp,
    sends: [Ramp; SENDS],
    source: Ramp,
    /// The mean power that the compressor sees.
    power: f64,
    /// And the peaks that the expander sees.
    level: f64,
}

/// The filters and the equalizer: those that do something.
fn bands(sr: f64, p: &[f64]) -> [Option<Biquad>; 6] {
    let g = |i: P| p[i as usize];
    let on = |i: P| p[i as usize] > 0.5;
    let eq = on(P::eq_on);
    let end = |bell: P, side: f64, at: P, boost: P| {
        if on(bell) { Biquad::peak(g(at), 0.8, g(boost), sr) } else { Biquad::shelf(side, g(at), g(boost), sr) }
    };
    let used = |boost: P| eq && g(boost).abs() > 0.05;
    [
        on(P::hpf_on).then(|| Biquad::highpass(g(P::hpf), 0.707, sr)),
        on(P::lpf_on).then(|| Biquad::lowpass(g(P::lpf), 0.707, sr)),
        used(P::hf).then(|| end(P::hf_bell, -1.0, P::hf_freq, P::hf)),
        used(P::hmf).then(|| Biquad::peak(g(P::hmf_freq), g(P::hmf_q), g(P::hmf), sr)),
        used(P::lmf).then(|| Biquad::peak(g(P::lmf_freq), g(P::lmf_q), g(P::lmf), sr)),
        used(P::lf).then(|| end(P::lf_bell, 1.0, P::lf_freq, P::lf)),
    ]
}

/// What they do to each frequency, in dB. None if they do nothing.
pub fn response(p: &[f64], freqs: &[f64]) -> Option<Vec<f64>> {
    let sr = 48000.0;
    let bands: Vec<Biquad> = bands(sr, p).into_iter().flatten().collect();
    (!bands.is_empty()).then(|| freqs.iter().map(|f| to_db(bands.iter().map(|b| b.gain(*f, sr)).product())).collect())
}

impl Channel {
    fn tone(&mut self, sr: f64, p: &[f64], x: &mut [[f64; BLOCK]; 2]) {
        let bands = bands(sr, p);
        for (x, states) in x.iter_mut().zip(&mut self.filters) {
            for (band, state) in bands.iter().zip(states) {
                match band {
                    Some(band) => x.iter_mut().for_each(|x| *x = band.tick(state, *x)),
                    None => *state = BiquadState::default(),
                }
            }
        }
    }
}

impl Processor for Channel {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let on = |i: P| p[i as usize] > 0.5;
        let input = db(g(P::gain)) * if on(P::phase) { -1.0 } else { 1.0 };
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        for (others, _) in inputs.channels() {
            for i in 0..BLOCK {
                x[0][i] += others[0].l[i];
                x[1][i] += others[0].r[i];
            }
        }
        x.iter_mut().flatten().for_each(|x| *x *= input);
        let order = g(P::order) as usize;
        if order == 1 {
            self.tone(cx.sr, p, &mut x);
        }

        if on(P::comp_on) {
            let key = if inputs.get(1).is_some() { inputs.audio(1) } else { (&x[0], &x[1]) };
            let mut levels: [f64; BLOCK] = std::array::from_fn(|i| key.0[i].abs().max(key.1[i].abs()));
            if on(P::comp_peak) {
                let slow = pole(0.03, cx.sr);
                for x in &mut levels {
                    self.power += (*x * *x * 2.0 - self.power) * slow;
                    *x = self.power.sqrt();
                }
            }
            let attack = pole(if on(P::comp_attack) { 0.001 } else { 0.015 }, cx.sr);
            let release = pole(g(P::comp_release), cx.sr);
            // half of what it would take away from the loudest
            let auto = if on(P::comp_auto) { -g(P::comp_threshold) * (1.0 - 1.0 / g(P::comp_ratio)) * 0.5 } else { 0.0 };
            let makeup = db(g(P::comp_makeup) + auto);
            for (i, level) in levels.into_iter().enumerate() {
                let gain = self.comp.tick(level, g(P::comp_threshold), g(P::comp_ratio), attack, release) * makeup;
                x[0][i] *= gain;
                x[1][i] *= gain;
            }
        } else {
            self.comp.down = 0.0;
        }

        if order == 2 {
            self.tone(cx.sr, p, &mut x);
        }

        if on(P::gate_on) {
            let (open, close) = (pole(0.001, cx.sr), pole(g(P::gate_release), cx.sr));
            let threshold = db(g(P::gate_threshold));
            let expands = on(P::gate_mode);
            let fall = pole(0.02, cx.sr);
            for i in 0..BLOCK {
                let level = x[0][i].abs().max(x[1][i].abs());
                if level >= threshold {
                    self.hold = g(P::gate_hold);
                }
                self.hold -= 1.0 / cx.sr;
                self.level += (level - self.level) * if level > self.level { 1.0 } else { fall };
                // the expander takes away as much again as is missing
                let under = if expands { (20.0 * (threshold / self.level.max(1e-6)).log10()).clamp(0.0, g(P::gate_range)) } else { g(P::gate_range) };
                let want = if self.hold > 0.0 { 0.0 } else { under };
                let speed = if want < self.gate { open } else { close };
                self.gate += (want - self.gate) * speed;
                let gain = 10f64.powf(-self.gate / 20.0);
                x[0][i] *= gain;
                x[1][i] *= gain;
            }
        } else {
            self.gate = 0.0;
        }

        if order == 0 {
            self.tone(cx.sr, p, &mut x);
        }

        let quiet = on(P::mute) || (cx.soloing && !on(P::solo));
        let level = if quiet { 0.0 } else { db(g(P::level)) };
        let pan = g(P::pan);
        let narrow = (1.0 - g(P::width)) * 0.5;
        let left = self.left.to(level * (1.0 - pan).min(1.0), BLOCK);
        let right = self.right.to(level * (1.0 + pan).min(1.0), BLOCK);
        let [main, sends @ .., source] = out else { return };
        let whole = self.source.to(level, BLOCK);
        for (i, ((left, right), whole)) in left.zip(right).zip(whole).enumerate() {
            let (l, r) = (x[0][i], x[1][i]);
            let (l, r) = (l + (r - l) * narrow, r + (l - r) * narrow);
            (main.l[i], main.r[i]) = (l * left, r * right);
            (source.l[i], source.r[i]) = (l * whole, r * whole);
        }
        for (n, (send, ramp)) in sends.iter_mut().zip(&mut self.sends).enumerate() {
            for (i, gain) in ramp.to(db(p[P::send1 as usize + n]), BLOCK).enumerate() {
                send.l[i] = main.l[i] * gain;
                send.r[i] = main.r[i] * gain;
            }
        }
    }

    fn reduction(&self) -> f64 {
        self.comp.down + self.gate
    }
}

use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log};
use crate::dsp::{Biquad, BiquadState, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    attack: lin("Attack", "Transients", -1.0, 1.0, 0.0, ""),
    sustain: lin("Sustain", "Transients", -1.0, 1.0, 0.0, ""),
    focus: log("Listen over", "Transients", 20.0, 4000.0, 20.0, "Hz"),
    level: lin("Level", "Transients", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Transients", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "transient",
    title: "Transients",
    about: "Shapes the hits and the tails, no matter how loud they are: `attack` makes the start of each hit harder or softer, and `sustain` what comes after it longer or shorter. For drums, plucks and rooms. With `focus`, it only listens to what is over that frequency.",
    color: [112, 66, 52],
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
    build: |_| Box::new(Transient::default()),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Punch", group: "Drums", params: "attack=0.5 sustain=-0.15" },
    Preset { name: "Dry them up", group: "Drums", params: "attack=0.1 sustain=-0.7" },
    Preset { name: "More room", group: "Drums", params: "attack=-0.2 sustain=0.6 level=-2" },
    Preset { name: "Behind", group: "Drums", params: "attack=-0.7 sustain=0.1" },
];

#[derive(Default)]
struct Transient {
    cut: [BiquadState; 2],
    /// The wave without its holes, and four that follow it at their own pace.
    peak: f64,
    fast: f64,
    lazy: f64,
    long: f64,
    short: f64,
    gain: f64,
}

impl Processor for Transient {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let cut = Biquad::highpass(g(P::focus), 0.707, cx.sr);
        let [fall, quick, slow, short, long, soft] = [0.012, 0.0008, 0.018, 0.045, 0.45, 0.0006].map(|t| pole(t, cx.sr));
        let (attack, sustain) = (g(P::attack), g(P::sustain));
        let (level, mix) = (db(g(P::level)), g(P::mix));
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            let x = [0, 1].map(|c| cut.tick(&mut self.cut[c], [l[i], r[i]][c]).abs());
            let x = x[0].max(x[1]);
            self.peak = x.max(self.peak - self.peak * fall);
            let at = to_db(self.peak).max(-80.0);
            // of two that go up at different speeds, what one is over the other
            // is the attack; of two that come down, the tail
            self.fast += (at - self.fast) * if at > self.fast { quick } else { fall };
            self.lazy += (at - self.lazy) * if at > self.lazy { slow } else { fall };
            self.long += (at - self.long) * if at > self.long { quick } else { long };
            self.short += (at - self.short) * if at > self.short { quick } else { short };
            let hit = (self.fast - self.lazy).clamp(0.0, 15.0);
            let tail = (self.long - self.short).clamp(0.0, 24.0);
            let quiet = ((at + 80.0) / 20.0).min(1.0);
            let want = (hit * attack * 0.8 + tail * sustain).clamp(-30.0, 18.0) * quiet;
            self.gain += (want - self.gain) * soft;
            let gain = 1.0 + ((self.gain * 0.115_129_25).exp() * level - 1.0) * mix;
            out.l[i] = l[i] * gain;
            out.r[i] = r[i] * gain;
        }
    }
}

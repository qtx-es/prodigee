use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Split, db, db_gain, pole, to_db};
use crate::engine::{BLOCK, Context, Frame, Inputs, Processor, Signal};

crate::params! {
    attack: lin("Attack", "Transients", -1.0, 1.0, 0.0, ""),
    sustain: lin("Sustain", "Transients", -1.0, 1.0, 0.0, ""),
    focus: log("Listen over", "Transients", 20.0, 4000.0, 20.0, "Hz"),
    bands: choice("Bands", "Two bands", &["one", "two"], 0),
    split: log("Split", "Two bands", 80.0, 8000.0, 900.0, "Hz"),
    high_attack: lin("Attack", "Two bands", -1.0, 1.0, 0.0, ""),
    high_sustain: lin("Sustain", "Two bands", -1.0, 1.0, 0.0, ""),
    round: choice("Round peaks", "Transients", &["off", "on"], 0),
    level: lin("Level", "Transients", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Transients", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "transient",
    title: "Transients",
    about: "Shapes the hits and the tails, no matter how loud they are: `attack` makes the start of each hit harder or softer, and `sustain` what comes after it longer or shorter. For drums, plucks and rooms. With `focus`, it only listens to what is over that frequency. With two `bands`, `attack` and `sustain` are for what is under `split` and `high_attack` and `high_sustain` for what is over it: a kick with a longer tail and shorter cymbals. `round` keeps the new peaks under 0 dB.",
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
    Preset { name: "Long kick, short cymbals", group: "Drums", params: "bands=two split=500 attack=0.2 sustain=0.35 high_attack=0.2 high_sustain=-0.5 round=on level=-1" },
    Preset { name: "Only the stick", group: "Drums", params: "bands=two split=1800 high_attack=0.6 high_sustain=-0.1 round=on" },
    Preset { name: "Behind", group: "Drums", params: "attack=-0.7 sustain=0.1" },
];

/// Follows the wave of a band and says how many dB to move it.
#[derive(Default)]
struct Hits {
    cut: [BiquadState; 2],
    /// The wave without its holes, and four that follow it at their own pace.
    peak: f64,
    fast: f64,
    lazy: f64,
    long: f64,
    short: f64,
    gain: f64,
}

struct Pace {
    cut: Biquad,
    fall: f64,
    quick: f64,
    slow: f64,
    short: f64,
    long: f64,
    soft: f64,
}

impl Hits {
    fn tick(&mut self, x: Frame, t: &Pace, attack: f64, sustain: f64) -> f64 {
        let x = [0, 1].map(|c| t.cut.tick(&mut self.cut[c], x[c]).abs());
        let x = x[0].max(x[1]);
        self.peak = x.max(self.peak - self.peak * t.fall);
        let at = to_db(self.peak).max(-80.0);
        // of two that go up at different speeds, what one is over the other
        // is the attack; of two that come down, the tail
        self.fast += (at - self.fast) * if at > self.fast { t.quick } else { t.fall };
        self.lazy += (at - self.lazy) * if at > self.lazy { t.slow } else { t.fall };
        self.long += (at - self.long) * if at > self.long { t.quick } else { t.long };
        self.short += (at - self.short) * if at > self.short { t.quick } else { t.short };
        let hit = (self.fast - self.lazy).clamp(0.0, 15.0);
        let tail = (self.long - self.short).clamp(0.0, 24.0);
        let quiet = ((at + 80.0) / 20.0).min(1.0);
        let want = (hit * attack * 0.8 + tail * sustain).clamp(-30.0, 18.0) * quiet;
        self.gain += (want - self.gain) * t.soft;
        db_gain(self.gain)
    }
}

#[derive(Default)]
struct Transient {
    hits: [Hits; 2],
    split: Split,
}

impl Processor for Transient {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let [fall, quick, slow, short, long, soft] = [0.012, 0.0008, 0.018, 0.045, 0.45, 0.0006].map(|t| pole(t, cx.sr));
        let pace = Pace { cut: Biquad::highpass(g(P::focus), 0.707, cx.sr), fall, quick, slow, short, long, soft };
        let (attack, sustain) = (g(P::attack), g(P::sustain));
        let two = g(P::bands) > 0.5;
        let at = Split::at(g(P::split), 20000.0f64.min(cx.sr * 0.45), cx.sr);
        let (level, mix, round) = (db(g(P::level)), g(P::mix), g(P::round) > 0.5);
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            let x = [l[i], r[i]];
            let mut y = if two {
                let [low, mid, top] = self.split.tick(x, &at);
                let high = [mid[0] + top[0], mid[1] + top[1]];
                let a = self.hits[0].tick(low, &pace, attack, sustain);
                let b = self.hits[1].tick(high, &pace, g(P::high_attack), g(P::high_sustain));
                [0, 1].map(|c| {
                    let same = low[c] + high[c];
                    same + ((low[c] * a + high[c] * b) * level - same) * mix
                })
            } else {
                let gain = 1.0 + (self.hits[0].tick(x, &pace, attack, sustain) * level - 1.0) * mix;
                x.map(|x| x * gain)
            };
            if round {
                y = y.map(|y| if y.abs() > 0.7 { (0.7 + 0.29 * ((y.abs() - 0.7) / 0.29).tanh()) * y.signum() } else { y });
            }
            (out.l[i], out.r[i]) = (y[0], y[1]);
        }
    }
}

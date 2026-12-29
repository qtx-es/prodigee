use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log};
use crate::dsp::{Split, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

crate::params! {
    low_freq: log("Low to mid", "Bands", 40.0, 800.0, 160.0, "Hz"),
    high_freq: log("Mid to high", "Bands", 800.0, 12000.0, 2800.0, "Hz"),
    attack: log("Attack", "Bands", 0.0005, 0.2, 0.012, "s"),
    release: log("Release", "Bands", 0.02, 1.5, 0.14, "s"),
    depth: lin("Depth", "Bands", 0.0, 1.0, 1.0, ""),
    up: lin("Up", "Bands", 0.0, 2.0, 1.0, ""),
    down: lin("Down", "Bands", 0.0, 2.0, 1.0, ""),
    time: log("Time", "Bands", 0.1, 10.0, 1.0, "x"),
    level: lin("Level", "Bands", -24.0, 12.0, 0.0, "dB"),
    low_threshold: lin("Thresh", "Low", -50.0, 0.0, -20.0, "dB"),
    low_ratio: log("Ratio", "Low", 1.0, 20.0, 2.5, ":1"),
    low_lift: lin("Lift", "Low", 0.0, 1.0, 0.0, ""),
    low_gain: lin("Gain", "Low", -18.0, 18.0, 0.0, "dB"),
    mid_threshold: lin("Thresh", "Mid", -50.0, 0.0, -20.0, "dB"),
    mid_ratio: log("Ratio", "Mid", 1.0, 20.0, 2.5, ":1"),
    mid_lift: lin("Lift", "Mid", 0.0, 1.0, 0.0, ""),
    mid_gain: lin("Gain", "Mid", -18.0, 18.0, 0.0, "dB"),
    high_threshold: lin("Thresh", "High", -50.0, 0.0, -24.0, "dB"),
    high_ratio: log("Ratio", "High", 1.0, 20.0, 2.5, ":1"),
    high_lift: lin("Lift", "High", 0.0, 1.0, 0.0, ""),
    high_gain: lin("Gain", "High", -18.0, 18.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "multiband",
    title: "Multiband",
    about: "Three compressors, for the lows, the mids and the highs, whose bands add up again without coloring. Over its threshold each one turns down; `lift` raises what is more than 12 dB below it, which brings out details and tails (with everything high, the crushed sound of electronic music). `up` and `down` are how much of each of the two is done in all the bands, `time` makes all slower or faster, and `depth` is how much of everything. For a mix, ratios under 2 and 1 to 3 dB.",
    color: [70, 100, 84],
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
    build: |_| Box::new(Multi::default()),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Master, even", group: "Mix", params: "low_freq=140 high_freq=3500 attack=0.03 release=0.25 low_threshold=-16 low_ratio=1.8 mid_threshold=-18 mid_ratio=1.5 high_threshold=-24 high_ratio=1.6" },
    Preset { name: "Tight lows", group: "Mix", params: "low_freq=130 attack=0.015 release=0.12 low_threshold=-22 low_ratio=4 low_gain=2 mid_ratio=1 high_ratio=1" },
    Preset { name: "Over the top", group: "Sound", params: "low_freq=120 high_freq=2500 attack=0.012 release=0.12 depth=0.6 low_threshold=-24 low_ratio=8 low_lift=0.7 low_gain=4 mid_threshold=-26 mid_ratio=8 mid_lift=0.7 mid_gain=3 high_threshold=-30 high_ratio=10 high_lift=0.7 high_gain=5" },
    Preset { name: "Way over", group: "Sound", params: "low_freq=100 high_freq=2600 attack=0.02 release=0.16 depth=0.8 up=1.2 low_threshold=-30 low_ratio=12 low_lift=0.8 low_gain=4 mid_threshold=-28 mid_ratio=12 mid_lift=0.8 mid_gain=2 high_threshold=-32 high_ratio=16 high_lift=0.8 high_gain=4 level=2" },
    Preset { name: "Way over, a little", group: "Sound", params: "low_freq=100 high_freq=2600 attack=0.02 release=0.16 depth=0.3 low_threshold=-30 low_ratio=12 low_lift=0.8 low_gain=4 mid_threshold=-28 mid_ratio=12 mid_lift=0.8 mid_gain=2 high_threshold=-32 high_ratio=16 high_lift=0.8 high_gain=4 level=-1" },
    Preset { name: "Bring out details", group: "Sound", params: "attack=0.02 release=0.2 low_ratio=1 mid_ratio=1.3 mid_lift=0.35 high_ratio=1.5 high_lift=0.45" },
];

#[derive(Default)]
struct Multi {
    split: Split,
    level: [f64; 3],
    /// In dB, for each band: over 0 it lifts.
    gain: [f64; 3],
    down: f64,
    /// Decibels that go in, for the screen.
    heard: [f64; 3],
    listening: usize,
}

impl Processor for Multi {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let at = Split::at(g(P::low_freq), g(P::high_freq), cx.sr);
        let bands = [P::low_threshold, P::mid_threshold, P::high_threshold].map(|first| {
            let at = first as usize;
            (p[at], 1.0 - 1.0 / p[at + 1], p[at + 2], p[at + 3])
        });
        let (attack, release) = (pole(g(P::attack) * g(P::time), cx.sr), pole(g(P::release) * g(P::time), cx.sr));
        let hold = pole(0.03, cx.sr);
        let (depth, up, down) = (g(P::depth), g(P::up), g(P::down));
        let level = db(g(P::level));
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            let parts = self.split.tick([l[i], r[i]], &at);
            let mut y = [0.0; 2];
            for (k, (threshold, slope, lift, gain)) in bands.into_iter().enumerate() {
                let peak = parts[k][0].abs().max(parts[k][1].abs());
                // it holds the peaks of the wave, so that lows are not followed
                self.level[k] = peak.max(self.level[k] - self.level[k] * hold);
                let level = to_db(self.level[k]);
                let under = threshold - 12.0 - level;
                let want = if level > threshold {
                    -(level - threshold) * slope * down
                } else if under > 0.0 && level > -70.0 {
                    // what is almost silence is left alone
                    (under * lift * 0.6 * up).min(24.0) * ((level + 70.0) / 15.0).min(1.0)
                } else {
                    0.0
                };
                self.gain[k] += (want - self.gain[k]) * if want < self.gain[k] { attack } else { release };
                let gain = ((self.gain[k] + gain) * depth * 0.115_129_25).exp();
                self.heard[k] = level;
                if self.listening > 0 && self.listening != k + 1 {
                    continue;
                }
                y[0] += parts[k][0] * gain;
                y[1] += parts[k][1] * gain;
            }
            (out.l[i], out.r[i]) = (y[0] * level, y[1] * level);
        }
        self.down = self.gain.iter().fold(0f64, |m, g| m.max(-g)) * depth;
    }

    fn reduction(&self) -> f64 {
        self.down
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[..3].copy_from_slice(&self.gain);
        said[3..6].copy_from_slice(&self.heard);
    }

    fn listen(&mut self, part: usize) {
        self.listening = part;
    }
}

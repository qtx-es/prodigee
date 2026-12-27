use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log};
use crate::dsp::{Svf, SvfCoef, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    low_freq: log("Low to mid", "Bands", 40.0, 800.0, 160.0, "Hz"),
    high_freq: log("Mid to high", "Bands", 800.0, 12000.0, 2800.0, "Hz"),
    attack: log("Attack", "Bands", 0.0005, 0.2, 0.012, "s"),
    release: log("Release", "Bands", 0.02, 1.5, 0.14, "s"),
    depth: lin("Depth", "Bands", 0.0, 1.0, 1.0, ""),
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
    about: "Three compressors, for the lows, the mids and the highs, whose bands add up again without coloring. Over its threshold each one turns down; `lift` raises what is more than 12 dB below it, which brings out details and tails (with everything high, the crushed sound of electronic music). `depth` is how much of all that is done. For a mix, ratios under 2 and 1 to 3 dB.",
    color: [70, 100, 84],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    latency: 0,
    build: |_| Box::new(Multi::default()),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Master, even", group: "Mix", params: "low_freq=140 high_freq=3500 attack=0.03 release=0.25 low_threshold=-16 low_ratio=1.8 mid_threshold=-18 mid_ratio=1.5 high_threshold=-24 high_ratio=1.6" },
    Preset { name: "Tight lows", group: "Mix", params: "low_freq=130 attack=0.015 release=0.12 low_threshold=-22 low_ratio=4 low_gain=2 mid_ratio=1 high_ratio=1" },
    Preset { name: "Over the top", group: "Sound", params: "low_freq=120 high_freq=2500 attack=0.012 release=0.12 depth=0.6 low_threshold=-24 low_ratio=8 low_lift=0.7 low_gain=4 mid_threshold=-26 mid_ratio=8 mid_lift=0.7 mid_gain=3 high_threshold=-30 high_ratio=10 high_lift=0.7 high_gain=5" },
    Preset { name: "Bring out details", group: "Sound", params: "attack=0.02 release=0.2 low_ratio=1 mid_ratio=1.3 mid_lift=0.35 high_ratio=1.5 high_lift=0.45" },
];

#[derive(Default)]
struct Multi {
    /// For each side: two for the lows, two for the rest, one that turns the
    /// lows as the other crossover does, and the same for mids and highs.
    split: [[Svf; 9]; 2],
    level: [f32; 3],
    /// In dB, for each band: over 0 it lifts.
    gain: [f32; 3],
    down: f32,
}

impl Processor for Multi {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        const FLAT: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let g = |i: P| p[i as usize];
        let [a, b] = [P::low_freq, P::high_freq].map(|f| SvfCoef::new(g(f), FLAT, cx.sr));
        let bands = [P::low_threshold, P::mid_threshold, P::high_threshold].map(|first| {
            let at = first as usize;
            (p[at], 1.0 - 1.0 / p[at + 1], p[at + 2], p[at + 3])
        });
        let (attack, release) = (pole(g(P::attack), cx.sr), pole(g(P::release), cx.sr));
        let hold = pole(0.03, cx.sr);
        let depth = g(P::depth);
        let level = db(g(P::level));
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            let mut parts = [[0.0; 2]; 3];
            for (c, x) in [l[i], r[i]].into_iter().enumerate() {
                let s = &mut self.split[c];
                // two in a row on each side: added, they only turn the phase
                let first = s[0].tick(x, &a).0;
                let low = s[1].tick(first, &a).0;
                let first = s[2].tick(x, &a).2;
                let rest = s[3].tick(first, &a).2;
                let first = s[4].tick(rest, &b).0;
                parts[1][c] = s[5].tick(first, &b).0;
                let first = s[6].tick(rest, &b).2;
                parts[2][c] = s[7].tick(first, &b).2;
                let (lo, band, hi) = s[8].tick(low, &b);
                parts[0][c] = lo - band / FLAT + hi;
            }
            let mut y = [0.0; 2];
            for (k, (threshold, slope, lift, gain)) in bands.into_iter().enumerate() {
                let peak = parts[k][0].abs().max(parts[k][1].abs());
                // it holds the peaks of the wave, so that lows are not followed
                self.level[k] = peak.max(self.level[k] - self.level[k] * hold);
                let level = to_db(self.level[k]);
                let under = threshold - 12.0 - level;
                let want = if level > threshold {
                    -(level - threshold) * slope
                } else if under > 0.0 && level > -70.0 {
                    // what is almost silence is left alone
                    (under * lift * 0.6).min(18.0) * ((level + 70.0) / 15.0).min(1.0)
                } else {
                    0.0
                };
                self.gain[k] += (want - self.gain[k]) * if want < self.gain[k] { attack } else { release };
                let gain = ((self.gain[k] + gain) * depth * 0.115_129_25).exp();
                y[0] += parts[k][0] * gain;
                y[1] += parts[k][1] * gain;
            }
            (out.l[i], out.r[i]) = (y[0] * level, y[1] * level);
        }
        self.down = self.gain.iter().fold(0f32, |m, g| m.max(-g)) * depth;
    }

    fn reduction(&self) -> f32 {
        self.down
    }
}

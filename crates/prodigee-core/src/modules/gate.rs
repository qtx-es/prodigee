use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log};
use crate::dsp::{Biquad, BiquadState, Dry, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

crate::params! {
    threshold: lin("Threshold", "Gate", -80.0, 0.0, -36.0, "dB"),
    ratio: log("Ratio", "Gate", 1.0, 100.0, 10.0, ":1"),
    range: lin("Range", "Gate", 0.0, 90.0, 40.0, "dB"),
    hysteresis: lin("Hyst", "Gate", 0.0, 18.0, 4.0, "dB"),
    attack: log("Attack", "Time", 0.00005, 0.1, 0.0005, "s"),
    hold: lin("Hold", "Time", 0.0, 0.5, 0.03, "s"),
    release: log("Release", "Time", 0.005, 2.0, 0.12, "s"),
    low: log("Low cut", "Hears", 20.0, 4000.0, 20.0, "Hz"),
    high: log("High cut", "Hears", 200.0, 20000.0, 20000.0, "Hz"),
}

const AHEAD: usize = 72;

pub static SPEC: Spec = Spec {
    kind: "gate",
    title: "Gate",
    about: "A gate and an expander: it turns down what is under its threshold. With a high ratio it closes; with 1.5 to 3 it only makes more distance between the sound and the noise or the room. It sees 1.5 ms ahead, so it does not eat the hits, and it closes `hysteresis` dB lower than it opens, so it does not tremble. `low` and `high` choose what opens it: for a snare with bleed, 150 to 5000. With something in `sidechain`, that opens it: a pad that only sounds when the hats do.",
    color: [62, 84, 92],
    params: PARAMS,
    inputs: &[audio("in"), audio("sidechain")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| AHEAD,
    plugin: None,
    build: |_| Box::new(Gate { line: Dry::new(AHEAD), hears: Default::default(), level: 0.0, open: false, left: 0.0, down: 90.0, listening: false }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Drums, tight", group: "Gate", params: "threshold=-28 range=60 hold=0.04 release=0.08" },
    Preset { name: "Snare", group: "Gate", params: "threshold=-26 range=40 hold=0.05 release=0.15 low=150 high=6000" },
    Preset { name: "Kick", group: "Gate", params: "threshold=-26 range=50 hold=0.06 release=0.12 high=250" },
    Preset { name: "Voice, less room", group: "Expander", params: "threshold=-38 ratio=2 range=14 hysteresis=3 attack=0.002 hold=0.08 release=0.3 low=100" },
    Preset { name: "Noise of an amplifier", group: "Expander", params: "threshold=-52 ratio=3 range=30 attack=0.003 hold=0.15 release=0.5" },
    Preset { name: "Chopped by another", group: "Gate", params: "threshold=-30 range=90 hysteresis=2 hold=0.03 release=0.06" },
];

struct Gate {
    line: Dry,
    hears: [[BiquadState; 2]; 2],
    level: f64,
    open: bool,
    /// Seconds that it still waits before closing.
    left: f64,
    down: f64,
    listening: bool,
}

impl Processor for Gate {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let hears = [Biquad::highpass(g(P::low), 0.707, cx.sr), Biquad::lowpass(g(P::high), 0.707, cx.sr)];
        let (cut_low, cut_high) = (g(P::low) > 20.5, g(P::high) < 19500.0);
        let fall = pole(0.012, cx.sr);
        let (attack, release) = (pole(g(P::attack) / 3.0, cx.sr), pole(g(P::release) / 3.0, cx.sr));
        let (threshold, range, ratio) = (g(P::threshold), g(P::range), g(P::ratio));
        let closes = threshold - g(P::hysteresis);
        let (l, r) = inputs.audio(0);
        let key = inputs.audio(if inputs.get(1).is_some() { 1 } else { 0 });
        let out = &mut out[0];
        for i in 0..BLOCK {
            let mut k = [key.0[i], key.1[i]];
            for (k, states) in k.iter_mut().zip(&mut self.hears) {
                if cut_low {
                    *k = hears[0].tick(&mut states[0], *k);
                }
                if cut_high {
                    *k = hears[1].tick(&mut states[1], *k);
                }
            }
            let peak = k[0].abs().max(k[1].abs());
            self.level = peak.max(self.level - self.level * fall);
            let level = to_db(self.level);
            if level >= threshold {
                (self.open, self.left) = (true, g(P::hold));
            } else if level < closes && self.open {
                self.left -= 1.0 / cx.sr;
                self.open = self.left > 0.0;
            }
            let want = if self.open { 0.0 } else { ((threshold - level).max(0.0) * (ratio - 1.0)).min(range) };
            // it closes in a straight line of decibels, more or less, and opens at once
            self.down += (want - self.down) * if want < self.down { attack } else { release };
            let gain = if self.down > 89.0 { 0.0 } else { 10f64.powf(-self.down / 20.0) };
            let x = self.line.tick(l[i], r[i]);
            [out.l[i], out.r[i]] = if self.listening { k } else { x.map(|x| x * gain) };
        }
    }

    fn reduction(&self) -> f64 {
        self.down
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[0] = to_db(self.level);
        said[1] = self.open as u8 as f64;
    }

    fn listen(&mut self, part: usize) {
        self.listening = part > 0;
    }
}

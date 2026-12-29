use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log};
use crate::dsp::{Biquad, BiquadState, Dry, db, db_gain, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

crate::params! {
    style: choice("Style", "Compressor", &["clean", "glue", "opto", "fet", "light"], 0),
    threshold: lin("Threshold", "Compressor", -50.0, 0.0, -18.0, "dB"),
    ratio: log("Ratio", "Compressor", 1.0, 20.0, 3.0, ":1"),
    knee: lin("Knee", "Compressor", 0.0, 24.0, 6.0, "dB"),
    attack: log("Attack", "Compressor", 0.0001, 0.2, 0.01, "s"),
    release: log("Release", "Compressor", 0.01, 2.0, 0.15, "s"),
    auto: choice("Auto rel", "Compressor", &["off", "on"], 0),
    ahead: lin("Ahead", "Detector", 0.0, 1.0, 0.0, "ms"),
    key_cut: log("Low cut", "Detector", 20.0, 500.0, 20.0, "Hz"),
    link: lin("Link", "Detector", 0.0, 1.0, 1.0, ""),
    range: lin("Range", "Detector", 0.0, 40.0, 40.0, "dB"),
    makeup: lin("Makeup", "Output", -12.0, 24.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

const AHEAD: usize = 48;

pub static SPEC: Spec = Spec {
    kind: "comp",
    title: "Compressor",
    about: "Compressor. `style`: clean is exact; glue measures power and comes back by itself, for groups; opto is slow and round, for voices and basses; fet is fast and adds harmonics, for drums; light is a lamp and a cell that sees it: it has its own times, half of it comes back at once and the rest in seconds, later the more it has worked, so it holds a voice or a bass without being heard. `ahead` lets it act before a peak, `key_cut` keeps the bass from moving it, and `mix` under 1 is parallel compression. If something is connected to `sidechain`, that decides when it acts: with drums.kick there, a bass or a pad pumps with the kick. The CV `cut` is what it takes away, 1 for 24 dB, to move other things with it.",
    color: [96, 98, 56],
    params: PARAMS,
    inputs: &[audio("in"), audio("sidechain")],
    outputs: &[audio("out"), cv("cut")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| AHEAD,
    plugin: None,
    build: |_| Box::new(Comp { style: 9, dry: Dry::new(AHEAD), key: [[0.0; 2]; 128], at: 0, cut: Default::default(), power: [0.0; 2], held: [0.0; 2], slow: [0.0; 2], down: [0.0; 2], seen: [0.0; 2], heard: -120.0, listening: false }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Voice, even", group: "Tracks", params: "style=opto threshold=-24 ratio=3.5 knee=12 attack=0.01 release=0.25 makeup=7 key_cut=90" },
    Preset { name: "Bass, firm", group: "Tracks", params: "style=opto threshold=-22 ratio=5 knee=8 attack=0.02 release=0.18 makeup=7" },
    Preset { name: "Voice, by light", group: "Tracks", params: "style=light threshold=-26 ratio=3 knee=14 makeup=6" },
    Preset { name: "Bass, by light", group: "Tracks", params: "style=light threshold=-24 ratio=4 knee=12 makeup=6" },
    Preset { name: "Light that does not let go", group: "Tracks", params: "style=light threshold=-30 ratio=12 knee=8 makeup=13" },
    Preset { name: "Drums, snap", group: "Tracks", params: "style=fet threshold=-20 ratio=4 knee=3 attack=0.02 release=0.08 makeup=6.5" },
    Preset { name: "Drums, crushed below", group: "Tracks", params: "style=fet threshold=-36 ratio=12 knee=6 attack=0.0005 release=0.12 makeup=12 mix=0.35" },
    Preset { name: "Pump with the kick", group: "Tracks", params: "threshold=-34 ratio=8 knee=6 attack=0.002 release=0.18 ahead=1" },
    Preset { name: "Glue", group: "Groups", params: "style=glue threshold=-16 ratio=2 knee=8 attack=0.03 release=0.2 auto=on key_cut=100 makeup=2" },
    Preset { name: "Master, gentle", group: "Groups", params: "style=clean threshold=-14 ratio=1.5 knee=18 attack=0.03 release=0.3 auto=on key_cut=80 makeup=1" },
    Preset { name: "Catch peaks", group: "Groups", params: "threshold=-8 ratio=10 knee=2 attack=0.0003 release=0.06 ahead=1" },
];

/// Decibels that come out of a level that stays, for drawing it.
pub fn curve(values: &[f64], level: f64) -> f64 {
    let g = |i: P| values[i as usize];
    let (threshold, knee, ratio) = (g(P::threshold), g(P::knee).max(0.01), g(P::ratio));
    let over = level - threshold;
    let over = if over <= -knee / 2.0 { 0.0 } else if over < knee / 2.0 { (over + knee / 2.0).powi(2) / (2.0 * knee) } else { over };
    let wet = level - (over * (1.0 - 1.0 / ratio)).min(g(P::range)) + g(P::makeup);
    let mix = g(P::mix);
    to_db(10f64.powf(level / 20.0) * (1.0 - mix) + 10f64.powf(wet / 20.0) * mix)
}

struct Comp {
    style: usize,
    dry: Dry,
    /// What it listens to, to be able to hear it before or at the same time.
    key: [[f64; 2]; 128],
    at: usize,
    cut: [BiquadState; 2],
    power: [f64; 2],
    /// In dB, for each side: what the release lets go, its slow part, and what
    /// is being taken away.
    held: [f64; 2],
    slow: [f64; 2],
    down: [f64; 2],
    /// What the cell remembers of the light that it had.
    seen: [f64; 2],
    /// How loud what it listens to is, in dB.
    heard: f64,
    listening: bool,
}

impl Processor for Comp {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let style = g(P::style) as usize;
        self.style = style;
        let (attack, release) = (pole(g(P::attack), cx.sr), pole(g(P::release), cx.sr));
        let auto = g(P::auto) > 0.5 || style == 1 || style == 2;
        let light = [0.01, 0.06, 1.5, 6.0].map(|t| pole(t, cx.sr));
        // how long it has to be compressing to come back slowly
        let long = pole(if style == 2 { 2.5 } else { 0.9 }, cx.sr);
        let rms = pole(if style == 1 { 0.01 } else { 0.004 }, cx.sr);
        let (threshold, knee, range) = (g(P::threshold), g(P::knee).max(0.01), g(P::range));
        let ratio = g(P::ratio);
        // the old ones measure what they give, and not what they get
        let feedback = style >= 2 && inputs.get(1).is_none();
        let slope = if feedback { ratio - 1.0 } else { 1.0 - 1.0 / ratio };
        let (makeup, mix, link) = (db(g(P::makeup)), g(P::mix), g(P::link));
        let late = ((1.0 - g(P::ahead)) * (0.001 * cx.sr).min(AHEAD as f64)) as usize + AHEAD - (0.001 * cx.sr).min(AHEAD as f64) as usize;
        let cut = Biquad::highpass(g(P::key_cut), 0.707, cx.sr);
        let cutting = g(P::key_cut) > 20.5;
        let (l, r) = inputs.audio(0);
        let key = inputs.audio(if inputs.get(1).is_some() { 1 } else { 0 });
        let [out, cv, ..] = out else { return };
        self.heard -= 60.0 * BLOCK as f64 / cx.sr;
        for i in 0..BLOCK {
            let mut k = [key.0[i], key.1[i]];
            if cutting {
                k = [cut.tick(&mut self.cut[0], k[0]), cut.tick(&mut self.cut[1], k[1])];
            }
            self.key[self.at] = k;
            let k = self.key[(self.at + 128 - late) % 128];
            self.at = (self.at + 1) % 128;
            let mut level = [0.0; 2];
            for c in 0..2 {
                self.power[c] += (k[c] * k[c] - self.power[c]) * rms;
                level[c] = if style == 1 || style == 2 || style == 4 { to_db((2.0 * self.power[c]).max(0.0).sqrt()) } else { to_db(k[c].abs()) };
            }
            let both = level[0].max(level[1]);
            self.heard = self.heard.max(both);
            let x = self.dry.tick(l[i], r[i]);
            let mut y = x;
            for c in 0..2 {
                let level = level[c] + (both - level[c]) * link - if feedback { self.down[c] } else { 0.0 };
                let over = level - threshold;
                // the corner of the curve is a parabola as wide as the knee
                let over = if over <= -knee / 2.0 { 0.0 } else if over < knee / 2.0 { (over + knee / 2.0).powi(2) / (2.0 * knee) } else { over };
                let want = (over * slope).min(range);
                // the release first and the attack after it, without corners
                // (Giannoulis, Massberg and Reiss, 2012)
                if style == 4 {
                    let [rise, half, sees, forgets] = light;
                    self.seen[c] += (want - self.seen[c]) * if want > self.seen[c] { sees } else { forgets };
                    let back = 1.0 / ((0.4 + 4.0 * (self.seen[c] / 10.0).min(1.0)) * cx.sr);
                    self.held[c] += (want - self.held[c]) * if want > self.held[c] { rise } else { half };
                    self.slow[c] += (want - self.slow[c]) * if want > self.slow[c] { rise } else { back };
                    self.down[c] = (self.held[c] + self.slow[c]) * 0.5;
                } else {
                self.slow[c] += (want - self.slow[c]) * long;
                let floor = if auto { self.slow[c].min(self.held[c]) } else { 0.0 };
                self.held[c] = want.max(self.held[c] + (floor - self.held[c]) * release);
                self.down[c] += (self.held[c] - self.down[c]) * attack;
                }
                let mut wet = x[c] * db_gain(-self.down[c]);
                let heat = (self.down[c] / 12.0).min(1.0);
                if style == 3 {
                    let z = wet.clamp(-1.5, 1.5);
                    wet -= heat * 0.12 * z * z * z;
                } else if style == 2 || style == 4 {
                    let z = wet.clamp(-1.0, 1.0);
                    wet += heat * 0.03 * (z * z - 0.5 * z.abs());
                }
                y[c] = x[c] + (wet * makeup - x[c]) * mix;
            }
            [out.l[i], out.r[i]] = if self.listening { k } else { y };
            let cut = (self.down[0].max(self.down[1]) / 24.0).min(1.0);
            (cv.l[i], cv.r[i]) = (cut, cut);
        }
    }

    fn reduction(&self) -> f64 {
        self.down[0].max(self.down[1])
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[0] = self.heard;
    }

    fn listen(&mut self, part: usize) {
        self.listening = part > 0;
    }
}


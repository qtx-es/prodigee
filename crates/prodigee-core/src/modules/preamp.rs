use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin};
use crate::dsp::{Biquad, BiquadState, Dry, Quad, Ramp, Still, bend, db, db_gain, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    drive: lin("Drive", "Preamp", -12.0, 36.0, 6.0, "dB"),
    iron: lin("Iron", "Preamp", 0.0, 1.0, 0.5, ""),
    cut: choice("Low cut", "Equalizer", &["off", "50 Hz", "80 Hz", "160 Hz", "300 Hz"], 0),
    low_freq: choice("Low at", "Equalizer", &["35 Hz", "60 Hz", "110 Hz", "220 Hz"], 2),
    low: lin("Low", "Equalizer", -16.0, 16.0, 0.0, "dB"),
    mid_freq: choice("Mid at", "Equalizer", &["360 Hz", "700 Hz", "1.6 kHz", "3.2 kHz", "4.8 kHz", "7.2 kHz"], 2),
    mid: lin("Mid", "Equalizer", -18.0, 18.0, 0.0, "dB"),
    high: lin("High", "Equalizer", -16.0, 16.0, 0.0, "dB"),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

const CUTS: [f64; 5] = [0.0, 50.0, 80.0, 160.0, 300.0];
const LOWS: [f64; 4] = [35.0, 60.0, 110.0, 220.0];
const MIDS: [f64; 6] = [360.0, 700.0, 1600.0, 3200.0, 4800.0, 7200.0];

pub static SPEC: Spec = Spec {
    kind: "preamp",
    title: "Iron Ship",
    about: "A preamplifier and equalizer of the big desks of the seventies, by its parts: a transformer at each end, whose iron fills up with the lows first (`iron`), transistors in class A, which add the second harmonic, and between them an equalizer of coils with few places to choose: its low shelf takes away a little over what it lifts, and its mid gets narrower as it is turned. The level stays the same as `drive` goes up: 0 to 10 is weight, over 20 is dirt. For voices, drums, basses and guitars, one in each track.",
    color: [52, 74, 96],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |_| Box::new(Preamp { quad: Quad::default(), dry: Dry::new(Quad::LATE), sides: Default::default(), gain: Ramp::default(), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Voice in front", group: "Tracks", params: "drive=8 cut=80_Hz low=2 mid_freq=3.2_kHz mid=2.5 high=3 level=-1.5" },
    Preset { name: "Snare with wood", group: "Tracks", params: "drive=14 iron=0.7 cut=80_Hz low_freq=220_Hz low=4 mid_freq=4.8_kHz mid=3 high=3 level=-3" },
    Preset { name: "Kick, deep and clear", group: "Tracks", params: "drive=10 iron=0.8 low_freq=60_Hz low=5 mid_freq=360_Hz mid=-6 high=2 level=-2" },
    Preset { name: "Bass that is heard", group: "Tracks", params: "drive=16 iron=0.6 low_freq=110_Hz low=3 mid_freq=700_Hz mid=4 level=-3" },
    Preset { name: "Guitar, forward", group: "Tracks", params: "drive=12 cut=80_Hz mid_freq=1.6_kHz mid=4 high=2 level=-2" },
    Preset { name: "Too much", group: "Dirt", params: "drive=30 iron=0.4 cut=80_Hz mid_freq=1.6_kHz mid=3 level=3" },
    Preset { name: "Only the iron", group: "Groups", params: "drive=4 iron=1" },
    Preset { name: "Mix, a little open", group: "Groups", params: "drive=2 iron=0.3 low_freq=60_Hz low=1.5 high=1.5 level=-0.5" },
];

#[derive(Default)]
struct Side {
    /// For each transformer: what its core stores, and what it could not.
    iron: [[f64; 2]; 2],
    eq: [BiquadState; 5],
    alone: f64,
    still: Still,
}

struct Preamp {
    quad: Quad,
    dry: Dry,
    sides: [Side; 2],
    gain: Ramp,
    level: Ramp,
}

/// A transformer: its core stores the lows, and when it is full it gives less.
fn iron(state: &mut [f64; 2], x: f64, amount: f64, core: f64) -> f64 {
    state[0] += (x - state[0]) * core;
    let field = state[0] * amount * 1.6;
    let lost = if amount > 0.0 { (field / (1.0 + field * field).sqrt() - field) / (amount * 1.6) } else { 0.0 };
    let y = x + lost + (lost - state[1]) / core;
    state[1] = lost;
    y
}

impl Processor for Preamp {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr * 4.0;
        let core = pole(1.0 / (std::f64::consts::TAU * 35.0), sr);
        let (low, mid, amount) = (g(P::low), g(P::mid), g(P::iron));
        let (low_at, mid_at) = (LOWS[g(P::low_freq) as usize], MIDS[g(P::mid_freq) as usize]);
        let cut = CUTS[g(P::cut) as usize];
        let eq = [
            // 18 dB for each octave: a pair and one alone
            (cut > 0.0).then(|| Biquad::highpass(cut, 1.0, sr)),
            (low != 0.0).then(|| Biquad::shelf_q(1.0, low_at, 0.8, low, sr)),
            // the coil of the lows takes from what is next to them
            (low != 0.0).then(|| Biquad::peak(low_at * 3.6, 0.8, -low * 0.13, sr)),
            (mid != 0.0).then(|| Biquad::peak(mid_at, 0.7 + mid.abs() / 18.0, mid, sr)),
            (g(P::high) != 0.0).then(|| Biquad::shelf_q(-1.0, 10500.0, 0.6, g(P::high), sr)),
        ];
        let alone = (cut > 0.0).then(|| pole(1.0 / (std::f64::consts::TAU * cut), sr));
        let (l, r) = inputs.audio(0);
        let mut fine = self.quad.up(l, r);
        let mut gains = [0.0; BLOCK];
        gains.iter_mut().zip(self.gain.to(db_gain(g(P::drive)), BLOCK)).for_each(|(to, x)| *to = x);
        for (x, side) in fine.iter_mut().zip(&mut self.sides) {
            for (i, x) in x.iter_mut().enumerate() {
                let gain = gains[i / 4];
                let mut y = iron(&mut side.iron[0], *x * gain, amount, core);
                y = bend(y * 0.55, 0.22) / 0.55;
                for (eq, state) in eq.iter().zip(&mut side.eq) {
                    if let Some(eq) = eq {
                        y = eq.tick(state, y);
                    }
                }
                if let Some(k) = alone {
                    side.alone += (y - side.alone) * k;
                    y -= side.alone;
                }
                y = iron(&mut side.iron[1], bend(y * 0.4, -0.12) / 0.4, amount * 0.6, core);
                // what the curves take away is given back in part
                *x = side.still.tick(y, 0.9999) / if gain > 1.0 { gain.powf(0.85) } else { gain };
            }
        }
        let y = self.quad.down(&fine);
        let mix = g(P::mix);
        let out = &mut out[0];
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = self.dry.tick(l[i], r[i]);
            let [a, b] = [0, 1].map(|c| x[c] + (y[c][i] * level - x[c]) * mix);
            (out.l[i], out.r[i]) = (a, b);
        }
    }
}

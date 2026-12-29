use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Dry, Quad, Ramp, bend, db, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    air: lin("Air", "Highs", 0.0, 1.0, 0.4, ""),
    freq: log("Over", "Highs", 1000.0, 10000.0, 3500.0, "Hz"),
    lean: lin("Even", "Highs", 0.0, 1.0, 0.5, ""),
    hiss: choice("Hears", "Highs", &["all", "only hits"], 0),
    deep: lin("Deep", "Lows", 0.0, 1.0, 0.0, ""),
    under: log("Under", "Lows", 40.0, 250.0, 95.0, "Hz"),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "exciter",
    title: "Goosebumps",
    about: "Puts highs where there are none. It takes what is over `freq`, makes harmonics from it and adds only those, very low, to the sound as it was: an equalizer can only lift what there is, and with it the hiss. It does the same in what is loud and what is soft. `lean` goes from odd harmonics, with an edge, to even ones, sweeter; with `only hits` it lights the consonants and the picks and leaves the tails. `deep` holds the lows a little longer and a little later, so they seem bigger without taking more room. For voices, old recordings, acoustic guitars, dull mixes: less than it seems.",
    color: [84, 70, 110],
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
    build: |_| Box::new(Exciter { quad: Quad::default(), dry: Dry::new(Quad::LATE), sides: Default::default(), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Voice, nearer", group: "Tracks", params: "air=0.4 freq=3200 lean=0.6" },
    Preset { name: "Strings of steel", group: "Tracks", params: "air=0.45 freq=4500 lean=0.3 hiss=only_hits" },
    Preset { name: "Bass with a floor", group: "Tracks", params: "air=0.15 freq=1200 deep=0.6 under=80 level=-1.5" },
    Preset { name: "Wake up an old tape", group: "Groups", params: "air=0.7 freq=2600 lean=0.7 deep=0.3 level=-0.5" },
    Preset { name: "Mix, a little", group: "Groups", params: "air=0.2 freq=5000 deep=0.2" },
];

#[derive(Default)]
struct Side {
    before: BiquadState,
    after: [BiquadState; 2],
    low: [BiquadState; 2],
    /// How loud what it takes is, and how loud it was.
    now: f64,
    long: f64,
    lows: f64,
}

struct Exciter {
    quad: Quad,
    dry: Dry,
    sides: [Side; 2],
    level: Ramp,
}

impl Processor for Exciter {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let freq = g(P::freq);
        let before = Biquad::highpass(freq, 0.6, sr);
        let after = [Biquad::highpass(freq * 1.3, 0.7, sr), Biquad::lowpass(18500.0, 0.6, sr)];
        let low = Biquad::lowpass(g(P::under), 0.9, sr);
        let (up, down, long) = (pole(0.0015, sr), pole(0.03, sr), pole(0.12, sr));
        let (lean, hits) = (g(P::lean) * 0.8, g(P::hiss) > 0.5);
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        let mut loud = [[0.0; BLOCK]; 2];
        for (c, side) in self.sides.iter_mut().enumerate() {
            for (x, loud) in x[c].iter_mut().zip(&mut loud[c]) {
                let y = before.tick(&mut side.before, *x);
                side.now += (y.abs() - side.now) * if y.abs() > side.now { up } else { down };
                side.long += (side.now - side.long) * long;
                // the curve always gets the same level, whatever comes in
                *x = y / (side.now + 1e-4) * 0.9;
                *loud = side.now * if hits { ((side.now / (side.long + 1e-5) - 1.1) * 1.5).clamp(0.0, 1.0) } else { 1.0 };
            }
        }
        let mut fine = self.quad.up(&x[0], &x[1]);
        for x in &mut fine {
            for x in x {
                *x = bend(*x * 1.5, lean) / 1.5 - *x * 0.72;
            }
        }
        let y = self.quad.down(&fine);
        let (air, deep, mix) = (g(P::air) * 1.4, g(P::deep), g(P::mix));
        let out = &mut out[0];
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = self.dry.tick(l[i], r[i]);
            let [a, b] = [0, 1].map(|c| {
                let side = &mut self.sides[c];
                let mut h = y[c][i] * loud[c][i];
                for (f, state) in after.iter().zip(&mut side.after) {
                    h = f.tick(state, h);
                }
                let [first, second] = &mut side.low;
                let low = low.tick(second, low.tick(first, x[c]));
                side.lows += (low.abs() - side.lows) * if low.abs() > side.lows { up } else { long };
                // more of the soft ones: the tail of the lows, and not their hit
                let low = -low * deep * 1.3 / (1.0 + side.lows * 5.0);
                let wet = (x[c] + h * air + low) * level;
                x[c] + (wet - x[c]) * mix
            });
            (out.l[i], out.r[i]) = (a, b);
        }
    }
}

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin};
use crate::dsp::{Quad, Ramp, Split, db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    push: lin("Input", "Density", -12.0, 12.0, 0.0, "dB"),
    amount: lin("Amount", "Density", 0.0, 1.0, 0.5, ""),
    curve: lin("Curve", "Density", -1.0, 1.0, 0.0, ""),
    bands: choice("Bands", "Density", &["one", "three"], 0),
    over: choice("Over 0 dB", "Density", &["cut", "folds"], 0),
    level: lin("Output", "Density", -24.0, 0.0, -1.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "density",
    title: "Bicycle Pump",
    about: "Makes something louder and nearer without a compressor: nothing moves in time, there is no attack nor release to pump. A curve lifts what is in the middle and leaves the peaks where they were, under 0 dB. `amount` is how much, up to 9 dB of loudness; `curve` goes from only thicker to very full; with three `bands` the lows do not dirty the highs. What comes in over 0 dB is cut, or it folds back, which is softer to the ear if it is little. For the last place of a group or of the mix, before a limiter.",
    color: [70, 92, 60],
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
    build: |_| Box::new(Density { quad: Quad::default(), split: Default::default(), push: Ramp::default(), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Mix, nearer", group: "Groups", params: "amount=0.35 curve=0 level=-1" },
    Preset { name: "Mix, in three", group: "Groups", params: "amount=0.5 bands=three level=-2" },
    Preset { name: "Drums, full", group: "Groups", params: "amount=0.7 curve=0.4 level=-3" },
    Preset { name: "Only thicker", group: "Tracks", params: "amount=1 curve=-1 level=-1" },
    Preset { name: "Voice that does not go away", group: "Tracks", params: "amount=0.8 curve=0.2 level=-4" },
    Preset { name: "No air left", group: "Tracks", params: "push=2 amount=1 curve=0.8 bands=three level=-9" },
];

struct Density {
    quad: Quad,
    split: Split,
    push: Ramp,
    level: Ramp,
}

/// From 0 to 1 in, from 0 to 1 out, over the straight line: `curve` goes from
/// one that is almost it, by the quarter of a sine, to one that gets up at once.
fn full(x: f64, curve: f64) -> f64 {
    let round = (x * std::f64::consts::FRAC_PI_2).sin();
    let other = if curve < 0.0 { x * (1.25 - 0.25 * x * x) } else { 1.0 - (1.0 - x).powi(3) };
    round + (other - round) * curve.abs()
}

fn dense(x: f64, amount: f64, curve: f64, folds: bool) -> f64 {
    let mut a = x.abs();
    if a > 1.0 {
        a = if folds { (2.0 - a).max(0.0) } else { 1.0 };
    }
    (a + (full(a, curve) - a) * amount) * x.signum()
}

impl Processor for Density {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (amount, curve, folds, three) = (g(P::amount), g(P::curve), g(P::over) > 0.5, g(P::bands) > 0.5);
        let at = Split::at(220.0, 2400.0, cx.sr * 4.0);
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        for (i, push) in self.push.to(db(g(P::push)), BLOCK).enumerate() {
            x[0][i] *= push;
            x[1][i] *= push;
        }
        let mut fine = self.quad.up(&x[0], &x[1]);
        let [a, b] = &mut fine;
        for (a, b) in a.iter_mut().zip(b) {
            if three {
                let parts = self.split.tick([*a, *b], &at);
                let y = [0, 1].map(|c| parts.iter().map(|x| dense(x[c], amount, curve, folds)).sum::<f64>());
                // each one can be full by itself, but not all at once
                [*a, *b] = y.map(|y| y.clamp(-1.0, 1.0));
            } else {
                [*a, *b] = [*a, *b].map(|x| dense(x, amount, curve, folds));
            }
        }
        let y = self.quad.down(&fine);
        let out = &mut out[0];
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out.l[i], out.r[i]) = (y[0][i] * level, y[1][i] * level);
        }
    }
}

use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log};
use crate::dsp::{Ramp, Svf, SvfCoef, db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    width: lin("Width", "Stereo", 0.0, 2.0, 1.0, ""),
    mono_under: log("Mono under", "Stereo", 20.0, 500.0, 20.0, "Hz"),
    middle: lin("Middle", "Stereo", -18.0, 12.0, 0.0, "dB"),
    side: lin("Sides", "Stereo", -18.0, 12.0, 0.0, "dB"),
    turn: lin("Turn", "Stereo", -1.0, 1.0, 0.0, ""),
    level: lin("Level", "Stereo", -24.0, 12.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "stereo",
    title: "Stereo",
    about: "How wide something is. `mono_under` puts the lows in the center, for vinyl, clubs and solid basses; `middle` and `side` are the levels of what both sides share and what they do not; `turn` moves the whole image without losing any of it.",
    color: [60, 90, 96],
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
    build: |_| Box::new(Stereo::default()),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Lows in the center", group: "Stereo", params: "mono_under=120" },
    Preset { name: "Wider", group: "Stereo", params: "width=1.4 mono_under=150" },
    Preset { name: "Mono", group: "Stereo", params: "width=0" },
];

#[derive(Default)]
struct Stereo {
    cut: Svf,
    gains: [Ramp; 2],
}

impl Processor for Stereo {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let cut = SvfCoef::new(g(P::mono_under), std::f64::consts::FRAC_1_SQRT_2, cx.sr);
        let cutting = g(P::mono_under) > 20.5;
        let (sin, cos) = (g(P::turn) * std::f64::consts::FRAC_PI_4).sin_cos();
        let level = db(g(P::level));
        let [middle, side] = &mut self.gains;
        let middle = middle.to(db(g(P::middle)) * level, BLOCK);
        let side = side.to(db(g(P::side)) * g(P::width) * level, BLOCK);
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for (i, (middle, side)) in middle.zip(side).enumerate() {
            let m = (l[i] + r[i]) * 0.5 * middle;
            let s = (l[i] - r[i]) * 0.5;
            let high = self.cut.tick(s, &cut).2;
            let s = if cutting { high } else { s } * side;
            let (a, b) = (m + s, m - s);
            out.l[i] = a * cos - b * sin;
            out.r[i] = a * sin + b * cos;
        }
    }
}

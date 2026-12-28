use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Dry, Quad, Ramp, Smooth, Still, db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    shape: choice("Shape", "Drive", &["soft", "hard", "fold", "diode", "fuzz", "octave", "crush"], 0),
    drive: lin("Drive", "Drive", 0.0, 48.0, 12.0, "dB"),
    bias: lin("Bias", "Drive", -1.0, 1.0, 0.0, ""),
    tight: log("Tight", "Before", 10.0, 1000.0, 10.0, "Hz"),
    focus: log("Focus", "Before", 200.0, 5000.0, 900.0, "Hz"),
    push: lin("Push", "Before", -12.0, 18.0, 0.0, "dB"),
    tone: log("Tone", "After", 200.0, 18000.0, 9000.0, "Hz"),
    level: lin("Level", "After", -60.0, 6.0, -6.0, "dB"),
    mix: lin("Mix", "After", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "drive",
    title: "Distortion",
    about: "Distortion at four times the sample rate, without aliasing. `shape`: soft, hard, fold (folds back what does not fit), diode (a pedal), fuzz (lopsided and almost square), octave (rectified) and crush (few bits). Before it, `tight` cuts the lows that muddy, and `push` lifts what is around `focus`; after it, `tone` cuts the highs. `bias` adds even harmonics. An insert: it goes between a source and its channel. For warmth more than dirt, use `saturator` or `tape`.",
    color: [128, 40, 40],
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
    build: |_| Box::new(Drive { quad: Quad::default(), dry: Dry::new(Quad::LATE), smooth: Default::default(), still: Default::default(), before: Default::default(), after: Default::default(), gain: Ramp::default(), settled: false }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Edge", group: "Drive", params: "shape=soft drive=9 bias=0.15 tone=12000 level=-8" },
    Preset { name: "Green pedal", group: "Drive", params: "shape=diode drive=24 tight=300 focus=720 push=9 tone=4200 level=-14" },
    Preset { name: "Wall", group: "Drive", params: "shape=hard drive=30 tight=110 focus=1200 push=6 tone=6000 level=-18" },
    Preset { name: "Old fuzz", group: "Drive", params: "shape=fuzz drive=34 bias=0.4 tight=60 tone=5000 level=-17" },
    Preset { name: "Keys with weight", group: "Drive", params: "shape=hard drive=30 tight=180 focus=1500 push=12 tone=10000 level=-18" },
    Preset { name: "Keys with teeth", group: "Drive", params: "shape=fuzz drive=34 bias=0.4 tight=300 focus=1300 push=12 tone=9000 level=-17" },
    Preset { name: "Octave up", group: "Drive", params: "shape=octave drive=20 tight=80 tone=7000 level=-11" },
    Preset { name: "Dirt below", group: "Parallel", params: "shape=diode drive=30 tight=200 tone=5000 level=-9 mix=0.35" },
    Preset { name: "Folded bass", group: "Parallel", params: "shape=fold drive=14 tight=20 tone=7000 level=-12 mix=0.6" },
    Preset { name: "Eight bits", group: "Lo-fi", params: "shape=crush drive=6 tone=11000 level=0" },
];

struct Drive {
    quad: Quad,
    dry: Dry,
    smooth: [Smooth; 2],
    still: [Still; 2],
    before: [[BiquadState; 2]; 2],
    after: [BiquadState; 2],
    gain: Ramp,
    /// It did not sound yet: it starts at rest, without the jump of its bias.
    settled: bool,
}

impl Processor for Drive {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let shape = g(P::shape) as usize;
        let (mix, level) = (g(P::mix), db(g(P::level)));
        let bias = g(P::bias) * 0.6;
        let before = [Biquad::highpass(g(P::tight), 0.707, cx.sr), Biquad::peak(g(P::focus), 0.7, g(P::push), cx.sr)];
        let after = Biquad::lowpass(g(P::tone), 0.6, cx.sr);
        let open = g(P::tone) > 17_900.0;
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        for (x, states) in x.iter_mut().zip(&mut self.before) {
            for x in x {
                let y = before[0].tick(&mut states[0], *x);
                *x = before[1].tick(&mut states[1], y);
            }
        }
        if !self.settled {
            self.gain.jump(db(g(P::drive)));
        }
        let gains: [f64; BLOCK] = {
            let mut ramp = self.gain.to(db(g(P::drive)), BLOCK);
            std::array::from_fn(|_| ramp.next().unwrap_or(1.0))
        };
        let mut fine = self.quad.up(&x[0], &x[1]);
        let ln_cosh = |x: f64| x.abs() + (-2.0 * x.abs()).exp().ln_1p() - std::f64::consts::LN_2;
        // what stands still at the output only depends on the bias
        let bend = |smooth: &mut Smooth, x: f64, gain: f64| {
            let z = x * gain + bias;
            match shape {
                0 => smooth.tick(z, f64::tanh, ln_cosh),
                1 => smooth.tick(z, |z| z.clamp(-1.0, 1.0), |z| if z.abs() < 1.0 { 0.5 * z * z } else { z.abs() - 0.5 }),
                2 => smooth.tick(z, f64::sin, |z| -z.cos()),
                // two diodes face to face: they open little by little
                3 => smooth.tick(z, |z| z / (1.0 + z * z).sqrt(), |z| (1.0 + z * z).sqrt()) * 0.9 + 0.1 * (0.3 * z).tanh(),
                4 => {
                    // each side has its own limit
                    let z = z * 2.5;
                    smooth.tick(z, |z| if z > 0.0 { z.tanh() } else { 0.6 * (z / 0.35).tanh() }, |z| if z > 0.0 { ln_cosh(z) } else { 0.21 * ln_cosh(z / 0.35) })
                }
                5 => smooth.tick(z, |z| z.abs().tanh() * 1.6, |z| ln_cosh(z) * z.signum() * 1.6),
                _ => {
                    // the steps of few bits, the fewer the more drive
                    let steps = 2f64.powf(8.0 - gain.log2() as f64 * 0.75).max(2.0);
                    (((x + bias / steps) * steps).round() / steps).clamp(-1.0, 1.0)
                }
            }
        };
        for (c, x) in fine.iter_mut().enumerate() {
            let smooth = &mut self.smooth[c];
            if !self.settled {
                bend(smooth, 0.0, gains[0]);
                self.still[c].rest(bend(smooth, 0.0, gains[0]));
            }
            for (i, x) in x.iter_mut().enumerate() {
                *x = self.still[c].tick(bend(smooth, *x, gains[i / 4]), 0.99985);
            }
        }
        self.settled = true;
        let y = self.quad.down(&fine);
        let out = &mut out[0];
        for i in 0..BLOCK {
            let x = self.dry.tick(l[i], r[i]);
            let [a, b] = [0, 1].map(|c| x[c] + (if open { y[c][i] } else { after.tick(&mut self.after[c], y[c][i]) } * level - x[c]) * mix);
            (out.l[i], out.r[i]) = (a, b);
        }
    }
}

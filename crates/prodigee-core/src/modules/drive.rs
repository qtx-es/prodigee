use crate::catalog::{Place, Track, Spec, audio, choice, lin, log};
use crate::dsp::{Ramp, db, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    shape: choice("Shape", "Drive", &["soft", "hard", "fold"], 0),
    drive: lin("Drive", "Drive", 0.0, 40.0, 12.0, "dB"),
    tone: log("Tone", "Drive", 200.0, 18000.0, 9000.0, "Hz"),
    level: lin("Level", "Drive", -60.0, 6.0, -6.0, "dB"),
    mix: lin("Mix", "Drive", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "drive",
    title: "Drive",
    about: "Distortion followed by a low pass (`tone`). An insert: it goes between a source and the mixer.",
    color: [128, 40, 40],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    build: |_| Box::new(Drive::default()),
};

#[derive(Default)]
struct Drive {
    last: [f32; 2],
    low: [f32; 2],
    gain: Ramp,
}

impl Processor for Drive {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let shape = p[P::shape as usize] as usize;
        let curve = |x: f32| match shape {
            0 => x.tanh(),
            1 => x.clamp(-1.0, 1.0),
            _ => x.sin(),
        };
        let mix = p[P::mix as usize];
        let level = db(p[P::level as usize]);
        let tone = pole(1.0 / (std::f32::consts::TAU * p[P::tone as usize]), cx.sr);
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for (i, gain) in self.gain.to(db(p[P::drive as usize]), BLOCK).enumerate() {
            for (c, x) in [l[i], r[i]].into_iter().enumerate() {
                // the curve also in the middle of two samples, against aliasing
                let y = 0.5 * (curve(x * gain) + curve((x + self.last[c]) * 0.5 * gain));
                self.last[c] = x;
                self.low[c] += (y - self.low[c]) * tone;
                let y = x + (self.low[c] * level - x) * mix;
                if c == 0 { out.l[i] = y } else { out.r[i] = y }
            }
        }
    }
}

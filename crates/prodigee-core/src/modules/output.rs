use crate::catalog::{Spec, audio, lin};
use crate::dsp::{Ramp, db, pole};
use crate::engine::{Context, Inputs, Processor, Signal};

crate::params! {
    volume: lin("Volume", "Master", -60.0, 6.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "output",
    title: "Audio Out",
    about: "The way out to the speakers, with a safety limiter at -0.3 dBFS. There is always exactly one, with the id `out`.",
    color: [58, 60, 66],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[],
    build: |sr| Box::new(Output { gain: Ramp::default(), hold: 1.0, release: pole(0.12, sr) }),
};

struct Output {
    gain: Ramp,
    hold: f32,
    release: f32,
}

impl Processor for Output {
    fn process(&mut self, _: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        const CEILING: f32 = 0.966;
        let (l, r) = inputs.audio(0);
        for (i, gain) in self.gain.to(db(p[P::volume as usize]), l.len()).enumerate() {
            let (l, r) = (l[i] * gain, r[i] * gain);
            self.hold += (1.0 - self.hold) * self.release;
            self.hold = self.hold.min(CEILING / l.abs().max(r.abs()).max(CEILING));
            out[0].l[i] = l * self.hold;
            out[0].r[i] = r * self.hold;
        }
    }
}

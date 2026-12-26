use crate::catalog::{Spec, audio, lin, log};
use crate::dsp::{db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    threshold: lin("Threshold", "Compressor", -50.0, 0.0, -18.0, "dB"),
    ratio: log("Ratio", "Compressor", 1.0, 20.0, 3.0, ":1"),
    attack: log("Attack", "Compressor", 0.0005, 0.2, 0.01, "s"),
    release: log("Release", "Compressor", 0.01, 2.0, 0.15, "s"),
    makeup: lin("Makeup", "Compressor", 0.0, 24.0, 0.0, "dB"),
    mix: lin("Mix", "Compressor", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "comp",
    title: "Compressor",
    about: "Compressor. If something is connected to `sidechain`, that decides when it acts: with drums.kick there, a bass or a pad pumps with the kick.",
    color: [96, 98, 56],
    params: PARAMS,
    inputs: &[audio("in"), audio("sidechain")],
    outputs: &[audio("out")],
    build: |_| Box::new(Comp { down: 0.0 }),
};

struct Comp {
    /// Decibels that it is taking away.
    down: f32,
}

impl Processor for Comp {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (attack, release) = (pole(g(P::attack), cx.sr), pole(g(P::release), cx.sr));
        let slope = 1.0 - 1.0 / g(P::ratio);
        let makeup = db(g(P::makeup));
        let (l, r) = inputs.audio(0);
        let key = inputs.audio(if inputs.get(1).is_some() { 1 } else { 0 });
        let out = &mut out[0];
        for i in 0..BLOCK {
            let over = to_db(key.0[i].abs().max(key.1[i].abs())) - g(P::threshold);
            let want = over.max(0.0) * slope;
            self.down += (want - self.down) * if want > self.down { attack } else { release };
            let gain = 1.0 + (10f32.powf(-self.down / 20.0) * makeup - 1.0) * g(P::mix);
            out.l[i] = l[i] * gain;
            out.r[i] = r[i] * gain;
        }
    }
}

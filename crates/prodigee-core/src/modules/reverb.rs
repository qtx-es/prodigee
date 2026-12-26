use crate::catalog::{Place, Track, Spec, audio, lin, log};
use crate::dsp::{Delay, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    predelay: lin("Predelay", "Reverb", 0.0, 0.2, 0.015, "s"),
    size: lin("Size", "Reverb", 0.3, 1.5, 1.0, ""),
    decay: log("Decay", "Reverb", 0.2, 20.0, 2.2, "s"),
    damp: log("Damp", "Reverb", 500.0, 16000.0, 5000.0, "Hz"),
    mix: lin("Mix", "Reverb", 0.0, 1.0, 0.3, ""),
}

pub static SPEC: Spec = Spec {
    kind: "reverb",
    title: "Reverb",
    about: "A room or a hall: `decay` is how long it takes to fade 60 dB, and `damp` where the highs start to die sooner.",
    color: [70, 78, 134],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    build: |sr| {
        Box::new(Reverb {
            pre: Delay::new((sr * 0.25) as usize),
            spread: SPREAD.map(|ms| Delay::new((sr * ms / 1000.0) as usize)),
            lines: LINES.map(|ms| Delay::new((sr * ms * 1.6 / 1000.0) as usize)),
            low: [0.0; 8],
        })
    },
};

const SPREAD: [f32; 4] = [4.77, 3.59, 12.73, 9.31];
const LINES: [f32; 8] = [29.7, 37.1, 41.1, 43.7, 53.3, 61.9, 71.3, 79.1];

struct Reverb {
    pre: Delay,
    spread: [Delay; 4],
    /// Eight echoes that feed each other.
    lines: [Delay; 8],
    low: [f32; 8],
}

impl Processor for Reverb {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let lengths = LINES.map(|ms| ms * g(P::size) / 1000.0);
        let gains = lengths.map(|s| 10f32.powf(-3.0 * s / g(P::decay)));
        let damp = pole(1.0 / (std::f32::consts::TAU * g(P::damp)), cx.sr);
        let mix = g(P::mix);
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            self.pre.push((l[i] + r[i]) * 0.5);
            let mut x = self.pre.read(g(P::predelay) * cx.sr);
            for (line, ms) in self.spread.iter_mut().zip(SPREAD) {
                let old = line.read(ms / 1000.0 * cx.sr - 1.0);
                let new = x - 0.6 * old;
                line.push(new);
                x = old + 0.6 * new;
            }
            let mut echoes = [0.0; 8];
            for k in 0..8 {
                let y = self.lines[k].read(lengths[k] * cx.sr - 1.0);
                self.low[k] += (y - self.low[k]) * damp;
                echoes[k] = self.low[k] * gains[k];
            }
            let shared = echoes.iter().sum::<f32>() * 0.25;
            for (line, echo) in self.lines.iter_mut().zip(echoes) {
                line.push(x * 0.5 + echo - shared);
            }
            let left = echoes[0] - echoes[2] + echoes[4] - echoes[6];
            let right = echoes[1] - echoes[3] + echoes[5] - echoes[7];
            out.l[i] = l[i] + (left * 0.7 - l[i]) * mix;
            out.r[i] = r[i] + (right * 0.7 - r[i]) * mix;
        }
    }
}

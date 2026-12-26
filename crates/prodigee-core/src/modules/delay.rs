use crate::catalog::{Place, Track, Spec, audio, choice, lin, log};
use crate::dsp::{Delay, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    time: choice("Time", "Delay", &["1/16", "1/8", "1/8d", "1/4", "1/4d", "1/2"], 2),
    mode: choice("Mode", "Delay", &["stereo", "ping-pong"], 1),
    feedback: lin("Feedback", "Delay", 0.0, 0.95, 0.4, ""),
    tone: log("Tone", "Delay", 200.0, 16000.0, 4500.0, "Hz"),
    mix: lin("Mix", "Delay", 0.0, 1.0, 0.3, ""),
}

pub static SPEC: Spec = Spec {
    kind: "delay",
    title: "Echo",
    about: "Echo in time with the song (1/8d is a dotted eighth); each repetition is darker (`tone`).",
    color: [40, 104, 112],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    build: |sr| Box::new(Echo { lines: [(); 2].map(|_| Delay::new((sr * 4.5) as usize)), low: [0.0; 2], length: 0.0 }),
};

struct Echo {
    lines: [Delay; 2],
    low: [f32; 2],
    length: f32,
}

impl Processor for Echo {
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let steps = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0][p[P::time as usize] as usize];
        let target = steps * cx.step_seconds * cx.sr;
        if self.length == 0.0 {
            self.length = target;
        }
        let glide = pole(0.08, cx.sr);
        let tone = pole(1.0 / (std::f32::consts::TAU * p[P::tone as usize]), cx.sr);
        let (feedback, mix) = (p[P::feedback as usize], p[P::mix as usize]);
        let cross = p[P::mode as usize] > 0.5;
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            self.length += (target - self.length) * glide;
            let wet = [0, 1].map(|c| self.lines[c].read(self.length - 1.0));
            for (low, wet) in self.low.iter_mut().zip(wet) {
                *low += (wet - *low) * tone;
            }
            if cross {
                self.lines[0].push((l[i] + r[i]) * 0.5 + self.low[1] * feedback);
                self.lines[1].push(self.low[0]);
            } else {
                self.lines[0].push(l[i] + self.low[0] * feedback);
                self.lines[1].push(r[i] + self.low[1] * feedback);
            }
            out.l[i] = l[i] + (wet[0] - l[i]) * mix;
            out.r[i] = r[i] + (wet[1] - r[i]) * mix;
        }
    }
}

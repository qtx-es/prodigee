use crate::catalog::{Place, Preset, Spec, Track, audio, cv, lin, log, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const MOST: usize = 16;

crate::params! {
    voices: whole("Voices", "Unison", 2.0, MOST as f32, 6.0, ""),
    detune: lin("Detune", "Unison", 0.0, 100.0, 14.0, "ct"),
    pitch: lin("Pitch", "Unison", -24.0, 24.0, 0.0, "st"),
    move_: lin("Movement", "Unison", 0.0, 1.0, 0.3, ""),
    grain: log("Grain", "Unison", 0.01, 0.15, 0.045, "s"),
    width: lin("Width", "Output", 0.0, 1.0, 0.9, ""),
    low: log("Low cut", "Output", 10.0, 1000.0, 80.0, "Hz"),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.5, ""),
}

pub static SPEC: Spec = Spec {
    kind: "unison",
    title: "Unison",
    about: "From two to sixteen copies of the sound, each one with its own pitch, place and movement, as if many played the same. `detune` is how far apart they are. With `pitch` they all go to another note: an octave for organs and strings, a fifth for guitars.",
    color: [84, 60, 80],
    params: PARAMS,
    inputs: &[audio("in"), cv("detune_cv")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Wide", group: "Unison", params: "level=3" },
        Preset { name: "A crowd", group: "Unison", params: "voices=16 detune=35 move_=0.7 mix=0.7 grain=0.07 level=4" },
        Preset { name: "Double", group: "Unison", params: "voices=2 detune=9 mix=0.4" },
        Preset { name: "Octave over", group: "Pitch", params: "voices=4 pitch=12 detune=8 mix=0.35 low=300" },
        Preset { name: "Octave under", group: "Pitch", params: "voices=2 pitch=-12 detune=4 mix=0.4 low=20 width=0.2 grain=0.09" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| {
        Box::new(Unison {
            line: [Delay::new((sr * 0.4) as usize), Delay::new((sr * 0.4) as usize)],
            heads: std::array::from_fn(|i| Head { turn: (i as f64 * 0.618).fract(), slow: super::voices::Slow::new(i as u32 * 7 + 1), last: 0.0 }),
            cuts: Default::default(),
            level: Ramp::default(),
        })
    },
};

struct Head {
    turn: f64,
    slow: super::voices::Slow,
    last: f64,
}

struct Unison {
    line: [Delay; 2],
    heads: [Head; MOST],
    cuts: [Svf; 2],
    level: Ramp,
}

impl Processor for Unison {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (l, r) = inputs.audio(0);
        let n = g(P::voices) as usize;
        let size = g(P::grain) * cx.sr;
        let detune = g(P::detune) / 100.0 * (1.0 + inputs.cv(1)).clamp(0.0, 4.0);
        let mut wet = [[0.0; BLOCK]; 2];
        for i in 0..BLOCK {
            self.line[0].push(l[i]);
            self.line[1].push(r[i]);
        }
        for (v, head) in self.heads[..n].iter_mut().enumerate() {
            let place = if n > 1 { v as f64 / (n - 1) as f64 * 2.0 - 1.0 } else { 0.0 };
            let walk = head.slow.tick(6, (0.3 + 0.13 * v as f64) * BLOCK as f64 / cx.sr) * g(P::move_);
            let goal = g(P::pitch) + detune * (place + walk * 0.7);
            let from = head.last;
            head.last = goal;
            // those of the middle are not all in the middle: they alternate
            let pan = g(P::width) * place.abs().max(0.3) * if v % 2 == 0 { -1.0 } else { 1.0 };
            let sides = [(1.0 - pan).min(1.0), (1.0 + pan).min(1.0)];
            let own = (0.004 + 0.0017 * v as f64) * cx.sr;
            for i in 0..BLOCK {
                let up = from + (goal - from) * i as f64 / BLOCK as f64;
                // two heads that go through the line and take over from each other
                head.turn -= ((up / 12.0).exp2() - 1.0) / size;
                head.turn -= head.turn.floor();
                let back = (BLOCK - 1 - i) as f64;
                let w = 0.5 - 0.5 * (head.turn * std::f64::consts::TAU).cos();
                let (a, b) = (head.turn * size, (head.turn + 0.5).fract() * size);
                for s in 0..2 {
                    let y = self.line[s].read_smooth(a + own + back + 1.0) * w + self.line[s].read_smooth(b + own + back + 1.0) * (1.0 - w);
                    wet[s][i] += y * sides[s];
                }
            }
        }
        let k = 1.0 / (n as f64).sqrt();
        let coef = SvfCoef::new(g(P::low), 0.7, cx.sr);
        let mix = g(P::mix);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let y = [0, 1].map(|s| self.cuts[s].tick(wet[s][i] * k, &coef).2 * level);
            (out[0].l[i], out[0].r[i]) = (l[i] * (1.0 - mix) + y[0] * mix, r[i] * (1.0 - mix) + y[1] * mix);
        }
    }
}

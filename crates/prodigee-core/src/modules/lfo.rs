use crate::catalog::{Place, Track, Spec, choice, cv, lin, log};
use crate::dsp::Noise;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

crate::params! {
    shape: choice("Shape", "LFO", &["sine", "triangle", "saw", "square", "random"], 0),
    sync: choice("Sync", "LFO", &["free", "1/16", "1/8", "1/4", "1/2", "1 bar", "2 bars", "4 bars"], 0),
    rate: log("Rate", "LFO", 0.02, 20.0, 1.0, "Hz"),
    depth: lin("Depth", "LFO", 0.0, 1.0, 0.3, ""),
    offset: lin("Offset", "LFO", -1.0, 1.0, 0.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "lfo",
    title: "LFO",
    about: "Slow oscillator for the CV inputs. `rate` only counts when `sync` is free; otherwise a cycle lasts what `sync` says and follows the song.",
    color: [84, 66, 120],
    params: PARAMS,
    inputs: &[],
    outputs: &[cv("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    latency: |_| 0,
    build: |_| Box::new(Lfo { phase: 0.0, random: 0.0, value: 0.0, noise: Noise::new(9) }),
};

struct Lfo {
    phase: f64,
    random: f32,
    value: f32,
    noise: Noise,
}

impl Processor for Lfo {
    fn process(&mut self, cx: &Context, p: &[f32], _: &Inputs, out: &mut [Signal]) {
        let steps = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0][p[P::sync as usize] as usize];
        let last = self.phase;
        self.phase = if steps > 0.0 && cx.playing {
            (cx.from / steps).fract()
        } else {
            let rate = if steps > 0.0 { 1.0 / (steps * cx.step_seconds as f64) } else { p[P::rate as usize] as f64 };
            (last + rate * BLOCK as f64 / cx.sr as f64).fract()
        };
        if self.phase < last {
            self.random = self.noise.tick();
        }
        let x = self.phase as f32;
        let wave = match p[P::shape as usize] as usize {
            0 => (self.phase * TAU).sin() as f32,
            1 => 1.0 - 4.0 * (x - 0.5).abs(),
            2 => 1.0 - 2.0 * x,
            3 => if x < 0.5 { 1.0 } else { -1.0 },
            _ => self.random,
        };
        // the corners take a couple of milliseconds, so that they do not click
        self.value += (wave * p[P::depth as usize] + p[P::offset as usize] - self.value) * 0.6;
        out[0].l.fill(self.value);
        out[0].r.fill(self.value);
    }
}

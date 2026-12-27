use crate::catalog::{Place, Track, Spec, audio, lin, log};
use crate::dsp::{Biquad, BiquadState};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    low_cut: log("Low cut", "EQ", 10.0, 1000.0, 10.0, "Hz"),
    low_freq: log("Low freq", "EQ", 40.0, 600.0, 120.0, "Hz"),
    low: lin("Low", "EQ", -18.0, 18.0, 0.0, "dB"),
    mid_freq: log("Mid freq", "EQ", 100.0, 8000.0, 1000.0, "Hz"),
    mid_q: log("Mid Q", "EQ", 0.3, 8.0, 0.9, ""),
    mid: lin("Mid", "EQ", -18.0, 18.0, 0.0, "dB"),
    high_freq: log("High freq", "EQ", 1500.0, 16000.0, 7000.0, "Hz"),
    high: lin("High", "EQ", -18.0, 18.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "eq",
    title: "EQ",
    about: "Low cut, low shelf, a bell in the middle and high shelf. An insert, for one instrument or between the mixer and the output.",
    color: [50, 82, 112],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Eq::default()),
};

#[derive(Default)]
struct Eq([[BiquadState; 4]; 2]);

impl Processor for Eq {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let bands = [
            // at its minimum it is not there, nor what it turns the phase
            if g(P::low_cut) > 10.1 { Biquad::highpass(g(P::low_cut), 0.707, cx.sr) } else { Biquad::default() },
            Biquad::shelf(1.0, g(P::low_freq), g(P::low), cx.sr),
            Biquad::peak(g(P::mid_freq), g(P::mid_q), g(P::mid), cx.sr),
            Biquad::shelf(-1.0, g(P::high_freq), g(P::high), cx.sr),
        ];
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        let [left, right] = &mut self.0;
        for (x, y, states) in [(l, &mut out.l, left), (r, &mut out.r, right)] {
            for i in 0..BLOCK {
                y[i] = bands.iter().zip(states.iter_mut()).fold(x[i], |x, (band, state)| band.tick(state, x));
            }
        }
    }
}

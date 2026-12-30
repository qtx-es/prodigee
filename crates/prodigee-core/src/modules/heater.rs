use crate::catalog::{Place, Preset, Spec, Track, audio, lin};
use crate::dsp::{Biquad, BiquadState, Dry, Quad, Ramp, Still, bend, db, db_gain, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    heat: lin("Heat", "Valves", 0.0, 1.0, 0.35, ""),
    low: lin("Bass", "Tone", -10.0, 10.0, 0.0, "dB"),
    high: lin("Treble", "Tone", -10.0, 10.0, 0.0, "dB"),
    sag: lin("Sag", "Valves", 0.0, 1.0, 0.4, ""),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "heater",
    title: "Room Heater",
    about: "An old mixer of valves in a box: two stages one after another, the second one pushed by the first, a supply that sinks when it is asked for too much (`sag`), a tired transformer that rounds both ends, and only two knobs of tone, wide and soft. `heat` goes from round to broken, and the level stays. For what is too clean: electric pianos, basses, drums, voices, whole loops.",
    color: [128, 62, 40],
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
    build: |_| Box::new(Heater { quad: Quad::default(), dry: Dry::new(Quad::LATE), sides: Default::default(), gain: Ramp::default(), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Lukewarm", group: "Tracks", params: "heat=0.2 low=1 high=1" },
    Preset { name: "Round bass", group: "Tracks", params: "heat=0.45 low=3 high=-2 level=-1" },
    Preset { name: "Old voice", group: "Tracks", params: "heat=0.6 low=-4 high=3 sag=0.6" },
    Preset { name: "Drums on fire", group: "Tracks", params: "heat=0.75 low=2 high=3 sag=0.7 level=-2" },
    Preset { name: "Loop from a radio", group: "Dirt", params: "heat=0.9 low=-8 high=-3 sag=0.8 level=3" },
    Preset { name: "Behind, burnt", group: "Dirt", params: "heat=1 low=3 sag=1 mix=0.35" },
];

#[derive(Default)]
struct Side {
    tone: [BiquadState; 5],
    still: [Still; 2],
    /// How far the supply has sunk.
    tired: f64,
}

struct Heater {
    quad: Quad,
    dry: Dry,
    sides: [Side; 2],
    gain: Ramp,
    level: Ramp,
}

impl Processor for Heater {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr * 4.0;
        let tone = [
            Biquad::shelf_q(1.0, 130.0, 0.5, g(P::low), sr),
            Biquad::shelf_q(-1.0, 4500.0, 0.5, g(P::high), sr),
            Biquad::highpass(22.0, 0.6, sr),
            Biquad::lowpass(20000.0, 0.7, sr),
            Biquad::peak(70.0, 0.7, 0.8, sr),
        ];
        let (sink, rise, sag) = (pole(0.012, sr), pole(0.14, sr), g(P::sag));
        let (l, r) = inputs.audio(0);
        let mut fine = self.quad.up(l, r);
        let mut gains = [0.0; BLOCK];
        gains.iter_mut().zip(self.gain.to(db_gain(-8.0 + g(P::heat) * 36.0), BLOCK)).for_each(|(to, x)| *to = x);
        for (x, side) in fine.iter_mut().zip(&mut self.sides) {
            for (i, x) in x.iter_mut().enumerate() {
                let gain = gains[i / 4];
                let mut y = *x * gain;
                for n in 0..2 {
                    y = tone[n].tick(&mut side.tone[n], y);
                }
                // what it is asked for sinks the supply: less room and more lean
                let ask = (y.abs() * 0.5).min(1.5);
                side.tired += (ask - side.tired) * if ask > side.tired { sink } else { rise };
                let room = 1.0 / (1.0 + side.tired * sag * 0.9);
                y = side.still[0].tick(bend(y * 0.7 / room, 0.35 + side.tired * sag * 0.25) * room / 0.7, 0.9999);
                y = side.still[1].tick(bend(-y * 0.8, 0.2) / 0.8, 0.9999);
                for n in 2..5 {
                    y = tone[n].tick(&mut side.tone[n], y);
                }
                // what a curve takes away is given back in part, not to get lower
                *x = -y / gain.powf(0.72);
            }
        }
        let y = self.quad.down(&fine);
        let mix = g(P::mix);
        let out = &mut out[0];
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = self.dry.tick(l[i], r[i]);
            let [a, b] = [0, 1].map(|c| x[c] + (y[c][i] * level - x[c]) * mix);
            (out.l[i], out.r[i]) = (a, b);
        }
    }
}

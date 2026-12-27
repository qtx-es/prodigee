use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    amp: choice("Amp", "Amp", &["clean", "crunch", "lead", "modern", "bass round", "bass bite"], 1),
    gain: lin("Gain", "Amp", 0.0, 1.0, 0.5, ""),
    bass: lin("Bass", "Amp", 0.0, 1.0, 0.5, ""),
    middle: lin("Middle", "Amp", 0.0, 1.0, 0.5, ""),
    treble: lin("Treble", "Amp", 0.0, 1.0, 0.5, ""),
    presence: lin("Presence", "Amp", 0.0, 1.0, 0.4, ""),
    master: lin("Master", "Amp", 0.0, 1.0, 0.4, ""),
    sag: lin("Sag", "Amp", 0.0, 1.0, 0.3, ""),
    gate: lin("Gate", "Amp", -90.0, -20.0, -90.0, "dB"),
    cab: choice("Cabinet", "Cabinet", &["none", "1x8 small", "1x12 open", "2x12", "4x12 closed", "4x10 bass", "1x15 bass"], 3),
    place: lin("Mic to edge", "Cabinet", 0.0, 1.0, 0.3, ""),
    far: lin("Mic away", "Cabinet", 0.0, 1.0, 0.1, ""),
    room: lin("Room", "Cabinet", 0.0, 1.0, 0.1, ""),
    level: lin("Level", "Output", -36.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "amp",
    title: "Amps and Cabinets",
    about: "Amplifiers for guitar and bass, with their valves at four times the sample rate: two or three stages that bias themselves when they are pushed, the tone controls where each one has them, a power stage with `sag`, and a cabinet with a microphone that moves from the middle of the cone to its edge (darker) and away. With `cab` at none it can go before other cabinets. Also good for organs, drums and voices.",
    color: [92, 48, 40],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Glass clean", group: "Guitar", params: "amp=clean gain=0.3 treble=0.6 cab=1x12_open room=0.2" },
        Preset { name: "Edge", group: "Guitar", params: "amp=crunch gain=0.4 cab=2x12" },
        Preset { name: "Rhythm wall", group: "Guitar", params: "amp=modern gain=0.65 bass=0.6 middle=0.35 presence=0.55 cab=4x12_closed gate=-60 level=-6" },
        Preset { name: "Singing lead", group: "Guitar", params: "amp=lead gain=0.7 middle=0.7 cab=4x12_closed place=0.45 room=0.25 level=-7" },
        Preset { name: "Round bass", group: "Bass", params: "amp=bass_round gain=0.35 cab=1x15_bass level=-4" },
        Preset { name: "Bass with teeth", group: "Bass", params: "amp=bass_bite gain=0.6 cab=4x10_bass treble=0.6 level=-7" },
        Preset { name: "Box in the corner", group: "Colors", params: "amp=crunch gain=0.6 cab=1x8_small far=0.6 room=0.5 level=-5" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |sr| Box::new(Amp { sides: Default::default(), quad: Quad::default(), sag: 0.0, gate: 0.0, follow: 0.0, dry: Dry::new(Quad::LATE), hall: super::voices::Hall::new(sr), late: std::array::from_fn(|_| Delay::new((sr * 0.05) as usize)), level: Ramp::default() }),
};

/// What each amplifier is made of.
struct Model {
    /// Of the first stage: what it cuts below, and its gain in dB with the knob at the end.
    tight: f64,
    push: f64,
    stages: usize,
    /// Bass, middle and treble: where they act.
    tones: [f64; 3],
    /// The hole in the middle that the tone controls leave.
    scoop: f64,
    even: f64,
}

const MODELS: [Model; 6] = [
    Model { tight: 60.0, push: 26.0, stages: 1, tones: [100.0, 550.0, 3300.0], scoop: 6.0, even: 0.25 },
    Model { tight: 100.0, push: 38.0, stages: 2, tones: [110.0, 700.0, 2800.0], scoop: 3.0, even: 0.2 },
    Model { tight: 160.0, push: 50.0, stages: 2, tones: [120.0, 800.0, 2500.0], scoop: 1.0, even: 0.15 },
    Model { tight: 220.0, push: 58.0, stages: 3, tones: [95.0, 600.0, 3600.0], scoop: 7.0, even: 0.08 },
    Model { tight: 25.0, push: 24.0, stages: 1, tones: [70.0, 450.0, 2200.0], scoop: 2.0, even: 0.3 },
    Model { tight: 35.0, push: 38.0, stages: 2, tones: [75.0, 800.0, 2800.0], scoop: 3.0, even: 0.15 },
];

/// Cabinets as low cut, low resonance, presence and high cut.
const CABS: [([f64; 2], [f64; 3], [f64; 3], [f64; 2], f64); 6] = [
    ([170.0, 0.8], [260.0, 1.4, 5.0], [2600.0, 1.2, 6.0], [5200.0, 0.8], 0.0),
    ([85.0, 0.7], [140.0, 1.1, 2.5], [3000.0, 0.9, 5.0], [5800.0, 0.9], -4.0),
    ([75.0, 0.9], [120.0, 1.2, 3.5], [2800.0, 1.0, 5.0], [5300.0, 1.0], -3.0),
    ([70.0, 1.1], [115.0, 1.4, 5.0], [2500.0, 1.1, 5.5], [4700.0, 1.1], -4.0),
    ([45.0, 0.9], [90.0, 1.2, 4.0], [2200.0, 0.9, 4.0], [6000.0, 0.7], -3.0),
    ([35.0, 0.9], [65.0, 1.1, 4.5], [1200.0, 0.8, 2.0], [3000.0, 0.7], -1.0),
];

#[derive(Default)]
struct Side {
    cut: BiquadState,
    tones: [BiquadState; 4],
    cab: [BiquadState; 7],
    /// Of each stage: how much its bias has moved, its constant and its highs.
    bias: [f64; 3],
    still: [f64; 3],
    dark: [f64; 3],
    power: f64,
}

struct Amp {
    sides: [Side; 2],
    quad: Quad,
    sag: f64,
    gate: f64,
    follow: f64,
    hall: super::voices::Hall,
    late: [Delay; 2],
    dry: Dry,
    level: Ramp,
}

/// A triode: soft on a side, and on the other it stops sooner.
fn valve(x: f64) -> f64 {
    if x > 0.0 { x / (1.0 + x.powf(1.6)).powf(0.625) } else { 0.8 * (x / 0.8).tanh() }
}

impl Processor for Amp {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let m = &MODELS[g(P::amp) as usize];
        let (l, r) = inputs.audio(0);
        let fast = cx.sr * 4.0;
        let (quick, slow) = (pole(0.002, cx.sr), pole(0.08, cx.sr));
        let mut x = [*l, *r];
        let gate = db(g(P::gate));
        for i in 0..BLOCK {
            let loud = x[0][i].abs().max(x[1][i].abs());
            self.follow = loud.max(self.follow * 0.9993);
            let open = g(P::gate) < -89.0 || self.follow > gate;
            self.gate += (if open { 1.0 } else { 0.0 } - self.gate) * if open { quick } else { slow };
            x[0][i] *= self.gate;
            x[1][i] *= self.gate;
        }
        let mut fine = self.quad.up(&x[0], &x[1]);
        let gain = db(m.push * (g(P::gain) * 1.15 - 0.15)) * 1.5;
        let each = gain.powf(1.0 / m.stages as f64);
        let tight = Biquad::highpass(m.tight, 0.7, fast);
        // the knobs in the middle leave what the circuit has: a hole in the mids
        let tones = [
            Biquad::shelf(1.0, m.tones[0] * 2.0, (g(P::bass) - 0.5) * 22.0, fast),
            Biquad::peak(m.tones[1], 0.7, (g(P::middle) - 0.5) * 18.0 - m.scoop, fast),
            Biquad::shelf(-1.0, m.tones[2], (g(P::treble) - 0.5) * 22.0, fast),
            Biquad::shelf(-1.0, 4000.0, g(P::presence) * 9.0, fast),
        ];
        let power = db(g(P::master) * 26.0 - 6.0);
        let makeup = 0.55 / (0.4 + power.powf(0.55) * 0.6);
        let dark = 1.0 - (-std::f64::consts::TAU * 9000.0 / fast).exp();
        let rest = pole(0.02, fast);
        let (fall, back) = (pole(0.01, cx.sr), pole(0.15, cx.sr));
        for i in 0..BLOCK * 4 {
            let mut loud = 0.0f64;
            for (s, side) in self.sides.iter_mut().enumerate() {
                let mut y = tight.tick(&mut side.cut, fine[s][i]);
                for n in 0..m.stages {
                    // pushed, its grid conducts and the point where it works moves
                    let into = y * each - side.bias[n];
                    side.bias[n] += ((into - 0.6).max(0.0) * 0.6 - side.bias[n]) * rest;
                    let z = valve(into + m.even) - valve(m.even);
                    side.still[n] += (z - side.still[n]) * rest * 0.3;
                    side.dark[n] += (z - side.still[n] - side.dark[n]) * dark;
                    // each stage turns it over
                    y = -side.dark[n];
                }
                for (tone, state) in tones.iter().zip(&mut side.tones) {
                    y = tone.tick(state, y);
                }
                let z = y * power * (1.0 - self.sag * 0.6 * g(P::sag));
                loud = loud.max(z.abs());
                side.power = z / (1.0 + z.abs().powf(2.4)).powf(1.0 / 2.4);
                fine[s][i] = side.power * makeup;
            }
            if i % 4 == 0 {
                let want = (loud - 0.5).clamp(0.0, 1.5) / 1.5;
                self.sag += (want - self.sag) * if want > self.sag { fall } else { back };
            }
        }
        let mut wet = self.quad.down(&fine);
        let cab = g(P::cab) as usize;
        if cab > 0 {
            let (low, body, bite, high, trim) = CABS[cab - 1];
            let (place, far) = (g(P::place), g(P::far));
            let top = high[0] * (1.0 - 0.45 * place) * (1.0 - 0.25 * far);
            let filters = [
                Biquad::highpass(low[0], low[1], cx.sr),
                Biquad::peak(body[0], body[1], body[2] * (1.0 - 0.8 * far), cx.sr),
                Biquad::peak(bite[0], bite[1], bite[2] * (1.0 - 1.3 * place), cx.sr),
                // the cone breaks in parts: a hole and a hill
                Biquad::peak(bite[0] * 1.55, 3.0, -7.0 * (1.0 - 0.4 * far), cx.sr),
                Biquad::peak(body[0] * 3.4, 1.6, -4.0, cx.sr),
                Biquad::lowpass(top, 0.54, cx.sr),
                Biquad::lowpass(top * 1.05, 1.3 * high[1], cx.sr),
            ];
            let away = 0.0004 + far * 0.004;
            for (s, side) in self.sides.iter_mut().enumerate() {
                for x in &mut wet[s] {
                    for (f, state) in filters.iter().zip(&mut side.cab) {
                        *x = f.tick(state, *x);
                    }
                    // the floor sends it back a little later
                    self.late[s].push(*x);
                    *x = (*x + self.late[s].read(away * cx.sr * 2.2) * 0.35 * far) * db(trim);
                }
            }
        }
        let room = g(P::room);
        let mix = g(P::mix);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let y = [wet[0][i], wet[1][i]];
            let hall = if room > 0.0 { self.hall.tick(y, 0.15) } else { [0.0; 2] };
            let dry = self.dry.tick(l[i], r[i]);
            (out[0].l[i], out[0].r[i]) = (dry[0] * (1.0 - mix) + (y[0] + hall[0] * room) * level * mix, dry[1] * (1.0 - mix) + (y[1] + hall[1] * room) * level * mix);
        }
    }
}

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin};
use super::heads;
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    amp: choice("Amp", "Amp", &["clean", "crunch", "lead", "modern", "bass round", "bass bite", "round valves", "chime valves", "rock valves", "hot valves", "tight valves", "lead circuit", "modern circuit"], 1),
    gain: lin("Gain", "Amp", 0.0, 1.0, 0.5, ""),
    bass: lin("Bass", "Amp", 0.0, 1.0, 0.5, ""),
    middle: lin("Middle", "Amp", 0.0, 1.0, 0.5, ""),
    treble: lin("Treble", "Amp", 0.0, 1.0, 0.5, ""),
    presence: lin("Presence", "Amp", 0.0, 1.0, 0.4, ""),
    master: lin("Master", "Amp", 0.0, 1.0, 0.4, ""),
    sag: lin("Sag", "Amp", 0.0, 1.0, 0.3, ""),
    input: lin("Input", "Amp", -24.0, 12.0, 0.0, "dB"),
    gate: lin("Gate", "Amp", -90.0, -20.0, -90.0, "dB"),
    cab: choice("Cabinet", "Cabinet", &["none", "1x8 small", "1x12 open", "2x12", "4x12 closed", "4x10 bass", "1x15 bass", "vintage 1", "vintage 2", "vintage 3", "vintage air", "deep 1", "deep 2", "deep 3", "deep 4", "green 1", "green 2", "green vintage", "green deep", "green vintage 2", "deep vintage", "deep vintage air", "dark record"], 3),
    place: lin("Mic to edge", "Cabinet", 0.0, 1.0, 0.3, ""),
    far: lin("Mic away", "Cabinet", 0.0, 1.0, 0.1, ""),
    room: lin("Room", "Cabinet", 0.0, 1.0, 0.1, ""),
    level: lin("Level", "Output", -36.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "amp",
    title: "Amps and Cabinets",
    about: "Amplifiers for guitar and bass. The ones called valves or circuit are the most real: built from the diagram of the circuit, valve by valve, or measured in real ones, at eight times the sample rate; with their knobs in the middle they are as they were found, `input` is how strong the guitar comes in: with less, the palm keeps its blow and soft notes clean up. `gain` is only colour and `master` pushes the power valves. `round` is the big clean one, `chime` breaks up early, `rock` crunches, `hot` and `lead circuit` have a lot of gain, `tight` and `modern circuit` are for low tunings. The other six are simpler and cost less. The cabinets from `vintage 1` on are real loudspeakers (four of twelve inches) with real microphones; the others are calculated. The microphone moves from the middle of the cone to its edge (darker) and away. For the walls of guitars, play it twice, one at each side, with different cabinets. With `cab` at none it can go before other cabinets. Also good for organs, drums and voices.",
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
        Preset { name: "Big and clean", group: "Valves", params: "amp=round_valves gain=0.45 cab=vintage_3 presence=0.55 room=0.2" },
        Preset { name: "Breaking up", group: "Valves", params: "amp=chime_valves gain=0.3 cab=green_vintage_2 presence=0.5 room=0.15" },
        Preset { name: "Seventies riff", group: "Valves", params: "amp=rock_valves gain=0.6 master=0.55 cab=green_1 presence=0.65 room=0.12" },
        Preset { name: "Wall, left", group: "Valves", params: "amp=tight_valves gain=0.42 cab=vintage_1 gate=-62 room=0.05 level=-3" },
        Preset { name: "Wall, right", group: "Valves", params: "amp=modern_circuit gain=0.45 cab=green_vintage gate=-62 room=0.05 level=-2" },
        Preset { name: "Tight riff, left", group: "Valves", params: "amp=lead_circuit input=-12 gain=0.3 bass=0.85 middle=0.5 treble=0.65 presence=0.75 cab=dark_record gate=-66 room=0.05 level=-2" },
        Preset { name: "Tight riff, right", group: "Valves", params: "amp=hot_valves input=-12 gain=0.3 bass=0.85 middle=0.5 treble=0.65 presence=0.7 cab=vintage_1 gate=-66 room=0.05 level=-3" },
        Preset { name: "Funk", group: "Valves", params: "amp=round_valves gain=0.3 bass=0.35 middle=0.45 treble=0.7 presence=0.7 cab=2x12 room=0.12" },
        Preset { name: "Lead that sings", group: "Valves", params: "amp=hot_valves gain=0.5 middle=0.6 cab=vintage_2 room=0.2" },
        Preset { name: "Dark record", group: "Valves", params: "amp=lead_circuit gain=0.45 cab=dark_record gate=-60 room=0.08 level=-2" },
        Preset { name: "Keys, middle", group: "Keys", params: "amp=hot_valves gain=0.7 bass=0.35 middle=0.7 treble=0.7 presence=0.7 cab=vintage_1 gate=-60 room=0.1 level=-3" },
        Preset { name: "Keys, sides", group: "Keys", params: "amp=tight_valves gain=0.55 bass=0.35 middle=0.7 treble=0.7 presence=0.7 cab=vintage_1 gate=-48 room=0.05 level=-5" },
        Preset { name: "Round bass", group: "Bass", params: "amp=bass_round gain=0.35 cab=1x15_bass level=-4" },
        Preset { name: "Bass with teeth", group: "Bass", params: "amp=bass_bite gain=0.6 cab=4x10_bass treble=0.6 level=-7" },
        Preset { name: "Box in the corner", group: "Colors", params: "amp=crunch gain=0.6 cab=1x8_small far=0.6 room=0.5 level=-5" },
    ],
    sampler: false,
    zones: 0,
    latency: |p| late(p[P::amp as usize]),
    plugin: None,
    build: |sr| Box::new(Amp { sides: Default::default(), quad: Quad::default(), sag: 0.0, gate: 0.0, input: Ramp::default(), follow: 0.0, dry: std::array::from_fn(|_| Delay::new(256)), new: heads::heads(sr), heads: std::array::from_fn(|_| heads::side(sr)), cabinet: heads::Cabinet::new(sr), which: None, same: true, turned: [f64::NAN; 6], loud: 0.0, hall: super::voices::Hall::new(sr), late: std::array::from_fn(|_| Delay::new((sr * 0.05) as usize)), level: Ramp::default() }),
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

#[derive(Default, Clone)]
struct Side {
    /// Blocks in silence.
    idle: u32,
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
    input: Ramp,
    follow: f64,
    hall: super::voices::Hall,
    late: [Delay; 2],
    dry: [Delay; 2],
    /// The ones of valves as they are made, and those that sound at each side.
    new: std::sync::Arc<Vec<heads::Head>>,
    heads: [Vec<heads::Head>; 2],
    cabinet: heads::Cabinet,
    which: Option<usize>,
    /// The same has come by both sides since it started: one is enough.
    same: bool,
    turned: [f64; 6],
    loud: f64,
    level: Ramp,
}

/// A triode: soft on a side, and on the other it stops sooner.
fn valve(x: f64) -> f64 {
    if x > 0.0 { x / (1.0 + x.powf(1.6)).powf(0.625) } else { 0.8 * (x / 0.8).tanh() }
}

fn late(amp: f64) -> usize {
    (amp as usize).checked_sub(MODELS.len()).map_or(Quad::LATE, |k| heads::LATE[k.min(heads::MANY - 1)])
}

/// How loud each one of valves comes out, in dB, with the gain at 0, 0.25, 0.5,
/// 0.75 and 1, and the master at 0, 0.4 and 1, so that they only change the colour.
const LOUD: [[[f64; 3]; 5]; heads::MANY] = [
    [[-62.0, -49.8, -31.5], [-52.0, -39.8, -21.5], [-42.0, -29.8, -11.0], [-32.1, -19.9, 1.5], [-23.5, -10.9, 10.7]],
    [[14.5, 14.5, 14.5], [17.9, 17.9, 17.9], [19.0, 19.0, 19.0], [19.1, 19.1, 19.1], [19.2, 19.2, 19.2]],
    [[-9.9, 1.7, 14.2], [-0.3, 9.9, 15.9], [8.2, 14.8, 16.2], [14.0, 16.0, 16.4], [15.8, 16.2, 16.5]],
    [[16.0, 16.0, 16.0], [17.3, 17.3, 17.3], [17.7, 17.7, 17.7], [17.9, 17.9, 17.9], [17.4, 17.4, 17.4]],
    [[16.3, 16.3, 16.3], [16.7, 16.7, 16.7], [16.6, 16.6, 16.6], [16.6, 16.6, 16.6], [16.6, 16.6, 16.6]],
    [[11.6, 16.1, 17.0], [15.7, 16.7, 17.2], [16.7, 17.1, 17.3], [17.0, 17.2, 17.3], [17.0, 17.2, 17.2]],
    [[2.6, 13.3, 17.0], [4.3, 14.4, 17.3], [5.1, 14.9, 17.5], [5.2, 14.9, 17.4], [5.3, 15.0, 17.4]],
];

impl Amp {
    fn valves(&mut self, which: usize, mut x: [[f64; BLOCK]; 2], p: &[f64], sr: f64) -> [[f64; BLOCK]; 2] {
        let g = |i: P| p[i as usize];
        let which = which.min(heads::MANY - 1);
        let (gain, master) = (g(P::gain), g(P::master));
        let turned = [gain, g(P::bass), g(P::middle), g(P::treble), ((master - 0.4) * 3.5).exp(), g(P::sag) / 0.3];
        if self.which != Some(which) {
            self.which = Some(which);
            self.heads.iter_mut().for_each(|h| h[which].rest(&self.new[which]));
            (self.same, self.turned) = (true, [f64::NAN; 6]);
        }
        if self.same && x[0] != x[1] {
            self.same = false;
            let [a, b] = &mut self.heads;
            b[which].rest(&a[which]);
        }
        let table = &LOUD[which];
        let (u, v) = (gain * 4.0, if master < 0.4 { master / 0.4 } else { 1.0 + (master - 0.4) / 0.6 });
        let (i, j) = ((u as usize).min(3), (v as usize).min(1));
        let (u, v) = (u - i as f64, v - j as f64);
        let row = |i: usize| table[i][j] + (table[i][j + 1] - table[i][j]) * v;
        let want = db(-(row(i) + (row(i + 1) - row(i)) * u));
        if self.turned[0].is_nan() {
            self.loud = want;
        }
        let from = self.loud;
        self.loud += (want - from) * 0.1;
        let tones = [Biquad::shelf(1.0, 130.0, (turned[1] - 0.5) * 20.0, sr), Biquad::peak(650.0, 0.7, (turned[2] - 0.5) * 18.0, sr), Biquad::shelf(-1.0, 2600.0, (turned[3] - 0.5) * 20.0, sr)];
        let presence = Biquad::shelf(-1.0, 4000.0, (g(P::presence) - 0.4) * 10.0, sr);
        let under = Biquad::highpass(25.0, 0.7, sr);
        for (s, y) in x.iter_mut().enumerate().take(if self.same { 1 } else { 2 }) {
            let head = &mut self.heads[s][which];
            if self.turned != turned || !self.same {
                head.turn(turned);
            }
            // a strong chord is some -18 dB at its jack
            y.iter_mut().for_each(|x| *x *= 0.5);
            // with nothing in it or left in it, it does not work
            let side = &mut self.sides[s];
            let heard = y.iter().any(|x| x.abs() > 1e-8);
            side.idle = if heard { 0 } else { side.idle.saturating_add(1) };
            if side.idle > 750 {
                *y = [0.0; BLOCK];
                continue;
            }
            head.run(y);
            let side = &mut self.sides[s];
            for (i, x) in y.iter_mut().enumerate() {
                if !head.has_tone() {
                    for (f, state) in tones.iter().zip(&mut side.tones) {
                        *x = f.tick(state, *x);
                    }
                }
                let y = under.tick(&mut side.cut, presence.tick(&mut side.tones[3], *x));
                *x = y * (from + (self.loud - from) * (i + 1) as f64 / BLOCK as f64);
            }
        }
        self.turned = turned;
        if self.same {
            x[1] = x[0];
            self.sides[1] = self.sides[0].clone();
        }
        x
    }

    fn simple(&mut self, m: &Model, x: [[f64; BLOCK]; 2], p: &[f64], sr: f64) -> [[f64; BLOCK]; 2] {
        let g = |i: P| p[i as usize];
        let fast = sr * 4.0;
        self.which = None;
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
        let (fall, back) = (pole(0.01, sr), pole(0.15, sr));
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
        self.quad.down(&fine)
    }
}

impl Processor for Amp {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let m = &MODELS[(g(P::amp) as usize).min(MODELS.len() - 1)];
        let (l, r) = inputs.audio(0);
        let (quick, slow) = (pole(0.002, cx.sr), pole(0.08, cx.sr));
        let mut x = [*l, *r];
        let gate = db(g(P::gate));
        for (i, input) in self.input.to(db(g(P::input)), BLOCK).enumerate() {
            let loud = x[0][i].abs().max(x[1][i].abs());
            self.follow = loud.max(self.follow * 0.9993);
            let open = g(P::gate) < -89.0 || self.follow > gate;
            self.gate += (if open { 1.0 } else { 0.0 } - self.gate) * if open { quick } else { slow };
            x[0][i] *= self.gate * input;
            x[1][i] *= self.gate * input;
        }
        let cab = g(P::cab) as usize;
        let valves = (g(P::amp) as usize).checked_sub(MODELS.len());
        let mut wet = if let Some(which) = valves { self.valves(which, x, p, cx.sr) } else { self.simple(m, x, p, cx.sr) };
        if cab > CABS.len() {
            self.cabinet.run(cab - 1 - CABS.len(), &mut wet);
            // the edge of the cone is darker, and from away the lows are thinner
            let (place, far) = (g(P::place) - 0.3, g(P::far) - 0.1);
            let filters = [Biquad::shelf(-1.0, 2600.0, -9.0 * place, cx.sr), Biquad::shelf(1.0, 160.0, -7.0 * far, cx.sr), Biquad::shelf(-1.0, 6000.0, -5.0 * far, cx.sr)];
            for (s, side) in self.sides.iter_mut().enumerate() {
                for x in &mut wet[s] {
                    for (f, state) in filters.iter().zip(&mut side.cab) {
                        *x = f.tick(state, *x);
                    }
                    self.late[s].push(*x);
                    *x += self.late[s].read((0.001 + far.max(0.0) * 0.008) * cx.sr) * 0.35 * far.max(0.0);
                }
            }
        } else if cab > 0 {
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
        let late = late(g(P::amp)) as f64;
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let y = [wet[0][i], wet[1][i]];
            let hall = if room > 0.0 { self.hall.tick(y, 0.15) } else { [0.0; 2] };
            self.dry[0].push(l[i]);
            self.dry[1].push(r[i]);
            let dry = [0, 1].map(|s: usize| self.dry[s].read(late));
            (out[0].l[i], out[0].r[i]) = (dry[0] * (1.0 - mix) + (y[0] + hall[0] * room) * level * mix, dry[1] * (1.0 - mix) + (y[1] + hall[1] * room) * level * mix);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chord of guitar through one of the valve ones: how much louder it comes
    /// out, in dB, how late in samples, and the seconds that a second takes.
    fn through(which: usize, gain: f64, master: f64) -> (f64, usize, f64) {
        const SR: f64 = 48000.0;
        let mut out: Vec<heads::Head> = heads::side(SR);
        let head = &mut out[which];
        head.turn([gain, 0.5, 0.5, 0.5, ((master - 0.4) * 3.5).exp(), 1.0]);
        // what a knob moves inside takes a moment to rest
        for _ in 0..1500 {
            head.run(&mut [0.0; BLOCK]);
        }
        let n = SR as usize / 2 / BLOCK * BLOCK;
        let mut x: Vec<f64> = (0..n).map(|i| {
            let t = i as f64 / SR;
            [110.0, 164.8, 220.0, 329.6].iter().map(|f| (t * f * std::f64::consts::TAU).sin()).sum::<f64>() * 0.09 * (-3.0 * t).exp()
        }).collect();
        let dry = x.clone();
        let start = std::time::Instant::now();
        x.chunks_mut(BLOCK).for_each(|b| head.run(b));
        let took = start.elapsed().as_secs_f64() * 2.0;
        let power = |x: &[f64]| x.iter().map(|x| x * x).sum::<f64>();
        // those that have an odd number of valves turn it over
        let like = |lag: usize| dry[..n - lag].iter().zip(&x[lag..]).map(|(a, b)| a * b).sum::<f64>().abs();
        let lag = (0..400).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap();
        (10.0 * (power(&x) / power(&dry) / 4.0).log10(), lag, took)
    }

    /// Nobody waits long for the first one.
    #[test]
    fn they_are_made_at_once() {
        let start = std::time::Instant::now();
        heads::heads(48000.0);
        let heads = start.elapsed().as_secs_f64();
        heads::Cabinet::new(48000.0);
        let all = start.elapsed().as_secs_f64();
        println!("{heads:.3} s and {:.3} s for the speakers", all - heads);
        assert!(all < 4.0);
    }

    /// At rest they give nothing, and turning a knob is not a blow.
    #[test]
    fn at_rest_there_is_nothing() {
        for which in 0..heads::MANY {
            let head = &mut heads::side(48000.0)[which];
            let mut peaks = [0.0f64; 3];
            for (peak, gain) in peaks.iter_mut().zip([0.5, 0.45, 0.9]) {
                head.turn([gain, 0.6, 0.4, 0.5, 1.3, 1.0]);
                for _ in 0..400 {
                    let mut x = [0.0; BLOCK];
                    head.run(&mut x);
                    *peak = x.iter().fold(*peak, |a, x| a.max(x.abs()));
                }
            }
            println!("{which} {peaks:.6?}");
            assert!(peaks.iter().all(|p| *p < 5e-3), "{which} {peaks:?}");
        }
    }

    /// Writes the table of `LOUD`.
    #[test]
    #[ignore = "it is for making the table"]
    fn how_loud() {
        for which in 0..heads::MANY {
            let (_, lag, took) = through(which, 0.5, 0.4);
            println!("    // late {lag}, {took:.3} of the time\n    {:.1?},", [0.0, 0.25, 0.5, 0.75, 1.0].map(|g| [0.0, 0.4, 1.0].map(|m| through(which, g, m).0)));
        }
    }
}

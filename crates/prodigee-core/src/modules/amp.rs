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
    mic: choice("Microphone", "Cabinet", &MICS, 0),
    first: choice("First valve", "Valves", &["12AX7", "12AT7", "12AY7", "12AU7"], 0),
    last: choice("Power valves", "Valves", &["as they were", "6V6", "6L6", "EL34", "EL84", "6550"], 0),
    bias: lin("Bias", "Valves", -1.0, 1.0, 0.0, ""),
    iron: lin("Transformer", "Valves", 0.0, 1.0, 0.0, ""),
    second: lin("Blend", "Second microphone", 0.0, 1.0, 0.0, ""),
    place2: lin("Mic 2 to edge", "Second microphone", 0.0, 1.0, 0.75, ""),
    far2: lin("Mic 2 away", "Second microphone", 0.0, 1.0, 0.35, ""),
    mic2: choice("Microphone 2", "Second microphone", &MICS, 2),
    flip: choice("Turned over", "Second microphone", &["off", "on"], 0),
    aligned: choice("In time", "Second microphone", &["off", "on"], 0),
    level: lin("Level", "Output", -36.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "amp",
    title: "Amps and Cabinets",
    about: "Amplifiers for guitar and bass. The ones called valves or circuit are the most real: built from the diagram of the circuit, valve by valve, or measured in real ones, at eight times the sample rate; with their knobs in the middle they are as they were found, `input` is how strong the guitar comes in: with less, the palm keeps its blow and soft notes clean up. `gain` is only colour and `master` pushes the power valves. `round` is the big clean one, `chime` breaks up early, `rock` crunches, `hot` and `lead circuit` have a lot of gain, `tight` and `modern circuit` are for low tunings. The other six are simpler and cost less. The cabinets from `vintage 1` on are real loudspeakers (four of twelve inches) with real microphones; the others are calculated. The microphone moves from the middle of the cone to its edge (darker) and away. `second` blends in another one with its own place, distance and kind: apart from the first it arrives later and some frequencies cancel, which is half of the sound of many records; `aligned` puts them in time. `first` is the valve at the entrance (12AX7 the most gain, 12AU7 the least and cleanest), `last` the power ones (6V6 and EL84 give in soon, 6L6 wide and firm, EL34 with middle, 6550 almost never), `bias` cold is rough and dry and hot is thick and soft, and `iron` is an output transformer that the lows fill. For the walls of guitars, play it twice, one at each side, with different cabinets. With `cab` at none it can go before other cabinets. Also good for organs, drums and voices.",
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
        Preset { name: "Two on the cone", group: "Two microphones", params: "amp=rock_valves gain=0.55 cab=green_1 place=0.15 mic=moving_coil second=0.45 place2=0.7 far2=0.05 mic2=ribbon aligned=on iron=0.3 room=0.1 level=-1" },
        Preset { name: "Hollow and far", group: "Two microphones", params: "amp=chime_valves gain=0.35 cab=green_vintage last=EL84 bias=0.3 second=0.5 place2=0.4 far2=0.6 mic2=condenser room=0.2 level=1" },
        Preset { name: "Tired valves", group: "Two microphones", params: "amp=round_valves gain=0.7 last=6V6 bias=-0.7 iron=0.7 cab=vintage_2 mic=ribbon place=0.4 second=0.3 mic2=condenser far2=0.8 room=0.25 level=2" },
        Preset { name: "Iron bass", group: "Bass", params: "amp=round_valves gain=0.55 bass=0.6 first=12AY7 last=6550 iron=0.75 cab=1x15_bass mic=big_coil second=0.35 place2=0.1 far2=0 mic2=moving_coil aligned=on level=0" },
        Preset { name: "Box in the corner", group: "Colors", params: "amp=crunch gain=0.6 cab=1x8_small far=0.6 room=0.5 level=-5" },
    ],
    sampler: false,
    zones: 0,
    latency: |p| late(p[P::amp as usize]),
    plugin: None,
    build: |sr| Box::new(Amp { sides: Default::default(), quad: Quad::default(), sag: 0.0, gate: 0.0, input: Ramp::default(), follow: 0.0, dry: std::array::from_fn(|_| Delay::new(256)), new: heads::heads(sr), heads: std::array::from_fn(|_| heads::side(sr)), cabinet: heads::Cabinet::new(sr), which: None, same: true, turned: [f64::NAN; 9], loud: 0.0, iron: 0.0, hall: super::voices::Hall::new(sr), mics: std::array::from_fn(|_| std::array::from_fn(|_| Mic::new(sr))), second: Ramp::default(), level: Ramp::default() }),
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
    /// Of the transformer: what fills it, what did not fit, and its highs.
    core: [f64; 3],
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
    /// Of each side, both microphones, and how much there is of the second one.
    mics: [[Mic; 2]; 2],
    second: Ramp,
    dry: [Delay; 2],
    /// The ones of valves as they are made, and those that sound at each side.
    new: std::sync::Arc<Vec<heads::Head>>,
    heads: [Vec<heads::Head>; 2],
    cabinet: heads::Cabinet,
    which: Option<usize>,
    /// The same has come by both sides since it started: one is enough.
    same: bool,
    turned: [f64; 9],
    loud: f64,
    iron: f64,
    level: Ramp,
}

/// The kinds of microphone.
const MICS: [&str; 5] = ["as it was", "moving coil", "ribbon", "condenser", "big coil"];

/// One microphone at one side.
struct Mic {
    cab: [BiquadState; 9],
    floor: Delay,
    /// The other one was closer.
    later: Delay,
    wait: f64,
}

impl Mic {
    fn new(sr: f64) -> Mic {
        Mic { cab: Default::default(), floor: Delay::new((sr * 0.05) as usize), later: Delay::new((sr * 0.004) as usize), wait: 0.0 }
    }

    /// `wait`: samples that it is behind the other one.
    fn run(&mut self, m: &Placed, wait: f64, x: &mut [f64; BLOCK]) {
        for x in x {
            for (f, state) in m.filters[..m.many].iter().zip(&mut self.cab) {
                *x = f.tick(state, *x);
            }
            // the floor sends it back a little later
            self.floor.push(*x);
            *x = (*x + self.floor.read(m.floor.0) * 0.35 * m.floor.1) * m.trim;
            self.later.push(*x);
            if self.wait != wait {
                self.wait += (wait - self.wait) * 0.001;
                if (wait - self.wait).abs() < 1e-4 {
                    self.wait = wait;
                }
            }
            if self.wait > 0.0 {
                *x = self.later.read(self.wait);
            }
        }
    }
}

/// What a microphone hears from where it is.
struct Placed {
    filters: [Biquad; 9],
    many: usize,
    /// Samples until the floor, and how much comes from there.
    floor: (f64, f64),
    trim: f64,
    /// Metres to the cone.
    away: f64,
}

impl Placed {
    fn new(p: &[f64], second: bool, sr: f64) -> Placed {
        let g = |i: P| p[i as usize];
        let cab = g(P::cab) as usize;
        let (place, far, kind) = if second { (g(P::place2), g(P::far2), g(P::mic2)) } else { (g(P::place), g(P::far), g(P::mic)) };
        let mut m = Placed { filters: [Biquad::default(); 9], many: 0, floor: (0.0, 0.0), trim: 1.0, away: 0.02 + 0.45 * far };
        if cab > CABS.len() {
            // the edge of the cone is darker, and from away the lows are thinner
            let (place, far) = (place - 0.3, far - 0.1);
            m.add(&[Biquad::shelf(-1.0, 2600.0, -9.0 * place, sr), Biquad::shelf(1.0, 160.0, -7.0 * far, sr), Biquad::shelf(-1.0, 6000.0, -5.0 * far, sr)]);
            m.floor = ((0.001 + far.max(0.0) * 0.008) * sr, far.max(0.0));
        } else if cab > 0 {
            let (low, body, bite, high, trim) = CABS[cab - 1];
            let top = high[0] * (1.0 - 0.45 * place) * (1.0 - 0.25 * far);
            m.add(&[
                Biquad::highpass(low[0], low[1], sr),
                Biquad::peak(body[0], body[1], body[2] * (1.0 - 0.8 * far), sr),
                Biquad::peak(bite[0], bite[1], bite[2] * (1.0 - 1.3 * place), sr),
                // the cone breaks in parts: a hole and a hill
                Biquad::peak(bite[0] * 1.55, 3.0, -7.0 * (1.0 - 0.4 * far), sr),
                Biquad::peak(body[0] * 3.4, 1.6, -4.0, sr),
                Biquad::lowpass(top, 0.54, sr),
                Biquad::lowpass(top * 1.05, 1.3 * high[1], sr),
            ]);
            (m.floor, m.trim) = (((0.0004 + far * 0.004) * sr * 2.2, far), db(trim));
        }
        match kind as usize {
            // it bites, and has little below
            1 => m.add(&[Biquad::shelf(1.0, 130.0, -3.0, sr), Biquad::peak(5200.0, 0.8, 4.0, sr)]),
            // round, and falls at the top
            2 => m.add(&[Biquad::shelf(1.0, 180.0, 2.5, sr), Biquad::shelf(-1.0, 4500.0, -5.0, sr)]),
            3 => m.add(&[Biquad::peak(350.0, 0.7, -1.5, sr), Biquad::shelf(-1.0, 7500.0, 3.5, sr)]),
            4 => m.add(&[Biquad::shelf(1.0, 110.0, 4.0, sr), Biquad::peak(420.0, 0.8, -5.0, sr)]),
            _ => {}
        }
        m
    }

    fn add(&mut self, all: &[Biquad]) {
        self.filters[self.many..][..all.len()].copy_from_slice(all);
        self.many += all.len();
    }

    /// What it does to a frequency, without its loudspeaker if it was a real one.
    fn turn(&self, freq: f64, wait: f64, sr: f64) -> [f64; 2] {
        let times = |a: [f64; 2], b: [f64; 2]| [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]];
        let late = |samples: f64, k: f64| {
            let (sin, cos) = (std::f64::consts::TAU * freq * samples / sr).sin_cos();
            [k * cos, -k * sin]
        };
        let all = self.filters[..self.many].iter().fold([self.trim, 0.0], |a, f| times(a, f.turn(freq, sr)));
        let floor = late(self.floor.0, 0.35 * self.floor.1);
        times(times(all, [1.0 + floor[0], floor[1]]), late(wait, 1.0))
    }
}

/// Samples that each microphone waits for the other.
fn waits(p: &[f64], a: &Placed, b: &Placed, sr: f64) -> [f64; 2] {
    if p[P::second as usize] <= 0.0 || p[P::aligned as usize] > 0.5 {
        return [0.0; 2];
    }
    let later = (b.away - a.away) / 343.0 * sr;
    [(-later).max(0.0), later.max(0.0)]
}

/// How each frequency comes to the first microphone, to the second and to what is
/// made with both, in dB. For the screen.
pub fn heard(p: &[f64], freqs: &[f64]) -> [Vec<f64>; 3] {
    const SR: f64 = 48000.0;
    let cab = p[P::cab as usize] as usize;
    let speaker = if cab > CABS.len() { heads::answer(cab - 1 - CABS.len(), freqs) } else { vec![0.0; freqs.len()] };
    let (a, b) = (Placed::new(p, false, SR), Placed::new(p, true, SR));
    let wait = waits(p, &a, &b, SR);
    let second = p[P::second as usize];
    let sign = if p[P::flip as usize] > 0.5 { -1.0 } else { 1.0 };
    let mut out: [Vec<f64>; 3] = Default::default();
    for (f, speaker) in freqs.iter().zip(speaker) {
        let (x, y) = (a.turn(*f, wait[0], SR), b.turn(*f, wait[1], SR));
        let both = [0, 1].map(|i| x[i] * (1.0 - second) + y[i] * second * sign);
        for (out, z) in out.iter_mut().zip([x, y, both]) {
            out.push(speaker + 20.0 * z[0].hypot(z[1]).max(1e-6).log10());
        }
    }
    out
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

/// What the valves that are changed do to the level, in dB, with the knobs in the
/// middle: the first one as 12AT7, 12AY7 and 12AU7; the last ones as 6V6, 6L6,
/// EL34, EL84 and 6550; and these all the way cold and hot.
const SWAPPED: [[f64; 10]; heads::MANY] = [
    [-3.1, -4.8, -11.3, 3.6, 4.3, 6.4, 11.5, 5.3, -8.2, 11.5],
    [-0.3, -0.6, -2.2, -3.6, 1.0, 0.0, -5.5, 2.2, -1.0, 0.0],
    [-0.8, -1.3, -5.0, -3.1, -2.9, -2.1, -0.6, -3.0, 0.1, -0.2],
    [-0.1, -0.2, -0.8, -4.1, 1.5, 0.0, -6.0, 3.2, 0.0, 0.0],
    [0.1, 0.1, 0.0, -4.0, 1.5, 0.0, -5.8, 3.8, -0.1, 0.0],
    [-0.1, -0.2, -0.4, -0.9, -0.8, -1.0, -0.9, -1.0, 0.0, 0.0],
    [-0.1, -0.1, -0.4, -7.3, -6.9, -4.8, -0.6, -6.5, -1.1, -0.7],
];

/// The same for one that is chosen.
fn swapped(which: usize, first: f64, last: f64, bias: f64) -> f64 {
    let row = &SWAPPED[which];
    let one = |from: usize, i: f64| (i as usize).checked_sub(1).map_or(0.0, |i| row[from + i]);
    one(0, first) + one(3, last) + if bias < 0.0 { -bias * row[8] } else { bias * row[9] }
}

impl Amp {
    /// The transformer after the power valves: what the lows fill it with does not
    /// go through, and its wires lose some highs.
    fn transformer(&mut self, amount: f64, x: &mut [[f64; BLOCK]; 2], sr: f64) {
        let (from, to) = (self.iron, amount);
        self.iron = amount;
        if from <= 0.0 && to <= 0.0 {
            return;
        }
        let (fill, high) = (1.0 - (-std::f64::consts::TAU * 30.0 / sr).exp(), 1.0 - (-std::f64::consts::TAU * 7000.0 / sr).exp());
        for (x, side) in x.iter_mut().zip(&mut self.sides) {
            let [flux, lost, top] = &mut side.core;
            for (i, x) in x.iter_mut().enumerate() {
                let iron = from + (to - from) * (i + 1) as f64 / BLOCK as f64;
                let k = 14.0 * iron;
                *flux += (*x - *flux) * fill;
                let f = *flux * k;
                let over = if k > 1e-6 { (f - f / (1.0 + f.powi(4)).powf(0.25)) / k } else { 0.0 };
                // the flux is what the voltage added up: back to voltage
                *x -= over + (over - *lost) * (1.0 - fill) / fill;
                *lost = over;
                *top += (*x - *top) * high;
                *x += (*top - *x) * iron * 0.7;
            }
        }
    }

    fn valves(&mut self, which: usize, mut x: [[f64; BLOCK]; 2], p: &[f64], sr: f64) -> [[f64; BLOCK]; 2] {
        let g = |i: P| p[i as usize];
        let which = which.min(heads::MANY - 1);
        let (gain, master) = (g(P::gain), g(P::master));
        let turned = [gain, g(P::bass), g(P::middle), g(P::treble), ((master - 0.4) * 3.5).exp(), g(P::sag) / 0.3, g(P::first), g(P::last), g(P::bias)];
        if self.which != Some(which) {
            self.which = Some(which);
            self.heads.iter_mut().for_each(|h| h[which].rest(&self.new[which]));
            (self.same, self.turned) = (true, [f64::NAN; 9]);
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
        let want = db(-(row(i) + (row(i + 1) - row(i)) * u) - swapped(which, turned[6], turned[7], turned[8]));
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
        let end = heads::End::new(g(P::last), g(P::bias));
        let first = heads::FIRST[(g(P::first) as usize).min(heads::FIRST.len() - 1)];
        let gain = db(m.push * (g(P::gain) * 1.15 - 0.15)) * 1.5 * first;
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
        let makeup = 0.55 / (0.4 + power.powf(0.55) * 0.6) * end.leave(1.0).powf(-0.8 + 0.6 / m.stages as f64) * first.powf(-0.2 - 0.6 / m.stages as f64) * (1.0 + 0.4 * (-g(P::bias)).max(0.0) / m.stages as f64);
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
                let z = end.enter(z);
                side.power = end.leave(z / (1.0 + z.abs().powf(2.4)).powf(1.0 / 2.4));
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
        self.transformer(g(P::iron), &mut wet, cx.sr);
        if cab > CABS.len() {
            self.cabinet.run(cab - 1 - CABS.len(), &mut wet);
        }
        if cab > 0 {
            let two = [Placed::new(p, false, cx.sr), Placed::new(p, true, cx.sr)];
            let wait = waits(p, &two[0], &two[1], cx.sr);
            let mut second = [0.0; BLOCK];
            self.second.to(g(P::second) * if g(P::flip) > 0.5 { -1.0 } else { 1.0 }, BLOCK).zip(&mut second).for_each(|(x, s)| *s = x);
            let used = second.iter().any(|x| *x != 0.0);
            for (wet, mics) in wet.iter_mut().zip(&mut self.mics) {
                let mut other = *wet;
                mics[0].run(&two[0], wait[0], wet);
                if used {
                    mics[1].run(&two[1], wait[1], &mut other);
                    for ((x, y), s) in wet.iter_mut().zip(other).zip(second) {
                        *x = *x * (1.0 - s.abs()) + y * s;
                    }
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
        with(which, gain, master, [0.0; 3])
    }

    /// The same with other valves.
    fn with(which: usize, gain: f64, master: f64, valves: [f64; 3]) -> (f64, usize, f64) {
        const SR: f64 = 48000.0;
        let mut out: Vec<heads::Head> = heads::side(SR);
        let head = &mut out[which];
        head.turn([gain, 0.5, 0.5, 0.5, ((master - 0.4) * 3.5).exp(), 1.0, valves[0], valves[1], valves[2]]);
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
                head.turn([gain, 0.6, 0.4, 0.5, 1.3, 1.0, 0.0, 0.0, 0.0]);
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

    /// Writes the table of `SWAPPED`.
    #[test]
    #[ignore = "it is for making the table"]
    fn how_loud_with_others() {
        std::thread::scope(|s| {
            for which in 0..heads::MANY {
                s.spawn(move || {
                    let was = through(which, 0.5, 0.4).0;
                    let all: Vec<f64> = [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 2.0, 0.0], [0.0, 3.0, 0.0], [0.0, 4.0, 0.0], [0.0, 5.0, 0.0], [0.0, 0.0, -1.0], [0.0, 0.0, 1.0]].iter().map(|v| with(which, 0.5, 0.4, *v).0 - was).collect();
                    println!("    {which} {all:.1?},");
                });
            }
        });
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

use super::voices::*;
use super::waves::{Cycle, WAVES, wrap};
use crate::catalog::{Param, Place, Port, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const VOICES: usize = 16;
static INPUTS: &[Port] = &[cv("cutoff_cv"), cv("pitch_cv"), notes("notes")];
static OUTPUTS: &[Port] = &[audio("out")];

macro_rules! instrument {
    ($names:expr, $one:literal, $two:literal, $attack:literal, $decay:literal, $sustain:literal, $release:literal) => {
        &[
            choice("Instrument", "Instrument", $names, 0).key("instrument"),
            whole("Octave", "Instrument", -2.0, 2.0, 0.0, "").key("oct"),
            whole("Semi", "Instrument", -12.0, 12.0, 0.0, "st").key("semi"),
            lin("Tune", "Instrument", -50.0, 50.0, 0.0, "ct").key("tune"),
            lin($one, "Instrument", 0.0, 1.0, 0.5, "").key("touch"),
            lin($two, "Instrument", 0.0, 1.0, 0.3, "").key("place"),
            lin("Velocity", "Instrument", 0.0, 1.0, 0.7, "").key("vel"),
            choice("Type", "Filter", &["off", "lowpass", "bandpass", "highpass"], 0).key("filter"),
            log("Cutoff", "Filter", 20.0, 18000.0, 6000.0, "Hz").key("cutoff"),
            lin("Reso", "Filter", 0.0, 1.0, 0.2, "").key("reso"),
            lin("Envelope", "Filter", -6.0, 6.0, 0.0, "oct").key("env"),
            lin("Keyboard", "Filter", 0.0, 1.0, 0.3, "").key("kbd"),
            log("Attack", "Amp env", 0.001, 10.0, $attack, "s").key("attack"),
            log("Decay", "Amp env", 0.005, 20.0, $decay, "s").key("decay"),
            lin("Sustain", "Amp env", 0.0, 1.0, $sustain, "").key("sustain"),
            log("Release", "Amp env", 0.005, 20.0, $release, "s").key("release"),
            lin("Vibrato", "Movement", 0.0, 1.0, 0.0, "").key("vibrato"),
            log("Rate", "Movement", 0.5, 12.0, 5.2, "Hz").key("rate"),
            lin("Wheel to vibrato", "Movement", 0.0, 1.0, 0.5, "").key("w_vibrato"),
            lin("Wheel to cutoff", "Movement", -1.0, 1.0, 0.0, "").key("w_cutoff"),
            lin("Echo", "Effects", 0.0, 1.0, 0.0, "").key("echo"),
            choice("Time", "Effects", SYNCS, 8).key("echo_time"),
            lin("Feedback", "Effects", 0.0, 0.95, 0.35, "").key("echo_back"),
            lin("Hall", "Effects", 0.0, 1.0, 0.25, "").key("hall"),
            lin("Hall size", "Effects", 0.0, 1.0, 0.6, "").key("size"),
            whole("Voices", "Play", 1.0, VOICES as f32, 12.0, "").key("voices"),
            choice("Keys", "Play", MODES, 0).key("keys"),
            log("Glide", "Play", 0.001, 2.0, 0.001, "s").key("glide"),
            whole("Bend", "Play", 0.0, 24.0, 2.0, "st").key("range"),
            lin("Width", "Play", 0.0, 1.0, 0.5, "").key("width"),
            lin("Level", "Play", -60.0, 6.0, -6.0, "dB").key("level"),
        ]
    };
}

/// In the order of the list above.
#[allow(dead_code, non_camel_case_types)]
#[derive(Clone, Copy)]
enum P {
    instrument, oct, semi, tune, touch, place, vel, filter, cutoff, reso, env, kbd, attack, decay, sustain, release, vibrato, rate, w_vibrato, w_cutoff, echo, echo_time, echo_back, hall, size, voices, keys, glide, range, width, level,
}

#[derive(Clone, Copy, PartialEq)]
enum Family {
    Mallets,
    World,
    Choir,
}

const fn spec(kind: &'static str, title: &'static str, about: &'static str, color: [u8; 3], params: &'static [Param], presets: &'static [Preset], build: fn(f64) -> Box<dyn Processor>) -> Spec {
    Spec {
        kind,
        title,
        about,
        color,
        params,
        inputs: INPUTS,
        outputs: OUTPUTS,
        track: Track::Notes,
        place: Place::Rack,
        buses: 0,
        presets,
        sampler: false,
        zones: 0,
        latency: |_| 0,
        plugin: None,
        build,
    }
}

static MALLET_PARAMS: &[Param] = instrument!(&["glockenspiel", "vibraphone", "marimba", "xylophone", "kalimba", "music box", "glasses", "bowl bells", "steel drum", "tongue drum", "log drum", "tubes", "tubular bells", "bamboo"], "Mallet", "Place", 0.001, 20.0, 1.0, 1.5);
static WORLD_PARAMS: &[Param] = instrument!(&["saz", "sitar", "harp guitar", "zither", "nylon guitar", "koto", "wood flute", "pan pipes", "pump reed", "accordion", "church organ", "street organ", "double reed", "toy piano"], "Touch", "Place, breath", 0.002, 20.0, 1.0, 0.25);
static CHOIR_PARAMS: &[Param] = instrument!(&["women", "men", "children", "mixed", "soprano", "alto", "tenor", "bass"], "Vowel", "Breath", 0.12, 20.0, 1.0, 0.5);

pub static MALLETS: Spec = spec(
    "mallets",
    "Tuned Percussion",
    "Bars, bells, tines, glasses and drums with a note, by calculation: each one is a set of modes that ring. `touch` is how hard the mallet is, and `place` where it hits, which takes some of the modes away. They ring on after the key is up as long as `release` lets them.",
    [104, 66, 50],
    MALLET_PARAMS,
    &[
        Preset { name: "Vibes at night", group: "Mallets", params: "instrument=vibraphone touch=0.35 vibrato=0.5 rate=5 hall=0.35 release=0.8" },
        Preset { name: "Marimba", group: "Mallets", params: "instrument=marimba touch=0.4 hall=0.2" },
        Preset { name: "Thumb piano", group: "Mallets", params: "instrument=kalimba touch=0.6 echo=0.2 hall=0.15" },
        Preset { name: "Music box", group: "Mallets", params: "instrument=music_box oct=1 hall=0.3 level=-3" },
        Preset { name: "Rubbed glass", group: "Mallets", params: "instrument=glasses attack=0.25 touch=0.2 release=2.5 hall=0.6 size=0.9 level=-8" },
        Preset { name: "Island", group: "Mallets", params: "instrument=steel_drum touch=0.55 hall=0.2 echo=0.12" },
        Preset { name: "Temple", group: "Mallets", params: "instrument=bowl_bells touch=0.3 release=6 hall=0.6 size=1 level=-11" },
        Preset { name: "Cathedral bells", group: "Mallets", params: "instrument=tubular_bells touch=0.8 release=5 hall=0.5 size=1" },
        Preset { name: "Pipes and paddles", group: "Mallets", params: "instrument=tubes oct=-1 touch=0.3 hall=0.12 level=-3" },
    ],
    |sr| Acoustic::build(Family::Mallets, sr),
);

pub static WORLD: Spec = spec(
    "world",
    "World Instruments",
    "Strings that are plucked and tubes that are blown, by calculation. For the strings `touch` is how hard the pick is and `place` where it plucks (0 next to the bridge); for flutes, reeds and organs `touch` is the brightness and `place` the breath.",
    [92, 74, 42],
    WORLD_PARAMS,
    &[
        Preset { name: "Long neck", group: "Plucked", params: "instrument=saz touch=0.8 place=0.15 hall=0.15" },
        Preset { name: "Sitar", group: "Plucked", params: "instrument=sitar touch=0.7 place=0.12 w_vibrato=1 hall=0.25 release=1.5" },
        Preset { name: "Harp guitar", group: "Plucked", params: "instrument=harp_guitar touch=0.5 release=3 hall=0.3" },
        Preset { name: "Nylon", group: "Plucked", params: "instrument=nylon_guitar touch=0.3 place=0.35 release=0.3" },
        Preset { name: "Paper koto", group: "Plucked", params: "instrument=koto touch=0.75 place=0.1 hall=0.3 release=2" },
        Preset { name: "Valley flute", group: "Blown", params: "instrument=wood_flute attack=0.06 release=0.2 vibrato=0.25 place=0.45 hall=0.5 size=0.9 keys=legato glide=0.03" },
        Preset { name: "Breath pipes", group: "Blown", params: "instrument=pan_pipes attack=0.03 place=0.7 release=0.25 hall=0.4 echo=0.2 level=-10" },
        Preset { name: "Pumped", group: "Reeds", params: "instrument=pump_reed attack=0.08 release=0.15 hall=0.15 level=-10" },
        Preset { name: "Bal musette", group: "Reeds", params: "instrument=accordion attack=0.03 release=0.08 touch=0.6 level=-12" },
        Preset { name: "Full organ", group: "Organs", params: "instrument=church_organ attack=0.03 release=0.3 touch=0.7 hall=0.7 size=1 voices=16 level=-12" },
    ],
    |sr| Acoustic::build(Family::World, sr),
);

pub static CHOIR: Spec = spec(
    "choir",
    "Voices",
    "Singers, by calculation: vocal cords and the resonances of a throat, without words. Soloists or ensembles of six, each singer with their own vibrato and tuning. `touch` goes from oo to ah through oh, and `place` is the breath. With the wheel there is more vibrato.",
    [78, 58, 88],
    CHOIR_PARAMS,
    &[
        Preset { name: "Women ah", group: "Choirs", params: "instrument=women touch=1 vibrato=0.35 hall=0.5 size=0.9" },
        Preset { name: "Women oo", group: "Choirs", params: "instrument=women touch=0 vibrato=0.25 attack=0.25 hall=0.5 size=0.9 level=-8" },
        Preset { name: "Men ah", group: "Choirs", params: "instrument=men touch=0.95 vibrato=0.3 hall=0.5 size=0.9" },
        Preset { name: "Monastery", group: "Choirs", params: "instrument=men oct=-1 touch=0.4 vibrato=0.1 attack=0.3 release=1.2 hall=0.7 size=1" },
        Preset { name: "Children", group: "Choirs", params: "instrument=children touch=0.7 vibrato=0.1 hall=0.5" },
        Preset { name: "Short ah", group: "Choirs", params: "instrument=mixed touch=1 attack=0.02 decay=0.3 sustain=0 release=0.2 hall=0.5" },
        Preset { name: "Soprano", group: "Soloists", params: "instrument=soprano touch=0.9 vibrato=0.6 keys=legato glide=0.05 hall=0.4 level=-3" },
        Preset { name: "Tenor", group: "Soloists", params: "instrument=tenor touch=0.85 vibrato=0.5 keys=legato glide=0.06 hall=0.3 level=-3" },
    ],
    |sr| Acoustic::build(Family::Choir, sr),
);

const MODES_MAX: usize = 8;

/// The modes of a struck thing: ratio, level and how long, of its first one.
struct Body {
    modes: &'static [(f64, f64, f64)],
    /// Seconds that the C4 rings, and how much less an octave up.
    time: f64,
    higher: f64,
    knock: f64,
}

const BODIES: [Body; 14] = [
    Body { modes: &[(1.0, 1.0, 1.0), (2.756, 0.45, 0.45), (5.404, 0.35, 0.22), (8.933, 0.2, 0.12), (13.34, 0.1, 0.07)], time: 5.0, higher: 0.75, knock: 0.1 },
    Body { modes: &[(1.0, 1.0, 1.0), (4.0, 0.3, 0.25), (10.1, 0.14, 0.08), (1.002, 0.3, 1.1)], time: 7.0, higher: 0.7, knock: 0.06 },
    Body { modes: &[(1.0, 1.0, 1.0), (3.93, 0.32, 0.22), (9.24, 0.16, 0.08), (0.998, 0.2, 0.6)], time: 0.9, higher: 0.6, knock: 0.3 },
    Body { modes: &[(1.0, 1.0, 1.0), (3.0, 0.5, 0.45), (6.1, 0.35, 0.25), (10.3, 0.2, 0.12)], time: 0.5, higher: 0.65, knock: 0.35 },
    Body { modes: &[(1.0, 1.0, 1.0), (5.42, 0.22, 0.12), (11.7, 0.13, 0.05), (2.01, 0.09, 0.5)], time: 1.6, higher: 0.7, knock: 0.3 },
    Body { modes: &[(1.0, 1.0, 1.0), (2.0, 0.12, 0.6), (6.27, 0.4, 0.2), (17.55, 0.16, 0.06)], time: 2.2, higher: 0.75, knock: 0.2 },
    Body { modes: &[(1.0, 1.0, 1.0), (2.32, 0.3, 0.6), (4.25, 0.16, 0.4), (6.63, 0.1, 0.3), (1.003, 0.7, 1.0)], time: 4.0, higher: 0.75, knock: 0.05 },
    Body { modes: &[(1.0, 1.0, 1.0), (1.004, 0.8, 1.0), (2.71, 0.5, 0.7), (5.03, 0.3, 0.45), (7.86, 0.2, 0.3), (2.722, 0.4, 0.7)], time: 9.0, higher: 0.8, knock: 0.06 },
    Body { modes: &[(1.0, 1.0, 1.0), (2.0, 0.75, 0.8), (3.0, 0.45, 0.5), (4.03, 0.35, 0.4), (5.1, 0.2, 0.3), (1.006, 0.4, 0.8), (6.2, 0.15, 0.2)], time: 1.6, higher: 0.75, knock: 0.15 },
    Body { modes: &[(1.0, 1.0, 1.0), (2.0, 0.25, 0.7), (2.99, 0.14, 0.5), (5.8, 0.06, 0.12)], time: 3.0, higher: 0.75, knock: 0.18 },
    Body { modes: &[(1.0, 1.0, 1.0), (2.47, 0.35, 0.4), (4.61, 0.2, 0.2), (7.1, 0.1, 0.12)], time: 0.35, higher: 0.7, knock: 0.5 },
    Body { modes: &[(1.0, 1.0, 1.0), (3.0, 0.35, 0.6), (5.0, 0.16, 0.4), (7.0, 0.08, 0.3)], time: 0.45, higher: 0.7, knock: 0.6 },
    Body { modes: &[(1.0, 0.8, 1.0), (0.5, 0.25, 1.2), (1.5, 0.7, 0.9), (2.01, 0.8, 0.8), (2.62, 0.5, 0.6), (3.35, 0.4, 0.45), (4.1, 0.3, 0.3), (5.0, 0.2, 0.2)], time: 6.0, higher: 0.8, knock: 0.2 },
    Body { modes: &[(1.0, 1.0, 1.0), (1.012, 0.7, 0.8), (2.0, 0.4, 0.7), (2.03, 0.2, 0.6), (4.5, 0.12, 0.2)], time: 0.5, higher: 0.75, knock: 0.45 },
];

/// A string: seconds of the C4, brightness, buzz of the bridge, body.
struct Wire {
    time: f64,
    bright: f64,
    buzz: f64,
    body: [f64; 2],
}

const WIRES: [Wire; 6] = [
    Wire { time: 3.2, bright: 0.85, buzz: 0.05, body: [310.0, 760.0] },
    Wire { time: 5.0, bright: 0.95, buzz: 0.8, body: [240.0, 900.0] },
    Wire { time: 7.0, bright: 0.75, buzz: 0.0, body: [105.0, 215.0] },
    Wire { time: 6.0, bright: 0.92, buzz: 0.0, body: [280.0, 560.0] },
    Wire { time: 3.0, bright: 0.45, buzz: 0.0, body: [98.0, 204.0] },
    Wire { time: 3.5, bright: 0.88, buzz: 0.1, body: [180.0, 420.0] },
];

/// What is blown: its harmonics, detune of its ranks in cents, and breath.
struct Pipe {
    harmonics: &'static [f64],
    ranks: &'static [(f64, f64)],
    breath: f64,
}

const PIPES: [Pipe; 7] = [
    Pipe { harmonics: &[1.0, 0.28, 0.13, 0.035, 0.015], ranks: &[(1.0, 1.0)], breath: 0.5 },
    Pipe { harmonics: &[1.0, 0.05, 0.22, 0.02, 0.06], ranks: &[(1.0, 1.0)], breath: 1.0 },
    Pipe { harmonics: &[1.0, 0.7, 0.75, 0.5, 0.45, 0.35, 0.3, 0.22, 0.18, 0.12, 0.1, 0.07], ranks: &[(1.0, 1.0), (1.002, 0.5)], breath: 0.1 },
    Pipe { harmonics: &[1.0, 0.8, 0.6, 0.62, 0.4, 0.35, 0.3, 0.2, 0.2, 0.15, 0.1, 0.1], ranks: &[(1.0, 1.0), (1.0075, 0.8), (0.9935, 0.8)], breath: 0.06 },
    Pipe { harmonics: &[1.0, 0.5, 0.28, 0.2, 0.1, 0.09, 0.05, 0.05], ranks: &[(1.0, 1.0), (2.001, 0.7), (4.003, 0.4), (0.5, 0.6), (2.997, 0.25)], breath: 0.12 },
    Pipe { harmonics: &[1.0, 0.3, 0.4, 0.12, 0.15, 0.05], ranks: &[(1.0, 1.0), (2.004, 0.6), (1.0035, 0.6)], breath: 0.35 },
    Pipe { harmonics: &[0.5, 0.7, 1.0, 0.95, 0.8, 0.5, 0.4, 0.35, 0.3, 0.25, 0.18, 0.12], ranks: &[(1.0, 1.0)], breath: 0.12 },
];

const TOY: Body = Body { modes: &[(1.0, 1.0, 1.0), (2.76, 0.35, 0.5), (5.4, 0.4, 0.3), (8.2, 0.15, 0.15), (1.007, 0.4, 0.8)], time: 1.4, higher: 0.7, knock: 0.4 };

/// Oo, oh and ah of a grown man: frequency, level and width of each resonance.
const THROAT: [[(f64, f64, f64); 5]; 3] = [
    [(320.0, 1.0, 60.0), (700.0, 0.3, 70.0), (2400.0, 0.035, 110.0), (2850.0, 0.03, 120.0), (3300.0, 0.015, 130.0)],
    [(450.0, 1.0, 70.0), (800.0, 0.5, 80.0), (2600.0, 0.09, 100.0), (2900.0, 0.08, 120.0), (3350.0, 0.04, 130.0)],
    [(680.0, 1.0, 80.0), (1090.0, 0.6, 90.0), (2600.0, 0.22, 120.0), (2900.0, 0.2, 130.0), (3400.0, 0.08, 140.0)],
];
const SINGERS: usize = 6;

struct Voice {
    amp: Adsr,
    noise: Noise,
    turn: f64,
    loud: [f64; 2],
    /// Modes: their phasors and what each one loses.
    modes: [[f64; 3]; MODES_MAX],
    count: usize,
    knock: f64,
    wood: Svf,
    line: Delay,
    damp: f64,
    still: Still,
    phases: [f64; SINGERS],
    walks: [f64; SINGERS],
    /// Of the filter that the user moves and of the body, for each side.
    svf: [Svf; 2],
    body: [[Svf; 5]; 2],
    breath: Svf,
}

pub struct Acoustic {
    family: Family,
    keys: Keys,
    voices: Vec<Voice>,
    tail: Tail,
    hall: Hall,
    level: Ramp,
}

impl Acoustic {
    fn build(family: Family, sr: f64) -> Box<dyn Processor> {
        std::sync::LazyLock::force(&WAVES);
        let voice = |i: usize| Voice {
            amp: Adsr::default(),
            noise: Noise::new(i as u32 * 77 + 9),
            turn: 0.0,
            loud: [0.0; 2],
            modes: [[0.0; 3]; MODES_MAX],
            count: 0,
            knock: 0.0,
            wood: Svf::default(),
            line: Delay::new(if family == Family::World { (sr / 14.0) as usize } else { 4 }),
            damp: 0.0,
            still: Still::default(),
            phases: std::array::from_fn(|n| (n as f64 * 0.618 + i as f64 * 0.27).fract()),
            walks: [0.0; SINGERS],
            svf: Default::default(),
            body: Default::default(),
            breath: Svf::default(),
        };
        Box::new(Acoustic { family, keys: Keys::new(VOICES), voices: (0..VOICES).map(voice).collect(), tail: Tail::new(sr), hall: Hall::new(sr), level: Ramp::default() })
    }
}

/// Which body, string or pipe is an instrument of the list.
enum What {
    Body(&'static Body),
    Wire(&'static Wire),
    Pipe(&'static Pipe),
    Throat,
}

fn what(family: Family, i: usize) -> What {
    match (family, i) {
        (Family::Mallets, i) => What::Body(&BODIES[i]),
        (Family::World, 0..=5) => What::Wire(&WIRES[i]),
        (Family::World, 6..=12) => What::Pipe(&PIPES[i - 6]),
        (Family::World, _) => What::Body(&TOY),
        (Family::Choir, _) => What::Throat,
    }
}

impl Processor for Acoustic {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let i = g(P::instrument) as usize;
        let what = what(self.family, i);
        let (most, mode) = mode(g(P::keys), g(P::voices) as usize);
        let amp = adsr(&p[P::attack as usize..], cx.sr);
        let wheel = cx.wheel;
        let vibrato = (g(P::vibrato) + wheel * g(P::w_vibrato)).min(1.0);
        let (touch, place) = (g(P::touch), g(P::place));
        let part = PART as f64 / cx.sr;
        let up = g(P::oct) * 12.0 + g(P::semi) + g(P::tune) / 100.0;
        let mut both = [[0.0; BLOCK]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let voices = &mut self.voices;
                if let Some(n) = self.keys.hear(&cx.notes[next], most, mode, |i| voices[i].amp.level) {
                    let (key, v) = (&self.keys.keys[n], &mut voices[n]);
                    let fresh = v.amp.level < 1e-4;
                    if fresh {
                        (v.svf, v.body, v.breath, v.loud) = (Default::default(), Default::default(), Svf::default(), [0.0; 2]);
                        (v.damp, v.still) = (0.0, Still::default());
                        v.line.clear();
                    }
                    v.amp.trigger();
                    let hard = touch * (0.4 + 0.6 * key.vel);
                    match what {
                        What::Body(body) => {
                            let f0 = hertz(key.target + up);
                            // a hard mallet reaches the high modes
                            let reach = 500.0 * (hard * 5.5).exp2();
                            let time = body.time * body.higher.powf((key.target + up - 60.0) / 12.0);
                            v.count = body.modes.len();
                            for (mode, &(ratio, level, long)) in v.modes.iter_mut().zip(body.modes) {
                                let freq = f0 * ratio;
                                let heard = if freq < cx.sr * 0.45 { 1.0 } else { 0.0 };
                                let soft = 1.0 / (1.0 + (freq / reach).powi(2)).sqrt() / if ratio < 1.1 { 1.0 / (1.0 + (f0 / reach).powi(2)).sqrt() } else { 1.0 };
                                let there = 1.0 - place * (0.5 + 0.5 * (ratio * 2.1).cos()) * if ratio > 1.1 { 1.0 } else { 0.25 };
                                // what was ringing goes on, and the new hit is added
                                mode[1] = if fresh { 0.0 } else { mode[1] * 0.5 } + level * heard * soft.min(1.0) * there * 0.55;
                                mode[0] = if fresh { 0.0 } else { mode[0] * 0.5 };
                                mode[2] = (-6.9 / (time * long * cx.sr).max(1.0)).exp();
                            }
                            v.knock = body.knock * 0.8 * (0.3 + 0.7 * hard);
                        }
                        What::Wire(wire) => {
                            // the pick: noise and a step, without what the place takes away
                            let period = cx.sr / hertz(key.target + up);
                            let n = (period as usize).clamp(8, (cx.sr / 16.0) as usize);
                            let soft = 0.08 + 0.9 * hard * wire.bright;
                            let gap = ((0.06 + 0.42 * place) * period) as usize;
                            let mut low = 0.0;
                            let shape = |k: usize, r: f64| if (k as f64) < period * 0.5 { 0.55 } else { -0.55 } + r * 0.5;
                            let mut dice = [v.noise, v.noise];
                            for k in 0..n {
                                // the same twice, one of them late
                                let a = shape(k, dice[0].tick());
                                let b = if k >= gap { shape(k - gap, dice[1].tick()) } else { 0.0 };
                                low += (a - b - low) * soft;
                                v.line.push(low * 0.7 + v.line.read(period) * 0.3);
                            }
                            v.noise = dice[0];
                        }
                        _ => {}
                    }
                }
                next += 1;
            }
            self.keys.slide(g(P::glide), cx.sr);
            for (n, (key, v)) in self.keys.keys.iter().zip(&mut self.voices).enumerate() {
                if !key.gate && v.amp.level < 1e-5 {
                    continue;
                }
                v.turn = wrap(v.turn + g(P::rate) * part);
                let shake = (v.turn * TAU).sin() * vibrato;
                let pitch = key.pitch + up + cx.bend * g(P::range) / 2.0 + inputs.cv(1);
                let loud = 0.5 * (1.0 - g(P::vel) * (1.0 - key.vel * key.vel));
                let pan = g(P::width) * 0.7 * match self.family { Family::Choir => 0.0, _ => ((key.pitch - 60.0) / 36.0).clamp(-1.0, 1.0) * 0.6 + if n % 2 == 0 { 0.3 } else { -0.3 } };
                let sides = [loud * (1.0 - pan), loud * (1.0 + pan)];
                let steps = [0, 1].map(|s| (sides[s] - v.loud[s]) / PART as f64);
                let mut x = [[0.0; PART]; 2];
                match what {
                    What::Body(body) => {
                        // its vibrato is a fan: it moves the level
                        let f0 = hertz(pitch);
                        let shiver = 1.0 - vibrato * 0.45 * (0.5 + 0.5 * (v.turn * TAU).sin());
                        let turns: [(f64, f64); MODES_MAX] = std::array::from_fn(|m| match body.modes.get(m) {
                            Some(&(ratio, ..)) => {
                                let (s, c) = (TAU * (f0 * ratio / cx.sr).min(0.49)).sin_cos();
                                (s * v.modes[m][2], c * v.modes[m][2])
                            }
                            None => (0.0, 0.0),
                        });
                        let wood = SvfCoef::new((f0 * 2.5).clamp(300.0, 5000.0), 1.0, cx.sr);
                        for i in 0..PART {
                            let mut sum = 0.0;
                            for (mode, (s, c)) in v.modes[..v.count.min(body.modes.len())].iter_mut().zip(turns) {
                                (mode[0], mode[1]) = (mode[0] * c + mode[1] * s, mode[1] * c - mode[0] * s);
                                sum += mode[0];
                            }
                            v.knock *= 0.9965;
                            let y = sum * shiver + v.wood.tick(v.noise.tick() * v.knock, &wood).1;
                            (x[0][i], x[1][i]) = (y, y);
                        }
                    }
                    What::Wire(wire) => {
                        let f0 = hertz(pitch + shake * 0.35);
                        let k = 0.35 + 0.6 * wire.bright;
                        // the filter of the loop is late by itself
                        let w = TAU * f0 / cx.sr;
                        let late = ((1.0 - k) * w.sin()).atan2(1.0 - (1.0 - k) * w.cos()) / w;
                        // and what is pushed now is read one sample later
                        // and what takes away the constant is early
                        let period = (cx.sr / f0 - late - 1.0 + 0.0002 / (w * w)).max(2.0);
                        let time = wire.time * (-(pitch - 60.0) / 26.0).exp2();
                        let loss = (-6.9 / (time * f0)).exp();
                        let coefs = wire.body.map(|f| SvfCoef::new(f, 3.0, cx.sr));
                        for i in 0..PART {
                            // the bridge of a sitar is curved: the string gets shorter as it moves
                            let near = 1.0 - wire.buzz * 0.012 * (v.damp * 3.0).clamp(0.0, 1.0);
                            let old = v.line.read_smooth(period * near);
                            v.damp += (old - v.damp) * k;
                            let y = v.still.tick(v.damp * loss, 0.9998);
                            v.line.push(y);
                            let body = v.body[0][0].tick(y, &coefs[0]).1 * 0.45 + v.body[0][1].tick(y, &coefs[1]).1 * 0.3;
                            let y = y * 0.8 + body;
                            (x[0][i], x[1][i]) = (y, y);
                        }
                    }
                    What::Pipe(pipe) => {
                        let bright = 0.3 + 1.4 * touch * (0.6 + 0.4 * key.vel);
                        let f0 = hertz(pitch + shake * 0.25);
                        let air = SvfCoef::new((f0 * 2.0).clamp(400.0, 6000.0), 1.5, cx.sr);
                        let power: f64 = pipe.harmonics.iter().map(|h| h * h).sum::<f64>().sqrt() * pipe.ranks.iter().map(|r| r.1 * r.1).sum::<f64>().sqrt();
                        for (r, &(ratio, level)) in pipe.ranks.iter().enumerate() {
                            let dt = (f0 * ratio / cx.sr).min(0.45);
                            let mut gains = [0.0; 12];
                            for (h, (gain, a)) in gains.iter_mut().zip(pipe.harmonics).enumerate() {
                                let n = (h + 1) as f64;
                                *gain = if n * dt < 0.42 { a * bright.powf(n.log2()) * level / power * 0.8 } else { 0.0 };
                            }
                            for i in 0..PART {
                                v.phases[r] = wrap(v.phases[r] + dt);
                                let (s, c) = (v.phases[r] * TAU).sin_cos();
                                // each harmonic from the last two
                                let (mut a, mut b, mut sum) = (0.0, s, 0.0);
                                for gain in &gains[..pipe.harmonics.len()] {
                                    sum += b * gain;
                                    (a, b) = (b, 2.0 * c * b - a);
                                }
                                let side = if r % 2 == 0 { 1.15 } else { 0.85 };
                                x[0][i] += sum * side;
                                x[1][i] += sum * (2.0 - side);
                            }
                        }
                        // more air at the start, before the tone settles
                        let puff = pipe.breath * place * (0.6 + 1.8 * (1.0 - v.amp.level).max(0.0));
                        for i in 0..PART {
                            let y = v.breath.tick(v.noise.tick(), &air).1 * puff * 0.6;
                            let trem = 1.0 + shake * 0.12;
                            (x[0][i], x[1][i]) = ((x[0][i] + y) * trem, (x[1][i] + y) * trem);
                        }
                    }
                    What::Throat => {
                        // smaller throats resonate higher
                        let (size, many) = [(1.17, 6), (1.0, 6), (1.3, 6), (1.08, 6), (1.2, 1), (1.12, 1), (1.02, 1), (0.94, 1)][i.min(7)];
                        let at = touch * 1.999;
                        let (a, b, t) = (&THROAT[at as usize], &THROAT[at as usize + 1], at.fract());
                        let f0 = hertz(pitch);
                        let mut levels = [0.0; 5];
                        let coefs: [SvfCoef; 5] = std::array::from_fn(|r| {
                            let mix = |a: f64, b: f64| a * (b / a).powf(t);
                            let mut freq = mix(a[r].0, b[r].0) * size;
                            // a singer opens the mouth so that the first one is not under the note
                            if r == 0 {
                                freq = freq.max(f0 * 1.02);
                            }
                            levels[r] = mix(a[r].1, b[r].1) * if r > 1 { 0.6 + 0.8 * key.vel } else { 1.0 };
                            SvfCoef::new(freq.min(12000.0), freq / mix(a[r].2, b[r].2) / 1.3, cx.sr)
                        });
                        let mut raw = [[0.0; PART]; 2];
                        for m in 0..many {
                            let own = 1.0 + (m as f64 * 0.37).sin() * 0.16;
                            v.walks[m] += v.noise.tick() * 0.03 - v.walks[m] * 0.004;
                            let shake = ((v.turn * own + m as f64 * 0.29) * TAU).sin() * vibrato * 0.55;
                            let apart = if many > 1 { [0.0, 0.09, -0.08, 0.05, -0.12, 0.13][m] } else { 0.0 };
                            // the half of the men of a mixed choir sing an octave down
                            let down = if i == 3 && m % 2 == 1 { -12.0 } else { 0.0 };
                            let dt = (hertz(pitch + shake + apart + down + v.walks[m] * 0.35) / cx.sr).min(0.4);
                            let mip = Cycle::mip(dt, 0.5);
                            let side = if many > 1 { 0.5 + g(P::width) * 0.45 * [-0.9, 0.9, -0.4, 0.4, 0.75, -0.75][m] } else { 0.5 };
                            let k = 1.2 / (many as f64).sqrt();
                            for i in 0..PART {
                                v.phases[m] = wrap(v.phases[m] + dt);
                                let y = WAVES[0].read(mip, v.phases[m]) * k;
                                raw[0][i] += y * (1.0 - side);
                                raw[1][i] += y * side;
                            }
                        }
                        for s in 0..2 {
                            for i in 0..PART {
                                let y = raw[s][i] + v.noise.tick() * place * 0.5;
                                let mut sum = 0.0;
                                for r in 0..5 {
                                    sum += v.body[s][r].tick(y, &coefs[r]).1 * levels[r];
                                }
                                x[s][i] = sum * 0.55;
                            }
                        }
                    }
                }
                let kind = g(P::filter) as usize;
                let octaves = v.amp.level * g(P::env) + (key.pitch - 60.0) / 12.0 * g(P::kbd) + wheel * g(P::w_cutoff) * 6.0 + inputs.cv(0) * 4.0;
                let coef = SvfCoef::new((g(P::cutoff) * octaves.exp2()).clamp(20.0, 19000.0), 0.6 * 25f64.powf(g(P::reso)), cx.sr);
                for i in 0..PART {
                    let env = v.amp.tick(key.gate, &amp);
                    for s in 0..2 {
                        let y = x[s][i];
                        let y = match kind {
                            0 => y,
                            1 => v.svf[s].tick(y, &coef).0,
                            2 => v.svf[s].tick(y, &coef).1,
                            _ => v.svf[s].tick(y, &coef).2,
                        };
                        v.loud[s] += steps[s];
                        both[s][from + i] += y * env * v.loud[s];
                    }
                }
            }
        }
        if g(P::echo) > 0.0 {
            self.tail.echo(&mut both, cx.sr / rate(g(P::echo_time), 3.0, cx), g(P::echo_back), g(P::echo), cx.sr);
        }
        let hall = g(P::hall);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = [both[0][i], both[1][i]];
            let wet = if hall > 0.0 { self.hall.tick(x, g(P::size)) } else { [0.0; 2] };
            (out[0].l[i], out[0].r[i]) = ((x[0] + wet[0] * hall * 0.7) * level, (x[1] + wet[1] * hall * 0.7) * level);
        }
    }
}

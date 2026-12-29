use super::circuits::{Sieve, SieveCoef};
use super::voices::*;
use crate::catalog::{Param, Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const VOICES: usize = 16;
pub const OPS: usize = 6;
/// Parameters of each operator, and where each thing is among them.
pub const EACH: usize = 20;
/// The first of the matrix: `m21`, `m31`, `m32`, `m41`…
pub const MATRIX: usize = OPS * EACH;
const SWITCH: &[&str] = &["off", "on"];
const WAVES: &[&str] = &["sine", "half", "hump", "double", "sharp", "triangle", "square", "saw"];
/// What an operator does with what the others send to it.
const WAYS: &[&str] = &["its phase", "its fold", "its bend", "its level"];

macro_rules! op {
    ($n:literal, $level:literal, $out:literal) => {
        [
            choice("Wave", concat!("Operator ", $n), WAVES, 0).key(concat!("o", $n, "_wave")),
            lin("Ratio", concat!("Operator ", $n), 0.0, 32.0, 1.0, "x").key(concat!("o", $n, "_ratio")),
            lin("Fine", concat!("Operator ", $n), -100.0, 100.0, 0.0, "ct").key(concat!("o", $n, "_fine")),
            choice("Fixed", concat!("Operator ", $n), SWITCH, 0).key(concat!("o", $n, "_fixed")),
            log("Freq", concat!("Operator ", $n), 0.05, 12000.0, 440.0, "Hz").key(concat!("o", $n, "_freq")),
            lin("Level", concat!("Operator ", $n), 0.0, 1.0, $level, "").key(concat!("o", $n, "_level")),
            log("Attack", concat!("Envelope ", $n), 0.001, 10.0, 0.002, "s").key(concat!("o", $n, "_attack")),
            log("Decay", concat!("Envelope ", $n), 0.005, 20.0, 1.0, "s").key(concat!("o", $n, "_decay")),
            lin("Sustain", concat!("Envelope ", $n), 0.0, 1.0, 0.7, "").key(concat!("o", $n, "_sustain")),
            log("Release", concat!("Envelope ", $n), 0.005, 20.0, 0.25, "s").key(concat!("o", $n, "_release")),
            log("Delay", concat!("Envelope ", $n), 0.001, 5.0, 0.001, "s").key(concat!("o", $n, "_delay")),
            lin("Velocity", concat!("How much ", $n), 0.0, 1.0, 0.4, "").key(concat!("o", $n, "_vel")),
            lin("Keyboard", concat!("How much ", $n), -1.0, 1.0, 0.0, "").key(concat!("o", $n, "_kbd")),
            lin("Feedback", concat!("How much ", $n), 0.0, 1.0, 0.0, "").key(concat!("o", $n, "_fb")),
            lin("Tremolo", concat!("How much ", $n), 0.0, 1.0, 0.0, "").key(concat!("o", $n, "_lfo")),
            lin("Out", concat!("How much ", $n), 0.0, 1.0, $out, "").key(concat!("o", $n, "_out")),
            lin("Pan", concat!("How much ", $n), -1.0, 1.0, 0.0, "").key(concat!("o", $n, "_pan")),
            choice("They move", concat!("Twist ", $n), WAYS, 0).key(concat!("o", $n, "_way")),
            lin("Bend", concat!("Twist ", $n), -1.0, 1.0, 0.0, "").key(concat!("o", $n, "_bend")),
            lin("Fold", concat!("Twist ", $n), 0.0, 1.0, 0.0, "").key(concat!("o", $n, "_fold")),
        ]
    };
}

macro_rules! path {
    ($a:literal, $b:literal, $amount:literal) => {
        lin(concat!($a, " > ", $b), "Who moves whom", 0.0, 1.0, $amount, "").key(concat!("m", $a, $b))
    };
}

const REST: [Param; 38] = [
    path!("2", "1", 0.35),
    path!("3", "1", 0.0),
    path!("3", "2", 0.0),
    path!("4", "1", 0.0),
    path!("4", "2", 0.0),
    path!("4", "3", 0.0),
    path!("5", "1", 0.0),
    path!("5", "2", 0.0),
    path!("5", "3", 0.0),
    path!("5", "4", 0.0),
    path!("6", "1", 0.0),
    path!("6", "2", 0.0),
    path!("6", "3", 0.0),
    path!("6", "4", 0.0),
    path!("6", "5", 0.0),
    lin("Index", "All", 0.0, 2.0, 1.0, "x").key("index"),
    choice("Type", "Filter", &["off", "lowpass 12", "lowpass 24", "bandpass", "highpass", "ladder 24", "cascade low 24", "bite low", "comb", "vowel"], 0).key("filter"),
    log("Freq", "Filter", 20.0, 18000.0, 6000.0, "Hz").key("cutoff"),
    lin("Reso", "Filter", 0.0, 1.0, 0.1, "").key("reso"),
    lin("Envelope", "Filter", -6.0, 6.0, 0.0, "oct").key("env"),
    log("Attack", "Filter", 0.001, 10.0, 0.002, "s").key("f_attack"),
    log("Decay", "Filter", 0.005, 20.0, 0.5, "s").key("f_decay"),
    lin("Sustain", "Filter", 0.0, 1.0, 0.3, "").key("f_sustain"),
    log("Release", "Filter", 0.005, 20.0, 0.3, "s").key("f_release"),
    choice("Wave", "LFO", SLOW, 1).key("lfo"),
    choice("Sync", "LFO", SYNCS, 0).key("sync"),
    log("Rate", "LFO", 0.05, 50.0, 5.0, "Hz").key("rate"),
    lin("Vibrato", "LFO", 0.0, 1.0, 0.0, "").key("vibrato"),
    lin("Index", "LFO", 0.0, 1.0, 0.0, "").key("lfo_index"),
    lin("Vibrato", "Wheel", 0.0, 1.0, 0.3, "").key("w_vibrato"),
    lin("Index", "Wheel", 0.0, 1.0, 0.0, "").key("w_index"),
    choice("Keys", "Play", MODES, 0).key("keys"),
    log("Slide", "Play", 0.001, 2.0, 0.001, "s").key("glide"),
    lin("Age", "Play", 0.0, 1.0, 0.05, "").key("age"),
    whole("Bend", "Play", 0.0, 24.0, 2.0, "st").key("range"),
    lin("Chorus", "Output", 0.0, 1.0, 0.0, "").key("chorus"),
    lin("Hall", "Output", 0.0, 1.0, 0.0, "").key("hall"),
    lin("Level", "Output", -60.0, 6.0, -6.0, "dB").key("level"),
];

/// Those after the matrix, in their order.
#[allow(dead_code, non_camel_case_types)]
#[derive(Clone, Copy)]
enum P { index, filter, cutoff, reso, env, f_attack, f_decay, f_sustain, f_release, lfo, sync, rate, vibrato, lfo_index, w_vibrato, w_index, keys, glide, age, range, chorus, hall, level }

static PARAMS: &[Param] = &{
    let ops: [[Param; EACH]; OPS] = [
        op!("1", 1.0, 1.0),
        op!("2", 1.0, 0.0),
        op!("3", 0.0, 0.0),
        op!("4", 0.0, 0.0),
        op!("5", 0.0, 0.0),
        op!("6", 0.0, 0.0),
    ];
    let mut all = [REST[0]; MATRIX + REST.len()];
    let mut i = 0;
    while i < all.len() {
        all[i] = if i < MATRIX { ops[i / EACH][i % EACH] } else { REST[i - MATRIX] };
        i += 1;
    }
    all
};

const PRESETS: &[Preset] = &[
    Preset { name: "Electric piano", group: "Keys", params: "o1_decay=5 o1_sustain=0 o1_release=0.3 o2_ratio=1 o2_decay=2 o2_sustain=0 o2_vel=0.7 m21=0.3 o3_level=0.8 o3_out=0.7 o3_fine=4 o3_decay=4 o3_sustain=0 o3_release=0.3 o4_level=0.7 o4_ratio=14 o4_decay=0.35 o4_sustain=0 o4_vel=0.8 o4_kbd=-0.4 m43=0.32 o1_pan=-0.25 o3_pan=0.25 chorus=0.35 hall=0.15" },
    Preset { name: "Tubular bells", group: "Keys", params: "o1_decay=7 o1_sustain=0 o1_release=4 o2_ratio=3.5 o2_decay=5 o2_sustain=0 o2_release=4 m21=0.45 o3_level=0.6 o3_out=0.5 o3_ratio=1.01 o3_decay=8 o3_sustain=0 o3_release=4 o4_level=0.7 o4_ratio=6.73 o4_decay=2 o4_sustain=0 o4_release=2 m43=0.4 hall=0.4 o1_pan=-0.3 o3_pan=0.3" },
    Preset { name: "Marimba", group: "Keys", params: "o1_decay=0.7 o1_sustain=0 o1_release=0.5 o2_ratio=3.93 o2_decay=0.12 o2_sustain=0 o2_vel=0.8 m21=0.4 o3_level=0.5 o3_out=0.25 o3_ratio=10 o3_decay=0.05 o3_sustain=0 hall=0.2 level=0" },
    Preset { name: "Harpsichord", group: "Keys", params: "o1_decay=2.5 o1_sustain=0 o1_release=0.08 o1_vel=0 o2_ratio=3 o2_decay=3 o2_sustain=0 o2_fb=0.4 m21=0.5 o3_level=0.7 o3_out=0.6 o3_ratio=2 o3_decay=1.8 o3_sustain=0 o3_release=0.08 o4_level=0.8 o4_ratio=5 o4_decay=1.5 o4_sustain=0 m43=0.45 level=-9" },
    Preset { name: "Solid bass", group: "Basses", params: "o1_decay=1.2 o1_sustain=0.3 o1_release=0.08 o1_ratio=0.5 o2_ratio=0.5 o2_decay=0.25 o2_sustain=0.15 o2_vel=0.7 o2_fb=0.35 m21=0.5 o3_level=0.7 o3_ratio=1 o3_decay=0.12 o3_sustain=0 m32=0.4 keys=mono level=0" },
    Preset { name: "Lately", group: "Basses", params: "o1_ratio=0.5 o1_decay=0.8 o1_sustain=0.2 o1_release=0.06 o2_ratio=0.5 o2_decay=0.35 o2_sustain=0.1 o2_wave=half m21=0.55 o3_level=0.9 o3_ratio=1.5 o3_decay=0.2 o3_sustain=0 m31=0.35 o4_level=0.6 o4_out=0.4 o4_ratio=0.25 o4_decay=1 o4_sustain=0.3 o4_release=0.06 keys=mono level=0" },
    Preset { name: "Growler", group: "Basses", params: "o1_ratio=0.5 o1_sustain=1 o2_ratio=0.5 o2_sustain=1 o2_wave=double m21=0.6 o3_level=0.8 o3_ratio=1 o3_sustain=1 m32=0.55 o3_fb=0.5 lfo_index=0.8 sync=1/8T filter=lowpass_24 cutoff=2500 reso=0.3 keys=legato glide=0.04 level=-9" },
    Preset { name: "Brass section", group: "Pads", params: "o1_attack=0.05 o1_sustain=0.85 o2_attack=0.09 o2_decay=0.8 o2_sustain=0.65 o2_vel=0.6 o2_fb=0.45 m21=0.5 o3_level=0.9 o3_out=0.8 o3_fine=7 o3_attack=0.07 o3_sustain=0.85 o4_level=0.9 o4_attack=0.12 o4_sustain=0.6 o4_fb=0.3 o4_fine=-6 m43=0.45 o1_pan=-0.4 o3_pan=0.4 w_index=0.3 hall=0.2 level=-9" },
    Preset { name: "Glass choir", group: "Pads", params: "o1_attack=0.8 o1_sustain=1 o1_release=1.8 o2_ratio=2 o2_attack=1.5 o2_sustain=0.6 o2_release=1.5 m21=0.28 o3_level=0.8 o3_out=0.7 o3_ratio=1.003 o3_attack=1 o3_sustain=1 o3_release=2 o4_level=0.6 o4_ratio=7 o4_attack=0.3 o4_decay=3 o4_sustain=0.15 o4_release=1 m43=0.25 o5_level=0.4 o5_out=0.25 o5_ratio=4 o5_attack=2 o5_sustain=1 o5_release=2 o5_lfo=0.6 o1_pan=-0.5 o3_pan=0.5 rate=0.4 lfo_index=0.3 chorus=0.5 hall=0.45 level=-12" },
    Preset { name: "Slow metal", group: "Pads", params: "o1_attack=1.2 o1_sustain=1 o1_release=3 o2_ratio=1.414 o2_attack=3 o2_sustain=0.8 o2_release=3 m21=0.45 o3_level=0.8 o3_out=0.6 o3_ratio=0.5 o3_attack=1 o3_sustain=1 o3_release=3 o4_level=0.7 o4_ratio=2.76 o4_attack=2 o4_sustain=0.7 m43=0.35 o4_release=3 o1_pan=-0.6 o3_pan=0.6 rate=0.13 lfo_index=0.7 hall=0.6 level=-12" },
    Preset { name: "Whistle lead", group: "Leads", params: "o1_attack=0.03 o1_sustain=1 o1_release=0.12 o2_ratio=2 o2_sustain=0.4 o2_decay=0.4 m21=0.3 o2_fb=0.2 vibrato=0.12 keys=legato glide=0.06 hall=0.25" },
    Preset { name: "Folded paper", group: "Leads", params: "o1_wave=saw o1_way=its_fold o1_sustain=0.8 o2_ratio=0.5 o2_decay=0.9 o2_sustain=0.3 m21=0.5 filter=ladder_24 cutoff=1800 env=2 keys=legato glide=0.05 hall=0.2" },
    Preset { name: "Bent brass", group: "Pads", params: "o1_bend=0.7 o1_attack=0.06 o2_way=its_bend o2_level=0.9 o2_out=0.7 o2_fine=6 o2_attack=0.05 o3_level=0.7 o3_ratio=0.5 o3_attack=0.2 m32=0.4 m21=0 filter=cascade_low_24 cutoff=900 env=2.5 f_attack=0.1 f_sustain=0.6 chorus=0.3" },
    Preset { name: "Two that multiply", group: "Keys", params: "o1_way=its_level o1_decay=3 o1_sustain=0 o1_release=0.8 o2_ratio=2.76 o2_decay=2 o2_sustain=0 m21=0.8 o3_level=0.5 o3_out=0.6 o3_decay=4 o3_sustain=0 o3_release=0.8 hall=0.35 level=-8" },
    Preset { name: "Wood that talks", group: "Basses", params: "o1_ratio=0.5 o1_wave=saw o1_fold=0.35 o1_decay=1 o1_sustain=0.4 o2_ratio=1 o2_decay=0.2 o2_sustain=0 m21=0.4 filter=vowel cutoff=400 reso=0.4 env=2 f_decay=0.3 f_sustain=0.2 level=0" },
    Preset { name: "Broken robot", group: "Effects", params: "o1_sustain=1 o2_fixed=on o2_freq=90 o2_sustain=1 m21=0.7 o3_level=1 o3_fixed=on o3_freq=3.5 o3_sustain=1 o3_wave=square m32=0.8 o4_level=0.6 o4_ratio=7.77 o4_sustain=0.6 m41=0.3 lfo=random rate=9 lfo_index=1 keys=mono level=-9" },
];

pub static SPEC: Spec = Spec {
    kind: "operators",
    title: "Operator Synth",
    about: "Frequency modulation with six operators and no fixed algorithms: the matrix `m21`, `m31`, `m32`… `m65` says how much each operator moves another (`m21` is 2 moving 1; only those of a higher number move those of a lower one, and `oN_fb` moves each one by itself). `oN_out` is how much of each one is heard. A pair with `m21` and ratio 1 is a warm tone, 2 hollow as a clarinet, 3.5 or 1.414 a bell, 14 the tine of an electric piano; three in a row, as m32 and m21, are for basses and dirt; several with `out` side by side are for organs and layers. An operator that moves another with a short decay and sustain 0 is the hit of the hammer; `oN_vel` of the ones that move makes the hard keys brighter, and `oN_kbd` under 0 darkens the high ones. `index` turns all of the matrix up or down: the knob to automate. `oN_fixed` with `oN_freq` leaves the pitch the same in all the keys.",
    color: [44, 92, 84],
    params: PARAMS,
    inputs: &[cv("index_cv"), cv("pitch_cv"), cv("cutoff_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Twice::LATE,
    plugin: None,
    build: |sr| Box::new(Operators { still: Default::default(), keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), lfo: Slow::new(9), twice: Twice::default(), tail: Tail::new(sr), hall: Hall::new(sr), level: Ramp::default() }),
};

#[derive(Clone, Copy, Default)]
struct Operator {
    phase: f64,
    env: Adsr,
    /// Its level now, and its last two samples.
    loud: f64,
    last: [f64; 2],
}

struct Voice {
    ops: [Operator; OPS],
    filter: Adsr,
    filters: [[Svf; 2]; 2],
    sieves: [Sieve; 2],
    time: f64,
    /// How out of tune this voice is, as a machine that is not new.
    off: [f64; OPS],
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        let mut noise = Noise::new(i * 977 + 31);
        Voice { ops: Default::default(), filter: Adsr::default(), filters: Default::default(), sieves: std::array::from_fn(|_| Sieve::new(sr * 2.0)), time: 0.0, off: std::array::from_fn(|_| (0..5).map(|_| noise.tick()).last().unwrap()) }
    }

    /// How loud what is heard of it can still be.
    fn level(&self, outs: &[f64; OPS]) -> f64 {
        self.ops.iter().zip(outs).map(|(o, out)| o.env.level * out).fold(0.0, f64::max)
    }
}

struct Operators {
    still: [Still; 2],
    keys: Keys,
    voices: Vec<Voice>,
    lfo: Slow,
    twice: Twice,
    tail: Tail,
    hall: Hall,
    level: Ramp,
}

/// All of them come out of the sine.
#[inline]
fn shape(wave: usize, turns: f64) -> f64 {
    let x = sine(turns);
    match wave {
        0 => x,
        // without its mean, that would be a click
        1 => x.max(0.0) * 1.6 - 0.509,
        2 => x.abs() * 1.8 - 1.146,
        3 => x * sine(turns * 2.0 + 0.25).abs() * 1.3,
        4 => x * x * x,
        5 => x - sine(turns * 3.0) / 9.0 + sine(turns * 5.0) / 25.0,
        6 => (x + sine(turns * 3.0) / 3.0 + sine(turns * 5.0) / 5.0) * 0.9,
        _ => (x + sine(turns * 2.0) / 2.0 + sine(turns * 3.0) / 3.0 + sine(turns * 4.0) / 4.0 + sine(turns * 5.0) / 5.0) * 0.62,
    }
}

/// The first half of the turn takes more or less than the second one.
#[inline]
fn bent(turns: f64, at: f64) -> f64 {
    let t = turns - turns.floor();
    if t < at { 0.5 * t / at } else { 0.5 + 0.5 * (t - at) / (1.0 - at) }
}

/// How many times its own frequency each wave reaches.
const REACH: [f64; 8] = [1.0, 4.0, 6.0, 5.0, 3.0, 5.0, 5.0, 5.0];
/// The filters that came later, in `circuits`.
const OTHERS: [usize; 5] = [1, 3, 5, 12, 13];

impl Processor for Operators {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[MATRIX + OPS * (OPS - 1) / 2 + i as usize];
        let of = |n: usize, what: usize| p[n * EACH + what];
        let fast = cx.sr * 2.0;
        let slow = cx.sr / PART as f64;
        let wheel = cx.wheel;
        let lfo = self.lfo.follow(g(P::lfo) as usize, g(P::sync), g(P::rate), cx);
        let bend = inputs.cv(1) + cx.bend * g(P::range) / 2.0 + lfo * (g(P::vibrato) + wheel * g(P::w_vibrato)).powi(2) * 4.0;
        let index = (g(P::index) + inputs.cv(0) + wheel * g(P::w_index) + cx.pressure * 0.3) * (1.0 + lfo * g(P::lfo_index)).max(0.0);
        let (voices, mode) = mode(g(P::keys), VOICES);
        let outs: [f64; OPS] = std::array::from_fn(|n| of(n, 15) * of(n, 5));
        let coefs: [AdsrCoef; OPS] = std::array::from_fn(|n| adsr(&p[n * EACH + 6..], slow));
        let filter = adsr(&p[MATRIX + OPS * (OPS - 1) / 2 + P::f_attack as usize..], slow);
        // in turns: at the top, four times what makes a sine lose its own note
        let paths: [[f64; OPS]; OPS] = std::array::from_fn(|a| std::array::from_fn(|b| if b < a { p[MATRIX + a * (a - 1) / 2 + b].powi(2) * 1.6 } else { 0.0 }));
        let waves: [usize; OPS] = std::array::from_fn(|n| of(n, 0) as usize);
        let sides: [[f64; 2]; OPS] = std::array::from_fn(|n| [of(n, 15) * (1.0 - of(n, 16)).min(1.0), of(n, 15) * (1.0 + of(n, 16)).min(1.0)]);
        let kind = g(P::filter) as usize;
        // those that neither sound nor move one that does are not calculated
        let mut used = [false; OPS];
        for n in 0..OPS {
            used[n] = of(n, 5) > 0.0 && (outs[n] > 0.0 || (0..n).any(|b| used[b] && paths[n][b] > 0.0));
        }
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let all = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], voices, mode, |i| all[i].level(&outs)) {
                    let v = &mut all[i];
                    if v.level(&outs) < 1e-4 {
                        v.ops = Default::default();
                        v.filters = Default::default();
                        v.sieves.iter_mut().for_each(Sieve::clear);
                    }
                    v.time = 0.0;
                    v.ops.iter_mut().for_each(|o| o.env.trigger());
                    v.filter.trigger();
                }
                next += 1;
            }
            self.keys.slide(g(P::glide), cx.sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if !key.gate && v.level(&outs) < 1e-5 {
                    continue;
                }
                v.time += 1.0 / slow;
                let mut dt = [0.0; OPS];
                let mut to = [0.0; OPS];
                for n in (0..OPS).filter(|n| used[*n]) {
                    let own = v.off[n] * g(P::age) * 0.12;
                    let base = if of(n, 3) > 0.5 { of(n, 4) } else { hertz(key.pitch + bend + own) * of(n, 1) };
                    dt[n] = base * (of(n, 2) / 1200.0).exp2() / fast;
                    let o = &mut v.ops[n];
                    // until its delay is over it has not started
                    if v.time > of(n, 10) || !key.gate {
                        o.env.tick(key.gate, &coefs[n]);
                    }
                    let vel = 1.0 - of(n, 11) * (1.0 - key.vel);
                    let kbd = (of(n, 12) * (key.pitch - 60.0) / 12.0).exp2().min(2.0);
                    let tremolo = 1.0 - of(n, 14) * (0.5 - 0.5 * lfo);
                    to[n] = o.env.level * of(n, 5) * vel * vel * kbd * tremolo * if dt[n] * REACH[waves[n]] < 0.5 { 1.0 } else { 0.0 };
                }
                // what they reach stays under half of the rate (Carson's rule)
                let mut moves = [[0.0; OPS]; OPS];
                for a in 1..OPS {
                    for b in 0..a {
                        if used[a] && used[b] && paths[a][b] > 0.0 {
                            let room = (0.62 - dt[b]) / (dt[a] * REACH[waves[a]]).max(1e-6) - 1.0;
                            let loud = to[a].max(v.ops[a].loud).max(1e-6);
                            moves[a][b] = (paths[a][b] * index).clamp(0.0, (room / std::f64::consts::TAU).max(0.0) / loud);
                        }
                    }
                }
                let back: [f64; OPS] = std::array::from_fn(|n| of(n, 13).powi(2) * 0.55 * (0.06 / dt[n].max(1e-6)).min(1.0));
                let env = v.filter.tick(key.gate, &filter);
                let octaves = env * g(P::env) + (key.pitch - 60.0) / 24.0 + inputs.cv(2) * 4.0;
                let coef = SvfCoef::new((g(P::cutoff) * octaves.exp2()).clamp(20.0, 19000.0), 0.6 * 25f64.powf(g(P::reso)), fast);
                let sieve = (kind > 4).then(|| SieveCoef::new(OTHERS[kind - 5], g(P::cutoff) * octaves.exp2(), g(P::reso), 1.0, fast));
                let flat = SvfCoef::new((g(P::cutoff) * octaves.exp2()).clamp(20.0, 19000.0), 0.6, fast);
                let step: [f64; OPS] = std::array::from_fn(|n| (to[n] - v.ops[n].loud) / (PART * 2) as f64);
                for i in from * 2..(from + PART) * 2 {
                    let mut y = [0.0; OPS];
                    let mut both = [0.0; 2];
                    for n in (0..OPS).rev() {
                        if !used[n] {
                            continue;
                        }
                        let o = &mut v.ops[n];
                        let mut push = (o.last[0] + o.last[1]) * 0.5 * back[n];
                        for a in n + 1..OPS {
                            push += y[a] * moves[a][n];
                        }
                        o.loud += step[n];
                        let way = of(n, 17) as usize;
                        let (bend, fold) = (of(n, 18), of(n, 19));
                        let x = if way == 0 && bend == 0.0 && fold == 0.0 { shape(waves[n], o.phase + push) } else {
                            let at = (0.5 - 0.5 * (bend + if way == 2 { push } else { 0.0 })).clamp(dt[n] * 6.0, 1.0 - dt[n] * 6.0).clamp(0.02, 0.98);
                            let x = shape(waves[n], bent(o.phase + if way == 0 { push } else { 0.0 }, at));
                            // it goes round a sine as many times as it is pushed
                            let fold = (fold + if way == 1 { push.abs() } else { 0.0 }).min((0.05 / dt[n]).min(1.5));
                            let x = if fold > 0.0 { x + (sine(x * (0.25 + 1.6 * fold)) - x) * (fold * 6.0).min(1.0) } else { x };
                            if way == 3 { x * push * 3.0 } else { x }
                        } * o.loud;
                        o.last = [x, o.last[0]];
                        o.phase += dt[n];
                        o.phase -= o.phase as i64 as f64;
                        y[n] = x;
                        both[0] += x * sides[n][0];
                        both[1] += x * sides[n][1];
                    }
                    for s in 0..2 {
                        let [a, b] = &mut v.filters[s];
                        let x = both[s] * 0.3;
                        fine[s][i] += match kind {
                            0 => x,
                            1 => a.tick(x, &coef).0,
                            2 => b.tick(a.tick(x, &flat).0, &coef).0,
                            3 => a.tick(x, &coef).1,
                            4 => a.tick(x, &coef).2,
                            _ => sieve.as_ref().map_or(x, |c| v.sieves[s].tick(x, c)),
                        };
                    }
                }
            }
        }
        let mut both = self.twice.down(&fine);
        // half of a wave longer than the other does not stand in the middle
        if (0..OPS).any(|n| used[n] && (of(n, 17) > 0.5 || of(n, 18) != 0.0)) {
            for (side, still) in both.iter_mut().zip(&mut self.still) {
                side.iter_mut().for_each(|x| *x = still.tick(*x, 0.9993));
            }
        }
        if g(P::chorus) > 0.0 {
            self.tail.chorus(&mut both, 0.7, g(P::chorus), cx.sr);
        }
        let hall = g(P::hall);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = [both[0][i], both[1][i]];
            let wet = if hall > 0.0 { self.hall.tick(x, 0.5 + hall * 0.5) } else { [0.0; 2] };
            (out[0].l[i], out[0].r[i]) = ((x[0] + wet[0] * hall * 0.6) * level, (x[1] + wet[1] * hall * 0.6) * level);
        }
    }
}

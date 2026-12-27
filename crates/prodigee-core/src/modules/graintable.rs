use super::voices::*;
use super::waves::wrap;
use crate::catalog::{Param, Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::{PI, TAU};
use std::sync::LazyLock;

const VOICES: usize = 16;
const SWITCH: &[&str] = &["off", "on"];
const TABLES: &[&str] = &[
    "opening saw", "pulses", "vowels", "whisper", "choir", "throat", "flute", "reed", "brass swell", "bowed", "guitar", "harp", "glass", "metal", "wires", "water", "engine", "radio", "robot", "stairs", "seeds", "deep", "sparks", "comb walk",
];
const FILTERS: &[&str] = &["lp12", "bp12", "comb +", "comb -", "am"];
const CURVES: &[&str] = &["triangle", "sine", "saw up", "saw down", "square", "random", "smooth random", "half sine", "steps up", "steps down", "bounce", "swell", "pulse", "gallop", "stutter", "zigzag"];

macro_rules! osc {
    ($k:literal, $group:literal, $on:literal, $table:literal) => {
        [
            choice("On", $group, SWITCH, $on).key(concat!($k, "_on")),
            choice("Table", $group, TABLES, $table).key(concat!($k, "_table")),
            whole("Octave", $group, -4.0, 4.0, 0.0, "").key(concat!($k, "_oct")),
            whole("Semi", $group, -12.0, 12.0, 0.0, "st").key(concat!($k, "_semi")),
            lin("Cent", $group, -50.0, 50.0, 0.0, "ct").key(concat!($k, "_cent")),
            lin("Motion", $group, -4.0, 4.0, 0.0, "").key(concat!($k, "_motion")),
            lin("Index", $group, 0.0, 1.0, 0.0, "").key(concat!($k, "_index")),
            lin("Shift", $group, -24.0, 24.0, 0.0, "st").key(concat!($k, "_shift")),
            log("Attack", $group, 0.001, 10.0, 0.002, "s").key(concat!($k, "_attack")),
            log("Decay", $group, 0.005, 20.0, 1.0, "s").key(concat!($k, "_decay")),
            lin("Sustain", $group, 0.0, 1.0, 0.8, "").key(concat!($k, "_sustain")),
            log("Release", $group, 0.005, 20.0, 0.25, "s").key(concat!($k, "_release")),
            lin("Level", $group, -60.0, 6.0, 0.0, "dB").key(concat!($k, "_level")),
        ]
    };
}
macro_rules! modulator {
    ($k:literal, $group:literal, $one:literal, $two:literal, $three:literal) => {
        [
            choice("Curve", $group, CURVES, 0).key(concat!($k, "_curve")),
            choice("Sync", $group, SYNCS, 0).key(concat!($k, "_sync")),
            log("Rate", $group, 0.02, 50.0, 1.0, "Hz").key(concat!($k, "_rate")),
            choice("One shot", $group, SWITCH, 0).key(concat!($k, "_once")),
            choice("Moves", $group, &["both", "A", "B"], 0).key(concat!($k, "_who")),
            lin($one, $group, -1.0, 1.0, 0.0, "").key(concat!($k, "_one")),
            lin($two, $group, -1.0, 1.0, 0.0, "").key(concat!($k, "_two")),
            lin($three, $group, -1.0, 1.0, 0.0, "").key(concat!($k, "_three")),
        ]
    };
}
macro_rules! filter {
    ($k:literal, $group:literal, $on:literal) => {
        [
            choice("On", $group, SWITCH, $on).key(concat!($k, "_on")),
            choice("Type", $group, FILTERS, 0).key(concat!($k, "_type")),
            log("Freq", $group, 20.0, 18000.0, 6000.0, "Hz").key(concat!($k, "_freq")),
            lin("Reso", $group, 0.0, 1.0, 0.15, "").key(concat!($k, "_reso")),
            choice("Keyboard", $group, SWITCH, 0).key(concat!($k, "_kbd")),
            choice("Envelope", $group, SWITCH, 1).key(concat!($k, "_env")),
        ]
    };
}

const OSC: usize = 13;
const MOD: usize = 8;
const FILTER: usize = 6;
const REST: usize = 2 * (OSC + MOD + FILTER);

#[allow(dead_code, non_camel_case_types)]
#[derive(Clone, Copy)]
enum Q {
    env, attack, decay, sustain, release, shaper_on, shaper, shape, a_way, b_way, series, v_a, v_b, v_env, v_attack, v_shift, v_mod, wheel, w_index, w_shift, w_filter, w_mod, voices, keys, porta, range, spread, level, count,
}

const fn join<const N: usize>(parts: &[&[Param]]) -> [Param; N] {
    let mut all = [lin("", "", 0.0, 1.0, 0.0, ""); N];
    let (mut i, mut n) = (0, 0);
    while i < parts.len() {
        let mut k = 0;
        while k < parts[i].len() {
            all[n] = parts[i][k];
            n += 1;
            k += 1;
        }
        i += 1;
    }
    assert!(n == N);
    all
}

static PARAMS: &[Param] = &join::<{ REST + Q::count as usize }>(&[
    &osc!("a", "Oscillator A", 1, 0),
    &osc!("b", "Oscillator B", 0, 2),
    &modulator!("ma", "Modulator A", "Pitch", "Index", "Shift"),
    &modulator!("mb", "Modulator B", "Motion", "Level", "Filter"),
    &filter!("fa", "Filter A", 1),
    &filter!("fb", "Filter B", 0),
    &[
        lin("Amount", "Filter env", -8.0, 8.0, 1.0, "oct").key("env"),
        log("Attack", "Filter env", 0.001, 10.0, 0.002, "s").key("attack"),
        log("Decay", "Filter env", 0.005, 20.0, 0.6, "s").key("decay"),
        lin("Sustain", "Filter env", 0.0, 1.0, 0.3, "").key("sustain"),
        log("Release", "Filter env", 0.005, 20.0, 0.3, "s").key("release"),
        choice("On", "Shaper", SWITCH, 0).key("shaper_on"),
        choice("Mode", "Shaper", &["sine", "saturate", "clip", "quant", "noise"], 1).key("shaper"),
        lin("Amount", "Shaper", 0.0, 1.0, 0.3, "").key("shape"),
        choice("A goes to", "Routing", &["filter A", "filters A and B", "filter B", "the output"], 0).key("a_way"),
        choice("B goes to", "Routing", &["filter B", "filter A", "the output"], 0).key("b_way"),
        choice("B into A", "Routing", SWITCH, 0).key("series"),
        lin("Level A", "Velocity", -1.0, 1.0, 0.6, "").key("v_a"),
        lin("Level B", "Velocity", -1.0, 1.0, 0.6, "").key("v_b"),
        lin("Filter env", "Velocity", -1.0, 1.0, 0.0, "").key("v_env"),
        lin("Attack", "Velocity", -1.0, 1.0, 0.0, "").key("v_attack"),
        lin("Shift", "Velocity", -1.0, 1.0, 0.0, "").key("v_shift"),
        lin("Modulators", "Velocity", -1.0, 1.0, 0.0, "").key("v_mod"),
        lin("Wheel", "Wheel", 0.0, 1.0, 0.0, "").key("wheel"),
        lin("Index", "Wheel", -1.0, 1.0, 0.0, "").key("w_index"),
        lin("Shift", "Wheel", -1.0, 1.0, 0.0, "").key("w_shift"),
        lin("Filter", "Wheel", -1.0, 1.0, 0.0, "").key("w_filter"),
        lin("Modulators", "Wheel", -1.0, 1.0, 0.0, "").key("w_mod"),
        whole("Voices", "Play", 1.0, VOICES as f32, 8.0, "").key("voices"),
        choice("Keys", "Play", &["retrig", "legato"], 0).key("keys"),
        log("Slide", "Play", 0.001, 2.0, 0.001, "s").key("porta"),
        whole("Bend", "Play", 0.0, 24.0, 2.0, "st").key("range"),
        lin("Spread", "Play", 0.0, 1.0, 0.4, "").key("spread"),
        lin("Level", "Play", -60.0, 6.0, -6.0, "dB").key("level"),
    ],
]);

const PRESETS: &[Preset] = &[
    Preset { name: "Slow opening", group: "Pads", params: "a_motion=0.12 b_on=on b_table=choir b_motion=0.3 b_oct=1 b_level=-6 a_attack=0.8 a_release=2 b_attack=1.2 b_release=2.5 fa_freq=5000 env=0 spread=0.8 voices=12" },
    Preset { name: "Breathing choir", group: "Pads", params: "a_table=choir a_motion=0.4 b_on=on b_table=whisper b_motion=0.5 b_level=-9 a_attack=0.5 a_release=1.5 b_attack=0.6 b_release=2 mb_curve=sine mb_rate=0.2 mb_three=0.2 fa_freq=4500 b_way=filter_A voices=12" },
    Preset { name: "Under water", group: "Pads", params: "a_table=water a_motion=0.3 b_on=on b_table=deep ma_curve=smooth_random ma_rate=0.8 ma_three=0.5 a_attack=0.6 a_release=2 b_attack=0.4 b_release=2 fa_type=comb_+ fa_freq=350 fa_reso=0.5 env=0" },
    Preset { name: "Talking lead", group: "Leads", params: "a_table=vowels ma_curve=triangle ma_sync=1/4 ma_two=0.6 a_shift=3 fa_freq=9000 env=0 shaper_on=on shape=0.25 voices=1 keys=legato porta=0.05" },
    Preset { name: "Robot", group: "Leads", params: "a_table=robot a_index=0.3 ma_curve=steps_up ma_sync=1/8 ma_three=0.5 shaper_on=on shaper=quant shape=0.35 fa_freq=7000 voices=1 porta=0.02" },
    Preset { name: "Wire bass", group: "Basses", params: "a_table=wires a_oct=-1 a_shift=-5 b_on=on b_table=deep b_oct=-1 fa_freq=300 fa_reso=0.35 env=3.5 decay=0.35 sustain=0.1 b_way=filter_A voices=1 keys=legato porta=0.03" },
    Preset { name: "Throat bass", group: "Basses", params: "a_table=throat a_oct=-1 mb_curve=sine mb_sync=1/8 mb_one=0.6 a_motion=0.6 fa_freq=1200 env=2 decay=0.5 shaper_on=on shape=0.4 voices=1" },
    Preset { name: "Glass keys", group: "Keys", params: "a_table=glass a_decay=2.5 a_sustain=0 a_motion=0.5 b_on=on b_table=sparks b_oct=1 b_level=-10 b_decay=0.4 b_sustain=0 fa_freq=12000 env=0 voices=16" },
    Preset { name: "Plucked grains", group: "Keys", params: "a_table=harp a_motion=0.8 a_decay=1.2 a_sustain=0 a_release=0.5 b_on=on b_table=guitar b_cent=6 b_motion=0.8 b_decay=1.6 b_sustain=0 fa_freq=4000 env=2 decay=0.4 sustain=0 b_way=filter_A voices=16" },
    Preset { name: "Broken radio", group: "Effects", params: "a_table=radio a_motion=2 ma_curve=random ma_rate=7 ma_three=0.8 mb_curve=stutter mb_sync=1/4 mb_two=0.8 shaper_on=on shaper=noise shape=0.3 fa_type=bp12 fa_freq=1800 env=0 voices=4 level=0" },
];

pub static SPEC: Spec = Spec {
    kind: "graintable",
    title: "Graintable Synth",
    about: "Two oscillators that play tables of grains: sounds cut in very short pieces, that can be gone through at any speed without changing the pitch. `motion` is how fast it goes through its table, back with less than 0 and still at 0; `index` is where it starts; `shift` moves the formants up or down and leaves the note where it is. Modulator A moves pitch, index and shift, and B motion, level and filter, in time with the song with `sync`, or only once per note with `once`. The shaper goes before filter A. `am` in a filter multiplies the sound by a sine of its `freq`.",
    color: [62, 98, 70],
    params: PARAMS,
    inputs: &[cv("cutoff_cv"), cv("pitch_cv"), cv("index_cv"), cv("shift_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Twice::LATE,
    plugin: None,
    build: |sr| {
        LazyLock::force(&GRAINS);
        Box::new(Grains { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), mods: [Slow::new(3), Slow::new(4)], twice: Twice::default(), level: Ramp::default() })
    },
};

const FRAMES: usize = 24;
const SIZE: usize = 1024;
const MIPS: usize = 8;
const HARMONICS: usize = 256;

struct Table {
    data: Vec<f64>,
}

static GRAINS: LazyLock<Vec<Table>> = LazyLock::new(|| (0..TABLES.len()).map(Table::new).collect());

/// Harmonic `n` of a table at a moment of its way, as if its note were a C3.
fn strength(table: usize, t: f64, n: usize) -> f64 {
    let k = n as f64;
    let freq = k * 130.8;
    let hill = |at: f64, wide: f64| (-((k - at) / wide).powi(2)).exp();
    let formant = |at: f64, wide: f64| 1.0 / (1.0 + ((freq - at) / wide).powi(2));
    let dice = |seed: usize| {
        let mut x = (n * 7349 + seed * 9151 + table * 131) as u32 | 1;
        for _ in 0..3 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
        }
        x as f64 / u32::MAX as f64
    };
    let step = (t * (FRAMES - 1) as f64).round() as usize;
    let voice = |a: [f64; 3], b: [f64; 3], t: f64| -> f64 { (0..3).map(|i| formant(a[i] * (b[i] / a[i]).powf(t), 60.0 + 40.0 * i as f64) / (1.0 + i as f64 * 0.8)).sum::<f64>() };
    let circle = 0.5 - 0.5 * (t * TAU).cos();
    match table {
        0 => k.powf(-1.0) * (-k * 0.9 * (1.0 - t).powi(3)).exp(),
        1 => (k * PI * (0.5 - 0.46 * circle)).sin() / k,
        2 => {
            const V: [[f64; 3]; 5] = [[730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [270.0, 2290.0, 3010.0], [570.0, 840.0, 2410.0], [300.0, 870.0, 2240.0]];
            let at = t * 3.999;
            voice(V[at as usize], V[at as usize + 1], at.fract()) / k.sqrt()
        }
        3 => dice(step) * (voice([600.0, 1500.0, 2600.0], [400.0, 2100.0, 3400.0], circle) + 0.05) * 1.2,
        4 => (0.6 + 0.5 * dice(step / 3)) * (voice([650.0, 1080.0, 2650.0], [420.0, 800.0, 2600.0], circle) + 0.12 / k),
        5 => voice([700.0, 1100.0, 1300.0], [300.0, 600.0, 900.0], circle) * (1.0 + 1.5 * hill(6.0 + 10.0 * t, 0.7)),
        6 => [1.0, 0.35 + 0.2 * circle, 0.12, 0.05].get(n - 1).copied().unwrap_or(0.0) + 0.012 * dice(step),
        7 => (if n % 2 == 1 { 1.0 } else { 0.12 + 0.3 * t }) / k.powf(0.7) * (0.3 + formant(1200.0 + 700.0 * circle, 500.0)),
        8 => k.powf(-0.4) * (-k / (2.0 + 26.0 * (t * PI).sin())).exp(),
        9 => (0.5 + 0.7 * dice(step / 2)) / k * (0.4 + formant(480.0, 120.0) + formant(1300.0, 300.0) + 0.7 * formant(3000.0, 700.0)),
        10 => (k * PI * 0.13).sin().abs() / k.powf(0.7) * (-k * (0.01 + 0.3 * t)).exp(),
        11 => (k * PI * 0.35).sin().abs() / k.powf(0.8) * (-k * (0.02 + 0.6 * t)).exp(),
        12 => [1.0, 0.0, 0.1, 0.6 * (1.0 - t), 0.0, 0.0, 0.5 * (1.0 - t).powi(2), 0.0, 0.0, 0.35 * (1.0 - t).powi(3), 0.0, 0.0, 0.3 * (1.0 - t).powi(4)].get(n - 1).copied().unwrap_or(0.0),
        13 => if dice(1) > 0.72 { dice(2) * (0.4 + 0.6 * (t * TAU * (1.0 + (n % 5) as f64) + k).sin().abs()) * (-k / 70.0).exp() } else { 0.02 / k },
        14 => (k * 0.21 + t * TAU).cos().powi(2) / k.powf(0.45) * (-k / 60.0).exp(),
        15 => hill(2.0 + 9.0 * circle, 1.2) + 0.7 * hill(5.0 + 14.0 * (t * 3.0 * TAU).sin().abs(), 1.0) + 0.4 / k,
        16 => (if n.is_multiple_of(4) { 1.0 } else { 0.35 }) * (0.4 + 0.6 * dice(step / 4)) / k.powf(0.5) * (-k / 30.0).exp(),
        17 => dice(step) * dice(step + 50) * (0.02 + formant(900.0 + 2200.0 * dice(step + 7), 300.0)),
        18 => (voice([300.0, 2300.0, 3000.0], [700.0, 1200.0, 2500.0], (t * 6.0).floor() / 5.0)) * if n % 2 == 1 { 1.0 } else { 0.4 },
        19 => if n == 1 + (t * 15.0) as usize { 1.0 } else if n == 1 { 0.6 } else { 0.0 },
        20 => if dice(step / 2) > 0.85 { 1.0 / k.powf(0.3) * (-k / 50.0).exp() } else { 0.1 / k },
        21 => [1.0, 0.5 * circle, 0.25, 0.1 * t, 0.05].get(n - 1).copied().unwrap_or(0.0),
        22 => if n > 4 { dice(step) * (-k / 60.0).exp() * 0.6 } else { 0.2 / k },
        _ => (1.0 + (k * TAU * (0.5 + 0.45 * t) / 3.0).cos()) / k,
    }
}

impl Table {
    fn new(table: usize) -> Self {
        let mut data = Vec::with_capacity(FRAMES * MIPS * SIZE);
        for frame in 0..FRAMES {
            let t = frame as f64 / (FRAMES - 1) as f64;
            let harmonics: Vec<[f64; 2]> = (1..HARMONICS).map(|n| {
                let a = strength(table, t, n);
                // the same in all the frames, so that they melt well
                let turn = TAU * (n * n) as f64 * 0.0093;
                [a * turn.cos(), a * turn.sin()]
            }).collect();
            // as loud in all the frames, and not as high
            let power: f64 = harmonics.iter().map(|[a, b]| a * a + b * b).sum::<f64>().max(1e-9);
            for mip in 0..MIPS {
                let (mut re, mut im) = (vec![0.0; SIZE], vec![0.0; SIZE]);
                for (i, [s, c]) in harmonics.iter().enumerate().take(HARMONICS >> mip) {
                    (re[i + 1], im[i + 1]) = (*c, *s);
                }
                fft(&mut re, &mut im);
                data.extend(re.iter().map(|x| x * 0.55 / power.sqrt()));
            }
        }
        Table { data }
    }

    fn read(&self, frame: f64, mip: usize, phase: f64) -> f64 {
        let first = (frame as usize).min(FRAMES - 2);
        let k = frame - first as f64;
        let x = phase * SIZE as f64;
        let i = x as usize;
        let t = x - i as f64;
        let at = |frame: usize| (frame * MIPS + mip) * SIZE;
        let (one, two) = (&self.data[at(first)..][..SIZE], &self.data[at(first + 1)..][..SIZE]);
        let get = |n: usize| {
            let j = (i + SIZE + n - 1) & (SIZE - 1);
            one[j] + (two[j] - one[j]) * k
        };
        let (a, b, c, d) = (get(0), get(1), get(2), get(3));
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    }
}

/// The curves of the modulators that the slow waves do not have.
fn curve(slow: &Slow, kind: usize) -> f64 {
    let x = slow.phase;
    match kind {
        0..=6 => slow.value(kind),
        7 => (x * PI).sin(),
        8 => (x * 8.0).floor() / 3.5 - 1.0,
        9 => 1.0 - (x * 8.0).floor() / 3.5,
        10 => ((x * 3.0 * PI).cos().abs() * (1.0 - x)) * 2.0 - 1.0,
        11 => x * x * 2.0 - 1.0,
        12 => if x < 0.12 { 1.0 } else { -1.0 },
        13 => if x < 0.25 || (0.5..0.625).contains(&x) || (0.75..0.875).contains(&x) { 1.0 } else { -1.0 },
        14 => if x < 0.5 { 1.0 } else if ((x * 16.0) as usize).is_multiple_of(2) { 1.0 } else { -1.0 },
        _ => 1.0 - 2.0 * ((x * 4.0).fract() - x).abs(),
    }
}

struct Gate {
    svf: Svf,
    comb: Delay,
    back: f64,
    phase: f64,
}

struct GateCoef {
    kind: usize,
    svf: SvfCoef,
    q: f64,
    delay: f64,
    reso: f64,
    dt: f64,
}

impl GateCoef {
    fn new(kind: usize, freq: f64, reso: f64, sr: f64) -> Self {
        let freq = freq.clamp(20.0, 19000.0);
        let q = 0.6 * 30f64.powf(reso);
        GateCoef { kind, svf: SvfCoef::new(freq, q, sr), q, delay: sr / freq - 1.0, reso, dt: freq / sr }
    }
}

impl Gate {
    fn tick(&mut self, x: f64, c: &GateCoef) -> f64 {
        match c.kind {
            0 => self.svf.tick(x, &c.svf).0,
            1 => self.svf.tick(x, &c.svf).1 / c.q.sqrt(),
            2 | 3 => {
                let old = self.comb.read_smooth(c.delay);
                self.back += (old - self.back) * 0.7;
                let k = if c.kind == 2 { 0.4 + 0.58 * c.reso } else { -0.4 - 0.58 * c.reso };
                let y = x + self.back * k;
                self.comb.push((y * 0.25).tanh() * 4.0);
                y * (1.0 - 0.5 * k.abs())
            }
            _ => {
                self.phase = wrap(self.phase + c.dt);
                x * (1.0 - c.reso + c.reso * (self.phase * TAU).sin() * 1.4)
            }
        }
    }
}

struct Voice {
    phase: [f64; 2],
    /// Where each one goes in its table, back and forth.
    place: [f64; 2],
    amps: [Adsr; 2],
    env: Adsr,
    slow: [Slow; 2],
    gates: [Gate; 2],
    noise: Noise,
    turn: f64,
    side: f64,
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        let gate = || Gate { svf: Svf::default(), comb: Delay::new((sr * 0.1) as usize), back: 0.0, phase: 0.0 };
        Voice { phase: [0.0; 2], place: [0.0; 2], amps: [Adsr::default(); 2], env: Adsr::default(), slow: [Slow::new(i + 7), Slow::new(i + 57)], gates: [gate(), gate()], noise: Noise::new(i + 1), turn: 0.0, side: if i.is_multiple_of(2) { 1.0 } else { -1.0 } }
    }
}

struct Grains {
    keys: Keys,
    voices: Vec<Voice>,
    /// Those of the whole, for the modulators that go with the song.
    mods: [Slow; 2],
    twice: Twice,
    level: Ramp,
}

fn shaped(kind: usize, x: f64, k: f64, noise: &mut Noise) -> f64 {
    match kind {
        0 => (x * (1.0 + 6.0 * k)).sin(),
        1 => (x * (1.0 + 11.0 * k)).tanh() / (1.0 + k),
        2 => (x * (1.0 + 9.0 * k)).clamp(-0.7, 0.7) * 1.2,
        3 => {
            let steps = 2f64.powf(8.0 - 7.0 * k);
            (x * steps).round() / steps
        }
        _ => x * (1.0 + noise.tick() * k * 1.5),
    }
}

impl Processor for Grains {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: Q| p[REST + i as usize];
        let fast = cx.sr * 2.0;
        let part = PART as f64 / cx.sr;
        let osc: [&[f64]; 2] = [&p[..OSC], &p[OSC..2 * OSC]];
        let mods: [&[f64]; 2] = [&p[2 * OSC..][..MOD], &p[2 * OSC + MOD..][..MOD]];
        let filters: [&[f64]; 2] = [&p[2 * (OSC + MOD)..][..FILTER], &p[2 * (OSC + MOD) + FILTER..][..FILTER]];
        let wheel = (g(Q::wheel) + cx.wheel).min(1.0);
        let mode = if g(Q::keys) > 0.5 { Mode::Legato } else { Mode::Retrig };
        let env = adsr(&p[REST + Q::attack as usize..], fast);
        let amps = osc.map(|o| adsr(&o[8..], fast));
        for (slow, m) in self.mods.iter_mut().zip(mods) {
            slow.follow(0, m[1], m[2], cx);
        }
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let voices = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], g(Q::voices) as usize, mode, |i| voices[i].amps[0].level.max(voices[i].amps[1].level)) {
                    let v = &mut voices[i];
                    if v.amps[0].level.max(v.amps[1].level) < 1e-4 {
                        v.phase = [0.0; 2];
                        for gate in &mut v.gates {
                            gate.comb.clear();
                            (gate.svf, gate.back) = (Svf::default(), 0.0);
                        }
                    }
                    (v.place, v.turn) = ([0.0; 2], 0.0);
                    v.slow.iter_mut().for_each(|s| s.phase = 0.0);
                    v.amps.iter_mut().for_each(Adsr::trigger);
                    v.env.trigger();
                }
                next += 1;
            }
            self.keys.slide(g(Q::porta), cx.sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if !key.gate && v.amps[0].level.max(v.amps[1].level) < 1e-5 {
                    continue;
                }
                v.turn += part;
                let deep = (1.0 + g(Q::v_mod) * key.vel + g(Q::w_mod) * wheel).clamp(0.0, 2.0);
                let moves: [f64; 2] = std::array::from_fn(|m| {
                    let q = mods[m];
                    let hertz = rate(q[1], q[2], cx);
                    if q[3] > 0.5 {
                        // once per note, and it stays at the end
                        v.slow[m].phase = (v.turn * hertz).min(0.9999);
                        curve(&v.slow[m], q[0] as usize) * deep
                    } else {
                        curve(&self.mods[m], q[0] as usize) * deep
                    }
                });
                // `who` leaves one of the oscillators alone
                let reach = |m: usize, o: usize| if mods[m][4] as usize == 0 || mods[m][4] as usize == o + 1 { moves[m] } else { 0.0 };
                let mut parts = [(0.0, 0.0, 0.0, 0usize, 0.0); 2];
                for o in 0..2 {
                    let q = osc[o];
                    let pitch = key.pitch + q[2] * 12.0 + q[3] + q[4] / 100.0 + cx.bend * g(Q::range) / 2.0 + inputs.cv(1) + reach(0, o) * mods[0][5].powi(3) * 24.0;
                    let dt = (hertz(pitch) / fast).min(0.24);
                    // 1 goes through the table in a second
                    v.place[o] += part * (q[5] + reach(1, o) * mods[1][5] * 4.0);
                    let at = v.place[o] + q[6] + reach(0, o) * mods[0][6] + g(Q::w_index) * wheel + inputs.cv(2);
                    // from the end it comes back
                    let at = 1.0 - (at.rem_euclid(2.0) - 1.0).abs();
                    let shift = q[7] + reach(0, o) * mods[0][7] * 24.0 + g(Q::v_shift) * key.vel * 24.0 + g(Q::w_shift) * wheel * 24.0 + inputs.cv(3) * 24.0;
                    let ratio = (shift.clamp(-36.0, 36.0) / 12.0).exp2();
                    let mip = ((HARMONICS as f64 * dt * ratio / 0.7).max(1.0).log2().ceil() as usize).min(MIPS - 1);
                    let hard = g(if o == 0 { Q::v_a } else { Q::v_b });
                    let vel = 1.0 - hard.abs() + hard.abs() * if hard >= 0.0 { key.vel } else { 1.0 - key.vel };
                    let level = if q[0] > 0.5 { db(q[12]) * vel * (1.0 + reach(1, o) * mods[1][6]).clamp(0.0, 2.0) } else { 0.0 };
                    parts[o] = (dt, at * (FRAMES - 1) as f64, ratio, mip, level);
                }
                let octaves = v.env.level * (g(Q::env) + g(Q::v_env) * 8.0 * key.vel);
                let coefs: [GateCoef; 2] = std::array::from_fn(|f| {
                    let q = filters[f];
                    let up = if q[5] > 0.5 { octaves } else { 0.0 } + if q[4] > 0.5 { (key.pitch - 60.0) / 12.0 } else { 0.0 } + reach(1, f) * mods[1][7] * 4.0 + g(Q::w_filter) * wheel * 5.0 + inputs.cv(0) * 4.0;
                    GateCoef::new(q[1] as usize, q[2] * up.exp2(), q[3], fast)
                });
                let quick = (-4.0 * g(Q::v_attack) * key.vel).exp2();
                let amps = amps.map(|a| AdsrCoef { attack: (a.attack * quick).min(1.0), ..a });
                let tables = [&GRAINS[osc[0][1] as usize], &GRAINS[osc[1][1] as usize]];
                let (way_a, way_b) = (g(Q::a_way) as usize, g(Q::b_way) as usize);
                let spread = g(Q::spread) * 0.5 * v.side;
                for i in from * 2..(from + PART) * 2 {
                    let mut x = [0.0; 2];
                    for o in 0..2 {
                        let (dt, frame, ratio, mip, level) = parts[o];
                        let amp = v.amps[o].tick(key.gate, &amps[o]);
                        if level <= 0.0 {
                            continue;
                        }
                        // two grains of two periods, one in the middle of the other
                        let phase = v.phase[o];
                        let w = 0.5 - 0.5 * (phase * PI).cos();
                        let one = tables[o].read(frame, mip, wrap(phase * ratio));
                        let two = tables[o].read(frame, mip, wrap((phase + 1.0) * ratio));
                        x[o] = (one * w + two * (1.0 - w)) * amp * level;
                        v.phase[o] = wrap(phase + dt);
                    }
                    v.env.tick(key.gate, &env);
                    let to_a = if way_a < 2 { x[0] } else { 0.0 } + if way_b == 1 { x[1] } else { 0.0 };
                    let to_b = if way_a == 1 || way_a == 2 { x[0] } else { 0.0 } + if way_b == 0 { x[1] } else { 0.0 };
                    let b = if filters[1][0] > 0.5 { v.gates[1].tick(to_b, &coefs[1]) } else { to_b };
                    let series = g(Q::series) > 0.5;
                    let mut a = to_a + if series { b } else { 0.0 };
                    if g(Q::shaper_on) > 0.5 {
                        a = shaped(g(Q::shaper) as usize, a, g(Q::shape), &mut v.noise);
                    }
                    let a = if filters[0][0] > 0.5 { v.gates[0].tick(a, &coefs[0]) } else { a };
                    let a = a + if way_a == 3 { x[0] } else { 0.0 };
                    let b = if series { 0.0 } else { b } + if way_b == 2 { x[1] } else { 0.0 };
                    let (a, b) = ((a * 0.5).tanh() * 0.95, (b * 0.5).tanh() * 0.95);
                    fine[0][i] += a * (0.5 + spread) + b * (0.5 - spread);
                    fine[1][i] += a * (0.5 - spread) + b * (0.5 + spread);
                }
            }
        }
        let [l, r] = self.twice.down(&fine);
        for (i, level) in self.level.to(db(g(Q::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (l[i] * level, r[i] * level);
        }
    }
}

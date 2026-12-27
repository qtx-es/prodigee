use super::voices::*;
use super::waves::{Cycle, WAVES, wrap};
use crate::catalog::{Param, Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const VOICES: usize = 16;
const ROWS: usize = 8;
const SWITCH: &[&str] = &["off", "on"];
const OSCS: &[&str] = &["off", "analog", "wavetable", "phase mod", "fm pair", "multi", "noise"];
const FILTERS: &[&str] = &["off", "ladder", "state low", "state band", "state high", "state notch", "comb +", "comb -", "formant"];
const SHAPES: &[&str] = &["off", "soft", "hard", "saturate", "sine", "bipulse", "unipulse", "peak", "rectify", "wrap"];
const SOURCES: &[&str] = &["none", "filter env", "amp env", "mod env", "global env", "lfo 1", "lfo 2", "velocity", "keyboard", "wheel", "pressure", "pitch wheel", "random", "cv 1", "cv 2", "osc 1", "osc 2", "osc 3"];
const TARGETS: &[&str] = &[
    "none", "osc 1 pitch", "osc 2 pitch", "osc 3 pitch", "all pitches", "osc 1 shape", "osc 2 shape", "osc 3 shape", "osc 1 fm", "osc 2 fm", "osc 3 fm", "mix 1-2", "mix 3", "filter 1 freq", "filter 1 reso", "filter 2 freq",
    "filter 2 reso", "drive", "amp", "pan", "lfo 1 rate", "lfo 2 rate", "global freq", "sync",
];

macro_rules! osc {
    ($n:literal, $group:literal, $kind:literal) => {
        [
            choice("Type", $group, OSCS, $kind).key(concat!("o", $n, "_type")),
            whole("Octave", $group, -4.0, 5.0, 0.0, "").key(concat!("o", $n, "_oct")),
            whole("Semi", $group, 0.0, 12.0, 0.0, "st").key(concat!("o", $n, "_semi")),
            lin("Tune", $group, -50.0, 50.0, 0.0, "ct").key(concat!("o", $n, "_tune")),
            lin("Keyboard", $group, 0.0, 1.0, 1.0, "").key(concat!("o", $n, "_kbd")),
            whole("Wave", $group, 1.0, 16.0, 1.0, "").key(concat!("o", $n, "_wave")),
            lin("Shape", $group, 0.0, 1.0, 0.5, "").key(concat!("o", $n, "_shape")),
            lin("Amount", $group, 0.0, 1.0, 0.3, "").key(concat!("o", $n, "_amount")),
        ]
    };
}
macro_rules! filter {
    ($n:literal, $group:literal, $kind:literal) => {
        [
            choice("Type", $group, FILTERS, $kind).key(concat!("f", $n, "_type")),
            log("Freq", $group, 20.0, 18000.0, 3000.0, "Hz").key(concat!("f", $n, "_freq")),
            lin("Reso", $group, 0.0, 1.0, 0.2, "").key(concat!("f", $n, "_reso")),
            lin("Drive", $group, 0.0, 24.0, 0.0, "dB").key(concat!("f", $n, "_drive")),
            lin("Keyboard", $group, 0.0, 1.0, 0.2, "").key(concat!("f", $n, "_kbd")),
            lin("Velocity", $group, -4.0, 4.0, 0.0, "oct").key(concat!("f", $n, "_vel")),
            lin("Envelope", $group, -8.0, 8.0, 0.0, "oct").key(concat!("f", $n, "_env")),
        ]
    };
}
macro_rules! row {
    ($n:literal) => {
        [
            choice("From", concat!("Cable ", $n), SOURCES, 0).key(concat!("m", $n, "_from")),
            lin("Amount", concat!("Cable ", $n), -1.0, 1.0, 0.0, "").key(concat!("m", $n, "_amount")),
            choice("To", concat!("Cable ", $n), TARGETS, 0).key(concat!("m", $n, "_to")),
            choice("Scale", concat!("Cable ", $n), SOURCES, 0).key(concat!("m", $n, "_scale")),
            lin("By", concat!("Cable ", $n), 0.0, 1.0, 1.0, "").key(concat!("m", $n, "_by")),
        ]
    };
}

const OSC: usize = 8;
const FILTER: usize = 7;
const ROW: usize = 5;
const REST: usize = 3 * OSC + 2 * FILTER;
const CABLES: usize = REST + Q::m1_from as usize;

/// What comes after the oscillators and the filters.
#[allow(dead_code, non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Clone, Copy)]
enum Q {
    sync2, sync3, band, am, level12, balance, level3, into1, into2, shaper, shape, gain, vel, pan,
    a_attack, a_decay, a_sustain, a_release,
    f_attack, f_decay, f_sustain, f_release,
    m_delay, m_attack, m_decay, m_release, m_loop,
    g_attack, g_decay, g_sustain, g_release, global, global_freq, global_reso, global_env,
    lfo1, lfo1_sync, lfo1_rate, lfo1_delay, lfo1_kbd, lfo2, lfo2_sync, lfo2_rate,
    delay, delay_time, delay_back, delay_mix, chorus, chorus_rate, chorus_mix,
    voices, keys, porta, range, wheel, level, m1_from,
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

static PARAMS: &[Param] = &join::<{ CABLES + ROWS * ROW }>(&[
    &osc!("1", "Oscillator 1", 1),
    &osc!("2", "Oscillator 2", 0),
    &osc!("3", "Oscillator 3", 0),
    &filter!("1", "Filter 1", 1),
    &filter!("2", "Filter 2", 0),
    &[
        choice("Sync 2-1", "Mixer", SWITCH, 0).key("sync2"),
        choice("Sync 3-1", "Mixer", SWITCH, 0).key("sync3"),
        lin("Sync edge", "Mixer", 0.0, 1.0, 1.0, "").key("band"),
        lin("AM 2-1", "Mixer", 0.0, 1.0, 0.0, "").key("am"),
        lin("Level 1+2", "Mixer", -60.0, 6.0, 0.0, "dB").key("level12"),
        lin("1 to 2", "Mixer", 0.0, 1.0, 0.0, "").key("balance"),
        lin("Level 3", "Mixer", -60.0, 6.0, 0.0, "dB").key("level3"),
        choice("Filter 1 gets", "Mixer", &["1+2+3", "1+2", "3", "nothing"], 0).key("into1"),
        choice("Filter 2 gets", "Mixer", &["filter 1", "1+2+3", "1+2", "3", "filter 1 and 3"], 0).key("into2"),
        choice("Shaper", "Mixer", SHAPES, 0).key("shaper"),
        lin("Shape", "Mixer", 0.0, 36.0, 6.0, "dB").key("shape"),
        lin("Gain", "Amp", -60.0, 6.0, -3.0, "dB").key("gain"),
        lin("Velocity", "Amp", 0.0, 1.0, 0.6, "").key("vel"),
        lin("Pan", "Amp", -1.0, 1.0, 0.0, "").key("pan"),
        log("Attack", "Amp env", 0.001, 10.0, 0.002, "s").key("a_attack"),
        log("Decay", "Amp env", 0.005, 20.0, 1.0, "s").key("a_decay"),
        lin("Sustain", "Amp env", 0.0, 1.0, 0.8, "").key("a_sustain"),
        log("Release", "Amp env", 0.005, 20.0, 0.25, "s").key("a_release"),
        log("Attack", "Filter env", 0.001, 10.0, 0.002, "s").key("f_attack"),
        log("Decay", "Filter env", 0.005, 20.0, 0.5, "s").key("f_decay"),
        lin("Sustain", "Filter env", 0.0, 1.0, 0.3, "").key("f_sustain"),
        log("Release", "Filter env", 0.005, 20.0, 0.3, "s").key("f_release"),
        log("Delay", "Mod env", 0.001, 10.0, 0.001, "s").key("m_delay"),
        log("Attack", "Mod env", 0.001, 10.0, 0.001, "s").key("m_attack"),
        log("Decay", "Mod env", 0.005, 20.0, 0.5, "s").key("m_decay"),
        log("Release", "Mod env", 0.005, 20.0, 0.3, "s").key("m_release"),
        choice("Loop", "Mod env", SWITCH, 0).key("m_loop"),
        log("Attack", "Global env", 0.001, 10.0, 0.5, "s").key("g_attack"),
        log("Decay", "Global env", 0.005, 20.0, 2.0, "s").key("g_decay"),
        lin("Sustain", "Global env", 0.0, 1.0, 0.5, "").key("g_sustain"),
        log("Release", "Global env", 0.005, 20.0, 1.0, "s").key("g_release"),
        choice("Type", "Global filter", FILTERS, 0).key("global"),
        log("Freq", "Global filter", 20.0, 18000.0, 6000.0, "Hz").key("global_freq"),
        lin("Reso", "Global filter", 0.0, 1.0, 0.2, "").key("global_reso"),
        lin("Envelope", "Global filter", -8.0, 8.0, 0.0, "oct").key("global_env"),
        choice("Wave", "LFO 1", SLOW, 1).key("lfo1"),
        choice("Sync", "LFO 1", SYNCS, 0).key("lfo1_sync"),
        log("Rate", "LFO 1", 0.05, 200.0, 4.0, "Hz").key("lfo1_rate"),
        log("Delay", "LFO 1", 0.001, 5.0, 0.001, "s").key("lfo1_delay"),
        lin("Keyboard", "LFO 1", 0.0, 1.0, 0.0, "").key("lfo1_kbd"),
        choice("Wave", "LFO 2", SLOW, 0).key("lfo2"),
        choice("Sync", "LFO 2", SYNCS, 0).key("lfo2_sync"),
        log("Rate", "LFO 2", 0.02, 50.0, 0.5, "Hz").key("lfo2_rate"),
        choice("Delay", "Effects", SWITCH, 0).key("delay"),
        choice("Time", "Effects", SYNCS, 6).key("delay_time"),
        lin("Feedback", "Effects", 0.0, 0.95, 0.4, "").key("delay_back"),
        lin("Delay mix", "Effects", 0.0, 1.0, 0.25, "").key("delay_mix"),
        choice("Chorus", "Effects", SWITCH, 0).key("chorus"),
        log("Rate", "Effects", 0.05, 8.0, 0.6, "Hz").key("chorus_rate"),
        lin("Chorus mix", "Effects", 0.0, 1.0, 0.5, "").key("chorus_mix"),
        whole("Voices", "Play", 1.0, VOICES as f32, 8.0, "").key("voices"),
        choice("Keys", "Play", &["retrig", "legato"], 0).key("keys"),
        log("Slide", "Play", 0.001, 2.0, 0.001, "s").key("porta"),
        whole("Bend", "Play", 0.0, 24.0, 2.0, "st").key("range"),
        lin("Wheel", "Play", 0.0, 1.0, 0.0, "").key("wheel"),
        lin("Level", "Play", -60.0, 6.0, -6.0, "dB").key("level"),
    ],
    &row!("1"),
    &row!("2"),
    &row!("3"),
    &row!("4"),
    &row!("5"),
    &row!("6"),
    &row!("7"),
    &row!("8"),
]);

const PRESETS: &[Preset] = &[
    Preset { name: "Ladder lead", group: "Leads", params: "o2_type=analog o2_tune=7 o1_tune=-7 balance=0.5 f1_freq=900 f1_reso=0.45 f1_env=3.5 f1_drive=9 voices=1 keys=legato porta=0.07 m1_from=lfo_1 m1_amount=0.04 m1_to=all_pitches m1_scale=wheel lfo1_rate=5.5" },
    Preset { name: "Sync wars", group: "Leads", params: "sync2=on o1_oct=1 o2_type=analog m1_from=mod_env m1_amount=0.7 m1_to=osc_1_pitch m_decay=1.5 f1_freq=7000 f1_type=state_low shaper=saturate shape=12 voices=1 porta=0.03 gain=-7" },
    Preset { name: "Comb wire", group: "Keys", params: "o1_type=noise o1_wave=1 f1_type=comb_+ f1_kbd=1 f1_freq=262 f1_reso=0.96 f_sustain=0 a_decay=2.5 a_sustain=0 a_release=0.6 m1_from=velocity m1_amount=0.4 m1_to=amp gain=-6 level=-3" },
    Preset { name: "Phase clav", group: "Keys", params: "o1_type=phase_mod o1_wave=2 o1_shape=0.7 m1_from=mod_env m1_amount=0.4 m1_to=osc_1_shape m_decay=0.4 f1_freq=6000 f1_type=state_low a_decay=1.4 a_sustain=0 voices=12" },
    Preset { name: "Two operators", group: "Keys", params: "o1_type=fm_pair o1_wave=1 o1_shape=0.1 o1_amount=0.3 m1_from=mod_env m1_amount=0.4 m1_to=osc_1_fm m1_scale=velocity m_decay=0.8 f1_type=off a_decay=3 a_sustain=0 a_release=0.4 voices=16" },
    Preset { name: "Twenty saws", group: "Pads", params: "o1_type=multi o1_amount=0.45 o2_type=multi o2_oct=1 o2_amount=0.35 balance=0.4 f1_type=state_low f1_freq=2800 f1_env=1.5 f_attack=0.8 a_attack=0.4 a_release=1.5 chorus=on delay=on voices=12" },
    Preset { name: "Moving tables", group: "Pads", params: "o1_type=wavetable o1_wave=5 o1_shape=0.2 o2_type=wavetable o2_wave=9 o2_tune=8 balance=0.5 m1_from=lfo_1 m1_amount=0.35 m1_to=osc_1_shape m2_from=lfo_2 m2_amount=0.5 m2_to=osc_2_shape lfo1_rate=0.23 f1_type=state_low f1_freq=4500 a_attack=0.7 a_release=2 chorus=on" },
    Preset { name: "Choir of tubes", group: "Pads", params: "o1_type=multi o1_amount=0.2 f1_type=formant f1_freq=600 f1_reso=0.7 m1_from=lfo_1 m1_amount=0.12 m1_to=filter_1_freq lfo1_rate=0.3 a_attack=0.3 a_release=1 delay=on level=-10" },
    Preset { name: "Fold bass", group: "Basses", params: "o1_type=phase_mod o1_oct=-1 o1_shape=0.2 shaper=sine shape=14 f1_freq=700 f1_env=2.5 f_decay=0.3 f_sustain=0.15 f1_drive=8 voices=1 keys=legato porta=0.04" },
    Preset { name: "Two filters bass", group: "Basses", params: "o1_oct=-1 o1_shape=0.3 o2_type=analog o2_oct=-2 o2_wave=2 balance=0.35 f1_freq=400 f1_reso=0.5 f1_env=3 f_decay=0.25 f_sustain=0.1 f2_type=state_high f2_freq=60 f2_reso=0.4 voices=1" },
    Preset { name: "Steam", group: "Effects", params: "o1_type=noise o1_wave=2 f1_type=state_band f1_freq=500 f1_reso=0.75 m1_from=lfo_1 m1_amount=0.5 m1_to=filter_1_freq lfo1=smooth_random lfo1_rate=1.3 a_attack=0.4 a_release=2 delay=on level=-12" },
];

pub static SPEC: Spec = Spec {
    kind: "modular",
    title: "Modular Synth",
    about: "Synthesizer made of slots. Three oscillators, each of one of six types: analog (`wave` 1 saw, 2 pulse whose width is `shape`, 3 triangle, 4 sine), wavetable (`wave` picks one of 16 journeys and `shape` where in it), phase mod (a sine bent towards other waves by `shape`), fm pair (`wave` is the ratio of the modulator, `amount` how much), multi (eight detuned saws, `amount` apart) and noise (`wave` 1 white, 2 colored by `shape`, 3 a band around the note, 4 static). Two filters per voice and a global one: ladder, state, combs and formant (`freq` and `reso` move the vowel). `into1` and `into2` route them; the shaper is after filter 1. The groups Cable 1 to 8 join any source to any target, scaled by another source: vibrato with the wheel is from lfo 1, amount 0.04, to all pitches, scale wheel. Pitches move up to 4 octaves with amount 1, filters 8. The effects are for the whole.",
    color: [70, 62, 56],
    params: PARAMS,
    inputs: &[cv("cv1"), cv("cv2"), cv("pitch_cv"), notes("notes"), audio("in")],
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
        std::sync::LazyLock::force(&WAVES);
        std::sync::LazyLock::force(&JOURNEYS);
        Box::new(Modular {
            keys: Keys::new(VOICES),
            voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(),
            slow: Slow::new(9),
            global: Adsr::default(),
            last: [Tone::new(sr, 60.0), Tone::new(sr, 60.0)],
            twice: Twice::default(),
            tail: Tail::new(sr),
            level: Ramp::default(),
        })
    },
};

/// Waves that change little by little: 16 journeys of 9 frames.
pub static JOURNEYS: std::sync::LazyLock<Vec<Cycle>> = std::sync::LazyLock::new(|| {
    let mut all = Vec::new();
    for journey in 0..16usize {
        for frame in 0..=8usize {
            let t = frame as f64 / 8.0;
            let harmonics: Vec<[f64; 2]> = (1..400usize).map(|n| {
                let k = n as f64;
                let hill = |at: f64, wide: f64| (-((k - at) / wide).powi(2)).exp();
                let odd = (n % 2) as f64;
                let a = match journey {
                    0 => (-k * (2.5 - 2.45 * t)).exp() * 4.0 + (1.0 / k) * t,
                    1 => odd / k * (1.0 - t) + 1.0 / k * t,
                    2 => (k * std::f64::consts::PI * (0.5 - 0.47 * t)).sin() / k,
                    3 => 0.3 / k + hill(1.0 + 24.0 * t, 1.5 + 2.0 * t),
                    4 => 0.35 / k + hill(3.0 + 5.0 * t, 1.3) + 0.6 * hill(12.0 - 5.0 * t, 1.5) + 0.3 * hill(22.0, 3.0),
                    5 => if n <= 1 + (15.0 * t) as usize { 1.0 / k.sqrt() } else { 0.0 },
                    6 => 1.0 / k * (0.55 + 0.45 * (k * (0.4 + 2.2 * t)).cos()),
                    7 => if n.is_power_of_two() { 1.0 - 0.5 * t } else { t * 0.7 / k },
                    8 => 1.0 / k * (1.0 + (k * t * std::f64::consts::PI).cos()),
                    9 => ((n * 7919 + (t * 8.0) as usize * 104729) % 101) as f64 / 101.0 / k.powf(1.4 - 0.7 * t),
                    10 => if n % 3 == 1 { 1.0 / k.powf(1.3 - 0.6 * t) } else { 0.5 * t / k },
                    11 => k.powf(-2.0 + 1.6 * t) * (-k / 90.0).exp(),
                    12 => hill(1.0, 0.7) + t * hill(7.0, 0.8) + t * t * hill(11.0, 0.8) + t * t * hill(17.0, 1.0),
                    13 => 1.0 / k.powf(1.1) * if (n / (1 + (t * 7.0) as usize)).is_multiple_of(2) { 1.0 } else { 0.15 },
                    14 => 0.5 / k + hill(2.0 + 14.0 * t * t, 1.0) + hill(4.0 + 28.0 * t * t, 1.4) * 0.6,
                    _ => (k * 0.13).cos().powi(2) * (1.0 - t) / k.sqrt() + (k * 0.31).sin().powi(2) * t / k.sqrt(),
                };
                let turn = 0.19 * (k * k) * 0.02;
                [a * turn.cos(), a * turn.sin()]
            }).collect();
            all.push(Cycle::new(&harmonics));
        }
    }
    all
});

/// Any of the filters of `FILTERS`.
struct Tone {
    svf: [Svf; 3],
    ladder: [f64; 4],
    comb: Delay,
    back: f64,
    dirt: Smooth,
}

struct ToneCoef {
    kind: usize,
    coef: [SvfCoef; 3],
    g: f64,
    k: f64,
    drive: f64,
    delay: f64,
    levels: [f64; 3],
}

/// Three resonances of five vowels.
const VOWELS: [[f64; 3]; 5] = [[270.0, 640.0, 2300.0], [400.0, 840.0, 2500.0], [730.0, 1090.0, 2440.0], [530.0, 1840.0, 2480.0], [280.0, 2250.0, 2900.0]];

impl ToneCoef {
    fn new(kind: usize, freq: f64, reso: f64, drive: f64, sr: f64) -> Self {
        let freq = freq.clamp(20.0, 19000.0);
        let q = 0.6 * 30f64.powf(reso);
        let mut coef = [SvfCoef::new(freq, q, sr); 3];
        let mut levels = [1.0, 0.0, 0.0];
        if kind == 8 {
            // the frequency goes through the vowels, and the resonance sharpens them
            let at = ((freq / 20.0).log2() / 9.8 * 4.0).clamp(0.0, 3.999);
            let (i, t) = (at as usize, at.fract());
            for n in 0..3 {
                coef[n] = SvfCoef::new(VOWELS[i][n] * (VOWELS[i + 1][n] / VOWELS[i][n]).powf(t), 3.0 + 14.0 * reso, sr);
            }
            levels = [1.0, 0.7, 0.35];
        }
        let g = (std::f64::consts::PI * (freq / sr).min(0.45)).tan();
        ToneCoef { kind, coef, g: g / (1.0 + g), k: reso * 4.2, drive, delay: (sr / freq - 1.0).max(2.0), levels }
    }
}

impl Tone {
    fn new(sr: f64, lowest: f64) -> Self {
        Tone { svf: Default::default(), ladder: [0.0; 4], comb: Delay::new((sr * 2.0 / lowest) as usize + 8), back: 0.0, dirt: Smooth::default() }
    }

    fn clear(&mut self) {
        (self.svf, self.ladder, self.back) = (Default::default(), [0.0; 4], 0.0);
        self.comb.clear();
    }

    fn tick(&mut self, x: f64, c: &ToneCoef) -> f64 {
        let x = if c.drive > 1.001 { self.dirt.tick(x * c.drive, f64::tanh, |x| x.abs() + (-2.0 * x.abs()).exp().ln_1p()) * (1.0 + 0.4 / c.drive) } else { x };
        match c.kind {
            0 => x,
            1 => {
                // four poles in a row; what comes back is solved without delay and bent
                let g = c.g;
                let h = 1.0 - g;
                let s = &mut self.ladder;
                let rest = h * (s[3] + g * (s[2] + g * (s[1] + g * s[0])));
                let g4 = g * g * g * g;
                let y = (x * (1.0 + 0.5 * c.k) - c.k * rest) / (1.0 + c.k * g4);
                let mut u = (y * 0.5).tanh() * 2.0;
                for s in s.iter_mut() {
                    let v = (u - *s) * g;
                    let y = v + *s;
                    *s = y + v;
                    u = y;
                }
                u
            }
            2 => self.svf[0].tick(x, &c.coef[0]).0,
            3 => self.svf[0].tick(x, &c.coef[0]).1,
            4 => self.svf[0].tick(x, &c.coef[0]).2,
            5 => {
                let (low, _, high) = self.svf[0].tick(x, &c.coef[0]);
                low + high
            }
            6 | 7 => {
                let old = self.comb.read_smooth(c.delay);
                // each turn loses a little of its highs, as a string does
                self.back += (old - self.back) * 0.72;
                let k = (c.k / 4.2).powf(0.35) * 0.995;
                let y = x + if c.kind == 6 { self.back * k } else { -self.back * k };
                self.comb.push((y * 0.25).tanh() * 4.0);
                y * (1.0 - 0.6 * k)
            }
            _ => {
                let mut y = 0.0;
                for ((f, c), level) in self.svf.iter_mut().zip(&c.coef).zip(c.levels) {
                    y += f.tick(x, c).1 * level;
                }
                y
            }
        }
    }
}

fn bent(kind: usize, x: f64, k: f64) -> f64 {
    let x = x * k;
    match kind {
        0 => x / k,
        1 => x.tanh(),
        2 => x.clamp(-1.0, 1.0),
        3 => x / (1.0 + x.abs()) * 1.2,
        4 => (x * 1.4).sin(),
        5 => (x * 3.0).tanh() * (1.0 - (-x * x * 4.0).exp()),
        6 => (x.max(0.0) * 3.0).tanh() * 1.4 - 0.4,
        7 => x * (1.0 - (-x.abs()).exp()) / (1.0 + 0.5 * x.abs()),
        8 => x.abs().tanh() * 1.6 - 0.6,
        _ => {
            let y = (x + 1.0).rem_euclid(4.0);
            if y < 2.0 { y - 1.0 } else { 3.0 - y }
        }
    }
}

struct Voice {
    phase: [f64; 3],
    /// Of the modulator and the copies.
    more: [[f64; 7]; 3],
    tones: [Tone; 2],
    amp: Adsr,
    env: Adsr,
    slow: Slow,
    noise: Noise,
    dark: [f64; 3],
    bands: [Svf; 3],
    held: [f64; 3],
    time: f64,
    random: f64,
    /// The envelope with delay, attack and decay: where it is, and its level.
    third: (f64, f64),
    loud: [f64; 2],
    heard: [f64; 3],
    /// Takes away the constant that a shaper leaves.
    rest: [f64; 2],
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        Voice {
            phase: [0.0; 3],
            more: std::array::from_fn(|o| std::array::from_fn(|k| (o as f64 * 0.31 + k as f64 * 0.619 + i as f64 * 0.17).fract())),
            tones: [Tone::new(sr * 2.0, 20.0), Tone::new(sr * 2.0, 20.0)],
            amp: Adsr::default(),
            env: Adsr::default(),
            slow: Slow::new(i + 90),
            noise: Noise::new(i * 13 + 7),
            dark: [0.0; 3],
            bands: Default::default(),
            held: [0.0; 3],
            time: 0.0,
            random: 0.0,
            third: (0.0, 0.0),
            loud: [0.0; 2],
            heard: [0.0; 3],
            rest: [0.0; 2],
        }
    }
}

struct Modular {
    keys: Keys,
    voices: Vec<Voice>,
    slow: Slow,
    global: Adsr,
    last: [Tone; 2],
    twice: Twice,
    tail: Tail,
    level: Ramp,
}

/// What an oscillator needs for a part of the block.
struct Part<'a> {
    kind: usize,
    wave: usize,
    dt: f64,
    shape: f64,
    amount: f64,
    one: &'a Cycle,
    two: &'a Cycle,
    between: f64,
    mip: usize,
    apart: [f64; 7],
    coef: SvfCoef,
}

impl Processor for Modular {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: Q| p[REST + i as usize];
        let on = |i: Q| p[REST + i as usize] > 0.5;
        let fast = cx.sr * 2.0;
        let wheel = (g(Q::wheel) + cx.wheel).min(1.0);
        let rows: [&[f64]; ROWS] = std::array::from_fn(|r| &p[CABLES + r * ROW..][..ROW]);
        let mut extra = 0.0;
        for r in rows {
            if r[2] as usize == 21 {
                extra += r[1] * wheel;
            }
        }
        let slow = self.slow.follow(g(Q::lfo2) as usize, g(Q::lfo2_sync), g(Q::lfo2_rate) * (extra * 4.0).exp2(), cx);
        let amp = adsr(&p[REST + Q::a_attack as usize..], fast);
        let env = adsr(&p[REST + Q::f_attack as usize..], fast);
        let global = adsr(&p[REST + Q::g_attack as usize..], cx.sr / PART as f64);
        let mode = if on(Q::keys) { Mode::Legato } else { Mode::Retrig };
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        let (own_l, own_r) = inputs.audio(4);
        let part_time = PART as f64 / cx.sr;
        let saw = &WAVES[0];
        let mut last = ToneCoef::new(0, 1000.0, 0.0, 1.0, cx.sr);
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let voices = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], g(Q::voices) as usize, mode, |i| voices[i].amp.level) {
                    let v = &mut voices[i];
                    if v.amp.level < 1e-4 {
                        v.phase = [0.0; 3];
                        v.tones.iter_mut().for_each(Tone::clear);
                        (v.loud, v.rest) = ([0.0; 2], [0.0; 2]);
                    }
                    (v.time, v.third, v.slow.phase) = (0.0, (0.0, 0.0), 0.0);
                    v.random = v.noise.tick();
                    v.amp.trigger();
                    v.env.trigger();
                    self.global.trigger();
                }
                next += 1;
            }
            self.keys.slide(g(Q::porta), cx.sr);
            let down = self.keys.keys.iter().any(|k| k.gate);
            let whole = self.global.tick(down, &global);
            let mut global_freq = 0.0;
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if !key.gate && v.amp.level < 1e-5 {
                    continue;
                }
                v.time += part_time;
                let (at, level) = &mut v.third;
                *at += part_time;
                let (wait, rise, fall) = (g(Q::m_delay), g(Q::m_attack), g(Q::m_decay));
                *level = if !key.gate {
                    *level * (-4.0 * part_time / g(Q::m_release)).exp()
                } else if *at < wait {
                    0.0
                } else if *at < wait + rise {
                    (*at - wait) / rise
                } else {
                    if on(Q::m_loop) && *at > wait + rise + fall {
                        *at = wait;
                    }
                    (-4.0 * (*at - wait - rise).max(0.0) / fall).exp()
                };
                let third = v.third.1;
                let source = |v: &Voice, n: usize, lfo: f64| match n {
                    1 => v.env.level,
                    2 => v.amp.level,
                    3 => third,
                    4 => whole,
                    5 => lfo,
                    6 => slow,
                    7 => key.vel,
                    8 => (key.pitch - 60.0) / 48.0,
                    9 => wheel,
                    10 => cx.pressure,
                    11 => cx.bend / 2.0,
                    12 => v.random,
                    13 => inputs.cv(0),
                    14 => inputs.cv(1),
                    15..=17 => v.heard[n - 15],
                    _ => 0.0,
                };
                // the rate of an LFO is moved with what it gave before
                let moved = |v: &Voice, to: usize, lfo: f64| -> f64 {
                    rows.iter().filter(|r| r[2] as usize == to && r[0] > 0.5).map(|r| {
                        let by = if r[3] > 0.5 { 1.0 - r[4] + r[4] * source(v, r[3] as usize, lfo) } else { 1.0 };
                        source(v, r[0] as usize, lfo) * r[1] * by
                    }).sum()
                };
                let was = v.slow.value(g(Q::lfo1) as usize);
                let speed = rate(g(Q::lfo1_sync), g(Q::lfo1_rate), cx) * (moved(v, 20, was) * 4.0 + g(Q::lfo1_kbd) * (key.pitch - 60.0) / 12.0).exp2();
                let late = ((v.time - g(Q::lfo1_delay)) / (g(Q::lfo1_delay) * 0.5).max(0.005)).clamp(0.0, 1.0);
                let lfo = v.slow.tick(g(Q::lfo1) as usize, (speed * part_time).min(0.5)) * late;
                let to = |n: usize| moved(v, n, lfo);

                let bend = cx.bend * g(Q::range) / 2.0 + inputs.cv(2) + to(4) * 48.0;
                let parts: [Part; 3] = std::array::from_fn(|o| {
                    let q = &p[o * OSC..][..OSC];
                    let pitch = 60.0 + (key.pitch - 60.0) * q[4] + q[1] * 12.0 + q[2] + q[3] / 100.0 + bend + to(1 + o) * 48.0;
                    let dt = (hertz(pitch) / fast).min(0.24);
                    let shape = (q[6] + to(5 + o)).clamp(0.0, 1.0);
                    let amount = (q[7] + to(8 + o)).clamp(0.0, 1.0);
                    let (kind, wave) = (q[0] as usize, q[5] as usize - 1);
                    let at = shape * 7.999;
                    let first = if kind == 2 { wave * 9 + at as usize } else { 0 };
                    let apart = [-1.0, 0.71, -0.43, 0.17, 0.38, -0.79, 0.94].map(|k: f64| (k * amount * 0.6 / 12.0).exp2());
                    let coef = SvfCoef::new((dt * fast).min(16000.0), 2.0 + 60.0 * shape, fast);
                    Part { kind, wave, dt, shape, amount, one: &JOURNEYS[first], two: &JOURNEYS[first + 1], between: at.fract(), mip: Cycle::mip(dt, 0.7), apart, coef }
                });
                let level = v.env.level;
                let coefs: [ToneCoef; 2] = std::array::from_fn(|f| {
                    let q = &p[3 * OSC + f * FILTER..][..FILTER];
                    let octaves = level * q[6] + key.vel * q[5] + (key.pitch - 60.0) / 12.0 * q[4] + to(13 + 2 * f) * 8.0;
                    ToneCoef::new(q[0] as usize, q[1] * octaves.exp2(), (q[2] + to(14 + 2 * f)).clamp(0.0, 1.0), db(q[3]), fast)
                });
                global_freq = to(22);
                let mix = (g(Q::balance) + to(11)).clamp(0.0, 1.0);
                let (a, b) = (db(g(Q::level12)) * (1.0 - mix), db(g(Q::level12)) * mix);
                let c = db(g(Q::level3)) * (1.0 + to(12)).clamp(0.0, 2.0);
                let drive = db(g(Q::shape) + to(17) * 24.0);
                let shaper = g(Q::shaper) as usize;
                let pan = (g(Q::pan) + to(19)).clamp(-1.0, 1.0);
                let loud = 0.35 * db(g(Q::gain)) * (1.0 - g(Q::vel) + g(Q::vel) * key.vel) * (1.0 + to(18)).clamp(0.0, 4.0);
                let sides = [loud * (1.0 - pan).min(1.0), loud * (1.0 + pan).min(1.0)];
                let steps = [0, 1].map(|s| (sides[s] - v.loud[s]) / (PART * 2) as f64);
                let am = g(Q::am);
                let edge = 0.3 + 0.7 * g(Q::band);
                let (into1, into2) = (g(Q::into1) as usize, g(Q::into2) as usize);
                let mut sums = [0.0; 3];
                for i in from * 2..(from + PART) * 2 {
                    let mut x = [0.0; 3];
                    // the third and the second first, because they can restart the first one
                    for o in [2, 1, 0] {
                        let q = &parts[o];
                        if q.kind == 0 {
                            continue;
                        }
                        let phase = v.phase[o];
                        x[o] = match q.kind {
                            1 => match q.wave % 4 {
                                0 => saw.read(q.mip, phase),
                                1 => {
                                    let width = 0.03 + 0.94 * q.shape;
                                    0.6 * (saw.read(q.mip, phase) - saw.read(q.mip, wrap(phase + width)))
                                }
                                2 => wave(2, phase, q.dt),
                                _ => (phase * TAU).sin(),
                            },
                            2 => {
                                let a = q.one.read(q.mip, phase);
                                a + (q.two.read(q.mip, phase) - a) * q.between
                            }
                            3 => {
                                // the sine runs through its first part faster
                                let knee = 0.5 - 0.485 * q.shape * (1.0 - q.dt * 3.0);
                                let bent = if phase < knee { phase * 0.5 / knee } else { 0.5 + (phase - knee) * 0.5 / (1.0 - knee) };
                                match q.wave % 4 {
                                    0 => -(bent * TAU).cos(),
                                    1 => -(wrap(bent * 2.0) * TAU).cos() * (1.0 - phase),
                                    2 => -(phase * (1.0 + 15.0 * q.shape) * TAU).cos() * (1.0 - phase) * 1.2,
                                    _ => -((phase + q.shape * 0.6 * (phase * TAU).sin()) * TAU).cos(),
                                }
                            }
                            4 => {
                                let ratio = (q.wave + 1) as f64 + q.shape.round() * 0.5;
                                let m = &mut v.more[o][0];
                                *m = wrap(*m + (q.dt * ratio).min(0.45));
                                let deep = q.amount * q.amount * 9.0 * (1.0 - (q.dt * ratio * 2.5).min(0.9));
                                ((phase + (*m * TAU).sin() * deep / TAU) * TAU).sin()
                            }
                            5 => {
                                let mut sum = saw.read(q.mip, phase);
                                for (m, k) in v.more[o].iter_mut().zip(q.apart) {
                                    *m = wrap(*m + q.dt * k);
                                    sum += if q.wave.is_multiple_of(2) { saw.read(q.mip, *m) } else { wave(1, *m, q.dt * k) };
                                }
                                sum * 0.32
                            }
                            _ => {
                                let n = v.noise.tick();
                                match q.wave % 4 {
                                    0 => n * 0.7,
                                    1 => {
                                        v.dark[o] += (n - v.dark[o]) * (0.004 + q.shape * q.shape * 0.9);
                                        v.dark[o] * (1.6 - q.shape) * 1.6
                                    }
                                    2 => v.bands[o].tick(n, &q.coef).1 * (0.3 + q.shape),
                                    _ => {
                                        if phase + q.dt * 4.0 * (0.1 + q.shape) >= 1.0 {
                                            v.held[o] = n;
                                        }
                                        v.held[o]
                                    }
                                }
                            }
                        };
                        let turned = phase + q.dt;
                        v.phase[o] = wrap(turned);
                        let pulls = o == 1 && on(Q::sync2) || o == 2 && on(Q::sync3);
                        if pulls && turned >= 1.0 {
                            // from where the first one was, softened by the edge
                            let start = v.phase[o] / q.dt * parts[0].dt;
                            v.phase[0] = wrap(v.phase[0] * (1.0 - edge) + start * edge);
                        }
                    }
                    if am > 0.0 {
                        x[0] *= 1.0 - am + am * x[1];
                    }
                    sums = [x[0], x[1], x[2]];
                    let pair = x[0] * a + x[1] * b + (own_l[i / 2] + own_r[i / 2]) * 0.5;
                    let third = x[2] * c;
                    let first = match into1 {
                        0 => pair + third,
                        1 => pair,
                        2 => third,
                        _ => 0.0,
                    };
                    let mut y = v.tones[0].tick(first, &coefs[0]);
                    v.env.tick(key.gate, &env);
                    if shaper > 0 {
                        let z = bent(shaper, y, drive);
                        // without the constant that some of them leave
                        v.rest[0] += (z - v.rest[0]) * 0.0006;
                        y = z - v.rest[0];
                    }
                    let y = if coefs[1].kind == 0 && into2 == 0 {
                        y
                    } else {
                        match into2 {
                            0 => v.tones[1].tick(y, &coefs[1]),
                            1 => y * (into1 < 3) as u8 as f64 + v.tones[1].tick(pair + third, &coefs[1]),
                            2 => y * (into1 < 3) as u8 as f64 + v.tones[1].tick(pair, &coefs[1]),
                            3 => y * (into1 < 3) as u8 as f64 + v.tones[1].tick(third, &coefs[1]),
                            _ => v.tones[1].tick(y + third, &coefs[1]),
                        }
                    };
                    let y = (y * 0.4).tanh() * 2.5 * v.amp.tick(key.gate, &amp);
                    for s in 0..2 {
                        v.loud[s] += steps[s];
                        fine[s][i] += y * v.loud[s];
                    }
                }
                v.heard = sums;
            }
            if from == 0 {
                last = ToneCoef::new(g(Q::global) as usize, g(Q::global_freq) * (whole * g(Q::global_env) + global_freq * 8.0).exp2(), g(Q::global_reso), 1.0, cx.sr);
            }
        }
        let mut both = self.twice.down(&fine);
        if last.kind > 0 {
            for (side, tone) in both.iter_mut().zip(&mut self.last) {
                side.iter_mut().for_each(|x| *x = tone.tick(*x, &last));
            }
        }
        if on(Q::chorus) {
            self.tail.chorus(&mut both, g(Q::chorus_rate), g(Q::chorus_mix), cx.sr);
        }
        if on(Q::delay) {
            self.tail.echo(&mut both, cx.sr / rate(g(Q::delay_time), 3.0, cx), g(Q::delay_back), g(Q::delay_mix), cx.sr);
        }
        for (i, level) in self.level.to(db(g(Q::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }
}

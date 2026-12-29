use super::circuits::*;
use super::donna::finish;
use super::voices::*;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const VOICES: usize = 12;
const OSCS: usize = 4;
const CABLES: usize = 12;
const SWITCH: &[&str] = &["off", "on"];
/// Where a sine goes when the time of its turn is bent.
const BENDS: &[&str] = &["saw", "square", "pulse", "bell", "two saws"];
const DOORS: &[&str] = &["ramp", "triangle", "half", "bell"];
const SOURCES: &[&str] = &["none", "osc 1", "osc 2", "osc 3", "osc 4", "filter 1", "filter 2", "noise", "env 1", "env 2", "env 3", "lfo 1", "lfo 2", "velocity", "key", "wheel", "pressure", "cv"];
const TARGETS: &[&str] = &[
    "phase 1", "phase 2", "phase 3", "phase 4", "pitch 1", "pitch 2", "pitch 3", "pitch 4", "bend 1", "bend 2", "bend 3", "bend 4", "splits 1", "splits 2", "splits 3", "splits 4",
    "level 1", "level 2", "level 3", "level 4", "cutoff 1", "cutoff 2", "into filter 1", "into filter 2", "all pitches", "volume",
];

crate::params! {
    o1_semi: lin("Tune", "Oscillator 1", -48.0, 48.0, 0.0, "st"),
    o1_fine: lin("Fine", "Oscillator 1", -100.0, 100.0, 0.0, "ct"),
    o1_times: whole("Times", "Oscillator 1", 1.0, 16.0, 1.0, "x"),
    o1_keyboard: choice("Keyboard", "Oscillator 1", SWITCH, 1),
    o1_bend: choice("Bends to", "Oscillator 1", BENDS, 0),
    o1_much: lin("Bend", "Oscillator 1", 0.0, 1.0, 0.6, ""),
    o1_splits: lin("Splits", "Oscillator 1", 1.0, 32.0, 1.0, "x"),
    o1_door: choice("Closes as", "Oscillator 1", DOORS, 0),
    o1_level: lin("To filter 1", "Oscillator 1", 0.0, 1.0, 0.8, ""),
    o1_other: lin("To filter 2", "Oscillator 1", 0.0, 1.0, 0.0, ""),
    o2_semi: lin("Tune", "Oscillator 2", -48.0, 48.0, 12.0, "st"),
    o2_fine: lin("Fine", "Oscillator 2", -100.0, 100.0, 0.0, "ct"),
    o2_times: whole("Times", "Oscillator 2", 1.0, 16.0, 1.0, "x"),
    o2_keyboard: choice("Keyboard", "Oscillator 2", SWITCH, 1),
    o2_bend: choice("Bends to", "Oscillator 2", BENDS, 0),
    o2_much: lin("Bend", "Oscillator 2", 0.0, 1.0, 0.0, ""),
    o2_splits: lin("Splits", "Oscillator 2", 1.0, 32.0, 1.0, "x"),
    o2_door: choice("Closes as", "Oscillator 2", DOORS, 0),
    o2_level: lin("To filter 1", "Oscillator 2", 0.0, 1.0, 0.0, ""),
    o2_other: lin("To filter 2", "Oscillator 2", 0.0, 1.0, 0.0, ""),
    o3_semi: lin("Tune", "Oscillator 3", -48.0, 48.0, 0.0, "st"),
    o3_fine: lin("Fine", "Oscillator 3", -100.0, 100.0, 6.0, "ct"),
    o3_times: whole("Times", "Oscillator 3", 1.0, 16.0, 1.0, "x"),
    o3_keyboard: choice("Keyboard", "Oscillator 3", SWITCH, 1),
    o3_bend: choice("Bends to", "Oscillator 3", BENDS, 0),
    o3_much: lin("Bend", "Oscillator 3", 0.0, 1.0, 0.4, ""),
    o3_splits: lin("Splits", "Oscillator 3", 1.0, 32.0, 1.0, "x"),
    o3_door: choice("Closes as", "Oscillator 3", DOORS, 0),
    o3_level: lin("To filter 1", "Oscillator 3", 0.0, 1.0, 0.0, ""),
    o3_other: lin("To filter 2", "Oscillator 3", 0.0, 1.0, 0.0, ""),
    o4_semi: lin("Tune", "Oscillator 4", -48.0, 48.0, 7.0, "st"),
    o4_fine: lin("Fine", "Oscillator 4", -100.0, 100.0, 0.0, "ct"),
    o4_times: whole("Times", "Oscillator 4", 1.0, 16.0, 1.0, "x"),
    o4_keyboard: choice("Keyboard", "Oscillator 4", SWITCH, 1),
    o4_bend: choice("Bends to", "Oscillator 4", BENDS, 0),
    o4_much: lin("Bend", "Oscillator 4", 0.0, 1.0, 0.0, ""),
    o4_splits: lin("Splits", "Oscillator 4", 1.0, 32.0, 1.0, "x"),
    o4_door: choice("Closes as", "Oscillator 4", DOORS, 0),
    o4_level: lin("To filter 1", "Oscillator 4", 0.0, 1.0, 0.0, ""),
    o4_other: lin("To filter 2", "Oscillator 4", 0.0, 1.0, 0.0, ""),
    f1: choice("Type", "Filter 1", SIEVES, 3),
    f1_freq: log("Cutoff", "Filter 1", 20.0, 18000.0, 3000.0, "Hz"),
    f1_reso: lin("Reso", "Filter 1", 0.0, 1.0, 0.15, ""),
    f1_drive: lin("Drive", "Filter 1", -12.0, 24.0, 0.0, "dB"),
    f1_env: lin("Env 2", "Filter 1", -8.0, 8.0, 1.5, "oct"),
    f1_key: lin("Keyboard", "Filter 1", 0.0, 1.0, 0.3, ""),
    f1_pan: lin("Pan", "Filter 1", -1.0, 1.0, 0.0, ""),
    f1_level: lin("Level", "Filter 1", 0.0, 1.0, 0.8, ""),
    f2: choice("Type", "Filter 2", SIEVES, 10),
    f2_freq: log("Cutoff", "Filter 2", 20.0, 18000.0, 200.0, "Hz"),
    f2_reso: lin("Reso", "Filter 2", 0.0, 1.0, 0.15, ""),
    f2_drive: lin("Drive", "Filter 2", -12.0, 24.0, 0.0, "dB"),
    f2_env: lin("Env 2", "Filter 2", -8.0, 8.0, 0.0, "oct"),
    f2_key: lin("Keyboard", "Filter 2", 0.0, 1.0, 0.3, ""),
    f2_pan: lin("Pan", "Filter 2", -1.0, 1.0, 0.0, ""),
    f2_level: lin("Level", "Filter 2", 0.0, 1.0, 0.8, ""),
    e1_attack: log("Attack", "Amp env", 0.001, 10.0, 0.003, "s"),
    e1_decay: log("Decay", "Amp env", 0.005, 20.0, 1.0, "s"),
    e1_sustain: lin("Sustain", "Amp env", 0.0, 1.0, 0.8, ""),
    e1_release: log("Release", "Amp env", 0.005, 20.0, 0.3, "s"),
    e2_attack: log("Attack", "Env 2", 0.001, 10.0, 0.002, "s"),
    e2_decay: log("Decay", "Env 2", 0.005, 20.0, 0.5, "s"),
    e2_sustain: lin("Sustain", "Env 2", 0.0, 1.0, 0.2, ""),
    e2_release: log("Release", "Env 2", 0.005, 20.0, 0.3, "s"),
    e3_attack: log("Attack", "Env 3", 0.001, 10.0, 0.3, "s"),
    e3_decay: log("Decay", "Env 3", 0.005, 20.0, 1.0, "s"),
    e3_sustain: lin("Sustain", "Env 3", 0.0, 1.0, 0.5, ""),
    e3_release: log("Release", "Env 3", 0.005, 20.0, 0.5, "s"),
    l1: choice("Wave", "LFO 1", SLOW, 0),
    l1_sync: choice("Sync", "LFO 1", SYNCS, 0),
    l1_rate: log("Rate", "LFO 1", 0.02, 50.0, 4.0, "Hz"),
    l2: choice("Wave", "LFO 2", SLOW, 1),
    l2_sync: choice("Sync", "LFO 2", SYNCS, 0),
    l2_rate: log("Rate", "LFO 2", 0.02, 50.0, 0.3, "Hz"),
    c1_from: choice("From", "Cable 1", SOURCES, 2),
    c1_to: choice("To", "Cable 1", TARGETS, 0),
    c1: lin("Amount", "Cable 1", -1.0, 1.0, 0.0, ""),
    c2_from: choice("From", "Cable 2", SOURCES, 0),
    c2_to: choice("To", "Cable 2", TARGETS, 0),
    c2: lin("Amount", "Cable 2", -1.0, 1.0, 0.0, ""),
    c3_from: choice("From", "Cable 3", SOURCES, 0),
    c3_to: choice("To", "Cable 3", TARGETS, 0),
    c3: lin("Amount", "Cable 3", -1.0, 1.0, 0.0, ""),
    c4_from: choice("From", "Cable 4", SOURCES, 0),
    c4_to: choice("To", "Cable 4", TARGETS, 0),
    c4: lin("Amount", "Cable 4", -1.0, 1.0, 0.0, ""),
    c5_from: choice("From", "Cable 5", SOURCES, 0),
    c5_to: choice("To", "Cable 5", TARGETS, 0),
    c5: lin("Amount", "Cable 5", -1.0, 1.0, 0.0, ""),
    c6_from: choice("From", "Cable 6", SOURCES, 0),
    c6_to: choice("To", "Cable 6", TARGETS, 0),
    c6: lin("Amount", "Cable 6", -1.0, 1.0, 0.0, ""),
    c7_from: choice("From", "Cable 7", SOURCES, 0),
    c7_to: choice("To", "Cable 7", TARGETS, 0),
    c7: lin("Amount", "Cable 7", -1.0, 1.0, 0.0, ""),
    c8_from: choice("From", "Cable 8", SOURCES, 0),
    c8_to: choice("To", "Cable 8", TARGETS, 0),
    c8: lin("Amount", "Cable 8", -1.0, 1.0, 0.0, ""),
    c9_from: choice("From", "Cable 9", SOURCES, 0),
    c9_to: choice("To", "Cable 9", TARGETS, 0),
    c9: lin("Amount", "Cable 9", -1.0, 1.0, 0.0, ""),
    c10_from: choice("From", "Cable 10", SOURCES, 0),
    c10_to: choice("To", "Cable 10", TARGETS, 0),
    c10: lin("Amount", "Cable 10", -1.0, 1.0, 0.0, ""),
    c11_from: choice("From", "Cable 11", SOURCES, 0),
    c11_to: choice("To", "Cable 11", TARGETS, 0),
    c11: lin("Amount", "Cable 11", -1.0, 1.0, 0.0, ""),
    c12_from: choice("From", "Cable 12", SOURCES, 0),
    c12_to: choice("To", "Cable 12", TARGETS, 0),
    c12: lin("Amount", "Cable 12", -1.0, 1.0, 0.0, ""),
    mode: choice("Mode", "Voices", MODES, 0),
    glide: log("Glide", "Voices", 0.001, 3.0, 0.001, "s"),
    nerves: lin("Nerves", "Voices", 0.0, 1.0, 0.1, ""),
    vel: lin("Velocity", "Voices", 0.0, 1.0, 0.6, ""),
    bend: whole("Bend", "Voices", 0.0, 24.0, 2.0, "st"),
    chorus: lin("Chorus", "Effects", 0.0, 1.0, 0.0, ""),
    echo: lin("Echo", "Effects", 0.0, 1.0, 0.0, ""),
    e_time: choice("Echo time", "Effects", SYNCS, 8),
    e_back: lin("Repeats", "Effects", 0.0, 0.9, 0.4, ""),
    hall: lin("Hall", "Effects", 0.0, 1.0, 0.1, ""),
    level: lin("Level", "Effects", -60.0, 6.0, -6.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "basil",
    title: "Basil",
    about: "A digital synth with cables, that go as fast as the sound. Each of its four oscillators is a sine whose time is bent (`bend`) until it is a saw, a square or a pulse, and then split: `splits` makes it go round that many times inside of each turn while a door closes, a resonance without a filter that can go up and down as one. Twelve cables take anything to anything: an oscillator to the phase of another is frequency modulation, to `level` a ring, to `bend` or `splits` things that have no name; a filter can go back into an oscillator. `times` multiplies the frequency, and with `keyboard` off it stays still.",
    color: [48, 96, 56],
    params: PARAMS,
    inputs: &[cv("cv"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Twice::LATE,
    plugin: None,
    build: |sr| Box::new(Basil { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), lfos: [Slow::new(13), Slow::new(14)], twice: Twice::default(), tail: Tail::new(sr), hall: Hall::new(sr), still: Default::default(), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "First leaf", group: "Keys", params: "o1_much=0.75 c1_from=osc_2 c1_to=phase_1 c1=0.25 c2_from=env_2 c2_to=bend_1 c2=0.4 e2_sustain=0.1 hall=0.2" },
    Preset { name: "Glass garden", group: "Keys", params: "o1_much=0 o2_times=7 o2_semi=0 c1_from=osc_2 c1_to=phase_1 c1=0.3 o3_semi=12 o3_level=0.4 o3_much=0 o4_semi=0 o4_times=3 c2_from=osc_4 c2_to=phase_3 c2=0.25 e1_decay=3 e1_sustain=0 e1_release=1.5 f1=off hall=0.45 echo=0.2 level=-10" },
    Preset { name: "Plucked root", group: "Keys", params: "o1_bend=pulse o1_much=0.6 o1_splits=3 c1_from=env_2 c1_to=splits_1 c1=0.4 e2_decay=0.25 e2_sustain=0 e1_decay=0.9 e1_sustain=0 f1_freq=5000 hall=0.25 echo=0.25" },
    Preset { name: "Resonance without a filter", group: "Leads", params: "o1_splits=2 o1_much=0 f1=off c1_from=env_2 c1_to=splits_1 c1=0.6 e2_attack=0.02 e2_decay=1.2 e2_sustain=0.1 c2_from=lfo_1 c2_to=all_pitches c2=0.05 mode=legato glide=0.06 echo=0.3 level=-8" },
    Preset { name: "It eats itself", group: "Leads", params: "o1_much=0.5 c1_from=filter_1 c1_to=phase_1 c1=0.35 c2_from=osc_2 c2_to=bend_1 c2=0.5 o2_semi=7 f1_freq=1800 f1_reso=0.4 f1_drive=6 mode=legato glide=0.05 hall=0.2" },
    Preset { name: "Thick stem", group: "Basses", params: "o1_semi=-12 o1_much=0.8 o2_semi=-12 o2_level=0.5 o2_bend=square o2_much=0.8 f1=ladder_24 f1_freq=300 f1_reso=0.3 f1_env=3 e2_decay=0.25 e2_sustain=0.1 mode=mono hall=0" },
    Preset { name: "Talking stem", group: "Basses", params: "o1_semi=-12 o1_splits=3 o1_door=half o1_much=0.3 c1_from=lfo_1 c1_to=splits_1 c1=0.25 l1_sync=1/8 l1=triangle f1=ladder_24 f1_freq=1400 c2_from=lfo_1 c2_to=cutoff_1 c2=0.2 mode=mono hall=0" },
    Preset { name: "Greenhouse", group: "Pads", params: "o1_much=0.4 o2_semi=0 o2_fine=8 o2_level=0.6 o2_much=0.5 c1_from=lfo_2 c1_to=bend_1 c1=0.4 c2_from=osc_3 c2_to=phase_2 c2=0.12 f1_freq=1600 e1_attack=0.8 e1_release=2 c3_from=lfo_2 c3_to=cutoff_1 c3=0.2 chorus=0.5 hall=0.6" },
    Preset { name: "Two filters breathe", group: "Pads", params: "o1_other=0.7 f1_pan=-0.7 f2=band f2_freq=900 f2_pan=0.7 f2_reso=0.4 f2_level=1 c1_from=lfo_1 c1_to=cutoff_1 c1=0.3 c2_from=lfo_1 c2_to=cutoff_2 c2=-0.35 l1_rate=0.25 o3_level=0.5 e1_attack=0.6 e1_release=1.8 hall=0.5" },
    Preset { name: "Insects in the pot", group: "Strange", params: "o1_much=0.2 c1_from=noise c1_to=phase_1 c1=0.2 c2_from=lfo_1 c2_to=splits_1 c2=0.8 l1=random l1_rate=11 c3_from=osc_4 c3_to=level_1 c3=0.7 o4_keyboard=off f1=comb f1_freq=700 f1_reso=0.7 echo=0.5 level=-10" },
    Preset { name: "Bell of iron", group: "Strange", params: "o1_much=0 o2_semi=5.4 o3_semi=17.7 c1_from=osc_2 c1_to=phase_1 c1=0.5 c2_from=osc_3 c2_to=phase_2 c2=0.4 e1_decay=5 e1_sustain=0 e1_release=3 f1=off hall=0.6 level=-8" },
];

#[derive(Clone, Copy, Default)]
struct Turn {
    phase: f64,
    /// What it gave, for the cables.
    y: f64,
}

struct Voice {
    oscs: [Turn; OSCS],
    sieves: [Sieve; 2],
    heard: [f64; 2],
    envs: [Env; 3],
    noise: Noise,
    own: f64,
    loud: f64,
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        let mut noise = Noise::new(i * 173 + 5);
        Voice { oscs: Default::default(), sieves: std::array::from_fn(|_| Sieve::new(sr * 2.0)), heard: [0.0; 2], envs: Default::default(), own: noise.tick(), noise, loud: 0.0 }
    }
}

/// An oscillator along its turn, for drawing it.
pub fn seen(values: &[f64], osc: usize, t: f64) -> f64 {
    let q = &values[P::o2_semi as usize * osc..];
    sound(q[4] as usize, t, q[5], q[6], q[7] as usize, 1.0 / 400.0)
}

struct Basil {
    keys: Keys,
    voices: Vec<Voice>,
    lfos: [Slow; 2],
    twice: Twice,
    tail: Tail,
    hall: Hall,
    still: [Still; 2],
    level: Ramp,
}

/// Bends the time of a turn. `much` never makes a part of it shorter than what
/// can be heard without folding back.
#[inline]
fn bent(kind: usize, t: f64, much: f64, dt: f64) -> f64 {
    let least = (dt * 7.0).clamp(0.02, 0.5);
    let kink = |t: f64, at: f64| if t < at { 0.5 * t / at } else { 0.5 + 0.5 * (t - at) / (1.0 - at) };
    match kind {
        0 => kink(t, 0.5 + (least - 0.5) * much),
        1 => {
            // both halves run and then wait
            let run = 0.5 + (least.min(0.5) - 0.5) * much;
            let (half, t) = if t < 0.5 { (0.0, t * 2.0) } else { (0.5, t * 2.0 - 1.0) };
            half + 0.5 * (t / run.max(0.02)).min(1.0)
        }
        2 => (t / (1.0 + (least * 1.5 - 1.0) * much).max(0.03)).min(1.0),
        3 => {
            let k = kink(t, 0.5 + (least - 0.5) * much * 0.6);
            k + much * 0.12 * sine(k * 2.0)
        }
        _ => {
            let (half, t) = if t < 0.5 { (0.0, t * 2.0) } else { (0.5, t * 2.0 - 1.0) };
            half + 0.5 * kink(t, 0.5 + (least * 2.0 - 0.5).min(0.0) * much)
        }
    }
}

/// A sine that is bent, and goes round `splits` times while a door closes.
#[inline]
fn sound(kind: usize, t: f64, much: f64, splits: f64, door: usize, dt: f64) -> f64 {
    let at = bent(kind, t, much, dt);
    let cos = |x: f64| sine(x - x.floor() + 0.25);
    if splits <= 1.001 {
        return -cos(at);
    }
    let splits = splits.min((0.42 / dt).max(1.0));
    let w = match door {
        0 => 1.0 - t,
        1 => 1.0 - (2.0 * t - 1.0).abs(),
        2 => if t < 0.5 { 1.0 } else { 2.0 - 2.0 * t },
        _ => 0.5 - 0.5 * cos(t),
    };
    // it goes from the floor, so that a door that is shut is silence
    let y = 1.0 - (1.0 - cos(at * splits)) * w;
    -cos(at) + (y + cos(at)) * (splits - 1.0).min(1.0)
}

impl Processor for Basil {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        const EACH: usize = P::o2_semi as usize;
        const FILTER: usize = P::f2 as usize - P::f1 as usize;
        let fast = cx.sr * 2.0;
        let (voices, mode) = mode(g(P::mode), VOICES);
        let bend = inputs.cv(1) + cx.bend * g(P::bend) / 2.0;
        let slow = [
            self.lfos[0].follow(g(P::l1) as usize, g(P::l1_sync), g(P::l1_rate), cx),
            self.lfos[1].follow(g(P::l2) as usize, g(P::l2_sync), g(P::l2_rate), cx),
        ];
        // only those that are plugged in at both ends
        let mut cables = [(0usize, 0usize, 0.0f64); CABLES];
        let mut plugged = 0;
        for k in 0..CABLES {
            let q = &p[P::c1_from as usize + 3 * k..];
            if q[0] > 0.0 && q[2] != 0.0 {
                cables[plugged] = (q[0] as usize, q[1] as usize, q[2]);
                plugged += 1;
            }
        }
        let cables = &cables[..plugged];
        let used: [bool; OSCS] = std::array::from_fn(|n| p[EACH * n + 8] > 0.0 || p[EACH * n + 9] > 0.0 || cables.iter().any(|c| c.0 == n + 1 || c.1 == 16 + n));
        let needs_noise = cables.iter().any(|c| c.0 == 7);
        let envs = [EnvCoef::new(0, &p[P::e1_attack as usize..], 1.0, fast), EnvCoef::new(0, &p[P::e2_attack as usize..], 1.0, fast), EnvCoef::new(0, &p[P::e3_attack as usize..], 1.0, fast)];
        let pans = [0, 1].map(|k| pan(p[P::f1_pan as usize + FILTER * k]).map(|x| x * p[P::f1_level as usize + FILTER * k]));
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let all = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], voices, mode, |i| all[i].envs[0].level) {
                    let v = &mut all[i];
                    if v.envs[0].level < 1e-4 {
                        (v.oscs, v.heard, v.loud) = (Default::default(), [0.0; 2], 0.0);
                        v.sieves.iter_mut().for_each(Sieve::clear);
                    }
                    v.envs.iter_mut().for_each(Env::trigger);
                }
                next += 1;
            }
            self.keys.slide(g(P::glide), cx.sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if !key.gate && v.envs[0].level < 1e-5 {
                    continue;
                }
                let mut from_ = [0.0; 18];
                (from_[11], from_[12], from_[13], from_[14], from_[15], from_[16], from_[17]) = (slow[0], slow[1], key.vel, (key.pitch - 60.0) / 36.0, cx.wheel, cx.pressure, inputs.cv(0));
                let base = key.pitch + bend + v.own * g(P::nerves) * 0.12;
                let dt: [f64; OSCS] = std::array::from_fn(|n| {
                    let q = &p[EACH * n..];
                    (hertz(if q[3] > 0.5 { base } else { 60.0 } + q[0] + q[1] / 100.0) * q[2] / fast).min(0.3)
                });
                // the filters only listen to the cables every few samples
                let filter = |v: &Voice, k: usize, more: f64| {
                    let q = &p[P::f1 as usize + FILTER * k..];
                    let octaves = v.envs[1].level * q[4] + (key.pitch - 60.0) / 12.0 * q[5] + more * 6.0;
                    SieveCoef::new(q[0] as usize, q[1] * octaves.exp2(), q[2], db(q[3]), fast)
                };
                let mut coefs = [filter(v, 0, 0.0), filter(v, 1, 0.0)];
                let loud = 0.3 * (1.0 - g(P::vel) + g(P::vel) * key.vel);
                let step = (loud - v.loud) / (PART * 2) as f64;
                for i in from * 2..(from + PART) * 2 {
                    for k in 0..OSCS {
                        from_[1 + k] = v.oscs[k].y;
                    }
                    (from_[5], from_[6]) = (v.heard[0], v.heard[1]);
                    for k in 0..3 {
                        from_[8 + k] = v.envs[k].tick(key.gate, &envs[k]);
                    }
                    if needs_noise {
                        from_[7] = v.noise.tick();
                    }
                    let mut to = [0.0; 26];
                    for (a, b, k) in cables {
                        to[*b] += from_[*a] * k;
                    }
                    if i % 4 == 0 {
                        coefs = [filter(v, 0, to[20]), filter(v, 1, to[21])];
                    }
                    let all = to[24] * to[24].abs() * 24.0;
                    let mut into = [to[22], to[23]];
                    for n in 0..OSCS {
                        if !used[n] {
                            continue;
                        }
                        let q = &p[EACH * n..];
                        let o = &mut v.oscs[n];
                        let moved = to[4 + n] * to[4 + n].abs() * 36.0 + all;
                        let dt = if moved != 0.0 { (dt[n] * (moved / 12.0).exp2()).min(0.4) } else { dt[n] };
                        o.phase += dt;
                        o.phase -= o.phase as i64 as f64;
                        // four turns at the top: far enough to lose the note
                        let t = o.phase + to[n] * to[n].abs().min(1.0) * 4.0;
                        let t = t - t.floor();
                        let y = sound(q[4] as usize, t, (q[5] + to[8 + n]).clamp(0.0, 1.0), (q[6] + to[12 + n] * 16.0).max(1.0), q[7] as usize, dt);
                        // with a cable in its level, that is a product
                        o.y = y * (1.0 + to[16 + n] * 2.0).clamp(-3.0, 3.0);
                        into[0] += o.y * q[8];
                        into[1] += o.y * q[9];
                    }
                    v.loud += step;
                    let level = v.envs[0].level * v.loud * (1.0 + to[25]).clamp(0.0, 2.0);
                    for k in 0..2 {
                        let y = v.sieves[k].tick(into[k].clamp(-6.0, 6.0), &coefs[k]);
                        v.heard[k] = y;
                        fine[0][i] += y * pans[k][0] * level;
                        fine[1][i] += y * pans[k][1] * level;
                    }
                }
            }
        }
        let mut both = self.twice.down(&fine);
        // doors and bends do not stand in the middle
        for (side, still) in both.iter_mut().zip(&mut self.still) {
            side.iter_mut().for_each(|x| *x = still.tick(*x, 0.9993));
        }
        finish(&mut both, &mut self.tail, &mut self.hall, cx, [g(P::chorus), 0.6, g(P::echo), g(P::e_time), g(P::e_back), g(P::hall)]);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }
}

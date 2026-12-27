use super::modular::JOURNEYS;
use super::voices::*;
use super::waves::{Cycle, WAVES, wrap};
use crate::catalog::{Param, Place, Preset, Scale, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const VOICES: usize = 20;
const SWITCH: &[&str] = &["off", "on"];

macro_rules! layer {
    ($k:literal, $osc:literal, $filter:literal, $amp:literal, $moves:literal) => {
        [
            choice("Wave 1", $osc, &["saw-pulse", "pulse", "triangle", "sine", "digital", "band noise"], 0).key(concat!($k, "_wave1")),
            whole("Pitch 1", $osc, -24.0, 24.0, 0.0, "st").key(concat!($k, "_pitch1")),
            lin("Fine 1", $osc, -50.0, 50.0, 0.0, "ct").key(concat!($k, "_fine1")),
            lin("Shape 1", $osc, 0.0, 1.0, 0.0, "").key(concat!($k, "_shape1")),
            lin("Pitch mod 1", $osc, -1.0, 1.0, 0.0, "").key(concat!($k, "_pmod1")),
            lin("Shape mod 1", $osc, -1.0, 1.0, 0.0, "").key(concat!($k, "_smod1")),
            choice("Wave 2", $osc, &["saw-pulse", "pulse", "triangle", "sine", "digital", "chaos"], 0).key(concat!($k, "_wave2")),
            whole("Pitch 2", $osc, -24.0, 24.0, 0.0, "st").key(concat!($k, "_pitch2")),
            lin("Fine 2", $osc, -50.0, 50.0, 7.0, "ct").key(concat!($k, "_fine2")),
            lin("Shape 2", $osc, 0.0, 1.0, 0.0, "").key(concat!($k, "_shape2")),
            lin("Pitch mod 2", $osc, -1.0, 1.0, 0.0, "").key(concat!($k, "_pmod2")),
            lin("Shape mod 2", $osc, -1.0, 1.0, 0.0, "").key(concat!($k, "_smod2")),
            lin("FM", $osc, 0.0, 1.0, 0.0, "").key(concat!($k, "_fm")),
            lin("FM mod", $osc, -1.0, 1.0, 0.0, "").key(concat!($k, "_fmmod")),
            choice("Sync", $osc, SWITCH, 0).key(concat!($k, "_sync")),
            lin("1-Mix-2", $osc, 0.0, 1.0, 0.5, "").key(concat!($k, "_mix")),
            lin("Noise", $osc, 0.0, 1.0, 0.0, "").key(concat!($k, "_noise")),
            lin("Drive", $filter, 0.0, 24.0, 0.0, "dB").key(concat!($k, "_drive")),
            lin("Type", $filter, 0.0, 4.0, 0.0, "").key(concat!($k, "_type")),
            log("Freq", $filter, 20.0, 18000.0, 2500.0, "Hz").key(concat!($k, "_freq")),
            lin("Reso", $filter, 0.0, 1.0, 0.15, "").key(concat!($k, "_reso")),
            lin("Env", $filter, -8.0, 8.0, 1.5, "oct").key(concat!($k, "_env")),
            lin("Vel", $filter, 0.0, 1.0, 0.3, "").key(concat!($k, "_vel")),
            lin("Key", $filter, 0.0, 1.0, 0.3, "").key(concat!($k, "_kbd")),
            lin("Freq mod", $filter, -1.0, 1.0, 0.0, "").key(concat!($k, "_fmod")),
            log("Attack", $filter, 0.001, 10.0, 0.002, "s").key(concat!($k, "_f_attack")),
            log("Decay", $filter, 0.005, 20.0, 0.6, "s").key(concat!($k, "_f_decay")),
            lin("Sustain", $filter, 0.0, 1.0, 0.3, "").key(concat!($k, "_f_sustain")),
            log("Release", $filter, 0.005, 20.0, 0.4, "s").key(concat!($k, "_f_release")),
            lin("Gain", $amp, -60.0, 6.0, 0.0, "dB").key(concat!($k, "_gain")),
            lin("Vel", $amp, 0.0, 1.0, 0.5, "").key(concat!($k, "_a_vel")),
            lin("Spread", $amp, 0.0, 1.0, 0.4, "").key(concat!($k, "_spread")),
            log("Attack", $amp, 0.001, 10.0, 0.002, "s").key(concat!($k, "_a_attack")),
            log("Decay", $amp, 0.005, 20.0, 1.0, "s").key(concat!($k, "_a_decay")),
            lin("Sustain", $amp, 0.0, 1.0, 0.8, "").key(concat!($k, "_a_sustain")),
            log("Release", $amp, 0.005, 20.0, 0.3, "s").key(concat!($k, "_a_release")),
            choice("LFO", $moves, SLOW, 0).key(concat!($k, "_lfo")),
            log("LFO rate", $moves, 0.05, 50.0, 4.0, "Hz").key(concat!($k, "_rate")),
            log("LFO delay", $moves, 0.001, 5.0, 0.001, "s").key(concat!($k, "_late")),
            log("Env attack", $moves, 0.001, 10.0, 0.001, "s").key(concat!($k, "_m_attack")),
            log("Env release", $moves, 0.005, 20.0, 0.4, "s").key(concat!($k, "_m_release")),
            lin("Env vel", $moves, 0.0, 1.0, 0.0, "").key(concat!($k, "_m_vel")),
            lin("Wheel to FM", $moves, 0.0, 1.0, 0.0, "").key(concat!($k, "_w_fm")),
            lin("Wheel to freq", $moves, -1.0, 1.0, 0.0, "").key(concat!($k, "_w_freq")),
            lin("Wheel to LFO", $moves, 0.0, 1.0, 0.0, "").key(concat!($k, "_w_lfo")),
        ]
    };
}

/// What there is in a layer, in the same order.
#[allow(dead_code, non_camel_case_types)]
#[derive(Clone, Copy)]
enum L {
    wave1, pitch1, fine1, shape1, pmod1, smod1, wave2, pitch2, fine2, shape2, pmod2, smod2, fm, fmmod, sync, mix, noise,
    drive, kind, freq, reso, env, vel, kbd, fmod, f_attack, f_decay, f_sustain, f_release,
    gain, a_vel, spread, a_attack, a_decay, a_sustain, a_release,
    lfo, rate, late, m_attack, m_release, m_vel, w_fm, w_freq, w_lfo, count,
}
const LAYER: usize = L::count as usize;

#[allow(non_camel_case_types)]
#[derive(Clone, Copy)]
enum Q {
    mode, by, morph, glfo, glfo_sync, glfo_rate, g_pitch, g_freq, age, chorus, chorus_rate, echo, echo_time, echo_back, voices, keys, glide, range, wheel, level, count,
}

const REST: [Param; Q::count as usize] = [
    choice("Mode", "Layers", &["A", "B", "mix", "morph"], 0).key("mode"),
    choice("Moved by", "Layers", &["fader", "wheel", "velocity", "global LFO"], 0).key("by"),
    lin("A to B", "Layers", 0.0, 1.0, 0.5, "").key("morph"),
    choice("Wave", "Global LFO", SLOW, 1).key("glfo"),
    choice("Sync", "Global LFO", SYNCS, 0).key("glfo_sync"),
    log("Rate", "Global LFO", 0.02, 50.0, 0.5, "Hz").key("glfo_rate"),
    lin("Pitch", "Global LFO", 0.0, 1.0, 0.0, "").key("g_pitch"),
    lin("Freq", "Global LFO", 0.0, 4.0, 0.0, "oct").key("g_freq"),
    lin("Age", "Output", 0.0, 1.0, 0.2, "").key("age"),
    lin("Chorus", "Output", 0.0, 1.0, 0.0, "").key("chorus"),
    log("Chorus rate", "Output", 0.05, 8.0, 0.6, "Hz").key("chorus_rate"),
    lin("Echo", "Output", 0.0, 1.0, 0.0, "").key("echo"),
    choice("Echo time", "Output", SYNCS, 8).key("echo_time"),
    lin("Feedback", "Output", 0.0, 0.95, 0.4, "").key("echo_back"),
    whole("Voices", "Play", 1.0, VOICES as f32, 10.0, "").key("voices"),
    choice("Keys", "Play", MODES, 0).key("keys"),
    log("Glide", "Play", 0.001, 2.0, 0.001, "s").key("glide"),
    whole("Bend", "Play", 0.0, 24.0, 2.0, "st").key("range"),
    lin("Wheel", "Play", 0.0, 1.0, 0.0, "").key("wheel"),
    lin("Level", "Play", -60.0, 6.0, -6.0, "dB").key("level"),
];

static PARAMS: &[Param] = &{
    let a = layer!("a", "A oscillators", "A filter", "A amp", "A movement");
    let b = layer!("b", "B oscillators", "B filter", "B amp", "B movement");
    let mut all = [REST[0]; 2 * LAYER + REST.len()];
    let mut i = 0;
    while i < LAYER {
        (all[i], all[LAYER + i]) = (a[i], b[i]);
        i += 1;
    }
    i = 0;
    while i < REST.len() {
        all[2 * LAYER + i] = REST[i];
        i += 1;
    }
    all
};

const PRESETS: &[Preset] = &[
    Preset { name: "Two brasses", group: "Pads", params: "mode=mix a_freq=700 a_env=3 a_f_attack=0.06 a_f_decay=0.9 a_f_sustain=0.4 b_freq=1200 b_env=2 b_f_attack=0.25 b_a_attack=0.2 b_pitch1=12 b_gain=-6 chorus=0.4" },
    Preset { name: "Slow morph", group: "Pads", params: "mode=morph by=global_LFO glfo_rate=0.09 a_wave1=digital a_shape1=0.2 a_freq=900 a_a_attack=0.8 a_a_release=2 b_wave1=triangle b_wave2=digital b_shape2=0.9 b_pitch2=12 b_type=2 b_freq=2400 b_reso=0.4 b_a_attack=0.4 b_a_release=2.5 chorus=0.5 echo=0.2 level=0" },
    Preset { name: "Night strings", group: "Pads", params: "mode=mix a_a_attack=0.5 a_a_release=1.4 a_freq=2200 a_env=0.5 a_fine1=-8 b_a_attack=0.9 b_a_release=2 b_pitch1=12 b_pitch2=12 b_freq=3500 b_type=2.6 b_env=0 b_gain=-4 chorus=0.6 age=0.5" },
    Preset { name: "Soft to hard", group: "Keys", params: "mode=morph by=velocity a_wave1=sine a_wave2=triangle a_freq=900 a_a_decay=1.8 a_a_sustain=0 b_wave1=pulse b_wave2=sine b_fm=0.4 b_freq=5000 b_env=2 b_a_decay=1.2 b_a_sustain=0 a_a_vel=0.4 b_a_vel=0.4" },
    Preset { name: "Digital keys", group: "Keys", params: "a_wave1=digital a_shape1=0.7 a_wave2=sine a_pitch2=12 a_smod1=0.5 a_m_release=0.6 a_freq=5000 a_env=1 a_a_decay=2 a_a_sustain=0 a_a_release=0.5 echo=0.15 voices=16" },
    Preset { name: "Wheel sync", group: "Leads", params: "mode=morph by=wheel a_sync=on a_pitch1=5 a_mix=0.15 a_pmod1=0.4 a_m_release=0.5 a_freq=4000 b_sync=on b_pitch1=19 b_mix=0.1 b_pmod1=0.7 b_m_release=1.2 b_freq=9000 keys=legato glide=0.05 echo=0.2 age=0.1" },
    Preset { name: "Glide lead", group: "Leads", params: "a_wave1=pulse a_shape1=0.4 a_smod1=-0.2 a_rate=0.7 a_freq=1500 a_env=2 a_drive=8 keys=mono glide=0.09 echo=0.25 chorus=0.2 level=-9" },
    Preset { name: "Two floors", group: "Basses", params: "mode=mix a_wave1=triangle a_wave2=sine a_pitch1=-12 a_pitch2=-12 a_freq=400 a_env=0 b_freq=350 b_env=3.5 b_f_decay=0.25 b_f_sustain=0.1 b_reso=0.4 b_drive=9 b_gain=-3 keys=legato glide=0.03 a_spread=0 b_spread=0" },
    Preset { name: "Chaos machine", group: "Effects", params: "a_wave2=chaos a_shape2=0.6 a_wave1=band_noise a_shape1=0.4 a_fm=0.5 a_type=2 a_freq=1300 a_reso=0.6 a_fmod=-0.5 a_lfo=random a_rate=9 a_a_release=1.5 echo=0.4 level=0" },
];

pub static SPEC: Spec = Spec {
    kind: "layers",
    title: "Dual Layer Synth",
    about: "Two complete synthesizers in one, A and B, with the same parameters (`a_…` and `b_…`). `mode` chooses one, both (`mix`) or a sound between them (`morph`), where every parameter goes from its value in A to its value in B; `by` says who moves that: the fader `morph`, the wheel, the velocity or the global LFO. The filter `type` is continuous: 0 lowpass 24 dB, 1 lowpass 12, 2 bandpass, 3 highpass 12, 4 highpass 24. The parameters that end in `mod` take the LFO of the layer with less than 0 and its attack-release envelope with more. `sync` makes oscillator 2 restart oscillator 1. `age` lets each voice go a little its own way.",
    color: [56, 74, 104],
    params: PARAMS,
    inputs: &[cv("freq_cv"), cv("pitch_cv"), cv("morph_cv"), notes("notes")],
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
        Box::new(Layers { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| [Voice::new(i as u32), Voice::new(i as u32 + 40)]).collect(), slow: Slow::new(77), twice: Twice::default(), tail: Tail::new(sr), level: Ramp::default() })
    },
};

struct Voice {
    phase: [f64; 2],
    amp: Adsr,
    env: Adsr,
    slow: Slow,
    noise: Noise,
    band: Svf,
    filter: [Svf; 2],
    /// Between 0 and 1: where the envelope that moves things is.
    move_at: f64,
    moves: f64,
    time: f64,
    chaos: f64,
    /// How this voice has got old, and where it wanders.
    old: [f64; 2],
    walk: f64,
    loud: [f64; 2],
}

impl Voice {
    fn new(seed: u32) -> Self {
        let mut noise = Noise::new(seed * 31 + 5);
        noise.tick();
        let old = [noise.tick(), noise.tick()];
        Voice { phase: [0.0; 2], amp: Adsr::default(), env: Adsr::default(), slow: Slow::new(seed + 11), noise, band: Svf::default(), filter: Default::default(), move_at: 1.0, moves: 0.0, time: 0.0, chaos: 0.37, old, walk: 0.0, loud: [0.0; 2] }
    }

    fn start(&mut self) {
        if self.amp.level < 1e-4 {
            (self.phase, self.filter, self.band, self.loud) = ([0.0; 2], Default::default(), Svf::default(), [0.0; 2]);
        }
        (self.time, self.move_at, self.slow.phase) = (0.0, 0.0, 0.0);
        self.amp.trigger();
        self.env.trigger();
    }
}

struct Layers {
    keys: Keys,
    voices: Vec<[Voice; 2]>,
    slow: Slow,
    twice: Twice,
    tail: Tail,
    level: Ramp,
}

/// An oscillator, ready for a part of the block.
struct Osc<'a> {
    wave: usize,
    dt: f64,
    shape: f64,
    mip: usize,
    pair: [&'a Cycle; 2],
    between: f64,
}

impl Osc<'_> {
    fn new(wave: usize, pitch: f64, shape: f64, fast: f64) -> Self {
        let dt = (hertz(pitch) / fast).min(0.24);
        let shape = shape.clamp(0.0, 1.0);
        let at = shape * 7.999;
        // of the journeys, the one that changes the most from one end to the other
        let first = 11 * 9 + at as usize;
        Osc { wave, dt, shape, mip: Cycle::mip(dt, 0.7), pair: [&JOURNEYS[first], &JOURNEYS[first + 1]], between: at.fract() }
    }

    fn read(&self, phase: f64) -> f64 {
        let k = self.shape;
        match self.wave {
            0 => WAVES[0].read(self.mip, phase) * (1.0 - k) + WAVES[1].read(self.mip, phase) * k,
            1 => {
                let width = 0.05 + 0.9 * k;
                0.6 * (WAVES[0].read(self.mip, phase) - WAVES[0].read(self.mip, wrap(phase + width)))
            }
            2 => {
                // first come the even ones, then the odd ones go
                let one = WAVES[2].read(self.mip, phase);
                let two = WAVES[2].read((self.mip + 1).min(7), wrap(phase * 2.0));
                one * (2.0 - 2.0 * k).min(1.0) + two * (2.0 * k).min(1.0) * 0.8
            }
            3 => {
                // one harmonic after another, up to the eighth
                let at = k * 7.0;
                let n = at.floor() + 1.0;
                let sine = |n: f64| if n * self.dt < 0.4 { (phase * n * TAU).sin() } else { 0.0 };
                sine(n) * (1.0 - at.fract()) + sine(n + 1.0) * at.fract()
            }
            _ => {
                let a = self.pair[0].read(self.mip, phase);
                a + (self.pair[1].read(self.mip, phase) - a) * self.between
            }
        }
    }
}

impl Processor for Layers {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: Q| p[2 * LAYER + i as usize];
        let fast = cx.sr * 2.0;
        let part = PART as f64 / cx.sr;
        let wheel = (g(Q::wheel) + cx.wheel).min(1.0);
        let global = self.slow.follow(g(Q::glfo) as usize, g(Q::glfo_sync), g(Q::glfo_rate), cx);
        let mode = g(Q::mode) as usize;
        let (most, keys) = super::voices::mode(g(Q::keys), g(Q::voices) as usize);
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let voices = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], most, keys, |i| voices[i][0].amp.level.max(voices[i][1].amp.level)) {
                    voices[i].iter_mut().for_each(Voice::start);
                }
                next += 1;
            }
            self.keys.slide(g(Q::glide), cx.sr);
            for (n, (key, pair)) in self.keys.keys.iter().zip(&mut self.voices).enumerate() {
                let mix = match g(Q::by) as usize {
                    0 => g(Q::morph),
                    1 => wheel,
                    2 => key.vel,
                    _ => 0.5 + 0.5 * global,
                };
                let mix = (mix + inputs.cv(2)).clamp(0.0, 1.0);
                for (side, v) in pair.iter_mut().enumerate() {
                    if side == 1 && mode != 2 {
                        v.amp.level = 0.0;
                        continue;
                    }
                    if !key.gate && v.amp.level < 1e-5 {
                        continue;
                    }
                    let own: [f64; LAYER] = std::array::from_fn(|i| {
                        let (a, b) = (p[i], p[LAYER + i]);
                        match mode {
                            0 => a,
                            1 => b,
                            2 => if side == 0 { a } else { b },
                            _ if a == b => a,
                            _ => match PARAMS[i].scale {
                                Scale::Log => a * (b / a).powf(mix),
                                Scale::Choice(_) => if mix < 0.5 { a } else { b },
                                Scale::Whole => (a + (b - a) * mix).round(),
                                Scale::Linear => a + (b - a) * mix,
                            },
                        }
                    });
                    let q = |i: L| own[i as usize];
                    v.time += part;
                    let late = ((v.time - q(L::late)) / (q(L::late) * 0.5).max(0.005)).clamp(0.0, 1.0);
                    let lfo = v.slow.tick(q(L::lfo) as usize, q(L::rate) * part) * late * (1.0 - q(L::w_lfo) * (1.0 - wheel));
                    // up, and down again, also when the key is still there
                    if v.move_at < 1.0 && key.gate {
                        v.move_at += part / q(L::m_attack);
                        v.moves = v.move_at.min(1.0);
                    } else {
                        v.move_at = 1.0;
                        v.moves *= (-4.0 * part / q(L::m_release)).exp();
                    }
                    let env = v.moves * (1.0 - q(L::m_vel) * (1.0 - key.vel));
                    let moved = |k: f64| if k < 0.0 { -k * lfo } else { k * env };
                    // the walk of an old oscillator: it always comes back
                    v.walk += v.noise.tick() * 0.02 - v.walk * 0.002;
                    let age = g(Q::age) * g(Q::age);
                    let bend = key.pitch + cx.bend * g(Q::range) / 2.0 + inputs.cv(1) + global * g(Q::g_pitch).powi(3) * 12.0 + age * (v.old[0] * 0.3 + v.walk * 0.5);
                    let pitched = |k: f64| { let m = moved(k); m * m.abs() * 48.0 };
                    let one = Osc::new(q(L::wave1) as usize, bend + q(L::pitch1) + q(L::fine1) / 100.0 + pitched(q(L::pmod1)), q(L::shape1) + moved(q(L::smod1)), fast);
                    let two = Osc::new(q(L::wave2) as usize, bend + age * v.old[1] * 0.2 + q(L::pitch2) + q(L::fine2) / 100.0 + pitched(q(L::pmod2)), q(L::shape2) + moved(q(L::smod2)), fast);
                    let fm = (q(L::fm) + moved(q(L::fmmod)) + q(L::w_fm) * wheel).clamp(0.0, 1.0);
                    let fm = fm * fm * 6.0 / TAU * (1.0 - (two.dt * 4.0).min(0.9));
                    let band = SvfCoef::new((one.dt * fast).min(16000.0), 60.0 * 0.01f64.powf(one.shape) + 0.5, fast);
                    let sync = q(L::sync) > 0.5;
                    let octaves = v.env.level * q(L::env) * (1.0 - q(L::vel) * (1.0 - key.vel)) + (key.pitch - 60.0) / 12.0 * q(L::kbd) + moved(q(L::fmod)) * 5.0 + q(L::w_freq) * wheel * 6.0 + global * g(Q::g_freq) + inputs.cv(0) * 4.0 + age * v.old[1] * 0.4;
                    let freq = (q(L::freq) * octaves.exp2()).clamp(20.0, 19000.0);
                    let reso = 0.6 * 25f64.powf(q(L::reso));
                    // of the two filters in a row, the resonance is of the second one
                    let coefs = [SvfCoef::new(freq, 0.6, fast), SvfCoef::new(freq, reso, fast)];
                    let kind = q(L::kind);
                    let weight = |at: f64| (1.0 - (kind - at).abs()).max(0.0);
                    let weights: [f64; 5] = std::array::from_fn(|i| weight(i as f64));
                    let amp = adsr(&own[L::a_attack as usize..], fast);
                    let filter_env = adsr(&own[L::f_attack as usize..], fast);
                    let drive = db(q(L::drive));
                    let layer = match mode { 2 => (if side == 0 { 1.0 - mix } else { mix } * 2.0).min(1.0), _ => 1.0 };
                    let loud = 0.42 * db(q(L::gain)) * (1.0 - q(L::a_vel) * (1.0 - key.vel)) * layer;
                    // B goes to the other side
                    let pan = q(L::spread) * 0.8 * if (n + side) % 2 == 0 { 1.0 } else { -1.0 };
                    let sides = [loud * (1.0 - pan).min(1.0), loud * (1.0 + pan).min(1.0)];
                    let steps = [0, 1].map(|s| (sides[s] - v.loud[s]) / (PART * 2) as f64);
                    let gains = [((1.0 - q(L::mix)) * 2.0).min(1.0), (q(L::mix) * 2.0).min(1.0)];
                    for i in from * 2..(from + PART) * 2 {
                        let b = if two.wave == 5 {
                            // the logistic map, once per turn of the oscillator
                            if v.phase[1] + two.dt >= 1.0 {
                                v.chaos = ((3.57 + 0.43 * two.shape) * v.chaos * (1.0 - v.chaos)).clamp(0.01, 0.99);
                            }
                            (v.phase[1] * TAU).sin() * v.chaos * 1.3
                        } else {
                            two.read(v.phase[1])
                        };
                        let a = if one.wave == 5 { v.band.tick(v.noise.tick(), &band).1 * (0.35 + one.shape * 0.5) } else { one.read(wrap(v.phase[0] + b * fm)) };
                        v.phase[0] = wrap(v.phase[0] + one.dt);
                        let turned = v.phase[1] + two.dt;
                        v.phase[1] = wrap(turned);
                        if sync && turned >= 1.0 {
                            v.phase[0] = wrap(v.phase[1] / two.dt * one.dt);
                        }
                        let x = a * gains[0] + b * gains[1] + v.noise.tick() * q(L::noise) * 0.6;
                        let x = (x * drive * 0.6).tanh();
                        v.env.tick(key.gate, &filter_env);
                        let (low, _, high) = v.filter[0].tick(x, &coefs[0]);
                        // what goes to the second one depends on which slopes are wanted
                        let into = low * weights[0] + high * weights[4] + x * (weights[1] + weights[2] + weights[3]);
                        let (low, mid, high) = v.filter[1].tick(into, &coefs[1]);
                        let y = low * (weights[0] + weights[1]) + mid * weights[2] + high * (weights[3] + weights[4]);
                        let y = (y * 0.7).tanh() * v.amp.tick(key.gate, &amp);
                        for s in 0..2 {
                            v.loud[s] += steps[s];
                            fine[s][i] += y * v.loud[s];
                        }
                    }
                }
            }
        }
        let mut both = self.twice.down(&fine);
        if g(Q::chorus) > 0.0 {
            self.tail.chorus(&mut both, g(Q::chorus_rate), g(Q::chorus), cx.sr);
        }
        if g(Q::echo) > 0.0 {
            self.tail.echo(&mut both, cx.sr / rate(g(Q::echo_time), 3.0, cx), g(Q::echo_back), g(Q::echo), cx.sr);
        }
        for (i, level) in self.level.to(db(g(Q::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }
}

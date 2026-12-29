use super::circuits::*;
use super::donna::finish;
use super::voices::*;
use super::waves::{Cycle, NAMES, WAVES, wrap};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const VOICES: usize = 12;
const WAYS: &[&str] = &["classic", "forced", "moved", "multiplied", "steps", "breath"];
const SOURCES: &[&str] = &["none", "env 2", "env 3", "lfo 1", "lfo 2", "velocity", "key", "random", "wheel", "pressure", "cv"];
const TARGETS: &[&str] = &["pitch", "a and b: shape", "a: shape", "b: shape", "c: shape", "d: shape", "a: level", "b: level", "c: level", "d: level", "detune", "wide", "cutoff 1", "cutoff 2", "reso", "balance", "level", "a: pitch", "b: pitch"];

crate::params! {
    a_way: choice("Way", "Oscillator A", WAYS, 0),
    a_wave: choice("Wave", "Oscillator A", NAMES, 0),
    a_oct: whole("Octave", "Oscillator A", -3.0, 3.0, 0.0, ""),
    a_semi: lin("Tune", "Oscillator A", -12.0, 12.0, 0.0, "st"),
    a_x: lin("Shape", "Oscillator A", 0.0, 1.0, 0.0, ""),
    a_y: lin("Colour", "Oscillator A", 0.0, 1.0, 0.3, ""),
    a_many: whole("Voices", "Oscillator A", 1.0, 9.0, 7.0, ""),
    a_detune: lin("Detune", "Oscillator A", 0.0, 1.0, 0.3, ""),
    a_wide: lin("Wide", "Oscillator A", 0.0, 1.0, 0.8, ""),
    a_level: lin("Level", "Oscillator A", 0.0, 1.0, 0.8, ""),
    b_way: choice("Way", "Oscillator B", WAYS, 0),
    b_wave: choice("Wave", "Oscillator B", NAMES, 0),
    b_oct: whole("Octave", "Oscillator B", -3.0, 3.0, 1.0, ""),
    b_semi: lin("Tune", "Oscillator B", -12.0, 12.0, 0.0, "st"),
    b_x: lin("Shape", "Oscillator B", 0.0, 1.0, 0.0, ""),
    b_y: lin("Colour", "Oscillator B", 0.0, 1.0, 0.3, ""),
    b_many: whole("Voices", "Oscillator B", 1.0, 9.0, 5.0, ""),
    b_detune: lin("Detune", "Oscillator B", 0.0, 1.0, 0.3, ""),
    b_wide: lin("Wide", "Oscillator B", 0.0, 1.0, 1.0, ""),
    b_level: lin("Level", "Oscillator B", 0.0, 1.0, 0.0, ""),
    c_way: choice("Way", "Oscillator C", WAYS, 0),
    c_wave: choice("Wave", "Oscillator C", NAMES, 1),
    c_oct: whole("Octave", "Oscillator C", -3.0, 3.0, -1.0, ""),
    c_semi: lin("Tune", "Oscillator C", -12.0, 12.0, 0.0, "st"),
    c_x: lin("Shape", "Oscillator C", 0.0, 1.0, 0.0, ""),
    c_y: lin("Colour", "Oscillator C", 0.0, 1.0, 0.3, ""),
    c_many: whole("Voices", "Oscillator C", 1.0, 9.0, 1.0, ""),
    c_detune: lin("Detune", "Oscillator C", 0.0, 1.0, 0.2, ""),
    c_wide: lin("Wide", "Oscillator C", 0.0, 1.0, 0.0, ""),
    c_level: lin("Level", "Oscillator C", 0.0, 1.0, 0.0, ""),
    d_way: choice("Way", "Oscillator D", WAYS, 5),
    d_wave: choice("Wave", "Oscillator D", NAMES, 3),
    d_oct: whole("Octave", "Oscillator D", -3.0, 3.0, 0.0, ""),
    d_semi: lin("Tune", "Oscillator D", -12.0, 12.0, 0.0, "st"),
    d_x: lin("Shape", "Oscillator D", 0.0, 1.0, 0.5, ""),
    d_y: lin("Colour", "Oscillator D", 0.0, 1.0, 0.5, ""),
    d_many: whole("Voices", "Oscillator D", 1.0, 9.0, 1.0, ""),
    d_detune: lin("Detune", "Oscillator D", 0.0, 1.0, 0.2, ""),
    d_wide: lin("Wide", "Oscillator D", 0.0, 1.0, 0.5, ""),
    d_level: lin("Level", "Oscillator D", 0.0, 1.0, 0.0, ""),
    filter: choice("Type", "Filter 1", SIEVES, 8),
    cutoff: log("Cutoff", "Filter 1", 20.0, 20000.0, 9000.0, "Hz"),
    reso: lin("Reso", "Filter 1", 0.0, 1.0, 0.1, ""),
    env: lin("Env 2", "Filter 1", -8.0, 8.0, 0.0, "oct"),
    track: lin("Keyboard", "Filter 1", 0.0, 1.0, 0.3, ""),
    filter2: choice("Type", "Filter 2", SIEVES, 10),
    cutoff2: log("Cutoff", "Filter 2", 20.0, 20000.0, 90.0, "Hz"),
    reso2: lin("Reso", "Filter 2", 0.0, 1.0, 0.1, ""),
    env2: lin("Env 2", "Filter 2", -8.0, 8.0, 0.0, "oct"),
    route: choice("Route", "Filter 2", &["one after the other", "side by side"], 0),
    balance: lin("Balance", "Filter 2", 0.0, 1.0, 0.5, ""),
    a_attack: log("Attack", "Amp env", 0.001, 10.0, 0.003, "s"),
    a_decay: log("Decay", "Amp env", 0.005, 20.0, 1.0, "s"),
    a_sustain: lin("Sustain", "Amp env", 0.0, 1.0, 0.9, ""),
    a_release: log("Release", "Amp env", 0.005, 20.0, 0.25, "s"),
    f_attack: log("Attack", "Env 2", 0.001, 10.0, 0.002, "s"),
    f_decay: log("Decay", "Env 2", 0.005, 20.0, 0.4, "s"),
    f_sustain: lin("Sustain", "Env 2", 0.0, 1.0, 0.0, ""),
    f_release: log("Release", "Env 2", 0.005, 20.0, 0.3, "s"),
    g_attack: log("Attack", "Env 3", 0.001, 10.0, 0.5, "s"),
    g_decay: log("Decay", "Env 3", 0.005, 20.0, 1.0, "s"),
    g_sustain: lin("Sustain", "Env 3", 0.0, 1.0, 0.5, ""),
    g_release: log("Release", "Env 3", 0.005, 20.0, 0.5, "s"),
    lfo1: choice("Wave", "LFO 1", SLOW, 1),
    sync1: choice("Sync", "LFO 1", SYNCS, 0),
    rate1: log("Rate", "LFO 1", 0.02, 50.0, 4.0, "Hz"),
    lfo2: choice("Wave", "LFO 2", SLOW, 1),
    sync2: choice("Sync", "LFO 2", SYNCS, 0),
    rate2: log("Rate", "LFO 2", 0.02, 50.0, 0.3, "Hz"),
    m1_from: choice("From", "Cable 1", SOURCES, 0),
    m1_to: choice("To", "Cable 1", TARGETS, 0),
    m1: lin("Amount", "Cable 1", -1.0, 1.0, 0.0, ""),
    m2_from: choice("From", "Cable 2", SOURCES, 0),
    m2_to: choice("To", "Cable 2", TARGETS, 0),
    m2: lin("Amount", "Cable 2", -1.0, 1.0, 0.0, ""),
    m3_from: choice("From", "Cable 3", SOURCES, 0),
    m3_to: choice("To", "Cable 3", TARGETS, 0),
    m3: lin("Amount", "Cable 3", -1.0, 1.0, 0.0, ""),
    m4_from: choice("From", "Cable 4", SOURCES, 0),
    m4_to: choice("To", "Cable 4", TARGETS, 0),
    m4: lin("Amount", "Cable 4", -1.0, 1.0, 0.0, ""),
    m5_from: choice("From", "Cable 5", SOURCES, 0),
    m5_to: choice("To", "Cable 5", TARGETS, 0),
    m5: lin("Amount", "Cable 5", -1.0, 1.0, 0.0, ""),
    m6_from: choice("From", "Cable 6", SOURCES, 0),
    m6_to: choice("To", "Cable 6", TARGETS, 0),
    m6: lin("Amount", "Cable 6", -1.0, 1.0, 0.0, ""),
    mode: choice("Mode", "Voices", MODES, 0),
    glide: log("Glide", "Voices", 0.001, 3.0, 0.001, "s"),
    hit: choice("Start", "Voices", &["loose", "together"], 0),
    vel: lin("Velocity", "Voices", 0.0, 1.0, 0.5, ""),
    bend: whole("Bend", "Voices", 0.0, 24.0, 2.0, "st"),
    drive: lin("Drive", "Effects", 0.0, 1.0, 0.0, ""),
    full: lin("Full", "Effects", 0.0, 1.0, 0.0, ""),
    chorus: lin("Chorus", "Effects", 0.0, 1.0, 0.0, ""),
    echo: lin("Echo", "Effects", 0.0, 1.0, 0.0, ""),
    e_time: choice("Echo time", "Effects", SYNCS, 8),
    e_back: lin("Repeats", "Effects", 0.0, 0.9, 0.4, ""),
    hall: lin("Hall", "Effects", 0.0, 1.0, 0.15, ""),
    level: lin("Level", "Effects", -60.0, 6.0, -6.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "steeple",
    title: "Steeple",
    about: "A synth for big sounds: four oscillators, each one with up to nine copies of any of 32 waves, spread in pitch and in the stereo. The `way` of each one says what `shape` and `colour` do: in `classic`, `shape` takes away a second copy of the wave, moved (from a saw, a pulse); `forced` makes it start again in the middle, as a hard sync; `moved` moves its phase with a sine, `multiplied` multiplies it by one, both at the interval of `colour`; `steps` breaks it into stairs; `breath` is noise around the note. Two filters in a row or side by side, three envelopes, two LFOs and six cables. `full` lifts what is soft in three bands, for the wall that some music asks for.",
    color: [54, 72, 128],
    params: PARAMS,
    inputs: &[cv("cv"), cv("pitch_cv"), cv("cutoff_cv"), notes("notes")],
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
        Box::new(Steeple { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), lfos: [Slow::new(3), Slow::new(4)], twice: Twice::default(), tail: Tail::new(sr), hall: Hall::new(sr), split: Split::default(), loud: [0.0; 3], level: Ramp::default() })
    },
};

const PRESETS: &[Preset] = &[
    Preset { name: "Bells at noon", group: "Leads", params: "a_many=9 a_detune=0.4 b_level=0.45 b_oct=1 c_level=0.4 c_wave=saw full=0.4 hall=0.35 echo=0.2 cutoff2=140" },
    Preset { name: "The whole square sings", group: "Leads", params: "a_many=9 a_detune=0.35 a_wide=1 b_many=9 b_level=0.6 b_oct=-1 c_level=0.35 c_oct=2 c_many=5 filter=low_24 cutoff=14000 full=0.6 hall=0.45 echo=0.25 e_time=1/4 level=-8" },
    Preset { name: "Forced up", group: "Leads", params: "a_way=forced a_x=0.2 a_many=3 a_detune=0.15 m1_from=env_2 m1_to=a:_shape m1=0.7 f_decay=0.7 mode=legato glide=0.05 b_level=0.4 b_oct=0 echo=0.3 drive=0.2" },
    Preset { name: "Laser of the tower", group: "Leads", params: "a_way=moved a_wave=sine a_x=0.6 a_y=0.6 a_many=5 a_detune=0.2 b_level=0.5 b_way=forced b_x=0.6 b_many=5 m1_from=lfo_1 m1_to=a:_shape m1=0.3 sync1=1/8 full=0.3 hall=0.2" },
    Preset { name: "Plucked by many", group: "Keys", params: "a_many=7 a_detune=0.25 b_level=0.3 filter=low_24 cutoff=500 env=4.5 f_decay=0.22 a_decay=0.6 a_sustain=0 a_release=0.3 hit=together hall=0.35 echo=0.35 e_time=1/8." },
    Preset { name: "Stabs", group: "Keys", params: "a_many=7 a_detune=0.3 b_level=0.6 b_semi=7 b_oct=0 c_level=0.4 c_oct=1 c_wave=saw c_many=5 filter=ladder_24 cutoff=900 env=3.5 f_decay=0.3 a_decay=0.35 a_sustain=0 full=0.4 hall=0.3 level=-3" },
    Preset { name: "Cold keys", group: "Keys", params: "a_wave=glass a_many=3 a_detune=0.15 b_wave=bell_1 b_way=multiplied b_x=0.4 b_y=0.7 b_level=0.35 b_many=3 a_decay=2.5 a_sustain=0 a_release=1 hall=0.5 chorus=0.3 level=0" },
    Preset { name: "Slow clouds", group: "Pads", params: "a_wave=strings_1 a_many=9 a_detune=0.35 b_wave=voice b_many=7 b_oct=0 b_level=0.6 d_level=0.15 d_x=0.7 a_attack=1.4 a_release=3 cutoff=2500 m1_from=lfo_2 m1_to=cutoff_1 m1=0.3 hall=0.7 chorus=0.3 level=-1" },
    Preset { name: "Dawn in stairs", group: "Pads", params: "a_way=steps a_wave=triangle a_x=0.5 a_many=5 b_wave=saw b_many=9 b_oct=0 b_level=0.5 a_attack=0.8 a_release=2 g_attack=3 m1_from=env_3 m1_to=cutoff_1 m1=0.6 cutoff=600 hall=0.6 echo=0.3" },
    Preset { name: "Foundations", group: "Basses", params: "a_oct=-1 a_many=3 a_detune=0.12 a_wide=0.3 c_level=0.8 c_oct=-2 c_wave=sine filter=ladder_24 cutoff=350 reso=0.3 env=3 f_decay=0.3 filter2=off mode=mono hall=0 drive=0.4" },
    Preset { name: "Reese of the crypt", group: "Basses", params: "a_oct=-1 a_many=4 a_detune=0.55 a_wide=0.5 b_oct=-1 b_many=2 b_detune=0.7 b_level=0.6 c_level=0.6 c_oct=-2 c_wave=sub filter=low_24 cutoff=700 filter2=notch cutoff2=600 m1_from=lfo_2 m1_to=cutoff_2 m1=0.4 mode=legato glide=0.08 hall=0 drive=0.5" },
    Preset { name: "Wind in the bells", group: "Effects", params: "a_level=0 d_level=1 d_x=0.9 d_many=5 d_wide=1 b_level=0.3 b_wave=bell_2 b_many=5 m1_from=lfo_2 m1_to=pitch m1=0.2 lfo2=smooth_random a_attack=0.8 a_release=2 hall=0.8 level=3" },
];

/// One of the four, for this part.
#[derive(Clone, Copy)]
struct Now {
    way: usize,
    wave: &'static Cycle,
    n: usize,
    dt: [f64; 9],
    pans: [[f64; 2]; 9],
    mip: usize,
    x: f64,
    /// The other wave, from its interval.
    ratio: f64,
    level: f64,
    mouth: SvfCoef,
}

struct Voice {
    phases: [[f64; 9]; 4],
    seconds: [[f64; 9]; 4],
    breath: [[Svf; 2]; 4],
    sieves: [[Sieve; 2]; 2],
    amp: Env,
    env: [Env; 2],
    noise: Noise,
    random: f64,
    loud: f64,
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        Voice { phases: [[0.0; 9]; 4], seconds: [[0.0; 9]; 4], breath: Default::default(), sieves: std::array::from_fn(|_| std::array::from_fn(|_| Sieve::new(sr * 2.0))), amp: Env::default(), env: Default::default(), noise: Noise::new(i * 131 + 17), random: 0.0, loud: 0.0 }
    }
}

struct Steeple {
    keys: Keys,
    voices: Vec<Voice>,
    lfos: [Slow; 2],
    twice: Twice,
    tail: Tail,
    hall: Hall,
    split: Split,
    loud: [f64; 3],
    level: Ramp,
}

const EACH: usize = P::b_way as usize;

impl Processor for Steeple {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let fast = cx.sr * 2.0;
        let (voices, mode) = mode(g(P::mode), VOICES);
        let bend = inputs.cv(1) + cx.bend * g(P::bend) / 2.0;
        let slow = [
            self.lfos[0].follow(g(P::lfo1) as usize, g(P::sync1), g(P::rate1), cx),
            self.lfos[1].follow(g(P::lfo2) as usize, g(P::sync2), g(P::rate2), cx),
        ];
        let cables: [(usize, usize, f64); 6] = std::array::from_fn(|k| {
            let q = &p[P::m1_from as usize + 3 * k..];
            (q[0] as usize, q[1] as usize, q[2])
        });
        let amp = EnvCoef::new(0, &p[P::a_attack as usize..], 1.0, fast);
        let envs = [EnvCoef::new(0, &p[P::f_attack as usize..], 1.0, cx.sr / PART as f64), EnvCoef::new(0, &p[P::g_attack as usize..], 1.0, cx.sr / PART as f64)];
        let drive = 1.0 + 9.0 * g(P::drive).powi(2);
        let beside = g(P::route) > 0.5;
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let all = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], voices, mode, |i| all[i].amp.level) {
                    let v = &mut all[i];
                    if v.amp.level < 1e-4 {
                        for row in &mut v.phases {
                            *row = Swarm::start(&mut v.noise, g(P::hit) > 0.5).0;
                        }
                        v.seconds = [[0.0; 9]; 4];
                        v.breath = Default::default();
                        v.sieves.iter_mut().flatten().for_each(Sieve::clear);
                        v.loud = 0.0;
                    }
                    v.random = v.noise.tick();
                    v.amp.trigger();
                    v.env.iter_mut().for_each(Env::trigger);
                }
                next += 1;
            }
            self.keys.slide(g(P::glide), cx.sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if !key.gate && v.amp.level < 1e-5 {
                    continue;
                }
                let one = v.env[0].tick(key.gate, &envs[0]);
                let two = v.env[1].tick(key.gate, &envs[1]);
                let from_ = [0.0, one, two, slow[0], slow[1], key.vel, (key.pitch - 60.0) / 36.0, v.random, cx.wheel, cx.pressure, inputs.cv(0)];
                let mut to = [0.0; 19];
                for (a, b, k) in cables {
                    to[b] += from_[a] * k;
                }
                let pitch = key.pitch + bend + to[0] * to[0].abs() * 24.0 + slow[0] * cx.wheel * 0.3;
                let nows: [Now; 4] = std::array::from_fn(|k| {
                    let q = &p[EACH * k..];
                    let n = q[6] as usize;
                    let base = pitch + q[2] * 12.0 + q[3] + match k { 0 => to[17] * 24.0, 1 => to[18] * 24.0, _ => 0.0 };
                    let apart = ((q[7] + to[10]).clamp(0.0, 1.0)).powi(2) * 1.1;
                    let wide = (q[8] + to[11]).clamp(0.0, 1.0);
                    let spots = Swarm::spots(n);
                    let dt = spots.map(|s| (hertz(base + s * apart) / fast).min(0.24));
                    let share = 0.55 / (n as f64).sqrt();
                    // neighbours in pitch go to opposite sides
                    let pans = std::array::from_fn(|i| pan(wide * if n > 1 { spots[i].abs().max(0.25) * if i % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 }).map(|s| s * share));
                    let x = (q[4] + to[2 + k] + if k < 2 { to[1] } else { 0.0 }).clamp(0.0, 1.0);
                    let ratio = ((q[5] * 36.0).round() / 12.0).exp2();
                    let reach = match q[0] as usize { 1 => 1.6 + 5.0 * x, 2 => 1.0 + 5.0 * x * ratio * 0.5, 3 => 1.0 + ratio, _ => 1.0 };
                    Now { way: q[0] as usize, wave: &WAVES[q[1] as usize], n, dt, pans, mip: Cycle::mip((dt[0] * reach).min(0.5), 0.7), x, ratio, level: (q[9] + to[6 + k]).clamp(0.0, 1.0), mouth: SvfCoef::new((hertz(base) * 1.5).clamp(40.0, 15000.0), 0.6 + 25.0 * (1.0 - x).powi(2), fast) }
                });
                let track = (key.pitch - 60.0) / 12.0 * g(P::track);
                let reso = to[14];
                let coefs = [
                    SieveCoef::new(g(P::filter) as usize, g(P::cutoff) * (one * g(P::env) + track + to[12] * 6.0 + inputs.cv(2) * 4.0).exp2(), g(P::reso) + reso, 1.0, fast),
                    SieveCoef::new(g(P::filter2) as usize, g(P::cutoff2) * (one * g(P::env2) + to[13] * 6.0).exp2(), g(P::reso2) + reso, 1.0, fast),
                ];
                let between = (g(P::balance) + to[15]).clamp(0.0, 1.0);
                let loud = 0.42 * (1.0 - g(P::vel) + g(P::vel) * key.vel) * (1.0 + to[16]).clamp(0.0, 2.0);
                let step = (loud - v.loud) / (PART * 2) as f64;
                for i in from * 2..(from + PART) * 2 {
                    let mut x = [0.0; 2];
                    for (k, now) in nows.iter().enumerate() {
                        if now.level <= 0.0 {
                            continue;
                        }
                        if now.way == 5 {
                            for s in 0..2 {
                                let y = v.breath[k][s].tick(v.noise.tick(), &now.mouth).1;
                                x[s] += y * now.level * 1.1;
                            }
                            continue;
                        }
                        let mut own = [0.0; 2];
                        for c in 0..now.n {
                            let phase = &mut v.phases[k][c];
                            *phase = wrap(*phase + now.dt[c]);
                            let at = *phase;
                            let y = match now.way {
                                0 => if now.x > 0.0 { now.wave.read(now.mip, at) - now.wave.read(now.mip, wrap(at + now.x * 0.98)) } else { now.wave.read(now.mip, at) },
                                1 => {
                                    // it goes round more than once, and closes before the end
                                    let turns = wrap(at * (1.0 + 3.0 * now.x));
                                    let door = ((1.0 - at) * 9.0).min(at / (now.dt[c] * 5.0)).min(1.0);
                                    now.wave.read(now.mip, turns) * door * door * (3.0 - 2.0 * door)
                                }
                                2 | 3 => {
                                    let other = &mut v.seconds[k][c];
                                    *other = wrap(*other + (now.dt[c] * now.ratio).min(0.45));
                                    let m = sine(*other);
                                    if now.way == 2 { now.wave.read(now.mip, wrap(at + m * now.x * now.x * 0.8)) } else { let y = now.wave.read(now.mip, at); y + (y * m * 1.4 - y) * now.x }
                                }
                                _ => {
                                    let y = now.wave.read(now.mip, at);
                                    let stairs = 1.0 + 24.0 * (1.0 - now.x).powi(2);
                                    let z = y * stairs;
                                    // the edges of each stair are not vertical
                                    let r = z.round();
                                    let t = (z - r) * 2.0;
                                    (r + 0.5 * t * t * t * t * t) / stairs
                                }
                            };
                            own[0] += y * now.pans[c][0];
                            own[1] += y * now.pans[c][1];
                        }
                        x[0] += own[0] * now.level;
                        x[1] += own[1] * now.level;
                    }
                    v.loud += step;
                    let level = v.amp.tick(key.gate, &amp) * v.loud;
                    for s in 0..2 {
                        let a = v.sieves[s][0].tick(x[s], &coefs[0]);
                        let y = if beside { a * (1.0 - between) * 1.4 + v.sieves[s][1].tick(x[s], &coefs[1]) * between * 1.4 } else { v.sieves[s][1].tick(a, &coefs[1]) };
                        fine[s][i] += y * level;
                    }
                }
            }
        }
        if drive > 1.0 {
            fine.iter_mut().flatten().for_each(|x| *x = soft(*x * drive) / drive.powf(0.6));
        }
        let mut both = self.twice.down(&fine);
        let full = g(P::full);
        if full > 0.0 {
            // each band goes to its place: what is soft comes up, and what is loud down
            let at = Split::at(180.0, 2800.0, cx.sr);
            let (up, down) = (pole(0.004, cx.sr), pole(0.09, cx.sr));
            for i in 0..BLOCK {
                let bands = self.split.tick([both[0][i], both[1][i]], &at);
                let mut y = [0.0; 2];
                for (band, loud) in bands.iter().zip(&mut self.loud) {
                    let now = band[0].abs().max(band[1].abs());
                    *loud += (now - *loud) * if now > *loud { up } else { down };
                    let far = -17.0 - to_db(*loud);
                    let gain = if *loud < 1e-4 { 0.0 } else { (far * 0.7).clamp(-14.0, 12.0) } * full;
                    let k = db(gain);
                    y[0] += band[0] * k;
                    y[1] += band[1] * k;
                }
                (both[0][i], both[1][i]) = (y[0], y[1]);
            }
        }
        finish(&mut both, &mut self.tail, &mut self.hall, cx, [g(P::chorus), 0.6, g(P::echo), g(P::e_time), g(P::e_back), g(P::hall)]);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }
}

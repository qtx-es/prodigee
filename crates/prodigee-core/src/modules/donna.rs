use super::circuits::*;
use super::voices::*;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const SWITCH: &[&str] = &["off", "on"];
const VOICES: usize = 16;
const STACK: usize = 4;

crate::params! {
    circuit: choice("Circuit", "Oscillators", &["three, loose", "two, that push", "one and its sub", "digital"], 0),
    wave1: choice("Wave 1", "Oscillators", SHAPES, 1),
    oct1: whole("Octave 1", "Oscillators", -2.0, 3.0, 0.0, ""),
    level1: lin("Level 1", "Oscillators", 0.0, 1.0, 0.8, ""),
    wave2: choice("Wave 2", "Oscillators", SHAPES, 1),
    oct2: whole("Octave 2", "Oscillators", -2.0, 3.0, 0.0, ""),
    semi2: lin("Tune 2", "Oscillators", -12.0, 12.0, 0.08, "st"),
    level2: lin("Level 2", "Oscillators", 0.0, 1.0, 0.8, ""),
    wave3: choice("Wave 3", "Oscillators", SHAPES, 2),
    oct3: whole("Octave 3", "Oscillators", -2.0, 3.0, -1.0, ""),
    semi3: lin("Tune 3", "Oscillators", -12.0, 12.0, -0.06, "st"),
    level3: lin("Level 3", "Oscillators", 0.0, 1.0, 0.0, ""),
    width: lin("Width", "Between them", 0.03, 0.97, 0.5, ""),
    swarm: lin("Swarm", "Between them", 0.0, 1.0, 0.35, ""),
    sync: choice("Sync 2 to 1", "Between them", SWITCH, 0),
    cross: lin("2 moves 1", "Between them", 0.0, 1.0, 0.0, ""),
    ring: lin("Ring", "Between them", 0.0, 1.0, 0.0, ""),
    noise: lin("Noise", "Between them", 0.0, 1.0, 0.0, ""),
    high: log("High pass", "Filter", 10.0, 6000.0, 10.0, "Hz"),
    filter: choice("Type", "Filter", SIEVES, 1),
    cutoff: log("Cutoff", "Filter", 20.0, 18000.0, 1800.0, "Hz"),
    reso: lin("Reso", "Filter", 0.0, 1.0, 0.2, ""),
    drive: lin("Drive", "Filter", -12.0, 24.0, 0.0, "dB"),
    env: lin("Env 2", "Filter", -8.0, 8.0, 2.5, "oct"),
    env_1: lin("Env 1", "Filter", -8.0, 8.0, 0.0, "oct"),
    track: lin("Keyboard", "Filter", 0.0, 1.0, 0.4, ""),
    fm: lin("2 moves it", "Filter", 0.0, 1.0, 0.0, ""),
    a_kind: choice("Curve", "Amp env", ENVELOPES, 0),
    a_attack: log("Attack", "Amp env", 0.001, 10.0, 0.003, "s"),
    a_decay: log("Decay", "Amp env", 0.005, 20.0, 1.0, "s"),
    a_sustain: lin("Sustain", "Amp env", 0.0, 1.0, 0.8, ""),
    a_release: log("Release", "Amp env", 0.005, 20.0, 0.25, "s"),
    f_kind: choice("Curve", "Env 2", ENVELOPES, 0),
    f_attack: log("Attack", "Env 2", 0.001, 10.0, 0.002, "s"),
    f_decay: log("Decay", "Env 2", 0.005, 20.0, 0.5, "s"),
    f_sustain: lin("Sustain", "Env 2", 0.0, 1.0, 0.3, ""),
    f_release: log("Release", "Env 2", 0.005, 20.0, 0.3, "s"),
    f_pitch: lin("To tune 2", "Env 2", -36.0, 36.0, 0.0, "st"),
    v_amp: lin("To amp", "Velocity", 0.0, 1.0, 0.6, ""),
    v_env: lin("To env 2", "Velocity", 0.0, 1.0, 0.4, ""),
    lfo1: choice("Wave", "LFO 1", SLOW, 1),
    sync1: choice("Sync", "LFO 1", SYNCS, 0),
    rate1: log("Rate", "LFO 1", 0.02, 50.0, 5.0, "Hz"),
    late1: log("Delay", "LFO 1", 0.001, 5.0, 0.001, "s"),
    pitch1: lin("To pitch", "LFO 1", 0.0, 1.0, 0.0, ""),
    cut1: lin("To cutoff", "LFO 1", -4.0, 4.0, 0.0, "oct"),
    width1: lin("To width", "LFO 1", 0.0, 1.0, 0.0, ""),
    lfo2: choice("Wave", "LFO 2", SLOW, 0),
    sync2: choice("Sync", "LFO 2", SYNCS, 0),
    rate2: log("Rate", "LFO 2", 0.02, 50.0, 0.4, "Hz"),
    pitch2: lin("To tune 2", "LFO 2", 0.0, 1.0, 0.0, ""),
    cut2: lin("To cutoff", "LFO 2", -4.0, 4.0, 0.0, "oct"),
    width2: lin("To width", "LFO 2", 0.0, 1.0, 0.0, ""),
    mode: choice("Mode", "Voices", MODES, 0),
    voices: whole("Voices", "Voices", 1.0, VOICES as f32, 8.0, ""),
    stack: whole("Stack", "Voices", 1.0, STACK as f32, 1.0, ""),
    detune: lin("Detune", "Voices", 0.0, 100.0, 12.0, "ct"),
    spread: lin("Spread", "Voices", 0.0, 1.0, 0.4, ""),
    nerves: lin("Nerves", "Voices", 0.0, 1.0, 0.3, ""),
    glide: log("Glide", "Voices", 0.001, 3.0, 0.001, "s"),
    bend: whole("Bend", "Voices", 0.0, 24.0, 2.0, "st"),
    chorus: lin("Chorus", "Effects", 0.0, 1.0, 0.0, ""),
    c_rate: log("Chorus rate", "Effects", 0.05, 8.0, 0.6, "Hz"),
    echo: lin("Echo", "Effects", 0.0, 1.0, 0.0, ""),
    e_time: choice("Echo time", "Effects", SYNCS, 8),
    e_back: lin("Repeats", "Effects", 0.0, 0.9, 0.4, ""),
    hall: lin("Hall", "Effects", 0.0, 1.0, 0.0, ""),
    level: lin("Level", "Effects", -60.0, 6.0, -6.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "donna",
    title: "Prima Donna",
    about: "An analog synth whose circuits are chosen, and with a voice to match its temper. `circuit`: `three, loose` are three oscillators that never agree; `two, that push` bend a little and start again together; `one and its sub` is steady, with the third a square under it; `digital` is exact. The wave `swarm` is seven saws. The filters are calculated as the circuit, each stage saturating by itself: `ladder` round and deep, `cascade` creamy, `bite` shouts, `low 12`, `band`, `high` and `notch` are clean, and `comb` and `vowel` are not of that time. `nerves` is how different each voice is from the others; with `stack` each note has up to four, `detune` cents apart.",
    color: [126, 44, 66],
    params: PARAMS,
    inputs: &[cv("cutoff_cv"), cv("pitch_cv"), cv("width_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Twice::LATE,
    plugin: None,
    build: |sr| Box::new(Donna { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), lfo: Slow::new(9), twice: Twice::default(), tail: Tail::new(sr), hall: Hall::new(sr), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Curtain up", group: "Pads", params: "wave1=saw wave2=saw semi2=0.12 wave3=pulse oct3=-1 level3=0.4 cutoff=700 env=2 f_attack=1.2 f_decay=3 f_sustain=0.5 a_attack=0.6 a_release=1.8 stack=2 detune=14 spread=0.8 chorus=0.5 hall=0.4 nerves=0.5" },
    Preset { name: "Strings of the pit", group: "Pads", params: "circuit=one_and_its_sub wave1=saw_and_pulse level2=0 level3=0.3 width2=0.4 rate2=0.5 filter=cascade_low_24 high=180 cutoff=3200 env=0.5 a_attack=0.35 a_release=0.9 chorus=0.9 c_rate=0.5" },
    Preset { name: "Velvet seat", group: "Pads", params: "wave1=triangle wave2=saw level2=0.5 filter=cascade_low_12 cutoff=900 reso=0.1 env=1 f_attack=0.8 a_attack=0.4 a_release=2.5 lfo1=sine rate1=0.2 cut1=0.7 hall=0.6 chorus=0.3" },
    Preset { name: "Boxes singing", group: "Pads", params: "wave1=pulse wave2=saw filter=vowel cutoff=500 reso=0.4 env=0 lfo1=smooth_random rate1=0.3 cut1=1.4 a_attack=0.5 a_release=1.4 stack=2 spread=1 hall=0.5 level=-7" },
    Preset { name: "Brass, standing", group: "Keys", params: "circuit=two,_that_push wave1=saw wave2=saw semi2=0.1 filter=ladder_24 cutoff=420 reso=0.1 env=3.4 f_attack=0.07 f_decay=0.7 f_sustain=0.55 a_attack=0.02 a_release=0.25 v_env=0.7 chorus=0.2" },
    Preset { name: "Plucked and dry", group: "Keys", params: "wave1=saw wave2=pulse oct2=1 level2=0.4 filter=cascade_low_24 cutoff=350 reso=0.35 env=4.2 f_kind=snappy f_decay=0.18 f_sustain=0 a_decay=0.5 a_sustain=0 a_release=0.2" },
    Preset { name: "Clavier of rubber", group: "Keys", params: "circuit=one_and_its_sub wave1=pulse width=0.2 level2=0 level3=0.4 filter=bite_low cutoff=700 reso=0.5 env=2.5 f_decay=0.25 f_sustain=0.1 a_decay=1 a_sustain=0.2 v_env=0.8" },
    Preset { name: "Out of the chest", group: "Basses", params: "wave1=saw oct1=-1 wave2=saw oct2=-1 semi2=0.06 wave3=triangle oct3=-2 level3=0.6 filter=ladder_24 cutoff=180 reso=0.25 drive=6 env=2.6 f_decay=0.35 f_sustain=0.15 mode=legato glide=0.04 spread=0" },
    Preset { name: "It bites", group: "Basses", params: "wave1=saw oct1=-1 wave2=pulse oct2=-1 filter=bite_low cutoff=260 reso=0.75 drive=10 env=3 f_kind=snappy f_decay=0.22 f_sustain=0.1 mode=mono spread=0 level=-3" },
    Preset { name: "One wire", group: "Basses", params: "circuit=one_and_its_sub wave1=saw oct1=-1 level2=0 level3=0.7 oct3=-2 filter=cascade_low_24 cutoff=300 reso=0.55 env=2.2 f_decay=0.2 f_sustain=0.2 a_sustain=0.7 mode=mono spread=0" },
    Preset { name: "High C", group: "Leads", params: "circuit=two,_that_push wave1=saw wave2=saw oct2=1 sync=on f_pitch=20 f_decay=0.9 f_sustain=0.2 filter=ladder_24 cutoff=3500 env=1.5 mode=legato glide=0.05 pitch1=0.12 late1=0.5 echo=0.3" },
    Preset { name: "Aria", group: "Leads", params: "wave1=saw wave2=pulse width=0.35 semi2=0.05 filter=ladder_24 cutoff=1500 reso=0.3 drive=8 env=1.4 mode=legato glide=0.09 pitch1=0.14 rate1=5.6 late1=0.4 echo=0.25 hall=0.3 spread=0" },
    Preset { name: "A swarm in the balcony", group: "Leads", params: "circuit=digital wave1=swarm swarm=0.45 wave2=swarm oct2=1 level2=0.35 filter=low_24 cutoff=6000 env=1 high=120 a_release=0.4 hall=0.35 echo=0.2 spread=1" },
    Preset { name: "Tantrum", group: "Strange", params: "circuit=two,_that_push cross=0.6 semi2=7 ring=0.5 filter=bite_high cutoff=300 reso=0.8 lfo1=random rate1=7 cut1=2.5 f_decay=0.3 nerves=1 echo=0.4 level=-9" },
    Preset { name: "Glass breaks", group: "Strange", params: "wave1=sine wave2=sine oct2=2 semi2=5.3 cross=0.7 filter=comb cutoff=900 reso=0.7 env=0 a_decay=2 a_sustain=0 a_release=1.5 hall=0.6 v_amp=0.8 level=0" },
];

struct Layer {
    osc: [Osc; 3],
    swarm: [Swarm; 3],
    sieve: Sieve,
    high: [f64; 2],
}

struct Voice {
    layers: [Layer; STACK],
    amp: Env,
    env: Env,
    slow: [Slow; 2],
    drift: Slow,
    noise: Noise,
    /// What makes it different: its tune, its filter and its times.
    own: [f64; 3],
    pink: f64,
    time: f64,
    loud: f64,
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        let mut noise = Noise::new(i * 91 + 7);
        let own = std::array::from_fn(|_| noise.tick());
        Voice { layers: std::array::from_fn(|_| Layer { osc: std::array::from_fn(|_| Osc::at(noise.tick() * 0.5 + 0.5)), swarm: std::array::from_fn(|_| Swarm::start(&mut noise, false)), sieve: Sieve::new(sr * 2.0), high: [0.0; 2] }), amp: Env::default(), env: Env::default(), slow: [Slow::new(i + 60), Slow::new(i + 90)], drift: Slow::new(i + 130), noise, own, pink: 0.0, time: 0.0, loud: 0.0 }
    }
}

struct Donna {
    keys: Keys,
    voices: Vec<Voice>,
    lfo: Slow,
    twice: Twice,
    tail: Tail,
    hall: Hall,
    level: Ramp,
}

impl Processor for Donna {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let fast = cx.sr * 2.0;
        let circuit = g(P::circuit) as usize;
        let (voices, mode) = mode(g(P::mode), g(P::voices) as usize);
        let bend = inputs.cv(1) + cx.bend * g(P::bend) / 2.0;
        let second = self.lfo.follow(g(P::lfo2) as usize, g(P::sync2), rate(g(P::sync2), g(P::rate2), cx), cx);
        let nerves = g(P::nerves);
        let waves = [g(P::wave1) as usize, g(P::wave2) as usize, g(P::wave3) as usize];
        // the third of that circuit only divides
        let waves = if circuit == 2 { [waves[0], waves[1], 2] } else { waves };
        let tunes = [g(P::oct1) * 12.0, g(P::oct2) * 12.0 + g(P::semi2), g(P::oct3) * 12.0 + if circuit == 2 { 0.0 } else { g(P::semi3) }];
        let levels = [g(P::level1), g(P::level2), g(P::level3)];
        let noisy = g(P::noise).powi(2) * 1.4;
        let (cross, ring, fm) = (g(P::cross).powi(2) * 3.0, g(P::ring), g(P::fm).powi(2) * 3.0);
        let sync = g(P::sync) > 0.5;
        let high = pole(1.0 / (std::f64::consts::TAU * g(P::high)), fast);
        let cuts = g(P::high) > 10.5;
        let stack = g(P::stack) as usize;
        let share = 0.34 / (stack as f64).sqrt();
        let drive = db(g(P::drive));
        let slide = |x: f64| x * x.abs() * 12.0;
        let around = Swarm::spots(7);
        let ln = g(P::swarm).powi(2) * 0.9 / 12.0;
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let all = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], voices, mode, |i| all[i].amp.level) {
                    let v = &mut all[i];
                    if v.amp.level < 1e-4 {
                        for layer in &mut v.layers {
                            layer.sieve.clear();
                            layer.high = [0.0; 2];
                            // these start again with each key: always the same hit
                            if circuit == 2 || circuit == 3 {
                                layer.osc = Default::default();
                            }
                        }
                        v.loud = 0.0;
                    }
                    v.time = 0.0;
                    v.slow[0].phase = 0.0;
                    v.amp.trigger();
                    v.env.trigger();
                }
                next += 1;
            }
            self.keys.slide(g(P::glide), cx.sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if !key.gate && v.amp.level < 1e-5 {
                    continue;
                }
                let vel = key.vel;
                v.time += PART as f64 / cx.sr;
                let late = ((v.time - g(P::late1)) / (g(P::late1) * 0.6).max(0.005)).clamp(0.0, 1.0);
                let first = v.slow[0].tick(g(P::lfo1) as usize, (rate(g(P::sync1), g(P::rate1), cx) * PART as f64 / cx.sr).min(0.5)) * late;
                let restless = v.drift.tick(6, 0.7 * PART as f64 / cx.sr);
                // the loose ones never are where they should, and the digital ones always
                let loose = nerves * [0.09, 0.05, 0.012, 0.0][circuit];
                let times = 1.0 + 0.25 * nerves * v.own[2];
                let amp = EnvCoef::new(g(P::a_kind) as usize, &p[P::a_attack as usize..], times, fast);
                let env = EnvCoef::new(g(P::f_kind) as usize, &p[P::f_attack as usize..], times, fast / 8.0);
                let shaped = v.env.level * (1.0 - g(P::v_env) + g(P::v_env) * vel);
                let wheel = cx.wheel * 0.15;
                let common = key.pitch + bend + slide(first * (g(P::pitch1) + wheel)) + loose * (v.own[0] + restless);
                let own2 = slide(second * g(P::pitch2)) + shaped * g(P::f_pitch) + loose * v.own[1];
                let width = (g(P::width) + 0.46 * (first * g(P::width1) + second * g(P::width2)) + inputs.cv(2) * 0.5).clamp(0.03, 0.97);
                let octaves = shaped * g(P::env) + v.amp.level * g(P::env_1) + (key.pitch - 60.0) / 12.0 * g(P::track) + first * g(P::cut1) + second * g(P::cut2) + inputs.cv(0) * 4.0 + cx.pressure * 1.5 + nerves * 0.3 * v.own[1];
                let cutoff = (g(P::cutoff) * octaves.exp2()).clamp(20.0, 19000.0);
                let loud = share * (1.0 - g(P::v_amp) + g(P::v_amp) * vel);
                let step = (loud - v.loud) / (PART * 2) as f64;
                let begins = v.loud;
                let mut sums = [[0.0; PART * 2]; 2];
                for (n, layer) in v.layers[..stack].iter_mut().enumerate() {
                    let place = if stack > 1 { n as f64 / (stack - 1) as f64 * 2.0 - 1.0 } else { 0.0 };
                    let apart = place * g(P::detune) / 100.0;
                    let side = pan(g(P::spread) * if stack > 1 { place } else { v.own[0] * 0.7 });
                    let dt: [f64; 3] = std::array::from_fn(|k| (hertz(common + tunes[k] + apart + if k == 1 { own2 } else { 0.0 }) / fast).min(0.2));
                    let steps: [[f64; 9]; 3] = std::array::from_fn(|k| around.map(|x| (dt[k] * (x * ln).exp2()).min(0.2)));
                    let wide = [[1.0; 2]; 9];
                    let coef = SieveCoef::new(g(P::filter) as usize, cutoff * (1.0 + 0.04 * nerves * place), g(P::reso), drive, fast);
                    for (i, (a, b)) in { let [a, b] = &mut sums; a.iter_mut().zip(b).enumerate() } {
                        let mut y2 = 0.0;
                        // the first one leads, but if the second moves it, that goes before
                        let two = levels[1] > 0.0 || cross > 0.0 || ring > 0.0 || fm > 0.0;
                        let old2 = layer.high[1];
                        let bent = if cross > 0.0 { (dt[0] * (1.0 + cross * old2)).clamp(0.0, 0.3) } else { dt[0] };
                        let (y1, turned) = if waves[0] == 5 { (layer.swarm[0].tick(7, 5, &steps[0], &wide, width)[0] * 0.42, None) } else { layer.osc[0].tick(waves[0], bent.max(1e-7), width, None) };
                        if two {
                            y2 = if waves[1] == 5 { layer.swarm[1].tick(7, 5, &steps[1], &wide, width)[0] * 0.42 } else { layer.osc[1].tick(waves[1], dt[1], width, if sync { turned } else { None }).0 };
                            layer.high[1] = y2;
                        }
                        let y3 = if levels[2] <= 0.0 { 0.0 } else if waves[2] == 5 { layer.swarm[2].tick(7, 5, &steps[2], &wide, width)[0] * 0.42 } else { layer.osc[2].tick(waves[2], dt[2], if circuit == 2 { 0.5 } else { width }, None).0 };
                        let mut x = y1 * levels[0] + (y2 + (y1 * y2 * 1.5 - y2) * ring) * levels[1].max(ring) + y3 * levels[2];
                        if noisy > 0.0 {
                            let white = v.noise.tick();
                            v.pink += (white - v.pink) * 0.25;
                            x += (v.pink * 1.6 + white * 0.3) * noisy;
                        }
                        if circuit < 2 {
                            // where they meet it saturates a little
                            x = soft(x * 0.35) / 0.35;
                        }
                        if cuts {
                            layer.high[0] += (x - layer.high[0]) * high;
                            x -= layer.high[0];
                        }
                        let y = if fm > 0.0 {
                            let moved = SieveCoef::new(g(P::filter) as usize, (cutoff * (fm * y2).exp2()).clamp(20.0, 19000.0), g(P::reso), drive, fast);
                            layer.sieve.tick(x, &moved)
                        } else {
                            layer.sieve.tick(x, &coef)
                        };
                        let y = y * (begins + step * i as f64);
                        *a += y * side[0];
                        *b += y * side[1];
                    }
                }
                v.loud = loud;
                for i in 0..PART * 2 {
                    let level = v.amp.tick(key.gate, &amp);
                    if i % 8 == 0 {
                        v.env.tick(key.gate, &env);
                    }
                    fine[0][from * 2 + i] += sums[0][i] * level;
                    fine[1][from * 2 + i] += sums[1][i] * level;
                }
            }
        }
        let mut both = self.twice.down(&fine);
        finish(&mut both, &mut self.tail, &mut self.hall, cx, [g(P::chorus), g(P::c_rate), g(P::echo), g(P::e_time), g(P::e_back), g(P::hall)]);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }
}

/// The effects at the end: chorus and its rate, echo, its time and its repeats, hall.
pub(super) fn finish(both: &mut [[f64; BLOCK]; 2], tail: &mut Tail, hall: &mut Hall, cx: &Context, [chorus, c_rate, echo, e_time, back, room]: [f64; 6]) {
    if chorus > 0.0 {
        tail.chorus(both, c_rate, chorus, cx.sr);
    }
    if echo > 0.0 {
        let time = if steps(e_time) > 0.0 { steps(e_time) * cx.step_seconds } else { 0.33 };
        tail.echo(both, time * cx.sr, back, echo * 0.8, cx.sr);
    }
    if room > 0.0 {
        for i in 0..BLOCK {
            let wet = hall.tick([both[0][i], both[1][i]], 0.7);
            both[0][i] += wet[0] * room * 0.6;
            both[1][i] += wet[1] * room * 0.6;
        }
    }
}

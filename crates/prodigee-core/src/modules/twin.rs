use super::voices::*;
use super::waves::{Cycle, NAMES, WAVES, wrap};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const SWITCH: &[&str] = &["off", "on"];
const PHASE: &[&str] = &["off", "multiply", "subtract"];
const VOICES: usize = 32;

crate::params! {
    wave1: choice("Wave 1", "Oscillator 1", NAMES, 0),
    oct1: whole("Octave", "Oscillator 1", -4.0, 5.0, 0.0, ""),
    semi1: whole("Semi", "Oscillator 1", 0.0, 12.0, 0.0, "st"),
    cent1: whole("Cent", "Oscillator 1", -50.0, 50.0, 0.0, "ct"),
    kbd1: choice("Keyboard", "Oscillator 1", SWITCH, 1),
    phase_mode1: choice("Mode", "Oscillator 1", PHASE, 0),
    phase1: lin("Phase", "Oscillator 1", 0.0, 1.0, 0.5, ""),
    osc2: choice("On", "Oscillator 2", SWITCH, 0),
    wave2: choice("Wave 2", "Oscillator 2", NAMES, 0),
    oct2: whole("Octave", "Oscillator 2", -4.0, 5.0, 0.0, ""),
    semi2: whole("Semi", "Oscillator 2", 0.0, 12.0, 0.0, "st"),
    cent2: whole("Cent", "Oscillator 2", -50.0, 50.0, 0.0, "ct"),
    kbd2: choice("Keyboard", "Oscillator 2", SWITCH, 1),
    phase_mode2: choice("Mode", "Oscillator 2", PHASE, 0),
    phase2: lin("Phase", "Oscillator 2", 0.0, 1.0, 0.5, ""),
    noise: choice("On", "Noise", SWITCH, 0),
    noise_decay: log("Decay", "Noise", 0.005, 20.0, 20.0, "s"),
    noise_color: lin("Color", "Noise", 0.0, 1.0, 1.0, ""),
    noise_level: lin("Level", "Noise", 0.0, 1.0, 0.5, ""),
    mix: lin("Mix", "Mix", 0.0, 1.0, 0.5, ""),
    fm: lin("FM", "Mix", 0.0, 1.0, 0.0, ""),
    ring: choice("Ring", "Mix", SWITCH, 0),
    filter: choice("Type", "Filter 1", &["notch", "hp12", "bp12", "lp12", "lp24"], 4),
    cutoff: log("Freq", "Filter 1", 20.0, 18000.0, 2500.0, "Hz"),
    reso: lin("Reso", "Filter 1", 0.0, 1.0, 0.15, ""),
    kbd: lin("Keyboard", "Filter 1", 0.0, 1.0, 0.0, ""),
    env: lin("Envelope", "Filter 1", -8.0, 8.0, 2.0, "oct"),
    filter2: choice("On", "Filter 2", SWITCH, 0),
    link: choice("Link", "Filter 2", SWITCH, 0),
    cutoff2: log("Freq", "Filter 2", 20.0, 18000.0, 6000.0, "Hz"),
    reso2: lin("Reso", "Filter 2", 0.0, 1.0, 0.1, ""),
    f_attack: log("Attack", "Filter env", 0.001, 10.0, 0.002, "s"),
    f_decay: log("Decay", "Filter env", 0.005, 20.0, 0.5, "s"),
    f_sustain: lin("Sustain", "Filter env", 0.0, 1.0, 0.3, ""),
    f_release: log("Release", "Filter env", 0.005, 20.0, 0.3, "s"),
    a_attack: log("Attack", "Amp env", 0.001, 10.0, 0.002, "s"),
    a_decay: log("Decay", "Amp env", 0.005, 20.0, 1.0, "s"),
    a_sustain: lin("Sustain", "Amp env", 0.0, 1.0, 0.8, ""),
    a_release: log("Release", "Amp env", 0.005, 20.0, 0.2, "s"),
    m_to: choice("To", "Mod env", &["osc 1", "osc 2", "mix", "fm", "phase", "freq 2"], 0),
    m_attack: log("Attack", "Mod env", 0.001, 10.0, 0.001, "s"),
    m_decay: log("Decay", "Mod env", 0.005, 20.0, 0.3, "s"),
    m_sustain: lin("Sustain", "Mod env", 0.0, 1.0, 0.0, ""),
    m_release: log("Release", "Mod env", 0.005, 20.0, 0.2, "s"),
    m_amount: lin("Amount", "Mod env", -1.0, 1.0, 0.0, ""),
    lfo1: choice("Wave", "LFO 1", SLOW, 0),
    lfo1_to: choice("To", "LFO 1", &["osc 1 and 2", "osc 2", "filter", "fm", "phase", "mix"], 0),
    lfo1_sync: choice("Sync", "LFO 1", SYNCS, 0),
    lfo1_rate: log("Rate", "LFO 1", 0.05, 100.0, 5.0, "Hz"),
    lfo1_amount: lin("Amount", "LFO 1", 0.0, 1.0, 0.0, ""),
    lfo2_to: choice("To", "LFO 2", &["osc 1 and 2", "phase", "freq 2", "amp"], 0),
    lfo2_rate: log("Rate", "LFO 2", 0.05, 100.0, 4.0, "Hz"),
    lfo2_delay: log("Delay", "LFO 2", 0.001, 5.0, 0.001, "s"),
    lfo2_kbd: lin("Keyboard", "LFO 2", 0.0, 1.0, 0.0, ""),
    lfo2_amount: lin("Amount", "LFO 2", 0.0, 1.0, 0.0, ""),
    v_amp: lin("Amp", "Velocity", -1.0, 1.0, 0.7, ""),
    v_fm: lin("FM", "Velocity", -1.0, 1.0, 0.0, ""),
    v_mod: lin("Mod env", "Velocity", -1.0, 1.0, 0.0, ""),
    v_phase: lin("Phase", "Velocity", -1.0, 1.0, 0.0, ""),
    v_freq2: lin("Freq 2", "Velocity", -1.0, 1.0, 0.0, ""),
    v_env: lin("Filter env", "Velocity", -1.0, 1.0, 0.0, ""),
    v_decay: lin("Filter dec", "Velocity", -1.0, 1.0, 0.0, ""),
    v_mix: lin("Mix", "Velocity", -1.0, 1.0, 0.0, ""),
    v_attack: lin("Attack", "Velocity", -1.0, 1.0, 0.0, ""),
    wheel: lin("Wheel", "Wheel", 0.0, 1.0, 0.0, ""),
    w_cutoff: lin("Freq", "Wheel", -1.0, 1.0, 0.0, ""),
    w_reso: lin("Reso", "Wheel", -1.0, 1.0, 0.0, ""),
    w_lfo: lin("LFO 1", "Wheel", -1.0, 1.0, 0.3, ""),
    w_phase: lin("Phase", "Wheel", -1.0, 1.0, 0.0, ""),
    w_fm: lin("FM", "Wheel", -1.0, 1.0, 0.0, ""),
    x_cutoff: lin("Freq", "Pressure", -1.0, 1.0, 0.0, ""),
    x_lfo: lin("LFO 1", "Pressure", -1.0, 1.0, 0.0, ""),
    x_pitch: lin("Pitch", "Pressure", -1.0, 1.0, 0.0, ""),
    x_fm: lin("FM", "Pressure", -1.0, 1.0, 0.0, ""),
    x_amp: lin("Amp", "Pressure", -1.0, 1.0, 0.0, ""),
    voices: whole("Voices", "Play", 1.0, VOICES as f32, 8.0, ""),
    legato: choice("Keys", "Play", &["retrig", "legato"], 0),
    porta: log("Slide", "Play", 0.001, 2.0, 0.001, "s"),
    range: whole("Bend", "Play", 0.0, 24.0, 2.0, "st"),
    level: lin("Level", "Play", -60.0, 6.0, -6.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Pulse lead", group: "Leads", params: "phase_mode1=subtract phase1=0.5 lfo2_to=phase lfo2_amount=0.3 lfo2_rate=1.2 cutoff=1800 env=2.5 f_sustain=0.4 voices=1 legato=legato porta=0.06" },
    Preset { name: "Sync scream", group: "Leads", params: "phase_mode1=subtract phase1=0.2 osc2=on oct2=1 phase_mode2=multiply phase2=0.3 m_to=phase m_amount=0.7 m_decay=1.2 cutoff=5000 env=1 voices=1 porta=0.03" },
    Preset { name: "Acid", group: "Basses", params: "oct1=-1 cutoff=220 reso=0.75 env=4 f_decay=0.22 f_sustain=0 a_sustain=0.6 voices=1 legato=legato porta=0.05 v_env=0.5" },
    Preset { name: "Rubber bass", group: "Basses", params: "wave1=bass oct1=-1 osc2=on wave2=square oct2=-2 mix=0.35 cutoff=350 reso=0.35 env=3 f_decay=0.3 f_sustain=0.1 a_decay=0.8 a_sustain=0.3 voices=1" },
    Preset { name: "Growl bass", group: "Basses", params: "wave1=saw oct1=-1 osc2=on wave2=sine oct2=-1 fm=0.35 mix=0.1 filter=lp12 cutoff=500 reso=0.4 env=2.5 filter2=on link=on cutoff2=2500 lfo1_to=fm lfo1_amount=0.2 lfo1_sync=1/8 voices=1" },
    Preset { name: "Wide strings", group: "Pads", params: "wave1=strings_1 osc2=on wave2=strings_2 cent1=-7 cent2=7 phase_mode1=subtract phase1=0.4 lfo2_to=phase lfo2_amount=0.35 lfo2_rate=0.6 cutoff=3500 env=0.8 f_attack=0.6 a_attack=0.5 a_sustain=0.9 a_release=1.2 voices=16" },
    Preset { name: "Soft brass", group: "Pads", params: "wave1=brass osc2=on wave2=muted_brass cent1=-5 cent2=5 cutoff=500 env=3 f_attack=0.12 f_decay=0.8 f_sustain=0.6 a_attack=0.05 a_release=0.3 v_env=0.5 voices=12" },
    Preset { name: "Voices", group: "Pads", params: "wave1=voice osc2=on wave2=voice cent1=-9 cent2=8 filter=bp12 cutoff=1100 reso=0.2 env=0 filter2=on cutoff2=5000 a_attack=0.4 a_release=1.5 lfo2_amount=0.08 lfo2_rate=5 lfo2_delay=0.6 voices=16" },
    Preset { name: "Electric piano", group: "Keys", params: "wave1=sine osc2=on wave2=sine oct2=3 semi2=2 kbd2=on fm=0.2 mix=0 filter=lp12 cutoff=8000 env=0 a_decay=4 a_sustain=0 a_release=0.4 m_to=fm m_amount=0.35 m_decay=0.6 v_fm=0.4 voices=16" },
    Preset { name: "Drawbars", group: "Keys", params: "wave1=organ osc2=on wave2=bright_organ mix=0.3 cutoff=9000 env=0 a_sustain=1 a_release=0.03 lfo1_rate=6 lfo1_amount=0.02 v_amp=0 voices=16" },
    Preset { name: "Glass bell", group: "Keys", params: "wave1=bell_1 osc2=on wave2=sine oct2=1 semi2=7 ring=on mix=0.35 cutoff=12000 env=0 a_decay=5 a_sustain=0 a_release=3 voices=16" },
    Preset { name: "Noise sweep", group: "Effects", params: "noise=on noise_level=1 mix=1 filter=bp12 cutoff=300 reso=0.6 env=6 f_attack=4 f_decay=4 a_attack=0.5 a_release=3 voices=2 level=3" },
];

pub static SPEC: Spec = Spec {
    kind: "twin",
    title: "Twin Filter Synth",
    about: "Subtractive synthesizer with 32 waves, frequency and ring modulation, two filters in a row and three envelopes. `phase_mode` makes a second copy of the wave of an oscillator, moved by `phase`, and subtracts it (from a saw it makes a pulse, whose width is `phase`) or multiplies it (sounds of hard sync); with the mod envelope or an LFO to phase, it moves. In `fm`, oscillator 2, or the noise if it is off, moves the pitch of 1: turn `mix` to 0 to hear only the result. `ring` puts the product of both in the place of oscillator 2. With `link`, filter 2 follows filter 1. The groups Velocity, Wheel and Pressure say what each one moves. `kbd1` off leaves its pitch the same in all the keys, for drums and odd tones.",
    color: [122, 52, 44],
    params: PARAMS,
    inputs: &[cv("cutoff_cv"), cv("pitch_cv"), cv("fm_cv"), cv("phase_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Twice::LATE,
    plugin: None,
    build: |_| {
        std::sync::LazyLock::force(&WAVES);
        Box::new(Twin { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32)).collect(), lfo: Slow::new(5), twice: Twice::default(), level: Ramp::default() })
    },
};

struct Voice {
    phase: [f64; 2],
    amp: Adsr,
    env: Adsr,
    modulation: Adsr,
    slow: Slow,
    /// Seconds since it started.
    time: f64,
    noise: Noise,
    dark: f64,
    filters: [Svf; 3],
    /// What the pitch of oscillator 1 was pushed by, smoothed.
    loud: f64,
}

impl Voice {
    fn new(i: u32) -> Self {
        Voice { phase: [0.0; 2], amp: Adsr::default(), env: Adsr::default(), modulation: Adsr::default(), slow: Slow::new(i + 40), time: 0.0, noise: Noise::new(i * 77 + 3), dark: 0.0, filters: Default::default(), loud: 0.0 }
    }
}

struct Twin {
    keys: Keys,
    voices: Vec<Voice>,
    lfo: Slow,
    twice: Twice,
    level: Ramp,
}

/// An oscillator with its copy.
fn sound(wave: &Cycle, mip: usize, phase: f64, mode: usize, apart: f64) -> f64 {
    let x = wave.read(mip, phase);
    match mode {
        0 => x,
        1 => x * wave.read(mip, wrap(phase + apart)) * 1.4,
        _ => x - wave.read(mip, wrap(phase + apart)),
    }
}

impl Processor for Twin {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let on = |i: P| p[i as usize] > 0.5;
        let fast = cx.sr * 2.0;
        let wheel = (g(P::wheel) + cx.wheel).min(1.0);
        let press = cx.pressure;
        let legato = if on(P::legato) { Mode::Legato } else { Mode::Retrig };
        let slow = self.lfo.follow(g(P::lfo1) as usize, g(P::lfo1_sync), g(P::lfo1_rate), cx);
        let slow = slow * (g(P::lfo1_amount) + wheel * g(P::w_lfo) + press * g(P::x_lfo)).clamp(0.0, 1.0);
        let lfo_to = g(P::lfo1_to) as usize;
        let to = |n: usize| if lfo_to == n { slow } else { 0.0 };
        let bend = inputs.cv(1) + cx.bend * g(P::range) / 2.0 + press * g(P::x_pitch) * 12.0;
        let waves = [&WAVES[g(P::wave1) as usize], &WAVES[g(P::wave2) as usize]];
        let tune = [g(P::oct1) * 12.0 + g(P::semi1) + g(P::cent1) / 100.0, g(P::oct2) * 12.0 + g(P::semi2) + g(P::cent2) / 100.0];
        let modes = [g(P::phase_mode1) as usize, g(P::phase_mode2) as usize];
        let noisy = if on(P::noise) { g(P::noise_level) } else { 0.0 };
        let two = on(P::osc2);
        let ring = on(P::ring) && two;
        let env = adsr(&p[P::f_attack as usize..], fast);
        let amp = adsr(&p[P::a_attack as usize..], fast);
        let modulation = adsr(&p[P::m_attack as usize..], cx.sr / PART as f64);
        let dark = pole(1.0 / (std::f64::consts::TAU * 40.0 * 500f64.powf(g(P::noise_color))), fast);
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let voices = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], g(P::voices) as usize, legato, |i| voices[i].amp.level) {
                    let v = &mut voices[i];
                    if v.amp.level < 1e-4 {
                        (v.phase, v.filters, v.loud) = ([0.0; 2], Default::default(), 0.0);
                    }
                    v.time = 0.0;
                    v.slow.phase = 0.0;
                    v.amp.trigger();
                    v.env.trigger();
                    v.modulation.trigger();
                }
                next += 1;
            }
            self.keys.slide(g(P::porta), cx.sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if !key.gate && v.amp.level < 1e-5 {
                    continue;
                }
                let vel = key.vel;
                // the velocity moves from the middle
                let hard = |amount: P| g(amount) * vel;
                v.time += PART as f64 / cx.sr;
                let rate = g(P::lfo2_rate) * (g(P::lfo2_kbd) * (key.pitch - 60.0) / 12.0).exp2();
                let late = ((v.time - g(P::lfo2_delay)) / (g(P::lfo2_delay) * 0.5).max(0.005)).clamp(0.0, 1.0);
                let own = v.slow.tick(0, (rate * PART as f64 / cx.sr).min(0.5)) * g(P::lfo2_amount) * late;
                let own = |n: usize| if g(P::lfo2_to) as usize == n { own } else { 0.0 };
                let third = v.modulation.tick(key.gate, &modulation) * (g(P::m_amount) + hard(P::v_mod)).clamp(-1.0, 1.0);
                let third = |n: usize| if g(P::m_to) as usize == n { third } else { 0.0 };

                let track = |which: P| if on(which) { key.pitch } else { 60.0 };
                let slide = |x: f64| x * x.abs() * 48.0;
                let pitch = [
                    track(P::kbd1) + tune[0] + bend + slide(third(0)) + slide(to(0)) + slide(own(0)),
                    track(P::kbd2) + tune[1] + bend + slide(third(1)) + slide(to(0)) + slide(to(1)) + slide(own(0)),
                ];
                let dt = pitch.map(|p| (hertz(p) / fast).min(0.24));
                let fm = (g(P::fm) + hard(P::v_fm) + wheel * g(P::w_fm) + press * g(P::x_fm) + third(3) + to(3) + inputs.cv(2)).clamp(0.0, 1.0);
                let fm = fm * fm * 8.0;
                let apart = third(4) + to(4) * 0.5 + own(1) * 0.5 + hard(P::v_phase) + wheel * g(P::w_phase) + inputs.cv(3);
                let apart = [g(P::phase1), g(P::phase2)].map(|a| (a + apart).clamp(0.0, 1.0) * 0.999);
                let mix = (g(P::mix) + third(2) + to(5) * 0.5 + hard(P::v_mix)).clamp(0.0, 1.0);
                let gains = [(1.0 - mix).min(0.5) * 2.0, mix.min(0.5) * 2.0];
                // what is moved in frequency has more harmonics
                let mips = [Cycle::mip(dt[0] * (1.0 + fm), 0.7), Cycle::mip(dt[1], 0.7)];

                let coef = AdsrCoef { decay: (env.decay * (-3.0 * hard(P::v_decay)).exp2()).min(1.0), ..env };
                let octaves = v.env.level * (g(P::env) + 8.0 * hard(P::v_env)) + (key.pitch - 60.0) / 12.0 * g(P::kbd) + to(2) * 4.0 + inputs.cv(0) * 4.0 + wheel * g(P::w_cutoff) * 6.0 + press * g(P::x_cutoff) * 6.0;
                let cutoff = (g(P::cutoff) * octaves.exp2()).clamp(20.0, 19000.0);
                let reso = (g(P::reso) + wheel * g(P::w_reso)).clamp(0.0, 1.0);
                let q = 0.6 * 30f64.powf(reso);
                let first = SvfCoef::new(cutoff, q, fast);
                let flat = SvfCoef::new(cutoff, 0.6, fast);
                let more = (third(5) + own(2) + hard(P::v_freq2)) * 5.0 + if on(P::link) { (cutoff / g(P::cutoff)).log2() } else { 0.0 };
                let second = SvfCoef::new((g(P::cutoff2) * more.exp2()).clamp(20.0, 19000.0), 0.6 * 30f64.powf(g(P::reso2)), fast);
                let kind = g(P::filter) as usize;
                let loud = 0.3 * (1.0 - g(P::v_amp).abs() + g(P::v_amp).abs() * if g(P::v_amp) >= 0.0 { vel } else { 1.0 - vel });
                let loud = loud * (1.0 + own(3)) * (1.0 + press * g(P::x_amp));
                let attack = AdsrCoef { attack: (amp.attack * (-4.0 * hard(P::v_attack)).exp2()).min(1.0), ..amp };
                let burst = noisy * (-v.time * 4.0 / g(P::noise_decay)).exp() * if g(P::noise_decay) > 19.0 { (v.time * 4.0 / g(P::noise_decay)).exp() } else { 1.0 };
                let bright = 1.0 / (0.15 + g(P::noise_color));
                let step = (loud - v.loud) / (PART * 2) as f64;
                for i in from * 2..(from + PART) * 2 {
                    let mut b = if two { sound(waves[1], mips[1], v.phase[1], modes[1], apart[1]) } else { 0.0 };
                    v.phase[1] = wrap(v.phase[1] + dt[1]);
                    if noisy > 0.0 {
                        v.dark += (v.noise.tick() - v.dark) * dark;
                        b += v.dark * bright * burst;
                    }
                    let a = sound(waves[0], mips[0], v.phase[0], modes[0], apart[0]);
                    v.phase[0] = wrap(v.phase[0] + dt[0] * (1.0 + fm * b));
                    let b = if ring { a * b } else { b };
                    let x = a * gains[0] + b * gains[1];
                    v.env.tick(key.gate, &coef);
                    let [f1, f2, f3] = &mut v.filters;
                    let y = match kind {
                        0 => {
                            let (low, _, high) = f1.tick(x, &first);
                            low + high
                        }
                        1 => f1.tick(x, &first).2,
                        2 => f1.tick(x, &first).1 / q.max(1.0).sqrt(),
                        3 => f1.tick(x, &first).0,
                        _ => f2.tick(f1.tick(x, &flat).0, &first).0,
                    };
                    let y = if on(P::filter2) { f3.tick(y, &second).0 } else { y };
                    v.loud += step;
                    let y = (y * 0.4).tanh() * 2.5 * v.amp.tick(key.gate, &attack) * v.loud;
                    fine[0][i] += y;
                }
            }
        }
        let [l, _] = self.twice.down(&fine);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (l[i] * level, l[i] * level);
        }
    }
}

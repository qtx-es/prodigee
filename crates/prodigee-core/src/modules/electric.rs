use super::voices::*;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const VOICES: usize = 24;

crate::params! {
    model: choice("Model", "Keys", &["tines", "reeds", "strings", "small tines"], 0),
    hard: lin("Hammer", "Keys", 0.0, 1.0, 0.45, ""),
    bell: lin("Bell", "Keys", 0.0, 1.0, 0.5, ""),
    decay: log("Decay", "Keys", 0.1, 4.0, 1.0, "x"),
    release: log("Release", "Keys", 0.01, 5.0, 0.12, "s"),
    thump: lin("Noises", "Keys", 0.0, 1.0, 0.25, ""),
    vel: lin("Velocity", "Keys", 0.0, 1.0, 0.7, ""),
    age: lin("Age", "Keys", 0.0, 1.0, 0.15, ""),
    place: lin("Place", "Pickup", 0.0, 1.0, 0.35, ""),
    bark: lin("Bark", "Pickup", 0.0, 1.0, 0.45, ""),
    low: lin("Bass", "Amp", -12.0, 12.0, 0.0, "dB"),
    high: lin("Treble", "Amp", -12.0, 12.0, 0.0, "dB"),
    drive: lin("Drive", "Amp", 0.0, 1.0, 0.1, ""),
    t_depth: lin("Tremolo", "Amp", 0.0, 1.0, 0.0, ""),
    t_rate: log("Rate", "Amp", 0.3, 12.0, 4.5, "Hz"),
    t_way: choice("Kind", "Amp", &["side to side", "both", "square"], 0),
    chorus: lin("Chorus", "Output", 0.0, 1.0, 0.0, ""),
    hall: lin("Hall", "Output", 0.0, 1.0, 0.0, ""),
    range: whole("Bend", "Output", 0.0, 24.0, 2.0, "st"),
    level: lin("Level", "Output", -60.0, 6.0, -6.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Suitcase", group: "Tines", params: "t_depth=0.55 t_rate=4.2 low=2 bark=0.4 hall=0.12" },
    Preset { name: "Stage", group: "Tines", params: "hard=0.6 bell=0.65 bark=0.55 high=3 drive=0.2" },
    Preset { name: "Dyno", group: "Tines", params: "hard=0.8 bell=1 bark=0.35 place=0.6 high=7 low=-3 chorus=0.6" },
    Preset { name: "Neo soul", group: "Tines", params: "hard=0.25 bell=0.3 bark=0.6 high=-4 low=2 drive=0.35 t_depth=0.3 t_rate=3 age=0.35" },
    Preset { name: "Night club", group: "Tines", params: "hard=0.35 bell=0.4 bark=0.5 chorus=0.4 hall=0.3 release=0.3" },
    Preset { name: "Under a fuzz", group: "Tines", params: "hard=0.9 bell=0.35 bark=1 high=8 low=-4 thump=0.4 release=0.03" },
    Preset { name: "Small and round", group: "Tines", params: "model=small_tines hard=0.4 bark=0.3 t_depth=0.4 t_way=both" },
    Preset { name: "Reed piano", group: "Reeds", params: "model=reeds hard=0.5 bark=0.55 t_depth=0.35 t_rate=5.6 t_way=both" },
    Preset { name: "Super reeds", group: "Reeds", params: "model=reeds hard=0.75 bark=0.9 drive=0.55 high=2 t_depth=0.5 t_way=both level=-9" },
    Preset { name: "Funky strings", group: "Strings", params: "model=strings hard=0.8 place=0.2 bark=0.3 release=0.03 thump=0.4 high=3" },
    Preset { name: "Superstition", group: "Strings", params: "model=strings hard=0.95 place=0.05 decay=0.5 drive=0.4 release=0.02 thump=0.6 low=-3 high=4" },
    Preset { name: "Soft strings", group: "Strings", params: "model=strings hard=0.3 place=0.8 high=-3 release=0.08 chorus=0.3" },
];

pub static SPEC: Spec = Spec {
    kind: "electric",
    title: "Electric Piano",
    about: "The electric pianos by calculation: `tines`, whose hammers hit a small bar tuned with another one; `reeds`, brighter and with more bite; `strings`, hit and stopped at once, for funk; and `small tines`, round and simple. What vibrates is heard by a pickup that is not a straight line: `bark` is how near it is, and so how much a hard key growls while a soft one stays clean, and `place` where it is, from the middle, with more second harmonic, to the side (in the strings, which pickup). `bell` is the high part of the hit. `thump` are the noises of the hammer and of the key when it is let go. The tremolo goes from one side to the other as in the ones with speakers.",
    color: [120, 44, 40],
    params: PARAMS,
    inputs: &[cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Twice::LATE,
    plugin: None,
    build: |sr| Box::new(Electric { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), twice: Twice::default(), shelves: Default::default(), turn: 0.0, square: 1.0, tail: Tail::new(sr), hall: Hall::new(sr), level: Ramp::default() }),
};

/// Partials: ratio, how much with a soft and with a hard hammer, and seconds.
type Partial = [f64; 4];
const TINES: [Partial; 4] = [[1.0, 1.0, 1.0, 7.0], [2.0, 0.02, 0.03, 3.0], [6.27, 0.02, 0.22, 0.9], [17.55, 0.0, 0.09, 0.25]];
const REEDS: [Partial; 4] = [[1.0, 1.0, 1.0, 3.2], [2.01, 0.03, 0.08, 1.4], [6.3, 0.03, 0.12, 0.35], [15.5, 0.0, 0.05, 0.12]];
const SMALL: [Partial; 4] = [[1.0, 1.0, 1.0, 4.0], [3.0, 0.01, 0.06, 1.2], [6.8, 0.01, 0.07, 0.3], [13.0, 0.0, 0.02, 0.1]];

#[derive(Clone, Copy, Default)]
struct Ring {
    re: f64,
    im: f64,
    cos: f64,
    sin: f64,
    r: f64,
}

struct Voice {
    rings: [Ring; 4],
    /// What the pickup heard last.
    last: f64,
    line: Delay,
    dark: f64,
    loud: f64,
    env: f64,
    noise: Noise,
    burst: f64,
    thud: Svf,
    strike: f64,
    step: f64,
    was: bool,
    off: f64,
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        let mut noise = Noise::new(i * 613 + 5);
        let off = (0..4).map(|_| noise.tick()).last().unwrap();
        Voice { rings: Default::default(), last: 0.0, line: Delay::new((sr * 2.0 / 14.0) as usize), dark: 0.0, loud: 0.0, env: 0.0, noise, burst: 0.0, thud: Svf::default(), strike: 1.0, step: 0.0, was: false, off }
    }
}

struct Electric {
    keys: Keys,
    voices: Vec<Voice>,
    twice: Twice,
    shelves: [[BiquadState; 2]; 2],
    turn: f64,
    square: f64,
    tail: Tail,
    hall: Hall,
    level: Ramp,
}

impl Processor for Electric {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let fast = sr * 2.0;
        let model = g(P::model) as usize;
        let table = [&TINES, &REEDS, &TINES, &SMALL][model];
        let bend = inputs.cv(0) + cx.bend * g(P::range) / 2.0;
        let bark = g(P::bark);
        // how much of the field of the pickup the bar goes through
        let reach = 0.12 + 1.5 * bark * bark;
        let aside = [0.75 - 0.6 * g(P::place), 0.35 + 0.45 * (1.0 - g(P::place)), 0.0, 0.5][model];
        let free = pole(g(P::release) / 3.0, fast);
        let thud = SvfCoef::new(if model == 2 { 1800.0 } else { 260.0 }, 1.2, fast);
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let voices = &mut self.voices;
                let e = cx.notes[next];
                if let Some(i) = self.keys.hear(&e, VOICES, Mode::Retrig, |i| voices[i].env * voices[i].loud) {
                    let v = &mut voices[i];
                    let vel = 1.0 - g(P::vel) * (1.0 - e.vel);
                    let hard = (g(P::hard) * 0.7 + (vel - 0.6) * 0.8).clamp(0.0, 1.0);
                    if v.env * v.loud < 1e-4 {
                        v.rings = Default::default();
                        v.line.clear();
                        (v.dark, v.last) = (0.0, 0.0);
                    }
                    let high = ((e.pitch as f64 - 60.0) / 12.0).max(-2.0);
                    for (n, ring) in v.rings.iter_mut().enumerate() {
                        let [_, soft, loud, _] = table[n];
                        // the short bars have less left over their note
                        let much = (soft + (loud - soft) * hard) * if n > 1 { g(P::bell) * 2.0 * (-0.45 * high).exp2().min(2.0) } else { 1.0 };
                        ring.im += much * vel * vel;
                    }
                    v.burst = vel * vel;
                    (v.strike, v.step) = (0.0, 1.0 / (fast * 0.0035 * 0.06f64.powf(hard)));
                    (v.env, v.loud) = (1.0, vel);
                }
                next += 1;
            }
            self.keys.slide(0.0, sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if v.env * v.loud < 1e-5 {
                    continue;
                }
                let let_go = v.was && !key.gate;
                v.was = key.gate;
                if let_go {
                    // the damper falls on it
                    v.burst = 0.35 * v.loud;
                }
                let freq = hertz(key.pitch + bend + v.off * g(P::age) * 0.15);
                let shorter = ((60.0 - key.pitch) / 24.0).exp2().clamp(0.15, 2.0) * g(P::decay);
                let release = if key.gate { 0.0 } else { free };
                let hum = pole(0.02, fast);
                if model == 2 {
                    let k = 1.0 - (-TAU * (freq * 14.0 + 2500.0).min(fast * 0.4) / fast).exp();
                    let w = TAU * freq / fast;
                    let (re, im) = (1.0 - (1.0 - k) * w.cos(), (1.0 - k) * w.sin());
                    let delay = (fast / freq - im.atan2(re) / w - 1.0).max(1.0);
                    let gain = (10f64.powf(-3.0 / (freq * 5.0 * shorter)) * re.hypot(im) / k).min(0.9999);
                    // two pickups, one under the string and the other near its end
                    let (near, far) = (0.08, 0.31);
                    let mix = g(P::place);
                    for i in from * 2..(from + PART) * 2 {
                        let y = v.line.read_smooth(delay);
                        let a = y - v.line.read(delay * near);
                        let b = y - v.line.read(delay * far);
                        v.dark += (y - v.dark) * k;
                        let mut x = 0.0;
                        if v.strike < 1.0 {
                            let bump = 0.5 - 0.5 * (v.strike * TAU).cos();
                            x = bump * v.step.sqrt() * v.loud * v.loud * (7.0 + 3.0 * v.noise.tick() * g(P::bell));
                            v.strike += v.step;
                        }
                        v.line.push(x + v.dark * gain);
                        v.env -= v.env * release;
                        v.burst -= v.burst * hum;
                        let noise = v.thud.tick(v.noise.tick() * v.burst, &thud).1 * g(P::thump) * 0.25;
                        let y = a * (1.0 - mix) + b * mix;
                        let y = y * (1.0 + bark * 0.6 * y);
                        fine[0][i] += y * v.env * 0.9 + noise;
                    }
                    // without energy there is no sound, even if the key is down
                    v.loud *= 10f64.powf(-3.0 * PART as f64 / (sr * 7.0 * shorter));
                    continue;
                }
                for (ring, [ratio, _, _, seconds]) in v.rings.iter_mut().zip(table) {
                    let f = freq * ratio;
                    ring.r = if f < sr * 0.45 { 10f64.powf(-3.0 / (seconds * shorter * fast)) } else { 0.0 };
                    let (sin, cos) = (TAU * f / fast).sin_cos();
                    (ring.sin, ring.cos) = (sin * ring.r, cos * ring.r);
                }
                // the swing is wider in the low ones, and what it induces goes with how fast it is
                let speed = fast / (TAU * freq);
                let wide = reach * ((60.0 - key.pitch) / 48.0).exp2();
                for i in from * 2..(from + PART) * 2 {
                    let mut x = 0.0;
                    for ring in &mut v.rings {
                        let re = ring.re * ring.cos - ring.im * ring.sin;
                        ring.im = ring.re * ring.sin + ring.im * ring.cos;
                        ring.re = re;
                        x += re;
                    }
                    let y = if model == 1 {
                        // a plate that is charged: the nearer, the more
                        let gap = 1.0 / (1.0 + 0.8 * aside);
                        1.0 / (1.0 - (x * wide * gap * 0.55).clamp(-0.9, 0.78)) - 1.0
                    } else {
                        let d = x * wide - aside;
                        1.0 / (1.0 + 2.2 * d * d)
                    };
                    let heard = (y - v.last) * speed / wide;
                    v.last = y;
                    v.env -= v.env * release;
                    v.burst -= v.burst * hum;
                    let noise = v.thud.tick(v.noise.tick() * v.burst, &thud).1 * g(P::thump) * 0.35;
                    let start = if v.strike < 1.0 { v.strike += v.step; v.strike.min(1.0) } else { 1.0 };
                    fine[0][i] += heard * v.env * start * if model == 1 { 0.8 } else { 0.32 } + noise;
                }
                v.loud = v.loud.min(v.rings.iter().map(|r| r.re.hypot(r.im)).sum::<f64>());
            }
        }
        let [x, _] = self.twice.down(&fine);
        let shelves = [Biquad::shelf(1.0, 220.0, g(P::low), sr), Biquad::shelf(-1.0, 2200.0, g(P::high), sr)];
        let drive = 1.0 + 9.0 * g(P::drive).powi(2);
        let depth = g(P::t_depth);
        let mut both = [[0.0; BLOCK]; 2];
        for i in 0..BLOCK {
            let mut y = x[i];
            for (shelf, state) in shelves.iter().zip(&mut self.shelves[0]) {
                y = shelf.tick(state, y);
            }
            // both halves of a valve are not the same
            let y = ((y * drive + 0.1).tanh() - 0.1f64.tanh()) / drive.powf(0.7);
            self.turn = (self.turn + g(P::t_rate) / sr).fract();
            let wave = sine(self.turn);
            self.square += (wave.signum() - self.square) * 0.004;
            let [l, r] = match g(P::t_way) as usize {
                0 => [wave, -wave],
                1 => [wave; 2],
                _ => [self.square, -self.square],
            };
            (both[0][i], both[1][i]) = (y * (1.0 - depth * (0.5 - 0.5 * l)), y * (1.0 - depth * (0.5 - 0.5 * r)));
        }
        if g(P::chorus) > 0.0 {
            self.tail.chorus(&mut both, 0.8, g(P::chorus), sr);
        }
        let hall = g(P::hall);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = [both[0][i], both[1][i]];
            let wet = if hall > 0.0 { self.hall.tick(x, 0.4 + hall * 0.6) } else { [0.0; 2] };
            (out[0].l[i], out[0].r[i]) = ((x[0] + wet[0] * hall * 0.6) * level, (x[1] + wet[1] * hall * 0.6) * level);
        }
    }
}

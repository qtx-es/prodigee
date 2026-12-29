use super::voices::*;
use super::circuits::pan;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const VOICES: usize = 8;
const PLAYERS: usize = 6;
const BODIES: &[&str] = &["violin", "viola", "cello", "double bass", "no wood"];
const BOWS: &[&str] = &["long", "short", "thrown", "tremolo", "plucked", "wood"];

crate::params! {
    body: choice("Instrument", "Instrument", BODIES, 2),
    players: whole("Players", "Instrument", 1.0, PLAYERS as f32, 1.0, ""),
    apart: lin("Apart", "Instrument", 0.0, 1.0, 0.5, ""),
    wood: lin("Wood", "Instrument", 0.0, 1.0, 0.7, ""),
    mute: lin("Mute", "Instrument", 0.0, 1.0, 0.0, ""),
    ring: log("Rings", "Instrument", 0.05, 8.0, 1.2, "s"),
    bow: choice("Bow", "Right hand", BOWS, 0),
    press: lin("Weight", "Right hand", 0.0, 1.0, 0.5, ""),
    place: lin("Place", "Right hand", 0.04, 0.3, 0.12, ""),
    speed: lin("Speed", "Right hand", 0.1, 1.0, 0.6, ""),
    hair: lin("Hair", "Right hand", 0.0, 1.0, 0.3, ""),
    vel: lin("Velocity", "Right hand", 0.0, 1.0, 0.6, ""),
    attack: log("Attack", "Right hand", 0.005, 4.0, 0.06, "s"),
    release: log("Release", "Right hand", 0.01, 4.0, 0.12, "s"),
    shake: log("Tremolo", "Right hand", 2.0, 20.0, 11.0, "Hz"),
    vibrato: lin("Vibrato", "Left hand", 0.0, 1.0, 0.35, ""),
    v_rate: lin("Rate", "Left hand", 3.0, 8.0, 5.4, "Hz"),
    v_late: log("Comes after", "Left hand", 0.01, 3.0, 0.35, "s"),
    nerves: lin("Nerves", "Left hand", 0.0, 1.0, 0.25, ""),
    glide: log("Slide", "Left hand", 0.001, 2.0, 0.02, "s"),
    mode: choice("Mode", "Left hand", MODES, 0),
    bend: whole("Bend", "Left hand", 0.0, 24.0, 2.0, "st"),
    w_vibrato: lin("Wheel > vibrato", "Left hand", 0.0, 1.0, 0.4, ""),
    low: lin("Low", "Output", -12.0, 12.0, 0.0, "dB"),
    high: lin("High", "Output", -12.0, 12.0, 0.0, "dB"),
    hall: lin("Hall", "Output", 0.0, 1.0, 0.25, ""),
    level: lin("Level", "Output", -60.0, 12.0, -3.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "rosin",
    title: "Rosin",
    about: "Bowed strings, calculated: the hair catches the string and lets it go once in each turn, and from there come the attack that scratches, the weight and the whistle. Nothing is recorded, so everything can be moved while it sounds: `weight` and `speed` of the bow, its `place` (near the bridge it is glass, over the fingers it is a flute), the vibrato, the `players` that never agree. `bow` is how it is played: `long`, `short`, `thrown` jumps by itself, `tremolo`, `plucked` with a finger, `wood` hits with the stick. The cable `bow_cv` moves the weight and the speed, as an expression pedal. For an orchestra that was recorded there is the library.",
    color: [116, 60, 30],
    params: PARAMS,
    inputs: &[cv("bow_cv"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Twice::LATE,
    plugin: None,
    build: |sr| Box::new(Rosin { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), twice: Twice::default(), boxes: Default::default(), still: Default::default(), tilt: Default::default(), hall: Hall::new(sr), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Cello alone", group: "Solo", params: "body=cello vibrato=0.4 hall=0.3" },
    Preset { name: "Violin alone", group: "Solo", params: "body=violin vibrato=0.45 speed=0.7 place=0.11 mode=legato glide=0.03 hall=0.35" },
    Preset { name: "Viola at dusk", group: "Solo", params: "body=viola press=0.4 place=0.16 mute=0.5 vibrato=0.3 v_late=0.6 attack=0.15 hall=0.45" },
    Preset { name: "Six cellos", group: "Sections", params: "body=cello players=6 apart=0.8 attack=0.12 release=0.3 vibrato=0.35 hall=0.45 level=-5" },
    Preset { name: "Small orchestra", group: "Sections", params: "body=viola players=5 apart=1 press=0.45 attack=0.2 release=0.4 nerves=0.4 hall=0.6 level=-6" },
    Preset { name: "Short and angry", group: "Rhythm", params: "body=cello bow=short press=0.75 speed=0.9 players=4 apart=0.7 hall=0.25 level=5" },
    Preset { name: "The bow jumps", group: "Rhythm", params: "body=violin bow=thrown players=4 apart=0.7 press=0.5 ring=0.5 hall=0.4 level=9" },
    Preset { name: "Something is coming", group: "Rhythm", params: "body=double_bass bow=tremolo players=4 apart=0.8 press=0.6 attack=0.8 hall=0.5 level=5" },
    Preset { name: "With the fingers", group: "Plucked", params: "body=double_bass bow=plucked ring=1.5 place=0.2 hall=0.15 level=8" },
    Preset { name: "All with the fingers", group: "Plucked", params: "body=viola bow=plucked players=5 apart=0.9 ring=0.7 place=0.16 hall=0.4 level=6" },
    Preset { name: "Glass at the bridge", group: "Strange", params: "body=violin place=0.045 press=0.25 speed=0.9 hair=0.8 players=3 hall=0.6 level=-6" },
    Preset { name: "Door of the cellar", group: "Strange", params: "body=no_wood press=1 speed=0.15 place=0.2 vibrato=0 nerves=0.8 hall=0.5 level=6" },
];

/// Where the wood of each one rings: frequency, how sharp and how much.
const WOOD: [[(f64, f64, f64); 8]; 4] = [
    [(275.0, 14.0, 0.9), (460.0, 15.0, 1.1), (550.0, 18.0, 1.0), (850.0, 9.0, 0.5), (1150.0, 8.0, 0.5), (1700.0, 5.0, 0.5), (2500.0, 2.2, 1.1), (3300.0, 2.5, 0.7)],
    [(220.0, 13.0, 0.9), (370.0, 14.0, 1.1), (430.0, 16.0, 0.9), (680.0, 8.0, 0.5), (950.0, 7.0, 0.6), (1400.0, 5.0, 0.6), (2000.0, 2.2, 0.9), (2900.0, 2.5, 0.5)],
    [(98.0, 11.0, 1.0), (176.0, 13.0, 1.1), (203.0, 14.0, 0.8), (320.0, 8.0, 0.5), (470.0, 7.0, 0.5), (720.0, 5.0, 0.6), (1200.0, 2.2, 0.8), (2100.0, 2.2, 0.5)],
    [(60.0, 10.0, 1.0), (98.0, 11.0, 1.1), (135.0, 10.0, 0.7), (220.0, 7.0, 0.5), (330.0, 6.0, 0.5), (520.0, 4.0, 0.6), (850.0, 2.2, 0.7), (1500.0, 2.2, 0.4)],
];

/// A line as long as the lowest string, that is read between its samples.
struct Rail {
    ring: Vec<f64>,
    at: usize,
}

impl Rail {
    fn new(sr: f64) -> Self {
        Rail { ring: vec![0.0; ((sr / 12.0) as usize).next_power_of_two()], at: 0 }
    }

    #[inline]
    fn push(&mut self, x: f64) {
        self.at = (self.at + 1) & (self.ring.len() - 1);
        self.ring[self.at] = x;
    }

    /// `late` is at least 1: what was given then. Four points and a cubic.
    #[inline]
    fn read(&self, late: f64) -> f64 {
        let late = late - 1.0;
        let whole = late as usize;
        let t = late - whole as f64;
        let mask = self.ring.len() - 1;
        let x = |n: usize| self.ring[(self.at + self.ring.len() - n) & mask];
        if whole == 0 {
            return x(0) + (x(1) - x(0)) * t;
        }
        let (a, b, c, d) = (x(whole - 1), x(whole), x(whole + 1), x(whole + 2));
        b + t * (0.5 * (c - a) + t * (a - 2.5 * b + 2.0 * c - 0.5 * d + t * (0.5 * (d - a) + 1.5 * (b - c))))
    }
}

/// A string and who plays it.
struct Player {
    neck: Rail,
    bridge: Rail,
    dark: [f64; 2],
    noise: Noise,
    /// How this one is: early or late, high or low, slow or fast.
    own: [f64; 4],
    /// Walks slowly, and never far.
    walk: f64,
    turn: f64,
    tremble: f64,
    wait: f64,
    /// What is left of a hit or of a finger that lets go.
    hit: f64,
}

struct Voice {
    players: Vec<Player>,
    age: f64,
    /// How much the bow moves, and how much is pressed.
    moves: f64,
    sounds: f64,
    lifted: bool,
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        let players = (0..PLAYERS as u32).map(|k| {
            let mut noise = Noise::new(i * 97 + k * 13 + 3);
            Player { neck: Rail::new(sr * 2.0), bridge: Rail::new(sr * 2.0), dark: [0.0; 2], own: std::array::from_fn(|_| noise.tick()), noise, walk: 0.0, turn: 0.0, tremble: 0.0, wait: 0.0, hit: 1.0 }
        }).collect();
        Voice { players, age: 0.0, moves: 0.0, sounds: 0.0, lifted: true }
    }
}

struct Rosin {
    keys: Keys,
    voices: Vec<Voice>,
    twice: Twice,
    boxes: [[Svf; 8]; 2],
    still: [Still; 2],
    tilt: [[f64; 2]; 2],
    hall: Hall,
    level: Ramp,
}

/// How much of the difference between the bow and the string passes to it: it
/// is caught while they go nearly together, and slides if not.
#[inline]
fn grip(dv: f64, slope: f64) -> f64 {
    let x = (dv * slope).abs() + 0.75;
    let x = x * x;
    (1.0 / (x * x)).min(1.0)
}

impl Processor for Rosin {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr * 2.0;
        let (voices, mode) = mode(g(P::mode), VOICES);
        let bend = inputs.cv(1) + cx.bend * g(P::bend) / 2.0;
        let bow = g(P::bow) as usize;
        let bowed = bow < 4;
        let count = g(P::players) as usize;
        let more = inputs.cv(0).clamp(-1.0, 1.0);
        let part = PART as f64 / cx.sr;
        let quiet = 1.0 / (count as f64).sqrt();
        let mut fine: Double = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let all = &mut self.voices;
                if let Some(i) = self.keys.hear(&cx.notes[next], voices, mode, |i| all[i].sounds) {
                    let v = &mut all[i];
                    v.age = 0.0;
                    v.lifted = false;
                    if v.sounds < 1e-5 {
                        v.moves = 0.0;
                        for one in &mut v.players {
                            one.neck.ring.fill(0.0);
                            one.bridge.ring.fill(0.0);
                            one.dark = [0.0; 2];
                        }
                    }
                    v.sounds = 1.0;
                    for (n, one) in v.players.iter_mut().enumerate() {
                        one.wait = if n == 0 { 0.0 } else { (one.own[0] + 1.0) * 0.5 * g(P::apart) * 0.045 };
                        one.hit = 0.0;
                    }
                }
                next += 1;
            }
            self.keys.slide(g(P::glide), cx.sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if !key.gate && v.sounds < 1e-5 {
                    continue;
                }
                v.age += part;
                let vel = 1.0 - g(P::vel) + g(P::vel) * key.vel;
                let on = key.gate && !v.lifted;
                let most = match bow {
                    0 | 3 => 1.0,
                    1 => if v.age < 0.11 { 1.0 } else { 0.0 },
                    _ => if v.age < 0.045 { 1.0 } else { 0.0 },
                };
                let attack = if bow == 1 || bow == 2 { g(P::attack).min(0.02) } else { g(P::attack) };
                // a long string needs more time to start turning
                let time = if on && most > 0.0 { attack.max(9.0 / hertz(key.pitch)) } else if bow == 0 || bow == 3 { g(P::release) } else { 0.03 };
                v.moves += (if on && bowed { most } else { 0.0 } - v.moves) * pole(time * 0.5, cx.sr / PART as f64);
                let mut loudest = 0.0f64;
                for (n, one) in v.players.iter_mut().take(count).enumerate() {
                    if one.wait > 0.0 {
                        one.wait -= part;
                        loudest = 1.0;
                        continue;
                    }
                    let apart = g(P::apart) * if count > 1 { 1.0 } else { 0.0 };
                    one.walk += (one.noise.tick() * 3.0 - one.walk) * 0.012;
                    one.turn = (one.turn + g(P::v_rate) * (1.0 + one.own[1] * (0.05 + 0.12 * apart)) * part).fract();
                    let comes = ((v.age - g(P::v_late) * 0.5) / g(P::v_late)).clamp(0.0, 1.0);
                    let deep = (g(P::vibrato) * comes + cx.wheel * g(P::w_vibrato) + cx.pressure * 0.3) * if bow == 5 { 0.0 } else { 0.32 };
                    let pitch = key.pitch + bend + sine(one.turn) * deep + one.walk * g(P::nerves) * 0.16 + if n > 0 { one.own[2] * apart * 0.11 } else { 0.0 };
                    // the round corner is late in a long string
                    let f = hertz(pitch.clamp(16.0, 112.0) + if bowed { 0.05 * ((52.0 - pitch) / 7.0).clamp(0.0, 1.0) } else { 0.0 });
                    // the finger that holds it, or that lets it go
                    let rings = if on || bow == 0 { g(P::ring) } else { g(P::release).min(g(P::ring)) };
                    // under the hair the corner that goes round has to be as round in
                    // a long string as in a short one, or it is caught more than once
                    let dull = if bowed { (-f / (sr * (0.013 * (-(pitch - 50.0).max(0.0) / 13.0).exp2().max(0.55) + 0.03 * g(P::mute).powi(2)))).exp() } else { (0.16 + 0.4 * g(P::mute)) * (1.0 - 0.35 * ((pitch - 48.0) / 48.0).clamp(0.0, 1.0)) };
                    let w = TAU * f / sr;
                    let (re, im) = (1.0 - dull * w.cos(), dull * w.sin());
                    let through = (1.0 - dull) / re.hypot(im);
                    let gain = -(10f64.powf(-3.0 / (f * rings)).min(if v.moves > 0.05 && bowed { 0.98 } else { 1.0 }) / through).min(0.9995 / through.min(1.0)).min(0.99995);
                    // one sample more, that goes from one line to the other
                    let long = sr / f - (im / re).atan() / w;
                    let place = (g(P::place) * (1.0 + one.own[3] * 0.15 * apart)).clamp(0.03, 0.4);
                    let near = (long * place).max(1.0);
                    let far = (long - near).max(1.0);
                    let stroke = if bow == 3 {
                        one.tremble += g(P::shake) * (1.0 + one.own[1] * 0.2) * part * (1.0 + 0.3 * one.walk);
                        (sine(one.tremble.fract()) * 3.0).clamp(-1.0, 1.0)
                    } else {
                        1.0
                    };
                    let press = (g(P::press) + more * 0.25 + (vel - 0.7) * 0.2).clamp(0.0, 1.0);
                    let slope = 1.85 - 1.5 * press;
                    let speed = (0.04 + 0.26 * g(P::speed) * vel * (1.0 + more * 0.6)).max(0.02) * v.moves * stroke;
                    let hair = g(P::hair) * 0.12;
                    let sides = pan(if count > 1 { (n as f64 / (count - 1) as f64 * 2.0 - 1.0) * g(P::apart) * 0.8 } else { 0.0 });
                    let touch = v.moves > 0.003 && bowed;
                    // a finger takes the string slowly and lets it go at once; the stick hits
                    let short = if bow == 5 { 0.0009 } else { 0.0022 };
                    for i in from * 2..(from + PART) * 2 {
                        let comes = one.bridge.read(near);
                        one.dark[0] += (comes - one.dark[0]) * (1.0 - dull);
                        let from_bridge = one.dark[0] * gain;
                        let from_nut = -one.neck.read(far);
                        let mut push = 0.0;
                        if touch {
                            // the hair has small teeth, that only matter while it slides
                            let rough = 1.0 + hair * one.noise.tick();
                            let dv = speed * rough - (from_bridge + from_nut);
                            push = dv * grip(dv, slope) * (v.moves * 40.0).min(1.0);
                        } else if one.hit < 1.0 && !bowed {
                            let t = one.hit;
                            one.hit += 1.0 / (short * sr);
                            let x = (0.5 - 0.5 * sine((t + 0.25).fract())) * vel;
                            push = if bow == 5 { x * 0.3 + one.noise.tick() * x * 0.12 } else { x * 0.22 * if t < 0.5 { 1.0 } else { 0.8 } };
                        }
                        one.neck.push(from_bridge + push);
                        one.bridge.push(from_nut + push);
                        // what the bridge feels
                        let y = comes;
                        loudest = loudest.max(y.abs());
                        fine[0][i] += y * sides[0] * quiet;
                        fine[1][i] += y * sides[1] * quiet;
                    }
                }
                v.sounds = if key.gate || v.moves > 0.01 { loudest.max(1e-3) } else { loudest };
                if !key.gate {
                    v.lifted = true;
                }
            }
        }
        let mut both = self.twice.down(&fine);
        let body = g(P::body) as usize;
        let wood = if body < 4 { g(P::wood) } else { 0.0 };
        let coefs: [SvfCoef; 8] = std::array::from_fn(|k| {
            let (f, q, _) = WOOD[body.min(3)][k];
            SvfCoef::new(f, q, cx.sr)
        });
        let amounts: [f64; 8] = std::array::from_fn(|k| WOOD[body.min(3)][k].2 / WOOD[body.min(3)][k].1.powf(0.35));
        let [low, high] = [db(g(P::low)), db(g(P::high))];
        let (hall, by) = (g(P::hall), pole(1.0 / (TAU * 2500.0), cx.sr));
        for (s, side) in both.iter_mut().enumerate() {
            for x in side.iter_mut() {
                let dry = self.still[s].tick(*x, 0.9985);
                let mut y = dry * (1.0 - 0.75 * wood);
                for ((svf, c), a) in self.boxes[s].iter_mut().zip(&coefs).zip(&amounts) {
                    y += svf.tick(dry, c).1 * a * wood * 1.6;
                }
                *x = y;
            }
        }
        for (i, level) in self.level.to(db(g(P::level)) * 0.15, BLOCK).enumerate() {
            let x = [both[0][i], both[1][i]];
            let mut y = [0.0; 2];
            for s in 0..2 {
                self.tilt[s][0] += (x[s] - self.tilt[s][0]) * pole(1.0 / (TAU * 260.0), cx.sr);
                self.tilt[s][1] += (x[s] - self.tilt[s][1]) * by;
                y[s] = x[s] + self.tilt[s][0] * (low - 1.0) + (x[s] - self.tilt[s][1]) * (high - 1.0);
            }
            let wet = if hall > 0.0 { self.hall.tick(y, 0.4 + hall * 0.6) } else { [0.0; 2] };
            (out[0].l[i], out[0].r[i]) = ((y[0] + wet[0] * hall * 0.8) * level, (y[1] + wet[1] * hall * 0.8) * level);
        }
    }
}

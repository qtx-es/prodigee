use super::voices::*;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const STRINGS: usize = 5;
/// Frets over the finger that the string can hit.
const FRETS: usize = 7;
const HANDS: &[&str] = &["fingers", "pick", "thumb and pop", "palm and thumb"];
const NECKS: &[&str] = &["four strings", "five strings"];
const WINDINGS: &[&str] = &["round", "flat"];
const PICKUPS: &[&str] = &["split in the middle", "neck", "bridge", "both", "two coils", "under the bridge"];
const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    hand: choice("Played with", "Right hand", HANDS, 0),
    place: lin("Place", "Right hand", 0.06, 0.45, 0.2, ""),
    soft: lin("Softness", "Right hand", 0.0, 1.0, 0.4, ""),
    vel: lin("Velocity", "Right hand", 0.0, 1.0, 0.7, ""),
    palm: lin("Palm", "Right hand", 0.0, 1.0, 0.0, ""),
    ghost: lin("Dead under", "Right hand", 0.0, 1.0, 0.25, ""),
    pop: whole("Pops from", "Right hand", 24.0, 80.0, 48.0, crate::catalog::PITCH),
    neck: choice("Neck", "Bass", NECKS, 0),
    wound: choice("Strings", "Bass", WINDINGS, 0),
    age: lin("Age", "Bass", 0.0, 1.0, 0.25, ""),
    action: lin("Action", "Bass", 0.0, 1.0, 0.45, ""),
    low: whole("Hand at fret", "Left hand", 0.0, 12.0, 0.0, ""),
    ties: choice("Hammers", "Left hand", SWITCH, 1),
    glide: log("Slide", "Left hand", 0.001, 1.0, 0.001, "s"),
    vibrato: lin("Vibrato", "Left hand", 0.0, 1.0, 0.0, ""),
    noise: lin("Finger noise", "Left hand", 0.0, 1.0, 0.3, ""),
    bend: whole("Bend", "Left hand", 0.0, 24.0, 2.0, "st"),
    pickup: choice("Pickup", "Pickup", PICKUPS, 0),
    tone: lin("Tone", "Pickup", 0.0, 1.0, 0.7, ""),
    squash: lin("Squash", "Amplifier", 0.0, 1.0, 0.3, ""),
    drive: lin("Drive", "Amplifier", 0.0, 1.0, 0.0, ""),
    bass: lin("Low", "Amplifier", -12.0, 12.0, 0.0, "dB"),
    mids: lin("Mid", "Amplifier", -12.0, 12.0, 0.0, "dB"),
    treble: lin("High", "Amplifier", -12.0, 12.0, 0.0, "dB"),
    cones: lin("Loudspeakers", "Amplifier", 0.0, 1.0, 0.35, ""),
    level: lin("Level", "Amplifier", -60.0, 6.0, -3.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "low_four",
    title: "Low Four",
    about: "An electric bass, calculated string by string: each one is pulled, goes up and down its length, and hits the frets when it moves more than the `action` lets it. That is where the snap of the thumb and of the pop come from, and the growl of who plays hard. `played with`: `fingers`, `pick`, `thumb and pop` (from the note `pops from` up it is pulled instead of hit), `palm and thumb`. The notes under the velocity `dead under` are only a thump. A note that comes while another of the same string is held is a hammer, without a new pluck. `hand at fret` says from which fret the player prefers to play: the same note is rounder higher up on a lower string. It goes well through `amp`.",
    color: [74, 52, 40],
    params: PARAMS,
    inputs: &[cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(LowFour { strings: (0..STRINGS).map(|i| Cord::new(i, sr)).collect(), clock: 0, wobble: 0.0, coil: Default::default(), squash: Squash::default(), heard: 0.0, tones: Default::default(), still: Still::default(), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Two fingers", group: "Fingers", params: "" },
    Preset { name: "Old flat strings", group: "Fingers", params: "wound=flat age=0.7 soft=0.8 tone=0.35 place=0.28 palm=0.12 bass=2" },
    Preset { name: "Growls at the bridge", group: "Fingers", params: "pickup=bridge place=0.12 soft=0.25 action=0.25 mids=3 drive=0.2 squash=0.5 level=-4" },
    Preset { name: "Slow and round", group: "Fingers", params: "low=5 pickup=neck place=0.35 soft=0.7 tone=0.4 glide=0.05 vibrato=0.25" },
    Preset { name: "The pick runs", group: "Pick", params: "hand=pick pickup=split_in_the_middle place=0.13 action=0.35 squash=0.5 treble=2 drive=0.25" },
    Preset { name: "Rusty pick", group: "Pick", params: "hand=pick pickup=both place=0.1 action=0.2 age=0 drive=0.75 squash=0.6 mids=3 cones=0.7 level=4" },
    Preset { name: "Thumb and pop", group: "Slap", params: "level=-7 hand=thumb_and_pop pickup=both age=0.05 action=0.3 squash=0.6 mids=-5 bass=3 treble=4" },
    Preset { name: "Rubber thumb", group: "Slap", params: "level=-5 hand=thumb_and_pop pickup=two_coils age=0.4 action=0.4 palm=0.25 squash=0.7 mids=-3 bass=3 treble=1" },
    Preset { name: "Under the palm", group: "Palm", params: "hand=palm_and_thumb palm=0.6 soft=0.8 pickup=neck tone=0.4 bass=3 level=5" },
    Preset { name: "Fretless, nearly", group: "Fingers", params: "action=1 glide=0.09 vibrato=0.4 pickup=bridge place=0.18 soft=0.6 tone=0.55 mids=3 low=4 level=-6" },
];

/// Both ways of a string, as places: what goes to the bridge and what comes.
struct Plane {
    down: Vec<f64>,
    up: Vec<f64>,
    at: usize,
    dark: f64,
    pass: [[f64; 2]; PASSES],
}

const PASSES: usize = 4;
/// The high partials run more than the low ones in a string that is not only
/// tension.
const STIFF: f64 = -0.35;

impl Plane {
    fn new(n: usize) -> Self {
        Plane { down: vec![0.0; n], up: vec![0.0; n], at: 0, dark: 0.0, pass: Default::default() }
    }

    fn clear(&mut self) {
        self.down.fill(0.0);
        self.up.fill(0.0);
        (self.dark, self.pass) = (0.0, Default::default());
    }

    #[inline]
    fn read(ring: &[f64], at: usize, late: f64) -> f64 {
        let whole = late as usize;
        let t = late - whole as f64;
        let mask = ring.len() - 1;
        let x = |n: usize| ring[(at + ring.len() - n) & mask];
        let (a, b, c, d) = (if whole > 0 { x(whole - 1) } else { x(0) }, x(whole), x(whole + 1), x(whole + 2));
        b + t * (0.5 * (c - a) + t * (a - 2.5 * b + 2.0 * c - 0.5 * d + t * (0.5 * (d - a) + 1.5 * (b - c))))
    }

    /// One sample more. `long` is from the finger to the bridge.
    #[inline]
    fn tick(&mut self, long: f64, gain: f64, dull: f64) {
        let bridge = Plane::read(&self.down, self.at, long - 1.0);
        let nut = Plane::read(&self.up, self.at, long - 1.0);
        self.dark += (bridge - self.dark) * (1.0 - dull);
        let mut x = self.dark * gain;
        for s in &mut self.pass {
            let y = STIFF * (x - s[1]) + s[0];
            *s = [x, y];
            x = y;
        }
        self.at = (self.at + 1) & (self.down.len() - 1);
        self.down[self.at] = -nut;
        self.up[self.at] = -x;
    }

    /// How fast it moves at so many samples from the bridge.
    #[inline]
    fn speed(&self, from: f64, long: f64) -> f64 {
        let (a, b) = ((long - from).max(1.0), from.max(1.0));
        Plane::read(&self.down, self.at, a - 1.0) - Plane::read(&self.down, self.at, a) + Plane::read(&self.up, self.at, b - 1.0) - Plane::read(&self.up, self.at, b)
    }

    /// Half of a shape for each way. `turned` if it is a hit and not a pull.
    fn shape(&mut self, long: usize, turned: bool, f: impl Fn(f64) -> f64) {
        let mask = self.down.len() - 1;
        for i in 0..=long {
            let y = f(i as f64 / long as f64) * 0.5;
            let (a, b) = ((self.at + self.down.len() - i) & mask, (self.at + self.down.len() - (long - i)) & mask);
            self.down[a] += y;
            self.up[b] += if turned { -y } else { y };
        }
    }
}

#[derive(Clone, Copy)]
struct Soon {
    pitch: f64,
    vel: f64,
    wait: usize,
}

struct Cord {
    open: f64,
    planes: [Plane; 2],
    note: u8,
    gate: bool,
    /// The note where the finger is, and where it goes.
    pitch: f64,
    target: f64,
    soon: Option<Soon>,
    dead: bool,
    /// Falls to nothing before each pluck.
    door: f64,
    sounds: f64,
    age: u64,
    noise: Noise,
    rub: f64,
    rubbed: f64,
    /// Its loop as it is now: length, and gain and darkness for each plane.
    long: f64,
    gain: [f64; 2],
    dull: f64,
}

impl Cord {
    fn new(i: usize, sr: f64) -> Self {
        let n = ((sr / 46.0) as usize).next_power_of_two();
        Cord { open: [43.0, 38.0, 33.0, 28.0, 23.0][i], planes: [Plane::new(n), Plane::new(n)], note: 0, gate: false, pitch: 40.0, target: 40.0, soon: None, dead: false, door: 1.0, sounds: 0.0, age: 0, noise: Noise::new(i as u32 * 19 + 5), rub: 0.0, rubbed: 0.0, long: 500.0, gain: [0.9; 2], dull: 0.5 }
    }

    /// The length and the losses for how it is held now.
    fn hold(&mut self, pitch: f64, p: &[f64], sr: f64) {
        let g = |i: P| p[i as usize];
        let f = hertz(pitch);
        let flat = g(P::wound) > 0.5;
        let palm = (g(P::palm) + if g(P::hand) == 3.0 { 0.35 } else { 0.0 }).min(1.0);
        let long = if !self.gate { 0.07 } else if self.dead { 0.05 } else { (9.0 - 4.0 * g(P::age)) * (-(pitch - 28.0) / 26.0).exp2() * 0.012f64.powf(palm.powf(0.7)) };
        let old = 0.25 + 0.42 * g(P::age) + if flat { 0.2 } else { 0.0 };
        self.dull = (old + (0.93 - old) * if self.dead { 0.75 } else { palm.sqrt() * 0.8 } + if self.gate { 0.0 } else { 0.15 }).min(0.93);
        let w = TAU * f / sr;
        let (re, im) = (1.0 - self.dull * w.cos(), self.dull * w.sin());
        let through = (1.0 - self.dull) / re.hypot(im);
        let gain = |t: f64| (10f64.powf(-3.0 / (f * t)) / through).min(0.99999);
        self.gain = [gain(long), gain(long * 1.6)];
        // how late each all pass is at this note
        let pass = {
            let (s, c) = w.sin_cos();
            let turn = (-s).atan2(STIFF + c) - (-STIFF * s).atan2(1.0 + STIFF * c);
            -turn / w
        };
        self.long = ((sr / f - (im / re).atan() / w - pass * PASSES as f64) / 2.0).max(4.0);
    }

    fn pluck(&mut self, vel: f64, p: &[f64]) {
        let g = |i: P| p[i as usize];
        let hand = g(P::hand) as usize;
        self.planes.iter_mut().for_each(Plane::clear);
        self.door = 1.0;
        let long = self.long as usize;
        let hard = (1.0 - g(P::vel) + g(P::vel) * vel).max(0.05);
        let own = 1.0 + 0.12 * self.noise.tick();
        // in parts of what sounds, which is shorter than the whole string
        let place = (g(P::place) * own * ((self.pitch - self.open) / 12.0).exp2()).clamp(0.04, 0.5);
        let mask = if self.dead { 0.6 } else { 1.0 };
        let wide = match hand {
            1 => 0.004 + 0.012 * g(P::soft),
            3 => 0.05 + 0.06 * g(P::soft),
            _ => 0.02 + 0.06 * g(P::soft),
        };
        // a triangle with its corner rounded
        let pull = move |at: f64, wide: f64| {
            let side = move |x: f64| if x < 1.0 - at { x / (1.0 - at) } else { (1.0 - x) / at };
            move |x: f64| {
                let w = wide.min(x).min(1.0 - x);
                (side(x - w) + 2.0 * side(x) + side(x + w)) * 0.25
            }
        };
        if hand == 2 && self.pitch >= g(P::pop) {
            // pulled away from the neck, it comes back against the frets
            let f = pull(0.24, 0.012);
            self.planes[0].shape(long, false, |x| f(x) * 2.3 * hard * mask);
        } else if hand == 2 {
            // the thumb hits at the end of the neck and jumps off
            let f = |x: f64| -(((x - 0.70) / 0.035).tanh() - ((x - 0.80) / 0.035).tanh()) * 0.5 * (1.0 - x).min(0.05) * 20.0;
            self.planes[0].shape(long, true, |x| f(x) * 1.7 * hard * mask);
            let f = pull(0.25, 0.05);
            self.planes[0].shape(long, false, |x| -f(x) * 0.5 * hard * mask);
        } else {
            let f = pull(place, wide);
            let up = if hand == 1 { -1.0 } else { 1.0 };
            self.planes[0].shape(long, false, |x| f(x) * up * 1.1 * hard * hard.sqrt() * mask);
            self.planes[1].shape(long, false, |x| f(x) * 0.7 * hard * mask);
        }
        self.rub = hard * if hand == 1 { 0.05 } else { 0.03 };
        self.sounds = 1.0;
    }
}

struct LowFour {
    strings: Vec<Cord>,
    clock: u64,
    wobble: f64,
    coil: Svf,
    squash: Squash,
    heard: f64,
    tones: [BiquadState; 8],
    still: Still,
    level: Ramp,
}

impl LowFour {
    /// The string for a note: near where the hand is, and that is not busy.
    fn string(&self, note: f64, p: &[f64]) -> usize {
        let count = if p[P::neck as usize] > 0.5 { 5 } else { 4 };
        let hand = p[P::low as usize];
        (0..count).min_by_key(|&i| {
            let fret = note - self.strings[i].open;
            let cost = if fret < 0.0 { 1000.0 - fret } else { (fret - hand).abs() + if fret < hand { 1.5 * (hand - fret).min(4.0) } else { 0.0 } + if fret > 20.0 { 60.0 } else { 0.0 } };
            ((cost + if self.strings[i].gate { 24.0 } else { 0.0 }) * 10.0) as i64
        }).unwrap()
    }
}

impl Processor for LowFour {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        self.wobble = (self.wobble + 5.2 * BLOCK as f64 / sr).fract();
        let bend = inputs.cv(0) + cx.bend * g(P::bend) / 2.0 + sine(self.wobble) * (g(P::vibrato) + cx.wheel * 0.5) * 0.3;
        // from the bridge, in parts of the whole string, and how much of each
        let coils: &[(f64, f64)] = match g(P::pickup) as usize {
            0 => &[(0.145, 0.55), (0.165, 0.55)],
            1 => &[(0.21, 1.0)],
            2 => &[(0.075, 1.25)],
            3 => &[(0.21, 0.6), (0.075, 0.75)],
            4 => &[(0.095, 0.65), (0.12, 0.65)],
            _ => &[(0.006, 3.0)],
        };
        let rest = 0.12 + 1.1 * g(P::action);
        let fretted = g(P::action) < 0.995;
        // what the string keeps of its length at each fret over the finger
        let ratio: [f64; FRETS] = std::array::from_fn(|k| (-((k + 1) as f64) / 12.0).exp2());
        let mut dry = [0.0; BLOCK];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let e = cx.notes[next];
                next += 1;
                self.clock += 1;
                if e.vel <= 0.0 {
                    for s in &mut self.strings {
                        if s.note == e.pitch {
                            s.gate = false;
                        }
                    }
                    continue;
                }
                let pitch = (e.pitch as f64).clamp(23.0, 90.0);
                // from a finger that is down to another of the same string
                let tie = self.strings.iter().position(|s| s.gate && g(P::ties) > 0.5 && s.age + 1 >= self.clock && s.pitch != pitch && (pitch - s.pitch).abs() < 5.5 && pitch > s.open);
                let i = tie.unwrap_or_else(|| self.string(pitch, p));
                let s = &mut self.strings[i];
                (s.note, s.gate, s.age) = (e.pitch, true, self.clock);
                if tie.is_some() && s.sounds > 0.02 && s.soon.is_none() {
                    s.target = pitch;
                    s.rub = 0.05 * e.vel;
                } else {
                    s.soon = Some(Soon { pitch, vel: e.vel, wait: if s.sounds > 1e-3 { (0.004 * sr) as usize } else { 0 } });
                }
            }
            for s in &mut self.strings {
                if s.sounds < 1e-5 && s.soon.is_none() {
                    continue;
                }
                let slide = pole(if g(P::glide) > 0.0011 { g(P::glide) * 0.4 } else { 0.0012 }, sr / PART as f64);
                s.pitch += (s.target - s.pitch) * slide;
                s.hold(s.pitch + bend, p, sr);
                let whole = sr / hertz(s.open) / 2.0;
                let mut most = 0.0f64;
                for y in &mut dry[from..from + PART] {
                    if let Some(soon) = &mut s.soon {
                        if soon.wait == 0 {
                            let soon = *soon;
                            s.soon = None;
                            (s.pitch, s.target) = (soon.pitch, soon.pitch);
                            s.dead = soon.vel < g(P::ghost);
                            s.hold(s.pitch + bend, p, sr);
                            s.pluck(soon.vel, p);
                        } else {
                            soon.wait -= 1;
                            s.door *= 1.0 - 1.0 / (0.001 * sr);
                        }
                    }
                    s.planes[0].tick(s.long, s.gain[0], s.dull);
                    s.planes[1].tick(s.long * 1.00025, s.gain[1], s.dull);
                    // the frets under it, that stop what goes too far
                    let plane = &mut s.planes[0];
                    if fretted {
                        let mask = plane.down.len() - 1;
                        for k in 1..=FRETS {
                            let at = 1.0 - ratio[k - 1];
                            let x = (s.long * at) as usize;
                            let (a, b) = ((plane.at + plane.down.len() - x) & mask, (plane.at + plane.up.len() - (s.long as usize - x)) & mask);
                            let deep = plane.down[a] + plane.up[b] + rest * (0.12 + at);
                            if deep < 0.0 {
                                plane.down[a] -= deep * 0.5;
                                plane.up[b] -= deep * 0.5;
                            }
                        }
                    }
                    if s.rub > 1e-5 {
                        s.rub *= 1.0 - 1.0 / (0.004 * sr);
                        s.rubbed += (s.noise.tick() - s.rubbed) * 0.35;
                        let at = plane.at;
                        plane.down[at] += s.rubbed * s.rub * g(P::noise) * 0.5;
                    }
                    let mut heard = 0.0;
                    for (at, much) in coils {
                        heard += (s.planes[0].speed(at * whole, s.long) + 0.25 * s.planes[1].speed(at * whole, s.long)) * much;
                    }
                    let heard = heard * s.door;
                    most = most.max(heard.abs());
                    *y += heard;
                }
                s.sounds = if s.soon.is_some() { 1.0 } else { (most * 30.0).max(s.sounds * 0.95) };
            }
        }
        let k = sr / 48000.0 * 9.0;
        let tone = g(P::tone);
        let coil = SvfCoef::new(350.0 * 16f64.powf(tone), 0.6 + 0.5 * tone, sr);
        let squash = g(P::squash);
        let (cones, drive) = (g(P::cones), g(P::drive));
        let eq = [Biquad::shelf(-1.0, 110.0, g(P::bass), sr), Biquad::peak(650.0, 0.7, g(P::mids), sr), Biquad::shelf(1.0, 2600.0, g(P::treble), sr)];
        let boxed = [Biquad::highpass(48.0, 0.9, sr), Biquad::peak(95.0, 1.0, 3.0, sr), Biquad::peak(420.0, 0.8, -3.5, sr), Biquad::peak(1900.0, 1.0, 3.5, sr), Biquad::lowpass(4200.0, 0.75, sr)];
        let (attack, release) = (pole(0.008, sr), pole(0.18, sr));
        let push = 1.0 + 24.0 * drive * drive;
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let mut x = self.coil.tick(dry[i] * k, &coil).0;
            if squash > 0.0 {
                self.heard = (self.heard * 0.9995).max(x.abs());
                let less = self.squash.tick(to_db(self.heard.max(1e-6)), -10.0 - 20.0 * squash, 1.0 + 5.0 * squash, attack, release);
                x *= db(less.min(0.0) + 9.0 * squash);
            }
            for (b, s) in eq.iter().zip(&mut self.tones) {
                x = b.tick(s, x);
            }
            if drive > 0.0 {
                // it leans to one side, as one valve
                let hot = ((x * push + 0.25).tanh() - 0.25f64.tanh()) / push.powf(0.72);
                x += (hot - x) * (drive * 6.0).min(1.0);
            }
            if cones > 0.0 {
                let mut y = x;
                for (b, s) in boxed.iter().zip(&mut self.tones[3..]) {
                    y = b.tick(s, y);
                }
                x += (y - x) * cones;
            }
            let y = self.still.tick(x, 0.9985) * level;
            (out[0].l[i], out[0].r[i]) = (y, y);
        }
    }
}

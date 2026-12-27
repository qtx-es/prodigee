use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use super::voices::{PART, hertz};
use std::f64::consts::TAU;

const SWITCH: &[&str] = &["off", "on"];
/// Semitones from the key to the wheel of each bar.
const BARS: [i32; 9] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
/// The keys of the first and the last wheel.
const LOW: i32 = 24;
const WHEELS: usize = 91;

crate::params! {
    b16: whole("16'", "Bars", 0.0, 8.0, 8.0, ""),
    b5: whole("5 1/3'", "Bars", 0.0, 8.0, 8.0, ""),
    b8: whole("8'", "Bars", 0.0, 8.0, 8.0, ""),
    b4: whole("4'", "Bars", 0.0, 8.0, 0.0, ""),
    b2q: whole("2 2/3'", "Bars", 0.0, 8.0, 0.0, ""),
    b2: whole("2'", "Bars", 0.0, 8.0, 0.0, ""),
    b1t: whole("1 3/5'", "Bars", 0.0, 8.0, 0.0, ""),
    b1q: whole("1 1/3'", "Bars", 0.0, 8.0, 0.0, ""),
    b1: whole("1'", "Bars", 0.0, 8.0, 0.0, ""),
    perc: choice("Percussion", "Percussion", &["off", "2nd", "3rd"], 0),
    p_level: lin("Level", "Percussion", 0.0, 1.0, 0.6, ""),
    p_decay: log("Decay", "Percussion", 0.05, 4.0, 0.3, "s"),
    click: lin("Click", "Wheels", 0.0, 1.0, 0.35, ""),
    leak: lin("Leak", "Wheels", 0.0, 1.0, 0.15, ""),
    attack: log("Attack", "Wheels", 0.001, 2.0, 0.001, "s"),
    release: log("Release", "Wheels", 0.002, 4.0, 0.004, "s"),
    vel: lin("Velocity", "Wheels", 0.0, 1.0, 0.0, ""),
    vibrato: choice("Vibrato", "Vibrato", &["off", "V1", "V2", "V3", "C1", "C2", "C3"], 0),
    v_rate: log("Rate", "Vibrato", 1.0, 12.0, 6.9, "Hz"),
    drive: lin("Drive", "Amp", 0.0, 1.0, 0.2, ""),
    tone: lin("Tone", "Amp", 0.0, 1.0, 0.6, ""),
    rotary: choice("Speaker", "Rotary", SWITCH, 1),
    speed: choice("Speed", "Rotary", &["stop", "slow", "fast"], 1),
    slow: log("Slow", "Rotary", 0.1, 3.0, 0.75, "Hz"),
    quick: log("Fast", "Rotary", 3.0, 12.0, 6.6, "Hz"),
    inertia: log("Inertia", "Rotary", 0.05, 6.0, 1.0, "s"),
    width: lin("Width", "Rotary", 0.0, 1.0, 0.7, ""),
    range: whole("Bend", "Output", 0.0, 24.0, 2.0, "st"),
    level: lin("Level", "Output", -60.0, 6.0, -6.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Jazz trio", group: "Wheels", params: "perc=3rd p_level=0.7 p_decay=0.25 vibrato=C3 speed=stop drive=0.15" },
    Preset { name: "Full bars", group: "Wheels", params: "b16=8 b5=8 b8=8 b4=8 b2q=8 b2=8 b1t=8 b1q=8 b1=8 speed=fast drive=0.45 level=-9" },
    Preset { name: "Sunday morning", group: "Wheels", params: "b16=6 b5=8 b8=8 b4=6 b2q=0 b2=4 b1=3 speed=slow vibrato=C2 drive=0.25 attack=0.004 release=0.03" },
    Preset { name: "Whiter ballad", group: "Wheels", params: "b16=6 b5=8 b8=8 b4=6 perc=2nd p_decay=0.6 p_level=0.4 speed=slow vibrato=C1" },
    Preset { name: "Dirty rock", group: "Wheels", params: "b16=8 b5=8 b8=8 b4=6 b2=2 b1=6 drive=0.9 tone=0.7 speed=fast click=0.6 level=-9" },
    Preset { name: "Reggae bubble", group: "Wheels", params: "b16=0 b5=0 b8=8 b4=8 b2=6 b2q=4 speed=fast drive=0.3 click=0.5" },
    Preset { name: "Deep house stab", group: "Wheels", params: "b16=8 b5=0 b8=8 b4=0 b2q=6 b2=0 perc=2nd p_level=1 p_decay=0.15 rotary=off click=0.6 drive=0.35" },
    Preset { name: "Sub", group: "Wheels", params: "b16=8 b5=0 b8=3 rotary=off click=0.1 leak=0 drive=0.3" },
    Preset { name: "Soft flutes", group: "Others", params: "b16=0 b5=0 b8=8 b4=4 b2=1 click=0 leak=0.05 attack=0.05 release=0.15 vibrato=V2 rotary=off tone=0.4 drive=0" },
    Preset { name: "Glass pad", group: "Others", params: "b16=2 b5=0 b8=6 b4=5 b2q=2 b2=5 b1t=2 b1q=1 b1=5 click=0 attack=0.6 release=1.2 speed=slow drive=0 vibrato=C3" },
];

pub static SPEC: Spec = Spec {
    kind: "organ",
    title: "Drawbar Organ",
    about: "Electric organ with 91 wheels that turn all the time and nine bars, from 0 to 8, that say how much of each wheel a key takes: `b16` an octave below, `b5` its fifth, `b8` the note, `b4` an octave over it, `b2q`, `b2`, `b1t`, `b1q` and `b1` the harmonics over that. 888000000 is jazz, with percussion on the 3rd; 888888888 is all. `perc` only sounds on the first key of those that are held together, as in the old ones. `click` is the noise of the contacts and `leak` what the neighbour wheels let through. The scanner makes vibrato (V) or chorus (C). Then an amp with valves and a speaker with a horn and a drum that turn: automate `speed` between slow and fast to hear it take its time; the modulation wheel makes it fast too.",
    color: [96, 58, 34],
    params: PARAMS,
    inputs: &[cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 47,
    plugin: None,
    build: |sr| Box::new(Organ {
        phases: std::array::from_fn(|i| (i as f64 * 0.618).fract()),
        loud: [0.0; WHEELS],
        keys: [Contact::default(); 128],
        perc: 0.0,
        perc_key: 0,
        noise: Noise::new(17),
        scan: Delay::new((sr * 0.004) as usize),
        scan_at: 0.0,
        up: Half::new(),
        down: Half::new(),
        cut: Svf::default(),
        steady: 0.0,
        split: [Svf::default(); 2],
        horn: Rotor::new(sr),
        drum: Rotor::new(sr),
        level: Ramp::default(),
    }),
};

#[derive(Clone, Copy, Default)]
struct Contact {
    down: bool,
    vel: f64,
    env: f64,
    /// Seconds since it moved: the nine contacts do not close at once.
    time: f64,
}

/// A speaker that turns, and the two microphones before it.
struct Rotor {
    line: Delay,
    turn: f64,
    speed: f64,
    dark: [f64; 2],
}

impl Rotor {
    fn new(sr: f64) -> Self {
        Rotor { line: Delay::new((sr * 0.01) as usize), turn: 0.0, speed: 0.75, dark: [0.0; 2] }
    }

    /// `far`: how long the way changes, in seconds; `deep`: how much louder it is
    /// when it looks at the microphone.
    fn tick(&mut self, x: f64, far: f64, deep: f64, width: f64, sr: f64) -> [f64; 2] {
        self.line.push(x);
        self.turn = (self.turn + self.speed / sr).fract();
        std::array::from_fn(|s| {
            let look = (((self.turn + s as f64 * 0.25 * width) * TAU).cos() + 1.0) * 0.5;
            let y = self.line.read_smooth((0.0004 + far * (1.0 - look)) * sr + 1.0);
            // from behind it is darker too
            self.dark[s] += (y - self.dark[s]) * 0.35;
            let y = self.dark[s] + (y - self.dark[s]) * look;
            y * (1.0 - deep * (1.0 - look))
        })
    }
}

struct Organ {
    phases: [f64; WHEELS],
    loud: [f64; WHEELS],
    keys: [Contact; 128],
    perc: f64,
    perc_key: u8,
    noise: Noise,
    scan: Delay,
    scan_at: f64,
    up: Half<47>,
    down: Half<47>,
    cut: Svf,
    steady: f64,
    split: [Svf; 2],
    horn: Rotor,
    drum: Rotor,
    level: Ramp,
}

/// The wheel of a pitch: at the ends, the octave that there is.
fn wheel(mut pitch: i32) -> usize {
    while pitch < LOW {
        pitch += 12;
    }
    while pitch >= LOW + WHEELS as i32 {
        pitch -= 12;
    }
    (pitch - LOW) as usize
}

impl Processor for Organ {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let bend = inputs.cv(0) + cx.bend * g(P::range) / 2.0;
        // each step of a bar is 3 dB
        let bars: [f64; 9] = std::array::from_fn(|i| if p[i] < 0.5 { 0.0 } else { 2f64.powf((p[i] - 8.0) / 2.0) });
        let steps: [f64; WHEELS] = std::array::from_fn(|i| hertz(LOW as f64 + i as f64 + bend) / sr);
        let (attack, release) = (pole(g(P::attack) / 3.0, sr / PART as f64), pole(g(P::release) / 3.0, sr / PART as f64));
        let perc = g(P::perc) as usize;
        let fall = (-3.0 / (g(P::p_decay) * sr / PART as f64)).exp();
        let leak = g(P::leak).powi(2) * 0.05;
        let click = g(P::click);
        let mut x = [0.0; BLOCK];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let e = cx.notes[next];
                next += 1;
                let alone = !self.keys.iter().any(|k| k.down);
                let key = &mut self.keys[e.pitch as usize & 127];
                key.down = e.vel > 0.0;
                key.time = 0.0;
                if key.down {
                    key.vel = 1.0 - g(P::vel) * (1.0 - e.vel * e.vel);
                    if alone {
                        (self.perc, self.perc_key) = (1.0, e.pitch);
                    }
                }
            }
            let mut want = [0.0; WHEELS];
            let mut any = false;
            for (pitch, key) in self.keys.iter_mut().enumerate() {
                if !key.down && key.env < 1e-5 {
                    key.env = 0.0;
                    continue;
                }
                any = true;
                key.time += PART as f64 / sr;
                key.env += (key.down as u8 as f64 - key.env) * if key.down { attack } else { release };
                for (n, bar) in bars.iter().enumerate().filter(|b| *b.1 > 0.0) {
                    // up to 4 ms, never the same two
                    let late = ((pitch * 7 + n * 5) % 9) as f64 * 0.0005 * click;
                    let there = key.down == (key.time > late) || g(P::attack) > 0.01;
                    if there {
                        want[wheel(pitch as i32 + BARS[n])] += bar * key.env * key.vel;
                    }
                }
            }
            if perc > 0 && self.perc > 1e-4 {
                self.perc *= fall;
                if self.keys[self.perc_key as usize].env > 0.0 {
                    want[wheel(self.perc_key as i32 + [12, 19][perc - 1])] += self.perc * g(P::p_level) * 1.6;
                }
            }
            if any && leak > 0.0 {
                let near: [f64; WHEELS] = std::array::from_fn(|i| {
                    let get = |i: usize| want.get(i).copied().unwrap_or(0.0);
                    get(i + 1) + get(i.wrapping_sub(1)) + 0.5 * (get(i + 12) + get(i.wrapping_sub(12)))
                });
                want.iter_mut().zip(near).for_each(|(w, n)| *w += n * leak);
            }
            // many keys on the same wheel do not add up in full
            for i in 0..WHEELS {
                let to = want[i] / (1.0 + 0.12 * want[i]);
                if to < 1e-6 && self.loud[i] < 1e-6 {
                    self.loud[i] = 0.0;
                    self.phases[i] = (self.phases[i] + steps[i] * PART as f64).fract();
                    continue;
                }
                let step = (to - self.loud[i]) / PART as f64;
                // a contact that opens or closes sparks
                let spark = step.abs() * PART as f64 * click * 0.35;
                for x in &mut x[from..from + PART] {
                    self.loud[i] += step;
                    *x += sine(self.phases[i]) * self.loud[i] + self.noise.tick() * spark;
                    self.phases[i] += steps[i];
                }
                self.phases[i] = self.phases[i].fract();
            }
        }

        let vibrato = g(P::vibrato) as usize;
        let deep = [0.0, 0.0003, 0.0006, 0.00095][if vibrato > 3 { vibrato - 3 } else { vibrato }] * sr * 0.5;
        let drive = 1.0 + 11.0 * g(P::drive).powi(2);
        let tone = SvfCoef::new(1200.0 * 12f64.powf(g(P::tone)), 0.6, sr);
        let cross = SvfCoef::new(800.0, 0.5, sr);
        let turns = g(P::rotary) > 0.5;
        let speed = if cx.wheel > 0.5 { 2 } else { g(P::speed) as usize };
        let speed = [0.0, g(P::slow), g(P::quick)][speed];
        // the horn is light and the drum is not
        let (light, heavy) = (pole(g(P::inertia) * 0.4, sr), pole(g(P::inertia) * 1.6, sr));
        let width = g(P::width);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let dry = x[i] * 0.22;
            self.scan.push(dry);
            self.scan_at = (self.scan_at + g(P::v_rate) / sr).fract();
            let mut y = dry;
            if vibrato > 0 {
                let wet = self.scan.read_smooth(2.0 + deep * (1.0 + sine(self.scan_at)));
                y = if vibrato > 3 { (dry + wet) * 0.7 } else { wet };
            }
            // a valve that is not in its middle
            let y = self.up.up(y).map(|x| ((x * drive + 0.12).tanh() - 0.12f64.tanh()) / drive.powf(0.5));
            let y = self.down.down(y);
            self.steady += (y - self.steady) * 0.0008;
            let y = self.cut.tick(y - self.steady, &tone).0 * 1.3;
            let both = if turns {
                self.horn.speed += (speed * 1.03 - self.horn.speed) * light;
                self.drum.speed += (speed * 0.86 - self.drum.speed) * heavy;
                let (low, band, high) = self.split[0].tick(y, &cross);
                let _ = band;
                // Linkwitz and Riley, of second order: one of the sides turned over
                let a = self.horn.tick(-high, 0.00055, 0.45, width, sr);
                let b = self.drum.tick(low, 0.0002, 0.3, width * 0.6, sr);
                [a[0] + b[0], a[1] + b[1]]
            } else {
                [y; 2]
            };
            (out[0].l[i], out[0].r[i]) = (both[0] * level, both[1] * level);
        }
    }
}

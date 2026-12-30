use super::voices::{Hall, hertz};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log, notes};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::{PI, TAU};

const VOICES: usize = 40;
/// Pairs of partials of a note.
const MOST: usize = 72;

crate::params! {
    body: choice("Piano", "Character", &["grand", "bright grand", "upright", "felt", "tack", "electric"], 0),
    size: lin("Size", "Character", 0.0, 1.0, 0.7, ""),
    hammer: lin("Hammer", "Character", 0.0, 1.0, 0.5, ""),
    velocity: lin("Response", "Character", -1.0, 1.0, 0.0, ""),
    tune: lin("Tune", "Tuning", -100.0, 100.0, 0.0, "ct"),
    drift: lin("Drift", "Tuning", 0.0, 1.0, 0.25, ""),
    stretch: lin("Stretch", "Tuning", 0.0, 1.0, 0.5, ""),
    decay: lin("Decay", "Envelope", 0.2, 3.0, 1.0, "x"),
    release: log("Release", "Envelope", 0.02, 5.0, 0.15, "s"),
    attack: log("Attack", "Envelope", 0.001, 2.0, 0.001, "s"),
    pedal: choice("Pedal", "Pedals", &["up", "down"], 0),
    soft: choice("Soft", "Pedals", &["up", "down"], 0),
    resonance: lin("Resonance", "Pedals", 0.0, 1.0, 0.4, ""),
    knock: lin("Key down", "Mechanics", 0.0, 1.0, 0.3, ""),
    lift: lin("Key up", "Mechanics", 0.0, 1.0, 0.2, ""),
    bass: lin("Bass", "Output", -12.0, 12.0, 0.0, "dB"),
    treble: lin("Treble", "Output", -12.0, 12.0, 0.0, "dB"),
    room: lin("Room", "Output", 0.0, 1.0, 0.2, ""),
    comp: lin("Comp", "Output", 0.0, 1.0, 0.0, ""),
    width: lin("Width", "Output", 0.0, 1.0, 0.7, ""),
    level: lin("Level", "Output", -60.0, 6.0, -6.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Concert", group: "Pianos", params: "size=1 room=0.35 resonance=0.55 width=0.9" },
    Preset { name: "Pop", group: "Pianos", params: "body=bright_grand hammer=0.65 comp=0.5 treble=3 bass=-2 room=0.12" },
    Preset { name: "Old upright", group: "Pianos", params: "body=upright size=0.3 drift=0.6 room=0.15 knock=0.5 width=0.4" },
    Preset { name: "Close felt", group: "Pianos", params: "body=felt hammer=0.2 soft=down knock=0.8 lift=0.7 resonance=0.6 room=0.1 comp=0.3 level=0" },
    Preset { name: "Saloon", group: "Pianos", params: "body=tack drift=1 size=0.2 hammer=0.8 width=0.4" },
    Preset { name: "Tines", group: "Electric", params: "body=electric hammer=0.45 knock=0.15 resonance=0 room=0.1 width=0.3 decay=1.3" },
    Preset { name: "House stabs", group: "Pianos", params: "body=bright_grand hammer=0.9 decay=0.6 comp=0.8 treble=4 velocity=0.5 room=0.08" },
    Preset { name: "Underwater", group: "Pianos", params: "body=felt attack=0.06 release=2.5 pedal=down resonance=1 room=0.9 treble=-6 decay=2" },
];

pub static SPEC: Spec = Spec {
    kind: "piano",
    title: "Modeled Piano",
    about: "Piano made by calculation, without samples: each note is up to 72 partials of a stiff string struck by a hammer that gets harder with the velocity, with two strings that beat, the soundboard, the noise of the keys and the other strings that answer. `hammer` is how hard its felt is, `size` the length of the strings (bigger, purer basses), `drift` how much it has gone out of tune. `velocity` over 0 needs less strength to sound bright. The sustain pedal of the keyboard works, and `pedal` holds it down in the song. `electric` strikes tines instead of strings.",
    color: [38, 36, 40],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| {
        Box::new(Piano {
            voices: (0..VOICES).map(|_| Voice::default()).collect(),
            clock: 0,
            noise: Noise::new(31),
            strings: std::array::from_fn(|i| Echo { line: Delay::new((sr / 25.0) as usize), length: sr / hertz(28.0 + i as f64 * 3.7), damp: 0.0 }),
            room: Hall::new(sr),
            tones: Default::default(),
            squash: Squash::default(),
            level: Ramp::default(),
        })
    },
};

/// Four partials at once: each one turns and fades.
#[derive(Clone, Copy, Default)]
struct Four {
    re: [f64; 4],
    im: [f64; 4],
    turn_re: [f64; 4],
    turn_im: [f64; 4],
    left: [f64; 4],
    right: [f64; 4],
}

struct Voice {
    note: u8,
    gate: bool,
    age: u64,
    on: bool,
    parts: usize,
    fours: [Four; MOST / 4],
    /// Of the start and of the end, on top of what the partials fade.
    rise: f64,
    fade: f64,
    /// The knock of the key.
    knock: f64,
    knock_fall: f64,
    filter: Svf,
    lifted: bool,
    /// Of an electric one, that go through its pickup.
    electric: bool,
}

impl Default for Voice {
    fn default() -> Self {
        Voice { note: 0, gate: false, age: 0, on: false, parts: 0, fours: [Four::default(); MOST / 4], rise: 0.0, fade: 1.0, knock: 0.0, knock_fall: 0.0, filter: Svf::default(), lifted: false, electric: false }
    }
}

struct Echo {
    line: Delay,
    length: f64,
    damp: f64,
}

struct Piano {
    voices: Vec<Voice>,
    clock: u64,
    noise: Noise,
    strings: [Echo; 12],
    room: Hall,
    tones: [[BiquadState; 2]; 2],
    squash: Squash,
    level: Ramp,
}

impl Piano {
    fn strike(&mut self, note: u8, vel: f64, p: &[f64], sr: f64) {
        let g = |i: P| p[i as usize];
        self.clock += 1;
        let Some(v) = self.voices.iter_mut().min_by_key(|v| (v.on && v.note != note, v.on && v.gate, v.age)) else { return };
        let body = g(P::body) as usize;
        let electric = body == 5;
        let key = note as f64;
        let dice = |seed: u32| {
            let mut n = Noise::new((note as u32 * 7919 + seed * 104729) | 1);
            n.tick();
            n.tick()
        };
        let vel = vel.powf((-1.2 * g(P::velocity)).exp2()) * if g(P::soft) > 0.5 { 0.7 } else { 1.0 };
        // the ears hear the highs of a string a little flat
        let stretch = g(P::stretch) * 0.0009 * (key - 60.0) * (key - 60.0).abs() / 10.0;
        let f0 = hertz(key + g(P::tune) / 100.0 + stretch + dice(1) * g(P::drift) * 0.12);
        let small = 1.0 - g(P::size);
        // how stiff: the partials go up more than they should
        let stiff = if electric { 0.0 } else { 0.00018 * (1.0 + 3.0 * small) * (((key - 45.0) / 12.0).abs() * 0.95).exp2() * if key < 45.0 { 0.45 } else { 1.0 } };
        let hard = (0.35 + 1.0 * g(P::hammer)) * [1.0, 1.6, 0.8, 0.28, 3.5, 1.0][body] * (0.25 + 1.5 * vel * vel);
        // the hammer stays less on the shorter strings
        let bright = 850.0 * hard * (key / 60.0).powf(1.3) * 1.6;
        let place = 0.118 + 0.02 * dice(2);
        let mut count = 0;
        let mut fours = [Four::default(); MOST / 4];
        let mut power = 0.0;
        let apart = 0.0004 + 0.0011 * g(P::drift) + 0.0003 * dice(3).abs();
        let longest = (15.0 * (-(key - 30.0) / 21.0).exp2()).clamp(0.35, 18.0) * g(P::decay) * [1.0, 1.0, 0.7, 0.75, 0.75, 0.9][body];
        const TINES: [(f64, f64, f64); 6] = [(1.0, 1.0, 1.0), (2.0, 0.22, 0.8), (3.0, 0.07, 0.5), (6.27, 0.32, 0.12), (17.5, 0.12, 0.05), (1.003, 0.35, 1.1)];
        for n in 1..=MOST {
            let (freq, mut amp, time, second) = if electric {
                let Some((ratio, amp, time)) = TINES.get(n - 1) else { break };
                (f0 * ratio, *amp * if n > 3 { hard * 0.8 } else { 1.0 }, longest * 0.6 * time, false)
            } else {
                // of each pair, one fades fast and the other one stays
                let h = n.div_ceil(2) as f64;
                let second = n % 2 == 0;
                let freq = f0 * h * (1.0 + stiff * h * h).sqrt() * if second { 1.0 + apart } else { 1.0 - apart * 0.5 };
                let amp = (h * PI * place).sin().abs().max(0.05) / h.powf(0.35) / (1.0 + (freq / bright).powi(2)).powf(0.9 + 0.5 * (1.0 - vel));
                // the soundboard does not give the lowest ones, and has its own hills
                let board = (freq / (90.0 + 70.0 * small)).powi(2);
                let amp = amp * board / (1.0 + board) * (1.0 + 0.45 * dice(10 + h as u32));
                let time = longest / (1.0 + 0.018 * h * h * (f0 / 260.0).powf(0.5) + 0.12 * (h - 1.0));
                (freq, amp * if second { 0.4 } else { 1.0 }, time * if second { 1.35 } else { 0.32 }, second)
            };
            if freq > sr * 0.45 || freq > 17000.0 {
                break;
            }
            // each one starts where the string does
            let start = if second { 0.35 } else { 0.0 } + dice(200 + n as u32) * 0.03;
            let fall = (-6.9 / (time.max(0.02) * sr)).exp();
            let (s, c) = (TAU * freq / sr).sin_cos();
            let four = &mut fours[(n - 1) / 4];
            let i = (n - 1) % 4;
            power += amp * amp;
            let side = 0.5 * g(P::width) * ((key - 60.0) / 60.0 * 0.8 + 0.55 * dice(300 + n as u32));
            amp = amp.max(1e-7);
            (four.re[i], four.im[i]) = (amp * (start * TAU).cos(), amp * (start * TAU).sin());
            (four.turn_re[i], four.turn_im[i]) = (c * fall, s * fall);
            (four.left[i], four.right[i]) = (1.0 - side, 1.0 + side);
            count = n;
        }
        let loud = 0.24 * (0.08 + 0.92 * vel.powf(1.3)) / power.max(1e-9).sqrt() * if electric { 1.3 } else { 1.0 };
        for four in &mut fours[..count.div_ceil(4)] {
            four.re.iter_mut().chain(&mut four.im).for_each(|x| *x *= loud);
        }
        // the string of this key stops when it is struck again: what is left goes in a click that is not heard
        *v = Voice {
            note,
            gate: true,
            age: self.clock,
            on: true,
            parts: count.div_ceil(4),
            fours,
            rise: 0.0,
            fade: 1.0,
            knock: 0.05 * g(P::knock) * (0.2 + 0.8 * vel) * if body == 3 { 1.8 } else { 1.0 },
            knock_fall: (-1.0 / (0.012 * sr)).exp(),
            filter: Svf::default(),
            lifted: false,
            electric,
        };
    }
}

impl Processor for Piano {
    fn process(&mut self, cx: &Context, p: &[f64], _: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let mut events = cx.notes.iter().peekable();
        let down = g(P::pedal) > 0.5;
        let rise = 1.0 / (g(P::attack) * cx.sr).max(12.0);
        let release = (-6.9 / (g(P::release) * cx.sr)).exp();
        let wood = SvfCoef::new(420.0, 1.2, cx.sr);
        let mut dry = [[0.0; BLOCK]; 2];
        const PART: usize = 16;
        for from in (0..BLOCK).step_by(PART) {
            while let Some(e) = events.next_if(|e| e.at < from + PART) {
                if e.vel > 0.0 {
                    self.strike(e.pitch, e.vel, p, cx.sr);
                } else {
                    self.voices.iter_mut().filter(|v| v.note == e.pitch).for_each(|v| v.gate = false);
                }
            }
            for v in self.voices.iter_mut().filter(|v| v.on) {
                // the highest strings have no dampers
                let held = v.gate || down || v.note > 90 && !v.electric;
                if !held && !v.lifted {
                    v.lifted = true;
                    v.knock += 0.018 * g(P::lift);
                }
                let mut sums = [[0.0; PART]; 2];
                for four in &mut v.fours[..v.parts] {
                    for i in 0..PART {
                        let (mut l, mut r) = (0.0, 0.0);
                        for k in 0..4 {
                            let (re, im) = (four.re[k], four.im[k]);
                            four.re[k] = re * four.turn_re[k] - im * four.turn_im[k];
                            four.im[k] = re * four.turn_im[k] + im * four.turn_re[k];
                            l += four.im[k] * four.left[k];
                            r += four.im[k] * four.right[k];
                        }
                        sums[0][i] += l;
                        sums[1][i] += r;
                    }
                }
                for i in 0..PART {
                    v.rise = (v.rise + rise).min(1.0);
                    if !held {
                        v.fade *= release;
                    }
                    let mut x = [sums[0][i], sums[1][i]];
                    if v.electric {
                        // what a pickup hears of a tine that moves in front of it
                        x = x.map(|x| {
                            let y = x * 3.2 + 0.35;
                            (y / (1.0 + y * y * 0.9) - 0.3153) * 0.62
                        });
                    }
                    v.knock *= v.knock_fall;
                    let knock = v.filter.tick(self.noise.tick() * v.knock, &wood).0;
                    let k = v.rise * v.fade;
                    dry[0][from + i] += x[0] * k + knock;
                    dry[1][from + i] += x[1] * k + knock * 0.8;
                }
                let left: f64 = v.fours[..v.parts].iter().map(|f| f.re.iter().chain(&f.im).map(|x| x * x).sum::<f64>()).sum();
                if left * v.fade * v.fade < 1e-13 && v.knock < 1e-6 {
                    v.on = false;
                }
            }
        }
        // with the pedal down all the other strings answer
        let open = if down { 1.0 } else { 0.25 } * g(P::resonance);
        let shelves = [Biquad::shelf(1.0, 160.0, g(P::bass), cx.sr), Biquad::shelf(-1.0, 3200.0, g(P::treble), cx.sr)];
        let room = g(P::room);
        let tight = g(P::comp);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let mut x = [dry[0][i], dry[1][i]];
            let into = (x[0] + x[1]) * 0.5;
            let mut ring = [0.0; 2];
            for (n, s) in self.strings.iter_mut().enumerate() {
                let y = s.line.read(s.length);
                s.damp += (y - s.damp) * 0.35;
                s.line.push(into * open * 0.12 + s.damp * if down { 0.996 } else { 0.93 });
                ring[n % 2] += y;
            }
            x = [x[0] + ring[0] * 0.35 * g(P::resonance), x[1] + ring[1] * 0.35 * g(P::resonance)];
            let wet = self.room.tick(x, room);
            x = [x[0] + wet[0] * room * 0.5, x[1] + wet[1] * room * 0.5];
            for (s, x) in x.iter_mut().enumerate() {
                for (shelf, state) in shelves.iter().zip(&mut self.tones[s]) {
                    *x = shelf.tick(state, *x);
                }
            }
            if tight > 0.0 {
                let down = self.squash.tick(x[0].abs().max(x[1].abs()), -14.0 - 16.0 * tight, 1.0 + 3.0 * tight, pole(0.006, cx.sr), pole(0.18, cx.sr));
                let k = db(down + 7.0 * tight);
                x = x.map(|x| x * k);
            }
            (out[0].l[i], out[0].r[i]) = (x[0] * level, x[1] * level);
        }
    }
}

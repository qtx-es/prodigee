//! The drum machine of 1982 that played recordings of a real kit from its chips:
//! 8 bits with a logarithmic scale, 28 to 35 thousand samples a second, a tenth
//! of a second for most of its sounds, and no filter after the converter. The
//! recordings are not those of the machine: they are drums by calculation, kept
//! in chips of the same size and played in the same way.
//! https://www.muzines.co.uk/articles/linndrum/5884

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log, notes};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use crate::params;
use std::f64::consts::TAU;
use std::sync::OnceLock;

/// Their names and their notes, which are those of General MIDI.
pub static PADS: [(&str, u8); 16] = [
    ("Bass", 36), ("Snare", 38), ("Sidestick", 37), ("Claps", 39), ("Low tom", 41), ("Mid tom", 45), ("High tom", 48), ("Closed hat", 42), ("Open hat", 46), ("Ride", 51), ("Crash", 49), ("Cowbell", 56), ("Tambourine", 54),
    ("Cabasa", 69), ("Low conga", 64), ("High conga", 62),
];

params! {
    kick: lin("Level", "Bass", -60.0, 6.0, 0.0, "dB"),
    kick_tune: lin("Tune", "Bass", -12.0, 12.0, 0.0, "st"),
    snare: lin("Level", "Snare", -60.0, 6.0, -1.0, "dB"),
    snare_tune: lin("Tune", "Snare", -12.0, 12.0, 0.0, "st"),
    stick: lin("Level", "Sidestick", -60.0, 6.0, -6.0, "dB"),
    stick_tune: lin("Tune", "Sidestick", -12.0, 12.0, 0.0, "st"),
    clap: lin("Level", "Claps", -60.0, 6.0, -5.0, "dB"),
    clap_tune: lin("Tune", "Claps", -12.0, 12.0, 0.0, "st"),
    tom: lin("Level", "Toms", -60.0, 6.0, -2.0, "dB"),
    high_tune: lin("High", "Toms", -12.0, 12.0, 5.0, "st"),
    mid_tune: lin("Mid", "Toms", -12.0, 12.0, 0.0, "st"),
    low_tune: lin("Low", "Toms", -12.0, 12.0, -5.0, "st"),
    conga: lin("Level", "Congas", -60.0, 6.0, -5.0, "dB"),
    conga_high: lin("High", "Congas", -12.0, 12.0, 0.0, "st"),
    conga_low: lin("Low", "Congas", -12.0, 12.0, -5.0, "st"),
    hat: lin("Level", "Hi-hat", -60.0, 6.0, -6.0, "dB"),
    hat_tune: lin("Tune", "Hi-hat", -12.0, 12.0, 0.0, "st"),
    hat_decay: log("Closed decay", "Hi-hat", 0.03, 0.5, 0.1, "s"),
    ride: lin("Ride", "Cymbals", -60.0, 6.0, -10.0, "dB"),
    ride_tune: lin("Ride tune", "Cymbals", -12.0, 12.0, 0.0, "st"),
    crash: lin("Crash", "Cymbals", -60.0, 6.0, -8.0, "dB"),
    crash_tune: lin("Crash tune", "Cymbals", -12.0, 12.0, 0.0, "st"),
    bell: lin("Cowbell", "Percussion", -60.0, 6.0, -9.0, "dB"),
    bell_tune: lin("Bell tune", "Percussion", -12.0, 12.0, 0.0, "st"),
    tamb: lin("Tamb", "Percussion", -60.0, 6.0, -9.0, "dB"),
    tamb_tune: lin("Tamb tune", "Percussion", -12.0, 12.0, 0.0, "st"),
    cabasa: lin("Cabasa", "Percussion", -60.0, 6.0, -9.0, "dB"),
    cabasa_tune: lin("Cabasa tune", "Percussion", -12.0, 12.0, 0.0, "st"),
    touch: choice("Dynamics", "Machine", &["as played", "of the machine"], 0),
    filter: lin("Filter", "Machine", 0.0, 1.0, 0.5, ""),
    spread: lin("Spread", "Machine", 0.0, 1.0, 0.5, ""),
    level: lin("Level", "Machine", -60.0, 6.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "beat_drum",
    title: "Beat Drum",
    about: "The digital drum machine of the pop of the eighties: an acoustic kit in chips of 8 bits, short, dry and with grain. Pitches: bass drum 36, sidestick 37, snare 38, claps 39, toms 41, 45, 48, closed hat 42, open hat 46, crash 49, ride 51, tambourine 54, cowbell 56, high conga 62, low conga 64, cabasa 69. It has twelve voices: the three toms share one, and so do the two congas and the hats, so each cuts the one before. Tuning plays the chip slower or faster, so a low sound is also longer and rougher: a snare or toms at -5 to -9 are a classic. `touch` of the machine gives only its own steps of loudness. It can play recordings in place of its own: `zones` with `low` and `high` at the pitch of the piece, which go through the same converter at the rate they were recorded, and are tuned, cut and filtered as the others. The length of the notes does not matter. `out` is all of it; the other outputs are some alone.",
    color: [92, 70, 52],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[audio("out"), audio("kick"), audio("snare"), audio("toms"), audio("metal"), audio("hands")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "From the box", group: "Beat", params: "level=0" },
        Preset { name: "Purple", group: "Beat", params: "snare_tune=-3 stick_tune=-9 stick=-2 high_tune=-1 mid_tune=-5 low_tune=-10 clap_tune=-2 hat_decay=0.07" },
        Preset { name: "Big radio", group: "Beat", params: "kick_tune=-1 snare=1 snare_tune=-2 clap=-4 tom=0 high_tune=2 mid_tune=-3 low_tune=-8 crash=-6" },
        Preset { name: "Tight and high", group: "Beat", params: "kick_tune=2 snare_tune=4 hat_tune=2 hat_decay=0.05 high_tune=8 mid_tune=3 low_tune=-1 filter=0.2" },
        Preset { name: "Slow chips", group: "Beat", params: "kick_tune=-5 snare_tune=-8 clap_tune=-7 hat_tune=-7 crash_tune=-8 ride_tune=-6 high_tune=-4 mid_tune=-8 low_tune=-12 filter=0" },
        Preset { name: "Only its steps", group: "Beat", params: "touch=of_the_machine spread=0.7" },
    ],
    sampler: true,
    zones: 32,
    latency: |_| 0,
    plugin: None,
    build: |sr| {
        chips();
        Box::new(Machine { voices: Default::default(), sr })
    },
};

/// What each voice plays: its bytes, and how many a second.
struct Chip {
    data: Vec<u8>,
    clock: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum V {
    Kick,
    Snare,
    Stick,
    Clap,
    Tom,
    Conga,
    Hat,
    Ride,
    Crash,
    Bell,
    Tamb,
    Cabasa,
}

const VOICES: usize = 12;

// ---- the converter

/// A byte is a sign, a segment that is twice the one before and sixteen steps.
fn decode(byte: u8) -> f64 {
    let (segment, step) = ((byte >> 4 & 7) as i32, (byte & 15) as i32);
    let size = (((2 * step + 33) << segment) - 33) as f64 / 8031.0;
    if byte & 128 != 0 { -size } else { size }
}

fn encode(x: f64) -> u8 {
    let size = (x.abs().min(1.0) * 8031.0) as i32 + 33;
    let segment = (31 - size.leading_zeros() as i32 - 5).clamp(0, 7);
    let step = ((size >> (segment + 1)) - 16).clamp(0, 15);
    (if x < 0.0 { 128 } else { 0 }) | (segment as u8) << 4 | step as u8
}

fn levels() -> &'static [f64; 256] {
    static LEVELS: OnceLock<[f64; 256]> = OnceLock::new();
    LEVELS.get_or_init(|| std::array::from_fn(|b| decode(b as u8)))
}

// ---- the kit that is recorded

struct Studio {
    x: Vec<f64>,
    sr: f64,
    noise: Noise,
}

impl Studio {
    fn new(long: usize, sr: f64, seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        for _ in 0..32 {
            noise.tick();
        }
        Studio { x: vec![0.0; long], sr, noise }
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * (self.noise.tick() * 0.5 + 0.5)
    }

    /// A mode that rings from `at`.
    fn ring(&mut self, at: f64, freq: f64, amp: f64, tau: f64, phase: f64) {
        if freq >= self.sr * 0.49 {
            return;
        }
        let (sin, cos) = (TAU * freq / self.sr).sin_cos();
        let fall = (-1.0 / (tau * self.sr)).exp();
        let (mut a, mut b) = ((phase * TAU).cos() * amp, (phase * TAU).sin() * amp);
        let from = (at * self.sr) as usize;
        for x in self.x.iter_mut().skip(from).take((tau * self.sr * 9.0) as usize) {
            *x += b;
            (a, b) = (fall * (a * cos - b * sin), fall * (a * sin + b * cos));
        }
    }

    /// A skin: its note starts higher, because the blow stretches it.
    fn skin(&mut self, freq: f64, amp: f64, tau: f64, up: f64, settle: f64) {
        let mut phase = 0.0;
        for (i, x) in self.x.iter_mut().enumerate() {
            let t = i as f64 / self.sr;
            *x += (phase * TAU).sin() * amp * (-t / tau).exp() * (t / 0.0004).min(1.0);
            phase += freq * (1.0 + up * (-t / settle).exp()) / self.sr;
        }
    }

    /// Noise in a band, with a shape in time.
    fn rush(&mut self, center: f64, q: f64, amp: f64, shape: impl Fn(f64) -> f64) {
        let c = SvfCoef::new(center, q, self.sr);
        let mut f = Svf::default();
        for i in 0..self.x.len() {
            let t = i as f64 / self.sr;
            let n = self.noise.tick();
            self.x[i] += f.tick(n, &c).1 * amp / q.sqrt() * shape(t);
        }
    }

    /// All that is under `freq` goes.
    fn thin(&mut self, freq: f64) {
        let c = SvfCoef::new(freq, 0.7, self.sr);
        let mut f = Svf::default();
        self.x.iter_mut().for_each(|x| *x = f.tick(*x, &c).2);
    }

    /// Through a hot tape, as loud as it goes, and into the chip.
    fn burn(mut self, hot: f64) -> Chip {
        let top = |x: &[f64]| x.iter().fold(1e-9, |m: f64, x| m.max(x.abs()));
        let k = hot / top(&self.x);
        self.x.iter_mut().for_each(|x| *x = (*x * k).tanh());
        let k = 0.98 / top(&self.x);
        let long = self.x.len();
        // the chip ends and the drum does not: its last part is turned down
        let tail = long / 6;
        let data = self.x.iter().enumerate().map(|(i, x)| encode(x * k * (((long - i) as f64 / tail as f64).min(1.0) * TAU / 4.0).sin().powi(2))).collect();
        Chip { data, clock: self.sr }
    }
}

const K: usize = 4096;

fn fall(tau: f64) -> impl Fn(f64) -> f64 {
    move |t| (-t / tau).exp()
}

fn record(v: usize) -> Chip {
    let mut s = Studio::new([K, K, K, K, 2 * K, 2 * K, 4 * K, 8 * K, 8 * K, K, K, K][v], [28000.0, 28000.0, 28000.0, 28000.0, 28000.0, 28000.0, 35000.0, 32000.0, 32000.0, 28000.0, 32000.0, 32000.0][v], 7919 * (v as u32 + 3));
    match v {
        0 => {
            // felt on a skin with a pillow inside
            for (freq, amp, tau, up, settle) in [(58.0, 1.0, 0.062, 1.1, 0.013), (96.0, 0.42, 0.036, 0.7, 0.011), (158.0, 0.24, 0.02, 0.4, 0.008), (247.0, 0.14, 0.014, 0.2, 0.006), (392.0, 0.1, 0.009, 0.1, 0.005)] {
                s.skin(freq, amp, tau, up, settle);
            }
            s.rush(2600.0, 0.9, 0.85, fall(0.0022));
            s.rush(5200.0, 1.2, 0.5, fall(0.0011));
            s.rush(420.0, 0.7, 0.16, fall(0.018));
            s.burn(1.5)
        }
        1 => {
            // two skins, a shell and the wires under them, close and loud
            for (freq, amp, tau) in [(186.0, 1.0, 0.045), (278.0, 0.45, 0.03), (331.0, 0.5, 0.034), (407.0, 0.24, 0.026), (516.0, 0.22, 0.022), (668.0, 0.15, 0.017), (897.0, 0.12, 0.013), (1240.0, 0.08, 0.01)] {
                s.skin(freq, amp, tau, 0.13, 0.007);
            }
            // the skin throws them, so they come a little later and shake with it
            let wires = |tau: f64| move |t: f64| (1.0 - (-t / 0.0012).exp()) * (-t / tau).exp() * (1.0 + 0.4 * (TAU * 186.0 * t).sin());
            s.rush(1900.0, 0.6, 0.75, wires(0.04));
            s.rush(4200.0, 0.6, 1.15, wires(0.052));
            s.rush(8200.0, 0.7, 0.95, wires(0.045));
            s.rush(3400.0, 0.8, 0.9, fall(0.0018));
            s.burn(2.1)
        }
        2 => {
            for (freq, amp, tau) in [(214.0, 0.22, 0.03), (468.0, 0.5, 0.02), (1010.0, 0.7, 0.012), (1720.0, 1.0, 0.0095), (2490.0, 0.65, 0.007), (3610.0, 0.4, 0.005), (5240.0, 0.25, 0.0032)] {
                let phase = s.between(0.0, 0.2);
                s.ring(0.0, freq, amp, tau, phase);
            }
            s.rush(4000.0, 0.7, 0.9, fall(0.0009));
            s.rush(900.0, 0.7, 0.1, fall(0.02));
            s.burn(1.3)
        }
        3 => {
            // some people that do not quite agree, four times over themselves
            for (at, loud) in [(0.0, 0.75), (0.0095, 0.85), (0.019, 0.9), (0.028, 1.0)] {
                for _ in 0..5 {
                    let (late, center, amp) = (at + s.between(0.0, 0.006), s.between(850.0, 2300.0), loud * s.between(0.5, 1.0));
                    s.rush(center, 1.6, amp, move |t| if t < late { 0.0 } else { (-(t - late) / 0.0035).exp() });
                }
            }
            s.rush(1300.0, 0.7, 0.9, |t| if t < 0.03 { 0.0 } else { (-(t - 0.03) / 0.032).exp() });
            s.thin(480.0);
            s.burn(1.6)
        }
        4 => {
            for (ratio, amp, tau) in [(1.0, 1.0, 0.11), (1.51, 0.42, 0.07), (1.99, 0.3, 0.05), (2.44, 0.2, 0.038), (2.89, 0.14, 0.03), (3.6, 0.1, 0.022), (4.7, 0.07, 0.015)] {
                s.skin(112.0 * ratio, amp, tau, 0.32, 0.026);
            }
            s.rush(1700.0, 0.7, 0.8, fall(0.0035));
            s.rush(4300.0, 0.9, 0.5, fall(0.0018));
            s.rush(380.0, 0.7, 0.14, fall(0.05));
            s.burn(1.4)
        }
        5 => {
            for (ratio, amp, tau) in [(1.0, 1.0, 0.085), (1.62, 0.28, 0.035), (2.21, 0.32, 0.03), (2.95, 0.18, 0.02), (3.7, 0.14, 0.015), (5.1, 0.09, 0.009)] {
                s.skin(262.0 * ratio, amp, tau, 0.07, 0.012);
            }
            s.rush(1500.0, 0.8, 0.75, fall(0.0032));
            s.rush(3800.0, 0.9, 0.35, fall(0.0015));
            s.burn(1.3)
        }
        // two plates that touch, thin
        6 => {
            plate(&mut s, 260, (2300.0, 16800.0), 8800.0, 1.1, (0.05, 0.16), 0.0008);
            s.rush(9500.0, 0.5, 5.0, fall(0.06));
            s.thin(2600.0);
            s.burn(1.3)
        }
        7 => {
            plate(&mut s, 240, (350.0, 15200.0), 5200.0, 1.5, (0.14, 0.5), 0.004);
            // the stick has a note of its own
            for (freq, amp, tau) in [(1210.0, 4.0, 0.12), (2380.0, 6.0, 0.16), (3140.0, 7.0, 0.2), (3970.0, 6.0, 0.16), (5230.0, 5.0, 0.12), (6810.0, 3.5, 0.09)] {
                let phase = s.between(0.0, 1.0);
                s.ring(0.0, freq, amp, tau, phase);
            }
            s.rush(5500.0, 0.6, 22.0, fall(0.0015));
            s.thin(420.0);
            s.burn(1.3)
        }
        8 => {
            plate(&mut s, 420, (240.0, 15600.0), 4300.0, 1.7, (0.16, 0.42), 0.006);
            s.rush(6500.0, 0.4, 22.0, |t| (1.0 - (-t / 0.003).exp()) * (-t / 0.11).exp());
            s.rush(2400.0, 0.6, 16.0, fall(0.008));
            s.thin(300.0);
            s.burn(1.9)
        }
        9 => {
            for (freq, amp, tau) in [(562.0, 1.0, 0.05), (845.0, 0.9, 0.045), (1492.0, 0.35, 0.03), (2051.0, 0.4, 0.028), (2774.0, 0.3, 0.02), (3368.0, 0.24, 0.016), (4410.0, 0.2, 0.012), (6120.0, 0.12, 0.008)] {
                let phase = s.between(0.0, 0.15);
                s.ring(0.0, freq, amp, tau, phase);
            }
            s.rush(3000.0, 0.7, 0.8, fall(0.0012));
            s.burn(1.7)
        }
        10 => {
            // the jingles fall one after another
            for (at, loud) in [(0.0, 1.0), (0.0045, 0.5), (0.011, 0.6), (0.021, 0.4), (0.036, 0.3), (0.056, 0.18)] {
                for _ in 0..26 {
                    let (freq, amp, tau, phase) = (s.between(3800.0, 13500.0), loud * s.between(0.2, 1.0), s.between(0.008, 0.045), s.between(0.0, 1.0));
                    s.ring(at, freq, amp, tau, phase);
                }
            }
            s.rush(9000.0, 0.6, 3.0, fall(0.012));
            s.thin(2500.0);
            s.burn(1.3)
        }
        _ => {
            // beads that turn around a cylinder
            for _ in 0..420 {
                let u = s.between(0.0, 1.0);
                // many at once, and then fewer
                let at = 0.012 * u.sqrt() + 0.03 * -(1.0 - s.between(0.0, 0.96)).ln();
                let (freq, amp, tau, phase) = (s.between(4800.0, 13000.0), s.between(0.15, 1.0), s.between(0.0003, 0.0012), s.between(0.0, 1.0));
                s.ring(at.min(0.125), freq, amp, tau, phase);
            }
            s.thin(3200.0);
            s.burn(1.3)
        }
    }
}

/// Metal: many modes that have nothing to do with each other. `mean`: the ones
/// that are louder, `wide` in octaves. The high ones wake up later.
fn plate(s: &mut Studio, many: usize, (low, high): (f64, f64), mean: f64, wide: f64, (short, long): (f64, f64), wake: f64) {
    for i in 0..many {
        // more of them the higher they are
        let u = (i as f64 + s.between(0.0, 1.0)) / many as f64;
        let freq = low + (high - low) * u;
        let away = (freq / mean).log2() / wide;
        let amp = (-away * away).exp() * s.between(0.25, 1.0);
        let tau = (long + (short - long) * u) * s.between(0.6, 1.3);
        let (at, phase) = (wake * u * s.between(0.0, 1.0), s.between(0.0, 1.0));
        s.ring(at, freq, amp, tau, phase);
    }
}

/// They are burnt once, all at the same time.
fn chips() -> &'static [Chip; VOICES] {
    static CHIPS: OnceLock<[Chip; VOICES]> = OnceLock::new();
    CHIPS.get_or_init(|| {
        let all: Vec<Chip> = std::thread::scope(|scope| {
            let each: Vec<_> = (0..VOICES).map(|v| scope.spawn(move || record(v))).collect();
            each.into_iter().map(|t| t.join().expect("a drum is recorded")).collect()
        });
        all.try_into().unwrap_or_else(|_| unreachable!("there is one for each voice"))
    })
}

// ---- the machine

/// The voice, the knob that tunes it and the way in which it is played.
fn button(pitch: u8) -> Option<(V, P, bool)> {
    Some(match pitch {
        35 | 36 => (V::Kick, P::kick_tune, false),
        37 => (V::Stick, P::stick_tune, false),
        38 | 40 => (V::Snare, P::snare_tune, false),
        39 => (V::Clap, P::clap_tune, false),
        41 | 43 => (V::Tom, P::low_tune, false),
        45 | 47 => (V::Tom, P::mid_tune, false),
        48 | 50 => (V::Tom, P::high_tune, false),
        42 | 44 => (V::Hat, P::hat_tune, true),
        46 => (V::Hat, P::hat_tune, false),
        49 | 52 | 55 | 57 => (V::Crash, P::crash_tune, false),
        51 | 53 | 59 => (V::Ride, P::ride_tune, false),
        54 => (V::Tamb, P::tamb_tune, false),
        56 => (V::Bell, P::bell_tune, false),
        62 | 63 => (V::Conga, P::conga_high, false),
        64 => (V::Conga, P::conga_low, false),
        69 | 70 | 82 => (V::Cabasa, P::cabasa_tune, false),
        _ => return None,
    })
}

#[derive(Default, Clone, Copy)]
struct Voice {
    on: bool,
    tune: usize,
    closed: bool,
    vel: f64,
    t: f64,
    /// Where it is in its chip, in bytes.
    at: f64,
    /// The recording that it plays in place of its chip.
    zone: Option<usize>,
    /// What the converter gives, and the sample that waits for the next step.
    held: f64,
    wait: f64,
    /// Four poles.
    poles: [f64; 4],
    pole: f64,
}

struct Machine {
    voices: [Voice; VOICES],
    sr: f64,
}

impl Voice {
    /// The converter holds each byte until the next one. That staircase is what
    /// it sounds like, and its steps are rounded only as much as is needed so
    /// that nothing folds back.
    fn tick(&mut self, get: impl Fn(usize) -> f64, step: f64) -> f64 {
        let mut now = 0.0;
        let end = self.at + step;
        let mut byte = self.at.ceil();
        if self.t == 0.0 {
            byte = 0.0;
        }
        while byte < end {
            let next = get(byte as usize);
            let jump = next - self.held;
            // how much of a sample ago it was
            let ago = (end - byte) / step;
            self.wait += jump * ago * ago * 0.5;
            now -= jump * (1.0 - ago) * (1.0 - ago) * 0.5;
            self.held = next;
            byte += 1.0;
        }
        self.at = end;
        let out = self.wait;
        self.wait = self.held + now;
        out
    }
}

impl Processor for Machine {
    fn process(&mut self, cx: &Context, p: &[f64], _: &Inputs, out: &mut [Signal]) {
        for s in out.iter_mut() {
            s.l.fill(0.0);
            s.r.fill(0.0);
        }
        let chips = chips();
        let keys = [P::kick, P::snare, P::stick, P::clap, P::tom, P::conga, P::hat, P::ride, P::crash, P::bell, P::tamb, P::cabasa];
        let mut next = cx.notes.iter().filter(|e| e.vel > 0.0).peekable();
        let amount = p[P::filter as usize];
        let gains = keys.map(|key| db(p[key as usize] + p[P::level as usize]));
        // how many bytes each sample advances
        let sr = self.sr;
        let speed = |n: usize, voice: &Voice| {
            let clock = voice.zone.and_then(|z| cx.zones.get(z)).map_or(chips[n].clock, |(_, take)| take.sr as f64);
            clock * (p[voice.tune] / 12.0).exp2() / sr
        };
        let mut steps: [f64; VOICES] = std::array::from_fn(|n| speed(n, &self.voices[n]));
        let levels = levels();
        for i in 0..BLOCK {
            while let Some(e) = next.next_if(|e| e.at <= i) {
                let Some((v, tune, closed)) = button(e.pitch) else { continue };
                let vel = match (p[P::touch as usize] > 0.5, v) {
                    (false, _) => e.vel,
                    (true, V::Snare) => [0.45, 0.7, 1.0][((e.vel * 3.0) as usize).min(2)],
                    (true, _) => if e.vel < 0.6 { 0.6 } else { 1.0 },
                };
                let zone = cx.zones.iter().position(|(z, _)| (z.low..=z.high).contains(&e.pitch) && (z.soft as f64..=z.hard as f64).contains(&e.vel));
                let voice = &mut self.voices[v as usize];
                // the converter jumps from where it was
                *voice = Voice { on: true, tune: tune as usize, closed, zone, vel: vel * vel.sqrt(), held: voice.held, wait: voice.wait, poles: voice.poles, pole: voice.pole, ..Default::default() };
                steps[v as usize] = speed(v as usize, voice);
            }
            for (n, voice) in self.voices.iter_mut().enumerate() {
                if !voice.on {
                    continue;
                }
                let chip = &chips[n];
                let step = steps[n];
                let (mut x, long) = match voice.zone.map(|z| cx.zones.get(z)) {
                    None => (voice.tick(|i| chip.data.get(i).map_or(0.0, |b| levels[*b as usize]), step), chip.data.len()),
                    Some(Some((zone, take))) => {
                        let gain = db(zone.gain as f64) * 0.5;
                        let get = |i: usize| take.left.get(i).zip(take.right.get(i)).map_or(0.0, |(l, r)| levels[encode((*l as f64 + *r as f64) * gain) as usize]);
                        (voice.tick(get, step), take.left.len())
                    }
                    // it was taken away while it sounded
                    Some(None) => (voice.tick(|_| 0.0, step), 0),
                };
                // those with a skin have a filter that lets the blow through and
                // then closes over the noise of the bits
                if i % 16 == 0 || voice.t == 0.0 {
                    let under = [900.0, 0.0, 0.0, 0.0, 1300.0, 2600.0][n.min(5)];
                    let open = if n < 6 && under > 0.0 {
                        let low = under * (15000.0f64 / under).powf(1.0 - amount);
                        low + (15000.0 - low) * (-(voice.t - 0.02).max(0.0) / 0.018).exp()
                    } else {
                        15000.0
                    };
                    voice.pole = 1.0 - (-TAU * open / self.sr).exp();
                }
                let skins = matches!(n, 0 | 4 | 5);
                for pole in voice.poles.iter_mut().take(if skins { 4 } else { 1 }) {
                    *pole += (x - *pole) * voice.pole;
                    x = *pole;
                }
                if voice.closed {
                    x *= (-voice.t / (p[P::hat_decay as usize] / 4.0)).exp();
                }
                voice.t += 1.0 / self.sr;
                if voice.at > long as f64 + 8.0 * step + 1.0 && x.abs() < 1e-5 || voice.closed && voice.t > p[P::hat_decay as usize] * 2.5 {
                    *voice = Voice::default();
                }
                let x = x * gains[n] * voice.vel;
                let pan = p[P::spread as usize] * [0.0, 0.0, 0.3, -0.2, [0.0, 0.7, 0.1, -0.6][tom(voice.tune)], [0.0, 0.0, 0.5, 0.2][tom(voice.tune)], -0.6, 0.7, -0.8, 0.5, -0.5, 0.6][n];
                let own = match n {
                    0 => 1,
                    1 => 2,
                    4 | 5 => 3,
                    6..=8 => 4,
                    _ => 5,
                };
                for k in [0, own] {
                    out[k].l[i] += x * (1.0 - f64::max(pan, 0.0));
                    out[k].r[i] += x * (1.0 + f64::min(pan, 0.0));
                }
            }
        }
    }
}

/// Which of those that share a voice: low, mid, high, or none.
fn tom(tune: usize) -> usize {
    [P::low_tune, P::mid_tune, P::high_tune].iter().position(|k| *k as usize == tune).map_or(if tune == P::conga_high as usize { 2 } else if tune == P::conga_low as usize { 3 } else { 0 }, |i| i + 1)
}

/// The pieces that a recording is for, by the name of its file. A tom or a
/// conga alone is for all of them, as in the machine.
pub fn pieces(name: &str) -> &'static [u8] {
    let name = name.to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).collect();
    let is = |all: &[&str]| words.iter().any(|w| all.contains(w));
    let has = |all: &[&str]| all.iter().any(|a| name.contains(a));
    let (low, mid, high) = (is(&["low", "lo", "l", "floor"]), is(&["mid", "middle", "m", "med"]), is(&["high", "hi", "h"]));
    if has(&["stick", "rim"]) || is(&["rs", "ss"]) {
        &[37]
    } else if has(&["snare"]) || is(&["sd", "sn"]) {
        &[38]
    } else if has(&["clap"]) || is(&["cp"]) {
        &[39]
    } else if has(&["conga"]) || is(&["lc", "hc"]) {
        if low || has(&["loconga", "lowconga"]) || is(&["lc"]) { &[64] } else if high || has(&["hiconga", "highconga"]) || is(&["hc"]) { &[62] } else { &[64, 62] }
    } else if words.iter().any(|w| w.starts_with("tom")) || is(&["lowtom", "lotom", "midtom", "hightom", "hitom", "lt", "mt", "ht"]) {
        if low || is(&["lowtom", "lotom", "lt"]) { &[41] } else if mid || is(&["midtom", "mt"]) { &[45] } else if high || is(&["hightom", "hitom", "ht"]) { &[48] } else { &[41, 45, 48] }
    } else if has(&["hat", "hh"]) || is(&["ch", "oh"]) {
        if has(&["open", "hho", "ohh"]) || is(&["oh", "o"]) { &[46] } else if has(&["clos", "hhc", "chh"]) || is(&["ch", "c"]) { &[42] } else { &[42, 46] }
    } else if has(&["ride"]) || is(&["rd"]) {
        &[51]
    } else if has(&["crash", "cymbal"]) || is(&["cr", "cy"]) {
        &[49]
    } else if has(&["bell"]) || is(&["cb"]) {
        &[56]
    } else if has(&["tamb"]) {
        &[54]
    } else if has(&["cabasa", "shaker"]) {
        &[69]
    } else if has(&["kick", "bass"]) || is(&["bd"]) {
        &[36]
    } else {
        &[]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As in the machine: half a second of memory for the hat, a second for the cymbals.
    #[test]
    fn the_chips_are_full_and_end_in_silence() {
        for (v, chip) in chips().iter().enumerate() {
            let x: Vec<f64> = chip.data.iter().map(|b| decode(*b)).collect();
            let top = x.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
            let mean = x.iter().sum::<f64>() / x.len() as f64;
            assert!(chip.data.len().is_power_of_two() && top > 0.9 && x[x.len() - 1].abs() < 0.01 && mean.abs() < 0.03, "{v}: {} {top} {mean}", x.len());
        }
    }

    #[test]
    fn the_name_of_a_file_tells_the_piece() {
        for (name, right) in [
            ("BD_01", &[36][..]), ("Bass Drum", &[36]), ("snare 2", &[38]), ("Sidestick", &[37]), ("Hi Tom", &[48]), ("tom-low", &[41]), ("tom", &[41, 45, 48]), ("HiHat Open", &[46]), ("hat closed", &[42]), ("hihat", &[42, 46]),
            ("conga hi", &[62]), ("Conga", &[64, 62]), ("cowbell", &[56]), ("cabasa", &[69]), ("claps", &[39]), ("tambourine", &[54]), ("custom", &[]),
        ] {
            assert_eq!(pieces(name), right, "{name}");
        }
    }

    #[test]
    fn the_converter_is_logarithmic() {
        for b in 0..=255u8 {
            // there are two zeros
            assert!(encode(decode(b)) == b || b == 128, "{b}");
        }
        assert!(decode(127) == 1.0 && decode(255) == -1.0);
        for x in [0.9, 0.3, 0.02, 0.004, -0.5] {
            assert!((decode(encode(x)) - x).abs() < x.abs() * 0.04 + 0.0003, "{x}");
        }
    }
}

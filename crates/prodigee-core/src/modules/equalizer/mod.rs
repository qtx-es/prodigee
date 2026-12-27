use crate::catalog::{Param, Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Quad, Smooth, Still, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::collections::BTreeMap;

mod band;
mod line;
mod spectral;

use band::{MOST, sections};
pub use band::{has_gain, has_slope};
use line::Line;
use spectral::{Spectral, is_spectral};

const TYPES: &[&str] = &["bell", "low shelf", "high shelf", "low cut", "high cut", "notch", "band pass", "tilt", "flat tilt", "all pass"];
const SLOPES: &[&str] = &["6", "12", "18", "24", "36", "48", "72", "96", "wall"];
const PHASES: &[&str] = &["live", "linear", "natural", "linear short", "linear long"];

macro_rules! bands {
    ($($n:literal $kind:literal $freq:literal,)*) => {
        static PARAMS: &[Param] = &[
            $(
                choice("On", concat!("Band ", $n), &["off", "on", "bypassed"], 0).key(concat!("b", $n, "_on")),
                choice("Type", concat!("Band ", $n), TYPES, $kind).key(concat!("b", $n, "_type")),
                log("Freq", concat!("Band ", $n), 10.0, 24000.0, $freq, "Hz").key(concat!("b", $n, "_freq")),
                lin("Gain", concat!("Band ", $n), -30.0, 30.0, 0.0, "dB").key(concat!("b", $n, "_gain")),
                log("Q", concat!("Band ", $n), 0.025, 40.0, 0.8, "").key(concat!("b", $n, "_q")),
                choice("Where", concat!("Band ", $n), &["stereo", "middle", "sides", "left", "right"], 0).key(concat!("b", $n, "_side")),
                lin("Range", concat!("Band ", $n), -30.0, 30.0, 0.0, "dB").key(concat!("b", $n, "_range")),
                lin("Threshold", concat!("Band ", $n), -80.0, 0.0, -30.0, "dB").key(concat!("b", $n, "_threshold")),
                choice("Slope", concat!("Band ", $n), SLOPES, 1).key(concat!("b", $n, "_slope")),
                log("Attack", concat!("Band ", $n), 0.1, 10.0, 1.0, "x").key(concat!("b", $n, "_attack")),
                log("Release", concat!("Band ", $n), 0.1, 10.0, 1.0, "x").key(concat!("b", $n, "_release")),
                choice("Key", concat!("Band ", $n), &["itself", "sidechain"], 0).key(concat!("b", $n, "_key")),
                choice("Spectral", concat!("Band ", $n), &["off", "on"], 0).key(concat!("b", $n, "_spectral")),
                choice("Auto", concat!("Band ", $n), &["off", "on"], 0).key(concat!("b", $n, "_auto")),
            )*
            choice("Phase", "Output", PHASES, 0).key("phase"),
            choice("Character", "Output", &["clean", "subtle", "warm"], 0).key("character"),
            lin("Scale", "Output", 0.0, 2.0, 1.0, "x").key("scale"),
            choice("Auto gain", "Output", &["off", "on"], 0).key("auto"),
            choice("Polarity", "Output", &["normal", "inverted"], 0).key("polarity"),
            lin("Balance", "Output", -1.0, 1.0, 0.0, "").key("balance"),
            lin("Level", "Output", -30.0, 30.0, 0.0, "dB").key("level"),
        ];
    };
}
bands! {
    1 1 60.0, 2 0 150.0, 3 0 500.0, 4 0 1500.0, 5 0 5000.0, 6 2 12000.0,
    7 0 1000.0, 8 0 1000.0, 9 0 1000.0, 10 0 1000.0, 11 0 1000.0, 12 0 1000.0,
    13 0 1000.0, 14 0 1000.0, 15 0 1000.0, 16 0 1000.0, 17 0 1000.0, 18 0 1000.0,
    19 0 1000.0, 20 0 1000.0, 21 0 1000.0, 22 0 1000.0, 23 0 1000.0, 24 0 1000.0,
}

pub const BANDS: usize = 24;
/// How many parameters each band has, in this order.
pub const EACH: usize = 14;
/// Where those of the output start.
pub const OUTPUT: usize = BANDS * EACH;
const PHASE: usize = OUTPUT;
const CHARACTER: usize = OUTPUT + 1;
const SCALE: usize = OUTPUT + 2;
const AUTO: usize = OUTPUT + 3;
const POLARITY: usize = OUTPUT + 4;
const BALANCE: usize = OUTPUT + 5;
const LEVEL: usize = OUTPUT + 6;

fn active(p: &[f32]) -> bool {
    p[0] == 1.0
}

/// Its gain, with the knob that makes all the curve more or less.
fn gain_of(p: &[f32], scale: f32) -> f32 {
    (p[3] * scale).clamp(-36.0, 36.0)
}

pub static SPEC: Spec = Spec {
    kind: "equalizer",
    title: "Equalizer",
    about: "The big equalizer: 24 bands whose curves are those of analog filters up to the end of the spectrum. A band does nothing until its `_on` is on. `_slope` is in dB per octave: of the cuts, and also of shelves, bells (steeper, they get a flat top), notches and band passes. `flat tilt` turns the whole spectrum in a straight line around its frequency; `all pass` only moves the phase. Each one works in both sides, in the middle, in the sides, left or right. With a range (`_range`) it becomes dynamic: when what it listens to goes over its threshold, its gain moves up to that far; negative, it holds a resonance or the esses only when they jump out. `_auto` finds the threshold by itself, `_key` listens to what is connected to `sidechain`, so that a pad makes way for the voice only where it needs to, and `_spectral` moves only the frequencies that jump out inside of the band, and not all of it: the best for harsh voices, cymbals and resonances that move (41 ms of delay). `_attack` and `_release` multiply its own times. `phase`: live does not delay; natural keeps the phase of the analog filters up to the end (11 ms); linear does not turn the phase (43 ms, and some echo before the hits), short for hits and long for deep lows: for masters and parallel tracks, not to play live. The song makes up for all of those delays. `scale` makes all the curve more or less, and `character` adds a transformer or a tube. `eq` is enough for small corrections.",
    color: [40, 74, 104],
    params: PARAMS,
    inputs: &[audio("in"), audio("sidechain")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    latency: |p| line::late(p[PHASE] as usize) + if p[..OUTPUT].as_chunks::<EACH>().0.iter().any(|p| is_spectral(p)) { spectral::LATE } else { 0 } + if p[CHARACTER] > 0.5 { Quad::LATE } else { 0 },
    build: |_| Box::new(Equalizer {
        bands: Default::default(),
        line: Line::new(),
        phase: line::LIVE,
        started: false,
        spectral: Spectral::new(),
        spectral_on: false,
        spectral_moves: [0.0; BANDS],
        quad: Quad::default(),
        curves: Default::default(),
        listening: 0,
        ear: Default::default(),
        level: [0.0; 2],
        louder: (Vec::with_capacity(OUTPUT + 3), 0.0),
    }),
};

/// Before the slopes were apart, they were in the name of the type.
pub fn renew(params: &mut BTreeMap<String, f32>) {
    if params.contains_key("b1_slope") {
        return;
    }
    for band in 1..=12 {
        let Some(kind) = params.get_mut(&format!("b{band}_type")) else { continue };
        let (now, slope) = match *kind as usize {
            3 => (3.0, 1.0),
            4 => (3.0, 3.0),
            5 => (3.0, 5.0),
            6 => (4.0, 1.0),
            7 => (4.0, 3.0),
            8 => (4.0, 5.0),
            9 => (5.0, 1.0),
            10 => (6.0, 1.0),
            11 => (7.0, 1.0),
            12 => (3.0, 7.0),
            13 => (4.0, 7.0),
            same => (same as f32, 1.0),
        };
        *kind = now;
        params.insert(format!("b{band}_slope"), slope);
    }
    if let Some(speed) = params.remove("speed") {
        for band in 1..=12 {
            params.insert(format!("b{band}_attack"), 1.0 / speed.max(0.1));
            params.insert(format!("b{band}_release"), 1.0 / speed.max(0.1));
        }
    }
}

const PRESETS: &[Preset] = &[
    Preset { name: "Clear voice", group: "Tracks", params: "b1_on=on b2_on=on b4_on=on b5_on=on b6_on=on b1_type=low_cut b1_slope=24 b1_freq=85 b2_freq=280 b2_gain=-2.5 b2_q=1.1 b4_freq=3200 b4_gain=2 b5_freq=6800 b5_q=2.5 b5_range=-7 b5_threshold=-34 b6_freq=11000 b6_gain=2.5" },
    Preset { name: "Esses", group: "Tracks", params: "b5_on=on b5_freq=7000 b5_q=1.8 b5_range=-12 b5_threshold=-38 b5_attack=0.5 b5_release=0.5" },
    Preset { name: "Kick", group: "Tracks", params: "b1_on=on b2_on=on b5_on=on b1_type=bell b1_freq=58 b1_gain=4 b1_q=1.3 b2_freq=330 b2_gain=-5 b2_q=1 b5_freq=4200 b5_gain=4 b5_q=0.9" },
    Preset { name: "Bass", group: "Tracks", params: "b1_on=on b2_on=on b3_on=on b4_on=on b6_on=on b1_type=low_cut b1_slope=24 b1_freq=32 b2_freq=95 b2_gain=2.5 b3_freq=320 b3_gain=-2.5 b4_freq=1100 b4_gain=2 b6_type=high_cut b6_slope=12 b6_freq=9000" },
    Preset { name: "Room for the voice", group: "Tracks", params: "b4_on=on b5_on=on b4_freq=2600 b4_gain=-2 b4_q=0.7 b4_side=middle b5_freq=7000 b5_gain=1.5 b5_side=sides" },
    Preset { name: "Resonances, by themselves", group: "Tracks", params: "b1_on=on b1_freq=2500 b1_q=0.25 b1_range=-9 b1_spectral=on b1_auto=on" },
    Preset { name: "Smooth cymbals", group: "Tracks", params: "b1_on=on b1_type=high_shelf b1_freq=4500 b1_range=-8 b1_spectral=on b1_auto=on b1_release=0.6" },
    Preset { name: "Make way for the key", group: "Tracks", params: "b1_on=on b1_freq=2200 b1_q=0.6 b1_range=-6 b1_key=sidechain b1_auto=on b1_side=middle" },
    Preset { name: "Brighter, in a straight line", group: "Mix", params: "b1_on=on b1_type=flat_tilt b1_freq=700 b1_gain=2" },
    Preset { name: "Master, air and floor", group: "Mix", params: "b1_on=on b2_on=on b3_on=on b6_on=on b1_type=low_cut b1_slope=24 b1_freq=24 b2_type=low_shelf b2_freq=70 b2_gain=1 b3_freq=280 b3_gain=-1 b3_q=0.6 b6_freq=11000 b6_gain=1.5 b6_q=0.6" },
    Preset { name: "Lows in the center", group: "Mix", params: "b1_on=on b1_type=low_cut b1_slope=24 b1_freq=130 b1_side=sides" },
    Preset { name: "Calm the harshness", group: "Mix", params: "b4_on=on b5_on=on b4_freq=2700 b4_q=1.2 b4_range=-5 b4_threshold=-32 b5_freq=4800 b5_q=1.4 b5_range=-5 b5_threshold=-36" },
    Preset { name: "Telephone", group: "Effect", params: "b1_on=on b4_on=on b6_on=on b1_type=low_cut b1_slope=48 b1_freq=420 b4_freq=1500 b4_gain=6 b6_type=high_cut b6_slope=48 b6_freq=3200 level=6" },
];

/// Decibels at a frequency, for drawing it: of one band, or of all of them.
/// `values` are the parameters in the order of the catalog.
pub fn response(values: &[f32], band: Option<usize>, freqs: &[f32]) -> Vec<f32> {
    let mut out = vec![if band.is_none() { values[LEVEL] } else { 0.0 }; freqs.len()];
    for (n, p) in values[..OUTPUT].as_chunks::<EACH>().0.iter().enumerate() {
        // one that is bypassed can be drawn alone
        if !active(p) && band.is_none() || p[0] < 0.5 || band.is_some_and(|b| b != n) {
            continue;
        }
        let filters = sections(p, gain_of(p, values[SCALE]));
        for (y, freq) in out.iter_mut().zip(freqs) {
            *y += to_db(filters.at(*freq as f64).size() as f32);
        }
    }
    out
}

/// The parameters of a band, to change them from its drawing.
pub fn param(band: usize, which: usize) -> &'static Param {
    &PARAMS[band * EACH + which]
}

struct Band {
    states: [[BiquadState; MOST]; 2],
    filters: [Biquad; MOST],
    count: usize,
    /// What the filters were made with.
    made: [f32; 5],
    ear: [BiquadState; 2],
    loud: f32,
    /// How loud it usually is, in dB.
    usual: f32,
    /// Decibels that the dynamic part adds.
    moved: f32,
    awake: bool,
}

impl Default for Band {
    fn default() -> Self {
        Band { states: Default::default(), filters: [Biquad::default(); MOST], count: 0, made: [f32::NAN; 5], ear: Default::default(), loud: 0.0, usual: -90.0, moved: 0.0, awake: false }
    }
}

impl Band {
    fn design(&mut self, p: &[f32], gain: f32, sr: f32) {
        let now = [p[1], p[2], p[4], p[8], gain];
        if now == self.made {
            return;
        }
        self.made = now;
        self.count = 0;
        for section in sections(p, gain).iter() {
            self.filters[self.count] = section.digital(sr);
            self.count += 1;
        }
    }
}

struct Equalizer {
    bands: [Band; BANDS],
    line: Line,
    phase: usize,
    started: bool,
    spectral: Spectral,
    spectral_on: bool,
    spectral_moves: [f32; BANDS],
    quad: Quad,
    curves: [(Smooth, Still); 2],
    /// The band that is heard alone, from 1.
    listening: usize,
    ear: [[BiquadState; 2]; 2],
    level: [f32; 2],
    /// The parameters for which the automatic gain was found, and the gain.
    louder: (Vec<f32>, f32),
}

/// How often the dynamic bands change.
const PART: usize = 16;

/// What a band hears: where it acts.
fn ear(p: &[f32], sr: f32) -> Biquad {
    let (kind, freq, q) = (p[1] as usize, p[2], p[4]);
    match kind {
        band::LOW_SHELF | band::LOW_CUT => Biquad::lowpass(freq, 0.707, sr),
        band::HIGH_SHELF | band::HIGH_CUT => Biquad::highpass(freq, 0.707, sr),
        _ => Biquad::band(freq, q.clamp(0.4, 20.0), sr),
    }
}

/// To the middle and the sides, if the band works there. Back with `false`.
fn sides(x: &mut [[f32; BLOCK]; 2], side: usize, there: bool) {
    if side != 1 && side != 2 {
        return;
    }
    let k = if there { 0.5 } else { 1.0 };
    for i in 0..BLOCK {
        (x[0][i], x[1][i]) = ((x[0][i] + x[1][i]) * k, (x[0][i] - x[1][i]) * k);
    }
}

/// Those that a band changes of the two, once they are where it works.
fn which(side: usize) -> std::ops::Range<usize> {
    match side {
        0 => 0..2,
        1 | 3 => 0..1,
        _ => 1..2,
    }
}

impl Processor for Equalizer {
    #[allow(clippy::needless_range_loop)]
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        let key = inputs.get(1).map(|s| [s.l, s.r]);
        let scale = p[SCALE];
        let phase = p[PHASE] as usize;
        if phase != self.phase {
            self.phase = phase;
            self.bands = Default::default();
            self.line.turn_to(phase);
        }
        let live = phase == line::LIVE;
        if !live {
            self.line.step(p, cx.sr);
            // at the start of the song nothing can be missing; later it would take
            // too long, and it is better to be quiet for a moment
            while !self.started && !self.line.ready() {
                self.line.step(p, cx.sr);
            }
            if self.line.ready() {
                self.line.tick(&mut x);
            } else {
                x = [[0.0; BLOCK]; 2];
            }
        }
        self.started = true;
        let bands = p[..OUTPUT].as_chunks::<EACH>().0;
        let spectral = bands.iter().any(|p| is_spectral(p));
        for (band, p) in self.bands.iter_mut().zip(bands) {
            let moves = p[6].abs() > 0.05 && has_gain(p[1]) && !is_spectral(p);
            if !active(p) || !live && !moves {
                if band.awake {
                    *band = Band::default();
                }
                continue;
            }
            band.awake = true;
            let (freq, side) = (p[2], p[5] as usize);
            sides(&mut x, side, true);
            // the rest of the curve is in the other filter
            let still = if live { gain_of(p, scale) } else { 0.0 };
            if moves {
                let ear = ear(p, cx.sr);
                // the lower it listens, the slower it can be
                let (up, down) = (pole((0.004 + 0.5 / freq) * p[9], cx.sr), pole((0.09 + 2.0 / freq) * p[10], cx.sr));
                let usual = pole(2.5, cx.sr / BLOCK as f32);
                // with nothing connected there, it hears silence
                let mut other = (p[11] > 0.5).then(|| key.unwrap_or([[0.0; BLOCK]; 2]));
                if let Some(other) = &mut other {
                    sides(other, side, true);
                }
                for from in (0..BLOCK).step_by(PART) {
                    let heard = other.as_ref().unwrap_or(&x);
                    for i in from..from + PART {
                        let level = which(side).map(|c| ear.tick(&mut band.ear[c], heard[c][i]).abs()).fold(0.0, f32::max);
                        band.loud += (level - band.loud) * if level > band.loud { up } else { down };
                    }
                    let level = to_db(band.loud);
                    // all of it when it is 10 dB over
                    let threshold = if p[13] > 0.5 { band.usual - 2.0 } else { p[7] };
                    band.moved = p[6] * scale * if level < -78.0 { 0.0 } else { ((level - threshold) / 10.0).clamp(0.0, 1.0) };
                    band.design(p, still + band.moved, cx.sr);
                    let Band { filters, states, count, .. } = band;
                    for c in which(side) {
                        for (filter, state) in filters[..*count].iter().zip(&mut states[c]) {
                            x[c][from..from + PART].iter_mut().for_each(|x| *x = filter.tick(state, *x));
                        }
                    }
                }
                // silence does not count
                let level = to_db(band.loud);
                if level > -70.0 {
                    band.usual = if band.usual < -80.0 { level } else { band.usual + (level - band.usual) * usual };
                }
            } else {
                band.moved = 0.0;
                band.design(p, still, cx.sr);
                let Band { filters, states, count, .. } = band;
                for c in which(side) {
                    for (filter, state) in filters[..*count].iter().zip(&mut states[c]) {
                        x[c].iter_mut().for_each(|x| *x = filter.tick(state, *x));
                    }
                }
            }
            sides(&mut x, side, false);
        }
        if spectral {
            if !self.spectral_on {
                self.spectral.clear();
            }
            self.spectral.tick(&mut x, p, scale, cx.sr, &mut self.spectral_moves);
        } else {
            self.spectral_moves = [0.0; BANDS];
        }
        self.spectral_on = spectral;
        let character = p[CHARACTER] as usize;
        if character > 0 {
            let mut fine = self.quad.up(&x[0], &x[1]);
            for (x, (smooth, still)) in fine.iter_mut().zip(&mut self.curves) {
                for x in x {
                    let z = *x as f64;
                    let y = if character == 1 {
                        // iron: both halves the same, late and soft
                        smooth.tick(z * 0.6, |z| z / (1.0 + z * z).sqrt(), |z| (1.0 + z * z).sqrt()) / 0.6
                    } else {
                        // a tube, that is not in the middle of its curve
                        const AT: f64 = 0.3;
                        let slope = 1.0 - AT.tanh().powi(2);
                        let ln_cosh = |x: f64| x.abs() + (-2.0 * x.abs()).exp().ln_1p() - std::f64::consts::LN_2;
                        (smooth.tick(z + AT, f64::tanh, ln_cosh) - AT.tanh()) / slope
                    };
                    *x = still.tick(y, 0.9999) as f32;
                }
            }
            x = self.quad.down(&fine);
        }
        if let Some(p) = bands.get(self.listening.wrapping_sub(1)) {
            let (ear, side) = (ear(p, cx.sr), p[5] as usize);
            sides(&mut x, side, true);
            for (c, x) in x.iter_mut().enumerate() {
                for x in x {
                    let y = ear.tick(&mut self.ear[c][0], *x);
                    *x = if which(side).contains(&c) { ear.tick(&mut self.ear[c][1], y) } else { 0.0 };
                }
            }
            sides(&mut x, side, false);
        }
        let auto = if p[AUTO] > 0.5 {
            if self.louder.0 != p[..OUTPUT + 3] {
                self.louder.0.clear();
                self.louder.0.extend_from_slice(&p[..OUTPUT + 3]);
                self.louder.1 = louder(p);
            }
            self.louder.1
        } else {
            0.0
        };
        let level = db(p[LEVEL] - auto) * if p[POLARITY] > 0.5 { -1.0 } else { 1.0 };
        let level = [level * (1.0 - p[BALANCE]).min(1.0), level * (1.0 + p[BALANCE]).min(1.0)];
        let from = if self.level == [0.0; 2] { level } else { self.level };
        self.level = level;
        for i in 0..BLOCK {
            let at = |c: usize| x[c][i] * (from[c] + (level[c] - from[c]) * (i + 1) as f32 / BLOCK as f32);
            (out[0].l[i], out[0].r[i]) = (at(0), at(1));
        }
    }

    fn reduction(&self) -> f32 {
        self.bands.iter().map(|b| -b.moved).chain(self.spectral_moves.map(|x| -x)).fold(0.0, f32::max)
    }

    fn tell(&self, said: &mut [f32; SAID]) {
        for ((s, b), spectral) in said.iter_mut().zip(&self.bands).zip(self.spectral_moves) {
            *s = b.moved + spectral;
        }
    }

    fn listen(&mut self, part: usize) {
        self.listening = part;
    }
}

/// Decibels that the curve adds to a sound like music: as much in each octave,
/// and less at the ends, where it is heard less.
fn louder(p: &[f32]) -> f32 {
    const AT: usize = 20;
    let mut power = [1f32; AT];
    let freq = |i: usize| 50.0 * 300f64.powf(i as f64 / (AT - 1) as f64);
    for band in p[..OUTPUT].as_chunks::<EACH>().0.iter().filter(|p| active(*p)) {
        let filters = sections(band, gain_of(band, p[SCALE]));
        // one of the two halves of the sound
        let part = if band[5] > 0.5 { 0.5 } else { 1.0 };
        for (i, power) in power.iter_mut().enumerate() {
            let gain = filters.at(freq(i)).size() as f32;
            *power *= 1.0 + (gain * gain - 1.0) * part;
        }
    }
    let weight = |i: usize| if (2..AT - 2).contains(&i) { 1.0 } else { 0.5 };
    let sum: f32 = power.iter().enumerate().map(|(i, x)| x * weight(i)).sum();
    10.0 * (sum / (AT as f32 - 2.0)).max(1e-3).log10()
}

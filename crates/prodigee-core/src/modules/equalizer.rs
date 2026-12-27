use crate::catalog::{Param, Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Convolver, db, fft, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

const TYPES: &[&str] = &["bell", "low shelf", "high shelf", "low cut 12", "low cut 24", "low cut 48", "high cut 12", "high cut 24", "high cut 48", "notch", "band pass", "tilt", "low cut 96", "high cut 96"];

macro_rules! bands {
    ($($n:literal $kind:literal $freq:literal,)*) => {
        static PARAMS: &[Param] = &[
            $(
                choice("On", concat!("Band ", $n), &["off", "on"], 0).key(concat!("b", $n, "_on")),
                choice("Type", concat!("Band ", $n), TYPES, $kind).key(concat!("b", $n, "_type")),
                log("Freq", concat!("Band ", $n), 20.0, 20000.0, $freq, "Hz").key(concat!("b", $n, "_freq")),
                lin("Gain", concat!("Band ", $n), -24.0, 24.0, 0.0, "dB").key(concat!("b", $n, "_gain")),
                log("Q", concat!("Band ", $n), 0.1, 20.0, 0.8, "").key(concat!("b", $n, "_q")),
                choice("Where", concat!("Band ", $n), &["stereo", "middle", "sides"], 0).key(concat!("b", $n, "_side")),
                lin("Range", concat!("Band ", $n), -24.0, 24.0, 0.0, "dB").key(concat!("b", $n, "_range")),
                lin("Threshold", concat!("Band ", $n), -70.0, 0.0, -30.0, "dB").key(concat!("b", $n, "_threshold")),
            )*
            choice("Phase", "Output", &["live", "linear"], 0).key("phase"),
            log("Speed", "Output", 0.25, 4.0, 1.0, "x").key("speed"),
            choice("Auto gain", "Output", &["off", "on"], 0).key("auto"),
            lin("Level", "Output", -24.0, 24.0, 0.0, "dB").key("level"),
        ];
    };
}
bands! {
    1 1 60.0, 2 0 150.0, 3 0 500.0, 4 0 1500.0, 5 0 5000.0, 6 2 12000.0,
    7 0 1000.0, 8 0 1000.0, 9 0 1000.0, 10 0 1000.0, 11 0 1000.0, 12 0 1000.0,
}

pub const BANDS: usize = 12;
/// How many parameters each band has, in this order.
pub const EACH: usize = 8;
/// Where those of the output start.
pub const OUTPUT: usize = BANDS * EACH;
const PHASE: usize = OUTPUT;
const SPEED: usize = OUTPUT + 1;
const AUTO: usize = OUTPUT + 2;
const LEVEL: usize = OUTPUT + 3;

/// Its gain counts, and it can be dynamic.
pub fn has_gain(kind: f32) -> bool {
    matches!(kind as usize, 0..=2 | 11)
}

pub static SPEC: Spec = Spec {
    kind: "equalizer",
    title: "Equalizer",
    about: "The big equalizer: twelve bands whose curves are those of analog filters up to 20 kHz. A band does nothing until its `_on` is on. Each one can be of any type, and work in both sides, in the middle or in the sides. With a range (`_range`) it becomes dynamic: when what it listens to goes over its threshold, its gain moves up to that far; negative, it holds a resonance or the esses only when they jump out. The cuts are of 12 to 96 dB per octave. `phase` linear does not turn the phase, at the price of 43 ms of delay (the song makes up for it) and some echo before the hits: for masters and parallel tracks, not to play live. `auto` keeps the loudness while the curve changes. `eq` is enough for small corrections.",
    color: [40, 74, 104],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    latency: |p| if p[PHASE] > 0.5 { Convolver::LATE } else { 0 },
    build: |_| Box::new(Equalizer { line: Line::new(), ..Default::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Clear voice", group: "Tracks", params: "b1_on=on b2_on=on b4_on=on b5_on=on b6_on=on b1_type=low_cut_24 b1_freq=85 b2_freq=280 b2_gain=-2.5 b2_q=1.1 b4_freq=3200 b4_gain=2 b5_freq=6800 b5_q=2.5 b5_range=-7 b5_threshold=-34 b6_freq=11000 b6_gain=2.5" },
    Preset { name: "Esses", group: "Tracks", params: "b5_on=on b5_freq=7000 b5_q=1.8 b5_range=-12 b5_threshold=-38 speed=2" },
    Preset { name: "Kick", group: "Tracks", params: "b1_on=on b2_on=on b5_on=on b1_type=bell b1_freq=58 b1_gain=4 b1_q=1.3 b2_freq=330 b2_gain=-5 b2_q=1 b5_freq=4200 b5_gain=4 b5_q=0.9" },
    Preset { name: "Bass", group: "Tracks", params: "b1_on=on b2_on=on b3_on=on b4_on=on b6_on=on b1_type=low_cut_24 b1_freq=32 b2_freq=95 b2_gain=2.5 b3_freq=320 b3_gain=-2.5 b4_freq=1100 b4_gain=2 b6_type=high_cut_12 b6_freq=9000" },
    Preset { name: "Room for the voice", group: "Tracks", params: "b4_on=on b5_on=on b4_freq=2600 b4_gain=-2 b4_q=0.7 b4_side=middle b5_freq=7000 b5_gain=1.5 b5_side=sides" },
    Preset { name: "Master, air and floor", group: "Mix", params: "b1_on=on b2_on=on b3_on=on b6_on=on b1_type=low_cut_24 b1_freq=24 b2_type=low_shelf b2_freq=70 b2_gain=1 b3_freq=280 b3_gain=-1 b3_q=0.6 b6_freq=11000 b6_gain=1.5 b6_q=0.6" },
    Preset { name: "Lows in the center", group: "Mix", params: "b1_on=on b1_type=low_cut_24 b1_freq=130 b1_side=sides" },
    Preset { name: "Calm the harshness", group: "Mix", params: "b4_on=on b5_on=on b4_freq=2700 b4_q=1.2 b4_range=-5 b4_threshold=-32 b5_freq=4800 b5_q=1.4 b5_range=-5 b5_threshold=-36" },
    Preset { name: "Telephone", group: "Effect", params: "b1_on=on b4_on=on b6_on=on b1_type=low_cut_48 b1_freq=420 b4_freq=1500 b4_gain=6 b6_type=high_cut_48 b6_freq=3200 level=6" },
];

/// The filters of a band and how many of them it has.
type Sections = ([Biquad; 8], usize);

fn sections(p: &[f32], gain: f32, sr: f32) -> Sections {
    let (kind, freq, q) = (p[1] as usize, p[2], p[4]);
    let none = Biquad::default();
    let one = |filter: Biquad| {
        let mut all = [none; 8];
        all[0] = filter;
        (all, 1)
    };
    // those of a steep cut, in a row, are flat together; `q` moves the last one
    let row = |order: usize, high: bool| -> Sections {
        let filter = |q: f32| if high { Biquad::lowpass(freq, q, sr) } else { Biquad::highpass(freq, q, sr) };
        let flat = |i: usize| 0.5 / (std::f32::consts::PI * (2 * i + 1) as f32 / (4 * order) as f32).cos();
        let mut all = [none; 8];
        for (i, f) in all[..order].iter_mut().enumerate() {
            *f = filter(if i + 1 == order { flat(i) * (q / 0.8) } else { flat(i) }.clamp(0.1, 20.0));
        }
        (all, order)
    };
    match kind {
        0..=2 | 11 if gain.abs() < 0.02 => ([none; 8], 0),
        0 => one(Biquad::peak(freq, q, gain, sr)),
        1 | 2 => one(Biquad::shelf_q(if kind == 1 { 1.0 } else { -1.0 }, freq, q * 0.884, gain, sr)),
        11 => one(Biquad::shelf_q(-1.0, freq, (q * 0.4).min(1.0), gain, sr).times(10f32.powf(-gain / 40.0))),
        3 | 6 => row(1, kind == 6),
        4 | 7 => row(2, kind == 7),
        5 | 8 => row(4, kind == 8),
        12 | 13 => row(8, kind == 13),
        10 => one(Biquad::band(freq, q, sr)),
        _ => one(Biquad::notch(freq, q, sr)),
    }
}

/// Decibels at a frequency, for drawing it: of one band, or of all of them.
/// `values` are the parameters in the order of the catalog.
pub fn response(values: &[f32], band: Option<usize>, freqs: &[f32]) -> Vec<f32> {
    const SR: f32 = 96000.0;
    let mut out = vec![if band.is_none() { values[LEVEL] } else { 0.0 }; freqs.len()];
    for (n, p) in values.as_chunks::<EACH>().0.iter().take(BANDS).enumerate() {
        if p[0] < 0.5 || band.is_some_and(|b| b != n) {
            continue;
        }
        let (all, count) = sections(p, p[3], SR);
        for (y, freq) in out.iter_mut().zip(freqs) {
            *y += all[..count].iter().map(|f| to_db(f.gain(*freq, SR))).sum::<f32>();
        }
    }
    out
}

/// The parameters of a band, to change them from its drawing.
pub fn param(band: usize, which: usize) -> &'static Param {
    &PARAMS[band * EACH + which]
}

#[derive(Default)]
struct Band {
    states: [[BiquadState; 8]; 2],
    ear: [BiquadState; 2],
    loud: f32,
    /// Decibels that the dynamic part adds.
    moved: f32,
}

/// The curve as a filter of linear phase, in the middle and in the sides. A new
/// one is made little by little while the last one sounds.
#[derive(Default)]
struct Line {
    convolver: Convolver,
    /// The parameters that it has, or is getting.
    made: Vec<f32>,
    /// Bins and parts that are ready.
    done: usize,
    working: bool,
    filters: Vec<(Biquad, usize)>,
    re: Vec<f32>,
    im: Vec<f32>,
}

const BINS: usize = Convolver::TAPS / 2 + 1;

impl Line {
    fn new() -> Self {
        Line { made: vec![0.0; OUTPUT], filters: Vec::with_capacity(8 * BANDS), re: vec![0.0; Convolver::TAPS], im: vec![0.0; Convolver::TAPS], ..Default::default() }
    }

    fn step(&mut self, p: &[f32], sr: f32) {
        const N: usize = Convolver::TAPS;
        if !self.working {
            // the threshold and the range are of the dynamic part
            let fixed = |i: usize| i % EACH < 6;
            if self.convolver.ready && self.made.iter().zip(p).enumerate().all(|(i, (a, b))| a == b || !fixed(i)) {
                return;
            }
            self.made.copy_from_slice(&p[..OUTPUT]);
            self.filters.clear();
            for p in self.made.as_chunks::<EACH>().0.iter().filter(|p| p[0] > 0.5) {
                let (all, count) = sections(p, p[3], sr);
                self.filters.extend(all[..count].iter().map(|f| (*f, p[5] as usize)));
            }
            (self.working, self.done) = (true, 0);
        }
        if self.done < BINS {
            let to = (self.done + BLOCK).min(BINS);
            for k in self.done..to {
                let cos = (std::f64::consts::TAU * k as f64 / N as f64).cos();
                let mut power = [1f64; 2];
                for (f, side) in &self.filters {
                    let gain = f.power(cos, 2.0 * cos * cos - 1.0);
                    for (c, power) in power.iter_mut().enumerate() {
                        *power *= if *side == 0 || *side == c + 1 { gain } else { 1.0 };
                    }
                }
                let [a, b] = power.map(|x| x.sqrt() as f32);
                (self.re[k], self.im[k]) = (a, b);
                (self.re[(N - k) % N], self.im[(N - k) % N]) = (a, b);
            }
            self.done = to;
            if self.done == BINS {
                // two curves without phase: what comes back are two real filters
                fft(&mut self.re, &mut self.im);
            }
            return;
        }
        for _ in 0..8 {
            let part = self.done - BINS;
            let mut taps = [[0.0; BLOCK]; 2];
            for i in 0..BLOCK {
                let at = part * BLOCK + i;
                let t = std::f32::consts::TAU * at as f32 / N as f32;
                let window = (0.42 - 0.5 * t.cos() + 0.08 * (2.0 * t).cos()) / N as f32;
                let from = (at + N / 2) % N;
                (taps[0][i], taps[1][i]) = (self.re[from] * window, self.im[from] * window);
            }
            self.convolver.load(part, &taps[0], &taps[1]);
            self.done += 1;
            if self.done == BINS + Convolver::PARTS {
                self.convolver.change();
                self.working = false;
                return;
            }
        }
    }
}

#[derive(Default)]
struct Equalizer {
    bands: [Band; BANDS],
    line: Line,
    linear: bool,
    /// The band that is heard alone, from 1.
    listening: usize,
    ear: [[BiquadState; 2]; 2],
    level: f32,
}

/// How often the dynamic bands change.
const PART: usize = 16;

/// What a band hears: where it acts.
fn ear(p: &[f32], sr: f32) -> Biquad {
    let (kind, freq, q) = (p[1] as usize, p[2], p[4]);
    match kind {
        1 | 3 | 4 | 5 | 12 => Biquad::lowpass(freq, 0.707, sr),
        2 | 6 | 7 | 8 | 13 => Biquad::highpass(freq, 0.707, sr),
        _ => Biquad::band(freq, q.max(0.5), sr),
    }
}

fn to_sides(x: &mut [[f32; BLOCK]; 2]) {
    for i in 0..BLOCK {
        (x[0][i], x[1][i]) = ((x[0][i] + x[1][i]) * 0.5, (x[0][i] - x[1][i]) * 0.5);
    }
}

fn from_sides(x: &mut [[f32; BLOCK]; 2]) {
    for i in 0..BLOCK {
        (x[0][i], x[1][i]) = (x[0][i] + x[1][i], x[0][i] - x[1][i]);
    }
}

impl Processor for Equalizer {
    #[allow(clippy::needless_range_loop)]
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        let speed = p[SPEED];
        let linear = p[PHASE] > 0.5;
        if linear != std::mem::replace(&mut self.linear, linear) {
            self.bands = Default::default();
        }
        if linear {
            self.line.step(p, cx.sr);
            while !self.line.convolver.ready {
                self.line.step(p, cx.sr);
            }
            to_sides(&mut x);
            self.line.convolver.tick(&mut x);
            from_sides(&mut x);
        }
        for (band, p) in self.bands.iter_mut().zip(p.as_chunks::<EACH>().0) {
            let dynamic = p[6].abs() > 0.05 && has_gain(p[1]);
            if p[0] < 0.5 || linear && !dynamic {
                *band = Band::default();
                continue;
            }
            let (freq, side) = (p[2], p[5] as usize);
            if side > 0 {
                to_sides(&mut x);
            }
            let sides = match side {
                0 => 0..2,
                1 => 0..1,
                _ => 1..2,
            };
            let ear = ear(p, cx.sr);
            // the lower it listens, the slower it can be
            let (up, down) = (pole((0.004 + 0.5 / freq) / speed, cx.sr), pole((0.09 + 2.0 / freq) / speed, cx.sr));
            // the rest of the curve is in the other filter
            let fixed = if linear { 0.0 } else { p[3] };
            let mut filters = sections(p, fixed + band.moved, cx.sr);
            for from in (0..BLOCK).step_by(PART) {
                if dynamic {
                    for i in from..from + PART {
                        let level = sides.clone().map(|c| ear.tick(&mut band.ear[c], x[c][i]).abs()).fold(0.0, f32::max);
                        band.loud += (level - band.loud) * if level > band.loud { up } else { down };
                    }
                    // all of it when it is 10 dB over
                    let over = ((to_db(band.loud) - p[7]) / 10.0).clamp(0.0, 1.0);
                    band.moved = p[6] * over;
                    filters = sections(p, fixed + band.moved, cx.sr);
                } else {
                    band.moved = 0.0;
                }
                let (all, count) = &filters;
                for c in sides.clone() {
                    for (filter, state) in all[..*count].iter().zip(&mut band.states[c]) {
                        x[c][from..from + PART].iter_mut().for_each(|x| *x = filter.tick(state, *x));
                    }
                }
            }
            if side > 0 {
                from_sides(&mut x);
            }
        }
        if let Some(p) = p.as_chunks::<EACH>().0.get(self.listening.wrapping_sub(1)) {
            let ear = ear(p, cx.sr);
            to_sides(&mut x);
            for (c, x) in x.iter_mut().enumerate() {
                let heard = p[5] < 0.5 || p[5] as usize == c + 1;
                for x in x {
                    let y = ear.tick(&mut self.ear[c][0], *x);
                    *x = if heard { ear.tick(&mut self.ear[c][1], y) } else { 0.0 };
                }
            }
            from_sides(&mut x);
        }
        let level = db(p[LEVEL] - if p[AUTO] > 0.5 { louder(p, cx.sr) } else { 0.0 });
        let from = if self.level == 0.0 { level } else { self.level };
        self.level = level;
        for i in 0..BLOCK {
            let level = from + (level - from) * (i + 1) as f32 / BLOCK as f32;
            (out[0].l[i], out[0].r[i]) = (x[0][i] * level, x[1][i] * level);
        }
    }

    fn reduction(&self) -> f32 {
        self.bands.iter().map(|b| -b.moved).fold(0.0, f32::max)
    }

    fn tell(&self, said: &mut [f32; SAID]) {
        said.iter_mut().zip(&self.bands).for_each(|(s, b)| *s = b.moved);
    }

    fn listen(&mut self, part: usize) {
        self.listening = part;
    }
}

/// Decibels that the curve adds to a sound like music: as much in each octave,
/// and less at the ends, where it is heard less.
fn louder(p: &[f32], sr: f32) -> f32 {
    const AT: usize = 20;
    let mut power = [1f32; AT];
    let freq = |i: usize| 50.0 * 300f32.powf(i as f32 / (AT - 1) as f32);
    for p in p.as_chunks::<EACH>().0.iter().take(BANDS).filter(|p| p[0] > 0.5) {
        let (all, count) = sections(p, p[3], sr);
        // one of the two halves of the sound
        let part = if p[5] > 0.5 { 0.5 } else { 1.0 };
        for (i, power) in power.iter_mut().enumerate() {
            let gain: f32 = all[..count].iter().map(|f| f.gain(freq(i), sr)).product();
            *power *= 1.0 + (gain * gain - 1.0) * part;
        }
    }
    let weight = |i: usize| if (2..AT - 2).contains(&i) { 1.0 } else { 0.5 };
    let sum: f32 = power.iter().enumerate().map(|(i, x)| x * weight(i)).sum();
    10.0 * (sum / (AT as f32 - 2.0)).max(1e-3).log10()
}

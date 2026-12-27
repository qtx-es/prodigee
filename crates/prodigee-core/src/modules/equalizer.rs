use crate::catalog::{Param, Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const TYPES: &[&str] = &["bell", "low shelf", "high shelf", "low cut 12", "low cut 24", "low cut 48", "high cut 12", "high cut 24", "high cut 48", "notch"];

crate::params! {
    b1_on: choice("Band 1", "Band 1", &["off", "on"], 1),
    b1_type: choice("Type", "Band 1", TYPES, 1),
    b1_freq: log("Freq", "Band 1", 20.0, 20000.0, 60.0, "Hz"),
    b1_gain: lin("Gain", "Band 1", -24.0, 24.0, 0.0, "dB"),
    b1_q: log("Q", "Band 1", 0.1, 20.0, 0.8, ""),
    b1_side: choice("Where", "Band 1", &["stereo", "middle", "sides"], 0),
    b1_range: lin("Dyn range", "Band 1", -24.0, 24.0, 0.0, "dB"),
    b1_threshold: lin("Dyn thresh", "Band 1", -70.0, 0.0, -30.0, "dB"),
    b2_on: choice("Band 2", "Band 2", &["off", "on"], 1),
    b2_type: choice("Type", "Band 2", TYPES, 0),
    b2_freq: log("Freq", "Band 2", 20.0, 20000.0, 150.0, "Hz"),
    b2_gain: lin("Gain", "Band 2", -24.0, 24.0, 0.0, "dB"),
    b2_q: log("Q", "Band 2", 0.1, 20.0, 0.8, ""),
    b2_side: choice("Where", "Band 2", &["stereo", "middle", "sides"], 0),
    b2_range: lin("Dyn range", "Band 2", -24.0, 24.0, 0.0, "dB"),
    b2_threshold: lin("Dyn thresh", "Band 2", -70.0, 0.0, -30.0, "dB"),
    b3_on: choice("Band 3", "Band 3", &["off", "on"], 1),
    b3_type: choice("Type", "Band 3", TYPES, 0),
    b3_freq: log("Freq", "Band 3", 20.0, 20000.0, 500.0, "Hz"),
    b3_gain: lin("Gain", "Band 3", -24.0, 24.0, 0.0, "dB"),
    b3_q: log("Q", "Band 3", 0.1, 20.0, 0.8, ""),
    b3_side: choice("Where", "Band 3", &["stereo", "middle", "sides"], 0),
    b3_range: lin("Dyn range", "Band 3", -24.0, 24.0, 0.0, "dB"),
    b3_threshold: lin("Dyn thresh", "Band 3", -70.0, 0.0, -30.0, "dB"),
    b4_on: choice("Band 4", "Band 4", &["off", "on"], 1),
    b4_type: choice("Type", "Band 4", TYPES, 0),
    b4_freq: log("Freq", "Band 4", 20.0, 20000.0, 1500.0, "Hz"),
    b4_gain: lin("Gain", "Band 4", -24.0, 24.0, 0.0, "dB"),
    b4_q: log("Q", "Band 4", 0.1, 20.0, 0.8, ""),
    b4_side: choice("Where", "Band 4", &["stereo", "middle", "sides"], 0),
    b4_range: lin("Dyn range", "Band 4", -24.0, 24.0, 0.0, "dB"),
    b4_threshold: lin("Dyn thresh", "Band 4", -70.0, 0.0, -30.0, "dB"),
    b5_on: choice("Band 5", "Band 5", &["off", "on"], 1),
    b5_type: choice("Type", "Band 5", TYPES, 0),
    b5_freq: log("Freq", "Band 5", 20.0, 20000.0, 5000.0, "Hz"),
    b5_gain: lin("Gain", "Band 5", -24.0, 24.0, 0.0, "dB"),
    b5_q: log("Q", "Band 5", 0.1, 20.0, 0.8, ""),
    b5_side: choice("Where", "Band 5", &["stereo", "middle", "sides"], 0),
    b5_range: lin("Dyn range", "Band 5", -24.0, 24.0, 0.0, "dB"),
    b5_threshold: lin("Dyn thresh", "Band 5", -70.0, 0.0, -30.0, "dB"),
    b6_on: choice("Band 6", "Band 6", &["off", "on"], 1),
    b6_type: choice("Type", "Band 6", TYPES, 2),
    b6_freq: log("Freq", "Band 6", 20.0, 20000.0, 12000.0, "Hz"),
    b6_gain: lin("Gain", "Band 6", -24.0, 24.0, 0.0, "dB"),
    b6_q: log("Q", "Band 6", 0.1, 20.0, 0.8, ""),
    b6_side: choice("Where", "Band 6", &["stereo", "middle", "sides"], 0),
    b6_range: lin("Dyn range", "Band 6", -24.0, 24.0, 0.0, "dB"),
    b6_threshold: lin("Dyn thresh", "Band 6", -70.0, 0.0, -30.0, "dB"),
    speed: log("Speed", "Output", 0.25, 4.0, 1.0, "x"),
    level: lin("Level", "Output", -24.0, 24.0, 0.0, "dB"),
}

pub const BANDS: usize = 6;
/// How many parameters each band has, in this order.
pub const EACH: usize = 8;

pub static SPEC: Spec = Spec {
    kind: "equalizer",
    title: "Equalizer",
    about: "The big equalizer: six bands whose curves are those of analog filters up to 20 kHz. Each one can be of any type, and work in both sides, in the middle or in the sides. With a range (`_range`) it becomes dynamic: when what it listens to goes over its threshold, its gain moves up to that far; negative, it holds a resonance or the esses only when they jump out. The cuts are of 12, 24 or 48 dB per octave. `eq` is enough for small corrections.",
    color: [40, 74, 104],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    latency: 0,
    build: |_| Box::new(Equalizer::default()),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Clear voice", group: "Tracks", params: "b1_type=low_cut_24 b1_freq=85 b2_freq=280 b2_gain=-2.5 b2_q=1.1 b4_freq=3200 b4_gain=2 b5_freq=6800 b5_q=2.5 b5_range=-7 b5_threshold=-34 b6_freq=11000 b6_gain=2.5" },
    Preset { name: "Esses", group: "Tracks", params: "b5_freq=7000 b5_q=1.8 b5_range=-12 b5_threshold=-38 speed=2" },
    Preset { name: "Kick", group: "Tracks", params: "b1_type=bell b1_freq=58 b1_gain=4 b1_q=1.3 b2_freq=330 b2_gain=-5 b2_q=1 b5_freq=4200 b5_gain=4 b5_q=0.9" },
    Preset { name: "Bass", group: "Tracks", params: "b1_type=low_cut_24 b1_freq=32 b2_freq=95 b2_gain=2.5 b3_freq=320 b3_gain=-2.5 b4_freq=1100 b4_gain=2 b6_type=high_cut_12 b6_freq=9000" },
    Preset { name: "Room for the voice", group: "Tracks", params: "b4_freq=2600 b4_gain=-2 b4_q=0.7 b4_side=middle b5_freq=7000 b5_gain=1.5 b5_side=sides" },
    Preset { name: "Master, air and floor", group: "Mix", params: "b1_type=low_cut_24 b1_freq=24 b2_type=low_shelf b2_freq=70 b2_gain=1 b3_freq=280 b3_gain=-1 b3_q=0.6 b6_freq=11000 b6_gain=1.5 b6_q=0.6" },
    Preset { name: "Lows in the center", group: "Mix", params: "b1_type=low_cut_24 b1_freq=130 b1_side=sides" },
    Preset { name: "Calm the harshness", group: "Mix", params: "b4_freq=2700 b4_q=1.2 b4_range=-5 b4_threshold=-32 b5_freq=4800 b5_q=1.4 b5_range=-5 b5_threshold=-36" },
    Preset { name: "Telephone", group: "Effect", params: "b1_type=low_cut_48 b1_freq=420 b4_freq=1500 b4_gain=6 b6_type=high_cut_48 b6_freq=3200 level=6" },
];

/// The filters of a band and how many of them it has.
type Sections = ([Biquad; 4], usize);

fn sections(p: &[f32], gain: f32, sr: f32) -> Sections {
    let (kind, freq, q) = (p[1] as usize, p[2], p[4]);
    let none = Biquad::default();
    // those of a steep cut, in a row, are flat together; `q` moves the last one
    let row = |order: usize| -> Sections {
        let filter = |q: f32| if kind < 6 { Biquad::highpass(freq, q, sr) } else { Biquad::lowpass(freq, q, sr) };
        let flat = |i: usize| 0.5 / (std::f32::consts::PI * (2 * i + 1) as f32 / (4 * order) as f32).cos();
        let mut all = [none; 4];
        for (i, f) in all[..order].iter_mut().enumerate() {
            *f = filter(if i + 1 == order { flat(i) * (q / 0.8) } else { flat(i) }.clamp(0.1, 20.0));
        }
        (all, order)
    };
    match kind {
        0 if gain.abs() < 0.02 => ([none; 4], 0),
        0 => ([Biquad::peak(freq, q, gain, sr), none, none, none], 1),
        1 | 2 if gain.abs() < 0.02 => ([none; 4], 0),
        1 | 2 => ([Biquad::shelf_q(if kind == 1 { 1.0 } else { -1.0 }, freq, q * 0.884, gain, sr), none, none, none], 1),
        3 | 6 => row(1),
        4 | 7 => row(2),
        5 | 8 => row(4),
        _ => ([Biquad::notch(freq, q, sr), none, none, none], 1),
    }
}

/// Decibels at a frequency, for drawing it: of one band, or of all of them.
/// `values` are the parameters in the order of the catalog.
pub fn response(values: &[f32], band: Option<usize>, freqs: &[f32]) -> Vec<f32> {
    const SR: f32 = 96000.0;
    let mut out = vec![if band.is_none() { values[BANDS * EACH + 1] } else { 0.0 }; freqs.len()];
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
    states: [[BiquadState; 4]; 2],
    ear: [BiquadState; 2],
    loud: f32,
    /// Decibels that the dynamic part adds.
    moved: f32,
}

#[derive(Default)]
struct Equalizer {
    bands: [Band; BANDS],
}

/// How often the dynamic bands change.
const PART: usize = 16;

impl Processor for Equalizer {
    #[allow(clippy::needless_range_loop)]
    fn process(&mut self, cx: &Context, p: &[f32], inputs: &Inputs, out: &mut [Signal]) {
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        let speed = p[P::speed as usize];
        for (band, p) in self.bands.iter_mut().zip(p.as_chunks::<EACH>().0) {
            if p[0] < 0.5 {
                *band = Band::default();
                continue;
            }
            let (kind, freq, q, side) = (p[1] as usize, p[2], p[4], p[5] as usize);
            let dynamic = p[6].abs() > 0.05 && kind <= 2;
            if side > 0 {
                for i in 0..BLOCK {
                    (x[0][i], x[1][i]) = ((x[0][i] + x[1][i]) * 0.5, (x[0][i] - x[1][i]) * 0.5);
                }
            }
            let sides = match side {
                0 => 0..2,
                1 => 0..1,
                _ => 1..2,
            };
            let ear = match kind {
                1 => Biquad::lowpass(freq, 0.707, cx.sr),
                2 => Biquad::highpass(freq, 0.707, cx.sr),
                _ => Biquad::band(freq, q.max(0.5), cx.sr),
            };
            // the lower it listens, the slower it can be
            let (up, down) = (pole((0.004 + 0.5 / freq) / speed, cx.sr), pole((0.09 + 2.0 / freq) / speed, cx.sr));
            let mut filters = sections(p, p[3] + band.moved, cx.sr);
            for from in (0..BLOCK).step_by(PART) {
                if dynamic {
                    for i in from..from + PART {
                        let level = sides.clone().map(|c| ear.tick(&mut band.ear[c], x[c][i]).abs()).fold(0.0, f32::max);
                        band.loud += (level - band.loud) * if level > band.loud { up } else { down };
                    }
                    // all of it when it is 10 dB over
                    let over = ((to_db(band.loud) - p[7]) / 10.0).clamp(0.0, 1.0);
                    band.moved = p[6] * over;
                    filters = sections(p, p[3] + band.moved, cx.sr);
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
                for i in 0..BLOCK {
                    (x[0][i], x[1][i]) = (x[0][i] + x[1][i], x[0][i] - x[1][i]);
                }
            }
        }
        let level = db(p[P::level as usize]);
        out[0].l = x[0].map(|x| x * level);
        out[0].r = x[1].map(|x| x * level);
    }

    fn reduction(&self) -> f32 {
        self.bands.iter().map(|b| -b.moved).fold(0.0, f32::max)
    }
}

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Fine, Quad, Ramp, Smooth, Split, Still, db, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

const STYLES: &[&str] = &["warm", "tube", "clip", "diode", "fold", "fuzz"];

crate::params! {
    low_freq: log("Low to mid", "Bands", 40.0, 1000.0, 180.0, "Hz"),
    high_freq: log("Mid to high", "Bands", 1000.0, 12000.0, 3200.0, "Hz"),
    level: lin("Level", "Bands", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Bands", 0.0, 1.0, 1.0, ""),
    low_style: choice("Style", "Low", STYLES, 0),
    low_drive: lin("Drive", "Low", 0.0, 42.0, 6.0, "dB"),
    low_bias: lin("Bias", "Low", 0.0, 1.0, 0.0, ""),
    low_level: lin("Level", "Low", -18.0, 18.0, 0.0, "dB"),
    low_mix: lin("Mix", "Low", 0.0, 1.0, 1.0, ""),
    mid_style: choice("Style", "Mid", STYLES, 0),
    mid_drive: lin("Drive", "Mid", 0.0, 42.0, 6.0, "dB"),
    mid_bias: lin("Bias", "Mid", 0.0, 1.0, 0.0, ""),
    mid_level: lin("Level", "Mid", -18.0, 18.0, 0.0, "dB"),
    mid_mix: lin("Mix", "Mid", 0.0, 1.0, 1.0, ""),
    high_style: choice("Style", "High", STYLES, 0),
    high_drive: lin("Drive", "High", 0.0, 42.0, 6.0, "dB"),
    high_bias: lin("Bias", "High", 0.0, 1.0, 0.0, ""),
    high_level: lin("Level", "High", -18.0, 18.0, 0.0, "dB"),
    high_mix: lin("Mix", "High", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "heat",
    title: "Multiband Drive",
    about: "Distorts the lows, the mids and the highs apart, each with its own style, so that they do not fight inside of the same curve: a bass keeps its floor clean while its mids bite, and some highs are lit without dirt below. At four times the sample rate. The level stays more or less the same as each drive goes up. `bias` adds even harmonics.",
    color: [142, 58, 30],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |_| Box::new(Heat { split: Split::default(), up: Default::default(), down: Quad::default(), smooth: Default::default(), still: Default::default(), gains: Default::default(), makes: Default::default(), settled: false, out: Ramp::default(), added: [0.0; 3], listening: 0 }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Bass that bites", group: "Tracks", params: "low_freq=140 high_freq=2500 low_style=warm low_drive=5 mid_style=diode mid_drive=22 mid_bias=0.3 mid_mix=0.8 high_drive=10 high_level=-3" },
    Preset { name: "Drums, thick", group: "Tracks", params: "low_freq=120 high_freq=4000 low_style=warm low_drive=9 mid_style=tube mid_drive=12 mid_mix=0.7 high_style=warm high_drive=7" },
    Preset { name: "Voice, closer", group: "Tracks", params: "low_freq=200 high_freq=4500 low_drive=2 mid_style=tube mid_drive=9 mid_bias=0.2 mid_mix=0.6 high_style=tube high_drive=14 high_mix=0.5" },
    Preset { name: "Light on top", group: "Groups", params: "high_freq=5000 low_drive=0 low_mix=0 mid_drive=0 mid_mix=0 high_style=tube high_drive=16 high_bias=0.3 high_level=1 high_mix=0.6" },
    Preset { name: "Master, a touch", group: "Groups", params: "low_freq=140 high_freq=4000 low_drive=4 mid_style=tube mid_drive=4 high_drive=5 mix=0.5" },
    Preset { name: "Destroyed", group: "Effect", params: "low_freq=200 high_freq=3000 low_style=clip low_drive=18 mid_style=fold mid_drive=20 high_style=fuzz high_drive=26 high_level=-4" },
];

/// What each style does, and its integral. `z` is the sound with its gain.
fn curve(style: usize, z: f64) -> f64 {
    match style {
        0 => z.tanh(),
        // the grid conducts before the plate closes
        1 => if z > 0.0 { 1.0 - (-z).exp() } else { 1.4 * (z / 1.4).tanh() },
        2 => z.clamp(-1.0, 1.0),
        3 => z / (1.0 + z * z).sqrt(),
        4 => z.sin(),
        _ => if z > 0.0 { z.tanh() } else { 0.45 * (z / 0.45).tanh() },
    }
}

fn integral(style: usize, z: f64) -> f64 {
    let ln_cosh = |x: f64| x.abs() + (-2.0 * x.abs()).exp().ln_1p() - std::f64::consts::LN_2;
    let bent = |z: f64, k: f64| k * k * ln_cosh(z / k);
    match style {
        0 => ln_cosh(z),
        1 => if z > 0.0 { z + (-z).exp() - 1.0 } else { bent(z, 1.4) },
        2 => if z.abs() < 1.0 { 0.5 * z * z } else { z.abs() - 0.5 },
        3 => (1.0 + z * z).sqrt(),
        4 => -z.cos(),
        _ => if z > 0.0 { ln_cosh(z) } else { bent(z, 0.45) },
    }
}

struct Heat {
    split: Split,
    up: [Quad; 3],
    down: Quad,
    smooth: [[Smooth; 2]; 3],
    still: [[Still; 2]; 3],
    gains: [Ramp; 3],
    makes: [Ramp; 3],
    /// It did not sound yet: it starts at rest, without the jump of its bias.
    settled: bool,
    out: Ramp,
    /// How far each band is bent, in dB, for its screen.
    added: [f64; 3],
    listening: usize,
}

impl Processor for Heat {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let at = Split::at(g(P::low_freq), g(P::high_freq), cx.sr);
        let (l, r) = inputs.audio(0);
        let mut bands = [[[0.0; BLOCK]; 2]; 3];
        for i in 0..BLOCK {
            for (band, x) in bands.iter_mut().zip(self.split.tick([l[i], r[i]], &at)) {
                (band[0][i], band[1][i]) = (x[0], x[1]);
            }
        }
        // what is left clean goes through the same crossovers, or they would fight
        let whole = if self.listening > 0 { 1.0 } else { g(P::mix) };
        let mut sum: Fine = [[0.0; BLOCK * 4]; 2];
        for (k, band) in bands.iter().enumerate() {
            let q = &p[P::low_style as usize + 5 * k..];
            let (style, drive, bias, level, mix) = (q[0] as usize, 10f64.powf(q[1] / 20.0), q[2] * 0.7, 1.0 + (db(q[3]) - 1.0) * whole, q[4] * whole);
            // a sound of -17 dB comes out as loud as it came in
            const USUAL: f64 = 0.14;
            let heard = (curve(style, bias + USUAL * drive) - curve(style, bias - USUAL * drive)).abs() / 2.0;
            let make = USUAL / if style == 4 { heard.max(0.5 * (USUAL * drive).min(1.0)) } else { heard };
            if !self.settled {
                self.gains[k].jump(drive);
                self.makes[k].jump(make);
                for (smooth, still) in self.smooth[k].iter_mut().zip(&mut self.still[k]) {
                    smooth.tick(bias, |z| curve(style, z), |z| integral(style, z));
                    still.rest(curve(style, bias));
                }
            }
            let mut gains = [0.0f64; BLOCK];
            gains.iter_mut().zip(self.gains[k].to(drive, BLOCK)).for_each(|(g, x)| *g = x);
            let mut makes = [0.0f64; BLOCK];
            makes.iter_mut().zip(self.makes[k].to(make, BLOCK)).for_each(|(g, x)| *g = x);
            let mut fine = self.up[k].up(&band[0], &band[1]);
            let silent = self.listening > 0 && self.listening != k + 1;
            let (mut before, mut bent) = (1e-9f64, 1e-9f64);
            for c in 0..2 {
                for (i, x) in fine[c].iter_mut().enumerate() {
                    let z = *x * gains[i / 4];
                    let y = self.smooth[k][c].tick(z + bias, |z| curve(style, z), |z| integral(style, z));
                    let y = self.still[k][c].tick(y, 0.99985);
                    before += z * z;
                    bent += y * y;
                    let wet = y * makes[i / 4];
                    sum[c][i] += if silent { 0.0 } else { (*x + (wet - *x) * mix) * level };
                }
            }
            self.added[k] = if before < 1e-5 { 0.0 } else { to_db((before / bent).sqrt()).max(0.0) * mix };
        }
        self.settled = true;
        let y = self.down.down(&sum);
        let out = &mut out[0];
        for (i, level) in self.out.to(db(g(P::level)), BLOCK).enumerate() {
            (out.l[i], out.r[i]) = (y[0][i] * level, y[1][i] * level);
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[..3].copy_from_slice(&self.added);
    }

    fn listen(&mut self, part: usize) {
        self.listening = part;
    }
}

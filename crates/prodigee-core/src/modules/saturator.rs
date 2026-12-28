use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Dry, Langevin, Magnet, Quad, Ramp, Smooth, Still, db, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::sync::OnceLock;

crate::params! {
    kind: choice("Circuit", "Saturation", &["tube", "transformer", "console"], 0),
    drive: lin("Drive", "Saturation", -6.0, 30.0, 6.0, "dB"),
    bias: lin("Bias", "Saturation", -1.0, 1.0, 0.0, ""),
    sag: lin("Sag", "Saturation", 0.0, 1.0, 0.3, ""),
    tilt: lin("Focus", "Saturation", -12.0, 12.0, 0.0, "dB"),
    tone: log("Tone", "Output", 1000.0, 20000.0, 20000.0, "Hz"),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "saturator",
    title: "Saturator",
    about: "Warmth, from a model of its circuit at four times the sample rate. `kind`: tube is a 12AX7 stage, with even harmonics and a grid that conducts when it is pushed (`sag`); transformer saturates the lows first, with the memory of its iron; console is a clean desk that gets fuller. The level stays the same as `drive` goes up. `tilt` makes the highs saturate more (over 0) or the lows (under 0), without changing the balance. For whole groups, 0 to 6 dB of drive.",
    color: [134, 84, 36],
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
    build: |_| {
        tube();
        Langevin::get();
        Box::new(Saturator {
            quad: Quad::default(),
            dry: Dry::new(Quad::LATE),
            sides: Default::default(),
            gain: Ramp::default(),
            settled: false,
        })
    },
};

const PRESETS: &[Preset] = &[
    Preset { name: "Warm voice", group: "Tracks", params: "kind=tube drive=7 bias=0.1 tilt=2 level=0" },
    Preset { name: "Bass with a body", group: "Tracks", params: "kind=transformer drive=12 tilt=-2" },
    Preset { name: "Hot tube", group: "Tracks", params: "kind=tube drive=20 bias=-0.2 sag=0.7 tone=9000 level=3" },
    Preset { name: "Air", group: "Tracks", params: "kind=tube drive=10 tilt=10 mix=0.4" },
    Preset { name: "Desk", group: "Groups", params: "kind=console drive=4" },
    Preset { name: "Iron", group: "Groups", params: "kind=transformer drive=5" },
];

const STEPS: usize = 2048;
const LOW: f64 = -9.0;
const HIGH: f64 = 6.0;
/// Volts of the grid at rest.
const REST: f64 = -1.5;

/// What the plate of a tube gives for each voltage of its grid, and its integral.
struct Tube {
    y: Vec<f64>,
    whole: Vec<f64>,
    slope: f64,
}

/// A 12AX7 with 100k at its plate and 300 V, by the equations of Norman Koren
/// ("Improved vacuum tube models for SPICE simulations", 1996).
fn tube() -> &'static Tube {
    static TUBE: OnceLock<Tube> = OnceLock::new();
    TUBE.get_or_init(|| {
        let plate = |grid: f64| {
            // the current of the tube and that of the resistor have to be the same
            let (mut low, mut high) = (0.0, 300.0);
            for _ in 0..50 {
                let v: f64 = (low + high) / 2.0;
                let e = v / 600.0 * (600.0 * (0.01 + grid / (300.0 + v * v).sqrt())).exp().ln_1p();
                if 2.0 * e.max(0.0).powf(1.4) / 1060.0 > (300.0 - v) / 100_000.0 { high = v } else { low = v }
            }
            low
        };
        // over 0 V the grid takes current, and what drives it cannot follow
        let grid = |v: f64| if v > 0.0 { 0.6 * (v / 0.6).tanh() * 0.5 + v * 0.05 } else { v };
        let at = |i: usize| LOW + (HIGH - LOW) * i as f64 / STEPS as f64;
        let rest = plate(REST);
        let slope = (plate(REST - 0.01) - plate(REST + 0.01)) / 0.02;
        let y: Vec<f64> = (0..=STEPS).map(|i| (rest - plate(grid(at(i)))) / slope).collect();
        let step = (HIGH - LOW) / STEPS as f64;
        let mut whole = vec![0.0; STEPS + 1];
        for i in 0..STEPS {
            whole[i + 1] = whole[i] + (y[i] + y[i + 1]) / 2.0 * step;
        }
        Tube { y, whole, slope: step }
    })
}

impl Tube {
    fn place(&self, v: f64) -> (usize, f64) {
        let at = ((v - LOW) / self.slope).clamp(0.0, STEPS as f64 - 1e-6);
        (at as usize, at.fract())
    }
    fn at(&self, v: f64) -> f64 {
        let (i, t) = self.place(v);
        self.y[i] + (self.y[i + 1] - self.y[i]) * t
    }
    fn integral(&self, v: f64) -> f64 {
        let (i, t) = self.place(v);
        let beyond = if v > HIGH { (v - HIGH) * self.y[STEPS] } else if v < LOW { (v - LOW) * self.y[0] } else { 0.0 };
        self.whole[i] + (self.y[i] + (self.y[i + 1] - self.y[i]) * t / 2.0) * t * self.slope + beyond
    }
}

#[derive(Default)]
struct Side {
    smooth: Smooth,
    still: Still,
    /// Volts that the grid stored.
    charge: f64,
    iron: Magnet,
    flux: f64,
    lost: f64,
    tilt: [BiquadState; 2],
    tone: BiquadState,
}

struct Saturator {
    quad: Quad,
    dry: Dry,
    sides: [Side; 2],
    gain: Ramp,
    /// It did not sound yet: it starts at rest, without the jump of its bias.
    settled: bool,
}

impl Processor for Saturator {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let kind = g(P::kind) as usize;
        let (mix, level) = (g(P::mix), db(g(P::level)));
        let (bias, sag) = (g(P::bias), g(P::sag));
        let sr = cx.sr * 4.0;
        let (fill, empty) = (pole(0.002, sr), pole(0.08, sr));
        // the iron stores what is below this
        let core = pole(1.0 / (std::f64::consts::TAU * 35.0), sr);
        let up = Biquad::shelf_q(-1.0, 900.0, 0.5, g(P::tilt), cx.sr);
        let down = Biquad::shelf_q(-1.0, 900.0, 0.5, -g(P::tilt), cx.sr);
        let tone = Biquad::lowpass(g(P::tone), 0.6, cx.sr);
        let tone_on = g(P::tone) < 19500.0;
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        for (x, side) in x.iter_mut().zip(&mut self.sides) {
            x.iter_mut().for_each(|x| *x = up.tick(&mut side.tilt[0], *x));
        }
        let mut fine = self.quad.up(&x[0], &x[1]);
        let (tube, table) = (tube(), Langevin::get());
        let rest = REST + bias * 0.9;
        // at another place of the curve the same signal is louder or softer
        let slope = (tube.at(rest + 0.05) - tube.at(rest - 0.05)) / 0.1;
        if !self.settled {
            self.gain.jump(10f64.powf(g(P::drive) / 20.0));
        }
        let mut gains = [0.0; BLOCK];
        gains.iter_mut().zip(self.gain.to(10f64.powf(g(P::drive) / 20.0), BLOCK)).for_each(|(g, new)| *g = new);
        let bend = |side: &mut Side, z: f64| {
            match kind {
                0 => {
                    let v = rest + z * 1.6 - side.charge;
                    // what conducts stays in the capacitor and moves the bias
                    side.charge += (v.max(0.0) * sag * 2.0 - side.charge) * if v > 0.0 { fill } else { empty };
                    side.smooth.tick(v, |v| tube.at(v), |v| tube.integral(v)) / (1.6 * slope)
                }
                1 => {
                    side.flux += (z - side.flux) * core;
                    let field = side.flux * 1.5 + bias * 0.2;
                    let lost = side.iron.tick(field, 0.93, table) / 0.93 - field;
                    let y = z + (lost + (lost - side.lost) / core) / 1.5 * 0.9;
                    side.lost = lost;
                    y
                }
                _ => {
                    let v = z * 0.7 + bias * 0.25;
                    side.smooth.tick(v, |v| v / (1.0 + v * v).sqrt() + 0.04 * v * v / (1.0 + v * v), |v| (1.0 + v * v).sqrt() + 0.04 * (v - v.atan())) / 0.7
                }
            }
        };
        for (x, side) in fine.iter_mut().zip(&mut self.sides) {
            if !self.settled {
                (0..3).for_each(|_| _ = bend(side, 0.0));
                let y = bend(side, 0.0);
                side.still.rest(y);
            }
            for (i, x) in x.iter_mut().enumerate() {
                let gain = gains[i / 4];
                let y = bend(side, *x * gain);
                *x = side.still.tick(y, 0.9999) / gain;
            }
        }
        self.settled = true;
        let y = self.quad.down(&fine);
        let out = &mut out[0];
        for i in 0..BLOCK {
            let x = self.dry.tick(l[i], r[i]);
            let [a, b] = [0, 1].map(|c| {
                let side = &mut self.sides[c];
                let mut wet = down.tick(&mut side.tilt[1], y[c][i]);
                if tone_on {
                    wet = tone.tick(&mut side.tone, wet);
                }
                x[c] + (wet * level - x[c]) * mix
            });
            (out.l[i], out.r[i]) = (a, b);
        }
    }
}

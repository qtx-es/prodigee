use super::bends::{BENDS, curve, heard, tick};
use super::voices::{SLOW, SYNCS, Slow, rate};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Frame, Inputs, Processor, SAID, Signal};

const FILTERS: &[&str] = &["off", "lowpass", "bandpass", "highpass", "peak", "comb"];
const WHERE: &[&str] = &["after", "before"];

crate::params! {
    route: choice("Route", "Order", &["1, 2, 3", "1, then 2 and 3", "1 and 2, then 3", "side by side", "lows, mids, highs", "middle and sides"], 0),
    low: log("Low to mid", "Order", 60.0, 1000.0, 220.0, "Hz"),
    high: log("Mid to high", "Order", 800.0, 8000.0, 2400.0, "Hz"),
    push: lin("Input", "Order", -18.0, 18.0, 0.0, "dB"),
    a_bend: choice("Curve", "Stage 1", BENDS, 0),
    a_drive: lin("Drive", "Stage 1", 0.0, 42.0, 9.0, "dB"),
    a_bias: lin("Bias", "Stage 1", -1.0, 1.0, 0.0, ""),
    a_filter: choice("Filter", "Stage 1", FILTERS, 0),
    a_where: choice("Is", "Stage 1", WHERE, 0),
    a_freq: log("Freq", "Stage 1", 40.0, 16000.0, 2000.0, "Hz"),
    a_reso: lin("Reso", "Stage 1", 0.0, 1.0, 0.2, ""),
    a_mix: lin("Mix", "Stage 1", 0.0, 1.0, 1.0, ""),
    a_level: lin("Level", "Stage 1", -24.0, 12.0, 0.0, "dB"),
    b_bend: choice("Curve", "Stage 2", BENDS, 3),
    b_drive: lin("Drive", "Stage 2", 0.0, 42.0, 6.0, "dB"),
    b_bias: lin("Bias", "Stage 2", -1.0, 1.0, 0.0, ""),
    b_filter: choice("Filter", "Stage 2", FILTERS, 0),
    b_where: choice("Is", "Stage 2", WHERE, 0),
    b_freq: log("Freq", "Stage 2", 40.0, 16000.0, 2000.0, "Hz"),
    b_reso: lin("Reso", "Stage 2", 0.0, 1.0, 0.2, ""),
    b_mix: lin("Mix", "Stage 2", 0.0, 1.0, 1.0, ""),
    b_level: lin("Level", "Stage 2", -24.0, 12.0, 0.0, "dB"),
    c_bend: choice("Curve", "Stage 3", BENDS, 0),
    c_drive: lin("Drive", "Stage 3", 0.0, 42.0, 0.0, "dB"),
    c_bias: lin("Bias", "Stage 3", -1.0, 1.0, 0.0, ""),
    c_filter: choice("Filter", "Stage 3", FILTERS, 1),
    c_where: choice("Is", "Stage 3", WHERE, 0),
    c_freq: log("Freq", "Stage 3", 40.0, 16000.0, 9000.0, "Hz"),
    c_reso: lin("Reso", "Stage 3", 0.0, 1.0, 0.1, ""),
    c_mix: lin("Mix", "Stage 3", 0.0, 1.0, 1.0, ""),
    c_level: lin("Level", "Stage 3", -24.0, 12.0, 0.0, "dB"),
    back: lin("Amount", "Feedback", -1.0, 1.0, 0.0, ""),
    note: log("Note", "Feedback", 30.0, 2000.0, 110.0, "Hz"),
    dark: log("Tone", "Feedback", 200.0, 12000.0, 4000.0, "Hz"),
    wave: choice("Wave", "Movement", SLOW, 1),
    sync: choice("Sync", "Movement", SYNCS, 0),
    speed: log("Rate", "Movement", 0.02, 20.0, 0.5, "Hz"),
    to_freq: lin("To freq", "Movement", -4.0, 4.0, 0.0, "oct"),
    to_drive: lin("To drive", "Movement", -24.0, 24.0, 0.0, "dB"),
    env_freq: lin("Level to freq", "Movement", -4.0, 4.0, 0.0, "oct"),
    env_drive: lin("Level to drive", "Movement", -24.0, 24.0, 0.0, "dB"),
    gate: lin("Gate", "Output", -90.0, -20.0, -90.0, "dB"),
    level: lin("Level", "Output", -36.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "weather",
    title: "Bad Weather",
    about: "Three distortions, each one with eighteen curves and its filter, before or after. `route` puts them in a line, side by side, one for each part of the spectrum, or the first for the middle and the second for the sides, with the third over both. What comes out can go back in tuned to a note (`back` and `note`): with a little it is a body, with a lot it sings. An LFO and the level of the sound itself move all the filters and drives. Each stage keeps the level more or less by itself.",
    color: [112, 52, 38],
    params: PARAMS,
    inputs: &[audio("in"), cv("freq_cv"), cv("drive_cv")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Drizzle", group: "A little", params: "a_drive=8 a_bend=tube b_bend=warm b_drive=6 c_freq=14000 mix=0.6" },
        Preset { name: "Each one with its rain", group: "A little", params: "route=lows,_mids,_highs a_bend=warm a_drive=10 b_bend=diode b_drive=14 c_bend=arc c_drive=8 c_filter=off mix=0.7" },
        Preset { name: "Storm outside", group: "A little", params: "route=middle_and_sides a_bend=warm a_drive=5 b_bend=fuzz b_drive=18 c_filter=off c_drive=0" },
        Preset { name: "Lightning", group: "A lot", params: "a_bend=corners a_drive=20 a_filter=bandpass a_freq=900 a_where=before b_bend=clip b_drive=15 c_freq=6000 level=4" },
        Preset { name: "Hail", group: "A lot", params: "a_bend=stairs a_drive=15 b_bend=wrapped b_drive=8 b_filter=peak b_freq=3000 b_reso=0.5 c_freq=7000 mix=0.6" },
        Preset { name: "Mudslide", group: "A lot", params: "a_bend=fuzz a_drive=30 a_bias=0.3 a_filter=lowpass a_freq=1800 b_bend=lopsided b_drive=12 c_freq=3500 gate=-60" },
        Preset { name: "A wire that sings", group: "With itself", params: "a_bend=diode a_drive=18 back=0.6 note=110 dark=2500 c_freq=6000" },
        Preset { name: "Wind under the door", group: "With itself", params: "a_bend=both_sides_up a_drive=12 a_filter=bandpass a_freq=700 a_reso=0.7 to_freq=1.5 speed=0.15 wave=smooth_random back=0.4 note=220 level=-3 mix=0.6" },
        Preset { name: "It answers to the hit", group: "With itself", params: "a_bend=torn a_drive=10 a_filter=lowpass a_freq=500 a_reso=0.6 env_freq=3 env_drive=12 c_freq=9000" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |sr| Box::new(Weather { quad: Quad::default(), dry: Dry::new(Quad::LATE), stages: std::array::from_fn(|_| Stage::new(sr)), split: Default::default(), back: std::array::from_fn(|_| Delay::new((sr * 4.0 / 25.0) as usize)), shade: [0.0; 2], floor: Default::default(), last: [0.0; 2], slow: Slow::new(21), follow: 0.0, open: 0.0, push: Ramp::default(), level: Ramp::default(), settled: false }),
};

/// So many knobs each stage has.
const KNOBS: usize = P::b_bend as usize - P::a_bend as usize;

struct Stage {
    smooth: [Smooth; 2],
    still: [Still; 2],
    filter: [Svf; 2],
    comb: [Delay; 2],
    drive: Ramp,
    make: Ramp,
}

/// What a stage does in this block.
struct Now {
    bend: usize,
    bias: f64,
    filter: usize,
    before: bool,
    coef: SvfCoef,
    reso: f64,
    comb: f64,
    mix: f64,
    level: f64,
}

impl Stage {
    fn new(sr: f64) -> Self {
        Stage { smooth: Default::default(), still: Default::default(), filter: Default::default(), comb: std::array::from_fn(|_| Delay::new((sr * 4.0 / 35.0) as usize)), drive: Ramp::default(), make: Ramp::default() }
    }

    fn sift(&mut self, c: usize, x: f64, now: &Now) -> f64 {
        if now.filter == 5 {
            let y = x + self.comb[c].read(now.comb) * now.reso * 0.92;
            self.comb[c].push(y);
            return y * (1.0 - 0.6 * now.reso);
        }
        let (low, band, high) = self.filter[c].tick(x, &now.coef);
        match now.filter {
            1 => low,
            2 => band * (1.6 - now.reso),
            3 => high,
            _ => x + band * (1.0 + 3.0 * now.reso),
        }
    }

    fn tick(&mut self, x: Frame, now: &Now, drive: f64, make: f64) -> Frame {
        std::array::from_fn(|c| {
            let mut y = x[c];
            if now.filter > 0 && now.before {
                y = self.sift(c, y, now);
            }
            y = tick(&mut self.smooth[c], now.bend, y * drive + now.bias);
            y = self.still[c].tick(y, 0.99985) * make;
            if now.filter > 0 && !now.before {
                y = self.sift(c, y, now);
            }
            (x[c] + (y - x[c]) * now.mix) * now.level
        })
    }
}

struct Weather {
    quad: Quad,
    dry: Dry,
    stages: [Stage; 3],
    split: Split,
    back: [Delay; 2],
    shade: [f64; 2],
    /// Under its note there is nothing to sing.
    floor: [Svf; 2],
    last: Frame,
    slow: Slow,
    follow: f64,
    open: f64,
    push: Ramp,
    level: Ramp,
    settled: bool,
}

/// What a stage does to a level, for drawing it.
pub fn seen(values: &[f64], stage: usize, x: f64) -> f64 {
    let q = &values[P::a_bend as usize + KNOBS * stage..];
    let (bend, drive, bias) = (q[0] as usize, db(q[1]), q[2] * 0.7);
    let rest = curve(bend, bias);
    x + ((curve(bend, x * drive + bias) - rest) - x) * q[7]
}

impl Processor for Weather {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr * 4.0;
        let (l, r) = inputs.audio(0);
        let lfo = self.slow.follow(g(P::wave) as usize, g(P::sync), rate(g(P::sync), g(P::speed), cx), cx);
        let peak = l.iter().chain(r.iter()).fold(0f64, |m, x| m.max(x.abs()));
        self.follow += (peak - self.follow) * pole(if peak > self.follow { 0.004 } else { 0.12 }, cx.sr / BLOCK as f64);
        let loud = (self.follow * 2.0).min(1.0);
        let octaves = lfo * g(P::to_freq) + loud * g(P::env_freq) + inputs.cv(1) * 4.0;
        let more = lfo * g(P::to_drive) + loud * g(P::env_drive) + inputs.cv(2) * 24.0;
        let nows: [Now; 3] = std::array::from_fn(|k| {
            let q = &p[P::a_bend as usize + KNOBS * k..];
            let freq = (q[5] * octaves.exp2()).clamp(30.0, 18000.0);
            Now { bend: q[0] as usize, bias: q[2] * 0.7, filter: q[3] as usize, before: q[4] > 0.5, coef: SvfCoef::new(freq, 0.6 * 18f64.powf(q[6]), sr), reso: q[6], comb: sr / freq, mix: q[7], level: db(q[8]) }
        });
        let mut drives = [[0.0f64; BLOCK]; 3];
        let mut makes = [[0.0f64; BLOCK]; 3];
        for (k, (stage, now)) in self.stages.iter_mut().zip(&nows).enumerate() {
            let drive = db((p[P::a_drive as usize + KNOBS * k] + more).clamp(0.0, 48.0));
            // it is not lifted without end, or a curve that hardly moves would be all hiss
            let make = (0.14 / heard(now.bend, now.bias, drive).max(0.01)).min(4.0);
            if !self.settled {
                stage.drive.jump(drive);
                stage.make.jump(make);
                for (smooth, still) in stage.smooth.iter_mut().zip(&mut stage.still) {
                    tick(smooth, now.bend, now.bias);
                    still.rest(tick(smooth, now.bend, now.bias));
                }
            }
            drives[k].iter_mut().zip(stage.drive.to(drive, BLOCK)).for_each(|(a, b)| *a = b);
            makes[k].iter_mut().zip(stage.make.to(make, BLOCK)).for_each(|(a, b)| *a = b);
        }
        self.settled = true;
        let route = g(P::route) as usize;
        let at = Split::at(g(P::low), g(P::high), sr);
        let back = g(P::back) * 1.15;
        let (note, dark) = (sr / g(P::note), pole(1.0 / (std::f64::consts::TAU * g(P::dark)), sr));
        let floor = SvfCoef::new(g(P::note) * 0.6, 0.707, sr);
        let mut x = [*l, *r];
        for (i, push) in self.push.to(db(g(P::push)), BLOCK).enumerate() {
            x[0][i] *= push;
            x[1][i] *= push;
        }
        let mut fine = self.quad.up(&x[0], &x[1]);
        for i in 0..BLOCK * 4 {
            let mut x = [fine[0][i], fine[1][i]];
            if back != 0.0 {
                for c in 0..2 {
                    self.back[c].push(self.last[c]);
                    self.shade[c] += (self.back[c].read(note - 1.0) - self.shade[c]) * dark;
                    // it cannot grow more than this, whatever the curves do
                    x[c] += self.floor[c].tick((self.shade[c] * back * 2.0).tanh() * 0.5, &floor).2;
                }
            }
            let mut go = |k: usize, x: Frame| self.stages[k].tick(x, &nows[k], drives[k][i / 4], makes[k][i / 4]);
            let add = |a: Frame, b: Frame, k: f64| [(a[0] + b[0]) * k, (a[1] + b[1]) * k];
            let y = match route {
                0 => {
                    let y = go(0, x);
                    let y = go(1, y);
                    go(2, y)
                }
                1 => {
                    let y = go(0, x);
                    add(go(1, y), go(2, y), 0.6)
                }
                2 => {
                    let y = add(go(0, x), go(1, x), 0.6);
                    go(2, y)
                }
                3 => {
                    let y = add(go(0, x), go(1, x), 1.0);
                    add(y, go(2, x), 0.45)
                }
                4 => {
                    let parts = self.split.tick(x, &at);
                    let y = add(go(0, parts[0]), go(1, parts[1]), 1.0);
                    add(y, go(2, parts[2]), 1.0)
                }
                _ => {
                    let (m, s) = ((x[0] + x[1]) * 0.5, (x[0] - x[1]) * 0.5);
                    let (m, s) = (go(0, [m, 0.0])[0], go(1, [s, 0.0])[0]);
                    go(2, [m + s, m - s])
                }
            };
            self.last = y;
            (fine[0][i], fine[1][i]) = (y[0], y[1]);
        }
        let y = self.quad.down(&fine);
        let shut = g(P::gate) > -89.0 && to_db(self.follow) < g(P::gate);
        let door = pole(if shut { 0.04 } else { 0.001 }, cx.sr);
        let mix = g(P::mix);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            self.open += (if shut { 0.0 } else { 1.0 } - self.open) * door;
            let x = self.dry.tick(l[i], r[i]);
            let k = level * self.open;
            (out[0].l[i], out[0].r[i]) = (x[0] + (y[0][i] * k - x[0]) * mix, x[1] + (y[1][i] * k - x[1]) * mix);
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[0] = self.follow;
    }
}

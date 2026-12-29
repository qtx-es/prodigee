use super::voices::{SYNCS, steps};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

crate::params! {
    way: choice("Way", "Both", &["smooth", "grains"], 0),
    grain: log("Piece", "Both", 0.015, 0.2, 0.06, "s"),
    order: choice("Order", "Both", &["side by side", "one after the other"], 0),
    a_semi: whole("Pitch", "Ladder A", -24.0, 24.0, 12.0, "st"),
    a_fine: lin("Fine", "Ladder A", -100.0, 100.0, 0.0, "ct"),
    a_time: choice("Time", "Ladder A", SYNCS, 0),
    a_delay: lin("Delay", "Ladder A", 0.0, 1.0, 0.0, "s"),
    a_back: lin("Climb", "Ladder A", 0.0, 0.95, 0.0, ""),
    a_low: log("Low cut", "Ladder A", 20.0, 4000.0, 20.0, "Hz"),
    a_high: log("High cut", "Ladder A", 200.0, 20000.0, 14000.0, "Hz"),
    a_pan: lin("Pan", "Ladder A", -1.0, 1.0, -0.4, ""),
    a_level: lin("Level", "Ladder A", -60.0, 6.0, -3.0, "dB"),
    b_semi: whole("Pitch", "Ladder B", -24.0, 24.0, -12.0, "st"),
    b_fine: lin("Fine", "Ladder B", -100.0, 100.0, 0.0, "ct"),
    b_time: choice("Time", "Ladder B", SYNCS, 0),
    b_delay: lin("Delay", "Ladder B", 0.0, 1.0, 0.0, "s"),
    b_back: lin("Climb", "Ladder B", 0.0, 0.95, 0.0, ""),
    b_low: log("Low cut", "Ladder B", 20.0, 4000.0, 20.0, "Hz"),
    b_high: log("High cut", "Ladder B", 200.0, 20000.0, 14000.0, "Hz"),
    b_pan: lin("Pan", "Ladder B", -1.0, 1.0, 0.4, ""),
    b_level: lin("Level", "Ladder B", -60.0, 6.0, -3.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.5, ""),
}

pub static SPEC: Spec = Spec {
    kind: "ladders",
    title: "Two Ladders",
    about: "Two voices at another pitch, each one with its delay, its filter and its place. `climb` sends what comes out back in: each repeat goes up or down one step more, and a note becomes a scale. The `smooth` way looks for where the pieces match, so that chords and voices do not flutter; `grains` cuts them all the same, as the first machines did, and a short `piece` makes it rough. `pitch_cv` moves both, an octave for each 1.",
    color: [72, 62, 112],
    params: PARAMS,
    inputs: &[audio("in"), cv("pitch_cv")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Octaves", group: "Together", params: "a_level=-8 b_level=-8" },
        Preset { name: "Wide without a chorus", group: "Together", params: "a_semi=0 a_fine=9 a_delay=0.011 a_pan=-1 b_semi=0 b_fine=-9 b_delay=0.017 b_pan=1 mix=0.45" },
        Preset { name: "A fifth and an octave", group: "Together", params: "a_semi=7 b_semi=12 a_level=-6 b_level=-9" },
        Preset { name: "Somebody bigger", group: "Together", params: "a_semi=-12 a_pan=0 b_semi=-5 b_pan=0 b_level=-14 mix=0.6" },
        Preset { name: "Stairs of crystal", group: "In time", params: "a_semi=12 a_time=1/8 a_back=0.6 a_low=400 b_semi=7 b_time=1/8. b_back=0.55 b_low=400 mix=0.4" },
        Preset { name: "Into the basement", group: "In time", params: "a_semi=-2 a_time=1/8 a_back=0.8 a_high=5000 b_semi=-5 b_time=1/4 b_back=0.6 b_high=4000 mix=0.45" },
        Preset { name: "Almost the same note", group: "In time", params: "a_semi=0 a_fine=22 a_time=1/16. a_back=0.8 b_semi=0 b_fine=-22 b_time=1/8 b_back=0.8 mix=0.4" },
        Preset { name: "The first machine", group: "Old", params: "way=grains grain=0.028 a_semi=4 b_semi=-3 a_high=7000 b_high=7000 mix=0.5" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Ladders { voices: std::array::from_fn(|_| Ladder::new(sr)), fine: 0.0 }),
};

/// Two seconds and what the pieces need.
struct Ladder {
    line: [Delay; 2],
    /// Both sides, to look for where the pieces match.
    sum: Delay,
    /// One that is read, and another that takes over.
    at: f64,
    next: f64,
    blend: f64,
    turn: f64,
    delay: f64,
    last: [f64; 2],
    cuts: [[Svf; 2]; 2],
    level: Ramp,
}

impl Ladder {
    fn new(sr: f64) -> Self {
        Ladder { line: std::array::from_fn(|_| Delay::new((sr * 4.6) as usize)), sum: Delay::new((sr * 4.6) as usize), at: 0.0, next: 0.0, blend: 1.0, turn: 0.0, delay: -1.0, last: [0.0; 2], cuts: Default::default(), level: Ramp::default() }
    }

    fn mono(&self, at: usize) -> f64 {
        self.sum.read(at as f64)
    }

    /// The place near `goal` where the sound goes on as it was at `from`.
    fn match_(&self, from: f64, goal: f64, reach: f64) -> f64 {
        const POINTS: usize = 128;
        // over the longest turn of a usual chord
        const STEP: usize = 11;
        let look = |start: usize, step: usize| -> [f64; POINTS] { std::array::from_fn(|i| self.mono(start + i * step)) };
        let here = look(from as usize, STEP);
        let least = (goal - reach).max(2.0) as usize;
        let most = (goal + reach) as usize;
        let score = |at: usize| {
            let there = look(at, STEP);
            let (mut both, mut own) = (0.0, 1e-9);
            for (a, b) in here.iter().zip(&there) {
                both += a * b;
                own += b * b;
            }
            both / f64::sqrt(own)
        };
        let mut best = (f64::MIN, goal as usize);
        for at in (least..most).step_by(6) {
            let s = score(at);
            if s > best.0 {
                best = (s, at);
            }
        }
        for at in best.1.saturating_sub(5).max(2)..best.1 + 6 {
            let s = score(at);
            if s > best.0 {
                best = (s, at);
            }
        }
        best.1 as f64 + from.fract()
    }
}

struct Ladders {
    voices: [Ladder; 2],
    fine: f64,
}

impl Processor for Ladders {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (l, r) = inputs.audio(0);
        self.fine = inputs.cv(1) * 12.0;
        let smooth = g(P::way) < 0.5;
        let piece = g(P::grain) * cx.sr;
        let chain = g(P::order) > 0.5;
        let step = P::b_semi as usize - P::a_semi as usize;
        let mut sum = [[0.0; BLOCK]; 2];
        let mut into = [*l, *r];
        for (v, voice) in self.voices.iter_mut().enumerate() {
            let q = |i: P| p[i as usize + step * v];
            let ratio = ((q(P::a_semi) + q(P::a_fine) / 100.0 + self.fine) / 12.0).exp2().clamp(0.125, 8.0);
            let sync = steps(q(P::a_time)) * cx.step_seconds;
            let goal = if sync > 0.0 { sync.min(4.0) } else { q(P::a_delay) } * cx.sr;
            if voice.delay < 0.0 {
                voice.delay = goal;
                voice.at = piece;
            }
            let back = q(P::a_back);
            let cuts = [SvfCoef::new(q(P::a_low), 0.707, cx.sr), SvfCoef::new(q(P::a_high), 0.707, cx.sr)];
            let turn = (q(P::a_pan) + 1.0) * TAU / 8.0;
            let pans = [turn.cos() * std::f64::consts::SQRT_2, turn.sin() * std::f64::consts::SQRT_2];
            let over = 1.0 / (0.012 * cx.sr).min(piece * 0.4);
            let near = 34.0;
            let mut own = [[0.0; BLOCK]; 2];
            for (i, level) in voice.level.to(if q(P::a_level) <= -59.9 { 0.0 } else { db(q(P::a_level)) }, BLOCK).enumerate() {
                voice.delay += (goal - voice.delay) * 0.0003;
                for c in 0..2 {
                    let fed = voice.last[c] * back;
                    voice.line[c].push(into[c][i] + if back > 0.7 { (fed * 0.7).tanh() / 0.7 } else { fed });
                }
                let both = voice.line[0].read(0.0) + voice.line[1].read(0.0);
                voice.sum.push(both);
                let d = voice.delay;
                let mut y = [0.0; 2];
                if smooth {
                    // it runs away from the present or towards it: at the end it goes back
                    let drift = 1.0 - ratio;
                    voice.at += drift;
                    voice.next += drift;
                    if voice.blend >= 1.0 {
                        let spent = if ratio > 1.0 { voice.at < near + (ratio - 1.0) / over } else { voice.at > piece + near + 24.0 };
                        if spent && drift.abs() > 1e-7 {
                            let far = if ratio > 1.0 { near + piece } else { near + 24.0 };
                            let reach = (piece * 0.42).min(0.02 * cx.sr);
                            let far = if ratio > 1.0 { far } else { far + reach };
                            voice.next = voice.match_(voice.at + d, far + d, reach) - d;
                            voice.blend = 0.0;
                        }
                    }
                    let a = voice.line.each_ref().map(|line| line.read_smooth((voice.at + d).max(1.0)));
                    if voice.blend < 1.0 {
                        voice.blend = (voice.blend + over).min(1.0);
                        let w = 0.5 - 0.5 * (voice.blend * TAU * 0.5).cos();
                        let b = voice.line.each_ref().map(|line| line.read_smooth((voice.next + d).max(1.0)));
                        y = [0, 1].map(|c| a[c] * (1.0 - w) + b[c] * w);
                        if voice.blend >= 1.0 {
                            voice.at = voice.next;
                        }
                    } else {
                        y = a;
                    }
                } else {
                    voice.turn -= (ratio - 1.0) / piece;
                    voice.turn -= voice.turn.floor();
                    let w = 0.5 - 0.5 * (voice.turn * TAU).cos();
                    for (y, line) in y.iter_mut().zip(&voice.line) {
                        *y = line.read_smooth(voice.turn * piece + d + 1.0) * w + line.read_smooth((voice.turn + 0.5).fract() * piece + d + 1.0) * (1.0 - w);
                    }
                }
                for (c, y) in y.iter_mut().enumerate() {
                    let high = voice.cuts[c][0].tick(*y, &cuts[0]).2;
                    *y = voice.cuts[c][1].tick(high, &cuts[1]).0;
                    voice.last[c] = *y;
                    own[c][i] = *y * level * pans[c];
                }
            }
            for c in 0..2 {
                for i in 0..BLOCK {
                    sum[c][i] += own[c][i];
                }
            }
            if chain {
                into = own;
            }
        }
        let mix = g(P::mix);
        let dry = (2.0 - 2.0 * mix).min(1.0);
        let wet = (2.0 * mix).min(1.0);
        for i in 0..BLOCK {
            (out[0].l[i], out[0].r[i]) = (l[i] * dry + sum[0][i] * wet, r[i] * dry + sum[1][i] * wet);
        }
    }
}

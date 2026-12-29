use super::reverb::{hadamard_all, pass};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Delay, Noise, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;


const DISTANCE: usize = 4;
const SPRING: usize = 5;
const GATED: usize = 6;
const BACKWARDS: usize = 7;

crate::params! {
    sky: choice("Sky", "Space", &["horizon", "steel", "gold", "glass", "distance", "spring", "gated", "backwards", "cloud"], 0),
    predelay: lin("Predelay", "Space", 0.0, 0.5, 0.01, "s"),
    size: lin("Size", "Space", 0.0, 1.0, 0.5, ""),
    diffusion: lin("Diffusion", "Space", 0.0, 1.0, 0.8, ""),
    rise: lin("Rise", "Space", 0.0, 1.0, 0.0, ""),
    far: log("Distance", "Space", 1.0, 40.0, 8.0, "m"),
    decay: log("Decay", "Tail", 0.1, 60.0, 3.0, "s"),
    low_decay: log("Low decay", "Tail", 0.25, 2.5, 1.0, "x"),
    damp: log("Damp", "Tail", 500.0, 16000.0, 6000.0, "Hz"),
    high_decay: log("High decay", "Tail", 0.05, 1.0, 0.4, "x"),
    freeze: choice("Freeze", "Tail", &["off", "on"], 0),
    deep: lin("Depth", "Movement", 0.0, 1.0, 0.3, ""),
    speed: log("Rate", "Movement", 0.05, 5.0, 0.5, "Hz"),
    low_cut: log("Low cut", "Output", 10.0, 1000.0, 40.0, "Hz"),
    high_cut: log("High cut", "Output", 1000.0, 20000.0, 14000.0, "Hz"),
    width: lin("Width", "Output", 0.0, 1.5, 1.0, ""),
    duck: lin("Duck", "Output", 0.0, 24.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.3, ""),
}

pub static SPEC: Spec = Spec {
    kind: "skies",
    title: "Nine Skies",
    about: "Nine ways to make a space, most of them impossible. `horizon` is enormous and has no walls; `steel`, `gold` and `glass` are plates: bright and dense, dark and soft, and one that rings and splinters; `distance` is a room where the source goes away, from 1 to 40 meters: the first reflections come nearer to the sound, and there is less of it and of its highs; `spring` is three springs in a box; `gated` is a wall of sound that is cut at once; `backwards` grows until it ends; `cloud` never stays still. `rise` makes the tail of any of the others grow before it falls. In `gated` and `backwards`, `decay` is how long they last, up to 2 s. In a send, with `mix` 1.",
    color: [62, 70, 120],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Skies::new(sr)),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Nobody comes back", group: "Huge", params: "sky=horizon size=0.7 decay=12 damp=5000 deep=0.4 low_cut=120 mix=1" },
    Preset { name: "It falls upwards", group: "Huge", params: "sky=horizon size=0.8 rise=0.8 decay=7 damp=7000 low_cut=150 mix=1" },
    Preset { name: "Dark matter", group: "Huge", params: "sky=horizon size=1 decay=20 damp=1200 high_decay=0.15 low_cut=60 high_cut=5000 mix=1" },
    Preset { name: "Weather", group: "Huge", params: "sky=cloud size=0.6 decay=9 deep=0.9 speed=0.3 low_cut=200 mix=1" },
    Preset { name: "Sheet of steel", group: "Plates", params: "sky=steel predelay=0.01 size=0.5 decay=2.1 low_decay=0.7 low_cut=160 mix=1" },
    Preset { name: "Leaf of gold", group: "Plates", params: "sky=gold predelay=0.025 size=0.4 decay=1.7 low_cut=200 mix=1" },
    Preset { name: "Window", group: "Plates", params: "sky=glass size=0.6 decay=2.6 damp=11000 high_decay=0.8 low_cut=300 mix=1" },
    Preset { name: "Snare, short plate", group: "Plates", params: "sky=steel size=0.25 decay=0.8 low_decay=0.6 damp=9000 low_cut=220 mix=1" },
    Preset { name: "At three meters", group: "Rooms", params: "sky=distance far=3 size=0.35 decay=0.6 mix=1" },
    Preset { name: "At the end of the hall", group: "Rooms", params: "sky=distance far=28 size=0.8 decay=2.4 damp=4000 mix=1" },
    Preset { name: "Springs", group: "Rooms", params: "sky=spring size=0.5 decay=2.2 low_cut=150 high_cut=6000 mix=1" },
    Preset { name: "Springs, surf", group: "Rooms", params: "sky=spring size=0.75 decay=3.5 diffusion=1 low_cut=250 high_cut=6500 mix=1" },
    Preset { name: "Drums of a stadium of 1985", group: "Drums", params: "sky=gated decay=0.32 size=0.6 low_cut=120 mix=1" },
    Preset { name: "Short wall", group: "Drums", params: "sky=gated decay=0.16 size=0.3 low_cut=180 high_cut=9000 mix=1" },
    Preset { name: "Before the voice", group: "Drums", params: "sky=backwards decay=0.9 low_cut=200 mix=1" },
];

/// How each sky is: how long its lines are, how much each one spreads, how much
/// the entrance does, how the highs and the lows last against what the knobs say,
/// how much it moves and how much later the lows come, as in a plate.
struct Kind {
    long: f64,
    spread: f64,
    first: f64,
    high: f64,
    low: f64,
    moves: f64,
    lag: usize,
    loud: f64,
}

const fn kind(long: f64, spread: f64, first: f64, high: f64, low: f64, moves: f64, lag: usize, loud: f64) -> Kind {
    Kind { long, spread, first, high, low, moves, lag, loud }
}

const KINDS: [Kind; 9] = [
    kind(2.6, 0.62, 0.72, 1.0, 1.0, 1.0, 0, 1.1),
    kind(0.42, 0.6, 0.66, 1.5, 1.0, 0.35, 24, 1.5),
    kind(0.3, 0.62, 0.7, 0.6, 1.1, 0.3, 10, 1.4),
    kind(0.75, 0.3, 0.45, 2.0, 0.8, 0.5, 40, 1.9),
    kind(0.75, 0.55, 0.6, 1.0, 1.0, 0.25, 0, 1.2),
    kind(0.4, 0.5, 0.5, 1.0, 1.0, 0.0, 0, 0.6),
    kind(0.4, 0.5, 0.66, 1.0, 1.0, 0.0, 0, 1.6),
    kind(0.4, 0.5, 0.66, 1.0, 1.0, 0.0, 0, 1.9),
    kind(1.5, 0.66, 0.74, 0.9, 1.0, 6.0, 0, 1.4),
];

const LINES: usize = 16;
/// Milliseconds of each echo, without common divisors that would make it ring.
const LENGTHS: [f64; LINES] = [21.13, 24.47, 27.91, 30.67, 33.07, 36.79, 40.03, 43.61, 46.73, 50.39, 54.13, 57.41, 62.17, 66.89, 72.31, 78.01];
const SPREAD: [f64; LINES] = [4.13, 3.29, 6.07, 2.71, 5.53, 7.79, 3.67, 6.83, 9.11, 4.79, 7.43, 5.87, 8.23, 10.61, 6.47, 9.73];
const AT_FIRST: [[f64; 6]; 2] = [[3.71, 5.17, 8.39, 13.13, 21.07, 33.41], [3.89, 5.03, 8.81, 12.71, 21.83, 32.57]];
const TAPS: usize = 220;
const WALLS: usize = 18;
/// Steps of a spring: what makes that the highs come later, as a drop.
const COILS: usize = 90;
const SPRINGS: [f64; 3] = [33.1, 38.7, 45.3];

#[derive(Clone)]
struct Spring {
    line: Delay,
    coils: Vec<[f64; 8]>,
    at: usize,
    dark: [f64; 3],
    dull: f64,
}

/// The hits of one that is not made of loops: where and how much.
type Hits = [[(f64, f64); TAPS]; 2];

struct Skies {
    pre: [Delay; 2],
    first: [[Delay; 6]; 2],
    grown: [Delay; 2],
    lines: [Delay; LINES],
    spread: [Delay; LINES],
    low: [f64; LINES],
    high: [f64; LINES],
    turn: [f64; LINES],
    lag: [[f64; 2]; 40],
    springs: [Spring; 3],
    air: [f64; 2],
    /// Seconds of the lines now, that go little by little to where they should.
    size: f64,
    /// Places without an order from 0 to 1, and their signs.
    places: Hits,
    hits: Hits,
    shape: (usize, f64, f64),
    /// From the last sky to this one: when they change, all is silent for a moment.
    now: usize,
    open: f64,
    cuts: [[BiquadState; 2]; 2],
    loud: f64,
    ducked: f64,
    soft: f64,
}

impl Skies {
    fn new(sr: f64) -> Self {
        let line = |ms: f64| Delay::new((sr * ms / 1000.0) as usize + 64);
        let mut noise = Noise::new(0x5c1e);
        let places: Hits = [0, 1].map(|_| std::array::from_fn(|i| {
            let place = (i as f64 + 0.5 + 0.48 * noise.tick()) / TAPS as f64;
            (place, if noise.tick() > 0.0 { 1.0 } else { -1.0 })
        }));
        Skies {
            pre: [line(700.0), line(700.0)],
            first: AT_FIRST.map(|side| side.map(|ms| line(ms * 2.6))),
            grown: [line(2100.0), line(2100.0)],
            lines: LENGTHS.map(|ms| line(ms * 2.6 * 1.8 + 20.0)),
            spread: SPREAD.map(|ms| line(ms * 2.6)),
            low: [0.0; LINES],
            high: [0.0; LINES],
            turn: std::array::from_fn(|i| (i as f64 * 0.618_034).fract()),
            lag: [[0.0; 2]; 40],
            springs: SPRINGS.map(|ms| Spring { line: line(ms * 2.2), coils: vec![[0.0; 8]; COILS], at: 0, dark: [0.0; 3], dull: 0.0 }),
            air: [0.0; 2],
            size: 0.0,
            hits: places,
            places,
            shape: (99, 0.0, 0.0),
            now: 99,
            open: 0.0,
            cuts: Default::default(),
            loud: 0.0,
            ducked: 0.0,
            soft: 0.0,
        }
    }

    /// Where the hits are and how strong, for how it has to grow and fall.
    fn place(&mut self, sky: usize, seconds: f64, bent: f64, sr: f64) {
        if self.shape == (sky, seconds, bent) {
            return;
        }
        self.shape = (sky, seconds, bent);
        for (hits, places) in self.hits.iter_mut().zip(&self.places) {
            let mut power = 0.0;
            for (hit, (at, sign)) in hits.iter_mut().zip(places) {
                let k = match sky {
                    // it falls a little, and then it is cut
                    GATED => 0.75f64.powf(*at) * (1.0 - ((at - 0.92) / 0.08).max(0.0)),
                    // 40 dB from the first to the last
                    BACKWARDS => 10f64.powf(-2.0 * (1.0 - at)) * (1.0 - ((at - 0.985) / 0.015).max(0.0)),
                    _ => 10f64.powf(-1.25 * (1.0 - at) * (0.4 + bent)),
                };
                *hit = (1.0 + at * seconds * sr, sign * k);
                power += k * k;
            }
            let k = 1.0 / f64::sqrt(power);
            hits.iter_mut().for_each(|h| h.1 *= k);
        }
    }
}

/// Seconds that the lines last on average, for the losses.
fn long(sky: usize, size: f64) -> f64 {
    KINDS[sky].long * (0.35 + 1.3 * size)
}

/// How loud it is so many seconds after a hit, in dB, for drawing it.
pub fn seen(values: &[f64], t: f64) -> f64 {
    let g = |i: P| values[i as usize];
    let (sky, t) = (g(P::sky) as usize, t - g(P::predelay));
    if t < 0.0 {
        return -90.0;
    }
    let decay = g(P::decay);
    match sky {
        GATED | BACKWARDS => {
            let at = t / decay.min(2.0);
            match (at < 1.0, sky == GATED) {
                (false, _) => -90.0,
                (_, true) => 20.0 * 0.75f64.log10() * at,
                _ => -40.0 * (1.0 - at),
            }
        }
        _ => {
            let grows = if sky == SPRING { 0.0 } else { g(P::rise) * 0.4 * decay.min(5.0) };
            if t < grows { -25.0 * (1.0 - t / grows) * (0.4 + g(P::rise)) } else if g(P::freeze) > 0.5 { 0.0 } else { -60.0 * (t - grows) / decay }
        }
    }
}

impl Processor for Skies {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let want = g(P::sky) as usize;
        if self.now == 99 {
            (self.now, self.open) = (want, 1.0);
        }
        if self.now != want && self.open < 0.001 {
            // what was inside belongs to the other one
            self.now = want;
            self.lines.iter_mut().chain(&mut self.spread).chain(&mut self.grown).chain(self.first.iter_mut().flatten()).chain(self.springs.iter_mut().map(|s| &mut s.line)).for_each(Delay::clear);
            for s in &mut self.springs {
                s.coils.fill([0.0; 8]);
            }
            self.size = 0.0;
        }
        let sky = self.now;
        let kind = &KINDS[sky];
        let hits = sky == GATED || sky == BACKWARDS;
        let (decay, frozen) = (g(P::decay), g(P::freeze) > 0.5 && !hits && sky != SPRING);
        let size = long(sky, g(P::size));
        if self.size == 0.0 {
            self.size = size;
        }
        let glide = pole(0.2, cx.sr);
        let turning = self.size;
        let rise = if hits || sky == SPRING { 0.0 } else { g(P::rise) };
        // the places of the hits change at once: only when a knob does
        let lasts = if hits { decay.min(2.0) } else { (0.4 * decay.min(5.0) * rise).max(0.02) };
        self.place(sky, lasts, rise, cx.sr);
        let seconds: [f64; LINES] = std::array::from_fn(|i| (LENGTHS[i] * turning + SPREAD[i] * turning.min(1.4)) / 1000.0);
        let loss = |part: f64| seconds.map(|s| if frozen { 1.0 } else { 10f64.powf(-3.0 * s / (decay * part).max(0.05)) });
        let (lows, mids, highs) = (loss(g(P::low_decay) * kind.low), loss(1.0), loss((g(P::high_decay) * kind.high).min(1.0)));
        let (low, high) = (pole(1.0 / (TAU * 220.0), cx.sr), pole(1.0 / (TAU * g(P::damp)), cx.sr));
        let diffusion = g(P::diffusion);
        let (k_first, k_spread) = (kind.first * (0.25 + 0.75 * diffusion), kind.spread * (0.25 + 0.75 * diffusion));
        let depth = g(P::deep).powi(2) * 0.0011 * kind.moves * cx.sr;
        let rates: [f64; LINES] = std::array::from_fn(|i| g(P::speed) * (0.4 + 0.075 * i as f64) / cx.sr);
        let mean = mids.iter().sum::<f64>() / LINES as f64;
        let make = if frozen { 1.0 } else { (1.0 - mean * mean).max(1e-3).powf(0.33) } * 0.9;
        let predelay = g(P::predelay) * cx.sr;
        let first: [[f64; 6]; 2] = AT_FIRST.map(|side| side.map(|ms| ms * (0.5 + g(P::size)) / 1000.0 * cx.sr));
        // a room of three to thirty meters, and the way of each reflection
        let far = g(P::far);
        let room = 4.0 + 30.0 * g(P::size);
        let walls: [[(f64, f64); WALLS]; 2] = std::array::from_fn(|c| std::array::from_fn(|i| {
            let side = room * (0.55 + 0.23 * i as f64 + if (i + c) % 2 == 0 { 0.0 } else { 0.11 });
            let way = (far * far + side * side).sqrt();
            (predelay + (way - far) / 343.0 * cx.sr + 1.0, far.max(2.0) / way * 0.8f64.powi(1 + i as i32 / 6) * if i % 3 == 1 { -1.0 } else { 1.0 })
        }));
        // the farther, the less of it and the more of the room
        let (near, tail) = if sky == DISTANCE { ((1.0 + far / 12.0).recip() * 2.4, 0.4 + far / 50.0) } else { (0.0, 1.0) };
        let air = if sky == DISTANCE { pole(1.0 / (TAU * (19000.0 / (1.0 + far / 14.0))), cx.sr) } else { 1.0 };
        let cuts = [Biquad::highpass(g(P::low_cut), 0.707, cx.sr), Biquad::lowpass(g(P::high_cut), 0.707, cx.sr)];
        let (up, down) = (pole(0.005, cx.sr), pole(0.25, cx.sr));
        let duck = g(P::duck);
        let entrance = if frozen { 0.0 } else { 0.42 };
        let gate = pole(0.02, cx.sr);
        let quick = 1.0 / (0.015 * cx.sr);
        let (width, mix) = (g(P::width), g(P::mix));
        // a spring lets nothing through over some 4 or 5 kHz
        let coil = 0.45 + 0.2 * diffusion;
        let loops = SPRINGS.map(|ms| {
            let ms = ms * (0.5 + g(P::size));
            (ms / 1000.0 * cx.sr, -10f64.powf(-3.0 * (ms / 1000.0 + 0.004) / decay))
        });
        // at each turn it loses some of its highs, and that must not count for the rest
        let dull = pole(1.0 / (TAU * g(P::damp)), cx.sr);
        let holds = 1.0 - (1.0 - g(P::high_decay)) * 0.8;
        let held = {
            let w = 900.0 / g(P::damp);
            let (re, im) = (1.0 / (1.0 + w * w), -w / (1.0 + w * w));
            (re + (1.0 - re) * holds).hypot(im * (1.0 - holds))
        };
        let shade = pole(1.0 / (TAU * g(P::damp).min(4800.0)), cx.sr);
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        // all that goes into the tail, then the tail, a line after another, and
        // then what comes out: the shortest line is longer than a block
        let (mut sizes, mut softs, mut opens) = ([0.0; BLOCK], [0.0; BLOCK], [0.0; BLOCK]);
        let (mut enters, mut earlies, mut wets) = ([[0.0; 2]; BLOCK], [[0.0; 2]; BLOCK], [[0.0; 2]; BLOCK]);
        for i in 0..BLOCK {
            self.size += (size - self.size) * glide;
            self.soft += (entrance - self.soft) * gate;
            (sizes[i], softs[i]) = (self.size, self.soft);
            self.open = if self.now == want { (self.open + quick).min(1.0) } else { (self.open - quick).max(0.0) };
            opens[i] = self.open;
            let x = [l[i], r[i]];
            let (mut enter, mut early) = ([0.0; 2], [0.0; 2]);
            for c in 0..2 {
                self.air[c] += (x[c] - self.air[c]) * air;
                self.pre[c].push(self.air[c]);
                let mut y = self.pre[c].read(predelay);
                if sky != SPRING {
                    for (line, d) in self.first[c].iter_mut().zip(first[c]) {
                        y = pass(line, y, d, k_first);
                    }
                }
                enter[c] = y;
                if near > 0.0 {
                    early[c] = walls[c].iter().map(|(at, k)| self.pre[c].read(*at) * k).sum::<f64>() * near * 0.45;
                    enter[c] = y * tail + early[c] * 0.3;
                }
            }
            (enters[i], earlies[i]) = (enter, early);
        }
        if hits || rise > 0.0 {
            for c in 0..2 {
                enters.iter().for_each(|x| self.grown[c].push(x[c]));
                let mut all = [0.0; BLOCK];
                self.hits[c].iter().for_each(|(at, k)| self.grown[c].add(*at, *k, &mut all));
                enters.iter_mut().zip(all).for_each(|(x, y)| x[c] = y);
            }
        }
        if hits {
            wets = enters;
        } else if sky == SPRING {
            for (enter, wet) in enters.iter().zip(&mut wets) {
                let x = (enter[0] + enter[1]) * 0.5;
                for (k, (spring, (d, back))) in self.springs.iter_mut().zip(loops).enumerate() {
                    let old = spring.line.read_smooth(d);
                    let mut y = x + old * back;
                    // each step holds the highs more than the lows
                    spring.at = (spring.at + 1) & 3;
                    let (at, before) = (spring.at, (spring.at + 1) & 3);
                    for z in spring.coils.iter_mut() {
                        let new = coil * (y - z[4 + before]) + z[before];
                        z[at] = y;
                        z[4 + at] = new;
                        y = new;
                    }
                    spring.dull += (y - spring.dull) * dull;
                    spring.line.push((spring.dull + (y - spring.dull) * holds) / held);
                    for z in &mut spring.dark {
                        *z += (y - *z) * shade;
                        y = *z;
                    }
                    let side = [0.75, 0.0, -0.75][k];
                    wet[0] += y * (1.0 + side);
                    wet[1] += y * (1.0 - side);
                }
                let k = 1.2 * (1.0 - loops[1].1 * loops[1].1).max(0.02).powf(0.33);
                *wet = wet.map(|y| y * k);
            }
        } else {
            for enter in &mut enters {
                // in a plate the highs run more than the lows
                for step in &mut self.lag[..kind.lag] {
                    for (y, z) in enter.iter_mut().zip(step) {
                        let new = -0.6 * *y + *z;
                        *z = *y + 0.6 * new;
                        *y = new;
                    }
                }
            }
            let mut echoes = [[0.0; BLOCK]; LINES];
            for (k, echo) in echoes.iter_mut().enumerate() {
                let (line, spread) = (&self.lines[k], &mut self.spread[k]);
                let (mut turn, mut under, mut over) = (self.turn[k], self.low[k], self.high[k]);
                for (i, (echo, size)) in echo.iter_mut().zip(&sizes).enumerate() {
                    turn = (turn + rates[k]).fract();
                    let t = turn * 2.0 - 1.0;
                    let moved = 4.0 * t * (1.0 - t.abs()) * depth;
                    let y = line.read_later(i, LENGTHS[k] * size / 1000.0 * cx.sr + moved + depth + 1.0);
                    under += (y - under) * low;
                    over += (y - over) * high;
                    let y = under * lows[k] + (over - under) * mids[k] + (y - over) * highs[k];
                    *echo = pass(spread, y, SPREAD[k] * (size.min(1.4) / 1000.0 * cx.sr), k_spread);
                }
                (self.turn[k], self.low[k], self.high[k]) = (turn, under, over);
            }
            for (k, echo) in echoes.iter().enumerate() {
                let sign = if k & (4 << (k & 1)) == 0 { 1.0 } else { -1.0 };
                wets.iter_mut().zip(echo).for_each(|(wet, e)| wet[k & 1] += e * sign);
            }
            hadamard_all(&mut echoes);
            for (k, (line, echo)) in self.lines.iter_mut().zip(&echoes).enumerate() {
                let sign = if k & 2 == 0 { 1.0 } else { -1.0 };
                for ((e, enter), soft) in echo.iter().zip(&enters).zip(&softs) {
                    line.push(e + enter[k & 1] * soft * sign);
                }
            }
            for (wet, early) in wets.iter_mut().zip(&earlies) {
                *wet = [0, 1].map(|c| wet[c] * make + early[c]);
            }
        }
        for i in 0..BLOCK {
            let (x, mut wet) = ([l[i], r[i]], wets[i]);
            let (middle, side) = ((wet[0] + wet[1]) * 0.5, (wet[0] - wet[1]) * 0.5 * width);
            wet = [middle + side, middle - side];
            for (wet, states) in wet.iter_mut().zip(&mut self.cuts) {
                let y = cuts[0].tick(&mut states[0], *wet);
                *wet = cuts[1].tick(&mut states[1], y) * opens[i] * kind.loud;
            }
            let mut gain = 1.0;
            if duck > 0.0 {
                let level = x[0].abs().max(x[1].abs());
                self.loud += (level - self.loud) * if level > self.loud { up } else { down };
                let want = ((to_db(self.loud) + 40.0) / 24.0).clamp(0.0, 1.0) * duck;
                self.ducked += (want - self.ducked) * up;
                gain = db(-self.ducked);
            }
            out.l[i] = x[0] + (wet[0] * gain - x[0]) * mix;
            out.r[i] = x[1] + (wet[1] * gain - x[1]) * mix;
        }
    }

    fn reduction(&self) -> f64 {
        self.ducked
    }
}



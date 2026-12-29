//! Amplifiers of valves of two kinds, and the loudspeakers after them: some are
//! built from their circuit (`valves`), and some are what was measured from
//! outside in real ones (`seen`). They came from another program of the same
//! person, where they were compared with recordings.

mod seen;
mod valves;

use crate::dsp::{Convolver, Resampler};
use crate::engine::BLOCK;
use seen::{Seen, Tube};
use std::sync::{Arc, Mutex};
use valves::{Fast, OS, Valves};

/// The names of the ones that there are, after those of the module that has them.
pub const MANY: usize = 7;
/// How many samples late each one is.
pub const LATE: [usize; MANY] = [32, 96, 32, 96, 96, 32, 32];

/// A filter of some points.
#[derive(Clone)]
struct Fir {
    /// From the last to the first.
    h: Vec<f64>,
    x: Vec<f64>,
}

impl Fir {
    /// They were found at 48 kHz.
    fn new(h: &[f64], sr: f64) -> Self {
        let mut h = at_rate(h, sr);
        h.resize(h.len().next_multiple_of(8), 0.0);
        h.reverse();
        Fir { x: vec![0.0; h.len() - 1], h }
    }

    fn run(&mut self, b: &mut [f64]) {
        self.x.extend_from_slice(b);
        for (i, o) in b.iter_mut().enumerate() {
            let mut s = [0.0f64; 8];
            for (a, h) in self.x[i..i + self.h.len()].chunks_exact(8).zip(self.h.chunks_exact(8)) {
                for j in 0..8 {
                    s[j] += a[j] * h[j];
                }
            }
            *o = s.iter().sum();
        }
        self.x.drain(..b.len());
    }
}

/// A response of 48 kHz with other samples per second, as loud as it was.
fn at_rate(h: &[f64], sr: f64) -> Vec<f64> {
    if (sr - 48000.0).abs() < 1.0 {
        return h.to_vec();
    }
    let ratio = 48000.0 / sr;
    let mut resampler = Resampler::whole(ratio);
    let late = resampler.late() as usize + 2;
    let mut out = Vec::new();
    for x in h.iter().copied().chain(std::iter::repeat_n(0.0, late)) {
        resampler.push([x; 2], |[l, _]| out.push(l * ratio));
    }
    out.truncate((h.len() as f64 / ratio).ceil() as usize);
    out
}

/// One of the tubes that were measured.
#[derive(Clone)]
struct Stage {
    t: &'static Tube,
    fir: Fir,
    /// Its curve, already added up, from -TOP to TOP.
    curve: Arc<Vec<f64>>,
    /// It runs at the fast rate, and gives the mean of each sample, as it was fitted.
    fast: Option<Fast>,
    past: [f64; OS],
    at: usize,
    e: [f64; 2],
    f: [f64; 2],
    end: End,
}

/// The last tubes of an amplifier that was not drawn: how much they bear against
/// those that it had, and how cold or hot they rest.
#[derive(Clone, Copy, PartialEq)]
pub struct End {
    room: f64,
    hole: f64,
    lean: f64,
}

/// How much bears each kind, in the order of the module.
const ROOM: [f64; 6] = [1.0, 0.62, 1.2, 1.0, 0.5, 1.6];
/// What is left of the gain with another first tube.
pub const FIRST: [f64; 4] = [1.0, 0.62, 0.45, 0.2];

impl End {
    pub fn new(last: f64, hot: f64) -> End {
        End { room: ROOM[(last as usize).min(ROOM.len() - 1)], hole: 0.2 * (-hot).clamp(0.0, 1.0), lean: 0.3 * hot.clamp(0.0, 1.0) }
    }
    pub fn enter(&self, x: f64) -> f64 {
        let x = x / self.room;
        // cold, there is a moment in which none of the two works; hot, both do always
        let x = if self.hole > 0.0 { x - self.hole * (x / self.hole).tanh() * 0.85 } else { x };
        if self.lean > 0.0 { x + self.lean * x * x / (1.0 + x * x) } else { x }
    }
    pub fn leave(&self, x: f64) -> f64 {
        x * self.room
    }
}

const TOP: f64 = 24.0;
const STEPS: usize = 6144;

impl Stage {
    fn new(t: &'static Tube, sr: f64) -> Self {
        let curve = (0..=STEPS + 1).map(|i| {
            let u = (i as f64 / STEPS as f64 * 2.0 - 1.0) * TOP;
            (0..10).map(|j| t.a[j] * ((u * t.b[j] + t.c[j]).tanh() - t.c[j].tanh())).sum()
        }).collect();
        Stage { t, fast: Some(Fast::new(sr)), past: [0.0; OS], at: 0, fir: Fir::new(&t.h, sr), curve: Arc::new(curve), e: [0.01; 2], end: End::new(0.0, 0.0), f: t.tau.map(|x| 1.0 - (-1.0 / (x * sr * OS as f64)).exp()) }
    }

    fn run(&mut self, b: &mut [f64], sag: f64) {
        let t = self.t;
        self.fir.run(b);
        let Some(mut fast) = self.fast.take() else { return };
        fast.run(b, |s| {
            let x = s * t.gain;
            let e = (x * x + 1e-4).sqrt();
            let (mut rest, mut give) = (0.0, 1.0);
            for i in 0..2 {
                self.e[i] += (e - self.e[i]) * self.f[i];
                rest += t.k[i] * self.e[i] * sag;
                give += t.q[i] * self.e[i];
            }
            let u = ((self.end.enter(x / give.max(0.05)) - rest) / TOP * 0.5 + 0.5).clamp(0.0, 1.0) * STEPS as f64;
            let i = (u as usize).min(STEPS);
            self.past[self.at] = self.curve[i] + (self.curve[i + 1] - self.curve[i]) * (u - i as f64);
            self.at = (self.at + 1) % OS;
            self.end.leave(self.past.iter().sum::<f64>() / OS as f64)
        });
        self.fast = Some(fast);
    }
}

#[derive(Clone)]
enum Inside {
    Measured(Vec<Stage>, Fir),
    Circuit(Box<Valves>),
}

/// One of them, for one side.
#[derive(Clone)]
pub struct Head {
    inside: Inside,
    gain: f64,
    sag: f64,
    /// What it gives at rest.
    zero: f64,
}

impl Head {
    fn seen(s: &'static Seen, sr: f64) -> Head {
        Head { inside: Inside::Measured(s.tubes.iter().map(|t| Stage::new(t, sr)).collect(), Fir::new(&s.out, sr)), gain: 1.0, sag: 1.0, zero: 0.0 }
    }

    fn circuit(name: &str, sr: f64) -> Option<Head> {
        Some(Head { inside: Inside::Circuit(Box::new(Valves::new(&valves::found(name)?, sr))), gain: 1.0, sag: 1.0, zero: 0.0 })
    }

    /// Room to work, that a copy does not take with it.
    fn ready(mut self) -> Head {
        match &mut self.inside {
            Inside::Circuit(v) => v.ready(BLOCK),
            Inside::Measured(v, out) => {
                out.x.reserve(BLOCK);
                for t in v {
                    t.fir.x.reserve(BLOCK);
                    t.fast.iter_mut().for_each(|f| f.ready(BLOCK));
                }
            }
        }
        self
    }

    /// If its tone knobs are those of its circuit. The others need filters.
    pub fn has_tone(&self) -> bool {
        matches!(self.inside, Inside::Circuit(_))
    }

    /// The knobs from 0 to 1, that have in the middle the place where each one
    /// was: gain, bass, middle, treble; how hard the power tubes are pushed, and
    /// how much it gives way, with 1 for what it did. Then which is the first tube,
    /// which are the last ones, and how hot these rest.
    pub fn turn(&mut self, [gain, bass, mid, treble, master, sag, first, last, hot]: [f64; 9]) {
        // the pot is logarithmic
        let gain = ((gain - 0.5) * 4.6).exp();
        match &mut self.inside {
            Inside::Circuit(v) => v.turn([gain, bass, mid, treble, master, sag, first, last, hot]),
            Inside::Measured(v, _) => {
                (self.gain, self.sag) = (gain * FIRST[(first as usize).min(FIRST.len() - 1)], sag);
                if let Some(t) = v.last_mut() {
                    t.end = End::new(last, hot);
                }
            }
        }
    }

    pub fn run(&mut self, x: &mut [f64]) {
        match &mut self.inside {
            Inside::Circuit(v) => v.run(x),
            Inside::Measured(v, out) => {
                x.iter_mut().for_each(|x| *x *= self.gain);
                v.iter_mut().for_each(|t| t.run(x, self.sag));
                out.run(x);
            }
        }
        x.iter_mut().for_each(|x| *x -= self.zero);
    }

    /// As it was when it was made: warm, and with nothing in it.
    pub fn rest(&mut self, new: &Head) {
        match (&mut self.inside, &new.inside) {
            (Inside::Circuit(a), Inside::Circuit(b)) => a.rest(b),
            (Inside::Measured(a, x), Inside::Measured(b, y)) => {
                for (a, b) in a.iter_mut().zip(b) {
                    a.fir.x.copy_from_slice(&b.fir.x);
                    (a.past, a.at, a.e) = (b.past, b.at, b.e);
                    if let (Some(a), Some(b)) = (&mut a.fast, &b.fast) {
                        a.rest(b);
                    }
                }
                x.x.copy_from_slice(&y.x);
            }
            _ => {}
        }
    }
}

/// All of them, for one side.
pub fn side(sr: f64) -> Vec<Head> {
    heads(sr).iter().map(|h| h.clone().ready()).collect()
}

/// All of them, warm. Their curves take a moment to solve, so they are kept.
pub fn heads(sr: f64) -> Arc<Vec<Head>> {
    static MADE: Mutex<Vec<(f64, Arc<Vec<Head>>)>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(all) = made.iter().find(|m| m.0 == sr) {
        return all.1.clone();
    }
    let make = |i: usize| match i {
        0 => Head::circuit("round", sr),
        1 => Some(Head::seen(&seen::CHIME, sr)),
        2 => Head::circuit("rock", sr),
        3 => Some(Head::seen(&seen::HOT, sr)),
        4 => Some(Head::seen(&seen::TIGHT, sr)),
        5 => Head::circuit("lead", sr),
        _ => Head::circuit("modern", sr),
    };
    let all: Vec<Head> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..MANY).map(|i| s.spawn(move || {
            let mut head = make(i)?;
            let mut nothing = [0.0; BLOCK];
            for _ in 0..600 {
                nothing.fill(0.0);
                head.run(&mut nothing);
            }
            head.zero = nothing[BLOCK - 1];
            Some(head)
        })).collect();
        jobs.into_iter().filter_map(|j| j.join().ok().flatten()).collect()
    });
    let all = Arc::new(all);
    made.push((sr, all.clone()));
    all
}

/// What the loudspeakers answer to a click, of 0.2 s at 48 kHz: a cabinet with
/// four of twelve inches, other speakers in it and other microphones before it.
/// They are of Jester Dyne, who gave them to everybody (CC0).
const SPEAKERS: [&[u8]; 16] = [
    include_bytes!("../../speakers/01.raw"), include_bytes!("../../speakers/12.raw"), include_bytes!("../../speakers/14.raw"), include_bytes!("../../speakers/09.raw"),
    include_bytes!("../../speakers/10.raw"), include_bytes!("../../speakers/02.raw"), include_bytes!("../../speakers/13.raw"), include_bytes!("../../speakers/15.raw"),
    include_bytes!("../../speakers/03.raw"), include_bytes!("../../speakers/11.raw"),
    include_bytes!("../../speakers/05.raw"), include_bytes!("../../speakers/04.raw"), include_bytes!("../../speakers/08.raw"), include_bytes!("../../speakers/06.raw"), include_bytes!("../../speakers/07.raw"),
    include_bytes!("../../speakers/alt.raw"),
];

/// Of each one, what is used: after this there is nothing but the room.
const LONG: usize = 4096;
/// Parts that are loaded in each block.
const PACE: usize = 8;

type Responses = Arc<Vec<Vec<f64>>>;

fn speakers(sr: f64) -> Responses {
    static MADE: Mutex<Vec<(f64, Responses)>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(all) = made.iter().find(|m| m.0 == sr) {
        return all.1.clone();
    }
    let all = SPEAKERS.iter().map(|raw| {
        let mut x: Vec<f64> = raw.chunks_exact(2).take(LONG).map(|b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0).collect();
        let fade = LONG / 4;
        for i in 0..fade {
            x[LONG - fade + i] *= 0.5 + 0.5 * (std::f64::consts::PI * i as f64 / fade as f64).cos();
        }
        // as loud as each other for something with as much in each octave
        let (mut power, mut whole) = (0.0, 0.0);
        for k in 0..48 {
            let turn = std::f64::consts::TAU * 80.0 * (k as f64 / 8.0).exp2() / 48000.0;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, x) in x.iter().enumerate() {
                let (sin, cos) = (turn * i as f64).sin_cos();
                re += x * cos;
                im += x * sin;
            }
            power += re * re + im * im;
            whole += 1.0;
        }
        let k = (whole / f64::max(power, 1e-12)).sqrt();
        x.iter_mut().for_each(|x| *x *= k);
        let mut x = at_rate(&x, sr);
        x.resize((LONG as f64 * sr / 48000.0) as usize, 0.0);
        x.resize(x.len().next_multiple_of(BLOCK), 0.0);
        x
    }).collect();
    let all: Responses = Arc::new(all);
    made.push((sr, all.clone()));
    all
}

/// What one of them does to each frequency, in dB, as wide as the ear hears.
pub fn answer(which: usize, freqs: &[f64]) -> Vec<f64> {
    let all = speakers(48000.0);
    let x = &all[which.min(all.len() - 1)];
    let power = |f: f64| {
        let (sin, cos) = (std::f64::consts::TAU * f / 48000.0).sin_cos();
        // Goertzel
        let (mut a, mut b) = (0.0, 0.0);
        for x in x {
            (a, b) = (x + 2.0 * cos * a - b, a);
        }
        let (re, im) = (a - b * cos, b * sin);
        re * re + im * im
    };
    freqs.iter().map(|f| 10.0 * ((-4..=4).map(|k| power(f * (k as f64 / 28.0).exp2())).sum::<f64>() / 9.0).max(1e-12).log10()).collect()
}

/// A cabinet, for both sides.
pub struct Cabinet {
    all: Responses,
    filter: Convolver,
    parts: usize,
    /// The one that sounds, and how much of the next one is loaded.
    which: Option<usize>,
    loading: Option<usize>,
}

impl Cabinet {
    pub fn new(sr: f64) -> Self {
        let all = speakers(sr);
        let parts = all[0].len() / BLOCK;
        let mut filter = Convolver::new(parts * BLOCK);
        filter.clear(parts);
        Cabinet { all, filter, parts, which: None, loading: None }
    }

    pub fn run(&mut self, which: usize, x: &mut [[f64; BLOCK]; 2]) {
        if self.which != Some(which) && self.loading.is_none() {
            (self.which, self.loading) = (Some(which), Some(0));
        }
        if let (Some(from), Some(which)) = (self.loading, self.which) {
            let response = &self.all[which.min(self.all.len() - 1)];
            // the first one has to be there at once
            let to = if self.filter.ready { (from + PACE).min(self.parts) } else { self.parts };
            for part in from..to {
                let mut taps = [[0.0; BLOCK]; 4];
                taps[0].copy_from_slice(&response[part * BLOCK..][..BLOCK]);
                taps[1] = taps[0];
                self.filter.load(part, &taps, false);
            }
            self.loading = Some(to);
            if to == self.parts {
                self.filter.change();
                self.loading = None;
            }
        }
        self.filter.tick(x);
    }
}

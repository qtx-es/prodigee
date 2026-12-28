//! An electric guitar, whole: six strings that go on moving between one note and
//! the next, the pick that bends them until they escape, the fingers, the palm, the
//! frets they hit when they are played hard, and coils that see them pass. It came
//! from another program of the same person, where it was adjusted until the
//! recordings of a real one came out; here it asks for no memory while it plays,
//! and a hand chooses the strings as the notes come.
//!
//! Each string is solved exactly between contacts: its modes in the two planes,
//! with stiffness, losses and the tension that grows with the movement. Everything
//! that touches it is a force at a point, or a damping where the skin rests.

use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::{PI, TAU};

/// Samples between two looks at what the hands do.
const STEP: usize = 32;
/// Steps in a sample while something touches the string.
const SUB: usize = 4;
/// Highest partial that is followed, and how many can be.
const TOP: f64 = 11_000.0;
const MODES: usize = 176;
/// A movement (m/s) that nobody hears.
const NIL: f64 = 2e-6;

fn midi_hz(k: f64) -> f64 {
    440.0 * ((k - 69.0) / 12.0).exp2()
}

fn cents(c: f64) -> f64 {
    (c / 1200.0).exp2()
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[derive(Clone)]
pub(super) struct Rng(pub Noise);

impl Rng {
    pub fn bi(&mut self) -> f64 {
        self.0.tick()
    }
    pub fn uni(&mut self) -> f64 {
        self.bi() * 0.5 + 0.5
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        lerp(a, b, self.uni())
    }
    pub fn gauss(&mut self) -> f64 {
        self.bi() + self.bi() + self.bi()
    }
}

macro_rules! phys {
    ($($(#[$m:meta])* $n:ident = $v:expr,)*) => {
        /// What is not in the books: it was adjusted until the recordings of a real guitar came out.
        #[derive(Clone, Debug)]
        struct Phys {
            $($(#[$m])* $n: f64,)*
            /// each string: dB that it loses per second at the lowest, per kHz, and at 1 kHz of what grows faster
            loss: [[f64; 3]; 6],
            /// how much stiffer each string is than its formula at open length, x1e-6
            stiff: [f64; 6],
            /// height of the pole under each string: what evens out their levels
            level: [f64; 6],
        }
        impl Phys {
            const fn new() -> Self {
                Phys { $($n: $v,)* loss: LOSS, stiff: STIFF, level: LEVEL }
            }
        }
    };
}
phys! {
    /// millimetres from the bridge where the pick falls, and the width of its point
    pick_at = 105.0,
    pick_w = 0.523,
    /// how hard it is to bend it (N/m), and its own loss (N s/m)
    pick_k = 1695.0,
    pick_c = 0.716,
    /// millimetres of the round point over which the string slides while it escapes
    slip = 0.243,
    /// force (N) with which the string escapes from the softest and from the strongest blow
    force_lo = 0.571,
    force_hi = 3.62,
    /// how the pick quiets the string when it lands (1/s)
    land = 270.0,
    /// speed of the hand (m/s)
    hand_lo = 0.0914,
    hand_hi = 2.32,
    /// how much of the blow goes towards the body, in radians
    angle = 0.41,
    /// roughness of the pick against the string, plain and wound
    scrape = 0.29,
    scrape_w = 0.274,
    /// the plane that pushes the bridge loses more, and is a little out of tune with the other
    z_loss = 1.6,
    split = 0.000653,
    /// how steeply the highs are lost
    power = 3.5,
    /// a finger is softer than a nut
    finger_a = 0.794,
    finger_b = 0.978,
    /// the palm: what it takes from the lowest and from the highest (1/s), and the kHz where it changes: flesh gives way
    /// slowly and not in a hurry
    palm = 0.5,
    palm_top = 34.0,
    palm_at = 0.81,
    /// the finger that stops a string
    stop = 90.0,
    /// speed (m/s) and height (mm) of a finger that falls on a fret, and what it drags sideways when it leaves (mm)
    hammer = 0.122,
    height = 0.299,
    /// millimetres of flesh that hit at once
    pad = 31.9,
    pull = 0.021,
    /// height of the strings over the twelfth fret (mm), and how hard a fret is
    action = 2.53,
    fret_k = 0.126,
    /// coil: distance from the string, sideways error, radius of what it sees (mm)
    far = 3.36,
    aside = 0.291,
    see = 8.09,
    /// the circuit: resonance of coil and cable, its sharpness, and the currents in the metal around
    ring = 2553.0,
    ring_q = 0.661,
    eddy = 14837.0,
    gain = 0.176,
    /// no string is even, nor is the wood that takes its energy: how much each partial differs from the rule
    uneven = 0.241,
    /// how much of the stretching inside each cycle is followed: it carries energy from some partials to others
    growl = 0.3,
    /// how much the bridge and the neck give way
    wood = 0.25,
    /// the pick also brushes the strings beside
    brush = 0.0134,
    /// fingers that slide and press: on wound strings, on plain ones
    rub_w = 0.0324,
    rub = 0.0194,
    /// the coil is never silent: the hiss of its wire and the hum of the room
    hiss = 0.000039,
    hum = 0.000016,
}
const LOSS: [[f64; 3]; 6] = [[0.105, 36.8, 60.0], [0.175, 15.9, 34.7], [5.08, 0.104, 15.3], [4.46, 4.99, 2.45], [7.57, 0.448, 0.434], [7.19, 2.92, 0.0716]];
const STIFF: [f64; 6] = [74.0, 109.0, 86.0, 116.0, 30.0, 10.0];
const LEVEL: [f64; 6] = [1.73, 1.56, 1.21, 0.807, 0.612, 0.621];

/// tension (N) and pull of the steel (N for doubling its length) of a set of 10-46, from the low one
const SET: [(f64, f64); 6] = [(77.8, 32_800.0), (86.7, 25_900.0), (81.8, 19_900.0), (73.8, 29_300.0), (68.5, 17_100.0), (72.0, 10_100.0)];
const STANDARD: [f64; 6] = [40.0, 45.0, 50.0, 55.0, 59.0, 64.0];

/// No fret: whatever is pressed next is another one.
const NEVER: f64 = -99.0;

/// What changes from one guitar to another.
#[derive(Clone, Copy)]
struct Make {
    /// Metres from the bridge to the nut.
    scale: f64,
    /// Pickups that are on: millimetres from the bridge and how much they give.
    pickups: [(f64, f64); 2],
    /// Millimetres between the two coils of a humbucker; 0, a single one.
    coils: f64,
    /// Resonance of the circuit against the measured one, and its sharpness.
    ring: (f64, f64),
    /// Millimetres that the hand moves the pick towards the neck, and how soft it is.
    pick: f64,
    soft: f64,
    /// Flat wound or old strings lose the highs.
    dull: f64,
    /// 1, nobody mutes the strings that are not being played; 0, the hands lie on all of them.
    free: f64,
    /// A finger on the middle of the string: only the octave is left.
    touch: bool,
}

#[inline]
fn dot(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let mut t = [0.0f64; 8];
    let (a, b) = (&a[..n], &b[..n]);
    let (x, y) = (a.chunks_exact(8), b.chunks_exact(8));
    let rest: f64 = x.remainder().iter().zip(y.remainder()).map(|(p, q)| p * q).sum();
    for (p, q) in x.zip(y) {
        for i in 0..8 {
            t[i] += p[i] * q[i];
        }
    }
    t.iter().sum::<f64>() + rest
}
#[inline]
fn nudge(c: &mut [f64], s: &mut [f64], om: &[f64], d: f64) {
    for ((c, s), w) in c.iter_mut().zip(s).zip(om) {
        let a = w * d;
        let k = 1.0 - 0.5 * a * a;
        (*c, *s) = (*c * k - *s * a, *s * k + *c * a);
    }
}
/// One of the two planes in which a string moves.
#[derive(Default, Clone)]
struct Plane {
    /// speed over its frequency, and displacement, of each mode (metres)
    u: Vec<f64>,
    w: Vec<f64>,
    /// what one step does to them
    c: Vec<f64>,
    s: Vec<f64>,
    /// and one of the small ones
    c4: Vec<f64>,
    s4: Vec<f64>,
}
impl Plane {
    #[inline]
    fn turn(&mut self, n: usize, small: bool) {
        let (c, s) = if small { (&self.c4[..n], &self.s4[..n]) } else { (&self.c[..n], &self.s[..n]) };
        let (u, w) = (&mut self.u[..n], &mut self.w[..n]);
        for i in 0..n {
            let (a, b) = (u[i], w[i]);
            u[i] = c[i] * a - s[i] * b;
            w[i] = c[i] * b + s[i] * a;
        }
    }
    #[inline]
    fn push(&mut self, n: usize, f: f64, shape: &[f64]) {
        self.u[..n].iter_mut().zip(&shape[..n]).for_each(|(u, g)| *u += f * g);
    }
}

/// The pick while it touches.
struct Pick {
    /// Where the hand is along its path, and its speed.
    at: f64,
    v: f64,
    k: f64,
    c: f64,
    /// Direction in both planes.
    dir: (f64, f64),
    last: f64,
    escape: f64,
    /// Time since it began to slide, how long that takes, and the force at that moment.
    slide: Option<(f64, f64, f64)>,
    t: f64,
    /// What it leaves of the old movement in each step while it lands.
    land: f64,
    rough: f64,
    noise: f64,
    /// Shape of the modes under it, and what a force does to them.
    see: Vec<f64>,
    give: Vec<f64>,
    /// The string already gives way during the step: without this, a light one would throw the pick away.
    yields: f64,
}

struct Coil {
    see: Vec<f64>,
    gain: f64,
    last: f64,
}

/// One that the string can hit.
struct Fret {
    high: f64,
    see: Vec<f64>,
    give: Vec<f64>,
    hard: f64,
}

fn room() -> Vec<f64> {
    Vec::with_capacity(MODES)
}

/// Fills one again, without asking for memory.
fn fill(x: &mut Vec<f64>, n: usize, f: impl FnMut(usize) -> f64) {
    x.clear();
    x.extend((0..n.min(MODES)).map(f));
}

/// What a point of a string sees of each of its modes.
fn sines(out: &mut Vec<f64>, x: f64, n: usize, len: f64) {
    let c2 = 2.0 * (PI * x / len).cos();
    let (mut a, mut b) = (0.0, (PI * x / len).sin());
    fill(out, n, |_| {
        let o = b;
        (a, b) = (b, c2 * b - a);
        o
    });
}

/// Where a string leaves what it was while it changes.
struct Room {
    y: Plane,
    z: Plane,
    om: Vec<f64>,
    see: Vec<f64>,
    /// Shape and speed in both planes, point by point.
    points: Vec<[f64; 4]>,
}

impl Plane {
    fn new() -> Self {
        Plane { u: room(), w: room(), c: room(), s: room(), c4: room(), s4: room() }
    }

    fn still(&mut self, n: usize) {
        for (x, to) in [(&mut self.u, 0.0), (&mut self.w, 0.0), (&mut self.c, 1.0), (&mut self.s, 0.0), (&mut self.c4, 1.0), (&mut self.s4, 0.0)] {
            fill(x, n, |_| to);
        }
    }
}

struct Str {
    sr: f64,
    /// Which one of the set.
    id: usize,
    open: f64,
    tension: f64,
    ea: f64,
    /// Metres of string that sound, and the fret.
    len: f64,
    fret: f64,
    /// Modes there are and those still alive.
    all: usize,
    n: usize,
    y: Plane,
    z: Plane,
    om: Vec<f64>,
    /// 1/s, of each plane, without what touches it.
    loss: Vec<f64>,
    /// Displacement over force x time.
    give: Vec<f64>,
    /// Slope squared, for the tension.
    slope: Vec<f64>,
    coils: [Coil; 4],
    wound: usize,
    frets: [Fret; 6],
    reach: usize,
    /// How deep it was in each one.
    deep: [f64; 6],
    end: Vec<f64>,
    /// What the bridge does to each mode when it moves.
    lift: Vec<f64>,
    /// The skin on it: how long it goes on rubbing (s), how hard (N), and its last value.
    skin: (f64, f64, f64),
    /// Nobody plays it: it only answers to the others.
    idle: bool,
    pick: Option<Pick>,
    /// The pick is on it.
    picks: bool,
    palm: f64,
    /// 0 free, 1 the finger stops it.
    stop: f64,
    stopping: bool,
    touch: f64,
    ratio: f64,
    fresh: bool,
    blocks: u32,
    key: u8,
    held: bool,
    vib: (f64, f64, f64, f64),
    glide: (f64, f64),
    pull: f64,
}

impl Str {
    fn new(id: usize, open: f64, sr: f64) -> Self {
        let pick = Pick { at: 0.0, v: 0.0, k: 0.0, c: 0.0, dir: (1.0, 0.0), last: 0.0, escape: 0.0, slide: None, t: 0.0, land: 0.0, rough: 0.0, noise: 0.0, see: room(), give: room(), yields: 1.0 };
        let mut s = Str {
            sr, id, open, tension: 0.0, ea: 0.0, len: 0.0, fret: NEVER, all: 0, n: 0, y: Plane::new(), z: Plane::new(), om: room(), loss: room(), give: room(), slope: room(),
            coils: std::array::from_fn(|_| Coil { see: room(), gain: 0.0, last: f64::NAN }), wound: 0,
            frets: std::array::from_fn(|_| Fret { high: 1.0, see: room(), give: room(), hard: 0.0 }), reach: 0,
            deep: [0.0; 6], end: room(), lift: room(), skin: (0.0, 0.0, 0.0), idle: true, pick: Some(pick), picks: false, palm: 0.0, stop: 0.0, stopping: false, touch: 0.0, ratio: 1.0, fresh: false, blocks: 0,
            key: 0, held: false, vib: (0.0, 0.0, 0.0, 0.0), glide: (0.0, 1.0), pull: 0.0,
        };
        s.tune(open);
        s
    }

    fn tune(&mut self, open: f64) {
        // strings for low tunings are thicker, but not enough to pull the same
        let r = midi_hz(open) / midi_hz(STANDARD[self.id]);
        let (t, ea) = SET[self.id];
        (self.open, self.tension, self.ea, self.fret) = (open, t * r, ea * r.powf(-0.4), NEVER);
    }

    fn quiet(&self) -> bool {
        self.n == 0 && !self.picks
    }

    /// Presses another fret. What the string was doing goes on, in the new length.
    /// `fall`: the finger comes at this speed (m/s) and is heard; `drag`: it leaves pulling sideways (m).
    fn press(&mut self, fret: f64, m: &Make, p: &Phys, [fall, drag]: [f64; 2], old: &mut Room) {
        // whoever moves the finger to pick again has let go for a moment
        let keep = if fall > 0.0 || drag > 0.0 { 1.0 } else { 0.25 };
        if fret == self.fret {
            return;
        }
        let (len0, n0) = (self.len, self.n);
        std::mem::swap(&mut self.y, &mut old.y);
        std::mem::swap(&mut self.z, &mut old.z);
        std::mem::swap(&mut self.om, &mut old.om);
        self.fret = fret;
        let len = m.scale * (-fret / 12.0).exp2();
        self.len = len;
        let f0 = midi_hz(self.open) * (fret / 12.0).exp2();
        // the grams that give this note with this tension
        let mu = self.tension / (2.0 * m.scale * midi_hz(self.open)).powi(2);
        let b = p.stiff[self.id] * 1e-6 * (m.scale / len).powi(2);
        let n = (1..MODES).take_while(|&k| f0 * k as f64 * (1.0 + b * (k * k) as f64).sqrt() < TOP).count().max(4);
        self.all = n;
        let k_ = |k: usize| (k + 1) as f64 * PI / len;
        fill(&mut self.om, n, |k| {
            let h = (k + 1) as f64;
            TAU * f0 * h * ((1.0 + b * h * h) / (1.0 + b)).sqrt()
        });
        let om = &self.om;
        let l = p.loss[self.id];
        // each place of the neck takes the energy its own way
        let mut wood = Rng(Noise::new((self.id as f64 * 131.0 + (fret + 40.0) * 7.0 + 5.0) as u32));
        let spot = 1.0 + 0.25 * wood.bi();
        let (fa, fb) = if fret > 0.0 { (p.finger_a, p.finger_b) } else { (0.0, 0.0) };
        fill(&mut self.loss, n, |k| {
            let odd = (wood.gauss() * p.uneven).exp();
            let f = om[k] / TAU / 1000.0;
            ((l[0] + fa) * spot + (l[1] + fb) * f + l[2] * m.dull * f.powf(p.power)) / 8.686 * odd
        });
        fill(&mut self.give, n, |k| 2.0 / (mu * len * om[k]));
        let give = &self.give;
        fill(&mut self.slope, n, |k| k_(k).powi(2));
        let shape = |to: &mut Vec<f64>, x: f64, wide: f64| fill(to, n, |k| (k_(k) * x).sin() * (-0.5 * (k_(k) * wide).powi(2)).exp());
        shape(&mut self.end, 0.004, 0.0);
        let end = &self.end;
        fill(&mut self.lift, n, |k| end[k] * give[k]);
        self.wound = 0;
        for (at, g) in m.pickups.into_iter().filter(|p| p.1 > 0.0) {
            let two = m.coils > 0.0;
            for side in if two { &[-0.5, 0.5][..] } else { &[0.0][..] } {
                let coil = &mut self.coils[self.wound];
                shape(&mut coil.see, (at + side * m.coils) * 0.001, p.see * 0.0005);
                (coil.gain, coil.last) = (g * p.level[self.id] * if two { 0.5 } else { 1.0 }, f64::NAN);
                self.wound += 1;
            }
        }
        self.reach = 0;
        for j in [1.0, 2.0, 3.0, 5.0, 8.0, 12.0].into_iter().filter(|j| fret + j <= 22.0) {
            let x = len * (-j / 12.0f64).exp2();
            let f = &mut self.frets[self.reach];
            shape(&mut f.see, x, 0.0);
            let see = &f.see;
            fill(&mut f.give, n, |k| see[k] * give[k]);
            // as hard as this step of time can solve
            f.hard = p.fret_k * self.sr * self.sr / (0..n.min(48)).map(|k| see[k] * see[k] * give[k] * om[k]).sum::<f64>();
            f.high = p.action * 0.001 * (len - x) / (m.scale * 0.5) + 0.00012;
            self.reach += 1;
        }
        self.y.still(n);
        self.z.still(n);
        let points = 2 * n + 2;
        let moving = n0 > 0 && len0 > 0.0;
        if moving || fall > 0.0 || drag > 0.0 {
            // the shape and the speed of the string, point by point, seen again with the new modes
            let (y0, z0, om0, see) = (&old.y, &old.z, &old.om, &mut old.see);
            let mut at = |x: f64| -> [f64; 4] {
                if x >= len0 {
                    return [0.0; 4];
                }
                sines(see, x, n0, len0);
                let mut q = [0.0; 4];
                for k in 0..n0 {
                    q[0] += y0.w[k] * see[k];
                    q[1] += y0.u[k] * om0[k] * see[k];
                    q[2] += z0.w[k] * see[k];
                    q[3] += z0.u[k] * om0[k] * see[k];
                }
                q
            };
            let last = if moving { at(len) } else { [0.0; 4] };
            let c = 2.0 * m.scale * midi_hz(self.open);
            old.points.clear();
            for j in 0..points {
                let part = j as f64 / points as f64;
                let x = part * len;
                let mut q = if moving { at(x) } else { [0.0; 4] };
                // the finger holds this end still
                (0..4).for_each(|i| q[i] = (q[i] - last[i] * part) * keep);
                if fall > 0.0 {
                    // the finger has carried down only the string that the wave had time to reach
                    let h = p.height * 0.001;
                    let front = (c * h / fall).min(len);
                    let ramp = ((x - (len - front)) / front).max(0.0);
                    q[2] += h * (x / len - ramp);
                    q[3] -= if ramp > 0.0 { fall } else { 0.0 } * (0.5 - 0.5 * (((len - x) / (p.pad * 0.001)).min(1.0) * PI).cos());
                }
                if drag > 0.0 && len0 > 0.0 && len0 < len {
                    let t = if x < len0 { x / len0 } else { (len - x) / (len - len0) };
                    q[0] += drag * t;
                    q[2] -= drag * 0.5 * t;
                }
                old.points.push(q);
            }
            for (j, q) in old.points.iter().enumerate() {
                sines(&mut old.see, j as f64 / points as f64 * len, n, len);
                for k in 0..n {
                    let g = 2.0 / points as f64 * old.see[k];
                    self.y.w[k] += g * q[0];
                    self.y.u[k] += g * q[1] / self.om[k];
                    self.z.w[k] += g * q[2];
                    self.z.u[k] += g * q[3] / self.om[k];
                }
            }
            self.n = n;
        } else {
            self.n = 0;
        }
        self.picks = false;
        self.fresh = true;
    }

    fn strike(&mut self, vel: f64, up: bool, m: &Make, p: &Phys, rng: &mut Rng) {
        let Some(k) = &mut self.pick else { return };
        let fast = self.sr * SUB as f64;
        let hard = vel.clamp(0.02, 1.2);
        let at = ((p.pick_at + m.pick + rng.gauss() * 5.0) * 0.001).min(self.len * 0.48).max(0.012);
        let wide = p.pick_w * 0.0005 * m.soft;
        let len = self.len;
        fill(&mut k.see, self.all, |k| {
            let q = (k + 1) as f64 * PI / len;
            (q * at).sin() * (-0.5 * (q * wide).powi(2)).exp()
        });
        let (see, give) = (&k.see, &self.give);
        fill(&mut k.give, self.all, |k| see[k] * give[k] / fast);
        let light: f64 = (0..self.all).map(|i| k.see[i] * k.give[i] * self.om[i]).sum();
        let ang = p.angle * rng.range(0.75, 1.25);
        k.dir = (ang.cos() * if up { -1.0 } else { 1.0 }, -ang.sin());
        k.v = lerp(p.hand_lo, p.hand_hi, hard) * rng.range(0.9, 1.1);
        // geometric: a blow twice as strong is always the same step for the ear
        k.escape = p.force_lo * (p.force_hi / p.force_lo).powf(((hard - 0.25) / 0.65).min(1.25)) * rng.range(0.93, 1.07) * (self.tension / SET[self.id].0).sqrt();
        k.at = k.dir.0 * dot(&self.y.w[..self.n], &k.see) + k.dir.1 * dot(&self.z.w[..self.n], &k.see);
        k.last = k.at;
        let moving = self.z.w[..self.n].iter().chain(&self.y.w[..self.n]).any(|w| w.abs() > 1e-5);
        self.n = self.all;
        (k.k, k.c) = (p.pick_k / m.soft, p.pick_c);
        k.slide = None;
        k.t = if moving { -0.005 } else { 0.0 };
        k.land = (-p.land / fast).exp();
        k.rough = if self.id < 3 { p.scrape_w } else { p.scrape };
        k.noise = 0.0;
        k.yields = 1.0 / (1.0 + light * (p.pick_c + p.pick_k / m.soft / fast));
        self.picks = true;
        self.stop = 0.0;
        self.stopping = false;
        self.fresh = true;
    }

    /// One block. `out` receives what the coils say; `r`, the ratio of the bend.
    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, out: &mut [f64], bend: f64, m: &Make, p: &Phys, rng: &mut Rng, push: &[f64], bridge: &mut [f64]) {
        if self.quiet() {
            return;
        }
        let sr = self.sr;
        let dt = STEP as f64 / sr;
        self.blocks += 1;
        let n = self.n;
        // movement stretches the string: that is why a hard note begins sharp
        let sum = |a: &Plane, s: &[f64]| -> f64 { (0..n).map(|k| s[k] * (a.u[k] * a.u[k] + a.w[k] * a.w[k])).sum() };
        // the mean goes slowly: what is quick is followed inside the loop, and if both ran together they would feed each other
        self.pull += (((sum(&self.y, &self.slope) + sum(&self.z, &self.slope)) * 0.125 * self.ea / self.tension).min(0.12) - self.pull) * if p.growl > 0.0 { 0.03 } else { 0.35 };
        // the hand that shakes only can stretch it more
        let (depth, wait, rate, ph) = &mut self.vib;
        *wait -= dt;
        if *wait < 0.0 {
            *ph += *rate * dt;
        }
        let shake = *depth * (-*wait / 0.35).clamp(0.0, 1.0) * (0.5 - 0.5 * (*ph * TAU).cos());
        self.glide.0 *= self.glide.1;
        let ratio = bend * (1.0 + self.pull).sqrt() * cents(shake + self.glide.0 * 100.0);
        if self.stopping {
            self.stop = (self.stop + dt / 0.014).min(1.0);
        }
        if self.touch > 0.0 {
            self.touch -= dt;
            self.fresh |= self.touch <= 0.0;
        }
        let moved = ratio / self.ratio - 1.0;
        if self.fresh || self.stopping && self.stop < 1.0 || self.blocks % 64 == 0 {
            self.ratio = ratio;
            self.fresh = false;
            for k in 0..n {
                let q = (k + 1) as f64 * PI / self.len;
                let f = self.om[k] / TAU / 1000.0;
                let palm = if self.palm > 0.0 { let x = (f / p.palm_at).powi(2); self.palm * (p.palm + p.palm_top * x / (1.0 + x)) } else { 0.0 };
                let touch = if self.touch > 0.0 { 500.0 * (q * self.len * 0.5).sin().powi(2) } else { 0.0 };
                let skin = palm + touch + if self.idle { 45.0 * (1.0 - m.free) * (0.3 + f) } else { 0.0 } + self.stop * p.stop * (1.0 + f * 1.5);
                for (pl, loss, det) in [(&mut self.y, self.loss[k], 1.0), (&mut self.z, self.loss[k] * p.z_loss, 1.0 - p.split)] {
                    let (w, g) = (self.om[k] * ratio * det, loss + skin);
                    let (s, c) = (w / sr).sin_cos();
                    let e = (-g / sr).exp();
                    (pl.c[k], pl.s[k]) = (c * e, s * e);
                    if self.picks {
                        let (s, c) = (w / sr / SUB as f64).sin_cos();
                        let e = (-g / sr / SUB as f64).exp();
                        (pl.c4[k], pl.s4[k]) = (c * e, s * e);
                    }
                }
            }
        } else if moved.abs() > 2e-6 {
            // a small change of pitch only turns what each step does a little more
            let d = (ratio - self.ratio) / sr;
            self.ratio = ratio;
            for pl in [&mut self.y, &mut self.z] {
                nudge(&mut pl.c[..n], &mut pl.s[..n], &self.om[..n], d);
                if self.picks {
                    nudge(&mut pl.c4[..n], &mut pl.s4[..n], &self.om[..n], d / SUB as f64);
                }
            }
        }
        let size: f64 = (0..n).map(|k| self.z.u[k].powi(2) + self.z.w[k].powi(2)).sum::<f64>().sqrt();
        let near = if self.reach > 0 { self.frets[0].high } else { 1.0 };
        let hits = self.picks || size * 1.6 > near;
        let (d, aside, r2) = (p.far * 0.001, p.aside * 0.001, (0.0024f64).powi(2));
        let rest = d * d + aside * aside + r2;
        // the field weakens with distance: the signal is not a copy of the movement, and less so when it is big
        let field = |y: f64, z: f64| { let q = (d + z) * (d + z) + (y + aside) * (y + aside) + r2; 1.0 / (q * q.sqrt()) };
        let unit = rest * rest * rest.sqrt() / (3.0 * d) * sr;
        // a fret and the bridge only matter to the big movements
        let few = n.min(48);
        // the stretching of each instant, besides its mean: only the big movements make it
        let main = n.min(32) / 8 * 8;
        let bite = p.growl * 0.25 * self.ea / self.tension / sr * ratio;
        let mean = p.growl * self.pull / sr * ratio;
        let alive = p.growl > 0.0 && size > 1e-5;
        let mut close = 0u32;
        for (i, o) in out.iter_mut().enumerate() {
            if let Some(k) = self.pick.as_mut().filter(|_| self.picks) {
                let h = 1.0 / (sr * SUB as f64);
                let mut gone = false;
                for _ in 0..SUB {
                    if k.t < 0.0 {
                        // it has landed and rests on the string, which falls silent
                        k.t += h;
                        for pl in [&mut self.y, &mut self.z] {
                            pl.u[..n].iter_mut().chain(&mut pl.w[..n]).for_each(|x| *x *= k.land);
                            pl.turn(n, true);
                        }
                        k.at = k.dir.0 * dot(&self.y.w[..n], &k.see) + k.dir.1 * dot(&self.z.w[..n], &k.see);
                        k.last = k.at;
                        continue;
                    }
                    let now = k.dir.0 * dot(&self.y.w[..n], &k.see) + k.dir.1 * dot(&self.z.w[..n], &k.see);
                    let speed = (now - k.last) / h;
                    k.last = now;
                    k.at += k.v * h;
                    k.t += h;
                    let mut f = 0.0;
                    if !gone {
                        let push = (k.k * (k.at - now) + k.c * (k.v - speed)).max(0.0) * k.yields;
                        // a string that comes back at speed pushes the pick aside: it never bears more than what makes it slip
                        let push = push.min(k.escape * 1.02);
                        // the turns of the wire pass one by one under the point
                        k.noise += (rng.bi() - k.noise) * 0.35;
                        match &mut k.slide {
                            None => {
                                f = push * (1.0 + k.rough * 0.5 * k.noise);
                                // it slips when it is bent enough; the blow of a string that was moving only brakes it
                                if k.k * (k.at - now) > k.escape || k.t > 0.04 {
                                    k.slide = Some((0.0, (p.slip * 0.001 * m.soft / k.v).max(3.0 * h), push));
                                }
                            }
                            Some((t, long, f0)) => {
                                *t += h;
                                let x = *t / *long;
                                f = if x < 1.0 { *f0 * (0.5 + 0.5 * (x * PI).cos()) * (1.0 + k.rough * k.noise) } else { 0.0 };
                                gone = x >= 1.0;
                            }
                        }
                    }
                    if f != 0.0 {
                        self.y.push(n, f * k.dir.0, &k.give);
                        self.z.push(n, f * k.dir.1, &k.give);
                    }
                    self.y.turn(n, true);
                    self.z.turn(n, true);
                }
                if gone {
                    self.picks = false;
                }
            } else {
                self.y.turn(n, false);
                self.z.turn(n, false);
            }
            if hits {
                for (j, Fret { high: h, see, give, hard }) in self.frets[..self.reach].iter().enumerate() {
                    // what is far from a fret does not reach it in four samples
                    if i % 4 != 0 && close >> j & 1 == 0 {
                        continue;
                    }
                    let deep = -*h - dot(&self.z.w[..few], see);
                    if i % 4 == 0 {
                        close = close & !(1 << j) | ((deep > -0.0004) as u32) << j;
                    }
                    if deep > 0.0 {
                        // metal takes more than it gives back
                        let k = if deep < self.deep[j] { 0.55 } else { 1.0 };
                        self.z.push(few, deep * k * *hard / sr, give);
                    }
                    self.deep[j] = deep;
                }
            }
            if alive {
                let mut s = 0.0;
                for pl in [&self.y, &self.z] {
                    let (w, k) = (&pl.w[..main], &self.slope[..main]);
                    let mut t = [0.0f64; 8];
                    for (w, k) in w.chunks_exact(8).zip(k.chunks_exact(8)) {
                        (0..8).for_each(|j| t[j] += k[j] * w[j] * w[j]);
                    }
                    s += t.iter().sum::<f64>();
                }
                let k = (s * bite - mean).clamp(-2e-6, 2e-6);
                for pl in [&mut self.y, &mut self.z] {
                    for ((u, w), o) in pl.u[..main].iter_mut().zip(&pl.w[..main]).zip(&self.om[..main]) {
                        *u -= k * o * w;
                    }
                }
            }
            if self.skin.0 > 0.0 {
                self.skin.0 -= 1.0 / sr;
                self.skin.2 += (rng.bi() - self.skin.2) * 0.5;
                self.z.push(few, self.skin.2 * self.skin.1 / sr, &self.lift);
            }
            if m.free > 0.0 {
                if push[i] != 0.0 {
                    self.z.push(few, push[i] * self.tension / 0.004 / sr, &self.lift);
                }
                bridge[i] = dot(&self.z.w[..few], &self.end) * self.tension / 0.004;
            }
            for Coil { see, gain: g, last } in &mut self.coils[..self.wound] {
                let b = field(dot(&self.y.w[..n], see), dot(&self.z.w[..n], see));
                if last.is_nan() {
                    *last = b;
                }
                *o -= (b - *last) * unit * *g;
                *last = b;
            }
        }
        // the highest partials die first: they stop being counted
        if self.blocks % 8 == 0 && !self.picks {
            for pl in [&mut self.y, &mut self.z] {
                // numbers too small for the machine are slow
                pl.u[..n].iter_mut().chain(&mut pl.w[..n]).for_each(|x| if x.abs() < 1e-30 { *x = 0.0 });
            }
            while self.n > 0 {
                let k = self.n - 1;
                let a = |p: &Plane| (p.u[k].abs() + p.w[k].abs()) * self.om[k];
                if a(&self.y) + a(&self.z) > NIL * if k < 6 { 0.2 } else { 1.0 } {
                    break;
                }
                for pl in [&mut self.y, &mut self.z] {
                    (pl.u[k], pl.w[k]) = (0.0, 0.0);
                }
                self.n = k;
            }
        }
    }
}


const HUMBUCKER: Make = Make { scale: 0.648, pickups: [(48.0, 1.0), (0.0, 0.0)], coils: 18.0, ring: (1.0, 1.0), pick: 0.0, soft: 1.0, dull: 1.0, free: 0.6, touch: false };

/// The guitars, how hard each one is played, and how loud it is.
const MAKES: [(Make, f64, f64); 8] = [
    (HUMBUCKER, 1.0, 1.0),
    (Make { scale: 0.628, pickups: [(45.0, 0.45), (150.0, 0.65)], pick: 15.0, ..HUMBUCKER }, 0.8, 1.0),
    (Make { pickups: [(98.0, 0.7), (160.0, 0.5)], coils: 0.0, ring: (1.6, 1.1), pick: 40.0, free: 1.0, ..HUMBUCKER }, 0.45, 1.5),
    (Make { pickups: [(48.0, 0.6), (98.0, 0.6)], coils: 0.0, ring: (1.5, 1.3), free: 0.2, ..HUMBUCKER }, 0.7, 1.2),
    (Make { scale: 0.628, pickups: [(150.0, 1.0), (0.0, 0.0)], ring: (0.5, 0.6), pick: 45.0, soft: 2.0, dull: 3.0, ..HUMBUCKER }, 1.0, 0.6),
    (Make { scale: 0.628, free: 0.35, ..HUMBUCKER }, 1.0, 0.85),
    (Make { scale: 0.673, free: 0.25, ..HUMBUCKER }, 1.0, 1.0),
    (Make { touch: true, ..HUMBUCKER }, 1.0, 1.0),
];

/// How the wood of a solid guitar gives way: frequency, sharpness, and thousandths of a millimetre for each newton.
const WOOD: [(f64, f64, f64); 5] = [(98.0, 28.0, 30.0), (187.0, 35.0, 22.0), (342.0, 40.0, 9.0), (495.0, 45.0, 5.0), (820.0, 40.0, 2.0)];

/// A resonance of the wood: what it is, and what it was doing.
#[derive(Clone, Copy)]
struct Band {
    k: [f64; 3],
    z: [f64; 2],
}

impl Band {
    fn new(freq: f64, q: f64, sr: f64) -> Self {
        let (sin, cos) = (TAU * freq / sr).sin_cos();
        let a = sin / (2.0 * q);
        Band { k: [a / (1.0 + a), -2.0 * cos / (1.0 + a), (1.0 - a) / (1.0 + a)], z: [0.0; 2] }
    }

    fn tick(&mut self, x: f64) -> f64 {
        let y = self.k[0] * x + self.z[0];
        self.z[0] = self.z[1] - self.k[1] * y;
        self.z[1] = -self.k[0] * x - self.k[2] * y;
        y
    }
}

/// How it is played now.
struct Hands {
    make: usize,
    m: Make,
    arm: f64,
    out: f64,
    palm: f64,
    /// Below this strength the palm lies on the strings.
    under: f64,
    vib: f64,
    ties: bool,
    slides: f64,
    noise: f64,
    /// Frets from the nut where the hand likes to be.
    home: f64,
    /// Seconds from a string to the next one in a chord, and how far from the time a note can be.
    strum: f64,
    loose: f64,
    tone: f64,
    bend: f64,
}

/// A note that a hand is about to play.
#[derive(Clone, Copy)]
struct Soon {
    wait: isize,
    string: usize,
    key: u8,
    vel: f64,
    /// Nothing else sounds with it.
    alone: bool,
    /// The same finger goes on from another note.
    tied: bool,
    /// It has already been let go.
    gone: bool,
}

/// The strings go down as the music asks: first only the low one, then all of them.
pub(super) fn tuning(low: f64) -> [f64; 6] {
    let mut open = STANDARD;
    let under = 40.0 - low;
    let all = if under < 1.5 { under } else { under - 2.0 };
    open.iter_mut().for_each(|k| *k -= all);
    open[0] = low;
    open
}

/// The left hand: which strings are for some notes that come together. It looks
/// for what can be reached, few jumps, and that what sounds goes on.
pub(super) struct Fingers {
    pub open: [f64; 6],
    /// Lowest fret under the hand, and where it likes to be.
    pub hand: f64,
    pub home: f64,
    /// The key that each string holds.
    pub held: [Option<u8>; 6],
}

impl Fingers {
    pub fn choose(&self, keys: &[u8]) -> [usize; 6] {
        let mut best = (f64::MAX, [0; 6]);
        self.look(keys, 0, &mut [0; 6], &mut best);
        best.1
    }

    fn look(&self, keys: &[u8], i: usize, put: &mut [usize; 6], best: &mut (f64, [usize; 6])) {
        if i < keys.len() {
            for s in 0..6 {
                if !put[..i].contains(&s) {
                    put[i] = s;
                    self.look(keys, i + 1, put, best);
                }
            }
            return;
        }
        let home = self.home;
        let (mut cost, mut lo, mut hi, mut a, mut b) = (0.0, 99.0f64, 0.0f64, 9, 0);
        for (key, &s) in keys.iter().zip(put.iter()) {
            let fret = *key as f64 - self.open[s];
            cost += match fret {
                f if f < 0.0 => 60.0 - f,
                f if f > 24.0 => 30.0 + f,
                f if f == 0.0 && home > 4.0 && keys.len() == 1 => 2.5,
                _ => 0.0,
            };
            if fret > 0.0 {
                (lo, hi) = (lo.min(fret), hi.max(fret));
            }
            (a, b) = (a.min(s), b.max(s));
            if self.held[s].is_some_and(|k| k != *key) {
                cost += 3.0;
            }
        }
        if hi > 0.0 {
            cost += (hi - lo - if lo > 7.0 { 4.0 } else { 3.0 }).max(0.0).powi(2) * 2.0 + hi * 0.03 + (hi - 15.0).max(0.0) * 0.3;
            let hand = self.moved(lo, hi);
            cost += (hand - self.hand).abs() * 0.4 + (hand - home).abs() * 0.15;
        }
        cost += (b - a + 1 - keys.len()) as f64 * 0.8;
        if cost < best.0 {
            *best = (cost, *put);
        }
    }

    /// Where the hand is after pressing from one fret to another: it covers four.
    fn moved(&self, lo: f64, hi: f64) -> f64 {
        if lo < self.hand { lo } else if hi > self.hand + 3.0 { hi - 3.0 } else { self.hand }
    }

    /// The hand goes to where these are.
    pub fn go(&mut self, keys: &[u8], put: &[usize; 6]) {
        let frets = keys.iter().zip(put).map(|(k, s)| *k as f64 - self.open[*s]).filter(|f| *f > 0.0);
        let (lo, hi) = frets.fold((99.0f64, 0.0f64), |(lo, hi), f| (lo.min(f), hi.max(f)));
        if hi > 0.0 {
            self.hand = self.moved(lo, hi);
        }
    }
}

/// One guitar with somebody who plays it.
struct Player {
    sr: f64,
    p: Phys,
    s: Vec<Str>,
    old: Room,
    open: [f64; 6],
    make: usize,
    circuit: [BiquadState; 2],
    rng: Rng,
    /// Seconds since the last stroke, and if it went up.
    gap: f64,
    up: bool,
    /// Lowest fret under the hand.
    hand: f64,
    soon: Vec<Soon>,
    push: [[f64; STEP]; 6],
    wood: [[Band; 5]; 6],
    mains: f64,
    since: f64,
    shake: f64,
}

impl Player {
    fn new(sr: f64, seed: u32) -> Self {
        Player {
            sr, p: Phys::new(), open: STANDARD, make: 0, circuit: Default::default(), rng: Rng(Noise::new(seed.wrapping_mul(2654435769))),
            s: (0..6).map(|i| Str::new(i, STANDARD[i], sr)).collect(),
            old: Room { y: Plane::new(), z: Plane::new(), om: room(), see: room(), points: Vec::with_capacity(2 * MODES + 2) },
            gap: 9.0, up: false, hand: 2.0, soon: Vec::with_capacity(64), push: [[0.0; STEP]; 6], wood: [WOOD.map(|w| Band::new(w.0, w.1, sr)); 6], mains: 0.0, since: 9.0, shake: 0.0,
        }
    }

    /// Another guitar, or another tuning: it starts in silence.
    fn take(&mut self, make: usize, open: [f64; 6]) {
        if (self.make, self.open) == (make, open) {
            return;
        }
        (self.make, self.open) = (make, open);
        self.soon.clear();
        for (s, open) in self.s.iter_mut().zip(open) {
            (s.n, s.picks, s.held, s.idle, s.pull) = (0, false, false, true, 0.0);
            s.tune(open);
        }
    }

    /// Some notes that start together, from low to high.
    fn chord(&mut self, notes: &[(u8, f64)], at: usize, h: &Hands) {
        let n = notes.len().min(6);
        let mut keys = [0; 6];
        (0..n).for_each(|i| keys[i] = notes[i].0);
        let keys = &keys[..n];
        let mut held = self.s.iter().enumerate().filter(|(_, s)| s.held && !s.quiet());
        let one = held.next().filter(|_| held.next().is_none()).map(|(i, s)| (i, s.key));
        let alone = n == 1 && self.soon.is_empty();
        // a finger that comes while another one is still down: the same string
        let tie = one.filter(|&(i, key)| h.ties && alone && key != keys[0] && key.abs_diff(keys[0]) <= 7 && keys[0] as f64 >= self.open[i]);
        let mut fingers = Fingers { open: self.open, hand: self.hand, home: h.home, held: std::array::from_fn(|i| Some(self.s[i].key).filter(|_| self.s[i].held)) };
        let put = match tie {
            Some((i, _)) => [i; 6],
            None => fingers.choose(keys),
        };
        fingers.go(keys, &put);
        self.hand = fingers.hand;
        // what is fast goes down and up
        if self.gap > 0.045 {
            self.up = self.gap < 0.19 && !self.up;
        }
        self.gap = 0.0;
        let late = h.loose * self.rng.uni() * self.sr;
        // the work of pressing a string is a lot for one moment
        let step = (h.strum * self.sr).max(BLOCK as f64);
        for i in 0..n {
            let turn = (0..n).filter(|&j| if self.up { put[j] > put[i] } else { put[j] < put[i] }).count();
            if self.soon.len() < self.soon.capacity() {
                let wait = at as f64 + late + turn as f64 * step * self.rng.range(1.0, 1.0 + h.loose * 10.0);
                self.soon.push(Soon { wait: wait as isize, string: put[i], key: keys[i], vel: notes[i].1, alone: alone && one.is_none(), tied: tie.is_some(), gone: false });
            }
        }
    }

    fn off(&mut self, key: u8) {
        if let Some(n) = self.soon.iter_mut().find(|n| n.key == key && !n.gone) {
            n.gone = true;
        } else if let Some(s) = self.s.iter_mut().find(|s| s.held && s.key == key) {
            (s.held, s.stopping) = (false, true);
        }
    }

    fn play(&mut self, note: Soon, h: &Hands) {
        let (i, m, p) = (note.string, &h.m, &self.p);
        let palm = if note.vel < h.under { h.palm.max(0.9) } else { h.palm };
        let vel = if note.vel < h.under { note.vel / h.under * 0.9 } else { note.vel } * h.arm;
        let s = &mut self.s[i];
        let fret = note.key as f64 - s.open;
        let before = s.fret;
        let same = note.tied && s.held && !s.quiet();
        (s.key, s.held, s.stopping, s.stop, s.palm, s.fresh) = (note.key, !note.gone, note.gone, 0.0, palm, true);
        s.vib = (if note.alone || note.tied { h.vib * self.rng.range(0.7, 1.2) } else { 0.0 }, self.rng.range(0.3, 0.5), self.rng.range(4.9, 5.9), 0.0);
        // no finger presses with the exact force
        s.glide = (if fret > 0.0 { self.rng.gauss() * 0.012 } else { 0.0 }, 1.0);
        if same && fret != s.fret {
            let touch = if fret > s.fret { [p.hammer * (0.5 + vel), 0.0] } else { [0.0, p.pull * 0.001 * (0.5 + vel)] };
            s.press(fret, m, p, touch, &mut self.old);
            return;
        }
        s.press(fret, m, p, [0.0; 2], &mut self.old);
        s.touch = if m.touch { 0.10 } else { 0.0 };
        s.idle = false;
        let shift = (fret - before).abs();
        if fret > 0.0 && before > 0.0 && shift > 0.0 && shift < 13.0 && h.slides > 0.0 {
            // the hand arrives sliding on the string
            s.skin = (0.012 + 0.01 * shift.min(5.0) * self.rng.uni(), if i < 3 { p.rub_w } else { p.rub } * self.rng.range(0.3, 1.5) * h.slides, 0.0);
        }
        s.strike(vel, self.up, m, p, &mut self.rng);
        if m.free <= 0.0 {
            return;
        }
        for (j, q) in self.s.iter_mut().enumerate() {
            if j == i || q.held {
                continue;
            }
            if q.fret == NEVER {
                q.press(0.0, m, &self.p, [0.0; 2], &mut self.old);
            }
            // the others are there, and answer
            if q.n < 24 {
                q.n = q.all.min(24);
                q.fresh = true;
            }
            if !q.picks && (q.stop >= 1.0 || q.idle || q.pull == 0.0) {
                (q.idle, q.stopping, q.stop, q.fresh) = (true, false, 0.0, true);
            }
            if j.abs_diff(i) == 1 {
                q.skin = (0.004, self.p.brush * (0.3 + vel) * self.rng.range(0.2, 2.0) * 10.0 * h.slides, 0.0);
            }
        }
    }

    fn render(&mut self, out: &mut [f64], h: &Hands, wheel: f64) {
        let dt = STEP as f64 / self.sr;
        self.gap += dt;
        let mut i = 0;
        while i < self.soon.len() {
            self.soon[i].wait -= STEP as isize;
            if self.soon[i].wait < 0 {
                let note = self.soon.remove(i);
                self.play(note, h);
            } else {
                i += 1;
            }
        }
        out.fill(0.0);
        self.shake = (self.shake + 5.4 * dt).fract();
        let bend = (h.bend / 12.0).exp2() * cents(wheel * 45.0 * (0.5 - 0.5 * (self.shake * TAU).cos()));
        let mut force = [[0.0; STEP]; 6];
        for ((s, push), force) in self.s.iter_mut().zip(&self.push).zip(&mut force) {
            s.render(out, bend, &h.m, &self.p, &mut self.rng, push, force);
        }
        if h.m.free > 0.0 {
            // the bridge gives a little, and moves the others
            let mut each = [[0.0; STEP]; 6];
            let mut all = [0.0; STEP];
            let k = self.p.wood * h.m.free * 1e-6;
            for ((f, w), e) in force.iter().zip(&mut self.wood).zip(&mut each) {
                if f.iter().all(|x| x.abs() < 1e-7) {
                    continue;
                }
                for i in 0..STEP {
                    e[i] = w.iter_mut().zip(&WOOD).map(|(b, m)| b.tick(f[i]) * m.2).sum::<f64>() * k;
                    all[i] += e[i];
                }
            }
            for (p, e) in self.push.iter_mut().zip(&each) {
                (0..STEP).for_each(|i| p[i] = all[i] - e[i]);
            }
        }
        // hiss and hum last as long as the hand is on the guitar; then somebody turns the volume down
        self.since = if self.s.iter().any(|s| s.held) { 0.0 } else { self.since + dt };
        let on = (2.5 - self.since).clamp(0.0, 1.0) * h.noise;
        if on > 0.0 {
            let coils = h.m.pickups.iter().filter(|p| p.1 > 0.0).count() as f64;
            let (hiss, hum) = (self.p.hiss * on * 1.7, self.p.hum * on * if h.m.coils > 0.0 { 1.0 } else { 4.0 } * coils);
            for o in out.iter_mut() {
                self.mains = (self.mains + 50.0 / self.sr).fract();
                let a = self.mains * TAU;
                *o += (self.rng.bi() * hiss + hum * (a.sin() + 0.5 * (3.0 * a).sin() + 0.35 * (5.0 * a + 1.0).sin() + 0.25 * (7.0 * a).sin() + 0.15 * (11.0 * a + 2.0).sin())) / self.p.gain;
            }
        }
        let g = self.p.gain * h.out;
        // the knob of tone lets the highs go to the ground
        let open = h.tone.powi(2);
        let ring = Biquad::lowpass((self.p.ring * h.m.ring.0 * (0.12 + 0.88 * open)).min(self.sr * 0.45), (self.p.ring_q * h.m.ring.1 * (0.35 + 0.65 * open)).max(0.4), self.sr);
        let eddy = Biquad::lowpass(self.p.eddy.min(self.sr * 0.45), 0.6, self.sr);
        for o in out.iter_mut() {
            let x = ring.tick(&mut self.circuit[0], *o * g);
            *o = eddy.tick(&mut self.circuit[1], x);
        }
    }
}

crate::params! {
    make: choice("Guitar", "Guitar", &["two coils", "both pickups", "single coils", "funky", "hollow", "short neck", "long neck", "harmonics"], 0),
    low: whole("Lowest note", "Guitar", 26.0, 40.0, 40.0, "note"),
    tone: lin("Tone", "Guitar", 0.0, 1.0, 1.0, ""),
    pick: lin("Pick place", "Right hand", -40.0, 60.0, 0.0, "mm"),
    soft: log("Softness", "Right hand", 0.5, 4.0, 1.0, "x"),
    force: lin("Force", "Right hand", 0.2, 1.2, 1.0, "x"),
    vel: lin("Velocity", "Right hand", 0.0, 1.0, 1.0, ""),
    palm: lin("Palm", "Right hand", 0.0, 1.0, 0.0, ""),
    under: lin("Palm under", "Right hand", 0.0, 1.0, 0.0, ""),
    strum: lin("Strum", "Right hand", 0.0, 0.08, 0.004, "s"),
    ties: choice("Ties", "Left hand", &["off", "on"], 1),
    hand: whole("Position", "Left hand", 0.0, 15.0, 2.0, "fret"),
    vib: lin("Vibrato", "Left hand", 0.0, 60.0, 8.0, "ct"),
    slides: lin("Finger noise", "Left hand", 0.0, 2.0, 1.0, "x"),
    range: whole("Bend", "Left hand", 0.0, 24.0, 2.0, "st"),
    two: choice("Two guitars", "Output", &["off", "on"], 0),
    loose: lin("Loose", "Output", 0.0, 0.03, 0.002, "s"),
    noise: lin("Hum", "Output", 0.0, 2.0, 0.3, "x"),
    level: lin("Level", "Output", -60.0, 6.0, 0.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Riff", group: "Heavy", params: "under=0.6" },
    Preset { name: "Wall, low", group: "Heavy", params: "make=long_neck low=33 under=0.6 two=on loose=0.008" },
    Preset { name: "Chug", group: "Heavy", params: "make=long_neck low=35 palm=1 soft=0.7 two=on loose=0.006" },
    Preset { name: "Short and thick", group: "Heavy", params: "make=short_neck under=0.55" },
    Preset { name: "Singing", group: "Lead", params: "make=both_pickups vib=24 hand=7 pick=10" },
    Preset { name: "Biting", group: "Lead", params: "make=two_coils vib=20 hand=9 pick=-20 soft=0.7" },
    Preset { name: "Clean arpeggio", group: "Clean", params: "make=single_coils ties=off strum=0.01 force=0.9" },
    Preset { name: "Slow strum", group: "Clean", params: "make=single_coils ties=off strum=0.028" },
    Preset { name: "Funk", group: "Clean", params: "make=funky under=0.6 strum=0.006 vib=0" },
    Preset { name: "Old jazz", group: "Clean", params: "make=hollow tone=0.75 vib=5" },
    Preset { name: "Bells", group: "Clean", params: "make=harmonics ties=off vib=0" },
];

pub static SPEC: Spec = Spec {
    kind: "guitar",
    title: "Electric Guitar",
    about: "An electric guitar by calculation, whole: six strings that keep moving from one note to the next, a pick that bends them until they escape, fingers, palm, frets they hit when they are played hard, and coils. It is what comes out of its jack: put `amp` after it. A hand chooses the strings and the frets, six notes at most; `low` is the lowest string (40 is E), and a riff wants it on its lowest note. `under` is the strength below which the notes are muted with the palm, so one track has both the muted and the open ones: with 0.6, velocity 0.5 is muted and 0.9 open; `palm` mutes them all. A note that starts before the previous one ends is tied to it (`ties`). `two` plays it with two guitars, one at each side, that are never the same: the way to make walls.",
    color: [112, 38, 34],
    params: PARAMS,
    inputs: &[cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Guitar { players: [Player::new(sr, 3), Player::new(sr, 77)], level: Ramp::default() }),
};

struct Guitar {
    players: [Player; 2],
    level: Ramp,
}

impl Processor for Guitar {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let make = (g(P::make) as usize).min(MAKES.len() - 1);
        let (mut m, arm, loud) = MAKES[make];
        m.pick += g(P::pick);
        m.soft *= g(P::soft);
        let mut h = Hands {
            make, m, arm: arm * g(P::force), out: loud, palm: g(P::palm), under: g(P::under), vib: g(P::vib), ties: g(P::ties) > 0.5, slides: g(P::slides), noise: g(P::noise),
            home: g(P::hand), strum: g(P::strum), loose: g(P::loose), tone: g(P::tone), bend: inputs.cv(0) + cx.bend * g(P::range) / 2.0,
        };
        let two = g(P::two) > 0.5;
        let open = tuning(g(P::low));
        for (which, player) in self.players.iter_mut().enumerate().take(if two { 2 } else { 1 }) {
            player.take(h.make, open);
            if which == 1 {
                // somebody else, with another guitar
                h.m.pick += 7.0;
                h.m.ring.0 *= 0.93;
            }
            let mut i = 0;
            while i < cx.notes.len() {
                let e = cx.notes[i];
                if e.vel <= 0.0 {
                    player.off(e.pitch);
                    i += 1;
                    continue;
                }
                // those that start at once are a chord
                let mut chord = [(0, 0.0); 6];
                let mut n = 0;
                while let Some(e) = cx.notes.get(i).filter(|x| x.vel > 0.0 && x.at == e.at) {
                    if n < 6 && !chord[..n].iter().any(|c| c.0 == e.pitch) {
                        chord[n] = (e.pitch, 1.0 - g(P::vel) * (1.0 - e.vel));
                        n += 1;
                    }
                    i += 1;
                }
                chord[..n].sort_unstable_by_key(|c| c.0);
                player.chord(&chord[..n], e.at, &h);
            }
            let side = if which == 0 { &mut out[0].l } else { &mut out[0].r };
            for part in side.chunks_mut(STEP) {
                player.render(part, &h, cx.wheel);
            }
        }
        if !two {
            out[0].r = out[0].l;
        }
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            out[0].l[i] *= level;
            out[0].r[i] *= level;
        }
    }
}

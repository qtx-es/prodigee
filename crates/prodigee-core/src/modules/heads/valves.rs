//! Valve amplifiers from their circuit diagrams: each triode with its load line, its cathode and the capacitor that feeds it,
//! the network of the tone knobs, and two power tubes that take turns, with a supply that gives way and a loudspeaker that is
//! not a resistor. It runs eight times faster than the sound, so that what distortion makes above 24 kHz can be thrown away
//! instead of coming back as noise.

use crate::dsp::{Biquad, BiquadState};
use std::f64::consts::PI;

pub const OS: usize = 8;

/// The numbers of a tube in the equations of Koren: how much it amplifies, its
/// exponent, and three of its shape.
type Koren = [f64; 5];
/// 12AX7, 12AT7, 12AY7 and 12AU7: from the most gain to the least.
const FIRST: [Koren; 4] = [[100.0, 1.4, 1060.0, 600.0, 300.0], [60.0, 1.35, 460.0, 300.0, 300.0], [44.0, 1.113, 1192.4, 409.96, 300.0], [21.5, 1.3, 1180.0, 84.0, 300.0]];
/// The one that was found, 6V6, 6L6, EL34, EL84 and 6550, and how many times the
/// load of the first one each one wants.
const LAST: [(Koren, f64); 6] = [
    ([11.0, 1.35, 650.0, 60.0, 24.0], 1.0), ([10.7, 1.31, 1672.0, 41.16, 12.7], 2.4), ([8.7, 1.35, 1460.0, 48.0, 12.0], 1.5), ([11.0, 1.35, 650.0, 60.0, 24.0], 1.0),
    ([21.29, 1.24, 401.7, 111.04, 17.9], 2.0), ([7.9, 1.35, 890.0, 60.0, 24.0], 0.85),
];

/// Current of a triode (A), from the voltages of grid and plate against the cathode.
fn triode([mu, ex, kg, kp, kvb]: Koren, vg: f64, vp: f64) -> f64 {
    let vp = vp.max(0.0);
    let x = kp * (1.0 / mu + vg / (kvb + vp * vp).sqrt());
    let e = vp / kp * if x > 30.0 { x } else { x.exp().ln_1p() };
    2.0 * e.powf(ex) / kg
}
/// Current of a power pentode, with its screen at `vs`.
fn pentode([mu, ex, kg, kp, kvb]: Koren, vg: f64, vp: f64, vs: f64) -> f64 {
    let x = kp * (1.0 / mu + vg / vs);
    let e = vs / kp * if x > 30.0 { x } else { x.exp().ln_1p() };
    2.0 * e.powf(ex) / kg * (vp.max(0.0) / kvb).atan()
}
/// Finds where `f`, that goes down, crosses zero.
fn cross(mut a: f64, mut b: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut fa, mut fb) = (f(a), f(b));
    if fa <= 0.0 {
        return a;
    }
    if fb > 0.0 {
        return b;
    }
    // a straight line between both ends, and the end that stays counts half
    let mut side = 0;
    for turn in 0..60 {
        let m = if turn % 8 == 7 { 0.5 * (a + b) } else { (a * fb - b * fa) / (fb - fa) };
        let fm = f(m);
        if fm > 0.0 {
            (a, fa) = (m, fm);
            if side == 1 {
                fb *= 0.5;
            }
            side = 1;
        } else {
            (b, fb) = (m, fm);
            if side == -1 {
                fa *= 0.5;
            }
            side = -1;
        }
        if b - a < 1e-10 || fm.abs() < 1e-16 {
            return m;
        }
    }
    0.5 * (a + b)
}

/// A curve kept as a table.
#[derive(Clone)]
struct Table {
    lo: f64,
    k: f64,
    v: std::sync::Arc<Vec<f64>>,
}
impl Table {
    fn new(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> Self {
        const N: usize = 2048;
        Table { lo, k: N as f64 / (hi - lo), v: std::sync::Arc::new((0..=N + 1).map(|i| f(lo + (hi - lo) * i as f64 / N as f64)).collect()) }
    }
    #[inline]
    fn at(&self, x: f64) -> f64 {
        let u = ((x - self.lo) * self.k).clamp(0.0, (self.v.len() - 2) as f64);
        let i = u as usize;
        self.v[i] + (self.v[i + 1] - self.v[i]) * (u - i as f64)
    }
}
/// One pole that lets the lows through.
#[derive(Clone, Copy)]
struct Pole(f64, f64);
impl Pole {
    fn new(hz: f64, rate: f64) -> Self {
        Pole(1.0 - (-2.0 * PI * hz / rate).exp(), 0.0)
    }
    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        self.1 += (x - self.1) * self.0;
        self.1
    }
}

/// A triode as it is drawn: what feeds it, and what is around it. Ohms, farads and volts.
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    /// capacitor from the stage before, and the two resistors after it: in series, and to ground
    pub cap: f64,
    pub over: f64,
    pub under: f64,
    /// capacitor over the one in series, that lets the highs jump (0, none)
    pub jump: f64,
    pub plate: f64,
    pub cathode: f64,
    /// capacitor of the cathode (0, none: it corrects itself)
    pub bypass: f64,
    pub supply: f64,
}
#[derive(Clone)]
struct Stage {
    p: Tri,
    /// plate voltage, and current, by the voltage of the grid
    out: Table,
    amp: Table,
    vk: f64,
    rest: f64,
    vc: f64,
    k: f64,
    rs: f64,
    jump: Pole,
    miller: Pole,
    dc: f64,
    /// What it gives at rest.
    zero: f64,
}
impl Stage {
    /// `load`: ohms of what comes after.
    fn new(p: Tri, tube: Koren, load: f64, rate: f64) -> Self {
        // at rest nothing goes into the load, because of its capacitor
        let ip = |vg: f64, vk: f64, th: f64, r: f64| {
            let v = cross(0.0, th, |v| (th - v) / r - triode(tube, vg - vk, v - vk));
            ((th - v) / r, v)
        };
        let vk = cross(0.0, 60.0, |vk| ip(0.0, vk, p.supply, p.plate).0 - vk / p.cathode);
        let rest = ip(0.0, vk, p.supply, p.plate).1;
        // and when it moves, the load is there
        let r = p.plate * load / (p.plate + load);
        let th = (p.supply * load + rest * p.plate) / (p.plate + load);
        let solve = |x: f64| {
            if p.bypass > 0.0 {
                ip(x, 0.0, th - vk, r)
            } else {
                // without a capacitor the cathode follows the grid
                let k = cross(0.0, 90.0, |k| ip(x, k, th, r).0 - k / p.cathode);
                ip(x, k, th, r)
            }
        };
        let shift = if p.bypass > 0.0 { vk } else { 0.0 };
        let (lo, hi) = if p.bypass > 0.0 { (-9.0, 4.0) } else { (-30.0, 60.0) };
        let k = p.under / (p.over + p.under);
        let rs = (p.over * k).max(1000.0);
        Stage {
            out: Table::new(lo, hi, |x| solve(x).1 + shift - rest), amp: Table::new(lo, hi, |x| solve(x).0), vk, rest: vk, vc: 0.0, k, rs,
            jump: Pole::new(1.0 / (2.0 * PI * rs * p.jump.max(1e-13)), rate), miller: Pole::new((1.0 / (2.0 * PI * rs * 110e-12)).min(60_000.0), rate), dc: 1.0 / rate, zero: 0.0, p,
        }
    }
    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let s = x - self.vc;
        let low = self.jump.tick(s);
        let open = self.miller.tick(s * self.k + if self.p.jump > 0.0 { (s - low) * (1.0 - self.k) } else { 0.0 });
        let on = self.p.bypass > 0.0;
        // a grid that goes over its cathode takes current, and that current charges the capacitor: after a blow the stage
        // stays half shut for a while
        let limit = if on { self.vk } else { self.rest + 0.93 * open.max(0.0) };
        let over = open - limit + 0.15;
        let ig = 0.5 * (over + (over * over + 0.02).sqrt()) / (self.rs + 2700.0);
        let g = open - ig * self.rs;
        self.vc += (s / (self.p.over + self.p.under) + ig) / self.p.cap * self.dc;
        let u = if on { g - self.vk } else { g };
        if on {
            self.vk += (self.amp.at(u) - self.vk / self.p.cathode) / self.p.bypass * self.dc;
        }
        self.out.at(u) - self.zero
    }

    /// Waits until it is at rest, and calls that zero: what comes after can then
    /// be turned up without a blow.
    fn warm(&mut self, rate: f64) {
        // the largest capacitor takes a second: with the clock running fast
        let dc = self.dc;
        let mut last = 0.0;
        for hurry in [30.0, 1.0] {
            self.dc = dc * hurry;
            for _ in 0..(rate * 0.4) as usize {
                last = self.tick(0.0);
            }
        }
        self.zero += last;
    }
}

/// The three knobs that share one network (Yeh and Smith wrote its equation): treble, bass and middle resistors, the slope
/// one, and the three capacitors.
#[derive(Clone, Copy, Debug)]
pub struct Stack {
    pub r: [f64; 4],
    pub c: [f64; 3],
}
#[derive(Clone)]
struct Tone {
    b: [f64; 4],
    a: [f64; 4],
    z: [f64; 3],
}
impl Tone {
    /// Knobs from 0 to 1.
    fn new(s: &Stack, treble: f64, mid: f64, bass: f64, rate: f64) -> Self {
        let [r1, r2, r3, r4] = s.r;
        let [c1, c2, c3] = s.c;
        let (t, m, l) = (treble, mid, (3.4 * (bass - 1.0)).exp());
        let b1 = t * c1 * r1 + m * c3 * r3 + l * (c1 * r2 + c2 * r2) + (c1 * r3 + c2 * r3);
        let b2 = t * (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4) - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3) + m * (c1 * c3 * r1 * r3 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4) + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3) + (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r3 * r4);
        let q = c1 * c2 * c3;
        let b3 = l * m * q * (r1 * r2 * r3 + r2 * r3 * r4) - m * m * q * (r1 * r3 * r3 + r3 * r3 * r4) + m * q * (r1 * r3 * r3 + r3 * r3 * r4) + t * q * r1 * r3 * r4 - t * m * q * r1 * r3 * r4 + t * l * q * r1 * r2 * r4;
        let a1 = (c1 * r1 + c1 * r3 + c2 * r3 + c2 * r4 + c3 * r4) + m * c3 * r3 + l * (c1 * r2 + c2 * r2);
        let a2 = m * (c1 * c3 * r1 * r3 - c2 * c3 * r3 * r4 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3) + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3) - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * (c1 * c2 * r2 * r4 + c1 * c2 * r1 * r2 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4) + (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4 + c1 * c2 * r3 * r4 + c1 * c2 * r1 * r3 + c1 * c3 * r3 * r4 + c2 * c3 * r3 * r4);
        let a3 = l * m * q * (r1 * r2 * r3 + r2 * r3 * r4) - m * m * q * (r1 * r3 * r3 + r3 * r3 * r4) + m * q * (r3 * r3 * r4 + r1 * r3 * r3 - r1 * r3 * r4) + l * q * r1 * r2 * r4 + q * r1 * r3 * r4;
        // bilinear: s = k (1 - z) / (1 + z)
        let k = 2.0 * rate;
        let turn = |p: [f64; 4]| {
            let [p0, p1, p2, p3] = [p[0], p[1] * k, p[2] * k * k, p[3] * k * k * k];
            [p0 + p1 + p2 + p3, 3.0 * p0 + p1 - p2 - 3.0 * p3, 3.0 * p0 - p1 - p2 + 3.0 * p3, p0 - p1 + p2 - p3]
        };
        let (b, a) = (turn([0.0, b1, b2, b3]), turn([1.0, a1, a2, a3]));
        Tone { b: b.map(|x| x / a[0]), a: a.map(|x| x / a[0]), z: [0.0; 3] }
    }
    /// Other knobs, and it goes on with what it had.
    fn turn(&mut self, s: &Stack, treble: f64, mid: f64, bass: f64, rate: f64) {
        *self = Tone { z: self.z, ..Tone::new(s, treble, mid, bass, rate) };
    }
    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[1] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[2] * y + self.z[2];
        self.z[2] = self.b[3] * x - self.a[3] * y;
        y
    }
}

/// The two tubes that push the loudspeaker.
#[derive(Clone, Copy, Debug)]
pub struct Power {
    pub supply: f64,
    pub bias: f64,
    /// ohms that each tube sees
    pub load: f64,
    /// volts that the supply loses with the tubes wide open, and seconds that it takes
    pub sag: f64,
    pub slow: f64,
    /// volts in the grids for each one before the splitter
    pub split: f64,
    /// dB that the loudspeaker takes where it resonates and in the highs, for not being a resistor
    pub bump: f64,
    pub rise: f64,
}
#[derive(Clone)]
struct Push {
    p: Power,
    /// The curves of each kind of tube, and where it rests.
    kinds: std::sync::Arc<Vec<Kind>>,
    kind: usize,
    out: Table,
    draw: Table,
    /// Where it rests now, and where it is going to.
    bias: f64,
    to: f64,
    vc: [f64; 2],
    down: f64,
    idle: f64,
    k: f64,
    dt: f64,
}
/// One kind of power tube in that place.
struct Kind {
    out: Table,
    draw: Table,
    bias: f64,
    load: f64,
    /// Volts from nothing to a grid that shuts it.
    shut: f64,
}
impl Kind {
    fn new(p: &Power, i: usize) -> Self {
        let (tube, times) = LAST[i];
        let load = p.load * times;
        let solve = |g: f64| cross(0.0, p.supply, |v| (p.supply - v) / load - pentode(tube, g, v, p.supply * 0.97));
        let draw = Table::new(-110.0, 20.0, |g| (p.supply - solve(g)) / load);
        // at rest, a tenth of what they give wide open, as a technician would leave
        // them; the one that was found stays where it was
        let bias = if i == 0 { p.bias } else { cross(-100.0, 0.0, |g| p.supply / load * 0.1 - draw.at(g)) };
        Kind { out: Table::new(-110.0, 20.0, |g| p.supply - solve(g)), draw, bias, load, shut: p.supply * 0.97 / tube[0] }
    }
}
impl Push {
    fn new(p: Power, rate: f64) -> Self {
        let kinds: Vec<Kind> = (0..LAST.len()).map(|i| Kind::new(&p, i)).collect();
        let (out, draw) = (kinds[0].out.clone(), kinds[0].draw.clone());
        let idle = 2.0 * draw.at(p.bias);
        Push { kinds: std::sync::Arc::new(kinds), kind: 0, out, draw, bias: p.bias, to: p.bias, vc: [0.0; 2], down: 0.0, idle, k: 1.0 / (p.slow * rate), dt: 1.0 / rate, p }
    }
    /// Other tubes, and how hot they rest: -1 almost shut, 0 as they should, 1 burning.
    fn change(&mut self, kind: usize, hot: f64) {
        let k = &self.kinds[kind.min(self.kinds.len() - 1)];
        if kind != self.kind {
            (self.out, self.draw, self.kind) = (k.out.clone(), k.draw.clone(), kind);
        }
        self.to = if hot < 0.0 { k.bias + hot * 0.16 * k.shut } else { k.bias * (1.0 - 0.3 * hot) };
        if self.to != self.bias {
            self.idle = 2.0 * k.draw.at(self.to);
        }
    }
    #[inline]
    fn tick(&mut self, x: f64) -> f64 {
        if self.bias != self.to {
            self.bias += (self.to - self.bias) * self.k;
            if (self.to - self.bias).abs() < 1e-6 {
                self.bias = self.to;
            }
        }
        let mut v = [0.0; 2];
        let mut i = 0.0;
        for (j, s) in [x, -x].into_iter().enumerate() {
            // the splitter is another triode, and it also has an end
            let s = s * self.p.split;
            let s = s / (1.0 + (s / 95.0).powi(2)).sqrt();
            let open = s - self.vc[j];
            let over = open + self.bias;
            let ig = 0.5 * (over + (over * over + 1.0).sqrt()) / 90_000.0;
            self.vc[j] += (open / 220_000.0 + ig) / 47e-9 * self.dt;
            // less voltage in the screen is as more bias
            let g = self.bias + open - ig * 82_000.0 - self.down * 0.11;
            v[j] = self.out.at(g);
            i += self.draw.at(g);
        }
        let full = (self.p.supply / self.kinds[self.kind].load).max(1e-3);
        self.down += ((i - self.idle).max(0.0) / full * self.p.sag - self.down) * self.k;
        (v[0] - v[1]) * (1.0 - self.down / self.p.supply)
    }
}

/// A whole head.
#[derive(Clone, Debug)]
pub struct Diagram {
    /// volts that a full scale signal has at the jack
    pub volts: f64,
    pub tubes: Vec<Tri>,
    /// after which tube are the gain knob and the tone knobs
    pub gain_after: usize,
    pub tone_after: usize,
    pub stack: Stack,
    /// a cathode follower before the tone knobs
    pub follower: bool,
    pub power: Power,
    /// how much the gain knob has been moved from where it was found: 1, nothing
    pub turn: f64,
    /// where the knobs were left, from 0 to 1
    pub gain: f64,
    pub treble: f64,
    pub mid: f64,
    pub bass: f64,
    pub master: f64,
}
const ENGLISH: Stack = Stack { r: [220e3, 1e6, 25e3, 33e3], c: [470e-12, 22e-9, 22e-9] };
const AMERICAN: Stack = Stack { r: [250e3, 250e3, 10e3, 100e3], c: [250e-12, 100e-9, 47e-9] };
const T: Tri = Tri { cap: 22e-9, over: 1000.0, under: 1e6, jump: 0.0, plate: 100e3, cathode: 1500.0, bypass: 22e-6, supply: 300.0 };

/// An audio pot: half way it lets a tenth through.
fn log_pot(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    (81f64.powf(x) - 1.0) / 80.0
}

/// Goes up to the fast rate, lets somebody work there, and comes back without what does not fit under 21 kHz.
#[derive(Clone)]
pub struct Fast {
    up: Vec<[f64; TAPS]>,
    down: Vec<f64>,
    x: Vec<f64>,
    y: Vec<f64>,
}
const TAPS: usize = 32;
#[inline]
fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut s = [0.0f64; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        (0..8).for_each(|j| s[j] += a[j] * b[j]);
    }
    s.iter().sum()
}
impl Fast {
    pub fn new(sr: f64) -> Self {
        let (rate, top) = (sr * OS as f64, (sr * 0.448).min(21_500.0));
        let n = TAPS * OS;
        let mut h: Vec<f64> = (0..n)
            .map(|i| {
                let t = i as f64 - (n as f64 - 1.0) / 2.0;
                let w = 0.42 - 0.5 * (2.0 * PI * (i as f64 + 0.5) / n as f64).cos() + 0.08 * (4.0 * PI * (i as f64 + 0.5) / n as f64).cos();
                (2.0 * PI * top / rate * t).sin() / t * w
            })
            .collect();
        let s: f64 = h.iter().sum();
        h.iter_mut().for_each(|x| *x /= s);
        let up = (0..OS).map(|p| std::array::from_fn(|k| h[(TAPS - 1 - k) * OS + p] * OS as f64)).collect();
        Fast { up, down: h, x: vec![0.0; TAPS - 1], y: vec![0.0; n - 1] }
    }

    /// Room for a block, that a copy does not take with it.
    pub fn ready(&mut self, n: usize) {
        self.x.reserve(n);
        self.y.reserve(n * OS);
    }

    pub fn rest(&mut self, new: &Fast) {
        self.x.copy_from_slice(&new.x);
        self.y.copy_from_slice(&new.y);
    }

    pub fn run(&mut self, b: &mut [f64], mut f: impl FnMut(f64) -> f64) {
        let n = b.len();
        self.x.extend_from_slice(b);
        for i in 0..n {
            for h in &self.up {
                self.y.push(f(dot(&self.x[i..i + TAPS], h)));
            }
        }
        self.x.drain(..n);
        for (i, o) in b.iter_mut().enumerate() {
            *o = dot(&self.y[i * OS..i * OS + self.down.len()], &self.down);
        }
        self.y.drain(..n * OS);
    }
}

#[derive(Clone)]
pub struct Valves {
    d: Diagram,
    v: Vec<Stage>,
    /// The first one with each kind of tube, warm.
    first: std::sync::Arc<Vec<Stage>>,
    which: usize,
    tone: Tone,
    push: Push,
    gain: f64,
    bright: Pole,
    master: f64,
    /// what the loudspeaker does to the tubes
    cone: [(Biquad, BiquadState); 2],
    dc: Pole,
    fast: Option<Fast>,
    rate: f64,
}
impl Valves {
    pub fn new(d: &Diagram, sr: f64) -> Self {
        let rate = sr * OS as f64;
        let make = |i: usize, tube: Koren| {
            let mut stage = Stage::new(d.tubes[i], tube, d.tubes.get(i + 1).map_or(470e3, |n| n.over + n.under), rate);
            // the heaters
            stage.warm(rate);
            stage
        };
        let (mut v, first): (Vec<Stage>, Vec<Stage>) = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..d.tubes.len()).map(|i| s.spawn(move || make(i, FIRST[0]))).collect();
            let others: Vec<_> = FIRST.iter().map(|t| s.spawn(move || make(0, *t))).collect();
            let end = |j: std::thread::ScopedJoinHandle<Stage>| j.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            (jobs.into_iter().map(end).collect(), others.into_iter().map(end).collect())
        });
        v[0] = first[0].clone();
        let cone = [(Biquad::peak(105.0, 0.9, d.power.bump, sr), BiquadState::default()), (Biquad::shelf(-1.0, 2300.0, d.power.rise, sr), BiquadState::default())];
        let mut a = Valves {
            v, first: std::sync::Arc::new(first), which: 0, tone: Tone::new(&d.stack, d.treble, d.mid, d.bass, rate), push: Push::new(d.power, rate), gain: log_pot(d.gain), bright: Pole::new(1400.0, rate), master: log_pot(d.master), cone, dc: Pole::new(12.0, rate),
            fast: Some(Fast::new(sr)), rate, d: d.clone(),
        };
        let mut z = vec![0.0; 480];
        for _ in 0..10 {
            z.fill(0.0);
            a.run(&mut z);
        }
        a
    }

    pub fn ready(&mut self, n: usize) {
        if let Some(fast) = &mut self.fast {
            fast.ready(n);
        }
    }

    /// As another that is the same one, without asking for memory.
    pub fn rest(&mut self, new: &Valves) {
        for (a, b) in self.v.iter_mut().zip(&new.v) {
            (a.vk, a.vc, a.jump, a.miller) = (b.vk, b.vc, b.jump, b.miller);
        }
        // the tables are shared, so nothing is asked for
        (self.v[0], self.which) = (new.v[0].clone(), new.which);
        self.tone.z = new.tone.z;
        (self.push.vc, self.push.down) = (new.push.vc, new.push.down);
        (self.push.out, self.push.draw, self.push.kind) = (new.push.out.clone(), new.push.draw.clone(), new.push.kind);
        (self.push.bias, self.push.to, self.push.idle) = (new.push.bias, new.push.to, new.push.idle);
        (self.bright, self.dc, self.cone) = (new.bright, new.dc, new.cone);
        if let (Some(a), Some(b)) = (&mut self.fast, &new.fast) {
            a.rest(b);
        }
    }

    /// The knobs, from 0 to 1 with the place where they were found in the
    /// middle: gain, bass, middle, treble, how hard the power tubes are pushed,
    /// and how much the supply gives way against what it did. Then which is the
    /// first tube, which are the last ones, and how hot these rest.
    pub fn turn(&mut self, [gain, bass, mid, treble, master, sag, first, last, hot]: [f64; 9]) {
        let first = (first as usize).min(FIRST.len() - 1);
        if first != self.which {
            (self.which, self.v[0]) = (first, self.first[first].clone());
        }
        self.push.change((last as usize).min(LAST.len() - 1), hot.clamp(-1.0, 1.0));
        let d = &self.d;
        self.tone.turn(&d.stack, knob(d.treble, treble), knob(d.mid, mid), knob(d.bass, bass), self.rate);
        self.master = log_pot(d.master) * master;
        self.push.p.sag = d.power.sag * sag;
        self.d.turn = gain;
    }
    #[inline]
    fn step(&mut self, x: f64) -> f64 {
        let mut s = x * self.d.volts;
        for i in 0..self.v.len() {
            s = self.v[i].tick(s);
            if i == self.d.gain_after {
                // the small capacitor of the gain knob: with it low, the highs still pass
                let low = self.bright.tick(s);
                s = (low * self.gain + (s - low) * (self.gain + (1.0 - self.gain) * 0.25)) * self.d.turn;
            }
            if i == self.d.tone_after {
                if self.d.follower {
                    // it copies its grid, but gives in when it goes up
                    s = if s > 0.0 { s / (1.0 + s / 160.0) } else { s };
                }
                s = self.tone.tick(s);
            }
        }
        let s = s - self.dc.tick(s);
        self.push.tick(s * self.master)
    }
    pub fn run(&mut self, b: &mut [f64]) {
        let Some(mut fast) = self.fast.take() else { return };
        fast.run(b, |x| self.step(x));
        self.fast = Some(fast);
        for o in b {
            *o /= self.push.p.supply;
            for (f, s) in &mut self.cone {
                *o = f.tick(s, *o);
            }
        }
    }
}

/// The amplifiers, by name.
pub fn diagram(name: &str) -> Option<Diagram> {
    let fixed = Power { supply: 440.0, bias: -48.0, load: 1050.0, sag: 40.0, slow: 0.05, split: 26.0, bump: 3.0, rise: 3.0 };
    Some(match name {
        // the big clean one of America, of the sixties
        "round" => Diagram {
            volts: 1.0, turn: 1.0, tubes: vec![Tri { cap: 1e-6, over: 34e3, supply: 270.0, ..T }, Tri { cap: 47e-9, over: 1e3, cathode: 820.0, supply: 270.0, ..T }, Tri { cap: 22e-9, over: 220e3, under: 220e3, cathode: 820.0, bypass: 0.0, supply: 400.0, ..T }],
            gain_after: 0, tone_after: 0, stack: AMERICAN, follower: false, power: Power { supply: 460.0, bias: -52.0, sag: 22.0, split: 24.0, ..fixed }, gain: 0.45, treble: 0.6, mid: 0.5, bass: 0.4, master: 0.5,
        },
        // the English one that chimes: no negative feedback and a supply that sags
        "chime" => Diagram {
            volts: 1.0, turn: 1.0, tubes: vec![Tri { cap: 1e-6, over: 34e3, supply: 280.0, ..T }, Tri { cap: 47e-9, over: 1e3, supply: 280.0, ..T }],
            gain_after: 0, tone_after: 1, stack: Stack { r: [1e6, 1e6, 10e3, 100e3], c: [50e-12, 22e-9, 22e-9] }, follower: true, power: Power { supply: 320.0, bias: -11.0, load: 1900.0, sag: 45.0, slow: 0.03, split: 22.0, bump: 5.0, rise: 5.0 }, gain: 0.6, treble: 0.5, mid: 0.6, bass: 0.4, master: 0.5,
        },
        // the English one of rock
        "rock" => Diagram {
            volts: 1.0, turn: 1.0, tubes: vec![Tri { cap: 1e-6, over: 68e3, cathode: 2700.0, bypass: 0.68e-6, ..T }, Tri { cap: 22e-9, over: 470e3, under: 1e6, jump: 470e-12, cathode: 10e3, bypass: 0.0, ..T }, Tri { cap: 22e-9, over: 470e3, under: 470e3, jump: 470e-12, cathode: 820.0, bypass: 0.0, ..T }],
            gain_after: 0, tone_after: 2, stack: ENGLISH, follower: true, power: Power { bias: -40.0, ..fixed }, gain: 0.6, treble: 0.6, mid: 0.6, bass: 0.5, master: 0.35,
        },
        // four stages in a row, one of them almost shut: the ones of high gain
        "lead" => Diagram {
            volts: 1.0, turn: 1.0,
            tubes: vec![Tri { cap: 1e-6, over: 68e3, cathode: 1800.0, bypass: 1e-6, plate: 220e3, ..T }, Tri { cap: 22e-9, over: 470e3, jump: 1e-9, cathode: 1800.0, bypass: 1e-6, ..T }, Tri { cap: 22e-9, over: 470e3, under: 470e3, cathode: 39e3, bypass: 0.0, ..T }, Tri { cap: 22e-9, over: 220e3, under: 330e3, cathode: 1500.0, bypass: 0.0, ..T }],
            gain_after: 0, tone_after: 3, stack: Stack { r: [250e3, 1e6, 25e3, 47e3], c: [470e-12, 22e-9, 22e-9] }, follower: true, power: Power { sag: 60.0, bump: 4.0, rise: 4.0, ..fixed }, gain: 0.65, treble: 0.6, mid: 0.4, bass: 0.5, master: 0.3,
        },
        // as the one before, with smaller capacitors: the lows arrive clean at the distortion
        "modern" => Diagram {
            volts: 1.0, turn: 1.0,
            tubes: vec![Tri { cap: 1e-6, over: 68e3, cathode: 1800.0, bypass: 0.68e-6, plate: 220e3, ..T }, Tri { cap: 2.2e-9, over: 470e3, jump: 1e-9, cathode: 1800.0, bypass: 0.68e-6, ..T }, Tri { cap: 10e-9, over: 330e3, under: 470e3, cathode: 22e3, bypass: 0.0, ..T }, Tri { cap: 22e-9, over: 220e3, under: 470e3, cathode: 1500.0, bypass: 1e-6, ..T }],
            gain_after: 0, tone_after: 3, stack: Stack { r: [250e3, 1e6, 25e3, 39e3], c: [560e-12, 22e-9, 22e-9] }, follower: true, power: Power { sag: 20.0, slow: 0.02, bump: 4.0, rise: 4.0, ..fixed }, gain: 0.7, treble: 0.6, mid: 0.45, bass: 0.5, master: 0.3,
        },
        _ => return None,
    })
}
/// Where the knobs, and the parts that change from one unit to another, were in the machines that were recorded: they are what made
/// each circuit sound closest to its recording.
// the volts of one are 3.14 by chance
#[allow(clippy::approx_constant)]
const FOUND: [(&str, &[(&str, f64)]); 5] = [
    ("round", &[("volts", 0.187), ("gain", 0.386), ("treble", 0.161), ("mid", 0.31), ("bass", 0.877), ("master", 0.0964), ("bias", 46.7), ("sag", 3.83), ("split", 5.95), ("bump", 0.838), ("rise", 7.04), ("cap1", 85.6), ("cap2", 127.0), ("bypass0", 194.0), ("bypass1", 16.0)]),
    ("chime", &[("volts", 3.14), ("gain", 0.459), ("treble", 0.402), ("mid", 0.487), ("bass", 0.0608), ("master", 0.958), ("bias", 25.5), ("sag", 120.0), ("split", 12.2), ("bump", 7.27), ("rise", 1.54), ("cap1", 3.92), ("bypass0", 14.0), ("bypass1", 3.5)]),
    ("rock", &[("volts", 0.437), ("gain", 0.88), ("treble", 0.2), ("mid", 0.87), ("bass", 0.162), ("master", 0.798), ("bias", 14.3), ("sag", 17.2), ("split", 14.4), ("bump", 0.511), ("rise", 2.09), ("cap1", 37.0), ("cap2", 13.0), ("bypass0", 1.01), ("cathode1", 72.0), ("over1", 894.0)]),
    ("lead", &[("volts", 3.68), ("gain", 0.135), ("treble", 0.0324), ("mid", 0.431), ("bass", 0.0242), ("master", 0.983), ("bias", 6.04), ("sag", 48.8), ("split", 46.0), ("bump", 3.32), ("rise", 2.62), ("cap1", 98.8), ("cap2", 18.4), ("bypass0", 3.76), ("bypass1", 2.95), ("cathode2", 272.0), ("over2", 992.0), ("jump1", 87.5)]),
    ("modern", &[("volts", 3.78), ("gain", 0.798), ("treble", 0.793), ("mid", 0.307), ("bass", 0.476), ("master", 0.424), ("bias", 23.6), ("sag", 33.7), ("split", 5.19), ("bump", 3.41), ("rise", 5.07), ("cap1", 11.4), ("cap2", 1.48), ("bypass0", 0.282), ("bypass1", 0.317), ("cathode2", 26.4), ("over2", 70.0), ("jump1", 1.21e+03)]),
];
/// The amplifier as it was found.
pub fn found(name: &str) -> Option<Diagram> {
    let mut d = diagram(name)?;
    FOUND.iter().filter(|x| x.0 == name).flat_map(|x| x.1).for_each(|(k, v)| assert!(d.set(k, *v)));
    Some(d)
}
/// A knob that has in the middle the place where it was.
fn knob(was: f64, k: f64) -> f64 {
    let k = k.clamp(0.0, 1.0) * 2.0;
    if k < 1.0 { was * k } else { was + (1.0 - was) * (k - 1.0) }
}
impl Diagram {
    /// Moves one thing by its name, for the program that compares them with the real ones.
    pub fn set(&mut self, name: &str, v: f64) -> bool {
        match name {
            "volts" => self.volts = v,
            "gain" => self.gain = v,
            "treble" => self.treble = v,
            "mid" => self.mid = v,
            "bass" => self.bass = v,
            "master" => self.master = v,
            "bias" => self.power.bias = -v,
            "sag" => self.power.sag = v,
            "slow" => self.power.slow = v,
            "split" => self.power.split = v,
            "bump" => self.power.bump = v,
            "rise" => self.power.rise = v,
            "load" => self.power.load = v,
            _ => {
                let Some((what, i)) = name.split_at_checked(name.len() - 1).and_then(|(a, b)| Some((a, b.parse::<usize>().ok()?))) else { return false };
                let Some(t) = self.tubes.get_mut(i) else { return false };
                match what {
                    "cap" => t.cap = v * 1e-9,
                    "over" => t.over = v * 1e3,
                    "under" => t.under = v * 1e3,
                    "jump" => t.jump = v * 1e-12,
                    "cathode" => t.cathode = v * 1e3,
                    "bypass" => t.bypass = v * 1e-6,
                    "plate" => t.plate = v * 1e3,
                    _ => return false,
                }
            }
        }
        true
    }
}

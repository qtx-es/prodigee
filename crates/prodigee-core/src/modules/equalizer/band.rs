//! What a band is made of: analog filters of one or two poles, in a row. From
//! them come its drawing, its digital filters and its curves of linear phase.

use crate::dsp::{Analog, Biquad};
use std::f64::consts::PI;

pub const BELL: usize = 0;
pub const LOW_SHELF: usize = 1;
pub const HIGH_SHELF: usize = 2;
pub const LOW_CUT: usize = 3;
pub const HIGH_CUT: usize = 4;
// 5 is the notch
pub const BAND_PASS: usize = 6;
pub const TILT: usize = 7;
pub const FLAT_TILT: usize = 8;
pub const ALL_PASS: usize = 9;

/// Poles of each slope. The last one is the wall.
const POLES: [usize; 9] = [1, 2, 3, 4, 6, 8, 12, 16, 32];
const WALL: usize = 8;
pub const MOST: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Complex(pub f64, pub f64);

impl Complex {
    pub const ONE: Complex = Complex(1.0, 0.0);

    pub fn times(self, o: Complex) -> Complex {
        Complex(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    pub fn plus(self, o: Complex) -> Complex {
        Complex(self.0 + o.0, self.1 + o.1)
    }
    pub fn scaled(self, k: f64) -> Complex {
        Complex(self.0 * k, self.1 * k)
    }
    pub fn size(self) -> f64 {
        self.0.hypot(self.1)
    }
    fn under(self) -> Complex {
        let n = self.0 * self.0 + self.1 * self.1;
        Complex(self.0 / n, -self.1 / n)
    }
    /// The one with its imaginary part over 0.
    fn root(self) -> Complex {
        let n = self.size();
        Complex(((n + self.0) / 2.0).max(0.0).sqrt().copysign(if self.1 < 0.0 { -1.0 } else { 1.0 }), ((n - self.0) / 2.0).max(0.0).sqrt())
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    Two,
    /// Of one pole.
    One,
    /// Only the phase.
    Turn,
    /// Of two poles, with a hole at this frequency.
    Hole(f64),
}

/// With `s` relative to its frequency: (b0 s² + b1 s + b2) / (s² + a s + 1), or
/// (b1 s + b2) / (s + 1).
#[derive(Clone, Copy, Default)]
pub struct Section {
    kind: Kind,
    freq: f64,
    b: [f64; 3],
    a: f64,
    /// It is one over all of that: a cut is a boost the other way around.
    inverse: bool,
    gain: f64,
}

impl Section {
    fn two(freq: f64, b: [f64; 3], a: f64) -> Self {
        Section { freq, b, a, gain: 1.0, ..Default::default() }
    }
    fn one(freq: f64, b1: f64, b2: f64) -> Self {
        Section { kind: Kind::One, freq, b: [0.0, b1, b2], gain: 1.0, ..Default::default() }
    }

    /// What it does to a frequency.
    pub fn at(&self, freq: f64) -> Complex {
        let w = freq / self.freq;
        let [b0, b1, b2] = self.b;
        let y = match self.kind {
            Kind::One => Complex(b2, b1 * w).times(Complex(1.0, w).under()),
            _ => Complex(b2 - b0 * w * w, b1 * w).times(Complex(1.0 - w * w, self.a * w).under()),
        };
        (if self.inverse { y.under() } else { y }).scaled(self.gain)
    }

    pub fn digital(&self, sr: f32) -> Biquad {
        let w = std::f64::consts::TAU * (self.freq / sr as f64).clamp(1e-5, 0.497);
        let filter = match self.kind {
            Kind::Two => Biquad::matched(self.freq, sr, Analog { b: self.b, a: self.a }),
            Kind::One => {
                // the same at both ends of the spectrum
                let a = -(-w).exp();
                let x = PI / w;
                let (low, high) = (self.b[2] * (1.0 + a), (self.b[1] * x).hypot(self.b[2]) / x.hypot(1.0) * (1.0 - a));
                Biquad::raw([(low + high) / 2.0, (low - high) / 2.0, 0.0], [a, 0.0])
            }
            Kind::Turn => {
                // the usual transform, so that the turn is where it has to be
                let t = (w / 2.0).tan();
                let d = 1.0 + self.a * t + t * t;
                let [a1, a2] = [2.0 * (t * t - 1.0) / d, (1.0 - self.a * t + t * t) / d];
                Biquad::raw([a2, a1, 1.0], [a1, a2])
            }
            Kind::Hole(at) => {
                let [a1, a2] = Biquad::matched(self.freq, sr, Analog { b: [0.0, 0.0, 1.0], a: self.a }).poles();
                let c = (std::f64::consts::TAU * (at / sr as f64).min(0.4999)).cos();
                // as loud as it has to be at the end where it is not
                let k = if c > 0.0 { (1.0 - a1 + a2) / (2.0 + 2.0 * c) * self.at(sr as f64 / 2.0).size() } else { (1.0 + a1 + a2) / (2.0 - 2.0 * c) * self.b[2] };
                Biquad::raw([k, -2.0 * c * k, k], [a1, a2])
            }
        };
        let filter = if self.inverse { filter.inverse(1.0) } else { filter };
        if self.gain == 1.0 { filter } else { filter.times(self.gain as f32) }
    }
}

#[derive(Clone, Copy)]
pub struct Sections {
    all: [Section; MOST],
    count: usize,
}

impl Sections {
    fn none() -> Self {
        Sections { all: [Section::default(); MOST], count: 0 }
    }
    fn push(&mut self, s: Section) {
        self.all[self.count] = s;
        self.count += 1;
    }
    pub fn iter(&self) -> impl Iterator<Item = &Section> {
        self.all[..self.count].iter()
    }
    pub fn at(&self, freq: f64) -> Complex {
        self.iter().fold(Complex::ONE, |y, s| y.times(s.at(freq)))
    }
}

/// The quality of each pair of poles of a filter that is flat, and whether one
/// is left alone.
fn flat(poles: usize) -> impl Iterator<Item = f64> {
    let first = if poles % 2 == 1 { 2.0 } else { 1.0 };
    (0..poles / 2).map(move |m| 0.5 / (PI * (2.0 * m as f64 + first) / (2 * poles) as f64).cos())
}

/// Over a flat low shelf that boosts `gain`: `f` changes each of its sections.
fn shelf(to: &mut Sections, poles: usize, freq: f64, q: f64, gain: f64, f: impl Fn(Section, f64) -> Section) {
    // how far the zeros are from the poles
    let far = gain.powf(1.0 / poles as f64);
    let freq = freq / far.sqrt();
    if poles % 2 == 1 {
        to.push(f(Section::one(freq, 1.0, far), far));
    }
    let pairs = poles / 2;
    for (i, flat) in flat(poles).enumerate() {
        let q = if i + 1 == pairs { flat * q } else { flat }.clamp(0.1, if pairs == 1 { 1.4 } else { 6.0 });
        to.push(f(Section::two(freq, [1.0, far / q, far * far], 1.0 / q), far * far));
    }
}

/// The two pairs that a complex pole, as wide as the band, becomes around it: the
/// one over the middle and the one below. For a real one, only its middle term.
fn around(pole: Complex) -> [Complex; 2] {
    let root = pole.times(pole).plus(Complex(-4.0, 0.0)).root();
    let mut both = [pole.plus(root).scaled(0.5), pole.plus(root.scaled(-1.0)).scaled(0.5)];
    if both[0].size() < both[1].size() {
        both.swap(0, 1);
    }
    both
}

/// `p` are the parameters of a band; its gain comes apart, because it moves.
pub fn sections(p: &[f32], gain: f32) -> Sections {
    let (kind, freq, q, slope) = (p[1] as usize, p[2] as f64, p[4] as f64, p[8] as usize);
    let mut to = Sections::none();
    if has_gain(p[1]) && gain.abs() < 0.02 {
        return to;
    }
    let boost = 10f64.powf(gain.abs() as f64 / 20.0);
    let up = gain > 0.0;
    let high = move |s: Section, all: f64| if up { Section { inverse: true, gain: all, ..s } } else { Section { gain: 1.0 / all, ..s } };
    match kind {
        LOW_CUT | HIGH_CUT => {
            let poles = POLES[slope];
            let b = if kind == LOW_CUT { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
            if poles % 2 == 1 {
                to.push(if kind == LOW_CUT { Section::one(freq, 1.0, 0.0) } else { Section::one(freq, 0.0, 1.0) });
            }
            for (i, flat) in flat(poles).enumerate() {
                // `q` moves the last one
                let q = if i + 1 == poles / 2 { flat * q / 0.8 } else { flat };
                to.push(Section::two(freq, b, 1.0 / q.clamp(0.1, 60.0)));
            }
        }
        LOW_SHELF => shelf(&mut to, POLES[slope].min(16), freq, q / 0.8, boost, |s, _| Section { inverse: !up, ..s }),
        HIGH_SHELF => shelf(&mut to, POLES[slope].min(16), freq, q / 0.8, boost, high),
        TILT => {
            shelf(&mut to, 2, freq, (q * 0.4).min(1.0) * std::f64::consts::SQRT_2, boost, high);
            to.all[0].gain *= if up { 1.0 / boost.sqrt() } else { boost.sqrt() };
        }
        FLAT_TILT => {
            // gentle steps in a row are a straight line of all the spectrum
            for i in 0..6 {
                shelf(&mut to, 1, 35.0 * 3.2f64.powi(i), 1.0, boost.powf(2.0 / 6.0), high);
            }
            let here = to.at(freq).size();
            to.all[0].gain /= here;
        }
        ALL_PASS => to.push(Section { kind: Kind::Turn, ..Section::two(freq, [1.0, -1.0 / q, 1.0], 1.0 / q) }),
        _ => {
            // from a flat low pass, folded around the frequency
            let order = (POLES[slope] / 2).clamp(1, 8);
            let far = if kind == BELL { boost.powf(0.5 / order as f64) } else { 1.0 };
            let wide = 1.0 / q;
            if order % 2 == 1 {
                let (pole, zero) = (wide / far, wide * far);
                to.push(match kind {
                    BELL => Section { inverse: !up, ..Section::two(freq, [1.0, zero, 1.0], pole) },
                    BAND_PASS => Section::two(freq, [0.0, wide, 0.0], wide),
                    _ => Section { kind: Kind::Hole(freq), ..Section::two(freq, [1.0, 0.0, 1.0], wide) },
                });
            }
            for flat in flat(order) {
                let cos = 0.5 / flat;
                let turn = Complex(-cos, (1.0 - cos * cos).sqrt());
                let (poles, zeros) = (around(turn.scaled(wide / far)), around(turn.scaled(wide * far)));
                for (p, z) in poles.into_iter().zip(zeros) {
                    let at = p.size();
                    let a = -2.0 * p.0 / at;
                    to.push(match kind {
                        BELL => Section { inverse: !up, ..Section::two(freq * at, [1.0, -2.0 * z.0 / at, (z.size() / at).powi(2)], a) },
                        BAND_PASS => Section::two(freq * at, [0.0, wide / at, 0.0], a),
                        _ => Section { kind: Kind::Hole(freq), ..Section::two(freq * at, [1.0, 0.0, 1.0 / (at * at)], a) },
                    });
                }
            }
        }
    }
    to
}

/// Its gain counts, and it can be dynamic.
pub fn has_gain(kind: f32) -> bool {
    matches!(kind as usize, BELL | LOW_SHELF | HIGH_SHELF | TILT | FLAT_TILT)
}

/// Its slope counts.
pub fn has_slope(kind: f32) -> bool {
    !matches!(kind as usize, TILT | FLAT_TILT | ALL_PASS)
}

/// What a filter without phase leaves of a frequency.
pub fn straight(p: &[f32], sections: &Sections, freq: f64) -> f64 {
    match p[1] as usize {
        LOW_CUT if p[8] as usize == WALL => (freq >= p[2] as f64) as u8 as f64,
        HIGH_CUT if p[8] as usize == WALL => (freq <= p[2] as f64) as u8 as f64,
        ALL_PASS => 1.0,
        _ => sections.at(freq).size(),
    }
}

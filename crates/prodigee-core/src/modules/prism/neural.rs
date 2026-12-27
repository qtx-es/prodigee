//! The network that plays instruments: for a point of the map, a pitch, a
//! velocity and a moment of the note, it says how strong is each harmonic and
//! how much noise there is in each band. `tools/neural/train.py` trains it.

use std::sync::LazyLock;

/// Instruments in each side of the map.
pub const MAP: [usize; 2] = [4, 3];
const POINT: usize = 8;
const INPUTS: usize = POINT + 9;
const SIZE: usize = 128;
pub const HARMONICS: usize = 48;
pub const BANDS: usize = 8;
const OUTPUTS: usize = HARMONICS + BANDS;
/// The last moment that it learned.
const END: f64 = 2.9;

/// By inputs, so that the compiler does several outputs at once.
struct Layer {
    weights: Vec<f64>,
    bias: Vec<f64>,
}

pub struct Model {
    map: Vec<f64>,
    layers: Vec<Layer>,
}

pub static MODEL: LazyLock<Model> = LazyLock::new(|| Model::new(include_bytes!("neural.bin")));

fn half(b: [u8; 2]) -> f64 {
    let bits = u16::from_le_bytes(b) as u32;
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let (power, part) = ((bits >> 10 & 31) as i32, (bits & 1023) as f64 / 1024.0);
    sign * if power == 0 { part * 2f64.powi(-14) } else { (1.0 + part) * 2f64.powi(power - 15) }
}

impl Layer {
    fn run(&self, x: &[f64], y: &mut [f64]) {
        y.copy_from_slice(&self.bias);
        for (x, weights) in x.iter().zip(self.weights.chunks_exact(y.len())) {
            for (y, w) in y.iter_mut().zip(weights) {
                *y += x * w;
            }
        }
    }
}

impl Model {
    fn new(data: &[u8]) -> Self {
        let mut numbers = data.as_chunks::<2>().0.iter().map(|b| half(*b));
        let mut take = |n: usize| -> Vec<f64> { numbers.by_ref().take(n).collect() };
        let map = take(MAP[0] * MAP[1] * POINT);
        let sizes = [(INPUTS, SIZE), (SIZE, SIZE), (SIZE, SIZE), (SIZE, OUTPUTS)];
        let layers = sizes.map(|(from, to)| {
            let rows = take(from * to);
            let bias = take(to);
            Layer { weights: (0..from * to).map(|i| rows[i % to * from + i / to]).collect(), bias }
        });
        assert!(layers[3].bias.len() == OUTPUTS && numbers.next().is_none(), "neural.bin does not fit the network");
        Model { map, layers: layers.into() }
    }

    /// `x` and `y` go from 0 to 1. Gives amplitudes where 1 is the loudest
    /// moment of the note: first the harmonics, then the bands.
    pub fn frame(&self, x: f64, y: f64, pitch: f64, vel: f64, seconds: f64) -> [f64; OUTPUTS] {
        let side = |v: f64, n: usize| {
            let at = v.clamp(0.0, 1.0) * (n - 1) as f64;
            let i = (at as usize).min(n - 2);
            (i, at - i as f64)
        };
        let ((i, a), (j, b)) = (side(x, MAP[0]), side(y, MAP[1]));
        let point = |i: usize, j: usize, k: usize| self.map[(j * MAP[0] + i) * POINT + k];
        let mut input = [0.0; INPUTS];
        for (k, z) in input[..POINT].iter_mut().enumerate() {
            let row = |j: usize| point(i, j, k) * (1.0 - a) + point(i + 1, j, k) * a;
            *z = row(j) * (1.0 - b) + row(j + 1) * b;
        }
        // what it learned goes from 33 to 96
        let p = (pitch.clamp(30.0, 98.0) - 60.0) / 24.0;
        let t = seconds.clamp(0.004, END);
        input[POINT..POINT + 4].copy_from_slice(&[p, p * p, vel, t / 3.0]);
        for (x, k) in input[POINT + 4..].iter_mut().zip([0.01, 0.04, 0.15, 0.6, 2.0]) {
            *x = (-t / k).exp();
        }
        let (mut now, mut next) = ([0.0; SIZE], [0.0; SIZE]);
        self.layers[0].run(&input, &mut now);
        for layer in &self.layers[1..3] {
            now.iter_mut().for_each(silu);
            layer.run(&now, &mut next);
            now = next;
        }
        now.iter_mut().for_each(silu);
        let mut out = [0.0; OUTPUTS];
        self.layers[3].run(&now, &mut out);
        // it speaks in units of 20 dB, and -4 is its silence
        out.map(|y| {
            let level = (1.0 + (y + 4.0).min(20.0).exp()).ln() - 4.0;
            if level < -3.7 { 0.0 } else { 10f64.powf(level.min(0.3)) }
        })
    }
}

fn silu(x: &mut f64) {
    *x /= 1.0 + (-*x).exp();
}

//! What a network needs: matrices, and how each one multiplies. The big ones are
//! kept as whole numbers of 8 bits with a scale for each row, which is a quarter of
//! the memory, and each is opened only while it is used.

use rayon::prelude::*;
use std::cell::RefCell;

/// Rows of numbers, one after another: here, moments of a song by what is known of each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rows {
    pub wide: usize,
    pub x: Vec<f32>,
}

impl Rows {
    pub fn new(rows: usize, wide: usize) -> Self {
        Rows { wide, x: vec![0.0; rows * wide] }
    }

    pub fn len(&self) -> usize {
        if self.wide == 0 { 0 } else { self.x.len() / self.wide }
    }

    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    pub fn row(&self, i: usize) -> &[f32] {
        &self.x[i * self.wide..(i + 1) * self.wide]
    }

    pub fn row_mut(&mut self, i: usize) -> &mut [f32] {
        &mut self.x[i * self.wide..(i + 1) * self.wide]
    }

    pub fn each(&mut self, f: impl Fn(&mut f32) + Sync) {
        self.x.par_chunks_mut(4096).for_each(|c| c.iter_mut().for_each(&f));
    }

    pub fn add(&mut self, other: &Rows) {
        self.x.par_chunks_mut(4096).zip(other.x.par_chunks(4096)).for_each(|(a, b)| a.iter_mut().zip(b).for_each(|(a, b)| *a += b));
    }
}

pub fn silu(x: &mut f32) {
    *x /= 1.0 + (-*x).exp();
}

/// The exact one, with the error function by Abramowitz and Stegun 7.1.26.
pub fn gelu(x: &mut f32) {
    let z = x.abs() * std::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let erf = 1.0 - (((((1.061_405_4 * t - 1.453_152_1) * t) + 1.421_413_8) * t - 0.284_496_72) * t + 0.254_829_6) * t * (-z * z).exp();
    *x *= 0.5 * (1.0 + erf.copysign(*x));
}

/// The weights of a layer: `out` rows of `into` numbers.
#[derive(Clone, Debug)]
pub enum Weights {
    Whole(Vec<f32>),
    /// Of 8 bits, and how much one is worth in each row.
    Small(Vec<i8>, Vec<f32>),
    /// The same, of 16 bits: for what makes the sound.
    Fine(Vec<i16>, Vec<f32>),
}

#[derive(Clone, Debug)]
pub struct Linear {
    pub into: usize,
    pub out: usize,
    pub weights: Weights,
    pub bias: Vec<f32>,
}

thread_local! {
    static OPEN: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

/// Rows of small numbers as they were, in a place that is used again.
fn widen<'a, T: Copy + Sync + Into<f32>>(open: &'a mut Vec<f32>, w: &[T], scales: &[f32], into: usize) -> &'a [f32] {
    open.resize(w.len(), 0.0);
    open.par_chunks_exact_mut(into).zip(w.par_chunks_exact(into)).zip(scales).for_each(|((o, w), s)| o.iter_mut().zip(w).for_each(|(o, w)| *o = (*w).into() * s));
    open
}

impl Linear {
    /// In 8 bits, each row with its own scale.
    pub fn small(into: usize, out: usize, w: &[f32], bias: Vec<f32>) -> Linear {
        let scales: Vec<f32> = w.chunks_exact(into).map(|r| (r.iter().fold(0f32, |m, x| m.max(x.abs())) / 127.0).max(1e-12)).collect();
        let x = w.chunks_exact(into).zip(&scales).flat_map(|(r, s)| r.iter().map(move |x| (x / s).round().clamp(-127.0, 127.0) as i8)).collect();
        Linear { into, out, weights: Weights::Small(x, scales), bias }
    }

    /// In 16 bits.
    pub fn fine(into: usize, out: usize, w: &[f32], bias: Vec<f32>) -> Linear {
        let scales: Vec<f32> = w.chunks_exact(into).map(|r| (r.iter().fold(0f32, |m, x| m.max(x.abs())) / 32767.0).max(1e-15)).collect();
        let x = w.chunks_exact(into).zip(&scales).flat_map(|(r, s)| r.iter().map(move |x| (x / s).round().clamp(-32767.0, 32767.0) as i16)).collect();
        Linear { into, out, weights: Weights::Fine(x, scales), bias }
    }

    pub fn go(&self, x: &Rows) -> Rows {
        assert_eq!(x.wide, self.into);
        let n = x.len();
        let mut y = Rows::new(n, self.out);
        OPEN.with_borrow_mut(|open| {
            let w: &[f32] = match &self.weights {
                Weights::Whole(w) => w,
                Weights::Small(w, scales) => widen(open, w, scales, self.into),
                Weights::Fine(w, scales) => widen(open, w, scales, self.into),
            };
            multiply(&mut y.x, &x.x, w, n, self.into, self.out, rayon::current_num_threads());
        });
        if !self.bias.is_empty() {
            y.x.par_chunks_exact_mut(self.out).for_each(|r| r.iter_mut().zip(&self.bias).for_each(|(y, b)| *y += b));
        }
        y
    }
}

/// `y = x · wᵗ`, where x has `n` rows of `k` and w has `m` rows of `k`.
fn multiply(y: &mut [f32], x: &[f32], w: &[f32], n: usize, k: usize, m: usize, threads: usize) {
    assert!(y.len() == n * m && x.len() == n * k && w.len() == m * k);
    let how = if threads > 1 { gemm::Parallelism::Rayon(threads) } else { gemm::Parallelism::None };
    // SAFETY: the sizes are those that were just looked at, and y is nobody else's
    unsafe {
        gemm::gemm(n, m, k, y.as_mut_ptr(), 1, m as isize, false, x.as_ptr(), 1, k as isize, w.as_ptr(), k as isize, 1, 0.0, 1.0, false, false, false, how);
    }
}

#[derive(Clone, Debug)]
pub struct Norm {
    pub gain: Vec<f32>,
    pub bias: Vec<f32>,
}

impl Norm {
    pub fn go(&self, x: &mut Rows) {
        let wide = x.wide;
        x.x.par_chunks_exact_mut(wide).for_each(|r| {
            let mean = r.iter().sum::<f32>() / wide as f32;
            let power = r.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / wide as f32;
            let k = 1.0 / (power + 1e-6).sqrt();
            r.iter_mut().zip(&self.gain).zip(&self.bias).for_each(|((x, g), b)| *x = (*x - mean) * k * g + b);
        });
    }
}

/// Each column on its own, with the three moments before and the three after.
#[derive(Clone, Debug)]
pub struct Around {
    pub w: Vec<f32>,
    pub bias: Vec<f32>,
}

impl Around {
    pub fn go(&self, x: &Rows) -> Rows {
        let (n, wide) = (x.len(), x.wide);
        let mut turned = vec![0f32; wide * 7];
        for c in 0..wide {
            for k in 0..7 {
                turned[k * wide + c] = self.w[c * 7 + k];
            }
        }
        let mut y = Rows::new(n, wide);
        y.x.par_chunks_exact_mut(wide).enumerate().for_each(|(i, y)| {
            y.copy_from_slice(&self.bias);
            for k in 0..7 {
                if let Some(at) = (i + k).checked_sub(3).filter(|at| *at < n) {
                    y.iter_mut().zip(x.row(at)).zip(&turned[k * wide..]).for_each(|((y, x), w)| *y += x * w);
                }
            }
        });
        y
    }
}

/// Attention of all the moments to all, with the angle of each place. `heads` share
/// the columns.
pub fn attend(q: &mut Rows, k: &mut Rows, v: &Rows, heads: usize, base: f32) -> Rows {
    let (n, wide) = (q.len(), q.wide);
    let d = wide / heads;
    let turn: Vec<f32> = (0..d / 2).map(|i| base.powf(-2.0 * i as f32 / d as f32)).collect();
    for rows in [&mut *q, &mut *k] {
        rows.x.par_chunks_exact_mut(wide).enumerate().for_each(|(at, r)| {
            for (i, t) in turn.iter().enumerate() {
                let (sin, cos) = (at as f32 * t).sin_cos();
                for h in 0..heads {
                    let (a, b) = (r[h * d + i], r[h * d + d / 2 + i]);
                    r[h * d + i] = a * cos - b * sin;
                    r[h * d + d / 2 + i] = b * cos + a * sin;
                }
            }
        });
    }
    let (q, k) = (&*q, &*k);
    let part = |rows: &Rows, h: usize| -> Vec<f32> { rows.x.chunks_exact(wide).flat_map(|r| r[h * d..(h + 1) * d].iter().copied()).collect() };
    let scale = 1.0 / (d as f32).sqrt();
    let done: Vec<Vec<f32>> = (0..heads).into_par_iter().map(|h| {
        let (q, k, v) = (part(q, h), part(k, h), part(v, h));
        let mut out = vec![0f32; n * d];
        // some moments at a time, so that it fits near
        const SOME: usize = 64;
        let mut far = vec![0f32; SOME * n];
        for (out, q) in out.chunks_mut(SOME * d).zip(q.chunks(SOME * d)) {
            let m = q.len() / d;
            let far = &mut far[..m * n];
            multiply(far, q, &k, m, d, n, 1);
            for r in far.chunks_exact_mut(n) {
                let most = r.iter().fold(f32::MIN, |m, x| m.max(*x)) * scale;
                let mut sum = 0.0;
                for x in r.iter_mut() {
                    *x = (*x * scale - most).exp();
                    sum += *x;
                }
                let k = 1.0 / sum;
                r.iter_mut().for_each(|x| *x *= k);
            }
            // SAFETY: m rows of n by n rows of d give m rows of d
            unsafe {
                gemm::gemm(m, d, n, out.as_mut_ptr(), 1, d as isize, false, far.as_ptr(), 1, n as isize, v.as_ptr(), 1, d as isize, 0.0, 1.0, false, false, false, gemm::Parallelism::None);
            }
        }
        out
    }).collect();
    let mut y = Rows::new(n, wide);
    y.x.par_chunks_exact_mut(wide).enumerate().for_each(|(i, r)| done.iter().enumerate().for_each(|(h, o)| r[h * d..(h + 1) * d].copy_from_slice(&o[i * d..(i + 1) * d])));
    y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_multiplies() {
        let w = [1.0, 2.0, 3.0, -1.0, 0.5, 0.25];
        let x = Rows { wide: 3, x: vec![1.0, 0.0, 2.0, 0.0, 1.0, 1.0] };
        let whole = Linear { into: 3, out: 2, weights: Weights::Whole(w.to_vec()), bias: vec![0.0, 1.0] };
        assert_eq!(whole.go(&x), Rows { wide: 2, x: vec![7.0, 0.5, 5.0, 1.75] });
        let small = Linear::small(3, 2, &w, vec![0.0, 1.0]).go(&x);
        assert!(small.x.iter().zip([7.0, 0.5, 5.0, 1.75]).all(|(a, b): (&f32, f32)| (a - b).abs() < 0.05), "{small:?}");
    }

    #[test]
    fn the_curves_are_right() {
        for (x, y) in [(0.0, 0.0), (1.0, 0.841_345), (-1.0, -0.158_655), (3.0, 2.995_95)] {
            let mut z = x;
            gelu(&mut z);
            assert!((z - y).abs() < 1e-4, "{x} {z}");
        }
    }
}

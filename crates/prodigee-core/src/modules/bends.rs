//! Curves to dirty a sound, with their integrals, that take away the aliasing.
//! All go through zero with a slope near 1, but those that turn it over.

use std::f64::consts::{FRAC_PI_2, LN_2};

/// Those of `heat` first, that songs already have.
pub const BENDS: &[&str] = &["warm", "tube", "clip", "diode", "fold", "fuzz", "rubber", "arc", "corners", "dead zone", "one side", "both sides up", "stairs", "torn", "wrapped", "cubic", "logarithm", "lopsided"];

fn ln_cosh(x: f64) -> f64 {
    x.abs() + (-2.0 * x.abs()).exp().ln_1p() - LN_2
}

const DEAD: f64 = 0.12;
const STAIR: f64 = 0.25;

pub fn curve(style: usize, z: f64) -> f64 {
    let a = z.abs();
    match style {
        0 => z.tanh(),
        // the grid conducts before the plate closes
        1 => if z > 0.0 { 1.0 - (-z).exp() } else { 1.4 * (z / 1.4).tanh() },
        2 => z.clamp(-1.0, 1.0),
        3 => z / (1.0 + z * z).sqrt(),
        4 => z.sin(),
        5 => if z > 0.0 { z.tanh() } else { 0.45 * (z / 0.45).tanh() },
        6 => z / (1.0 + a),
        7 => (z * FRAC_PI_2).atan() / FRAC_PI_2,
        8 => {
            let u = (z + 1.0).rem_euclid(4.0) - 1.0;
            if u < 1.0 { u } else { 2.0 - u }
        }
        9 => (a - DEAD).max(0.0).tanh().copysign(z),
        10 => if z > 0.0 { z.tanh() } else { 0.1 * z.tanh() },
        11 => a.tanh(),
        12 => ((a / STAIR).round().min(4.0) * STAIR).copysign(z),
        13 => z.tanh() + 0.3 * (3.0 * z).sin() * (-0.02 * z * z).exp(),
        14 => z - 2.0 * (z / 2.0).round(),
        15 => if a < 1.0 { z - z * z * z / 3.0 } else { (2.0f64 / 3.0).copysign(z) },
        16 => a.ln_1p().copysign(z),
        _ => if z > 0.0 { z / (1.0 + z) } else { z.max(-1.0) },
    }
}

pub fn integral(style: usize, z: f64) -> f64 {
    let bent = |z: f64, k: f64| k * k * ln_cosh(z / k);
    let hard = |a: f64| if a < 1.0 { 0.5 * a * a } else { a - 0.5 };
    let a = z.abs();
    match style {
        0 => ln_cosh(z),
        1 => if z > 0.0 { z + (-z).exp() - 1.0 } else { bent(z, 1.4) },
        2 => hard(a),
        3 => (1.0 + z * z).sqrt(),
        4 => -z.cos(),
        5 => if z > 0.0 { ln_cosh(z) } else { bent(z, 0.45) },
        6 => a - a.ln_1p(),
        7 => {
            let w = z * FRAC_PI_2;
            (w * w.atan() - 0.5 * (w * w).ln_1p()) / (FRAC_PI_2 * FRAC_PI_2)
        }
        8 => {
            let u = (z + 1.0).rem_euclid(4.0) - 1.0;
            if u < 1.0 { 0.5 * u * u } else { 2.0 * u - 0.5 * u * u - 1.0 }
        }
        9 => ln_cosh((a - DEAD).max(0.0)),
        10 => if z > 0.0 { ln_cosh(z) } else { 0.1 * ln_cosh(z) },
        11 => ln_cosh(z).copysign(z),
        12 => {
            let n = (a / STAIR).round().min(4.0);
            STAIR * n * a - 0.5 * (STAIR * n).powi(2)
        }
        // its ripple has no simple integral: `Smooth` is not used for it
        13 => 0.0,
        14 => 0.5 * (z - 2.0 * (z / 2.0).round()).powi(2),
        15 => if a < 1.0 { 0.5 * z * z - z.powi(4) / 12.0 } else { 2.0 / 3.0 * a - 0.25 },
        16 => (1.0 + a) * a.ln_1p() - a,
        _ => if z > 0.0 { z - z.ln_1p() } else { hard(a) },
    }
}

/// The mean of the curve between the last sample and this one.
pub fn tick(smooth: &mut crate::dsp::Smooth, style: usize, z: f64) -> f64 {
    if style == 13 { curve(13, z) } else { smooth.tick(z, |z| curve(style, z), |z| integral(style, z)) }
}

/// How loud a usual sound, of -17 dB, comes out of a curve.
pub fn heard(style: usize, bias: f64, drive: f64) -> f64 {
    const N: usize = 24;
    let y: [f64; N] = std::array::from_fn(|i| curve(style, bias + 0.14 * drive * ((i as f64 + 0.5) / N as f64 * std::f64::consts::TAU).sin()));
    let mean = y.iter().sum::<f64>() / N as f64;
    (y.iter().map(|y| (y - mean).powi(2)).sum::<f64>() / N as f64 * 2.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_integral_is_that_of_its_curve() {
        for (style, name) in BENDS.iter().enumerate().filter(|(i, _)| *i != 13) {
            for i in -400..400 {
                let (z, h) = (i as f64 * 0.017 + 0.0031, 1e-4);
                let slope = (integral(style, z + h) - integral(style, z - h)) / (2.0 * h);
                // where the curve jumps there is no slope to look at
                let jumps = (curve(style, z + h) - curve(style, z - h)).abs() > 0.01;
                assert!(jumps || (slope - curve(style, z)).abs() < 2e-3, "{name} at {z}: {slope} and not {}", curve(style, z));
            }
        }
    }
}

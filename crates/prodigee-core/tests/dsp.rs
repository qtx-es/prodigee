use prodigee_core::dsp::*;
use prodigee_core::engine::BLOCK;
use std::f32::consts::TAU;

const SR: f32 = 48000.0;

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// The filters follow the analog curves up to 20 kHz.
#[test]
fn filters_match_the_analog_ones() {
    let power = |b: [f64; 3], a: [f64; 3], w: f64| {
        let part = |[a, b, c]: [f64; 3]| (c - a * w * w).powi(2) + (b * w).powi(2);
        part(b) / part(a)
    };
    let mut worst = (0f32, String::new());
    for freq in [30.0, 200.0, 1000.0, 5000.0, 10000.0, 14000.0] {
        for q in [0.5f64, 0.707, 1.4, 6.0] {
            for gain in [-12.0f64, 9.0] {
                let a = 10f64.powf(gain / 40.0);
                let (f, k, g) = (freq as f32, q as f32, gain as f32);
                // the usual analog prototypes, with 1 as their frequency
                let all = [
                    ("peak", Biquad::peak(f, k, g, SR), [1.0, a / q, 1.0], [1.0, 1.0 / (a * q), 1.0]),
                    ("low pass", Biquad::lowpass(f, k, SR), [0.0, 0.0, 1.0], [1.0, 1.0 / q, 1.0]),
                    ("high pass", Biquad::highpass(f, k, SR), [1.0, 0.0, 0.0], [1.0, 1.0 / q, 1.0]),
                    ("low shelf", Biquad::shelf_q(1.0, f, k, g, SR), [a, a * a.sqrt() / q, a * a], [a, a.sqrt() / q, 1.0]),
                    ("high shelf", Biquad::shelf_q(-1.0, f, k, g, SR), [a * a, a * a.sqrt() / q, a], [1.0, a.sqrt() / q, a]),
                ];
                for (name, filter, up, down) in all {
                    if q > 1.4 && name.ends_with("shelf") {
                        continue;
                    }
                    for i in 1..200 {
                        let at = 20.0 * 1000f64.powf(i as f64 / 200.0);
                        let want = 10.0 * power(up, down, at / freq).max(1e-6).log10() as f32;
                        let have = db(filter.gain(at as f32, SR));
                        let off = (want - have).abs();
                        if want > -40.0 && off > worst.0 {
                            worst = (off, format!("{name} {freq} Hz, Q {q}, {gain} dB: at {at:.0} Hz {have} and not {want}"));
                        }
                    }
                }
            }
        }
    }
    assert!(worst.0 < 1.2, "{worst:?}");
}

fn quad(freq: f32, curve: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut quad = Quad::default();
    let mut all = Vec::new();
    for b in 0..200 {
        let x: [f32; BLOCK] = std::array::from_fn(|i| 0.5 * ((TAU as f64 * freq as f64 / SR as f64 * (b * BLOCK + i) as f64) as f32).sin());
        let mut fine = quad.up(&x, &x);
        fine[0].iter_mut().for_each(|x| *x = curve(*x));
        all.extend(quad.down(&fine)[0]);
    }
    all
}

#[test]
fn oversampling_is_transparent_and_exactly_late() {
    for freq in [50.0, 1000.0, 12000.0, 18500.0] {
        let y = quad(freq, |x| x);
        let worst = (1000..12000).map(|i| (y[i] - 0.5 * ((TAU as f64 * freq as f64 / SR as f64 * (i - Quad::LATE) as f64) as f32).sin()).abs()).fold(0f32, f32::max);
        assert!(db(worst) < -70.0, "{freq}: {}", db(worst));
    }
}

#[test]
fn a_hard_curve_does_not_alias() {
    // of the harmonics of 6750 Hz, over 24 kHz: the fifth would fall at 14250
    let y = quad(6750.0, |x| (x * 4.0).tanh());
    let level = |freq: f32| {
        let (mut a, mut b) = (0f64, 0f64);
        for (i, x) in y[2000..2000 + 9600].iter().enumerate() {
            let w = 0.5 - 0.5 * (TAU as f64 * i as f64 / 9600.0).cos();
            let t = TAU as f64 * freq as f64 / SR as f64 * i as f64;
            a += *x as f64 * w * t.cos();
            b += *x as f64 * w * t.sin();
        }
        db(((a * a + b * b).sqrt() * 4.0 / 9600.0) as f32)
    };
    assert!(level(6750.0) > -1.0 && level(20250.0) > -16.0, "{} {}", level(6750.0), level(20250.0));
    for at in [14250.0, 750.0, 12750.0] {
        assert!(level(at) < -75.0, "{at}: {}", level(at));
    }
}

/// The loudness of a second of sound at a time is the one that is measured whole.
#[test]
fn loudness_follows_the_standard() {
    use prodigee_core::dsp::Loudness;
    // EBU Tech 3341: a sine of 1 kHz at -23 dBFS in both sides is -23 LUFS, and
    // what is much softer does not count
    let mut meter = Loudness::new(SR);
    for i in 0..(20.0 * SR) as usize {
        let level = if i < (10.0 * SR) as usize { -23.0 } else { -45.0 };
        let x = 10f32.powf(level / 20.0) * ((TAU as f64 * 1000.0 * i as f64 / SR as f64) as f32).sin();
        meter.tick([x, x], SR);
        if i == (9.0 * SR) as usize {
            assert!((meter.momentary + 23.0).abs() < 0.2 && (meter.short + 23.0).abs() < 0.2, "{} {}", meter.momentary, meter.short);
        }
    }
    assert!((meter.whole + 23.0).abs() < 0.3, "{}", meter.whole);
}

//! Files of sound: those of others, and the FLAC that is written here.

use prodigee_core::{flac, sounds};

/// How much of a frequency there is.
fn level(x: &[f32], sr: f32, freq: f32) -> f32 {
    let (mut a, mut b) = (0.0, 0.0);
    for (i, x) in x.iter().enumerate() {
        let (s, c) = (i as f32 * freq / sr * std::f32::consts::TAU).sin_cos();
        (a, b) = (a + x * s, b + x * c);
    }
    2.0 * a.hypot(b) / x.len() as f32
}

#[test]
fn files_of_others_are_opened() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sounds");
    let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    assert_eq!(names.len(), 8);
    for path in names {
        let data = std::fs::read(&path).unwrap();
        let take = sounds::read(&data).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        // half a second, and what each one puts around it
        assert!(take.sr == 44100.0 && (21_000..26_000).contains(&take.left.len()), "{}: {} at {}", path.display(), take.left.len(), take.sr);
        let middle = 6000..16000;
        for (x, freq, loud, other) in [(&take.left, 440.0, 0.5, 660.0), (&take.right, 660.0, 0.25, 440.0)] {
            let x = &x[middle.clone()];
            assert!((level(x, 44100.0, freq) / loud - 1.0).abs() < 0.07, "{}: {freq} at {}", path.display(), level(x, 44100.0, freq));
            assert!(level(x, 44100.0, other) < 0.03, "{}: the sides are mixed", path.display());
        }
        // half of a file is an error or half of a sound, and never a crash
        for k in 1..40 {
            let _ = sounds::read(&data[..data.len() * k / 40]);
            let mut broken = data.clone();
            (0..20).for_each(|i| broken[(k * 7919 + i * i * 104_729) % data.len()] ^= 0x55);
            let _ = sounds::read(&broken);
        }
    }
    assert!(sounds::read(b"not a sound at all").is_err() && sounds::read(&[]).is_err());
}

#[test]
fn flac_keeps_every_sample() {
    let mut seed = 1u32;
    let mut noise = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f64 / 8388608.0 - 1.0
    };
    let tone = |i: usize, f: f64| (i as f64 * f).sin() * 0.7;
    let sounds: Vec<(&str, usize, Vec<f64>, Vec<f64>)> = vec![
        ("tone", 4096 * 3 + 77, (0..12365).map(|i| tone(i, 0.05)).collect(), (0..12365).map(|i| tone(i, 0.031)).collect()),
        ("noise", 9000, (0..9000).map(|_| noise()).collect(), (0..9000).map(|_| 1.0).collect()),
        ("silence", 5000, vec![0.0; 5000], vec![0.0; 5000]),
        ("over the top", 4096, (0..4096).map(|i| tone(i, 0.2) * 3.0).collect(), (0..4096).map(|i| -tone(i, 0.2) * 3.0).collect()),
        ("one", 1, vec![0.5], vec![-0.5]),
        // more frames than fit in one byte
        ("long", 700_001, (0..700_001).map(|i| tone(i, 0.01)).collect(), (0..700_001).map(|i| tone(i, 0.01) * 0.5).collect()),
    ];
    for (name, n, l, r) in sounds {
        for deep in [false, true] {
            let data = flac::write(48000, &l, &r, deep);
            let take = sounds::read(&data).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((take.sr, take.left.len()), (48000.0, n), "{name}");
            // a step and the noise that hides it
            let step = if deep { 1.0 / 8_388_608.0 } else { 1.0 / 32768.0 };
            for (a, b) in l.iter().zip(&take.left).chain(r.iter().zip(&take.right)) {
                assert!((a.clamp(-1.0, 1.0) - *b as f64).abs() < step * 2.6, "{name}: {a} {b}");
            }
            if name == "long" {
                assert!(data.len() < n * if deep { 6 } else { 4 } * 7 / 10, "{name}: {} of {}", data.len(), n * 4);
            }
        }
    }
}

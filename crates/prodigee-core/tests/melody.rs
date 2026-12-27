//! The notes of what was recorded, and the sound with them moved.

use prodigee_core::melody::{Melody, Piece, Shape};
use prodigee_core::take::Take;

const SR: f32 = 48000.0;

/// Something like a voice: many harmonics through two resonances. Each note is
/// where it starts and ends, its pitch, and how wide is its vibrato.
fn voice(notes: &[(f32, f32, f32, f32)], long: f32) -> Take {
    let n = (long * SR) as usize;
    let mut x = vec![0f32; n];
    let mut phase = 0f64;
    for (i, x) in x.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let Some(&(from, to, pitch, wide)) = notes.iter().find(|n| n.0 <= t && t < n.1) else { continue };
        let p = pitch + wide * (t * 5.5 * std::f32::consts::TAU).sin();
        let f = 440.0 * ((p as f64 - 69.0) / 12.0).exp2();
        phase += f / SR as f64;
        let level = ((t - from) / 0.02).min((to - t) / 0.03).clamp(0.0, 1.0);
        let mut y = 0.0;
        for h in 1..=(9000.0 / f) as usize {
            let g = |c: f64, w: f64| (-((h as f64 * f - c) / w).powi(2)).exp();
            y += (g(700.0, 180.0) + 0.5 * g(1900.0, 250.0) + 0.02) * (phase * h as f64 * std::f64::consts::TAU).sin();
        }
        *x = y as f32 * level * 0.2;
    }
    Take::new(SR, x.clone(), x)
}

fn hits(at: &[f32], long: f32) -> Take {
    let x: Vec<f32> = (0..(long * SR) as usize).map(|i| {
        let t = i as f32 / SR;
        at.iter().filter(|a| t >= **a).map(|a| (-(t - a) / 0.04).exp() * ((t - a) * 1800.0 * std::f32::consts::TAU).sin()).sum::<f32>() * 0.5
    }).collect();
    Take::new(SR, x.clone(), x)
}

/// The center of what there is over 400 Hz: where the resonances are.
fn color(t: &Take, from: f32, to: f32) -> f32 {
    let x = &t.left[(from * SR) as usize..(to * SR) as usize];
    let (mut sum, mut power) = (0.0, 0.0);
    for k in 0..60 {
        let f = 400.0 + k as f32 * 20.0;
        // wide enough to not see each harmonic
        for j in 0..4 {
            let (mut a, mut b) = (0.0, 0.0);
            for (i, x) in x.iter().enumerate() {
                let (s, c) = (i as f32 * (f + j as f32 * 5.0) / SR * std::f32::consts::TAU).sin_cos();
                (a, b) = (a + x * s, b + x * c);
            }
            (sum, power) = (sum + (a * a + b * b) * f, power + a * a + b * b);
        }
    }
    sum / power
}

fn loud(t: &Take, from: f32, to: f32) -> f32 {
    let x = &t.left[(from * SR) as usize..(to * SR) as usize];
    (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt()
}

const SONG: [(f32, f32, f32, f32); 5] = [(0.2, 0.7, 57.0, 0.0), (0.7, 1.2, 59.0, 0.4), (1.3, 1.45, 60.0, 0.0), (1.45, 1.6, 59.0, 0.0), (1.8, 2.5, 69.3, 0.8)];

#[test]
fn the_notes_of_a_voice_are_found() {
    let m = Melody::of(&voice(&SONG, 3.0));
    assert!(m.sung);
    let found: Vec<_> = m.notes.iter().map(|n| (n.from, n.to, n.pitch.unwrap())).collect();
    assert_eq!(found.len(), SONG.len(), "{found:?}");
    for (f, n) in found.iter().zip(SONG) {
        assert!((f.0 - n.0).abs() < 0.04 && (f.1 - n.1).abs() < 0.04 && (f.2 - n.2).abs() < 0.2, "{f:?} and not {n:?}");
    }
    // low and high ones too
    for pitch in [40.0, 48.0, 76.0, 84.0] {
        let m = Melody::of(&voice(&[(0.1, 0.9, pitch, 0.0)], 1.0));
        assert!(m.notes.len() == 1 && (m.notes[0].pitch.unwrap() - pitch).abs() < 0.05, "{pitch}: {:?}", m.notes);
    }
    let m = Melody::of(&hits(&[0.1, 0.35, 0.6, 1.1], 1.5));
    assert!(!m.sung);
    assert_eq!(m.hits.len(), 5, "{:?}", m.hits);
    assert!(Melody::of(&Take::new(SR, vec![0.0; 20000], vec![0.0; 20000])).notes.is_empty());
    assert!(Melody::of(&Take::new(SR, vec![], vec![])).notes.is_empty());
}

#[test]
fn a_note_is_sung_in_another_place() {
    let take = voice(&SONG, 3.0);
    let m = Melody::of(&take);
    let all = m.pieces(None, false);
    for by in [-5.0, -1.0, 0.35, 2.0, 7.0] {
        let mut pieces = all.clone();
        pieces[1].pitch = by;
        let new = take.shaped(&m, &Shape { take: "x".into(), hits: false, pieces });
        assert_eq!(new.left.len(), take.left.len());
        let heard = Melody::of(&new);
        let is = heard.pitch_in(0.8, 1.1).unwrap();
        assert!((is - 59.0 - by).abs() < 0.12, "{by}: {is}");
        // the others did not move, and are the very same samples
        for (a, b) in [(0.0, 0.6), (1.35, 3.0)] {
            let part = |t: &Take| t.left[(a * SR) as usize..(b * SR) as usize].to_vec();
            assert!(part(&new) == part(&take), "{by}: what is from {a} to {b} changed");
        }
        // it is the same person
        let (was, now) = (color(&take, 0.75, 1.15), color(&new, 0.75, 1.15));
        assert!((now / was - 1.0).abs() < 0.12, "{by}: the timbre went from {was} to {now}");
        let gain = 20.0 * (loud(&new, 0.8, 1.1) / loud(&take, 0.8, 1.1)).log10();
        assert!(gain.abs() < 3.0, "{by}: {gain} dB");
    }
}

#[test]
fn a_voice_is_straightened() {
    let take = voice(&SONG, 3.0);
    let m = Melody::of(&take);
    let wander = |m: &Melody| {
        let p: Vec<f32> = m.pitch[190..240].iter().copied().filter(|p| *p > 0.0).collect();
        p.iter().fold(0f32, |a, b| a.max(*b)) - p.iter().fold(200f32, |a, b| a.min(*b))
    };
    let mut pieces = m.pieces(None, false);
    pieces[4].flat = 1.0;
    pieces[4].pitch = -0.3;
    let new = Melody::of(&take.shaped(&m, &Shape { take: "x".into(), hits: false, pieces }));
    assert!(wander(&m) > 1.2 && wander(&new) < 0.3, "{} and {}", wander(&m), wander(&new));
    assert!((new.pitch_in(1.9, 2.4).unwrap() - 69.0).abs() < 0.1);
}

#[test]
fn notes_and_hits_move_in_time() {
    let take = voice(&SONG, 3.0);
    let m = Melody::of(&take);
    let mut pieces = m.pieces(None, false);
    (pieces[4].start, pieces[4].end) = (2.0, 2.8);
    let new = Melody::of(&take.shaped(&m, &Shape { take: "x".into(), hits: false, pieces }));
    let last = new.notes.last().unwrap();
    assert!((last.from - 2.0).abs() < 0.04 && (last.to - 2.8).abs() < 0.05 && (last.pitch.unwrap() - 69.3).abs() < 0.2, "{last:?}");

    let at = [0.1, 0.35, 0.62, 1.1];
    let take = hits(&at, 1.5);
    let m = Melody::of(&take);
    let mut pieces = m.pieces(None, true);
    // the third one to its place, and the one before ends there
    (pieces[2].end, pieces[3].start) = (0.6, 0.6);
    let (from, to) = (pieces[3].from, pieces[3].to);
    let new = take.shaped(&m, &Shape { take: "x".into(), hits: true, pieces });
    assert!((from - 0.62).abs() < 0.01 && (to - 1.1).abs() < 0.01, "{from} {to}");
    let heard = Melody::of(&new);
    let found: Vec<f32> = heard.hits.iter().map(|h| h.from).collect();
    assert!(found.len() == 5 && (found[3] - 0.6).abs() < 0.008 && (found[4] - 1.1).abs() < 0.005, "{found:?}");
    let same = (0.3 * SR) as usize;
    assert!(new.left[..same] == take.left[..same]);
    // as sharp as it was
    let peak = |t: &Take, a: f32| t.left[(a * SR) as usize..((a + 0.01) * SR) as usize].iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(peak(&new, 0.6) > 0.7 * peak(&take, 0.62), "{} and {}", peak(&new, 0.6), peak(&take, 0.62));
}

/// Whatever is asked for, it is a sound as long as the first.
#[test]
fn no_shape_breaks_it() {
    let take = voice(&SONG, 3.0);
    let m = Melody::of(&take);
    let mut seed = 7u32;
    let mut dice = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 16777216.0
    };
    for n in 0..60 {
        let pieces = (0..(dice() * 12.0) as usize).map(|_| {
            let (from, start) = (dice() * 3.2 - 0.1, dice() * 3.2 - 0.1);
            Piece { from, to: from + dice() * 0.6 - 0.05, start, end: start + dice() - 0.1, pitch: dice() * 60.0 - 30.0, flat: dice() * 1.5 }
        }).collect();
        let mut shape = Shape { take: "x".into(), hits: n % 3 == 0, pieces };
        let new = take.shaped(&m, &shape);
        assert_eq!(new.left.len(), take.left.len());
        assert!(new.left.iter().chain(&new.right).all(|x| x.is_finite() && x.abs() < 3.0), "{shape:?}");
        shape.tidy(3.0);
        let once = shape.clone();
        shape.tidy(3.0);
        assert!(shape == once, "it is tidy only the second time");
    }
}

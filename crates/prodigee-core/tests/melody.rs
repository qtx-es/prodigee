//! The notes of what was recorded, and the sound with them moved.

use prodigee_core::melody::{Kind, Melody, Piece, Shape};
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
    let all = m.pieces(None, Kind::Voice);
    for by in [-5.0, -1.0, 0.35, 2.0, 7.0] {
        let mut pieces = all.clone();
        pieces[1].pitch = by;
        let new = take.shaped(&m, &Shape::new("x".into(), Kind::Voice, pieces));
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
    let mut pieces = m.pieces(None, Kind::Voice);
    pieces[4].flat = 1.0;
    pieces[4].pitch = -0.3;
    let new = Melody::of(&take.shaped(&m, &Shape::new("x".into(), Kind::Voice, pieces)));
    assert!(wander(&m) > 1.2 && wander(&new) < 0.3, "{} and {}", wander(&m), wander(&new));
    assert!((new.pitch_in(1.9, 2.4).unwrap() - 69.0).abs() < 0.1);
}

#[test]
fn notes_and_hits_move_in_time() {
    let take = voice(&SONG, 3.0);
    let m = Melody::of(&take);
    let mut pieces = m.pieces(None, Kind::Voice);
    (pieces[4].start, pieces[4].end) = (2.0, 2.8);
    let new = Melody::of(&take.shaped(&m, &Shape::new("x".into(), Kind::Voice, pieces)));
    let last = new.notes.last().unwrap();
    assert!((last.from - 2.0).abs() < 0.04 && (last.to - 2.8).abs() < 0.05 && (last.pitch.unwrap() - 69.3).abs() < 0.2, "{last:?}");

    let at = [0.1, 0.35, 0.62, 1.1];
    let take = hits(&at, 1.5);
    let m = Melody::of(&take);
    let mut pieces = m.pieces(None, Kind::Hits);
    // the third one to its place, and the one before ends there
    (pieces[2].end, pieces[3].start) = (0.6, 0.6);
    let (from, to) = (pieces[3].from, pieces[3].to);
    let new = take.shaped(&m, &Shape::new("x".into(), Kind::Hits, pieces));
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
            Piece { from, to: from + dice() * 0.6 - 0.05, start, end: start + dice() - 0.1, pitch: dice() * 60.0 - 30.0, flat: dice() * 1.5, drift: dice(), vibrato: dice() * 5.0 - 2.0, formant: dice() * 30.0 - 15.0, gain: dice() * 70.0 - 65.0, key: dice() * 100.0 }
        }).collect();
        let mut shape = Shape::new("x".into(), [Kind::Hits, Kind::Voice, Kind::Several][n % 3], pieces);
        let new = take.shaped(&m, &shape);
        assert_eq!(new.left.len(), take.left.len());
        assert!(new.left.iter().chain(&new.right).all(|x| x.is_finite() && x.abs() < 3.0), "{shape:?}");
        shape.tidy(3.0);
        let once = shape.clone();
        shape.tidy(3.0);
        assert!(shape == once, "it is tidy only the second time");
    }
}

/// Notes of a made instrument, some at once: start, end and key.
fn chords(notes: &[(f32, f32, f32)], long: f32) -> Take {
    let n = (long * SR) as usize;
    let mut x = vec![0f32; n];
    for (from, to, key) in notes {
        let f = 440.0 * ((key - 69.0) / 12.0).exp2();
        for i in (from * SR) as usize..n.min(((to + 0.1) * SR) as usize) {
            let t = i as f32 / SR - from;
            let level = (t / 0.004).min(1.0) * (-t * 1.2).exp() * (1.0 - ((t - (to - from)) / 0.1).clamp(0.0, 1.0));
            let sum: f32 = (1..=12).filter(|h| *h as f32 * f < 9000.0).map(|h| (std::f32::consts::TAU * f * h as f32 * t + h as f32 * 0.7).sin() * (-t * h as f32 * 0.5).exp() / (h as f32).powf(1.2)).sum();
            x[i] += 0.12 * level * sum;
        }
    }
    Take::new(SR, x.clone(), x)
}

/// How strong a tone is in a part of a sound.
fn tone(t: &Take, key: f32, from: f32, to: f32) -> f32 {
    let w = std::f32::consts::TAU * 440.0 * ((key - 69.0) / 12.0).exp2() / SR;
    let part = &t.left[(from * SR) as usize..(to * SR) as usize];
    let n = part.len() as f32;
    let (c, s) = part.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, x)| {
        let hann = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos();
        (c + x * hann * (w * i as f32).cos(), s + x * hann * (w * i as f32).sin())
    });
    20.0 * (c.hypot(s) * 4.0 / n).max(1e-7).log10()
}

const BOTH: [(f32, f32, f32); 11] = [
    (0.1, 1.0, 48.0), (0.1, 1.0, 60.0), (0.1, 1.0, 64.0), (0.1, 1.0, 67.0), (1.1, 2.0, 45.0), (1.1, 2.0, 60.0), (1.1, 2.0, 64.0), (1.1, 1.5, 69.0), (1.55, 2.0, 72.0), (2.1, 2.9, 53.0),
    (2.1, 2.9, 69.0),
];

#[test]
fn several_notes_at_once_are_found() {
    let m = Melody::of(&chords(&BOTH, 3.2));
    let found: Vec<_> = m.several.iter().map(|h| (h.from, h.to, h.pitch.unwrap())).collect();
    let is = |a: &(f32, f32, f32), b: &(f32, f32, f32)| (a.2 - b.2).abs() < 0.5 && (a.0 - b.0).abs() < 0.06;
    let right = BOTH.iter().filter(|n| found.iter().any(|f| is(n, f))).count();
    let wrong: Vec<_> = found.iter().filter(|f| !BOTH.iter().any(|n| is(n, f))).collect();
    println!("{right} of {}, and these are not: {wrong:?}", BOTH.len());
    assert!(right >= 10 && wrong.len() <= 1, "{found:?}");
    assert_eq!(m.kind(), Kind::Several);
    // one after another they are a single voice
    assert_eq!(Melody::of(&chords(&[(0.1, 0.6, 50.0), (0.6, 1.1, 53.0), (1.1, 1.6, 57.0), (1.6, 2.4, 62.0)], 2.5)).kind(), Kind::Voice);
    // drums are not chords, and a voice is a voice
    for (take, kind) in [(hits(&[0.1, 0.35, 0.62, 1.1], 1.5), Kind::Hits), (voice(&SONG, 3.0), Kind::Voice)] {
        let m = Melody::of(&take);
        assert_eq!(m.kind(), kind, "{:?}", m.several);
    }
}

#[test]
fn one_note_of_a_chord_moves_alone() {
    let take = chords(&BOTH, 3.2);
    let m = Melody::of(&take);
    let all = m.pieces(None, Kind::Several);
    let third = all.iter().position(|p| (p.key - 64.0).abs() < 0.4 && p.from < 0.3).unwrap();
    let shaped = |change: &dyn Fn(&mut Piece)| {
        let mut pieces = all.clone();
        change(&mut pieces[third]);
        take.shaped(&m, &Shape::new("x".into(), Kind::Several, pieces))
    };
    // major to minor
    let minor = shaped(&|p| p.pitch = -1.0);
    let at = |t: &Take, key: f32| tone(t, key, 0.25, 0.85);
    println!("E {:.1} -> {:.1}, Eb {:.1} -> {:.1}", at(&take, 64.0), at(&minor, 64.0), at(&take, 63.0), at(&minor, 63.0));
    assert!(at(&minor, 64.0) < at(&take, 64.0) - 18.0 && (at(&minor, 63.0) - at(&take, 64.0)).abs() < 2.5);
    for key in [48.0, 60.0, 67.0] {
        println!("{key}: {:.2} -> {:.2}", at(&take, key), at(&minor, key));
        assert!((at(&minor, key) - at(&take, key)).abs() < 0.7, "{key} moved too");
    }
    assert!(minor.left[(1.3 * SR) as usize..] == take.left[(1.3 * SR) as usize..], "what is far from it changed");
    // without it
    let two = shaped(&|p| p.gain = -60.0);
    assert!(at(&two, 64.0) < at(&take, 64.0) - 18.0 && (at(&two, 67.0) - at(&take, 67.0)).abs() < 0.7);
    // later, alone
    let late = shaped(&|p| (p.start, p.end) = (p.start + 0.4, p.end + 0.4));
    let early = |t: &Take| tone(t, 64.0, 0.12, 0.42);
    assert!(early(&late) < early(&take) - 12.0, "{} -> {}", early(&take), early(&late));
    // as it was, it is the same
    assert!(shaped(&|_| {}).left == take.left);
}

#[test]
fn each_note_has_its_drift_vibrato_throat_and_level() {
    // half a semitone up in a second and a half, with a vibrato of 5.5 Hz
    let n = (2.0 * SR) as usize;
    let mut phase = 0f32;
    let x: Vec<f32> = (0..n).map(|i| {
        let t = i as f32 / SR;
        let key = 57.0 + 0.5 * (t / 1.5).min(1.0) + 0.4 * (std::f32::consts::TAU * 5.5 * t).sin();
        phase = (phase + 440.0 * ((key - 69.0) / 12.0).exp2() / SR).fract();
        (1..16).map(|h| (phase * h as f32 * std::f32::consts::TAU).sin() * (-((h as f32 * 220.0 - 900.0) / 500.0).powi(2)).exp()).sum::<f32>() * 0.2 * ((2.0 - t) * 10.0).min(1.0)
    }).collect();
    let take = Take::new(SR, x.clone(), x);
    let m = Melody::of(&take);
    let new = |change: &dyn Fn(&mut Piece)| {
        let mut pieces = m.pieces(None, Kind::Voice);
        pieces.iter_mut().for_each(change);
        take.shaped(&m, &Shape::new("x".into(), Kind::Voice, pieces))
    };
    // how much it goes from the start to the end, and how much it trembles
    let ways = |t: &Take| {
        let m = Melody::of(t);
        let mean = |a: usize, b: usize| m.pitch[a..b].iter().sum::<f32>() / (b - a) as f32;
        let part = &m.pitch[100..136];
        (mean(118, 154) - mean(20, 56), part.iter().copied().fold(0.0, f32::max) - part.iter().copied().fold(200.0, f32::min))
    };
    let (was, straight, still, wide) = (ways(&take), ways(&new(&|p| p.drift = 1.0)), ways(&new(&|p| p.vibrato = -1.0)), ways(&new(&|p| p.vibrato = 1.0)));
    println!("{was:?} {straight:?} {still:?} {wide:?}");
    assert!(was.0 > 0.28 && straight.0.abs() < 0.12 && straight.1 > 0.55, "{was:?} {straight:?}");
    assert!(still.1 < 0.3 && still.0 > 0.25, "{still:?}");
    assert!(wide.1 > was.1 * 1.6, "{wide:?}");
    // a smaller person: the same pitch, brighter
    let small = new(&|p| p.formant = 4.0);
    let up = 12.0 * (color(&small, 0.4, 1.2) / color(&take, 0.4, 1.2)).log2();
    assert!((2.0..5.5).contains(&up), "{up} semitones");
    assert!((Melody::of(&small).pitch_in(0.5, 1.5).unwrap() - m.pitch_in(0.5, 1.5).unwrap()).abs() < 0.08);
    let quiet = new(&|p| p.gain = -12.0);
    let fell = 20.0 * (loud(&quiet, 0.4, 1.4) / loud(&take, 0.4, 1.4)).log10();
    assert!((fell + 12.0).abs() < 0.5, "{fell}");
}

/// With the instruments of the program, whose notes are known.
#[test]
fn the_notes_of_real_instruments_are_found() {
    use prodigee_core::ops::Op;
    use prodigee_core::project::Project;
    let written = [(0.0, 7.0, vec![45, 57, 60, 64]), (8.0, 7.0, vec![41, 57, 60, 65]), (16.0, 3.5, vec![48, 55, 64]), (20.0, 3.5, vec![67]), (24.0, 7.0, vec![43, 59, 62, 71])];
    std::thread::scope(|s| {
        for kind in std::env::var("KINDS").unwrap_or("piano electric real_guitar synth".into()).split(' ').map(str::to_string).collect::<Vec<_>>() {
            let written = &written;
            s.spawn(move || {
                let mut p = Project::default();
                p.apply(&p.ops_to_add(&kind)).unwrap();
                let notes: Vec<_> = written.iter().flat_map(|(step, len, keys)| keys.iter().map(move |k| serde_json::json!({"step": step, "len": len, "pitch": k, "vel": 0.7}))).collect();
                let id = format!("{kind}1");
                p.apply(&serde_json::from_value::<Vec<Op>>(serde_json::json!([{"op": "tempo", "bpm": 100}, {"op": "clip", "id": id, "clip": 1, "start": 0, "len": 32, "notes": notes}])).unwrap()).unwrap();
                let r = prodigee_core::analysis::render(&p, &Default::default(), SR as f64, 0.0, 32.0, 0.5, &[&id]);
                let [l, r] = &r.tracks[&id];
                let turn = |x: &[f64]| x.iter().map(|x| *x as f32).collect::<Vec<_>>();
                let m = Melody::of(&Take::new(SR, turn(l), turn(r)));
                let all: Vec<(f32, u8)> = written.iter().flat_map(|(step, _, keys)| keys.iter().map(move |k| (*step as f32 * 0.15, *k))).collect();
                let is = |n: &(f32, u8), h: &prodigee_core::melody::Heard| (h.from - n.0).abs() < 0.1 && (h.pitch.unwrap() - n.1 as f32).abs() < 0.5;
                let right = all.iter().filter(|n| m.several.iter().any(|h| is(n, h))).count();
                let wrong: Vec<_> = m.several.iter().filter(|h| !all.iter().any(|n| is(n, h))).map(|h| (h.from, h.to - h.from, h.pitch.unwrap())).collect();
                println!("{kind}: {right} of {}, {} that are not {wrong:?}, {:?}", all.len(), wrong.len(), m.kind());
                assert!(right * 10 >= all.len() * 7 && wrong.len() <= 6, "{kind}");
                assert_eq!(m.kind(), Kind::Several, "{kind}");
            });
        }
    });
}

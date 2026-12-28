//! The guitar that was recorded.

use prodigee_core::analysis::render;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use serde_json::{Value, json};

const SR: f64 = 48000.0;

/// What comes out of the jack, or of an amplifier after it. A step is an eighth of a second.
fn play(guitar: Value, amp: Option<Value>, notes: &[(f64, u8, f64, f64)], steps: f32, sr: f64) -> [Vec<f64>; 2] {
    let notes: Vec<Value> = notes.iter().map(|n| json!({"step": n.0, "pitch": n.1, "len": n.2, "vel": n.3})).collect();
    let mut list = vec![json!({"op": "tempo", "bpm": 120}), json!({"op": "add", "kind": "real_guitar", "id": "g"}), json!({"op": "set", "id": "g", "params": {"vib": 0, "loose": 0, "under": 0}}), json!({"op": "set", "id": "g", "params": guitar}),
        json!({"op": "clip", "id": "g", "clip": 1, "start": 0, "len": steps, "notes": notes})];
    if let Some(amp) = &amp {
        list.extend([json!({"op": "add", "kind": "amp", "id": "a"}), json!({"op": "set", "id": "a", "params": amp}), json!({"op": "connect", "from": "g.out", "to": "a.in"})]);
    }
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(Value::Array(list)).unwrap()).unwrap();
    let id = if amp.is_some() { "a" } else { "g" };
    render(&p, &Takes::new(), sr, 0.0, steps, 0.0, &[id]).tracks.remove(id).unwrap()
}

/// Level of one frequency, in dB.
fn tone(x: &[f64], f: f64, sr: f64) -> f64 {
    let (mut c, mut s) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (i as f64 / x.len() as f64 * std::f64::consts::TAU).cos();
        let (sin, cos) = (i as f64 * f / sr * std::f64::consts::TAU).sin_cos();
        c += v * w * cos;
        s += v * w * sin;
    }
    10.0 * ((c * c + s * s) / (x.len() as f64).powi(2)).max(1e-20).log10()
}

/// Cents from where the string should be to where it is.
fn cents(x: &[f64], key: f64, sr: f64) -> f64 {
    (-60..=60).map(|c| c as f64).max_by(|a, b| {
        let at = |c: &f64| tone(x, 440.0 * ((key - 69.0 + c / 100.0) / 12.0).exp2(), sr);
        at(a).total_cmp(&at(b))
    }).unwrap()
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).sqrt()
}

fn dry(guitar: Value, notes: &[(f64, u8, f64, f64)], steps: f32) -> Vec<f64> {
    let [l, _] = play(guitar, None, notes, steps, SR);
    l
}

fn at(x: &[f64], from: f64, to: f64) -> &[f64] {
    &x[(from * SR / 8.0) as usize..(to * SR / 8.0) as usize]
}

#[test]
fn it_is_in_tune_all_along_the_neck_at_any_rate() {
    for (key, low) in [(40, 40), (45, 40), (52, 40), (59, 40), (67, 40), (76, 40), (86, 40), (33, 33), (37, 37)] {
        let sr = if key == 52 { 96000.0 } else if key == 59 { 44100.0 } else { SR };
        let [x, _] = play(json!({"low": low}), None, &[(0.0, key, 14.0, 0.8)], 16.0, sr);
        let off = cents(&x[(sr * 0.5) as usize..(sr * 1.2) as usize], key as f64, sr);
        assert!(off.abs() <= 9.0, "{key} is {off} cents away");
    }
}

#[test]
fn no_stroke_comes_twice() {
    for vel in [0.9, 0.5] {
        let notes: Vec<_> = (0..12).map(|i| (i as f64 * 4.0, 40, 3.0, vel)).collect();
        let x = dry(json!({"under": 0.6}), &notes, 50.0);
        let each: Vec<&[f64]> = (0..12).map(|i| at(&x, i as f64 * 4.0, i as f64 * 4.0 + 2.0)).collect();
        for pair in each.windows(2) {
            let same: f64 = pair[0].iter().zip(pair[1]).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt() / pair[0].iter().map(|a| a * a).sum::<f64>().sqrt();
            assert!(same > 0.1, "the same stroke at {vel}: {same}");
            let level = 20.0 * (rms(pair[0]) / rms(pair[1])).log10();
            assert!(level.abs() < 6.0, "{level} dB from one stroke to the next");
        }
    }
}

#[test]
fn slurs_arrive_and_keep_their_strength() {
    for ties in ["hammers", "slides"] {
        let line = [(0.0, 57, 4.2, 0.9), (4.0, 59, 4.2, 0.8), (8.0, 57, 4.2, 0.8), (12.0, 60, 4.2, 0.8), (16.0, 65, 8.0, 0.8)];
        let x = dry(json!({"ties": ties}), &line, 28.0);
        for (from, key, _, _) in line {
            let off = cents(at(&x, from + 1.8, from + 3.8), key as f64, SR);
            assert!(off.abs() <= 14.0, "{ties}: {key} is {off} cents away");
            assert!(rms(at(&x, from + 0.5, from + 3.0)) > 0.004, "{ties}: {key} is lost");
        }
        // no seam: nothing jumps where one recording follows another
        let jump = at(&x, 5.0, 7.0).windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
        let loud = at(&x, 5.0, 7.0).iter().fold(0.0f64, |m, v| m.max(v.abs()));
        assert!(jump < loud * 0.35, "{ties}: it jumps {jump} of {loud}");
    }
}

#[test]
fn the_palm_shortens_and_what_ends_is_silent() {
    let open = dry(json!({"under": 0.6}), &[(0.0, 40, 8.0, 0.9)], 16.0);
    let muted = dry(json!({"under": 0.6}), &[(0.0, 40, 8.0, 0.55)], 16.0);
    assert!(rms(at(&open, 4.0, 6.0)) > rms(at(&muted, 4.0, 6.0)) * 6.0);
    assert!(rms(at(&open, 11.0, 14.0)) < rms(at(&open, 1.0, 4.0)) * 0.01, "it goes on after the finger");
}

#[test]
fn two_guitars_are_two_and_so_are_two_takes() {
    let notes = [(0.0, 40, 6.0, 0.9), (0.0, 47, 6.0, 0.9)];
    let [l, r] = play(json!({"two": "on"}), None, &notes, 8.0, SR);
    let other = dry(json!({"take": 2}), &notes, 8.0);
    let one = dry(json!({}), &notes, 8.0);
    assert_eq!(one, dry(json!({}), &notes, 8.0), "the same take is always the same");
    for (a, b) in [(&l, &r), (&one, &other)] {
        let much = a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt() / a.iter().map(|a| a * a).sum::<f64>().sqrt();
        assert!(much > 0.2, "{much}");
    }
}

#[test]
fn the_neck_is_rounder_and_new_strings_brighter() {
    let high = |x: &[f64]| x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>().sqrt() / x.iter().map(|x| x * x).sum::<f64>().sqrt();
    let of = |p: Value| high(&dry(p, &[(0.0, 52, 6.0, 0.9)], 8.0));
    let plain = of(json!({}));
    assert!(of(json!({"pickup": "neck"})) < plain);
    assert!(of(json!({"fresh": 1})) > plain && of(json!({"fresh": -1})) < plain && of(json!({"tone": 0.2})) < plain);
}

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
    let mut list = vec![json!({"op": "tempo", "bpm": 120}), json!({"op": "add", "kind": "real_guitar", "id": "g"}), json!({"op": "set", "id": "g", "params": {"vib": 0, "loose": 0, "under": 0, "person": 0}}), json!({"op": "set", "id": "g", "params": guitar}),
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
        // with several partials: the first one of a real string can be the weakest
        let at = |c: &f64| (1..=4).map(|k| tone(x, 440.0 * ((key - 69.0 + c / 100.0) / 12.0).exp2() * k as f64, sr)).sum::<f64>();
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
#[test]
fn bends_arrive_and_come_back() {
    // two that were recorded, and one that nobody did
    for (from, to) in [(62, 64), (52, 53), (69, 72)] {
        let line = [(0.0, from, 4.2, 0.9), (4.0, to, 6.2, 0.9), (10.0, from, 6.0, 0.9)];
        let x = dry(json!({"ties": "bends"}), &line, 18.0);
        for (start, key, _, _) in line {
            let off = cents(at(&x, start + 2.0, start + 4.0), key as f64, SR);
            assert!(off.abs() <= 15.0, "{from} to {to}: {key} is {off} cents away");
        }
        // it goes through what is in between: for a moment, that is what sounds
        let fourth = |x: &[f64], key: f64| tone(x, 1760.0 * ((key - 69.0) / 12.0).exp2(), SR);
        let through = (0..60).any(|i| {
            let x = at(&x, 3.9 + i as f64 * 0.04, 4.3 + i as f64 * 0.04);
            fourth(x, (from + to) as f64 / 2.0) > fourth(x, from as f64).max(fourth(x, to as f64))
        });
        assert!(through, "{from} to {to} jumps");
    }
}

#[test]
fn a_weak_stroke_is_darker_and_not_only_lower() {
    let of = |vel: f64| dry(json!({}), &[(0.0, 52, 6.0, vel)], 8.0);
    let [weak, middle, strong] = [0.3, 0.65, 1.0].map(of);
    assert!(rms(&weak) < rms(&middle) * 0.7 && rms(&middle) < rms(&strong) * 0.8);
    // what is over 2 kHz, against all of it
    let slope = |x: &[f64]| {
        let k = 1.0 - (-std::f64::consts::TAU * 2000.0 / SR).exp();
        let high = (0..5).fold(x.to_vec(), |x, _| {
            let mut low = 0.0;
            x.iter().map(|x| {
                low += k * (x - low);
                x - low
            }).collect()
        });
        20.0 * (rms(&high) / rms(x)).log10()
    };
    assert!(slope(&weak) + 3.5 < slope(&strong), "{} {}", slope(&weak), slope(&strong));
}

#[test]
fn a_long_note_ends_up_singing_and_stops() {
    let of = |feedback: f64| dry(json!({"feedback": feedback, "ties": "off"}), &[(0.0, 57, 32.0, 0.9)], 40.0);
    let (plain, sings) = (of(0.0), of(0.8));
    // 220 Hz: the third one is the nearest to where a room sings
    let third = |x: &[f64]| tone(at(x, 24.0, 30.0), 660.0, SR);
    assert!(third(&sings) > third(&plain) + 15.0, "{} {}", third(&sings), third(&plain));
    assert!(rms(at(&sings, 0.0, 4.0)) / rms(at(&plain, 0.0, 4.0)) < 1.05);
    assert!(rms(at(&sings, 36.0, 40.0)) < 1e-4, "it does not stop");
}

#[test]
fn dead_strokes_are_a_blow_and_no_note() {
    let of = |vel: f64| dry(json!({"scratch": 0.6}), &[(0.0, 65, 3.0, vel)], 8.0);
    let (dead, note) = (of(0.5), of(0.9));
    let blow = |x: &[f64]| at(x, 0.0, 0.3).iter().fold(0.0f64, |m, v| m.max(v.abs()));
    assert!(blow(&dead) > blow(&note) * 0.08, "{} {}", blow(&dead), blow(&note));
    assert!(rms(at(&dead, 1.0, 2.0)) < rms(at(&note, 1.0, 2.0)) * 0.01);
}

#[test]
fn the_hand_goes_down_in_the_eighths_and_up_between_them() {
    // down, the low string is the first one; up, the last one
    let first = |step: f64| {
        let x = dry(json!({"strum": 0.06, "ties": "off", "slides": 0}), &[(step, 40, 6.0, 0.9), (step, 64, 6.0, 0.9)], 10.0);
        let x = at(&x, step, step + 0.4);
        tone(x, 82.4, SR) - tone(x, 329.6, SR)
    };
    assert!(first(2.0) > first(1.0) + 6.0, "{} {}", first(2.0), first(1.0));
}

/// Where a recording goes to another there was a step of one sample: that is a click, and
/// it is what makes a guitar digital.
#[test]
fn nothing_is_cut() {
    let notes: Vec<_> = (0..60).map(|i| (i as f64 * 1.5, [40, 47, 52, 55, 50, 43][i % 6], [1.2, 0.7, 2.6][i % 3], [0.9, 0.5, 0.7, 0.4][i % 4])).collect();
    let x = dry(json!({"under": 0.6, "edge": 0}), &notes, 94.0);
    let d: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let much = rms(&x);
    let steps: Vec<f64> = d.windows(4).enumerate().filter(|(_, w)| {
        let around = (w[0] + w[2]) / 2.0;
        // the wave goes on as it was after one jump
        (w[1] - around).abs() > 0.06 * much && (w[2] - w[0]).abs() < 0.015 * much && (w[3] - w[2]).abs() < 0.015 * much
    }).map(|(i, _)| i as f64 / SR * 8.0).collect();
    assert!(steps.len() <= 1, "{} cuts, in the steps {steps:.2?}", steps.len());
}

#[test]
fn fingers_are_not_exact_and_can_be() {
    let spread = |finger: f64| {
        let all: Vec<f64> = (0..10).map(|i| {
            let x = dry(json!({"finger": finger, "edge": 0, "ring": 0, "take": i + 1}), &[(0.0, 57, 9.0, 0.8)], 10.0);
            cents(at(&x, 3.0, 8.0), 57.0, SR)
        }).collect();
        all.iter().fold(f64::MIN, |m, x| m.max(*x)) - all.iter().fold(f64::MAX, |m, x| m.min(*x))
    };
    let (exact, person) = (spread(0.0), spread(1.0));
    assert!(exact <= 5.0 && person >= exact + 4.0 && person < 40.0, "{exact} and {person} cents");
}

#[test]
fn open_strings_ring_with_the_others() {
    let after = |ring: f64| {
        let x = dry(json!({"ring": ring}), &[(0.0, 52, 4.0, 0.9), (4.0, 57, 4.0, 0.9)], 16.0);
        rms(at(&x, 9.5, 11.0)) / rms(at(&x, 1.0, 7.0))
    };
    let (none, some) = (after(0.0), after(1.0));
    assert!(some > none * 2.0 && some < 0.1, "{none} and {some}");
}

#[test]
fn a_low_note_goes_on_under_the_others() {
    // it was taken for a slur: the finger left the low one to play the next
    let low = |ties: &str| {
        let x = dry(json!({"person": 1, "ties": ties, "vib": 0}), &[(0.0, 45, 16.0, 0.8), (4.0, 52, 2.0, 0.6), (8.0, 55, 2.0, 0.6)], 16.0);
        tone(at(&x, 9.0, 15.0), 110.0, SR)
    };
    let (with, without) = (low("hammers"), low("off"));
    assert!(with > without - 6.0, "{with} dB, and {without} without ties");
}

//! The guitar of strings and the amplifiers of valves.

use prodigee_core::analysis::render;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use serde_json::{Value, json};

const SR: f64 = 48000.0;

/// What comes out of the jack, or of an amplifier after it. A step is an eighth of a second.
fn play(guitar: Value, amp: Option<Value>, notes: &[(f64, u8, f64, f64)], steps: f32, sr: f64) -> [Vec<f64>; 2] {
    let notes: Vec<Value> = notes.iter().map(|n| json!({"step": n.0, "pitch": n.1, "len": n.2, "vel": n.3})).collect();
    let mut list = vec![json!({"op": "tempo", "bpm": 120}), json!({"op": "add", "kind": "guitar", "id": "g"}), json!({"op": "set", "id": "g", "params": {"noise": 0, "vib": 0, "loose": 0}}), json!({"op": "set", "id": "g", "params": guitar}),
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

#[test]
fn it_is_in_tune_all_along_the_neck_at_any_rate() {
    for (key, low) in [(40, 40), (45, 40), (52, 40), (59, 40), (67, 40), (76, 40), (33, 33), (28, 28), (38, 33)] {
        let sr = if key == 52 { 96000.0 } else if key == 59 { 44100.0 } else { SR };
        let [x, _] = play(json!({"low": low}), None, &[(0.0, key, 14.0, 0.5)], 16.0, sr);
        let off = cents(&x[(sr * 0.5) as usize..(sr * 1.5) as usize], key as f64, sr);
        assert!(off.abs() <= 6.0, "{key} is {off} cents away");
    }
}

#[test]
fn a_hard_note_begins_sharp_and_brighter() {
    let [soft, hard] = [0.2, 1.0].map(|v| play(json!({}), None, &[(0.0, 40, 14.0, v)], 16.0, SR)[0].clone());
    let bend = |x: &[f64]| cents(&x[2400..12000], 40.0, SR) - cents(&x[60000..84000], 40.0, SR);
    assert!(bend(&hard) > 3.0 && bend(&hard) < 40.0 && bend(&soft) < 5.0, "soft {} hard {}", bend(&soft), bend(&hard));
    assert!(rms(&hard) > rms(&soft) * 2.0);
}

/// A note tied to another one is not struck: it starts with less than a stroke,
/// and in its pitch. The string that is let go falls silent.
#[test]
fn ties_the_palm_and_letting_go() {
    let two = |ties: &str| play(json!({"ties": ties}), None, &[(0.0, 57, 4.4, 0.8), (4.0, 60, 6.0, 0.8)], 16.0, SR)[0].clone();
    let (tied, struck) = (two("on"), two("off"));
    assert!(cents(&tied[30000..54000], 60.0, SR).abs() < 8.0);
    assert!(tone(&struck[28800..52800], 220.0, SR) - tone(&struck[28800..52800], 261.63, SR) > tone(&tied[28800..52800], 220.0, SR) - tone(&tied[28800..52800], 261.63, SR), "with the tie the old note has to stop");
    // the palm: it lasts less
    let len = |under: f64| { let [x, _] = play(json!({"under": under}), None, &[(0.0, 40, 8.0, 0.5)], 8.0, SR); rms(&x[24000..40000]) / rms(&x[..6000]) };
    assert!(len(0.6) < len(0.0) * 0.5, "muted {} open {}", len(0.6), len(0.0));
    let [x, _] = play(json!({}), None, &[(0.0, 45, 4.0, 0.9)], 16.0, SR);
    assert!(rms(&x[48000..]) < rms(&x[..20000]) * 0.01, "it goes on after the finger");
}

/// A chord of six is on six strings: all of its notes are there.
#[test]
fn a_chord_has_all_its_notes() {
    for chord in [[40, 47, 52, 56, 59, 64], [41, 48, 53, 57, 60, 65], [45, 52, 57, 61, 64, 69]] {
        let notes: Vec<_> = chord.iter().map(|k| (0.0, *k, 14.0, 0.7)).collect();
        let [x, _] = play(json!({"ties": "off"}), None, &notes, 16.0, SR);
        for key in chord {
            let at = |c: f64| tone(&x[12000..60000], 440.0 * ((key as f64 - 69.0 + c) / 12.0).exp2(), SR);
            let on = [-0.04, 0.0, 0.04, 0.08].map(at).into_iter().fold(-200.0, f64::max);
            assert!(on > at(0.5) + 12.0, "{key} of {chord:?} is not there: {on} dB, beside it {}", at(0.5));
        }
    }
}

#[test]
fn two_guitars_are_two() {
    let [l, r] = play(json!({"two": "on", "loose": 0.006}), None, &[(0.0, 40, 6.0, 0.9), (0.0, 47, 6.0, 0.9)], 8.0, SR);
    let like = l.iter().zip(&r).map(|(a, b)| a * b).sum::<f64>() / (rms(&l) * rms(&r) * l.len() as f64);
    assert!(like.abs() < 0.9 && (rms(&l) / rms(&r)).log10().abs() < 0.2, "{like}");
}

/// The ones of valves come out as loud as each other with the gain anywhere,
/// give harmonics, and leave nothing constant.
#[test]
fn the_valves_keep_the_level() {
    std::thread::scope(|s| {
        for amp in ["round valves", "chime valves", "rock valves", "hot valves", "tight valves", "lead circuit", "modern circuit"] {
            s.spawn(move || {
                let levels = [0.1, 0.5, 0.9].map(|gain| {
                    let [x, _] = play(json!({}), Some(json!({"amp": amp, "gain": gain, "cab": "vintage 1", "room": 0, "gate": -90})), &[(0.0, 40, 7.0, 0.9), (0.0, 47, 7.0, 0.9)], 8.0, SR);
                    assert!(x.iter().all(|x| x.is_finite() && x.abs() < 4.0), "{amp}");
                    let mean = x.iter().sum::<f64>() / x.len() as f64;
                    assert!(mean.abs() < 0.01, "{amp} leaves {mean}");
                    20.0 * rms(&x[..40000]).log10()
                });
                println!("{amp}: {levels:.1?}");
                let (lo, hi) = levels.iter().fold((0.0f64, -200.0f64), |a, x| (a.0.min(*x), a.1.max(*x)));
                assert!(hi - lo < 9.0 && lo > -32.0 && hi < -8.0, "{amp}: {levels:?}");
            });
        }
    });
}

/// Both sides, when they are the same, are the same after it; and the one that is
/// not touched does not hear the other.
#[test]
fn sides_and_changes_of_amplifier() {
    let [l, r] = play(json!({}), Some(json!({"amp": "rock valves", "cab": "green 1", "room": 0})), &[(0.0, 45, 6.0, 0.9)], 8.0, SR);
    assert!(l.iter().zip(&r).all(|(a, b)| (a - b).abs() < 1e-9));
    let [l, r] = play(json!({"two": "on"}), Some(json!({"amp": "tight valves", "cab": "vintage 1", "room": 0})), &[(0.0, 45, 6.0, 0.9)], 8.0, SR);
    assert!(l != r);
    assert!((rms(&l) / rms(&r)).log10().abs() < 0.2);
}

/// Every valve that can be put in, cold and hot: the level stays, nothing constant
/// is left, and it does sound otherwise.
#[test]
fn the_valves_are_changed() {
    let chord = [(0.0, 40, 7.0, 0.9), (0.0, 47, 7.0, 0.9)];
    let one = |amp: &str, more: serde_json::Value| {
        let mut p = json!({"amp": amp, "cab": "vintage 1", "room": 0, "gate": -90});
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let [x, _] = play(json!({}), Some(p), &chord, 8.0, SR);
        assert!(x.iter().all(|x| x.is_finite() && x.abs() < 4.0), "{amp} {more}");
        let mean = x.iter().sum::<f64>() / x.len() as f64;
        assert!(mean.abs() < 0.01, "{amp} {more} leaves {mean}");
        (20.0 * rms(&x[..40000]).log10(), x)
    };
    std::thread::scope(|s| {
        for amp in ["lead", "clean", "round valves", "chime valves", "rock valves", "hot valves", "tight valves", "lead circuit", "modern circuit"] {
            s.spawn(move || {
                let (was, x) = one(amp, json!({}));
                let mut all = Vec::new();
                for more in [json!({"first": "12AT7"}), json!({"first": "12AY7"}), json!({"first": "12AU7"}), json!({"last": "6V6"}), json!({"last": "6L6"}), json!({"last": "EL84"}), json!({"last": "6550"}), json!({"bias": -1}), json!({"bias": 1}), json!({"iron": 1}), json!({"first": "12AU7", "last": "6V6", "bias": -1, "iron": 1})] {
                    let (now, y) = one(amp, more.clone());
                    let other = x.iter().zip(&y).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
                    all.push((now - was, more.clone()));
                    assert!(other > 1e-4, "{amp} {more} changes nothing");
                }
                println!("{amp}: {:?}", all.iter().map(|a| format!("{:.1}", a.0)).collect::<Vec<_>>());
                assert!(all.iter().all(|a| a.0.abs() < 7.0), "{amp}: {all:?}");
            });
        }
    });
}

/// A second microphone, further away, takes some frequencies out; in time it does
/// not, and turned over it takes out the lows.
#[test]
fn two_microphones_hear_it() {
    use prodigee_core::modules::amp::heard;
    let spec = prodigee_core::catalog::spec("amp").unwrap();
    let values = |some: &[(&str, f64)]| spec.params.iter().map(|p| some.iter().find(|s| s.0 == p.key).map_or(p.default as f64, |s| s.1)).collect::<Vec<f64>>();
    let freqs: Vec<f64> = (0..200).map(|i| 60.0 * (i as f64 / 30.0).exp2()).collect();
    let far = [("second", 0.5), ("place", 0.3), ("place2", 0.3), ("far", 0.0), ("far2", 0.6), ("mic2", 0.0)];
    let holes = |p: &[f64]| {
        let [a, b, both] = heard(p, &freqs);
        (0..200).filter(|i| both[*i] < a[*i].max(b[*i]) - 9.0).count()
    };
    let (apart, together) = (holes(&values(&far)), holes(&values(&[&far[..], &[("aligned", 1.0)]].concat())));
    println!("{apart} {together}");
    assert!(apart > 10 && together < apart / 4);
    let chord = [(0.0, 45, 7.0, 0.9)];
    let level = |more: serde_json::Value| {
        let mut p = json!({"amp": "clean", "cab": "vintage 1", "room": 0, "place": 0.3, "far": 0.1, "place2": 0.3, "far2": 0.1, "mic2": "as it was"});
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        rms(&play(json!({}), Some(p), &chord, 8.0, SR)[0][..40000])
    };
    let one = level(json!({}));
    assert!((level(json!({"second": 0.5})) / one).log10().abs() < 0.001, "two in the same place are one");
    assert!(level(json!({"second": 0.5, "flip": "on"})) < one * 0.01, "and turned over they are nothing");
}

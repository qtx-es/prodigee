//! The key, the chords and the tempo of what is heard: songs that are written
//! here have to be heard as they are.

use prodigee_core::analysis::render;
use prodigee_core::hearing::Hearing;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use serde_json::json;

const SR: f64 = 48000.0;

/// Chords in an instrument, with drums or without them.
fn song(bpm: f32, chords: serde_json::Value, with: &str, drums: Option<&str>) -> Hearing {
    let mut p = Project::default();
    p.apply(&p.ops_to_add(with)).unwrap();
    let id = format!("{with}1");
    p.apply(&p.ops_to_insert("progress", &id)).unwrap();
    let mut ops = vec![json!({"op": "tempo", "bpm": bpm}), json!({"op": "set", "id": "progress1", "params": chords})];
    if let Some(preset) = drums {
        p.apply(&p.ops_to_add("drums")).unwrap();
        p.apply(&p.ops_to_insert("beat", "drums1")).unwrap();
        ops.push(json!({"op": "preset", "id": "beat1", "name": preset}));
    }
    let ops: Vec<Op> = serde_json::from_value(ops.into()).unwrap();
    p.apply(&ops).unwrap();
    let r = render(&p, &Takes::new(), SR, 0.0, 128.0, 0.0, &["out"]);
    let [l, r] = &r.tracks["out"];
    Hearing::of(l, r, SR)
}

fn names(h: &Hearing) -> Vec<String> {
    h.chords.iter().map(|c| c.name()).collect()
}

#[test]
fn a_song_is_heard_as_it_was_written() {
    let cases = [
        (97.0, json!({}), "electric", Some("Boom bap"), "C major", vec!["C", "Am", "F", "G"]),
        (124.0, json!({"key": "A", "scale": "minor", "c1": "I", "c2": "VI", "c3": "III", "c4": "VII"}), "piano", Some("House"), "A minor", vec!["Am", "F", "C", "G"]),
        (140.0, json!({"key": "F#", "scale": "minor", "c1": "I", "c2": "IV", "c3": "VI", "c4": "V", "c4_change": "major"}), "electric", Some("Electro"), "F# minor", vec!["F#m", "Bm", "D", "C#"]),
        (86.0, json!({"key": "D#", "c1": "I", "c2": "III", "c3": "IV", "c4": "V", "hand": "eighths"}), "piano", None, "D# major", vec!["D#", "Gm", "G#", "A#"]),
    ];
    std::thread::scope(|s| {
        for (bpm, chords, with, drums, key, wanted) in cases {
            s.spawn(move || {
                let h = song(bpm, chords, with, drums);
                println!("{bpm} {key}: {} {:?} {}", h.said(), h.key, h.steady);
                assert_eq!(h.key.unwrap().name(), key);
                assert!((h.bpm.unwrap() - bpm).abs() < 0.3, "{bpm}: {:?}", h.bpm);
                assert!(h.cents.abs() < 8.0, "{}", h.cents);
                // the triads could have some more on top, but not another root
                let all = names(&h);
                assert_eq!(all.len(), 8, "{all:?}");
                for (is, was) in all.iter().zip(wanted.iter().cycle()) {
                    assert!(is == was || is.strip_prefix(was).is_some_and(|x| !x.starts_with('m') || x.starts_with("maj")), "{all:?} for {wanted:?}");
                }
                let bar = 240.0 / bpm;
                for (i, c) in h.chords.iter().enumerate() {
                    assert!((c.from - i as f32 * bar).abs() < 0.3 * bar, "{:?}", h.chords);
                }
            });
        }
    });
}

#[test]
fn noise_and_silence_have_no_key() {
    let none = vec![0.0f64; 96000];
    let h = Hearing::of(&none, &none, SR);
    assert!(h.key.is_none() && h.bpm.is_none() && h.chords.is_empty(), "{h:?}");
    Hearing::of(&none[..10], &none[..10], SR);
    Hearing::of::<f64>(&[], &[], SR);
}

#[test]
fn a_tuning_apart_is_known() {
    let hz = 440.0 * 2f64.powf(0.3 / 12.0);
    let x: Vec<f64> = (0..144000).map(|i| (i as f64 * hz / SR * std::f64::consts::TAU).sin() * 0.3).collect();
    let h = Hearing::of(&x, &x, SR);
    assert!((h.cents - 30.0).abs() < 2.0, "{}", h.cents);
}

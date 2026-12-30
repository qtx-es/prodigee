//! A finger that pushes the string of the recorded guitar, or slides along it.

use prodigee_core::{analysis::render, project::Project, take::Takes};
use serde_json::json;

/// The stroke that was recorded can be shorter than the way of the finger: the note goes on.
#[test]
fn no_bend_is_lost_on_its_way() {
    for ties in ["bends", "hammers", "slides"] {
        for up in 1..=3u8 {
            let keys: Vec<u8> = (57..=80).collect();
            let notes: Vec<_> = keys.iter().enumerate().flat_map(|(i, k)| [json!({"step": i * 16, "pitch": k, "len": 1.8, "vel": 1.0}), json!({"step": i as f32 * 16.0 + 1.33, "pitch": k + up, "len": 6.0, "vel": 1.0})]).collect();
            let ops: Vec<_> = serde_json::from_value(json!([
                {"op": "tempo", "bpm": 124},
                {"op": "add", "kind": "real_guitar", "id": "g"},
                {"op": "set", "id": "g", "params": {"ties": ties, "hand": 9, "pickup": "neck"}},
                {"op": "add", "kind": "channel", "id": "ch"},
                {"op": "connect", "from": "g.out", "to": "ch.in"},
                {"op": "clip", "id": "g", "clip": 1, "start": 0, "len": keys.len() * 16, "notes": notes}
            ])).unwrap();
            let mut p = Project::default();
            p.apply(&ops).unwrap();
            let r = render(&p, &Takes::new(), 48000.0, 0.0, keys.len() as f32 * 16.0, 0.0, &["g"]);
            let step = 60.0 / 124.0 / 4.0 * 48000.0;
            for (i, key) in keys.iter().enumerate() {
                let at = ((i as f64 * 16.0 + 3.5) * step) as usize;
                let power = r.tracks["g"][0][at..at + 6000].iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / 6000.0;
                assert!(10.0 * power.log10() > -50.0, "{ties}: {key} went up {up} and was not heard any more");
            }
        }
    }
}

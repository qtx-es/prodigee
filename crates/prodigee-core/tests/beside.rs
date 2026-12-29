//! What somebody really played, beside the same notes played by the recorded guitar.
//!
//!     BESIDE=folder cargo test --release -p prodigee-core --test beside -- --ignored --nocapture
//!
//! The folder has pairs `name.di.wav` (the direct signal) and `name.json`, `{"len": seconds,
//! "guitar": {knobs}, "notes": [[second, key, seconds, velocity from 0 to 1], ...]}`, that
//! `tools/guitar/beside.py` writes. For each pair it leaves `name.ours.wav`, and both through the
//! same amplifier: `name.di.amp.wav` and `name.ours.amp.wav`. AMP changes its knobs, in JSON.

use prodigee_core::analysis::render;
use prodigee_core::ops::Op;
use prodigee_core::project::{Project, Sound};
use prodigee_core::take::{Take, Takes};
use prodigee_core::wav::{self, Format};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

const SR: f64 = 48000.0;
/// Steps in a second, at 120.
const STEPS: f64 = 8.0;

fn ops(list: Vec<Value>) -> Vec<Op> {
    serde_json::from_value(Value::Array(list)).unwrap()
}

/// Plays what the module `g` has, alone or through the amplifier.
fn play(mut p: Project, takes: &Takes, amp: Option<&Value>, len: f64) -> [Vec<f64>; 2] {
    let id = if let Some(amp) = amp {
        p.apply(&ops(vec![json!({"op": "add", "kind": "amp", "id": "a"}), json!({"op": "set", "id": "a", "params": amp}), json!({"op": "connect", "from": "g.out", "to": "a.in"})])).unwrap();
        "a"
    } else {
        "g"
    };
    render(&p, takes, SR, 0.0, (len * STEPS) as f32, 0.0, &[id]).tracks.remove(id).unwrap()
}

fn keep(path: &Path, x: &[Vec<f64>; 2]) {
    let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    wav::write(&mut file, SR as u32, &x[0], &x[1], Format::Float).unwrap();
}

#[test]
#[ignore]
fn somebody_and_us() {
    let folder = std::env::var("BESIDE").expect("BESIDE=folder");
    let folder = Path::new(&folder);
    let amp: Value = std::env::var("AMP").map_or(json!({"amp": "round valves", "gain": 0.35}), |a| serde_json::from_str(&a).unwrap());
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".json")?.to_string())).filter(|n| folder.join(format!("{n}.di.wav")).exists()).collect();
    names.sort();
    assert!(!names.is_empty(), "there are no pairs in {}", folder.display());
    for some in names.chunks(12) {
        std::thread::scope(|s| {
            for name in some {
                let amp = &amp;
                s.spawn(move || {
                    let file = |end: &str| folder.join(format!("{name}.{end}"));
                    let v: Value = serde_json::from_slice(&std::fs::read(file("json")).unwrap()).unwrap();
                    let len = v["len"].as_f64().unwrap();
                    let at = |n: &Value, i: usize| n[i].as_f64().unwrap();
                    let notes: Vec<Value> = v["notes"].as_array().unwrap().iter().map(|n| json!({"step": at(n, 0) * STEPS, "pitch": n[1], "len": at(n, 2) * STEPS, "vel": n[3]})).collect();
                    let mut ours = Project::default();
                    ours.apply(&ops(vec![json!({"op": "tempo", "bpm": 120}), json!({"op": "add", "kind": "real_guitar", "id": "g"}), json!({"op": "set", "id": "g", "params": v["guitar"]}), json!({"op": "clip", "id": "g", "clip": 1, "start": 0, "len": len * STEPS, "notes": notes})])).unwrap();
                    let none = Takes::new();
                    keep(&file("ours.wav"), &play(ours.clone(), &none, None, len));
                    keep(&file("ours.amp.wav"), &play(ours, &none, Some(amp), len));

                    let take: Take = wav::read(&std::fs::read(file("di.wav")).unwrap()).unwrap();
                    let mut takes = Takes::new();
                    takes.insert("t".into(), Arc::new(take));
                    let mut theirs = Project::default();
                    theirs.apply(&ops(vec![json!({"op": "tempo", "bpm": 120}), json!({"op": "add", "kind": "audio", "id": "g"})])).unwrap();
                    theirs.apply(&[Op::Clip { id: "g".into(), clip: 1, start: Some(0.0), len: Some((len * STEPS) as f32), cycle: None, notes: None, audio: Some(Sound::new("t", 0.0)) }]).unwrap();
                    keep(&file("di.amp.wav"), &play(theirs, &takes, Some(amp), len));
                    println!("{name}: {len:.0} s");
                });
            }
        });
    }
}

//! The guitars of a song, played by one hand or by another.
//!
//!     HAND=folder cargo test --release -p prodigee-core --test hand -- --ignored --nocapture
//!
//! Without `parts.json` in the folder it writes `notes.json`, the notes of all of the guitars of
//! the song. With it, that `tools/guitar/hand/play.py` writes, `[{"name", "from", "steps", "keep":
//! [modules], "notes": {module: [[step, key, steps, velocity, null or {"strum", "force", "cents"}], ...]}, "set": {module: {knobs}}}]`,
//! it leaves `name.wav` with what those modules give, added.

use prodigee_core::analysis::render;
use prodigee_core::ops::Op;
use prodigee_core::project::Content;
use prodigee_core::songs::SONGS;
use prodigee_core::wav::{self, Format};
use serde_json::{Value, json};
use std::path::Path;

#[test]
#[ignore]
fn another_hand() {
    let folder = std::env::var("HAND").expect("HAND=folder");
    let folder = Path::new(&folder);
    let song = std::env::var("SONG").unwrap_or("Ten feet of wire".into());
    let (project, takes) = (SONGS.iter().find(|s| s.name == song).expect("a demo song").make)();
    let Ok(parts) = std::fs::read(folder.join("parts.json")) else {
        let mut all = serde_json::Map::new();
        for m in project.modules.iter().filter(|m| m.kind == "real_guitar") {
            let mut notes = Vec::new();
            for c in &m.clips {
                if let Content::Notes(of) = &c.content {
                    notes.extend(of.iter().map(|n| json!([c.start + n.step, n.pitch, n.len, n.vel])));
                }
            }
            all.insert(m.id.to_string(), Value::Array(notes));
        }
        std::fs::write(folder.join("notes.json"), json!({"tempo": project.tempo, "guitars": all}).to_string()).unwrap();
        return;
    };
    let parts: Vec<Value> = serde_json::from_slice(&parts).unwrap();
    std::thread::scope(|s| {
        for part in &parts {
            let (mut project, takes) = (project.clone(), &takes);
            s.spawn(move || {
                let mut ops = Vec::new();
                for (id, notes) in part["notes"].as_object().unwrap() {
                    for c in &project.modules.iter().find(|m| m.id == *id).unwrap().clips {
                        ops.push(json!({"op": "remove_clip", "id": id, "clip": c.clip}));
                    }
                    let notes: Vec<Value> = notes.as_array().unwrap().iter().map(|n| json!({"step": n[0], "pitch": n[1], "len": n[2], "vel": n[3], "hand": n[4]})).collect();
                    ops.push(json!({"op": "clip", "id": id, "clip": 900, "start": 0, "len": 4096, "notes": notes}));
                }
                for (id, knobs) in part["set"].as_object().unwrap() {
                    ops.push(json!({"op": "set", "id": id, "params": knobs}));
                }
                let ops: Vec<Op> = serde_json::from_value(Value::Array(ops)).unwrap();
                project.apply(&ops).unwrap();
                let keep: Vec<&str> = part["keep"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
                let all = render(&project, takes, 48000.0, part["from"].as_f64().unwrap() as f32, part["steps"].as_f64().unwrap() as f32, 1.0, &keep);
                let mut sum = [Vec::new(), Vec::new()];
                for track in all.tracks.values() {
                    for (sum, x) in sum.iter_mut().zip(track) {
                        sum.resize(sum.len().max(x.len()), 0.0);
                        sum.iter_mut().zip(x).for_each(|(s, x)| *s += x);
                    }
                }
                let mut file = std::io::BufWriter::new(std::fs::File::create(folder.join(format!("{}.wav", part["name"].as_str().unwrap()))).unwrap());
                wav::write(&mut file, 48000, &sum[0], &sum[1], Format::Float).unwrap();
            });
        }
    });
}

//! The presets that are written in the folder `presets`: that they can be read, that
//! none is twice, and how loud each one is.
//!
//! After writing some: `cargo test --release -p prodigee-core --test presets -- --ignored --nocapture`
//! says which ones are not as loud as the sound that comes by itself, and
//! `tools/presets/level.py` puts them at its level.

use prodigee_core::analysis::{measure, render};
use prodigee_core::catalog::{CATALOG, Spec, Track};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

const SR: f64 = 48000.0;

#[test]
fn they_can_be_read_and_none_is_twice() {
    let mut wrong = Vec::new();
    let mut many = 0;
    for s in CATALOG {
        let mut seen: Vec<(String, Vec<(&str, f32)>)> = Vec::new();
        for p in s.presets() {
            many += 1;
            match s.preset(p.name) {
                Err(e) => wrong.push(format!("{} / {}: {e}", s.kind, p.name)),
                Ok(values) => {
                    let values: Vec<_> = values.iter().map(|(p, v)| (p.key, *v)).collect();
                    let low = p.name.to_lowercase();
                    if let Some(old) = seen.iter().find(|(n, v)| *n == low || *v == values) {
                        wrong.push(format!("{} / {} is the same as {}", s.kind, p.name, old.0));
                    }
                    seen.push((low, values));
                }
            }
        }
    }
    println!("{many} presets");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(CATALOG.iter().flat_map(|s| s.presets()).all(|p| !p.group.is_empty() && p.name.len() < 40));
}

/// What a preset gives: an instrument with some notes, an effect with the demo song.
fn loud(s: &Spec, preset: Option<&str>, x: &std::sync::Arc<Take>) -> f64 {
    let mut p = Project::default();
    let mut ops = json!([{"op": "add", "kind": s.kind, "id": "x"}]);
    let list = ops.as_array_mut().unwrap();
    if let Some(name) = preset {
        list.push(json!({"op": "preset", "id": "x", "name": name}));
    }
    if s.track == Track::Notes {
        let notes: Vec<_> = [36, 38, 42, 48, 55, 60, 64].iter().enumerate().map(|(i, p)| json!({"step": i, "pitch": p, "len": 6, "vel": 0.8})).collect();
        list.push(json!({"op": "clip", "id": "x", "clip": 1, "start": 0, "len": 16, "notes": notes}));
    } else {
        list.push(json!({"op": "add", "kind": "audio", "id": "a"}));
        list.push(json!({"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 32, "audio": {"take": "t"}}));
        list.push(json!({"op": "connect", "from": "a.out", "to": "x.in"}));
    }
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    let mut takes: Takes = [("t".to_string(), x.clone())].into();
    prodigee_core::library::fill(&p, &mut takes);
    let mut r = render(&p, &takes, SR, 0.0, 16.0, 0.0, &["x"]);
    measure(&r.tracks.remove("x").unwrap(), SR).loudness_lufs
}

#[test]
#[ignore = "it only tells how loud each one is"]
fn how_loud_they_are() {
    let demo = prodigee_core::demo::project();
    let mut r = render(&demo, &Takes::new(), SR, 64.0, 32.0, 0.0, &["drums", "bass"]);
    let [drums, bass] = ["drums", "bass"].map(|id| r.tracks.remove(id).unwrap()[0].clone());
    let x: Vec<f64> = drums.iter().zip(&bass).map(|(a, b)| a * 0.5 + b * 0.6).collect();
    let by_itself = measure(&[x.clone(), x.clone()], SR).loudness_lufs;
    let x = std::sync::Arc::new(Take::of(SR, &x, &x));
    let only = std::env::var("PRODIGEE_ONLY").unwrap_or_default();
    let jobs: Vec<(&Spec, &str)> = CATALOG.iter().filter(|s| (s.track == Track::Notes && !["midi_out", "tuner", "harmony"].contains(&s.kind)) || (s.track == Track::None && s.inputs.first().is_some_and(|p| p.key == "in"))).filter(|s| only.is_empty() || only.split(' ').any(|o| o == s.kind)).flat_map(|s| s.presets().iter().map(move |p| (*s, p.name))).collect();
    let next = AtomicUsize::new(0);
    let lines = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| (n.get() * 2 / 3).max(1)) {
            scope.spawn(|| while let Some((s, name)) = jobs.get(next.fetch_add(1, Relaxed)) {
                // drums and what is played low have less of it
                let to = if s.track == Track::Notes { -20.0 } else { by_itself };
                // and the knob that puts it in its place: the least, the most, and as it comes
                let knob = s.param("level").map_or(String::new(), |p| format!("\t{}\t{}\t{}", p.min, p.max, p.default));
                let line = format!("{}\t{name}\t{:.1}{knob}", s.kind, loud(s, Some(name), &x) - to);
                lines.lock().unwrap().push(line);
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    println!("{}", lines.join("\n"));
}

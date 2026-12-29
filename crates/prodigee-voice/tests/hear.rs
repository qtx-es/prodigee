//! Sings a clip aside and writes it, to hear it:
//! `VOICE=file OUT=folder VOICES=Alba,Skye cargo test --release -p prodigee-voice --test hear -- --ignored --nocapture`

use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::{flac, sung};
use prodigee_voice::sing::Singers;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Instant;

#[test]
#[ignore = "it needs the network"]
fn it_sings() {
    let singers = Singers::open(&PathBuf::from(std::env::var("VOICE").expect("VOICE=file"))).unwrap();
    let out = PathBuf::from(std::env::var("OUT").expect("OUT=folder"));
    for name in std::env::var("VOICES").unwrap_or("Alba,Bruno,Skye,Cole".into()).split(',') {
        let spanish = ["Alba", "Vera", "Bruno", "Hugo"].contains(&name);
        let low = ["Bruno", "Hugo", "Cole", "Reed"].contains(&name);
        let texts = if spanish { ["Ven, ven, que la no-che va. Da-me luz, da-me voz -", "La ca-lle dor-mi-da res-pi-ra des-pa-cio, na-die me es-pe-ra en la puer-ta"] } else { ["Stay, stay till the storm goes by, hold me low - tonight -", "Under the silver river I remember every summer morning"] };
        for (which, text) in texts.iter().enumerate() {
          for (how, force) in [("soft", 0.2), ("", 0.5), ("loud", 0.8)] {
            let steps: &[(f32, u8, f32)] = if which == 0 { &[(0.0, 70, 5.6), (6.0, 74, 5.6), (12.0, 72, 1.9), (14.0, 70, 1.9), (16.0, 72, 3.8), (20.0, 69, 3.8), (24.0, 65, 7.0), (32.0, 70, 3.8), (36.0, 69, 3.8), (40.0, 67, 7.0), (48.0, 70, 3.8), (52.0, 69, 3.8), (56.0, 65, 3.0), (59.0, 67, 4.0)] } else { &[(0.0, 67, 2.0), (2.0, 69, 2.0), (4.0, 70, 2.0), (6.0, 70, 2.0), (8.0, 69, 2.0), (10.0, 67, 2.0), (12.0, 65, 2.0), (14.0, 67, 2.0), (16.0, 69, 2.0), (18.0, 67, 2.0), (20.0, 65, 4.0), (28.0, 70, 2.0), (30.0, 72, 2.0), (32.0, 74, 2.0), (34.0, 74, 2.0), (36.0, 72, 2.0), (38.0, 70, 2.0), (40.0, 69, 2.0), (42.0, 70, 6.0)] };
            let notes: Vec<Value> = steps.iter().map(|(s, p, l)| json!({"step": s, "pitch": p, "len": l, "vel": 0.8})).collect();
            let ops = json!([{"op": "tempo", "bpm": 82}, {"op": "add", "kind": "singer", "id": "s", "params": {"voice": name, "oct": if low { -1 } else { 0 }, "force": force}}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 64, "notes": notes}, {"op": "sing", "id": "s", "clip": 1, "text": text}]);
            let mut p = Project::default();
            p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
            for (k, phrase) in sung::all(&p).iter().enumerate() {
                let t = Instant::now();
                let take = singers.sing(phrase, &|_| true).unwrap().unwrap();
                println!("{name} {which} {k}: {:.1} s in {:.1?}: {}", phrase.len, t.elapsed(), phrase.notes.iter().map(|n| n.sounds.concat().replace("es_", "").replace("en_", "")).collect::<Vec<_>>().join(" "));
                std::fs::write(out.join(format!("own_{name}_{which}_{k}{how}.flac")), flac::write(48000, &take.left, &take.right, true)).unwrap();
            }
          }
        }
    }
}

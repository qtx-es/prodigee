//! The phrases that are sung aside: which ones there are, and that they sound in
//! their place.

use prodigee_core::analysis::render;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::sung;
use prodigee_core::take::Take;
use serde_json::{Value, json};
use std::sync::Arc;

const SR: f64 = 48000.0;

fn project(params: Value, notes: &[(f32, u8, f32)], text: &str, clip: Value) -> Project {
    let notes: Vec<Value> = notes.iter().map(|(s, p, l)| json!({"step": s, "pitch": p, "len": l, "vel": 0.8})).collect();
    let mut one = json!({"op": "clip", "id": "s", "clip": 1, "start": 16, "len": 64, "notes": notes});
    clip.as_object().unwrap().iter().for_each(|(k, v)| one[k] = v.clone());
    let ops = json!([{"op": "add", "kind": "singer", "id": "s"}, {"op": "set", "id": "s", "params": params}, one, {"op": "sing", "id": "s", "clip": 1, "text": text}]);
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    p
}

/// A step at 120 is an eighth of a second.
const STEP: f64 = 0.125;

#[test]
fn a_song_is_cut_in_phrases() {
    let notes = [(0.0, 60, 4.0), (4.0, 62, 4.0), (8.0, 64, 4.0), (12.0, 62, 4.0), (32.0, 60, 4.0), (32.0, 48, 4.0)];
    let p = project(json!({"voice": "Alba", "oct": 1}), &notes, "la noche - ven", json!({}));
    let all = sung::all(&p);
    assert_eq!(all.len(), 2, "{all:#?}");
    let first = &all[0];
    let said: Vec<String> = first.notes.iter().map(|n| n.sounds.concat().replace("es_", "")).collect();
    assert_eq!(said, ["la", "no", "Ce", "e"]);
    assert_eq!(first.notes.iter().map(|n| (n.pitch, n.held)).collect::<Vec<_>>(), [(72, false), (74, false), (76, false), (74, true)]);
    // the vowel falls on the beat: what is before it comes sooner
    let n = &first.notes[1];
    let starts = first.start + n.at;
    assert!(starts < 4.0 * STEP - 0.04 && starts > 4.0 * STEP - 0.1, "{starts}");
    assert!((first.start + first.notes[3].at - 12.0 * STEP).abs() < 1e-6);
    // of a chord, only one
    assert_eq!((all[1].notes.len(), all[1].notes[0].pitch), (1, 72));
    // English, with the end of the word in the last of its notes
    let p = project(json!({"voice": "June"}), &[(0.0, 60, 4.0), (4.0, 62, 4.0), (8.0, 64, 4.0)], "tonight -", json!({}));
    let said: Vec<String> = sung::all(&p)[0].notes.iter().map(|n| n.sounds.join(" ").replace("en_", "")).collect();
    assert_eq!(said, ["T AH0", "N AY1", "AY1 T"]);
    // live there is nothing to do aside
    assert!(sung::all(&project(json!({"engine": "live"}), &notes, "la", json!({}))).is_empty());
    assert!(sung::all(&project(json!({"voice": "Mine"}), &notes, "la", json!({}))).is_empty());
}

#[test]
fn what_is_sung_sounds_in_its_place() {
    for (extra, places) in [(json!({}), vec![0]), (json!({"cycle": 16, "len": 48}), vec![0, 16, 32])] {
        let p = project(json!({"voice": "Hugo", "level": 0, "turn": 7}), &[(4.0, 60, 4.0)], "a", extra);
        let sketch = render(&p, &Default::default(), SR, 0.0, 80.0, 0.0, &["s"]).tracks.remove("s").unwrap();
        assert!(sketch[0].iter().any(|x| x.abs() > 0.01), "without it, it is sung as it is played");
        let phrase = sung::all(&p).remove(0);
        // a click where the note is
        let mut x = vec![0f32; (phrase.len * 24000.0) as usize];
        x[(phrase.notes[0].at * 24000.0) as usize] = 0.5;
        sung::put(phrase.key, Arc::new(Take::new(24000.0, x.clone(), x)));
        assert_eq!(sung::done(&p), (1, 1));
        let y = render(&p, &Default::default(), SR, 0.0, 80.0, 0.0, &["s"]).tracks.remove("s").unwrap();
        let near: Vec<f64> = (0..4).map(|k| (16 + k * 16 + 4) as f64 * STEP).collect();
        for (k, at) in near.iter().enumerate() {
            let most = y[0][((at - 0.01) * SR) as usize..((at + 0.01) * SR).min(y[0].len() as f64) as usize].iter().fold(0f64, |m, x| m.max(x.abs()));
            assert_eq!(most > 0.1, places.contains(&(k * 16)), "at {at}: {most}");
        }
        let all: f64 = y[0].iter().map(|x| x.abs()).filter(|x| *x > 0.1).count() as f64;
        assert!(all < 12.0 * places.len() as f64, "{all}");
    }
}

/// The demo songs are opened by who does not have the network: what they sing
/// comes with the program, and nothing that no song uses.
#[test]
fn the_demo_songs_bring_what_they_sing() {
    let mut used = std::collections::HashSet::new();
    for song in prodigee_core::songs::SONGS {
        let (p, _) = (song.make)();
        for phrase in sung::all(&p) {
            assert!(prodigee_core::library::file(&format!("sung/{:016x}.flac", phrase.key)).is_some(), "{}: at {:.1} s", song.name, phrase.start);
            used.insert(format!("{:016x}.flac", phrase.key));
        }
    }
    let folder = prodigee_core::library::folders().into_iter().map(|f| f.join("sung")).find(|f| f.exists()).unwrap();
    let left: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|f| !used.contains(f)).collect();
    assert!(left.is_empty(), "nobody sings these: {left:?}");
}

/// One person sings a part and says another: each phrase is sung as the knobs are
/// when it starts, and what was sung before is still the same.
#[test]
fn a_singer_changes_along_the_song() {
    let notes = [(0.0, 60, 4.0), (32.0, 62, 4.0)];
    let mut p = project(json!({"voice": "Knox"}), &notes, "stay stay", json!({}));
    let plain = sung::all(&p);
    let set = |p: &mut Project, op: Value| p.apply(&[serde_json::from_value::<Op>(op).unwrap()]).map(|_| ()).unwrap();
    set(&mut p, json!({"op": "automate", "id": "s", "param": "talk", "points": [{"step": 0, "value": 0}, {"step": 40, "value": 0}, {"step": 40.1, "value": 0.8}]}));
    let said = sung::all(&p);
    assert_eq!((said[0].way.talk, said[1].way.talk), (0.0, 0.8));
    assert!(said[0].key == plain[0].key && said[1].key != plain[1].key);
    // whose voice it is, is said
    assert!(prodigee_core::library::credits(&p).iter().any(|c| c.contains("Extreme Metal Vocals")));
    // and who taught it to shout, only where that is heard
    let shouts = |p: &Project| prodigee_core::library::credits(p).iter().any(|c| c.contains("BERSt"));
    assert!(!shouts(&p) && shouts(&(prodigee_core::songs::SONGS.iter().find(|s| s.name.starts_with("How I")).unwrap().make)().0));
}

/// Another person in a song says the same words, also if they come from another
/// country, and meanwhile there is a sketch in its place.
#[test]
fn who_sings_changes_and_the_words_do_not() {
    let notes = [(0.0, 60, 4.0), (4.0, 62, 4.0), (8.0, 64, 4.0), (12.0, 62, 4.0), (16.0, 60, 4.0)];
    let said = |voice: &str, text: &str| -> String { sung::all(&project(json!({"voice": voice}), &notes, text, json!({})))[0].notes.iter().map(|n| n.sounds.concat()).collect::<Vec<_>>().join(" ") };
    for (text, others) in [("mi corazón y tú", ["Bruno", "Skye", "Cole", "June"]), ("stay with me tonight", ["Alba", "Hugo", "Cole", "Vera"])] {
        let first = said(if text.starts_with("mi") { "Alba" } else { "Skye" }, text);
        for voice in others {
            assert_eq!(said(voice, text), first, "{voice}");
        }
    }
    for voice in ["Vera", "Reed", "Dax", "Raven"] {
        let p = project(json!({"voice": voice, "level": 0, "vibrato": 0}), &[(4.0, 57, 8.0)], "sol", json!({}));
        let phrase = sung::all(&p).remove(0);
        sung::draw(&phrase);
        assert_eq!(sung::done(&p), (1, 0), "a sketch is not the song");
        let y = render(&p, &Default::default(), SR, 0.0, 40.0, 0.0, &["s"]).tracks.remove("s").unwrap();
        let loud = |a: f64, b: f64| (y[0][(a * STEP * SR) as usize..(b * STEP * SR) as usize].iter().map(|x| x * x).sum::<f64>() / ((b - a) * STEP * SR)).sqrt();
        // the s comes before the beat, and there is nothing before it nor after the note
        assert!(loud(21.0, 26.0) > 0.02 && loud(18.8, 19.8) > 0.0005 && loud(4.0, 15.0) < 1e-4 && loud(33.0, 38.0) < 1e-3, "{voice}: {} {} {} {}", loud(21.0, 26.0), loud(18.8, 19.8), loud(4.0, 15.0), loud(33.0, 38.0));
    }
}

/// Who opens a song that is already open does not change what is sounding.
#[test]
fn opening_a_song_does_not_change_what_was_sung() {
    let song = prodigee_core::songs::SONGS.iter().find(|s| s.name == "Slow lightning").unwrap();
    let (p, takes) = (song.make)();
    let sung = || -> Vec<_> { sung::all(&p).iter().map(|q| sung::get(q.key).unwrap()).collect() };
    let before = sung();
    prodigee_core::file::load(&prodigee_core::file::save(&p, &takes).unwrap()).unwrap();
    assert!(!before.is_empty() && before.iter().zip(sung()).all(|(a, b)| Arc::ptr_eq(a, &b)));
}

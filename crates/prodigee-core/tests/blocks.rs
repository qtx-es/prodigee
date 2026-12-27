//! Parts of the song that are written once and placed many times.

use prodigee_core::analysis::render;
use prodigee_core::document::Document;
use prodigee_core::engine::{Engine, Message, Plan};
use prodigee_core::ops::Op;
use prodigee_core::project::{Clip, Content, Point, Project};
use prodigee_core::take::{Take, Takes, used};
use serde_json::{Value, json};
use std::sync::Arc;

fn ops(json: Value) -> Vec<Op> {
    serde_json::from_value(json).unwrap()
}

/// A bass and a tune in a block of a bar, that is twice and a half in the song.
fn song() -> Project {
    let mut p = Project::default();
    p.apply(&ops(json!([
        {"op": "add", "kind": "synth", "id": "bass"}, {"op": "add", "kind": "synth", "id": "tune"},
        {"op": "clip", "id": "tune", "clip": 1, "start": 100, "len": 4, "notes": [{"step": 0, "pitch": 90}]},
        {"op": "block", "block": 1, "name": "Verse", "len": 16}, {"op": "look", "block": 1},
        {"op": "clip", "id": "bass", "clip": 1, "start": 0, "len": 16, "cycle": 4, "notes": [{"step": 0, "pitch": 40, "len": 2}]},
        {"op": "clip", "id": "tune", "clip": 1, "start": 8, "len": 16, "notes": [{"step": 0, "pitch": 60, "len": 6}, {"step": 9, "pitch": 61}]},
        {"op": "automate", "id": "bass", "param": "cutoff", "points": [{"step": 0, "value": 200}, {"step": 16, "value": 2000}]},
        {"op": "look"},
        {"op": "place", "place": 1, "block": 1, "start": 16, "len": 40}
    ]))).unwrap();
    p
}

fn notes(p: &Project, id: &str) -> Vec<(f32, u8, f32)> {
    let mut all: Vec<_> = p.heard().module(id).unwrap().clips.iter().filter(|c| !c.mute).flat_map(|c| prodigee_core::arrange::flat(c).into_iter().map(|n| (c.start + n.step, n.pitch, n.len))).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

fn steps(p: &Project, id: &str) -> Vec<f32> {
    notes(p, id).iter().map(|n| n.0).collect()
}

#[test]
fn a_block_repeats_until_its_place_ends() {
    let mut p = song();
    assert_eq!(steps(&p, "bass"), (4..14).map(|i| i as f32 * 4.0).collect::<Vec<_>>());
    // what is after its end is not heard, and neither is what the place cuts
    assert_eq!(steps(&p, "tune"), [24.0, 40.0, 100.0]);
    assert_eq!(p.end(), 104.0);
    // in the middle of it
    p.apply(&ops(json!([{"op": "place", "place": 1, "offset": 6, "len": 20}]))).unwrap();
    assert_eq!(steps(&p, "bass"), [18.0, 22.0, 26.0, 30.0, 34.0]);
    assert_eq!(notes(&p, "tune")[..2], [(18.0, 60, 6.0), (34.0, 60, 2.0)]);
    // one track stays out, and then all of them
    p.apply(&ops(json!([{"op": "place", "place": 1, "mute": ["bass"]}]))).unwrap();
    assert!(steps(&p, "bass").is_empty() && steps(&p, "tune").len() == 3);
    p.apply(&ops(json!([{"op": "blocks", "on": false}]))).unwrap();
    assert_eq!(steps(&p, "tune"), [100.0]);
}

#[test]
fn the_song_goes_over_its_blocks() {
    let mut p = song();
    // in the middle of the first turn
    p.apply(&ops(json!([{"op": "clip", "id": "bass", "clip": 1, "start": 22, "len": 6, "notes": [{"step": 0, "pitch": 50}]}]))).unwrap();
    let all: Vec<_> = notes(&p, "bass").iter().map(|n| (n.0, n.1)).take(5).collect();
    assert_eq!(all, [(16.0, 40), (20.0, 40), (22.0, 50), (28.0, 40), (32.0, 40)]);
    // the last block to start is the one that sounds
    p.apply(&ops(json!([{"op": "block", "block": 2, "len": 8}, {"op": "place", "place": 2, "block": 2, "start": 32, "len": 8}]))).unwrap();
    assert_eq!(steps(&p, "bass"), [16.0, 20.0, 22.0, 28.0, 40.0, 44.0, 48.0, 52.0]);
    // a curve of the song wins over that of the block
    let cutoff = |p: &Project, step: f32| { let h = p.heard(); let m = h.module("bass").unwrap(); m.at(m.spec().param("cutoff").unwrap(), step) };
    let mut p = song();
    assert!((cutoff(&p, 16.0) - 200.0).abs() < 1.0 && (cutoff(&p, 31.99) - 2000.0).abs() < 10.0 && (cutoff(&p, 32.01) - 200.0).abs() < 2.0, "{} {}", cutoff(&p, 31.99), cutoff(&p, 32.01));
    // cut in the middle, it stays there
    assert!((cutoff(&p, 56.0) - cutoff(&p, 24.0)).abs() < 1.0 && cutoff(&p, 80.0) == cutoff(&p, 56.0));
    p.apply(&[Op::automate("bass", "cutoff", &[Point { step: 0.0, value: 700.0 }], None)]).unwrap();
    assert!((cutoff(&p, 31.0) - 700.0).abs() < 1.0);
}

/// Written in the tracks, it sounds the same to the last bit.
#[test]
fn written_it_sounds_the_same() {
    let p = song();
    let sound = |p: &Project| render(p, &Takes::new(), 48000.0, 0.0, 64.0, 0.5, &["out"]).tracks.remove("out").unwrap();
    let wanted = {
        let mut p = p.clone();
        for id in ["bass", "tune"] {
            p.apply(&ops(json!([{"op": "add", "kind": "channel", "id": format!("{id}_ch")}, {"op": "connect", "from": format!("{id}.out"), "to": format!("{id}_ch.in")}]))).unwrap();
        }
        p
    };
    let first = sound(&wanted);
    assert!(first[0].iter().any(|x| x.abs() > 0.01));
    for places in [vec![], vec![1]] {
        let mut p = wanted.clone();
        p.apply(&p.ops_to_write_blocks(&places)).unwrap();
        assert_eq!(p.blocks_off, places.is_empty());
        assert!(p.module("bass").unwrap().clips.len() == 3);
        assert!(sound(&p) == first, "{places:?}");
    }
}

#[test]
fn a_block_is_edited_as_the_song() {
    let song = song();
    let mut d = Document::new(song.clone(), Takes::new());
    d.note(&ops(json!([{"op": "look", "block": 1}]))).unwrap();
    let p = d.project();
    assert_eq!((p.viewing().unwrap().title().as_str(), p.end(), p.module("bass").unwrap().clips.len()), ("Verse", 16.0, 1));
    // it goes round by itself
    let l = p.heard().looping;
    assert_eq!((l.on, l.start, l.end), (true, 0.0, 16.0));
    assert!(d.undo_label().is_none());
    d.edit("Another note", &ops(json!([{"op": "clip", "id": "tune", "clip": 2, "start": 0, "len": 4, "notes": [{"step": 1, "pitch": 70}]}]))).unwrap();
    assert!(d.edit("Names", &ops(json!([{"op": "markers", "markers": []}]))).is_err());
    d.note(&ops(json!([{"op": "look"}]))).unwrap();
    assert_eq!(steps(d.project(), "tune"), [17.0, 24.0, 33.0, 40.0, 49.0, 100.0]);
    // undone from the song, one sees what is undone
    d.undo();
    assert!(d.project().viewing().is_some());
    d.note(&ops(json!([{"op": "look"}]))).unwrap();
    assert_eq!(*d.project(), song);
    // kept while it is looked at, it opens in the song
    let mut p = song.clone();
    p.apply(&ops(json!([{"op": "look", "block": 1}]))).unwrap();
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), song);
    assert_eq!(*p.whole(), song);
}

#[test]
fn blocks_come_and_go() {
    let mut p = song();
    // a copy, also of the one that is looked at
    p.apply(&ops(json!([{"op": "look", "block": 1}, {"op": "copy_block", "block": 1, "new": 2}, {"op": "look"}, {"op": "place", "place": 1, "block": 2}]))).unwrap();
    assert_eq!(steps(&p, "tune"), [24.0, 40.0, 100.0]);
    // without one of its modules
    p.apply(&ops(json!([{"op": "place", "place": 1, "mute": ["bass", "bass.cutoff", "tune"]}, {"op": "remove", "id": "bass"}]))).unwrap();
    assert_eq!(p.placed[0].mute, ["tune"]);
    assert!(p.blocks.iter().all(|b| !b.tracks.contains_key("bass")));
    p.apply(&ops(json!([{"op": "look", "block": 2}, {"op": "remove_block", "block": 2}]))).unwrap();
    assert!(p.viewing().is_none() && p.placed.is_empty() && p.module("tune").unwrap().clips[0].start == 100.0);
    for bad in [json!([{"op": "look", "block": 33}]), json!([{"op": "place", "place": 1, "block": 9, "start": 0, "len": 4}]), json!([{"op": "block", "block": 1, "len": 0}]), json!([{"op": "unplace", "place": 7}])] {
        assert!(p.apply(&ops(bad)).is_err());
    }
}

#[test]
fn a_part_of_the_song_becomes_a_block() {
    let mut p = Project::default();
    p.apply(&ops(json!([{"op": "add", "kind": "synth", "id": "a"}, {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 64, "cycle": 8, "notes": [{"step": 0, "pitch": 40}, {"step": 6, "pitch": 43, "len": 1}]}]))).unwrap();
    let before = notes(&p, "a");
    p.apply(&p.ops_to_make_block(16.0, 48.0)).unwrap();
    assert_eq!(notes(&p, "a"), before);
    assert_eq!((p.blocks[0].len, p.placed[0].start, p.placed[0].len), (32.0, 16.0, 32.0));
    // cut in two, a hole in the middle, and out again
    p.apply(&p.ops_to_split_place(1, 24.0)).unwrap();
    assert_eq!(notes(&p, "a"), before);
    p.apply(&p.ops_to_open(20.0, 16.0)).unwrap();
    assert_eq!(steps(&p, "a").len(), before.len());
    assert!(steps(&p, "a").iter().all(|s| *s < 20.0 || *s >= 36.0));
    p.apply(&p.ops_to_close(20.0, 36.0)).unwrap();
    assert_eq!(notes(&p, "a"), before);
}

/// A sound that is cut goes on where it was, also where the tempo is another one.
#[test]
fn sound_is_cut_where_it_should() {
    let x = vec![0.1f32; 480_000];
    let takes = Takes::from([("t".to_string(), Arc::new(Take::new(48000.0, x.clone(), x)))]);
    let mut p = Project::default();
    p.apply(&ops(json!([
        {"op": "add", "kind": "audio", "id": "a"}, {"op": "block", "block": 1, "len": 32}, {"op": "look", "block": 1},
        {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 32, "audio": {"take": "t", "offset": 1, "fade_in": 0.1, "fade_out": 0.1}},
        {"op": "look"}, {"op": "place", "place": 1, "block": 1, "start": 0, "len": 32, "offset": 8}, {"op": "tempo", "bpm": 60}
    ]))).unwrap();
    let sounds = |p: &Project| p.heard().module("a").unwrap().clips.iter().map(|c: &Clip| match &c.content { Content::Audio(s) => (c.start, c.len, s.offset, s.fade_in, s.fade_out), _ => unreachable!() }).collect::<Vec<_>>();
    // a step at 60 is a quarter of a second
    assert_eq!(sounds(&p), [(0.0, 24.0, 3.0, 0.0, 0.1), (24.0, 8.0, 1.0, 0.1, 0.0)]);
    // what only a block has is kept with the song
    assert_eq!(used(&p, &takes).count(), 1);
    let (back, kept) = prodigee_core::file::load(&prodigee_core::file::save(&p, &takes).unwrap()).unwrap();
    assert_eq!((back, kept.len()), (p, 1));
}

/// Another track like one has the same in every block, and is silent where that
/// one is, whatever is looked at.
#[test]
fn a_track_is_duplicated_with_what_it_has_in_the_blocks() {
    let mut p = song();
    p.apply(&ops(json!([{"op": "block", "block": 2, "len": 8}, {"op": "place", "place": 2, "block": 1, "start": 60, "len": 16, "mute": ["bass", "tune.cutoff"]}]))).unwrap();
    for view in [None, Some(1), Some(2)] {
        let mut q = p.clone();
        q.apply(&[Op::Look { block: view }]).unwrap();
        if view.is_some() {
            q.apply(&ops(json!([{"op": "loop", "on": true, "start": 2, "end": 6}]))).unwrap();
        }
        for id in ["bass", "tune"] {
            let looping = q.looping;
            q.apply(&q.ops_to_duplicate(id)).unwrap();
            assert_eq!((q.viewing().map(|b| b.block), q.looping), (view, looping));
        }
        q.apply(&[Op::Look { block: None }]).unwrap();
        let new: Vec<String> = q.modules.iter().map(|m| m.id.clone()).filter(|id| p.module(id).is_none()).collect();
        assert_eq!(new.len(), 2);
        for id in new {
            let old = if id.starts_with("bass") { "bass" } else { "tune" };
            assert!(!notes(&q, old).is_empty());
            assert_eq!(notes(&q, &id), notes(&q, old), "{view:?}");
            assert_eq!(q.heard().module(&id).unwrap().lanes, q.heard().module(old).unwrap().lanes);
        }
    }
}

/// What the players do with the notes of the blocks is written once.
#[test]
fn players_are_written_down_with_the_blocks() {
    let mut p = song();
    p.apply(&p.ops_to_insert("arp", "bass")).unwrap();
    p.apply(&ops(json!([{"op": "clip", "id": "bass", "clip": 1, "start": 0, "len": 8, "notes": [{"step": 0, "pitch": 50, "len": 4}]}]))).unwrap();
    let played = |p: &Project| {
        let mut engine = Engine::new(Box::new(Plan::new(p, &Takes::new(), 48000.0, |_| Default::default())), 48000.0);
        engine.handle(Message::Play);
        let mut all = Vec::new();
        while engine.step < 64.0 {
            let start = engine.step;
            engine.step_block(|_, _| {});
            all.extend(engine.notes("bass").iter().filter(|n| n.vel > 0.0).map(|n| (((start + n.at as f64 / 6000.0) * 50.0).round() as i64, n.pitch)));
        }
        all
    };
    let before = played(&p);
    assert!(before.iter().any(|n| n.0 < 400) && before.iter().any(|n| n.0 > 1000), "{before:?}");
    p.apply(&p.ops_to_write_down("bass", &Takes::new()).unwrap()).unwrap();
    assert_eq!(played(&p), before);
    // the other track goes on having the block
    assert_eq!(steps(&p, "tune"), [24.0, 40.0, 100.0]);
}

/// The bars and the names of a MIDI file are of the song; its notes come also to
/// a block.
#[test]
fn a_midi_file_comes_to_a_block() {
    let mut from = Project::default();
    from.apply(&ops(json!([
        {"op": "add", "kind": "synth", "id": "a"}, {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 3, "pitch": 40}]},
        {"op": "meters", "meters": [{"step": 0, "beats": 3, "unit": 4}]}, {"op": "markers", "markers": [{"step": 0, "name": "x"}]}
    ]))).unwrap();
    let file = prodigee_core::smf::read(&prodigee_core::smf::write(&from)).unwrap();
    let mut p = Project::default();
    p.apply(&ops(json!([{"op": "block", "block": 1}, {"op": "look", "block": 1}]))).unwrap();
    p.apply(&p.ops_to_import(&file, 0.0)).unwrap();
    assert_eq!(p.modules.iter().flat_map(|m| &m.clips).count(), 1);
}

/// What was asked for in a block is done there, whatever is looked at later.
#[test]
fn what_takes_a_while_goes_where_it_was_asked() {
    let mut d = Document::new(song(), Takes::new());
    let clip = ops(json!([{"op": "clip", "id": "bass", "clip": 9, "start": 1, "len": 2, "notes": []}]));
    d.within(Some(1), |d| d.edit("x", &clip)).unwrap();
    assert!(d.view().is_none() && d.project().module("bass").unwrap().clip(9).is_none());
    assert!(d.project().block(1).unwrap().tracks["bass"].clips.iter().any(|c| c.clip == 9));
}

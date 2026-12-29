//! What goes before an instrument, and the knobs that the song moves.

use prodigee_core::analysis::render;
use prodigee_core::catalog::{CATALOG, Param, spec};
use prodigee_core::dsp::Noise;
use prodigee_core::engine::{Engine, Message, Plan};
use prodigee_core::modules::player::lit;
use prodigee_core::ops::Op;
use prodigee_core::perform::thin;
use prodigee_core::project::{Loop, Point, Project};
use prodigee_core::take::Takes;
use serde_json::json;
use std::collections::BTreeMap;

const SR: f64 = 48000.0;

fn ops(json: serde_json::Value) -> Vec<Op> {
    serde_json::from_value(json).unwrap()
}

/// A synth with a chord of three notes of 16 steps, and what it is given.
fn song(players: &[(&str, serde_json::Value)], notes: serde_json::Value) -> Project {
    let mut p = Project::default();
    p.apply(&p.ops_to_add("synth")).unwrap();
    p.apply(&ops(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 16, "notes": notes}]))).unwrap();
    for (kind, params) in players {
        p.apply(&p.ops_to_insert(kind, "synth1")).unwrap();
        p.apply(&ops(json!([{"op": "set", "id": format!("{kind}1"), "params": params}]))).unwrap();
    }
    p
}

fn triad() -> serde_json::Value {
    json!([{"step": 0, "pitch": 60, "len": 16, "vel": 0.8}, {"step": 0, "pitch": 64, "len": 16, "vel": 0.8}, {"step": 0, "pitch": 67, "len": 16, "vel": 0.8}])
}

fn engine(p: &Project) -> Engine {
    Engine::new(Box::new(Plan::new(p, &Takes::new(), SR, |_| Default::default())), SR)
}

/// What the synth plays from the start: step, length, pitch and velocity.
fn heard(p: &Project, steps: f64) -> Vec<(f64, f64, u8, f64)> {
    let (all, down) = until(p, steps);
    assert!(down.is_empty(), "these go on: {down:?}");
    all
}

/// The same, and those that did not end yet: where they started and their velocity.
#[allow(clippy::type_complexity)]
fn until(p: &Project, steps: f64) -> (Vec<(f64, f64, u8, f64)>, BTreeMap<u8, (f64, f64)>) {
    let mut engine = engine(p);
    engine.handle(Message::Play);
    let per_sample = p.tempo as f64 / 15.0 / SR;
    let mut down = BTreeMap::new();
    let mut all = Vec::new();
    while engine.step < steps {
        let start = engine.step;
        engine.step_block(|_, _| {});
        for e in engine.notes("synth1") {
            let time = start + e.at as f64 * per_sample;
            if let Some((since, vel)) = down.remove(&e.pitch) {
                all.push((since, (time - since), e.pitch, vel));
            }
            if e.vel > 0.0 {
                down.insert(e.pitch, (time, e.vel));
            }
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    (all, down)
}

/// Those that start in the first 64 steps, of what plays by itself without end.
fn four_bars(p: &Project) -> Vec<(f64, f64, u8, f64)> {
    let (mut all, down) = until(p, 64.2);
    assert!(down.values().all(|d| d.0 > 63.9), "these go on: {down:?}");
    all.retain(|n| n.0 < 63.9);
    all
}

fn pitches(p: &Project) -> Vec<u8> {
    heard(p, 24.0).iter().map(|n| n.2).collect()
}

#[test]
fn an_arpeggio_goes_up_in_time() {
    let p = song(&[("arp", json!({"gate": 0.5}))], triad());
    let notes = heard(&p, 20.0);
    assert_eq!(notes.len(), 16);
    for (i, n) in notes.iter().enumerate() {
        assert!((n.0 - i as f64).abs() < 0.001 && (n.1 - 0.5).abs() < 0.001, "{n:?}");
        assert_eq!(n.2, [60, 64, 67][i % 3]);
    }
    let with = |params: serde_json::Value| pitches(&song(&[("arp", params)], triad()));
    assert_eq!(with(json!({"order": "down"}))[..4], [67, 64, 60, 67]);
    assert_eq!(with(json!({"order": "up down"}))[..5], [60, 64, 67, 64, 60]);
    assert_eq!(with(json!({"octaves": 2}))[..7], [60, 64, 67, 72, 76, 79, 60]);
    assert_eq!(with(json!({"repeat": 2}))[..4], [60, 60, 64, 64]);
    assert_eq!(with(json!({"order": "chord", "rate": "1/4"})).len(), 12);
    assert_eq!(with(json!({"order": "pattern", "s1_notes": "1+3", "s2_notes": "4", "s3_notes": "none", "s4_notes": "2"}))[..4], [60, 67, 72, 64]);
    assert_eq!(with(json!({"length": 4, "s2_on": 0, "s3_move": 12}))[..4], [60, 76, 67, 60]);
    // the steps make their own rhythm, and a tie joins two
    let tied = heard(&song(&[("arp", json!({"length": 4, "s2_tie": 1, "gate": 1}))], triad()), 20.0);
    assert!((tied[0].1 - 2.0).abs() < 0.01 && (tied[1].0 - 2.0).abs() < 0.001, "{:?}", &tied[..2]);
    // by chance, but never twice the same in a row, and always the same song
    let random = with(json!({"order": "random", "octaves": 3}));
    assert!(random.windows(2).all(|w| w[0] != w[1]));
    assert_eq!(random, with(json!({"order": "random", "octaves": 3})));
}

#[test]
fn an_arpeggio_follows_the_swing_of_the_song() {
    let mut p = song(&[("arp", json!({}))], triad());
    p.apply(&ops(json!([{"op": "swing", "amount": 0.5}]))).unwrap();
    let notes = heard(&p, 20.0);
    assert!((notes[1].0 - 1.25).abs() < 0.001 && (notes[2].0 - 2.0).abs() < 0.001, "{:?}", &notes[..3]);
}

#[test]
fn a_key_makes_a_chord_of_its_scale() {
    let with = |params: serde_json::Value, pitch: u8| {
        let p = song(&[("chords", params)], json!([{"step": 0, "pitch": pitch, "len": 4}]));
        heard(&p, 8.0).iter().map(|n| n.2).collect::<Vec<_>>()
    };
    assert_eq!(with(json!({}), 60), [60, 64, 67]);
    assert_eq!(with(json!({}), 62), [62, 65, 69], "the second of C major is minor");
    assert_eq!(with(json!({"voices": 4}), 67), [67, 71, 74, 77]);
    assert_eq!(with(json!({"key": "A", "scale": "minor"}), 69), [69, 72, 76]);
    assert_eq!(with(json!({"chord": 0}), 61), [60], "a tie goes to the lower one");
    assert_eq!(with(json!({"wrong": "remove"}), 61), Vec::<u8>::new());
    assert_eq!(with(json!({"wrong": "leave", "chord": 0}), 61), [61]);
    assert_eq!(with(json!({"inversion": 1}), 60), [64, 67, 72]);
    assert_eq!(with(json!({"open": 1}), 60), [60, 67, 76]);
    assert_eq!(with(json!({"alter": 1}), 60), [60, 63, 67]);
    assert_eq!(with(json!({"alter": 1}), 62), [62, 66, 69]);
    assert_eq!(with(json!({"bass": 1, "top": 1}), 60), [48, 60, 64, 67, 72]);
    assert_eq!(with(json!({"color": 1}), 60), [60, 64, 67, 74], "the ninth");
    assert_eq!(with(json!({"scale": "custom", "chord": 0, "c2": 0, "c4": 0}), 62), [60]);
    assert_eq!(with(json!({"scale": "chromatic"}), 61), [61, 65, 68]);
    // the chords move little: from C to F, the C stays
    let p = song(&[("chords", json!({"lead": 1}))], json!([{"step": 0, "pitch": 60, "len": 4}, {"step": 4, "pitch": 65, "len": 4}]));
    assert_eq!(heard(&p, 10.0)[3..].iter().map(|n| n.2).collect::<Vec<_>>(), [60, 65, 69]);
    let p = song(&[("chords", json!({"strum": 50}))], json!([{"step": 0, "pitch": 60, "len": 4}]));
    let strum = heard(&p, 8.0);
    assert!((strum[1].0 - 0.4).abs() < 0.01 && (strum[2].0 - 0.8).abs() < 0.01, "{strum:?}");
}

#[test]
fn repeats_change_their_pitch_and_their_velocity() {
    let p = song(&[("note_echo", json!({"sync": "1/8", "repeats": 3, "decay": 0.5, "pitch": 12}))], json!([{"step": 0, "pitch": 48, "len": 1, "vel": 0.8}]));
    let notes = heard(&p, 20.0);
    assert_eq!(notes.iter().map(|n| n.2).collect::<Vec<_>>(), [48, 60, 72, 84]);
    for (i, n) in notes.iter().enumerate() {
        assert!((n.0 - 2.0 * i as f64).abs() < 0.001 && (n.1 - 1.0).abs() < 0.001 && (n.3 - 0.8 * 0.5f64.powi(i as i32)).abs() < 0.001, "{n:?}");
    }
}

#[test]
fn the_tool_chooses_and_changes() {
    let with = |params: serde_json::Value| heard(&song(&[("note_tool", params)], triad()), 24.0);
    let keys = |params| with(params).iter().map(|n| n.2).collect::<Vec<_>>();
    assert_eq!(keys(json!({"limit": 1, "keep": "the lowest"})), [60]);
    assert_eq!(*keys(json!({"limit": 1, "keep": "the highest"})).last().unwrap(), 67);
    assert_eq!(keys(json!({"low": 62, "octave": -1})), [52, 55]);
    assert_eq!(keys(json!({"low": 62, "octave": -1, "outside": "pass"})), [52, 55, 60]);
    assert!(with(json!({"length": "always", "steps": 0.5, "vel_scale": 0, "vel_add": 0.3})).iter().all(|n| (n.1 - 0.5).abs() < 0.001 && (n.3 - 0.3).abs() < 0.001));
    let short = song(&[("note_tool", json!({"length": "at least", "steps": 3}))], json!([{"step": 0, "pitch": 60, "len": 1}, {"step": 4, "pitch": 62, "len": 5}]));
    let lengths: Vec<f64> = heard(&short, 24.0).iter().map(|n| n.1).collect();
    assert!((lengths[0] - 3.0).abs() < 0.001 && (lengths[1] - 5.0).abs() < 0.001, "{lengths:?}");
}

#[test]
fn chance_is_fair_and_repeats_itself() {
    let row: Vec<_> = (0..512).map(|i| json!({"step": i as f64 * 0.25, "pitch": 60, "len": 0.2})).collect();
    let mut p = song(&[("chance", json!({"play": 0.6, "velocity": 0.5, "late": 5}))], json!([]));
    p.apply(&ops(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 128, "notes": row}]))).unwrap();
    let notes = heard(&p, 130.0);
    assert!((250..365).contains(&notes.len()), "{} of 512", notes.len());
    assert_eq!(notes, heard(&p, 130.0));
    p.apply(&ops(json!([{"op": "set", "id": "chance1", "params": {"seed": 2}}]))).unwrap();
    assert_ne!(notes, heard(&p, 130.0));
    p.apply(&ops(json!([{"op": "set", "id": "chance1", "params": {"play": 1, "late": 0, "turns": 4, "t2": 1}}]))).unwrap();
    assert_eq!(heard(&p, 130.0).len(), 256);
}

#[test]
fn a_drummer_plays_alone_or_while_a_key_is_held() {
    let kicks = |p: &Project| heard(p, 38.9).iter().filter(|n| n.2 == 36).map(|n| n.0.round() as i32).collect::<Vec<_>>();
    let mut p = song(&[("drummer", json!({"x": 0, "y": 0, "chaos": 0}))], json!([]));
    p.apply(&ops(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 40, "notes": []}, {"op": "loop", "on": false, "start": 0, "end": 16}]))).unwrap();
    // what it starts it also ends, so it has to be stopped to count them
    p.apply(&ops(json!([{"op": "set", "id": "drummer1", "params": {"rate": "1/16"}}]))).unwrap();
    assert_eq!(kicks(&p)[..4], [0, 4, 8, 12]);
    let mut held = song(&[("drummer", json!({"x": 0, "y": 0, "chaos": 0, "plays": "while a key is held"}))], json!([]));
    held.apply(&ops(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 8, "len": 8, "notes": [{"step": 0, "pitch": 60, "len": 8}]}]))).unwrap();
    assert_eq!(kicks(&held), [8, 12]);
}

#[test]
fn whatever_happens_no_note_is_left_sounding() {
    std::thread::scope(|scope| {
        for seed in 0..6 {
            scope.spawn(move || whatever_happens(4242 + seed));
        }
    });
}

fn whatever_happens(seed: u32) {
    let players: Vec<_> = CATALOG.iter().filter(|s| s.player()).collect();
    assert_eq!(players.len(), 14);
    let mut dice = Noise::new(seed);
    let mut dice = move |n: usize| ((dice.tick() * 0.5 + 0.5) * n as f64) as usize % n;
    for round in 0..12 {
        let mut p = song(&[], json!([]));
        for _ in 0..1 + dice(3) {
            let s = players[dice(players.len())];
            let add = p.ops_to_insert(s.kind, "synth1");
            p.apply(&add).unwrap();
            let Op::Add { id, .. } = &add[0] else { panic!() };
            if !s.presets().is_empty() && dice(3) > 0 {
                p.apply(&[Op::Preset { id: id.clone(), name: s.presets()[dice(s.presets().len())].name.into() }]).unwrap();
            }
            for q in s.params.iter().filter(|q| q.key != "on") {
                if dice(4) == 0 {
                    p.apply(&[Op::set(id, q.key, q.from_knob(dice(101) as f32 / 100.0))]).unwrap();
                }
            }
        }
        let notes: Vec<_> = (0..40).map(|_| json!({"step": dice(64) as f64 * 0.25, "pitch": 30 + dice(60), "len": 0.1 + dice(20) as f64 * 0.3, "vel": 0.1 + dice(9) as f64 * 0.1})).collect();
        p.apply(&ops(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 16, "cycle": 16, "notes": notes}, {"op": "loop", "on": true, "start": 1, "end": 7.3}]))).unwrap();
        let mut engine = engine(&p);
        engine.handle(Message::Play);
        let mut down = [false; 128];
        let mut started = 0;
        let mut listen = |engine: &mut Engine, blocks: usize| {
            for _ in 0..blocks {
                engine.step_block(|_, _| {});
                let mut last = 0;
                for e in engine.notes("synth1") {
                    assert!(e.at >= last && e.at < 64, "round {round}: {e:?} after {last}");
                    last = e.at;
                    started += (e.vel > 0.0) as usize;
                    down[e.pitch as usize] = e.vel > 0.0;
                }
            }
            down.iter().filter(|d| **d).count()
        };
        listen(&mut engine, 700);
        for _ in 0..6 {
            // it is changed while it plays
            let ids: Vec<String> = p.players("synth1").iter().map(|m| m.id.clone()).collect();
            let some = (!ids.is_empty()).then(|| ids[dice(ids.len())].clone());
            let change = match (dice(5), some) {
                (0, Some(id)) => p.ops_to_remove(&id),
                (1, Some(id)) => p.ops_to_play_sooner(&id),
                (2 | 3, Some(id)) => vec![Op::set(&id, "on", dice(2) as f32)],
                _ => p.ops_to_insert(players[dice(players.len())].kind, "synth1"),
            };
            p.apply(&change).unwrap_or_else(|e| panic!("{e}: {change:?}"));
            engine.handle(Message::Plan(Box::new(Plan::new(&p, &Takes::new(), SR, |_| Default::default()))));
            listen(&mut engine, 150);
        }
        engine.handle(Message::Stop);
        // the longest echo: 16 repeats of four bars would be minutes
        let mut left = listen(&mut engine, 4000);
        for _ in 0..60 {
            if left == 0 {
                break;
            }
            left = listen(&mut engine, 8000);
        }
        assert_eq!(left, 0, "round {round} of {seed}: {:?}", p.players("synth1").iter().map(|m| (&m.kind, &m.params)).collect::<Vec<_>>());
        assert!(started > 0 || round > 0);
    }
}

#[test]
fn keys_go_through_the_players_with_the_song_stopped() {
    let p = song(&[("arp", json!({})), ("note_echo", json!({"repeats": 0}))], json!([]));
    let mut engine = engine(&p);
    let node = Plan::new(&p, &Takes::new(), SR, |_| Default::default()).find("synth1").unwrap();
    for pitch in [60, 67] {
        engine.handle(Message::Key { node, tag: 0, pitch, vel: 0.9 });
    }
    let mut played = Vec::new();
    let mut run = |engine: &mut Engine, blocks: usize| {
        let mut n = Vec::new();
        for _ in 0..blocks {
            engine.step_block(|_, _| {});
            n.extend(engine.notes("synth1").iter().filter(|e| e.vel > 0.0).map(|e| e.pitch));
        }
        played.extend(n.clone());
        n
    };
    // four sixteenths at 120
    assert_eq!(run(&mut engine, 370), [60, 67, 60, 67]);
    for pitch in [60, 67] {
        engine.handle(Message::Key { node, tag: 0, pitch, vel: 0.0 });
    }
    assert!(run(&mut engine, 400).is_empty());
}

#[test]
fn players_can_be_moved_and_taken_away() {
    let mut p = song(&[("chords", json!({})), ("arp", json!({})), ("chance", json!({}))], triad());
    let order = |p: &Project| p.players("synth1").iter().map(|m| m.kind.clone()).collect::<Vec<_>>();
    assert_eq!(order(&p), ["chords", "arp", "chance"]);
    let places = |p: &Project| p.modules.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    assert_eq!(places(&p)[places(&p).iter().position(|m| m == "chords1").unwrap()..][..4], ["chords1", "arp1", "chance1", "synth1"]);
    assert_eq!(p.channel_of("chords1").unwrap().id, "synth1_ch");
    p.apply(&p.ops_to_play_sooner("chance1")).unwrap();
    assert_eq!(order(&p), ["chords", "chance", "arp"]);
    p.apply(&p.ops_to_play_sooner("chance1")).unwrap();
    assert_eq!(order(&p), ["chance", "chords", "arp"]);
    assert!(p.ops_to_play_sooner("chance1").is_empty());
    p.apply(&p.ops_to_remove("chords1")).unwrap();
    assert_eq!(order(&p), ["chance", "arp"]);
    let circle = p.apply(&ops(json!([{"op": "connect", "from": "arp1.notes", "to": "chance1.notes"}])));
    assert!(circle.unwrap_err().contains("circles"));
    let round = Project::from_json(&p.to_json()).unwrap();
    assert_eq!(round, p);
    p.apply(&p.ops_to_remove("synth1")).unwrap();
    assert_eq!(p.modules.len(), 1, "{:?}", places(&p));
}

#[test]
fn what_the_players_make_can_be_written_in_the_clip() {
    for swing in [0.0, 0.4] {
        let mut p = song(&[("chords", json!({"voices": 4})), ("arp", json!({"order": "random", "octaves": 2, "gate": 0.6}))], json!([{"step": 0, "pitch": 60, "len": 8}, {"step": 8, "pitch": 65, "len": 8}]));
        p.apply(&ops(json!([{"op": "swing", "amount": swing}, {"op": "copy_clip", "id": "synth1", "clip": 1, "new": 2, "start": 32}]))).unwrap();
        let before = heard(&p, 60.0);
        assert_eq!(before.len(), 32);
        let write = p.ops_to_write_down("synth1", &Takes::new()).unwrap();
        p.apply(&write).unwrap();
        assert!(p.players("synth1").iter().all(|m| m.params["on"] == 0.0));
        let after = heard(&p, 60.0);
        assert_eq!(before.len(), after.len());
        for (a, b) in before.iter().zip(&after) {
            assert!((a.0 - b.0).abs() < 0.004 && (a.1 - b.1).abs() < 0.01 && a.2 == b.2 && (a.3 - b.3).abs() < 0.001, "{a:?} {b:?}");
        }
    }
    let mut p = song(&[("drummer", json!({}))], json!([]));
    p.apply(&ops(json!([{"op": "remove_clip", "id": "synth1", "clip": 1}, {"op": "loop", "on": true, "start": 16, "end": 48}]))).unwrap();
    p.apply(&p.ops_to_write_down("synth1", &Takes::new()).unwrap()).unwrap();
    let clip = &p.module("synth1").unwrap().clips[0];
    assert_eq!((clip.start, clip.len), (16.0, 32.0));
}

fn level(p: &Project, from: f64, steps: f64) -> f64 {
    let r = render(p, &Takes::new(), SR, 0.0, (from + steps) as f32, 0.0, &["out"]);
    let x = &r.tracks["out"][0][(from * SR / 8.0) as usize..];
    (x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).sqrt()
}

#[test]
fn the_song_moves_the_knobs() {
    let mut p = song(&[], json!([{"step": 0, "pitch": 60, "len": 64}]));
    p.apply(&ops(json!([
        {"op": "clip", "id": "synth1", "clip": 1, "len": 64},
        {"op": "set", "id": "synth1", "params": {"detune": 0, "a_decay": 0.01, "f_decay": 0.01}},
        {"op": "automate", "id": "synth1_ch", "param": "level", "points": [{"step": 0, "value": -60}, {"step": 32, "value": 0}]},
        {"op": "automate", "id": "synth1_ch", "param": "mute", "points": [{"step": 48, "value": "on"}, {"step": 0, "value": "off"}]}
    ]))).unwrap();
    let ch = p.module("synth1_ch").unwrap();
    let get = |key: &str, at: f32| ch.at(ch.spec().param(key).unwrap(), at);
    assert_eq!((get("level", 16.0), get("level", 50.0), get("mute", 47.9), get("mute", 48.0)), (-30.0, 0.0, 0.0, 1.0));
    let (start, middle, loud, muted) = (level(&p, 0.0, 0.5), level(&p, 16.0, 1.0), level(&p, 40.0, 1.0), level(&p, 52.0, 4.0));
    assert!(start < 0.002 * loud, "it starts silent: {start} {loud}");
    assert!((20.0 * (loud / middle).log10() - 29.0).abs() < 1.6, "{}", 20.0 * (loud / middle).log10());
    assert!(muted < 1e-5, "{muted}");
    // a part of it changes, and the rest stays
    p.apply(&ops(json!([{"op": "automate", "id": "synth1_ch", "param": "level", "from": 8, "to": 40, "points": [{"step": 8, "value": -10}, {"step": 20, "value": -5}]}]))).unwrap();
    assert_eq!(p.module("synth1_ch").unwrap().lanes["level"].iter().map(|x| x.step).collect::<Vec<_>>(), [0.0, 8.0, 20.0]);
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    p.apply(&ops(json!([{"op": "automate", "id": "synth1_ch", "param": "level", "points": []}]))).unwrap();
    assert!(!p.module("synth1_ch").unwrap().lanes.contains_key("level"));
    let e = p.apply(&ops(json!([{"op": "automate", "id": "synth1_ch", "param": "nothing", "points": []}]))).unwrap_err();
    assert!(e.contains("no parameter"), "{e}");
}

#[test]
fn a_knob_that_changes_the_delay_does_not_move_with_the_song() {
    let equalizer = spec("equalizer").unwrap();
    let movable = |key: &str| equalizer.movable(equalizer.param(key).unwrap());
    assert!(!movable("phase") && movable("b1_freq") && movable("b3_on") && movable("level"));
    let moving: usize = CATALOG.iter().map(|s| s.params.iter().filter(|p| s.movable(p)).count()).sum();
    let all: usize = CATALOG.iter().map(|s| s.params.len()).sum();
    println!("{moving} of {all} knobs can be moved by the song");
    assert!(moving > all * 9 / 10);
}

#[test]
fn a_hand_wins_until_the_song_starts_again() {
    let mut p = song(&[], json!([{"step": 0, "pitch": 60, "len": 16}]));
    p.apply(&ops(json!([{"op": "automate", "id": "synth1_ch", "param": "level", "points": [{"step": 0, "value": -60}]}]))).unwrap();
    let plan = Plan::new(&p, &Takes::new(), SR, |_| Default::default());
    let node = plan.find("synth1_ch").unwrap();
    let param = spec("channel").unwrap().params.iter().position(|q| q.key == "level").unwrap();
    let mut engine = Engine::new(Box::new(plan), SR);
    let peak = |engine: &mut Engine| {
        let mut top = 0f64;
        for i in 0..100 {
            engine.step_block(|id, s| if id == "synth1_ch" && i > 60 { top = s.l.iter().fold(top, |m, x| m.max(x.abs())) });
        }
        top
    };
    engine.handle(Message::Play);
    assert!(peak(&mut engine) < 0.001);
    engine.handle(Message::Param { node, param, value: 0.0 });
    assert!(peak(&mut engine) > 0.05);
    // another change of the project does not take it from the hand
    engine.handle(Message::Plan(Box::new(Plan::new(&p, &Takes::new(), SR, |_| Default::default()))));
    assert!(peak(&mut engine) > 0.05);
    engine.handle(Message::Seek(0.0));
    engine.handle(Message::Loop(Loop::default()));
    assert!(peak(&mut engine) < 0.001);
}

#[test]
fn a_movement_keeps_only_the_points_that_say_something() {
    let p: &Param = spec("channel").unwrap().param("level").unwrap();
    let line: Vec<Point> = (0..200).map(|i| Point { step: i as f32 * 0.1, value: if i < 100 { -40.0 + i as f32 * 0.3 } else { -10.0 } }).collect();
    let kept = thin(&line, p);
    assert!(kept.len() <= 5, "{}", kept.len());
    let mut song = song(&[], json!([]));
    song.apply(&ops(json!([{"op": "automate", "id": "synth1_ch", "param": "level", "points": [{"step": 0, "value": 0}, {"step": 100, "value": 0}]}]))).unwrap();
    song.apply(&song.ops_to_move("synth1_ch", "level", &line)).unwrap();
    let ch = song.module("synth1_ch").unwrap();
    let at = |step: f32| ch.at(p, step);
    assert!((at(5.0) + 25.0).abs() < 0.5 && (at(15.0) + 10.0).abs() < 0.5 && at(30.0).abs() < 0.01, "{} {} {}", at(5.0), at(15.0), at(30.0));
}

#[test]
fn a_controller_is_kept_with_the_song() {
    let mut p = song(&[], json!([]));
    p.apply(&ops(json!([{"op": "control", "id": "synth1", "param": "cutoff", "cc": 74, "from": 0.2, "to": 0.9, "mode": "pick_up"}]))).unwrap();
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    assert_eq!(p.control("synth1", "cutoff").unwrap().cc, 74);
    assert!(p.apply(&ops(json!([{"op": "control", "id": "synth1", "param": "nope", "cc": 74}]))).is_err());
    p.apply(&p.ops_to_remove("synth1")).unwrap();
    assert!(p.controls.is_empty());
}

#[test]
fn the_screens_know_which_keys_are_down() {
    let mut said = [0.0; 32];
    said[3] = 4096.0 + 1.0;
    assert!(lit(&said, 60) && lit(&said, 48) && !lit(&said, 61));
}

/// The odd steps are those of the song, also for a clip that starts in one of
/// them or whose turns last an odd number of steps.
#[test]
fn the_swing_is_that_of_the_song() {
    for (start, cycle) in [(0, 4), (1, 4), (0, 3), (3, 5), (0, 1)] {
        let mut p = song(&[], json!([]));
        p.apply(&ops(json!([{"op": "swing", "amount": 0.5}, {"op": "clip", "id": "synth1", "clip": 1, "start": start, "len": 30, "cycle": cycle, "notes": (0..cycle).map(|s| json!({"step": s, "pitch": 60 + s, "len": 0.5})).collect::<Vec<_>>()}]))).unwrap();
        let all = heard(&p, 40.0);
        assert_eq!(all.len(), 30, "{start} {cycle}");
        for (i, n) in all.iter().enumerate() {
            let step = start as f64 + i as f64;
            let wanted = step + if step % 2.0 == 1.0 { 0.25 } else { 0.0 };
            assert!((n.0 - wanted).abs() < 0.02, "{start} {cycle}: {} {wanted}", n.0);
        }
    }
}

/// The song is of 40 steps without a loop, and nothing is written in it.
fn alone(kind: &str, params: serde_json::Value) -> Project {
    let mut p = song(&[(kind, params)], json!([]));
    p.apply(&ops(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 64, "notes": []}, {"op": "loop", "on": false, "start": 0, "end": 16}]))).unwrap();
    p
}

/// Those that start before a step, as step and pitch.
fn starts(p: &Project, before: f64) -> Vec<(i32, u8)> {
    four_bars(p).iter().filter(|n| n.0 < before - 0.01).map(|n| (n.0.round() as i32, n.2)).collect()
}

#[test]
fn chords_come_one_after_another() {
    let p = alone("progress", json!({"human": 0, "bass": 0, "c1": "I", "c2": "VI", "c3": "IV", "c4": "V", "c1_kind": "seventh", "c4_change": "dominant", "gate": 0.9}));
    let notes = starts(&p, 64.0);
    let at = |step: i32| { let mut n: Vec<u8> = notes.iter().filter(|n| n.0 == step).map(|n| n.1 % 12).collect(); n.sort_unstable(); n };
    assert_eq!([at(0), at(16), at(32), at(48)], [vec![0, 4, 7, 11], vec![0, 4, 9], vec![0, 5, 9], vec![2, 5, 7, 11]]);
    // the hands hardly move
    assert!(notes.iter().all(|n| (50..72).contains(&n.1)), "{notes:?}");
    // and in D it is the same, higher
    let q = alone("progress", json!({"human": 0, "bass": 0, "key": "D", "c4": "silence"}));
    assert_eq!(starts(&q, 1.0).iter().map(|n| n.1 % 12).collect::<std::collections::BTreeSet<_>>(), [2, 6, 9].into());
    assert!(starts(&q, 64.0).iter().all(|n| n.0 < 48));
}

#[test]
fn chords_have_their_names_and_go_somewhere() {
    use prodigee_core::modules::progress::{name, next};
    let named = |params: serde_json::Value| {
        let p = alone("progress", params);
        let m = p.module("progress1").unwrap();
        let values: Vec<f64> = m.spec().params.iter().map(|q| m.get(q) as f64).collect();
        (0..4).map(|k| name(&values, k)).collect::<Vec<_>>()
    };
    assert_eq!(named(json!({})), ["C", "Am", "F", "G"]);
    assert_eq!(named(json!({"c1_kind": "seventh", "c2_kind": "ninth", "c3_kind": "sus 2", "c4_kind": "seventh"})), ["Cmaj7", "Am9", "Fsus2", "G7"]);
    assert_eq!(named(json!({"c1": "VII", "c2": "VII", "c2_kind": "seventh", "c3_kind": "fifth", "c4_change": "minor"})), ["Bdim", "Bm7b5", "F5", "Gm"]);
    for scale in 0..10 {
        for mood in 0..6 {
            for from in 0..7 {
                let goes = next(scale, mood, from);
                assert!(goes.iter().all(|x| (0.0..=1.0).contains(x)) && goes.contains(&1.0));
                // it is not told to stay where it is
                assert!(goes[from] < 0.7, "{scale} {mood} {from}: {goes:?}");
            }
        }
    }
}

#[test]
fn the_bass_follows_the_chords() {
    // F minor, and then G major without its root below
    let notes = json!([{"step": 0, "pitch": 53, "len": 16}, {"step": 0, "pitch": 56, "len": 16}, {"step": 0, "pitch": 60, "len": 16}]);
    let p = song(&[("low_line", json!({"style": "walks", "pass": 0, "jump": 0, "busy": 0.6, "fill": "never", "low": 28}))], notes);
    let line = starts(&p, 12.0);
    assert_eq!(line, [(0, 29), (4, 32), (8, 36)], "root, third and fifth of the chord");
    // after the chords that come by themselves, none is lost and it is one voice
    for style in 0..12 {
        let mut p = alone("low_line", json!({"style": style, "busy": 1}));
        p.apply(&p.ops_to_insert("progress", "synth1")).unwrap();
        p.apply(&p.ops_to_play_sooner("progress1")).unwrap();
        assert_eq!(p.players("synth1").iter().map(|m| m.kind.as_str()).collect::<Vec<_>>(), ["progress", "low_line"]);
        let all = four_bars(&p);
        let bars: std::collections::BTreeSet<i32> = all.iter().map(|n| n.0 as i32 / 16).collect();
        assert!(bars.len() >= 4, "style {style}: {bars:?}");
        for two in all.windows(2) {
            assert!(two[0].0 + two[0].1 <= two[1].0 + 0.1, "style {style}: {two:?}");
        }
        assert!(all.iter().all(|n| (28..66).contains(&n.2)), "style {style}: {all:?}");
    }
}

#[test]
fn what_repeats_changes_and_goes_back() {
    let notes: Vec<_> = (0..64).map(|i| json!({"step": i, "pitch": 60 + (i % 16) % 5 * 2, "len": 0.5, "vel": 0.8})).collect();
    let with = |params: serde_json::Value| {
        let mut p = song(&[("mutator", params)], json!([]));
        p.apply(&ops(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 64, "notes": notes}, {"op": "loop", "on": false, "start": 0, "end": 16}]))).unwrap();
        let all = starts(&p, 64.0);
        (0..4).map(|bar| all.iter().filter(|n| n.0 / 16 == bar).map(|n| (n.0 % 16, n.1)).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    let same = with(json!({"change": 0}));
    assert!(same.iter().all(|bar| bar.len() == 16 && *bar == same[0]));
    let some = with(json!({"change": 0.5, "back": "2 turns", "rest": 0.5}));
    assert_eq!([&some[0], &some[2]], [&same[0], &same[0]], "it goes back to how it was");
    assert!(some[1] != same[0] && some[1] == some[3]);
    // it goes further each time
    let far = with(json!({"change": 0.4, "back": "never", "octave": 0, "rest": 0, "more": 0, "twice": 0, "vel": 0, "scale": "major", "firm": 0}));
    let changes: Vec<usize> = far.iter().map(|bar| bar.iter().zip(&same[0]).filter(|(a, b)| a != b).count()).collect();
    assert!(changes[0] == 0 && changes[1] > 0 && changes[3] > changes[1], "{changes:?}");
    assert!(far[1..].iter().flatten().zip(same.iter().flatten().cycle()).all(|(n, was)| n.1 == was.1 || [0, 2, 4, 5, 7, 9, 11].contains(&(n.1 % 12))));
}

#[test]
fn four_minds_go_each_at_its_pace() {
    let p = alone("four_minds", json!({"human": 0, "scale": "chromatic",
        "m1_rate": "1/8", "m1_steps": 8, "m1_hits": 3, "m1_way": "stays", "m1_low": 60,
        "m2_rate": "1/16", "m2_steps": 5, "m2_hits": 1, "m2_way": "up", "m2_low": 72, "m2_range": 3, "m2_turn": 0}));
    let all = starts(&p, 32.0);
    let of = |low: u8, high: u8| all.iter().filter(|n| (low..high).contains(&n.1)).cloned().collect::<Vec<_>>();
    // three in eight, as even as can be
    assert_eq!(of(60, 61), [0, 6, 12, 16, 22, 28].map(|s| (s, 60)));
    assert_eq!(of(72, 80), [(0, 72), (5, 73), (10, 74), (15, 72), (20, 73), (25, 74), (30, 72)]);
    // of what is held, nothing else
    let mut held = song(&[("four_minds", json!({"held": 1, "plays": "while a key is held", "m3_on": 1, "m4_on": 1}))], triad());
    held.apply(&ops(json!([{"op": "loop", "on": false, "start": 0, "end": 16}]))).unwrap();
    let notes = pitches(&held);
    assert!(notes.len() > 8 && notes.iter().all(|n| [0, 4, 7].contains(&(n % 12))), "{notes:?}");
}

#[test]
fn a_step_has_several_notes() {
    let none = json!({"a_s1": 0, "a_s4": 0, "a_s7": 0, "a_s9": 0, "a_s12": 0, "a_s15": 0});
    let with = |more: serde_json::Value| {
        let mut params = none.clone();
        params.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        alone("stacked", params)
    };
    let p = with(json!({"key": "C", "scale": "major", "low": 48, "a_s1": 1 + 4 + 16, "a_s5": 32768, "a_l5": 4, "gate": 0.5, "a_s9": 1, "a_r9": 4, "a_s13": 1, "a_c13": 0}));
    let all: Vec<_> = four_bars(&p).into_iter().filter(|n| n.0 < 15.9).collect();
    let near = |a: f64, b: f64| (a - b).abs() < 0.02;
    assert_eq!(all.iter().map(|n| n.2).collect::<Vec<_>>(), [48, 52, 55, 74, 48, 48, 48, 48]);
    assert!(near(all[3].0, 4.0) && near(all[3].1, 2.0), "{:?}", all[3]);
    assert!((0..4).all(|k| near(all[4 + k].0, 8.0 + k as f64 * 0.25)), "{all:?}");
}

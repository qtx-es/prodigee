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
    assert!(down.is_empty(), "these go on: {down:?}");
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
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
    assert_eq!(players.len(), 9);
    let mut dice = Noise::new(seed);
    let mut dice = move |n: usize| ((dice.tick() * 0.5 + 0.5) * n as f64) as usize % n;
    for round in 0..12 {
        let mut p = song(&[], json!([]));
        for _ in 0..1 + dice(3) {
            let s = players[dice(players.len())];
            let add = p.ops_to_insert(s.kind, "synth1");
            p.apply(&add).unwrap();
            let Op::Add { id, .. } = &add[0] else { panic!() };
            if !s.presets.is_empty() && dice(3) > 0 {
                p.apply(&[Op::Preset { id: id.clone(), name: s.presets[dice(s.presets.len())].name.into() }]).unwrap();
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

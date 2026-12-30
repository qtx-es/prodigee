//! Somebody who plays the recorded guitar: the network that says how.
//!
//! And to hear it: `HAND=folder cargo test --release -p prodigee-core --test hand -- --ignored`
//! leaves parts of the demo songs, with the dice of always and with the network.

use prodigee_core::analysis::render;
use prodigee_core::modules::hand::{FILE, Net, SAID, SEEN, WAYS, Played, Written, asks, play, seen};
use prodigee_core::ops::Op;
use prodigee_core::project::{Content, Note, Project};
use prodigee_core::songs::SONGS;
use prodigee_core::take::Takes;
use prodigee_core::wav::{self, Format};
use serde_json::{Value, json};
use std::path::Path;

fn ops(list: Vec<Value>) -> Vec<Op> {
    serde_json::from_value(Value::Array(list)).unwrap()
}

/// A riff of fifths and single notes, two bars that repeat or are written `times` times.
fn project(person: f64, more: Value, cycle: bool) -> Project {
    let notes: Vec<Value> = (0..if cycle { 1 } else { 4 }).flat_map(|k| {
        (0..16).flat_map(move |i| {
            let (step, root) = (k as f64 * 32.0 + i as f64 * 2.0, 40 + [0, 3, 5, 7][i / 4 % 4]);
            let tones: &[i32] = if i % 4 == 0 { &[0, 7, 12] } else { &[0] };
            tones.iter().map(move |t| json!({"step": step, "pitch": root + t, "len": 1.7, "vel": 0.8})).collect::<Vec<_>>()
        })
    }).collect();
    let mut p = Project::default();
    let clip = if cycle { json!({"op": "clip", "id": "g", "clip": 1, "start": 0, "len": 128, "cycle": 32, "notes": notes}) } else { json!({"op": "clip", "id": "g", "clip": 1, "start": 0, "len": 128, "notes": notes}) };
    p.apply(&ops(vec![json!({"op": "tempo", "bpm": 120}), json!({"op": "add", "kind": "real_guitar", "id": "g"}), json!({"op": "set", "id": "g", "params": {"person": person}}), json!({"op": "set", "id": "g", "params": more}), clip])).unwrap();
    p
}

fn sound(p: &Project, from: f32, steps: f32) -> [Vec<f64>; 2] {
    render(p, &Takes::new(), 48000.0, from, steps, 0.0, &["g"]).tracks.remove("g").unwrap()
}

fn played(p: &Project) -> Vec<Played> {
    let m = p.modules.iter().find(|m| m.id == "g").unwrap();
    let clips: Vec<(f64, Vec<Note>)> = m.clips.iter().map(|c| (c.start as f64, if let Content::Notes(n) = &c.content { n.clone() } else { Vec::new() })).collect();
    play(m, &clips, &p.time()).into_iter().flatten().flatten().collect()
}

#[test]
fn it_says_the_same_as_where_it_learnt() {
    let case: Value = serde_json::from_str(include_str!("hand.json")).unwrap();
    let net = Net::read(&prodigee_core::library::file(FILE).unwrap()).unwrap();
    let rows = |k: &str| -> Vec<Vec<Option<f64>>> { serde_json::from_value(case[k].clone()).unwrap() };
    let notes: Vec<Written> = rows("notes").iter().map(|r| {
        let r: Vec<f64> = r.iter().map(|x| x.unwrap()).collect();
        Written { string: r[0] as usize, fret: r[1], key: r[2], beat: r[3], length: r[4], tempo: r[5], chord: r[6] as usize, place: r[7] as usize, many: r[8] as usize, tied: r[9] > 0.5, triplets: r[10] == 3.0, solo: r[11] > 0.5 }
    }).collect();
    let ours = seen(&notes);
    let theirs = rows("seen");
    for (n, (a, b)) in ours.iter().zip(&theirs).enumerate() {
        for k in 0..SEEN {
            assert!((a[k] as f64 - b[k].unwrap()).abs() < 1e-4, "note {n}, number {k}: {} and {:?}", a[k], b[k]);
        }
    }
    let was: Vec<[Option<f32>; SAID]> = rows("played").iter().map(|r| std::array::from_fn(|i| r[i].map(|x| x as f32))).collect();
    let mut worst = 0f64;
    for (a, b) in net.nats(&ours, &was).iter().zip(rows("nats")) {
        for (a, b) in a.iter().zip(b).filter_map(|(a, b)| Some((a, b?))) {
            worst = worst.max((*a as f64 - b).abs());
        }
    }
    println!("at most {worst:.1e} apart, in {} notes", ours.len());
    assert!(worst < 1e-4, "{worst}");
}

#[test]
fn a_file_that_is_broken_is_not_read() {
    let file = prodigee_core::library::file(FILE).unwrap();
    assert!(Net::read(&file[..file.len() - 4]).is_none() && Net::read(&file[1..]).is_none() && Net::read(b"").is_none());
    assert!(Net::read(&[&file[..], &[0; 4]].concat()).is_none());
}

#[test]
fn a_new_one_is_played_by_somebody_and_those_of_old_songs_are_not() {
    let mut p = Project::default();
    p.apply(&ops(vec![json!({"op": "add", "kind": "real_guitar", "id": "g"})])).unwrap();
    assert_eq!(asks(&p.modules.iter().find(|m| m.id == "g").unwrap())[0], 1.0);
    let mut old: Value = serde_json::to_value(&p).unwrap();
    for m in old["modules"].as_array_mut().unwrap() {
        m["params"].as_object_mut().unwrap().remove("person");
    }
    let old: Project = serde_json::from_value(old).unwrap();
    assert_eq!(asks(&old.modules.iter().find(|m| m.id == "g").unwrap())[0], 0.0);
}

#[test]
fn it_moves_as_a_person_and_always_the_same() {
    let p = project(1.0, json!({}), false);
    let a = played(&p);
    assert_eq!(a.len(), 96);
    let b = played(&p);
    assert!(a.iter().zip(&b).all(|(a, b)| a.shift == b.shift && a.hands == b.hands));
    let ms: Vec<f64> = a.iter().map(|n| n.shift * 125.0).collect();
    let (early, late) = (ms.iter().filter(|x| **x < -1.0).count(), ms.iter().filter(|x| **x > 1.0).count());
    assert!(early > 10 && late > 10 && ms.iter().all(|x| x.abs() < 80.0), "{early} {late}");
    assert!(a.iter().any(|n| n.hands[0].wait > 0.002) && a.iter().all(|n| (0.0..0.1).contains(&n.hands[0].wait)));
    // half of a hand moves half as much, and another take is another person
    let half = played(&project(0.5, json!({}), false));
    assert!(a.iter().zip(&half).all(|(a, h)| (a.shift * 0.5 - h.shift).abs() < 1e-6));
    let other = played(&project(1.0, json!({"take": 2}), false));
    assert!(a.iter().zip(&other).filter(|(a, o)| (a.shift - o.shift).abs() > 0.01).count() > 60);
    assert!(played(&project(0.0, json!({}), false)).is_empty());
}

#[test]
fn two_guitars_are_two_people() {
    let two = played(&project(1.0, json!({"two": 1}), false));
    assert!(two.iter().filter(|n| (n.hands[0].wait - n.hands[1].wait).abs() > 0.002).count() > 40);
    let [l, r] = sound(&project(1.0, json!({"two": 1}), false), 0.0, 128.0);
    assert!(l.iter().zip(&r).any(|(l, r)| (l - r).abs() > 0.01));
}

#[test]
fn what_repeats_is_not_played_twice_the_same() {
    let [l, _] = sound(&project(1.0, json!({}), true), 0.0, 128.0);
    let [w, _] = sound(&project(1.0, json!({}), false), 0.0, 128.0);
    assert!(l.iter().zip(&w).all(|(a, b)| (a - b).abs() < 1e-9), "a clip that repeats is as one that is written whole");
}

fn moves(p: &mut Project, param: &str, points: Value) {
    p.apply(&ops(vec![json!({"op": "automate", "id": "g", "param": param, "points": points})])).unwrap();
}

#[test]
fn it_changes_its_way_in_the_middle_of_the_song() {
    // all of them can be asked for by their name, and no two play the same
    let all: Vec<_> = WAYS.iter().map(|w| played(&project(1.0, json!({"style": w}), false))).collect();
    for a in 0..all.len() {
        for b in 0..a {
            assert!(all[a].iter().zip(&all[b]).any(|(a, b)| a.shift != b.shift || a.hands != b.hands), "{} and {}", WAYS[a], WAYS[b]);
        }
    }
    let wide = |n: &[Played]| (n.iter().map(|n| (n.shift * 125.0).powi(2)).sum::<f64>() / n.len() as f64).sqrt();
    let way = |w: &str| &all[WAYS.iter().position(|x| *x == w).unwrap()];
    assert!(wide(way("like a machine")) < 2.0 && wide(way("first day")) > 15.0, "{} {}", wide(way("like a machine")), wide(way("first day")));
    let middle = |n: &[Played]| n.iter().map(|n| n.shift * 125.0).sum::<f64>() / n.len() as f64;
    assert!(middle(way("laid back")) > middle(way("in front")) + 15.0);
    // and with a line, each half is that of its way, as if it had always been that one
    let mut p = project(1.0, json!({}), false);
    moves(&mut p, "style", json!([{"step": 0, "value": "like a machine"}, {"step": 64, "value": "first day"}]));
    let both = played(&p);
    assert_eq!(both.len(), 96);
    let same = |a: &Played, b: &Played| a.shift == b.shift && a.hands == b.hands;
    assert!(both[..48].iter().zip(&way("like a machine")[..48]).all(|(a, b)| same(a, b)));
    assert!(both[48..].iter().zip(&way("first day")[48..]).all(|(a, b)| same(a, b)));
}

#[test]
fn somebody_starts_to_play_in_the_middle() {
    let mut p = project(0.0, json!({}), false);
    let [dice, _] = sound(&p, 0.0, 60.0);
    moves(&mut p, "person", json!([{"step": 0, "value": 0}, {"step": 63.9, "value": 0}, {"step": 64, "value": 1}]));
    assert_eq!(played(&p).len(), 48);
    let [l, _] = sound(&p, 0.0, 60.0);
    assert!(l.iter().zip(&dice).all(|(a, b)| a == b), "until there it is as if there was nobody");
}

#[test]
fn the_pedal_goes_up_an_octave() {
    let mut p = Project::default();
    p.apply(&ops(vec![json!({"op": "add", "kind": "real_guitar", "id": "g"}), json!({"op": "set", "id": "g", "params": {"vib": 0, "finger": 0, "ring": 0}}), json!({"op": "clip", "id": "g", "clip": 1, "start": 0, "len": 32, "notes": [{"step": 0, "pitch": 57, "len": 30, "vel": 0.9}]})])).unwrap();
    moves(&mut p, "pedal", json!([{"step": 0, "value": 0}, {"step": 10, "value": 0}, {"step": 11, "value": 12}]));
    let [l, _] = sound(&p, 0.0, 24.0);
    // how much it looks like itself a turn later: A is 220 Hz, and then 440
    let like = |from: usize, hz: f64| -> f64 {
        let x = &l[from..from + 9600];
        let by = (48000.0 / hz).round() as usize;
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        dot(&x[by..], &x[..x.len() - by]) / dot(x, x)
    };
    let (before, after) = (like(24000, 440.0), like(84000, 440.0));
    println!("{before:.2} {after:.2}");
    assert!(like(24000, 220.0) > 0.8 && before < 0.6 && after > 0.8, "{before} {after}");
}

/// How many strokes start, by the level.
fn strokes(x: &[f64]) -> usize {
    let e: Vec<f64> = x.chunks(480).map(|c| c.iter().map(|x| x * x).sum::<f64>().sqrt()).collect();
    let (mut n, mut last) = (0, -9i32);
    for i in 2..e.len() {
        if e[i] > e[i - 2] * 2.0 + 0.05 && i as i32 - last > 8 {
            (n, last) = (n + 1, i as i32);
        }
    }
    n
}

#[test]
fn who_starts_in_the_middle_does_not_miss_the_first_one() {
    // whatever the hand does: if it was early, it sounds at once
    for take in 1..=8 {
        let p = project(1.0, json!({"take": take}), false);
        let [l, _] = sound(&p, 32.0, 2.0);
        let first = l[..48 * 90].iter().fold(0f64, |m, x| m.max(x.abs()));
        assert!(first > 0.02, "take {take}: {first}");
    }
}

#[test]
fn a_loop_plays_each_stroke_once() {
    for take in 1..=4 {
        let mut p = project(1.0, json!({"take": take, "ring": 0}), false);
        p.looping = serde_json::from_value(json!({"on": true, "start": 32, "end": 64})).unwrap();
        let mut engine = prodigee_core::engine::Engine::new(Box::new(prodigee_core::engine::Plan::new(&p, &Takes::new(), 48000.0, |_| Default::default())), 48000.0);
        engine.handle(prodigee_core::engine::Message::Seek(32.0));
        engine.handle(prodigee_core::engine::Message::Play);
        let mut x = Vec::new();
        while x.len() < 48000 * 8 {
            engine.step_block(|id, s| if id == "g" { x.extend_from_slice(&s.l) });
        }
        // sixteen in each turn: one more would be the first of the next, early and twice
        let n = strokes(&x);
        assert!(n.abs_diff(32) <= 1, "take {take}: {n} in two turns");
    }
}

#[test]
fn a_whole_song_is_thought_quickly() {
    let (p, _) = (SONGS.iter().find(|s| s.name == "How I Could just Cure a Man").unwrap().make)();
    let m = p.modules.iter().find(|m| m.id == "left").unwrap();
    assert_eq!(asks(m)[0], 1.0, "the demo songs are played by somebody");
    let clips: Vec<(f64, Vec<Note>)> = m.clips.iter().map(|c| (c.start as f64, if let Content::Notes(n) = &c.content { n.clone() } else { Vec::new() })).collect();
    let n: usize = clips.iter().map(|c| c.1.len()).sum();
    for turn in ["first", "again"] {
        let start = std::time::Instant::now();
        play(m, &clips, &p.time());
        println!("{turn}: {n} notes in {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
    }
}

#[test]
#[ignore]
fn both_hands() {
    let folder = std::env::var("HAND").expect("HAND=folder");
    let folder = Path::new(&folder);
    let parts: [(&str, &str, f32, f32, &[&str], &[&str]); 3] = [
        ("riff", "How I Could just Cure a Man", 128.0, 128.0, &["left", "right"], &["left_ch", "right_ch", "drums_ch"]),
        ("quiet", "How I Could just Cure a Man", 1024.0, 128.0, &["clean"], &["clean_ch", "bass_ch"]),
        ("lead", "How I Could just Cure a Man", 896.0, 128.0, &["lead"], &["lead_ch"]),
    ];
    std::thread::scope(|s| {
        for (name, song, from, steps, guitars, keep) in parts {
            for (hand, person) in [("dice", 0), ("net", 1)] {
                s.spawn(move || {
                    let (mut p, takes) = (SONGS.iter().find(|s| s.name == song).unwrap().make)();
                    p.apply(&ops(guitars.iter().map(|id| json!({"op": "set", "id": id, "params": {"person": person}})).collect())).unwrap();
                    let all = render(&p, &takes, 48000.0, from, steps, 1.0, keep);
                    let mut sum = [Vec::new(), Vec::new()];
                    for track in all.tracks.values() {
                        for (sum, x) in sum.iter_mut().zip(track) {
                            sum.resize(sum.len().max(x.len()), 0.0);
                            sum.iter_mut().zip(x).for_each(|(s, x)| *s += x);
                        }
                    }
                    let mut file = std::io::BufWriter::new(std::fs::File::create(folder.join(format!("{name}_{hand}.wav"))).unwrap());
                    wav::write(&mut file, 48000, &sum[0], &sum[1], Format::Float).unwrap();
                });
            }
        }
    });
}

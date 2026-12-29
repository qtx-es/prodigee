//! What must hold whatever is done: songs, files and orders made at random. With
//! PRODIGEE_CHANCE=n it goes on for n times longer.

use prodigee_core::arrange::{Touch, flat};
use prodigee_core::catalog::{CATALOG, Track};
use prodigee_core::document::Document;
use prodigee_core::engine::{Engine, Message, Plan};
use prodigee_core::live;
use prodigee_core::ops::Op;
use prodigee_core::project::{Content, Loop, Project};
use prodigee_core::take::{Take, Takes};
use prodigee_core::{file, smf, wav};
use serde_json::{Value, json};
use std::sync::Arc;

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn unit(&mut self) -> f32 {
        self.below(1 << 20) as f32 / (1 << 20) as f32
    }
    fn chance(&mut self, k: f32) -> bool {
        self.unit() < k
    }
    fn of<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[self.below(list.len())]
    }
    /// Often in the grid, sometimes anywhere.
    fn step(&mut self, most: usize) -> f32 {
        let s = self.below(most) as f32;
        if self.chance(0.25) { s + self.unit() } else { s }
    }
}

fn times(n: u64) -> std::ops::Range<u64> {
    let more = std::env::var("PRODIGEE_CHANCE").ok().and_then(|x| x.parse().ok()).unwrap_or(1u64);
    1..n * more + 1
}

/// Each seed on its own, among several threads; the ones that fail are told.
fn all(seeds: std::ops::Range<u64>, f: impl Fn(&mut Dice) + Sync) {
    let next = std::sync::atomic::AtomicU64::new(seeds.start);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= seeds.end {
                    return;
                }
                let run = std::panic::AssertUnwindSafe(|| f(&mut Dice(seed.wrapping_mul(0x9e3779b97f4a7c15) | 1)));
                if std::panic::catch_unwind(run).is_err() {
                    wrong.lock().unwrap().push(seed);
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "with these seeds: {wrong:?}");
}

fn takes() -> Takes {
    let x: Vec<f32> = (0..30000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    Takes::from([("t".to_string(), Arc::new(Take::new(44100.0, x.clone(), x)))])
}

fn notes(d: &mut Dice, inside: f32) -> Value {
    let n = d.below(9);
    json!((0..n).map(|_| json!({"step": (d.unit() * inside * 0.99 * 4.0).floor() / 4.0, "pitch": d.below(128), "len": 0.1 + d.unit() * 9.0, "vel": d.unit()})).collect::<Vec<_>>())
}

/// Something that a person could do, which can also be refused.
fn something(d: &mut Dice, p: &Project) -> Vec<Op> {
    let module = d.of(&p.modules);
    let id = module.id.clone();
    let spec = module.spec();
    let clip = module.clips.get(d.below(module.clips.len().max(1))).map(|c| c.clip);
    let one = |v: Value| vec![serde_json::from_value::<Op>(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"))];
    let (a, b) = (d.step(96), d.step(96));
    let (from, to) = (a.min(b), a.max(b));
    match d.below(34) {
        0..3 => p.ops_to_add(d.of(CATALOG).kind),
        3 => p.ops_to_insert(d.of(CATALOG).kind, &id),
        4 if p.modules.len() > 6 => p.ops_to_remove(&id),
        5 => {
            let q = d.of(spec.params);
            vec![Op::set(&id, q.key, q.from_knob(d.unit()))]
        }
        6 if !spec.presets().is_empty() => one(json!({"op": "preset", "id": id, "name": d.of(spec.presets()).name})),
        7..13 if spec.track == Track::Notes => {
            let len = 1.0 + d.step(40);
            let cycle = if d.chance(0.5) { Some(d.of(&[1.0, 4.0, 7.0, 16.0])) } else { None };
            one(json!({"op": "clip", "id": id, "clip": d.below(6), "start": a, "len": len, "cycle": cycle.unwrap_or(&0.0), "notes": notes(d, cycle.map_or(len, |c| *c))}))
        }
        7..13 if spec.track == Track::Audio => one(json!({"op": "clip", "id": id, "clip": d.below(6), "start": a, "len": 1.0 + d.step(8), "cycle": d.of(&[0.0, 0.0, 2.0]), "audio": {"take": "t", "offset": d.unit() * 0.3, "fade_in": d.unit() * 0.1, "fade_out": d.unit() * 0.1}})),
        13 => clip.map_or(vec![], |c| one(json!({"op": "remove_clip", "id": id, "clip": c}))),
        14 => clip.map_or(vec![], |c| one(json!({"op": "mark", "id": id, "clip": c, "mute": d.chance(0.5), "name": "a"}))),
        15 => clip.map_or(vec![], |c| p.ops_to_split(&id, c, a)),
        16 => p.ops_to_clear(&id, from, to),
        17 => p.ops_to_duplicate(&id),
        18 => p.ops_to_open(a, 1.0 + d.step(16)),
        19 => p.ops_to_close(from, to),
        20 => clip.map_or(vec![], |c| {
            let touch = [Touch::Reverse, Touch::Invert, Touch::Scale(0.5), Touch::Scale(2.0), Touch::Legato { gap: 0.1 }, Touch::Quantize { grid: 1.0, strength: 1.0, ends: true }, Touch::Loosen { time: 0.4, vel: 0.2 }, Touch::Transpose(5)];
            p.ops_to_touch(&id, c, &[], *d.of(&touch))
        }),
        21 => p.ops_to_join(&id, &module.clips.iter().map(|c| c.clip).collect::<Vec<_>>()),
        22 | 23 => {
            let q = d.of(spec.params);
            let points: Vec<_> = (0..1 + d.below(5)).map(|_| prodigee_core::project::Point { step: d.step(64), value: q.from_knob(d.unit()) }).collect();
            vec![Op::automate(&id, q.key, &points, d.chance(0.4).then_some((from, to)))]
        }
        24 => one(json!({"op": "block", "block": 1 + d.below(4), "len": 1.0 + d.step(48)})),
        25 | 26 => one(if d.chance(0.6) { json!({"op": "look", "block": 1 + d.below(4)}) } else { json!({"op": "look"}) }),
        27 | 28 => one(json!({"op": "place", "place": d.below(5), "block": 1 + d.below(4), "start": a, "len": 1.0 + d.step(64), "offset": d.step(20), "mute": if d.chance(0.3) { json!([id]) } else { json!([]) }})),
        29 => p.ops_to_make_block(from, to + 1.0),
        30 => p.ops_to_write_blocks(&[]),
        31 => one(json!({"op": "loop", "on": d.chance(0.6), "start": from, "end": to + 1.0})),
        32 => one(match d.below(3) {
            0 => json!({"op": "tempo", "bpm": 40 + d.below(200)}),
            1 => json!({"op": "tempos", "points": [{"step": from, "value": 40 + d.below(200)}, {"step": to, "value": 40 + d.below(200)}]}),
            _ => json!({"op": "meters", "meters": [{"step": 0, "beats": 1 + d.below(9), "unit": d.of(&[4, 8])}, {"step": from, "beats": 3, "unit": 4}]}),
        }),
        _ => {
            let other = d.of(&p.modules);
            match (spec.outputs, other.spec().inputs) {
                ([], _) | (_, []) => vec![],
                (outs, ins) => one(json!({"op": "connect", "from": format!("{id}.{}", d.of(outs).key), "to": format!("{}.{}", other.id, d.of(ins).key)})),
            }
        }
    }
}

fn some_song(d: &mut Dice, many: usize) -> Project {
    let mut p = Project::default();
    for _ in 0..many {
        let ops = something(d, &p);
        let _ = p.apply(&ops);
    }
    p
}

#[test]
fn whatever_is_done_can_be_undone_and_kept() {
    all(times(120), |d| {
        let mut doc = Document::new(Project::default(), takes());
        let mut was = vec![];
        for _ in 0..60 {
            let ops = something(d, doc.project());
            let before = doc.project().clone();
            if doc.edit("x", &ops).is_err() {
                assert!(*doc.project() == before, "refused, and it changed: {ops:?}");
            } else if *doc.project() != before {
                was.push(before);
            }
        }
        let end = doc.project().clone();
        // it is read as it was written, in the song
        let back = Project::from_json(&end.to_json()).unwrap();
        assert!(back == *end.whole(), "{}\n\n{}", back.to_json(), end.whole().to_json());
        for before in was.iter().rev() {
            doc.undo();
            assert!(doc.project() == before);
        }
        while doc.redo_label().is_some() {
            doc.redo();
        }
        assert!(*doc.project() == end);
    });
}

/// What the tracks play, as notes: when, which, and for how long.
fn played(p: &Project) -> Vec<(String, i32, u8, i32)> {
    let heard = p.heard();
    let mut all = Vec::new();
    for m in &heard.modules {
        for c in m.clips.iter().filter(|c| !c.mute && matches!(c.content, Content::Notes(_))) {
            all.extend(flat(c).iter().map(|n| (m.id.clone(), ((c.start + n.step) * 50.0).round() as i32, n.pitch, (n.len * 50.0).round() as i32)));
        }
    }
    all.sort();
    all
}

fn alike(a: &[(String, i32, u8, i32)], b: &[(String, i32, u8, i32)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.0 == b.0 && a.2 == b.2 && (a.1 - b.1).abs() <= 2 && (a.3 - b.3).abs() <= 6)
}

#[test]
fn blocks_sound_as_they_are_written() {
    all(times(250), |d| {
        let mut p = some_song(d, 70);
        p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "look"}, {"op": "blocks", "on": true}])).unwrap()).unwrap();
        let before = played(&p);
        let mut q = p.clone();
        q.apply(&p.ops_to_write_blocks(&[])).unwrap();
        assert!(alike(&played(&q), &before), "{before:?}\n{:?}", played(&q));
        // to look at another place changes nothing
        let mut q = p.clone();
        for b in p.blocks.iter().map(|b| b.block) {
            q.apply(&[Op::Look { block: Some(b) }]).unwrap();
        }
        q.apply(&[Op::Look { block: None }]).unwrap();
        assert!(q == p);
        // a hole that is opened and closed leaves the song as it was
        let at = d.below(80) as f32;
        let mut q = p.clone();
        q.apply(&q.ops_to_open(at, 16.0)).unwrap();
        q.apply(&q.ops_to_close(at, at + 16.0)).unwrap();
        // but for the notes that were cut
        let starts = |list: &[(String, i32, u8, i32)]| list.len();
        assert!(starts(&played(&q)) == starts(&before), "hole at {at}: {before:?}\n{:?}", played(&q));
    });
}

/// The sound never breaks, and nothing goes on after the song stops, whatever
/// is changed while it plays.
#[test]
fn the_engine_takes_anything() {
    let takes = takes();
    all(times(40), |d| {
        let mut p = some_song(d, 45);
        let plan = |p: &Project| Box::new(Plan::new(p, &takes, 48000.0, |_| Default::default()));
        let mut engine = Engine::new(plan(&p), 48000.0);
        engine.handle(Message::Play);
        let mut top = 0.0f64;
        for turn in 0..40 {
            match d.below(6) {
                0 => _ = engine.handle(Message::Seek(d.step(90) as f64)),
                1 => _ = engine.handle(Message::Loop(Loop { on: d.chance(0.7), start: d.below(30) as f32, end: 31.0 + d.step(30) })),
                2 => _ = engine.handle(if d.chance(0.3) { Message::Stop } else { Message::Play }),
                _ => {
                    let ops = something(d, &p);
                    if p.apply(&ops).is_ok() {
                        engine.handle(Message::Plan(plan(&p)));
                    }
                }
            }
            for _ in 0..12 {
                engine.step_block(|id, s| {
                    for x in s.l.iter().chain(&s.r) {
                        assert!(x.is_finite(), "{id} breaks at {turn}: {}", p.to_json());
                        top = top.max(if id == "out" { x.abs() } else { 0.0 });
                    }
                });
            }
        }
        assert!(top < 20.0, "{top}");
        engine.handle(Message::Stop);
    });
}

/// The panel and the engine together, as in the program: things are changed,
/// undone and looked at while it plays and records. What is recorded has no
/// holes and starts where it says, and after stopping no key is left down.
#[test]
fn the_panel_and_the_engine_agree() {
    let takes = takes();
    all(times(24), |d| {
        let mut p = some_song(d, 20);
        let id = p.modules.iter().find(|m| m.kind == "synth").map(|m| m.id.clone()).unwrap_or_else(|| {
            let ops = p.ops_to_add("synth");
            p.apply(&ops).unwrap();
            let Op::Add { id, .. } = &ops[0] else { unreachable!() };
            id.clone()
        });
        let mut document = Document::new(p, takes.clone());
        let (mut control, mut player) = live::pair(document.project(), &takes, 48000.0);
        let mut input = control.open_input().unwrap();
        // it says where the song was when it was heard
        let mut n = 0u32;
        let mut run = |player: &mut live::Player, frames: usize| {
            let (mut l, mut r) = (vec![0f32; frames], vec![0f32; frames]);
            for _ in 0..frames {
                n += 1;
                let _ = input.push([n as f32, 0.5]);
            }
            player.wake(n as f64 / 48000.0);
            player.render(&mut l.iter_mut().zip(&mut r));
            assert!(l.iter().chain(&r).all(|x| x.is_finite()));
        };
        // it learns how much the card asks for
        (0..4).for_each(|_| run(&mut player, 1024));
        let mut recorded_in = None;
        for _ in 0..50 {
            match d.below(12) {
                0 => control.play(),
                1 => control.stop(),
                2 => control.seek(d.step(60)),
                3 if !control.recording() => {
                    control.record(if d.chance(0.5) { 4.0 } else { 0.0 }, &[None]);
                    recorded_in = document.view();
                }
                3 => control.punch_out(),
                4 => document.undo(),
                5 => document.redo(),
                6 | 7 => control.key(&id, 40 + d.below(8) as u8, if d.chance(0.5) { 0.8 } else { 0.0 }),
                _ => {
                    let ops = something(d, document.project());
                    let _ = document.edit("x", &ops);
                }
            }
            control.sync(document.project(), &takes);
            let frames = *d.of(&[64, 256, 1000, 1024]);
            run(&mut player, frames);
            for (id, played) in control.performed() {
                document.within(recorded_in, |document| {
                    let ops = document.project().ops_to_play(&id, &[played], &mut Default::default());
                    document.drag("Record notes", &ops).unwrap();
                });
            }
            if let Some(r) = control.recorded() {
                let take = r.sounds[0].take(0.0);
                let holes = take.left.windows(2).filter(|w| w[1] != w[0] + 1.0).count();
                assert_eq!(holes, 0, "of {}", take.left.len());
                assert!(r.start >= 0.0);
            }
        }
        // the keys that a hand holds are not of the song
        (40..48).for_each(|k| control.key(&id, k, 0.0));
        if control.playing() {
            control.stop();
        }
        control.sync(document.project(), &takes);
        run(&mut player, 4096);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while control.recording_shape("", |_, _| ()).is_some() && std::time::Instant::now() < end {
            control.recorded();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!control.recording_shape("", |_, _| ()).is_some(), "it does not end");
    });
}

#[test]
fn no_file_breaks_it() {
    let good = {
        let mut d = Dice(77);
        some_song(&mut d, 60)
    };
    let takes = takes();
    let text = good.to_json();
    let whole = file::save(&good, &takes).unwrap();
    let midi = smf::write(&prodigee_core::demo::project());
    let mut sound = Vec::new();
    let x = vec![0.1; 500];
    wav::write(&mut sound, 48000, &x, &x, wav::Format::Bits24).unwrap();
    let spoil = |d: &mut Dice, data: &[u8]| {
        let mut data = data.to_vec();
        for _ in 0..1 + d.below(6) {
            let at = d.below(data.len());
            match d.below(4) {
                0 => data[at] = d.next() as u8,
                1 => data[at] ^= 1 << d.below(8),
                2 => data.truncate(at.max(1)),
                _ => _ = data.drain(at..(at + 1 + d.below(9)).min(data.len())),
            }
            if data.is_empty() {
                data.push(0);
            }
        }
        data
    };
    all(times(1500), |d| {
        let _ = smf::read(&spoil(d, &midi));
        let _ = wav::read(&spoil(d, &sound));
        let _ = file::load(&spoil(d, &whole));
        // the numbers of the text are others
        let mut text = text.clone();
        for _ in 0..3 {
            let at = d.below(text.len());
            let Some(from) = text[at..].find(|c: char| c.is_ascii_digit()).map(|i| i + at) else { continue };
            let to = text[from..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(text.len(), |i| i + from);
            text.replace_range(from..to, d.of(&["-1", "0", "1e30", "4294967295", "99999", "0.00001", "null", "-3e38"]));
        }
        if let Ok(p) = Project::from_json(&text) {
            // what is taken can be used
            let _ = p.heard();
            let again = Project::from_json(&p.to_json()).unwrap();
            assert!(again == p);
        }
    });
}

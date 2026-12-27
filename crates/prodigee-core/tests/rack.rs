//! What ties modules together: macros, patches, lanes and MIDI for others.

use prodigee_core::engine::{Engine, Message, Plan};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use serde_json::{Value, json};

const SR: f64 = 48000.0;

fn apply(p: &mut Project, ops: Value) -> Result<(), String> {
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap())
}

fn project(ops: Value) -> Project {
    let mut p = Project::default();
    apply(&mut p, ops).unwrap();
    p
}

fn engine(p: &Project) -> Engine {
    Engine::new(Box::new(Plan::new(p, &Takes::default(), SR, |_| Default::default())), SR)
}

#[test]
fn a_knob_moves_others() {
    let mut p = project(json!([
        {"op": "add", "kind": "synth", "id": "a"},
        {"op": "add", "kind": "knobs", "id": "macro"},
        {"op": "link", "id": "macro", "param": "k1", "to": "a", "key": "cutoff", "low": 200, "high": 8000},
        {"op": "link", "id": "macro", "param": "k1", "to": "a", "key": "level", "low": 0, "high": -12},
        {"op": "link", "id": "macro", "param": "b1", "to": "a", "key": "osc1", "low": "sine", "high": "square"},
        {"op": "automate", "id": "macro", "param": "k1", "points": [{"step": 0, "value": 0}, {"step": 16, "value": 1}]}
    ]));
    let a = p.module("a").unwrap();
    let spec = a.spec();
    let at = |p: &Project, key: &str, step: f32| p.value(p.module("a").unwrap(), spec.param(key).unwrap(), step);
    assert!((at(&p, "cutoff", 0.0) - 200.0).abs() < 1.0 && (at(&p, "cutoff", 16.0) - 8000.0).abs() < 20.0);
    // in the middle of the knob, as the ear hears it
    assert!((at(&p, "cutoff", 8.0) - (200f32 * 8000.0).sqrt()).abs() < 20.0, "{}", at(&p, "cutoff", 8.0));
    let mut e = engine(&p);
    e.handle(Message::Play);
    for _ in 0..750 {
        e.step_block(|_, _| {});
    }
    // what the engine has is what the panel says
    let index = |key: &str| spec.params.iter().position(|q| q.key == key).unwrap();
    let step = e.step as f32;
    let now = e.outs("a").unwrap().1;
    assert!((now[index("level")] - at(&p, "level", step) as f64).abs() < 0.2, "{}", now[index("level")]);
    // rules
    assert!(apply(&mut p, json!([{"op": "link", "id": "a", "param": "level", "to": "a", "key": "cutoff", "low": 0, "high": 1}])).is_err());
    assert!(apply(&mut p, json!([{"op": "link", "id": "macro", "param": "k9", "to": "a", "key": "cutoff", "low": 0, "high": 1}])).is_err());
    apply(&mut p, json!([{"op": "link", "id": "macro", "param": "k2", "to": "a", "key": "cutoff", "low": 100, "high": 200}])).unwrap();
    assert_eq!(p.links.iter().filter(|l| l.key == "cutoff").count(), 1);
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    apply(&mut p, json!([{"op": "remove", "id": "macro"}])).unwrap();
    assert!(p.links.is_empty());
}

#[test]
fn a_chain_is_kept_and_brought() {
    let p = project(json!([
        {"op": "add", "kind": "arp", "id": "arp"},
        {"op": "add", "kind": "synth", "id": "bass", "params": {"cutoff": 300}},
        {"op": "track", "id": "bass", "name": "Deep"},
        {"op": "add", "kind": "drive", "id": "dirt"},
        {"op": "add", "kind": "channel", "id": "bass_ch", "params": {"level": -5}},
        {"op": "add", "kind": "knobs", "id": "macro"},
        {"op": "add", "kind": "synth", "id": "other"},
        {"op": "connect", "from": "arp.notes", "to": "bass.notes"},
        {"op": "connect", "from": "bass.out", "to": "dirt.in"},
        {"op": "connect", "from": "dirt.out", "to": "bass_ch.in"},
        {"op": "link", "id": "macro", "param": "k1", "to": "bass", "key": "cutoff", "low": 200, "high": 900},
        {"op": "clip", "id": "bass", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": 40}]}
    ]));
    let data = prodigee_core::file::save(&p.part("bass"), &Takes::default()).unwrap();
    let (part, _) = prodigee_core::file::load(&data).unwrap();
    assert_eq!(part.modules.len(), 6, "with the output, and without the other");
    // in the same song it gets other names
    let mut q = p.clone();
    let (ops, names) = q.ops_to_bring(&part);
    q.apply(&ops).unwrap();
    assert_eq!((names["bass"].as_str(), names["bass_ch"].as_str()), ("bass2", "bass2_ch"));
    assert_eq!(q.channel_of("bass2").unwrap().id, "bass2_ch");
    assert_eq!(q.module("bass2").unwrap().params, p.module("bass").unwrap().params);
    assert!(q.module("bass2").unwrap().clips.is_empty());
    assert_eq!(q.link("bass2", "cutoff").unwrap().id, names["macro"]);
    assert_eq!(q.cable_to("bass2", "notes").unwrap().from.module, names["arp"]);
    // and in an empty one, its own
    let mut r = Project::default();
    r.apply(&r.ops_to_bring(&part).0).unwrap();
    assert!(r.module("bass").is_some() && r.module("dirt").is_some());
    // the copy has also the clips
    let mut q = p.clone();
    q.apply(&q.ops_to_duplicate("bass")).unwrap();
    assert_eq!(q.module("bass2").unwrap().clips, p.module("bass").unwrap().clips);
    assert_eq!(q.module("bass2").unwrap().name.as_deref(), Some("Deep 2"));
}

/// Lanes of three and of four: the line repeats after twelve steps.
#[test]
fn lanes_turn_by_themselves() {
    let p = project(json!([
        {"op": "add", "kind": "lanes", "id": "lanes", "params": {"n_len": 3, "n2": 7, "n3": 12, "v_len": 4, "v1": 0.8, "v2": 0.4, "v3": 0.6, "v4": 0.2, "g_len": 1, "g1": 0.5}},
        {"op": "add", "kind": "synth", "id": "a"},
        {"op": "connect", "from": "lanes.notes", "to": "a.notes"},
        {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 32, "notes": [{"step": 0, "pitch": 48, "len": 24, "vel": 0.8}]}
    ]));
    let mut e = engine(&p);
    e.handle(Message::Play);
    let (mut starts, mut down) = (Vec::new(), 0i32);
    while e.step < 30.0 {
        e.step_block(|_, _| {});
        for n in e.notes("a") {
            down += if n.vel > 0.0 { 1 } else { -1 };
            if n.vel > 0.0 {
                starts.push((n.pitch, (n.vel * 10.0).round() as i32));
            }
        }
    }
    assert_eq!(starts.len(), 24);
    for (i, (pitch, vel)) in starts.iter().enumerate() {
        assert_eq!((*pitch, *vel), (48 + [0, 7, 12][i % 3], [8, 4, 6, 2][i % 4]), "step {i}");
    }
    assert_eq!(down, 0);
}

#[test]
fn others_get_notes_and_the_clock() {
    let p = project(json!([
        {"op": "tempo", "bpm": 120},
        {"op": "add", "kind": "midi_out", "id": "m", "params": {"channel": 3, "clock": "on", "transpose": 12}},
        {"op": "automate", "id": "m", "param": "cc1", "points": [{"step": 0, "value": 0}, {"step": 8, "value": 127}]},
        {"op": "clip", "id": "m", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 4, "pitch": 60, "len": 2, "vel": 1}]}
    ]));
    let mut e = engine(&p);
    let (sender, mut receiver) = rtrb::RingBuffer::new(4096);
    e.handle(Message::MidiOut(Some(sender)));
    e.handle(Message::Play);
    for _ in 0..750 {
        e.step_block(|_, _| {});
    }
    e.handle(Message::Stop);
    e.step_block(|_, _| {});
    let all: Vec<_> = std::iter::from_fn(|| receiver.pop().ok()).collect();
    let of = |status: u8| all.iter().filter(|m| m.1[0] == status).collect::<Vec<_>>();
    // a second at 120 are two quarter notes, of 24 ticks
    let ticks = of(0xf8);
    assert_eq!(ticks.len(), 48);
    assert!(ticks.iter().enumerate().all(|(i, t)| t.0.abs_diff(i as u64 * 1000) <= 1), "{ticks:?}");
    assert_eq!((of(0xfa).len(), of(0xfc).len()), (1, 1));
    let (on, off) = (of(0x92), of(0x82));
    assert!(on[0].0.abs_diff(24000) <= 1 && off[0].0.abs_diff(36000) <= 1);
    assert_eq!((on[0].1, off[0].1), ([0x92, 72, 127], [0x82, 72, 0]));
    let turns = of(0xb2);
    assert!(turns.len() > 100 && turns.windows(2).all(|w| w[0].1[2] < w[1].1[2]) && turns.iter().all(|t| t.1[1] == 74));
}

/// The compressor says what it takes away, and the click how loud it is.
#[test]
fn others_know_what_is_taken_away() {
    // what is taken away from one opens another
    let level = |threshold: f32, tied: bool| {
        let mut p = project(json!([
            {"op": "add", "kind": "synth", "id": "s"}, {"op": "add", "kind": "comp", "id": "x", "params": {"threshold": threshold, "ratio": 10}}, {"op": "add", "kind": "gain", "id": "g"},
            {"op": "connect", "from": "s.out", "to": "x.in"}, {"op": "connect", "from": "s.out", "to": "g.in"},
            {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 64, "notes": [{"step": 0, "pitch": 40, "len": 60, "vel": 1}]}
        ]));
        if tied {
            apply(&mut p, json!([{"op": "connect", "from": "x.cut", "to": "g.gain_cv"}])).unwrap();
        }
        let r = prodigee_core::analysis::render(&p, &Takes::default(), SR, 0.0, 16.0, 0.0, &["g"]);
        r.tracks["g"][0][48000..].iter().fold(0f64, |m, x| m.max(x.abs()))
    };
    assert!((level(0.0, true) / level(0.0, false) - 1.0).abs() < 0.02, "nothing is taken away");
    let k = level(-40.0, true) / level(-40.0, false);
    assert!((k - 1.0).abs() > 0.1, "{k}");

    let click = |level: f64| {
        let mut e = engine(&Project::default());
        e.handle(Message::Click(level));
        e.handle(Message::Play);
        let (mut l, mut r) = (vec![0f32; 9600], vec![0f32; 9600]);
        e.render(&mut l.iter_mut().zip(&mut r), &mut |_| {});
        l.iter().fold(0f32, |m, x| m.max(x.abs()))
    };
    assert_eq!(click(0.0), 0.0);
    assert!((click(0.5) * 2.0 - click(1.0)).abs() < 1e-4 && click(1.0) > 0.2);
}

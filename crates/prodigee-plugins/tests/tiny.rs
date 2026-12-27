//! With our own plugin, that is always here: what it does is known exactly.

use prodigee_core::analysis::render;
use prodigee_core::engine::{Engine, Plan};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use prodigee_plugins::{Format, Found, gather, look, news, problems, register, tidy};
use serde_json::{Value, json};

const SR: f64 = 48000.0;

fn tiny() -> Found {
    look(Format::Ladspa, &file("libtiny.so")).unwrap().remove(0)
}

fn file(name: &str) -> std::path::PathBuf {
    let mut folder = std::env::current_exe().unwrap();
    loop {
        assert!(folder.pop(), "cargo builds the examples with the tests");
        let file = folder.join("examples").join(name);
        if file.is_file() {
            return file;
        }
    }
}

fn apply(p: &mut Project, ops: Value) {
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
}

/// The same synth twice: as it is, and through it.
fn song() -> Project {
    let kind = register(&tiny()).kind;
    let mut p = Project::default();
    apply(&mut p, json!([
        {"op": "add", "kind": "synth", "id": "s"}, {"op": "add", "kind": kind, "id": "x"}, {"op": "add", "kind": "mixer", "id": "both"}, {"op": "add", "kind": "channel", "id": "c"},
        {"op": "connect", "from": "s.out", "to": "x.in"}, {"op": "connect", "from": "s.out", "to": "both.in1"}, {"op": "connect", "from": "x.out", "to": "both.in2"}, {"op": "connect", "from": "both.out", "to": "c.in"},
        {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": 48, "len": 12}]}
    ]));
    p
}

/// Those that are running are of the whole process, where a program has one
/// song: with several tests, each waits for the others.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn it_is_found_and_sounds_in_its_moment() {
    let _alone = alone();
    let f = tiny();
    assert_eq!((f.kind().as_str(), f.name.as_str(), f.notes, f.window), ("ladspa:77:tiny", "Tiny Gain", false, false));
    // of one channel, so there are two of it
    assert_eq!((&f.inputs[..], &f.outputs[..]), (&[2][..], &[2][..]));
    let k = &f.knobs[0];
    assert_eq!((k.name.as_str(), k.unit.as_str(), k.min, k.max, k.default), ("Gain", "x", 0.0, 4.0, 1.0));

    let mut p = song();
    apply(&mut p, json!([{"op": "set", "id": "x", "params": {"p2": 2.5}}]));
    let r = render(&p, &Takes::new(), SR, 0.0, 16.0, 0.0, &["s", "x"]);
    let (s, x) = (&r.tracks["s"], &r.tracks["x"]);
    let mut top = 0f64;
    for side in 0..2 {
        for i in 2000..90000 {
            top = top.max(s[side][i].abs());
            // it says that it comes ten samples late, and the rest waits for it
            assert!((x[side][i] - 2.5 * s[side][i]).abs() < 1e-5 || (x[side][i] - 2.5 * s[side][i - 10]).abs() < 1e-5, "{side} {i}: {} {}", x[side][i], s[side][i]);
        }
    }
    assert!(top > 0.05);
}

#[test]
fn what_it_has_is_in_the_song() {
    let _alone = alone();
    let mut p = song();
    let mut engine = Engine::new(Box::new(Plan::of(&p, &Takes::new(), SR, true, |_| Default::default())), SR);
    engine.step_block(|_, _| {});
    let ops = gather(&p, true);
    assert_eq!(ops.len(), 1);
    p.apply(&ops).unwrap();
    assert!(gather(&p, true).is_empty() && news(&p).is_empty() && problems().is_empty());
    let q = Project::from_json(&p.to_json()).unwrap();
    assert_eq!(q, p);
    // a copy has it too
    let mut q = p.clone();
    q.apply(&p.ops_to_duplicate("x")).unwrap();
    assert_eq!(q.module("x2").unwrap().plugin, p.module("x").unwrap().plugin);
    drop(engine);
    tidy(&Project::default());
    assert!(gather(&p, true).is_empty(), "it is not there any more");
}

#[test]
fn without_it_the_sound_goes_through() {
    let _alone = alone();
    let text = song().to_json().replace("ladspa:77:tiny", "ladspa:78:gone");
    let p = Project::from_json(&text).unwrap();
    assert_eq!(p.to_json(), text);
    let r = render(&p, &Takes::new(), SR, 0.0, 8.0, 0.0, &["s", "x"]);
    assert_eq!(r.tracks["s"], r.tracks["x"]);
    // and one that does not open says why
    let mut f = tiny();
    (f.path, f.id) = ("/nowhere.so".into(), "79:lost".into());
    let kind = register(&f).kind;
    let p = Project::from_json(&text.replace("ladspa:78:gone", kind)).unwrap();
    render(&p, &Takes::new(), SR, 0.0, 1.0, 0.0, &["x"]);
    assert!(problems().iter().any(|e| e.contains("Tiny Gain does not start")));
}

/// What an instrument gets in some blocks: pitch and velocity in hundredths.
fn heard(p: &Project, live: bool, steps: f64) -> Vec<(u8, u8)> {
    let mut engine = Engine::new(Box::new(Plan::of(p, &Takes::new(), SR, live, |_| Default::default())), SR);
    engine.handle(prodigee_core::engine::Message::Play);
    let mut all = Vec::new();
    while engine.step < steps {
        engine.step_block(|_, _| {});
        all.extend(engine.notes("s").iter().map(|n| (n.pitch, (n.vel * 100.0).round() as u8)));
    }
    all
}

#[test]
fn one_that_only_gives_notes_goes_before_the_instrument() {
    let _alone = alone();
    let found = look(Format::Clap, &file("libtiny_notes.so")).unwrap();
    let is: Vec<_> = found.iter().map(|f| (f.name.as_str(), f.notes, f.sends, f.player)).collect();
    assert_eq!(is, [("Tiny Notes", true, false, true), ("Tiny Both", false, true, false)]);
    let spec = register(&found[0]);
    assert!(spec.player() && spec.param("on").is_some());
    let mut p = Project::default();
    p.apply(&p.ops_to_add("synth")).unwrap();
    let text = p.to_json().replace("synth1", "s");
    let mut p = Project::from_json(&text).unwrap();
    apply(&mut p, json!([{"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": 48, "len": 2, "vel": 0.8}, {"step": 4, "pitch": 50, "len": 2, "vel": 0.6}]}]));
    p.apply(&p.ops_to_insert(spec.kind, "s")).unwrap();
    let id = p.players("s")[0].id.clone();
    let one = [(48, 80), (60, 40), (48, 0), (60, 0)];
    let two = [(50, 60), (62, 30), (50, 0), (62, 0)];
    assert_eq!(heard(&p, false, 8.0), [one, two].concat());
    // its knob, and its switch
    apply(&mut p, json!([{"op": "set", "id": id, "params": {"p3": 7}}]));
    assert_eq!(heard(&p, true, 3.0), [(48, 80), (55, 40), (48, 0), (55, 0)]);
    tidy(&Project::default());
    let mut off = p.clone();
    apply(&mut off, json!([{"op": "set", "id": id, "params": {"on": "off"}}]));
    assert_eq!(heard(&off, false, 8.0), [(48, 80), (48, 0), (50, 60), (50, 0)]);

    // turned off with a key down, nothing is left sounding
    let mut engine = Engine::new(Box::new(Plan::of(&p, &Takes::new(), SR, false, |_| Default::default())), SR);
    let (node, param) = (engine.find(&id).unwrap(), spec.params.iter().position(|q| q.key == "on").unwrap());
    engine.handle(prodigee_core::engine::Message::Play);
    engine.step_block(|_, _| {});
    assert_eq!(engine.notes("s").len(), 2);
    engine.handle(prodigee_core::engine::Message::Param { node, param, value: 0.0 });
    engine.step_block(|_, _| {});
    assert_eq!(engine.notes("s").iter().map(|n| (n.pitch, n.vel)).collect::<Vec<_>>(), [(48, 0.0), (55, 0.0)]);

    // what it plays can be written down, and then it is off
    let ops = p.ops_to_write_down("s", &Takes::new()).unwrap();
    let mut written = p.clone();
    written.apply(&ops).unwrap();
    assert_eq!(heard(&written, false, 8.0), heard(&p, false, 8.0));

    // without it, the notes go through and it is kept
    let text = p.to_json().replace("tiny.notes", "tiny.gone").replace("Tiny Notes", "Gone Notes");
    let q = Project::from_json(&text).unwrap();
    assert_eq!(q.to_json(), text);
    assert_eq!(heard(&q, false, 8.0), [(48, 80), (48, 0), (50, 60), (50, 0)]);
}

#[test]
fn one_with_sound_and_notes_goes_in_both_places() {
    let _alone = alone();
    let found = look(Format::Clap, &file("libtiny_notes.so")).unwrap().remove(1);
    let sound = register(&found);
    assert!(!sound.player() && sound.outputs[0].key == "out");
    let notes = prodigee_core::catalog::spec(&format!("{}#notes", sound.kind)).unwrap();
    assert!(notes.player() && notes.title == sound.title);
    let mut p = Project::default();
    p.apply(&p.ops_to_add("synth")).unwrap();
    let mut p = Project::from_json(&p.to_json().replace("synth1", "s")).unwrap();
    apply(&mut p, json!([{"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": 48, "len": 2, "vel": 0.8}]}]));
    let before = render(&p, &Takes::new(), SR, 0.0, 8.0, 0.0, &["s"]);
    p.apply(&p.ops_to_insert(sound.kind, "s")).unwrap();
    let channel = p.channel_of("s").unwrap().id.clone();
    let after = render(&p, &Takes::new(), SR, 0.0, 8.0, 0.0, &["s", &channel]);
    assert_eq!(before.tracks["s"], after.tracks["s"]);
    p.apply(&p.ops_to_insert(notes.kind, "s")).unwrap();
    assert_eq!(heard(&p, false, 4.0), [(48, 80), (60, 40), (48, 0), (60, 0)]);
}

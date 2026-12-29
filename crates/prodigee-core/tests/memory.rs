//! The thread of the audio cannot ask for memory nor give it back: it would have
//! to wait for others, and the sound would be cut.

use prodigee_core::catalog::{CATALOG, Track};
use prodigee_core::crew::Crew;
use prodigee_core::live;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes};
use serde_json::json;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

struct Counting;

thread_local! {
    static WATCHING: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

fn note() {
    if WATCHING.get() {
        COUNT.set(COUNT.get() + 1);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        note();
        unsafe { System.dealloc(at, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The presets go in several parts at once: each thread counts its own.
#[test]
fn the_audio_thread_does_not_touch_the_memory() {
    std::thread::scope(|scope| {
        for part in 0..6 {
            scope.spawn(move || watch(part, 6));
        }
    });
}

fn watch(part: usize, parts: usize) {
    // every module there is, with its presets one after another
    let mut p = Project::default();
    for s in CATALOG.iter().filter(|s| s.kind != "output") {
        p.apply(&p.ops_to_add(s.kind)).unwrap();
    }
    let effects: Vec<_> = CATALOG.iter().filter(|s| !p.ops_to_insert(s.kind, "prism1").is_empty()).map(|s| s.kind).collect();
    for (i, kind) in effects.iter().enumerate() {
        p.apply(&p.ops_to_insert(kind, if i % 2 == 0 { "prism1" } else { "out" })).unwrap();
    }
    let ops: Vec<Op> = serde_json::from_value(json!([
        {"op": "loop", "on": true, "start": 0, "end": 7},
        {"op": "sample", "id": "prism1", "take": "t"},
        {"op": "clip", "id": "audio1", "clip": 1, "start": 0, "len": 16, "audio": {"take": "t"}},
        {"op": "clip", "id": "prism1", "clip": 1, "start": 0, "len": 16, "cycle": 4, "notes": [{"step": 0, "pitch": 48}, {"step": 1.5, "pitch": 55}, {"step": 2, "pitch": 60}]},
        {"op": "clip", "id": "drums1", "clip": 1, "start": 0, "len": 16, "cycle": 2, "notes": [{"step": 0, "pitch": 36}, {"step": 1, "pitch": 42}]}
    ])).unwrap();
    p.apply(&ops).unwrap();
    let x: Vec<f64> = (0..88200).map(|i| (i as f64 * 0.03).sin() * 0.5).collect();
    let takes: Takes = [("t".to_string(), Arc::new(Take::of(44100.0, &x, &x)))].into();
    let (mut control, mut player) = live::pair(&p, &takes, 48000.0);
    player.share(Crew::new(2));
    let mut midi = control.open_keyboard().unwrap();
    let mut input = control.open_input().unwrap();
    control.aim(Some("synth1"));
    control.record(0.0, &[None, Some("audio1".into())]);
    let (mut l, mut r) = ([0.0; 480], [0.0; 480]);
    let mut play = |blocks: usize| {
        for i in 0..blocks {
            let _ = midi.push([0x90, 50 + (i % 20) as u8, if i % 3 == 0 { 0 } else { 90 }]);
            for _ in 0..480 {
                let _ = input.push([0.1; 2]);
            }
            WATCHING.set(true);
            player.render(&mut l.iter_mut().zip(&mut r));
            WATCHING.set(false);
            assert_eq!(COUNT.get(), 0, "it asked for memory");
            assert!(l.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        }
    };
    play(40);
    let all = p.modules.clone();
    for (n, (module, preset)) in all.iter().flat_map(|m| m.spec().presets().iter().map(move |preset| (m, preset))).enumerate() {
        if n % parts == part {
            p.apply(&[Op::Preset { id: module.id.clone(), name: preset.name.into() }]).unwrap();
            control.sync(&p, &takes);
            play(2);
        }
    }
    if part > 0 {
        return;
    }
    // the filter of linear phase is made while it sounds
    let set = |id: &str, params: serde_json::Value| vec![serde_json::from_value::<Op>(json!({"op": "set", "id": id, "params": params})).unwrap()];
    let equalizer = p.modules.iter().find(|m| m.kind == "equalizer").unwrap().id.clone();
    for params in [json!({"phase": "linear", "auto": "on", "b1_on": "on", "b1_gain": 5}), json!({"b2_on": "on", "b2_gain": -9, "b2_range": 4}), json!({"b2_side": "sides"}), json!({"phase": "linear long", "b3_on": "on", "b3_type": "low cut", "b3_slope": "wall"}), json!({"phase": "natural", "b4_on": "on", "b4_range": -9, "b4_spectral": "on", "b4_auto": "on"}), json!({"character": "warm", "b5_on": "on", "b5_range": 3, "b5_key": "sidechain"}), json!({"phase": "live"})] {
        p.apply(&set(&equalizer, params)).unwrap();
        control.sync(&p, &takes);
        play(30);
    }
    // each part alone, with its screen open
    for module in p.modules.clone() {
        control.sound(&module.id);
        for part in [1, 2, 0] {
            control.listen(&module.id, part);
            play(1);
        }
        assert_eq!(control.past(&module.id).1.len(), prodigee_core::engine::MOMENTS - 1);
    }
    // another shape of the rack arrives while it sounds
    let gone = p.modules.iter().find(|m| m.kind == "tape").unwrap().id.clone();
    p.apply(&p.ops_to_remove(&gone)).unwrap();
    control.sync(&p, &takes);
    play(20);
    control.stop();
    play(20);
    assert!(CATALOG.iter().any(|s| s.track == Track::Notes) && effects.len() > 10);
}

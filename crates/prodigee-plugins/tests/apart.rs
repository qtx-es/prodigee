//! Plugins in processes of their own, and what happens when these break. It is
//! apart from the other tests because where they go is of the whole process.

use prodigee_core::analysis::render;
use prodigee_core::engine::{Engine, Plan};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use prodigee_plugins::{Format, gather, host, is_broken, look, lost, problems, register, restart, tidy};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const SR: f64 = 48000.0;

fn file(name: &str) -> PathBuf {
    let mut folder = std::env::current_exe().unwrap();
    loop {
        assert!(folder.pop(), "cargo builds the examples with the tests");
        let file = folder.join("examples").join(name);
        if file.is_file() {
            return file;
        }
    }
}

fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    host(file("host"));
    tidy(&Project::default());
    problems();
    one
}

fn apply(p: &mut Project, ops: Value) {
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
}

/// A synth that holds a note, and goes through it at the double.
fn song() -> Project {
    let kind = register(&look(Format::Ladspa, &file("libtiny.so")).unwrap()[0]).kind;
    let mut p = Project::default();
    apply(&mut p, json!([
        {"op": "add", "kind": "synth", "id": "s"}, {"op": "add", "kind": kind, "id": "x"}, {"op": "add", "kind": "channel", "id": "c"},
        {"op": "connect", "from": "s.out", "to": "x.in"}, {"op": "connect", "from": "x.out", "to": "c.in"}, {"op": "set", "id": "x", "params": {"p2": 2}},
        {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 1600, "notes": [{"step": 0, "pitch": 48, "len": 1600}]}
    ]));
    p
}

fn plan(p: &Project) -> Box<Plan> {
    Box::new(Plan::of(p, &Takes::new(), SR, true, |_| Default::default()))
}

/// The processes of plugins that we have.
fn processes() -> Vec<i32> {
    let us = std::process::id().to_string();
    let all = std::fs::read_dir("/proc").unwrap().flatten().filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok());
    all.filter(|pid| {
        let of = |name| std::fs::read(format!("/proc/{pid}/{name}")).unwrap_or_default();
        let stat = String::from_utf8_lossy(&of("stat")).into_owned();
        let parent = stat.rsplit(')').next().and_then(|s| s.split_whitespace().nth(1)).map(str::to_string);
        parent.as_ref() == Some(&us) && String::from_utf8_lossy(&of("cmdline")).contains("--plugin")
    }).collect()
}

fn signal(pid: i32, name: &str) {
    assert!(std::process::Command::new("kill").args([name, &pid.to_string()]).status().unwrap().success());
}

/// How much louder it comes out than it goes in, and the longest that a block took.
fn blocks(engine: &mut Engine, n: usize) -> (f64, Duration) {
    let (mut a, mut b, mut worst) = (0.0, 0.0, Duration::ZERO);
    for _ in 0..n {
        let start = Instant::now();
        engine.step_block(|id, s| {
            let sum: f64 = s.l.iter().map(|x| x * x).sum();
            match id {
                "s" => a += sum,
                "x" => b += sum,
                _ => {}
            }
        });
        worst = worst.max(start.elapsed());
    }
    ((b / a).sqrt(), worst)
}

fn wait(what: &str, mut until: impl FnMut() -> bool) {
    let start = Instant::now();
    while !until() {
        assert!(start.elapsed() < Duration::from_secs(8), "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.03 * b
}

#[test]
fn it_sounds_the_same_from_another_process() {
    let _alone = alone();
    let p = song();
    let before = lost();
    let r = render(&p, &Takes::new(), SR, 0.0, 16.0, 0.0, &["s", "x"]);
    let (s, x) = (&r.tracks["s"][0], &r.tracks["x"][0]);
    assert!(s.iter().any(|v| v.abs() > 0.05));
    for i in 2000..90000 {
        assert!((x[i] - 2.0 * s[i]).abs() < 1e-5 || (x[i] - 2.0 * s[i - 10]).abs() < 1e-5, "{i}");
    }
    // it leaves when it is done
    assert_eq!(lost(), before);
    wait("it stays", || processes().is_empty());
    assert_eq!(problems(), Vec::<String>::new());
}

#[test]
fn one_that_breaks_does_not_take_the_song() {
    let _alone = alone();
    let mut p = song();
    let mut engine = Engine::new(plan(&p), SR);
    engine.handle(prodigee_core::engine::Message::Play);
    blocks(&mut engine, 200);
    assert!(near(blocks(&mut engine, 200).0, 2.0));
    p.apply(&gather(&p, true)).unwrap();
    let [pid] = processes()[..] else { panic!("one plugin, one process") };
    signal(pid, "-ABRT");
    let (_, worst) = blocks(&mut engine, 200);
    assert!(worst < Duration::from_millis(200), "{worst:?}");
    // the sound goes through as it came
    wait("nobody saw it", || is_broken("x"));
    let (ratio, _) = blocks(&mut engine, 200);
    assert!(near(ratio, 1.0), "{ratio}");
    let mut said = Vec::new();
    wait("nobody tells it", || {
        said.extend(problems());
        !said.is_empty()
    });
    assert!(said.len() == 1 && said[0].contains("Tiny Gain broke (signal 6)"), "{said:?}");
    // another plan does not start it again by itself, and what it had is kept
    engine.handle(prodigee_core::engine::Message::Plan(plan(&p)));
    assert!(is_broken("x") && processes().is_empty() && gather(&p, true).is_empty());
    restart("x");
    engine.handle(prodigee_core::engine::Message::Plan(plan(&p)));
    assert!(!is_broken("x"));
    blocks(&mut engine, 200);
    let (ratio, _) = blocks(&mut engine, 200);
    assert!(near(ratio, 2.0), "{ratio}");
    drop(engine);
    tidy(&Project::default());
    wait("it stays", || processes().is_empty());
}

#[test]
fn one_that_hangs_is_not_waited_for() {
    let _alone = alone();
    let mut p = song();
    let mut engine = Engine::new(plan(&p), SR);
    engine.handle(prodigee_core::engine::Message::Play);
    blocks(&mut engine, 100);
    let [pid] = processes()[..] else { panic!("one plugin, one process") };
    signal(pid, "-STOP");
    let start = Instant::now();
    blocks(&mut engine, 500);
    // only the first one waits
    assert!(start.elapsed() < Duration::from_millis(300), "{:?}", start.elapsed());
    // a knob that is moved meanwhile gets there when it comes back
    apply(&mut p, json!([{"op": "set", "id": "x", "params": {"p2": 3}}]));
    engine.handle(prodigee_core::engine::Message::Plan(plan(&p)));
    blocks(&mut engine, 20);
    signal(pid, "-CONT");
    wait("it does not come back", || near(blocks(&mut engine, 50).0, 3.0));
    assert!(!is_broken("x") && problems().is_empty());
}

#[test]
fn one_that_does_not_start_is_told_once() {
    let _alone = alone();
    let mut found = look(Format::Ladspa, &file("libtiny.so")).unwrap().remove(0);
    (found.path, found.id) = ("/nowhere/gone.so".into(), "78:gone".into());
    let kind = register(&found).kind;
    let mut p = Project::default();
    apply(&mut p, json!([{"op": "add", "kind": kind, "id": "x"}]));
    let before = lost();
    render(&p, &Takes::new(), SR, 0.0, 1.0, 0.0, &["x"]);
    assert_eq!((lost(), problems().len()), (before + 1, 1));
    (0..3).for_each(|_| drop(plan(&p)));
    assert_eq!(problems().len(), 1);
    assert!(is_broken("x"));
    restart("x");
    drop(plan(&p));
    assert_eq!(problems().len(), 1);
}

/// One that gives notes: those that it had down end, and the rest go as they come.
#[test]
fn no_note_hangs_when_it_breaks() {
    let _alone = alone();
    let found = look(Format::Clap, &file("libtiny_notes.so")).unwrap();
    let kind = register(found.iter().find(|f| f.player).unwrap()).kind;
    let mut p = Project::default();
    apply(&mut p, json!([{"op": "add", "kind": "synth", "id": "s"}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 64, "notes": [{"step": 0, "pitch": 48, "len": 8}, {"step": 16, "pitch": 50, "len": 4}]}]));
    p.apply(&p.ops_to_insert(kind, "s")).unwrap();
    let mut engine = Engine::new(plan(&p), SR);
    engine.handle(prodigee_core::engine::Message::Play);
    let mut down = std::collections::BTreeSet::new();
    let mut starts = 0;
    let mut until = |engine: &mut Engine, step: f64| {
        while engine.step < step {
            engine.step_block(|_, _| {});
            for n in engine.notes("s") {
                starts += (n.vel > 0.0) as usize;
                if n.vel > 0.0 { down.insert(n.pitch) } else { down.remove(&n.pitch) };
            }
        }
        (starts, down.len())
    };
    let (before, some) = until(&mut engine, 4.0);
    assert!(before > 0 && some > 0);
    let [pid] = processes()[..] else { panic!("one plugin, one process") };
    signal(pid, "-KILL");
    wait("it stays", || processes().is_empty());
    assert_eq!(until(&mut engine, 12.0), (before, 0));
    assert_eq!(until(&mut engine, 18.0), (before + 1, 1));
    assert_eq!(until(&mut engine, 24.0), (before + 1, 0));
}

/// What it costs to go to the other process and come back.
#[test]
fn it_is_affordable() {
    let _alone = alone();
    let p = song();
    let mut engine = Engine::new(plan(&p), SR);
    engine.handle(prodigee_core::engine::Message::Play);
    blocks(&mut engine, 500);
    let start = Instant::now();
    blocks(&mut engine, 5000);
    let with = start.elapsed();
    let mut q = p.clone();
    apply(&mut q, json!([{"op": "remove", "id": "x"}]));
    let mut engine = Engine::new(plan(&q), SR);
    engine.handle(prodigee_core::engine::Message::Play);
    blocks(&mut engine, 500);
    let start = Instant::now();
    blocks(&mut engine, 5000);
    let each = with.saturating_sub(start.elapsed()) / 5000;
    println!("{each:?} in each block, of {:?}", Duration::from_secs_f64(64.0 / SR));
    assert!(each < Duration::from_micros(300), "{each:?}");
}

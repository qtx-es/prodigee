//! With the plugins of a folder, which has inside `clap`, `vst3`, `vst`, `lv2`
//! and `ladspa`: `PRODIGEE_PLUGINS=/usr/lib cargo test -p prodigee-plugins`.
//! Without it there is nothing to look at.

use prodigee_core::analysis::render;
use prodigee_core::engine::{Engine, Message, Plan};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use prodigee_plugins::{Format, Found, look, register};
use serde_json::{Value, json};
use std::path::PathBuf;

const SR: f64 = 48000.0;

fn all() -> Vec<Found> {
    // each one in its process, as in the program; with PRODIGEE_INSIDE, in this one
    if std::env::var_os("PRODIGEE_INSIDE").is_none() {
        let folder = std::env::current_exe().unwrap();
        let program = folder.ancestors().map(|f| f.join("examples/host")).find(|f| f.is_file()).expect("cargo builds the examples with the tests");
        prodigee_plugins::host(program);
    }
    let Some(folder) = std::env::var_os("PRODIGEE_PLUGINS").map(PathBuf::from) else { return Vec::new() };
    let mut out = Vec::new();
    for (format, name, end) in [(Format::Clap, "clap", ".clap"), (Format::Vst3, "vst3", ".vst3"), (Format::Vst2, "vst", ".so"), (Format::Lv2, "lv2", ".lv2"), (Format::Ladspa, "ladspa", ".so")] {
        let mut files: Vec<_> = std::fs::read_dir(folder.join(name)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(end)).collect();
        files.sort();
        for file in files {
            match look(format, &file) {
                Ok(found) => out.extend(found),
                Err(e) => eprintln!("NOT OPENED {}: {e}", file.display()),
            }
        }
    }
    out
}

fn apply(p: &mut Project, ops: Value) {
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
}

fn level(x: &[f64]) -> f64 {
    10.0 * (x.iter().map(|x| x * x).sum::<f64>() / x.len().max(1) as f64).max(1e-15).log10()
}

/// A bar of a synth that goes through it, or of itself if it is an instrument.
fn song(f: &Found) -> Project {
    let kind = register(f).kind;
    let mut p = Project::default();
    let notes = json!([{"step": 0, "pitch": 48, "len": 6, "vel": 0.8}, {"step": 4, "pitch": 55, "len": 6, "vel": 0.8}]);
    if f.notes {
        apply(&mut p, json!([{"op": "add", "kind": kind, "id": "x"}, {"op": "add", "kind": "channel", "id": "x_ch"}, {"op": "connect", "from": "x.out", "to": "x_ch.in"}, {"op": "clip", "id": "x", "clip": 1, "start": 0, "len": 16, "notes": notes}]));
    } else if f.inputs.is_empty() {
        apply(&mut p, json!([{"op": "add", "kind": kind, "id": "x"}, {"op": "add", "kind": "channel", "id": "x_ch"}, {"op": "connect", "from": "x.out", "to": "x_ch.in"}]));
    } else {
        apply(&mut p, json!([{"op": "add", "kind": "synth", "id": "s"}, {"op": "add", "kind": kind, "id": "x"}, {"op": "add", "kind": "channel", "id": "x_ch"}, {"op": "connect", "from": "s.out", "to": "x.in"}, {"op": "connect", "from": "x.out", "to": "x_ch.in"}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 16, "notes": notes}]));
    }
    p
}

/// Those that are running are of the whole process, where a program has one
/// song: with several tests, each waits for the others.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn they_sound_and_remember() {
    let _alone = alone();
    let mut wrong = Vec::new();
    for f in all().into_iter().filter(|f| !f.player) {
        let mut p = song(&f);
        let name = format!("{} {}", f.format.title(), f.name);
        let sound = |p: &Project| render(p, &Takes::new(), SR, 0.0, 16.0, 0.0, &["x"]).tracks.remove("x").unwrap();
        let first = sound(&p);
        let [l, r] = &first;
        let same = sound(&p) == first;
        let mut line = format!("{name:<34} {} in {:?} out {:?} {:>3} knobs {}  {:6.1} dB {:6.1} dB", if f.notes { "plays" } else { "     " }, f.inputs, f.outputs, f.knobs.len(), if f.window { "window" } else { "      " }, level(l), level(r));
        if l.iter().chain(r).any(|x| !x.is_finite()) || level(l) < -90.0 && !["Imposer", "Stochas"].iter().any(|n| f.name.contains(n)) {
            wrong.push(format!("{name} is silent"));
        }
        // any knob that changes the sound, and the same after saving it
        let spec = register(&f);
        let moved = spec.params.iter().find_map(|q| {
            let value = if q.default > (q.min + q.max) / 2.0 { q.from_knob(0.1) } else { q.from_knob(0.9) };
            p.apply(&[Op::set("x", q.key, value)]).unwrap();
            let new = sound(&p);
            (new != first).then_some((q.label, q.show(q.clean(value)), new))
        });
        match moved {
            Some((knob, value, new)) => {
                line += &format!("  {knob} = {value}");
                let again = Project::from_json(&p.to_json()).unwrap();
                assert_eq!(again, p);
                // with some it depends on what was in the memory
                if same && sound(&p) == new && sound(&again) != new {
                    wrong.push(format!("{name} does not sound the same after opening the song"));
                }
            }
            None if !spec.params.is_empty() => line += "  NO KNOB CHANGES IT",
            None => {}
        }
        println!("{line}{}", if same { "" } else { "  (never the same twice)" });
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The one that is heard: its state goes to the song, and comes back.
#[test]
fn the_song_keeps_what_they_have() {
    let _alone = alone();
    for f in all().into_iter().filter(|f| !f.player) {
        let mut p = song(&f);
        p.apply(&[Op::Remove { id: "x_ch".into() }]).unwrap();
        // each one with its own name: they are for the whole process
        let mut q = p.clone();
        let id = format!("k{:x}", f.kind().bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)));
        for m in &mut q.modules {
            if m.id == "x" {
                m.id.clone_from(&id);
            }
        }
        q.cables.clear();
        let plan = |q: &Project| Box::new(Plan::of(q, &Takes::new(), SR, true, |_| Default::default()));
        let mut engine = Engine::new(plan(&q), SR);
        engine.step_block(|_, _| {});
        let spec = register(&f);
        if let Some(k) = spec.params.first() {
            let value = k.clean(k.from_knob(if k.to_knob(k.default) > 0.5 { 0.2 } else { 0.8 }));
            q.apply(&[Op::set(&id, k.key, value)]).unwrap();
            engine.handle(Message::Plan(plan(&q)));
            for _ in 0..2000 {
                engine.step_block(|_, _| {});
            }
            let ops = prodigee_plugins::gather(&q, true);
            q.apply(&ops).unwrap();
            assert!(!q.module(&id).unwrap().plugin.as_ref().unwrap().state.is_empty(), "{} keeps nothing", f.name);
            // a knob that goes back, but the state of before
            let kept = q.clone();
            q.apply(&[Op::set(&id, k.key, k.default)]).unwrap();
            engine.handle(Message::Plan(plan(&q)));
            for _ in 0..2000 {
                engine.step_block(|_, _| {});
            }
            engine.handle(Message::Plan(plan(&kept)));
            for _ in 0..2000 {
                engine.step_block(|_, _| {});
            }
            let news = prodigee_plugins::news(&kept);
            assert!(prodigee_plugins::gather(&kept, true).is_empty() || !news.is_empty() || f.format != Format::Clap, "{} {}: {news:?}", f.format.title(), f.name);
        }
        drop(engine);
        prodigee_plugins::tidy(&Project::default());
    }
}

fn module_position(p: &Project, id: &str) -> usize {
    Plan::new(&{
        let mut q = p.clone();
        // only the order matters, and not to make them again
        q.modules.iter_mut().filter(|m| m.id == id).for_each(|m| (m.kind, m.plugin) = ("synth".into(), None));
        q
    }, &Takes::new(), SR, |_| Default::default()).find(id).unwrap()
}

/// With a screen: they draw something in their windows, and these can be closed.
#[test]
fn their_windows_open() {
    let _alone = alone();
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};
    let Ok((server, screen)) = x11rb::connect(None) else { return };
    let root = &server.setup().roots[screen];
    let mut wrong = Vec::new();
    for f in all().into_iter().filter(|f| f.window && !f.player) {
        let name = format!("{} {}", f.format.title(), f.name);
        let mut p = song(&f);
        let id = format!("w{:x}", f.kind().bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)));
        p.modules.iter_mut().find(|m| m.id == "x").unwrap().id.clone_from(&id);
        p.cables.clear();
        let mut engine = Engine::new(Box::new(Plan::of(&p, &Takes::new(), SR, true, |_| Default::default())), SR);
        let start = std::time::Instant::now();
        if let Err(e) = prodigee_plugins::open(&id, &name) {
            wrong.push(format!("{name}: {e}"));
            continue;
        }
        assert!(prodigee_plugins::is_open(&id));
        while start.elapsed().as_millis() < 600 {
            engine.step_block(|_, _| {});
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let (w, h) = (root.width_in_pixels, root.height_in_pixels);
        let image = server.get_image(ImageFormat::Z_PIXMAP, root.root, 0, 0, w, h, !0).unwrap().reply().unwrap().data;
        let colors: std::collections::HashSet<[u8; 4]> = image.as_chunks::<4>().0.iter().copied().collect();
        if let Some(folder) = std::env::var_os("PRODIGEE_SHOTS") {
            let rgb: Vec<u8> = image.as_chunks::<4>().0.iter().flat_map(|c| [c[2], c[1], c[0]]).collect();
            let data = [format!("P6 {w} {h} 255\n").as_bytes(), &rgb].concat();
            std::fs::write(PathBuf::from(folder).join(format!("window {name}.ppm")), data).unwrap();
        }
        println!("{name}: {} colors", colors.len());
        // the mouse in its window moves the knob of the module, and only that one
        if f.name == "3 Band EQ" {
            use x11rb::protocol::xtest::ConnectionExt as _;
            let mouse = |kind: u8, detail: u8, x: i16, y: i16| {
                server.xtest_fake_input(kind, detail, 0, root.root, x, y, 0).unwrap();
                server.flush().unwrap();
                std::thread::sleep(std::time::Duration::from_millis(40));
            };
            let _ = prodigee_plugins::news(&p);
            mouse(6, 0, 81, 139);
            mouse(4, 1, 0, 0);
            for y in [130, 120, 110, 100, 90] {
                mouse(6, 0, 81, y);
                (0..30).for_each(|_| { engine.step_block(|_, _| {}); });
            }
            mouse(5, 1, 0, 0);
            (0..30).for_each(|_| { engine.step_block(|_, _| {}); });
            let news = prodigee_plugins::news(&p);
            println!("   {news:?}");
            let [prodigee_plugins::News::Knobs(who, values)] = &news[..] else { panic!("{name}: {news:?}") };
            let module = p.module(&id).unwrap();
            let low = module.spec().params.iter().find(|q| q.label == "Low").unwrap();
            assert!(*who == id && values.len() == 1 && values[0].0 == low.key && values[0].1 > low.default, "{name}: {news:?}");
            // the song is told, and the engine gets there slowly: its window has to stay
            p.apply(&[Op::set(&id, low.key, values[0].1)]).unwrap();
            let at = module_position(&p, &id);
            engine.handle(Message::Param { node: at, param: 0, value: values[0].1 as f64 });
            (0..2000).for_each(|_| { engine.step_block(|_, _| {}); });
            std::thread::sleep(std::time::Duration::from_millis(60));
            assert_eq!(prodigee_plugins::news(&p), [], "{name}");
            let saved = prodigee_plugins::gather(&p, true);
            assert!(matches!(&saved[..], [Op::State { .. }]));
            mouse(6, 0, 900, 700);
        }
        if colors.len() < 3 {
            wrong.push(format!("{name} draws nothing"));
        }
        prodigee_plugins::close(&id);
        assert!(!prodigee_plugins::is_open(&id));
        drop(engine);
        prodigee_plugins::tidy(&Project::default());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Those that give notes, before an instrument: what goes in and what comes out.
#[test]
fn their_notes_reach_the_instrument() {
    let _alone = alone();
    let mut wrong = Vec::new();
    for f in all().into_iter().filter(|f| f.player || f.sends) {
        let kind = register(&Found { player: true, ..f.clone() }).kind;
        let mut p = Project::default();
        apply(&mut p, json!([{"op": "add", "kind": "synth", "id": "s"}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": 48, "len": 6, "vel": 0.8}, {"step": 8, "pitch": 55, "len": 4, "vel": 0.5}]}]));
        p.apply(&p.ops_to_insert(kind, "s")).unwrap();
        let mut engine = Engine::new(Box::new(Plan::new(&p, &Takes::new(), SR, |_| Default::default())), SR);
        engine.handle(Message::Play);
        let (mut said, mut down) = (Vec::new(), std::collections::HashSet::new());
        let mut hear = |engine: &Engine| {
            for n in engine.notes("s") {
                if n.vel > 0.0 { down.insert(n.pitch) } else { down.remove(&n.pitch) };
                said.push(format!("{}{}", if n.vel > 0.0 { "+" } else { "-" }, n.pitch));
            }
        };
        while engine.step < 32.0 {
            engine.step_block(|_, _| {});
            hear(&engine);
        }
        engine.handle(Message::Stop);
        for _ in 0..200 {
            engine.step_block(|_, _| {});
            hear(&engine);
        }
        println!("{:<6} {:<28} {}{} {}", f.format.title(), f.name, if f.player { "notes" } else { "both " }, if f.window { " window" } else { "" }, said.iter().take(14).cloned().collect::<Vec<_>>().join(" "));
        if !down.is_empty() {
            wrong.push(format!("{} leaves {down:?}", f.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

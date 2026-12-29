use prodigee_core::analysis::{listen, measure, render};
use prodigee_core::engine::{Engine, Message, Plan};
use prodigee_core::catalog::{self, CATALOG, Param, SignalKind, Spec, Track};
use prodigee_core::document::Document;
use prodigee_core::ops::Op;
use prodigee_core::project::{Content, Project};
use prodigee_core::take::{Take, Takes};
use prodigee_core::{demo, file, live};
use std::sync::Arc;

fn ops(json: serde_json::Value) -> Vec<Op> {
    serde_json::from_value(json).unwrap()
}

fn project(json: serde_json::Value) -> Project {
    let mut p = Project::default();
    p.apply(&ops(json)).unwrap();
    p
}

/// A synth that plays one long note.
fn tone(params: serde_json::Value, pitch: u8) -> Project {
    project(serde_json::json!([
        {"op": "add", "kind": "synth", "id": "syn", "params": params},
        {"op": "add", "kind": "channel", "id": "syn_ch"},
        {"op": "clip", "id": "syn", "clip": 1, "start": 0, "len": 64, "notes": [{"step": 0, "pitch": pitch, "len": 64, "vel": 1}]},
        {"op": "connect", "from": "syn.out", "to": "syn_ch.in"}
    ]))
}

fn sound(p: &Project, takes: &Takes, steps: f64, id: &str) -> [Vec<f64>; 2] {
    render(p, takes, 48000.0, 0.0, steps as f32, 0.0, &[id]).tracks.remove(id).unwrap()
}

fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0f64, |m, x| if x.is_finite() { m.max(x.abs()) } else { f64::INFINITY })
}

#[test]
fn catalog_is_sane() {
    for s in CATALOG {
        let mut keys: Vec<_> = s.params.iter().map(|p| p.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), s.params.len(), "{} repeats a parameter", s.kind);
        for p in s.presets() {
            assert!(s.preset(p.name).is_ok(), "{}: {:?}", s.kind, s.preset(p.name).err());
        }
        for p in s.params {
            assert!(p.min < p.max && p.default >= p.min && p.default <= p.max && !p.key.is_empty(), "{}.{}", s.kind, p.key);
            let back = p.from_knob(p.to_knob(p.default));
            assert!((back - p.default).abs() <= p.default.abs() * 1e-3 + 1e-4, "{}.{}", s.kind, p.key);
        }
    }
}

#[test]
fn edits_are_all_or_nothing_and_explain_themselves() {
    let mut p = Project::default();
    let e = p.apply(&ops(serde_json::json!([
        {"op": "add", "kind": "synth", "id": "bass"},
        {"op": "set", "id": "bass", "params": {"cutof": 300}}
    ])));
    let e = e.unwrap_err();
    assert!(e.contains("operation 1") && e.contains("cutoff"), "{e}");
    assert_eq!(p, Project::default());

    p.apply(&ops(serde_json::json!([{"op": "add", "kind": "synth", "id": "bass", "params": {"cutoff": 1e9, "osc1": "square"}}]))).unwrap();
    assert_eq!(p.module("bass").unwrap().params["cutoff"], 16000.0);
    assert_eq!(p.module("bass").unwrap().params["osc1"], 1.0);
    for bad in [
        serde_json::json!([{"op": "remove", "id": "out"}]),
        serde_json::json!([{"op": "add", "kind": "synth", "id": "bass"}]),
        serde_json::json!([{"op": "add", "kind": "synth", "id": "My Bass"}]),
        serde_json::json!([{"op": "connect", "from": "bass.out", "to": "bass.cutoff_cv"}]),
        serde_json::json!([{"op": "clip", "id": "bass", "clip": 1, "start": 0, "len": 16, "audio": {"take": "x"}}]),
        serde_json::json!([{"op": "clip", "id": "bass", "clip": 1, "len": 16}]),
        serde_json::json!([{"op": "clip", "id": "bass", "clip": 1, "start": 0, "len": 32, "cycle": 16, "notes": [{"step": 16, "pitch": 40}]}]),
        serde_json::json!([{"op": "clip", "id": "out", "clip": 1, "start": 0, "len": 16, "notes": []}]),
        serde_json::json!([{"op": "loop", "on": true, "start": 16, "end": 16}]),
    ] {
        assert!(p.apply(&ops(bad.clone())).is_err(), "{bad}");
    }
}

#[test]
fn a_file_comes_back_the_same_and_old_ones_are_completed() {
    let p = demo::project();
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    let old = r#"{"version":2,"tempo":100,"modules":[{"id":"out","kind":"output"},{"id":"a","kind":"synth","params":{"gone":3}}],"cables":[]}"#;
    let old = Project::from_json(old).unwrap();
    assert_eq!(old.module("a").unwrap().params["cutoff"], 2000.0);
    assert!(!old.module("a").unwrap().params.contains_key("gone"));
    assert!(Project::from_json(&p.to_json().replace("\"synth\"", "\"theremin\"")).is_err());
}

#[test]
fn undo_joins_the_turns_of_a_knob() {
    let mut d = Document::new(demo::project(), Takes::new());
    let start = d.project().clone();
    for i in 0..10 {
        d.drag("cutoff", &[Op::set("bass", "cutoff", 300.0 + i as f32)]).unwrap();
    }
    d.seal();
    d.edit("tempo", &[Op::Tempo { bpm: 90.0 }]).unwrap();
    d.undo();
    assert_eq!(d.project().module("bass").unwrap().params["cutoff"], 309.0);
    d.undo();
    assert_eq!(*d.project(), start);
    d.redo();
    assert_eq!(d.project().module("bass").unwrap().params["cutoff"], 309.0);
}

#[test]
fn adding_by_hand_gives_a_channel() {
    let mut p = Project::default();
    for kind in ["synth", "audio", "reverb", "synth"] {
        p.apply(&p.ops_to_add(kind)).unwrap();
    }
    let cables: Vec<_> = p.cables.iter().map(|c| format!("{}>{}", c.from, c.to)).collect();
    assert_eq!(cables, ["synth1.out>synth1_ch.in", "audio1.out>audio1_ch.in", "synth2.out>synth2_ch.in"]);
    assert_eq!(p.channel_of("synth1").unwrap().id, "synth1_ch");
    p.apply(&p.ops_to_remove("synth1")).unwrap();
    assert!(p.module("synth1_ch").is_none());
    assert_eq!(demo::project().channel_of("bass").unwrap().id, "bass_ch", "through the echo");
}

#[test]
fn the_synth_is_in_tune() {
    let p = tone(serde_json::json!({"osc1": "sine", "mix": 0, "detune": 0, "cutoff": 16000, "a_sustain": 1}), 69);
    let [x, _] = sound(&p, &Takes::new(), 16.0, "syn");
    let crossings = x[24000..72000].windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    assert!((439..=441).contains(&crossings), "{crossings}");
}

/// Where a rim shot starts.
fn hits(x: &[f64]) -> Vec<f64> {
    let mut hits = Vec::new();
    let mut quiet = 2000;
    for (i, x) in x.iter().enumerate() {
        if x.abs() > 0.01 {
            if quiet > 1500 {
                hits.push(i as f64);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    hits
}

fn rims() -> Project {
    let notes: Vec<_> = (0..16).map(|s| serde_json::json!({"step": s, "pitch": 37, "vel": 1})).collect();
    project(serde_json::json!([
        {"op": "tempo", "bpm": 137},
        {"op": "add", "kind": "drums", "id": "kit", "params": {"rim_decay": 0.2}},
        {"op": "add", "kind": "channel", "id": "kit_ch"},
        {"op": "connect", "from": "kit.out", "to": "kit_ch.in"},
        {"op": "clip", "id": "kit", "clip": 1, "start": 0, "len": 128, "cycle": 16, "notes": notes}
    ]))
}

const RIM_STEP: f64 = 48000.0 * 15.0 / 137.0;

#[test]
fn notes_sound_once_and_on_time() {
    let [x, _] = sound(&rims(), &Takes::new(), 160.0, "kit");
    let hits = hits(&x);
    assert_eq!(hits.len(), 128, "eight turns, and nothing after the clip ends");
    for (n, hit) in hits.iter().enumerate() {
        assert!((hit - n as f64 * RIM_STEP).abs() < 5.0, "hit {n} at {hit}, not at {}", n as f64 * RIM_STEP);
    }
}

fn play(player: &mut live::Player, frames: usize) -> Vec<f64> {
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    player.render(&mut l.iter_mut().zip(r.iter_mut()));
    l.into_iter().map(f64::from).collect()
}

#[test]
fn the_loop_keeps_the_time() {
    let mut p = rims();
    // it does not start at a multiple of the block, nor does it last one
    p.apply(&ops(serde_json::json!([{"op": "loop", "on": true, "start": 3, "end": 10}]))).unwrap();
    let (mut control, mut player) = live::pair(&p, &Takes::new(), 48000.0);
    // the faders of a new desk take a block to go up
    play(&mut player, 640);
    control.play();
    let x = play(&mut player, (RIM_STEP * 59.5) as usize);
    let hits = hits(&x);
    assert_eq!(hits.len(), 60);
    // live, the song comes out as late as its effects, here only the limiter
    let late = prodigee_core::dsp::Limiter::LATE as f64;
    for (n, hit) in hits.iter().enumerate() {
        assert!((hit - late - n as f64 * RIM_STEP).abs() < 12.0, "hit {n} at {hit}");
    }
    assert!((3.0..=10.0).contains(&control.step()));
}

#[test]
fn everything_stops_after_stop() {
    let r = render(&demo::project(), &Takes::new(), 48000.0, 64.0, 32.0, 12.0, &["out"]);
    let end = &r.tracks["out"][0];
    assert!(peak(&end[end.len() - 4800..]) < 1e-3);
}

/// Every knob at both ends, on every module: no NaN and nothing gigantic.
#[test]
fn no_knob_breaks_the_sound() {
    let jobs: Vec<_> = CATALOG.iter().flat_map(|s| s.params.iter().flat_map(move |p| [p.min, p.max].map(|value| (*s, p, value)))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    let sample: Takes = [("t".to_string(), Arc::new(Take::new(44100.0, sine(300.0, 1.0).iter().map(|x| *x as f32).collect(), sine(301.0, 1.0).iter().map(|x| *x as f32).collect())))].into();
    let one = |s: &Spec, p: &Param, value: f32| {
        let mut project = tone(serde_json::json!({}), 40);
        let id = if s.kind == "output" { "out" } else { "x" };
        let mut list = Vec::new();
        if s.kind != "output" {
            list.push(Op::Add { kind: s.kind.into(), id: id.into(), params: Default::default() });
        }
        if s.sampler {
            list.push(Op::Sample { id: id.into(), take: Some("t".into()) });
        }
        if s.track == Track::Notes {
            list.extend(ops(serde_json::json!([{"op": "clip", "id": id, "clip": 1, "start": 0, "len": 8, "notes": [{"step": 0, "pitch": 38, "len": 3}, {"step": 1, "pitch": 60, "len": 3}, {"step": 2, "pitch": 91, "len": 2}]}])));
        }
        // the sections of the desk, working
        list.extend(s.params.iter().filter(|p| p.key.ends_with("_on")).map(|p| Op::set(id, p.key, 1.0)));
        list.push(Op::set(id, p.key, value));
        let wire = |a: String, b: String| Op::connect(a.try_into().unwrap(), b.try_into().unwrap());
        for port in s.inputs.iter().filter(|p| p.signal == SignalKind::Audio) {
            list.push(wire("syn.out".into(), format!("{id}.{}", port.key)));
        }
        if s.kind != "output" && s.outputs.first().is_some_and(|p| p.signal == SignalKind::Audio) {
            list.push(wire(format!("x.{}", s.outputs[0].key), "syn_ch.in".into()));
        }
        project.apply(&list).unwrap();
        let r = render(&project, &sample, 44100.0, 0.0, 8.0, 0.2, &[id, "out"]);
        for (track, [l, r]) in &r.tracks {
            let peak = peak(l).max(peak(r));
            if !(peak < 150.0 && l.iter().chain(r).all(|x| x.is_finite())) {
                wrong.lock().unwrap().push(format!("{}.{} = {value}: peak {peak} in {track}", s.kind, p.key));
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..16 {
            scope.spawn(|| {
                while let Some(&(s, p, value)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    one(s, p, value);
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_demo_is_a_reasonable_mix() {
    let heard = listen(&demo::project(), &Takes::new(), 5.0, 4.0);
    println!("{}", serde_json::to_string_pretty(&heard).unwrap());
    assert!((-18.0..-10.0).contains(&heard.mix.loudness_lufs));
    assert!(heard.mix.peak_db <= 0.0);
    assert!(heard.limiter_db < 3.0);
    for id in ["drums", "bass_ch", "pad_ch", "hall"] {
        assert!(heard.modules[id].peak_db > -30.0, "{id} does not sound");
    }
}

#[test]
fn loudness_of_a_known_tone() {
    // BS.1770: a 997 Hz sine at full scale in one channel is -3.01 LUFS
    let sine = sine(997.0, 3.0);
    let silence = vec![0.0; sine.len()];
    let report = measure(&[sine, silence], 48000.0);
    assert!((report.loudness_lufs + 3.0).abs() < 0.4, "{}", report.loudness_lufs);
}

fn sine(freq: f64, seconds: f64) -> Vec<f64> {
    (0..(48000.0 * seconds) as usize).map(|i| (std::f64::consts::TAU * freq * i as f64 / 48000.0).sin()).collect()
}

/// A track with a take, through a channel with these parameters.
fn desk(take: Vec<f64>, params: serde_json::Value) -> [Vec<f64>; 2] {
    let p = project(serde_json::json!([
        {"op": "add", "kind": "audio", "id": "a"},
        {"op": "add", "kind": "channel", "id": "a_ch", "params": params},
        {"op": "connect", "from": "a.out", "to": "a_ch.in"},
        {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 16, "audio": {"take": "t"}}
    ]));
    let takes = Takes::from([("t".to_string(), Arc::new(Take::of(48000.0, &take, &take)))]);
    sound(&p, &takes, 8.0, "a_ch")
}

fn level(x: &[f64]) -> f64 {
    20.0 * (x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).sqrt().log10() + 3.01
}

#[test]
fn the_desk_does_what_its_knobs_say() {
    let at = |freq: f64, params: serde_json::Value| level(&desk(sine(freq, 2.0), params)[0][24000..]);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 0.6, "{a} is not {b}");
    near(at(1000.0, serde_json::json!({})), 0.0);
    near(at(1000.0, serde_json::json!({"level": -12, "gain": 6})), -6.0);
    near(at(2500.0, serde_json::json!({"hmf": -9})), -9.0);
    near(at(2500.0, serde_json::json!({"hmf": -9, "eq_on": "off"})), 0.0);
    near(at(40.0, serde_json::json!({"lf": 6, "lf_freq": 200, "level": -6})), 0.0);
    near(at(100.0, serde_json::json!({"hpf_on": "on", "hpf": 200})), -12.3);
    // 20 dB over the threshold at 4:1 would be 5; it lets go a little in each cycle
    near(at(1000.0, serde_json::json!({"comp_on": "on", "comp_threshold": -20, "comp_ratio": 4})), -14.0);
    near(at(1000.0, serde_json::json!({"gain": -18, "gate_on": "on", "gate_threshold": -10, "gate_range": 20})), -38.0);
    assert!(at(1000.0, serde_json::json!({"mute": "on"})) < -100.0);
    let [l, r] = desk(sine(1000.0, 2.0), serde_json::json!({"pan": 1}));
    assert!(peak(&l[24000..]) < 1e-4 && peak(&r[24000..]) > 0.9);
}

#[test]
fn solo_silences_the_others_and_sends_come_back() {
    let mut p = demo::project();
    p.apply(&[Op::set("bass_ch", "solo", 1.0)]).unwrap();
    let r = render(&p, &Takes::new(), 48000.0, 64.0, 32.0, 0.0, &["drums_ch", "bass_ch", "hall"]);
    assert!(peak(&r.tracks["drums_ch"][0]) < 1e-6);
    assert!(peak(&r.tracks["bass_ch"][0]) > 0.05);
    assert!(peak(&r.tracks["hall"][0]) > 1e-4, "its reverb is heard");
}

#[test]
fn clips_play_the_part_of_the_take_that_they_say() {
    let ramp: Vec<f64> = (0..96000).map(|i| i as f64 / 96000.0).collect();
    let takes = Takes::from([("t".to_string(), Arc::new(Take::of(48000.0, &ramp, &ramp)))]);
    let mut p = project(serde_json::json!([
        {"op": "add", "kind": "audio", "id": "a"},
        {"op": "clip", "id": "a", "clip": 1, "start": 4, "len": 4, "audio": {"take": "t", "offset": 0.5}}
    ]));
    // at 120, a step is 6000 samples
    let [x, _] = sound(&p, &takes, 16.0, "a");
    assert_eq!(peak(&x[..24000]), 0.0);
    assert!((x[36000] - 0.375).abs() < 1e-3, "{}", x[36000]);
    assert_eq!(peak(&x[48100..]), 0.0);
    // cut in two it is still the same, except for the fades of the cut
    p.apply(&p.ops_to_split("a", 1, 6.5)).unwrap();
    assert_eq!(p.module("a").unwrap().clips.len(), 2);
    let [y, _] = sound(&p, &takes, 16.0, "a");
    let cut = (6.5 * 6000.0) as usize;
    assert!(x.iter().zip(&y).enumerate().all(|(i, (x, y))| (x - y).abs() < 1e-3 || i.abs_diff(cut) < 200));
}

#[test]
fn splitting_notes_changes_nothing() {
    let p = rims();
    let mut q = p.clone();
    q.apply(&q.ops_to_split("kit", 1, 37.0)).unwrap();
    assert_eq!(hits(&sound(&p, &Takes::new(), 130.0, "kit")[0]), hits(&sound(&q, &Takes::new(), 130.0, "kit")[0]));
}

#[test]
fn a_song_is_saved_with_its_takes() {
    let mut p = demo::project();
    p.apply(&ops(serde_json::json!([{"op": "clip", "id": "voice", "clip": 1, "start": 8, "len": 16, "audio": {"take": "take1", "offset": 0.25, "gain": -3}}]))).unwrap();
    let take = |freq| Arc::new(Take::of(44100.0, &sine(freq, 0.5), &sine(freq * 2.0, 0.5)));
    let takes = Takes::from([("take1".to_string(), take(300.0)), ("unused".to_string(), take(500.0))]);
    let (q, back) = file::load(&file::save(&p, &takes).unwrap()).unwrap();
    assert_eq!(q, p);
    assert_eq!(back.keys().collect::<Vec<_>>(), ["take1"]);
    let (a, b) = (&takes["take1"], &back["take1"]);
    assert_eq!((a.sr, a.left.len()), (b.sr, b.left.len()));
    assert!(a.right.iter().zip(&b.right).all(|(a, b)| (a - b).abs() < 1e-6));
    assert!(matches!(&q.module("voice").unwrap().clips[0].content, Content::Audio(s) if s.offset == 0.25));
    assert!(file::load(b"PK, but not really").is_err() && file::load(b"\xff\xfe").is_err());
}

/// What comes in while it records is kept from the exact point of the song,
/// without holes.
#[test]
fn recording_keeps_what_comes_in() {
    let mut p = demo::project();
    p.apply(&ops(serde_json::json!([{"op": "loop", "on": true, "start": 0, "end": 4}]))).unwrap();
    let (mut control, mut player) = live::pair(&p, &Takes::new(), 48000.0);
    let mut input = control.open_input().unwrap();
    let mut n = 0u32;
    let mut run = |player: &mut live::Player, frames: usize| {
        for _ in 0..frames / 480 {
            for _ in 0..480 {
                n += 1;
                let _ = input.push([n as f32, -(n as f32)]);
            }
            play(player, 480);
        }
    };
    run(&mut player, 4800);
    control.seek(32.0);
    run(&mut player, 480);
    // a bar of click before
    control.record(16.0, &[None]);
    assert!(control.recording());
    let bar = (48000.0 * 60.0 / 124.0 * 4.0) as usize;
    run(&mut player, bar / 480 * 480);
    assert!((32.0..32.1).contains(&control.step()), "it waits: {}", control.step());
    run(&mut player, 48000 * 3);
    assert!(control.step() > 50.0, "the loop does not cut it");
    control.stop();
    run(&mut player, 960);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let recorded = loop {
        if let Some(r) = control.recorded() {
            break r;
        }
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(recorded.start, 32.0);
    assert!((recorded.sounds[0].seconds() - 3.0).abs() < 0.03, "{}", recorded.sounds[0].seconds());
    let take = recorded.sounds[0].take(0.0);
    assert!(take.left.windows(2).all(|w| w[1] == w[0] + 1.0), "there are holes");
    assert_eq!(take.right[10], -take.left[10]);
    assert_eq!(recorded.sounds[0].take(1.0).right[10], take.left[10]);
    assert!(control.recorded().is_none() && !control.recording());
}

/// Changing the rack while it plays does not cut what is sounding.
#[test]
fn live_edits_keep_the_sound() {
    let takes = Takes::new();
    let mut p = tone(serde_json::json!({"a_sustain": 1}), 57);
    let (mut control, mut player) = live::pair(&p, &takes, 48000.0);
    control.play();
    play(&mut player, 10007);
    p.apply(&ops(serde_json::json!([{"op": "add", "kind": "reverb", "id": "far"}, {"op": "set", "id": "syn", "params": {"level": -10}}]))).unwrap();
    control.sync(&p, &takes);
    let after = play(&mut player, 3001);
    for part in after.chunks(500) {
        assert!(peak(part) > 0.01, "silence after the edit");
    }
    let jump = after.windows(2).fold(0f64, |m, w| m.max((w[1] - w[0]).abs()));
    assert!(jump < 0.25, "click of {jump}");
    // a note that is held when the song jumps does not hang
    control.seek(100.0);
    play(&mut player, 96000);
    assert!(peak(&play(&mut player, 1000)) < 1e-3, "the note hangs");
}

#[test]
fn the_description_for_the_ai_is_complete() {
    let text = catalog::describe();
    println!("{} characters", text.len());
    for s in CATALOG {
        assert!(text.contains(&format!("## {}\n", s.kind)));
        assert!(s.params.iter().filter(|p| s.twin(p).is_none()).all(|p| text.contains(&format!("- {}:", p.key))));
    }
}

/// Prism playing one long note, after the first tenth of a second.
fn prism(params: serde_json::Value, pitch: u8) -> [Vec<f64>; 2] {
    let p = project(serde_json::json!([
        {"op": "add", "kind": "prism", "id": "p", "params": {"drift": 0, "f1_type": "off", "e1_sustain": 1, "level": 0}},
        {"op": "set", "id": "p", "params": params},
        {"op": "clip", "id": "p", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": pitch, "len": 16, "vel": 1}]}
    ]));
    sound(&p, &Takes::new(), 12.0, "p").map(|x| x[4800..4800 + 32768].to_vec())
}

/// Power at each frequency, in bins of 48000 / 32768 Hz.
fn spectrum(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let mut re: Vec<f64> = x.iter().enumerate().map(|(i, x)| {
        // Blackman-Harris
        let t = std::f64::consts::TAU * i as f64 / n as f64;
        x * (0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos())
    }).collect();
    let mut im = vec![0.0; n];
    prodigee_core::dsp::fft(&mut re, &mut im);
    (0..n / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect()
}

const BIN: f64 = 48000.0 / 32768.0;

/// Decibels of what is not a harmonic, below the harmonics.
fn dirt(x: &[f64], freq: f64) -> f64 {
    let (mut good, mut bad) = (0.0, 1e-20);
    for (i, p) in spectrum(x).into_iter().enumerate().take((20000.0 / BIN) as usize).skip(20) {
        let away = (i as f64 * BIN / freq).fract();
        if away.min(1.0 - away) * freq < 6.0 * BIN { good += p } else { bad += p }
    }
    10.0 * (bad / good).log10()
}

#[test]
fn prism_is_in_tune() {
    for pitch in [33, 57, 81] {
        let freq = 440.0 * 2f64.powf((pitch as f64 - 69.0) / 12.0);
        for engine in ["wavetable", "spectral", "cloud", "modal", "string", "neural"] {
            for bow in [0.0, 0.6] {
                let [x, _] = prism(serde_json::json!({"a_engine": engine, "a_detune": 0, "decay": 8, "bow": bow}), pitch);
                let s = spectrum(&x);
                // the center of the peak near the fundamental
                let near = ((freq * 0.94 / BIN) as usize)..((freq * 1.06 / BIN) as usize + 2);
                let top = near.max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
                let (mut sum, mut all) = (0.0, 0.0);
                for i in top - 2..=top + 2 {
                    sum += s[i] * i as f64;
                    all += s[i];
                }
                let cents = 1200.0 * (sum / all * BIN / freq).log2();
                println!("{engine} {pitch} bow {bow}: {cents:.1} cents, peak {:.2}", peak(&x));
                // with a bow it settles slowly and has noise; besides, a bin is 1.5 Hz
                let limit = if bow > 0.0 { (0.6 / freq * 1731.0f64).max(3.0) } else { 3.0 };
                assert!(cents.abs() < limit, "{engine} at {pitch} is {cents} cents off");
            }
        }
    }
}

#[test]
fn prism_does_not_alias() {
    // a note whose harmonics do not fall over their own reflections
    let freq = 440.0 * 2f64.powf((91.0 - 69.0) / 12.0);
    for (warp, amount, limit) in [("none", 0.0, -75.0), ("bend", 0.6, -45.0), ("sync", 0.37, -45.0), ("formant", 0.5, -55.0), ("self", 0.5, -45.0), ("fold", 0.3, -35.0)] {
        // these two are meant for simple waves: with a saw, the feedback is noise by itself
        let table = if warp == "fold" || warp == "self" { 0.0 } else { 0.67 };
        let [x, _] = prism(serde_json::json!({"a_warp": warp, "a_warp_amt": amount, "a_shape": table}), 91);
        let dirt = dirt(&x, freq);
        println!("{warp}: {dirt:.1} dB");
        assert!(dirt < limit, "{warp}: {dirt} dB");
    }
}

/// Everything against everything, with the knobs that make it worse.
#[test]
fn prism_sounds_and_holds_in_every_position() {
    let choices = |key: &str| catalog::spec("prism").unwrap().param(key).unwrap().max as usize + 1;
    let mut cases = Vec::new();
    for engine in 0..choices("a_engine") {
        for warp in 0..choices("a_warp") {
            cases.push(serde_json::json!({"a_engine": engine, "a_warp": warp, "a_table": (engine + warp) % 8, "a_warp_amt": 0.8, "b_shape": 0.6, "stretch": 0.5}));
        }
        for bow in [0, 1] {
            cases.push(serde_json::json!({"a_engine": engine, "b_engine": engine, "b_level": 1, "stretch": 1, "bright": 1, "decay": 20, "bow": bow, "spot": 1, "a_unison": 7}));
        }
    }
    for filter in 0..choices("f1_type") {
        for cutoff in [20, 700, 20000] {
            cases.push(serde_json::json!({"a_unison": 7, "f1_type": filter, "f2_type": filter, "route": filter % 3, "f1_cutoff": cutoff, "f2_cutoff": cutoff, "f1_reso": 1, "f2_reso": 1, "f1_drive": 30, "b_level": 1}));
        }
    }
    for to in 0..choices("m1_to") {
        cases.push(serde_json::json!({"m1_from": "lfo1", "m1_to": to, "m1_amt": 1, "lfo1_shape": "chaos", "lfo1_rate": 40, "a_engine": to % 6, "m2_from": "random", "m2_to": to, "m2_amt": -1}));
    }
    for (n, case) in cases.into_iter().enumerate() {
        let pitch = [24, 60, 84][n % 3];
        let [l, r] = prism(case.clone(), pitch);
        let peak = peak(&l).max(peak(&r));
        assert!(peak < 6.0, "{case} at {pitch}: peak {peak}");
        // those of samples have none here
        let quiet = matches!(case["a_engine"].as_u64(), Some(6 | 7 | 9)) || case["f1_cutoff"] == 20 || case["a_warp"] == 7 || case["m1_to"] == 20;
        assert!(quiet || peak > 0.003, "{case} at {pitch} does not sound: {peak}");
    }
}

/// A module of Prism with a sample of a voice of 300 Hz, and what it gives.
fn sampler(params: serde_json::Value, pitch: u8) -> (Project, Takes, [Vec<f64>; 2]) {
    let wave: Vec<f64> = (0..96000).map(|i| (1..20).map(|n| (std::f64::consts::TAU * (300.0 * n as f64 * i as f64 / 48000.0).fract()).sin() / n as f64).sum::<f64>() * 0.4).collect();
    let take = Take::of(48000.0, &wave, &wave);
    let root = take.pitch().unwrap();
    let takes = Takes::from([("voice".to_string(), Arc::new(take))]);
    let p = project(serde_json::json!([
        {"op": "add", "kind": "prism", "id": "p", "params": {"drift": 0, "f1_type": "off", "e1_sustain": 1, "level": 0, "a_shape": 0}},
        {"op": "sample", "id": "p", "take": "voice"},
        {"op": "set", "id": "p", "params": {"root": root}},
        {"op": "set", "id": "p", "params": params},
        {"op": "clip", "id": "p", "clip": 1, "start": 0, "len": 32, "notes": [{"step": 0, "pitch": pitch, "len": 32, "vel": 1}]}
    ]));
    let x = sound(&p, &takes, 24.0, "p");
    (p, takes, x)
}

/// The strongest frequency.
fn top(x: &[f64]) -> f64 {
    let s = spectrum(x);
    let i = (1..s.len() - 1).max_by(|a, b| s[*a].total_cmp(&s[*b])).unwrap();
    let (a, b, c) = (s[i - 1].ln(), s[i].ln(), s[i + 1].ln());
    (i as f64 + 0.5 * (a - c) / (a - 2.0 * b + c)) * BIN
}

#[test]
fn samples_play_in_tune_and_loop() {
    let cents = |x: &[f64], pitch: f64| 1200.0 * (top(x) / (440.0 * 2f64.powf((pitch - 69.0) / 12.0))).log2();
    for pitch in [50, 69, 93] {
        let (_, _, [x, _]) = sampler(serde_json::json!({"a_engine": "sample", "looping": "on", "loop_start": 0.25, "loop_end": 0.75}), pitch);
        let off = cents(&x[4800..4800 + 32768], pitch as f64);
        assert!(off.abs() < 4.0, "{pitch}: {off} cents");
        // the sample lasts two seconds, and three octaves up a quarter of one
        assert!(peak(&x[130000..140000]) > 0.05, "{pitch} does not go on");
    }
    let (_, _, [x, _]) = sampler(serde_json::json!({"a_engine": "sample"}), 93);
    assert!(peak(&x[130000..]) < 1e-3, "without a loop it ends");
    let (_, _, [x, _]) = sampler(serde_json::json!({"a_engine": "sample", "looping": "on", "loop_start": 0.25, "loop_end": 0.75}), 93);
    let freq = 440.0 * 2f64.powf(2.0);
    let dirt = dirt(&x[2000..2000 + 32768], freq);
    println!("sample two octaves up: {dirt:.1} dB");
    assert!(dirt < -45.0, "{dirt}");
    // the grains stand still in the sample and still sound at the pitch of the note
    for scan in [0.0, 1.0, -1.0] {
        let (_, _, [x, _]) = sampler(serde_json::json!({"a_engine": "grains", "a_shape": 0.5, "a_unison": "8", "a_detune": 0, "grain": 0.2, "scan": scan}), 69);
        // grains can cancel the fundamental: any octave of the note is good
        let off = (cents(&x[4800..4800 + 32768], 69.0) + 600.0).rem_euclid(1200.0) - 600.0;
        assert!(off.abs() < 25.0, "scan {scan}: {off} cents");
        assert!(peak(&x[130000..]) > 0.05, "scan {scan} stops");
    }
}

#[test]
fn a_sampler_is_saved_with_its_sample() {
    let (p, takes, _) = sampler(serde_json::json!({}), 60);
    let (q, back) = file::load(&file::save(&p, &takes).unwrap()).unwrap();
    assert_eq!(q, p);
    assert!(back.contains_key("voice"));
    let mut p = p;
    assert!(p.apply(&ops(serde_json::json!([{"op": "sample", "id": "out", "take": "voice"}]))).is_err());
    p.apply(&ops(serde_json::json!([{"op": "sample", "id": "p"}]))).unwrap();
    assert_eq!(p.module("p").unwrap().sample, None);
}

#[test]
fn presets_sound_alike_in_level_and_respect_the_sample() {
    let mut names = std::collections::HashSet::new();
    let list = catalog::spec("prism").unwrap().presets();
    assert!(list.len() > 20);
    assert!(list.iter().all(|p| names.insert(p.name)), "a name is twice");
    let hear = |preset: &catalog::Preset| {
        let (mut p, takes, _) = sampler(serde_json::json!({"root": 61.5}), 60);
        p.apply(&ops(serde_json::json!([{"op": "preset", "id": "p", "name": preset.name}]))).unwrap_or_else(|e| panic!("{}: {e}", preset.name));
        let module = p.module("p").unwrap();
        assert_eq!(module.preset(), Some(preset.name));
        assert_eq!((module.params["root"], module.sample.as_deref()), (61.5, Some("voice")));
        // a chord where chords are played, for four seconds
        let pitches: &[i32] = match preset.group { "Bass" => &[36], "Lead" => &[69], _ => &[52, 59, 64] };
        let notes: Vec<_> = (0..4).flat_map(|n| pitches.iter().map(move |p| serde_json::json!({"step": n * 8, "pitch": p, "len": 7, "vel": 0.8}))).collect();
        p.apply(&ops(serde_json::json!([{"op": "clip", "id": "p", "clip": 1, "notes": notes}]))).unwrap();
        let track = sound(&p, &takes, 32.0, "p");
        let heard = measure(&track, 48000.0);
        println!("{:8} {:20} {:6.1} LUFS, peak {:5.1}", preset.group, preset.name, heard.loudness_lufs, heard.peak_db);
        let right = (-24.0..=-16.0).contains(&heard.loudness_lufs) && heard.peak_db < -1.0;
        (!right).then_some((preset.name, heard.loudness_lufs, heard.peak_db))
    };
    let wrong: Vec<_> = std::thread::scope(|s| {
        let each: Vec<_> = list.iter().map(|p| s.spawn(move || hear(p))).collect();
        each.into_iter().filter_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "too loud or too quiet: {wrong:?}");
    let mut p = Project::default();
    let e = p.apply(&ops(serde_json::json!([{"op": "add", "kind": "prism", "id": "p"}, {"op": "preset", "id": "p", "name": "nope"}]))).unwrap_err();
    assert!(e.contains("acid"), "{e}");
}

/// The network answers to what it should: the place in the map, how hard the
/// note is played and the time that goes by.
#[test]
fn the_network_plays_different_instruments() {
    let play = |shape: f64, spot: f64| prism(serde_json::json!({"a_engine": "neural", "a_shape": shape, "spot": spot, "vel": 0}), 57);
    let color = |[x, _]: &[Vec<f64>; 2]| -> Vec<f64> {
        let s = spectrum(x);
        let levels: Vec<f64> = (1..16).map(|n| { let i = (220.0 * n as f64 / BIN) as usize; s[i - 4..i + 6].iter().sum::<f64>() }).collect();
        let all: f64 = levels.iter().sum();
        levels.iter().map(|l| 10.0 * (l / all + 1e-5).log10()).collect()
    };
    let corners: Vec<_> = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)].into_iter().map(|(x, y)| play(x, y)).collect();
    for (i, a) in corners.iter().enumerate() {
        assert!((0.01..3.0).contains(&peak(&a[0])), "corner {i}: {}", peak(&a[0]));
        for b in &corners[..i] {
            let apart = color(a).iter().zip(color(b)).map(|(a, b)| (a - b).abs()).sum::<f64>() / 15.0;
            assert!(apart > 2.0, "two corners sound the same: {apart} dB");
        }
    }
}

/// With the song stopped too, a key sounds until it is let go.
#[test]
fn keys_play_by_hand() {
    let p = project(serde_json::json!([
        {"op": "add", "kind": "synth", "id": "syn", "params": {"a_sustain": 1, "a_release": 0.01}},
        {"op": "add", "kind": "channel", "id": "syn_ch"},
        {"op": "connect", "from": "syn.out", "to": "syn_ch.in"}
    ]));
    let (mut control, mut player) = live::pair(&p, &Takes::new(), 48000.0);
    control.key("syn", 60, 0.8);
    control.key("syn", 64, 0.8);
    play(&mut player, 48000);
    assert!(peak(&play(&mut player, 4800)) > 0.02);
    control.key("syn", 60, 0.0);
    play(&mut player, 9600);
    assert!(peak(&play(&mut player, 4800)) > 0.02, "the other goes on");
    control.key("syn", 64, 0.0);
    // pressed and let go in the same block: it does not stay
    control.key("syn", 67, 0.8);
    control.key("syn", 67, 0.0);
    play(&mut player, 24000);
    assert!(peak(&play(&mut player, 4800)) < 1e-3, "it hangs");
}

/// What is played over the song falls where it was played, also around the loop.
#[test]
fn what_is_played_by_hand_becomes_notes() {
    let mut p = project(serde_json::json!([
        {"op": "tempo", "bpm": 120},
        {"op": "add", "kind": "synth", "id": "syn"},
        {"op": "add", "kind": "channel", "id": "syn_ch"},
        {"op": "connect", "from": "syn.out", "to": "syn_ch.in"},
        {"op": "loop", "on": true, "start": 0, "end": 16}
    ]));
    let (mut control, mut player) = live::pair(&p, &Takes::new(), 48000.0);
    let mut midi = control.open_keyboard().unwrap();
    control.aim(Some("syn"));
    control.record(0.0, &[]);
    // a step is 6000 samples: on the panel at 2, on the MIDI keyboard at 14, held around the end
    play(&mut player, 12000);
    control.key("syn", 60, 0.7);
    play(&mut player, 6000);
    control.key("syn", 60, 0.0);
    play(&mut player, 66000);
    midi.push([0x90, 64, 127]).unwrap();
    play(&mut player, 6000);
    // the pedal keeps it after the key goes up
    midi.push([0xb0, 64, 127]).unwrap();
    midi.push([0x80, 64, 0]).unwrap();
    play(&mut player, 12000);
    midi.push([0xb0, 64, 0]).unwrap();
    play(&mut player, 960);
    assert!(control.step() < 2.0, "the loop turns");
    control.stop();
    play(&mut player, 480);
    let played = control.performed();
    assert!(control.recorded().is_some());
    assert_eq!(played.len(), 2, "{played:?}");
    let late = 128.0 / 6000.0;
    for ((id, n), (start, len, pitch)) in played.iter().zip([(2.0, 1.0, 60), (14.0, 3.0, 64)]) {
        assert!(id == "syn" && n.pitch == pitch && (n.start - start).abs() < late && (n.len - len).abs() < late, "{n:?}");
    }
    let mut made = Default::default();
    for (id, n) in &played {
        let ops = p.ops_to_play(id, std::slice::from_ref(n), &mut made);
        p.apply(&ops).unwrap();
    }
    let clips = &p.module("syn").unwrap().clips;
    assert_eq!((clips.len(), clips[0].start, clips[0].len), (1, 0.0, 16.0));
    p.apply(&p.ops_to_quantize("syn", 1, 1.0)).unwrap();
    let Content::Notes(notes) = &p.module("syn").unwrap().clips[0].content else { panic!() };
    assert_eq!(notes.iter().map(|n| n.step).collect::<Vec<_>>(), [2.0, 14.0]);
}

#[test]
fn takes_keep_every_bit_and_change_rate_cleanly() {
    let x: Vec<f32> = (0..44100).map(|i| 1.7 * (i as f32 * 0.3).sin()).collect();
    let mut data = Vec::new();
    prodigee_core::wav::write(&mut data, 44100, &x, &x, prodigee_core::wav::Format::Float).unwrap();
    assert_eq!(*prodigee_core::wav::read(&data).unwrap().left, x, "also over 0 dB");
    // at another rate: the same tone, and nothing else over -90 dB
    for (sr, to, freq) in [(44100.0, 48000.0, 9000.0), (96000.0, 48000.0, 9000.0), (96000.0, 48000.0, 30000.0)] {
        let x: Vec<f64> = (0..sr as usize).map(|i| (std::f64::consts::TAU * freq * i as f64 / sr).sin()).collect();
        let take = Take::at_rate(&Arc::new(Take::of(sr, &x, &x)), to as f32);
        assert!(take.left.len().abs_diff(to as usize) <= 1);
        let wrong = (2000..46000).map(|i| {
            let want = if freq < 24000.0 { (std::f64::consts::TAU * freq * i as f64 / to).sin() } else { 0.0 };
            (take.left[i] as f64 - want).abs()
        }).fold(0f64, f64::max);
        assert!(20.0 * wrong.log10() < -80.0, "{sr} to {to}: {} dB", 20.0 * wrong.log10());
    }
}

#[test]
fn effects_go_in_and_out_of_a_track() {
    let mut p = demo::project();
    let before = p.cable_to("bass_ch", "in").unwrap().from.clone();
    p.apply(&p.ops_to_insert("tape", "bass")).unwrap();
    assert_eq!(p.cable_to("bass_ch", "in").unwrap().from.module, "tape1");
    assert_eq!(p.cable_to("tape1", "in").unwrap().from, before);
    p.apply(&p.ops_to_insert("comp", "bass")).unwrap();
    assert_eq!(p.cable_to("comp1", "in").unwrap().from.module, "tape1", "the last one goes at the end");
    p.apply(&p.ops_to_remove("tape1")).unwrap();
    assert_eq!(p.cable_to("comp1", "in").unwrap().from, before);
    p.apply(&p.ops_to_remove("comp1")).unwrap();
    assert_eq!(p.cable_to("bass_ch", "in").unwrap().from, before);
    assert!(p.module("bass_ch").is_some());
    assert!(p.ops_to_insert("synth", "bass").is_empty() && p.ops_to_insert("comp", "hall").is_empty());
}

/// An effect in a send, and others in the channels: all sound at once.
#[test]
fn everything_arrives_together_also_from_the_sends() {
    let mut p = project(serde_json::json!([
        {"op": "tempo", "bpm": 120},
        {"op": "add", "kind": "audio", "id": "a"}, {"op": "add", "kind": "audio", "id": "b"},
        {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 8, "audio": {"take": "t"}},
        {"op": "clip", "id": "b", "clip": 1, "start": 0, "len": 8, "audio": {"take": "t"}},
        {"op": "add", "kind": "channel", "id": "a_ch", "params": {"send1": 0}}, {"op": "add", "kind": "channel", "id": "b_ch"},
        {"op": "add", "kind": "tape", "id": "slow", "params": {"mix": 0}},
        {"op": "add", "kind": "limiter", "id": "par", "params": {}},
        {"op": "connect", "from": "a.out", "to": "slow.in"}, {"op": "connect", "from": "slow.out", "to": "a_ch.in"},
        {"op": "connect", "from": "b.out", "to": "b_ch.in"},
        {"op": "connect", "from": "out.send1", "to": "par.in"}, {"op": "connect", "from": "par.out", "to": "out.return1"}
    ]));
    let mut click = vec![0.0; 24000];
    click[6000] = 0.2;
    let takes: Takes = [("t".to_string(), Arc::new(Take::of(48000.0, &click, &click)))].into();
    let [l, _] = sound(&p, &takes, 8.0, "out");
    // three times the same, in the same sample, with only the ripple of a filter around
    let top = l.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    assert_eq!(top.0, 6000, "{top:?}");
    assert!((top.1 - 0.6).abs() < 0.05, "{top:?}");
    assert!(l[..5940].iter().chain(&l[6060..]).all(|x| x.abs() < 1e-3));
    p.apply(&p.ops_to_remove("par")).unwrap();
    assert!((peak(&sound(&p, &takes, 8.0, "out")[0]) - 0.4).abs() < 0.01);
}

/// Effects over the whole mix, with others that are late in a channel and in a send.
#[test]
fn the_master_takes_inserts() {
    let mut p = demo::project();
    let plain = sound(&p, &Takes::new(), 32.0, "out");
    // what goes through the insert goes through nothing: all is the same, and in time
    p.apply(&p.ops_to_insert("tape", "out")).unwrap();
    p.apply(&ops(serde_json::json!([{"op": "set", "id": "tape1", "params": {"mix": 0}}]))).unwrap();
    p.apply(&p.ops_to_insert("comp", "bass")).unwrap();
    p.apply(&ops(serde_json::json!([{"op": "set", "id": "comp1", "params": {"mix": 0}}]))).unwrap();
    assert_eq!(p.cable_to("tape1", "in").unwrap().from.to_string(), "out.insert_send");
    let with = sound(&p, &Takes::new(), 32.0, "out");
    let far = plain[0].iter().zip(&with[0]).skip(200).map(|(a, b)| (a - b).abs()).fold(0f64, f64::max);
    assert!(far < 2e-3, "{far}");
    p.apply(&p.ops_to_insert("limiter", "out")).unwrap();
    assert_eq!(p.cable_to("limiter1", "in").unwrap().from.module, "tape1");
    p.apply(&p.ops_to_remove("limiter1")).unwrap();
    p.apply(&p.ops_to_remove("tape1")).unwrap();
    p.apply(&p.ops_to_remove("comp1")).unwrap();
    let after = sound(&p, &Takes::new(), 32.0, "out");
    assert!(plain[0].iter().zip(&after[0]).skip(200).all(|(a, b)| (a - b).abs() < 2e-3), "the cable from the master to itself is not left");
}

/// A machine that sends its clock with a jitter of up to two milliseconds, and a
/// sound card that asks for 512 samples each time.
struct Outside {
    pulses: rtrb::Producer<prodigee_core::follow::Pulse>,
    player: live::Player,
    made: usize,
    /// When its next tick goes out, and how many there were since it started.
    next: f64,
    ticks: i64,
    bpm: f64,
    running: bool,
    noise: prodigee_core::dsp::Noise,
    out: Vec<f32>,
}

impl Outside {
    fn now(&self) -> f64 {
        10.0 + self.made as f64 / 48000.0
    }

    fn say(&mut self, beat: prodigee_core::follow::Beat) {
        self.pulses.push(prodigee_core::follow::Pulse { at: self.now(), beat }).unwrap();
    }

    fn run(&mut self, seconds: f64) {
        let end = self.now() + seconds;
        while self.now() < end {
            while self.next <= self.now() {
                let at = self.next + self.noise.tick().abs() * 0.002;
                self.pulses.push(prodigee_core::follow::Pulse { at, beat: prodigee_core::follow::Beat::Tick }).unwrap();
                self.next += 60.0 / self.bpm / 24.0;
                self.ticks += self.running as i64;
            }
            self.player.wake(self.now() + self.noise.tick().abs() * 0.001);
            let (mut l, mut r) = ([0f32; 512], [0f32; 512]);
            self.player.render(&mut l.iter_mut().zip(&mut r));
            self.out.extend(l);
            self.made += 512;
        }
    }

    /// The step where it is now.
    fn step(&self) -> f64 {
        (self.ticks - 1) as f64 / 6.0 + (self.now() - (self.next - 60.0 / self.bpm / 24.0)) * self.bpm / 15.0
    }
}

#[test]
fn it_follows_the_clock_of_another_machine() {
    use prodigee_core::follow::Beat;
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(serde_json::json!([
        {"op": "add", "kind": "synth", "id": "s", "params": {"a_attack": 0.002}}, {"op": "add", "kind": "channel", "id": "c"}, {"op": "connect", "from": "s.out", "to": "c.in"},
        {"op": "tempo", "bpm": 90},
        {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 64, "cycle": 4, "notes": [{"step": 0, "pitch": 60, "len": 1}]}
    ])).unwrap()).unwrap();
    let (mut control, player) = live::pair(&p, &Takes::new(), 48000.0);
    let pulses = control.follow().unwrap();
    // what is played is heard 20 ms later
    control.shared.output_delay.store(0.02f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
    let mut o = Outside { pulses, player, made: 0, next: 10.0, ticks: 0, bpm: 126.0, running: false, noise: prodigee_core::dsp::Noise::new(5), out: Vec::new() };
    let sync = |c: &mut live::Controller| c.sync(&p, &Takes::new());
    o.run(1.5);
    sync(&mut control);
    assert!(!control.playing() && (control.outside().unwrap() - 126.0).abs() < 0.11, "{:?}", control.outside());
    // the button of play does nothing by itself, and what is recorded waits
    control.play();
    control.record(0.0, &[None, Some("nobody".into())]);
    o.run(0.1);
    sync(&mut control);
    assert!(!control.playing() && control.recording() && control.step() == 0.0);

    let before = o.out.len();
    o.say(Beat::Start);
    (o.running, o.ticks) = (true, 0);
    o.run(0.2);
    sync(&mut control);
    assert!(control.playing());
    // the first note is not lost
    assert!(o.out[before..].iter().any(|x| x.abs() > 0.01));
    o.run(2.0);
    // what is heard now left the engine 20 ms ago
    let error = |o: &Outside, c: &live::Controller| (c.step() as f64 - o.step()) * 15.0 / o.bpm - 0.02;
    for _ in 0..40 {
        o.run(0.1);
        assert!(error(&o, &control).abs() < 0.004, "{} s at {}", error(&o, &control), control.step());
    }
    // it changes a little, and a lot
    for bpm in [128.0, 170.0, 80.0] {
        o.bpm = bpm;
        // here time goes faster than for who writes it down
        std::thread::sleep(std::time::Duration::from_millis(100));
        o.run(4.0);
        sync(&mut control);
        assert!((control.outside().unwrap() as f64 - bpm).abs() < 0.11, "{:?}", control.outside());
        assert!(error(&o, &control).abs() < 0.004, "{bpm}: {} s", error(&o, &control));
    }
    // it stops, and what was recorded is there
    o.say(Beat::Stop);
    o.running = false;
    o.run(0.1);
    sync(&mut control);
    assert!(!control.playing() && !control.recording());
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let recorded = loop {
        if let Some(r) = control.recorded() {
            break r;
        }
        assert!(std::time::Instant::now() < limit);
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!((recorded.start, recorded.sounds.len()), (0.0, 2));
    assert!(recorded.sounds.iter().all(|s| s.turns.is_empty() && (s.seconds() - 18.47).abs() < 0.03), "{}", recorded.sounds[0].seconds());
    // from another place
    o.say(Beat::Place(48));
    o.say(Beat::Continue);
    (o.running, o.ticks) = (true, 48 * 6);
    o.run(2.0);
    sync(&mut control);
    assert!(control.playing() && error(&o, &control).abs() < 0.004, "{}", error(&o, &control));
    // stopped here, it waits until the other starts again
    control.stop();
    o.run(0.5);
    sync(&mut control);
    assert!(!control.playing());
    control.play();
    o.run(1.5);
    sync(&mut control);
    assert!(control.playing() && error(&o, &control).abs() < 0.004);
    // the cable is pulled
    o.next = f64::INFINITY;
    o.run(1.0);
    sync(&mut control);
    assert!(!control.playing());
    control.follow_nobody();
    control.play();
    o.run(0.1);
    assert!(control.playing() && control.outside().is_none());
}

/// A track of audio records what a channel gives, in its place although an
/// effect takes long.
#[test]
fn a_channel_is_recorded_while_it_plays() {
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(serde_json::json!([
        {"op": "add", "kind": "synth", "id": "s"}, {"op": "add", "kind": "equalizer", "id": "e", "params": {"phase": "linear", "b1_on": "on", "b1_gain": 4}},
        {"op": "add", "kind": "channel", "id": "c", "params": {"level": -3, "pan": 0.4}}, {"op": "connect", "from": "s.out", "to": "e.in"}, {"op": "connect", "from": "e.out", "to": "c.in"},
        {"op": "add", "kind": "audio", "id": "a", "params": {"rec": "on"}}, {"op": "add", "kind": "channel", "id": "a_ch"}, {"op": "connect", "from": "a.out", "to": "a_ch.in"},
        {"op": "add", "kind": "audio", "id": "all"}, {"op": "connect", "from": "out.insert_send", "to": "all.in"},
        {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 32, "notes": [{"step": 0, "pitch": 60, "len": 3}, {"step": 9, "pitch": 48, "len": 6}]}
    ])).unwrap()).unwrap();
    let mut without = p.clone();
    without.apply(&serde_json::from_value::<Vec<Op>>(serde_json::json!([{"op": "connect", "from": "c.out", "to": "a.in"}])).unwrap()).unwrap();
    std::mem::swap(&mut p, &mut without);
    // the tracks that listen do not make the song later
    let latency = |p: &Project| Engine::new(Box::new(Plan::new(p, &Takes::new(), 48000.0, |_| Default::default())), 48000.0).latency();
    assert!(latency(&p) > 1000 && latency(&p) == latency(&without));
    let (mut control, mut player) = live::pair(&p, &Takes::new(), 48000.0);
    control.record(0.0, &[Some("a".into()), Some("all".into())]);
    play(&mut player, 48000);
    // another plan comes in the middle
    let mut q = p.clone();
    q.apply(&q.ops_to_add("lfo")).unwrap();
    control.sync(&q, &Takes::new());
    play(&mut player, 48000);
    control.stop();
    play(&mut player, 960);
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let recorded = loop {
        if let Some(r) = control.recorded() {
            break r;
        }
        assert!(std::time::Instant::now() < limit);
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let r = render(&p, &Takes::new(), 48000.0, 0.0, 16.0, 0.0, &["c"]);
    let c = &r.tracks["c"];
    let part = recorded.of("a").unwrap();
    assert_eq!(part.from.as_deref(), Some("a"));
    let (take, skip) = (part.take(0.0), (part.delay * 48000.0).round() as usize);
    let top = c[0].iter().fold(0f64, |m, x| m.max(x.abs()));
    assert!(top > 0.02);
    for i in 0..88000 {
        for (side, new) in [&take.left, &take.right].into_iter().enumerate() {
            assert!((new[skip + i] as f64 - c[side][i]).abs() < top * 1e-3, "{side} {i}: {} {}", new[skip + i], c[side][i]);
        }
    }
    // the only sound of the mix is that one
    let all = recorded.of("all").unwrap();
    let mix = all.take(0.0);
    let late = (all.delay * 48000.0).round() as usize;
    assert!((1000..88000).any(|i| mix.left[late + i].abs() > 0.01));
    assert!((0..88000).all(|i| (mix.left[late + i] as f64 - c[0][i]).abs() < top * 1e-3));
}

/// A module that has nothing to do does not work, and wakes up as if it had.
#[test]
fn what_is_silent_rests() {
    let ops = serde_json::json!([
        {"op": "add", "kind": "drums", "id": "s"}, {"op": "add", "kind": "amp", "id": "a"}, {"op": "add", "kind": "space", "id": "r"},
        {"op": "add", "kind": "channel", "id": "c"},
        {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 256, "notes": [{"step": 8, "pitch": 36, "len": 2}, {"step": 192, "pitch": 36, "len": 2}]},
        {"op": "connect", "from": "s.out", "to": "a.in"}, {"op": "connect", "from": "a.out", "to": "r.in"}, {"op": "connect", "from": "r.out", "to": "c.in"}
    ]);
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    let mut engine = Engine::new(Box::new(Plan::new(&p, &Takes::new(), 48000.0, |_| Default::default())), 48000.0);
    let _ = engine.handle(Message::Play);
    // 192 steps are 24 s at 120
    let run = |engine: &mut Engine, seconds: f64| -> f64 {
        let mut top = 0f64;
        for _ in 0..(seconds * 750.0) as usize {
            engine.step_block(|id, s| if id == "out" { top = s.l.iter().fold(top, |m, x| m.max(x.abs())) });
        }
        top
    };
    let first = run(&mut engine, 2.0);
    run(&mut engine, 20.0);
    let resting: Vec<_> = engine.costs().filter(|c| c.1 < 1e-5).map(|c| c.0.to_string()).collect();
    assert!(["s", "a", "r", "c"].iter().all(|id| resting.iter().any(|r| r == id)), "{resting:?}");
    run(&mut engine, 1.9);
    let second = run(&mut engine, 2.1);
    assert!(first > 0.01 && (second / first - 1.0).abs() < 0.02, "{first} {second}");
}

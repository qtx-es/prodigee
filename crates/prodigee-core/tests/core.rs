use prodigee_core::analysis::{listen, measure, render};
use prodigee_core::catalog::{self, CATALOG, SignalKind};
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

fn sound(p: &Project, takes: &Takes, steps: f32, id: &str) -> [Vec<f32>; 2] {
    render(p, takes, 48000.0, 0.0, steps, 0.0, &[id]).tracks.remove(id).unwrap()
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0f32, |m, x| if x.is_finite() { m.max(x.abs()) } else { f32::INFINITY })
}

#[test]
fn catalog_is_sane() {
    for s in CATALOG {
        let mut keys: Vec<_> = s.params.iter().map(|p| p.key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), s.params.len(), "{} repeats a parameter", s.kind);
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
fn hits(x: &[f32]) -> Vec<f64> {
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

fn play(player: &mut live::Player, frames: usize) -> Vec<f32> {
    let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
    player.render(&mut l.iter_mut().zip(r.iter_mut()));
    l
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
    for (n, hit) in hits.iter().enumerate() {
        assert!((hit - n as f64 * RIM_STEP).abs() < 12.0, "hit {n} at {hit}");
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
    for s in CATALOG {
        for p in s.params {
            for value in [p.min, p.max] {
                let mut project = tone(serde_json::json!({}), 40);
                let id = if s.kind == "output" { "out" } else { "x" };
                let mut list = Vec::new();
                if s.kind != "output" {
                    list.push(Op::Add { kind: s.kind.into(), id: id.into(), params: Default::default() });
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
                let r = render(&project, &Takes::new(), 44100.0, 0.0, 8.0, 0.2, &[id, "out"]);
                for (track, [l, r]) in &r.tracks {
                    let peak = peak(l).max(peak(r));
                    assert!(peak < 150.0, "{}.{} = {value}: peak {peak} in {track}", s.kind, p.key);
                }
            }
        }
    }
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

fn sine(freq: f32, seconds: f32) -> Vec<f32> {
    (0..(48000.0 * seconds) as usize).map(|i| (std::f32::consts::TAU * freq * i as f32 / 48000.0).sin()).collect()
}

/// A track with a take, through a channel with these parameters.
fn desk(take: Vec<f32>, params: serde_json::Value) -> [Vec<f32>; 2] {
    let p = project(serde_json::json!([
        {"op": "add", "kind": "audio", "id": "a"},
        {"op": "add", "kind": "channel", "id": "a_ch", "params": params},
        {"op": "connect", "from": "a.out", "to": "a_ch.in"},
        {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 16, "audio": {"take": "t"}}
    ]));
    let takes = Takes::from([("t".to_string(), Arc::new(Take::new(48000.0, take.clone(), take)))]);
    sound(&p, &takes, 8.0, "a_ch")
}

fn level(x: &[f32]) -> f32 {
    20.0 * (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt().log10() + 3.01
}

#[test]
fn the_desk_does_what_its_knobs_say() {
    let at = |freq: f32, params: serde_json::Value| level(&desk(sine(freq, 2.0), params)[0][24000..]);
    let near = |a: f32, b: f32| assert!((a - b).abs() < 0.6, "{a} is not {b}");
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
    let ramp: Vec<f32> = (0..96000).map(|i| i as f32 / 96000.0).collect();
    let takes = Takes::from([("t".to_string(), Arc::new(Take::new(48000.0, ramp.clone(), ramp)))]);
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
    let take = |freq| Arc::new(Take::new(44100.0, sine(freq, 0.5), sine(freq * 2.0, 0.5)));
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
    control.record(16.0);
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
    assert!((recorded.seconds() - 3.0).abs() < 0.03, "{}", recorded.seconds());
    let take = recorded.take(0.0);
    assert!(take.left.windows(2).all(|w| w[1] == w[0] + 1.0), "there are holes");
    assert_eq!(take.right[10], -take.left[10]);
    assert_eq!(recorded.take(1.0).right[10], take.left[10]);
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
    let jump = after.windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
    assert!(jump < 0.25, "click of {jump}");
    // a note that is held when the song jumps does not hang
    control.seek(100.0);
    play(&mut player, 96000);
    assert!(peak(&play(&mut player, 1000)) < 1e-3, "the note hangs");
}

#[test]
fn the_description_for_the_ai_is_complete() {
    let text = catalog::describe();
    for s in CATALOG {
        assert!(text.contains(&format!("## {}\n", s.kind)));
        assert!(s.params.iter().all(|p| text.contains(p.key)));
    }
}

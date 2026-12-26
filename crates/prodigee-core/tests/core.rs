use prodigee_core::analysis::{listen, measure, render};
use prodigee_core::catalog::{self, CATALOG, SignalKind};
use prodigee_core::document::Document;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::{demo, live};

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
        {"op": "add", "kind": "sequencer", "id": "seq"},
        {"op": "add", "kind": "synth", "id": "syn", "params": params},
        {"op": "pattern", "id": "seq", "steps": 16, "notes": [{"step": 0, "pitch": pitch, "len": 16, "vel": 1}]},
        {"op": "connect", "from": "seq.notes", "to": "syn.notes"},
        {"op": "connect", "from": "syn.out", "to": "out.in"}
    ]))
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
        serde_json::json!([{"op": "connect", "from": "bass.out", "to": "bass.notes"}]),
        serde_json::json!([{"op": "connect", "from": "bass.out", "to": "bass.cutoff_cv"}]),
        serde_json::json!([{"op": "pattern", "id": "bass", "steps": 16, "notes": []}]),
    ] {
        assert!(p.apply(&ops(bad.clone())).is_err(), "{bad}");
    }
}

#[test]
fn a_file_comes_back_the_same_and_old_ones_are_completed() {
    let p = demo::project();
    assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    let old = r#"{"version":1,"tempo":100,"modules":[{"id":"out","kind":"output"},{"id":"a","kind":"synth","params":{"gone":3}}],"cables":[]}"#;
    let old = Project::from_json(old).unwrap();
    assert_eq!(old.module("a").unwrap().params["cutoff"], 2000.0);
    assert!(!old.module("a").unwrap().params.contains_key("gone"));
    assert!(Project::from_json(&p.to_json().replace("\"synth\"", "\"theremin\"")).is_err());
}

#[test]
fn undo_joins_the_turns_of_a_knob() {
    let mut d = Document::new(demo::project());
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
fn adding_by_hand_plugs_the_cables() {
    let mut p = Project::default();
    for kind in ["mixer", "synth", "sequencer", "drums", "sequencer"] {
        p.apply(&p.ops_to_add(kind)).unwrap();
    }
    let cables: Vec<_> = p.cables.iter().map(|c| format!("{}>{}", c.from, c.to)).collect();
    assert_eq!(cables, ["mixer1.out>out.in", "synth1.out>mixer1.in1", "sequencer1.notes>synth1.notes", "drums1.out>mixer1.in2", "sequencer2.notes>drums1.notes"]);
}

#[test]
fn the_synth_is_in_tune() {
    let p = tone(serde_json::json!({"osc1": "sine", "mix": 0, "detune": 0, "cutoff": 16000, "a_sustain": 1}), 69);
    let r = render(&p, 48000.0, 1.0, 0.0, &["syn"]);
    let x = &r.tracks["syn"][0][24000..72000];
    let crossings = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    assert!((439..=441).contains(&crossings), "{crossings}");
}

#[test]
fn notes_sound_once_and_on_time() {
    let mut p = project(serde_json::json!([
        {"op": "tempo", "bpm": 137},
        {"op": "add", "kind": "sequencer", "id": "seq"},
        {"op": "add", "kind": "drums", "id": "kit"},
        {"op": "pattern", "id": "seq", "steps": 16, "notes": (0..16).map(|s| serde_json::json!({"step": s, "pitch": 37, "vel": 1})).collect::<Vec<_>>()},
        {"op": "connect", "from": "seq.notes", "to": "kit.notes"},
        {"op": "connect", "from": "kit.out", "to": "out.in"}
    ]));
    p.apply(&[Op::set("kit", "rim_decay", 0.2)]).unwrap();
    let r = render(&p, 48000.0, 7.99, 0.0, &["kit"]);
    let x = &r.tracks["kit"][0];
    let step = 48000.0 * 60.0 / 137.0 / 4.0;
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
    assert_eq!(hits.len(), 128);
    for (n, hit) in hits.iter().enumerate() {
        assert!((hit - n as f64 * step).abs() < 5.0, "hit {n} at {hit}, not at {}", n as f64 * step);
    }
}

#[test]
fn everything_stops_after_stop() {
    let r = render(&demo::project(), 48000.0, 2.0, 12.0, &["out"]);
    let end = &r.tracks["out"][0];
    let end = &end[end.len() - 4800..];
    assert!(end.iter().all(|x| x.abs() < 1e-3));
}

/// Every knob at both ends, on every module: no NaN and nothing gigantic.
#[test]
fn no_knob_breaks_the_sound() {
    for s in CATALOG.iter().filter(|s| s.kind != "output" && s.kind != "sequencer") {
        for p in s.params {
            for value in [p.min, p.max] {
                let mut project = tone(serde_json::json!({}), 40);
                let mut list = vec![Op::Add { kind: s.kind.into(), id: "x".into(), params: Default::default() }];
                list.push(Op::set("x", p.key, value));
                let wire = |a: String, b: String| Op::connect(a.try_into().unwrap(), b.try_into().unwrap());
                for port in s.inputs {
                    match port.signal {
                        SignalKind::Audio => list.push(wire("syn.out".into(), format!("x.{}", port.key))),
                        SignalKind::Notes => list.push(wire("seq.notes".into(), format!("x.{}", port.key))),
                        SignalKind::Cv => {}
                    }
                }
                if s.outputs[0].signal == SignalKind::Audio {
                    list.push(wire(format!("x.{}", s.outputs[0].key), "out.in".into()));
                }
                project.apply(&list).unwrap();
                let r = render(&project, 44100.0, 0.5, 0.2, &["x", "out"]);
                for (id, [l, r]) in &r.tracks {
                    let peak = l.iter().chain(r).fold(0f32, |m, x| if x.is_finite() { m.max(x.abs()) } else { f32::INFINITY });
                    assert!(peak < 150.0, "{}.{} = {value}: peak {peak} in {id}", s.kind, p.key);
                }
            }
        }
    }
}

#[test]
fn the_demo_is_a_reasonable_mix() {
    let heard = listen(&demo::project(), 4.0);
    println!("{}", serde_json::to_string_pretty(&heard).unwrap());
    assert!((-20.0..-8.0).contains(&heard.mix.loudness_lufs));
    assert!(heard.mix.peak_db <= 0.0);
    assert!(heard.limiter_db < 3.0);
    for id in ["drums", "bass", "pad", "hall"] {
        assert!(heard.modules[id].peak_db > -30.0, "{id} does not sound");
    }
}

#[test]
fn loudness_of_a_known_tone() {
    // BS.1770: a 997 Hz sine at full scale in one channel is -3.01 LUFS
    let sine: Vec<f32> = (0..48000 * 3).map(|i| (std::f32::consts::TAU * 997.0 * i as f32 / 48000.0).sin()).collect();
    let report = measure(&[sine.clone(), vec![0.0; sine.len()]], 48000.0);
    assert!((report.loudness_lufs + 3.0).abs() < 0.4, "{}", report.loudness_lufs);
}

/// Changing the rack while it plays does not cut what is sounding.
#[test]
fn live_edits_keep_the_sound() {
    let mut p = tone(serde_json::json!({"a_sustain": 1}), 57);
    let (mut control, mut player) = live::pair(&p, 48000.0);
    control.play(true);
    let mut play = |frames: usize| {
        let (mut l, mut r) = (vec![0.0; frames], vec![0.0; frames]);
        player.render(&mut l.iter_mut().zip(r.iter_mut()));
        l
    };
    play(10007);
    p.apply(&ops(serde_json::json!([{"op": "add", "kind": "reverb", "id": "far"}, {"op": "set", "id": "syn", "params": {"level": -10}}]))).unwrap();
    control.sync(&p);
    let after = play(3001);
    for part in after.chunks(500) {
        assert!(part.iter().any(|x| x.abs() > 0.01), "silence after the edit");
    }
    let jump = after.windows(2).fold(0f32, |m, w| m.max((w[1] - w[0]).abs()));
    assert!(jump < 0.25, "click of {jump}");
    p.apply(&ops(serde_json::json!([{"op": "disconnect", "to": "syn.notes"}]))).unwrap();
    control.sync(&p);
    play(96000);
    assert!(play(1000).iter().all(|x| x.abs() < 1e-3), "the note hangs");
    control.play(false);
}

#[test]
fn the_description_for_the_ai_is_complete() {
    let text = catalog::describe();
    for s in CATALOG {
        assert!(text.contains(&format!("## {}\n", s.kind)));
        assert!(s.params.iter().all(|p| text.contains(p.key)));
    }
}

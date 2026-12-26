//! What sounds the first time that the program is opened.

use crate::ops::Op;
use crate::project::Project;
use serde_json::json;

pub fn project() -> Project {
    let hits = |pitch: u8, steps: &[f32], vel: f32| -> Vec<_> { steps.iter().map(|s| json!({"step": s, "pitch": pitch, "vel": vel})).collect() };
    let beat = [
        hits(36, &[0.0, 4.0, 8.0, 12.0], 1.0),
        hits(39, &[4.0, 12.0], 0.8),
        hits(42, &[0.0, 1.0, 3.0, 4.0, 5.0, 7.0, 8.0, 9.0, 11.0, 12.0, 13.0, 15.0], 0.6),
        hits(46, &[2.0, 6.0, 10.0, 14.0], 0.8),
        hits(37, &[7.0, 10.0], 0.5),
    ]
    .concat();
    // step, pitch, length, velocity: where the length goes over the next note it slides
    let line = [
        (0, 33, 0.6, 1.0), (2, 33, 0.5, 0.6), (3, 45, 1.4, 0.9), (4, 33, 0.6, 0.6), (6, 36, 0.5, 0.8), (7, 33, 0.5, 0.6),
        (8, 33, 0.6, 1.0), (10, 45, 1.3, 0.9), (11, 43, 0.6, 0.7), (13, 40, 1.3, 0.9), (14, 36, 1.2, 0.7), (15, 31, 0.6, 0.8),
    ];
    let bass: Vec<_> = line.iter().map(|&(step, pitch, len, vel)| json!({"step": step, "pitch": pitch, "len": len, "vel": vel})).collect();
    let chords: [(u32, [u8; 4]); 4] = [(0, [57, 60, 64, 67]), (16, [53, 57, 60, 64]), (32, [48, 55, 60, 64]), (48, [55, 59, 62, 69])];
    let pads: Vec<_> = chords.iter().flat_map(|(step, c)| c.iter().map(move |p| json!({"step": step, "pitch": p, "len": 15.5, "vel": 0.6}))).collect();

    let ops = json!([
        {"op": "tempo", "bpm": 124},
        {"op": "add", "kind": "sequencer", "id": "beat", "params": {"swing": 0.12}},
        {"op": "add", "kind": "drums", "id": "drums", "params": {"kick_level": -3, "hat_level": -4, "open_level": -6, "clap_level": -2}},
        {"op": "add", "kind": "sequencer", "id": "bassline"},
        {"op": "add", "kind": "synth", "id": "bass", "params": {
            "osc1": "saw", "osc2": "square", "mix": 0.25, "detune": 3, "width": 0, "cutoff": 220, "reso": 0.72, "env": 3.2, "vel": 1.2, "drive": 9,
            "f_decay": 0.28, "f_sustain": 0, "a_sustain": 0.8, "a_release": 0.05, "mode": "mono", "glide": 0.06}},
        {"op": "add", "kind": "sequencer", "id": "chords"},
        {"op": "add", "kind": "synth", "id": "pad", "params": {
            "detune": 14, "width": 0.9, "cutoff": 1100, "reso": 0.15, "env": 1.2, "a_attack": 0.35, "a_release": 1.2, "f_attack": 0.8, "f_decay": 3, "level": -4}},
        {"op": "add", "kind": "lfo", "id": "wobble", "params": {"sync": "4 bars", "depth": 0.25}},
        {"op": "add", "kind": "comp", "id": "pump", "params": {"threshold": -20, "ratio": 2.5, "attack": 0.003, "release": 0.18}},
        {"op": "add", "kind": "delay", "id": "echo", "params": {"mix": 0.22}},
        {"op": "add", "kind": "mixer", "id": "mixer", "params": {"level1": -6, "level2": 0, "level3": 0, "send1": -22, "send2": -20, "send3": -6}},
        {"op": "add", "kind": "reverb", "id": "hall", "params": {"mix": 1, "decay": 2.8}},
        {"op": "pattern", "id": "beat", "steps": 16, "notes": beat},
        {"op": "pattern", "id": "bassline", "steps": 16, "notes": bass},
        {"op": "pattern", "id": "chords", "steps": 64, "notes": pads},
        {"op": "connect", "from": "beat.notes", "to": "drums.notes"},
        {"op": "connect", "from": "bassline.notes", "to": "bass.notes"},
        {"op": "connect", "from": "chords.notes", "to": "pad.notes"},
        {"op": "connect", "from": "wobble.out", "to": "pad.cutoff_cv"},
        {"op": "connect", "from": "drums.out", "to": "mixer.in1"},
        {"op": "connect", "from": "bass.out", "to": "echo.in"},
        {"op": "connect", "from": "echo.out", "to": "mixer.in2"},
        {"op": "connect", "from": "pad.out", "to": "pump.in"},
        {"op": "connect", "from": "drums.kick", "to": "pump.sidechain"},
        {"op": "connect", "from": "pump.out", "to": "mixer.in3"},
        {"op": "connect", "from": "mixer.send", "to": "hall.in"},
        {"op": "connect", "from": "hall.out", "to": "mixer.return"},
        {"op": "connect", "from": "mixer.out", "to": "out.in"}
    ]);
    let ops: Vec<Op> = serde_json::from_value(ops).expect("tested");
    let mut project = Project::default();
    project.apply(&ops).expect("tested");
    // the output, at the bottom
    project.modules.rotate_left(1);
    project
}

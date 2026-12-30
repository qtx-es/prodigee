//! A small song with a little of everything, for the tests. What opens with the program
//! is the first of `songs`.

use crate::ops::Op;
use crate::project::{OUT, Project};
use serde_json::{Value, json};

pub fn project() -> Project {
    let hits = |pitch: u8, steps: &[f32], vel: f32| -> Vec<Value> { steps.iter().map(|s| json!({"step": s, "pitch": pitch, "vel": vel})).collect() };
    let hats = [hits(42, &[0.0, 1.0, 3.0, 4.0, 5.0, 7.0, 8.0, 9.0, 11.0, 12.0, 13.0, 15.0], 0.6), hits(46, &[2.0, 6.0, 10.0, 14.0], 0.8)].concat();
    let beat = [hats.clone(), hits(36, &[0.0, 4.0, 8.0, 12.0], 1.0), hits(39, &[4.0, 12.0], 0.8), hits(37, &[7.0, 10.0], 0.5)].concat();
    let fill = [hits(36, &[0.0, 4.0], 1.0), hits(38, &[8.0, 10.0, 11.0, 12.0, 13.0, 14.0, 15.0], 0.7), hits(45, &[9.0, 13.0, 15.0], 0.8)].concat();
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
        {"op": "swing", "amount": 0.12},
        {"op": "loop", "on": false, "start": 64, "end": 128},
        {"op": "add", "kind": "drums", "id": "drums", "params": {"kick_level": -3, "hat_level": -4, "open_level": -6, "clap_level": -2}},
        {"op": "add", "kind": "synth", "id": "bass", "params": {
            "osc1": "saw", "osc2": "square", "mix": 0.25, "detune": 3, "width": 0, "cutoff": 220, "reso": 0.72, "env": 3.2, "vel": 1.2, "drive": 9,
            "f_decay": 0.28, "f_sustain": 0, "a_sustain": 0.8, "a_release": 0.05, "mode": "mono", "glide": 0.06}},
        {"op": "add", "kind": "delay", "id": "echo", "params": {"mix": 0.22}},
        {"op": "add", "kind": "synth", "id": "pad", "params": {
            "detune": 14, "width": 0.9, "cutoff": 1100, "reso": 0.15, "env": 1.2, "a_attack": 0.35, "a_release": 1.2, "f_attack": 0.8, "f_decay": 3, "level": -4}},
        {"op": "add", "kind": "lfo", "id": "wobble", "params": {"sync": "4 bars", "depth": 0.25}},
        {"op": "add", "kind": "audio", "id": "voice"},
        {"op": "add", "kind": "reverb", "id": "hall", "params": {"mix": 1, "decay": 2.8}},
        {"op": "add", "kind": "channel", "id": "drums_ch", "params": {"level": -6, "send1": -22}},
        {"op": "add", "kind": "channel", "id": "bass_ch", "params": {"level": 0, "send1": -22, "hpf_on": "on", "hpf": 32}},
        {"op": "add", "kind": "channel", "id": "pad_ch", "params": {
            "level": 0, "send1": -6, "hpf_on": "on", "hpf": 160, "hf": 2,
            "comp_on": "on", "comp_threshold": -20, "comp_ratio": 2.5, "comp_attack": "fast", "comp_release": 0.18}},
        {"op": "add", "kind": "channel", "id": "voice_ch", "params": {"send1": -14, "hpf_on": "on", "hpf": 90}},
        {"op": "set", "id": "out", "params": {"comp_on": "on", "comp_threshold": -10, "comp_ratio": "2:1", "comp_makeup": 1}},

        {"op": "clip", "id": "drums", "clip": 1, "start": 0, "len": 64, "cycle": 16, "notes": hats},
        {"op": "clip", "id": "drums", "clip": 2, "start": 64, "len": 112, "cycle": 16, "notes": beat},
        {"op": "clip", "id": "drums", "clip": 3, "start": 176, "len": 16, "notes": fill},
        {"op": "copy_clip", "id": "drums", "clip": 2, "new": 4, "start": 192},
        {"op": "clip", "id": "drums", "clip": 4, "len": 64},
        {"op": "clip", "id": "bass", "clip": 1, "start": 64, "len": 192, "cycle": 16, "notes": bass},
        {"op": "clip", "id": "pad", "clip": 1, "start": 0, "len": 256, "cycle": 64, "notes": pads},

        {"op": "connect", "from": "wobble.out", "to": "pad.cutoff_cv"},
        {"op": "connect", "from": "drums.out", "to": "drums_ch.in"},
        {"op": "connect", "from": "bass.out", "to": "echo.in"},
        {"op": "connect", "from": "echo.out", "to": "bass_ch.in"},
        {"op": "connect", "from": "pad.out", "to": "pad_ch.in"},
        {"op": "connect", "from": "drums.kick", "to": "pad_ch.sidechain"},
        {"op": "connect", "from": "voice.out", "to": "voice_ch.in"},
        {"op": "connect", "from": "out.send1", "to": "hall.in"},
        {"op": "connect", "from": "hall.out", "to": "out.return1"}
    ]);
    let ops: Vec<Op> = serde_json::from_value(ops).expect("tested");
    let mut project = Project::default();
    project.apply(&ops).expect("tested");
    project.apply(&[Op::Move { id: OUT.into(), index: usize::MAX }]).expect("the output is always there");
    project
}

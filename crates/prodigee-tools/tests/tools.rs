//! The tools as another program calls them, with a song that has no window.

use prodigee_core::demo;
use prodigee_core::document::Document;
use prodigee_core::ops::Op;
use prodigee_tools::Event;
use serde_json::{Value, json};
use std::sync::mpsc::channel;

/// Calls one, and does meanwhile what who has the project does.
fn call(document: &mut Document, name: &str, input: Value) -> Result<String, String> {
    let (sender, events) = channel();
    let name = name.to_string();
    let tool = std::thread::spawn(move || prodigee_tools::call(&name, input, move |e| drop(sender.send(e))));
    for event in events {
        match event {
            Event::Edit { summary, ops, reply } => drop(reply.send(document.edit(&summary, &ops))),
            Event::Take { take, reply } => drop(reply.send(document.add_take(take))),
            Event::Snapshot(reply) => drop(reply.send((document.project().clone(), document.takes().clone()))),
        }
    }
    tool.join().unwrap()
}

#[test]
fn it_edits_says_what_is_wrong_and_listens() {
    let mut document = Document::new(demo::project(), Default::default());
    let d = &mut document;
    assert!(call(d, "get_rack", json!({})).unwrap().contains("bass (synth)"));
    let wrong = call(d, "edit_rack", json!({"summary": "Darker bass", "ops": [{"op": "set", "id": "bass", "params": {"cutof": 100}}]})).unwrap_err();
    assert!(wrong.contains("cutoff"), "{wrong}");
    assert!(call(d, "edit_rack", json!({"ops": []})).unwrap_err().contains("Nothing was changed"));
    assert_eq!(*d.project(), demo::project());
    let done = call(d, "edit_rack", json!({"summary": "Darker bass", "ops": [{"op": "set", "id": "bass", "params": {"cutoff": 100, "filter": "lp12"}}, {"op": "tempo", "bpm": 110}]})).unwrap();
    assert_eq!(done, "Done.");
    assert_eq!((d.project().module("bass").unwrap().params["cutoff"], d.project().tempo, d.undo_label()), (100.0, 110.0, Some("Darker bass")));
    assert!(call(d, "listen", json!({"from_bar": 5, "bars": 1})).unwrap().contains("loudness_lufs"));
    d.undo();
    assert_eq!(*d.project(), demo::project());
    assert!(call(d, "nothing", json!({})).is_err());
}

/// What it is told to begin with says how to work, and has every kind.
#[test]
fn the_guide_is_whole() {
    let guide = prodigee_tools::guide(&[]).unwrap();
    for text in ["How to work:", "Facts of the format:", "`import`", "- singer:", "recorded instruments"] {
        assert!(guide.contains(text), "{text}");
    }
    assert!(prodigee_tools::guide(&["comp".into()]).unwrap().contains("threshold"));
    assert!(prodigee_tools::guide(&["nothing".into()]).is_err());
}

#[test]
fn a_tone_is_matched_in_one_change() {
    let mut project = demo::project();
    let ops = json!([{"op": "add", "kind": "equalizer", "id": "tone"}, {"op": "connect", "from": "drums.out", "to": "tone.in"}]);
    project.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    let mut document = Document::new(project.clone(), Default::default());
    assert!(call(&mut document, "match_tone", json!({"id": "tone", "reference": "nobody"})).unwrap_err().contains("nobody"));
    assert!(call(&mut document, "match_tone", json!({"id": "tone", "reference": "bass", "bands": 4})).unwrap().contains("b1_on=on"));
    let on = (1..=24).filter(|n| document.project().module("tone").unwrap().params[&format!("b{n}_on")] == 1.0).count();
    assert!((1..=4).contains(&on), "{on}");
    document.undo();
    assert_eq!(*document.project(), project, "all of it is one step of undo");
}

/// It hears what is sung, and puts it in tune.
#[test]
fn a_voice_is_heard_and_tuned() {
    // A3, and a B3 that is 40 cents high
    let mut phase = 0f32;
    let x: Vec<f32> = (0..72000).map(|i| {
        let t = i as f32 / 48000.0;
        let (key, on) = if t < 0.6 { (57.0, t < 0.5) } else { (59.4, t < 1.3) };
        phase = (phase + 440.0 * ((key - 69.0f32) / 12.0).exp2() / 48000.0).fract();
        if on { (1..9).map(|h| (phase * h as f32 * std::f32::consts::TAU).sin() / h as f32).sum::<f32>() * 0.2 } else { 0.0 }
    }).collect();
    let mut document = Document::new(demo::project(), Default::default());
    let take = document.add_take(prodigee_core::take::Take::new(48000.0, x.clone(), x));
    let audio = prodigee_core::project::Sound::new(&take, 0.0);
    document.edit("Record", &[Op::Clip { id: "voice".into(), clip: 1, start: Some(0.0), len: Some(12.0), cycle: None, notes: None, audio: Some(audio) }]).unwrap();
    let before = document.project().clone();
    let said = call(&mut document, "tune_audio", json!({"id": "bass", "clip": 1})).unwrap_err();
    assert!(said.contains("not a recording"), "{said}");
    let said = call(&mut document, "tune_audio", json!({"id": "voice", "clip": 1})).unwrap();
    assert!(said.contains("57 A3") && said.contains("59 B3 +4") && !said.contains("Done"), "{said}");
    let said = call(&mut document, "tune_audio", json!({"id": "voice", "clip": 1, "root": "A", "scale": "major"})).unwrap();
    assert!(said.contains("Done") && (said.contains("59 B3 +0") || said.contains("59 B3 -0")), "{said}");
    let said = call(&mut document, "find_key", json!({"id": "voice"})).unwrap();
    assert!(said.contains("cents"), "{said}");
    let sound = |p: &prodigee_core::project::Project| if let prodigee_core::project::Content::Audio(s) = &p.module("voice").unwrap().clip(1).unwrap().content { s.clone() } else { panic!() };
    let new = sound(document.project());
    assert!(new.take != take && new.shape.unwrap().take == take);
    let m = prodigee_core::melody::Melody::of(&document.takes()[&new.take]);
    assert!((m.pitch_in(0.8, 1.2).unwrap() - 59.0).abs() < 0.08);
    document.undo();
    assert_eq!(*document.project(), before);
}

/// Groups, macros and plugins, as they are asked for.
#[test]
fn it_ties_routes_and_finds_plugins() {
    let mut document = Document::new(demo::project(), Default::default());
    assert_eq!(document.project().channel_of("bass").unwrap().id, "bass_ch", "the demo changed");
    assert!(call(&mut document, "plugins", json!({"words": "nothing-like-this"})).unwrap().contains("none like that"));
    call(&mut document, "edit_rack", json!({"summary": "A macro and a group", "ops": [
        {"op": "add", "kind": "knobs", "id": "macro"},
        {"op": "link", "id": "macro", "param": "k1", "to": "bass", "key": "cutoff", "low": 200, "high": 4000},
        {"op": "link", "id": "macro", "param": "b1", "to": "bass", "key": "filter", "low": "lp24", "high": "lp12"},
        {"op": "add", "kind": "channel", "id": "group"},
        {"op": "route", "id": "bass_ch", "to": "group"}
    ]})).unwrap();
    let rack = call(&mut document, "get_rack", json!({})).unwrap();
    for text in ["goes to group", "k1 of macro moves cutoff of bass from 200 to 4000"] {
        assert!(rack.contains(text), "{text}:\n{rack}");
    }
}

#[test]
fn it_is_told_of_the_syllables_that_are_not_sung() {
    let notes = json!([{"step": 0, "pitch": 62, "len": 4, "vel": 0.8}, {"step": 4, "pitch": 64, "len": 4, "vel": 0.8}]);
    let mut document = Document::new(demo::project(), Default::default());
    let answer = call(&mut document, "edit_rack", json!({"summary": "A voice", "ops": [{"op": "add", "kind": "singer", "id": "s"}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 16, "notes": notes}, {"op": "sing", "id": "s", "clip": 1, "text": "corazón"}]})).unwrap();
    assert!(answer.contains("last 1 syllables") && answer.contains("not sung"), "{answer}");
}

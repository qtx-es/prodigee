//! The whole conversation against a pretend API: nothing leaves the machine.

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::shared::ErrorType;
use anthropic::types::beta::messages::{BetaMessage, BetaToolUseBlockParam};
use prodigee_ai::{Assistant, Event};
use prodigee_core::demo;
use prodigee_core::document::Document;
use serde_json::{Value, json};
use std::time::Duration;

fn call(id: &str, name: &str, input: Value) -> BetaMessage {
    BetaMessage::mock([BetaToolUseBlockParam::builder().id(id).name(name).input(input).build()])
}

/// Does what the panel does until the turn ends; returns the text and the errors.
fn serve(assistant: &Assistant, document: &mut Document) -> (String, Vec<String>) {
    let (mut text, mut errors) = (String::new(), Vec::new());
    loop {
        match assistant.events.recv_timeout(Duration::from_secs(20)).expect("the turn ends") {
            Event::Text(t) => text += &t,
            Event::Working(_) => {}
            Event::Edit { summary, ops, reply } => {
                let _ = reply.send(document.edit(&summary, &ops));
            }
            Event::Take { take, reply } => {
                let _ = reply.send(document.add_take(take));
            }
            Event::Snapshot(reply) => {
                let _ = reply.send((document.project().clone(), document.takes().clone()));
            }
            Event::Error(e) => errors.push(e),
            Event::Done => return (text, errors),
        }
    }
}

fn result(request: &Value) -> &Value {
    &request["messages"].as_array().unwrap().last().unwrap()["content"][0]
}

#[test]
fn edits_corrects_itself_listens_and_answers() {
    let api = MockHttpClient::new();
    api.push_message_stream(call("t1", "edit_rack", json!({"summary": "Darker bass", "ops": [{"op": "set", "id": "bass", "params": {"cutof": 100}}]})));
    api.push_message_stream(call("t2", "edit_rack", json!({"summary": "Darker bass", "ops": [{"op": "set", "id": "bass", "params": {"cutoff": 100, "filter": "lp12"}}, {"op": "tempo", "bpm": 110}]})));
    api.push_message_stream(call("t3", "listen", json!({"from_bar": 5, "bars": 1})));
    api.push_message_stream(BetaMessage::mock("The bass is darker."));
    let client = api.client();
    let assistant = Assistant::with_client(move || Ok(client.clone()), || {});
    let mut document = Document::new(demo::project(), Default::default());

    assistant.ask("darker bass", document.project());
    let (text, errors) = serve(&assistant, &mut document);
    assert_eq!((text.as_str(), errors.len()), ("The bass is darker.", 0), "{errors:?}");
    assert_eq!(document.project().module("bass").unwrap().params["cutoff"], 100.0);
    assert_eq!(document.project().tempo, 110.0);
    assert_eq!(document.undo_label(), Some("Darker bass"));
    document.undo();
    assert_eq!(*document.project(), demo::project());

    let requests: Vec<Value> = api.requests().iter().map(|r| r.json()).collect();
    assert_eq!(requests.len(), 4);
    let first = requests[0]["messages"][0].to_string();
    assert!(first.contains("bass (synth)") && first.contains("darker bass"));
    assert!(result(&requests[1])["is_error"] == true && result(&requests[1]).to_string().contains("cutoff"));
    assert!(result(&requests[2]).to_string().contains("Done."));
    assert!(result(&requests[3]).to_string().contains("loudness_lufs"));
    // what was said is never rewritten: the cache depends on it
    for pair in requests.windows(2) {
        let (a, b) = (pair[0]["messages"].as_array().unwrap(), pair[1]["messages"].as_array().unwrap());
        assert_eq!(a.len() + 2, b.len());
        assert!(pair[0]["system"] == pair[1]["system"] && pair[0]["tools"] == pair[1]["tools"]);
    }
}

#[test]
fn a_failure_does_not_spoil_the_conversation() {
    let api = MockHttpClient::new();
    api.push_api_error(400, ErrorType::InvalidRequest, "no");
    api.push_message_stream(BetaMessage::mock("Hello."));
    let client = api.client();
    let assistant = Assistant::with_client(move || Ok(client.clone()), || {});
    let mut document = Document::new(demo::project(), Default::default());
    assistant.ask("one", document.project());
    assert_eq!(serve(&assistant, &mut document).1.len(), 1);
    assistant.ask("two", document.project());
    assert_eq!(serve(&assistant, &mut document), ("Hello.".into(), vec![]));
    assert_eq!(api.last_request().json()["messages"].as_array().unwrap().len(), 1);
}

#[test]
fn a_tone_is_matched_in_one_change() {
    let api = MockHttpClient::new();
    api.push_message_stream(call("t1", "match_tone", json!({"id": "tone", "reference": "nobody"})));
    api.push_message_stream(call("t2", "match_tone", json!({"id": "tone", "reference": "bass", "bands": 4})));
    api.push_message_stream(BetaMessage::mock("Now it sounds like the bass."));
    let client = api.client();
    let assistant = Assistant::with_client(move || Ok(client.clone()), || {});
    let mut project = demo::project();
    let ops = json!([{"op": "add", "kind": "equalizer", "id": "tone"}, {"op": "connect", "from": "drums.out", "to": "tone.in"}]);
    project.apply(&serde_json::from_value::<Vec<prodigee_core::ops::Op>>(ops).unwrap()).unwrap();
    let mut document = Document::new(project.clone(), Default::default());
    assistant.ask("make the drums as dark as the bass", document.project());
    let (text, errors) = serve(&assistant, &mut document);
    assert_eq!((text.as_str(), errors.len()), ("Now it sounds like the bass.", 0), "{errors:?}");
    let requests: Vec<Value> = api.requests().iter().map(|r| r.json()).collect();
    assert!(result(&requests[1])["is_error"] == true && result(&requests[1]).to_string().contains("nobody"));
    assert!(result(&requests[2]).to_string().contains("b1_on=on"));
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
    let api = MockHttpClient::new();
    api.push_message_stream(call("t1", "tune_audio", json!({"id": "bass", "clip": 1})));
    api.push_message_stream(call("t2", "tune_audio", json!({"id": "voice", "clip": 1})));
    api.push_message_stream(call("t3", "tune_audio", json!({"id": "voice", "clip": 1, "root": "A", "scale": "major"})));
    api.push_message_stream(call("t4", "find_key", json!({"id": "voice"})));
    api.push_message_stream(BetaMessage::mock("In tune."));
    let client = api.client();
    let assistant = Assistant::with_client(move || Ok(client.clone()), || {});
    let mut document = Document::new(demo::project(), Default::default());
    let take = document.add_take(prodigee_core::take::Take::new(48000.0, x.clone(), x));
    let audio = prodigee_core::project::Sound::new(&take, 0.0);
    document.edit("Record", &[prodigee_core::ops::Op::Clip { id: "voice".into(), clip: 1, start: Some(0.0), len: Some(12.0), cycle: None, notes: None, audio: Some(audio) }]).unwrap();
    let before = document.project().clone();
    assistant.ask("tune the voice", document.project());
    let (text, errors) = serve(&assistant, &mut document);
    assert_eq!((text.as_str(), errors.len()), ("In tune.", 0), "{errors:?}");
    let said: Vec<String> = api.requests().iter().skip(1).map(|r| result(&r.json()).to_string()).collect();
    assert!(said[0].contains("not a recording"), "{}", said[0]);
    assert!(said[1].contains("57 A3") && said[1].contains("59 B3 +4") && !said[1].contains("Done"), "{}", said[1]);
    assert!(said[2].contains("Done") && (said[2].contains("59 B3 +0") || said[2].contains("59 B3 -0")), "{}", said[2]);
    assert!(said[3].contains("cents") && !said[3].contains("error"), "{}", said[3]);
    let sound = |p: &prodigee_core::project::Project| if let prodigee_core::project::Content::Audio(s) = &p.module("voice").unwrap().clip(1).unwrap().content { s.clone() } else { panic!() };
    let new = sound(document.project());
    assert!(new.take != take && new.shape.unwrap().take == take);
    let m = prodigee_core::melody::Melody::of(&document.takes()[&new.take]);
    assert!((m.pitch_in(0.8, 1.2).unwrap() - 59.0).abs() < 0.08);
    document.undo();
    assert_eq!(*document.project(), before);
}

/// Groups, macros and plugins, as it asks for them.
#[test]
fn it_ties_routes_and_finds_plugins() {
    let api = MockHttpClient::new();
    api.push_message_stream(call("t1", "plugins", json!({"words": "nothing-like-this"})));
    api.push_message_stream(call("t2", "edit_rack", json!({"summary": "A macro and a group", "ops": [
        {"op": "add", "kind": "knobs", "id": "macro"},
        {"op": "link", "id": "macro", "param": "k1", "to": "bass", "key": "cutoff", "low": 200, "high": 4000},
        {"op": "link", "id": "macro", "param": "b1", "to": "bass", "key": "filter", "low": "lp24", "high": "lp12"},
        {"op": "add", "kind": "channel", "id": "group"},
        {"op": "route", "id": "bass_ch", "to": "group"}
    ]})));
    api.push_message_stream(call("t3", "get_rack", json!({})));
    api.push_message_stream(BetaMessage::mock("Done."));
    let client = api.client();
    let assistant = Assistant::with_client(move || Ok(client.clone()), || {});
    let mut document = Document::new(demo::project(), Default::default());
    let channel = document.project().channel_of("bass").unwrap().id.clone();
    if channel != "bass_ch" {
        panic!("the demo changed: {channel}");
    }
    assistant.ask("a macro", document.project());
    let (_, errors) = serve(&assistant, &mut document);
    assert!(errors.is_empty(), "{errors:?}");
    let requests: Vec<Value> = api.requests().iter().map(|r| r.json()).collect();
    assert!(result(&requests[1]).to_string().contains("none like that"));
    let rack = result(&requests[3]).to_string();
    for text in ["goes to group", "k1 of macro moves cutoff of bass from 200 to 4000"] {
        assert!(rack.contains(text), "{text}: {}\n{rack}", result(&requests[2]));
    }
}

/// It summarizes itself, and if not even that fits, it starts anew.
#[test]
fn a_long_conversation_goes_on() {
    let api = MockHttpClient::new();
    api.push_message_stream(BetaMessage::mock("One."));
    let mut full = BetaMessage::mock("Tw");
    full.stop_reason = Some(anthropic::types::beta::messages::BetaStopReason::ModelContextWindowExceeded);
    api.push_message_stream(full);
    api.push_message_stream(BetaMessage::mock("Three."));
    let client = api.client();
    let assistant = Assistant::with_client(move || Ok(client.clone()), || {});
    let mut document = Document::new(demo::project(), Default::default());
    for (text, errors) in [("one", 0), ("two", 1), ("three", 0)] {
        assistant.ask(text, document.project());
        assert_eq!(serve(&assistant, &mut document).1.len(), errors, "{text}");
    }
    let requests: Vec<Value> = api.requests().iter().map(|r| r.json()).collect();
    assert_eq!(requests[0]["context_management"]["edits"][0]["type"], "compact_20260112");
    let long: Vec<usize> = requests.iter().map(|r| r["messages"].as_array().unwrap().len()).collect();
    assert_eq!(long, [1, 3, 1]);
}

#[test]
fn it_is_told_of_the_syllables_that_are_not_sung() {
    let api = MockHttpClient::new();
    let notes = json!([{"step": 0, "pitch": 62, "len": 4, "vel": 0.8}, {"step": 4, "pitch": 64, "len": 4, "vel": 0.8}]);
    api.push_message_stream(call("t1", "edit_rack", json!({"summary": "A voice", "ops": [{"op": "add", "kind": "singer", "id": "s"}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 16, "notes": notes}, {"op": "sing", "id": "s", "clip": 1, "text": "corazón"}]})));
    api.push_message_stream(BetaMessage::mock("Done."));
    let client = api.client();
    let assistant = Assistant::with_client(move || Ok(client.clone()), || {});
    let mut document = Document::new(demo::project(), Default::default());
    assistant.ask("sing", document.project());
    let (_, errors) = serve(&assistant, &mut document);
    assert!(errors.is_empty(), "{errors:?}");
    let answer = result(&api.requests()[1].json()).to_string();
    assert!(answer.contains("last 1 syllables") && answer.contains("not sung"), "{answer}");
}

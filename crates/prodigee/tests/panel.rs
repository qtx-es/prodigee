//! Uses the program as a person would, without a window. With PRODIGEE_SHOTS=dir
//! it also leaves pictures there.

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::{BetaMessage, BetaToolUseBlockParam};
use eframe::egui::{Key, Modifiers, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use prodigee::app::App;
use prodigee_ai::Assistant;
use prodigee_core::demo;
use prodigee_core::project::{PortRef, Project};
use serde_json::json;
use std::time::{Duration, Instant};

fn open(project: Project, api: MockHttpClient) -> Harness<'static, App> {
    let mut h = Harness::builder().with_size(vec2(1280.0, 2400.0)).build_eframe(move |cx| {
        let client = api.client();
        App::with_assistant(&cx.egui_ctx, project, Assistant::with_client(move || Ok(client.clone()), || {}))
    });
    h.run_steps(3);
    h
}

fn rect(h: &Harness<App>, label: &str) -> Rect {
    h.get_by_label(label).rect()
}

fn drag(h: &mut Harness<App>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for i in 1..=8 {
        h.hover_at(from + (to - from) * i as f32 / 8.0);
        h.step();
    }
    h.drop_at(to);
    h.run_steps(2);
}

fn click(h: &mut Harness<App>, at: Pos2) {
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    h.drop_at(at);
    h.run_steps(2);
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(dir) = std::env::var("PRODIGEE_SHOTS") {
        h.render().expect("a renderer").save(format!("{dir}/{name}.png")).expect("the folder exists");
    }
}

#[test]
fn knobs_turn_and_come_back() {
    let mut h = open(demo::project(), MockHttpClient::new());
    let before = h.state().project().module("bass").unwrap().params["cutoff"];
    let at = rect(&h, "bass cutoff").center();
    drag(&mut h, at, at - vec2(0.0, 40.0));
    let after = h.state().project().module("bass").unwrap().params["cutoff"];
    assert!(after > before * 1.5, "{before} -> {after}");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().project().module("bass").unwrap().params["cutoff"], before, "one step of undo for the whole turn");
    shot(&mut h, "front");
}

#[test]
fn notes_are_drawn_stretched_and_removed() {
    let mut h = open(demo::project(), MockHttpClient::new());
    let count = |h: &Harness<App>| h.state().project().module("bassline").unwrap().patterns[0].notes.len();
    let start = count(&h);
    let grid = rect(&h, "bassline notes");
    let step = grid.width() / 16.0;
    // the top row is empty in the demo
    let at = Pos2::new(grid.left() + 4.5 * step, grid.top() + 4.0);
    drag(&mut h, at, at + vec2(2.0 * step, 0.0));
    assert_eq!(count(&h), start + 1);
    let note = h.state().project().module("bassline").unwrap().patterns[0].notes.iter().copied().find(|n| n.pitch == 47).expect("the new note");
    assert_eq!((note.step, note.len), (4.0, 3.0));
    click(&mut h, at);
    assert_eq!(count(&h), start);

    let grid = rect(&h, "beat notes");
    let kick = Pos2::new(grid.left() + 2.5 * grid.width() / 16.0, grid.bottom() - 6.0);
    click(&mut h, kick);
    let beat = &h.state().project().module("beat").unwrap().patterns[0].notes;
    assert!(beat.iter().any(|n| n.step == 2.0 && n.pitch == 36));
}

#[test]
fn cables_are_plugged_and_pulled() {
    let mut h = open(demo::project(), MockHttpClient::new());
    h.key_press(Key::Tab);
    h.run_steps(2);
    shot(&mut h, "back");
    let (from, to) = (rect(&h, "wobble.out output").center(), rect(&h, "bass.cutoff_cv input").center());
    drag(&mut h, from, to);
    let project = h.state().project();
    assert_eq!(project.cable_to("bass", "cutoff_cv").map(|c| c.from.clone()), Some(PortRef::new("wobble", "out")));
    // from a sound to a CV: it does not fit
    let sound = rect(&h, "bass.out output").center();
    let count = h.state().project().cables.len();
    let elsewhere = rect(&h, "pad.pitch_cv input").center();
    drag(&mut h, sound, elsewhere);
    assert_eq!(h.state().project().cables.len(), count);
    // pulled out and dropped on the floor
    drag(&mut h, to, to + vec2(200.0, 30.0));
    assert!(h.state().project().cable_to("bass", "cutoff_cv").is_none());
}

#[test]
fn modules_are_added_and_removed() {
    let mut h = open(demo::project(), MockHttpClient::new());
    h.get_by_label("Add").click();
    h.run_steps(3);
    h.get_by_label("Drum Computer").click();
    h.run_steps(3);
    let project = h.state().project();
    assert!(project.cable_to("mixer", "in4").is_some_and(|c| c.from.module == "drums1"));
    assert_eq!(project.modules.last().unwrap().id, "out");
    h.get_by_label("Remove drums1").click();
    h.run_steps(3);
    assert_eq!(*h.state().project(), demo::project());
}

#[test]
fn claude_edits_what_is_on_the_screen() {
    let api = MockHttpClient::new();
    let ops = json!([{"op": "set", "id": "bass", "params": {"drive": 20}}, {"op": "tempo", "bpm": 98}]);
    let call = BetaToolUseBlockParam::builder().id("t1").name("edit_rack").input(json!({"summary": "Dirtier and slower", "ops": ops})).build();
    api.push_message_stream(BetaMessage::mock([call]));
    api.push_message_stream(BetaMessage::mock("Now it bites. Try a longer glide."));
    let mut h = open(demo::project(), api);
    h.get_by_label("Make the bass dirtier and give it a B pattern").click();
    let limit = Instant::now() + Duration::from_secs(20);
    while h.query_by_label_contains("Now it bites").is_none() {
        assert!(Instant::now() < limit, "no answer");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    assert_eq!(h.state().project().tempo, 98.0);
    assert!(h.query_by_label("Dirtier and slower").is_some());
    h.run_steps(5);
    shot(&mut h, "chat");
}

#[test]
fn space_plays_and_stops() {
    let mut h = open(demo::project(), MockHttpClient::new());
    h.key_press(Key::Space);
    h.run_steps(2);
    assert!(h.query_by_label("Stop").is_some());
    h.key_press(Key::Space);
    h.run_steps(2);
    assert!(h.query_by_label("Play").is_some());
}

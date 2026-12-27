//! Uses the program as a person would, without a window. With PRODIGEE_SHOTS=dir
//! it also leaves pictures there.

use anthropic::transport::mock::MockHttpClient;
use anthropic::types::beta::messages::{BetaMessage, BetaToolUseBlockParam};
use eframe::egui::{Event, Key, Modifiers, OutputCommand, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use prodigee::app::App;
use prodigee_ai::Assistant;
use prodigee_core::demo;
use prodigee_core::project::{Clip, Content, PortRef, Project};
use prodigee_core::take::Take;
use serde_json::json;
use std::time::{Duration, Instant};

fn open(project: Project, api: MockHttpClient) -> Harness<'static, App> {
    sized(project, api, 1900.0)
}

fn sized(project: Project, api: MockHttpClient, tall: f32) -> Harness<'static, App> {
    let mut h = Harness::builder().with_size(vec2(1440.0, tall)).with_step_dt(1.0 / 60.0).build_eframe(move |cx| {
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
}

fn clip(h: &Harness<App>, id: &str, n: u32) -> Clip {
    h.state().project().module(id).unwrap().clip(n).expect("the clip").clone()
}

fn double_click(h: &mut Harness<App>, at: Pos2) {
    click(h, at);
    click(h, at);
}

#[test]
fn clips_move_stretch_and_are_copied() {
    let mut h = open(demo::project(), MockHttpClient::new());
    let old = clip(&h, "bass", 1);
    let r = rect(&h, "bass clip 1");
    // 16 steps to the right; it falls on the grid even if the hand does not
    let bar = 16.0 * 2.6;
    drag(&mut h, r.left_center() + vec2(60.0, 0.0), r.left_center() + vec2(61.0 + bar, 4.0));
    assert_eq!((clip(&h, "bass", 1).start, clip(&h, "bass", 1).len), (old.start + 16.0, old.len));
    let r = rect(&h, "drums clip 1");
    drag(&mut h, r.right_center() - vec2(2.0, 0.0), r.right_center() - vec2(2.0 + 2.0 * bar, 0.0));
    assert_eq!((clip(&h, "drums", 1).start, clip(&h, "drums", 1).len), (0.0, 32.0));
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.run_steps(2);
    assert_eq!(clip(&h, "drums", 5).start, 32.0, "right after it");
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert!(h.state().project().module("drums").unwrap().clip(5).is_none());
    for _ in 0..4 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run_steps(2);
    }
    assert_eq!(*h.state().project(), demo_disarmed());
}

/// The program writes down that nothing is armed.
fn demo_disarmed() -> Project {
    open(demo::project(), MockHttpClient::new()).state().project().clone()
}

#[test]
fn notes_are_drawn_stretched_and_removed() {
    let mut h = open(demo::project(), MockHttpClient::new());
    let at = rect(&h, "bass clip 1").left_center() + vec2(60.0, 0.0);
    double_click(&mut h, at);
    shot(&mut h, "notes");
    let notes = |h: &Harness<App>| match clip(h, "bass", 1).content {
        Content::Notes(notes) => notes,
        Content::Audio(_) => panic!("they are notes"),
    };
    let start = notes(&h).len();
    let grid = rect(&h, "bass notes");
    let step = grid.width() / 16.0;
    // the top row is empty in the demo
    let at = Pos2::new(grid.left() + 4.5 * step, grid.top() + 4.0);
    drag(&mut h, at, at + vec2(2.0 * step, 0.0));
    assert_eq!(notes(&h).len(), start + 1);
    let note = notes(&h).iter().copied().find(|n| n.pitch == 47).expect("the new note");
    assert_eq!((note.step, note.len), (4.0, 3.0));
    click(&mut h, at);
    assert_eq!(notes(&h).len(), start);
    h.get_by_label("Back to the song").click();
    h.run_steps(3);

    // a double click where there is nothing makes a clip of a bar; if it came
    // right after the other clicks it would be a triple one
    h.run_steps(40);
    let r = rect(&h, "bass clip 1");
    double_click(&mut h, r.left_center() - vec2(20.0, 0.0));
    let new = clip(&h, "bass", 2);
    assert_eq!((new.start, new.len), (48.0, 16.0));
}

/// In a window of the usual size.
#[test]
fn the_desk_mixes() {
    let mut h = sized(demo::project(), MockHttpClient::new(), 900.0);
    h.key_press(Key::F5);
    h.key_press(Key::Space);
    h.run_steps(5);
    std::thread::sleep(Duration::from_millis(300));
    h.run_steps(3);
    shot(&mut h, "desk");
    let get = |h: &Harness<App>, key: &str| {
        let m = h.state().project().module("bass_ch").unwrap();
        m.get(m.spec().param(key).unwrap())
    };
    let fader = rect(&h, "bass_ch level");
    drag(&mut h, fader.center(), fader.center() + vec2(0.0, 30.0));
    assert!((-20.0..-3.0).contains(&get(&h, "level")), "{}", get(&h, "level"));
    double_click(&mut h, fader.center());
    assert_eq!(get(&h, "level"), 0.0);
    h.get_by_label("bass_ch mute: off").click();
    h.run_steps(2);
    assert_eq!(get(&h, "mute"), 1.0);
    assert!(h.query_by_label("bass_ch mute: on").is_some());
    let knob = rect(&h, "bass_ch gain").center();
    drag(&mut h, knob, knob - vec2(0.0, 40.0));
    assert!(get(&h, "gain") > 3.0);
}

#[test]
fn what_is_recorded_lands_in_its_track() {
    let mut h = open(demo::project(), MockHttpClient::new());
    // an audio track with its R off has nothing to record
    h.get_by_label("track voice").click();
    h.run_steps(2);
    h.get_by_label("Record").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("To record, choose").is_some());
    h.get_by_label("track voice rec").click();
    h.get_by_label("Count-in").click();
    h.run_steps(3);
    // go to bar 3
    let ruler = rect(&h, "ruler");
    click(&mut h, ruler.left_bottom() + vec2(32.0 * 2.6, -4.0));
    h.get_by_label("Record").click();
    h.run_steps(2);
    std::thread::sleep(Duration::from_millis(1200));
    h.run_steps(2);
    shot(&mut h, "recording");
    h.get_by_label("Stop").click();
    let limit = Instant::now() + Duration::from_secs(5);
    while h.state().project().module("voice").unwrap().clips.is_empty() {
        assert!(Instant::now() < limit, "the recording does not arrive");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    let new = clip(&h, "voice", 1);
    assert_eq!(new.start, 32.0);
    let seconds = new.len * 15.0 / 124.0;
    assert!((1.0..2.5).contains(&seconds), "{seconds}");
}

#[test]
fn a_file_goes_over_what_there_was() {
    let mut h = open(demo::project(), MockHttpClient::new());
    let tone = |seconds: f32| -> Take {
        let x: Vec<f32> = (0..(44100.0 * seconds) as usize).map(|i| (i as f32 * 0.05).sin() * (i as f32 / 9000.0).sin().abs()).collect();
        Take::new(44100.0, x.clone(), x)
    };
    h.state_mut().import_take(tone(12.0));
    h.run_steps(2);
    let ruler = rect(&h, "ruler");
    click(&mut h, ruler.left_bottom() + vec2(32.0 * 2.6, -4.0));
    h.state_mut().import_take(tone(2.0));
    h.run_steps(2);
    let clips = &h.state().project().module("voice").unwrap().clips;
    let shape: Vec<_> = clips.iter().map(|c| (c.start.round(), c.end().round())).collect();
    assert_eq!(shape, [(0.0, 32.0), (32.0, 49.0), (49.0, 99.0)]);
    let Content::Audio(last) = &clips[2].content else { panic!() };
    assert!((last.offset - clips[2].start * 15.0 / 124.0).abs() < 0.01, "it goes on where it was");
    shot(&mut h, "front");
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
    assert!(project.cable_to("drums1_ch", "in").is_some_and(|c| c.from.module == "drums1"));
    assert_eq!(project.modules.last().unwrap().id, "out");
    h.get_by_label("Remove drums1").click();
    h.run_steps(3);
    assert_eq!(*h.state().project(), demo_disarmed());
}

#[test]
fn claude_edits_what_is_on_the_screen() {
    let api = MockHttpClient::new();
    let ops = json!([{"op": "set", "id": "bass", "params": {"drive": 20}}, {"op": "tempo", "bpm": 98}]);
    let call = BetaToolUseBlockParam::builder().id("t1").name("edit_rack").input(json!({"summary": "Dirtier and slower", "ops": ops})).build();
    api.push_message_stream(BetaMessage::mock([call]));
    api.push_message_stream(BetaMessage::mock("Now it bites. Try a longer glide."));
    let mut h = open(demo::project(), api);
    h.get_by_label("Make the bass dirtier and vary it at the end").click();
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

#[test]
fn the_big_synth_fits_in_the_rack() {
    let mut project = Project::default();
    project.apply(&project.ops_to_add("prism")).unwrap();
    let id = project.modules.iter().find(|m| m.kind == "prism").unwrap().id.clone();
    let mut h = open(project, MockHttpClient::new());
    shot(&mut h, "prism");
    let spec = prodigee_core::catalog::spec("prism").unwrap();
    let mut cells: Vec<Rect> = Vec::new();
    for p in spec.params.iter().filter(|p| !matches!(p.scale, prodigee_core::catalog::Scale::Choice(_))) {
        let cell = rect(&h, &format!("{id} {}", p.key));
        assert!(cell.width() > 40.0, "{} is too narrow", p.key);
        assert!(cells.iter().all(|c| !c.shrink(1.0).intersects(cell)), "{} is over another", p.key);
        cells.push(cell);
    }
    let at = rect(&h, &format!("{id} a_shape")).center();
    drag(&mut h, at, at - vec2(0.0, 30.0));
    assert!(h.state().project().module(&id).unwrap().params["a_shape"] > 0.7);
}

#[test]
fn presets_and_samples_from_the_panel() {
    let mut project = Project::default();
    project.apply(&project.ops_to_add("prism")).unwrap();
    let mut h = open(project, MockHttpClient::new());
    let at = rect(&h, "prism1 preset").center();
    click(&mut h, at);
    let at = rect(&h, "Pluck").center();
    click(&mut h, at);
    shot(&mut h, "presets");
    let at = rect(&h, "glass bell").center();
    click(&mut h, at);
    assert_eq!(h.state().project().module("prism1").unwrap().preset(), Some("glass bell"));

    let wave: Vec<f32> = (0..48000).map(|i| (i as f32 * 440.0 / 48000.0 * std::f32::consts::TAU).sin() * 0.5).collect();
    h.state_mut().load_sample("prism1", "My Voice (2)", Take::new(48000.0, wave.clone(), wave));
    h.run_steps(2);
    let module = h.state().project().module("prism1").unwrap();
    assert_eq!(module.sample.as_deref(), Some("my_voice__2"));
    assert!((module.params["root"] - 69.0).abs() < 0.05, "{}", module.params["root"]);
    assert_eq!(module.params["a_engine"], 6.0);
    shot(&mut h, "sampler");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(h.state().project().module("prism1").unwrap().preset(), Some("glass bell"));
}

#[test]
fn the_keyboard_plays_in_the_chosen_track() {
    let mut h = open(demo::project(), MockHttpClient::new());
    assert!(h.query_by_label("piano 60").is_none());
    h.key_press(Key::F4);
    h.run_steps(3);
    h.get_by_label("track pad").click();
    h.run_steps(2);
    let looping = h.state().project().looping.on;
    // the row of the Q is an octave over that of the Z; L is still the loop, C is a note
    h.key_down(Key::Q);
    h.key_down(Key::C);
    h.run_steps(2);
    assert!(h.query_by_label("piano 60 down").is_some() && h.query_by_label("piano 52 down").is_some());
    shot(&mut h, "piano");
    h.key_up(Key::Q);
    h.key_up(Key::C);
    h.run_steps(2);
    assert!(h.query_by_label("piano 60 down").is_none() && h.query_by_label("piano 52 down").is_none());
    let at = rect(&h, "piano 55").center_bottom() - vec2(0.0, 8.0);
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.run_steps(2);
    assert!(h.query_by_label("piano 55 down").is_some());
    h.drop_at(at);
    h.run_steps(2);
    assert!(h.query_by_label("piano 55 down").is_none());
    assert_eq!(h.state().project().looping.on, looping);
    h.key_press(Key::F4);
    h.run_steps(2);
    assert!(h.query_by_label("piano 60").is_none());
}

#[test]
fn clips_are_copied_cut_and_pasted() {
    let mut h = open(demo::project(), MockHttpClient::new());
    let send = |h: &mut Harness<App>, event: Event| {
        h.input_mut().events.push(event);
        h.run_steps(2);
    };
    let copied = |h: &Harness<App>| {
        h.output().platform_output.commands.iter().find_map(|c| if let OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })
    };
    let at = rect(&h, "bass clip 1").left_center() + vec2(60.0, 0.0);
    click(&mut h, at);
    h.input_mut().events.push(Event::Copy);
    h.step();
    let text = copied(&h).expect("it is in the clipboard");
    let old = clip(&h, "bass", 1);
    // in another track, where the song is
    h.get_by_label("track pad").click();
    h.run_steps(2);
    send(&mut h, Event::Paste(text.clone()));
    let new = clip(&h, "pad", 2);
    assert_eq!((new.start, new.len, new.cycle, &new.content), (0.0, old.len, old.cycle, &old.content));
    // what is not a clip does nothing
    let before = h.state().project().clone();
    send(&mut h, Event::Paste("hello".into()));
    assert_eq!(*h.state().project(), before);
    // the pasted one is chosen: it can be cut
    send(&mut h, Event::Cut);
    assert!(h.state().project().module("pad").unwrap().clip(2).is_none());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert!(h.state().project().module("pad").unwrap().clip(2).is_some());
}

#[test]
fn the_keyboard_records_notes() {
    let mut h = open(demo::project(), MockHttpClient::new());
    h.get_by_label("Count-in").click();
    h.get_by_label("track bass").click();
    h.run_steps(2);
    let before = h.state().project().clone();
    let notes = |h: &Harness<App>| -> Vec<_> {
        h.state().project().module("bass").unwrap().clips.iter().filter(|c| c.start < 64.0).flat_map(|c| match &c.content {
            Content::Notes(n) => n.clone(),
            _ => Vec::new(),
        }).collect()
    };
    // the bass comes in at bar 5: here there is nothing yet
    assert!(notes(&h).is_empty());
    h.get_by_label("Record").click();
    h.run_steps(2);
    // the keyboard opens by itself
    assert!(h.query_by_label("piano 60").is_some());
    for key in [Key::Q, Key::W] {
        std::thread::sleep(Duration::from_millis(150));
        h.key_down(key);
        h.run_steps(2);
        std::thread::sleep(Duration::from_millis(150));
        h.key_up(key);
        h.run_steps(2);
    }
    h.get_by_label("Stop").click();
    let limit = Instant::now() + Duration::from_secs(5);
    while notes(&h).len() < 2 {
        assert!(Instant::now() < limit, "the notes do not arrive");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    let new = notes(&h);
    assert_eq!(new.iter().map(|n| n.pitch).collect::<Vec<_>>(), [60, 62]);
    // a step is 121 ms, and here the clock is that of the test
    assert!((1.0..8.0).contains(&(new[1].step - new[0].step)) && new.iter().all(|n| (0.5..6.0).contains(&n.len)), "{new:?}");
    shot(&mut h, "played");
    h.run_steps(5);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(*h.state().project(), before, "all of it is one step of undo");
}

#[test]
fn the_equalizer_is_drawn_and_its_points_move() {
    let mut p = Project::default();
    let ops = json!([
        {"op": "add", "kind": "prism", "id": "lead"},
        {"op": "add", "kind": "channel", "id": "lead_ch"},
        {"op": "add", "kind": "equalizer", "id": "tone", "params": {"b1_on": "on", "b2_on": "on", "b3_on": "on", "b4_on": "on", "b6_on": "on", "b1_type": "low cut", "b1_slope": "24", "b1_freq": 70, "b2_freq": 300, "b2_gain": -5, "b4_freq": 2500, "b4_gain": 3, "b4_range": -9, "b6_gain": 4}},
        {"op": "clip", "id": "lead", "clip": 1, "start": 0, "len": 64, "notes": [{"step": 0, "pitch": 45, "len": 64}]},
        {"op": "connect", "from": "lead.out", "to": "tone.in"},
        {"op": "connect", "from": "tone.out", "to": "lead_ch.in"},
        {"op": "move", "id": "tone", "index": 0}
    ]);
    p.apply(&serde_json::from_value::<Vec<_>>(ops).unwrap()).unwrap();
    let mut h = open(p, MockHttpClient::new());
    let get = |h: &Harness<App>, key: &str| h.state().project().module("tone").unwrap().params[key];
    // a new one, where it is asked, and heard alone while the button is held
    let screen = rect(&h, "tone screen");
    let at = pos2(screen.left() + screen.width() * 0.8, screen.center().y - 60.0);
    click(&mut h, at);
    click(&mut h, at);
    assert!(get(&h, "b5_on") == 1.0 && (get(&h, "b5_freq") - 5024.0).abs() < 60.0 && (get(&h, "b5_gain") - 4.7).abs() < 0.3, "{} {}", get(&h, "b5_freq"), get(&h, "b5_gain"));
    h.hover_at(rect(&h, "tone listen 5").center());
    h.drag_at(rect(&h, "tone listen 5").center());
    h.run_steps(2);
    h.drop_at(rect(&h, "tone listen 5").center());
    h.run_steps(2);
    let knob = rect(&h, "tone b5_q").center();
    drag(&mut h, knob, knob - vec2(0.0, 30.0));
    assert!(get(&h, "b5_q") > 1.0);
    h.get_by_label("tone remove band").click();
    h.run_steps(2);
    assert_eq!(get(&h, "b5_on"), 0.0);
    let at = rect(&h, "tone band 3").center();
    drag(&mut h, at, at + vec2(80.0, -40.0));
    assert!(get(&h, "b3_gain") > 2.0 && get(&h, "b3_freq") > 700.0, "{} {}", get(&h, "b3_gain"), get(&h, "b3_freq"));
    h.key_press(Key::Space);
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(40));
        h.step();
    }
    shot(&mut h, "equalizer");
    h.key_press(Key::Space);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(get(&h, "b3_gain"), 0.0);
}

#[test]
fn effects_are_plugged_in_where_they_are_asked() {
    let mut h = open(demo::project(), MockHttpClient::new());
    let add = |h: &mut Harness<App>, name: &str| {
        h.get_by_label("Add").click();
        h.run_steps(3);
        h.get_by_label(name).click();
        h.run_steps(3);
    };
    h.get_by_label("track bass").click();
    h.run_steps(2);
    add(&mut h, "Tape Machine");
    let into = |h: &Harness<App>, id: &str, port: &str| h.state().project().cable_to(id, port).unwrap().from.to_string();
    assert_eq!(into(&h, "bass_ch", "in"), "tape1.out");
    assert!(h.query_by_label("Saturator").is_none(), "the menu closes");
    h.get_by_label("Add").click();
    h.run_steps(3);
    h.get_by_label("the master").click();
    h.run_steps(3);
    shot(&mut h, "add");
    h.get_by_label("Limiter").click();
    h.run_steps(3);
    assert_eq!((into(&h, "out", "insert_return"), into(&h, "limiter1", "in")), ("limiter1.out".into(), "out.insert_send".into()));
    h.get_by_label("Remove tape1").click();
    h.run_steps(3);
    assert_eq!(into(&h, "bass_ch", "in"), "echo.out");
}

/// Each effect with a screen, with the song going through it.
#[test]
fn the_effects_show_what_they_do() {
    let mut p = demo::project();
    let first = p.modules.len();
    let kinds = ["comp", "multiband", "limiter", "gate", "deesser", "heat", "filter", "reverb"];
    for kind in kinds {
        p.apply(&p.ops_to_insert(kind, "drums")).unwrap();
    }
    let ops = json!([
        {"op": "preset", "id": "comp1", "name": "Drums, snap"}, {"op": "preset", "id": "multiband1", "name": "Over the top"},
        {"op": "preset", "id": "limiter1", "name": "Louder drums"}, {"op": "preset", "id": "gate1", "name": "Drums, tight"},
        {"op": "preset", "id": "deesser1", "name": "Cymbals"}, {"op": "preset", "id": "heat1", "name": "Drums, thick"},
        {"op": "preset", "id": "filter1", "name": "Slow sweep"}, {"op": "set", "id": "reverb1", "params": {"mix": 0.2}}
    ]);
    p.apply(&serde_json::from_value::<Vec<_>>(ops).unwrap()).unwrap();
    for i in 0..kinds.len() {
        let id = p.modules.iter().filter(|m| m.id.ends_with('1') && kinds.contains(&m.kind.as_str())).nth(i).unwrap().id.clone();
        p.apply(&[prodigee_core::ops::Op::Move { id, index: i }]).unwrap();
    }
    assert_eq!(p.modules.len(), first + kinds.len());
    let mut h = sized(p, MockHttpClient::new(), 2500.0);
    let get = |h: &Harness<App>, id: &str, key: &str| {
        let project = h.state().project();
        let m = project.module(id).unwrap();
        m.get(m.spec().param(key).unwrap())
    };
    for (handle, id, key, by) in [
        ("comp1 threshold", "comp1", "threshold", vec2(0.0, 20.0)),
        ("limiter1 ceiling", "limiter1", "ceiling", vec2(0.0, 20.0)),
        ("gate1 threshold", "gate1", "threshold", vec2(0.0, -12.0)),
        ("deesser1 low", "deesser1", "low", vec2(-20.0, 0.0)),
        ("multiband1 high_freq", "multiband1", "high_freq", vec2(30.0, 0.0)),
        ("multiband1 mid_gain", "multiband1", "mid_gain", vec2(0.0, -20.0)),
        ("heat1 mid_drive", "heat1", "mid_drive", vec2(0.0, -20.0)),
        ("filter1 a", "filter1", "a_cutoff", vec2(60.0, 0.0)),
        ("reverb1 tail", "reverb1", "decay", vec2(0.0, -20.0)),
    ] {
        // the label of the knob is the same: the handle is drawn first
        let at = h.get_all_by_label(handle).next().unwrap().rect().center();
        let before = get(&h, id, key);
        drag(&mut h, at, at + by);
        let after = get(&h, id, key);
        assert_ne!(before, after, "{handle}");
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run_steps(2);
        assert_eq!(get(&h, id, key), before, "{handle}: one step of undo");
    }
    h.key_press(Key::Space);
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(40));
        h.step();
    }
    shot(&mut h, "effects");
}

/// A noise through an equalizer, and another one, darker, to compare.
fn toned(params: serde_json::Value) -> Project {
    let mut p = Project::default();
    let ops = json!([
        {"op": "add", "kind": "prism", "id": "lead"}, {"op": "add", "kind": "channel", "id": "ch"}, {"op": "add", "kind": "channel", "id": "other"},
        {"op": "add", "kind": "equalizer", "id": "tone", "params": params},
        {"op": "connect", "from": "lead.out", "to": "tone.in"}, {"op": "connect", "from": "tone.out", "to": "ch.in"}, {"op": "connect", "from": "lead.out", "to": "other.in"},
        {"op": "clip", "id": "lead", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": 48, "len": 16}, {"step": 0, "pitch": 55, "len": 16}]}
    ]);
    p.apply(&serde_json::from_value::<Vec<prodigee_core::ops::Op>>(ops).unwrap()).unwrap();
    p
}

fn value(h: &Harness<App>, key: &str) -> f32 {
    h.state().project().module("tone").unwrap().params[key]
}

fn secondary(h: &mut Harness<App>, at: Pos2) {
    h.hover_at(at);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: eframe::egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run_steps(2);
}

#[test]
fn bands_change_from_their_menu() {
    let mut h = open(toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 1000, "b1_gain": 5})), MockHttpClient::new());
    let point = |h: &Harness<App>| rect(h, "tone band 1").center();
    for (item, key, want) in [("Make it spectral", "b1_spectral", 1.0), ("Make it still", "b1_range", 0.0), ("Turn its gain around", "b1_gain", -5.0), ("Bypass", "b1_on", 2.0), ("Use it", "b1_on", 1.0), ("Split in left and right", "b2_side", 4.0)] {
        let at = point(&h);
        secondary(&mut h, at);
        let at = rect(&h, item).center();
        click(&mut h, at);
        assert_eq!(value(&h, key), want, "{item}");
        h.key_press(Key::Escape);
        h.run_steps(2);
    }
    assert_eq!((value(&h, "b1_side"), value(&h, "b2_on"), value(&h, "b2_gain")), (3.0, 1.0, -5.0));
}

#[test]
fn a_curve_is_drawn_by_hand() {
    let mut h = open(toned(json!({})), MockHttpClient::new());
    let screen = rect(&h, "tone screen");
    // a hill in the middle
    let at = |t: f32| pos2(screen.left() + screen.width() * (0.3 + 0.4 * t), screen.center().y - 70.0 * (std::f32::consts::PI * t).sin());
    h.key_down_modifiers(Modifiers::SHIFT, Key::A);
    h.event(Event::PointerMoved(at(0.0)));
    h.step();
    h.event_modifiers(Event::PointerButton { pos: at(0.0), button: eframe::egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::SHIFT }, Modifiers::SHIFT);
    h.step();
    for i in 1..=30 {
        h.event_modifiers(Event::PointerMoved(at(i as f32 / 30.0)), Modifiers::SHIFT);
        h.step();
    }
    h.event_modifiers(Event::PointerButton { pos: at(1.0), button: eframe::egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::SHIFT }, Modifiers::SHIFT);
    h.run_steps(3);
    let m = h.state().project().module("tone").unwrap();
    let values: Vec<f32> = m.spec().params.iter().map(|p| m.get(p)).collect();
    let freq = |t: f32| 20.0 * 1000f32.powf(0.3 + 0.4 * t);
    let have = prodigee_core::modules::equalizer::response(&values, None, &[freq(0.0), freq(0.5), freq(1.0)]);
    let top = 70.0 / (screen.height() / 2.0) * 12.0;
    println!("{have:?}, top {top}");
    assert!(have[0].abs() < 1.2 && (have[1] - top).abs() < 0.8 && have[2].abs() < 1.2, "{have:?}, top {top}");
    shot(&mut h, "drawn");
}

#[test]
fn several_bands_move_together() {
    let mut h = open(toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 200, "b1_gain": 3, "b2_on": "on", "b2_freq": 2000, "b2_gain": -3, "b3_on": "on", "b3_freq": 9000})), MockHttpClient::new());
    let (a, b) = (rect(&h, "tone band 1").center(), rect(&h, "tone band 2").center());
    // a box around the first two
    drag(&mut h, pos2(a.x - 30.0, a.y - 30.0), pos2(b.x + 30.0, b.y + 30.0));
    drag(&mut h, a, a - vec2(0.0, 20.0));
    let up = value(&h, "b1_gain") - 3.0;
    assert!(up > 0.8 && (value(&h, "b2_gain") + 3.0 - up).abs() < 0.05 && value(&h, "b3_gain") == 0.0, "{up} {} {}", value(&h, "b2_gain"), value(&h, "b3_gain"));
    // one version, and the other
    let gain = value(&h, "b1_gain");
    let at = rect(&h, "tone versions").center();
    click(&mut h, at);
    let a = rect(&h, "tone band 1").center();
    drag(&mut h, a, a + vec2(0.0, 40.0));
    assert!(value(&h, "b1_gain") < gain - 1.0);
    click(&mut h, at);
    assert_eq!(value(&h, "b1_gain"), gain);
}

#[test]
fn an_equalizer_is_compared_and_matched() {
    let mut h = open(toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 1000, "b1_gain": 9})), MockHttpClient::new());
    h.key_press(Key::Space);
    h.run_steps(30);
    let at = rect(&h, "tone against").center();
    click(&mut h, at);
    let at = h.get_all_by_label("other").map(|n| n.rect()).min_by(|a, b| (a.center() - at).length().total_cmp(&(b.center() - at).length())).unwrap().center();
    click(&mut h, at);
    h.run_steps(20);
    shot(&mut h, "against");
    let at = rect(&h, "tone match").center();
    click(&mut h, at);
    let at = h.get_all_by_label("other").map(|n| n.rect()).min_by(|a, b| (a.center() - at).length().total_cmp(&(b.center() - at).length())).unwrap().center();
    click(&mut h, at);
    // the other gets the same, so nothing has to be done
    let begin = Instant::now();
    while value(&h, "b1_on") == 1.0 && value(&h, "b1_gain") == 9.0 && begin.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    assert_eq!(value(&h, "b1_on"), 0.0);
}

#[test]
fn a_peak_of_the_sound_is_taken() {
    let mut h = open(toned(json!({})), MockHttpClient::new());
    h.key_press(Key::Space);
    h.run_steps(60);
    let screen = rect(&h, "tone screen");
    // the first harmonics of the lowest note are there for sure
    let x = |f: f32| screen.left() + screen.width() * (f / 20.0).log(1000.0);
    let from = pos2(x(131.0), screen.center().y + 60.0);
    h.event(Event::PointerMoved(from));
    h.event_modifiers(Event::PointerMoved(from), Modifiers::COMMAND);
    h.run_steps(3);
    shot(&mut h, "peaks");
    h.event_modifiers(Event::PointerButton { pos: from, button: eframe::egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::COMMAND }, Modifiers::COMMAND);
    h.step();
    for i in 1..=10 {
        h.event_modifiers(Event::PointerMoved(from + vec2(0.0, 5.0 * i as f32)), Modifiers::COMMAND);
        h.step();
    }
    h.event_modifiers(Event::PointerButton { pos: from + vec2(0.0, 50.0), button: eframe::egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::COMMAND }, Modifiers::COMMAND);
    h.run_steps(3);
    assert_eq!(value(&h, "b1_on"), 1.0);
    let (freq, gain) = (value(&h, "b1_freq"), value(&h, "b1_gain"));
    println!("{freq} Hz, {gain} dB");
    assert!((90.0..200.0).contains(&freq) && gain < -1.5, "{freq} {gain}");
}

#[test]
fn all_the_equalizers_have_their_own_view() {
    let mut p = toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 1000, "b1_gain": 9}));
    p.apply(&serde_json::from_value::<Vec<prodigee_core::ops::Op>>(json!([{"op": "add", "kind": "equalizer", "id": "second", "params": {"b1_on": "on", "b1_type": "low cut", "b1_slope": "wall", "b1_freq": 90}}])).unwrap()).unwrap();
    let mut h = open(p, MockHttpClient::new());
    let small = rect(&h, "tone screen");
    h.key_press(Key::F8);
    h.run_steps(3);
    shot(&mut h, "equalizers");
    assert!(rect(&h, "tone screen").height() > small.height() && h.query_by_label("second screen").is_some());
    assert!(h.query_by_label("lead cutoff").is_none());
    h.key_press(Key::F6);
    h.run_steps(3);
    assert_eq!(rect(&h, "tone screen").size(), small.size());
}

#[test]
fn the_view_has_a_piano_and_keeps_the_highest() {
    let mut h = open(toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 1000, "b1_gain": 2})), MockHttpClient::new());
    let tall = rect(&h, "tone screen").height();
    let at = rect(&h, "tone view").center();
    click(&mut h, at);
    for item in ["Piano, and points on its notes", "Keep the highest", "±6"] {
        let at = rect(&h, item).center();
        click(&mut h, at);
    }
    h.key_press(Key::Escape);
    h.key_press(Key::Space);
    h.run_steps(40);
    assert!(rect(&h, "tone screen").height() < tall);
    // it lands on a note
    let at = rect(&h, "tone band 1").center();
    drag(&mut h, at, at + vec2(50.0, 0.0));
    let note = 12.0 * (value(&h, "b1_freq") / 440.0).log2();
    assert!((note - note.round()).abs() < 0.01 && value(&h, "b1_freq") > 1200.0, "{note}");
    shot(&mut h, "view");
}

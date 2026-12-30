//! Uses the program as a person would, without a window. With PRODIGEE_SHOTS=dir
//! it also leaves pictures there.

use eframe::egui::{Event, Key, Modifiers, OutputCommand, Pos2, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use prodigee::app::App;
use prodigee_core::demo;
use prodigee_core::ops::Op;
use prodigee_core::project::{Clip, Content, PortRef, Project, Zone};
use prodigee_core::take::Take;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn open(project: Project) -> Harness<'static, App> {
    sized(project, 1900.0)
}

/// The band and so many more that not all of the strips fit.
fn crowd() -> Harness<'static, App> {
    let mut p = band();
    let more: Vec<_> = (0..14).map(|i| serde_json::json!({"op": "add", "kind": "channel", "id": format!("more{i}_ch")})).collect();
    p.apply(&serde_json::from_value::<Vec<prodigee_core::ops::Op>>(serde_json::Value::from(more)).unwrap()).unwrap();
    sized(p, 900.0)
}

/// A song with a whole band.
fn band() -> Project {
    (prodigee_core::songs::SONGS.iter().find(|s| s.name.starts_with("How I")).unwrap().make)().0
}

fn sized(project: Project, tall: f32) -> Harness<'static, App> {
    let mut h = Harness::builder().with_size(vec2(1440.0, tall)).with_step_dt(1.0 / 60.0).build_eframe(move |cx| App::plain(&cx.egui_ctx, project));
    // any test can be seen with another theme
    if let Ok(theme) = std::env::var("PRODIGEE_THEME") {
        let ctx = h.ctx.clone();
        h.state_mut().wear(&ctx, &theme);
    }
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

fn click_label(h: &mut Harness<App>, name: &str) {
    let at = rect(h, name).center();
    click(h, at);
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(dir) = std::env::var("PRODIGEE_SHOTS") {
        h.render().expect("a renderer").save(format!("{dir}/{name}.png")).expect("the folder exists");
    }
}

#[test]
fn knobs_turn_and_come_back() {
    let mut h = open(demo::project());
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
    let mut h = open(demo::project());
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
    open(demo::project()).state().project().clone()
}

#[test]
fn notes_are_drawn_stretched_and_removed() {
    let mut h = open(demo::project());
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
    let mut h = sized(demo::project(), 900.0);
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
    let mut h = open(demo::project());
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

#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl eframe::egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// Files are dropped on the tracks: sound goes where the mouse is, and takes the name of its file.
#[test]
fn files_are_dropped_on_the_tracks() {
    let mut h = open(demo::project());
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../prodigee-core/tests/sounds");
    let let_go = |h: &mut Harness<App>, at: Pos2, name: &str| {
        h.hover_at(at);
        h.step();
        h.input_mut().dropped_files.push(std::sync::Arc::new(Dropped(format!("{folder}/{name}").into())));
        h.run_steps(3);
    };
    let ruler = rect(&h, "ruler");
    let x = ruler.left() + 32.0 * 2.6;
    let voice = rect(&h, "track voice");
    let_go(&mut h, pos2(x, voice.center().y), "tone.mp3");
    let clips = h.state().project().module("voice").unwrap().clips.clone();
    assert_eq!((clips.len(), clips[0].start, clips[0].name.as_deref()), (1, 32.0, Some("tone")));
    // over notes there is no place for it, so it gets a track
    let bass = rect(&h, "track bass");
    let count = h.state().project().modules.iter().filter(|m| m.kind == "audio").count();
    let_go(&mut h, pos2(x, bass.center().y), "tone.flac");
    let audio: Vec<_> = h.state().project().modules.iter().filter(|m| m.kind == "audio").collect();
    assert_eq!(audio.len(), count + 1);
    assert_eq!(audio.last().unwrap().clips.len() + audio[0].clips.len(), 2);
    // several at once do not erase one another
    let long = |h: &Harness<App>| h.state().project().modules.iter().filter(|m| m.kind == "audio").map(|m| m.clips.len()).collect::<Vec<_>>();
    let before = long(&h);
    h.state_mut().bring_in(["tone.mp3", "tone.flac", "tone.mp3"].map(|n| format!("{folder}/{n}").into()).to_vec(), Some("voice"), Some(96.0));
    h.run_steps(2);
    let after = long(&h);
    assert_eq!(after.len(), before.len() + 2);
    assert_eq!(after.iter().sum::<usize>(), before.iter().sum::<usize>() + 3);
    let starts: Vec<_> = h.state().project().modules.iter().filter(|m| m.kind == "audio").map(|m| m.clips.last().unwrap().start).collect();
    assert_eq!(starts.iter().filter(|s| **s == 96.0).count(), 3, "{starts:?}");
}

#[test]
fn a_song_is_exported_in_every_way() {
    use prodigee::export::{Choices, Kind, Level, mix, stems};
    use prodigee_core::{analysis::measure, sounds, wav::Format};
    let folder = std::env::temp_dir().join(format!("prodigee-export-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let (song, takes) = (demo::project(), Default::default());
    let read = |name: &str| sounds::read(&std::fs::read(folder.join(name)).unwrap()).unwrap();
    let level = |t: &Take| measure(&[&t.left, &t.right].map(|x| x.iter().map(|x| *x as f64).collect()), t.sr as f64);
    let base = Choices { part: Some((64.0, 128.0)), tail: 0.0, ..Choices::default() };
    let long = 64.0 * 15.0 / song.tempo;
    for (name, kind, sr, how, loud) in [
        ("a.wav", Kind::Wav(Format::Bits24), 48000, Level::Same, None),
        ("b.flac", Kind::Flac(true), 44100, Level::Loud(-23.0), Some(-23.0)),
        ("c.flac", Kind::Flac(false), 96000, Level::Peak(-6.0), None),
        ("d.wav", Kind::Wav(Format::Float), 48000, Level::Loud(-1.0), None),
    ] {
        let said = mix(&song, &takes, &folder.join(name), &Choices { kind, sr, level: how, ..base }).unwrap();
        let take = read(name);
        assert_eq!(take.sr, sr as f32);
        assert!((take.seconds() - long).abs() < 0.01, "{name}: {} and not {long}", take.seconds());
        let is = level(&take);
        if let Some(loud) = loud {
            assert!((is.loudness_lufs - loud).abs() < 0.3, "{name}: {}", is.loudness_lufs);
        }
        match how {
            Level::Peak(db) => assert!((is.peak_db - db).abs() < 0.15, "{name}: {}", is.peak_db),
            // its peaks do not let it
            Level::Loud(-1.0) => assert!(is.peak_db < 0.1 && said.contains("Its peaks"), "{name}: {said}"),
            _ => {}
        }
    }
    let said = stems(&song, &takes, &folder, &Choices { kind: Kind::Flac(true), ..base }).unwrap();
    assert!(said.contains("channels") && read("bass_ch.flac").seconds() > 1.0);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_file_goes_over_what_there_was() {
    let mut h = open(demo::project());
    let tone = |seconds: f32| -> Take {
        let x: Vec<f32> = (0..(44100.0 * seconds) as usize).map(|i| (i as f32 * 0.05).sin() * (i as f32 / 9000.0).sin().abs()).collect();
        Take::new(44100.0, x.clone(), x)
    };
    h.state_mut().import_take(tone(12.0), "", None, 0.0);
    h.run_steps(2);
    h.state_mut().import_take(tone(2.0), "", None, 32.0);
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
    let mut h = open(demo::project());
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
    let mut h = open(demo::project());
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
fn space_plays_and_stops() {
    let mut h = open(demo::project());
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
    let mut h = open(project);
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
    let mut h = open(project);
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
    let mut h = open(demo::project());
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
    let mut h = open(demo::project());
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
    let mut h = open(demo::project());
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
    let mut h = open(p);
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
    let mut h = open(demo::project());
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
    // who sings in chorus hears the chosen track, and has a track and a channel
    h.get_by_label("track bass").click();
    h.run_steps(2);
    h.get_by_label("Add").click();
    h.run_steps(3);
    h.get_by_label("bass").click();
    h.run_steps(3);
    h.get_by_label("Harmonizer").click();
    h.run_steps(5);
    assert_eq!((into(&h, "harmony1", "in"), into(&h, "harmony1_ch", "in"), into(&h, "bass_ch", "in")), ("echo.out".into(), "harmony1.out".into(), "echo.out".into()));
    assert!(h.query_by_label("track harmony1").is_some());
}

/// Each effect with a screen, with the song going through it.
#[test]
fn the_effects_show_what_they_do() {
    let mut p = demo::project();
    let first = p.modules.len();
    let kinds = ["comp", "multiband", "limiter", "gate", "deesser", "heat", "filter", "reverb", "weather", "skies", "ladders", "merry"];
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
    let mut h = sized(p, 4300.0);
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
        ("weather1 b_drive", "weather1", "b_drive", vec2(0.0, -20.0)),
        ("skies1 tail", "skies1", "decay", vec2(20.0, 0.0)),
        ("ladders1 a", "ladders1", "a_semi", vec2(0.0, 30.0)),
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
    let mut h = open(toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 1000, "b1_gain": 5})));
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
    let mut h = open(toned(json!({})));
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
    let values: Vec<f64> = m.spec().params.iter().map(|p| m.get(p) as f64).collect();
    let freq = |t: f64| 20.0 * 1000f64.powf(0.3 + 0.4 * t);
    let have = prodigee_core::modules::equalizer::response(&values, None, &[freq(0.0), freq(0.5), freq(1.0)]);
    let top = 70.0 / (screen.height() as f64 / 2.0) * 12.0;
    println!("{have:?}, top {top}");
    assert!(have[0].abs() < 1.2 && (have[1] - top).abs() < 0.8 && have[2].abs() < 1.2, "{have:?}, top {top}");
    shot(&mut h, "drawn");
}

#[test]
fn several_bands_move_together() {
    let mut h = open(toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 200, "b1_gain": 3, "b2_on": "on", "b2_freq": 2000, "b2_gain": -3, "b3_on": "on", "b3_freq": 9000})));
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
    let mut h = open(toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 1000, "b1_gain": 9})));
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

/// The end of the chain of the master listens to the song and sets itself.
#[test]
fn the_song_is_finished_from_its_screen() {
    let mut p = demo::project();
    p.apply(&serde_json::from_value::<Vec<_>>(json!([
        {"op": "add", "kind": "finisher", "id": "end"}, {"op": "move", "id": "end", "index": 0},
        {"op": "connect", "from": "out.insert_send", "to": "end.in"}, {"op": "connect", "from": "end.out", "to": "out.insert_return"}])).unwrap()).unwrap();
    let mut h = open(p);
    h.key_press(Key::Space);
    h.run_steps(20);
    let of = |h: &Harness<App>, key: &str| { let m = h.state().project().module("end").unwrap(); m.get(m.spec().param(key).unwrap()) };
    assert_eq!(of(&h, "cut"), 22.0);
    let at = rect(&h, "end finish Loud").center();
    click(&mut h, at);
    let begin = Instant::now();
    while of(&h, "cut") == 22.0 && begin.elapsed() < Duration::from_secs(40) {
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
    assert_eq!(of(&h, "cut"), 24.0);
    h.run_steps(20);
    shot(&mut h, "finisher");
}

#[test]
fn a_peak_of_the_sound_is_taken() {
    let mut h = open(toned(json!({})));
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
    let mut h = open(p);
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
    let mut h = open(toned(json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 1000, "b1_gain": 2})));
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

#[test]
fn delete_removes_the_bands_that_are_chosen() {
    let mut project = Project::default();
    project.apply(&project.ops_to_add("synth")).unwrap();
    project.apply(&project.ops_to_insert("equalizer", "synth1")).unwrap();
    let ops = json!([{"op": "set", "id": "equalizer1", "params": {"b1_on": "on", "b1_freq": 200, "b2_on": "on", "b2_freq": 2000}}, {"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 16, "notes": []}]);
    project.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    let mut h = open(project);
    let on = |h: &Harness<App>| ["b1_on", "b2_on"].map(|k| h.state().project().module("equalizer1").unwrap().params.get(k).copied().unwrap_or(0.0));
    // with a clip chosen too: the key is for what was touched last
    let at = rect(&h, "synth1 clip 1").center();
    click(&mut h, at);
    let at = rect(&h, "equalizer1 band 2").center();
    click(&mut h, at);
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!(on(&h), [1.0, 0.0]);
    assert!(h.state().project().module("synth1").unwrap().clip(1).is_some(), "the clip stays");
    // and back to the clip
    let at = rect(&h, "synth1 clip 1").center();
    click(&mut h, at);
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!(on(&h), [1.0, 0.0]);
    assert!(h.state().project().module("synth1").unwrap().clip(1).is_none());
}

#[test]
fn players_go_before_the_instrument_and_can_be_written_down() {
    let mut h = open(demo::project());
    let at = rect(&h, "track bass").center();
    click(&mut h, at);
    for (title, id) in [("Arpeggiator", "arp"), ("Chords", "chords")] {
        h.get_by_label("Add").click();
        h.run_steps(2);
        let title = prodigee_core::catalog::CATALOG.iter().find(|s| s.kind == id).map_or(title, |s| s.title);
        h.get_by_label(title).click();
        h.run_steps(3);
        let id = &format!("{id}1");
        assert!(h.state().project().module(id).is_some(), "{id}");
    }
    let names = |h: &Harness<App>| h.state().project().players("bass").iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    assert_eq!(names(&h), ["arp1", "chords1"]);
    h.get_by_label("chords1 Sooner").click();
    h.run_steps(3);
    assert_eq!(names(&h), ["chords1", "arp1"]);
    let at = rect(&h, "arp1 step 3").center();
    click(&mut h, at);
    assert_eq!(h.state().project().module("arp1").unwrap().params["s3_on"], 0.0);
    let at = rect(&h, "chords1 degree 2").center();
    click(&mut h, at);
    let chords = h.state().project().module("chords1").unwrap().clone();
    assert_eq!((chords.params["scale"], chords.params["c1"], chords.params["c2"]), (15.0, 1.0, 1.0));
    shot(&mut h, "players");
    let before = clip(&h, "bass", 1);
    h.get_by_label("arp1 Write in the track").click();
    h.run_steps(3);
    assert_eq!(h.state().project().module("arp1").unwrap().params["on"], 0.0);
    assert_ne!(clip(&h, "bass", 1), before);
}

fn turned(h: &Harness<App>, id: &str, key: &str) -> f32 {
    let m = h.state().project().module(id).unwrap();
    m.get(m.spec().param(key).unwrap())
}

#[test]
fn a_controller_moves_the_knob_that_learned_it() {
    let mut h = open(demo::project());
    let menu = |h: &mut Harness<App>, item: &str| {
        h.get_by_label("bass cutoff").click_secondary();
        h.run_steps(3);
        h.get_by_label(item).click();
        h.run_steps(3);
    };
    menu(&mut h, "Tie to a MIDI control…");
    let send = |h: &mut Harness<App>, m| {
        h.state().midi(m);
        h.run_steps(2);
    };
    send(&mut h, [0xb2, 74, 10]);
    assert_eq!(h.state().project().control("bass", "cutoff").unwrap().cc, 74);
    let cutoff = |h: &Harness<App>| turned(h, "bass", "cutoff");
    send(&mut h, [0xb2, 74, 127]);
    let top = cutoff(&h);
    send(&mut h, [0xb0, 74, 0]);
    let low = cutoff(&h);
    let p = h.state().project().module("bass").unwrap().spec().param("cutoff").unwrap();
    assert!(low == p.min && (top - p.max).abs() < 0.1, "from any channel");
    send(&mut h, [0xb0, 75, 64]);
    assert_eq!(cutoff(&h), low, "another control does nothing");
    // it waits until it passes by
    menu(&mut h, "Waits for its value");
    let at = rect(&h, "bass cutoff").center();
    drag(&mut h, at, at - vec2(0.0, 90.0));
    let middle = cutoff(&h);
    send(&mut h, [0xb0, 74, 10]);
    assert_eq!(cutoff(&h), middle);
    send(&mut h, [0xb0, 74, 100]);
    assert!(cutoff(&h) > middle, "{middle} {}", cutoff(&h));
    menu(&mut h, "Untie");
    assert!(h.state().project().controls.is_empty());
}

#[test]
fn lanes_are_drawn_and_edited() {
    let mut h = open(demo::project());
    h.get_by_label("bass cutoff").click_secondary();
    h.run_steps(3);
    h.get_by_label("Automate").click();
    h.run_steps(3);
    let points = |h: &Harness<App>| h.state().project().module("bass").unwrap().lanes.get("cutoff").cloned().unwrap_or_default();
    assert_eq!(points(&h).len(), 1);
    let lane = rect(&h, "automation bass cutoff");
    // a bar is 41.6 points wide
    click(&mut h, lane.left_top() + vec2(41.6 * 4.0, 6.0));
    assert_eq!(points(&h).len(), 2);
    assert_eq!(points(&h)[1].step, 64.0);
    let top = points(&h)[1].value;
    drag(&mut h, lane.left_top() + vec2(41.6 * 4.0, 6.0), lane.left_bottom() + vec2(41.6 * 6.0, -6.0));
    let p = points(&h);
    assert!(p.len() == 2 && p[1].step == 96.0 && p[1].value < top / 10.0, "{p:?}");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(points(&h)[1].step, 64.0, "the whole drag is one step");
    shot(&mut h, "lanes");
    h.hover_at(lane.left_top() + vec2(41.6 * 4.0, 6.0));
    h.get_by_label("clear automation bass cutoff").click();
    h.run_steps(2);
    assert!(points(&h).is_empty());
}

fn wave(freq: f32, level: f32, seconds: f32) -> Take {
    let x: Vec<f32> = (0..(48000.0 * seconds) as usize).map(|i| (i as f32 * freq / 48000.0 * std::f32::consts::TAU).sin() * level).collect();
    Take::new(48000.0, x.clone(), x)
}

/// Eight of them in a second.
fn hits() -> Take {
    let mut hits = vec![0f32; 48000];
    for hit in 0..8 {
        for i in 0..3000 {
            hits[hit * 6000 + i] = (i as f32 * 0.2).sin() * (-(i as f32) / 600.0).exp();
        }
    }
    Take::new(48000.0, hits.clone(), hits)
}

/// The samplers, the pads and the curves, by their screens.
#[test]
fn samples_are_put_in_their_keys() {
    let mut p = Project::default();
    for kind in ["sampler", "slicer", "pads", "curve"] {
        p.apply(&p.ops_to_add(kind)).unwrap();
    }
    let mut h = sized(p, 2600.0);
    // each one to the keys of its note, and the two of the same note by how loud they are
    let takes = [("low", 110.0, 0.5), ("mid soft", 220.0, 0.1), ("mid loud", 220.0, 0.8), ("high", 440.0, 0.5)];
    h.state_mut().load_samples("sampler1", takes.map(|(n, f, l)| (n.to_string(), wave(f, l, 0.5))).into(), 0);
    let zones = h.state().project().module("sampler1").unwrap().zones.clone();
    assert_eq!(zones.iter().map(|z| (z.low, z.high, z.hard)).collect::<Vec<_>>(), [(0, 51, 1.0), (52, 63, 0.5), (52, 63, 1.0), (64, 127, 1.0)]);
    h.state_mut().load_samples("slicer1", vec![("loop".into(), hits())], 0);
    assert_eq!(h.state().project().module("slicer1").unwrap().zones[0].slices.len(), 8);
    h.run_steps(3);
    let zone = |h: &Harness<App>, id: &str, i: usize| h.state().project().module(id).unwrap().zones[i].clone();

    let at = rect(&h, "sampler1 zone 4").center();
    click(&mut h, at);
    let at = rect(&h, "sampler1 low key").center();
    drag(&mut h, at, at + vec2(40.0, 0.0));
    assert!(zone(&h, "sampler1", 3).low > 66, "{:?}", zone(&h, "sampler1", 3));
    let at = rect(&h, "sampler1 sample start").center();
    let wide = rect(&h, "sampler1 sample end").center().x - at.x;
    drag(&mut h, at, at + vec2(wide * 0.14, 0.0));
    assert!((0.1..0.2).contains(&zone(&h, "sampler1", 3).start));
    let at = rect(&h, "sampler1 sample looping").center();
    click(&mut h, at);
    assert_eq!(zone(&h, "sampler1", 3).looping, prodigee_core::project::Looping::Forward);

    // enough for the last click not to count with these
    h.run_steps(30);
    // cuts: one more, one that moves, one less
    let body = rect(&h, "slicer1 loop");
    let at = pos2(body.left() + body.width() * 0.19, body.center().y);
    double_click(&mut h, at);
    assert_eq!(zone(&h, "slicer1", 0).slices.len(), 9);
    let at = rect(&h, "slicer1 cut 2").center();
    drag(&mut h, at, at + vec2(-20.0, 0.0));
    assert!(zone(&h, "slicer1", 0).slices[2] < 0.18);

    // a pad is chosen, gets a sample and its knobs appear
    let at = rect(&h, "pads1 pad 7").center();
    click(&mut h, at);
    assert!(h.query_by_label("pads1 p7_decay").is_some() && h.query_by_label("pads1 p1_decay").is_none());
    h.state_mut().load_samples("pads1", vec![("hat".into(), hits())], 6);
    h.run_steps(3);
    let z = zone(&h, "pads1", 0);
    assert_eq!((z.low, z.high, z.take.as_str()), (42, 42, "hat"));
    assert_eq!(h.state().project().module("pads1").unwrap().params["p7_sound"], 0.0);

    // drawn from one side to the other
    let area = rect(&h, "curve1 curve a");
    drag(&mut h, area.left_top() + vec2(5.0, 5.0), area.right_bottom() - vec2(5.0, 5.0));
    let curve = &h.state().project().module("curve1").unwrap().params;
    assert!(curve["a1"] > 0.8 && curve["a16"] < -0.8, "{curve:?}");
    shot(&mut h, "samples");
}

/// All that there is in the catalog can be drawn, front and back.
#[test]
fn every_module_has_a_face() {
    // or only some of them, while they are being made
    let only = std::env::var("PRODIGEE_ONLY").unwrap_or_default();
    let all: Vec<_> = prodigee_core::catalog::CATALOG.iter().filter(|s| s.kind != "output" && (only.is_empty() || only.split(' ').any(|o| o == s.kind))).collect();
    for (n, some) in all.chunks(7).enumerate() {
        let mut p = Project::default();
        for s in some {
            p.apply(&p.ops_to_add(s.kind)).unwrap();
        }
        let mut h = sized(p, 3000.0);
        shot(&mut h, &format!("faces{n}"));
        h.key_press(Key::Tab);
        h.run_steps(2);
    }
}

/// The notes of a drum machine have the names of its pieces.
#[test]
fn a_kit_has_a_row_for_each_piece() {
    for kind in ["drums_808", "beat_drum"] {
        let mut p = Project::default();
        p.apply(&p.ops_to_add(kind)).unwrap();
        let id = p.modules.iter().find(|m| m.kind == kind).unwrap().id.clone();
        let notes = prodigee_core::modules::kit(kind).unwrap().iter().enumerate().map(|(i, k)| prodigee_core::project::Note { step: i as f32, pitch: k.1, len: 1.0, vel: 0.8, word: Default::default() }).collect();
        p.apply(&[Op::Clip { id: id.clone(), clip: 1, start: Some(0.0), len: Some(16.0), cycle: None, notes: Some(notes), audio: None }]).unwrap();
        let mut h = open(p);
        let at = rect(&h, &format!("{id} clip 1")).left_center() + vec2(10.0, 0.0);
        double_click(&mut h, at);
        shot(&mut h, kind);
        for (name, _) in prodigee_core::modules::kit(kind).unwrap() {
            rect(&h, &format!("{id} key {name}"));
        }
        // a click takes away the first hit of the lowest row
        let grid = rect(&h, &format!("{id} notes"));
        click(&mut h, Pos2::new(grid.left() + 4.0, grid.bottom() - 4.0));
        let Content::Notes(left) = clip(&h, &id, 1).content else { panic!("they are notes") };
        assert!(left.len() == 15 && left.iter().all(|n| n.pitch != 36), "{kind}: {left:?}");
    }
}

/// Each recording goes to the piece that its name says, and a song from before
/// the machine changed its name still opens.
#[test]
fn the_drum_machine_takes_recordings() {
    let mut p = Project::default();
    p.apply(&p.ops_to_add("beat_drum")).unwrap();
    let old = serde_json::to_string(&p).unwrap().replace("\"beat_drum\"", "\"linn_drum\"");
    assert!(old.contains("linn_drum\""));
    let p = Project::from_json(&old).unwrap();
    let mut h = open(p);
    let takes = ["my kick", "Snare", "tom", "strange"].map(|n| (n.to_string(), wave(200.0, 0.2, 0.5)));
    h.state_mut().load_samples("beat_drum1", takes.into(), 0);
    h.run_steps(2);
    let keys: Vec<u8> = h.state().project().module("beat_drum1").unwrap().zones.iter().map(|z| z.low).collect();
    // what says nothing takes the first piece that is left
    assert_eq!(keys, [36, 38, 41, 45, 48, 37]);
    shot(&mut h, "beat_samples");
}

/// Several clips at once, the tools, the fades, and the menus of the ruler.
#[test]
fn the_song_is_arranged() {
    let mut h = open(demo::project());
    let starts = |h: &Harness<App>, id: &str| h.state().project().module(id).unwrap().clips.iter().map(|c| c.start).collect::<Vec<_>>();
    let (bass, drums) = (starts(&h, "bass"), starts(&h, "drums"));
    // one, another one with Ctrl, and both move
    let a = rect(&h, "bass clip 1");
    click(&mut h, a.left_center() + vec2(20.0, 0.0));
    let b = rect(&h, "drums clip 1").left_center() + vec2(20.0, 0.0);
    h.event(Event::ModifiersChanged(Modifiers::COMMAND));
    click(&mut h, b);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(30);
    let bar = 16.0 * 2.6;
    drag(&mut h, a.left_center() + vec2(60.0, 0.0), a.left_center() + vec2(60.0 + bar, 0.0));
    assert_eq!((starts(&h, "bass")[0], starts(&h, "drums")[0]), (bass[0] + 16.0, drums[0] + 16.0));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!((starts(&h, "bass"), starts(&h, "drums")), (bass, drums));

    // the tools
    let count = |h: &Harness<App>| h.state().project().module("bass").unwrap().clips.len();
    let before = count(&h);
    let at = rect(&h, "Cut").center();
    click(&mut h, at);
    let at = rect(&h, "bass clip 1");
    click(&mut h, at.left_center() + vec2(bar * 2.0, 0.0));
    assert_eq!(count(&h), before + 1);
    let at = rect(&h, "Mute").center();
    click(&mut h, at);
    let at = rect(&h, "bass clip 1").center();
    click(&mut h, at);
    assert!(clip(&h, "bass", 1).mute);
    let at = rect(&h, "Erase").center();
    click(&mut h, at);
    let at = rect(&h, "bass clip 1").center();
    click(&mut h, at);
    assert_eq!(count(&h), before);
    let at = rect(&h, "Select").center();
    click(&mut h, at);

    // the menu of a track
    let at = rect(&h, "track bass").left_center() + vec2(60.0, 0.0);
    h.hover_at(at);
    h.step();
    h.event(Event::PointerButton { pos: at, button: eframe::egui::PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    h.step();
    h.event(Event::PointerButton { pos: at, button: eframe::egui::PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);
    shot(&mut h, "track");
    let at = rect(&h, "Duplicate").center();
    click(&mut h, at);
    let p = h.state().project();
    assert!(p.module("bass2").is_some_and(|m| m.clips == p.module("bass").unwrap().clips));
    assert_eq!(p.channel_of("bass2").map(|c| c.id.as_str()), Some("bass2_ch"));
}

/// The notes of a clip are chosen, moved and changed together.
#[test]
fn notes_are_chosen_and_moved() {
    let mut p = Project::default();
    p.apply(&p.ops_to_add("synth")).unwrap();
    let ops: Vec<Op> = serde_json::from_value(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": 48}, {"step": 4, "pitch": 52}, {"step": 8, "pitch": 55}]}])).unwrap();
    p.apply(&ops).unwrap();
    let mut h = open(p);
    let notes = |h: &Harness<App>| match &clip(h, "synth1", 1).content {
        Content::Notes(n) => n.iter().map(|n| (n.step, n.pitch, n.len)).collect::<Vec<_>>(),
        _ => panic!(),
    };
    let at = rect(&h, "synth1 clip 1").center();
    double_click(&mut h, at);
    let at = rect(&h, "synth1 select").center();
    click(&mut h, at);
    let field = rect(&h, "synth1 notes");
    let (wide, high) = (field.width() / 16.0, field.height() / 24.0);
    let place = |step: f32, pitch: u8| pos2(field.left() + (step + 0.4) * wide, field.bottom() - ((pitch - 48) as f32 + 0.5) * high);
    // a box around the first two
    drag(&mut h, place(6.0, 54), place(0.0, 48));
    drag(&mut h, place(4.0, 52), place(6.0, 57));
    assert_eq!(notes(&h), [(2.0, 53, 1.0), (6.0, 57, 1.0), (8.0, 55, 1.0)]);
    h.key_press(Key::ArrowDown);
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(notes(&h), [(3.0, 52, 1.0), (7.0, 56, 1.0), (8.0, 55, 1.0)]);
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!(notes(&h), [(8.0, 55, 1.0)], "the clip stays, only the chosen notes go");
    // its end, and how hard it is
    let end = pos2(field.left() + 9.0 * wide - 2.0, place(8.0, 55).y);
    drag(&mut h, end, end + vec2(3.0 * wide, 0.0));
    assert_eq!(notes(&h), [(8.0, 55, 4.0)]);
    let low = rect(&h, "synth1 velocities");
    let at = pos2(low.left() + 8.0 * wide + 1.0, low.bottom() - low.height() * 0.3);
    click(&mut h, at);
    shot(&mut h, "roll");
    let vel = match &clip(&h, "synth1", 1).content { Content::Notes(n) => n[0].vel, _ => 0.0 };
    assert!((0.2..0.45).contains(&vel), "{vel}");
}

/// A clip of sound: its fades, and its new sounds.
#[test]
fn sound_is_faded_and_stretched() {
    let mut h = open(Project::default());
    h.state_mut().import_take(wave(440.0, 0.5, 2.0), "", None, 0.0);
    h.run_steps(3);
    let sound = |h: &Harness<App>| match &clip(h, "audio1", 1).content { Content::Audio(s) => s.clone(), _ => panic!() };
    let at = rect(&h, "audio1 clip 1 fade in").center();
    drag(&mut h, at, at + vec2(10.0, 0.0));
    assert!(sound(&h).fade_in > 0.1, "{:?}", sound(&h));
    let ctx = h.ctx.clone();
    h.state_mut().rework(&ctx, "audio1", 1, prodigee::sequencer::Rework::Stretch(1.5, 0.0));
    let start = Instant::now();
    while sound(&h).take == "take1" && start.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(20));
        h.step();
    }
    assert!((clip(&h, "audio1", 1).len - 24.0).abs() < 0.1, "{}", clip(&h, "audio1", 1).len);
    assert!((h.state().project().steps_of(0.0, 3.0) - 24.0).abs() < 0.01);
}

fn right_click(h: &mut Harness<App>, at: eframe::egui::Pos2) {
    h.hover_at(at);
    h.step();
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: eframe::egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run_steps(4);
}

/// Channels are taken to their place among the loudspeakers.
#[test]
fn channels_are_placed_in_the_room() {
    let mut p = demo::project();
    p.apply(&[Op::set("out", "format", 5.0), Op::set("pad_ch", "spread", 0.0), Op::set("pad_ch", "pan", 0.0), Op::set("pad_ch", "y", 0.5)]).unwrap();
    let mut h = open(p);
    h.key_press(Key::F9);
    h.run_steps(3);
    shot(&mut h, "room");
    let get = |h: &Harness<App>, key: &str| {
        let m = h.state().project().module("pad_ch").unwrap();
        m.get(m.spec().param(key).unwrap())
    };
    let from = rect(&h, "pad_ch place").center();
    drag(&mut h, from, from + vec2(-90.0, 75.0));
    assert!(get(&h, "pan") < -0.1 && get(&h, "y") < 0.4, "{} {}", get(&h, "pan"), get(&h, "y"));
    let from = rect(&h, "pad_ch place height").center();
    drag(&mut h, from, from - vec2(0.0, 30.0));
    assert!(get(&h, "z") > 0.1);
    let at = rect(&h, "Pair in front").center();
    click(&mut h, at);
    assert_eq!((get(&h, "spread"), get(&h, "z"), get(&h, "y")), (1.0, 0.0, 1.0));
}

/// From the strip of a channel: a group, a parallel one, and its knobs in another.
#[test]
fn strips_have_a_menu() {
    let mut h = open(demo::project());
    h.key_press(Key::F5);
    h.run_steps(2);
    let menu = |h: &mut Harness<App>, id: &str, item: &str| {
        let at = rect(h, &format!("{id} strip")).center();
        right_click(h, at);
        let at = rect(h, item).center();
        click(h, at);
        h.run_steps(2);
    };
    menu(&mut h, "bass_ch", "Copy its knobs");
    menu(&mut h, "pad_ch", "Paste them here");
    let knobs = |h: &Harness<App>, id: &str| { let m = h.state().project().module(id).unwrap(); m.get(m.spec().param("hpf").unwrap()) };
    assert_eq!(knobs(&h, "pad_ch"), knobs(&h, "bass_ch"));
    menu(&mut h, "drums_ch", "Parallel channel");
    assert_eq!(h.state().project().cable_to("drums_par1", "in").unwrap().from.module, "drums");
    menu(&mut h, "bass_ch", "Goes to");
    shot(&mut h, "strip_menu");
    let at = rect(&h, "A new group").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(h.state().project().module("bass_ch").unwrap().route.as_deref(), Some("group1"));
    shot(&mut h, "desk_groups");
}

/// A module of knobs, tied from the menu of another; folding, and a patch.
#[test]
fn macros_folds_and_patches() {
    let mut p = Project::default();
    p.apply(&p.ops_to_add("synth")).unwrap();
    p.apply(&p.ops_to_add("knobs")).unwrap();
    p.apply(&p.ops_to_add("lanes")).unwrap();
    let mut h = open(p);
    let at = rect(&h, "synth1 cutoff").center();
    right_click(&mut h, at);
    for name in ["Move it with a knob of…", "knobs1", "3"] {
        // the last ones are under the submenus: the one that was opened last
        let all: Vec<_> = h.get_all_by_label(name).map(|n| n.rect()).collect();
        let at = all.iter().max_by(|a, b| a.left().total_cmp(&b.left())).unwrap().center();
        click(&mut h, at);
        h.run_steps(3);
    }
    assert_eq!(h.state().project().link("synth1", "cutoff").map(|l| l.param.as_str()), Some("k3"));
    h.key_press(Key::Escape);
    h.run_steps(3);
    let at = rect(&h, "knobs1 k3").center();
    drag(&mut h, at, at - vec2(0.0, 120.0));
    let p = h.state().project();
    let m = p.module("synth1").unwrap();
    assert!(p.value(m, m.spec().param("cutoff").unwrap(), 0.0) > m.get(m.spec().param("cutoff").unwrap()) + 100.0);
    // a lane is drawn, and it is made shorter
    let lane = rect(&h, "lanes1 lane Move");
    // over the first four steps, whatever the panel is wide
    drag(&mut h, lane.left_top() + vec2(10.0, 4.0), lane.left_top() + vec2(lane.width() * 0.15, 30.0));
    let end = rect(&h, "lanes1 end of Move").center();
    drag(&mut h, end, end - vec2(lane.width() / 2.0, 0.0));
    let m = h.state().project().module("lanes1").unwrap();
    let steps: Vec<f32> = (1..5).map(|i| m.get(m.spec().param(&format!("n{i}")).unwrap())).collect();
    assert!(steps[0] > 5.0 && steps[1] < steps[0] && steps[2] < steps[1] && (6.0..11.0).contains(&m.get(m.spec().param("n_len").unwrap())));
    shot(&mut h, "macros");
    // folded, its knobs are not there
    h.run_steps(30);
    h.get_by_label("Fold synth1").click();
    h.run_steps(2);
    assert!(h.query_by_label("synth1 cutoff").is_none());
    let data = prodigee_core::file::save(&h.state().project().part("synth1"), &Default::default()).unwrap();
    h.state_mut().bring_file(&data).unwrap();
    h.run_steps(2);
    let p = h.state().project();
    assert!(p.module("synth2").is_some() && p.link("synth2", "cutoff").is_some());
}

/// A block is made, written, placed, silenced in a track and taken to the song.
#[test]
fn blocks_are_placed() {
    let mut p = Project::default();
    for kind in ["bassline", "synth"] {
        p.apply(&p.ops_to_add(kind)).unwrap();
    }
    let mut h = sized(p, 1000.0);
    let menu = |h: &mut Harness<App>, title: &str, item: &str| {
        for name in [title, item] {
            let at = rect(h, name).center();
            click(h, at);
            h.run_steps(3);
        }
        h.run_steps(30);
    };
    menu(&mut h, "Blocks", "New block");
    assert_eq!(h.state().project().viewing().map(|b| b.block), Some(1));
    // two clips, and its end two bars sooner
    for id in ["bassline1", "synth1"] {
        let at = rect(&h, &format!("{id} track")).left_center() + vec2(10.0, 0.0);
        double_click(&mut h, at);
        assert_eq!(h.state().project().module(id).unwrap().clips.len(), 1);
        h.run_steps(30);
    }
    let end = rect(&h, "block end").center();
    drag(&mut h, end, end - vec2(2.0 * 16.0 * 2.6, 0.0));
    assert_eq!(h.state().project().blocks[0].len, 32.0);
    shot(&mut h, "block");

    click_label(&mut h, "Song");
    assert!(h.state().project().viewing().is_none() && h.state().project().module("synth1").unwrap().clips.is_empty());
    h.run_steps(30);
    let row = rect(&h, "blocks row");
    double_click(&mut h, row.left_center() + vec2(50.0, 0.0));
    let placed = |h: &Harness<App>| h.state().project().placed.clone();
    assert_eq!((placed(&h)[0].start, placed(&h)[0].len), (16.0, 32.0));
    h.run_steps(30);
    // longer by its end, and later by the middle
    let at = rect(&h, "place 1");
    drag(&mut h, at.right_center() - vec2(3.0, 0.0), at.right_center() + vec2(16.0 * 2.6 * 3.0, 0.0));
    assert_eq!(placed(&h)[0].len, 80.0);
    let at = rect(&h, "place 1").center();
    drag(&mut h, at, at + vec2(16.0 * 2.6, 0.0));
    assert_eq!(placed(&h)[0].start, 32.0);
    let first = h.state().project().heard().module("synth1").unwrap().clips.len();
    assert_eq!(first, 3);
    // the tool that silences works on the tracks of a block
    click_label(&mut h, "Mute");
    let at = rect(&h, "synth1 from block 1").center();
    click(&mut h, at);
    assert_eq!(placed(&h)[0].mute, ["synth1"]);
    shot(&mut h, "blocks");
    click_label(&mut h, "Select");
    h.run_steps(30);
    let at = rect(&h, "place 1").center();
    right_click(&mut h, at);
    h.run_steps(3);
    click_label(&mut h, "Write it in the tracks");
    let of = |h: &Harness<App>, id: &str| h.state().project().module(id).unwrap().clips.len();
    assert_eq!((of(&h, "bassline1"), of(&h, "synth1")), (3, 0));
    h.run_steps(30);
    let at = rect(&h, "place 1").center();
    click(&mut h, at);
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert!(placed(&h).is_empty());
}

/// The buttons of the drums, the steps with their curve, the operators and the
/// sample whose time goes apart.
#[test]
fn patterns_are_drawn() {
    let mut p = Project::default();
    for kind in ["drums", "synth", "operators", "elastic"] {
        p.apply(&p.ops_to_add(kind)).unwrap();
    }
    p.apply(&p.ops_to_insert("beat", "drums1")).unwrap();
    p.apply(&p.ops_to_insert("steps", "synth1")).unwrap();
    let mut h = sized(p, 3000.0);
    h.state_mut().load_samples("elastic1", vec![("tone".into(), wave(220.0, 0.5, 1.0))], 0);
    h.run_steps(3);
    let get = |h: &Harness<App>, id: &str, key: &str| {
        let m = h.state().project().module(id).unwrap();
        m.get(m.spec().param(key).unwrap())
    };
    assert_eq!(h.state().project().module("elastic1").unwrap().zones[0].root.round(), 57.0);
    shot(&mut h, "patterns");
    for name in ["clear", "brush Hard"] {
        let at = rect(&h, &format!("beat1 {name}")).center();
        click(&mut h, at);
    }
    let field = rect(&h, "beat1 buttons");
    let cell = |row: f32, step: f32| field.min + vec2((step + 0.5) * field.width() / 16.0, (row + 0.5) * field.height() / 8.0);
    // one, and four in a row with the mouse down; then one of them away
    click(&mut h, cell(1.0, 4.0));
    drag(&mut h, cell(2.0, 8.0), cell(2.0, 11.0));
    assert_eq!((get(&h, "beat1", "a2_hard"), get(&h, "beat1", "a3_hard")), (16.0, 3840.0));
    h.run_steps(30);
    click(&mut h, cell(2.0, 9.0));
    assert_eq!(get(&h, "beat1", "a3_hard"), 3328.0);
    for name in ["copy", "pattern B", "paste", "later"] {
        h.run_steps(30);
        let at = rect(&h, &format!("beat1 {name}")).center();
        click(&mut h, at);
    }
    assert_eq!((get(&h, "beat1", "pattern"), get(&h, "beat1", "b2_hard"), get(&h, "beat1", "a2_hard")), (2.0, 32.0, 16.0));

    let lane = rect(&h, "steps1 lane Note");
    drag(&mut h, lane.left_top() + vec2(10.0, 3.0), lane.left_bottom() + vec2(lane.width() * 0.16, -3.0));
    let notes: Vec<f32> = (1..4).map(|i| get(&h, "steps1", &format!("a_n{i}"))).collect();
    assert!(notes[0] > notes[1] && notes[1] > notes[2], "{notes:?}");
    let was = get(&h, "steps1", "a_t2");
    let at = rect(&h, "steps1 tie 2").center();
    click(&mut h, at);
    assert_ne!(get(&h, "steps1", "a_t2"), was);

    let was = get(&h, "operators1", "m43");
    let at = rect(&h, "operators1 m43").center();
    drag(&mut h, at, at + vec2(36.0, 0.0));
    assert!(get(&h, "operators1", "m43") > was + 0.1);
    let at = rect(&h, "operators1 operator 4").center();
    click(&mut h, at);
    h.run_steps(2);
    assert!(h.query_by_label("operators1 o4_attack").is_some() && h.query_by_label("operators1 o1_attack").is_none());
    let at = rect(&h, "elastic1 sample start").center();
    drag(&mut h, at, at + vec2(100.0, 0.0));
    assert!(h.state().project().module("elastic1").unwrap().zones[0].start > 0.05);
    shot(&mut h, "patterns_after");
}

/// One of another program: its knobs in pages, and what happens without it.
#[test]
fn plugins_have_a_place() {
    use prodigee_plugins::{Format, Found, Knob, register};
    let knob = |i: usize| Knob {
        key: format!("p{i}"),
        name: format!("{} {i}", ["Cutoff", "A name that is much longer than its knob"][i % 2]),
        group: format!("Group {}", i / 5),
        max: 1.0,
        default: 0.5,
        texts: (0..5).map(|n| format!("{} Hz", n * 100)).collect(),
        ..Default::default()
    };
    // there is no such file, so it has no sound: the rest is as with any other
    let found = Found { format: Format::Clap, path: "/nowhere/great.clap".into(), id: "org.great".into(), name: "Great Synth".into(), vendor: "Somebody".into(), notes: true, sends: true, player: false, inputs: vec![], outputs: vec![2, 2], knobs: (0..60).map(knob).collect(), window: true };
    register(&found);
    let mut h = open(Project::default());
    for name in ["Add", "Plugins"] {
        h.get_by_label(name).click();
        h.run_steps(3);
    }
    shot(&mut h, "plugins_menu");
    // it also gives notes, so it can go before another
    let mut both: Vec<_> = h.get_all_by_label_contains("Great Synth").map(|n| n.rect().center()).collect();
    both.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(both.len(), 2);
    click(&mut h, both[0]);
    h.run_steps(5);
    h.key_press(Key::Escape);
    h.run_steps(5);
    let p = h.state().project();
    let m = p.module("great_synth1").unwrap();
    assert_eq!(p.channel_of("great_synth1").unwrap().id, "great_synth1_ch");
    assert_eq!((m.kind.as_str(), m.spec().params[1].show(0.3)), ("clap:org.great/Great Synth", "120 Hz".into()));
    assert!(h.query_by_label("great_synth1 p23").is_some() && h.query_by_label("great_synth1 p24").is_none());
    h.get_by_label("great_synth1 next knobs").click();
    h.run_steps(3);
    let at = rect(&h, "great_synth1 p24").center();
    drag(&mut h, at, at - vec2(0.0, 40.0));
    assert!(h.state().project().module("great_synth1").unwrap().params["p24"] > 0.6);
    shot(&mut h, "plugin");
    for name in ["Add", "Plugins"] {
        h.get_by_label(name).click();
        h.run_steps(3);
    }
    click(&mut h, both[1]);
    h.run_steps(5);
    h.key_press(Key::Escape);
    h.run_steps(3);
    let p = h.state().project();
    let before = p.modules.iter().find(|m| m.kind.ends_with("#notes")).unwrap();
    assert_eq!(p.cable_to("great_synth1", "notes").unwrap().from.module, before.id);
    shot(&mut h, "plugin_before");
    // in another computer: nothing of it is lost
    let text = h.state().project().to_json().replace("org.great", "org.other");
    let p = Project::from_json(&text).unwrap();
    assert_eq!(p.to_json(), text);
    let h = open(p);
    assert!(h.query_by_label("great_synth1 window").is_none() && h.query_by_label("great_synth1 p23").is_some());
}

/// What is recorded twice in the same place has two versions, and a click goes
/// from one to the other.
#[test]
fn a_click_chooses_the_version() {
    let ops = json!([{"op": "add", "kind": "audio", "id": "voice"}, {"op": "clip", "id": "voice", "clip": 1, "start": 0, "len": 32, "audio": {"take": "b", "offset": 1, "versions": [{"take": "a", "offset": 0.5}, {"take": "b", "offset": 1}]}}]);
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    let mut h = open(p);
    let now = |h: &Harness<App>| {
        let Content::Audio(s) = clip(h, "voice", 1).content else { panic!() };
        (s.take.clone(), s.offset, s.versions.len())
    };
    shot(&mut h, "versions");
    h.get_by_label("voice clip 1 version").click();
    h.run_steps(3);
    assert_eq!(now(&h), ("a".into(), 0.5, 2));
    h.get_by_label("voice clip 1 version").click();
    h.run_steps(3);
    assert_eq!(now(&h), ("b".into(), 1.0, 2));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(now(&h).0, "a");
}

/// Records what a channel gives, chosen from its strip, and from the module.
#[test]
fn a_channel_is_recorded_in_a_track() {
    let mut h = open(demo::project());
    h.key_press(Key::F5);
    h.run_steps(2);
    let at = rect(&h, "bass_ch strip").center();
    right_click(&mut h, at);
    let at = rect(&h, "Record it in a new track").center();
    click(&mut h, at);
    h.run_steps(2);
    let from = |h: &Harness<App>| h.state().project().cable_to("audio1", "in").map(|c| c.from.to_string());
    assert_eq!(from(&h).as_deref(), Some("bass_ch.out"));
    h.get_by_label("Count-in").click();
    h.run_steps(2);
    h.get_by_label("Record").click();
    h.run_steps(2);
    std::thread::sleep(Duration::from_millis(900));
    h.run_steps(2);
    h.get_by_label("Stop").click();
    let limit = Instant::now() + Duration::from_secs(5);
    while h.state().project().module("audio1").unwrap().clips.is_empty() {
        assert!(Instant::now() < limit, "the recording does not arrive");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    assert_eq!(clip(&h, "audio1", 1).start, 0.0);
    // from the rack, another thing
    h.key_press(Key::F6);
    h.run_steps(3);
    h.get_by_label("audio1 records").scroll_to_me();
    h.run_steps(20);
    let at = rect(&h, "audio1 records").center();
    click(&mut h, at);
    shot(&mut h, "records");
    let at = rect(&h, "The whole mix").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(from(&h).as_deref(), Some("out.insert_send"));
    let at = rect(&h, "audio1 records").center();
    click(&mut h, at);
    let at = rect(&h, "The sound card").center();
    click(&mut h, at);
    h.run_steps(2);
    assert_eq!(from(&h), None);
}

#[test]
fn the_keys_of_the_commands_are_chosen() {
    let mut h = open(demo::project());
    h.get_by_label("File").click();
    h.run_steps(2);
    h.get_by_label("Keys of the commands…").click();
    h.run_steps(3);
    shot(&mut h, "keys");
    let looping = |h: &Harness<App>| h.state().project().looping.on;
    let before = looping(&h);
    h.get_by_label("key of loop").click();
    h.run_steps(2);
    // that key was of another, which loses it
    h.key_press(Key::F7);
    h.run_steps(2);
    assert_eq!(looping(&h), before);
    assert!(h.query_by_label("ruler").is_some() && h.query_by_label_contains("Sequencer had it").is_some());
    h.key_press(Key::F7);
    h.run_steps(2);
    assert_eq!(looping(&h), !before);
    h.key_press(Key::L);
    h.run_steps(2);
    assert_eq!(looping(&h), !before);
    h.get_by_label("All as they came").click();
    h.run_steps(2);
    h.key_press(Key::L);
    h.run_steps(2);
    assert_eq!(looping(&h), before);
    // Esc leaves it as it was, and Shift counts
    h.get_by_label("key of loop").click();
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::SHIFT, Key::L);
    h.run_steps(2);
    assert_eq!(looping(&h), before);
    h.key_press(Key::F7);
    h.run_steps(2);
    assert!(h.query_by_label("ruler").is_none());
}

#[test]
fn the_song_goes_with_the_clock_of_another() {
    let mut h = open(demo::project());
    h.state_mut().follow(Some("box"));
    h.run_steps(2);
    assert!(h.query_by_label_contains("waits for the clock").is_some());
    h.key_press(Key::Space);
    h.run_steps(2);
    assert!(!h.state().playing() && h.query_by_label_contains("it starts when the other machine does").is_some());
    let period = Duration::from_secs_f64(60.0 / 100.0 / 24.0);
    let mut next = Instant::now();
    h.state().beat("box", &[0xfa]);
    for i in 0..72 {
        h.state().beat("box", &[0xf8]);
        h.state().beat("another", &[0xfc]);
        next += period;
        if i % 4 == 0 {
            h.step();
        }
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    h.run_steps(2);
    assert!(h.state().playing());
    let tempo = h.state().project().tempo;
    assert!((tempo - 100.0).abs() < 2.0, "{tempo}");
    shot(&mut h, "follows");
    h.state().beat("box", &[0xfc]);
    std::thread::sleep(Duration::from_millis(100));
    h.run_steps(3);
    assert!(!h.state().playing());
    h.state_mut().follow(None);
    h.key_press(Key::Space);
    h.run_steps(3);
    assert!(h.state().playing());
}

#[test]
fn the_equalizer_opens_over_the_desk() {
    let mut h = open(demo::project());
    h.key_press(Key::F5);
    h.run_steps(2);
    for (strip, channel, has) in [("pad_ch strip", "pad_ch", false), ("pad_ch strip", "pad_ch", true), ("out strip", "out", false)] {
        let at = rect(&h, strip).center();
        if strip == "out strip" { click(&mut h, at) } else { right_click(&mut h, at) }
        let had = h.state().project().equalizer_of(channel).is_some();
        assert_eq!(had, has);
        let at = rect(&h, if has { "Its equalizer" } else { "Add an equalizer" }).center();
        click(&mut h, at);
        h.run_steps(4);
        assert!(h.state().project().equalizer_of(channel).is_some());
        assert_eq!(h.state().project().modules.iter().filter(|m| m.kind == "equalizer").count(), if channel == "out" { 2 } else { 1 });
    }
    shot(&mut h, "desk_equalizer");
    assert!(h.query_by_label_contains("Equalizer of the master").is_some());
}

/// The program ends without warning, and nothing is lost: neither what was
/// recorded nor what was done.
#[test]
fn what_was_not_saved_comes_back() {
    let root = std::env::temp_dir().join(format!("prodigee-unsaved-{}", std::process::id()));
    let songs = |root: &std::path::Path| std::fs::read_dir(root).into_iter().flatten().flatten().filter(|e| e.path().join("song.json").exists()).count();
    let mut h = open(demo::project());
    h.state_mut().keep_aside(root.clone());
    h.run_steps(5);
    assert!(!root.exists(), "there is nothing to keep yet");
    h.get_by_label("track voice rec").click();
    h.get_by_label("Count-in").click();
    h.run_steps(3);
    h.get_by_label("Record").click();
    h.run_steps(2);
    std::thread::sleep(Duration::from_millis(500));
    h.run_steps(2);
    h.get_by_label("Stop").click();
    let limit = Instant::now() + Duration::from_secs(5);
    // a recording does not wait for its turn
    let takes = |root: &std::path::Path| std::fs::read_dir(root).into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path().join("song.json")).is_ok_and(|t| t.contains("take1.wav")));
    while !takes(&root) {
        assert!(Instant::now() < limit, "it is not kept");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    let before = h.state().project().clone();
    assert_eq!(before.module("voice").unwrap().clips.len(), 1);
    // while it is open, nobody else offers it
    let mut other = open(demo::project());
    other.state_mut().keep_aside(root.clone());
    other.run_steps(3);
    assert!(other.query_by_label("Bring it back").is_none());
    drop((other, h));

    let mut h = open(demo::project());
    h.state_mut().keep_aside(root.clone());
    h.run_steps(3);
    assert!(h.query_by_label("A song without a name").is_some() && h.query_by_label("less than a minute ago").is_some());
    shot(&mut h, "left_behind");
    h.get_by_label("Bring it back").click();
    h.run_steps(3);
    let mut after = h.state().project().clone();
    // it never opens with a microphone on
    let mut before = before;
    for p in [&mut before, &mut after] {
        p.apply(&[Op::set("voice", "rec", 0.0)]).unwrap();
    }
    assert_eq!(after, before);
    assert_eq!(songs(&root), 1);
    // it is there until the song is saved, or it ends well
    eframe::App::on_exit(h.state_mut());
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
    drop(h);

    // one that is broken does not stop anything, and can be thrown away
    let bad = root.join("1-1");
    std::fs::create_dir_all(&bad).unwrap();
    for (name, what) in [("lock", ""), ("song.json", "{"), ("mine.txt", "of the person")] {
        std::fs::write(bad.join(name), what).unwrap();
    }
    let mut h = open(demo::project());
    h.state_mut().keep_aside(root.clone());
    h.run_steps(3);
    h.get_by_label("Bring it back").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("It cannot be read").is_some());
    h.get_by_label("Throw it away").click();
    h.run_steps(3);
    assert!(h.query_by_label("Throw it away").is_none());
    // only what is ours
    assert_eq!(std::fs::read_dir(&bad).unwrap().count(), 1);
    std::fs::remove_dir_all(&root).unwrap();
}

/// The program ends in the middle of a recording: what there was until then is
/// in its track.
#[test]
fn a_recording_that_did_not_end_comes_back() {
    let root = std::env::temp_dir().join(format!("prodigee-live-{}", std::process::id()));
    let files = |root: &std::path::Path| -> Vec<String> {
        let inside = std::fs::read_dir(root).into_iter().flatten().flatten().flat_map(|e| std::fs::read_dir(e.path()).unwrap().flatten());
        inside.map(|e| e.file_name().to_string_lossy().into_owned()).collect()
    };
    let record = |h: &mut Harness<App>, ms: u64| {
        h.get_by_label("Record").click();
        for _ in 0..ms / 20 {
            std::thread::sleep(Duration::from_millis(20));
            h.step();
        }
    };
    let wait = |h: &mut Harness<App>, what: &str, until: &dyn Fn(&Harness<App>) -> bool| {
        let limit = Instant::now() + Duration::from_secs(5);
        while !until(h) {
            assert!(Instant::now() < limit, "{what}: {:?}", files(&root));
            std::thread::sleep(Duration::from_millis(10));
            h.step();
        }
    };
    let clips = |h: &Harness<App>| h.state().project().module("voice").unwrap().clips.len();
    let mut h = open(demo::project());
    h.state_mut().keep_aside(root.clone());
    h.get_by_label("track voice rec").click();
    h.get_by_label("Count-in").click();
    h.run_steps(3);
    // one that ends: its files leave when the song has it
    record(&mut h, 600);
    assert!(files(&root).iter().any(|f| f == "live1-0.raw"), "{:?}", files(&root));
    h.get_by_label("Stop").click();
    wait(&mut h, "it does not end", &|h| clips(h) == 1 && files(&root).iter().any(|f| f == "take1.wav") && !files(&root).iter().any(|f| f.starts_with("live")));
    // and one that does not
    h.key_press(Key::Home);
    h.run_steps(2);
    record(&mut h, 1200);
    assert!(files(&root).iter().any(|f| f == "live2.json"), "{:?}", files(&root));
    drop(h);

    let mut h = open(demo::project());
    h.state_mut().keep_aside(root.clone());
    h.run_steps(3);
    h.get_by_label("Bring it back").click();
    h.run_steps(3);
    let m = h.state().project().module("voice").unwrap().clone();
    let last = m.clips.iter().max_by(|a, b| a.len.total_cmp(&b.len)).unwrap();
    let seconds = last.len * 15.0 / 124.0;
    assert!(last.start == 0.0 && (0.7..2.0).contains(&seconds), "{seconds} {:?}", m.clips);
    wait(&mut h, "it is not kept", &|_| !files(&root).iter().any(|f| f.starts_with("live")));
    // it is not put twice
    drop(h);
    let mut h = open(demo::project());
    h.state_mut().keep_aside(root.clone());
    h.run_steps(3);
    h.get_by_label("Bring it back").click();
    h.run_steps(3);
    assert_eq!(h.state().project().module("voice").unwrap().clips, m.clips);
    eframe::App::on_exit(h.state_mut());
    std::fs::remove_dir(&root).unwrap();
}

/// The songs that come with the program open from the menu and play.
#[test]
fn the_demo_songs_open() {
    let mut h = open(demo::project());
    h.get_by_label("File").click();
    h.run_steps(2);
    h.get_by_label_contains("Demo songs").click();
    h.run_steps(3);
    h.get_by_label("The weight of snow").click();
    h.run_steps(3);
    assert!(h.state().project().module("cello").is_some());
    assert!(h.get_all_by_label_contains("load ").count() > 0);
}

/// All of them can be reached from the empty song, also in the smallest window.
#[test]
fn the_demo_songs_fit_in_the_window() {
    for wide in [900.0, 1440.0] {
        let h = {
            let mut h = Harness::builder().with_size(vec2(wide, 700.0)).with_step_dt(1.0 / 60.0).build_eframe(|cx| App::plain(&cx.egui_ctx, Project::default()));
            h.run_steps(3);
            h
        };
        for song in prodigee_core::songs::SONGS {
            let at = h.get_by_label(&format!("Open {}", song.name)).rect();
            assert!(at.left() >= 0.0 && at.right() <= wide && at.bottom() <= 700.0, "{} at {at:?} of {wide}", song.name);
        }
    }
}

/// Clips go to other tracks, leave copies, start later, and several are cut at once.
#[test]
fn clips_change_track_and_go_together() {
    let project = || {
        let mut p = Project::default();
        p.apply(&p.ops_to_add("synth")).unwrap();
        p.apply(&p.ops_to_add("synth")).unwrap();
        let ops: Vec<Op> = serde_json::from_value(json!([
            {"op": "clip", "id": "synth1", "clip": 1, "start": 16, "len": 32, "notes": [{"step": 0, "pitch": 48}, {"step": 20, "pitch": 52}]},
            {"op": "mark", "id": "synth1", "clip": 1, "name": "Riff"},
            {"op": "clip", "id": "synth2", "clip": 1, "start": 64, "len": 32, "notes": [{"step": 4, "pitch": 60}]}
        ])).unwrap();
        p.apply(&ops).unwrap();
        p
    };
    let bar = 16.0 * 2.6;
    let clips = |h: &Harness<App>, id: &str| h.state().project().module(id).unwrap().clips.clone();
    let undo = |h: &mut Harness<App>| {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run_steps(2);
    };
    let mut h = open(project());
    let before = h.state().project().clone();
    let a = rect(&h, "synth1 clip 1").center();
    let below = rect(&h, "synth2 track").center().y;

    // to the track below, a bar later, in one step of undo
    drag(&mut h, a, pos2(a.x + bar, below));
    assert!(clips(&h, "synth1").is_empty());
    let new = &clips(&h, "synth2")[..];
    let new = new.iter().find(|c| c.name.as_deref() == Some("Riff")).expect("with its name");
    assert_eq!((new.start, new.len), (32.0, 32.0));
    undo(&mut h);
    assert_eq!(*h.state().project(), before);

    // with Ctrl it leaves a copy
    h.event(Event::ModifiersChanged(Modifiers::COMMAND));
    drag(&mut h, a, pos2(a.x + 6.0 * bar, a.y));
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
    assert_eq!(clips(&h, "synth1").iter().map(|c| c.start).collect::<Vec<_>>(), [16.0, 112.0]);
    undo(&mut h);
    assert_eq!(*h.state().project(), before);

    // from its start: what is left sounds where it did
    let r = rect(&h, "synth1 clip 1");
    drag(&mut h, r.left_center() + vec2(2.0, 0.0), r.left_center() + vec2(2.0 + bar, 0.0));
    let c = clips(&h, "synth1").remove(0);
    let Content::Notes(notes) = &c.content else { panic!() };
    assert_eq!((c.start, c.len, notes.iter().map(|n| (n.step, n.pitch)).collect::<Vec<_>>()), (32.0, 16.0, vec![(4.0, 52)]));
    undo(&mut h);
    assert_eq!(*h.state().project(), before);

    // a box that grows over both and shrinks again has only the last
    let b = rect(&h, "synth2 clip 1").center();
    let from = pos2(a.x + 9.0 * bar, b.y + 12.0);
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for to in [pos2(a.x, a.y), b] {
        for i in 1..=4 {
            h.hover_at(from + (to - from) * i as f32 / 4.0);
            h.step();
        }
    }
    h.drop_at(b);
    h.run_steps(2);
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!((clips(&h, "synth1").len(), clips(&h, "synth2").len()), (1, 0));
    undo(&mut h);

    // both are cut, and both come back
    drag(&mut h, from, a);
    h.input_mut().events.push(Event::Cut);
    h.step();
    let text = h.output().platform_output.commands.iter().find_map(|c| if let OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None }).expect("in the clipboard");
    h.run_steps(2);
    assert!(clips(&h, "synth1").is_empty() && clips(&h, "synth2").is_empty());
    h.input_mut().events.push(Event::Paste(text));
    h.run_steps(2);
    let (one, two) = (clips(&h, "synth1"), clips(&h, "synth2"));
    assert_eq!((one.len(), two.len()), (1, 1));
    assert_eq!((one[0].start, two[0].start, one[0].name.as_deref()), (0.0, 48.0, Some("Riff")));
    shot(&mut h, "clips");
}

/// Ctrl+D puts the notes that are chosen again, right after them.
#[test]
fn notes_are_duplicated() {
    let mut p = Project::default();
    p.apply(&p.ops_to_add("synth")).unwrap();
    let ops: Vec<Op> = serde_json::from_value(json!([
        {"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 32, "notes": [{"step": 0, "pitch": 48}, {"step": 2, "pitch": 52, "len": 1.5}, {"step": 20, "pitch": 50}]},
        {"op": "clip", "id": "synth1", "clip": 1, "len": 16}
    ])).unwrap();
    p.apply(&ops).unwrap();
    let mut h = open(p);
    let at = rect(&h, "synth1 clip 1").center();
    double_click(&mut h, at);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    for _ in 0..4 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::D);
        h.run_steps(2);
    }
    let c = clip(&h, "synth1", 1);
    let Content::Notes(notes) = &c.content else { panic!() };
    let heard: Vec<_> = notes.iter().filter(|n| n.step < 16.0).map(|n| (n.step, n.pitch)).collect();
    assert_eq!(heard, [0.0, 4.0, 8.0, 12.0].iter().flat_map(|s| [(*s, 48), (s + 2.0, 52)]).collect::<Vec<_>>());
    assert_eq!(h.state().project().module("synth1").unwrap().clips.len(), 1, "the clip is not");
}

/// A cut that is between two that almost touch still can be dragged.
#[test]
fn cuts_that_almost_touch_are_dragged() {
    let mut p = Project::default();
    p.apply(&p.ops_to_add("slicer")).unwrap();
    let id = p.modules.iter().find(|m| m.kind == "slicer").unwrap().id.clone();
    p.apply(&[Op::Zones { id, zones: vec![Zone { take: "loop".into(), slices: vec![0.0, 0.5, 0.5002, 0.5004], ..Zone::default() }] }]).unwrap();
    let file = prodigee_core::file::save(&p, &[("loop".to_string(), std::sync::Arc::new(hits()))].into()).unwrap();
    let mut h = open(Project::default());
    h.state_mut().bring_file(&file).unwrap();
    h.run_steps(3);
    let cuts = |h: &Harness<App>| h.state().project().modules.iter().find(|m| m.kind == "slicer").unwrap().zones[0].slices.clone();
    let at = rect(&h, "slicer1 cut 2").center();
    drag(&mut h, at, at + vec2(-60.0, 0.0));
    let cuts = cuts(&h);
    assert!(cuts.len() == 4 && cuts.is_sorted(), "{cuts:?}");
}

#[test]
fn the_engine_is_reset_in_its_place() {
    let mut h = open(demo::project());
    let song = h.state().project().clone();
    let play = |h: &mut Harness<App>| {
        click_label(h, "Play");
        let from = Instant::now();
        while h.state().step() < 2.0 {
            assert!(from.elapsed() < Duration::from_secs(20), "it does not play");
            std::thread::sleep(Duration::from_millis(5));
            h.step();
        }
    };
    play(&mut h);
    shot(&mut h, "reset");
    click_label(&mut h, "Reset");
    h.run_steps(2);
    let at = h.state().step();
    assert!(!h.state().playing() && at >= 2.0, "{at}");
    assert!(*h.state().project() == song);
    // the new one works, and the key does the same
    click_label(&mut h, "Play");
    let from = Instant::now();
    while h.state().step() < at + 1.0 {
        assert!(from.elapsed() < Duration::from_secs(20), "the new one does not play");
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::R);
    h.run_steps(2);
    assert!(!h.state().playing() && h.state().step() > at);
}

/// Another program, by its standard input and output, in the window that is open.
#[cfg(unix)]
#[test]
fn other_programs_work_in_the_window() {
    use std::io::{BufRead, BufReader, Write};
    let folder = std::env::temp_dir().join(format!("prodigee-door-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_prodigee")).arg("--mcp").env("XDG_RUNTIME_DIR", &folder).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let output = BufReader::new(child.stdout.take().unwrap());
    let (sender, answers) = std::sync::mpsc::channel();
    std::thread::spawn(move || output.lines().map_while(Result::ok).for_each(|l| drop(sender.send(serde_json::from_str::<Value>(&l).unwrap()))));
    let mut h = open(demo::project());
    let mut ask = |h: &mut Harness<App>, name: &str, arguments: Value| {
        writeln!(input, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": arguments}})).unwrap();
        let from = Instant::now();
        loop {
            if let Ok(a) = answers.try_recv() {
                return (a["result"]["content"][0]["text"].as_str().unwrap().to_string(), a["result"]["isError"] == false);
            }
            assert!(from.elapsed() < Duration::from_secs(20), "{name} is not answered");
            std::thread::sleep(Duration::from_millis(2));
            h.step();
        }
    };
    // nobody is let in until the person wants
    let (said, good) = ask(&mut h, "get_rack", json!({}));
    assert!(!good && said.contains("Let other programs work here"), "{said}");
    let door = folder.join("prodigee/window");
    let ctx = h.ctx.clone();
    h.state_mut().let_in_by(&ctx, &door);
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(folder.join("prodigee")).unwrap().permissions().mode() & 0o777, 0o700);
    }
    assert!(ask(&mut h, "get_rack", json!({})).0.contains("bass"));
    let before = h.state().project().clone();
    let (said, good) = ask(&mut h, "edit_rack", json!({"summary": "Quick and dirty", "ops": [{"op": "tempo", "bpm": 171}]}));
    assert!(good && h.state().project().tempo == 171.0, "{said}");
    h.run_steps(2);
    assert!(h.query_by_label_contains("Quick and dirty").is_some(), "it is told");
    assert!(ask(&mut h, "play", json!({"from_bar": 3})).1 && h.state().playing());
    assert!(ask(&mut h, "stop", json!({})).1 && !h.state().playing());
    assert!(ask(&mut h, "open", json!({})).0.contains("not saved"));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert!(*h.state().project() == before);
    // another window does not take its place, and it is closed with the first
    let mut other = open(demo::project());
    other.state_mut().let_in_by(&ctx, &door);
    drop(other);
    assert!(ask(&mut h, "get_rack", json!({})).1);
    drop(h);
    assert!(!door.exists());
    drop(ask);
    drop(input);
    assert!(child.wait().unwrap().success());
    std::fs::remove_dir_all(folder).unwrap();
}

/// A voice that sings these: when it starts and ends, and which key.
fn sings(notes: &[(f32, f32, f32)], long: f32) -> Take {
    let mut phase = 0f32;
    let x: Vec<f32> = (0..(long * 48000.0) as usize).map(|i| {
        let t = i as f32 / 48000.0;
        let Some((from, to, key)) = notes.iter().find(|n| n.0 <= t && t < n.1) else { return 0.0 };
        phase = (phase + 440.0 * ((key + 0.3 * (t * 34.0).sin() - 69.0) / 12.0).exp2() / 48000.0).fract();
        let level = ((t - from) / 0.02).min((to - t) / 0.03).clamp(0.0, 1.0) * 0.2;
        (1..12).map(|h| (phase * h as f32 * std::f32::consts::TAU).sin() / h as f32).sum::<f32>() * level
    }).collect();
    Take::new(48000.0, x.clone(), x)
}

#[test]
fn a_voice_is_corrected_note_by_note() {
    // 120 bpm: a beat is half a second
    let mut p = Project::default();
    p.apply(&p.ops_to_add("audio")).unwrap();
    p.apply(&[Op::Tempo { bpm: 120.0 }]).unwrap();
    let mut h = sized(p, 1100.0);
    h.state_mut().import_take(sings(&[(0.0, 0.45, 57.0), (0.55, 0.95, 59.3), (1.0, 1.45, 60.0), (1.53, 1.95, 64.0)], 2.0), "lead", None, 0.0);
    h.run_steps(2);
    let sound = |h: &Harness<App>| {
        let project = h.state().project();
        let clip = &project.modules.iter().find(|m| m.kind == "audio").unwrap().clips[0];
        let Content::Audio(s) = &clip.content else { panic!("it is a sound") };
        s.clone()
    };
    // it is made in another thread
    let wait = |h: &mut Harness<App>, old: &prodigee_core::project::Sound| {
        let from = Instant::now();
        while sound(h) == *old {
            assert!(from.elapsed() < Duration::from_secs(20), "it does not end");
            std::thread::sleep(Duration::from_millis(5));
            h.step();
        }
        h.run_steps(2);
    };
    let first = sound(&h);
    let at = rect(&h, "audio1 clip 1").center();
    double_click(&mut h, at);
    let from = Instant::now();
    while h.query_by_label("audio1 sung 1").is_none() {
        assert!(from.elapsed() < Duration::from_secs(20), "nothing is heard");
        std::thread::sleep(Duration::from_millis(5));
        h.step();
    }
    assert!(h.query_by_label("audio1 sung 4").is_some() && h.query_by_label("audio1 sung 5").is_none());
    shot(&mut h, "tune_before");

    // up to the next note
    let r = rect(&h, "audio1 sung 2");
    let (a, b) = (rect(&h, "audio1 sung 1").center().y, rect(&h, "audio1 sung 4").center().y);
    let semitone = (a - b) / 7.0;
    drag(&mut h, r.center(), r.center() - vec2(0.0, semitone * 1.8));
    wait(&mut h, &first);
    let up = sound(&h);
    let pieces = up.shape.as_ref().unwrap().pieces.clone();
    assert!(pieces.len() == 4 && (pieces[1].pitch - 1.7).abs() < 0.1 && pieces[0].pitch == 0.0, "{pieces:?}");
    assert!(up.take != first.take && up.shape.as_ref().unwrap().take == first.take);

    // the last one to the grid: it was a little late
    let last = rect(&h, "audio1 sung 4").center();
    click(&mut h, last);
    click_label(&mut h, "1/8");
    click_label(&mut h, "To the grid");
    wait(&mut h, &up);
    let moved = sound(&h);
    let start = moved.shape.as_ref().unwrap().pieces[3].start;
    assert!((start - 1.5).abs() < 0.002, "{start}");
    shot(&mut h, "tune_after");

    // all of them to a scale, which has no B flat
    let empty = rect(&h, "audio1 melody").left_bottom() + vec2(20.0, -6.0);
    click(&mut h, empty);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    click_label(&mut h, "In tune");
    h.run_steps(5);
    h.key_press(Key::Delete);
    h.run_steps(2);
    let from = Instant::now();
    while sound(&h).take != first.take {
        assert!(from.elapsed() < Duration::from_secs(20), "it does not go back");
        h.step();
    }
    assert!(!sound(&h).shape.unwrap().changed());

    let before = h.state().project().modules.len();
    click_label(&mut h, "To an instrument");
    let project = h.state().project();
    assert!(project.modules.len() > before);
    let new = project.modules.iter().find(|m| m.kind == "twin").unwrap();
    let Content::Notes(notes) = &new.clips[0].content else { panic!("they are notes") };
    assert_eq!(notes.iter().map(|n| (n.pitch, n.step.round())).collect::<Vec<_>>(), [(57, 0.0), (59, 4.0), (60, 8.0), (64, 12.0)]);
    h.key_press(Key::Escape);
    h.run_steps(2);
    for _ in 0..12 {
        h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
        h.run_steps(2);
    }
    assert!(h.state().project().modules.iter().all(|m| m.clips.is_empty()));
}

#[test]
fn the_microphones_of_an_amplifier_are_dragged() {
    let mut p = Project::default();
    p.apply(&[Op::Add { id: "a".into(), kind: "amp".into(), params: Default::default() }, Op::set("a", "second", 0.45), Op::set("a", "cab", 8.0), Op::set("a", "amp", 8.0)]).unwrap();
    let mut h = sized(p, 900.0);
    h.run_steps(2);
    let get = |h: &Harness<App>, key: &str| h.state().project().module("a").unwrap().get(h.state().project().module("a").unwrap().spec().param(key).unwrap());
    let at = rect(&h, "a microphone 1").center();
    drag(&mut h, at, at + vec2(60.0, -30.0));
    assert!(get(&h, "far") > 0.2 && get(&h, "place") > 0.6, "{} {}", get(&h, "far"), get(&h, "place"));
    assert_eq!(get(&h, "far2"), 0.35);
    // below the middle, down is to the edge
    let at = rect(&h, "a microphone 2").center();
    drag(&mut h, at, at + vec2(0.0, -20.0));
    assert!(get(&h, "place2") < 0.7);
    shot(&mut h, "amplifier");
}

/// Notes as those of a piano, some at once.
fn plays(notes: &[(f32, f32, f32)], long: f32) -> Take {
    let mut x = vec![0f32; (long * 48000.0) as usize];
    for (from, to, key) in notes {
        let f = 440.0 * ((key - 69.0) / 12.0).exp2();
        for (i, x) in x.iter_mut().enumerate().skip((from * 48000.0) as usize).take(((to - from + 0.1) * 48000.0) as usize) {
            let t = i as f32 / 48000.0 - from;
            let level = (t / 0.004).min(1.0) * (-t * 1.2).exp() * (1.0 - ((t - (to - from)) / 0.1).clamp(0.0, 1.0));
            *x += 0.12 * level * (1..=10).map(|h| (std::f32::consts::TAU * f * h as f32 * t + h as f32 * 0.7).sin() * (-t * h as f32 * 0.5).exp() / (h as f32).powf(1.2)).sum::<f32>();
        }
    }
    Take::new(48000.0, x.clone(), x)
}

#[test]
fn one_note_of_a_chord_is_moved() {
    let mut p = Project::default();
    p.apply(&p.ops_to_add("audio")).unwrap();
    p.apply(&[Op::Tempo { bpm: 120.0 }]).unwrap();
    let mut h = sized(p, 1100.0);
    let notes = [(0.0, 0.95, 48.0), (0.0, 0.95, 60.0), (0.0, 0.95, 64.0), (0.0, 0.95, 67.0), (1.0, 1.95, 45.0), (1.0, 1.95, 60.0), (1.0, 1.95, 64.0), (1.0, 1.95, 69.0)];
    h.state_mut().import_take(plays(&notes, 2.1), "keys", None, 0.0);
    h.run_steps(2);
    let sound = |h: &Harness<App>| {
        let clip = &h.state().project().modules.iter().find(|m| m.kind == "audio").unwrap().clips[0];
        let Content::Audio(s) = &clip.content else { panic!("it is a sound") };
        s.clone()
    };
    let until = |h: &mut Harness<App>, what: &dyn Fn(&Harness<App>) -> bool| {
        let from = Instant::now();
        while !what(h) {
            assert!(from.elapsed() < Duration::from_secs(30), "it does not end");
            std::thread::sleep(Duration::from_millis(5));
            h.step();
        }
        h.run_steps(2);
    };
    let first = sound(&h);
    let at = rect(&h, "audio1 clip 1").center();
    double_click(&mut h, at);
    until(&mut h, &|h| h.query_by_label("audio1 sung 8").is_some());
    assert!(h.query_by_label("audio1 sung 9").is_none());
    // the major third, a semitone down
    let (low, third) = (rect(&h, "audio1 sung 1").center(), rect(&h, "audio1 sung 3").center());
    let semitone = (low.y - third.y) / 16.0;
    drag(&mut h, third, third + vec2(0.0, semitone));
    until(&mut h, &|h| sound(h).take != first.take);
    let shape = sound(&h).shape.unwrap();
    assert!(shape.several && shape.pieces.len() == 8);
    assert!(shape.pieces.iter().enumerate().all(|(i, p)| if i == 2 { (p.pitch + 1.0).abs() < 0.15 } else { p.pitch == 0.0 }), "{:?}", shape.pieces);
    shot(&mut h, "tune_chord");
    // the scale is found
    click_label(&mut h, "Which?");
    shot(&mut h, "tune_which");
}

/// Somebody who does not look at what they touch. With PRODIGEE_CHANCE=n it goes
/// on for n times longer, and PRODIGEE_SEED starts it from another place.
#[test]
fn whatever_is_touched_the_panel_goes_on() {
    let number = |name: &str| std::env::var(name).ok().and_then(|x| x.parse::<u64>().ok());
    let times = 250 * number("PRODIGEE_CHANCE").unwrap_or(1);
    let mut songs = vec![demo::project()];
    let mut big = demo::project();
    for (i, kind) in ["equalizer", "comp", "multiband", "sampler", "slicer", "elastic", "pads", "curve", "operators", "lanes", "arp", "chords", "beat", "prism", "filter"].into_iter().enumerate() {
        big.apply(&[Op::Add { id: format!("m{i}"), kind: kind.into(), params: Default::default() }]).unwrap();
    }
    songs.push(big);
    for (n, song) in songs.into_iter().enumerate() {
        let mut state = number("PRODIGEE_SEED").unwrap_or(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ n as u64;
        let mut dice = move |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 16) as usize % n.max(1)
        };
        let tall = [1100.0, 3600.0][n];
        let mut h = sized(song, tall);
        if n == 1 {
            for i in [3, 4, 5, 6, 7] {
                h.state_mut().load_samples(&format!("m{i}"), vec![("tone".into(), wave(300.0, 0.4, 1.0)), ("loop".into(), hits())], 0);
            }
            h.run_steps(2);
        }
        // with something sung, open to move its notes
        h.state_mut().import_take(sings(&[(0.0, 0.45, 57.0), (0.55, 0.95, 59.3), (1.0, 1.45, 60.0), (1.5, 1.95, 64.0)], 2.0), "lead", None, 0.0);
        h.run_steps(2);
        if number("PRODIGEE_SEED").unwrap_or(0) % 2 == 1 {
            let at = rect(&h, "voice clip 1").left_center() + vec2(30.0, 0.0);
            double_click(&mut h, at);
            std::thread::sleep(Duration::from_millis(300));
            h.run_steps(2);
        }
        let mut done: Vec<String> = Vec::new();
        let (mut was, mut changes) = (h.state().project().clone(), 0);
        let all = [Key::Delete, Key::Space, Key::Escape, Key::Enter, Key::Tab, Key::A, Key::C, Key::D, Key::V, Key::X, Key::Z, Key::Y, Key::S, Key::F4, Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown, Key::Num1, Key::Home, Key::Q, Key::W];
        for step in 0..times {
            // where something can be touched, or anywhere
            let places: Vec<(String, Rect)> = h.query_all(egui_kittest::kittest::By::new().predicate(|n| n.raw_bounds().is_some())).map(|n| (egui_kittest::kittest::NodeT::accesskit_node(&n).label().unwrap_or_default().to_string(), n.rect())).filter(|(name, r)| !name.is_empty() && !name.starts_with("piano ") && r.is_finite() && r.area() < 400_000.0 && h.ctx.content_rect().intersects(*r)).collect();
            let place = |dice: &mut dyn FnMut(usize) -> usize| {
                let any = Rect::from_min_size(pos2(0.0, 0.0), vec2(1440.0, tall));
                let (name, r) = if places.is_empty() || dice(12) == 0 { ("nothing".to_string(), any) } else { places[dice(places.len())].clone() };
                (name, r.min + vec2(r.width() * dice(100) as f32 / 99.0, r.height() * dice(100) as f32 / 99.0))
            };
            let (name, at) = place(&mut dice);
            let what = dice(12);
            let to = if dice(2) == 0 { place(&mut dice).1 } else { at + vec2(dice(121) as f32 - 60.0, dice(121) as f32 - 60.0) };
            let held = [Modifiers::NONE, Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND, Modifiers::ALT][dice(5)];
            let key = all[dice(all.len())];
            done.push(format!("{step}: {what} on {name:?} {at} to {to}, {held:?} {key:?}"));
            let last = done[done.len().saturating_sub(12)..].join("\n");
            let go = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                match what {
                    0..=2 => click(&mut h, at),
                    3 => double_click(&mut h, at),
                    4 => right_click(&mut h, at),
                    5 | 6 => drag(&mut h, at, to),
                    7 => {
                        h.event(Event::ModifiersChanged(held));
                        drag(&mut h, at, to);
                        h.event(Event::ModifiersChanged(Modifiers::NONE));
                    }
                    8 => {
                        h.hover_at(at);
                        h.event(Event::MouseWheel { unit: eframe::egui::MouseWheelUnit::Point, source: eframe::egui::MouseWheelSource::Unknown, delta: vec2(dice(81) as f32 - 40.0, dice(161) as f32 - 80.0), phase: eframe::egui::TouchPhase::Move, modifiers: held });
                        h.run_steps(2);
                    }
                    9 => {
                        h.event(Event::Text(["7", "-", "x", "1e9", ".", "\u{f1}"][dice(6)].into()));
                        h.run_steps(2);
                    }
                    _ => {
                        h.key_press_modifiers(held, key);
                        h.run_steps(2);
                    }
                }
            }));
            assert!(go.is_ok(), "song {n}, after:\n{last}");
            if was != *h.state().project() {
                (was, changes) = (h.state().project().clone(), changes + 1);
            }
            if step % 25 == 0 {
                // it always opens in the song, and not in the block that was seen
                let mut project = h.state().project().clone();
                project.apply(&[Op::Look { block: None }]).unwrap();
                let again = Project::from_json(&project.to_json()).unwrap_or_else(|e| panic!("song {n}: it could not be opened again: {e}, after:\n{last}"));
                assert!(again == project, "song {n}: it is another one when it is opened again, after:\n{last}");
            }
        }
        shot(&mut h, &format!("touched_{n}"));
        // or it would prove nothing
        assert!(changes > times / 60, "song {n}: it changed only {changes} times of {times}");
        println!("song {n}: {changes} changes in {times}");
    }
}

/// From the menus: a new instrument, another sound for one that there is, and a
/// kit whose pieces have their names in the tracks.
#[test]
fn recorded_instruments_from_the_panel() {
    let mut project = Project::default();
    project.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "add", "kind": "sampler", "id": "x"}, {"op": "clip", "id": "x", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": 36, "len": 1, "vel": 0.8}]}])).unwrap()).unwrap();
    let mut h = open(project);
    let wait = |h: &mut Harness<App>, ready: &dyn Fn(&Project) -> bool| {
        let limit = Instant::now() + Duration::from_secs(20);
        while !ready(h.state().project()) {
            assert!(Instant::now() < limit, "it never came");
            std::thread::sleep(Duration::from_millis(10));
            h.step();
        }
        h.run_steps(3);
    };
    for (id, group, title, sound) in [(None, "Keys", "Concert Grand", "grand"), (Some("x"), "Drums", "Rock Kit", "rock")] {
        if let Some(id) = id {
            click_label(&mut h, &format!("{id} sample"));
        } else {
            h.get_by_label("Add").click();
            h.run_steps(3);
        }
        h.get_by_label_contains("Recorded instruments").click();
        h.run_steps(3);
        // a button of the bar has the same name, and so do some instruments
        h.query_all_by_label_contains(group).filter(|n| n.rect().top() > 35.0).last().unwrap().click();
        h.run_steps(3);
        shot(&mut h, &format!("library_{sound}"));
        h.get_by_label(title).click();
        h.run_steps(2);
        wait(&mut h, &|p| p.modules.iter().any(|m| prodigee_core::library::of(m).is_some_and(|s| s.key == sound)));
    }
    let p = h.state().project();
    assert!(p.module("grand1").is_some_and(|m| m.title() == "Concert Grand") && p.module("grand1_ch").is_some());
    assert!(prodigee_core::library::of(p.module("x").unwrap()).unwrap().kit);
    h.run_steps(3);
    shot(&mut h, "library");
}

/// The words of a singer are written in a line over its notes.
#[test]
fn words_are_written_over_the_notes() {
    let mut project = Project::default();
    let notes: Vec<_> = [62, 64, 65, 67, 65, 64].iter().enumerate().map(|(i, p)| json!({"step": i * 4, "pitch": p, "len": 4, "vel": 0.8})).collect();
    project.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "add", "kind": "singer", "id": "s"}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 32, "notes": notes}])).unwrap()).unwrap();
    let mut h = open(project);
    h.run_steps(3);
    let at = h.get_by_label("s clip 1").rect().center();
    double_click(&mut h, at);
    h.run_steps(3);
    h.get_by_label("s words").focus();
    h.run_steps(2);
    h.get_by_label("s words").type_text("corazón de miel -");
    h.run_steps(2);
    assert!(h.query_by_label_contains("without a").is_none());
    // one more would not be sung, and it is told
    h.get_by_label("s words").type_text(" sol");
    h.run_steps(2);
    assert!(h.query_by_label("1 syllable without a note").is_some());
    for _ in 0..4 {
        h.key_press(Key::Backspace);
    }
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let said = |h: &Harness<App>| match &h.state().project().module("s").unwrap().clips[0].content { Content::Notes(n) => prodigee_core::project::said(n), _ => unreachable!() };
    assert_eq!(said(&h), "co- ra- zón de miel -");
    shot(&mut h, "words");
}

/// Who sings is chosen by its card, and only the knobs that do something are seen.
#[test]
fn a_singer_is_chosen_by_its_card() {
    let mut project = Project::default();
    let notes: Vec<_> = (0..4).map(|i| json!({"step": i * 4, "pitch": 62 + i, "len": 4, "vel": 0.8})).collect();
    project.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "add", "kind": "singer", "id": "s"}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 32, "notes": notes}, {"op": "sing", "id": "s", "clip": 1, "text": "la noche va"}])).unwrap()).unwrap();
    let mut h = open(project);
    h.run_steps(3);
    let get = |h: &Harness<App>, key: &str| h.state().project().module("s").unwrap().params.get(key).copied().unwrap_or(0.0);
    shot(&mut h, "singer_studio");
    assert!(h.query_by_label("s turn").is_some() && h.query_by_label("s force").is_some() && h.query_by_label("s rough").is_none());
    h.get_by_label("s June").click();
    h.run_steps(3);
    assert_eq!(prodigee_core::voice::NAMES[get(&h, "voice") as usize], "June");
    // a man sings it an octave lower, and a woman where it was
    for (name, oct) in [("s Reed", -1.0), ("s Hugo", -1.0), ("s Skye", 0.0)] {
        h.get_by_label(name).click();
        h.run_steps(3);
        assert_eq!(get(&h, "oct"), oct, "{name}");
    }
    // one's own is sung as it is played
    h.get_by_label("s Mine").click();
    h.run_steps(3);
    shot(&mut h, "singer_live");
    assert!(h.query_by_label("s turn").is_none() && h.query_by_label("s rough").is_some());
}

/// All that can be added is in view in a screen of a common size.
#[test]
fn the_menu_to_add_fits() {
    let mut h = open(Project::default());
    h.set_size(vec2(1440.0, 900.0));
    h.run_steps(3);
    h.get_by_label("Add").click();
    h.run_steps(4);
    shot(&mut h, "addmenu");
    for name in ["Analog Synth", "Singer", "MIDI Out", "Arpeggiator", "Step Sequencer", "Mix Channel", "Stereo"] {
        let r = h.query_all_by_label(name).last().unwrap().rect();
        assert!(r.top() > 0.0 && r.bottom() < 900.0 && r.right() < 1440.0, "{name}: {r:?}");
    }
}

/// Somebody reads the sentences of the window, and gets a Singer with that voice.
#[test]
fn a_voice_is_made_in_its_window() {
    use prodigee_core::{lyrics, own};
    let folder = std::env::temp_dir().join(format!("prodigee-studio-{}", std::process::id()));
    // SAFETY: nothing else in these tests writes the environment, and it is only read by this language
    unsafe { std::env::set_var("PRODIGEE_VOICES", &folder) };
    let mut h = open(Project::default());
    h.get_by_label("Audio").click();
    h.run_steps(3);
    shot(&mut h, "audiomenu");
    h.get_by_label("Your own voice…").click();
    h.run_steps(3);
    shot(&mut h, "studio");
    // one of the voices reads for us
    let read = |line: &str| -> Vec<f32> {
        let words = lyrics::syllables(line, lyrics::Tongue::Spanish).len();
        let notes: Vec<_> = (0..words).map(|i| json!({"step": 4.0 + i as f32 * 1.6, "pitch": 48 + i * 5 % 4, "len": 1.6, "vel": 0.8})).collect();
        let mut p = Project::default();
        p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "add", "kind": "singer", "id": "s"}, {"op": "set", "id": "s", "params": {"voice": "Bruno", "engine": "live", "vibrato": 0}}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 64, "notes": notes}, {"op": "sing", "id": "s", "clip": 1, "text": line}])).unwrap()).unwrap();
        prodigee_core::analysis::render(&p, &Default::default(), 48000.0, 0.0, words as f32 * 1.6 + 8.0, 0.0, &["s"]).tracks["s"][0].iter().map(|x| *x as f32).collect()
    };
    let lines = own::lines(lyrics::Tongue::Spanish);
    let wait = |h: &mut Harness<App>, what: &str| {
        let limit = Instant::now() + Duration::from_secs(60);
        while h.query_by_label_contains(what).is_none() {
            assert!(Instant::now() < limit, "never: {what}");
            std::thread::sleep(Duration::from_millis(20));
            h.step();
        }
    };
    // the first one is read badly
    h.state_mut().studio.take(read(lines[5]), 48000.0);
    wait(&mut h, "It does not sound like that sentence");
    shot(&mut h, "studio_wrong");
    for line in &lines[..own::FEW] {
        h.state_mut().studio.take(read(line), 48000.0);
        h.step();
    }
    wait(&mut h, "12 read: enough");
    h.get_by_label("Make the voice").click();
    h.run_steps(3);
    shot(&mut h, "studio_makes");
    wait(&mut h, "Add a Singer with it");
    h.run_steps(2);
    shot(&mut h, "studio_done");
    h.get_by_label("Add a Singer with it").click();
    h.run_steps(3);
    assert!(h.state().project().modules.iter().any(|m| m.kind == "singer" && m.params.get("voice") == Some(&4.0)));
    assert!(folder.join("mine_es/01.wav").exists() && folder.join("mine_es.voice").exists());
    h.get_by_label("Erase…").click();
    h.run_steps(2);
    h.get_by_label("Yes, erase what I read and the voice").click();
    h.run_steps(2);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir(folder).unwrap();
}

/// Choosing a track brings its module, and a module chooses its track.
#[test]
fn the_rack_goes_with_the_tracks() {
    let mut h = sized(demo::project(), 700.0);
    let seen = |h: &Harness<App>, what: &str| h.query_by_label(what).is_some_and(|n| n.rect().top() > 40.0 && n.rect().bottom() < 390.0);
    assert!(!seen(&h, "pad cutoff"), "it is below");
    let at = rect(&h, "track pad").left_center() + vec2(30.0, 0.0);
    click(&mut h, at);
    h.run_steps(60);
    assert!(seen(&h, "pad cutoff"));
    // it does not move by itself after that
    h.get_by_label("Fold pad").click();
    h.run_steps(5);
    assert!(h.query_by_label("pad cutoff").is_none() && h.query_by_label("Unfold pad").is_some());
}

/// One click chooses a track in the three places, and two go to the other place.
#[test]
fn the_rack_the_mixer_and_the_tracks_go_together() {
    let mut h = sized(band(), 900.0);
    let before = h.state().project().clone();
    let mixer = |h: &Harness<App>| h.query_by_label("out strip").is_some();
    // the button to go is in the chosen track, so it says which one it is
    let chosen = |h: &Harness<App>, id: &str| h.query_by_label(&format!("track {id}: see in the {}", if mixer(h) { "rack" } else { "mixer" })).is_some();
    let seen = |h: &Harness<App>, what: &str| h.query_by_label(what).is_some_and(|n| n.rect().top() > 40.0 && n.rect().bottom() < 560.0 && n.rect().left() >= 0.0 && n.rect().right() < 1440.0);
    let twice = |h: &mut Harness<App>, what: &str| {
        let r = rect(h, what);
        double_click(h, r.left_center() + vec2(r.width().min(80.0) / 2.0, 0.0));
        h.hover_at(pos2(720.0, 5.0));
        h.run_steps(60);
    };
    // from a track to its strip, and from there to its instrument
    twice(&mut h, "track bass");
    assert!(mixer(&h) && seen(&h, "bass_ch strip"));
    assert!(chosen(&h, "bass") && h.query_by_label("See in the rack bass_ch").is_some());
    let at = rect(&h, "drums_ch strip").center();
    click(&mut h, at);
    h.hover_at(pos2(720.0, 5.0));
    h.run_steps(30);
    assert!(mixer(&h) && chosen(&h, "drums") && !chosen(&h, "bass"), "a click only chooses");
    twice(&mut h, "bass_ch strip");
    assert!(!mixer(&h) && seen(&h, "bass name") && chosen(&h, "bass"));
    // the button does what the double click does, and back
    h.get_by_label("track bass: see in the mixer").click();
    h.run_steps(60);
    assert!(mixer(&h) && seen(&h, "bass_ch strip"));
    // the tracks come back from a strip, although they were put away
    h.key_press(Key::F7);
    h.run_steps(5);
    assert!(h.query_by_label("track bass").is_none());
    let at = rect(&h, "bass_ch strip").center();
    right_click(&mut h, at);
    h.get_by_label("See its track").click();
    h.run_steps(20);
    assert!(h.query_by_label("track bass").is_some() && chosen(&h, "bass"));
    // nothing of this changes the song
    assert!(*h.state().project() == before);
}

/// An effect is of its track: a click on it chooses the track, and the rack stays.
#[test]
fn an_effect_chooses_its_track() {
    let mut h = sized(band(), 3000.0);
    let project = h.state().project().clone();
    let tracks: Vec<String> = project.modules.iter().filter(|m| m.spec().track != prodigee_core::catalog::Track::None).map(|m| m.id.clone()).collect();
    let mut tried = 0;
    for m in project.modules.iter().filter(|m| !tracks.contains(&m.id)) {
        let Some(track) = project.track_of(&m.id, None) else { continue };
        let Some(was) = h.query_by_label(&format!("{} name", m.id)).map(|n| n.rect()).filter(|r| r.top() > 60.0 && r.bottom() < 2500.0) else { continue };
        click(&mut h, was.center());
        h.run_steps(20);
        assert!(h.query_by_label(&format!("track {}: see in the mixer", track.id)).is_some(), "{} is of {}", m.id, track.id);
        assert_eq!(rect(&h, &format!("{} name", m.id)), was, "the rack stays");
        tried += 1;
    }
    assert!(tried > 2, "{tried}");
}

#[test]
fn what_is_added_is_looked_for() {
    let mut h = open(Project::default());
    h.key_press(Key::A);
    h.run_steps(4);
    h.get_by_label("Look for something to add").type_text("electric gui");
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(h.state().project().modules.iter().any(|m| m.kind == "guitar"), "the first one that is found");
    assert!(h.query_by_label("Look for something to add").is_none(), "it closes");
    // the next one of its sounds, and back
    let before = h.state().project().module("guitar1").unwrap().preset();
    h.get_by_label("guitar1 next preset").click();
    h.run_steps(3);
    let next = h.state().project().module("guitar1").unwrap().preset();
    assert!(next.is_some() && next != before);
}

#[test]
fn an_empty_song_says_how_to_start() {
    let mut h = open(Project::default());
    h.get_by_label("A new sound").click();
    h.run_steps(4);
    assert!(h.state().project().modules.iter().any(|m| m.kind == "prism"));
    assert!(h.query_by_label("A new sound").is_none(), "there is a rack now");
}

/// Nothing goes out of the bar in the smallest window.
#[test]
fn the_bar_fits() {
    for wide in [900.0, 980.0, 1100.0, 1250.0, 1390.0, 1440.0, 2200.0] {
        let mut h = open(demo::project());
        h.set_size(vec2(wide, 600.0));
        h.run_steps(4);
        let mut all: Vec<(&str, Rect)> = ["File", "Add", "Audio", "View", "Rack", "Mixer", "EQs", "Room", "To start", "Play", "Record", "Loop", "Click", "Count-in", "Write", "Undo", "Redo", "Reset", "Cables", "Sequencer", "Keys"].iter().filter(|n| wide > 960.0 || !["Count-in", "Undo", "Redo"].contains(*n)).map(|n| (*n, rect(&h, n))).collect();
        all.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        for pair in all.windows(2) {
            assert!(pair[0].1.right() <= pair[1].1.left() + 0.5, "{wide}: {} is over {}", pair[0].0, pair[1].0);
        }
        assert!(all.iter().all(|(_, r)| r.left() >= 0.0 && r.right() <= wide), "{wide}");
    }
}

fn wheel(h: &mut Harness<App>, at: Pos2, delta: eframe::egui::Vec2) {
    h.hover_at(at);
    h.event(Event::MouseWheel { unit: eframe::egui::MouseWheelUnit::Point, source: eframe::egui::MouseWheelSource::Unknown, delta, phase: eframe::egui::TouchPhase::Move, modifiers: Modifiers::NONE });
    h.run_steps(30);
}

/// All the strips can be reached with a wheel that only goes up and down.
#[test]
fn the_desk_goes_to_the_right() {
    let mut h = crowd();
    h.key_press(Key::F5);
    h.run_steps(4);
    let left = |h: &Harness<App>| rect(h, "drums_ch strip").left();
    let start = left(&h);
    let fader = rect(&h, "bass_ch level").center();
    wheel(&mut h, fader, vec2(0.0, -300.0));
    assert!((left(&h) - start + 300.0).abs() < 2.0, "{start} {}", left(&h));
    // over the sections it goes through them, and with the other wheel along
    let above = rect(&h, "right_ch gain").center();
    wheel(&mut h, above, vec2(0.0, -100.0));
    assert!((left(&h) - start + 300.0).abs() < 2.0, "{start} {}", left(&h));
    assert!(rect(&h, "right_ch gain").center().y < above.y - 90.0);
    wheel(&mut h, fader, vec2(-9000.0, 0.0));
    let last = h.state().project().modules.iter().rfind(|m| m.kind == "channel").unwrap().id.clone();
    assert!(rect(&h, &format!("{last} strip")).right() <= rect(&h, "out strip").left(), "the last one is seen whole");
}

#[test]
fn the_tone_is_seen_and_changed_in_the_desk() {
    let mut h = open(demo::project());
    h.key_press(Key::F5);
    h.run_steps(4);
    h.get_by_label("bass_ch tone").click();
    h.run_steps(4);
    // the four bands are over the faders, without moving anything
    let (low, foot) = (rect(&h, "bass_ch lf_freq"), rect(&h, "bass_ch tone"));
    assert!(low.bottom() <= foot.top(), "{low} {foot}");
    let value = |h: &Harness<App>, key: &str| { let m = h.state().project().module("bass_ch").unwrap().clone(); m.get(m.spec().param(key).unwrap()) };
    let (at, before) = (rect(&h, "bass_ch hf").center(), value(&h, "hf"));
    drag(&mut h, at, at - vec2(0.0, 30.0));
    assert!(value(&h, "hf") > before + 2.0);
    let shape = value(&h, "hf_bell");
    h.get_by_label_contains("bass_ch hf_bell").click();
    h.run_steps(3);
    assert!(value(&h, "hf_bell") != shape);
}

#[test]
fn modules_are_dragged_to_their_place() {
    let mut h = open(demo::project());
    let order = |h: &Harness<App>| h.state().project().modules.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    let before = order(&h);
    let name = |h: &Harness<App>, n: usize| rect(h, &format!("{} name", before[n])).center();
    // by its name, under the next one
    let (from, next) = (name(&h, 0), name(&h, 1));
    drag(&mut h, from, next + vec2(0.0, 150.0));
    h.run_steps(3);
    let mut wanted = before.clone();
    wanted.swap(0, 1);
    assert_eq!(order(&h), wanted);
    // left where it was, nothing is done; nor with Esc
    let from = name(&h, 1);
    drag(&mut h, from, from + vec2(40.0, 6.0));
    assert_eq!(order(&h), wanted);
    // back up, by an empty part of its head
    let from = name(&h, 0) + vec2(420.0, 0.0);
    let to = name(&h, 1);
    drag(&mut h, from, to - vec2(0.0, 8.0));
    h.run_steps(3);
    assert_eq!(order(&h), before);
}

/// A track goes with all that is plugged after it, and the desk and the rack show it.
#[test]
fn tracks_are_dragged_with_their_chain() {
    let mut h = crowd();
    let order = |h: &Harness<App>| h.state().project().modules.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    let before = order(&h);
    let at = |ids: &[String], id: &str| ids.iter().position(|m| m == id).unwrap();
    let (from, to) = (rect(&h, "track drums"), rect(&h, "track left"));
    drag(&mut h, from.left_center() + vec2(60.0, 0.0), to.left_center() + vec2(60.0, 12.0));
    h.run_steps(3);
    let after = order(&h);
    assert!(at(&after, "drums") > at(&after, "bass_ch") && at(&after, "drums_ch") == at(&after, "drums") + at(&before, "drums_ch") - at(&before, "drums"), "{after:?}");
    assert!(after.len() == before.len() && after != before);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(order(&h), before, "in one step");
    // the desk goes to the strip of the track that is chosen
    h.key_press(Key::F5);
    h.run_steps(3);
    let last = rect(&h, "out strip").left();
    wheel(&mut h, pos2(400.0, 420.0), vec2(-9000.0, 0.0));
    assert!(rect(&h, "drums_ch strip").right() < 0.0);
    h.get_by_label("track drums").click();
    h.run_steps(60);
    let strip = rect(&h, "drums_ch strip");
    assert!(strip.left() >= 0.0 && strip.right() <= last);
}

#[test]
fn what_is_new_is_chosen_and_seen() {
    let mut h = sized(band(), 900.0);
    h.key_press(Key::A);
    h.run_steps(4);
    h.get_by_label("Look for something to add").type_text("electric gui");
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(60);
    let name = rect(&h, "guitar1 name");
    assert!(name.top() > 40.0 && name.bottom() < 560.0, "{name}");
    assert!(h.query_by_label("track guitar1").is_some());
}

#[test]
fn a_song_is_looked_at_and_known() {
    let mut p = Project::default();
    let ops = json!([
        {"op": "tempo", "bpm": 112},
        {"op": "add", "kind": "electric", "id": "keys"}, {"op": "add", "kind": "drums", "id": "kit"}, {"op": "add", "kind": "bassline", "id": "low"},
        {"op": "add", "kind": "progress", "id": "row", "params": {"key": "A", "scale": "minor", "c1": "I", "c2": "VI", "c3": "III", "c4": "VII"}},
        {"op": "add", "kind": "beat", "id": "hits"}, {"op": "add", "kind": "chords", "id": "scale"},
        {"op": "add", "kind": "daylight", "id": "tone"},
        {"op": "add", "kind": "channel", "id": "ch1"}, {"op": "add", "kind": "channel", "id": "ch2"}, {"op": "add", "kind": "channel", "id": "ch3"},
        {"op": "connect", "from": "row.notes", "to": "keys.notes"}, {"op": "connect", "from": "hits.notes", "to": "kit.notes"},
        {"op": "connect", "from": "scale.notes", "to": "low.notes"},
        {"op": "connect", "from": "keys.out", "to": "tone.in"}, {"op": "connect", "from": "tone.out", "to": "ch1.in"},
        {"op": "connect", "from": "kit.out", "to": "ch2.in"}, {"op": "connect", "from": "low.out", "to": "ch3.in"},
        {"op": "clip", "id": "low", "clip": 1, "start": 0, "len": 64, "cycle": 4, "notes": [{"step": 0, "pitch": 33, "len": 2}, {"step": 2, "pitch": 45, "len": 1}]},
        {"op": "move", "id": "tone", "index": 0}
    ]);
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    let mut h = open(p);
    h.get_by_label("+ a track").click();
    h.run_steps(2);
    h.get_by_label("kit").click();
    h.run_steps(3);
    h.get_by_label("+ a track").click();
    h.run_steps(2);
    h.get_by_label("low").click();
    h.run_steps(3);
    h.key_press(Key::Space);
    h.run_steps(150);
    shot(&mut h, "daylight");
    h.key_press(Key::Space);
    h.run_steps(2);
    h.get_by_label("tone hear the song").click();
    let limit = Instant::now() + Duration::from_secs(20);
    while h.query_by_label("The chords in a new track").is_none() {
        assert!(Instant::now() < limit, "it does not say what it is");
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    h.run_steps(3);
    shot(&mut h, "known");
    assert!(h.query_by_label("A minor").is_some() && h.query_by_label("112.0").is_some());
    // the scale in front of the bass was in C major
    h.get_by_label("Players in this key").click();
    h.run_steps(3);
    let scale = h.state().project().module("scale").unwrap().params.clone();
    assert_eq!((scale["key"], scale["scale"]), (9.0, 1.0));
    let before = h.state().project().modules.len();
    h.get_by_label("The chords in a new track").click();
    h.run_steps(3);
    let project = h.state().project();
    assert!(project.modules.len() > before);
    let written = project.modules.iter().find(|m| m.name.as_deref() == Some("Chords")).expect("a new track");
    let Content::Notes(notes) = &written.clips[0].content else { panic!() };
    assert!(notes.iter().filter(|n| n.step == 0.0).map(|n| n.pitch % 12).collect::<std::collections::BTreeSet<_>>().is_superset(&[9, 0, 4].into()), "{notes:?}");
}

/// Each send and each return says what is plugged in it, without going to the cables.
#[test]
fn the_sends_say_where_they_go() {
    use prodigee::desk::shared;
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(serde_json::json!([
        {"op": "add", "kind": "channel", "id": "voice_ch"},
        {"op": "add", "kind": "delay", "id": "far"}, {"op": "add", "kind": "reverb", "id": "hall"},
        {"op": "connect", "from": "out.send1", "to": "far.in"}, {"op": "connect", "from": "far.out", "to": "hall.in"}, {"op": "connect", "from": "hall.out", "to": "out.return1"},
        {"op": "add", "kind": "reverb", "id": "room"}, {"op": "connect", "from": "out.send2", "to": "room.in"},
        {"op": "track", "id": "room", "name": "Small room"}
    ])).unwrap()).unwrap();
    assert_eq!(shared(&p, 1), ("1 far +1".into(), "Send 1 > far > hall > return 1".into()));
    assert_eq!(shared(&p, 2), ("2 Small room".into(), "Send 2 > Small room. Nothing comes back in return 2".into()));
    assert_eq!(shared(&p, 3), ("3".into(), "Send 3 is free: nothing is plugged in it".into()));
    let mut h = sized(p, 900.0);
    h.key_press(Key::F5);
    h.run_steps(4);
    h.get_by_label("strips sends").click();
    h.run_steps(4);
    shot(&mut h, "desk_sends");
}

/// A demo has a name, as those that have a file.
#[test]
fn a_demo_has_its_name() {
    let mut h = sized(demo::project(), 900.0);
    assert_eq!(h.state().name(), None);
    h.state_mut().called = Some("Neon weather".into());
    assert_eq!(h.state().name().as_deref(), Some("Neon weather"));
}

/// From the mixer: a click under a send puts an effect in it, wet, with its return,
/// and the channel sends to it.
#[test]
fn a_send_is_filled_from_the_desk() {
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(serde_json::json!([{"op": "add", "kind": "synth", "id": "voice"}, {"op": "add", "kind": "channel", "id": "voice_ch"}, {"op": "connect", "from": "voice.out", "to": "voice_ch.in"}])).unwrap()).unwrap();
    let mut h = sized(p, 900.0);
    h.key_press(Key::F5);
    h.run_steps(4);
    h.get_by_label("strips sends").click();
    h.run_steps(4);
    for (n, title) in ["add Reverb", "add Echo"].into_iter().enumerate() {
        click_label(&mut h, "voice_ch effects of send 1");
        h.run_steps(3);
        if n == 1 {
            shot(&mut h, "desk_send_menu");
        }
        click_label(&mut h, title);
        h.run_steps(4);
    }
    let get = |h: &Harness<App>, id: &str, key: &str| { let m = h.state().project().module(id).unwrap(); m.get(m.spec().param(key).unwrap()) };
    assert_eq!((get(&h, "reverb1", "mix"), get(&h, "delay1", "mix"), get(&h, "voice_ch", "send1")), (1.0, 1.0, -12.0));
    assert_eq!(prodigee::desk::shared(h.state().project(), 1).1, "Send 1 > reverb1 > delay1 > return 1");
    // the menu stays open, to take away more than one
    click_label(&mut h, "out effects of send 1");
    h.run_steps(3);
    for (id, left) in [("reverb1", "Send 1 > delay1 > return 1"), ("delay1", "Send 1 is free: nothing is plugged in it")] {
        click_label(&mut h, &format!("take away {id}"));
        h.run_steps(3);
        assert_eq!(prodigee::desk::shared(h.state().project(), 1).1, left);
    }
}

/// From the View menu, and back; the desk and the cables have it too.
#[test]
fn a_theme_is_chosen() {
    let mut h = sized(demo::project(), 1000.0);
    click_label(&mut h, "View");
    h.run_steps(3);
    shot(&mut h, "theme_menu");
    click_label(&mut h, "Aphelion");
    h.run_steps(3);
    let fill = |h: &Harness<App>| h.ctx.global_style().visuals.panel_fill;
    let far = fill(&h);
    shot(&mut h, "theme_rack");
    for (key, name) in [(Key::F5, "theme_desk"), (Key::F5, "theme_again")] {
        h.key_press(key);
        h.run_steps(4);
        shot(&mut h, name);
    }
    // the machines, from both sides
    click_label(&mut h, "View");
    h.run_steps(3);
    click_label(&mut h, "Walnut");
    h.run_steps(3);
    let wood = fill(&h);
    assert_ne!(wood, far);
    shot(&mut h, "walnut_rack");
    h.key_press(Key::F5);
    h.run_steps(4);
    shot(&mut h, "walnut_desk");
    h.key_press(Key::F5);
    h.run_steps(4);
    h.key_press(Key::Tab);
    h.run_steps(4);
    shot(&mut h, "walnut_back");
    h.key_press(Key::Tab);
    h.run_steps(4);
    click_label(&mut h, "View");
    h.run_steps(3);
    click_label(&mut h, "Default");
    h.run_steps(3);
    assert!(fill(&h) != far && fill(&h) != wood);
}

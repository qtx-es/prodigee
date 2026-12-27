//! A real plugin inside the program, and its window. It is apart from the other
//! tests of the panel because the plugins that run are of the whole process.
//! Without PRODIGEE_PLUGINS (a folder with vst3/3BandEQ.vst3) it does nothing.

use anthropic::transport::mock::MockHttpClient;
use eframe::egui::{Key, Modifiers, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use prodigee::app::App;
use prodigee_ai::Assistant;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use serde_json::json;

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

fn click(h: &mut Harness<App>, at: Pos2) {
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    h.drop_at(at);
    h.run_steps(2);
}

/// With a real one and a screen for its window, as in the tests of the plugins:
/// what is moved in it goes to the song, and undo takes it back.
#[test]
fn the_window_of_a_plugin_moves_the_song() {
    use prodigee_plugins::{Format, close, is_open, look, open as show, register};
    let _alone = alone();
    let Some(folder) = std::env::var_os("PRODIGEE_PLUGINS").map(std::path::PathBuf::from) else { return };
    prodigee_plugins::host(env!("CARGO_BIN_EXE_prodigee").into());
    let found = look(Format::Vst3, &folder.join("vst3/3BandEQ.vst3")).unwrap();
    register(&found[0]);
    let mut p = Project::default();
    p.apply(&p.ops_to_add("synth")).unwrap();
    p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 16, "notes": []}])).unwrap()).unwrap();
    let mut h = open(p, MockHttpClient::new());
    let track = rect(&h, "synth1 clip 1").center();
    click(&mut h, track);
    h.run_steps(30);
    for name in ["Add", "Plugins"] {
        h.get_by_label(name).click();
        h.run_steps(3);
    }
    h.get_by_label_contains("3 Band EQ").click();
    h.run_steps(5);
    h.key_press(Key::Escape);
    h.run_steps(3);
    let id = "band_eq1";
    let ids: Vec<_> = h.state().project().modules.iter().map(|m| m.id.clone()).collect();
    assert_eq!(h.state().project().cable_to(id, "in").map(|c| c.from.module.as_str()), Some("synth1"), "{ids:?}");
    // it was opened by itself
    assert!(is_open(id));
    std::thread::sleep(std::time::Duration::from_millis(300));
    let moved = |h: &Harness<App>| h.state().project().module(id).unwrap().params.clone();
    let before = moved(&h);
    let at = |x: i16, y: i16| {
        use x11rb::connection::Connection;
        use x11rb::protocol::xtest::ConnectionExt as _;
        let (server, screen) = x11rb::connect(None).unwrap();
        let root = server.setup().roots[screen].root;
        for (kind, detail, y) in [(6, 0, y), (4, 1, y), (6, 0, y - 20), (6, 0, y - 40), (5, 1, y - 40)] {
            server.xtest_fake_input(kind, detail, 0, root, x, y, 0).unwrap();
            server.flush().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    at(81, 139);
    std::thread::sleep(std::time::Duration::from_millis(100));
    h.run_steps(5);
    let after = moved(&h);
    assert_eq!(after.iter().filter(|(k, v)| before[*k] != **v).count(), 1, "{after:?}");
    // when it is quiet, what it has goes to the song, and is not a step of undo
    std::thread::sleep(std::time::Duration::from_millis(800));
    h.run_steps(2);
    std::thread::sleep(std::time::Duration::from_millis(800));
    h.run_steps(2);
    assert!(!h.state().project().module(id).unwrap().plugin.as_ref().unwrap().state.is_empty());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(5);
    assert_eq!(moved(&h), before);
    close(id);
    assert!(!is_open(id));
    show(id, "again").unwrap();
    // it leaves with its module
    h.get_by_label(&format!("Remove {id}")).click();
    h.run_steps(5);
    assert!(!is_open(id));
}

fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// It says what happened, and tries again only when it is asked to.
#[test]
fn a_plugin_that_does_not_run_is_started_again() {
    use prodigee_plugins::{Format, Found, host, is_broken, register};
    let _alone = alone();
    host(env!("CARGO_BIN_EXE_prodigee").into());
    let found = Found { format: Format::Clap, path: "/nowhere/great.clap".into(), id: "org.great".into(), name: "Great Echo".into(), vendor: "Somebody".into(), notes: false, sends: false, player: false, inputs: vec![2], outputs: vec![2], knobs: vec![], window: true };
    let mut p = Project::default();
    p.apply(&p.ops_to_add(register(&found).kind)).unwrap();
    let id = p.modules.iter().find(|m| m.plugin.is_some()).unwrap().id.clone();
    let mut h = open(p, MockHttpClient::new());
    let says = |h: &Harness<App>| h.query_by_label_contains("Great Echo does not start").is_some();
    h.run_steps(5);
    assert!(is_broken(&id) && says(&h));
    if let Some(folder) = std::env::var_os("PRODIGEE_SHOTS") {
        h.render().unwrap().save(std::path::Path::new(&folder).join("plugin_broken.png")).unwrap();
    }
    let again = rect(&h, &format!("{id} start again")).center();
    click(&mut h, again);
    h.run_steps(5);
    assert!(is_broken(&id) && says(&h) && h.query_by_label(&format!("{id} window")).is_none());
}

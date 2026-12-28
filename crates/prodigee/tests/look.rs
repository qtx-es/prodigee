//! Pictures of each view, in the sizes of real screens, to look at them.
//! `PRODIGEE_SHOTS=dir cargo test -p prodigee --test look -- --ignored`

use anthropic::transport::mock::MockHttpClient;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use prodigee::app::App;
use prodigee_ai::Assistant;
use prodigee_core::project::Project;
use prodigee_core::{demo, songs::SONGS};

fn open(project: Project, wide: f32, tall: f32) -> Harness<'static, App> {
    let api = MockHttpClient::new();
    let mut h = Harness::builder().with_size(vec2(wide, tall)).with_step_dt(1.0 / 60.0).build_eframe(move |cx| {
        let client = api.client();
        App::with_assistant(&cx.egui_ctx, project, Assistant::with_client(move || Ok(client.clone()), || {}))
    });
    h.run_steps(4);
    h
}

fn shot(h: &mut Harness<App>, name: &str) {
    let dir = std::env::var("PRODIGEE_SHOTS").expect("PRODIGEE_SHOTS says where they go");
    h.run_steps(4);
    h.render().expect("a renderer").save(format!("{dir}/{name}.png")).expect("the folder exists");
}

fn velvet() -> Project {
    (SONGS.iter().find(|s| s.name.starts_with("Velvet")).unwrap().make)().0
}

#[test]
#[ignore = "only to look at them"]
fn views() {
    for (size, wide, tall) in [("", 1440.0, 900.0), ("_small", 1000.0, 640.0), ("_large", 1920.0, 1080.0)] {
        let mut h = open(velvet(), wide, tall);
        shot(&mut h, &format!("look_rack{size}"));
        for (key, name) in [(Key::F5, "desk"), (Key::F9, "room"), (Key::F8, "equalizers"), (Key::F6, "rack_piano")] {
            h.key_press(key);
            if name == "rack_piano" {
                h.key_press(Key::F4);
            }
            shot(&mut h, &format!("look_{name}{size}"));
        }
        h.key_press(Key::F4);
        h.key_press_modifiers(Modifiers::NONE, Key::Tab);
        shot(&mut h, &format!("look_cables{size}"));
    }
}

#[test]
#[ignore = "only to look at them"]
fn menus() {
    for name in ["File", "Add", "Audio"] {
        let mut h = open(demo::project(), 1440.0, 900.0);
        h.get_by_label(name).click();
        shot(&mut h, &format!("look_menu_{}", name.to_lowercase()));
    }
    let mut h = open(Project::default(), 1440.0, 900.0);
    shot(&mut h, "look_empty");
}

#[test]
#[ignore = "only to look at them"]
fn others() {
    let mut h = open(demo::project(), 1440.0, 900.0);
    h.get_by_label("View").click();
    shot(&mut h, "look_menu_view");
    h.key_press(Key::Escape);
    h.run_steps(3);
    h.key_press(Key::A);
    h.run_steps(4);
    h.get_by_label("Look for something to add").type_text("violin");
    shot(&mut h, "look_search");
    h.key_press(Key::Escape);
    let mut h = open(demo::project(), 1440.0, 900.0);
    let at = h.get_by_label("bass clip 1").rect().center();
    for _ in 0..2 {
        h.hover_at(at);
        h.drag_at(at);
        h.step();
        h.drop_at(at);
        h.step();
    }
    shot(&mut h, "look_notes");
    let mut h = open(velvet(), 1440.0, 900.0);
    h.key_press(Key::F5);
    h.run_steps(3);
    h.get_by_label("strips eq").click();
    shot(&mut h, "look_desk_eq");
    h.key_press(Key::F6);
    h.run_steps(3);
    h.get_by_label("View").click();
    h.run_steps(3);
    h.get_by_label("Keys of the commands…").click();
    shot(&mut h, "look_keys");
    let mut h = open(demo::project(), 1440.0, 900.0);
    for (menu, item, name) in [("File", "Export…", "look_export"), ("Audio", "Your own voice…", "look_voice")] {
        h.get_by_label(menu).click();
        h.run_steps(3);
        h.get_by_label(item).click();
        shot(&mut h, name);
        h.key_press(Key::Escape);
    }
    let mut h = open(velvet(), 1366.0, 768.0);
    h.key_press(Key::F5);
    h.run_steps(3);
    h.get_by_label("bass_ch tone").click();
    shot(&mut h, "look_desk_low");
}

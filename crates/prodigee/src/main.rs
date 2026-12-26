use prodigee::app::App;
use prodigee_core::{demo, project::Project};
use std::fs;
use std::path::PathBuf;

const HELP: &str = "prodigee                             opens the demo
prodigee song.prodigee                opens a project
prodigee --render song.prodigee out.wav [bars]
                                      writes a WAV, without a window or a sound card
prodigee --render-demo out.wav [bars]";

fn load(path: &str) -> Result<Project, String> {
    Project::from_json(&fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?).map_err(|e| format!("{path}: {e}"))
}

fn render(project: &Project, out: &str, bars: Option<&String>) -> Result<(), String> {
    let bars: f32 = bars.map_or(Ok(8.0), |b| b.parse().map_err(|_| format!("`{b}` is not a number of bars")))?;
    if !(0.25..=1000.0).contains(&bars) {
        return Err("from 0.25 to 1000 bars".into());
    }
    prodigee::app::export(project, out.as_ref(), bars)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list: Vec<&str> = args.iter().map(String::as_str).collect();
    let (project, path) = match list[..] {
        ["--help" | "-h"] => {
            println!("{HELP}");
            return Ok(());
        }
        ["--render", song, out, ..] => return render(&load(song)?, out, args.get(3)),
        ["--render-demo", out, ..] => return render(&demo::project(), out, args.get(2)),
        [] => (demo::project(), None),
        [song] if !song.starts_with('-') => (load(song)?, Some(PathBuf::from(song))),
        _ => return Err(format!("I do not understand that.\n{HELP}")),
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1280.0, 860.0]).with_min_inner_size([900.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("prodigee", options, Box::new(|cx| Ok(Box::new(App::new(&cx.egui_ctx, project, path))))).map_err(|e| e.to_string())
}

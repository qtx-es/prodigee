use prodigee::app::{App, load};
use prodigee_core::take::Takes;
use prodigee_core::{demo, project::Project, songs::SONGS};
use std::path::PathBuf;

const HELP: &str = "prodigee                             opens the demo
prodigee song.prodigee                opens a project
prodigee --render song.prodigee out.wav [bars]
                                      writes the song in a WAV or a FLAC, without a window or a sound card
prodigee --demo name                 opens one of the demo songs: neon or lanterns
prodigee --render-demo out.wav [bars] [name]
prodigee --look format file           tells what is in a plugin: clap, vst3, vst2, lv2 or ladspa";

fn render(project: &Project, takes: &Takes, out: &str, bars: Option<&String>) -> Result<(), String> {
    let bars = bars.map(|b| b.parse().ok().filter(|b| (0.25..=5000.0).contains(b)).ok_or(format!("`{b}` is not a number of bars from 0.25 to 5000"))).transpose()?;
    prodigee::app::export(project, takes, out.as_ref(), bars)
}

/// By any part of its name.
fn demo_song(name: &str) -> Result<(Project, Takes), String> {
    let song = SONGS.iter().find(|s| s.name.to_lowercase().contains(&name.to_lowercase()));
    let names = || SONGS.iter().map(|s| s.name).collect::<Vec<_>>().join(", ");
    song.map(|s| (s.make)()).ok_or_else(|| format!("There is no `{name}` among the demo songs: {}", names()))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let list: Vec<&str> = args.iter().map(String::as_str).collect();
    // the process of one of them, with its sound and its window
    if let ["--plugin", file] = list[..] {
        return prodigee_plugins::serve(file);
    }
    // it is how it looks for plugins: one that breaks takes only that process
    if let ["--look", format, file] = list[..] {
        return prodigee_plugins::answer(format, file.as_ref());
    }
    // those of the last time are known before opening a song that has them
    if !matches!(list[..], ["--help" | "-h"])
        && let Ok(program) = std::env::current_exe()
    {
        prodigee_plugins::start(program, false);
    }
    let ((project, takes), path) = match list[..] {
        ["--help" | "-h"] => {
            println!("{HELP}");
            return Ok(());
        }
        ["--render", song, out, ..] => {
            let (project, takes) = load(song.as_ref())?;
            return render(&project, &takes, out, args.get(3));
        },
        ["--render-demo", out] => return render(&demo::project(), &Takes::new(), out, None),
        ["--render-demo", out, name] if name.parse::<f32>().is_err() => {
            let (project, takes) = demo_song(name)?;
            return render(&project, &takes, out, None);
        }
        ["--render-demo", out, _] => return render(&demo::project(), &Takes::new(), out, args.get(2)),
        ["--render-demo", out, _, name] => {
            let (project, takes) = demo_song(name)?;
            return render(&project, &takes, out, args.get(2));
        }
        ["--demo", name] => (demo_song(name)?, None),
        [] => ((demo::project(), Takes::new()), None),
        [song] if !song.starts_with('-') => (load(song.as_ref())?, Some(PathBuf::from(song))),
        _ => return Err(format!("I do not understand that.\n{HELP}")),
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_min_inner_size([900.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("prodigee", options, Box::new(|cx| Ok(Box::new(App::new(&cx.egui_ctx, project, takes, path))))).map_err(|e| e.to_string())
}

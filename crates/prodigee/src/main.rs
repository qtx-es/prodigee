use prodigee::app::{App, load};
use prodigee_core::take::Takes;
use prodigee_core::{project::Project, songs::{DemoSong, SONGS}};
use std::path::PathBuf;

const HELP: &str = "prodigee                             opens the first demo song, Last Continue
prodigee song.prodigee                opens a project
prodigee drums.wav voice.flac tune.mid
                                      starts a song with them, each in its track
prodigee --render song.prodigee out.wav [bars]
                                      writes the song in a WAV or a FLAC, without a window or a sound card
prodigee --demo name                 opens one of the demo songs: continue, neon, snow, lightning, cure...
prodigee --render-demo out.wav [bars] [name]
prodigee --mcp                       lets other programs work in the window that is open, by the Model Context Protocol
prodigee --mcp song.prodigee         the same with a song, without a window
prodigee --look format file           tells what is in a plugin: clap, vst3, vst2, lv2 or ladspa
prodigee --version                   tells which one this is";

fn render(project: &Project, takes: &Takes, out: &str, bars: Option<&String>) -> Result<(), String> {
    let bars = bars.map(|b| b.parse().ok().filter(|b| (0.25..=5000.0).contains(b)).ok_or(format!("`{b}` is not a number of bars from 0.25 to 5000"))).transpose()?;
    prodigee::app::export(project, takes, out.as_ref(), bars)
}

/// By any part of its name.
fn demo_song(name: &str) -> Result<(Project, Takes), String> {
    demo_called(name).map(|s| (s.make)())
}

fn demo_called(name: &str) -> Result<&'static DemoSong, String> {
    let song = SONGS.iter().find(|s| s.name.to_lowercase().contains(&name.to_lowercase()));
    let names = || SONGS.iter().map(|s| s.name).collect::<Vec<_>>().join(", ");
    song.ok_or_else(|| format!("There is no `{name}` among the demo songs: {}", names()))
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
    let mut bring: Vec<PathBuf> = Vec::new();
    let mut called = None;
    let ((project, takes), path) = match list[..] {
        ["--help" | "-h"] => {
            println!("{HELP}");
            return Ok(());
        }
        ["--version"] => {
            println!("prodigee {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        ["--mcp"] => return prodigee::mcp::window(),
        ["--mcp", song] => return prodigee::mcp::alone(song.into()),
        ["--render", song, out, ..] => {
            let (project, takes) = load(song.as_ref())?;
            return render(&project, &takes, out, args.get(3));
        },
        ["--render-demo", out] => {
            let (project, takes) = (SONGS[0].make)();
            return render(&project, &takes, out, None);
        }
        ["--render-demo", out, name] if name.parse::<f32>().is_err() => {
            let (project, takes) = demo_song(name)?;
            return render(&project, &takes, out, None);
        }
        ["--render-demo", out, _] => {
            let (project, takes) = (SONGS[0].make)();
            return render(&project, &takes, out, args.get(2));
        }
        ["--render-demo", out, _, name] => {
            let (project, takes) = demo_song(name)?;
            return render(&project, &takes, out, args.get(2));
        }
        ["--demo", name] => {
            let song = demo_called(name)?;
            called = Some(song.name.into());
            ((song.make)(), None)
        }
        [] => {
            called = Some(SONGS[0].name.into());
            ((SONGS[0].make)(), None)
        }
        [song] if song.ends_with(".json") || song.ends_with(".prodigee") => (load(song.as_ref())?, Some(PathBuf::from(song))),
        // sounds, MIDI and patches start a new song
        [..] if list.iter().all(|f| !f.starts_with('-')) => {
            if let Some(none) = list.iter().find(|f| !std::path::Path::new(f).is_file()) {
                return Err(format!("There is no file {none}"));
            }
            // a song by another name
            if let [song] = list[..] && let Ok(known) = load(song.as_ref()) {
                (known, Some(PathBuf::from(song)))
            } else {
                bring = list.iter().map(PathBuf::from).collect();
                ((Project::fresh(), Takes::new()), None)
            }
        }
        _ => return Err(format!("I do not understand that.\n{HELP}")),
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_min_inner_size([900.0, 480.0])
            // Wayland takes the icon from `prodigee.desktop`, that it finds by this name
            .with_app_id("prodigee").with_icon(prodigee::icon()),
        ..Default::default()
    };
    eframe::run_native("prodigee", options, Box::new(|cx| {
        let mut app = App::new(&cx.egui_ctx, project, takes, path);
        app.called = called;
        app.bring_in(bring, None, Some(0.0));
        Ok(Box::new(app))
    })).map_err(|e| e.to_string())
}

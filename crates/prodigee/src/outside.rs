//! What other programs can do here: the tools that work in the song, and those of
//! the menus and the transport. The song is in a window, or in none.

use crate::export::{self, Choices, Kind, Level};
use prodigee_tools::Event;
use prodigee_core::project::Project;
use prodigee_core::take::Takes;
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

pub type Answer = Result<String, String>;

/// What only the one that has the song can do.
pub enum Call {
    Tool(Event),
    /// The song as it is heard, with what its plugins keep.
    Song(Sender<(Project, Takes)>),
    Do(What, Sender<Answer>),
    /// What is not saved goes to a safe place now.
    Rest(Sender<()>),
}

pub enum What {
    /// From this bar, or from where it is.
    Play(Option<f32>),
    Stop,
    Undo,
    Redo,
    /// A new one, if there is no path.
    Open(Option<PathBuf>),
    /// In its own file, or in this one; over what it had only if it is said.
    Save(Option<PathBuf>, bool),
    /// In the track that is said, or each in a new one, from a bar.
    Import(Vec<PathBuf>, String, Option<f32>),
}

/// The way to the one that has the song.
#[derive(Clone)]
pub struct Line {
    calls: Sender<Call>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Line {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> (Line, Receiver<Call>) {
        let (calls, receiver) = channel();
        (Line { calls, wake: Arc::new(wake) }, receiver)
    }

    fn send(&self, call: Call) {
        let _ = self.calls.send(call);
        (self.wake)();
    }

    fn wait<T>(&self, call: impl FnOnce(Sender<T>) -> Call) -> Result<T, String> {
        let (sender, answer) = channel();
        self.send(call(sender));
        answer.recv().map_err(|_| "prodigee is closed".into())
    }

    pub fn rest(&self) -> Result<(), String> {
        self.wait(Call::Rest)
    }

    fn order(&self, what: What) -> Answer {
        self.wait(|reply| Call::Do(what, reply))?
    }
}

/// All of them, as the protocol wants them. `window`: there is somebody who hears.
pub fn tools(window: bool) -> Vec<Value> {
    let tool = |name: &str, about: &str, schema: Value, reads: bool, destroys: bool| {
        json!({"name": name, "description": about, "inputSchema": schema, "annotations": {"readOnlyHint": reads, "destructiveHint": destroys, "openWorldHint": false}})
    };
    let none = || json!({"type": "object", "properties": {}});
    let path = |about: &str| json!({"type": "string", "description": about});
    let over = json!({"type": "boolean", "description": "Write over a file that exists. Only if the person asked for it"});
    let mut all = vec![tool(
        "guide",
        "How to work with prodigee: call it once before anything else. With `kinds`, the ports, parameters and presets of those modules.",
        json!({"type": "object", "properties": {"kinds": {"type": "array", "items": {"type": "string"}}}}),
        true,
        false,
    )];
    // each change can be undone, so none of these destroys anything
    all.extend(prodigee_tools::listed().into_iter().map(|t| tool(t.name, t.about, t.schema, t.reads, false)));
    if window {
        all.push(tool("play", "The person hears the song from their loudspeakers.", json!({"type": "object", "properties": {"from_bar": {"type": "number", "description": "The first is 1. Without it, from where it is"}}}), false, false));
        all.push(tool("stop", "Stops the song.", none(), false, false));
    }
    all.extend([
        tool("undo", "Undoes the last change, whoever made it, and says which one it was.", none(), false, false),
        tool("redo", "Does again what was undone.", none(), false, false),
        tool("open", "Opens a song, or starts an empty one if no path is given. It is refused if the one that is open has changes that are not saved.", json!({"type": "object", "properties": {"path": path("A .prodigee file")}}), false, false),
        tool("save", "Writes the song: nothing is in its file until then.", json!({"type": "object", "properties": {"path": path("Another file, ending in .prodigee; without it, its own"), "overwrite": over}}), false, true),
        tool(
            "import",
            "Puts files in the song: sounds (WAV, FLAC, MP3, Ogg, M4A, AIFF) in audio tracks, and MIDI with new instruments. All of them start together.",
            json!({"type": "object", "properties": {
                "paths": {"type": "array", "items": {"type": "string"}},
                "track": {"type": "string", "description": "An audio track for the first sound, over what it has there. Without it, each sound gets a new one"},
                "bar": {"type": "number", "description": "Where they start; 1 if missing"}
            }, "required": ["paths"]}),
            false,
            false,
        ),
        tool(
            "export",
            "Writes the sound of the song in a WAV or a FLAC of 24 bits, by the ending of its path, and says how loud it is.",
            json!({"type": "object", "properties": {
                "path": path("The file, or with `stems` a folder for one WAV of each channel"),
                "stems": {"type": "boolean"},
                "from_bar": {"type": "number", "description": "The first is 1"},
                "bars": {"type": "number", "description": "How many; without it, until the end"},
                "lufs": {"type": "number", "description": "As loud as this, as far as its peaks allow: -14 for streaming. Without it, as it is"},
                "rate": {"enum": [44100, 48000, 88200, 96000]},
                "overwrite": over
            }, "required": ["path"]}),
            false,
            true,
        ),
    ]);
    all
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Given {
    kinds: Vec<String>,
    path: Option<PathBuf>,
    paths: Vec<PathBuf>,
    track: String,
    bar: Option<f32>,
    from_bar: Option<f32>,
    bars: Option<f32>,
    lufs: Option<f64>,
    rate: Option<u32>,
    stems: bool,
    overwrite: bool,
}

/// It waits until it is done.
pub fn run(name: &str, input: Value, line: &Line) -> Answer {
    if prodigee_tools::listed().iter().any(|t| t.name == name) {
        let line = line.clone();
        return prodigee_tools::call(name, input, move |event| line.send(Call::Tool(event)));
    }
    let given: Given = serde_json::from_value(input).map_err(|e| e.to_string())?;
    if [given.bar, given.from_bar, given.bars].iter().flatten().any(|b| !b.is_finite() || *b < 0.0) || given.lufs.is_some_and(|l| !(-60.0..=0.0).contains(&l)) {
        return Err("a number cannot be".into());
    }
    match name {
        "guide" => prodigee_tools::guide(&given.kinds),
        "play" => line.order(What::Play(given.from_bar)),
        "stop" => line.order(What::Stop),
        "undo" => line.order(What::Undo),
        "redo" => line.order(What::Redo),
        "open" => line.order(What::Open(given.path)),
        "save" => line.order(What::Save(given.path, given.overwrite)),
        "import" if given.paths.is_empty() => Err("there are no paths".into()),
        "import" => line.order(What::Import(given.paths, given.track, given.bar)),
        "export" => export(given, line),
        name => Err(format!("there is no tool `{name}`")),
    }
}

fn export(given: Given, line: &Line) -> Answer {
    let path = given.path.ok_or("where? There is no path")?;
    let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let kind = match &*ending {
        "flac" => Kind::Flac(true),
        "wav" => Choices::default().kind,
        _ if given.stems => Choices::default().kind,
        _ => return Err("the path has to end in .wav or .flac".into()),
    };
    let sr = given.rate.unwrap_or(48000);
    if ![44100, 48000, 88200, 96000].contains(&sr) {
        return Err("the rate is 44100, 48000, 88200 or 96000".into());
    }
    if !given.overwrite && if given.stems { std::fs::read_dir(&path).is_ok_and(|mut f| f.next().is_some()) } else { path.exists() } {
        return Err(format!("{} already has something. Choose another, or say `overwrite` if the person wants that", path.display()));
    }
    let (project, takes) = line.wait(Call::Song)?;
    let bars = project.bars();
    let part = (given.from_bar.is_some() || given.bars.is_some()).then(|| {
        let from = given.from_bar.unwrap_or(1.0).max(1.0) - 1.0;
        let at = |bar: f32| (bars.step(bar as i64) + (bars.step(bar as i64 + 1) - bars.step(bar as i64)) * bar.fract() as f64) as f32;
        (at(from), given.bars.map_or(project.end(), |b| at(from + b.min(5000.0))))
    });
    let how = Choices { part, kind, sr, level: given.lufs.map_or(Level::Same, Level::Loud), ..Choices::default() };
    if given.stems {
        std::fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        return export::stems(&project, &takes, &path, &how);
    }
    export::mix(&project, &takes, &path, &how).map(|said| format!("{said}. In {}", path.display()))
}

/// Those that are said from another folder.
pub fn whole_paths(input: &mut Value) {
    let whole = |v: &mut Value| {
        if let Some(path) = v.as_str().and_then(|p| std::path::absolute(p).ok()) {
            *v = json!(path);
        }
    };
    if let Some(path) = input.get_mut("path") {
        whole(path);
    }
    input.get_mut("paths").and_then(Value::as_array_mut).into_iter().flatten().for_each(whole);
}

/// Where a window waits for them. Only this user can enter in the folder.
#[cfg(unix)]
pub fn door() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()).map(|p| p.join("prodigee"));
    Some(base.or_else(|| Some(crate::safe::root()?.parent()?.join("run")))?.join("window"))
}

/// A window that lets other programs in, until it is dropped.
#[cfg(unix)]
pub struct Door {
    path: PathBuf,
    closed: Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(unix)]
impl Door {
    pub fn open(path: &Path, line: Line) -> Result<Door, String> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        use std::os::unix::net::{UnixListener, UnixStream};
        let folder = path.parent().ok_or("it has no folder")?;
        let said = |e: std::io::Error| format!("{}: {e}", path.display());
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(said)?;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700)).map_err(said)?;
        if UnixStream::connect(path).is_ok() {
            return Err("Other programs already work in another window of prodigee".into());
        }
        // one that ended without closing it
        if path.exists() {
            std::fs::remove_file(path).map_err(said)?;
        }
        let listener = UnixListener::bind(path).map_err(said)?;
        let closed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let over = closed.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if over.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                let line = line.clone();
                std::thread::spawn(move || attend(stream, &line));
            }
        });
        Ok(Door { path: path.into(), closed })
    }
}

#[cfg(unix)]
impl Drop for Door {
    fn drop(&mut self) {
        self.closed.store(true, std::sync::atomic::Ordering::Relaxed);
        // it is waiting for somebody
        let _ = std::os::unix::net::UnixStream::connect(&self.path);
        let _ = std::fs::remove_file(&self.path);
    }
}

/// One call, and its answer.
#[cfg(unix)]
fn attend(mut stream: std::os::unix::net::UnixStream, line: &Line) {
    use std::io::{BufRead, BufReader, Read, Write};
    let mut text = String::new();
    if BufReader::new((&stream).take(MOST)).read_line(&mut text).is_err() || text.is_empty() {
        return;
    }
    let answer = serde_json::from_str::<(String, Value)>(&text).map_err(|e| e.to_string()).and_then(|(name, input)| run(&name, input, line));
    let _ = stream.write_all((json!(answer).to_string() + "\n").as_bytes());
}

/// The longest thing that is said in one line.
#[cfg(unix)]
const MOST: u64 = 64 << 20;

/// The same as `run`, in the window that is open.
#[cfg(unix)]
pub fn knock(path: &Path, name: &str, input: &Value) -> Answer {
    use std::io::{BufRead, BufReader, Write};
    let mut stream = std::os::unix::net::UnixStream::connect(path)
        .map_err(|_| "There is no window of prodigee that lets other programs in. Ask the person to open prodigee and turn on File, Let other programs work here; then try again".to_string())?;
    let lost = |e: std::io::Error| format!("the window of prodigee does not answer: {e}");
    stream.write_all((json!((name, input)).to_string() + "\n").as_bytes()).map_err(lost)?;
    let mut text = String::new();
    BufReader::new(&stream).read_line(&mut text).map_err(lost)?;
    serde_json::from_str::<Answer>(&text).map_err(|_| "prodigee was closed before it answered".to_string())?
}

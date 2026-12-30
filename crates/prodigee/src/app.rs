use crate::hue;
use crate::audio::{self, Audio, Choice};
use crate::desk::Desk;
use crate::export::{self, Choices, Exporter, Kind};
use crate::studio::Studio;
use crate::hand::Hand;
use crate::keys::{self, Chooser, Do, Keys};
use crate::look;
use crate::midi::Midi;
use crate::outside::{self, Answer, Call, What};
use prodigee_core::songs::{DemoSong, SONGS};
use crate::safe::{self, Left, Live, Safe};
use crate::piano::{self, Piano};
use crate::rack::{Action, Rack};
use crate::screen;
use crate::sequencer::{Ask, Sequencer};
use crate::widgets::*;
use eframe::egui::*;
use prodigee_tools::Event;
use prodigee_core::catalog::{CATALOG, Spec, Track};
use prodigee_core::document::Document;
use prodigee_core::ops::{Op, Value};
use prodigee_core::live::{Recorded, Source};
use prodigee_core::melody::{Melody, Shape};
use prodigee_core::project::{OUT, Project, Sound};
use prodigee_core::library;
use prodigee_core::take::{Take, Takes};
use prodigee_core::tone::ops_to_match;
use prodigee_core::{analysis, catalog, file, sounds};
use prodigee_core::perform::{Played, quantize};
use prodigee_voice::choir::{self, Choir};
use prodigee_voice::fetch;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

mod bar;
pub(crate) use bar::effects;

/// What was asked, and the changes that do it.
type Matched = (String, Result<Vec<Op>, String>);
/// Of which clip, or of the song, where it starts in it, and what was heard.
struct Known {
    of: Option<(String, u32)>,
    start: f32,
    heard: prodigee_core::hearing::Hearing,
}

pub(crate) fn config_folder() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
    Some(config.join("prodigee"))
}

/// It is there while other programs are let in.
fn outside_file() -> Option<PathBuf> {
    Some(config_folder()?.join("outside"))
}

fn template_folder() -> Option<PathBuf> {
    Some(config_folder()?.join("templates"))
}

fn templates() -> Vec<PathBuf> {
    let files = template_folder().and_then(|f| std::fs::read_dir(f).ok());
    let mut all: Vec<_> = files.into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "prodigee")).collect();
    all.sort();
    all
}

/// What was made with the sound of a clip, and what it was made of.
struct Shaped {
    view: Option<u32>,
    id: String,
    clip: u32,
    old: Sound,
    new: Shape,
    take: Take,
}

struct Reworked {
    view: Option<u32>,
    id: String,
    clip: u32,
    old: (Sound, f32, f32),
    take: Take,
    times: f32,
}

pub struct App {
    document: Document,
    path: Option<PathBuf>,
    audio: Audio,
    rack: Rack,
    desk: Desk,
    sequencer: Sequencer,
    piano: Piano,
    midi: Midi,
    hand: Hand,
    keys: Keys,
    /// The keys and what is chosen stay for other days: not in the tests.
    keep: bool,
    chooser: Chooser,
    /// Where what is not saved is kept aside, and what others left there.
    safe: Option<Safe>,
    left: Vec<Left>,
    /// The channel whose equalizer is seen over the desk.
    toned: Option<String>,
    /// The outputs and the inputs that there are, since the menu was opened.
    devices: [Vec<String>; 2],
    outputs: Vec<String>,
    /// Notes that were played and are not in their clips yet, and the clip that
    /// this recording made in each track.
    played: Vec<(String, Played)>,
    made: HashMap<String, u32>,
    /// The block that was looked at when it started, if it was not the song.
    recorded_in: Option<u32>,
    bounce: Option<Receiver<(Option<u32>, String, Take)>>,
    /// In the middle, the desk or the rack.
    mixing: bool,
    /// The bands that are being looked for: what was asked, and the changes.
    matching: Option<Receiver<Matched>>,
    /// The key, the chords and the tempo of something: while it is listened to,
    /// and what was heard.
    hearing: Option<Receiver<Result<Known, String>>>,
    known: Option<Known>,
    /// The effects that are added go to the whole mix.
    to_master: bool,
    /// Below, the sequencer.
    arranging: bool,
    /// Bars of click before recording.
    count_in: bool,
    count: u8,
    /// The new sound of a clip: whose, and how much longer it is.
    rework: Option<Receiver<Reworked>>,
    /// A sound of the library that is being read, and where it goes.
    reading: Option<(Option<String>, &'static str, Receiver<Vec<(String, Arc<Take>)>>)>,
    /// The same with its notes in other places.
    shaping: Option<Receiver<Shaped>>,
    /// What is written in the list of plugins.
    wanted_plugin: String,
    /// One that was just added, whose window opens as soon as it runs.
    new_plugin: Option<String>,
    plugins_seen: usize,
    /// When their windows last moved something, and when they were last asked.
    plugins_moved: Option<Instant>,
    plugins_kept: Instant,
    taste: bar::Taste,
    themes: Vec<&'static crate::hue::Theme>,
    theme: &'static crate::hue::Theme,
    /// The browser is open, or somebody asked for it, and what is written in it.
    adding: bool,
    adds: bool,
    wanted: String,
    /// What the window is called now.
    title: String,
    /// How a song without a file is called: a demo has its name.
    pub called: Option<String>,
    /// What other programs ask for, if they are let in.
    calls: Option<Receiver<Call>>,
    #[cfg(unix)]
    door: Option<outside::Door>,
    /// The last thing worth telling, at the bottom.
    notice: Option<String>,
    export: Option<Receiver<Result<String, String>>>,
    exporter: Exporter,
    /// Where one's own voice is made.
    pub studio: Studio,
    /// Who sings aside what the song needs.
    choir: Choir,
    voices: Option<Voices>,
}

/// The voices that are coming to this computer.
struct Voices {
    done: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    over: Receiver<Result<(), String>>,
}

/// A file where a plugin is missing should not look like a good one.
pub(crate) fn whole(before: usize) -> Result<(), String> {
    match prodigee_plugins::lost() - before {
        0 => Ok(()),
        n => Err(format!("It was written, but {n} of its plugins did not work, so it is not as it should be")),
    }
}

/// Writes from the start, and the two seconds and a half that its echoes last.
/// `bars`: how many, if not the whole song.
pub fn export(project: &Project, takes: &Takes, path: &Path, bars: Option<f32>) -> Result<(), String> {
    let kind = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("flac")) { Kind::Flac(true) } else { Choices::default().kind };
    let part = bars.map(|b| (0.0, project.bars().step(b as i64) as f32));
    export::mix(project, takes, path, &Choices { part, kind, ..Choices::default() }).map(drop)
}

/// The songs that were open, the last one first.
fn recent() -> Vec<PathBuf> {
    let text = config_folder().and_then(|f| std::fs::read(f.join("recent.json")).ok());
    text.and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

/// Without it nothing is lost, so a failure is not told.
fn remember(path: &Path) {
    let Some(folder) = config_folder() else { return };
    let path = std::path::absolute(path).unwrap_or(path.into());
    let mut all = recent();
    all.retain(|p| *p != path);
    all.insert(0, path);
    all.truncate(12);
    let _ = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(folder.join("recent.json"), serde_json::to_vec_pretty(&all).unwrap_or_default()));
}

pub fn load(path: &Path) -> Result<(Project, Takes), String> {
    std::fs::read(path).map_err(|e| e.to_string()).and_then(|data| file::load(&data)).map_err(|e| format!("{}: {e}", path.display()))
}

/// So that opening a song never opens the microphone.
fn disarmed(mut project: Project) -> Project {
    for module in project.modules.iter_mut().filter(|m| m.kind == "audio") {
        module.params.insert("rec".into(), 0.0);
        module.params.insert("monitor".into(), 0.0);
    }
    project
}

fn on(project: &Project, id: &str, key: &str) -> bool {
    project.module(id).and_then(|m| Some(m.get(m.spec().param(key)?))).is_some_and(|v| v > 0.5)
}

use crate::sequencer::Rework;
use prodigee_core::project::Content;
use prodigee_core::{immersive, smf};

impl App {
    pub fn new(ctx: &Context, project: Project, takes: Takes, path: Option<PathBuf>) -> Self {
        let mut app = Self::with(ctx, project, takes, path);
        (app.keys, app.keep) = (Keys::kept(), true);
        app.keys.share(ctx);
        app.taste = bar::Taste::kept();
        ctx.set_zoom_factor(app.taste.size.clamp(0.6, 2.5));
        let wrong = app.read_themes(ctx);
        if !wrong.is_empty() {
            app.notice = Some(format!("Themes: {}", wrong.join("; ")));
        }
        if app.taste.buffer.is_some() {
            app.audio.choice.buffer = app.taste.buffer;
            app.audio.lost.store(true, Relaxed);
        }
        if outside_file().is_some_and(|f| f.exists()) {
            app.let_in(ctx, true);
        }
        if let Some(root) = safe::root() {
            app.keep_aside(root);
        }
        app
    }

    /// What is not saved is kept in that folder, and what is there is offered.
    pub fn keep_aside(&mut self, root: PathBuf) {
        let safe = Safe::new(root);
        self.left = safe.left();
        self.safe = Some(safe);
    }

    /// With nothing of what the person has in this computer: their keys, what they
    /// like and what they did not save.
    pub fn plain(ctx: &Context, project: Project) -> Self {
        Self::with(ctx, project, Takes::new(), None)
    }

    /// The same, with the recordings of the song, and already playing from there.
    pub fn plays(ctx: &Context, project: Project, takes: Takes, from: f32) -> Self {
        let mut app = Self::with(ctx, project, takes, None);
        app.notice = None;
        app.audio.controller.seek(from);
        app.audio.controller.play();
        app
    }

    fn with(ctx: &Context, project: Project, takes: Takes, path: Option<PathBuf>) -> Self {
        crate::look::letters(ctx);
        let project = disarmed(project);
        let audio = audio::start(&project, &takes, &Choice::default());
        Self::on(ctx, audio, project, takes, path)
    }

    /// Without a window nor sound: `attend` does what others ask for.
    pub fn alone(project: Project, takes: Takes, path: PathBuf, aside: Option<PathBuf>) -> Self {
        let ctx = Context::default();
        let mut app = Self::on(&ctx, audio::nothing(), disarmed(project), takes, Some(path));
        // what others left there is for a person
        app.safe = aside.map(Safe::new);
        app
    }

    fn on(ctx: &Context, mut audio: Audio, project: Project, takes: Takes, path: Option<PathBuf>) -> Self {
        let mut midi = Midi::new(ctx);
        midi.attach(&mut audio.controller);
        let themes = crate::hue::all(None).0;
        crate::hue::wear(themes[0]);
        crate::look::dress(ctx);
        App {
            notice: audio.problem.clone(),
            audio,
            document: Document::new(project, takes),
            path,
            rack: Rack::default(),
            desk: Desk::default(),
            sequencer: Sequencer::default(),
            piano: Piano::default(),
            midi,
            hand: Hand::default(),
            keys: Keys::default(),
            keep: false,
            chooser: Chooser::default(),
            safe: None,
            left: Vec::new(),
            toned: None,
            devices: Default::default(),
            played: Vec::new(),
            made: HashMap::new(),
            recorded_in: None,
            bounce: None,
            mixing: false,
            matching: None,
            hearing: None,
            known: None,
            to_master: false,
            arranging: true,
            count_in: true,
            count: 1,
            outputs: Vec::new(),
            rework: None,
            reading: None,
            shaping: None,
            wanted_plugin: String::new(),
            new_plugin: None,
            plugins_seen: prodigee_plugins::revision(),
            plugins_moved: None,
            plugins_kept: Instant::now(),
            taste: bar::Taste::default(),
            theme: themes[0],
            themes,
            adding: false,
            adds: false,
            wanted: String::new(),
            title: String::new(),
            called: None,
            calls: None,
            #[cfg(unix)]
            door: None,
            export: None,
            exporter: Exporter::default(),
            studio: Studio::default(),
            choir: {
                let ctx = ctx.clone();
                Choir::new(move || ctx.request_repaint())
            },
            voices: None,
        }
    }

    /// As if a MIDI controller had sent it.
    pub fn midi(&self, message: [u8; 3]) {
        self.midi.teller.tell(message);
    }

    /// As if `from` had sent something of its clock.
    pub fn beat(&self, from: &str, message: &[u8]) {
        self.midi.beat(from, message);
    }

    /// The song goes with the clock of that machine, or by itself.
    pub fn follow(&mut self, from: Option<&str>) {
        self.midi.follow(from.map(Into::into), &mut self.audio.controller);
    }

    pub fn playing(&self) -> bool {
        self.audio.controller.playing()
    }

    /// Where the song is.
    pub fn step(&self) -> f32 {
        self.audio.controller.step()
    }

    pub fn project(&self) -> &Project {
        self.document.project()
    }

    fn edit(&mut self, label: &str, ops: &[Op]) {
        if let Err(e) = self.document.edit(label, ops) {
            self.notice = Some(e);
        }
    }

    /// What was asked for in a block, or in the song, is left there.
    fn go_back_to(&mut self, view: Option<u32>) {
        if self.document.view() != view {
            let _ = self.document.note(&[Op::Look { block: view }]);
        }
    }

    fn replace(&mut self, project: Project, takes: Takes, path: Option<PathBuf>) {
        if self.audio.controller.playing() {
            self.audio.controller.stop();
        }
        self.piano.silence(&mut self.audio.controller);
        self.audio.controller.seek(0.0);
        self.document = Document::new(disarmed(project), takes);
        self.sequencer = Sequencer::default();
        self.path = path;
        self.called = None;
        let lacks = library::lacks(self.document.project(), self.document.takes());
        self.notice = (lacks > 0).then(|| format!("{lacks} recordings of this song are of the library of instruments, which is not in this computer: they are silent"));
        for voice in self.document.project().modules.iter().filter(|m| m.kind == "singer").map(|m| m.params.get("voice").copied().unwrap_or(0.0) as f64) {
            if prodigee_core::voice::voice(voice).is_none() {
                self.notice = Some(if prodigee_core::voice::mine(voice) {
                    "This song is sung with a voice that somebody made in another computer: choose another one, or make yours in the menu Audio".into()
                } else {
                    "The voices of the Singer are in the folder library/voices, which is not in this computer: it is silent".into()
                });
            }
        }
    }

    /// The name of the song: that of its file, or that of the demo.
    pub fn name(&self) -> Option<String> {
        self.path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().into_owned()).or_else(|| self.called.clone())
    }

    /// To choose a file. In the tests there is nobody to answer.
    fn dialog(&self) -> Option<rfd::FileDialog> {
        self.keep.then(rfd::FileDialog::new)
    }

    /// True if there is nothing to lose, or the person does not mind.
    fn can_leave(&self) -> bool {
        !self.document.dirty
            || !self.keep
            || rfd::MessageDialog::new()
                .set_title("prodigee")
                .set_description("The project has changes that are not saved. Discard them?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes
    }

    fn open(&mut self) {
        if !self.can_leave() {
            return;
        }
        let Some(path) = self.dialog().and_then(|d| d.add_filter("prodigee", &["prodigee"]).pick_file()) else { return };
        self.open_known(path);
    }

    fn open_file(&mut self, path: PathBuf) {
        if self.can_leave() {
            self.open_known(path);
        }
    }

    fn open_known(&mut self, path: PathBuf) {
        match load(&path) {
            Ok((project, takes)) => {
                if self.keep {
                    remember(&path);
                }
                self.replace(project, takes, Some(path));
            }
            Err(e) => self.notice = Some(e),
        }
    }

    fn save(&mut self, ask: bool) {
        let known = self.path.clone().filter(|_| !ask);
        let Some(path) = known.or_else(|| self.dialog().and_then(|d| d.add_filter("prodigee", &["prodigee"]).set_file_name(format!("{}.prodigee", self.name().unwrap_or("song".into()))).save_file())) else { return };
        let _ = self.save_in(path);
    }

    /// Tells it at the bottom too.
    fn save_in(&mut self, path: PathBuf) -> Answer {
        self.gather(true);
        // to one side first, so that a failure does not leave half a file
        let aside = path.with_extension("prodigee.tmp");
        let data = file::save(self.project(), self.document.takes());
        // and all of it in the disc before the old one goes
        let write = |data: Vec<u8>| std::fs::File::create(&aside).and_then(|mut f| std::io::Write::write_all(&mut f, &data).and_then(|()| f.sync_all())).and_then(|()| std::fs::rename(&aside, &path));
        match data.and_then(|data| write(data).map_err(|e| e.to_string())) {
            Ok(()) => {
                let said = format!("Saved in {}", path.display());
                self.notice = Some(said.clone());
                if self.keep {
                    remember(&path);
                }
                self.path = Some(path);
                self.document.dirty = false;
                Ok(said)
            }
            Err(e) => {
                let said = format!("Not saved: {}: {e}", path.display());
                self.notice = Some(said.clone());
                Err(said)
            }
        }
    }

    /// Opens or closes the door to other programs, and it stays so for other days.
    #[cfg(unix)]
    fn let_in(&mut self, ctx: &Context, on: bool) {
        (self.door, self.calls) = (None, None);
        if let Some(file) = outside_file().filter(|_| self.keep) {
            let _ = if on { file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, "")) } else { std::fs::remove_file(&file) };
        }
        if !on {
            return;
        }
        if let Some(path) = outside::door() {
            self.let_in_by(ctx, &path);
        }
    }

    #[cfg(not(unix))]
    fn let_in(&mut self, _: &Context, _: bool) {}

    #[cfg(unix)]
    pub fn let_in_by(&mut self, ctx: &Context, path: &Path) {
        let ctx = ctx.clone();
        let (line, calls) = outside::Line::new(move || ctx.request_repaint());
        match outside::Door::open(path, line) {
            Ok(door) => (self.door, self.calls) = (Some(door), Some(calls)),
            Err(e) => self.notice = Some(e),
        }
    }

    /// Does what they ask for until there is nobody to ask.
    pub fn attend(&mut self, calls: Receiver<Call>) -> Result<(), String> {
        while let Ok(call) = calls.recv() {
            self.called(call);
            if let Some(safe) = &mut self.safe {
                safe.look(&self.document, self.path.as_deref(), None)?;
            }
        }
        self.safe.as_mut().map_or(Ok(()), |s| s.rest(&self.document, self.path.as_deref()))
    }

    fn called(&mut self, call: Call) {
        match call {
            Call::Tool(Event::Edit { ops, reply, .. }) if self.opens_microphone(&ops) => {
                let _ = reply.send(Err("only the person opens the microphone: `rec` and `monitor` are theirs. Nothing was changed".into()));
            }
            Call::Tool(Event::Edit { summary, ops, reply }) => {
                let result = self.document.edit(&summary, &ops);
                if result.is_ok() {
                    self.notice = Some(summary);
                }
                let _ = reply.send(result);
            }
            Call::Tool(Event::Take { take, reply }) => {
                let _ = reply.send(self.document.add_take(take));
            }
            Call::Tool(Event::Snapshot(reply)) => {
                let _ = reply.send((self.project().clone(), self.document.takes().clone()));
            }
            Call::Song(reply) => {
                self.gather(true);
                let _ = reply.send((self.project().whole().into_owned(), self.document.takes().clone()));
            }
            Call::Do(what, reply) => {
                let _ = reply.send(self.does(what));
            }
            Call::Rest(reply) => {
                if let Some(Err(e)) = self.safe.as_mut().map(|s| s.rest(&self.document, self.path.as_deref())) {
                    eprintln!("{e}");
                }
                let _ = reply.send(());
            }
        }
    }

    fn opens_microphone(&self, ops: &[Op]) -> bool {
        let open = |p: &Project| p.modules.iter().filter(|m| m.kind == "audio").flat_map(|m| ["rec", "monitor"].map(|k| (m.id.clone(), k))).filter(|(id, k)| on(p, id, k)).collect::<Vec<_>>();
        let mut then = self.project().clone();
        // if it cannot be, that is told by who does it
        then.apply(ops).is_ok() && {
            let before = open(self.project());
            open(&then).iter().any(|o| !before.contains(o))
        }
    }

    fn does(&mut self, what: What) -> Answer {
        if self.audio.controller.recording() {
            return Err("the person is recording now: wait until they end".into());
        }
        let step = |project: &Project, bar: f32| {
            let (bar, bars) = (bar.clamp(1.0, 5000.0) - 1.0, project.bars());
            let (from, to) = (bars.step(bar as i64), bars.step(bar as i64 + 1));
            (from + (to - from) * bar.fract() as f64) as f32
        };
        match what {
            What::Play(_) if self.audio.controller.following() => Err("the song follows the clock of another machine, which is the one that starts it".into()),
            What::Play(from) => {
                if let Some(bar) = from {
                    self.audio.controller.seek(step(self.project(), bar));
                }
                self.audio.controller.play();
                Ok("It plays.".into())
            }
            What::Stop => {
                if self.playing() {
                    self.audio.controller.stop();
                }
                Ok("It is stopped.".into())
            }
            What::Undo | What::Redo => {
                let back = matches!(what, What::Undo);
                let label = if back { self.document.undo_label() } else { self.document.redo_label() }.map(str::to_string);
                let label = label.ok_or(if back { "there is nothing to undo" } else { "there is nothing to do again" })?;
                if back { self.document.undo() } else { self.document.redo() }
                Ok(format!("{}: {label}", if back { "Undone" } else { "Done again" }))
            }
            What::Open(_) if self.document.dirty => Err("the song that is open has changes that are not saved: save it first, or ask the person".into()),
            What::Open(None) => {
                self.replace(Project::fresh(), Takes::new(), None);
                Ok("A new song, without a file yet.".into())
            }
            What::Open(Some(path)) => {
                let (project, takes) = load(&path)?;
                if self.keep {
                    remember(&path);
                }
                let said = format!("Open: {}", path.display());
                self.replace(project, takes, Some(path));
                Ok(said)
            }
            What::Save(path, over) => {
                let path = path.or_else(|| self.path.clone()).ok_or("it has no file yet: give a path")?;
                if path.extension().is_none_or(|e| !e.eq_ignore_ascii_case("prodigee")) {
                    return Err("the path has to end in .prodigee".into());
                }
                if !over && path.exists() && self.path.as_ref() != Some(&path) {
                    return Err(format!("{} already exists. Choose another, or say `overwrite` if the person wants that", path.display()));
                }
                self.save_in(path)
            }
            What::Import(paths, track, bar) => {
                if !track.is_empty() && self.project().module(&track).is_none_or(|m| m.spec().track != Track::Audio) {
                    return Err(format!("`{track}` is not an audio track"));
                }
                let before: Vec<String> = self.project().modules.iter().map(|m| m.id.clone()).collect();
                let from = step(self.project(), bar.unwrap_or(1.0));
                self.notice = None;
                let known: Vec<_> = paths.iter().filter(|p| p.extension().is_none_or(|e| !e.eq_ignore_ascii_case("prodigee"))).cloned().collect();
                if known.len() < paths.len() {
                    return Err("a song is opened, and not imported".into());
                }
                self.bring_in(known, Some(&track), Some(from));
                let new: Vec<_> = self.project().modules.iter().map(|m| m.id.as_str()).filter(|id| !before.iter().any(|b| b == id)).collect();
                match &self.notice {
                    Some(e) => Err(format!("{e}. New modules: {}", new.join(", "))),
                    None => Ok(format!("Done. New modules: {}", if new.is_empty() { "none".into() } else { new.join(", ") })),
                }
            }
        }
    }

    fn keep_template(&mut self) {
        let Some(folder) = template_folder() else { return };
        let _ = std::fs::create_dir_all(&folder);
        let Some(path) = self.dialog().and_then(|d| d.add_filter("prodigee", &["prodigee"]).set_directory(&folder).set_file_name("template.prodigee").save_file()) else { return };
        self.gather(true);
        let done = file::save(self.project(), self.document.takes()).and_then(|data| std::fs::write(&path, data).map_err(|e| e.to_string()));
        self.notice = Some(done.map_or_else(|e| format!("{}: {e}", path.display()), |()| "Kept: it is in File, New from".into()));
    }

    /// Asks for what the song has to be sung, and lets it be heard when it is.
    fn sing(&mut self, ctx: &Context) {
        if let Some(done) = self.voices.as_ref().and_then(|v| v.over.try_recv().ok()) {
            self.voices = None;
            self.notice = Some(done.map_or_else(|e| format!("The voices: {e}"), |()| "The voices are in this computer: the song is being sung".into()));
            self.choir.again();
        }
        if self.choir.follow(self.document.project()) {
            self.audio.controller.renew();
        }
        if let Some(e) = self.choir.said() {
            self.notice = Some(format!("It cannot be sung: {e}"));
        }
        let (all, left) = self.choir.left();
        let comes = self.voices.as_ref().map(|v| f32::from_bits(v.done.load(Relaxed)));
        screen::singer::State { here: fetch::here(), comes, all, left, rough: self.choir.rough() }.put(ctx);
    }

    /// Only when the person asks for it: it is large, and comes from another place.
    fn bring_voices(&mut self, ctx: &Context) {
        if self.voices.is_some() {
            return;
        }
        let (done, stop) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let (sender, over) = channel();
        let (told, asked, ctx) = (done.clone(), stop.clone(), ctx.clone());
        std::thread::spawn(move || {
            let last = AtomicU32::new(0);
            let _ = sender.send(fetch::fetch(&|x| {
                told.store(x.to_bits(), Relaxed);
                let part = (x * 500.0) as u32;
                if last.swap(part, Relaxed) != part {
                    ctx.request_repaint();
                }
                !asked.load(Relaxed)
            }));
            ctx.request_repaint();
        });
        self.voices = Some(Voices { done, stop, over });
    }

    fn export(&mut self, ctx: &Context, how: Choices, stems: bool) {
        let name = self.name().unwrap_or("song".into());
        let path = self.dialog().and_then(|d| if stems { d.pick_folder() } else { d.add_filter(how.ending().to_uppercase(), &[how.ending()]).set_file_name(format!("{name}.{}", how.ending())).save_file() });
        let Some(path) = path else { return };
        self.gather(true);
        let (sender, receiver) = channel();
        let (project, takes, ctx) = (self.project().whole().into_owned(), self.document.takes().clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = sender.send(if stems { export::stems(&project, &takes, &path, &how) } else { export::mix(&project, &takes, &path, &how) });
            ctx.request_repaint();
        });
        self.export = Some(receiver);
        self.notice = Some("Exporting…".into());
    }

    fn import(&mut self) {
        let endings: Vec<_> = sounds::endings().into_iter().chain(["mid", "midi"]).collect();
        let paths = self.dialog().and_then(|d| d.add_filter("Sound and MIDI", &endings).pick_files()).unwrap_or_default();
        self.bring_in(paths, None, None);
    }

    /// Files from outside: songs are opened, patches are added, and the rest goes
    /// to its tracks: several sounds start together, each in its own.
    pub fn bring_in(&mut self, paths: Vec<PathBuf>, mut track: Option<&str>, step: Option<f32>) {
        let step = Some(step.unwrap_or(self.audio.controller.step()));
        for path in paths {
            let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ending == "prodigee" {
                return self.open_file(path);
            }
            let name = path.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let read = std::fs::read(&path).map_err(|e| e.to_string());
            let done = read.and_then(|data| if ending == "prodpatch" { self.bring_file(&data) } else { self.import_at(&data, &name, track, step) });
            match done {
                // the next one would erase it: it gets a new track
                Ok(()) if sounds::endings().contains(&ending.as_str()) => track = Some(""),
                Ok(()) => {}
                Err(e) => self.notice = Some(format!("{}: {e}", path.display())),
            }
        }
    }

    pub fn import_file(&mut self, data: &[u8]) -> Result<(), String> {
        self.import_at(data, "", None, None)
    }

    /// A sound goes to an audio track, and a MIDI file to new instruments. Where
    /// the song is, if no other place is said.
    pub fn import_at(&mut self, data: &[u8], name: &str, track: Option<&str>, step: Option<f32>) -> Result<(), String> {
        let step = step.unwrap_or(self.audio.controller.step());
        if !data.starts_with(b"MThd") {
            self.import_take(sounds::read(data)?, name, track, step);
            return Ok(());
        }
        let song = smf::read(data)?;
        let ops = self.project().ops_to_import(&song, if self.project().end() == 0.0 { 0.0 } else { self.project().bars().nearest(step as f64) as f32 });
        if ops.is_empty() {
            return Err("it has no notes".into());
        }
        self.edit("Import MIDI", &ops);
        Ok(())
    }

    fn export_room(&mut self, ctx: &Context, atmos: bool) {
        let name = if atmos { "song_atmos.wav" } else { "song_surround.wav" };
        let Some(path) = self.dialog().and_then(|d| d.add_filter("WAV", &["wav"]).set_file_name(name).save_file()) else { return };
        self.gather(true);
        let (sender, receiver) = channel();
        let (project, takes, ctx) = (self.project().whole().into_owned(), self.document.takes().clone(), ctx.clone());
        std::thread::spawn(move || {
            let done = choir::all(&project, &|_| true).and_then(|()| if atmos { immersive::atmos(&project, &takes, &path) } else { immersive::speakers(&project, &takes, &path) });
            let _ = sender.send(done.map(|d| {
                let down = if d.down_db > 0.05 { format!(", turned down {:.1} dB so that nothing clips", d.down_db) } else { String::new() };
                format!("Exported: {} tracks, {:.1} LUFS, peak {:.1} dB{down}{}", d.tracks, d.lufs, d.peak_db, if atmos && d.lufs > -18.0 { ". For Atmos -18 is the most that is asked for" } else { "" })
            }));
            ctx.request_repaint();
        });
        self.export = Some(receiver);
        self.notice = Some("Exporting…".into());
    }

    fn keep_patch(&mut self, id: &str) {
        let Some(path) = self.dialog().and_then(|d| d.add_filter("Patch", &["prodpatch"]).set_file_name(format!("{id}.prodpatch")).save_file()) else { return };
        self.gather(true);
        let done = file::save(&self.project().part(id), self.document.takes()).and_then(|data| std::fs::write(&path, data).map_err(|e| e.to_string()));
        self.notice = Some(done.map_or_else(|e| format!("Not kept: {}: {e}", path.display()), |()| format!("{id} is kept in {}", path.display())));
    }

    fn bring(&mut self) {
        let Some(path) = self.dialog().and_then(|d| d.add_filter("Patches and songs", &["prodpatch", "prodigee"]).pick_file()) else { return };
        if let Err(e) = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|data| self.bring_file(&data)) {
            self.notice = Some(format!("{}: {e}", path.display()));
        }
    }

    pub fn bring_file(&mut self, data: &[u8]) -> Result<(), String> {
        let (part, takes) = file::load(data)?;
        // the blocks of another song come written in its tracks
        let mut part = part.heard().into_owned();
        // those of the library are the same ones here
        let own = takes.iter().filter(|(name, _)| !name.starts_with(library::MARK));
        let new: HashMap<String, String> = own.map(|(name, take)| (name.clone(), self.document.add_take(Take::new(take.sr, take.left.to_vec(), take.right.to_vec())))).collect();
        let change = |name: &mut String| {
            if let Some(new) = new.get(name) {
                name.clone_from(new);
            }
        };
        for m in &mut part.modules {
            m.sample.iter_mut().for_each(change);
            m.zones.iter_mut().for_each(|z| change(&mut z.take));
            for c in &mut m.clips {
                if let Content::Audio(sound) = &mut c.content {
                    change(&mut sound.take);
                    sound.versions.iter_mut().for_each(|v| change(&mut v.take));
                    if let Some(shape) = &mut sound.shape {
                        change(&mut shape.take);
                    }
                }
            }
        }
        let (mut ops, _) = self.project().ops_to_bring(&part);
        if ops.is_empty() {
            return Err("there is nothing in it".into());
        }
        ops.push(Op::Move { id: OUT.into(), index: usize::MAX });
        self.edit("Bring a patch", &ops);
        Ok(())
    }

    fn export_midi(&mut self) {
        let Some(path) = self.dialog().and_then(|d| d.add_filter("MIDI", &["mid"]).set_file_name("song.mid").save_file()) else { return };
        self.notice = Some(std::fs::write(&path, smf::write(&self.project().whole())).map_or_else(|e| format!("Not exported: {}: {e}", path.display()), |()| "Exported".into()));
    }

    /// Makes in another thread the sound of a clip with its notes where they were
    /// taken. Only the last one that is asked for counts.
    fn reshape(&mut self, ctx: &Context, id: &str, n: u32, new: Shape, melody: Arc<Melody>) {
        self.shaping = None;
        let Some(Content::Audio(old)) = self.project().module(id).and_then(|m| m.clip(n)).map(|c| c.content.clone()) else { return self.sequencer.tuner.done() };
        let source = old.shape.as_ref().map_or(&old.take, |s| &s.take);
        let Some(take) = self.document.takes().get(source).filter(|_| *source == new.take).cloned() else { return self.sequencer.tuner.done() };
        if !new.changed() {
            // it is the one that was recorded, but the cuts between its notes stay
            let sound = Sound { take: new.take.clone(), shape: Some(Box::new(new)), ..old };
            return self.keep_shape(id, n, sound);
        }
        let (sender, receiver) = channel();
        let (ctx, id, view) = (ctx.clone(), id.to_string(), self.document.view());
        std::thread::spawn(move || {
            let take = take.shaped(&melody, &new);
            let _ = sender.send(Shaped { view, id, clip: n, old, new, take });
            ctx.request_repaint();
        });
        self.shaping = Some(receiver);
    }

    fn keep_shape(&mut self, id: &str, n: u32, sound: Sound) {
        self.edit(&format!("Notes of a clip of {id}"), &[Op::Clip { id: id.into(), clip: n, start: None, len: None, cycle: None, notes: None, audio: Some(sound) }]);
        self.sequencer.tuner.done();
    }

    /// Makes in another thread the new sound of a clip, which takes its place.
    pub fn rework(&mut self, ctx: &Context, id: &str, n: u32, what: Rework) {
        let project = self.project();
        let Some(clip) = project.module(id).and_then(|m| m.clip(n)) else { return };
        let Content::Audio(sound) = &clip.content else { return };
        let Some(take) = self.document.takes().get(&sound.take).cloned() else { return };
        let time = project.time();
        let long = time.seconds((clip.start + clip.inside()) as f64) - time.seconds(clip.start as f64);
        let from = (sound.offset * take.sr) as usize;
        let to = (from + (long * take.sr as f64).round() as usize).min(take.left.len());
        let bpm = time.bpm(clip.start as f64) as f32;
        let (sender, receiver) = channel();
        let old = (sound.clone(), clip.start, clip.len);
        let (ctx, id, view) = (ctx.clone(), id.to_string(), self.document.view());
        self.notice = Some("Working on the sound…".into());
        std::thread::spawn(move || {
            let part = Take::new(take.sr, take.left[from.min(to)..to].to_vec(), take.right[from.min(to)..to].to_vec());
            let (times, new) = match what {
                Rework::Stretch(times, semitones) => (times, part.stretched(times, semitones)),
                Rework::Fit => {
                    let times = (part.tempo(bpm) / bpm) as f64;
                    (times, part.stretched(times, 0.0))
                }
                Rework::Reverse => (1.0, part.reversed()),
                Rework::Normalize => (1.0, part.normalized(-0.3)),
            };
            let _ = sender.send(Reworked { view, id, clip: n, old, take: new, times: times as f32 });
            ctx.request_repaint();
        });
        self.rework = Some(receiver);
    }

    fn keep_rework(&mut self, Reworked { id, clip: n, old: (old, start, len), take, times, .. }: Reworked) {
        // it can be another one by now
        let clip = self.project().module(&id).and_then(|m| m.clip(n)).filter(|c| (c.start, c.len) == (start, len) && c.content == Content::Audio(old.clone())).cloned();
        let Some(clip) = clip else { return self.notice = Some("The clip changed in the meantime, so it is left as it is".into()) };
        let sound = Sound { take: self.document.add_take(take), offset: 0.0, versions: Vec::new(), shape: None, ..old };
        self.edit(&format!("Sound of a clip of {id}"), &[Op::Clip { id: id.clone(), clip: n, start: None, len: Some(clip.len * times), cycle: clip.cycle.map(|c| c * times), notes: None, audio: Some(sound) }]);
        self.notice = None;
    }

    /// A sound of the library, read in another thread, in a module or in a new one.
    pub fn library(&mut self, ctx: &Context, id: Option<String>, sound: &'static str) {
        let Ok(known) = library::sound(sound) else { return };
        let (sender, receiver) = channel();
        let ctx = ctx.clone();
        let ops = match &id {
            Some(id) => vec![Op::Library { id: id.clone(), sound: sound.into() }],
            None => library::ops_to_add(self.project(), known),
        };
        let names = library::ahead(self.project(), &ops);
        std::thread::spawn(move || {
            let _ = sender.send(library::load(&names));
            ctx.request_repaint();
        });
        self.notice = Some(format!("Reading {}…", known.title));
        self.reading = Some((id, sound, receiver));
    }

    fn keep_library(&mut self, id: Option<String>, sound: &'static str, takes: Vec<(String, Arc<Take>)>) {
        let Ok(known) = library::sound(sound) else { return };
        self.notice = takes.is_empty().then(|| format!("The recordings of {} are not in the library", known.title));
        self.document.lend(takes);
        let mut ops = match &id {
            Some(id) => vec![Op::Library { id: id.clone(), sound: sound.into() }],
            // the place can be taken since then
            None => library::ops_to_add(self.project(), known),
        };
        if id.is_none() {
            ops.push(Op::Move { id: OUT.into(), index: usize::MAX });
        }
        self.edit(&id.map_or_else(|| format!("Add {}", known.title), |id| format!("{} in {id}", known.title)), &ops);
    }

    fn sample(&mut self, id: &str, paths: Vec<PathBuf>, part: usize) {
        let many = self.project().module(id).is_some_and(|m| m.spec().zones > 0);
        let paths = if paths.is_empty() {
            let Some(dialog) = self.dialog().map(|d| d.add_filter("Sound", &sounds::endings())) else { return };
            if many { dialog.pick_files().unwrap_or_default() } else { dialog.pick_file().into_iter().collect() }
        } else {
            paths
        };
        let mut takes = Vec::new();
        for path in paths {
            let name = path.file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|data| sounds::read(&data)) {
                Ok(take) => takes.push((name, take)),
                Err(e) => return self.notice = Some(format!("{}: {e}", path.display())),
            }
        }
        if many {
            self.load_samples(id, takes, part);
        } else if let Some((name, take)) = takes.into_iter().next() {
            self.load_sample(id, &name, take);
        }
    }

    /// Adds samples to a module that plays many.
    pub fn load_samples(&mut self, id: &str, takes: Vec<(String, Take)>, part: usize) {
        let names: Vec<String> = takes.into_iter().filter(|(_, t)| !t.left.is_empty()).map(|(name, take)| self.document.add_sample(&name, take)).collect();
        let Some(module) = self.project().module(id).filter(|_| !names.is_empty()) else { return };
        let ops = crate::screen::samples::ops_to_add(module, self.document.takes(), &names, part);
        self.edit(&format!("Samples of {id}"), &ops);
    }

    /// Gives it to a sampler, in tune if its pitch can be heard, and turns an
    /// oscillator to it if none was.
    pub fn load_sample(&mut self, id: &str, name: &str, take: Take) {
        if take.left.is_empty() {
            self.notice = Some(format!("{name} is empty"));
            return;
        }
        let pitch = take.pitch();
        let take = self.document.add_sample(name, take);
        let mut ops = vec![Op::Sample { id: id.into(), take: Some(take.clone()) }];
        ops.push(Op::set(id, "root", pitch.unwrap_or(60.0)));
        let plays = |key: &str| self.project().module(id).and_then(|m| Some(m.spec().param(key)?.show(*m.params.get(key)?))).is_some_and(|e| e == "sample" || e == "grains");
        if !plays("a_engine") && !plays("b_engine") {
            ops.push(Op::Set { id: id.into(), params: [("a_engine".to_string(), Value::Name("sample".into())), ("a_shape".to_string(), Value::Number(0.0))].into() });
        }
        self.edit(&format!("Sample {take}"), &ops);
        self.notice = Some(pitch.map_or_else(|| format!("{take}: no clear pitch, so it sounds as it is at C4"), |p| format!("{take}: its pitch is {}", note_name(p))));
    }

    /// Puts it in that audio track, in the chosen one or in a new one.
    pub fn import_take(&mut self, take: Take, name: &str, track: Option<&str>, step: f32) {
        let audio = |id: &str| self.project().module(id).filter(|m| m.spec().track == Track::Audio).map(|m| m.id.clone());
        let known = match track {
            Some(id) => audio(id),
            None => self.sequencer.selected.as_ref().and_then(|(id, _)| audio(id)).or_else(|| self.project().modules.iter().find(|m| m.spec().track == Track::Audio).map(|m| m.id.clone())),
        };
        let track = known.or_else(|| {
            let before: Vec<String> = self.project().modules.iter().map(|m| m.id.clone()).collect();
            self.add("audio");
            self.project().modules.iter().find(|m| m.kind == "audio" && !before.contains(&m.id)).map(|m| m.id.clone())
        });
        let Some(track) = track else { return };
        self.place(vec![(track, take)], step, 0.0, name);
    }

    /// Each take in its track, over what there was.
    fn place(&mut self, takes: Vec<(String, Take)>, start: f32, offset: f32, name: &str) {
        let mut ops = Vec::new();
        for (id, take) in takes {
            let len = self.project().steps_of(start, take.seconds() - offset);
            if len < 0.25 {
                self.notice = Some("Too short: nothing was kept".into());
                continue;
            }
            let clear = self.project().ops_to_clear(&id, start, start + len);
            // after those that are made by the cuts
            let made = clear.iter().filter_map(|op| if let Op::Clip { clip, .. } = op { Some(clip + 1) } else { None });
            let clip = made.chain(self.project().module(&id).map(|m| m.free_clip())).max().unwrap_or(1);
            ops.extend(clear);
            let sound = Sound::new(&self.document.add_take(take), offset);
            ops.push(Op::Clip { id: id.clone(), clip, start: Some(start), len: Some(len), cycle: None, notes: None, audio: Some(sound) });
            if !name.is_empty() {
                ops.push(Op::Mark { id: id.clone(), clip, name: Some(name.into()), color: None, mute: None });
            }
            self.sequencer.selected = Some((id, clip));
        }
        if !ops.is_empty() {
            self.edit(if name.is_empty() { "Record" } else { "Import" }, &ops);
        }
    }

    /// What a module gives by itself, before the desk, to a new audio track.
    fn bounce(&mut self, ctx: &Context, id: &str) {
        let (sender, receiver) = channel();
        let (project, takes, ctx, id, sr, view) = (self.project().clone(), self.document.takes().clone(), ctx.clone(), id.to_string(), self.audio.controller.sr, self.document.view());
        self.notice = Some(format!("Turning {id} into audio…"));
        std::thread::spawn(move || {
            let _ = choir::all(&project, &|_| true);
            let mut render = analysis::render(&project, &takes, sr as f64, 0.0, project.end(), 2.5, &[&id]);
            if let Some([l, r]) = render.tracks.remove(&id) {
                let _ = sender.send((view, id, Take::of(sr as f64, &l, &r)));
            }
            ctx.request_repaint();
        });
        self.bounce = Some(receiver);
    }

    /// Listens to the song in another thread to find the bands.
    fn match_tone(&mut self, ctx: &Context, id: String, reference: String) {
        let (sender, receiver) = channel();
        let (project, takes, ctx) = (self.project().clone(), self.document.takes().clone(), ctx.clone());
        self.notice = Some(format!("Listening to {reference}…"));
        std::thread::spawn(move || {
            let ops = ops_to_match(&project, &takes, &id, &reference, 8);
            let _ = sender.send((format!("Give {id} the balance of {reference}"), ops));
            ctx.request_repaint();
        });
        self.matching = Some(receiver);
    }

    /// Finds in another thread the key, the chords and the tempo of a clip of
    /// sound, or of the whole song.
    fn hear(&mut self, ctx: &Context, of: Option<(String, u32)>) {
        let project = self.project().clone();
        let start = of.as_ref().and_then(|(id, n)| project.module(id)?.clip(*n)).map_or(0.0, |c| c.start);
        let (sender, receiver) = channel();
        let (takes, ctx) = (self.document.takes().clone(), ctx.clone());
        self.notice = Some("Listening…".into());
        std::thread::spawn(move || {
            use prodigee_core::hearing::Hearing;
            let heard = match &of {
                Some((id, clip)) => Hearing::of_clip(&project, &takes, id, *clip),
                None => Ok(Hearing::of_song(&project, &takes, 0.0, project.end())),
            };
            let _ = sender.send(heard.map(|heard| Known { of, start, heard }));
            ctx.request_repaint();
        });
        self.hearing = Some(receiver);
    }

    /// What was heard, and what can be done with it.
    fn known_window(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let Some(known) = &self.known else { return };
        let project = self.document.project();
        let h = &known.heard;
        let title = known.of.as_ref().map_or("What is heard in the song".to_string(), |(id, _)| format!("What is heard in {id}"));
        let mut open = true;
        Window::new(title).id(Id::unique("what is heard")).open(&mut open).collapsible(false).resizable(false).default_width(420.0).show(ctx, |ui| {
            let say = |ui: &mut Ui, name: &str, big: String, small: String| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).size(10.0).color(hue::dim()));
                    ui.label(RichText::new(big).size(22.0).color(hue::lit()));
                    ui.label(RichText::new(small).size(10.0).color(hue::dim()));
                });
            };
            ui.horizontal(|ui| {
                say(ui, "Key", h.key.map_or("none".into(), |k| k.name()), h.key.map_or(String::new(), |k| format!("{}or {}", if k.sure < 0.25 { "not sure, " } else { "" }, k.relative().name())));
                ui.add_space(24.0);
                say(ui, "Tempo", h.bpm.map_or("free".into(), |b| format!("{b:.1}")), h.bpm.map_or(String::new(), |b| format!("{}or {:.1}", if h.steady < 0.3 { "not sure, " } else { "" }, if b > 110.0 { b / 2.0 } else { b * 2.0 })));
                ui.add_space(24.0);
                say(ui, "Tuning", format!("{:+.0}", h.cents), "cents".into());
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Chords").size(10.0).color(hue::dim()));
            ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if h.chords.is_empty() {
                        ui.label(RichText::new("None is clear").color(hue::dim()));
                    }
                    for c in &h.chords {
                        ui.add(Label::new(RichText::new(c.name()).size(14.0).color(hue::ink()))).on_hover_text(format!("From {:.1} to {:.1} s", c.from, c.to));
                        ui.add_space(4.0);
                    }
                });
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(bpm) = h.bpm {
                    if known.of.is_some() && ui.button("The song at this tempo").on_hover_text("What was recorded at another one keeps its own").clicked() {
                        actions.push(Action::Edit(format!("Tempo of {bpm:.1}"), vec![Op::Tempo { bpm: (bpm * 100.0).round() / 100.0 }]));
                    }
                    if let Some((id, clip)) = &known.of {
                        // the nearest way: twice or half as fast is the same tempo
                        let song = project.time().bpm(known.start as f64) as f32;
                        let times = (-2..=2).map(|k| bpm / song * (k as f32).exp2()).min_by(|a, b| a.log2().abs().total_cmp(&b.log2().abs())).unwrap_or(1.0);
                        if (times - 1.0).abs() > 1e-3 && ui.button(format!("This clip at {song:.1}")).on_hover_text("It lasts more or less, with the same pitch").clicked() {
                            actions.push(Action::Rework(id.clone(), *clip, crate::sequencer::Rework::Stretch(times as f64, 0.0)));
                        }
                    }
                }
                if let Some(key) = h.key {
                    let ops = prodigee_core::hearing::ops_to_key(project, key);
                    if ui.add_enabled(!ops.is_empty(), Button::new("Players in this key")).on_hover_text("All those that go before an instrument and follow a scale").clicked() {
                        actions.push(Action::Edit(format!("Everything in {}", key.name()), ops));
                    }
                }
                if !h.chords.is_empty() && ui.button("The chords in a new track").on_hover_text("Written, to be played by any instrument").clicked() {
                    let ops = h.ops_to_write(project, known.start);
                    actions.push(Action::Edit("Chords that were heard".into(), ops));
                }
            });
        });
        if !open {
            self.known = None;
        }
    }

    /// Listens to the song in another thread to set the end of its chain.
    fn finish(&mut self, ctx: &Context, id: String, lufs: f32) {
        let (sender, receiver) = channel();
        let (project, takes, ctx) = (self.project().clone(), self.document.takes().clone(), ctx.clone());
        self.notice = Some("Listening to the song…".into());
        std::thread::spawn(move || {
            let ops = prodigee_core::modules::finisher::ops_to_finish(&project, &takes, &id, lufs as f64);
            let _ = sender.send((format!("Finish the song at {lufs} LUFS"), ops));
            ctx.request_repaint();
        });
        self.matching = Some(receiver);
    }

    fn keep_bounce(&mut self, id: &str, take: Take) {
        let mut ops = self.project().ops_to_add("audio");
        ops.push(Op::Move { id: OUT.into(), index: usize::MAX });
        let Some(Op::Add { id: track, .. }) = ops.first().cloned() else { return };
        let len = self.project().steps_of(0.0, take.seconds());
        let sound = Sound::new(&self.document.add_take(take), 0.0);
        ops.push(Op::Clip { id: track.clone(), clip: 1, start: Some(0.0), len: Some(len), cycle: None, notes: None, audio: Some(sound) });
        self.edit(&format!("Turn {id} into audio"), &ops);
        self.notice = Some(format!("{id} is now also in {track}: mute one of them"));
    }

    /// Puts in the clips the notes that the song has already left behind: before,
    /// it would play them again over the finger.
    fn write_played(&mut self) {
        let recording = self.audio.controller.recording();
        self.played.extend(self.audio.controller.performed());
        let (step, grid) = (self.audio.controller.step(), self.piano.grid());
        let mut ready = Vec::new();
        self.played.retain(|(id, p)| {
            let p = Played { start: quantize(p.start, grid), ..*p };
            let past = !recording || step > p.start + 0.5 || step < p.start - 4.0;
            if past {
                ready.push((id.clone(), p));
            }
            !past
        });
        if ready.is_empty() {
            return;
        }
        let made = &mut self.made;
        let done = self.document.within(self.recorded_in, |document| ready.into_iter().try_for_each(|(id, p)| {
            let ops = document.project().ops_to_play(&id, &[p], made);
            document.drag("Record notes", &ops)
        }));
        if let Err(e) = done {
            self.notice = Some(e);
        }
    }

    fn armed(&self) -> Vec<String> {
        self.project().modules.iter().filter(|m| m.kind == "audio" && on(self.project(), &m.id, "rec")).map(|m| m.id.clone()).collect()
    }

    fn keep(&mut self, recorded: &Recorded, tracks: Vec<String>) {
        let mut ops = Vec::new();
        self.go_back_to(self.recorded_in);
        for id in tracks {
            let input = self.project().module(&id).and_then(|m| m.params.get("input").copied()).unwrap_or(0.0);
            let Some(part) = recorded.of(&id).filter(|p| p.seconds() > 0.0) else { continue };
            match self.document.ops_to_record(&id, part.take(input), recorded.start, part.delay, &part.turns) {
                Ok((clip, new)) => {
                    ops.extend(new);
                    self.sequencer.selected = Some((id, clip));
                }
                Err(e) => self.notice = Some(e),
            }
        }
        if !ops.is_empty() {
            self.edit("Record", &ops);
        }
    }

    /// The sound engine stops, and another one starts where the song was: nothing
    /// is left sounding. `again`: if it was playing, it goes on.
    fn restart(&mut self, again: bool) {
        let (playing, step, click) = (self.audio.controller.playing(), self.audio.controller.step(), self.audio.controller.click);
        // what was being recorded is not lost with the device
        if self.audio.controller.recording() {
            self.audio.controller.punch_out();
        }
        self.piano.silence(&mut self.audio.controller);
        let cut = self.audio.controller.cut();
        self.write_played();
        let choice = self.audio.choice.clone();
        let level = self.audio.controller.click_level;
        self.audio.end();
        self.audio = audio::start(self.document.project(), self.document.takes(), &choice);
        self.midi.attach(&mut self.audio.controller);
        self.audio.controller.seek(step);
        self.audio.controller.set_click(click);
        self.audio.controller.set_click_level(level);
        if again && playing && cut.is_none() {
            self.audio.controller.play();
        }
        self.notice = self.audio.problem.clone();
        if let Some(recorded) = cut {
            self.keep(&recorded, self.armed());
        }
    }

    fn reset(&mut self) {
        self.restart(false);
        if self.notice.is_none() {
            self.notice = Some("The sound engine started again".into());
        }
    }

    fn toggle_play(&mut self) {
        if self.audio.controller.following() && !self.audio.controller.playing() {
            self.notice = Some("The song follows a clock: it starts when the other machine does (Audio menu)".into());
        }
        if self.audio.controller.playing() {
            self.audio.controller.stop();
        } else {
            self.audio.controller.play();
        }
    }

    fn toggle_record(&mut self) {
        if self.audio.controller.recording() {
            self.audio.controller.punch_out();
        } else {
            let mut sounds: Vec<Source> = self.armed().into_iter().map(|id| self.project().cable_to(&id, "in").is_some().then_some(id)).collect();
            sounds.sort();
            sounds.dedup();
            let audio = !sounds.is_empty();
            let waits = self.audio.controller.following() && !self.audio.controller.playing();
            let track = self.sequencer.track(self.document.project()).map(|m| m.id.clone());
            if !audio && track.is_none() {
                self.notice = Some("To record, choose the track of an instrument, or turn on the R of an audio track".into());
                return;
            }
            if !audio && !self.piano.open && self.midi.names.is_empty() {
                self.piano.toggle(&mut self.audio.controller);
            }
            self.notice = Some(match track {
                Some(track) if !audio => format!("Recording what you play in {track}"),
                _ => "Recording".into(),
            });
            if waits {
                self.notice = Some("It records as soon as the other machine starts".into());
            }
            self.document.seal();
            self.made.clear();
            self.recorded_in = self.document.view();
            // it is also written to files while it sounds
            if audio && let Some(safe) = &mut self.safe {
                match safe.begin(&self.document, self.path.as_deref()) {
                    Ok(files) => self.audio.controller.aside = Some(files),
                    Err(e) => self.notice = Some(e),
                }
            }
            let bar = self.project().bars().meter(self.audio.controller.step() as f64).bar() as f32;
            self.audio.controller.record(if self.count_in { bar * self.count as f32 } else { 0.0 }, &sounds);
        }
    }

    fn toggle_loop(&mut self) {
        let l = self.project().looping;
        self.edit("Loop", &[Op::Loop { on: !l.on, start: l.start, end: l.end }]);
    }

    /// The track that a module is part of is the chosen one, if it has one.
    fn choose_that_of(&mut self, id: &str) {
        if let Some(track) = self.project().track_of(id, self.sequencer.chosen.as_deref()).map(|m| m.id.clone()) {
            self.sequencer.chosen = Some(track);
        }
    }

    /// The name of where an effect that is added goes.
    fn target(&self) -> Option<String> {
        if self.to_master { Some(OUT.into()) } else { self.sequencer.chosen.clone().filter(|id| self.project().channel_of(id).is_some()) }
    }

    /// An effect in a send of the desk. The channel that asked for it begins to send,
    /// if it did not, so that it is heard.
    fn share(&mut self, kind: &str, n: usize, channel: Option<String>) {
        let mut ops = self.project().ops_to_share(kind, n);
        let Some(Op::Add { id, .. }) = ops.first().cloned() else { return };
        let key = format!("send{n}");
        let mut said = format!("{id} is in send {n}, and comes back in return {n}");
        if let Some(module) = channel.as_ref().and_then(|c| self.project().module(c))
            && let Some(p) = module.spec().param(&key)
            && module.get(p) <= p.min
        {
            ops.push(Op::set(&module.id, &key, -12.0));
            said += &format!(". {} sends -12 dB to it", module.id);
        }
        self.new_plugin = catalog::spec(kind).and_then(|s| s.plugin).map(|_| id.clone());
        self.notice = Some(said);
        self.edit(&format!("{id} in send {n}"), &ops);
    }

    fn add(&mut self, kind: &str) {
        let spec = catalog::spec(kind);
        let player = spec.is_some_and(|s| s.player());
        let name = spec.map_or(kind, |s| if s.plugin.is_some() { s.title } else { s.kind });
        let target = if player { self.sequencer.track(self.project()).map(|m| m.id.clone()) } else { self.target() };
        // an effect goes to the track that is chosen, already plugged in
        if let Some(track) = target {
            let ops = self.project().ops_to_insert(kind, &track);
            if let Some(Op::Add { id, .. }) = ops.first() {
                self.notice = Some(if player { format!("{id} plays {track}") } else if track == OUT { format!("{id} is in the master, after its compressor") } else { format!("{id} is in {track}, before the desk") });
                self.new_plugin = spec.and_then(|s| s.plugin).map(|_| id.clone());
                self.rack.bring = Some(id.clone());
                self.edit(&format!("Add {name} to {track}"), &ops);
                return;
            }
        }
        let mut ops = self.project().ops_to_add(kind);
        // the output likes to be the last one
        ops.push(Op::Move { id: OUT.into(), index: usize::MAX });
        if let Some(Op::Add { id, .. }) = ops.first().filter(|_| spec.is_some_and(|s| s.plugin.is_some())) {
            self.new_plugin = Some(id.clone());
        }
        // the voices that it makes are those of the track that is chosen, and they
        // have a channel of their own
        if kind == "harmony"
            && let Some(Op::Add { id, .. }) = ops.first()
            && let Some(channel) = self.target().filter(|t| t != OUT).and_then(|t| self.project().channel_of(&t).map(|c| c.id.clone()))
            && let Some(from) = self.project().cable_to(&channel, "in").map(|c| c.from.clone())
        {
            let id = id.clone();
            self.notice = Some(format!("{id} sings with {}, and has its own channel. Its chords are written in its track", from.module));
            ops.push(Op::connect(from, prodigee_core::project::PortRef::new(&id, "in")));
            ops.push(Op::set(&id, "dry", -60.0));
        }
        // what comes next is for it: its notes, its effects
        if let Some(Op::Add { id, .. }) = ops.first() {
            self.rack.bring = Some(id.clone());
            if spec.is_some_and(|s| s.track != catalog::Track::None) {
                self.sequencer.chosen = Some(id.clone());
            }
        }
        self.edit(&format!("Add {name}"), &ops);
    }

    fn shortcuts(&mut self, ui: &Ui) {
        let ctx = ui.ctx();
        self.studio.keys(ctx);
        self.chooser.listen(ctx, &mut self.keys, self.keep);
        let track = self.sequencer.track(self.document.project()).map(|m| m.id.clone());
        self.piano.keys(ctx, track.as_deref(), &mut self.audio.controller);
        let hit = |what| keys::hit(ctx, what);
        if hit(Do::SaveAs) {
            self.save(true);
        }
        if hit(Do::Save) {
            self.save(false);
        }
        if hit(Do::Open) {
            self.open();
        }
        if hit(Do::Turn) {
            // Tab would go to the next button too
            ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
            self.rack.back = !self.rack.back;
            (self.mixing, self.rack.equalizers) = (false, false);
        }
        if hit(Do::Piano) {
            self.piano.toggle(&mut self.audio.controller);
        }
        for (what, placing) in [(Do::Mixer, false), (Do::Room, true)] {
            if hit(what) {
                (self.mixing, self.desk.placing) = (true, placing);
            }
        }
        if hit(Do::Rack) {
            (self.mixing, self.rack.equalizers) = (false, false);
        }
        if hit(Do::Equalizers) {
            (self.mixing, self.rack.equalizers, self.rack.back) = (false, true, false);
        }
        if hit(Do::Add) {
            self.adds = true;
        }
        if hit(Do::Sequencer) {
            self.arranging = !self.arranging;
        }
        if hit(Do::Record) {
            self.toggle_record();
        }
        if hit(Do::Redo) {
            self.document.redo();
        }
        if hit(Do::Undo) {
            self.document.undo();
        }
        if hit(Do::Play) {
            self.toggle_play();
        }
        if hit(Do::Start) {
            self.audio.controller.seek(0.0);
        }
        if hit(Do::Loop) {
            self.toggle_loop();
        }
        if hit(Do::Write) {
            self.hand.write = !self.hand.write;
        }
        if hit(Do::Reset) {
            self.reset();
        }
        if hit(Do::Click) {
            let on = self.audio.controller.click;
            self.audio.controller.set_click(!on);
        }
    }

    /// The equalizer of a channel, over the desk.
    fn tone(&mut self, ctx: &Context, actions: &mut Vec<Action>) {
        let project = self.document.project();
        let Some(channel) = self.toned.clone().filter(|_| self.mixing) else { return self.toned = None };
        let Some(module) = project.equalizer_of(&channel) else { return self.toned = None };
        let mut open = true;
        let title = format!("Equalizer of {}", project.module(&channel).map_or(String::new(), |m| if channel == OUT { "the master".into() } else { crate::room::title(project, m) }));
        Window::new(title).id(Id::unique("equalizer over the desk")).open(&mut open).collapsible(false).default_size(vec2(1000.0, 470.0)).min_size(vec2(760.0, screen::height(module.spec()))).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(ui.available_size().max(vec2(740.0, screen::height(module.spec()))), Sense::hover());
            screen::show(ui, rect, module, project, self.document.takes(), &self.audio.controller, actions);
        });
        if !open {
            self.toned = None;
        }
    }

    /// What was not saved when the program ended the last time.
    fn left_behind(&mut self, ctx: &Context) {
        if self.left.is_empty() {
            return;
        }
        let (mut open, mut chosen) = (true, None);
        look::window(ctx, "Not saved the last time", &mut open).show(ctx, |ui| {
            ui.set_width(480.0);
            look::hint(ui, "The program ended before this was saved. If you close this window, it will be offered again the next time");
            ui.add_space(6.0);
            for (i, left) in self.left.iter().enumerate() {
                Frame::new().fill(hue::raised()).corner_radius(8).inner_margin(12).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_width(456.0);
                        let says = left.says();
                        let (name, ago) = says.rsplit_once(", ").unwrap_or((&says, ""));
                        let r = ui.vertical(|ui| {
                            ui.set_max_width(210.0);
                            ui.add(Label::new(RichText::new(name).font(look::strong(13.0)).color(hue::ink())).truncate());
                            ui.label(RichText::new(ago).size(11.0).color(hue::dim()));
                        }).response;
                        if let Some(path) = &left.path {
                            r.on_hover_text(path.display().to_string());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if look::primary(ui, "Bring it back", true).clicked() {
                                chosen = Some((i, true));
                            }
                            if ui.add(Button::new("Throw it away").min_size(vec2(0.0, 32.0))).clicked() {
                                chosen = Some((i, false));
                            }
                        });
                    });
                });
            }
        });
        match chosen {
            Some((i, false)) => self.left.remove(i).throw_away(),
            Some((i, true)) if self.can_leave() => {
                let left = self.left.remove(i);
                let Some(safe) = &mut self.safe else { return };
                match safe.take_back(left) {
                    Ok(back) => {
                        self.replace(back.project, back.takes, back.path);
                        self.document.dirty = true;
                        self.notice = Some("It is as it was. Save it to keep it".into());
                        self.recorded_in = self.document.view();
                        if let Some((recorded, tracks)) = back.recorded {
                            self.keep(&recorded, tracks);
                        }
                    }
                    Err((left, e)) => {
                        self.left.insert(i, left);
                        self.notice = Some(format!("It cannot be read: {e}"));
                    }
                }
            }
            _ => {}
        }
        if !open {
            self.left.clear();
        }
    }

    fn plugins_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(320.0);
        let mut all = catalog::plugins();
        all.retain(|s| !s.title.ends_with("(missing)"));
        all.sort_by_key(|s| (s.title.to_lowercase(), s.kind));
        ui.horizontal(|ui| {
            let r = ui.add(TextEdit::singleline(&mut self.wanted_plugin).hint_text("Name or maker").desired_width(200.0));
            r.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Look for a plugin"));
            if prodigee_plugins::looking() {
                ui.label(RichText::new("looking…").color(hue::dim()));
            } else if ui.button("Look again").on_hover_text("In the folders where plugins go, also for those that did not open before").clicked()
                && self.keep
                && let Ok(program) = std::env::current_exe()
            {
                prodigee_plugins::start(program, true);
            }
        });
        let words: Vec<String> = self.wanted_plugin.to_lowercase().split_whitespace().map(str::to_string).collect();
        let says = |s: &Spec| format!("{} {} {}", s.title, s.about, s.kind.split(':').next().unwrap_or("")).to_lowercase();
        all.retain(|s| words.iter().all(|w| says(s).contains(w)));
        if all.is_empty() {
            ui.label(RichText::new(if words.is_empty() { "There are none. They are looked for in ~/.clap, ~/.vst3, ~/.vst, ~/.lv2, ~/.ladspa and the same in /usr/lib" } else { "None is like that" }).color(hue::dim()));
        }
        let mut chosen = None;
        ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
            let sort = |s: &Spec| if s.player() { 1 } else if s.track == Track::Notes { 0 } else { 2 };
            for (title, which) in [("Instruments", 0), ("Before the chosen instrument", 1), ("Effects, to what is chosen below", 2)] {
                let mut these = all.iter().filter(|s| sort(s) == which).peekable();
                if these.peek().is_some() {
                    ui.label(RichText::new(title).color(hue::dim()).size(11.0));
                }
                for spec in these {
                    let format = spec.kind.split(':').next().unwrap_or("").to_uppercase();
                    if ui.add(Button::new(spec.title).shortcut_text(format).min_size(vec2(300.0, 0.0))).on_hover_text(spec.about).clicked() {
                        chosen = Some(spec.kind);
                    }
                }
            }
        });
        let broken = prodigee_plugins::broken();
        if !broken.is_empty() {
            let list: Vec<_> = broken.iter().map(|(path, e)| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy())).collect();
            ui.label(RichText::new(format!("{} could not be opened", broken.len())).color(hue::dim()).size(11.0)).on_hover_text(list.join("\n"));
        }
        if let Some(kind) = chosen {
            self.add(kind);
            ui.close();
        }
    }

    /// What the plugins did by themselves, and what they are asked to do.
    fn plugins(&mut self) {
        let revision = prodigee_plugins::revision();
        if std::mem::replace(&mut self.plugins_seen, revision) != revision && self.project().modules.iter().any(|m| m.plugin.is_some()) {
            // one that was missing may be here now
            self.audio.controller.renew();
        }
        prodigee_plugins::tidy(self.document.project());
        for news in prodigee_plugins::news(self.document.project()) {
            match news {
                prodigee_plugins::News::Late => self.audio.controller.renew(),
                prodigee_plugins::News::Knobs(id, values) => {
                    let label = format!("In the window of {id}");
                    let ops: Vec<Op> = values.iter().map(|(key, value)| Op::set(&id, key, *value)).collect();
                    self.hand.follow(&label, &ops, true, self.document.project(), &self.audio.controller);
                    if let Err(e) = self.document.drag(&label, &ops) {
                        self.notice = Some(e);
                    }
                    self.plugins_moved = Some(Instant::now());
                }
            }
        }
        // one gesture is one step of undo
        if self.plugins_moved.is_some_and(|t| t.elapsed() > Duration::from_millis(700)) {
            self.plugins_moved = None;
            self.document.seal();
        }
        if self.plugins_moved.is_none() && self.plugins_kept.elapsed() > Duration::from_millis(700) {
            self.gather(false);
        }
        if let Some(problem) = prodigee_plugins::problems().pop() {
            self.notice = Some(problem);
        }
    }

    /// The song gets what its plugins have inside.
    fn gather(&mut self, all: bool) {
        self.plugins_kept = Instant::now();
        let ops = prodigee_plugins::gather(self.document.project(), all);
        if let Err(e) = self.document.note(&ops) {
            self.notice = Some(e);
        }
    }

    fn plugin_window(&mut self, id: &str) {
        if prodigee_plugins::is_open(id) {
            prodigee_plugins::close(id);
            return;
        }
        let Some(module) = self.project().module(id) else { return };
        let title = format!("{} · {}", module.title(), module.spec().title);
        if let Err(e) = prodigee_plugins::open(id, &title) {
            self.notice = Some(format!("The window of {id} does not open: {e}. Its knobs are in the rack"));
        }
    }

    fn audio_menu(&mut self, ui: &mut Ui) {
        const WIDE: f32 = 372.0;
        ui.set_width(WIDE);
        ui.spacing_mut().item_spacing.y = 3.0;
        let mut choice = self.audio.choice.clone();
        // first, if it works
        let problem = self.audio.problem.clone();
        let (rect, _) = ui.allocate_exact_size(vec2(WIDE, 48.0), Sense::hover());
        look::well(ui, rect);
        ui.painter().circle_filled(rect.left_center() + vec2(16.0, 0.0), 4.5, if problem.is_some() { hue::red() } else { hue::green() });
        let late = f32::from_bits(self.audio.controller.shared.output_delay.load(Relaxed)) * 1000.0;
        let (title, about) = match &problem {
            Some(why) => ("There is no sound".to_string(), why.trim_start_matches("No sound: ").to_string()),
            None => {
                let inside = f32::from_bits(self.audio.controller.shared.latency.load(Relaxed)) * 1000.0;
                let all = format!("   ·   {:.0} ms to be heard: card {late:.0}, song {inside:.0}", late + inside);
                ("The sound is on".to_string(), format!("{:.1} kHz{}", self.audio.controller.sr / 1000.0, if late > 0.0 { all } else { String::new() }))
            }
        };
        let words = ui.painter().with_clip_rect(rect.with_max_x(rect.right() - 92.0));
        words.text(rect.left_top() + vec2(32.0, 9.0), Align2::LEFT_TOP, title, look::strong(12.5), hue::ink());
        let line = ui.painter().layout_no_wrap(about.clone(), FontId::proportional(10.5), hue::dim());
        let cut = line.size().x > rect.width() - 130.0;
        words.galley(rect.left_top() + vec2(32.0, 26.0), line, hue::dim());
        if cut {
            ui.interact(rect.with_max_x(rect.right() - 92.0), Id::unique("why no sound"), Sense::hover()).on_hover_text(about);
        }
        let spot = Rect::from_min_size(rect.right_top() + vec2(-90.0, 11.0), vec2(80.0, 26.0));
        if ui.new_child(UiBuilder::new().max_rect(spot)).add_sized(spot.size(), Button::new("Start again")).on_hover_text("Stops the sound engine and starts it again, with its card. The song does not change").clicked() {
            self.reset();
        }

        ui.add_space(8.0);
        look::caption(ui, "Sound card");
        let system = "The one of the system";
        for (title, about, names, chosen) in [
            ("Output", "Where the song is heard", &self.devices[0], &mut choice.output),
            ("Input", "Where the audio tracks record from", &self.devices[1], &mut choice.input),
        ] {
            field(ui, title, about, &chosen.clone().unwrap_or(system.into()), |ui| {
                if option(ui, chosen.is_none(), system) {
                    *chosen = None;
                }
                for name in names {
                    if option(ui, chosen.as_ref() == Some(name), name) {
                        *chosen = Some(name.clone());
                    }
                }
            });
        }
        field(ui, "Input channels", "The two of the card that are heard", &format!("{} and {}", choice.first + 1, choice.first + 2), |ui| {
            for first in (0..16).step_by(2) {
                if option(ui, choice.first == first, &format!("{} and {}", first + 1, first + 2)) {
                    choice.first = first;
                }
            }
        });
        let usual = "What the system says";
        let ms = |n: u32| format!("{n} samples, {:.1} ms", n as f32 / self.audio.controller.sr * 1000.0);
        field(ui, "Buffer", "The smaller, the sooner what you play is heard. If the sound breaks up, choose a larger one", &choice.buffer.map_or(usual.to_string(), ms), |ui| {
            if option(ui, choice.buffer.is_none(), usual) {
                choice.buffer = None;
            }
            for n in audio::BUFFERS {
                if option(ui, choice.buffer == Some(n), &ms(n)) {
                    choice.buffer = Some(n);
                }
            }
        });
        beside(ui, "Click", "How loud the metronome is", |ui| {
            let mut level = 20.0 * self.audio.controller.click_level.max(1e-3).log10();
            ui.spacing_mut().slider_width = 168.0;
            if called(ui.add(Slider::new(&mut level, -40.0..=12.0).fixed_decimals(1).suffix(" dB")), "Level of the click").changed() {
                self.audio.controller.set_click_level(10f32.powf(level / 20.0));
            }
        });

        ui.add_space(8.0);
        look::caption(ui, "MIDI");
        beside(ui, "Keyboards", "All those that are plugged in play in the chosen track", |ui| {
            if self.midi.names.is_empty() {
                ui.label(RichText::new("None is plugged in").color(hue::faint()));
                return;
            }
            ui.vertical(|ui| {
                for name in &self.midi.names {
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(vec2(8.0, 18.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.0, hue::green());
                        ui.add(Label::new(name).truncate());
                    });
                }
            });
        });
        let mut follows = self.midi.follows.clone();
        let own = "Its own";
        field(ui, "Tempo", "The song can start, stop and go where the clock of another machine says", &follows.clone().unwrap_or(own.into()), |ui| {
            if option(ui, follows.is_none(), own) {
                follows = None;
            }
            // one that was unplugged can come back
            let gone = self.midi.follows.iter().filter(|n| !self.midi.names.contains(n));
            for name in self.midi.names.iter().chain(gone) {
                if option(ui, follows.as_ref() == Some(name), &format!("The clock of {name}")) {
                    follows = Some(name.clone());
                }
            }
        });
        if follows != self.midi.follows && !self.audio.controller.recording() {
            self.midi.follow(follows, &mut self.audio.controller);
        }
        let mut out = self.midi.out.clone();
        field(ui, "Output", "Where the modules MIDI Out play", &out.clone().unwrap_or("None".into()), |ui| {
            if option(ui, out.is_none(), "None") {
                out = None;
            }
            for name in &self.outputs {
                if option(ui, out.as_ref() == Some(name), name) {
                    out = Some(name.clone());
                }
            }
        });
        if out != self.midi.out {
            self.midi.out = out;
            self.midi.attach(&mut self.audio.controller);
        }

        ui.add_space(6.0);
        ui.separator();
        if ui.add(Button::new(("Your own voice…", Atom::grow())).min_size(vec2(WIDE, 26.0))).on_hover_text("Read some sentences and the Singer sings with your voice").clicked() {
            self.studio.open();
            ui.close();
        }
        if choice != self.audio.choice && !self.audio.controller.recording() {
            let output = (&choice.output, choice.buffer) != (&self.audio.choice.output, self.audio.choice.buffer);
            if choice.buffer != self.taste.buffer {
                self.taste.buffer = choice.buffer;
                self.keep_taste();
            }
            self.audio.choice = choice;
            if output {
                self.audio.lost.store(true, Relaxed);
            } else {
                self.audio.listen_again();
            }
        }
    }

    fn open_demo(&mut self, song: &DemoSong) {
        let (project, takes) = (song.make)();
        self.replace(project, takes, None);
        self.called = Some(song.name.into());
        self.notice = Some(format!("{}: press space", song.name));
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(210.0);
        if ui.button("New").clicked() && self.can_leave() {
            self.replace(Project::fresh(), Takes::new(), None);
        }
        ui.menu_button("New from", |ui| {
            let all = templates();
            if all.is_empty() {
                ui.label(RichText::new("What is kept as a template is here").color(hue::dim()));
            }
            for path in all {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                if ui.button(name).clicked() && self.can_leave() {
                    match load(&path) {
                        // without its name, so that saving does not change it
                        Ok((project, takes)) => self.replace(project, takes, None),
                        Err(e) => self.notice = Some(e),
                    }
                }
            }
        });
        ui.menu_button("Demo songs", |ui| {
            for song in SONGS {
                if ui.button(song.name).on_hover_text(song.about).clicked() && self.can_leave() {
                    self.open_demo(song);
                }
            }
        });
        if ui.button("Open…").clicked() {
            self.open();
        }
        ui.menu_button("Open again", |ui| {
            let all = if self.keep { recent() } else { Vec::new() };
            if all.is_empty() {
                ui.label(RichText::new("The last songs that were open are here").color(hue::dim()));
            }
            for path in all {
                let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                if ui.add_enabled(path.exists(), Button::new(name)).on_hover_text(path.display().to_string()).clicked() {
                    self.open_file(path);
                }
            }
        });
        if ui.button("Save").clicked() {
            self.save(false);
        }
        if ui.button("Save as…").clicked() {
            self.save(true);
        }
        ui.separator();
        if ui.button("Keep as a template…").on_hover_text("To start other songs from this one").clicked() {
            self.keep_template();
        }
        if ui.button("Bring a patch…").on_hover_text("A chain that was kept in a file, or all that another song has").clicked() {
            self.bring();
        }
        if ui.button("Import sound or MIDI…").on_hover_text("Where the song is: WAV, FLAC, MP3, Ogg, M4A or AIFF in an audio track, and notes with new instruments. Files can also be dropped on the tracks").clicked() {
            self.import();
        }
        if ui.button("Export…").on_hover_text("The song, a part of it or each channel, in WAV or FLAC").clicked() {
            self.exporter.open = true;
        }
        if ui.button("Export all the loudspeakers…").on_hover_text("A WAV with the format of the desk, 5.1 to 7.1.4").clicked() {
            self.export_room(ui.ctx(), false);
        }
        if ui.button("Export for Atmos…").on_hover_text("An ADM master with a bed and an object for each channel that goes as one. The compressor and the limiter of the master do not touch it").clicked() {
            self.export_room(ui.ctx(), true);
        }
        if ui.button("Export MIDI…").on_hover_text("The notes of all of the tracks, with the tempo and the bars").clicked() {
            self.export_midi();
        }
        ui.separator();
        #[cfg(unix)]
        {
            let mut on = self.door.is_some();
            if ui.checkbox(&mut on, "Let other programs work here").on_hover_text("Those that know the Model Context Protocol, of this computer and this user, with `prodigee --mcp`. What they do is told below, and can be undone").changed() {
                self.let_in(ui.ctx(), on);
                ui.close();
            }
        }
        if ui.button("Keys of the commands…").clicked() {
            self.chooser.open = true;
        }
    }
}

impl eframe::App for App {
    /// It ends as the person wants, with everything saved or thrown away.
    fn on_exit(&mut self) {
        if let Some(safe) = &mut self.safe {
            safe.forget();
        }
    }

    /// Other programs do not wait for the window to be seen.
    fn logic(&mut self, _: &Context, _: &mut eframe::Frame) {
        while let Some(Ok(call)) = self.calls.as_ref().map(|c| c.try_recv()) {
            self.called(call);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        crate::hue::wear(self.theme);
        self.shortcuts(ui);
        if let Some(Ok(result)) = self.export.as_ref().map(|e| e.try_recv()) {
            self.notice = Some(result.unwrap_or_else(|e| format!("Not exported: {e}")));
            self.export = None;
        }
        if let Some(Ok(takes)) = self.reading.as_ref().map(|r| r.2.try_recv())
            && let Some((id, sound, _)) = self.reading.take()
        {
            self.keep_library(id, sound, takes);
        }
        if let Some(Ok(done)) = self.rework.as_ref().map(|r| r.try_recv()) {
            self.rework = None;
            self.go_back_to(done.view);
            self.keep_rework(done);
        }
        if let Some(Ok(done)) = self.shaping.as_ref().map(|r| r.try_recv()) {
            self.shaping = None;
            self.go_back_to(done.view);
            // it can be another one by now
            let same = self.project().module(&done.id).and_then(|m| m.clip(done.clip)).and_then(|c| if let Content::Audio(s) = &c.content { Some(s.clone()) } else { None }).filter(|s| (&s.take, &s.shape) == (&done.old.take, &done.old.shape));
            match same {
                Some(now) => {
                    let sound = Sound { take: self.document.add_take(done.take), shape: Some(Box::new(done.new)), ..now };
                    self.keep_shape(&done.id, done.clip, sound);
                }
                None => {
                    self.sequencer.tuner.done();
                    self.notice = Some("The clip changed in the meantime, so it is left as it is".into());
                }
            }
        }
        if self.audio.lost.swap(false, Relaxed) {
            self.restart(true);
        }
        if self.hand.learning.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            (self.hand.learning, self.notice) = (None, None);
        }
        for message in self.midi.moved() {
            for (label, ops) in self.hand.midi(message, self.document.project(), self.audio.controller.step()) {
                if matches!(ops[..], [Op::Control(_)]) {
                    self.notice = Some(label.clone());
                }
                self.hand.follow(&label, &ops, true, self.document.project(), &self.audio.controller);
                if let Err(e) = self.document.drag(&label, &ops) {
                    self.notice = Some(e);
                }
            }
        }
        if let Some(news) = self.midi.look() {
            self.notice = Some(news);
        }
        let track = self.sequencer.track(self.document.project()).map(|m| m.id.clone());
        self.audio.controller.aim(track.as_deref());
        if let Some(bpm) = self.audio.controller.outside()
            && self.project().tempos.is_empty()
            && (self.project().tempo - bpm).abs() > 0.04
            && let Err(e) = self.document.note(&[Op::Tempo { bpm: bpm.clamp(30.0, 300.0) }])
        {
            self.notice = Some(e);
        }
        self.write_played();
        if let Some(Ok((view, id, take))) = self.bounce.as_ref().map(|b| b.try_recv()) {
            self.go_back_to(view);
            self.keep_bounce(&id, take);
            self.bounce = None;
        }
        if let Some(Ok(known)) = self.hearing.as_ref().map(|h| h.try_recv()) {
            (self.hearing, self.notice) = (None, None);
            match known {
                Ok(known) => self.known = Some(known),
                Err(e) => self.notice = Some(e),
            }
        }
        if let Some(Ok((label, ops))) = self.matching.as_ref().map(|m| m.try_recv()) {
            self.matching = None;
            self.notice = None;
            match ops {
                Ok(ops) => self.edit(&label, &ops),
                Err(e) => self.notice = Some(format!("Not matched: {e}")),
            }
        }
        if let Some(recorded) = self.audio.controller.recorded() {
            self.keep(&recorded, self.armed());
        }
        // what comes by a cable does not need the microphone
        let wanted = self.project().modules.iter().any(|m| m.kind == "audio" && self.project().cable_to(&m.id, "in").is_none() && (on(self.project(), &m.id, "rec") || on(self.project(), &m.id, "monitor")));
        if let Err(e) = self.audio.listen(wanted) {
            self.notice = Some(e);
        }

        self.watch_size(ui.ctx());
        Panel::top("bar").frame(Frame::new().fill(hue::panel()).inner_margin(Margin::symmetric(8, 5))).show(ui, |ui| self.bar(ui));
        // always there, so that nothing moves when there is something to tell
        Panel::bottom("notice").exact_size(24.0).resizable(false).frame(Frame::new().fill(hue::deep()).inner_margin(Margin::symmetric(10, 2))).show(ui, |ui| self.news(ui));
        let mut actions = Vec::new();
        if !self.mixing || self.toned.is_some() {
            screen::keys(ui.ctx(), self.document.project(), &mut actions);
        }
        let dark = Frame::new().fill(hue::deep());
        self.sequencer.mixing = self.mixing;
        if self.arranging {
            let tall = ui.available_height();
            let ask = Panel::bottom("sequencer")
                .default_size((ui.ctx().content_rect().height() * 0.36).min(320.0))
                .size_range(120.0..=(tall - 160.0).max(140.0))
                .resizable(true)
                .frame(Frame::new().fill(hue::panel()).inner_margin(Margin { left: 6, right: 6, top: 6, bottom: 4 }))
                .show(ui, |ui| self.sequencer.show(ui, self.document.project(), self.document.takes(), &self.audio.controller, &mut actions))
                .inner;
            if let Some(Ask::Seek(step)) = ask {
                self.audio.controller.seek(step);
            }
        }
        if self.piano.open {
            Panel::bottom("piano").exact_size(piano::TALL).resizable(false).frame(Frame::new().fill(hue::panel()).inner_margin(6)).show(ui, |ui| {
                self.piano.show(ui, self.sequencer.track(self.document.project()), &mut self.audio.controller);
            });
        }
        // with nothing but the way out
        let empty = !self.mixing && !self.rack.back && !self.rack.equalizers && self.project().modules.iter().all(|m| m.id == OUT);
        let middle = CentralPanel::default().frame(dark).show(ui, |ui| {
            if empty {
                self.welcome(ui);
                return Vec::new();
            }
            if self.mixing { self.desk.show(ui, self.document.project(), &self.audio.controller, self.sequencer.chosen.as_deref()) } else { self.rack.show(ui, self.document.project(), self.document.takes(), &self.audio.controller, self.sequencer.chosen.as_deref()) }
        });
        actions.extend(middle.inner);
        self.known_window(ui.ctx(), &mut actions);
        self.tone(ui.ctx(), &mut actions);
        self.chooser.show(ui.ctx(), &mut self.keys, self.keep);
        if self.studio.rolling() && self.playing() {
            self.audio.controller.stop();
        }
        if let Some(voice) = self.studio.show(ui.ctx(), &self.audio.choice) {
            self.add("singer");
            if let Some(m) = self.project().modules.iter().rev().find(|m| m.kind == "singer") {
                let id = m.id.clone();
                self.edit("Sing with one's own voice", &[Op::Set { id, params: [("voice".to_string(), prodigee_core::ops::Value::Name(voice.into()))].into_iter().collect() }]);
            }
        }
        if let Some((how, stems)) = self.exporter.show(ui.ctx(), self.document.project(), self.export.is_some()) {
            self.export(ui.ctx(), how, stems);
        }
        self.left_behind(ui.ctx());
        let live = self.audio.controller.recording_aside().map(|sound| Live { sound, tracks: self.armed() });
        if let Some(Err(e)) = self.safe.as_mut().map(|s| s.look(&self.document, self.path.as_deref(), live)) {
            self.notice = Some(e);
        }
        let files = ui.input(crate::rack::dropped);
        if !files.is_empty() && !actions.iter().any(|a| matches!(a, Action::Import(..) | Action::Sample(..))) {
            self.bring_in(files, None, None);
        }
        for action in actions {
            if let Action::Edit(label, ops) | Action::Drag(label, ops) = &action {
                self.hand.follow(label, ops, false, self.document.project(), &self.audio.controller);
            }
            match action {
                Action::Learn(id, param) => {
                    self.notice = Some(format!("Move the control of the MIDI controller that will move {param} of {id} (Esc: none)"));
                    self.hand.learning = Some((id, param));
                }
                Action::WriteDown(id) => match self.project().ops_to_write_down(&id, self.document.takes()) {
                    Ok(ops) => {
                        self.edit(&format!("Write in {id}"), &ops);
                        self.notice = Some(format!("{id} has now in its clips what its players played, and these are off"));
                    }
                    Err(e) => self.notice = Some(e),
                },
                Action::Edit(label, ops) => self.edit(&label, &ops),
                Action::Drag(label, ops) => {
                    if let Err(e) = self.document.drag(&label, &ops) {
                        self.notice = Some(e);
                    }
                }
                Action::Voices(true) => self.bring_voices(ui.ctx()),
                Action::Voices(false) => {
                    if let Some(v) = &self.voices {
                        v.stop.store(true, Relaxed);
                    }
                }
                Action::Library(id, sound) => self.library(ui.ctx(), id, sound),
                Action::Sample(id, paths, part) => self.sample(&id, paths, part),
                Action::Import(paths, track, step) => self.bring_in(paths, track.as_deref(), Some(step)),
                Action::Listen(id, part) => self.audio.controller.listen(&id, part),
                Action::Match(id, reference) => self.match_tone(ui.ctx(), id, reference),
                Action::Finish(id, lufs) => self.finish(ui.ctx(), id, lufs),
                Action::Hear(of) => self.hear(ui.ctx(), of),
                Action::Keep(id) => self.keep_patch(&id),
                Action::Equalizer(channel) => {
                    if self.project().equalizer_of(&channel).is_none() {
                        let ops = self.project().ops_to_equalize(&channel);
                        if ops.is_empty() {
                            self.notice = Some(format!("Nothing comes to {channel} by a cable, so there is nothing to equalize"));
                            continue;
                        }
                        self.edit(&format!("Equalizer in {channel}"), &ops);
                    }
                    self.toned = Some(channel);
                }
                Action::Share(kind, n, channel) => self.share(kind, n, channel),
                Action::Show(id) => {
                    self.mixing = false;
                    self.rack.back = false;
                    self.rack.equalizers = false;
                    self.rack.unfold(&id);
                    self.choose_that_of(&id);
                    self.rack.bring = Some(id);
                }
                Action::Restart(id) => {
                    prodigee_plugins::restart(&id);
                    self.audio.controller.renew();
                }
                Action::Window(id) => self.plugin_window(&id),
                Action::Rework(id, clip, what) => self.rework(ui.ctx(), &id, clip, what),
                Action::Shape(id, clip, shape, melody) => self.reshape(ui.ctx(), &id, clip, shape, melody),
                Action::Bounce(id) => self.bounce(ui.ctx(), &id),
                Action::Look(_) if self.audio.controller.recording() => self.notice = Some("It is recording here: stop it before looking at something else".into()),
                Action::Look(block) => {
                    // it is not a change to be undone
                    if let Err(e) = self.document.note(&[Op::Look { block }]) {
                        self.notice = Some(e);
                    }
                }
                Action::Choose(id) => self.sequencer.chosen = Some(id),
                Action::Strip(id) => {
                    (self.mixing, self.desk.placing) = (true, false);
                    self.choose_that_of(&id);
                    self.desk.bring = if self.project().module(&id).is_some_and(|m| m.kind == "channel") { Some(id) } else { self.project().channel_of(&id).map(|m| m.id.clone()) };
                }
                Action::Track(id) => {
                    self.arranging = true;
                    if let Some(track) = self.project().track_of(&id, self.sequencer.chosen.as_deref()).map(|m| m.id.clone()) {
                        self.sequencer.bring(track);
                    }
                }
                Action::Preview(id, pitch) => self.audio.controller.preview(&id, pitch),
            }
        }
        let held = ui.input(|i| i.pointer.any_down());
        if let Err(e) = self.hand.settle(held, &mut self.document, &self.audio.controller) {
            self.notice = Some(e);
        }
        // what is played in a recording is one step of undo
        if ui.input(|i| i.pointer.any_released()) && !self.audio.controller.recording() {
            self.document.seal();
        }
        self.plugins();
        self.sing(ui.ctx());
        self.audio.controller.sync(self.document.project(), self.document.takes());
        if let Some(id) = self.new_plugin.take() {
            self.plugin_window(&id);
        }

        if ui.input(|i| i.viewport().close_requested()) && !self.can_leave() {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
        }
        // the meters and the position move by themselves
        let pace = if self.audio.controller.playing() { 16 } else { 100 };
        ui.ctx().request_repaint_after(Duration::from_millis(pace));
    }
}

/// A line of a panel: what it is at the left, and what it has at the right.
fn beside<R>(ui: &mut Ui, title: &str, about: &str, value: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(26.0);
        let (rect, r) = ui.allocate_exact_size(vec2(104.0, 26.0), Sense::hover());
        text(ui, rect.left_center(), Align2::LEFT_CENTER, title, 12.0, hue::dim());
        r.on_hover_text(about);
        value(ui)
    }).inner
}

/// The same, with a list to choose from.
fn field(ui: &mut Ui, title: &str, about: &str, now: &str, all: impl FnOnce(&mut Ui)) {
    beside(ui, title, about, |ui| {
        let wide = ui.available_width();
        ui.spacing_mut().button_padding.x = 9.0;
        // the end of a long name is not seen
        let most = ((wide - 34.0) / 6.4) as usize;
        let shown = if now.chars().count() > most { format!("{}…", now.chars().take(most - 1).collect::<String>()) } else { now.to_string() };
        let config = containers::menu::MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
        let (r, _) = containers::menu::SubMenuButton::from_button(Button::new((shown, Atom::grow(), containers::menu::SubMenuButton::arrow_atom(Some(hue::dim())))).min_size(vec2(wide, 26.0)).fill(hue::deep()).stroke(Stroke::new(1.0, hue::edge()))).config(config).ui(ui, all);
        called(r, &format!("{title}: {now}"));
    });
}

fn option(ui: &mut Ui, chosen: bool, name: &str) -> bool {
    ui.add(Button::selectable(chosen, name).min_size(vec2(200.0, 24.0))).clicked()
}

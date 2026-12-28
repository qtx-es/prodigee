use crate::audio::{self, Audio, Choice};
use crate::chat::Chat;
use crate::desk::Desk;
use crate::export::{self, Choices, Exporter, Kind};
use crate::studio::Studio;
use crate::hand::Hand;
use crate::keys::{self, Chooser, Do, Keys};
use crate::midi::Midi;
use crate::outside::{self, Answer, Call, What};
use prodigee_core::songs::SONGS;
use crate::safe::{self, Left, Live, Safe};
use crate::piano::{self, Piano};
use crate::rack::{Action, Rack};
use crate::screen;
use crate::sequencer::{Ask, Sequencer};
use crate::widgets::*;
use eframe::egui::*;
use prodigee_ai::{Assistant, Event};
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
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// What was asked, and the changes that do it.
type Matched = (String, Result<Vec<Op>, String>);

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
    chat: Chat,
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
        let mut app = Self::with(ctx, project, takes, path, Chat::new(ctx));
        (app.keys, app.keep) = (Keys::kept(), true);
        app.keys.share(ctx);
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

    pub fn with_assistant(ctx: &Context, project: Project, assistant: Assistant) -> Self {
        Self::with(ctx, project, Takes::new(), None, Chat::with(assistant))
    }

    fn with(ctx: &Context, project: Project, takes: Takes, path: Option<PathBuf>, chat: Chat) -> Self {
        ctx.set_theme(Theme::Dark);
        ctx.style_mut_of(Theme::Dark, |style| {
            style.visuals.panel_fill = Color32::from_rgb(30, 31, 34);
            style.visuals.selection.bg_fill = shade(LIT, 0.55);
        });
        let project = disarmed(project);
        let audio = audio::start(&project, &takes, &Choice::default());
        Self::on(ctx, audio, project, takes, path, chat)
    }

    /// Without a window nor sound: `attend` does what others ask for.
    pub fn alone(project: Project, takes: Takes, path: PathBuf, aside: Option<PathBuf>) -> Self {
        let ctx = Context::default();
        let mut app = Self::on(&ctx, audio::nothing(), disarmed(project), takes, Some(path), Chat::new(&ctx));
        // what others left there is for a person
        app.safe = aside.map(Safe::new);
        app
    }

    fn on(ctx: &Context, mut audio: Audio, project: Project, takes: Takes, path: Option<PathBuf>, chat: Chat) -> Self {
        let mut midi = Midi::new(ctx);
        midi.attach(&mut audio.controller);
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
            chat,
            calls: None,
            #[cfg(unix)]
            door: None,
            export: None,
            exporter: Exporter::default(),
            studio: Studio::default(),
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
        let lacks = library::lacks(self.document.project(), self.document.takes());
        self.notice = (lacks > 0).then(|| format!("{lacks} recordings of this song are of the library of instruments, which is not in this computer: they are silent"));
        for voice in self.document.project().modules.iter().filter(|m| m.kind == "singer").map(|m| m.params.get("voice").copied().unwrap_or(0.0) as f64) {
            if prodigee_core::voice::voice(voice).is_none() {
                self.notice = Some(if prodigee_core::voice::which(voice) >= prodigee_core::voice::FILES.len() {
                    "This song is sung with a voice that somebody made in another computer: choose another one, or make yours in the menu Audio".into()
                } else {
                    "The voices of the Singer are in the folder library/voices, which is not in this computer: it is silent".into()
                });
            }
        }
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
        let Some(path) = known.or_else(|| self.dialog().and_then(|d| d.add_filter("prodigee", &["prodigee"]).set_file_name("song.prodigee").save_file())) else { return };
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
            Call::Tool(event) => self.chat.from_outside(event, &mut self.document),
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
                self.replace(Project::default(), Takes::new(), None);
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

    fn export(&mut self, ctx: &Context, how: Choices, stems: bool) {
        let name = self.path.as_ref().and_then(|p| p.file_stem()).map_or("song".into(), |n| n.to_string_lossy());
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
            let done = if atmos { immersive::atmos(&project, &takes, &path) } else { immersive::speakers(&project, &takes, &path) };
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

    /// The name of where an effect that is added goes.
    fn target(&self) -> Option<String> {
        if self.to_master { Some(OUT.into()) } else { self.sequencer.chosen.clone().filter(|id| self.project().channel_of(id).is_some()) }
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
        Window::new("Not saved the last time").default_pos(ctx.content_rect().center_top() + vec2(-240.0, 80.0)).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(RichText::new("The program ended before these were saved. If you close this, they will be offered again the next time").color(DIM).size(11.0));
            for (i, left) in self.left.iter().enumerate() {
                ui.horizontal(|ui| {
                    let r = ui.label(left.says());
                    if let Some(path) = &left.path {
                        r.on_hover_text(path.display().to_string());
                    }
                    for (label, back) in [("Bring it back", true), ("Throw it away", false)] {
                        if ui.button(label).clicked() {
                            chosen = Some((i, back));
                        }
                    }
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
                ui.label(RichText::new("looking…").color(DIM));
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
            ui.label(RichText::new(if words.is_empty() { "There are none. They are looked for in ~/.clap, ~/.vst3, ~/.vst, ~/.lv2, ~/.ladspa and the same in /usr/lib" } else { "None is like that" }).color(DIM));
        }
        let mut chosen = None;
        ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
            let sort = |s: &Spec| if s.player() { 1 } else if s.track == Track::Notes { 0 } else { 2 };
            for (title, which) in [("Instruments", 0), ("Before the chosen instrument", 1), ("Effects, to what is chosen below", 2)] {
                let mut these = all.iter().filter(|s| sort(s) == which).peekable();
                if these.peek().is_some() {
                    ui.label(RichText::new(title).color(DIM).size(11.0));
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
            ui.label(RichText::new(format!("{} could not be opened", broken.len())).color(DIM).size(11.0)).on_hover_text(list.join("\n"));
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
        let mut choice = self.audio.choice.clone();
        for (title, names, chosen) in [("Output", &self.devices[0], &mut choice.output), ("Input", &self.devices[1], &mut choice.input)] {
            ui.label(RichText::new(title).color(DIM).size(11.0));
            if ui.selectable_label(chosen.is_none(), "The one of the system").clicked() {
                *chosen = None;
            }
            for name in names {
                if ui.selectable_label(chosen.as_ref() == Some(name), name).clicked() {
                    *chosen = Some(name.clone());
                }
            }
            ui.separator();
        }
        ui.menu_button(format!("Channels {} and {} of the input", choice.first + 1, choice.first + 2), |ui| {
            for first in (0..16).step_by(2) {
                if ui.selectable_label(choice.first == first, format!("{} and {}", first + 1, first + 2)).clicked() {
                    choice.first = first;
                }
            }
        });
        if ui.button("Your own voice…").on_hover_text("Read some sentences and the Singer sings with your voice").clicked() {
            self.studio.open();
            ui.close();
        }
        ui.horizontal(|ui| {
            ui.label("Click");
            let mut level = 20.0 * self.audio.controller.click_level.max(1e-3).log10();
            if called(ui.add(DragValue::new(&mut level).range(-40.0..=12.0).speed(0.2).fixed_decimals(1).suffix(" dB")), "Level of the click").changed() {
                self.audio.controller.set_click_level(10f32.powf(level / 20.0));
            }
        });
        ui.separator();
        ui.label(RichText::new("MIDI keyboards").color(DIM).size(11.0));
        if self.midi.names.is_empty() {
            ui.label("none is plugged in");
        }
        for name in &self.midi.names {
            ui.label(name);
        }
        ui.separator();
        let mut follows = self.midi.follows.clone();
        ui.label(RichText::new("The song follows the MIDI clock of").color(DIM).size(11.0));
        if ui.selectable_label(follows.is_none(), "Nobody: it has its own tempo").clicked() {
            follows = None;
        }
        // one that was unplugged can come back
        let gone = self.midi.follows.iter().filter(|n| !self.midi.names.contains(n));
        for name in self.midi.names.iter().chain(gone) {
            if ui.selectable_label(follows.as_ref() == Some(name), name).on_hover_text("It starts, stops and goes where that machine says, with its tempo").clicked() {
                follows = Some(name.clone());
            }
        }
        if follows != self.midi.follows && !self.audio.controller.recording() {
            self.midi.follow(follows, &mut self.audio.controller);
        }
        ui.separator();
        ui.label(RichText::new("MIDI output, for the modules MIDI Out").color(DIM).size(11.0));
        let outputs = &self.outputs;
        let mut out = self.midi.out.clone();
        if ui.selectable_label(out.is_none(), "None").clicked() {
            out = None;
        }
        for name in outputs {
            if ui.selectable_label(out.as_ref() == Some(name), name).clicked() {
                out = Some(name.clone());
            }
        }
        if out != self.midi.out {
            self.midi.out = out;
            self.midi.attach(&mut self.audio.controller);
        }
        if choice != self.audio.choice && !self.audio.controller.recording() {
            let output = choice.output != self.audio.choice.output;
            self.audio.choice = choice;
            if output {
                self.audio.lost.store(true, Relaxed);
            } else {
                self.audio.listen_again();
            }
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(9.0, 5.0);
            let ctx = ui.ctx().clone();
            let say = |what: &str, command: Do| match keys::text(&ctx, command) {
                key if key.is_empty() => what.to_string(),
                key => format!("{what} ({key})"),
            };
            ui.menu_button("File", |ui| {
                if ui.button("New").clicked() && self.can_leave() {
                    self.replace(Project::default(), Takes::new(), None);
                }
                ui.menu_button("New from", |ui| {
                    let all = templates();
                    if all.is_empty() {
                        ui.label(RichText::new("What is kept as a template is here").color(DIM));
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
                            let (project, takes) = (song.make)();
                            self.replace(project, takes, None);
                            self.notice = Some(format!("{}: press space", song.name));
                        }
                    }
                });
                if ui.button("Open…").clicked() {
                    self.open();
                }
                ui.menu_button("Open again", |ui| {
                    let all = if self.keep { recent() } else { Vec::new() };
                    if all.is_empty() {
                        ui.label(RichText::new("The last songs that were open are here").color(DIM));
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
                    if ui.checkbox(&mut on, "Let other programs work here").on_hover_text("Claude Code and others that know the Model Context Protocol, of this computer and this user, with `prodigee --mcp`. What they do is told in the chat, and can be undone").changed() {
                        self.let_in(ui.ctx(), on);
                        ui.close();
                    }
                }
                if ui.button("Keys of the commands…").clicked() {
                    self.chooser.open = true;
                }
            });
            // it stays open while where the effects go is chosen
            let stay = containers::menu::MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            containers::menu::MenuButton::new("Add").config(stay).ui(ui, |ui| {
                let effect = |s: &&Spec| s.track == Track::None && s.inputs.iter().any(|p| p.key == "in") && s.outputs.iter().any(|p| p.key == "out");
                let plays = |s: &Spec| s.track != Track::None && !effect(&s) && !s.player();
                let button = |ui: &mut Ui, spec: &Spec| ui.button(spec.title).on_hover_text(spec.about).clicked();
                // side by side: in one list they were taller than most screens
                let high = ui.ctx().content_rect().height() - 60.0;
                ScrollArea::vertical().max_height(high).min_scrolled_height(high).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(180.0);
                        ui.menu_button("Recorded instruments", |ui| {
                            if let Some(sound) = crate::rack::library_menu(ui, None, |_| true) {
                                self.library(ui.ctx(), None, sound);
                                ui.close();
                            }
                        }).response.on_hover_text("Pianos, guitars, basses, drums and all of an orchestra, recorded from the real ones");
                        ui.menu_button("Plugins", |ui| self.plugins_menu(ui)).response.on_hover_text("Those of this computer: CLAP, VST3, VST2, LV2 and LADSPA");
                        ui.separator();
                        for spec in CATALOG.iter().copied().filter(|s| plays(s)) {
                            if button(ui, spec) {
                                self.add(spec.kind);
                                ui.close();
                            }
                        }
                        });
                        ui.vertical(|ui| {
                            ui.set_width(130.0);
                        let before = self.sequencer.track(self.document.project()).map_or("an instrument", |m| &m.id);
                        ui.label(RichText::new(format!("Before {before}")).color(DIM).size(11.0));
                        for spec in CATALOG.iter().copied().filter(|s| s.player()) {
                            if button(ui, spec) {
                                self.add(spec.kind);
                                ui.close();
                            }
                        }
                            ui.separator();
                            ui.label(RichText::new("Others").color(DIM).size(11.0));
                            for spec in CATALOG.iter().copied().filter(|s| s.kind != "output" && !effect(s) && !s.player() && !plays(s)) {
                                if button(ui, spec) {
                                    self.add(spec.kind);
                                    ui.close();
                                }
                            }
                        });
                        ui.vertical(|ui| {
                            ui.set_width(190.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Effects to").color(DIM).size(11.0));
                            let track = self.sequencer.chosen.as_deref().unwrap_or("no track");
                            for (name, master) in [(track, false), ("the master", true)] {
                                if ui.selectable_label(self.to_master == master, name).on_hover_text("Choose a track by its name in the sequencer").clicked() {
                                    self.to_master = master;
                                }
                            }
                        });
                        for spec in CATALOG.iter().copied().filter(effect) {
                            if button(ui, spec) {
                                self.add(spec.kind);
                                ui.close();
                            }
                        }
                        });
                    });
                });
            });
            let menu = ui.menu_button("Audio", |ui| self.audio_menu(ui));
            if menu.response.clicked() {
                self.devices = audio::devices();
                self.outputs = self.midi.outputs();
            }
            for (name, mixing, equalizers, key) in [("Mixer", true, false, (Do::Mixer, "The desk")), ("Rack", false, false, (Do::Rack, "The modules")), ("EQs", false, true, (Do::Equalizers, "All the equalizers, big"))] {
                if ui.add(Button::new(name).selected(self.mixing == mixing && if mixing { !self.desk.placing } else { self.rack.equalizers == equalizers })).on_hover_text(say(key.1, key.0)).clicked() {
                    (self.mixing, self.rack.equalizers, self.desk.placing) = (mixing, equalizers, false);
                    self.rack.back &= !equalizers;
                }
            }
            if ui.add(Button::new("Room").selected(self.mixing && self.desk.placing)).on_hover_text(say("Where each channel sounds from, with loudspeakers around", Do::Room)).clicked() {
                (self.mixing, self.desk.placing) = (true, true);
            }
            if ui.add(Button::new("Sequencer").selected(self.arranging)).on_hover_text(say("The tracks", Do::Sequencer)).clicked() {
                self.arranging = !self.arranging;
            }
            if ui.add(Button::new("Keys").selected(self.piano.open)).on_hover_text(say("Play in the chosen track", Do::Piano)).clicked() {
                self.piano.toggle(&mut self.audio.controller);
            }
            ui.separator();
            let playing = self.audio.controller.playing();
            if ui.add(Button::new(if playing { "Stop" } else { "Play" }).min_size(vec2(68.0, 0.0)).selected(playing)).on_hover_text(say("The song", Do::Play)).clicked() {
                self.toggle_play();
            }
            if !playing && ui.button("To start").on_hover_text(say("Back to the start", Do::Start)).clicked() {
                self.audio.controller.stop();
            }
            let recording = self.audio.controller.recording();
            let record = Button::new(RichText::new("Record").color(if recording { PIT } else { INK })).fill(if recording { Color32::from_rgb(240, 60, 50) } else { Color32::from_rgb(92, 36, 34) });
            if ui.add(record).on_hover_text(say("What you play in the chosen track, and what comes in to the audio tracks with their R on", Do::Record)).clicked() {
                self.toggle_record();
            }
            let write = self.hand.write;
            if ui.add(Button::new("Write").selected(write)).on_hover_text(say("The knobs that are moved while the song plays, with the mouse or a MIDI controller, stay in the song", Do::Write)).clicked() {
                self.hand.write = !write;
            }
            let looping = self.project().looping.on;
            if ui.add(Button::new("Loop").selected(looping)).on_hover_text(say("Between the two marks of the ruler", Do::Loop)).clicked() {
                self.toggle_loop();
            }
            let click = self.audio.controller.click;
            if ui.add(Button::new("Click").selected(click)).on_hover_text(say("The metronome", Do::Click)).clicked() {
                self.audio.controller.set_click(!click);
            }
            ui.checkbox(&mut self.count_in, "Count-in").on_hover_text("Click before recording, and how many bars");
            if self.count_in {
                called(ui.add(DragValue::new(&mut self.count).range(1..=4).speed(0.03)), "Bars of count-in");
            }
            let step = self.audio.controller.step() as f64;
            let (bar, beat, part) = self.project().bars().place(step);
            ui.label(RichText::new(format!("{bar:>3}.{beat}.{part}")).monospace().color(LIT));
            let mut tempo = self.project().tempo;
            if self.audio.controller.following() {
                let said = self.audio.controller.outside().map_or("waits for the clock".into(), |bpm| format!("follows {bpm:.1} bpm"));
                ui.label(RichText::new(said).color(LIT)).on_hover_text(self.midi.follows.clone().unwrap_or_default());
            } else if !self.project().tempos.is_empty() {
                ui.label(RichText::new(format!("{:.1} bpm", self.project().time().bpm(step))).color(INK)).on_hover_text("The song has its own curve of tempo: its lane is over the tracks");
            } else if ui.add(DragValue::new(&mut tempo).range(30.0..=300.0).speed(0.25).max_decimals(1).suffix(" bpm")).changed() {
                let _ = self.document.drag("Tempo", &[Op::Tempo { bpm: tempo }]);
            }
            ui.separator();
            let undo = self.document.undo_label().map(|l| format!("Undo: {l}"));
            if ui.add_enabled(undo.is_some(), Button::new("Undo")).on_hover_text(undo.unwrap_or_default()).clicked() {
                self.document.undo();
            }
            let redo = self.document.redo_label().map(|l| format!("Redo: {l}"));
            if ui.add_enabled(redo.is_some(), Button::new("Redo")).on_hover_text(redo.unwrap_or_default()).clicked() {
                self.document.redo();
            }
            if !self.mixing && !self.rack.equalizers && ui.add(Button::new("Cables").selected(self.rack.back)).on_hover_text(say("Turn the rack around", Do::Turn)).clicked() {
                self.rack.back = !self.rack.back;
            }
            ui.separator();
            let (rect, _) = ui.allocate_exact_size(vec2(120.0, 10.0), Sense::hover());
            meter(ui, rect, self.audio.controller.level(OUT));
            let load = |x: f32| format!("{:.0} %", x * 100.0);
            let costs = self.audio.controller.costs();
            let all = self.audio.controller.load();
            ui.label(RichText::new(format!("load {}", load(all))).color(if all > 0.7 { LIT } else { DIM })).on_hover_ui(|ui| {
                ui.label("What the sound takes of the time that it has. Near 100 % it breaks up. In a large song several cores share it. The heaviest, each one in its core:");
                for (id, cost) in costs.iter().take(8).filter(|c| c.1 >= 0.005) {
                    ui.label(format!("{id}: {}", load(*cost)));
                }
            });
            if ui.button("Reset").on_hover_text(say("Stops the sound engine and starts it again, with its card: if something is left sounding or there is no sound. The song does not change", Do::Reset)).clicked() {
                self.reset();
            }
            let name = self.path.as_ref().and_then(|p| p.file_stem()).map_or("untitled".into(), |n| n.to_string_lossy());
            ui.label(RichText::new(format!("{name}{}", if self.document.dirty { " •" } else { "" })).color(DIM));
        });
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
        self.shortcuts(ui);
        self.chat.attend(&mut self.document);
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

        Panel::top("bar").frame(Frame::side_top_panel(ui.style()).inner_margin(8)).show(ui, |ui| self.bar(ui));
        Panel::right("chat").default_size(320.0).min_size(240.0).show(ui, |ui| self.chat.show(ui, &self.document));
        // always there, so that nothing moves when there is something to tell
        Panel::bottom("notice").exact_size(20.0).resizable(false).frame(Frame::new().fill(PIT).inner_margin(Margin::symmetric(8, 2))).show(ui, |ui| {
            let notice = self.notice.as_deref().unwrap_or_default();
            ui.add(Label::new(RichText::new(notice).color(LIT).size(12.0)).truncate());
        });
        let mut actions = Vec::new();
        if !self.mixing || self.toned.is_some() {
            screen::keys(ui.ctx(), self.document.project(), &mut actions);
        }
        let dark = Frame::new().fill(Color32::from_rgb(18, 18, 20));
        if self.arranging {
            let tall = ui.available_height();
            let ask = Panel::bottom("sequencer")
                .default_size(274.0)
                .size_range(120.0..=(tall - 160.0).max(140.0))
                .resizable(true)
                .frame(Frame::new().fill(Color32::from_rgb(34, 35, 39)).inner_margin(6))
                .show(ui, |ui| self.sequencer.show(ui, self.document.project(), self.document.takes(), &self.audio.controller, &mut actions))
                .inner;
            if let Some(Ask::Seek(step)) = ask {
                self.audio.controller.seek(step);
            }
        }
        if self.piano.open {
            Panel::bottom("piano").exact_size(piano::TALL).resizable(false).frame(Frame::new().fill(Color32::from_rgb(26, 27, 30)).inner_margin(6)).show(ui, |ui| {
                self.piano.show(ui, self.sequencer.track(self.document.project()), &mut self.audio.controller);
            });
        }
        let middle = CentralPanel::default().frame(dark).show(ui, |ui| {
            if self.mixing { self.desk.show(ui, self.document.project(), &self.audio.controller) } else { self.rack.show(ui, self.document.project(), self.document.takes(), &self.audio.controller) }
        });
        actions.extend(middle.inner);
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
                Action::Library(id, sound) => self.library(ui.ctx(), id, sound),
                Action::Sample(id, paths, part) => self.sample(&id, paths, part),
                Action::Import(paths, track, step) => self.bring_in(paths, track.as_deref(), Some(step)),
                Action::Listen(id, part) => self.audio.controller.listen(&id, part),
                Action::Match(id, reference) => self.match_tone(ui.ctx(), id, reference),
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

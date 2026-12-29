//! Who sings while the person goes on working: it takes the phrases that a song
//! needs, one by one, and keeps their sound in this computer.

use crate::fetch;
use crate::sing::Singers;
use prodigee_core::project::Project;
use prodigee_core::sung::{self, Phrase};
use prodigee_core::{flac, sounds};
use rayon::prelude::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};

/// How long the network stays in memory with nothing to sing.
const IDLE: Duration = Duration::from_secs(120);
/// What the sound of the phrases can take in this computer.
const ROOM: u64 = 1 << 30;

#[derive(Default)]
struct Shared {
    wanted: Mutex<Vec<Phrase>>,
    /// Those that have no sketch to be heard meanwhile.
    drawing: Mutex<Vec<Phrase>>,
    call: Condvar,
    /// The one that is being sung.
    now: Mutex<Option<u64>>,
    /// Phrases that were sung since it was made.
    sung: AtomicUsize,
    over: AtomicBool,
    said: Mutex<Option<String>>,
}

impl Shared {
    fn wants(&self, key: u64) -> bool {
        !self.over.load(Relaxed) && self.wanted.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|p| p.key == key)
    }
}

pub struct Choir {
    shared: Arc<Shared>,
    seen: usize,
    /// How the song was when it was last looked at.
    project: Option<Project>,
    all: usize,
    keys: Vec<u64>,
    rough: usize,
}

impl Default for Choir {
    fn default() -> Self {
        Choir::new(|| {})
    }
}

/// Where the sound of the phrases is kept.
fn folder() -> Option<PathBuf> {
    if let Some(folder) = std::env::var_os("PRODIGEE_SUNG") {
        return Some(folder.into());
    }
    let home = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))?;
    Some(home.join("prodigee/sung"))
}

fn file(key: u64) -> Option<PathBuf> {
    Some(folder()?.join(format!("{key:016x}.flac")))
}

/// Those that were sung another day.
fn remember(p: &Phrase) -> bool {
    if sung::get(p.key).is_some() {
        return true;
    }
    let Some(take) = file(p.key).and_then(|f| std::fs::read(f).ok()).and_then(|d| sounds::read(&d).ok()) else { return false };
    sung::put(p.key, Arc::new(take));
    true
}

/// Takes away the oldest when there are too many.
fn tidy() {
    let Some(files) = folder().and_then(|f| std::fs::read_dir(f).ok()) else { return };
    let mut all: Vec<(SystemTime, u64, PathBuf)> = files.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "flac")).filter_map(|f| f.metadata().ok().map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), f.path()))).collect();
    all.sort();
    let mut size: u64 = all.iter().map(|f| f.1).sum();
    for (_, long, path) in all {
        if size <= ROOM {
            break;
        }
        size -= long;
        let _ = std::fs::remove_file(path);
    }
}

fn keep(p: &Phrase, take: prodigee_core::take::Take) {
    if let Some(file) = file(p.key) {
        let data = flac::write(take.sr as u32, &take.left, &take.right, true);
        let new = file.with_extension("new");
        // if it cannot be kept it will be sung again another day
        let _ = std::fs::create_dir_all(file.parent().unwrap_or(&file)).and_then(|_| std::fs::write(&new, data)).and_then(|_| std::fs::rename(&new, &file));
    }
    sung::put(p.key, Arc::new(take));
}

/// Half of the processors: the other half is for the song that sounds.
fn hands() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 16)
}

fn work(shared: &Shared, told: &dyn Fn()) {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(hands()).thread_name(|i| format!("choir {i}")).build();
    let Ok(pool) = pool else { return };
    let mut singers: Option<Singers> = None;
    let mut fresh = 0;
    while !shared.over.load(Relaxed) {
        // first something that can be heard, and at once
        let drawing = std::mem::take(&mut *shared.drawing.lock().unwrap_or_else(|e| e.into_inner()));
        if !drawing.is_empty() {
            pool.install(|| sketch(&drawing));
            shared.sung.fetch_add(1, Relaxed);
            told();
            continue;
        }
        let next = {
            let mut wanted = shared.wanted.lock().unwrap_or_else(|e| e.into_inner());
            if wanted.is_empty() && shared.drawing.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
                let (again, late) = shared.call.wait_timeout(wanted, IDLE).unwrap_or_else(|e| e.into_inner());
                wanted = again;
                if late.timed_out() {
                    singers = None;
                }
            }
            wanted.first().cloned()
        };
        let Some(phrase) = next else { continue };
        *shared.now.lock().unwrap_or_else(|e| e.into_inner()) = Some(phrase.key);
        let done = if remember(&phrase) {
            Ok(true)
        } else {
            pool.install(|| {
                if singers.is_none() {
                    singers = Some(Singers::open(&fetch::place().ok_or("there is no folder for the voices")?)?);
                }
                let who = singers.as_ref().expect("it was just opened");
                Ok::<bool, String>(who.sing(&phrase, &|_| shared.wants(phrase.key))?.map(|take| keep(&phrase, take)).is_some())
            })
        };
        *shared.now.lock().unwrap_or_else(|e| e.into_inner()) = None;
        match done {
            Ok(true) => {
                fresh += 1;
                shared.sung.fetch_add(1, Relaxed);
            }
            Ok(false) => continue,
            Err(e) => *shared.said.lock().unwrap_or_else(|e| e.into_inner()) = Some(e),
        }
        shared.wanted.lock().unwrap_or_else(|e| e.into_inner()).retain(|p| p.key != phrase.key);
        if fresh % 50 == 1 {
            tidy();
        }
        told();
    }
}

fn sketch(all: &[Phrase]) {
    all.par_iter().for_each(sung::draw);
}

impl Choir {
    /// `told` is called each time that there is a new phrase.
    pub fn new(told: impl Fn() + Send + 'static) -> Choir {
        let shared = Arc::new(Shared::default());
        let mine = shared.clone();
        // without it everything is sung as it is played
        let _ = std::thread::Builder::new().name("choir".into()).spawn(move || work(&mine, &told));
        Choir { shared, seen: 0, project: None, all: 0, keys: Vec::new(), rough: 0 }
    }

    /// To be called often: asks for what the song needs now. Says whether there is
    /// something new to be heard.
    pub fn follow(&mut self, project: &Project) -> bool {
        let mut asked = false;
        if self.project.as_ref() != Some(project) {
            let changed = self.project.as_ref().is_none_or(|old| old.modules.iter().chain(&project.modules).any(|m| m.kind == "singer"));
            self.project = Some(project.clone());
            if changed {
                self.want(sung::all(project));
                asked = true;
            }
        }
        let sung = self.shared.sung.load(Relaxed);
        let fresh = std::mem::replace(&mut self.seen, sung) != sung;
        // it looks in the disk: not each time
        if fresh || asked {
            self.rough = self.keys.iter().filter(|k| sung::get(**k).is_none()).count();
        }
        fresh
    }

    /// Looks at the song again, when the network has just come.
    pub fn again(&mut self) {
        self.project = None;
    }

    fn want(&mut self, all: Vec<Phrase>) {
        self.all = all.len();
        self.keys = all.iter().map(|p| p.key).collect();
        let drawing = all.iter().filter(|p| sung::get(p.key).is_none() && !file(p.key).is_some_and(|f| f.exists()) && sung::sketch(p.key).is_none()).cloned().collect();
        let here = fetch::here();
        let known = |p: &Phrase| file(p.key).is_some_and(|f| f.exists());
        let left: Vec<Phrase> = all.into_iter().filter(|p| sung::get(p.key).is_none() && (here || known(p))).collect();
        *self.shared.drawing.lock().unwrap_or_else(|e| e.into_inner()) = drawing;
        *self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner()) = left;
        self.shared.call.notify_all();
    }

    /// Phrases that the song has, and those that are still to be sung.
    pub fn left(&self) -> (usize, usize) {
        (self.all, self.shared.wanted.lock().unwrap_or_else(|e| e.into_inner()).len())
    }

    /// Phrases that are heard as a sketch.
    pub fn rough(&self) -> usize {
        self.rough
    }

    /// What went wrong, once.
    pub fn said(&self) -> Option<String> {
        self.shared.said.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

impl Drop for Choir {
    fn drop(&mut self) {
        self.shared.over.store(true, Relaxed);
        self.shared.call.notify_all();
    }
}

/// Sings all that a song needs, and waits for it: before writing it to a file.
/// If the network is not here they are sketches.
pub fn all(project: &Project, go_on: &dyn Fn(f32) -> bool) -> Result<(), String> {
    let left: Vec<Phrase> = sung::all(project).into_iter().filter(|p| !remember(p)).collect();
    if left.is_empty() || !fetch::here() {
        sketch(&left);
        return Ok(());
    }
    let singers = Singers::open(&fetch::place().ok_or("there is no folder for the voices")?)?;
    let many = left.len() as f32;
    for (i, phrase) in left.iter().enumerate() {
        match singers.sing(phrase, &|x| go_on((i as f32 + x) / many))? {
            Some(take) => keep(phrase, take),
            None => return Err("it was stopped".into()),
        }
    }
    Ok(())
}

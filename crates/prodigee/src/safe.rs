//! What is not saved yet, in a folder to one side: if the program or the
//! computer ends without warning, it is offered the next time.

use prodigee_core::document::Document;
use prodigee_core::live::{Aside, Recorded};
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes, used};
use prodigee_core::wav;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant, SystemTime};

/// Between one time and the next. What was recorded does not wait.
const EVERY: Duration = Duration::from_secs(8);

#[derive(Serialize, Deserialize)]
struct Page {
    /// Where the song was, if it had a file.
    path: Option<PathBuf>,
    project: serde_json::Value,
    /// The file of each take. Its name is ours: that of the take can be anything.
    takes: HashMap<String, String>,
    /// How the files start of what is being recorded.
    #[serde(default)]
    live: Option<String>,
}

/// What is being recorded, and the tracks that will have it.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Live {
    pub sound: Aside,
    pub tracks: Vec<String>,
}

/// What was in one of those.
pub struct Back {
    pub project: Project,
    pub takes: Takes,
    pub path: Option<PathBuf>,
    /// What was being recorded, for which tracks.
    pub recorded: Option<(Recorded, Vec<String>)>,
}

/// One that somebody left without saving.
pub struct Left {
    folder: PathBuf,
    /// While it is held, no other program offers it.
    lock: File,
    pub path: Option<PathBuf>,
    pub when: SystemTime,
}

/// What it was told to write: the takes that are now in files.
type Written = Result<HashMap<String, (Arc<Take>, String)>, String>;

pub struct Safe {
    root: PathBuf,
    /// It is made when there is something to keep.
    mine: Option<(PathBuf, File)>,
    kept: Option<Project>,
    takes: HashMap<String, (Arc<Take>, String)>,
    next: usize,
    writing: Option<Receiver<Written>>,
    when: Option<Instant>,
    /// The recording that goes to files now, and how it was told.
    live: Option<(String, Option<Live>)>,
    /// One that ended: its files are not needed when the song has it.
    over: Option<String>,
    lives: usize,
}

/// Where the system wants what a program keeps for itself.
pub fn root() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(std::env::home_dir()?.join(".local/state")))?;
    Some(base.join("prodigee/unsaved"))
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // it has to be there even if the light goes out
    file.write_all(data).and_then(|()| file.sync_all()).map_err(|e| format!("{}: {e}", path.display()))
}

/// The folder and what we put in it, and nothing else that there could be.
fn remove(folder: &Path) {
    for e in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if ["song.json", "song.tmp", "song.live", "lock"].contains(&&*name) || name.starts_with("take") && name.ends_with(".wav") || is_live(&name, "live") {
            let _ = fs::remove_file(e.path());
        }
    }
    let _ = fs::remove_dir(folder);
}

fn is_live(name: &str, start: &str) -> bool {
    name.starts_with(start) && (name.ends_with(".raw") || name.ends_with(".json"))
}

impl Safe {
    pub fn new(root: PathBuf) -> Safe {
        Safe { root, mine: None, kept: None, takes: HashMap::new(), next: 1, writing: None, when: None, live: None, over: None, lives: 0 }
    }

    /// Those that nobody has open, the last one first.
    pub fn left(&self) -> Vec<Left> {
        let mut all = Vec::new();
        for e in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let folder = e.path();
            let Ok(lock) = File::options().write(true).open(folder.join("lock")) else { continue };
            if lock.try_lock().is_err() {
                continue;
            }
            let song = folder.join("song.json");
            let Ok(when) = fs::metadata(&song).and_then(|m| m.modified()) else {
                // it ended before having anything
                remove(&folder);
                continue;
            };
            let page = fs::read(&song).ok().and_then(|d| serde_json::from_slice::<Page>(&d).ok());
            all.push(Left { folder, lock, path: page.and_then(|p| p.path), when });
        }
        all.sort_by_key(|l| std::cmp::Reverse(l.when));
        all
    }

    /// What it had. From here on its folder is ours, and it is still there until
    /// the song is saved.
    pub fn take_back(&mut self, left: Left) -> Result<Back, (Left, String)> {
        let read = || -> Result<_, String> {
            let page: Page = fs::read(left.folder.join("song.json")).map_err(|e| e.to_string()).and_then(|d| serde_json::from_slice(&d).map_err(|e| e.to_string()))?;
            let project = Project::from_json(&page.project.to_string())?;
            let mut takes = HashMap::new();
            for (name, file) in page.takes {
                if file.contains(['/', '\\']) {
                    return Err(format!("{file} is not one of ours"));
                }
                let take = fs::read(left.folder.join(&file)).map_err(|e| e.to_string()).and_then(|d| wav::read(&d)).map_err(|e| format!("{file}: {e}"))?;
                takes.insert(name, (Arc::new(take), file));
            }
            // the song without it is better than nothing
            let recorded = page.live.as_ref().filter(|l| !l.contains(['/', '\\'])).and_then(|l| {
                let mut live: Live = serde_json::from_slice(&fs::read(left.folder.join(format!("{l}.json"))).ok()?).ok()?;
                for (_, _, file) in &mut live.sound.sounds {
                    *file = left.folder.join(file.file_name()?);
                }
                Some((live.sound.read().ok()?, live.tracks))
            });
            Ok((Back { project, takes: Takes::new(), path: page.path, recorded }, takes, page.live))
        };
        let (mut back, takes, live) = match read() {
            Ok(all) => all,
            Err(e) => return Err((left, e)),
        };
        self.forget();
        self.next = takes.values().filter_map(|(_, f)| f.strip_prefix("take")?.strip_suffix(".wav")?.parse::<usize>().ok()).max().unwrap_or(0) + 1;
        self.takes = takes;
        self.mine = Some((left.folder, left.lock));
        self.kept = Some(back.project.clone());
        self.lives = live.as_ref().and_then(|l| l.strip_prefix("live")?.parse().ok()).unwrap_or(0);
        self.over = live;
        back.takes = self.takes.iter().map(|(name, (take, _))| (name.clone(), take.clone())).collect();
        Ok(back)
    }

    /// Something is going to be recorded: how its files have to start.
    pub fn begin(&mut self, document: &Document, path: Option<&Path>) -> Result<PathBuf, String> {
        if let Some(Ok(Ok(takes))) = self.writing.take().map(|w| w.recv()) {
            self.takes = takes;
        }
        let folder = self.folder()?;
        self.lives += 1;
        let name = format!("live{}", self.lives);
        self.live = Some((name.clone(), None));
        self.put(document, path)?;
        Ok(folder.join(name))
    }

    /// To be called often, with what is being recorded. An error is told once.
    pub fn look(&mut self, document: &Document, path: Option<&Path>, live: Option<Live>) -> Result<(), String> {
        match (&mut self.live, live) {
            (Some((name, told)), Some(live)) => {
                if told.as_ref() != Some(&live) && let Some((folder, _)) = &self.mine {
                    let aside = folder.join("song.live");
                    let done = serde_json::to_vec(&live).map_err(std::io::Error::from).and_then(|d| fs::write(&aside, d)).and_then(|()| fs::rename(&aside, folder.join(format!("{name}.json"))));
                    *told = Some(live);
                    done.map_err(|e| format!("What is recorded could not be kept aside: {e}"))?;
                }
            }
            (Some(_), None) => self.over = self.live.take().map(|l| l.0),
            _ => {}
        }
        if let Some(writing) = &self.writing {
            match writing.try_recv() {
                Err(TryRecvError::Empty) => return Ok(()),
                Ok(Ok(takes)) => self.takes = takes,
                Ok(Err(e)) => {
                    self.writing = None;
                    return Err(format!("What is not saved could not be kept aside: {e}"));
                }
                Err(TryRecvError::Disconnected) => {}
            }
            self.writing = None;
        }
        if !document.dirty {
            if self.live.is_none() {
                self.forget();
            }
            return Ok(());
        }
        let recorded = self.over.is_some() || used(document.project(), document.takes()).any(|(n, t)| self.takes.get(n).is_none_or(|k| !Arc::ptr_eq(&k.0, t)));
        if !recorded && self.when.is_some_and(|w| w.elapsed() < EVERY) || !recorded && self.kept.as_ref() == Some(document.project()) {
            return Ok(());
        }
        self.put(document, path)
    }

    fn folder(&mut self) -> Result<PathBuf, String> {
        Ok(match &self.mine {
            Some((folder, _)) => folder.clone(),
            None => {
                let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis());
                let folder = self.root.join(format!("{now}-{}", std::process::id()));
                let made = fs::create_dir_all(&folder).and_then(|()| File::create(folder.join("lock"))).map_err(|e| format!("What is not saved cannot be kept aside: {}: {e}", folder.display()))?;
                // where there are no locks, another program could offer it
                let _ = made.try_lock();
                self.mine = Some((folder.clone(), made));
                folder
            }
        })
    }

    fn put(&mut self, document: &Document, path: Option<&Path>) -> Result<(), String> {
        self.when = Some(Instant::now());
        self.kept = Some(document.project().clone());
        let folder = self.folder()?;
        let used: Vec<_> = used(document.project(), document.takes()).map(|(n, t)| (n.clone(), t.clone())).collect();
        let mut takes = HashMap::new();
        let mut new = Vec::new();
        for (name, take) in used {
            let file = match self.takes.get(&name) {
                Some((old, file)) if Arc::ptr_eq(old, &take) => file.clone(),
                _ => {
                    self.next += 1;
                    let file = format!("take{}.wav", self.next - 1);
                    new.push((file.clone(), take.clone()));
                    file
                }
            };
            takes.insert(name, (take, file));
        }
        let (project, path) = (document.project().clone(), path.map(Path::to_path_buf));
        let (live, over) = (self.live.as_ref().map(|l| l.0.clone()), self.over.take());
        let (give, writing) = channel();
        self.writing = Some(writing);
        std::thread::spawn(move || {
            let all = || -> Written {
                for (file, take) in new {
                    let mut data = Vec::new();
                    wav::write(&mut data, take.sr as u32, &take.left, &take.right, wav::Format::Float).map_err(|e| e.to_string())?;
                    write(&folder.join(file), &data)?;
                }
                let project = serde_json::from_str(&project.to_json()).map_err(|e| e.to_string())?;
                let page = Page { path, project, takes: takes.iter().map(|(n, t)| (n.clone(), t.1.clone())).collect(), live };
                // never half of it
                let aside = folder.join("song.tmp");
                write(&aside, &serde_json::to_vec(&page).map_err(|e| e.to_string())?)?;
                fs::rename(&aside, folder.join("song.json")).map_err(|e| e.to_string())?;
                if let Some(over) = over {
                    // not those of `live12` with those of `live1`
                    let ours = |name: &str| is_live(name, &format!("{over}-")) || is_live(name, &format!("{over}."));
                    fs::read_dir(&folder).into_iter().flatten().flatten().filter(|e| ours(&e.file_name().to_string_lossy())).for_each(|e| {
                        let _ = fs::remove_file(e.path());
                    });
                }
                Ok(takes)
            };
            let _ = give.send(all());
        });
        Ok(())
    }

    /// The program ends without a person to ask: what is not saved stays there.
    pub fn rest(&mut self, document: &Document, path: Option<&Path>) -> Result<(), String> {
        if !document.dirty {
            self.forget();
            return Ok(());
        }
        if let Some(Ok(Ok(takes))) = self.writing.take().map(|w| w.recv()) {
            self.takes = takes;
        }
        self.put(document, path)?;
        self.writing.take().map_or(Ok(()), |w| w.recv().map_err(|e| e.to_string())?.map(|takes| self.takes = takes))
    }

    /// It is saved, or it is not wanted.
    pub fn forget(&mut self) {
        if let Some(writing) = self.writing.take() {
            // it would leave its files after us
            let _ = writing.recv();
        }
        if let Some((folder, _lock)) = self.mine.take() {
            remove(&folder);
        }
        self.kept = None;
        self.when = None;
        (self.live, self.over) = (None, None);
        self.takes.clear();
    }
}

impl Left {
    pub fn throw_away(self) {
        remove(&self.folder);
    }

    /// Its name, and how long ago it was.
    pub fn says(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_stem()).map_or("A song without a name".into(), |n| n.to_string_lossy().into_owned());
        let minutes = self.when.elapsed().unwrap_or_default().as_secs() / 60;
        let ago = match minutes {
            0 => "less than a minute ago".into(),
            1 => "a minute ago".into(),
            2..120 => format!("{minutes} minutes ago"),
            120..2880 => format!("{} hours ago", minutes / 60),
            _ => format!("{} days ago", minutes / 1440),
        };
        format!("{name}, {ago}")
    }
}

//! What is not saved yet, in a folder to one side: if the program or the
//! computer ends without warning, it is offered the next time.

use prodigee_core::document::Document;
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
        if ["song.json", "song.tmp", "lock"].contains(&&*name) || name.starts_with("take") && name.ends_with(".wav") {
            let _ = fs::remove_file(e.path());
        }
    }
    let _ = fs::remove_dir(folder);
}

impl Safe {
    pub fn new(root: PathBuf) -> Safe {
        Safe { root, mine: None, kept: None, takes: HashMap::new(), next: 1, writing: None, when: None }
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
    pub fn take_back(&mut self, left: Left) -> Result<(Project, Takes, Option<PathBuf>), (Left, String)> {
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
            Ok((project, takes, page.path))
        };
        let (project, takes, path) = match read() {
            Ok(all) => all,
            Err(e) => return Err((left, e)),
        };
        self.forget();
        self.next = takes.values().filter_map(|(_, f)| f.strip_prefix("take")?.strip_suffix(".wav")?.parse::<usize>().ok()).max().unwrap_or(0) + 1;
        self.takes = takes;
        self.mine = Some((left.folder, left.lock));
        self.kept = Some(project.clone());
        Ok((project, self.takes.iter().map(|(name, (take, _))| (name.clone(), take.clone())).collect(), path))
    }

    /// To be called often. An error is told once.
    pub fn look(&mut self, document: &Document, path: Option<&Path>) -> Result<(), String> {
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
            self.forget();
            return Ok(());
        }
        let used: Vec<_> = used(document.project(), document.takes()).map(|(n, t)| (n.clone(), t.clone())).collect();
        let recorded = used.iter().any(|(n, t)| self.takes.get(n).is_none_or(|k| !Arc::ptr_eq(&k.0, t)));
        if !recorded && self.when.is_some_and(|w| w.elapsed() < EVERY) || !recorded && self.kept.as_ref() == Some(document.project()) {
            return Ok(());
        }
        self.when = Some(Instant::now());
        self.kept = Some(document.project().clone());
        let folder = match &self.mine {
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
        };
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
                let page = Page { path, project, takes: takes.iter().map(|(n, t)| (n.clone(), t.1.clone())).collect() };
                // never half of it
                let aside = folder.join("song.tmp");
                write(&aside, &serde_json::to_vec(&page).map_err(|e| e.to_string())?)?;
                fs::rename(&aside, folder.join("song.json")).map_err(|e| e.to_string())?;
                Ok(takes)
            };
            let _ = give.send(all());
        });
        Ok(())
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

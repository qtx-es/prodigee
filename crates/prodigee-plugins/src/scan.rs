//! Looks for plugins in the folders of always. Each one is opened in a process
//! apart, because one that breaks must not take the program with it.

use crate::instance::Card;
use crate::{Format, Found, Knob, home, make};
use prodigee_core::catalog::{self, PLUGIN_OUTS, Param, Place, Spec, Track, choice, leak, lin, log, whole};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Where each format is looked for.
pub fn folders(format: Format) -> Vec<PathBuf> {
    let (variable, names): (&str, &[&str]) = match format {
        Format::Clap => ("CLAP_PATH", &["clap"]),
        Format::Vst3 => ("VST3_PATH", &["vst3"]),
        Format::Vst2 => ("VST_PATH", &["vst", "lxvst"]),
        Format::Lv2 => ("LV2_PATH", &["lv2"]),
        Format::Ladspa => ("LADSPA_PATH", &["ladspa"]),
    };
    let mut all: Vec<PathBuf> = std::env::var_os(variable).map(|v| std::env::split_paths(&v).collect()).unwrap_or_default();
    let home = std::env::home_dir();
    for name in names {
        all.extend(home.iter().map(|h| h.join(format!(".{name}"))));
        all.extend(["/usr/lib", "/usr/lib64", "/usr/local/lib", "/usr/local/lib64", "/usr/lib/x86_64-linux-gnu"].map(|f| Path::new(f).join(name)));
    }
    // some of them are the same folder with two names
    let mut seen = Vec::new();
    all.retain(|f| f.canonicalize().is_ok_and(|real| {
        let new = !seen.contains(&real);
        seen.push(real);
        new
    }));
    all
}

fn files(format: Format, folder: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    let Ok(list) = std::fs::read_dir(folder) else { return };
    let mut list: Vec<_> = list.flatten().map(|e| e.path()).collect();
    list.sort();
    for path in list {
        let end = path.extension().and_then(OsStr::to_str).unwrap_or("").to_lowercase();
        let is = match format {
            Format::Clap => end == "clap" && path.is_file(),
            Format::Vst3 => end == "vst3",
            Format::Lv2 => path.join("manifest.ttl").is_file(),
            Format::Vst2 | Format::Ladspa => end == "so" && path.is_file(),
        };
        if is {
            out.push(path);
        } else if path.is_dir() && deep > 0 {
            files(format, &path, deep - 1, out);
        }
    }
}

/// Opens a file and tells what is in it. If it breaks, all does.
pub fn look(format: Format, path: &Path) -> Result<Vec<Found>, String> {
    let ids = match format {
        Format::Clap => crate::clap::ids(path)?,
        Format::Vst3 => crate::vst3::ids(path)?,
        Format::Vst2 => vec![String::new()],
        Format::Lv2 => crate::lv2::ids(path)?,
        Format::Ladspa => crate::ladspa::ids(path)?,
    };
    let look = |id: &String| home::at_home(|| {
        crate::LOOKING.set(true);
        let made = make(format, path, id).map(|p| p.found().clone());
        crate::LOOKING.set(false);
        made
    });
    let all: Vec<_> = ids.iter().map(look).collect();
    // of a file with many, those that work
    match all.iter().find(|a| a.is_ok()) {
        None => all.into_iter().next().unwrap_or(Ok(Found { format, path: path.into(), id: String::new(), name: String::new(), vendor: String::new(), notes: false, sends: false, player: false, inputs: vec![], outputs: vec![], knobs: vec![], window: false })).map(|_| Vec::new()),
        Some(_) => Ok(all.into_iter().flatten().collect()),
    }
}

const MARK: &str = "prodigee found: ";

/// What the process apart does: `prodigee --look clap file`.
pub fn answer(format: &str, path: &Path) -> Result<(), String> {
    let format = Format::ALL.into_iter().find(|f| f.key() == format).ok_or("that is not a format")?;
    let found: Result<Vec<Found>, String> = look(format, path);
    println!("\n{MARK}{}", serde_json::to_string(&found).map_err(|e| e.to_string())?);
    // without taking down what could break on the way out
    let _ = std::io::Write::flush(&mut std::io::stdout());
    // SAFETY: nothing of ours is left to be written
    unsafe { libc::_exit(0) }
}

fn ask(program: &Path, format: Format, path: &Path) -> Result<Vec<Found>, String> {
    let mut child = Command::new(program).arg("--look").arg(format.key()).arg(path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut pipe = child.stdout.take().expect("it was asked for");
    let reader = std::thread::spawn(move || {
        let mut all = Vec::new();
        let _ = pipe.read_to_end(&mut all);
        String::from_utf8_lossy(&all).into_owned()
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => break status,
            None if start.elapsed() > Duration::from_secs(60) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("it does not answer".into());
            }
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    };
    let said = reader.join().map_err(|_| "it could not be read")?;
    match said.lines().rev().find_map(|l| l.strip_prefix(MARK)) {
        Some(found) => serde_json::from_str::<Result<_, _>>(found).unwrap_or_else(|e| Err(e.to_string())),
        None => Err(format!("it broke ({status})")),
    }
}

/// What is remembered of each file.
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    format: Format,
    path: PathBuf,
    /// When it was changed.
    time: u64,
    found: Vec<Found>,
    problem: Option<String>,
}

fn time(path: &Path) -> u64 {
    let of = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis() as u64);
    // of a folder, also what it has inside
    let mut last = of(path);
    if path.is_dir() {
        for e in std::fs::read_dir(path).into_iter().flatten().flatten() {
            last = last.max(time(&e.path()));
        }
    }
    last
}

fn memory() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".cache")))?;
    Some(base.join("prodigee/plugins-2.json"))
}

fn remembered() -> Vec<Entry> {
    memory().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

static LOOKING: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicUsize = AtomicUsize::new(0);
static BROKEN: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());

/// It is looking for them now.
pub fn looking() -> bool {
    LOOKING.load(Relaxed)
}

/// Another number when there are others.
pub fn revision() -> usize {
    REVISION.load(Relaxed)
}

/// Those that could not be opened, and why.
pub fn broken() -> Vec<(PathBuf, String)> {
    BROKEN.lock().map(|b| b.clone()).unwrap_or_default()
}

/// Those that are known are ready at once; the rest is looked for meanwhile.
/// `again`: also those that did not work.
pub fn start(program: PathBuf, again: bool) {
    if LOOKING.swap(true, Relaxed) {
        return;
    }
    crate::host(program.clone());
    let old = remembered();
    // one that was taken out is not offered
    old.iter().filter(|e| e.path.exists()).flat_map(|e| &e.found).for_each(|f| {
        register(f);
    });
    std::thread::spawn(move || {
        scan(old, again, |format, path| ask(&program, format, path));
        LOOKING.store(false, Relaxed);
    });
}

fn scan(old: Vec<Entry>, again: bool, ask: impl Fn(Format, &Path) -> Result<Vec<Found>, String> + Sync) {
    let mut all = Vec::new();
    for format in Format::ALL {
        for folder in folders(format) {
            let mut list = Vec::new();
            files(format, &folder, 5, &mut list);
            all.extend(list.into_iter().map(|p| (format, p)));
        }
    }
    let next = AtomicUsize::new(0);
    let entries = Mutex::new(Vec::new());
    let news = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((format, path)) = all.get(next.fetch_add(1, Relaxed)) {
                    let time = time(path);
                    let known = old.iter().find(|e| e.format == *format && e.path == *path && e.time == time && (e.problem.is_none() || !again));
                    let entry = known.cloned().unwrap_or_else(|| {
                        news.store(true, Relaxed);
                        let (found, problem) = match ask(*format, path) {
                            Ok(found) => (found, None),
                            Err(e) => (Vec::new(), Some(e)),
                        };
                        found.iter().for_each(|f| {
                            register(f);
                        });
                        Entry { format: *format, path: path.clone(), time, found, problem }
                    });
                    if let Ok(mut all) = entries.lock() {
                        all.push(entry);
                    }
                }
            });
        }
    });
    let mut entries = entries.into_inner().unwrap_or_default();
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    if let Ok(mut broken) = BROKEN.lock() {
        *broken = entries.iter().filter_map(|e| Some((e.path.clone(), e.problem.clone()?))).collect();
    }
    if (news.load(Relaxed) || entries.len() != old.len())
        && let Some(path) = memory()
        && let Some(folder) = path.parent()
        && std::fs::create_dir_all(folder).is_ok()
        && let Ok(text) = serde_json::to_vec(&entries)
    {
        // another one could be reading it
        let half = path.with_extension(format!("{}.half", std::process::id()));
        if std::fs::write(&half, text).is_ok() {
            let _ = std::fs::rename(&half, &path);
        }
    }
}

fn param(k: &Knob) -> Param {
    let (label, unit) = (leak(&k.name), leak(&k.unit));
    let group = leak(if k.group.is_empty() { "Controls" } else { &k.group });
    // what they say of themselves can be anything
    let low = if k.min.is_finite() { k.min.clamp(-1e30, 1e30) } else { 0.0 };
    let (min, max) = (low as f32, if k.max > low { k.max.min(1e31) } else { low + 1.0 } as f32);
    let default = if k.default.is_finite() { (k.default as f32).clamp(min, max) } else { min };
    let mut p = if k.names.len() > 1 && k.min == 0.0 {
        choice(label, group, k.names.iter().map(|n| leak(n)).collect::<Vec<_>>().leak(), default as usize)
    } else if k.whole {
        whole(label, group, min, max, default, unit)
    } else if k.log && k.min > 0.0 {
        log(label, group, min, max, default, unit)
    } else {
        lin(label, group, min, max, default, unit)
    };
    p.texts = k.texts.iter().map(|t| leak(t)).collect::<Vec<_>>().leak();
    p.key(leak(&k.key))
}

/// Makes it a module of the catalog.
pub fn register(found: &Found) -> &'static Spec {
    if found.sends && !found.player {
        // the same one can also go before an instrument
        register_one(&Found { player: true, ..found.clone() });
    }
    register_one(found)
}

fn register_one(found: &Found) -> &'static Spec {
    static KNOWN: Mutex<Vec<(Arc<Found>, &'static Spec)>> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let kind = found.kind();
    if let Some((_, spec)) = known.iter().find(|(f, _)| **f == *found) {
        return spec;
    }
    known.retain(|(f, _)| f.kind() != kind);
    let kind = leak(&kind);
    let mut params: Vec<Param> = found.knobs.iter().map(param).collect();
    if found.player && params.iter().all(|p| p.key != "on") {
        params.push(choice("On", "Notes", &["off", "on"], 1).key("on"));
    }
    let params: &'static [Param] = params.leak();
    let what = if found.player { "Changes the notes that go to an instrument, or makes others" } else if found.notes { "Instrument" } else { "Effect" };
    let by = if found.vendor.is_empty() { String::new() } else { format!(" by {}", found.vendor) };
    const COLORS: [[u8; 3]; 8] = [[62, 74, 92], [84, 66, 58], [58, 84, 72], [82, 60, 84], [88, 80, 56], [56, 80, 88], [92, 62, 70], [70, 70, 76]];
    let color = COLORS[found.vendor.bytes().chain(found.name.bytes()).fold(7usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % 8];
    let card: &'static Card = Box::leak(Box::new(Card { found: found.clone(), params, kind }));
    let maker: &'static dyn catalog::Maker = card;
    let spec = catalog::register(Spec {
        kind,
        title: leak(&found.name),
        about: leak(&format!("{what}{by}, a {} plugin of this computer", found.format.title())),
        color,
        params,
        inputs: if found.player { catalog::plugin_inputs(0, true) } else { catalog::plugin_inputs(found.inputs.len().min(2) as u8, found.notes) },
        outputs: if found.player { catalog::PLAYS } else { catalog::plugin_outputs(found.outputs.len().min(PLUGIN_OUTS as usize) as u8) },
        track: if found.notes && !found.player { Track::Notes } else { Track::None },
        place: Place::Rack,
        buses: 0,
        presets: &[],
        sampler: false,
        zones: 0,
        latency: |_| 0,
        plugin: Some(maker),
        build: |_| unreachable!("the plugin builds it"),
    });
    known.push((Arc::new(found.clone()), spec));
    REVISION.fetch_add(1, Relaxed);
    spec
}

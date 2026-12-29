//! Instruments recorded from the real ones, which come with prodigee: a folder
//! with their sounds and `library.json`, that says how they are played. See
//! `library/CREDITS.md` for who recorded them. A song only keeps their names.

use crate::catalog::{SAMPLE_GROUP, Scale};
use crate::modules::{beat_drum, crossroads, neighbours, pads};
use crate::ops::Op;
use crate::project::{Module, Project, Zone};
use crate::take::{Take, Takes};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// How the names of its takes start.
pub const MARK: &str = "library/";

#[derive(Deserialize)]
pub struct Sound {
    pub key: String,
    pub title: String,
    pub group: String,
    pub about: String,
    /// Each key is another thing, as in a drum kit.
    pub kit: bool,
    level: f32,
    params: String,
    /// The name of each piece of a kit and its note.
    #[serde(default)]
    pub pieces: Vec<(String, u8)>,
    pub credits: Vec<String>,
    pub zones: Vec<Zone>,
}

#[derive(Deserialize)]
pub struct Credit {
    pub name: String,
    pub author: String,
    pub license: String,
    pub url: String,
}

#[derive(Default, Deserialize)]
pub struct Library {
    #[serde(skip)]
    folder: PathBuf,
    pub credits: BTreeMap<String, Credit>,
    pub sounds: Vec<Sound>,
}

/// Where it can be, the first one first.
pub fn folders() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::env::var_os("PRODIGEE_LIBRARY").map(PathBuf::from).into_iter().collect();
    if let Ok(exe) = std::env::current_exe() {
        for up in exe.ancestors().skip(1).take(5) {
            all.extend([up.join("library"), up.join("share/prodigee/library")]);
        }
    }
    all.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library"));
    let home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    all.extend(home.map(|h| h.join("prodigee/library")));
    all.extend(["/usr/local/share/prodigee/library", "/usr/share/prodigee/library"].map(PathBuf::from));
    all
}

/// One of its files, from the first folder that has it.
pub fn file(name: &str) -> Option<Vec<u8>> {
    folders().into_iter().find_map(|folder| std::fs::read(folder.join(name)).ok())
}

/// Empty if it is not in this computer.
pub fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        folders().into_iter().find_map(|folder| {
            let read: Library = serde_json::from_slice(&std::fs::read(folder.join("library.json")).ok()?).ok()?;
            Some(Library { folder, ..read })
        }).unwrap_or_default()
    })
}

pub fn sound(key: &str) -> Result<&'static Sound, String> {
    let all = &library().sounds;
    if all.is_empty() {
        return Err("the library of recorded instruments is not here: its folder `library` goes beside the program".into());
    }
    all.iter().find(|s| s.key == key).ok_or_else(|| format!("there is no sound `{key}` in the library; it has: {}", all.iter().map(|s| s.key.as_str()).collect::<Vec<_>>().join(", ")))
}

/// The groups in their order.
pub fn groups() -> Vec<&'static str> {
    let mut groups: Vec<&str> = Vec::new();
    for s in &library().sounds {
        if !groups.contains(&s.group.as_str()) {
            groups.push(&s.group);
        }
    }
    groups
}

/// For the AI: what there is.
pub fn describe() -> String {
    library().sounds.iter().map(|s| {
        let ends = (s.zones.iter().map(|z| z.low).min().unwrap_or(0), s.zones.iter().map(|z| z.high).max().unwrap_or(127));
        format!("- {} ({}): {}. Keys {}-{}\n", s.key, s.group, s.about, ends.0, ends.1)
    }).collect()
}

/// Whether a kind of module can have this sound.
pub fn fits(module: &Module, sound: &Sound) -> bool {
    match module.kind.as_str() {
        "sampler" => true,
        "pads" | "beat_drum" => sound.kit,
        "slicer" => false,
        _ => module.spec().sampler && !sound.kit,
    }
}

/// The sound of the library that a module has now, if it is as it came.
pub fn of(module: &Module) -> Option<&'static Sound> {
    let first = module.zones.first().filter(|z| z.take.starts_with(MARK))?;
    library().sounds.iter().find(|s| {
        let has = |z: &Zone| s.zones.iter().any(|o| o.take == z.take);
        has(first) && match module.kind.as_str() {
            "sampler" => s.zones.len() == module.zones.len() && s.zones.iter().zip(&module.zones).all(|(a, b)| a.take == b.take),
            _ => module.zones.iter().all(has),
        }
    })
}

/// A sound in a module: its samples and its knobs, as a preset.
pub fn put(module: &mut Module, key: &str) -> Result<(), String> {
    let sound = sound(key)?;
    if !fits(module, sound) {
        return Err(format!("`{}` ({}) cannot play `{key}`", module.id, module.kind));
    }
    let spec = module.spec();
    let set = |module: &mut Module, key: &str, value: f32| {
        if spec.param(key).is_some() {
            module.params.insert(key.into(), value);
        }
    };
    match module.kind.as_str() {
        "sampler" => {
            for p in spec.params.iter().filter(|p| p.group != SAMPLE_GROUP) {
                module.params.insert(p.key.into(), p.default);
            }
            // the melt of the loops is already in the recordings
            for (key, value) in [("fade", 0.0), ("voices", 32.0), ("vel", 0.85), ("release", if sound.kit { 20.0 } else { 0.3 }), ("level", sound.level)] {
                set(module, key, value);
            }
            for word in sound.params.split_whitespace() {
                let (key, value) = word.split_once('=').ok_or("a parameter of the library is not key=value")?;
                let p = spec.param(key).ok_or_else(|| format!("there is no parameter `{key}`"))?;
                let value = match p.scale {
                    Scale::Choice(names) => names.iter().position(|n| n.replace(' ', "_") == value).map(|i| i as f32),
                    _ => value.parse().ok(),
                };
                set(module, key, value.ok_or_else(|| format!("`{word}` is not a value"))?);
            }
            module.zones = sound.zones.clone();
        }
        "pads" => {
            let last = pads::FIRST + pads::PADS as u8 - 1;
            let mut keys: Vec<u8> = sound.zones.iter().map(|z| z.low).collect();
            keys.sort_unstable();
            keys.dedup();
            // those that are already in their place stay there, and the others fill the rest
            let (there, others): (Vec<u8>, Vec<u8>) = keys.into_iter().partition(|k| (pads::FIRST..=last).contains(k));
            let mut free = (pads::FIRST..=last).filter(|k| !there.contains(k)).collect::<Vec<_>>().into_iter();
            // with most of them in place, a kit is a kit: the pads that it lacks are left to the calculated ones
            let moved: Vec<(u8, u8)> = if there.len() >= 8 { Vec::new() } else { others.into_iter().zip(&mut free).collect() };
            module.zones = Vec::new();
            for (from, to) in there.iter().map(|k| (*k, *k)).chain(moved) {
                let n = to - pads::FIRST + 1;
                let mine = sound.zones.iter().filter(|z| z.low == from);
                module.zones.extend(mine.map(|z| Zone { root: to as f32, low: to, high: to, pan: 0.0, ..z.clone() }));
                let first = sound.zones.iter().find(|z| z.low == from);
                set(module, &format!("p{n}_sound"), 0.0);
                set(module, &format!("p{n}_pitch"), 0.0);
                set(module, &format!("p{n}_decay"), 1.0);
                set(module, &format!("p{n}_pan"), first.map_or(0.0, |z| z.pan));
                set(module, &format!("p{n}_choke"), first.map_or(0.0, |z| z.choke as f32));
            }
        }
        // a chip for each piece: the loudest hit
        "beat_drum" => {
            module.zones = Vec::new();
            for (_, key) in beat_drum::PADS {
                let loudest = sound.zones.iter().filter(|z| z.low == key).max_by(|a, b| a.hard.total_cmp(&b.hard));
                module.zones.extend(loudest.map(|z| Zone { soft: 0.0, hard: 1.0, turn: 0, choke: 0, pan: 0.0, ..z.clone() }));
            }
            if module.zones.is_empty() {
                return Err(format!("`{key}` has none of the pieces of `{}`", module.id));
            }
        }
        // those that play one sample have one of the middle, not the softest
        _ => {
            let near = sound.zones.iter().min_by(|a, b| {
                let far = |z: &Zone| (z.root - 60.0).abs() + (z.hard - 0.8).abs() * 3.0;
                far(a).total_cmp(&far(b))
            });
            let near = near.ok_or("it has no samples")?;
            if spec.zones > 0 {
                module.zones = vec![Zone { low: 0, high: 127, soft: 0.0, hard: 1.0, turn: 0, gain: 0.0, ..near.clone() }];
                return Ok(());
            }
            module.sample = Some(near.take.clone());
            set(module, "root", near.root);
            if near.loop_end > near.loop_start && spec.param("looping").is_some() && near.looping != Default::default() {
                set(module, "looping", 1.0);
                set(module, "loop_start", near.loop_start);
                set(module, "loop_end", near.loop_end);
            }
            let plays = |key: &str| spec.param(key).zip(module.params.get(key)).is_some_and(|(p, v)| matches!(p.show(*v).as_str(), "sample" | "grains"));
            if let Some(p) = spec.param("a_engine")
                && !plays("a_engine")
                && !plays("b_engine")
                && let Scale::Choice(names) = p.scale
                && let Some(i) = names.iter().position(|n| *n == "sample")
            {
                set(module, "a_engine", i as f32);
                set(module, "a_shape", 0.0);
            }
        }
    }
    Ok(())
}

/// The sounds that a module has by its knobs: which layer, which sound, and
/// which keys of it, or all of them if there is none.
pub fn picks(module: &Module) -> Vec<(u8, &'static str, &'static [u8])> {
    match module.kind.as_str() {
        "crossroads" => crossroads::picks(module),
        "neighbours" => neighbours::picks(module),
        _ => Vec::new(),
    }
}

/// All the samples of a module: its own, or those of the sounds it picks.
pub fn zones(module: &Module) -> std::borrow::Cow<'_, [Zone]> {
    let picks = picks(module);
    if picks.is_empty() {
        return module.zones.as_slice().into();
    }
    picks.into_iter().filter_map(|(layer, key, keys)| Some((layer, library().sounds.iter().find(|s| s.key == key)?, keys))).flat_map(|(layer, sound, keys)| {
        sound.zones.iter().filter(move |z| keys.is_empty() || keys.contains(&z.low)).map(move |z| Zone { layer, gain: z.gain + sound.level, ..z.clone() })
    }).collect::<Vec<_>>().into()
}

/// Names of the library that a project uses and are not among the takes.
fn missing(project: &Project, takes: &Takes) -> Vec<String> {
    let mut names: Vec<String> = project.modules.iter().flat_map(|m| m.sample.iter().cloned().chain(zones(m).iter().map(|z| z.take.clone())).collect::<Vec<_>>()).filter(|t| t.starts_with(MARK) && !takes.contains_key(t)).collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// Puts the takes of the library that a project needs. It takes its time the
/// first time. What is not in the library is left out.
pub fn fill(project: &Project, takes: &mut Takes) {
    let names = missing(project, takes);
    if !names.is_empty() {
        takes.extend(load(&names));
    }
}

/// How many recordings of the library a project needs and this computer does not have.
pub fn lacks(project: &Project, takes: &Takes) -> usize {
    missing(project, takes).len()
}

/// The takes that some operations will need, to have them before they are applied.
pub fn ahead(project: &Project, ops: &[Op]) -> Vec<String> {
    let mut after = project.clone();
    if after.apply(ops).is_err() {
        return Vec::new();
    }
    missing(&after, &Takes::new())
}

/// Reads them with all the processors. Those that something still uses are not
/// read again.
pub fn load(names: &[String]) -> Vec<(String, Arc<Take>)> {
    static KNOWN: Mutex<Option<HashMap<String, Weak<Take>>>> = Mutex::new(None);
    let known = || KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let folder = &library().folder;
    let next = AtomicUsize::new(0);
    let read = |name: &String| -> Option<Arc<Take>> {
        if let Some(take) = known().as_ref().and_then(|k| k.get(name)).and_then(Weak::upgrade) {
            return Some(take);
        }
        // only what is in its folder
        let path = name.strip_prefix(MARK).filter(|p| !p.split('/').any(|s| s.is_empty() || s.starts_with('.')) && !p.contains(['\\', ':']))?;
        let take = Arc::new(crate::sounds::read(&std::fs::read(folder.join(format!("{path}.ogg"))).ok()?).ok()?);
        known().get_or_insert_default().insert(name.clone(), Arc::downgrade(&take));
        Some(take)
    };
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16).min(names.len().max(1));
    std::thread::scope(|scope| {
        let all: Vec<_> = (0..workers).map(|_| scope.spawn(|| {
            let mut mine = Vec::new();
            while let Some(name) = names.get(next.fetch_add(1, Relaxed)) {
                mine.extend(read(name).map(|t| (name.clone(), t)));
            }
            mine
        })).collect();
        all.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    })
}

/// What has to go with a song that uses them, by those that ask for it.
pub fn credits(project: &Project) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for m in &project.modules {
        for name in m.sample.iter().chain(m.zones.iter().map(|z| &z.take)) {
            let Some(folder) = name.strip_prefix(MARK).and_then(|n| n.split('/').next()) else { continue };
            for c in library().sounds.iter().filter(|s| s.key == folder).flat_map(|s| &s.credits).filter_map(|c| library().credits.get(c)).filter(|c| c.license.starts_with("CC BY")) {
                let line = format!("{} by {} ({})", c.name, c.author, c.license);
                if !all.contains(&line) {
                    all.push(line);
                }
            }
        }
    }
    if project.modules.iter().any(|m| m.kind == "real_guitar") {
        all.push("the EG-IPT Dataset by M. Fiorini, N. Brochec, J. Borg and R. Pasini (CC BY 4.0)".into());
        if project.modules.iter().any(|m| crate::modules::hand::asks(m)[0] > 0.0) {
            all.push("GuitarSet by Q. Xi, R. Bittner, J. Pauwels, X. Ye and J. P. Bello (CC BY 4.0)".into());
        }
        all.push("Guitar-TECHS by H. Pedroza, T. Taheri, W. Abreu, R. Corey and I. Roman (CC BY 4.0)".into());
    }
    for m in project.modules.iter().filter(|m| m.kind == "singer") {
        let voice = m.params.get("voice").copied().unwrap_or(0.0) as f64;
        if crate::voice::mine(voice) {
            // what it did not say came from one of the others
            continue;
        }
        let line = if crate::sung::studio(m) {
            if crate::voice::metal(voice) { "the Extreme Metal Vocals Dataset by M. Tailleur, J. Pinquier, L. Millot, C. Vogel and M. Lagrange (CC BY 4.0)" } else { "VocalSet by J. Wilkins, P. Seetharaman, A. Wahl and B. Pardo (CC BY 4.0)" }
        } else if crate::voice::tongue(voice) == crate::lyrics::Tongue::Spanish {
            "the Sharvard Corpus by V. Aubanel, M. L. García Lecumberri and M. Cooke (CC BY 4.0)"
        } else {
            "the VCTK Corpus by J. Yamagishi, C. Veaux and K. MacDonald (CC BY 4.0)"
        };
        if !all.iter().any(|a| a == line) {
            all.push(line.into());
        }
    }
    // the shouts that come with the demo songs were sung by a network that learnt them there
    if project.modules.iter().any(|m| m.kind == "singer" && crate::sung::studio(m) && crate::voice::metal(m.params.get("voice").copied().unwrap_or(0.0) as f64))
        && crate::sung::all(project).iter().any(|p| file(&format!("sung/{:016x}.flac", p.key)).is_some())
    {
        all.push("BERSt by P. Tuttösí, M. Dhillon, L. Sang, S. Eastwood, P. Bhatia, Q. M. Dinh, A. Kapoor, Y. Jin and A. Lim (CC BY 4.0)".into());
    }
    all
}

/// The operations that add an instrument with a sound of the library, with its channel.
pub fn ops_to_add(project: &Project, sound: &Sound) -> Vec<Op> {
    let mut ops = project.ops_to_add_as("sampler", &sound.key);
    if let Some(Op::Add { id, .. }) = ops.first() {
        let id = id.clone();
        ops.push(Op::Library { id: id.clone(), sound: sound.key.clone() });
        ops.push(Op::Track { id, name: Some(sound.title.clone()), color: None, groove: None });
    }
    ops
}

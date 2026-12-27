use crate::home::{every, leave};
use crate::wired::{Kind, Ports, SAMPLES, Wired};
use crate::{Block, Format, Found, Knob, Moment, Moved, Plugin, library, text};
use base64::prelude::{BASE64_STANDARD, Engine as _};
use oxttl::TurtleParser;
use oxrdf::{NamedOrBlankNode, Term};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use std::time::Duration;

// what is written about it

const LV2: &str = "http://lv2plug.in/ns/lv2core#";
const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const UI: &str = "http://lv2plug.in/ns/extensions/ui#";
const ATOM: &str = "http://lv2plug.in/ns/ext/atom#";
const TIME: &str = "http://lv2plug.in/ns/ext/time#";

#[derive(Default)]
struct Facts(HashMap<String, Vec<(String, String)>>);

impl Facts {
    fn read(&mut self, path: &Path, number: usize) -> Result<(), String> {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let base = format!("file://{}", path.display().to_string().replace('%', "%25").replace(' ', "%20").replace('#', "%23"));
        let parser = TurtleParser::new().lenient().with_base_iri(base).map_err(|e| e.to_string())?;
        for t in parser.for_slice(&data) {
            // one line that is wrong does not spoil the rest
            let Ok(t) = t else { continue };
            // those without a name are called the same in every file
            let subject = match t.subject {
                NamedOrBlankNode::NamedNode(n) => n.into_string(),
                NamedOrBlankNode::BlankNode(b) => format!("_{number}:{}", b.as_str()),
            };
            let object = match t.object {
                Term::NamedNode(n) => n.into_string(),
                Term::BlankNode(b) => format!("_{number}:{}", b.as_str()),
                Term::Literal(l) => l.value().to_string(),
                #[allow(unreachable_patterns)]
                _ => continue,
            };
            let all = self.0.entry(subject).or_default();
            let fact = (t.predicate.into_string(), object);
            if !all.contains(&fact) {
                all.push(fact);
            }
        }
        Ok(())
    }

    fn all<'a>(&'a self, of: &str, space: &str, name: &str) -> impl Iterator<Item = &'a str> + use<'a> {
        let key = format!("{space}{name}");
        self.0.get(of).into_iter().flatten().filter(move |f| f.0 == key).map(|f| f.1.as_str())
    }

    fn get<'a>(&'a self, of: &str, space: &str, name: &str) -> Option<&'a str> {
        self.all(of, space, name).next()
    }

    fn number(&self, of: &str, name: &str) -> Option<f64> {
        self.get(of, LV2, name)?.parse().ok()
    }

    fn is(&self, of: &str, space: &str, name: &str) -> bool {
        self.all(of, "", TYPE).any(|t| t.strip_prefix(space) == Some(name))
    }
}

/// What a `file://` is in the disk.
fn place(uri: &str) -> Option<PathBuf> {
    let mut bytes = uri.strip_prefix("file://")?.bytes();
    let mut out = Vec::new();
    while let Some(b) = bytes.next() {
        let digits = (b == b'%').then(|| (bytes.next(), bytes.next()));
        match digits {
            Some((Some(a), Some(b))) => out.push(u8::from_str_radix(std::str::from_utf8(&[a, b]).ok()?, 16).ok()?),
            Some(_) => return None,
            None => out.push(b),
        }
    }
    Some(PathBuf::from(String::from_utf8(out).ok()?))
}

fn facts(bundle: &Path) -> Result<Facts, String> {
    let mut facts = Facts::default();
    facts.read(&bundle.join("manifest.ttl"), 0)?;
    let mut more: Vec<_> = facts.0.keys().filter(|s| facts.is(s, LV2, "Plugin") || facts.get(s, UI, "binary").is_some()).flat_map(|s| facts.all(s, RDFS, "seeAlso")).filter_map(place).collect();
    more.sort();
    more.dedup();
    for (i, file) in more.iter().enumerate() {
        // of one that is missing, what the others say may be enough
        let _ = facts.read(file, i + 1);
    }
    Ok(facts)
}

pub fn ids(bundle: &Path) -> Result<Vec<String>, String> {
    let facts = facts(bundle)?;
    let mut all: Vec<_> = facts.0.keys().filter(|s| facts.is(s, LV2, "Plugin")).cloned().collect();
    all.sort();
    Ok(all)
}

// how it is in memory

#[repr(C)]
struct Feature {
    uri: *const c_char,
    data: *mut c_void,
}

type On = Option<unsafe extern "C" fn(*mut c_void)>;

#[repr(C)]
struct Descriptor {
    uri: *const c_char,
    new: Option<unsafe extern "C" fn(*const Descriptor, f64, *const c_char, *const *const Feature) -> *mut c_void>,
    connect: Option<unsafe extern "C" fn(*mut c_void, u32, *mut c_void)>,
    activate: On,
    run: Option<unsafe extern "C" fn(*mut c_void, u32)>,
    deactivate: On,
    end: On,
    more: Option<unsafe extern "C" fn(*const c_char) -> *const c_void>,
}

type Write = unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void);

#[repr(C)]
struct UiDescriptor {
    uri: *const c_char,
    new: Option<unsafe extern "C" fn(*const UiDescriptor, *const c_char, *const c_char, Write, *mut c_void, *mut *mut c_void, *const *const Feature) -> *mut c_void>,
    end: On,
    event: Option<unsafe extern "C" fn(*mut c_void, u32, u32, u32, *const c_void)>,
    more: Option<unsafe extern "C" fn(*const c_char) -> *const c_void>,
}

#[repr(C)]
struct Map {
    handle: *mut c_void,
    map: unsafe extern "C" fn(*mut c_void, *const c_char) -> u32,
}
#[repr(C)]
struct Unmap {
    handle: *mut c_void,
    unmap: unsafe extern "C" fn(*mut c_void, u32) -> *const c_char,
}
#[repr(C)]
struct Choice {
    context: u32,
    subject: u32,
    key: u32,
    size: u32,
    kind: u32,
    value: *const c_void,
}
#[repr(C)]
struct Schedule {
    handle: *mut c_void,
    schedule: unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int,
}
type Respond = unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int;
#[repr(C)]
struct Worker {
    work: Option<unsafe extern "C" fn(*mut c_void, Respond, *mut c_void, u32, *const c_void) -> c_int>,
    answer: Option<unsafe extern "C" fn(*mut c_void, u32, *const c_void) -> c_int>,
    done: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
}
type Store = unsafe extern "C" fn(*mut c_void, u32, *const c_void, usize, u32, u32) -> c_int;
type Retrieve = unsafe extern "C" fn(*mut c_void, u32, *mut usize, *mut u32, *mut u32) -> *const c_void;
#[repr(C)]
struct State {
    save: Option<unsafe extern "C" fn(*mut c_void, Store, *mut c_void, u32, *const *const Feature) -> c_int>,
    restore: Option<unsafe extern "C" fn(*mut c_void, Retrieve, *mut c_void, u32, *const *const Feature) -> c_int>,
}
#[repr(C)]
struct Paths {
    handle: *mut c_void,
    turn: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char,
}
#[repr(C)]
struct FreePath {
    handle: *mut c_void,
    free: unsafe extern "C" fn(*mut c_void, *mut c_char),
}
#[repr(C)]
struct Resize {
    handle: *mut c_void,
    resize: unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int,
}
#[repr(C)]
struct Idle {
    idle: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
}

/// Numbers for names, the same for all.
static NAMES: Mutex<Vec<&'static CStr>> = Mutex::new(Vec::new());

unsafe extern "C" fn map(_: *mut c_void, uri: *const c_char) -> u32 {
    let uri = unsafe { CStr::from_ptr(uri) };
    let mut all = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    let at = all.iter().position(|n| *n == uri).unwrap_or_else(|| {
        all.push(Box::leak(CString::from(uri).into_boxed_c_str()));
        all.len() - 1
    });
    at as u32 + 1
}

unsafe extern "C" fn unmap(_: *mut c_void, id: u32) -> *const c_char {
    let all = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    all.get((id as usize).wrapping_sub(1)).map_or(null(), |n| n.as_ptr())
}

fn id(uri: &str) -> u32 {
    CString::new(uri).map_or(0, |u| unsafe { map(null_mut(), u.as_ptr()) })
}

unsafe extern "C" fn same_path(_: *mut c_void, path: *const c_char) -> *mut c_char {
    unsafe { libc::strdup(path) }
}
unsafe extern "C" fn free_path(_: *mut c_void, path: *mut c_char) {
    unsafe { libc::free(path.cast()) };
}

/// Messages from one thread to another, without asking for memory. A number goes
/// with each.
struct Mail(Mutex<Vec<u8>>);

const ROOM: usize = 1 << 17;

impl Mail {
    fn new() -> Mail {
        Mail(Mutex::new(Vec::with_capacity(ROOM)))
    }

    fn put(&self, number: u32, data: &[u8]) -> bool {
        self.put_all(number, &[data])
    }

    /// Several parts as one.
    fn put_all(&self, number: u32, parts: &[&[u8]]) -> bool {
        let Ok(mut all) = self.0.try_lock() else { return false };
        let long: usize = parts.iter().map(|p| p.len()).sum();
        let good = all.len() + long + 8 <= ROOM;
        if good {
            all.extend_from_slice(&number.to_le_bytes());
            all.extend_from_slice(&(long as u32).to_le_bytes());
            parts.iter().for_each(|p| all.extend_from_slice(p));
        }
        good
    }

    /// From home, where it can wait.
    fn send(&self, number: u32, data: &[u8]) {
        for _ in 0..200 {
            if self.put(number, data) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn each(&self, mut f: impl FnMut(u32, &[u8])) {
        let Ok(mut all) = self.0.try_lock() else { return };
        let mut left = &all[..];
        while let Some((head, rest)) = left.split_first_chunk::<8>() {
            let [a, b, c, d, e, g, h, i] = *head;
            let (data, rest) = rest.split_at(u32::from_le_bytes([e, g, h, i]) as usize);
            f(u32::from_le_bytes([a, b, c, d]), data);
            left = rest;
        }
        all.clear();
    }

    fn take(&self) -> Vec<(u32, Vec<u8>)> {
        let mut out = Vec::new();
        self.each(|n, data| out.push((n, data.to_vec())));
        out
    }
}

/// The names that are used while it sounds.
struct Ids {
    chunk: u32,
    sequence: u32,
    object: u32,
    midi: u32,
    transfer: u32,
    float: u32,
    int: u32,
    long: u32,
    position: u32,
    time: [u32; 7],
}

impl Ids {
    fn new() -> Ids {
        let atom = |n: &str| id(&format!("{ATOM}{n}"));
        Ids {
            chunk: atom("Chunk"),
            sequence: atom("Sequence"),
            object: atom("Object"),
            midi: id("http://lv2plug.in/ns/ext/midi#MidiEvent"),
            transfer: atom("eventTransfer"),
            float: atom("Float"),
            int: atom("Int"),
            long: atom("Long"),
            position: id(&format!("{TIME}Position")),
            time: ["bar", "barBeat", "beatUnit", "beatsPerBar", "beatsPerMinute", "frame", "speed"].map(|n| id(&format!("{TIME}{n}"))),
        }
    }
}

const EVENTS: usize = 1 << 15;

/// With so many bytes at least.
fn room(size: f64) -> Room {
    vec![0; (size.min(1e6) as usize).max(EVENTS).div_ceil(8)].into()
}

/// A port of events, in eights so that it is well aligned.
type Room = Box<[u64]>;

struct Events {
    port: usize,
    input: bool,
    /// It gets the notes.
    main: bool,
    room: UnsafeCell<Room>,
}

/// Writes events one after another in a port.
struct Writer<'a> {
    room: &'a mut [u8],
    at: usize,
}

impl Writer<'_> {
    fn event(&mut self, at: usize, kind: u32, data: &[u8]) {
        let end = self.at + 16 + data.len();
        if end + 8 > self.room.len() {
            return;
        }
        self.room[self.at..self.at + 8].copy_from_slice(&(at as i64).to_ne_bytes());
        self.room[self.at + 8..self.at + 12].copy_from_slice(&(data.len() as u32).to_ne_bytes());
        self.room[self.at + 12..self.at + 16].copy_from_slice(&kind.to_ne_bytes());
        self.room[self.at + 16..end].copy_from_slice(data);
        self.room[end..end.next_multiple_of(8)].fill(0);
        self.at = end.next_multiple_of(8);
    }
}

fn bytes(room: &mut Room) -> &mut [u8] {
    // SAFETY: the same memory, seen by bytes
    unsafe { std::slice::from_raw_parts_mut(room.as_mut_ptr().cast(), 8 * room.len()) }
}

struct Work {
    todo: Mail,
    done: Mail,
    offline: Cell<bool>,
    handle: Cell<*mut c_void>,
    worker: Cell<*const Worker>,
}

unsafe extern "C" fn schedule(work: *mut c_void, size: u32, data: *const c_void) -> c_int {
    // SAFETY: it is the one that it was given
    unsafe {
        let work = &*work.cast::<Work>();
        let data = if size == 0 { &[] } else { std::slice::from_raw_parts(data.cast::<u8>(), size as usize) };
        if work.offline.get() {
            do_work(work, data);
            return 0;
        }
        !work.todo.put(0, data) as c_int
    }
}

unsafe extern "C" fn respond(work: *mut c_void, size: u32, data: *const c_void) -> c_int {
    unsafe {
        let data = if size == 0 { &[] } else { std::slice::from_raw_parts(data.cast::<u8>(), size as usize) };
        (*work.cast::<Work>()).done.send(0, data);
    }
    0
}

fn do_work(work: &Work, data: &[u8]) {
    // SAFETY: that of the plugin that is alive
    unsafe {
        if let Some(f) = work.worker.get().as_ref().and_then(|w| w.work) {
            f(work.handle.get(), respond, std::ptr::from_ref(work).cast_mut().cast(), data.len() as u32, data.as_ptr().cast());
        }
    }
}

/// What it is given when it is made. All of it is in boxes: it keeps pointers.
struct Gifts {
    _map: Box<Map>,
    _unmap: Box<Unmap>,
    _numbers: Box<([i32; 4], f32)>,
    _choices: Box<[Choice]>,
    _schedule: Box<Schedule>,
    _paths: Box<(Paths, Paths, FreePath)>,
    features: Box<[Feature]>,
    list: Box<[*const Feature]>,
}

const GIVEN: [&CStr; 14] = [
    c"http://lv2plug.in/ns/ext/urid#map",
    c"http://lv2plug.in/ns/ext/urid#unmap",
    c"http://lv2plug.in/ns/ext/options#options",
    c"http://lv2plug.in/ns/ext/worker#schedule",
    c"http://lv2plug.in/ns/ext/state#mapPath",
    c"http://lv2plug.in/ns/ext/state#makePath",
    c"http://lv2plug.in/ns/ext/state#freePath",
    c"http://lv2plug.in/ns/ext/buf-size#boundedBlockLength",
    c"http://lv2plug.in/ns/ext/buf-size#fixedBlockLength",
    c"http://lv2plug.in/ns/ext/buf-size#powerOf2BlockLength",
    c"http://lv2plug.in/ns/ext/state#loadDefaultState",
    c"http://lv2plug.in/ns/ext/state#threadSafeRestore",
    c"http://lv2plug.in/ns/lv2core#isLive",
    c"http://lv2plug.in/ns/lv2core#hardRTCapable",
];

impl Gifts {
    fn new(sr: f64, work: &Work, ids: &Ids) -> Gifts {
        let map = Box::new(Map { handle: null_mut(), map });
        let unmap = Box::new(Unmap { handle: null_mut(), unmap });
        let numbers = Box::new(([SAMPLES as i32, SAMPLES as i32, SAMPLES as i32, EVENTS as i32], sr as f32));
        let size = |n: &str| id(&format!("http://lv2plug.in/ns/ext/buf-size#{n}"));
        let mut choices: Vec<_> = ["minBlockLength", "maxBlockLength", "nominalBlockLength", "sequenceSize"].iter().zip(&numbers.0).map(|(n, x)| Choice { context: 0, subject: 0, key: size(n), size: 4, kind: ids.int, value: std::ptr::from_ref(x).cast() }).collect();
        choices.push(Choice { context: 0, subject: 0, key: id("http://lv2plug.in/ns/ext/parameters#sampleRate"), size: 4, kind: ids.float, value: (&raw const numbers.1).cast() });
        choices.push(Choice { context: 0, subject: 0, key: 0, size: 0, kind: 0, value: null() });
        let choices = choices.into_boxed_slice();
        let schedule = Box::new(Schedule { handle: std::ptr::from_ref(work).cast_mut().cast(), schedule });
        let same = || Paths { handle: null_mut(), turn: same_path };
        let paths = Box::new((same(), same(), FreePath { handle: null_mut(), free: free_path }));
        let data: [*const c_void; 7] = [(&raw const *map).cast(), (&raw const *unmap).cast(), choices.as_ptr().cast(), (&raw const *schedule).cast(), (&raw const paths.0).cast(), (&raw const paths.1).cast(), (&raw const paths.2).cast()];
        let features: Box<[Feature]> = GIVEN.iter().enumerate().map(|(i, uri)| Feature { uri: uri.as_ptr(), data: data.get(i).map_or(null_mut(), |d| d.cast_mut()) }).collect();
        let list = features.iter().map(std::ptr::from_ref).chain([null()]).collect();
        Gifts { _map: map, _unmap: unmap, _numbers: numbers, _choices: choices, _schedule: schedule, _paths: paths, features, list }
    }
}

struct Lv2 {
    descriptor: *const Descriptor,
    bundle: CString,
    ids: Ids,
    events: Vec<Events>,
    work: Box<Work>,
    timer: u32,
    gifts: RefCell<Vec<Gifts>>,
    /// Where the song was when it was last told.
    told: Cell<(bool, f64, (u16, u16), f64)>,
    to_window: Mail,
    from_window: Mail,
    window: RefCell<Option<Window>>,
    ui: Option<Ui>,
    moved: Arc<Moved>,
    /// Port and knob.
    knobs: Vec<(usize, usize)>,
}

struct Ui {
    uri: CString,
    binary: PathBuf,
    bundle: CString,
}

struct Window {
    descriptor: *const UiDescriptor,
    handle: *mut c_void,
    host: Box<UiHost>,
    seen: Vec<f32>,
    idle: *const Idle,
    resize: *const Resize,
    /// It keeps pointers to these.
    _gifts: Gifts,
    _resize: Box<Resize>,
    _features: Vec<Feature>,
}

/// What its window has of us.
struct UiHost {
    lv2: *const Lv2,
    window: u32,
}

unsafe extern "C" fn ui_write(host: *mut c_void, port: u32, size: u32, protocol: u32, data: *const c_void) {
    unsafe {
        let me = &*(*host.cast::<UiHost>()).lv2;
        if protocol == 0 && size == 4 {
            if let Some(k) = me.knobs.iter().find(|k| k.0 == port as usize) {
                me.moved.turn(k.1, *data.cast::<f32>() as f64);
            }
        } else if protocol == me.ids.transfer {
            me.from_window.send(port, std::slice::from_raw_parts(data.cast(), size as usize));
        }
    }
}

unsafe extern "C" fn ui_resize(host: *mut c_void, w: c_int, h: c_int) -> c_int {
    unsafe { crate::window::resize((*host.cast::<UiHost>()).window, (w.max(1) as u32, h.max(1) as u32)) };
    0
}

impl Lv2 {
    fn more<T>(&self, uri: &CStr) -> *const T {
        unsafe { (*self.descriptor).more.map_or(null(), |f| f(uri.as_ptr()).cast()) }
    }

    fn position(&self, now: &Moment) -> [u8; 8 + 7 * 24] {
        let mut out = [0; 8 + 7 * 24];
        out[4..8].copy_from_slice(&self.ids.position.to_ne_bytes());
        let unit = now.meter.1.max(1) as f64 / 4.0;
        let beats = (now.beat - now.bar) * unit;
        let (int, long, float) = (self.ids.int, self.ids.long, self.ids.float);
        let f = |x: f64| (float, 4u32, (x as f32).to_bits() as u64);
        let values = [
            (long, 8, now.number as i64 as u64),
            f(beats),
            (int, 4, now.meter.1 as u64),
            f(now.meter.0 as f64),
            f(now.bpm),
            (long, 8, (now.beat * 60.0 / now.bpm * now.sr) as i64 as u64),
            f(now.playing as u8 as f64),
        ];
        for ((key, (kind, size, value)), to) in self.ids.time.iter().zip(values).zip(out[8..].as_chunks_mut::<24>().0) {
            to[..4].copy_from_slice(&key.to_ne_bytes());
            to[8..12].copy_from_slice(&size.to_ne_bytes());
            to[12..16].copy_from_slice(&kind.to_ne_bytes());
            to[16..].copy_from_slice(&value.to_ne_bytes());
        }
        out
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Kept(Vec<(String, String, u32, String)>);

unsafe extern "C" fn store(kept: *mut c_void, key: u32, value: *const c_void, size: usize, kind: u32, flags: u32) -> c_int {
    unsafe {
        let name = |id| text(unmap(null_mut(), id));
        let data = if size == 0 { &[] } else { std::slice::from_raw_parts(value.cast::<u8>(), size) };
        (*kept.cast::<Kept>()).0.push((name(key), name(kind), flags, BASE64_STANDARD.encode(data)));
    }
    0
}

/// What is read stays here while it is being restored.
type Read = Vec<(u32, u32, u32, Vec<u64>, usize)>;

unsafe extern "C" fn retrieve(read: *mut c_void, key: u32, size: *mut usize, kind: *mut u32, flags: *mut u32) -> *const c_void {
    unsafe {
        let Some(e) = (*read.cast::<Read>()).iter().find(|e| e.0 == key) else { return null() };
        if let Some(size) = size.as_mut() {
            *size = e.4;
        }
        if let Some(kind) = kind.as_mut() {
            *kind = e.1;
        }
        if let Some(flags) = flags.as_mut() {
            *flags = e.2;
        }
        e.3.as_ptr().cast()
    }
}

impl Kind for Lv2 {
    fn new(&self, sr: f64) -> Option<*mut c_void> {
        let gifts = Gifts::new(sr, &self.work, &self.ids);
        // SAFETY: it is given what the format says
        let handle = unsafe { (*self.descriptor).new.map(|f| f(self.descriptor, sr, self.bundle.as_ptr(), gifts.list.as_ptr())) }.filter(|h| !h.is_null())?;
        self.gifts.borrow_mut().push(gifts);
        // the last one is that which has to do with its window
        self.work.handle.set(handle);
        Some(handle)
    }

    fn connect(&self, handle: *mut c_void, port: usize, to: *mut c_void) {
        let Some(f) = (unsafe { (*self.descriptor).connect }) else { return };
        unsafe { f(handle, port as u32, to) };
        // the others are done with the first that comes
        for e in &self.events {
            unsafe { f(handle, e.port as u32, (*e.room.get()).as_mut_ptr().cast()) };
        }
    }

    fn activate(&self, handle: *mut c_void) {
        if let Some(f) = unsafe { (*self.descriptor).activate } {
            unsafe { f(handle) };
        }
        self.told.set((false, 0.0, (0, 0), 0.0));
        self.empty();
    }

    fn deactivate(&self, handle: *mut c_void) {
        if let Some(f) = unsafe { (*self.descriptor).deactivate } {
            unsafe { f(handle) };
        }
    }

    fn run(&self, handle: *mut c_void) {
        if let Some(f) = unsafe { (*self.descriptor).run } {
            unsafe { f(handle, SAMPLES) };
        }
    }

    fn end(&self, handle: *mut c_void) {
        if let Some(f) = unsafe { (*self.descriptor).end } {
            unsafe { f(handle) };
        }
    }

    fn mode(&self, offline: bool) {
        self.work.offline.set(offline);
    }

    fn before(&self, block: &Block) {
        for e in &self.events {
            // SAFETY: it is not sounding yet in this block
            let room = bytes(unsafe { &mut *e.room.get() });
            if !e.input {
                // it is told how much there is
                let size = room.len() as u32 - 8;
                room[..4].copy_from_slice(&size.to_ne_bytes());
                room[4..8].copy_from_slice(&self.ids.chunk.to_ne_bytes());
                continue;
            }
            let mut to = Writer { room, at: 16 };
            if e.main {
                let now = &block.now;
                let (playing, bpm, meter, beat) = self.told.get();
                let expected = beat + if playing { SAMPLES as f64 / now.sr * now.bpm / 60.0 } else { 0.0 };
                if (playing, bpm, meter) != (now.playing, now.bpm, now.meter) || (expected - now.beat).abs() > 1e-3 {
                    to.event(0, self.ids.object, &self.position(now));
                }
                self.told.set((now.playing, now.bpm, now.meter, now.beat));
            }
            self.from_window.each(|port, data| {
                if port as usize == e.port
                    && let Some((head, body)) = data.split_first_chunk::<8>()
                {
                    to.event(0, u32::from_ne_bytes([head[4], head[5], head[6], head[7]]), body);
                }
            });
            if e.main {
                for (at, what) in block.events {
                    let midi = what.midi();
                    to.event(*at, self.ids.midi, if midi[0] == 0xd0 { &midi[..2] } else { &midi });
                }
            }
            let end = to.at;
            room[..4].copy_from_slice(&(end as u32 - 8).to_ne_bytes());
            room[4..8].copy_from_slice(&self.ids.sequence.to_ne_bytes());
            room[8..16].fill(0);
        }
    }

    fn after(&self, handle: *mut c_void) {
        // SAFETY: those of the plugin that has just sounded
        unsafe {
            if let Some(w) = self.work.worker.get().as_ref() {
                let answer = |data: &[u8]| if let Some(f) = w.answer {
                    f(handle, data.len() as u32, data.as_ptr().cast());
                };
                if self.work.offline.get() {
                    // an answer can ask for more work, which is done there and answers too
                    for _ in 0..64 {
                        let all = self.work.done.take();
                        if all.is_empty() {
                            break;
                        }
                        all.iter().for_each(|(_, data)| answer(data));
                    }
                } else {
                    self.work.done.each(|_, data| answer(data));
                }
                if let Some(f) = w.done {
                    f(handle);
                }
            }
        }
        self.each_event(|port, _, kind, body| {
            // with its size and its kind before it
            self.to_window.put_all(port as u32, &[&(body.len() as u32).to_ne_bytes(), &kind.to_ne_bytes(), body]);
        });
    }

    fn give(&self, given: &mut Vec<prodigee_core::engine::NoteEvent>) {
        self.each_event(|_, at, kind, body| {
            if kind == self.ids.midi {
                crate::give_midi(given, at, body);
            }
        });
    }

    fn save(&self, handle: *mut c_void) -> Vec<u8> {
        let state: *const State = self.more(c"http://lv2plug.in/ns/ext/state#interface");
        let Some(save) = (unsafe { state.as_ref() }).and_then(|s| s.save) else { return Vec::new() };
        let mut kept = Kept::default();
        let gifts = self.gifts.borrow();
        let features = gifts.last().map_or(null(), |g| g.list.as_ptr());
        unsafe { save(handle, store, (&raw mut kept).cast(), 1 | 2, features) };
        if kept.0.is_empty() { Vec::new() } else { serde_json::to_vec(&kept).unwrap_or_default() }
    }

    fn load(&self, handle: *mut c_void, state: &[u8]) {
        let interface: *const State = self.more(c"http://lv2plug.in/ns/ext/state#interface");
        let Some(restore) = (unsafe { interface.as_ref() }).and_then(|s| s.restore) else { return };
        let Ok(kept) = serde_json::from_slice::<Kept>(state) else { return };
        let mut read: Read = kept.0.iter().filter_map(|(key, kind, flags, data)| {
            let data = BASE64_STANDARD.decode(data).ok()?;
            // in eights, for whatever it has inside
            let mut words = vec![0u64; data.len() / 8 + 1];
            unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), words.as_mut_ptr().cast(), data.len()) };
            Some((id(key), id(kind), *flags, words, data.len()))
        }).collect();
        let gifts = self.gifts.borrow();
        let features = gifts.last().map_or(null(), |g| g.list.as_ptr());
        unsafe { restore(handle, retrieve, (&raw mut read).cast(), 0, features) };
    }

    fn show(&self, handle: *mut c_void, controls: &[f32], parent: &mut dyn FnMut((u32, u32)) -> Result<u32, String>) -> Result<(), String> {
        let ui = self.ui.as_ref().ok_or("it has no window")?;
        let library = library(&ui.binary)?;
        // SAFETY: at home, with what the format says
        unsafe {
            let f = library.get::<unsafe extern "C" fn(u32) -> *const UiDescriptor>(b"lv2ui_descriptor\0").map_err(|e| e.to_string())?;
            let descriptor = (0..100).map(|i| f(i)).take_while(|d| !d.is_null()).find(|d| CStr::from_ptr((**d).uri) == &*ui.uri).ok_or("its window is not in its file")?;
            let id = parent((640, 480))?;
            let host = Box::new(UiHost { lv2: self, window: id });
            let at: *mut c_void = std::ptr::from_ref::<UiHost>(&host).cast_mut().cast();
            let resize = Box::new(Resize { handle: at, resize: ui_resize });
            // the same as the sound, except the work, which is only for that
            let gifts = Gifts::new(48000.0, &self.work, &self.ids);
            let mut features: Vec<Feature> = gifts.features.iter().filter(|f| !CStr::from_ptr(f.uri).to_bytes().ends_with(b"schedule")).map(|f| Feature { uri: f.uri, data: f.data }).collect();
            features.extend([
                Feature { uri: c"http://lv2plug.in/ns/extensions/ui#parent".as_ptr(), data: std::ptr::without_provenance_mut(id as usize) },
                Feature { uri: c"http://lv2plug.in/ns/extensions/ui#resize".as_ptr(), data: (&raw const *resize).cast_mut().cast() },
                Feature { uri: c"http://lv2plug.in/ns/extensions/ui#idleInterface".as_ptr(), data: null_mut() },
                Feature { uri: c"http://lv2plug.in/ns/ext/instance-access".as_ptr(), data: handle },
                Feature { uri: c"http://lv2plug.in/ns/ext/data-access".as_ptr(), data: (&raw const (*self.descriptor).more).cast_mut().cast() },
            ]);
            let list: Vec<*const Feature> = features.iter().map(std::ptr::from_ref).chain([null()]).collect();
            let mut widget = null_mut();
            let plugin = (*self.descriptor).uri;
            let handle = (*descriptor).new.map_or(null_mut(), |f| f(descriptor, plugin, ui.bundle.as_ptr(), ui_write, at, &mut widget, list.as_ptr()));
            if handle.is_null() {
                return Err("its window could not be made".into());
            }
            let more = |uri: &CStr| (*descriptor).more.map_or(null(), |f| f(uri.as_ptr()));
            let window = Window {
                descriptor,
                handle,
                host,
                seen: vec![f32::NAN; controls.len()],
                idle: more(c"http://lv2plug.in/ns/extensions/ui#idleInterface").cast(),
                resize: more(c"http://lv2plug.in/ns/extensions/ui#resize").cast(),
                _gifts: gifts,
                _resize: resize,
                _features: features,
            };
            self.to_window.each(|_, _| {});
            *self.window.borrow_mut() = Some(window);
        }
        Ok(())
    }

    fn hide(&self) {
        if let Some(w) = self.window.take()
            && let Some(f) = unsafe { (*w.descriptor).end }
        {
            unsafe { f(w.handle) };
            let _ = w.host;
        }
    }

    fn idle(&self, _: *mut c_void, controls: &[f32]) -> bool {
        let mut window = self.window.borrow_mut();
        let Some(w) = window.as_mut() else { return true };
        // SAFETY: at home and with its window open
        unsafe {
            if let Some(event) = (*w.descriptor).event {
                for (port, (now, seen)) in controls.iter().zip(&mut w.seen).enumerate() {
                    if *now != *seen && self.knobs.iter().any(|k| k.0 == port) {
                        *seen = *now;
                        event(w.handle, port as u32, 4, 0, std::ptr::from_ref(now).cast());
                    }
                }
                for (port, data) in self.to_window.take() {
                    let mut words = vec![0u64; data.len() / 8 + 1];
                    std::ptr::copy_nonoverlapping(data.as_ptr(), words.as_mut_ptr().cast(), data.len());
                    event(w.handle, port, data.len() as u32, self.ids.transfer, words.as_ptr().cast());
                }
            }
            let (idle, handle) = (w.idle, w.handle);
            // it can call us
            drop(window);
            idle.as_ref().and_then(|i| i.idle).is_none_or(|f| f(handle) == 0)
        }
    }

    fn sized(&self, w: u32, h: u32) {
        let window = self.window.borrow().as_ref().map(|w| (w.resize, w.handle));
        if let Some((resize, handle)) = window
            && let Some(r) = unsafe { resize.as_ref() }
        {
            unsafe { (r.resize)(handle, w as i32, h as i32) };
        }
    }
}

impl Lv2 {
    /// What it wrote in its ports: which one, the sample, the kind and what it is.
    fn each_event(&self, mut f: impl FnMut(usize, i64, u32, &[u8])) {
        for e in self.events.iter().filter(|e| !e.input) {
            let room = bytes(unsafe { &mut *e.room.get() });
            let word = |at: usize| u32::from_ne_bytes([room[at], room[at + 1], room[at + 2], room[at + 3]]);
            if word(4) != self.ids.sequence {
                continue;
            }
            let end = (word(0) as usize + 8).min(room.len());
            let mut at = 16;
            while at + 16 <= end {
                let next = at + 16 + word(at + 8) as usize;
                if next > end {
                    break;
                }
                let sample = i64::from_ne_bytes(std::array::from_fn(|i| room[at + i]));
                f(e.port, sample, word(at + 12), &room[at + 16..next]);
                at = next.next_multiple_of(8);
            }
        }
    }

    /// The ports of events without anything, before it sounds.
    fn empty(&self) {
        for e in &self.events {
            let room = bytes(unsafe { &mut *e.room.get() });
            room[..16].fill(0);
            let (size, kind) = if e.input { (8, self.ids.sequence) } else { (room.len() as u32 - 8, self.ids.chunk) };
            room[..4].copy_from_slice(&size.to_ne_bytes());
            room[4..8].copy_from_slice(&kind.to_ne_bytes());
        }
    }
}

impl Drop for Lv2 {
    fn drop(&mut self) {
        self.hide();
        leave(self.timer);
    }
}

pub fn make(bundle: &Path, uri: &str) -> Result<Box<dyn Plugin>, String> {
    let facts = facts(bundle)?;
    let all = |name: &str| facts.all(uri, LV2, name);
    if let Some(need) = all("requiredFeature").find(|f| !GIVEN.iter().any(|g| g.to_bytes() == f.as_bytes())) {
        return Err(format!("it needs something that we do not have: {need}"));
    }
    let binary = all("binary").next().and_then(place).ok_or("it does not say where it is")?;
    let library = library(&binary)?;
    // SAFETY: that is how the function is in this format
    let descriptor = unsafe {
        let f = library.get::<unsafe extern "C" fn(u32) -> *const Descriptor>(b"lv2_descriptor\0").map_err(|e| e.to_string())?;
        (0..1000).map(|i| f(i)).take_while(|d| !d.is_null()).find(|d| text((**d).uri) == uri).ok_or("it is not in its file")?
    };

    let ids = Ids::new();
    let mut numbered: Vec<_> = all("port").filter_map(|p| Some((facts.number(p, "index")? as usize, p))).collect();
    numbered.sort();
    let mut ports = Ports { count: numbered.last().map_or(0, |p| p.0 + 1), ..Default::default() };
    let mut gives = false;
    let (mut knobs, mut events, mut aside) = (Vec::new(), Vec::<Events>::new(), Vec::new());
    for &(at, port) in &numbered {
        let is = |name| facts.is(port, LV2, name);
        let has = |name: &str| facts.all(port, LV2, "portProperty").any(|p| p.ends_with(&format!("#{name}")));
        let role = facts.all(port, LV2, "designation").next().unwrap_or("");
        let input = is("InputPort");
        if is("AudioPort") {
            // one that can be left alone is a key for the others
            let list = if !input { &mut ports.outs } else if has("isSideChain") || role.ends_with("sideChain") { &mut aside } else { &mut ports.ins };
            list.push(at);
        } else if facts.is(port, ATOM, "AtomPort") {
            let midi = facts.all(port, ATOM, "supports").any(|s| s.ends_with("midi#MidiEvent"));
            gives |= !input && midi;
            // the time of the song also goes there, for one that makes notes from nothing
            let time = facts.all(port, ATOM, "supports").any(|s| s.ends_with("time#Position"));
            let main = input && (midi || time || role.ends_with("#control")) && !events.iter().any(|e| e.main);
            // those that draw a lot ask for more
            let size = facts.get(port, "http://lv2plug.in/ns/ext/resize-port#", "minimumSize").and_then(|n| n.parse().ok()).unwrap_or(0.0);
            events.push(Events { port: at, input, main, room: UnsafeCell::new(room(size)) });
            ports.own.push(at);
        } else if is("ControlPort") {
            let default = facts.number(port, "default").unwrap_or(0.0);
            if !input {
                if role.ends_with("#latency") || has("reportsLatency") {
                    ports.latency = Some(at);
                }
            } else if role.ends_with("#enabled") || role.ends_with("#freeWheeling") || has("notOnGUI") {
                ports.fixed.push((at, default as f32));
            } else {
                ports.knobs.push(at);
                knobs.push(knob(&facts, port, default, has));
            }
        } else if is("CVPort") {
            // silence, in a room of its own
            events.push(Events { port: at, input: false, main: false, room: UnsafeCell::new(room(0.0)) });
            ports.own.push(at);
        } else if !has("connectionOptional") {
            return Err("it has a port that is not known".into());
        }
    }
    // from a sound that it would not have
    gives &= ports.ins.is_empty() || !ports.outs.is_empty();
    if ports.outs.is_empty() && !gives {
        return Err("it gives no sound".into());
    }
    // the keys come after a whole pair, and go in a bus of their own
    let (mut inputs, outputs) = ports.buses();
    if !aside.is_empty() {
        if ports.twice() {
            inputs = vec![1];
        }
        inputs.push(aside.len());
        ports.ins.extend(aside);
    }
    let outputs = if ports.twice() || ports.outs.len() != 1 { outputs } else { vec![1] };
    let played = events.iter().any(|e| e.main) && (inputs.is_empty() || facts.is(uri, LV2, "InstrumentPlugin"));

    let folder = |p: &Path| CString::new(format!("{}/", p.display())).map_err(|e| e.to_string());
    let ui = facts.all(uri, UI, "ui").chain(facts.0.keys().filter(|s| facts.is(s, UI, "X11UI")).map(String::as_str)).filter(|u| facts.is(u, UI, "X11UI")).find_map(|u| {
        let binary = facts.get(u, UI, "binary").and_then(place)?;
        Some(Ui { uri: CString::new(u).ok()?, bundle: folder(binary.parent()?).ok()?, binary })
    });
    let vendor = facts.all(uri, "http://usefulinc.com/ns/doap#", "maintainer").chain(facts.all(uri, "http://usefulinc.com/ns/doap#", "developer")).find_map(|m| facts.get(m, "http://xmlns.com/foaf/0.1/", "name")).unwrap_or("").to_string();
    let name = facts.get(uri, "http://usefulinc.com/ns/doap#", "name").map_or_else(|| bundle.file_stem().unwrap_or_default().to_string_lossy().into_owned(), str::to_string);
    let found = Found { format: Format::Lv2, path: bundle.into(), id: uri.into(), name, vendor, notes: played, sends: gives && !outputs.is_empty() && !facts.is(uri, LV2, "MIDIPlugin"), player: gives && (outputs.is_empty() || facts.is(uri, LV2, "MIDIPlugin")), inputs, outputs, knobs, window: ui.is_some() };

    let moved = Moved::new(found.knobs.len());
    let work = Box::new(Work { todo: Mail::new(), done: Mail::new(), offline: Cell::new(false), handle: Cell::new(null_mut()), worker: Cell::new(null()) });
    let worker: *const Worker = unsafe { (*descriptor).more.map_or(null(), |f| f(c"http://lv2plug.in/ns/ext/worker#interface".as_ptr()).cast()) };
    work.worker.set(worker);
    let timer = if worker.is_null() {
        0
    } else {
        let at: *const Work = &raw const *work;
        // SAFETY: the timer is taken away before the work is
        every(Duration::from_millis(8), move || {
            let work = unsafe { &*at };
            work.todo.take().iter().for_each(|(_, data)| do_work(work, data));
        })
    };
    let kind = Lv2 {
        descriptor,
        bundle: folder(bundle)?,
        ids,
        events,
        work,
        timer,
        gifts: RefCell::default(),
        told: Cell::new((false, 0.0, (0, 0), 0.0)),
        to_window: Mail::new(),
        from_window: Mail::new(),
        window: RefCell::default(),
        ui,
        moved: moved.clone(),
        knobs: ports.knobs.iter().enumerate().map(|(k, p)| (*p, k)).collect(),
    };
    kind.empty();
    Ok(Box::new(Wired::new(kind, ports, found, moved)?))
}

fn knob(facts: &Facts, port: &str, default: f64, has: impl Fn(&str) -> bool) -> Knob {
    let scale = if has("sampleRate") { 48000.0 } else { 1.0 };
    let (min, max) = (facts.number(port, "minimum").unwrap_or(0.0) * scale, facts.number(port, "maximum").unwrap_or(1.0) * scale);
    let toggled = has("toggled");
    let whole = toggled || has("integer") || has("enumeration");
    let mut names = Vec::new();
    if min == 0.0 && whole && max < 256.0 {
        let points: Vec<(f64, &str)> = facts.all(port, LV2, "scalePoint").filter_map(|p| Some((facts.get(p, "http://www.w3.org/1999/02/22-rdf-syntax-ns#", "value")?.parse().ok()?, facts.get(p, RDFS, "label")?))).collect();
        names = (0..=max as usize).map_while(|i| points.iter().find(|p| p.0 == i as f64).map(|p| p.1.to_string())).collect();
        if names.len() != max as usize + 1 {
            names = if toggled { vec!["off".into(), "on".into()] } else { Vec::new() };
        }
    }
    let unit = facts.all(port, "http://lv2plug.in/ns/extensions/units#", "unit").next().map_or(String::new(), |u| {
        let own = facts.get(u, "http://lv2plug.in/ns/extensions/units#", "symbol").map(str::to_string);
        own.unwrap_or_else(|| match u.rsplit('#').next().unwrap_or("") {
            "db" => "dB",
            "hz" => "Hz",
            "khz" => "kHz",
            "pc" => "%",
            "coef" => "",
            "semitone12TET" => "st",
            "cent" => "ct",
            other => other,
        }.to_string())
    });
    let group = facts.all(port, "http://lv2plug.in/ns/ext/port-groups#", "group").next().and_then(|g| facts.get(g, LV2, "name")).unwrap_or("").to_string();
    Knob {
        key: facts.get(port, LV2, "symbol").unwrap_or("").to_string(),
        name: facts.get(port, LV2, "name").unwrap_or("").to_string(),
        group,
        min,
        max: if toggled { 1.0 } else { max },
        default: default * scale,
        unit,
        log: has("logarithmic") && min > 0.0,
        whole,
        names,
        ..Default::default()
    }
}

//! A plugin in a process of its own: if it breaks, only that one does. Its
//! sound goes through memory that both have, and the rest through a socket.
//! Its window is also of that process, which nobody has to wait for.

use crate::home::{at_home, every, here};
use crate::instance::Instance;
use crate::{Block, Format, Found, GIVEN, Moment, Moved, Plugin, What, make};
use prodigee_core::engine::{BLOCK, NoteEvent, Signal};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell, UnsafeCell};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

const EVENTS: usize = 2048;
const CHANGES: usize = 1 << 16;
const KNOBS: usize = 1 << 16;
const OUTS: usize = prodigee_core::catalog::PLUGIN_OUTS as usize;

/// How long a block is waited for: one that is heard cannot wait for long, and
/// one that goes to a file can.
const PATIENCE: [Duration; 2] = [Duration::from_secs(30), Duration::from_millis(30)];
/// One that is heard and has not come back after this is not coming.
const LOST: Duration = Duration::from_secs(10);
const ANSWER: Duration = Duration::from_secs(20);

#[repr(C)]
#[derive(Clone, Copy)]
struct Event {
    at: u32,
    what: u8,
    pitch: u8,
    x: f64,
}

impl Event {
    fn of(at: usize, what: What) -> Event {
        let (what, pitch, x) = match what {
            What::On(p, v) => (0, p, v),
            What::Off(p) => (1, p, 0.0),
            What::Bend(x) => (2, 0, x),
            What::Wheel(x) => (3, 0, x),
            What::Pressure(x) => (4, 0, x),
        };
        Event { at: at as u32, what, pitch, x }
    }

    fn back(self) -> (usize, What) {
        let what = match self.what {
            0 => What::On(self.pitch & 127, self.x),
            1 => What::Off(self.pitch & 127),
            2 => What::Bend(self.x),
            3 => What::Wheel(self.x),
            _ => What::Pressure(self.x),
        };
        ((self.at as usize).min(BLOCK - 1), what)
    }
}

/// One block, there and back. Whoever has the turn is the only one that touches it.
#[repr(C)]
struct Sound {
    now: Moment,
    inputs: [[[f64; BLOCK]; 2]; 2],
    outs: [[[f64; BLOCK]; 2]; OUTS],
    /// Of inputs, outputs, events, changes and notes given.
    counts: [u32; 5],
    events: [Event; EVENTS],
    given: [Event; GIVEN],
    changes: [(u32, f64); CHANGES],
}

/// What both processes see. All zeros is a good one.
#[repr(C)]
struct Shared {
    /// Blocks that were asked for, and those that are done. The turn is of the
    /// plugin while they are different.
    asked: AtomicU32,
    done: AtomicU32,
    /// What its window did, as in `Moved`.
    any: AtomicBool,
    again: AtomicBool,
    restart: AtomicBool,
    changed: AtomicBool,
    shown: AtomicBool,
    sound: UnsafeCell<Sound>,
    flags: [AtomicBool; KNOBS],
    values: [AtomicU64; KNOBS],
}

/// It stays mapped as long as it exists.
struct Map(*mut Shared);
unsafe impl Send for Map {}
unsafe impl Sync for Map {}

impl Map {
    fn new(fd: RawFd) -> Result<Map, String> {
        // SAFETY: a new place in the memory, of the size that the file has
        let at = unsafe { libc::mmap(std::ptr::null_mut(), size_of::<Shared>(), libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if at == libc::MAP_FAILED { Err("there is no memory for it".into()) } else { Ok(Map(at.cast())) }
    }
}

impl Drop for Map {
    fn drop(&mut self) {
        // SAFETY: nobody else has it
        unsafe { libc::munmap(self.0.cast(), size_of::<Shared>()) };
    }
}

impl std::ops::Deref for Map {
    type Target = Shared;
    fn deref(&self) -> &Shared {
        // SAFETY: it is mapped, and what changes in it are atomics or has a turn
        unsafe { &*self.0 }
    }
}

/// Sleeps while it has that value, or until somebody wakes it up.
fn sleep(word: &AtomicU32, value: u32, limit: Duration) {
    let time = libc::timespec { tv_sec: limit.as_secs() as _, tv_nsec: limit.subsec_nanos() as _ };
    // SAFETY: the word is alive, and the system only reads it
    unsafe { libc::syscall(libc::SYS_futex, word.as_ptr(), libc::FUTEX_WAIT, value, &raw const time) };
}

fn wake(word: &AtomicU32) {
    // SAFETY: the same
    unsafe { libc::syscall(libc::SYS_futex, word.as_ptr(), libc::FUTEX_WAKE, i32::MAX) };
}

/// A moment looking at it before sleeping, which is slower to come back from.
fn spin(until: impl Fn() -> bool) -> bool {
    (0..400).any(|_| {
        std::hint::spin_loop();
        until()
    })
}

#[derive(Serialize, Deserialize)]
enum Ask {
    Make { format: Format, path: PathBuf, id: String },
    Start { sr: f64, live: bool },
    Stop,
    /// The bits, so that it arrives as it is. It has no answer.
    Set(usize, u64),
    Values,
    Save,
    Load,
    Open(String),
    Close,
    Leave,
}

#[derive(Serialize, Deserialize)]
enum Said {
    Made(Result<Box<Found>, String>),
    /// How late it is.
    Started(Result<usize, String>),
    Done(Result<(), String>),
    Bytes,
}

fn send(mut to: &UnixStream, number: u32, what: &impl Serialize, bytes: &[u8]) -> std::io::Result<()> {
    let text = serde_json::to_vec(what)?;
    let mut all = Vec::with_capacity(12 + text.len() + bytes.len());
    for n in [number, text.len() as u32, bytes.len() as u32] {
        all.extend(n.to_ne_bytes());
    }
    all.extend(text);
    all.extend(bytes);
    to.write_all(&all)
}

fn receive<T: for<'a> Deserialize<'a>>(mut from: &UnixStream) -> std::io::Result<(u32, T, Vec<u8>)> {
    let mut head = [0; 12];
    from.read_exact(&mut head)?;
    let [number, text, bytes] = [0, 4, 8].map(|i| u32::from_ne_bytes(std::array::from_fn(|k| head[i + k])));
    let mut all = vec![0; text as usize];
    from.read_exact(&mut all)?;
    let what = serde_json::from_slice(&all)?;
    let mut all = vec![0; bytes as usize];
    from.read_exact(&mut all)?;
    Ok((number, what, all))
}

static PROGRAM: OnceLock<PathBuf> = OnceLock::new();

/// From here on, each plugin that sounds goes in a process of its own: this
/// program with `--plugin`, which has to call `serve`.
pub fn host(program: PathBuf) {
    let _ = PROGRAM.set(program);
}

/// As `make`, and in another process if there is a program for it.
pub(crate) fn make_apart(found: &Found) -> Result<Box<dyn Plugin>, String> {
    match PROGRAM.get() {
        Some(program) => Ok(Box::new(Apart::new(program, found)?)),
        None => make(found.format, &found.path, &found.id),
    }
}

/// What the one that listens to the process also has.
struct Fate {
    map: Map,
    pid: i32,
    /// It ended, or it was ended.
    broken: AtomicBool,
    /// It was asked to.
    leaving: AtomicBool,
    hung: AtomicBool,
    /// It is heard, and not written to a file.
    live: AtomicBool,
}

impl Fate {
    /// It does not come back.
    fn end(&self) {
        if !self.broken.load(Acquire) {
            self.hung.store(true, Release);
            // SAFETY: it is ours, and its number is not of another until it is
            // waited for, which is after `broken`
            unsafe { libc::kill(self.pid, libc::SIGKILL) };
        }
    }
}

struct Apart {
    found: Found,
    moved: Arc<Moved>,
    fate: Arc<Fate>,
    socket: UnixStream,
    answers: mpsc::Receiver<(u32, Said, Vec<u8>)>,
    number: Cell<u32>,
    latency: Cell<usize>,
    /// What it had the last time that it was asked.
    saved: RefCell<Vec<u8>>,
    /// Of whoever has the gate: since when it is late, and if it lost something.
    late: Cell<Option<Instant>>,
    missed: Cell<bool>,
}

impl Apart {
    fn new(program: &Path, found: &Found) -> Result<Apart, String> {
        let wrong = |e: std::io::Error| format!("it could not be put apart: {e}");
        // SAFETY: it only makes a file in the memory, which is ours from here on
        let file = unsafe {
            let fd = libc::memfd_create(c"plugin".as_ptr(), libc::MFD_CLOEXEC);
            if fd < 0 {
                return Err(wrong(std::io::Error::last_os_error()));
            }
            OwnedFd::from_raw_fd(fd)
        };
        std::fs::File::from(file.try_clone().map_err(wrong)?).set_len(size_of::<Shared>() as u64).map_err(wrong)?;
        let map = Map::new(file.as_raw_fd())?;
        let (socket, theirs) = UnixStream::pair().map_err(wrong)?;
        socket.set_write_timeout(Some(ANSWER)).map_err(wrong)?;
        let fd = file.as_raw_fd();
        let mut command = Command::new(program);
        // what a plugin prints is not ours to say
        command.arg("--plugin").arg(fd.to_string()).stdin(Stdio::from(OwnedFd::from(theirs))).stdout(Stdio::from(std::io::stderr()));
        // SAFETY: between the two processes it only calls the system
        unsafe {
            command.pre_exec(move || {
                // the memory goes with it, and it goes with us
                if libc::fcntl(fd, libc::F_SETFD, 0) < 0 || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn().map_err(wrong)?;
        // so that its end of the socket is only its own
        drop(command);
        let fate = Arc::new(Fate { map, pid: child.id() as i32, broken: AtomicBool::new(false), leaving: AtomicBool::new(false), hung: AtomicBool::new(false), live: AtomicBool::new(true) });
        let (give, answers) = mpsc::channel();
        let (theirs, name) = (fate.clone(), found.name.clone());
        let listener = socket.try_clone().map_err(wrong)?;
        std::thread::spawn(move || {
            while let Ok(answer) = receive(&listener) {
                let _ = give.send(answer);
            }
            // it closed: it is over, or it will be. First it is told to those
            // that wait for its sound
            let leaving = theirs.leaving.load(Acquire);
            // SAFETY: nobody has waited for it
            unsafe {
                if !leaving {
                    // the reason, if it is ending by itself
                    let mut info: libc::siginfo_t = std::mem::zeroed();
                    for _ in 0..100 {
                        libc::waitid(libc::P_PID, theirs.pid as _, &mut info, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT);
                        if info.si_pid() != 0 {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    libc::kill(theirs.pid, libc::SIGKILL);
                }
            }
            let live = theirs.live.load(Acquire);
            if !leaving && !live {
                crate::instance::LOST.fetch_add(1, Relaxed);
            }
            theirs.broken.store(true, Release);
            wake(&theirs.map.done);
            let status = child.wait();
            if !leaving {
                let why = match status {
                    _ if theirs.hung.load(Acquire) => "it did not answer".to_string(),
                    Ok(s) if s.signal().is_some() => format!("signal {}", s.signal().unwrap_or(0)),
                    Ok(s) => format!("it ended by itself, {}", s.code().unwrap_or(0)),
                    Err(e) => e.to_string(),
                };
                crate::instance::problem(format!("{name} broke ({why}){}", if live { ". The song goes on without it: start it again in its module" } else { " while the song was written" }));
            }
        });
        let mut new = Apart { found: found.clone(), moved: Moved::new(0), fate, socket, answers, number: Cell::new(0), latency: Cell::new(0), saved: RefCell::default(), late: Cell::new(None), missed: Cell::new(false) };
        match new.call(&Ask::Make { format: found.format, path: found.path.clone(), id: found.id.clone() }, &[], Duration::from_secs(60)) {
            Some((Said::Made(Ok(found)), _)) => {
                new.moved = Moved::new(found.knobs.len());
                new.found = *found;
                Ok(new)
            }
            other => {
                // it is told by whoever wanted it
                new.fate.leaving.store(true, Release);
                Err(match other {
                    Some((Said::Made(Err(e)), _)) => e,
                    _ => "it broke".into(),
                })
            }
        }
    }

    fn broken(&self) -> bool {
        self.fate.broken.load(Acquire)
    }

    /// Only from home.
    fn say(&self, what: &Ask, bytes: &[u8]) -> Option<u32> {
        debug_assert!(here());
        let number = self.number.get().wrapping_add(1);
        self.number.set(number);
        if self.broken() {
            return None;
        }
        if send(&self.socket, number, what, bytes).is_err() {
            // what is left there would not be understood
            self.fate.end();
            return None;
        }
        Some(number)
    }

    /// `None` if it broke, or if it did not come in time.
    fn call(&self, what: &Ask, bytes: &[u8], limit: Duration) -> Option<(Said, Vec<u8>)> {
        let number = self.say(what, bytes)?;
        let end = Instant::now() + limit;
        loop {
            // those that come late are of others
            let (n, said, bytes) = self.answers.recv_timeout(end.saturating_duration_since(Instant::now())).ok()?;
            if n == number {
                return Some((said, bytes));
            }
        }
    }

    /// The same, for what it cannot leave undone.
    fn must(&self, what: &Ask, bytes: &[u8]) -> Result<Said, String> {
        match self.call(what, bytes, ANSWER) {
            Some((said, _)) => Ok(said),
            None => {
                self.fate.end();
                Err("it broke".into())
            }
        }
    }

    pub fn shown(&self) -> bool {
        !self.broken() && self.fate.map.shown.load(Relaxed)
    }
}

impl Drop for Apart {
    fn drop(&mut self) {
        self.fate.leaving.store(true, Release);
        // it closes in its own time
        if send(&self.socket, 0, &Ask::Leave, &[]).is_err() {
            self.fate.end();
        }
    }
}

impl Plugin for Apart {
    fn found(&self) -> &Found {
        &self.found
    }

    fn moved(&self) -> &Arc<Moved> {
        &self.moved
    }

    fn pump(&self) {
        let from = &*self.fate.map;
        if from.any.swap(false, AcqRel) {
            for (i, flag) in from.flags.iter().enumerate().take(self.found.knobs.len()) {
                if flag.load(Relaxed) && flag.swap(false, Acquire) {
                    self.moved.turn(i, f64::from_bits(from.values[i].load(Relaxed)));
                }
            }
        }
        for (from, to) in [(&from.again, &self.moved.again), (&from.restart, &self.moved.restart), (&from.changed, &self.moved.changed)] {
            if from.load(Relaxed) && from.swap(false, AcqRel) {
                to.store(true, Relaxed);
            }
        }
    }

    fn broken(&self) -> bool {
        Apart::broken(self)
    }

    fn start(&self, sr: f64, live: bool) -> Result<(), String> {
        self.fate.live.store(live, Release);
        match self.must(&Ask::Start { sr, live }, &[])? {
            Said::Started(late) => self.latency.set(late?),
            _ => return Err("it does not understand".into()),
        }
        Ok(())
    }

    fn stop(&self) {
        let _ = self.must(&Ask::Stop, &[]);
    }

    fn sound(&self, block: &mut Block) -> bool {
        let map = &*self.fate.map;
        if self.broken() {
            return false;
        }
        let asked = map.asked.load(Relaxed);
        let ready = || map.done.load(Acquire) == asked;
        if !ready() {
            // still with one of before
            if self.late.get().is_some_and(|t| t.elapsed() > LOST) {
                self.fate.end();
            }
            return false;
        }
        self.late.set(None);
        // SAFETY: the turn is ours until `asked` changes, and again after `done`
        let s = unsafe { &mut *map.sound.get() };
        s.now = block.now;
        let inputs = block.inputs.len().min(s.inputs.len());
        for (to, (l, r)) in s.inputs.iter_mut().zip(block.inputs) {
            *to = [**l, **r];
        }
        let mut events = 0;
        let mut add = |e: Event| {
            if events < EVENTS {
                s.events[events] = e;
                events += 1;
            }
        };
        if self.missed.take() {
            // some of what did not arrive could be the end of a note
            (0..128).for_each(|p| add(Event::of(0, What::Off(p))));
        }
        block.events.iter().for_each(|&(at, what)| add(Event::of(at, what)));
        let changes = block.changes.len().min(CHANGES);
        for (to, &(knob, value)) in s.changes.iter_mut().zip(block.changes) {
            *to = (knob as u32, value);
        }
        let outs = block.outs.len().min(OUTS);
        s.counts = [inputs as u32, outs as u32, events as u32, changes as u32, 0];
        let asked = asked.wrapping_add(1);
        map.asked.store(asked, Release);
        wake(&map.asked);

        let start = Instant::now();
        let ready = || map.done.load(Acquire) == asked;
        if !spin(ready) {
            while !ready() {
                if self.broken() {
                    return false;
                }
                let live = self.fate.live.load(Relaxed);
                if start.elapsed() > PATIENCE[live as usize] {
                    if !live {
                        self.fate.end();
                    }
                    self.late.set(Some(start));
                    self.missed.set(true);
                    return false;
                }
                sleep(&map.done, asked.wrapping_sub(1), Duration::from_millis(5));
            }
        }
        // SAFETY: as before
        let s = unsafe { &*map.sound.get() };
        for (to, [l, r]) in block.outs.iter_mut().zip(&s.outs) {
            (to.l, to.r) = (*l, *r);
        }
        let room = block.given.capacity().min(GIVEN) - block.given.len().min(GIVEN);
        block.given.extend(s.given.iter().take((s.counts[4] as usize).min(room)).map(|e| NoteEvent { at: (e.at as usize).min(BLOCK - 1), pitch: e.pitch & 127, vel: e.x, ..Default::default() }));
        self.pump();
        true
    }

    fn value(&self, knob: usize) -> f64 {
        self.values().and_then(|v| v.get(knob).copied()).unwrap_or(0.0)
    }

    fn values(&self) -> Option<Vec<f64>> {
        let (_, bytes) = self.call(&Ask::Values, &[], ANSWER)?;
        Some(bytes.as_chunks::<8>().0.iter().map(|b| f64::from_ne_bytes(*b)).collect())
    }

    fn set(&self, knob: usize, value: f64) {
        self.say(&Ask::Set(knob, value.to_bits()), &[]);
    }

    fn latency(&self) -> usize {
        self.latency.get()
    }

    fn save(&self) -> Vec<u8> {
        match self.call(&Ask::Save, &[], Duration::from_secs(3)) {
            Some((_, bytes)) => {
                self.saved.borrow_mut().clone_from(&bytes);
                bytes
            }
            None => {
                // it can be busy with some window of its own: later
                self.moved.changed.store(!self.broken(), Relaxed);
                self.saved.borrow().clone()
            }
        }
    }

    fn load(&self, state: &[u8]) -> bool {
        self.saved.borrow_mut().clear();
        self.saved.borrow_mut().extend(state);
        matches!(self.must(&Ask::Load, state), Ok(Said::Done(Ok(()))))
    }

    fn show(&self, _: &mut dyn FnMut((u32, u32)) -> Result<u32, String>) -> Result<(), String> {
        Err("its window is its own".into())
    }

    fn hide(&self) {}

    fn open(&self, title: &str) -> Option<Result<(), String>> {
        Some(match self.call(&Ask::Open(title.into()), &[], ANSWER) {
            Some((Said::Done(r), _)) => r,
            _ if self.broken() => Err("it broke".into()),
            _ => Err("it does not answer".into()),
        })
    }

    fn close(&self) {
        if self.shown() {
            self.call(&Ask::Close, &[], Duration::from_secs(3));
            self.pump();
        }
    }

    fn shown(&self) -> bool {
        Apart::shown(self)
    }
}

/// The name that its module has in its process.
const ONLY: &str = "it";

/// What the process apart does: `prodigee --plugin number`. It does not come back.
pub fn serve(fd: &str) -> Result<(), String> {
    let fd: RawFd = fd.parse().ok().filter(|f| *f > 2).ok_or("that is not the number of a file")?;
    let mut about: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: it only asks
    if unsafe { libc::fstat(fd, &mut about) } != 0 || about.st_size != size_of::<Shared>() as i64 {
        return Err("this is only for the program itself".into());
    }
    let map: &'static Map = Box::leak(Box::new(Map::new(fd)?));
    // SAFETY: those are the files that were given to it, and nobody else has
    // them. What it would read from the keyboard is empty
    let socket = unsafe {
        // the system would take seconds to write down how it was, and until
        // then it is not seen that it broke
        libc::prctl(libc::PR_SET_DUMPABLE, 0);
        libc::close(fd);
        let socket = UnixStream::from_raw_fd(libc::fcntl(0, libc::F_DUPFD_CLOEXEC, 3));
        let nothing = libc::open(c"/dev/null".as_ptr(), libc::O_RDONLY);
        libc::dup2(nothing, 0);
        libc::close(nothing);
        socket
    };
    // one that sounds is not one that is being changed
    let quiet: &'static Mutex<()> = Box::leak(Box::default());
    let mut it: Option<Arc<Instance>> = None;
    while let Ok((number, ask, bytes)) = receive::<Ask>(&socket) {
        let mut out = Vec::new();
        let said = match (ask, &it) {
            (Ask::Make { format, path, id }, _) => {
                let made = at_home(|| {
                    let new = Instance::alone(make(format, &path, &id)?);
                    let watched = new.clone();
                    every(Duration::from_millis(10), move || tell(&watched, map));
                    Ok(new)
                });
                Said::Made(made.map(|new| {
                    let (found, player) = (Box::new(new.plugin().found().clone()), new.clone());
                    it = Some(new);
                    std::thread::Builder::new().name("sound".into()).spawn(move || sound(&player, map, quiet)).expect("a thread can be started");
                    found
                }))
            }
            (Ask::Leave, _) => {
                // one that does not know how to end is ended
                // SAFETY: it only counts the time
                unsafe { libc::alarm(5) };
                drop(quiet.lock());
                if let Some(it) = &it {
                    at_home(|| {
                        it.close(ONLY);
                        it.plugin().stop();
                    });
                }
                break;
            }
            (_, None) => Said::Done(Err("there is none yet".into())),
            (ask, Some(it)) => at_home(|| {
                let p = it.plugin();
                let hush = || quiet.lock().unwrap_or_else(|e| e.into_inner());
                match ask {
                    Ask::Start { sr, live } => {
                        let _quiet = hush();
                        Said::Started(p.start(sr, live).map(|()| p.latency()))
                    }
                    Ask::Stop => {
                        let _quiet = hush();
                        p.stop();
                        Said::Done(Ok(()))
                    }
                    Ask::Set(knob, value) => {
                        let _quiet = hush();
                        p.set(knob, f64::from_bits(value));
                        Said::Done(Ok(()))
                    }
                    Ask::Values => {
                        out.extend((0..p.found().knobs.len()).flat_map(|k| p.value(k).to_ne_bytes()));
                        Said::Bytes
                    }
                    Ask::Save => {
                        out = p.save();
                        Said::Bytes
                    }
                    Ask::Load => {
                        let _quiet = hush();
                        Said::Done(if p.load(&bytes) { Ok(()) } else { Err("it does not understand it".into()) })
                    }
                    Ask::Open(title) => {
                        let r = it.open(ONLY, &title);
                        tell(it, map);
                        Said::Done(r)
                    }
                    _ => {
                        it.close(ONLY);
                        tell(it, map);
                        Said::Done(Ok(()))
                    }
                }
            }),
        };
        if send(&socket, number, &said, &out).is_err() {
            break;
        }
    }
    // SAFETY: nothing of ours is left to be written, and what others left could
    // break on the way out
    unsafe { libc::_exit(0) }
}

/// What it did by itself goes to the other side.
fn tell(it: &Instance, map: &Map) {
    let moved = it.plugin().moved();
    moved.each(0, |knob, value| {
        if let (Some(to), Some(flag)) = (map.values.get(knob), map.flags.get(knob)) {
            to.store(value.to_bits(), Relaxed);
            flag.store(true, Release);
            map.any.store(true, Release);
        }
    });
    for (from, to) in [(&moved.again, &map.again), (&moved.restart, &map.restart), (&moved.changed, &map.changed)] {
        if from.swap(false, Relaxed) {
            to.store(true, Release);
        }
    }
    map.shown.store(crate::is_open(ONLY), Relaxed);
}

/// The thread where it sounds.
fn sound(it: &Instance, map: &Map, quiet: &Mutex<()>) {
    let mut outs: Vec<_> = (0..OUTS).map(|_| Signal { l: [0.0; BLOCK], r: [0.0; BLOCK] }).collect();
    let mut events = Vec::with_capacity(EVENTS);
    let mut changes = Vec::with_capacity(4096);
    let mut given = Vec::with_capacity(GIVEN);
    let mut last = 0;
    loop {
        let new = || map.asked.load(Acquire) != last;
        if !spin(new) {
            while !new() {
                sleep(&map.asked, last, Duration::from_secs(1));
            }
        }
        last = last.wrapping_add(1);
        {
            let _quiet = quiet.lock().unwrap_or_else(|e| e.into_inner());
            // SAFETY: the turn is ours until `done` changes
            let s = unsafe { &mut *map.sound.get() };
            let counts = s.counts.map(|n| n as usize);
            let inputs = [0, 1].map(|i| (&s.inputs[i][0], &s.inputs[i][1]));
            events.clear();
            events.extend(s.events[..counts[2].min(EVENTS)].iter().map(|e| e.back()));
            changes.clear();
            changes.extend(s.changes[..counts[3].min(CHANGES)].iter().map(|c| (c.0 as usize, c.1)));
            given.clear();
            let n = counts[1].min(OUTS);
            it.plugin().sound(&mut Block { inputs: &inputs[..counts[0].min(2)], outs: &mut outs[..n], events: &events, changes: &changes, now: s.now, given: &mut given });
            for (to, from) in s.outs.iter_mut().zip(&outs[..n]) {
                *to = [from.l, from.r];
            }
            for (to, n) in s.given.iter_mut().zip(&given) {
                *to = Event { at: n.at as u32, what: 0, pitch: n.pitch, x: n.vel };
            }
            s.counts[4] = given.len().min(GIVEN) as u32;
        }
        map.done.store(last, Release);
        wake(&map.done);
    }
}

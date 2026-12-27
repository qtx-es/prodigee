//! The old format, which many plugins still have. It is declared here from what
//! is publicly known of how it is in memory.

use crate::lines::{Lines, in_pairs};
use crate::{Block, Format, Found, Knob, Moment, Moved, Plugin, chars, library, text};
use prodigee_core::engine::{BLOCK, NoteEvent};
use std::cell::{Cell, UnsafeCell};
use std::ffi::{c_char, c_void};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

type Call = unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize;

#[repr(C)]
struct Effect {
    magic: i32,
    call: Option<Call>,
    old: *mut c_void,
    set: Option<unsafe extern "C" fn(*mut Effect, i32, f32)>,
    get: Option<unsafe extern "C" fn(*mut Effect, i32) -> f32>,
    programs: i32,
    params: i32,
    inputs: i32,
    outputs: i32,
    flags: i32,
    /// Ours.
    host: isize,
    host2: isize,
    delay: i32,
    qualities: [i32; 2],
    ratio: f32,
    object: *mut c_void,
    user: *mut c_void,
    id: i32,
    version: i32,
    half: Option<unsafe extern "C" fn(*mut Effect, *mut *mut f32, *mut *mut f32, i32)>,
    full: Option<unsafe extern "C" fn(*mut Effect, *mut *mut f64, *mut *mut f64, i32)>,
    rest: [u8; 56],
}

const MAGIC: i32 = 0x5673_7450;
const EDITOR: i32 = 1;
const REPLACES: i32 = 16;
const CHUNKS: i32 = 32;
const SYNTH: i32 = 256;
const DOUBLE: i32 = 4096;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Time {
    samples: f64,
    rate: f64,
    nanoseconds: f64,
    beat: f64,
    tempo: f64,
    bar: f64,
    cycle: [f64; 2],
    meter: [i32; 2],
    film: [i32; 2],
    clock: i32,
    flags: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Midi {
    kind: i32,
    size: i32,
    at: i32,
    flags: i32,
    length: i32,
    offset: i32,
    data: [u8; 4],
    rest: [u8; 4],
}

const NOTES: usize = 1024;

#[repr(C)]
struct List {
    n: i32,
    rest: isize,
    all: [*mut Midi; NOTES],
}

struct Host {
    moved: Arc<Moved>,
    time: UnsafeCell<Time>,
    window: Cell<u32>,
    sr: Cell<f64>,
    live: Cell<bool>,
    knobs: Vec<Option<usize>>,
    /// The notes that it gave in this block.
    given: UnsafeCell<Vec<NoteEvent>>,
    sounding: Cell<bool>,
}

unsafe extern "C" fn master(effect: *mut Effect, what: i32, index: i32, value: isize, p: *mut c_void, x: f32) -> isize {
    let write = |text: &[u8]| {
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr().cast(), p.cast::<c_char>(), text.len()) };
        1
    };
    // what it asks before it is ours
    match what {
        1 => return 2400,
        32 | 33 => return write(b"prodigee\0"),
        34 => return 1,
        37 => {
            let asked = unsafe { text(p.cast()) };
            return ["receiveVstEvents", "receiveVstMidiEvent", "sendVstEvents", "sendVstMidiEvent", "sendVstTimeInfo", "sizeWindow", "supplyIdle", "startStopProcess"].contains(&asked.as_str()) as isize;
        }
        38 => return 1,
        17 => return BLOCK as isize,
        _ => {}
    }
    // SAFETY: that place of the effect is only ours, and is empty until it is filled
    let host = unsafe { effect.as_ref().and_then(|e| (e.host as *const Host).as_ref()) };
    let Some(host) = host else { return if what == 16 { 48000 } else { 0 } };
    match what {
        0 => {
            if let Some(Some(knob)) = host.knobs.get(index as usize) {
                let now = unsafe { (*effect).get.map_or(x, |f| f(effect, index)) };
                host.moved.turn(*knob, now as f64);
            }
            0
        }
        7 => host.time.get() as isize,
        // SAFETY: it gives us its list, and only while it sounds
        8 if host.sounding.get() => unsafe {
            let Some(list) = p.cast::<List>().as_ref() else { return 0 };
            let first = (&raw const list.all).cast::<*const Midi>();
            for i in 0..list.n.clamp(0, NOTES as i32) as usize {
                if let Some(e) = (*first.add(i)).as_ref().filter(|e| e.kind == 1) {
                    crate::give_midi(&mut *host.given.get(), e.at as i64, &e.data[..3]);
                }
            }
            1
        },
        13 => {
            host.moved.restart.store(true, Relaxed);
            1
        }
        15 => {
            crate::window::resize(host.window.get(), (index.max(1) as u32, value.max(1) as u32));
            1
        }
        16 => host.sr.get() as isize,
        // it is sounding, is it from a window, or is it for a file
        23 => if !host.live.get() { 4 } else if crate::home::here() { 1 } else { 2 },
        42 => {
            host.moved.again.store(true, Relaxed);
            1
        }
        43 | 44 => 1,
        _ => 0,
    }
}

enum Buffers {
    Half(Lines<f32>, Lines<f32>),
    Full(Lines<f64>, Lines<f64>),
}

struct Sound {
    buffers: Buffers,
    midi: Box<[Midi]>,
    list: Box<List>,
}

pub struct Vst2 {
    effect: *mut Effect,
    host: Box<Host>,
    found: Found,
    /// Which parameter each knob is.
    knobs: Vec<i32>,
    sound: UnsafeCell<Sound>,
}

type Main = unsafe extern "C" fn(unsafe extern "C" fn(*mut Effect, i32, i32, isize, *mut c_void, f32) -> isize) -> *mut Effect;

fn main(path: &Path) -> Result<Main, String> {
    let library = library(path)?;
    // SAFETY: that is how the function has always been
    unsafe { library.get::<Main>(b"VSTPluginMain\0").or_else(|_| library.get::<Main>(b"main\0")).map(|f| *f).map_err(|_| "it is not a VST2 plugin".into()) }
}

pub fn make(path: &Path, _: &str) -> Result<Box<dyn Plugin>, String> {
    let main = main(path)?;
    // SAFETY: at home and in the order of the format
    unsafe {
        let effect = main(master);
        let Some(e) = effect.as_mut().filter(|e| e.magic == MAGIC) else { return Err("it could not be made".into()) };
        let call = e.call.ok_or("it does not answer")?;
        let ask = |what: i32, index: i32| {
            // some write more than what they should
            let mut to = [0 as c_char; 512];
            call(effect, what, index, 0, to.as_mut_ptr().cast(), 0.0);
            chars(&to)
        };
        call(effect, 0, 0, 0, null_mut(), 0.0);
        call(effect, 10, 0, 0, null_mut(), 48000.0);
        call(effect, 11, 0, BLOCK as isize, null_mut(), 0.0);
        // many break if a knob is moved while they are off
        call(effect, 12, 0, 1, null_mut(), 0.0);
        let id = e.id;
        let (flags, inputs, outputs) = (e.flags, e.inputs.clamp(0, 64) as usize, e.outputs.clamp(0, 64) as usize);
        if flags & REPLACES == 0 && flags & DOUBLE == 0 {
            call(effect, 12, 0, 0, null_mut(), 0.0);
            call(effect, 1, 0, 0, null_mut(), 0.0);
            return Err("it is too old".into());
        }
        let (mut knobs, mut numbers) = (Vec::new(), Vec::new());
        for i in 0..e.params.clamp(0, 4000) {
            let name = ask(8, i);
            let now = e.get.map_or(0.0, |f| f(effect, i));
            let unit = ask(6, i);
            let mut k = Knob { key: format!("p{i}"), name: if name.is_empty() { format!("{}", i + 1) } else { name }, max: 1.0, default: now as f64, ..Default::default() };
            // it only writes the value that it has
            if let Some(set) = e.set {
                k.write(|value| {
                    set(effect, i, value as f32);
                    let text = ask(7, i);
                    Some(if unit.is_empty() || text.ends_with(&unit) { text } else { format!("{text} {unit}") })
                });
                if crate::LOOKING.get() {
                    set(effect, i, now);
                }
            }
            numbers.push(i);
            knobs.push(k);
        }
        call(effect, 12, 0, 0, null_mut(), 0.0);
        let name = [ask(45, 0), ask(48, 0), path.file_stem().unwrap_or_default().to_string_lossy().into_owned()].into_iter().find(|n| !n.is_empty()).unwrap_or_default();
        let played = flags & SYNTH != 0 || call(effect, 51, 0, 0, c"receiveVstMidiEvent".as_ptr().cast_mut().cast(), 0.0) == 1 && inputs == 0;
        let can = |what: &std::ffi::CStr| call(effect, 51, 0, 0, what.as_ptr().cast_mut().cast(), 0.0) == 1;
        let gives = can(c"sendVstMidiEvent") && (played || can(c"receiveVstMidiEvent"));
        let found = Found {
            format: Format::Vst2,
            path: path.into(),
            id: format!("{:08x}", id as u32),
            name,
            vendor: ask(47, 0),
            notes: played,
            sends: gives && outputs > 0,
            player: gives && outputs == 0,
            inputs: in_pairs(inputs),
            outputs: in_pairs(outputs),
            knobs,
            window: flags & EDITOR != 0,
        };
        let host = Box::new(Host { moved: Moved::new(numbers.len()), time: UnsafeCell::default(), window: Cell::new(0), sr: Cell::new(48000.0), live: Cell::new(true), knobs: (0..numbers.len()).map(Some).collect(), given: UnsafeCell::new(Vec::with_capacity(crate::GIVEN)), sounding: Cell::new(false) });
        e.host = std::ptr::from_ref::<Host>(&host) as isize;
        let empty = Midi { kind: 1, size: 32, at: 0, flags: 1, length: 0, offset: 0, data: [0; 4], rest: [0; 4] };
        let mut midi = vec![empty; NOTES].into_boxed_slice();
        let mut list = Box::new(List { n: 0, rest: 0, all: [null_mut(); NOTES] });
        for (to, from) in list.all.iter_mut().zip(midi.iter_mut()) {
            *to = from;
        }
        let (a, b) = (&found.inputs, &found.outputs);
        let buffers = if flags & DOUBLE != 0 && e.full.is_some() { Buffers::Full(Lines::new(a), Lines::new(b)) } else { Buffers::Half(Lines::new(a), Lines::new(b)) };
        Ok(Box::new(Vst2 { effect, host, found, knobs: numbers, sound: UnsafeCell::new(Sound { buffers, midi, list }) }))
    }
}

impl Vst2 {
    fn call(&self, what: i32, index: i32, value: isize, p: *mut c_void, x: f32) -> isize {
        // SAFETY: it is alive as long as this
        unsafe { (*self.effect).call.map_or(0, |f| f(self.effect, what, index, value, p, x)) }
    }

    fn flags(&self) -> i32 {
        unsafe { (*self.effect).flags }
    }

    fn time(&self, now: &Moment) {
        let time = Time {
            samples: (now.beat * 60.0 / now.bpm * now.sr).round(),
            rate: now.sr,
            beat: now.beat,
            tempo: now.bpm,
            bar: now.bar,
            meter: [now.meter.0 as i32, now.meter.1 as i32],
            flags: 1 << 9 | 1 << 10 | 1 << 11 | 1 << 13 | if now.playing { 2 } else { 0 },
            ..Default::default()
        };
        unsafe { *self.host.time.get() = time };
    }
}

impl Plugin for Vst2 {
    fn found(&self) -> &Found {
        &self.found
    }

    fn moved(&self) -> &Arc<Moved> {
        &self.host.moved
    }

    fn start(&self, sr: f64, live: bool) -> Result<(), String> {
        self.host.sr.set(sr);
        self.host.live.set(live);
        self.time(&Moment { sr, bpm: 120.0, meter: (4, 4), ..Default::default() });
        self.call(10, 0, 0, null_mut(), sr as f32);
        self.call(11, 0, BLOCK as isize, null_mut(), 0.0);
        let full = matches!(unsafe { &(*self.sound.get()).buffers }, Buffers::Full(..));
        self.call(77, 0, full as isize, null_mut(), 0.0);
        self.call(12, 0, 1, null_mut(), 0.0);
        self.call(71, 0, 0, null_mut(), 0.0);
        Ok(())
    }

    fn stop(&self) {
        self.call(72, 0, 0, null_mut(), 0.0);
        self.call(12, 0, 0, null_mut(), 0.0);
    }

    fn sound(&self, block: &mut Block) -> bool {
        // SAFETY: only the one that has the gate comes here
        let s = unsafe { &mut *self.sound.get() };
        self.time(&block.now);
        for &(knob, value) in block.changes {
            self.set(knob, value);
        }
        self.host.sounding.set(true);
        if (self.found.notes || self.found.sends || self.found.player) && !block.events.is_empty() {
            let n = block.events.len().min(NOTES);
            for (to, (at, what)) in s.midi.iter_mut().zip(block.events) {
                let [a, b, c] = what.midi();
                (to.at, to.data) = (*at as i32, [a, b, c, 0]);
            }
            s.list.n = n as i32;
            self.call(25, 0, 0, (&raw mut *s.list).cast(), 0.0);
        }
        // SAFETY: as many channels as it said, with a block of room
        unsafe {
            match &mut s.buffers {
                Buffers::Half(a, b) => {
                    a.fill(block.inputs);
                    b.clear();
                    if let Some(f) = (*self.effect).half {
                        f(self.effect, a.all(), b.all(), BLOCK as i32);
                    }
                    b.give(block.outs);
                }
                Buffers::Full(a, b) => {
                    a.fill(block.inputs);
                    b.clear();
                    if let Some(f) = (*self.effect).full {
                        f(self.effect, a.all(), b.all(), BLOCK as i32);
                    }
                    b.give(block.outs);
                }
            }
        }
        self.host.sounding.set(false);
        block.given.append(unsafe { &mut *self.host.given.get() });
        true
    }

    fn value(&self, knob: usize) -> f64 {
        unsafe { (*self.effect).get.map_or(0.0, |f| f(self.effect, self.knobs[knob])) as f64 }
    }

    fn set(&self, knob: usize, value: f64) {
        if let Some(f) = unsafe { (*self.effect).set } {
            unsafe { f(self.effect, self.knobs[knob], value as f32) };
        }
    }

    fn latency(&self) -> usize {
        unsafe { (*self.effect).delay.max(0) as usize }
    }

    /// What it gives, or the values of its knobs if it gives nothing.
    fn save(&self) -> Vec<u8> {
        if self.flags() & CHUNKS != 0 {
            let mut data: *const u8 = null_mut();
            let n = self.call(23, 0, 0, (&raw mut data).cast(), 0.0);
            if n > 0 && !data.is_null() {
                return [&[1u8][..], unsafe { std::slice::from_raw_parts(data, n as usize) }].concat();
            }
        }
        std::iter::once(0u8).chain((0..self.knobs.len()).flat_map(|k| (self.value(k) as f32).to_le_bytes())).collect()
    }

    fn load(&self, state: &[u8]) -> bool {
        match state.split_first() {
            Some((1, data)) => {
                self.call(24, 0, data.len() as isize, data.as_ptr().cast_mut().cast(), 0.0);
                true
            }
            Some((0, data)) => {
                data.as_chunks::<4>().0.iter().take(self.knobs.len()).enumerate().for_each(|(k, x)| self.set(k, f32::from_le_bytes(*x) as f64));
                true
            }
            _ => false,
        }
    }

    fn show(&self, parent: &mut dyn FnMut((u32, u32)) -> Result<u32, String>) -> Result<(), String> {
        if self.flags() & EDITOR == 0 {
            return Err("it has no window".into());
        }
        let size = || {
            let mut r: *const [i16; 4] = null_mut();
            self.call(13, 0, 0, (&raw mut r).cast(), 0.0);
            unsafe { r.as_ref() }.map(|r| ((r[3] - r[1]).max(1) as u32, (r[2] - r[0]).max(1) as u32)).filter(|s| s.0 > 1 && s.1 > 1)
        };
        let first = size();
        let id = parent(first.unwrap_or((640, 480)))?;
        self.host.window.set(id);
        self.call(14, 0, 0, std::ptr::without_provenance_mut(id as usize), 0.0);
        // many only know it once they are open
        if let Some(now) = size().filter(|s| Some(*s) != first) {
            crate::window::resize(id, now);
        }
        Ok(())
    }

    fn hide(&self) {
        self.call(15, 0, 0, null_mut(), 0.0);
        self.host.window.set(0);
    }

    fn idle(&self) -> bool {
        self.call(19, 0, 0, null_mut(), 0.0);
        true
    }
}

impl Drop for Vst2 {
    fn drop(&mut self) {
        self.call(1, 0, 0, null_mut(), 0.0);
    }
}

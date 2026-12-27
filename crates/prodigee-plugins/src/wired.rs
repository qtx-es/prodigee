//! What LADSPA and LV2 have in common: numbered ports, and a pointer for each.

use crate::lines::{Lines, in_pairs};
use crate::{Block, Found, Moved, Plugin};
use prodigee_core::engine::BLOCK;
use std::cell::{Cell, RefCell, UnsafeCell};
use std::ffi::c_void;
use std::sync::Arc;

/// Handles are those of the plugin, with nothing around.
pub trait Kind: 'static {
    fn new(&self, sr: f64) -> Option<*mut c_void>;
    fn connect(&self, handle: *mut c_void, port: usize, to: *mut c_void);
    fn activate(&self, handle: *mut c_void);
    fn deactivate(&self, handle: *mut c_void);
    fn run(&self, handle: *mut c_void);
    fn end(&self, handle: *mut c_void);

    /// Before and after sounding, for those that have more than sound.
    fn before(&self, _: &Block) {}
    fn after(&self, _: *mut c_void) {}
    /// The notes of the block that has just sounded.
    fn give(&self, _: &mut Vec<prodigee_core::engine::NoteEvent>) {}
    /// Before it is started, `true` if it is for a file.
    fn mode(&self, _: bool) {}
    fn save(&self, _: *mut c_void) -> Vec<u8> {
        Vec::new()
    }
    fn load(&self, _: *mut c_void, _: &[u8]) {}
    fn show(&self, _: *mut c_void, _: &[f32], _: &mut dyn FnMut((u32, u32)) -> Result<u32, String>) -> Result<(), String> {
        Err("it has no window".into())
    }
    fn hide(&self) {}
    fn idle(&self, _: *mut c_void, _: &[f32]) -> bool {
        true
    }
    fn sized(&self, _: u32, _: u32) {}
}

#[derive(Default)]
pub struct Ports {
    pub count: usize,
    pub ins: Vec<usize>,
    pub outs: Vec<usize>,
    /// The port of each knob.
    pub knobs: Vec<usize>,
    /// Other controls, with the value they have.
    pub fixed: Vec<(usize, f32)>,
    pub latency: Option<usize>,
    /// Those that the format connects by itself.
    pub own: Vec<usize>,
}

impl Ports {
    /// One that works on only one side is made twice.
    pub fn twice(&self) -> bool {
        self.ins.len() == 1 && self.outs.len() == 1
    }

    pub fn buses(&self) -> (Vec<usize>, Vec<usize>) {
        if self.twice() { (vec![2], vec![2]) } else { (in_pairs(self.ins.len()), in_pairs(self.outs.len())) }
    }
}

pub struct Wired<K: Kind> {
    pub kind: K,
    ports: Ports,
    found: Found,
    moved: Arc<Moved>,
    handles: RefCell<Vec<*mut c_void>>,
    sr: Cell<f64>,
    /// One place for each port, sound or not.
    controls: UnsafeCell<Box<[f32]>>,
    sound: UnsafeCell<(Lines<f32>, Lines<f32>)>,
}

impl<K: Kind> Wired<K> {
    pub fn new(kind: K, ports: Ports, found: Found, moved: Arc<Moved>) -> Result<Wired<K>, String> {
        let mut controls = vec![0f32; ports.count].into_boxed_slice();
        for (&port, k) in ports.knobs.iter().zip(&found.knobs) {
            controls[port] = k.default as f32;
        }
        for &(port, value) in &ports.fixed {
            controls[port] = value;
        }
        let sound = (Lines::new(&found.inputs), Lines::new(&found.outputs));
        let me = Wired { kind, ports, found, moved, handles: RefCell::default(), sr: Cell::new(0.0), controls: UnsafeCell::new(controls), sound: UnsafeCell::new(sound) };
        me.build(48000.0)?;
        Ok(me)
    }

    fn build(&self, sr: f64) -> Result<(), String> {
        let state = self.first().map(|h| self.kind.save(h));
        self.handles.take().into_iter().for_each(|h| self.kind.end(h));
        let mut handles = Vec::new();
        for _ in 0..1 + self.ports.twice() as usize {
            let Some(h) = self.kind.new(sr) else {
                handles.into_iter().for_each(|h| self.kind.end(h));
                return Err("it could not be made".into());
            };
            handles.push(h);
        }
        // SAFETY: at home, and nobody makes it sound. Nothing of this moves
        unsafe {
            let controls = (*self.controls.get()).as_mut_ptr();
            let (a, b) = &*self.sound.get();
            for (copy, &h) in handles.iter().enumerate() {
                for port in (0..self.ports.count).filter(|p| !self.ports.own.contains(p)) {
                    self.kind.connect(h, port, controls.add(port).cast());
                }
                for (list, lines) in [(&self.ports.ins, a), (&self.ports.outs, b)] {
                    for (i, &port) in list.iter().enumerate() {
                        self.kind.connect(h, port, lines.channel(i + copy).cast());
                    }
                }
            }
            if let Some(state) = state.filter(|s| !s.is_empty()) {
                handles.iter().for_each(|h| self.kind.load(*h, &state));
            }
        }
        *self.handles.borrow_mut() = handles;
        self.sr.set(sr);
        Ok(())
    }

    fn first(&self) -> Option<*mut c_void> {
        self.handles.borrow().first().copied()
    }

    fn controls(&self) -> &[f32] {
        // SAFETY: numbers that others may be changing one by one
        unsafe { &*self.controls.get() }
    }
}

impl<K: Kind> Plugin for Wired<K> {
    fn found(&self) -> &Found {
        &self.found
    }

    fn moved(&self) -> &Arc<Moved> {
        &self.moved
    }

    fn start(&self, sr: f64, live: bool) -> Result<(), String> {
        self.kind.mode(!live);
        if sr != self.sr.get() {
            self.build(sr)?;
        }
        self.handles.borrow().iter().for_each(|h| self.kind.activate(*h));
        // how late it is, is only known after sounding
        if self.ports.latency.is_some() {
            unsafe { (*self.sound.get()).0.clear() };
            self.handles.borrow().iter().for_each(|h| self.kind.run(*h));
        }
        Ok(())
    }

    fn stop(&self) {
        self.handles.borrow().iter().for_each(|h| self.kind.deactivate(*h));
    }

    fn sound(&self, block: &mut Block) -> bool {
        // SAFETY: only the one that has the gate comes here, and with it nobody
        // builds others
        let (a, b) = unsafe { &mut *self.sound.get() };
        for &(knob, value) in block.changes {
            self.set(knob, value);
        }
        self.kind.before(block);
        a.fill(block.inputs);
        b.clear();
        for h in unsafe { &*self.handles.as_ptr() } {
            self.kind.run(*h);
        }
        if let Some(h) = unsafe { &*self.handles.as_ptr() }.first() {
            self.kind.after(*h);
        }
        self.kind.give(block.given);
        b.give(block.outs);
        true
    }

    fn value(&self, knob: usize) -> f64 {
        self.controls()[self.ports.knobs[knob]] as f64
    }

    fn set(&self, knob: usize, value: f64) {
        unsafe { (*self.controls.get())[self.ports.knobs[knob]] = value as f32 };
    }

    fn latency(&self) -> usize {
        self.ports.latency.map_or(0, |p| self.controls()[p].clamp(0.0, 1e6) as usize)
    }

    /// The knobs, how many they are, and what else it says.
    fn save(&self) -> Vec<u8> {
        let mut out = (self.ports.knobs.len() as u32).to_le_bytes().to_vec();
        out.extend((0..self.ports.knobs.len()).flat_map(|k| (self.value(k) as f32).to_le_bytes()));
        out.extend(self.first().map(|h| self.kind.save(h)).unwrap_or_default());
        out
    }

    fn load(&self, state: &[u8]) -> bool {
        let Some((n, rest)) = state.split_first_chunk::<4>() else { return false };
        let Some((knobs, rest)) = (u32::from_le_bytes(*n) as usize).checked_mul(4).and_then(|n| rest.split_at_checked(n)) else { return false };
        knobs.as_chunks::<4>().0.iter().take(self.ports.knobs.len()).enumerate().for_each(|(k, x)| self.set(k, f32::from_le_bytes(*x) as f64));
        if !rest.is_empty() {
            self.handles.borrow().iter().for_each(|h| self.kind.load(*h, rest));
        }
        true
    }

    fn show(&self, parent: &mut dyn FnMut((u32, u32)) -> Result<u32, String>) -> Result<(), String> {
        self.kind.show(self.first().ok_or("it is not running")?, self.controls(), parent)
    }

    fn hide(&self) {
        self.kind.hide();
    }

    fn idle(&self) -> bool {
        self.first().is_some_and(|h| self.kind.idle(h, self.controls()))
    }

    fn sized(&self, w: u32, h: u32) {
        self.kind.sized(w, h);
    }
}

impl<K: Kind> Drop for Wired<K> {
    fn drop(&mut self) {
        self.handles.take().into_iter().for_each(|h| self.kind.end(h));
    }
}

pub const SAMPLES: u32 = BLOCK as u32;

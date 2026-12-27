use crate::wired::{Kind, Ports, SAMPLES, Wired};
use crate::{Format, Found, Knob, Moved, Plugin, library, text};
use std::ffi::{c_char, c_int, c_ulong, c_void};
use std::path::Path;

#[repr(C)]
struct Range {
    hint: c_int,
    low: f32,
    high: f32,
}

type On = Option<unsafe extern "C" fn(*mut c_void)>;

#[repr(C)]
struct Descriptor {
    id: c_ulong,
    label: *const c_char,
    properties: c_int,
    name: *const c_char,
    maker: *const c_char,
    copyright: *const c_char,
    count: c_ulong,
    ports: *const c_int,
    names: *const *const c_char,
    ranges: *const Range,
    data: *mut c_void,
    new: Option<unsafe extern "C" fn(*const Descriptor, c_ulong) -> *mut c_void>,
    connect: Option<unsafe extern "C" fn(*mut c_void, c_ulong, *mut f32)>,
    activate: On,
    run: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
    run_adding: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
    gain: Option<unsafe extern "C" fn(*mut c_void, f32)>,
    deactivate: On,
    end: On,
}

fn all(path: &Path) -> Result<Vec<&'static Descriptor>, String> {
    let library = library(path)?;
    // SAFETY: that is how the function is in this format
    unsafe {
        let f = library.get::<unsafe extern "C" fn(c_ulong) -> *const Descriptor>(b"ladspa_descriptor\0").map_err(|_| "it is not a LADSPA plugin")?;
        Ok((0..1000).map_while(|i| f(i).as_ref()).collect())
    }
}

fn name(d: &Descriptor) -> String {
    format!("{}:{}", d.id, unsafe { text(d.label) })
}

pub fn ids(path: &Path) -> Result<Vec<String>, String> {
    crate::home::at_home(|| Ok(all(path)?.into_iter().map(name).collect()))
}

struct Ladspa(&'static Descriptor);

impl Kind for Ladspa {
    fn new(&self, sr: f64) -> Option<*mut c_void> {
        self.0.new.map(|f| unsafe { f(self.0, sr as c_ulong) }).filter(|h| !h.is_null())
    }
    fn connect(&self, handle: *mut c_void, port: usize, to: *mut c_void) {
        if let Some(f) = self.0.connect {
            unsafe { f(handle, port as c_ulong, to.cast()) };
        }
    }
    fn activate(&self, handle: *mut c_void) {
        if let Some(f) = self.0.activate {
            unsafe { f(handle) };
        }
    }
    fn deactivate(&self, handle: *mut c_void) {
        if let Some(f) = self.0.deactivate {
            unsafe { f(handle) };
        }
    }
    fn run(&self, handle: *mut c_void) {
        if let Some(f) = self.0.run {
            unsafe { f(handle, SAMPLES as c_ulong) };
        }
    }
    fn end(&self, handle: *mut c_void) {
        if let Some(f) = self.0.end {
            unsafe { f(handle) };
        }
    }
}

pub fn make(path: &Path, id: &str) -> Result<Box<dyn Plugin>, String> {
    let d = all(path)?.into_iter().find(|d| name(d) == id).ok_or("it is not in its file any more")?;
    let mut ports = Ports { count: d.count as usize, ..Default::default() };
    let mut knobs = Vec::new();
    for i in 0..ports.count {
        // SAFETY: there are as many as it says
        let (kind, label, range) = unsafe { (*d.ports.add(i), text(*d.names.add(i)), &*d.ranges.add(i)) };
        match (kind & 8 != 0, kind & 1 != 0) {
            (true, true) => ports.ins.push(i),
            (true, false) => ports.outs.push(i),
            (false, false) => {
                if label.to_lowercase().trim_start_matches('_') == "latency" {
                    ports.latency = Some(i);
                }
            }
            (false, true) => {
                ports.knobs.push(i);
                knobs.push(knob(i, label, range));
            }
        }
    }
    let (inputs, outputs) = ports.buses();
    if outputs.is_empty() {
        return Err("it gives no sound".into());
    }
    let found = Found { format: Format::Ladspa, path: path.into(), id: id.into(), name: unsafe { text(d.name) }, vendor: unsafe { text(d.maker) }, notes: false, sends: false, player: false, inputs, outputs, knobs, window: false };
    let moved = Moved::new(found.knobs.len());
    Ok(Box::new(Wired::new(Ladspa(d), ports, found, moved)?))
}

fn knob(i: usize, label: String, r: &Range) -> Knob {
    let has = |bit: i32| r.hint & bit != 0;
    let scale = if has(8) { 48000.0 } else { 1.0 };
    let (mut min, mut max) = (if has(1) { r.low as f64 * scale } else { 0.0 }, if has(2) { r.high as f64 * scale } else { 1.0 });
    if has(4) {
        (min, max) = (0.0, 1.0);
    } else if !(min.is_finite() && max > min) {
        min = if min.is_finite() { min } else { 0.0 };
        max = min + 1.0;
    }
    let log = has(16) && min > 0.0;
    let at = |x: f64| if log { min * (max / min).powf(x) } else { min + (max - min) * x };
    let default = match r.hint & 0x3c0 {
        0x40 => min,
        0x80 => at(0.25),
        0xc0 => at(0.5),
        0x100 => at(0.75),
        0x140 => max,
        0x240 => 1.0,
        0x280 => 100.0,
        0x2c0 => 440.0,
        _ => 0f64.clamp(min, max),
    };
    // `Gain (dB)`
    let (name, unit) = label.strip_suffix(')').and_then(|l| l.rsplit_once(" (")).map(|(n, u)| (n.to_string(), u.to_string())).filter(|u| u.1.len() < 6).unwrap_or((label, String::new()));
    let names = if has(4) { vec!["off".into(), "on".into()] } else { Vec::new() };
    Knob { key: format!("p{i}"), name, min, max, default: default.clamp(min, max), unit, log, whole: has(32) || has(4), names, ..Default::default() }
}

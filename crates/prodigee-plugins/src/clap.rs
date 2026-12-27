use crate::home::{every, here, leave, when};
use crate::lines::Lines;
use crate::{Block, Format, Found, GIVEN, Knob, Moved, Plugin, What, chars, give, give_midi, library, text};
use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::gui::*;
use clap_sys::ext::latency::*;
use clap_sys::ext::log::*;
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::ext::posix_fd_support::*;
use clap_sys::ext::render::*;
use clap_sys::ext::state::*;
use clap_sys::ext::thread_check::*;
use clap_sys::ext::timer_support::*;
use clap_sys::factory::plugin_factory::*;
use clap_sys::fixedpoint::{CLAP_BEATTIME_FACTOR, CLAP_SECTIME_FACTOR};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::{CLAP_PROCESS_ERROR, clap_process};
use clap_sys::stream::*;
use clap_sys::version::CLAP_VERSION;
use prodigee_core::engine::{BLOCK, NoteEvent};
use std::cell::{Cell, UnsafeCell};
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

thread_local! {
    /// This thread is making sound now.
    static SOUNDING: Cell<bool> = const { Cell::new(false) };
}

/// What the plugin has of us.
struct Host {
    clap: clap_host,
    moved: Arc<Moved>,
    plugin: Cell<*const clap_plugin>,
    window: Cell<u32>,
    timers: UnsafeCell<Vec<(u32, u32)>>,
    files: UnsafeCell<Vec<(i32, u32)>>,
    /// The ids of the knobs, in order.
    ids: UnsafeCell<Vec<(u32, usize)>>,
    closed: Cell<bool>,
    /// The notes that it gave in this block.
    given: UnsafeCell<Vec<NoteEvent>>,
}

impl Host {
    /// # Safety
    /// It is the one that we gave to the plugin, which does not outlive it.
    unsafe fn of<'a>(host: *const clap_host) -> &'a Host {
        unsafe { &*(*host).host_data.cast::<Host>() }
    }

    fn knob(&self, id: u32) -> Option<usize> {
        // SAFETY: it is written only while the plugin is made
        let ids = unsafe { &*self.ids.get() };
        ids.binary_search_by_key(&id, |i| i.0).ok().map(|i| ids[i].1)
    }
}

unsafe extern "C" fn extension(_: *const clap_host, id: *const c_char) -> *const c_void {
    static PARAMS: clap_host_params = clap_host_params { rescan: Some(rescan), clear: Some(clear), request_flush: Some(flush) };
    static STATE: clap_host_state = clap_host_state { mark_dirty: Some(dirty) };
    static THREADS: clap_host_thread_check = clap_host_thread_check { is_main_thread: Some(is_main), is_audio_thread: Some(is_sound) };
    static LATENCY: clap_host_latency = clap_host_latency { changed: Some(restart) };
    static LOG: clap_host_log = clap_host_log { log: Some(say) };
    static GUI: clap_host_gui = clap_host_gui { resize_hints_changed: Some(nothing), request_resize: Some(resize), request_show: Some(yes), request_hide: Some(yes), closed: Some(closed) };
    static TIMERS: clap_host_timer_support = clap_host_timer_support { register_timer: Some(add_timer), unregister_timer: Some(remove_timer) };
    static FILES: clap_host_posix_fd_support = clap_host_posix_fd_support { register_fd: Some(add_file), modify_fd: Some(change_file), unregister_fd: Some(remove_file) };
    static AUDIO: clap_host_audio_ports = clap_host_audio_ports { is_rescan_flag_supported: Some(no_flag), rescan: Some(ports) };
    static NOTES: clap_host_note_ports = clap_host_note_ports { supported_dialects: Some(dialects), rescan: Some(ports) };
    let id = unsafe { CStr::from_ptr(id) };
    let all: [(&CStr, *const c_void); 10] = [
        (CLAP_EXT_PARAMS, (&raw const PARAMS).cast()),
        (CLAP_EXT_STATE, (&raw const STATE).cast()),
        (CLAP_EXT_THREAD_CHECK, (&raw const THREADS).cast()),
        (CLAP_EXT_LATENCY, (&raw const LATENCY).cast()),
        (CLAP_EXT_LOG, (&raw const LOG).cast()),
        (CLAP_EXT_GUI, (&raw const GUI).cast()),
        (CLAP_EXT_TIMER_SUPPORT, (&raw const TIMERS).cast()),
        (CLAP_EXT_POSIX_FD_SUPPORT, (&raw const FILES).cast()),
        (CLAP_EXT_AUDIO_PORTS, (&raw const AUDIO).cast()),
        (CLAP_EXT_NOTE_PORTS, (&raw const NOTES).cast()),
    ];
    all.iter().find(|e| e.0 == id).map_or(null(), |e| e.1)
}

unsafe extern "C" fn nothing(_: *const clap_host) {}
unsafe extern "C" fn yes(_: *const clap_host) -> bool {
    true
}
unsafe extern "C" fn no_flag(_: *const clap_host, _: u32) -> bool {
    false
}
unsafe extern "C" fn ports(_: *const clap_host, _: u32) {}
unsafe extern "C" fn dialects(_: *const clap_host) -> u32 {
    CLAP_NOTE_DIALECT_CLAP | CLAP_NOTE_DIALECT_MIDI
}
unsafe extern "C" fn rescan(host: *const clap_host, flags: u32) {
    if flags & (CLAP_PARAM_RESCAN_VALUES | CLAP_PARAM_RESCAN_ALL) != 0 {
        unsafe { Host::of(host) }.moved.again.store(true, Relaxed);
    }
}
unsafe extern "C" fn clear(_: *const clap_host, _: u32, _: u32) {}
/// It is always sounding, so what it has to say will be asked for soon.
unsafe extern "C" fn flush(_: *const clap_host) {}
unsafe extern "C" fn dirty(host: *const clap_host) {
    unsafe { Host::of(host) }.moved.changed.store(true, Relaxed);
}
unsafe extern "C" fn is_main(_: *const clap_host) -> bool {
    here() && !SOUNDING.get()
}
unsafe extern "C" fn is_sound(_: *const clap_host) -> bool {
    SOUNDING.get()
}
unsafe extern "C" fn restart(host: *const clap_host) {
    unsafe { Host::of(host) }.moved.restart.store(true, Relaxed);
}
unsafe extern "C" fn call(host: *const clap_host) {
    unsafe { Host::of(host) }.moved.call.store(true, Relaxed);
}
unsafe extern "C" fn say(_: *const clap_host, _: i32, _: *const c_char) {}
unsafe extern "C" fn resize(host: *const clap_host, w: u32, h: u32) -> bool {
    let window = unsafe { Host::of(host) }.window.get();
    if window != 0 {
        crate::window::resize(window, (w, h));
    }
    window != 0
}
unsafe extern "C" fn closed(host: *const clap_host, _: bool) {
    unsafe { Host::of(host) }.closed.set(true);
}
unsafe extern "C" fn add_timer(host: *const clap_host, time: u32, id: *mut u32) -> bool {
    let h = unsafe { Host::of(host) };
    let number = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let (n, at) = (number.clone(), host as usize);
    let timer = every(Duration::from_millis(time.max(10) as u64), move || {
        let plugin = unsafe { Host::of(at as *const clap_host) }.plugin.get();
        if let Some(f) = unsafe { ask::<clap_plugin_timer_support>(plugin, CLAP_EXT_TIMER_SUPPORT) }.and_then(|t| t.on_timer) {
            unsafe { f(plugin, n.load(Relaxed)) };
        }
    });
    number.store(timer, Relaxed);
    unsafe {
        *id = timer;
        (&mut *h.timers.get()).push((timer, timer));
    }
    true
}
unsafe extern "C" fn remove_timer(host: *const clap_host, id: u32) -> bool {
    leave(id);
    unsafe { (&mut *Host::of(host).timers.get()).retain(|t| t.0 != id) };
    true
}
unsafe extern "C" fn add_file(host: *const clap_host, fd: i32, _: u32) -> bool {
    let at = host as usize;
    let id = when(fd, move || {
        let plugin = unsafe { Host::of(at as *const clap_host) }.plugin.get();
        if let Some(f) = unsafe { ask::<clap_plugin_posix_fd_support>(plugin, CLAP_EXT_POSIX_FD_SUPPORT) }.and_then(|t| t.on_fd) {
            unsafe { f(plugin, fd, CLAP_POSIX_FD_READ) };
        }
    });
    unsafe { (&mut *Host::of(host).files.get()).push((fd, id)) };
    true
}
unsafe extern "C" fn change_file(_: *const clap_host, _: i32, _: u32) -> bool {
    true
}
unsafe extern "C" fn remove_file(host: *const clap_host, fd: i32) -> bool {
    let files = unsafe { &mut *Host::of(host).files.get() };
    files.extract_if(.., |f| f.0 == fd).for_each(|f| leave(f.1));
    true
}

/// # Safety
/// The plugin is alive and `T` is what that extension is.
unsafe fn ask<'a, T>(plugin: *const clap_plugin, id: &CStr) -> Option<&'a T> {
    unsafe {
        let f = (*plugin).get_extension?;
        f(plugin, id.as_ptr()).cast::<T>().as_ref()
    }
}

fn factory(path: &Path) -> Result<&'static clap_plugin_factory, String> {
    let library = library(path)?;
    // SAFETY: that is what the format says that is there
    unsafe {
        let entry = library.get::<*const clap_plugin_entry>(b"clap_entry\0").map_err(|e| e.to_string())?;
        let entry = entry.as_ref().ok_or("it has no entry")?;
        static READY: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
        let mut ready = READY.lock().map_err(|e| e.to_string())?;
        if !ready.contains(&(std::ptr::from_ref(entry) as usize)) {
            let path = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            if !entry.init.is_some_and(|f| f(path.as_ptr())) {
                return Err("it does not want to start".into());
            }
            ready.push(std::ptr::from_ref(entry) as usize);
        }
        entry.get_factory.and_then(|f| f(CLAP_PLUGIN_FACTORY_ID.as_ptr()).cast::<clap_plugin_factory>().as_ref()).ok_or_else(|| "it makes no plugins".into())
    }
}

pub fn ids(path: &Path) -> Result<Vec<String>, String> {
    crate::home::at_home(|| unsafe {
        let f = factory(path)?;
        let (Some(count), Some(describe)) = (f.get_plugin_count, f.get_plugin_descriptor) else { return Err("it makes no plugins".into()) };
        Ok((0..count(f)).filter_map(|i| describe(f, i).as_ref()).map(|d| text(d.id)).collect())
    })
}

enum Buffers {
    Half(Lines<f32>, Lines<f32>),
    Full(Lines<f64>, Lines<f64>),
}

struct Sound {
    buffers: Buffers,
    ins: Vec<clap_audio_buffer>,
    outs: Vec<clap_audio_buffer>,
    events: Vec<Event>,
}

/// Any of those that we send. The head is always the first.
#[repr(C)]
union Event {
    head: clap_event_header,
    note: clap_event_note,
    param: clap_event_param_value,
    midi: clap_event_midi,
    expression: clap_event_note_expression,
}

pub struct Clap {
    plugin: *const clap_plugin,
    host: Box<Host>,
    found: Found,
    ids: Vec<(u32, *mut c_void)>,
    dialect: u32,
    sound: UnsafeCell<Sound>,
    floating: Cell<bool>,
    timer: u32,
}

pub fn make(path: &Path, id: &str) -> Result<Box<dyn Plugin>, String> {
    let factory = factory(path)?;
    let moved = Moved::new(0);
    let mut host = Box::new(Host {
        clap: clap_host {
            clap_version: CLAP_VERSION,
            host_data: null_mut(),
            name: c"prodigee".as_ptr(),
            vendor: c"prodigee".as_ptr(),
            url: c"".as_ptr(),
            version: c"0.1".as_ptr(),
            get_extension: Some(extension),
            request_restart: Some(restart),
            request_process: Some(nothing),
            request_callback: Some(call),
        },
        moved,
        plugin: Cell::new(null()),
        window: Cell::new(0),
        timers: UnsafeCell::default(),
        files: UnsafeCell::default(),
        ids: UnsafeCell::default(),
        closed: Cell::new(false),
        given: UnsafeCell::new(Vec::with_capacity(GIVEN)),
    });
    host.clap.host_data = std::ptr::from_ref::<Host>(&host).cast_mut().cast();
    let name = CString::new(id).map_err(|e| e.to_string())?;
    // SAFETY: all of this is called at home and as the format says, and the
    // host is in a box that lives longer than the plugin
    unsafe {
        let plugin = factory.create_plugin.map_or(null(), |f| f(factory, &host.clap, name.as_ptr()));
        let p = plugin.as_ref().ok_or("it could not be made")?;
        host.plugin.set(plugin);
        if !p.init.is_some_and(|f| f(plugin)) {
            if let Some(f) = p.destroy {
                f(plugin);
            }
            return Err("it could not be started".into());
        }
        let channels = |input: bool| -> (Vec<usize>, bool) {
            let Some(e) = ask::<clap_plugin_audio_ports>(plugin, CLAP_EXT_AUDIO_PORTS) else { return (Vec::new(), true) };
            let (Some(count), Some(get)) = (e.count, e.get) else { return (Vec::new(), true) };
            let mut wide = true;
            let all = (0..count(plugin, input)).filter_map(|i| {
                let mut info: clap_audio_port_info = std::mem::zeroed();
                get(plugin, i, input, &mut info).then(|| {
                    wide &= info.flags & CLAP_AUDIO_PORT_SUPPORTS_64BITS != 0;
                    info.channel_count as usize
                })
            }).collect();
            (all, wide)
        };
        let ((inputs, a), (outputs, b)) = (channels(true), channels(false));
        let mut dialect = 0;
        let gives = ask::<clap_plugin_note_ports>(plugin, CLAP_EXT_NOTE_PORTS).and_then(|e| e.count).is_some_and(|f| f(plugin, false) > 0);
        if let Some(e) = ask::<clap_plugin_note_ports>(plugin, CLAP_EXT_NOTE_PORTS)
            && let (Some(count), Some(get)) = (e.count, e.get)
            && count(plugin, true) > 0
        {
            let mut info: clap_note_port_info = std::mem::zeroed();
            if get(plugin, 0, true, &mut info) {
                dialect = if info.supported_dialects & CLAP_NOTE_DIALECT_CLAP != 0 { CLAP_NOTE_DIALECT_CLAP } else { CLAP_NOTE_DIALECT_MIDI };
            }
        }
        let d = &*p.desc;
        let mut features = Vec::new();
        let mut at = d.features;
        while !at.is_null() && !(*at).is_null() {
            features.push(text(*at));
            at = at.add(1);
        }
        let (mut ids, mut knobs) = (Vec::new(), Vec::new());
        if let Some(e) = ask::<clap_plugin_params>(plugin, CLAP_EXT_PARAMS)
            && let (Some(count), Some(get)) = (e.count, e.get_info)
        {
            for i in 0..count(plugin) {
                let mut info: clap_param_info = std::mem::zeroed();
                if !get(plugin, i, &mut info) || info.flags & (CLAP_PARAM_IS_HIDDEN | CLAP_PARAM_IS_READONLY) != 0 {
                    continue;
                }
                // with some, what they say that is the default is not how they start
                let mut now = info.default_value;
                if let Some(f) = e.get_value {
                    f(plugin, info.id, &mut now);
                }
                let mut k = Knob {
                    key: format!("p{}", info.id),
                    name: chars(&info.name),
                    group: chars(&info.module).replace('/', " "),
                    min: info.min_value,
                    max: info.max_value,
                    default: now,
                    whole: info.flags & CLAP_PARAM_IS_STEPPED != 0,
                    ..Default::default()
                };
                k.write(|value| {
                    let mut to = [0; 128];
                    e.value_to_text.is_some_and(|f| f(plugin, info.id, value, to.as_mut_ptr(), 128)).then(|| chars(&to))
                });
                ids.push((info.id, info.cookie));
                knobs.push(k);
            }
        }
        let asked = host.moved.call.load(Relaxed);
        host.moved = Moved::new(ids.len());
        host.moved.call.store(asked, Relaxed);
        let mut sorted: Vec<_> = ids.iter().enumerate().map(|(i, p)| (p.0, i)).collect();
        sorted.sort_unstable();
        *host.ids.get() = sorted;
        let window = ask::<clap_plugin_gui>(plugin, CLAP_EXT_GUI).is_some();
        let found = Found {
            format: Format::Clap,
            path: path.into(),
            id: id.into(),
            name: text(d.name),
            vendor: text(d.vendor),
            sends: dialect != 0 && gives && !outputs.is_empty() && !features.iter().any(|f| f == "note-effect"),
            player: dialect != 0 && gives && (outputs.is_empty() || features.iter().any(|f| f == "note-effect")),
            notes: dialect != 0 && (inputs.is_empty() || features.iter().any(|f| f == "instrument")),
            inputs,
            outputs,
            knobs,
            window,
        };
        // what it wants to do in its thread
        let (flag, at) = (host.moved.clone(), plugin as usize);
        let timer = every(Duration::from_millis(15), move || {
            let plugin = at as *const clap_plugin;
            if flag.call.swap(false, Relaxed)
                && let Some(f) = (*plugin).on_main_thread
            {
                f(plugin);
            }
        });
        let row = |n: usize| (0..n).map(|_| clap_audio_buffer { data32: null_mut(), data64: null_mut(), channel_count: 0, latency: 0, constant_mask: 0 }).collect::<Vec<_>>();
        let sound = Sound {
            buffers: if a && b { Buffers::Full(Lines::new(&found.inputs), Lines::new(&found.outputs)) } else { Buffers::Half(Lines::new(&found.inputs), Lines::new(&found.outputs)) },
            ins: row(found.inputs.len()),
            outs: row(found.outputs.len()),
            events: Vec::with_capacity(2048 + 2 * found.knobs.len()),
        };
        Ok(Box::new(Clap { plugin, host, found, ids, dialect, sound: UnsafeCell::new(sound), floating: Cell::new(false), timer }))
    }
}

fn head<T>(at: usize, kind: u16) -> clap_event_header {
    clap_event_header { size: size_of::<T>() as u32, time: at as u32, space_id: CLAP_CORE_EVENT_SPACE_ID, type_: kind, flags: 0 }
}

unsafe extern "C" fn count(list: *const clap_input_events) -> u32 {
    unsafe { (&*(*list).ctx.cast::<Vec<Event>>()).len() as u32 }
}
unsafe extern "C" fn event(list: *const clap_input_events, i: u32) -> *const clap_event_header {
    unsafe { (&*(*list).ctx.cast::<Vec<Event>>()).get(i as usize).map_or(null(), |e| std::ptr::from_ref(e).cast()) }
}
/// What its window moved comes this way.
unsafe extern "C" fn hear(list: *const clap_output_events, event: *const clap_event_header) -> bool {
    unsafe {
        let host = &*(*list).ctx.cast::<Host>();
        if (*event).space_id != CLAP_CORE_EVENT_SPACE_ID {
            return true;
        }
        let at = (*event).time as i64;
        match (*event).type_ {
            CLAP_EVENT_PARAM_VALUE => {
                let e = &*event.cast::<clap_event_param_value>();
                if let Some(knob) = host.knob(e.param_id) {
                    host.moved.turn(knob, e.value);
                }
            }
            // notes only come while it sounds, from only one thread
            _ if !SOUNDING.get() => {}
            CLAP_EVENT_NOTE_ON => {
                let e = &*event.cast::<clap_event_note>();
                // as soft as it can be, but it sounds
                give(&mut *host.given.get(), at, e.key as i64, e.velocity.max(0.005));
            }
            CLAP_EVENT_NOTE_OFF | CLAP_EVENT_NOTE_CHOKE => {
                let e = &*event.cast::<clap_event_note>();
                give(&mut *host.given.get(), at, e.key as i64, 0.0);
            }
            CLAP_EVENT_MIDI => give_midi(&mut *host.given.get(), at, &(*event.cast::<clap_event_midi>()).data),
            _ => {}
        }
    }
    true
}

impl Clap {
    fn ask<T>(&self, id: &CStr) -> Option<&T> {
        // SAFETY: each one is asked with its type
        unsafe { ask(self.plugin, id) }
    }

    fn param(&self, knob: usize, value: f64) -> Event {
        let (param_id, cookie) = self.ids[knob];
        Event { param: clap_event_param_value { header: head::<clap_event_param_value>(0, CLAP_EVENT_PARAM_VALUE), param_id, cookie, note_id: -1, port_index: -1, channel: -1, key: -1, value } }
    }
}

impl Plugin for Clap {
    fn found(&self) -> &Found {
        &self.found
    }

    fn moved(&self) -> &Arc<Moved> {
        &self.host.moved
    }

    fn start(&self, sr: f64, live: bool) -> Result<(), String> {
        // SAFETY: at home, and nobody makes it sound
        unsafe {
            if let Some(f) = self.ask::<clap_plugin_render>(CLAP_EXT_RENDER).and_then(|r| r.set) {
                f(self.plugin, if live { CLAP_RENDER_REALTIME } else { CLAP_RENDER_OFFLINE });
            }
            if !(*self.plugin).activate.is_some_and(|f| f(self.plugin, sr, BLOCK as u32, BLOCK as u32)) {
                return Err("it cannot sound like this".into());
            }
            SOUNDING.set(true);
            let started = (*self.plugin).start_processing.is_none_or(|f| f(self.plugin));
            SOUNDING.set(false);
            if !started && let Some(f) = (*self.plugin).deactivate {
                f(self.plugin);
            }
            if started { Ok(()) } else { Err("it does not start to sound".into()) }
        }
    }

    fn stop(&self) {
        unsafe {
            SOUNDING.set(true);
            if let Some(f) = (*self.plugin).stop_processing {
                f(self.plugin);
            }
            SOUNDING.set(false);
            if let Some(f) = (*self.plugin).deactivate {
                f(self.plugin);
            }
        }
    }

    fn sound(&self, block: &mut Block) -> bool {
        // SAFETY: only the one that has the gate comes here
        let s = unsafe { &mut *self.sound.get() };
        s.events.clear();
        for &(knob, value) in block.changes {
            s.events.push(self.param(knob, value));
        }
        for &(at, what) in block.events {
            let note = |kind, pitch: u8, velocity| Event { note: clap_event_note { header: head::<clap_event_note>(at, kind), note_id: -1, port_index: 0, channel: 0, key: pitch as i16, velocity } };
            let midi = || Event { midi: clap_event_midi { header: head::<clap_event_midi>(at, CLAP_EVENT_MIDI), port_index: 0, data: what.midi() } };
            let e = match what {
                _ if self.dialect == 0 => continue,
                What::On(pitch, vel) if self.dialect == CLAP_NOTE_DIALECT_CLAP => note(CLAP_EVENT_NOTE_ON, pitch, vel),
                What::Off(pitch) if self.dialect == CLAP_NOTE_DIALECT_CLAP => note(CLAP_EVENT_NOTE_OFF, pitch, 0.0),
                // the wheels, as they come from a keyboard, for all that know them
                _ => midi(),
            };
            s.events.push(e);
        }
        let now = &block.now;
        let beats = |x: f64| (x * CLAP_BEATTIME_FACTOR as f64).round() as i64;
        let transport = clap_event_transport {
            header: head::<clap_event_transport>(0, CLAP_EVENT_TRANSPORT),
            flags: CLAP_TRANSPORT_HAS_TEMPO | CLAP_TRANSPORT_HAS_BEATS_TIMELINE | CLAP_TRANSPORT_HAS_SECONDS_TIMELINE | CLAP_TRANSPORT_HAS_TIME_SIGNATURE | if now.playing { CLAP_TRANSPORT_IS_PLAYING } else { 0 },
            song_pos_beats: beats(now.beat),
            song_pos_seconds: (now.beat * 60.0 / now.bpm * CLAP_SECTIME_FACTOR as f64).round() as i64,
            tempo: now.bpm,
            tempo_inc: 0.0,
            loop_start_beats: 0,
            loop_end_beats: 0,
            loop_start_seconds: 0,
            loop_end_seconds: 0,
            bar_start: beats(now.bar),
            bar_number: now.number,
            tsig_num: now.meter.0,
            tsig_denom: now.meter.1,
        };
        let input = clap_input_events { ctx: (&raw mut s.events).cast(), size: Some(count), get: Some(event) };
        let output = clap_output_events { ctx: std::ptr::from_ref::<Host>(&self.host).cast_mut().cast(), try_push: Some(hear) };
        macro_rules! point {
            ($lines:expr, $row:expr, $which:ident) => {
                for (i, b) in $row.iter_mut().enumerate() {
                    b.$which = $lines.bus(i);
                    b.channel_count = $lines.buses[i].1 as u32;
                    b.constant_mask = 0;
                }
            };
        }
        match &mut s.buffers {
            Buffers::Half(a, b) => {
                a.fill(block.inputs);
                point!(a, s.ins, data32);
                point!(b, s.outs, data32);
            }
            Buffers::Full(a, b) => {
                a.fill(block.inputs);
                point!(a, s.ins, data64);
                point!(b, s.outs, data64);
            }
        }
        let process = clap_process {
            steady_time: now.steady,
            frames_count: BLOCK as u32,
            transport: &transport,
            audio_inputs: s.ins.as_ptr(),
            audio_outputs: s.outs.as_mut_ptr(),
            audio_inputs_count: s.ins.len() as u32,
            audio_outputs_count: s.outs.len() as u32,
            in_events: &input,
            out_events: &output,
        };
        let before = SOUNDING.replace(true);
        // SAFETY: all that it points to is alive until it ends
        let status = unsafe { (*self.plugin).process.map_or(CLAP_PROCESS_ERROR, |f| f(self.plugin, &process)) };
        SOUNDING.set(before);
        block.given.append(unsafe { &mut *self.host.given.get() });
        match &mut s.buffers {
            Buffers::Half(_, b) => {
                if status == CLAP_PROCESS_ERROR {
                    b.clear();
                }
                b.give(block.outs);
            }
            Buffers::Full(_, b) => {
                if status == CLAP_PROCESS_ERROR {
                    b.clear();
                }
                b.give(block.outs);
            }
        }
        true
    }

    fn value(&self, knob: usize) -> f64 {
        let mut value = 0.0;
        if let Some(f) = self.ask::<clap_plugin_params>(CLAP_EXT_PARAMS).and_then(|p| p.get_value) {
            unsafe { f(self.plugin, self.ids[knob].0, &mut value) };
        }
        value
    }

    fn set(&self, knob: usize, value: f64) {
        let mut events = vec![self.param(knob, value)];
        let input = clap_input_events { ctx: (&raw mut events).cast(), size: Some(count), get: Some(event) };
        let output = clap_output_events { ctx: std::ptr::from_ref::<Host>(&self.host).cast_mut().cast(), try_push: Some(hear) };
        if let Some(f) = self.ask::<clap_plugin_params>(CLAP_EXT_PARAMS).and_then(|p| p.flush) {
            unsafe { f(self.plugin, &input, &output) };
        }
    }

    fn latency(&self) -> usize {
        self.ask::<clap_plugin_latency>(CLAP_EXT_LATENCY).and_then(|l| l.get).map_or(0, |f| unsafe { f(self.plugin) } as usize)
    }

    fn save(&self) -> Vec<u8> {
        unsafe extern "C" fn write(stream: *const clap_ostream, data: *const c_void, size: u64) -> i64 {
            unsafe { (&mut *(*stream).ctx.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(data.cast(), size as usize)) };
            size as i64
        }
        let mut out: Vec<u8> = Vec::new();
        let stream = clap_ostream { ctx: (&raw mut out).cast(), write: Some(write) };
        let good = self.ask::<clap_plugin_state>(CLAP_EXT_STATE).and_then(|s| s.save).is_some_and(|f| unsafe { f(self.plugin, &stream) });
        if good { out } else { Vec::new() }
    }

    fn load(&self, state: &[u8]) -> bool {
        unsafe extern "C" fn read(stream: *const clap_istream, data: *mut c_void, size: u64) -> i64 {
            unsafe {
                let left = &mut *(*stream).ctx.cast::<&[u8]>();
                let n = left.len().min(size as usize);
                std::ptr::copy_nonoverlapping(left.as_ptr(), data.cast(), n);
                *left = &left[n..];
                n as i64
            }
        }
        let mut left = state;
        let stream = clap_istream { ctx: (&raw mut left).cast(), read: Some(read) };
        self.ask::<clap_plugin_state>(CLAP_EXT_STATE).and_then(|s| s.load).is_some_and(|f| unsafe { f(self.plugin, &stream) })
    }

    fn show(&self, parent: &mut dyn FnMut((u32, u32)) -> Result<u32, String>) -> Result<(), String> {
        let gui = self.ask::<clap_plugin_gui>(CLAP_EXT_GUI).ok_or("it has no window")?;
        let x11 = CLAP_WINDOW_API_X11.as_ptr();
        // SAFETY: in the order that the format says, at home
        unsafe {
            let can = |api, floating| gui.is_api_supported.is_some_and(|f| f(self.plugin, api, floating));
            let wayland = CLAP_WINDOW_API_WAYLAND.as_ptr();
            let (api, floating) = if !crate::window::there() {
                // without X11, only a window that it makes itself
                if can(wayland, true) { (wayland, true) } else { return Err("it needs X11 or XWayland".into()) }
            } else if can(x11, false) {
                (x11, false)
            } else if can(x11, true) {
                (x11, true)
            } else if can(wayland, true) {
                (wayland, true)
            } else {
                return Err("its window is not of X11".into());
            };
            if !gui.create.is_some_and(|f| f(self.plugin, api, floating)) {
                return Err("its window could not be made".into());
            }
            self.floating.set(floating);
            self.host.closed.set(false);
            if !floating {
                let mut size = (640, 480);
                if let Some(f) = gui.get_size {
                    f(self.plugin, &mut size.0, &mut size.1);
                }
                let id = parent(size)?;
                self.host.window.set(id);
                let window = clap_window { api: x11, specific: clap_window_handle { x11: id as _ } };
                if !gui.set_parent.is_some_and(|f| f(self.plugin, &window)) {
                    return Err("its window does not go into ours".into());
                }
            }
            if let Some(f) = gui.show {
                f(self.plugin);
            }
        }
        Ok(())
    }

    fn hide(&self) {
        self.host.window.set(0);
        if let Some(f) = self.ask::<clap_plugin_gui>(CLAP_EXT_GUI).and_then(|g| g.destroy) {
            unsafe { f(self.plugin) };
        }
    }

    fn idle(&self) -> bool {
        !self.host.closed.get()
    }

    fn sized(&self, mut w: u32, mut h: u32) {
        let Some(gui) = self.ask::<clap_plugin_gui>(CLAP_EXT_GUI) else { return };
        unsafe {
            if gui.can_resize.is_some_and(|f| f(self.plugin)) {
                if let Some(f) = gui.adjust_size {
                    f(self.plugin, &mut w, &mut h);
                }
                if let Some(f) = gui.set_size {
                    f(self.plugin, w, h);
                }
            }
        }
    }
}

impl Drop for Clap {
    fn drop(&mut self) {
        leave(self.timer);
        unsafe {
            if let Some(f) = (*self.plugin).destroy {
                f(self.plugin);
            }
            for t in (&mut *self.host.timers.get()).drain(..) {
                leave(t.0);
            }
            for f in (&mut *self.host.files.get()).drain(..) {
                leave(f.1);
            }
        }
    }
}

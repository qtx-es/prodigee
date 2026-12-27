//! A plugin to test with: CLAP, only for notes. Each one comes out as it was and
//! again higher, the second softer. Another one of the file has sound too.

use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::note_ports::*;
use clap_sys::ext::params::*;
use clap_sys::factory::plugin_factory::*;
use clap_sys::host::clap_host;
use clap_sys::plugin::*;
use clap_sys::process::*;
use clap_sys::version::CLAP_VERSION;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::{null, null_mut};

struct Tiny {
    plugin: clap_plugin,
    /// Semitones that the second is higher.
    up: f64,
    /// It has sound too.
    sounds: bool,
}

unsafe fn me<'a>(plugin: *const clap_plugin) -> &'a mut Tiny {
    unsafe { &mut *(*plugin).plugin_data.cast::<Tiny>() }
}

struct Features([*const c_char; 2]);
struct Names([clap_plugin_descriptor; 2]);
// SAFETY: texts that never change
unsafe impl Sync for Features {}
unsafe impl Sync for Names {}

static NOTES: Features = Features([CLAP_NOTE, null()]);
static SOUND: Features = Features([c"audio-effect".as_ptr(), null()]);
const CLAP_NOTE: *const c_char = c"note-effect".as_ptr();

const fn name(id: &'static CStr, name: &'static CStr, features: &'static Features) -> clap_plugin_descriptor {
    let no = c"".as_ptr();
    clap_plugin_descriptor { clap_version: CLAP_VERSION, id: id.as_ptr(), name: name.as_ptr(), vendor: c"prodigee".as_ptr(), url: no, manual_url: no, support_url: no, version: no, description: no, features: features.0.as_ptr() }
}
static ALL: Names = Names([name(c"tiny.notes", c"Tiny Notes", &NOTES), name(c"tiny.both", c"Tiny Both", &SOUND)]);

unsafe extern "C" fn yes(_: *const clap_plugin) -> bool {
    true
}
unsafe extern "C" fn nothing(_: *const clap_plugin) {}
unsafe extern "C" fn activate(_: *const clap_plugin, _: f64, _: u32, _: u32) -> bool {
    true
}
unsafe extern "C" fn destroy(plugin: *const clap_plugin) {
    drop(unsafe { Box::from_raw((*plugin).plugin_data.cast::<Tiny>()) });
}

unsafe fn read(t: &mut Tiny, list: *const clap_input_events, mut note: impl FnMut(&clap_event_note, f64)) {
    unsafe {
        let (size, get) = ((*list).size.unwrap(), (*list).get.unwrap());
        for i in 0..size(list) {
            let e = get(list, i);
            match (*e).type_ {
                CLAP_EVENT_PARAM_VALUE => t.up = (*e.cast::<clap_event_param_value>()).value,
                CLAP_EVENT_NOTE_ON | CLAP_EVENT_NOTE_OFF => note(&*e.cast(), t.up),
                _ => {}
            }
        }
    }
}

unsafe extern "C" fn process(plugin: *const clap_plugin, p: *const clap_process) -> clap_process_status {
    unsafe {
        let p = &*p;
        read(me(plugin), p.in_events, |e, up| {
            let push = (*p.out_events).try_push.unwrap();
            push(p.out_events, (&raw const *e).cast());
            let mut other = *e;
            other.key += up as i16;
            other.velocity *= 0.5;
            push(p.out_events, (&raw const other).cast());
        });
        for port in 0..p.audio_outputs_count.min(p.audio_inputs_count) as usize {
            for c in 0..2 {
                std::ptr::copy_nonoverlapping(*(*p.audio_inputs.add(port)).data32.add(c), *(*p.audio_outputs.add(port)).data32.add(c), p.frames_count as usize);
            }
        }
    }
    CLAP_PROCESS_CONTINUE
}

unsafe extern "C" fn one(_: *const clap_plugin, _: bool) -> u32 {
    1
}
unsafe extern "C" fn note_port(_: *const clap_plugin, _: u32, _: bool, info: *mut clap_note_port_info) -> bool {
    unsafe { ((*info).supported_dialects, (*info).preferred_dialect) = (CLAP_NOTE_DIALECT_CLAP, CLAP_NOTE_DIALECT_CLAP) };
    true
}
unsafe extern "C" fn audio_port(_: *const clap_plugin, _: u32, _: bool, info: *mut clap_audio_port_info) -> bool {
    unsafe { (*info).channel_count = 2 };
    true
}
unsafe extern "C" fn count(_: *const clap_plugin) -> u32 {
    1
}
unsafe extern "C" fn info(_: *const clap_plugin, _: u32, info: *mut clap_param_info) -> bool {
    let info = unsafe { &mut *info };
    (info.id, info.min_value, info.max_value, info.default_value) = (3, 1.0, 24.0, 12.0);
    info.flags = CLAP_PARAM_IS_STEPPED;
    info.name[..2].copy_from_slice(&[b'U' as c_char, b'p' as c_char]);
    true
}
unsafe extern "C" fn value(plugin: *const clap_plugin, _: u32, to: *mut f64) -> bool {
    unsafe { *to = me(plugin).up };
    true
}
unsafe extern "C" fn flush(plugin: *const clap_plugin, list: *const clap_input_events, _: *const clap_output_events) {
    unsafe { read(me(plugin), list, |_, _| {}) };
}

unsafe extern "C" fn extension(plugin: *const clap_plugin, id: *const c_char) -> *const c_void {
    static NOTES: clap_plugin_note_ports = clap_plugin_note_ports { count: Some(one), get: Some(note_port) };
    static AUDIO: clap_plugin_audio_ports = clap_plugin_audio_ports { count: Some(one), get: Some(audio_port) };
    static PARAMS: clap_plugin_params = clap_plugin_params { count: Some(count), get_info: Some(info), get_value: Some(value), value_to_text: None, text_to_value: None, flush: Some(flush) };
    let id = unsafe { CStr::from_ptr(id) };
    match () {
        _ if id == CLAP_EXT_NOTE_PORTS => (&raw const NOTES).cast(),
        _ if id == CLAP_EXT_PARAMS => (&raw const PARAMS).cast(),
        _ if id == CLAP_EXT_AUDIO_PORTS && unsafe { me(plugin) }.sounds => (&raw const AUDIO).cast(),
        _ => null(),
    }
}

unsafe extern "C" fn how_many(_: *const clap_plugin_factory) -> u32 {
    2
}
unsafe extern "C" fn which(_: *const clap_plugin_factory, i: u32) -> *const clap_plugin_descriptor {
    ALL.0.get(i as usize).map_or(null(), std::ptr::from_ref)
}
unsafe extern "C" fn create(_: *const clap_plugin_factory, _: *const clap_host, id: *const c_char) -> *const clap_plugin {
    let Some(at) = ALL.0.iter().position(|d| unsafe { CStr::from_ptr(d.id) == CStr::from_ptr(id) }) else { return null() };
    let plugin = clap_plugin {
        desc: &ALL.0[at],
        plugin_data: null_mut(),
        init: Some(yes),
        destroy: Some(destroy),
        activate: Some(activate),
        deactivate: Some(nothing),
        start_processing: Some(yes),
        stop_processing: Some(nothing),
        reset: Some(nothing),
        process: Some(process),
        get_extension: Some(extension),
        on_main_thread: Some(nothing),
    };
    let t = Box::into_raw(Box::new(Tiny { plugin, up: 12.0, sounds: at == 1 }));
    unsafe {
        (*t).plugin.plugin_data = t.cast();
        &raw const (*t).plugin
    }
}

unsafe extern "C" fn init(_: *const c_char) -> bool {
    true
}
unsafe extern "C" fn deinit() {}
unsafe extern "C" fn factory(id: *const c_char) -> *const c_void {
    static FACTORY: clap_plugin_factory = clap_plugin_factory { get_plugin_count: Some(how_many), get_plugin_descriptor: Some(which), create_plugin: Some(create) };
    if unsafe { CStr::from_ptr(id) } == CLAP_PLUGIN_FACTORY_ID { (&raw const FACTORY).cast() } else { null() }
}

#[unsafe(no_mangle)]
#[allow(non_upper_case_globals)]
pub static clap_entry: clap_plugin_entry = clap_plugin_entry { clap_version: CLAP_VERSION, init: Some(init), deinit: Some(deinit), get_factory: Some(factory) };

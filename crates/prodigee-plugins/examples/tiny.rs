//! A plugin to test with: LADSPA, one channel, that multiplies and comes out
//! ten samples late.

use std::ffi::{c_char, c_int, c_ulong, c_void};

#[repr(C)]
pub struct Range(c_int, f32, f32);

#[repr(C)]
pub struct Descriptor {
    id: c_ulong,
    label: *const c_char,
    properties: c_int,
    texts: [*const c_char; 3],
    count: c_ulong,
    ports: *const c_int,
    names: *const *const c_char,
    ranges: *const Range,
    data: *const c_void,
    new: extern "C" fn(*const c_void, c_ulong) -> *mut Tiny,
    connect: extern "C" fn(&mut Tiny, c_ulong, *mut f32),
    activate: extern "C" fn(&mut Tiny),
    run: extern "C" fn(&mut Tiny, c_ulong),
    nothing: [*const c_void; 3],
    end: extern "C" fn(*mut Tiny),
}

struct Names([*const c_char; 4]);
struct All(Descriptor);
// SAFETY: texts that never change
unsafe impl Sync for Names {}
unsafe impl Sync for All {}

pub struct Tiny {
    ports: [*mut f32; 4],
    before: [f32; 10],
}

extern "C" fn new(_: *const c_void, _: c_ulong) -> *mut Tiny {
    Box::into_raw(Box::new(Tiny { ports: [std::ptr::null_mut(); 4], before: [0.0; 10] }))
}
extern "C" fn connect(t: &mut Tiny, port: c_ulong, to: *mut f32) {
    t.ports[port as usize] = to;
}
extern "C" fn activate(t: &mut Tiny) {
    t.before = [0.0; 10];
}
extern "C" fn run(t: &mut Tiny, n: c_ulong) {
    // SAFETY: the host connects all of them, with that many samples
    unsafe {
        *t.ports[3] = 10.0;
        for i in 0..n as usize {
            let x = *t.ports[0].add(i);
            *t.ports[1].add(i) = t.before[0] * *t.ports[2];
            t.before.rotate_left(1);
            t.before[9] = x;
        }
    }
}
extern "C" fn end(t: *mut Tiny) {
    // SAFETY: it was made above
    drop(unsafe { Box::from_raw(t) });
}

static NAMES: Names = Names([c"In".as_ptr(), c"Out".as_ptr(), c"Gain (x)".as_ptr(), c"latency".as_ptr()]);
static ALL: All = All(Descriptor {
    id: 77,
    label: c"tiny".as_ptr(),
    properties: 0,
    texts: [c"Tiny Gain".as_ptr(), c"prodigee".as_ptr(), c"".as_ptr()],
    count: 4,
    ports: &[8 | 1, 8 | 2, 4 | 1, 4 | 2] as *const [c_int; 4] as *const c_int,
    names: NAMES.0.as_ptr(),
    ranges: &[Range(0, 0.0, 0.0), Range(0, 0.0, 0.0), Range(1 | 2 | 0x240, 0.0, 4.0), Range(0, 0.0, 0.0)] as *const [Range; 4] as *const Range,
    data: std::ptr::null(),
    new,
    connect,
    activate,
    run,
    nothing: [std::ptr::null(); 3],
    end,
});

#[unsafe(no_mangle)]
pub extern "C" fn ladspa_descriptor(i: c_ulong) -> *const c_void {
    if i == 0 { (&raw const ALL.0).cast() } else { std::ptr::null() }
}

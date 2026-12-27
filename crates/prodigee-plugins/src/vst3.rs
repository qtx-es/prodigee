use crate::home::{at_home, every, leave, when};
use crate::lines::Lines;
use crate::{Block, Format, Found, Knob, Moved, Plugin, What, chars, library};
use prodigee_core::engine::BLOCK;
use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_void};
use std::path::{Path, PathBuf};
use std::ptr::{null_mut, without_provenance_mut};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use vst3::Steinberg::Linux::*;
use vst3::Steinberg::Vst::BusDirections_::{kInput, kOutput};
use vst3::Steinberg::Vst::ControllerNumbers_::{kAfterTouch, kCtrlModWheel, kPitchBend};
use vst3::Steinberg::Vst::Event_::EventTypes;
use vst3::Steinberg::Vst::Event_::EventTypes_::{kNoteOffEvent, kNoteOnEvent};
use vst3::Steinberg::Vst::IAttributeList_::AttrID;
use vst3::Steinberg::Vst::MediaTypes_::{kAudio, kEvent};
use vst3::Steinberg::Vst::ProcessContext_::StatesAndFlags_::{kBarPositionValid, kContTimeValid, kPlaying, kProjectTimeMusicValid, kTempoValid, kTimeSigValid};
use vst3::Steinberg::Vst::ProcessModes_::{kOffline, kRealtime};
use vst3::Steinberg::Vst::SymbolicSampleSizes_::{kSample32, kSample64};
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComWrapper, Interface};

const X11: FIDString = c"X11EmbedWindowID".as_ptr();

/// The library inside of the folder, or the file itself as they were at first.
fn binary(path: &Path) -> PathBuf {
    if path.is_file() {
        return path.into();
    }
    let folder = path.join("Contents").join(format!("{}-linux", std::env::consts::ARCH));
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let exact = folder.join(format!("{name}.so"));
    if exact.is_file() {
        return exact;
    }
    let mut all: Vec<_> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "so")).collect();
    all.sort();
    all.into_iter().next().unwrap_or(exact)
}

fn factory(path: &Path) -> Result<ComPtr<IPluginFactory>, String> {
    let path = binary(path);
    let library = library(&path)?;
    // SAFETY: that is what the format says that is there
    unsafe {
        static READY: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
        let mut ready = READY.lock().map_err(|e| e.to_string())?;
        if !ready.contains(&path) {
            let entry = library.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"ModuleEntry\0").map_err(|e| e.to_string())?;
            let name = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            if !entry(libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_NOLOAD)) {
                return Err("it does not want to start".into());
            }
            ready.push(path);
        }
        let get = library.get::<unsafe extern "system" fn() -> *mut IPluginFactory>(b"GetPluginFactory\0").map_err(|e| e.to_string())?;
        ComPtr::from_raw(get()).ok_or_else(|| "it makes no plugins".into())
    }
}

fn hex(id: &TUID) -> String {
    id.iter().map(|b| format!("{:02x}", *b as u8)).collect()
}

fn classes(factory: &ComPtr<IPluginFactory>) -> Vec<(TUID, String, String, String)> {
    // SAFETY: zeros are good for all of these
    unsafe {
        let mut info: PFactoryInfo = std::mem::zeroed();
        factory.getFactoryInfo(&mut info);
        let maker = chars(&info.vendor);
        let two = factory.cast::<IPluginFactory2>();
        (0..factory.countClasses()).filter_map(|i| {
            let mut c: PClassInfo = std::mem::zeroed();
            if factory.getClassInfo(i, &mut c) != kResultOk || chars(&c.category) != "Audio Module Class" {
                return None;
            }
            let mut more: PClassInfo2 = std::mem::zeroed();
            let known = two.as_ref().is_some_and(|f| f.getClassInfo2(i, &mut more) == kResultOk);
            let vendor = Some(chars(&more.vendor)).filter(|v| known && !v.is_empty()).unwrap_or(maker.clone());
            Some((c.cid, chars(&c.name), vendor, chars(&more.subCategories)))
        }).collect()
    }
}

pub fn ids(path: &Path) -> Result<Vec<String>, String> {
    at_home(|| Ok(classes(&factory(path)?).iter().map(|c| hex(&c.0)).collect()))
}

fn wide(text: &[u16]) -> String {
    let end = text.iter().position(|c| *c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end]).trim().to_string()
}

// what the plugin asks us for

struct Host;

impl Class for Host {
    type Interfaces = (IHostApplication,);
}

impl IHostApplicationTrait for Host {
    unsafe fn getName(&self, name: *mut String128) -> tresult {
        let to = unsafe { &mut *name };
        to.fill(0);
        for (to, c) in to.iter_mut().zip("prodigee".encode_utf16()) {
            *to = c;
        }
        kResultOk
    }

    unsafe fn createInstance(&self, cid: *mut TUID, _: *mut TUID, obj: *mut *mut c_void) -> tresult {
        let is = |id: &[u8; 16]| unsafe { *cid.cast::<[u8; 16]>() } == *id;
        let made = if is(&IMessage::IID) {
            ComWrapper::new(Message { id: RefCell::default(), list: list() }).to_com_ptr::<IMessage>().map(|m| m.into_raw().cast::<c_void>())
        } else if is(&IAttributeList::IID) {
            Some(list().into_raw().cast())
        } else {
            None
        };
        unsafe { *obj = made.unwrap_or(null_mut()) };
        if made.is_some() { kResultOk } else { kNoInterface }
    }
}

struct Message {
    id: RefCell<CString>,
    list: ComPtr<IAttributeList>,
}

impl Class for Message {
    type Interfaces = (IMessage,);
}

impl IMessageTrait for Message {
    unsafe fn getMessageID(&self) -> FIDString {
        self.id.borrow().as_ptr()
    }
    unsafe fn setMessageID(&self, id: FIDString) {
        *self.id.borrow_mut() = if id.is_null() { CString::default() } else { unsafe { CStr::from_ptr(id) }.into() };
    }
    unsafe fn getAttributes(&self) -> *mut IAttributeList {
        self.list.as_ptr()
    }
}

enum Attribute {
    Int(i64),
    Float(f64),
    Text(Vec<u16>),
    Data(Vec<u8>),
}

#[derive(Default)]
struct List(RefCell<HashMap<CString, Attribute>>);

fn list() -> ComPtr<IAttributeList> {
    ComWrapper::new(List::default()).to_com_ptr().expect("it is one")
}

impl Class for List {
    type Interfaces = (IAttributeList,);
}

impl List {
    unsafe fn put(&self, id: AttrID, x: Attribute) -> tresult {
        self.0.borrow_mut().insert(unsafe { CStr::from_ptr(id) }.into(), x);
        kResultOk
    }
    unsafe fn take(&self, id: AttrID, f: impl FnOnce(&Attribute) -> bool) -> tresult {
        if self.0.borrow().get(unsafe { CStr::from_ptr(id) }).is_some_and(f) { kResultOk } else { kResultFalse }
    }
}

impl IAttributeListTrait for List {
    unsafe fn setInt(&self, id: AttrID, value: int64) -> tresult {
        unsafe { self.put(id, Attribute::Int(value)) }
    }
    unsafe fn getInt(&self, id: AttrID, value: *mut int64) -> tresult {
        unsafe { self.take(id, |a| if let Attribute::Int(x) = a { *value = *x; true } else { false }) }
    }
    unsafe fn setFloat(&self, id: AttrID, value: f64) -> tresult {
        unsafe { self.put(id, Attribute::Float(value)) }
    }
    unsafe fn getFloat(&self, id: AttrID, value: *mut f64) -> tresult {
        unsafe { self.take(id, |a| if let Attribute::Float(x) = a { *value = *x; true } else { false }) }
    }
    unsafe fn setString(&self, id: AttrID, string: *const TChar) -> tresult {
        unsafe {
            let n = (0..).take_while(|i| *string.add(*i) != 0).count();
            self.put(id, Attribute::Text(std::slice::from_raw_parts(string, n + 1).to_vec()))
        }
    }
    unsafe fn getString(&self, id: AttrID, string: *mut TChar, bytes: uint32) -> tresult {
        unsafe {
            self.take(id, |a| {
                let Attribute::Text(x) = a else { return false };
                let n = x.len().min(bytes as usize / 2);
                if n > 0 {
                    std::ptr::copy_nonoverlapping(x.as_ptr(), string, n);
                    *string.add(n - 1) = 0;
                }
                true
            })
        }
    }
    unsafe fn setBinary(&self, id: AttrID, data: *const c_void, bytes: uint32) -> tresult {
        let data = if data.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(data.cast(), bytes as usize) }.to_vec() };
        unsafe { self.put(id, Attribute::Data(data)) }
    }
    unsafe fn getBinary(&self, id: AttrID, data: *mut *const c_void, bytes: *mut uint32) -> tresult {
        unsafe {
            self.take(id, |a| {
                let Attribute::Data(x) = a else { return false };
                (*data, *bytes) = (x.as_ptr().cast(), x.len() as u32);
                true
            })
        }
    }
}

/// A file in memory.
#[derive(Default)]
struct Stream(RefCell<(Vec<u8>, usize)>);

impl Stream {
    fn of(data: &[u8]) -> ComWrapper<Stream> {
        ComWrapper::new(Stream(RefCell::new((data.to_vec(), 0))))
    }
}

impl Class for Stream {
    type Interfaces = (IBStream,);
}

impl IBStreamTrait for Stream {
    unsafe fn read(&self, to: *mut c_void, bytes: int32, done: *mut int32) -> tresult {
        let (data, at) = &mut *self.0.borrow_mut();
        let n = data.len().saturating_sub(*at).min(bytes.max(0) as usize);
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr().add((*at).min(data.len())), to.cast(), n);
            if let Some(done) = done.as_mut() {
                *done = n as i32;
            }
        }
        *at += n;
        kResultOk
    }
    unsafe fn write(&self, from: *mut c_void, bytes: int32, done: *mut int32) -> tresult {
        let (data, at) = &mut *self.0.borrow_mut();
        let n = bytes.max(0) as usize;
        if data.len() < *at + n {
            data.resize(*at + n, 0);
        }
        unsafe {
            std::ptr::copy_nonoverlapping(from.cast(), data.as_mut_ptr().add(*at), n);
            if let Some(done) = done.as_mut() {
                *done = n as i32;
            }
        }
        *at += n;
        kResultOk
    }
    unsafe fn seek(&self, to: int64, from: int32, result: *mut int64) -> tresult {
        let (data, at) = &mut *self.0.borrow_mut();
        let base = [0, *at as i64, data.len() as i64].get(from as usize).copied().unwrap_or(0);
        *at = (base + to).clamp(0, 1 << 31) as usize;
        if let Some(r) = unsafe { result.as_mut() } {
            *r = *at as i64;
        }
        kResultOk
    }
    unsafe fn tell(&self, to: *mut int64) -> tresult {
        unsafe { *to = self.0.borrow().1 as i64 };
        kResultOk
    }
}

struct Handler {
    moved: Arc<Moved>,
    /// Id, position, and steps.
    ids: Vec<(u32, usize, i32)>,
}

impl Handler {
    fn turn(&self, id: ParamID, value: f64) {
        if let Ok(i) = self.ids.binary_search_by_key(&id, |i| i.0) {
            let (_, knob, steps) = self.ids[i];
            self.moved.turn(knob, if steps > 0 { (value * steps as f64).round() } else { value });
        }
    }
}

impl Class for Handler {
    type Interfaces = (IComponentHandler,);
}

impl IComponentHandlerTrait for Handler {
    unsafe fn beginEdit(&self, _: ParamID) -> tresult {
        kResultOk
    }
    unsafe fn performEdit(&self, id: ParamID, value: ParamValue) -> tresult {
        self.turn(id, value);
        kResultOk
    }
    unsafe fn endEdit(&self, _: ParamID) -> tresult {
        kResultOk
    }
    unsafe fn restartComponent(&self, flags: int32) -> tresult {
        // all of it, its connections, or how late it is
        if flags & (1 | 2 | 8) != 0 {
            self.moved.restart.store(true, Relaxed);
        }
        if flags & 4 != 0 {
            self.moved.again.store(true, Relaxed);
        }
        kResultOk
    }
}

/// The place of its window.
struct Frame {
    window: Cell<u32>,
    timers: RefCell<Vec<(usize, u32)>>,
    files: RefCell<Vec<(usize, u32)>>,
}

impl Class for Frame {
    type Interfaces = (IPlugFrame, IRunLoop);
}

impl IPlugFrameTrait for Frame {
    unsafe fn resizeView(&self, view: *mut IPlugView, size: *mut ViewRect) -> tresult {
        unsafe {
            let r = &*size;
            crate::window::resize(self.window.get(), ((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32));
            if let Some(view) = vst3::ComRef::from_raw(view) {
                view.onSize(size);
            }
        }
        kResultOk
    }
}

impl IRunLoopTrait for Frame {
    unsafe fn registerEventHandler(&self, handler: *mut IEventHandler, fd: FileDescriptor) -> tresult {
        let Some(h) = (unsafe { vst3::ComRef::from_raw(handler) }).map(|h| h.to_com_ptr()) else { return kInvalidArgument };
        let id = when(fd, move || unsafe { h.onFDIsSet(fd) });
        self.files.borrow_mut().push((handler as usize, id));
        kResultOk
    }
    unsafe fn unregisterEventHandler(&self, handler: *mut IEventHandler) -> tresult {
        let gone: Vec<_> = self.files.borrow_mut().extract_if(.., |f| f.0 == handler as usize).collect();
        gone.iter().for_each(|f| leave(f.1));
        kResultOk
    }
    unsafe fn registerTimer(&self, handler: *mut ITimerHandler, time: TimerInterval) -> tresult {
        let Some(h) = (unsafe { vst3::ComRef::from_raw(handler) }).map(|h| h.to_com_ptr()) else { return kInvalidArgument };
        let id = every(Duration::from_millis(time), move || unsafe { h.onTimer() });
        self.timers.borrow_mut().push((handler as usize, id));
        kResultOk
    }
    unsafe fn unregisterTimer(&self, handler: *mut ITimerHandler) -> tresult {
        let gone: Vec<_> = self.timers.borrow_mut().extract_if(.., |f| f.0 == handler as usize).collect();
        gone.iter().for_each(|f| leave(f.1));
        kResultOk
    }
}

const POINTS: usize = 16;

/// How a knob moves in a block.
struct Queue {
    id: Cell<ParamID>,
    points: Cell<([(i32, f64); POINTS], usize)>,
}

impl Class for Queue {
    type Interfaces = (IParamValueQueue,);
}

impl IParamValueQueueTrait for Queue {
    unsafe fn getParameterId(&self) -> ParamID {
        self.id.get()
    }
    unsafe fn getPointCount(&self) -> int32 {
        self.points.get().1 as i32
    }
    unsafe fn getPoint(&self, i: int32, at: *mut int32, value: *mut ParamValue) -> tresult {
        let (points, n) = self.points.get();
        let Some(p) = points[..n].get(i as usize) else { return kInvalidArgument };
        unsafe { (*at, *value) = *p };
        kResultOk
    }
    unsafe fn addPoint(&self, at: int32, value: ParamValue, i: *mut int32) -> tresult {
        let (mut points, mut n) = self.points.get();
        // when there is no room the last one is what counts
        n = (n + 1).min(POINTS);
        points[n - 1] = (at, value);
        self.points.set((points, n));
        if let Some(i) = unsafe { i.as_mut() } {
            *i = n as i32 - 1;
        }
        kResultOk
    }
}

struct Changes {
    queues: Vec<ComPtr<IParamValueQueue>>,
    /// The same ones.
    own: Vec<ComWrapper<Queue>>,
    n: Cell<usize>,
}

impl Changes {
    fn new(room: usize) -> ComWrapper<Changes> {
        let own: Vec<_> = (0..room).map(|_| ComWrapper::new(Queue { id: Cell::new(0), points: Cell::new(([(0, 0.0); POINTS], 0)) })).collect();
        ComWrapper::new(Changes { queues: own.iter().filter_map(|q| q.to_com_ptr()).collect(), own, n: Cell::new(0) })
    }

    fn queue(&self, id: ParamID) -> Option<usize> {
        let n = self.n.get();
        if let Some(i) = self.own[..n].iter().position(|q| q.id.get() == id) {
            return Some(i);
        }
        let q = self.own.get(n)?;
        q.id.set(id);
        q.points.set(([(0, 0.0); POINTS], 0));
        self.n.set(n + 1);
        Some(n)
    }

    fn put(&self, id: ParamID, at: usize, value: f64) {
        if let Some(i) = self.queue(id) {
            unsafe { self.own[i].addPoint(at as i32, value, null_mut()) };
        }
    }
}

impl Class for Changes {
    type Interfaces = (IParameterChanges,);
}

impl IParameterChangesTrait for Changes {
    unsafe fn getParameterCount(&self) -> int32 {
        self.n.get() as i32
    }
    unsafe fn getParameterData(&self, i: int32) -> *mut IParamValueQueue {
        self.queues[..self.n.get()].get(i as usize).map_or(null_mut(), |q| q.as_ptr())
    }
    unsafe fn addParameterData(&self, id: *const ParamID, i: *mut int32) -> *mut IParamValueQueue {
        let Some(at) = self.queue(unsafe { *id }) else { return null_mut() };
        if let Some(i) = unsafe { i.as_mut() } {
            *i = at as i32;
        }
        self.queues[at].as_ptr()
    }
}

/// Notes: `room` is never passed, so that it does not ask for memory.
struct Events(UnsafeCell<Vec<Event>>);

const NOTES: usize = 2048;

impl Class for Events {
    type Interfaces = (IEventList,);
}

impl Events {
    #[allow(clippy::mut_from_ref)]
    fn list(&self) -> &mut Vec<Event> {
        // SAFETY: only while it sounds, and from only one thread
        unsafe { &mut *self.0.get() }
    }
}

impl IEventListTrait for Events {
    unsafe fn getEventCount(&self) -> int32 {
        self.list().len() as i32
    }
    unsafe fn getEvent(&self, i: int32, e: *mut Event) -> tresult {
        let Some(from) = self.list().get(i as usize) else { return kInvalidArgument };
        unsafe { *e = *from };
        kResultOk
    }
    unsafe fn addEvent(&self, e: *mut Event) -> tresult {
        if self.list().len() < NOTES {
            self.list().push(unsafe { *e });
        }
        kResultOk
    }
}

enum Buffers {
    Half(Lines<f32>, Lines<f32>),
    Full(Lines<f64>, Lines<f64>),
}

struct Sound {
    buffers: Buffers,
    ins: Vec<AudioBusBuffers>,
    outs: Vec<AudioBusBuffers>,
    /// What was set while it was quiet.
    waiting: Vec<(usize, f64)>,
}

pub struct Vst3 {
    // they are left in this order: first what is part of others
    links: Option<(ComPtr<IConnectionPoint>, ComPtr<IConnectionPoint>)>,
    processor: ComPtr<IAudioProcessor>,
    controller: ComPtr<IEditController>,
    component: ComPtr<IComponent>,
    /// The controller is another object, and has to be ended too.
    apart: bool,
    _host: ComWrapper<Host>,
    _handler: ComWrapper<Handler>,
    frame: ComWrapper<Frame>,
    found: Found,
    moved: Arc<Moved>,
    /// What the song moved, which its window has to be told.
    follow: Arc<Moved>,
    knobs: Vec<(ParamID, i32)>,
    /// The parameters that do as the wheels: bend, modulation and pressure.
    wheels: [Option<ParamID>; 3],
    sound: UnsafeCell<Sound>,
    changes: [ComWrapper<Changes>; 2],
    events: [ComWrapper<Events>; 2],
    mode: Cell<int32>,
    view: RefCell<Option<ComPtr<IPlugView>>>,
}

pub fn make(path: &Path, id: &str) -> Result<Box<dyn Plugin>, String> {
    let factory = factory(path)?;
    let (cid, name, vendor, kinds) = classes(&factory).into_iter().find(|c| hex(&c.0) == id).ok_or("it is not in its file any more")?;
    let host = ComWrapper::new(Host);
    let me = host.to_com_ptr::<IHostApplication>().ok_or("no host")?;
    let me: *mut FUnknown = me.as_ptr().cast();
    // SAFETY: at home and in the order of the format
    unsafe {
        if let Some(f) = factory.cast::<IPluginFactory3>() {
            f.setHostContext(me);
        }
        fn new<I: Interface>(factory: &ComPtr<IPluginFactory>, cid: &TUID) -> Option<ComPtr<I>> {
            let mut obj: *mut I = null_mut();
            // SAFETY: it gives what it is asked for, or nothing
            unsafe {
                let good = factory.createInstance(cid.as_ptr(), I::IID.as_ptr().cast(), (&raw mut obj).cast()) == kResultOk;
                ComPtr::from_raw(if good { obj } else { null_mut() })
            }
        }
        let component = new::<IComponent>(&factory, &cid).ok_or("it could not be made")?;
        if component.initialize(me) != kResultOk {
            return Err("it could not be started".into());
        }
        let processor = component.cast::<IAudioProcessor>().ok_or("it makes no sound")?;
        let (controller, apart) = match component.cast::<IEditController>() {
            Some(c) => (c, false),
            None => {
                let mut other: TUID = [0; 16];
                if component.getControllerClassId(&mut other) != kResultOk {
                    return Err("it has no knobs".into());
                }
                let c = new::<IEditController>(&factory, &other).ok_or("its knobs could not be made")?;
                c.initialize(me);
                (c, true)
            }
        };
        let links = component.cast::<IConnectionPoint>().zip(controller.cast::<IConnectionPoint>()).filter(|_| apart);
        if let Some((a, b)) = &links {
            a.connect(b.as_ptr());
            b.connect(a.as_ptr());
        }

        let count = |dir: BusDirections| component.getBusCount(kAudio as _, dir as _).max(0) as usize;
        let mut stereo = [vec![SpeakerArr::kStereo; count(kInput)], vec![SpeakerArr::kStereo; count(kOutput)]];
        let [a, b] = &mut stereo;
        // if it does not want them like that, it says how it has them
        processor.setBusArrangements(a.as_mut_ptr(), a.len() as i32, b.as_mut_ptr(), b.len() as i32);
        let channels = |dir: BusDirections| -> Vec<usize> {
            (0..count(dir) as i32).map(|i| {
                let mut info: BusInfo = std::mem::zeroed();
                component.getBusInfo(kAudio as _, dir as _, i, &mut info);
                info.channelCount.clamp(0, 64) as usize
            }).collect()
        };
        let (inputs, outputs) = (channels(kInput), channels(kOutput));
        let played = component.getBusCount(kEvent as _, kInput as _) > 0;
        let gives = played && component.getBusCount(kEvent as _, kOutput as _) > 0;

        // its knobs have to know how the sound starts
        if apart {
            let state = Stream::default();
            let state = ComWrapper::new(state);
            if let Some(s) = state.as_com_ref::<IBStream>()
                && component.getState(s.as_ptr()) == kResultOk
            {
                state.0.borrow_mut().1 = 0;
                controller.setComponentState(s.as_ptr());
            }
        }

        let groups: HashMap<i32, String> = controller.cast::<IUnitInfo>().map(|u| {
            (0..u.getUnitCount()).filter_map(|i| {
                let mut info: UnitInfo = std::mem::zeroed();
                (u.getUnitInfo(i, &mut info) == kResultOk && info.id != 0).then(|| (info.id, wide(&info.name)))
            }).collect()
        }).unwrap_or_default();
        let (mut ids, mut knobs) = (Vec::new(), Vec::new());
        for i in 0..controller.getParameterCount() {
            let mut info: ParameterInfo = std::mem::zeroed();
            if controller.getParameterInfo(i, &mut info) != kResultOk || info.flags & (2 | 16) != 0 {
                continue;
            }
            let name = wide(&info.title);
            // some have two thousand of these, for the wheels
            if name.starts_with("MIDI CC ") {
                continue;
            }
            let steps = info.stepCount.max(0);
            let top = if steps > 0 { steps as f64 } else { 1.0 };
            let units = wide(&info.units);
            let mut k = Knob { key: format!("p{}", info.id), name, group: groups.get(&info.unitId).cloned().unwrap_or_default(), max: top, default: controller.getParamNormalized(info.id) * top, whole: steps > 0, ..Default::default() };
            k.write(|value| {
                let mut to: String128 = [0; 128];
                (controller.getParamStringByValue(info.id, value / top, &mut to) == kResultOk).then(|| {
                    let text = wide(&to);
                    if units.is_empty() || text.ends_with(&units) { text } else { format!("{text} {units}") }
                })
            });
            ids.push((info.id, steps));
            knobs.push(k);
        }
        let moved = Moved::new(ids.len());
        let mut sorted: Vec<_> = ids.iter().enumerate().map(|(i, p)| (p.0, i, p.1)).collect();
        sorted.sort_unstable();
        let handler = ComWrapper::new(Handler { moved: moved.clone(), ids: sorted });
        if let Some(h) = handler.as_com_ref::<IComponentHandler>() {
            controller.setComponentHandler(h.as_ptr());
        }
        let mapping = controller.cast::<IMidiMapping>();
        let wheels = [kPitchBend, kCtrlModWheel, kAfterTouch].map(|c| {
            let mut id = 0;
            mapping.as_ref().filter(|m| m.getMidiControllerAssignment(0, 0, c as _, &mut id) == kResultOk).map(|_| id)
        });
        // that it has a window is only known by asking for it
        let window = ComPtr::from_raw(controller.createView(c"editor".as_ptr())).is_some_and(|v| v.isPlatformTypeSupported(X11) == kResultOk);
        let full = processor.canProcessSampleSize(kSample64 as _) == kResultOk;
        let row = |n: usize| (0..n).map(|_| std::mem::zeroed()).collect::<Vec<AudioBusBuffers>>();
        let sound = Sound {
            buffers: if full { Buffers::Full(Lines::new(&inputs), Lines::new(&outputs)) } else { Buffers::Half(Lines::new(&inputs), Lines::new(&outputs)) },
            ins: row(inputs.len()),
            outs: row(outputs.len()),
            waiting: Vec::new(),
        };
        let found = Found { format: Format::Vst3, path: path.into(), id: id.into(), name, vendor, notes: played && (inputs.is_empty() || kinds.contains("Instrument")), sends: gives && !outputs.is_empty(), player: gives && outputs.is_empty(), inputs, outputs, knobs, window };
        let room = ids.len() + 8;
        Ok(Box::new(Vst3 {
            component,
            processor,
            controller,
            apart,
            links,
            _host: host,
            _handler: handler,
            frame: ComWrapper::new(Frame { window: Cell::new(0), timers: RefCell::default(), files: RefCell::default() }),
            found,
            moved,
            follow: Moved::new(ids.len()),
            knobs: ids,
            wheels,
            sound: UnsafeCell::new(sound),
            changes: [Changes::new(room), Changes::new(room)],
            events: [0, 1].map(|_| ComWrapper::new(Events(UnsafeCell::new(Vec::with_capacity(NOTES))))),
            mode: Cell::new(0),
            view: RefCell::default(),
        }))
    }
}

impl Vst3 {
    fn normal(&self, knob: usize, value: f64) -> f64 {
        let steps = self.knobs[knob].1;
        if steps > 0 { value / steps as f64 } else { value }
    }

    /// Tells its knobs what the song moved. At home.
    fn catch_up(&self) {
        self.follow.each(0, |knob, value| unsafe {
            self.controller.setParamNormalized(self.knobs[knob].0, self.normal(knob, value));
        });
    }
}

impl Plugin for Vst3 {
    fn found(&self) -> &Found {
        &self.found
    }

    fn moved(&self) -> &Arc<Moved> {
        &self.moved
    }

    fn start(&self, sr: f64, live: bool) -> Result<(), String> {
        // SAFETY: at home, and nobody makes it sound
        unsafe {
            let full = matches!((*self.sound.get()).buffers, Buffers::Full(..));
            self.mode.set(if live { kRealtime } else { kOffline } as _);
            let mut setup = ProcessSetup { processMode: self.mode.get(), symbolicSampleSize: if full { kSample64 } else { kSample32 } as _, maxSamplesPerBlock: BLOCK as i32, sampleRate: sr };
            if self.processor.setupProcessing(&mut setup) != kResultOk {
                return Err("it cannot sound like this".into());
            }
            for (media, dir) in [(kAudio, kInput), (kAudio, kOutput), (kEvent, kInput), (kEvent, kOutput)] {
                for i in 0..self.component.getBusCount(media as _, dir as _) {
                    self.component.activateBus(media as _, dir as _, i, 1);
                }
            }
            if self.component.setActive(1) != kResultOk {
                return Err("it does not start to sound".into());
            }
            // many do not have it, and it is not a problem
            self.processor.setProcessing(1);
        }
        Ok(())
    }

    fn stop(&self) {
        unsafe {
            self.processor.setProcessing(0);
            self.component.setActive(0);
        }
    }

    fn sound(&self, block: &mut Block) -> bool {
        // SAFETY: only the one that has the gate comes here
        let s = unsafe { &mut *self.sound.get() };
        self.changes.iter().for_each(|c| c.n.set(0));
        self.events.iter().for_each(|e| e.list().clear());
        for (knob, value) in s.waiting.drain(..).chain(block.changes.iter().copied()) {
            self.changes[0].put(self.knobs[knob].0, 0, self.normal(knob, value));
            self.follow.turn(knob, value);
        }
        for &(at, what) in block.events {
            let event = |kind: EventTypes, field| Event { busIndex: 0, sampleOffset: at as i32, ppqPosition: block.now.beat, flags: 1, r#type: kind as _, __field0: field };
            let e = match what {
                What::On(pitch, vel) => event(kNoteOnEvent, Event__type0 { noteOn: NoteOnEvent { channel: 0, pitch: pitch as i16, tuning: 0.0, velocity: vel as f32, length: 0, noteId: -1 } }),
                What::Off(pitch) => event(kNoteOffEvent, Event__type0 { noteOff: NoteOffEvent { channel: 0, pitch: pitch as i16, velocity: 0.0, noteId: -1, tuning: 0.0 } }),
                What::Bend(x) | What::Wheel(x) | What::Pressure(x) => {
                    let (i, x) = match what {
                        What::Bend(_) => (0, x * 0.5 + 0.5),
                        What::Wheel(_) => (1, x),
                        _ => (2, x),
                    };
                    if let Some(id) = self.wheels[i] {
                        self.changes[0].put(id, at, x);
                    }
                    continue;
                }
            };
            if self.events[0].list().len() < NOTES {
                self.events[0].list().push(e);
            }
        }
        let now = &block.now;
        // SAFETY: zeros are good for what is not said
        let mut context: ProcessContext = unsafe { std::mem::zeroed() };
        context.state = (kTempoValid | kProjectTimeMusicValid | kTimeSigValid | kBarPositionValid | kContTimeValid | if now.playing { kPlaying } else { 0 }) as _;
        context.sampleRate = now.sr;
        context.projectTimeSamples = (now.beat * 60.0 / now.bpm * now.sr) as i64;
        context.continousTimeSamples = now.steady;
        (context.projectTimeMusic, context.barPositionMusic, context.tempo) = (now.beat, now.bar, now.bpm);
        (context.timeSigNumerator, context.timeSigDenominator) = (now.meter.0 as i32, now.meter.1 as i32);
        macro_rules! point {
            ($lines:expr, $row:expr, $which:ident) => {
                for (i, b) in $row.iter_mut().enumerate() {
                    b.numChannels = $lines.buses[i].1 as i32;
                    b.silenceFlags = 0;
                    b.__field0 = AudioBusBuffers__type0 { $which: $lines.bus(i) };
                }
            };
        }
        match &mut s.buffers {
            Buffers::Half(a, b) => {
                a.fill(block.inputs);
                b.clear();
                point!(a, s.ins, channelBuffers32);
                point!(b, s.outs, channelBuffers32);
            }
            Buffers::Full(a, b) => {
                a.fill(block.inputs);
                b.clear();
                point!(a, s.ins, channelBuffers64);
                point!(b, s.outs, channelBuffers64);
            }
        }
        let changes = |i: usize| self.changes[i].as_com_ref::<IParameterChanges>().map_or(null_mut(), |c| c.as_ptr());
        let events = |i: usize| self.events[i].as_com_ref::<IEventList>().map_or(null_mut(), |c| c.as_ptr());
        let mut data = ProcessData {
            processMode: self.mode.get(),
            symbolicSampleSize: if matches!(s.buffers, Buffers::Full(..)) { kSample64 } else { kSample32 } as _,
            numSamples: BLOCK as i32,
            numInputs: s.ins.len() as i32,
            numOutputs: s.outs.len() as i32,
            inputs: s.ins.as_mut_ptr(),
            outputs: s.outs.as_mut_ptr(),
            inputParameterChanges: changes(0),
            outputParameterChanges: changes(1),
            inputEvents: events(0),
            outputEvents: events(1),
            processContext: &mut context,
        };
        // SAFETY: all that it points to is alive until it ends
        unsafe { self.processor.process(&mut data) };
        for e in self.events[1].list().iter() {
            let at = e.sampleOffset as i64;
            // SAFETY: each kind has its own
            let kind = e.r#type as EventTypes;
            match () {
                _ if kind == kNoteOnEvent => {
                    let n = unsafe { e.__field0.noteOn };
                    crate::give(block.given, at, n.pitch as i64, n.velocity as f64);
                }
                _ if kind == kNoteOffEvent => crate::give(block.given, at, unsafe { e.__field0.noteOff }.pitch as i64, 0.0),
                _ => {}
            }
        }
        match &s.buffers {
            Buffers::Half(_, b) => b.give(block.outs),
            Buffers::Full(_, b) => b.give(block.outs),
        }
        true
    }

    fn value(&self, knob: usize) -> f64 {
        self.catch_up();
        let (id, steps) = self.knobs[knob];
        let x = unsafe { self.controller.getParamNormalized(id) };
        if steps > 0 { (x * steps as f64).round() } else { x }
    }

    fn set(&self, knob: usize, value: f64) {
        unsafe {
            self.controller.setParamNormalized(self.knobs[knob].0, self.normal(knob, value));
            (*self.sound.get()).waiting.push((knob, value));
        }
    }

    fn latency(&self) -> usize {
        unsafe { self.processor.getLatencySamples() as usize }
    }

    /// The state of the sound with its length, and that of its knobs.
    fn save(&self) -> Vec<u8> {
        self.catch_up();
        let (a, b) = (Stream::of(&[]), Stream::of(&[]));
        unsafe {
            if let (Some(a), Some(b)) = (a.as_com_ref::<IBStream>(), b.as_com_ref::<IBStream>()) {
                self.component.getState(a.as_ptr());
                if self.apart {
                    self.controller.getState(b.as_ptr());
                }
            }
        }
        let (a, b) = (a.0.take().0, b.0.take().0);
        if a.is_empty() && b.is_empty() {
            return Vec::new();
        }
        [&(a.len() as u32).to_le_bytes()[..], &a, &b].concat()
    }

    fn load(&self, state: &[u8]) -> bool {
        let Some((n, rest)) = state.split_first_chunk::<4>() else { return false };
        let Some((a, b)) = rest.split_at_checked(u32::from_le_bytes(*n) as usize) else { return false };
        self.follow.each(0, |_, _| {});
        let streams = [Stream::of(a), Stream::of(a), Stream::of(b)];
        let p = |i: usize| streams[i].as_com_ref::<IBStream>().map_or(null_mut(), |s| s.as_ptr());
        unsafe {
            (*self.sound.get()).waiting.clear();
            let good = self.component.setState(p(0)) == kResultOk;
            self.controller.setComponentState(p(1));
            if self.apart && !b.is_empty() {
                self.controller.setState(p(2));
            }
            good
        }
    }

    fn show(&self, parent: &mut dyn FnMut((u32, u32)) -> Result<u32, String>) -> Result<(), String> {
        self.catch_up();
        // SAFETY: in the order that the format says, at home
        unsafe {
            let view = ComPtr::from_raw(self.controller.createView(c"editor".as_ptr())).ok_or("it has no window")?;
            if view.isPlatformTypeSupported(X11) != kResultOk {
                return Err("its window is not of X11".into());
            }
            if let Some(f) = self.frame.as_com_ref::<IPlugFrame>() {
                view.setFrame(f.as_ptr());
            }
            let mut r = ViewRect { left: 0, top: 0, right: 640, bottom: 480 };
            view.getSize(&mut r);
            let id = parent(((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32))?;
            self.frame.window.set(id);
            if view.attached(without_provenance_mut(id as usize), X11) != kResultOk {
                view.setFrame(null_mut());
                return Err("its window does not go into ours".into());
            }
            *self.view.borrow_mut() = Some(view);
        }
        Ok(())
    }

    fn hide(&self) {
        let Some(view) = self.view.take() else { return };
        unsafe {
            view.removed();
            view.setFrame(null_mut());
        }
        drop(view);
        self.frame.window.set(0);
        // some forget them
        let left: Vec<_> = self.frame.timers.take().into_iter().chain(self.frame.files.take()).collect();
        left.iter().for_each(|t| leave(t.1));
    }

    fn idle(&self) -> bool {
        self.catch_up();
        true
    }

    fn sized(&self, w: u32, h: u32) {
        let view = self.view.borrow().clone();
        if let Some(view) = view {
            unsafe {
                if view.canResize() == kResultOk {
                    let mut r = ViewRect { left: 0, top: 0, right: w as i32, bottom: h as i32 };
                    view.checkSizeConstraint(&mut r);
                    view.onSize(&mut r);
                }
            }
        }
    }
}

impl Drop for Vst3 {
    fn drop(&mut self) {
        self.hide();
        // SAFETY: the contrary order of how it was made
        unsafe {
            if let Some((a, b)) = &self.links {
                a.disconnect(b.as_ptr());
                b.disconnect(a.as_ptr());
            }
            self.controller.setComponentHandler(null_mut());
            if self.apart {
                self.controller.terminate();
            }
            self.component.terminate();
        }
    }
}


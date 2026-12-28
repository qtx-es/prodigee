//! The plugins that are running: one for each module that the person hears, and
//! others for writing files.

use crate::home::{at_home, every, leave, send_home};
use crate::apart::make_apart;
use crate::{Block, Format, Found, Moment, Moved, Plugin, What, window};
use base64::prelude::{BASE64_STANDARD, Engine as _};
use prodigee_core::catalog::{self, Maker, Param, PLUGIN_OUTS};
use prodigee_core::engine::{BLOCK, Context, Inputs, NoteEvent, Processor, Signal};
use prodigee_core::ops::Op;
use prodigee_core::project::{Module, Project};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// SAFETY: the rules of who calls what are those of `Plugin`; the gate keeps
/// apart what cannot go together.
struct Both(Box<dyn Plugin>);
unsafe impl Send for Both {}
unsafe impl Sync for Both {}

pub struct Instance {
    plugin: Both,
    /// For whoever makes it sound, or needs it to be quiet.
    gate: Mutex<Side>,
    moved: Arc<Moved>,
    latency: AtomicUsize,
    /// As it came, to go back to it.
    initial: Vec<u8>,
    /// Of each knob of the module, which one it is here.
    knobs: Vec<Option<usize>>,
}

struct Side {
    sr: f64,
    running: bool,
    last: Vec<f64>,
    /// Blocks that each knob does not listen to the song: its window moved it,
    /// and what comes is how it was before.
    deaf: Vec<u32>,
    changes: Vec<(usize, f64)>,
    events: Vec<(usize, What)>,
    wheels: [f64; 3],
    steady: i64,
    given: Vec<NoteEvent>,
}

fn open_gate(gate: &Mutex<Side>) -> MutexGuard<'_, Side> {
    gate.lock().unwrap_or_else(|e| e.into_inner())
}

impl Instance {
    fn new(found: &Found, params: &'static [Param]) -> Result<Arc<Instance>, String> {
        let plugin = make_apart(found)?;
        // it may be newer than when it was looked at
        let now = plugin.found();
        let knobs: Vec<_> = params.iter().map(|p| now.knobs.iter().position(|k| k.key == p.key)).collect();
        Ok(Self::with(plugin, knobs))
    }

    /// In a process of its own, where the rest is done by the other.
    pub(crate) fn alone(plugin: Box<dyn Plugin>) -> Arc<Instance> {
        Self::with(plugin, Vec::new())
    }

    pub(crate) fn plugin(&self) -> &dyn Plugin {
        &*self.plugin.0
    }

    fn with(plugin: Box<dyn Plugin>, knobs: Vec<Option<usize>>) -> Arc<Instance> {
        let count = knobs.len();
        let side = Side {
            sr: 0.0,
            running: false,
            last: vec![0.0; count],
            deaf: vec![0; count],
            changes: Vec::with_capacity(2 * count),
            events: Vec::with_capacity(2048),
            wheels: [0.0; 3],
            steady: 0,
            given: Vec::with_capacity(crate::GIVEN),
        };
        Arc::new(Instance { initial: plugin.save(), moved: plugin.moved().clone(), latency: AtomicUsize::new(0), gate: Mutex::new(side), plugin: Both(plugin), knobs })
    }

    /// At home. From here on it can sound.
    fn start(&self, sr: f64, live: bool) -> Result<(), String> {
        let mut side = open_gate(&self.gate);
        if side.running {
            self.plugin.0.stop();
            side.running = false;
        }
        self.plugin.0.start(sr, live)?;
        (side.sr, side.running) = (sr, true);
        self.latency.store(self.plugin.0.latency(), Relaxed);
        self.look(&mut side);
        Ok(())
    }

    fn look(&self, side: &mut Side) {
        let all = self.plugin.0.values();
        for (last, knob) in side.last.iter_mut().zip(&self.knobs) {
            *last = knob.map_or(0.0, |k| all.as_ref().map_or_else(|| self.plugin.0.value(k), |a| a.get(k).copied().unwrap_or(0.0)));
        }
        side.deaf.fill(0);
    }

    fn load(&self, state: &str) {
        let state = if state.is_empty() { Ok(self.initial.clone()) } else { BASE64_STANDARD.decode(state) };
        // while it reads it, it is quiet
        let mut side = open_gate(&self.gate);
        if let Ok(state) = state
            && !state.is_empty()
        {
            self.plugin.0.load(&state);
        }
        self.look(&mut side);
    }

    /// Its values go to those of the module.
    fn set(&self, module: &Module) {
        let mut side = open_gate(&self.gate);
        for ((p, knob), last) in module.spec().params.iter().zip(&self.knobs).zip(&mut side.last) {
            let value = module.get(p) as f64;
            if let Some(k) = knob
                && differs(p, value, *last)
            {
                self.plugin.0.set(*k, value);
                *last = value;
            }
        }
    }

    fn save(&self) -> String {
        BASE64_STANDARD.encode(self.plugin.0.save())
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // whoever leaves it last takes it home
        debug_assert!(crate::home::here());
        if open_gate(&self.gate).running {
            self.plugin.0.stop();
        }
    }
}

/// What is kept in the song has fewer digits.
fn differs(p: &Param, a: f64, b: f64) -> bool {
    (a - b).abs() > 1e-6 * (p.max - p.min).abs() as f64
}

struct Live {
    kind: &'static str,
    /// It was looked at again if this is another.
    card: &'static Card,
    /// The state that the song has of it.
    known: Arc<str>,
    instance: Arc<Instance>,
}

static LIVE: Mutex<Option<HashMap<String, Live>>> = Mutex::new(None);
static PROBLEMS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn live<T>(f: impl FnOnce(&mut HashMap<String, Live>) -> T) -> T {
    f(LIVE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

fn get(id: &str) -> Option<Arc<Instance>> {
    live(|all| all.get(id).map(|l| l.instance.clone()))
}

pub struct Card {
    pub found: Found,
    pub params: &'static [Param],
    pub kind: &'static str,
}

impl Card {
    /// One that has what the module says, and still has to start.
    fn fresh(&self, module: &Module, state: &str, sr: f64, live: bool) -> Result<Arc<Instance>, String> {
        let instance = Instance::new(&self.found, self.params)?;
        if self.found.format == Format::Vst2 {
            // many break if a knob is moved while they are off
            instance.start(sr, live)?;
        }
        if !state.is_empty() {
            instance.load(state);
        }
        instance.set(module);
        Ok(instance)
    }

    fn instance(&'static self, module: &Module, sr: f64, is_live: bool) -> Result<Arc<Instance>, String> {
        let state: Arc<str> = module.plugin.as_ref().map_or_else(|| "".into(), |p| p.state.clone());
        if !is_live {
            // always a new one: many keep the end of what they played before
            let instance = self.fresh(module, &state, sr, false)?;
            instance.start(sr, false)?;
            return Ok(instance);
        }
        let old = live(|all| all.get(&module.id).filter(|l| std::ptr::eq(l.card, self)).map(|l| (l.instance.clone(), l.known == state)));
        let instance = match old {
            Some((instance, same)) => {
                if !same {
                    instance.load(&state);
                    instance.moved.again.store(false, Relaxed);
                }
                instance
            }
            None => {
                let instance = self.fresh(module, &state, sr, true)?;
                instance.start(sr, true)?;
                instance
            }
        };
        let gone = live(|all| all.insert(module.id.clone(), Live { kind: self.kind, card: self, known: state, instance: instance.clone() }));
        if gone.is_some_and(|g| g.kind != self.kind) {
            close(&module.id);
        }
        let (now, running) = {
            let side = open_gate(&instance.gate);
            (side.sr, side.running)
        };
        if now != sr || !running {
            instance.start(sr, true)?;
        }
        Ok(instance)
    }
}

impl Maker for Card {
    fn build(&self, module: &Module, sr: f64, live: bool) -> Box<dyn Processor> {
        // SAFETY: those that are registered are never thrown away
        let card: &'static Card = unsafe { &*std::ptr::from_ref(self) };
        let effect = !card.found.inputs.is_empty();
        if live && failed(&module.id, card.kind) {
            // not in each change of the song: only when it is asked to
            return Box::new(Nothing(effect));
        }
        match at_home(|| card.instance(module, sr, live)) {
            Ok(instance) => Box::new(Handle { instance: Some(instance), params: card.params, effect, sidechain: card.found.inputs.len() > 1, on: card.params.iter().position(|p| p.key == "on").filter(|_| card.found.player), was: false, playing: false, down: [false; 128], missed: false }),
            Err(e) => {
                problem(format!("{} does not start: {e}", card.found.name));
                if !live {
                    LOST.fetch_add(1, Relaxed);
                } else if let Ok(mut all) = FAILED.lock() {
                    all.push((module.id.clone(), card.kind));
                }
                Box::new(Nothing(effect))
            }
        }
    }

    fn has(&self, module: &Module) -> bool {
        let Some(plugin) = &module.plugin else { return false };
        live(|all| all.get(&module.id).is_some_and(|l| l.kind == self.kind && l.known == plugin.state))
    }

    fn card(&self) -> prodigee_core::project::Plugin {
        let f = &self.found;
        prodigee_core::project::Plugin { name: f.name.clone(), vendor: f.vendor.clone(), notes: f.notes, inputs: f.inputs.len().min(2) as u8, outputs: if f.player { 0 } else { f.outputs.len().min(PLUGIN_OUTS as usize) as u8 }, player: f.player, state: "".into() }
    }
}

/// In the place of one that does not start.
struct Nothing(bool);

impl Processor for Nothing {
    fn gone(&self) -> bool {
        true
    }
    fn process(&mut self, _: &Context, _: &[f64], inputs: &Inputs, outs: &mut [Signal]) {
        through(self.0, inputs, outs);
    }
    fn play(&mut self, cx: &Context, _: &[f64], out: &mut Vec<NoteEvent>) {
        catalog::pass(cx, out);
    }
}

fn through(effect: bool, inputs: &Inputs, outs: &mut [Signal]) {
    for (i, out) in outs.iter_mut().enumerate() {
        (out.l, out.r) = if effect && i == 0 {
            let (l, r) = inputs.audio(0);
            (*l, *r)
        } else {
            ([0.0; BLOCK], [0.0; BLOCK])
        };
    }
}

/// What the engine has of a plugin. There can be two of the same: that of the
/// plan that is leaving, and that of the one that comes.
struct Handle {
    instance: Option<Arc<Instance>>,
    params: &'static [Param],
    effect: bool,
    sidechain: bool,
    /// Of one that goes before an instrument: its switch, how it was, and the
    /// keys that it has down.
    on: Option<usize>,
    was: bool,
    playing: bool,
    down: [bool; 128],
    /// Some of what it was sent did not arrive: it could be the end of a note.
    missed: bool,
}

impl Drop for Handle {
    fn drop(&mut self) {
        if let Some(instance) = self.instance.take() {
            send_home(move || drop(instance));
        }
    }
}

const DEAF: u32 = 200;

impl Handle {
    /// `false` if it cannot now. `out` gets its notes.
    fn block(&mut self, cx: &Context, p: &[f64], inputs: Option<&Inputs>, outs: &mut [Signal], out: Option<&mut Vec<NoteEvent>>) -> bool {
        let Some(instance) = &self.instance else { return false };
        // it is reading something: a moment of silence, never waiting
        let Some(mut side) = instance.gate.try_lock().ok().filter(|s| s.running) else {
            self.missed |= !cx.notes.is_empty();
            return false;
        };
        let side = &mut *side;
        side.changes.clear();
        // in these two its window and its sound are different things, and the
        // window only tells us
        let tell = matches!(instance.plugin.0.found().format, Format::Vst3 | Format::Lv2);
        instance.moved.each(1, |knob, value| {
            if let Some(i) = instance.knobs.iter().position(|k| *k == Some(knob)) {
                (side.last[i], side.deaf[i]) = (value, DEAF);
                if tell {
                    side.changes.push((knob, value));
                }
            }
        });
        for (i, (&value, param)) in p.iter().zip(self.params).enumerate() {
            let Some(knob) = instance.knobs[i] else { continue };
            let new = differs(param, value, side.last[i]);
            if side.deaf[i] > 0 {
                side.deaf[i] = if new { side.deaf[i] - 1 } else { 0 };
            } else if new {
                side.last[i] = value;
                side.changes.push((knob, value));
            }
        }
        side.events.clear();
        if std::mem::take(&mut self.missed) {
            side.events.extend((0..128).map(|p| (0, What::Off(p))));
        }
        let wheels = [(cx.bend / 2.0).clamp(-1.0, 1.0), cx.wheel, cx.pressure];
        for (i, (now, old)) in wheels.into_iter().zip(&mut side.wheels).enumerate() {
            if now != *old {
                *old = now;
                side.events.push((0, [What::Bend, What::Wheel, What::Pressure][i](now)));
            }
        }
        side.events.extend(cx.notes.iter().take(1024).map(|n| (n.at, if n.vel > 0.0 { What::On(n.pitch, n.vel) } else { What::Off(n.pitch) })));
        let meter = cx.bars.meter(cx.from);
        let now = Moment {
            sr: cx.sr,
            playing: cx.playing,
            bpm: 15.0 / cx.step_seconds,
            beat: cx.from / 4.0,
            bar: cx.bars.around(cx.from).0 / 4.0,
            number: cx.bars.place(cx.from).0 as i32 - 1,
            meter: (meter.beats as u16, meter.unit as u16),
            steady: side.steady,
        };
        side.steady += BLOCK as i64;
        static QUIET: [f64; BLOCK] = [0.0; BLOCK];
        let count = self.effect as usize + self.sidechain as usize;
        let pairs = [0, 1].map(|i| inputs.filter(|_| i < count).map_or((&QUIET, &QUIET), |all| all.audio(i)));
        let pairs = &pairs[..count];
        side.given.clear();
        if !instance.plugin.0.sound(&mut Block { inputs: pairs, outs, events: &side.events, changes: &side.changes, now, given: &mut side.given }) {
            // what it was told did not arrive: all of it again
            side.last.fill(f64::INFINITY);
            return false;
        }
        if let Some(out) = out {
            // in order, and first those that end
            side.given.sort_unstable_by(|a, b| a.at.cmp(&b.at).then((a.vel > 0.0).cmp(&(b.vel > 0.0))));
            let room = out.capacity() - out.len();
            out.extend(side.given.iter().take(room));
        }
        true
    }
}

impl Processor for Handle {
    fn gone(&self) -> bool {
        self.instance.as_ref().is_none_or(|i| i.plugin.0.broken())
    }
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, outs: &mut [Signal]) {
        if !self.block(cx, p, Some(inputs), outs, None) {
            through(self.effect, inputs, outs);
        }
    }

    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let on = self.on.is_none_or(|i| p[i] > 0.5) && !self.gone();
        if on != self.was {
            // nobody else would end what it left
            self.was = on;
            for (pitch, down) in self.down.iter_mut().enumerate() {
                if std::mem::take(down) {
                    out.push(NoteEvent { at: 0, pitch: pitch as u8, vel: 0.0, ..Default::default() });
                }
            }
        }
        if on {
            self.block(cx, p, None, &mut [], Some(out));
        } else {
            catalog::pass(cx, out);
        }
        for n in out.iter() {
            self.down[n.pitch as usize & 127] = n.vel > 0.0;
        }
        // some hold notes until they get another: not when the song stops
        if std::mem::replace(&mut self.playing, cx.playing) && !cx.playing {
            for (pitch, down) in self.down.iter_mut().enumerate() {
                if out.len() < out.capacity() && std::mem::take(down) {
                    out.push(NoteEvent { at: BLOCK - 1, pitch: pitch as u8, vel: 0.0, ..Default::default() });
                }
            }
        }
    }

    fn latency(&self) -> usize {
        self.instance.as_ref().map_or(0, |i| i.latency.load(Relaxed))
    }
}

/// Something that a plugin did by itself.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Its window moved these knobs.
    Knobs(String, Vec<(&'static str, f32)>),
    /// It takes longer or shorter than before.
    Late,
}

/// To be called often. What was moved in the windows, with the knobs of the module.
pub fn news(project: &Project) -> Vec<News> {
    let all: Vec<_> = live(|all| all.iter().map(|(id, l)| (id.clone(), l.instance.clone())).collect());
    let mut out = Vec::new();
    for (id, instance) in all {
        let Some(module) = project.module(&id) else { continue };
        let params = module.spec().params;
        let mut values = Vec::new();
        let mut add = |knob: usize, value: f64| {
            if let Some(p) = instance.knobs.iter().position(|k| *k == Some(knob)).and_then(|i| params.get(i)) {
                values.push((p.key, p.clean(value as f32)));
            }
        };
        instance.plugin.0.pump();
        instance.moved.each(0, &mut add);
        if instance.moved.again.swap(false, Relaxed) {
            let own = at_home(|| {
                let mut side = open_gate(&instance.gate);
                let told = side.last.clone();
                instance.look(&mut side);
                // what is as it was told is on its way to where the song is
                let own: Vec<_> = params.iter().zip(told).zip(&side.last).map(|((p, a), b)| a.is_finite() && differs(p, a, *b)).collect();
                let Side { deaf, last, .. } = &mut *side;
                own.iter().zip(deaf).filter(|o| *o.0).for_each(|o| *o.1 = DEAF);
                params.iter().zip(last).zip(own).filter(|o| o.1).map(|((p, v), _)| (p, *v)).collect::<Vec<_>>()
            });
            values.clear();
            values.extend(own.into_iter().filter(|(p, v)| differs(p, module.get(p) as f64, *v)).map(|(p, v)| (p.key, p.clean(v as f32))));
        }
        if !values.is_empty() {
            out.push(News::Knobs(id, values));
        }
        if instance.moved.restart.swap(false, Relaxed) {
            let before = instance.latency.load(Relaxed);
            let _ = at_home(|| {
                let sr = open_gate(&instance.gate).sr;
                instance.start(sr, true)
            });
            if instance.latency.load(Relaxed) != before {
                out.push(News::Late);
            }
        }
        drop_home(instance);
    }
    out
}

/// This could be the last one that has it.
fn drop_home(instance: Arc<Instance>) {
    send_home(move || drop(instance));
}

/// What the plugins keep, where it is not what the song has. To be done before
/// writing the song, or making something with it. `all`: also of those that did
/// not say that anything changed.
pub fn gather(project: &Project, all: bool) -> Vec<Op> {
    let mut ops = Vec::new();
    for m in &project.modules {
        let Some(card) = &m.plugin else { continue };
        let Some(instance) = get(&m.id) else { continue };
        instance.plugin.0.pump();
        if instance.plugin.0.broken() || !instance.moved.changed.swap(false, Relaxed) && !all {
            continue;
        }
        let state: Arc<str> = at_home(|| instance.save()).into();
        drop_home(instance);
        if state != card.state {
            live(|all| all.get_mut(&m.id).expect("it was there").known.clone_from(&state));
            ops.push(Op::State { id: m.id.clone(), state });
        }
    }
    ops
}

/// Leaves those that the song does not have any more. To be called now and then.
pub fn tidy(project: &Project) {
    if let Ok(mut all) = FAILED.lock() {
        all.retain(|(id, kind)| project.module(id).is_some_and(|m| m.kind == *kind));
    }
    let gone: Vec<_> = live(|all| all.extract_if(|id, l| project.module(id).is_none_or(|m| m.kind != l.kind)).collect());
    for (id, live) in gone {
        close(&id);
        drop_home(live.instance);
    }
}

/// Those that did not start, with their kind.
static FAILED: Mutex<Vec<(String, &str)>> = Mutex::new(Vec::new());

fn failed(id: &str, kind: &str) -> bool {
    FAILED.lock().is_ok_and(|all| all.iter().any(|f| f.0 == id && f.1 == kind))
}

/// The plugin of that module is not running, although it is in this computer.
pub fn is_broken(id: &str) -> bool {
    FAILED.lock().is_ok_and(|all| all.iter().any(|f| f.0 == id)) || live(|all| all.get(id).is_some_and(|l| l.instance.plugin.0.broken()))
}

/// Forgets how it is, so that the next plan of the song makes it again, with
/// what the song has of it.
pub fn restart(id: &str) {
    close(id);
    if let Ok(mut all) = FAILED.lock() {
        all.retain(|f| f.0 != id);
    }
    if let Some(gone) = live(|all| all.remove(id)) {
        drop_home(gone.instance);
    }
}

/// Plugins that were not in something that was written to a file, since the
/// program started.
pub fn lost() -> usize {
    LOST.load(Relaxed)
}

pub(crate) static LOST: AtomicUsize = AtomicUsize::new(0);

pub(crate) fn problem(what: String) {
    if let Ok(mut all) = PROBLEMS.lock() {
        all.push(what);
    }
}

/// What went wrong since the last time.
pub fn problems() -> Vec<String> {
    PROBLEMS.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default()
}

struct Window {
    id: u32,
    timer: u32,
    instance: Arc<Instance>,
}

thread_local! {
    static WINDOWS: RefCell<HashMap<String, Window>> = RefCell::default();
}
static OPEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn is_open(id: &str) -> bool {
    OPEN.lock().is_ok_and(|o| o.iter().any(|i| i == id)) || live(|all| all.get(id).is_some_and(|l| l.instance.plugin.0.shown()))
}

/// Shows the window of the plugin of a module.
pub fn open(id: &str, title: &str) -> Result<(), String> {
    at_home(|| {
        let instance = get(id).ok_or("it is not running")?;
        instance.plugin.0.open(title).unwrap_or_else(|| instance.open(id, title))
    })
}

impl Instance {
    /// Here, with a window of ours. At home.
    pub(crate) fn open(self: &Arc<Instance>, id: &str, title: &str) -> Result<(), String> {
        if let Some(w) = WINDOWS.with_borrow(|w| w.get(id).map(|w| w.id)) {
            window::raise(w);
            return Ok(());
        }
        let instance = self.clone();
        let mut made = None;
        let result = instance.plugin.0.show(&mut |size| {
            let (name, plugin) = (id.to_string(), instance.clone());
            let w = window::open(title, size, move |said| match said {
                window::Said::Close => close(&name),
                window::Said::Size(w, h) => plugin.plugin.0.sized(w, h),
            })?;
            made = Some(w);
            Ok(w)
        });
        let result = result.and_then(|()| made.map_or(Ok(()), window::show));
        if let Err(e) = result {
            if made.is_some() {
                instance.plugin.0.hide();
            }
            made.into_iter().for_each(window::close);
            return Err(e);
        }
        let (name, plugin) = (id.to_string(), instance.clone());
        let busy = AtomicBool::new(false);
        let timer = every(Duration::from_millis(30), move || {
            // one that opens a dialog would come here again
            if !busy.swap(true, Relaxed) {
                if !plugin.plugin.0.idle() {
                    close(&name);
                }
                busy.store(false, Relaxed);
            }
        });
        WINDOWS.with_borrow_mut(|all| all.insert(id.into(), Window { id: made.unwrap_or(0), timer, instance }));
        if let Ok(mut open) = OPEN.lock() {
            open.push(id.into());
        }
        Ok(())
    }

    pub(crate) fn close(&self, id: &str) {
        close(id);
    }
}

pub fn close(id: &str) {
    at_home(|| {
        if let Some(instance) = get(id) {
            instance.plugin.0.close();
            drop_home(instance);
        }
        let Some(w) = WINDOWS.with_borrow_mut(|all| all.remove(id)) else { return };
        leave(w.timer);
        w.instance.plugin.0.hide();
        if w.id != 0 {
            window::close(w.id);
        }
        w.instance.moved.changed.store(true, Relaxed);
        if let Ok(mut open) = OPEN.lock() {
            open.retain(|i| i != id);
        }
    });
}

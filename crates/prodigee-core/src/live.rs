//! The bridge between the panel and the audio thread, without locks.

use crate::crew::Crew;
use crate::engine::{BLOCK, Engine, Heard, Garbage, Hit, Message, Meter, OVER, Plan, SAID, Sent, Sink, TURN, copies};
use crate::follow::{Follow, Pulse};
use crate::perform::{Performer, Played};
use crate::modules::audio::choose;
use crate::project::{Module, Project};
use crate::take::{Take, Takes};
use rtrb::{Consumer, Producer, RingBuffer};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Seconds since the program started, the same for all of its threads.
pub fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Numbers that go from one thread to another.
#[derive(Default)]
pub struct Shared {
    step: AtomicU32,
    /// Seconds from the engine to the ear, and from the microphone to the engine.
    pub output_delay: AtomicU32,
    pub input_delay: AtomicU32,
    backlog: AtomicU32,
    /// Seconds that the effects hold the song.
    pub latency: AtomicU32,
    /// The part of its time that the sound takes.
    load: AtomicU32,
    /// The loudest that comes in.
    heard: AtomicU32,
    playing: AtomicBool,
    /// The tempo of the machine that it follows; 0 if it is not known.
    outside: AtomicU32,
}

/// The frames, and where among them the loop started again and at which step.
type Written = (Vec<Heard>, Vec<(usize, f32)>);

/// What there is so far, and where the last turn of the loop starts: its step
/// and its first peak.
#[derive(Default)]
struct Shape {
    peaks: Vec<f32>,
    turn: Option<(f32, usize)>,
}

/// One of the sounds that are being recorded.
struct Writer {
    from: Source,
    thread: JoinHandle<Written>,
    /// What there is so far, to draw it.
    peaks: Arc<Mutex<Shape>>,
    /// Samples that what comes by a cable is late.
    late: Arc<AtomicU32>,
    file: Option<PathBuf>,
}

/// What an audio track records: what comes from the sound card, or the cable of
/// the track with that name.
pub type Source = Option<String>;

struct Recording {
    /// Where the song was, in steps.
    start: f32,
    writers: Vec<Writer>,
    keys: Performer,
    delay: f32,
    /// To end without waiting for the engine.
    stop: Arc<AtomicBool>,
}

/// A recording that is also being written to files, so that it is not lost if
/// the program ends before it does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aside {
    pub start: f32,
    pub sr: f32,
    /// What each one records, how late it arrives, and its file.
    pub sounds: Vec<(Source, f32, PathBuf)>,
}

impl Aside {
    /// What there is in its files, as if it had ended there.
    pub fn read(self) -> Result<Recorded, String> {
        let mut start = self.start;
        let sounds = self.sounds.into_iter().map(|(from, delay, file)| {
            let data = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let mut written = Written::default();
            // it could have ended in the middle of one
            data.as_chunks::<8>().0.iter().for_each(|b| add(&mut written, [f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]])]));
            Ok(part(from, delay, self.sr, written, &mut start))
        }).collect::<Result<_, String>>()?;
        Ok(Recorded { start, sounds })
    }
}

/// Writes to a file what it is given, in a thread of its own: a disc that is
/// slow must not disturb the recording.
fn copy(file: PathBuf) -> Sender<Vec<Heard>> {
    let (give, take) = channel::<Vec<Heard>>();
    std::thread::spawn(move || {
        let Ok(mut out) = std::fs::File::create(file) else { return };
        let mut safe = Instant::now();
        while let Ok(frames) = take.recv() {
            let bytes: Vec<u8> = frames.iter().flatten().flat_map(|x| x.to_le_bytes()).collect();
            if out.write_all(&bytes).is_err() {
                return;
            }
            if safe.elapsed() > Duration::from_secs(2) {
                let _ = out.sync_data();
                safe = Instant::now();
            }
        }
    });
    give
}

fn add(to: &mut Written, frame: Heard) {
    if frame[0] == TURN { to.1.push((to.0.len(), frame[1])) } else { to.0.push(frame) }
}

fn part(from: Source, delay: f32, sr: f32, (frames, mut turns): Written, start: &mut f32) -> Part {
    if let Some((0, step)) = turns.first() {
        // where the other machine started
        *start = *step;
        turns.remove(0);
    }
    let turns = turns.into_iter().map(|(at, step)| (at as f32 / sr, step)).collect();
    Part { from, delay, sr, frames, turns }
}

/// What was played between record and stop.
pub struct Recorded {
    pub start: f32,
    pub sounds: Vec<Part>,
}

impl Recorded {
    /// What was recorded for a track: what came by its cable, if it had one.
    pub fn of(&self, track: &str) -> Option<&Part> {
        let from = |s: Option<&str>| self.sounds.iter().find(|p| p.from.as_deref() == s);
        from(Some(track)).or_else(|| from(None))
    }
}

pub struct Part {
    pub from: Source,
    /// How late the sound arrived, in seconds: what has to be skipped for it
    /// to be where the person played it.
    pub delay: f32,
    pub sr: f32,
    frames: Vec<Heard>,
    /// The seconds at which the loop started again, and at which step.
    pub turns: Vec<(f32, f32)>,
}

impl Part {
    /// `input` is the parameter of the audio track.
    pub fn take(&self, input: f32) -> Take {
        let (left, right) = self.frames.iter().map(|f| choose(input as f64, f[0], f[1])).unzip();
        Take::new(self.sr, left, right)
    }

    pub fn seconds(&self) -> f32 {
        self.frames.len() as f32 / self.sr
    }
}

pub struct Controller {
    /// The next time a whole plan is sent.
    stale: bool,
    messages: Producer<Message>,
    garbage: Consumer<Garbage>,
    /// What the engine is playing, or will be when it reads its messages.
    sent: Project,
    /// What it was made of, if it had blocks.
    seen: Option<Project>,
    places: HashMap<String, usize>,
    meters: HashMap<String, Meter>,
    pub shared: Arc<Shared>,
    pub sr: f32,
    playing: bool,
    hits: Consumer<Hit>,
    /// The modules that were played by hand: a tag is a place here.
    tags: Vec<String>,
    aim: Option<String>,
    /// The notes that were played, until somebody takes them.
    performed: Vec<(String, Played)>,
    recording: Option<Recording>,
    /// The recording is over, but its last sound is still on its way.
    ending: bool,
    pub click: bool,
    pub click_level: f32,
    /// Another machine rules when it plays.
    following: bool,
    /// How the files start where the next recording is also written.
    pub aside: Option<PathBuf>,
}

pub struct Player {
    engine: Engine,
    messages: Consumer<Message>,
    garbage: Producer<Garbage>,
    shared: Arc<Shared>,
}

pub fn pair(project: &Project, takes: &Takes, sr: f32) -> (Controller, Player) {
    let (messages, messages_out) = RingBuffer::new(4096);
    let (garbage_in, garbage) = RingBuffer::new(32);
    let (hits_in, hits) = RingBuffer::new(1024);
    let mut meters = HashMap::new();
    let plan = plan(project, takes, sr, &mut meters);
    let shared = Arc::new(Shared::default());
    let controller = Controller {
        messages,
        garbage,
        sent: project.heard().into_owned(),
        seen: None,
        places: places(project, &plan),
        meters,
        shared: shared.clone(),
        sr,
        playing: false,
        hits,
        tags: Vec::new(),
        aim: None,
        performed: Vec::new(),
        recording: None,
        ending: false,
        click: false,
        click_level: 1.0,
        following: false,
        aside: None,
        stale: false,
    };
    let mut engine = Engine::new(plan, sr as f64);
    engine.hits = Some(hits_in);
    (controller, Player { engine, messages: messages_out, garbage: garbage_in, shared })
}

fn plan(project: &Project, takes: &Takes, sr: f32, meters: &mut HashMap<String, Meter>) -> Box<Plan> {
    meters.retain(|id, _| project.module(id).is_some());
    Box::new(Plan::of(project, takes, sr as f64, true, |id| meters.entry(id.into()).or_default().clone()))
}

/// Samples that a module takes, which change the plan.
fn latency(module: &Module) -> usize {
    let spec = module.spec();
    let values: Vec<f64> = spec.params.iter().map(|p| module.get(p) as f64).collect();
    (spec.latency)(&values)
}

fn places(project: &Project, plan: &Plan) -> HashMap<String, usize> {
    project.modules.iter().filter_map(|m| Some((m.id.clone(), plan.find(&m.id)?))).collect()
}

/// Keeps in memory what the engine records, in its own thread: the panel can be
/// stopped by a dialog or by being covered, and nothing must be lost.
fn write_down(mut source: Consumer<Heard>, shape: Arc<Mutex<Shape>>, stop: Arc<AtomicBool>, file: Option<PathBuf>) -> JoinHandle<Written> {
    std::thread::spawn(move || {
        let mut all = Written::default();
        let copy = file.map(copy);
        loop {
            let over = source.is_abandoned() || stop.load(Relaxed);
            let mut new = Vec::new();
            while let Ok(frame) = source.pop() {
                add(&mut all, frame);
                if copy.is_some() {
                    new.push(frame);
                }
            }
            if let Some(copy) = copy.as_ref().filter(|_| !new.is_empty()) {
                let _ = copy.send(new);
            }
            let (frames, turns) = &all;
            if let Ok(mut shape) = shape.lock() {
                let done = shape.peaks.len() * crate::take::PEAK;
                shape.turn = turns.last().map(|(at, step)| (*step, at.div_ceil(crate::take::PEAK)));
                shape.peaks.extend(frames[done..].as_chunks::<{ crate::take::PEAK }>().0.iter().map(|c| c.iter().flatten().fold(0f32, |m, x| m.max(x.abs()))));
            }
            if over {
                return all;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
    })
}

impl Controller {
    /// Sends to the engine what changed since the last time. To be called on
    /// every frame; if the engine is late it is tried again on the next one.
    pub fn sync(&mut self, project: &Project, takes: &Takes) {
        while self.garbage.pop().is_ok() {}
        self.heed();
        if project == self.seen.as_ref().unwrap_or(&self.sent) && !self.stale {
            return;
        }
        let whole = project;
        let heard = project.heard();
        let project = &*heard;
        let same_shape = !self.stale
            && !crate::sung::moved(project, &self.sent)
            && project.cables == self.sent.cables
            && project.meters == self.sent.meters
            && project.links == self.sent.links
            && project.modules.len() == self.sent.modules.len()
            && project.modules.iter().zip(&self.sent.modules).all(|(a, b)| a.id == b.id && a.kind == b.kind && a.clips == b.clips && a.groove == b.groove && a.route == b.route && a.lanes == b.lanes && a.sample == b.sample && a.zones == b.zones && (a.plugin == b.plugin || a.spec().plugin.is_some_and(|p| p.has(a))) && latency(a) == latency(b) && crate::library::picks(a) == crate::library::picks(b) && crate::modules::hand::asks(a) == crate::modules::hand::asks(b));
        if same_shape {
            let mut changes = Vec::new();
            if (project.tempo, project.swing, &project.tempos) != (self.sent.tempo, self.sent.swing, &self.sent.tempos) {
                changes.push(Message::Tempo { time: Box::new(project.time()), swing: project.swing as f64 });
            }
            if project.looping != self.sent.looping {
                changes.push(Message::Loop(project.looping));
            }
            for (new, old) in project.modules.iter().zip(&self.sent.modules) {
                for (param, p) in new.spec().params.iter().enumerate() {
                    if new.get(p) != old.get(p) {
                        changes.push(Message::Param { node: self.places[&new.id], param, value: new.get(p) as f64 });
                    }
                }
            }
            // played higher than before, its samples can need more copies
            for (new, _) in project.modules.iter().zip(&self.sent.modules).filter(|(a, b)| !(a.zones.is_empty() && a.kind != "crossroads") && a.params != b.params) {
                for (zone, take) in crate::library::zones(new).iter().filter_map(|z| Some((z, takes.get(&z.take)?))) {
                    take.prepare_up_to(copies(project, new, zone, take, self.sr as f64));
                }
            }
            if self.messages.slots() < changes.len() {
                return;
            }
            for change in changes {
                let _ = self.messages.push(change);
            }
        } else {
            if self.messages.slots() == 0 {
                return;
            }
            let plan = plan(project, takes, self.sr, &mut self.meters);
            self.places = places(project, &plan);
            let _ = self.messages.push(Message::Plan(plan));
        }
        self.sent = project.clone();
        self.seen = matches!(heard, std::borrow::Cow::Owned(_)).then(|| whole.clone());
        self.stale = false;
    }

    /// Something changed that is not in the song: a plugin that now takes longer.
    pub fn renew(&mut self) {
        self.stale = true;
    }

    fn send(&mut self, message: Message) -> bool {
        self.messages.push(message).is_ok()
    }

    pub fn play(&mut self) {
        // the other machine says when
        if self.send(Message::Play) && !self.following {
            self.playing = true;
        }
    }

    /// Stays where it is; if it was already stopped, goes back to the start.
    pub fn stop(&mut self) {
        if !self.playing {
            self.seek(0.0);
        } else if self.send(Message::Stop) {
            self.playing = false;
            self.ending = self.recording.is_some();
        }
    }

    pub fn seek(&mut self, step: f32) {
        if !self.recording() && self.send(Message::Seek(step as f64)) {
            // the engine will say it too, but later
            self.shared.step.store(step.to_bits(), Relaxed);
        }
    }

    /// `count_in`: steps of click before starting, if the song is stopped.
    /// `sounds`: what is recorded besides the keys, each one once. With the loop,
    /// each turn is another version. If it follows another machine, it starts
    /// when that one does.
    pub fn record(&mut self, count_in: f32, sounds: &[Source]) {
        if self.recording.is_some() {
            return;
        }
        self.hear_hits();
        let armed = self.following && !self.playing;
        let start = if armed { 0.0 } else { self.step() };
        let rings: Vec<_> = sounds.iter().map(|from| (from.clone(), RingBuffer::new(self.sr as usize * 10), Arc::new(AtomicU32::new(0)))).collect();
        let (mut sinks, mut writers) = (Vec::new(), Vec::new());
        for (from, (to, source), late) in rings {
            // a track without its place in the engine is silent
            sinks.push(Sink { from: from.as_ref().map(|id| self.places.get(id).copied().unwrap_or(usize::MAX)), to, late: late.clone() });
            writers.push((from, source, late));
        }
        let wait = if self.playing { 0.0 } else { count_in as f64 };
        if self.send(Message::Record { sinks, wait }) {
            self.playing |= !self.following;
            let stop = Arc::new(AtomicBool::new(false));
            let aside = self.aside.take();
            let writers = writers.into_iter().enumerate().map(|(i, (from, source, late))| {
                let file = aside.as_ref().map(|a| PathBuf::from(format!("{}-{i}.raw", a.display())));
                let peaks = Arc::new(Mutex::new(Shape::default()));
                Writer { from, thread: write_down(source, peaks.clone(), stop.clone(), file.clone()), peaks, late, file }
            }).collect();
            self.recording = Some(Recording { start, writers, keys: Performer::default(), delay: 0.0, stop });
        }
    }

    pub fn punch_out(&mut self) {
        if self.recording() && self.send(Message::PunchOut) {
            self.ending = true;
        }
    }

    /// The notes that were played by hand while recording, each one when its key
    /// goes up, with the module that they are for.
    pub fn performed(&mut self) -> Vec<(String, Played)> {
        self.hear_hits();
        std::mem::take(&mut self.performed)
    }

    fn hear_hits(&mut self) {
        let get = |x: &AtomicU32| f32::from_bits(x.load(Relaxed));
        // who plays follows what comes out of the speakers
        let delay = (get(&self.shared.output_delay) + get(&self.shared.latency)).clamp(0.0, 0.5) * self.sent.time().bpm(self.step() as f64) as f32 / 15.0;
        while let Ok(hit) = self.hits.pop() {
            let Some(recording) = &mut self.recording else { continue };
            let looping = Some(self.sent.looping).filter(|l| l.on && recording.writers.is_empty() && recording.start < l.end);
            for (tag, played) in recording.keys.hear(hit, recording.start, delay, looping) {
                if let Some(id) = self.tags.get(tag as usize) {
                    self.performed.push((id.clone(), played));
                }
            }
        }
    }

    fn tag(&mut self, module: &str) -> u16 {
        let at = self.tags.iter().position(|t| t == module).unwrap_or_else(|| {
            self.tags.push(module.into());
            self.tags.len() - 1
        });
        at.min(OVER as usize - 1) as u16
    }

    /// Which module the MIDI keyboard plays. To be called on every frame.
    pub fn aim(&mut self, module: Option<&str>) {
        if self.aim.as_deref() == module {
            return;
        }
        let to = module.and_then(|m| Some((*self.places.get(m)?, self.tag(m))));
        if self.send(Message::Aim(to)) {
            // one that the engine does not know yet is tried again
            self.aim = to.and(module).map(Into::into);
        }
    }

    /// Returns where to leave the messages of the MIDI keyboard.
    pub fn open_keyboard(&mut self) -> Option<Producer<[u8; 3]>> {
        let (producer, consumer) = RingBuffer::new(1024);
        self.send(Message::Keyboard(Some(consumer))).then_some(producer)
    }

    /// The song follows the clock of another machine, whose messages are left in
    /// what this returns.
    pub fn follow(&mut self) -> Option<Producer<Pulse>> {
        let (producer, consumer) = RingBuffer::new(1024);
        self.following = self.send(Message::Follow(Some(Box::new(Follow::new(consumer)))));
        self.following.then_some(producer)
    }

    pub fn follow_nobody(&mut self) {
        if self.following && self.send(Message::Follow(None)) {
            self.following = false;
        }
    }

    pub fn following(&self) -> bool {
        self.following
    }

    /// The tempo of the machine that it follows, once it is known.
    pub fn outside(&self) -> Option<f32> {
        Some(f32::from_bits(self.shared.outside.load(Relaxed))).filter(|t| self.following && *t > 0.0)
    }

    /// Who starts and stops can be the other machine.
    fn heed(&mut self) {
        if self.following {
            let playing = self.shared.playing.load(Relaxed);
            if self.playing && !playing {
                self.ending |= self.recording.is_some();
            }
            self.playing = playing;
        }
    }

    /// Where the MIDI for the synthesizers outside comes out. Only the last one
    /// that was asked for has it.
    pub fn open_midi_out(&mut self) -> Option<Consumer<(u64, Sent)>> {
        let (sender, receiver) = RingBuffer::new(4096);
        self.messages.push(Message::MidiOut(Some(sender))).ok().map(|()| receiver)
    }

    /// From 0 to 1, how loud is what comes in.
    pub fn heard(&self) -> f32 {
        f32::from_bits(self.shared.heard.load(Relaxed))
    }

    pub fn recording(&self) -> bool {
        self.recording.is_some() && !self.ending
    }

    /// Where the recording started, or this turn of the loop, and its shape so
    /// far.
    pub fn recording_shape<R>(&self, track: &str, draw: impl FnOnce(f32, &[f32]) -> R) -> Option<R> {
        let recording = self.recording.as_ref()?;
        let of = |from: Option<&str>| recording.writers.iter().find(|w| w.from.as_deref() == from);
        let shape = of(Some(track)).or_else(|| of(None))?.peaks.lock().ok()?;
        let (start, from) = shape.turn.unwrap_or((recording.start, 0));
        Some(draw(start, shape.peaks.get(from..).unwrap_or(&[])))
    }

    /// The recording, once it is complete.
    pub fn recorded(&mut self) -> Option<Recorded> {
        while self.garbage.pop().is_ok() {}
        self.hear_hits();
        let recording = self.recording.as_mut()?;
        if !self.ending {
            let get = |x: &AtomicU32| f32::from_bits(x.load(Relaxed));
            recording.delay = get(&self.shared.output_delay) + get(&self.shared.input_delay) + get(&self.shared.backlog) + get(&self.shared.latency);
        }
        if !recording.keys.over || recording.writers.iter().any(|w| !w.thread.is_finished()) {
            return None;
        }
        self.ending = false;
        let r = self.recording.take()?;
        Some(self.made(r))
    }

    /// What was recorded until now, when the audio thread is not going to answer
    /// any more. It leaves the controller useless.
    pub fn cut(&mut self) -> Option<Recorded> {
        self.hear_hits();
        let recording = self.recording.take()?;
        recording.stop.store(true, Relaxed);
        Some(self.made(recording))
    }

    /// How to read again what is being recorded, if it goes to files.
    pub fn recording_aside(&self) -> Option<Aside> {
        let r = self.recording.as_ref()?;
        let sounds = r.writers.iter().map(|w| Some((w.from.clone(), self.late(r, w), w.file.clone()?))).collect::<Option<_>>()?;
        Some(Aside { start: r.start, sr: self.sr, sounds })
    }

    /// What comes by a cable is late what the effects take, and nobody had to
    /// hear it.
    fn late(&self, r: &Recording, w: &Writer) -> f32 {
        if w.from.is_some() { w.late.load(Relaxed) as f32 / self.sr } else { r.delay.clamp(0.0, 1.0) }
    }

    fn made(&self, mut r: Recording) -> Recorded {
        let mut start = r.start;
        let sounds = std::mem::take(&mut r.writers).into_iter().map(|w| {
            let delay = self.late(&r, &w);
            part(w.from, delay, self.sr, w.thread.join().unwrap_or_default(), &mut start)
        }).collect();
        Recorded { start, sounds }
    }

    pub fn set_click(&mut self, on: bool) {
        if self.send(Message::Click(if on { self.click_level as f64 } else { 0.0 })) {
            self.click = on;
        }
    }

    /// 1 is as it comes; also that of the count before recording.
    pub fn set_click_level(&mut self, level: f32) {
        self.click_level = level.clamp(0.0, 4.0);
        self.send(Message::Count(self.click_level as f64));
        self.set_click(self.click);
    }

    /// Returns where to leave the frames that come in.
    pub fn open_input(&mut self) -> Option<Producer<Heard>> {
        let (producer, consumer) = RingBuffer::new(16384);
        self.send(Message::Input(Some(consumer))).then_some(producer)
    }

    pub fn close_input(&mut self) {
        self.send(Message::Input(None));
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    pub fn preview(&mut self, module: &str, pitch: u8) {
        if let Some(&node) = self.places.get(module) {
            self.send(Message::Preview { node, pitch });
        }
    }

    /// Presses a key of a module, or lets it go with a velocity of 0.
    pub fn key(&mut self, module: &str, pitch: u8, vel: f32) {
        if let Some(&node) = self.places.get(module) {
            let tag = self.tag(module);
            self.send(Message::Key { node, tag, pitch, vel: vel as f64 });
        }
    }

    /// Where the song is, in steps.
    pub fn step(&self) -> f32 {
        f32::from_bits(self.shared.step.load(Relaxed))
    }

    /// The step that is coming out of the speakers now.
    pub fn heard_step(&self) -> f32 {
        let get = |x: &AtomicU32| f32::from_bits(x.load(Relaxed));
        let delay = (get(&self.shared.output_delay) + get(&self.shared.latency)).clamp(0.0, 0.5) * self.sent.time().bpm(self.step() as f64) as f32 / 15.0;
        let step = self.step() - delay;
        // just after the loop came back, its end is still sounding
        let l = self.sent.looping;
        if l.on && step < l.start && self.step() >= l.start { step + l.end - l.start } else { step.max(0.0) }
    }

    /// The part of its time that the sound takes, with those that help: at 1 it
    /// breaks up.
    pub fn load(&self) -> f32 {
        f32::from_bits(self.shared.load.load(Relaxed))
    }

    /// What each module takes of a core, from 0 to 1, the heaviest first.
    pub fn costs(&self) -> Vec<(&str, f32)> {
        let mut costs: Vec<_> = self.meters.iter().map(|(id, m)| (id.as_str(), m.cost())).collect();
        costs.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        costs
    }

    pub fn level(&self, module: &str) -> f32 {
        self.meters.get(module).map_or(0.0, |m| m.peak())
    }

    /// What it gave in the last moments, to draw its spectrum.
    pub fn sound(&self, module: &str) -> Vec<f32> {
        self.meters.get(module).map_or(Vec::new(), |m| m.sound())
    }

    /// Its middle and its sides, and longer.
    pub fn wide(&self, module: &str) -> [Vec<f32>; 2] {
        self.meters.get(module).map_or(Default::default(), |m| m.wide())
    }

    /// The same of what came in.
    pub fn sound_before(&self, module: &str) -> Vec<f32> {
        self.meters.get(module).map_or(Vec::new(), |m| m.sound_before())
    }

    /// Its peaks of the last seconds, before and after, and what it took away.
    pub fn past(&self, module: &str) -> (usize, Vec<[f32; 3]>) {
        self.meters.get(module).map_or((0, Vec::new()), |m| m.past())
    }

    /// The numbers that it tells its screen.
    pub fn said(&self, module: &str) -> [f32; SAID] {
        self.meters.get(module).map_or([0.0; SAID], |m| m.said())
    }

    /// Hear only a part of a module, from 1; 0 goes back to all of it.
    pub fn listen(&mut self, module: &str, part: usize) {
        if let Some(&node) = self.places.get(module) {
            self.send(Message::Listen { node, part });
        }
    }

    /// Decibels that its compressor and its gate are taking away.
    pub fn reduction(&self, module: &str) -> f32 {
        self.meters.get(module).map_or(0.0, |m| m.reduction())
    }
}

impl Player {
    /// From now on these threads work too.
    pub fn share(&mut self, crew: Crew) {
        self.engine.crew = Some(crew);
    }

    /// The sound card asks for more, at that moment of `now`. To be called once
    /// each time, before what fills it: with this it follows other machines.
    pub fn wake(&mut self, now: f64) {
        let late = f32::from_bits(self.shared.output_delay.load(Relaxed)) as f64;
        self.engine.wake(now, late);
    }

    /// To be called from the audio thread, with any number of frames.
    pub fn render(&mut self, frames: &mut dyn Iterator<Item = (&mut f32, &mut f32)>) {
        let (engine, mut messages) = self.parts();
        engine.render(frames, &mut messages);
    }

    /// The same for a sound card with any number of loudspeakers, one frame after
    /// another. With enough of them they play the format of the desk, if it is
    /// not for headphones; if not, the first two have the song.
    pub fn render_all(&mut self, data: &mut [f32], channels: usize) {
        let (engine, mut messages) = self.parts();
        engine.render_all(data, channels, &mut messages);
    }

    fn parts(&mut self) -> (&mut Engine, impl FnMut(&mut Engine)) {
        let Player { engine, messages, garbage, shared } = self;
        let sr = engine.sr() as f32;
        (engine, move |engine: &mut Engine| {
            // without room for the old plan a new one has to wait
            while !garbage.is_full()
                && let Ok(message) = messages.pop()
            {
                if let Some(old) = engine.handle(message) {
                    let _ = garbage.push(old);
                }
            }
            // what a stop leaves needs its place too
            if !garbage.is_full()
                && let Some(old) = engine.attend()
            {
                let _ = garbage.push(old);
            }
            shared.playing.store(engine.playing, Relaxed);
            shared.outside.store((engine.outside().unwrap_or(0.0) as f32).to_bits(), Relaxed);
            shared.step.store((engine.step as f32).to_bits(), Relaxed);
            shared.latency.store((engine.latency() as f32 / sr).to_bits(), Relaxed);
            shared.load.store((engine.busy as f32).to_bits(), Relaxed);
            shared.heard.store((engine.heard as f32).to_bits(), Relaxed);
            shared.backlog.store((engine.backlog().saturating_sub(BLOCK) as f32 / sr).to_bits(), Relaxed);
        })
    }
}

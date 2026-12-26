//! The bridge between the panel and the audio thread, without locks.

use crate::engine::{Engine, Message, Meter, Plan, read_meter};
use crate::project::Project;
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub struct Controller {
    messages: Producer<Message>,
    garbage: Consumer<Box<Plan>>,
    /// What the engine is playing, or will be when it reads its messages.
    sent: Project,
    places: HashMap<String, usize>,
    meters: HashMap<String, Meter>,
    step: Arc<AtomicU32>,
    sr: f32,
    playing: bool,
}

pub struct Player {
    engine: Engine,
    messages: Consumer<Message>,
    garbage: Producer<Box<Plan>>,
    step: Arc<AtomicU32>,
}

pub fn pair(project: &Project, sr: f32) -> (Controller, Player) {
    let (messages, messages_out) = RingBuffer::new(4096);
    let (garbage_in, garbage) = RingBuffer::new(32);
    let mut meters = HashMap::new();
    let plan = plan(project, sr, &mut meters);
    let step = Arc::new(AtomicU32::new(0));
    let controller = Controller {
        messages,
        garbage,
        sent: project.clone(),
        places: places(project, &plan),
        meters,
        step: step.clone(),
        sr,
        playing: false,
    };
    (controller, Player { engine: Engine::new(plan, sr), messages: messages_out, garbage: garbage_in, step })
}

fn plan(project: &Project, sr: f32, meters: &mut HashMap<String, Meter>) -> Box<Plan> {
    meters.retain(|id, _| project.module(id).is_some());
    Box::new(Plan::new(project, sr, |id| meters.entry(id.into()).or_default().clone()))
}

fn places(project: &Project, plan: &Plan) -> HashMap<String, usize> {
    project.modules.iter().filter_map(|m| Some((m.id.clone(), plan.find(&m.id)?))).collect()
}

impl Controller {
    /// Sends to the engine what changed since the last time. To be called on
    /// every frame; if the engine is late it is tried again on the next one.
    pub fn sync(&mut self, project: &Project) {
        while self.garbage.pop().is_ok() {}
        if *project == self.sent {
            return;
        }
        let same_shape = project.cables == self.sent.cables
            && project.modules.len() == self.sent.modules.len()
            && project.modules.iter().zip(&self.sent.modules).all(|(a, b)| a.id == b.id && a.kind == b.kind && a.patterns == b.patterns);
        if same_shape {
            let mut changes = Vec::new();
            if project.tempo != self.sent.tempo {
                changes.push(Message::Tempo(project.tempo));
            }
            for (new, old) in project.modules.iter().zip(&self.sent.modules) {
                for (param, p) in new.spec().params.iter().enumerate() {
                    if new.get(p) != old.get(p) {
                        changes.push(Message::Param { node: self.places[&new.id], param, value: new.get(p) });
                    }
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
            let plan = plan(project, self.sr, &mut self.meters);
            self.places = places(project, &plan);
            let _ = self.messages.push(Message::Plan(plan));
        }
        self.sent = project.clone();
    }

    pub fn play(&mut self, playing: bool) {
        if self.messages.push(if playing { Message::Play } else { Message::Stop }).is_ok() {
            self.playing = playing;
        }
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    pub fn preview(&mut self, module: &str, pitch: u8) {
        if let Some(&node) = self.places.get(module) {
            let _ = self.messages.push(Message::Preview { node, pitch });
        }
    }

    /// Where the song is, in steps.
    pub fn step(&self) -> f32 {
        f32::from_bits(self.step.load(Relaxed))
    }

    pub fn level(&self, module: &str) -> f32 {
        self.meters.get(module).map_or(0.0, read_meter)
    }
}

impl Player {
    /// To be called from the audio thread, with any number of frames.
    pub fn render(&mut self, frames: &mut dyn Iterator<Item = (&mut f32, &mut f32)>) {
        let Player { engine, messages, garbage, step } = self;
        engine.render(frames, &mut |engine| {
            // without room for the old plan a new one has to wait
            while !garbage.is_full()
                && let Ok(message) = messages.pop()
            {
                if let Some(old) = engine.handle(message) {
                    let _ = garbage.push(old);
                }
            }
            step.store((engine.step as f32).to_bits(), Relaxed);
        });
    }
}

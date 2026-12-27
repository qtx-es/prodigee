//! MIDI keyboards: all that are plugged in play in the chosen track, also those
//! that are plugged in later.

use eframe::egui::Context;
use prodigee_core::follow::{Beat, Pulse};
use prodigee_core::live::{self, Controller};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

pub struct Midi {
    /// The names of those that are open.
    pub names: Vec<String>,
    #[cfg(feature = "audio")]
    ports: Vec<port::Open>,
    #[cfg(feature = "audio")]
    sink: port::Sink,
    #[cfg(feature = "audio")]
    looked: Option<std::time::Instant>,
    /// The controls that were moved, for the knobs. Who sends has it too.
    news: Receiver<[u8; 3]>,
    pub teller: Teller,
    /// Whose clock the song follows.
    pub follows: Option<String>,
    clock: Clock,
    /// Where the notes for the synthesizers outside go.
    pub out: Option<String>,
    #[cfg(feature = "audio")]
    speaking: Option<port::Out>,
}

/// Takes to the engine the clock of the one that was chosen.
#[derive(Clone, Default)]
struct Clock(Arc<Mutex<Option<(String, rtrb::Producer<Pulse>)>>>);

impl Clock {
    /// `true` if it was something of a clock, although nobody follows it.
    fn hear(&self, from: &str, message: &[u8]) -> bool {
        let at = live::now();
        let Some(beat) = Beat::of(message) else { return false };
        if let Ok(mut to) = self.0.lock()
            && let Some((name, pulses)) = to.as_mut()
            && name == from
        {
            let _ = pulses.push(Pulse { at, beat });
        }
        true
    }
}

/// Tells the panel, and wakes it up.
#[derive(Clone)]
pub struct Teller {
    sender: Sender<[u8; 3]>,
    ctx: Context,
}

impl Teller {
    pub fn tell(&self, message: [u8; 3]) {
        if matches!(message[0] & 0xf0, 0xb0 | 0xd0 | 0xe0) && self.sender.send(message).is_ok() {
            self.ctx.request_repaint();
        }
    }
}

impl Midi {
    pub fn new(ctx: &Context) -> Self {
        let (sender, news) = channel();
        Midi {
            names: Vec::new(),
            #[cfg(feature = "audio")]
            ports: Vec::new(),
            #[cfg(feature = "audio")]
            sink: Default::default(),
            #[cfg(feature = "audio")]
            looked: None,
            news,
            teller: Teller { sender, ctx: ctx.clone() },
            follows: None,
            clock: Clock::default(),
            out: None,
            #[cfg(feature = "audio")]
            speaking: None,
        }
    }

    /// The controls that were moved since the last time.
    pub fn moved(&self) -> Vec<[u8; 3]> {
        self.news.try_iter().collect()
    }

    /// After opening the sound card again there is another engine to talk to.
    pub fn attach(&mut self, controller: &mut Controller) {
        #[cfg(feature = "audio")]
        {
            *self.sink.lock().unwrap_or_else(|e| e.into_inner()) = controller.open_keyboard();
            self.speaking = None;
            if let Some(name) = &self.out {
                self.speaking = port::speak(name, controller);
            }
        }
        self.attach_clock(controller);
    }

    fn attach_clock(&self, controller: &mut Controller) {
        let Ok(mut clock) = self.clock.0.lock() else { return };
        *clock = match &self.follows {
            Some(name) => controller.follow().map(|to| (name.clone(), to)),
            None => {
                controller.follow_nobody();
                None
            }
        };
    }

    /// The song goes with the clock of that one, or by itself.
    pub fn follow(&mut self, name: Option<String>, controller: &mut Controller) {
        self.follows = name;
        self.attach_clock(controller);
    }

    /// As if that one had sent it.
    pub fn beat(&self, from: &str, message: &[u8]) {
        self.clock.hear(from, message);
    }

    /// The outputs that there are.
    pub fn outputs(&self) -> Vec<String> {
        #[cfg(feature = "audio")]
        return port::outputs();
        #[cfg(not(feature = "audio"))]
        Vec::new()
    }

    /// Looks every two seconds for what was plugged in or out. Returns what to tell.
    pub fn look(&mut self) -> Option<String> {
        #[cfg(feature = "audio")]
        if self.looked.is_none_or(|t| t.elapsed().as_secs() >= 2) {
            self.looked = Some(std::time::Instant::now());
            let old = std::mem::take(&mut self.names);
            port::refresh(&mut self.ports, &self.sink, &self.teller, &self.clock);
            self.names = self.ports.iter().map(|p| p.name.clone()).collect();
            if let Some(new) = self.names.iter().find(|n| !old.contains(n)) {
                return Some(format!("{new} plays in the chosen track"));
            }
        }
        None
    }
}

#[cfg(feature = "audio")]
mod port {
    use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput};
    use prodigee_core::live::Controller;
    use std::sync::atomic::Ordering::Relaxed;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// Only the threads of the keyboards wait here for each other.
    pub type Sink = Arc<Mutex<Option<rtrb::Producer<[u8; 3]>>>>;

    pub struct Open {
        pub name: String,
        id: String,
        _connection: MidiInputConnection<()>,
    }

    /// Sends each message when its sound would come out of the loudspeakers.
    pub struct Out {
        alive: Arc<std::sync::atomic::AtomicBool>,
    }

    impl Drop for Out {
        fn drop(&mut self) {
            self.alive.store(false, Relaxed);
        }
    }

    pub fn outputs() -> Vec<String> {
        let Ok(output) = MidiOutput::new("prodigee") else { return Vec::new() };
        output.ports().iter().filter_map(|p| output.port_name(p).ok()).collect()
    }

    pub fn speak(name: &str, controller: &mut Controller) -> Option<Out> {
        let output = MidiOutput::new("prodigee").ok()?;
        let port = output.ports().into_iter().find(|p| output.port_name(p).is_ok_and(|n| n == name))?;
        let mut connection = output.connect(&port, "notes").ok()?;
        let mut messages = controller.open_midi_out()?;
        let (shared, sr) = (controller.shared.clone(), controller.sr as f64);
        let alive = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let running = alive.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            // when the engine would have started, if it had never been late: the
            // two clocks are not the same one, so it goes back little by little
            let mut base = f64::INFINITY;
            let mut waiting = std::collections::VecDeque::new();
            while running.load(Relaxed) {
                let now = start.elapsed().as_secs_f64();
                while let Ok((frame, message)) = messages.pop() {
                    let at = frame as f64 / sr;
                    base = (base + 2e-6).min(now - at);
                    waiting.push_back((at, message));
                }
                let late = (f32::from_bits(shared.output_delay.load(Relaxed)) + f32::from_bits(shared.latency.load(Relaxed))) as f64;
                while let Some((at, message)) = waiting.front().copied().filter(|(at, _)| base + at + late <= now) {
                    let _ = at;
                    waiting.pop_front();
                    let long = match message[0] {
                        0xf8..=0xff => 1,
                        s if s & 0xf0 == 0xc0 || s & 0xf0 == 0xd0 => 2,
                        _ => 3,
                    };
                    let _ = connection.send(&message[..long]);
                }
                std::thread::sleep(Duration::from_micros(500));
            }
            // nothing is left sounding
            for channel in 0..16 {
                let _ = connection.send(&[0xb0 | channel, 123, 0]);
            }
        });
        Some(Out { alive })
    }

    pub fn refresh(open: &mut Vec<Open>, sink: &Sink, teller: &super::Teller, clock: &super::Clock) {
        let Ok(input) = MidiInput::new("prodigee") else { return };
        let ports: Vec<_> = input.ports().into_iter().filter_map(|p| Some((input.port_name(&p).ok()?, p))).collect();
        let had = open.len();
        open.retain(|o| ports.iter().any(|(_, p)| p.id() == o.id));
        if open.len() < had && let Ok(mut sink) = sink.lock() && let Some(sink) = sink.as_mut() {
            // nobody will let go of the keys that it had down
            let _ = sink.push([0xb0, 123, 0]);
        }
        for (name, port) in ports {
            // the one of the system that only passes things through
            if name.contains("Midi Through") || open.iter().any(|o| o.id == port.id()) {
                continue;
            }
            let Ok(mut input) = MidiInput::new("prodigee") else { continue };
            input.ignore(Ignore::SysexAndActiveSense);
            let (sink, teller, clock, from) = (sink.clone(), teller.clone(), clock.clone(), name.clone());
            let hear = move |_, message: &[u8], _: &mut ()| {
                if clock.hear(&from, message) {
                    return;
                }
                let [status, a, rest @ ..] = message else { return };
                let message = [*status, *a, rest.first().copied().unwrap_or(0)];
                if let Ok(mut sink) = sink.lock()
                    && let Some(sink) = sink.as_mut()
                {
                    let _ = sink.push(message);
                }
                teller.tell(message);
            };
            let id = port.id();
            if let Ok(connection) = input.connect(&port, "keyboard", hear, ()) {
                open.push(Open { name, id, _connection: connection });
            }
        }
    }
}

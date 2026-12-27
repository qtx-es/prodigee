//! MIDI keyboards: all that are plugged in play in the chosen track, also those
//! that are plugged in later.

use eframe::egui::Context;
use prodigee_core::live::Controller;
use std::sync::mpsc::{Receiver, Sender, channel};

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
    /// Where the notes for the synthesizers outside go.
    pub out: Option<String>,
    #[cfg(feature = "audio")]
    speaking: Option<port::Out>,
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
        let _ = controller;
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
            port::refresh(&mut self.ports, &self.sink, &self.teller);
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

    pub fn refresh(open: &mut Vec<Open>, sink: &Sink, teller: &super::Teller) {
        let Ok(input) = MidiInput::new("prodigee") else { return };
        let ports: Vec<_> = input.ports().into_iter().filter_map(|p| Some((input.port_name(&p).ok()?, p))).collect();
        open.retain(|o| ports.iter().any(|(_, p)| p.id() == o.id));
        for (name, port) in ports {
            // the one of the system that only passes things through
            if name.contains("Midi Through") || open.iter().any(|o| o.id == port.id()) {
                continue;
            }
            let Ok(mut input) = MidiInput::new("prodigee") else { continue };
            input.ignore(Ignore::All);
            let (sink, teller) = (sink.clone(), teller.clone());
            let hear = move |_, message: &[u8], _: &mut ()| {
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

//! MIDI keyboards: all that are plugged in play in the chosen track, also those
//! that are plugged in later.

use prodigee_core::live::Controller;

#[derive(Default)]
pub struct Midi {
    /// The names of those that are open.
    pub names: Vec<String>,
    #[cfg(feature = "audio")]
    ports: Vec<port::Open>,
    #[cfg(feature = "audio")]
    sink: port::Sink,
    #[cfg(feature = "audio")]
    looked: Option<std::time::Instant>,
}

impl Midi {
    /// After opening the sound card again there is another engine to talk to.
    pub fn attach(&mut self, controller: &mut Controller) {
        #[cfg(feature = "audio")]
        {
            *self.sink.lock().unwrap_or_else(|e| e.into_inner()) = controller.open_keyboard();
        }
        let _ = controller;
    }

    /// Looks every two seconds for what was plugged in or out. Returns what to tell.
    pub fn look(&mut self) -> Option<String> {
        #[cfg(feature = "audio")]
        if self.looked.is_none_or(|t| t.elapsed().as_secs() >= 2) {
            self.looked = Some(std::time::Instant::now());
            let old = std::mem::take(&mut self.names);
            port::refresh(&mut self.ports, &self.sink);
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
    use midir::{Ignore, MidiInput, MidiInputConnection};
    use std::sync::{Arc, Mutex};

    /// Only the threads of the keyboards wait here for each other.
    pub type Sink = Arc<Mutex<Option<rtrb::Producer<[u8; 3]>>>>;

    pub struct Open {
        pub name: String,
        id: String,
        _connection: MidiInputConnection<()>,
    }

    pub fn refresh(open: &mut Vec<Open>, sink: &Sink) {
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
            let sink = sink.clone();
            let hear = move |_, message: &[u8], _: &mut ()| {
                if let [status, a, rest @ ..] = message
                    && let Ok(mut sink) = sink.lock()
                    && let Some(sink) = sink.as_mut()
                {
                    let _ = sink.push([*status, *a, rest.first().copied().unwrap_or(0)]);
                }
            };
            let id = port.id();
            if let Ok(connection) = input.connect(&port, "keyboard", hear, ()) {
                open.push(Open { name, id, _connection: connection });
            }
        }
    }
}

use super::{Base, LENGTHS, Later, Queue, Turn};
use crate::catalog::{Place, Preset, Spec, Track, choice, lin, log, notes, whole};
use crate::engine::{BLOCK, Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    on: choice("On", "Echo", SWITCH, 1),
    // `LENGTHS`, after the one that is free
    sync: choice("Time", "Echo", &["free", "1/64", "1/32", "1/16T", "1/32.", "1/16", "1/8T", "1/16.", "1/8", "1/4T", "1/8.", "1/4", "1/2T", "1/4.", "1/2", "1 bar", "2 bars", "4 bars"], 10),
    time: log("Free", "Echo", 5.0, 2000.0, 250.0, "ms"),
    repeats: whole("Repeats", "Echo", 0.0, 16.0, 3.0, ""),
    decay: lin("Velocity", "Each repeat", 0.1, 2.0, 0.7, "x"),
    pitch: whole("Pitch", "Each repeat", -12.0, 12.0, 0.0, "st"),
    faster: lin("Time", "Each repeat", 0.5, 1.5, 1.0, "x"),
    dry: choice("The first", "Echo", &["mute", "play"], 1),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Dotted", group: "Echo", params: "" },
    Preset { name: "Sixteenths", group: "Echo", params: "sync=1/16 repeats=4 decay=0.75" },
    Preset { name: "Climbing fifths", group: "Echo", params: "sync=1/8 pitch=7 repeats=4 decay=0.85" },
    Preset { name: "Octaves", group: "Echo", params: "sync=1/16 pitch=12 repeats=3 decay=0.8" },
    Preset { name: "Bouncing ball", group: "Echo", params: "sync=free time=320 faster=0.8 repeats=12 decay=0.85" },
    Preset { name: "Slowing down", group: "Echo", params: "sync=1/32 faster=1.25 repeats=9 decay=0.9" },
];

pub static SPEC: Spec = Spec {
    kind: "note_echo",
    title: "Note Echo",
    about: "Before an instrument: repeats each note, as an echo made of notes, so that each repeat can change its velocity (`decay`), its pitch and its time (`faster` under 1 bounces like a ball). Connect note_echo.notes -> instrument.notes; the track of the instrument goes through it by itself.",
    color: [58, 78, 104],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[notes("notes")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Echo { base: Base::default(), held: Vec::with_capacity(64), later: Queue::new(2048), owed: 0 }),
};

/// A key that is down, and how it is being repeated.
struct Held {
    key: u8,
    dry: bool,
    repeats: usize,
    delay: f64,
    faster: f64,
    pitch: i32,
}

struct Echo {
    base: Base,
    held: Vec<Held>,
    later: Queue,
    /// Room that the ends of what is held will need.
    owed: usize,
}

impl Echo {
    fn end(&mut self, key: u8, at: usize, out: &mut Vec<NoteEvent>) {
        while let Some(i) = self.held.iter().position(|h| h.key == key) {
            let h = self.held.swap_remove(i);
            self.owed -= h.repeats;
            if h.dry {
                self.base.made.off(out, at, key as i32);
            }
            let mut left = at as f64;
            for k in 0..h.repeats {
                left += h.delay * h.faster.powi(k as i32);
                self.later.push(Later { left, pitch: key as i32 + h.pitch * (k as i32 + 1), vel: 0.0, key });
            }
        }
    }
}

impl Processor for Echo {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        if let Turn::Bypassed { now } = self.base.begin(cx, g(P::on) > 0.5, out) {
            if now {
                self.held.clear();
                self.later.0.clear();
                self.owed = 0;
            }
            return;
        }
        let delay = match g(P::sync) as usize {
            0 => g(P::time) / 1000.0 * cx.sr,
            n => LENGTHS[n - 1] / cx.per_sample,
        };
        for i in 0..=cx.notes.len() {
            let event = cx.notes.get(i);
            // those of the same sample, first
            while let Some((at, l)) = self.later.due(event.map_or(BLOCK, |e| e.at + 1)) {
                if l.vel > 0.0 {
                    self.base.made.on(out, at, l.pitch, l.vel);
                } else {
                    self.base.made.off(out, at, l.pitch);
                }
            }
            let Some(e) = event else { break };
            if self.base.ends_through(e, out) {
                continue;
            }
            self.end(e.pitch, e.at, out);
            let room = self.later.room().saturating_sub(self.owed) / 2;
            if e.vel == 0.0 || self.held.len() == self.held.capacity() {
                continue;
            }
            let h = Held { key: e.pitch, dry: g(P::dry) > 0.5, repeats: (g(P::repeats) as usize).min(room), delay, faster: g(P::faster), pitch: g(P::pitch) as i32 };
            if h.dry {
                self.base.made.on(out, e.at, e.pitch as i32, e.vel);
            }
            let (mut left, mut vel) = (e.at as f64, e.vel);
            for k in 0..h.repeats {
                left += h.delay * h.faster.powi(k as i32);
                vel = (vel * g(P::decay)).clamp(0.02, 1.0);
                self.later.push(Later { left, pitch: e.pitch as i32 + h.pitch * (k as i32 + 1), vel, key: e.pitch });
            }
            self.owed += h.repeats;
            self.held.push(h);
        }
        self.later.next();
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
    }
}

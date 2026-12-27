use super::{Base, Turn};
use crate::catalog::{PITCH, Place, Preset, Spec, Track, choice, lin, log, notes, whole};
use crate::engine::{BLOCK, Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    on: choice("On", "Notes", SWITCH, 1),
    low: whole("Lowest", "Notes", 0.0, 127.0, 0.0, PITCH),
    high: whole("Highest", "Notes", 0.0, 127.0, 127.0, PITCH),
    outside: choice("The others", "Notes", &["pass", "remove"], 1),
    transpose: whole("Transpose", "Pitch", -24.0, 24.0, 0.0, "st"),
    octave: whole("Octave", "Pitch", -4.0, 4.0, 0.0, ""),
    vel_low: lin("Softest", "Velocity", 0.0, 1.0, 0.0, ""),
    vel_high: lin("Loudest", "Velocity", 0.0, 1.0, 1.0, ""),
    vel_scale: lin("Scale", "Velocity", 0.0, 2.0, 1.0, "x"),
    vel_add: lin("Add", "Velocity", -1.0, 1.0, 0.0, ""),
    length: choice("Length", "Length", &["as played", "at most", "at least", "always"], 0),
    steps: log("Steps", "Length", 0.1, 64.0, 1.0, ""),
    hold: choice("Hold", "Length", SWITCH, 0),
    limit: whole("Together", "Limit", 1.0, 16.0, 16.0, ""),
    keep: choice("Keep", "Limit", &["the last", "the lowest", "the highest"], 0),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Octave down", group: "Notes", params: "octave=-1" },
    Preset { name: "Only the bass", group: "Notes", params: "high=59 limit=1 keep=the_lowest" },
    Preset { name: "Only the melody", group: "Notes", params: "limit=1 keep=the_highest" },
    Preset { name: "All the same", group: "Notes", params: "vel_scale=0 vel_add=0.8" },
    Preset { name: "Staccato", group: "Notes", params: "length=always steps=0.5" },
    Preset { name: "Hold", group: "Notes", params: "hold=on" },
];

pub static SPEC: Spec = Spec {
    kind: "note_tool",
    title: "Note Tool",
    about: "Before an instrument: chooses which notes pass, by pitch and velocity, and changes their pitch, velocity and length. `limit` is how many can sound together and `keep` which ones win: with 1 and the lowest it takes the bass out of chords. `vel_scale` 0 and `vel_add` 0.8 makes them all equal. `hold` keeps the notes until others are played. To split a keyboard, one note_tool before each instrument, each with its `low` and `high`. Connect note_tool.notes -> instrument.notes; the track of the instrument goes through it by itself.",
    color: [84, 84, 90],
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
    build: |_| Box::new(Tool { base: Base::default(), held: Vec::with_capacity(MOST) }),
};

const MOST: usize = 64;

struct Held {
    key: u8,
    pitch: i32,
    /// Samples that it has been sounding.
    age: f64,
    /// The key went up, and it only sounds because of the length or of hold.
    up: bool,
}

struct Tool {
    base: Base,
    /// In order of arrival.
    held: Vec<Held>,
}

impl Tool {
    fn end(&mut self, i: usize, at: usize, out: &mut Vec<NoteEvent>) {
        let h = self.held.remove(i);
        self.base.made.off(out, at, h.pitch);
    }

    /// Ends those whose time comes before a sample.
    fn times(&mut self, mode: usize, long: f64, hold: bool, to: usize, out: &mut Vec<NoteEvent>) {
        while let Some(i) = self.held.iter().position(|h| {
            let over = long - h.age < to as f64;
            match mode {
                0 => h.up && !hold,
                1 => over || (h.up && !hold),
                2 => over && h.up && !hold,
                _ => over,
            }
        }) {
            let at = (long - self.held[i].age).clamp(0.0, (to.max(1) - 1) as f64) as usize;
            self.end(i, if mode == 0 { 0 } else { at }, out);
        }
    }
}

impl Processor for Tool {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        let stopped = match self.base.begin(cx, g(P::on) > 0.5, out) {
            Turn::Bypassed { now } => {
                if now {
                    self.held.clear();
                }
                return;
            }
            Turn::Work { stopped } => stopped,
        };
        let hold = g(P::hold) > 0.5 && !stopped;
        let (mode, long) = (g(P::length) as usize, (g(P::steps) / cx.per_sample).max(1.0));
        for e in cx.notes {
            self.times(mode, long, hold, e.at, out);
            if self.base.ends_through(e, out) {
                continue;
            }
            if e.vel == 0.0 {
                while let Some(i) = self.held.iter().position(|h| h.key == e.pitch && !h.up) {
                    let h = &mut self.held[i];
                    let wait = hold || mode == 3 || (mode == 2 && h.age + (e.at as f64) < long);
                    if wait {
                        h.up = true;
                    } else {
                        self.end(i, e.at, out);
                    }
                }
                continue;
            }
            let inside = (g(P::low)..=g(P::high)).contains(&(e.pitch as f64)) && (g(P::vel_low)..=g(P::vel_high)).contains(&e.vel);
            if !inside {
                if g(P::outside) < 0.5 {
                    self.base.pass(e, out);
                }
                continue;
            }
            if hold && self.held.iter().all(|h| h.up) {
                while !self.held.is_empty() {
                    self.end(0, e.at, out);
                }
            }
            while let Some(i) = self.held.iter().position(|h| h.key == e.pitch) {
                self.end(i, e.at, out);
            }
            let pitch = e.pitch as i32 + g(P::transpose) as i32 + 12 * g(P::octave) as i32;
            if self.held.len() >= (g(P::limit) as usize).min(MOST) {
                let worst = match g(P::keep) as usize {
                    0 => Some(0),
                    1 => (0..self.held.len()).max_by_key(|&i| self.held[i].pitch).filter(|&i| self.held[i].pitch > pitch),
                    _ => (0..self.held.len()).min_by_key(|&i| self.held[i].pitch).filter(|&i| self.held[i].pitch < pitch),
                };
                let Some(worst) = worst else { continue };
                self.end(worst, e.at, out);
            }
            self.base.made.on(out, e.at, pitch, (e.vel * g(P::vel_scale) + g(P::vel_add)).clamp(0.01, 1.0));
            self.held.push(Held { key: e.pitch, pitch, age: -(e.at as f64), up: false });
        }
        self.times(mode, long, hold, BLOCK, out);
        self.held.iter_mut().for_each(|h| h.age += BLOCK as f64);
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
    }
}

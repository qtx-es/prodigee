use super::{Base, Later, Pulse, Queue, Turn, dice};
use crate::catalog::{Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{BLOCK, Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    on: choice("On", "Chance", SWITCH, 1),
    play: lin("Play", "Chance", 0.0, 1.0, 1.0, ""),
    turns: whole("Every", "Turns", 1.0, 8.0, 1.0, ""),
    t1: choice("1", "Turns", SWITCH, 1),
    t2: choice("2", "Turns", SWITCH, 0),
    t3: choice("3", "Turns", SWITCH, 0),
    t4: choice("4", "Turns", SWITCH, 0),
    t5: choice("5", "Turns", SWITCH, 0),
    t6: choice("6", "Turns", SWITCH, 0),
    t7: choice("7", "Turns", SWITCH, 0),
    t8: choice("8", "Turns", SWITCH, 0),
    pitch: lin("Chance", "Pitch", 0.0, 1.0, 0.0, ""),
    pitch_to: choice("To", "Pitch", &["octave up", "octaves", "fifths and octaves", "semitones"], 0),
    pitch_range: whole("Range", "Pitch", 1.0, 24.0, 12.0, "st"),
    velocity: lin("Velocity", "Human", 0.0, 1.0, 0.0, ""),
    late: lin("Late", "Human", 0.0, 60.0, 0.0, "ms"),
    length: lin("Length", "Human", 0.0, 1.0, 0.0, ""),
    each: choice("Dice", "Chance", &["always the same", "new each time"], 0),
    seed: whole("Seed", "Chance", 1.0, 999.0, 1.0, ""),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Human", group: "Human", params: "velocity=0.25 late=12 length=0.2" },
    Preset { name: "Drunk", group: "Human", params: "velocity=0.45 late=38 length=0.4" },
    Preset { name: "Sometimes", group: "Chance", params: "play=0.6 velocity=0.3" },
    Preset { name: "Ghosts", group: "Chance", params: "play=0.75 velocity=0.8" },
    Preset { name: "Octave jumps", group: "Chance", params: "pitch=0.3 pitch_to=octaves velocity=0.2" },
    Preset { name: "One of two", group: "Turns", params: "turns=2" },
    Preset { name: "Three of four", group: "Turns", params: "turns=4 t2=on t3=on" },
];

pub static SPEC: Spec = Spec {
    kind: "chance",
    title: "Chance",
    about: "Before an instrument: leaves to chance which notes play and how. `play` is the part of the notes that sound; `turns` counts the notes and only plays those whose turn t1…t8 is on. `pitch` is how many jump to another pitch. `velocity`, `late` and `length` make it less exact, as a person would. The same place of the song always has the same dice, so what is exported is what was heard; `seed` gives others, and `each` new makes them change in each pass. Connect chance.notes -> instrument.notes; the track of the instrument goes through it by itself.",
    color: [104, 66, 88],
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
    build: |_| Box::new(Chance { base: Base::default(), pulse: Pulse::default(), held: Vec::with_capacity(64), later: Queue::new(256), count: 0, throws: 0 }),
};

struct Held {
    key: u8,
    pitch: i32,
    /// Samples that it starts late, and that it ends late.
    ends: f64,
}

struct Chance {
    base: Base,
    pulse: Pulse,
    held: Vec<Held>,
    later: Queue,
    /// Notes that came since the song started.
    count: usize,
    throws: i64,
}

impl Chance {
    fn end(&mut self, key: u8, at: usize) {
        while let Some(i) = self.held.iter().position(|h| h.key == key) {
            let h = self.held.swap_remove(i);
            // never before it starts
            let start = self.later.0.iter().filter(|l| l.key == key && l.vel > 0.0).map(|l| l.left + 1.0).fold(0.0, f64::max);
            self.later.push(Later { left: (at as f64 + h.ends).max(start), pitch: h.pitch, vel: 0.0, key });
        }
    }
}

impl Processor for Chance {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        match self.base.begin(cx, g(P::on) > 0.5, out) {
            Turn::Bypassed { now } => {
                if now {
                    self.held.clear();
                    self.later.0.clear();
                }
                return;
            }
            Turn::Work { stopped: true } => self.count = 0,
            Turn::Work { .. } => {}
        }
        let samples = |ms: f64| ms / 1000.0 * cx.sr;
        for i in 0..=cx.notes.len() {
            let event = cx.notes.get(i);
            while let Some((at, l)) = self.later.due(event.map_or(BLOCK, |e| e.at)) {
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
            self.end(e.pitch, e.at);
            if e.vel == 0.0 || self.held.len() == self.held.capacity() || self.later.room() < 2 * (self.held.len() + 1) {
                continue;
            }
            self.count += 1;
            self.throws += 1;
            let place = if cx.playing && g(P::each) < 0.5 { (self.pulse.time(cx, e.at) * 64.0).round() as i64 } else { self.throws };
            let mut n = 0;
            let mut throw = || {
                n += 1;
                dice([place, e.pitch as i64 + 1000 * g(P::seed) as i64, n])
            };
            let (plays, jumps, which, soft, late, short) = (throw(), throw(), throw(), throw(), throw(), throw());
            let turn = (self.count - 1) % g(P::turns) as usize;
            if plays >= g(P::play) || (g(P::turns) > 1.5 && p[P::t1 as usize + turn] < 0.5) {
                continue;
            }
            let range = g(P::pitch_range) as i32;
            let jump = |list: &[i32]| list[((which * list.len() as f64) as usize).min(list.len() - 1)];
            let by = if jumps >= g(P::pitch) {
                0
            } else {
                match g(P::pitch_to) as usize {
                    0 => 12,
                    1 => jump(&[12, -12]),
                    2 => jump(&[7, 12, 19, -12, -5]),
                    _ => {
                        let by = (which * (2 * range) as f64) as i32 - range;
                        if by >= 0 { by + 1 } else { by }
                    }
                }
            };
            let pitch = e.pitch as i32 + by;
            let wait = samples(late * g(P::late));
            let vel = e.vel * (1.0 - soft * g(P::velocity));
            self.held.push(Held { key: e.pitch, pitch, ends: wait + samples(short * g(P::length) * 200.0) });
            self.later.push(Later { left: e.at as f64 + wait, pitch, vel, key: e.pitch });
        }
        self.later.next();
        self.pulse.next(cx);
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
    }
}

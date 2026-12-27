use super::{Base, LENGTHS, Later, Pulse, Queue, RATES, Turn, dice};
use crate::catalog::{Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{BLOCK, Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];
/// Values that each lane has, and the first of them among the parameters.
pub const STEPS: usize = 16;
pub const LANES: usize = 4;
pub const FIRST: usize = P::n1 as usize;

crate::params! {
    on: choice("On", "Lanes", SWITCH, 1),
    rate: choice("Rate", "Lanes", RATES, 4),
    shuffle: lin("Shuffle", "Lanes", 0.0, 1.0, 0.0, ""),
    start: choice("Start", "Lanes", &["keys", "song"], 0),
    n_len: whole("Move", "How many steps", 1.0, 16.0, 16.0, ""),
    v_len: whole("Velocity", "How many steps", 1.0, 16.0, 16.0, ""),
    g_len: whole("Length", "How many steps", 1.0, 16.0, 16.0, ""),
    c_len: whole("Chance", "How many steps", 1.0, 16.0, 16.0, ""),
    n1: whole("1", "Move", -24.0, 24.0, 0.0, "st"),
    n2: whole("2", "Move", -24.0, 24.0, 0.0, "st"),
    n3: whole("3", "Move", -24.0, 24.0, 0.0, "st"),
    n4: whole("4", "Move", -24.0, 24.0, 0.0, "st"),
    n5: whole("5", "Move", -24.0, 24.0, 0.0, "st"),
    n6: whole("6", "Move", -24.0, 24.0, 0.0, "st"),
    n7: whole("7", "Move", -24.0, 24.0, 0.0, "st"),
    n8: whole("8", "Move", -24.0, 24.0, 0.0, "st"),
    n9: whole("9", "Move", -24.0, 24.0, 0.0, "st"),
    n10: whole("10", "Move", -24.0, 24.0, 0.0, "st"),
    n11: whole("11", "Move", -24.0, 24.0, 0.0, "st"),
    n12: whole("12", "Move", -24.0, 24.0, 0.0, "st"),
    n13: whole("13", "Move", -24.0, 24.0, 0.0, "st"),
    n14: whole("14", "Move", -24.0, 24.0, 0.0, "st"),
    n15: whole("15", "Move", -24.0, 24.0, 0.0, "st"),
    n16: whole("16", "Move", -24.0, 24.0, 0.0, "st"),
    v1: lin("1", "Velocity", 0.0, 1.0, 0.8, ""),
    v2: lin("2", "Velocity", 0.0, 1.0, 0.8, ""),
    v3: lin("3", "Velocity", 0.0, 1.0, 0.8, ""),
    v4: lin("4", "Velocity", 0.0, 1.0, 0.8, ""),
    v5: lin("5", "Velocity", 0.0, 1.0, 0.8, ""),
    v6: lin("6", "Velocity", 0.0, 1.0, 0.8, ""),
    v7: lin("7", "Velocity", 0.0, 1.0, 0.8, ""),
    v8: lin("8", "Velocity", 0.0, 1.0, 0.8, ""),
    v9: lin("9", "Velocity", 0.0, 1.0, 0.8, ""),
    v10: lin("10", "Velocity", 0.0, 1.0, 0.8, ""),
    v11: lin("11", "Velocity", 0.0, 1.0, 0.8, ""),
    v12: lin("12", "Velocity", 0.0, 1.0, 0.8, ""),
    v13: lin("13", "Velocity", 0.0, 1.0, 0.8, ""),
    v14: lin("14", "Velocity", 0.0, 1.0, 0.8, ""),
    v15: lin("15", "Velocity", 0.0, 1.0, 0.8, ""),
    v16: lin("16", "Velocity", 0.0, 1.0, 0.8, ""),
    g1: lin("1", "Length", 0.0, 2.0, 0.6, "x"),
    g2: lin("2", "Length", 0.0, 2.0, 0.6, "x"),
    g3: lin("3", "Length", 0.0, 2.0, 0.6, "x"),
    g4: lin("4", "Length", 0.0, 2.0, 0.6, "x"),
    g5: lin("5", "Length", 0.0, 2.0, 0.6, "x"),
    g6: lin("6", "Length", 0.0, 2.0, 0.6, "x"),
    g7: lin("7", "Length", 0.0, 2.0, 0.6, "x"),
    g8: lin("8", "Length", 0.0, 2.0, 0.6, "x"),
    g9: lin("9", "Length", 0.0, 2.0, 0.6, "x"),
    g10: lin("10", "Length", 0.0, 2.0, 0.6, "x"),
    g11: lin("11", "Length", 0.0, 2.0, 0.6, "x"),
    g12: lin("12", "Length", 0.0, 2.0, 0.6, "x"),
    g13: lin("13", "Length", 0.0, 2.0, 0.6, "x"),
    g14: lin("14", "Length", 0.0, 2.0, 0.6, "x"),
    g15: lin("15", "Length", 0.0, 2.0, 0.6, "x"),
    g16: lin("16", "Length", 0.0, 2.0, 0.6, "x"),
    c1: lin("1", "Chance", 0.0, 1.0, 1.0, ""),
    c2: lin("2", "Chance", 0.0, 1.0, 1.0, ""),
    c3: lin("3", "Chance", 0.0, 1.0, 1.0, ""),
    c4: lin("4", "Chance", 0.0, 1.0, 1.0, ""),
    c5: lin("5", "Chance", 0.0, 1.0, 1.0, ""),
    c6: lin("6", "Chance", 0.0, 1.0, 1.0, ""),
    c7: lin("7", "Chance", 0.0, 1.0, 1.0, ""),
    c8: lin("8", "Chance", 0.0, 1.0, 1.0, ""),
    c9: lin("9", "Chance", 0.0, 1.0, 1.0, ""),
    c10: lin("10", "Chance", 0.0, 1.0, 1.0, ""),
    c11: lin("11", "Chance", 0.0, 1.0, 1.0, ""),
    c12: lin("12", "Chance", 0.0, 1.0, 1.0, ""),
    c13: lin("13", "Chance", 0.0, 1.0, 1.0, ""),
    c14: lin("14", "Chance", 0.0, 1.0, 1.0, ""),
    c15: lin("15", "Chance", 0.0, 1.0, 1.0, ""),
    c16: lin("16", "Chance", 0.0, 1.0, 1.0, ""),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Three against four", group: "Lanes", params: "n_len=3 n2=7 n3=12 v_len=4 v1=1 v2=0.5 v3=0.7 v4=0.5" },
    Preset { name: "Five and seven", group: "Lanes", params: "n_len=5 n2=3 n3=7 n4=10 n5=12 v_len=7 v1=1 v2=0.4 v3=0.6 v4=0.9 v5=0.4 v6=0.7 v7=0.5 g_len=3 g1=0.4 g2=0.9 g3=0.3" },
    Preset { name: "Acid line", group: "Lines", params: "n_len=16 n3=12 n4=0 n6=3 n8=12 n11=-2 n12=10 n15=12 v_len=5 v1=1 v2=0.6 v3=0.8 v4=0.5 v5=0.9 g_len=8 g2=1.1 g4=0 g6=1.1 g7=0.3" },
    Preset { name: "Broken gate", group: "Lines", params: "g_len=11 g2=0 g3=0.3 g5=0 g6=1.4 g8=0 g9=0.3 g11=0 v_len=3 v1=1 v2=0.6 v3=0.75" },
    Preset { name: "Rain", group: "Chance", params: "rate=1/32 n_len=7 n2=12 n3=7 n4=19 n5=24 n6=12 n7=3 c_len=5 c1=0.9 c2=0.3 c3=0.5 c4=0.2 c5=0.6 v_len=4 v1=0.8 v2=0.4 v3=0.6 v4=0.3" },
];

pub static SPEC: Spec = Spec {
    kind: "lanes",
    title: "Lanes",
    about: "Before an instrument: repeats what is held in steps, with four lanes that turn by themselves: how many semitones each note moves (n1…n16), its velocity (v1…), its length (g1…, in steps, 0 is a rest and 1 or more ties it) and its chance (c1…). Each lane has its own number of steps (n_len, v_len, g_len, c_len): lanes of 3, 5 or 7 against each other give lines that take long to repeat. Connect lanes.notes -> instrument.notes.",
    color: [58, 82, 104],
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
    build: |_| Box::new(Lanes { base: Base::default(), pulse: Pulse::default(), held: Vec::with_capacity(32), later: Queue::new(256), first: None, step: 0 }),
};

struct Lanes {
    base: Base,
    pulse: Pulse,
    /// Keys and how hard they were pressed.
    held: Vec<(u8, f64)>,
    later: Queue,
    /// The beat of the first key.
    first: Option<i64>,
    step: i64,
}

impl Processor for Lanes {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        match self.base.begin(cx, g(P::on) > 0.5, out) {
            Turn::Bypassed { now } => {
                if now {
                    self.held.clear();
                    self.later.0.clear();
                    self.first = None;
                }
                return;
            }
            Turn::Work { stopped: true } => self.first = None,
            Turn::Work { .. } => {}
        }
        let rate = LENGTHS[g(P::rate) as usize];
        let samples = rate / cx.per_sample;
        let mut next = 0;
        for at in 0..BLOCK {
            while let Some(e) = cx.notes.get(next).filter(|e| e.at <= at) {
                next += 1;
                if self.base.ends_through(e, out) {
                    continue;
                }
                self.held.retain(|h| h.0 != e.pitch);
                if e.vel > 0.0 && self.held.len() < self.held.capacity() {
                    if self.held.is_empty() {
                        self.first = None;
                        if !cx.playing {
                            self.pulse.restart(cx, at);
                        }
                    }
                    self.held.push((e.pitch, e.vel));
                }
            }
            while let Some((_, l)) = self.later.due(at + 1) {
                self.base.made.off(out, at, l.pitch);
            }
            let Some(beat) = self.pulse.tick(cx, at, rate, g(P::shuffle)) else { continue };
            if self.held.is_empty() {
                continue;
            }
            let first = if g(P::start) > 0.5 && cx.playing { 0 } else { *self.first.get_or_insert(beat) };
            let step = beat - first;
            self.step = step;
            let lane = |n: usize| p[FIRST + n * STEPS + step.rem_euclid(p[P::n_len as usize + n] as i64) as usize];
            let long = lane(2);
            if long <= 0.0 || dice([beat, 77, 0]) >= lane(3) {
                continue;
            }
            for &(key, vel) in &self.held {
                let pitch = key as i32 + lane(0) as i32;
                if self.later.room() == 0 {
                    break;
                }
                self.base.made.on(out, at, pitch, vel * lane(1) / 0.8);
                self.later.push(Later { left: at as f64 + (long * samples).max(8.0), pitch, vel: 0.0, key });
            }
        }
        self.later.next();
        self.pulse.next(cx);
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
        said[16] = self.step as f64;
    }
}

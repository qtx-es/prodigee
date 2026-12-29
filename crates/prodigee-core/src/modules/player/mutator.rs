use super::chords::{climb, inside, scaled};
use super::{Base, Later, Pulse, Queue, Turn, dice};
use crate::catalog::{KEYS, Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

/// Those with a name, without the custom one.
const NAMED: &[&str] = &["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "harmonic minor", "melodic minor", "spanish", "major pentatonic", "minor pentatonic", "blues", "whole tone", "chromatic"];
/// How long what repeats is, in steps.
const LONGS: &[&str] = &["1/2", "1 bar", "2 bars", "4 bars"];
const BACK: &[&str] = &["never", "2 turns", "4 turns", "8 turns", "16 turns"];

crate::params! {
    on: choice("On", "Change", SWITCH, 1),
    change: lin("How much", "Change", 0.0, 1.0, 0.3, ""),
    long: choice("Each", "Change", LONGS, 1),
    back: choice("Goes back", "Change", BACK, 3),
    dice: whole("Another one", "Change", 0.0, 99.0, 0.0, ""),
    firm: lin("Firm beats", "Change", 0.0, 1.0, 0.5, ""),
    pitch: lin("Pitch", "What changes", 0.0, 1.0, 0.6, ""),
    octave: lin("Octave", "What changes", 0.0, 1.0, 0.2, ""),
    rest: lin("Rests", "What changes", 0.0, 1.0, 0.3, ""),
    more: lin("More notes", "What changes", 0.0, 1.0, 0.3, ""),
    twice: lin("Repeats", "What changes", 0.0, 1.0, 0.2, ""),
    vel: lin("Velocity", "What changes", 0.0, 1.0, 0.5, ""),
    key: choice("Key", "Notes", &KEYS, 0),
    scale: choice("Scale", "Notes", NAMED, 14),
    far: whole("Goes as far as", "Notes", 1.0, 14.0, 4.0, ""),
}

const PRESETS: &[Preset] = &[
    Preset { name: "It slowly forgets", group: "Lines", params: "" },
    Preset { name: "Hardly", group: "Lines", params: "change=0.12 octave=0 twice=0.1 back=4_turns" },
    Preset { name: "It never comes back", group: "Lines", params: "change=0.35 back=never far=9" },
    Preset { name: "A drummer who is bored", group: "Drums", params: "pitch=0 octave=0 rest=0.2 more=0.6 twice=0.5 vel=0.8 firm=0.9 back=4_turns" },
    Preset { name: "All at once", group: "Lines", params: "change=0.8 long=1/2 back=2_turns" },
];

pub static SPEC: Spec = Spec {
    kind: "mutator",
    title: "Second Thoughts",
    about: "Before an instrument: what repeats in the clip changes a bit more in each turn, and then goes back to how it was. Each turn (`long`) keeps the changes of the one before and adds some: a note that goes up or down in the scale, another octave, a rest, one more note, one that repeats, another velocity; the group What changes says how much of each. `firm` keeps those of the beat as they are. The same place of the song always changes in the same way, and `dice` gives another way. With the song stopped it lets everything pass as it is. With drums leave `pitch` and `octave` at 0.",
    color: [92, 50, 78],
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
    build: |_| Box::new(Mutator { base: Base::default(), pulse: Pulse::default(), later: Queue::new(96), made: Vec::with_capacity(64), turn: 0 }),
};

struct Mutator {
    base: Base,
    pulse: Pulse,
    later: Queue,
    /// Which note each key gave.
    made: Vec<(u8, i32)>,
    /// For the screen: how many changes away it is.
    turn: i64,
}

/// What a note has become.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Became {
    /// Places in the scale.
    pub moved: i32,
    pub octave: i32,
    pub gone: bool,
    pub twice: bool,
    pub more: bool,
    pub louder: f64,
}

/// How the note of a step is after some turns.
pub fn becomes(p: &[f64], step: i64, pitch: u8, turns: i64) -> Became {
    let g = |i: P| p[i as usize];
    let mut is = Became { louder: 1.0, ..Default::default() };
    let firm = if step % 4 == 0 { 1.0 - g(P::firm) } else { 1.0 };
    let far = g(P::far) as i32;
    let amounts = [g(P::pitch), g(P::octave), g(P::rest), g(P::more), g(P::twice), g(P::vel)];
    let all: f64 = amounts.iter().sum();
    if all <= 0.0 {
        return is;
    }
    for turn in 1..=turns.min(64) {
        let throw = |n: i64| dice([turn * 97 + n, step * 131 + pitch as i64, g(P::dice) as i64 + 11]);
        if throw(0) >= g(P::change).powf(1.3) * firm {
            continue;
        }
        let mut which = throw(1) * all;
        let kind = amounts.iter().position(|a| { which -= a; which < 0.0 }).unwrap_or(5);
        match kind {
            0 => is.moved = (is.moved + if throw(2) < 0.5 { -1 } else { 1 } * (1 + (throw(3) * 2.5) as i32)).clamp(-far, far),
            1 => is.octave = if is.octave != 0 { 0 } else if throw(2) < 0.4 { -1 } else { 1 },
            2 => is.gone = !is.gone,
            3 => is.more = !is.more,
            4 => is.twice = !is.twice,
            _ => is.louder = 0.45 + throw(2) * 0.8,
        }
    }
    is
}

/// The pitch that it has now.
pub fn pitch(mask: u16, from: u8, is: &Became) -> i32 {
    let mut pitch = from as i32;
    for _ in 0..is.moved.abs() {
        pitch += is.moved.signum();
        while !inside(mask, pitch) {
            pitch += is.moved.signum();
        }
    }
    pitch + 12 * is.octave
}

impl Processor for Mutator {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        match self.base.begin(cx, g(P::on) > 0.5, out) {
            Turn::Bypassed { now } => {
                if now {
                    self.made.clear();
                    self.later.0.clear();
                }
                self.turn = 0;
                return;
            }
            Turn::Work { stopped } => if stopped {
                self.turn = 0;
            },
        }
        let long = [8.0, 16.0, 32.0, 64.0][g(P::long) as usize];
        let back = [i64::MAX, 2, 4, 8, 16][g(P::back) as usize];
        let turns = |time: f64| if cx.playing { ((time + 0.05) / long).floor() as i64 % back } else { 0 };
        self.turn = turns(self.pulse.time(cx, 0)).max(0);
        let one = 1.0 / cx.per_sample;
        let mask = scaled(g(P::scale) as usize, g(P::key) as u32);
        for i in 0..=cx.notes.len() {
            let event = cx.notes.get(i);
            while let Some((at, l)) = self.later.due(event.map_or(crate::engine::BLOCK, |e| e.at)) {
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
            while let Some(i) = self.made.iter().position(|m| m.0 == e.pitch) {
                let (_, pitch) = self.made.swap_remove(i);
                self.base.made.off(out, e.at, pitch);
            }
            if e.vel == 0.0 || self.made.len() == self.made.capacity() {
                continue;
            }
            let time = self.pulse.time(cx, e.at);
            let step = (time.rem_euclid(long)).round() as i64 % long as i64;
            let is = becomes(p, step, e.pitch, turns(time).max(0));
            if is.gone {
                continue;
            }
            let pitch = pitch(mask, e.pitch, &is);
            let vel = (e.vel * is.louder).clamp(0.05, 1.0);
            self.base.made.on(out, e.at, pitch, vel);
            self.made.push((e.pitch, pitch));
            // what is added is short, and has its own end
            let mut add = |after: f64, pitch: i32, vel: f64| {
                // nor does it go into the next turn, that may be the first again
                if self.later.room() >= 2 && (step as f64) + after < long {
                    let from = e.at as f64 + after * one;
                    self.later.push(Later { left: from, pitch, vel, key: 0 });
                    self.later.push(Later { left: from + 0.4 * one, pitch, vel: 0.0, key: 0 });
                }
            };
            if is.twice {
                add(0.5, pitch, vel * 0.75);
            }
            if is.more {
                let other = if g(P::pitch) > 0.0 { climb(mask, pitch, 2) } else { pitch };
                add(1.0, other, vel * 0.6);
            }
        }
        self.later.next();
        self.pulse.next(cx);
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
        said[16] = self.turn as f64;
    }
}

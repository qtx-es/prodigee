use super::chords::{climb, inside, scaled};
use super::{Alone, LENGTHS, Later, PLAYS, Pace, RATES};
use crate::catalog::{KEYS, PITCH, Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

/// Those with a name, without the custom one.
const NAMED: &[&str] = &["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "harmonic minor", "melodic minor", "spanish", "major pentatonic", "minor pentatonic", "blues", "whole tone", "chromatic"];
pub const MINDS: usize = 4;
const WAYS: &[&str] = &["any", "up", "down", "wanders", "stays", "up and down", "far apart"];

crate::params! {
    on: choice("On", "All", SWITCH, 1),
    plays: choice("Plays", "All", PLAYS, 0),
    key: choice("Key", "All", &KEYS, 0),
    scale: choice("Scale", "All", NAMED, 11),
    held: choice("Only what is held", "All", SWITCH, 0),
    shuffle: lin("Shuffle", "All", 0.0, 1.0, 0.0, ""),
    human: lin("Human", "All", 0.0, 1.0, 0.2, ""),
    dice: whole("Another one", "All", 0.0, 99.0, 0.0, ""),
    m1_on: choice("On", "Mind 1", SWITCH, 1),
    m1_rate: choice("Step", "Mind 1", RATES, 7),
    m1_steps: whole("Steps", "Mind 1", 1.0, 32.0, 8.0, ""),
    m1_hits: whole("Hits", "Mind 1", 0.0, 32.0, 5.0, ""),
    m1_turn: whole("Turned", "Mind 1", 0.0, 31.0, 0.0, ""),
    m1_way: choice("Goes", "Mind 1", WAYS, 3),
    m1_low: whole("From", "Mind 1", 12.0, 108.0, 60.0, PITCH),
    m1_range: whole("Notes", "Mind 1", 1.0, 24.0, 8.0, ""),
    m1_again: whole("Repeats each", "Mind 1", 0.0, 32.0, 0.0, ""),
    m1_chance: lin("Chance", "Mind 1", 0.0, 1.0, 1.0, ""),
    m1_vel: lin("Velocity", "Mind 1", 0.05, 1.0, 0.75, ""),
    m1_gate: lin("Gate", "Mind 1", 0.05, 4.0, 0.7, "x"),
    m2_on: choice("On", "Mind 2", SWITCH, 1),
    m2_rate: choice("Step", "Mind 2", RATES, 4),
    m2_steps: whole("Steps", "Mind 2", 1.0, 32.0, 16.0, ""),
    m2_hits: whole("Hits", "Mind 2", 0.0, 32.0, 7.0, ""),
    m2_turn: whole("Turned", "Mind 2", 0.0, 31.0, 2.0, ""),
    m2_way: choice("Goes", "Mind 2", WAYS, 0),
    m2_low: whole("From", "Mind 2", 12.0, 108.0, 72.0, PITCH),
    m2_range: whole("Notes", "Mind 2", 1.0, 24.0, 8.0, ""),
    m2_again: whole("Repeats each", "Mind 2", 0.0, 32.0, 0.0, ""),
    m2_chance: lin("Chance", "Mind 2", 0.0, 1.0, 1.0, ""),
    m2_vel: lin("Velocity", "Mind 2", 0.05, 1.0, 0.6, ""),
    m2_gate: lin("Gate", "Mind 2", 0.05, 4.0, 0.7, "x"),
    m3_on: choice("On", "Mind 3", SWITCH, 0),
    m3_rate: choice("Step", "Mind 3", RATES, 10),
    m3_steps: whole("Steps", "Mind 3", 1.0, 32.0, 4.0, ""),
    m3_hits: whole("Hits", "Mind 3", 0.0, 32.0, 4.0, ""),
    m3_turn: whole("Turned", "Mind 3", 0.0, 31.0, 0.0, ""),
    m3_way: choice("Goes", "Mind 3", WAYS, 4),
    m3_low: whole("From", "Mind 3", 12.0, 108.0, 36.0, PITCH),
    m3_range: whole("Notes", "Mind 3", 1.0, 24.0, 1.0, ""),
    m3_again: whole("Repeats each", "Mind 3", 0.0, 32.0, 0.0, ""),
    m3_chance: lin("Chance", "Mind 3", 0.0, 1.0, 1.0, ""),
    m3_vel: lin("Velocity", "Mind 3", 0.05, 1.0, 0.85, ""),
    m3_gate: lin("Gate", "Mind 3", 0.05, 4.0, 0.7, "x"),
    m4_on: choice("On", "Mind 4", SWITCH, 0),
    m4_rate: choice("Step", "Mind 4", RATES, 5),
    m4_steps: whole("Steps", "Mind 4", 1.0, 32.0, 12.0, ""),
    m4_hits: whole("Hits", "Mind 4", 0.0, 32.0, 5.0, ""),
    m4_turn: whole("Turned", "Mind 4", 0.0, 31.0, 1.0, ""),
    m4_way: choice("Goes", "Mind 4", WAYS, 1),
    m4_low: whole("From", "Mind 4", 12.0, 108.0, 84.0, PITCH),
    m4_range: whole("Notes", "Mind 4", 1.0, 24.0, 5.0, ""),
    m4_again: whole("Repeats each", "Mind 4", 0.0, 32.0, 0.0, ""),
    m4_chance: lin("Chance", "Mind 4", 0.0, 1.0, 1.0, ""),
    m4_vel: lin("Velocity", "Mind 4", 0.05, 1.0, 0.5, ""),
    m4_gate: lin("Gate", "Mind 4", 0.05, 4.0, 0.7, "x"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Two that talk", group: "Generators", params: "" },
    Preset { name: "The four of them", group: "Generators", params: "m3_on=on m4_on=on m1_again=8 m2_again=16" },
    Preset { name: "Rain on tin", group: "Generators", params: "scale=major_pentatonic m1_rate=1/16 m1_steps=16 m1_hits=9 m1_chance=0.6 m1_low=72 m2_low=84 m2_chance=0.5 m4_on=on m4_chance=0.4 human=0.6" },
    Preset { name: "Wheels of a clock", group: "Generators", params: "human=0 m1_rate=1/16 m1_steps=5 m1_hits=2 m1_way=up m1_again=5 m2_rate=1/16 m2_steps=7 m2_hits=3 m2_way=down m2_again=7 m3_on=on m3_rate=1/8 m3_steps=9 m3_hits=4 m3_low=48 m3_range=3 m3_again=9 m4_on=on m4_rate=1/16 m4_steps=11 m4_hits=3 m4_again=11" },
    Preset { name: "Long thoughts", group: "Generators", params: "scale=dorian m1_rate=1/2 m1_steps=4 m1_hits=3 m1_gate=1.8 m2_rate=1/4. m2_steps=5 m2_hits=3 m2_gate=2 m2_low=67 m3_on=on m3_rate=1_bar m3_steps=2 m3_hits=2 m3_gate=1 m3_low=40 m3_range=3 m3_way=wanders" },
];

pub static SPEC: Spec = Spec {
    kind: "four_minds",
    title: "Four Minds",
    about: "Before an instrument: four generators of notes at once, each at its own pace. A mind spreads its `hits` as evenly as it can among its `steps`, turned as `turn` says, and `way` is how it chooses the notes of the scale from `low` up. With `again` it repeats itself after that many hits, and at 0 it never does. `chance` is how many of its hits sound. With `held` it only uses the notes of the chord that is held, so put `plays` while a key is held. The same place of the song always gives the same, and `dice` gives another.",
    color: [46, 82, 80],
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
    build: |_| Box::new(FourMinds { alone: Alone::new(), shown: [0; MINDS] }),
};

const FIRST: usize = P::m1_on as usize;
const EACH: usize = P::m2_on as usize - FIRST;

/// Whether a step of a mind is one of its hits, which of them it is, and how
/// many it has.
pub fn hit(p: &[f64], mind: usize, step: i64) -> Option<i64> {
    let q = &p[FIRST + EACH * mind..];
    let steps = q[2] as i64;
    let hits = (q[3] as i64).min(steps);
    let at = (step + q[4] as i64).rem_euclid(steps);
    // as evenly as it can be: one each time that the line goes over a whole one
    let before = |x: i64| (x * hits).div_euclid(steps);
    (hits > 0 && (at * hits) % steps < hits).then(|| (step + q[4] as i64).div_euclid(steps) * hits + before(at))
}

/// The pitch of a hit.
fn pitch(p: &[f64], mind: usize, count: i64, chord: &[u8], up: i32) -> i32 {
    let g = |i: P| p[i as usize];
    let q = &p[FIRST + EACH * mind..];
    let again = q[8] as i64;
    let n = if again > 0 { count.rem_euclid(again) } else { count };
    let range = q[7] as i64;
    let throw = |n: i64| super::dice([n, mind as i64 * 17 + 3, g(P::dice) as i64 * 31 + 5]);
    let place = match q[5] as usize {
        0 => (throw(n) * range as f64) as i64,
        1 => n.rem_euclid(range),
        2 => range - 1 - n.rem_euclid(range),
        3 => {
            // the sum of the last steps: near the one before, and never far
            let from = if again > 0 { 0 } else { n - 24 };
            let sum = (from..=n).fold(range as f64 / 2.0, |x, k| {
                let to = x + (throw(k) - 0.5) * 4.6;
                if to < 0.0 { -to } else if to > range as f64 - 0.01 { 2.0 * range as f64 - 0.02 - to } else { to }
            });
            sum.clamp(0.0, range as f64 - 1.0) as i64
        }
        4 => 0,
        5 => {
            let round = (2 * range - 2).max(1);
            let i = n.rem_euclid(round);
            if i < range { i } else { round - i }
        }
        _ => if n % 2 == 0 { (throw(n) * range as f64 * 0.35) as i64 } else { range - 1 - (throw(n) * range as f64 * 0.35) as i64 },
    } as usize;
    let mut mask = scaled(g(P::scale) as usize, g(P::key) as u32);
    if g(P::held) > 0.5 && !chord.is_empty() {
        mask = chord.iter().fold(0, |m, k| m | 1 << (k % 12));
    }
    let low = q[6] as i32 + up;
    let first = (low..low + 12).find(|x| inside(mask, *x)).unwrap_or(low);
    climb(mask, first, place)
}

struct FourMinds {
    alone: Alone,
    /// The step of each mind, from 1.
    shown: [usize; MINDS],
}

impl Processor for FourMinds {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        let paces: [Pace; MINDS] = std::array::from_fn(|k| {
            let q = &p[FIRST + EACH * k..];
            Pace { rate: LENGTHS[q[1] as usize], shuffle: g(P::shuffle), length: q[2] as i64 }
        });
        let shown = &mut self.shown;
        self.alone.lanes(cx, g(P::on) > 0.5, g(P::plays) > 0.5, &paces, out, |now, base, later, out| {
            let q = &p[FIRST + EACH * now.lane..];
            if q[0] < 0.5 {
                shown[now.lane] = 0;
                return;
            }
            shown[now.lane] = now.step.rem_euclid(q[2] as i64) as usize + 1;
            let Some(count) = hit(p, now.lane, now.step) else { return };
            let throw = |n: i64| super::dice([now.step * 5 + n, now.lane as i64 + 40, g(P::dice) as i64 + 9]);
            if throw(0) >= q[9] || later.room() < 2 {
                return;
            }
            // a key that is held moves them, unless it is a chord to choose from
            let up = now.key.filter(|_| g(P::held) < 0.5).map_or(0, |k| (k as i32 - 60).clamp(-24, 24));
            let pitch = pitch(p, now.lane, count, &now.held[..now.many], up);
            let vel = q[10] * (1.0 + (throw(1) - 0.5) * 0.7 * g(P::human));
            let from = now.at as f64 + throw(2) * g(P::human) * 0.02 * cx.sr;
            if from < now.at as f64 + 1.0 {
                base.made.on(out, now.at, pitch, vel);
            } else {
                later.push(Later { left: from, pitch, vel, key: 0 });
            }
            later.push(Later { left: from + (paces[now.lane].rate / cx.per_sample * q[11]).max(2.0), pitch, vel: 0.0, key: 0 });
        });
        if self.alone.shown == 0 {
            self.shown = [0; MINDS];
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.alone.tell(said);
        for (said, step) in said[16..].iter_mut().zip(self.shown) {
            *said = step as f64;
        }
    }
}

use super::chords::{inside, scaled};
use super::{Alone, LENGTHS, Later, PLAYS, RATES};
use crate::catalog::{KEYS, PITCH, Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

/// Those with a name, without the custom one.
const NAMED: &[&str] = &["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "harmonic minor", "melodic minor", "spanish", "major pentatonic", "minor pentatonic", "blues", "whole tone", "chromatic"];
pub const STYLES: &[&str] = &["only the root", "eighths", "octaves", "off the beat", "gallop", "walks", "funk", "dub", "acid", "tumbao", "hip hop", "broken"];
/// Each style, in sixteen steps: R the root, O its octave, 3, 5 and 7 those of
/// the chord, a the one just before the next root, g a dead one. And from which
/// part of `busy` each one comes, in tenths.
const LINES: [(&[u8; 16], &[u8; 16]); 12] = [
    (b"R...............", b"0..............."),
    (b"R.R.R.R.R.R.R.R.", b"0.2.0.2.0.2.0.2."),
    (b"R.O.R.O.R.O.R.O.", b"0.1.0.1.0.1.0.1."),
    (b"..R...R...R...R.", b"..0...0...0...0."),
    (b"R.RRR.RRR.RRR.RR", b"0.230.230.230.23"),
    (b"R...3...5...a...", b"0...0...0...0..."),
    (b"R.gR..O.g7.R.gOa", b"0.62..1.75.3.624"),
    (b"R.....5.7...R.5.", b"0.....1.2...1.3."),
    (b"RgR3O.RgR7RO5.Ra", b"0523..1624316.27"),
    (b"......5.....R...", b"......0.....0..."),
    (b"R..R..g...R..5g.", b"0..2..6...1..37."),
    (b"R..5..O.R..7..5.", b"0..1..2.3..2..4."),
];

crate::params! {
    on: choice("On", "Line", SWITCH, 1),
    plays: choice("Plays", "Line", PLAYS, 1),
    style: choice("Style", "Line", STYLES, 1),
    busy: lin("Busy", "Line", 0.0, 1.0, 0.5, ""),
    jump: lin("Octaves", "Line", 0.0, 1.0, 0.1, ""),
    pass: lin("Passing notes", "Line", 0.0, 1.0, 0.2, ""),
    fill: choice("Fill each", "Line", &["never", "2 bars", "4 bars", "8 bars"], 2),
    dice: whole("Another one", "Line", 0.0, 99.0, 0.0, ""),
    key: choice("Key", "Notes", &KEYS, 0),
    scale: choice("Scale", "Notes", NAMED, 1),
    low: whole("Lowest", "Notes", 16.0, 60.0, 28.0, PITCH),
    rate: choice("Step", "Hand", RATES, 4),
    shuffle: lin("Shuffle", "Hand", 0.0, 1.0, 0.0, ""),
    gate: lin("Gate", "Hand", 0.05, 1.0, 0.7, ""),
    slide: lin("Ties", "Hand", 0.0, 1.0, 0.0, ""),
    vel: lin("Velocity", "Hand", 0.05, 1.0, 0.8, ""),
    accent: lin("Accents", "Hand", 0.0, 1.0, 0.4, ""),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Straight ahead", group: "Lines", params: "" },
    Preset { name: "Night drive", group: "Lines", params: "style=octaves busy=0.8 gate=0.5" },
    Preset { name: "Slippery floor", group: "Lines", params: "style=acid busy=0.9 slide=0.35 gate=0.45 accent=0.8 jump=0.3" },
    Preset { name: "Old club", group: "Lines", params: "style=walks pass=0.6 shuffle=0.5 gate=0.9" },
    Preset { name: "On the one", group: "Lines", params: "style=funk busy=0.75 gate=0.45 accent=0.7" },
    Preset { name: "Heavy smoke", group: "Lines", params: "style=dub gate=0.95 busy=0.4 jump=0" },
    Preset { name: "Horses", group: "Lines", params: "style=gallop busy=0.5 gate=0.5" },
    Preset { name: "Warehouse", group: "Lines", params: "style=off_the_beat gate=0.6 jump=0" },
];

pub static SPEC: Spec = Spec {
    kind: "low_line",
    title: "Down Below",
    about: "Before a bass: makes the line by itself. While a chord is held it uses its notes, with the lowest as the root, so that it follows `progress` or the clip of the chords; with `plays` with the song it stays in `key`. `style` is what a bass player would do, from only the root to funk; `busy` how many of its notes, `octaves` and `passing notes` how much it moves, and `fill each` where it does something else to go to the next part. `another one` throws the dice again. `ties` joins notes, for a synth in legato that slides.",
    color: [66, 58, 88],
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
    build: |_| Box::new(LowLine(Alone::new())),
};

/// What a step of the line does over a chord: pitch, velocity and if it is tied
/// to the next one.
pub fn note(p: &[f64], step: i64, chord: &[u8]) -> Option<(i32, f64, bool)> {
    let g = |i: P| p[i as usize];
    let dice = |n: i64| super::dice([step.rem_euclid(512), n, g(P::dice) as i64 * 131 + 7]);
    let at = step.rem_euclid(16) as usize;
    let bar = step.div_euclid(16);
    let every = [0, 2, 4, 8][g(P::fill) as usize];
    let fills = every > 0 && bar.rem_euclid(every) == every - 1 && at >= 12;
    let (line, when) = LINES[g(P::style) as usize];
    let (mut what, mut from) = (line[at], (when[at] as f64 - 48.0) / 10.0);
    if fills {
        // it goes up or down towards the next bar
        (what, from) = (if dice(1) < 0.5 { b"R57a" } else { b"O75a" }[at - 12], 0.0);
    }
    if what == b'.' || from > g(P::busy) + 0.001 {
        // some more, when there is room for them
        if g(P::busy) > 0.7 && at % 2 == 1 && dice(2) < (g(P::busy) - 0.7) * 0.8 {
            what = b'g';
        } else {
            return None;
        }
    }
    let mask = scaled(g(P::scale) as usize, g(P::key) as u32);
    let root = chord.first().map_or(g(P::key) as i32, |k| *k as i32);
    // the one of the chord, or that of the scale
    let of = |near: std::ops::RangeInclusive<i32>, or: i32| {
        let own = chord.iter().map(|k| (*k as i32 - root).rem_euclid(12)).find(|x| near.contains(x));
        own.unwrap_or_else(|| near.clone().find(|x| inside(mask, root + x)).unwrap_or(or))
    };
    let mut up = match what {
        b'O' => 12,
        b'3' => of(3..=4, 3),
        b'5' => of(6..=8, 7),
        b'7' => of(9..=11, 10),
        b'a' => if dice(3) < 0.5 { -1 } else { 1 },
        _ => 0,
    };
    if what == b'a' && dice(4) > 0.3 + g(P::pass) && !fills {
        up = 7;
    }
    if !matches!(what, b'a' | b'g') && at > 0 && dice(5) < g(P::pass) * 0.4 {
        up += if inside(mask, root + up + 2) { 2 } else { 1 };
    }
    if what != b'g' && at > 0 && dice(6) < g(P::jump) * 0.6 {
        up += if up >= 12 { -12 } else { 12 };
    }
    let low = g(P::low) as i32;
    let pitch = low + (root - low).rem_euclid(12) + up;
    let accent = if at % 4 == 0 { 1.0 } else { 1.0 - 0.5 * g(P::accent) } + if dice(7) < 0.2 { 0.3 * g(P::accent) } else { 0.0 };
    let vel = if what == b'g' { 0.2 } else { g(P::vel) * accent };
    Some((if pitch < low { pitch + 12 } else { pitch }, vel.clamp(0.02, 1.0), dice(8) < g(P::slide)))
}

struct LowLine(Alone);

impl Processor for LowLine {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        let rate = LENGTHS[g(P::rate) as usize];
        let one = rate / cx.per_sample;
        self.0.run(cx, g(P::on) > 0.5, g(P::plays) > 0.5, rate, g(P::shuffle), 16, out, |now, base, later, out| {
            let Some((pitch, vel, tied)) = note(p, now.step, &now.held[..now.many]) else { return };
            if later.room() < 2 {
                return;
            }
            // one string: what sounded before ends, unless they are tied
            for l in later.0.iter_mut().filter(|l| l.vel == 0.0 && l.key == 0) {
                l.left = l.left.min(now.at as f64 + 1.0);
            }
            base.made.on(out, now.at, pitch, vel);
            let long = if vel <= 0.21 { 0.4 } else if tied { 1.05 } else { g(P::gate) };
            later.push(Later { left: now.at as f64 + (long * one).max(2.0), pitch, vel: 0.0, key: tied as u8 });
        });
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.0.tell(said);
    }
}

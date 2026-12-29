use super::{Base, Later, Queue, Turn};
use crate::catalog::{KEYS, Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{BLOCK, Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];
pub const SCALES: &[&str] = &[
    "major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "harmonic minor", "melodic minor", "spanish", "major pentatonic", "minor pentatonic", "blues",
    "whole tone", "chromatic", "custom",
];
/// Their notes, each a bit, from the root.
pub const MASKS: [u16; 15] = [
    scale(&[0, 2, 4, 5, 7, 9, 11]),
    scale(&[0, 2, 3, 5, 7, 8, 10]),
    scale(&[0, 2, 3, 5, 7, 9, 10]),
    scale(&[0, 1, 3, 5, 7, 8, 10]),
    scale(&[0, 2, 4, 6, 7, 9, 11]),
    scale(&[0, 2, 4, 5, 7, 9, 10]),
    scale(&[0, 1, 3, 5, 6, 8, 10]),
    scale(&[0, 2, 3, 5, 7, 8, 11]),
    scale(&[0, 2, 3, 5, 7, 9, 11]),
    scale(&[0, 1, 4, 5, 7, 8, 10]),
    scale(&[0, 2, 4, 7, 9]),
    scale(&[0, 3, 5, 7, 10]),
    scale(&[0, 3, 5, 6, 7, 10]),
    scale(&[0, 2, 4, 6, 8, 10]),
    0xfff,
];

const fn scale(notes: &[u8]) -> u16 {
    let (mut mask, mut i) = (0, 0);
    while i < notes.len() {
        mask |= 1 << notes[i];
        i += 1;
    }
    mask
}

crate::params! {
    on: choice("On", "Scale", SWITCH, 1),
    key: choice("Key", "Scale", &KEYS, 0),
    scale: choice("Scale", "Scale", SCALES, 0),
    wrong: choice("Wrong notes", "Scale", &["move", "remove", "leave"], 0),
    chord: choice("Chords", "Chords", SWITCH, 1),
    voices: whole("Notes", "Chords", 1.0, 6.0, 3.0, ""),
    inversion: whole("Inversion", "Chords", 0.0, 5.0, 0.0, ""),
    open: choice("Open", "Chords", SWITCH, 0),
    lead: choice("Close moves", "Chords", SWITCH, 0),
    bass: choice("Bass", "Add", SWITCH, 0),
    top: choice("Top", "Add", SWITCH, 0),
    color: choice("Color", "Add", SWITCH, 0),
    alter: choice("Alter", "Add", SWITCH, 0),
    strum: lin("Strum", "Play", -120.0, 120.0, 0.0, "ms"),
    soften: lin("Soften", "Play", 0.0, 1.0, 0.0, ""),
    c0: choice("1", "Custom scale", SWITCH, 1),
    c1: choice("b2", "Custom scale", SWITCH, 0),
    c2: choice("2", "Custom scale", SWITCH, 1),
    c3: choice("b3", "Custom scale", SWITCH, 0),
    c4: choice("3", "Custom scale", SWITCH, 1),
    c5: choice("4", "Custom scale", SWITCH, 1),
    c6: choice("b5", "Custom scale", SWITCH, 0),
    c7: choice("5", "Custom scale", SWITCH, 1),
    c8: choice("b6", "Custom scale", SWITCH, 0),
    c9: choice("6", "Custom scale", SWITCH, 1),
    c10: choice("b7", "Custom scale", SWITCH, 0),
    c11: choice("7", "Custom scale", SWITCH, 1),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Triads", group: "Chords", params: "" },
    Preset { name: "Sevenths", group: "Chords", params: "voices=4 lead=on" },
    Preset { name: "Wide pad", group: "Chords", params: "voices=4 open=on bass=on lead=on soften=0.3" },
    Preset { name: "House stabs", group: "Chords", params: "scale=minor voices=4 inversion=1 bass=on" },
    Preset { name: "Neo soul", group: "Chords", params: "scale=dorian voices=5 open=on lead=on strum=18 soften=0.25" },
    Preset { name: "Strummed", group: "Chords", params: "voices=3 bass=on top=on strum=28 soften=0.2" },
    Preset { name: "Power chords", group: "Chords", params: "scale=minor chord=off bass=on" },
    Preset { name: "Only the scale", group: "Scale", params: "chord=off" },
    Preset { name: "Minor pentatonic", group: "Scale", params: "chord=off scale=minor_pentatonic" },
    Preset { name: "Blues", group: "Scale", params: "chord=off scale=blues" },
];

pub static SPEC: Spec = Spec {
    kind: "chords",
    title: "Scales & Chords",
    about: "Before an instrument: keeps what is played in a scale and makes a chord of each note, with the notes of the scale. Connect chords.notes -> instrument.notes; the track of the instrument goes through it by itself, so the clip only has the root of each chord. `voices` is how many notes the chord has: 3 is a triad, 4 a seventh, 5 a ninth. `inversion` raises that many of its lowest notes an octave, `open` spreads it, and `lead` chooses by itself the inversion nearest to the last chord. `color` adds one more note over the top, `alter` changes major for minor. `strum` is the time between its notes (negative from the top), `soften` plays more softly those that are not the root. With `wrong` move, the notes out of the scale go to the nearest one. The scale custom uses c0…c11, in semitones from `key`. Before an arp, it gives it whole chords from a single key.",
    color: [96, 84, 58],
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
    build: |_| Box::new(Chords { base: Base::default(), made: Vec::with_capacity(MOST), later: Queue::new(MOST * NOTES), center: None }),
};

/// Keys at the same time, and notes of the largest chord.
const MOST: usize = 32;
const NOTES: usize = 10;

struct Made {
    key: u8,
    notes: [i32; NOTES],
    /// Those that sound already.
    on: [bool; NOTES],
    n: usize,
}

struct Chords {
    base: Base,
    made: Vec<Made>,
    /// The notes of a strum; `key` is the place in the chord.
    later: Queue,
    /// The middle of the last chord.
    center: Option<f64>,
}

/// The notes of a scale, one bit each, from C.
pub fn mask(p: &[f64]) -> u16 {
    let from_root = MASKS.get(p[P::scale as usize] as usize).copied().unwrap_or_else(|| {
        let own = (0..12).filter(|i| p[P::c0 as usize + i] > 0.5).fold(0, |m, i| m | 1 << i);
        if own == 0 { 1 } else { own }
    });
    let key = p[P::key as usize] as u32;
    (from_root << key | from_root >> (12 - key)) & 0xfff
}

/// The notes of one of `SCALES`, but for the custom one.
pub fn scaled(scale: usize, key: u32) -> u16 {
    let mask = MASKS[scale.min(MASKS.len() - 1)];
    (mask << key | mask >> (12 - key)) & 0xfff
}

pub fn inside(mask: u16, pitch: i32) -> bool {
    mask >> pitch.rem_euclid(12) & 1 == 1
}

/// The note that is some places higher in the scale.
pub fn climb(mask: u16, mut pitch: i32, places: usize) -> i32 {
    for _ in 0..places {
        pitch += 1;
        while !inside(mask, pitch) {
            pitch += 1;
        }
    }
    pitch
}

/// What sounds when a key is pressed: nothing if it is removed. `center` is
/// where the last chord was.
fn chord(p: &[f64], pitch: u8, center: Option<f64>) -> ([i32; NOTES], usize) {
    let on = |i: P| p[i as usize] > 0.5;
    let mask = mask(p);
    let mut root = pitch as i32;
    let mut notes = [0; NOTES];
    if !inside(mask, root) {
        match p[P::wrong as usize] as usize {
            0 => root = (1..12).flat_map(|d| [root - d, root + d]).find(|&x| inside(mask, x)).unwrap_or(root),
            1 => return (notes, 0),
            _ => {}
        }
    }
    notes[0] = root;
    let mut n = 1;
    if on(P::chord) {
        // in a chromatic scale the thirds would not be thirds
        let mask = if mask == 0xfff { MASKS[0] << (root.rem_euclid(12)) | MASKS[0] >> (12 - root.rem_euclid(12)) } else { mask };
        let voices = p[P::voices as usize] as usize;
        while n < voices {
            notes[n] = climb(mask, root, 2 * n);
            n += 1;
        }
        if on(P::alter) && n > 2 {
            // the third of a minor chord goes up, that of a major one down
            notes[1] += if notes[1] - root <= 3 { 1 } else { -1 };
        }
        let color = climb(mask, root, 2 * n + 2);
        if on(P::open) {
            (1..n).step_by(2).for_each(|i| notes[i] += 12);
        }
        let turn = |notes: &mut [i32], times: usize| {
            for _ in 0..times {
                notes.sort_unstable();
                notes[0] += 12;
            }
        };
        turn(&mut notes[..n], p[P::inversion as usize] as usize);
        let middle = |notes: &[i32]| notes.iter().sum::<i32>() as f64 / notes.len() as f64;
        if on(P::lead) && let Some(center) = center {
            // each turn of the chord, near where the last one was
            let mut best = notes;
            let mut near = f64::INFINITY;
            for times in 0..n {
                let mut this = notes;
                turn(&mut this[..n], times);
                let octave = ((center - middle(&this[..n])) / 12.0).round() as i32 * 12;
                this[..n].iter_mut().for_each(|x| *x += octave);
                let far = (middle(&this[..n]) - center).abs();
                if far < near {
                    (best, near) = (this, far);
                }
            }
            notes = best;
        }
        if on(P::color) {
            notes[n] = color;
            n += 1;
        }
    }
    let mut add = |x: i32| {
        notes[n] = x;
        n += 1;
    };
    if on(P::bass) {
        add(root - 12);
    }
    if on(P::top) {
        add(root + 12);
    }
    notes[..n].sort_unstable();
    // each one only once
    let mut kept = 1;
    for i in 1..n {
        if notes[i] != notes[kept - 1] {
            notes[kept] = notes[i];
            kept += 1;
        }
    }
    (notes, kept)
}

impl Chords {
    fn end(&mut self, key: u8, at: usize, out: &mut Vec<NoteEvent>) {
        while let Some(i) = self.made.iter().position(|m| m.key == key) {
            let made = self.made.swap_remove(i);
            for (note, _) in made.notes[..made.n].iter().zip(made.on).filter(|x| x.1) {
                self.base.made.off(out, at, *note);
            }
        }
        self.later.0.retain(|l| l.key != key);
    }
}

impl Processor for Chords {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        match self.base.begin(cx, p[P::on as usize] > 0.5, out) {
            Turn::Bypassed { now } => {
                if now {
                    self.made.clear();
                    self.later.0.clear();
                }
                return;
            }
            Turn::Work { stopped: true } => self.center = None,
            Turn::Work { .. } => {}
        }
        let strum = p[P::strum as usize] / 1000.0 * cx.sr;
        for i in 0..=cx.notes.len() {
            let event = cx.notes.get(i);
            while let Some((at, l)) = self.later.due(event.map_or(BLOCK, |e| e.at)) {
                self.base.made.join(out, at, l.pitch, l.vel);
                if let Some(m) = self.made.iter_mut().find(|m| m.key == l.key)
                    && let Some(place) = m.notes[..m.n].iter().position(|n| *n == l.pitch)
                {
                    m.on[place] = true;
                }
            }
            let Some(e) = event else { break };
            if self.base.ends_through(e, out) {
                continue;
            }
            self.end(e.pitch, e.at, out);
            if e.vel == 0.0 || self.made.len() == MOST {
                continue;
            }
            let (notes, n) = chord(p, e.pitch, self.center);
            if n == 0 {
                continue;
            }
            self.center = Some(notes[..n].iter().sum::<i32>() as f64 / n as f64);
            let mut made = Made { key: e.pitch, notes, on: [false; NOTES], n };
            for k in 0..n {
                let place = if strum < 0.0 { n - 1 - k } else { k };
                let soft = if k == 0 && strum >= 0.0 { 1.0 } else { 1.0 - 0.7 * p[P::soften as usize] };
                let wait = strum.abs() * place as f64;
                if wait < 1.0 {
                    made.on[k] = true;
                    self.base.made.join(out, e.at, notes[k], e.vel * soft);
                } else {
                    self.later.push(Later { left: e.at as f64 + wait, pitch: notes[k], vel: e.vel * soft, key: e.pitch });
                }
            }
            self.made.push(made);
        }
        self.later.next();
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
    }
}

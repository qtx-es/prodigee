use super::chords::{climb, scaled};
use super::{Alone, Later, PLAYS};
use crate::catalog::{KEYS, PITCH, Place, Preset, Spec, Track, choice, lin, notes, whole};
use crate::engine::{Context, NoteEvent, Processor, SAID};

const SWITCH: &[&str] = &["off", "on"];

/// The chords that fit.
pub const SLOTS: usize = 8;
const DEGREES: &[&str] = &["silence", "I", "II", "III", "IV", "V", "VI", "VII"];
pub const KINDS: &[&str] = &["triad", "seventh", "ninth", "sixth", "sus 2", "sus 4", "fifth"];
const CHANGES: &[&str] = &["as the scale", "major", "minor", "dominant", "diminished", "a semitone down", "a semitone up"];
/// Only scales of seven notes have seven chords.
const SEVEN: &[&str] = &["major", "minor", "dorian", "phrygian", "lydian", "mixolydian", "locrian", "harmonic minor", "melodic minor", "spanish"];
pub const MOODS: &[&str] = &["any", "bright", "dark", "dreamy", "tense", "epic"];
const HANDS: &[&str] = &["held", "each beat", "off beat", "eighths", "broken up", "broken down", "up and down", "bass and chord", "stabs", "slow roll"];

crate::params! {
    on: choice("On", "Song", SWITCH, 1),
    plays: choice("Plays", "Song", PLAYS, 0),
    key: choice("Key", "Song", &KEYS, 0),
    scale: choice("Scale", "Song", SEVEN, 0),
    mood: choice("Mood", "Song", MOODS, 0),
    many: whole("Chords", "Song", 1.0, SLOTS as f32, 4.0, ""),
    hand: choice("Played", "Hand", HANDS, 0),
    middle: whole("Around", "Hand", 36.0, 84.0, 60.0, PITCH),
    open: choice("Open", "Hand", SWITCH, 0),
    bass: choice("Bass", "Hand", SWITCH, 1),
    gate: lin("Gate", "Hand", 0.05, 1.0, 0.95, ""),
    vel: lin("Velocity", "Hand", 0.05, 1.0, 0.75, ""),
    human: lin("Human", "Hand", 0.0, 1.0, 0.2, ""),
    c1: choice("Degree", "Chord 1", DEGREES, 1),
    c1_kind: choice("Kind", "Chord 1", KINDS, 0),
    c1_change: choice("Change", "Chord 1", CHANGES, 0),
    c1_turn: whole("Turn", "Chord 1", -3.0, 3.0, 0.0, ""),
    c1_long: whole("Beats", "Chord 1", 1.0, 16.0, 4.0, ""),
    c2: choice("Degree", "Chord 2", DEGREES, 6),
    c2_kind: choice("Kind", "Chord 2", KINDS, 0),
    c2_change: choice("Change", "Chord 2", CHANGES, 0),
    c2_turn: whole("Turn", "Chord 2", -3.0, 3.0, 0.0, ""),
    c2_long: whole("Beats", "Chord 2", 1.0, 16.0, 4.0, ""),
    c3: choice("Degree", "Chord 3", DEGREES, 4),
    c3_kind: choice("Kind", "Chord 3", KINDS, 0),
    c3_change: choice("Change", "Chord 3", CHANGES, 0),
    c3_turn: whole("Turn", "Chord 3", -3.0, 3.0, 0.0, ""),
    c3_long: whole("Beats", "Chord 3", 1.0, 16.0, 4.0, ""),
    c4: choice("Degree", "Chord 4", DEGREES, 5),
    c4_kind: choice("Kind", "Chord 4", KINDS, 0),
    c4_change: choice("Change", "Chord 4", CHANGES, 0),
    c4_turn: whole("Turn", "Chord 4", -3.0, 3.0, 0.0, ""),
    c4_long: whole("Beats", "Chord 4", 1.0, 16.0, 4.0, ""),
    c5: choice("Degree", "Chord 5", DEGREES, 1),
    c5_kind: choice("Kind", "Chord 5", KINDS, 0),
    c5_change: choice("Change", "Chord 5", CHANGES, 0),
    c5_turn: whole("Turn", "Chord 5", -3.0, 3.0, 0.0, ""),
    c5_long: whole("Beats", "Chord 5", 1.0, 16.0, 4.0, ""),
    c6: choice("Degree", "Chord 6", DEGREES, 6),
    c6_kind: choice("Kind", "Chord 6", KINDS, 0),
    c6_change: choice("Change", "Chord 6", CHANGES, 0),
    c6_turn: whole("Turn", "Chord 6", -3.0, 3.0, 0.0, ""),
    c6_long: whole("Beats", "Chord 6", 1.0, 16.0, 4.0, ""),
    c7: choice("Degree", "Chord 7", DEGREES, 4),
    c7_kind: choice("Kind", "Chord 7", KINDS, 0),
    c7_change: choice("Change", "Chord 7", CHANGES, 0),
    c7_turn: whole("Turn", "Chord 7", -3.0, 3.0, 0.0, ""),
    c7_long: whole("Beats", "Chord 7", 1.0, 16.0, 4.0, ""),
    c8: choice("Degree", "Chord 8", DEGREES, 5),
    c8_kind: choice("Kind", "Chord 8", KINDS, 0),
    c8_change: choice("Change", "Chord 8", CHANGES, 0),
    c8_turn: whole("Turn", "Chord 8", -3.0, 3.0, 0.0, ""),
    c8_long: whole("Beats", "Chord 8", 1.0, 16.0, 4.0, ""),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Four that always work", group: "Progressions", params: "" },
    Preset { name: "Rain on the window", group: "Progressions", params: "key=A scale=minor mood=dark c1=I c2=VI c3=III c4=VII c1_kind=ninth c2_kind=seventh c3_kind=seventh hand=broken_up" },
    Preset { name: "Late bar", group: "Progressions", params: "c1=II c2=V c3=I c4=VI c1_kind=ninth c2_kind=ninth c3_kind=seventh c4_kind=seventh c4_change=dominant hand=bass_and_chord" },
    Preset { name: "The army comes", group: "Progressions", params: "key=D scale=minor mood=epic many=4 c1=I c2=VI c3=III c4=VII hand=eighths middle=57" },
    Preset { name: "Clouds that do not end", group: "Progressions", params: "key=F scale=lydian mood=dreamy c1=I c2=II c3=VI c4=IV c1_kind=ninth c2_kind=sus_2 c3_kind=seventh c4_kind=ninth c1_long=8 c2_long=8 c3_long=8 c4_long=8 open=on hand=slow_roll" },
    Preset { name: "Someone behind the door", group: "Progressions", params: "key=E scale=harmonic_minor mood=tense c1=I c2=IV c3=VII c4=V c3_change=diminished c4_change=dominant hand=off_beat gate=0.4" },
    Preset { name: "Basement at two", group: "Progressions", params: "key=C scale=dorian c1=I c2=IV c3=I c4=III c1_kind=ninth c2_kind=ninth c3_kind=seventh c4_kind=seventh hand=stabs gate=0.5" },
    Preset { name: "Eight to go home", group: "Progressions", params: "many=8 c1=I c2=V c3=VI c4=III c5=IV c6=I c7=II c8=V hand=up_and_down" },
];

pub static SPEC: Spec = Spec {
    kind: "progress",
    title: "What Comes Next",
    about: "Before an instrument: plays a row of up to eight chords by itself while the song plays, or, with `plays` held, moved to the key that is pressed. Each chord is a degree of the scale (`c1`, a roman number), its `kind`, a `change` for those that are not of the scale, how it is turned and how many beats it lasts. `hand` is how they are played, from held to broken, and `bass` adds the root below. Its screen says which chords go well after each one, for the `mood`. After it a bass line, an arpeggio or `note_tool` can take what they need.",
    color: [88, 76, 40],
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
    build: |_| Box::new(Progress { alone: Alone::new(), chord: 0 }),
};

const FIRST: usize = P::c1 as usize;
const EACH: usize = P::c2 as usize - FIRST;
/// Notes of the largest chord, with its bass.
pub const NOTES: usize = 6;

/// How well each degree goes after another, for a mood. The best is 1.
pub fn next(scale: usize, mood: usize, from: usize) -> [f64; 7] {
    // what is done most, from each degree
    const GOES: [[f64; 7]; 7] = [
        [0.1, 0.6, 0.5, 1.0, 0.9, 0.9, 0.3],
        [0.3, 0.1, 0.3, 0.5, 1.0, 0.3, 0.6],
        [0.3, 0.3, 0.1, 0.8, 0.3, 1.0, 0.2],
        [0.9, 0.6, 0.3, 0.1, 1.0, 0.5, 0.4],
        [1.0, 0.2, 0.3, 0.6, 0.1, 0.9, 0.2],
        [0.4, 0.8, 0.5, 1.0, 0.8, 0.1, 0.4],
        [1.0, 0.2, 0.6, 0.3, 0.4, 0.5, 0.1],
    ];
    let mask = scaled(scale, 0);
    let mut goes = GOES[from.min(6)];
    for (i, x) in goes.iter_mut().enumerate() {
        let root = climb(mask, 0, i);
        let (third, fifth) = (climb(mask, root, 2) - root, climb(mask, root, 4) - root);
        let (major, broken) = (third == 4, fifth != 7);
        *x *= match mood {
            1 => if major { 1.3 } else { 0.6 },
            2 => if major { 0.6 } else { 1.3 },
            3 => [0.9, 1.1, 1.3, 1.4, 0.4, 1.3, 0.6][i],
            4 => if broken { 2.4 } else { [0.4, 1.3, 0.7, 0.7, 1.5, 0.7, 1.4][i] },
            5 => [1.0, 0.5, 1.2, 1.1, 0.7, 1.6, 1.8][i],
            _ => 1.0,
        };
        if broken && mood != 4 {
            *x *= 0.35;
        }
    }
    let most = goes.iter().fold(0.0, |a: f64, b| a.max(*b));
    goes.map(|x| x / most)
}

/// The notes of a chord over its root, and the root as a note of the first octave.
fn made(p: &[f64], slot: usize, key: i32) -> Option<(i32, [i32; NOTES], usize)> {
    let q = &p[FIRST + slot * EACH..];
    if q[0] < 1.0 {
        return None;
    }
    let mask = scaled(p[P::scale as usize] as usize, 0);
    let root = climb(mask, 0, q[0] as usize - 1);
    let up = |n: usize| climb(mask, root, n) - root;
    let (mut third, mut fifth, mut seventh) = (up(2), up(4), up(6));
    let change = q[2] as usize;
    match change {
        1 => (third, fifth, seventh) = (4, 7, 11),
        2 => (third, fifth, seventh) = (3, 7, 10),
        3 => (third, fifth, seventh) = (4, 7, 10),
        4 => (third, fifth, seventh) = (3, 6, 9),
        _ => {}
    }
    let of: &[i32] = &match q[1] as usize {
        0 => [0, third, fifth, -1, -1],
        1 => [0, third, fifth, seventh, -1],
        2 => [0, third, fifth, seventh, 14],
        3 => [0, third, fifth, 9, -1],
        4 => [0, 2, fifth, -1, -1],
        5 => [0, 5, fifth, -1, -1],
        _ => [0, fifth, 12, -1, -1],
    };
    let mut notes = [0; NOTES];
    let mut n = 0;
    for x in of.iter().filter(|x| **x >= 0) {
        notes[n] = *x;
        n += 1;
    }
    // a dominant without its seventh is only a major chord
    if change == 3 && q[1] == 0.0 {
        notes[n] = seventh;
        n += 1;
    }
    Some(((root + key + match change { 5 => -1, 6 => 1, _ => 0 }).rem_euclid(12), notes, n))
}

/// The notes that sound, from the lowest, and how many. The first is the bass,
/// if there is one.
pub fn voiced(p: &[f64], slot: usize, key: i32) -> ([i32; NOTES], usize) {
    let g = |i: P| p[i as usize];
    let Some((root, shape, n)) = made(p, slot, key) else { return ([0; NOTES], 0) };
    let mut notes = shape;
    if g(P::open) > 0.5 && n > 2 {
        notes[1] += 12;
    }
    let middle = g(P::middle);
    let mean = |x: &[i32]| x.iter().sum::<i32>() as f64 / x.len() as f64;
    // of all its turns, the one that stays nearest to the middle: this way the
    // hands hardly move from one chord to the next
    let (mut best, mut near) = (notes, f64::MAX);
    for turn in 0..n {
        let mut this = notes;
        for _ in 0..turn {
            this[..n].sort_unstable();
            this[0] += 12;
        }
        this[..n].iter_mut().for_each(|x| *x += root);
        let up = ((middle - mean(&this[..n])) / 12.0).round() as i32 * 12;
        this[..n].iter_mut().for_each(|x| *x += up);
        let far = (mean(&this[..n]) - middle).abs();
        if far < near - 1e-9 {
            (best, near) = (this, far);
        }
    }
    let turn = p[FIRST + slot * EACH + 3] as i32;
    for _ in 0..turn.abs() {
        best[..n].sort_unstable();
        if turn > 0 { best[0] += 12 } else { best[n - 1] -= 12 }
    }
    best[..n].sort_unstable();
    if g(P::bass) > 0.5 {
        best.copy_within(0..n.min(NOTES - 1), 1);
        best[0] = 36 + root - if root > 7 { 12 } else { 0 };
        return (best, (n + 1).min(NOTES));
    }
    (best, n)
}

/// How it is written: Am7, F#sus4.
pub fn name(p: &[f64], slot: usize) -> String {
    let Some((root, notes, n)) = made(p, slot, p[P::key as usize] as i32) else { return "—".into() };
    let has = |x: i32| notes[..n].contains(&x);
    let kind = p[FIRST + slot * EACH + 1] as usize;
    let mut name = KEYS[root as usize].to_string();
    if kind == 6 {
        return name + "5";
    }
    if has(3) {
        name += if has(6) && has(9) { "dim7" } else if has(6) { "dim" } else { "m" };
    } else if has(8) {
        name += "aug";
    }
    match (kind, has(10), has(11)) {
        (2, true, _) => name += "9",
        (2, _, true) => name += "maj9",
        (3, ..) if !has(6) => name += "6",
        (_, true, _) => name += if has(6) { "7b5" } else { "7" },
        (_, _, true) => name += "maj7",
        _ => {}
    }
    match kind {
        4 => name += "sus2",
        5 => name += "sus4",
        _ => {}
    }
    name.replace("dim7b5", "m7b5")
}

/// Which chord a step belongs to, how many steps ago it started and how many it lasts.
fn place(p: &[f64], step: i64) -> (usize, i64, i64) {
    let many = p[P::many as usize] as usize;
    let long = |k: usize| p[FIRST + k * EACH + 4] as i64 * 4;
    let all: i64 = (0..many).map(long).sum();
    let mut at = step.rem_euclid(all);
    for k in 0..many {
        if at < long(k) {
            return (k, at, long(k));
        }
        at -= long(k);
    }
    (0, 0, long(0))
}

struct Progress {
    alone: Alone,
    /// The one that sounds, from 1.
    chord: usize,
}

impl Processor for Progress {
    fn play(&mut self, cx: &Context, p: &[f64], out: &mut Vec<NoteEvent>) {
        let g = |i: P| p[i as usize];
        let one = 1.0 / cx.per_sample;
        self.alone.run(cx, g(P::on) > 0.5, g(P::plays) > 0.5, 1.0, 0.0, 1 << 40, out, |now, base, later, out| {
            let (slot, at, long) = place(p, now.step);
            let key = now.key.map_or(g(P::key) as i32, |k| k as i32 % 12);
            let (notes, n) = voiced(p, slot, key);
            if n == 0 {
                return;
            }
            let low = if g(P::bass) > 0.5 { 1 } else { 0 };
            let (gate, vel) = (g(P::gate), g(P::vel));
            // `late` in steps
            let mut hit = |k: usize, steps: f64, late: f64, vel: f64| {
                if later.room() < 2 {
                    return;
                }
                let luck = super::dice([now.step, k as i64, 77]) - 0.5;
                let vel = vel * (1.0 + 0.35 * g(P::human) * luck);
                // the lowest is on time: what follows the chords has to find them there
                let lazy = if k == 0 { 0.0 } else { (luck + 0.5) * g(P::human) * 0.012 * cx.sr };
                let from = now.at as f64 + late * one + lazy;
                if from < now.at as f64 + 1.0 {
                    base.made.on(out, now.at, notes[k], vel);
                } else {
                    later.push(Later { left: from, pitch: notes[k], vel, key: 0 });
                }
                later.push(Later { left: from + (steps * gate * one).max(2.0), pitch: notes[k], vel: 0.0, key: 0 });
            };
            let whole = long as f64;
            let hand = g(P::hand) as usize;
            // the bass goes by itself in those that move
            if low == 1 && at == 0 && !matches!(hand, 0 | 7 | 9) {
                hit(0, whole, 0.0, vel);
            }
            let upper = low..n;
            match hand {
                0 => if at == 0 { (0..n).for_each(|k| hit(k, whole, 0.0, vel)) },
                1 => if at % 4 == 0 { upper.for_each(|k| hit(k, 4.0, 0.0, if at % 8 == 0 { vel } else { vel * 0.85 })) },
                2 => if at % 4 == 2 { upper.for_each(|k| hit(k, 2.0, 0.0, vel)) },
                3 => if at % 2 == 0 { upper.for_each(|k| hit(k, 2.0, 0.0, if at % 4 == 0 { vel } else { vel * 0.7 })) },
                4..=6 => if at % 2 == 0 {
                    let (i, many) = ((at / 2) as usize, n - low);
                    let k = match hand {
                        4 => i % many,
                        5 => many - 1 - i % many,
                        _ => {
                            let round = (2 * many).saturating_sub(2).max(1);
                            let i = i % round;
                            if i < many { i } else { round - i }
                        }
                    };
                    hit(low + k, 2.0, 0.0, if i % 4 == 0 { vel } else { vel * 0.8 });
                },
                7 => match at % 8 {
                    0 if low == 1 => hit(0, 4.0, 0.0, vel),
                    4 => upper.for_each(|k| hit(k, 3.0, 0.0, vel * 0.85)),
                    _ => {}
                },
                8 => if [0, 3, 6, 10, 13].contains(&(at % 16)) { upper.for_each(|k| hit(k, 2.0, 0.0, if at % 16 == 0 { vel } else { vel * 0.85 })) },
                _ => if at == 0 { (0..n).for_each(|k| hit(k, whole - 0.5 * k as f64, 0.5 * k as f64, vel * (1.0 - 0.06 * k as f64))) },
            }
        });
        // on the screen, the chord and not the step
        if self.alone.shown > 0 {
            let (slot, ..) = place(p, self.alone.shown as i64 - 1);
            self.chord = slot + 1;
        } else {
            self.chord = 0;
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        self.alone.tell(said);
        said[16] = self.chord as f64;
    }
}

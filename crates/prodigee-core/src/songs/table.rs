//! One tune that goes from hand to hand, all of it with the recorded instruments
//! of the library: D major, B minor in the hall, and E major when everyone is there.

use super::velvet::strung;
use super::{N, Song, by_hand, chords, hits, moved};
use crate::project::Project;
use crate::take::Takes;
use serde_json::{Value, json};

const BAR: f32 = 16.0;
/// Where each part starts.
const CAFE: f32 = 8.0 * BAR;
const SQUARE: f32 = 16.0 * BAR;
const HALL: f32 = 24.0 * BAR;
const TURN: f32 = 32.0 * BAR;
const STAGE: f32 = 40.0 * BAR;
const CHORUS: f32 = 48.0 * BAR;
const EVERYONE: f32 = 56.0 * BAR;
const AGAIN: f32 = 64.0 * BAR;
const END: f32 = 74.0 * BAR;

/// Eight bars, around the A of the middle.
const THEME: [N; 26] = [
    (0.0, 66, 6.0, 0.7), (6.0, 67, 2.0, 0.6), (8.0, 69, 8.0, 0.8),
    (16.0, 64, 6.0, 0.7), (22.0, 66, 2.0, 0.6), (24.0, 61, 8.0, 0.65),
    (32.0, 62, 6.0, 0.7), (38.0, 64, 2.0, 0.6), (40.0, 66, 4.0, 0.7), (44.0, 71, 4.0, 0.85),
    (48.0, 71, 6.0, 0.8), (54.0, 69, 2.0, 0.65), (56.0, 67, 8.0, 0.7),
    (64.0, 69, 4.0, 0.7), (68.0, 74, 8.0, 0.95), (76.0, 73, 2.0, 0.75), (78.0, 69, 2.0, 0.65),
    (80.0, 71, 6.0, 0.85), (86.0, 67, 2.0, 0.6), (88.0, 64, 6.0, 0.7), (94.0, 66, 2.0, 0.6),
    (96.0, 67, 6.0, 0.75), (102.0, 69, 2.0, 0.65), (104.0, 71, 8.0, 0.85),
    (112.0, 74, 6.0, 0.9), (118.0, 73, 10.0, 0.8),
];
/// Its chords, one for each bar, and their basses.
const CHORDS: [&[u8]; 8] = [&[57, 62, 66], &[57, 61, 64], &[54, 59, 62], &[55, 59, 62], &[54, 57, 62], &[55, 59, 64], &[55, 59, 62], &[57, 61, 64]];
const ROOTS: [u8; 8] = [38, 37, 35, 31, 42, 40, 43, 33];
/// Those of the hall, in the minor.
const DARK: [&[u8]; 8] = [&[59, 62, 66], &[55, 59, 62], &[57, 62, 66], &[57, 61, 64], &[55, 59, 64], &[59, 62, 66], &[55, 59, 62], &[54, 58, 61]];
const LOWS: [u8; 8] = [35, 31, 38, 33, 40, 35, 31, 30];
/// What the horns say over them.
const CALL: [N; 15] = [
    (0.0, 59, 4.0, 0.8), (4.0, 66, 10.0, 0.9), (14.0, 64, 2.0, 0.7), (16.0, 62, 12.0, 0.8), (28.0, 61, 4.0, 0.7),
    (32.0, 62, 4.0, 0.8), (36.0, 66, 8.0, 0.9), (44.0, 69, 4.0, 0.9), (48.0, 64, 14.0, 0.85),
    (64.0, 67, 8.0, 0.9), (72.0, 66, 4.0, 0.8), (76.0, 64, 4.0, 0.8), (80.0, 66, 14.0, 0.85),
    (96.0, 62, 14.0, 0.85), (112.0, 61, 14.0, 0.9),
];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.ops.push(json!({"op": "tempos", "points": [
        {"step": 0, "value": 74}, {"step": 96, "value": 80}, {"step": CAFE - 6.0, "value": 62}, {"step": CAFE, "value": 112}, {"step": SQUARE, "value": 116}, {"step": HALL - 8.0, "value": 112},
        {"step": HALL, "value": 92}, {"step": TURN, "value": 96}, {"step": STAGE - 8.0, "value": 98}, {"step": STAGE, "value": 104}, {"step": EVERYONE, "value": 106}, {"step": AGAIN - 10.0, "value": 104},
        {"step": AGAIN, "value": 76}, {"step": AGAIN + 112.0, "value": 66}, {"step": AGAIN + 126.0, "value": 48}, {"step": END, "value": 48}]}));
    let names = [(0.0, "One hand"), (CAFE, "The café"), (SQUARE, "The square"), (HALL, "The hall"), (TURN, "The doors open"), (STAGE, "The stage"), (CHORUS, "Louder"), (EVERYONE, "Everyone"), (AGAIN, "One hand again")];
    s.ops.push(json!({"op": "markers", "markers": names.map(|(step, name)| json!({"step": step, "name": name}))}));
    hand(&mut s);
    cafe(&mut s);
    square(&mut s);
    hall(&mut s);
    winds(&mut s);
    beaten(&mut s);
    stage(&mut s);
    desk(&mut s);
    s.done()
}

impl Song {
    /// A recorded instrument with its channel. `level` and `pan` of the channel,
    /// and how much of it goes to the room and to the hall.
    pub(super) fn real(&mut self, id: &str, sound: &str, params: Value, [level, pan, room, hall]: [f32; 4]) {
        self.lone(id, sound, params, [level, pan, room, hall]);
        self.wire(&format!("{id}.out>{id}_ch.in"));
    }

    /// The same without its cable, for what goes through something else.
    pub(super) fn lone(&mut self, id: &str, sound: &str, params: Value, [level, pan, room, hall]: [f32; 4]) {
        self.ops.push(json!({"op": "add", "kind": "sampler", "id": id}));
        self.ops.push(json!({"op": "library", "id": id, "sound": sound}));
        self.set(id, params);
        self.add("channel", &format!("{id}_ch"), "", json!({"level": level, "pan": pan, "send1": room, "send2": hall}));
    }

    pub(super) fn loose(&mut self, ids: &str, how: f32) {
        for id in ids.split_whitespace() {
            self.ops.push(json!({"op": "track", "id": id, "groove": {"loose": how, "accent": 0.12}}));
        }
    }
}

/// As loud as it says, against how it is written.
fn soft(notes: &[N], by: f32) -> Vec<N> {
    notes.iter().map(|&(s, p, l, v)| (s, p, l, (v * by).clamp(0.05, 1.0))).collect()
}

/// The second half of each beat comes late, as in jazz.
fn swung(notes: &[N]) -> Vec<N> {
    notes.iter().map(|&(s, p, l, v)| {
        let beat = (s / 4.0).floor() * 4.0;
        let x = s - beat;
        (beat + if x <= 2.0 { x * 1.333 } else { 2.667 + (x - 2.0) * 0.667 }, p, l, v)
    }).collect()
}

/// Short notes of each chord, up and down, every `each` steps.
fn broken(all: &[&[u8]], each: f32, len: f32, vel: f32, up: i32) -> Vec<N> {
    let n = (BAR / each) as usize;
    all.iter().enumerate().flat_map(|(bar, c)| (0..n).map(move |i| {
        let way = 2 * c.len() - 2;
        let k = i % way;
        let p = c[if k < c.len() { k } else { way - k }] as i32 + up;
        (bar as f32 * BAR + i as f32 * each, p as u8, len, vel * if i as f32 * each % 4.0 == 0.0 { 1.0 } else { 0.78 })
    })).collect()
}

/// The same hits in each of the bars.
pub(super) fn bars(n: usize, one: &[N]) -> Vec<N> {
    (0..n).flat_map(|b| moved(one, b as f32 * BAR, 0)).collect()
}

/// Its root and its octave, with their rhythm: step, semitones up, length and velocity.
pub(super) fn bass(roots: &[u8], one: &[(f32, i32, f32, f32)]) -> Vec<N> {
    roots.iter().enumerate().flat_map(|(b, r)| one.iter().map(move |&(s, up, l, v)| (b as f32 * BAR + s, (*r as i32 + up) as u8, l, v))).collect()
}

pub(super) fn part(notes: &[N], from: f32, to: f32) -> Vec<N> {
    notes.iter().filter(|n| (from..to).contains(&n.0)).map(|n| (n.0 - from, n.1, n.2, n.3)).collect()
}

/// A piano, and who listens to it.
fn hand(s: &mut Song) {
    s.real("piano", "grand", json!({"release": 0.45}), [3.0, 0.0, -20.0, -17.0]);
    let mut left = Vec::new();
    for (b, (c, r)) in CHORDS.iter().zip(ROOTS).enumerate() {
        let at = b as f32 * BAR;
        left.push((at, r, 15.5, 0.42));
        for (i, k) in [0usize, 1, 2, 1, 2, 1].iter().enumerate() {
            left.push((at + 4.0 + 2.0 * i as f32, c[*k], 12.0 - 2.0 * i as f32, 0.3 + 0.03 * (i % 2) as f32));
        }
    }
    let first = [left.clone(), soft(&moved(&THEME, 0.0, 12), 0.72)].concat();
    s.clip("piano", "One hand", 0.0, 128.0, 0.0, &first);
    // in the café it answers with chords, off the beat
    let comp: Vec<N> = CHORDS.iter().enumerate().flat_map(|(b, c)| [c[0], c[1], c[2], c[2] + 5].into_iter().flat_map(move |p| [(b as f32 * BAR + 6.0, p, 1.5, 0.45), (b as f32 * BAR + 14.0, p, 1.2, 0.36)])).collect();
    s.clip("piano", "Off the beat", CAFE, 128.0, 0.0, &swung(&comp));
    let full: Vec<N> = CHORDS.iter().zip(ROOTS).enumerate().flat_map(|(b, (c, r))| {
        let at = b as f32 * BAR;
        let mut all = vec![(at, r, 15.0, 0.85), (at, r - 12 * (r > 40) as u8, 15.0, 0.8)];
        for beat in [0.0, 3.0, 6.0, 8.0, 11.0, 14.0] {
            all.extend(c.iter().map(|p| (at + beat, p + 12, 2.6, 0.72)));
        }
        all
    }).collect();
    s.clip("piano", "Louder", CHORUS, 128.0, 0.0, &full);
    s.clip("piano", "Everyone", EVERYONE, 128.0, 0.0, &moved(&full, 0.0, 2));
    let last: Vec<N> = [vec![(128.0, 28, 32.0, 0.4), (128.5, 40, 32.0, 0.36)], [59u8, 64, 68, 71, 76, 80, 88].iter().enumerate().map(|(i, p)| (130.0 + i as f32 * 1.6, *p, 30.0 - i as f32, 0.34 - 0.02 * i as f32)).collect()].concat();
    s.clip("piano", "One hand again", AGAIN, 160.0, 0.0, &[soft(&moved(&first, 0.0, 2), 0.86), last].concat());

    s.real("cello", "cello", json!({"lfo1_rate": 5.2}), [0.0, -0.15, -20.0, -13.0]);
    let under = [(64.0, 54u8, 16.0, 0.5), (80.0, 52, 15.0, 0.5), (96.0, 55, 8.0, 0.55), (104.0, 50, 8.0, 0.5), (112.0, 52, 8.0, 0.55), (120.0, 57, 7.0, 0.45)];
    s.clip("cello", "Who listens", 0.0, 128.0, 0.0, &under);
    s.clip("cello", "Still here", AGAIN, 152.0, 0.0, &[moved(&under, 0.0, 2), vec![(128.0, 52, 20.0, 0.4)]].concat());
    s.real("violin", "violin", json!({}), [-3.0, 0.2, -20.0, -12.0]);
    let over = [(32.0, 78u8, 8.0, 0.45), (40.0, 74, 8.0, 0.45), (48.0, 79, 15.0, 0.5), (96.0, 83, 15.0, 0.5), (112.0, 81, 14.0, 0.45)];
    s.clip("violin", "Over it", AGAIN, 152.0, 0.0, &[moved(&over, 0.0, 2), vec![(128.0, 80, 20.0, 0.35)]].concat());
    s.loose("piano cello violin", 0.1);
}

/// Brushes, a double bass, and a clarinet that takes the tune.
fn cafe(s: &mut Song) {
    s.real("brushes", "brushes", json!({}), [3.0, 0.0, -16.0, -40.0]);
    let one = [(0.0, 51u8, 1.0, 0.5), (4.0, 51, 1.0, 0.62), (6.0, 51, 1.0, 0.42), (8.0, 51, 1.0, 0.5), (12.0, 51, 1.0, 0.62), (14.0, 51, 1.0, 0.42), (4.0, 44, 1.0, 0.5), (12.0, 44, 1.0, 0.5), (0.0, 36, 1.0, 0.36), (4.0, 38, 1.0, 0.38), (12.0, 38, 1.0, 0.45), (7.0, 38, 1.0, 0.2), (10.0, 36, 1.0, 0.3)];
    let mut beat = bars(8, &one);
    beat.extend([(120.0, 45, 1.0, 0.5), (121.0, 45, 1.0, 0.4), (122.0, 41, 1.0, 0.55), (124.0, 41, 1.0, 0.6), (126.0, 36, 1.0, 0.6), (0.0, 49, 4.0, 0.45)]);
    s.clip("brushes", "Brushes", CAFE, 128.0, 0.0, &swung(&beat));
    s.real("upright", "upright_bass", json!({}), [0.0, 0.0, -22.0, -50.0]);
    // four notes in each bar that walk to the next root
    let walk: [[u8; 4]; 8] = [[38, 42, 45, 40], [37, 40, 45, 36], [35, 38, 42, 33], [31, 35, 38, 43], [42, 45, 38, 41], [40, 43, 47, 42], [43, 38, 35, 32], [33, 37, 40, 37]];
    let walk: Vec<N> = walk.iter().enumerate().flat_map(|(b, w)| w.iter().enumerate().map(move |(i, p)| (b as f32 * BAR + i as f32 * 4.0, *p, 3.7, 0.62 + 0.08 * (i % 2) as f32))).chain([(62.0, 45, 1.2, 0.5), (126.0, 45, 1.4, 0.55)]).collect();
    s.clip("upright", "It walks", CAFE, 128.0, 0.0, &swung(&walk));
    s.real("archtop", "archtop", json!({}), [0.0, -0.4, -17.0, -30.0]);
    let four: Vec<N> = CHORDS.iter().enumerate().flat_map(|(b, c)| (0..4).flat_map(move |q| c.iter().map(move |p| (b as f32 * BAR + q as f32 * 4.0 + 0.06 * (*p - c[0]) as f32 / 4.0, *p, if q % 2 == 0 { 2.2 } else { 1.2 }, if q % 2 == 0 { 0.38 } else { 0.55 })))).collect();
    s.clip("archtop", "Four in a bar", CAFE, 128.0, 0.0, &four);
    s.real("vibes", "vibes", json!({"lfo2_rate": 5.5, "lfo2_pan": 0.5, "release": 2.0}), [0.0, 0.35, -18.0, -22.0]);
    let answer = [(10.0, 78u8, 2.0, 0.5), (12.0, 81, 2.0, 0.55), (14.0, 85, 6.0, 0.6), (42.0, 74, 2.0, 0.5), (44.0, 78, 2.0, 0.5), (46.0, 81, 6.0, 0.6), (58.0, 79, 2.0, 0.5), (60.0, 83, 6.0, 0.55), (90.0, 79, 2.0, 0.5), (92.0, 83, 2.0, 0.55), (94.0, 86, 6.0, 0.6), (120.0, 85, 2.0, 0.6), (122.0, 81, 2.0, 0.5), (124.0, 79, 2.0, 0.5), (126.0, 76, 2.0, 0.45)];
    s.clip("vibes", "Answers", CAFE, 128.0, 0.0, &swung(&answer));
    s.clip("vibes", "Far away", AGAIN + 32.0, 32.0, 0.0, &moved(&[(10.0, 74u8, 6.0, 0.35), (14.0, 78, 6.0, 0.35), (26.0, 79, 6.0, 0.32)], 0.0, 2));
    s.loose("upright archtop vibes", 0.08);
}

/// A guitar, an accordion, hands on skins, and all that can be carried in a bag.
fn square(s: &mut Song) {
    s.real("nylon", "nylon", json!({}), [3.0, -0.3, -18.0, -24.0]);
    let mut pick = Vec::new();
    for (b, (c, r)) in CHORDS.iter().zip(ROOTS).enumerate() {
        let at = b as f32 * BAR;
        let low = if r < 40 { r + 12 } else { r };
        for (i, (step, k)) in [(0.0, 9usize), (2.0, 1), (3.0, 2), (4.0, 0), (6.0, 2), (7.0, 1), (8.0, 9), (10.0, 2), (11.0, 1), (12.0, 0), (14.0, 2), (15.0, 1)].into_iter().enumerate() {
            pick.push((at + step, if k == 9 { low } else { c[k] + 12 * (k == 0) as u8 }, 4.0, if k == 9 { 0.75 } else { 0.5 + 0.06 * (i % 3) as f32 }));
        }
    }
    s.clip("nylon", "Fingers", SQUARE, 128.0, 0.0, &pick);
    s.clip("nylon", "Fingers", STAGE, 128.0, 0.0, &soft(&pick, 0.9));
    s.real("accordion", "accordion", json!({}), [-4.0, 0.3, -20.0, -24.0]);
    s.clip("accordion", "The tune", SQUARE, 128.0, 0.0, &part(&THEME, 0.0, 64.0));
    let pumps: Vec<N> = CHORDS[4..].iter().enumerate().flat_map(|(b, c)| c.iter().flat_map(move |p| [2.0, 6.0, 10.0, 14.0].map(|x| (b as f32 * BAR + 64.0 + x, *p, 1.4, 0.55)))).collect();
    s.clip("accordion", "Off the beat", SQUARE + 64.0, 64.0, 0.0, &part(&pumps, 64.0, 128.0));
    s.real("harmonica", "harmonica", json!({}), [-7.0, 0.1, -18.0, -16.0]);
    s.clip("harmonica", "The tune", SQUARE + 64.0, 64.0, 0.0, &moved(&part(&THEME, 64.0, 128.0), 0.0, 12));
    s.real("kalimba", "kalimba", json!({}), [0.0, -0.55, -18.0, -20.0]);
    s.clip("kalimba", "Thumbs", SQUARE, 128.0, 0.0, &broken(&CHORDS, 3.0, 3.0, 0.6, 12).into_iter().filter(|n| n.0 % BAR < 15.0).collect::<Vec<_>>());
    s.real("pan", "steelpan", json!({}), [-1.0, 0.55, -18.0, -20.0]);
    s.clip("pan", "Sun", SQUARE + 64.0, 64.0, 0.0, &broken(&CHORDS[4..], 2.0, 1.8, 0.55, 12));
    s.real("fiddle", "erhu", json!({"glide": 0.05, "keys": "legato"}), [-6.0, -0.15, -20.0, -14.0]);
    s.clip("fiddle", "From far", SQUARE + 32.0, 32.0, 0.0, &[(0.0, 74, 8.0, 0.6), (8.0, 78, 7.0, 0.7), (15.0, 76, 1.0, 0.5), (16.0, 74, 6.0, 0.7), (22.0, 71, 9.0, 0.6)]);
    s.real("reed", "recorder", json!({}), [-10.0, 0.4, -18.0, -16.0]);
    s.clip("reed", "A bird", SQUARE + 96.0, 32.0, 0.0, &[(6.0, 79, 1.0, 0.7), (7.0, 81, 1.0, 0.7), (8.0, 83, 6.0, 0.8), (16.0, 86, 4.0, 0.8), (20.0, 85, 2.0, 0.7), (22.0, 81, 6.0, 0.7)]);
    // the hands are a kit on the pads: congas and bongos do not fall on the keys of the others
    s.real("hands", "hands", json!({}), [2.0, 0.0, -17.0, -30.0]);
    let one = [
        (0.0, 36u8, 1.0, 0.75), (6.0, 36, 1.0, 0.55), (10.0, 36, 1.0, 0.6), (4.0, 38, 1.0, 0.6), (12.0, 38, 1.0, 0.65),
        (0.0, 64, 1.0, 0.6), (3.0, 63, 1.0, 0.45), (4.0, 62, 1.0, 0.7), (6.0, 63, 1.0, 0.55), (7.0, 63, 1.0, 0.4), (10.0, 64, 1.0, 0.7), (11.0, 64, 1.0, 0.5), (12.0, 62, 1.0, 0.7), (14.0, 63, 1.0, 0.65), (15.0, 63, 1.0, 0.45),
        (0.0, 75, 1.0, 0.55), (6.0, 75, 1.0, 0.5), (12.0, 75, 1.0, 0.55), (4.0, 39, 1.0, 0.5), (12.0, 39, 1.0, 0.5),
    ];
    let shake: Vec<N> = (0..16).map(|i| (i as f32, if i % 2 == 0 { 70 } else { 82 }, 0.8, if i % 4 == 0 { 0.7 } else { 0.42 })).collect();
    let mut skins = bars(8, &[&one[..], &shake].concat());
    skins.extend([(60.0, 60, 1.0, 0.7), (61.0, 60, 1.0, 0.5), (62.0, 61, 1.0, 0.75), (63.0, 61, 1.0, 0.6), (120.0, 60, 1.0, 0.7), (121.0, 60, 1.0, 0.6), (122.0, 60, 1.0, 0.8), (123.0, 61, 1.0, 0.7), (124.0, 61, 1.0, 0.8), (125.0, 64, 1.0, 0.8), (126.0, 64, 1.0, 0.9), (0.0, 84, 8.0, 0.6), (112.0, 58, 4.0, 0.6)]);
    s.clip("hands", "Skins", SQUARE, 128.0, 0.0, &skins);
    s.clip("hands", "With the band", CHORUS, 256.0, 16.0, &[&shake[..], &[(4.0, 54, 1.0, 0.8), (12.0, 54, 1.0, 0.85), (3.0, 63, 1.0, 0.5), (6.0, 62, 1.0, 0.6), (11.0, 63, 1.0, 0.5), (14.0, 64, 1.0, 0.7)]].concat());
    s.loose("nylon accordion kalimba pan hands", 0.08);
}

/// The strings: long, short, plucked and trembling.
fn hall(s: &mut Song) {
    let low = |roots: &[u8], v: f32| -> Vec<N> { roots.iter().enumerate().flat_map(|(b, r)| [(b as f32 * BAR, *r, 15.6, v), (b as f32 * BAR, r + 12, 15.6, v * 0.9)]).collect() };
    let high = |c: &[&[u8]], v: f32, up: i32| -> Vec<N> { moved(&chords(BAR, v, c), 0.0, up) };
    s.real("strings", "strings", json!({"attack": 0.06, "release": 0.5}), [-1.0, 0.0, -30.0, -12.0]);
    s.clip("strings", "Long", HALL, 128.0, 0.0, &[low(&LOWS, 0.6), high(&DARK, 0.55, 0), high(&DARK, 0.5, 12)].concat());
    s.clip("strings", "The tune", TURN, 128.0, 0.0, &[low(&ROOTS, 0.75), high(&CHORDS, 0.65, 0), moved(&THEME, 0.0, 12), soft(&moved(&THEME, 0.0, 24), 0.85)].concat());
    s.clip("strings", "Under the band", CHORUS, 128.0, 0.0, &[high(&CHORDS, 0.7, 12), soft(&moved(&THEME, 0.0, 24), 0.8)].concat());
    s.clip("strings", "Everyone", EVERYONE, 128.0, 0.0, &moved(&[low(&ROOTS, 0.8), high(&CHORDS, 0.75, 12), moved(&THEME, 0.0, 12), moved(&THEME, 0.0, 24)].concat(), 0.0, 2));
    s.clip("strings", "They stay", AGAIN + 64.0, 88.0, 0.0, &[soft(&moved(&part(&high(&CHORDS, 0.3, 12), 64.0, 128.0), 0.0, 2), 1.0), vec![(64.0, 40, 22.0, 0.3), (64.0, 59, 22.0, 0.3), (64.0, 64, 22.0, 0.3), (64.0, 68, 22.0, 0.3)]].concat());
    s.real("spic", "strings_spic", json!({}), [-2.0, 0.0, -30.0, -15.0]);
    let run = |c: &[&[u8]], r: &[u8], v: f32| -> Vec<N> { [broken(c, 2.0, 1.5, v, 0), broken(c, 1.0, 0.8, v * 0.72, 12), bass(r, &[(0.0, 12, 1.5, v), (4.0, 12, 1.5, v * 0.8), (6.0, 12, 1.5, v * 0.8), (8.0, 12, 1.5, v * 0.95), (12.0, 12, 1.5, v * 0.8), (14.0, 12, 1.5, v * 0.85)])].concat() };
    s.clip("spic", "They run", HALL, 128.0, 0.0, &run(&DARK, &LOWS, 0.75));
    s.clip("spic", "They run", TURN, 128.0, 0.0, &run(&CHORDS, &ROOTS, 0.8));
    s.clip("spic", "They run", EVERYONE, 128.0, 0.0, &moved(&run(&CHORDS, &ROOTS, 0.85), 0.0, 2));
    s.real("pizz", "strings_pizz", json!({}), [-1.0, 0.0, -26.0, -15.0]);
    let toes = |c: &[&[u8]], r: &[u8]| [broken(c, 4.0, 2.0, 0.55, 12), bass(r, &[(0.0, 12, 2.0, 0.65), (8.0, 19, 2.0, 0.55)])].concat();
    s.clip("pizz", "On their toes", SQUARE + 64.0, 64.0, 0.0, &toes(&CHORDS[4..], &ROOTS[4..]));
    s.clip("pizz", "On their toes", STAGE, 128.0, 0.0, &toes(&CHORDS, &ROOTS));
    s.real("trem", "strings_trem", json!({"attack": 1.2}), [-9.0, 0.0, -30.0, -12.0]);
    s.clip("trem", "It comes", HALL - 32.0, 32.0, 0.0, &[(0.0, 47, 16.0, 0.4), (0.0, 59, 16.0, 0.4), (16.0, 45, 16.0, 0.5), (16.0, 64, 16.0, 0.5), (16.0, 69, 16.0, 0.6)]);
    s.clip("trem", "It comes", TURN - 32.0, 32.0, 0.0, &[(0.0, 71, 16.0, 0.6), (0.0, 74, 16.0, 0.6), (16.0, 70, 16.0, 0.75), (16.0, 73, 16.0, 0.75), (16.0, 78, 16.0, 0.75)]);
    s.clip("trem", "It comes", EVERYONE - 32.0, 32.0, 0.0, &[(0.0, 71, 16.0, 0.6), (0.0, 74, 16.0, 0.6), (16.0, 69, 16.0, 0.8), (16.0, 73, 16.0, 0.8), (16.0, 76, 16.0, 0.8)]);
    s.real("harp", "harp", json!({}), [-3.0, -0.45, -26.0, -14.0]);
    let sweep = |from: u8, scale: [u8; 7], n: usize, start: f32| -> Vec<N> { (0..n).map(|i| (start + i as f32 * 0.42, from + 12 * (i / 7) as u8 + scale[i % 7], 8.0, 0.45 + 0.02 * i as f32)).collect() };
    s.clip("harp", "It opens", HALL - 16.0, 16.0, 0.0, &sweep(47, [0, 2, 3, 5, 7, 8, 10], 24, 5.0));
    s.clip("harp", "It opens", TURN - 16.0, 16.0, 0.0, &sweep(42, [0, 1, 4, 5, 7, 8, 10], 24, 5.0));
    s.clip("harp", "Waves", TURN, 128.0, 0.0, &broken(&CHORDS, 2.0, 6.0, 0.5, 12));
    s.clip("harp", "It opens", EVERYONE - 16.0, 16.0, 0.0, &sweep(45, [0, 2, 4, 5, 7, 9, 10], 24, 5.0));
    s.clip("harp", "Waves", EVERYONE, 128.0, 0.0, &moved(&broken(&CHORDS, 2.0, 6.0, 0.6, 12), 0.0, 2));
    s.clip("harp", "The last one", AGAIN + 96.0, 56.0, 0.0, &moved(&[(0.0, 55, 8.0, 0.4), (2.0, 62, 8.0, 0.4), (4.0, 67, 8.0, 0.4), (16.0, 57, 8.0, 0.4), (18.0, 64, 8.0, 0.4), (20.0, 69, 8.0, 0.4)], 0.0, 2));
}

/// Metal and wood.
fn winds(s: &mut Song) {
    s.real("clarinet", "clarinet", json!({}), [-2.0, 0.12, -18.0, -22.0]);
    // it bends the tune a little
    let mut own: Vec<N> = THEME.iter().map(|&(st, p, l, v)| (st, p, l * 0.92, v * 0.9)).collect();
    own.extend([(15.0, 68, 1.0, 0.4), (62.5, 68, 1.4, 0.5), (110.0, 73, 1.8, 0.6)]);
    s.clip("clarinet", "The tune", CAFE, 128.0, 0.0, &swung(&own));
    s.real("horns", "horn", json!({"attack": 0.03}), [1.0, -0.3, -30.0, -11.0]);
    s.clip("horns", "The call", HALL, 128.0, 0.0, &CALL);
    s.clip("horns", "The tune", TURN, 128.0, 0.0, &[THEME.to_vec(), soft(&chords(BAR, 0.6, &CHORDS), 0.8)].concat());
    s.clip("horns", "Everyone", EVERYONE, 128.0, 0.0, &moved(&THEME, 0.0, 2));
    s.real("brass", "brass", json!({"attack": 0.03}), [-5.0, 0.25, -30.0, -13.0]);
    let wall = |c: &[&[u8]], r: &[u8], v: f32| -> Vec<N> { [chords(BAR, v, c), r.iter().enumerate().map(|(b, r)| (b as f32 * BAR, if *r < 36 { *r + 12 } else { *r }, 15.0, v)).collect()].concat() };
    s.clip("brass", "Behind the horns", HALL + 64.0, 64.0, 0.0, &wall(&DARK[4..], &LOWS[4..], 0.55));
    s.clip("brass", "The wall", TURN, 128.0, 0.0, &wall(&CHORDS, &ROOTS, 0.6));
    s.clip("brass", "Everyone", EVERYONE, 128.0, 0.0, &moved(&[wall(&CHORDS, &ROOTS, 0.75), moved(&THEME, 0.0, 12)].concat(), 0.0, 2));
    s.real("stabs", "brass_stac", json!({}), [-3.0, 0.2, -20.0, -17.0]);
    let hit = |at: f32, c: &[u8], v: f32| -> Vec<N> { c.iter().flat_map(|p| [(at, *p, 1.2, v), (at, p + 12, 1.2, v)]).collect() };
    let stabs = |c: &[&[u8]], v: f32| -> Vec<N> { c.iter().enumerate().flat_map(|(b, c)| { let at = b as f32 * BAR; if b % 2 == 0 { [hit(at + 6.0, c, v), hit(at + 14.0, c, v * 0.9)].concat() } else { [hit(at + 3.0, c, v * 0.9), hit(at + 6.0, c, v), hit(at + 10.0, c, v * 0.85)].concat() } }).collect() };
    s.clip("stabs", "Hits", HALL + 64.0, 64.0, 0.0, &stabs(&DARK[4..], 0.75));
    s.clip("stabs", "Hits", CHORUS, 128.0, 0.0, &stabs(&CHORDS, 0.85));
    s.clip("stabs", "Hits", EVERYONE, 128.0, 0.0, &moved(&stabs(&CHORDS, 0.9), 0.0, 2));
    s.real("winds", "winds", json!({}), [-5.0, -0.1, -30.0, -14.0]);
    s.clip("winds", "Over the strings", HALL + 32.0, 96.0, 0.0, &moved(&part(&CALL, 32.0, 128.0), 0.0, 12));
    s.clip("winds", "The tune", TURN, 128.0, 0.0, &[moved(&THEME, 0.0, 12), high_thirds()].concat());
    s.clip("winds", "Everyone", EVERYONE, 128.0, 0.0, &moved(&[moved(&THEME, 0.0, 12), high_thirds()].concat(), 0.0, 2));
    s.real("flute", "flute", json!({}), [-6.0, -0.25, -22.0, -13.0]);
    let bird = [(56.0, 79u8, 2.0, 0.6), (58.0, 81, 2.0, 0.65), (60.0, 83, 2.0, 0.7), (62.0, 86, 2.0, 0.75), (64.0, 86, 10.0, 0.8), (108.0, 83, 1.0, 0.7), (109.0, 85, 1.0, 0.7), (110.0, 86, 1.0, 0.75), (111.0, 88, 1.0, 0.8), (112.0, 90, 6.0, 0.8), (118.0, 88, 9.0, 0.75)];
    s.clip("flute", "A bird", TURN, 128.0, 0.0, &bird);
    s.clip("flute", "A bird", AGAIN + 16.0, 24.0, 0.0, &moved(&[(8.0, 73, 3.0, 0.4), (11.0, 76, 3.0, 0.45), (14.0, 81, 9.0, 0.5)], 0.0, 2));
    s.real("piccolo", "piccolo", json!({}), [-14.0, 0.3, -24.0, -14.0]);
    s.clip("piccolo", "Over all", EVERYONE, 128.0, 0.0, &moved(&bird, 0.0, 14));
    s.real("sax", "sax", json!({"keys": "legato", "glide": 0.02}), [-5.5, 0.1, -16.0, -20.0]);
    let solo = [
        (2.0, 66u8, 2.0, 0.7), (4.0, 69, 3.0, 0.8), (7.0, 71, 1.0, 0.65), (8.0, 69, 6.0, 0.8), (18.0, 64, 2.0, 0.7), (20.0, 69, 3.0, 0.8), (23.0, 67, 1.0, 0.6), (24.0, 64, 6.0, 0.75),
        (32.0, 74, 6.0, 0.9), (38.0, 73, 1.0, 0.7), (39.0, 71, 1.0, 0.7), (40.0, 66, 6.0, 0.8), (50.0, 71, 2.0, 0.8), (52.0, 74, 2.0, 0.85), (54.0, 76, 2.0, 0.85), (56.0, 74, 6.0, 0.9),
        (64.0, 78, 8.0, 1.0), (72.0, 76, 2.0, 0.85), (74.0, 74, 2.0, 0.8), (76.0, 71, 4.0, 0.8), (82.0, 67, 2.0, 0.7), (84.0, 71, 2.0, 0.8), (86.0, 74, 2.0, 0.85), (88.0, 76, 7.0, 0.95),
        (96.0, 79, 6.0, 1.0), (102.0, 78, 2.0, 0.9), (104.0, 76, 2.0, 0.85), (106.0, 74, 6.0, 0.9), (112.0, 73, 4.0, 0.85), (116.0, 76, 4.0, 0.9), (120.0, 81, 8.0, 1.0),
    ];
    s.clip("sax", "By itself", STAGE, 128.0, 0.0, &solo);
    s.clip("sax", "Everyone", EVERYONE + 64.0, 64.0, 0.0, &moved(&part(&solo, 64.0, 128.0), 0.0, 2));
    s.loose("clarinet sax flute", 0.08);
}

/// A third over the tune, in its scale.
fn high_thirds() -> Vec<N> {
    const SCALE: [u8; 7] = [1, 2, 4, 6, 7, 9, 11];
    THEME.iter().map(|&(s, p, l, v)| {
        let up = (p + 1..).filter(|q| SCALE.contains(&(q % 12))).nth(1).expect("there are more keys");
        (s, up + 12, l, v * 0.8)
    }).collect()
}

/// What is struck behind the orchestra.
fn beaten(s: &mut Song) {
    s.real("timpani", "timpani", json!({}), [1.0, 0.15, -30.0, -13.0]);
    let in_range = |r: u8| if r < 38 { r + 12 } else { r };
    let boom = |r: &[u8], v: f32| -> Vec<N> { r.iter().enumerate().flat_map(|(b, r)| { let (at, p) = (b as f32 * BAR, in_range(*r)); let mut one = vec![(at, p, 8.0, v)]; if b % 2 == 1 { one.extend([(at + 10.0, p, 2.0, v * 0.6), (at + 12.0, p, 2.0, v * 0.75), (at + 14.0, p, 2.0, v * 0.9)]); } one }).collect() };
    let roll = |p: u8, from: f32| -> Vec<N> { (0..24).map(|i| (from + i as f32 * 0.66, p, 1.0, 0.3 + 0.028 * i as f32)).collect() };
    s.clip("timpani", "The hall", HALL, 128.0, 0.0, &[boom(&LOWS, 0.8), roll(42, 112.0)].concat());
    s.clip("timpani", "The doors", TURN, 128.0, 0.0, &boom(&ROOTS, 0.9));
    s.clip("timpani", "A roll", EVERYONE - 16.0, 16.0, 0.0, &roll(45, 0.0));
    s.clip("timpani", "Everyone", EVERYONE, 128.0, 0.0, &moved(&boom(&ROOTS, 0.95), 0.0, 2));
    s.real("battery", "battery", json!({}), [2.0, 0.0, -30.0, -13.0]);
    let march = [(0.0, 38u8, 1.0, 0.6), (3.0, 38, 1.0, 0.35), (4.0, 38, 1.0, 0.55), (6.0, 38, 1.0, 0.4), (7.0, 38, 1.0, 0.4), (8.0, 38, 1.0, 0.6), (11.0, 38, 1.0, 0.35), (12.0, 38, 1.0, 0.6), (13.0, 38, 1.0, 0.4), (14.0, 38, 1.0, 0.5), (15.0, 38, 1.0, 0.45)];
    let mut first = [bars(8, &[(0.0, 36, 8.0, 0.8)]), moved(&bars(4, &march), 64.0, 0)].concat();
    first.extend([(0.0, 52, 32.0, 0.6), (64.0, 49, 8.0, 0.7), (112.0, 39, 14.0, 0.5)]);
    s.clip("battery", "The hall", HALL, 128.0, 0.0, &first);
    s.clip("battery", "It swells", HALL - 32.0, 32.0, 0.0, &[(6.0, 56, 24.0, 0.7)]);
    s.clip("battery", "It swells", EVERYONE - 32.0, 32.0, 0.0, &[(8.0, 56, 24.0, 0.8)]);
    let mut second = bars(8, &[(0.0, 36, 8.0, 0.9), (8.0, 36, 8.0, 0.6), (4.0, 81, 4.0, 0.5), (12.0, 81, 4.0, 0.5)]);
    second.extend([(0.0, 49, 10.0, 0.95), (64.0, 57, 10.0, 0.9), (0.0, 52, 32.0, 0.8)]);
    second.extend(moved(&march, 112.0, 0));
    s.clip("battery", "The doors", TURN, 128.0, 0.0, &second);
    s.clip("battery", "Everyone", EVERYONE, 128.0, 0.0, &second);
    s.real("glock", "glockenspiel", json!({}), [-7.0, 0.4, -26.0, -14.0]);
    s.clip("glock", "Light", TURN, 128.0, 0.0, &moved(&THEME, 0.0, 24));
    s.clip("glock", "Light", EVERYONE, 128.0, 0.0, &moved(&THEME, 0.0, 26));
    s.real("marimba", "marimba", json!({}), [0.0, -0.5, -20.0, -20.0]);
    s.clip("marimba", "Wood", SQUARE, 128.0, 0.0, &broken(&CHORDS, 2.0, 1.5, 0.5, 0));
    s.clip("marimba", "Wood", STAGE, 128.0, 0.0, &broken(&CHORDS, 1.0, 1.0, 0.42, 12));
    s.real("bells", "bells", json!({}), [-2.0, -0.35, -30.0, -12.0]);
    s.clip("bells", "The hour", EVERYONE, 128.0, 0.0, &[(0.0, 64, 16.0, 0.8), (16.0, 71, 16.0, 0.7), (32.0, 61, 16.0, 0.7), (48.0, 69, 16.0, 0.7), (64.0, 71, 16.0, 0.8), (80.0, 66, 16.0, 0.7), (96.0, 69, 16.0, 0.7), (112.0, 71, 16.0, 0.8)]);
    s.real("chimes", "handbells", json!({}), [-9.0, 0.3, -24.0, -13.0]);
    s.clip("chimes", "Goodnight", AGAIN, 152.0, 0.0, &moved(&[(0.0, 78, 8.0, 0.4), (32.0, 74, 8.0, 0.35), (64.0, 81, 8.0, 0.4), (96.0, 79, 8.0, 0.35), (128.0, 78, 16.0, 0.4), (132.0, 81, 16.0, 0.35), (136.0, 86, 16.0, 0.35)], 0.0, 2));
    s.real("organ", "church", json!({"release": 1.2}), [-14.0, 0.0, -30.0, -14.0]);
    s.clip("organ", "All the stops", EVERYONE, 128.0, 0.0, &moved(&[chords(BAR, 0.8, &CHORDS), ROOTS.iter().enumerate().map(|(b, r)| (b as f32 * BAR, *r, 15.7, 0.8)).collect()].concat(), 0.0, 2));
}

/// The band: what is loud by itself, and two that are calculated.
fn stage(s: &mut Song) {
    s.lone("drums", "rock", json!({}), [3.0, 0.0, -18.0, -40.0]);
    s.add("comp", "drums_comp", "Drums, snap", json!({"mix": 0.9}));
    s.add("drum_bus", "drums_room", "The room comes up", json!({"clip": 4, "level": -5, "snap": 3}));
    s.chain("drums drums_comp drums_room drums_ch");
    let hats = |v: f32| -> Vec<N> { (0..8).map(|i| (i as f32 * 2.0, 42, 1.0, if i % 2 == 0 { v } else { v * 0.6 })).collect() };
    let verse = [&hats(0.75)[..], &[(0.0, 36, 1.0, 0.85), (7.0, 36, 1.0, 0.6), (10.0, 36, 1.0, 0.8), (4.0, 38, 1.0, 0.85), (12.0, 38, 1.0, 0.88), (9.0, 38, 1.0, 0.22), (15.0, 38, 1.0, 0.25)]].concat();
    let ride: Vec<N> = (0..8).map(|i| (i as f32 * 2.0, if i % 2 == 0 { 53 } else { 51 }, 1.0, if i % 2 == 0 { 0.7 } else { 0.55 })).collect();
    let loud = [&ride[..], &[(0.0, 36, 1.0, 1.0), (3.0, 36, 1.0, 0.7), (6.0, 36, 1.0, 0.85), (10.0, 36, 1.0, 0.95), (4.0, 38, 1.0, 1.0), (12.0, 38, 1.0, 1.0), (4.0, 40, 1.0, 0.7), (12.0, 40, 1.0, 0.75), (14.0, 46, 2.0, 0.6)]].concat();
    let fill = |v: f32| -> Vec<N> { [(0.0, 38u8), (1.0, 38), (2.0, 48), (3.0, 48), (4.0, 48), (5.0, 45), (6.0, 45), (7.0, 45), (8.0, 41), (9.0, 41), (10.0, 36), (11.0, 41)].iter().map(|&(x, p)| (x + 4.0, p, 1.0, v * (0.7 + x * 0.025))).collect() };
    let mut first = part(&bars(8, &verse), 0.0, 116.0);
    first.extend(moved(&fill(0.95), 112.0, 0));
    first.push((0.0, 49, 8.0, 0.85));
    s.clip("drums", "Verse", STAGE, 128.0, 0.0, &first);
    let mut second = part(&bars(8, &loud), 0.0, 116.0);
    second.extend(moved(&fill(1.0), 112.0, 0));
    second.extend([(0.0, 49, 8.0, 0.95), (64.0, 57, 8.0, 0.95), (32.0, 57, 8.0, 0.8), (96.0, 49, 8.0, 0.8)]);
    s.clip("drums", "Louder", CHORUS, 128.0, 0.0, &second);
    s.clip("drums", "Everyone", EVERYONE, 132.0, 0.0, &[second.clone(), vec![(128.0, 49, 4.0, 1.0), (128.0, 57, 4.0, 1.0), (128.0, 36, 4.0, 1.0)]].concat());
    s.clip("drums", "They get ready", STAGE - 16.0, 16.0, 0.0, &fill(0.9));

    // the same recordings through the converters of the machine of the eighties
    s.ops.push(json!({"op": "add", "kind": "beat_drum", "id": "machine"}));
    s.ops.push(json!({"op": "library", "id": "machine", "sound": "jazz"}));
    s.add("channel", "machine_ch", "", json!({"level": -9, "pan": -0.1, "send1": -12}));
    s.wire("machine.out>machine_ch.in");
    s.clip("machine", "Eight bits", STAGE, 256.0, 16.0, &[hits(39, 0.8, &[4.0, 12.0]), hits(37, 0.6, &[3.0, 6.0, 11.0]), hits(38, 0.7, &[4.0, 12.0])].concat());
    // and those of the hands on the pads
    s.ops.push(json!({"op": "add", "kind": "pads", "id": "claps"}));
    s.ops.push(json!({"op": "library", "id": "claps", "sound": "hands"}));
    s.add("channel", "claps_ch", "", json!({"level": -3, "send1": -10, "send2": -18}));
    s.wire("claps.out>claps_ch.in");
    s.clip("claps", "All of them", CHORUS + 64.0, 192.0, 16.0, &hits(39, 0.85, &[4.0, 12.0]));

    s.lone("bass", "bass", json!({}), [3.0, 0.0, -60.0, -60.0]);
    s.add("amp", "bass_amp", "Round bass", json!({"mix": 0.6}));
    s.add("comp", "bass_comp", "Bass, firm", json!({}));
    s.chain("bass bass_amp bass_comp bass_ch");
    let low: Vec<u8> = ROOTS.iter().map(|r| if *r > 40 { r - 12 } else { *r }).collect();
    let groove = [(0.0, 0, 2.6, 0.9), (3.0, 0, 0.9, 0.6), (6.0, 12, 1.5, 0.75), (8.0, 0, 1.6, 0.8), (10.0, 0, 2.4, 0.85), (14.0, 7, 1.6, 0.7)];
    let eights: Vec<(f32, i32, f32, f32)> = (0..8).map(|i| (i as f32 * 2.0, 0, 1.85, if i % 2 == 0 { 0.95 } else { 0.8 })).collect();
    s.clip("bass", "Verse", STAGE, 128.0, 0.0, &bass(&low, &groove));
    s.clip("bass", "Louder", CHORUS, 128.0, 0.0, &bass(&low, &eights));
    s.clip("bass", "Everyone", EVERYONE, 132.0, 0.0, &moved(&[bass(&low, &eights), vec![(128.0, 38, 4.0, 1.0)]].concat(), 0.0, 2));

    // three guitars from two sounds: one scratches and two make a wall
    strung(s, "scratch", "Scratching", json!({"take": 5}), [0.0, -0.6, -18.0, -40.0]);
    s.add("amp", "scratch_amp", "Glass clean", json!({}));
    s.chain("scratch scratch_amp scratch_ch");
    // the arm goes on in all of the sixteenths, and the fingers only let some of them sound
    let funk: Vec<N> = CHORDS.iter().enumerate().flat_map(|(b, c)| (0..16).filter(move |x| (x * 7 + b) % 11 != 5).flat_map(move |x| {
        let v = match x { 0 => 0.8, 3 | 10 => 0.9, 6 | 13 => 0.75, _ => [0.25, 0.4, 0.32][(x + b) % 3] };
        c.iter().map(move |p| (b as f32 * BAR + x as f32, *p, if v > 0.6 { 0.85 } else { 0.5 }, v))
    })).collect();
    s.clip("scratch", "It scratches", STAGE, 128.0, 0.0, &by_hand(&funk, 4, 0.06));
    for (id, pan, late) in [("wall", -0.85, 0.0), ("other_wall", 0.85, 0.09)] {
        strung(s, id, "Riff", json!({"take": if late > 0.0 { 7 } else { 2 }, "pickup": if late > 0.0 { "both" } else { "bridge" }}), [-3.5, pan, -22.0, -40.0]);
        s.add("amp", &format!("{id}_amp"), "Rhythm wall", json!({"gain": if late > 0.0 { 0.6 } else { 0.66 }, "cab": if late > 0.0 { "2x12" } else { "4x12 closed" }}));
        s.chain(&format!("{id} {id}_amp {id}_ch"));
        // fifths, which are what an amplifier likes
        let fifth = |up: u8| -> Vec<N> { ROOTS.iter().enumerate().flat_map(|(b, r)| { let r = if *r < 38 { r + 12 } else { *r } + up; [0.0, 3.0, 6.0, 8.0, 11.0, 14.0].into_iter().flat_map(move |x| [r, r + 7, r + 12].map(|p| (b as f32 * BAR + x + late, p, if x == 0.0 || x == 8.0 { 2.8 } else { 1.9 }, 0.8))) }).collect() };
        s.clip(id, "The wall", CHORUS, 128.0, 0.0, &by_hand(&fifth(0), pan.to_bits(), 0.07));
        s.clip(id, "Everyone", EVERYONE, 136.0, 0.0, &by_hand(&[fifth(2), vec![(128.0, 40, 8.0, 0.9), (128.0, 47, 8.0, 0.9), (128.0, 52, 8.0, 0.9)]].concat(), pan.to_bits() + 1, 0.07));
    }
    strung(s, "solo", "By strength", json!({"take": 3}), [-4.4, 0.12, -16.0, -18.0]);
    s.add("amp", "solo_amp", "Singing lead", json!({}));
    s.chain("solo solo_amp solo_ch");
    s.clip("solo", "The tune", CHORUS, 128.0, 0.0, &moved(&THEME, 0.0, 0));

    s.real("tines", "tines", json!({"lfo2_rate": 4.5, "lfo2_pan": 0.7, "chorus": 0.3}), [-1.0, 0.3, -18.0, -24.0]);
    let seat: Vec<N> = CHORDS.iter().enumerate().flat_map(|(b, c)| [c[0], c[1], c[2], c[1] + 12].into_iter().flat_map(move |p| [(b as f32 * BAR, p, 5.5, 0.6), (b as f32 * BAR + 6.0, p, 9.0, 0.5)])).collect();
    s.clip("tines", "Seventies", STAGE, 128.0, 0.0, &seat);

    // nobody gives away a choir, so this one is calculated, and so is what shines behind
    s.add("choir", "choir", "Women ah", json!({}));
    s.add("channel", "choir_ch", "", json!({"level": -9, "send2": -12}));
    s.wire("choir.out>choir_ch.in");
    s.clip("choir", "The doors open", TURN, 128.0, 0.0, &moved(&chords(BAR, 0.7, &CHORDS), 0.0, 12));
    s.clip("choir", "Everyone", EVERYONE, 128.0, 0.0, &moved(&[chords(BAR, 0.8, &CHORDS), THEME.to_vec()].concat(), 0.0, 14));
    s.moves("choir_ch", "level", &[(TURN, -9.0), (EVERYONE - 1.0, -9.0), (EVERYONE, -16.0)]);
    s.add("prism", "shine", "super saw", json!({"f1_type": "lp24", "f1_cutoff": 1500, "e1_attack": 0.3, "e1_release": 0.5}));
    s.add("channel", "shine_ch", "", json!({"level": -16, "send2": -14, "hpf_on": "on", "hpf": 250}));
    s.wire("shine.out>shine_ch.in");
    s.clip("shine", "Behind", CHORUS, 256.0, 0.0, &[moved(&chords(BAR, 0.7, &CHORDS), 0.0, 12), moved(&chords(BAR, 0.7, &CHORDS), 128.0, 14)].concat());
    s.moves("shine", "f1_cutoff", &[(CHORUS, 700.0), (EVERYONE - 1.0, 5000.0), (EVERYONE, 3500.0), (AGAIN, 7000.0)]);
    s.loose("drums bass scratch tines", 0.04);
}

fn desk(s: &mut Song) {
    s.add("space", "room", "Orchestra", json!({"mix": 1, "low": 180, "size": 0.35}));
    s.add("space", "hall", "Orchestra", json!({"mix": 1, "low": 130}));
    s.wire("out.send1>room.in room.out>out.return1 out.send2>hall.in hall.out>out.return2");
    // the orchestra and the band are two groups
    for (group, name, params, ids) in [
        ("orchestra", "Orchestra", json!({"level": 0}), "strings spic pizz trem harp horns brass stabs winds flute piccolo timpani battery glock bells organ"),
        ("band", "Band", json!({"level": 2.5}), "drums machine claps bass scratch wall other_wall solo tines"),
    ] {
        s.add("channel", group, "", params);
        s.ops.push(json!({"op": "track", "id": group, "name": name}));
        for id in ids.split_whitespace() {
            s.ops.push(json!({"op": "route", "id": format!("{id}_ch"), "to": group}));
        }
    }
    s.moves("orchestra", "level", &[(0.0, -1.5), (EVERYONE - 1.0, -1.5), (EVERYONE, -2.5)]);
    s.moves("piano_ch", "level", &[(0.0, 3.0), (CHORUS - 1.0, 3.0), (CHORUS, -3.0), (AGAIN - 1.0, -3.0), (AGAIN, 3.0)]);
    s.add("tape", "master_tape", "Studio, 30 ips", json!({}));
    s.add("finisher", "loud", "Only finish", json!({"warm": -1, "clear": 1.5, "air": -3, "shine": 0.15, "gain": 4.2, "dense": 0.2}));
    s.wire("out.insert_send>master_tape.in master_tape.out>loud.in loud.out>out.insert_return");
    s.set("out", json!({"comp_on": "on", "comp_threshold": -12, "comp_ratio": "2:1", "comp_attack": "30 ms", "comp_release": "0.3 s"}));
    s.color(2, "piano upright archtop tines nylon scratch wall other_wall solo bass");
    s.color(5, "strings spic pizz trem harp cello violin fiddle");
    s.color(8, "horns brass stabs sax");
    s.color(10, "winds flute piccolo clarinet reed harmonica accordion");
    s.color(1, "drums brushes hands machine claps timpani battery");
    s.color(12, "vibes marimba glock bells chimes kalimba pan");
    s.color(14, "choir shine organ");
}

//! 82 bpm, G minor. Late, slow and close: everything is in the same small room.

use super::{N, Song, chords, lazy, moved, row, softer, times};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;
/// Where each part starts.
const VERSE: f32 = 4.0 * BAR;
const SECOND: f32 = 12.0 * BAR;
const CHORUS: f32 = 20.0 * BAR;
const BETWEEN: f32 = 28.0 * BAR;
const THIRD: f32 = 32.0 * BAR;
const AGAIN: f32 = 40.0 * BAR;
const BRIDGE: f32 = 48.0 * BAR;
const LAST: f32 = 56.0 * BAR;
const OUT: f32 = 64.0 * BAR;
const END: f32 = 72.0 * BAR;

/// How late the sixteenths are.
const LATE: f32 = 0.24;

/// G minor, E flat, C minor and D with a bitter ninth: two bars each.
const VERSES: [&[u8]; 4] = [&[58, 62, 65, 69], &[55, 58, 62, 65], &[58, 62, 63, 67], &[54, 60, 63, 65]];
const VERSE_ROOTS: [u8; 4] = [31, 39, 36, 38];
/// One bar each.
const OPEN: [&[u8]; 8] = [&[58, 62, 63, 67], &[57, 60, 62, 65], &[58, 62, 65, 69], &[57, 62, 65, 70], &[58, 62, 63, 67], &[57, 60, 62, 69], &[54, 57, 60, 65], &[58, 62, 65, 67]];
const OPEN_ROOTS: [u8; 8] = [39, 41, 31, 34, 39, 41, 38, 31];
/// Two bars each.
const FAR: [&[u8]; 4] = [&[58, 62, 63, 67], &[58, 62, 65, 69], &[56, 60, 63, 67], &[54, 57, 60, 67]];
const FAR_ROOTS: [u8; 4] = [36, 31, 32, 38];

/// Four lines, of seven, seven, seven and six syllables.
const LINES: [N; 27] = [
    (2.0, 62, 1.9, 0.6), (4.0, 67, 3.8, 0.8), (8.0, 65, 1.9, 0.6), (10.0, 62, 1.9, 0.55), (12.0, 65, 1.9, 0.6), (14.0, 67, 3.8, 0.75), (18.0, 62, 9.0, 0.6),
    (34.0, 63, 1.9, 0.6), (36.0, 63, 2.8, 0.7), (39.0, 62, 0.9, 0.5), (40.0, 67, 2.8, 0.8), (43.0, 65, 0.9, 0.6), (44.0, 65, 3.8, 0.65), (48.0, 62, 10.0, 0.65),
    (66.0, 60, 1.9, 0.55), (68.0, 63, 3.8, 0.75), (72.0, 62, 1.9, 0.6), (74.0, 60, 1.9, 0.55), (76.0, 63, 1.9, 0.6), (78.0, 65, 3.8, 0.8), (82.0, 63, 9.0, 0.65),
    (98.0, 62, 1.9, 0.6), (100.0, 62, 1.9, 0.6), (102.0, 63, 1.9, 0.65), (104.0, 66, 3.8, 0.85), (108.0, 65, 3.8, 0.75), (112.0, 62, 11.0, 0.65),
];
/// Seven, six, eight and six.
const STAY: [N; 27] = [
    (0.0, 70, 5.6, 0.9), (6.0, 74, 5.6, 0.95), (12.0, 72, 1.9, 0.7), (14.0, 70, 1.9, 0.7), (16.0, 72, 3.8, 0.9), (20.0, 69, 3.8, 0.75), (24.0, 65, 7.0, 0.7),
    (32.0, 70, 3.8, 0.85), (36.0, 69, 3.8, 0.75), (40.0, 67, 7.0, 0.7), (48.0, 70, 3.8, 0.8), (52.0, 69, 3.8, 0.7), (56.0, 65, 6.5, 0.7),
    (64.0, 70, 5.6, 0.95), (70.0, 74, 5.6, 1.0), (76.0, 72, 1.9, 0.75), (78.0, 70, 1.9, 0.7), (80.0, 72, 1.9, 0.85), (82.0, 72, 1.9, 0.75), (84.0, 69, 3.8, 0.75), (88.0, 74, 7.0, 0.95),
    (96.0, 72, 3.8, 0.95), (100.0, 70, 3.8, 0.8), (104.0, 69, 7.0, 0.8), (112.0, 70, 3.8, 0.8), (116.0, 69, 3.8, 0.7), (120.0, 67, 7.0, 0.75),
];
/// Eight, seven, eight and seven, which climb.
const COUNT: [N; 30] = [
    (0.0, 67, 1.9, 0.6), (2.0, 67, 1.9, 0.55), (4.0, 70, 3.8, 0.75), (8.0, 67, 6.0, 0.6), (16.0, 67, 1.9, 0.6), (18.0, 67, 1.9, 0.55), (20.0, 72, 3.8, 0.8), (24.0, 70, 6.5, 0.65),
    (34.0, 62, 1.9, 0.55), (36.0, 65, 1.9, 0.6), (38.0, 65, 1.9, 0.6), (40.0, 67, 5.8, 0.75), (46.0, 65, 1.9, 0.6), (48.0, 69, 3.8, 0.8), (52.0, 67, 9.0, 0.7),
    (64.0, 67, 1.9, 0.7), (66.0, 67, 1.9, 0.65), (68.0, 72, 3.8, 0.85), (72.0, 67, 6.0, 0.7), (80.0, 70, 1.9, 0.75), (82.0, 70, 1.9, 0.7), (84.0, 75, 3.8, 0.95), (88.0, 72, 6.5, 0.8),
    (96.0, 74, 3.8, 0.95), (100.0, 72, 3.8, 0.85), (104.0, 72, 1.9, 0.75), (106.0, 70, 1.9, 0.75), (108.0, 69, 1.9, 0.7), (110.0, 67, 1.9, 0.65), (112.0, 66, 11.0, 0.75),
];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.parts(82.0, &[(0.0, "A radio"), (VERSE, "Slow lightning"), (SECOND, "The doorway"), (CHORUS, "Stay"), (BETWEEN, "Bow and wood"), (THIRD, "The kettle"), (AGAIN, "Stay again"), (BRIDGE, "Count"), (LAST, "Everybody stays"), (OUT, "It goes by")]);
    drums(&mut s);
    low(&mut s);
    keys(&mut s);
    strings(&mut s);
    voices(&mut s);
    desk(&mut s);
    s.done()
}

fn drums(s: &mut Song) {
    s.add("mutator", "bored", "A drummer who is bored", json!({"change": 0.14, "long": "2 bars", "twice": 0.1, "more": 0.35}));
    s.add("neighbours", "drums", "Carpet on the walls", json!({"wires": 0.35, "room": -14}));
    s.add("drum_bus", "drums_bus", "Dry and near", json!({"dirt": 0.3, "body": 3}));
    s.add("heater", "drums_radio", "Loop from a radio", json!({"mix": 1}));
    s.add("channel", "drums_ch", "", json!({"level": 3, "send1": -16, "send2": -28}));
    s.wire("bored.notes>drums.notes");
    s.chain("drums drums_bus drums_radio drums_ch");
    // it starts in a radio, and somebody opens the door
    s.moves("drums_radio", "mix", &[(0.0, 1.0), (VERSE - 4.0, 1.0), (VERSE, 0.12), (BETWEEN - 1.0, 0.12), (BETWEEN, 0.7), (THIRD - 1.0, 0.7), (THIRD, 0.12), (OUT + 32.0, 0.12), (END - 32.0, 1.0)]);
    let one = [row(36, "X......x..x....."), row(38, "....X..-.-..X..-"), row(42, "x-o-x-o-x-o-x-o-")].concat();
    let two = [row(36, "X......x..X..o.."), row(38, "....X..-.-..X..."), row(42, "x-o-x-o-x-o-x-..")].concat();
    let verse = lazy(&[one.clone(), moved(&two, BAR, 0), vec![(30.0, 46, 1.5, 0.5)]].concat(), LATE);
    // the ride opens it, and the snare is on its rim too
    let wide = [row(36, "X..o...x..X....."), row(38, "....X..-.-..X..-"), row(40, "....o.......o..."), row(51, "x.x.X.x.x.x.X.x."), row(44, "....o.......o...")].concat();
    let chorus = lazy(&[wide.clone(), moved(&wide, BAR, 0), vec![(31.0, 36, 1.0, 0.6)]].concat(), LATE);
    let fill = lazy(&[row(38, "........x.-xX.x."), row(45, "..........o....x"), row(41, ".............x..")].concat(), LATE);
    let turn = |notes: &[N], bars: usize| -> Vec<N> {
        let end = bars as f32 * BAR;
        let mut all: Vec<N> = times(bars / 2, 2.0 * BAR, notes).into_iter().filter(|n| n.0 < end - 8.0 || n.1 == 36).collect();
        all.extend(moved(&fill, end - BAR, 0));
        all
    };
    s.clip("drums", "A radio", 0.0, VERSE, 2.0 * BAR, &verse);
    s.clip("drums", "Slow lightning", VERSE, 8.0 * BAR, 2.0 * BAR, &verse);
    s.clip("drums", "The doorway", SECOND, 8.0 * BAR, 0.0, &turn(&verse, 8));
    for (at, name) in [(CHORUS, "Stay"), (AGAIN, "Stay again")] {
        s.clip("drums", name, at, 8.0 * BAR, 0.0, &[turn(&chorus, 8), vec![(0.0, 49, 8.0, 0.8), (64.0, 57, 8.0, 0.6)]].concat());
    }
    s.clip("drums", "Bow and wood", BETWEEN, 4.0 * BAR, 2.0 * BAR, &lazy(&[row(36, "X.........o....."), row(37, "....x.......x..o"), row(36, "................X......o........"), row(37, "................  ....x.......x...")].concat(), LATE));
    s.clip("drums", "The kettle", THIRD, 8.0 * BAR, 0.0, &turn(&verse, 8));
    let rim = lazy(&[row(37, "....o..-....o..-"), row(42, "o-o-o-o-o-o-o-o-"), row(36, "o.........-.....")].concat(), LATE);
    let mut count = times(6, BAR, &rim);
    count.extend((0..32).map(|i| (96.0 + i as f32, if i < 20 { 41 } else { 38 }, 1.0, 0.15 + 0.024 * i as f32)));
    count.extend([(0.0, 49, 8.0, 0.5)]);
    s.clip("drums", "Count", BRIDGE, 8.0 * BAR, 0.0, &count);
    s.clip("drums", "Everybody stays", LAST, 8.0 * BAR, 0.0, &[turn(&chorus, 8), vec![(0.0, 49, 8.0, 0.95), (0.0, 57, 8.0, 0.7), (32.0, 57, 8.0, 0.6), (64.0, 49, 8.0, 0.8)]].concat());
    s.clip("drums", "It goes by", OUT, 6.0 * BAR, 0.0, &[times(3, 2.0 * BAR, &softer(&verse, 0.85)), vec![(0.0, 49, 8.0, 0.7)]].concat());
}

fn low(s: &mut Song) {
    s.add("low_four", "bass", "Old flat strings", json!({"ghost": 0.35, "noise": 0.35}));
    s.add("preamp", "bass_iron", "Bass that is heard", json!({}));
    s.add("comp", "bass_light", "Bass, by light", json!({}));
    s.add("channel", "bass_ch", "", json!({"level": 6, "send1": -34}));
    s.chain("bass bass_iron bass_light bass_ch");
    // it leaves holes, and slides into the next one from below
    let two = |r: u8, next: u8| -> Vec<N> {
        lazy(&[(0.0, r, 5.5, 0.9), (7.0, r, 1.6, 0.6), (10.0, r + 7, 1.8, 0.7), (13.0, r + 10, 1.0, 0.5), (14.0, r + 12, 1.8, 0.65), (16.0, r, 6.5, 0.85), (24.0, r + 12, 1.5, 0.6), (26.0, r + 7, 3.4, 0.7), (30.0, next - 2, 0.9, 0.5), (31.0, next - 1, 0.9, 0.6)], LATE)
    };
    let verse: Vec<N> = (0..4).flat_map(|i| moved(&two(VERSE_ROOTS[i], VERSE_ROOTS[(i + 1) % 4]), i as f32 * 32.0, 0)).collect();
    let open: Vec<N> = OPEN_ROOTS.iter().enumerate().flat_map(|(i, r)| moved(&lazy(&[(0.0, *r, 5.6, 0.95), (6.0, *r, 1.8, 0.7), (8.0, r + 12, 1.4, 0.65), (10.0, *r, 3.2, 0.85), (14.0, r + 7, 1.8, 0.7)], LATE), i as f32 * BAR, 0)).collect();
    s.clip("bass", "Slow lightning", VERSE, 16.0 * BAR, 128.0, &verse);
    s.clip("bass", "Stay", CHORUS, 8.0 * BAR, 0.0, &open);
    s.clip("bass", "Bow and wood", BETWEEN, 4.0 * BAR, 0.0, &[(0.0, 31, 30.0, 0.7), (32.0, 39, 14.0, 0.7), (48.0, 38, 14.0, 0.7)]);
    s.clip("bass", "The kettle", THIRD, 8.0 * BAR, 0.0, &verse);
    s.clip("bass", "Stay again", AGAIN, 8.0 * BAR, 0.0, &open);
    s.clip("bass", "Count", BRIDGE, 8.0 * BAR, 0.0, &FAR_ROOTS.iter().enumerate().flat_map(|(i, r)| moved(&[(0.0, *r, 14.0, 0.8), (16.0, r + 7, 6.0, 0.6), (24.0, *r, 7.0, 0.7)], i as f32 * 32.0, 0)).collect::<Vec<_>>());
    s.clip("bass", "Everybody stays", LAST, 8.0 * BAR, 0.0, &open);
    s.clip("bass", "It goes by", OUT, 6.0 * BAR, 0.0, &[verse.iter().copied().filter(|n| n.0 < 64.0).collect(), vec![(64.0, 31, 30.0, 0.7)]].concat());
}

fn keys(s: &mut Song) {
    // an electric piano that goes through a small amplifier with two microphones
    s.add("electric", "keys", "Neo soul", json!({}));
    s.add("amp", "keys_amp", "Two on the cone", json!({"amp": "round valves", "gain": 0.42, "iron": 0.35, "last": "6V6", "room": 0.05, "mix": 0.75}));
    s.add("channel", "keys_ch", "", json!({"level": 10, "pan": -0.12, "send1": -18, "send2": -20, "send3": -30, "hpf_on": "on", "hpf": 90, "lmf": -2, "lmf_freq": 320}));
    s.chain("keys keys_amp keys_ch");
    let hand = |all: &[&[u8]], each: f32, v: f32| -> Vec<N> {
        let once: &[(f32, f32, f32)] = if each > BAR { &[(0.0, 6.5, 1.0), (7.0, 2.6, 0.6), (10.0, 5.0, 0.8), (19.0, 2.6, 0.55), (22.0, 8.0, 0.75)] } else { &[(0.0, 5.5, 1.0), (6.0, 1.7, 0.6), (10.0, 5.0, 0.85)] };
        lazy(&all.iter().enumerate().flat_map(|(i, c)| once.iter().flat_map(move |&(x, l, w)| c.iter().enumerate().map(move |(k, p)| (i as f32 * each + x, *p, l, v * w * if k + 1 == c.len() { 1.0 } else { 0.82 })))).collect::<Vec<_>>(), LATE)
    };
    let verse = hand(&VERSES, 32.0, 0.62);
    s.clip("keys", "A radio", 0.0, 4.0 * BAR, 0.0, &verse.iter().copied().filter(|n| n.0 < 32.0 || n.0 >= 96.0).map(|(x, p, l, v)| (if x >= 96.0 { x - 64.0 } else { x }, p, l, v)).collect::<Vec<_>>());
    s.clip("keys", "Slow lightning", VERSE, 16.0 * BAR, 128.0, &verse);
    s.clip("keys", "The kettle", THIRD, 8.0 * BAR, 0.0, &verse);
    for at in [CHORUS, AGAIN, LAST] {
        s.clip("keys", "Stay", at, 8.0 * BAR, 0.0, &hand(&OPEN, BAR, 0.72));
    }
    s.clip("keys", "Bow and wood", BETWEEN, 4.0 * BAR, 0.0, &chords(32.0, 0.4, &VERSES[..2]));
    s.clip("keys", "Count", BRIDGE, 8.0 * BAR, 0.0, &chords(32.0, 0.5, &FAR));
    s.clip("keys", "It goes by", OUT, 8.0 * BAR, 0.0, &[softer(&verse, 0.85).into_iter().filter(|n| n.0 < 64.0).collect(), vec![(64.0, 43, 60.0, 0.4), (65.0, 58, 58.0, 0.35), (66.0, 62, 58.0, 0.35), (67.0, 65, 58.0, 0.35), (68.0, 69, 58.0, 0.4), (80.0, 74, 40.0, 0.35)]].concat());

    // the organ turns slowly, and runs when it opens
    s.add("organ", "organ", "Whiter ballad", json!({"rotary": "off", "drive": 0.3}));
    s.add("merry", "organ_turns", "Slow, for chords", json!({}));
    s.add("channel", "organ_ch", "", json!({"level": -13, "pan": 0.2, "send1": -18, "send2": -18, "hpf_on": "on", "hpf": 150}));
    s.chain("organ organ_turns organ_ch");
    s.moves("organ_turns", "speed", &[(0.0, 1.0), (CHORUS + 96.0, 1.0), (CHORUS + 97.0, 2.0), (BETWEEN, 1.0), (AGAIN + 96.0, 1.0), (AGAIN + 97.0, 2.0), (BRIDGE, 1.0), (LAST - 16.0, 2.0), (LAST + 32.0, 1.0), (LAST + 96.0, 2.0), (OUT, 1.0)]);
    s.clip("organ", "The doorway", SECOND, 8.0 * BAR, 0.0, &softer(&chords(32.0, 0.6, &VERSES), 0.8));
    for at in [CHORUS, AGAIN, LAST] {
        s.clip("organ", "Stay", at, 8.0 * BAR, 0.0, &chords(BAR, 0.8, &OPEN));
    }
    s.clip("organ", "Count", BRIDGE + 64.0, 4.0 * BAR, 0.0, &chords(32.0, 0.7, &FAR[2..]));

    // a guitar that answers, in a far amplifier, through springs and buckets
    s.add("real_guitar", "guitar", "Late at night", json!({"take": 4}));
    s.add("amp", "guitar_amp", "Hollow and far", json!({"room": 0.1}));
    s.add("skies", "guitar_springs", "Springs", json!({"mix": 0.22}));
    s.add("echo", "guitar_echo", "Buckets", json!({"time": "1/8.", "mix": 0.28}));
    s.add("channel", "guitar_ch", "", json!({"level": 8, "pan": 0.42, "send1": -22, "send2": -16, "hpf_on": "on", "hpf": 140}));
    s.chain("guitar guitar_amp guitar_springs guitar_echo guitar_ch");
    // it speaks where the voice breathes
    let answers = lazy(&[
        (26.0, 74, 1.8, 0.6), (28.0, 77, 1.8, 0.65), (30.0, 74, 3.5, 0.55), (58.0, 70, 1.8, 0.6), (60.0, 74, 1.0, 0.6), (61.0, 72, 1.0, 0.5), (62.0, 70, 3.5, 0.55),
        (90.0, 67, 1.8, 0.6), (92.0, 70, 1.8, 0.6), (94.0, 72, 3.5, 0.6), (122.0, 78, 1.8, 0.65), (124.0, 77, 1.8, 0.6), (126.0, 72, 1.8, 0.55),
    ], LATE);
    s.clip("guitar", "It answers", SECOND, 8.0 * BAR, 0.0, &answers);
    s.clip("guitar", "It answers", THIRD, 8.0 * BAR, 0.0, &answers);
    let scratch = |v: f32| -> Vec<N> { OPEN.iter().enumerate().flat_map(|(i, c)| [(4.0, 0.7, 0.62), (7.0, 0.5, 0.4), (12.0, 0.7, 0.66), (15.0, 0.5, 0.42)].into_iter().flat_map(move |(x, l, w)| c[1..].iter().map(move |p| (i as f32 * BAR + x, p + 12, l, w * v)))).collect() };
    for (at, v) in [(CHORUS, 0.9), (AGAIN, 0.95), (LAST, 1.0)] {
        s.clip("guitar", "On the two and the four", at, 8.0 * BAR, 0.0, &lazy(&scratch(v), LATE));
    }
    s.clip("guitar", "It goes by", OUT, 6.0 * BAR, 0.0, &[moved(&answers, 0.0, 0).into_iter().filter(|n| n.0 < 64.0).collect(), vec![(72.0, 79, 1.8, 0.5), (74.0, 77, 1.8, 0.45), (76.0, 74, 18.0, 0.5)]].concat());
}

fn strings(s: &mut Song) {
    s.add("rosin", "strings", "Small orchestra", json!({"attack": 0.18, "release": 0.4, "hall": 0}));
    s.add("exciter", "strings_air", "Strings of steel", json!({"air": 0.25}));
    s.add("channel", "strings_ch", "", json!({"level": -4, "send1": -20, "send2": -10, "hpf_on": "on", "hpf": 160, "hmf": -2, "hmf_freq": 2500}));
    s.chain("strings strings_air strings_ch");
    // they do not follow the chords: they go down while the voice goes up
    let above = [(0.0, 79, 15.7, 0.7), (0.0, 70, 15.7, 0.55), (16.0, 77, 15.7, 0.7), (16.0, 69, 15.7, 0.55), (32.0, 74, 23.5, 0.7), (32.0, 65, 23.5, 0.55), (56.0, 77, 7.5, 0.75), (64.0, 79, 15.7, 0.8), (64.0, 70, 15.7, 0.6), (80.0, 81, 15.7, 0.85), (80.0, 72, 15.7, 0.6), (96.0, 78, 15.7, 0.8), (96.0, 72, 15.7, 0.6), (112.0, 74, 14.0, 0.7), (112.0, 70, 14.0, 0.55)];
    s.clip("strings", "Stay again", AGAIN, 8.0 * BAR, 0.0, &above);
    s.clip("strings", "Everybody stays", LAST, 8.0 * BAR, 0.0, &above);
    s.clip("strings", "Count", BRIDGE, 8.0 * BAR, 0.0, &[chords(32.0, 0.5, &FAR), vec![(64.0, 72, 31.0, 0.6), (96.0, 74, 15.0, 0.75), (112.0, 78, 15.0, 0.9)]].concat());
    s.moves("strings_ch", "level", &[(0.0, -4.0), (BRIDGE, -9.0), (LAST - 2.0, -1.0), (LAST, -4.0)]);
    s.add("rosin", "cello", "Cello alone", json!({"hall": 0}));
    s.add("channel", "cello_ch", "", json!({"level": 0, "pan": -0.2, "send1": -16, "send2": -12, "hpf_on": "on", "hpf": 60}));
    s.chain("cello cello_ch");
    s.clip("cello", "Bow and wood", BETWEEN, 4.0 * BAR, 0.0, &[(0.0, 50, 6.2, 0.6), (6.0, 55, 6.2, 0.75), (12.0, 57, 2.2, 0.6), (14.0, 58, 12.2, 0.85), (26.0, 57, 3.2, 0.6), (29.0, 53, 3.2, 0.55), (32.0, 55, 10.2, 0.75), (42.0, 50, 4.2, 0.6), (46.0, 51, 2.2, 0.55), (48.0, 54, 8.2, 0.8), (56.0, 57, 7.5, 0.7)]);
    s.clip("cello", "Under the last words", OUT + 32.0, 5.0 * BAR, 0.0, &[(0.0, 55, 15.0, 0.6), (15.0, 53, 8.2, 0.5), (23.0, 50, 9.2, 0.5), (32.0, 43, 40.0, 0.6)]);
    s.ops.push(json!({"op": "track", "id": "cello", "groove": {"loose": 0.12, "accent": 0.1}}));

    // light that falls now and then: nobody writes it
    s.add("four_minds", "drops", "Rain on tin", json!({"plays": "while a key is held", "held": "on", "m1_chance": 0.4, "m2_chance": 0.3, "m1_low": 74, "m2_low": 86}));
    s.add("lightyear", "light", "Plucked by light", json!({}));
    s.add("ladders", "light_climbs", "Stairs of crystal", json!({"mix": 0.3}));
    s.add("channel", "light_ch", "", json!({"level": 1, "send2": -8, "hpf_on": "on", "hpf": 400}));
    s.wire("drops.notes>light.notes");
    s.chain("light light_climbs light_ch");
    s.clip("light", "Rain on tin", 0.0, 4.0 * BAR, 0.0, &chords(32.0, 0.5, &[VERSES[0], VERSES[3]]));
    s.clip("light", "Rain on tin", BRIDGE, 8.0 * BAR, 0.0, &chords(32.0, 0.6, &FAR));
    s.clip("light", "Rain on tin", OUT, 7.0 * BAR, 0.0, &[chords(32.0, 0.5, &VERSES[..2]), moved(&chords(48.0, 0.4, &VERSES[..1]), 64.0, 0)].concat());
}

fn voices(s: &mut Song) {
    s.add("singer", "voice", "Skye, close", json!({"glide": 0.08, "scoop": 0.35, "pace": 0.9, "human": 0.55}));
    s.add("preamp", "voice_iron", "Voice in front", json!({}));
    s.add("comp", "voice_light", "Voice, by light", json!({}));
    s.add("exciter", "voice_air", "Voice, nearer", json!({"air": 0.25}));
    s.add("channel", "voice_ch", "", json!({"level": 0, "send1": -22, "send2": -17, "send3": -20, "hpf_on": "on", "hpf": 130}));
    s.chain("voice voice_iron voice_light voice_air voice_ch");
    let verses = [
        (VERSE, "Slow lightning", "Slow lightning on the water, you left the radio on. I count the miles in whispers until the night is gone."),
        (SECOND, "The doorway", "Your shadow in the doorway, the coffee is going cold. I keep your name in pockets, the ones with holes in them."),
        (THIRD, "The kettle", "The kettle sings to no one, the window is counting rain. I fold the days like letters and send them back again."),
    ];
    for (at, name, words) in verses {
        s.clip("voice", name, at, 8.0 * BAR, 0.0, &lazy(&LINES, LATE));
        s.says("voice", words);
    }
    for at in [CHORUS, AGAIN, LAST] {
        s.clip("voice", "Stay", at, 8.0 * BAR, 0.0, &STAY);
        s.says("voice", "Stay, stay, till the storm goes by. Hold me low, hold me slow. Stay, stay, like the rain in the sky. All my roads lead me home.");
    }
    s.clip("voice", "Count", BRIDGE, 8.0 * BAR, 0.0, &COUNT);
    s.says("voice", "Count the seconds, count the thunder, there is no one here but us. Count the heartbeats, count the windows, leave the light on in the dust.");
    s.clip("voice", "It goes by", OUT, 4.0 * BAR, 0.0, &softer(&LINES[..7], 0.8));
    s.says("voice", "Slow lightning on the water.");
    s.moves("voice", "force", &[(0.0, 0.32), (CHORUS - 1.0, 0.38), (CHORUS, 0.6), (BETWEEN, 0.32), (AGAIN - 1.0, 0.4), (AGAIN, 0.65), (BRIDGE, 0.35), (LAST - 20.0, 0.75), (LAST, 0.8), (OUT, 0.22)]);
    s.moves("voice", "breath", &[(0.0, 0.32), (CHORUS - 1.0, 0.3), (CHORUS, 0.14), (BETWEEN, 0.3), (AGAIN, 0.12), (BRIDGE, 0.32), (LAST, 0.08), (OUT, 0.42)]);

    // the others only come when they are asked to stay
    s.add("singer", "others", "Doubled", json!({"voice": "Skye", "force": 0.4, "breath": 0.3}));
    s.add("channel", "others_ch", "", json!({"level": 3, "send2": -10, "hpf_on": "on", "hpf": 200, "hmf": -2, "hmf_freq": 2500}));
    s.chain("others others_ch");
    let low: Vec<N> = STAY.iter().map(|&(x, p, l, v)| (x, match p { 74 => 70, 72 => 69, 70 => 67, 69 => 65, 67 => 62, _ => 62 }, l, v * 0.8)).collect();
    for at in [AGAIN, LAST] {
        s.clip("others", "Stay", at, 8.0 * BAR, 0.0, &low);
        s.says("others", "Stay, stay, till the storm goes by. Hold me low, hold me slow. Stay, stay, like the rain in the sky. All my roads lead me home.");
    }
    s.add("choir", "choir", "Women oo", json!({"width": 1}));
    s.add("channel", "choir_ch", "", json!({"level": -14, "send2": -9, "hpf_on": "on", "hpf": 200}));
    s.chain("choir choir_ch");
    s.clip("choir", "Count", BRIDGE, 8.0 * BAR, 0.0, &moved(&chords(32.0, 0.6, &FAR), 0.0, 12));
    s.clip("choir", "Everybody stays", LAST, 8.0 * BAR, 0.0, &chords(BAR, 0.7, &OPEN));
}

fn desk(s: &mut Song) {
    s.places(&[
        ("skies", "room", "At three meters", json!({"mix": 1})),
        ("skies", "gold", "Leaf of gold", json!({"mix": 1, "low_cut": 220, "duck": 3})),
        ("echo", "buckets", "Buckets", json!({"mix": 1, "time": "1/4", "back": 0.4})),
    ]);
    s.finish(json!({"glue": 0.45, "even": 0.3, "color": 0.25, "shine": 0.3, "mono": 110, "low": 0.5, "air": 3, "dense": 0.35, "gain": 1.5}));
    s.moves("out", "volume", &[(0.0, -2.5), (VERSE, -1.5), (CHORUS - 1.0, -1.5), (CHORUS, 0.0), (BETWEEN, -1.5), (AGAIN, 0.0), (BRIDGE, -1.5), (LAST, 0.5), (OUT, -1.0), (END - 40.0, -2.0), (END - 1.0, -50.0)]);
    s.color(1, "drums");
    s.color(3, "bass");
    s.color(6, "keys organ guitar");
    s.color(9, "strings cello light");
    s.color(12, "voice others choir");
}

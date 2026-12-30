//! 94 bpm, E minor. A riff with holes in it, two guitars, and a band in a room that is too small.

use super::{N, Song, by_hand, chords, hits, moved, row, softer, times};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;
const RIFF: f32 = 4.0 * BAR;
const VERSE: f32 = 12.0 * BAR;
const CHORUS: f32 = 20.0 * BAR;
const RIFF2: f32 = 28.0 * BAR;
const VERSE2: f32 = 32.0 * BAR;
const CHORUS2: f32 = 40.0 * BAR;
const QUIET: f32 = 48.0 * BAR;
const LEAD: f32 = 56.0 * BAR;
const LAST: f32 = 64.0 * BAR;
const END: f32 = 76.0 * BAR;

/// The riff, two bars: root, whether it is a chord, how long and how hard. What is short
/// is under the palm.
const RIFFS: [(f32, u8, bool, f32, f32); 17] = [
    (0.0, 40, true, 2.6, 0.95), (3.0, 40, false, 0.8, 0.45), (4.0, 40, false, 0.8, 0.4), (6.0, 43, true, 1.7, 0.92), (8.0, 40, false, 0.8, 0.5), (9.0, 40, false, 0.8, 0.4), (10.0, 45, true, 1.7, 0.92), (12.0, 46, false, 0.9, 0.85), (13.0, 45, false, 0.9, 0.8), (14.0, 43, true, 1.8, 0.9),
    (16.0, 40, true, 2.6, 0.95), (19.0, 40, false, 0.8, 0.45), (20.0, 40, false, 0.8, 0.4), (22.0, 43, true, 1.7, 0.92), (24.0, 38, true, 1.8, 0.95), (26.0, 38, false, 0.8, 0.45), (28.0, 40, true, 3.6, 0.95),
];
/// The chorus: C, G, D, E, each a bar, and the second time A before E.
const HIGH: [(u8, u8); 8] = [(36, 48), (43, 43), (38, 50), (40, 40), (36, 48), (43, 43), (45, 45), (40, 40)];
/// What the guitar on the left hangs over them, with open strings.
const OPEN: [&[u8]; 8] = [&[48, 55, 60, 64, 67], &[43, 50, 55, 59, 67], &[50, 57, 62, 66], &[40, 47, 52, 59, 64], &[48, 55, 60, 64, 67], &[43, 50, 55, 59, 67], &[45, 52, 57, 59, 64], &[40, 47, 52, 56, 59, 64]];
const BROKEN: [&[u8]; 4] = [&[40, 55, 59, 66], &[48, 55, 59, 64], &[45, 55, 60, 64], &[47, 54, 57, 63]];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.parts(94.0, &[(0.0, "Something hums"), (RIFF, "Ten feet of wire"), (VERSE, "Only the bass knows"), (CHORUS, "It opens"), (RIFF2, "Again"), (VERSE2, "Nobody sits down"), (CHORUS2, "It opens wider"), (QUIET, "With the lights off"), (LEAD, "Somebody stands up"), (LAST, "The door comes off")]);
    drums(&mut s);
    low(&mut s);
    guitars(&mut s);
    rest(&mut s);
    s.places(&[
        ("skies", "room", "At three meters", json!({"mix": 1})),
        ("skies", "plate", "Sheet of steel", json!({"mix": 1, "low_cut": 250})),
        ("echo", "tape", "Worn tape", json!({"mix": 1, "time": "1/4."})),
    ]);
    s.finish(json!({"glue": 0.4, "even": 0.3, "color": 0.3, "shine": 0.25, "mono": 110, "low": -0.5, "air": -2.5, "dense": 0.5, "gain": 4.5}));
    s.moves("out", "volume", &[(0.0, -2.0), (RIFF, -0.5), (VERSE, -1.5), (CHORUS, 0.0), (RIFF2, -0.5), (VERSE2, -1.0), (CHORUS2, 0.0), (QUIET, -2.0), (LEAD, 0.0), (LAST, 0.5), (END - 20.0, 0.5), (END - 1.0, -50.0)]);
    s.color(1, "drums");
    s.color(3, "bass");
    s.color(5, "left right clean lead");
    s.color(9, "organ keys");
    s.done()
}

fn drums(s: &mut Song) {
    s.add("neighbours", "drums", "They took the door off", json!({"wires": 0.4}));
    s.add("drum_bus", "drums_bus", "The room comes up", json!({"mix": 0.7}));
    s.add("density", "drums_full", "Drums, full", json!({"amount": 0.35}));
    s.add("channel", "drums_ch", "", json!({"level": 3, "send1": -20, "send2": -30}));
    s.chain("drums drums_bus drums_full drums_ch");
    let riff = [
        row(36, "X..x..X...x...x. X..x..X.X...X..."),
        row(38, "....X..-....X..- ....X..-.-..X..x"),
        row(42, "X.x.X.x.X.x.X.x. X.x.X.x.X.x.X..."),
        row(46, "................ ..............x."),
    ].concat();
    let verse = [row(36, "X.....x.x....... X.....x.x..x...."), row(38, "....X..-....X... ....X..-.-..X..-"), row(42, "x-x-x-x-x-x-x-x- x-x-x-x-x-x-x-..")].concat();
    let wide = [row(36, "X.....x.X..x.... X..x..x.X....xx."), row(38, "....X.......X... ....X.......X..x"), row(51, "X.x.X.x.X.x.X.x. X.x.X.x.X.x.X.x."), row(53, "....x.......x... ....x.......x...")].concat();
    let fill = [row(38, "x.xxX.xx........"), row(45, "........X.x....."), row(41, "...........xX.xX"), row(36, "X...X...X...X.X.")].concat();
    let small = [row(38, "............xxXX"), row(36, "X.....x.x...X...")].concat();
    // the last bar of a part is something else
    let part = |what: &[N], bars: usize, last: &[N], crash: bool| -> Vec<N> {
        let end = bars as f32 * BAR;
        let mut all: Vec<N> = times(bars / 2, 2.0 * BAR, what).into_iter().filter(|n| n.0 < end - BAR).collect();
        all.extend(moved(last, end - BAR, 0));
        if crash {
            all.extend((0..bars / 4).flat_map(|i| [(i as f32 * 4.0 * BAR, if i % 2 == 0 { 49 } else { 57 }, 8.0, 0.9)]));
        }
        all
    };
    s.clip("drums", "Something hums", 2.0 * BAR, 2.0 * BAR, 0.0, &[hits(42, 0.6, &[0.0, 4.0, 8.0, 12.0, 16.0, 20.0]), moved(&fill, BAR, 0).into_iter().filter(|n| n.0 >= 24.0).collect()].concat());
    s.clip("drums", "Ten feet of wire", RIFF, 8.0 * BAR, 0.0, &part(&riff, 8, &small, true));
    s.clip("drums", "Only the bass knows", VERSE, 8.0 * BAR, 0.0, &part(&verse, 8, &fill, false));
    s.clip("drums", "It opens", CHORUS, 8.0 * BAR, 0.0, &part(&wide, 8, &small, true));
    s.clip("drums", "Again", RIFF2, 4.0 * BAR, 0.0, &part(&riff, 4, &small, true));
    s.clip("drums", "Nobody sits down", VERSE2, 8.0 * BAR, 0.0, &part(&verse, 8, &fill, true));
    s.clip("drums", "It opens wider", CHORUS2, 8.0 * BAR, 0.0, &part(&wide, 8, &small, true));
    let quiet = [row(37, "....x.......x..."), row(36, "X.........o....."), row(51, "o...o...o...o...")].concat();
    let mut dark = times(6, BAR, &quiet);
    dark.extend((0..32).map(|i| (96.0 + i as f32, if i < 16 { 41 } else if i < 24 { 45 } else { 38 }, 1.0, 0.25 + 0.024 * i as f32)));
    dark.extend(hits(36, 0.7, &[96.0, 100.0, 104.0, 108.0, 112.0, 116.0, 120.0, 124.0]));
    s.clip("drums", "With the lights off", QUIET, 8.0 * BAR, 0.0, &dark);
    s.clip("drums", "Somebody stands up", LEAD, 8.0 * BAR, 0.0, &part(&riff, 8, &fill, true));
    // at half its speed: the same riff weighs twice
    let half = [row(36, "X.....x...x..... X..x....x.x....."), row(38, "........X....... ........X......."), row(49, "X.......x....... X.......x.......")].concat();
    s.clip("drums", "The door comes off", LAST, 11.0 * BAR, 0.0, &[part(&half, 8, &fill, false), moved(&half, 8.0 * BAR, 0), vec![(160.0, 36, 4.0, 1.0), (160.0, 49, 14.0, 1.0), (160.0, 57, 14.0, 0.9)]].concat());
}

fn riff(high: bool) -> Vec<N> {
    RIFFS.iter().flat_map(|&(x, root, chord, l, v)| {
        let tones: &[u8] = if chord && high { &[0, 7, 12] } else if chord { &[0, 7] } else { &[0] };
        tones.iter().map(move |t| (x, root + t, l, v)).collect::<Vec<_>>()
    }).collect()
}

/// Eighths of two notes that push, with the first of each bar longer.
fn push(up: bool) -> Vec<N> {
    HIGH.iter().enumerate().flat_map(|(i, &(low, high))| {
        let root = if up { high } else { low.max(40) };
        [(0.0, 5.6, 0.95), (6.0, 1.7, 0.85), (8.0, 1.7, 0.9), (10.0, 1.7, 0.8), (12.0, 3.6, 0.95)].into_iter().flat_map(move |(x, l, v)| [0, 7, 12].map(|t| (i as f32 * BAR + x, root + t, l, v)))
    }).collect()
}

fn low(s: &mut Song) {
    s.add("low_four", "bass", "The pick runs", json!({"noise": 0.3}));
    s.add("amp", "bass_amp", "Iron bass", json!({"mix": 0.6}));
    s.add("comp", "bass_light", "Bass, by light", json!({}));
    s.add("channel", "bass_ch", "", json!({"level": 4, "hpf_on": "on", "hpf": 32}));
    s.chain("bass bass_amp bass_light bass_ch");
    let riff: Vec<N> = RIFFS.iter().map(|&(x, r, _, l, v)| (x, r - 12, l, v.max(0.6))).collect();
    // in the verse it is alone with the kit, and fills what the guitars left
    let verse: Vec<N> = vec![
        (0.0, 28, 2.6, 0.95), (3.0, 40, 0.8, 0.6), (4.0, 28, 0.8, 0.5), (6.0, 31, 1.8, 0.85), (8.0, 28, 1.6, 0.8), (10.0, 33, 1.8, 0.85), (12.0, 34, 0.9, 0.75), (13.0, 33, 0.9, 0.7), (14.0, 31, 1.8, 0.8),
        (16.0, 28, 2.6, 0.95), (19.0, 40, 0.8, 0.6), (20.0, 38, 0.9, 0.7), (21.0, 40, 0.9, 0.7), (22.0, 31, 1.8, 0.85), (24.0, 28, 2.6, 0.8), (27.0, 38, 0.8, 0.6), (28.0, 40, 0.9, 0.75), (29.0, 38, 0.9, 0.7), (30.0, 35, 0.9, 0.65), (31.0, 31, 0.9, 0.6),
    ];
    let chorus: Vec<N> = HIGH.iter().enumerate().flat_map(|(i, &(r, _))| {
        let r = if r >= 40 { r - 12 } else { r };
        (0..8).map(move |k| (i as f32 * BAR + k as f32 * 2.0, if k == 7 { r + 7 } else { r }, 1.8, if k % 4 == 0 { 0.95 } else { 0.78 }))
    }).collect();
    for (at, bars, name) in [(RIFF, 8.0, "Ten feet of wire"), (RIFF2, 4.0, "Again"), (LEAD, 8.0, "Somebody stands up"), (LAST, 10.0, "The door comes off")] {
        s.clip("bass", name, at, bars * BAR, 32.0, &riff);
    }
    s.clip("bass", "Only the bass knows", VERSE, 8.0 * BAR, 32.0, &verse);
    s.clip("bass", "Nobody sits down", VERSE2, 8.0 * BAR, 32.0, &verse);
    s.clip("bass", "It opens", CHORUS, 8.0 * BAR, 0.0, &chorus);
    s.clip("bass", "It opens wider", CHORUS2, 8.0 * BAR, 0.0, &chorus);
    s.clip("bass", "With the lights off", QUIET, 8.0 * BAR, 0.0, &[(0.0, 28, 30.0, 0.7), (32.0, 36, 30.0, 0.7), (64.0, 33, 30.0, 0.7), (96.0, 35, 15.5, 0.8)].into_iter().chain((0..8).map(|k| (112.0 + 2.0 * k as f32, 35, 1.8, 0.6 + 0.05 * k as f32))).collect::<Vec<_>>());
    s.clip("bass", "The last one", LAST + 160.0, 2.0 * BAR, 0.0, &[(0.0, 28, 30.0, 1.0)]);
}

fn guitars(s: &mut Song) {
    // two takes, each one with its amplifier, its valves and its two microphones
    s.add("real_guitar", "left", "Riff", json!({"take": 1, "loose": 0.007, "scratch": 0.28}));
    s.add("amp", "left_amp", "Tight riff, left", json!({"mic2": "ribbon", "second": 0.3, "place2": 0.5, "far2": 0.1, "aligned": "on"}));
    s.add("channel", "left_ch", "", json!({"level": -0.5, "pan": -0.85, "send1": -26, "send2": -34, "hpf_on": "on", "hpf": 85, "lmf": -1.5, "lmf_freq": 350}));
    s.chain("left left_amp left_ch");
    s.add("real_guitar", "right", "Riff", json!({"take": 6, "loose": 0.007, "pickup": "both"}));
    s.add("amp", "right_amp", "Seventies riff", json!({"mic2": "condenser", "second": 0.35, "place2": 0.6, "far2": 0.2, "aligned": "on", "iron": 0.3}));
    s.add("channel", "right_ch", "", json!({"level": -3, "pan": 0.85, "send1": -26, "send2": -34, "hpf_on": "on", "hpf": 85, "lmf": -1.5, "lmf_freq": 300}));
    s.chain("right right_amp right_ch");
    for (at, bars, name) in [(RIFF, 8.0, "Ten feet of wire"), (RIFF2, 4.0, "Again"), (LEAD, 8.0, "Somebody stands up"), (LAST, 10.0, "The door comes off")] {
        let turns = bars as usize / 2;
        s.clip("left", name, at, bars * BAR, 0.0, &by_hand(&times(turns, 32.0, &riff(true)), at as u32, 0.08));
        s.clip("right", name, at, bars * BAR, 0.0, &by_hand(&times(turns, 32.0, &riff(false)), at as u32 + 1, 0.08));
    }
    for (id, high) in [("left", true), ("right", false)] {
        let end: Vec<N> = if high { vec![(0.0, 40, 31.0, 1.0), (0.0, 47, 31.0, 1.0), (0.0, 52, 31.0, 1.0)] } else { vec![(0.0, 40, 31.0, 1.0), (0.0, 47, 31.0, 1.0)] };
        s.clip(id, "The last one", LAST + 160.0, 2.0 * BAR, 0.0, &end);
        s.clip(id, "It opens wider", CHORUS2, 8.0 * BAR, 0.0, &by_hand(&push(high), if high { 11 } else { 12 }, 0.08));
        // it comes back from the dark in one note that grows
        s.clip(id, "It comes back", QUIET + 112.0, BAR, 0.0, &(0..8).flat_map(|k| [47, 54].map(|p| (2.0 * k as f32, p, 1.6, 0.35 + 0.08 * k as f32))).collect::<Vec<_>>());
    }
    s.clip("right", "It opens", CHORUS, 8.0 * BAR, 0.0, &by_hand(&push(false), 13, 0.08));
    // short blows in the verse, on one side only
    let blows: Vec<N> = [(6.0, 43u8), (14.0, 43), (22.0, 43), (28.0, 40)].into_iter().flat_map(|(x, r)| [0, 7, 12].map(|t| (x, r + t, 1.4, 0.9))).collect();
    s.clip("right", "Blows", VERSE + 64.0, 4.0 * BAR, 0.0, &by_hand(&times(2, 32.0, &blows), 14, 0.08));
    s.clip("right", "Blows", VERSE2, 8.0 * BAR, 0.0, &by_hand(&times(4, 32.0, &blows), 15, 0.08));
    s.clip("left", "Dead strings", VERSE2, 8.0 * BAR, 0.0, &by_hand(&(0..128).filter(|k| k % 4 != 2 && k % 32 != 31).map(|k| (k as f32, if k % 32 == 27 { 43 } else { 40 }, 0.5, if k % 8 == 0 { 0.52 } else if k % 4 == 3 { 0.4 } else { 0.24 })).collect::<Vec<_>>(), 16, 0.06));

    // the clean one: open strings, light over them, and an amplifier that hardly bends
    s.add("real_guitar", "clean", "Clean arpeggio", json!({"take": 9}));
    s.add("comp", "clean_light", "Light that does not let go", json!({"mix": 0.5}));
    s.add("amp", "clean_amp", "Two on the cone", json!({"amp": "round valves", "gain": 0.4, "far2": 0.3}));
    s.add("merry", "clean_turns", "Guitar in a box", json!({"mix": 0.35}));
    s.add("echo", "clean_echo", "Worn tape", json!({"time": "1/8.", "mix": 0.22}));
    s.add("channel", "clean_ch", "", json!({"level": 2, "pan": -0.3, "send1": -18, "send2": -14, "hpf_on": "on", "hpf": 110}));
    s.chain("clean clean_light clean_amp clean_turns clean_echo clean_ch");
    let broken: Vec<N> = BROKEN.iter().enumerate().flat_map(|(i, c)| {
        [0usize, 1, 2, 3, 2, 1, 3, 2, 0, 1, 3, 2, 3, 1, 2, 3].into_iter().enumerate().map(move |(k, which)| (i as f32 * 32.0 + k as f32 * 2.0, c[which], if which == 0 { 14.0 } else { 8.0 }, if k % 8 == 0 { 0.8 } else { 0.5 + 0.12 * ((k * 5) % 3) as f32 }))
    }).collect();
    s.clip("clean", "Something hums", 0.0, 4.0 * BAR, 0.0, &by_hand(&broken.iter().copied().filter(|n| n.0 < 60.0).collect::<Vec<_>>(), 17, 0.12));
    s.clip("clean", "With the lights off", QUIET, 8.0 * BAR, 0.0, &by_hand(&broken, 18, 0.12));
    let strum: Vec<N> = OPEN.iter().enumerate().flat_map(|(i, c)| [(0.0, 5.6, 0.85), (6.0, 1.8, 0.62), (8.0, 2.8, 0.7), (11.0, 0.9, 0.5), (12.0, 2.8, 0.78), (15.0, 0.9, 0.5)].into_iter().flat_map(move |(x, l, v)| c.iter().map(move |p| (i as f32 * BAR + x, *p, l, v)))).collect();
    s.clip("clean", "It opens", CHORUS, 8.0 * BAR, 0.0, &by_hand(&strum, 19, 0.1));
    s.clip("clean", "It opens wider", CHORUS2, 8.0 * BAR, 0.0, &by_hand(&strum, 21, 0.1));

    // the one that stands up: valves that are about to die
    s.add("real_guitar", "lead", "Bends", json!({"take": 3, "sustain": 0.25}));
    s.add("preamp", "lead_iron", "Guitar, forward", json!({}));
    s.add("amp", "lead_amp", "Tired valves", json!({"far": 0.25}));
    s.add("echo", "lead_echo", "Buckets", json!({"time": "1/4", "mix": 0.18}));
    s.add("channel", "lead_ch", "", json!({"level": -2, "pan": 0.08, "send1": -24, "send2": -14, "hpf_on": "on", "hpf": 130}));
    s.chain("lead lead_iron lead_amp lead_echo lead_ch");
    // questions of a bar and a half, and silence after each one
    let lead: Vec<N> = vec![
        (0.0, 64, 2.2, 0.8), (2.0, 67, 2.2, 0.75), (4.0, 69, 7.8, 1.0), (12.0, 67, 1.2, 0.7), (13.0, 64, 1.2, 0.7), (14.0, 62, 1.2, 0.65), (15.0, 64, 6.0, 0.85),
        (28.0, 67, 2.2, 0.8), (30.0, 69, 2.2, 0.8), (32.0, 71, 6.2, 1.0), (38.0, 74, 2.2, 0.85), (40.0, 71, 2.2, 0.8), (42.0, 69, 2.2, 0.75), (44.0, 67, 9.0, 0.9),
        (60.0, 71, 1.2, 0.8), (61.0, 74, 1.2, 0.8), (62.0, 76, 10.2, 1.0), (72.0, 74, 1.2, 0.75), (73.0, 71, 1.2, 0.7), (74.0, 69, 2.2, 0.75), (76.0, 71, 8.0, 0.9),
        (88.0, 74, 1.2, 0.8), (89.0, 76, 1.2, 0.8), (90.0, 79, 2.2, 0.9), (92.0, 76, 1.2, 0.8), (93.0, 74, 1.2, 0.8), (94.0, 76, 2.2, 0.85), (96.0, 79, 4.2, 0.95), (100.0, 81, 9.0, 1.0), (109.0, 79, 1.2, 0.8), (110.0, 76, 1.2, 0.8), (111.0, 74, 1.2, 0.75), (112.0, 76, 14.5, 1.0),
    ];
    s.clip("lead", "Somebody stands up", LEAD, 8.0 * BAR, 0.0, &by_hand(&lead, 22, 0.14));
    s.clip("lead", "It opens wider", CHORUS2 + 64.0, 4.0 * BAR, 0.0, &[(0.0, 67, 7.5, 0.85), (8.0, 64, 7.5, 0.8), (16.0, 62, 7.5, 0.8), (24.0, 59, 7.5, 0.75), (32.0, 60, 7.5, 0.85), (40.0, 64, 7.5, 0.85), (48.0, 68, 14.0, 0.95)]);
    s.clip("lead", "The door comes off", LAST + 64.0, 7.0 * BAR, 0.0, &[(0.0, 76, 15.0, 0.95), (16.0, 74, 7.5, 0.85), (24.0, 71, 7.5, 0.85), (32.0, 74, 15.0, 0.95), (48.0, 71, 7.5, 0.85), (56.0, 67, 7.5, 0.8), (64.0, 69, 15.0, 0.9), (80.0, 71, 14.0, 0.9), (96.0, 76, 14.0, 1.0)]);
}

fn rest(s: &mut Song) {
    // an organ that somebody plays standing, in the same turning box as always
    s.add("organ", "organ", "Dirty rock", json!({"rotary": "off"}));
    s.add("merry", "organ_turns", "Growling", json!({}));
    s.add("channel", "organ_ch", "", json!({"level": -8, "pan": 0.25, "send1": -22, "send2": -22, "hpf_on": "on", "hpf": 180}));
    s.chain("organ organ_turns organ_ch");
    s.moves("organ_turns", "speed", &[(0.0, 1.0), (CHORUS, 2.0), (RIFF2, 1.0), (CHORUS2, 2.0), (QUIET, 1.0), (QUIET + 96.0, 2.0), (LEAD + 64.0, 1.0), (LAST, 2.0), (LAST + 160.0, 0.0)]);
    let three: Vec<&[u8]> = vec![&[60, 64, 67], &[59, 62, 67], &[57, 62, 66], &[59, 64, 68], &[60, 64, 67], &[59, 62, 67], &[60, 64, 69], &[59, 64, 68]];
    for (at, name) in [(CHORUS, "It opens"), (CHORUS2, "It opens wider")] {
        s.clip("organ", name, at, 8.0 * BAR, 0.0, &chords(BAR, 0.8, &three));
    }
    s.clip("organ", "With the lights off", QUIET + 64.0, 4.0 * BAR, 0.0, &chords(32.0, 0.5, &[&[57, 60, 64], &[59, 63, 66]]));
    s.clip("organ", "The door comes off", LAST, 12.0 * BAR, 0.0, &[chords(32.0, 0.8, &[&[59, 64, 67], &[59, 64, 67], &[60, 64, 67], &[59, 62, 66], &[57, 60, 64]]), vec![(160.0, 52, 30.0, 0.9), (160.0, 59, 30.0, 0.9), (160.0, 64, 30.0, 0.9)]].concat());
    // reeds, in the verses, that answer the bass
    s.add("electric", "keys", "Super reeds", json!({}));
    s.add("heater", "keys_hot", "Lukewarm", json!({}));
    s.add("skies", "keys_springs", "Springs, surf", json!({"mix": 0.25}));
    s.add("channel", "keys_ch", "", json!({"level": 3, "pan": -0.4, "send1": -20, "hpf_on": "on", "hpf": 160}));
    s.chain("keys keys_hot keys_springs keys_ch");
    let answer: Vec<N> = [(12.0, 1.0, 0.8), (14.0, 1.6, 0.7), (28.0, 0.8, 0.7), (30.0, 1.6, 0.8)].into_iter().flat_map(|(x, l, v)| [59, 62, 67].map(|p| (x, p, l, v))).collect();
    s.clip("keys", "Only the bass knows", VERSE, 8.0 * BAR, 32.0, &answer);
    s.clip("keys", "Nobody sits down", VERSE2, 8.0 * BAR, 32.0, &softer(&answer, 1.1));
}

//! 92 bpm, D minor, with the low string down in D. Four people in a room: one who says it, one
//! guitar that is recorded twice, a bass with teeth and a kit that never plays more than it has to.

use super::{N, Song, by_hand, lazy, moved, row, softer, times};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;
const BAND: f32 = 4.0 * BAR;
const RIFF: f32 = 8.0 * BAR;
const VERSE: f32 = 12.0 * BAR;
const RISE: f32 = 20.0 * BAR;
const CHORUS: f32 = 24.0 * BAR;
const RIFF2: f32 = 32.0 * BAR;
const VERSE2: f32 = 36.0 * BAR;
const RISE2: f32 = 44.0 * BAR;
const CHORUS2: f32 = 48.0 * BAR;
const SOLO: f32 = 56.0 * BAR;
const QUIET: f32 = 64.0 * BAR;
const BUILD: f32 = 72.0 * BAR;
const LAST: f32 = 76.0 * BAR;
const STOP: f32 = 88.0 * BAR;
const END: f32 = 92.0 * BAR;

/// How late the sixteenths between the eighths are: the whole band leans on them.
const LATE: f32 = 0.12;

/// Step, root, whether it is a chord, length and strength. What is soft is under the palm.
type Blow = (f32, u8, bool, f32, f32);
/// The riff: it says something, stops, and answers with a note that should not be there.
const RIFFS: [Blow; 19] = [
    (0.0, 38, true, 1.7, 1.0), (2.0, 38, false, 0.6, 0.4), (3.0, 50, false, 0.9, 0.85), (5.0, 48, false, 0.8, 0.8), (6.0, 50, false, 1.6, 0.92), (10.0, 41, true, 1.7, 0.95), (12.0, 43, false, 0.9, 0.85), (13.0, 41, false, 0.9, 0.8), (14.0, 38, true, 1.7, 0.95),
    (16.0, 38, true, 1.7, 1.0), (18.0, 38, false, 0.6, 0.4), (19.0, 50, false, 0.9, 0.85), (21.0, 48, false, 0.8, 0.8), (22.0, 50, false, 1.6, 0.92), (26.0, 44, false, 0.9, 0.95), (27.0, 43, false, 0.9, 0.85), (28.0, 41, true, 1.6, 0.95), (30.0, 38, false, 0.7, 0.45), (31.0, 48, false, 0.8, 0.8),
];
/// When it is said out loud: it holds under the words and moves in their holes.
const LOUD: [Blow; 13] = [
    (0.0, 38, true, 5.6, 1.0), (6.0, 41, true, 1.7, 0.9), (8.0, 43, true, 3.6, 0.97), (12.0, 44, true, 1.7, 0.95), (14.0, 43, true, 1.7, 0.9),
    (16.0, 41, true, 2.6, 0.95), (19.0, 38, false, 0.7, 0.45), (20.0, 38, false, 0.7, 0.4), (21.0, 38, false, 0.7, 0.45), (22.0, 48, true, 1.6, 0.92), (24.0, 38, true, 4.6, 1.0), (30.0, 41, false, 0.9, 0.85), (31.0, 43, false, 0.9, 0.85),
];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.parts(92.0, &[(0.0, "One amplifier"), (BAND, "The others come in"), (RIFF, "Price on the pill"), (VERSE, "White coat"), (RISE, "Tell me"), (CHORUS, "How I could"), (RIFF2, "Again"), (VERSE2, "Two hands"), (RISE2, "Tell me twice"), (CHORUS2, "Just cure a man"), (SOLO, "The switch"), (QUIET, "One hand for the fever"), (BUILD, "Not for sale"), (LAST, "Gave it away"), (STOP, "Said alone")]);
    drums(&mut s);
    low(&mut s);
    guitars(&mut s);
    voices(&mut s);
    desk(&mut s);
    s.done()
}

fn drums(s: &mut Song) {
    // a snare that rings high, and a room that is heard between the blows
    s.add("neighbours", "drums", "Next door", json!({"wires": 0.3, "vel": 0.8, "human": 0.35, "snare_tune": 1.5, "snare_snap": 0.35, "kick_snap": 0.35, "kick_low": 1.5, "toms_tune": -1, "room": -7, "r_far": 5, "r_size": 0.35, "r_crush": 0.6, "over": -7, "b_glue": 0.35, "b_beside": 0.35, "b_dirt": 0.2, "b_high": 2}));
    s.add("drum_bus", "drums_bus", "Harder", json!({"punch": 0.4, "squash": 0.25, "box_": -3}));
    s.add("density", "drums_full", "Drums, full", json!({"amount": 0.3}));
    s.add("channel", "drums_ch", "", json!({"level": 3, "send1": -22, "send2": -34}));
    s.chain("drums drums_bus drums_full drums_ch");
    // the room closes for who speaks and opens for who shouts
    s.moves("drums", "room", &[(0.0, -7.0), (VERSE - 0.1, -7.0), (VERSE, -13.0), (RISE, -11.0), (CHORUS - 0.1, -8.0), (CHORUS, -5.0), (VERSE2 - 0.1, -6.0), (VERSE2, -13.0), (RISE2, -11.0), (CHORUS2 - 0.1, -8.0), (CHORUS2, -5.0), (QUIET - 0.1, -6.0), (QUIET, -10.0), (LAST - 0.1, -6.0), (LAST, -3.0)]);

    let riff = [row(36, "X..x..X...X...X. X..x..X...X.x..."), row(38, "....X..-....X..- ....X..-.-..X.-x"), row(46, "X...x...X...x... X...x...X...x...")].concat();
    // hats that count, a snare that whispers between its blows
    let verse = [row(36, "X.....X...x..... X..x..X...x....x"), row(38, "....X..-.-..X..- ....X..-.-..X-.-"), row(42, "X-x-X-xoX-x-X-xo X-x-X-xoX-x-X-x.")].concat();
    let tail = vec![(31.0, 46, 1.0, 0.7)];
    let loud = [row(36, "X.....X.X...x... X..x..X.X.....x."), row(38, "....X.......X..- ....X..-....X..x"), row(57, "X...x...X...x... X...x...X...x...")].concat();
    let fills: [Vec<N>; 4] = [
        [row(36, "X.....X.X.......") , row(38, "....X...x.xX...."), row(45, "............xX.."), row(41, "..............XX")].concat(),
        [row(36, "X...X...X...X..."), row(38, "....X..xX.XxX.Xx")].concat(),
        [row(36, "X..x..X........."), row(38, "....X.......XXXX"), row(46, "X...x...........")].concat(),
        [row(38, "X.xxX.xx........"), row(48, "........X.x....."), row(41, "...........xXxXX"), row(36, "X...X...X...X...")].concat(),
    ];
    // the last bar of a part is a fill, and what follows starts with a crash
    let part = |what: &[N], bars: usize, fill: usize, crash: bool| -> Vec<N> {
        let end = bars as f32 * BAR;
        let mut all: Vec<N> = times(bars.div_ceil(2), 2.0 * BAR, what).into_iter().filter(|n| n.0 < end - BAR).collect();
        all.extend(moved(&fills[fill], end - BAR, 0));
        if crash {
            all.push((0.0, 49, 10.0, 1.0));
        }
        by_hand(&lazy(&all, LATE), fill as u32 + bars as u32, 0.03)
    };
    let count: Vec<N> = [row(42, "................ X...X...X...X..."), row(38, "................ ..............xx")].concat();
    s.clip("drums", "Four", 2.0 * BAR, 2.0 * BAR, 0.0, &count);
    s.clip("drums", "The others come in", BAND, 4.0 * BAR, 0.0, &part(&[verse.clone(), tail.clone()].concat(), 4, 2, true));
    s.clip("drums", "Price on the pill", RIFF, 4.0 * BAR, 0.0, &part(&riff, 4, 0, true));
    s.clip("drums", "White coat", VERSE, 8.0 * BAR, 0.0, &part(&[verse.clone(), tail.clone()].concat(), 8, 2, true));
    let toms = |force: f32| -> Vec<N> {
        let beat = [row(36, "X...X...X...X..."), row(41, "X.xX..x.X.xX..x."), row(38, "....X.......X...")].concat();
        let mut all: Vec<N> = times(3, BAR, &beat).into_iter().map(|n| (n.0, n.1, n.2, n.3 * (force + n.0 * 0.004))).collect();
        all.extend((0..14).map(|i| (48.0 + i as f32, 38, 1.0, (force + 0.02 * i as f32).min(1.0))));
        all.extend([48.0, 52.0, 56.0, 60.0].map(|x| (x, 36, 1.0, 0.95)));
        by_hand(&all, 31, 0.03)
    };
    s.clip("drums", "Tell me", RISE, 4.0 * BAR, 0.0, &toms(0.62));
    s.clip("drums", "How I could", CHORUS, 8.0 * BAR, 0.0, &part(&loud, 8, 1, true));
    s.clip("drums", "Again", RIFF2, 4.0 * BAR, 0.0, &part(&riff, 4, 2, true));
    s.clip("drums", "Two hands", VERSE2, 8.0 * BAR, 0.0, &part(&[verse.clone(), tail.clone(), row(53, "X...x...X...x... X...x...X...x...")].concat(), 8, 0, true));
    s.clip("drums", "Tell me twice", RISE2, 4.0 * BAR, 0.0, &toms(0.7));
    s.clip("drums", "Just cure a man", CHORUS2, 8.0 * BAR, 0.0, &part(&loud, 8, 3, true));
    s.clip("drums", "The switch", SOLO, 8.0 * BAR, 0.0, &part(&riff, 8, 1, true));
    let far = [row(37, "............x..."), row(36, "X.........o....."), row(42, "o...o...o...o.-.")].concat();
    s.clip("drums", "One hand for the fever", QUIET, 8.0 * BAR, 0.0, &by_hand(&[vec![(0.0, 49, 12.0, 0.8)], times(8, BAR, &far)].concat(), 41, 0.05));
    // each bar twice as many as the one before, and nothing at all in the last beat
    let mut build: Vec<N> = (0..16).map(|k| (k as f32 * 4.0, 36, 1.0, 0.7 + 0.018 * k as f32)).filter(|n| n.0 < 60.0).collect();
    for (bar, each) in [(0, 4.0), (1, 4.0), (2, 2.0), (3, 1.0)] {
        build.extend((0..(BAR / each) as usize).map(|k| bar as f32 * BAR + k as f32 * each).filter(|x| *x < 60.0).map(|x| (x, 38, 1.0, 0.42 + 0.0095 * x)));
    }
    s.clip("drums", "Not for sale", BUILD, 4.0 * BAR, 0.0, &by_hand(&build, 42, 0.03));
    // half as fast, and so twice as heavy
    let half = [row(36, "X..x......X..x.. X..x..X...x....."), row(38, "........X......- ........X.....xx"), row(49, "X.......X....... X.......X......."), row(57, "....x.......x... ....x.......x...")].concat();
    s.clip("drums", "Gave it away", LAST, 12.0 * BAR, 0.0, &[part(&half, 8, 3, true), moved(&part(&loud, 4, 1, true), 8.0 * BAR, 0)].concat());
    s.clip("drums", "The last blow", STOP, 4.0 * BAR, 0.0, &[(0.0, 36, 4.0, 1.0), (0.0, 38, 4.0, 1.0), (0.0, 49, 24.0, 1.0), (0.0, 57, 24.0, 0.95), (48.0, 36, 4.0, 1.0), (48.0, 38, 4.0, 1.0), (48.0, 49, 24.0, 1.0), (48.0, 57, 24.0, 0.95)]);
}

fn blows(what: &[Blow], tones: &'static [u8]) -> Vec<N> {
    what.iter().flat_map(|&(x, root, chord, l, v)| if chord { tones } else { &tones[..1] }.iter().map(move |t| (x, root + t, l, v))).collect()
}

fn low(s: &mut Song) {
    // fingers near the bridge; its low end goes clean under an amplifier that bites
    s.add("low_four", "bass", "Growls at the bridge", json!({"neck": "five strings", "age": 0.1, "drive": 0.15, "ghost": 0.35, "vel": 0.8}));
    s.add("amp", "bass_amp", "Bass with teeth", json!({"mix": 0.4}));
    s.add("comp", "bass_firm", "Bass, firm", json!({}));
    s.add("channel", "bass_ch", "", json!({"level": 3, "hpf_on": "on", "hpf": 30, "lmf": -2, "lmf_freq": 300, "hmf": 2, "hmf_freq": 1100}));
    s.chain("bass bass_amp bass_firm bass_ch");
    s.moves("bass_amp", "mix", &[(0.0, 0.5), (VERSE - 0.1, 0.5), (VERSE, 0.3), (CHORUS - 0.1, 0.35), (CHORUS, 0.6), (VERSE2 - 0.1, 0.5), (VERSE2, 0.33), (CHORUS2 - 0.1, 0.35), (CHORUS2, 0.6), (QUIET - 0.1, 0.6), (QUIET, 0.1), (BUILD, 0.2), (LAST - 0.1, 0.6), (LAST, 0.7)]);
    let riff = by_hand(&lazy(&RIFFS.iter().map(|&(x, r, _, l, v)| (x, r - 12, l, v.max(0.6))).collect::<Vec<_>>(), LATE), 51, 0.03);
    let loud = by_hand(&LOUD.iter().map(|&(x, r, _, l, v)| (x, r - 12, l, v.max(0.65))).collect::<Vec<_>>(), 52, 0.03);
    // the verse is his: the same tune as the riff, with dead notes that push it
    let verse: Vec<N> = by_hand(&lazy(&[
        (0.0, 26, 1.8, 0.98), (2.0, 26, 0.4, 0.3), (3.0, 38, 0.8, 0.8), (5.0, 36, 0.7, 0.7), (6.0, 38, 1.4, 0.85), (8.0, 26, 0.4, 0.3), (9.0, 26, 0.4, 0.28), (10.0, 29, 1.6, 0.88), (12.0, 31, 0.8, 0.78), (13.0, 29, 0.8, 0.72), (14.0, 26, 1.6, 0.85),
        (16.0, 26, 1.8, 0.98), (18.0, 26, 0.4, 0.3), (19.0, 38, 0.8, 0.8), (21.0, 36, 0.7, 0.7), (22.0, 38, 1.4, 0.85), (24.0, 26, 0.4, 0.3), (25.0, 33, 0.8, 0.7), (26.0, 32, 0.8, 0.85), (27.0, 31, 0.8, 0.78), (28.0, 29, 1.6, 0.88), (30.0, 24, 0.8, 0.75), (31.0, 25, 0.8, 0.78),
    ], LATE), 53, 0.03);
    s.clip("bass", "The others come in", BAND, 4.0 * BAR, 32.0, &riff);
    s.clip("bass", "Price on the pill", RIFF, 4.0 * BAR, 32.0, &riff);
    // one note that climbs with who asks
    let rise: Vec<N> = by_hand(&(0..30).map(|k| (k as f32 * 2.0, [26, 27, 29, 31][k / 8], 1.7, if k % 4 == 0 { 0.92 } else { 0.7 + 0.005 * k as f32 })).collect::<Vec<_>>(), 54, 0.03);
    for (at, name) in [(VERSE, "White coat"), (VERSE2, "Two hands")] {
        s.clip("bass", name, at, 8.0 * BAR, 32.0, &verse);
        s.clip("bass", "Tell me", at + 8.0 * BAR, 4.0 * BAR, 0.0, &rise);
        s.clip("bass", "Loud", at + 12.0 * BAR, 8.0 * BAR, 32.0, &loud);
    }
    s.clip("bass", "Again", RIFF2, 4.0 * BAR, 32.0, &riff);
    s.clip("bass", "The switch", SOLO, 8.0 * BAR, 32.0, &verse);
    s.clip("bass", "One hand for the fever", QUIET, 8.0 * BAR, 64.0, &[(0.0, 26, 13.0, 0.6), (14.0, 36, 1.7, 0.5), (16.0, 38, 14.0, 0.55), (32.0, 34, 13.0, 0.58), (46.0, 33, 1.7, 0.5), (48.0, 31, 14.0, 0.55)]);
    s.clip("bass", "Not for sale", BUILD, 4.0 * BAR, 0.0, &by_hand(&(0..30).map(|k| (k as f32 * 2.0, 26, 1.7, 0.55 + 0.014 * k as f32)).collect::<Vec<_>>(), 55, 0.03));
    s.clip("bass", "Gave it away", LAST, 8.0 * BAR, 32.0, &riff);
    s.clip("bass", "Gave it away", LAST + 8.0 * BAR, 4.0 * BAR, 32.0, &loud);
    s.clip("bass", "The last blow", STOP, 4.0 * BAR, 0.0, &[(0.0, 26, 14.0, 1.0), (48.0, 26, 14.0, 1.0)]);
}

fn guitars(s: &mut Song) {
    // the same person twice, each time with another amplifier and two microphones on it
    s.add("real_guitar", "left", "Rap over a riff", json!({"take": 2, "low": 38, "scratch": 0.33}));
    s.add("filter", "left_radio", "Old radio", json!({"mix": 0, "level": -8}));
    s.add("amp", "left_amp", "Seventies riff", json!({"gain": 0.66, "middle": 0.62, "mic2": "ribbon", "second": 0.35, "place2": 0.5, "far2": 0.1, "aligned": "on"}));
    s.add("channel", "left_ch", "", json!({"level": 1.5, "pan": -0.8, "send1": -24, "hpf_on": "on", "hpf": 85, "lmf": -2, "lmf_freq": 350, "hmf": -3, "hmf_freq": 2700, "hmf_q": 0.8}));
    s.chain("left left_amp left_radio left_ch");
    s.add("real_guitar", "right", "Rap over a riff", json!({"take": 7, "low": 38, "pickup": "both"}));
    s.add("amp", "right_amp", "Tight riff, right", json!({"gain": 0.36, "mic2": "condenser", "second": 0.3, "place2": 0.6, "far2": 0.15, "aligned": "on"}));
    s.add("channel", "right_ch", "", json!({"level": 4, "pan": 0.8, "send1": -24, "hpf_on": "on", "hpf": 85, "lmf": -2, "lmf_freq": 320, "hmf": -3, "hmf_freq": 2500, "hmf_q": 0.8}));
    s.chain("right right_amp right_ch");
    // the same hands play each part in their own way
    let ways = [(0.0, "rap and riff"), (VERSE, "tight funk"), (RISE, "only downstrokes"), (CHORUS, "angry"), (RIFF2, "rap and riff"), (VERSE2, "greasy funk"), (RISE2, "only downstrokes"), (CHORUS2, "angry"), (SOLO, "rap and riff"), (BUILD, "only downstrokes"), (LAST, "heavy and dragging"), (LAST + 8.0 * BAR, "on the stage")];
    for id in ["left", "right"] {
        s.ops.push(json!({"op": "automate", "id": id, "param": "style", "points": ways.iter().map(|(step, value)| json!({"step": step, "value": value})).collect::<Vec<_>>()}));
    }
    // it starts small, as behind a door, in the middle
    s.moves("left_radio", "mix", &[(0.0, 1.0), (BAND - 0.1, 1.0), (BAND, 0.0)]);
    // they leave room for who shouts over them
    for (id, level) in [("left_ch", 1.5), ("right_ch", 4.0)] {
        s.turns(id, "level", &[(0.0, level), (RISE - 2.0, level - 1.5), (CHORUS - 2.0, level - 3.0), (RIFF2, level), (VERSE2, level - 0.5), (RISE2 - 2.0, level - 1.5), (CHORUS2 - 2.0, level - 3.0), (SOLO, level), (LAST - 2.0, level - 2.5), (STOP, level)]);
    }
    s.moves("left_ch", "pan", &[(0.0, 0.0), (BAND - 0.1, 0.0), (BAND, -0.35), (RIFF - 0.1, -0.35), (RIFF, -0.8)]);

    let riff = |both: bool| blows(&RIFFS, if both { &[0, 7, 12] } else { &[0, 7] });
    let loud = |both: bool| blows(&LOUD, if both { &[0, 7, 12] } else { &[0, 7] });
    s.clip("left", "One amplifier", 0.0, BAND, 32.0, &riff(true));
    s.clip("left", "The others come in", BAND, 4.0 * BAR, 32.0, &riff(true));
    for (id, both) in [("left", true), ("right", false)] {
        s.clip(id, "Price on the pill", RIFF, 4.0 * BAR, 32.0, &riff(both));
        s.clip(id, "How I could", CHORUS, 8.0 * BAR, 32.0, &loud(both));
        s.clip(id, "Again", RIFF2, 4.0 * BAR, 32.0, &riff(both));
        s.clip(id, "Just cure a man", CHORUS2, 8.0 * BAR, 32.0, &loud(both));
        // under the palm, higher with each bar, and with its mouth more open
        for (at, name) in [(RISE, "Tell me"), (RISE2, "Tell me twice")] {
            let notes: Vec<N> = (0..30).flat_map(|k| [0u8, 7].map(|t| (k as f32 * 2.0, [38, 39, 41, 43][k / 8] + t, 1.6, if k < 16 { 0.42 + 0.01 * k as f32 } else { 0.62 + 0.012 * k as f32 }))).collect();
            s.clip(id, name, at, 4.0 * BAR, 0.0, &notes);
        }
        let grows: Vec<N> = (0..30).flat_map(|k| [0u8, 7].map(|t| (k as f32 * 2.0, 38 + t, 1.6, 0.3 + 0.022 * k as f32))).collect();
        s.clip(id, "Not for sale", BUILD, 4.0 * BAR, 0.0, &grows);
        s.clip(id, "Gave it away", LAST, 8.0 * BAR, 32.0, &riff(both));
        s.clip(id, "Gave it away", LAST + 8.0 * BAR, 4.0 * BAR, 32.0, &loud(both));
        let end = |x: f32| [38u8, 45, 50].map(|p| (x, p, 14.0, 1.0));
        s.clip(id, "The last blow", STOP, 4.0 * BAR, 0.0, &[end(0.0), end(48.0)].concat());
    }
    // in the verses only one: strings that the fingers do not let sound, and a chord like a slap
    let dry: Vec<N> = row(0, "o.oo..oo.oo..oo. o.oo..o..oo..oo.").into_iter().flat_map(|(x, _, l, _)| [57u8, 60, 65].map(|p| (x, p, l * 0.5, if x % 4.0 == 0.0 { 0.3 } else { 0.22 }))).collect();
    let slap = |xs: &[f32]| -> Vec<N> { xs.iter().flat_map(|&x| [57u8, 60, 65].map(|p| (x, p, 0.8, 0.95))).collect() };
    let calm: Vec<N> = dry.iter().copied().filter(|n| n.0 != 4.0).chain(slap(&[4.0])).collect();
    let more: Vec<N> = dry.iter().copied().filter(|n| ![4.0, 7.0, 20.0, 29.0].contains(&n.0)).chain(slap(&[4.0, 7.0, 20.0, 29.0])).collect();
    s.clip("left", "Dry", VERSE + 2.0 * BAR, 2.0 * BAR, 0.0, &calm);
    s.clip("left", "Dry", VERSE + 4.0 * BAR, 4.0 * BAR, 32.0, &more);
    s.clip("left", "Dry", VERSE2, 8.0 * BAR, 32.0, &more);
    // and the other one answers the ends of the lines
    let answer: Vec<N> = [(14.0, 38u8, 1.6), (30.0, 41, 0.8), (31.0, 43, 0.8)].into_iter().flat_map(|(x, r, l)| [0, 7].map(|t| (x, r + t, l, 0.95))).collect();
    s.clip("right", "Answers", VERSE2, 8.0 * BAR, 32.0, &answer);
    s.clip("right", "The switch", SOLO, 8.0 * BAR, 32.0, &riff(false));

    // who has nothing to prove but a switch, a pedal that says wah and another that takes it up an octave
    s.add("real_guitar", "lead", "Paid by the hour", json!({"take": 4, "ties": "bends", "low": 38, "sustain": 0.5, "feedback": 0.35, "vib": 38}));
    s.add("filter", "lead_wah", "", json!({"a_type": "band", "a_reso": 0.55, "a_cutoff": 900, "level": 8, "mix": 0}));
    s.add("amp", "lead_amp", "Lead that sings", json!({"gain": 0.6}));
    s.add("echo", "lead_echo", "Worn tape", json!({"time": "1/8.", "mix": 0.14}));
    s.add("channel", "lead_ch", "", json!({"level": -2.5, "pan": -0.1, "send1": -20, "send2": -18, "hpf_on": "on", "hpf": 140}));
    s.chain("lead lead_wah lead_amp lead_echo lead_ch");
    let solo: Vec<N> = vec![
        // a note that is cut in sixteenths
        (0.0, 62, 15.0, 0.95), (15.0, 60, 1.0, 0.8), (16.0, 65, 15.5, 1.0),
        // through the wah
        (32.0, 62, 0.9, 0.85), (33.0, 65, 0.9, 0.8), (34.0, 67, 1.7, 0.95), (36.0, 62, 0.8, 0.75), (37.0, 65, 0.8, 0.8), (38.0, 68, 1.7, 0.95), (40.0, 67, 0.9, 0.85), (41.0, 65, 0.9, 0.8), (42.0, 62, 2.6, 0.9), (46.0, 60, 0.9, 0.7), (47.0, 62, 0.9, 0.75),
        (48.0, 69, 2.7, 0.95), (51.0, 67, 0.9, 0.8), (52.0, 65, 0.9, 0.8), (53.0, 67, 0.9, 0.8), (54.0, 65, 0.9, 0.75), (55.0, 62, 0.9, 0.75), (56.0, 60, 1.6, 0.8), (58.0, 62, 5.0, 0.95),
        // up and down an octave
        (64.0, 62, 3.7, 1.0), (68.0, 65, 3.7, 1.0), (72.0, 67, 3.7, 1.0), (76.0, 68, 3.7, 1.0), (80.0, 69, 7.6, 1.0), (88.0, 67, 7.5, 1.0),
    ].into_iter().chain((0..24).map(|k| (96.0 + k as f32, [62u8, 65, 67, 69, 72, 74][k / 4], 0.8, if k % 4 == 0 { 0.98 } else { 0.8 }))).chain([(120.0, 77, 7.5, 1.0)]).collect();
    s.clip("lead", "The switch", SOLO, 8.0 * BAR, 0.0, &solo);
    // the switch: it cuts what goes to the amplifier in sixteenths, faster in the second bar
    let mut cut = vec![(0.0, 0.0), (SOLO + 2.0, 0.0)];
    for k in 0..40 {
        let x = if k < 16 { k as f32 } else { 16.0 + (k - 16) as f32 * 2.0 / 3.0 };
        if x < 31.5 && k > 1 {
            let long = if k < 16 { 0.5 } else { 0.33 };
            cut.extend([(SOLO + x + long - 0.03, 0.0), (SOLO + x + long, -60.0), (SOLO + x + 2.0 * long - 0.03, -60.0), (SOLO + x + 2.0 * long, 0.0)]);
        }
    }
    s.moves("lead", "level", &cut);
    s.moves("lead_echo", "mix", &[(0.0, 0.0), (SOLO + 31.0, 0.0), (SOLO + 32.0, 0.14)]);
    let wah: Vec<(f32, f32)> = (0..17).map(|k| (SOLO + 32.0 + 2.0 * k as f32, if k % 2 == 0 { 520.0 } else { 1900.0 - 60.0 * (k % 5) as f32 })).collect();
    s.moves("lead_wah", "a_cutoff", &wah);
    s.moves("lead_wah", "mix", &[(0.0, 0.0), (SOLO + 31.9, 0.0), (SOLO + 32.0, 0.85), (SOLO + 63.9, 0.85), (SOLO + 64.0, 0.0)]);
    // the foot: each note goes up an octave and comes back, and the last one falls two
    let mut foot = vec![(0.0, 0.0)];
    for k in 0..4 {
        let x = SOLO + 64.0 + 4.0 * k as f32;
        foot.extend([(x + 0.9, 0.0), (x + 1.4, 12.0), (x + 3.2, 12.0), (x + 3.7, 0.0)]);
    }
    foot.extend([80.0, 82.0, 84.0, 86.0].into_iter().flat_map(|x| [(SOLO + x, 0.0), (SOLO + x + 1.0, 12.0), (SOLO + x + 1.9, 0.0)]));
    foot.extend([(SOLO + 89.0, 0.0), (SOLO + 95.0, -24.0), (SOLO + 95.8, -24.0), (SOLO + 95.9, 0.0)]);
    s.moves("lead", "pedal", &foot);
    // over the end, two notes that do not let go
    s.clip("lead", "Gave it away", LAST + 8.0 * BAR, 4.0 * BAR, 0.0, &[(0.0, 74, 15.0, 0.95), (16.0, 77, 7.5, 0.95), (24.0, 72, 7.5, 0.9), (32.0, 74, 15.0, 1.0), (48.0, 80, 7.5, 1.0), (56.0, 79, 7.5, 1.0)]);

    // clean and near, when there is nobody else
    s.add("real_guitar", "clean", "Almost nothing", json!({"take": 11, "low": 38, "ring": 0.6}));
    s.add("amp", "clean_amp", "Big and clean", json!({"gain": 0.35}));
    s.add("echo", "clean_echo", "Dotted and dark", json!({"mix": 0.25}));
    s.add("channel", "clean_ch", "", json!({"level": 3, "pan": 0.25, "send1": -18, "send2": -12, "hpf_on": "on", "hpf": 110}));
    s.chain("clean clean_amp clean_echo clean_ch");
    let few: Vec<N> = [[50u8, 57, 60, 65], [50, 57, 64, 65], [46, 57, 62, 65], [43, 58, 62, 67]].iter().enumerate().flat_map(|(i, c)| [(0.0, 0usize), (3.0, 1), (6.0, 2), (8.0, 3), (11.0, 2), (14.0, 1)].map(|(x, k)| (i as f32 * BAR + x, c[k], 6.0, if k == 0 { 0.7 } else { 0.5 + 0.05 * k as f32 }))).collect();
    s.clip("clean", "One hand for the fever", QUIET, 8.0 * BAR, 64.0, &few);
}

/// Said more than sung: one line for each bar, from two sixteenths before it. `X` is where it leans,
/// `x` less and `o` hardly; the last one of each line falls.
fn said(lines: &[(&str, [u8; 3])], force: f32) -> Vec<N> {
    let mut all: Vec<N> = Vec::new();
    for (bar, (line, tones)) in lines.iter().enumerate() {
        let at: Vec<(usize, char)> = line.chars().enumerate().filter(|(_, c)| *c != '.').collect();
        for (i, &(x, c)) in at.iter().enumerate() {
            let next = at.get(i + 1).map_or(x as f32 + 3.0, |n| n.0 as f32);
            let (tone, v) = match c { 'X' => (tones[0], 1.0), 'x' => (tones[1], 0.94), _ => (tones[2], 0.86) };
            let tone = if i + 1 == at.len() { tones[1] } else { tone };
            all.push((bar as f32 * BAR + x as f32, tone, (next - x as f32 - 0.12).min(3.0), v * force));
        }
    }
    all
}

/// Two lines in each clip, which are those of one breath: a phrase is not cut in the middle.
fn breaths(s: &mut Song, id: &str, name: &str, at: f32, notes: &[N], words: &[&str]) {
    for (k, words) in words.iter().enumerate() {
        let from = k as f32 * 2.0 * BAR;
        let some: Vec<N> = notes.iter().filter(|n| (from..from + 2.0 * BAR).contains(&n.0)).map(|n| (n.0 - from, n.1, n.2, n.3)).collect();
        s.clip(id, name, at - 2.0 + from, 2.0 * BAR, 0.0, &some);
        s.says(id, words);
    }
}

/// How high each line is said: near, over the band, and at the end of the breath.
const NEAR: [u8; 3] = [57, 55, 53];
const OVER: [u8; 3] = [60, 57, 55];
const HIGH: [u8; 3] = [62, 60, 57];
const TOP: [u8; 3] = [65, 62, 60];

fn voices(s: &mut Song) {
    // he says it, higher than who talks, and each part takes more of his throat
    s.add("singer", "voice", "Knox, raps angry", json!({"semi": 3}));
    s.turns("voice", "rough", &[(0.0, 0.22), (RISE - 2.0, 0.35), (RISE + 2.0 * BAR - 2.0, 0.45), (CHORUS - 2.0, 0.38), (VERSE2 - 2.0, 0.35), (RISE2 - 2.0, 0.4), (RISE2 + 2.0 * BAR - 2.0, 0.5), (CHORUS2 - 2.0, 0.42), (QUIET - 2.0, 0.0), (BUILD - 2.0, 0.15), (BUILD + BAR - 2.0, 0.35), (BUILD + 2.0 * BAR - 2.0, 0.55), (BUILD + 3.0 * BAR - 2.0, 0.8), (LAST - 2.0, 0.6), (LAST + 4.0 * BAR - 2.0, 0.7), (LAST + 8.0 * BAR - 2.0, 0.85), (STOP, 0.25)]);
    s.turns("voice", "whisper", &[(0.0, 0.0), (QUIET - 2.0, 0.3), (BUILD - 2.0, 0.25), (BUILD + BAR - 2.0, 0.0), (STOP, 0.2)]);
    s.turns("voice", "force", &[(0.0, 0.8), (QUIET - 2.0, 0.4), (BUILD - 2.0, 0.8)]);
    // the throat is what is torn: the desk adds less of its own
    s.add("preamp", "voice_iron", "Voice in front", json!({"drive": 4}));
    s.add("comp", "voice_rap", "Rap", json!({}));
    s.add("saturator", "voice_hot", "Hot tube", json!({"drive": 8}));
    s.add("deesser", "voice_ess", "Voice", json!({}));
    s.add("channel", "voice_ch", "", json!({"level": 0, "send1": -26, "send2": -24, "send3": -60, "hpf_on": "on", "hpf": 120, "lmf": -3, "lmf_freq": 350, "hmf": 5, "hmf_freq": 2900, "hf": 3, "hf_freq": 9000}));
    s.chain("voice voice_iron voice_rap voice_hot voice_ess voice_ch");
    // the echo only takes the last word of what matters
    let throws = [CHORUS - 6.0, CHORUS + 12.0, CHORUS + 44.0, CHORUS + 76.0, CHORUS + 108.0, CHORUS2 - 6.0, CHORUS2 + 12.0, CHORUS2 + 44.0, CHORUS2 + 76.0, CHORUS2 + 108.0, STOP + 28.0];
    s.moves("voice_ch", "send3", &std::iter::once((0.0, -60.0)).chain(throws.into_iter().flat_map(|x| [(x - 0.1, -60.0), (x, -9.0), (x + 3.5, -9.0), (x + 3.6, -60.0)])).collect::<Vec<_>>());
    s.moves("voice_ch", "level", &[(0.0, 1.6), (CHORUS - 2.1, 1.6), (CHORUS - 2.0, 2.3), (VERSE2 - 2.1, 2.3), (VERSE2 - 2.0, 1.6), (CHORUS2 - 2.1, 1.6), (CHORUS2 - 2.0, 2.3), (QUIET - 2.1, 2.3), (QUIET - 2.0, 3.8), (BUILD - 2.1, 3.8), (BUILD - 2.0, 1.6), (LAST - 2.0, 2.3)]);

    const EVEN: &str = ".oX.ooX.ooX.ooX...";
    const PUSH: &str = ".oXo.oXo.oXoo.X...";
    const DOWN: &str = "..X.ooX.ooX.ooX...";
    let first = said(&[("..X.x.x.XoX.ooX...", OVER), (EVEN, OVER), ("..X.xoX..oX.ooX...", OVER), (EVEN, OVER), (PUSH, OVER), (PUSH, OVER), (EVEN, HIGH), (PUSH, HIGH)], 0.95);
    breaths(s, "voice", "White coat", VERSE, &first, &[
        "White coat, black ledger, price on the pill. They sell you the fever, then send you the bill.",
        "Ten floors of glass and nobody sleeps. The cure's in the vault where the company keeps.",
        "My mother stood waiting in line for a name. A number, a window, a stamp and a claim.",
        "I learned how to heal with my back to the wall. So open the door or I'm taking it all.",
    ]);
    let second = said(&[(DOWN, OVER), (PUSH, OVER), (DOWN, OVER), (EVEN, OVER), (".oX.x.X.ooX.o.X...", OVER), (DOWN, HIGH), ("ooX.o.XoooX.o.X...", HIGH), (EVEN, HIGH)], 0.97);
    breaths(s, "voice", "Two hands", VERSE2, &second, &[
        "Suit on the news says the numbers are fine. He's never been cold at the end of a line.",
        "Patent the water and patent the rain. And rent me the needle that carries the pain.",
        "I got two hands and a kitchen light. Stitching the street in the middle of night.",
        "You can keep your money, you can keep your throne. We're healing each other and taking it home.",
    ]);
    const ASK: &str = "..X.o.X.o.X.......";
    let rise = said(&[(ASK, OVER), (ASK, OVER), (ASK, HIGH), (ASK, TOP)], 0.97);
    // it is said over the holes of the band, and what is left of the bar is for the others
    const SHOUT: &str = "..X..xo.x.X..oX...";
    let hook = |tones: [u8; 3]| said(&[(SHOUT, tones), ("", tones), (SHOUT, tones), ("", tones), (SHOUT, tones), ("", tones), (SHOUT, tones)], 1.0);
    const HOOK: &str = "How I could just cure a man. Lay it in my mother's hand. How I could just cure a man, if you'd only let me stand.";
    for (at, up, turn) in [(RISE, CHORUS, "How I could"), (RISE2, CHORUS2, "Just cure a man")] {
        s.clip("voice", "Tell me", at - 2.0, 4.0 * BAR, 0.0, &rise);
        s.says("voice", "Tell me what it's worth. Tell me who decides. Put a price on breath. Watch us come alive.");
        s.clip("voice", turn, up - 2.0, 8.0 * BAR, 0.0, &hook(TOP));
        s.says("voice", HOOK);
    }
    // near the microphone, almost without voice
    let near: Vec<N> = said(&[("..X.x.x.o.X.o.....", NEAR), ("", NEAR), ("..X.x.x.o.X.......", NEAR), ("", NEAR), ("..X.o.o.x.X.X.....", NEAR), ("", NEAR), ("..X.o.o.x.X.X.....", NEAR)], 1.0).into_iter().map(|n| (n.0, n.1 - 5, n.2, n.3 * if n.0 < 90.0 { 0.42 } else { 0.55 })).collect();
    s.clip("voice", "One hand for the fever", QUIET - 2.0, 8.0 * BAR, 0.0, &near);
    s.says("voice", "One hand for the fever. One hand for the fear. Nobody gets sold here. Nobody gets sold here.");
    const SALE: &str = "..X...x...X.......";
    let sale: Vec<N> = said(&[(SALE, NEAR), (SALE, OVER), (SALE, HIGH), (SALE, TOP)], 1.0).into_iter().map(|n| (n.0, n.1, n.2, n.3 * (0.6 + 0.0072 * n.0).min(1.0))).collect();
    s.clip("voice", "Not for sale", BUILD - 2.0, 4.0 * BAR, 0.0, &sale);
    s.says("voice", "Not for sale. Not for sale. Not for sale. Not for sale.");
    // the same line until it is true
    const GAVE: &str = ".oX...X.ooX..oX...";
    let gave = said(&[(GAVE, OVER), (GAVE, OVER), (GAVE, OVER), (GAVE, OVER), (GAVE, HIGH), (GAVE, HIGH), (GAVE, HIGH), (GAVE, HIGH), (GAVE, TOP), (GAVE, TOP), (GAVE, TOP), (GAVE, TOP)], 1.0);
    // no two times with the same strength, or they would be the same take
    let grows = |notes: Vec<N>, from: f32| -> Vec<N> { notes.into_iter().map(|n| (n.0, n.1, n.2, (n.3 * (from + 0.0009 * n.0)).min(1.0))).collect() };
    const TWICE: &str = "You can't sell what I gave away. You can't sell what I gave away.";
    breaths(s, "voice", "Gave it away", LAST, &grows(gave, 0.86), &[TWICE; 6]);
    s.clip("voice", "Said alone", STOP + 14.0, 2.0 * BAR, 0.0, &softer(&said(&[(SHOUT, OVER)], 1.0), 0.8));
    s.says("voice", "How I could just cure a man.");

    // the others, all at one microphone in the corridor
    const GANG: [(&str, &str, u8); 3] = [("gang", "Ivor", 2), ("gang_two", "Dax", 2), ("gang_she", "Raven", 1)];
    for (id, who, many) in GANG {
        s.add("singer", id, "Crowd that shouts", json!({"voice": who, "singers": many, "apart": 0.7, "semi": if who == "Raven" { 7 } else { 3 }, "level": if many > 1 { -4 } else { -7 }}));
    }
    s.add("comp", "gang_comp", "Second voices, together", json!({}));
    s.add("saturator", "gang_hot", "Hot tube", json!({}));
    s.add("channel", "gang_ch", "", json!({"level": -1.5, "send1": -12, "send2": -20, "hpf_on": "on", "hpf": 200, "lmf": -2, "lmf_freq": 400}));
    s.chain("gang gang_comp gang_hot gang_ch");
    s.wire("gang_two.out>gang_comp.in");
    s.wire("gang_she.out>gang_comp.in");
    const BACK: &str = "......X..oX.......";
    for at in [CHORUS, CHORUS2] {
        for (id, ..) in GANG {
            s.clip(id, "Back", at - 2.0, 8.0 * BAR, 0.0, &said(&[("", OVER), (BACK, OVER), ("", OVER), (BACK, OVER), ("", OVER), (BACK, HIGH), ("", OVER), (BACK, HIGH)], 1.0));
            s.says(id, "Cure a man. Not for sale. Cure a man. Not for sale.");
        }
    }
    let back = said(&[(GAVE, NEAR), (GAVE, NEAR), (GAVE, NEAR), (GAVE, NEAR), (GAVE, OVER), (GAVE, OVER), (GAVE, OVER), (GAVE, OVER)], 1.0);
    for (id, ..) in GANG {
        s.clip(id, "Not for sale", BUILD + 2.0 * BAR - 2.0, 2.0 * BAR, 0.0, &said(&[(SALE, OVER), (SALE, OVER)], 1.0));
        s.says(id, "Not for sale. Not for sale.");
        breaths(s, id, "Gave it away", LAST + 4.0 * BAR, &grows(back.clone(), 0.88), &[TWICE; 4]);
    }
}

fn desk(s: &mut Song) {
    s.places(&[
        ("skies", "room", "At three meters", json!({"mix": 1})),
        ("skies", "plate", "Sheet of steel", json!({"mix": 1, "low_cut": 280})),
        ("echo", "throw", "Worn tape", json!({"mix": 1, "time": "1/4", "back": 0.35})),
    ]);
    s.finish(json!({"glue": 0.4, "even": 0.3, "color": 0.3, "shine": 0.2, "mono": 110, "low": 0.5, "warm": -1.2, "clear": 1.5, "air": 3, "dense": 0.4, "gain": 1.8}));
    s.moves("out", "volume", &[(0.0, -2.1), (VERSE - 0.1, -1.6), (VERSE, -2.3), (CHORUS - 0.1, -2.1), (CHORUS, -1.1), (VERSE2 - 0.1, -1.4), (VERSE2, -2.1), (CHORUS2 - 0.1, -1.9), (CHORUS2, -1.1), (QUIET - 0.1, -1.1), (QUIET, -2.1), (LAST - 0.1, -1.6), (LAST, -1.7), (LAST + 8.0 * BAR, -1.3), (STOP, -0.7), (END - 8.0, -0.7), (END - 0.5, -50.0)]);
    s.color(1, "drums");
    s.color(3, "bass");
    s.color(5, "left right lead clean");
    s.color(12, "voice gang gang_two gang_she");
}

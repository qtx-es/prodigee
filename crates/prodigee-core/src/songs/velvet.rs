//! Low guitars that weigh and float, and the synthesizers of a night drive:
//! C sharp minor at 132, that walks at half of the speed or runs at all of it.
//! What matters here is the distance between what whispers and what falls.

use super::table::{bars, bass, part};
use super::{N, Song, by_hand, chords, hits, moved, softer};
use crate::project::Project;
use crate::take::Takes;
use serde_json::{Value, json};

const BAR: f32 = 16.0;
/// Where each part starts.
const DRIVE: f32 = 16.0 * BAR;
const WALL: f32 = 32.0 * BAR;
const BREATH: f32 = 48.0 * BAR;
const HONEY: f32 = 64.0 * BAR;
const CHASE: f32 = 80.0 * BAR;
const NOTHING: f32 = 96.0 * BAR;
const ALL: f32 = 108.0 * BAR;
const AFTER: f32 = 124.0 * BAR;
const END: f32 = 138.0 * BAR;

/// Two bars each: C sharp minor, A, E and B, with notes that do not belong to them.
const WATER: [&[u8]; 4] = [&[49, 56, 63, 64, 68], &[45, 56, 59, 61, 64], &[52, 59, 64, 66, 68], &[47, 54, 61, 63, 66]];
/// The same family when it opens: it starts in A.
const OPEN: [&[u8]; 4] = [&[57, 61, 64, 68], &[56, 59, 64, 66], &[56, 61, 63, 68], &[54, 59, 61, 66]];
const OPEN_ROOTS: [u8; 4] = [33, 40, 37, 35];
/// The run: D is a neighbour that should not be there, and G sharp is major.
const NIGHT: [&[u8]; 4] = [&[61, 64, 68], &[62, 66, 69], &[61, 64, 69], &[60, 63, 68]];
const NIGHT_ROOTS: [u8; 4] = [37, 38, 33, 32];

/// What the voice sings when it all opens: a line for each chord, with the words as they
/// are said.
const TUNE: [N; 33] = [
    (0.0, 73, 5.7, 0.95), (6.0, 71, 1.8, 0.75), (8.0, 71, 1.8, 0.75), (10.0, 73, 3.8, 0.92), (14.0, 71, 1.8, 0.75), (16.0, 68, 1.8, 0.75), (18.0, 68, 1.8, 0.78), (20.0, 69, 1.8, 0.8), (22.0, 68, 4.8, 0.92), (27.0, 64, 3.6, 0.7),
    (32.0, 71, 5.7, 0.95), (38.0, 68, 1.8, 0.75), (40.0, 68, 1.8, 0.78), (42.0, 71, 3.8, 0.94), (46.0, 68, 1.8, 0.75), (48.0, 66, 3.8, 0.8), (52.0, 68, 10.0, 0.9),
    (64.0, 73, 3.8, 0.95), (68.0, 73, 1.8, 0.82), (70.0, 73, 1.8, 0.84), (72.0, 76, 5.8, 1.0), (78.0, 75, 1.8, 0.86), (80.0, 73, 1.8, 0.84), (82.0, 71, 5.8, 0.94), (88.0, 68, 5.0, 0.75),
    (96.0, 71, 3.8, 0.94), (100.0, 71, 1.8, 0.8), (102.0, 71, 1.8, 0.84), (104.0, 75, 5.8, 1.0), (110.0, 73, 1.8, 0.85), (112.0, 71, 3.8, 0.86), (116.0, 68, 3.9, 0.88), (120.0, 66, 7.0, 0.8),
];
/// The bones of the same, for a machine.
const BONES: [N; 11] = [
    (0.0, 73, 15.7, 0.9), (16.0, 68, 15.7, 0.8), (32.0, 71, 15.7, 0.9), (48.0, 66, 3.9, 0.75), (52.0, 68, 11.7, 0.85), (64.0, 73, 7.8, 0.9), (72.0, 76, 9.8, 1.0), (82.0, 71, 13.7, 0.85), (96.0, 71, 7.8, 0.85), (104.0, 75, 11.8, 1.0), (116.0, 66, 11.0, 0.8),
];
/// And what it almost says before. The first line leans on other words the second time.
const WHISPER: [N; 29] = [
    (4.0, 64, 1.8, 0.5), (6.0, 64, 1.8, 0.55), (8.0, 68, 3.8, 0.66), (12.0, 66, 1.8, 0.5), (14.0, 64, 1.8, 0.5), (16.0, 66, 3.8, 0.6), (20.0, 64, 7.5, 0.5),
    (36.0, 64, 1.8, 0.5), (38.0, 64, 1.8, 0.5), (40.0, 64, 1.8, 0.52), (42.0, 69, 3.8, 0.68), (46.0, 68, 1.8, 0.55), (48.0, 66, 1.8, 0.55), (50.0, 64, 11.0, 0.6),
    (66.0, 68, 3.8, 0.62), (70.0, 66, 1.8, 0.5), (72.0, 66, 1.8, 0.55), (74.0, 71, 3.8, 0.72), (78.0, 68, 1.8, 0.55), (80.0, 66, 1.8, 0.55), (82.0, 68, 5.8, 0.64), (88.0, 64, 5.5, 0.5),
    (98.0, 63, 1.8, 0.5), (100.0, 66, 1.8, 0.6), (102.0, 66, 1.8, 0.55), (104.0, 71, 3.8, 0.72), (108.0, 68, 1.8, 0.55), (110.0, 66, 1.8, 0.55), (112.0, 63, 12.0, 0.6),
];
const LEANS: [N; 7] = [(4.0, 68, 3.8, 0.64), (8.0, 66, 1.8, 0.5), (10.0, 64, 1.8, 0.5), (12.0, 66, 3.8, 0.62), (16.0, 64, 1.8, 0.5), (18.0, 66, 3.8, 0.62), (22.0, 64, 7.0, 0.5)];
/// The one that runs.
const CHASED: [N; 27] = [
    (0.0, 73, 6.0, 0.9), (6.0, 76, 2.0, 0.8), (8.0, 80, 8.0, 1.0), (16.0, 78, 3.0, 0.9), (19.0, 76, 3.0, 0.85), (22.0, 75, 2.0, 0.8), (24.0, 73, 7.5, 0.9),
    (32.0, 74, 6.0, 0.9), (38.0, 78, 2.0, 0.8), (40.0, 81, 8.0, 1.0), (48.0, 80, 3.0, 0.9), (51.0, 78, 3.0, 0.85), (54.0, 76, 2.0, 0.8), (56.0, 74, 7.5, 0.9),
    (64.0, 76, 6.0, 0.9), (70.0, 81, 2.0, 0.85), (72.0, 85, 8.0, 1.0), (80.0, 83, 3.0, 0.9), (83.0, 81, 3.0, 0.85), (86.0, 80, 2.0, 0.8), (88.0, 76, 7.5, 0.9),
    (96.0, 75, 6.0, 0.9), (102.0, 80, 2.0, 0.85), (104.0, 84, 8.0, 1.0), (112.0, 83, 4.0, 0.95), (116.0, 80, 4.0, 0.9), (120.0, 75, 7.5, 0.95),
];
/// The heavy one, four bars: step, lowest note, length, and if the hand stops the strings.
const RIFF: [(f32, u8, f32, bool); 24] = [
    (0.0, 37, 3.7, false), (4.0, 37, 0.9, true), (5.0, 37, 0.9, true), (6.0, 37, 3.6, false), (10.0, 40, 3.7, false), (14.0, 37, 0.9, true), (15.0, 37, 0.9, true),
    (16.0, 37, 3.7, false), (20.0, 37, 0.9, true), (21.0, 37, 0.9, true), (22.0, 38, 9.4, false),
    (32.0, 37, 3.7, false), (36.0, 37, 0.9, true), (37.0, 37, 0.9, true), (38.0, 37, 3.6, false), (42.0, 40, 3.7, false), (46.0, 37, 0.9, true), (47.0, 37, 0.9, true),
    (48.0, 33, 5.7, false), (54.0, 37, 0.9, true), (55.0, 37, 0.9, true), (56.0, 35, 5.7, false), (62.0, 37, 0.9, true), (63.0, 37, 0.9, true),
];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.ops.push(json!({"op": "tempos", "points": [
        {"step": 0, "value": 126}, {"step": DRIVE, "value": 132}, {"step": NOTHING - 4.0, "value": 132}, {"step": NOTHING, "value": 120}, {"step": ALL - 32.0, "value": 124}, {"step": ALL, "value": 132},
        {"step": AFTER, "value": 130}, {"step": AFTER + 128.0, "value": 112}, {"step": END, "value": 84}]}));
    let names = [(0.0, "Under water"), (DRIVE, "Night drive"), (WALL, "The wall"), (BREATH, "Breath"), (HONEY, "Honey"), (CHASE, "The chase"), (NOTHING, "Nothing"), (ALL, "Everything"), (AFTER, "Afterglow")];
    s.ops.push(json!({"op": "markers", "markers": names.map(|(step, name)| json!({"step": step, "name": name}))}));
    backwards(&mut s);
    drums(&mut s);
    low(&mut s);
    guitars(&mut s);
    machines(&mut s);
    voices(&mut s);
    falls(&mut s);
    desk(&mut s);
    s.done()
}

/// A cymbal and a chord of guitar with their tails, turned over: they breathe in.
fn backwards(s: &mut Song) {
    let mut one = Song::default();
    one.ops.push(json!({"op": "tempo", "bpm": 132}));
    one.add("mixer", "mix", "", json!({"level1": -4, "level2": -6}));
    one.lone("crash", "metal", json!({}), [0.0, 0.0, -60.0, -60.0]);
    strung(&mut one, "chord", "Riff", json!({"low": 37}), [0.0, 0.0, -60.0, -60.0]);
    one.add("amp", "chord_amp", "Wall, left", json!({"gate": -90}));
    one.add("reverb", "far", "Cathedral", json!({"mix": 0.5}));
    one.wire("crash.out>mix.in1 chord.out>chord_amp.in chord_amp.out>mix.in2 mix.out>far.in far.out>crash_ch.in");
    one.clip("crash", "", 0.0, 32.0, 0.0, &hits(49, 1.0, &[0.0]));
    one.clip("chord", "", 0.0, 32.0, 0.0, &[(0.0, 49, 16.0, 0.9), (0.0, 56, 16.0, 0.9), (0.0, 61, 16.0, 0.9)]);
    s.record("breath", "crash_ch", one, 32.0, 0.0, |t| t.reversed());
}

/// A guitar with its channel: level, place, and what it sends to the room and to the hall.
pub(super) fn strung(s: &mut Song, id: &str, preset: &str, params: Value, [level, pan, room, hall]: [f32; 4]) {
    s.add("real_guitar", id, preset, params);
    s.add("channel", &format!("{id}_ch"), "", json!({"level": level, "pan": pan, "send1": room, "send2": hall}));
}

fn drums(s: &mut Song) {
    s.lone("drums", "metal", json!({}), [3.0, 0.0, -13.0, -30.0]);
    s.add("transient", "drums_punch", "Punch", json!({}));
    s.add("comp", "drums_comp", "Drums, crushed below", json!({}));
    s.chain("drums drums_punch drums_comp drums_ch");
    s.set("drums_ch", json!({"hf": 5, "hf_freq": 7000, "lmf": -2.5, "lmf_freq": 380}));
    let accents: Vec<N> = RIFF.iter().filter(|n| !n.3).map(|n| (n.0, 36, 1.0, 1.0)).collect();
    let small: Vec<N> = RIFF.iter().filter(|n| n.3).map(|n| (n.0, 36, 1.0, 0.78)).collect();
    let back = |bars_: usize| -> Vec<N> { bars(bars_, &[(8.0, 38, 1.0, 1.0), (8.0, 40, 1.0, 0.8)]) };
    let quarters = |n: usize, key: u8, v: f32| -> Vec<N> { (0..n * 4).map(|i| (i as f32 * 4.0, key, 3.0, if i % 2 == 0 { v } else { v * 0.86 })).collect() };
    let ghosts: Vec<N> = vec![(13.0, 38, 1.0, 0.2), (19.0, 38, 1.0, 0.18), (31.0, 38, 1.0, 0.3), (45.0, 38, 1.0, 0.2), (59.0, 38, 1.0, 0.22)];
    let heavy = [accents, small, back(4), quarters(4, 46, 0.8), ghosts.clone()].concat();
    let fill: Vec<N> = [(0.0, 38u8), (1.0, 38), (2.0, 48), (3.0, 48), (4.0, 45), (5.0, 45), (6.0, 41), (7.0, 41)].iter().map(|&(x, p)| (8.0 + x, p, 1.0, 0.82 + 0.02 * x)).collect();
    // sixteen bars of a pattern of four, with crashes where it turns and rolls before
    let full = |one: &[N], fills: &[f32]| -> Vec<N> {
        let mut all: Vec<N> = (0..4).flat_map(|i| moved(one, i as f32 * 64.0, 0)).collect();
        for bar in fills {
            let at = bar * BAR + 8.0;
            all.retain(|n| !(at..at + 8.0).contains(&n.0) || n.1 == 36);
            all.extend(moved(&fill, bar * BAR, 0));
        }
        all.extend([(0.0, 49, 8.0, 1.0), (0.0, 57, 8.0, 0.95), (64.0, 57, 8.0, 0.85), (128.0, 49, 8.0, 0.95), (192.0, 57, 8.0, 0.85)]);
        all
    };
    s.clip("drums", "It falls", WALL, 256.0, 0.0, &full(&heavy, &[7.0, 15.0]));
    // the breath: a stick on the rim, and air
    let light = [bars(4, &[(0.0, 36, 1.0, 0.55), (8.0, 37, 1.0, 0.6), (14.0, 36, 1.0, 0.35)]), (0..32).map(|i| (i as f32 * 2.0, 42, 1.0, if i % 4 == 0 { 0.42 } else { 0.25 })).collect(), vec![(42.0, 36, 1.0, 0.45), (62.0, 46, 2.0, 0.35)]].concat();
    let mut quiet = part(&(0..4).flat_map(|i| moved(&light, i as f32 * 64.0, 0)).collect::<Vec<_>>(), 0.0, 244.0);
    quiet.extend((0..12).map(|i| (244.0 + i as f32, if i < 6 { 38 } else { 41 }, 1.0, 0.3 + 0.055 * i as f32)));
    s.clip("drums", "Breath", BREATH, 256.0, 0.0, &quiet);
    // honey: slow and wide, the bell of the ride on the quarters
    let kicks: Vec<N> = [0.0, 3.0, 10.0, 16.0, 22.0, 26.0, 32.0, 35.0, 42.0, 48.0, 54.0, 57.0, 58.0].iter().map(|x| (*x, 36, 1.0, if *x % 16.0 == 0.0 { 1.0 } else { 0.85 })).collect();
    let wide = [kicks, back(4), quarters(4, 51, 0.8), quarters(4, 46, 0.45), ghosts].concat();
    s.clip("drums", "Honey", HONEY, 256.0, 0.0, &full(&wide, &[7.0, 15.0]));
    // everything: the first half floats, the second one runs
    let running = [bars(4, &[(4.0, 38, 1.0, 0.95), (12.0, 38, 1.0, 1.0), (12.0, 40, 1.0, 0.7)]), quarters(4, 57, 0.6), (0..64).filter(|i| i % 4 != 1).map(|i| (i as f32, 36, 1.0, if i % 4 == 0 { 1.0 } else { 0.72 })).collect()].concat();
    let mut last = part(&full(&wide, &[7.0]), 0.0, 128.0);
    last.extend(moved(&part(&full(&running, &[7.0]), 0.0, 128.0), 128.0, 0));
    last.extend([(256.0, 49, 8.0, 1.0), (256.0, 57, 8.0, 1.0), (256.0, 36, 4.0, 1.0)]);
    s.clip("drums", "Everything", ALL, 272.0, 0.0, &last);
    s.clip("drums", "It comes", ALL - 32.0, 28.0, 0.0, &(0..28).map(|i| (i as f32, if i < 16 { 41 } else { 38 }, 1.0, 0.25 + 0.026 * i as f32)).collect::<Vec<_>>());

    // the machine: four on the floor and a snare that a gate cuts
    s.add("drums", "machine", "", json!({"kick_decay": 0.8, "kick_tune": 1, "snare_level": -1, "snare_tune": -3, "snare_decay": 1.5, "clap_level": -5, "hat_level": -9, "open_level": -8, "tom_level": -1, "tom_decay": 1.5}));
    s.add("drive", "machine_dirt", "Edge", json!({"mix": 0.35}));
    s.add("channel", "machine_ch", "", json!({"level": -5, "send1": -12}));
    s.chain("machine machine_dirt machine_ch");
    let four = hits(36, 1.0, &[0.0, 4.0, 8.0, 12.0]);
    let snare = [hits(38, 1.0, &[4.0, 12.0]), hits(39, 0.7, &[4.0, 12.0])].concat();
    let ticks: Vec<N> = (0..16).filter(|i| i % 4 != 2).map(|i| (i as f32, 42, 0.5, if i % 4 == 0 { 0.6 } else { 0.38 })).collect();
    let off = hits(46, 0.75, &[2.0, 6.0, 10.0, 14.0]);
    let toms: Vec<N> = [(8.0, 0.8), (9.0, 0.7), (10.0, 0.9), (12.0, 0.95), (13.0, 0.8), (14.0, 1.0), (15.0, 0.9)].iter().map(|&(x, v)| (x, 45, 0.5, v)).collect();
    s.clip("machine", "Lights go by", DRIVE + 64.0, 64.0, BAR, &ticks);
    s.clip("machine", "Night drive", DRIVE + 128.0, 112.0, BAR, &[four.clone(), snare.clone(), ticks.clone(), off.clone()].concat());
    s.clip("machine", "Toms", DRIVE + 240.0, 14.0, 0.0, &[hits(36, 1.0, &[0.0, 4.0]), toms.clone()].concat());
    let run = [four, snare, ticks, off].concat();
    for (at, name) in [(CHASE, "The chase"), (CHASE + 128.0, "Faster")] {
        s.clip("machine", name, at, 112.0, BAR, &run);
        s.clip("machine", "Toms", at + 112.0, 14.0, 0.0, &[part(&run, 0.0, 8.0), hits(36, 1.0, &[8.0]), toms.clone()].concat());
    }
    s.clip("machine", "Together", ALL + 128.0, 128.0, BAR, &run);
}

fn low(s: &mut Song) {
    // a bass with fingers for the band
    s.lone("bass", "bass", json!({}), [-2.0, 0.0, -60.0, -60.0]);
    s.add("amp", "bass_amp", "Bass with teeth", json!({"mix": 0.7}));
    s.add("comp", "bass_comp", "Bass, firm", json!({}));
    s.chain("bass bass_amp bass_comp bass_ch");
    let riff: Vec<N> = RIFF.iter().map(|&(x, p, l, m)| (x, p - 12, l, if m { 0.8 } else { 0.95 })).map(|(x, p, l, v)| (x, if p < 25 { p + 12 } else { p }, l, v)).collect();
    s.clip("bass", "It falls", WALL, 256.0, 64.0, &riff);
    let slow: Vec<N> = [(0.0, 37u8), (32.0, 33), (64.0, 40), (96.0, 35)].iter().flat_map(|&(x, r)| [(x, r, 13.0, 0.6), (x + 14.0, r, 1.8, 0.45), (x + 16.0, r, 10.0, 0.58), (x + 26.0, r + 7, 3.0, 0.5), (x + 29.0, r + 12, 2.6, 0.5)]).collect();
    s.clip("bass", "Breath", BREATH, 252.0, 128.0, &slow);
    let eights: Vec<(f32, i32, f32, f32)> = (0..16).map(|i| (i as f32 * 2.0, if i == 15 { 7 } else { 0 }, 1.9, if i % 4 == 0 { 0.98 } else { 0.8 })).collect();
    let flow: Vec<N> = OPEN_ROOTS.iter().enumerate().flat_map(|(i, r)| moved(&bass(&[*r], &eights), i as f32 * 32.0, 0)).collect();
    s.clip("bass", "Honey", HONEY, 256.0, 128.0, &flow);
    s.clip("bass", "Everything", ALL, 256.0, 128.0, &flow);
    s.clip("bass", "Last", AFTER, 32.0, 0.0, &[(0.0, 33, 30.0, 0.95)]);

    // the engine of the night: sixteenths that bite, and move out of the way of the kick
    s.add("bassline", "engine", "Fat saws", json!({"chorus": 0, "cutoff": 260, "reso": 0.32, "env": 3.8, "drive": 14, "decay": 0.13, "sustain": 0.1, "level": 0}));
    s.add("drive", "engine_dirt", "Folded bass", json!({"mix": 0.55}));
    s.add("modulation", "engine_wide", "Wide bass", json!({}));
    s.add("pump", "engine_pump", "Follows the kick", json!({"amount": 0.7, "time": "1/8"}));
    s.add("channel", "engine_ch", "", json!({"level": -4, "send1": -30, "hpf_on": "on", "hpf": 38, "lf": -3, "hmf": 5, "hmf_freq": 1800}));
    s.chain("engine engine_dirt engine_wide engine_pump engine_ch");
    s.wire("machine.kick>engine_pump.sidechain");
    let gallop: Vec<(f32, i32, f32, f32)> = (0..32).map(|i| (i as f32, if [7, 14, 23, 30].contains(&i) { 12 } else { 0 }, 0.7, [1.0, 0.62, 0.85, 0.7][i % 4])).collect();
    let motor = |roots: &[u8; 4]| -> Vec<N> { roots.iter().enumerate().flat_map(|(i, r)| moved(&bass(&[*r], &gallop), i as f32 * 32.0, 0)).collect() };
    s.clip("engine", "Night drive", DRIVE, 252.0, 128.0, &motor(&[37, 33, 40, 35]));
    s.clip("engine", "The chase", CHASE, 252.0, 128.0, &motor(&NIGHT_ROOTS));
    s.clip("engine", "Together", ALL + 128.0, 128.0, 128.0, &motor(&OPEN_ROOTS));
    s.moves("engine", "cutoff", &[(DRIVE, 70.0), (DRIVE + 128.0, 320.0), (DRIVE + 250.0, 1100.0), (CHASE, 300.0), (CHASE + 128.0, 420.0), (CHASE + 250.0, 1500.0), (ALL + 128.0, 520.0), (AFTER, 800.0)]);

    // what is felt and not heard
    s.add("synth", "sub", "", json!({"osc1": "sine", "osc2": "sine", "mix": 0, "width": 0, "cutoff": 300, "env": 0, "a_attack": 0.02, "a_sustain": 1, "a_release": 0.15, "mode": "mono", "glide": 0.04, "level": 0}));
    s.add("channel", "sub_ch", "", json!({"level": -6, "lfe": -12}));
    s.chain("sub sub_ch");
    let floor = |r: [u8; 4]| -> Vec<N> { r.iter().enumerate().map(|(i, r)| (i as f32 * 32.0, *r, 31.0, 0.85)).collect() };
    s.clip("sub", "Under water", 128.0, 124.0, 0.0, &moved(&floor([37, 33, 28, 35]), 0.0, 0));
    s.clip("sub", "It falls", WALL, 256.0, 64.0, &RIFF.iter().filter(|n| !n.3).map(|&(x, p, l, _)| (x, p, l, 0.9)).collect::<Vec<_>>());
    s.clip("sub", "Honey", HONEY, 256.0, 128.0, &floor([33, 28, 37, 35]));
    s.clip("sub", "Everything", ALL, 256.0, 128.0, &floor([33, 28, 37, 35]));
    s.clip("sub", "Afterglow", AFTER, 160.0, 0.0, &[(0.0, 33, 126.0, 0.8), (128.0, 37, 32.0, 0.6)]);
}

/// Where a guitar with its low string in C sharp plays a root.
fn over(root: u8) -> u8 {
    if root < 37 { root + 12 } else { root }
}

fn guitars(s: &mut Song) {
    // the wall: two that play the same and are never the same, each one with its amplifier
    for (id, pan, late, take, tone, amp, gain, cab) in [("left", -1.0, 0.0, 1, 1.0, "Tight riff, left", 0.35, "dark record"), ("right", 1.0, 0.06, 2, 0.92, "Tight riff, right", 0.35, "vintage 1")] {
        // what is soft is what the hand stops
        strung(s, id, "Riff", json!({"low": 37, "take": take, "tone": tone, "loose": 0.006, "tight": 0.6, "feedback": 0.55, "pinch": 0.995, "scratch": 0.28}), [2.2, pan, -20.0, -24.0]);
        s.add("amp", &format!("{id}_amp"), amp, json!({"gain": gain, "cab": cab}));
        s.wire(&format!("{id}.out>{id}_amp.in {id}_amp.out>{id}_ch.in"));
        s.set(&format!("{id}_ch"), json!({"hpf_on": "on", "hpf": 85, "hmf": -1.5, "hmf_freq": 2300, "hmf_q": 0.6}));

        let vel = if late > 0.0 { 0.88 } else { 0.92 };
        // the low string is a C sharp: what is under it is played on the next one, and the bass has the rest
        let fifth = |x: f32, r: u8, l: f32| [0, 7, 12].map(|p| (x + late, over(r) + p, l, vel));
        let riff: Vec<N> = RIFF.iter().filter(|n| !n.3).flat_map(|&(x, r, l, _)| fifth(x, r, l)).collect();
        let stops: Vec<N> = RIFF.iter().filter(|n| n.3).flat_map(|&(x, r, l, _)| [(x + late * 0.5, over(r), l, if x % 2.0 == 0.0 { 0.56 } else { 0.47 }), (x + late * 0.5, over(r) + 7, l, 0.44)]).collect();
        // the last time around, one of them squeals where the other one falls
        let four: Vec<N> = (0..4).flat_map(|turn| [&riff[..], &stops[..]].concat().into_iter().map(move |(x, p, l, v)| (x + turn as f32 * 64.0, p, l, v))).filter(|n| late > 0.0 || !(248.0..254.0).contains(&n.0)).collect();
        // between two falls the pick finds strings that nobody holds
        let dead: Vec<N> = [(26.0, 0u8), (27.0, 7), (30.0, 0), (31.0, 7), (61.0, 0), (90.0, 0), (91.0, 7), (95.0, 0), (125.0, 7), (154.0, 0), (158.0, 0), (159.0, 7), (187.0, 0), (218.0, 7), (222.0, 0), (223.0, 0)].iter().filter(|n| (n.0 as i32 + take) % 3 != 0).map(|n| (n.0 + late, 37 + n.1, 0.5, 0.2)).collect();
        // and what rings under them is let go in time
        let four: Vec<N> = four.into_iter().map(|(x, p, l, v)| { let next = dead.iter().map(|d| d.0).filter(|d| *d > x + 1.0).fold(f32::MAX, f32::min); (x, p, l.min(next - x - 0.15), v) }).collect();
        let four = by_hand(&[four, dead].concat(), take as u32, 0.07);
        let squeal: &[N] = if late > 0.0 { &[] } else { &[(120.0, 56, 5.0, 1.0), (248.0, 59, 6.5, 1.0)] };
        s.clip(id, "It falls", WALL, 256.0, 0.0, &[&four[..], squeal].concat());
        // the edge of the pick along the strings, before what is heavy
        for (from, name) in [(WALL, "Scrape"), (ALL, "Scrape again")] {
            s.clip(id, name, from - 10.0, 10.0, 0.0, &[(late, if late > 0.0 { 17 } else { 14 }, 9.0, 0.8)]);
        }
        // in the open part they ring, and one of them has a ninth inside
        let ring: Vec<N> = OPEN_ROOTS.iter().enumerate().flat_map(|(i, &r)| {
            [(0.0, 5.8), (6.0, 5.8), (12.0, 3.8), (16.0, 5.8), (22.0, 5.8), (28.0, 3.8)].into_iter().flat_map(move |(x, l)| {
                let r = over(r);
                let top = if pan < 0.0 { r + 12 } else { r + 14 };
                [r, r + 7, top].map(|p| (i as f32 * 32.0 + x + late, p, l, vel))
            })
        }).collect();
        let twice = [ring.clone(), moved(&ring, 128.0, 0)].concat();
        s.clip(id, "Honey", HONEY, 256.0, 0.0, &by_hand(&twice, take as u32 + 20, 0.07));
        s.clip(id, "Everything", ALL, 256.0, 0.0, &by_hand(&twice, take as u32 + 30, 0.07));
        s.clip(id, "Last", AFTER, 64.0, 0.0, &fifth(0.0, 33, 60.0));
        // alone they are the wall, and with the voice they make room
        s.moves(&format!("{id}_ch"), "level", &[(0.0, 4.6), (BREATH - 1.0, 4.6), (HONEY, 1.6), (CHASE - 1.0, 1.6), (CHASE, 4.0), (NOTHING, 4.0), (ALL, 1.8), (AFTER - 1.0, 1.8), (AFTER, 4.0)]);
        // and in the run the hand gallops
        let gallop: Vec<N> = NIGHT_ROOTS.iter().enumerate().flat_map(|(i, &r)| (0..32).filter(|x| x % 4 != 1).map(move |x| (i as f32 * 32.0 + x as f32 + late * 0.5, over(r), 0.8, if x % 4 == 0 { 0.58 } else { 0.44 }))).collect();
        s.clip(id, "Gallop", CHASE + 128.0, 124.0, 0.0, &by_hand(&part(&gallop, 0.0, 124.0), take as u32 + 40, 0.05));
        let held: Vec<N> = NIGHT_ROOTS.iter().enumerate().flat_map(|(i, &r)| fifth(i as f32 * 32.0, r, 30.0)).collect();
        s.clip(id, "Held", CHASE, 124.0, 0.0, &part(&held, 0.0, 124.0));
    }

    // the clean one, wet, that starts and ends it all
    strung(s, "clean", "Clean arpeggio", json!({"low": 37}), [3.6, -0.25, -24.0, -13.0]);
    s.add("amp", "clean_amp", "Big and clean", json!({"presence": 0.6}));
    s.add("modulation", "clean_chorus", "Eighties chorus", json!({"depth": 0.6}));
    s.add("delay", "clean_echo", "Clean, dotted", json!({"mix": 0.34, "feedback": 0.5, "tone": 5000}));
    s.chain("clean clean_amp clean_chorus clean_echo clean_ch");
    let drops = |order: [usize; 4]| -> Vec<N> { order.iter().map(|i| WATER[*i]).enumerate().flat_map(|(i, c)| [(0.0, 0, 0.62), (3.0, 1, 0.45), (6.0, 2, 0.52), (10.0, 3, 0.5), (14.0, 4, 0.58), (16.0, 1, 0.4), (19.0, 3, 0.48), (22.0, 2, 0.42), (26.0, 4, 0.55)].map(|(x, n, v)| (i as f32 * 32.0 + x, c[n], 32.0 - x, v))).collect() };
    let water = [drops([0, 1, 2, 3]), moved(&drops([0, 1, 2, 3]), 128.0, 0)].concat();
    s.clip("clean", "Under water", 0.0, 256.0, 0.0, &by_hand(&water, 50, 0.12));
    s.clip("clean", "Breath", BREATH, 256.0, 0.0, &by_hand(&water, 51, 0.12));
    s.clip("clean", "Afterglow", AFTER + 32.0, 128.0, 0.0, &by_hand(&drops([2, 0, 3, 0]), 52, 0.16));

    // a high one that cries far away, behind the voice
    strung(s, "cry", "Singing", json!({"vib": 38, "take": 3, "ties": "bends", "feedback": 0.45}), [-8.0, 0.35, -20.0, -9.0]);
    s.add("amp", "cry_amp", "Lead that sings", json!({}));
    s.add("delay", "cry_echo", "Tape echo", json!({"mix": 0.4}));
    s.chain("cry cry_amp cry_echo cry_ch");
    // some are reached by bending the one below
    let far = [(0.0, 78, 1.7, 0.8), (1.5, 80, 12.5, 0.8), (16.0, 76, 15.0, 0.75), (32.0, 81, 1.7, 0.85), (33.5, 83, 12.0, 0.85), (46.0, 80, 17.0, 0.75), (64.0, 78, 1.7, 0.8), (65.5, 80, 12.0, 0.8), (78.0, 85, 2.2, 0.9), (80.0, 87, 15.0, 0.9), (96.0, 85, 15.0, 0.85), (112.0, 83, 15.0, 0.8)];
    s.clip("cry", "Far away", HONEY + 128.0, 128.0, 0.0, &far);
    s.clip("cry", "Everything", ALL, 256.0, 128.0, &far);
    // it says goodbye alone: it bends, lets go, and the last one stays singing
    s.clip("cry", "Goodbye", AFTER + 4.0, 124.0, 0.0, &[(0.0, 73, 6.0, 0.7), (6.0, 76, 5.0, 0.75), (12.0, 78, 2.7, 0.9), (14.5, 80, 9.7, 0.95), (24.0, 78, 5.0, 0.7), (32.0, 76, 3.2, 0.6), (35.0, 75, 3.2, 0.5), (38.0, 73, 16.0, 0.7), (64.0, 71, 2.7, 0.8), (66.5, 73, 40.0, 0.9)]);
}

fn machines(s: &mut Song) {
    s.add("prism", "saws", "super saw", json!({"f1_type": "lp24", "f1_cutoff": 6000, "f1_reso": 0.12, "a_unison": "5", "b_unison": "2", "e1_release": 0.25}));
    s.add("pump", "saws_pump", "Follows the kick", json!({"amount": 0.7}));
    s.add("stereo", "saws_wide", "Wider", json!({}));
    s.add("channel", "saws_ch", "", json!({"level": -4.5, "send2": -15, "hmf": -3, "hmf_freq": 2600, "hpf_on": "on", "hpf": 170}));
    s.chain("saws saws_pump saws_wide saws_ch");
    s.wire("machine.kick>saws_pump.sidechain");
    let stab: Vec<N> = NIGHT.iter().enumerate().flat_map(|(i, c)| [(0.0, 2.6), (3.0, 2.6), (6.0, 1.6), (10.0, 3.6), (16.0, 2.6), (19.0, 2.6), (22.0, 1.6), (26.0, 1.6), (28.0, 3.6)].into_iter().flat_map(move |(x, l)| c.iter().map(move |p| (i as f32 * 32.0 + x, *p, l, if x % 16.0 == 0.0 { 0.95 } else { 0.8 })))).collect();
    s.clip("saws", "Lights", DRIVE + 128.0, 124.0, 0.0, &part(&chords(32.0, 0.7, &[OPEN[2], OPEN[0], OPEN[1], OPEN[3]]), 0.0, 124.0).iter().map(|&(x, p, l, v)| (x, p, l.min(124.0 - x), v)).collect::<Vec<_>>());
    s.clip("saws", "The chase", CHASE, 252.0, 128.0, &stab);
    s.clip("saws", "Honey", HONEY, 256.0, 128.0, &chords(32.0, 0.75, &OPEN));
    s.clip("saws", "Everything", ALL, 256.0, 128.0, &[chords(32.0, 0.8, &OPEN), moved(&chords(32.0, 0.6, &OPEN.map(|c| &c[2..])), 0.0, 12)].concat());
    s.moves("saws", "f1_cutoff", &[(DRIVE + 128.0, 300.0), (DRIVE + 250.0, 7000.0), (HONEY, 1600.0), (HONEY + 255.0, 5000.0), (CHASE, 6500.0), (CHASE + 250.0, 11000.0), (ALL, 5000.0), (AFTER - 1.0, 14000.0)]);

    // glass that turns around the head
    s.add("arp", "fingers", "Two octaves", json!({"gate": 0.55}));
    s.add("operators", "glass", "Glass choir", json!({}));
    s.add("synth", "pluck", "", json!({"cutoff": 900, "env": 3, "f_decay": 0.18, "f_sustain": 0, "a_decay": 0.3, "a_sustain": 0.1, "a_release": 0.2, "level": -4}));
    s.add("delay", "pluck_echo", "Wide sixteenths", json!({"time": "1/8d", "mix": 0.4}));
    s.add("channel", "pluck_ch", "", json!({"level": -1, "send2": -14, "hpf_on": "on", "hpf": 260}));
    s.wire("fingers.notes>pluck.notes");
    s.chain("pluck pluck_echo pluck_ch");
    for (at, len, c) in [(DRIVE + 32.0, 220.0, &WATER), (CHASE, 252.0, &NIGHT_WIDE), (ALL + 128.0, 128.0, &OPEN_WIDE)] {
        s.clip("pluck", "Glass", at, len, 128.0, &moved(&chords(32.0, 0.75, c), 0.0, 12));
    }
    s.moves("pluck", "cutoff", &[(DRIVE + 32.0, 250.0), (DRIVE + 250.0, 2500.0), (CHASE, 900.0), (CHASE + 250.0, 4000.0), (ALL + 128.0, 1800.0), (AFTER, 4500.0)]);
    s.moves("pluck_ch", "pan", &(0..56).map(|i| (DRIVE + i as f32 * 32.0, if i % 2 == 0 { -0.45 } else { 0.45 })).collect::<Vec<_>>());

    s.add("channel", "glass_ch", "", json!({"level": -10, "send2": -8, "send3": -12, "hpf_on": "on", "hpf": 200}));
    s.chain("glass glass_ch");
    let high = |c: &[&[u8]; 4]| -> Vec<N> { chords(32.0, 0.6, &c.map(|c| &c[c.len() - 3..])) };
    s.clip("glass", "Under water", 64.0, 192.0, 128.0, &high(&[WATER[2], WATER[3], WATER[0], WATER[1]]));
    s.clip("glass", "Nothing", NOTHING, 128.0, 128.0, &moved(&high(&OPEN), 0.0, 12));
    s.clip("glass", "Afterglow", AFTER, 192.0, 0.0, &[moved(&high(&OPEN), 0.0, 0), moved(&chords(56.0, 0.5, &[&[61, 63, 68, 75]]), 128.0, 0)].concat());

    // the blade
    s.add("prism", "blade", "sync scream", json!({"mode": "mono", "glide": 0.05, "e1_release": 0.2}));
    s.add("unison", "blade_wide", "Wide", json!({"mix": 0.45}));
    s.add("delay", "blade_echo", "Behind the voice", json!({"mix": 0.3, "time": "1/8d"}));
    s.add("channel", "blade_ch", "", json!({"level": 2, "send2": -14, "hpf_on": "on", "hpf": 280}));
    s.chain("blade blade_wide blade_echo blade_ch");
    s.clip("blade", "The chase", CHASE + 64.0, 64.0, 0.0, &part(&CHASED, 64.0, 128.0));
    s.clip("blade", "The chase", CHASE + 128.0, 124.0, 0.0, &part(&CHASED, 0.0, 124.0));
    s.clip("blade", "Everything", ALL + 128.0, 128.0, 0.0, &BONES);
    s.moves("blade_ch", "level", &[(CHASE, 2.0), (ALL, 2.0), (ALL + 1.0, -4.0)]);
}

const NIGHT_WIDE: [&[u8]; 4] = [&[49, 56, 61, 64], &[50, 57, 62, 66], &[49, 57, 61, 64], &[48, 56, 60, 63]];
const OPEN_WIDE: [&[u8]; 4] = [&[49, 57, 59, 64], &[52, 56, 59, 66], &[49, 56, 63, 64], &[47, 54, 61, 63]];

fn voices(s: &mut Song) {
    // one that whispers and then sings
    s.add("singer", "voice", "Alba, close", json!({"level": -3, "force": 0.6, "vel": 1, "scoop": 0.4, "human": 0.55}));
    s.turns("voice", "whisper", &[(0.0, 0.35), (BREATH, 0.28), (HONEY - 2.0, 0.12), (NOTHING, 0.42), (ALL - 2.0, 0.05), (AFTER, 0.45)]);
    s.turns("voice", "rough", &[(0.0, 0.0), (HONEY - 2.0, 0.08), (HONEY + 126.0, 0.14), (NOTHING, 0.0), (ALL - 2.0, 0.2), (ALL + 126.0, 0.3), (AFTER, 0.0)]);
    s.turns("voice", "vibrato", &[(0.0, 0.2), (HONEY - 2.0, 0.4), (NOTHING, 0.2), (ALL - 2.0, 0.5), (AFTER, 0.15)]);
    s.add("saturator", "voice_warm", "Warm voice", json!({}));
    s.add("comp", "voice_comp", "Voice, even", json!({}));
    s.add("unison", "voice_double", "Double", json!({"mix": 0.1}));
    s.add("channel", "voice_ch", "", json!({"level": 0, "send1": -30, "send2": -18, "send4": -24, "hpf_on": "on", "hpf": 170, "hmf": 2}));
    s.chain("voice voice_warm voice_comp voice_double voice_ch");
    const HONEYS: [&str; 2] = [
        "Ven, que la noche~es de terciopelo, ven, que me quema la miel. Todo se queda~en silencio cuando me rozas la piel -.",
        "Ven, que la noche no tiene dueño, ven, que me~arrastra la sed. Todo lo dulce da miedo cuando se~escapa~otra vez -.",
    ];
    let leans = [&LEANS[..], &WHISPER[7..]].concat();
    s.clip("voice", "Almost says it", 128.0, 128.0, 0.0, &WHISPER);
    s.says("voice", "Hay~un motor en mi pecho que no me deja dormir. Llueve despacio~en el techo, y nada más que decir.");
    s.clip("voice", "Breath", BREATH, 128.0, 0.0, &leans);
    s.says("voice", "Baja la voz, que te~oigo, la luz no sabe mentir. Queda~un incendio~en tus ojos, y no me dejan salir.");
    s.clip("voice", "Breath", BREATH + 128.0, 124.0, 0.0, &leans);
    s.says("voice", "Sola la carretera, y~un corazón sin frenar. Quítame~el miedo, si queda, que ya no quiero parar.");
    for (at, name) in [(HONEY, "Honey"), (ALL, "Everything")] {
        for (k, words) in HONEYS.into_iter().enumerate() {
            // the last time it is not kept inside
            s.clip("voice", name, at + k as f32 * 128.0, 128.0, 0.0, &if at < ALL { softer(&TUNE, 0.94) } else { TUNE.to_vec() });
            s.says("voice", words);
        }
    }
    s.clip("voice", "Alone", NOTHING + 64.0, 68.0, 0.0, &softer(&TUNE[..17], 0.6));
    s.says("voice", "Ven, que la noche~es de terciopelo, ven, que me quema la miel.");
    s.clip("voice", "Afterglow", AFTER + 64.0, 96.0, 0.0, &softer(&WHISPER[..14], 0.9));
    s.says("voice", "Hay~un motor en mi pecho que no me deja dormir.");
    s.moves("voice_ch", "level", &[(0.0, -4.0), (BREATH, -3.0), (HONEY - 1.0, -3.0), (HONEY, 0.5), (NOTHING, -4.0), (ALL - 1.0, -3.0), (ALL, 2.5), (AFTER, -5.0)]);

    s.add("choir", "choir", "Women ah", json!({"width": 1}));
    s.add("channel", "choir_ch", "", json!({"level": -12, "send2": -9, "hpf_on": "on", "hpf": 180, "hmf": -3, "hmf_freq": 2300, "hmf_q": 0.6}));
    s.chain("choir choir_ch");
    s.clip("choir", "Honey", HONEY + 128.0, 128.0, 0.0, &chords(32.0, 0.7, &OPEN));
    s.clip("choir", "It comes", ALL - 64.0, 60.0, 0.0, &[(0.0, 59, 59.0, 0.5), (0.0, 66, 59.0, 0.5), (32.0, 71, 27.0, 0.6), (32.0, 75, 27.0, 0.6)]);
    s.clip("choir", "Everything", ALL, 256.0, 128.0, &moved(&chords(32.0, 0.8, &OPEN), 0.0, 12));
    s.lone("strings", "strings", json!({"spread": 0.6}), [-7.0, 0.0, -24.0, -12.0]);
    s.wire("strings.out>strings_ch.in");
    let bow = [chords(32.0, 0.8, &OPEN), OPEN_ROOTS.iter().enumerate().map(|(i, r)| (i as f32 * 32.0, r + 12, 31.7, 0.8)).collect()].concat();
    s.clip("strings", "Honey", HONEY, 256.0, 128.0, &bow);
    s.clip("strings", "It comes", ALL - 64.0, 60.0, 0.0, &[(0.0, 47, 59.0, 0.4), (0.0, 54, 59.0, 0.4), (16.0, 59, 43.0, 0.5), (32.0, 63, 27.0, 0.6), (48.0, 66, 11.0, 0.75)]);
    s.clip("strings", "Everything", ALL, 256.0, 128.0, &bow);

    s.lone("piano", "grand", json!({"release": 0.6}), [3.0, 0.0, -24.0, -11.0]);
    s.wire("piano.out>piano_ch.in");
    let alone = [(0.0, 45, 30.0, 0.5), (0.0, 68, 12.0, 0.45), (4.0, 64, 20.0, 0.32), (12.0, 73, 18.0, 0.5), (32.0, 40, 30.0, 0.45), (36.0, 66, 20.0, 0.35), (44.0, 71, 18.0, 0.48),
        (64.0, 49, 30.0, 0.5), (64.0, 56, 28.0, 0.35), (72.0, 75, 14.0, 0.5), (96.0, 47, 30.0, 0.5), (96.0, 54, 28.0, 0.4), (104.0, 73, 14.0, 0.5), (112.0, 71, 14.0, 0.5)];
    s.clip("piano", "Nothing", NOTHING, 128.0, 0.0, &alone);
    s.clip("piano", "The last light", AFTER + 96.0, 120.0, 0.0, &[(0.0, 47, 30.0, 0.4), (8.0, 73, 20.0, 0.35), (16.0, 71, 14.0, 0.33), (32.0, 37, 80.0, 0.45), (32.0, 56, 80.0, 0.35), (40.0, 75, 70.0, 0.38), (52.0, 80, 60.0, 0.3)]);
    s.loose("drums bass clean piano cry", 0.05);
}

/// What falls, what goes up and what breathes in before.
fn falls(s: &mut Song) {
    s.add("prism", "riser", "", json!({"a_engine": "noise", "a_shape": 0.3, "a_level": 1, "level": 4, "f1_type": "bp", "f1_reso": 0.4, "f1_cutoff": 400, "e1_attack": 1.5, "e1_release": 0.1}));
    s.add("modulation", "riser_jet", "Jet", json!({}));
    s.add("channel", "riser_ch", "", json!({"level": -4, "send2": -14, "hpf_on": "on", "hpf": 200}));
    s.chain("riser riser_jet riser_ch");
    for (at, len) in [(WALL, 48.0), (HONEY, 32.0), (CHASE, 32.0), (ALL, 60.0)] {
        s.clip("riser", "Up", at - len, len, 0.0, &[(0.0, 60, len - 4.0, 0.85)]);
    }
    s.moves("riser", "f1_cutoff", &[(WALL - 48.0, 300.0), (WALL - 4.0, 7000.0), (HONEY - 32.0, 400.0), (HONEY - 4.0, 6000.0), (CHASE - 32.0, 400.0), (CHASE - 4.0, 6000.0), (ALL - 60.0, 250.0), (ALL - 4.0, 9000.0)]);
    s.add("pads", "boom", "Boom", json!({"p1_decay": 3.5, "p1_pitch": -6}));
    s.add("channel", "boom_ch", "", json!({"level": -2, "send2": -12, "lfe": -8}));
    s.chain("boom boom_ch");
    for at in [128.0, DRIVE, WALL, HONEY, CHASE, NOTHING, ALL, ALL + 128.0, AFTER] {
        s.clip("boom", "It falls", at, 32.0, 0.0, &hits(36, if at < WALL || at == NOTHING { 0.6 } else { 1.0 }, &[0.0]));
    }
    s.add("audio", "breath", "", json!({}));
    s.add("channel", "breath_ch", "", json!({"level": -9, "send2": -14, "hpf_on": "on", "hpf": 150}));
    s.chain("breath breath_ch");
    for at in [DRIVE, WALL, HONEY, CHASE, NOTHING, ALL, AFTER] {
        s.sound("breath", "It breathes in", at - 32.0, 32.0, "breath", if at == DRIVE || at == NOTHING { -8.0 } else { 0.0 });
    }
}

fn desk(s: &mut Song) {
    s.add("space", "room", "Drum room", json!({"mix": 1}));
    s.add("reverb", "hall", "Cathedral", json!({"mix": 1, "decay": 5.5, "low_cut": 220, "duck": 5, "width": 1.3}));
    s.add("reverb", "shimmer", "Shimmer", json!({"mix": 1, "low_cut": 320, "width": 1.4}));
    s.add("delay", "echo", "Behind the voice", json!({"time": "1/4d", "mode": "ping-pong", "feedback": 0.45, "mix": 1}));
    s.wire("out.send1>room.in room.out>out.return1 out.send2>hall.in hall.out>out.return2 out.send3>shimmer.in shimmer.out>out.return3 out.send4>echo.in echo.out>out.return4");
    let groups: [(&str, &str, Value, &str); 3] = [
        ("band", "Band", json!({"level": 0}), "drums bass left right cry"),
        ("night", "Machines", json!({"level": 0}), "machine engine saws pluck blade"),
        ("air", "Air", json!({"level": 0}), "clean glass voice choir strings piano"),
    ];
    for (group, name, params, ids) in groups {
        s.add("channel", group, "", params);
        s.ops.push(json!({"op": "track", "id": group, "name": name}));
        for id in ids.split_whitespace() {
            s.ops.push(json!({"op": "route", "id": format!("{id}_ch"), "to": group}));
        }
    }
    // they leave room for the voice when all of it opens
    for group in ["band", "night", "air"] {
        s.moves(group, "level", &[(0.0, 0.0), (HONEY - 1.0, 0.0), (HONEY, -1.2), (CHASE - 1.0, -1.2), (CHASE, 0.0), (ALL - 1.0, 0.0), (ALL, -2.0), (AFTER, 0.0)]);
    }
    s.add("equalizer", "master_eq", "Master, air and floor", json!({}));
    s.add("tape", "master_tape", "Studio, 30 ips", json!({}));
    s.add("finisher", "loud", "Open", json!({"warm": -0.5, "air": 2, "even": 0.3, "gain": 2, "dense": 0.3}));
    s.wire("out.insert_send>master_eq.in master_eq.out>master_tape.in master_tape.out>loud.in loud.out>out.insert_return");
    s.set("out", json!({"comp_on": "on", "comp_threshold": -10, "comp_ratio": "2:1", "comp_attack": "30 ms", "comp_release": "0.3 s"}));
    s.moves("out", "volume", &[(0.0, -4.0), (DRIVE, -3.0), (WALL - 1.0, -2.0), (WALL, 0.0), (BREATH - 1.0, 0.0), (BREATH, -3.0), (HONEY - 1.0, -3.0), (HONEY, 0.0), (NOTHING - 4.0, 0.0), (NOTHING, -4.0), (ALL - 4.0, -2.0), (ALL, 0.0), (AFTER, 0.0), (AFTER + 64.0, -3.0), (END - 40.0, -4.0), (END - 1.0, -40.0)]);
    s.color(1, "drums machine boom");
    s.color(3, "bass engine sub");
    s.color(6, "left right clean cry");
    s.color(9, "saws pluck glass blade");
    s.color(12, "voice choir strings piano");
    s.color(14, "riser breath");
}

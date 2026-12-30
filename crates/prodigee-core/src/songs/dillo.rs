//! 124 bpm, a shuffle in E flat: guitars a semitone down, a bass that walks, an organ, a
//! harmonica in a small amplifier, and an armadillo that crosses the road when they stop.
//!
//! All is written in triplets, twelve to a bar, and as if it was in E: the hands think of
//! open strings, and the tuning does the rest.

use super::{N, Song, by_hand, moved, times};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;
const TURN: f32 = 12.0 * BAR;
const HEAD: f32 = 4.0 * BAR;
const HEAD2: f32 = HEAD + TURN;
const TALK: f32 = HEAD2 + TURN;
const HOTTER: f32 = TALK + TURN;
const TRUCK: f32 = HOTTER + TURN;
const SHADE: f32 = TRUCK + TURN;
const RUN: f32 = SHADE + TURN;
const OUT: f32 = RUN + TURN;
const TAG: f32 = OUT + TURN;
const LAST: f32 = TAG + 4.0 * BAR;

/// The chords of the twelve bars, as their distance from E.
const TWELVE: [u8; 12] = [0, 5, 0, 0, 5, 5, 0, 0, 7, 5, 0, 7];

/// Bars of twelve triplets, one after another, in the steps of the song.
fn bars(all: &[&[N]]) -> Vec<N> {
    all.iter().enumerate().flat_map(|(i, b)| b.iter().map(move |&(t, p, l, v)| ((i as f32 * 12.0 + t) * 4.0 / 3.0, p, l * 4.0 / 3.0, v))).collect()
}

/// As it sounds with everything a semitone down.
fn flat(notes: &[N]) -> Vec<N> {
    moved(notes, 0.0, -1)
}

/// Two strings at once.
fn both(t: f32, low: u8, high: u8, l: f32, v: f32) -> [N; 2] {
    [(t, low, l, v), (t, high, l, v * 0.97)]
}

/// It waddles: up by the thirds, always through the wrong one, and down again.
const WADDLE: &[N] = &[(0.0, 52, 1.7, 0.95), (2.0, 55, 1.3, 0.85), (3.0, 56, 1.7, 0.9), (5.0, 59, 0.8, 0.82), (6.0, 61, 1.7, 0.95), (8.0, 59, 0.8, 0.8), (9.0, 56, 1.7, 0.88), (11.0, 55, 0.8, 0.82)];
const WADDLE_A: &[N] = &[(0.0, 57, 1.7, 0.95), (2.0, 60, 1.3, 0.85), (3.0, 61, 1.7, 0.9), (5.0, 64, 0.8, 0.85), (6.0, 67, 3.6, 1.0), (10.0, 66, 0.8, 0.82), (11.0, 65, 0.8, 0.82)];

/// The tune, for whoever plays it.
fn tune() -> Vec<N> {
    // it looks to a side and to the other
    let looks = |up: u8| [both(3.0, 68 + up, 74 + up, 0.8, 0.95), both(5.0, 68 + up, 74 + up, 0.8, 0.85), both(8.0, 67 + up, 73 + up, 0.8, 0.9), both(9.0, 68 + up, 74 + up, 2.2, 1.0)].concat();
    let looks_a = [both(3.0, 67, 73, 0.8, 0.95), both(5.0, 67, 73, 0.8, 0.85), both(8.0, 66, 72, 0.8, 0.9), both(9.0, 67, 73, 2.2, 1.0)].concat();
    let end: Vec<N> = [vec![(0.0, 59, 1.7, 0.9), (2.0, 60, 0.8, 0.85)], [57, 63, 66].map(|p| (5.0, p + 5, 2.4, 0.97)).iter().map(|n| (n.0, n.1 - 5, n.2, n.3)).collect(), vec![(9.0, 47, 0.8, 0.9), (10.0, 50, 0.8, 0.85), (11.0, 51, 0.8, 0.9)]].concat();
    bars(&[
        WADDLE,
        WADDLE_A,
        &[(0.0, 64, 1.7, 0.95), (2.0, 62, 0.8, 0.82), (3.0, 59, 1.7, 0.9), (5.0, 58, 0.8, 0.82), (6.0, 57, 1.7, 0.9), (8.0, 55, 1.3, 0.85), (9.0, 56, 1.0, 0.85), (11.0, 52, 0.8, 0.85)],
        &looks(0),
        WADDLE_A,
        &looks_a,
        WADDLE,
        &looks(0),
        &[(0.0, 63, 1.7, 0.95), (2.0, 66, 0.8, 0.85), (3.0, 69, 1.7, 0.92), (5.0, 71, 3.6, 1.0), (9.0, 69, 1.7, 0.88), (11.0, 66, 0.8, 0.82)],
        &[(0.0, 64, 1.7, 0.95), (2.0, 67, 0.8, 0.85), (3.0, 69, 1.7, 0.92), (5.0, 72, 1.3, 0.9), (6.0, 73, 2.6, 1.0), (9.0, 69, 1.7, 0.88), (11.0, 67, 0.8, 0.82)],
        &[(0.0, 71, 1.7, 0.95), (2.0, 64, 0.8, 0.82), (3.0, 70, 1.7, 0.92), (5.0, 64, 0.8, 0.82), (6.0, 69, 1.7, 0.92), (8.0, 64, 0.8, 0.82), (9.0, 68, 1.7, 0.92), (11.0, 64, 0.8, 0.82)],
        &end,
    ])
}

/// First it says little, and waits to be answered.
fn talk() -> Vec<N> {
    bars(&[
        &[(3.0, 69, 1.3, 0.95), (4.0, 71, 3.5, 1.0), (8.0, 74, 0.8, 0.8), (9.0, 71, 1.7, 0.9), (11.0, 69, 0.8, 0.8)],
        &[(0.0, 67, 1.3, 0.9), (1.0, 68, 1.7, 0.85), (3.0, 64, 4.5, 0.95), (9.0, 62, 0.8, 0.8), (11.0, 64, 0.8, 0.85)],
        &[(3.0, 69, 1.3, 0.95), (4.0, 71, 0.8, 1.0), (5.0, 69, 0.8, 0.8), (6.0, 67, 1.7, 0.9), (8.0, 64, 3.0, 0.95)],
        &[(6.0, 64, 0.8, 0.8), (7.0, 67, 0.8, 0.82), (8.0, 68, 0.8, 0.85), (9.0, 71, 0.8, 0.9), (10.0, 73, 0.8, 0.92), (11.0, 74, 0.8, 0.95)],
        &[(0.0, 76, 5.6, 1.0), (6.0, 74, 1.7, 0.85), (8.0, 73, 2.6, 0.95), (11.0, 71, 0.8, 0.8)],
        &[(0.0, 69, 1.7, 0.9), (2.0, 72, 1.3, 0.9), (3.0, 73, 2.6, 0.95), (6.0, 69, 0.8, 0.8), (8.0, 67, 0.8, 0.85), (9.0, 64, 2.4, 0.9)],
        &[(2.0, 67, 1.3, 0.9), (3.0, 68, 1.7, 0.9), (5.0, 71, 0.8, 0.9), (6.0, 74, 1.3, 1.0), (7.0, 76, 4.3, 1.0)],
        &[(2.0, 79, 0.8, 0.95), (3.0, 76, 0.8, 0.85), (5.0, 74, 0.8, 0.9), (6.0, 71, 1.7, 0.86), (8.0, 69, 0.8, 0.8), (9.0, 67, 0.8, 0.8), (11.0, 64, 0.8, 0.85)],
        &[(0.0, 66, 1.7, 0.95), (2.0, 69, 0.8, 0.85), (3.0, 71, 1.7, 0.95), (5.0, 75, 0.8, 0.95), (6.0, 78, 4.4, 1.0), (11.0, 75, 0.8, 0.85)],
        &[(0.0, 76, 1.7, 0.95), (2.0, 73, 0.8, 0.85), (3.0, 69, 1.7, 0.9), (5.0, 67, 0.8, 0.84), (6.0, 64, 3.0, 0.9), (11.0, 71, 0.8, 0.85)],
        &[(0.0, 76, 0.8, 1.0), (1.0, 71, 0.8, 0.8), (2.0, 74, 0.8, 0.85), (3.0, 71, 0.8, 0.8), (4.0, 73, 0.8, 0.87), (5.0, 71, 0.8, 0.8), (6.0, 72, 0.8, 0.88), (7.0, 67, 0.8, 0.8), (8.0, 71, 0.8, 0.86), (9.0, 68, 1.7, 0.95), (11.0, 64, 0.8, 0.85)],
        &[(0.0, 59, 1.7, 0.9), (2.0, 62, 1.3, 0.88), (3.0, 63, 1.7, 0.95), (5.0, 66, 0.8, 0.9), (6.0, 69, 1.7, 0.95), (8.0, 71, 0.8, 0.9), (9.0, 74, 0.8, 0.95), (10.0, 76, 0.8, 0.95), (11.0, 78, 0.8, 1.0)],
    ])
}

/// And then it does not let anybody speak. The first two bars turn four notes over a beat
/// of three.
fn hotter() -> Vec<N> {
    let wheel: Vec<N> = (0..24).map(|k| (k as f32, [79u8, 76, 74, 76][k % 4], 0.8, [1.0, 0.8, 0.86, 0.82][k % 4])).collect();
    let stabs = [both(0.0, 74, 79, 0.8, 1.0), both(2.0, 74, 79, 0.8, 0.88), both(5.0, 71, 76, 0.8, 0.95), both(6.0, 71, 76, 0.8, 0.85), both(8.0, 69, 74, 0.8, 0.92), both(9.0, 68, 71, 2.2, 0.98)].concat();
    let slide = [both(0.0, 73, 76, 1.7, 1.0), both(2.0, 73, 76, 0.8, 0.85), both(3.0, 71, 74, 1.7, 0.93), both(5.0, 69, 73, 0.8, 0.9), both(8.0, 71, 74, 0.8, 0.9), both(9.0, 73, 76, 2.2, 1.0)].concat();
    let climb: Vec<N> = [57u8, 60, 61, 64, 66, 67, 69, 72, 73, 76, 78, 79].iter().enumerate().map(|(k, p)| (k as f32, *p, 0.8, 0.8 + 0.018 * k as f32)).collect();
    let nine = |t: f32, up: i32, l: f32, v: f32| [56, 62, 66, 71].map(|p| (t, (p + up) as u8, l, v));
    let dominant = [nine(0.0, 7, 0.8, 1.0), nine(2.0, 7, 0.8, 0.85), nine(5.0, 6, 0.8, 0.92), nine(6.0, 7, 2.6, 1.0), nine(11.0, 6, 0.8, 0.85)].concat();
    let four = [nine(0.0, 5, 0.8, 1.0), nine(2.0, 5, 0.8, 0.85), nine(5.0, 4, 0.8, 0.92), nine(6.0, 5, 2.6, 1.0)].concat();
    let first: Vec<N> = wheel.iter().copied().filter(|n| n.0 < 12.0).collect();
    let second: Vec<N> = wheel.iter().filter(|n| n.0 >= 12.0).map(|n| (n.0 - 12.0, n.1, n.2, n.3)).collect();
    bars(&[
        &first,
        &second,
        &[(0.0, 79, 1.3, 1.0), (1.0, 81, 4.4, 1.0), (6.0, 79, 0.8, 0.9), (7.0, 76, 0.8, 0.85), (8.0, 74, 0.8, 0.85), (9.0, 76, 2.5, 0.95)],
        &stabs,
        &slide,
        &climb,
        &[(0.0, 81, 1.3, 1.0), (1.0, 83, 6.0, 1.0), (8.0, 81, 0.8, 0.9), (9.0, 79, 0.8, 0.9), (10.0, 76, 0.8, 0.85), (11.0, 74, 0.8, 0.86)],
        &[(0.0, 76, 0.8, 0.95), (1.0, 74, 0.8, 0.82), (2.0, 71, 0.8, 0.85), (3.0, 69, 0.8, 0.9), (4.0, 71, 0.8, 0.8), (5.0, 69, 0.8, 0.84), (6.0, 67, 0.8, 0.9), (7.0, 64, 0.8, 0.8), (8.0, 62, 0.8, 0.85), (9.0, 64, 2.4, 1.0)],
        &dominant,
        &four,
        &[(0.0, 76, 1.7, 1.0), (2.0, 74, 0.8, 0.85), (3.0, 73, 1.7, 0.95), (5.0, 71, 0.8, 0.85), (6.0, 72, 1.7, 0.95), (8.0, 69, 0.8, 0.85), (9.0, 68, 1.7, 0.95), (11.0, 64, 0.8, 0.85)],
        &[(0.0, 59, 0.8, 0.95), (2.0, 63, 0.8, 0.9), (3.0, 66, 0.8, 0.92), (5.0, 69, 2.6, 1.0)],
    ])
}

/// It runs: something comes behind.
fn runs() -> Vec<N> {
    let shake = |up: i32| -> Vec<N> { [0.0, 1.0, 2.0, 3.0, 5.0, 6.0, 7.0, 8.0, 9.0, 11.0].iter().flat_map(|&t| [62, 66, 71].map(|p| (t, (p + up) as u8, 0.75, if t % 3.0 == 0.0 { 0.98 } else { 0.82 }))).collect() };
    let cell = |all: [u8; 3], n: usize| -> Vec<N> { (0..n * 3).map(|k| (k as f32, all[k % 3], 0.8, if k % 3 == 0 { 1.0 } else { 0.83 })).collect() };
    let hits = [both(0.0, 75, 78, 0.8, 1.0), both(5.0, 75, 78, 0.8, 0.95), both(8.0, 74, 77, 0.8, 0.95), both(9.0, 75, 78, 2.0, 1.0)].concat();
    let hits_a = [both(0.0, 73, 76, 0.8, 1.0), both(5.0, 73, 76, 0.8, 0.95), both(8.0, 72, 75, 0.8, 0.95), both(9.0, 73, 76, 2.0, 1.0)].concat();
    bars(&[
        &[(0.0, 81, 1.3, 1.0), (1.0, 83, 4.4, 1.0), (6.0, 81, 1.3, 0.97), (7.0, 83, 4.6, 1.0)],
        &[(0.0, 81, 1.3, 1.0), (1.0, 83, 1.7, 0.97), (3.0, 79, 0.8, 0.9), (4.0, 76, 0.8, 0.84), (5.0, 79, 0.8, 0.86), (6.0, 76, 0.8, 0.9), (7.0, 73, 0.8, 0.84), (8.0, 76, 0.8, 0.86), (9.0, 73, 1.7, 0.94), (11.0, 72, 0.8, 0.85)],
        &shake(5),
        &[shake(5).into_iter().filter(|n| n.0 < 6.0).collect::<Vec<_>>(), vec![(6.0, 76, 0.8, 1.0), (7.0, 74, 0.8, 0.85), (8.0, 71, 0.8, 0.86), (9.0, 74, 0.8, 0.92), (10.0, 71, 0.8, 0.84), (11.0, 69, 0.8, 0.86)]].concat(),
        &cell([73, 76, 81], 4),
        &cell([72, 76, 81], 4),
        &cell([71, 76, 80], 4),
        &[(0.0, 83, 4.6, 1.0), (5.0, 81, 0.8, 0.88), (6.0, 79, 0.8, 0.9), (7.0, 76, 0.8, 0.84), (8.0, 74, 0.8, 0.86), (9.0, 71, 0.8, 0.9), (10.0, 69, 0.8, 0.84), (11.0, 67, 0.8, 0.86)],
        &hits,
        &hits_a,
        &[(0.0, 64, 0.8, 0.95), (1.0, 67, 0.8, 0.82), (2.0, 68, 0.8, 0.86), (3.0, 71, 0.8, 0.92), (4.0, 73, 0.8, 0.84), (5.0, 74, 0.8, 0.88), (6.0, 76, 0.8, 0.95), (7.0, 79, 0.8, 0.88), (8.0, 80, 0.8, 0.9), (9.0, 83, 2.6, 1.0)],
        &[(0.0, 78, 0.8, 1.0), (2.0, 75, 0.8, 0.9), (3.0, 71, 0.8, 0.92), (5.0, 69, 2.6, 1.0), (9.0, 47, 0.8, 0.9), (10.0, 50, 0.8, 0.88), (11.0, 51, 0.8, 0.92)],
    ])
}

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.parts(124.0, &[(0.0, "Look both ways"), (HEAD, "The armadillo"), (HEAD2, "With company"), (TALK, "It says little"), (HOTTER, "It does not stop"), (TRUCK, "A truck, far away"), (SHADE, "In the shade"), (RUN, "It runs"), (OUT, "The other side"), (TAG, "It looks back")]);
    s.ops.push(json!({"op": "tempos", "points": [{"step": 0.0, "value": 124.0}, {"step": TAG + 2.0 * BAR, "value": 124.0}, {"step": TAG + 3.0 * BAR, "value": 104.0}, {"step": LAST, "value": 100.0}]}));
    rhythm(&mut s);
    guitars(&mut s);
    others(&mut s);
    s.places(&[
        ("skies", "room", "At three meters", json!({"mix": 1})),
        ("skies", "plate", "Sheet of steel", json!({"mix": 1, "low_cut": 280})),
    ]);
    s.finish(json!({"glue": 0.3, "even": 0.2, "color": 0.3, "mono": 100, "dense": 0.25, "gain": 2}));
    s.color(10, "lead");
    s.color(3, "bass");
    s.color(1, "drums steps");
    s.color(5, "chops");
    s.color(7, "organ harp");
    s.color(13, "truck");
    s.done()
}

fn rhythm(s: &mut Song) {
    // a kit without cloths, tuned high, in a hall with a wooden floor
    s.add("neighbours", "drums", "Next door", json!({"vel": 0.9, "human": 0.35, "wires": 0.3, "snare_tune": 2, "kick_tune": 1.5, "toms_tune": 1, "over": -3, "room": -8, "r_far": 7, "r_size": 0.5, "r_crush": 0.4, "b_glue": 0.35, "b_dirt": 0.15, "b_beside": 0.15}));
    s.add("drum_bus", "drums_bus", "Clean and near", json!({"punch": 0, "squash": 0.4, "level": 0}));
    s.add("density", "drums_full", "Drums, full", json!({"amount": 0.45}));
    s.add("channel", "drums_ch", "", json!({"level": 1, "send1": -20, "send2": -34}));
    s.chain("drums drums_bus drums_full drums_ch");
    let beat = |cymbal: u8, ghosts: f32, kick: f32| -> Vec<N> {
        let mut b: Vec<N> = (0..4).flat_map(|q| {
            let t = q as f32 * 3.0;
            let back = q % 2 == 1;
            vec![(t, cymbal, 1.0, if back { 0.9 } else { 0.78 }), (t + 2.0, cymbal, 0.8, 0.5), (t, 36, 1.0, if back { 0.38 } else { kick }), (t, 38, 1.0, if back { 0.97 } else { ghosts }), (t + 2.0, 38, 1.0, ghosts * 1.15)]
        }).collect();
        b.push((8.0, 36, 1.0, kick * 0.75));
        b.retain(|n| n.3 > 0.02);
        b
    };
    let fill: &[N] = &[(0.0, 36, 1.0, 0.9), (0.0, 38, 1.0, 0.8), (1.0, 38, 1.0, 0.5), (2.0, 38, 1.0, 0.75), (3.0, 38, 1.0, 0.95), (3.0, 36, 1.0, 0.6), (5.0, 36, 1.0, 0.9), (5.0, 38, 1.0, 1.0), (5.0, 49, 3.0, 0.8), (6.0, 48, 1.0, 0.7), (7.0, 48, 1.0, 0.75), (8.0, 45, 1.0, 0.8), (9.0, 45, 1.0, 0.85), (10.0, 41, 1.0, 0.9), (11.0, 41, 1.0, 0.95), (9.0, 36, 1.0, 0.8)];
    let small: &[N] = &[(0.0, 42, 1.0, 0.8), (0.0, 36, 1.0, 0.85), (2.0, 42, 1.0, 0.5), (3.0, 38, 1.0, 0.95), (3.0, 42, 1.0, 0.8), (5.0, 38, 1.0, 0.5), (6.0, 36, 1.0, 0.85), (6.0, 42, 1.0, 0.8), (8.0, 38, 1.0, 0.6), (9.0, 38, 1.0, 0.98), (10.0, 38, 1.0, 0.6), (11.0, 38, 1.0, 0.8), (11.0, 46, 1.0, 0.7)];
    let turn = |b: &[N], crash: bool| -> Vec<N> {
        let mut all: Vec<&[N]> = vec![b; 12];
        all[7] = small;
        all[11] = fill;
        let mut n = bars(&all);
        if crash {
            n.push((0.0, 49, 4.0, 0.9));
        }
        by_hand(&n, 5, 0.03)
    };
    let hats = beat(42, 0.24, 0.85);
    let ride = beat(51, 0.28, 0.9);
    let bell = beat(53, 0.32, 0.95);
    s.clip("drums", "Come in", 3.0 * BAR, BAR, 0.0, &bars(&[&[(5.0, 38, 1.0, 0.6), (6.0, 38, 1.0, 0.75), (8.0, 38, 1.0, 0.8), (9.0, 38, 1.0, 0.9), (9.0, 36, 1.0, 0.8), (10.0, 38, 1.0, 0.8), (11.0, 38, 1.0, 1.0)]]));
    s.clip("drums", "The armadillo", HEAD, TURN, 0.0, &turn(&hats, true));
    s.clip("drums", "With company", HEAD2, TURN, 0.0, &turn(&hats, true));
    s.clip("drums", "It says little", TALK, TURN, 0.0, &turn(&ride, true));
    s.clip("drums", "It does not stop", HOTTER, TURN, 0.0, &turn(&ride, true));
    // it stops, so that something can be heard far away
    let stop: &[N] = &[(0.0, 36, 1.0, 1.0), (0.0, 38, 1.0, 0.95), (0.0, 49, 1.0, 0.75)];
    let hold: &[N] = &[(0.0, 36, 1.0, 1.0), (0.0, 38, 1.0, 0.95), (0.0, 49, 1.0, 0.8), (6.0, 38, 1.0, 0.5), (7.0, 38, 1.0, 0.6), (8.0, 38, 1.0, 0.75), (9.0, 38, 1.0, 0.9), (10.0, 45, 1.0, 0.9), (11.0, 41, 1.0, 1.0)];
    s.clip("drums", "They stop", TRUCK, TURN, 0.0, &by_hand(&bars(&[stop, stop, stop, hold, &ride, &ride, &ride, small, &ride, &ride, &ride, fill]), 6, 0.03));
    let quiet: Vec<N> = beat(51, 0.0, 0.42).into_iter().map(|n| (n.0, if n.1 == 38 { 37 } else { n.1 }, n.2, if n.1 == 38 { 0.6 } else { n.3 * 0.72 })).chain([(3.0, 44, 1.0, 0.5), (9.0, 44, 1.0, 0.5)]).collect();
    let grows: Vec<N> = (0..12).map(|k| (k as f32, 38, 1.0, 0.3 + 0.055 * k as f32)).chain([(0.0, 36, 1.0, 0.6), (3.0, 36, 1.0, 0.7), (6.0, 36, 1.0, 0.8), (9.0, 36, 1.0, 0.95)]).collect();
    let mut shade: Vec<&[N]> = vec![&quiet; 12];
    shade[11] = &grows;
    s.clip("drums", "In the shade", SHADE, TURN, 0.0, &by_hand(&bars(&shade), 7, 0.04));
    s.clip("drums", "It runs", RUN, TURN, 0.0, &turn(&bell, true));
    s.clip("drums", "The other side", OUT, TURN, 0.0, &turn(&ride, true));
    s.clip("drums", "It looks back", TAG, 6.0 * BAR, 0.0, &by_hand(&bars(&[&ride, &ride, &[(0.0, 36, 1.0, 1.0), (0.0, 49, 4.0, 0.9), (0.0, 38, 1.0, 0.95)], &[], &[(0.0, 36, 1.0, 1.0), (0.0, 38, 1.0, 1.0), (0.0, 49, 12.0, 1.0), (0.0, 57, 12.0, 0.9)]]), 8, 0.02));

    // who walks for all of them
    s.add("low_four", "bass", "Old flat strings", json!({"neck": "five strings", "age": 0.5, "tone": 0.5, "vel": 0.6, "squash": 0.4}));
    s.add("amp", "bass_amp", "Bass, old and round", json!({"mix": 0.6}));
    s.add("comp", "bass_firm", "Bass, firm", json!({}));
    s.add("channel", "bass_ch", "", json!({"level": 12, "send1": -34, "hpf_on": "on", "hpf": 32}));
    s.chain("bass bass_amp bass_firm bass_ch");
    let quarters = |k: [u8; 4], skip: bool| -> Vec<N> {
        let mut n: Vec<N> = k.iter().enumerate().map(|(q, p)| (q as f32 * 3.0, *p, 2.6, if q % 2 == 0 { 0.92 } else { 0.84 })).collect();
        if skip {
            n[3].2 = 1.7;
            n.push((11.0, k[3], 0.8, 0.62));
        }
        n
    };
    let walk: Vec<Vec<N>> = [
        ([28, 32, 35, 37], true), ([33, 37, 40, 39], false), ([40, 37, 35, 32], true), ([28, 32, 35, 32], false), ([33, 37, 40, 42], true), ([43, 42, 40, 37], false),
        ([28, 32, 35, 37], true), ([38, 37, 35, 32], false), ([35, 39, 42, 39], true), ([33, 37, 40, 37], true), ([28, 32, 33, 34], false),
    ].into_iter().map(|(k, skip)| quarters(k, skip)).chain([vec![(0.0, 35, 1.7, 0.95), (2.0, 34, 0.8, 0.75), (5.0, 35, 3.4, 0.98), (9.0, 35, 0.8, 0.85), (10.0, 38, 0.8, 0.8), (11.0, 39, 0.8, 0.88)]]).collect();
    let line: Vec<&[N]> = walk.iter().map(|b| b.as_slice()).collect();
    for (at, name) in [(HEAD, "The armadillo"), (HEAD2, "With company"), (TALK, "It says little"), (HOTTER, "It does not stop"), (SHADE, "In the shade"), (RUN, "It runs"), (OUT, "The other side")] {
        s.clip("bass", name, at, TURN, 0.0, &by_hand(&flat(&bars(&line)), 11 + at as u32, 0.05));
    }
    let one: &[N] = &[(0.0, 28, 0.8, 1.0)];
    let mut stops = line.clone();
    stops[..4].copy_from_slice(&[one, one, one, &[(0.0, 28, 0.8, 1.0), (9.0, 28, 0.8, 0.85), (10.0, 31, 0.8, 0.85), (11.0, 32, 0.8, 0.9)]]);
    s.clip("bass", "They stop", TRUCK, TURN, 0.0, &by_hand(&flat(&bars(&stops)), 21, 0.05));
    s.clip("bass", "It looks back", TAG, 6.0 * BAR, 0.0, &by_hand(&flat(&bars(&[line[8], line[9], one, &[], &[(0.0, 28, 11.0, 1.0)]])), 22, 0.02));
}

fn guitars(s: &mut Song) {
    // thick strings, near the neck, and a clean amplifier that is asked for too much
    s.add("real_guitar", "lead", "Bends", json!({"take": 3, "pickup": "neck", "tone": 1, "fresh": 0.7, "low": 39, "vib": 44, "sustain": 0.25, "edge": 0.65, "scratch": 0.33, "hand": 9, "person": 0.8, "style": "on the stage"}));
    s.add("eq", "lead_coil", "", json!({"low_cut": 110, "low_freq": 220, "low": -3.5, "mid_freq": 520, "mid_q": 0.8, "mid": -4.5, "high_freq": 3600, "high": 4}));
    s.add("comp", "lead_firm", "Electric guitar, clean", json!({}));
    s.add("drive", "lead_pedal", "Green pedal", json!({"mix": 0.55}));
    s.add("amp", "lead_amp", "Blues combo", json!({"gain": 0.6, "treble": 0.6, "presence": 0.55, "mic2": "ribbon", "second": 0.3, "aligned": "on"}));
    s.add("channel", "lead_ch", "", json!({"level": 0, "send1": -20, "send2": -17, "hpf_on": "on", "hpf": 95}));
    s.chain("lead lead_coil lead_firm lead_pedal lead_amp lead_ch");
    // alone, and the right hand does not stop: between the notes it scratches
    let blow = |t: f32| [(t, 40, 0.75, 0.52), (t, 47, 0.75, 0.5)];
    let alone = bars(&[
        &[WADDLE, &[(1.0, 40, 0.6, 0.3), (4.0, 40, 0.6, 0.3), (7.0, 40, 0.6, 0.3), (10.0, 40, 0.6, 0.3)]].concat(),
        &[both(3.0, 68, 74, 0.8, 0.95), both(5.0, 68, 74, 0.8, 0.85), both(8.0, 67, 73, 0.8, 0.9), both(9.0, 68, 74, 2.2, 1.0), blow(0.0), blow(2.0), blow(6.0)].concat(),
        &[WADDLE, &[(1.0, 40, 0.6, 0.3), (4.0, 40, 0.6, 0.3), (7.0, 40, 0.6, 0.3), (10.0, 40, 0.6, 0.3)]].concat(),
        &[vec![(0.0, 64, 0.8, 0.95), (1.0, 62, 0.8, 0.85), (2.0, 59, 0.8, 0.86)], [57, 63, 66].map(|p| (5.0, p, 1.6, 1.0)).to_vec(), vec![(9.0, 47, 0.8, 0.9), (10.0, 50, 0.8, 0.88), (11.0, 51, 0.8, 0.92)]].concat(),
    ]);
    s.clip("lead", "Look both ways", 0.0, HEAD, 0.0, &by_hand(&flat(&alone), 41, 0.05));
    for (at, name) in [(HEAD, "The armadillo"), (HEAD2, "With company"), (OUT, "The other side")] {
        s.clip("lead", name, at, TURN, 0.0, &by_hand(&flat(&tune()), 42 + at as u32, 0.05));
    }
    s.clip("lead", "It says little", TALK, TURN, 0.0, &by_hand(&flat(&talk()), 45, 0.06));
    s.clip("lead", "It does not stop", HOTTER, TURN, 0.0, &by_hand(&flat(&hotter()), 46, 0.05));
    // what it answers to the harmonica
    let hit: Vec<N> = [40, 47, 52, 56, 62].map(|p| (0.0, p, 0.8, 1.0)).to_vec();
    s.clip("lead", "It answers", TRUCK, TURN, 0.0, &by_hand(&flat(&bars(&[
        &hit, &hit,
        &[hit.clone(), vec![(3.0, 69, 1.3, 0.95), (4.0, 71, 1.7, 1.0), (6.0, 69, 0.8, 0.85), (7.0, 67, 0.8, 0.83), (8.0, 64, 0.8, 0.85), (9.0, 62, 0.8, 0.85), (11.0, 64, 0.8, 0.95)]].concat(),
        &[hit.clone(), vec![(2.0, 55, 1.3, 0.85), (3.0, 56, 0.8, 0.9), (5.0, 59, 0.8, 0.88), (6.0, 61, 0.8, 0.9), (8.0, 62, 0.8, 0.9), (9.0, 64, 2.4, 1.0)]].concat(),
        &[], &[(3.0, 73, 1.7, 0.95), (5.0, 72, 0.8, 0.85), (6.0, 69, 0.8, 0.88), (8.0, 67, 0.8, 0.85), (9.0, 69, 2.4, 0.95)],
        &[], &[(3.0, 71, 1.7, 0.95), (5.0, 74, 1.3, 0.95), (6.0, 76, 1.7, 1.0), (8.0, 74, 0.8, 0.85), (9.0, 71, 2.4, 0.95)],
        &[], &[(6.0, 73, 0.8, 0.9), (7.0, 72, 0.8, 0.85), (8.0, 69, 0.8, 0.86), (9.0, 67, 0.8, 0.85), (11.0, 69, 0.8, 0.85)],
        &[(0.0, 68, 1.7, 0.95), (2.0, 71, 0.8, 0.85), (3.0, 73, 1.7, 0.92), (5.0, 71, 0.8, 0.85), (6.0, 69, 1.7, 0.92), (8.0, 67, 1.3, 0.85), (9.0, 68, 1.7, 0.95)],
        &[(5.0, 57, 2.4, 0.95), (5.0, 63, 2.4, 0.95), (5.0, 66, 2.4, 0.95)],
    ])), 47, 0.05));
    // hardly touching it, in octaves
    let octave = |t: f32, p: u8, l: f32, v: f32| both(t, p, p + 12, l, v);
    s.clip("lead", "In the shade", SHADE + 4.0 * BAR, 8.0 * BAR, 0.0, &by_hand(&flat(&bars(&[
        &[octave(3.0, 57, 1.6, 0.72), octave(5.0, 60, 0.8, 0.68), octave(6.0, 61, 3.0, 0.76)].concat(),
        &[octave(2.0, 64, 0.8, 0.72), octave(3.0, 61, 1.6, 0.72), octave(5.0, 57, 3.0, 0.7)].concat(),
        &[octave(3.0, 56, 1.6, 0.72), octave(5.0, 59, 0.8, 0.7), octave(6.0, 61, 1.6, 0.74), octave(8.0, 62, 0.8, 0.74), octave(9.0, 61, 2.0, 0.74)].concat(),
        &[octave(5.0, 59, 0.8, 0.7), octave(6.0, 56, 3.0, 0.7)].concat(),
        &[octave(3.0, 59, 1.6, 0.8), octave(5.0, 63, 0.8, 0.8), octave(6.0, 66, 4.0, 0.86)].concat(),
        &[octave(2.0, 64, 0.8, 0.82), octave(3.0, 61, 1.6, 0.84), octave(5.0, 57, 3.0, 0.84)].concat(),
        &[octave(0.0, 59, 1.6, 0.86), octave(3.0, 58, 1.6, 0.86), octave(6.0, 57, 1.6, 0.88), octave(9.0, 56, 1.6, 0.9)].concat(),
        &[(0.0, 71, 0.8, 0.85), (2.0, 71, 0.8, 0.85), (3.0, 74, 0.8, 0.88), (5.0, 74, 0.8, 0.9), (6.0, 76, 0.8, 0.93), (8.0, 76, 0.8, 0.95), (9.0, 78, 0.8, 0.97), (11.0, 79, 0.8, 1.0)],
    ])), 48, 0.07));
    s.clip("lead", "It runs", RUN, TURN, 0.0, &by_hand(&flat(&runs()), 49, 0.05));
    let ends: Vec<N> = tune().into_iter().filter(|n| (8.0 * BAR..10.0 * BAR).contains(&n.0)).map(|n| (n.0 - 8.0 * BAR, n.1, n.2, n.3)).chain(bars(&[&[], &[], &hit, &[], &[(0.0, 40, 11.0, 1.0), (0.0, 56, 11.0, 0.98), (0.0, 62, 11.0, 0.97), (0.0, 67, 11.0, 1.0)]])).collect();
    s.clip("lead", "It looks back", TAG, 6.0 * BAR, 0.0, &by_hand(&flat(&ends), 50, 0.03));
    // the pedal cleans itself for who speaks low, and the arm sinks the last chord
    s.turns("lead_pedal", "mix", &[(0.0, 0.45), (TALK, 0.6), (HOTTER, 0.8), (TRUCK, 0.6), (SHADE, 0.15), (RUN, 0.9), (OUT, 0.55)]);
    s.turns("lead_ch", "level", &[(0.0, 2.0), (HEAD, 2.5), (TALK, 1.0), (HOTTER, -0.5), (TRUCK, 1.0), (SHADE, 2.5), (RUN, -1.5), (OUT, 2.5)]);
    s.turns("lead_ch", "send2", &[(0.0, -15.0), (HEAD, -19.0), (TALK, -16.0), (SHADE, -13.0), (RUN, -17.0), (TAG, -13.0)]);
    s.moves("lead", "pedal", &[(0.0, 0.0), (LAST + 6.0, 0.0), (LAST + 8.0, -1.0), (LAST + 9.5, 0.0), (LAST + 11.0, -1.0), (LAST + 12.5, 0.0), (LAST + 16.0, -5.0)]);

    // the other one, who hits the low string when the foot falls and the chord when it rises
    s.add("real_guitar", "chops", "Scratching", json!({"take": 9, "low": 39, "scratch": 0.33, "under": 0.6, "tight": 0.7, "person": 0.8, "style": "shuffled"}));
    s.add("eq", "chops_coil", "", json!({"low_cut": 120, "mid_freq": 500, "mid": -4, "high_freq": 4000, "high": 3}));
    s.add("amp", "chops_amp", "Chiming", json!({"gain": 0.4}));
    s.add("channel", "chops_ch", "", json!({"level": 0.5, "pan": 0.65, "send1": -18, "send2": -26, "hpf_on": "on", "hpf": 120}));
    s.chain("chops chops_coil chops_amp chops_ch");
    let shapes = |c: u8| -> (u8, [u8; 4]) { match c { 5 => (45, [55, 61, 64, 69]), 7 => (47, [51, 57, 61, 66]), _ => (40, [56, 62, 66, 71]) } };
    let chop = |c: u8| -> Vec<N> {
        let (root, chord) = shapes(c);
        (0..4).flat_map(|q| {
            let t = q as f32 * 3.0;
            let up = if q % 2 == 0 { 0.8 } else { 0.92 };
            [vec![(t, root, 0.8, 0.55)], chord.map(|p| (t + 2.0, p, 0.6, up)).to_vec(), chord[1..].iter().map(|p| (t + 1.0, *p, 0.4, 0.25)).collect()].concat()
        }).collect()
    };
    let end: Vec<N> = [57, 61, 66].iter().flat_map(|p| [(0.0, *p, 0.8, 0.85), (5.0, *p, 2.4, 0.98)]).collect();
    let mut comp: Vec<Vec<N>> = TWELVE.map(chop).to_vec();
    comp[11] = end;
    let round: Vec<&[N]> = comp.iter().map(|b| b.as_slice()).collect();
    for (at, name) in [(HEAD, "The armadillo"), (HEAD2, "With company"), (TALK, "It says little"), (HOTTER, "It does not stop"), (RUN, "It runs"), (OUT, "The other side")] {
        s.clip("chops", name, at, TURN, 0.0, &by_hand(&flat(&bars(&round)), 61 + at as u32, 0.03));
    }
    let short: Vec<N> = [56, 62, 66, 71].map(|p| (0.0, p, 0.8, 1.0)).to_vec();
    let mut stops = round.clone();
    stops[..4].fill(&short);
    s.clip("chops", "They stop", TRUCK, TURN, 0.0, &by_hand(&flat(&bars(&stops)), 65, 0.03));
    // in the shade only the second and the fourth
    let soft: Vec<Vec<N>> = TWELVE.map(|c| [3.0, 9.0].iter().flat_map(|&t| shapes(c).1.map(|p| (t, p, 0.7, 0.66))).collect()).to_vec();
    s.clip("chops", "In the shade", SHADE, TURN, 0.0, &by_hand(&flat(&bars(&soft.iter().map(|b| b.as_slice()).collect::<Vec<_>>())), 66, 0.04));
    let long: Vec<N> = [56, 62, 66, 71].map(|p| (0.0, p, 11.0, 1.0)).to_vec();
    s.clip("chops", "It looks back", TAG, 6.0 * BAR, 0.0, &by_hand(&flat(&bars(&[round[8], round[9], &short, &[], &long])), 67, 0.02));
}

fn others(s: &mut Song) {
    // the organ, that the speaker turns: slow while it waits, fast when it is asked
    s.add("organ", "organ", "Sunday morning", json!({"drive": 0.4, "click": 0.45, "perc": "3rd", "p_level": 0.4}));
    s.add("channel", "organ_ch", "", json!({"level": -8, "pan": -0.45, "send1": -18, "send2": -26, "hpf_on": "on", "hpf": 140}));
    s.chain("organ organ_ch");
    let voices = |c: u8| -> [u8; 3] { match c { 5 => [61, 64, 67], 7 => [57, 63, 66], _ => [56, 62, 64] } };
    let held = |v: f32| -> Vec<Vec<N>> { TWELVE.map(|c| voices(c).map(|p| (0.0, p, 11.5, v)).to_vec()).to_vec() };
    let stabs = |v: f32| -> Vec<Vec<N>> { TWELVE.map(|c| [(2.0, 0.8), (5.0, 3.4), (11.0, 0.8)].iter().flat_map(|&(t, l)| voices(c).map(|p| (t, p, l, v))).collect()).to_vec() };
    let slices = |all: &[Vec<N>]| -> Vec<N> { bars(&all.iter().map(|b| b.as_slice()).collect::<Vec<_>>()) };
    s.clip("organ", "With company", HEAD2, TURN, 0.0, &flat(&slices(&held(0.7))));
    s.clip("organ", "It says little", TALK, TURN, 0.0, &by_hand(&flat(&slices(&stabs(0.75))), 71, 0.05));
    let mut high = held(0.8);
    high.iter_mut().flatten().for_each(|n| n.1 += 12);
    s.clip("organ", "It does not stop", HOTTER, TURN, 0.0, &flat(&slices(&high)));
    let mut stopped = stabs(0.75);
    stopped[..4].iter_mut().for_each(Vec::clear);
    s.clip("organ", "They stop", TRUCK, TURN, 0.0, &by_hand(&flat(&slices(&stopped)), 72, 0.05));
    // its turn, with the right hand; the left one says the chord and leaves
    let mine = bars(&[
        &[(2.0, 71, 0.8, 0.9), (3.0, 74, 0.8, 0.9), (5.0, 76, 2.6, 0.9), (8.0, 74, 0.8, 0.9), (9.0, 71, 1.6, 0.9), (11.0, 68, 0.8, 0.9)],
        &[(0.0, 69, 1.6, 0.9), (2.0, 73, 0.8, 0.9), (3.0, 76, 1.6, 0.9), (5.0, 78, 0.8, 0.9), (6.0, 79, 3.6, 0.9), (11.0, 78, 0.8, 0.9)],
        &[(0.0, 76, 0.8, 0.9), (1.0, 78, 0.8, 0.9), (2.0, 76, 0.8, 0.9), (3.0, 74, 1.6, 0.9), (5.0, 71, 0.8, 0.9), (6.0, 68, 1.6, 0.9), (8.0, 67, 0.8, 0.9), (9.0, 68, 0.8, 0.9), (11.0, 64, 3.0, 0.9)],
        &[(5.0, 64, 0.8, 0.9), (6.0, 68, 0.8, 0.9), (7.0, 71, 0.8, 0.9), (8.0, 74, 0.8, 0.9), (9.0, 76, 0.8, 0.9), (10.0, 78, 0.8, 0.9), (11.0, 80, 0.8, 0.9)],
        &[(0.0, 81, 2.6, 0.9), (8.0, 79, 0.8, 0.9), (9.0, 76, 1.6, 0.9)],
        &[(8.0, 73, 0.8, 0.9), (9.0, 76, 0.8, 0.9), (11.0, 79, 0.8, 0.9)],
        &[(0.0, 80, 2.6, 0.9), (9.0, 76, 0.8, 0.9), (10.0, 74, 0.8, 0.9), (11.0, 71, 0.8, 0.9)],
        &[(0.0, 73, 0.8, 0.9), (2.0, 74, 0.8, 0.9), (3.0, 76, 1.6, 0.9), (9.0, 74, 0.8, 0.9), (11.0, 76, 0.8, 0.9)],
    ]);
    let left: Vec<N> = slices(&TWELVE.map(|c| [(5.0, 0.8), (11.0, 0.8)].iter().flat_map(|&(t, l)| voices(c).map(|p| (t, p - 12, l, 0.7))).collect()));
    // from the ninth bar both hands, and it does not let go
    let swell = bars(&[&[], &[], &[], &[], &[], &[], &[], &[], &[63, 69, 73, 78].map(|p| (0.0, p, 11.5, 0.9)), &[61, 67, 71, 76].map(|p| (0.0, p, 11.5, 0.9)), &[64, 68, 74, 76].map(|p| (0.0, p, 11.5, 0.9)), &[63, 69, 75, 83].map(|p| (0.0, p, 11.8, 0.9))]);
    s.clip("organ", "In the shade", SHADE, TURN, 0.0, &by_hand(&flat(&[mine, left, swell].concat()), 73, 0.05));
    s.clip("organ", "It runs", RUN, TURN, 0.0, &flat(&slices(&high)));
    s.clip("organ", "The other side", OUT, TURN, 0.0, &flat(&slices(&held(0.8))));
    let all = held(0.8);
    s.clip("organ", "It looks back", TAG, 6.0 * BAR, 0.0, &flat(&bars(&[&all[8], &all[9], &voices(0).map(|p| (0.0, p, 0.8, 0.9)), &[], &[56, 62, 68, 71, 76].map(|p| (0.0, p, 11.0, 0.9))])));
    s.turns("organ", "speed", &[(0.0, 1.0), (HEAD2 + 10.0 * BAR, 2.0), (TALK, 1.0), (HOTTER, 2.0), (TRUCK, 1.0), (SHADE + 4.0 * BAR, 2.0), (SHADE + 6.0 * BAR, 1.0), (SHADE + 8.0 * BAR, 2.0), (OUT, 1.0), (LAST, 2.0)]);
    s.turns("organ_ch", "level", &[(0.0, -9.0), (SHADE, -3.5), (RUN, -8.0)]);

    // a harmonica in both hands with its microphone, and a small amplifier that suffers
    s.lone("harp", "harmonica", json!({"keys": "legato", "glide": 0.035, "range": 2, "lfo1_rate": 5.6, "lfo1_level": 0.12, "attack": 0.012, "release": 0.06}), [-6.5, -0.15, -18.0, -18.0]);
    s.add("mic", "harp_mic", "Through a bullet", json!({}));
    s.add("amp", "harp_amp", "Small and angry", json!({"gain": 0.6}));
    s.add("echo", "harp_echo", "Worn tape", json!({"time": "1/8", "back": 0.2, "mix": 0.14}));
    s.chain("harp harp_mic harp_amp harp_echo harp_ch");
    let harp_answers = |s: &mut Song, at: f32, name: &str| {
        let no: &[N] = &[];
        s.clip("harp", name, at, TURN, 0.0, &by_hand(&flat(&bars(&[
            no, no, no, &[(3.0, 80, 0.8, 0.85), (5.0, 80, 0.8, 0.8), (8.0, 79, 0.8, 0.85), (9.0, 80, 2.4, 0.95)],
            no, &[(3.0, 79, 0.8, 0.85), (5.0, 79, 0.8, 0.8), (8.0, 78, 0.8, 0.85), (9.0, 79, 2.4, 0.95)],
            no, &[(3.0, 80, 0.8, 0.85), (5.0, 80, 0.8, 0.8), (8.0, 79, 0.8, 0.85), (9.0, 80, 2.4, 0.95)],
            &[(5.0, 75, 5.5, 0.85)], &[(6.0, 76, 4.5, 0.85)], no, &[(5.0, 78, 2.6, 0.95)],
        ])), 81, 0.05));
    };
    harp_answers(s, HEAD2, "With company");
    harp_answers(s, OUT, "The other side");
    s.clip("harp", "It calls", TRUCK, TURN, 0.0, &by_hand(&flat(&bars(&[
        &[(2.0, 67, 1.2, 0.85), (3.0, 71, 1.7, 0.95), (5.0, 74, 1.2, 0.9), (6.0, 76, 5.6, 1.0)],
        &[(2.0, 74, 1.2, 0.9), (3.0, 76, 1.2, 0.95), (4.0, 74, 1.2, 0.85), (5.0, 71, 1.2, 0.88), (6.0, 69, 1.2, 0.85), (7.0, 67, 1.7, 0.85), (9.0, 64, 2.6, 0.95)],
        &[], &[],
        &[(0.0, 76, 4.4, 1.0), (5.0, 79, 1.2, 0.95), (6.0, 76, 1.7, 0.9), (8.0, 73, 1.2, 0.86), (9.0, 69, 2.6, 0.92)],
        &[], &[(0.0, 71, 1.7, 0.92), (2.0, 74, 1.2, 0.9), (3.0, 76, 1.7, 0.95), (5.0, 79, 1.2, 0.97), (6.0, 80, 4.8, 1.0)], &[],
        &[(0.0, 83, 4.4, 1.0), (5.0, 81, 1.2, 0.92), (6.0, 78, 1.7, 0.92), (8.0, 75, 1.2, 0.88), (9.0, 71, 2.4, 0.9)],
        &[(0.0, 73, 1.7, 0.95), (2.0, 76, 1.2, 0.9), (3.0, 79, 2.4, 0.95)],
        &[(0.0, 76, 5.4, 0.9)], &[(5.0, 75, 3.0, 0.95)],
    ])), 82, 0.06));
    s.clip("harp", "It runs", RUN + 8.0 * BAR, 4.0 * BAR, 0.0, &by_hand(&flat(&bars(&[&[(0.0, 71, 11.0, 0.85)], &[(0.0, 73, 11.0, 0.85)], &[(0.0, 71, 8.6, 0.85)], &[(5.0, 75, 5.0, 0.95)]])), 83, 0.04));
    s.clip("harp", "It looks back", LAST, 2.0 * BAR, 0.0, &flat(&bars(&[&[(0.0, 74, 1.2, 0.9), (1.0, 76, 10.0, 1.0)]])));

    // small feet with nails on the asphalt: they go from one side to the other
    s.add("pads", "steps", "", json!({"p1_sound": "clave", "p1_pitch": -5, "p1_decay": 0.35, "p3_sound": "rim", "p3_pitch": 4, "p3_decay": 0.4}));
    s.add("channel", "steps_ch", "", json!({"level": -4, "send1": -12, "hpf_on": "on", "hpf": 300}));
    s.chain("steps steps_ch");
    let feet: &[N] = &[(0.0, 36, 0.5, 0.6), (0.5, 38, 0.5, 0.35), (2.0, 36, 0.5, 0.5), (2.5, 38, 0.5, 0.32)];
    let walk = |beats: usize| times(beats, 3.0, feet);
    let cross = |s: &mut Song, name: &str, at: f32, beats: usize, dir: f32| -> [(f32, f32); 2] {
        s.clip("steps", name, at, beats as f32 * 4.0, 0.0, &bars(&[&walk(beats)]));
        [(at, -0.95 * dir), (at + beats as f32 * 4.0 - 0.2, 0.95 * dir)]
    };
    let mut road: Vec<(f32, f32)> = Vec::new();
    road.extend(cross(s, "Half way", TRUCK, 16, 1.0));
    road.extend(cross(s, "It rests", SHADE, 8, -1.0));
    // the band holds its breath, and it has not finished yet
    road.extend(cross(s, "And across", TAG + 2.0 * BAR + 2.0, 7, 1.0));
    s.moves("steps_ch", "pan", &road);

    // two notes that are never in tune with anything
    s.lone("truck", "trombone", json!({"attack": 0.04, "release": 0.25, "grit": 0.15}), [-12.0, -0.9, -16.0, -6.0]);
    s.add("drive", "truck_horn", "Edge", json!({}));
    s.chain("truck truck_horn truck_ch");
    let horn = [(0.0, 58, 1.5, 0.9), (0.0, 62, 1.5, 0.9), (0.0, 67, 1.5, 0.85), (2.5, 58, 7.0, 1.0), (2.5, 62, 7.0, 1.0), (2.5, 67, 7.0, 0.95)];
    s.clip("truck", "Far away", TRUCK + 3.0 * BAR, BAR, 0.0, &horn);
    s.clip("truck", "Very near", RUN - BAR, BAR, 0.0, &moved(&horn, 4.0, 0));
    s.moves("truck_ch", "pan", &[(TRUCK + 3.0 * BAR, -0.9), (RUN - BAR, -0.9), (RUN, 0.9)]);
    s.turns("truck_ch", "level", &[(0.0, -11.0), (SHADE, -5.0)]);
    // it goes by, and falls as all that goes by
    s.moves("truck", "tune", &[(RUN - BAR, 30.0), (RUN - 7.0, 30.0), (RUN - 4.0, -50.0)]);
}

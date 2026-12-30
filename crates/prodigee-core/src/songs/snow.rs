//! 60 bpm, D dorian, in 7.1.4. Nobody keeps the time: it all breathes in and out once.

use super::{N, Song, chords, moved, softer};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;
const TRACKS: f32 = 8.0 * BAR;
const CELLO: f32 = 16.0 * BAR;
const RIVER: f32 = 24.0 * BAR;
const WEIGHT: f32 = 32.0 * BAR;
const ROOF: f32 = 40.0 * BAR;
const THAW: f32 = 46.0 * BAR;
const END: f32 = 56.0 * BAR;

/// D minor, B flat, F and C with D over it: two bars each.
const CHORDS: [&[u8]; 4] = [&[50, 57, 64, 65], &[50, 58, 62, 65], &[53, 57, 60, 67], &[52, 55, 62, 67]];
const ROOTS: [u8; 4] = [38, 34, 41, 36];

const SONGS: [N; 21] = [
    (0.0, 50, 6.3, 0.6), (6.0, 57, 6.3, 0.75), (12.0, 55, 4.3, 0.65), (16.0, 53, 8.3, 0.7), (24.0, 52, 4.2, 0.55), (28.0, 50, 4.2, 0.55),
    (32.0, 53, 6.3, 0.7), (38.0, 58, 6.3, 0.8), (44.0, 57, 4.3, 0.7), (48.0, 53, 14.0, 0.7),
    (64.0, 57, 6.3, 0.75), (70.0, 60, 6.3, 0.85), (76.0, 62, 4.3, 0.85), (80.0, 60, 8.3, 0.8), (88.0, 57, 4.2, 0.7), (92.0, 55, 4.2, 0.65),
    (96.0, 52, 6.3, 0.7), (102.0, 55, 6.3, 0.75), (108.0, 60, 4.3, 0.8), (112.0, 59, 6.3, 0.75), (118.0, 55, 9.0, 0.65),
];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.parts(60.0, &[(0.0, "It started in the night"), (TRACKS, "Tracks of something small"), (CELLO, "A cello in the barn"), (RIVER, "The river does not stop"), (WEIGHT, "The weight of snow"), (ROOF, "The roof holds"), (THAW, "Drops")]);
    s.set("out", json!({"format": "7.1.4"}));
    far(&mut s);
    near(&mut s);
    all(&mut s);
    s.places(&[
        ("skies", "horizon", "Nobody comes back", json!({"mix": 1, "low_cut": 120})),
        ("skies", "hall", "At the end of the hall", json!({"mix": 1, "low_cut": 90})),
        ("echo", "worn", "Worn tape", json!({"mix": 1, "time": "1/4."})),
    ]);
    s.finish(json!({"glue": 0.25, "even": 0.2, "color": 0.15, "shine": 0.3, "mono": 80, "low": -0.5, "air": -3, "dense": 0.15, "gain": 4}));
    s.moves("out", "volume", &[(0.0, -1.0), (WEIGHT - 32.0, -1.0), (WEIGHT, 0.0), (THAW, 0.0), (END - 40.0, -1.0), (END - 1.0, -50.0)]);
    s.color(8, "light moons floor");
    s.color(5, "cello six deep violins");
    s.color(11, "drops river");
    s.color(2, "square horns brass voices drum");
    s.done()
}

fn far(s: &mut Song) {
    // light without a place: it turns over the listener
    s.add("lightyear", "light", "Aurora", json!({"hall": 0}));
    s.add("channel", "light_ch", "", json!({"level": -4, "send1": -10, "hpf_on": "on", "hpf": 80, "y": -0.4, "z": 0.6}));
    s.chain("light light_ch");
    let slow = chords(32.0, 0.6, &CHORDS);
    s.clip("light", "All of the night", 0.0, 52.0 * BAR, 128.0, &slow);
    s.moves("light", "cutoff", &[(0.0, 200.0), (TRACKS, 900.0), (CELLO, 600.0), (RIVER, 1400.0), (WEIGHT, 8000.0), (ROOF, 6000.0), (THAW, 900.0), (END, 180.0)]);
    s.moves("light", "mix", &[(0.0, 0.0), (CELLO, 0.3), (WEIGHT, 1.0), (THAW, 0.2), (END, 0.0)]);
    s.moves("light_ch", "pan", &[(0.0, -0.6), (CELLO, 0.6), (WEIGHT, -0.5), (THAW, 0.5), (END, -0.4)]);

    s.add("lightyear", "moons", "Glass moons", json!({}));
    s.add("ladders", "moons_climb", "Stairs of crystal", json!({"mix": 0.4}));
    s.add("channel", "moons_ch", "", json!({"level": -7, "send1": -8, "send3": -18, "hpf_on": "on", "hpf": 300, "y": 0, "z": 1}));
    s.chain("moons moons_climb moons_ch");
    s.clip("moons", "It started in the night", 0.0, 8.0 * BAR, 0.0, &[(8.0, 81, 10.0, 0.5), (26.0, 77, 10.0, 0.4), (43.0, 86, 12.0, 0.5), (70.0, 84, 10.0, 0.45), (91.0, 79, 10.0, 0.4), (109.0, 88, 12.0, 0.5)]);
    s.clip("moons", "Over the cello", CELLO, 8.0 * BAR, 0.0, &[(14.0, 88, 10.0, 0.35), (54.0, 86, 10.0, 0.4), (78.0, 89, 10.0, 0.4), (122.0, 83, 10.0, 0.35)]);
    s.clip("moons", "Drops", THAW, 8.0 * BAR, 0.0, &[(4.0, 81, 10.0, 0.5), (30.0, 86, 10.0, 0.45), (57.0, 77, 10.0, 0.4), (83.0, 88, 12.0, 0.4), (104.0, 74, 20.0, 0.35)]);

    // the ground
    s.add("crossroads", "floor", "Slow weather", json!({}));
    s.add("channel", "floor_ch", "", json!({"level": -6, "send2": -14, "y": 0.5, "z": 0}));
    s.chain("floor floor_ch");
    let ground: Vec<N> = ROOTS.iter().enumerate().flat_map(|(i, r)| [(i as f32 * 32.0, *r, 31.0, 0.7), (i as f32 * 32.0, r + 7, 31.0, 0.5)]).collect();
    s.clip("floor", "The ground", TRACKS, 44.0 * BAR, 128.0, &ground);
    s.moves("floor", "x", &[(TRACKS, 0.1), (RIVER, 0.8), (WEIGHT, 0.3), (END, 0.9)]);
    s.moves("floor", "y", &[(TRACKS, 0.1), (WEIGHT, 1.0), (THAW, 0.3)]);
}

fn near(s: &mut Song) {
    // something small walks by itself
    s.add("four_minds", "steps", "Long thoughts", json!({"plays": "while a key is held", "held": "on", "m1_rate": "1/8", "m1_steps": 11, "m1_hits": 4, "m1_low": 74, "m2_rate": "1/8.", "m2_steps": 7, "m2_hits": 3, "m2_low": 81, "m3_on": "off", "human": 0.7}));
    s.add("crossroads", "drops", "Music box factory", json!({}));
    s.add("merry", "drops_turn", "Slow, for chords", json!({"mix": 0.3}));
    s.add("channel", "drops_ch", "", json!({"level": 6, "pan": 0.3, "send1": -10, "send3": -14, "hpf_on": "on", "hpf": 300, "y": 0.2, "z": 0.8}));
    s.wire("steps.notes>drops.notes");
    s.chain("drops drops_turn drops_ch");
    let slow = chords(32.0, 0.55, &CHORDS);
    s.clip("drops", "Tracks of something small", TRACKS, 8.0 * BAR, 0.0, &slow);
    s.clip("drops", "The river does not stop", RIVER, 16.0 * BAR, 128.0, &slow);
    s.clip("drops", "Drops", THAW, 8.0 * BAR, 0.0, &softer(&slow, 0.9));
    s.moves("drops_ch", "pan", &[(TRACKS, -0.9), (CELLO, 0.9), (RIVER, 0.8), (WEIGHT, -0.8), (THAW, -0.6), (END, 0.8)]);
    s.moves("drops_ch", "y", &[(TRACKS, -0.9), (CELLO, 0.8), (RIVER, -0.6), (THAW, 0.8)]);

    // one person, very near
    s.lone("cello", "cello", json!({"attack": 0.06, "release": 0.5}), [-1.0, -0.08, -60.0, -12.0]);
    s.add("preamp", "cello_iron", "Only the iron", json!({}));
    s.set("cello_ch", json!({"hpf_on": "on", "hpf": 55, "y": 0.9}));
    s.chain("cello cello_iron cello_ch");
    s.clip("cello", "A cello in the barn", CELLO, 8.0 * BAR, 0.0, &SONGS);
    s.clip("cello", "It climbs", RIVER + 64.0, 4.0 * BAR, 0.0, &[(0.0, 57, 12.3, 0.7), (12.0, 60, 4.3, 0.7), (16.0, 62, 12.3, 0.8), (28.0, 64, 4.3, 0.8), (32.0, 65, 16.3, 0.9), (48.0, 67, 15.0, 0.95)]);
    s.clip("cello", "The weight of snow", WEIGHT, 8.0 * BAR, 0.0, &moved(&SONGS, 0.0, 12).into_iter().map(|(x, p, l, v)| (x, p, l, (v + 0.2).min(1.0))).collect::<Vec<_>>());
    s.clip("cello", "Drops", THAW + 64.0, 6.0 * BAR, 0.0, &[(0.0, 57, 8.3, 0.5), (8.0, 55, 8.3, 0.45), (16.0, 53, 12.3, 0.45), (28.0, 52, 4.3, 0.4), (32.0, 50, 40.0, 0.45)]);
}

fn all(s: &mut Song) {
    // the rest are people too, and they sit around who listens
    s.lone("six", "cellos", json!({"attack": 0.2, "release": 0.8}), [-5.0, 0.35, -60.0, -9.0]);
    s.set("six_ch", json!({"hpf_on": "on", "hpf": 60, "y": 0.6}));
    s.real("deep", "basses", json!({"attack": 0.25, "release": 0.9}), [-5.0, 0.5, -60.0, -10.0]);
    s.set("deep_ch", json!({"y": 0.3}));
    s.chain("six six_ch");
    let under: Vec<N> = ROOTS.iter().zip(CHORDS).enumerate().flat_map(|(i, (r, c))| [(i as f32 * 32.0, *r, 31.5, 0.75), (i as f32 * 32.0, c[1], 15.8, 0.6), (i as f32 * 32.0 + 16.0, c[2], 15.5, 0.65)]).collect();
    s.clip("six", "The river does not stop", RIVER, 22.0 * BAR, 128.0, &under);
    s.clip("six", "Drops", THAW, 4.0 * BAR, 0.0, &softer(&under, 0.7).into_iter().filter(|n| n.0 < 64.0).collect::<Vec<_>>());

    s.clip("deep", "The river does not stop", RIVER, 22.0 * BAR, 128.0, &ROOTS.iter().enumerate().map(|(i, r)| (i as f32 * 32.0, if *r < 36 { *r } else { r - 12 }, 31.5, 0.7)).collect::<Vec<_>>());

    s.lone("violins", "violins", json!({"attack": 0.25, "release": 0.8}), [-5.0, 0.0, -16.0, -8.0]);
    s.add("exciter", "violins_air", "Strings of steel", json!({"air": 0.25}));
    s.set("violins_ch", json!({"hpf_on": "on", "hpf": 160, "y": 0.4, "z": 0.3, "width": 1.2}));
    s.chain("violins violins_air violins_ch");
    let above: Vec<N> = vec![
        (0.0, 77, 15.8, 0.8), (0.0, 69, 31.5, 0.65), (16.0, 76, 15.8, 0.8), (32.0, 74, 15.8, 0.8), (32.0, 65, 31.5, 0.65), (48.0, 77, 15.8, 0.85),
        (64.0, 81, 15.8, 0.95), (64.0, 72, 31.5, 0.7), (80.0, 84, 15.8, 1.0), (96.0, 83, 15.8, 0.95), (96.0, 74, 31.5, 0.7), (112.0, 79, 15.5, 0.85),
    ];
    s.clip("violins", "It climbs", RIVER + 64.0, 4.0 * BAR, 0.0, &[(0.0, 69, 31.5, 0.4), (32.0, 72, 15.8, 0.55), (32.0, 67, 31.5, 0.5), (48.0, 74, 15.8, 0.75)]);
    s.clip("violins", "The weight of snow", WEIGHT, 8.0 * BAR, 0.0, &above);
    s.clip("violins", "The roof holds", ROOF, 6.0 * BAR, 0.0, &softer(&above, 0.85).into_iter().filter(|n| n.0 < 96.0).collect::<Vec<_>>());

    // the river: short bows that never stop, on both sides
    s.lone("river", "violas_spic", json!({}), [-8.0, -0.5, -60.0, -10.0]);
    s.set("river_ch", json!({"hpf_on": "on", "hpf": 110, "y": 0.1}));
    s.chain("river river_ch");
    let river: Vec<N> = CHORDS.iter().enumerate().flat_map(|(i, c)| (0..32).map(move |k| (i as f32 * 32.0 + k as f32, c[[0usize, 2, 1, 3, 2, 1][k % 6]], 0.8, 0.4 + 0.2 * ((k % 8 == 0) as u8 as f32) + 0.1 * ((k % 3 == 0) as u8 as f32)))).collect();
    s.clip("river", "The river does not stop", RIVER, 16.0 * BAR, 128.0, &river);
    s.moves("river_ch", "level", &[(RIVER, -6.0), (RIVER + 64.0, 1.0), (WEIGHT, 5.0), (ROOF - 16.0, 3.0), (ROOF, -30.0)]);

    // the wave: many saws, in every speaker
    s.add("steeple", "square", "The whole square sings", json!({}));
    s.add("density", "square_full", "Only thicker", json!({}));
    s.add("channel", "square_ch", "", json!({"level": -1, "send1": -14, "hpf_on": "on", "hpf": 90, "width": 1.3, "y": -0.7, "z": 0.5}));
    s.chain("square square_full square_ch");
    s.clip("square", "The weight of snow", WEIGHT - 32.0, 16.0 * BAR, 0.0, &[moved(&CHORDS[3].iter().map(|p| (0.0, *p, 31.5, 0.5)).collect::<Vec<_>>(), 0.0, 0), moved(&chords(32.0, 0.8, &CHORDS), 32.0, 0), moved(&chords(32.0, 0.8, &CHORDS[..3]), 160.0, 12)].concat());
    s.moves("square", "cutoff", &[(WEIGHT - 32.0, 200.0), (WEIGHT, 2500.0), (WEIGHT + 96.0, 9000.0), (ROOF, 12000.0), (ROOF + 32.0, 3000.0), (THAW, 200.0)]);

    let brass = ROOTS.iter().enumerate().flat_map(|(i, r)| [(i as f32 * 32.0, r + 12, 15.5, 0.8), (i as f32 * 32.0, r + 19, 15.5, 0.75), (i as f32 * 32.0 + 16.0, r + 19, 15.0, 0.85), (i as f32 * 32.0 + 16.0, r + 24, 15.0, 0.85)]).collect::<Vec<_>>();
    s.real("horns", "horn", json!({"attack": 0.08, "release": 0.6}), [-2.5, -0.35, -60.0, -8.0]);
    s.set("horns_ch", json!({"y": -0.3, "z": 0.3}));
    s.clip("horns", "The weight of snow", WEIGHT, 8.0 * BAR, 0.0, &brass);
    s.real("brass", "trombone", json!({"attack": 0.06, "release": 0.5}), [-1.0, 0.25, -60.0, -12.0]);
    s.set("brass_ch", json!({"hpf_on": "on", "hpf": 70, "y": 0.3}));
    s.clip("brass", "The weight of snow", WEIGHT, 8.0 * BAR, 0.0, &ROOTS.iter().enumerate().flat_map(|(i, r)| [(i as f32 * 32.0, *r, 15.5, 0.8), (i as f32 * 32.0, r + 12, 15.5, 0.8), (i as f32 * 32.0 + 16.0, r + 7, 15.0, 0.7), (i as f32 * 32.0 + 16.0, r + 12, 15.0, 0.75)]).collect::<Vec<_>>());

    s.add("choir", "voices", "Women ah", json!({"width": 1}));
    s.add("channel", "voices_ch", "", json!({"level": -11.5, "send1": -10, "send2": -10, "hpf_on": "on", "hpf": 200, "y": -0.5, "z": 0.8}));
    s.chain("voices voices_ch");
    s.clip("voices", "The weight of snow", WEIGHT, 14.0 * BAR, 0.0, &[softer(&above, 0.9), moved(&chords(32.0, 0.6, &CHORDS[..3]), 128.0, 12)].concat());

    // a blow that is far, and it only comes four times
    s.add("neighbours", "drum", "The big room upstairs", json!({"kick_tune": -3}));
    s.add("skies", "drum_far", "Drums of a stadium of 1985", json!({"mix": 0.3}));
    s.add("channel", "drum_ch", "", json!({"level": 9, "send1": -8, "y": 0, "z": 0.2}));
    s.chain("drum drum_far drum_ch");
    s.clip("drum", "Far", WEIGHT - 32.0, 16.0 * BAR, 0.0, &[
        vec![(32.0, 36, 4.0, 0.95), (32.0, 41, 4.0, 0.9), (32.0, 49, 16.0, 0.6), (64.0, 36, 4.0, 0.85), (64.0, 41, 4.0, 0.8), (96.0, 36, 4.0, 0.95), (96.0, 41, 4.0, 0.9), (96.0, 57, 16.0, 0.6), (128.0, 36, 4.0, 0.85), (128.0, 41, 4.0, 0.8), (160.0, 36, 4.0, 1.0), (160.0, 41, 4.0, 1.0), (160.0, 49, 16.0, 0.7), (192.0, 36, 4.0, 0.6)],
        (0..24).map(|i| (8.0 + i as f32, 41, 1.0, 0.08 + 0.02 * i as f32)).collect(),
    ].concat());
}

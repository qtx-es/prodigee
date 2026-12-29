//! D minor, slow in four and faster in seven, and E minor in the end.

use super::{N, Song, chords, hits, moved};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

/// A bar in seven: two, two and three eighths.
const SEVEN: f32 = 14.0;
/// Where each part starts.
const WALK: f32 = 128.0;
const RIVER: f32 = WALK + 16.0 * SEVEN;
const NIGHT: f32 = RIVER + 16.0 * SEVEN;
const LIGHTS: f32 = NIGHT + 128.0;
const HIGHER: f32 = LIGHTS + 16.0 * SEVEN;
const HOME: f32 = HIGHER + 8.0 * SEVEN;
const END: f32 = HOME + 96.0;

/// D minor, B flat, G minor and A.
const CHORDS: [&[u8]; 4] = [&[50, 57, 60, 64, 65], &[46, 53, 57, 62, 65], &[43, 55, 58, 62, 69], &[45, 52, 57, 61, 67]];
const ROOTS: [u8; 4] = [38, 34, 31, 33];

const SONG: [N; 30] = [
    (0.0, 69, 4.0, 0.7), (4.0, 74, 4.0, 0.8), (8.0, 76, 2.0, 0.7), (10.0, 77, 4.0, 0.85),
    (14.0, 76, 4.0, 0.8), (18.0, 74, 4.0, 0.7), (22.0, 72, 2.0, 0.65), (24.0, 74, 4.0, 0.7),
    (28.0, 70, 4.0, 0.7), (32.0, 74, 4.0, 0.8), (36.0, 79, 6.0, 0.9),
    (42.0, 76, 8.0, 0.85), (50.0, 73, 6.0, 0.7),
    (56.0, 81, 6.0, 0.95), (62.0, 79, 2.0, 0.75), (64.0, 77, 2.0, 0.75), (66.0, 76, 4.0, 0.8),
    (70.0, 77, 4.0, 0.8), (74.0, 74, 4.0, 0.75), (78.0, 82, 6.0, 0.95),
    (84.0, 81, 4.0, 0.9), (88.0, 79, 4.0, 0.8), (92.0, 77, 2.0, 0.75), (94.0, 74, 4.0, 0.75),
    (98.0, 76, 4.0, 0.85), (102.0, 77, 2.0, 0.75), (104.0, 76, 2.0, 0.75), (106.0, 73, 6.0, 0.8),
    (110.5, 74, 0.5, 0.5), (111.0, 76, 0.8, 0.55),
];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.ops.push(json!({"op": "tempos", "points": [
        {"step": 0, "value": 70}, {"step": 96, "value": 74}, {"step": 126, "value": 56}, {"step": WALK, "value": 104}, {"step": RIVER, "value": 110},
        {"step": NIGHT - 14.0, "value": 112}, {"step": NIGHT - 1.0, "value": 84}, {"step": NIGHT, "value": 76}, {"step": LIGHTS - 16.0, "value": 80}, {"step": LIGHTS - 1.0, "value": 70},
        {"step": LIGHTS, "value": 116}, {"step": HIGHER, "value": 122}, {"step": HOME - 4.0, "value": 118}, {"step": HOME, "value": 72}, {"step": END, "value": 54}]}));
    s.ops.push(json!({"op": "meters", "meters": [{"step": 0, "beats": 4, "unit": 4}, {"step": WALK, "beats": 7, "unit": 8}, {"step": NIGHT, "beats": 4, "unit": 4}, {"step": LIGHTS, "beats": 7, "unit": 8}, {"step": HOME, "beats": 4, "unit": 4}]}));
    let names = [(0.0, "A window"), (WALK, "The path"), (RIVER, "The river"), (NIGHT, "Night"), (LIGHTS, "Seven lanterns"), (HIGHER, "Higher"), (HOME, "Home")];
    s.ops.push(json!({"op": "markers", "markers": names.map(|(step, name)| json!({"step": step, "name": name}))}));

    small(&mut s);
    strings(&mut s);
    singers(&mut s);
    drums(&mut s);
    places(&mut s);
    s.done()
}

/// The part in seven of `LIGHTS`: eight bars twice, and once more a tone higher.
fn lit(notes: &[N]) -> Vec<N> {
    [moved(notes, 0.0, 0), moved(notes, 112.0, 0), moved(notes, 224.0, 2)].concat()
}

/// Four bars twice.
fn twice(notes: &[N]) -> Vec<N> {
    [moved(notes, 0.0, 0), moved(notes, 56.0, 0)].concat()
}

/// What is plucked, struck and blown.
fn small(s: &mut Song) {
    s.add("piano", "piano", "Close felt", json!({"pedal": "down", "resonance": 0.6}));
    s.add("channel", "piano_ch", "", json!({"level": 5, "send1": -14, "y": 0.9}));
    s.chain("piano piano_ch");
    // each chord is two bars: the left hand opens it and the right one sings
    let mut hands = Vec::new();
    for (i, c) in CHORDS.iter().enumerate() {
        let at = i as f32 * 32.0;
        for (k, up) in [0usize, 1, 2, 3, 4, 3, 2, 1].iter().enumerate() {
            hands.push((at + k as f32 * 2.0, c[*up], 6.0, 0.5 - 0.03 * k as f32));
            if k % 2 == 0 {
                hands.push((at + 16.0 + k as f32 * 2.0, c[*up], 8.0, 0.42));
            }
        }
        hands.push((at, ROOTS[i], 30.0, 0.5));
    }
    let right = [
        (4.0, 81u8, 6.0, 0.6), (10.0, 79, 2.0, 0.5), (12.0, 77, 8.0, 0.6), (22.0, 76, 4.0, 0.5), (26.0, 74, 6.0, 0.5),
        (36.0, 77, 6.0, 0.6), (42.0, 76, 2.0, 0.5), (44.0, 74, 10.0, 0.6), (58.0, 72, 5.0, 0.5),
        (68.0, 74, 6.0, 0.6), (74.0, 77, 4.0, 0.6), (78.0, 82, 10.0, 0.7), (90.0, 81, 5.0, 0.55),
        (100.0, 79, 6.0, 0.6), (106.0, 76, 6.0, 0.55), (112.0, 73, 14.0, 0.5),
    ];
    s.clip("piano", "A window", 0.0, 128.0, 0.0, &[hands.clone(), right.to_vec()].concat());
    s.ops.push(json!({"op": "track", "id": "piano", "groove": {"loose": 0.12, "accent": 0.1}}));
    let last: Vec<N> = [chords(32.0, 0.4, &[CHORDS[0], CHORDS[1]]), vec![(0.0, 38, 30.0, 0.45), (32.0, 34, 30.0, 0.4), (4.0, 81, 6.0, 0.5), (10.0, 79, 2.0, 0.4), (12.0, 77, 16.0, 0.5), (36.0, 77, 6.0, 0.45), (42.0, 76, 2.0, 0.4), (44.0, 74, 16.0, 0.45), (64.0, 26, 32.0, 0.5), (64.5, 38, 32.0, 0.45), (65.0, 57, 32.0, 0.4), (65.5, 66, 32.0, 0.4), (66.0, 69, 32.0, 0.4), (67.0, 74, 32.0, 0.45), (69.0, 81, 32.0, 0.35)]].concat();
    s.clip("piano", "Home", HOME, 96.0, 0.0, &last);

    // the same piano backwards, before the first note of the path
    let mut one = Song::default();
    one.ops.push(json!({"op": "tempo", "bpm": 72}));
    one.add("piano", "keys", "Close felt", json!({"pedal": "down"}));
    one.clip("keys", "", 0.0, 24.0, 0.0, &[45u8, 57, 61, 64, 69, 76].map(|p| (0.0, p, 24.0, 0.8)));
    s.record("backwards", "keys", one, 14.0, 0.0, |t| t.reversed());
    s.add("audio", "breath", "", json!({}));
    s.add("channel", "breath_ch", "", json!({"level": -9, "send1": -8, "y": -0.8, "z": 0.6}));
    s.chain("breath breath_ch");
    for at in [WALK, NIGHT, LIGHTS] {
        s.sound("breath", "Backwards", at - 14.0, 14.0, "backwards", 0.0);
    }

    // sevens, plucked
    let turn = |c: &[u8]| -> Vec<N> { [0usize, 2, 3, 1, 3, 4, 2].iter().enumerate().map(|(k, n)| (k as f32 * 2.0, c[*n] + if k == 0 { 0 } else { 12 }, 3.0, if matches!(k, 0 | 2 | 4) { 0.85 } else { 0.55 })).collect() };
    let sevens: Vec<N> = CHORDS.iter().enumerate().flat_map(|(i, c)| moved(&turn(c), i as f32 * SEVEN, 0)).collect();
    s.add("chance", "hands", "Human", json!({}));
    s.add("world", "harp", "Harp guitar", json!({}));
    s.add("channel", "harp_ch", "", json!({"level": 1, "pan": -0.35, "send1": -14, "hpf_on": "on", "hpf": 70, "z": 0.1}));
    s.wire("hands.notes>harp.notes harp.out>harp_ch.in");
    s.clip("harp", "The path", WALK, NIGHT - WALK, 56.0, &sevens);
    s.clip("harp", "Seven lanterns", LIGHTS, HOME - LIGHTS, 0.0, &lit(&twice(&sevens)));
    let high: Vec<N> = CHORDS.iter().enumerate().flat_map(|(i, c)| [(3.0, 4), (5.0, 3), (9.0, 2), (11.0, 4), (13.0, 3)].map(|(at, n)| (i as f32 * SEVEN + at, c[n] + 12, 1.0, 0.6))).collect();
    s.add("note_echo", "answers", "Octaves", json!({"repeats": 1}));
    s.add("mallets", "thumbs", "Thumb piano", json!({}));
    s.add("channel", "thumbs_ch", "", json!({"level": 3, "pan": 0.45, "send1": -12, "hpf_on": "on", "hpf": 180, "z": 0.5, "y": 0.2}));
    s.wire("answers.notes>thumbs.notes thumbs.out>thumbs_ch.in");
    s.clip("thumbs", "The path", WALK + 4.0 * SEVEN, NIGHT - WALK - 4.0 * SEVEN, 56.0, &high);
    s.clip("thumbs", "Seven lanterns", LIGHTS, HOME - LIGHTS, 0.0, &lit(&twice(&high)));

    s.add("world", "flute", "Valley flute", json!({}));
    s.add("delay", "valley", "Behind the voice", json!({"mix": 0.18}));
    s.add("channel", "flute_ch", "", json!({"level": -1, "pan": 0.1, "send1": -10, "send2": -18, "hpf_on": "on", "hpf": 200}));
    s.chain("flute valley flute_ch");
    s.clip("flute", "The song", WALK + 8.0 * SEVEN, 112.0, 0.0, &SONG);
    s.clip("flute", "The song", RIVER + 8.0 * SEVEN, 112.0, 0.0, &moved(&SONG, 0.0, 0));
    s.clip("flute", "Over them", LIGHTS + 112.0, 224.0, 0.0, &[moved(&SONG, 0.0, 0), moved(&SONG, 112.0, 2)].concat());
    s.add("world", "neck", "Long neck", json!({}));
    s.add("channel", "neck_ch", "", json!({"level": -1, "pan": -0.5, "send1": -14, "hpf_on": "on", "hpf": 120, "y": 0.3}));
    s.chain("neck neck_ch");
    let run = [
        (0.0, 62u8, 1.0, 0.9), (2.0, 62, 1.0, 0.6), (4.0, 64, 1.0, 0.8), (5.0, 65, 1.0, 0.7), (6.0, 64, 1.0, 0.7), (8.0, 62, 1.0, 0.85), (10.0, 57, 1.0, 0.7), (12.0, 60, 1.0, 0.7),
        (14.0, 62, 1.0, 0.9), (16.0, 65, 1.0, 0.7), (18.0, 69, 1.0, 0.85), (20.0, 67, 1.0, 0.7), (22.0, 65, 1.0, 0.8), (24.0, 64, 1.0, 0.7), (26.0, 62, 1.0, 0.7),
        (28.0, 67, 1.0, 0.9), (30.0, 69, 1.0, 0.7), (32.0, 70, 1.0, 0.85), (33.0, 69, 1.0, 0.7), (34.0, 67, 1.0, 0.7), (36.0, 65, 1.0, 0.8), (38.0, 62, 1.0, 0.7), (40.0, 65, 1.0, 0.7),
        (42.0, 64, 1.0, 0.9), (44.0, 61, 1.0, 0.7), (46.0, 64, 1.0, 0.85), (48.0, 67, 1.0, 0.8), (50.0, 69, 1.0, 0.9), (51.0, 67, 1.0, 0.7), (52.0, 64, 1.0, 0.75), (54.0, 61, 1.0, 0.75),
    ];
    s.clip("neck", "The river", RIVER, 224.0, 56.0, &run);
    s.clip("neck", "Seven lanterns", LIGHTS, HOME - LIGHTS, 0.0, &lit(&twice(&run)));
    s.add("mallets", "tinkle", "Music box", json!({}));
    s.add("channel", "tinkle_ch", "", json!({"level": 0, "send1": -8, "send3": -10, "z": 1, "y": 0}));
    s.chain("tinkle tinkle_ch");
    s.clip("tinkle", "Home", HOME, 96.0, 0.0, &[(8.0, 81, 2.0, 0.6), (10.0, 86, 2.0, 0.6), (12.0, 88, 2.0, 0.5), (14.0, 89, 4.0, 0.6), (24.0, 86, 4.0, 0.5), (40.0, 82, 2.0, 0.6), (42.0, 86, 2.0, 0.55), (44.0, 91, 4.0, 0.6), (56.0, 88, 4.0, 0.5), (72.0, 90, 4.0, 0.5), (76.0, 93, 4.0, 0.45), (80.0, 98, 8.0, 0.45)]);
}

/// What the network plays: strings, a low section, and brass.
fn strings(s: &mut Song) {
    s.add("prism", "strings", "ghost strings", json!({"b_level": 0, "e1_attack": 0.25, "e1_release": 0.5, "level": 6}));
    s.add("unison", "desks", "A crowd", json!({"mix": 0.6}));
    s.add("channel", "strings_ch", "", json!({"level": 0, "send1": -9, "hpf_on": "on", "hpf": 130, "width": 1, "y": 0.6}));
    s.chain("strings desks strings_ch");
    s.add("prism", "lows", "ghost strings", json!({"a_shape": 0.33, "b_level": 0, "mode": "mono", "e1_attack": 0.04, "e1_release": 0.3}));
    s.add("channel", "lows_ch", "", json!({"level": 5, "pan": 0.2, "send1": -14, "hpf_on": "on", "hpf": 34, "width": 0.5}));
    s.chain("lows lows_ch");
    s.add("prism", "brass", "no such reed", json!({"a_shape": 1, "spot": 0, "mode": "poly", "e1_attack": 0.06, "e1_release": 0.35}));
    s.add("saturator", "iron", "Iron", json!({}));
    s.add("channel", "brass_ch", "", json!({"level": -9, "pan": -0.15, "send1": -10, "hpf_on": "on", "hpf": 90, "y": 0.4}));
    s.chain("brass iron brass_ch");

    let wide: Vec<N> = chords(SEVEN, 0.6, &CHORDS.map(|c| &c[2..])).iter().map(|n| (n.0, n.1 + if n.1 < 60 { 12 } else { 0 }, n.2 + 0.2, n.3)).collect();
    s.clip("strings", "The first light", 64.0, 64.0, 0.0, &[(0.0, 74, 31.0, 0.4), (0.0, 70, 31.0, 0.35), (32.0, 73, 30.0, 0.45), (32.0, 69, 30.0, 0.4)]);
    s.clip("strings", "The river", RIVER, 224.0, 56.0, &wide);
    s.clip("strings", "Night", NIGHT, 128.0, 0.0, &chords(32.0, 0.5, &[&[62, 65, 69], &[62, 65, 70], &[62, 67, 70], &[61, 64, 69]]));
    s.clip("strings", "Seven lanterns", LIGHTS, HOME - LIGHTS, 0.0, &lit(&twice(&moved(&wide, 0.0, 12))));
    s.clip("strings", "Home", HOME, 96.0, 0.0, &chords(32.0, 0.35, &[&[65, 69, 74], &[65, 70, 74], &[66, 69, 74]]));
    let pulse: Vec<N> = ROOTS.iter().enumerate().flat_map(|(i, r)| [(0.0, 3.5, 0.9), (4.0, 3.5, 0.75), (8.0, 2.7, 0.85), (11.0, 2.7, 0.7)].map(|(at, len, vel)| (i as f32 * SEVEN + at, *r + if at == 11.0 { 19 } else { 12 }, len, vel))).collect();
    s.clip("lows", "The path", WALK + 8.0 * SEVEN, NIGHT - WALK - 8.0 * SEVEN, 56.0, &pulse);
    s.clip("lows", "Seven lanterns", LIGHTS, HOME - LIGHTS, 0.0, &lit(&twice(&pulse)));
    let call: Vec<N> = [(0.0, 50u8, 7.5), (8.0, 57, 5.5), (14.0, 58, 13.5), (28.0, 55, 7.5), (36.0, 62, 5.5), (42.0, 61, 7.5), (50.0, 57, 5.5)].iter().flat_map(|&(at, p, len)| [(at, p, len, 0.85), (at, p - 12, len, 0.7)]).collect();
    s.clip("brass", "Seven lanterns", LIGHTS + 56.0, 280.0, 0.0, &[moved(&call, 0.0, 0), moved(&call, 56.0, 0), moved(&call, 112.0, 0), moved(&call, 168.0, 2), moved(&call, 224.0, 2)].concat());
}

fn singers(s: &mut Song) {
    s.add("choir", "monks", "Monastery", json!({}));
    s.add("channel", "monks_ch", "", json!({"level": -1, "send2": -8, "hpf_on": "on", "hpf": 80, "y": -0.6, "z": 0.3}));
    s.chain("monks monks_ch");
    s.add("choir", "choir", "Women ah", json!({"instrument": "mixed", "release": 0.8}));
    s.add("channel", "choir_ch", "", json!({"level": -7.5, "send2": -9, "hpf_on": "on", "hpf": 180, "y": -0.3, "z": 0.7}));
    s.chain("choir choir_ch");
    s.add("choir", "alone", "Soprano", json!({}));
    s.add("channel", "alone_ch", "", json!({"level": -6, "send2": -7, "send3": -14, "hpf_on": "on", "hpf": 250, "z": 0.2}));
    s.chain("alone alone_ch");
    s.add("world", "organ", "Full organ", json!({}));
    s.add("channel", "organ_ch", "", json!({"level": -8.5, "send2": -10, "hpf_on": "on", "hpf": 45, "y": -1, "z": 0.8}));
    s.chain("organ organ_ch");

    s.clip("monks", "Night", NIGHT, 128.0, 0.0, &chords(32.0, 0.7, &[&[38, 45, 50], &[34, 46, 53], &[43, 46, 50], &[33, 45, 52]]));
    s.clip("choir", "Night", NIGHT + 64.0, 64.0, 0.0, &chords(32.0, 0.55, &[&[58, 62, 67, 70], &[57, 61, 64, 69]]));
    s.clip("alone", "Night", NIGHT, 128.0, 0.0, &[
        (4.0, 69, 6.0, 0.6), (10.0, 74, 10.0, 0.75), (20.0, 76, 4.0, 0.7), (24.0, 77, 8.0, 0.8), (32.0, 74, 12.0, 0.75), (46.0, 72, 4.0, 0.6), (50.0, 74, 12.0, 0.7),
        (66.0, 74, 6.0, 0.7), (72.0, 79, 12.0, 0.85), (84.0, 77, 4.0, 0.75), (88.0, 74, 8.0, 0.7), (96.0, 76, 16.0, 0.85), (112.0, 73, 12.0, 0.7),
    ]);
    let full = chords(SEVEN, 0.8, &[&[62, 65, 69, 74], &[62, 65, 70, 74], &[62, 67, 70, 74], &[61, 64, 69, 76]]);
    s.clip("choir", "Seven lanterns", LIGHTS + 112.0, 224.0, 0.0, &[twice(&full), moved(&twice(&full), 112.0, 2)].concat());
    let floor = chords(SEVEN, 0.8, &[&[38, 50, 57, 62], &[34, 46, 53, 62], &[31, 43, 55, 62], &[33, 45, 52, 61]]);
    s.clip("organ", "Night", NIGHT + 96.0, 32.0, 0.0, &chords(32.0, 0.5, &[&[33, 45, 52, 61]]));
    s.clip("organ", "Higher", HIGHER, 112.0, 0.0, &moved(&twice(&floor), 0.0, 2));
    s.clip("alone", "Higher", HIGHER, 112.0, 0.0, &moved(&SONG, 0.0, 2).iter().map(|&(at, p, len, vel)| (at, p, len, vel * 0.7)).collect::<Vec<_>>());
}

fn drums(s: &mut Song) {
    s.add("pads", "big", "Big room", json!({"p1_sound": "deep kick", "p1_decay": 1.6, "p1_pitch": 2, "room": 0.6}));
    s.add("space", "barn", "Drum room", json!({}));
    s.add("channel", "big_ch", "", json!({"level": 1, "send1": -16, "comp_on": "on", "comp_threshold": -16, "comp_ratio": 2.5, "lf": 1.5}));
    s.add("drum_bus", "big_skin", "Dry and near", json!({"tail": 0, "box_": -1, "clip": 5, "body": -2, "level": -2, "snap": 5}));
    s.chain("big barn big_skin big_ch");
    s.add("chance", "palms", "Human", json!({"velocity": 0.25}));
    s.add("pads", "little", "Small and dry", json!({}));
    s.add("channel", "little_ch", "", json!({"level": -3, "pan": 0.3, "send1": -12, "hpf_on": "on", "hpf": 150, "hf": 3, "y": 0.2, "z": 0.2}));
    s.wire("palms.notes>little.notes little.out>little_ch.in");
    s.add("mallets", "bells", "Cathedral bells", json!({}));
    s.add("channel", "bells_ch", "", json!({"level": -1, "send2": -10, "hpf_on": "on", "hpf": 120, "z": 0.9, "y": -0.4}));
    s.chain("bells bells_ch");

    let palm = [hits(48, 0.8, &[0.0, 8.0]), hits(48, 0.5, &[3.0, 6.0, 12.0]), hits(50, 0.5, &[4.0, 11.0]), (0..7).map(|k| (k as f32 * 2.0, 44, 0.5, if k % 2 == 0 { 0.5 } else { 0.3 })).collect()].concat();
    s.clip("little", "The path", WALK + 4.0 * SEVEN, NIGHT - WALK - 5.0 * SEVEN, SEVEN, &palm);
    s.clip("little", "Seven lanterns", LIGHTS, HOME - LIGHTS, SEVEN, &[palm.clone(), hits(51, 0.45, &[2.0, 9.0])].concat());
    let step = [hits(36, 0.9, &[0.0, 8.0]), hits(41, 0.6, &[4.0]), hits(43, 0.5, &[11.0, 12.0])].concat();
    s.clip("big", "The river", RIVER, 14.0 * SEVEN, SEVEN, &step);
    let up: Vec<N> = (0..28).map(|k| (k as f32, [41, 43, 45][k % 3], 0.5, 0.3 + 0.025 * k as f32)).collect();
    s.clip("big", "Turn", NIGHT - 2.0 * SEVEN, 2.0 * SEVEN, 0.0, &up);
    s.clip("big", "Far away", NIGHT + 64.0, 64.0, 32.0, &hits(36, 0.5, &[0.0, 3.0]));
    let march = [hits(36, 1.0, &[0.0, 4.0, 8.0]), hits(41, 0.8, &[2.0, 6.0]), hits(43, 0.7, &[10.0, 11.0]), hits(45, 0.75, &[12.0, 13.0]), hits(38, 0.7, &[8.0])].concat();
    s.clip("big", "Seven lanterns", LIGHTS, 15.0 * SEVEN, SEVEN, &march);
    s.clip("big", "Turn", HIGHER - SEVEN, SEVEN, 0.0, &moved(&up[14..], -14.0, 0));
    s.clip("big", "Higher", HIGHER, 7.0 * SEVEN, SEVEN, &march);
    s.clip("big", "Turn", HOME - SEVEN, SEVEN, 0.0, &moved(&up[14..], -14.0, 0));
    s.clip("big", "Home", HOME, 16.0, 0.0, &hits(36, 0.9, &[0.0]));
    for (at, vel) in [(LIGHTS, 0.8), (LIGHTS + 112.0, 0.9), (HIGHER, 1.0), (HOME, 0.9)] {
        s.clip("bells", "Lantern", at, 56.0, 0.0, &[(0.0, if at == HIGHER { 64 } else { 62 }, 30.0, vel), (28.0, if at == HIGHER { 69 } else { 67 }, 20.0, vel * 0.7)]);
    }
}

fn places(s: &mut Song) {
    s.add("space", "hall", "Orchestra", json!({"mix": 1, "low": 120}));
    s.add("space", "church", "Church", json!({"mix": 1, "low": 150}));
    s.add("skies", "shimmer", "Nobody comes back", json!({"mix": 1, "low_cut": 300, "damp": 9000}));
    s.wire("out.send1>hall.in hall.out>out.return1 out.send2>church.in church.out>out.return2 out.send3>shimmer.in shimmer.out>out.return3");
    s.set("out", json!({"format": "7.1.4", "comp_on": "on", "comp_threshold": -12, "comp_ratio": "2:1", "comp_attack": "10 ms", "comp_release": "0.6 s"}));
    s.color(2, "piano breath tinkle");
    s.color(5, "harp thumbs flute neck");
    s.color(8, "strings lows brass");
    s.color(11, "monks choir alone organ");
    s.color(1, "big little bells");
}

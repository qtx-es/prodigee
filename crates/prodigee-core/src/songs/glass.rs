//! 122 bpm, A minor. Hardly anybody plays here: a chord is held, and what is before each
//! instrument makes something of it.

use super::{N, Song, chords, hits, moved, row, times};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;
const FLOOR: f32 = 8.0 * BAR;
const LEAVES: f32 = 24.0 * BAR;
const VENTS: f32 = 40.0 * BAR;
const GROWS: f32 = 48.0 * BAR;
const NIGHT: f32 = 64.0 * BAR;
const BREAKS: f32 = 80.0 * BAR;
const AFTER: f32 = 104.0 * BAR;
const END: f32 = 116.0 * BAR;

/// A minor with its ninth, F, D minor and E minor: two bars each.
const CHORDS: [&[u8]; 4] = [&[57, 60, 64, 71], &[57, 60, 64, 65], &[57, 60, 62, 65], &[55, 59, 62, 64]];
const ROOTS: [u8; 4] = [33, 29, 38, 28];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.parts(122.0, &[(0.0, "Condensation"), (FLOOR, "The floor is warm"), (LEAVES, "Leaves"), (VENTS, "Somebody opens the vents"), (GROWS, "Everything grows"), (NIGHT, "Night inside"), (BREAKS, "Glass breaks"), (AFTER, "What is left")]);
    drums(&mut s);
    low(&mut s);
    minds(&mut s);
    wide(&mut s);
    s.places(&[
        ("skies", "cloud", "Dark matter", json!({"mix": 1, "low_cut": 250, "duck": 4})),
        ("skies", "gold", "Leaf of gold", json!({"mix": 1, "low_cut": 200})),
        ("echo", "climbs", "Up to the roof", json!({"mix": 1, "time": "1/8."})),
    ]);
    s.finish(json!({"glue": 0.35, "even": 0.3, "color": 0.2, "shine": 0.25, "mono": 120, "low": 0, "air": 2, "dense": 0.5, "gain": 2}));
    s.moves("out", "volume", &[(0.0, -1.0), (VENTS - 1.0, -0.5), (VENTS, -2.0), (GROWS, 0.0), (NIGHT, -2.0), (BREAKS, 0.0), (AFTER, -1.0), (END - 50.0, -2.0), (END - 1.0, -50.0)]);
    s.color(1, "drums tin");
    s.color(3, "bass under");
    s.color(7, "drip leaf stabs");
    s.color(10, "air cushions choir");
    s.color(5, "lead");
    s.done()
}

/// The parts that have a kick.
const DANCES: [(f32, f32, &str); 4] = [(FLOOR, 16.0, "The floor is warm"), (LEAVES, 16.0, "Leaves"), (GROWS, 16.0, "Everything grows"), (BREAKS, 24.0, "Glass breaks")];

fn drums(s: &mut Song) {
    s.add("drums", "drums", "", json!({"kick_decay": 0.55, "kick_level": 0, "clap_level": -5, "snare_level": -7, "hat_level": -8, "open_level": -8, "crash_level": -9, "crash_decay": 2.2}));
    s.add("drum_bus", "drums_bus", "Harder", json!({"mix": 0.6}));
    s.add("channel", "drums_ch", "", json!({"level": -5, "send2": -34}));
    s.chain("drums drums_bus drums_ch");
    let four = hits(36, 1.0, &[0.0, 4.0, 8.0, 12.0]);
    let off = hits(46, 0.7, &[2.0, 6.0, 10.0, 14.0]);
    let ticks = row(42, "-o.o-o.o-o.o-o.x");
    let clap = hits(39, 0.8, &[4.0, 12.0]);
    let bare = [four.clone(), ticks.clone()].concat();
    let full = [four.clone(), ticks.clone(), off.clone(), clap.clone()].concat();
    for (at, bars, name) in DANCES {
        let first = if at == FLOOR { &bare } else { &full };
        let half = (bars / 2.0) as usize;
        // each half ends in a bar where the kick leaves
        let turn = |x: f32| [hits(36, 1.0, &[0.0, 4.0]), clap.clone(), row(38, "........o.ox.xXX"), row(42, "-o.o-o.o........")].concat().into_iter().map(move |(a, p, l, v)| (a + x, p, l, v)).collect::<Vec<_>>();
        let part = |what: &[N]| [times(half - 1, BAR, what), turn((half - 1) as f32 * BAR)].concat();
        s.clip("drums", name, at, half as f32 * BAR, 0.0, &[part(first), vec![(0.0, 49, 8.0, 0.8)]].concat());
        s.clip("drums", name, at + half as f32 * BAR, half as f32 * BAR, 0.0, &[part(&full), vec![(0.0, 49, 8.0, 0.6)]].concat());
    }
    let roll: Vec<N> = (0..64).map(|i| i as f32 * 0.5).filter(|x| *x < 16.0 && x.fract() == 0.0 || *x >= 16.0).map(|x| (x, 38, 0.5, 0.15 + 0.02 * x)).collect();
    s.clip("drums", "A roll", GROWS - 32.0, 2.0 * BAR, 0.0, &roll);
    s.clip("drums", "A roll", BREAKS - 32.0, 2.0 * BAR, 0.0, &[roll, hits(36, 0.7, &[0.0, 4.0, 8.0, 12.0])].concat());
    s.clip("drums", "What is left", AFTER, 8.0 * BAR, BAR, &bare);

    // small things of metal, that get bored and change; a filter gallops over them
    s.add("mutator", "bored", "A drummer who is bored", json!({"change": 0.35, "long": "1 bar"}));
    s.add("drums_808", "tin", "Short and dry", json!({}));
    s.add("curves", "tin_gallops", "Filter gallop", json!({"mix": 0.5}));
    s.add("ladders", "tin_wide", "Wide without a chorus", json!({}));
    s.add("channel", "tin_ch", "", json!({"level": -4, "pan": 0.2, "send1": -20, "send3": -18, "hpf_on": "on", "hpf": 250}));
    s.wire("bored.notes>tin.notes");
    s.chain("tin tin_gallops tin_wide tin_ch");
    let tin = [row(70, "x..x..x.x..x..x."), row(75, "...x......x....."), row(63, "......o..o....o."), row(56, "..............o.")].concat();
    s.clip("tin", "Leaves", LEAVES, 16.0 * BAR, BAR, &tin);
    s.clip("tin", "Everything grows", GROWS, 16.0 * BAR, BAR, &tin);
    s.clip("tin", "Night inside", NIGHT + 64.0, 10.0 * BAR, BAR, &tin);
    s.clip("tin", "Glass breaks", BREAKS, 28.0 * BAR, BAR, &tin);
}

fn low(s: &mut Song) {
    // only a chord is held: the line is made by what is before it
    s.add("low_line", "line", "Night drive", json!({"plays": "while a key is held", "key": "A", "scale": "minor", "style": "octaves", "busy": 0.75, "jump": 0.2, "pass": 0.25, "low": 28, "fill": "8 bars", "gate": 0.45}));
    s.add("basil", "bass", "Plucked root", json!({"level": 5}));
    s.add("weather", "bass_rain", "Each one with its rain", json!({"mix": 0.3}));
    s.add("pump", "bass_pump", "Follows the kick", json!({"amount": 0.85}));
    s.add("channel", "bass_ch", "", json!({"level": 9, "width": 0.4}));
    s.wire("line.notes>bass.notes drums.kick>bass_pump.sidechain");
    s.chain("bass bass_rain bass_pump bass_ch");
    let held: Vec<N> = CHORDS.iter().zip(ROOTS).enumerate().flat_map(|(i, (c, r))| [r, c[1], c[2]].map(|p| (i as f32 * 32.0, p, 31.5, 0.8))).collect();
    for (at, bars, name) in DANCES {
        s.clip("bass", name, at, bars * BAR, 128.0, &held);
    }
    s.moves("line", "busy", &[(0.0, 0.45), (LEAVES, 0.7), (GROWS, 0.85), (BREAKS, 0.8), (BREAKS + 128.0, 0.95)]);
    s.moves("bass", "f1_freq", &[(FLOOR, 180.0), (LEAVES, 700.0), (VENTS - 1.0, 1400.0), (GROWS, 600.0), (NIGHT - 1.0, 2200.0), (BREAKS, 700.0), (AFTER, 3200.0)]);
    s.add("donna", "under", "", json!({"circuit": "digital", "wave1": "sine", "level2": 0, "level1": 1, "filter": "off", "mode": "mono", "a_release": 0.06, "v_amp": 0.2, "level": 0}));
    s.add("pump", "under_pump", "Follows the kick", json!({"amount": 0.95}));
    s.add("channel", "under_ch", "", json!({"level": -1, "width": 0}));
    s.wire("drums.kick>under_pump.sidechain");
    s.chain("under under_pump under_ch");
    let root: Vec<N> = ROOTS.iter().enumerate().map(|(i, r)| (i as f32 * 32.0, if *r < 33 { *r } else { r - 12 }, 31.0, 0.9)).map(|(x, r, l, v)| (x, if r < 28 { r + 12 } else { r }, l, v)).collect();
    for at in [GROWS, BREAKS] {
        s.clip("under", "Under everything", at, if at == BREAKS { 24.0 * BAR } else { 16.0 * BAR }, 128.0, &root);
    }
}

fn minds(s: &mut Song) {
    // four that think at once, each one at its own pace, with the notes that are held
    s.add("four_minds", "minds", "Wheels of a clock", json!({"plays": "while a key is held", "key": "A", "scale": "minor", "held": "on", "m1_low": 64, "m2_low": 76, "m3_low": 57, "m4_low": 69}));
    s.add("basil", "drip", "Glass garden", json!({}));
    s.add("ladders", "drip_climbs", "Stairs of crystal", json!({"mix": 0.25}));
    s.add("pump", "drip_pump", "Follows the kick", json!({"amount": 0.5}));
    s.add("channel", "drip_ch", "", json!({"level": -4, "send1": -14, "send3": -16, "hpf_on": "on", "hpf": 180}));
    s.wire("minds.notes>drip.notes drums.kick>drip_pump.sidechain");
    s.chain("drip drip_climbs drip_pump drip_ch");
    let held = chords(32.0, 0.7, &CHORDS);
    s.clip("drip", "Condensation", 0.0, VENTS, 128.0, &held);
    s.clip("drip", "Everything grows", GROWS, 16.0 * BAR, 128.0, &held);
    s.clip("drip", "Night inside", NIGHT, 16.0 * BAR, 128.0, &held);
    s.clip("drip", "Glass breaks", BREAKS, 32.0 * BAR, 128.0, &held);
    s.moves("minds", "m1_chance", &[(0.0, 0.25), (FLOOR, 0.7), (LEAVES, 1.0), (NIGHT, 0.4), (BREAKS, 1.0), (AFTER, 0.6), (END - BAR, 0.1)]);
    s.moves("minds", "m4_chance", &[(0.0, 0.0), (LEAVES, 0.5), (GROWS, 1.0), (NIGHT, 0.2), (BREAKS, 1.0), (AFTER, 0.2)]);
    s.moves("drip", "f1_freq", &[(0.0, 500.0), (FLOOR, 1100.0), (LEAVES, 2400.0), (VENTS, 4000.0), (GROWS, 1800.0), (NIGHT, 900.0), (BREAKS, 3500.0), (AFTER, 1500.0), (END, 400.0)]);

    // one bar that repeats, and in each turn it is a bit less the same
    s.add("mutator", "forgets", "It slowly forgets", json!({"key": "A", "scale": "minor", "change": 0.3, "back": "8 turns"}));
    s.add("basil", "leaf", "Insects in the pot", json!({"level": 3}));
    s.add("curves", "leaf_cut", "Pump and air", json!({"mix": 0.6}));
    s.add("channel", "leaf_ch", "", json!({"level": 3, "pan": -0.3, "send1": -18, "send3": -12, "hpf_on": "on", "hpf": 300}));
    s.wire("forgets.notes>leaf.notes");
    s.chain("leaf leaf_cut leaf_ch");
    let leaf: Vec<N> = CHORDS.iter().enumerate().flat_map(|(i, c)| (0..2).flat_map(move |b| [(0.0, 0usize), (3.0, 2), (6.0, 1), (8.0, 3), (11.0, 2), (14.0, 1)].map(|(x, k)| (i as f32 * 32.0 + b as f32 * BAR + x, c[k] + 12, 1.4, if x == 0.0 { 0.9 } else { 0.65 })))).collect();
    s.clip("leaf", "Leaves", LEAVES, 16.0 * BAR, 128.0, &leaf);
    s.clip("leaf", "Everything grows", GROWS, 16.0 * BAR, 128.0, &leaf);
    s.clip("leaf", "Glass breaks", BREAKS, 24.0 * BAR, 128.0, &leaf);

    // whole chords cut in steps
    s.add("stacked", "stairs", "Three stairs", json!({"plays": "while a key is held", "key": "C", "scale": "major", "low": 57, "gate": 0.55}));
    s.add("steeple", "stabs", "Stabs", json!({}));
    s.add("exciter", "stabs_air", "Strings of steel", json!({"air": 0.2}));
    s.add("pump", "stabs_pump", "Follows the kick", json!({"amount": 0.7}));
    s.add("channel", "stabs_ch", "", json!({"level": 1, "send1": -16, "send2": -20, "hpf_on": "on", "hpf": 200}));
    s.wire("stairs.notes>stabs.notes drums.kick>stabs_pump.sidechain");
    s.chain("stabs stabs_air stabs_pump stabs_ch");
    // the key that is held says how far from C it moves: the chords keep to A minor
    let keys: Vec<N> = vec![(0.0, 60, 127.5, 0.8)];
    s.clip("stabs", "Everything grows", GROWS, 16.0 * BAR, 128.0, &keys);
    s.clip("stabs", "Glass breaks", BREAKS, 24.0 * BAR, 128.0, &keys);
    s.moves("stabs", "cutoff", &[(GROWS, 900.0), (NIGHT - 1.0, 7000.0), (BREAKS, 2500.0), (BREAKS + 256.0, 11000.0)]);
}

fn wide(s: &mut Song) {
    // 256 sines, that open as slowly as a flower
    s.add("lightyear", "air", "First light", json!({"level": -6}));
    s.add("pump", "air_pump", "Follows the kick", json!({"amount": 0.75}));
    s.add("channel", "air_ch", "", json!({"level": -5, "send1": -16, "hpf_on": "on", "hpf": 140}));
    s.wire("drums.kick>air_pump.sidechain");
    s.chain("air air_pump air_ch");
    let held = chords(32.0, 0.6, &CHORDS);
    s.clip("air", "Condensation", 0.0, LEAVES, 128.0, &held);
    s.clip("air", "Somebody opens the vents", VENTS, 24.0 * BAR, 128.0, &held);
    s.clip("air", "Night inside", NIGHT, 52.0 * BAR, 128.0, &held);
    s.moves("air", "cutoff", &[(0.0, 300.0), (FLOOR, 1500.0), (LEAVES, 900.0), (VENTS, 700.0), (GROWS - 1.0, 9000.0), (GROWS, 2200.0), (NIGHT, 600.0), (BREAKS - 1.0, 9000.0), (BREAKS, 2600.0), (AFTER, 3000.0), (END, 250.0)]);
    s.moves("air", "mix", &[(0.0, 0.1), (LEAVES, 0.5), (VENTS, 0.2), (GROWS, 0.9), (NIGHT, 0.0), (BREAKS, 1.0), (AFTER, 0.5), (END, 0.0)]);

    // eight small synths that ask and answer
    s.add("progress", "row", "Rain on the window", json!({"plays": "while a key is held", "c1": "I", "c2": "VI", "c3": "IV", "c4": "V", "c1_long": 8, "c2_long": 8, "c3_long": 8, "c4_long": 8, "hand": "slow roll", "middle": 64}));
    s.add("plush", "cushions", "They answer each other", json!({}));
    s.add("merry", "cushions_turn", "Slow, for chords", json!({"mix": 0.4}));
    s.add("channel", "cushions_ch", "", json!({"level": 6, "send1": -14, "send2": -16, "hpf_on": "on", "hpf": 180}));
    s.wire("row.notes>cushions.notes");
    s.chain("cushions cushions_turn cushions_ch");
    for (at, bars, name) in [(VENTS, 8.0, "Somebody opens the vents"), (NIGHT, 16.0, "Night inside"), (BREAKS + 128.0, 16.0, "Glass breaks")] {
        s.clip("cushions", name, at, bars * BAR, 0.0, &[(0.0, 57, bars * BAR - 0.5, 0.75)]);
    }

    s.add("crossroads", "choir", "Choir of machines", json!({}));
    s.add("channel", "choir_ch", "", json!({"level": -8, "send1": -12, "hpf_on": "on", "hpf": 220}));
    s.chain("choir choir_ch");
    s.clip("choir", "Night inside", NIGHT + 128.0, 8.0 * BAR, 0.0, &chords(32.0, 0.7, &CHORDS));
    s.clip("choir", "Glass breaks", BREAKS + 128.0, 16.0 * BAR, 128.0, &chords(32.0, 0.6, &CHORDS));
    s.moves("choir", "x", &[(NIGHT + 128.0, 0.0), (BREAKS, 1.0), (BREAKS + 128.0, 0.2), (AFTER, 0.9)]);
    s.moves("choir", "y", &[(NIGHT + 128.0, 0.1), (BREAKS, 0.8), (AFTER, 0.3)]);

    // and one line that a hand did play
    s.add("donna", "lead", "High C", json!({"glide": 0.05}));
    s.add("heater", "lead_hot", "Lukewarm", json!({}));
    s.add("echo", "lead_echo", "The first digital one", json!({"time": "1/8.", "mix": 0.25}));
    s.add("channel", "lead_ch", "", json!({"level": -8, "pan": 0.1, "send1": -16, "send2": -14, "hpf_on": "on", "hpf": 200}));
    s.chain("lead lead_hot lead_echo lead_ch");
    let lead: Vec<N> = vec![
        (0.0, 76, 5.8, 0.8), (6.0, 74, 1.8, 0.65), (8.0, 72, 7.5, 0.75), (16.0, 71, 11.5, 0.8), (28.0, 72, 1.8, 0.6), (30.0, 74, 1.8, 0.65),
        (32.0, 76, 9.8, 0.85), (42.0, 77, 5.5, 0.8), (48.0, 72, 14.0, 0.75),
        (64.0, 74, 5.8, 0.8), (70.0, 76, 1.8, 0.7), (72.0, 77, 7.5, 0.85), (80.0, 81, 11.5, 0.95), (92.0, 79, 1.8, 0.7), (94.0, 77, 1.8, 0.7),
        (96.0, 79, 9.8, 0.9), (106.0, 76, 5.5, 0.75), (112.0, 71, 14.0, 0.75),
    ];
    s.clip("lead", "A hand", NIGHT + 128.0, 8.0 * BAR, 0.0, &super::softer(&lead, 0.7));
    s.clip("lead", "A hand", BREAKS + 128.0, 8.0 * BAR, 0.0, &lead);
    s.clip("lead", "A hand", BREAKS + 256.0, 8.0 * BAR, 0.0, &[lead.clone(), moved(&lead, 0.0, -12)].concat());
    s.moves("lead_ch", "level", &[(NIGHT, -12.0), (BREAKS + 127.0, -12.0), (BREAKS + 128.0, -8.0)]);
}

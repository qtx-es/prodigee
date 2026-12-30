//! 160 bpm, A minor. It is a console with four sounds, two pulses, a triangle and noise,
//! small and dry, until what it plays does not fit in it any more.

use super::{N, Song, by_hand, chords, moved, row, times};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;
const ONE: f32 = 4.0 * BAR;
const TWO: f32 = 12.0 * BAR;
const HIGH: f32 = 20.0 * BAR;
const CASTLE: f32 = 28.0 * BAR;
const COMING: f32 = 36.0 * BAR;
const BREAKS: f32 = 40.0 * BAR;
const DUEL: f32 = 56.0 * BAR;
const HIGHER: f32 = 64.0 * BAR;
const OVER: f32 = 80.0 * BAR;
const END: f32 = 86.0 * BAR;

/// The level: A minor, F, C, G, D minor, A minor, B flat and E, a bar each.
const LEVEL: [&[u8]; 8] = [&[57, 60, 64], &[57, 60, 65], &[55, 60, 64], &[55, 59, 62], &[57, 62, 65], &[57, 60, 64], &[58, 62, 65], &[56, 59, 64]];
const LEVEL_ROOTS: [u8; 8] = [45, 41, 48, 47, 50, 45, 46, 40];
/// What opens: F, G, E over G sharp, A minor, D minor, G, C and E.
const OPEN: [&[u8]; 8] = [&[57, 60, 65], &[59, 62, 67], &[56, 59, 64], &[57, 60, 64], &[57, 62, 65], &[59, 62, 67], &[60, 64, 67], &[59, 62, 68]];
const OPEN_ROOTS: [u8; 8] = [41, 43, 44, 45, 50, 43, 48, 40];
/// Under the castle: two bars each.
const DARK: [&[u8]; 4] = [&[57, 60, 64], &[58, 62, 65], &[53, 57, 62], &[56, 59, 64]];
const DARK_ROOTS: [u8; 4] = [45, 46, 38, 40];

/// It runs and jumps: who hears it once knows it.
const RUN: &[N] = &[
    (0.0, 69, 1.8, 0.9), (2.0, 72, 1.8, 0.85), (4.0, 76, 2.8, 0.9), (7.0, 81, 2.8, 1.0), (10.0, 79, 1.8, 0.85), (12.0, 76, 3.8, 0.9),
    (16.0, 77, 2.8, 0.95), (19.0, 76, 2.8, 0.85), (22.0, 72, 1.8, 0.85), (24.0, 74, 1.8, 0.85), (26.0, 72, 1.8, 0.85), (28.0, 69, 3.8, 0.9),
    (32.0, 67, 1.8, 0.9), (34.0, 72, 1.8, 0.85), (36.0, 76, 2.8, 0.9), (39.0, 79, 2.8, 1.0), (42.0, 77, 1.8, 0.85), (44.0, 76, 3.8, 0.9),
    (48.0, 74, 2.8, 0.95), (51.0, 72, 2.8, 0.85), (54.0, 71, 1.8, 0.85), (56.0, 67, 1.8, 0.85), (58.0, 71, 1.8, 0.85), (60.0, 74, 3.8, 0.9),
    (64.0, 77, 1.8, 0.9), (66.0, 81, 1.8, 0.9), (68.0, 86, 2.8, 1.0), (71.0, 84, 2.8, 0.95), (74.0, 81, 1.8, 0.85), (76.0, 77, 3.8, 0.9),
    (80.0, 76, 2.8, 0.9), (83.0, 81, 2.8, 0.95), (86.0, 84, 1.8, 0.95), (88.0, 83, 1.8, 0.9), (90.0, 81, 1.8, 0.85), (92.0, 76, 3.8, 0.9),
    (96.0, 77, 2.8, 0.9), (99.0, 82, 2.8, 0.95), (102.0, 86, 3.8, 1.0), (106.0, 84, 1.8, 0.9), (108.0, 82, 3.8, 0.9),
    (112.0, 83, 2.8, 0.95), (115.0, 80, 2.8, 0.9), (118.0, 76, 1.8, 0.85), (120.0, 80, 0.9, 0.85), (121.0, 83, 0.9, 0.9), (122.0, 88, 5.8, 1.0),
];
/// And what it sings when it gets out.
const FLY: &[N] = &[
    (0.0, 84, 5.8, 1.0), (6.0, 81, 1.8, 0.85), (8.0, 84, 3.8, 0.9), (12.0, 86, 3.8, 0.95),
    (16.0, 83, 5.8, 1.0), (22.0, 79, 1.8, 0.85), (24.0, 83, 3.8, 0.9), (28.0, 86, 3.8, 0.95),
    (32.0, 88, 5.8, 1.0), (38.0, 86, 1.8, 0.85), (40.0, 83, 3.8, 0.9), (44.0, 80, 3.8, 0.9),
    (48.0, 81, 7.8, 1.0), (56.0, 76, 1.8, 0.8), (58.0, 79, 1.8, 0.85), (60.0, 81, 1.8, 0.9), (62.0, 83, 1.8, 0.95),
    (64.0, 86, 5.8, 1.0), (70.0, 84, 1.8, 0.85), (72.0, 81, 3.8, 0.9), (76.0, 77, 3.8, 0.9),
    (80.0, 79, 2.8, 0.9), (83.0, 83, 2.8, 0.9), (86.0, 86, 3.8, 0.95), (90.0, 88, 1.8, 0.95), (92.0, 89, 1.8, 1.0), (94.0, 88, 1.8, 0.95),
    (96.0, 88, 5.8, 1.0), (102.0, 84, 1.8, 0.85), (104.0, 79, 3.8, 0.9), (108.0, 84, 3.8, 0.95),
    (112.0, 83, 3.8, 0.95), (116.0, 80, 3.8, 0.9), (120.0, 76, 0.9, 0.85), (121.0, 80, 0.9, 0.88), (122.0, 83, 0.9, 0.9), (123.0, 86, 0.9, 0.95), (124.0, 88, 1.8, 1.0), (126.0, 86, 0.9, 0.9), (127.0, 83, 0.9, 0.9),
];

/// A chord with one voice, as when there are no more: its notes one after another, too
/// fast to be told apart.
fn spin(each: f32, vel: f32, all: &[&[u8]]) -> Vec<N> {
    all.iter().enumerate().flat_map(|(i, c)| (0..(each * 2.0) as usize).map(move |k| (i as f32 * each + k as f32 * 0.5, c[k % c.len()] + if k % 6 > 2 { 12 } else { 0 }, 0.5, vel))).collect()
}

/// The voice under a melody: the note of the chord that is a third or more below.
fn under(tune: &[N], all: &[&[u8]]) -> Vec<N> {
    tune.iter().map(|&(x, p, l, v)| {
        let chord = all[(x / BAR) as usize % all.len()];
        let low = (40..=p - 3).rev().find(|q| chord.iter().any(|c| c % 12 == q % 12)).unwrap_or(p);
        (x, low, l, v * 0.85)
    }).collect()
}

/// Eighths that jump an octave.
fn hop(each: f32, roots: &[u8]) -> Vec<N> {
    roots.iter().enumerate().flat_map(|(i, r)| (0..(each / 2.0) as usize).map(move |k| (i as f32 * each + k as f32 * 2.0, r + [0u8, 12, 0, 12, 0, 12, 7, 12][k % 8], 1.6, 1.0))).collect()
}

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.parts(160.0, &[(0.0, "Press start"), (ONE, "Level one"), (TWO, "Two players"), (HIGH, "Extra life"), (CASTLE, "Under the castle"), (COMING, "It is coming"), (BREAKS, "It does not fit"), (DUEL, "The machine and the hand"), (HIGHER, "Higher"), (OVER, "Continue?")]);
    console(&mut s);
    band(&mut s);
    wide(&mut s);
    s.places(&[
        ("skies", "room", "At three meters", json!({"mix": 1})),
        ("skies", "hall", "Sheet of steel", json!({"mix": 1, "low_cut": 280})),
        ("echo", "back", "Worn tape", json!({"mix": 1, "time": "1/8.", "back": 0.35})),
    ]);
    s.finish(json!({"glue": 0.35, "even": 0.3, "color": 0.2, "shine": 0.15, "mono": 110, "dense": 0.4, "gain": 2}));
    s.moves("out", "volume", &[(0.0, -1.5), (COMING, -1.5), (BREAKS - 1.0, -3.0), (BREAKS, 0.0), (END, 0.0)]);
    s.color(10, "lead second spin");
    s.color(3, "triangle bass");
    s.color(1, "noise drums");
    s.color(5, "left right solo");
    s.color(7, "saws big strings");
    s.color(13, "riser boom");
    s.done()
}

/// The four sounds of the machine, and nothing else.
fn console(s: &mut Song) {
    let pulse = |width: f32| json!({"circuit": "digital", "wave1": "pulse", "level1": 1, "level2": 0, "level3": 0, "width": width, "filter": "off", "mode": "mono", "nerves": 0, "a_attack": 0.001, "a_decay": 0.35, "a_sustain": 0.55, "a_release": 0.02, "v_amp": 0.5, "rate1": 6.5, "late1": 0.22, "pitch1": 0.12, "level": 0});
    for (id, width, level, pan) in [("lead", 0.25, -7.0, 0.0), ("second", 0.5, -12.0, 0.12), ("spin", 0.125, -13.0, -0.12)] {
        s.add("donna", id, "", pulse(width));
        s.add("channel", &format!("{id}_ch"), "", json!({"level": level, "pan": pan, "send1": -40, "hpf_on": "on", "hpf": 120}));
        s.chain(&format!("{id} {id}_ch"));
    }
    // the machine has steps, and so has its triangle
    s.add("donna", "triangle", "", json!({"circuit": "digital", "wave1": "triangle", "level1": 1, "level2": 0, "level3": 0, "filter": "off", "mode": "mono", "nerves": 0, "a_attack": 0.001, "a_sustain": 1, "a_release": 0.01, "v_amp": 0, "level": 0}));
    s.add("drive", "triangle_steps", "", json!({"shape": "crush", "drive": 14, "tone": 14000, "level": -6}));
    s.add("channel", "triangle_ch", "", json!({"level": -0.5, "width": 0}));
    s.chain("triangle triangle_steps triangle_ch");
    s.add("drums", "noise", "", json!({"kick_decay": 0.35, "kick_tune": 2, "snare_decay": 0.7, "snare_level": -3, "hat_level": 5, "open_level": 1, "crash_level": -8, "clap_level": -60}));
    s.add("drive", "noise_steps", "", json!({"shape": "crush", "drive": 16, "tone": 12000, "level": -6}));
    s.add("channel", "noise_ch", "", json!({"level": -6, "width": 0}));
    s.chain("noise noise_steps noise_ch");

    // a coin that nobody saw before, and it wakes up
    s.clip("lead", "Press start", 0.0, ONE, 0.0, &[(0.0, 76, 0.6, 0.9), (0.7, 81, 0.6, 0.9), (1.4, 85, 0.6, 0.9), (2.1, 90, 6.0, 1.0), (48.0, 76, 1.8, 0.8), (50.0, 77, 1.8, 0.82), (52.0, 79, 1.8, 0.85), (54.0, 80, 1.8, 0.9), (56.0, 83, 1.8, 0.92), (58.0, 80, 1.8, 0.92), (60.0, 83, 1.8, 0.95), (62.0, 88, 1.8, 1.0)]);
    s.clip("spin", "Press start", 0.5 * BAR, 3.5 * BAR, 0.0, &spin(BAR, 0.8, &[LEVEL[0], LEVEL[0], LEVEL[6], LEVEL[7]]).into_iter().map(|(x, p, l, v)| (x - 8.0, p, l, v * (0.5 + x / 128.0))).filter(|n| n.0 >= 0.0).collect::<Vec<_>>());
    s.clip("triangle", "Press start", 2.0 * BAR, 2.0 * BAR, 0.0, &hop(BAR, &[46, 40]));

    let echo: Vec<N> = RUN.iter().map(|&(x, p, l, v)| (x + 3.0, p, l, v * 0.5)).filter(|n| n.0 < 128.0).collect();
    let run_low = under(RUN, &LEVEL);
    for (at, name, second) in [(ONE, "Level one", &echo), (TWO, "Two players", &run_low)] {
        s.clip("lead", name, at, 8.0 * BAR, 0.0, RUN);
        s.clip("second", name, at, 8.0 * BAR, 0.0, second);
        s.clip("spin", name, at, 8.0 * BAR, 0.0, &spin(BAR, 0.8, &LEVEL));
        s.clip("triangle", name, at, 8.0 * BAR, 0.0, &hop(BAR, &LEVEL_ROOTS));
    }
    let fly_low = under(FLY, &OPEN);
    for (at, up, name) in [(HIGH, 0, "Extra life"), (BREAKS, 0, "It does not fit"), (BREAKS + 128.0, 0, "It does not fit"), (HIGHER, 2, "Higher"), (HIGHER + 128.0, 2, "Higher")] {
        s.clip("lead", name, at, 8.0 * BAR, 0.0, &moved(FLY, 0.0, up));
        s.clip("second", name, at, 8.0 * BAR, 0.0, &moved(&fly_low, 0.0, up));
        s.clip("spin", name, at, 8.0 * BAR, 0.0, &moved(&spin(BAR, 0.8, &OPEN), 0.0, up));
        if at == HIGH {
            s.clip("triangle", name, at, 8.0 * BAR, 0.0, &hop(BAR, &OPEN_ROOTS));
        }
    }
    // down there it is slow, and each drop comes back
    let drops: Vec<N> = DARK.iter().enumerate().flat_map(|(i, c)| [(0.0, 0usize, 12), (3.0, 1, 12), (6.0, 2, 12), (12.0, 1, 12), (16.0, 0, 24), (19.0, 2, 12), (22.0, 1, 12), (28.0, 2, 0)].map(|(x, n, up)| (i as f32 * 32.0 + x, c[n] + up, 2.4, 0.75))).collect();
    s.clip("second", "Under the castle", CASTLE, 8.0 * BAR, 0.0, &drops);
    s.clip("triangle", "Under the castle", CASTLE, 8.0 * BAR, 0.0, &DARK_ROOTS.iter().enumerate().flat_map(|(i, r)| [(0.0, 0, 5.0), (6.0, 0, 1.6), (8.0, 1, 5.0), (16.0, 0, 5.0), (22.0, 7, 1.6), (24.0, 0, 6.0)].map(|(x, up, l)| (i as f32 * 32.0 + x, r + up, l, 1.0))).collect::<Vec<_>>());
    // something that it heard before, very low
    s.clip("lead", "Under the castle", CASTLE + 64.0, 4.0 * BAR, 0.0, &[(0.0, 74, 11.0, 0.6), (12.0, 72, 3.6, 0.5), (16.0, 69, 12.0, 0.6), (32.0, 71, 11.0, 0.65), (44.0, 74, 3.6, 0.6), (48.0, 76, 15.0, 0.7)]);
    s.clip("spin", "It is coming", COMING, 60.0, 0.0, &spin(BAR, 0.8, &[&[56, 59, 62], &[59, 62, 65], &[62, 65, 68], &[65, 68, 71]]).into_iter().filter(|n| n.0 < 60.0).map(|(x, p, l, v)| (x, p, l, v * (0.4 + x / 100.0))).collect::<Vec<_>>());
    s.clip("triangle", "It is coming", COMING, 60.0, 0.0, &(0..30).map(|k| (k as f32 * 2.0, 40, 1.4, 1.0)).collect::<Vec<_>>());
    // it answers the guitar, two bars each, and the end is of both
    let turn = |from: f32, to: f32| -> Vec<N> { RUN.iter().copied().filter(|n| (from..to).contains(&n.0)).collect() };
    s.clip("lead", "It answers", DUEL, 8.0 * BAR, 0.0, &[
        (0..32).map(|k| (32.0 + k as f32, [67u8, 72, 76, 79, 84, 79, 76, 72, 67, 72, 76, 79, 84, 88, 84, 79, 67, 71, 74, 79, 83, 79, 74, 71, 74, 79, 83, 86, 91, 86, 83, 79][k], 0.8, if k % 4 == 0 { 1.0 } else { 0.8 })).collect(),
        turn(96.0, 112.0), vec![(112.0, 85, 2.8, 1.0), (115.0, 82, 2.8, 0.9), (118.0, 78, 1.8, 0.9), (120.0, 82, 0.9, 0.9), (121.0, 85, 0.9, 0.95), (122.0, 90, 5.8, 1.0)],
    ].concat());
    s.clip("spin", "The machine and the hand", DUEL, 7.0 * BAR, 0.0, &spin(BAR, 0.7, &LEVEL[..7]));
    // and when all of them left it is still on
    s.clip("lead", "Continue?", OVER, 6.0 * BAR, 0.0, &[(0.0, 83, 14.0, 1.0), (32.0, 83, 3.8, 0.8), (36.0, 78, 3.8, 0.75), (40.0, 81, 3.8, 0.75), (44.0, 79, 3.8, 0.7), (48.0, 78, 5.8, 0.7), (56.0, 76, 3.8, 0.65), (60.0, 74, 3.8, 0.6), (64.0, 75, 0.6, 0.8), (64.7, 78, 0.6, 0.8), (65.4, 83, 0.6, 0.85), (66.1, 87, 9.0, 0.9)]);
    s.clip("triangle", "Continue?", OVER, 5.0 * BAR, 0.0, &[(0.0, 47, 14.0, 1.0), (32.0, 43, 14.0, 1.0), (48.0, 42, 14.0, 1.0), (64.0, 47, 10.0, 1.0)]);
    s.moves("lead", "width", &[(0.0, 0.25), (TWO - 0.1, 0.25), (TWO, 0.5), (HIGH - 0.1, 0.5), (HIGH, 0.25), (CASTLE - 0.1, 0.25), (CASTLE, 0.125), (COMING, 0.125), (BREAKS, 0.25), (DUEL + 32.0, 0.125), (DUEL + 63.0, 0.5), (HIGHER, 0.25), (OVER, 0.25), (END, 0.5)]);

    // small and in the middle, and then on both sides
    for (id, side) in [("second", 0.75), ("spin", -0.75)] {
        s.turns(&format!("{id}_ch"), "pan", &[(0.0, side * 0.12), (BREAKS, side), (OVER, 0.0)]);
    }
    s.turns("lead_ch", "send2", &[(0.0, -60.0), (CASTLE, -14.0), (COMING, -30.0), (BREAKS, -20.0), (OVER + 32.0, -60.0)]);
    s.turns("lead_ch", "send3", &[(0.0, -60.0), (CASTLE, -12.0), (COMING, -60.0), (BREAKS, -22.0), (OVER + 32.0, -60.0)]);
    s.turns("second_ch", "send3", &[(0.0, -60.0), (CASTLE, -8.0), (COMING, -60.0)]);
    s.turns("second_ch", "send2", &[(0.0, -60.0), (CASTLE, -10.0), (COMING, -60.0), (BREAKS, -24.0), (OVER, -60.0)]);

    let run = [row(36, "X.....X.X....... X.....X.X..X...."), row(38, "....X.......X... ....X.......X..x"), row(42, "x.xxx.xxx.xxx.xx x.xxx.xxx.xxx.x.")].concat();
    let fast = [row(36, "X...X...X...X... X...X...X...X.X."), row(38, "....X.......X... ....X.......X.xx"), row(46, "..X...X...X...X. ..X...X...X...X.")].concat();
    let fill = row(38, "x.xxx.xxX.X.XXXX");
    let part = |what: &[N]| -> Vec<N> { [times(4, 32.0, what).into_iter().filter(|n| n.0 < 120.0).collect(), moved(&fill, 112.0, 0).into_iter().filter(|n| n.0 >= 120.0).collect(), vec![(0.0, 49, 4.0, 0.8)]].concat() };
    s.clip("noise", "Press start", BAR, 3.0 * BAR, 0.0, &[times(2, BAR, &row(42, "x.x.x.x.x.x.x.x.")), moved(&row(36, "X...X...X...X..."), BAR, 0), moved(&fill, 32.0, 0)].concat());
    s.clip("noise", "Level one", ONE, 8.0 * BAR, 0.0, &part(&run));
    s.clip("noise", "Two players", TWO, 8.0 * BAR, 0.0, &part(&run));
    s.clip("noise", "Extra life", HIGH, 8.0 * BAR, 0.0, &part(&fast));
    s.clip("noise", "Under the castle", CASTLE, 8.0 * BAR, 32.0, &[row(36, "X............... X.....x........."), row(42, "....o.......o... ....o.......o.o.")].concat());
    s.clip("noise", "It is coming", COMING, 60.0, 0.0, &(0..120).map(|k| k as f32 * 0.5).filter(|x| match *x { x if x < 32.0 => x % 4.0 == 0.0, x if x < 48.0 => x % 2.0 == 0.0, _ => x.fract() == 0.0 || *x > 55.0 }).map(|x| (x, 38, 0.5, 0.35 + x / 100.0)).collect::<Vec<_>>());
    // over a real kit only its hats are needed
    for at in [BREAKS, BREAKS + 128.0, HIGHER, HIGHER + 128.0] {
        s.clip("noise", "Metal", at, 8.0 * BAR, BAR, &row(42, "x.xxx.xxx.xxx.xx"));
    }
    s.moves("noise_ch", "level", &[(0.0, -6.0), (BREAKS - 1.0, -6.0), (BREAKS, -14.0), (END, -14.0)]);
}

/// Those who were on the other side of the glass.
fn band(s: &mut Song) {
    s.add("neighbours", "drums", "They took the door off", json!({"wires": 0.35, "kick_snap": 0.55, "kick_low": 2, "room": -8}));
    s.add("drum_bus", "drums_bus", "Harder", json!({"punch": 0.4, "squash": 0.25, "box_": -3, "snap": 2}));
    s.add("density", "drums_full", "Drums, full", json!({"amount": 0.35}));
    s.add("channel", "drums_ch", "", json!({"level": 4, "send1": -22, "send2": -34}));
    s.chain("drums drums_bus drums_full drums_ch");
    let gallop = [row(36, "X.xxX.xxX.xxX.xx X.xxX.xxX.xxX.X."), row(38, "....X.......X... ....X.......X..x"), row(57, "X...x...X...x... X...x...X...x...")].concat();
    let open = [row(36, "X..x..X.X..x.... X..x..X.X.x..xx."), row(38, "....X..-....X... ....X..-....X..x"), row(46, "X...X...X...X... X...X...X...X...")].concat();
    let half = [row(36, "X.....x...X..... X..x..x...x....."), row(38, "........X....... ........X.....-."), row(51, "x...x...x...x... x...x...x...x...")].concat();
    let fill = [row(38, "X.xxX.xx........"), row(45, "........XxX....."), row(41, "...........xXXXX"), row(36, "X...X...X...X...")].concat();
    let part = |what: &[N]| -> Vec<N> { [times(4, 32.0, what).into_iter().filter(|n| n.0 < 112.0).collect(), moved(&fill, 112.0, 0), vec![(0.0, 49, 8.0, 1.0), (64.0, 57, 8.0, 0.9)]].concat() };
    s.clip("drums", "It comes", BREAKS - 16.0, 12.0, 0.0, &(0..12).map(|k| (k as f32, if k < 6 { 45 } else { 38 }, 1.0, 0.5 + 0.04 * k as f32)).collect::<Vec<_>>());
    s.clip("drums", "It does not fit", BREAKS, 8.0 * BAR, 0.0, &part(&open));
    s.clip("drums", "It does not fit", BREAKS + 128.0, 8.0 * BAR, 0.0, &part(&gallop));
    s.clip("drums", "The machine and the hand", DUEL, 8.0 * BAR, 0.0, &part(&half));
    s.clip("drums", "Higher", HIGHER, 8.0 * BAR, 0.0, &part(&open));
    s.clip("drums", "Higher", HIGHER + 128.0, 8.0 * BAR, 0.0, &part(&gallop));
    s.clip("drums", "The last one", OVER, 2.0 * BAR, 0.0, &[(0.0, 36, 4.0, 1.0), (0.0, 49, 16.0, 1.0), (0.0, 57, 16.0, 1.0)]);

    s.add("low_four", "bass", "The pick runs", json!({"noise": 0.25}));
    s.add("amp", "bass_amp", "Bass with teeth", json!({"mix": 0.5}));
    s.add("comp", "bass_firm", "Bass, firm", json!({}));
    s.add("channel", "bass_ch", "", json!({"level": 3, "hpf_on": "on", "hpf": 34}));
    s.chain("bass bass_amp bass_firm bass_ch");
    let deep = |r: u8| if r >= 40 { r - 12 } else { r };
    let low = |roots: &[u8], up: u8| -> Vec<N> { roots.iter().enumerate().flat_map(|(i, r)| (0..8).map(move |k| (i as f32 * BAR + k as f32 * 2.0, deep(*r) + up + if k == 7 { 12 } else { 0 }, 1.8, if k % 4 == 0 { 0.98 } else { 0.82 }))).collect() };
    s.clip("bass", "It does not fit", BREAKS, 16.0 * BAR, 128.0, &low(&OPEN_ROOTS, 0));
    let last = [&LEVEL_ROOTS[..7], &[42]].concat();
    s.clip("bass", "The machine and the hand", DUEL, 8.0 * BAR, 0.0, &low(&last, 0));
    s.clip("bass", "Higher", HIGHER, 16.0 * BAR, 128.0, &low(&OPEN_ROOTS, 2));
    s.clip("bass", "The last one", OVER, 2.0 * BAR, 0.0, &[(0.0, 35, 28.0, 1.0)]);

    // two people, each one with their amplifier
    for (id, take, amp, gain, pan, level) in [("left", 2, "Tight riff, left", 0.34, -0.9, 0.5), ("right", 7, "Tight riff, right", 0.34, 0.9, 0.5)] {
        s.add("real_guitar", id, "Riff", json!({"take": take, "low": 38, "tight": 0.6}));
        s.add("amp", &format!("{id}_amp"), amp, json!({"gain": gain, "mic2": "ribbon", "second": 0.3, "aligned": "on"}));
        s.add("channel", &format!("{id}_ch"), "", json!({"level": level, "pan": pan, "send1": -26, "hpf_on": "on", "hpf": 90, "hmf": -2.5, "hmf_freq": 2600, "hmf_q": 0.7}));
        s.chain(&format!("{id} {id}_amp {id}_ch"));
        let hand = |r: u8| if r > 45 { r - 12 + if r - 12 < 38 { 12 } else { 0 } } else { r };
        let blows = |roots: &[u8], up: u8, busy: bool| -> Vec<N> {
            roots.iter().enumerate().flat_map(|(i, r)| {
                let (r, x) = (hand(*r) + up, i as f32 * BAR);
                let hits: &[(f32, f32)] = if busy { &[(0.0, 1.8), (6.0, 1.8), (12.0, 1.8)] } else { &[(0.0, 5.7), (6.0, 1.8), (8.0, 3.7), (12.0, 3.7)] };
                let palm: &[f32] = if busy { &[2.0, 3.0, 4.0, 5.0, 8.0, 9.0, 10.0, 11.0, 14.0, 15.0] } else { &[] };
                hits.iter().flat_map(move |&(at, l)| [0, 7, 12].map(|t| (x + at, r + t, l, 0.93))).chain(palm.iter().map(move |at| (x + at, r, 0.8, if *at as i32 % 2 == 0 { 0.52 } else { 0.42 }))).collect::<Vec<_>>()
            }).collect()
        };
        let seed = take as u32;
        for (at, up, name) in [(BREAKS, 0, "It does not fit"), (HIGHER, 2, "Higher")] {
            s.clip(id, name, at, 8.0 * BAR, 0.0, &by_hand(&blows(&OPEN_ROOTS, up, false), seed + 10, 0.07));
            s.clip(id, name, at + 128.0, 8.0 * BAR, 0.0, &by_hand(&blows(&OPEN_ROOTS, up, true), seed + 11, 0.05));
        }
        s.clip(id, "The machine and the hand", DUEL, 8.0 * BAR, 0.0, &by_hand(&last.iter().enumerate().flat_map(|(i, r)| [0, 7, 12].map(|t| (i as f32 * BAR, hand(*r) + t, 15.5, 0.9))).collect::<Vec<_>>(), seed + 12, 0.05));
        s.clip(id, "The last one", OVER, 2.0 * BAR, 0.0, &[0, 7, 12].map(|t| (0.0, 47 + t, 30.0, 1.0)));
    }

    // the hand that wants to play it better than the machine
    s.add("real_guitar", "solo", "Paid by the hour", json!({"take": 4, "ties": "bends", "low": 38, "sustain": 0.5, "feedback": 0.3, "vib": 38}));
    s.add("amp", "solo_amp", "Lead that sings", json!({"gain": 0.6}));
    s.add("echo", "solo_echo", "Buckets", json!({"time": "1/8.", "mix": 0.16}));
    s.add("channel", "solo_ch", "", json!({"level": -1, "pan": 0.05, "send1": -22, "send2": -16, "hpf_on": "on", "hpf": 150}));
    s.chain("solo solo_amp solo_echo solo_ch");
    let sweep = |at: f32, keys: [u8; 16]| -> Vec<N> { keys.iter().enumerate().map(|(k, p)| (at + k as f32, *p, 0.9, if k % 4 == 0 { 0.97 } else { 0.8 })).collect() };
    let solo = [
        RUN[..6].to_vec(), vec![(16.0, 77, 2.8, 0.95), (19.0, 79, 2.8, 0.9), (22.0, 81, 9.0, 1.0)],
        sweep(64.0, [62, 65, 69, 74, 77, 81, 77, 74, 69, 74, 77, 81, 86, 81, 77, 74]), sweep(80.0, [64, 69, 72, 76, 81, 76, 72, 69, 72, 76, 81, 84, 88, 84, 81, 76]),
        under(RUN, &LEVEL).into_iter().filter(|n| (96.0..112.0).contains(&n.0)).map(|n| (n.0, n.1, n.2, 0.95)).collect(),
        vec![(112.0, 82, 2.8, 0.95), (115.0, 78, 2.8, 0.9), (118.0, 73, 1.8, 0.9), (120.0, 78, 0.9, 0.9), (121.0, 82, 0.9, 0.95), (122.0, 85, 5.8, 1.0)],
    ].concat();
    s.clip("solo", "The hand", DUEL, 8.0 * BAR, 0.0, &by_hand(&solo, 31, 0.06));
    // and in the end they play the same, an octave apart
    s.clip("solo", "Together", HIGHER + 128.0, 8.0 * BAR, 0.0, &by_hand(&moved(FLY, 0.0, -10), 32, 0.06));
    s.clip("solo", "The last one", OVER, 2.0 * BAR, 0.0, &[(0.0, 78, 26.0, 1.0)]);
}

/// All the size that the console did not have.
fn wide(s: &mut Song) {
    s.add("prism", "saws", "super saw", json!({"f1_type": "lp24", "f1_cutoff": 7000, "f1_reso": 0.1, "a_unison": "5", "b_unison": "2", "e1_release": 0.2}));
    s.add("pump", "saws_pump", "Follows the kick", json!({"amount": 0.5}));
    s.add("channel", "saws_ch", "", json!({"level": -6, "send2": -16, "hpf_on": "on", "hpf": 190, "width": 1.2}));
    s.chain("saws saws_pump saws_ch");
    s.wire("noise.kick>saws_pump.sidechain");
    s.add("prism", "big", "sync scream", json!({"mode": "mono", "glide": 0.03, "e1_release": 0.15}));
    s.add("unison", "big_wide", "Wide", json!({"mix": 0.45}));
    s.add("channel", "big_ch", "", json!({"level": -1, "send2": -16, "send3": -20, "hpf_on": "on", "hpf": 260}));
    s.chain("big big_wide big_ch");
    s.lone("strings", "violins", json!({"attack": 0.05, "release": 0.4, "spread": 0.6}), [-4.0, 0.0, -24.0, -12.0]);
    s.wire("strings.out>strings_ch.in");
    for (at, up, name) in [(BREAKS, 0, "It does not fit"), (HIGHER, 2, "Higher")] {
        s.clip("saws", name, at, 16.0 * BAR, 128.0, &moved(&chords(BAR, 0.8, &OPEN), 0.0, up));
        s.clip("big", name, at + 128.0, 8.0 * BAR, 0.0, &moved(FLY, 0.0, up - 12));
        s.clip("strings", name, at + 128.0, 8.0 * BAR, 0.0, &moved(&chords(BAR, 0.8, &OPEN), 0.0, up + 12));
    }
    s.clip("saws", "It is coming", COMING, 60.0, 0.0, &[(0.0, 52, 60.0, 0.7), (0.0, 59, 60.0, 0.7), (32.0, 64, 28.0, 0.7), (32.0, 68, 28.0, 0.7)]);
    s.clip("saws", "The last one", OVER, 2.0 * BAR, 0.0, &[59, 63, 66, 71].map(|p| (0.0, p, 26.0, 0.85)));
    s.clip("strings", "The last one", OVER, 2.0 * BAR, 0.0, &[71, 75, 78].map(|p| (0.0, p, 28.0, 0.8)));
    s.moves("saws", "f1_cutoff", &[(COMING, 200.0), (BREAKS - 5.0, 9000.0), (BREAKS, 7000.0), (HIGHER, 7000.0), (OVER, 12000.0)]);

    s.add("prism", "riser", "", json!({"a_engine": "noise", "a_shape": 0.3, "a_level": 1, "level": 4, "f1_type": "bp", "f1_reso": 0.45, "f1_cutoff": 500, "e1_attack": 1.0, "e1_release": 0.1}));
    s.add("channel", "riser_ch", "", json!({"level": -2, "send2": -16, "hpf_on": "on", "hpf": 200}));
    s.chain("riser riser_ch");
    s.clip("riser", "It is coming", COMING, 60.0, 0.0, &[(0.0, 60, 59.0, 0.9)]);
    s.moves("riser", "f1_cutoff", &[(COMING, 300.0), (BREAKS - 5.0, 9000.0)]);
    s.add("pads", "boom", "Boom", json!({"p1_decay": 3, "p1_pitch": -5}));
    s.add("channel", "boom_ch", "", json!({"level": -1, "send2": -16}));
    s.chain("boom boom_ch");
    for at in [CASTLE, BREAKS, DUEL, HIGHER, OVER] {
        s.clip("boom", "It falls", at, 2.0 * BAR, 0.0, &[(0.0, 36, 1.0, 1.0)]);
    }
}

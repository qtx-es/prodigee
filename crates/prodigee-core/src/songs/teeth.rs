//! 174 bpm, F minor. The drums run at twice the speed of everything else.

use super::{N, Song, chords, hits, moved, row, softer, times};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;
const RISE: f32 = 16.0 * BAR;
const FIRST: f32 = 24.0 * BAR;
const SECOND: f32 = 40.0 * BAR;
const CALM: f32 = 56.0 * BAR;
const CLIMB: f32 = 72.0 * BAR;
const THIRD: f32 = 80.0 * BAR;
const LAST: f32 = 96.0 * BAR;
const OUT: f32 = 112.0 * BAR;
const END: f32 = 124.0 * BAR;

/// F minor, D flat, B flat minor and C: four bars each in the calm, two when it runs.
const CHORDS: [&[u8]; 4] = [&[56, 60, 63, 67], &[56, 60, 61, 65], &[56, 58, 61, 65], &[55, 58, 60, 64]];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.parts(174.0, &[(0.0, "Cold metal"), (RISE, "It shows them"), (FIRST, "Teeth of gold"), (SECOND, "It chews"), (CALM, "Under the tongue"), (CLIMB, "It shows them again"), (THIRD, "Bites"), (LAST, "Everything it ate"), (OUT, "Still hungry")]);
    drums(&mut s);
    low(&mut s);
    high(&mut s);
    s.places(&[
        ("skies", "room", "Window", json!({"mix": 1, "low_cut": 250})),
        ("skies", "dark", "It falls upwards", json!({"mix": 1, "low_cut": 250, "duck": 6})),
        ("echo", "sinks", "Sinking", json!({"mix": 1, "time": "1/4."})),
    ]);
    s.finish(json!({"glue": 0.3, "even": 0.3, "color": 0.2, "shine": 0.2, "mono": 130, "low": 0, "air": 1.5, "dense": 0.6, "gain": 3}));
    s.moves("out", "volume", &[(0.0, -1.0), (RISE, -1.0), (FIRST - 1.0, -2.0), (FIRST, 0.0), (CALM, -1.5), (THIRD - 1.0, -2.0), (THIRD, 0.0), (OUT, -1.0), (END - 60.0, -2.0), (END - 1.0, -50.0)]);
    s.color(1, "drums tops");
    s.color(3, "sub bite talk reese");
    s.color(8, "bells pad strings");
    s.color(12, "robot lead");
    s.done()
}

fn drums(s: &mut Song) {
    // a real kit, broken in three
    s.add("neighbours", "drums", "Double glazing", json!({}));
    s.add("weather", "drums_storm", "Hail", json!({"mix": 0.15}));
    s.add("drum_bus", "drums_bus", "Broken", json!({"mix": 0.45}));
    s.add("density", "drums_full", "Drums, full", json!({"amount": 0.35}));
    s.add("curves", "drums_cut", "Broken every bar", json!({"mix": 0}));
    s.add("channel", "drums_ch", "", json!({"level": 0, "send1": -26}));
    s.chain("drums drums_storm drums_bus drums_full drums_cut drums_ch");
    let run = [row(36, "X.........X..... X.........X..x.."), row(38, "....X..-.-..X..- ....X..-.-..X.-o"), row(42, "x.o.x.o.x.o.x.o. x.o.x.o.x.o.x.o."), row(51, "X...X...X...X... X...X...X...X...")].concat();
    let other = [row(36, "X..x......X..... ..X.......X..x.."), row(38, "....X..-.-..X..- ....X..-.-o.X.xo"), row(42, "x.o.x.o.x.o.x.o. x.o.x.o.x.o.x...") , row(46, "..............x. ..............X."), row(51, "X...X...X...X... X...X...X...X...")].concat();
    let fill = [row(38, "....X.xx.xX.xxXX"), row(36, "X..X....X..X...."), row(45, "........o..o....")].concat();
    let part = |a: &[N], b: &[N]| -> Vec<N> {
        // two and two, and the eighth bar is another thing
        let eight = [a.to_vec(), moved(b, 32.0, 0), moved(a, 64.0, 0), moved(b, 96.0, 0).into_iter().filter(|n| n.0 < 112.0).collect(), moved(&fill, 112.0, 0)].concat();
        [vec![(0.0, 49, 8.0, 0.9)], times(2, 128.0, &eight), vec![(128.0, 57, 8.0, 0.8)]].concat()
    };
    s.clip("drums", "Teeth of gold", FIRST, 16.0 * BAR, 0.0, &part(&run, &other));
    s.clip("drums", "It chews", SECOND, 16.0 * BAR, 0.0, &part(&other, &run));
    // half as fast, with a hole after each blow
    let half = [row(36, "X.....x......... ..x...X........."), row(38, "........X....... ........X.....-o"), row(42, "x.x.x.x.x.x.x.x. x.x.x.x.x.x.x.xx"), row(49, "X............... ................")].concat();
    s.clip("drums", "Bites", THIRD, 16.0 * BAR, 0.0, &[times(7, 32.0, &half), moved(&fill, 224.0, 0), moved(&fill, 240.0, 0)].concat());
    s.clip("drums", "Everything it ate", LAST, 16.0 * BAR, 0.0, &part(&run, &other));
    s.clip("drums", "Still hungry", OUT, 8.0 * BAR, 32.0, &softer(&run, 0.85));
    let roll: Vec<N> = (0..128).map(|i| i as f32 * 0.5 + 64.0).filter(|x| match x { x if *x < 96.0 => x % 4.0 == 0.0, x if *x < 112.0 => x % 2.0 == 0.0, x if *x < 120.0 => x.fract() == 0.0, _ => true }).map(|x| (x, 38, 0.5, 0.3 + 0.01 * (x - 64.0))).filter(|n| n.0 < 124.0).collect();
    s.clip("drums", "A roll", RISE, 8.0 * BAR, 0.0, &roll);
    s.clip("drums", "A roll", CLIMB, 8.0 * BAR, 0.0, &roll);
    s.moves("drums_cut", "mix", &[(SECOND + 96.0, 0.0), (SECOND + 97.0, 1.0), (SECOND + 128.0, 0.0), (LAST + 224.0, 0.0), (LAST + 225.0, 1.0), (OUT, 0.0)]);

    // the machine under it: the kick that pushes the others away, and small metal
    s.add("drums", "tops", "", json!({"kick_decay": 0.3, "kick_level": -3, "clap_level": -8, "snare_level": -6, "hat_level": -9, "open_level": -10, "crash_level": -10}));
    s.add("channel", "tops_ch", "", json!({"level": -8, "send1": -28}));
    s.chain("tops tops_ch");
    let machine = |a: &str, b: &str| [row(36, a), row(38, b), row(42, "..xx..x...xx..x. ..xx..x...xx..xx")].concat();
    s.clip("tops", "Teeth of gold", FIRST, 32.0 * BAR, 32.0, &machine("X.........X..... X.........X..x..", "....X.......X... ....X.......X..."));
    s.clip("tops", "Bites", THIRD, 14.0 * BAR, 32.0, &machine("X.....x......... ..x...X.........", "........X....... ........X......."));
    s.clip("tops", "Everything it ate", LAST, 16.0 * BAR, 32.0, &machine("X.........X..... X.........X..x..", "....X.......X... ....X.......X..."));
    s.clip("tops", "Cold metal", 8.0 * BAR, 8.0 * BAR, 32.0, &row(42, "..x...x...x..... ..x...x.x.x...x."));
}

/// The bass is in pieces: who says what in a turn of four bars.
fn pieces() -> [Vec<N>; 3] {
    let bite = vec![(0.0, 29, 2.8, 1.0), (3.0, 29, 0.8, 0.7), (6.0, 32, 1.8, 0.9), (24.0, 29, 1.8, 0.9), (26.0, 36, 1.0, 0.8), (27.0, 35, 1.0, 0.8), (32.0, 29, 2.8, 1.0), (38.0, 34, 1.8, 0.9), (41.0, 32, 1.8, 0.85), (56.0, 41, 1.5, 0.9), (58.0, 39, 1.5, 0.85), (60.0, 36, 1.5, 0.85), (62.0, 32, 1.5, 0.85)];
    let talk = vec![(9.0, 29, 2.8, 0.95), (12.0, 41, 1.8, 0.8), (14.0, 29, 2.0, 0.9), (17.0, 29, 4.8, 0.95), (22.0, 32, 1.8, 0.8), (44.0, 29, 3.8, 0.95), (48.0, 29, 1.8, 0.9), (50.0, 30, 3.8, 0.95), (54.0, 29, 1.8, 0.85)];
    let reese = vec![(28.0, 29, 4.0, 0.9), (34.0, 29, 4.0, 0.7)];
    [bite, talk, reese]
}

fn low(s: &mut Song) {
    let [bite, talk, reese] = pieces();
    // all of it over the same bottom, which never leaves the center
    s.add("donna", "sub", "", json!({"circuit": "digital", "wave1": "sine", "level2": 0, "level1": 1, "filter": "off", "mode": "mono", "a_release": 0.06, "v_amp": 0.2, "level": 0}));
    s.add("pump", "sub_pump", "Follows the kick", json!({"amount": 0.9}));
    s.add("channel", "sub_ch", "", json!({"level": -1, "width": 0}));
    s.wire("tops.kick>sub_pump.sidechain");
    s.chain("sub sub_pump sub_ch");
    let mut all: Vec<N> = [bite.clone(), talk.clone(), reese.clone()].concat();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let bottom: Vec<N> = all.iter().enumerate().map(|(i, &(x, p, l, _))| (x, if p > 36 { p - 12 } else { p }, l.min(all.get(i + 1).map_or(64.0, |n| n.0) - x), 0.9)).collect();

    s.add("donna", "bite", "It bites", json!({}));
    s.add("weather", "bite_storm", "Lightning", json!({"mix": 0.5}));
    s.add("preamp", "bite_iron", "Too much", json!({}));
    s.add("basil", "talk", "Talking stem", json!({}));
    s.add("heater", "talk_hot", "Behind, burnt", json!({}));
    s.add("curves", "talk_curves", "Cut in eighths", json!({"mix": 0.35}));
    s.add("steeple", "reese", "Reese of the crypt", json!({}));
    s.add("weather", "reese_storm", "Storm outside", json!({"mix": 0.4}));
    for (id, chain, level, pan) in [("bite", "bite bite_storm bite_iron", 1.0, 0.0), ("talk", "talk talk_hot talk_curves", 1.5, 0.0), ("reese", "reese reese_storm", 0.0, 0.0)] {
        s.add("pump", &format!("{id}_pump"), "Follows the kick", json!({"amount": 0.7}));
        s.add("channel", &format!("{id}_ch"), "", json!({"level": level, "pan": pan, "send1": -28, "hpf_on": "on", "hpf": 90}));
        s.wire(&format!("tops.kick>{id}_pump.sidechain"));
        s.chain(&format!("{chain} {id}_pump {id}_ch"));
    }
    s.group("beast", "The beast", json!({"level": 9, "lmf": -1.5, "lmf_freq": 300}), "bite talk reese");
    for (at, name) in [(FIRST, "Teeth of gold"), (SECOND, "It chews"), (THIRD, "Bites"), (LAST, "Everything it ate")] {
        s.clip("sub", name, at, 16.0 * BAR, 64.0, &bottom);
        s.clip("bite", name, at, 16.0 * BAR, 64.0, &bite);
        s.clip("talk", name, at, 16.0 * BAR, 64.0, &talk);
        s.clip("reese", name, at, 16.0 * BAR, 64.0, &reese);
    }
    s.clip("reese", "Still hungry", OUT, 8.0 * BAR, 0.0, &[(0.0, 29, 62.0, 0.8), (64.0, 29, 60.0, 0.8)]);
    s.clip("reese", "It shows them", RISE, 7.5 * BAR, 0.0, &[(0.0, 29, 119.0, 0.8)]);
    s.clip("reese", "It shows them again", CLIMB, 7.5 * BAR, 0.0, &[(0.0, 36, 119.0, 0.8)]);
    // its mouth: a different word in each turn
    let mouth: Vec<(f32, f32)> = [FIRST, SECOND, THIRD, LAST].iter().flat_map(|at| (0..16).map(move |i| (at + i as f32 * 16.0, [300.0, 2200.0, 700.0, 3600.0, 450.0, 1500.0, 5200.0, 260.0][(i * 5 + *at as usize / 256) % 8]))).collect();
    s.moves("talk", "f1_freq", &mouth);
    s.moves("reese", "cutoff", &[(RISE, 120.0), (FIRST - 8.0, 6000.0), (FIRST, 1800.0), (CLIMB, 120.0), (THIRD - 8.0, 8000.0), (THIRD, 1500.0), (LAST, 2600.0), (OUT, 3000.0), (END - 64.0, 100.0)]);
}

fn high(s: &mut Song) {
    let slow = |v: f32| chords(64.0, v, &CHORDS);
    // bells far away, before anything has teeth
    s.add("steeple", "bells", "Bells at noon", json!({}));
    s.add("echo", "bells_back", "The other way round", json!({"time": "1/4.", "mix": 0.35}));
    s.add("channel", "bells_ch", "", json!({"level": -6, "send2": -10, "send3": -16, "hpf_on": "on", "hpf": 200}));
    s.chain("bells bells_back bells_ch");
    let bells: Vec<N> = vec![(0.0, 72, 6.0, 0.8), (6.0, 79, 6.0, 0.7), (12.0, 75, 10.0, 0.75), (32.0, 72, 6.0, 0.8), (38.0, 80, 6.0, 0.75), (44.0, 79, 14.0, 0.7), (64.0, 73, 6.0, 0.8), (70.0, 80, 6.0, 0.7), (76.0, 77, 10.0, 0.75), (96.0, 72, 6.0, 0.8), (102.0, 77, 6.0, 0.7), (108.0, 80, 14.0, 0.8), (128.0, 70, 6.0, 0.8), (134.0, 77, 6.0, 0.7), (140.0, 73, 10.0, 0.75), (160.0, 73, 6.0, 0.8), (166.0, 82, 6.0, 0.75), (172.0, 80, 14.0, 0.7), (192.0, 72, 6.0, 0.8), (198.0, 79, 6.0, 0.7), (204.0, 76, 10.0, 0.75), (224.0, 72, 6.0, 0.8), (230.0, 76, 6.0, 0.75), (236.0, 79, 14.0, 0.85)];
    s.clip("bells", "Cold metal", 0.0, 24.0 * BAR, 256.0, &bells);
    s.clip("bells", "Under the tongue", CALM, 16.0 * BAR, 0.0, &bells);
    s.clip("bells", "Still hungry", OUT, 10.0 * BAR, 0.0, &softer(&bells, 0.8).into_iter().filter(|n| n.0 < 128.0).collect::<Vec<_>>());

    s.add("lightyear", "pad", "Aurora", json!({}));
    s.add("trigate", "pad_gate", "Soft waves", json!({"dry": -8}));
    s.add("channel", "pad_ch", "", json!({"level": -5, "send2": -12, "hpf_on": "on", "hpf": 150}));
    s.chain("pad pad_gate pad_ch");
    s.clip("pad", "Cold metal", 0.0, 24.0 * BAR, 256.0, &slow(0.6));
    s.clip("pad", "Under the tongue", CALM, 24.0 * BAR, 256.0, &slow(0.7));
    s.clip("pad", "Everything it ate", LAST, 16.0 * BAR, 0.0, &slow(0.7));
    s.clip("pad", "Still hungry", OUT, 12.0 * BAR, 0.0, &[chords(64.0, 0.6, &CHORDS[..2]), vec![(128.0, 53, 60.0, 0.6), (128.0, 60, 60.0, 0.6), (128.0, 67, 60.0, 0.6)]].concat());
    s.moves("pad", "cutoff", &[(0.0, 400.0), (RISE, 1800.0), (FIRST - 1.0, 9000.0), (CALM, 800.0), (CLIMB, 2500.0), (THIRD - 1.0, 12000.0), (LAST, 4000.0), (OUT, 3000.0), (END, 200.0)]);

    // in the calm somebody rubs strings that are not there
    s.add("rosin", "strings", "Something is coming", json!({"hall": 0.1}));
    s.add("channel", "strings_ch", "", json!({"level": -5, "send2": -12, "hpf_on": "on", "hpf": 150}));
    s.chain("strings strings_ch");
    s.clip("strings", "Under the tongue", CALM + 128.0, 16.0 * BAR, 0.0, &[moved(&slow(0.6), 0.0, 0).into_iter().filter(|n| n.0 >= 128.0).map(|(x, p, l, v)| (x - 128.0, p, l, v)).collect::<Vec<_>>(), moved(&chords(64.0, 0.85, &CHORDS[2..]), 128.0, 12)].concat());
    s.moves("strings_ch", "level", &[(CALM + 128.0, -14.0), (CLIMB, -10.0), (THIRD - 4.0, -5.0)]);

    // somebody who smiles: a machine when it shouts, and a person when all of it is quiet
    s.add("singer", "robot", "Knox, preacher", json!({"force": 0.7, "vibrato": 0.2, "whisper": 0}));
    s.turns("robot", "rough", &[(0.0, 0.4), (SECOND - 34.0, 0.5), (CALM - 2.0, 0.0), (CLIMB, 0.6), (LAST - 34.0, 0.7), (LAST + 200.0, 0.85), (OUT, 0.0)]);
    s.turns("robot", "whisper", &[(0.0, 0.0), (CALM - 2.0, 0.3), (CALM + 128.0, 0.18), (CALM + 192.0, 0.08), (CLIMB, 0.0), (OUT, 0.4)]);
    s.turns("robot", "talk", &[(0.0, 0.6), (CALM - 2.0, 0.0), (CLIMB, 0.6), (OUT, 0.0)]);
    s.add("ladders", "robot_low", "Somebody bigger", json!({"mix": 0.3}));
    s.add("weather", "robot_wire", "A wire that sings", json!({"mix": 0.12}));
    s.add("density", "robot_full", "Voice that does not go away", json!({}));
    s.add("channel", "robot_ch", "", json!({"level": 1, "send1": -18, "send2": -30, "send3": -20, "hpf_on": "on", "hpf": 130}));
    s.chain("robot robot_low robot_wire robot_full robot_ch");
    s.moves("robot_low", "mix", &[(0.0, 0.3), (CALM - 1.0, 0.3), (CALM, 0.0), (CLIMB, 0.0), (CLIMB + 1.0, 0.3)]);
    s.moves("robot_wire", "mix", &[(0.0, 0.12), (CALM - 1.0, 0.12), (CALM, 0.0), (CLIMB, 0.0), (CLIMB + 1.0, 0.12)]);
    s.turns("robot_ch", "level", &[(0.0, -2.5), (CALM - 2.0, 2.5), (CLIMB, -2.0), (OUT, 2.0)]);
    s.moves("robot_ch", "send2", &[(0.0, -30.0), (CALM - 1.0, -30.0), (CALM, -13.0), (CLIMB, -13.0), (CLIMB + 1.0, -30.0)]);
    let shows: Vec<N> = vec![(0.0, 53, 3.2, 0.95), (4.0, 53, 1.5, 0.75), (6.0, 53, 1.7, 0.8), (8.0, 56, 6.0, 1.0), (16.0, 53, 3.2, 0.95), (20.0, 51, 1.5, 0.75), (22.0, 53, 1.7, 0.85), (24.0, 58, 7.0, 1.0)];
    for (at, name) in [(FIRST - 32.0, "It shows them"), (SECOND - 32.0, "It shows them"), (THIRD - 32.0, "It shows them"), (LAST - 32.0, "It shows them"), (LAST + 224.0, "It shows them")] {
        s.clip("robot", name, at, 2.0 * BAR, 0.0, &shows);
        s.says("robot", "Show me your teeth, show me your gold.");
    }
    // half awake, and near
    let calm: Vec<N> = vec![
        (4.0, 60, 11.0, 0.62), (16.0, 56, 3.7, 0.45), (20.0, 56, 3.7, 0.45), (24.0, 60, 7.5, 0.6), (32.0, 58, 3.7, 0.5), (36.0, 56, 3.7, 0.48), (40.0, 55, 18.0, 0.55),
        (68.0, 53, 3.7, 0.45), (72.0, 60, 7.5, 0.64), (80.0, 58, 3.7, 0.5), (84.0, 56, 3.7, 0.5), (88.0, 61, 7.5, 0.68), (96.0, 60, 3.7, 0.55), (100.0, 56, 20.0, 0.55),
        (132.0, 61, 11.0, 0.68), (144.0, 58, 3.7, 0.5), (148.0, 58, 3.7, 0.5), (152.0, 61, 7.5, 0.66), (160.0, 60, 3.7, 0.55), (164.0, 58, 3.7, 0.55), (168.0, 61, 16.0, 0.72),
        (194.0, 60, 3.7, 0.55), (198.0, 64, 7.5, 0.8), (206.0, 60, 3.7, 0.6), (210.0, 64, 7.5, 0.8), (218.0, 60, 3.7, 0.65), (222.0, 58, 3.7, 0.6), (226.0, 55, 22.0, 0.65),
    ];
    s.clip("robot", "Under the tongue", CALM, 16.0 * BAR, 0.0, &calm);
    s.says("robot", "Gold in the mouth of the night, it smiles when I say your name. Gold, and it waits for a bite of all the things I became.");
    s.clip("robot", "Still hungry", OUT + 60.0, 5.0 * BAR, 0.0, &[(4.0, 60, 11.0, 0.5), (16.0, 58, 3.7, 0.42), (20.0, 56, 14.0, 0.45), (40.0, 58, 11.0, 0.45), (52.0, 56, 3.7, 0.4), (56.0, 53, 20.0, 0.42)]);
    s.says("robot", "Still hungry, still hungry.");

    s.add("donna", "lead", "Tantrum", json!({}));
    s.add("curves", "lead_cut", "Slow opening", json!({"mix": 0.5}));
    s.add("exciter", "lead_air", "Voice, nearer", json!({}));
    s.add("channel", "lead_ch", "", json!({"level": 1, "send2": -14, "send3": -14, "hpf_on": "on", "hpf": 250}));
    s.chain("lead lead_cut lead_air lead_ch");
    let lead: Vec<N> = vec![(0.0, 72, 5.8, 0.9), (6.0, 75, 5.8, 0.85), (12.0, 77, 3.8, 0.9), (16.0, 80, 11.0, 1.0), (28.0, 79, 3.8, 0.8), (32.0, 77, 5.8, 0.9), (38.0, 73, 5.8, 0.8), (44.0, 75, 18.0, 0.85),
        (64.0, 72, 5.8, 0.9), (70.0, 75, 5.8, 0.85), (76.0, 77, 3.8, 0.9), (80.0, 84, 11.0, 1.0), (92.0, 82, 3.8, 0.85), (96.0, 80, 5.8, 0.9), (102.0, 79, 5.8, 0.85), (108.0, 76, 18.0, 0.9)];
    s.clip("lead", "Everything it ate", LAST, 16.0 * BAR, 128.0, &lead);
    s.clip("lead", "It climbs", CLIMB, 8.0 * BAR, 0.0, &hits(65, 0.6, &(0..60).map(|i| i as f32 * 2.0).collect::<Vec<_>>()).into_iter().map(|(x, p, l, v)| (x, p + [0u8, 3, 7, 12][(x as usize / 2) % 4], l, v * (0.4 + x / 200.0))).collect::<Vec<_>>());
}

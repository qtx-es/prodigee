//! 126 bpm, F minor, 96 bars.

use super::{N, Song, chords, hits, moved, softer};
use crate::project::Project;
use crate::take::Takes;
use serde_json::json;

const BAR: f32 = 16.0;

/// D flat, E flat, F minor and A flat over C, two bars each.
const CHORDS: [&[u8]; 4] = [&[49, 56, 60, 63, 65], &[51, 55, 58, 65, 67], &[53, 56, 60, 63, 67], &[48, 56, 60, 63, 67]];

const HOOK: [N; 34] = [
    (0.0, 77, 3.0, 0.95), (3.0, 75, 3.0, 0.8), (6.0, 77, 4.0, 0.9), (10.0, 80, 4.0, 1.0), (14.0, 79, 2.0, 0.8),
    (16.0, 75, 6.0, 0.9), (22.0, 72, 6.0, 0.8), (28.0, 75, 2.0, 0.7), (30.0, 77, 2.0, 0.8),
    (32.0, 79, 3.0, 0.95), (35.0, 77, 3.0, 0.8), (38.0, 79, 4.0, 0.9), (42.0, 82, 4.0, 1.0), (46.0, 80, 2.0, 0.8),
    (48.0, 79, 6.0, 0.9), (54.0, 75, 6.0, 0.8), (60.0, 77, 2.0, 0.7), (62.0, 79, 2.0, 0.8),
    (64.0, 80, 3.0, 0.95), (67.0, 79, 3.0, 0.8), (70.0, 80, 4.0, 0.9), (74.0, 84, 4.0, 1.0), (78.0, 82, 2.0, 0.85),
    (80.0, 80, 6.0, 0.9), (86.0, 77, 6.0, 0.8), (92.0, 80, 4.0, 0.85),
    (96.0, 79, 6.0, 0.95), (102.0, 75, 6.0, 0.85), (108.0, 72, 4.0, 0.8),
    (112.0, 75, 6.0, 0.9), (118.0, 77, 2.0, 0.8), (120.0, 79, 4.0, 0.9), (124.0, 75, 2.0, 0.8), (126.0, 72, 2.0, 0.75),
];

/// A verse, two bars for each line, in eighths: faster than that the words are lost.
const STEPS: [(f32, f32); 10] = [(0.0, 3.7), (4.0, 1.8), (6.0, 1.8), (8.0, 3.7), (12.0, 1.8), (14.0, 1.8), (16.0, 3.7), (20.0, 1.8), (22.0, 1.8), (24.0, 6.5)];
const LINES: [[u8; 10]; 4] = [[68, 68, 67, 65, 63, 63, 65, 63, 61, 60], [67, 67, 67, 70, 67, 65, 67, 65, 63, 67], [68, 68, 70, 72, 70, 68, 70, 68, 67, 65], [68, 67, 65, 67, 63, 63, 65, 67, 68, 67]];
/// When there is only a window.
const STILL: [(f32, f32); 6] = [(0.0, 5.7), (6.0, 1.8), (8.0, 1.8), (10.0, 5.7), (16.0, 1.8), (18.0, 11.0)];
const GLASS: [[u8; 6]; 4] = [[65, 63, 61, 68, 67, 65], [67, 65, 63, 70, 68, 67], [68, 67, 65, 72, 70, 68], [67, 65, 63, 67, 68, 72]];

pub fn song() -> (Project, Takes) {
    let mut s = Song::default();
    s.ops.push(json!({"op": "tempo", "bpm": 126}));
    let names = [(0, "Rain"), (8, "Lights"), (16, "Street"), (32, "Window"), (40, "Climb"), (48, "Storm"), (64, "Eye"), (72, "Storm again"), (88, "Wet asphalt")];
    s.ops.push(json!({"op": "markers", "markers": names.map(|(b, name)| json!({"step": b as f32 * BAR, "name": name}))}));

    samples(&mut s);
    beat(&mut s);
    basses(&mut s);
    harmony(&mut s);
    voices(&mut s);
    effects(&mut s);
    s.done()
}

/// A singer and a cymbal, to be cut and turned over.
fn samples(s: &mut Song) {
    let mut one = Song::default();
    one.ops.push(json!({"op": "tempo", "bpm": 126}));
    one.add("choir", "singer", "Soprano", json!({"attack": 0.03, "release": 0.3, "hall": 0.1, "echo": 0}));
    one.clip("singer", "", 0.0, 16.0, 0.0, &[(0.0, 72, 15.0, 0.9)]);
    one.moves("singer", "touch", &[(0.0, 0.1), (4.0, 1.0), (9.0, 0.35), (15.0, 0.9)]);
    s.record("singer", "singer", one, 16.0, 0.5, |t| t);

    let mut one = Song::default();
    one.ops.push(json!({"op": "tempo", "bpm": 126}));
    one.add("pads", "cymbal", "Big room", json!({"p14_decay": 2.5, "room": 0.8}));
    one.clip("cymbal", "", 0.0, 16.0, 0.0, &[(0.0, 49, 1.0, 1.0)]);
    s.record("swell", "cymbal", one, 30.0, 0.0, |t| t.reversed());
}

fn beat(s: &mut Song) {
    s.add("drums", "drums", "", json!({"kick_decay": 0.9, "kick_level": 0, "clap_level": -2, "snare_level": -4, "hat_level": -1.5, "open_level": -1.5, "crash_level": -7, "crash_decay": 1.8}));
    s.add("transient", "punch", "Punch", json!({}));
    s.add("drum_bus", "drums_hard", "Harder", json!({"box_": -3, "body": -1.5, "snap": 4, "level": 0}));
    s.add("channel", "drums_ch", "", json!({"level": -5.5, "send1": -30}));
    s.add("chance", "hand", "Human", json!({}));
    s.add("pads", "perc", "Techno", json!({"room": 0.35}));
    s.add("channel", "perc_ch", "", json!({"level": -8, "send1": -16, "send3": -18, "hpf_on": "on", "hpf": 180, "width": 1, "pan": 0.15}));
    s.add("channel", "beat_ch", "", json!({"comp_on": "on", "comp_threshold": -14, "comp_ratio": 2, "comp_attack": "normal", "comp_release": 0.12, "comp_makeup": 1}));
    s.chain("drums punch drums_hard drums_ch");
    s.wire("hand.notes>perc.notes perc.out>perc_ch.in");
    for id in ["drums_ch", "perc_ch"] {
        s.ops.push(json!({"op": "route", "id": id, "to": "beat_ch"}));
    }

    let four = hits(36, 1.0, &[0.0, 4.0, 8.0, 12.0]);
    let clap = hits(39, 0.85, &[4.0, 12.0]);
    let off = hits(46, 0.8, &[2.0, 6.0, 10.0, 14.0]);
    let ticks: Vec<N> = (0..16).filter(|i| i % 4 != 2).map(|i| (i as f32, 42, 0.5, if i % 4 == 0 { 0.65 } else { 0.4 })).collect();
    let crash = hits(49, 0.9, &[0.0]);
    let roll = |from: f32, to: f32, every: f32| -> Vec<N> {
        let n = ((to - from) / every) as usize;
        (0..n).map(|i| (from + i as f32 * every, 38, 0.5, 0.35 + 0.6 * i as f32 / n as f32)).collect()
    };
    s.clip("drums", "Hats", 8.0 * BAR, 6.0 * BAR, BAR, &ticks);
    s.clip("drums", "In", 14.0 * BAR, 2.0 * BAR, 0.0, &[moved(&ticks, 0.0, 0), hits(36, 0.8, &[0.0, 4.0, 8.0, 12.0, 16.0, 20.0]), roll(24.0, 32.0, 1.0)].concat());
    let groove = [four.clone(), clap.clone(), ticks.clone(), off.clone()].concat();
    s.clip("drums", "Crash", 16.0 * BAR, BAR, 0.0, &[crash.clone(), four.clone(), clap.clone(), off.clone()].concat());
    s.clip("drums", "Street", 17.0 * BAR, 14.0 * BAR, BAR, &groove);
    s.clip("drums", "Stop", 31.0 * BAR, BAR, 0.0, &[hits(36, 1.0, &[0.0, 4.0]), hits(38, 0.7, &[8.0, 10.0, 11.0, 13.0, 14.0, 15.0])].concat());
    s.clip("drums", "Window", 32.0 * BAR, BAR, 0.0, &crash);
    // the climb: each time faster
    s.clip("drums", "Climb", 40.0 * BAR, 4.0 * BAR, 0.0, &[roll(0.0, 32.0, 4.0), roll(32.0, 64.0, 2.0)].concat());
    s.clip("drums", "Faster", 44.0 * BAR, 4.0 * BAR, 0.0, &[roll(0.0, 32.0, 1.0), roll(32.0, 56.0, 0.5)].concat());
    for (at, name) in [(48.0, "Storm"), (72.0, "Storm again")] {
        for half in [at, at + 8.0] {
            s.clip("drums", name, half * BAR, BAR, 0.0, &[crash.clone(), groove.clone()].concat());
            s.clip("drums", name, (half + 1.0) * BAR, 6.0 * BAR, BAR, &groove);
            s.clip("drums", "Turn", (half + 7.0) * BAR, BAR, 0.0, &[four.clone(), clap.clone(), ticks.clone(), hits(38, 0.6, &[10.0, 13.0]), hits(45, 0.8, &[11.0, 14.0, 15.0])].concat());
        }
    }
    let half = [hits(36, 1.0, &[0.0, 6.0, 10.0]), hits(38, 0.95, &[8.0]), hits(39, 0.8, &[8.0]), hits(42, 0.5, &[0.0, 2.0, 4.0, 5.0, 6.0, 8.0, 10.0, 11.0, 12.0, 14.0, 15.0]), hits(37, 0.5, &[3.0, 13.0])].concat();
    s.clip("drums", "Half as fast", 64.0 * BAR, 7.0 * BAR, BAR, &half);
    s.clip("drums", "Turn", 71.0 * BAR, BAR, 0.0, &roll(0.0, 14.0, 1.0));
    s.clip("drums", "Out", 88.0 * BAR, 4.0 * BAR, BAR, &[four, ticks].concat());

    let shaker: Vec<N> = (0..16).map(|i| (i as f32, 44, 0.5, [0.7, 0.3, 0.5, 0.35][i % 4])).collect();
    let wood = [hits(51, 0.5, &[3.0, 11.0]), hits(48, 0.6, &[6.0, 9.0, 14.0]), hits(50, 0.45, &[7.0, 19.0, 27.0]), hits(47, 0.4, &[15.0, 31.0])].concat();
    let hand = [shaker.clone(), moved(&shaker, 16.0, 0), wood.clone()].concat();
    for (at, bars) in [(4.0, 4.0), (32.0, 8.0)] {
        s.clip("perc", "Far away", at * BAR, bars * BAR, 32.0, &wood);
    }
    for (at, bars) in [(20.0, 11.0), (48.0, 16.0), (72.0, 16.0), (88.0, 4.0)] {
        s.clip("perc", "Hands", at * BAR, bars * BAR, 32.0, &hand);
    }
}

fn basses(s: &mut Song) {
    s.add("bassline", "bass", "Fat saws", json!({"chorus": 0.1, "cutoff": 320, "env": 2.6, "drive": 10, "decay": 0.22, "sustain": 0.12, "level": 0}));
    s.add("heat", "bite", "Bass that bites", json!({}));
    s.add("pump", "bass_pump", "Follows the kick", json!({"amount": 0.9}));
    s.add("channel", "bass_ch", "", json!({"level": 0, "hpf_on": "on", "hpf": 32, "lmf": -2, "lmf_freq": 300}));
    s.chain("bass bite bass_pump bass_ch");
    s.add("synth", "sub", "", json!({"osc1": "sine", "osc2": "sine", "mix": 0, "width": 0, "cutoff": 400, "env": 0, "a_sustain": 1, "a_release": 0.06, "mode": "mono", "glide": 0.03, "level": 0}));
    s.add("pump", "sub_pump", "Follows the kick", json!({"amount": 0.95}));
    s.add("channel", "sub_ch", "", json!({"level": 6}));
    s.chain("sub sub_pump sub_ch");
    s.add("prism", "growl", "growl", json!({"level": 0}));
    s.add("pump", "growl_pump", "Follows the kick", json!({}));
    s.add("channel", "growl_ch", "", json!({"level": 0, "send1": -26, "hpf_on": "on", "hpf": 70, "hmf": 2}));
    s.chain("growl growl_pump growl_ch");
    s.wire("drums.kick>bass_pump.sidechain drums.kick>sub_pump.sidechain drums.kick>growl_pump.sidechain");

    let roots = [37u8, 39, 41, 36];
    let line = |shape: &[(f32, i32, f32, f32)]| -> Vec<N> {
        roots.iter().enumerate().flat_map(|(i, r)| [0.0, 16.0].map(|b| moved(&shape.iter().map(|&(s, up, l, v)| (s, (*r as i32 + up) as u8, l, v)).collect::<Vec<_>>(), i as f32 * 32.0 + b, 0)).concat()).collect()
    };
    let street = line(&[(0.0, 0, 0.7, 0.8), (3.0, 0, 0.7, 0.9), (6.0, 0, 1.2, 0.9), (8.0, 0, 0.6, 0.6), (10.0, 12, 0.7, 0.95), (11.0, 0, 0.7, 0.7), (14.0, 7, 0.8, 0.85), (15.0, 12, 0.6, 0.7)]);
    let storm = line(&[(2.0, 0, 0.9, 0.95), (3.0, 0, 0.7, 0.7), (6.0, 0, 0.9, 0.95), (7.0, 12, 0.7, 0.8), (10.0, 0, 0.9, 0.95), (11.0, 0, 0.7, 0.7), (14.0, 0, 0.9, 0.95), (15.0, 12, 0.7, 0.85)]);
    s.clip("bass", "Street", 16.0 * BAR, 15.0 * BAR, 128.0, &street);
    s.clip("bass", "Storm", 48.0 * BAR, 16.0 * BAR, 128.0, &storm);
    s.clip("bass", "Storm again", 72.0 * BAR, 16.0 * BAR, 128.0, &storm);
    s.clip("bass", "Out", 88.0 * BAR, 4.0 * BAR, 128.0, &street);
    s.moves("bass", "cutoff", &[(256.0, 160.0), (384.0, 320.0), (480.0, 700.0), (496.0, 320.0), (768.0, 380.0), (1408.0, 420.0), (1472.0, 120.0)]);
    let long: Vec<N> = roots.iter().enumerate().map(|(i, r)| (i as f32 * 32.0, *r, 31.5, 0.9)).collect();
    s.clip("sub", "Floor", 48.0 * BAR, 16.0 * BAR, 128.0, &long);
    s.clip("sub", "Floor", 72.0 * BAR, 16.0 * BAR, 128.0, &long);
    let words = [(0.0, 41u8, 5.0, 1.0), (6.0, 41, 1.5, 0.8), (8.0, 53, 3.0, 0.9), (12.0, 39, 3.5, 0.9), (16.0, 37, 6.0, 1.0), (22.0, 49, 1.5, 0.8), (24.0, 37, 4.0, 0.9), (28.0, 36, 2.0, 0.85), (30.0, 39, 1.8, 0.9)];
    s.clip("growl", "It talks", 64.0 * BAR, 7.0 * BAR, 32.0, &words);
    s.moves("growl", "macro1", &[(1024.0, 0.0), (1056.0, 0.7), (1088.0, 0.2), (1136.0, 1.0)]);
}

fn harmony(s: &mut Song) {
    s.add("prism", "saws", "super saw", json!({"f1_type": "lp24", "f1_cutoff": 9000, "f1_reso": 0.12, "a_unison": "5", "b_unison": "2", "e1_release": 0.12}));
    s.add("equalizer", "saws_eq", "Room for the voice", json!({}));
    s.add("pump", "saws_pump", "Follows the kick", json!({"amount": 0.85}));
    s.add("channel", "saws_ch", "", json!({"level": -1, "send1": -14, "hpf_on": "on", "hpf": 150, "hf": 1.5}));
    s.add("exciter", "saws_air", "Mix, a little", json!({"air": 0.35, "deep": 0}));
    s.chain("saws saws_eq saws_pump saws_air saws_ch");
    s.add("arp", "fingers", "Two octaves", json!({"gate": 0.6}));
    s.add("prism", "pluck", "glass bell", json!({"e1_release": 0.2, "decay": 0.5, "level": 0}));
    s.add("delay", "pluck_echo", "Clean, dotted", json!({"mix": 0.28}));
    s.add("pump", "pluck_pump", "Follows the kick", json!({"amount": 0.6}));
    s.add("channel", "pluck_ch", "", json!({"level": 1, "send1": -14, "hpf_on": "on", "hpf": 250}));
    s.wire("fingers.notes>pluck.notes");
    s.chain("pluck pluck_echo pluck_pump pluck_ch");
    s.add("prism", "cloud", "wandering orchestra", json!({}));
    s.add("trigate", "gates", "Soft waves", json!({"dry": -8}));
    s.add("channel", "cloud_ch", "", json!({"level": -7, "send2": -10, "hpf_on": "on", "hpf": 180}));
    s.chain("cloud gates cloud_ch");
    s.add("piano", "piano", "House stabs", json!({}));
    s.add("channel", "piano_ch", "", json!({"level": -6, "send1": -14, "hpf_on": "on", "hpf": 110}));
    s.chain("piano piano_ch");
    // the hands on the percussion open the mouth of the strings
    s.add("twin", "strings", "Wide strings", json!({}));
    s.add("vocoder", "mouth", "Drums into chords", json!({}));
    s.add("channel", "mouth_ch", "", json!({"level": 2, "send1": -16, "send3": -16, "hpf_on": "on", "hpf": 200}));
    s.chain("strings mouth mouth_ch");
    s.wire("perc.out>mouth.modulator");
    // the drums stop speaking when she does
    s.moves("mouth_ch", "level", &[(0.0, -5.0), (640.0, -5.0)]);
    s.wire("drums.kick>saws_pump.sidechain drums.kick>pluck_pump.sidechain");

    let long = chords(32.0, 0.75, &CHORDS);
    let held: Vec<N> = chords(32.0, 0.75, &[&[61, 68, 72, 75], &[63, 67, 70, 77], &[65, 68, 72, 75], &[60, 68, 72, 75]]);
    s.clip("cloud", "Rain", 0.0, 16.0 * BAR, 128.0, &long);
    s.clip("cloud", "Window", 32.0 * BAR, 16.0 * BAR, 128.0, &long);
    s.clip("cloud", "Eye", 64.0 * BAR, 8.0 * BAR, 128.0, &long);
    s.clip("cloud", "The rain goes", 88.0 * BAR, 8.0 * BAR, 128.0, &long);
    for (at, bars) in [(4.0, 27.0), (40.0, 24.0), (72.0, 20.0)] {
        s.clip("pluck", "Lights", at * BAR, bars * BAR, 128.0, &moved(&held, 0.0, 0));
    }
    // short, against the beat; in the storm they are long
    let stab: Vec<N> = CHORDS.iter().enumerate().flat_map(|(i, c)| {
        [(0.0, 2.5, 0.95), (3.0, 2.5, 0.8), (6.0, 3.0, 0.9), (10.0, 3.5, 0.9), (14.0, 1.7, 0.8), (16.0, 2.5, 0.95), (19.0, 2.5, 0.8), (22.0, 3.0, 0.9), (26.0, 5.5, 0.9)]
            .into_iter().flat_map(move |(at, len, vel)| c.iter().map(move |p| (i as f32 * 32.0 + at, *p + 12, len, vel)))
    }).collect();
    s.clip("saws", "Climb", 40.0 * BAR, 7.5 * BAR, 128.0, &moved(&long, 0.0, 12));
    s.clip("saws", "Storm", 48.0 * BAR, 16.0 * BAR, 128.0, &stab);
    s.clip("saws", "Storm again", 72.0 * BAR, 16.0 * BAR, 128.0, &stab);
    s.clip("strings", "It speaks", 20.0 * BAR, 11.0 * BAR, 128.0, &moved(&long, 0.0, 0));
    s.clip("strings", "It speaks", 32.0 * BAR, 8.0 * BAR, 128.0, &moved(&long, 0.0, 0));
    let hands: Vec<N> = CHORDS.iter().enumerate().flat_map(|(i, c)| {
        let at = i as f32 * 32.0;
        let low = [(at, c[0] - 12, 14.0, 0.7), (at + 16.0, c[0] - 12, 14.0, 0.6)];
        let high = [(0.0, 5.0, 0.7), (6.0, 5.0, 0.55), (12.0, 6.0, 0.65), (22.0, 8.0, 0.6)].into_iter().flat_map(move |(b, len, vel)| c[1..].iter().map(move |p| (at + b, *p, len, vel)));
        low.into_iter().chain(high).collect::<Vec<_>>()
    }).collect();
    s.clip("piano", "Window", 32.0 * BAR, 8.0 * BAR, 0.0, &hands);
    s.clip("piano", "Storm again", 72.0 * BAR, 16.0 * BAR, 128.0, &stab);
    s.clip("piano", "Last light", 88.0 * BAR, 8.0 * BAR, 0.0, &hands);

    // one knob opens the lights and the saws at once
    s.add("knobs", "weather", "", json!({"k1": 0.4}));
    for (to, key, low, high) in [("pluck", "bright", 0.25, 0.85), ("saws", "f1_cutoff", 350.0, 12000.0), ("pluck_ch", "send1", -10.0, -18.0)] {
        s.ops.push(json!({"op": "link", "id": "weather", "param": "k1", "to": to, "key": key, "low": low, "high": high}));
    }
    s.moves("weather", "k1", &[(64.0, 0.0), (256.0, 0.55), (496.0, 0.7), (640.0, 0.05), (752.0, 0.85), (768.0, 0.9), (1024.0, 1.0), (1408.0, 0.9), (1472.0, 0.1)]);
}

fn voices(s: &mut Song) {
    s.add("prism", "lead", "sync scream", json!({"mode": "mono", "glide": 0.04, "e1_release": 0.2, "level": 0}));
    s.add("unison", "crowd", "Wide", json!({"mix": 0.4}));
    s.add("delay", "lead_echo", "Behind the voice", json!({"mix": 0.22}));
    s.add("channel", "lead_ch", "", json!({"level": 1, "send1": -15, "send3": -22, "hpf_on": "on", "hpf": 280, "comp_on": "on", "comp_threshold": -20, "comp_ratio": 3}));
    s.add("exciter", "lead_air", "Voice, nearer", json!({}));
    s.chain("lead crowd lead_echo lead_air lead_ch");
    s.add("prism", "chop", "plain sample", json!({"root": 72, "mode": "mono", "e1_release": 0.08, "level": 0}));
    s.ops.push(json!({"op": "sample", "id": "chop", "take": "singer"}));
    s.add("echo", "chop_echo", "Dotted and dark", json!({"mix": 0.3}));
    s.add("channel", "chop_ch", "", json!({"level": 1.5, "send2": -12, "hpf_on": "on", "hpf": 220}));
    s.chain("chop chop_echo chop_ch");
    s.add("chords", "singers", "Triads", json!({"key": "F", "scale": "minor", "voices": 3, "lead": "on"}));
    // somebody sings it: she walks in the verses and lets go in the storm
    s.add("singer", "voice", "June, one take", json!({"force": 0.5, "vel": 1, "scoop": 0.35, "human": 0.5, "vibrato": 0.25, "level": -3}));
    s.turns("voice", "force", &[(0.0, 0.5), (510.0, 0.3), (766.0, 0.9), (1022.0, 0.3), (1150.0, 0.95), (1406.0, 0.25)]);
    s.add("mic", "voice_mic", "Air for a pop voice", json!({}));
    s.turns("voice_mic", "near", &[(0.0, 9.0), (510.0, 4.0), (766.0, 16.0), (1022.0, 5.0), (1150.0, 16.0), (1406.0, 4.0)]);
    s.add("comp", "voice_comp", "Voice, even", json!({}));
    s.add("harmony", "voice_all", "", json!({"way": "the notes as written", "key": "F", "scale": "minor", "people": 3, "human": 0.6, "spread": 1, "voices": -6}));
    s.add("echo", "voice_echo", "Dotted and dark", json!({"mix": 0.14}));
    s.add("channel", "voice_ch", "", json!({"level": 0, "send1": -16, "send2": -22, "hpf_on": "on", "hpf": 150, "hmf": 1.5, "hmf_freq": 3000}));
    s.chain("voice voice_mic voice_comp voice_all voice_echo voice_ch");
    let verse: Vec<N> = LINES.iter().enumerate().flat_map(|(i, l)| STEPS.iter().zip(l).map(move |(&(x, len), p)| (i as f32 * 32.0 + x, *p, len, if len > 3.0 { 0.86 } else { 0.72 }))).collect();
    s.clip("voice", "Street", 16.0 * BAR, 8.0 * BAR, 0.0, &verse);
    s.says("voice", "Rain on the roof of a car that I know, all the red lights are a reason to go. I keep the window a little undone, so I can hear when the city's begun.");
    s.clip("voice", "Street", 24.0 * BAR, 8.0 * BAR, 0.0, &verse);
    s.says("voice", "Somebody's laughing on thirty one floors, all of those windows and none of them yours. I've got a number I never let ring, so I just drive till the streetlights all sing.");
    let glass: Vec<N> = GLASS.iter().enumerate().flat_map(|(i, l)| STILL.iter().zip(l).map(move |(&(x, len), p)| (i as f32 * 32.0 + x, *p, len, if len > 3.0 { 0.75 } else { 0.62 }))).collect();
    s.clip("voice", "Window", 32.0 * BAR, 8.0 * BAR, 0.0, &glass);
    s.says("voice", "Hold me until it breaks, wait for the sky to fall. Somebody calls your name, nobody else at all.");
    const STORM: &str = "Neon weather on my skin, and we run until the lights go out, and you say my name into the thunder, hold on tight till the morning comes.";
    let sung: Vec<N> = HOOK.iter().map(|&(x, p, l, v)| (x, p - 12, l, v)).collect();
    // three of them under it, close: they move as little as they can
    let under = chords(32.0, 0.8, &[&[56, 60, 65], &[58, 63, 67], &[56, 60, 65], &[56, 60, 63]]);
    for at in [48.0, 56.0, 72.0, 80.0] {
        s.clip("voice", "Storm", at * BAR, 8.0 * BAR, 0.0, &sung);
        s.says("voice", STORM);
        s.clip("voice_all", "Storm", at * BAR, 8.0 * BAR, 0.0, &under);
    }
    s.moves("voice_all", "voices", &[(0.0, -9.0), (56.0 * BAR - 1.0, -9.0), (56.0 * BAR, -5.0), (72.0 * BAR, -6.0), (80.0 * BAR, -4.0)]);
    s.clip("voice", "Last light", 90.0 * BAR, 4.0 * BAR, 0.0, &softer(&sung[..7], 0.7));
    s.says("voice", "Neon weather on my skin.");
    s.moves("voice_ch", "level", &[(0.0, 2.5), (510.0, 2.5), (512.0, 1.0), (766.0, 1.0), (768.0, -3.2), (1022.0, -3.2), (1150.0, -4.0), (1406.0, -4.0), (1408.0, -1.0)]);
    s.add("choir", "choir", "Women ah", json!({}));
    s.add("channel", "choir_ch", "", json!({"level": -9, "send1": -10, "send2": -16, "hpf_on": "on", "hpf": 200}));
    s.wire("singers.notes>choir.notes choir.out>choir_ch.in");

    let pieces = [
        (0.0, 72u8, 1.5, 0.9), (3.0, 75, 1.5, 0.8), (6.0, 77, 2.5, 0.9), (11.0, 72, 1.0, 0.7), (14.0, 80, 3.0, 0.9), (19.0, 79, 1.5, 0.8), (22.0, 75, 4.0, 0.85),
        (32.0, 70, 1.5, 0.9), (35.0, 75, 1.5, 0.8), (38.0, 79, 2.5, 0.9), (43.0, 75, 1.0, 0.7), (46.0, 82, 3.0, 0.9), (51.0, 79, 1.5, 0.8), (54.0, 77, 4.0, 0.85),
    ];
    for (at, bars) in [(8.0, 8.0), (24.0, 7.0), (64.0, 7.0), (88.0, 6.0)] {
        s.clip("chop", "Somebody sings", at * BAR, bars * BAR, 64.0, &pieces);
    }
    // where in the sample each piece starts: from oo to ah and back
    s.moves("chop", "a_shape", &[(128.0, 0.0), (192.0, 0.3), (256.0, 0.05), (384.0, 0.1), (480.0, 0.5), (1024.0, 0.2), (1136.0, 0.6), (1408.0, 0.1), (1500.0, 0.5)]);
    // the machine waits until she has said it once, and then goes with her
    s.clip("lead", "Hook", 56.0 * BAR, 8.0 * BAR, 0.0, &HOOK);
    s.clip("lead", "Hook", 72.0 * BAR, 16.0 * BAR, 128.0, &HOOK);
    let soft: Vec<N> = HOOK.iter().map(|&(a, p, l, v)| (a, p - 12, l, v * 0.6)).collect();
    s.clip("lead", "Far away", 36.0 * BAR, 4.0 * BAR, 0.0, &soft.iter().copied().filter(|n| n.0 < 64.0).collect::<Vec<_>>());
    let roots = [(0.0, 61u8, 31.0, 0.7), (32.0, 63, 31.0, 0.75), (64.0, 65, 31.0, 0.8), (96.0, 68, 31.0, 0.8)];
    for (at, bars) in [(36.0, 11.0), (72.0, 16.0)] {
        s.clip("choir", "Window", at * BAR, bars * BAR, 128.0, &roots);
    }
}

fn effects(s: &mut Song) {
    s.add("prism", "riser", "", json!({"a_engine": "noise", "a_shape": 0.3, "a_level": 1, "level": 6, "f1_type": "bp", "f1_reso": 0.45, "f1_cutoff": 500, "e1_attack": 0.5, "e1_release": 0.6}));
    s.add("channel", "riser_ch", "", json!({"level": 4, "send1": -14}));
    s.chain("riser riser_ch");
    s.clip("riser", "Up", 44.0 * BAR, 4.0 * BAR, 0.0, &[(0.0, 60, 60.0, 0.9)]);
    s.clip("riser", "Up", 14.0 * BAR, 2.0 * BAR, 0.0, &[(0.0, 60, 31.0, 0.6)]);
    s.clip("riser", "Up", 70.0 * BAR, 2.0 * BAR, 0.0, &[(0.0, 60, 30.0, 0.8)]);
    s.moves("riser", "f1_cutoff", &[(224.0, 400.0), (255.0, 4000.0), (704.0, 400.0), (764.0, 9000.0), (1120.0, 500.0), (1150.0, 7000.0)]);
    s.add("pads", "boom", "Boom", json!({"p1_decay": 3, "p1_pitch": -5}));
    s.add("channel", "boom_ch", "", json!({"level": 1, "send1": -14, "send2": -18}));
    s.chain("boom boom_ch");
    for at in [32.0, 48.0, 64.0, 72.0, 88.0] {
        s.clip("boom", "Thunder", at * BAR, BAR, 0.0, &hits(36, 1.0, &[0.0]));
    }
    s.add("audio", "swell", "", json!({}));
    s.add("channel", "swell_ch", "", json!({"level": -10, "send1": -16, "hpf_on": "on", "hpf": 300}));
    s.chain("swell swell_ch");
    for at in [16.0, 32.0, 48.0, 72.0] {
        s.sound("swell", "Backwards", at * BAR - 30.0, 30.0, "swell", 0.0);
    }

    s.add("reverb", "hall", "Large hall", json!({"mix": 1, "low_cut": 200, "duck": 4}));
    s.add("skies", "shimmer", "It falls upwards", json!({"mix": 1, "low_cut": 300, "decay": 6}));
    s.add("echo", "dub", "Dub", json!({"mix": 1}));
    s.wire("out.send1>hall.in hall.out>out.return1 out.send2>shimmer.in shimmer.out>out.return2 out.send3>dub.in dub.out>out.return3");
    s.add("equalizer", "master_eq", "Master, air and floor", json!({}));
    s.add("tape", "master_tape", "Studio, 30 ips", json!({}));
    s.add("finisher", "loud", "Open", json!({"low": 3.5, "warm": -1, "clear": 2.5, "air": -4, "width": 1.1, "mono": 110, "even": 0.3, "gain": 2.3, "dense": 0.3}));
    s.wire("out.insert_send>master_eq.in master_eq.out>master_tape.in master_tape.out>loud.in loud.out>out.insert_return");
    s.set("out", json!({"comp_on": "on", "comp_threshold": -12, "comp_ratio": "2:1", "comp_attack": "30 ms", "comp_release": "0.1 s", "volume": -1}));
    // the quiet parts leave room for the storm, and the end goes away
    s.moves("out", "volume", &[(0.0, -3.0), (256.0, -1.5), (508.0, -1.5), (512.0, -4.5), (640.0, -4.5), (764.0, -2.5), (768.0, 0.0), (1023.0, 0.0), (1024.0, -2.5), (1148.0, -2.0), (1152.0, 0.0), (1408.0, 0.0), (1440.0, -3.0), (1500.0, -18.0), (1534.0, -48.0)]);
    s.color(1, "drums perc boom");
    s.color(4, "bass sub growl");
    s.color(7, "saws pluck cloud piano strings");
    s.moves("lead_ch", "level", &[(0.0, 1.0), (766.0, 1.0), (768.0, -6.0), (1406.0, -6.0)]);
    s.color(10, "voice voice_all lead chop choir");
    s.color(13, "riser swell");
}

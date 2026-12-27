//! Loudspeakers around, groups of channels, and the files for them.

use prodigee_core::engine::{BLOCK, Engine, Message, Plan};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::surround::{self, FEEDS, FORMATS, speakers};
use prodigee_core::take::Takes;
use serde_json::{Value, json};

const SR: f64 = 48000.0;

fn project(ops: Value) -> Project {
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    p
}

/// The bus oscillator of the tests: a steady tone, alone in its channel.
fn tone(more: Value) -> Project {
    let mut ops = vec![
        json!({"op": "add", "kind": "synth", "id": "a", "params": {"level": -20}}),
        json!({"op": "add", "kind": "channel", "id": "a_ch"}),
        json!({"op": "connect", "from": "a.out", "to": "a_ch.in"}),
        json!({"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 64, "notes": [{"step": 0.5, "pitch": 57, "len": 63}]}),
    ];
    ops.extend(more.as_array().unwrap().iter().cloned());
    project(json!(ops))
}

/// The power of the two of the front and of each feed, and all their samples.
fn play(p: &Project, blocks: usize) -> ([f64; 2], [f64; FEEDS], Vec<[f64; 2]>) {
    let mut e = Engine::new(Box::new(Plan::new(p, &Takes::default(), SR, |_| Default::default())), SR);
    e.handle(Message::Play);
    let (mut main, mut feeds, mut sound) = ([0.0; 2], [0.0; FEEDS], Vec::new());
    for _ in 0..blocks {
        e.step_block(|_, _| {});
        let (outs, _) = e.outs("out").unwrap();
        let [song, pairs @ ..] = &outs[outs.len() - 7..] else { panic!() };
        for i in 0..BLOCK {
            main[0] += song.l[i].powi(2);
            main[1] += song.r[i].powi(2);
            sound.push([song.l[i], song.r[i]]);
            for (n, x) in pairs.iter().enumerate() {
                feeds[n * 2] += x.l[i].powi(2);
                feeds[n * 2 + 1] += x.r[i].powi(2);
            }
        }
    }
    (main, feeds, sound)
}

#[test]
fn power_is_kept_everywhere() {
    for format in 0..FORMATS.len() {
        for i in 0..11 * 11 * 5 {
            let place = [(i % 11) as f64 / 5.0 - 1.0, (i / 11 % 11) as f64 / 5.0 - 1.0, (i / 121) as f64 / 4.0];
            for size in [0.0, 0.4, 1.0] {
                let gains = surround::gains(format, place, size);
                let power: f64 = gains.iter().map(|g| g * g).sum();
                assert!((power - 1.0).abs() < 1e-6, "{} {place:?} {size}: {power}", FORMATS[format]);
                assert_eq!(gains[surround::LFE], 0.0);
            }
        }
        // on each loudspeaker, only it sounds
        for s in speakers(format).iter().filter(|s| s.feed != surround::LFE) {
            assert!((surround::gains(format, [s.x, s.y, s.z], 0.0)[s.feed] - 1.0).abs() < 1e-9, "{}", s.name);
        }
        assert!(speakers(format).windows(2).all(|w| w[0].bit < w[1].bit), "the order of a WAV");
    }
}

/// A song that was mixed for two sounds the same when the format changes.
#[test]
fn the_front_is_the_stereo_of_always() {
    let mix = |format: &str| tone(json!([
        {"op": "set", "id": "a_ch", "params": {"pan": 0.3, "level": -4}},
        {"op": "set", "id": "out", "params": {"format": format, "volume": -3}}
    ]));
    let (stereo, _, one) = play(&mix("stereo"), 400);
    for format in ["5.1", "7.1.4"] {
        let (main, feeds, two) = play(&mix(format), 400);
        assert!(one.iter().zip(&two).all(|(a, b)| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6), "{format}");
        assert!((feeds[0] / stereo[0] - 1.0).abs() < 1e-6 && (feeds[1] / main[1] - 1.0).abs() < 1e-6);
        assert!(feeds[2..].iter().all(|f| *f == 0.0));
    }
}

#[test]
fn channels_go_where_they_are_put() {
    let at = |params: Value| play(&tone(json!([{"op": "set", "id": "a_ch", "params": params}, {"op": "set", "id": "out", "params": {"format": "7.1.4"}}])), 300).1;
    let only = |feeds: [f64; FEEDS], which: usize| {
        let all: f64 = feeds.iter().sum();
        assert!(feeds[which] > all * 0.999, "{which}: {feeds:?}");
    };
    only(at(json!({"spread": 0})), 2);
    only(at(json!({"spread": 0, "pan": -1, "y": 0})), 4);
    only(at(json!({"spread": 0, "pan": 1, "y": -1})), 7);
    only(at(json!({"spread": 0, "pan": 1, "y": -1, "z": 1})), 11);
    // the subwoofer has only the lowest
    let sub = at(json!({"lfe": 0}));
    assert!(sub[3] > 0.0 && sub[3] < sub[0] * 0.2, "{sub:?}");
}

#[test]
fn a_head_knows_the_sides_and_the_back() {
    let at = |params: Value| play(&tone(json!([{"op": "set", "id": "a_ch", "params": params}, {"op": "set", "id": "out", "params": {"format": "7.1.4", "monitor": "headphones"}}])), 300).0;
    let front = at(json!({}));
    let plain = play(&tone(json!([])), 300).0;
    assert!((10.0 * (front[0] / plain[0]).log10()).abs() < 4.0, "{front:?} {plain:?}");
    let left = at(json!({"spread": 0, "pan": -1, "y": 0}));
    assert!(left[0] > left[1] * 2.5, "{left:?}");
    let center = at(json!({"spread": 0}));
    assert!((center[0] / center[1] - 1.0).abs() < 0.01, "{center:?}");
}

/// Two channels in a group: its fader moves both, its solo lets them sound, and
/// a delay in one of them does not take it out of time.
#[test]
fn channels_have_groups() {
    let more = json!([
        {"op": "add", "kind": "limiter", "id": "late"},
        {"op": "add", "kind": "channel", "id": "b_ch"},
        {"op": "connect", "from": "a.out", "to": "late.in"},
        {"op": "connect", "from": "late.out", "to": "b_ch.in"},
        {"op": "set", "id": "b_ch", "params": {"phase": "inverted"}},
        {"op": "add", "kind": "channel", "id": "all_ch"}
    ]);
    let mut p = tone(more);
    let apply = |p: &mut Project, ops: Value| p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap());
    apply(&mut p, json!([{"op": "route", "id": "a_ch", "to": "all_ch"}])).unwrap();
    let alone = play(&p, 300).0;
    apply(&mut p, json!([{"op": "set", "id": "b_ch", "params": {"mute": "on"}}, {"op": "set", "id": "all_ch", "params": {"level": -6}}])).unwrap();
    let low = play(&p, 300).0;
    assert!((10.0 * (alone[0] / low[0]).log10()).abs() < 200.0 && low[0] > 0.0);
    // the group and what goes to it cancel each other only if they are in time
    apply(&mut p, json!([{"op": "set", "id": "b_ch", "params": {"mute": "off"}}, {"op": "set", "id": "all_ch", "params": {"level": 0}}, {"op": "route", "id": "b_ch", "to": "all_ch"}])).unwrap();
    let none = play(&p, 300).0;
    assert!(none[0] < low[0] * 1e-6, "{none:?} {low:?}");
    // a solo of one of them, and of the group
    apply(&mut p, json!([{"op": "set", "id": "a_ch", "params": {"solo": "on"}}])).unwrap();
    let one = play(&p, 300).0;
    apply(&mut p, json!([{"op": "set", "id": "a_ch", "params": {"solo": "off"}}, {"op": "set", "id": "b_ch", "params": {"mute": "on"}}, {"op": "set", "id": "all_ch", "params": {"solo": "on"}}])).unwrap();
    let group = play(&p, 300).0;
    assert!(one[0] > 0.0 && (one[0] / group[0] - 1.0).abs() < 1e-6, "{one:?} {group:?}");
    // no circles, and without the group they go back to the master
    assert!(apply(&mut p, json!([{"op": "route", "id": "all_ch", "to": "a_ch"}])).is_err());
    assert!(apply(&mut p, json!([{"op": "route", "id": "a", "to": "all_ch"}])).is_err());
    apply(&mut p, json!([{"op": "remove", "id": "all_ch"}])).unwrap();
    assert!(p.module("a_ch").unwrap().route.is_none());
    assert!(play(&p, 300).0[0] > 0.0);
}

/// The files, read again byte by byte. With PRODIGEE_FILES they stay there, for
/// other programs to look at them.
#[test]
fn files_have_every_loudspeaker_and_every_object() {
    let folder = std::env::var("PRODIGEE_FILES").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join(format!("prodigee-{}", std::process::id())));
    std::fs::create_dir_all(&folder).unwrap();
    let p = tone(json!([
        {"op": "set", "id": "out", "params": {"format": "7.1.4"}},
        {"op": "set", "id": "a_ch", "params": {"spread": 0, "y": 0}},
        {"op": "automate", "id": "a_ch", "param": "pan", "points": [{"step": 0, "value": -1}, {"step": 16, "value": 1}]},
        {"op": "add", "kind": "channel", "id": "b_ch", "params": {"object": "bed", "spread": 0, "pan": 1, "y": -1}},
        {"op": "track", "id": "b_ch", "name": "Behind & <over>"},
        {"op": "add", "kind": "limiter", "id": "late"},
        {"op": "connect", "from": "a.out", "to": "late.in"},
        {"op": "connect", "from": "late.out", "to": "b_ch.in"},
        {"op": "add", "kind": "channel", "id": "c_ch"},
        {"op": "track", "id": "c_ch", "name": "Two & more"},
        {"op": "connect", "from": "a.out", "to": "c_ch.in"}
    ]));
    let chunks = |data: &[u8]| {
        let (mut at, mut out) = (12, std::collections::BTreeMap::new());
        while at + 8 <= data.len() {
            let size = u32::from_le_bytes(data[at + 4..at + 8].try_into().unwrap()) as usize;
            out.insert(String::from_utf8_lossy(&data[at..at + 4]).to_string(), data[at + 8..at + 8 + size].to_vec());
            at += 8 + size + size % 2;
        }
        assert_eq!(at, data.len());
        assert_eq!(u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize, data.len() - 8);
        out
    };
    let track = |data: &[u8], tracks: usize, n: usize| data.chunks_exact(tracks * 3).map(|f| (i32::from_le_bytes([0, f[n * 3], f[n * 3 + 1], f[n * 3 + 2]]) >> 8) as f64 / 8_388_608.0).collect::<Vec<_>>();
    let power = |x: &[f64]| x.iter().map(|x| x * x).sum::<f64>();

    let path = folder.join("room.wav");
    let told = prodigee_core::immersive::speakers(&p, &Takes::default(), &path).unwrap();
    let data = chunks(&std::fs::read(&path).unwrap());
    assert_eq!((told.tracks, u16::from_le_bytes([data["fmt "][2], data["fmt "][3]])), (12, 12));
    assert_eq!(data["fmt "][20..24], 0x2d63fu32.to_le_bytes());
    assert!((-60.0..-5.0).contains(&told.lufs), "{told:?}");

    let path = folder.join("atmos.wav");
    let told = prodigee_core::immersive::atmos(&p, &Takes::default(), &path).unwrap();
    let data = chunks(&std::fs::read(&path).unwrap());
    // ten of the bed, one of the point and two of the pair
    assert_eq!(told.tracks, 13);
    assert_eq!(data["chna"].len(), 4 + 40 * 13);
    let xml = String::from_utf8(data["axml"].clone()).unwrap();
    assert_eq!(xml.matches("<audioTrackUID ").count(), 13);
    assert!(xml.contains("Two &amp; more L") && !xml.contains("Behind"), "the bed has no names");
    let blocks = xml.matches("audioBlockFormatID=\"AB_00031001_").count();
    assert!((80..240).contains(&blocks), "it moves for 2 s, looked at each 11 ms: {blocks}");
    assert_eq!(xml.matches("audioBlockFormatID=\"AB_00031002_").count(), 1);
    let sound = |n| track(&data["data"], 13, n);
    let (behind, point) = (sound(7), sound(10));
    let both: Vec<f64> = sound(11).iter().zip(sound(12)).map(|(l, r)| l + r).collect();
    assert!(power(&sound(0)) == 0.0 && power(&behind) > 0.0);
    // in time, though one of them went through a limiter: the same wave
    let same = behind.iter().zip(&both).map(|(a, b)| a * b).sum::<f64>() / (power(&behind) * power(&both)).sqrt();
    assert!(same > 0.999, "{same}");
    assert!(power(&point) > 0.0);
    // each part says how long it is, and what makes it add up to nothing
    let (extra, mut at) = (&data["dbmd"], 4);
    while extra[at] != 0 {
        let size = u16::from_le_bytes([extra[at + 1], extra[at + 2]]) as usize;
        let sum = extra[at + 3..at + 3 + size + 1].iter().fold(size as u16, |s, b| s.wrapping_add(*b as u16));
        assert_eq!(sum as u8, 0);
        at += 4 + size;
    }
    assert!(!folder.join("atmos.wav.part").exists());
    if std::env::var("PRODIGEE_FILES").is_err() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

/// A whole desk of sounds that move, with a head: what the audio thread pays.
#[test]
fn a_room_is_affordable() {
    let mut ops = vec![json!({"op": "set", "id": "out", "params": {"format": "7.1.4", "monitor": "headphones", "comp_on": "on"}}), json!({"op": "add", "kind": "synth", "id": "a"})];
    for i in 0..32 {
        ops.push(json!({"op": "add", "kind": "channel", "id": format!("c{i}"), "params": {"size": 0.5, "y": 0}}));
        ops.push(json!({"op": "connect", "from": "a.out", "to": format!("c{i}.in")}));
        ops.push(json!({"op": "automate", "id": format!("c{i}"), "param": "pan", "points": [{"step": 0, "value": -1}, {"step": 64, "value": 1}]}));
    }
    ops.push(json!({"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 64, "notes": [{"step": 0, "pitch": 57, "len": 64}]}));
    let p = project(json!(ops));
    let time = |p: &Project| {
        let start = std::time::Instant::now();
        play(p, 750);
        start.elapsed().as_secs_f64() * 100.0
    };
    let cost = time(&p);
    println!("32 channels that move in 7.1.4 with a head: {cost:.1} % of a core");
    assert!(cfg!(debug_assertions) || cost < 60.0);
}

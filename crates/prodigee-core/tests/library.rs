//! The recorded instruments: they are all there, in tune, even, and a song
//! only keeps their names.

use prodigee_core::analysis::render;
use prodigee_core::document::Document;
use prodigee_core::file;
use prodigee_core::library::{self, library};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes, used};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Mutex;

fn ops(x: Value) -> Vec<Op> {
    serde_json::from_value(x).unwrap()
}

/// Does it with each one, some at a time.
fn each<T: Sync>(all: &[T], does: impl Fn(&T) + Sync) {
    let next = Mutex::new(all.iter());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()).min(12) {
            scope.spawn(|| {
                loop {
                    let Some(one) = next.lock().unwrap().next() else { return };
                    does(one);
                }
            });
        }
    });
}

fn with(kind: &str, sound: &str) -> Project {
    let mut p = Project::default();
    p.apply(&ops(json!([{"op": "tempo", "bpm": 120}, {"op": "add", "kind": kind, "id": "x"}, {"op": "library", "id": "x", "sound": sound}]))).unwrap();
    p
}

fn play(p: &mut Project, notes: Value, steps: f32) -> [Vec<f64>; 2] {
    p.apply(&ops(json!([{"op": "clip", "id": "x", "clip": 1, "start": 0, "len": steps, "notes": notes}]))).unwrap();
    let mut takes = Takes::new();
    library::fill(p, &mut takes);
    render(p, &takes, 48000.0, 0.0, steps, 0.0, &["x"]).tracks.remove("x").unwrap()
}

fn level(x: &[f64]) -> f64 {
    10.0 * (x.iter().map(|x| x * x).sum::<f64>() / x.len().max(1) as f64).max(1e-15).log10()
}

#[test]
fn it_is_whole() {
    let all = &library().sounds;
    assert!(all.len() > 70, "{} sounds", all.len());
    let keys: HashSet<&str> = all.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys.len(), all.len());
    for s in all {
        assert!(!s.zones.is_empty() && !s.credits.is_empty(), "{}", s.key);
        assert!(s.credits.iter().all(|c| library().credits.contains_key(c)), "{}: who recorded it", s.key);
        // no key between the first and the last is silent with any touch
        let (low, high) = (s.zones.iter().map(|z| z.low).min().unwrap(), s.zones.iter().map(|z| z.high).max().unwrap());
        for key in (low..=high).filter(|k| !s.kit || s.pieces.iter().any(|p| p.1 == *k)) {
            for vel in [0.01, 0.31, 0.5, 0.8, 1.0] {
                assert!(s.zones.iter().any(|z| (z.low..=z.high).contains(&key) && z.soft <= vel && z.hard >= vel), "{}: key {key} with {vel}", s.key);
            }
        }
    }
    // every file is read, and it is a sound
    let mut names: Vec<String> = all.iter().flat_map(|s| s.zones.iter().map(|z| z.take.clone())).collect();
    names.sort();
    names.dedup();
    let parts: Vec<&[String]> = names.chunks(64).collect();
    each(&parts, |part| {
        let takes = library::load(part);
        assert_eq!(takes.len(), part.len());
        for (name, t) in takes {
            assert!(t.seconds() > 0.03 && t.peaks.iter().fold(0f32, |a, b| a.max(*b)) > 0.2, "{name}: {} s", t.seconds());
        }
    });
}

/// Each one sounds in the middle and at the ends, in its place in loudness, and
/// what can be held does not end nor jumps when it goes back.
#[test]
fn they_all_play() {
    each(&library().sounds, |s| {
        let keys: Vec<u8> = if s.kit { s.pieces.iter().map(|p| p.1).collect() } else {
            let (low, high) = (s.zones.iter().map(|z| z.low).min().unwrap(), s.zones.iter().map(|z| z.high).max().unwrap());
            vec![low + 7, (low + high) / 2, high - 7]
        };
        let notes: Vec<Value> = keys.iter().enumerate().map(|(i, k)| json!({"step": i * 48, "pitch": k, "len": 40, "vel": 0.8})).collect();
        let mut p = with("sampler", &s.key);
        let x = play(&mut p, json!(notes), keys.len() as f32 * 48.0);
        let held = s.zones.iter().all(|z| z.looping != Default::default());
        for (i, key) in keys.iter().enumerate() {
            let at = i * 288000;
            let of = |from: f64, to: f64| (0..2).map(|c| level(&x[c][at + (from * 48000.0) as usize..at + (to * 48000.0) as usize])).fold(-150.0, f64::max);
            let (start, end) = (of(0.0, 0.6), of(4.0, 4.8));
            // a gong or a swell comes slowly
            assert!((-48.0..-5.0).contains(&start.max(of(0.6, 4.0))), "{} at {key}: {start:.1} dB", s.key);
            if held {
                assert!(end > start - 14.0 && end < start + 12.0, "{} at {key}: from {start:.1} to {end:.1} dB", s.key);
            }
        }
        let peak = x.iter().flatten().fold(0f64, |a, b| a.max(b.abs()));
        assert!(peak < 1.0, "{}: {peak:.2}", s.key);
    });
}

/// By how it is the same as itself a period later, near the note that it has to be.
fn cents(x: &[f64], key: f64) -> f64 {
    let like = |cents: f64| {
        // some periods, so that little is seen, but not so many that one more fits
        let period = 48000.0 / (440.0 * ((key + cents / 100.0 - 69.0) / 12.0).exp2());
        let lag = period * (800.0 / period).ceil();
        let (i, t) = (lag as usize, lag.fract());
        (0..12000).map(|n| x[n] * (x[n + i] * (1.0 - t) + x[n + i + 1] * t)).sum::<f64>()
    };
    let best = (-60..=60).step_by(2).max_by(|a, b| like(*a as f64).total_cmp(&like(*b as f64))).unwrap();
    best as f64
}

#[test]
fn they_are_in_tune() {
    let wanted = ["grand", "tines", "nylon", "archtop", "electric", "bass", "violins", "cellos", "cello", "trumpet", "horn", "flute", "clarinet", "sax", "accordion", "church", "vibes", "strings"];
    each(&wanted, |key| {
        let s = library::sound(key).unwrap();
        let (low, high) = (s.zones.iter().map(|z| z.root as u8).min().unwrap(), s.zones.iter().map(|z| z.root as u8).max().unwrap());
        let middle: Vec<u8> = (0..4).map(|i| low + 5 + (high.min(84) - low - 6) / 4 * i).collect();
        let notes: Vec<Value> = middle.iter().enumerate().map(|(i, k)| json!({"step": i * 16, "pitch": k, "len": 15, "vel": 0.7})).collect();
        let x = play(&mut with("sampler", key), json!(notes), 64.0);
        let off: Vec<f64> = middle.iter().enumerate().map(|(i, k)| cents(&x[0][i * 96000 + 24000..], *k as f64)).collect();
        // a section of strings or a vibrato is not one pitch
        assert!(off.iter().all(|c| c.abs() < 26.0) && off.iter().map(|c| c.abs()).sum::<f64>() / 4.0 < 13.0, "{key}: {middle:?} {off:?}");
    });
}

#[test]
fn a_hat_closes_the_open_one() {
    let hat = |notes: Value| level(&play(&mut with("sampler", "rock"), notes, 16.0)[0][30000..40000]);
    let open = hat(json!([{"step": 0, "pitch": 46, "len": 1, "vel": 0.9}]));
    let closed = hat(json!([{"step": 0, "pitch": 46, "len": 1, "vel": 0.9}, {"step": 2, "pitch": 42, "len": 1, "vel": 0.2}]));
    assert!(closed < open - 10.0, "{open:.1} and {closed:.1} dB");
}

#[test]
fn other_modules_take_them_too() {
    // the kits go to the pads and to the machine, each piece in its place
    for kind in ["pads", "beat_drum"] {
        let mut p = with(kind, "rock");
        let x = play(&mut p, json!([{"step": 0, "pitch": 36, "len": 1, "vel": 0.9}, {"step": 8, "pitch": 38, "len": 1, "vel": 0.9}, {"step": 16, "pitch": 42, "len": 1, "vel": 0.9}]), 24.0);
        for i in 0..3 {
            let l = level(&x[0][i * 48000..][..9600]);
            assert!(l > -50.0, "{kind}, hit {i}: {l:.1} dB");
        }
        assert!(library::of(p.module("x").unwrap()).is_some_and(|s| s.key == "rock"));
    }
    assert!(Project::default().apply(&ops(json!([{"op": "add", "kind": "pads", "id": "x"}, {"op": "library", "id": "x", "sound": "grand"}]))).unwrap_err().contains("cannot play"));
    assert!(Project::default().apply(&ops(json!([{"op": "add", "kind": "sampler", "id": "x"}, {"op": "library", "id": "x", "sound": "banjo"}]))).unwrap_err().contains("grand"));
    // and those of one sample, a note of the middle
    for kind in ["prism", "elastic"] {
        let mut p = with(kind, "flute");
        let x = play(&mut p, json!([{"step": 0, "pitch": 69, "len": 14, "vel": 0.9}]), 16.0);
        assert!(level(&x[0][24000..60000]) > -45.0, "{kind}");
        let off = cents(&x[0][30000..], 69.0);
        assert!(off.abs() < 30.0, "{kind}: {off}");
    }
}

#[test]
fn a_song_only_keeps_their_names() {
    let mut d = Document::new(Project::default(), Takes::new());
    d.edit("Add", &ops(json!([{"op": "add", "kind": "sampler", "id": "x"}, {"op": "library", "id": "x", "sound": "marimba"}]))).unwrap();
    let n = d.takes().len();
    assert!(n > 20 && used(d.project(), d.takes()).count() == 0);
    let data = file::save(d.project(), d.takes()).unwrap();
    assert!(data.len() < 100_000, "{} bytes", data.len());
    let (p, takes) = file::load(&data).unwrap();
    assert!(p == *d.project() && takes.len() == n && takes == *d.takes());
    // what is not in the library is left out, and nothing breaks
    let mut p = p;
    p.apply(&ops(json!([{"op": "zones", "id": "x", "zones": [{"take": "library/../../Cargo"}, {"take": "library/nobody/c4"}]}]))).unwrap();
    let mut none = Takes::new();
    library::fill(&p, &mut none);
    assert!(none.is_empty() && library::lacks(&p, &none) == 2);
    // undo brings back what there was
    d.edit("Other", &ops(json!([{"op": "library", "id": "x", "sound": "xylophone"}]))).unwrap();
    d.undo();
    assert_eq!(library::of(d.project().module("x").unwrap()).unwrap().key, "marimba");
}

/// Up to half an octave higher the treble stays; more than that, what does not
/// fit does not come back as another sound.
#[test]
fn it_reads_between_samples_without_noise() {
    let sine = |f: f64| {
        let x: Vec<f32> = (0..48000).map(|i| (i as f64 * f / 48000.0 * std::f64::consts::TAU).sin() as f32 * 0.5).collect();
        Take::new(48000.0, x.clone(), x)
    };
    for (freq, by) in [(1000.0, 1.0594), (9000.0, 1.0594), (15000.0, 1.12), (300.0, 0.37)] {
        let t = sine(freq);
        t.prepare();
        let mut wrong = 0f64;
        for i in 1000..20000 {
            let at = i as f64 * by;
            let right = (at * freq / 48000.0 * std::f64::consts::TAU).sin() * 0.5;
            wrong = wrong.max((t.read_fine(0, at)[0] - right).abs());
        }
        assert!(wrong < 0.002, "{freq} Hz {by} times: {wrong:.5}");
    }
}

//! The modules that play samples: zones, loops, slices and pads.

use prodigee_core::analysis::render;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes};
use serde_json::{Value, json};
use std::sync::Arc;

const SR: f64 = 48000.0;

fn ops(x: Value) -> Vec<Op> {
    serde_json::from_value(x).unwrap()
}

fn take(x: impl Fn(usize) -> f32, n: usize) -> Take {
    let x: Vec<f32> = (0..n).map(x).collect();
    Take::new(SR as f32, x.clone(), x)
}

fn sine(freq: f64, n: usize) -> Take {
    take(|i| (i as f64 * freq / SR * std::f64::consts::TAU).sin() as f32 * 0.5, n)
}

/// A second and a half of hits, at these seconds.
fn hits(at: &[f64], n: usize) -> Take {
    take(|i| {
        let t = i as f64 / SR;
        at.iter().filter(|a| t >= **a).map(|a| (-(t - a) / 0.03).exp() * ((t - a) * 900.0 * std::f64::consts::TAU).sin()).sum::<f64>() as f32 * 0.6
    }, n)
}

fn play(kind: &str, takes: &Takes, zones: Value, params: Value, notes: Value, steps: f32, tempo: f64) -> Vec<f64> {
    let mut p = Project::default();
    p.apply(&ops(json!([
        {"op": "tempo", "bpm": tempo}, {"op": "add", "kind": kind, "id": "x"}, {"op": "zones", "id": "x", "zones": zones}, {"op": "set", "id": "x", "params": params},
        {"op": "clip", "id": "x", "clip": 1, "start": 0, "len": steps, "notes": notes}
    ]))).unwrap();
    render(&p, takes, SR, 0.0, steps, 0.0, &["x"]).tracks.remove("x").unwrap()[0].clone()
}

fn level(x: &[f64]) -> f64 {
    10.0 * (x.iter().map(|x| x * x).sum::<f64>() / x.len().max(1) as f64).max(1e-15).log10()
}

/// Turns per second, counted where it goes up through 0.
fn pitch(x: &[f64]) -> f64 {
    let ups: Vec<usize> = (1..x.len()).filter(|&i| x[i - 1] < 0.0 && x[i] >= 0.0).collect();
    (ups.len() - 1) as f64 * SR / (ups[ups.len() - 1] - ups[0]) as f64
}

fn takes(all: Vec<(&str, Take)>) -> Takes {
    all.into_iter().map(|(n, t)| (n.to_string(), Arc::new(t))).collect()
}

#[test]
fn each_key_and_velocity_has_its_sample() {
    let t = takes(vec![("low", sine(200.0, 96000)), ("high", sine(1000.0, 96000)), ("hard", sine(3000.0, 96000))]);
    let zones = json!([{"take": "low", "high": 59, "root": 48}, {"take": "high", "low": 60, "root": 60, "hard": 0.6}, {"take": "hard", "low": 60, "root": 60, "soft": 0.7}]);
    for (key, vel, expected) in [(48, 0.5, 200.0), (60, 0.5, 1000.0), (60, 0.9, 3000.0), (72, 0.5, 2000.0), (36, 0.9, 100.0)] {
        let x = play("sampler", &t, zones.clone(), json!({}), json!([{"step": 0, "pitch": key, "len": 4, "vel": vel}]), 4.0, 120.0);
        let got = pitch(&x[2400..20000]);
        assert!((got / expected - 1.0).abs() < 0.005, "{key} at {vel}: {got}");
    }
    // between two that overlap there are both
    let both = json!([{"take": "low", "root": 60, "hard": 0.7}, {"take": "high", "root": 60, "soft": 0.3}]);
    let one = level(&play("sampler", &t, both.clone(), json!({"vel": 0}), json!([{"step": 0, "pitch": 60, "len": 4, "vel": 0.1}]), 4.0, 120.0)[2400..20000]);
    let two = level(&play("sampler", &t, both, json!({"vel": 0}), json!([{"step": 0, "pitch": 60, "len": 4, "vel": 0.5}]), 4.0, 120.0)[2400..20000]);
    assert!((one - two).abs() < 0.3, "{one} {two}");
}

#[test]
fn a_loop_goes_on_without_clicks_and_turns_are_taken() {
    // the loop does not fall in a whole number of turns: it needs its fade
    let t = takes(vec![("a", sine(440.0, 48000)), ("b", sine(1760.0, 48000))]);
    for looping in ["forward", "ping_pong"] {
        let x = play("sampler", &t, json!([{"take": "a", "looping": looping, "loop_start": 0.413, "loop_end": 0.777}]), json!({"fade": 0.5}), json!([{"step": 0, "pitch": 60, "len": 32}]), 32.0, 120.0);
        let jump = x[2000..180000].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
        // the steepest that this sine gets, at its level
        let top = x[2000..180000].iter().fold(0.0f64, |m, x| m.max(x.abs()));
        assert!(jump < top * 440.0 / SR * std::f64::consts::TAU * 1.6, "{looping}: {jump} {top}");
        assert!(level(&x[150000..180000]) > -30.0, "{looping} ends");
    }
    let turns = json!([{"take": "a", "turn": 1}, {"take": "b", "turn": 1}]);
    let x = play("sampler", &t, turns, json!({"decay": 0.05, "sustain": 0}), json!([{"step": 0, "pitch": 60, "len": 1}, {"step": 4, "pitch": 60, "len": 1}, {"step": 8, "pitch": 60, "len": 1}]), 12.0, 120.0);
    let got = [0, 1, 2].map(|i| pitch(&x[i * 24000 + 200..i * 24000 + 2600]).round());
    assert!((got[0] - 440.0).abs() < 5.0 && (got[1] - 1760.0).abs() < 9.0 && (got[2] - 440.0).abs() < 5.0, "{got:?}");
}

#[test]
fn the_hits_of_a_loop_are_found() {
    let at = [0.0, 0.25, 0.5, 0.625, 1.0, 1.25];
    let found = hits(&at, 72000).onsets(0.5);
    assert_eq!(found.len(), at.len(), "{found:?}");
    for (f, a) in found.iter().zip(at) {
        assert!((*f as f64 * 1.5 - a).abs() < 0.004, "{found:?}");
    }
}

/// When something louder than a tenth of the most starts, in seconds.
fn starts(x: &[f64]) -> Vec<f64> {
    let env: Vec<f64> = x.chunks(96).map(|c| c.iter().fold(0.0f64, |m, x| m.max(x.abs()))).collect();
    let top = env.iter().copied().fold(0.0, f64::max);
    (1..env.len()).filter(|&i| env[i] > top * 0.35 && env[i] > env[i - 1] * 2.0 && (i < 12 || env[i - 1] < top * 0.3)).map(|i| i as f64 * 96.0 / SR).collect()
}

#[test]
fn a_sliced_loop_follows_the_tempo() {
    // a bar at 160: it is played at 90
    let at = [0.0, 0.375, 0.75, 1.125];
    let loop_ = hits(&at, 72000);
    let slices = loop_.onsets(0.5);
    let t = takes(vec![("loop", loop_)]);
    for stretch in ["tails", "grains", "tape"] {
        let x = play("slicer", &t, json!([{"take": "loop", "slices": slices}]), json!({"stretch": stretch, "length": "1 bar"}), json!([]), 32.0, 90.0);
        let beat = 60.0 / 90.0;
        let got = starts(&x);
        for i in 1..8 {
            assert!(got.iter().any(|g| (g - i as f64 * beat).abs() < 0.008), "{stretch}: nothing in beat {i}: {got:?}");
        }
        assert!(got.len() <= 9, "{stretch}: too many hits: {got:?}");
    }
    // and with keys, each one has its piece
    let x = play("slicer", &t, json!([{"take": "loop", "slices": slices}]), json!({"plays": "with keys"}), json!([{"step": 4, "pitch": 38, "len": 2}]), 16.0, 120.0);
    assert!(level(&x[..23000]) < -100.0 && level(&x[24000..30000]) > -40.0);
}

#[test]
fn a_closed_hat_stops_the_open_one() {
    let t = Takes::new();
    let one = json!([{"step": 0, "pitch": 46, "len": 1}]);
    let two = json!([{"step": 0, "pitch": 46, "len": 1}, {"step": 1, "pitch": 42, "len": 1}]);
    let after = |notes| level(&play("pads", &t, json!([]), json!({"glue": 0, "room": 0, "p11_room": 0, "p7_room": 0}), notes, 8.0, 120.0)[15000..18000]);
    let (open, closed) = (after(one), after(two));
    assert!(open > closed + 12.0, "{open} {closed}");
}

#[test]
fn zones_are_checked() {
    let mut p = Project::default();
    p.apply(&ops(json!([{"op": "add", "kind": "sampler", "id": "x"}, {"op": "add", "kind": "synth", "id": "s"}]))).unwrap();
    assert!(p.apply(&ops(json!([{"op": "zones", "id": "s", "zones": [{"take": "a"}]}]))).is_err());
    p.apply(&ops(json!([{"op": "zones", "id": "x", "zones": [{"take": "a", "low": 90, "high": 10, "start": 2, "end": -1, "slices": [0.5, 0.1, 7]}]}]))).unwrap();
    let z = &p.module("x").unwrap().zones[0];
    assert!(z.low <= z.high && z.start < z.end && z.slices == [0.1, 0.5], "{z:?}");
    let again: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(again, p);
}

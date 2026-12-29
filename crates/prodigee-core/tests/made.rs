//! The instruments of the big round: what is particular of each one.

use prodigee_core::analysis::render;
use prodigee_core::library;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes};
use serde_json::{Value, json};
use std::sync::Arc;

const SR: f64 = 48000.0;

fn project(kind: &str, params: Value, notes: Value, steps: f32) -> Project {
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<_>>(json!([{"op": "tempo", "bpm": 120}, {"op": "add", "kind": kind, "id": "x"}, {"op": "set", "id": "x", "params": params}, {"op": "clip", "id": "x", "clip": 1, "start": 0, "len": steps, "notes": notes}])).unwrap()).unwrap();
    p
}

fn hear(p: &Project, takes: &mut Takes, steps: f32) -> [Vec<f64>; 2] {
    library::fill(p, takes);
    render(p, takes, SR, 0.0, steps, 0.0, &["x"]).tracks.remove("x").unwrap()
}

fn play(kind: &str, params: Value, notes: Value, steps: f32) -> Vec<f64> {
    hear(&project(kind, params, notes, steps), &mut Takes::new(), steps)[0].clone()
}

fn level(x: &[f64]) -> f64 {
    10.0 * (x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).max(1e-15).log10()
}

/// How loud one frequency is.
fn at(x: &[f64], f: f64) -> f64 {
    let (n, mut re, mut im) = (x.len() as f64, 0.0, 0.0);
    for (i, x) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
        let t = std::f64::consts::TAU * f * i as f64 / SR;
        re += x * t.cos() * w;
        im += x * t.sin() * w;
    }
    20.0 * (re.hypot(im) / x.len() as f64).max(1e-12).log10()
}

/// The hair catches the string once in each turn, in all of its register: the
/// harmonics of a saw.
#[test]
fn the_bow_makes_a_saw() {
    for pitch in [40, 52, 64, 79] {
        let x = play("rosin", json!({"body": "no wood", "vibrato": 0, "nerves": 0, "hall": 0}), json!([{"step": 0, "pitch": pitch, "len": 16, "vel": 0.8}]), 16.0);
        let f = 440.0 * ((pitch as f64 - 69.0) / 12.0f64).exp2();
        let near = |n: f64| (-6..=6).map(|c| at(&x[48000..81000], n * f * (c as f64 / 1200.0).exp2())).fold(-200.0, f64::max);
        let (one, two, three) = (near(1.0), near(2.0), near(3.0));
        assert!((-10.0..=-2.0).contains(&(two - one)) && (-14.0..=-4.0).contains(&(three - one)), "{pitch}: {:.1} {:.1}", two - one, three - one);
    }
}

/// A pop hits the frets, and with high strings it does not.
#[test]
fn a_string_hits_the_frets() {
    let bright = |action: f64| {
        let x = play("low_four", json!({"hand": "thumb and pop", "action": action, "squash": 0, "cones": 0, "tone": 1, "noise": 0}), json!([{"step": 0, "pitch": 50, "len": 8, "vel": 1.0}]), 8.0);
        let high: Vec<f64> = x[..9600].windows(2).map(|w| w[1] - w[0]).collect();
        level(&high) - level(&x[..9600])
    };
    assert!(bright(0.2) > bright(1.0) + 1.5, "{} {}", bright(0.2), bright(1.0));
}

/// A second note of the same string while the first is held is a hammer: it
/// does not start again.
#[test]
fn hammers_have_no_pluck() {
    let after = |ties: &str| {
        let x = play("low_four", json!({"ties": ties, "squash": 0, "cones": 0}), json!([{"step": 0, "pitch": 33, "len": 5, "vel": 0.9}, {"step": 4, "pitch": 35, "len": 4, "vel": 0.9}]), 8.0);
        level(&x[25000..36000]) - level(&x[12000..23000])
    };
    assert!(after("off") > after("on") + 1.0, "{} {}", after("off"), after("on"));
}

/// The nearest sines of B pull those of A.
#[test]
fn sines_fall_into_a_chord() {
    // the inharmonic ones of A go to the octaves of B
    let x = |mix: f64| play("lightyear", json!({"a_fall": 0, "a_space": 0.31, "between": "A falls to B", "mix": mix, "near": 6, "b_even": 1, "b_fine": 0, "loose": 0, "crowd": 0, "lens": "off", "hall": 0, "leave": 0}), json!([{"step": 0, "pitch": 57, "len": 16}]), 16.0);
    let (free, pulled) = (x(0.0), x(1.0));
    let ratio = |x: &[f64]| at(&x[40000..70000], 440.0) - at(&x[40000..70000], 220.0 * 2.55);
    assert!(ratio(&pulled) > ratio(&free) + 25.0, "{} {}", ratio(&pulled), ratio(&free));
}

/// Each corner is one sound, and the middle has all of them.
#[test]
fn the_point_goes_between_four_sounds() {
    // each corner an octave of a sine
    let sound = |x: f64, y: f64| play("crossroads", json!({"a_sound": "wave sine", "b_sound": "wave sine", "c_sound": "wave sine", "d_sound": "wave sine", "b_semi": 12, "c_semi": 24, "d_semi": 36, "a_wide": 0, "b_wide": 0, "c_wide": 0, "d_wide": 0, "d_cutoff": 18000, "b_cutoff": 18000, "x": x, "y": y, "hall": 0, "chorus": 0}), json!([{"step": 0, "pitch": 57, "len": 8}]), 8.0);
    for (n, (x, y)) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
        let s = sound(x, y);
        let all: Vec<f64> = (0..4).map(|k| at(&s[10000..40000], 220.0 * (1 << k) as f64)).collect();
        assert!((0..4).all(|k| k == n || all[k] < all[n] - 40.0), "{n}: {all:?}");
    }
    let s = sound(0.5, 0.5);
    let all: Vec<f64> = (0..4).map(|k| at(&s[10000..40000], 220.0 * (1 << k) as f64)).collect();
    assert!(all.iter().all(|a| (a - all[0]).abs() < 1.5), "{all:?}");
}

/// The knobs that choose a recorded sound bring its takes, and only those.
#[test]
fn a_knob_brings_its_recordings() {
    let p = project("neighbours", json!({"kit": "jazz", "kick_kit": "metal"}), json!([]), 4.0);
    let zones = library::zones(p.module("x").unwrap()).into_owned();
    assert!(zones.iter().any(|z| z.take.starts_with("library/jazz/")));
    assert!(zones.iter().filter(|z| z.low == 36).all(|z| z.take.starts_with("library/metal/")));
    assert!(!zones.iter().any(|z| z.take.starts_with("library/rock/")));
    // and nothing of it is written in the song
    assert!(p.module("x").unwrap().zones.is_empty());
}

/// The room comes later than the drum, the more the farther it is.
#[test]
fn the_room_is_far() {
    let first = |far: f64| {
        let x = play("neighbours", json!({"close": -60, "over": -60, "room": 0, "r_far": far, "r_crush": 0, "b_glue": 0, "b_dirt": 0, "wires": 0}), json!([{"step": 0, "pitch": 38, "len": 1, "vel": 1.0}]), 8.0);
        let top = x.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        x.iter().position(|x| x.abs() > top * 0.1).unwrap() as f64 / SR
    };
    let late = first(20.0) - first(3.0);
    assert!((late - 17.0 / 343.0).abs() < 0.006, "{late}");
}

/// Layers that take every second step answer each other.
#[test]
fn the_cushions_answer_each_other() {
    let params = json!({"l1_arp": "up", "l1_of": 2, "l1_pan": -1, "l1_release": 0.01, "l1_echo": 0, "l1_hall": 0, "l2_arp": "up", "l2_of": 2, "l2_late": 1, "l2_oct": 0, "l2_pan": 1, "l2_release": 0.01, "l2_echo": 0, "l2_hall": 0, "chorus": 0, "hall": 0});
    let p = project("plush", params, json!([{"step": 0, "pitch": 60, "len": 8}]), 8.0);
    let [l, r] = hear(&p, &mut Takes::new(), 8.0);
    for step in 0..8 {
        let part = step * 6000 + 600..step * 6000 + 3000;
        let (a, b) = (level(&l[part.clone()]), level(&r[part]));
        assert!(if step % 2 == 0 { a > b + 25.0 } else { b > a + 25.0 }, "{step}: {a:.1} {b:.1}");
    }
}

/// A take with cycles one after another is a table, and `shape` goes through it.
#[test]
fn a_take_is_a_wavetable() {
    // a sine, and then its third harmonic
    let tone: Vec<f32> = (0..4096).map(|i| (std::f32::consts::TAU * i as f32 / 2048.0 * if i < 2048 { 1.0 } else { 3.0 }).sin() * 0.5).collect();
    let mut takes = Takes::new();
    takes.insert("mine".into(), Arc::new(Take::new(48000.0, tone.clone(), tone)));
    let mut sound = |shape: f64| {
        let mut p = project("prism", json!({"a_engine": "own table", "a_shape": shape, "f1_type": "off", "drift": 0}), json!([{"step": 0, "pitch": 57, "len": 8}]), 8.0);
        p.apply(&serde_json::from_value::<Vec<_>>(json!([{"op": "sample", "id": "x", "take": "mine"}])).unwrap()).unwrap();
        hear(&p, &mut takes, 8.0)[0][10000..40000].to_vec()
    };
    let (one, two) = (sound(0.0), sound(1.0));
    assert!(at(&one, 220.0) > at(&one, 660.0) + 40.0, "{} {}", at(&one, 220.0), at(&one, 660.0));
    assert!(at(&two, 660.0) > at(&two, 220.0) + 40.0, "{} {}", at(&two, 660.0), at(&two, 220.0));
}

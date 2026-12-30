//! The effects, measured: a sound recorded in a track, the effect, and what
//! comes out of it.

use prodigee_core::analysis::render;
use prodigee_core::catalog::{CATALOG, SignalKind, Track};
use prodigee_core::dsp::{fft, to_db};
use prodigee_core::modules::equalizer;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes};
use serde_json::json;
use std::f64::consts::TAU;
use std::sync::Arc;

const SR: f64 = 48000.0;

fn sine(freq: f64, level: f64, seconds: f64) -> Vec<f64> {
    (0..(seconds * SR) as usize).map(|i| level * (TAU * freq * i as f64 / SR).sin()).collect()
}

fn noise(level: f64, seconds: f64, mut seed: u32) -> Vec<f64> {
    (0..(seconds * SR) as usize).map(|_| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as i32 as f64 / i32::MAX as f64 * level
    }).collect()
}

/// `tail`: seconds more, after the take ends.
fn through(kind: &str, params: serde_json::Value, x: &[f64], y: &[f64], tail: f64) -> [Vec<f64>; 2] {
    let mut p = Project::default();
    // a step is 6000 samples
    let len = x.len() as f64 / 6000.0;
    let ops: Vec<Op> = serde_json::from_value(json!([
        {"op": "tempo", "bpm": 120},
        {"op": "add", "kind": "audio", "id": "take"},
        {"op": "clip", "id": "take", "clip": 1, "start": 0, "len": len + 1.0, "audio": {"take": "t"}},
        {"op": "add", "kind": kind, "id": "fx", "params": params},
        {"op": "connect", "from": "take.out", "to": "fx.in"}
    ])).unwrap();
    p.apply(&ops).unwrap();
    let takes: Takes = [("t".to_string(), Arc::new(Take::of(SR, x, y)))].into();
    let mut r = render(&p, &takes, SR, 0.0, len as f32, tail as f32, &["fx"]);
    r.tracks.remove("fx").unwrap()
}

fn level(x: &[f64]) -> f64 {
    to_db((x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64).sqrt())
}

/// Decibels of a tone, relative to full scale.
fn tone(x: &[f64], freq: f64) -> f64 {
    let n = x.len() as f64;
    let (mut a, mut b) = (0.0, 0.0);
    for (i, x) in x.iter().enumerate() {
        let w = 0.42 - 0.5 * (TAU * i as f64 / n).cos() + 0.08 * (2.0 * TAU * i as f64 / n).cos();
        let t = TAU * freq * i as f64 / SR;
        a += *x * w * t.cos();
        b += *x * w * t.sin();
    }
    to_db((a * a + b * b).sqrt() * 2.0 / 0.42 / n)
}

/// Without anything of the effect, what comes out is what came in, and at its time.
#[test]
fn the_engine_makes_up_for_what_each_effect_takes() {
    let x = noise(0.4, 1.0, 77);
    let y = noise(0.4, 1.0, 99);
    for (kind, params) in [
        ("comp", json!({"mix": 0})),
        ("drive", json!({"mix": 0})),
        ("saturator", json!({"mix": 0})),
        ("tape", json!({"mix": 0})),
        ("reverb", json!({"mix": 0})),
        ("delay", json!({"mix": 0})),
        ("filter", json!({"mix": 0})),
        ("transient", json!({"mix": 0})),
        ("preamp", json!({"mix": 0})),
        ("mic", json!({"mix": 0})),
        ("heater", json!({"mix": 0})),
        ("exciter", json!({"mix": 0})),
        ("drum_bus", json!({"mix": 0})),
        ("skies", json!({"mix": 0})),
        ("ladders", json!({"mix": 0})),
        ("merry", json!({"mix": 0})),
        ("weather", json!({"mix": 0})),
        ("stereo", json!({})),
        ("grinder", json!({"mix": 0})),
        ("curves", json!({"mix": 0})),
        ("retro", json!({"mix": 0})),
        ("amp", json!({"mix": 0})),
        ("space", json!({"mix": 0})),
        ("echo", json!({"mix": 0})),
        ("unison", json!({"mix": 0})),
        ("gain", json!({})),
        ("pump", json!({"amount": 0})),
        ("eq", json!({})),
        ("equalizer", json!({})),
        ("equalizer", json!({"phase": "linear"})),
    ] {
        let [l, r] = through(kind, params, &x, &y, 0.0);
        let far = |a: &[f64], b: &[f64]| a.iter().zip(b).skip(2000).map(|(a, b)| (a - b).abs()).fold(0f64, f64::max);
        assert!(to_db(far(&l, &x)) < -80.0 && to_db(far(&r, &y)) < -80.0, "{kind}: {} {}", to_db(far(&l, &x)), to_db(far(&r, &y)));
    }
    // and with it, the sound is where it was
    let x = noise(0.02, 1.0, 5);
    for (kind, params) in [
        ("comp", json!({"threshold": 0})),
        ("drive", json!({"drive": 0, "level": 0, "tone": 18000})),
        ("saturator", json!({"drive": 0})),
        ("tape", json!({"drive": 0, "speed": "30 ips", "wow": 0, "flutter": 0, "bump": 0, "wear": 0})),
        ("limiter", json!({})),
        ("multiband", json!({})),
        ("preamp", json!({"drive": 0})),
        ("mic", json!({"mic": "clear condenser", "near": 30, "moves": 0, "walls": 0})),
        ("heater", json!({"heat": 0.25, "high": 1})),
        ("exciter", json!({})),
        ("density", json!({"amount": 0.1})),
        ("drum_bus", json!({"squash": 0, "punch": 0, "body": 0, "box_": 0, "snap": 0})),
        ("deesser", json!({"range": 0})),
        ("gate", json!({"threshold": -80})),
        ("heat", json!({"low_drive": 0, "mid_drive": 0, "high_drive": 0})),
        ("filter", json!({"a_type": "off"})),
    ] {
        let [l, _] = through(kind, params, &x, &x, 0.0);
        let alike = |lag: isize| (4000..40000).map(|i| l[(i as isize + lag) as usize] * x[i]).sum::<f64>();
        let best = (-250..250).max_by(|a, b| alike(*a).total_cmp(&alike(*b))).unwrap();
        assert!(best.abs() <= 1, "{kind} is {best} samples late");
        assert!((level(&l[4000..40000]) - level(&x[4000..40000])).abs() < 1.6, "{kind} changes the level of a soft sound: {}", level(&l[4000..40000]) - level(&x[4000..40000]));
    }
}

#[test]
fn compressors_follow_their_curve() {
    for style in ["clean", "glue"] {
        for (into, want) in [(-30.0, -30.0), (-20.0, -20.0), (-8.0, -17.0), (0.0, -15.0)] {
            let x = sine(1000.0, 10f64.powf(into / 20.0), 2.0);
            let [l, _] = through("comp", json!({"style": style, "threshold": -20, "ratio": 4, "knee": 0, "attack": 0.02, "release": 1}), &x, &x, 0.0);
            let have = tone(&l[60000..90000], 1000.0);
            assert!((have - want).abs() < 1.0, "{style}: {into} gives {have} and not {want}");
        }
    }
    // those that measure their own output
    for style in ["opto", "fet"] {
        let x = sine(1000.0, 1.0, 2.0);
        let [l, _] = through("comp", json!({"style": style, "threshold": -20, "ratio": 4, "attack": 0.01}), &x, &x, 0.0);
        let have = tone(&l[60000..90000], 1000.0);
        assert!((-17.0..-11.0).contains(&have), "{style}: {have}");
    }
}

/// How high a sound gets between its samples.
fn true_peak(x: &[f64]) -> f64 {
    let mut most = 0f64;
    for i in 40..x.len() - 40 {
        if x[i].abs() < 0.2 {
            continue;
        }
        for t in [0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875] {
            let y: f64 = (-32..32).map(|k| {
                let d = std::f64::consts::PI * (t - k as f64);
                x[(i as i64 + k) as usize] * d.sin() / d * (0.5 + 0.5 * (d / 33.0).cos())
            }).sum();
            most = most.max(y.abs());
        }
        most = most.max(x[i].abs());
    }
    most
}

#[test]
fn nothing_goes_over_the_ceiling() {
    // hits, noise, and a tone whose peaks fall between the samples
    let mut x = noise(0.5, 1.5, 3);
    for (i, x) in x.iter_mut().enumerate() {
        let t = (i % 12000) as f64 / SR;
        *x = *x * (-t * 40.0).exp() + 0.9 * (TAU * 12000.0 * i as f64 / SR + 0.785).sin() * if i % 24000 > 12000 { 1.0 } else { 0.1 } + (-t * 9.0).exp() * (TAU * 55.0 * t).sin();
    }
    x.iter_mut().for_each(|x| *x *= 0.35);
    for clip in [0, 4] {
        let [l, r] = through("limiter", json!({"gain": 10, "clip": clip, "ceiling": -1}), &x, &x, 0.0);
        assert_eq!(l, r);
        let peak = to_db(true_peak(&l));
        assert!((-1.7..-1.0).contains(&peak), "true peak {peak}");
        assert!(level(&l) > level(&x) + 1.0);
    }
}

/// Only harmonics, and a soft sound passes as it is.
#[test]
fn what_saturates_is_clean_and_keeps_the_level() {
    let harmonics = |kind: &str, params: serde_json::Value, freq: f64, db: f64| -> Vec<f64> {
        let x = sine(freq, 10f64.powf(db / 20.0), 1.5);
        let [l, _] = through(kind, params, &x, &x, 0.0);
        (1..=5).map(|h| tone(&l[20000..68000], freq * h as f64)).collect()
    };
    for (name, kind, params) in [
        ("tube", "saturator", json!({"kind": "tube", "drive": 6})),
        ("transformer", "saturator", json!({"kind": "transformer", "drive": 6})),
        ("console", "saturator", json!({"kind": "console", "drive": 6})),
        ("tape", "tape", json!({"drive": 6, "wow": 0, "flutter": 0, "bump": 0})),
    ] {
        for freq in [60.0, 1000.0] {
            let soft = harmonics(kind, params.clone(), freq, -40.0);
            let loud = harmonics(kind, params.clone(), freq, -10.0);
            println!("{name} {freq}: soft {soft:.1?}\n    loud {loud:.1?}");
            assert!((soft[0] + 40.0).abs() < 1.5, "{name} at {freq} Hz: {soft:?}");
            assert!(loud[0] < -9.0 && loud[0] > -17.0, "{name} at {freq} Hz: {loud:?}");
            let dirt = loud[1..].iter().fold(-200f64, |m, x| m.max(*x)) - loud[0];
            let clean = name == "transformer" && freq > 500.0;
            assert!(if clean { dirt < -45.0 } else { (-55.0..-12.0).contains(&dirt) }, "{name} at {freq} Hz: {dirt}");
        }
        // a high note: what does not belong to it is far below
        let mut all = params.clone();
        all["drive"] = json!(15);
        let x = sine(7000.0, 0.5, 1.5);
        let [l, _] = through(kind, all, &x, &x, 0.0);
        // where the harmonics over 24 kHz would come back
        for wrong in [1000.0, 6000.0, 8000.0, 13000.0, 15000.0, 20000.0] {
            let have = tone(&l[20000..68000], wrong) - tone(&l[20000..68000], 7000.0);
            assert!(have < -70.0, "{name}: {wrong} Hz at {have} dB");
        }
    }
}

#[test]
fn distortions_do_not_alias() {
    for shape in ["soft", "hard", "fold", "diode", "fuzz"] {
        let x = sine(5000.0, 0.5, 1.5);
        let [l, _] = through("drive", json!({"shape": shape, "drive": 18, "tone": 18000, "level": 0}), &x, &x, 0.0);
        let first = tone(&l[20000..68000], 5000.0);
        // 48000 - 9 · 5000 = 3000, 48000 - 7 · 5000 = 13000...
        for wrong in [3000.0, 13000.0, 2000.0, 7000.0, 8000.0, 12000.0] {
            let have = tone(&l[20000..68000], wrong) - first;
            println!("{shape} {wrong}: {have:.1}");
            assert!(have < -58.0, "{shape}: {wrong} Hz at {have} dB");
        }
    }
}

#[test]
fn the_equalizer_does_what_it_draws() {
    let params = json!({"b1_on": "on", "b2_on": "on", "b4_on": "on", "b6_on": "on", "b1_type": "low cut", "b1_slope": "24", "b1_freq": 80, "b2_freq": 300, "b2_gain": -6, "b2_q": 2, "b4_freq": 3000, "b4_gain": 5, "b6_freq": 9000, "b6_gain": 4, "level": -3});
    let spec = CATALOG.iter().find(|s| s.kind == "equalizer").unwrap();
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "add", "kind": "equalizer", "id": "fx", "params": params}])).unwrap()).unwrap();
    let values: Vec<f64> = spec.params.iter().map(|q| p.module("fx").unwrap().get(q) as f64).collect();
    for freq in [40.0, 80.0, 300.0, 1000.0, 3000.0, 9000.0, 16000.0] {
        let x = sine(freq, 0.1, 1.0);
        let [l, _] = through("equalizer", params.clone(), &x, &x, 0.0);
        let have = tone(&l[10000..46000], freq) + 20.0;
        let want = equalizer::response(&values, None, &[freq])[0];
        assert!((have - want).abs() < 0.3, "{freq}: {have} and not {want}");
    }
    // with linear phase the curve is the same, and nothing moves in time
    for phase in ["linear", "linear long", "linear short", "natural"] {
        let mut linear = params.clone();
        linear["phase"] = json!(phase);
        for freq in [80.0, 300.0, 1000.0, 3000.0, 9000.0, 16000.0] {
            if phase == "linear short" && freq < 1000.0 {
                continue;
            }
            let x = sine(freq, 0.1, 1.0);
            let [l, _] = through("equalizer", linear.clone(), &x, &x, 0.0);
            let want = equalizer::response(&values, None, &[freq])[0];
            let have = tone(&l[10000..39000], freq) + 20.0;
            assert!((have - want).abs() < 0.4, "{phase}, {freq}: {have} and not {want}");
            let gain = 10f64.powf(have / 20.0);
            let far = (10000..39000).map(|i| (l[i] - x[i] * gain).abs()).fold(0f64, f64::max);
            assert!(phase == "natural" || far < 0.1 * gain * 0.01, "{phase}, {freq}: the phase turns, {far}");
        }
    }
    // a dynamic band only acts on what is loud, and only in the middle
    let dynamic = json!({"b4_on": "on", "b4_freq": 2000, "b4_q": 1, "b4_range": -10, "b4_threshold": -30, "b4_side": "middle"});
    for (into, want, phase) in [(0.003, 0.0, "live"), (0.5, -10.0, "live"), (0.5, -10.0, "linear")] {
        let mut dynamic = dynamic.clone();
        dynamic["phase"] = json!(phase);
        let x = sine(2000.0, into, 1.0);
        let [l, _] = through("equalizer", dynamic.clone(), &x, &x, 0.0);
        let have = tone(&l[10000..46000], 2000.0) - to_db(into);
        assert!((have - want).abs() < 0.5, "{into}: {have}");
        let other: Vec<f64> = x.iter().map(|x| -x).collect();
        let [l, _] = through("equalizer", dynamic.clone(), &x, &other, 0.0);
        assert!((tone(&l[10000..46000], 2000.0) - to_db(into)).abs() < 0.1);
    }
}

/// Seconds that a band takes to fade 60 dB, by Schroeder's integral.
fn fade(x: &[f64], low: f64, high: f64) -> f64 {
    const N: usize = 1024;
    let power: Vec<f64> = x.as_chunks::<N>().0.iter().map(|part| {
        let mut re: Vec<f64> = part.iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (TAU * i as f64 / N as f64).cos())).collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        (1..N / 2).filter(|i| (low..high).contains(&(*i as f64 * SR / N as f64))).map(|i| (re[i] * re[i] + im[i] * im[i]) as f64).sum()
    }).collect();
    let mut left: Vec<f64> = power.iter().rev().scan(0.0, |sum, p| { *sum += p; Some(*sum) }).collect();
    left.reverse();
    let at = |db: f64| left.iter().position(|p| *p < left[0] * 10f64.powf(db / 10.0)).unwrap_or(left.len()) as f64;
    (at(-35.0) - at(-5.0)) * 2.0 * N as f64 / SR
}

#[test]
fn the_reverb_lasts_what_it_says_and_does_not_ring() {
    let mut click = vec![0.0; 4800];
    // a clip takes 3 ms to come in
    click[1000] = 1.0;
    for space in ["hall", "room", "plate", "chamber", "cathedral"] {
        for decay in [0.8f64, 3.0] {
            let params = json!({"space": space, "decay": decay, "low_decay": 1.5, "high_decay": 0.3, "damp": 4000, "early": 0, "low_cut": 10, "high_cut": 20000, "mix": 1, "predelay": 0});
            let [l, r] = through("reverb", params, &click, &click, decay * 1.7);
            let (low, mid, high) = (fade(&l, 60.0, 130.0), fade(&l, 600.0, 1500.0), fade(&l, 10000.0, 16000.0));
            println!("{space} {decay}: {low:.2} {mid:.2} {high:.2}");
            assert!((mid / decay - 1.0).abs() < 0.2, "{space}: {mid} s and not {decay}");
            assert!(low > mid * 1.1 && high < mid * 0.75, "{space}: {low} {mid} {high}");
            let (a, b) = (&l[4800..], &r[4800..]);
            let alike = a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>() / (a.iter().map(|a| a * a).sum::<f64>() * b.iter().map(|a| a * a).sum::<f64>()).sqrt();
            assert!(alike.abs() < 0.25, "{space}: both sides are alike, {alike}");
        }
    }
    // in a long tail, no frequency stands out over those around it
    let [l, _] = through("reverb", json!({"space": "hall", "decay": 4, "high_decay": 1, "early": 0, "mix": 1}), &click, &click, 3.0);
    const N: usize = 32768;
    let mut re: Vec<f64> = l[24000..24000 + N].iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (TAU * i as f64 / N as f64).cos())).collect();
    let mut im = vec![0.0; N];
    fft(&mut re, &mut im);
    let power: Vec<f64> = (0..N / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect();
    let most = (200..10000).map(|i| {
        let around = power[i - 150..i + 150].iter().sum::<f64>() / 300.0;
        10.0 * (power[i] / around).log10()
    }).fold(0f64, f64::max);
    println!("the highest over its neighbours: {most:.1} dB");
    // for a tail that is pure noise, chance gives some 10 dB
    assert!(most < 14.0, "it rings: {most}");
}

#[test]
fn shimmer_and_freeze_do_not_get_out_of_hand() {
    let mut x = noise(0.5, 6.0, 9);
    x[96000..].fill(0.0);
    let [l, _] = through("reverb", json!({"decay": 30, "shimmer": 1, "size": 1.5, "mix": 1, "high_decay": 1}), &x, &x, 4.0);
    println!("shimmer: {:.1} {:.1} {:.1}", level(&l[48000..96000]), level(&l[200000..248000]), level(&l[400000..448000]));
    assert!(l.iter().all(|x| x.abs() < 4.0));
    assert!(level(&l[400000..448000]) < level(&l[200000..248000]) + 0.5);
    let [l, _] = through("reverb", json!({"decay": 20, "freeze": "on", "early": 0, "mix": 1}), &x, &x, 0.0);
    assert!(level(&l) < -80.0, "frozen from the start there is nothing inside: {}", level(&l));
}

#[test]
fn the_bands_add_up_to_the_same() {
    for freq in [50.0, 160.0, 700.0, 2800.0, 9000.0] {
        let x = sine(freq, 0.01, 1.0);
        let [l, _] = through("multiband", json!({}), &x, &x, 0.0);
        let have = tone(&l[10000..46000], freq) + 40.0;
        assert!(have.abs() < 0.1, "{freq}: {have}");
    }
}

#[test]
fn hits_get_harder_and_tails_shorter() {
    let x: Vec<f64> = noise(0.5, 2.0, 21).iter().enumerate().map(|(i, x)| x * (-((i % 24000) as f64) / 5000.0).exp()).collect();
    let part = |y: &[f64], from: usize, to: usize| (1..4).map(|k| level(&y[k * 24000 + from..k * 24000 + to])).sum::<f64>() / 3.0;
    let [hard, _] = through("transient", json!({"attack": 1}), &x, &x, 0.0);
    let [short, _] = through("transient", json!({"sustain": -1}), &x, &x, 0.0);
    let hit = part(&hard, 40, 400) - part(&x, 40, 400);
    let after = part(&hard, 6000, 12000) - part(&x, 6000, 12000);
    let tail = part(&short, 8000, 16000) - part(&x, 8000, 16000);
    println!("hit {hit:.1}, after it {after:.1}, tail {tail:.1}");
    assert!(hit > 3.0 && after.abs() < 1.5 && tail < -3.0);
}

/// Everything at once: it still has to leave room for the song.
#[test]
fn the_equalizer_is_affordable_at_its_worst() {
    let x = noise(0.3, 4.0, 1);
    for (name, phase, spectral) in [("live", "live", false), ("natural", "natural", false), ("long", "linear long", false), ("spectral", "live", true), ("all", "linear long", true)] {
        let mut full = json!({"phase": phase, "character": "warm"});
        for n in 1..=24 {
            for (key, value) in [("on", json!("on")), ("slope", json!("24")), ("freq", json!(30 * n * n)), ("gain", json!(3)), ("range", json!(-6)), ("spectral", json!(if spectral { "on" } else { "off" })), ("auto", json!("on"))] {
                full[format!("b{n}_{key}")] = value;
            }
        }
        let start = std::time::Instant::now();
        through("equalizer", full, &x, &x, 0.0);
        let spent = start.elapsed().as_secs_f32() / 4.0;
        println!("worst, {name}: {:.1} % of a core", spent * 100.0);
        assert!(spent < 0.4, "{name}: {spent}");
    }
}

/// What each one costs, with the knobs that it has at first.
#[test]
fn effects_are_affordable() {
    let x = noise(0.3, 4.0, 1);
    // all of its bands, moving, over a filter of linear phase
    let mut full = json!({"phase": "linear"});
    for n in 1..=12 {
        for (key, value) in [("on", json!("on")), ("type", json!("bell")), ("freq", json!(60 * n * n)), ("gain", json!(3)), ("range", json!(-6))] {
            full[format!("b{n}_{key}")] = value;
        }
    }
    for s in CATALOG.iter().filter(|s| s.track == Track::None && s.inputs.first().is_some_and(|p| p.key == "in" && p.signal == SignalKind::Audio) && !s.outputs.is_empty()) {
        let time = |kind: &str| {
            let start = std::time::Instant::now();
            through(kind, if kind == "equalizer" { full.clone() } else { json!({}) }, &x, &x, 0.0);
            start.elapsed().as_secs_f32() / 4.0
        };
        let spent = (time(s.kind) - time("eq")).max(0.0);
        println!("{}: {:.1} % of a core", s.kind, spent * 100.0);
        assert!(spent < 0.25, "{}: {spent}", s.kind);
    }
}

/// A preset changes the sound, and not how loud it is.
#[test]
fn presets_keep_the_level() {
    // the drums and the bass of the demo, as they get to an effect
    let demo = prodigee_core::demo::project();
    let mut r = render(&demo, &Takes::new(), SR, 64.0, 32.0, 0.0, &["drums", "bass"]);
    let [drums, bass] = ["drums", "bass"].map(|id| r.tracks.remove(id).unwrap()[0].clone());
    let x: Vec<f64> = drums.iter().zip(&bass).map(|(a, b)| a * 0.5 + b * 0.6).collect();
    let loud = |x: &[f64]| prodigee_core::analysis::measure(&[x.to_vec(), x.to_vec()], SR).loudness_lufs;
    let before = loud(&x);
    // the vocoder and the corrector need a voice, the pump and the gates are to
    // take something away, and the rolls are to be played
    let jobs: Vec<_> = CATALOG.iter().filter(|s| s.inputs.first().is_some_and(|p| p.key == "in") && !["vocoder", "tuner", "harmony", "pump", "trigate"].contains(&s.kind)).flat_map(|s| s.presets().iter().map(move |p| (*s, p))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(12, |n| (n.get() / 2).max(2)) {
            scope.spawn(|| {
                while let Some((s, p)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let params: serde_json::Map<_, _> = s.preset(p.name).unwrap().iter().map(|(p, v)| (p.key.to_string(), json!(v))).collect();
                    let [l, _] = through(s.kind, params.into(), &x, &x, 0.0);
                    let change = loud(&l) - before;
                    println!("{:<11} {:<22} {change:>6.1} dB", s.kind, p.name);
                    // these listen to something else, or are louder on purpose
                    let special = ["Pump with the kick", "Louder drums", "Voice plate", "Behind the voice", "Roll in eighths", "Never ends", "Loud", "For a dance floor", "Very loud", "As loud as it goes", "Only the sides", "Middle and sides"].contains(&p.name);
                    // and those of a desk or an equalizer are for a track that is not this one
                    let far = if ["channel", "eq", "equalizer", "gain", "stereo"].contains(&s.kind) { 15.0 } else { 5.0 };
                    if !special && change.abs() > far {
                        wrong.lock().unwrap().push(p.name);
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn the_deesser_only_acts_on_the_esses() {
    // a voice: a vowel, an ess and a vowel, and the same whispered
    let hiss = noise(1.0, 2.0, 41);
    for loud in [1.0, 0.05] {
        let ess = |i: usize| (40000..46000).contains(&i);
        let mut soft = 0.0f64;
        let x: Vec<f64> = (0..90000).map(|i| {
            let t = i as f64 / SR * TAU;
            let vowel = 0.3 * (180.0 * t).sin() + 0.15 * (540.0 * t).sin() + 0.05 * (2520.0 * t).sin();
            // noise around 7 kHz
            soft += (hiss[i] - soft) * 0.25;
            let high = soft * (7000.0 * t).sin() * 4.0;
            loud * if ess(i) { high * 0.12 } else { vowel }
        }).collect();
        for mode in ["split", "wide"] {
            let [l, _] = through("deesser", json!({"mode": mode, "range": 10, "threshold": -20}), &x, &x, 0.0);
            let change = |from: usize, to: usize| level(&l[from..to]) - level(&x[from..to]);
            assert!(change(20000, 39000).abs() < 0.2, "{mode}, {loud}: the vowel moves {}", change(20000, 39000));
            assert!((-11.0..-6.0).contains(&change(41000, 45500)), "{mode}, {loud}: the ess moves {}", change(41000, 45500));
        }
    }
}

#[test]
fn the_gate_keeps_the_hits_and_not_what_is_between() {
    // a hit every half second over a soft noise
    let room = noise(0.004, 3.0, 8);
    let x: Vec<f64> = (0..144000).map(|i| {
        let t = (i % 24000) as f64 / SR;
        room[i] + 0.7 * (-t * 45.0).exp() * (t * 1200.0).cos()
    }).collect();
    let [l, _] = through("gate", json!({"threshold": -26, "range": 50, "release": 0.04, "hold": 0.02}), &x, &x, 0.0);
    for hit in 1..5 {
        let at = hit * 24000;
        // whole from its first sample
        assert!((level(&l[at..at + 480]) - level(&x[at..at + 480])).abs() < 0.2, "{}", level(&l[at..at + 480]) - level(&x[at..at + 480]));
        assert!(level(&l[at + 16000..at + 23000]) < level(&x[at + 16000..at + 23000]) - 35.0);
    }
    let [l, _] = through("gate", json!({"threshold": -30, "ratio": 2, "range": 90}), &sine(1000.0, 0.01, 2.0), &sine(1000.0, 0.01, 2.0), 0.0);
    let have = tone(&l[40000..90000], 1000.0);
    assert!((have + 50.0).abs() < 1.5, "10 dB under, twice as far: {have}");
}

#[test]
fn each_band_has_its_own_dirt() {
    // the lows with drive and the rest clean: a tone of the highs stays as it was
    let x: Vec<f64> = sine(60.0, 0.4, 1.5).iter().zip(sine(8000.0, 0.1, 1.5)).map(|(a, b)| a + b).collect();
    let [l, _] = through("heat", json!({"low_drive": 24, "mid_drive": 0, "mid_mix": 0, "high_drive": 0, "high_mix": 0}), &x, &x, 0.0);
    let part = &l[20000..68000];
    assert!(tone(part, 180.0) - tone(part, 60.0) > -14.0, "{}", tone(part, 180.0) - tone(part, 60.0));
    assert!((tone(part, 8000.0) + 20.0).abs() < 0.3 && tone(part, 8120.0) < -75.0, "{} {}", tone(part, 8000.0), tone(part, 8120.0));
    // and no style folds back
    for style in ["warm", "tube", "clip", "diode", "fold", "fuzz"] {
        let x = sine(6750.0, 0.5, 1.5);
        let [l, _] = through("heat", json!({"high_style": style, "high_drive": 12}), &x, &x, 0.0);
        let part = &l[20000..68000];
        let first = tone(part, 6750.0);
        for wrong in [750.0, 5250.0, 12000.0] {
            let have = tone(part, wrong) - first;
            assert!(have < -58.0, "{style}: {wrong} Hz at {have} dB");
        }
    }
}

#[test]
fn the_filter_moves() {
    use prodigee_core::modules::filter;
    // still, it does what it draws
    for (at, kind) in ["off", "low 12", "low 24", "band", "high 12", "high 24", "notch"].iter().enumerate() {
        for freq in [250.0, 1000.0, 1300.0, 5000.0] {
            let x = sine(freq, 0.1, 1.0);
            let [l, _] = through("filter", json!({"a_type": kind, "a_cutoff": 1000, "a_reso": 0.4}), &x, &x, 0.0);
            let have = tone(&l[10000..46000], freq) + 20.0;
            let want = filter::response(at, 1000.0, 0.4, freq);
            assert!((have - want).abs() < 0.4 || want < -40.0 && have < -40.0, "{kind} at {freq}: {have} and not {want}");
        }
    }
    // the envelope opens it when it is loud
    for (into, open) in [(0.01, false), (0.7, true)] {
        let x = sine(3000.0, into, 1.0);
        let [l, _] = through("filter", json!({"a_cutoff": 400, "a_env": 4}), &x, &x, 0.0);
        let change = level(&l[20000..46000]) - level(&x[20000..46000]);
        assert!(if open { change > -6.0 } else { change < -25.0 }, "{into}: {change}");
    }
    // in time: at 120, a cycle of 1/4 is half a second
    let x = noise(0.2, 3.0, 3);
    let [l, _] = through("filter", json!({"a_cutoff": 800, "a_lfo": 3, "shape": "square", "sync": "1/4"}), &x, &x, 0.0);
    for beat in 0..5 {
        let at = beat * 24000;
        assert!(level(&l[at + 2000..at + 11000]) > level(&l[at + 14000..at + 23000]) + 10.0);
    }
}

fn equalizer_values(params: &serde_json::Value) -> Vec<f64> {
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "add", "kind": "equalizer", "id": "fx", "params": params}])).unwrap()).unwrap();
    let m = p.module("fx").unwrap();
    m.spec().params.iter().map(|q| m.get(q) as f64).collect()
}

/// Every type with every slope, against its drawing, which is that of the analog one.
#[test]
fn every_slope_does_what_it_draws() {
    const N: usize = 16384;
    let mut x = vec![0.0; N + 9600];
    x[1000] = 0.5;
    let mut worst = (0f64, String::new());
    for kind in ["bell", "low shelf", "high shelf", "low cut", "high cut", "notch", "band pass", "tilt", "flat tilt", "all pass"] {
        for slope in ["6", "12", "18", "24", "36", "48", "72", "96", "wall"] {
            if kind.contains("tilt") && slope != "12" {
                continue;
            }
            for (freq, gain, q) in [(200.0, 9.0, 0.8), (1000.0, -12.0, 0.8), (6000.0, 6.0, 1.5), (1000.0, 6.0, 0.3)] {
                let params = json!({"b1_on": "on", "b1_type": kind, "b1_slope": slope, "b1_freq": freq, "b1_gain": gain, "b1_q": q});
                let [l, _] = through("equalizer", params.clone(), &x, &x, 0.0);
                let (mut re, mut im) = (l[1000..1000 + N].to_vec(), vec![0.0; N]);
                assert!(re.iter().all(|x| x.abs() < 20.0), "{kind} {slope} {freq} {gain} {q} is out of hand");
                fft(&mut re, &mut im);
                let ks: Vec<usize> = (0..40).map(|i| (14.0 * 400f64.powf(i as f64 / 39.0)) as usize).collect();
                let freqs: Vec<f64> = ks.iter().map(|k| *k as f64 * SR / N as f64).collect();
                for ((k, f), want) in ks.iter().zip(&freqs).zip(equalizer::response(&equalizer_values(&params), None, &freqs)) {
                    let have = to_db(re[*k].hypot(im[*k]) / 0.5);
                    let off = (have - want).abs();
                    // far down in a skirt, a couple of decibels are nothing
                    let off = if want < -9.0 { off * 0.4 } else { off };
                    if want > -30.0 && off > worst.0 {
                        worst = (off, format!("{kind} {slope}, {freq} Hz, {gain} dB, Q {q}: at {f:.0} Hz {have:.2} and not {want:.2}"));
                    }
                    assert!(want > -30.0 || have < -24.0, "{kind} {slope} at {f}: {have} and not {want}");
                }
            }
        }
    }
    println!("{worst:?}");
    assert!(worst.0 < 1.0, "{worst:?}");
}

/// The middle, the sides, left and right, also when the filter is one for all.
#[test]
fn each_band_works_where_it_is_told() {
    let (x, y) = (sine(1000.0, 0.2, 1.0), sine(1000.0, 0.1, 1.0));
    for phase in ["live", "linear", "natural"] {
        for (side, want) in [("left", [0.4, 0.1]), ("right", [0.2, 0.2]), ("middle", [0.35, 0.25]), ("sides", [0.25, 0.05])] {
            let params = json!({"phase": phase, "b1_on": "on", "b1_type": "bell", "b1_freq": 1000, "b1_gain": 6.0206, "b1_side": side});
            let [l, r] = through("equalizer", params, &x, &y, 0.0);
            for (have, want) in [l, r].iter().zip(want) {
                assert!((tone(&have[10000..40000], 1000.0) - to_db(want)).abs() < 0.05, "{phase} {side}: {} and not {}", tone(&have[10000..40000], 1000.0), to_db(want));
            }
        }
    }
}

#[test]
fn a_spectral_band_only_moves_what_jumps_out() {
    // a noise with a whistle inside of the band
    let x: Vec<f64> = noise(0.1, 2.0, 21).iter().zip(sine(3000.0, 0.25, 2.0)).map(|(a, b)| a + b).collect();
    let base = json!({"b1_on": "on", "b1_type": "bell", "b1_freq": 3000, "b1_q": 0.4, "b1_range": -12, "b1_spectral": "on"});
    let mut auto = base.clone();
    auto["b1_auto"] = json!("on");
    let mut fixed = base.clone();
    fixed["b1_threshold"] = json!(-30);
    let clean = through("equalizer", json!({}), &x, &x, 0.0);
    for (name, params) in [("auto", auto), ("fixed", fixed)] {
        let [l, r] = through("equalizer", params, &x, &x, 0.0);
        assert!(l.iter().zip(&r).all(|(a, b)| (a - b).abs() < 1e-5));
        let part = 40000..80000;
        let whistle = tone(&l[part.clone()], 3000.0) - tone(&clean[0][part.clone()], 3000.0);
        // the noise near it, without the whistle
        let near = |x: &[f64]| {
            let mut re = x[40000..56384].to_vec();
            re.iter_mut().enumerate().for_each(|(i, x)| *x *= 0.5 - 0.5 * (TAU * i as f64 / 16384.0).cos());
            let mut im = vec![0.0; 16384];
            fft(&mut re, &mut im);
            let sum: f64 = (1100..1350).chain(700..950).map(|k| re[k].powi(2) + im[k].powi(2)).sum();
            10.0 * sum.log10()
        };
        let around = near(&l) - near(&clean[0]);
        println!("{name}: whistle {whistle:.1}, around {around:.1}");
        assert!(whistle < -8.0 && around > -2.0, "{name}: whistle {whistle}, around {around}");
    }
    // with nothing to move, it gives what it got, and in time
    let soft = noise(0.003, 1.0, 5);
    let mut still = base;
    still["b1_threshold"] = json!(0);
    let [l, _] = through("equalizer", still, &soft, &soft, 0.0);
    let far = (4000..44000).map(|i| (l[i] - soft[i]).abs()).fold(0f64, f64::max);
    assert!(far < 1e-5, "{far}");
}

#[test]
fn a_band_can_listen_to_another_track() {
    let mut p = Project::default();
    let ops = json!([
        {"op": "tempo", "bpm": 120},
        {"op": "add", "kind": "audio", "id": "pad"}, {"op": "add", "kind": "audio", "id": "voice"},
        {"op": "clip", "id": "pad", "clip": 1, "start": 0, "len": 16, "audio": {"take": "pad"}},
        {"op": "clip", "id": "voice", "clip": 1, "start": 0, "len": 16, "audio": {"take": "voice"}},
        {"op": "add", "kind": "equalizer", "id": "fx", "params": {"b1_on": "on", "b1_type": "bell", "b1_freq": 2000, "b1_range": -9, "b1_key": "sidechain", "b1_threshold": -40}},
        {"op": "connect", "from": "pad.out", "to": "fx.in"}, {"op": "connect", "from": "voice.out", "to": "fx.sidechain"}
    ]);
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    let pad = sine(2000.0, 0.2, 2.0);
    // the voice only sings in the second half
    let voice: Vec<f64> = sine(2000.0, 0.5, 2.0).iter().enumerate().map(|(i, x)| if i < 48000 { 0.0 } else { *x }).collect();
    let takes: Takes = [("pad", pad), ("voice", voice)].map(|(n, x)| (n.to_string(), Arc::new(Take::of(SR, &x, &x)))).into();
    let [l, _] = render(&p, &takes, SR, 0.0, 16.0, 0.0, &["fx"]).tracks.remove("fx").unwrap();
    let (before, after) = (tone(&l[10000..40000], 2000.0), tone(&l[60000..90000], 2000.0));
    assert!((before - to_db(0.2)).abs() < 0.05 && (after - before + 9.0).abs() < 0.3, "{before} {after}");
}

#[test]
fn the_character_does_not_alias() {
    for character in ["subtle", "warm"] {
        let [soft, loud] = [0.01, 0.5].map(|level| {
            let x = sine(6750.0, level, 1.5);
            let [l, _] = through("equalizer", json!({"character": character}), &x, &x, 0.0);
            [6750.0, 13500.0, 20250.0, 750.0, 5250.0].map(|f| tone(&l[20000..68000], f))
        });
        println!("{character}: {soft:.0?} {loud:.0?}");
        assert!((soft[0] + 40.0).abs() < 0.2);
        assert!(loud[1].max(loud[2]) - loud[0] > -50.0 && loud[3].max(loud[4]) - loud[0] < -65.0, "{character}: {loud:?}");
    }
}

/// A sound that went through an equalizer is taken back to what it was.
#[test]
fn a_balance_is_matched() {
    use prodigee_core::tone::{balance, between, far, ops_to_match};
    let start = noise(0.2, 6.0, 77);
    let params = json!({"b1_on": "on", "b1_type": "low shelf", "b1_freq": 150, "b1_gain": 5, "b2_on": "on", "b2_freq": 700, "b2_gain": -6, "b2_q": 1.2, "b3_on": "on", "b3_freq": 3500, "b3_gain": 5, "b3_q": 2, "b4_on": "on", "b4_type": "high shelf", "b4_freq": 9000, "b4_gain": -4});
    let [l, r] = through("equalizer", params, &start, &start, 0.0);
    let (from, to) = (balance(&[start.clone(), start.clone()], SR), balance(&[l.clone(), r.clone()], SR));
    let begin = std::time::Instant::now();
    let bands = between(&from, &to, 8);
    println!("{:?} in {:?}", bands, begin.elapsed());
    assert!(bands.len() <= 8 && far(&from, &to) > 2.5);

    // and inside of a song, with a recording as the model
    let mut p = Project::default();
    let ops = json!([
        {"op": "tempo", "bpm": 120}, {"op": "add", "kind": "audio", "id": "a"},
        {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 48, "audio": {"take": "raw"}},
        {"op": "add", "kind": "equalizer", "id": "fx", "params": {"b9_on": "on", "b9_gain": 12}},
        {"op": "connect", "from": "a.out", "to": "fx.in"}
    ]);
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    let takes: Takes = [("raw".to_string(), Arc::new(Take::of(SR, &start, &start))), ("model".to_string(), Arc::new(Take::of(SR, &l, &r)))].into();
    let ops = ops_to_match(&p, &takes, "fx", "model", 8).unwrap();
    p.apply(&ops).unwrap();
    let out = render(&p, &takes, SR, 0.0, 48.0, 0.0, &["fx"]).tracks.remove("fx").unwrap();
    let left = far(&balance(&out, SR), &to);
    println!("from {:.2} dB to {left:.2}", far(&from, &to));
    assert!(left < 0.6, "{left}");
    assert!(ops_to_match(&p, &takes, "fx", "nothing", 8).is_err() && ops_to_match(&p, &takes, "a", "model", 8).is_err());
}

/// Songs from when the slopes were in the name of the types.
#[test]
fn old_equalizers_sound_the_same() {
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "add", "kind": "equalizer", "id": "fx"}])).unwrap()).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&p.to_json()).unwrap();
    let module = json["modules"].as_array_mut().unwrap().iter_mut().find(|m| m["id"] == "fx").unwrap();
    module["params"] = json!({"b1_on": 1, "b1_type": 5, "b1_freq": 80, "b2_on": 1, "b2_type": 7, "b2_freq": 9000, "b3_type": 0, "b3_gain": 4, "b3_on": 1, "speed": 2});
    let p = Project::from_json(&json.to_string()).unwrap();
    let m = p.module("fx").unwrap();
    let show = |key: &str| m.spec().param(key).unwrap().show(m.get(m.spec().param(key).unwrap()));
    assert_eq!(["b1_type", "b1_slope", "b2_type", "b2_slope", "b3_type", "b3_gain", "b3_attack"].map(show), ["low cut", "48", "high cut", "24", "bell", "4.00 dB", "0.50 x"]);
    let again = Project::from_json(&p.to_json()).unwrap();
    assert_eq!(p, again);
}

#[test]
fn the_new_dirt_does_not_alias() {
    let x = sine(5000.0, 0.5, 1.5);
    for (kind, params) in [
        ("preamp", json!({"drive": 15})),
        ("mic", json!({"mic": "bullet", "push": 20, "moves": 0})),
        ("heater", json!({"heat": 0.8})),
        ("density", json!({"amount": 1, "curve": 0})),
        ("exciter", json!({"air": 1})),
        ("drum_bus", json!({"dirt": 0.8, "clip": 4})),
        ("merry", json!({"speed": "stop", "drive": 0.8})),
        ("weather", json!({"a_drive": 18, "c_filter": "off"})),
        ("weather", json!({"a_bend": "corners", "a_drive": 15, "b_mix": 0, "c_filter": "off"})),
        ("weather", json!({"a_bend": "one side", "a_drive": 18, "b_mix": 0, "c_filter": "off"})),
    ] {
        let [l, _] = through(kind, params, &x, &x, 0.0);
        let first = tone(&l[20000..68000], 5000.0);
        for wrong in [3000.0, 13000.0, 2000.0, 7000.0, 8000.0, 12000.0] {
            let have = tone(&l[20000..68000], wrong) - first;
            assert!(have < -60.0, "{kind}: {wrong} Hz at {have} dB");
        }
    }
}

/// It gets louder, and the peaks stay under the ceiling.
#[test]
fn density_is_louder_and_not_higher() {
    let x = noise(0.9, 1.0, 3);
    let top = |x: &[f64]| x[4000..40000].iter().fold(0f64, |m, v| m.max(v.abs()));
    let soft = noise(0.4, 1.0, 3);
    let of = |x: &[f64], amount: f64, bands: &str| through("density", json!({"amount": amount, "level": 0, "bands": bands}), x, x, 0.0)[0].clone();
    for bands in ["one", "three"] {
        let (none, full) = (of(&soft, 0.0, bands), of(&soft, 1.0, bands));
        println!("{bands}: {:.1} dB, {:.2} to {:.2}", level(&full) - level(&none), top(&none), top(&full));
        assert!(level(&full[4000..40000]) > level(&none[4000..40000]) + 2.0);
        assert!(top(&of(&x, 1.0, bands)) < 1.5);
    }
}

/// Half of what the light took comes back at once, and the rest later the more
/// it has worked.
#[test]
fn the_light_lets_go_in_two_times() {
    let after = |loud: f64| {
        let mut x = sine(1000.0, 0.8, loud);
        x.extend(sine(1000.0, 0.004, 3.0));
        let [l, _] = through("comp", json!({"style": "light", "threshold": -30, "ratio": 6}), &x, &x, 0.0);
        let from = (loud * SR) as usize;
        let at = |s: f64| level(&l[from + (s * SR) as usize..from + ((s + 0.03) * SR) as usize]);
        (at(0.25), at(0.8), at(2.7))
    };
    let (short, long) = (after(0.3), after(5.0));
    println!("{short:.1?} {long:.1?}");
    assert!(short.2 - short.0 > 1.5 && long.2 - long.0 > 1.5, "it comes back slowly");
    assert!(short.2 - long.2 > 2.0, "it remembers");
}

/// Harmonics over what there is, the same for what is loud and what is soft.
#[test]
fn the_exciter_makes_highs() {
    for db in [-10.0, -40.0] {
        let x = sine(4000.0, 10f64.powf(db / 20.0), 1.5);
        let [l, _] = through("exciter", json!({"air": 0.6, "freq": 3000}), &x, &x, 0.0);
        let have = tone(&l[20000..68000], 8000.0) - tone(&l[20000..68000], 4000.0);
        assert!((-45.0..-12.0).contains(&have), "{db}: {have}");
    }
}

#[test]
fn each_band_has_its_own_hits() {
    // a low tone that stays under short noises
    let hiss = noise(0.5, 2.0, 9);
    let x: Vec<f64> = sine(80.0, 0.3, 2.0).iter().zip(&hiss).enumerate().map(|(i, (a, b))| a + b * (-((i % 12000) as f64) / 2400.0).exp()).collect();
    let fine = |x: &[f64]| { let mut last = 0.0; let y: Vec<f64> = x.iter().map(|v| { let d = v - last; last = *v; d }).collect(); level(&y[24000..90000]) };
    let of = |p: serde_json::Value| through("transient", p, &x, &x, 0.0)[0].clone();
    let (none, cut) = (of(json!({"bands": "two"})), of(json!({"bands": "two", "high_sustain": -1})));
    assert!(fine(&cut) < fine(&none) - 1.0, "{} {}", fine(&cut), fine(&none));
    assert!((tone(&cut[24000..90000], 80.0) - tone(&none[24000..90000], 80.0)).abs() < 0.7);
}

/// A new song has it on, and its low cut keeps the kick from moving the rest.
#[test]
fn the_bus_compressor_is_there() {
    let p = Project::fresh();
    let on = |key: &str| { let m = &p.modules[0]; m.get(m.spec().param(key).unwrap()) };
    assert!(on("comp_on") == 1.0 && on("comp_release") == 4.0);
    let of = |freq: f64, cut: f64, mix: f64| {
        let x = sine(freq, 0.7, 1.5);
        let mut p = Project::fresh();
        let ops: Vec<Op> = serde_json::from_value(json!([
            {"op": "tempo", "bpm": 120}, {"op": "add", "kind": "audio", "id": "take"},
            {"op": "clip", "id": "take", "clip": 1, "start": 0, "len": 13, "audio": {"take": "t"}},
            {"op": "set", "id": "out", "params": {"comp_threshold": -24, "comp_cut": cut, "comp_mix": mix}},
            {"op": "connect", "from": "take.out", "to": "out.return1"}])).unwrap();
        p.apply(&ops).unwrap();
        let takes: Takes = [("t".to_string(), Arc::new(Take::of(SR, &x, &x)))].into();
        level(&render(&p, &takes, SR, 0.0, 12.0, 0.0, &["out"]).tracks["out"][0][40000..70000])
    };
    assert!(of(1000.0, 20.0, 1.0) < of(1000.0, 20.0, 0.0) - 4.0);
    assert!(of(45.0, 250.0, 1.0) > of(45.0, 20.0, 1.0) + 4.0);
}

/// A dark and quiet mix ends as loud as it was asked, brighter and under its ceiling.
#[test]
fn the_song_is_finished_by_listening() {
    let mut p = prodigee_core::demo::project();
    let ops: Vec<Op> = serde_json::from_value(json!([
        {"op": "set", "id": "out", "params": {"volume": 0, "comp_on": "off"}},
        {"op": "add", "kind": "eq", "id": "dark", "params": {"high": -9}},
        {"op": "add", "kind": "finisher", "id": "end"},
        {"op": "connect", "from": "out.insert_send", "to": "dark.in"},
        {"op": "connect", "from": "dark.out", "to": "end.in"},
        {"op": "connect", "from": "end.out", "to": "out.insert_return"}])).unwrap();
    p.apply(&ops).unwrap();
    let takes = Takes::new();
    std::thread::scope(|scope| for lufs in [-14.0, -9.0] {
        let (p, takes) = (&p, &takes);
        scope.spawn(move || {
        let mut q = p.clone();
        let ops = prodigee_core::modules::finisher::ops_to_finish(&q, takes, "end", lufs).unwrap();
        q.apply(&ops).unwrap();
        let sound = render(&q, takes, SR, 0.0, q.end(), 0.0, &["out"]).tracks.remove("out").unwrap();
        let now = prodigee_core::analysis::measure(&sound, SR);
        let end = q.module("end").unwrap();
        let of = |key: &str| end.get(end.spec().param(key).unwrap());
        println!("{lufs}: {} LUFS, peak {}, air {}, gain {}", now.loudness_lufs, now.peak_db, of("air"), of("gain"));
        assert!((now.loudness_lufs - lufs).abs() < 1.2, "{}", now.loudness_lufs);
        assert!(sound.iter().map(|x| to_db(true_peak(x))).fold(-90.0, f64::max) < -0.8);
        assert!(of("air") > 0.0);
        });
    });
    assert!(prodigee_core::modules::finisher::ops_to_finish(&p, &takes, "dark", -10.0).is_err());
}

#[test]
fn each_sky_lasts_what_it_says() {
    let mut click = vec![0.0; 4800];
    click[1000] = 1.0;
    for sky in ["horizon", "steel", "gold", "glass", "distance", "spring", "cloud"] {
        for decay in [1.5f64, 5.0] {
            let params = json!({"sky": sky, "size": 0.4, "decay": decay, "high_decay": 0.4, "damp": 5000, "low_cut": 10, "high_cut": 20000, "mix": 1, "predelay": 0});
            let [l, r] = through("skies", params, &click, &click, decay * 1.6);
            let (mid, high) = (fade(&l, 500.0, 1500.0), fade(&l, 9000.0, 14000.0));
            println!("{sky} {decay}: {mid:.2} {high:.2}");
            assert!((mid / decay - 1.0).abs() < 0.3, "{sky}: {mid} s and not {decay}");
            assert!(high < mid, "{sky}: {mid} {high}");
            let (a, b) = (&l[4800..], &r[4800..]);
            let alike = a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>() / (a.iter().map(|a| a * a).sum::<f64>() * b.iter().map(|a| a * a).sum::<f64>()).sqrt();
            assert!(alike.abs() < if sky == "spring" { 0.8 } else { 0.35 }, "{sky}: both sides are alike, {alike}");
        }
    }
}

#[test]
fn walls_are_cut_and_what_goes_backwards_grows() {
    let mut click = vec![0.0; 4800];
    click[1000] = 1.0;
    let of = |params: serde_json::Value| through("skies", params, &click, &click, 1.5)[0].clone();
    let l = of(json!({"sky": "gated", "decay": 0.4, "mix": 1, "predelay": 0}));
    let part = |l: &[f64], from: f64, to: f64| level(&l[1000 + (from * SR) as usize..1000 + (to * SR) as usize]);
    assert!((part(&l, 0.05, 0.15) - part(&l, 0.25, 0.35)).abs() < 5.0 && part(&l, 0.6, 0.8) < part(&l, 0.25, 0.35) - 30.0, "{} {} {}", part(&l, 0.05, 0.15), part(&l, 0.25, 0.35), part(&l, 0.6, 0.8));
    let l = of(json!({"sky": "backwards", "decay": 0.8, "mix": 1, "predelay": 0}));
    assert!(part(&l, 0.6, 0.78) > part(&l, 0.1, 0.3) + 12.0 && part(&l, 1.1, 1.3) < part(&l, 0.6, 0.78) - 30.0);
    let l = of(json!({"sky": "horizon", "rise": 0.8, "decay": 2, "mix": 1, "predelay": 0}));
    assert!(part(&l, 0.45, 0.65) > part(&l, 0.0, 0.12) + 4.0, "it does not rise: {} {}", part(&l, 0.45, 0.65), part(&l, 0.0, 0.12));
}

#[test]
fn a_ladder_goes_to_its_note_without_fluttering() {
    // a chord: the pieces have to match for all of its notes
    let x: Vec<f64> = (0..96000).map(|i| [220.0, 277.18, 329.63].iter().map(|f| 0.12 * (TAU * f * i as f64 / SR).sin()).sum()).collect();
    for semis in [-12, -5, 3, 7, 12] {
        let up = 2f64.powf(semis as f64 / 12.0);
        let [l, _] = through("ladders", json!({"a_semi": semis, "a_pan": 0, "b_level": -60, "mix": 1}), &x, &x, 0.0);
        let l = &l[40000..88000];
        let right = [220.0, 277.18, 329.63].map(|f| (-4..=4).map(|h| tone(l, f * up + h as f64)).fold(-200.0, f64::max));
        let wrong = [220.0f64, 277.18, 329.63].map(|f| tone(l, f * up * 1.03).max(tone(l, f * up * 0.97)));
        println!("{semis}: {right:.1?} {wrong:.1?} {:.1}", level(l) - level(&x));
        for (right, wrong) in right.iter().zip(wrong) {
            assert!(*right > -26.5 && wrong < right - 12.0, "{semis}: {right} {wrong}");
        }
    }
    let hit: Vec<f64> = (0..96000).map(|i| if i < 2000 { 0.5 * (TAU * 500.0 * i as f64 / SR).sin() } else { 0.0 }).collect();
    // each repeat, one octave more
    let [l, _] = through("ladders", json!({"a_semi": 12, "a_delay": 0.4, "a_back": 0.7, "a_pan": 0, "b_level": -60, "mix": 1}), &hit, &hit, 0.0);
    let near = |from: f64, freq: f64| { let a = (from * SR) as usize; tone(&l[a..a + 6000], freq) };
    assert!(near(0.4, 1000.0) > near(0.4, 2000.0) + 10.0 && near(0.84, 2000.0) > near(0.84, 1000.0) + 10.0, "{} {} {} {}", near(0.4, 1000.0), near(0.4, 2000.0), near(0.84, 2000.0), near(0.84, 1000.0));
}

#[test]
fn the_box_turns() {
    let x = sine(3000.0, 0.3, 6.0);
    let [l, r] = through("merry", json!({"speed": "fast", "quick": 6, "horn_time": 0.1, "drive": 0, "wood": 0}), &x, &x, 0.0);
    // six times a second it is louder, and not at the same time in both sides
    let slow = |x: &[f64]| -> Vec<f64> { x[96000..].as_chunks::<480>().0.iter().map(|c| level(c)).collect() };
    let (a, b) = (slow(&l), slow(&r));
    let (most, least) = (a.iter().copied().fold(f64::MIN, f64::max), a.iter().copied().fold(f64::MAX, f64::min));
    assert!(most - least > 6.0, "{most} {least}");
    let peaks = a.windows(3).filter(|w| w[1] > w[0] && w[1] >= w[2] && w[1] > most - 1.5).count() as f64 / (a.len() as f64 / 100.0);
    assert!((peaks - 6.18).abs() < 0.6, "{peaks} turns in a second");
    assert!(a.iter().zip(&b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) > 3.0);
}

/// Whatever is chosen, the storm stays inside: every curve with every route, all
/// back into itself.
#[test]
fn bad_weather_does_not_get_out_of_hand() {
    let x = noise(0.6, 0.7, 6);
    let spec = prodigee_core::catalog::spec("weather").unwrap();
    let names = |key: &str| match spec.param(key).unwrap().scale { prodigee_core::catalog::Scale::Choice(names) => names, _ => panic!() };
    std::thread::scope(|scope| {
        for (n, bend) in names("a_bend").iter().enumerate() {
            let (x, routes, filters) = (&x, names("route"), names("a_filter"));
            scope.spawn(move || {
                for (k, route) in routes.iter().enumerate() {
                    for back in [0.0, 1.0, -1.0] {
                        let filter = filters[(n + k) % filters.len()];
                        let [l, r] = through("weather", json!({"route": route, "a_bend": bend, "a_drive": 42, "b_bend": bend, "b_drive": 20, "a_filter": filter, "a_reso": 1, "b_filter": "peak", "b_reso": 1, "back": back, "a_level": 12}), x, x, 0.5);
                        let top = l.iter().chain(&r).fold(0.0f64, |m, x| m.max(x.abs()));
                        assert!(top.is_finite() && top < 32.0, "{bend}, {route}, {filter}, {back}: {top}");
                        let mean = l[l.len() - 12000..].iter().sum::<f64>() / 12000.0;
                        assert!(mean.abs() < 0.05, "{bend}, {route}, {back}: it stands at {mean}");
                    }
                }
            });
        }
    });
}

/// Near it there are more lows, and more with one that hears both sides; turned
/// away it loses highs; and one takes away the color of another.
#[test]
fn a_microphone_hears_from_where_it_is() {
    let at = |freq: f64, params: &[(&str, serde_json::Value)]| {
        let mut all = json!({"moves": 0, "walls": 0, "mic": "studio condenser", "near": 30});
        params.iter().for_each(|(k, v)| all[k] = v.clone());
        let x = sine(freq, 0.05, 1.5);
        tone(&through("mic", all, &x, &x, 0.0)[0][20000..68000], freq) - tone(&x[20000..68000], freq)
    };
    let lows = |shape: &str| at(100.0, &[("near", json!(3)), ("shape", json!(shape))]) - at(100.0, &[("shape", json!(shape))]);
    let (round, front, both) = (lows("all around"), lows("the front"), lows("both sides"));
    println!("near, at 100 Hz: {round:.1} {front:.1} {both:.1} dB");
    assert!(round.abs() < 0.5 && (5.0..14.0).contains(&front) && both > front + 1.5);
    assert!((at(4000.0, &[("near", json!(3))]) - at(4000.0, &[])).abs() < 1.0, "only the lows");
    let turned = [200.0, 1000.0, 5000.0, 10000.0, 15000.0].map(|f| at(f, &[("angle", json!(70))]) - at(f, &[]));
    println!("turned: {turned:.1?}");
    for name in ["clear condenser", "old valve", "bright valve", "studio condenser", "ribbon", "stage dynamic", "radio dynamic", "bullet", "telephone"] {
        let of = |f: f64| at(f, &[("mic", json!(name))]);
        println!("{name:17} {}", [60.0, 120.0, 250.0, 500.0, 1000.0, 2000.0, 3000.0, 5000.0, 8000.0, 10000.0, 14000.0].map(|f| format!("{:6.1}", of(f))).join(""));
    }
    assert!(turned[1].abs() < 1.0 && turned[3] < -3.0);
    let same = |f: f64| at(f, &[("mic", json!("stage dynamic")), ("from", json!("stage dynamic"))]);
    assert!((same(5000.0) - same(1000.0)).abs() < 1.0 && at(5000.0, &[("mic", json!("stage dynamic"))]) - at(1000.0, &[("mic", json!("stage dynamic"))]) > 3.0);
    // who moves is heard to move, and always in the same way
    let x = sine(1000.0, 0.05, 8.0);
    let moved = |much: f64| through("mic", json!({"moves": much, "walls": 0}), &x, &x, 0.0)[0].clone();
    let swing = |y: &[f64]| { let l: Vec<f64> = y[24000..].chunks(12000).filter(|c| c.len() == 12000).map(level).collect(); l.iter().cloned().fold(f64::MIN, f64::max) - l.iter().cloned().fold(f64::MAX, f64::min) };
    let (still, some, much) = (swing(&moved(0.0)), swing(&moved(0.15)), swing(&moved(1.0)));
    println!("moves: {still:.2} {some:.2} {much:.2} dB");
    assert!(still < 0.05 && (0.2..3.0).contains(&some) && much > 3.0 && moved(1.0) == moved(1.0));
}

/// A knob of lows moves the lows and one of highs the highs, and not the other
/// way around, in all that has them.
#[test]
fn lows_are_lows_and_highs_are_highs() {
    let ends = |x: &[f64]| { let far = |f: f64| (0..6).map(|i| 10f64.powf(tone(&x[20000..68000], f * (1.0 + 0.021 * i as f64)) / 10.0)).sum::<f64>().log10() * 10.0; (far(45.0), far(13000.0)) };
    let x = noise(0.05, 1.5, 12);
    for (kind, base, low, high) in [
        ("preamp", json!({"drive": 0, "iron": 0}), "low", "high"),
        ("heater", json!({"heat": 0}), "low", "high"),
        ("finisher", json!({"glue": 0, "even": 0, "color": 0, "cut": 10}), "low", "air"),
        ("drum_bus", json!({"squash": 0, "punch": 0, "body": 0, "box_": 0, "snap": 0}), "", "snap"),
        ("eq", json!({}), "low", "high"),
        ("channel", json!({"eq_on": "on"}), "lf", "hf"),
    ] {
        let of = |key: &str, v: f64| { let mut p = base.clone(); if !key.is_empty() { p[key] = json!(v); } ends(&through(kind, p, &x, &x, 0.0)[0]) };
        let (none, lows, highs) = (of("", 0.0), of(low, 4.0), of(high, 4.0));
        println!("{kind}: low {:+.1} {:+.1}, high {:+.1} {:+.1}", lows.0 - none.0, lows.1 - none.1, highs.0 - none.0, highs.1 - none.1);
        assert!(low.is_empty() || lows.0 - none.0 > lows.1 - none.1 + 2.0, "{kind} {low}");
        assert!(highs.1 - none.1 > highs.0 - none.0 + 2.0, "{kind} {high}");
    }
    // and the instruments
    for (kind, low, high, pitch) in [("piano", "bass", "treble", 33), ("low_four", "bass", "treble", 28), ("neighbours", "b_low", "b_high", 36)] {
        let of = |key: &str, v: f64| {
            let mut p = Project::default();
            let ops = json!([{"op": "add", "kind": kind, "id": "one"}, {"op": "clip", "id": "one", "clip": 1, "start": 0, "len": 32, "notes": [{"step": 0, "pitch": pitch, "len": 16}, {"step": 0, "pitch": pitch + 2, "len": 16}]}]);
            p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
            if !key.is_empty() {
                p.apply(&[Op::set("one", key, v as f32)]).unwrap();
            }
            let mut takes = Default::default();
            prodigee_core::library::fill(&p, &mut takes);
            let out = render(&p, &takes, SR, 0.0, 16.0, 0.0, &["one"]).tracks.remove("one").unwrap();
            let b = prodigee_core::analysis::measure(&out, SR).bands_db;
            b["2 bass 60-200"].max(b["1 sub 20-60"]) - b["5 high mid 2k-6k"]
        };
        let none = of("", 0.0);
        println!("{kind}: {none:.1}, bass {:.1}, treble {:.1}", of(low, 6.0), of(high, 6.0));
        assert!(of(low, 6.0) > none + 0.5 && of(high, 6.0) < none - 0.5, "{kind}");
    }
}

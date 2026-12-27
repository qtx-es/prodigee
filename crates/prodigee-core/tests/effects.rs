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

const SR: f32 = 48000.0;

fn sine(freq: f64, level: f64, seconds: f64) -> Vec<f32> {
    (0..(seconds * SR as f64) as usize).map(|i| (level * (TAU * freq * i as f64 / SR as f64).sin()) as f32).collect()
}

fn noise(level: f32, seconds: f32, mut seed: u32) -> Vec<f32> {
    (0..(seconds * SR) as usize).map(|_| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as i32 as f32 / i32::MAX as f32 * level
    }).collect()
}

/// `tail`: seconds more, after the take ends.
fn through(kind: &str, params: serde_json::Value, x: &[f32], y: &[f32], tail: f32) -> [Vec<f32>; 2] {
    let mut p = Project::default();
    // a step is 6000 samples
    let len = x.len() as f32 / 6000.0;
    let ops: Vec<Op> = serde_json::from_value(json!([
        {"op": "tempo", "bpm": 120},
        {"op": "add", "kind": "audio", "id": "take"},
        {"op": "clip", "id": "take", "clip": 1, "start": 0, "len": len + 1.0, "audio": {"take": "t"}},
        {"op": "add", "kind": kind, "id": "fx", "params": params},
        {"op": "connect", "from": "take.out", "to": "fx.in"}
    ])).unwrap();
    p.apply(&ops).unwrap();
    let takes: Takes = [("t".to_string(), Arc::new(Take::new(SR, x.to_vec(), y.to_vec())))].into();
    let mut r = render(&p, &takes, SR, 0.0, len, tail, &["fx"]);
    r.tracks.remove("fx").unwrap()
}

fn level(x: &[f32]) -> f32 {
    to_db((x.iter().map(|x| (x * x) as f64).sum::<f64>() / x.len() as f64).sqrt() as f32)
}

/// Decibels of a tone, relative to full scale.
fn tone(x: &[f32], freq: f64) -> f32 {
    let n = x.len() as f64;
    let (mut a, mut b) = (0.0, 0.0);
    for (i, x) in x.iter().enumerate() {
        let w = 0.42 - 0.5 * (TAU * i as f64 / n).cos() + 0.08 * (2.0 * TAU * i as f64 / n).cos();
        let t = TAU * freq * i as f64 / SR as f64;
        a += *x as f64 * w * t.cos();
        b += *x as f64 * w * t.sin();
    }
    to_db(((a * a + b * b).sqrt() * 2.0 / 0.42 / n) as f32)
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
        ("transient", json!({"mix": 0})),
        ("stereo", json!({})),
        ("eq", json!({})),
        ("equalizer", json!({})),
    ] {
        let [l, r] = through(kind, params, &x, &y, 0.0);
        let far = |a: &[f32], b: &[f32]| a.iter().zip(b).skip(2000).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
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
    ] {
        let [l, _] = through(kind, params, &x, &x, 0.0);
        let alike = |lag: isize| (4000..40000).map(|i| (l[(i as isize + lag) as usize] * x[i]) as f64).sum::<f64>();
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
            assert!((have - want as f32).abs() < 1.0, "{style}: {into} gives {have} and not {want}");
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
fn true_peak(x: &[f32]) -> f32 {
    let mut most = 0f32;
    for i in 40..x.len() - 40 {
        if x[i].abs() < 0.2 {
            continue;
        }
        for t in [0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875] {
            let y: f64 = (-32..32).map(|k| {
                let d = std::f64::consts::PI * (t - k as f64);
                x[(i as i64 + k) as usize] as f64 * d.sin() / d * (0.5 + 0.5 * (d / 33.0).cos())
            }).sum();
            most = most.max(y.abs() as f32);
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
        let t = (i % 12000) as f32 / SR;
        *x = *x * (-t * 40.0).exp() + 0.9 * (TAU as f32 * 12000.0 * i as f32 / SR + 0.785).sin() * if i % 24000 > 12000 { 1.0 } else { 0.1 } + (-t * 9.0).exp() * (TAU as f32 * 55.0 * t).sin();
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
    let harmonics = |kind: &str, params: serde_json::Value, freq: f64, db: f64| -> Vec<f32> {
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
            let dirt = loud[1..].iter().fold(-200f32, |m, x| m.max(*x)) - loud[0];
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
    let params = json!({"b1_type": "low cut 24", "b1_freq": 80, "b2_freq": 300, "b2_gain": -6, "b2_q": 2, "b4_freq": 3000, "b4_gain": 5, "b6_freq": 9000, "b6_gain": 4, "level": -3});
    let spec = CATALOG.iter().find(|s| s.kind == "equalizer").unwrap();
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "add", "kind": "equalizer", "id": "fx", "params": params}])).unwrap()).unwrap();
    let values: Vec<f32> = spec.params.iter().map(|q| p.module("fx").unwrap().get(q)).collect();
    for freq in [40.0, 80.0, 300.0, 1000.0, 3000.0, 9000.0, 16000.0] {
        let x = sine(freq, 0.1, 1.0);
        let [l, _] = through("equalizer", params.clone(), &x, &x, 0.0);
        let have = tone(&l[10000..46000], freq) + 20.0;
        let want = equalizer::response(&values, None, &[freq as f32])[0];
        assert!((have - want).abs() < 0.3, "{freq}: {have} and not {want}");
    }
    // a dynamic band only acts on what is loud, and only in the middle
    let dynamic = json!({"b4_freq": 2000, "b4_q": 1, "b4_range": -10, "b4_threshold": -30, "b4_side": "middle"});
    for (into, want) in [(0.003, 0.0), (0.5, -10.0)] {
        let x = sine(2000.0, into, 1.0);
        let [l, _] = through("equalizer", dynamic.clone(), &x, &x, 0.0);
        let have = tone(&l[10000..46000], 2000.0) - to_db(into as f32);
        assert!((have - want).abs() < 0.5, "{into}: {have}");
        let other: Vec<f32> = x.iter().map(|x| -x).collect();
        let [l, _] = through("equalizer", dynamic.clone(), &x, &other, 0.0);
        assert!((tone(&l[10000..46000], 2000.0) - to_db(into as f32)).abs() < 0.1);
    }
}

/// Seconds that a band takes to fade 60 dB, by Schroeder's integral.
fn fade(x: &[f32], low: f32, high: f32) -> f32 {
    const N: usize = 1024;
    let power: Vec<f64> = x.as_chunks::<N>().0.iter().map(|part| {
        let mut re: Vec<f32> = part.iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (TAU as f32 * i as f32 / N as f32).cos())).collect();
        let mut im = vec![0.0; N];
        fft(&mut re, &mut im);
        (1..N / 2).filter(|i| (low..high).contains(&(*i as f32 * SR / N as f32))).map(|i| (re[i] * re[i] + im[i] * im[i]) as f64).sum()
    }).collect();
    let mut left: Vec<f64> = power.iter().rev().scan(0.0, |sum, p| { *sum += p; Some(*sum) }).collect();
    left.reverse();
    let at = |db: f64| left.iter().position(|p| *p < left[0] * 10f64.powf(db / 10.0)).unwrap_or(left.len()) as f32;
    (at(-35.0) - at(-5.0)) * 2.0 * N as f32 / SR
}

#[test]
fn the_reverb_lasts_what_it_says_and_does_not_ring() {
    let mut click = vec![0.0; 4800];
    // a clip takes 3 ms to come in
    click[1000] = 1.0;
    for space in ["hall", "room", "plate", "chamber", "cathedral"] {
        for decay in [0.8f32, 3.0] {
            let params = json!({"space": space, "decay": decay, "low_decay": 1.5, "high_decay": 0.3, "damp": 4000, "early": 0, "low_cut": 10, "high_cut": 20000, "mix": 1, "predelay": 0});
            let [l, r] = through("reverb", params, &click, &click, decay * 1.7);
            let (low, mid, high) = (fade(&l, 60.0, 130.0), fade(&l, 600.0, 1500.0), fade(&l, 10000.0, 16000.0));
            println!("{space} {decay}: {low:.2} {mid:.2} {high:.2}");
            assert!((mid / decay - 1.0).abs() < 0.2, "{space}: {mid} s and not {decay}");
            assert!(low > mid * 1.1 && high < mid * 0.75, "{space}: {low} {mid} {high}");
            let (a, b) = (&l[4800..], &r[4800..]);
            let alike = a.iter().zip(b).map(|(a, b)| (a * b) as f64).sum::<f64>() / (a.iter().map(|a| (a * a) as f64).sum::<f64>() * b.iter().map(|a| (a * a) as f64).sum::<f64>()).sqrt();
            assert!(alike.abs() < 0.25, "{space}: both sides are alike, {alike}");
        }
    }
    // in a long tail, no frequency stands out over those around it
    let [l, _] = through("reverb", json!({"space": "hall", "decay": 4, "high_decay": 1, "early": 0, "mix": 1}), &click, &click, 3.0);
    const N: usize = 32768;
    let mut re: Vec<f32> = l[24000..24000 + N].iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (TAU as f32 * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0.0; N];
    fft(&mut re, &mut im);
    let power: Vec<f32> = (0..N / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect();
    let most = (200..10000).map(|i| {
        let around = power[i - 150..i + 150].iter().sum::<f32>() / 300.0;
        10.0 * (power[i] / around).log10()
    }).fold(0f32, f32::max);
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
    let x: Vec<f32> = noise(0.5, 2.0, 21).iter().enumerate().map(|(i, x)| x * (-((i % 24000) as f32) / 5000.0).exp()).collect();
    let part = |y: &[f32], from: usize, to: usize| (1..4).map(|k| level(&y[k * 24000 + from..k * 24000 + to])).sum::<f32>() / 3.0;
    let [hard, _] = through("transient", json!({"attack": 1}), &x, &x, 0.0);
    let [short, _] = through("transient", json!({"sustain": -1}), &x, &x, 0.0);
    let hit = part(&hard, 40, 400) - part(&x, 40, 400);
    let after = part(&hard, 6000, 12000) - part(&x, 6000, 12000);
    let tail = part(&short, 8000, 16000) - part(&x, 8000, 16000);
    println!("hit {hit:.1}, after it {after:.1}, tail {tail:.1}");
    assert!(hit > 3.0 && after.abs() < 1.5 && tail < -3.0);
}

/// What each one costs, with the knobs that it has at first.
#[test]
fn effects_are_affordable() {
    let x = noise(0.3, 4.0, 1);
    for s in CATALOG.iter().filter(|s| s.track == Track::None && s.inputs.first().is_some_and(|p| p.key == "in" && p.signal == SignalKind::Audio) && !s.outputs.is_empty()) {
        let time = |kind: &str| {
            let start = std::time::Instant::now();
            through(kind, json!({}), &x, &x, 0.0);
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
    let x: Vec<f32> = drums.iter().zip(&bass).map(|(a, b)| a * 0.5 + b * 0.6).collect();
    let loud = |x: &[f32]| prodigee_core::analysis::measure(&[x.to_vec(), x.to_vec()], SR).loudness_lufs;
    let before = loud(&x);
    let mut wrong = Vec::new();
    for s in CATALOG.iter().filter(|s| s.inputs.first().is_some_and(|p| p.key == "in") && !s.presets.is_empty()) {
        for p in s.presets {
            let params: serde_json::Map<_, _> = s.preset(p.name).unwrap().iter().map(|(p, v)| (p.key.to_string(), json!(v))).collect();
            let [l, _] = through(s.kind, params.into(), &x, &x, 0.0);
            let change = loud(&l) - before;
            println!("{:<11} {:<22} {change:>6.1} dB", s.kind, p.name);
            // these listen to something else, or are louder on purpose
            let special = ["Pump with the kick", "Louder drums", "Voice plate", "Behind the voice"].contains(&p.name);
            if !special && change.abs() > 5.0 {
                wrong.push(p.name);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

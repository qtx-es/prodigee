//! The effects that change what a sound is: vocoder, pitch, gates, spaces, echoes.

use prodigee_core::analysis::render;
use prodigee_core::dsp::{fft, to_db};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes};
use serde_json::{Value, json};
use std::f64::consts::TAU;
use std::sync::Arc;

const SR: f64 = 48000.0;

fn seconds(n: f64, f: impl Fn(f64) -> f64) -> Vec<f64> {
    (0..(n * SR) as usize).map(|i| f(i as f64 / SR)).collect()
}

fn noise(level: f64, n: f64, seed: u32) -> Vec<f64> {
    let mut noise = prodigee_core::dsp::Noise::new(seed);
    (0..(n * SR) as usize).map(|_| noise.tick() * level).collect()
}

/// A saw, as a voice more or less: 20 harmonics.
fn saw(freq: f64, n: f64) -> Vec<f64> {
    seconds(n, |t| (1..20).map(|k| (TAU * freq * k as f64 * t).sin() / k as f64).sum::<f64>() * 0.2)
}

/// Through a module, with another sound in a second input. A step is 6000 samples.
fn through(kind: &str, params: Value, x: &[f64], other: Option<(&str, &[f64])>, extra: Value, out: &str) -> [Vec<f64>; 2] {
    let mut p = Project::default();
    let len = x.len() as f64 / 6000.0;
    let mut ops = json!([
        {"op": "tempo", "bpm": 120},
        {"op": "add", "kind": "audio", "id": "take"},
        {"op": "clip", "id": "take", "clip": 1, "start": 0, "len": len, "audio": {"take": "t"}},
        {"op": "add", "kind": kind, "id": "fx", "params": params},
        {"op": "connect", "from": "take.out", "to": "fx.in"}
    ]);
    let list = ops.as_array_mut().unwrap();
    let mut takes: Takes = [("t".to_string(), Arc::new(Take::of(SR, x, x)))].into();
    if let Some((port, y)) = other {
        takes.insert("o".into(), Arc::new(Take::of(SR, y, y)));
        list.extend(json!([
            {"op": "add", "kind": "audio", "id": "other"},
            {"op": "clip", "id": "other", "clip": 1, "start": 0, "len": len, "audio": {"take": "o"}},
            {"op": "connect", "from": "other.out", "to": format!("fx.{port}")}
        ]).as_array().unwrap().clone());
    }
    list.extend(extra.as_array().unwrap().clone());
    let list: Vec<Op> = serde_json::from_value(ops).unwrap();
    // what is not the main output is heard through a mixer
    p.apply(&list).unwrap();
    let id = if out == "out" { "fx" } else { out };
    if let Some(ir) = p.module("fx").unwrap().sample.clone() {
        takes.insert(ir, Arc::new(Take::of(SR, &noise(1.0, 0.4, 5).iter().enumerate().map(|(i, x)| x * (-(i as f64) / 5000.0).exp()).collect::<Vec<_>>(), &noise(1.0, 0.4, 6))));
    }
    render(&p, &takes, SR, 0.0, len as f32, 0.0, &[id]).tracks.remove(id).unwrap()
}

fn level(x: &[f64]) -> f64 {
    to_db((x.iter().map(|x| x * x).sum::<f64>() / x.len().max(1) as f64).sqrt())
}

/// The power of each bin, with its frequency.
fn spectrum(x: &[f64]) -> Vec<(f64, f64)> {
    let n = 1 << 16;
    let m = x.len().min(n);
    let mut re: Vec<f64> = (0..n).map(|i| if i < m { x[i] * (0.5 - 0.5 * (TAU * i as f64 / m as f64).cos()) } else { 0.0 }).collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    (0..n / 2).map(|i| (i as f64 * SR / n as f64, re[i].powi(2) + im[i].powi(2))).collect()
}

fn between(x: &[f64], low: f64, high: f64) -> f64 {
    10.0 * spectrum(x).iter().filter(|(f, _)| (low..high).contains(f)).map(|x| x.1).sum::<f64>().max(1e-12).log10()
}

/// The strongest that there is near a frequency, in cents from it.
fn cents(x: &[f64], freq: f64) -> f64 {
    let s = spectrum(x);
    let best = s.iter().filter(|(f, _)| *f > freq * 0.93 && *f < freq * 1.07).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    1200.0 * (best.0 / freq).log2()
}

#[test]
fn a_vocoder_gives_the_shape_of_the_other() {
    let carrier = noise(0.3, 2.0, 3);
    for (low, high, tone) in [(300.0, 800.0, 500.0), (2500.0, 4000.0, 3200.0)] {
        let voice = seconds(2.0, |t| 0.4 * (TAU * tone * t).sin());
        let [l, _] = through("vocoder", json!({"hiss": 0, "through": 0}), &carrier, Some(("modulator", &voice)), json!([]), "out");
        let l = &l[24000..];
        let inside = between(l, low, high);
        let outside = between(l, 100.0, low * 0.6).max(between(l, high * 1.6, 12000.0));
        assert!(inside > outside + 15.0, "{tone}: {inside} {outside}");
        assert!((-45.0..-6.0).contains(&level(l)), "{}", level(l));
    }
    // and nothing without a voice
    let [l, _] = through("vocoder", json!({}), &carrier, None, json!([]), "out");
    assert!(level(&l) < -90.0);
}

#[test]
fn a_voice_is_put_in_tune() {
    for (sung, scale, expected) in [(452.0, "chromatic", 440.0), (130.0, "chromatic", 130.81), (300.0, "chromatic", 293.66), (277.2, "major", 261.63)] {
        let x = saw(sung, 3.0);
        let [l, _] = through("tuner", json!({"scale": scale, "speed": 0.01, "keep": 0}), &x, None, json!([]), "out");
        let l = &l[48000..];
        // a C sharp is between two notes of C major: either is good
        let far = cents(l, expected).abs().min(if scale == "major" { cents(l, 293.66).abs() } else { 1e9 });
        println!("{sung}: {far:.1} cents, {:.1} dB from {:.1}", level(l), level(&x));
        assert!(far < 6.0, "{sung} is {far} cents away");
        assert!((level(l) - level(&x)).abs() < 3.0, "{sung}: {} {}", level(l), level(&x));
    }
    // what has no pitch passes
    let x = noise(0.2, 2.0, 8);
    let [l, _] = through("tuner", json!({}), &x, None, json!([]), "out");
    assert!((level(&l[24000..]) - level(&x)).abs() < 5.0, "{}", level(&l[24000..]));
}

#[test]
fn it_sings_the_notes_and_keeps_the_throat() {
    let x = saw(220.0, 3.0);
    let notes = json!([{"op": "clip", "id": "fx", "clip": 1, "start": 0, "len": 24, "notes": [{"step": 0, "pitch": 64, "len": 24}]}]);
    let [l, _] = through("tuner", json!({"keep": 0, "speed": 0.01}), &x, None, notes.clone(), "out");
    assert!(cents(&l[48000..], 329.63).abs() < 6.0);
    let [l, _] = through("tuner", json!({"notes": "add voices", "spread": 0, "voices": 0}), &x, None, notes, "out");
    let l = &l[48000..];
    assert!(cents(l, 220.0).abs() < 6.0 && between(l, 320.0, 340.0) > between(l, 210.0, 230.0) - 12.0);
    // a resonance at 1500 stays where it is an octave up
    let voice = seconds(3.0, |t| (1..30).map(|k| (TAU * 150.0 * k as f64 * t).sin() * (-((150.0 * k as f64 - 1500.0) / 300.0).powi(2)).exp()).sum::<f64>() * 0.1);
    let [l, _] = through("tuner", json!({"move_": 12, "amount": 0}), &voice, None, json!([]), "out");
    let l = &l[48000..];
    assert!(between(l, 1100.0, 1950.0) > between(l, 2400.0, 3600.0) + 10.0, "the throat has moved");
}

#[test]
fn a_convolution_is_a_convolution() {
    // against the sum itself, with a sample of its own that is 0.4 s long
    let x: Vec<f64> = noise(0.2, 2.5, 21).windows(12).enumerate().map(|(i, x)| if i < 48000 { 0.0 } else { x.iter().sum::<f64>() / 4.0 }).collect();
    let [l, _] = through("space", json!({"space": "my sample", "mix": 1, "low": 10, "high": 20000}), &x, None, json!([{"op": "sample", "id": "fx", "take": "ir"}]), "out");
    let h: Vec<f64> = noise(1.0, 0.4, 5).iter().enumerate().map(|(i, x)| x * (-(i as f64) / 5000.0).exp()).collect();
    let y: Vec<f64> = (0..12000).map(|i| (0..h.len()).map(|k| h[k] * x[90000 + i - k]).sum()).collect();
    let got = &l[90000..102000];
    let k = got.iter().zip(&y).map(|(a, b)| a * b).sum::<f64>() / y.iter().map(|y| y * y).sum::<f64>();
    let rest: Vec<f64> = got.iter().zip(&y).map(|(a, b)| a - b * k).collect();
    // the filters of the tone turn the ends a little: it has few highs
    assert!(level(&rest) < level(got) - 26.0, "{} {}", level(&rest), level(got));
    for space in ["concert hall", "stone church", "spring", "steel plate", "reversed", "cloud", "small booth"] {
        let hit = seconds(3.0, |t| if (1.0..1.002).contains(&t) { 0.9 } else { 0.0 });
        let [l, _] = through("space", json!({"space": space, "mix": 1}), &hit, None, json!([]), "out");
        let late: Vec<f64> = [0.0, 0.1, 0.3, 0.8, 1.5].iter().map(|t| level(&l[((1.0 + t) * SR) as usize..((1.1 + t) * SR) as usize])).collect();
        println!("{space:<14} {late:.0?}");
        assert!(late.iter().all(|x| *x < 0.0) && late.iter().any(|x| *x > -60.0), "{space}");
        assert!(level(&l[..47000]) < -100.0, "{space} answers before the question");
    }
}

#[test]
fn gates_and_pumps_go_with_the_song() {
    let x = noise(0.3, 2.0, 4);
    // the pattern 15 has a low hit in the first of each four steps, from the third one
    let [l, _] = through("trigate", json!({"pattern": 15, "high_on": "off", "band_on": "off", "low_delay": 0, "decay": 0.03, "release": 0.01}), &x, None, json!([]), "out");
    for step in 0..14 {
        let here = level(&l[step * 6000 + 200..step * 6000 + 2000]);
        assert_eq!(here > -50.0, step % 4 == 2, "step {step}: {here}");
    }
    let [l, _] = through("pump", json!({"amount": 1}), &x, None, json!([]), "out");
    for beat in 0..3 {
        let at = beat * 24000;
        let (down, up) = (level(&l[at + 800..at + 1800]), level(&l[at + 20000..at + 23500]));
        assert!(up > down + 20.0, "{down} {up}");
    }
    // and when it hears a kick
    let kick = seconds(2.0, |t| if (0.8..0.9).contains(&t) { (TAU * 60.0 * t).sin() * 0.8 } else { 0.0 });
    let [l, _] = through("pump", json!({"amount": 1, "mode": "when it hears a hit"}), &x, Some(("sidechain", &kick)), json!([]), "out");
    let (before, at) = (level(&l[30000..36000]), level(&l[39600..40600]));
    assert!(before > at + 15.0, "{before} {at}");
}

#[test]
fn echoes_come_when_they_should() {
    let hit = seconds(3.0, |t| if t < 0.004 { (TAU * 1000.0 * t).sin() * 0.8 } else { 0.0 });
    let [l, r] = through("echo", json!({"time": "1/8", "filter": "off", "mix": 0.5, "offset": 1.5}), &hit, None, json!([]), "out");
    let first = |x: &[f64]| (600..x.len()).find(|&i| x[i].abs() > 0.02).unwrap();
    assert!(first(&l).abs_diff(12000) < 60 && first(&r).abs_diff(18000) < 60, "{} {}", first(&l), first(&r));
    // frozen, it neither grows nor fades
    let x = noise(0.2, 6.0, 9);
    let lane = json!([{"op": "automate", "id": "fx", "param": "freeze", "points": [{"step": 0, "value": 0}, {"step": 8, "value": 1}]}]);
    let [l, _] = through("echo", json!({"time": "1/4", "mix": 1, "back": 0.2}), &x, None, lane, "out");
    let (a, b) = (level(&l[80000..128000]), level(&l[230000..278000]));
    assert!((a - b).abs() < 0.5 && a > -40.0, "{a} {b}");
    // and with more than all of it back, it holds
    let [l, _] = through("echo", json!({"time": "1/32", "back": 1.1, "mix": 1, "filter": "off"}), &x, None, json!([]), "out");
    assert!(l.iter().all(|x| x.abs() < 8.0));
}

#[test]
fn copies_go_to_their_note() {
    let x = seconds(2.0, |t| 0.3 * (TAU * 440.0 * t).sin());
    let [l, _] = through("unison", json!({"voices": 2, "detune": 0, "move_": 0, "pitch": 12, "mix": 1}), &x, None, json!([]), "out");
    // the takeovers of its two heads put sidebands at some hertz
    assert!(cents(&l[24000..], 880.0).abs() < 60.0 && between(&l[24000..], 800.0, 960.0) > between(&l[24000..], 400.0, 480.0) + 25.0);
}

#[test]
fn dirt_does_not_get_out_of_hand() {
    let x = noise(0.9, 1.5, 2);
    let mut wrong = Vec::new();
    for (kind, key) in [("amp", "amp"), ("amp", "cab"), ("retro", "machine"), ("grinder", "filter"), ("curves", "kind"), ("echo", "dirt")] {
        let spec = prodigee_core::catalog::spec(kind).unwrap();
        let prodigee_core::catalog::Scale::Choice(names) = spec.param(key).unwrap().scale else { panic!() };
        for name in names {
            for amount in [json!({"gain": 1, "master": 1}), json!({"gain": 20, "amount": 1}), json!({"dirt": 1, "peak": 1, "freq": 700}), json!({"dist": 1, "reso": 1, "freq": 500}), json!({"back": 1, "drive": 24, "reso": 1})] {
                let mut params = amount.clone();
                params[key] = json!(name);
                if params.as_object().unwrap().keys().any(|k| spec.param(k).is_none()) || (kind == "amp") != params.get("master").is_some() || kind == "grinder" && params.get("peak").is_none() {
                    continue;
                }
                let [l, r] = through(kind, params, &x, None, json!([]), "out");
                let top = l.iter().chain(&r).fold(0.0f64, |m, x| m.max(x.abs()));
                let dc = l[24000..].iter().sum::<f64>() / (l.len() - 24000) as f64;
                println!("{kind} {name}: peak {:.1} dB, level {:.1}, dc {dc:.4}", to_db(top), level(&l));
                if !l.iter().all(|x| x.is_finite()) || top > 8.0 || dc.abs() > 0.02 {
                    wrong.push(format!("{kind} {name} {top} {dc}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An effect that nothing goes through says nothing, also in its first moment and
/// with any of its presets: a bias that is not at rest would be a blow.
#[test]
fn silence_goes_through_as_silence() {
    use prodigee_core::catalog::{CATALOG, Track};
    use prodigee_core::engine::{Engine, Plan};
    let mut bad = Vec::new();
    for spec in CATALOG.iter().filter(|s| s.track == Track::None && s.inputs.iter().any(|p| p.key == "in") && s.outputs.iter().any(|p| p.key == "out") && s.kind != "channel") {
        for preset in std::iter::once("").chain(spec.presets().iter().map(|p| p.name)) {
            let mut ops = vec![json!({"op": "add", "kind": spec.kind, "id": "x"})];
            if !preset.is_empty() {
                ops.push(json!({"op": "preset", "id": "x", "name": preset}));
            }
            ops.push(json!({"op": "connect", "from": "x.out", "to": "out.return1"}));
            let mut p = Project::default();
            p.apply(&serde_json::from_value::<Vec<Op>>(json!(ops)).unwrap()).unwrap();
            let mut engine = Engine::new(Box::new(Plan::new(&p, &Default::default(), 48000.0, |_| Default::default())), 48000.0);
            // the hiss of a worn tape is meant to be there
            let mut peak = 0f64;
            for _ in 0..200 {
                engine.step_block(|id, s| if id == "x" { peak = s.l.iter().chain(&s.r).fold(peak, |a, x| a.max(x.abs())) });
            }
            if peak > 4e-3 {
                bad.push(format!("{} {preset}: {peak:.4}", spec.kind));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The third of each note is that of the key; a chord is sung only while it is
/// there; and the players that make chords go before it.
#[test]
fn a_harmony_goes_with_the_key_or_with_the_chord() {
    let hz = |note: f64| 440.0 * ((note - 69.0) / 12.0).exp2();
    let alone = |more: Value| {
        let mut all = json!({"dry": -60, "human": 0, "count": 1, "spread": 0, "voices": 0});
        more.as_object().unwrap().iter().for_each(|(k, v)| all[k] = v.clone());
        all
    };
    // over the notes of C major, and of A minor pentatonic
    for (sung, step, scale, key, want) in [(60.0, 2, "major", "C", 64.0), (64.0, 2, "major", "C", 67.0), (59.0, 2, "major", "C", 62.0), (60.0, -3, "major", "C", 55.0), (60.0, 7, "major", "C", 72.0), (57.0, 1, "minor pentatonic", "A", 60.0), (62.3, 2, "minor", "D", 65.0)] {
        let x = saw(hz(sung), 2.5);
        let [l, _] = through("harmony", alone(json!({"s1": step, "scale": scale, "key": key})), &x, None, json!([]), "out");
        let far = cents(&l[48000..], hz(want));
        assert!(far.abs() < 8.0, "{sung} and {step} in {key} {scale}: {far:.0} cents from {want}");
        assert!((level(&l[48000..]) - level(&x)).abs() < 4.0, "{} {}", level(&l[48000..]), level(&x));
    }
    let clip = |notes: Value| json!([{"op": "clip", "id": "fx", "clip": 1, "start": 0, "len": 24, "notes": notes}]);
    // C E G while a D is sung, until the middle
    let x = saw(hz(62.0), 3.0);
    let chord = json!([{"step": 0, "pitch": 48, "len": 12}, {"step": 0, "pitch": 52, "len": 12}, {"step": 0, "pitch": 55, "len": 12}]);
    for (step, want) in [(2, 64.0), (-2, 60.0)] {
        let [l, _] = through("harmony", alone(json!({"way": "chord, around the voice", "s1": step})), &x, None, clip(chord.clone()), "out");
        assert!(cents(&l[24000..66000], hz(want)).abs() < 8.0, "{step}: {}", cents(&l[24000..66000], hz(want)));
        assert!(level(&l[90000..]) < level(&l[24000..66000]) - 50.0, "without a chord there is nobody");
    }
    // as they are written, the three of them
    let [l, _] = through("harmony", alone(json!({"way": "the notes as written"})), &x, None, clip(chord.clone()), "out");
    for note in [48.0, 52.0, 55.0] {
        assert!(between(&l[24000..66000], hz(note) * 0.98, hz(note) * 1.02) > level(&l[24000..66000]) - 25.0, "{note}");
    }
    // one key makes the chord of the scale
    let player = json!([
        {"op": "add", "kind": "chords", "id": "maker", "params": {"key": "C", "scale": "major"}},
        {"op": "connect", "from": "maker.notes", "to": "fx.notes"},
        {"op": "clip", "id": "fx", "clip": 1, "start": 0, "len": 24, "notes": [{"step": 0, "pitch": 50, "len": 24}]}
    ]);
    let [l, _] = through("harmony", alone(json!({"way": "the notes as written"})), &x, None, player, "out");
    for note in [50.0, 53.0, 57.0] {
        assert!(between(&l[48000..], hz(note) * 0.98, hz(note) * 1.02) > level(&l[48000..]) - 25.0, "{note} of D minor");
    }
    // the voice itself passes as it was, and many people are not much louder
    let [l, _] = through("harmony", json!({"voices": -60}), &x, None, json!([]), "out");
    assert!(l.iter().zip(&x).skip(4000).take(90000).all(|(a, b)| (a - b).abs() < 1e-4));
    let of = |people: u32| level(&through("harmony", alone(json!({"people": people, "human": 0.6})), &x, None, json!([]), "out")[0][48000..]);
    let (one, three) = (of(1), of(3));
    println!("one {one:.1}, three {three:.1} dB");
    assert!((one - three).abs() < 4.0);
}

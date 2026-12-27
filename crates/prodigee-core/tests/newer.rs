//! The instruments, the sequencers and the effects that came last.

use prodigee_core::analysis::render;
use prodigee_core::engine::{BLOCK, Engine, Message, Plan};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes};
use serde_json::{Value, json};
use std::sync::Arc;

const SR: f64 = 48000.0;

fn made(ops: Value) -> Project {
    let mut p = Project::default();
    let mut all: Vec<Op> = serde_json::from_value(json!([{"op": "tempo", "bpm": 120}])).unwrap();
    all.extend(serde_json::from_value::<Vec<Op>>(ops).unwrap());
    p.apply(&all).unwrap();
    p
}

/// A step lasts an eighth of a second: 6000 samples.
fn play(kind: &str, params: Value, notes: Value, steps: f32, takes: &Takes) -> Vec<f64> {
    let mut p = made(json!([{"op": "add", "kind": kind, "id": "x", "params": params}, {"op": "clip", "id": "x", "clip": 1, "start": 0, "len": steps, "notes": notes}]));
    if let Some(name) = takes.keys().next() {
        p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "sample", "id": "x", "take": name}])).unwrap()).unwrap();
    }
    let [l, r] = render(&p, takes, SR, 0.0, steps, 0.0, &["x"]).tracks.remove("x").unwrap();
    l.iter().zip(r).map(|(l, r)| (l + r) * 0.5).collect()
}

/// How much there is of a frequency.
fn tone(x: &[f64], freq: f64) -> f64 {
    let n = x.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n).cos();
        let (sin, cos) = (std::f64::consts::TAU * freq * i as f64 / SR).sin_cos();
        (re, im) = (re + x * w * cos, im + x * w * sin);
    }
    4.0 * re.hypot(im) / n
}

fn level(x: &[f64]) -> f64 {
    10.0 * (x.iter().map(|x| x * x).sum::<f64>() / x.len().max(1) as f64).max(1e-15).log10()
}

/// A second of a low note and another one an octave higher.
fn two_notes() -> Takes {
    let mut phase = 0.0f64;
    let x: Vec<f32> = (0..96000).map(|i| {
        phase += if i < 48000 { 261.6256 } else { 523.2511 } / SR;
        ((phase * std::f64::consts::TAU).sin() * 0.5 + (phase * 2.0 * std::f64::consts::TAU).sin() * 0.1) as f32
    }).collect();
    Takes::from([("two".to_string(), Arc::new(Take::new(48000.0, x.clone(), x)))])
}

#[test]
fn time_and_pitch_go_apart() {
    let takes = two_notes();
    let at = |x: &[f64], second: f64| {
        let from = (second * SR) as usize;
        let x = &x[from..from + 9600];
        [261.63, 392.0, 523.25, 783.99, 1046.5].map(|f| tone(x, f))
    };
    let most = |x: [f64; 5]| (0..5).max_by(|a, b| x[*a].total_cmp(&x[*b])).unwrap();
    for way in ["spectral", "grains"] {
        // a fifth higher, and it changes when the sample does
        let x = play("elastic", json!({"way": way, "vel": 0, "jitter": 0}), json!([{"step": 0, "pitch": 67, "len": 16}]), 24.0, &takes);
        assert_eq!([0.4, 1.4].map(|s| most(at(&x, s))), [1, 3], "{way}");
        // and at half of the speed, one second later
        let x = play("elastic", json!({"way": way, "vel": 0, "speed": 0.5, "jitter": 0}), json!([{"step": 0, "pitch": 60, "len": 30}]), 32.0, &takes);
        assert_eq!([0.5, 1.6, 2.3, 3.2].map(|s| most(at(&x, s))), [0, 0, 2, 2], "{way} slow");
        // still, it does not end
        let x = play("elastic", json!({"way": way, "vel": 0, "speed": 0, "start": 0.7}), json!([{"step": 0, "pitch": 60, "len": 30}]), 32.0, &takes);
        let sizes = [0.5, 2.0, 3.4].map(|s| at(&x, s)[2]);
        assert!(sizes.iter().all(|s| *s > 0.15), "{way} still: {sizes:?}");
    }
    // on a tape, both go together
    let x = play("elastic", json!({"way": "tape", "vel": 0}), json!([{"step": 0, "pitch": 72, "len": 16}]), 16.0, &takes);
    assert_eq!([0.2, 0.7].map(|s| most(at(&x, s))), [2, 4]);
    assert!(level(&x[60000..]) < -100.0);
    // two bars, whatever it lasted
    let x = play("elastic", json!({"way": "spectral", "vel": 0, "fit": "2 bars"}), json!([{"step": 0, "pitch": 60, "len": 32}]), 34.0, &takes);
    assert_eq!([1.0, 3.0].map(|s| most(at(&x, s))), [0, 2]);
}

/// A sound that is already as it should be comes out as it went in.
#[test]
fn the_spectral_way_is_clean() {
    let takes = two_notes();
    let x = play("elastic", json!({"way": "spectral", "vel": 0, "level": 0}), json!([{"step": 0, "pitch": 60, "len": 16}]), 16.0, &takes);
    let take = &takes["two"];
    let wrong: Vec<f64> = (500..40000).map(|i| x[i] - take.left[i] as f64).collect();
    let far = level(&wrong) - level(&x[500..40000]);
    println!("what it adds: {far:.1} dB");
    assert!(far < -30.0, "{far}");
}

#[test]
fn a_voice_keeps_its_throat() {
    // pulses that make a formant of 1200 Hz ring
    let x: Vec<f32> = (0..96000).map(|i| {
        let t = (i as f64 % (SR / 220.0)) / SR;
        ((t * 1200.0 * std::f64::consts::TAU).sin() * (-t * 500.0).exp() * 0.6) as f32
    }).collect();
    let takes = Takes::from([("ah".to_string(), Arc::new(Take::new(48000.0, x.clone(), x)))]);
    let mut p = made(json!([{"op": "add", "kind": "elastic", "id": "x", "params": {"way": "voice", "vel": 0}}, {"op": "clip", "id": "x", "clip": 1, "start": 0, "len": 8, "notes": [{"step": 0, "pitch": 64, "len": 7}]}, {"op": "zones", "id": "x", "zones": [{"take": "ah", "root": 57}]}]));
    let mut peak = |formant: f64| {
        p.apply(&[Op::set("x", "formant", formant as f32)]).unwrap();
        let [x, _] = render(&p, &takes, SR, 0.0, 8.0, 0.0, &["x"]).tracks.remove("x").unwrap();
        let x = &x[12000..36000];
        let note = 329.63;
        assert!(tone(x, note * 3.0) > tone(x, note * 3.5) * 5.0, "it is not in tune");
        (1..12).map(|n| n as f64 * note).max_by(|a, b| tone(x, *a).total_cmp(&tone(x, *b))).unwrap()
    };
    let (same, up) = (peak(0.0), peak(7.0));
    println!("formant at {same:.0} and {up:.0}");
    assert!((950.0..1500.0).contains(&same) && (1500.0..2200.0).contains(&up));
}

#[test]
fn operators_put_their_harmonics_where_they_should() {
    let sound = |params| play("operators", params, json!([{"step": 0, "pitch": 57, "len": 8, "vel": 1}]), 8.0, &Takes::new())[12000..36000].to_vec();
    let plain = json!({"o1_sustain": 1, "o2_sustain": 1, "age": 0, "m21": 0});
    let x = sound(plain.clone());
    assert!(tone(&x, 660.0) < tone(&x, 220.0) * 1e-3);
    // with ratio 2, only the odd ones
    let mut two = plain.clone();
    (two["m21"], two["o2_ratio"]) = (0.35.into(), 2.into());
    let x = sound(two);
    assert!(tone(&x, 660.0) > tone(&x, 220.0) * 0.1 && tone(&x, 440.0) < tone(&x, 660.0) * 0.01);
    // one that nobody hears, and that moves nobody, does nothing
    let mut idle = plain.clone();
    idle["o5_level"] = 1.into();
    assert_eq!(sound(idle), sound(plain));
}

#[test]
fn hard_keys_growl_and_pipes_are_hollow() {
    let hit = |kind, params: Value, vel: f64| play(kind, params, json!([{"step": 0, "pitch": 45, "len": 8, "vel": vel}]), 8.0, &Takes::new())[4800..28800].to_vec();
    let rich = |x: &[f64]| (tone(x, 220.0) + tone(x, 330.0) + tone(x, 440.0)) / tone(x, 110.0);
    for model in ["tines", "reeds"] {
        let p = json!({"model": model, "age": 0});
        let (soft, hard) = (rich(&hit("electric", p.clone(), 0.2)), rich(&hit("electric", p, 1.0)));
        println!("{model}: {soft:.2} and {hard:.2}");
        assert!(hard > soft * 2.0);
    }
    let x = hit("object", json!({"a_tube": "on", "a_spread": 0, "a_decay": 4}), 0.9);
    assert!(tone(&x, 330.0) > 10.0 * tone(&x, 220.0));
    // when the key is up, it is let to ring or not
    let left = |damp: f64| level(&play("object", json!({"damp": damp, "hall": 0}), json!([{"step": 0, "pitch": 57, "len": 1}]), 12.0, &Takes::new())[48000..]);
    assert!(left(1.0) > left(0.0) + 40.0);
}

/// The percussion only sounds with the first key of those that are together.
#[test]
fn the_bars_of_the_organ() {
    let p = json!({"rotary": "off", "leak": 0, "click": 0, "drive": 0, "b5": 0, "b16": 0, "perc": "3rd", "p_decay": 2, "p_level": 1});
    let x = play("organ", p, json!([{"step": 0, "pitch": 57, "len": 16}, {"step": 8, "pitch": 64, "len": 8}]), 16.0, &Takes::new());
    let (first, second) = (&x[2400..12000], &x[50400..60000]);
    assert!(tone(first, 659.3) > 0.3 * tone(first, 220.0), "{} {}", tone(first, 659.3), tone(first, 220.0));
    assert!(tone(second, 329.6) > 0.5 * tone(second, 220.0) && tone(second, 987.8) < 0.02 * tone(second, 329.6));
    // two speeds: how often the level goes up and down
    let turns = |speed: &str| {
        let x = play("organ", json!({"speed": speed, "inertia": 0.05, "leak": 0, "width": 0, "b16": 0, "b5": 0}), json!([{"step": 0, "pitch": 72, "len": 32}]), 32.0, &Takes::new());
        let loud: Vec<f64> = x[48000..].chunks(960).map(level).collect();
        let mean = loud.iter().sum::<f64>() / loud.len() as f64;
        loud.windows(2).filter(|w| w[0] < mean && w[1] >= mean).count()
    };
    let (slow, fast) = (turns("slow"), turns("fast"));
    println!("turns: {slow} and {fast}");
    assert!(slow <= 6 && fast >= 14);
}

/// Start, end, pitch and velocity of what gets to `x`, in steps, and the curve
/// at each step.
fn heard(p: &Project, steps: f64) -> (Vec<(f64, f64, u8, f64)>, Vec<f64>) {
    let mut engine = Engine::new(Box::new(Plan::new(p, &Takes::new(), SR, |_| Default::default())), SR);
    engine.handle(Message::Play);
    let (mut down, mut list, mut curve): (Vec<(f64, u8, f64)>, Vec<_>, Vec<f64>) = Default::default();
    while engine.step < steps {
        let start = engine.step;
        engine.step_block(|_, _| {});
        let per_sample = (engine.step - start) / BLOCK as f64;
        for e in engine.notes("x") {
            let time = start + e.at as f64 * per_sample;
            if e.vel > 0.0 {
                down.push((time, e.pitch, e.vel));
            } else if let Some(i) = down.iter().position(|d| d.1 == e.pitch) {
                let d = down.remove(i);
                list.push((d.0, time, d.1, d.2));
            }
        }
        if (engine.step + 0.4).floor() > (start + 0.4).floor() {
            curve.push(engine.outs("s").map_or(0.0, |o| o.0[1].l[BLOCK - 1]));
        }
    }
    list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    (list, curve)
}

#[test]
fn buttons_play_drums() {
    let params = json!({"a1_hit": 1 + 256, "a2_hard": 16, "a2_hit": 0, "a4_hit": 0, "a4_soft": 4 + 8, "a3_flam": 1024, "a3_hit": 1024, "b1_hit": 32768});
    let mut p = made(json!([{"op": "add", "kind": "drums", "id": "x"}, {"op": "add", "kind": "beat", "id": "b", "params": params}, {"op": "connect", "from": "b.notes", "to": "x.notes"}]));
    let (list, _) = heard(&p, 16.0);
    let shown: Vec<_> = list.iter().map(|n| (n.0.round() as i32, n.2, (n.3 * 100.0).round() as i32)).collect();
    assert_eq!(shown, [(0, 36, 70), (2, 42, 35), (3, 42, 35), (4, 38, 100), (8, 36, 70), (10, 39, 42), (10, 39, 70)]);
    let flam = (list[6].0 - list[5].0) * 125.0;
    assert!((flam - 28.0).abs() < 2.0, "{flam} ms");
    // the song chooses the pattern, or they go in a row
    p.apply(&[Op::set("b", "pattern", 2.0)]).unwrap();
    assert_eq!(heard(&p, 16.5).0.iter().map(|n| (n.0.round(), n.2)).collect::<Vec<_>>(), [(15.0, 36)]);
    p.apply(&[Op::set("b", "pattern", 1.0), Op::set("b", "chain", 1.0)]).unwrap();
    assert_eq!(heard(&p, 40.0).0.iter().filter(|n| n.2 == 36).map(|n| n.0.round()).collect::<Vec<_>>(), [0.0, 8.0, 31.0, 32.0]);
}

#[test]
fn steps_tie_and_draw_a_curve() {
    let mut params = json!({"length": 4, "root": 40, "a_n2": 0, "a_t1": "on", "a_n3": 7, "a_v4": 0, "a_t3": "off", "a_c1": 1, "a_c3": 0.5});
    let p = |params: &Value| made(json!([{"op": "add", "kind": "synth", "id": "x"}, {"op": "add", "kind": "steps", "id": "s", "params": params}, {"op": "connect", "from": "s.notes", "to": "x.notes"}, {"op": "connect", "from": "s.curve", "to": "x.cutoff_cv"}]));
    let (list, curve) = heard(&p(&params), 7.9);
    let shown: Vec<_> = list.iter().map(|n| ((n.0 * 10.0).round() / 10.0, (n.1 * 10.0).round() / 10.0, n.2)).collect();
    // the first two are one of a step and a half
    assert_eq!(shown, [(0.0, 1.5, 40), (2.0, 2.5, 47), (4.0, 5.5, 40), (6.0, 6.5, 47)]);
    assert!(curve.iter().zip([1.0, 0.0, 0.5, 0.0, 1.0]).all(|(a, b)| (a - b).abs() < 0.01), "{curve:?}");
    params["order"] = "backwards".into();
    assert_eq!(heard(&p(&params), 4.9).0.iter().map(|n| n.2).collect::<Vec<_>>(), [47, 40, 40]);
    // with keys, in the key that is pressed
    params["order"] = "forwards".into();
    params["plays"] = "while a key is held".into();
    let mut held = p(&params);
    held.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "clip", "id": "x", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 4, "pitch": 60, "len": 3.5}]}])).unwrap()).unwrap();
    assert_eq!(heard(&held, 16.0).0.iter().map(|n| (n.0.round(), n.2)).collect::<Vec<_>>(), [(4.0, 60), (6.0, 67)]);
}

#[test]
fn a_drum_can_stay_and_be_answered() {
    let p = |params: Value| made(json!([{"op": "add", "kind": "drums", "id": "x"}, {"op": "add", "kind": "drummer", "id": "b", "params": params}, {"op": "connect", "from": "b.notes", "to": "x.notes"}]));
    let kicks = |params| heard(&p(params), 16.0).0.iter().filter(|n| n.2 == 36).map(|n| n.0.round() as i32).collect::<Vec<_>>();
    let four = kicks(json!({"x": 0, "y": 0, "chaos": 0}));
    assert_eq!(four, [0, 4, 8, 12]);
    assert_ne!(kicks(json!({"x": 1, "y": 1, "chaos": 0})), four);
    assert_eq!(kicks(json!({"x": 1, "y": 1, "chaos": 0, "kick_pin": "on", "kick_x": 0, "kick_y": 0})), four);
    let answers = heard(&p(json!({"x": 0, "y": 0, "chaos": 0, "kick_ghost": 0.4})), 16.0).0;
    assert_eq!(answers.iter().filter(|n| n.2 == 45).map(|n| n.0.round() as i32).collect::<Vec<_>>(), [2, 6, 10, 14]);
}

fn through(kind: &str, params: Value, x: &[f64]) -> [Vec<f64>; 2] {
    let x: Vec<f32> = x.iter().map(|x| *x as f32).collect();
    let steps = x.len() as f32 / 6000.0;
    let takes = Takes::from([("t".to_string(), Arc::new(Take::new(48000.0, x.clone(), x)))]);
    let p = made(json!([{"op": "add", "kind": "audio", "id": "a"}, {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": steps, "audio": {"take": "t"}}, {"op": "add", "kind": kind, "id": "x", "params": params}, {"op": "connect", "from": "a.out", "to": "x.in"}]));
    render(&p, &takes, SR, 0.0, steps, 0.0, &["x"]).tracks.remove("x").unwrap()
}

#[test]
fn a_wah_opens_with_what_sounds() {
    // noise, soft and then loud
    let mut noise = prodigee_core::dsp::Noise::new(5);
    let x: Vec<f64> = (0..96000).map(|i| noise.tick() * if i < 48000 { 0.02 } else { 0.5 }).collect();
    let bright = |x: &[f64]| x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f64>() / x.iter().map(|x| x * x).sum::<f64>();
    let [y, _] = through("sweeper", json!({"mode": "filter", "filter": "lowpass 24", "freq": 200, "l_freq": 0, "by": "level", "gain": 6, "e_freq": 4, "mix": 1}), &x);
    let (soft, hard) = (bright(&y[24000..46000]), bright(&y[72000..94000]));
    assert!(hard > soft * 10.0, "{soft} {hard}");
    // a phaser has notches: as many as pairs of stages
    let long: Vec<f64> = (0..192000).map(|_| noise.tick() * 0.3).collect();
    let [y, _] = through("sweeper", json!({"l_freq": 0, "stages": 4, "reso": 0, "spread": 0, "freq": 1000}), &long);
    let at = |f: f64| (0..40).map(|i| tone(&y[4800 * i..4800 * (i + 1)], f).powi(2)).sum::<f64>().sqrt();
    // four all-pass at 1 kHz turn half a circle at tan(22.5º)
    assert!(at(414.0) < at(1000.0) * 0.2 && at(2414.0) < at(1000.0) * 0.35, "{} {} {}", at(414.0), at(1000.0), at(2414.0));
}

#[test]
fn four_ways_to_be_many() {
    let mut noise = prodigee_core::dsp::Noise::new(8);
    let x: Vec<f64> = (0..96000).map(|_| noise.tick() * 0.2).collect();
    for mode in ["chorus", "buckets", "spectral", "grains"] {
        // dry, it is what went in, and in its place: the engine makes up for the pieces
        let [y, _] = through("quartet", json!({"mode": mode, "mix": 0}), &x);
        let wrong: Vec<f64> = (12000..90000).map(|i| y[i] - x[i] as f32 as f64).collect();
        assert!(level(&wrong) < -90.0, "{mode}: {}", level(&wrong));
        let [l, r] = through("quartet", json!({"mode": mode, "mix": 1}), &x);
        let [l, r] = [&l[12000..90000], &r[12000..90000]];
        let apart: Vec<f64> = l.iter().zip(r).map(|(l, r)| l - r).collect();
        println!("{mode}: {:.1} dB, sides {:.1} dB", level(l) - level(&x), level(&apart) - level(l));
        assert!((level(l) - level(&x)).abs() < 9.0 && level(&apart) > level(l) - 12.0, "{mode}");
    }
    // without depth, the spectral way changes nothing
    let [y, _] = through("quartet", json!({"mode": "spectral", "mix": 1, "depth": 0}), &x);
    let wrong: Vec<f64> = (12000..90000).map(|i| y[i] - x[i] as f32 as f64).collect();
    assert!(level(&wrong) < -90.0, "{}", level(&wrong));
}

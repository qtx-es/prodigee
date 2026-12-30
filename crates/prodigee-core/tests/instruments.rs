//! What has to be true of every instrument and of every one of its presets.

use prodigee_core::analysis::{measure, render};
use prodigee_core::catalog::{CATALOG, Spec, Track};
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::take::{Take, Takes};
use serde_json::{Value, json};

const SR: f64 = 48000.0;

fn ops(value: Value) -> Vec<Op> {
    serde_json::from_value(value).unwrap()
}

/// A step lasts an eighth of a second.
fn play(kind: &str, preset: Option<&str>, params: Value, notes: Value, steps: f32) -> [Vec<f64>; 2] {
    let mut p = Project::default();
    p.apply(&ops(json!([{"op": "tempo", "bpm": 120}, {"op": "add", "kind": kind, "id": "x"}]))).unwrap();
    if let Some(name) = preset {
        p.apply(&ops(json!([{"op": "preset", "id": "x", "name": name}]))).unwrap();
    }
    p.apply(&ops(json!([{"op": "set", "id": "x", "params": params}, {"op": "clip", "id": "x", "clip": 1, "start": 0, "len": steps, "notes": notes}]))).unwrap_or_else(|e| panic!("{kind} {preset:?}: {e}"));
    let mut takes = Takes::new();
    // the drum machine has its own sounds
    if prodigee_core::catalog::spec(kind).unwrap().sampler && kind != "beat_drum" {
        let tone: Vec<f32> = (0..96000).map(|i| (i as f32 * 261.63 / 48000.0).fract() - 0.5).collect();
        takes.insert("tone".into(), std::sync::Arc::new(Take::new(48000.0, tone.clone(), tone)));
        p.apply(&ops(json!([{"op": "sample", "id": "x", "take": "tone"}]))).unwrap();
    }
    prodigee_core::library::fill(&p, &mut takes);
    let mut r = render(&p, &takes, SR, 0.0, steps, 0.0, &["x"]);
    r.tracks.remove("x").unwrap()
}

/// All of them, or those of `PRODIGEE_ONLY`, while one is being made.
fn instruments() -> impl Iterator<Item = &'static Spec> {
    let only = std::env::var("PRODIGEE_ONLY").unwrap_or_default();
    CATALOG.iter().copied().filter(move |s| s.track == Track::Notes && !["tuner", "harmony", "midi_out"].contains(&s.kind) && (only.is_empty() || only.split(' ').any(|o| o == s.kind)))
}

fn level(x: &[f64]) -> f64 {
    10.0 * (x.iter().map(|x| x * x).sum::<f64>() / x.len().max(1) as f64).max(1e-15).log10()
}

/// It sounds, at a level that fits with the others, and it ends.
#[test]
fn every_preset_sounds_and_ends() {
    let jobs: Vec<(&Spec, Option<&str>)> = instruments().flat_map(|s| std::iter::once((s, None)).chain(s.presets().iter().map(move |p| (s, Some(p.name))))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(12, |n| (n.get() * 3 / 4).max(2)) {
            scope.spawn(|| {
                while let Some(&(s, preset)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let notes: Vec<Value> = [36, 38, 42, 48, 55, 60, 64].iter().enumerate().map(|(i, p)| json!({"step": i, "pitch": p, "len": 6, "vel": 0.8})).collect();
                    let [l, r] = play(s.kind, preset, json!({}), notes.into(), 176.0);
                    let name = format!("{} {}", s.kind, preset.unwrap_or("as it comes"));
                    let bad = l.iter().chain(&r).any(|x| !x.is_finite());
                    let m = measure(&[l[..96000].to_vec(), r[..96000].to_vec()], SR);
                    // a loop that goes with the song does not end before it
                    let end = if s.kind == "slicer" { -150.0 } else { level(&l[l.len() - 24000..]) };
                    let mean = l.iter().sum::<f64>() / l.len() as f64;
                    let mut wrong = wrong.lock().unwrap();
                    println!("{name:<34} {:>6.1} LUFS  peak {:>5.1}  end {end:>6.1}  dc {mean:.4}", m.loudness_lufs, m.peak_db);
                    if bad || !(-34.0..=-6.0).contains(&m.loudness_lufs) || m.peak_db > 6.0 || end > -60.0 || mean.abs() > 0.01 {
                        wrong.push(name);
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// What folds back over half of the sample rate stays out of the way.
#[test]
fn high_notes_do_not_fold_back() {
    const N: usize = 65536;
    let cases = [
        ("twin", json!({"cutoff": 18000, "env": 0, "v_amp": 0, "a_sustain": 1})),
        ("twin", json!({"osc2": "on", "wave2": "sine", "fm": 0.3, "mix": 0, "cutoff": 18000, "env": 0, "a_sustain": 1})),
        ("modular", json!({"f1_type": "off", "a_sustain": 1})),
        ("modular", json!({"f1_type": "off", "a_sustain": 1, "o1_type": "wavetable", "o1_wave": 12, "o1_shape": 0.9})),
        ("modular", json!({"f1_type": "off", "a_sustain": 1, "o1_type": "phase mod", "o1_shape": 0.6})),
        ("operators", json!({"o1_sustain": 1, "o2_sustain": 1, "m21": 0.8, "o2_ratio": 3, "age": 0})),
        ("operators", json!({"o1_sustain": 1, "o1_fb": 0.8, "o2_level": 0, "age": 0})),
        ("electric", json!({"bark": 1, "age": 0})),
        ("steeple", json!({"a_many": 1, "filter": "off", "filter2": "off", "hall": 0})),
        ("steeple", json!({"a_many": 1, "a_way": "forced", "a_x": 0.6, "filter": "off", "filter2": "off", "hall": 0})),
        ("basil", json!({"o1_much": 1, "f1": "off", "e1_sustain": 1, "nerves": 0, "hall": 0})),
        ("basil", json!({"o1_much": 0, "o1_splits": 5, "f1": "off", "e1_sustain": 1, "nerves": 0, "hall": 0})),
        ("lightyear", json!({"a_fall": 3, "mix": 0, "crowd": 0, "loose": 0, "lens": "off", "a_sustain": 1, "hall": 0})),
        ("crossroads", json!({"x": 1, "y": 0, "chorus": 0, "hall": 0, "b_sound": "wave saw", "b_wide": 0, "b_cutoff": 18000})),
        ("donna", json!({"filter": "off", "a_sustain": 1, "nerves": 0, "level2": 0})),
        ("donna", json!({"filter": "ladder 24", "cutoff": 9000, "env": 0, "drive": 6, "a_sustain": 1, "nerves": 0, "level2": 0})),
        ("modular", json!({"f1_type": "ladder", "f1_freq": 9000, "f1_drive": 6, "a_sustain": 1})),
    ];
    let mut wrong = Vec::new();
    for (kind, params) in cases {
        let [l, _] = play(kind, None, params.clone(), json!([{"step": 0, "pitch": 91, "len": 16}]), 16.0);
        let f = 440.0 * ((91.0 - 69.0) / 12.0f64).exp2();
        // the window of Blackman and Harris: 92 dB
        let window = |i: usize| {
            let t = std::f64::consts::TAU * i as f64 / N as f64;
            0.35875 - 0.48829 * t.cos() + 0.14128 * (2.0 * t).cos() - 0.01168 * (3.0 * t).cos()
        };
        let mut re: Vec<f64> = l[20000..20000 + N].iter().enumerate().map(|(i, x)| x * window(i)).collect();
        let mut im = vec![0.0; N];
        prodigee_core::dsp::fft(&mut re, &mut im);
        let (mut top, mut other) = ((0.0, 0.0), (0.0, 0.0));
        // over 20 kHz nobody hears it, and there the last filter still falls
        for i in 20..N * 20 / 48 {
            let freq = i as f64 * SR / N as f64;
            let power = re[i].hypot(im[i]);
            let near = (freq / f - (freq / f).round()).abs() * f < 12.0 * SR / N as f64;
            let most = if near { &mut top } else { &mut other };
            if power > most.0 {
                *most = (power, freq);
            }
        }
        let folded = 20.0 * (other.0 / top.0).log10();
        println!("{kind} {params}: the worst that is not a harmonic, {folded:.1} dB at {:.0} Hz", other.1);
        if folded > -55.0 {
            wrong.push(format!("{kind} {params}: {folded}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The note that is asked for is the one that sounds, in all of them.
#[test]
fn they_are_in_tune() {
    const N: usize = 1 << 17;
    let mut cases = vec![("piano", json!({"drift": 0, "stretch": 0})), ("bassline", json!({"detune": 0})), ("twin", json!({})), ("modular", json!({})), ("graintable", json!({})), ("donna", json!({"nerves": 0, "level2": 0})), ("steeple", json!({"a_many": 1, "hall": 0})), ("basil", json!({"nerves": 0})), ("plush", json!({"l2_on": "off"})), ("prism", json!({"drift": 0})), ("prism", json!({"drift": 0, "a_after": "push"})), ("crossroads", json!({"x": 0, "y": 0, "chorus": 0})), ("crossroads", json!({"x": 1, "y": 0, "chorus": 0, "b_sound": "wave saw", "b_wide": 0})), ("lightyear", json!({"mix": 0, "crowd": 0, "loose": 0})), ("low_four", json!({})), ("rosin", json!({"vibrato": 0, "nerves": 0})), ("rosin", json!({"body": "violin", "vibrato": 0, "nerves": 0})), ("rosin", json!({"bow": "plucked", "vibrato": 0, "nerves": 0})), ("layers", json!({"a_fine2": 0, "age": 0})), ("operators", json!({"age": 0})), ("object", json!({"a_spread": 0})), ("object", json!({"a_spread": 0, "a_tube": "on"})), ("object", json!({"a_level": 0, "c_level": 1})), ("organ", json!({"rotary": "off"}))];
    cases.extend(["tines", "reeds", "strings", "small tines"].map(|m| ("electric", json!({"model": m, "age": 0}))));
    // loose grains are never in one place
    cases.extend(["tape", "spectral", "voice"].map(|w| ("elastic", json!({"way": w, "jitter": 0}))));
    for kind in ["mallets", "world", "choir"] {
        let spec = prodigee_core::catalog::spec(kind).unwrap();
        let prodigee_core::catalog::Scale::Choice(names) = spec.params[0].scale else { panic!() };
        // the rubato of an ensemble has no exact note
        cases.extend(names.iter().filter(|_| kind != "choir").map(|n| (kind, json!({"instrument": n, "touch": 0.5, "hall": 0}))));
    }
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| for part in cases.chunks(cases.len().div_ceil(8)) { let wrong = &wrong; scope.spawn(move || for (kind, params) in part {
        for pitch in [45, 69, 84] {
            let [l, _] = play(kind, None, params.clone(), json!([{"step": 0, "pitch": pitch, "len": 16}]), 24.0);
            let f = 440.0 * ((pitch as f64 - 69.0) / 12.0).exp2();
            let mut re: Vec<f64> = (0..N).map(|i| if i < 24000 { l[2000 + i] * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / 24000.0).cos()) } else { 0.0 }).collect();
            let mut im = vec![0.0; N];
            prodigee_core::dsp::fft(&mut re, &mut im);
            let bin = |cents: f64| (f * (cents / 1200.0).exp2() * N as f64 / SR) as usize;
            let best = (bin(-80.0)..=bin(80.0) + 1).max_by(|&a, &b| re[a].hypot(im[a]).total_cmp(&re[b].hypot(im[b]))).unwrap();
            let cents = 1200.0 * (best as f64 * SR / N as f64 / f).log2();
            println!("tune {kind} {} {pitch}: {cents:.1}", params["instrument"]);
            // a bin of the lowest one is 6 cents
            if cents.abs() > 8.0 {
                wrong.lock().unwrap().push(format!("{kind} {params} {pitch}: {cents:.1} cents"));
            }
        }
    }); });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Eight notes at once.
#[test]
fn instruments_are_affordable() {
    for s in instruments() {
        let notes: Vec<Value> = (0..8).map(|i| json!({"step": 0, "pitch": 40 + i * 5, "len": 32})).collect();
        let start = std::time::Instant::now();
        play(s.kind, None, json!({}), notes.into(), 32.0);
        let spent = start.elapsed().as_secs_f64() / 4.0;
        println!("{}: {:.1} % of a core", s.kind, spent * 100.0);
        assert!(spent < 0.4, "{}: {spent}", s.kind);
    }
}

/// Every piece of a kit sounds, and those that share a voice cut each other.
#[test]
fn the_pieces_of_a_kit() {
    let hit = |step: f32, pitch: u8| json!({"step": step, "pitch": pitch, "len": 1, "vel": 1.0});
    for kind in ["drums", "drums_808", "beat_drum", "neighbours"] {
        for (name, pitch) in prodigee_core::modules::kit(kind).unwrap() {
            let [x, _] = play(kind, None, json!({}), json!([hit(0.0, *pitch)]), 8.0);
            let top = x.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
            assert!((0.1..1.5).contains(&top), "{kind} {name}: {top}");
        }
    }
    // from three tenths of a second on, with and without the second hit
    let after = |kind: &str, notes: Value| play(kind, None, json!({}), notes, 8.0)[0][14400..20000].to_vec();
    for kind in ["drums_808", "beat_drum"] {
        let (alone, cut) = (level(&after(kind, json!([hit(0.0, 46)]))), level(&after(kind, json!([hit(0.0, 46), hit(1.0, 42)]))));
        assert!(cut < alone - 15.0, "{kind}: {alone} {cut}");
    }
    // the low tom goes away when the high one takes its voice
    let (alone, both) = (after("beat_drum", json!([hit(1.0, 48)])), after("beat_drum", json!([hit(0.0, 41), hit(1.0, 48)])));
    let rest: Vec<f64> = alone.iter().zip(&both).map(|(a, b)| a - b).collect();
    assert!(level(&rest) < level(&alone) - 60.0, "{} {}", level(&rest), level(&alone));
}

/// Where the notes of a drum machine are.
#[test]
fn kits_are_in_tune() {
    let freq = |kind: &str, params: Value, pitch: u8, from: usize, long: usize| {
        let [x, _] = play(kind, None, params, json!([{"step": 0, "pitch": pitch, "len": 1, "vel": 1.0}]), 8.0);
        let x = &x[from..from + long];
        // how often it goes up through zero
        let ups: Vec<f64> = x.windows(2).enumerate().filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0).map(|(i, w)| i as f64 - w[0] / (w[1] - w[0])).collect();
        (ups.len() - 1) as f64 * SR / (ups[ups.len() - 1] - ups[0])
    };
    for (kind, params, pitch, from, long, right) in [
        ("drums_808", json!({"kick_decay": 1}), 36, 24000, 20000, 49.5),
        ("drums_808", json!({"kick_decay": 1, "kick_tune": 12}), 36, 24000, 20000, 99.0),
        ("drums_808", json!({}), 64, 7200, 6000, 190.5),
        ("drums_808", json!({}), 75, 100, 1000, 2500.0),
        ("beat_drum", json!({"high_tune": 0}), 48, 6000, 4000, 112.0),
        ("beat_drum", json!({"high_tune": -12}), 48, 12000, 8000, 56.0),
    ] {
        let f = freq(kind, params, pitch, from, long);
        assert!((f / right - 1.0).abs() < 0.03, "{kind} {pitch}: {f} and not {right}");
    }
}

/// A recording takes the place of its piece alone, and it is tuned like it.
#[test]
fn the_drum_machine_plays_recordings() {
    let tone: Vec<f32> = (0..15000).map(|i| (i as f32 / 30000.0 * 500.0 * std::f32::consts::TAU).sin() * 0.5).collect();
    let mut takes = Takes::new();
    takes.insert("mine".into(), std::sync::Arc::new(Take::new(30000.0, tone.clone(), tone)));
    let hear = |tune: f32, pitch: u8, with: bool| {
        let mut p = Project::default();
        let zones = if with { json!([{"take": "mine", "root": 38, "low": 38, "high": 38}]) } else { json!([]) };
        p.apply(&ops(json!([{"op": "tempo", "bpm": 120}, {"op": "add", "kind": "beat_drum", "id": "x"}, {"op": "set", "id": "x", "params": {"snare_tune": tune}}, {"op": "zones", "id": "x", "zones": zones},
            {"op": "clip", "id": "x", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 0, "pitch": pitch, "len": 1, "vel": 1.0}]}]))).unwrap();
        render(&p, &takes, SR, 0.0, 16.0, 0.0, &["x"]).tracks.remove("x").unwrap()[0].clone()
    };
    for (tune, right, end) in [(0.0, 500.0, 24000), (-12.0, 250.0, 48000)] {
        let x = hear(tune, 38, true);
        let ups = x[4800..14400].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64 * 5.0;
        assert!((ups - right).abs() < 10.0, "{ups} and not {right}");
        assert!(level(&x[end - 2000..end - 100]) > -20.0 && level(&x[end + 1000..end + 3000]) < -80.0);
    }
    assert!(hear(0.0, 36, true) == hear(0.0, 36, false), "the others stay");
}

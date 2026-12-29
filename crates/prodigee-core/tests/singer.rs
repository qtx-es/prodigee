//! What sings: in tune, in time, with its words, and what happens when it has none.

use prodigee_core::analysis::render;
use prodigee_core::ops::Op;
use prodigee_core::project::{Content, Project, said};
use serde_json::{Value, json};

const SR: f64 = 48000.0;

fn project(params: Value, notes: &[(f32, u8, f32)], text: &str) -> Project {
    let notes: Vec<Value> = notes.iter().map(|(s, p, l)| json!({"step": s, "pitch": p, "len": l, "vel": 0.8})).collect();
    let ops = json!([{"op": "add", "kind": "singer", "id": "s", "params": {"engine": "live"}}, {"op": "set", "id": "s", "params": params}, {"op": "clip", "id": "s", "clip": 1, "start": 0, "len": 64, "notes": notes}, {"op": "sing", "id": "s", "clip": 1, "text": text}]);
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    p
}

fn sung(p: &Project, steps: f32) -> Vec<f64> {
    render(p, &Default::default(), SR, 0.0, steps, 0.3, &["s"]).tracks.remove("s").unwrap()[0].clone()
}

fn loud(x: &[f64]) -> f64 {
    (x.iter().map(|x| x * x).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// A step at 120 is an eighth of a second.
fn at(x: &[f64], from: f64, to: f64) -> &[f64] {
    &x[(from * 0.125 * SR) as usize..(to * 0.125 * SR) as usize]
}

/// The pitch by how it looks like itself some samples later.
fn hertz(x: &[f64], near: f64) -> f64 {
    let like = |lag: usize| x[lag..].iter().zip(x).map(|(a, b)| a * b).sum::<f64>() / (loud(&x[lag..]) * loud(&x[..x.len() - lag]) * (x.len() - lag) as f64);
    let (low, high) = ((SR / near / 1.3) as usize, (SR / near * 1.3) as usize);
    let best = (low..high).max_by(|a, b| like(*a).total_cmp(&like(*b))).unwrap();
    let (a, b, c) = (like(best - 1), like(best), like(best + 1));
    SR / (best as f64 + (a - c) / (2.0 * (a - 2.0 * b + c)))
}

#[test]
fn they_sing_in_tune_and_every_syllable_sounds() {
    for (voice, up, text) in [("Alba", 0, "la noche canta sola"), ("Bruno", -12, "quiero volver al río"), ("Skye", 0, "tell me where the river goes"), ("Cole", -12, "nobody knows my number")] {
        let notes: Vec<(f32, u8, f32)> = [62, 66, 69, 67, 64, 71, 62].iter().enumerate().map(|(i, p)| (4.0 + i as f32 * 8.0, (p + up) as u8, 8.0)).collect();
        let x = sung(&project(json!({"voice": voice, "vibrato": 0, "human": 0, "level": 0}), &notes, text), 68.0);
        assert!(x.iter().all(|x| x.is_finite() && x.abs() < 2.0), "{voice}");
        for (step, pitch, _) in &notes {
            let mid = at(&x, *step as f64 + 3.0, *step as f64 + 5.0);
            let want = 440.0 * 2f64.powf((*pitch as f64 - 69.0) / 12.0);
            let cents = 1200.0 * (hertz(mid, want) / want).log2();
            assert!(loud(mid) > 0.01 && cents.abs() < 20.0, "{voice} {pitch}: {cents:.0} cents, {:.3}", loud(mid));
        }
        assert!(loud(at(&x, 62.5, 65.0)) < 1e-3 * loud(at(&x, 8.0, 60.0)).max(1e-9) + 1e-4, "{voice} goes on after the end");
    }
}

/// The consonants go before the beat, and the vowel comes with it.
#[test]
fn the_vowel_falls_on_the_beat() {
    for (voice, pitch) in [("Alba", 66), ("Bruno", 54)] {
        let x = sung(&project(json!({"voice": voice, "vibrato": 0}), &[(16.0, pitch, 8.0)], "sa"), 32.0);
        let whole = loud(at(&x, 18.0, 22.0));
        let (hiss, vowel) = (loud(at(&x, 15.2, 15.7)), loud(at(&x, 16.3, 17.0)));
        assert!(hiss > whole * 0.01 && hiss < whole * 0.7, "{voice}: {hiss} {whole}");
        assert!(vowel > whole * 0.5, "{voice}: {vowel} {whole}");
        assert!(loud(at(&x, 4.0, 12.0)) < 1e-6);
        // it takes air before, that is heard and is far from the voice
        let air = |k: f64| { let x = sung(&project(json!({"voice": voice, "vibrato": 0, "inhale": k}), &[(16.0, pitch, 8.0)], "a"), 32.0); loud(at(&x, 13.5, 15.2)) };
        assert!(air(0.0) < 1e-4 * whole + 1e-6 && air(0.5) > 1e-3 * whole && air(0.5) < 0.2 * whole, "{voice}: {} {} {whole}", air(0.0), air(0.5));
        // and the same at another sample rate
        let p = project(json!({"voice": voice}), &[(16.0, pitch, 8.0)], "sa");
        let y = render(&p, &Default::default(), 96000.0, 0.0, 32.0, 0.0, &["s"]).tracks.remove("s").unwrap()[0].clone();
        let there = loud(&y[(18.0 * 0.125 * 96000.0) as usize..(22.0 * 0.125 * 96000.0) as usize]);
        assert!((there / whole).log2().abs() < 0.7, "{voice}: {there} {whole}");
    }
}

#[test]
fn words_go_to_their_notes_and_stay() {
    let mut p = project(json!({}), &[(0.0, 62, 4.0), (4.0, 64, 4.0), (4.0, 67, 4.0), (8.0, 65, 4.0), (12.0, 64, 4.0)], "Corazón -");
    let notes = |p: &Project| match &p.module("s").unwrap().clips[0].content { Content::Notes(n) => n.clone(), _ => unreachable!() };
    let words: Vec<String> = notes(&p).iter().map(|n| n.word.as_str().to_string()).collect();
    assert_eq!(words, ["Co-", "ra-", "ra-", "zón", "-"]);
    assert_eq!(said(&notes(&p)), "Co- ra- zón -");
    let text = serde_json::to_string(&p).unwrap();
    assert!(serde_json::from_str::<Project>(&text).unwrap() == p);
    // the notes of a chord are one
    assert_eq!([p.spare_syllables("s", 1, "Corazón -"), p.spare_syllables("s", 1, "Corazón de miel"), p.spare_syllables("s", 1, "Sol")], [Some(0), Some(1), Some(-3)]);
    assert_eq!(p.spare_syllables("s", 9, "Sol"), None);
    // the same text again changes nothing, and one that is shorter leaves notes without words
    let sing = |text: &str| -> Vec<Op> { serde_json::from_value(json!([{"op": "sing", "id": "s", "clip": 1, "text": text}])).unwrap() };
    let before = p.clone();
    p.apply(&sing(&said(&notes(&before)))).unwrap();
    assert!(p == before);
    p.apply(&sing("Sol")).unwrap();
    assert_eq!(said(&notes(&p)), "Sol · · ·");
    p.apply(&sing(&said(&notes(&p.clone())))).unwrap();
    assert_eq!(said(&notes(&p)), "Sol · · ·");
    assert!(p.apply(&serde_json::from_value::<Vec<Op>>(json!([{"op": "sing", "id": "s", "clip": 7, "text": "la"}])).unwrap()).is_err());
}

/// Whatever is written, played or turned, nothing breaks and nothing is left sounding.
#[test]
fn nothing_breaks_it() {
    let mut dice = prodigee_core::dsp::Noise::new(77);
    let texts = ["", "- - -", "strstr xyz qqq", "áéíóú ñandú güe", "a a a a", "mmm sss", "don't you're rhythm schtroumpf", "~ ~~ ·", "transubstanciación"];
    std::thread::scope(|scope| {
        for (k, text) in texts.iter().enumerate() {
            let mut roll = || dice.tick() * 0.5 + 0.5;
            let mut t = 0.0;
            let notes: Vec<(f32, u8, f32)> = (0..24).map(|_| { t += (roll() * 3.0) as f32; (t.min(50.0), 30 + (roll() * 60.0) as u8, 0.05 + (roll() * 5.0) as f32) }).collect();
            let params = json!({"voice": (k % 4) as f32, "timing": (k % 2) as f32, "singers": 1 + k % 6, "pace": 0.5 + roll() * 1.5, "glide": 0.005 + roll() * 0.5, "rough": roll(), "breath": roll(), "size": roll() * 12.0 - 6.0, "vowel": (k % 8) as f32, "human": roll()});
            scope.spawn(move || {
                let x = sung(&project(params, &notes, text), 68.0);
                assert!(x.iter().all(|x| x.is_finite() && x.abs() < 8.0), "{text}");
                assert!(loud(at(&x, 62.0, 64.0)) < 1e-3, "{text}: {}", loud(at(&x, 62.0, 64.0)));
                assert!(loud(&x) > 1e-3, "{text} is silent");
            });
        }
    });
}

/// Somebody reads, here one of the voices with another throat and in a low
/// monotone, and there is a voice that sings what nobody read.
#[test]
fn a_voice_is_made_from_what_somebody_reads() {
    use prodigee_core::{lyrics::Tongue, own, voice};
    let lines = own::lines(Tongue::Spanish);
    assert!(lines.len() > own::ENOUGH && own::lines(Tongue::English).len() > own::ENOUGH);
    let read: Vec<(String, Vec<f32>, f64)> = std::thread::scope(|scope| {
        let all: Vec<_> = lines[..own::FEW].iter().map(|line| scope.spawn(move || {
            let many = prodigee_core::lyrics::syllables(line, Tongue::Spanish).len();
            let notes: Vec<(f32, u8, f32)> = (0..many).map(|i| (4.0 + i as f32 * 1.6, 48 + (i * 5 % 4) as u8, 1.6)).collect();
            let x = sung(&project(json!({"voice": "Bruno", "size": 1.5, "vibrato": 0, "human": 0.2}), &notes, line), many as f32 * 1.6 + 8.0);
            (line.to_string(), x.iter().map(|x| *x as f32).collect(), SR)
        })).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(own::check(&read[0].1, SR, 0, Tongue::Spanish), Ok(()));
    // another sentence, silence, and one that breaks
    assert!(own::check(&read[1].1, SR, 0, Tongue::Spanish).is_err());
    assert!(own::check(&[0.0; 96000], SR, 0, Tongue::Spanish).is_err());
    assert!(own::check(&read[0].1.iter().map(|x| (x * 50.0).clamp(-1.0, 1.0)).collect::<Vec<_>>(), SR, 0, Tongue::Spanish).is_err());
    assert!(own::check(&[f32::NAN; 96000], SR, 0, Tongue::Spanish).is_err());

    let bases = [voice::voice(0.0).unwrap(), voice::voice(1.0).unwrap()];
    let (made, fits) = own::make(&read, &bases, &|_| ()).unwrap();
    assert_eq!(fits.len(), read.len());
    // it knows all of the sounds, also those that were not in what was read
    for a in bases[0].sounds() {
        for b in bases[0].sounds() {
            assert!(made.unit(*a, *b).is_some() || bases[1].unit(*a, *b).is_none() || bases[0].unit(*a, *b).is_none(), "{}{}", *a as char, *b as char);
        }
    }
    let file = made.write();
    let again = voice::Voice::read(&file).unwrap();
    assert!(again.write() == file);
    assert!(voice::Voice::read(&file[..file.len() - 9]).is_none());

    // it is kept in its folder, sings in tune, and goes away
    let folder = std::env::temp_dir().join(format!("prodigee-voices-{}", std::process::id()));
    // SAFETY: only this test reads it, and nobody else writes the environment
    unsafe { std::env::set_var("PRODIGEE_VOICES", &folder) };
    voice::keep(made).unwrap();
    let notes = [(4.0, 50, 8.0), (12.0, 55, 8.0), (20.0, 53, 8.0)];
    let p = project(json!({"voice": "Mine", "vibrato": 0, "human": 0, "level": 0}), &notes, "luna de miel");
    let x = sung(&p, 40.0);
    for (step, pitch, _) in [notes[0], notes[1]] {
        let mid = at(&x, step as f64 + 3.0, step as f64 + 5.0);
        let want = 440.0 * 2f64.powf((pitch as f64 - 69.0) / 12.0);
        assert!((hertz(mid, want) / want).log2().abs() * 1200.0 < 20.0 && loud(mid) > 0.01, "{pitch} {}", loud(mid));
    }
    assert!(folder.join("mine_es.voice").exists());
    voice::forget(Tongue::Spanish).unwrap();
    assert!(voice::voice(4.0).is_none() && !folder.join("mine_es.voice").exists());
    assert!(loud(&sung(&p, 40.0)) == 0.0);
    std::fs::remove_dir(folder).unwrap();
}

//! The song: tempo, bars, clips, grooves, stretched sound and MIDI files.

use prodigee_core::analysis::render;
use prodigee_core::arrange::Touch;
use prodigee_core::dsp::{fft, to_db};
use prodigee_core::ops::Op;
use prodigee_core::project::{Clip, Content, Note, Point, Project};
use prodigee_core::take::{Take, Takes};
use prodigee_core::{demo, smf};
use serde_json::{Value, json};
use std::sync::Arc;

const SR: f64 = 48000.0;

fn project(ops: Value) -> Project {
    let mut p = Project::default();
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
    p
}

fn change(p: &mut Project, ops: Value) {
    p.apply(&serde_json::from_value::<Vec<Op>>(ops).unwrap()).unwrap();
}

/// A drum track with a kick in some steps.
fn kicks(steps: &[f32], len: f32) -> Project {
    let notes: Vec<Value> = steps.iter().map(|s| json!({"step": s, "pitch": 36})).collect();
    project(json!([{"op": "tempo", "bpm": 120}, {"op": "add", "kind": "drums", "id": "d"}, {"op": "clip", "id": "d", "clip": 1, "start": 0, "len": len, "notes": notes}]))
}

/// Seconds at which something starts.
fn starts(p: &Project, takes: &Takes, id: &str, steps: f32) -> Vec<f64> {
    let [l, _] = render(p, takes, SR, 0.0, steps, 0.0, &[id]).tracks.remove(id).unwrap();
    let mut found: Vec<f64> = Vec::new();
    let mut quiet = 5000;
    for (i, x) in l.iter().enumerate() {
        if x.abs() > 0.02 {
            if quiet > 2400 {
                found.push(i as f64 / SR);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    found
}

fn clip<'a>(p: &'a Project, id: &str, n: u32) -> &'a Clip {
    p.module(id).unwrap().clip(n).unwrap()
}

fn notes(p: &Project, id: &str, n: u32) -> Vec<Note> {
    match &clip(p, id, n).content {
        Content::Notes(n) => n.clone(),
        _ => panic!("it has audio"),
    }
}

#[test]
fn the_tempo_changes_along_the_song() {
    let mut p = kicks(&[0.0, 16.0, 32.0, 48.0], 64.0);
    change(&mut p, json!([{"op": "tempos", "points": [{"step": 0, "value": 120}, {"step": 16, "value": 120}, {"step": 32, "value": 60}, {"step": 32, "value": 180}]}]));
    let time = p.time();
    // the integral of a straight line, by hand
    let slow = (0..160_000).map(|i| 15.0 / (120.0 - 60.0 * (i as f64 + 0.5) / 160_000.0) * 16.0 / 160_000.0).sum::<f64>();
    let expected = [0.0, 2.0, 2.0 + slow, 2.0 + slow + 16.0 * 15.0 / 180.0];
    for (step, s) in [0.0, 16.0, 32.0, 48.0].into_iter().zip(expected) {
        assert!((time.seconds(step) - s).abs() < 1e-6, "{step}: {} {s}", time.seconds(step));
        assert!((time.step(s) - step).abs() < 1e-6);
    }
    let heard = starts(&p, &Takes::new(), "d", 64.0);
    for (a, b) in heard.iter().zip(expected) {
        assert!((a - b).abs() < 0.0015, "{heard:?} {expected:?}");
    }
    assert_eq!(heard.len(), 4);
    // sound goes on at its own pace, whatever the tempo does
    let x: Vec<f64> = (0..6 * 48000).map(|i| (i as f64 * 0.05).sin() * 0.5).collect();
    let takes: Takes = [("t".to_string(), Arc::new(Take::of(SR, &x, &x)))].into();
    change(&mut p, json!([{"op": "add", "kind": "audio", "id": "a"}, {"op": "clip", "id": "a", "clip": 1, "start": 4, "len": 40, "audio": {"take": "t"}}]));
    let [l, _] = render(&p, &takes, SR, 0.0, 40.0, 0.0, &["a"]).tracks.remove("a").unwrap();
    let from = (time.seconds(4.0) * SR) as usize;
    let worst = (2000..200_000).map(|i| (l[from + i] - x[i]).abs()).fold(0.0, f64::max);
    assert!(worst < 2e-3, "{worst}");
    // a tempo for all takes the curve away
    change(&mut p, json!([{"op": "tempo", "bpm": 90}]));
    assert!(p.tempos.is_empty());
}

#[test]
fn bars_can_be_of_any_size() {
    let p = project(json!([{"op": "meters", "meters": [{"step": 32, "beats": 3, "unit": 4}, {"step": 56, "beats": 7, "unit": 8}]}]));
    let bars = p.bars();
    assert_eq!([0, 1, 2, 3, 4, 5].map(|b| bars.step(b)), [0.0, 16.0, 32.0, 44.0, 56.0, 70.0]);
    assert_eq!(bars.place(0.0), (1, 1, 1));
    assert_eq!(bars.place(37.0), (3, 2, 2));
    assert_eq!(bars.place(58.0), (5, 2, 1));
    assert_eq!(bars.around(60.0), (56.0, 70.0));
    let beats: Vec<_> = std::iter::successors(Some(bars.beat(28.0)), |b| Some(bars.beat(b.0 + 0.1))).take(9).collect();
    assert_eq!(beats, [(28.0, false), (32.0, true), (36.0, false), (40.0, false), (44.0, true), (48.0, false), (52.0, false), (56.0, true), (58.0, false)]);
    assert!(Project::default().apply(&[serde_json::from_value(json!({"op": "meters", "meters": [{"step": 0, "beats": 0, "unit": 4}]})).unwrap()]).is_err());
}

#[test]
fn a_groove_moves_the_notes_and_leaves_them_written() {
    let steps: Vec<f32> = (0..16).map(|i| i as f32 * 2.0).collect();
    let mut p = kicks(&steps, 32.0);
    // hats, which end before the next one
    p.apply(&p.ops_to_touch("d", 1, &[], Touch::Transpose(6))).unwrap();
    let plain = starts(&p, &Takes::new(), "d", 40.0);
    assert_eq!(plain.len(), 16);
    change(&mut p, json!([{"op": "track", "id": "d", "groove": {"late": 0.4}}]));
    let late = starts(&p, &Takes::new(), "d", 40.0);
    assert!(late.iter().zip(&plain).all(|(a, b)| (a - b - 0.05).abs() < 0.002), "{late:?}");
    // before the beat, only the first one cannot
    change(&mut p, json!([{"op": "track", "id": "d", "groove": {"late": -0.4}}]));
    let early = starts(&p, &Takes::new(), "d", 40.0);
    assert!(early.iter().zip(&plain).skip(1).all(|(a, b)| (a - b + 0.05).abs() < 0.002), "{early:?}");
    change(&mut p, json!([{"op": "track", "id": "d", "groove": {"loose": 1}}]));
    let loose = starts(&p, &Takes::new(), "d", 40.0);
    assert_eq!(loose.len(), 16);
    let off: Vec<f64> = loose.iter().zip(&plain).map(|(a, b)| a - b).collect();
    assert!(off.iter().all(|x| x.abs() < 0.027) && off.iter().any(|x| *x > 0.005) && off.iter().any(|x| *x < -0.005), "{off:?}");
    assert_eq!(loose, starts(&p, &Takes::new(), "d", 40.0), "always the same");
    assert_eq!(notes(&p, "d", 1).len(), 16);
    // a clip that repeats sounds as many times as before
    change(&mut p, json!([{"op": "clip", "id": "d", "clip": 1, "cycle": 8}]));
    assert_eq!(starts(&p, &Takes::new(), "d", 40.0).len(), 16);
}

#[test]
fn a_muted_clip_is_kept_and_does_not_sound() {
    let mut p = kicks(&[0.0], 16.0);
    change(&mut p, json!([{"op": "copy_clip", "id": "d", "clip": 1, "new": 2, "start": 16}, {"op": "mark", "id": "d", "clip": 1, "mute": true, "name": "Intro", "color": 3}]));
    assert_eq!(starts(&p, &Takes::new(), "d", 32.0).len(), 1);
    let again = Project::from_json(&p.to_json()).unwrap();
    assert_eq!(again, p);
    assert_eq!((clip(&again, "d", 1).name.as_deref(), clip(&again, "d", 1).color, clip(&again, "d", 1).mute), (Some("Intro"), Some(3), true));
    // both halves keep it
    let ops = p.ops_to_split("d", 1, 8.0);
    p.apply(&ops).unwrap();
    assert!(clip(&p, "d", 3).mute && clip(&p, "d", 3).name.as_deref() == Some("Intro"));
    change(&mut p, json!([{"op": "mark", "id": "d", "clip": 1, "mute": false, "name": "", "color": 255}]));
    assert_eq!((clip(&p, "d", 1).name.clone(), clip(&p, "d", 1).color), (None, None));
}

#[test]
fn notes_are_touched() {
    let mut p = kicks(&[0.3, 4.2, 7.6], 8.0);
    let touch = |chosen: &[usize], t| {
        let mut q = p.clone();
        q.apply(&p.ops_to_touch("d", 1, chosen, t)).unwrap();
        (notes(&q, "d", 1), clip(&q, "d", 1).len)
    };
    let steps = |n: &[Note]| n.iter().map(|n| (n.step * 100.0).round() / 100.0).collect::<Vec<_>>();
    assert_eq!(steps(&touch(&[], Touch::Quantize { grid: 1.0, strength: 1.0, ends: false }).0), [0.0, 4.0, 7.0]);
    assert_eq!(steps(&touch(&[], Touch::Quantize { grid: 1.0, strength: 0.5, ends: false }).0), [0.15, 4.1, 7.8]);
    assert_eq!(steps(&touch(&[1], Touch::Quantize { grid: 1.0, strength: 1.0, ends: false }).0), [0.3, 4.0, 7.6]);
    let (slow, len) = touch(&[], Touch::Scale(2.0));
    assert_eq!((steps(&slow), len), (vec![0.6, 8.4, 15.2], 16.0));
    assert_eq!(steps(&touch(&[], Touch::Reverse).0), [0.0, 2.8, 6.7]);
    let legato = touch(&[], Touch::Legato { gap: 0.0 }).0;
    assert!((legato[0].len - 3.9).abs() < 1e-4 && (legato[2].len - 0.4).abs() < 1e-4);
    assert_eq!(touch(&[0], Touch::Transpose(12)).0[0].pitch, 48);
    assert!(touch(&[], Touch::Ramp { from: 0.2, to: 1.0 }).0.windows(2).all(|w| w[0].vel < w[1].vel));
    assert!(touch(&[], Touch::Velocity { times: 0.5, plus: 0.0 }).0.iter().all(|n| (n.vel - 0.4).abs() < 1e-6));

    // one that repeats and another one, together
    change(&mut p, json!([{"op": "clip", "id": "d", "clip": 1, "len": 12, "cycle": 8}, {"op": "clip", "id": "d", "clip": 2, "start": 16, "len": 8, "notes": [{"step": 1, "pitch": 38}]}]));
    p.apply(&p.ops_to_join("d", &[2, 1])).unwrap();
    assert_eq!(p.module("d").unwrap().clips.len(), 1);
    assert_eq!((steps(&notes(&p, "d", 1)), clip(&p, "d", 1).len, clip(&p, "d", 1).cycle), (vec![0.3, 4.2, 7.6, 8.3, 17.0], 24.0, None));
}

#[test]
fn time_is_opened_and_closed() {
    let mut p = kicks(&[0.0, 8.0], 16.0);
    change(&mut p, json!([
        {"op": "copy_clip", "id": "d", "clip": 1, "new": 2, "start": 32},
        {"op": "markers", "markers": [{"step": 32, "name": "Chorus"}, {"step": 0, "name": "Start"}]},
        {"op": "meters", "meters": [{"step": 32, "beats": 3, "unit": 4}]},
        {"op": "tempos", "points": [{"step": 0, "value": 100}, {"step": 32, "value": 140}]},
        {"op": "automate", "id": "d", "param": "kick_level", "points": [{"step": 0, "value": -10}, {"step": 32, "value": 0}]}
    ]));
    let before = p.clone();
    p.apply(&p.ops_to_open(8.0, 16.0)).unwrap();
    let at: Vec<_> = p.module("d").unwrap().clips.iter().map(|c| (c.start, c.len)).collect();
    assert_eq!(at, [(0.0, 8.0), (24.0, 8.0), (48.0, 16.0)]);
    assert_eq!((p.markers[1].step, p.meters[0].step, p.tempos[1].step), (48.0, 48.0, 48.0));
    p.apply(&p.ops_to_close(8.0, 24.0)).unwrap();
    let at: Vec<_> = p.module("d").unwrap().clips.iter().map(|c| (c.start, c.len)).collect();
    assert_eq!(at, [(0.0, 8.0), (8.0, 8.0), (32.0, 16.0)]);
    assert_eq!((&p.markers, &p.meters), (&before.markers, &before.meters));
    let level = |p: &Project, step| p.module("d").unwrap().at(p.module("d").unwrap().spec().param("kick_level").unwrap(), step);
    assert!((level(&p, 32.0) - 0.0).abs() < 1e-3);
    // what was inside goes away
    p.apply(&p.ops_to_close(0.0, 20.0)).unwrap();
    assert_eq!(p.module("d").unwrap().clips.iter().map(|c| c.start).collect::<Vec<_>>(), [12.0]);
}

#[test]
fn fades_cross_without_a_hole() {
    let x = vec![0.5; 48000 * 4];
    let takes: Takes = [("t".to_string(), Arc::new(Take::of(SR, &x, &x)))].into();
    let p = project(json!([
        {"op": "add", "kind": "audio", "id": "a"},
        {"op": "clip", "id": "a", "clip": 1, "start": 0, "len": 16, "audio": {"take": "t", "fade_in": 0.5, "fade_out": 1}}
    ]));
    let [l, _] = render(&p, &takes, SR, 0.0, 16.0, 0.0, &["a"]).tracks.remove("a").unwrap();
    assert!(l[0].abs() < 1e-6 && (l[12000] - 0.5 * 0.5f64.sqrt()).abs() < 1e-3 && (l[30000] - 0.5).abs() < 1e-6);
    assert!((l[72000] - 0.5 * 0.5f64.sqrt()).abs() < 1e-3 && l[95990].abs() < 1e-3);
}

fn strongest(x: &[f32]) -> (f64, f64) {
    let n = 1 << 16;
    let mut re: Vec<f64> = (0..n).map(|i| x.get(i).copied().unwrap_or(0.0) as f64 * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len().min(n) as f64).cos()) * ((i < x.len()) as u8 as f64)).collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let power: Vec<f64> = (0..n / 2).map(|i| re[i].powi(2) + im[i].powi(2)).collect();
    let best = (1..n / 2).max_by(|a, b| power[*a].total_cmp(&power[*b])).unwrap();
    let near: f64 = power[best.saturating_sub(12)..best + 12].iter().sum();
    (best as f64 * SR / n as f64, 10.0 * (near / power.iter().sum::<f64>()).log10())
}

#[test]
fn sound_is_stretched_without_changing_its_pitch() {
    let sine = |f: f64, n: usize| (0..n).map(|i| (i as f64 * f * std::f64::consts::TAU / SR).sin() as f32 * 0.5).collect::<Vec<_>>();
    let take = Take::new(SR as f32, sine(440.0, 96000), sine(660.0, 96000));
    for (times, semis) in [(1.0, 0.0), (1.5, 0.0), (0.6, 0.0), (1.0, 7.0), (1.0, -12.0), (2.0, 3.0)] {
        let new = take.stretched(times, semis);
        let long = new.seconds() as f64 / 2.0;
        assert!((long - times).abs() < 0.001, "{times}: {long}");
        for (x, f) in [(&new.left, 440.0), (&new.right, 660.0)] {
            let inside = &x[4800..x.len() - 4800];
            let (found, clean) = strongest(inside);
            let want = f * (semis / 12.0f64).exp2();
            let level = to_db((inside.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / inside.len() as f64).sqrt());
            println!("x{times} {semis:+} {f}: {found:.1} Hz, {clean:.2} dB of all in it, {level:.1} dB");
            assert!((1200.0 * (found / want).log2()).abs() < 5.0, "{times} {semis}: {found} {want}");
            assert!(clean > -0.05 && (level + 9.0).abs() < 0.3, "{times} {semis}: {clean} {level}");
        }
    }
    // a hit stays a hit, and where it has to be
    let mut x = vec![0f32; 96000];
    for hit in 0..4 {
        for i in 0..6000 {
            x[12000 + hit * 20000 + i] = ((i as f32 * 0.3).sin() + (i as f32 * 0.071).sin()) * 0.4 * (-(i as f32) / 900.0).exp();
        }
    }
    let new = Take::new(SR as f32, x.clone(), x).stretched(1.5, 0.0);
    for hit in 0..4 {
        let at = ((12000 + hit * 20000) as f64 * 1.5) as usize;
        let sum = |a: usize, b: usize| new.left[a..b].iter().map(|x| (*x as f64).powi(2)).sum::<f64>();
        let (before, after) = (sum(at - 4000, at - 600), sum(at - 600, at + 3400));
        println!("hit {hit}: {:.1} dB before it", 10.0 * (before / after).log10());
        assert!(before < after * 0.06, "hit {hit}: {before} {after}");
    }
    let back = take.reversed().reversed();
    assert!(back == take);
    assert!((take.normalized(-1.0).left.iter().fold(0f32, |m, x| m.max(*x)) - 0.891).abs() < 0.01);
}

#[test]
fn midi_files_go_and_come_back() {
    let mut p = demo::project();
    change(&mut p, json!([
        {"op": "tempos", "points": [{"step": 0, "value": 120}, {"step": 64, "value": 120}, {"step": 64, "value": 90}]},
        {"op": "meters", "meters": [{"step": 64, "beats": 6, "unit": 8}]},
        {"op": "markers", "markers": [{"step": 64, "name": "Verse"}]}
    ]));
    let data = smf::write(&p);
    let song = smf::read(&data).unwrap();
    let mut q = Project::default();
    let ops = q.ops_to_import(&song, 0.0);
    q.apply(&ops).unwrap();
    assert_eq!((&q.meters, &q.markers), (&p.meters, &p.markers));
    assert!((q.time().seconds(100.0) - p.time().seconds(100.0)).abs() < 1e-3);
    // the same notes at the same moments
    let all = |p: &Project| {
        let mut all: Vec<(i64, u8, i64)> = p.modules.iter().flat_map(|m| &m.clips).flat_map(|c| prodigee_core::arrange::flat(c).into_iter().map(|n| (((c.start + n.step) * 240.0).round() as i64, n.pitch, (n.vel * 127.0).round() as i64)).collect::<Vec<_>>()).collect();
        all.sort_unstable();
        all
    };
    assert_eq!(all(&q).len(), all(&p).len());
    assert_eq!(all(&q), all(&p));
    // one made by hand: running status, a note on with no velocity as its end
    let mut file = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x13".to_vec();
    file.extend([0, 0x90, 60, 100, 0x60, 60, 0, 0, 64, 90, 0x81, 0x40, 64, 0, 0, 0xff, 0x2f, 0, 0]);
    let song = smf::read(&file).unwrap();
    assert_eq!(song.tracks[0].notes.iter().map(|n| (n.step, n.pitch, n.len)).collect::<Vec<_>>(), [(0.0, 60, 4.0), (4.0, 64, 8.0)]);
    // rubbish is refused and nothing breaks
    for n in 0..data.len().min(400) {
        let _ = smf::read(&data[..n]);
        let mut bad = data.clone();
        bad[n] ^= 0x55;
        let _ = smf::read(&bad).map(|s| Project::default().ops_to_import(&s, 0.0));
    }
    assert!(smf::read(b"RIFF").is_err());
    let _ = Point { step: 0.0, value: 0.0 };
}

/// Each turn of the loop is recorded, and falls in its place to the sample.
#[test]
fn each_turn_of_the_loop_is_a_version() {
    use prodigee_core::document::Document;
    use prodigee_core::live;
    use prodigee_core::project::Content;
    let base = project(json!([{"op": "add", "kind": "audio", "id": "a"}, {"op": "tempo", "bpm": 120}, {"op": "loop", "on": true, "start": 4, "end": 8}]));
    // four steps at 120 are half a second. What comes in is its own number
    for (start, delay) in [(0.0, 0.0), (4.0, 0.01), (6.0, 0.0)] {
        let mut document = Document::new(base.clone(), Takes::new());
        let (mut control, mut player) = live::pair(&base, &Takes::new(), SR as f32);
        let mut input = control.open_input().unwrap();
        let mut n = 0u32;
        let mut run = |player: &mut live::Player, frames: usize| {
            for _ in 0..frames / 480 {
                for _ in 0..480 {
                    n += 1;
                    let _ = input.push([n as f32 / 1e6, 0.0]);
                }
                let mut out = [0f32; 960];
                player.render_all(&mut out, 2);
            }
        };
        run(&mut player, 4800);
        control.seek(start);
        run(&mut player, 480);
        // also in a file, where it is the same as in the end
        let files = std::env::temp_dir().join(format!("prodigee-aside-{}-{start}", std::process::id()));
        control.aside = Some(files.clone());
        control.record(0.0, &[None]);
        run(&mut player, 480 * 185);
        let aside = control.recording_aside().unwrap();
        control.stop();
        run(&mut player, 960);
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let recorded = loop {
            if let Some(r) = control.recorded() {
                break r;
            }
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        // 1.85 s: from 0 there are 2 whole turns and one of 0.35; from 4, 3 and
        // 0.35; from 6, a half, 3 and a little, that is not kept if it is short
        let take = recorded.sounds[0].take(0.0);
        let raw = take.left.to_vec();
        let size = (recorded.sounds[0].turns.len() + raw.len()) as u64 * 8;
        while std::fs::metadata(&aside.sounds[0].2).unwrap().len() < size {
            assert!(std::time::Instant::now() < limit);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let again = aside.clone().read().unwrap();
        assert_eq!((again.start, &again.sounds[0].turns, again.sounds[0].take(0.0)), (recorded.start, &recorded.sounds[0].turns, recorded.sounds[0].take(0.0)));
        // and if it ended in the middle of a frame
        std::fs::File::options().write(true).open(&aside.sounds[0].2).unwrap().set_len(size / 2 + 3).unwrap();
        let half = aside.clone().read().unwrap().sounds[0].take(0.0);
        assert!(half.left.len() > raw.len() / 2 - 9 && raw.starts_with(&half.left));
        std::fs::remove_file(&aside.sounds[0].2).unwrap();
        assert!(raw.iter().all(|x| x.is_finite()) && raw.windows(2).all(|w| (w[1] - w[0] - 1e-6).abs() < 2e-7), "there are holes");
        let (clip, ops) = document.ops_to_record("a", take, recorded.start, delay, &recorded.sounds[0].turns).unwrap();
        document.edit("Record", &ops).unwrap();
        let m = document.project().module("a").unwrap();
        let c = m.clip(clip).unwrap();
        assert_eq!((c.start, c.end()), (4.0, 8.0));
        assert_eq!(m.clips.len(), if start < 4.0 { 2 } else { 1 });
        let Content::Audio(s) = &c.content else { panic!() };
        let whole = [(0.0, 3), (4.0, 4), (6.0, 5)].iter().find(|x| x.0 == start).unwrap().1;
        assert_eq!(s.versions.len(), whole, "{start}: {:?}", s.versions);
        assert_eq!(s.version(), Some(whole - 2), "the last that is whole");
        // what sounds at step 5 of each version is what came in then
        let new = document.takes()[&s.take].clone();
        let first = ((4.0 - start) / 8.0 * SR as f32) as i64;
        for (k, v) in s.versions.iter().enumerate() {
            let at = ((v.offset + 0.125) as f64 * SR).round() as usize;
            let came = first + (k as i64 * 24000) + 6000 + (delay as f64 * SR) as i64;
            if came >= 0 && (came as usize) < raw.len() {
                assert!((new.left[at] - raw[came as usize]).abs() < 1.6e-6, "{start} {k}: {} {}", new.left[at], raw[came as usize]);
            } else {
                assert_eq!(new.left.get(at).copied().unwrap_or(0.0), 0.0);
            }
        }
    }
}

/// What is recorded over something keeps it, and each part has its own.
#[test]
fn parts_choose_their_version() {
    use prodigee_core::document::Document;
    use prodigee_core::project::Content;
    use prodigee_core::{file, take};
    let p = project(json!([{"op": "add", "kind": "audio", "id": "a"}, {"op": "tempo", "bpm": 120}]));
    let mut d = Document::new(p, Takes::new());
    for level in [0.1, 0.2, 0.3] {
        let (_, ops) = d.ops_to_record("a", Take::of(SR, &vec![level; 96000], &vec![level; 96000]), 0.0, 0.0, &[]).unwrap();
        d.edit("Record", &ops).unwrap();
    }
    let only = |d: &Document| {
        let m = d.project().module("a").unwrap();
        assert_eq!(m.clips.len(), 1);
        m.clips[0].clone()
    };
    let c = only(&d);
    let ops = d.project().ops_to_split("a", c.clip, 6.0);
    d.edit("Split", &ops).unwrap();
    let second = d.project().module("a").unwrap().clips.iter().find(|c| c.start == 6.0).unwrap().clone();
    let Content::Audio(s) = &second.content else { panic!() };
    assert_eq!((s.versions.len(), s.version()), (3, Some(2)));
    assert!(s.versions.iter().all(|v| (v.offset - 0.75).abs() < 1e-6));
    let op = Op::Clip { id: "a".into(), clip: second.clip, start: None, len: None, cycle: None, notes: None, audio: s.with_version(0) };
    d.edit("Version 1", &[op]).unwrap();
    let r = render(d.project(), d.takes(), SR, 0.0, 16.0, 0.0, &["a"]);
    let l = &r.tracks["a"][0];
    assert!((l[24000] - 0.3).abs() < 1e-6 && (l[60000] - 0.1).abs() < 1e-6);
    // nothing is lost in the file, also what does not sound
    assert_eq!(take::used(d.project(), d.takes()).count(), 3);
    let (q, takes) = file::load(&file::save(d.project(), d.takes()).unwrap()).unwrap();
    assert_eq!((&q, takes.len()), (d.project(), 3));
}

/// A clip that starts later or sooner plays the same notes at the same moments.
#[test]
fn a_clip_starts_somewhere_else() {
    let note = |step: f32, pitch: u8| Note { step, pitch, len: 1.0, vel: 0.8, word: Default::default(), hand: None };
    let clip = |cycle: Option<f32>, len: f32| Clip { clip: 1, start: 16.0, len, cycle, name: None, color: None, mute: false, content: Content::Notes(vec![note(0.0, 40), note(3.0, 41), note(5.5, 42), note(14.0, 43)]) };
    let heard = |c: &Clip, from: f32| {
        let mut all: Vec<_> = prodigee_core::arrange::flat(c).iter().map(|n| (((n.step + c.start) * 100.0).round() as i32, n.pitch)).filter(|n| n.0 >= (from * 100.0) as i32).collect();
        all.sort();
        all
    };
    for old in [clip(None, 16.0), clip(Some(16.0), 64.0), clip(Some(6.0), 40.0), clip(None, 8.0)] {
        for start in [17.0, 19.0, 21.5, 23.0] {
            let new = old.starting(start);
            assert_eq!((new.start, new.end()), (start, old.end()));
            assert_eq!(heard(&new, start), heard(&old, start), "{:?} from {start}", old.cycle);
            if let Content::Notes(notes) = &new.content {
                assert!(notes.iter().all(|n| n.step >= 0.0 && n.step < new.inside()));
            }
        }
        let sooner = old.starting(10.0);
        assert_eq!(heard(&sooner, 16.0), heard(&old, 16.0));
        assert_eq!(heard(&sooner, 0.0).len() > heard(&old, 0.0).len(), old.cycle.is_some(), "what repeats fills the new space");
    }
}

/// The notes that a shorter clip does not play are not heard after a change.
#[test]
fn what_does_not_fit_stays_quiet() {
    let mut p = Project::default();
    p.apply(&p.ops_to_add("synth")).unwrap();
    let ops: Vec<Op> = serde_json::from_value(serde_json::json!([
        {"op": "clip", "id": "synth1", "clip": 1, "start": 0, "len": 16, "notes": [{"step": 2, "pitch": 50}, {"step": 9, "pitch": 70}, {"step": 12, "pitch": 71}]},
        {"op": "clip", "id": "synth1", "clip": 1, "len": 8}
    ])).unwrap();
    p.apply(&ops).unwrap();
    for touch in [Touch::Reverse, Touch::Loosen { time: 0.1, vel: 0.1 }, Touch::Quantize { grid: 7.0, strength: 1.0, ends: false }, Touch::Scale(0.5), Touch::Scale(2.0), Touch::Transpose(3), Touch::Invert, Touch::Legato { gap: 0.0 }] {
        let mut q = p.clone();
        q.apply(&q.ops_to_touch("synth1", 1, &[], touch)).unwrap_or_else(|e| panic!("{touch:?}: {e}"));
        let c = q.module("synth1").unwrap().clip(1).unwrap();
        assert_eq!(prodigee_core::arrange::flat(c).len(), 1, "{touch:?}");
    }
}

use prodigee_core::analysis::{Render, measure, render};
use prodigee_core::songs::SONGS;
use std::sync::Mutex;
use std::time::Instant;

/// How loud each channel is in each part, and how long it takes against the time
/// that it lasts: `SONG=Neon BARS=4 cargo test --release --test songs -- --ignored --nocapture`.
/// Only the first bars of each part, so that it does not take long.
#[test]
#[ignore]
fn how_they_sound() {
    let wanted = std::env::var("SONG").unwrap_or_default();
    let bars: f32 = std::env::var("BARS").ok().and_then(|b| b.parse().ok()).unwrap_or(4.0);
    for song in SONGS.iter().filter(|s| s.name.contains(&wanted)) {
        let t = Instant::now();
        let (p, takes) = (song.make)();
        println!("{} made in {:.1?}, {:.0} s", song.name, t.elapsed(), p.time().seconds(p.end() as f64));
        let channels: Vec<&str> = p.modules.iter().filter(|m| m.kind == "channel").map(|m| m.id.as_str()).chain(["out"]).collect();
        let ends = p.markers.iter().skip(1).map(|m| m.step).chain([p.end()]);
        let parts: Vec<(&str, f32, f32)> = p.markers.iter().zip(ends).map(|(m, end)| (m.name.as_str(), m.step, (end - m.step).min(bars * 16.0))).collect();
        let made: Mutex<Vec<(usize, f64, Render)>> = Mutex::default();
        let next = Mutex::new(0..parts.len());
        std::thread::scope(|scope| {
            for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get() / 2).max(1) {
                scope.spawn(|| {
                    loop {
                        let Some(i) = next.lock().unwrap().next() else { return };
                        let t = Instant::now();
                        let r = render(&p, &takes, 48000.0, parts[i].1, parts[i].2, 0.0, &channels);
                        let long = r.tracks["out"][0].len() as f64 / 48000.0;
                        made.lock().unwrap().push((i, t.elapsed().as_secs_f64() / long, r));
                    }
                });
            }
        });
        let mut made = made.into_inner().unwrap();
        made.sort_by_key(|m| m.0);
        let row = |name: &str, of: &dyn Fn(&(usize, f64, Render)) -> String| println!("{name:12}{}", made.iter().map(|m| format!("{:>14}", of(m))).collect::<String>());
        row("", &|m| parts[m.0].0.chars().take(13).collect());
        row("cost", &|m| format!("{:.2}", m.1));
        row("limiter", &|m| format!("{:.1}", m.2.limiter_db));
        for band in measure(&made[0].2.tracks["out"], 48000.0).bands_db.keys() {
            row(&band[..band.len().min(11)], &|m| format!("{:.1}", measure(&m.2.tracks["out"], 48000.0).bands_db[band]));
        }
        for id in &channels {
            row(id, &|m| {
                let r = measure(&m.2.tracks[*id], 48000.0);
                if r.peak_db < -70.0 { "·".into() } else { format!("{:.1} {:.1}", r.loudness_lufs, r.peak_db) }
            });
        }
    }
}

/// They open as any other song: nothing is missing in them, they are saved and
/// read again, and a moment of the loudest part is loud, and not broken.
#[test]
fn they_are_whole() {
    for (song, loudest) in SONGS.iter().zip(["Storm", "Higher"]) {
        let (p, takes) = (song.make)();
        for m in &p.modules {
            let silent = m.spec().track == prodigee_core::catalog::Track::Notes && m.clips.is_empty();
            assert!(!silent, "{}: {} plays nothing", song.name, m.id);
        }
        let (again, back) = prodigee_core::file::load(&prodigee_core::file::save(&p, &takes).unwrap()).unwrap();
        assert!(again == p && back == takes, "{}", song.name);
        let at = p.markers.iter().find(|m| m.name == loudest).unwrap().step;
        let r = render(&p, &takes, 48000.0, at, 28.0, 0.0, &["out"]);
        let heard = measure(&r.tracks["out"], 48000.0);
        assert!((-14.0..-8.0).contains(&heard.loudness_lufs) && heard.peak_db <= 0.0 && r.limiter_db < 4.0, "{}: {heard:?}, {:.1} dB", song.name, r.limiter_db);
    }
}

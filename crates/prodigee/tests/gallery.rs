//! The pictures of single modules that are in the site and in the README: each one in a
//! song that is playing, so that its screen has something to show. Without the feature
//! `audio` nothing is heard while they are taken.
//! `PRODIGEE_SHOTS=dir cargo test --release -p prodigee --no-default-features --test gallery -- --ignored`

use eframe::egui::{pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use image::imageops::crop_imm;
use prodigee::app::App;
use prodigee_core::catalog::Place;
use prodigee_core::ops::Op;
use prodigee_core::project::Project;
use prodigee_core::songs::SONGS;
use std::time::{Duration, Instant};

const BAR: f32 = 16.0;
const FINE: f32 = 2.0;

enum How {
    /// It is already in the song.
    Is(&'static str),
    /// It goes between that channel and what comes into it, with a preset.
    Into(&'static str, &'static str),
    /// It plays the notes of that instrument, in its place, with a preset.
    For(&'static str, &'static str),
}
use How::*;

/// Its file and its kind, the song, the bar, how it gets there and what is changed in it.
type Shot = (&'static str, &'static str, &'static str, f32, How, &'static str);

const SHOTS: &[Shot] = &[
    // over a curve or a level
    ("equalizer", "equalizer", "Neon", 50.0, Into("saws_ch", ""),
        "b1_on=on b1_type=low_cut b1_slope=24 b1_freq=70 b2_on=on b2_freq=210 b2_gain=3.5 b2_q=1.2 b3_on=on b3_freq=620 b3_gain=-5 b3_q=2.2 b4_on=on b4_freq=1700 b4_gain=3 b4_q=1 b4_range=-6 b4_threshold=-34 b5_on=on b5_freq=3600 b5_gain=-3.5 b5_q=3 b6_on=on b6_type=high_shelf b6_freq=9000 b6_gain=4"),
    ("compressor", "comp", "How I", 8.0, Into("drums_ch", "Drums, snap"), ""),
    ("multiband", "multiband", "How I", 8.0, Into("drums_ch", "Over the top"), ""),
    ("heat", "heat", "Neon", 50.0, Into("bass_ch", "Synth, three fires"), ""),
    ("limiter", "limiter", "Armadillo", 14.0, Into("drums_ch", "Loud"), ""),
    ("gate", "gate", "How I", 8.0, Into("drums_ch", "Drums, tight"), ""),
    ("deesser", "deesser", "Neon", 18.0, Into("voice_ch", "Voice"), ""),
    ("reverb", "reverb", "Armadillo", 14.0, Into("lead_ch", "Hall that never ends"), ""),
    ("filter", "filter", "Neon", 50.0, Into("saws_ch", "Slow sweep"), ""),
    ("delay", "delay", "Neon", 50.0, Into("pluck_ch", "Tape echo"), ""),
    ("twin", "twin", "Neon", 50.0, Is("strings"), ""),
    // effects
    ("weather", "weather", "Neon", 50.0, Into("saws_ch", "Storm outside"), ""),
    ("skies", "skies", "Neon", 50.0, Into("saws_ch", "It falls upwards"), ""),
    ("ladders", "ladders", "snow", 30.0, Is("moons_climb"), ""),
    ("merry", "merry", "lightning", 24.0, Is("organ_turns"), ""),
    ("amp", "amp", "Armadillo", 14.0, Is("lead_amp"), ""),
    ("finisher", "finisher", "Neon", 50.0, Into("saws_ch", "For a dance floor"), ""),
    ("daylight", "daylight", "How I", 24.0, Into("drums_ch", "Every detail"), ""),
    ("mic", "mic", "Neon", 18.0, Is("voice_mic"), ""),
    ("tape", "tape", "Neon", 50.0, Into("saws_ch", "Worn cassette"), ""),
    ("echo", "echo", "lightning", 24.0, Is("guitar_echo"), ""),
    ("drum_bus", "drum_bus", "How I", 8.0, Is("drums_bus"), ""),
    ("heater", "heater", "lightning", 24.0, Is("drums_radio"), ""),
    ("preamp", "preamp", "lightning", 24.0, Is("voice_iron"), ""),
    ("sweeper", "sweeper", "Neon", 50.0, Into("saws_ch", "Forty steps"), ""),
    ("vocoder", "vocoder", "Neon", 50.0, Is("mouth"), ""),
    // instruments
    ("neighbours", "neighbours", "Armadillo", 14.0, Is("drums"), ""),
    ("crossroads", "crossroads", "snow", 30.0, Is("floor"), ""),
    ("lightyear", "lightyear", "snow", 30.0, Is("light"), ""),
    ("basil", "basil", "Neon", 50.0, For("saws", "It eats itself"), ""),
    ("plush", "plush", "Neon", 50.0, For("saws", "Bass and stairs"), ""),
    ("rosin", "rosin", "lightning", 40.0, Is("strings"), ""),
    ("low_four", "low_four", "Armadillo", 14.0, Is("bass"), ""),
    ("operators", "operators", "Neon", 50.0, For("saws", "Small tines"), ""),
    ("organ", "organ", "Armadillo", 14.0, Is("organ"), ""),
    ("donna", "donna", "Neon", 50.0, For("saws", "Aria"), ""),
    ("steeple", "steeple", "snow", 40.0, Is("square"), ""),
    ("singer", "singer", "Neon", 18.0, Is("voice"), ""),
    ("prism", "prism", "Neon", 50.0, Is("saws"), ""),
    ("real_guitar", "real_guitar", "Armadillo", 14.0, Is("lead"), ""),
    ("modular", "modular", "Neon", 50.0, For("saws", "Bell of two sines"), ""),
    ("drums_808", "drums_808", "Neon", 50.0, For("drums", "Electro 1982"), ""),
    ("beat_drum", "beat_drum", "Neon", 50.0, For("drums", "Purple"), ""),
    ("graintable", "graintable", "Neon", 50.0, For("saws", ""), ""),
    // those that write notes
    ("four_minds", "four_minds", "lightning", 24.0, Is("drops"), ""),
    ("harmony", "harmony", "Neon", 18.0, Is("voice_all"), ""),
    ("arp", "arp", "Neon", 50.0, Is("fingers"), ""),
    ("progress", "progress", "Neon", 50.0, For("saws", "Neo soul"), ""),
    ("lanes", "lanes", "Neon", 50.0, For("saws", "Acid line"), ""),
    ("steps", "steps", "Neon", 50.0, For("saws", "Acid one"), ""),
    ("stacked", "stacked", "Neon", 50.0, For("saws", ""), ""),
];

fn put(p: &mut Project, file: &str, kind: &str, how: &How, set: &str) -> Result<String, String> {
    let id = match how {
        Is(id) => id.to_string(),
        Into(_, preset) | For(_, preset) => {
            // a name that a person would give it
            let id = match how {
                Into(channel, _) => format!("{}_{file}", channel.trim_end_matches("_ch")),
                For("drums", _) => "beat".into(),
                _ => "keys".into(),
            };
            let mut ops = vec![serde_json::json!({"op": "add", "kind": kind, "id": id})];
            if !preset.is_empty() {
                ops.push(serde_json::json!({"op": "preset", "id": id, "name": preset}));
            }
            if let Into(channel, _) = how {
                let from = p.cable_to(channel, "in").ok_or("nothing comes into it")?.from.clone();
                ops.push(serde_json::json!({"op": "connect", "from": format!("{}.{}", from.module, from.port), "to": format!("{id}.in")}));
                ops.push(serde_json::json!({"op": "connect", "from": format!("{id}.out"), "to": format!("{channel}.in")}));
            }
            let values: serde_json::Map<_, _> = set.split_whitespace().filter_map(|w| w.split_once('=')).map(|(k, v)| (k.to_string(), v.parse::<f32>().map_or_else(|_| serde_json::json!(v.replace('_', " ")), |v| serde_json::json!(v)))).collect();
            ops.push(serde_json::json!({"op": "set", "id": id, "params": values}));
            p.apply(&serde_json::from_value::<Vec<Op>>(ops.into()).unwrap())?;
            if let For(other, _) = how {
                let clips = p.module(other).ok_or("no such track")?.clips.clone();
                p.modules.iter_mut().find(|m| m.id == id).unwrap().clips = clips;
                let spec = p.module(&id).unwrap().spec();
                if spec.outputs.iter().any(|o| o.key == "out") {
                    let to = p.cables.iter().find(|c| c.from.module == *other).map(|c| c.to.clone()).ok_or("it goes nowhere")?;
                    p.connect(serde_json::from_value(format!("{id}.out").into()).unwrap(), to)?;
                }
            }
            id
        }
    };
    let at = p.modules.iter().position(|m| m.id == id).ok_or("it is not in the song")?;
    let module = p.modules.remove(at);
    p.modules.insert(0, module);
    // where it ends is seen in the head of the next one, and channels have none
    let next = p.modules.iter().skip(1).position(|m| m.spec().place == Place::Rack).ok_or("it is alone")? + 1;
    let next = p.modules.remove(next);
    p.modules.insert(1, next);
    Ok(id)
}

/// One of every `of`, from `first`: each part is a test, so that they go at once.
fn part(first: usize, of: usize) {
    let dir = std::env::var("PRODIGEE_SHOTS").expect("PRODIGEE_SHOTS says where they go");
    let only = std::env::var("PRODIGEE_ONLY").unwrap_or_default();
    let only: Vec<_> = only.split_whitespace().collect();
    for (file, kind, song, bar, how, set) in SHOTS.iter().filter(|s| only.is_empty() || only.contains(&s.0)).skip(first).step_by(of) {
        let (mut project, takes) = (SONGS.iter().find(|s| s.name.contains(song)).unwrap().make)();
        let id = match put(&mut project, file, kind, how, set) {
            Ok(id) => id,
            Err(e) => {
                println!("{file}: {e}");
                continue;
            }
        };
        let next = project.modules[1].id.clone();
        let from = bar * BAR;
        let mut h = Harness::builder().with_size(vec2(940.0, 2200.0)).with_pixels_per_point(FINE).with_step_dt(1.0 / 30.0).build_eframe(move |cx| App::plays(&cx.egui_ctx, project, takes, from));
        if *file == "equalizer" {
            // the band of 1700 Hz is chosen, so that its knobs are seen
            h.run_steps(4);
            let r = h.get_by_label(&format!("{id} screen")).rect();
            let at = pos2(r.left() + r.width() * (1700.0f32 / 20.0).log(1000.0), r.center().y - r.height() * 0.5 * 3.0 / 11.4);
            h.hover_at(at);
            h.step();
            h.drag_at(at);
            h.step();
            h.drop_at(at);
            h.step();
            h.hover_at(pos2(2.0, 2.0));
        }
        for (theme, long) in [("Walnut", 5.0), ("Aphelion", 2.0)] {
            let ctx = h.ctx.clone();
            h.state_mut().wear(&ctx, theme);
            let start = Instant::now();
            while start.elapsed().as_secs_f32() < long {
                h.step();
                std::thread::sleep(Duration::from_millis(25));
            }
            let whole = h.render().expect("a renderer");
            let top = h.get_by_label(&format!("Fold {id}")).rect();
            let below = h.query_by_label(&format!("Fold {next}")).expect("in the window").rect().top();
            // from the head of one to that of the other, without what is between them
            let (x, y) = ((940.0 - 860.0) / 2.0, top.top() - 6.0);
            crop_imm(&whole, (x * FINE) as u32, (y * FINE) as u32, (860.0 * FINE) as u32, ((below - top.top() - 4.0) * FINE) as u32)
                .to_image()
                .save(format!("{dir}/{file}_{}.png", theme.to_lowercase()))
                .expect("the folder exists");
        }
    }
}

macro_rules! parts {
    ($($name:ident $first:literal)*) => { $(#[test] #[ignore = "takes the pictures of the site"] fn $name() { part($first, 6); })* };
}
parts! { one 0 two 1 three 2 four 3 five 4 six 5 }

/// The whole window while it plays, for `www/hero.sh`: the same moment in two themes.
#[test]
#[ignore = "takes the pictures of the site"]
fn window() {
    let dir = std::env::var("PRODIGEE_SHOTS").expect("PRODIGEE_SHOTS says where they go");
    let (mut project, takes) = (SONGS.iter().find(|s| s.name == "Slow lightning").unwrap().make)();
    // what moves goes at the top of the rack
    for id in ["drops", "organ_turns"] {
        let at = project.modules.iter().position(|m| m.id == id).expect("in the song");
        let module = project.modules.remove(at);
        project.modules.insert(0, module);
    }
    let mut h = Harness::builder().with_size(vec2(1300.0, 900.0)).with_pixels_per_point(FINE).with_step_dt(1.0 / 30.0).build_eframe(move |cx| App::plays(&cx.egui_ctx, project, takes, 24.0 * BAR));
    for (theme, long) in [("Walnut", 6.0), ("Aphelion", 0.1)] {
        let ctx = h.ctx.clone();
        h.state_mut().wear(&ctx, theme);
        let start = Instant::now();
        while start.elapsed().as_secs_f32() < long {
            h.step();
            std::thread::sleep(Duration::from_millis(20));
        }
        h.render().expect("a renderer").save(format!("{dir}/window_{}.png", theme.to_lowercase())).expect("the folder exists");
    }
}

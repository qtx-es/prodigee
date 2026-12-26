//! Renders without a sound card, and measures: these are the ears of the AI.

use crate::dsp::{Biquad, BiquadState, db, fft, to_db};
use crate::engine::{BLOCK, Engine, Message, Plan};
use crate::project::Project;
use serde::Serialize;
use std::collections::BTreeMap;

pub struct Render {
    pub sr: f32,
    /// Left and right of each module that gives sound; `out` is the whole song.
    pub tracks: BTreeMap<String, [Vec<f32>; 2]>,
}

/// `only`: keep the sound of these modules; empty, of all.
pub fn render(project: &Project, sr: f32, bars: f32, tail: f32, only: &[&str]) -> Render {
    let mut engine = Engine::new(Box::new(Plan::new(project, sr, |_| Default::default())), sr);
    engine.handle(Message::Play);
    let song = bars as f64 * 16.0 * 60.0 / (project.tempo as f64 * 4.0) * sr as f64;
    let blocks = |samples: f64| (samples / BLOCK as f64).ceil() as usize;
    let mut tracks = BTreeMap::<String, [Vec<f32>; 2]>::new();
    for (n, playing) in [(blocks(song), true), (blocks((tail * sr) as f64), false)] {
        if !playing {
            engine.handle(Message::Stop);
        }
        for _ in 0..n {
            engine.step_block(|id, signal| {
                if !only.is_empty() && !only.contains(&id) {
                    return;
                }
                if !tracks.contains_key(id) {
                    tracks.insert(id.into(), Default::default());
                }
                let track = tracks.get_mut(id).expect("just inserted");
                track[0].extend_from_slice(&signal.l);
                track[1].extend_from_slice(&signal.r);
            });
        }
    }
    Render { sr, tracks }
}

#[derive(Serialize, Debug, Clone)]
pub struct Report {
    pub peak_db: f32,
    pub loudness_lufs: f32,
    /// Peak minus RMS: high is punchy, low is squashed.
    pub crest_db: f32,
    /// 1 is mono, 0 is wide, negative loses sound when it is added to mono.
    pub correlation: f32,
    /// Level of each band compared with the whole, in dB.
    pub bands_db: BTreeMap<&'static str, f32>,
}

const BANDS: [(&str, f32, f32); 6] = [
    ("1 sub 20-60", 20.0, 60.0),
    ("2 bass 60-200", 60.0, 200.0),
    ("3 low mid 200-600", 200.0, 600.0),
    ("4 mid 600-2k", 600.0, 2000.0),
    ("5 high mid 2k-6k", 2000.0, 6000.0),
    ("6 high 6k-20k", 6000.0, 20000.0),
];

fn round(x: f32) -> f32 {
    (x * 10.0).round() / 10.0
}

pub fn measure(track: &[Vec<f32>; 2], sr: f32) -> Report {
    let [l, r] = track;
    let peak = l.iter().chain(r).fold(0f32, |m, x| m.max(x.abs()));
    let power = |x: &[f32]| x.iter().map(|x| (x * x) as f64).sum::<f64>();
    let (pl, pr) = (power(l), power(r));
    let rms = ((pl + pr) / (2 * l.len()).max(1) as f64).sqrt() as f32;
    let cross: f64 = l.iter().zip(r).map(|(a, b)| (a * b) as f64).sum();
    let correlation = if pl * pr > 0.0 { (cross / (pl * pr).sqrt()) as f32 } else { 1.0 };
    Report {
        peak_db: round(to_db(peak)),
        loudness_lufs: round(loudness(track, sr)),
        crest_db: round(to_db(peak) - to_db(rms)),
        correlation: (correlation * 100.0).round() / 100.0,
        bands_db: bands(track, sr),
    }
}

/// Integrated loudness as in ITU BS.1770, with its two gates.
fn loudness(track: &[Vec<f32>; 2], sr: f32) -> f32 {
    let (shelf, cut) = (Biquad::shelf(-1.0, 1500.0, 4.0, sr), Biquad::highpass(38.0, 0.5, sr));
    let weighted = track.each_ref().map(|x| {
        let (mut a, mut b) = (BiquadState::default(), BiquadState::default());
        x.iter().map(|&x| cut.tick(&mut b, shelf.tick(&mut a, x))).collect::<Vec<_>>()
    });
    let (window, hop) = ((0.4 * sr) as usize, (0.1 * sr) as usize);
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len().max(1) as f64;
    let lufs = |power: f64| (-0.691 + 10.0 * power.max(1e-12).log10()) as f32;
    let powers: Vec<f64> = (0..track[0].len().saturating_sub(window - 1))
        .step_by(hop)
        .map(|i| weighted.iter().map(|x| x[i..i + window].iter().map(|x| (x * x) as f64).sum::<f64>() / window as f64).sum())
        .filter(|&p| lufs(p) > -70.0)
        .collect();
    let gate = lufs(mean(&powers)) - 10.0;
    let loud: Vec<f64> = powers.into_iter().filter(|&p| lufs(p) > gate).collect();
    lufs(mean(&loud)).max(-70.0)
}

fn bands(track: &[Vec<f32>; 2], sr: f32) -> BTreeMap<&'static str, f32> {
    const N: usize = 4096;
    let mut power = [0f64; BANDS.len()];
    for x in track {
        for part in x.as_chunks::<N>().0 {
            let hann = |i: usize| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
            let mut re: Vec<f32> = part.iter().enumerate().map(|(i, x)| x * hann(i)).collect();
            let mut im = vec![0.0; N];
            fft(&mut re, &mut im);
            for i in 1..N / 2 {
                let freq = i as f32 * sr / N as f32;
                if let Some(band) = BANDS.iter().position(|b| (b.1..b.2).contains(&freq)) {
                    power[band] += (re[i] * re[i] + im[i] * im[i]) as f64;
                }
            }
        }
    }
    let all = power.iter().sum::<f64>();
    let level = |p: f64| if all > 0.0 { round((10.0 * (p / all).max(1e-9).log10()) as f32) } else { -90.0 };
    BANDS.iter().zip(power).map(|(b, p)| (b.0, level(p))).collect()
}

#[derive(Serialize, Debug)]
pub struct Listening {
    pub bars: f32,
    /// How much the limiter of the output had to turn down the loudest peak.
    pub limiter_db: f32,
    pub mix: Report,
    /// What each module gives, before the mixer. CV sources are not here.
    pub modules: BTreeMap<String, Report>,
}

pub fn listen(project: &Project, bars: f32) -> Listening {
    let bars = bars.clamp(1.0, 32.0);
    let sr = 48000.0;
    let mut render = render(project, sr, bars, 0.0, &[]);
    let mix = render.tracks.remove("out").expect("every project has an output");
    let feed = project.cable_to("out", "in").and_then(|c| render.tracks.get(&c.from.module));
    let volume = project.module("out").and_then(|m| m.params.get("volume")).copied().unwrap_or(0.0);
    let before = feed.map_or(0.0, |t| t.iter().flatten().fold(0f32, |m, x| m.max(x.abs()))) * db(volume);
    render.tracks.retain(|id, _| project.module(id).is_some_and(|m| m.kind != "lfo"));
    Listening {
        bars,
        limiter_db: round((to_db(before) + 0.3).max(0.0)),
        mix: measure(&mix, sr),
        modules: render.tracks.iter().map(|(id, t)| (id.clone(), measure(t, sr))).collect(),
    }
}

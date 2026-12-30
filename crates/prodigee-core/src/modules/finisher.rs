use crate::analysis::{self, Report};
use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log};
use crate::dsp::{Biquad, BiquadState, Limiter, Loudness, Quad, Ramp, Split, bend, db, db_gain, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use crate::ops::Op;
use crate::project::Project;
use crate::take::{Take, Takes};

crate::params! {
    cut: log("Low cut", "Equalizer", 10.0, 60.0, 22.0, "Hz"),
    low: lin("Low", "Equalizer", -8.0, 8.0, 0.0, "dB"),
    warm: lin("Warm", "Equalizer", -8.0, 8.0, 0.0, "dB"),
    mid: lin("Mid", "Equalizer", -8.0, 8.0, 0.0, "dB"),
    clear: lin("Clear", "Equalizer", -8.0, 8.0, 0.0, "dB"),
    air: lin("Air", "Equalizer", -8.0, 8.0, 0.0, "dB"),
    glue: lin("Glue", "Dynamics", 0.0, 1.0, 0.3, ""),
    even: lin("Even", "Dynamics", 0.0, 1.0, 0.2, ""),
    color: lin("Color", "Color", 0.0, 1.0, 0.2, ""),
    shine: lin("Shine", "Color", 0.0, 1.0, 0.0, ""),
    mono: log("Mono under", "Image", 20.0, 400.0, 90.0, "Hz"),
    width: lin("Width", "Image", 0.0, 2.0, 1.0, ""),
    gain: lin("Loudness", "Loudness", -6.0, 18.0, 0.0, "dB"),
    dense: lin("Density", "Loudness", 0.0, 1.0, 0.0, ""),
    ceiling: lin("Ceiling", "Loudness", -6.0, 0.0, -1.0, "dB"),
    release: log("Release", "Loudness", 0.02, 1.0, 0.08, "s"),
}

pub static SPEC: Spec = Spec {
    kind: "finisher",
    title: "Last Mile",
    about: "All that a mix needs at the end, in one module and in its order: an equalizer of five wide bands (`low` 80 Hz, `warm` 250, `mid` 900, `clear` 3.5k, `air` 12k), a slow compressor of the whole (`glue`), three bands that hold what jumps out of the balance that the song itself has (`even`), tape (`color`) and harmonics over 6 kHz (`shine`), width without touching the lows (`mono` puts them in the center), and loudness: `gain` goes into a curve (`dense`) and a limiter that never goes over `ceiling`, also between samples. It goes in the insert of the master: out.insert_send -> finisher.in, finisher.out -> out.insert_return. The person has a button that listens to the song and sets it for a loudness. Quiet music for listening is around -16 to -14 LUFS, most songs -11 to -9, hard electronic music -8 to -6.",
    color: [150, 116, 60],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE + Limiter::LATE,
    plugin: None,
    build: |sr| Box::new(Finisher {
        sides: Default::default(), side: BiquadState::default(), split: Split::default(), quad: Quad::default(), limiter: Limiter::default(),
        glue: [0.0; 2], usual: [-24.0; 3], now: [-60.0; 3], move_: [0.0; 3], gain: Ramp::default(), lowest: 1.0, meter: Loudness::new(sr), playing: false,
    }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Only finish", group: "Mix", params: "glue=0.2 even=0.1 color=0.1 gain=1" },
    Preset { name: "Warm and round", group: "Mix", params: "low=1 warm=0.5 air=-0.5 glue=0.4 color=0.5 gain=1" },
    Preset { name: "Open", group: "Mix", params: "warm=-1 clear=1 air=2 shine=0.3 width=1.2 glue=0.2 gain=1" },
    Preset { name: "Loud", group: "Mix", params: "low=0.5 warm=-1 clear=0.5 glue=0.5 even=0.4 color=0.3 gain=4 dense=0.5 ceiling=-0.8" },
    Preset { name: "For a dance floor", group: "Mix", params: "cut=28 low=1.5 warm=-1.5 air=1 mono=140 glue=0.4 even=0.5 gain=4.5 dense=0.6 ceiling=-0.6 release=0.05" },
];

#[derive(Default)]
struct Side {
    eq: [BiquadState; 6],
    shine: BiquadState,
    tape: f64,
}

struct Finisher {
    sides: [Side; 2],
    side: BiquadState,
    split: Split,
    quad: Quad,
    limiter: Limiter,
    /// What the compressor of the whole takes away, and what it took lately.
    glue: [f64; 2],
    /// For each band, how loud it usually is compared with the whole, how loud
    /// it is now, and how much it is being moved.
    usual: [f64; 3],
    now: [f64; 3],
    move_: [f64; 3],
    gain: Ramp,
    lowest: f64,
    meter: Loudness,
    playing: bool,
}

/// The frequencies of the equalizer and how wide each one is; the first and the
/// last are shelves.
const BANDS: [(f64, f64); 5] = [(80.0, 0.6), (250.0, 0.6), (900.0, 0.55), (3500.0, 0.6), (12000.0, 0.6)];

fn equalizer(cut: f64, gains: [f64; 5], sr: f64) -> [Option<Biquad>; 6] {
    std::array::from_fn(|i| match i {
        0 => (cut > 10.5).then(|| Biquad::highpass(cut, 0.707, sr)),
        _ if gains[i - 1] == 0.0 => None,
        1 => Some(Biquad::shelf_q(1.0, BANDS[0].0, BANDS[0].1, gains[0], sr)),
        5 => Some(Biquad::shelf_q(-1.0, BANDS[4].0 * 0.75, BANDS[4].1, gains[4], sr)),
        _ => Some(Biquad::peak(BANDS[i - 1].0, BANDS[i - 1].1, gains[i - 1], sr)),
    })
}

impl Processor for Finisher {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        if cx.playing && !self.playing {
            self.meter.reset();
        }
        self.playing = cx.playing;
        let eq = equalizer(g(P::cut), [P::low, P::warm, P::mid, P::clear, P::air].map(g), sr);
        let (glue, even, dense) = (g(P::glue), g(P::even), g(P::dense));
        let [attack, back, lately] = [0.03, 0.18, 1.6].map(|t| pole(t, sr));
        let [quick, slow, usual, moves] = [0.02, 0.2, 6.0, 0.06].map(|t| pole(t, sr));
        let at = Split::at(180.0, 3200.0, sr);
        let (wide, mono) = (g(P::width), Biquad::highpass(g(P::mono), 0.6, sr));
        let centered = g(P::mono) > 20.5;
        let (l, r) = inputs.audio(0);
        let mut x = [*l, *r];
        for i in 0..BLOCK {
            let mut y = [x[0][i], x[1][i]];
            for (y, side) in y.iter_mut().zip(&mut self.sides) {
                for (f, state) in eq.iter().zip(&mut side.eq) {
                    if let Some(f) = f {
                        *y = f.tick(state, *y);
                    }
                }
            }
            let whole = to_db(y[0].abs().max(y[1].abs()));
            let parts = self.split.tick(y, &at);
            y = [0.0; 2];
            for (k, part) in parts.iter().enumerate() {
                let loud = to_db(part[0].abs().max(part[1].abs())).max(-90.0);
                self.now[k] += (loud - self.now[k]) * if loud > self.now[k] { quick } else { slow };
                if self.now[k] > -60.0 {
                    self.usual[k] += (self.now[k] - self.usual[k]) * usual;
                }
                // only what goes over what this band usually has in this song
                let over = (self.now[k] - self.usual[k] - 2.0).max(0.0);
                self.move_[k] += ((over * even * 0.7).min(6.0) - self.move_[k]) * moves;
                let gain = db_gain(-self.move_[k]);
                y = [y[0] + part[0] * gain, y[1] + part[1] * gain];
            }
            let want = ((whole + 20.0).max(0.0) * glue * 0.45).min(10.0);
            self.glue[1] += (self.glue[0] - self.glue[1]) * lately;
            let want = want.max(self.glue[1].min(self.glue[0]) * 0.85);
            self.glue[0] += (want - self.glue[0]) * if want > self.glue[0] { attack } else { back };
            let gain = db_gain(-self.glue[0] + glue * 2.0);
            let (mid, mut side) = ((y[0] + y[1]) * 0.5 * gain, (y[0] - y[1]) * 0.5 * gain * wide);
            if centered {
                side = mono.tick(&mut self.side, side);
            }
            (x[0][i], x[1][i]) = (mid + side, mid - side);
        }
        for (i, gain) in self.gain.to(db(g(P::gain)), BLOCK).enumerate() {
            x[0][i] *= gain;
            x[1][i] *= gain;
        }
        let ceiling = db(g(P::ceiling));
        let mut fine = self.quad.up(&x[0], &x[1]);
        let (color, shine) = (g(P::color), g(P::shine) * 0.8);
        let (lows, top) = (pole(1.0 / (std::f64::consts::TAU * 300.0), sr * 4.0), Biquad::highpass(6000.0, 0.6, sr * 4.0));
        for (x, side) in fine.iter_mut().zip(&mut self.sides) {
            for x in x {
                let mut y = *x;
                if color > 0.0 {
                    // the lows get round before the rest, as in a tape
                    side.tape += (y - side.tape) * lows;
                    let pushed = y + side.tape * 0.35;
                    y += (bend(pushed * 0.9, 0.04) / 0.9 - pushed) * color * 0.8;
                }
                if shine > 0.0 {
                    let h = top.tick(&mut side.shine, y);
                    y += (bend(h * 6.0, 0.4) / 6.0 - h) * -shine;
                }
                let a = (y / ceiling).abs();
                if dense > 0.0 && a < 1.0 {
                    y += (((a * std::f64::consts::FRAC_PI_2).sin() - a) * dense * ceiling) * y.signum();
                } else if dense > 0.0 {
                    // the rest is for the limiter, that sees it come
                    y = (1.0 + (a - 1.0) * (1.0 - dense * 0.7)) * ceiling * y.signum();
                }
                *x = y;
            }
        }
        let y = self.quad.down(&fine);
        let (fast, long) = (pole(g(P::release), sr), pole(g(P::release) * 8.0, sr));
        self.lowest = 1.0;
        let out = &mut out[0];
        for i in 0..BLOCK {
            [out.l[i], out.r[i]] = self.limiter.tick([y[0][i], y[1][i]], ceiling, fast, long);
            self.lowest = self.lowest.min(self.limiter.now_gain);
            self.meter.tick([out.l[i], out.r[i]], sr);
        }
    }

    fn reduction(&self) -> f64 {
        -to_db(self.lowest)
    }

    /// Loudness now, in 3 seconds and of all; and what the limiter, the glue and
    /// each of the three bands take away.
    fn tell(&self, said: &mut [f64; SAID]) {
        said[..4].copy_from_slice(&[self.meter.momentary, self.meter.short, self.meter.whole, -to_db(self.lowest)]);
        said[4] = self.glue[0];
        said[5..8].copy_from_slice(&self.move_);
    }
}

/// How loud each octave of a finished mix is compared with its neighbors: it
/// falls some 4.5 dB in each one, less in the lows.
fn usual(freq: f64) -> f64 {
    let octaves = (freq / 100.0).log2();
    if octaves < 0.0 { octaves * 1.5 } else { -4.5 * octaves }
}

/// Decibels of the sound around each band of the equalizer, for each hertz.
fn heard(sound: &[Vec<f64>; 2], sr: f64) -> [f64; 5] {
    const N: usize = 8192;
    let mut power = [0.0; 5];
    let count = sound[0].len() / N;
    // two minutes say the same as an hour
    let step = (count / 700).max(1);
    for part in (0..count).step_by(step) {
        let hann = |i: usize| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos();
        let mut re: Vec<f64> = (0..N).map(|i| sound[0][part * N + i] * hann(i)).collect();
        let mut im: Vec<f64> = (0..N).map(|i| sound[1][part * N + i] * hann(i)).collect();
        crate::dsp::fft(&mut re, &mut im);
        for (band, power) in power.iter_mut().enumerate() {
            let freq = BANDS[band].0;
            let bin = |f: f64| ((f * N as f64 / sr) as usize).clamp(1, N / 2 - 1);
            for i in bin(freq / 1.5)..=bin(freq * 1.5) {
                // left and right are in the two halves of the same transform
                *power += (re[i] * re[i] + im[i] * im[i] + re[N - i] * re[N - i] + im[N - i] * im[N - i]) / freq;
            }
        }
    }
    power.map(|p| 10.0 * p.max(1e-20).log10())
}

/// What the module should have so that this mix ends as others do, at `lufs`.
/// It corrects half of what is far from usual and never much: what is left is
/// how the song is.
pub fn assist(sound: &[Vec<f64>; 2], sr: f64, lufs: f64) -> Result<Vec<(&'static str, f32)>, String> {
    let report: Report = analysis::measure(sound, sr);
    if report.loudness_lufs <= -60.0 {
        return Err("there is no sound to listen to".into());
    }
    let have = heard(sound, sr);
    let far: [f64; 5] = std::array::from_fn(|i| usual(BANDS[i].0) - have[i]);
    let middle = (far[1] + far[2] + far[3]) / 3.0;
    let gains = far.map(|f| { let f = f - middle; (((f.abs() - 1.5).max(0.0) * 0.5).min(4.0) * f.signum() * 10.0).round() / 10.0 });
    let glue: f64 = if report.crest_db > 16.0 { 0.45 } else if report.crest_db > 12.0 { 0.3 } else { 0.1 };
    let need = lufs - report.loudness_lufs;
    let dense = (need / 12.0).clamp(0.0, 0.7);
    let width = if report.correlation > 0.9 { 1.25 } else if report.correlation < 0.3 { 0.85 } else { 1.0 };
    let mut found: Vec<(&'static str, f64)> = vec![("cut", 24.0), ("glue", glue), ("even", 0.3), ("color", 0.2), ("shine", if gains[4] > 2.0 { 0.25 } else { 0.0 }), ("mono", 100.0), ("width", width), ("dense", dense), ("ceiling", -1.0), ("release", 0.08)];
    found.extend(["low", "warm", "mid", "clear", "air"].into_iter().zip(gains));
    // it is tried until it is as loud as it was asked
    let long = sound[0].len();
    let part = (sr * 40.0) as usize;
    let loudest = (0..=long.saturating_sub(part) / (part / 4)).map(|n| n * part / 4).max_by(|a, b| {
        let power = |from: usize| sound[0][from..(from + part).min(long)].iter().step_by(7).map(|x| x * x).sum::<f64>();
        power(*a).total_cmp(&power(*b))
    }).unwrap_or(0);
    let piece = [0, 1].map(|c| sound[c][loudest..(loudest + part).min(long)].to_vec());
    // the whole song is softer than its loudest part
    let goal = lufs + analysis::measure(&piece, sr).loudness_lufs - report.loudness_lufs;
    let mut gain = need.clamp(-6.0, 18.0);
    for _ in 0..4 {
        found.retain(|f| f.0 != "gain");
        found.push(("gain", gain));
        let now = analysis::measure(&through(&piece, sr, &found), sr).loudness_lufs;
        if (now - goal).abs() < 0.2 {
            break;
        }
        gain = (gain + (goal - now) * 1.15).clamp(-6.0, 18.0);
    }
    Ok(found.into_iter().map(|(key, value)| (key, value as f32)).collect())
}

/// The changes that finish what goes into one of these. It listens to the whole
/// song: not for the thread of the panel.
pub fn ops_to_finish(project: &Project, takes: &Takes, id: &str, lufs: f64) -> Result<Vec<Op>, String> {
    if project.module(id).is_none_or(|m| m.kind != SPEC.kind) {
        return Err(format!("`{id}` is not a `{}`", SPEC.kind));
    }
    if !(-30.0..=-4.0).contains(&lufs) {
        return Err("the loudness goes from -30 to -4 LUFS".into());
    }
    // with nothing on, and room over it, it gives what it gets
    let mut bare = project.clone();
    let mut still: Vec<(&str, f32)> = SPEC.params.iter().map(|p| (p.key, 0.0)).collect();
    for (key, value) in &mut still {
        *value = match *key { "cut" => 10.0, "mono" => 20.0, "width" => 1.0, "gain" => -6.0, "release" => 0.08, _ => 0.0 };
    }
    bare.apply(&still.iter().map(|(key, value)| Op::set(id, key, *value)).collect::<Vec<_>>())?;
    let sr = 48000.0;
    let mut sound = analysis::render(&bare, takes, sr, 0.0, project.end().clamp(16.0, 4096.0), 0.0, &[id]).tracks.remove(id).ok_or("it gives nothing")?;
    sound.iter_mut().flatten().for_each(|x| *x *= db_gain(6.0));
    Ok(assist(&sound, sr, lufs)?.into_iter().map(|(key, value)| Op::set(id, key, value)).collect())
}

/// A sound through the module, without a song around it.
fn through(sound: &[Vec<f64>; 2], sr: f64, values: &[(&'static str, f64)]) -> [Vec<f64>; 2] {
    let mut project = Project::default();
    let steps = sound[0].len() as f64 / sr / 60.0 * 120.0 * 4.0;
    let params: serde_json::Map<String, serde_json::Value> = values.iter().map(|(k, v)| (k.to_string(), serde_json::json!(v))).collect();
    let ops = serde_json::json!([
        {"op": "tempo", "bpm": 120}, {"op": "add", "kind": "audio", "id": "take"},
        {"op": "clip", "id": "take", "clip": 1, "start": 0, "len": steps.ceil().max(1.0), "audio": {"take": "t"}},
        {"op": "add", "kind": "finisher", "id": "fx", "params": params}, {"op": "connect", "from": "take.out", "to": "fx.in"}
    ]);
    project.apply(&serde_json::from_value::<Vec<Op>>(ops).expect("well written")).expect("it fits");
    let takes: Takes = [("t".to_string(), std::sync::Arc::new(Take::of(sr, &sound[0], &sound[1])))].into();
    analysis::render(&project, &takes, sr, 0.0, steps as f32, 0.0, &["fx"]).tracks.remove("fx").expect("it was asked for")
}

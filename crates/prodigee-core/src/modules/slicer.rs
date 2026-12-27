use super::voices::*;
use super::waves::wrap;
use crate::catalog::{PITCH, Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use crate::project::Zone;
use crate::take::Take;

const VOICES: usize = 16;
const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    plays: choice("Plays", "Loop", &["with keys", "with the song", "while a key is held"], 1),
    slot: whole("Slot", "Loop", 1.0, 8.0, 1.0, ""),
    length: choice("Length", "Loop", &["auto", "1 beat", "2 beats", "1 bar", "2 bars", "4 bars", "8 bars"], 0),
    stretch: choice("Stretch", "Loop", &["tails", "grains", "tape"], 0),
    order: lin("Shuffle", "Loop", 0.0, 1.0, 0.0, ""),
    skip: lin("Skip", "Loop", 0.0, 1.0, 0.0, ""),
    first: whole("First key", "Loop", 0.0, 127.0, 36.0, PITCH),
    semi: whole("Pitch", "Slices", -24.0, 24.0, 0.0, "st"),
    tune: lin("Tune", "Slices", -50.0, 50.0, 0.0, "ct"),
    gate: lin("Gate", "Slices", 0.05, 1.0, 1.0, ""),
    decay: log("Decay", "Slices", 0.01, 10.0, 10.0, "s"),
    reverse: choice("Reverse", "Slices", SWITCH, 0),
    turn: lin("Reversed", "Slices", 0.0, 1.0, 0.0, ""),
    scatter: lin("Pan", "Slices", 0.0, 1.0, 0.0, ""),
    vel: lin("Velocity", "Slices", 0.0, 1.0, 0.6, ""),
    filter: choice("Type", "Filter", &["off", "lowpass", "bandpass", "highpass"], 0),
    cutoff: log("Freq", "Filter", 20.0, 18000.0, 6000.0, "Hz"),
    reso: lin("Reso", "Filter", 0.0, 1.0, 0.2, ""),
    env: lin("Envelope", "Filter", -6.0, 6.0, 0.0, "oct"),
    fall: log("Env decay", "Filter", 0.01, 5.0, 0.2, "s"),
    drive: lin("Drive", "Output", 0.0, 24.0, 0.0, "dB"),
    range: whole("Bend", "Output", 0.0, 24.0, 2.0, "st"),
    level: lin("Level", "Output", -60.0, 6.0, -3.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "As it is", group: "Loops", params: "" },
    Preset { name: "Smooth stretch", group: "Loops", params: "stretch=grains" },
    Preset { name: "Tight", group: "Loops", params: "gate=0.5 decay=0.12" },
    Preset { name: "New order", group: "Loops", params: "order=0.5 turn=0.15 scatter=0.4" },
    Preset { name: "Through the wall", group: "Loops", params: "filter=lowpass cutoff=400 env=1.5 drive=6" },
    Preset { name: "Slices in the keys", group: "Keys", params: "plays=with_keys" },
];

pub static SPEC: Spec = Spec {
    kind: "slicer",
    title: "Loop Slicer",
    about: "Cuts a loop where its hits are and plays the pieces in time with the song, whatever its tempo was. Up to eight loops, one in each `slot`. `plays` with keys gives a slice to each key from `first` up; `with the song` plays the loop by itself while the song runs. When the song is slower, `stretch` says what fills the holes: the tail of each slice, grains that keep the pitch, or a tape that changes it. `order` changes slices for others, always the same way in the same place of the song.",
    color: [100, 60, 44],
    params: PARAMS,
    inputs: &[cv("cutoff_cv"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: true,
    zones: 8,
    latency: |_| 0,
    plugin: None,
    build: |_| Box::new(Slicer { voices: [Voice::default(); VOICES], held: 0, start: 0.0, level: Ramp::default(), shown: 0, noise: Noise::new(4) }),
};

/// A slice that sounds. Its places are in samples of the take.
#[derive(Clone, Copy)]
struct Voice {
    on: bool,
    key: u8,
    held: bool,
    zone: usize,
    from: f64,
    to: f64,
    at: f64,
    back: bool,
    /// Of the grains: where the time is, how fast it goes and the turn of the window.
    time: f64,
    speed: f64,
    turn: f64,
    grains: [f64; 2],
    age: f64,
    /// Samples that it can sound.
    left: f64,
    fade: f64,
    vel: f64,
    pan: f64,
    filters: [Svf; 2],
}

impl Default for Voice {
    fn default() -> Self {
        Voice { on: false, key: 0, held: false, zone: 0, from: 0.0, to: 0.0, at: 0.0, back: false, time: 0.0, speed: 1.0, turn: 0.0, grains: [0.0; 2], age: 0.0, left: 0.0, fade: 1.0, vel: 1.0, pan: 0.0, filters: Default::default() }
    }
}

struct Slicer {
    voices: [Voice; VOICES],
    /// Keys that are down, and the step at which the first one came.
    held: usize,
    start: f64,
    level: Ramp,
    shown: usize,
    noise: Noise,
}

/// The ends of a slice, in parts of the take. Without slices, all of it is one.
fn slice(zone: &Zone, i: usize) -> Option<(f64, f64)> {
    let inside = |x: &&f32| **x >= zone.start && **x < zone.end;
    let mut all = zone.slices.iter().filter(inside);
    if zone.slices.is_empty() {
        return (i == 0).then_some((zone.start as f64, zone.end as f64));
    }
    let from = *all.nth(i)? as f64;
    Some((from, all.next().map_or(zone.end as f64, |x| *x as f64)))
}

fn count(zone: &Zone) -> usize {
    zone.slices.iter().filter(|x| **x >= zone.start && **x < zone.end).count().max(1)
}

/// Steps that the loop lasts.
fn steps(zone: &Zone, take: &Take, choice: usize, tempo: f64) -> f64 {
    let seconds = (zone.end - zone.start) as f64 * take.left.len() as f64 / take.sr as f64;
    match choice {
        0 => 4.0 * (seconds * tempo / 60.0).max(0.01).log2().round().exp2().clamp(1.0, 64.0),
        n => [4.0, 8.0, 16.0, 32.0, 64.0, 128.0][n - 1],
    }
}

impl Slicer {
    #[allow(clippy::too_many_arguments)]
    fn start(&mut self, zone: usize, z: &Zone, take: &Take, part: (f64, f64), key: u8, vel: f64, samples: f64, back: bool, pan: f64) {
        let v = self.voices.iter_mut().max_by(|a, b| (!a.on).cmp(&!b.on).then(a.age.total_cmp(&b.age))).unwrap();
        let n = take.left.len() as f64;
        let (from, to) = (part.0 * n, part.1 * n);
        let back = back != z.reverse;
        *v = Voice {
            on: true,
            key,
            held: true,
            zone,
            from,
            to,
            at: if back { to - 1.0 } else { from },
            back,
            time: if back { to - 1.0 } else { from },
            speed: (to - from) / samples.max(1.0),
            turn: 0.5,
            grains: [if back { to - 1.0 } else { from }; 2],
            left: samples,
            vel,
            pan,
            ..Voice::default()
        };
    }
}

impl Processor for Slicer {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let slot = g(P::slot) as usize - 1;
        let plays = g(P::plays) as usize;
        let tempo = 15.0 / cx.step_seconds;
        let stretch = g(P::stretch) as usize;
        let mut both = [[0.0; BLOCK]; 2];
        let mut next = 0;
        let mut spans = cx.spans.iter().peekable();
        let up = (g(P::semi) + g(P::tune) / 100.0 + cx.bend * g(P::range) / 2.0 + inputs.cv(1)) / 12.0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let e = cx.notes[next];
                next += 1;
                if e.vel <= 0.0 {
                    self.held = self.held.saturating_sub(1);
                    self.voices.iter_mut().filter(|v| v.key == e.pitch).for_each(|v| v.held = false);
                    continue;
                }
                if self.held == 0 {
                    self.start = cx.from;
                }
                self.held += 1;
                if plays > 0 {
                    continue;
                }
                let Some((z, take)) = cx.zones.get(slot) else { continue };
                let Some(i) = (e.pitch as usize).checked_sub(g(P::first) as usize) else { continue };
                let Some(part) = slice(z, i) else { continue };
                // as long as it would last in the loop
                let whole = steps(z, take, g(P::length) as usize, tempo) * cx.step_seconds * cx.sr;
                let long = (part.1 - part.0) / (z.end - z.start) as f64 * whole;
                let own = (part.1 - part.0) * take.left.len() as f64 * cx.sr / take.sr as f64;
                let long = if stretch == 0 { own } else { long };
                let vel = 1.0 - g(P::vel) * (1.0 - e.vel.powi(2));
                let pan = self.noise.tick() * g(P::scatter);
                self.start(slot, z, take, part, e.pitch, vel, long / up.exp2().max(if stretch == 0 { 0.0 } else { 1.0 }), g(P::reverse) > 0.5, pan);
                self.shown = i + 1;
            }
            // the slices that start in this part of the song
            while let Some(span) = spans.next_if(|s| s.at < from + PART) {
                if !(plays == 1 || plays == 2 && self.held > 0) {
                    continue;
                }
                let Some((z, take)) = cx.zones.get(slot) else { continue };
                let whole = steps(z, take, g(P::length) as usize, tempo);
                let n = count(z);
                for i in 0..n {
                    let Some(part) = slice(z, i) else { break };
                    let size = (z.end - z.start) as f64;
                    let at = (part.0 - z.start as f64) / size * whole;
                    let turn = ((span.from - at) / whole).ceil();
                    if turn * whole + at >= span.to {
                        continue;
                    }
                    // the same dice in the same place of the song
                    let mut dice = Noise::new((turn as i64 as u32).wrapping_mul(7919).wrapping_add(i as u32 * 104_729) | 1);
                    dice.tick();
                    let mut throw = || dice.tick() * 0.5 + 0.5;
                    let (a, b, c, d, e) = (throw(), throw(), throw(), throw(), throw());
                    if a < g(P::skip) {
                        continue;
                    }
                    let other = if b < g(P::order) { (c * n as f64) as usize % n } else { i };
                    let Some(sounds) = slice(z, other) else { break };
                    let samples = (part.1 - part.0) / size * whole * cx.step_seconds * cx.sr;
                    let back = (g(P::reverse) > 0.5) != (d < g(P::turn));
                    self.voices.iter_mut().for_each(|v| v.held = false);
                    self.start(slot, z, take, sounds, 255, 1.0, samples, back, (e * 2.0 - 1.0) * g(P::scatter));
                    self.shown = other + 1;
                }
            }
            if plays == 1 && !cx.playing || plays == 2 && self.held == 0 {
                self.voices.iter_mut().for_each(|v| v.held = false);
            }
            let quick = pole(0.002, cx.sr);
            for v in self.voices.iter_mut().filter(|v| v.on) {
                let Some((z, take)) = cx.zones.get(v.zone) else {
                    v.on = false;
                    continue;
                };
                let ratio = take.sr as f64 / cx.sr;
                let by = (ratio * up.exp2()).min(32.0);
                let octave = by.log2().ceil().max(0.0) as usize;
                let read = |at: f64| if at >= v.from - 1.0 && at < take.left.len() as f64 { take.read_octave(octave, at / take.sr as f64) } else { [0.0; 2] };
                let kind = g(P::filter) as usize;
                let octaves = g(P::env) * (-4.0 * v.age / (g(P::fall) * cx.sr)).exp() + inputs.cv(0) * 4.0;
                let coef = SvfCoef::new((g(P::cutoff) * octaves.exp2()).clamp(20.0, 19000.0), 0.6 * 25f64.powf(g(P::reso)), cx.sr);
                let fall = (-4.0 / (g(P::decay) * cx.sr)).exp();
                let gain = v.vel * db(z.gain as f64);
                let pan = (v.pan + z.pan as f64).clamp(-1.0, 1.0);
                let sides = [gain * (1.0 - pan).min(1.0), gain * (1.0 + pan).min(1.0)];
                let long = v.to - v.from;
                let way = if v.back { -1.0 } else { 1.0 };
                for i in from..from + PART {
                    let y = match stretch {
                        2 => {
                            let y = read(v.at);
                            v.at += v.speed * up.exp2() * way;
                            y
                        }
                        1 => {
                            // two grains, one in the middle of the other. The first
                            // one starts open, so that the hit is not lost
                            let size = 0.045 * cx.sr;
                            let old = v.turn;
                            v.turn += 0.5 / size;
                            if old < 1.0 && v.turn >= 1.0 {
                                (v.turn, v.grains[0]) = (v.turn - 1.0, v.time);
                            } else if old < 0.5 && v.turn >= 0.5 && v.age > 1.0 {
                                v.grains[1] = v.time;
                            }
                            let window = |turn: f64| 0.5 - 0.5 * (turn * std::f64::consts::TAU).cos();
                            // what is out of the slice is of another hit: it comes back
                            let inside = |at: f64| { let at = if at >= v.to { 2.0 * v.to - at } else { at }; if at < v.from { 2.0 * v.from - at } else { at } };
                            let (a, b) = (read(inside(v.grains[0])), read(inside(v.grains[1])));
                            let (ka, kb) = if v.age < size { (window(v.turn), 1.0 - window(v.turn)) } else { (window(v.turn), window(wrap(v.turn + 0.5))) };
                            v.grains.iter_mut().for_each(|g| *g += by * way);
                            v.time += v.speed * way;
                            [a[0] * ka + b[0] * kb, a[1] * ka + b[1] * kb]
                        }
                        _ => {
                            let y = read(v.at);
                            v.at += by * if v.back { -1.0 } else { 1.0 };
                            y
                        }
                    };
                    if stretch == 0 {
                        // at the end it goes back and forth over its tail, that dies
                        let tail = v.from + long * 0.6;
                        if !v.back && v.at >= v.to {
                            v.back = true;
                        } else if v.back && v.at <= if v.age * by > long * 0.9 { tail } else { v.from } {
                            v.back = false;
                        }
                        if v.age * by > long {
                            v.fade *= (-3.0 * by / long.max(2000.0)).exp();
                        }
                    }
                    v.age += 1.0;
                    v.fade *= fall;
                    let ends = !v.held && v.key != 255 || !v.held && v.key == 255 || v.age > v.left * g(P::gate);
                    if ends {
                        v.fade -= v.fade * quick;
                    }
                    if v.fade < 1e-4 {
                        v.on = false;
                        break;
                    }
                    for s in 0..2 {
                        let y = match kind {
                            0 => y[s],
                            1 => v.filters[s].tick(y[s], &coef).0,
                            2 => v.filters[s].tick(y[s], &coef).1,
                            _ => v.filters[s].tick(y[s], &coef).2,
                        };
                        both[s][i] += y * v.fade * sides[s];
                    }
                }
            }
        }
        let drive = db(g(P::drive));
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = [both[0][i], both[1][i]].map(|x| if drive > 1.001 { (x * drive).tanh() / drive.sqrt() } else { x });
            (out[0].l[i], out[0].r[i]) = (x[0] * level, x[1] * level);
        }
    }

    /// The slice that sounds, from 1.
    fn tell(&self, said: &mut [f64; SAID]) {
        said[0] = if self.voices.iter().any(|v| v.on) { self.shown as f64 } else { 0.0 };
    }
}

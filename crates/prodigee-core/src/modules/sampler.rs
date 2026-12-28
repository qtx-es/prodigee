use super::voices::*;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use crate::project::{Looping, Zone};
use crate::take::Take;

const VOICES: usize = 32;
/// Samples that a key can play at once.
const LAYERS: usize = 4;
pub const ZONES: usize = 512;

crate::params! {
    tune: lin("Tune", "Pitch", -50.0, 50.0, 0.0, "ct"),
    semi: whole("Semi", "Pitch", -24.0, 24.0, 0.0, "st"),
    kbd: lin("Keyboard", "Pitch", 0.0, 1.0, 1.0, ""),
    p_env: lin("Mod env", "Pitch", -24.0, 24.0, 0.0, "st"),
    p_lfo: lin("LFO 1", "Pitch", 0.0, 1.0, 0.0, ""),
    start: lin("Start", "Source", 0.0, 1.0, 0.0, ""),
    v_start: lin("Vel to start", "Source", -1.0, 1.0, 0.0, ""),
    grit: lin("Grit", "Source", 0.0, 1.0, 0.0, ""),
    fade: lin("Loop fade", "Source", 0.0, 1.0, 0.1, ""),
    filter: choice("Type", "Filter", &["off", "lowpass 24", "lowpass 12", "lowpass 6", "bandpass", "highpass", "notch"], 0),
    cutoff: log("Freq", "Filter", 20.0, 18000.0, 8000.0, "Hz"),
    reso: lin("Reso", "Filter", 0.0, 1.0, 0.15, ""),
    f_kbd: lin("Keyboard", "Filter", 0.0, 1.0, 0.3, ""),
    f_env: lin("Mod env", "Filter", -8.0, 8.0, 0.0, "oct"),
    f_vel: lin("Velocity", "Filter", -4.0, 4.0, 0.0, "oct"),
    f_lfo: lin("LFO 1", "Filter", -4.0, 4.0, 0.0, "oct"),
    m_attack: log("Attack", "Mod env", 0.001, 10.0, 0.002, "s"),
    m_decay: log("Decay", "Mod env", 0.005, 20.0, 0.5, "s"),
    m_sustain: lin("Sustain", "Mod env", 0.0, 1.0, 0.0, ""),
    m_release: log("Release", "Mod env", 0.005, 20.0, 0.3, "s"),
    attack: log("Attack", "Amp env", 0.0005, 10.0, 0.0005, "s"),
    decay: log("Decay", "Amp env", 0.005, 20.0, 5.0, "s"),
    sustain: lin("Sustain", "Amp env", 0.0, 1.0, 1.0, ""),
    release: log("Release", "Amp env", 0.005, 20.0, 0.1, "s"),
    vel: lin("Velocity", "Amp env", 0.0, 1.0, 0.7, ""),
    lfo1: choice("Wave", "LFO 1", SLOW, 0),
    lfo1_sync: choice("Sync", "LFO 1", SYNCS, 0),
    lfo1_rate: log("Rate", "LFO 1", 0.05, 50.0, 5.0, "Hz"),
    lfo1_level: lin("To level", "LFO 1", 0.0, 1.0, 0.0, ""),
    lfo2_rate: log("Rate", "LFO 2", 0.05, 20.0, 1.0, "Hz"),
    lfo2_pitch: lin("To pitch", "LFO 2", 0.0, 1.0, 0.0, ""),
    lfo2_pan: lin("To pan", "LFO 2", 0.0, 1.0, 0.0, ""),
    w_freq: lin("Freq", "Wheel", -1.0, 1.0, 0.0, ""),
    w_lfo: lin("LFO 1", "Wheel", 0.0, 1.0, 0.0, ""),
    voices: whole("Voices", "Play", 1.0, VOICES as f32, 16.0, ""),
    keys: choice("Keys", "Play", MODES, 0),
    glide: log("Glide", "Play", 0.001, 2.0, 0.001, "s"),
    range: whole("Bend", "Play", 0.0, 24.0, 2.0, "st"),
    spread: lin("Spread", "Play", 0.0, 1.0, 0.0, ""),
    chorus: lin("Chorus", "Play", 0.0, 1.0, 0.0, ""),
    level: lin("Level", "Play", -60.0, 6.0, -3.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "As it is", group: "Sampler", params: "" },
    Preset { name: "Soft pad", group: "Sampler", params: "attack=0.4 release=1.5 filter=lowpass_12 cutoff=2500 fade=0.6 chorus=0.5 spread=0.5" },
    Preset { name: "Plucked", group: "Sampler", params: "decay=0.5 sustain=0 filter=lowpass_24 cutoff=600 f_env=4 m_decay=0.3" },
    Preset { name: "Old machine", group: "Sampler", params: "grit=0.6 filter=lowpass_24 cutoff=7000 reso=0.2" },
    Preset { name: "Mono lead", group: "Sampler", params: "keys=legato glide=0.06 w_lfo=1 p_lfo=0.25" },
    Preset { name: "Brass blow", group: "Sampler", params: "attack=0.03 filter=lowpass_24 cutoff=900 f_env=3 level=-6 m_attack=0.08 m_decay=0.8 m_sustain=0.5" },
];

pub static SPEC: Spec = Spec {
    kind: "sampler",
    title: "Multi Sampler",
    about: "Plays up to 512 samples spread over the keyboard, each one in its zone of keys and velocities with its own root, loop, turn and choke groups (`zones`). Where two zones share keys with velocities that only partly overlap, they melt into each other. The synthesizer after them is for all: filter, two envelopes, two LFOs. `grit` lowers the bits and the rate as the first samplers did. `library` gives it instruments recorded from the real ones.",
    color: [70, 72, 60],
    params: PARAMS,
    inputs: &[cv("cutoff_cv"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: true,
    zones: ZONES,
    latency: |_| 0,
    plugin: None,
    build: |sr| {
        Box::new(Sampler {
            keys: Keys::new(VOICES),
            voices: (0..VOICES).map(|i| Voice { layers: [None; LAYERS], amp: Adsr::default(), env: Adsr::default(), slow: Slow::new(i as u32), filters: Default::default(), loud: [0.0; 2], held: [0.0; 2], count: 0.0, stops: false, open: 1.0, last: [0.0; 2], rest: [0.0; 2] }).collect(),
            slow: Slow::new(5),
            turns: [0; 256],
            tail: Tail::new(sr),
            level: Ramp::default(),
        })
    },
};

/// Something that goes through a take. Its place is in samples of the take.
#[derive(Clone, Copy)]
pub struct Reader {
    pub at: f64,
    back: bool,
}

impl Reader {
    pub fn new(zone: &Zone, take: &Take, shift: f64) -> Self {
        let n = take.left.len() as f64;
        let (start, end) = (zone.start as f64 * n, zone.end as f64 * n);
        let shift = (end - start) * shift.clamp(0.0, 0.99);
        Reader { at: if zone.reverse { end - 1.0 - shift } else { start + shift }, back: zone.reverse }
    }

    /// The next frame, or nothing if it ended. `by` is in samples of the take,
    /// and `fade` how much of the loop melts its end with its start.
    pub fn next(&mut self, zone: &Zone, take: &Take, by: f64, fade: f64, gate: bool) -> Option<[f64; 2]> {
        let n = take.left.len() as f64;
        let (start, end) = (zone.start as f64 * n, zone.end as f64 * n);
        // up to half an octave higher, what does not fit falls where nobody hears it
        let octave = (by.log2() - 0.5).ceil().max(0.0) as usize;
        let read = |at: f64| take.read_fine(octave, at);
        let loops = match zone.looping {
            Looping::Off => false,
            Looping::Held => gate,
            _ => true,
        };
        let (from, to) = (zone.loop_start as f64 * n, zone.loop_end as f64 * n);
        let long = to - from;
        let mut y = read(self.at);
        if loops && long > 4.0 {
            if zone.looping == Looping::PingPong {
                if self.at >= to {
                    (self.at, self.back) = (2.0 * to - self.at, true);
                } else if self.back && self.at <= from {
                    (self.at, self.back) = (2.0 * from - self.at, false);
                }
                self.at = self.at.clamp(from.min(start), to);
                y = read(self.at);
            } else {
                // near the end it also hears what there is before the start of the loop
                let melt = (long * fade * 0.5).min(from - start).max(0.0);
                if !self.back {
                    if self.at >= to {
                        self.at -= long;
                        y = read(self.at);
                    }
                    if melt > 1.0 && self.at > to - melt {
                        let k = (self.at - (to - melt)) / melt;
                        let other = read(self.at - long);
                        let (a, b) = ((k * std::f64::consts::FRAC_PI_2).cos(), (k * std::f64::consts::FRAC_PI_2).sin());
                        y = [y[0] * a + other[0] * b, y[1] * a + other[1] * b];
                    }
                } else if self.at < from {
                    self.at += long;
                }
            }
        }
        self.at += if self.back { -by } else { by };
        if self.at < start - 1.0 || self.at >= end {
            return None;
        }
        // the cut of a sample does not click
        let left = if self.back { self.at - start } else { end - self.at } / by / 48.0;
        let k = if loops { 1.0 } else { left.clamp(0.0, 1.0) };
        Some([y[0] * k, y[1] * k])
    }
}

#[derive(Clone, Copy)]
struct Layer {
    zone: usize,
    read: Reader,
    gain: f64,
}

struct Voice {
    layers: [Option<Layer>; LAYERS],
    amp: Adsr,
    env: Adsr,
    slow: Slow,
    filters: [[Svf; 2]; 2],
    loud: [f64; 2],
    /// Of the grit: what it holds, and for how long.
    held: [f64; 2],
    count: f64,
    /// Another one of its group started: it closes in some milliseconds.
    stops: bool,
    open: f64,
    /// The last that it gave, and what is left of it when the voice is taken
    /// for another note, which does not click then.
    last: [f64; 2],
    rest: [f64; 2],
}

struct Sampler {
    keys: Keys,
    voices: Vec<Voice>,
    slow: Slow,
    /// Which one plays next in each group that takes turns.
    turns: [u32; 256],
    tail: Tail,
    level: Ramp,
}

/// How much a zone sounds with a velocity: where it overlaps with others it
/// comes in little by little.
fn weight(zones: &[(Zone, std::sync::Arc<Take>)], i: usize, pitch: u8, vel: f64) -> f64 {
    let z = &zones[i].0;
    if !(z.low..=z.high).contains(&pitch) || vel < z.soft as f64 - 1e-6 || vel > z.hard as f64 + 1e-6 {
        return 0.0;
    }
    let mut k: f64 = 1.0;
    for (n, (o, _)) in zones.iter().enumerate() {
        if n == i || !(o.low..=o.high).contains(&pitch) || o.turn != z.turn {
            continue;
        }
        if o.soft < z.soft && o.hard > z.soft && o.hard < z.hard {
            k *= ((vel - z.soft as f64) / (o.hard - z.soft) as f64).clamp(0.0, 1.0).sqrt();
        }
        if o.soft > z.soft && o.soft < z.hard && o.hard > z.hard {
            k *= ((z.hard as f64 - vel) / (z.hard - o.soft) as f64).clamp(0.0, 1.0).sqrt();
        }
    }
    k
}

impl Processor for Sampler {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (most, mode) = mode(g(P::keys), g(P::voices) as usize);
        let amp = adsr(&p[P::attack as usize..], cx.sr);
        let shape = adsr(&p[P::m_attack as usize..], cx.sr);
        let slow = self.slow.follow(1, 0.0, g(P::lfo2_rate), cx);
        let kind = g(P::filter) as usize;
        let grit = g(P::grit);
        let (close, calm) = (pole(0.006, cx.sr), 1.0 - pole(0.0015, cx.sr));
        let mut both = [[0.0; BLOCK]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let e = &cx.notes[next];
                let voices = &mut self.voices;
                if let Some(n) = self.keys.hear(e, most, mode, |i| voices[i].amp.level) {
                    let vel = e.vel;
                    let mut layers = [None; LAYERS];
                    let mut free = layers.iter_mut();
                    let mut chokes = [0u8; LAYERS];
                    for i in 0..cx.zones.len() {
                        let (zone, take) = &cx.zones[i];
                        let gain = weight(cx.zones, i, e.pitch, vel);
                        if gain <= 0.0 || take.left.is_empty() {
                            continue;
                        }
                        if zone.turn > 0 {
                            // of those that could sound, the one whose turn it is
                            let same = |j: &usize| cx.zones[*j].0.turn == zone.turn && weight(cx.zones, *j, e.pitch, vel) > 0.0;
                            let place = (0..i).filter(same).count() as u32;
                            let all = (0..cx.zones.len()).filter(same).count() as u32;
                            if self.turns[zone.turn as usize] % all.max(1) != place {
                                continue;
                            }
                        }
                        let Some(slot) = free.next() else { break };
                        let shift = g(P::start) + if g(P::v_start) < 0.0 { -g(P::v_start) * (1.0 - vel) } else { g(P::v_start) * vel };
                        *slot = Some(Layer { zone: i, read: Reader::new(zone, take, shift), gain: gain * db(zone.gain as f64) });
                        chokes[LAYERS - 1 - free.len()] = zone.choke;
                    }
                    for layer in layers.iter().flatten() {
                        let turn = cx.zones[layer.zone].0.turn as usize;
                        self.turns[turn] = self.turns[turn].wrapping_add(1);
                    }
                    for (i, (key, v)) in self.keys.keys.iter_mut().zip(&mut *voices).enumerate() {
                        let same = |l: &Layer| cx.zones.get(l.zone).is_some_and(|z| z.0.choke > 0 && chokes.contains(&z.0.choke));
                        if i != n && v.layers.iter().flatten().any(same) {
                            key.gate = false;
                            v.stops = true;
                        }
                    }
                    let v = &mut voices[n];
                    v.rest = [0, 1].map(|s| v.rest[s] + v.last[s]);
                    (v.stops, v.open) = (false, 1.0);
                    if v.amp.level < 1e-4 {
                        (v.filters, v.loud) = (Default::default(), [0.0; 2]);
                    }
                    v.layers = layers;
                    v.slow.phase = 0.0;
                    v.amp.trigger();
                    v.env.trigger();
                }
                next += 1;
            }
            self.keys.slide(g(P::glide), cx.sr);
            for (n, (key, v)) in self.keys.keys.iter().zip(&mut self.voices).enumerate() {
                if v.rest != [0.0; 2] {
                    for i in from..from + PART {
                        for s in 0..2 {
                            both[s][i] += v.rest[s];
                            v.rest[s] *= calm;
                        }
                    }
                    if v.rest[0].abs() + v.rest[1].abs() < 1e-7 {
                        v.rest = [0.0; 2];
                    }
                }
                if v.layers.iter().all(Option::is_none) {
                    v.last = [0.0; 2];
                    v.amp.level = 0.0;
                    continue;
                }
                if !key.gate && (v.amp.level < 1e-5 || v.open < 1e-4) {
                    (v.layers, v.last) = ([None; LAYERS], [0.0; 2]);
                    v.amp.level = 0.0;
                    continue;
                }
                let deep = 1.0 - g(P::w_lfo) * (1.0 - cx.wheel);
                let speed = rate(g(P::lfo1_sync), g(P::lfo1_rate), cx) * PART as f64 / cx.sr;
                let lfo = v.slow.tick(g(P::lfo1) as usize, speed.min(0.5)) * deep;
                let up = g(P::semi) + g(P::tune) / 100.0 + v.env.level * g(P::p_env) + lfo * g(P::p_lfo).powi(3) * 12.0 + slow * g(P::lfo2_pitch).powi(3) * 12.0 + cx.bend * g(P::range) / 2.0 + inputs.cv(1);
                let mut x = [[0.0; PART]; 2];
                for slot in &mut v.layers {
                    let Some(layer) = slot else { continue };
                    let Some((zone, take)) = cx.zones.get(layer.zone) else {
                        *slot = None;
                        continue;
                    };
                    let pitch = (key.pitch - zone.root as f64) * g(P::kbd) + up;
                    let by = ((pitch / 12.0).exp2() * take.sr as f64 / cx.sr).min(64.0);
                    let sides = [layer.gain * (1.0 - zone.pan as f64).min(1.0), layer.gain * (1.0 + zone.pan as f64).min(1.0)];
                    let mut ended = false;
                    for i in 0..PART {
                        let Some(y) = layer.read.next(zone, take, by, g(P::fade), key.gate) else {
                            ended = true;
                            break;
                        };
                        x[0][i] += y[0] * sides[0];
                        x[1][i] += y[1] * sides[1];
                    }
                    if ended {
                        *slot = None;
                    }
                }
                let octaves = v.env.level * g(P::f_env) + key.vel * g(P::f_vel) + lfo * g(P::f_lfo) + (key.pitch - 60.0) / 12.0 * g(P::f_kbd) + cx.wheel * g(P::w_freq) * 6.0 + inputs.cv(0) * 4.0;
                let freq = (g(P::cutoff) * octaves.exp2()).clamp(20.0, 19500.0);
                let q = 0.6 * 25f64.powf(g(P::reso));
                let coefs = [SvfCoef::new(freq, q, cx.sr), SvfCoef::new(freq, 0.6, cx.sr)];
                let loud = (1.0 - g(P::vel) * (1.0 - key.vel * key.vel)) * (1.0 - g(P::lfo1_level) * (0.5 + 0.5 * lfo));
                let pan = (slow * g(P::lfo2_pan) + g(P::spread) * if n % 2 == 0 { 0.8 } else { -0.8 }).clamp(-1.0, 1.0);
                let sides = [loud * (1.0 - pan).min(1.0), loud * (1.0 + pan).min(1.0)];
                let steps = [0, 1].map(|s| (sides[s] - v.loud[s]) / PART as f64);
                let hold = grit * grit * 6.0 + 1.0;
                let bits = 2f64.powf(15.0 - 9.0 * grit);
                for i in 0..PART {
                    if v.stops {
                        v.open -= v.open * close;
                    }
                    let env = v.amp.tick(key.gate, &amp) * v.open;
                    v.env.tick(key.gate, &shape);
                    let mut y = [x[0][i], x[1][i]];
                    if grit > 0.0 {
                        v.count += 1.0;
                        if v.count >= hold {
                            v.count -= hold;
                            v.held = y.map(|y| (y * bits).round() / bits);
                        }
                        y = v.held;
                    }
                    for s in 0..2 {
                        let f = &mut v.filters[s];
                        let y = match kind {
                            0 => y[s],
                            1 => {
                                let y = f[0].tick(y[s], &coefs[0]).0;
                                f[1].tick(y, &coefs[1]).0
                            }
                            2 => f[0].tick(y[s], &coefs[0]).0,
                            3 => {
                                let (low, mid, _) = f[0].tick(y[s], &coefs[1]);
                                low + mid
                            }
                            4 => f[0].tick(y[s], &coefs[0]).1,
                            5 => f[0].tick(y[s], &coefs[0]).2,
                            _ => {
                                let (low, _, high) = f[0].tick(y[s], &coefs[0]);
                                low + high
                            }
                        };
                        v.loud[s] += steps[s];
                        v.last[s] = y * env * v.loud[s];
                        both[s][from + i] += v.last[s];
                    }
                }
            }
        }
        if g(P::chorus) > 0.0 {
            self.tail.chorus(&mut both, 0.7, g(P::chorus), cx.sr);
        }
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }
}

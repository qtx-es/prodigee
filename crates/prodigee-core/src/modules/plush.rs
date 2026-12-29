use super::circuits::*;
use super::donna::finish;
use super::voices::*;
use crate::catalog::{PITCH, Param, Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, NoteEvent, Processor, SAID, Signal};

pub const LAYERS: usize = 8;
/// Parameters of each layer, and where some of them are.
pub const EACH: usize = 33;
pub const ON: usize = 0;
pub const LEVEL: usize = 30;
const VOICES: usize = 4;
const SWITCH: &[&str] = &["off", "on"];
const ARPS: &[&str] = &["off", "up", "down", "up and down", "random", "as played", "all"];

macro_rules! layer {
    ($n:literal, $on:literal, $wave:literal, $oct:literal, $pan:literal) => {
        [
            choice("On", concat!("Layer ", $n), SWITCH, $on).key(concat!("l", $n, "_on")),
            choice("Wave", concat!("Layer ", $n), SHAPES, $wave).key(concat!("l", $n, "_wave")),
            whole("Octave", concat!("Layer ", $n), -3.0, 3.0, $oct, "").key(concat!("l", $n, "_oct")),
            lin("Tune", concat!("Layer ", $n), -12.0, 12.0, 0.0, "st").key(concat!("l", $n, "_tune")),
            lin("Width", concat!("Layer ", $n), 0.03, 0.97, 0.5, "").key(concat!("l", $n, "_width")),
            lin("Swarm", concat!("Layer ", $n), 0.0, 1.0, 0.35, "").key(concat!("l", $n, "_swarm")),
            lin("Sub", concat!("Layer ", $n), 0.0, 1.0, 0.0, "").key(concat!("l", $n, "_sub")),
            lin("Noise", concat!("Layer ", $n), 0.0, 1.0, 0.0, "").key(concat!("l", $n, "_noise")),
            choice("Type", concat!("Filter ", $n), SIEVES, 3).key(concat!("l", $n, "_filter")),
            log("Cutoff", concat!("Filter ", $n), 20.0, 18000.0, 1500.0, "Hz").key(concat!("l", $n, "_cutoff")),
            lin("Reso", concat!("Filter ", $n), 0.0, 1.0, 0.2, "").key(concat!("l", $n, "_reso")),
            lin("Envelope", concat!("Filter ", $n), -8.0, 8.0, 2.0, "oct").key(concat!("l", $n, "_env")),
            lin("LFO", concat!("Filter ", $n), -4.0, 4.0, 0.0, "oct").key(concat!("l", $n, "_lfo")),
            log("Attack", concat!("Envelope ", $n), 0.001, 10.0, 0.002, "s").key(concat!("l", $n, "_attack")),
            log("Decay", concat!("Envelope ", $n), 0.005, 20.0, 0.5, "s").key(concat!("l", $n, "_decay")),
            lin("Sustain", concat!("Envelope ", $n), 0.0, 1.0, 0.5, "").key(concat!("l", $n, "_sustain")),
            log("Release", concat!("Envelope ", $n), 0.005, 20.0, 0.25, "s").key(concat!("l", $n, "_release")),
            choice("Loudness", concat!("Envelope ", $n), &["envelope", "key"], 0).key(concat!("l", $n, "_amp")),
            choice("Keys", concat!("Keys ", $n), MODES, 0).key(concat!("l", $n, "_mode")),
            log("Glide", concat!("Keys ", $n), 0.001, 3.0, 0.001, "s").key(concat!("l", $n, "_glide")),
            lin("Velocity", concat!("Keys ", $n), 0.0, 1.0, 0.5, "").key(concat!("l", $n, "_vel")),
            whole("Lowest", concat!("Keys ", $n), 0.0, 127.0, 0.0, PITCH).key(concat!("l", $n, "_low")),
            whole("Highest", concat!("Keys ", $n), 0.0, 127.0, 127.0, PITCH).key(concat!("l", $n, "_high")),
            choice("Order", concat!("Arpeggio ", $n), ARPS, 0).key(concat!("l", $n, "_arp")),
            choice("Step", concat!("Arpeggio ", $n), SYNCS, 3).key(concat!("l", $n, "_step")),
            whole("Octaves", concat!("Arpeggio ", $n), 1.0, 4.0, 1.0, "").key(concat!("l", $n, "_octaves")),
            lin("Gate", concat!("Arpeggio ", $n), 0.05, 1.0, 0.6, "").key(concat!("l", $n, "_gate")),
            whole("Of every", concat!("Arpeggio ", $n), 1.0, 8.0, 1.0, "").key(concat!("l", $n, "_of")),
            whole("Late", concat!("Arpeggio ", $n), 0.0, 7.0, 0.0, "").key(concat!("l", $n, "_late")),
            lin("Pan", concat!("Place ", $n), -1.0, 1.0, $pan, "").key(concat!("l", $n, "_pan")),
            lin("Level", concat!("Place ", $n), -60.0, 6.0, 0.0, "dB").key(concat!("l", $n, "_level")),
            lin("To echo", concat!("Place ", $n), 0.0, 1.0, 0.3, "").key(concat!("l", $n, "_echo")),
            lin("To hall", concat!("Place ", $n), 0.0, 1.0, 0.3, "").key(concat!("l", $n, "_hall")),
        ]
    };
}

const LAST: [Param; 11] = [
    choice("Wave", "LFO", SLOW, 0).key("lfo"),
    choice("Sync", "LFO", SYNCS, 0).key("sync"),
    log("Rate", "LFO", 0.02, 50.0, 0.4, "Hz").key("rate"),
    lin("To width", "LFO", 0.0, 1.0, 0.0, "").key("to_width"),
    lin("Vibrato", "LFO", 0.0, 1.0, 0.0, "").key("vibrato"),
    whole("Bend", "Output", 0.0, 24.0, 2.0, "st").key("bend"),
    lin("Chorus", "Output", 0.0, 1.0, 0.2, "").key("chorus"),
    choice("Echo time", "Output", SYNCS, 8).key("e_time"),
    lin("Repeats", "Output", 0.0, 0.9, 0.4, "").key("e_back"),
    lin("Hall", "Output", 0.0, 1.0, 0.6, "").key("hall"),
    lin("Level", "Output", -60.0, 6.0, -6.0, "dB").key("level"),
];

static PARAMS: &[Param] = &{
    let layers: [[Param; EACH]; LAYERS] = [
        layer!("1", 1, 1, 0.0, 0.0),
        layer!("2", 1, 2, -1.0, 0.0),
        layer!("3", 0, 1, 1.0, -0.4),
        layer!("4", 0, 5, 0.0, 0.4),
        layer!("5", 0, 2, 0.0, -0.7),
        layer!("6", 0, 2, 1.0, 0.7),
        layer!("7", 0, 0, -2.0, 0.0),
        layer!("8", 0, 4, 2.0, 0.0),
    ];
    let mut all = [LAST[0]; LAYERS * EACH + LAST.len()];
    let mut i = 0;
    while i < all.len() {
        all[i] = if i < LAYERS * EACH { layers[i / EACH][i % EACH] } else { LAST[i - LAYERS * EACH] };
        i += 1;
    }
    all
};

pub static SPEC: Spec = Spec {
    kind: "plush",
    title: "Eight Cushions",
    about: "Eight small synths in one, that all play the same keys, or each its own part of them (`l1_low`, `l1_high`). Each layer has an oscillator with a sub and a swarm, a filter, an envelope, its place in the stereo and in the echo and the hall, and its own arpeggio: `of every` and `late` say which of the steps it plays, so that several layers answer each other. For patterns that seem played by a group, with one chord.",
    color: [110, 58, 98],
    params: PARAMS,
    inputs: &[cv("cutoff_cv"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Twice::LATE,
    plugin: None,
    build: |sr| Box::new(Plush { layers: (0..LAYERS).map(|i| Layer::new(i as u32, sr)).collect(), lfo: Slow::new(19), twice: Default::default(), tails: [Tail::new(sr), Tail::new(sr)], hall: Hall::new(sr), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Two on the sofa", group: "Keys", params: "l1_cutoff=900 l1_env=3 l1_decay=0.8 l2_cutoff=400 l2_level=-4" },
    Preset { name: "They answer each other", group: "Arpeggios", params: "l1_arp=up l1_step=1/16 l1_of=2 l1_pan=-0.6 l1_decay=0.2 l1_sustain=0 l2_arp=up l2_step=1/16 l2_of=2 l2_late=1 l2_oct=0 l2_pan=0.6 l2_decay=0.2 l2_sustain=0 l3_on=on l3_wave=swarm l3_cutoff=1200 l3_oct=0 l3_attack=0.6 l3_release=1.5 l3_level=-9 l7_on=on l7_arp=down l7_step=1/4 l7_decay=0.3 l7_level=-3" },
    Preset { name: "Clockwork of felt", group: "Arpeggios", params: "l1_arp=up_and_down l1_step=1/16 l1_octaves=2 l1_filter=ladder_24 l1_cutoff=500 l1_reso=0.45 l1_env=3.5 l1_decay=0.18 l1_sustain=0 l2_arp=down l2_step=1/8. l2_oct=1 l2_decay=0.3 l2_sustain=0 l2_pan=0.5 l3_on=on l3_arp=random l3_step=1/16 l3_of=3 l3_oct=2 l3_wave=sine l3_decay=0.4 l3_sustain=0 l3_echo=0.8 l3_level=-6" },
    Preset { name: "Bass and hands", group: "Splits", params: "l1_low=52 l1_wave=swarm l1_cutoff=2200 l1_attack=0.02 l1_release=0.5 l2_high=51 l2_mode=mono l2_wave=saw l2_sub=0.6 l2_filter=ladder_24 l2_cutoff=260 l2_env=3 l2_decay=0.3 l2_sustain=0.2 l2_hall=0 l2_echo=0" },
    Preset { name: "All the cushions", group: "Pads", params: "l1_attack=0.7 l1_release=2 l1_cutoff=1100 l1_pan=-0.5 l2_attack=0.9 l2_release=2 l2_oct=0 l2_tune=0.09 l2_pan=0.5 l3_on=on l3_attack=1.4 l3_release=2.5 l3_level=-8 l4_on=on l4_attack=1 l4_release=2.5 l4_level=-6 l8_on=on l8_attack=2 l8_release=3 l8_level=-18 l8_hall=1 hall=0.9 to_width=0.4 chorus=0.5" },
    Preset { name: "Orchestra of one", group: "Pads", params: "l1_attack=0.15 l1_sustain=0.8 l1_release=0.6 l1_high=55 l1_cutoff=700 l2_low=50 l2_oct=0 l2_wave=saw_and_pulse l2_attack=0.25 l2_sustain=0.8 l2_release=0.8 l2_pan=0.3 l4_on=on l4_low=62 l4_oct=0 l4_attack=0.3 l4_sustain=0.9 l4_release=1 l4_pan=-0.4 l4_level=-5 hall=0.8 vibrato=0.05 rate=5" },
    Preset { name: "One line, thick", group: "Leads", params: "l1_mode=legato l1_glide=0.05 l1_filter=ladder_24 l1_cutoff=1800 l1_sustain=0.8 l2_mode=legato l2_glide=0.07 l2_oct=0 l2_tune=0.08 l2_filter=bite_low l2_cutoff=1200 l2_sustain=0.8 l3_on=on l3_mode=legato l3_glide=0.03 l3_oct=0 l3_tune=7 l3_level=-8 l3_sustain=0.7 vibrato=0.08 rate=5.5 level=-3" },
];

struct Voice {
    osc: Osc,
    sub: Osc,
    swarm: Swarm,
    sieve: Sieve,
    env: Env,
    door: Env,
    loud: f64,
}

struct Layer {
    keys: Keys,
    voices: Vec<Voice>,
    noise: Noise,
    /// The keys that are down, in the order in which they came.
    held: Vec<(u8, f64)>,
    /// Samples until the next step, which one it is, and the one that sounds.
    wait: f64,
    step: usize,
    sounding: Vec<u8>,
    ends: f64,
    /// For its light.
    loud: f64,
}

impl Layer {
    fn new(i: u32, sr: f64) -> Self {
        let mut noise = Noise::new(i * 61 + 11);
        let voices = (0..VOICES).map(|_| Voice { osc: Osc::at(noise.tick() * 0.5 + 0.5), sub: Osc::default(), swarm: Swarm::start(&mut noise, false), sieve: Sieve::new(sr * 2.0), env: Env::default(), door: Env::default(), loud: 0.0 }).collect();
        Layer { keys: Keys::new(VOICES), voices, noise, held: Vec::with_capacity(32), wait: 0.0, step: 0, sounding: Vec::with_capacity(32), ends: 0.0, loud: 0.0 }
    }

    fn hear(&mut self, e: &NoteEvent, q: &[f64]) {
        let (n, mode) = mode(q[18], VOICES);
        let voices = &mut self.voices;
        if let Some(i) = self.keys.hear(e, n, mode, |i| voices[i].door.level * voices[i].env.level.max(1e-3)) {
            let v = &mut voices[i];
            if v.door.level < 1e-4 {
                v.sieve.clear();
                v.loud = 0.0;
            }
            v.env.trigger();
            v.door.trigger();
        }
    }

    fn quiet(&mut self, q: &[f64]) {
        while let Some(pitch) = self.sounding.pop() {
            self.hear(&NoteEvent { pitch, ..Default::default() }, q);
        }
    }

    /// The steps of its arpeggio that fall in this part.
    fn arpeggio(&mut self, q: &[f64], step: f64) {
        self.ends -= PART as f64;
        if self.ends <= 0.0 {
            self.quiet(q);
        }
        if self.held.is_empty() {
            self.quiet(q);
            (self.wait, self.step) = (0.0, 0);
            return;
        }
        if self.wait > 0.0 {
            self.wait -= PART as f64;
            return;
        }
        self.wait += step - PART as f64;
        let now = self.step;
        self.step += 1;
        let of = q[27] as usize;
        if now % of != q[28] as usize % of {
            return;
        }
        self.quiet(q);
        let turn = now / of;
        let octaves = q[25] as usize;
        let mut order = [(0u8, 0.0); 32];
        let n = self.held.len().min(32);
        order[..n].copy_from_slice(&self.held[..n]);
        if q[23] != 5.0 {
            order[..n].sort_unstable_by_key(|h| h.0);
        }
        let all = n * octaves;
        self.ends = step * q[26];
        let i = match q[23] as usize {
            2 => all - 1 - turn % all,
            3 => {
                let round = (2 * all).saturating_sub(2).max(1);
                let i = turn % round;
                if i < all { i } else { round - i }
            }
            4 => ((self.noise.tick() * 0.5 + 0.5) * all as f64) as usize % all,
            _ => turn % all,
        };
        let range = if q[23] == 6.0 { 0..n } else { i..i + 1 };
        for i in range {
            let (note, vel) = order[i % n];
            let pitch = (note as usize + 12 * (i / n)).min(127) as u8;
            self.sounding.push(pitch);
            self.hear(&NoteEvent { pitch, vel, ..Default::default() }, q);
        }
    }
}

struct Plush {
    layers: Vec<Layer>,
    lfo: Slow,
    twice: [Twice; 3],
    tails: [Tail; 2],
    hall: Hall,
    level: Ramp,
}

impl Processor for Plush {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let last = &p[LAYERS * EACH..];
        let fast = cx.sr * 2.0;
        let lfo = self.lfo.follow(last[0] as usize, last[1], last[2], cx);
        let bend = inputs.cv(1) + cx.bend * last[5] / 2.0 + lfo * (last[4] + cx.wheel * 0.15).powi(2) * 6.0;
        let around = Swarm::spots(7);
        // as it is, to the echo and to the hall
        let mut mixes: [Double; 3] = [[[0.0; BLOCK * 2]; 2]; 3];
        for (n, layer) in self.layers.iter_mut().enumerate() {
            let q = &p[EACH * n..EACH * (n + 1)];
            if q[ON] < 0.5 {
                layer.loud = 0.0;
                if !layer.held.is_empty() || layer.voices.iter().any(|v| v.door.level > 0.0) {
                    layer.held.clear();
                    layer.quiet(q);
                    layer.keys = Keys::new(VOICES);
                    layer.voices.iter_mut().for_each(|v| (v.env, v.door) = Default::default());
                }
                continue;
            }
            let plays = q[23] > 0.5;
            let step = (if steps(q[24]) > 0.0 { steps(q[24]) } else { 1.0 }) * cx.step_seconds * cx.sr;
            let env = EnvCoef::new(0, &q[13..], 1.0, fast);
            let door = EnvCoef::new(1, &[0.002, 0.1, 1.0, if q[17] > 0.5 { 0.012 } else { q[16] }], 1.0, fast);
            let wave = q[1] as usize;
            let width = (q[4] + 0.45 * lfo * last[3]).clamp(0.03, 0.97);
            let ln = q[5].powi(2) * 0.9 / 12.0;
            let side = pan(q[29]).map(|x| x * db(q[LEVEL]) * if q[LEVEL] < -59.0 { 0.0 } else { 0.3 });
            let mut next = 0;
            for from in (0..BLOCK).step_by(PART) {
                while next < cx.notes.len() && cx.notes[next].at < from + PART {
                    let e = cx.notes[next];
                    next += 1;
                    if e.vel > 0.0 && !(q[21] as u8..=q[22] as u8).contains(&e.pitch) {
                        continue;
                    }
                    layer.held.retain(|h| h.0 != e.pitch);
                    if e.vel > 0.0 && layer.held.len() < 32 {
                        layer.held.push((e.pitch, e.vel));
                    }
                    if !plays {
                        layer.hear(&e, q);
                    }
                }
                if plays {
                    layer.arpeggio(q, step);
                } else if !layer.sounding.is_empty() {
                    layer.quiet(q);
                }
                layer.keys.slide(q[19], cx.sr);
                for (key, v) in layer.keys.keys.iter().zip(&mut layer.voices) {
                    if !key.gate && v.door.level * v.env.level.max(q[17]) < 1e-5 {
                        continue;
                    }
                    let pitch = key.pitch + bend + q[2] * 12.0 + q[3];
                    let dt = (hertz(pitch) / fast).min(0.2);
                    let steps = around.map(|x| (dt * (x * ln).exp2()).min(0.2));
                    let octaves = v.env.level * q[11] + lfo * q[12] + (key.pitch - 60.0) / 24.0 + inputs.cv(0) * 4.0;
                    let coef = SieveCoef::new(q[8] as usize, q[9] * octaves.exp2(), q[10], 1.0, fast);
                    let loud = 1.0 - q[20] + q[20] * key.vel;
                    let rise = (loud - v.loud) / (PART * 2) as f64;
                    for i in from * 2..(from + PART) * 2 {
                        let mut x = if wave == 5 { v.swarm.tick(7, 5, &steps, &[[1.0; 2]; 9], width)[0] * 0.42 } else { v.osc.tick(wave, dt, width, None).0 };
                        if q[6] > 0.0 {
                            x += v.sub.tick(2, dt * 0.5, 0.5, None).0 * q[6];
                        }
                        if q[7] > 0.0 {
                            x += layer.noise.tick() * q[7] * q[7];
                        }
                        v.loud += rise;
                        let env = v.env.tick(key.gate, &env);
                        let door = v.door.tick(key.gate, &door);
                        let y = v.sieve.tick(x, &coef) * v.loud * if q[17] > 0.5 { door } else { env };
                        layer.loud = (layer.loud * 0.9999).max(y.abs());
                        for (mix, send) in mixes.iter_mut().zip([1.0, q[31], q[32]]) {
                            mix[0][i] += y * side[0] * send;
                            mix[1][i] += y * side[1] * send;
                        }
                    }
                }
            }
        }
        let [mut dry, mut echo, mut wet]: [[[f64; BLOCK]; 2]; 3] = std::array::from_fn(|k| self.twice[k].down(&mixes[k]));
        let time = if steps(last[7]) > 0.0 { steps(last[7]) * cx.step_seconds } else { 0.33 };
        let sent = echo;
        self.tails[1].echo(&mut echo, time * cx.sr, last[8], 0.8, cx.sr);
        for s in 0..2 {
            for i in 0..BLOCK {
                let only = echo[s][i] - sent[s][i];
                dry[s][i] += only;
                wet[s][i] += only * 0.3;
            }
        }
        finish(&mut dry, &mut self.tails[0], &mut self.hall, cx, [last[6], 0.5, 0.0, 0.0, 0.0, 0.0]);
        for (i, level) in self.level.to(db(last[10]), BLOCK).enumerate() {
            let hall = self.hall.tick([wet[0][i], wet[1][i]], 0.7);
            (out[0].l[i], out[0].r[i]) = ((dry[0][i] + hall[0] * last[9] * 0.8) * level, (dry[1][i] + hall[1] * last[9] * 0.8) * level);
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said.iter_mut().zip(&self.layers).for_each(|(s, l)| *s = l.loud);
    }
}

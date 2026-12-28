use super::sampler::Reader;
use crate::catalog::{Param, Place, Preset, Spec, Track, audio, choice, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::f64::consts::TAU;

pub const PADS: usize = 16;
pub const EACH: usize = 9;
/// The key of the first one.
pub const FIRST: u8 = 36;
const SOUNDS: &[&str] = &["sample", "kick", "deep kick", "snare", "tight snare", "clap", "rim", "tom", "closed hat", "open hat", "cymbal", "cowbell", "clave", "shaker", "conga", "fm", "zap", "noise"];

macro_rules! pad {
    ($n:literal, $sound:literal, $pitch:literal, $decay:literal, $pan:literal, $choke:literal) => {
        [
            choice("Sound", concat!("Pad ", $n), SOUNDS, $sound).key(concat!("p", $n, "_sound")),
            whole("Pitch", concat!("Pad ", $n), -24.0, 24.0, $pitch, "st").key(concat!("p", $n, "_pitch")),
            log("Decay", concat!("Pad ", $n), 0.1, 8.0, $decay, "x").key(concat!("p", $n, "_decay")),
            lin("Tone", concat!("Pad ", $n), 0.0, 1.0, 0.5, "").key(concat!("p", $n, "_tone")),
            lin("Snap", concat!("Pad ", $n), 0.0, 1.0, 0.5, "").key(concat!("p", $n, "_snap")),
            lin("Level", concat!("Pad ", $n), -60.0, 6.0, 0.0, "dB").key(concat!("p", $n, "_level")),
            lin("Pan", concat!("Pad ", $n), -1.0, 1.0, $pan, "").key(concat!("p", $n, "_pan")),
            whole("Choke", concat!("Pad ", $n), 0.0, 4.0, $choke, "").key(concat!("p", $n, "_choke")),
            lin("Room", concat!("Pad ", $n), 0.0, 1.0, 0.1, "").key(concat!("p", $n, "_room")),
        ]
    };
}

const LAST: [Param; 5] = [
    lin("Velocity", "Output", 0.0, 1.0, 0.8, "").key("vel"),
    lin("Drive", "Output", 0.0, 24.0, 0.0, "dB").key("drive"),
    lin("Glue", "Output", 0.0, 1.0, 0.2, "").key("glue"),
    lin("Room size", "Output", 0.0, 1.0, 0.3, "").key("room"),
    lin("Level", "Output", -60.0, 6.0, -6.0, "dB").key("level"),
];

static PARAMS: &[Param] = &{
    let pads: [[Param; EACH]; PADS] = [
        pad!("1", 1, 0.0, 1.0, 0.0, 0.0),
        pad!("2", 6, 0.0, 1.0, 0.2, 0.0),
        pad!("3", 3, 0.0, 1.0, 0.0, 0.0),
        pad!("4", 5, 0.0, 1.0, -0.1, 0.0),
        pad!("5", 4, 0.0, 1.0, 0.0, 0.0),
        pad!("6", 7, -7.0, 1.2, 0.35, 0.0),
        pad!("7", 8, 0.0, 1.0, -0.25, 1.0),
        pad!("8", 7, -3.0, 1.0, 0.1, 0.0),
        pad!("9", 13, 0.0, 1.0, 0.4, 0.0),
        pad!("10", 7, 2.0, 0.9, -0.15, 0.0),
        pad!("11", 9, 0.0, 1.0, -0.25, 1.0),
        pad!("12", 11, 0.0, 1.0, 0.3, 0.0),
        pad!("13", 14, 0.0, 1.0, -0.35, 0.0),
        pad!("14", 10, 0.0, 1.0, 0.3, 0.0),
        pad!("15", 12, 0.0, 1.0, -0.4, 0.0),
        pad!("16", 15, 0.0, 1.0, 0.0, 0.0),
    ];
    let mut all = [LAST[0]; PADS * EACH + LAST.len()];
    let mut i = 0;
    while i < PADS * EACH {
        all[i] = pads[i / EACH][i % EACH];
        i += 1;
    }
    let mut i = 0;
    while i < LAST.len() {
        all[PADS * EACH + i] = LAST[i];
        i += 1;
    }
    all
};

const PRESETS: &[Preset] = &[
    Preset { name: "Studio", group: "Kits", params: "" },
    Preset { name: "Boom", group: "Kits", params: "p1_sound=deep_kick p1_decay=2.5 p1_tone=0.3 p3_sound=tight_snare p4_decay=1.3 p7_decay=0.6 p7_tone=0.7 p11_tone=0.7 drive=6" },
    Preset { name: "Techno", group: "Kits", params: "p1_snap=0.8 p1_decay=0.8 p1_tone=0.6 p3_sound=noise p3_decay=0.5 p7_decay=0.7 p11_decay=0.8 p16_pitch=5 drive=9 glue=0.5 room=0.6 p2_room=0.5 p16_room=0.6" },
    Preset { name: "Small and dry", group: "Kits", params: "p1_decay=0.4 p3_decay=0.5 p4_decay=0.5 p7_decay=0.4 p11_decay=0.4 p6_decay=0.5 p8_decay=0.5 p10_decay=0.5 glue=0 room=0" },
    Preset { name: "Big room", group: "Kits", params: "p1_room=0.2 p3_room=0.7 p4_room=0.7 p6_room=0.6 p8_room=0.6 p10_room=0.6 room=0.9 glue=0.4" },
    Preset { name: "All my samples", group: "Kits", params: "p1_sound=sample p2_sound=sample p3_sound=sample p4_sound=sample p5_sound=sample p6_sound=sample p7_sound=sample p8_sound=sample p9_sound=sample p10_sound=sample p11_sound=sample p12_sound=sample p13_sound=sample p14_sound=sample p15_sound=sample p16_sound=sample" },
];

pub static SPEC: Spec = Spec {
    kind: "pads",
    title: "Drum Designer",
    about: "Sixteen pads, on the keys from 36 (C2) to 51, each with its own sound: 17 calculated ones or a sample. Pad 1 is a kick (36), 2 rim, 3 snare (38), 4 clap, 5 tight snare, 6, 8 and 10 toms, 7 closed hat (42), 11 open hat (46), 9 shaker, 12 cowbell, 13 conga, 14 cymbal (49), 15 clave, 16 fm. For each pad `tone` is how bright it is and `snap` how hard its attack; those of the same `choke` stop each other. A pad whose sound is `sample` plays the zones with its key, by their velocity and by turns. `library` gives it real kits. A drummer player can go before it.",
    color: [54, 50, 48],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: true,
    zones: 512,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Pads { pads: (0..PADS).map(|i| Pad::new(i as u32)).collect(), hall: super::voices::Hall::new(sr), squash: Squash::default(), level: Ramp::default() }),
};

struct Pad {
    on: bool,
    t: f64,
    vel: f64,
    phases: [f64; 6],
    noise: Noise,
    svf: [Svf; 3],
    /// How open it is: a pad that is stopped closes in some milliseconds.
    open: f64,
    stops: bool,
    read: Option<Reader>,
    turn: usize,
}

impl Pad {
    fn new(seed: u32) -> Self {
        Pad { on: false, t: 0.0, vel: 0.0, phases: [0.0; 6], noise: Noise::new(seed * 991 + 3), svf: Default::default(), open: 1.0, stops: false, read: None, turn: 0 }
    }

    fn sine(&mut self, i: usize, freq: f64, sr: f64) -> f64 {
        self.phases[i] = (self.phases[i] + freq / sr).fract();
        (self.phases[i] * TAU).sin()
    }

    /// A square without its worst edges.
    fn square(&mut self, i: usize, freq: f64, sr: f64) -> f64 {
        let dt = (freq / sr).min(0.4);
        self.phases[i] = (self.phases[i] + dt).fract();
        wave(1, self.phases[i], dt)
    }

    /// A sample of a calculated drum, and its envelope, which says if it still sounds.
    fn tick(&mut self, sound: usize, up: f64, long: f64, tone: f64, snap: f64, sr: f64) -> (f64, f64) {
        let t = self.t;
        let fall = |time: f64| (-t / (time * long)).exp();
        let band = |freq: f64, q: f64| SvfCoef::new((freq * up).clamp(40.0, sr * 0.44), q, sr);
        let noise = self.noise.tick();
        match sound {
            1 | 2 => {
                let (base, drop, time) = if sound == 1 { (50.0, 180.0, 0.22) } else { (42.0, 90.0, 0.5) };
                let freq = base * up * (1.0 + (drop / base) * snap * 1.6 * (-t / 0.018).exp() + 0.35 * (-t / 0.09).exp());
                let body = self.sine(0, freq, sr);
                let body = (body * (1.0 + 4.0 * tone)).tanh() / (1.0 + 1.2 * tone).min(1.6);
                let click = self.svf[0].tick(noise, &band(3500.0, 0.8)).1 * (-t / 0.003).exp() * snap;
                let e = fall(time);
                (body * e * 1.15 + click * 0.9, e)
            }
            3 | 4 => {
                let (a, b, time) = if sound == 3 { (185.0, 330.0, 0.17) } else { (230.0, 410.0, 0.09) };
                let bend = 1.0 + 0.5 * (-t / 0.012).exp();
                let shell = self.sine(0, a * up * bend, sr) * 0.6 + self.sine(1, b * up * bend, sr) * 0.35;
                let (_, mid, high) = self.svf[0].tick(noise, &band(1800.0 + 3500.0 * tone, 0.6));
                let e = fall(time);
                let wires = (mid * 0.8 + high * 0.55) * (e * 0.75 + (-t / 0.012).exp() * snap * 0.7);
                (shell * fall(time * 0.5) * (1.1 - 0.6 * tone) + wires, e)
            }
            5 => {
                // some hands, not at the same time
                let hands: f64 = [0.0, 0.011, 0.023].iter().map(|at| if t >= *at { (-(t - at) / 0.0045).exp() } else { 0.0 }).sum();
                let e = if t > 0.031 { (-(t - 0.031) / (0.11 * long)).exp() } else { 1.0 };
                let y = self.svf[0].tick(noise, &band(1000.0 + 900.0 * tone, 1.6)).1;
                let y2 = self.svf[1].tick(noise, &band(2300.0 + 2000.0 * tone, 1.2)).1;
                let tail = if t > 0.031 { e * 0.7 } else { 0.0 };
                ((y + y2 * 0.5) * (hands * (0.5 + snap) + tail) * 1.6, e)
            }
            6 => {
                let e = fall(0.018);
                let y = self.sine(0, 1720.0 * up, sr) * 0.6 + self.sine(1, 815.0 * up, sr) * 0.6;
                let click = self.svf[0].tick(noise, &band(4000.0 + 4000.0 * tone, 1.0)).1 * (-t / 0.002).exp() * snap;
                (y * e * 1.3 + click, e)
            }
            7 | 14 => {
                let (base, time) = if sound == 7 { (125.0, 0.28) } else { (240.0, 0.16) };
                let freq = base * up * (1.0 + 0.55 * snap * (-t / 0.03).exp());
                let e = fall(time);
                let y = self.sine(0, freq, sr) + self.sine(1, freq * 1.59, sr) * 0.35 * fall(time * 0.3) + self.sine(2, freq * 2.14, sr) * 0.25 * tone * fall(time * 0.2);
                let skin = self.svf[0].tick(noise, &band(900.0 + 2500.0 * tone, 0.8)).1 * (-t / 0.008).exp() * snap;
                (y * e * 0.85 + skin * 0.6, e)
            }
            8..=10 => {
                // six squares that have nothing to do with each other
                const RATIOS: [f64; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
                let metal: f64 = (0..6).map(|i| self.square(i, RATIOS[i] * up * if sound == 10 { 1.35 } else { 1.0 }, sr)).sum::<f64>() / 3.5;
                let mix = metal * 0.7 + noise * 0.55;
                let y = self.svf[0].tick(mix, &band(7200.0 + 3500.0 * tone, 0.9)).2;
                let low = if sound == 10 { self.svf[1].tick(mix, &band(4200.0, 1.1)).1 * 0.6 } else { 0.0 };
                let e = fall([0.035, 0.3, 0.9][sound - 8]);
                ((y + low) * (e + (-t / 0.004).exp() * snap * 0.6) * 0.85, e)
            }
            11 => {
                let e = fall(0.09) * 0.7 + fall(0.35) * 0.3;
                let y = self.square(0, 540.0 * up, sr) * 0.6 + self.square(1, 800.0 * up, sr) * 0.6;
                (self.svf[0].tick(y, &band(900.0 + 1500.0 * tone, 1.5)).1 * (e + (-t / 0.006).exp() * snap) * 1.2, e)
            }
            12 => {
                let e = fall(0.03);
                ((self.sine(0, 2500.0 * up, sr) + self.sine(1, 2500.0 * 1.51 * up, sr) * 0.3 * tone) * e, e)
            }
            13 => {
                let rise = (t / (0.03 * (1.1 - snap))).min(1.0);
                let e = fall(0.05);
                (self.svf[0].tick(noise, &band(5000.0 + 5000.0 * tone, 1.5)).1 * rise * e * 1.4, e)
            }
            15 => {
                let e = fall(0.25);
                let m = self.sine(1, 220.0 * 1.414 * (1.0 + 3.0 * tone) * up, sr) * (1.0 + 7.0 * snap) * fall(0.08) * 0.3;
                self.phases[0] = (self.phases[0] + 220.0 * up / sr).fract();
                (((self.phases[0] + m) * TAU).sin() * e * 0.8, e)
            }
            16 => {
                let e = fall(0.14);
                let freq = 60.0 * up * (1.0 + (20.0 + 60.0 * snap) * (-t / (0.03 * long)).exp());
                let y = self.sine(0, freq.min(sr * 0.4), sr);
                ((y * (1.0 + 5.0 * tone)).tanh() * e * 0.8, e)
            }
            _ => {
                let e = fall(0.2);
                let y = self.svf[0].tick(noise, &band(400.0 + 9000.0 * tone * tone, 0.7 + 4.0 * snap)).1;
                (y * e * 1.4, e)
            }
        }
    }
}

struct Pads {
    pads: Vec<Pad>,
    hall: super::voices::Hall,
    squash: Squash,
    level: Ramp,
}

impl Processor for Pads {
    fn process(&mut self, cx: &Context, p: &[f64], _: &Inputs, out: &mut [Signal]) {
        let last = |i: usize| p[PADS * EACH + i];
        let mut both = [[0.0; BLOCK]; 2];
        let mut sent = [[0.0; BLOCK]; 2];
        let mut events = cx.notes.iter().filter(|e| e.vel > 0.0).peekable();
        const PART: usize = 8;
        for from in (0..BLOCK).step_by(PART) {
            while let Some(e) = events.next_if(|e| e.at < from + PART) {
                let Some(n) = e.pitch.checked_sub(FIRST).map(usize::from).filter(|n| *n < PADS) else { continue };
                let q = &p[n * EACH..][..EACH];
                for (i, other) in self.pads.iter_mut().enumerate() {
                    if i != n && q[7] > 0.5 && p[i * EACH + 7] == q[7] {
                        other.stops = true;
                    }
                }
                let pad = &mut self.pads[n];
                let vel = 1.0 - last(0) * (1.0 - e.vel.powf(1.5));
                pad.read = None;
                if q[0] as usize == 0 {
                    // those of the same key take turns, if they have one
                    let fits = |z: &crate::project::Zone| (z.low..=z.high).contains(&e.pitch) && (z.soft as f64..=z.hard as f64).contains(&e.vel);
                    let all = cx.zones.iter().filter(|z| fits(&z.0)).count().max(1);
                    let Some(i) = cx.zones.iter().enumerate().filter(|z| fits(&z.1.0)).map(|z| z.0).nth(pad.turn % all) else { continue };
                    let (zone, take) = &cx.zones[i];
                    pad.read = Some(Reader::new(zone, take, 0.0));
                    pad.phases[0] = i as f64;
                    pad.turn += 1;
                } else {
                    pad.phases = [0.0; 6];
                }
                (pad.on, pad.t, pad.vel, pad.open, pad.stops) = (true, 0.0, vel, 1.0, false);
            }
            for (n, pad) in self.pads.iter_mut().enumerate().filter(|p| p.1.on) {
                let q = &p[n * EACH..][..EACH];
                let sound = q[0] as usize;
                let up = (q[1] / 12.0).exp2();
                let gain = pad.vel * db(q[5]) * 0.9;
                let sides = [gain * (1.0 - q[6]).min(1.0), gain * (1.0 + q[6]).min(1.0)];
                let close = pole(0.004, cx.sr);
                let soft = SvfCoef::new(300.0 * 80f64.powf(q[3] * 2.0).min(66.0), 0.6, cx.sr);
                for i in from..from + PART {
                    let y = if sound == 0 {
                        let Some((zone, take)) = cx.zones.get(pad.phases[0] as usize) else {
                            pad.on = false;
                            break;
                        };
                        let by = up * take.sr as f64 / cx.sr;
                        let Some(mut y) = pad.read.as_mut().and_then(|r| r.next(zone, take, by, 0.0, true)) else {
                            pad.on = false;
                            break;
                        };
                        let e = db(zone.gain as f64) * (-pad.t / (0.6 * q[2].powi(2))).exp().max(if q[2] >= 0.99 { 1.0 } else { 0.0 });
                        if q[3] < 0.5 {
                            for (y, svf) in y.iter_mut().zip(&mut pad.svf) {
                                *y = svf.tick(*y, &soft).0;
                            }
                        }
                        y.map(|y| y * e * (1.0 + (q[4] - 0.5) * 2.0 * (-pad.t / 0.008).exp()))
                    } else {
                        let (y, e) = pad.tick(sound, up, q[2], q[3], q[4], cx.sr);
                        if e < 2e-5 {
                            pad.on = false;
                            break;
                        }
                        // the first samples do not click
                        [y * (pad.t * cx.sr / 12.0).min(1.0); 2]
                    };
                    pad.t += 1.0 / cx.sr;
                    if pad.stops {
                        pad.open -= pad.open * close;
                        pad.on = pad.open > 1e-4;
                    }
                    for s in 0..2 {
                        let y = y[s] * sides[s] * pad.open;
                        both[s][i] += y;
                        sent[s][i] += y * q[8];
                    }
                }
            }
        }
        let drive = db(last(1));
        let glue = last(2);
        let (attack, release) = (pole(0.004, cx.sr), pole(0.12, cx.sr));
        for (i, level) in self.level.to(db(last(4)), BLOCK).enumerate() {
            let wet = self.hall.tick([sent[0][i], sent[1][i]], last(3));
            let mut x = [both[0][i] + wet[0], both[1][i] + wet[1]];
            if glue > 0.0 {
                let k = self.squash.tick(x[0].abs().max(x[1].abs()), -8.0 - 10.0 * glue, 1.0 + 3.0 * glue, attack, release) * db(3.0 * glue);
                x = x.map(|x| x * k);
            }
            if drive > 1.001 {
                x = x.map(|x| (x * drive).tanh() / drive.sqrt());
            }
            (out[0].l[i], out[0].r[i]) = (x[0] * level, x[1] * level);
        }
    }

    /// Which pads sound.
    fn tell(&self, said: &mut [f64; SAID]) {
        for (pad, said) in self.pads.iter().zip(said) {
            *said = if pad.on { (1.0 - pad.t * 5.0).max(0.05) } else { 0.0 };
        }
    }
}

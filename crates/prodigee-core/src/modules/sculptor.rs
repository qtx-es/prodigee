//! Effects that move or break a sound in several ways at once.

use super::voices::{Hall, SLOW, SYNCS, Slow, Tail, rate, steps};
use crate::catalog::{Param, Place, Port, Preset, Spec, Track, audio, choice, cv, lin, log, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::f64::consts::TAU;

const SWITCH: &[&str] = &["off", "on"];

const fn spec(kind: &'static str, title: &'static str, about: &'static str, color: [u8; 3], params: &'static [Param], ports: (&'static [Port], &'static [Port]), presets: &'static [Preset], build: fn(f64) -> Box<dyn Processor>) -> Spec {
    Spec { kind, title, about, color, params, inputs: ports.0, outputs: ports.1, track: Track::None, place: Place::Rack, buses: 0, presets, sampler: false, zones: 0, latency: |_| 0, plugin: None, build }
}

pub use curves::SPEC as CURVES;
pub use grinder::SPEC as GRINDER;
pub use retro::SPEC as RETRO;
pub use trigate::SPEC as TRIGATE;

mod trigate {
    use super::*;

    /// Of each pattern, the 16 steps of the high, the middle and the low gate.
    const PATTERNS: [[&[u8; 16]; 3]; 16] = [
        [b"x.x.x.x.x.x.x.x.", b"..x...x...x...x.", b"x...x...x...x..."],
        [b"..x...x...x...x.", b"x..x..x.x..x..x.", b"x.....x.x......."],
        [b"xxxxxxxxxxxxxxxx", b"x..x..x...x..x..", b"x.......x..x...."],
        [b"x..x..x..x..x.x.", b"..x..x..x..x..x.", b"x.....x.....x..."],
        [b"....x.......x...", b"x.x...x.x.x...x.", b"x..x....x..x...."],
        [b"x.xxx.xxx.xxx.xx", b"....x..x....x..x", b"x..x..x........."],
        [b"x...x..x..x.x...", b"..x...x..x...x..", b"xx......xx......"],
        [b"..xx..xx..xx..xx", b"x...x...x...x...", b"x.........x....."],
        [b"x.x..x.x.x..x.x.", b".x.x..x...x.x..x", b"x...x.x...x....."],
        [b"xx..xx..xx..xx..", b"..xx..xx..xx..xx", b"x.......x......."],
        [b"x.....x.....x...", b"...x.....x.....x", b"......x.....x..."],
        [b"xxxx....xxxx....", b"....xxxx....xxxx", b"x...x...x...x..."],
        [b"x.xx.xx.x.xx.xx.", b"x..x...xx..x...x", b"x....x....x....."],
        [b"...x...x...x..xx", b"x.x.x.x.x.x.x.x.", b"x..x..x..x..x..x"],
        [b"x.......x.......", b"....x.......x...", b"..x...x...x...x."],
        [b"xxxxxxxxxxxxxxxx", b"xxxxxxxxxxxxxxxx", b"xxxxxxxxxxxxxxxx"],
    ];

    macro_rules! gate {
        ($k:literal, $group:literal, $freq:literal, $pan:literal) => {
            [
                choice("On", $group, SWITCH, 1).key(concat!($k, "_on")),
                log("Freq", $group, 30.0, 16000.0, $freq, "Hz").key(concat!($k, "_freq")),
                lin("Reso", $group, 0.0, 1.0, 0.3, "").key(concat!($k, "_reso")),
                lin("Envelope", $group, -5.0, 5.0, 0.0, "oct").key(concat!($k, "_env")),
                lin("LFO", $group, 0.0, 4.0, 0.0, "oct").key(concat!($k, "_lfo")),
                lin("Drive", $group, 0.0, 24.0, 0.0, "dB").key(concat!($k, "_drive")),
                lin("Phaser", $group, 0.0, 1.0, 0.0, "").key(concat!($k, "_phaser")),
                lin("Delay", $group, 0.0, 1.0, 0.1, "").key(concat!($k, "_delay")),
                lin("Pan", $group, -1.0, 1.0, $pan, "").key(concat!($k, "_pan")),
                lin("Level", $group, -60.0, 6.0, 0.0, "dB").key(concat!($k, "_level")),
            ]
        };
    }
    const EACH: usize = 10;
    const REST: [Param; 13] = [
        choice("Pattern on", "Pattern", SWITCH, 1).key("on"),
        whole("Pattern", "Pattern", 1.0, 16.0, 1.0, "").key("pattern"),
        choice("Step", "Pattern", SYNCS, 3).key("rate"),
        whole("Shift", "Pattern", -16.0, 16.0, 0.0, "").key("shift"),
        log("Attack", "Gates", 0.0005, 0.5, 0.002, "s").key("attack"),
        log("Decay", "Gates", 0.01, 10.0, 0.3, "s").key("decay"),
        log("Release", "Gates", 0.002, 5.0, 0.05, "s").key("release"),
        choice("LFO sync", "Movement", SYNCS, 12).key("lfo_sync"),
        log("LFO rate", "Movement", 0.02, 20.0, 0.5, "Hz").key("lfo_rate"),
        choice("Delay time", "Movement", SYNCS, 8).key("time"),
        lin("Feedback", "Movement", 0.0, 0.95, 0.35, "").key("back"),
        lin("Dry", "Output", -60.0, 6.0, -60.0, "dB").key("dry"),
        lin("Level", "Output", -60.0, 6.0, 0.0, "dB").key("level"),
    ];
    static PARAMS: &[Param] = &{
        let gates = [gate!("high", "High", 3000.0, 0.4), gate!("band", "Band", 900.0, -0.3), gate!("low", "Low", 400.0, 0.0)];
        let mut all = [REST[0]; 3 * EACH + REST.len()];
        let mut i = 0;
        while i < 3 * EACH {
            all[i] = gates[i / EACH][i % EACH];
            i += 1;
        }
        i = 0;
        while i < REST.len() {
            all[3 * EACH + i] = REST[i];
            i += 1;
        }
        all
    };

    static PORTS: (&[Port], &[Port]) = (&[audio("in"), cv("high_gate"), cv("band_gate"), cv("low_gate")], &[audio("out")]);
    pub static SPEC: Spec = super::spec(
        "trigate",
        "Triple Gate",
        "Splits a sound that lasts into three, a high, a band and a low one, and opens a gate for each with a pattern in time with the song or with the CV inputs. Each one has its filter, drive, phaser, send to a delay, pan and level. 16 patterns: 16 has them always open. Good over pads, strings or whole loops.",
        [58, 82, 50],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[
            Preset { name: "Rhythm from a pad", group: "Gates", params: "pattern=2 high_delay=0.3 level=5" },
            Preset { name: "Choppy", group: "Gates", params: "pattern=6 decay=0.08 high_env=2 band_env=1.5 low_env=2 level=6" },
            Preset { name: "Soft waves", group: "Gates", params: "pattern=11 attack=0.08 decay=2 release=0.4 high_phaser=0.6 band_phaser=0.5 back=0.5 high_delay=0.4 level=5" },
            Preset { name: "Dirty machine", group: "Gates", params: "pattern=13 low_drive=15 band_drive=12 decay=0.15 low_reso=0.6 low_env=3 level=5" },
        ],
        |sr| Box::new(TriGate { gates: std::array::from_fn(|_| Gate::default()), slow: Slow::new(2), tail: Tail::new(sr), level: Ramp::default(), dry: Ramp::default(), open: [false; 3] }),
    );

    #[derive(Default)]
    struct Gate {
        level: f64,
        /// It has got to the top, and now it falls.
        falls: bool,
        filters: [Svf; 2],
        phaser: [[f64; 4]; 2],
        gain: [f64; 2],
    }

    struct TriGate {
        gates: [Gate; 3],
        slow: Slow,
        tail: Tail,
        level: Ramp,
        dry: Ramp,
        open: [bool; 3],
    }

    impl Processor for TriGate {
        fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            let g = |i: usize| p[3 * EACH + i];
            let (l, r) = inputs.audio(0);
            let lfo = self.slow.follow(1, g(7), g(8), cx);
            let pattern = PATTERNS[g(1) as usize - 1];
            let long = steps(g(2)).max(0.5);
            let k = 1.0 / cx.sr;
            let (attack, decay, release) = (k / g(4), (-4.0 * k / g(5)).exp(), (-5.0 * k / g(6)).exp());
            let mut both = [[0.0; BLOCK]; 2];
            let mut sent = [[0.0; BLOCK]; 2];
            for n in 0..3 {
                let q = &p[n * EACH..][..EACH];
                let gate = &mut self.gates[n];
                let hand = inputs.cv(1 + n) > 0.05;
                let coef = {
                    let octaves = gate.level * q[3] + lfo * q[4];
                    SvfCoef::new((q[1] * octaves.exp2()).clamp(30.0, 18000.0), 0.6 * 20f64.powf(q[2]), cx.sr)
                };
                let level = if q[0] > 0.5 && q[9] > -59.9 { db(q[9]) } else { 0.0 };
                let sides = [level * (1.0 - q[8]).min(1.0), level * (1.0 + q[8]).min(1.0)];
                let drive = db(q[5]);
                let sweep = (0.25 + 0.2 * lfo).clamp(0.02, 0.9);
                for i in 0..BLOCK {
                    let at = (cx.from + cx.per_sample * i as f64) / long - g(3);
                    let step = at.floor() as i64;
                    let on = |step: i64| pattern[n][step.rem_euclid(16) as usize] == b'x';
                    let plays = g(0) > 0.5 && cx.playing;
                    // two steps in a row are one long, except for a gap before the second
                    let open = hand || plays && on(step) && at.rem_euclid(1.0) < if on(step + 1) { 0.9 } else { 0.8 };
                    if open && !self.open[n] {
                        gate.falls = false;
                    }
                    self.open[n] = open;
                    if !open {
                        gate.level *= release;
                    } else if gate.falls {
                        gate.level *= decay;
                    } else {
                        gate.level += attack;
                        if gate.level >= 1.0 {
                            (gate.level, gate.falls) = (1.0, true);
                        }
                    }
                    for (s, x) in [l[i], r[i]].into_iter().enumerate() {
                        let (low, band, high) = gate.filters[s].tick(x, &coef);
                        let mut y = [high, band, low][n] * gate.level;
                        if drive > 1.001 {
                            y = (y * drive).tanh() / drive.powf(0.6);
                        }
                        if q[6] > 0.0 {
                            let mut z = y;
                            for a in &mut gate.phaser[s] {
                                let new = z * -sweep + *a;
                                *a = z + new * sweep;
                                z = new;
                            }
                            y += z * q[6];
                        }
                        gate.gain[s] += (sides[s] - gate.gain[s]) * 0.005;
                        both[s][i] += y * gate.gain[s];
                        sent[s][i] += y * gate.gain[s] * q[7];
                    }
                }
            }
            let own = sent;
            self.tail.echo(&mut sent, cx.sr / rate(g(9), 3.0, cx), g(10), 1.0, cx.sr);
            let dry = if g(11) > -59.9 { db(g(11)) } else { 0.0 };
            for (i, (level, dry)) in self.level.to(db(g(12)), BLOCK).zip(self.dry.to(dry, BLOCK)).enumerate() {
                out[0].l[i] = (both[0][i] + sent[0][i] - own[0][i]) * level + l[i] * dry;
                out[0].r[i] = (both[1][i] + sent[1][i] - own[1][i]) * level + r[i] * dry;
            }
        }

        fn tell(&self, said: &mut [f64; SAID]) {
            for (said, gate) in said.iter_mut().zip(&self.gates) {
                *said = gate.level;
            }
        }
    }
}

mod grinder {
    use super::*;

    crate::params! {
        order: choice("Order", "Grinder", &["squash, dirt, filter", "filter, squash, dirt"], 0),
        squash: lin("Squash", "Squash", 0.0, 1.0, 0.4, ""),
        release: log("Release", "Squash", 0.01, 1.0, 0.1, "s"),
        dirt: lin("Dirt", "Dirt", 0.0, 1.0, 0.3, ""),
        tone: log("Tone", "Dirt", 300.0, 20000.0, 20000.0, "Hz"),
        filter: choice("Type", "Filter", &["off", "lowpass 24", "lowpass and notch", "bandpass", "highpass", "comb"], 1),
        freq: log("Freq", "Filter", 30.0, 16000.0, 9000.0, "Hz"),
        peak: lin("Peak", "Filter", 0.0, 1.0, 0.2, ""),
        wave: choice("Wave", "Tremor", SLOW, 1),
        sync: choice("Sync", "Tremor", SYNCS, 0),
        speed: log("Rate", "Tremor", 0.05, 400.0, 3.0, "Hz"),
        t_freq: lin("To freq", "Tremor", 0.0, 4.0, 0.0, "oct"),
        t_level: lin("To level", "Tremor", 0.0, 1.0, 0.0, ""),
        spread: choice("Spread", "Tremor", SWITCH, 0),
        attack: log("Attack", "Follower", 0.001, 1.0, 0.005, "s"),
        fall: log("Release", "Follower", 0.01, 3.0, 0.2, "s"),
        f_freq: lin("To freq", "Follower", -6.0, 6.0, 0.0, "oct"),
        f_rate: lin("To rate", "Follower", -4.0, 4.0, 0.0, "oct"),
        level: lin("Level", "Output", -36.0, 12.0, 0.0, "dB"),
        mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
    }

    static PORTS: (&[Port], &[Port]) = (&[audio("in"), cv("freq_cv"), cv("rate_cv")], &[audio("out"), cv("follower")]);
    pub static SPEC: Spec = super::spec(
        "grinder",
        "Grinder",
        "Squashes, dirties and filters, with a tremor that reaches the audio and a follower that moves the filter with the level of the sound. Fast and rough: for drums, basses and buses in parallel with `mix`.",
        [98, 82, 40],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[
            Preset { name: "Drum crusher", group: "Grinder", params: "squash=0.8 release=0.05 dirt=0.5 tone=9000 mix=0.5 level=-3" },
            Preset { name: "Wah for bass", group: "Grinder", params: "filter=lowpass_24 freq=250 peak=0.6 f_freq=3.5 dirt=0.3 fall=0.15 level=-7" },
            Preset { name: "Wobble", group: "Grinder", params: "filter=lowpass_24 freq=700 peak=0.5 t_freq=2.5 sync=1/8T dirt=0.6 level=-7" },
            Preset { name: "Radio with teeth", group: "Grinder", params: "order=filter,_squash,_dirt filter=bandpass freq=1400 peak=0.4 dirt=0.7 squash=0.6 level=-4" },
            Preset { name: "Ring of iron", group: "Grinder", params: "filter=comb freq=300 peak=0.7 speed=90 t_level=0.7 dirt=0.2" },
        ],
        |sr| Box::new(Grinder { squash: Squash::default(), follow: 0.0, slow: Slow::new(6), dirt: Default::default(), tone: [0.0; 2], filters: Default::default(), combs: std::array::from_fn(|_| Delay::new((sr / 25.0) as usize)), level: Ramp::default() }),
    );

    struct Grinder {
        squash: Squash,
        follow: f64,
        slow: Slow,
        dirt: [Smooth; 2],
        tone: [f64; 2],
        filters: [[Svf; 2]; 2],
        combs: [Delay; 2],
        level: Ramp,
    }

    impl Processor for Grinder {
        fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            let g = |i: P| p[i as usize];
            let (l, r) = inputs.audio(0);
            let hard = g(P::squash);
            let (attack, release) = (pole(0.002, cx.sr), pole(g(P::release), cx.sr));
            let (up, down) = (pole(g(P::attack), cx.sr), pole(g(P::fall), cx.sr));
            let drive = 1.0 + g(P::dirt).powi(2) * 40.0;
            let makeup = 1.0 / drive.powf(0.45);
            let dark = 1.0 - (-TAU * g(P::tone) / cx.sr).exp();
            let kind = g(P::filter) as usize;
            let q = 0.6 * 22f64.powf(g(P::peak));
            let mix = g(P::mix);
            const PART: usize = 8;
            let speed = rate(g(P::sync), g(P::speed), cx) * PART as f64 / cx.sr;
            let ln_cosh = |x: f64| x.abs() + (-2.0 * x.abs()).exp().ln_1p() - std::f64::consts::LN_2;
            let first = g(P::order) > 0.5;
            let mut levels = self.level.to(db(g(P::level)), BLOCK);
            for from in (0..BLOCK).step_by(PART) {
                let faster = (g(P::f_rate) * self.follow.min(1.5) + inputs.cv(2) * 4.0).exp2();
                let shape = g(P::wave) as usize;
                let one = self.slow.tick(shape, (speed * faster).min(0.5));
                let other = {
                    let own = self.slow.phase;
                    self.slow.phase = (own + 0.5).fract();
                    let y = self.slow.value(shape);
                    self.slow.phase = own;
                    y
                };
                let lfo = [one, if g(P::spread) > 0.5 { other } else { one }];
                let coefs = lfo.map(|x| {
                    let octaves = x * g(P::t_freq) + self.follow.min(1.5) * g(P::f_freq) + inputs.cv(1) * 4.0;
                    let freq = (g(P::freq) * octaves.exp2()).clamp(30.0, 18000.0);
                    (SvfCoef::new(freq, q, cx.sr), SvfCoef::new(freq, 0.6, cx.sr), cx.sr / freq - 1.0)
                });
                for i in from..from + PART {
                    let x = [l[i], r[i]];
                    let loud = x[0].abs().max(x[1].abs());
                    self.follow += (loud - self.follow) * if loud > self.follow { up } else { down };
                    let mut y = x;
                    let mut run = |y: &mut [f64; 2]| {
                        for s in 0..2 {
                            let (c, soft, long) = &coefs[s];
                            let f = &mut self.filters[s];
                            y[s] = match kind {
                                0 => y[s],
                                1 => {
                                    let one = f[0].tick(y[s], c).0;
                                    f[1].tick(one, soft).0
                                }
                                2 => {
                                    let (low, _, high) = f[0].tick(y[s], soft);
                                    let y = low + high;
                                    f[1].tick(y, c).0
                                }
                                3 => f[0].tick(y[s], c).1,
                                4 => f[0].tick(y[s], c).2,
                                _ => {
                                    let back = self.combs[s].read_smooth(*long);
                                    let z = y[s] + back * (0.3 + 0.67 * g(P::peak));
                                    self.combs[s].push((z * 0.3).tanh() / 0.3);
                                    z * 0.6
                                }
                            };
                        }
                    };
                    if first {
                        run(&mut y);
                    }
                    let k = self.squash.tick(y[0].abs().max(y[1].abs()), -6.0 - 30.0 * hard, 1.0 + 9.0 * hard, attack, release) * db(14.0 * hard);
                    for s in 0..2 {
                        y[s] *= k;
                        if drive > 1.0 {
                            y[s] = self.dirt[s].tick(y[s] * drive, f64::tanh, ln_cosh) * makeup;
                        }
                        self.tone[s] += (y[s] - self.tone[s]) * dark;
                        y[s] = self.tone[s];
                    }
                    if !first {
                        run(&mut y);
                    }
                    let level = levels.next().unwrap_or(1.0);
                    let y = [0, 1].map(|s| x[s] * (1.0 - mix) + y[s] * (1.0 - g(P::t_level) * (0.5 - 0.5 * lfo[s])) * level * mix);
                    (out[0].l[i], out[0].r[i]) = (y[0], y[1]);
                }
            }
            out[1].l.fill(self.follow);
            out[1].r.fill(self.follow);
        }
    }
}

mod curves {
    use super::*;

    const WAVES: &[&str] = &["down", "up", "triangle", "sine", "square", "saw twice", "dotted", "stairs", "swell", "gallop", "late", "random"];
    macro_rules! line {
        ($k:literal, $group:literal, $wave:literal, $sync:literal) => {
            [
                choice("Curve", $group, WAVES, $wave).key(concat!($k, "_curve")),
                choice("Every", $group, SYNCS, $sync).key(concat!($k, "_time")),
                lin("Smooth", $group, 0.0, 1.0, 0.1, "").key(concat!($k, "_smooth")),
                lin("Distortion", $group, -1.0, 1.0, 0.0, "").key(concat!($k, "_dist")),
                lin("Filter", $group, -1.0, 1.0, 0.0, "").key(concat!($k, "_filter")),
                lin("Delay", $group, -1.0, 1.0, 0.0, "").key(concat!($k, "_delay")),
                lin("Reverb", $group, -1.0, 1.0, 0.0, "").key(concat!($k, "_reverb")),
                lin("Level", $group, -1.0, 1.0, 0.0, "").key(concat!($k, "_level")),
            ]
        };
    }
    const EACH: usize = 8;
    const REST: [Param; 12] = [
        lin("Amount", "Distortion", 0.0, 1.0, 0.0, "").key("dist"),
        choice("Kind", "Distortion", &["tube", "hard", "fold", "bits"], 0).key("kind"),
        choice("Type", "Filter", &["lowpass", "bandpass", "highpass"], 0).key("type"),
        log("Freq", "Filter", 30.0, 18000.0, 18000.0, "Hz").key("freq"),
        lin("Reso", "Filter", 0.0, 1.0, 0.2, "").key("reso"),
        lin("Send", "Delay", 0.0, 1.0, 0.0, "").key("delay"),
        choice("Time", "Delay", SYNCS, 8).key("time"),
        lin("Feedback", "Delay", 0.0, 0.95, 0.4, "").key("back"),
        lin("Send", "Reverb", 0.0, 1.0, 0.0, "").key("reverb"),
        lin("Size", "Reverb", 0.0, 1.0, 0.7, "").key("size"),
        lin("Level", "Output", -24.0, 12.0, 0.0, "dB").key("level"),
        lin("Mix", "Output", 0.0, 1.0, 1.0, "").key("mix"),
    ];
    static PARAMS: &[Param] = &{
        let lines = [line!("a", "Curve A", 0, 9), line!("b", "Curve B", 3, 12), line!("c", "Curve C", 4, 6)];
        let mut all = [REST[0]; 3 * EACH + REST.len()];
        let mut i = 0;
        while i < 3 * EACH {
            all[i] = lines[i / EACH][i % EACH];
            i += 1;
        }
        i = 0;
        while i < REST.len() {
            all[3 * EACH + i] = REST[i];
            i += 1;
        }
        all
    };

    static PORTS: (&[Port], &[Port]) = (&[audio("in")], &[audio("out"), cv("a"), cv("b"), cv("c")]);
    pub static SPEC: Spec = super::spec(
        "curves",
        "Timed Curves",
        "Distortion, filter, delay, reverb and level moved by three curves in time with the song. Each effect has its value, and each curve adds to it from 0 to its amount (or takes away, with less than 0). For example `a_level` -1 with a curve that goes down pumps every beat, and `b_reverb` 1 with `late` opens the reverb at the end of each bar.",
        [44, 70, 104],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[
            Preset { name: "Pump and air", group: "Curves", params: "a_level=-0.8 b_curve=late b_reverb=0.6" },
            Preset { name: "Filter gallop", group: "Curves", params: "freq=400 reso=0.4 a_curve=gallop a_time=1/4 a_filter=0.7" },
            Preset { name: "Broken every bar", group: "Curves", params: "b_curve=late b_dist=0.8 b_delay=0.7 c_curve=square c_time=1/16 c_level=0 kind=bits" },
            Preset { name: "Slow opening", group: "Curves", params: "freq=250 reso=0.3 b_curve=up b_time=4_bars b_filter=0.9 b_reverb=0.3" },
            Preset { name: "Cut in eighths", group: "Curves", params: "c_curve=square c_time=1/8 c_level=-1 c_smooth=0.05 delay=0.15" },
        ],
        |sr| Box::new(Curves { now: [0.0; 3], filters: Default::default(), dirt: Default::default(), tail: Tail::new(sr), hall: Hall::new(sr), at: 0.0, soft: [0.0; 5] }),
    );

    struct Curves {
        now: [f64; 3],
        filters: [Svf; 2],
        dirt: [Smooth; 2],
        tail: Tail,
        hall: Hall,
        /// Its own time when the song is stopped, in steps.
        at: f64,
        soft: [f64; 5],
    }

    /// From 0 to 1.
    pub fn shape(kind: usize, x: f64, turn: i64) -> f64 {
        match kind {
            0 => 1.0 - x,
            1 => x,
            2 => 1.0 - (2.0 * x - 1.0).abs(),
            3 => 0.5 - 0.5 * (x * TAU).cos(),
            4 => if x < 0.5 { 1.0 } else { 0.0 },
            5 => 1.0 - (x * 2.0).fract(),
            6 => if x < 0.375 { 1.0 - x / 0.375 } else if x < 0.75 { 1.0 - (x - 0.375) / 0.375 } else { 1.0 - (x - 0.75) / 0.25 },
            7 => (x * 4.0).floor() / 3.0,
            8 => x * x * x,
            9 => if x < 0.5 { 1.0 - 2.0 * x } else if x < 0.75 { 1.0 - (x - 0.5) * 4.0 } else { 1.0 - (x - 0.75) * 4.0 },
            10 => ((x - 0.75) * 4.0).clamp(0.0, 1.0),
            _ => {
                let mut dice = Noise::new((turn as u32).wrapping_mul(48271) | 1);
                dice.tick();
                dice.tick() * 0.5 + 0.5
            }
        }
    }

    impl Processor for Curves {
        fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            let g = |i: usize| p[3 * EACH + i];
            let (l, r) = inputs.audio(0);
            self.at = if cx.playing { cx.from } else { self.at + BLOCK as f64 / cx.sr / cx.step_seconds };
            let block = BLOCK as f64 / cx.sr;
            let mut sums = [0.0; 5];
            for n in 0..3 {
                let q = &p[n * EACH..][..EACH];
                let long = steps(q[1]);
                let long = if long > 0.0 { long } else { 1.0 / cx.step_seconds };
                let at = self.at / long;
                let want = shape(q[0] as usize, at.rem_euclid(1.0), at.floor() as i64);
                self.now[n] += (want - self.now[n]) * (1.0 - (-block / (0.0008 + q[2] * q[2] * long * cx.step_seconds * 0.5)).exp());
                for (sum, amount) in sums.iter_mut().zip(&q[3..]) {
                    *sum += self.now[n] * amount;
                }
                out[1 + n].l.fill(self.now[n]);
                out[1 + n].r.fill(self.now[n]);
            }
            let dist = (g(0) + sums[0]).clamp(0.0, 1.0);
            let freq = (g(3) * (sums[1] * 8.0).exp2()).clamp(30.0, 19000.0);
            let goals = [dist, (g(5) + sums[2]).clamp(0.0, 1.0), (g(8) + sums[3]).clamp(0.0, 1.0), (1.0 + sums[4]).clamp(0.0, 1.5), 1.0];
            let coef = SvfCoef::new(freq, 0.6 * 20f64.powf(g(4)), cx.sr);
            let open = g(2) < 0.5 && freq > 17900.0;
            let ln_cosh = |x: f64| x.abs() + (-2.0 * x.abs()).exp().ln_1p() - std::f64::consts::LN_2;
            let mut both = [[0.0; BLOCK]; 2];
            let mut sent = [[0.0; BLOCK]; 2];
            let mut hall = [0.0; BLOCK];
            for i in 0..BLOCK {
                for (soft, goal) in self.soft.iter_mut().zip(goals) {
                    *soft += (goal - *soft) * 0.012;
                }
                let [dist, delay, reverb, level, _] = self.soft;
                let drive = 1.0 + dist * dist * 30.0;
                for (s, x) in [l[i], r[i]].into_iter().enumerate() {
                    let mut y = x;
                    if dist > 0.001 {
                        let wet = match g(1) as usize {
                            0 => self.dirt[s].tick(y * drive, f64::tanh, ln_cosh),
                            1 => (y * drive).clamp(-1.0, 1.0),
                            2 => (y * drive).sin(),
                            _ => {
                                let steps = 2f64.powf(10.0 - 8.0 * dist);
                                (y * steps).round() / steps * drive.powf(0.4)
                            }
                        } / drive.powf(0.4);
                        y += (wet - y) * (dist * 8.0).min(1.0);
                    }
                    if !open {
                        let (low, band, high) = self.filters[s].tick(y, &coef);
                        y = [low, band, high][g(2) as usize];
                    }
                    y *= level;
                    both[s][i] = y;
                    sent[s][i] = y * delay;
                }
                hall[i] = reverb;
            }
            let own = sent;
            self.tail.echo(&mut sent, cx.sr / rate(g(6), 3.0, cx), g(7), 1.0, cx.sr);
            let (level, mix) = (db(g(10)), g(11));
            for i in 0..BLOCK {
                let wet = self.hall.tick([both[0][i] * hall[i], both[1][i] * hall[i]], g(9));
                let y = [0, 1].map(|s| both[s][i] + sent[s][i] - own[s][i] + wet[s]);
                out[0].l[i] = l[i] * (1.0 - mix) + y[0] * level * mix;
                out[0].r[i] = r[i] * (1.0 - mix) + y[1] * level * mix;
            }
        }

        fn tell(&self, said: &mut [f64; SAID]) {
            said[..3].copy_from_slice(&self.now);
        }
    }
}

mod retro {
    use super::*;

    crate::params! {
        machine: choice("Machine", "Machine", &["cassette", "vinyl", "78 rpm", "radio", "telephone", "old sampler", "game console", "toy", "tube set", "dictaphone", "satellite", "underwater", "next door", "video tape", "broken speaker", "bright print"], 0),
        gain: lin("Gain", "Machine", -12.0, 24.0, 0.0, "dB"),
        amount: lin("Transform", "Machine", 0.0, 1.0, 0.7, ""),
        noise: lin("Noise", "Machine", 0.0, 1.0, 0.3, ""),
        level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
        mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
    }

    static PORTS: (&[Port], &[Port]) = (&[audio("in")], &[audio("out")]);
    pub static SPEC: Spec = super::spec(
        "retro",
        "Time Machine",
        "Sixteen old or bad machines, to hear something as if it came out of them. `amount` goes from almost nothing to too much, and `noise` is their hiss, crackle or hum, that only sounds while there is sound.",
        [88, 70, 56],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[],
        |sr| Box::new(Retro { cuts: Default::default(), dirt: Default::default(), line: std::array::from_fn(|_| Delay::new((sr * 0.05) as usize)), wow: Slow::new(1), flutter: Slow::new(2), held: [0.0; 2], count: 0.0, noise: Noise::new(12), pop: 0.0, follow: 0.0, hum: 0.0, hall: Hall::new(sr), level: Ramp::default() }),
    );

    /// What a machine does, all of it at the most.
    struct Machine {
        low: f64,
        high: f64,
        peak: (f64, f64),
        drive: f64,
        /// How much the speed swims and shakes, in milliseconds.
        wow: f64,
        flutter: f64,
        /// The rate in hertz and the bits; 0 if it has none.
        rate: f64,
        bits: f64,
        hiss: f64,
        crackle: f64,
        hum: f64,
        mono: f64,
        room: f64,
    }

    const NONE: Machine = Machine { low: 20.0, high: 20000.0, peak: (1000.0, 0.0), drive: 0.0, wow: 0.0, flutter: 0.0, rate: 0.0, bits: 0.0, hiss: 0.0, crackle: 0.0, hum: 0.0, mono: 0.0, room: 0.0 };
    const MACHINES: [Machine; 16] = [
        Machine { low: 60.0, high: 8000.0, peak: (100.0, 4.0), drive: 9.0, wow: 1.6, flutter: 0.12, hiss: 1.0, mono: 0.3, ..NONE },
        Machine { low: 40.0, high: 12000.0, peak: (2500.0, 2.0), drive: 4.0, wow: 1.2, hiss: 0.25, crackle: 0.7, mono: 0.4, ..NONE },
        Machine { low: 250.0, high: 4500.0, peak: (1800.0, 9.0), drive: 12.0, wow: 2.5, hiss: 1.4, crackle: 1.6, mono: 1.0, ..NONE },
        Machine { low: 300.0, high: 4800.0, peak: (1600.0, 8.0), drive: 14.0, hiss: 0.8, hum: 0.3, mono: 1.0, ..NONE },
        Machine { low: 400.0, high: 3200.0, peak: (1900.0, 12.0), drive: 18.0, rate: 8000.0, bits: 8.0, hiss: 0.4, mono: 1.0, ..NONE },
        Machine { low: 30.0, high: 11000.0, peak: (120.0, 3.0), drive: 6.0, rate: 26000.0, bits: 12.0, hiss: 0.1, ..NONE },
        Machine { low: 80.0, high: 9000.0, drive: 8.0, rate: 11000.0, bits: 4.5, mono: 1.0, ..NONE },
        Machine { low: 500.0, high: 6000.0, peak: (3000.0, 12.0), drive: 20.0, rate: 14000.0, bits: 7.0, mono: 1.0, ..NONE },
        Machine { low: 120.0, high: 6500.0, peak: (350.0, 5.0), drive: 15.0, hum: 1.0, hiss: 0.3, mono: 1.0, room: 0.15, ..NONE },
        Machine { low: 350.0, high: 3600.0, peak: (1200.0, 7.0), drive: 22.0, wow: 4.0, flutter: 0.35, hiss: 1.6, mono: 1.0, ..NONE },
        Machine { low: 300.0, high: 7000.0, peak: (2600.0, 9.0), drive: 10.0, rate: 16000.0, bits: 9.0, hiss: 0.7, room: 0.5, ..NONE },
        Machine { low: 20.0, high: 700.0, peak: (350.0, 7.0), wow: 5.0, room: 0.7, mono: 0.5, ..NONE },
        Machine { low: 40.0, high: 420.0, peak: (110.0, 8.0), room: 0.5, mono: 0.8, ..NONE },
        Machine { low: 70.0, high: 7000.0, peak: (3000.0, 4.0), drive: 8.0, wow: 2.5, flutter: 0.3, hiss: 0.9, hum: 0.4, mono: 0.6, ..NONE },
        Machine { low: 200.0, high: 7000.0, peak: (900.0, 14.0), drive: 34.0, mono: 1.0, ..NONE },
        Machine { low: 70.0, high: 20000.0, peak: (5500.0, 10.0), drive: 9.0, ..NONE },
    ];

    struct Retro {
        /// Low cut twice, high cut twice, peak.
        cuts: [[BiquadState; 5]; 2],
        dirt: [Smooth; 2],
        line: [Delay; 2],
        wow: Slow,
        flutter: Slow,
        held: [f64; 2],
        count: f64,
        noise: Noise,
        pop: f64,
        follow: f64,
        hum: f64,
        hall: Hall,
        level: Ramp,
    }

    impl Processor for Retro {
        fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            let g = |i: P| p[i as usize];
            let m = &MACHINES[g(P::machine) as usize];
            let k = g(P::amount);
            let (l, r) = inputs.audio(0);
            let low = 20.0 * (m.low / 20.0).powf(k);
            let high = (20000.0 * (m.high / 20000.0).powf(k.powf(0.6))).min(cx.sr * 0.45);
            let filters = [
                Biquad::highpass(low, 0.54, cx.sr),
                Biquad::highpass(low, 1.3, cx.sr),
                Biquad::lowpass(high, 0.54, cx.sr),
                Biquad::lowpass(high, 1.3, cx.sr),
                Biquad::peak(m.peak.0, 1.2, m.peak.1 * k, cx.sr),
            ];
            let drive = db(m.drive * k + g(P::gain));
            let makeup = db(-(m.drive * k + g(P::gain).max(0.0)) * 0.55);
            let hold = if m.rate > 0.0 { cx.sr / (cx.sr * (m.rate / cx.sr).powf(k)) } else { 1.0 };
            let bits = if m.bits > 0.0 { 2f64.powf(16.0 + (m.bits - 16.0) * k - 1.0) } else { 0.0 };
            let ln_cosh = |x: f64| x.abs() + (-2.0 * x.abs()).exp().ln_1p() - std::f64::consts::LN_2;
            let (up, down) = (pole(0.01, cx.sr), pole(0.6, cx.sr));
            let mix = g(P::mix);
            let dirt = g(P::noise) * k;
            for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
                let x = [l[i], r[i]];
                let mid = (x[0] + x[1]) * 0.5;
                let loud = mid.abs();
                self.follow += (loud - self.follow) * if loud > self.follow { up } else { down };
                let sway = self.wow.tick(1, 0.55 / cx.sr) * m.wow + self.flutter.tick(6, 7.0 / cx.sr) * m.flutter * 2.0;
                let late = (1.0 + (m.wow + 2.0 * m.flutter) * k + sway * k) * 0.001 * cx.sr;
                self.count += 1.0;
                let take = self.count >= hold;
                if take {
                    self.count -= hold;
                }
                if self.noise.tick() > 1.0 - 0.0006 * m.crackle {
                    self.pop = self.noise.tick();
                }
                self.pop *= 0.8;
                self.hum = (self.hum + 50.0 / cx.sr).fract();
                let hum = ((self.hum * TAU).sin() + 0.5 * (self.hum * 3.0 * TAU).sin()) * m.hum * 0.02;
                // they are silent with silence, so that a song can end
                let alive = (self.follow * 60.0).min(1.0);
                let mut y = [0.0; 2];
                for s in 0..2 {
                    let mut z = x[s] + (mid - x[s]) * m.mono * k;
                    self.line[s].push(z);
                    if m.wow + m.flutter > 0.0 {
                        z = self.line[s].read_smooth(late);
                    }
                    let noise = (self.noise.tick() * m.hiss * 0.012 + self.pop * m.crackle * 0.12 + hum) * dirt * alive;
                    z += noise;
                    if drive > 1.001 {
                        z = self.dirt[s].tick(z * drive, f64::tanh, ln_cosh) * makeup;
                    } else {
                        z *= drive;
                    }
                    if take {
                        self.held[s] = if bits > 0.0 { (z * bits).round() / bits } else { z };
                    }
                    z = self.held[s];
                    for (filter, state) in filters.iter().zip(&mut self.cuts[s]) {
                        z = filter.tick(state, z);
                    }
                    y[s] = z;
                }
                if m.room > 0.0 {
                    let wet = self.hall.tick(y, 0.3);
                    y = [y[0] + wet[0] * m.room * k, y[1] + wet[1] * m.room * k];
                }
                (out[0].l[i], out[0].r[i]) = (x[0] * (1.0 - mix) + y[0] * level * mix, x[1] * (1.0 - mix) + y[1] * level * mix);
            }
        }
    }
}

//! Small things that go between others.

use super::voices::{SLOW, SYNCS, rate, steps};
use crate::catalog::{Param, Place, Port, Preset, Spec, Track, audio, choice, cv, lin, log, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::f64::consts::TAU;

const SWITCH: &[&str] = &["off", "on"];

/// What all of them share.
const fn spec(kind: &'static str, title: &'static str, about: &'static str, color: [u8; 3], params: &'static [Param], ports: (&'static [Port], &'static [Port]), presets: &'static [Preset], build: fn(f64) -> Box<dyn Processor>) -> Spec {
    Spec { kind, title, about, color, params, inputs: ports.0, outputs: ports.1, track: Track::None, place: Place::Rack, buses: 0, presets, sampler: false, zones: 0, latency: |_| 0, plugin: None, build }
}

pub mod gain {
    use super::*;

    crate::params! {
        gain: lin("Gain", "Main", -60.0, 18.0, 0.0, "dB"),
        aux: lin("Aux", "Main", -60.0, 18.0, 0.0, "dB"),
        fade: lin("Crossfade", "Main", 0.0, 1.0, 0.5, ""),
        mode: choice("Mode", "Main", &["mix", "crossfade"], 0),
        width: lin("Width", "Out", 0.0, 2.0, 1.0, ""),
        pan: lin("Pan", "Out", -1.0, 1.0, 0.0, ""),
        left: choice("Invert L", "Out", SWITCH, 0),
        right: choice("Invert R", "Out", SWITCH, 0),
        swap: choice("Swap", "Out", SWITCH, 0),
        split: lin("To split", "Out", 0.0, 1.0, 0.0, ""),
        mute: choice("Mute", "Out", SWITCH, 0),
    }
    static PORTS: (&[Port], &[Port]) = (&[audio("in"), audio("aux"), cv("gain_cv"), cv("fade_cv"), cv("pan_cv")], &[audio("out"), audio("split")]);

    pub static SPEC: Spec = spec(
        "gain",
        "Gain Tool",
        "Gain, a mix or a crossfade of two sounds (`in` and `aux`), width, pan and polarity. `split` sends a part of the result to the other output, and the rest stays in the first one. -60 dB is silence.",
        [66, 72, 78],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[],
        |_| Box::new(Gain::default()),
    );

    #[derive(Default)]
    struct Gain {
        ramps: [Ramp; 6],
    }

    impl Processor for Gain {
        fn process(&mut self, _: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            let g = |i: P| p[i as usize];
            let fade = (g(P::fade) + inputs.cv(3)).clamp(0.0, 1.0) * std::f64::consts::FRAC_PI_2;
            let (a, b) = if g(P::mode) > 0.5 { (fade.cos(), fade.sin()) } else { (1.0, 1.0) };
            let on = if g(P::mute) > 0.5 { 0.0 } else { 1.0 };
            let pan = (g(P::pan) + inputs.cv(4)).clamp(-1.0, 1.0);
            let targets = [
                db(g(P::gain)) * a * on * (1.0 + inputs.cv(2)).max(0.0),
                db(g(P::aux)) * b * on,
                g(P::width),
                (1.0 - pan).min(1.0) * if g(P::left) > 0.5 { -1.0 } else { 1.0 },
                (1.0 + pan).min(1.0) * if g(P::right) > 0.5 { -1.0 } else { 1.0 },
                g(P::split),
            ];
            let mut it = 0;
            let mut ramps = self.ramps.each_mut().map(|r| {
                it += 1;
                r.to(targets[it - 1], BLOCK)
            });
            let (l, r) = inputs.audio(0);
            let (l2, r2) = inputs.audio(1);
            for i in 0..BLOCK {
                let [gain, aux, width, left, right, split] = ramps.each_mut().map(|r| r.next().unwrap_or(0.0));
                let (x, y) = (l[i] * gain + l2[i] * aux, r[i] * gain + r2[i] * aux);
                let (mid, side) = ((x + y) * 0.5, (x - y) * 0.5 * width);
                let (x, y) = if g(P::swap) > 0.5 { (mid - side, mid + side) } else { (mid + side, mid - side) };
                (out[0].l[i], out[0].r[i]) = (x * left * (1.0 - split), y * right * (1.0 - split));
                (out[1].l[i], out[1].r[i]) = (x * left * split, y * right * split);
            }
        }
    }
}

pub mod pump {
    use super::*;

    crate::params! {
        mode: choice("Mode", "Pump", &["with the song", "when it hears a hit"], 0),
        time: choice("Every", "Pump", SYNCS, 9),
        amount: lin("Amount", "Pump", 0.0, 1.0, 0.8, ""),
        attack: lin("Attack", "Curve", 0.0, 0.5, 0.01, ""),
        hold: lin("Hold", "Curve", 0.0, 0.9, 0.08, ""),
        release: lin("Release", "Curve", 0.01, 1.0, 0.6, ""),
        bend: lin("Shape", "Curve", -1.0, 1.0, 0.2, ""),
        slide: lin("Slide", "Curve", -0.5, 0.5, 0.0, ""),
        threshold: lin("Threshold", "Hears", -60.0, 0.0, -24.0, "dB"),
        listens: log("Under", "Hears", 40.0, 20000.0, 200.0, "Hz"),
        low: log("Only over", "Out", 20.0, 2000.0, 20.0, "Hz"),
    }
    static PORTS: (&[Port], &[Port]) = (&[audio("in"), audio("sidechain")], &[audio("out"), cv("curve")]);

    pub static SPEC: Spec = spec(
        "pump",
        "Pump",
        "Turns the sound down with a curve, as a compressor that hears the kick does: in time with the song, or each time that something hits in `sidechain`. The curve goes down in `attack`, stays for `hold` and comes back in `release`, all in parts of `time`. With `low` over 20 Hz what is under it does not move. `curve` gives the same movement to others.",
        [60, 80, 92],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[
            Preset { name: "Every beat", group: "Pump", params: "" },
            Preset { name: "Off beats", group: "Pump", params: "attack=0.02 hold=0.3 release=0.3 amount=1" },
            Preset { name: "Eighths", group: "Pump", params: "time=1/8 release=0.7 amount=0.6" },
            Preset { name: "Gate", group: "Pump", params: "time=1/8 attack=0 hold=0.5 release=0.02 amount=1 slide=0.5" },
            Preset { name: "Follows the kick", group: "Pump", params: "mode=when_it_hears_a_hit release=0.7" },
        ],
        |_| Box::new(Pump { at: 9.0, level: 0.0, low: 0.0, armed: true, splits: Default::default(), gain: 0.0 }),
    );

    struct Pump {
        /// In parts of the time, since the last hit.
        at: f64,
        level: f64,
        low: f64,
        armed: bool,
        splits: [Svf; 2],
        gain: f64,
    }

    /// How much it is down in a place of its curve.
    pub fn curve(at: f64, attack: f64, hold: f64, release: f64, bend: f64) -> f64 {
        if at < 0.0 {
            0.0
        } else if at < attack {
            at / attack
        } else if at < attack + hold {
            1.0
        } else {
            let x = ((at - attack - hold) / release).min(1.0);
            1.0 - x.powf((bend * 2.0).exp2())
        }
    }

    impl Processor for Pump {
        fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            let g = |i: P| p[i as usize];
            let long = steps(g(P::time)).max(0.5);
            let by = cx.per_sample.max(1.0 / (cx.step_seconds * cx.sr)) / long;
            let (l, r) = inputs.audio(0);
            let (kl, kr) = inputs.audio(1);
            let shape = |at: f64| curve(at, g(P::attack).max(1e-4), g(P::hold), g(P::release), g(P::bend));
            let coef = SvfCoef::new(g(P::low), 0.5, cx.sr);
            let under = 1.0 - (-TAU * g(P::listens) / cx.sr).exp();
            let whole = g(P::low) <= 20.5;
            let soft = pole(0.0012, cx.sr);
            for i in 0..BLOCK {
                self.low += ((kl[i] + kr[i]) * 0.5 - self.low) * under;
                self.level = self.low.abs().max(self.level * 0.9995);
                let down = if g(P::mode) < 0.5 {
                    let at = (cx.from + cx.per_sample * i as f64) / long - g(P::slide);
                    if cx.playing { shape(at.rem_euclid(1.0)) } else { 0.0 }
                } else {
                    self.at += by;
                    let hot = to_db(self.level) > g(P::threshold);
                    if hot && self.armed && self.low.abs() > self.level * 0.7 {
                        (self.at, self.armed) = (0.0, false);
                    }
                    // it is ready again when the last one has gone down
                    self.armed |= to_db(self.level) < g(P::threshold) - 4.0 || self.at > 0.9;
                    shape(self.at)
                };
                // it does not click, not even with an attack of nothing
                self.gain += (down - self.gain) * soft;
                let k = 1.0 - self.gain * g(P::amount);
                let y = [0, 1].map(|s| {
                    let x = [l[i], r[i]][s];
                    if whole {
                        return x * k;
                    }
                    let low = self.splits[s].tick(x, &coef).0;
                    low + (x - low) * k
                });
                (out[0].l[i], out[0].r[i]) = (y[0], y[1]);
                (out[1].l[i], out[1].r[i]) = (1.0 - k, 1.0 - k);
            }
        }
    }
}

pub mod blend {
    use super::*;

    crate::params! {
        a: lin("A", "Mix", -1.0, 1.0, 1.0, ""),
        b: lin("B", "Mix", -1.0, 1.0, 1.0, ""),
        c: lin("C", "Mix", -1.0, 1.0, 1.0, ""),
        d: lin("D", "Mix", -1.0, 1.0, 1.0, ""),
        offset: lin("Offset", "Out", -1.0, 1.0, 0.0, ""),
        lag: log("Lag", "Out", 0.0005, 5.0, 0.0005, "s"),
        steps: whole("Steps", "Out", 0.0, 24.0, 0.0, ""),
        shape: choice("Shape", "Out", &["as it is", "only up", "folded", "squared"], 0),
    }
    static PORTS: (&[Port], &[Port]) = (&[cv("a"), cv("b"), cv("c"), cv("d")], &[cv("out"), cv("inverted")]);

    pub static SPEC: Spec = spec(
        "blend",
        "CV Mixer",
        "Joins up to four control signals, each one with its amount (less than 0 turns it over), and changes the result: an offset, a lag that makes it slow, steps, or a shape. The second output is the same upside down. To split a signal nothing is needed: an output can have many cables.",
        [84, 66, 120],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[],
        |_| Box::new(Blend(0.0)),
    );

    struct Blend(f64);

    impl Processor for Blend {
        fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            let g = |i: P| p[i as usize];
            let mut x = g(P::offset) + (0..4).map(|i| inputs.cv(i) * p[i]).sum::<f64>();
            x = match g(P::shape) as usize {
                0 => x,
                1 => x.max(0.0),
                2 => x.abs(),
                _ => x * x.abs(),
            };
            let steps = g(P::steps);
            if steps > 0.0 {
                x = (x * steps).round() / steps;
            }
            self.0 += (x - self.0) * (1.0 - (-(BLOCK as f64) / (g(P::lag) * cx.sr)).exp());
            for (out, k) in out.iter_mut().zip([1.0, -1.0]) {
                out.l.fill(self.0 * k);
                out.r.fill(self.0 * k);
            }
        }
    }
}

pub mod curve {
    use super::*;

    macro_rules! steps_of {
        ($k:literal, $group:literal, $($n:literal)*) => {
            [$(lin($n, $group, -1.0, 1.0, 0.0, "").key(concat!($k, $n))),*]
        };
    }
    pub const STEPS: usize = 16;
    const REST: [Param; 7] = [
        choice("On", "Pattern", SWITCH, 1).key("on"),
        choice("Step", "Pattern", SYNCS, 3).key("rate"),
        whole("Length", "Pattern", 1.0, 16.0, 16.0, "").key("length"),
        lin("Smooth", "Pattern", 0.0, 1.0, 0.0, "").key("smooth"),
        choice("Goes", "Pattern", &["forward", "backward", "back and forth", "random"], 0).key("way"),
        lin("Depth A", "Pattern", 0.0, 1.0, 1.0, "").key("depth_a"),
        lin("Depth B", "Pattern", 0.0, 1.0, 1.0, "").key("depth_b"),
    ];
    static PARAMS: &[Param] = &{
        let a = steps_of!("a", "Curve A", "1" "2" "3" "4" "5" "6" "7" "8" "9" "10" "11" "12" "13" "14" "15" "16");
        let b = steps_of!("b", "Curve B", "1" "2" "3" "4" "5" "6" "7" "8" "9" "10" "11" "12" "13" "14" "15" "16");
        let mut all = [REST[0]; 2 * STEPS + REST.len()];
        let mut i = 0;
        while i < STEPS {
            (all[i], all[STEPS + i]) = (a[i], b[i]);
            i += 1;
        }
        i = 0;
        while i < REST.len() {
            all[2 * STEPS + i] = REST[i];
            i += 1;
        }
        all
    };
    static PORTS: (&[Port], &[Port]) = (&[], &[cv("a"), cv("b"), cv("gate")]);

    pub static SPEC: Spec = spec(
        "curve",
        "Step Curves",
        "Two patterns of up to 16 steps for the CV inputs, in time with the song: `a1` to `a16` and `b1` to `b16`, from -1 to 1. `smooth` slides from one step to the next. `gate` is 1 in the first half of the steps where A is not 0. For notes in steps there is the player `steps`.",
        [84, 66, 120],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[
            Preset { name: "Stairs", group: "Curves", params: "a1=0 a2=0.25 a3=0.5 a4=0.75 a5=1 a6=0.75 a7=0.5 a8=0.25 length=8" },
            Preset { name: "Dotted", group: "Curves", params: "a1=1 a4=1 a7=1 a9=1 a12=1 a15=1 b1=0.5 b5=-0.5 b9=0.5 b13=-0.5" },
        ],
        |_| Box::new(Curve { step: 0, now: [0.0; 3] }),
    );

    struct Curve {
        step: usize,
        now: [f64; 3],
    }

    impl Processor for Curve {
        fn process(&mut self, cx: &Context, p: &[f64], _: &Inputs, out: &mut [Signal]) {
            let g = |i: usize| p[2 * STEPS + i];
            let long = steps(g(1)).max(0.5);
            let n = g(2) as i64;
            let at = cx.from / long;
            let k = at.floor() as i64;
            let step = match g(4) as usize {
                0 => k.rem_euclid(n),
                1 => n - 1 - k.rem_euclid(n),
                2 => {
                    let turn = k.rem_euclid((2 * n - 2).max(1));
                    if turn < n { turn } else { 2 * n - 2 - turn }
                }
                _ => {
                    let mut dice = Noise::new((k as u32).wrapping_mul(7919) | 1);
                    dice.tick();
                    ((dice.tick() * 0.5 + 0.5) * n as f64) as i64 % n
                }
            } as usize;
            self.step = step;
            let on = g(0) > 0.5 && cx.playing;
            let gate = if on && p[step] != 0.0 && at.rem_euclid(1.0) < 0.5 { 1.0 } else { 0.0 };
            let slow = 1.0 - (-(BLOCK as f64) / (cx.sr * (0.0005 + g(3) * long * cx.step_seconds * 0.5))).exp();
            let targets = if on { [p[step] * g(5), p[STEPS + step] * g(6), gate] } else { [self.now[0], self.now[1], 0.0] };
            for (i, out) in out.iter_mut().enumerate() {
                self.now[i] += (targets[i] - self.now[i]) * if i < 2 { slow } else { 1.0 };
                out.l.fill(self.now[i]);
                out.r.fill(self.now[i]);
            }
        }

        fn tell(&self, said: &mut [f64; SAID]) {
            said[0] = self.step as f64 + 1.0;
        }
    }
}

pub mod twins {
    use super::*;

    crate::params! {
        wave1: choice("Wave", "LFO 1", SLOW, 0),
        sync1: choice("Sync", "LFO 1", SYNCS, 9),
        rate1: log("Rate", "LFO 1", 0.02, 100.0, 1.0, "Hz"),
        level1: lin("Level", "LFO 1", 0.0, 1.0, 0.5, ""),
        phase1: lin("Phase", "LFO 1", 0.0, 1.0, 0.0, ""),
        shuffle1: lin("Shuffle", "LFO 1", 0.5, 0.75, 0.5, ""),
        lag1: log("Lag", "LFO 1", 0.001, 2.0, 0.001, "s"),
        wave2: choice("Wave", "LFO 2", SLOW, 1),
        sync2: choice("Sync", "LFO 2", SYNCS, 0),
        rate2: log("Rate", "LFO 2", 0.02, 100.0, 0.3, "Hz"),
        level2: lin("Level", "LFO 2", 0.0, 1.0, 0.5, ""),
        phase2: lin("Phase", "LFO 2", 0.0, 1.0, 0.0, ""),
        shuffle2: lin("Shuffle", "LFO 2", 0.5, 0.75, 0.5, ""),
        lag2: log("Lag", "LFO 2", 0.001, 2.0, 0.001, "s"),
        to_rate: lin("To rate 1", "2 moves 1", -4.0, 4.0, 0.0, "oct"),
        to_level: lin("To level 1", "2 moves 1", -1.0, 1.0, 0.0, ""),
        restart: choice("Restarts it", "2 moves 1", SWITCH, 0),
        attack: log("Attack", "Envelope", 0.001, 3.0, 0.01, "s"),
        release: log("Release", "Envelope", 0.001, 10.0, 0.5, "s"),
        by: choice("Started by", "Envelope", &["the gate", "LFO 2"], 0),
        e_rate1: lin("Rate 1", "Envelope", -4.0, 4.0, 0.0, "oct"),
        e_level1: lin("Level 1", "Envelope", -1.0, 1.0, 0.0, ""),
        e_rate2: lin("Rate 2", "Envelope", -4.0, 4.0, 0.0, "oct"),
        e_level2: lin("Level 2", "Envelope", -1.0, 1.0, 0.0, ""),
    }
    static PORTS: (&[Port], &[Port]) = (&[cv("gate"), cv("rate_cv"), cv("level_cv")], &[cv("lfo1"), cv("lfo2"), cv("envelope"), cv("both")]);

    pub static SPEC: Spec = spec(
        "twolfo",
        "Dual LFO",
        "Two LFOs and an envelope that can move each other: the second one changes the rate and the level of the first, or restarts it, and the envelope both of them. A gate over 0.1 in its input starts the envelope, or each turn of LFO 2 does.",
        [84, 66, 120],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[],
        |_| Box::new(Twins { phases: [0.0; 2], cycles: [0; 2], random: [0.0; 4], noise: Noise::new(3), env: 0.0, rising: false, gate: false, held: [0.0; 2] }),
    );

    struct Twins {
        phases: [f64; 2],
        cycles: [u64; 2],
        /// The last throw and the next one of each LFO.
        random: [f64; 4],
        noise: Noise,
        env: f64,
        rising: bool,
        gate: bool,
        held: [f64; 2],
    }

    impl Processor for Twins {
        fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            let g = |i: P| p[i as usize];
            let block = BLOCK as f64 / cx.sr;
            let gate = inputs.cv(0) > 0.1;
            if g(P::by) < 0.5 && gate && !self.gate {
                self.rising = true;
            }
            self.gate = gate;
            if self.rising {
                self.env += block / g(P::attack);
                if self.env >= 1.0 {
                    self.env = 1.0;
                    self.rising = false;
                }
            } else if !(gate && g(P::by) < 0.5) {
                self.env *= (-4.0 * block / g(P::release)).exp();
            }
            let each = P::wave2 as usize;
            let mut values = [0.0; 2];
            for i in [1, 0] {
                let q = &p[i * each..][..each];
                let other = if i == 0 { values[1] } else { 0.0 };
                let faster = self.env * p[P::e_rate1 as usize + 2 * i] + if i == 0 { other * g(P::to_rate) + inputs.cv(1) * 4.0 } else { 0.0 };
                let old = self.phases[i];
                let still = faster == 0.0 && g(P::restart) < 0.5;
                if q[1] > 0.5 && cx.playing && still {
                    // in its place of the song
                    let at = cx.from / steps(q[1]);
                    (self.phases[i], self.cycles[i]) = (at.rem_euclid(1.0), at.floor() as i64 as u64);
                } else {
                    self.phases[i] += (rate(q[1], q[2], cx) * faster.exp2() * block).min(0.9);
                    if self.phases[i] >= 1.0 {
                        self.phases[i] -= 1.0;
                        self.cycles[i] = self.cycles[i].wrapping_add(1);
                    }
                }
                if self.phases[i] < old {
                    self.random[i * 2] = self.random[i * 2 + 1];
                    self.random[i * 2 + 1] = self.noise.tick();
                    if i == 1 {
                        self.rising |= g(P::by) > 0.5;
                        if g(P::restart) > 0.5 {
                            self.phases[0] = 0.0;
                        }
                    }
                }
                // of two turns the first is longer
                let pair = (self.phases[i] + (self.cycles[i] % 2) as f64) / 2.0;
                let long = q[5];
                let x = if pair < long { pair / long } else { (pair - long) / (1.0 - long) };
                let x = (x + q[4]).fract();
                let y = match q[0] as usize {
                    0 => 1.0 - 4.0 * ((x + 0.25).fract() - 0.5).abs(),
                    1 => (x * TAU).sin(),
                    2 => 2.0 * x - 1.0,
                    3 => 1.0 - 2.0 * x,
                    4 => if x < 0.5 { 1.0 } else { -1.0 },
                    5 => self.random[i * 2 + 1],
                    _ => {
                        let t = 0.5 - 0.5 * (x * std::f64::consts::PI).cos();
                        self.random[i * 2] * (1.0 - t) + self.random[i * 2 + 1] * t
                    }
                };
                let level = q[3] + self.env * p[P::e_level1 as usize + 2 * i] + if i == 0 { other * g(P::to_level) + inputs.cv(2) } else { 0.0 };
                let y = y * level.clamp(0.0, 1.0);
                self.held[i] += (y - self.held[i]) * (1.0 - (-block / q[6]).exp());
                values[i] = self.held[i];
            }
            for (out, x) in out.iter_mut().zip([values[0], values[1], self.env, values[0] + values[1]]) {
                out.l.fill(x);
                out.r.fill(x);
            }
        }
    }
}

pub mod big_mixer {
    use super::*;

    const CHANNELS: usize = 14;
    const EACH: usize = 8;

    macro_rules! channels {
        ($($n:literal)*) => {
            [$([
                lin("Level", concat!("Ch ", $n), -60.0, 6.0, -6.0, "dB").key(concat!("level", $n)),
                lin("Pan", concat!("Ch ", $n), -1.0, 1.0, 0.0, "").key(concat!("pan", $n)),
                lin("Treble", concat!("Ch ", $n), -15.0, 15.0, 0.0, "dB").key(concat!("treble", $n)),
                lin("Bass", concat!("Ch ", $n), -15.0, 15.0, 0.0, "dB").key(concat!("bass", $n)),
                lin("Aux 1", concat!("Ch ", $n), -60.0, 6.0, -60.0, "dB").key(concat!("aux1_", $n)),
                lin("Aux 2", concat!("Ch ", $n), -60.0, 6.0, -60.0, "dB").key(concat!("aux2_", $n)),
                choice("Mute", concat!("Ch ", $n), SWITCH, 0).key(concat!("mute", $n)),
                choice("Solo", concat!("Ch ", $n), SWITCH, 0).key(concat!("solo", $n)),
            ]),*]
        };
    }
    static PARAMS: &[Param] = &{
        let channels: [[Param; EACH]; CHANNELS] = channels!("1" "2" "3" "4" "5" "6" "7" "8" "9" "10" "11" "12" "13" "14");
        let mut all = [lin("Master", "Master", -60.0, 6.0, 0.0, "dB").key("master"); CHANNELS * EACH + 1];
        let mut i = 0;
        while i < CHANNELS * EACH {
            all[i] = channels[i / EACH][i % EACH];
            i += 1;
        }
        all
    };
    static PORTS: (&[Port], &[Port]) = (
        &[audio("in1"), audio("in2"), audio("in3"), audio("in4"), audio("in5"), audio("in6"), audio("in7"), audio("in8"), audio("in9"), audio("in10"), audio("in11"), audio("in12"), audio("in13"), audio("in14"), audio("return1"), audio("return2")],
        &[audio("out"), audio("aux1"), audio("aux2")],
    );

    pub static SPEC: Spec = spec(
        "mixer14",
        "Mixer 14:2",
        "Fourteen channels with bass, treble and two sends, to join many sounds before a single channel of the desk. The song is mixed in the desk, with `channel`, not here. -60 dB is silence.",
        [74, 84, 98],
        PARAMS,
        (PORTS.0, PORTS.1),
        &[],
        |_| Box::new(Mixer::default()),
    );

    #[derive(Default)]
    struct Mixer {
        gains: [[Ramp; 4]; CHANNELS],
        tones: [[[BiquadState; 2]; 2]; CHANNELS],
        master: Ramp,
    }

    impl Processor for Mixer {
        fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
            for out in out.iter_mut() {
                out.l.fill(0.0);
                out.r.fill(0.0);
            }
            let soloing = (0..CHANNELS).any(|c| p[c * EACH + 7] > 0.5);
            for c in 0..CHANNELS {
                if inputs.get(c).is_none() {
                    continue;
                }
                let q = &p[c * EACH..][..EACH];
                let (l, r) = inputs.audio(c);
                let on = q[6] < 0.5 && (!soloing || q[7] > 0.5);
                let level = if on && q[0] > -59.9 { db(q[0]) } else { 0.0 };
                let sends = [4, 5].map(|i| if q[i] > -59.9 { db(q[i]) } else { 0.0 });
                let shelves = [Biquad::shelf(-1.0, 8000.0, q[2], cx.sr), Biquad::shelf(1.0, 120.0, q[3], cx.sr)];
                let flat = q[2] == 0.0 && q[3] == 0.0;
                let [a, b, s1, s2] = &mut self.gains[c];
                let gains = a.to(level * (1.0 - q[1]).min(1.0), BLOCK).zip(b.to(level * (1.0 + q[1]).min(1.0), BLOCK));
                let sends = s1.to(sends[0], BLOCK).zip(s2.to(sends[1], BLOCK));
                for (i, ((a, b), (s1, s2))) in gains.zip(sends).enumerate() {
                    let mut x = [l[i], r[i]];
                    if !flat {
                        for (x, states) in x.iter_mut().zip(&mut self.tones[c]) {
                            for (shelf, state) in shelves.iter().zip(states) {
                                *x = shelf.tick(state, *x);
                            }
                        }
                    }
                    let x = [x[0] * a, x[1] * b];
                    for (out, k) in out.iter_mut().zip([1.0, s1, s2]) {
                        out.l[i] += x[0] * k;
                        out.r[i] += x[1] * k;
                    }
                }
            }
            for back in [CHANNELS, CHANNELS + 1] {
                let (l, r) = inputs.audio(back);
                for i in 0..BLOCK {
                    out[0].l[i] += l[i];
                    out[0].r[i] += r[i];
                }
            }
            for (i, level) in self.master.to(db(p[CHANNELS * EACH]), BLOCK).enumerate() {
                out[0].l[i] *= level;
                out[0].r[i] *= level;
            }
        }
    }
}

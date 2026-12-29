use super::voices::{SLOW, SYNCS, Slow, rate, steps};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const SWITCH: &[&str] = &["off", "on"];

crate::params! {
    mode: choice("Mode", "Echo", &["normal", "when triggered", "roll"], 0),
    trigger: choice("Trigger", "Echo", SWITCH, 0),
    roll: lin("Roll", "Echo", 0.0, 1.0, 0.0, ""),
    freeze: choice("Freeze", "Echo", SWITCH, 0),
    time: choice("Time", "Delay", SYNCS, 8),
    free: log("Free time", "Delay", 0.001, 2.0, 0.35, "s"),
    offset: lin("Right side", "Delay", 0.5, 2.0, 1.0, "x"),
    pitch: choice("On change", "Delay", &["bends the pitch", "jumps"], 0),
    ping: choice("Ping pong", "Delay", SWITCH, 0),
    turned: choice("Backwards", "Repeats", SWITCH, 0),
    climb: lin("Pitch", "Repeats", -12.0, 12.0, 0.0, "st"),
    back: lin("Feedback", "Repeats", 0.0, 1.1, 0.45, ""),
    apart: lin("Right side", "Repeats", 0.0, 1.0, 1.0, "x"),
    diffuse: lin("Diffusion", "Repeats", 0.0, 1.0, 0.0, ""),
    spread: lin("Diffuse size", "Repeats", 0.0, 1.0, 0.4, ""),
    dirt: choice("Color", "Color", &["clean", "tape", "tube", "bits", "buckets", "first digital"], 0),
    drive: lin("Drive", "Color", 0.0, 24.0, 6.0, "dB"),
    filter: choice("Filter", "Color", &["off", "lowpass", "bandpass", "highpass"], 1),
    freq: log("Freq", "Color", 40.0, 16000.0, 4500.0, "Hz"),
    reso: lin("Reso", "Color", 0.0, 1.0, 0.1, ""),
    wave: choice("Wave", "Movement", SLOW, 1),
    speed: log("Rate", "Movement", 0.02, 20.0, 0.4, "Hz"),
    to_time: lin("To time", "Movement", 0.0, 1.0, 0.0, ""),
    to_freq: lin("To freq", "Movement", 0.0, 4.0, 0.0, "oct"),
    env_freq: lin("Level to freq", "Movement", -4.0, 4.0, 0.0, "oct"),
    wobble: lin("Wobble", "Movement", 0.0, 1.0, 0.0, ""),
    duck: lin("Duck", "Output", 0.0, 24.0, 0.0, "dB"),
    duck_time: log("Duck back", "Output", 0.02, 2.0, 0.25, "s"),
    width: lin("Width", "Output", 0.0, 1.5, 1.0, ""),
    level: lin("Echo level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.35, ""),
}

pub static SPEC: Spec = Spec {
    kind: "echo",
    title: "Echo Machine",
    about: "An echo to play with: two sides with their own time, diffusion that turns the repeats into a cloud, color (tape, a valve, few bits, a chain of buckets or the first digital ones), a filter, `climb` that moves the pitch of each repeat, and movement inside the loop, and ducking. `turned` gives the pieces backwards. In `when triggered` only what comes in while `trigger` is on gets repeated. In `roll`, the knob `roll` goes from the sound as it is to only its last piece, repeated for ever: automate it. `freeze` keeps what there is. What goes out by `send` and comes back by `return` makes its repeats pass through other effects.",
    color: [40, 74, 80],
    params: PARAMS,
    inputs: &[audio("in"), audio("return"), cv("time_cv"), cv("freq_cv")],
    outputs: &[audio("out"), audio("send")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Dotted and dark", group: "Echo", params: "" },
        Preset { name: "Dub", group: "Echo", params: "time=1/4. back=0.75 dirt=tape drive=12 filter=bandpass freq=1200 reso=0.3 to_time=0.15 mix=0.45" },
        Preset { name: "Cloud", group: "Echo", params: "diffuse=0.85 spread=0.8 back=0.65 freq=7000 to_time=0.1 mix=0.4" },
        Preset { name: "Behind the voice", group: "Echo", params: "time=1/8 back=0.3 duck=14 filter=bandpass freq=1500 mix=0.35" },
        Preset { name: "Crossed", group: "Echo", params: "time=1/8. ping=on offset=0.6667 back=0.5" },
        Preset { name: "Buckets", group: "Old", params: "time=1/8. dirt=buckets drive=8 back=0.55 freq=6000 to_time=0.12 speed=0.6 mix=0.4" },
        Preset { name: "The first digital one", group: "Old", params: "time=1/8 dirt=first_digital drive=3 back=0.5 freq=6500 mix=0.35" },
        Preset { name: "Worn tape", group: "Old", params: "time=1/4 dirt=tape drive=10 back=0.6 freq=2800 wobble=0.6 diffuse=0.15 mix=0.4" },
        Preset { name: "The other way round", group: "Strange", params: "time=1/4 turned=on back=0.35 freq=8000 diffuse=0.3 mix=0.5" },
        Preset { name: "Up to the roof", group: "Strange", params: "time=1/8 climb=12 back=0.65 freq=9000 diffuse=0.5 mix=0.35" },
        Preset { name: "Sinking", group: "Strange", params: "time=1/8. climb=-1 back=0.75 dirt=buckets freq=5000 mix=0.4" },
        Preset { name: "Roll in eighths", group: "Playing", params: "mode=roll time=1/16 filter=off mix=1" },
        Preset { name: "Never ends", group: "Playing", params: "back=1.05 dirt=tube drive=9 wobble=0.5 env_freq=1 freq=1500 reso=0.4" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| {
        Box::new(Echo {
            lines: std::array::from_fn(|_| Delay::new((sr * 4.2) as usize)),
            times: [0.0; 2],
            blend: 1.0,
            old: [0.0; 2],
            clouds: std::array::from_fn(|_| std::array::from_fn(|_| Delay::new((sr * 0.09) as usize))),
            turned: 0.0,
            climb: std::array::from_fn(|_| Delay::new((sr * 0.08) as usize)),
            hand: 0.0,
            leak: Default::default(),
            held: [0.0; 2],
            clock: 0.0,
            filters: Default::default(),
            still: Default::default(),
            slow: Slow::new(3),
            drift: Slow::new(8),
            follow: 0.0,
            down: 0.0,
            open: 0.0,
            keep: 0.0,
            last: [0.0; 2],
            level: Ramp::default(),
        })
    },
};

struct Echo {
    lines: [Delay; 2],
    times: [f64; 2],
    /// From the old time to the new one, when it jumps.
    blend: f64,
    old: [f64; 2],
    clouds: [[Delay; 4]; 2],
    filters: [Svf; 2],
    still: [Still; 2],
    /// Where in the piece that is read backwards.
    turned: f64,
    /// For the pitch of the repeats, and the hands that read it.
    climb: [Delay; 2],
    hand: f64,
    /// The chain of buckets, and what the first converters hold.
    leak: [[f64; 2]; 2],
    held: [f64; 2],
    clock: f64,
    slow: Slow,
    drift: Slow,
    follow: f64,
    down: f64,
    /// How much comes in, and how much it repeats itself without fading.
    open: f64,
    keep: f64,
    last: [f64; 2],
    level: Ramp,
}

impl Processor for Echo {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (l, r) = inputs.audio(0);
        let through = inputs.get(1).is_some();
        let (bl, br) = inputs.audio(1);
        let base = if steps(g(P::time)) > 0.0 { cx.sr / rate(g(P::time), 1.0, cx) } else { g(P::free) * cx.sr } * inputs.cv(2).exp2();
        let mode = g(P::mode) as usize;
        let ratio = if mode == 2 { 1.0 } else { g(P::offset) };
        let goal = [base, base * ratio].map(|t| t.clamp(cx.sr * 0.001, cx.sr * 4.0));
        if self.times[0] == 0.0 {
            self.times = goal;
        }
        let jumps = g(P::pitch) > 0.5 || mode == 2;
        if jumps && goal != self.times && self.blend >= 1.0 {
            (self.old, self.times, self.blend) = (self.times, goal, 0.0);
        }
        let roll = if mode == 2 { g(P::roll) } else { 0.0 };
        let freeze = g(P::freeze) > 0.5;
        let open = match mode {
            _ if freeze => 0.0,
            1 => g(P::trigger),
            2 => 1.0 - (roll * 2.0 - 1.0).max(0.0),
            _ => 1.0,
        };
        let keep = if freeze || mode == 2 && roll > 0.5 { 1.0 } else { 0.0 };
        let quick = pole(0.003, cx.sr);
        let lfo = self.slow.tick(g(P::wave) as usize, g(P::speed) * BLOCK as f64 / cx.sr);
        let wobble = self.drift.tick(6, 3.1 * BLOCK as f64 / cx.sr) * g(P::wobble) * 0.0012 * cx.sr;
        let sway = lfo * g(P::to_time).powi(2) * 0.012 * cx.sr;
        let octaves = lfo * g(P::to_freq) + self.follow.min(1.0) * g(P::env_freq) + inputs.cv(3) * 4.0;
        let coef = SvfCoef::new((g(P::freq) * octaves.exp2()).clamp(30.0, 18000.0), 0.6 * 14f64.powf(g(P::reso)), cx.sr);
        let kind = g(P::filter) as usize;
        let drive = db(g(P::drive));
        let color = g(P::dirt) as usize;
        let turned = g(P::turned) > 0.5 && mode < 2;
        let climb = g(P::climb);
        let (climbs, window) = (climb.abs() > 0.01, 0.055 * cx.sr);
        let hand = ((climb / 12.0).exp2() - 1.0) / window;
        // the same buckets for a longer time go slower, and hear less
        let leak = pole(1.0 / (std::f64::consts::TAU * (2600.0 / (base / cx.sr)).clamp(2200.0, 9000.0)), cx.sr);
        let clock = 16_000.0 / cx.sr;
        let diffuse = g(P::diffuse) * 0.72;
        let cloud: [f64; 4] = [0.0137, 0.0229, 0.0411, 0.0673].map(|t| t * (0.15 + g(P::spread)) * cx.sr);
        let (up, down, duck_up, duck_down) = (pole(0.005, cx.sr), pole(0.15, cx.sr), pole(0.01, cx.sr), pole(g(P::duck_time), cx.sr));
        // in a roll all of the output is the loop when the knob is up
        let mix = if mode == 2 { g(P::mix) * (roll * 2.0).min(1.0) } else { g(P::mix) };
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            self.open += (open - self.open) * quick;
            self.keep += (keep - self.keep) * quick;
            let x = [l[i], r[i]];
            let loud = x[0].abs().max(x[1].abs());
            self.follow += (loud - self.follow) * if loud > self.follow { up } else { down };
            let want = (to_db(self.follow) + 40.0).clamp(0.0, 24.0) / 24.0 * g(P::duck);
            self.down += (want - self.down) * if want > self.down { duck_up } else { duck_down };
            if self.blend < 1.0 {
                self.blend = (self.blend + 1.0 / (0.02 * cx.sr)).min(1.0);
            } else if !jumps {
                for s in 0..2 {
                    self.times[s] += (goal[s] - self.times[s]) * 0.00015;
                }
            }
            let mut wet = [0.0; 2];
            self.turned = (self.turned + 1.0 / self.times[0]).fract();
            self.hand = (self.hand - hand).rem_euclid(1.0);
            self.clock += clock;
            let ticks = self.clock >= 1.0;
            self.clock = self.clock.fract();
            for s in 0..2 {
                let move_ = (sway * if s == 0 { 1.0 } else { -1.0 } + wobble) * (1.0 - self.keep);
                let mut y = self.lines[s].read_smooth((self.times[s] + move_ - 1.0).max(1.0));
                if self.blend < 1.0 {
                    y = y * self.blend + self.lines[s].read_smooth((self.old[s] - 1.0).max(1.0)) * (1.0 - self.blend);
                }
                if turned && self.keep < 0.5 {
                    // two pieces that go back in time while it goes on
                    y = [0.0, 0.5].iter().map(|half| {
                        let t = (self.turned + half).fract();
                        let w = (t * std::f64::consts::PI).sin();
                        self.lines[s].read_smooth((2.0 * t * self.times[s].min(cx.sr * 2.0)).max(1.0)) * w * w
                    }).sum();
                }
                wet[s] = y;
            }
            (out[1].l[i], out[1].r[i]) = (wet[0], wet[1]);
            let loops = if through { [bl[i], br[i]] } else { wet };
            for s in 0..2 {
                let mut y = loops[s];
                if self.keep < 0.999 {
                    let mut z = y;
                    z = match color {
                        0 => z,
                        1 => (z * drive).tanh() / drive.powf(0.85),
                        2 => {
                            let k = z * drive + 0.2;
                            (k / (1.0 + k.abs()) - 0.1667) / drive.powf(0.8) * 1.3
                        }
                        3 => {
                            let bits = 1200.0 / drive;
                            (z * bits).round() / bits
                        }
                        4 => {
                            // each bucket spills a little, more when it is full
                            let k = (z * drive * 0.7).clamp(-1.6, 1.6);
                            let mut y = (k - 0.13 * k * k.abs() - 0.04 * k * k) / 0.7 / drive.powf(0.85);
                            for leaked in &mut self.leak[s] {
                                *leaked += (y - *leaked) * leak;
                                y = *leaked;
                            }
                            y
                        }
                        _ => {
                            // few samples, and eight bits with more steps near zero
                            if ticks {
                                let k = (z * drive).clamp(-1.0, 1.0);
                                let small = (k.abs() * 255.0).ln_1p() / 256f64.ln();
                                let small = (small * 127.0).round() / 127.0;
                                self.held[s] = ((small * 256f64.ln()).exp_m1() / 255.0).copysign(k) / drive.powf(0.85);
                            }
                            self.held[s]
                        }
                    };
                    let (low, band, high) = self.filters[s].tick(z, &coef);
                    z = [z, low, band, high][kind];
                    if climbs {
                        self.climb[s].push(z);
                        let w = (self.hand * std::f64::consts::PI).sin().powi(2);
                        z = self.climb[s].read_smooth(self.hand * window + 1.0) * w + self.climb[s].read_smooth((self.hand + 0.5).fract() * window + 1.0) * (1.0 - w);
                    }
                    if diffuse > 0.0 {
                        for (line, long) in self.clouds[s].iter_mut().zip(cloud) {
                            let old = line.read(long);
                            let new = z - old * diffuse;
                            line.push(new);
                            z = old + new * diffuse;
                        }
                    }
                    // it can go over 1, and then something has to hold it
                    let back = g(P::back) * if s == 1 { g(P::apart) } else { 1.0 };
                    z = self.still[s].tick(z * back, 0.9995);
                    if back > 0.9 {
                        z = (z * 0.7).tanh() / 0.7;
                    }
                    y = z * (1.0 - self.keep) + y * self.keep;
                }
                self.last[s] = y;
            }
            let ping = g(P::ping) > 0.5 && self.keep < 0.5;
            let mid = (x[0] + x[1]) * 0.5;
            let into = if ping { [mid * self.open, 0.0] } else { x.map(|x| x * self.open) };
            for s in 0..2 {
                self.lines[s].push(into[s] + self.last[if ping { 1 - s } else { s }]);
            }
            let (m, side) = ((wet[0] + wet[1]) * 0.5, (wet[0] - wet[1]) * 0.5 * g(P::width));
            let k = level * db(-self.down) * mix;
            // the sound itself does not go down until the half
            let dry = if mode == 2 { 1.0 - mix } else { (2.0 - 2.0 * mix).min(1.0) };
            (out[0].l[i], out[0].r[i]) = (x[0] * dry + (m + side) * k, x[1] * dry + (m - side) * k);
        }
    }
}

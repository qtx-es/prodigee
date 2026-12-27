use crate::catalog::{Place, Preset, Track, Spec, audio, choice, lin, log};
use crate::dsp::{Delay, db, pole, to_db};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

crate::params! {
    time: choice("Time", "Delay", &["1/16", "1/8", "1/8d", "1/4", "1/4d", "1/2", "1/8t", "1/4t", "1/2d", "1/1"], 2),
    mode: choice("Mode", "Delay", &["stereo", "ping-pong"], 1),
    feedback: lin("Feedback", "Delay", 0.0, 0.95, 0.4, ""),
    tone: log("Tone", "Delay", 200.0, 16000.0, 4500.0, "Hz"),
    mix: lin("Mix", "Delay", 0.0, 1.0, 0.3, ""),
    low_cut: log("Low cut", "Character", 10.0, 1500.0, 10.0, "Hz"),
    dirt: lin("Dirt", "Character", 0.0, 1.0, 0.0, ""),
    moving: lin("Movement", "Character", 0.0, 1.0, 0.0, ""),
    duck: lin("Duck", "Character", 0.0, 24.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "delay",
    title: "Echo",
    about: "Echo in time with the song (1/8d is a dotted eighth); each repetition is darker (`tone`) and, with `low_cut`, thinner. `dirt` saturates them as an old tape echo, `moving` makes their pitch swim, and `duck` turns them down while something sounds.",
    color: [40, 104, 112],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Echo { lines: [(); 2].map(|_| Delay::new((sr * 8.2) as usize)), low: [0.0; 2], high: [0.0; 2], length: 0.0, turn: 0.0, loud: 0.0, ducked: 0.0 }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Clean, dotted", group: "Echo", params: "time=1/8d feedback=0.4 tone=8000 mix=0.3" },
    Preset { name: "Tape echo", group: "Echo", params: "time=1/8d mode=stereo feedback=0.55 tone=2800 low_cut=180 dirt=0.6 moving=0.45 mix=0.32" },
    Preset { name: "Dub", group: "Echo", params: "time=1/4d feedback=0.78 tone=1800 low_cut=300 dirt=0.7 moving=0.35 mix=0.4" },
    Preset { name: "Behind the voice", group: "Echo", params: "time=1/4 feedback=0.35 tone=3500 low_cut=250 duck=14 mix=0.35" },
    Preset { name: "Wide sixteenths", group: "Echo", params: "time=1/16 mode=ping-pong feedback=0.5 tone=6000 low_cut=200 mix=0.3" },
];

struct Echo {
    lines: [Delay; 2],
    low: [f64; 2],
    high: [f64; 2],
    length: f64,
    turn: f64,
    loud: f64,
    ducked: f64,
}

impl Processor for Echo {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let steps = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 4.0 / 3.0, 8.0 / 3.0, 12.0, 16.0][p[P::time as usize] as usize];
        let target = steps * cx.step_seconds * cx.sr;
        if self.length == 0.0 {
            self.length = target;
        }
        let glide = pole(0.08, cx.sr);
        let tone = pole(1.0 / (std::f64::consts::TAU * p[P::tone as usize]), cx.sr);
        let (feedback, mix) = (p[P::feedback as usize], p[P::mix as usize]);
        let cross = p[P::mode as usize] > 0.5;
        let cut = if p[P::low_cut as usize] > 10.5 { pole(1.0 / (std::f64::consts::TAU * p[P::low_cut as usize]), cx.sr) } else { 0.0 };
        // the more of it, the sooner it rounds
        let dirt = p[P::dirt as usize] * 3.0;
        let soil = |x: f64| if dirt > 0.01 { (x * dirt).tanh() / dirt } else { x };
        let far = p[P::moving as usize].powi(2) * 0.0025 * cx.sr;
        let duck = p[P::duck as usize];
        let (up, down) = (pole(0.005, cx.sr), pole(0.3, cx.sr));
        let (l, r) = inputs.audio(0);
        let out = &mut out[0];
        for i in 0..BLOCK {
            self.length += (target - self.length) * glide;
            self.turn = (self.turn + 0.7 / cx.sr).fract();
            let wave = |t: f64| (t * std::f64::consts::TAU).sin();
            let moved = (wave(self.turn) + 0.35 * wave(self.turn * 7.0)) * far;
            let wet = [0, 1].map(|c| self.lines[c].read_smooth((self.length + if c == 0 { moved } else { -moved }).max(1.0)));
            for ((low, high), wet) in self.low.iter_mut().zip(&mut self.high).zip(wet) {
                let x = soil(wet);
                *high += (x - *high) * cut;
                *low += (x - *high - *low) * tone;
            }
            let wet = if dirt > 0.01 || cut > 0.0 { self.low } else { wet };
            let level = l[i].abs().max(r[i].abs());
            self.loud += (level - self.loud) * if level > self.loud { up } else { down };
            let want = if duck > 0.0 { ((to_db(self.loud) + 40.0) / 24.0).clamp(0.0, 1.0) * duck } else { 0.0 };
            self.ducked += (want - self.ducked) * up;
            let wet = if duck > 0.0 { wet.map(|x| x * db(-self.ducked)) } else { wet };
            if cross {
                self.lines[0].push((l[i] + r[i]) * 0.5 + self.low[1] * feedback);
                self.lines[1].push(self.low[0]);
            } else {
                self.lines[0].push(l[i] + self.low[0] * feedback);
                self.lines[1].push(r[i] + self.low[1] * feedback);
            }
            out.l[i] = l[i] + (wet[0] - l[i]) * mix;
            out.r[i] = r[i] + (wet[1] - r[i]) * mix;
        }
    }
}

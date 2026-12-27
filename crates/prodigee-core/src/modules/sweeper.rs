use super::voices::{PART, SLOW, SYNCS, Slow, steps};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::f64::consts::PI;

const SWITCH: &[&str] = &["off", "on"];
const STAGES: usize = 40;

crate::params! {
    mode: choice("Mode", "Sweep", &["phaser", "flanger", "filter"], 0),
    freq: log("Freq", "Sweep", 35.0, 16000.0, 700.0, "Hz"),
    reso: lin("Feedback", "Sweep", 0.0, 1.0, 0.4, ""),
    stages: whole("Stages", "Sweep", 1.0, 40.0, 8.0, ""),
    apart: lin("Apart", "Sweep", 0.0, 1.0, 0.0, ""),
    turned: choice("Turned", "Sweep", SWITCH, 0),
    filter: choice("Type", "Sweep", &["lowpass 12", "lowpass 24", "bandpass", "highpass 12", "highpass 24", "notch"], 1),
    drive: lin("Drive", "Sweep", 0.0, 30.0, 0.0, "dB"),
    lfo: choice("Wave", "LFO", SLOW, 1),
    sync: choice("Sync", "LFO", SYNCS, 0),
    rate: log("Rate", "LFO", 0.02, 50.0, 0.3, "Hz"),
    l_freq: lin("To freq", "LFO", -5.0, 5.0, 1.5, "oct"),
    l_vol: lin("To volume", "LFO", -1.0, 1.0, 0.0, ""),
    by: choice("By", "Follower", &["envelope", "level"], 0),
    trig: lin("Threshold", "Follower", -60.0, 0.0, -24.0, "dB"),
    attack: log("Attack", "Follower", 0.001, 5.0, 0.005, "s"),
    hold: log("Hold", "Follower", 0.001, 5.0, 0.001, "s"),
    decay: log("Decay", "Follower", 0.005, 10.0, 0.4, "s"),
    round: choice("Again", "Follower", SYNCS, 0),
    gain: lin("Gain", "Follower", -24.0, 24.0, 0.0, "dB"),
    e_freq: lin("To freq", "Follower", -5.0, 5.0, 0.0, "oct"),
    e_vol: lin("To volume", "Follower", -1.0, 1.0, 0.0, ""),
    e_rate: lin("To rate", "Follower", -4.0, 4.0, 0.0, "oct"),
    spread: lin("Spread", "Output", 0.0, 1.0, 0.3, ""),
    mix: lin("Mix", "Output", 0.0, 1.0, 0.5, ""),
    level: lin("Level", "Output", -60.0, 12.0, 0.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Deep phase", group: "Phaser", params: "stages=12 reso=0.55 rate=0.12 l_freq=2 spread=0.4" },
    Preset { name: "Forty steps", group: "Phaser", params: "stages=40 reso=0.3 rate=0.07 l_freq=2.5 freq=500 spread=0.6" },
    Preset { name: "Talks back", group: "Phaser", params: "stages=6 reso=0.7 l_freq=0 by=level gain=6 e_freq=3 freq=350" },
    Preset { name: "Take off", group: "Flanger", params: "mode=flanger freq=250 reso=0.75 rate=0.06 l_freq=2.5 spread=0.2" },
    Preset { name: "Metal rain", group: "Flanger", params: "mode=flanger freq=1200 reso=0.85 lfo=random sync=1/16 l_freq=1.5 spread=0.5 mix=0.4" },
    Preset { name: "Auto wah", group: "Filter", params: "mode=filter filter=bandpass freq=350 reso=0.5 l_freq=0 by=level gain=6 e_freq=3.2 decay=0.2 mix=0.8 level=9" },
    Preset { name: "Each hit opens it", group: "Filter", params: "mode=filter filter=lowpass_24 freq=220 reso=0.45 l_freq=0 e_freq=4.5 decay=0.35 trig=-30 mix=1 level=2" },
    Preset { name: "In eighths", group: "Filter", params: "mode=filter filter=lowpass_24 freq=300 reso=0.4 l_freq=0 round=1/8 e_freq=4 decay=0.15 mix=1 level=2" },
    Preset { name: "Wobble", group: "Filter", params: "mode=filter filter=lowpass_24 freq=500 reso=0.5 sync=1/8T l_freq=2.5 drive=8 spread=0 mix=1" },
    Preset { name: "Breathes", group: "Volume", params: "mode=filter filter=lowpass_12 freq=6000 reso=0.1 l_freq=1 l_vol=0.6 sync=1/2 mix=1 level=3" },
];

pub static SPEC: Spec = Spec {
    kind: "sweeper",
    title: "Sweeper",
    about: "A phaser of up to 40 stages, a flanger or a filter, moved by an LFO and by what sounds. In `by` envelope, each hit over `trig` (or each note that comes to `notes`) starts an envelope of `attack`, `hold` and `decay`, and with `round` it starts by itself every so much of the song; in `by` level it follows how loud the sound is, with `gain`: the classic auto wah. Both can move the frequency (`l_freq`, `e_freq`, in octaves), the volume and, the follower, the rate of the LFO. In the phaser and the flanger `mix` 0.5 is where the notches are deepest, and `turned` puts peaks where there were notches. To draw the movement by hand, a curve to `freq_cv`.",
    color: [74, 62, 118],
    params: PARAMS,
    inputs: &[audio("in"), cv("freq_cv"), cv("reso_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Sweeper { lfo: Slow::new(3), pass: [[0.0; STAGES]; 2], back: [0.0; 2], lines: [(); 2].map(|_| Delay::new((sr / 15.0) as usize)), filters: Default::default(), freqs: [700.0; 2], loud: 0.0, floor: 0.0, follow: 0.0, stage: Stage::Rest, env: 0.0, time: 0.0, turns: 0.0, volume: 1.0, armed: true, level: Ramp::default() }),
};

#[derive(PartialEq)]
enum Stage {
    Rest,
    Rises,
    Holds,
}

struct Sweeper {
    lfo: Slow,
    pass: [[f64; STAGES]; 2],
    back: [f64; 2],
    lines: [Delay; 2],
    filters: [[Svf; 2]; 2],
    /// Where each side is.
    freqs: [f64; 2],
    /// The level, quick, and slow to see what jumps over it.
    loud: f64,
    floor: f64,
    follow: f64,
    stage: Stage,
    env: f64,
    time: f64,
    turns: f64,
    volume: f64,
    armed: bool,
    level: Ramp,
}

impl Processor for Sweeper {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let (l, r) = inputs.audio(0);
        let mode = g(P::mode) as usize;
        let slow = sr / PART as f64;
        let follows = g(P::by) > 0.5;
        // the LFO, faster or slower with the follower
        let own = if follows { self.follow } else { self.env };
        let lfo = if g(P::e_rate) == 0.0 { self.lfo.follow(g(P::lfo) as usize, g(P::sync), g(P::rate), cx) } else {
            let hertz = super::voices::rate(g(P::sync), g(P::rate), cx) * (own * g(P::e_rate)).exp2();
            self.lfo.tick(g(P::lfo) as usize, (hertz * BLOCK as f64 / sr).min(0.5))
        };
        let again = steps(g(P::round));
        if again > 0.0 && cx.playing && !follows {
            let turn = (cx.from / again).floor();
            if turn != self.turns {
                (self.turns, self.stage) = (turn, Stage::Rises);
            }
        }
        if cx.notes.iter().any(|e| e.vel > 0.0) {
            self.stage = Stage::Rises;
        }
        let reso = (g(P::reso) + inputs.cv(2)).clamp(0.0, 1.0);
        let threshold = db(g(P::trig));
        let stages = g(P::stages) as usize;
        let sign = if g(P::turned) > 0.5 { -1.0 } else { 1.0 };
        let mix = g(P::mix);
        let (dry, wet) = if mode == 2 { (1.0 - mix, mix) } else { (((1.0 - mix) * 2.0).min(1.0), (mix * 2.0).min(1.0)) };
        // what goes round adds up
        let trim = if mode == 2 { 1.0 } else { (1.0 - 0.29 * dry * wet) * (1.0 - 0.4 * reso * wet) };
        let drive = db(g(P::drive));
        let kind = g(P::filter) as usize;
        let (quick, rest) = (pole(0.001, sr), pole(0.06, sr));
        let (attack, decay) = (g(P::attack), g(P::decay));
        let mut levels = self.level.to(db(g(P::level)), BLOCK);
        let glide = pole(0.0015, slow);
        for from in (0..BLOCK).step_by(PART) {
            // what sounds
            for i in from..from + PART {
                let x = l[i].abs().max(r[i].abs());
                self.loud += (x - self.loud) * if x > self.loud { quick } else { rest };
                self.floor += (self.loud - self.floor) * pole(0.08, sr);
            }
            if again == 0.0 && !follows {
                let hit = self.loud > threshold && self.loud > self.floor * 1.6;
                if hit && self.armed {
                    self.stage = Stage::Rises;
                }
                self.armed = !hit;
            }
            let to = (self.loud * db(g(P::gain)) * 1.6).min(1.0);
            self.follow += (to - self.follow) * pole(if to > self.follow { attack } else { decay } / 3.0, slow);
            match self.stage {
                Stage::Rises => {
                    self.env += 1.0 / (attack * slow).max(1.0);
                    if self.env >= 1.0 {
                        (self.env, self.time, self.stage) = (1.0, 0.0, Stage::Holds);
                    }
                }
                Stage::Holds => {
                    self.time += 1.0 / slow;
                    if self.time > g(P::hold) {
                        self.stage = Stage::Rest;
                    }
                }
                Stage::Rest => self.env -= self.env * pole(decay / 4.0, slow),
            }
            let own = if follows { self.follow } else { self.env };
            let volume = (1.0 + g(P::l_vol).abs() * (0.5 * lfo * g(P::l_vol).signum() - 0.5)) * (1.0 - g(P::e_vol).abs() * if g(P::e_vol) > 0.0 { 1.0 - own } else { own });
            let octaves = lfo * g(P::l_freq) + own * g(P::e_freq) + inputs.cv(1) * 4.0;
            let volume_step = (volume.max(0.0) - self.volume) / PART as f64;
            for c in 0..2 {
                let side = g(P::spread) * (c as f64 - 0.5) * if mode == 1 { 0.7 } else { 1.0 };
                let want = (g(P::freq) * (octaves + side).exp2()).clamp(20.0, sr * 0.42);
                // in octaves, so that it does not jump
                self.freqs[c] *= ((want / self.freqs[c]).log2() * glide).exp2();
            }
            let coefs: [[SvfCoef; 2]; 2] = std::array::from_fn(|c| [SvfCoef::new(self.freqs[c], 0.6 * 25f64.powf(reso), sr), SvfCoef::new(self.freqs[c], 0.6, sr)]);
            let bands: [[f64; STAGES]; 2] = std::array::from_fn(|c| std::array::from_fn(|n| {
                if mode != 0 || n >= stages {
                    return 0.0;
                }
                let place = (n as f64 + 0.5) / stages as f64 - 0.5;
                // many stages turn more: they are put higher, so that the notches stay around
                let freq = self.freqs[c] * (stages as f64 / 4.0).max(1.0) * (place * 4.0 * g(P::apart)).exp2();
                let t = (PI * (freq / sr).min(0.45)).tan();
                (t - 1.0) / (t + 1.0)
            }));
            for i in from..from + PART {
                self.volume += volume_step;
                let level = levels.next().unwrap_or(1.0) * self.volume;
                for (c, x) in [l[i], r[i]].into_iter().enumerate() {
                    let y = match mode {
                        0 => {
                            let mut y = x + self.back[c] * reso * 0.92;
                            for (state, k) in self.pass[c][..stages].iter_mut().zip(&bands[c]) {
                                let new = k * y + *state;
                                *state = y - k * new;
                                y = new;
                            }
                            self.back[c] = 2.0 * (y * 0.5).tanh();
                            y * sign
                        }
                        1 => {
                            let y = self.lines[c].read_smooth((sr / self.freqs[c] - 1.0).max(1.0));
                            self.lines[c].push(x + 2.0 * (y * reso * 0.47).tanh() * sign);
                            y * sign
                        }
                        _ => {
                            let x = if drive > 1.001 { (x * drive).tanh() / drive.powf(0.7) } else { x };
                            let [a, b] = &mut self.filters[c];
                            let [sharp, flat] = &coefs[c];
                            match kind {
                                0 => a.tick(x, sharp).0,
                                1 => b.tick(a.tick(x, flat).0, sharp).0,
                                2 => a.tick(x, sharp).1 / (0.6 * 25f64.powf(reso)).sqrt(),
                                3 => a.tick(x, sharp).2,
                                4 => b.tick(a.tick(x, flat).2, sharp).2,
                                _ => {
                                    let (low, _, high) = a.tick(x, sharp);
                                    low + high
                                }
                            }
                        }
                    };
                    let y = (x * dry + y * wet) * trim * level;
                    if c == 0 { out[0].l[i] = y } else { out[0].r[i] = y }
                }
            }
        }
    }

    /// Where it is, in Hz, and what moves it.
    fn tell(&self, said: &mut [f64; SAID]) {
        (said[0], said[1], said[2]) = (self.freqs[0], self.freqs[1], self.env.max(self.follow));
    }
}

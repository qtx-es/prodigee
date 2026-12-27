use crate::catalog::{Place, Track, Param, Spec, audio, lin, log, notes};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

/// The pads and their notes, which are those of General MIDI.
pub static PADS: [(&str, u8); 8] =
    [("Kick", 36), ("Snare", 38), ("Clap", 39), ("Rim", 37), ("Hat", 42), ("Open hat", 46), ("Tom", 45), ("Crash", 49)];

const PER_PAD: usize = 3;

macro_rules! pads {
    ($($key:literal $name:literal $level:literal)*) => {
        &[$(
            lin("Tune", $name, -12.0, 12.0, 0.0, "st").key(concat!($key, "_tune")),
            log("Decay", $name, 0.2, 5.0, 1.0, "x").key(concat!($key, "_decay")),
            lin("Level", $name, -60.0, 6.0, $level, "dB").key(concat!($key, "_level")),
        )*]
    };
}

static PARAMS: &[Param] = pads! {
    "kick" "Kick" 0.0
    "snare" "Snare" -3.0
    "clap" "Clap" -5.0
    "rim" "Rim" -8.0
    "hat" "Hat" -10.0
    "open" "Open hat" -11.0
    "tom" "Tom" -4.0
    "crash" "Crash" -12.0
};

pub static SPEC: Spec = Spec {
    kind: "drums",
    title: "Drum Computer",
    about: "Synthesized drum machine. Pitches: kick 36, rim 37, snare 38, clap 39, closed hat 42, tom 45, open hat 46 (the closed one cuts it), crash 49. The length of the notes does not matter. `out` is the whole kit; `kick` is the kick alone, meant for the sidechain of a comp.",
    color: [168, 118, 40],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[audio("out"), audio("kick")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: &[],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| {
        Box::new(Drums {
            hits: Default::default(),
            noise: Noise::new(1234),
            snare: SvfCoef::new(1800.0, 0.7, sr),
            clap: SvfCoef::new(1150.0, 2.2, sr),
            hat: SvfCoef::new(7500.0, 0.8, sr),
            crash: SvfCoef::new(4200.0, 0.7, sr),
        })
    },
};

#[derive(Default, Clone, Copy)]
struct Hit {
    on: bool,
    vel: f64,
    /// Seconds since the blow.
    t: f64,
    phase: [f64; 6],
    filter: Svf,
}

struct Drums {
    hits: [Hit; 8],
    noise: Noise,
    snare: SvfCoef,
    clap: SvfCoef,
    hat: SvfCoef,
    crash: SvfCoef,
}

fn pad(pitch: u8) -> Option<usize> {
    let pitch = match pitch {
        35 => 36,
        40 => 38,
        44 => 42,
        41 | 43 | 47 | 48 | 50 => 45,
        51..=59 => 49,
        other => other,
    };
    PADS.iter().position(|p| p.1 == pitch)
}

/// Square waves that do not agree, as in the old machines.
fn metal(hit: &mut Hit, tune: f64, dt: f64) -> f64 {
    const FREQS: [f64; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
    let mut sum = 0.0;
    for (phase, freq) in hit.phase.iter_mut().zip(FREQS) {
        let step = freq * 1.9 * tune * dt;
        sum += wave(1, *phase, step);
        *phase = (*phase + step).fract();
    }
    sum / 6.0
}

impl Processor for Drums {
    fn process(&mut self, cx: &Context, p: &[f64], _: &Inputs, out: &mut [Signal]) {
        let [kit, kick] = out else { return };
        for x in [&mut kit.l, &mut kit.r, &mut kick.l, &mut kick.r] {
            x.fill(0.0);
        }
        let events = cx.notes;
        let dt = 1.0 / cx.sr;
        for n in 0..PADS.len() {
            let [tune, decay, level] = p[n * PER_PAD..][..PER_PAD] else { continue };
            let (tune, level) = (2f64.powf(tune / 12.0), db(level));
            let hit = &mut self.hits[n];
            let mut next = events.iter().filter(|e| e.vel > 0.0).peekable();
            // a little to each side, as someone sitting at the kit
            let pan = [0.0, 0.0, 0.1, -0.2, 0.25, 0.25, -0.25, -0.3][n];
            for i in 0..BLOCK {
                while let Some(e) = next.next_if(|e| e.at <= i) {
                    match pad(e.pitch) {
                        Some(hit_pad) if hit_pad == n => *hit = Hit { on: true, vel: e.vel, ..Default::default() },
                        Some(4) if n == 5 => hit.on = false,
                        _ => {}
                    }
                }
                if !hit.on {
                    continue;
                }
                let t = hit.t;
                hit.t += dt;
                let fall = |seconds: f64| (-t / (seconds * decay)).exp();
                let mut tone = |k: usize, freq: f64| {
                    hit.phase[k] = (hit.phase[k] + freq * tune * dt).fract();
                    (hit.phase[k] * TAU).sin()
                };
                let (x, end) = match n {
                    0 => {
                        let body = tone(0, 47.0 + 170.0 * (-t / 0.022).exp() + 40.0 * (-t / 0.09).exp());
                        let click = self.noise.tick() * (-t / 0.0025).exp() * 0.35;
                        ((body * 1.6).tanh() * fall(0.2) + click, 0.2)
                    }
                    1 => {
                        let skin = tone(0, 185.0 + 60.0 * (-t / 0.015).exp()) * 0.6 + tone(1, 331.0) * 0.3;
                        let wires = hit.filter.tick(self.noise.tick(), &self.snare).2;
                        (skin * fall(0.06) + wires * fall(0.085) * 0.6, 0.085)
                    }
                    2 => {
                        // three hands that do not arrive together
                        let burst = if t < 0.03 { (-(t % 0.0105) / 0.0035).exp() } else { (-(t - 0.03) / (0.075 * decay)).exp() };
                        (hit.filter.tick(self.noise.tick(), &self.clap).1 * burst * 0.9, 0.1)
                    }
                    3 => ((tone(0, 1720.0) * 0.6 + tone(1, 815.0) * 0.5) * fall(0.012), 0.012),
                    4 | 5 => {
                        let long = if n == 4 { 0.028 } else { 0.2 };
                        let x = metal(hit, tune, dt) * 1.2 + self.noise.tick() * 0.35;
                        (hit.filter.tick(x, &self.hat).2 * fall(long), long)
                    }
                    6 => (tone(0, 105.0 + 55.0 * (-t / 0.04).exp()) * fall(0.17), 0.17),
                    _ => {
                        let x = metal(hit, tune * 1.31, dt) * 0.7 + self.noise.tick() * 0.6;
                        (hit.filter.tick(x, &self.crash).2 * fall(0.55), 0.55)
                    }
                };
                // it is over at -80 dB
                hit.on = t < end * decay * 9.2 + 0.03;
                let x = x * level * hit.vel * hit.vel.sqrt() * 0.8;
                kit.l[i] += x * (1.0 - f64::max(pan, 0.0));
                kit.r[i] += x * (1.0 + f64::min(pan, 0.0));
                if n == 0 {
                    kick.l[i] = x;
                    kick.r[i] = x;
                }
            }
        }
    }
}

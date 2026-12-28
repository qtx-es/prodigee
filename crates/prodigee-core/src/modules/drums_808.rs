//! The drum machine of 1980 whose sounds are all circuits: resonators that ring
//! when a pulse hits them, six square waves for the metal and noise. The figures
//! of the kick and of the metal are those that Werner, Abel and Smith measured:
//! https://dafx14.fau.de/papers/dafx14_kurt_james_werner_a_physically_informed,_ci.pdf

use crate::catalog::{Place, Preset, Spec, Track, audio, lin, log, notes};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use crate::params;

/// Their names and their notes, which are those of General MIDI.
pub static PADS: [(&str, u8); 16] = [
    ("Kick", 36), ("Snare", 38), ("Rim", 37), ("Clap", 39), ("Low tom", 41), ("Mid tom", 45), ("High tom", 48), ("Closed hat", 42), ("Open hat", 46), ("Cymbal", 49), ("Cowbell", 56), ("Low conga", 64), ("Mid conga", 63),
    ("High conga", 62), ("Maracas", 70), ("Claves", 75),
];

params! {
    kick: lin("Level", "Kick", -60.0, 6.0, 0.0, "dB"),
    kick_tone: lin("Tone", "Kick", 0.0, 1.0, 0.5, ""),
    kick_decay: lin("Decay", "Kick", 0.0, 1.0, 0.45, ""),
    kick_tune: lin("Tune", "Kick", -12.0, 12.0, 0.0, "st"),
    snare: lin("Level", "Snare", -60.0, 6.0, -3.0, "dB"),
    snare_tone: lin("Tone", "Snare", 0.0, 1.0, 0.5, ""),
    snappy: lin("Snappy", "Snare", 0.0, 1.0, 0.55, ""),
    snare_tune: lin("Tune", "Snare", -12.0, 12.0, 0.0, "st"),
    low: lin("Level", "Low tom / conga", -60.0, 6.0, -3.0, "dB"),
    low_tune: lin("Tune", "Low tom / conga", -12.0, 12.0, 0.0, "st"),
    mid: lin("Level", "Mid tom / conga", -60.0, 6.0, -3.0, "dB"),
    mid_tune: lin("Tune", "Mid tom / conga", -12.0, 12.0, 0.0, "st"),
    high: lin("Level", "High tom / conga", -60.0, 6.0, -3.0, "dB"),
    high_tune: lin("Tune", "High tom / conga", -12.0, 12.0, 0.0, "st"),
    rim: lin("Rim, claves", "Hands", -60.0, 6.0, -8.0, "dB"),
    clap: lin("Clap", "Hands", -60.0, 6.0, -5.0, "dB"),
    maracas: lin("Maracas", "Hands", -60.0, 6.0, -10.0, "dB"),
    bell: lin("Cowbell", "Hands", -60.0, 6.0, -9.0, "dB"),
    cymbal: lin("Level", "Cymbal", -60.0, 6.0, -8.0, "dB"),
    cymbal_tone: lin("Tone", "Cymbal", 0.0, 1.0, 0.5, ""),
    cymbal_decay: log("Decay", "Cymbal", 0.3, 4.0, 1.0, "s"),
    closed: lin("Closed", "Hats", -60.0, 6.0, -8.0, "dB"),
    closed_decay: log("Decay", "Hats", 0.03, 0.4, 0.09, "s"),
    open: lin("Open", "Hats", -60.0, 6.0, -9.0, "dB"),
    open_decay: log("Open decay", "Hats", 0.1, 2.0, 0.5, "s"),
    spread: lin("Spread", "Output", 0.0, 1.0, 0.0, ""),
    level: lin("Level", "Output", -60.0, 6.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "drums_808",
    title: "808 Drums",
    about: "The analog drum machine of 1980, by calculation of its circuits: a kick that booms and sighs, dry snare, claps, cowbell and hats of six square waves. Pitches: kick 36, rim 37, snare 38, clap 39, toms 41, 45, 48, closed hat 42, open hat 46 (the closed one cuts it), cymbal 49, cowbell 56, congas 64, 63, 62 (each shares its circuit with a tom), maracas 70, claves 75. For a bass that plays with it, `kick_decay` near 1 and `kick_tune` to the key: as it comes it is near G. The length of the notes does not matter. `out` is all of it; the other outputs are some alone, for their own channel or for a sidechain.",
    color: [104, 56, 34],
    params: PARAMS,
    inputs: &[notes("notes")],
    outputs: &[audio("out"), audio("kick"), audio("snare"), audio("toms"), audio("metal"), audio("hands")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "From the box", group: "808", params: "level=0" },
        Preset { name: "Long boom", group: "808", params: "kick_decay=1 kick_tone=0.35 snappy=0.7 closed_decay=0.07" },
        Preset { name: "Electro 1982", group: "808", params: "kick_decay=0.3 kick_tone=0.75 snare_tone=0.7 snappy=0.75 bell=-5 closed_decay=0.07 spread=0.4" },
        Preset { name: "Slow night", group: "808", params: "kick_decay=0.6 kick_tone=0.3 snare_tone=0.35 snappy=0.35 clap=-8 closed=-12 open=-13 rim=-5 spread=0.5" },
        Preset { name: "Short and dry", group: "808", params: "kick_decay=0.08 kick_tone=0.65 snappy=0.45 open_decay=0.25 cymbal_decay=0.6 closed_decay=0.05" },
        Preset { name: "Miami", group: "808", params: "kick_decay=0.9 kick_tone=0.8 kick_tune=-2 snare_tune=2 snappy=0.8 low_tune=-3 mid_tune=-3 high_tune=-3 spread=0.6" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Machine::new(sr)),
};

/// A resonator that rings when it is hit: a bridged T, whose note can move.
#[derive(Default, Clone, Copy)]
struct Ring(f64, f64);

impl Ring {
    /// `tau`: seconds that it takes to fall to a third.
    fn tick(&mut self, x: f64, freq: f64, tau: f64, dt: f64) -> f64 {
        let (sin, cos) = (std::f64::consts::TAU * freq * dt).sin_cos();
        let fall = (-dt / tau).exp();
        let a = self.0 + x;
        (self.0, self.1) = (fall * (a * cos - self.1 * sin), fall * (a * sin + self.1 * cos));
        self.1
    }
}

/// The circuits: what shares one cannot sound at once.
#[derive(Clone, Copy, PartialEq)]
enum V {
    Kick,
    Snare,
    Low,
    Mid,
    High,
    Rim,
    Clap,
    Maracas,
    Bell,
    Cymbal,
    Closed,
    Open,
}

const ALL: [V; 12] = [V::Kick, V::Snare, V::Low, V::Mid, V::High, V::Rim, V::Clap, V::Maracas, V::Bell, V::Cymbal, V::Closed, V::Open];

/// Which circuit, and whether it is switched to the other sound that it has.
fn circuit(pitch: u8) -> Option<(V, bool)> {
    Some(match pitch {
        35 | 36 => (V::Kick, false),
        37 => (V::Rim, false),
        38 | 40 => (V::Snare, false),
        39 => (V::Clap, false),
        41 | 43 => (V::Low, false),
        45 | 47 => (V::Mid, false),
        48 | 50 => (V::High, false),
        42 | 44 => (V::Closed, false),
        46 => (V::Open, false),
        49 | 51 | 52 | 53 | 55 | 57 | 59 => (V::Cymbal, false),
        56 => (V::Bell, false),
        64 => (V::Low, true),
        63 => (V::Mid, true),
        62 => (V::High, true),
        69 | 70 | 82 => (V::Maracas, false),
        75..=77 => (V::Rim, true),
        _ => return None,
    })
}

#[derive(Default, Clone, Copy)]
struct Hit {
    on: bool,
    other: bool,
    vel: f64,
    /// Seconds since the pulse.
    t: f64,
    /// An open hat that was closed.
    cut: Option<f64>,
}

struct Machine {
    hits: [Hit; 12],
    rings: [[Ring; 2]; 12],
    filters: [[Svf; 2]; 12],
    noise: Noise,
    /// They never stop, so that no two hats are the same.
    metal: [f64; 6],
    tone: f64,
    dt: f64,
    wires: SvfCoef,
    hands: SvfCoef,
    seeds: SvfCoef,
    skin: SvfCoef,
    dry: SvfCoef,
    bell: SvfCoef,
    low: SvfCoef,
    top: SvfCoef,
    thin: SvfCoef,
}

const METAL: [f64; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

impl Machine {
    fn new(sr: f64) -> Self {
        let at = |freq, q| SvfCoef::new(freq, q, sr);
        Machine {
            hits: Default::default(),
            rings: Default::default(),
            filters: Default::default(),
            noise: Noise::new(808),
            metal: [0.0, 0.31, 0.62, 0.17, 0.48, 0.83],
            tone: 0.0,
            dt: 1.0 / sr,
            wires: at(1500.0, 0.7),
            hands: at(1020.0, 1.9),
            seeds: at(5200.0, 0.8),
            skin: at(900.0, 0.6),
            dry: at(380.0, 0.7),
            bell: at(860.0, 1.1),
            low: at(3440.0, 2.6),
            top: at(7100.0, 2.6),
            thin: at(6600.0, 0.9),
        }
    }

    /// The next sample of a circuit, and how long it lasts at most.
    fn tick(&mut self, v: V, p: &[f64], sum: f64) -> (f64, f64) {
        let Hit { t, other, .. } = self.hits[v as usize];
        let dt = self.dt;
        let [a, b] = &mut self.rings[v as usize];
        let [fa, fb] = &mut self.filters[v as usize];
        let fall = |tau: f64| (-t / tau).exp();
        let tuned = |key: P| (p[key as usize] / 12.0).exp2();
        // what hits the resonators, with the same push at any sample rate
        let push = |long: f64| if t < long { dt / long } else { 0.0 };
        let pulse = push(0.001);
        match v {
            V::Kick => {
                // a pulse of a millisecond that loses its falling edge, and another
                // one when the note, which starts more than an octave over, comes down
                const DOWN: f64 = 0.006;
                let edge = |from: f64, tau: f64| if t >= from { (-(t - from) / tau).exp() } else { 0.0 };
                let shaped = if t < 0.001 { 0.4 + 0.6 * edge(0.0, 0.00012) } else { -0.25 * edge(0.001, 0.0002) } + 0.22 * edge(DOWN, 0.0004);
                // it sighs: what leaks of the pulse holds the note up for a while
                let freq = tuned(P::kick_tune) * if t < DOWN { 130.0 } else { 49.5 + 8.0 * (-(t - DOWN) / 0.09).exp() };
                let tau = 0.04 * 13f64.powf(p[P::kick_decay as usize]);
                let body = a.tick(shaped * dt / 0.00052, freq, tau, dt);
                let x = body + shaped * 0.35;
                let open = 220.0 * 36f64.powf(p[P::kick_tone as usize]);
                self.tone += (x - self.tone) * (1.0 - (-std::f64::consts::TAU * open * dt).exp());
                ((self.tone * 1.15).tanh(), tau)
            }
            V::Snare => {
                let (tune, tone) = (tuned(P::snare_tune), p[P::snare_tone as usize]);
                let skin = a.tick(pulse, 238.0 * tune, 0.034, dt) * (1.15 - tone) + b.tick(pulse, 476.0 * tune, 0.02, dt) * (0.25 + tone);
                let wires = fa.tick(self.noise.tick(), &self.wires).2 * fall(0.05);
                (skin * 0.75 + wires * p[P::snappy as usize] * 0.75, 0.05)
            }
            V::Low | V::Mid | V::High => {
                let i = v as usize - V::Low as usize;
                let tune = tuned([P::low_tune, P::mid_tune, P::high_tune][i]);
                // the middle of what the knob of each one can reach
                let (freq, tau) = if other { ([190.5, 278.0, 410.0][i], [0.075, 0.06, 0.048][i]) } else { ([89.4, 138.6, 190.5][i], [0.15, 0.12, 0.095][i]) };
                let body = a.tick(pulse, freq * tune * (1.0 + 0.16 * fall(0.028)), tau, dt);
                // the toms have a little noise, as a room would give
                let air = if other { 0.0 } else { fa.tick(self.noise.tick(), &self.skin).0 * fall(0.09) * 0.16 };
                (body + air, tau)
            }
            V::Rim if other => (a.tick(push(0.0001) * 1.1, 2500.0, 0.013, dt), 0.013),
            V::Rim => {
                let x = a.tick(push(0.0001), 1667.0, 0.0055, dt) * 0.8 + b.tick(push(0.0001), 455.0, 0.007, dt);
                (fa.tick((x * 3.0).tanh(), &self.dry).2 * 0.9, 0.007)
            }
            V::Clap => {
                // three teeth, and what is left in the room
                let teeth = if t < 0.03 { (-(t % 0.01) / 0.0036).exp() } else { (-(t - 0.03) / 0.013).exp() };
                let x = fa.tick(self.noise.tick(), &self.hands).1;
                (x * (teeth + 0.32 * (1.0 - fall(0.02)) * fall(0.085)) * 1.5, 0.085)
            }
            V::Maracas => {
                let swell = if t < 0.007 { t / 0.007 } else { (-(t - 0.007) / 0.009).exp() };
                (fa.tick(self.noise.tick(), &self.seeds).2 * swell * 0.8, 0.012)
            }
            V::Bell => {
                let two = wave(1, self.metal[4], METAL[4] * dt) + wave(1, self.metal[5], METAL[5] * dt);
                let x = two * (0.55 * fall(0.012) + 0.45 * fall(0.12));
                (fa.tick(x, &self.bell).1 * 0.62 + x * 0.05, 0.12)
            }
            V::Closed | V::Open => {
                let tau = p[if v == V::Closed { P::closed_decay } else { P::open_decay } as usize] / 5.0;
                let x = fa.tick(sum, &self.top).1 * fall(tau) * 2.6;
                // its amplifier only lets one side through well, which adds more metal
                (fb.tick(x + 0.45 * x * x.abs().min(1.0), &self.thin).2 * 1.25, tau)
            }
            V::Cymbal => {
                let (tau, tone) = (p[P::cymbal_decay as usize] / 5.0, p[P::cymbal_tone as usize]);
                let low = fa.tick(sum, &self.low).1 * (0.35 * fall(0.03) + 0.65 * fall(tau * 1.25));
                let top = fb.tick(sum, &self.top).1 * (0.6 * fall(0.05) + 0.4 * fall(tau * 0.7));
                ((low * (1.05 - 0.8 * tone) + top * (0.4 + 1.8 * tone)) * 1.5, tau * 1.25)
            }
        }
    }
}

impl Processor for Machine {
    fn process(&mut self, cx: &Context, p: &[f64], _: &Inputs, out: &mut [Signal]) {
        for s in out.iter_mut() {
            s.l.fill(0.0);
            s.r.fill(0.0);
        }
        let mut levels = [0.0; 12];
        let mut pans = [[0.0; 2]; 12];
        let keys = [P::kick, P::snare, P::low, P::mid, P::high, P::rim, P::clap, P::maracas, P::bell, P::cymbal, P::closed, P::open];
        for (v, key) in keys.into_iter().enumerate() {
            levels[v] = db(p[key as usize] + p[P::level as usize]);
            let pan = p[P::spread as usize] * [0.0, 0.0, 0.7, 0.1, -0.6, -0.4, 0.25, 0.6, -0.5, 0.5, -0.35, -0.35][v];
            pans[v] = [1.0 - f64::max(pan, 0.0), 1.0 + f64::min(pan, 0.0)];
        }
        let mut next = cx.notes.iter().filter(|e| e.vel > 0.0).peekable();
        for i in 0..BLOCK {
            while let Some(e) = next.next_if(|e| e.at <= i) {
                let Some((v, other)) = circuit(e.pitch) else { continue };
                // what still rings in it goes on as loud as it was
                let vel = e.vel * e.vel.sqrt();
                let before = self.hits[v as usize].vel / vel;
                self.rings[v as usize].iter_mut().for_each(|r| *r = Ring(r.0 * before, r.1 * before));
                if v == V::Kick {
                    self.tone *= before;
                }
                self.hits[v as usize] = Hit { on: true, other, vel, t: 0.0, cut: None };
                if v == V::Closed && self.hits[V::Open as usize].on {
                    self.hits[V::Open as usize].cut.get_or_insert(1.0);
                }
            }
            let mut sum = 0.0;
            for (phase, freq) in self.metal.iter_mut().zip(METAL) {
                sum += wave(1, *phase, freq * self.dt);
                *phase = (*phase + freq * self.dt).fract();
            }
            for v in ALL {
                let n = v as usize;
                if !self.hits[n].on {
                    continue;
                }
                let (x, tau) = self.tick(v, p, sum / 6.0);
                let hit = &mut self.hits[n];
                hit.t += self.dt;
                let mut x = x * hit.vel;
                if let Some(cut) = &mut hit.cut {
                    x *= *cut;
                    *cut *= (-self.dt / 0.002).exp();
                    hit.on = *cut > 1e-4;
                }
                // it is over at -85 dB
                if hit.t > tau * 9.8 + 0.05 {
                    hit.on = false;
                    self.rings[n] = Default::default();
                }
                let x = x * levels[n];
                let own = match v {
                    V::Kick => 1,
                    V::Snare => 2,
                    V::Low | V::Mid | V::High => 3,
                    V::Cymbal | V::Closed | V::Open => 4,
                    _ => 5,
                };
                for k in [0, own] {
                    out[k].l[i] += x * pans[n][0];
                    out[k].r[i] += x * pans[n][1];
                }
            }
        }
    }
}

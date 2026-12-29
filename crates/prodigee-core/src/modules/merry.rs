use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};

crate::params! {
    speed: choice("Speed", "Turning", &["stop", "slow", "fast"], 1),
    slow: log("Slow", "Turning", 0.1, 3.0, 0.8, "Hz"),
    quick: log("Fast", "Turning", 3.0, 12.0, 6.8, "Hz"),
    horn_time: log("Horn takes", "Turning", 0.1, 8.0, 0.8, "s"),
    drum_time: log("Drum takes", "Turning", 0.1, 12.0, 3.5, "s"),
    drive: lin("Drive", "Amplifier", 0.0, 1.0, 0.25, ""),
    tone: lin("Tone", "Amplifier", 0.0, 1.0, 0.6, ""),
    split: log("Crossover", "Box", 300.0, 2000.0, 800.0, "Hz"),
    balance: lin("Drum or horn", "Box", -1.0, 1.0, 0.0, ""),
    wood: lin("Wood", "Box", 0.0, 1.0, 0.4, ""),
    far: lin("Distance", "Microphones", 0.0, 1.0, 0.4, ""),
    angle: lin("Angle", "Microphones", 0.0, 180.0, 100.0, "°"),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "merry",
    title: "Merry-go-round",
    about: "A box with a horn that turns above and a drum that turns below, each one with its own weight: when the speed changes the horn gets there first. Their sound comes nearer and goes away, with its pitch, its level and its highs, before two microphones. `speed_cv` over a half makes it go fast. For organs, and for guitars and voices that need air.",
    color: [96, 66, 44],
    params: PARAMS,
    inputs: &[audio("in"), cv("speed_cv")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Slow, for chords", group: "Turning", params: "" },
        Preset { name: "At full speed", group: "Turning", params: "speed=fast drive=0.35" },
        Preset { name: "Growling", group: "Turning", params: "speed=fast drive=0.8 tone=0.75 wood=0.6 far=0.15" },
        Preset { name: "Guitar in a box", group: "Turning", params: "speed=slow slow=1.4 drive=0.1 wood=0.6 far=0.3 mix=0.7" },
        Preset { name: "Only the horn", group: "Pieces", params: "speed=fast quick=5.6 balance=0.7 drive=0.1 wood=0.1 level=6" },
        Preset { name: "Heavy drum", group: "Pieces", params: "speed=slow slow=2.2 balance=-0.6 tone=0.35 drive=0.4" },
        Preset { name: "Stopped", group: "Pieces", params: "speed=stop drive=0.5 wood=0.7" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |sr| Box::new(Merry { quad: Quad::default(), dry: Dry::new(Quad::LATE), still: Default::default(), smooth: Default::default(), tone: Default::default(), split: Default::default(), rotors: [Rotor::new(sr), Rotor::new(sr)], drive: Ramp::default(), level: Ramp::default(), settled: false }),
};

struct Rotor {
    line: Delay,
    turn: f64,
    speed: f64,
    dark: [f64; 2],
    walls: [f64; 2],
}

impl Rotor {
    fn new(sr: f64) -> Self {
        Rotor { line: Delay::new((sr * 0.03) as usize), turn: 0.0, speed: 0.8, dark: [0.0; 2], walls: [0.0; 2] }
    }

    /// `radius` in seconds of sound; `deep`: how much less there is from behind.
    fn tick(&mut self, x: f64, radius: f64, deep: f64, angle: f64, dull: f64, wood: f64, sr: f64) -> [f64; 2] {
        self.line.push(x);
        self.turn = (self.turn + self.speed / sr).fract();
        std::array::from_fn(|s| {
            let away = self.turn + (s as f64 - 0.5) * angle;
            let cos = sine(away + 0.25);
            let look = 0.5 + 0.5 * cos;
            let y = self.line.read_smooth((0.0003 + radius * (1.0 - cos)) * sr + 1.0);
            // from behind it is darker too
            self.dark[s] += (y - self.dark[s]) * dull;
            let y = (self.dark[s] + (y - self.dark[s]) * look) * (1.0 - deep * (1.0 - look));
            // the walls of the box give back what goes to the other side
            let back = sine(away + 0.6);
            let z = self.line.read_smooth((0.0021 + 0.0009 * s as f64 + radius * (1.0 - back)) * sr + 1.0);
            self.walls[s] += (z - self.walls[s]) * 0.3;
            y + self.walls[s] * wood * (0.35 + 0.2 * back)
        })
    }
}

struct Merry {
    quad: Quad,
    dry: Dry,
    still: Still,
    smooth: Smooth,
    tone: Svf,
    split: [Svf; 2],
    rotors: [Rotor; 2],
    drive: Ramp,
    level: Ramp,
    settled: bool,
}

/// Outside of its middle, it closes sooner at one side.
const LEAN: f64 = 0.18;

impl Processor for Merry {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let (l, r) = inputs.audio(0);
        let mid: [f64; BLOCK] = std::array::from_fn(|i| (l[i] + r[i]) * 0.5);
        let drive = 1.0 + 15.0 * g(P::drive).powi(2);
        let ln_cosh = |x: f64| x.abs() + (-2.0 * x.abs()).exp().ln_1p() - std::f64::consts::LN_2;
        if !self.settled {
            self.drive.jump(drive);
            self.smooth.tick(LEAN, f64::tanh, ln_cosh);
            self.still.rest(LEAN.tanh());
            self.settled = true;
        }
        let mut fine = self.quad.up(&mid, &[0.0; BLOCK]);
        for (four, drive) in fine[0].chunks_exact_mut(4).zip(self.drive.to(drive, BLOCK)) {
            for x in four {
                let y = self.smooth.tick(*x * drive + LEAN, f64::tanh, ln_cosh);
                *x = self.still.tick(y, 0.9999) / drive.powf(0.72) * 1.04;
            }
        }
        let y = self.quad.down(&fine)[0];
        let speed = if inputs.cv(1) > 0.5 { 2 } else { g(P::speed) as usize };
        let speed = [0.0, g(P::slow), g(P::quick)][speed];
        let times = [pole(g(P::horn_time) * 0.4, cx.sr), pole(g(P::drum_time) * 0.4, cx.sr)];
        let tone = SvfCoef::new(1400.0 * 9f64.powf(g(P::tone)), 0.65, cx.sr);
        let cross = SvfCoef::new(g(P::split), 0.5, cx.sr);
        let angle = g(P::angle) / 360.0;
        // from afar all of it is more equal
        let near = 1.0 - 0.65 * g(P::far);
        let (balance, wood, mix) = (g(P::balance), g(P::wood), g(P::mix));
        let sides = [(1.0 + balance).min(1.0), (1.0 - balance).min(1.0)];
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            let x = self.tone.tick(y[i], &tone).0;
            let (low, _, _) = self.split[0].tick(x, &cross);
            let (_, _, high) = self.split[1].tick(x, &cross);
            for (rotor, (part, time)) in self.rotors.iter_mut().zip([1.0, 0.86].into_iter().zip(times)) {
                rotor.speed += (speed * part - rotor.speed) * time;
            }
            let a = self.rotors[0].tick(-high, 0.00042, 0.75 * near, angle, 0.3, wood, cx.sr);
            let b = self.rotors[1].tick(low, 0.00016, 0.45 * near, angle, 0.5, wood, cx.sr);
            let x = self.dry.tick(l[i], r[i]);
            let wet = [0, 1].map(|c| (a[c] * sides[0] + b[c] * sides[1]) * 1.2 * level);
            (out[0].l[i], out[0].r[i]) = (x[0] + (wet[0] - x[0]) * mix, x[1] + (wet[1] - x[1]) * mix);
        }
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        for (k, rotor) in self.rotors.iter().enumerate() {
            (said[2 * k], said[2 * k + 1]) = (rotor.turn, rotor.speed);
        }
    }
}

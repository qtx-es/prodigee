use crate::catalog::{Place, Preset, Spec, Track, audio, choice, lin, log};
use crate::dsp::{Biquad, BiquadState, Delay, Dry, Noise, Quad, Ramp, Still, bend, db, db_gain, pole};
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};

const NAMES: [&str; 9] = ["clear condenser", "old valve", "bright valve", "studio condenser", "ribbon", "stage dynamic", "radio dynamic", "bullet", "telephone"];

crate::params! {
    mic: choice("Microphone", "Microphone", &NAMES, 3),
    shape: choice("Hears", "Microphone", &["as it is", "all around", "the front", "both sides"], 0),
    push: lin("Push", "Microphone", -12.0, 24.0, 0.0, "dB"),
    from: choice("Recorded with", "Microphone", &["flat", "clear condenser", "old valve", "bright valve", "studio condenser", "ribbon", "stage dynamic", "radio dynamic", "bullet", "telephone"], 0),
    near: log("Distance", "Singer", 1.5, 150.0, 12.0, "cm"),
    angle: lin("To a side", "Singer", 0.0, 90.0, 0.0, "°"),
    moves: lin("Moves", "Singer", 0.0, 1.0, 0.15, ""),
    walls: lin("Walls", "Singer", 0.0, 1.0, 0.2, ""),
    level: lin("Level", "Output", -24.0, 12.0, 0.0, "dB"),
    mix: lin("Mix", "Output", 0.0, 1.0, 1.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "mic",
    title: "Voice Booth",
    about: "The microphone that a voice is sung to, and how the singer stands before it: nine families of microphones by how each one is made, not measured from any (`mic`). `near` is the distance in centimeters: the nearer, the more lows, as the pressure of a mouth does with those that hear by the front, and more with a ribbon; `shape` changes what it hears, and all around it has no such lows. `angle` turns it away from the mouth, which takes away highs and esses. `moves` is the body of who sings, that goes nearer and farther without being asked: it gives life to a voice that is made by calculation. `walls` are those of the booth, that are heard more from afar. `push` is how loud it comes to its valve or its transformer. For a voice that was recorded, `from` takes away the color of the microphone it had; the voices of the Singer are flat. It goes first, before the compressor. The level does not change with the distance.",
    color: [118, 88, 96],
    params: PARAMS,
    inputs: &[audio("in")],
    outputs: &[audio("out")],
    track: Track::None,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| Quad::LATE,
    plugin: None,
    build: |sr| Box::new(Booth {
        quad: Quad::default(),
        dry: Dry::new(Quad::LATE),
        sides: Default::default(),
        rooms: std::array::from_fn(|_| Delay::new((sr * 0.03) as usize)),
        dice: Noise::new(7717),
        sway: [[0.0; 2]; 2],
        gain: Ramp::default(),
        push: Ramp::default(),
        level: Ramp::default(),
    }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Lead, in front", group: "Lead", params: "level=-1" },
    Preset { name: "Ballad, very near", group: "Lead", params: "mic=old_valve near=5 moves=0.25 push=3 level=-5" },
    Preset { name: "Air for a pop voice", group: "Lead", params: "mic=bright_valve near=15" },
    Preset { name: "Rap, dry and near", group: "Lead", params: "mic=radio_dynamic near=4 walls=0.05 push=6 moves=0.2 level=-4" },
    Preset { name: "Shout in the hand", group: "Lead", params: "mic=stage_dynamic near=2.5 walls=0.1 push=12 moves=0.45 level=-2" },
    Preset { name: "Warm and dark", group: "Lead", params: "mic=ribbon near=20 push=4" },
    Preset { name: "Choir of one, far", group: "Others", params: "mic=clear_condenser shape=all_around near=90 walls=0.5 moves=0.4" },
    Preset { name: "Second voices, to a side", group: "Others", params: "mic=studio_condenser near=40 angle=45 walls=0.3" },
    Preset { name: "Through a bullet", group: "Strange", params: "mic=bullet near=2 push=16 level=5" },
    Preset { name: "On the phone", group: "Strange", params: "mic=telephone push=10 moves=0 level=6" },
];

/// How a microphone is made: what it hears at 30 cm, straight on.
struct Made {
    /// Where its lows and its highs end.
    ends: [f64; 2],
    /// A shelf of lows and one of highs, with where and how many decibels; the bells have their width between them.
    low: [f64; 2],
    bells: [[f64; 3]; 3],
    high: [f64; 2],
    /// How much of it hears the difference between its two faces: 0 all around, 1 both sides.
    front: f64,
    /// What it loses of the highs when it is turned, for the size of its capsule.
    big: f64,
    /// How soon it bends, and how much more to one side.
    soft: f64,
    lean: f64,
}

const MADE: [Made; 9] = [
    Made { ends: [18.0, 21000.0], low: [100.0, 0.0], bells: [[5000.0, 0.8, 0.8], [1.0; 3], [1.0; 3]], high: [9500.0, 2.0], front: 0.5, big: 6.0, soft: 0.12, lean: 0.03 },
    Made { ends: [28.0, 16000.0], low: [160.0, 1.0], bells: [[450.0, 0.7, -0.8], [4800.0, 0.8, 3.0], [10000.0, 1.3, 2.5]], high: [12000.0, -1.0], front: 0.5, big: 10.0, soft: 0.5, lean: 0.22 },
    Made { ends: [25.0, 20000.0], low: [120.0, 0.5], bells: [[2600.0, 0.8, -1.2], [6500.0, 1.0, 1.5], [11500.0, 0.7, 5.0]], high: [14000.0, 0.0], front: 0.5, big: 9.0, soft: 0.42, lean: 0.17 },
    Made { ends: [30.0, 18000.0], low: [100.0, -0.5], bells: [[1500.0, 0.6, -0.6], [5200.0, 1.0, 1.2], [9800.0, 1.0, 3.6]], high: [14000.0, -1.0], front: 0.5, big: 9.0, soft: 0.25, lean: 0.08 },
    Made { ends: [28.0, 14500.0], low: [130.0, 1.5], bells: [[300.0, 0.8, 0.8], [2800.0, 0.8, 1.5], [1.0; 3]], high: [6500.0, -6.0], front: 1.0, big: 3.0, soft: 0.18, lean: 0.0 },
    Made { ends: [70.0, 14000.0], low: [170.0, -3.0], bells: [[400.0, 0.8, -1.0], [4700.0, 0.9, 5.0], [9600.0, 2.0, 4.0]], high: [12000.0, -3.0], front: 0.5, big: 7.0, soft: 0.35, lean: 0.03 },
    Made { ends: [45.0, 14000.0], low: [120.0, -1.0], bells: [[350.0, 0.7, -1.5], [2600.0, 0.8, 1.5], [6200.0, 1.0, 2.8]], high: [11000.0, -3.0], front: 0.5, big: 8.0, soft: 0.25, lean: 0.02 },
    Made { ends: [170.0, 5200.0], low: [300.0, -3.0], bells: [[800.0, 1.0, -2.0], [2300.0, 1.1, 7.0], [4200.0, 2.0, 4.0]], high: [7000.0, -6.0], front: 0.0, big: 5.0, soft: 0.9, lean: 0.3 },
    Made { ends: [320.0, 3300.0], low: [400.0, -3.0], bells: [[900.0, 1.5, 3.0], [2100.0, 1.5, 6.0], [1.0; 3]], high: [6000.0, -9.0], front: 0.0, big: 0.0, soft: 1.0, lean: 0.35 },
];

/// Where they were measured, in meters, and how far sound goes in a second.
const MEASURED: f64 = 0.3;
const SOUND: f64 = 343.0;
/// From the grille to what moves, and from the lips to where the sound seems to come from.
const INSIDE: f64 = 0.03;
/// What comes from the walls of a small booth: meters more than the straight way, and how much is left.
const ECHOES: [[f64; 2]; 7] = [[0.93, 0.8], [1.37, -0.75], [1.81, 0.7], [2.43, 0.62], [3.17, -0.55], [4.29, 0.45], [5.83, -0.35]];

impl Made {
    /// Its color. With -1, what takes it away.
    fn color(&self, side: f64, sr: f64) -> [Option<Biquad>; 5] {
        let [a, b, c] = self.bells.map(|[at, q, much]| (at > 1.0).then(|| Biquad::peak(at, q, much * side, sr)));
        let [low, high] = [(1.0, self.low), (-1.0, self.high)].map(|(end, [at, much])| (much != 0.0).then(|| Biquad::shelf_q(end, at, 0.7, much * side, sr)));
        [low, a, b, c, high]
    }
}

#[derive(Default)]
struct Side {
    before: [BiquadState; 5],
    color: [BiquadState; 5],
    ends: [BiquadState; 4],
    turned: BiquadState,
    /// The lows of who is near.
    near: f64,
    dull: f64,
    still: Still,
}

struct Booth {
    quad: Quad,
    dry: Dry,
    sides: [Side; 2],
    /// What goes to the walls and comes back.
    rooms: [Delay; 2],
    dice: Noise,
    /// Where the body is, to the front and to a side, and where it goes.
    sway: [[f64; 2]; 2],
    gain: Ramp,
    push: Ramp,
    level: Ramp,
}

fn all(filters: &[Option<Biquad>], states: &mut [BiquadState], x: f64) -> f64 {
    filters.iter().zip(states).fold(x, |x, (f, s)| f.as_ref().map_or(x, |f| f.tick(s, x)))
}

impl Processor for Booth {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let made = &MADE[g(P::mic) as usize];
        // the body takes a second or so to go from one place to another
        let k = pole(0.35, sr / BLOCK as f64);
        for sway in &mut self.sway {
            sway[0] += (self.dice.tick() - sway[0]) * k;
            sway[1] += (sway[0] - sway[1]) * k;
        }
        // as slow as it is, little is left of the dice
        let far = (2.0 / k).sqrt() * g(P::moves);
        let [ahead, aside] = self.sway.map(|s| (s[1] * far).clamp(-1.0, 1.0));
        let set = g(P::near) / 100.0;
        let near = set * (0.6 * ahead).exp();
        let angle = (g(P::angle) + 30.0 * aside).abs().min(90.0);
        let front = [made.front, 0.0, 0.5, 1.0][g(P::shape) as usize];
        // a mouth is a point: near it the pressure changes fast from one face to
        // the other, and more the slower it moves
        let lean = front * SOUND * angle.to_radians().cos();
        let [zero, end] = [near, MEASURED].map(|r| lean / (r + INSIDE) / sr);
        let color = made.color(1.0, sr);
        let before = match g(P::from) as usize {
            0 => [None; 5],
            n => MADE[n - 1].color(-1.0, sr),
        };
        let top = made.ends[1].min(sr * 0.46);
        let ends = [Biquad::highpass(made.ends[0], 0.6, sr), Biquad::highpass(made.ends[0] * 0.8, 0.6, sr), Biquad::lowpass(top, 0.7, sr), Biquad::lowpass(top * 1.15, 0.7, sr)].map(Some);
        let turned = Biquad::shelf_q(-1.0, 6000.0, 0.6, -made.big * (angle / 90.0).powf(1.3), sr);
        let walls = g(P::walls);
        let echoes = ECHOES.map(|[way, left]| (way / SOUND * sr, left * walls * near / (near + way)));
        let dull = pole(1.0 / (std::f64::consts::TAU * 3500.0), sr);

        let (l, r) = inputs.audio(0);
        let mut heard = [*l, *r];
        // one step behind the other would be heard as steps
        let mut gains = [0.0; BLOCK];
        gains.iter_mut().zip(self.gain.to(set / near, BLOCK)).for_each(|(to, x)| *to = x);
        for ((x, side), room) in heard.iter_mut().zip(&mut self.sides).zip(&mut self.rooms) {
            for (x, gain) in x.iter_mut().zip(gains) {
                let mut y = all(&before, &mut side.before, *x);
                room.push(y);
                let back: f64 = if walls > 0.0 { echoes.iter().map(|(late, much)| room.read(*late) * much).sum() } else { 0.0 };
                side.dull += (back - side.dull) * dull;
                // (s + zero) / (s + end): more lows than where it was measured, or less
                let low = side.near;
                let flat = (y - low * end) / (1.0 + end * 0.5);
                side.near = low + flat;
                y = flat + (low + flat * 0.5) * zero;
                y = y * gain + side.dull;
                y = all(&color, &mut side.color, y);
                y = all(&ends, &mut side.ends, y);
                *x = turned.tick(&mut side.turned, y);
            }
        }
        let mut fine = self.quad.up(&heard[0], &heard[1]);
        let mut push = [0.0; BLOCK];
        push.iter_mut().zip(self.push.to(db_gain(g(P::push)) * made.soft, BLOCK)).for_each(|(to, x)| *to = x);
        for (x, side) in fine.iter_mut().zip(&mut self.sides) {
            for (i, x) in x.iter_mut().enumerate() {
                let k = push[i / 4].max(1e-4);
                *x = side.still.tick(bend(*x * k, made.lean) / k, 0.9999);
            }
        }
        let y = self.quad.down(&fine);
        // pushed, it is louder only in part
        let back = db(g(P::push).max(0.0) * made.soft * 0.25);
        let mix = g(P::mix);
        let out = &mut out[0];
        for (i, level) in self.level.to(db(g(P::level)) * back, BLOCK).enumerate() {
            let x = self.dry.tick(l[i], r[i]);
            let [a, b] = [0, 1].map(|c| x[c] + (y[c][i] * level - x[c]) * mix);
            (out.l[i], out.r[i]) = (a, b);
        }
    }
}

use super::circuits::*;
use super::donna::finish;
use super::voices::*;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use std::f64::consts::TAU;

const VOICES: usize = 10;
/// The sines of a voice.
pub const STARS: usize = 256;
const BETWEEN: &[&str] = &["side by side", "melted", "B opens A", "B hides A", "A falls to B"];
const LENSES: &[&str] = &["off", "low", "high", "band", "hole", "comb", "vowel"];
const STARTS: &[&str] = &["anywhere", "together"];

crate::params! {
    a_fall: lin("Falls", "Source A", 0.0, 30.0, 6.0, "dB/oct"),
    a_even: lin("Even ones", "Source A", 0.0, 1.0, 1.0, ""),
    a_every: whole("Only every", "Source A", 1.0, 12.0, 1.0, ""),
    a_place: lin("Touched at", "Source A", 0.02, 0.5, 0.2, ""),
    a_touch: lin("Touch", "Source A", 0.0, 1.0, 0.0, ""),
    a_space: lin("Space", "Source A", 0.25, 3.0, 1.0, "x"),
    a_stiff: lin("Stiff", "Source A", 0.0, 1.0, 0.0, ""),
    a_uneven: lin("Uneven", "Source A", 0.0, 1.0, 0.0, ""),
    b_semi: lin("Tune", "Source B", -36.0, 36.0, 0.0, "st"),
    b_fine: lin("Fine", "Source B", -100.0, 100.0, 4.0, "ct"),
    b_fall: lin("Falls", "Source B", 0.0, 30.0, 9.0, "dB/oct"),
    b_even: lin("Even ones", "Source B", 0.0, 1.0, 0.0, ""),
    b_every: whole("Only every", "Source B", 1.0, 12.0, 1.0, ""),
    b_place: lin("Touched at", "Source B", 0.02, 0.5, 0.2, ""),
    b_touch: lin("Touch", "Source B", 0.0, 1.0, 0.0, ""),
    b_space: lin("Space", "Source B", 0.25, 3.0, 1.0, "x"),
    b_stiff: lin("Stiff", "Source B", 0.0, 1.0, 0.0, ""),
    b_uneven: lin("Uneven", "Source B", 0.0, 1.0, 0.0, ""),
    between: choice("Between them", "Between A and B", BETWEEN, 0),
    mix: lin("How much", "Between A and B", 0.0, 1.0, 0.4, ""),
    near: lin("Reach", "Between A and B", 0.05, 6.0, 1.0, "st"),
    m_env: lin("Env 2", "Between A and B", -1.0, 1.0, 0.0, ""),
    m_lfo: lin("LFO", "Between A and B", -1.0, 1.0, 0.0, ""),
    lens: choice("Lens", "Lens", LENSES, 1),
    cutoff: log("Cutoff", "Lens", 20.0, 18000.0, 2400.0, "Hz"),
    peak: lin("Reso", "Lens", 0.0, 1.0, 0.2, ""),
    slope: lin("Slope", "Lens", 3.0, 120.0, 18.0, "dB/oct"),
    f_env: lin("Env 2", "Lens", -8.0, 8.0, 1.5, "oct"),
    f_lfo: lin("LFO", "Lens", -4.0, 4.0, 0.0, "oct"),
    f_key: lin("Keyboard", "Lens", 0.0, 1.0, 0.5, ""),
    w_deep: lin("Depth", "Waves through it", 0.0, 1.0, 0.0, ""),
    w_many: lin("How many", "Waves through it", 0.1, 8.0, 1.5, "/oct"),
    w_rate: lin("They go up", "Waves through it", -4.0, 4.0, 0.2, "Hz"),
    loose: lin("Loose", "Each sine", 0.0, 1.0, 0.1, ""),
    crowd: lin("Crowd", "Each sine", 0.0, 1.0, 0.25, ""),
    wide: lin("Wide", "Each sine", 0.0, 1.0, 0.5, ""),
    late: lin("High ones late", "Each sine", 0.0, 1.0, 0.0, ""),
    leave: lin("High ones leave", "Each sine", 0.0, 1.0, 0.1, ""),
    start: choice("They start", "Each sine", STARTS, 0),
    a_attack: log("Attack", "Amp env", 0.001, 10.0, 0.005, "s"),
    a_decay: log("Decay", "Amp env", 0.005, 20.0, 1.5, "s"),
    a_sustain: lin("Sustain", "Amp env", 0.0, 1.0, 0.8, ""),
    a_release: log("Release", "Amp env", 0.005, 20.0, 0.4, "s"),
    f_attack: log("Attack", "Env 2", 0.001, 10.0, 0.003, "s"),
    f_decay: log("Decay", "Env 2", 0.005, 20.0, 0.8, "s"),
    f_sustain: lin("Sustain", "Env 2", 0.0, 1.0, 0.2, ""),
    f_release: log("Release", "Env 2", 0.005, 20.0, 0.4, "s"),
    lfo: choice("Wave", "LFO", SLOW, 0),
    sync: choice("Sync", "LFO", SYNCS, 0),
    rate: log("Rate", "LFO", 0.02, 50.0, 0.3, "Hz"),
    vibrato: lin("To pitch", "LFO", 0.0, 1.0, 0.0, ""),
    mode: choice("Mode", "Voices", MODES, 0),
    glide: log("Glide", "Voices", 0.001, 3.0, 0.001, "s"),
    vel: lin("Velocity", "Voices", 0.0, 1.0, 0.6, ""),
    v_bright: lin("Vel > lens", "Voices", 0.0, 4.0, 1.0, "oct"),
    bend: whole("Bend", "Voices", 0.0, 24.0, 2.0, "st"),
    chorus: lin("Chorus", "Effects", 0.0, 1.0, 0.0, ""),
    echo: lin("Echo", "Effects", 0.0, 1.0, 0.0, ""),
    e_time: choice("Echo time", "Effects", SYNCS, 8),
    e_back: lin("Repeats", "Effects", 0.0, 0.9, 0.4, ""),
    hall: lin("Hall", "Effects", 0.0, 1.0, 0.15, ""),
    level: lin("Level", "Effects", -60.0, 6.0, -6.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "lightyear",
    title: "Lightyear",
    about: "Adds up to 256 sines for each note, and each one is moved by itself, so nothing folds back and a filter can have any shape. There are two sources: `falls` is how fast the high sines get weaker (6 is a saw), `even ones` at 0 makes it hollow, `touched at` is where a string would be plucked, `space` and `stiff` take the sines away from the harmonics. `between` says what the sources do to each other: `melted` goes from one to the other, `B opens A` lets through only what is near a sine of B (try it with B at another note), `B hides A` the contrary, and `A falls to B` pulls the sines of A to the nearest ones of B until a noise is a chord. `lens` is a filter drawn over the sines, `waves through it` ripples that climb without end.",
    color: [40, 62, 110],
    params: PARAMS,
    inputs: &[cv("cutoff_cv"), cv("pitch_cv"), cv("mix_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Lightyear { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32)).collect(), lfo: Slow::new(23), wave: 0.0, tail: Tail::new(sr), hall: Hall::new(sr), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "First light", group: "Pads", params: "a_attack=0.8 a_release=2 between=melted mix=0.3 m_lfo=0.4 b_every=2 cutoff=1500 w_deep=0.5 crowd=0.6 wide=0.8 hall=0.5" },
    Preset { name: "Aurora", group: "Pads", params: "a_fall=3 a_attack=1.2 a_release=2.5 lens=band slope=9 cutoff=900 f_lfo=1.2 rate=0.08 w_deep=0.9 w_many=2.5 w_rate=0.15 crowd=0.7 wide=1 hall=0.7 level=-2" },
    Preset { name: "Noise becomes a chord", group: "Pads", params: "a_fall=4 a_space=0.27 a_uneven=0.5 loose=1 between=A_falls_to_B mix=0 m_env=1 near=6 f_attack=2.5 f_decay=10 f_sustain=1 f_env=0 a_attack=0.4 a_release=2 b_even=1 lens=low cutoff=2500 hall=0.6" },
    Preset { name: "Through the other door", group: "Pads", params: "a_fall=3 between=B_opens_A mix=1 b_semi=7 b_even=1 near=1.5 a_attack=0.3 a_release=1.5 cutoff=4000 hall=0.4 level=-13" },
    Preset { name: "Glass moons", group: "Bells", params: "a_fall=9 a_space=1.41 a_stiff=0.2 a_decay=5 a_sustain=0 a_release=3 leave=0.5 lens=off mix=0.3 b_space=2.76 b_semi=12 wide=0.9 hall=0.5" },
    Preset { name: "Long bar", group: "Bells", params: "a_fall=5 a_space=1.83 a_stiff=0.6 a_every=2 a_decay=4 a_sustain=0 a_release=2 leave=0.7 lens=off mix=0 loose=0 crowd=0.1 hall=0.3 echo=0.2 level=-8" },
    Preset { name: "Plucked by light", group: "Keys", params: "a_touch=1 a_place=0.13 a_stiff=0.06 a_decay=2.5 a_sustain=0 leave=0.6 start=together mix=0.2 cutoff=6000 crowd=0.1 hall=0.25" },
    Preset { name: "Hollow piano", group: "Keys", params: "a_fall=8 a_even=0.4 a_stiff=0.12 a_decay=3.5 a_sustain=0 leave=0.45 mix=0.35 b_semi=12 b_even=1 cutoff=3000 f_env=1 crowd=0.3 hall=0.25" },
    Preset { name: "Someone out there", group: "Voices", params: "a_fall=4 lens=vowel cutoff=700 peak=0.8 f_env=0 f_lfo=1.4 rate=0.15 a_attack=0.25 a_release=0.8 crowd=0.6 loose=0.3 vibrato=0.03 hall=0.5 level=-2" },
    Preset { name: "A thousand cuts", group: "Leads", params: "a_fall=3 lens=low slope=110 peak=0.7 cutoff=700 f_env=4 f_decay=0.35 crowd=0.35 start=together mode=legato glide=0.06 echo=0.3 level=-6" },
    Preset { name: "Heavy planet", group: "Basses", params: "a_fall=5 slope=60 cutoff=260 f_env=2.5 f_decay=0.3 f_sustain=0.1 peak=0.5 mix=0 start=together loose=0 crowd=0.05 wide=0.1 mode=mono hall=0 level=-3" },
    Preset { name: "Orbit", group: "Rhythm", params: "a_fall=4 w_deep=1 w_many=1 w_rate=2 between=B_hides_A mix=0.8 m_lfo=0.8 lfo=square sync=1/8 b_semi=5 near=1 cutoff=5000 echo=0.3 hall=0.2 level=-3" },
];

/// What a source is: from its fall to how uneven.
fn source(q: &[f64], n: usize, stars: &Stars, ratio: &mut [f64], amp: &mut [f64]) {
    let fall = -q[0] / (20.0 * 2f64.log10());
    let every = q[2] as usize;
    for i in 0..n {
        let h = (i + 1) as f64;
        // stiff as a bar: the high ones run away
        ratio[i] = 1.0 + (h - 1.0) * q[5] * (1.0 + q[6] * q[6] * h * 0.05).sqrt();
        let mut a = (stars.log[i] * fall).exp2();
        if i % 2 == 1 {
            a *= q[1];
        }
        if every > 1 && i > 0 && !i.is_multiple_of(every) {
            a = 0.0;
        }
        a *= 1.0 - q[4] + q[4] * sine((h * q[3] * 0.5).fract()).abs();
        amp[i] = a * (1.0 + q[7] * (stars.luck[i][0] * 1.6 - 0.4)).max(0.0);
    }
}

/// What does not change from one note to another.
struct Stars {
    /// The logarithm of each number, in octaves.
    log: [f64; STARS],
    luck: [[f64; 4]; STARS],
}

fn stars() -> &'static Stars {
    static ALL: std::sync::OnceLock<Stars> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut noise = Noise::new(4242);
        Stars { log: std::array::from_fn(|i| ((i + 1) as f64).log2()), luck: std::array::from_fn(|_| std::array::from_fn(|_| noise.tick())) }
    })
}

/// How each sine is now.
struct Sky {
    ratio: [f64; STARS],
    amp: [f64; STARS],
}

/// What moves the sines of a note: the second envelope, the slow wave, its
/// velocity, how long it has been and where the waves through it are.
#[derive(Default)]
struct Moved {
    env: f64,
    lfo: f64,
    vel: f64,
    age: f64,
    wave: f64,
    cutoff: f64,
    mix: f64,
}

fn look(p: &[f64], pitch: f64, m: &Moved, sky: &mut Sky) {
    let g = |i: P| p[i as usize];
    let stars = stars();
    let base = hertz(pitch);
    let way = g(P::between) as usize;
    let mix = (g(P::mix) + g(P::m_env) * m.env + g(P::m_lfo) * m.lfo * 0.5 + m.mix).clamp(0.0, 1.0);
    let (a, b) = (&p[P::a_fall as usize..], &p[P::b_fall as usize..]);
    let up = ((g(P::b_semi) + g(P::b_fine) / 100.0) / 12.0).exp2();
    let half = STARS / 2;
    let mut other = Sky { ratio: [0.0; STARS], amp: [0.0; STARS] };
    if way == 0 {
        source(a, half, stars, &mut sky.ratio, &mut sky.amp);
        source(b, half, stars, &mut other.ratio, &mut other.amp);
        for i in 0..half {
            sky.amp[i] *= 1.0 - mix;
            (sky.ratio[half + i], sky.amp[half + i]) = (other.ratio[i] * up, other.amp[i] * mix);
        }
    } else {
        source(a, STARS, stars, &mut sky.ratio, &mut sky.amp);
        source(b, STARS, stars, &mut other.ratio, &mut other.amp);
        if way == 1 {
            for i in 0..STARS {
                sky.ratio[i] += (other.ratio[i] * up - sky.ratio[i]) * mix;
                sky.amp[i] += (other.amp[i] - sky.amp[i]) * mix;
            }
        } else if mix > 0.0 {
            // both go up, so the nearest one is never behind
            let mut k = 0;
            let reach = 12.0 / g(P::near);
            for i in 0..STARS {
                let at = sky.ratio[i];
                while k + 1 < STARS && (other.ratio[k + 1] * up - at).abs() <= (other.ratio[k] * up - at).abs() {
                    k += 1;
                }
                let to = other.ratio[k] * up;
                let far = (at.max(1e-3) / to).log2() * reach;
                let near = (-far * far).exp();
                match way {
                    2 => sky.amp[i] *= 1.0 - mix + mix * near,
                    3 => sky.amp[i] *= 1.0 - mix * near,
                    _ => sky.ratio[i] += (to - at) * if g(P::near) >= 5.99 { mix } else { mix * near },
                }
            }
        }
    }
    let lens = g(P::lens) as usize;
    let center = (g(P::cutoff) / 20.0).log2() + g(P::f_env) * m.env + g(P::f_lfo) * m.lfo + g(P::f_key) * (pitch - 60.0) / 12.0 + g(P::v_bright) * (m.vel - 0.7) + m.cutoff;
    let center = center.clamp(0.0, 10.0);
    let (slope, peak) = (g(P::slope) / 6.02, g(P::peak));
    let bump = peak * peak * 5.0;
    // three hills whose place goes with the cutoff, from o to i
    let mouth = ((center - 3.0) / 4.0).clamp(0.0, 1.0);
    let hills = [4.3 + 0.9 * (mouth * TAU * 0.5).sin(), 5.1 + 1.9 * mouth, 7.05 + 0.3 * mouth];
    let (deep, many) = (g(P::w_deep), g(P::w_many));
    let (late, leave) = (g(P::late), g(P::leave));
    let bottom = (base / 20.0).log2();
    for i in 0..STARS {
        if sky.amp[i] <= 0.0 {
            continue;
        }
        let ratio = sky.ratio[i].max(1e-3);
        let over = ratio.log2();
        let octave = bottom + over;
        let off = octave - center;
        let shape = |x: f64| if x > 0.0 { (-x * slope).exp2() } else { 1.0 };
        let hill = |x: f64, wide: f64| (-(x / wide) * (x / wide)).exp();
        let mut k = match lens {
            0 => 1.0,
            1 => shape(off) + bump * hill(off, 0.18),
            2 => shape(-off) + bump * hill(off, 0.18),
            3 => shape(off.abs() - 0.15) * (1.0 + bump * 0.5),
            4 => 1.0 - hill(off, 0.15 + (1.0 - peak) * 1.2),
            5 => {
                // teeth at the multiples of the cutoff
                let tooth = 0.5 + 0.5 * sine(((off.exp2() + 0.25) % 1.0).abs());
                1.0 - (0.4 + 0.6 * peak) * (1.0 - tooth * tooth)
            }
            _ => 0.12 * (1.0 - peak) + hills.iter().zip([1.0, 0.7, 0.45]).map(|(at, a)| a * hill(octave - at, 0.42 - 0.24 * peak)).sum::<f64>() * 1.6,
        };
        if deep > 0.0 {
            let x = octave * many - m.wave;
            k *= 1.0 - deep * (0.5 + 0.5 * sine(x - x.floor()));
        }
        if leave > 0.0 {
            k *= (-m.age * leave * leave * ratio.min(200.0) * 1.5).exp();
        }
        if late > 0.0 {
            k *= (m.age / (0.002 + late * late * over.max(0.0) * 0.6)).min(1.0);
        }
        sky.amp[i] *= k;
    }
}

/// The frequencies and the levels in decibels of a note as the knobs are, for
/// drawing them.
pub fn seen(values: &[f64], pitch: f64) -> Vec<(f64, f64)> {
    let mut sky = Sky { ratio: [0.0; STARS], amp: [0.0; STARS] };
    look(values, pitch, &Moved { vel: 0.7, env: values[P::f_sustain as usize], ..Default::default() }, &mut sky);
    (0..STARS).map(|i| (hertz(pitch) * sky.ratio[i], 20.0 * sky.amp[i].max(1e-9).log10())).collect()
}

struct Voice {
    re: [f64; STARS],
    im: [f64; STARS],
    left: [f64; STARS],
    right: [f64; STARS],
    luck: f64,
    env: Env,
    second: Env,
    age: f64,
    loud: f64,
    fresh: bool,
}

impl Voice {
    fn new(i: u32) -> Self {
        Voice { re: [0.0; STARS], im: [0.0; STARS], left: [0.0; STARS], right: [0.0; STARS], luck: Noise::new(i * 71 + 1).tick(), env: Env::default(), second: Env::default(), age: 0.0, loud: 0.0, fresh: true }
    }
}

struct Lightyear {
    keys: Keys,
    voices: Vec<Voice>,
    lfo: Slow,
    wave: f64,
    tail: Tail,
    hall: Hall,
    level: Ramp,
}

impl Processor for Lightyear {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let stars = stars();
        let (voices, mode) = mode(g(P::mode), VOICES);
        let lfo = self.lfo.follow(g(P::lfo) as usize, g(P::sync), g(P::rate), cx);
        let bend = inputs.cv(1) + cx.bend * g(P::bend) / 2.0 + lfo * (g(P::vibrato) + cx.wheel * 0.15).powi(2) * 6.0;
        self.wave = (self.wave + g(P::w_rate) * BLOCK as f64 / sr).rem_euclid(1.0);
        let envs = [EnvCoef::new(0, &p[P::a_attack as usize..], 1.0, sr), EnvCoef::new(0, &p[P::f_attack as usize..], 1.0, sr)];
        // the parts of the block at which each voice starts
        for e in cx.notes {
            let all = &mut self.voices;
            if let Some(i) = self.keys.hear(e, voices, mode, |i| all[i].env.level) {
                let v = &mut all[i];
                if v.env.level < 1e-4 {
                    v.fresh = true;
                    v.loud = 0.0;
                }
                v.age = 0.0;
                v.env.trigger();
                v.second.trigger();
            }
        }
        for _ in 0..BLOCK / PART {
            self.keys.slide(g(P::glide), sr);
        }
        let mut both = [[0.0; BLOCK]; 2];
        let mut sky = Sky { ratio: [0.0; STARS], amp: [0.0; STARS] };
        let (loose, crowd, wide) = (g(P::loose).powi(2), g(P::crowd), g(P::wide));
        for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
            if !key.gate && v.env.level < 1e-5 {
                continue;
            }
            for _ in 0..BLOCK {
                v.second.tick(key.gate, &envs[1]);
            }
            v.age += BLOCK as f64 / sr;
            let pitch = key.pitch + bend;
            look(p, pitch, &Moved { env: v.second.level, lfo, vel: key.vel, age: v.age, wave: self.wave, cutoff: inputs.cv(0) * 4.0, mix: inputs.cv(2) }, &mut sky);
            let base = hertz(pitch) / sr;
            let (mut cos, mut sin, mut dl, mut dr) = ([0.0; STARS], [0.0; STARS], [0.0; STARS], [0.0; STARS]);
            let mut last = 0;
            let grow = 1.0 / BLOCK as f64;
            for i in 0..STARS {
                let luck = &stars.luck[i];
                let own = if loose > 0.0 && i > 0 { 1.0 + loose * 0.03 * (luck[1] + v.luck * luck[2]) } else { 1.0 };
                let f = base * sky.ratio[i] * own;
                // they leave before the end, so that nothing jumps
                let mut a = sky.amp[i] * ((0.47 - f) * 40.0).clamp(0.0, 1.0);
                if a < 2e-5 && v.left[i].abs() + v.right[i].abs() < 2e-5 {
                    (v.left[i], v.right[i]) = (0.0, 0.0);
                    if v.fresh {
                        (v.re[i], v.im[i]) = (0.0, 0.0);
                    }
                    // it still turns, for when it comes back
                    if v.re[i] == 0.0 {
                        let at = if g(P::start) > 0.5 { 0.0 } else { luck_phase(luck[3], v.luck) };
                        (v.im[i], v.re[i]) = (at * TAU).sin_cos();
                    }
                    continue;
                }
                if v.fresh {
                    let at = if g(P::start) > 0.5 { 0.0 } else { luck_phase(luck[3], v.luck) };
                    (v.im[i], v.re[i]) = (at * TAU).sin_cos();
                }
                if crowd > 0.0 {
                    let t = v.age * (0.3 + 2.4 * luck[2].abs()) * (0.4 + crowd) + luck[1] + v.luck;
                    a *= 1.0 + crowd * 0.8 * sine(t - t.floor());
                }
                let side = luck[0] * wide * if i == 0 { 0.1 } else { 1.0 };
                let [l, r] = [a * (1.0 - side), a * (1.0 + side)];
                (dl[i], dr[i]) = ((l - v.left[i]) * grow, (r - v.right[i]) * grow);
                (sin[i], cos[i]) = (f.min(0.49) * TAU).sin_cos();
                last = i + 1;
            }
            v.fresh = false;
            // eight by eight, so that the machine does them together
            let last = last.div_ceil(8) * 8;
            let loud = 0.22 * (1.0 - g(P::vel) + g(P::vel) * key.vel);
            let step = (loud - v.loud) / BLOCK as f64;
            for t in 0..BLOCK {
                let (mut l, mut r) = ([0.0; 8], [0.0; 8]);
                for (((((((re, im), c), s), al), ar), dl), dr) in v.re[..last].chunks_exact_mut(8).zip(v.im[..last].chunks_exact_mut(8)).zip(cos[..last].chunks_exact(8)).zip(sin[..last].chunks_exact(8)).zip(v.left[..last].chunks_exact_mut(8)).zip(v.right[..last].chunks_exact_mut(8)).zip(dl[..last].chunks_exact(8)).zip(dr[..last].chunks_exact(8)) {
                    for k in 0..8 {
                        let x = re[k] * c[k] - im[k] * s[k];
                        im[k] = re[k] * s[k] + im[k] * c[k];
                        re[k] = x;
                        al[k] += dl[k];
                        ar[k] += dr[k];
                        l[k] += im[k] * al[k];
                        r[k] += im[k] * ar[k];
                    }
                }
                v.loud += step;
                let e = v.env.tick(key.gate, &envs[0]) * v.loud;
                both[0][t] += l.iter().sum::<f64>() * e;
                both[1][t] += r.iter().sum::<f64>() * e;
            }
            // what is lost by rounding is given back; those that wait do not turn
            for i in 0..last {
                let k = 1.5 - 0.5 * (v.re[i] * v.re[i] + v.im[i] * v.im[i]);
                if cos[i] != 0.0 {
                    (v.re[i], v.im[i]) = (v.re[i] * k, v.im[i] * k);
                } else {
                    let at = luck_phase(stars.luck[i][3], v.luck);
                    (v.im[i], v.re[i]) = (at * TAU).sin_cos();
                }
            }
        }
        finish(&mut both, &mut self.tail, &mut self.hall, cx, [g(P::chorus), 0.6, g(P::echo), g(P::e_time), g(P::e_back), g(P::hall)]);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }
}

fn luck_phase(a: f64, b: f64) -> f64 {
    a * 0.5 + b
}

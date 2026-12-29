use super::circuits::*;
use super::donna::finish;
use super::sampler::Reader;
use super::voices::*;
use super::waves::{Cycle, NAMES, WAVES};
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, NoteEvent, Processor, SAID, Signal};
use crate::project::Module;

const VOICES: usize = 12;
const EACH: usize = P::b_sound as usize;
const PATHS: &[&str] = &["still", "circle", "eight", "corner to corner", "there and back", "wander"];
const GATES: &[&str] = &["off", "x-x-x-x-", "xxx-xxx-", "x--x--x-", "xx-xx-x-", "x-xx-xx-", "xxxxxx-x", "-xxx-xxx", "x---x-x-"];
/// Nothing, the calculated waves, and the recorded instruments of the library.
pub const SOUNDS: &[&str] = &[
    "off", "wave saw", "wave square", "wave triangle", "wave sine", "wave bright", "wave piano", "wave glass", "wave harpsichord", "wave bass", "wave sub", "wave voice", "wave metal", "wave organ",
    "wave bright organ", "wave strings 1", "wave strings 2", "wave strings 3", "wave steel guitar", "wave brass", "wave muted brass", "wave sax", "wave trumpet", "wave marimba 1", "wave marimba 2",
    "wave guitar", "wave harp", "wave vibes 1", "wave vibes 2", "wave bell 1", "wave bell 2", "wave rough 1", "wave rough 2", "wave swarm", "wave noise", "grand", "upright", "tines", "harpsichord",
    "church", "chapel", "accordion", "nylon", "archtop", "electric", "electric_mute", "bass", "upright_bass", "timpani", "marimba", "vibes", "xylophone", "glockenspiel", "bells", "handbells",
    "violins", "violins_spic", "violins_pizz", "violins_trem", "violas", "violas_spic", "violas_pizz", "violas_trem", "cellos", "cellos_spic", "cellos_pizz", "cellos_trem", "basses", "basses_spic",
    "basses_pizz", "basses_trem", "violin", "cello", "harp", "strings", "strings_spic", "strings_pizz", "strings_trem", "trumpet", "trumpet_stac", "horn", "horn_stac", "trombone", "trombone_stac",
    "tuba", "tuba_stac", "brass", "brass_stac", "flute", "flute_stac", "oboe", "oboe_stac", "clarinet", "clarinet_stac", "bassoon", "bassoon_stac", "piccolo", "sax", "recorder", "winds", "kalimba",
    "steelpan", "dantranh", "zither", "erhu", "harmonica",
];
/// Where the recorded ones start.
const RECORDED: usize = NAMES.len() + 3;

crate::params! {
    a_sound: choice("Sound", "Layer A", SOUNDS, 35),
    a_semi: whole("Tune", "Layer A", -36.0, 36.0, 0.0, "st"),
    a_fine: lin("Fine", "Layer A", -100.0, 100.0, 0.0, "ct"),
    a_wide: lin("Wide", "Layer A", 0.0, 1.0, 0.5, ""),
    a_cutoff: log("Cutoff", "Layer A", 40.0, 18000.0, 18000.0, "Hz"),
    a_env: lin("Env 2", "Layer A", -6.0, 6.0, 0.0, "oct"),
    a_rise: log("Rise", "Layer A", 0.001, 10.0, 0.003, "s"),
    a_fall: log("Fall", "Layer A", 0.05, 30.0, 30.0, "s"),
    a_pan: lin("Pan", "Layer A", -1.0, 1.0, 0.0, ""),
    a_level: lin("Level", "Layer A", -60.0, 6.0, 0.0, "dB"),
    b_sound: choice("Sound", "Layer B", SOUNDS, 33),
    b_semi: whole("Tune", "Layer B", -36.0, 36.0, 0.0, "st"),
    b_fine: lin("Fine", "Layer B", -100.0, 100.0, 0.0, "ct"),
    b_wide: lin("Wide", "Layer B", 0.0, 1.0, 0.5, ""),
    b_cutoff: log("Cutoff", "Layer B", 40.0, 18000.0, 2500.0, "Hz"),
    b_env: lin("Env 2", "Layer B", -6.0, 6.0, 0.0, "oct"),
    b_rise: log("Rise", "Layer B", 0.001, 10.0, 0.003, "s"),
    b_fall: log("Fall", "Layer B", 0.05, 30.0, 30.0, "s"),
    b_pan: lin("Pan", "Layer B", -1.0, 1.0, 0.0, ""),
    b_level: lin("Level", "Layer B", -60.0, 6.0, 0.0, "dB"),
    c_sound: choice("Sound", "Layer C", SOUNDS, 74),
    c_semi: whole("Tune", "Layer C", -36.0, 36.0, 0.0, "st"),
    c_fine: lin("Fine", "Layer C", -100.0, 100.0, 0.0, "ct"),
    c_wide: lin("Wide", "Layer C", 0.0, 1.0, 0.5, ""),
    c_cutoff: log("Cutoff", "Layer C", 40.0, 18000.0, 18000.0, "Hz"),
    c_env: lin("Env 2", "Layer C", -6.0, 6.0, 0.0, "oct"),
    c_rise: log("Rise", "Layer C", 0.001, 10.0, 0.003, "s"),
    c_fall: log("Fall", "Layer C", 0.05, 30.0, 30.0, "s"),
    c_pan: lin("Pan", "Layer C", -1.0, 1.0, 0.0, ""),
    c_level: lin("Level", "Layer C", -60.0, 6.0, 0.0, "dB"),
    d_sound: choice("Sound", "Layer D", SOUNDS, 11),
    d_semi: whole("Tune", "Layer D", -36.0, 36.0, 0.0, "st"),
    d_fine: lin("Fine", "Layer D", -100.0, 100.0, 0.0, "ct"),
    d_wide: lin("Wide", "Layer D", 0.0, 1.0, 0.5, ""),
    d_cutoff: log("Cutoff", "Layer D", 40.0, 18000.0, 6000.0, "Hz"),
    d_env: lin("Env 2", "Layer D", -6.0, 6.0, 0.0, "oct"),
    d_rise: log("Rise", "Layer D", 0.001, 10.0, 0.003, "s"),
    d_fall: log("Fall", "Layer D", 0.05, 30.0, 30.0, "s"),
    d_pan: lin("Pan", "Layer D", -1.0, 1.0, 0.0, ""),
    d_level: lin("Level", "Layer D", -60.0, 6.0, 0.0, "dB"),
    x: lin("Left, right", "The point", 0.0, 1.0, 0.3, ""),
    y: lin("Up, down", "The point", 0.0, 1.0, 0.3, ""),
    path: choice("Path", "The point", PATHS, 0),
    p_sync: choice("Sync", "The point", SYNCS, 0),
    p_rate: log("Rate", "The point", 0.01, 20.0, 0.1, "Hz"),
    p_size: lin("Size", "The point", 0.0, 1.0, 0.5, ""),
    p_env: lin("Env 2 > right", "The point", -1.0, 1.0, 0.0, ""),
    p_vel: lin("Velocity > down", "The point", -1.0, 1.0, 0.0, ""),
    p_wheel: lin("Wheel > right", "The point", -1.0, 1.0, 0.0, ""),
    arp: choice("Order", "Arpeggio", ARPS, 0),
    a_step: choice("Step", "Arpeggio", SYNCS, 3),
    a_oct: whole("Octaves", "Arpeggio", 1.0, 4.0, 1.0, ""),
    a_gate: lin("Gate", "Arpeggio", 0.05, 1.0, 0.7, ""),
    g_way: choice("Cut", "Gate", GATES, 0),
    g_step: choice("Step", "Gate", SYNCS, 3),
    g_deep: lin("Depth", "Gate", 0.0, 1.0, 1.0, ""),
    g_soft: lin("Softness", "Gate", 0.0, 1.0, 0.2, ""),
    filter: choice("Type", "Filter", SIEVES, 0),
    cutoff: log("Cutoff", "Filter", 20.0, 18000.0, 8000.0, "Hz"),
    reso: lin("Reso", "Filter", 0.0, 1.0, 0.2, ""),
    f_env: lin("Env 2", "Filter", -8.0, 8.0, 0.0, "oct"),
    f_wheel: lin("Wheel", "Filter", -6.0, 6.0, 0.0, "oct"),
    e1_attack: log("Attack", "Amp env", 0.001, 10.0, 0.002, "s"),
    e1_decay: log("Decay", "Amp env", 0.005, 20.0, 1.0, "s"),
    e1_sustain: lin("Sustain", "Amp env", 0.0, 1.0, 1.0, ""),
    e1_release: log("Release", "Amp env", 0.005, 20.0, 0.3, "s"),
    e2_attack: log("Attack", "Env 2", 0.001, 10.0, 0.002, "s"),
    e2_decay: log("Decay", "Env 2", 0.005, 20.0, 0.6, "s"),
    e2_sustain: lin("Sustain", "Env 2", 0.0, 1.0, 0.2, ""),
    e2_release: log("Release", "Env 2", 0.005, 20.0, 0.3, "s"),
    mode: choice("Mode", "Voices", MODES, 0),
    glide: log("Glide", "Voices", 0.001, 3.0, 0.001, "s"),
    vel: lin("Velocity", "Voices", 0.0, 1.0, 0.6, ""),
    bend: whole("Bend", "Voices", 0.0, 24.0, 2.0, "st"),
    chorus: lin("Chorus", "Effects", 0.0, 1.0, 0.1, ""),
    echo: lin("Echo", "Effects", 0.0, 1.0, 0.0, ""),
    e_time: choice("Echo time", "Effects", SYNCS, 8),
    e_back: lin("Repeats", "Effects", 0.0, 0.9, 0.4, ""),
    hall: lin("Hall", "Effects", 0.0, 1.0, 0.25, ""),
    level: lin("Level", "Effects", -60.0, 12.0, -6.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "crossroads",
    title: "Crossroads",
    about: "Four layers, one in each corner of a square, and a point that says how much of each sounds: A up on the left, B up on the right, C down on the left and D down on the right. A layer is a recorded instrument of the library or a calculated wave (`wave ...`). The point stays, or goes by itself along a `path` in time with the song, and the envelope, the velocity, the wheel and the cables move it too, so that a chord is never still. With an arpeggio, and a `cut` in time: big sounds that are ready to play.",
    color: [86, 58, 34],
    params: PARAMS,
    inputs: &[cv("x_cv"), cv("y_cv"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Crossroads { keys: Keys::new(VOICES), voices: (0..VOICES).map(|i| Voice::new(i as u32, sr)).collect(), arp: Arp::new(31), turns: [0; 4], path: 0.0, wander: [0.0; 4], noise: Noise::new(8), at: [0.0; 2], gate: 1.0, clock: 0.0, tail: Tail::new(sr), hall: Hall::new(sr), level: Ramp::default() }),
};

const PRESETS: &[Preset] = &[
    Preset { name: "Grand and a sky", group: "Keys", params: "a_sound=grand b_sound=wave_swarm b_cutoff=1200 b_rise=0.6 c_sound=strings c_rise=0.4 d_sound=wave_voice d_rise=0.8 x=0.35 y=0.35 hall=0.4 e1_release=0.6" },
    Preset { name: "Tines in glass", group: "Keys", params: "a_sound=tines b_sound=glockenspiel b_semi=12 b_level=-8 c_sound=wave_glass c_cutoff=3000 d_sound=vibes x=0.3 y=0.3 path=circle p_size=0.4 p_rate=0.15 chorus=0.4 hall=0.3" },
    Preset { name: "Everybody plays", group: "Orchestra", params: "a_sound=strings b_sound=brass c_sound=winds d_sound=strings_trem x=0.4 y=0.35 p_vel=0.3 p_wheel=0.5 e1_attack=0.05 e1_release=0.5 hall=0.5 chorus=0" },
    Preset { name: "Hits of the orchestra", group: "Orchestra", params: "a_sound=strings_spic b_sound=brass_stac c_sound=strings_pizz d_sound=timpani d_semi=-12 x=0.45 y=0.4 hall=0.5 e1_release=0.6 chorus=0" },
    Preset { name: "The square turns", group: "Pads", params: "a_sound=violas_trem b_sound=wave_swarm b_cutoff=1800 c_sound=wave_glass c_cutoff=2500 d_sound=wave_voice x=0.5 y=0.5 path=circle p_sync=4_bars p_size=1 e1_attack=0.6 e1_release=1.8 hall=0.6 chorus=0.4" },
    Preset { name: "Slow weather", group: "Pads", params: "a_sound=wave_strings_1 a_cutoff=2200 b_sound=cellos c_sound=wave_swarm c_semi=12 c_cutoff=1500 c_level=-6 d_sound=wave_organ d_cutoff=1200 x=0.5 y=0.5 path=wander p_rate=0.12 p_size=0.9 e1_attack=1.2 e1_release=2.5 hall=0.7" },
    Preset { name: "Cut in eight", group: "Rhythm", params: "a_sound=wave_swarm a_cutoff=6000 b_sound=wave_bright b_cutoff=4000 c_sound=strings d_sound=wave_square d_semi=12 d_level=-8 x=0.4 y=0.3 g_way=x--x--x- filter=ladder_12 cutoff=2500 f_env=1 path=there_and_back p_sync=4_bars p_size=0.8 echo=0.25 hall=0.35" },
    Preset { name: "Neon stairs", group: "Rhythm", params: "a_sound=wave_saw a_cutoff=3500 b_sound=marimba c_sound=wave_square c_cutoff=2500 d_sound=kalimba x=0.4 y=0.4 arp=up a_oct=2 a_gate=0.5 path=eight p_sync=2_bars p_size=0.7 echo=0.35 hall=0.3 e1_release=0.15" },
    Preset { name: "Music box factory", group: "Rhythm", params: "a_sound=kalimba b_sound=glockenspiel b_semi=12 c_sound=marimba d_sound=harp x=0.5 y=0.5 arp=random a_oct=3 a_step=1/16 a_gate=1 path=wander p_rate=1 p_size=1 e1_release=1 echo=0.3 hall=0.4 chorus=0" },
    Preset { name: "Festival at night", group: "Leads", params: "a_sound=wave_swarm a_wide=0.8 a_cutoff=12000 b_sound=wave_swarm b_semi=12 b_wide=0.6 b_cutoff=9000 c_sound=wave_saw c_semi=-12 c_cutoff=5000 d_sound=wave_noise d_level=-18 x=0.4 y=0.35 echo=0.3 hall=0.45 e1_release=0.25" },
    Preset { name: "Choir of machines", group: "Voices", params: "a_sound=wave_voice a_wide=0.9 b_sound=wave_voice b_semi=12 b_wide=0.7 b_level=-5 c_sound=wave_strings_2 c_cutoff=2500 d_sound=wave_noise d_cutoff=2500 d_level=-20 x=0.35 y=0.35 path=circle p_rate=0.2 p_size=0.4 e1_attack=0.25 e1_release=1 hall=0.6 chorus=0.5" },
    Preset { name: "Two basses in one", group: "Basses", params: "a_sound=bass b_sound=wave_sub b_wide=0 c_sound=wave_saw c_cutoff=300 c_env=3 c_wide=0.2 d_sound=upright_bass x=0.4 y=0.35 mode=mono e2_decay=0.25 e2_sustain=0 hall=0 chorus=0" },
    Preset { name: "Guitars of nobody", group: "Plucked", params: "a_sound=nylon b_sound=wave_guitar b_fall=1.5 c_sound=zither c_level=-4 d_sound=dantranh d_level=-4 x=0.35 y=0.35 p_vel=0.4 echo=0.2 hall=0.35" },
];

/// The recorded sounds that its layers have.
pub fn picks(module: &Module) -> Vec<(u8, &'static str, &'static [u8])> {
    (0..4).filter_map(|n| {
        let i = module.get(&PARAMS[n * EACH]) as usize;
        Some((n as u8, *SOUNDS.get(i).filter(|_| i >= RECORDED)?, [].as_slice()))
    }).collect()
}

struct Layer {
    phases: [f64; 3],
    read: Option<(usize, Reader)>,
    /// How much of it there is: it rises and falls by itself.
    rise: f64,
    fall: f64,
    svf: [Svf; 2],
}

struct Voice {
    layers: [Layer; 4],
    sieves: [Sieve; 2],
    amp: Env,
    second: Env,
    noise: Noise,
    loud: f64,
    /// So that the end of a voice that is taken does not click.
    last: [f64; 2],
    rest: [f64; 2],
    share: [f64; 4],
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        let mut noise = Noise::new(i * 37 + 2);
        let layers = std::array::from_fn(|_| Layer { phases: std::array::from_fn(|_| noise.tick() * 0.5 + 0.5), read: None, rise: 0.0, fall: 1.0, svf: Default::default() });
        Voice { layers, sieves: [Sieve::new(sr), Sieve::new(sr)], amp: Env::default(), second: Env::default(), noise, loud: 0.0, last: [0.0; 2], rest: [0.0; 2], share: [0.0; 4] }
    }
}

struct Crossroads {
    keys: Keys,
    voices: Vec<Voice>,
    arp: Arp,
    turns: [usize; 4],
    path: f64,
    wander: [f64; 4],
    noise: Noise,
    at: [f64; 2],
    gate: f64,
    clock: f64,
    tail: Tail,
    hall: Hall,
    level: Ramp,
}

/// Starts a voice: of each recorded layer, the sample for this key and this
/// velocity, or the nearest one.
fn hear(keys: &mut Keys, voices: &mut [Voice], turns: &mut [usize; 4], e: &NoteEvent, p: &[f64], cx: &Context) {
    let (count, mode) = mode(p[P::mode as usize], VOICES);
    let Some(i) = keys.hear(e, count, mode, |i| voices[i].amp.level * (voices[i].last[0].abs() + voices[i].last[1].abs() + 0.01)) else { return };
    let v = &mut voices[i];
    v.rest = [v.rest[0] + v.last[0], v.rest[1] + v.last[1]];
    if v.amp.level < 1e-4 {
        v.sieves.iter_mut().for_each(Sieve::clear);
        v.loud = 0.0;
    }
    for (n, layer) in v.layers.iter_mut().enumerate() {
        (layer.rise, layer.fall, layer.svf, layer.read) = (0.0, 1.0, Default::default(), None);
        if (p[n * EACH] as usize) < RECORDED {
            continue;
        }
        let far = |z: &crate::project::Zone| {
            let key = (z.low as f64 - e.pitch as f64).max(e.pitch as f64 - z.high as f64).max(0.0);
            let vel = (z.soft as f64 - e.vel).max(e.vel - z.hard as f64).max(0.0);
            key * 10.0 + vel
        };
        let mine = || cx.zones.iter().enumerate().filter(|z| z.1.0.layer == n as u8);
        let near = mine().map(|z| far(&z.1.0)).fold(f64::MAX, f64::min);
        let same = mine().filter(|z| far(&z.1.0) <= near + 1e-6).count();
        if same > 0 {
            layer.read = mine().filter(|z| far(&z.1.0) <= near + 1e-6).nth(turns[n] % same).map(|(i, (zone, take))| (i, Reader::new(zone, take, 0.0)));
            turns[n] += 1;
        }
    }
    v.amp.trigger();
    v.second.trigger();
}

impl Processor for Crossroads {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let sr = cx.sr;
        let turn = self.path;
        self.path = (self.path + rate(g(P::p_sync), g(P::p_rate), cx) * BLOCK as f64 / sr).fract();
        if self.path < turn {
            self.wander = [self.wander[2], self.wander[3], self.noise.tick(), self.noise.tick()];
        }
        let size = g(P::p_size) * 0.5;
        let cos = |x: f64| sine((x + 0.25).fract());
        let there = 1.0 - (2.0 * self.path - 1.0).abs();
        let away = match g(P::path) as usize {
            0 => [0.0; 2],
            1 => [cos(self.path) * size, sine(self.path) * size],
            2 => [sine(self.path) * size, sine((self.path * 2.0).fract()) * size],
            3 => {
                // it stays in each corner, and goes to the next one along the side
                let at = self.path * 4.0;
                let go = ((at.fract() - 0.6) / 0.4).max(0.0);
                let go = go * go * (3.0 - 2.0 * go);
                let corner = |i: usize| [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]][i % 4];
                let (a, b): ([f64; 2], [f64; 2]) = (corner(at as usize), corner(at as usize + 1));
                [(a[0] + (b[0] - a[0]) * go) * size, (a[1] + (b[1] - a[1]) * go) * size]
            }
            4 => [(there * 2.0 - 1.0) * size, 0.0],
            _ => {
                let t = self.path * self.path * (3.0 - 2.0 * self.path);
                [0, 1].map(|k| (self.wander[k] + (self.wander[k + 2] - self.wander[k]) * t) * size * 1.6)
            }
        };
        self.at = [g(P::x) + away[0] + inputs.cv(0) + g(P::p_wheel) * cx.wheel, g(P::y) + away[1] + inputs.cv(1)];
        let bend = inputs.cv(2) + cx.bend * g(P::bend) / 2.0;
        let envs = [EnvCoef::new(0, &p[P::e1_attack as usize..], 1.0, sr), EnvCoef::new(0, &p[P::e2_attack as usize..], 1.0, sr)];
        let seconds = |sync: f64| (if steps(sync) > 0.0 { steps(sync) } else { 1.0 }) * cx.step_seconds * sr;
        let way = ArpWay { order: g(P::arp) as usize, octaves: g(P::a_oct) as usize, step: seconds(g(P::a_step)), gate: g(P::a_gate), of: 1, late: 0 };
        let calm = 1.0 - pole(0.002, sr);
        let sieve = g(P::filter) as usize;
        let mut both = [[0.0; BLOCK]; 2];
        let mut next = 0;
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                let e = cx.notes[next];
                next += 1;
                self.arp.hold(&e);
                if way.order == 0 {
                    hear(&mut self.keys, &mut self.voices, &mut self.turns, &e, p, cx);
                }
            }
            let (keys, voices, turns) = (&mut self.keys, &mut self.voices, &mut self.turns);
            if way.order > 0 {
                self.arp.go(&way, |e| hear(keys, voices, turns, &e, p, cx));
            } else {
                self.arp.quiet(|e| hear(keys, voices, turns, &e, p, cx));
            }
            self.keys.slide(g(P::glide), sr);
            for (key, v) in self.keys.keys.iter().zip(&mut self.voices) {
                if v.rest != [0.0; 2] {
                    for i in from..from + PART {
                        for s in 0..2 {
                            both[s][i] += v.rest[s];
                            v.rest[s] *= calm;
                        }
                    }
                    if v.rest[0].abs() + v.rest[1].abs() < 1e-7 {
                        v.rest = [0.0; 2];
                    }
                }
                if !key.gate && v.amp.level < 1e-5 {
                    v.last = [0.0; 2];
                    v.amp.level = 0.0;
                    continue;
                }
                for _ in 0..PART {
                    v.second.tick(key.gate, &envs[1]);
                }
                let env = v.second.level;
                let x = (self.at[0] + g(P::p_env) * env).clamp(0.0, 1.0);
                let y = (self.at[1] + g(P::p_vel) * (key.vel - 0.5) * 2.0).clamp(0.0, 1.0);
                let share = [(1.0 - x) * (1.0 - y), x * (1.0 - y), (1.0 - x) * y, x * y].map(f64::sqrt);
                let mut sum = [[0.0; PART]; 2];
                for (n, layer) in v.layers.iter_mut().enumerate() {
                    let q = &p[n * EACH..];
                    let sound = q[0] as usize;
                    let from_share = v.share[n];
                    v.share[n] = if v.loud == 0.0 { share[n] } else { from_share + (share[n] - from_share) * 0.2 };
                    if sound == 0 || (v.share[n] < 1e-4 && from_share < 1e-4) || layer.fall < 1e-5 {
                        continue;
                    }
                    let level = db(q[9]);
                    let sides = [level * (1.0 - q[8]).min(1.0), level * (1.0 + q[8]).min(1.0)];
                    let up = q[1] + q[2] / 100.0;
                    let rise = 1.0 / (q[6] * sr).max(1.0);
                    let fall = if q[7] > 29.9 { 1.0 } else { (-4.0 / (q[7] * sr)).exp() };
                    let open = q[4] * (q[5] * env).exp2();
                    let soft = (open < 17000.0).then(|| SvfCoef::new(open.clamp(30.0, 17000.0), 0.7, sr));
                    let wide = q[3];
                    let mut raw = [[0.0; PART]; 2];
                    if sound >= RECORDED {
                        let Some((at, read)) = &mut layer.read else { continue };
                        let Some((zone, take)) = cx.zones.get(*at) else {
                            layer.read = None;
                            continue;
                        };
                        let by = (((key.pitch + bend + up - zone.root as f64) / 12.0).exp2() * take.sr as f64 / sr).min(64.0);
                        let gain = db(zone.gain as f64);
                        let mut ended = false;
                        for i in 0..PART {
                            let Some([l, r]) = read.next(zone, take, by, 0.0, key.gate) else {
                                ended = true;
                                break;
                            };
                            // a half is as it was recorded
                            let (mid, side) = ((l + r) * 0.5, (l - r) * wide);
                            (raw[0][i], raw[1][i]) = ((mid + side) * gain, (mid - side) * gain);
                        }
                        if ended {
                            layer.read = None;
                        }
                    } else if sound == NAMES.len() + 2 {
                        for i in 0..PART {
                            let (a, b) = (v.noise.tick() * 0.3, v.noise.tick() * 0.3);
                            (raw[0][i], raw[1][i]) = (a, a + (b - a) * wide);
                        }
                    } else {
                        let swarm = sound == NAMES.len() + 1;
                        let cycle = &WAVES[if swarm { 0 } else { sound - 1 }];
                        let base = (hertz(key.pitch + bend + up) / sr).min(0.4);
                        let apart = wide * wide * if swarm { 0.45 } else { 0.14 } + if swarm { 0.05 } else { 0.0 };
                        let dt = [-1.0, 0.07, 0.93].map(|k| base * (k * apart / 12.0).exp2());
                        let mip = Cycle::mip(base * 1.03, 0.46);
                        for i in 0..PART {
                            let mut y = [0.0; 3];
                            for k in 0..3 {
                                layer.phases[k] = (layer.phases[k] + dt[k]).fract();
                                y[k] = cycle.read(mip, layer.phases[k]);
                            }
                            let one = y[1] * 0.24;
                            (raw[0][i], raw[1][i]) = (one + (y[0] * 0.19 + y[2] * 0.06) * wide.sqrt(), one + (y[2] * 0.19 + y[0] * 0.06) * wide.sqrt());
                        }
                    }
                    let step = (v.share[n] - from_share) / PART as f64;
                    for i in 0..PART {
                        layer.rise = (layer.rise + rise).min(1.0);
                        layer.fall *= fall;
                        let k = layer.rise * layer.fall * (from_share + step * i as f64);
                        for s in 0..2 {
                            let mut y = raw[s][i];
                            if let Some(soft) = &soft {
                                y = layer.svf[s].tick(y, soft).0;
                            }
                            sum[s][i] += y * sides[s] * k;
                        }
                    }
                }
                let octaves = g(P::f_env) * env + g(P::f_wheel) * cx.wheel;
                let coef = SieveCoef::new(sieve, g(P::cutoff) * octaves.exp2(), g(P::reso), 1.0, sr);
                let loud = 1.0 - g(P::vel) + g(P::vel) * key.vel;
                if v.loud == 0.0 {
                    v.loud = loud;
                }
                let step = (loud - v.loud) / PART as f64;
                for i in 0..PART {
                    v.loud += step;
                    let k = v.amp.tick(key.gate, &envs[0]) * v.loud;
                    for s in 0..2 {
                        let y = if sieve > 0 { v.sieves[s].tick(sum[s][i], &coef) } else { sum[s][i] };
                        v.last[s] = y * k;
                        both[s][from + i] += y * k;
                    }
                }
            }
        }
        let cut = g(P::g_way) as usize;
        if cut > 0 {
            // with the song if it plays, or else by itself
            let long = seconds(g(P::g_step)) / (cx.step_seconds * sr);
            if cx.playing {
                self.clock = cx.from;
            }
            let near = pole(0.001 + 0.02 * g(P::g_soft), sr);
            for i in 0..BLOCK {
                let at = (self.clock + i as f64 / (cx.step_seconds * sr)) / long;
                let open = GATES[cut].as_bytes()[(at.max(0.0) as usize) % 8] == b'x' && at.fract() < 0.9;
                self.gate += (if open { 1.0 } else { 1.0 - g(P::g_deep) } - self.gate) * near;
                both[0][i] *= self.gate;
                both[1][i] *= self.gate;
            }
            self.clock += BLOCK as f64 / (cx.step_seconds * sr);
        }
        finish(&mut both, &mut self.tail, &mut self.hall, cx, [g(P::chorus), 0.6, g(P::echo), g(P::e_time), g(P::e_back), g(P::hall)]);
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }

    /// Where the point is.
    fn tell(&self, said: &mut [f64; SAID]) {
        (said[0], said[1]) = (self.at[0].clamp(0.0, 1.0), self.at[1].clamp(0.0, 1.0));
    }
}

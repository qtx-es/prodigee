//! Prism, the big synthesizer. Every voice runs whole at twice the sample
//! rate, from the oscillators to the filters, and only the sum comes back down.

mod filter;
mod neural;
mod osc;
mod presets;
mod tables;

use crate::catalog::{Place, SAMPLE_GROUP, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, NoteEvent, Processor, Signal};
use filter::{Filter, FilterCoef, TYPES};
use neural::{MODEL, Model};
use super::donna::finish;
use super::voices::{ARPS, Arp, ArpWay, Hall, SYNCS, Tail, steps};
use osc::{AFTERS, COPIES, ENGINES, LOOPS, Osc, Shape, WARPS};
use std::f64::consts::{PI, TAU};
use tables::{NAMES, TABLES, Tables, wrap};

const SHAPES: &[&str] = &["sine", "triangle", "saw", "square", "random", "smooth", "chaos"];
const SYNC: &[&str] = &["free", "1/16", "1/8", "1/4", "1/2", "1 bar", "2 bars", "4 bars"];
const COUNT: &[&str] = &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16"];
const SOURCES: &[&str] = &["none", "env2", "env3", "lfo1", "lfo2", "velocity", "key", "random", "macro1", "macro2", "cv1", "cv2", "macro3", "macro4"];
const TARGETS: &[&str] = &[
    "pitch", "a_semi", "b_semi", "a_shape", "b_shape", "a_warp_amt", "b_warp_amt", "a_level", "b_level", "detune", "f1_cutoff", "f2_cutoff", "f1_reso",
    "f2_reso", "stretch", "bright", "decay", "bow", "spot", "pan", "volume", "lfo1_rate", "lfo2_rate", "scan",
];

/// The same order as `TARGETS`.
#[derive(Clone, Copy)]
enum T { Pitch, Semi, Shape = 3, Warp = 5, Level = 7, Detune = 9, Cutoff, Reso = 12, Stretch = 14, Bright, Decay, Bow, Spot, Pan, Volume, Rate, Scan = 23 }

crate::params! {
    a_engine: choice("Engine", "Oscillator A", ENGINES, 0),
    a_table: choice("Table", "Oscillator A", NAMES, 0),
    a_shape: lin("Shape", "Oscillator A", 0.0, 1.0, 0.67, ""),
    a_warp: choice("Warp", "Oscillator A", WARPS, 0),
    a_warp_amt: lin("Amount", "Oscillator A", 0.0, 1.0, 0.0, ""),
    a_after: choice("And then", "Oscillator A", AFTERS, 0),
    a_after_amt: lin("How much", "Oscillator A", 0.0, 1.0, 0.3, ""),
    a_semi: lin("Semi", "Oscillator A", -36.0, 36.0, 0.0, "st"),
    a_fine: lin("Fine", "Oscillator A", -100.0, 100.0, 0.0, "ct"),
    a_unison: choice("Unison", "Oscillator A", COUNT, 0),
    a_detune: lin("Detune", "Oscillator A", 0.0, 100.0, 15.0, "ct"),
    a_spread: lin("Spread", "Oscillator A", 0.0, 1.0, 0.7, ""),
    a_level: lin("Level", "Oscillator A", 0.0, 1.0, 0.8, ""),
    b_engine: choice("Engine", "Oscillator B", ENGINES, 0),
    b_table: choice("Table", "Oscillator B", NAMES, 0),
    b_shape: lin("Shape", "Oscillator B", 0.0, 1.0, 0.0, ""),
    b_warp: choice("Warp", "Oscillator B", WARPS, 0),
    b_warp_amt: lin("Amount", "Oscillator B", 0.0, 1.0, 0.0, ""),
    b_after: choice("And then", "Oscillator B", AFTERS, 0),
    b_after_amt: lin("How much", "Oscillator B", 0.0, 1.0, 0.3, ""),
    b_semi: lin("Semi", "Oscillator B", -36.0, 36.0, 0.0, "st"),
    b_fine: lin("Fine", "Oscillator B", -100.0, 100.0, 0.0, "ct"),
    b_unison: choice("Unison", "Oscillator B", COUNT, 0),
    b_detune: lin("Detune", "Oscillator B", 0.0, 100.0, 15.0, "ct"),
    b_spread: lin("Spread", "Oscillator B", 0.0, 1.0, 0.7, ""),
    b_level: lin("Level", "Oscillator B", 0.0, 1.0, 0.0, ""),
    stretch: lin("Stretch", "Body", 0.0, 1.0, 0.0, ""),
    bright: lin("Bright", "Body", 0.0, 1.0, 0.6, ""),
    decay: log("Decay", "Body", 0.05, 20.0, 2.0, "s"),
    bow: lin("Bow", "Body", 0.0, 1.0, 0.0, ""),
    spot: lin("Spot", "Body", 0.0, 1.0, 0.4, ""),
    grain: log("Length", "Grains", 0.01, 1.0, 0.09, "s"),
    scan: lin("Scan", "Grains", -2.0, 2.0, 1.0, "x"),
    root: lin("Root", SAMPLE_GROUP, 12.0, 120.0, 60.0, ""),
    looping: choice("Loop", SAMPLE_GROUP, LOOPS, 0),
    loop_start: lin("From", SAMPLE_GROUP, 0.0, 1.0, 0.0, ""),
    loop_end: lin("To", SAMPLE_GROUP, 0.0, 1.0, 1.0, ""),
    sub: lin("Sub", "Mix", 0.0, 1.0, 0.0, ""),
    route: choice("Route", "Mix", &["serial", "parallel", "split"], 0),
    f1_type: choice("Type", "Filter 1", TYPES, 1),
    f1_cutoff: log("Cutoff", "Filter 1", 20.0, 20000.0, 6000.0, "Hz"),
    f1_reso: lin("Reso", "Filter 1", 0.0, 1.0, 0.1, ""),
    f1_drive: lin("Drive", "Filter 1", 0.0, 30.0, 0.0, "dB"),
    f1_env: lin("Env 2", "Filter 1", -8.0, 8.0, 0.0, "oct"),
    f1_key: lin("Key", "Filter 1", 0.0, 1.0, 0.3, ""),
    f2_type: choice("Type", "Filter 2", TYPES, 0),
    f2_cutoff: log("Cutoff", "Filter 2", 20.0, 20000.0, 1000.0, "Hz"),
    f2_reso: lin("Reso", "Filter 2", 0.0, 1.0, 0.1, ""),
    f2_drive: lin("Drive", "Filter 2", 0.0, 30.0, 0.0, "dB"),
    f2_env: lin("Env 2", "Filter 2", -8.0, 8.0, 0.0, "oct"),
    f2_key: lin("Key", "Filter 2", 0.0, 1.0, 0.0, ""),
    e1_attack: log("Attack", "Env 1: amp", 0.001, 10.0, 0.003, "s"),
    e1_decay: log("Decay", "Env 1: amp", 0.01, 20.0, 0.5, "s"),
    e1_sustain: lin("Sustain", "Env 1: amp", 0.0, 1.0, 0.8, ""),
    e1_release: log("Release", "Env 1: amp", 0.01, 20.0, 0.25, "s"),
    e2_attack: log("Attack", "Env 2: filters", 0.001, 10.0, 0.002, "s"),
    e2_decay: log("Decay", "Env 2: filters", 0.01, 20.0, 0.4, "s"),
    e2_sustain: lin("Sustain", "Env 2: filters", 0.0, 1.0, 0.0, ""),
    e2_release: log("Release", "Env 2: filters", 0.01, 20.0, 0.3, "s"),
    e3_attack: log("Attack", "Env 3", 0.001, 10.0, 0.5, "s"),
    e3_decay: log("Decay", "Env 3", 0.01, 20.0, 1.0, "s"),
    e3_sustain: lin("Sustain", "Env 3", 0.0, 1.0, 0.5, ""),
    e3_release: log("Release", "Env 3", 0.01, 20.0, 0.5, "s"),
    lfo1_shape: choice("Shape", "LFO 1", SHAPES, 0),
    lfo1_sync: choice("Sync", "LFO 1", SYNC, 0),
    lfo1_rate: log("Rate", "LFO 1", 0.02, 40.0, 2.0, "Hz"),
    lfo1_fade: log("Fade in", "LFO 1", 0.001, 10.0, 0.001, "s"),
    lfo2_shape: choice("Shape", "LFO 2", SHAPES, 5),
    lfo2_sync: choice("Sync", "LFO 2", SYNC, 0),
    lfo2_rate: log("Rate", "LFO 2", 0.02, 40.0, 0.3, "Hz"),
    lfo2_fade: log("Fade in", "LFO 2", 0.001, 10.0, 0.001, "s"),
    macro1: lin("Macro 1", "Macros", 0.0, 1.0, 0.0, ""),
    macro2: lin("Macro 2", "Macros", 0.0, 1.0, 0.0, ""),
    macro3: lin("Macro 3", "Macros", 0.0, 1.0, 0.0, ""),
    macro4: lin("Macro 4", "Macros", 0.0, 1.0, 0.0, ""),
    m1_from: choice("From", "Mod 1", SOURCES, 0),
    m1_to: choice("To", "Mod 1", TARGETS, 0),
    m1_amt: lin("Amount", "Mod 1", -1.0, 1.0, 0.0, ""),
    m2_from: choice("From", "Mod 2", SOURCES, 0),
    m2_to: choice("To", "Mod 2", TARGETS, 0),
    m2_amt: lin("Amount", "Mod 2", -1.0, 1.0, 0.0, ""),
    m3_from: choice("From", "Mod 3", SOURCES, 0),
    m3_to: choice("To", "Mod 3", TARGETS, 0),
    m3_amt: lin("Amount", "Mod 3", -1.0, 1.0, 0.0, ""),
    m4_from: choice("From", "Mod 4", SOURCES, 0),
    m4_to: choice("To", "Mod 4", TARGETS, 0),
    m4_amt: lin("Amount", "Mod 4", -1.0, 1.0, 0.0, ""),
    m5_from: choice("From", "Mod 5", SOURCES, 0),
    m5_to: choice("To", "Mod 5", TARGETS, 0),
    m5_amt: lin("Amount", "Mod 5", -1.0, 1.0, 0.0, ""),
    m6_from: choice("From", "Mod 6", SOURCES, 0),
    m6_to: choice("To", "Mod 6", TARGETS, 0),
    m6_amt: lin("Amount", "Mod 6", -1.0, 1.0, 0.0, ""),
    m7_from: choice("From", "Mod 7", SOURCES, 0),
    m7_to: choice("To", "Mod 7", TARGETS, 0),
    m7_amt: lin("Amount", "Mod 7", -1.0, 1.0, 0.0, ""),
    m8_from: choice("From", "Mod 8", SOURCES, 0),
    m8_to: choice("To", "Mod 8", TARGETS, 0),
    m8_amt: lin("Amount", "Mod 8", -1.0, 1.0, 0.0, ""),
    m9_from: choice("From", "Mod 9", SOURCES, 0),
    m9_to: choice("To", "Mod 9", TARGETS, 0),
    m9_amt: lin("Amount", "Mod 9", -1.0, 1.0, 0.0, ""),
    m10_from: choice("From", "Mod 10", SOURCES, 0),
    m10_to: choice("To", "Mod 10", TARGETS, 0),
    m10_amt: lin("Amount", "Mod 10", -1.0, 1.0, 0.0, ""),
    m11_from: choice("From", "Mod 11", SOURCES, 0),
    m11_to: choice("To", "Mod 11", TARGETS, 0),
    m11_amt: lin("Amount", "Mod 11", -1.0, 1.0, 0.0, ""),
    m12_from: choice("From", "Mod 12", SOURCES, 0),
    m12_to: choice("To", "Mod 12", TARGETS, 0),
    m12_amt: lin("Amount", "Mod 12", -1.0, 1.0, 0.0, ""),
    arp: choice("Order", "Arpeggio", ARPS, 0),
    arp_step: choice("Step", "Arpeggio", SYNCS, 3),
    arp_oct: whole("Octaves", "Arpeggio", 1.0, 4.0, 1.0, ""),
    arp_gate: lin("Gate", "Arpeggio", 0.05, 1.0, 0.6, ""),
    mode: choice("Mode", "Voice", &["poly", "mono"], 0),
    glide: log("Glide", "Voice", 0.001, 2.0, 0.001, "s"),
    drift: lin("Drift", "Voice", 0.0, 1.0, 0.1, ""),
    vel: lin("Velocity", "Voice", 0.0, 1.0, 0.7, ""),
    level: lin("Level", "Voice", -60.0, 6.0, -6.0, "dB"),
    chorus: lin("Chorus", "Effects", 0.0, 1.0, 0.0, ""),
    c_rate: log("Chorus rate", "Effects", 0.05, 8.0, 0.6, "Hz"),
    echo: lin("Echo", "Effects", 0.0, 1.0, 0.0, ""),
    e_time: choice("Echo time", "Effects", SYNCS, 8),
    e_back: lin("Repeats", "Effects", 0.0, 0.9, 0.4, ""),
    hall: lin("Hall", "Effects", 0.0, 1.0, 0.0, ""),
}

pub static SPEC: Spec = Spec {
    kind: "prism",
    title: "Prism Hybrid Synth",
    about: "Large hybrid synthesizer of 12 voices, for what the simple `synth` cannot do: moving, metallic, vocal, plucked or bowed sounds. Two oscillators, each with an engine:
- wavetable: reads `table`, and `shape` moves through it (classic goes from sine 0 to triangle 0.33, saw 0.67 and square 1; vocal says a e i o u). `unison` copies, `detune` and `spread`.
- spectral: 48 separate partials taken from `table` and `shape`; `stretch` pulls them out of tune towards a bell, `bright` tilts them, `spot` hollows them, `detune` makes them shimmer.
- cloud: as many grains of the table as `unison` says, each with its own chance: `detune` in pitch, `spread` in the stereo, `spot` in shape. For textures.
- modal: a body that is struck. `table` and `shape` say which partials it has, `stretch` goes from string to bar and bell, `decay` how long it rings, `bright` how hard the mallet is and how long the highs last, `spot` where it is struck. `bow` changes the strike into rubbing while the key is down.
- string: a plucked string. `shape` goes from finger to pick, `stretch` is its stiffness, `bow` keeps it moving; `decay`, `bright` and `spot` as in modal.
- noise: `shape` goes from white to a whistle at the pitch.
- sample: plays the take that the module has (op `sample`), higher or lower with the notes. `shape` is where it starts, `root` the pitch that it has, `looping` with `loop_start` and `loop_end` (parts of the whole, 0 to 1).
- grains: small pieces of the sample. `shape` is where they come from, `scan` how fast they go through it without changing the pitch (1 real time, 0 frozen, negative backwards), `spot` how far they scatter, `grain` their length, `unison` how many (use 6 or more).
- own table: the take of the module read as a wavetable, in cycles of 2048 samples one after another (what other programs save as a table); `shape` moves through them, and the warps and the unison work.
- neural: a network trained with recordings of real instruments. `shape` and `spot` are a map of 12 instruments, and between them there are others that do not exist. At `spot` 0 are the winds, with `shape` at 0, 0.33, 0.67 and 1: flute, two reeds, brass; at 0.5 violin, low strings, voice, organ; at 1 guitar, piano, mallets, bass. It answers to pitch and velocity as they do; `decay` is the speed of its time (2 is real), `bright` tilts it and `stretch` bends its harmonics. Move it slowly over the map with an LFO.
Without a sample, sample and grains are silent. `grain` is also for cloud.
The group Body is shared by both oscillators. For struck and plucked sounds put e1_sustain at 1 and let `decay` do its work.
Warps, with `*_warp_amt`: bend, sync, formant, fm (by the other oscillator, even if its level is 0) and self (feedback) only work with wavetable and cloud; fold and ring (with the other oscillator) with all, also with samples. `route`: serial is A+B -> 1 -> 2; parallel adds both filters; split sends A to 1 and B to 2. `sub` is a sine an octave down that skips the filters. Filters: comb rings at its cutoff (with key at 1 it is in tune) and disperse turns attacks into chirps. env 2 opens the filters by `f*_env` octaves.
`*_after` is a second warp that comes after the first: fold, ring (with the other oscillator) or push.
Modulation: 12 slots, each adds from * amount to its target. At 1 it moves a pitch 24 semitones, a cutoff 5 octaves, `decay` and the rates of the LFOs 4 octaves, detune 100 cents, scan 2, and the rest their whole travel. The LFOs are per voice and go from -1 to 1; random changes with each note; key is 0 at middle C and 1 two octaves up. Give movement: a sound with env3 or an LFO on the shape is much more alive. In mono, notes that overlap slide. CV: cv1 and cv2 go to the matrix, pitch_cv moves 1 semitone.",
    color: [44, 78, 104],
    params: PARAMS,
    inputs: &[cv("cv1"), cv("cv2"), cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: presets::PRESETS,
    sampler: true,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| {
        // made here, and not in the thread of the audio
        let (tables, model) = (&*TABLES, &*MODEL);
        Box::new(Prism {
            tables,
            model,
            voices: (0..VOICES).map(|i| Voice::new(i as u32, sr * 2.0)).collect(),
            held: Vec::with_capacity(32),
            clock: 0,
            level: Ramp::default(),
            arp: Arp::new(91),
            tail: Tail::new(sr),
            hall: Hall::new(sr),
            down: [Halver::new(), Halver::new()],
        })
    },
};

const VOICES: usize = 12;
const SLOTS: usize = 12;
/// The modulation moves once in each of these samples, and what it moves goes
/// in a straight line until the next.
const PART: usize = 16;
/// The same, in the double rate.
const FINE: usize = PART * 2;

/// Values that are the same distance from each other for A and B, for the two
/// filters, the envelopes...
const OSC: usize = P::b_engine as usize - P::a_engine as usize;
const FILTER: usize = P::f2_type as usize - P::f1_type as usize;
const ENV: usize = P::e2_attack as usize - P::e1_attack as usize;
const LFO: usize = P::lfo2_shape as usize - P::lfo1_shape as usize;
const SLOT: usize = P::m2_from as usize - P::m1_from as usize;

struct Lfo {
    noise: Noise,
    phase: f64,
    fade: f64,
    /// The last two draws.
    random: [f64; 2],
    lorenz: [f64; 3],
    value: f64,
}

impl Lfo {
    fn new(seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        let random = [noise.tick(), noise.tick()];
        Lfo { lorenz: [1.0 + random[0], 1.0, 25.0], noise, phase: 0.0, fade: 0.0, random, value: 0.0 }
    }

    fn start(&mut self) {
        self.phase = 0.0;
        self.fade = 0.0;
    }

    /// `rate` is cycles in this part; `song` is the phase that the song says.
    fn tick(&mut self, shape: usize, rate: f64, song: Option<f64>, fade: f64) -> f64 {
        let last = self.phase;
        self.phase = song.unwrap_or(wrap(last + rate));
        if self.phase < last {
            self.random = [self.random[1], self.noise.tick()];
        }
        let x = self.phase;
        let wave = match shape {
            0 => (x * TAU).sin(),
            1 => 1.0 - 4.0 * (wrap(x + 0.25) - 0.5).abs(),
            2 => 1.0 - 2.0 * x,
            3 => if x < 0.5 { 1.0 } else { -1.0 },
            4 => self.random[1],
            5 => self.random[0] + (self.random[1] - self.random[0]) * x * x * (3.0 - 2.0 * x),
            _ => {
                // the attractor of Lorenz: it never repeats itself
                let step = (rate * 0.75).min(0.5);
                let turns = (step / 0.01).ceil().max(1.0);
                let h = step / turns;
                for _ in 0..turns as usize {
                    let [x, y, z] = self.lorenz;
                    self.lorenz = [x + h * 10.0 * (y - x), y + h * (x * (28.0 - z) - y), z + h * (x * y - 8.0 / 3.0 * z)];
                }
                (self.lorenz[0] / 20.0).clamp(-1.0, 1.0)
            }
        };
        self.fade = (self.fade + fade).min(1.0);
        self.value += (wave - self.value) * 0.6;
        self.value * self.fade
    }
}

struct Voice {
    pitch: f64,
    target: f64,
    vel: f64,
    gate: bool,
    age: u64,
    /// A note that started, for the next part.
    struck: bool,
    amp: Adsr,
    envs: [Adsr; 2],
    lfos: [Lfo; 2],
    noise: Noise,
    random: f64,
    wander: [f64; 2],
    osc: [Osc; 2],
    sub: f64,
    /// By filter and by side.
    filters: [[Filter; 2]; 2],
    /// Of A, B, the sub and each side at the end; where they were.
    gains: [f64; 5],
}

impl Voice {
    fn new(i: u32, sr: f64) -> Self {
        let filter = || [Filter::new(sr), Filter::new(sr)];
        Voice {
            pitch: 60.0,
            target: 60.0,
            vel: 0.0,
            gate: false,
            age: 0,
            struck: false,
            amp: Adsr::default(),
            envs: Default::default(),
            lfos: [Lfo::new(i * 31 + 5), Lfo::new(i * 37 + 1001)],
            noise: Noise::new(i * 41 + 2003),
            random: 0.0,
            wander: [0.0; 2],
            osc: [Osc::new(i * 43 + 3001, sr), Osc::new(i * 47 + 4001, sr)],
            sub: 0.0,
            filters: [filter(), filter()],
            gains: [0.0; 5],
        }
    }

    fn start(&mut self, vel: f64, clock: u64) {
        self.vel = vel;
        self.gate = true;
        self.age = clock;
        self.struck = true;
        self.amp.trigger();
        self.envs.iter_mut().for_each(Adsr::trigger);
        self.lfos.iter_mut().for_each(Lfo::start);
        self.random = self.noise.tick();
    }
}

struct Prism {
    tables: &'static Tables,
    model: &'static Model,
    voices: Vec<Voice>,
    /// In mono, the keys that are down, the last one at the end.
    held: Vec<u8>,
    clock: u64,
    level: Ramp,
    arp: Arp,
    tail: Tail,
    hall: Hall,
    down: [Halver; 2],
}

/// Who plays the notes.
struct Hands<'a> {
    voices: &'a mut [Voice],
    held: &'a mut Vec<u8>,
    clock: &'a mut u64,
}

impl Hands<'_> {
    fn note(&mut self, e: &NoteEvent, mono: bool) {
        *self.clock += 1;
        let (pitch, clock) = (e.pitch as f64, *self.clock);
        if mono {
            let v = &mut self.voices[0];
            self.held.retain(|h| *h != e.pitch);
            if e.vel > 0.0 {
                let slide = v.gate && !self.held.is_empty();
                if self.held.len() < self.held.capacity() {
                    self.held.push(e.pitch);
                }
                v.target = pitch;
                if !slide {
                    v.pitch = pitch;
                    v.start(e.vel, clock);
                }
            } else if let Some(&last) = self.held.last() {
                v.target = last as f64;
            } else {
                v.gate = false;
            }
        } else if e.vel > 0.0 {
            // a free one; if there is none, the oldest, better if it is ending
            let last = self.voices.iter().max_by_key(|v| v.age).map_or(pitch, |v| if v.age == 0 { pitch } else { v.target });
            let v = self.voices.iter_mut().min_by_key(|v| (v.gate, v.amp.level > 0.001, v.age)).expect("there are 12");
            v.target = pitch;
            v.pitch = last;
            v.start(e.vel, clock);
        } else {
            for v in self.voices.iter_mut().filter(|v| v.gate && v.target == pitch) {
                v.gate = false;
            }
        }
    }
}

/// What is the same for all the voices in a block.
struct Common<'a> {
    p: &'a [f64],
    cx: &'a Context<'a>,
    /// Of the double rate.
    sr: f64,
    cv: [f64; 3],
    amp: AdsrCoef,
    envs: [AdsrCoef; 2],
    glide: f64,
}

impl Voice {
    /// Adds `FINE` samples to `out`.
    fn part(&mut self, c: &Common, from: usize, (tables, model): (&Tables, &Model), out: [&mut [f64]; 2]) {
        let g = |i: P| c.p[i as usize];
        let nth = |i: P, step: usize, n: usize| c.p[i as usize + step * n];
        let seconds = PART as f64 / c.cx.sr;
        // the old sound is gone, so nothing clicks if everything starts anew
        let fresh = self.struck && self.amp.level < 1e-3;
        self.pitch += (self.target - self.pitch) * c.glide;

        // the modulation
        let mut sources = [0.0; SOURCES.len()];
        for (i, env) in self.envs.iter_mut().enumerate() {
            sources[1 + i] = env.tick(self.gate, &c.envs[i]);
        }
        let slots = |sources: &[f64; SOURCES.len()], mods: &mut [f64; TARGETS.len()], rates: bool| {
            for n in 0..SLOTS {
                let to = nth(P::m1_to, SLOT, n) as usize;
                if rates == (T::Rate as usize..T::Scan as usize).contains(&to) {
                    mods[to] += sources[nth(P::m1_from, SLOT, n) as usize] * nth(P::m1_amt, SLOT, n);
                }
            }
        };
        sources[5..].copy_from_slice(&[self.vel, (self.pitch - 60.0) / 24.0, self.random, g(P::macro1), g(P::macro2), c.cv[0], c.cv[1], g(P::macro3), g(P::macro4)]);
        let mut mods = [0.0; TARGETS.len()];
        // first the speed of the LFOs, which move the others
        slots(&sources, &mut mods, true);
        for (i, lfo) in self.lfos.iter_mut().enumerate() {
            let steps = [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0][nth(P::lfo1_sync, LFO, i) as usize];
            let shape = nth(P::lfo1_shape, LFO, i) as usize;
            let faster = (4.0 * mods[T::Rate as usize + i]).clamp(-8.0, 8.0).exp2();
            let rate = if steps > 0.0 { 1.0 / (steps * c.cx.step_seconds) } else { nth(P::lfo1_rate, LFO, i) * faster };
            let song = (steps > 0.0 && c.cx.playing).then(|| ((c.cx.from + c.cx.per_sample * from as f64) / steps).fract());
            sources[3 + i] = lfo.tick(shape, (rate * seconds).min(0.5), song, seconds / nth(P::lfo1_fade, LFO, i));
        }
        slots(&sources, &mut mods, false);
        let m = |t: T| mods[t as usize];
        let unit = |x: f64| x.clamp(0.0, 1.0);

        // the oscillators
        let shapes: [Shape; 2] = std::array::from_fn(|i| {
            let q = |k: P| nth(k, OSC, i);
            self.wander[i] += (self.noise.tick() - self.wander[i]) * 0.002;
            let pitch = self.pitch + c.cv[2] + q(P::a_semi).round() + q(P::a_fine) / 100.0 + 24.0 * (m(T::Pitch) + mods[T::Semi as usize + i]) + self.wander[i] * g(P::drift) * 8.0;
            Shape {
                engine: q(P::a_engine) as usize,
                table: q(P::a_table) as usize,
                shape: unit(q(P::a_shape) + mods[T::Shape as usize + i]),
                warp: q(P::a_warp) as usize,
                after: q(P::a_after) as usize,
                after_much: q(P::a_after_amt),
                amount: unit(q(P::a_warp_amt) + mods[T::Warp as usize + i]),
                dt: (440.0 * ((pitch - 69.0) / 12.0).exp2() / c.sr).clamp(11.0 / c.sr, 0.2),
                copies: (q(P::a_unison) as usize + 1).min(COPIES),
                detune: (q(P::a_detune) / 100.0 + m(T::Detune)).clamp(0.0, 2.0),
                spread: q(P::a_spread),
                stretch: unit(g(P::stretch) + m(T::Stretch)),
                bright: unit(g(P::bright) + m(T::Bright)),
                decay: (g(P::decay) * (4.0 * m(T::Decay)).exp2()).clamp(0.02, 40.0),
                bow: unit(g(P::bow) + m(T::Bow)),
                spot: unit(g(P::spot) + m(T::Spot)),
                grain: g(P::grain),
                scan: g(P::scan) + 2.0 * m(T::Scan),
                sample: c.cx.sample,
                root: 440.0 * ((g(P::root) - 69.0) / 12.0).exp2(),
                looping: g(P::looping) as usize,
                loop_range: [g(P::loop_start), g(P::loop_end)],
                pitch,
                vel: self.vel,
                gate: self.gate,
                sr: c.sr,
                n: FINE,
            }
        });
        let levels: [f64; 2] = std::array::from_fn(|i| unit(nth(P::a_level, OSC, i) + mods[T::Level as usize + i]));
        // one that is not heard only works if the other needs it
        let used = [0, 1].map(|i| levels[i] + self.gains[i] > 1e-5 || matches!(shapes[1 - i].warp, 4 | 7) || shapes[1 - i].after == 2);
        if self.struck {
            if fresh {
                self.sub = 0.0;
            }
            for (osc, s) in self.osc.iter_mut().zip(&shapes) {
                osc.strike(s, fresh);
            }
            self.struck = false;
        }
        for i in 0..2 {
            if used[i] {
                self.osc[i].prepare(&shapes[i], tables, model);
            }
        }

        // the filters
        let coefs: [FilterCoef; 2] = std::array::from_fn(|i| {
            let q = |k: P| nth(k, FILTER, i);
            let octaves = q(P::f1_env) * self.envs[0].level + q(P::f1_key) * (self.pitch - 60.0) / 12.0 + 5.0 * mods[T::Cutoff as usize + i] + self.wander[0] * g(P::drift);
            FilterCoef::new(q(P::f1_type) as usize, q(P::f1_cutoff) * octaves.clamp(-12.0, 12.0).exp2(), q(P::f1_reso) + mods[T::Reso as usize + i], db(q(P::f1_drive)), c.sr)
        });
        if fresh {
            for (filters, coef) in self.filters.iter_mut().zip(&coefs) {
                filters.iter_mut().for_each(|f| f.clear(coef));
            }
        }
        let route = g(P::route) as usize;

        let loud = 0.42 * (1.0 - g(P::vel) * (1.0 - self.vel)) * (1.0 + m(T::Volume)).clamp(0.0, 2.0);
        let turn = (1.0 + m(T::Pan).clamp(-1.0, 1.0)) * PI / 4.0;
        let sides = [turn.cos() * 1.414 * loud, turn.sin() * 1.414 * loud];
        let targets = [levels[0], levels[1], g(P::sub) * 0.6, sides[0], sides[1]];
        if fresh {
            self.gains = targets;
        }
        let steps: [f64; 5] = std::array::from_fn(|i| (targets[i] - self.gains[i]) / FINE as f64);
        let sub = shapes[0].dt * 0.5;
        let [left, right] = out;
        for (l, r) in left.iter_mut().zip(right) {
            for (gain, step) in self.gains.iter_mut().zip(steps) {
                *gain += step;
            }
            let heard = [self.osc[0].heard(), self.osc[1].heard()];
            let mut x = [[0.0; 2]; 2];
            for i in 0..2 {
                if used[i] {
                    x[i] = self.osc[i].tick(&shapes[i], tables, heard[1 - i]).map(|y| y * self.gains[i]);
                }
            }
            let [first, second] = &mut self.filters;
            let mut y: [f64; 2] = std::array::from_fn(|s| {
                let both = x[0][s] + x[1][s];
                match route {
                    0 => second[s].tick(first[s].tick(both, &coefs[0]), &coefs[1]),
                    1 => 0.5 * (first[s].tick(both, &coefs[0]) + second[s].tick(both, &coefs[1])),
                    _ => first[s].tick(x[0][s], &coefs[0]) + second[s].tick(x[1][s], &coefs[1]),
                }
            });
            if self.gains[2] > 1e-5 {
                self.sub = wrap(self.sub + sub);
                let low = (self.sub * TAU).sin() * self.gains[2];
                y = y.map(|y| y + low);
            }
            let amp = self.amp.tick(self.gate, &c.amp);
            *l += y[0] * amp * self.gains[3];
            *r += y[1] * amp * self.gains[4];
        }
    }
}

impl Processor for Prism {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let mono = g(P::mode) > 0.5;
        let env = |n: usize, sr: f64| {
            let q = |k: P| p[k as usize + ENV * n];
            AdsrCoef::new(q(P::e1_attack), q(P::e1_decay), q(P::e1_sustain), q(P::e1_release), sr)
        };
        let slow = cx.sr / PART as f64;
        let common = Common {
            p,
            cx,
            sr: cx.sr * 2.0,
            cv: [inputs.cv(0), inputs.cv(1), inputs.cv(2) + cx.bend],
            amp: env(0, cx.sr * 2.0),
            envs: [env(1, slow), env(2, slow)],
            glide: if g(P::glide) <= 0.0011 { 1.0 } else { pole(g(P::glide) / 3.0, slow) },
        };
        let mut sum = [[0.0; BLOCK * 2]; 2];
        let mut next = 0;
        let step = steps(g(P::arp_step));
        let way = ArpWay { order: g(P::arp) as usize, octaves: g(P::arp_oct) as usize, step: if step > 0.0 { step } else { 1.0 } * cx.step_seconds * cx.sr, gate: g(P::arp_gate), of: 1, late: 0 };
        for from in (0..BLOCK).step_by(PART) {
            while next < cx.notes.len() && cx.notes[next].at < from + PART {
                self.arp.hold(&cx.notes[next]);
                if way.order == 0 {
                    Hands { voices: &mut self.voices, held: &mut self.held, clock: &mut self.clock }.note(&cx.notes[next], mono);
                }
                next += 1;
            }
            let mut hands = Hands { voices: &mut self.voices, held: &mut self.held, clock: &mut self.clock };
            if way.order > 0 {
                self.arp.go(&way, |e| hands.note(&e, mono));
            } else {
                self.arp.quiet(|e| hands.note(&e, mono));
            }
            let [l, r] = &mut sum;
            for v in &mut self.voices {
                if v.gate || v.amp.level > 1e-4 {
                    v.part(&common, from, (self.tables, self.model), [&mut l[from * 2..][..FINE], &mut r[from * 2..][..FINE]]);
                }
            }
        }
        let mut both = [[0.0; BLOCK]; 2];
        for (half, (sum, both)) in self.down.iter_mut().zip(sum.iter().zip(&mut both)) {
            half.run(sum, both);
        }
        let after = [g(P::chorus), g(P::c_rate), g(P::echo), g(P::e_time), g(P::e_back), g(P::hall)];
        if after[0] + after[2] + after[5] > 0.0 {
            finish(&mut both, &mut self.tail, &mut self.hall, cx, after);
        }
        for (i, level) in self.level.to(db(g(P::level)), BLOCK).enumerate() {
            (out[0].l[i], out[0].r[i]) = (both[0][i] * level, both[1][i] * level);
        }
    }
}

const TAPS: usize = 63;

/// Halves the sample rate. It lets through up to 20 kHz and takes 80 dB from
/// what would come back over it.
struct Halver {
    /// One of each two taps; the others are zero, except for the one in the middle.
    taps: [f64; TAPS / 2 + 1],
    /// The end of the block before, and this one.
    past: [f64; TAPS - 1 + BLOCK * 2],
}

impl Halver {
    fn new() -> Self {
        // the window of Kaiser with beta 7.9
        let bessel = |x: f64| (1..20).fold((1.0, 1.0), |(sum, term): (f64, f64), k| { let term = term * (x / 2.0 / k as f64).powi(2); (sum + term, term) }).0;
        let middle = (TAPS / 2) as f64;
        let mut taps: [f64; TAPS / 2 + 1] = std::array::from_fn(|i| {
            let x = 2.0 * i as f64 - middle;
            (PI * x / 2.0).sin() / (PI * x) * bessel(7.9 * (1.0 - (x / (middle + 1.0)).powi(2)).sqrt()) / bessel(7.9)
        });
        let sum: f64 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t *= 0.5 / sum);
        Halver { taps, past: [0.0; TAPS - 1 + BLOCK * 2] }
    }

    fn run(&mut self, x: &[f64; BLOCK * 2], y: &mut [f64; BLOCK]) {
        self.past.copy_within(BLOCK * 2.., 0);
        self.past[TAPS - 1..].copy_from_slice(x);
        for (i, y) in y.iter_mut().enumerate() {
            let past = &self.past[i * 2 + 1..][..TAPS];
            let sides: f64 = self.taps.iter().zip(past.iter().step_by(2)).map(|(t, x)| t * x).sum();
            *y = sides + 0.5 * past[TAPS / 2];
        }
    }
}

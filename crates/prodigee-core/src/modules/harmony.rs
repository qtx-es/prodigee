use super::player::chords::{SCALES, inside, scaled};
use super::tuner::{Ear, LATE, nearest};
use crate::catalog::{KEYS, Place, Preset, Spec, Track, audio, choice, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal};
use std::f64::consts::PI;

const VOICES: usize = 4;
/// How many people can sing each voice.
const PEOPLE: usize = 3;

crate::params! {
    way: choice("Sing", "Harmony", &["the scale", "chord, around the voice", "the notes as written"], 0),
    key: choice("Key", "Harmony", &KEYS, 0),
    scale: choice("Scale", "Harmony", SCALES, 0),
    count: whole("Voices", "Harmony", 1.0, 4.0, 2.0, ""),
    s1: whole("Step 1", "Steps from the voice", -14.0, 14.0, 2.0, ""),
    s2: whole("Step 2", "Steps from the voice", -14.0, 14.0, -3.0, ""),
    s3: whole("Step 3", "Steps from the voice", -14.0, 14.0, 4.0, ""),
    s4: whole("Step 4", "Steps from the voice", -14.0, 14.0, -7.0, ""),
    l1: lin("Level 1", "Levels", -60.0, 6.0, 0.0, "dB"),
    l2: lin("Level 2", "Levels", -60.0, 6.0, 0.0, "dB"),
    l3: lin("Level 3", "Levels", -60.0, 6.0, 0.0, "dB"),
    l4: lin("Level 4", "Levels", -60.0, 6.0, 0.0, "dB"),
    people: whole("Each voice", "People", 1.0, 3.0, 1.0, "x"),
    human: lin("Human", "People", 0.0, 1.0, 0.35, ""),
    keep: lin("Keep vibrato", "People", 0.0, 1.0, 0.6, ""),
    glide: log("Glide", "People", 0.002, 0.5, 0.035, "s"),
    formant: lin("Throat", "People", -12.0, 12.0, 0.0, "st"),
    spread: lin("Spread", "Output", 0.0, 1.0, 0.7, ""),
    words: lin("Consonants", "Output", 0.0, 1.0, 0.35, ""),
    voices: lin("Harmony", "Output", -60.0, 6.0, -5.0, "dB"),
    dry: lin("Voice", "Output", -60.0, 6.0, 0.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "harmony",
    title: "Harmonizer",
    about: "Up to four voices more that sing the same words as the one that comes in, which has to be one note at a time. In `the scale`, each one goes some steps over or under it (`s1` to `s4`: 2 is a third over, 4 a fifth, -3 a fourth under, 7 an octave), always with notes of `key` and `scale`, so that a third is major or minor by itself. With a chord written in its track, `chord, around the voice` takes for each one the nearest notes of the chord, over or under as its step says, and `the notes as written` sings those notes, up to four, whatever the voice does; in these two there is harmony only while there is a chord. The players go before it as before an instrument: Chords and scales makes chords from one key, What Comes Next says which one follows. `people` is how many sing each voice, and `human` how far each one is from the others in time and in tune; `formant` is the size of their throats. `dry` in the lowest leaves only the choir, for its own channel.",
    color: [96, 66, 104],
    params: PARAMS,
    inputs: &[audio("in"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "A third over", group: "From the scale", params: "count=1 s1=2" },
        Preset { name: "Over and under", group: "From the scale", params: "" },
        Preset { name: "Rock chorus, wide", group: "From the scale", params: "count=3 s1=2 s2=4 s3=-3 l2=-3 people=2 human=0.6 spread=1 voices=-3" },
        Preset { name: "Octaves", group: "From the scale", params: "count=2 s1=7 s2=-7 l1=-6 human=0.25" },
        Preset { name: "Doubled, the same note", group: "From the scale", params: "count=2 s1=0 s2=0 people=2 human=0.8 spread=1 voices=-6" },
        Preset { name: "Around the chord", group: "From chords", params: "way=chord,_around_the_voice count=3 people=2 human=0.5" },
        Preset { name: "Choir from the keys", group: "From chords", params: "way=the_notes_as_written count=4 people=3 human=0.7 spread=1 voices=0 dry=-60" },
        Preset { name: "Machine that sings", group: "From chords", params: "way=the_notes_as_written count=4 human=0 keep=0 glide=0.002 words=0.5 voices=0 dry=-60" },
    ],
    sampler: false,
    zones: 0,
    latency: |_| LATE,
    plugin: None,
    build: |_| {
        Box::new(Harmony {
            ear: Ear::new(),
            smooth: 0.0,
            lead: 0.0,
            held: Vec::with_capacity(32),
            goals: [None; VOICES],
            singers: std::array::from_fn(|n| Singer { dice: Noise::new(911 + 37 * n as u32), ..Default::default() }),
            voice: Ramp::default(),
        })
    },
};

struct Singer {
    dice: Noise,
    /// How far in tune it goes, as slow as people do.
    drift: [f64; 2],
    /// The note where it is now.
    now: f64,
    wait: f64,
    grains: [Grain; 4],
    level: f64,
}

impl Default for Singer {
    fn default() -> Self {
        Singer { dice: Noise::new(1), drift: [0.0; 2], now: 0.0, wait: 0.0, grains: Default::default(), level: 0.0 }
    }
}

/// Two turns of the voice, as in the Pitch Corrector.
#[derive(Clone, Copy, Default)]
struct Grain {
    middle: f64,
    half: f64,
    /// From -1 to 1; out of that it does not sound.
    turn: f64,
    by: f64,
    on: bool,
}

struct Harmony {
    ear: Ear,
    /// The pitch that is sung without its vibrato, and the note that it is.
    smooth: f64,
    lead: f64,
    /// The chord, from its lowest note.
    held: Vec<u8>,
    goals: [Option<f64>; VOICES],
    singers: [Singer; VOICES * PEOPLE],
    voice: Ramp,
}

/// The note that is some steps from another, up or down.
fn walk(mask: u16, mut note: i32, steps: i32) -> i32 {
    for _ in 0..steps.abs() {
        note += steps.signum();
        // there is always one, or it would not end
        while mask & 0xfff != 0 && !inside(mask, note) {
            note += steps.signum();
        }
    }
    note
}

impl Harmony {
    /// Where each voice has to go.
    fn aim(&mut self, way: usize, mask: u16, count: usize, steps: [i32; VOICES]) {
        let lead = self.lead as i32;
        let chord = self.held.iter().fold(0u16, |m, k| m | 1 << (k % 12));
        self.goals = std::array::from_fn(|n| match way {
            0 => (n < count).then(|| walk(mask, lead, steps[n]) as f64),
            1 if n < count && chord != 0 => {
                // the nearest one for that with the smallest step, and the next ones
                // for the others; a semitone from the voice there is nobody
                let (step, side) = (steps[n], steps[n].signum());
                let before = (0..count).filter(|m| steps[*m].signum() == side && (steps[*m].abs(), *m) < (step.abs(), n)).count() as i32;
                Some(if side == 0 { lead } else { walk(chord, lead + side, side * (before + 1)) } as f64)
            }
            2 => self.held.get(n).map(|k| *k as f64),
            _ => None,
        });
    }
}

impl Processor for Harmony {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        for e in cx.notes {
            self.held.retain(|k| *k != e.pitch);
            if e.vel > 0.0 && self.held.len() < 32 {
                let at = self.held.partition_point(|k| *k < e.pitch);
                self.held.insert(at, e.pitch);
            }
        }
        let (l, r) = inputs.audio(0);
        let (start, period) = self.ear.listen(l, r, cx.sr);
        let sings = self.ear.period > 0.0;
        let sung = self.ear.sung(cx.sr);
        let block = BLOCK as f64 / cx.sr;
        let (key, scale) = (g(P::key) as usize, g(P::scale) as usize);
        if sings {
            if (sung - self.smooth).abs() > 1.0 {
                self.smooth = sung;
            }
            self.smooth += (sung - self.smooth) * (1.0 - (-block / 0.12).exp());
            // it does not doubt between two notes
            let new = nearest(self.smooth, key, scale);
            if (new - self.smooth).abs() + 0.15 < (self.lead - self.smooth).abs() {
                self.lead = new;
            }
        }
        if self.lead > 0.0 {
            self.aim(g(P::way) as usize, scaled(scale, key as u32), g(P::count) as usize, [P::s1, P::s2, P::s3, P::s4].map(|s| g(s) as i32));
        }
        let loud = |x: f64| if x <= -59.9 { 0.0 } else { db(x) };
        let (people, human) = (g(P::people) as usize, g(P::human));
        let vibrato = (sung - self.smooth) * g(P::keep);
        let glide = 1.0 - (-block / g(P::glide)).exp();
        let slow = 1.0 - (-block / 0.25).exp();
        let quick = pole(0.015, cx.sr);
        let levels = [P::l1, P::l2, P::l3, P::l4].map(|l| loud(g(l)));
        // what has no pitch is the same for all: together it would be too much
        let all = loud(g(P::voices)) / (people as f64).sqrt() * if sings { 1.0 } else { g(P::words) };
        let mut y = [[0.0; BLOCK]; 2];
        for (at, s) in self.singers.iter_mut().enumerate() {
            let (n, who) = (at / PEOPLE, at % PEOPLE);
            s.drift[0] += (s.dice.tick() - s.drift[0]) * slow;
            s.drift[1] += (s.drift[0] - s.drift[1]) * slow;
            let goal = self.goals[n].filter(|_| who < people);
            let level = if goal.is_some() { levels[n] * all } else { 0.0 };
            if level == 0.0 && s.level < 1e-4 {
                s.now = 0.0;
                continue;
            }
            if let Some(goal) = goal {
                // who comes in does not come from another note
                s.now = if s.now == 0.0 { goal } else { s.now + (goal - s.now) * glide };
            }
            // no two are alike: how late, how far and how big each one is
            let own = [0.0, 1.0, 0.45, 0.7, 0.25, 0.9, 0.55, 0.1, 0.8, 0.35, 0.95, 0.6][at];
            let far = (2.0 / slow).sqrt() * s.drift[1] * human * 0.28;
            let ratio = if sings { ((s.now + vibrato + far - sung) / 12.0).exp2().clamp(0.2, 5.0) } else { 1.0 };
            let formant = ((g(P::formant) + (own - 0.5) * 1.2 * human) / 12.0).exp2();
            let late = LATE as f64 + human * (0.004 + 0.022 * own) * cx.sr;
            let side = [-0.6, 0.6, -0.25, 0.25][n] + [0.0, 0.4, -0.4][who] * if n % 2 == 0 { 1.0 } else { -1.0 };
            let pan = (side * g(P::spread)).clamp(-1.0, 1.0);
            let every = (period / ratio).max(8.0);
            for i in 0..BLOCK {
                s.level += (level - s.level) * quick;
                s.wait -= 1.0;
                if s.wait <= 0.0 {
                    s.wait += every;
                    let slot = s.grains.iter().position(|g| !g.on).unwrap_or(0);
                    let middle = self.ear.near((start + i) as f64 - late);
                    let half = period.min(LATE as f64 * 0.62 / formant.max(1.0));
                    s.grains[slot] = Grain { middle, half, turn: -1.0, by: 1.0 / half, on: true };
                }
                let mut sum = [0.0; 2];
                for grain in s.grains.iter_mut().filter(|g| g.on) {
                    let w = 0.5 + 0.5 * (grain.turn * PI).cos();
                    let x = self.ear.read(grain.middle + grain.turn * grain.half * formant);
                    sum = [sum[0] + x[0] * w, sum[1] + x[1] * w];
                    grain.turn += grain.by;
                    grain.on = grain.turn < 1.0;
                }
                let k = s.level / ratio.max(1.0).sqrt();
                y[0][i] += sum[0] * k * (1.0 - pan);
                y[1][i] += sum[1] * k * (1.0 + pan);
            }
        }
        for (i, dry) in self.voice.to(loud(g(P::dry)), BLOCK).enumerate() {
            let own = self.ear.ago(start + i);
            (out[0].l[i], out[0].r[i]) = (y[0][i] + own[0] * dry, y[1][i] + own[1] * dry);
        }
    }

    /// What is sung and what the first voice sings, as notes.
    fn tell(&self, said: &mut [f64; SAID]) {
        if self.ear.period > 0.0 {
            (said[0], said[1]) = (self.smooth, self.goals[0].unwrap_or(0.0));
        }
    }
}

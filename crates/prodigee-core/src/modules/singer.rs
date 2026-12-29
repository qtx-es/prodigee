use super::voices::Slow;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, log, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, SAID, Signal, Sound};
use crate::lyrics::Mouth;
use crate::voice::{BANDS, Frame, HOP, POINTS, Voice, point, voice};
use std::f64::consts::{PI, TAU};

/// How late it sounds: what is said before a vowel has to fit here, so that the
/// vowel is what comes in time.
const LATE: usize = 21600;
pub const MOST: usize = 6;
const LEGS: usize = 64;
/// The largest of its transforms, for 96 kHz.
const LONG: usize = 2048;
/// Of the noise.
const STEP: usize = 128;

crate::params! {
    voice: choice("Voice", "Voice", crate::voice::NAMES, 0),
    engine: choice("Engine", "Voice", &["studio", "live"], 0),
    vowel: choice("No words", "Voice", &["ah", "eh", "ee", "oh", "oo", "la", "na", "mm"], 0),
    force: lin("Force", "Way", 0.0, 1.0, 0.5, ""),
    rough: lin("Rough", "Way", 0.0, 1.0, 0.0, ""),
    turn: whole("Another take", "Studio", 1.0, 20.0, 1.0, ""),
    air: lin("Air", "Studio", -12.0, 12.0, 0.0, "dB"),
    talk: lin("Said", "Studio", 0.0, 1.0, 0.0, ""),
    whisper: lin("Whisper", "Studio", 0.0, 1.0, 0.0, ""),
    size: lin("Throat", "Throat", -6.0, 6.0, 0.0, "st"),
    breath: lin("Breath", "Throat", 0.0, 1.0, 0.15, ""),
    bright: lin("Bright", "Throat", -1.0, 1.0, 0.0, ""),
    open: lin("Mouth", "Throat", -1.0, 1.0, 0.0, ""),
    alive: lin("Alive", "Throat", 0.0, 2.0, 1.0, "x"),
    oct: whole("Octave", "Pitch", -2.0, 2.0, 0.0, ""),
    semi: whole("Semi", "Pitch", -12.0, 12.0, 0.0, "st"),
    tune: lin("Tune", "Line", -50.0, 50.0, 0.0, "ct"),
    glide: log("Glide", "Line", 0.005, 0.6, 0.06, "s"),
    scoop: lin("From below", "Line", 0.0, 1.0, 0.25, ""),
    human: lin("Human", "Line", 0.0, 1.0, 0.4, ""),
    vibrato: lin("Vibrato", "Vibrato", 0.0, 1.0, 0.45, ""),
    rate: lin("Rate", "Vibrato", 3.0, 8.0, 5.4, "Hz"),
    wait: lin("Wait", "Vibrato", 0.0, 2.0, 0.35, "s"),
    inhale: lin("Breaths", "Words", 0.0, 1.0, 0.4, ""),
    letters: lin("Consonants", "Words", -12.0, 12.0, 0.0, "dB"),
    pace: lin("Pace", "Words", 0.5, 2.0, 1.0, "x"),
    vel: lin("Velocity", "Words", 0.0, 1.0, 0.5, ""),
    timing: choice("Timing", "Words", &["on the beat", "live"], 0),
    singers: whole("Singers", "Several", 1.0, MOST as f32, 1.0, ""),
    apart: lin("Apart", "Several", 0.0, 1.0, 0.4, ""),
    width: lin("Width", "Several", 0.0, 1.0, 0.7, ""),
    level: lin("Level", "Output", -60.0, 6.0, -6.0, "dB"),
}

pub static SPEC: Spec = Spec {
    kind: "singer",
    title: "Singer",
    about: "Sings words, as a person. Each note of its clips has a syllable: the operation `sing` takes the text of a clip and shares it among its notes in order, `-` holds the syllable before in another note. Alba, Vera (women), Bruno and Hugo (men) sing in Spanish of Spain; Skye, June (women), Cole and Reed (men) in English of the United States; Knox, Dax, Ivor (men) and Raven (a woman) come from metal, in English, and are who can shout and scream. Each one can sing the words of the other language too. Women are at ease from 57 to 76, men from 40 to 64. With `engine` in studio (the usual) each phrase is sung aside in some seconds, and until then a sketch sounds; it follows the notes, `oct`, `semi`, `turn` (another number, and it is sung in another way), `singers` (doubles, each one really sung), `apart`, `width`, `air` and `level`. The velocity of the notes is how strong they are sung: a phrase around 0.55 is sung near and soft, around 0.8 as usual, and over 0.9 pushed; `force` moves that and `vel` is how much the velocity counts. For more than singing: `rough` tears the voice, a little on the accents around 0.2, a shout at 0.5, a scream over 0.8, and only the notes that are strong; `whisper` leaves only the air, more in the soft notes, where a breath starts and where it ends; `talk` makes the pitch go up to each accent and fall as who raps, instead of holding the notes. Those three, `force` and the others of the line can be automated: each phrase is sung as they are when it starts, so that one person whispers a verse and screams the last chorus. Who raps writes the notes 3 to 5 semitones over who talks. `glide`, `scoop`, `human`, `vibrato`, `rate` and `wait` draw the line of the pitch. Write the melody as the words are said: short notes for the syllables that weigh little, longer and higher ones for those that carry the accent, rests of a beat or more to breathe, and vowels in the long notes. The other knobs are of the engine live, for playing with the keyboard: `size` makes the throat smaller; there, if `timing` is on the beat, everything else waits 0.45 s for it. One melody at a time: for harmonies, use another one. It is dry: give it a reverb and some compression.",
    color: [150, 74, 92],
    params: PARAMS,
    inputs: &[cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: &[
        Preset { name: "Alba, close", group: "Spanish", params: "voice=Alba air=2 breath=0.3 force=0.35 vibrato=0.25" },
        Preset { name: "Alba, on stage", group: "Spanish", params: "voice=Alba force=0.75 breath=0.05 vibrato=0.45 bright=0.15" },
        Preset { name: "Vera, two at once", group: "Spanish", params: "voice=Vera singers=2 apart=0.3 width=0.8" },
        Preset { name: "Bruno, ballad", group: "Spanish", params: "voice=Bruno air=1.5 force=0.45 breath=0.2 vibrato=0.35" },
        Preset { name: "Bruno, on stage", group: "Spanish", params: "voice=Bruno force=0.8 breath=0.05 vibrato=0.4 bright=0.2" },
        Preset { name: "Hugo, low", group: "Spanish", params: "voice=Hugo oct=-1 air=1" },
        Preset { name: "Skye, close", group: "English", params: "voice=Skye air=2 breath=0.35 force=0.3 vibrato=0.2" },
        Preset { name: "Skye, pop", group: "English", params: "voice=Skye singers=2 apart=0.15 width=0.5 air=3 force=0.65 breath=0.1 vibrato=0.3 bright=0.2" },
        Preset { name: "June, one take", group: "English", params: "voice=June air=1" },
        Preset { name: "Cole, ballad", group: "English", params: "voice=Cole air=1.5 force=0.45 breath=0.2 vibrato=0.3" },
        Preset { name: "Cole, on stage", group: "English", params: "voice=Cole force=0.8 vibrato=0.35 bright=0.2" },
        Preset { name: "Reed, low", group: "English", params: "voice=Reed oct=-1 air=1" },
        Preset { name: "Knox, raps angry", group: "Rap and metal", params: "voice=Knox talk=1 rough=0.35 force=0.8 vibrato=0 scoop=0.2 glide=0.03 human=0.7 vel=1" },
        Preset { name: "Knox, screams", group: "Rap and metal", params: "voice=Knox talk=0.7 rough=0.9 force=0.9 vibrato=0 glide=0.03 human=0.8 vel=0.8" },
        Preset { name: "Dax, whispers near", group: "Rap and metal", params: "voice=Dax whisper=0.5 rough=0 force=0.2 talk=0.3 vibrato=0.05 human=0.6 air=2" },
        Preset { name: "Ivor, hardcore", group: "Rap and metal", params: "voice=Ivor talk=0.85 rough=0.6 force=0.9 vibrato=0 glide=0.03 human=0.8" },
        Preset { name: "Raven, sings and breaks", group: "Rap and metal", params: "voice=Raven rough=0.3 whisper=0.15 force=0.6 vibrato=0.25 scoop=0.4 human=0.6 vel=1" },
        Preset { name: "Doubled", group: "Others", params: "singers=2 apart=0.35 width=1" },
        Preset { name: "Six in a room", group: "Others", params: "singers=6 apart=0.6 width=1 vibrato=0.4" },
        Preset { name: "Whisper", group: "Others", params: "engine=live breath=1 force=0.1 vibrato=0" },
        Preset { name: "Machine", group: "Others", params: "engine=live glide=0.005 scoop=0 human=0 vibrato=0 force=0.7" },
    ],
    sampler: false,
    zones: 0,
    latency: |p| if p[P::timing as usize] < 0.5 && !aside(p) { LATE } else { 0 },
    plugin: None,
    build: |sr| {
        crate::voice::load();
        Box::new(Singer::new(sr))
    },
};

/// What it sings is made before: it does not have to come late.
fn aside(p: &[f64]) -> bool {
    p[P::engine as usize] < 0.5 && crate::voice::person(p[P::voice as usize])
}

/// A piece of what the mouth does: some frames, or a sound that lasts.
#[derive(Clone, Copy)]
struct Leg {
    unit: u16,
    /// Frames, if it goes through them.
    from: f64,
    to: f64,
    holds: bool,
    /// When, in samples.
    start: f64,
    end: f64,
    /// It is a consonant, for its level.
    letter: bool,
    /// Air that goes in before a phrase.
    inhale: bool,
}

/// The pitch that it goes to, from a moment on.
#[derive(Clone, Copy, Default)]
struct Goal {
    at: f64,
    pitch: f64,
    vel: f64,
    /// It comes from silence: it does not slide from the note before.
    fresh: bool,
    taken: bool,
}

/// What each of the singers of a group has of its own.
struct Throat {
    next: f64,
    cycle: f64,
    out: [Vec<f64>; 2],
    drift: Slow,
    slower: Slow,
    jitter: Noise,
    noise: Noise,
    phase: f64,
    late: f64,
    pan: f64,
    detune: f64,
    size: f64,
    /// What the throat never does twice the same: the pitch, and each part of the spectrum.
    shiver: [Slow; 2],
    flutter: [[Slow; 2]; PARTS],
    moves: [f64; PARTS],
    /// How it spreads each pulse in time.
    spread: Vec<f64>,
}

/// Places of the spectrum that move on their own, from low to high.
const PARTS: usize = 7;

/// A pulse of a throat is not a click: each part of the spectrum comes at its own
/// moment, some a millisecond before others. Without this a voice buzzes.
fn spread(which: u32, n: usize, sr: f64) -> Vec<f64> {
    let mut dice = Noise::new(which * 1201 + 17);
    let late: Vec<f64> = (0..64).map(|_| dice.tick() * 0.5 + 0.5).collect();
    let bin = sr / n as f64;
    let mut phase = 0.0;
    (0..=n / 2).map(|i| {
        let hertz = i as f64 * bin;
        // the lowest ones keep their shape
        let most = 0.004 * (1.0 - (-(hertz / 3200.0).powf(1.3)).exp());
        let x = (hertz / 420.0).min(62.9);
        let (k, t) = (x as usize, 0.5 - 0.5 * (PI * x.fract()).cos());
        phase -= TAU * bin * most * (late[k] + (late[k + 1] - late[k]) * t);
        phase
    }).collect()
}

struct Singer {
    sr: f64,
    /// Samples since it was made.
    now: f64,
    legs: Vec<Leg>,
    goals: Vec<Goal>,
    key: Option<u8>,
    mouth: Mouth,
    /// Which vowel sounds, and where it is in `legs`.
    heart: u8,
    held: Option<usize>,
    /// When the last note started and when it was let go.
    since: f64,
    ends: f64,
    /// Its voice, as a place in memory: one made here can take the place of another.
    which: usize,
    pitch: f64,
    speed: f64,
    vel: f64,
    loud: f64,
    age: f64,
    throats: [Throat; MOST],
    n: usize,
    re: Vec<f64>,
    im: Vec<f64>,
    window: Vec<f64>,
    grain: u64,
    level: Ramp,
    count: Ramp,
    /// Of its air, when it was sung aside.
    shelf: [BiquadState; 2],
    seen: [f64; 3],
    /// How near it is to the end of the phrase, from 0 to 1.
    falls: f64,
}

impl Singer {
    fn new(sr: f64) -> Self {
        let n = if sr > 50_000.0 { LONG } else { LONG / 2 };
        Singer {
            sr,
            now: 0.0,
            legs: Vec::with_capacity(LEGS),
            goals: Vec::with_capacity(32),
            key: None,
            mouth: Mouth::default(),
            heart: b'_',
            held: None,
            since: 0.0,
            ends: 0.0,
            which: 0,
            pitch: 60.0,
            speed: 0.0,
            vel: 0.8,
            loud: 0.8,
            age: 0.0,
            throats: std::array::from_fn(|i| {
                let mut dice = Noise::new(i as u32 * 7919 + 77);
                dice.tick();
                let mut roll = || if i == 0 { 0.0 } else { dice.tick() };
                Throat {
                    next: 0.0,
                    cycle: 0.0,
                    out: [vec![0.0; 2 * LONG], vec![0.0; 2 * LONG]],
                    drift: Slow::new(i as u32 * 31 + 5),
                    slower: Slow::new(i as u32 * 57 + 11),
                    jitter: Noise::new(i as u32 * 101 + 3),
                    noise: Noise::new(i as u32 * 211 + 9),
                    phase: i as f64 * 0.37,
                    late: roll().abs(),
                    pan: if i == 0 { 0.0 } else { (0.35 + 0.65 * (i / 2 + 1) as f64 / 3.0).min(1.0) * if i % 2 == 0 { 1.0 } else { -1.0 } },
                    detune: roll(),
                    size: roll(),
                    shiver: [Slow::new(i as u32 * 71 + 23), Slow::new(i as u32 * 83 + 29)],
                    flutter: std::array::from_fn(|k| [Slow::new((i * PARTS + k) as u32 * 97 + 41), Slow::new((i * PARTS + k) as u32 * 103 + 43)]),
                    moves: [0.0; PARTS],
                    spread: spread(i as u32, n, sr),
                }
            }),
            n,
            re: vec![0.0; LONG],
            im: vec![0.0; LONG],
            window: (0..4 * STEP).map(|i| 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / (4 * STEP) as f64).cos()).collect(),
            grain: 0,
            shelf: Default::default(),
            level: Ramp::default(),
            count: Ramp::default(),
            seen: [0.0; 3],
            falls: 0.0,
        }
    }

    fn push(&mut self, leg: Leg) {
        if leg.end > leg.start && self.legs.len() < LEGS {
            self.legs.push(leg);
        }
    }

    /// Goes through some sounds, the last of which starts at `at`, and not
    /// before `from`. Returns when it ends.
    fn say(&mut self, voice: &Voice, sounds: &[u8], at: f64, from: f64, pace: f64) -> f64 {
        let hop = HOP * self.sr / pace;
        let count = sounds.len().saturating_sub(1);
        if count == 0 {
            return at;
        }
        let unit = |i: usize| voice.unit(sounds[i], sounds[i + 1]).map(|u| (u, voice.about(u)));
        // one that nobody said is a jump that the joints make soft
        let long = |i: usize| unit(i).map_or(8.0, |(_, u)| u.len as f64);
        let last = unit(count - 1).map_or(4.0, |(_, u)| u.cut as f64);
        let whole = (0..count - 1).map(long).sum::<f64>() + last;
        let k = ((at - from).max(0.004 * self.sr) / (whole * hop)).min(1.0);
        let mut time = at - whole * hop * k;
        for i in 0..count {
            let frames = long(i);
            let end = if i + 1 < count {
                time + frames * hop * k
            } else {
                // what is left of it is after its moment, and not in a hurry
                at + (frames - last) * hop * k.max(0.6)
            };
            let letter = !voice.is_vowel(sounds[i]) || !voice.is_vowel(sounds[i + 1]);
            if let Some((unit, u)) = unit(i) {
                let to = (u.len - 1) as f64;
                if i + 1 < count {
                    self.push(Leg { unit, from: 0.0, to, holds: false, start: time, end, letter, inhale: false });
                } else {
                    let cut = u.cut as f64;
                    self.push(Leg { unit, from: 0.0, to: cut, holds: false, start: time, end: at, letter, inhale: false });
                    self.push(Leg { unit, from: cut, to, holds: false, start: at, end, letter: false, inhale: false });
                }
            } else {
                let half = if i + 1 < count { (time + end) / 2.0 } else { at };
                for (s, a, b) in [(sounds[i], time, half), (sounds[i + 1], half, end)] {
                    if let Some(unit) = voice.unit(s, s) {
                        self.push(Leg { unit, from: 0.0, to: 0.0, holds: true, start: a, end: b, letter, inhale: false });
                    }
                }
            }
            time = end;
        }
        time
    }

    fn hold(&mut self, voice: &Voice, sound: u8, from: f64) {
        self.held = None;
        if let Some(unit) = voice.unit(sound, sound) {
            self.held = Some(self.legs.len());
            self.push(Leg { unit, from: 0.0, to: 0.0, holds: true, start: from, end: f64::INFINITY, letter: false, inhale: false });
        }
    }

    /// The note ends at `at`: what is left of its syllable goes before.
    fn close(&mut self, voice: &Voice, at: f64, p: &[f64]) {
        let Some(held) = self.held else { return };
        let from = self.legs[held].start.max(self.now);
        let mut sounds = [0u8; 16];
        let n = self.tail(&mut sounds, b'_');
        self.ends = at.max(self.since + 0.03 * self.sr);
        let first = self.legs.len();
        self.say(voice, &sounds[..n], self.ends, from, p[P::pace as usize]);
        let start = self.legs.get(first).map_or(self.ends, |l| l.start);
        self.legs[held].end = start;
    }

    /// The vowel that sounds, what comes after it in its syllable, and `then`.
    fn tail(&self, sounds: &mut [u8; 16], then: u8) -> usize {
        sounds[0] = self.heart;
        let mut n = 1;
        for s in self.mouth.sounds().iter().skip(self.mouth.heart + 1).copied().chain([then]) {
            if sounds[n - 1] != s && n < 16 {
                sounds[n] = s;
                n += 1;
            }
        }
        n
    }

    fn open(&mut self, voice: &Voice, given: Option<Mouth>, at: f64, pitch: f64, vel: f64, p: &[f64]) {
        let g = |i: P| p[i as usize];
        let holds = given.is_some_and(|m| m.holds());
        let default = || {
            let sounds: &[u8] = match (g(P::vowel) as usize, voice.tongue) {
                (0, _) => b"a",
                (1, crate::lyrics::Tongue::English) => b"E",
                (1, _) => b"e",
                (2, _) => b"i",
                (3, _) => b"o",
                (4, _) => b"u",
                (5, _) => b"la",
                (6, _) => b"na",
                _ => b"m",
            };
            let mut mouth = Mouth::of(sounds);
            mouth.heart = sounds.len() - 1;
            mouth
        };
        // it goes on from the last note if there is no hole between them
        let joined = self.held.is_some() && at - self.ends < 0.045 * self.sr;
        let mouth = match given {
            Some(m) if !holds && m.sounds().iter().all(|s| voice.has(*s)) && !m.sounds().is_empty() => m,
            Some(_) if holds => if self.mouth.sounds().is_empty() { default() } else { self.mouth },
            _ => default(),
        };
        let held = self.held.filter(|h| joined && self.legs[*h].start < at);
        let started = held.is_some_and(|h| self.legs.get(h + 1).is_some_and(|l| l.start <= self.now));
        if let Some(h) = held.filter(|_| !started) {
            self.legs.truncate(h + 1);
            self.legs[h].end = f64::INFINITY;
            if !holds {
                let from = self.legs[h].start.max(self.now).max(self.since + 0.35 * (at - self.since));
                let mut sounds = [0u8; 16];
                let onset = &mouth.sounds()[..=mouth.heart.min(mouth.sounds().len() - 1)];
                let mut n = self.tail(&mut sounds, onset[0]);
                for s in &onset[1..] {
                    if sounds[n - 1] != *s && n < 16 {
                        sounds[n] = *s;
                        n += 1;
                    }
                }
                if n > 1 {
                    let first = self.legs.len();
                    let end = self.say(voice, &sounds[..n], at, from, g(P::pace));
                    self.legs[h].end = self.legs.get(first).map_or(at, |l| l.start);
                    self.hold(voice, onset[onset.len() - 1], end);
                }
            }
        } else {
            let from = self.now.max(self.ends - 0.02 * self.sr).max(self.legs.last().map_or(0.0, |l| if l.end.is_finite() { l.start.min(self.ends) } else { 0.0 }));
            // what was left of the one before stops where this one starts
            let mut sounds = [b'_'; 16];
            let mut n = 1;
            for s in &mouth.sounds()[..=mouth.heart.min(mouth.sounds().len() - 1)] {
                if n < 16 {
                    sounds[n] = *s;
                    n += 1;
                }
            }
            let first = self.legs.len();
            let end = self.say(voice, &sounds[..n], at, from, g(P::pace));
            let start = self.legs.get(first).map_or(at, |l| l.start);
            self.legs[..first].iter_mut().for_each(|l| l.end = l.end.min(start.max(l.start)));
            self.hold(voice, sounds[n - 1], end);
            // after a rest there is time to take air
            let begins = self.now.max(self.ends + 0.1 * self.sr).max(start - 0.34 * self.sr);
            if g(P::inhale) > 0.0 && at - self.ends > 0.5 * self.sr && start - begins > 0.12 * self.sr && self.legs.len() < LEGS {
                if let Some(unit) = voice.unit(sounds[n - 1], sounds[n - 1]) {
                    self.legs.insert(first, Leg { unit, from: 0.0, to: 0.0, holds: true, start: begins, end: start, letter: false, inhale: true });
                    self.held = self.held.map(|h| h + 1);
                }
            }
        }
        if !holds || held.is_none() {
            self.heart = mouth.sounds()[mouth.heart.min(mouth.sounds().len() - 1)];
        }
        self.mouth = mouth;
        self.since = at;
        self.ends = f64::INFINITY;
        let fresh = held.is_none();
        // the pitch changes in the consonant: it arrives with the vowel
        let start = if fresh { at - 0.12 * self.sr } else { at - (g(P::glide) * 1.5).min(0.24) * self.sr };
        if self.goals.len() == self.goals.capacity() {
            self.goals.remove(0);
        }
        self.goals.push(Goal { at: start.max(self.now), pitch, vel, fresh, taken: false });
    }

    /// How the mouth is in a moment, with the joints made soft.
    fn frame(&self, voice: &Voice, time: f64, letters: f64, inhale: f64) -> Option<Frame> {
        let i = self.legs.iter().rposition(|l| l.start <= time && time < l.end)?;
        let at = |l: &Leg, time: f64| {
            let f = if l.holds {
                // back and forth, so that it does not stand still
                let long = (voice.about(l.unit).len - 1) as f64;
                let x = (time - l.start) / self.sr;
                long * (0.5 - 0.17 * (TAU * 0.43 * x).cos() - 0.13 * (TAU * 0.71 * x).cos())
            } else {
                l.from + (l.to - l.from) * ((time - l.start) / (l.end - l.start)).clamp(0.0, 1.0)
            };
            voice.frame(l.unit, f)
        };
        let leg = self.legs[i];
        let mut frame = at(&leg, time);
        if leg.inhale {
            // it grows, and stops at once
            let x = ((time - leg.start) / (leg.end - leg.start)).clamp(0.0, 1.0);
            let shape = (x / 0.7).min(1.0).powf(0.6) * ((1.0 - x) / 0.15).min(1.0);
            frame.voiced = 0.0;
            frame.env.iter_mut().enumerate().for_each(|(i, e)| *e = *e * 0.6 + to_db(shape.max(1e-3)) - 16.0 - 14.0 * (1.0 - i as f64 / 40.0).max(0.0) + to_db(inhale) + 8.0);
        }
        for (other, before) in [(i.checked_sub(1).map(|j| self.legs[j]), true), (self.legs.get(i + 1).copied(), false)] {
            let Some(other) = other else { continue };
            let (edge, near) = if before { (leg.start, (leg.start - other.end).abs() < 2.0) } else { (leg.end, (other.start - leg.end).abs() < 2.0) };
            if !near || leg.inhale || other.inhale || (leg.unit == other.unit && leg.holds == other.holds) {
                continue;
            }
            // one that lasts can take all of the difference, little by little
            let (long, part) = match (leg.holds, other.holds) {
                (true, false) => (0.14, if before { 1.0 } else { 0.0 }),
                (false, true) => (0.05, if before { 1.0 } else { 0.0 }),
                _ => (0.03, 0.5),
            };
            let long = (long * self.sr).min((leg.end - leg.start) * 0.8).max(1.0);
            let far = (time - edge).abs() / long;
            if far >= 1.0 || part == 0.0 {
                continue;
            }
            let (mine, its) = (at(&leg, edge.min(leg.end - 1e-3)), at(&other, if before { other.end - 1e-3 } else { other.start }));
            let w = part * (0.5 + 0.5 * (PI * far).cos());
            frame.add(&its, w);
            frame.add(&mine, -w);
        }
        if leg.letter {
            // not at the edges, or the vowels would jump
            let x = ((time - leg.start) / (leg.end - leg.start)).clamp(0.0, 1.0);
            let k = letters * if leg.from == 0.0 && leg.to > 0.0 { (x * 3.0).min(1.0) } else { 1.0 };
            frame.env.iter_mut().for_each(|e| *e += k);
        }
        frame.voiced = frame.voiced.clamp(0.0, 1.0);
        frame.air.iter_mut().for_each(|a| *a = a.min(0.0));
        Some(frame)
    }

    /// The response of the throat to a pulse, in `re`: the one with the least
    /// delay that has these decibels. `level` gives them for each bin.
    fn respond(&mut self, turn: f64, who: usize) {
        let n = self.n;
        // the spectrum comes in `re`, as natural logarithms, for the first half
        for i in 1..n / 2 {
            self.re[n - i] = self.re[i];
        }
        self.im[..n].fill(0.0);
        fft(&mut self.re[..n], &mut self.im[..n]);
        let k = 1.0 / n as f64;
        self.re[0] *= k;
        self.re[n / 2] *= k;
        self.im[..n].fill(0.0);
        for i in 1..n / 2 {
            self.re[i] *= 2.0 * k;
            self.re[n - i] = 0.0;
        }
        fft(&mut self.re[..n], &mut self.im[..n]);
        // and that part of a sample that it starts late
        for i in 0..=n / 2 {
            let a = self.re[i].exp();
            let angle = self.im[i] - TAU * i as f64 / n as f64 * turn + self.throats[who].spread[i];
            let (sin, cos) = angle.sin_cos();
            // nothing at 0 Hz, that does not sound and pushes
            let a = if i < 2 { a * i as f64 * 0.5 } else { a };
            (self.re[i], self.im[i]) = (a * cos, a * sin);
        }
        self.back();
    }

    /// From half a spectrum to the sound, in `re`.
    fn back(&mut self) {
        let n = self.n;
        self.im[0] = 0.0;
        self.im[n / 2] = 0.0;
        for i in 1..n / 2 {
            (self.re[n - i], self.im[n - i]) = (self.re[i], -self.im[i]);
        }
        self.im[..n].iter_mut().for_each(|x| *x = -*x);
        fft(&mut self.re[..n], &mut self.im[..n]);
        let k = 1.0 / n as f64;
        self.re[..n].iter_mut().for_each(|x| *x *= k);
    }
}

/// What the knobs do to the spectrum, the same for a whole block.
#[derive(Clone, Copy)]
struct Colour {
    shift: f64,
    open: f64,
    tilt: f64,
    ring: f64,
    breath: f64,
    base: f64,
}

impl Colour {
    /// For one moment of the mouth: what is already strong near 3 kHz needs no help.
    fn on(self, f: &Frame) -> Colour {
        let most = |low: f64, high: f64| f.env[point(low) as usize..=point(high) as usize].iter().fold(-200.0, |a: f64, x| a.max(*x));
        Colour { ring: self.ring * ((most(200.0, 1200.0) - most(2400.0, 3800.0) - 8.0) / 14.0).clamp(0.0, 1.0), ..self }
    }

    /// Decibels of the envelope and of the air at a frequency.
    fn at(&self, f: &Frame, hertz: f64, size: f64, moves: &[f64; PARTS]) -> (f64, f64) {
        // a mouth that opens more takes the first resonance up
        let bend = 1.0 + self.open * (-(hertz / 900.0).powi(2)).exp();
        let from = hertz / (self.shift * size * bend);
        let x = point(from).min((POINTS - 1) as f64);
        let (i, t) = (x as usize, x.fract());
        let mut env = f.env[i] + (f.env[(i + 1).min(POINTS - 1)] - f.env[i]) * t;
        if from > 20000.0 {
            env -= (from - 20000.0) * 0.01;
        }
        let octaves = (hertz.max(100.0) / 1000.0).log2();
        env += self.tilt * octaves.clamp(-1.5, 3.0) + self.ring * (-((hertz - 3000.0) / 900.0).powi(2)).exp() + self.base;
        let z = (hertz / 1100.0).min(PARTS as f64 - 1.001);
        env += moves[z as usize] + (moves[z as usize + 1] - moves[z as usize]) * z.fract();
        // the air of each 3 kHz, that is all of it at the top
        let y = from / 3000.0;
        let (j, u) = (y as usize, y.fract());
        // who sings lets less air through than who reads
        let band = |j: usize| if j == 0 { -60.0 } else if j <= BANDS { f.air[j - 1] - [4.0, 4.0, 1.5, 0.0, 0.0][j - 1] * f.voiced } else { 0.0 };
        (env, (band(j) + (band(j + 1) - band(j)) * u).min(0.0))
    }
}

impl Singer {
    /// What was sung aside, in its place. Each of them has theirs.
    fn sung(&mut self, cx: &Context, p: &[f64], o: &mut Signal) {
        let g = |i: P| p[i as usize];
        let many = g(P::singers).max(1.0).sqrt();
        let (mut l, mut r) = ([0.0; BLOCK], [0.0; BLOCK]);
        for span in cx.spans {
            for clip in cx.clips {
                let Sound::Sung(parts) = &clip.sound else { continue };
                // what is said before the first beat comes before the clip, and the end rings
                let (before, after) = (1.0 / cx.step_seconds, 1.5 / cx.step_seconds);
                if clip.start - before > span.to || clip.start + clip.len + after < span.from {
                    continue;
                }
                let since = |step: f64| if cx.time.moves() { cx.time.seconds(step) } else { step * cx.step_seconds };
                let pace = if cx.time.moves() { 1.0 / cx.sr } else { cx.per_sample * cx.step_seconds };
                let (start, now) = (since(clip.start), since(span.from));
                let end = since(clip.start + clip.len);
                let turn = clip.cycle.map_or(0.0, |c| ((span.from - clip.start) / c).floor());
                let last = clip.cycle.map_or(0.0, |c| (clip.len / c).ceil() - 1.0);
                // the turn that sounds, the end of the one before, and the start of the next
                for t in [turn - 1.0, turn, turn + 1.0] {
                    if t < 0.0 || t > last || (clip.cycle.is_none() && t != 0.0) {
                        continue;
                    }
                    let base = if t == 0.0 { start } else { since(clip.start + t * clip.cycle.unwrap_or(0.0)) };
                    for (at, who, take) in parts {
                        let from = base + at;
                        // a phrase that would start when its clip is over
                        if from + crate::sung::BEFORE > end || now + BLOCK as f64 / cx.sr < from || now > from + take.seconds() as f64 {
                            continue;
                        }
                        let apart = g(P::apart);
                        let throat = &self.throats[*who];
                        let from = from + throat.late * apart * 0.03;
                        let pan = throat.pan * g(P::width);
                        let sides = [((1.0 - pan) * PI / 4.0).sin() * 2f64.sqrt(), ((1.0 + pan) * PI / 4.0).sin() * 2f64.sqrt()];
                        for i in 0..span.n {
                            let time = now + i as f64 * pace;
                            // a clip that is cut does not click
                            let k = ((end + 0.25 - time) / 0.05).clamp(0.0, 1.0);
                            let (x, _) = take.at(time - from);
                            l[span.at + i] += x * k * sides[0];
                            r[span.at + i] += x * k * sides[1];
                        }
                    }
                }
            }
        }
        let shelf = Biquad::shelf(-1.0, 6500.0, g(P::air), self.sr);
        let level = db(g(P::level) + 6.0) / many;
        for i in 0..BLOCK {
            o.l[i] += shelf.tick(&mut self.shelf[0], l[i]) * level;
            o.r[i] += shelf.tick(&mut self.shelf[1], r[i]) * level;
        }
    }
}

impl Processor for Singer {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let o = &mut out[0];
        (o.l, o.r) = ([0.0; BLOCK], [0.0; BLOCK]);
        let Some(voice) = voice(g(P::voice)) else { return };
        let which = std::ptr::from_ref(voice) as usize;
        if self.which != which {
            // each one has its own sounds
            self.which = which;
            self.legs.clear();
            self.held = None;
            self.mouth = Mouth::default();
        }
        let sr = self.sr;
        let late = if g(P::timing) < 0.5 && !aside(p) { LATE as f64 } else { 0.0 };
        for e in cx.notes {
            let at = self.now + e.at as f64 + late;
            if e.vel > 0.0 {
                let given = [e.word.spanish, e.word.english][voice.tongue as usize];
                // live there is no time for the consonants before: they go in the note
                let at = if late > 0.0 { at } else { at + 0.02 * sr };
                self.open(voice, (!given.is_empty()).then_some(given), at, e.pitch as f64, e.vel, p);
                self.key = Some(e.pitch);
            } else if self.key == Some(e.pitch) {
                self.key = None;
                self.close(voice, at, p);
            }
        }
        // the legs that are over
        let past = self.now - 0.06 * sr;
        while self.legs.len() > 1 && self.legs[0].end < past {
            self.legs.remove(0);
            self.held = self.held.and_then(|h| h.checked_sub(1));
        }

        // the pitch, once for each block: a third of a millisecond or so
        while let Some(k) = self.goals.iter().position(|g| !g.taken && g.at <= self.now) {
            self.goals.drain(..k);
            self.goals[0].taken = true;
            if self.goals[0].fresh {
                self.pitch = self.goals[0].pitch - 3.0 * g(P::scoop);
                self.speed = 0.0;
            }
            self.age = 0.0;
        }
        let dt = BLOCK as f64 / sr;
        if let Some(goal) = self.goals.first().filter(|g| g.taken) {
            // it arrives with a little more than it needed, as a throat does
            let w = 1.6 / g(P::glide).max(0.004);
            let steps = (w * dt * 4.0).ceil().max(1.0);
            for _ in 0..steps as usize {
                let dt = dt / steps;
                self.speed += (w * w * (goal.pitch - self.pitch) - 1.5 * w * self.speed) * dt;
                self.pitch += self.speed * dt;
            }
            self.vel = goal.vel;
        }
        self.age += dt;
        self.loud += (self.vel - self.loud) * (dt / 0.03).min(1.0);
        let human = g(P::human);
        let depth = (g(P::vibrato) + cx.wheel).min(1.0) * ((self.age - 0.12 - g(P::wait)) / 0.45).clamp(0.0, 1.0);
        let knobs = g(P::oct) * 12.0 + g(P::semi) + g(P::tune) / 100.0 + cx.bend + inputs.cv(0) * 12.0;
        let soft = 1.0 - g(P::vel) + g(P::vel) * self.loud / 0.8;
        let force = (g(P::force) + (self.loud - 0.8) * g(P::vel)).clamp(0.0, 1.2);
        // a phrase ends with less air, and the pitch gives way a little
        let left = (self.ends - self.now) / sr;
        let fall = if left < 0.2 { (1.0 - left / 0.2).clamp(0.0, 1.0).powi(2) } else { 0.0 };
        self.falls += (fall - self.falls) * (dt / 0.03).min(1.0);
        // and what is held grows a little
        let swell = (1.5 - 2.0 * (-self.age / 0.6).exp()) * human;
        let knobs = knobs - 0.8 * human * self.falls;
        // the low voices have more of what is heard over an orchestra
        let low = ((62.0 - self.pitch - knobs) / 8.0).clamp(0.0, 1.0);
        let colour = Colour {
            shift: (g(P::size) / 12.0).exp2(),
            open: g(P::open) * 0.35,
            // who sings pushes more than who reads
            tilt: 1.0 + (force - 0.5) * 7.0 + g(P::bright) * 4.0,
            ring: 2.0 + (force - 0.35).max(0.0) * 14.0 + 5.0 * low * (force * 2.0).min(1.0),
            breath: g(P::breath),
            base: to_db(soft.max(1e-3)) - voice.level + 3.0 + swell - 5.0 * self.falls,
        };
        let singers = g(P::singers) as usize;
        let apart = g(P::apart);
        let letters = g(P::letters);
        let n = self.n;
        let mask = 2 * LONG - 1;
        let mut shown = None;

        for t in 0..singers {
            let single = t == 0;
            let late = self.throats[t].late * apart * 0.035 * sr;
            let throat = &mut self.throats[t];
            let own = throat.detune * apart * 0.22;
            let mut drift = throat.drift.tick(6, 2.3 * dt) * 0.42 + throat.slower.tick(6, 0.6 * dt) * 0.30;
            for (slow, (rate, much)) in throat.shiver.iter_mut().zip([(11.0, 0.13), (23.0, 0.11)]) {
                drift += slow.tick(6, rate * dt) * much;
            }
            let swell = throat.slower.value(6);
            let shake = throat.phase + dt * g(P::rate) * (1.0 + 0.25 * human * throat.shiver[0].value(6)) * (1.0 + throat.detune * apart * 0.12);
            throat.phase = shake.fract();
            // no two turns of it are as wide, and it goes up faster than it comes down
            let wide = depth * (1.0 + 0.7 * human * throat.drift.value(6));
            let wave = (TAU * throat.phase + 0.18 * (TAU * throat.phase).cos()).sin() * wide;
            let alive = g(P::alive) * (0.5 + 0.5 * (human / 0.4).min(1.0));
            for (k, (pair, to)) in throat.flutter.iter_mut().zip(&mut throat.moves).enumerate() {
                let much = [0.9, 2.4, 3.6, 4.6, 5.0, 5.0, 5.0][k] * alive;
                *to = (pair[0].tick(6, 5.0 * dt) * 0.65 + pair[1].tick(6, 17.0 * dt) * 1.9) * much + wave * [0.6, 1.2, 2.0, 2.4, 2.4, 2.4, 2.4][k] * alive;
            }
            let pitch = self.pitch + knobs + own + drift * human * if single { 1.0 } else { 1.0 + apart } + wave * 0.9;
            let hertz = (440.0 * ((pitch - 69.0) / 12.0).exp2()).clamp(30.0, 2500.0);
            let size = 1.0 + throat.size * apart * 0.05;
            let (a, b) = {
                let pan = throat.pan * g(P::width);
                (((1.0 - pan) * PI / 4.0).sin(), ((1.0 + pan) * PI / 4.0).sin())
            };
            let (a, b) = (a * 2f64.sqrt(), b * 2f64.sqrt());

            // a pulse for each turn of the cords
            let period = sr / hertz;
            self.throats[t].next = self.throats[t].next.max(self.now);
            while self.throats[t].next < self.now + BLOCK as f64 {
                let at = self.throats[t].next;
                let odd = self.throats[t].jitter.tick();
                let rough = g(P::rough);
                self.throats[t].cycle += 1.0;
                let sub = if self.throats[t].cycle % 2.0 < 1.0 { 1.0 } else { -1.0 };
                self.throats[t].next = at + period * (1.0 + odd * (0.004 * human + 0.05 * rough) + sub * 0.03 * rough);
                let Some(frame) = self.frame(voice, at - late, letters, g(P::inhale)) else { continue };
                if single {
                    shown = Some(frame);
                }
                if frame.voiced < 0.02 {
                    continue;
                }
                let colour = colour.on(&frame);
                let whisper = (colour.breath - 0.6).max(0.0) / 0.4;
                let gain = to_db(frame.voiced * (1.0 - whisper).max(1e-4) * (1.0 + odd * 0.04 * human + sub * 0.35 * rough)) + 10.0 * period.log10() + 0.8 * wave + 1.2 * human * swell;
                let bin = sr / n as f64;
                for i in 0..=n / 2 {
                    let (env, air) = colour.at(&frame, i as f64 * bin, size, &self.throats[t].moves);
                    // what is not air
                    let clean = 1.0 - 10f64.powf(air / 10.0);
                    self.re[i] = ((env + gain) * 0.1151292546).max(-20.0) + 0.5 * clean.max(1e-4).ln();
                }
                let whole = at.floor();
                self.respond(at - whole, t);
                let to = whole as usize;
                let out = &mut self.throats[t].out;
                for i in 0..n {
                    // its end is taken down, or it would be heard at the start
                    let w = if i > n * 3 / 4 { (n - i) as f64 / (n / 4) as f64 } else { 1.0 };
                    out[0][(to + i) & mask] += self.re[i] * w * a;
                    out[1][(to + i) & mask] += self.re[i] * w * b;
                }
            }
        }

        // the air, in grains that cross
        while (self.grain as f64) < self.now + BLOCK as f64 {
            let at = self.grain as f64;
            self.grain += STEP as u64;
            for t in 0..singers {
                let late = self.throats[t].late * apart * 0.035 * sr;
                let Some(frame) = self.frame(voice, at - late + (2 * STEP) as f64, letters, g(P::inhale)) else { continue };
                let size = 1.0 + self.throats[t].size * apart * 0.05;
                let long = 4 * STEP;
                let old = std::mem::replace(&mut self.n, long);
                let bin = sr / long as f64;
                let colour = colour.on(&frame);
                let more = colour.breath * colour.breath;
                // without cords the air has to do all the work
                let whisper = (colour.breath - 0.6).max(0.0) / 0.4;
                for i in 0..=long / 2 {
                    let hertz = i as f64 * bin;
                    let (env, air) = colour.at(&frame, hertz, size, &self.throats[t].moves);
                    let v = frame.voiced;
                    // breath is what the cords let through: more of it at the top
                    let extra = v * more * 0.35 * (hertz / 2500.0).clamp(0.05, 1.5) + v * whisper * 6.0;
                    let part = v * 10f64.powf(air / 10.0) + (1.0 - v) + extra;
                    let a = 10f64.powf(env / 20.0) * part.sqrt();
                    let turn = self.throats[t].noise.tick() * PI;
                    let a = if hertz < 60.0 { 0.0 } else { a };
                    (self.re[i], self.im[i]) = (a * turn.cos(), a * turn.sin());
                }
                self.back();
                self.n = old;
                let pan = self.throats[t].pan * g(P::width);
                let sides = [((1.0 - pan) * PI / 4.0).sin(), ((1.0 + pan) * PI / 4.0).sin()];
                // so that what overlaps adds up to what a pulse would give
                let k = (long as f64 / 1.5).sqrt();
                // the air comes in puffs, when the cords open
                let hertz = 440.0 * ((self.pitch + knobs - 69.0) / 12.0).exp2();
                let puff = 0.55 * frame.voiced;
                let turn = hertz / sr;
                let from = (at - self.throats[t].next) * turn;
                let even = 1.0 / (1.0 + puff * puff / 2.0).sqrt();
                let out = &mut self.throats[t].out;
                for i in 0..long {
                    let y = self.re[i] * self.window[i] * k * even * (1.0 + puff * (TAU * (from + i as f64 * turn - 0.12)).cos());
                    out[0][(at as usize + i) & mask] += y * sides[0];
                    out[1][(at as usize + i) & mask] += y * sides[1];
                }
            }
        }
        let k = 1.0 / (singers as f64).sqrt();
        let base = self.now as usize;
        let levels = self.level.to(db(g(P::level)), BLOCK);
        for ((i, level), many) in (0..BLOCK).zip(levels).zip(self.count.to(k, BLOCK)) {
            let at = (base + i) & mask;
            for throat in &mut self.throats {
                o.l[i] += std::mem::take(&mut throat.out[0][at]) * level * many;
                o.r[i] += std::mem::take(&mut throat.out[1][at]) * level * many;
            }
        }
        if aside(p) {
            self.sung(cx, p, o);
        }
        self.now += BLOCK as f64;
        self.seen = [self.pitch + knobs, shown.map_or(0.0, |f| f.voiced), self.heart as f64];
    }

    fn tell(&self, said: &mut [f64; SAID]) {
        said[..3].copy_from_slice(&self.seen);
    }
}

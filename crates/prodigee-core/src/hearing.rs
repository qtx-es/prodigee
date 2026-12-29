//! What a sound is, as a musician would say it: its key, its chords and its
//! tempo.

use crate::analysis::render;
use crate::catalog::KEYS;
use crate::dsp::fft;
use crate::ops::Op;
use crate::project::{Content, Note, OUT, Project};
use crate::take::Takes;
use std::f64::consts::TAU;

/// Samples that are looked at together to know its notes.
const SIZE: usize = 16384;
/// Seconds between one look and the next.
const HOP: f64 = 0.1;

/// How strong each of the twelve notes is, from C.
pub type Chroma = [f64; 12];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub root: u8,
    pub minor: bool,
    /// How much better than the next one, from 0 to 1.
    pub sure: f32,
}

impl Key {
    pub fn name(&self) -> String {
        format!("{} {}", KEYS[self.root as usize], if self.minor { "minor" } else { "major" })
    }

    /// The one of the same notes.
    pub fn relative(&self) -> Key {
        Key { root: (self.root + if self.minor { 3 } else { 9 }) % 12, minor: !self.minor, ..*self }
    }
}

/// The kinds of chord that are told apart: name, notes and how rare they are.
pub const KINDS: [(&str, &[u8], f64); 8] = [
    ("", &[0, 4, 7], 0.0),
    ("m", &[0, 3, 7], 0.0),
    ("7", &[0, 4, 7, 10], 0.03),
    ("maj7", &[0, 4, 7, 11], 0.03),
    ("m7", &[0, 3, 7, 10], 0.03),
    ("dim", &[0, 3, 6], 0.05),
    ("sus4", &[0, 5, 7], 0.05),
    ("sus2", &[0, 2, 7], 0.06),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chord {
    /// In seconds.
    pub from: f32,
    pub to: f32,
    pub root: u8,
    /// Which one of `KINDS`.
    pub kind: usize,
}

impl Chord {
    pub fn name(&self) -> String {
        format!("{}{}", KEYS[self.root as usize], KINDS[self.kind].0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hearing {
    /// None if nothing in it has a pitch.
    pub key: Option<Key>,
    /// Cents from the usual tuning.
    pub cents: f32,
    pub notes: Chroma,
    pub chords: Vec<Chord>,
    /// None if nothing in it repeats.
    pub bpm: Option<f32>,
    /// How clear the tempo is, from 0 to 1.
    pub steady: f32,
    /// The second of its first beat.
    pub beat: f32,
}

/// The peaks of a part of a sound: their pitch as a MIDI number with decimals,
/// and how strong they are.
fn peaks(part: &[f64], sr: f64) -> Vec<(f64, f64)> {
    let n = part.len();
    let mut re: Vec<f64> = part.iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos())).collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let bin = sr / n as f64;
    let (low, high) = ((50.0 / bin) as usize + 1, ((2200.0 / bin) as usize).min(n / 2 - 2));
    let level: Vec<f64> = (0..=high + 1).map(|i| re[i].hypot(im[i]) * 4.0 / n as f64).collect();
    let most = level[low..=high].iter().copied().fold(0.0, f64::max);
    if most < 1e-4 {
        return Vec::new();
    }
    (low..=high)
        .filter(|&i| level[i] > level[i - 1] && level[i] >= level[i + 1] && level[i] > most * 0.01)
        .map(|i| {
            let [a, b, c] = [level[i - 1], level[i], level[i + 1]].map(|x| x.max(1e-9).ln());
            let at = i as f64 + 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-9);
            (69.0 + 12.0 * (at * bin / 440.0).log2(), level[i])
        })
        .collect()
}

/// The notes of some peaks. Each could be a harmonic of a lower one, and gives it
/// a part.
fn chroma(peaks: &[(f64, f64)], cents: f64, only_under: f64) -> Chroma {
    let mut all = [0.0; 12];
    for (pitch, level) in peaks {
        // down there it could be a drum: only the bass is looked for
        let level = if *pitch < 45.0 && only_under > 100.0 { level * 0.1 } else { *level };
        for (harmonic, part) in [(1.0f64, 1.0), (2.0, 0.55), (3.0, 0.35), (4.0, 0.2), (5.0, 0.12)] {
            let at = pitch - cents / 100.0 - 12.0 * harmonic.log2();
            if at > only_under {
                continue;
            }
            let near = at.round();
            // between two keys it is of none
            let close = 1.0 - ((at - near).abs() / 0.5).powi(2);
            all[(near as i64).rem_euclid(12) as usize] += part * level.sqrt() * close;
        }
    }
    all
}

/// The same of the last sound, for the screens. It has to be of 16384 samples.
pub fn chroma_of(part: &[f64], sr: f64) -> Chroma {
    chroma(&peaks(part, sr), 0.0, 200.0)
}

/// How each note counts in a key: from many songs.
const MAJOR: Chroma = [0.238, 0.006, 0.111, 0.006, 0.137, 0.094, 0.016, 0.214, 0.009, 0.080, 0.008, 0.081];
const MINOR: Chroma = [0.220, 0.006, 0.104, 0.123, 0.019, 0.103, 0.012, 0.214, 0.062, 0.022, 0.061, 0.052];

/// How alike two are, leaving how strong they are aside: from -1 to 1.
fn alike(a: &Chroma, b: impl Fn(usize) -> f64) -> f64 {
    let (ma, mb) = (a.iter().sum::<f64>() / 12.0, (0..12).map(&b).sum::<f64>() / 12.0);
    let (mut both, mut pa, mut pb) = (0.0, 1e-12, 1e-12);
    for i in 0..12 {
        let (x, y) = (a[i] - ma, b(i) - mb);
        both += x * y;
        pa += x * x;
        pb += y * y;
    }
    both / (pa * pb).sqrt()
}

/// How much a chord belongs to a key, from its root and its kind.
fn belongs(root: u8, minor: bool, c: &Chord) -> f64 {
    let degree = (c.root + 12 - root) % 12;
    let small = matches!(KINDS[c.kind].0, "m" | "m7");
    let dim = KINDS[c.kind].0 == "dim";
    let open = KINDS[c.kind].0.starts_with("sus");
    let at = |good: f64, is: bool| if is || open { good } else { 0.0 };
    if minor {
        match degree {
            0 => at(1.0, small),
            5 => at(0.6, small),
            // the fifth is of both kinds
            7 => if small { 0.5 } else { 0.65 },
            3 | 8 | 10 => at(0.5, !small && !dim),
            2 => at(0.3, dim),
            _ => 0.0,
        }
    } else {
        match degree {
            0 => at(1.0, !small && !dim),
            5 => at(0.6, !small && !dim),
            7 => at(0.65, !small && !dim),
            2 | 4 | 9 => at(0.5, small),
            11 => at(0.3, dim),
            _ => 0.0,
        }
    }
}

/// The key that goes best with these notes, and with the chords if they are
/// known: a song starts at home, or ends there.
pub fn key(notes: &Chroma, chords: &[Chord]) -> Option<Key> {
    if notes.iter().sum::<f64>() <= 0.0 {
        return None;
    }
    let mut all: Vec<(f64, u8, bool)> = (0..24u8).map(|k| {
        let (root, minor) = (k % 12, k >= 12);
        let profile = if minor { &MINOR } else { &MAJOR };
        let mut good = alike(notes, |i| profile[(i + 12 - root as usize) % 12]);
        let long: f64 = chords.iter().map(|c| (c.to - c.from) as f64).sum();
        if long > 0.0 {
            good += 0.6 * chords.iter().map(|c| (c.to - c.from) as f64 * belongs(root, minor, c)).sum::<f64>() / long;
            for (c, much) in [(chords.first(), 0.22), (chords.last(), 0.12)] {
                good += c.filter(|c| c.root == root && belongs(root, minor, c) == 1.0).map_or(0.0, |_| much);
            }
        }
        (good, root, minor)
    }).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (best, root, minor) = all[0];
    (best > 0.2).then(|| Key { root, minor, sure: ((best - all[1].0) * 8.0).clamp(0.0, 1.0) as f32 })
}

/// How well a chord goes with what sounds, and with its bass.
fn fits(notes: &Chroma, bass: &Chroma, root: usize, kind: usize) -> f64 {
    let (_, of, rare) = KINDS[kind];
    let has = |i: usize| of.contains(&(((i + 12 - root) % 12) as u8)) as u8 as f64;
    let low = bass.iter().copied().fold(1e-9, f64::max);
    alike(notes, has) + 0.12 * bass[root] / low - rare
}

/// The chord that goes best with these notes, and how well, from 0 to 1.
pub fn chord(notes: &Chroma, bass: &Chroma) -> Option<(u8, usize, f64)> {
    (notes.iter().sum::<f64>() > 0.0).then(|| {
        (0..12 * KINDS.len()).map(|k| ((k % 12) as u8, k / 12, fits(notes, bass, k % 12, k / 12))).max_by(|a, b| a.2.total_cmp(&b.2)).expect("many")
    })
}

/// How much the sound grows in each moment, and seconds between two of them.
fn growth(x: &[f64], sr: f64) -> (Vec<f64>, f64) {
    const PART: usize = 1024;
    let hop = (sr * 0.006) as usize;
    let count = x.len() / hop;
    let levels = shared(count, |i| {
        let from = (i * hop) as i64 - PART as i64 / 2;
        let get = |k: usize| usize::try_from(from + k as i64).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0);
        let mut re: Vec<f64> = (0..PART).map(|k| get(k) * (0.5 - 0.5 * (TAU * k as f64 / PART as f64).cos())).collect();
        let mut im = vec![0.0; PART];
        fft(&mut re, &mut im);
        // bands that get wider, as those of the ear
        let mut bands = [0.0f64; 24];
        for k in 1..PART / 2 {
            let band = ((k as f64).log2() / 9.0 * 24.0) as usize;
            bands[band.min(23)] += re[k].powi(2) + im[k].powi(2);
        }
        bands.map(|p| (1.0 + 300.0 * p.sqrt() / PART as f64 * 4.0).ln())
    });
    let mut flux: Vec<f64> = (0..count).map(|i| if i < 2 { 0.0 } else { levels[i].iter().zip(&levels[i - 2]).map(|(a, b)| (a - b).max(0.0)).sum() }).collect();
    // only what stands out of what is around
    let wide = (0.4 / (hop as f64 / sr)) as usize;
    let mut sums = vec![0.0];
    flux.iter().for_each(|x| sums.push(sums[sums.len() - 1] + x));
    for (i, x) in flux.iter_mut().enumerate() {
        let (a, b) = (i.saturating_sub(wide), (i + wide + 1).min(count));
        *x = (*x - (sums[b] - sums[a]) / (b - a) as f64).max(0.0);
    }
    (flux, hop as f64 / sr)
}

/// The tempo, how clear it is and the second of its first beat.
fn pulse(x: &[f64], sr: f64) -> Option<(f64, f64, f64)> {
    let (flux, hop) = growth(x, sr);
    let power: f64 = flux.iter().map(|x| x * x).sum();
    if power <= 1e-9 || flux.len() as f64 * hop < 1.5 {
        return None;
    }
    // how much it repeats after some time
    let most = ((2.6 / hop) as usize * 4).min(flux.len() - 1);
    let again: Vec<f64> = shared(most + 2, |lag| {
        if lag >= flux.len() { return 0.0; }
        let sum: f64 = flux[lag..].iter().zip(&flux).map(|(a, b)| a * b).sum();
        // the less there is to compare, the less it is worth
        sum / power * (1.0 + lag as f64 / flux.len() as f64).min(1.5)
    });
    let at = |lag: f64| {
        let i = lag as usize;
        if i + 1 >= again.len() { 0.0 } else { again[i] + (again[i + 1] - again[i]) * lag.fract() }
    };
    let near = |lag: f64| (-2..=2).map(|d| at(lag + d as f64 * 0.5)).fold(0.0, f64::max);
    let score = |bpm: f64| {
        let lag = 60.0 / bpm / hop;
        // the beat, the two next ones and the bar; and between two beats there is something too
        let sum = near(lag) + 0.7 * near(2.0 * lag) + 0.35 * near(3.0 * lag) + 0.7 * near(4.0 * lag) + 0.4 * near(lag / 2.0);
        // people count between 70 and 170
        sum * (-0.5 * ((bpm / 118.0).log2() / 0.62).powi(2)).exp()
    };
    let rough = (0..=260).map(|i| 50.0 * 4f64.powf(i as f64 / 200.0)).max_by(|a, b| score(*a).total_cmp(&score(*b)))?;
    // now with all of it at once: the wave of that tempo that fits best
    let wave = |bpm: f64, times: f64| {
        let turn = TAU * bpm / 60.0 * times * hop;
        flux.iter().enumerate().fold((0.0, 0.0), |(c, s), (i, x)| {
            let (a, b) = (turn * i as f64).sin_cos();
            (c + x * b, s + x * a)
        })
    };
    let long = flux.len() as f64 * hop;
    let fine = |bpm: f64| [1.0, 2.0, 4.0].iter().map(|t| { let (c, s) = wave(bpm, *t); c.hypot(s) }).sum::<f64>();
    // a longer sound says it with more precision
    let mut bpm = rough;
    let mut wide = 0.03 * rough;
    while wide > 0.002 {
        let steps = 12;
        let tried = shared(2 * steps + 1, |k| { let b = bpm + (k as f64 / steps as f64 - 1.0) * wide; (b, fine(b)) });
        bpm = tried.into_iter().max_by(|a, b| a.1.total_cmp(&b.1))?.0;
        wide /= 5.0;
    }
    // written tempos are whole: with that it still is less than a hundredth of a beat off
    let whole = bpm.round();
    if (whole - bpm).abs() / 60.0 * long < 0.06 || (whole - bpm).abs() < 0.03 {
        bpm = whole;
    }
    let period = 60.0 / bpm;
    // where the strong ones are
    let strong = |phase: f64| {
        let mut t = phase;
        let mut sum = 0.0;
        while t < long {
            let i = (t / hop).round() as usize;
            sum += (i.saturating_sub(1)..=i + 1).filter_map(|i| flux.get(i)).fold(0.0, |a: f64, b| a.max(*b));
            t += period;
        }
        sum
    };
    let phase = (0..64).map(|k| k as f64 / 64.0 * period).max_by(|a, b| strong(*a).total_cmp(&strong(*b)))?;
    Some((bpm, near(60.0 / bpm / hop).max(near(120.0 / bpm / hop)).clamp(0.0, 1.0), phase))
}

/// Does something for each number, between several threads. If one breaks, so does
/// all of it: half an answer would look like a whole one.
pub(crate) fn shared<T: Send>(count: usize, one: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let part = count.div_ceil(cores).max(1);
    if count < 32 {
        return (0..count).map(one).collect();
    }
    std::thread::scope(|s| {
        let one = &one;
        let parts: Vec<_> = (0..count).step_by(part).map(|from| s.spawn(move || (from..(from + part).min(count)).map(one).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

impl Hearing {
    /// It takes its time: not for the thread of the panel.
    pub fn of<T: Copy + Into<f64>>(left: &[T], right: &[T], sr: f64) -> Hearing {
        let x: Vec<f64> = left.iter().zip(right).map(|(l, r)| ((*l).into() + (*r).into()) * 0.5).collect();
        let long = x.len() as f64 / sr;
        // the same seconds, whatever the rate
        let size = ((SIZE as f64 * sr / 48000.0) as usize).next_power_of_two();
        let count = (long / HOP).ceil() as usize;
        let all: Vec<Vec<(f64, f64)>> = shared(count, |i| {
            let from = ((i as f64 + 0.5) * HOP * sr) as i64 - size as i64 / 2;
            let part: Vec<f64> = (0..size).map(|k| usize::try_from(from + k as i64).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0)).collect();
            peaks(&part, sr)
        });
        // how far from the keys all of them are
        let (s, c) = all.windows(3).flat_map(|w| {
            // what stays where it was some moments later: not the hits, that fall
            w[1].iter().filter(|p| p.0 > 57.0 && [&w[0], &w[2]].iter().all(|o| o.iter().any(|q| (q.0 - p.0).abs() < 0.04)))
        }).fold((0.0, 0.0), |(s, c), (p, l)| (s + (p * TAU).sin() * l, c + (p * TAU).cos() * l));
        let cents = if s.hypot(c) > 0.0 { s.atan2(c) / TAU * 100.0 } else { 0.0 };
        let notes: Vec<Chroma> = all.iter().map(|p| chroma(p, cents, 200.0)).collect();
        let bass: Vec<Chroma> = all.iter().map(|p| chroma(&p.iter().filter(|p| p.0 < 55.0).copied().collect::<Vec<_>>(), cents, 55.0)).collect();
        let mut sum = [0.0; 12];
        for n in &notes {
            let most = n.iter().copied().fold(0.0, f64::max);
            // the loud counts more, but not all
            n.iter().zip(&mut sum).filter(|_| most > 0.0).for_each(|(x, s)| *s += x / most.sqrt());
        }
        let most = sum.iter().copied().fold(1e-12, f64::max);
        let sum = sum.map(|x| x / most);
        let found = pulse(&x, sr);
        let (bpm, steady, beat) = found.map_or((None, 0.0, 0.0), |(b, s, p)| (Some(b as f32), s as f32, p as f32));
        let mut chords = chords(&notes, &bass, long);
        if let Some(bpm) = bpm.filter(|_| steady > 0.25) {
            on_the_beat(&mut chords, 60.0 / bpm, beat, long as f32);
        }
        Hearing { key: key(&sum, &chords), cents: cents as f32, notes: sum, chords, bpm, steady, beat }
    }

    /// Of a part of the song, in steps.
    pub fn of_song(project: &Project, takes: &Takes, from: f32, steps: f32) -> Hearing {
        // four minutes say all that there is to say
        let render = render(project, takes, 48000.0, from, steps.clamp(16.0, 2048.0), 0.0, &[OUT]);
        let [l, r] = &render.tracks[OUT];
        Hearing::of(l, r, 48000.0)
    }

    /// Of the part of a recording that sounds in a clip.
    pub fn of_clip(project: &Project, takes: &Takes, id: &str, clip: u32) -> Result<Hearing, String> {
        let clip = project.module(id).and_then(|m| m.clip(clip)).ok_or(format!("{id} has no clip {clip}"))?;
        let Content::Audio(sound) = &clip.content else { return Err("that clip has notes, not sound".into()) };
        let take = takes.get(&sound.take).ok_or("its sound is not in the song")?;
        let time = project.time();
        let long = time.seconds((clip.start + clip.inside()) as f64) - time.seconds(clip.start as f64);
        let from = ((sound.offset * take.sr) as usize).min(take.left.len());
        let to = (from + (long * take.sr as f64) as usize).min(take.left.len());
        Ok(Hearing::of(&take.left[from..to], &take.right[from..to], take.sr as f64))
    }

    /// A new track with its chords. `start`: the step where the sound starts.
    pub fn ops_to_write(&self, project: &Project, start: f32) -> Vec<Op> {
        let step = |t: f32| project.steps_of(start, t);
        let notes = self.chords.iter().flat_map(|c| {
            let (from, to) = (step(c.from), step(c.to));
            // the root below, and the rest around the middle C
            let low = 36 + c.root;
            let upper = KINDS[c.kind].1.iter().map(|n| 54 + (c.root + n + 6) % 12);
            std::iter::once(low).chain(upper).map(move |pitch| Note { step: from, pitch, len: (to - from).max(0.5), vel: 0.7, word: Default::default(), hand: None }).collect::<Vec<_>>()
        }).collect();
        let part = crate::smf::Part { name: "Chords".into(), channel: 0, notes };
        project.ops_to_import(&crate::smf::Song { tracks: vec![part], tempos: Vec::new(), meters: Vec::new(), markers: Vec::new() }, start)
    }

    /// For those who read: the chords one after another, without those that repeat.
    pub fn said(&self) -> String {
        let key = self.key.map_or("no clear key".into(), |k| k.name());
        let bpm = self.bpm.map_or("no steady tempo".into(), |b| format!("{b:.1} BPM"));
        let chords: Vec<String> = self.chords.iter().map(Chord::name).collect();
        format!("{key}, {bpm}, {:+.0} cents. Chords: {}", self.cents, if chords.is_empty() { "none".into() } else { chords.join(" ") })
    }
}

/// The way through all the chords that costs the least: they do not change for a
/// moment.
fn chords(notes: &[Chroma], bass: &[Chroma], long: f64) -> Vec<Chord> {
    const ALL: usize = 12 * KINDS.len();
    const SWITCH: f64 = 1.1;
    const NONE: f64 = 0.35;
    let loud: Vec<f64> = notes.iter().map(|n| n.iter().sum()).collect();
    let most = loud.iter().copied().fold(0.0, f64::max);
    let mut best = vec![0.0f64; ALL + 1];
    let mut ways: Vec<Vec<u8>> = Vec::with_capacity(notes.len());
    for ((n, b), l) in notes.iter().zip(bass).zip(&loud) {
        let (from, top) = best.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).expect("many");
        let mut way = vec![0; ALL + 1];
        for k in 0..=ALL {
            let stay = best[k] >= top - SWITCH;
            way[k] = if stay { k } else { from } as u8;
            let fit = if k == ALL { NONE } else if *l > most * 0.08 { fits(n, b, k % 12, k / 12) } else { 0.0 };
            best[k] = if stay { best[k] } else { top - SWITCH } + fit;
        }
        ways.push(way);
    }
    let mut at = best.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(ALL, |b| b.0);
    let mut path = vec![ALL; notes.len()];
    for i in (0..notes.len()).rev() {
        path[i] = at;
        at = ways[i][at] as usize;
    }
    let mut all: Vec<Chord> = Vec::new();
    let mut from = 0;
    for i in 1..=path.len() {
        if i == path.len() || path[i] != path[from] {
            if path[from] < ALL {
                all.push(Chord { from: (from as f64 * HOP) as f32, to: (i as f64 * HOP).min(long) as f32, root: (path[from] % 12) as u8, kind: path[from] / 12 });
            }
            from = i;
        }
    }
    all
}

/// Their ends to the beats, and what does not last one goes away.
fn on_the_beat(chords: &mut Vec<Chord>, period: f32, beat: f32, long: f32) {
    let near = |t: f32| if t <= HOP as f32 * 1.5 { 0.0 } else if long - t < HOP as f32 * 1.5 { long } else { (((t - beat) / period).round() * period + beat).clamp(0.0, long) };
    for c in chords.iter_mut() {
        (c.from, c.to) = (near(c.from), near(c.to));
    }
    chords.retain(|c| c.to - c.from > period * 0.5);
    // what was between two that are the same
    let mut joined: Vec<Chord> = Vec::with_capacity(chords.len());
    for c in chords.iter() {
        match joined.last_mut() {
            Some(l) if (l.root, l.kind) == (c.root, c.kind) && c.from - l.to < period * 0.6 => l.to = c.to,
            _ => joined.push(*c),
        }
    }
    *chords = joined;
}

/// Takes to a key all the players that follow one, but those with a scale of
/// their own that has other notes than the usual seven.
pub fn ops_to_key(project: &Project, key: Key) -> Vec<Op> {
    let scale = if key.minor { 1.0 } else { 0.0 };
    project.modules.iter().filter(|m| m.spec().player()).filter_map(|m| {
        let (k, s) = (m.spec().param("key")?, m.spec().param("scale")?);
        (m.get(k) != key.root as f32 || m.get(s) != scale).then(|| [Op::set(&m.id, "key", key.root as f32), Op::set(&m.id, "scale", scale)])
    }).flatten().collect()
}

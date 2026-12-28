//! A voice of the Singer made from sentences that anybody reads. It does what
//! `tools/voices/build.py` does with the ones that come with the program, but
//! without another program that says when each sound happens: it is found with
//! one of those voices, that reads the same sentence, by moving the time of one
//! until it looks like the other. What was never said is taken from that voice
//! too, with the difference that there is between both throats.

use crate::dsp::{Resampler, fft};
use crate::lyrics::{self, Tongue};
use crate::voice::{BANDS, HOP, NONE, POINTS, Unit, Voice, point};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

const SR: f64 = 48000.0;
/// For the pitch, that needs less.
const LOW: f64 = 12000.0;
const LONG: usize = 2048;
/// Numbers that say how a frame sounds, for comparing it.
const LOOKS: usize = 12;

/// How a throat was, every 5 ms.
#[derive(Clone, Default)]
pub struct Seen {
    /// Decibels in the points of a voice.
    pub env: Vec<[f32; POINTS]>,
    /// The part of air in each band, in decibels.
    pub air: Vec<[f32; BANDS]>,
    /// The pitch in hertz, 0 without it.
    pub pitch: Vec<f32>,
    pub loud: Vec<f32>,
}

/// Sounds with the frames where they start and end.
pub type Sounds = Vec<(u8, usize, usize)>;

/// A sentence, when each sound is known.
#[derive(Clone)]
pub struct Said {
    pub seen: Seen,
    pub sounds: Sounds,
}

fn resampled(x: &[f32], from: f64, to: f64) -> Vec<f64> {
    if (from - to).abs() < 0.5 {
        return x.iter().map(|x| *x as f64).collect();
    }
    let mut out = Vec::with_capacity((x.len() as f64 * to / from) as usize + 8);
    let mut resampler = Resampler::whole(from / to);
    let more = resampler.late() as usize + 2;
    for x in x.iter().map(|x| *x as f64).chain(std::iter::repeat_n(0.0, more)) {
        resampler.push([x, x], |[l, _]| out.push(l));
    }
    out.truncate((x.len() as f64 * to / from).ceil() as usize);
    out
}

/// The hertz of each point of an envelope.
fn hertz(k: usize) -> f64 {
    700.0 * ((k as f64 / (POINTS - 1) as f64) * (20000f64 / 700.0).ln_1p()).exp_m1()
}

/// How loud a frame is, without what is too low or too high.
fn loudness(env: impl Iterator<Item = f64>) -> f64 {
    let (mut sum, mut n) = (0.0, 0);
    for (k, e) in env.enumerate() {
        let h = hertz(k);
        if h > 150.0 && h < 6000.0 {
            sum += 10f64.powf(e / 10.0) * h.sqrt();
            n += 1;
        }
    }
    10.0 * (sum / n.max(1) as f64).max(1e-20).log10()
}

/// The pitch of each frame, 0 where there is none, between two limits.
fn pitches(x: &[f64], frames: usize, low: f64, high: f64) -> Vec<f64> {
    const N: usize = 2048;
    const MANY: usize = 6;
    let half = ((1.5 * LOW / low) as usize).min(N / 4);
    let window: Vec<f64> = (0..2 * half).map(|i| 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / (2 * half) as f64).cos()).collect();
    let same = |x: &mut Vec<f64>| {
        let mut im = vec![0.0; N];
        fft(x, &mut im);
        x.iter_mut().zip(&mut im).for_each(|(r, i)| (*r, *i) = (*r * *r + *i * *i, 0.0));
        fft(x, &mut im);
    };
    let mut own = window.clone();
    own.resize(N, 0.0);
    same(&mut own);
    let (short, long) = ((LOW / high) as usize, (LOW / low) as usize);
    // the ones that it can be in each frame, and how much each one looks like it
    let mut found: Vec<Vec<(f64, f64)>> = Vec::with_capacity(frames);
    let loudest = x.iter().fold(0f64, |m, x| m.max(x.abs()));
    for f in 0..frames {
        let mid = (f as f64 * HOP * LOW) as isize;
        let mut y: Vec<f64> = window.iter().enumerate().map(|(i, w)| w * x.get((mid + i as isize - half as isize).max(0) as usize).copied().unwrap_or(0.0)).collect();
        let peak = y.iter().fold(0f64, |m, x| m.max(x.abs()));
        let mean = y.iter().sum::<f64>() / window.iter().sum::<f64>();
        y.iter_mut().zip(&window).for_each(|(y, w)| *y -= mean * w);
        y.resize(N, 0.0);
        same(&mut y);
        let r = |k: usize| y[k] / y[0].max(1e-12) * own[0] / own[k].max(1e-9);
        let mut all = vec![(0.0, 0.0)];
        if peak > loudest * 0.004 {
            for k in short.max(2)..long.min(half) {
                let (a, b, c) = (r(k - 1), r(k), r(k + 1));
                if b > 0.3 && b >= a && b > c {
                    let turn = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-9);
                    all.push((LOW / (k as f64 + turn), b - 0.25 * (a - c) * turn));
                }
            }
            all[1..].sort_by(|a, b| b.1.total_cmp(&a.1));
            all.truncate(MANY);
        }
        found.push(all);
    }
    // the way through them that jumps least
    let cost = |(h, r): (f64, f64)| if h == 0.0 { 0.55 } else { 1.0 - r + 0.012 * (high / h).log2() };
    let jump = |a: f64, b: f64| match (a > 0.0, b > 0.0) {
        (true, true) => ((b / a).log2().abs() * 1.8).min(1.2),
        (false, false) => 0.0,
        _ => 0.14,
    };
    let mut best: Vec<f64> = found.first().map_or(vec![], |f| f.iter().map(|c| cost(*c)).collect());
    let mut back: Vec<Vec<usize>> = vec![vec![0; best.len()]];
    for f in 1..frames {
        let mut now = Vec::new();
        let mut from = Vec::new();
        for c in &found[f] {
            let (k, b) = found[f - 1].iter().zip(&best).map(|(o, b)| b + jump(o.0, c.0)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
            now.push(b + cost(*c));
            from.push(k);
        }
        best = now;
        back.push(from);
    }
    let mut k = best.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |b| b.0);
    let mut out = vec![0.0; frames];
    for f in (0..frames).rev() {
        out[f] = found[f][k].0;
        k = back[f][k];
    }
    out
}

/// The spectrum around a moment, without the marks of the pitch: the window is
/// three turns long, and what is left of them is taken away by the width of one
/// (as in CheapTrick, of M. Morise).
fn envelope(x: &[f64], at: f64, pitch: f64, re: &mut [f64], im: &mut [f64]) -> [f32; POINTS] {
    let pitch = if pitch > 0.0 { pitch.max(3.0 * SR / LONG as f64 + 1.0) } else { 500.0 };
    let half = (1.5 * SR / pitch).round() as isize;
    let mid = (at * SR).round() as isize;
    re.fill(0.0);
    im.fill(0.0);
    let (mut sum, mut square, mut total) = (0.0, 0.0, 0.0);
    let window = |i: isize| 0.5 + 0.5 * (PI * i as f64 / (1.5 * SR) * pitch).cos();
    let get = |i: isize| usize::try_from(mid + i).ok().and_then(|i| x.get(i)).copied().unwrap_or(0.0);
    for i in -half..=half {
        let w = window(i);
        sum += w;
        square += w * w;
        total += get(i) * w;
    }
    for i in -half..=half {
        let w = window(i);
        if let Some(y) = re.get_mut((i + half) as usize) {
            *y = (get(i) * w - w * total / sum) / square.sqrt();
        }
    }
    fft(re, im);
    let bin = SR / LONG as f64;
    let n = LONG / 2;
    let mut power: Vec<f64> = (0..=n).map(|i| re[i] * re[i] + im[i] * im[i]).collect();
    // under the pitch there is nothing: it is what there is over it
    let under = (pitch / bin) as usize;
    let copy: Vec<f64> = (0..=under).map(|i| {
        let y = (pitch / bin - i as f64).max(0.0);
        let j = y as usize;
        power[j] + (power[j + 1] - power[j]) * y.fract()
    }).collect();
    copy.iter().enumerate().for_each(|(i, c)| power[i] += c);
    // the mean of two thirds of the pitch around
    let wide = pitch * 2.0 / 3.0 / bin;
    let edge = wide as usize + 2;
    let at = |i: isize| power[(i.unsigned_abs()).min(2 * n - i.unsigned_abs().min(2 * n))];
    let mut sums = vec![0.0; n + 2 * edge + 2];
    for i in 1..sums.len() {
        sums[i] = sums[i - 1] + at(i as isize - 1 - edge as isize);
    }
    let until = |y: f64| {
        let y = (y + edge as f64 + 0.5).clamp(0.0, (sums.len() - 2) as f64);
        let j = y as usize;
        sums[j] + (sums[j + 1] - sums[j]) * y.fract()
    };
    for i in 0..=n {
        let mean = (until(i as f64 + wide / 2.0) - until(i as f64 - wide / 2.0)) / wide;
        re[i] = mean.max(1e-14).ln();
        im[i] = 0.0;
    }
    for i in 1..n {
        re[LONG - i] = re[i];
        im[LONG - i] = 0.0;
    }
    fft(re, im);
    im.fill(0.0);
    for i in 0..=n {
        let q = i as f64 / SR * pitch;
        let soft = if i == 0 { 1.0 } else { (PI * q).sin() / (PI * q) };
        let k = soft * (1.3 - 0.3 * (TAU * q).cos()) / LONG as f64;
        re[i] *= k;
        if i > 0 && i < n {
            re[LONG - i] = re[i];
        }
    }
    fft(re, im);
    std::array::from_fn(|k| {
        let y = (hertz(k) / bin).min(n as f64 - 0.001);
        let j = y as usize;
        ((re[j] + (re[j + 1] - re[j]) * y.fract()) * 4.342944819) as f32
    })
}

/// How much of each band does not come back in the next turn of the cords.
fn air(x: &[f64], at: f64, pitch: f64, re: &mut [f64], im: &mut [f64]) -> [f32; BANDS] {
    if pitch <= 0.0 {
        return [0.0; BANDS];
    }
    let turn = SR / pitch;
    let half = ((1.5 * turn) as isize).min(LONG as isize / 2 - 1);
    let mid = (at * SR).round() as isize;
    re.fill(0.0);
    im.fill(0.0);
    let window = |i: isize| 0.5 + 0.5 * (PI * i as f64 / half as f64).cos();
    for i in -half..=half {
        re[(i + half) as usize] = usize::try_from(mid + i).ok().and_then(|i| x.get(i)).copied().unwrap_or(0.0) * window(i);
    }
    fft(re, im);
    let same = |lag: isize| (-half..=half - lag).map(|i| window(i) * window(i + lag)).sum::<f64>();
    let (none, back) = (same(0), same(turn.round() as isize).max(1e-9));
    std::array::from_fn(|b| {
        let mid = (b + 1) as f64 * 3000.0;
        let bin = SR / LONG as f64;
        let (from, to) = (((mid - 1500.0) / bin) as usize, ((mid + 1500.0) / bin) as usize);
        let (mut a, mut b, mut whole) = (0.0, 0.0, 0.0);
        let step = TAU * turn / LONG as f64;
        for i in from..to {
            let p = re[i] * re[i] + im[i] * im[i];
            let (sin, cos) = (step * i as f64).sin_cos();
            a += p * cos;
            b += p * sin;
            whole += p;
        }
        // both parts: the pitch is not known so well as to be right up there
        let like = a.hypot(b) / whole.max(1e-20) * none / back;
        // the pitch moves while it is looked at, and that is not air: by so much it
        // agrees with the analysis that the other voices were made with
        (18.0 * (1.0 - like).clamp(1e-3, 1.0).log10()) as f32
    })
}

/// How somebody says something. `usual` is the pitch of who speaks, if it is
/// known from other sentences.
pub fn see(x: &[f32], sr: f64, usual: Option<f64>) -> Seen {
    let (high, low) = (resampled(x, sr, SR), resampled(x, sr, LOW));
    let frames = (high.len() as f64 / SR / HOP) as usize + 1;
    let limits = usual.map_or((60.0, 500.0), |u| ((u * 0.5).max(55.0), (u * 2.3).min(700.0)));
    let pitch = pitches(&low, frames, limits.0, limits.1);
    let (mut re, mut im) = (vec![0.0; LONG], vec![0.0; LONG]);
    let mut seen = Seen::default();
    for (f, pitch) in pitch.iter().enumerate() {
        let at = f as f64 * HOP;
        let env = envelope(&high, at, *pitch, &mut re, &mut im);
        seen.loud.push(loudness(env.iter().map(|e| *e as f64)) as f32);
        seen.env.push(env);
        seen.air.push(air(&high, at, *pitch, &mut re, &mut im));
        seen.pitch.push(*pitch as f32);
    }
    seen
}

fn middle(mut x: Vec<f64>) -> f64 {
    x.sort_by(f64::total_cmp);
    x.get(x.len() / 2).copied().unwrap_or(0.0)
}

fn part_of(mut x: Vec<f64>, part: f64) -> f64 {
    x.sort_by(f64::total_cmp);
    x.get((x.len() as f64 * part) as usize).copied().unwrap_or(0.0)
}

/// The pitch that somebody speaks at.
pub fn usual(seen: &[Seen]) -> Option<f64> {
    let all: Vec<f64> = seen.iter().flat_map(|s| &s.pitch).filter(|p| **p > 0.0).map(|p| *p as f64).collect();
    (all.len() > 50).then(|| middle(all))
}

/// The sounds of a text, and before which ones there can be silence.
fn spell(text: &str, tongue: Tongue) -> (Vec<u8>, Vec<usize>) {
    let mut sounds: Vec<u8> = Vec::new();
    let mut rests = Vec::new();
    let mut words = Vec::new();
    let mut starts = Vec::new();
    for word in text.split_whitespace() {
        starts.push(words.len());
        words.extend(lyrics::syllables(word, tongue).into_iter().map(|w| (w, false)));
    }
    if let Some(w) = words.first_mut() {
        w.1 = true;
    }
    for (i, sung) in lyrics::read(&words).iter().enumerate() {
        let mouth = if tongue == Tongue::English { sung.english } else { sung.spanish };
        if starts.contains(&i) && !sounds.is_empty() {
            rests.push(sounds.len());
        }
        for s in mouth.sounds() {
            // two that are the same are one
            if sounds.last() != Some(s) {
                sounds.push(*s);
            }
        }
    }
    rests.retain(|r| *r < sounds.len());
    rests.dedup();
    (sounds, rests)
}

/// What a frame looks like, in few numbers.
fn look(env: impl Fn(usize) -> f64) -> [f64; LOOKS] {
    const MANY: usize = 24;
    let bands: [f64; MANY] = std::array::from_fn(|b| (0..3).map(|k| env(1 + 3 * b + k)).sum::<f64>() / 3.0);
    std::array::from_fn(|c| bands.iter().enumerate().map(|(b, e)| e * (PI * (c + 1) as f64 * (b as f64 + 0.5) / MANY as f64).cos()).sum::<f64>() / MANY as f64)
}

struct Node {
    look: [f64; LOOKS],
    loud: f64,
    voiced: f64,
    /// Which sound of the sentence, or none.
    sound: Option<usize>,
    before: Vec<usize>,
}

/// When each sound of a text happens, with a voice that knows how to say it, and
/// how far they are from each other: less is better.
pub fn align(seen: &Seen, text: &str, voice: &Voice) -> Option<(Sounds, f64)> {
    let (sounds, rests) = spell(text, voice.tongue);
    if sounds.len() < 2 || seen.env.len() < sounds.len() * 4 {
        return None;
    }
    let level = voice.level;
    let mut nodes: Vec<Node> = vec![];
    let rest = |before: Vec<usize>| Node { look: [0.0; LOOKS], loud: 0.0, voiced: 0.0, sound: None, before };
    nodes.push(rest(vec![]));
    // the frames of a pair, each one of the sound that it is of
    let pair = |nodes: &mut Vec<Node>, a: u8, b: u8, i: Option<usize>, j: Option<usize>, before: &[usize]| {
        let first = nodes.len();
        let unit = voice.unit(a, b);
        let u = unit.map(|u| voice.about(u)).unwrap_or(Unit { at: 0, len: 6, cut: 3 });
        for f in 0..u.len {
            let after = f >= u.cut;
            let sound = if after { j } else { i };
            if sound.is_none() {
                continue;
            }
            let frame = match unit {
                Some(unit) => voice.frame(unit, f as f64),
                None => {
                    let s = if after { b } else { a };
                    voice.unit(s, s).map(|u| voice.frame(u, 0.0)).unwrap_or_default()
                }
            };
            let at = nodes.len();
            let before = if at == first { before.to_vec() } else if at == first + 1 { [&[at - 1], before].concat() } else { vec![at - 1, at - 2] };
            nodes.push(Node { look: look(|k| frame.env[k]), loud: ((loudness(frame.env.iter().copied()) - level + 40.0) / 40.0).clamp(0.0, 1.1), voiced: frame.voiced, sound, before });
        }
    };
    let last = |nodes: &Vec<Node>| vec![nodes.len() - 1, nodes.len().saturating_sub(2)];
    pair(&mut nodes, b'_', sounds[0], None, Some(0), &[0]);
    for i in 1..sounds.len() {
        let (a, b) = (sounds[i - 1], sounds[i]);
        let from = last(&nodes);
        pair(&mut nodes, a, b, Some(i - 1), Some(i), &from);
        if rests.contains(&i) {
            // or it ends, there is silence, and it starts
            let through = last(&nodes);
            pair(&mut nodes, a, b'_', Some(i - 1), None, &from);
            let end = last(&nodes);
            nodes.push(rest(end));
            let silence = nodes.len() - 1;
            pair(&mut nodes, b'_', b, None, Some(i), &[silence]);
            // both ways meet
            let meet = [through, last(&nodes)].concat();
            nodes.push(Node { before: meet, ..copy(nodes.last()) });
        }
    }
    let from = last(&nodes);
    pair(&mut nodes, *sounds.last()?, b'_', Some(sounds.len() - 1), None, &from);
    let end = last(&nodes);
    nodes.push(rest(end));

    // what is usual for each one is taken away
    let n = seen.env.len();
    let louds: Vec<f64> = seen.loud.iter().map(|l| *l as f64).collect();
    let (floor, top) = (part_of(louds.clone(), 0.05), part_of(louds.clone(), 0.85));
    let high = (top - floor).clamp(12.0, 40.0);
    let louds: Vec<f64> = louds.iter().map(|l| ((l - top + high) / high).clamp(0.0, 1.1)).collect();
    let mut looks: Vec<[f64; LOOKS]> = seen.env.iter().map(|e| look(|k| e[k] as f64)).collect();
    let centre = |all: &mut dyn Iterator<Item = [f64; LOOKS]>| {
        let (mut sum, mut many) = ([0.0; LOOKS], 0.0);
        for l in all {
            sum.iter_mut().zip(l).for_each(|(s, l)| *s += l);
            many += 1.0;
        }
        sum.map(|s| s / f64::max(many, 1.0))
    };
    let own = centre(&mut looks.iter().zip(&louds).filter(|(_, l)| **l > 0.5).map(|(l, _)| *l));
    let its = centre(&mut nodes.iter().filter(|x| x.sound.is_some() && x.loud > 0.5).map(|x| x.look));
    looks.iter_mut().for_each(|l| (0..LOOKS).for_each(|k| l[k] -= own[k]));
    nodes.iter_mut().for_each(|x| (0..LOOKS).for_each(|k| x.look[k] -= its[k]));

    let cost = |x: &Node, f: usize| {
        if x.sound.is_none() {
            return 1.6 + 9.0 * louds[f];
        }
        let far = (0..LOOKS).map(|k| (x.look[k] - looks[f][k]).powi(2)).sum::<f64>().sqrt();
        let quiet = x.loud.min(louds[f]) < 0.25;
        let cords = (x.voiced - if seen.pitch[f] > 0.0 { 1.0 } else { 0.0 }).abs();
        // what is under the noise looks like the noise
        far.min(9.0) * if quiet { 0.4 } else { 0.8 } + 6.0 * (x.loud - louds[f]).abs() + 1.0 * cords
    };
    const FAR: f64 = 1e18;
    let many = nodes.len();
    let mut best = vec![FAR; many];
    best[0] = cost(&nodes[0], 0);
    best[1] = cost(&nodes[1], 0);
    let mut back = vec![0u32; many * n];
    for f in 1..n {
        let mut now = vec![FAR; many];
        for (i, x) in nodes.iter().enumerate() {
            // to stay costs a little, but in silence
            let mut b = (best[i] + if x.sound.is_some() { 0.35 } else { 0.0 }, i);
            for (k, j) in x.before.iter().enumerate() {
                let c = best[*j] + if k % 2 == 1 { 0.35 } else { 0.0 };
                if c < b.0 {
                    b = (c, *j);
                }
            }
            if b.0 < FAR {
                now[i] = b.0 + cost(x, f);
                back[f * many + i] = b.1 as u32;
            }
        }
        best = now;
    }
    let mut at = if best[many - 1] <= best[many - 2] { many - 1 } else { many - 2 };
    let total = best[at];
    if total >= FAR {
        return None;
    }
    let mut way = vec![None; n];
    let mut spoken = 0;
    for f in (0..n).rev() {
        way[f] = nodes[at].sound;
        spoken += way[f].is_some() as usize;
        at = back[f * many + at] as usize;
    }
    let mut out: Sounds = Vec::new();
    let mut last = Some(usize::MAX);
    for (f, sound) in way.iter().enumerate() {
        if *sound != last {
            out.push((sound.map_or(b'_', |i| sounds[i]), f, f + 1));
            last = *sound;
        } else if let Some(o) = out.last_mut() {
            o.2 = f + 1;
        }
    }
    let silence = 1.6 * (n - spoken) as f64;
    Some((out, (total - silence) / spoken.max(1) as f64))
}

fn copy(x: Option<&Node>) -> Node {
    x.map_or(Node { look: [0.0; LOOKS], loud: 0.0, voiced: 0.0, sound: None, before: vec![] }, |x| Node { before: vec![], ..*x })
}

const STOPS: &[u8] = b"ptkbdgCJ*";

/// The middle of each point of some envelopes.
fn typical(all: &[[f64; POINTS]]) -> [f64; POINTS] {
    std::array::from_fn(|k| middle(all.iter().map(|e| e[k]).collect()))
}

struct Middle {
    said: usize,
    from: usize,
    to: usize,
    long: f64,
    env: [f64; POINTS],
    voiced: f64,
    loud: f64,
}

/// A voice from what somebody said. What is missing comes from `base`.
pub fn build(said: &[Said], base: &Voice) -> Option<Voice> {
    let sounds = base.sounds().to_vec();
    let stop = |s: u8| STOPS.contains(&s) && !(s == b'J' && base.tongue == Tongue::Spanish);
    let mut middles: HashMap<u8, Vec<Middle>> = HashMap::new();
    for (n, x) in said.iter().enumerate() {
        for &(s, a, b) in &x.sounds {
            if s != b'_' && b - a < 5 {
                continue;
            }
            let long = (b - a) as f64;
            let from = a + (long * 0.3) as usize;
            let to = (a + (long * 0.7) as usize).max(from + 1).min(x.seen.env.len());
            let m = (to - from) as f64;
            let mean = |get: &dyn Fn(usize) -> f64| (from..to).map(get).sum::<f64>() / m;
            middles.entry(s).or_default().push(Middle {
                said: n,
                from,
                to,
                long: long * HOP,
                env: std::array::from_fn(|k| mean(&|f| x.seen.env[f][k] as f64)),
                voiced: mean(&|f| (x.seen.pitch[f] > 0.0) as u8 as f64),
                loud: mean(&|f| x.seen.loud[f] as f64),
            });
        }
    }
    let vowel = |s: u8| base.is_vowel(s);
    let spoken: Vec<f64> = middles.iter().filter(|(s, _)| vowel(**s)).flat_map(|(_, m)| m.iter().map(|m| m.loud)).collect();
    if spoken.len() < 10 {
        return None;
    }
    let loud = middle(spoken);
    // the best example of each one, and how it usually is
    let mut chosen: HashMap<u8, (usize, usize, usize)> = HashMap::new();
    let mut shape: HashMap<u8, [f64; POINTS]> = HashMap::new();
    let mut rest: HashMap<u8, f64> = HashMap::new();
    for (&s, all) in &middles {
        let v = vowel(s);
        let mut good: Vec<&Middle> = all.iter().filter(|m| !v || (m.voiced > 0.99 && m.long >= 0.07)).collect();
        if good.is_empty() {
            good = all.iter().filter(|m| m.voiced > 0.9).collect();
        }
        if good.is_empty() {
            good = all.iter().collect();
        }
        let shapes: Vec<[f64; POINTS]> = good.iter().map(|m| m.env.map(|e| e - m.loud)).collect();
        let mid = typical(&shapes);
        let cost = |i: usize| {
            let far = (shapes[i].iter().zip(&mid).map(|(a, b)| (a - b).powi(2)).sum::<f64>() / POINTS as f64).sqrt();
            let m = good[i];
            let seen = &said[m.said].seen;
            let moves = (0..POINTS).map(|k| ((m.from..m.to).map(|f| (seen.env[f][k] as f64 - m.env[k]).powi(2)).sum::<f64>() / (m.to - m.from) as f64).sqrt()).sum::<f64>() / POINTS as f64;
            far + 0.6 * moves - if v { 30.0 * m.long.min(0.16) } else { 0.0 }
        };
        if let Some(i) = (0..good.len()).min_by(|a, b| cost(*a).total_cmp(&cost(*b))) {
            chosen.insert(s, (good[i].said, good[i].from, good[i].to));
        }
        shape.insert(s, mid);
        let usually = middle(all.iter().map(|m| m.loud).collect());
        rest.insert(s, if v {
            loud + 0.35 * (usually - loud)
        } else {
            // against the vowels at its sides
            let near: Vec<f64> = all.iter().filter_map(|m| {
                let x = &said[m.said];
                let i = x.sounds.iter().position(|p| p.1 <= m.from && m.from < p.2)?;
                let sides: Vec<f64> = [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter_map(|k| x.sounds.get(k)).filter(|p| vowel(p.0)).map(|p| x.seen.loud[(p.1 + p.2) / 2] as f64).collect();
                (!sides.is_empty()).then(|| m.loud - sides.iter().sum::<f64>() / sides.len() as f64)
            }).collect();
            if near.len() > 2 { loud + middle(near) } else { usually }
        });
    }
    let usually: HashMap<u8, f64> = middles.iter().map(|(s, m)| (*s, middle(m.iter().map(|m| m.long).collect()))).collect();

    // how this throat differs from the other in each sound, softly
    let its_loud = base.level;
    let mut differs: HashMap<u8, [f64; POINTS]> = HashMap::new();
    for &s in &sounds {
        let (Some(mine), Some(unit)) = (shape.get(&s), base.unit(s, s)) else { continue };
        let u = base.about(unit);
        let its: Vec<[f64; POINTS]> = (0..u.len).map(|f| base.frame(unit, f as f64).env).collect();
        let its = typical(&its);
        let l = loudness(its.iter().copied());
        let raw: [f64; POINTS] = std::array::from_fn(|k| (mine[k] - (its[k] - l)).clamp(-25.0, 25.0));
        let soft = std::array::from_fn(|k| {
            let (a, b) = (k.saturating_sub(4), (k + 5).min(POINTS));
            raw[a..b].iter().sum::<f64>() / (b - a) as f64 + rest[&s] - loud - (l - its_loud)
        });
        differs.insert(s, soft);
    }
    let mean = |of: &dyn Fn(u8) -> bool| -> [f64; POINTS] {
        let all: Vec<_> = differs.iter().filter(|(s, _)| of(**s)).map(|(_, d)| *d).collect();
        std::array::from_fn(|k| all.iter().map(|d| d[k]).sum::<f64>() / all.len().max(1) as f64)
    };
    let of_vowels = mean(&vowel);
    let of_all = mean(&|_| true);
    let difference = |s: u8| differs.get(&s).copied().unwrap_or(if vowel(s) { of_vowels } else { of_all });

    // from the middle of each sound to the middle of the next one
    type Pair = (f64, usize, usize, usize, usize);
    let mut pairs: HashMap<(u8, u8), Pair> = HashMap::new();
    for (n, x) in said.iter().enumerate() {
        for w in x.sounds.windows(2) {
            let ((a, a0, a1), (b, b0, b1)) = (w[0], w[1]);
            if a == b {
                continue;
            }
            let (long_a, long_b) = ((a1 - a0) as f64, (b1 - b0) as f64);
            let from = if a == b'_' { a0.max(a1.saturating_sub(10)) } else { a0 + (long_a * if stop(a) { 0.35 } else { 0.5 }) as usize };
            let to = if b == b'_' { b1.min(b0 + 10) } else { b0 + (long_b * if stop(b) { 0.35 } else { 0.5 }).round() as usize } + 1;
            if a1 < from + 2 || to < a1 + 2 || to >= x.seen.env.len() {
                continue;
            }
            let mut cost = 0.0;
            for (s, long, at) in [(a, long_a * HOP, from), (b, long_b * HOP, to - 1)] {
                let (Some(shape), Some(usual)) = (shape.get(&s), usually.get(&s)) else { continue };
                if s == b'_' {
                    continue;
                }
                let l = x.seen.loud[at] as f64;
                cost += (0..POINTS).map(|k| (x.seen.env[at][k] as f64 - l - shape[k]).powi(2)).sum::<f64>().sqrt() / (POINTS as f64).sqrt() * if vowel(s) { 1.0 } else { 0.5 };
                cost += if long < usual * 1.1 { 3.0 * (long / usual).ln().abs() } else { 1.2 * (long / usual / 1.1).ln().abs() };
                if vowel(s) && x.seen.pitch[at.saturating_sub(1)..(at + 2).min(x.seen.pitch.len())].iter().any(|p| *p <= 0.0) {
                    cost += 6.0;
                }
                // one that is too short was not found well
                if long < 0.02 {
                    cost += 8.0;
                }
            }
            let new = (cost, n, from, a1, to);
            let old = pairs.entry((a, b)).or_insert(new);
            if cost < old.0 {
                *old = new;
            }
        }
    }

    struct Put {
        env: Vec<[f64; POINTS]>,
        air: Vec<[f64; BANDS]>,
        voiced: Vec<f64>,
        units: Vec<Unit>,
    }
    let mut put = Put { env: vec![], air: vec![], voiced: vec![], units: vec![] };
    let soft = |x: &Seen, a: usize, b: usize| -> Vec<f64> {
        let on = |f: usize| (x.pitch[f.clamp(a, b - 1)] > 0.0) as u8 as f64;
        (a..b).map(|f| 0.25 * on(f.saturating_sub(1)) + 0.5 * on(f) + 0.25 * on(f + 1)).collect()
    };
    let count = sounds.len();
    let mut table = vec![NONE; count * count];
    for (i, &a) in sounds.iter().enumerate() {
        for (j, &b) in sounds.iter().enumerate() {
            let at = put.env.len();
            let mine = if a == b { chosen.get(&a).filter(|_| a != b'_').map(|c| (c.0, c.1, c.1, c.2)) } else { pairs.get(&(a, b)).map(|p| (p.1, p.2, p.3, p.4)) };
            let cut;
            if let Some((n, from, mid, to)) = mine {
                let x = &said[n].seen;
                let l = |f: usize| x.loud[f] as f64;
                if a == b {
                    for f in from..to {
                        let up = rest[&a] - l(f) - loud;
                        put.env.push(x.env[f].map(|e| e as f64 + up));
                    }
                    if vowel(a) { put.voiced.extend((from..to).map(|_| 1.0)) } else { put.voiced.extend(soft(x, from, to)) }
                } else {
                    // both ends as loud as their sound usually is
                    let off = |s: u8, f: usize| (s != b'_').then(|| (rest.get(&s).copied().unwrap_or(l(f)) - l(f)).clamp(-14.0, 14.0));
                    let (mut x0, mut x1) = (off(a, from), off(b, to - 1));
                    if stop(a) && x1.is_some() {
                        x0 = x1;
                    }
                    if stop(b) && x0.is_some() {
                        x1 = x0;
                    }
                    let (x0, x1) = (x0.or(x1).unwrap_or(0.0), x1.or(x0).unwrap_or(0.0));
                    let long = to - from;
                    for f in from..to {
                        let t = (f - from) as f64 / (long - 1).max(1) as f64;
                        let mut up = x0 + (x1 - x0) * t - loud;
                        if a == b'_' && f < mid {
                            up -= 40.0 * (1.0 - (f - from) as f64 / (mid - from) as f64);
                        }
                        if b == b'_' && f >= mid {
                            up -= 40.0 * (f - mid) as f64 / (to - mid) as f64;
                        }
                        put.env.push(x.env[f].map(|e| e as f64 + up));
                    }
                    put.voiced.extend(soft(x, from, to));
                }
                put.air.extend((from..to).map(|f| x.air[f].map(|a| a as f64)));
                cut = mid - from;
            } else if let Some(unit) = base.unit(a, b) {
                let u = base.about(unit);
                let (da, db) = (if a == b'_' { difference(b) } else { difference(a) }, if b == b'_' { difference(a) } else { difference(b) });
                for f in 0..u.len {
                    let frame = base.frame(unit, f as f64);
                    let t = f as f64 / (u.len - 1).max(1) as f64;
                    put.env.push(std::array::from_fn(|k| frame.env[k] - its_loud + da[k] + (db[k] - da[k]) * t));
                    put.air.push(frame.air);
                    put.voiced.push(frame.voiced);
                }
                cut = u.cut;
            } else {
                continue;
            }
            table[i * count + j] = put.units.len() as u16;
            put.units.push(Unit { at, len: put.env.len() - at, cut });
        }
    }
    let top = put.env.iter().flatten().fold(f64::MIN, |m, e| m.max(*e));
    let byte = |x: f64| x.round().clamp(0.0, 255.0) as u8;
    Voice::of(
        base,
        -top,
        table,
        put.units,
        put.env.iter().flatten().map(|e| byte((top - e) * 2.0)).collect(),
        put.air.iter().flatten().map(|a| byte(-a * 4.0)).collect(),
        put.voiced.iter().map(|v| byte(v * 255.0)).collect(),
    )
}

/// The pairs of sounds that some sentences have, for knowing what is missing.
pub fn pairs(text: &str, tongue: Tongue) -> Vec<(u8, u8)> {
    let (sounds, _) = spell(text, tongue);
    let all: Vec<u8> = std::iter::once(b'_').chain(sounds).chain([b'_']).collect();
    all.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Where a point is, for the tests.
pub fn place(hertz: f64) -> usize {
    point(hertz) as usize
}

/// The whole of it: sentences, with what they say, to a voice. `done` hears how
/// much is made. Those that do not say what they should are left out.
pub fn make(read: &[(String, Vec<f32>, f64)], bases: &[&Voice], done: &(dyn Fn(f64) + Sync)) -> Result<(Voice, Vec<f64>), String> {
    let many = std::thread::available_parallelism().map_or(4, |n| n.get()).div_ceil(2);
    let all = |f: &(dyn Fn(usize) -> Seen + Sync), from: f64, to: f64| -> Vec<Seen> { each(read.len(), many, f, &|x| done(from + (to - from) * x)) };
    let first = all(&|i| see(&read[i].1, read[i].2, None), 0.0, 0.4);
    let pitch = usual(&first).ok_or("There is no voice in what was recorded")?;
    // again, now that it is known how high it speaks
    let seen = all(&|i| see(&read[i].1, read[i].2, Some(pitch)), 0.4, 0.8);
    // the one that looks more like it
    let base = bases.iter().map(|b| {
        let far = each(read.len().min(8), many, &|i| align(&seen[i], &read[i].0, b).map_or(99.0, |a| a.1), &|_| ());
        (middle(far), *b)
    }).min_by(|a, b| a.0.total_cmp(&b.0)).ok_or("There is no voice to start from")?.1;
    let mut guide: Option<Voice> = None;
    let mut fits = Vec::new();
    for round in 0..3 {
        let with = guide.as_ref().unwrap_or(base);
        let found = each(read.len(), many, &|i| align(&seen[i], &read[i].0, with), &|_| ());
        fits = found.iter().map(|f| f.as_ref().map_or(99.0, |f| f.1)).collect();
        let usual = middle(fits.clone());
        let said: Vec<Said> = found.into_iter().zip(&seen).filter_map(|(f, seen)| f.filter(|f| f.1 < usual * 1.5).map(|f| Said { seen: seen.clone(), sounds: f.0 })).collect();
        guide = Some(build(&said, base).ok_or("Too little was understood: read some more sentences, near the microphone")?);
        done(0.8 + 0.066 * (round + 1) as f64);
    }
    guide.map(|g| (g, fits)).ok_or_else(|| "There is nothing to make it from".into())
}

/// Some things at once, in order.
fn each<T: Send>(count: usize, threads: usize, f: &(dyn Fn(usize) -> T + Sync), done: &(dyn Fn(f64) + Sync)) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<T>>> = (0..count).map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..threads.min(count) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(slot) = out.get(i) else { break };
                    let made = f(i);
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(made);
                    done((i + 1) as f64 / count as f64);
                }
            });
        }
    });
    out.into_iter().filter_map(|x| x.into_inner().unwrap_or_else(|e| e.into_inner())).collect()
}

/// What is read aloud, the ones that have more in them first.
pub fn lines(tongue: Tongue) -> Vec<&'static str> {
    if tongue == Tongue::English { include_str!("lines/en.txt") } else { include_str!("lines/es.txt") }.lines().collect()
}

/// With this many of the first ones there is a voice, and with this many it has
/// nearly all of the usual sounds.
pub const FEW: usize = 12;
pub const ENOUGH: usize = 30;

/// If one of the lines was read well, and if not, what to do.
pub fn check(x: &[f32], sr: f64, line: usize, tongue: Tongue) -> Result<(), &'static str> {
    let peak = x.iter().fold(0f32, |m, x| m.max(x.abs()));
    if x.iter().any(|x| !x.is_finite()) || peak < 0.01 {
        return Err("Almost nothing was heard: is it the right input?");
    }
    if x.iter().filter(|x| x.abs() > 0.995).count() > 3 {
        return Err("Too loud: it breaks. Turn down the input or go a little away");
    }
    if (x.len() as f64) < 0.8 * sr {
        return Err("Too short: press it again only when the sentence is over");
    }
    let seen = see(x, sr, None);
    let louds: Vec<f64> = seen.loud.iter().map(|l| *l as f64).collect();
    if part_of(louds.clone(), 0.9) - part_of(louds, 0.03) < 18.0 {
        return Err("Too much noise around: go nearer to the microphone");
    }
    // if it looks clearly more like some other line, it is not this one. There is
    // room for doubt in English, that is said in more ways: to refuse one that
    // was read well is worse
    let lines = lines(tongue);
    let bases: Vec<&Voice> = (0..crate::voice::FILES.len()).map(|v| v as f64).filter(|v| crate::voice::tongue(*v) == tongue).filter_map(crate::voice::voice).collect();
    let others: Vec<usize> = std::iter::once(line).chain((1..=8).map(|k| (line + k * 4 + 1) % lines.len()).filter(|k| *k != line)).collect();
    let doubt = if tongue == Tongue::English { 1.06 } else { 1.0 };
    let far = each(others.len(), 4, &|i| bases.iter().filter_map(|b| align(&seen, lines[others[i]], b)).map(|a| a.1).fold(99.0, f64::min), &|_| ());
    if bases.is_empty() || far[1..].iter().all(|f| far[0] < *f * doubt) { Ok(()) } else { Err("It does not sound like that sentence: read it as it is written") }
}

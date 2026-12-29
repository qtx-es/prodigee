//! The notes of a sound where several go at once: which ones there are, and each
//! of them taken out of the rest, so that one can move while the others stay.

use crate::dsp::fft;
use crate::hearing::shared;
use crate::melody::{Heard, Piece, SHORTEST, Shape};
use crate::take::Take;
use std::f64::consts::TAU;

/// Seconds between one look and the next.
const LOOK: f64 = 0.02;
/// The keys that are looked for.
const LOW: usize = 28;
const HIGH: usize = 96;

fn hertz(key: f64) -> f64 {
    440.0 * ((key - 69.0) / 12.0).exp2()
}

/// Samples of a sound that are seen together: 0.17 seconds.
fn size(sr: f64) -> usize {
    ((sr * 0.17) as usize).next_power_of_two()
}

/// How much of a wave there is `off` bins away from its place, with the window
/// that is used here.
fn lobe(off: f64) -> f64 {
    if off.abs() >= 2.0 { 0.0 } else { (0.5 + 0.5 * (std::f64::consts::PI * off / 2.0).cos()).powf(1.3) }
}

/// The places of one harmonic: bins, and how much of it is in each.
type Places = Vec<(usize, f32)>;

/// What is learned of a recording: how its timbre is, and how strong each key is
/// at each moment.
struct Learned {
    /// Of each key, how strong each harmonic is. All together are 1.
    timbre: Vec<Vec<f32>>,
    /// Of each moment, the strength of each key.
    keys: Vec<Vec<f32>>,
}

/// Shares what is seen between the keys that could give it, while it learns how
/// the harmonics of that instrument are: with the timbre known, a harmonic is no
/// longer taken for another note.
fn learn(seen: &[Vec<f32>], bin: f64, cents: f64) -> Learned {
    let many = HIGH - LOW + 1;
    let top = seen.first().map_or(0, Vec::len);
    let places: Vec<Vec<Places>> = (0..many).map(|k| {
        let f = hertz((LOW + k) as f64 + cents / 100.0);
        (1..=24).map(|h| f * h as f64 / bin).take_while(|at| *at < top as f64 - 3.0).map(|at| {
            // the higher ones are never exact
            let wide = 1.0 + at * 0.0025;
            let all: Places = ((at - 2.0 * wide).ceil().max(1.0) as usize..=(at + 2.0 * wide) as usize).filter(|b| *b < top).map(|b| (b, lobe((b as f64 - at) / wide) as f32)).collect();
            let sum: f32 = all.iter().map(|p| p.1).sum();
            all.into_iter().map(|(b, w)| (b, w / sum.max(1e-6))).collect()
        }).collect()
    }).collect();
    let whole = |mut e: Vec<f32>| { let sum = e.iter().sum::<f32>().max(1e-9); e.iter_mut().for_each(|x| *x /= sum); e };
    let mut timbre: Vec<Vec<f32>> = places.iter().map(|p| whole((1..=p.len()).map(|h| 1.0 / h as f32).collect())).collect();
    // noises, hammers and air: wide pieces of the spectrum that are nobody's
    const WIDE: usize = 10;
    let wide: Vec<(usize, usize)> = (0..WIDE).map(|i| {
        let at = |i: usize| (3.0 * (top as f64 / 3.0).powf(i as f64 / WIDE as f64)) as usize;
        (at(i), at(i + 1).max(at(i) + 1).min(top))
    }).collect();
    let mut keys: Vec<Vec<f32>> = seen.iter().map(|s| vec![s.iter().sum::<f32>() / many as f32; many]).collect();
    let mut air: Vec<[f32; WIDE]> = seen.iter().map(|s| wide.iter().map(|(a, b)| s[*a..*b].iter().sum::<f32>() * 0.2).collect::<Vec<_>>().try_into().expect("as many")).collect();
    const TURNS: usize = 14;
    for turn in 0..TURNS {
        let times = if turn + 1 == TURNS { 8 } else { 3 };
        let done = shared(seen.len(), |t| {
            let v = &seen[t];
            let (mut a, mut n) = (keys[t].clone(), air[t]);
            if v.iter().all(|x| *x <= 0.0) {
                return (vec![0.0; many], [0.0; WIDE], Vec::new());
            }
            let ratio = |a: &[f32], n: &[f32; WIDE]| {
                let mut sum = vec![1e-7f32; top];
                for (k, a) in a.iter().enumerate().filter(|a| *a.1 > 1e-7) {
                    for (e, places) in timbre[k].iter().zip(&places[k]) {
                        places.iter().for_each(|(b, w)| sum[*b] += a * e * w);
                    }
                }
                for ((x, y), n) in wide.iter().zip(n) {
                    sum[*x..*y].iter_mut().for_each(|s| *s += n / (y - x) as f32);
                }
                sum.iter_mut().zip(v).for_each(|(s, v)| *s = v / *s);
                sum
            };
            for _ in 0..times {
                let r = ratio(&a, &n);
                for (k, a) in a.iter_mut().enumerate().filter(|a| *a.1 > 1e-7) {
                    let gain: f32 = timbre[k].iter().zip(&places[k]).map(|(e, places)| e * places.iter().map(|(b, w)| w * r[*b]).sum::<f32>()).sum();
                    // few keys explain it better than many
                    *a *= gain / 1.04;
                }
                for ((x, y), n) in wide.iter().zip(&mut n) {
                    *n *= r[*x..*y].iter().sum::<f32>() / (y - x) as f32 / 1.02;
                }
            }
            let r = ratio(&a, &n);
            // what each harmonic should be, for all the moments together
            let says: Vec<f32> = (0..many).flat_map(|k| {
                let a = a[k];
                places[k].iter().map(move |p| (a, p)).collect::<Vec<_>>()
            }).map(|(a, places)| if a > 1e-7 { a * places.iter().map(|(b, w)| w * r[*b]).sum::<f32>() } else { 0.0 }).collect();
            (a, n, says)
        });
        let mut sums = vec![0f32; places.iter().map(Vec::len).sum()];
        for (t, (a, n, says)) in done.into_iter().enumerate() {
            says.iter().zip(&mut sums).for_each(|(x, s)| *s += x);
            (keys[t], air[t]) = (a, n);
        }
        if turn + 1 == TURNS {
            break;
        }
        // each key learns from itself and from those near it
        let mut at = 0;
        let own: Vec<Vec<f32>> = timbre.iter().map(|e| {
            let new = e.iter().zip(&sums[at..]).map(|(e, s)| e * s).collect();
            at += e.len();
            new
        }).collect();
        timbre = (0..many).map(|k| {
            let mut all = vec![1e-6f32; timbre[k].len()];
            for (j, other) in own.iter().enumerate() {
                let far = (j as f32 - k as f32) / 7.0;
                // the lows first: up there almost all are harmonics of others
                let much = (-far * far).exp() * if j > k { 0.6 } else { 1.0 } * if j == k { 2.0 } else { 1.0 };
                all.iter_mut().zip(other).for_each(|(a, x)| *a += much * x);
            }
            let mut all = whole(all);
            // no harmonic is much more than those before it
            for h in 1..all.len() {
                let before = all[h.saturating_sub(3)..h].iter().copied().fold(0.0, f32::max);
                all[h] = all[h].min(before * 1.6);
            }
            whole(all)
        }).collect();
    }
    Learned { timbre, keys }
}

/// The notes of a sound, although several go at once.
pub(crate) fn notes(take: &Take) -> Vec<Heard> {
    let sr = take.sr as f64;
    let x: Vec<f64> = take.left.iter().zip(&take.right).map(|(l, r)| (*l as f64 + *r as f64) * 0.5).collect();
    let n = size(sr);
    let bin = sr / n as f64;
    let count = (x.len() as f64 / sr / LOOK).ceil() as usize;
    let loud: Vec<f64> = (0..count).map(|i| {
        let from = ((i as f64 * LOOK * sr) as usize).min(x.len());
        let part = &x[from..(from + (LOOK * sr) as usize).min(x.len())];
        (part.iter().map(|x| x * x).sum::<f64>() / part.len().max(1) as f64).sqrt()
    }).collect();
    let most = loud.iter().copied().fold(0.0, f64::max);
    if most < 1e-4 {
        return Vec::new();
    }
    let window: Vec<f64> = (0..n).map(|i| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()).collect();
    let top = ((5500.0 / bin) as usize).min(n / 2);
    let mut seen: Vec<Vec<f32>> = shared(count, |i| {
        if loud[i.saturating_sub(2)..(i + 3).min(count)].iter().all(|l| *l < most * 0.01) {
            return vec![0.0; top];
        }
        let from = ((i as f64 + 0.5) * LOOK * sr) as i64 - n as i64 / 2;
        let mut re: Vec<f64> = (0..n).map(|k| usize::try_from(from + k as i64).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0) * window[k]).collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        (0..top).map(|k| if (k as f64) * bin < 45.0 { 0.0 } else { (re[k].hypot(im[k]) * 4.0 / n as f64) as f32 }).collect()
    });
    // how far from the keys it was tuned
    let (mut s, mut c) = (0.0, 0.0);
    for v in seen.iter().step_by(3) {
        let high = v.iter().copied().fold(0.0, f32::max);
        for k in (200.0 / bin) as usize..(2000.0 / bin) as usize {
            let (a, b, d) = (v[k - 1], v[k], v[k + 1]);
            if b > high * 0.05 && b > a && b >= d {
                let [a, b, d] = [a, b, d].map(|x| (x.max(1e-9) as f64).ln());
                let at = k as f64 + 0.5 * (a - d) / (a - 2.0 * b + d).min(-1e-9);
                let turn = TAU * 12.0 * (at * bin / 440.0).log2();
                (s, c) = (s + turn.sin(), c + turn.cos());
            }
        }
    }
    let cents = s.atan2(c) / TAU * 100.0;
    // the ear hears the soft more than the numbers say
    seen.iter_mut().flatten().for_each(|x| *x = x.powf(0.8));
    let learned = learn(&seen, bin, cents);
    let strongest = {
        let mut all: Vec<f32> = learned.keys.iter().map(|k| k.iter().copied().fold(0.0, f32::max)).filter(|x| *x > 0.0).collect();
        all.sort_by(f32::total_cmp);
        all.get(all.len() * 9 / 10).copied().unwrap_or(0.0)
    };
    let onsets: Vec<f32> = take.onsets_in(0.6, crate::melody::PIECES).iter().map(|x| x * take.seconds()).collect();
    let snap = |t: f32| onsets.iter().copied().filter(|o| (o - t).abs() < 0.09).min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())).unwrap_or(t);
    let high: Vec<f32> = learned.keys.iter().map(|k| k.iter().copied().fold(0.0, f32::max)).collect();
    // each one with how strong it is
    let mut all: Vec<(Heard, f32)> = Vec::new();
    for key in 0..=HIGH - LOW {
        let row: Vec<f32> = learned.keys.iter().map(|k| k[key]).collect();
        let starts = |i: usize| row[i] > strongest * 0.12 && row[i] > high[i] * 0.14;
        let goes_on = |i: usize| row[i] > strongest * 0.045 && row[i] > high[i] * 0.05;
        let mut i = 0;
        while i < count {
            if !starts(i) {
                i += 1;
                continue;
            }
            let (from, mut end, mut gone) = (i, i + 1, 0);
            while end + gone < count && gone < 3 {
                if goes_on(end + gone) {
                    (end, gone) = (end + gone + 1, 0);
                } else {
                    gone += 1;
                }
            }
            i = end + gone;
            // the same key again: it was falling and jumps up
            let mut cuts = vec![from];
            for k in from + 6..end.saturating_sub(4) {
                let before = row[k - 4..k].iter().copied().fold(f32::INFINITY, f32::min);
                let after = row[k..k + 4].iter().copied().fold(0.0, f32::max);
                let hit = onsets.iter().any(|o| (*o as f64 / LOOK - k as f64).abs() < 2.0);
                let last = cuts[cuts.len() - 1];
                if hit && after > before * 1.8 && k - last >= 6 {
                    cuts.push(k);
                }
            }
            cuts.push(end);
            for w in cuts.windows(2) {
                let strong = row[w[0]..w[1]].iter().copied().fold(0.0, f32::max);
                let pitch = (LOW + key) as f64 + cents / 100.0;
                let heard = Heard {
                    from: snap((w[0] as f64 * LOOK) as f32),
                    to: (w[1] as f64 * LOOK) as f32,
                    pitch: Some(exact(&seen[w[0]..w[1]], bin, pitch, &learned.timbre[key]) as f32),
                    loud: loud[w[0]..w[1]].iter().copied().fold(0.0, f64::max) as f32,
                };
                all.push((heard, strong));
            }
        }
    }
    let long = take.seconds();
    all.iter_mut().for_each(|(h, _)| h.to = h.to.min(long));
    all.retain(|(h, _)| h.to - h.from >= 0.09);
    // what starts with a lower one, is at one of its harmonics and is much weaker
    // is only its timbre
    // one that fades away and is heard again without a hit is still the same
    all.sort_by(|a, b| a.0.from.total_cmp(&b.0.from));
    let mut whole: Vec<(Heard, f32)> = Vec::with_capacity(all.len());
    for (h, strong) in all {
        let same = |l: &&mut (Heard, f32)| l.0.pitch.zip(h.pitch).is_some_and(|(a, b)| (a - b).abs() < 0.5) && h.from - l.0.to < 0.35 && strong < l.1 * 1.1;
        let hit = onsets.iter().any(|o| (o - h.from).abs() < 0.03);
        match whole.iter_mut().rev().find(same).filter(|_| !hit) {
            Some(l) => l.0.to = l.0.to.max(h.to),
            None => whole.push((h, strong)),
        }
    }
    // what is at a harmonic of a lower one and weaker than it could be is only its
    // timbre; and so is what is out of tune with it, as in bells
    let ghost = |(h, strong): &(Heard, f32)| whole.iter().any(|(o, other)| {
        let up = (h.pitch.unwrap_or(0.0) - o.pitch.unwrap_or(0.0)) as f64;
        if up == 0.0 || h.from < o.from - 0.06 || h.from > o.to - 0.02 {
            return false;
        }
        let together = (h.from - o.from).abs() < 0.06;
        if *strong < other * 0.2 || up.abs() < 2.2 && *strong < other * 0.33 {
            return true;
        }
        if up < 11.0 {
            return false;
        }
        let times = (up / 12.0).exp2();
        let off = 12.0 * (times / times.round()).log2();
        let own = h.pitch.unwrap_or(0.0) as f64 - cents / 100.0;
        let part = match times.round() as usize { 2 => 0.66, 3 => 0.72, 4 | 5 => 0.6, _ => 0.5 };
        off.abs() < 0.3 && *strong < other * part || together && times > 4.5 && (own - own.round()).abs() > 0.15 && *strong < other * 1.3
    });
    let mut kept: Vec<Heard> = whole.iter().filter(|h| !ghost(h)).map(|h| h.0).collect();
    kept.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.pitch.unwrap_or(0.0).total_cmp(&b.pitch.unwrap_or(0.0))));
    kept.truncate(crate::melody::PIECES);
    kept
}

/// The pitch of a note around a key, by its clearest harmonics.
fn exact(seen: &[Vec<f32>], bin: f64, key: f64, timbre: &[f32]) -> f64 {
    let f = hertz(key);
    let (mut sum, mut all) = (0.0, 0.0);
    for v in seen.iter().skip(2).take(40) {
        for (h, e) in timbre.iter().enumerate().take(6) {
            let at = f * (h + 1) as f64 / bin;
            let i = at.round() as usize;
            if i < 3 || i + 2 >= v.len() || at * 0.03 < 0.8 {
                continue;
            }
            let k = (i - 1..=i + 1).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap_or(i);
            let [a, b, d] = [v[k - 1], v[k], v[k + 1]].map(|x| (x.max(1e-9) as f64).ln());
            if b <= a || b < d {
                continue;
            }
            let is = k as f64 + 0.5 * (a - d) / (a - 2.0 * b + d).min(-1e-9);
            let off = 12.0 * (is / at).log2();
            if off.abs() < 0.45 {
                let w = v[k] as f64 * *e as f64;
                (sum, all) = (sum + off * w, all + w);
            }
        }
    }
    key + if all > 0.0 { sum / all } else { 0.0 }
}

/// How strong each note is at a moment, at each of its harmonics: `at` is the
/// place of each one, and what others have there is not counted.
fn timbre(level: &[f64], bin: f64, f: f64, others: &[f64]) -> Vec<(f64, f64)> {
    let count = ((0.45 * bin * level.len() as f64 * 2.0 / f) as usize).clamp(1, 48);
    let mut all: Vec<(f64, f64, bool)> = (1..=count).map(|h| {
        // the harmonics of a string are a bit higher than they should
        let at = f * h as f64 / bin;
        let wide = (at * 0.006).max(1.0);
        let (a, b) = ((at - wide).max(1.0) as usize, ((at + wide).ceil() as usize).min(level.len() - 1));
        let top = (a..=b).max_by(|a, b| level[*a].total_cmp(&level[*b])).unwrap_or(a);
        let taken = others.iter().any(|o| {
            let k = (at * bin / o).round().max(1.0);
            (k * o / bin - at).abs() < 2.2
        });
        let place = if taken { at } else { top as f64 };
        (place, level[(place.round() as usize).min(level.len() - 1)], taken)
    }).collect();
    // where another one is too, as those at both sides
    for h in 0..all.len() {
        if all[h].2 {
            let before = (0..h).rev().find(|k| !all[*k].2).map(|k| all[k].1);
            let after = (h + 1..all.len()).find(|k| !all[*k].2).map(|k| all[k].1);
            let guess = match (before, after) {
                (Some(a), Some(b)) => (a * b).sqrt(),
                (Some(a), None) => a * 0.7,
                (None, Some(b)) => b * 1.2,
                (None, None) => all[h].1 * 0.5,
            };
            all[h].1 = all[h].1.min(guess);
        }
    }
    all.into_iter().map(|a| (a.0, a.1)).collect()
}

/// Takes these pieces out of a sound: what is left, and each one apart, with the
/// sample where it starts.
#[allow(clippy::type_complexity)]
fn apart(take: &Take, all: &[Piece], which: &[usize]) -> Vec<(usize, [Vec<f32>; 2])> {
    let sr = take.sr as f64;
    let n = size(sr);
    let bin = sr / n as f64;
    let hop = n / 8;
    let window: Vec<f64> = (0..n).map(|i| (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()).sqrt()).collect();
    let tail = 0.12;
    shared(which.len(), |w| {
        let p = &all[which[w]];
        // it still sounds a little after its end
        let next = all.iter().filter(|q| q.from >= p.to - 0.01 && (q.key - p.key).abs() < 0.6).map(|q| q.from).fold(f32::INFINITY, f32::min);
        let end = (p.to + tail).min(next).min(take.seconds());
        let first = (p.from as f64 * sr) as usize;
        let long = ((end as f64 * sr) as usize).saturating_sub(first).max(1);
        let mut out = [vec![0.0f64; long + 2 * n], vec![0.0f64; long + 2 * n]];
        let mut weight = vec![0.0f64; long + 2 * n];
        let f = hertz(p.key as f64);
        for k in 0..=(long + n) / hop {
            let at = first as i64 + (k * hop) as i64 - n as i64;
            let get = |x: &[f32], i: usize| usize::try_from(at + i as i64).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0) as f64;
            // both sides in one transform
            let mut re: Vec<f64> = (0..n).map(|i| get(&take.left, i) * window[i]).collect();
            let mut im: Vec<f64> = (0..n).map(|i| get(&take.right, i) * window[i]).collect();
            fft(&mut re, &mut im);
            let level: Vec<f64> = (0..n / 2).map(|k| {
                let m = (n - k) % n;
                (0.5 * (re[k].powi(2) + im[k].powi(2) + re[m].powi(2) + im[m].powi(2))).sqrt()
            }).collect();
            let mid = ((at + n as i64 / 2) as f64 / sr) as f32;
            let others: Vec<f64> = all.iter().enumerate().filter(|(i, q)| *i != which[w] && q.from - 0.05 < mid && q.to + tail > mid).map(|(_, q)| hertz(q.key as f64)).collect();
            let model = |f: f64, others: &[f64]| {
                let mut m = vec![0.0f64; n / 2];
                for (place, strong) in timbre(&level, bin, f, others) {
                    let (a, b) = ((place - 3.0).max(0.0) as usize, ((place + 3.0) as usize).min(n / 2 - 1));
                    // a bit wider than the window: they move
                    (a..=b).for_each(|k| m[k] = m[k].max(strong * lobe((k as f64 - place) / 1.5)));
                }
                m
            };
            let own = model(f, &others);
            let mut sum: Vec<f64> = own.iter().map(|x| x * x).collect();
            for (i, o) in others.iter().enumerate() {
                let rest: Vec<f64> = others.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, x)| *x).chain([f]).collect();
                model(*o, &rest).iter().zip(&mut sum).for_each(|(x, s)| *s += x * x);
            }
            for k in 0..n / 2 {
                let share = if sum[k] > 0.0 { own[k] * own[k] / sum[k].max(level[k] * level[k] * 0.25) } else { 0.0 }.min(1.0);
                re[k] *= share;
                im[k] *= share;
                let m = (n - k) % n;
                if m != k {
                    re[m] *= share;
                    im[m] *= share;
                }
            }
            (re[n / 2], im[n / 2]) = (0.0, 0.0);
            // back: the conjugate goes forward
            im.iter_mut().for_each(|x| *x = -*x);
            fft(&mut re, &mut im);
            for i in 0..n {
                let j = k * hop + i;
                if j < weight.len() {
                    let w = window[i] / n as f64;
                    out[0][j] += re[i] * w;
                    out[1][j] -= im[i] * w;
                    weight[j] += window[i] * window[i];
                }
            }
        }
        let (rise, fall) = ((0.004 * sr).min(long as f64 / 2.0).max(1.0), ((end - p.to) as f64 * sr).max(0.01 * sr).min(long as f64 / 2.0).max(1.0));
        let sides = out.map(|x| (0..long).map(|i| {
            let edge = (i as f64 / rise).min((long - i) as f64 / fall).min(1.0);
            (x[i + n] / weight[i + n].max(0.1) * edge) as f32
        }).collect::<Vec<f32>>());
        (first, sides)
    })
}

/// The sound with some of its notes in other places. What does not belong to them
/// stays as it was, sample by sample.
pub(crate) fn shaped(take: &Take, shape: &Shape) -> Take {
    let which: Vec<usize> = (0..shape.pieces.len()).filter(|i| shape.pieces[*i].changed() && shape.pieces[*i].key > 0.0).collect();
    let mut out = [take.left.to_vec(), take.right.to_vec()];
    let parts = apart(take, &shape.pieces, &which);
    for (first, sides) in &parts {
        for (out, side) in out.iter_mut().zip(sides) {
            side.iter().enumerate().for_each(|(i, x)| if let Some(o) = out.get_mut(first + i) { *o -= x });
        }
    }
    let moved = shared(which.len(), |w| {
        let p = &shape.pieces[which[w]];
        if p.gain <= -60.0 {
            return None;
        }
        let [l, r] = parts[w].1.clone();
        let part = Take::new(take.sr, l, r);
        let times = ((p.end - p.start).max(SHORTEST) / (p.to - p.from).max(SHORTEST)) as f64;
        let new = if (times - 1.0).abs() < 1e-3 && p.pitch == 0.0 { part } else { part.stretched(times, p.pitch as f64) };
        Some(((p.start as f64 * take.sr as f64).round() as usize, new))
    });
    for (w, new) in moved.into_iter().enumerate() {
        let Some((at, new)) = new else { continue };
        let k = 10f32.powf(shape.pieces[which[w]].gain / 20.0);
        for (out, x) in out.iter_mut().zip([&new.left, &new.right]) {
            x.iter().enumerate().for_each(|(i, x)| if let Some(o) = out.get_mut(at + i) { *o += x * k });
        }
    }
    let [l, r] = out;
    Take::new(take.sr, l, r)
}

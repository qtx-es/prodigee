//! The balance of a sound, and the bands of the equalizer that turn one into
//! another.

use crate::analysis::render;
use crate::dsp::fft;
use crate::modules::equalizer::{self, BANDS, EACH, param};
use crate::ops::Op;
use crate::project::Project;
use crate::take::Takes;

/// Points where a balance is measured, from 25 Hz to 18 kHz.
pub const POINTS: usize = 96;

pub fn freq(point: usize) -> f64 {
    25.0 * 720f64.powf(point as f64 / (POINTS - 1) as f64)
}

/// How loud each part of the spectrum is, on average, in dB: a third of an octave
/// around each point. What is silent does not count.
pub fn balance<T: Copy + Into<f64>>(track: &[Vec<T>; 2], sr: f64) -> Vec<f64> {
    const N: usize = 8192;
    let mut power = vec![0f64; N / 2];
    let (mut re, mut im) = (vec![0.0; N], vec![0.0; N]);
    for (l, r) in track[0].windows(N).step_by(N / 2).zip(track[1].windows(N).step_by(N / 2)) {
        for i in 0..N {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / N as f64).cos();
            // both sides at once: their powers add up in the two halves
            (re[i], im[i]) = (l[i].into() * w, r[i].into() * w);
        }
        fft(&mut re, &mut im);
        for (k, p) in power.iter_mut().enumerate().skip(1) {
            *p += re[k].powi(2) + im[k].powi(2) + re[N - k].powi(2) + im[N - k].powi(2);
        }
    }
    let bin = sr / N as f64;
    (0..POINTS).map(|i| {
        let (a, b) = (freq(i) / 1.122 / bin, freq(i) * 1.122 / bin);
        // low down there are less than one of them in a third of an octave
        let (from, to) = ((a.floor() as usize).max(1), (b.ceil() as usize).min(N / 2 - 1));
        let sum: f64 = power[from..=to].iter().sum::<f64>() / (to - from + 1) as f64;
        10.0 * (sum * freq(i)).max(1e-20).log10() as f64
    }).collect()
}

/// A band: type, frequency, gain and Q, in the numbers of the equalizer.
pub type Fitted = [f64; 4];

fn values(bands: &[Fitted]) -> Vec<f64> {
    let mut all: Vec<f64> = crate::catalog::spec("equalizer").expect("it is in the catalog").params.iter().map(|p| p.default as f64).collect();
    for (i, [kind, freq, gain, q]) in bands.iter().enumerate() {
        all[i * EACH..][..5].copy_from_slice(&[1.0, *kind, *freq, *gain, *q]);
    }
    all
}

fn drawn(bands: &[Fitted], freqs: &[f64]) -> Vec<f64> {
    equalizer::response(&values(bands), None, freqs)
}

/// The bands, at most `most`, whose curve is nearest to `want`, in dB at each of
/// `freqs`. `weight` says how much each point matters.
pub fn fit(freqs: &[f64], want: &[f64], weight: &[f64], most: usize) -> Vec<Fitted> {
    let error = |bands: &[Fitted]| -> f64 { drawn(bands, freqs).iter().zip(want).zip(weight).map(|((a, b), w)| w * (a - b).powi(2)).sum() };
    let total: f64 = weight.iter().sum::<f64>().max(1e-6);
    let mut bands: Vec<Fitted> = Vec::new();
    let mut now = error(&bands);
    while bands.len() < most.min(BANDS) && (now / total).sqrt() > 0.25 {
        let have = drawn(&bands, freqs);
        let left: Vec<f64> = want.iter().zip(&have).map(|(w, h)| w - h).collect();
        // where most is missing, counting what is around
        let around = |i: usize| (i.saturating_sub(3)..(i + 4).min(left.len())).map(|k| left[k] * weight[k]).sum::<f64>() / 7.0;
        let at = (0..left.len()).max_by(|a, b| around(*a).abs().total_cmp(&around(*b).abs())).unwrap_or(0);
        let ends = [freqs[left.len() / 5], freqs[left.len() * 4 / 5]];
        let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len().max(1) as f64;
        let fifth = left.len() / 5;
        let tries: [Fitted; 4] = [
            [0.0, freqs[at], left[at], 1.0],
            [0.0, freqs[at], left[at], 3.5],
            [1.0, ends[0], mean(&left[..fifth]), 0.7],
            [2.0, ends[1], mean(&left[left.len() - fifth..]), 0.7],
        ];
        let best = tries.into_iter().map(|new| {
            let mut all = bands.clone();
            all.push(new);
            let e = refine(&mut all, freqs, want, weight, 12);
            (e, all)
        }).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((e, all)) = best else { break };
        // one more band has to be worth it
        if e > now * 0.93 {
            break;
        }
        (now, bands) = (e, all);
    }
    refine(&mut bands, freqs, want, weight, 40);
    bands.retain(|b| b[2].abs() > 0.2);
    bands.sort_by(|a, b| a[1].total_cmp(&b[1]));
    bands
}

/// Moves the bands little by little to where the error is the least, by the
/// method of Levenberg and Marquardt. Returns the error.
fn refine(bands: &mut [Fitted], freqs: &[f64], want: &[f64], weight: &[f64], turns: usize) -> f64 {
    let n = bands.len() * 3;
    let error = |have: &[f64]| -> f64 { have.iter().zip(want).zip(weight).map(|((a, b), w)| w * (a - b).powi(2)).sum() };
    // of each band: octaves, dB and octaves of Q
    let moved = |bands: &[Fitted], by: &[f64]| -> Vec<Fitted> {
        bands.iter().zip(by.as_chunks::<3>().0).map(|([kind, freq, gain, q], [a, b, c])| {
            let q_top = if *kind == 0.0 { 12.0 } else { 1.2 };
            [*kind, (freq * (*a).exp2()).clamp(20.0, 19000.0), (gain + *b).clamp(-24.0, 24.0), (q * (*c).exp2()).clamp(0.2, q_top)]
        }).collect()
    };
    let mut have = drawn(bands, freqs);
    let mut now = error(&have);
    let mut damp = 0.1f64;
    for _ in 0..turns {
        const STEP: [f64; 3] = [0.02, 0.05, 0.05];
        let slopes: Vec<Vec<f64>> = (0..n).map(|k| {
            // only that of its own band changes
            let one = [bands[k / 3]];
            let mut by = [0.0; 3];
            by[k % 3] = STEP[k % 3];
            let (a, b) = (drawn(&one, freqs), drawn(&moved(&one, &by), freqs));
            a.iter().zip(b).map(|(a, b)| (b - a) / STEP[k % 3]).collect()
        }).collect();
        let missing: Vec<f64> = want.iter().zip(&have).map(|(w, h)| w - h).collect();
        let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).zip(weight).map(|((a, b), w)| a * b * *w).sum() };
        let square: Vec<Vec<f64>> = slopes.iter().map(|a| slopes.iter().map(|b| dot(a, b)).collect()).collect();
        let side: Vec<f64> = slopes.iter().map(|a| dot(a, &missing)).collect();
        let mut better = false;
        for _ in 0..5 {
            let mut m = square.clone();
            for (i, row) in m.iter_mut().enumerate() {
                row[i] += damp * (row[i] + 1e-3);
            }
            let by = solve(m, side.clone());
            // no long jumps
            let by: Vec<f64> = by.iter().map(|x| x.clamp(-1.0, 1.0)).collect();
            let next = moved(bands, &by);
            let curve = drawn(&next, freqs);
            let e = error(&curve);
            if e < now {
                better = now - e > now * 1e-4;
                bands.copy_from_slice(&next);
                (have, now) = (curve, e);
                damp = (damp * 0.3).max(1e-6);
                break;
            }
            damp *= 4.0;
        }
        if !better {
            break;
        }
    }
    now
}

fn solve(mut m: Vec<Vec<f64>>, mut y: Vec<f64>) -> Vec<f64> {
    let n = y.len();
    for i in 0..n {
        let top = (i..n).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs())).unwrap_or(i);
        m.swap(i, top);
        y.swap(i, top);
        if m[i][i].abs() < 1e-12 {
            m[i][i] = 1e-12;
        }
        let (head, rest) = m.split_at_mut(i + 1);
        for (k, row) in rest.iter_mut().enumerate() {
            let f = row[i] / head[i][i];
            row[i..].iter_mut().zip(&head[i][i..]).for_each(|(a, b)| *a -= f * b);
            y[i + 1 + k] -= f * y[i];
        }
    }
    for i in (0..n).rev() {
        let sum: f64 = (i + 1..n).map(|k| m[i][k] * y[k]).sum();
        y[i] = (y[i] - sum) / m[i][i];
    }
    y
}

/// Puts these bands in an equalizer, instead of those that it had.
pub fn ops_to_fit(id: &str, bands: &[Fitted]) -> Vec<Op> {
    let mut ops: Vec<Op> = (bands.len()..BANDS).map(|b| Op::set(id, param(b, 0).key, 0.0)).collect();
    ops.extend(ops_to_put(id, bands, 0..BANDS));
    ops
}

/// Puts them in these places.
pub fn ops_to_put(id: &str, bands: &[Fitted], places: impl IntoIterator<Item = usize>) -> Vec<Op> {
    bands.iter().zip(places).flat_map(|([kind, freq, gain, q], band)| {
        (0..EACH).map(move |which| {
            let p = param(band, which);
            let value = [1.0, *kind, *freq, *gain, *q].get(which).copied().map_or(p.default, |x| x as f32);
            Op::set(id, p.key, p.clean(value))
        })
    }).collect()
}

/// The changes that give to what goes into an equalizer the balance of something
/// else: another module, or a recording. It listens to the whole song: not for
/// the thread of the panel.
pub fn ops_to_match(project: &Project, takes: &Takes, id: &str, reference: &str, most: usize) -> Result<Vec<Op>, String> {
    if project.module(id).is_none_or(|m| m.kind != "equalizer") {
        return Err(format!("`{id}` is not an equalizer"));
    }
    if project.module(reference).is_none() && !takes.contains_key(reference) {
        return Err(format!("there is no module or recording `{reference}`"));
    }
    let sr = 48000.0;
    // without its bands, the equalizer gives what it gets
    let mut bare = project.clone();
    bare.apply(&(0..BANDS).map(|b| Op::set(id, param(b, 0).key, 0.0)).collect::<Vec<_>>())?;
    let steps = project.end().clamp(16.0, 1024.0);
    let only: Vec<&str> = [id, reference].into_iter().filter(|r| project.module(r).is_some()).collect();
    let mut heard = render(&bare, takes, sr, 0.0, steps, 0.0, &only).tracks;
    let from = heard.remove(id).ok_or("the equalizer gives nothing")?;
    let (to, to_sr) = match takes.get(reference).filter(|_| project.module(reference).is_none()) {
        Some(take) => ([&take.left, &take.right].map(|x| x.iter().map(|x| *x as f64).collect()), take.sr as f64),
        None => (heard.remove(reference).ok_or_else(|| format!("`{reference}` gives nothing"))?, sr),
    };
    let quiet = |x: &[Vec<f64>; 2]| x.iter().flatten().all(|x| x.abs() < 1e-4);
    if quiet(&from) || quiet(&to) {
        return Err(format!("`{}` is silent", if quiet(&from) { id } else { reference }));
    }
    let (from, to) = (balance(&from, sr), balance(&to, to_sr));
    Ok(ops_to_fit(id, &between(&from, &to, most)))
}

/// The bands that turn a balance into another.
pub fn between(from: &[f64], to: &[f64], most: usize) -> Vec<Fitted> {
    let freqs: Vec<f64> = (0..POINTS).map(freq).collect();
    let top = |x: &[f64]| x.iter().fold(f64::MIN, |m, x| m.max(*x));
    let (a, b) = (top(from), top(to));
    // where one of the two has almost nothing there is nothing to match
    let weight: Vec<f64> = from.iter().zip(to).map(|(x, y)| (((x - a).min(y - b) + 60.0) / 25.0).clamp(0.0, 1.0)).collect();
    let total: f64 = weight.iter().sum::<f64>().max(1e-3);
    // the balance and not the level
    let level: f64 = from.iter().zip(to).zip(&weight).map(|((x, y), w)| (y - x) * w).sum::<f64>() / total;
    let want: Vec<f64> = from.iter().zip(to).map(|(x, y)| (y - x - level).clamp(-15.0, 15.0)).collect();
    fit(&freqs, &want, &weight, most)
}

/// How far a balance is from another, in dB, leaving their levels aside.
pub fn far(from: &[f64], to: &[f64]) -> f64 {
    let n = from.len() as f64;
    let level = from.iter().zip(to).map(|(a, b)| b - a).sum::<f64>() / n;
    (from.iter().zip(to).map(|(a, b)| (b - a - level).powi(2)).sum::<f64>() / n).sqrt()
}


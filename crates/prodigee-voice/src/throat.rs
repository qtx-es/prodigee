//! What a throat does when it is asked for more than singing. The network that sings
//! gives a clean voice if it is told the pitch, and a scream or a whisper, with worse
//! words, if it is not. Here the three are one voice: the clean one says the words, a
//! throat that does not close twice the same tears it, and on the accents the scream
//! comes through.

use crate::curve::{Dice, Wander};
use crate::model::{HOP, RATE};
use prodigee_core::dsp::fft;
use prodigee_core::sung::Phrase;
use std::f64::consts::{PI, TAU};

const SR: f64 = RATE as f64;
const LONG: usize = 1024;
const STEP: usize = LONG / 4;

/// How loud it is while it sounds, and not in the rests.
fn level(x: &[f64]) -> f64 {
    let e: Vec<f64> = x.chunks(480).map(|c| c.iter().map(|x| x * x).sum::<f64>() / c.len() as f64).collect();
    let most = e.iter().copied().fold(0.0, f64::max);
    let (sum, n) = e.iter().filter(|e| **e > most * 0.02).fold((0.0, 0), |(s, n), e| (s + e, n + 1));
    (sum / n.max(1) as f64).sqrt().max(1e-9)
}

/// It follows a number with some seconds of delay, there and back, so that it is not late.
fn soft(x: &mut [f64], seconds: f64) {
    let k = 1.0 - (-1.0 / (seconds * SR)).exp();
    let mut y = x.first().copied().unwrap_or(0.0);
    x.iter_mut().for_each(|x| {
        y += (*x - y) * k;
        *x = y;
    });
    x.iter_mut().rev().for_each(|x| {
        y += (*x - y) * k;
        *x = y;
    });
}

/// The sound through its spectrum: `change` has the size and the turn of each moment.
fn through(x: &[f64], mut change: impl FnMut(&mut [f64], &mut [f64])) -> Vec<f64> {
    let window: Vec<f64> = (0..LONG).map(|i| (PI * (i as f64 + 0.5) / LONG as f64).sin()).collect();
    let mut y = vec![0.0; x.len() + 2 * LONG];
    for at in (0..x.len() + LONG).step_by(STEP) {
        let mut re: Vec<f64> = (0..LONG).map(|i| (at + i).checked_sub(LONG).and_then(|k| x.get(k)).copied().unwrap_or(0.0) * window[i]).collect();
        let mut im = vec![0.0; LONG];
        fft(&mut re, &mut im);
        change(&mut re[..=LONG / 2], &mut im[..=LONG / 2]);
        // the other half is its mirror, and back
        im.iter_mut().for_each(|x| *x = -*x);
        for i in 1..LONG / 2 {
            (re[LONG - i], im[LONG - i]) = (re[i], -im[i]);
        }
        (im[0], im[LONG / 2]) = (0.0, 0.0);
        fft(&mut re, &mut im);
        (0..LONG).for_each(|i| y[at + i] += re[i] * window[i] / (2 * LONG) as f64);
    }
    y[LONG..LONG + x.len()].to_vec()
}

/// The colour of a voice in decibels, in broad strokes.
fn colour(x: &[f64]) -> Vec<f64> {
    let mut all = vec![1e-12; LONG / 2 + 1];
    let floor = level(x).powi(2) * 0.01 * (LONG * LONG) as f64 / 4.0;
    through(x, |re, im| {
        let power: Vec<f64> = re.iter().zip(im.iter()).map(|(a, b)| a * a + b * b).collect();
        if power.iter().sum::<f64>() > floor * 0.01 {
            all.iter_mut().zip(power).for_each(|(a, p)| *a += p);
        }
    });
    let sum: f64 = all.iter().sum();
    let db: Vec<f64> = all.iter().map(|a| 10.0 * (a / sum).log10()).collect();
    (0..db.len()).map(|i| {
        let near = &db[i.saturating_sub(9)..(i + 10).min(db.len())];
        near.iter().sum::<f64>() / near.len() as f64
    }).collect()
}

/// The same voice with the colour of another recording.
fn like(x: &[f64], other: &[f64]) -> Vec<f64> {
    let mut gain: Vec<f64> = colour(other).iter().zip(colour(x)).map(|(a, b)| ((a - b) * 0.8).clamp(-10.0, 10.0)).collect();
    let middle = gain[10..60].iter().sum::<f64>() / 50.0;
    gain.iter_mut().for_each(|g| *g = 10f64.powf((*g - middle) / 20.0));
    through(x, |re, im| re.iter_mut().zip(im).zip(&gain).for_each(|((a, b), g)| (*a, *b) = (*a * g, *b * g)))
}

/// Every second or third turn of the cords is another one, by moments, the air goes
/// through torn at the same pace, and what is pushed bends.
fn rasp(x: &[f64], hertz: &[f32], much: f64, dice: &mut Dice) -> Vec<f64> {
    let n = x.len();
    let Some(first) = hertz.iter().position(|h| *h > 0.0) else { return x.to_vec() };
    // where there is no pitch, it is the one before
    let mut last = hertz[first] as f64;
    let held: Vec<f64> = hertz.iter().map(|h| {
        last = if *h > 0.0 { *h as f64 } else { last };
        last
    }).collect();
    let along = |v: &dyn Fn(usize) -> f64, i: usize| {
        let (k, part) = (i / HOP, (i % HOP) as f64 / HOP as f64);
        let k = k.min(held.len() - 1);
        v(k) * (1.0 - part) + v((k + 1).min(held.len() - 1)) * part
    };
    // the air has the shape of the voice, and none of its order
    let mut air = through(x, |re, im| {
        let size: Vec<f64> = (0..re.len()).map(|i| (i.saturating_sub(4)..(i + 5).min(re.len())).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f64>() / 9.0).collect();
        for (i, p) in size.iter().enumerate() {
            let (sin, cos) = (dice.next() * TAU).sin_cos();
            let a = if i < 30 { 0.0 } else { p.sqrt() };
            (re[i], im[i]) = (a * cos, a * sin);
        }
    });
    let mut env: Vec<f64> = x.iter().map(|x| x * x).collect();
    soft(&mut env, 0.008);
    env.iter_mut().for_each(|e| *e = e.sqrt());
    let mut sorted: Vec<f64> = env.iter().step_by(64).copied().collect();
    sorted.sort_by(f64::total_cmp);
    let loud = sorted[sorted.len() * 9 / 10].max(1e-9);
    let slow = [4.0, 2.0, 3.0, 90.0].map(|h| Wander::new(dice, h));
    let (mut turn, mut size, mut now, mut low) = (0.0f64, 1.0, 1.0, 0.0);
    let k = 1.0 - (-TAU * 350.0 / SR).exp();
    let mut y: Vec<f64> = (0..n).map(|i| {
        let t = i as f64 / SR;
        let before = turn.floor();
        turn += along(&|k| held[k], i) * (1.0 + 0.045 * much * slow[3].at(t)) / SR;
        if turn.floor() > before {
            // no turn is as strong as another
            size = (1.0 + 0.55 * much * (dice.next() + dice.next() + dice.next() - 1.5) * 2.0).clamp(0.15, 2.2);
        }
        now += (size - now) * 0.12;
        let two = (0.5 + 0.5 * slow[0].at(t)).clamp(0.0, 1.0);
        let m = 1.0 + much * (0.75 * two * (PI * turn + 0.6 * slow[1].at(t)).cos() + 0.55 * (1.0 - two) * (TAU * turn / 3.0 + 0.6 * slow[2].at(t)).cos());
        let voiced = along(&|k| (hertz[k] > 0.0) as u8 as f64, i);
        let here = voiced * ((env[i] / loud).min(1.2) * 1.6 - 0.15).clamp(0.0, 1.0);
        low += (x[i] - low) * k;
        air[i] *= here * much * 1.1 * (0.45 + 0.55 * (TAU * turn).cos()) * m.clamp(0.2, 2.0);
        low * (1.0 + here * (m - 1.0) * 0.45) + (x[i] - low) * (1.0 + here * ((m * now).clamp(0.0, 2.6) - 1.0)) + air[i]
    }).collect();
    let full = (y.iter().map(|x| x * x).sum::<f64>() / n.max(1) as f64).sqrt().max(1e-9) * 3.2;
    let drive = 1.0 + 5.0 * much;
    let mut still = 0.0;
    y.iter_mut().for_each(|y| {
        let bent = (*y / full * drive + 0.12 * much).tanh() * full / drive.tanh();
        still += (bent - still) * TAU * 60.0 / SR;
        *y = bent - still;
    });
    y
}

/// A number for each sample from one for each note, that goes softly from one to another.
fn each(p: &Phrase, n: usize, seconds: f64, of: impl Fn(f64) -> f64) -> Vec<f64> {
    let mut all = vec![0.0; n];
    let at = |t: f64| ((t * SR).max(0.0) as usize).min(n);
    p.notes.iter().for_each(|note| all[at(note.at)..at(note.at + note.len)].fill(of(note.vel as f64)));
    soft(&mut all, seconds);
    all
}

/// Two takes of the same thing, that are not in step: their powers are what adds.
fn both(a: &[f64], b: &[f64], much: &[f64], loud: f64) -> Vec<f32> {
    let (x, y) = (loud / level(a), loud / level(b));
    a.iter().zip(b).zip(much).map(|((a, b), m)| (a * x * (1.0 - m).sqrt() + b * y * m.sqrt()) as f32).collect()
}

/// The clean voice, torn as much as the phrase asks: only its strong notes are.
pub fn torn(p: &Phrase, clean: &[f32], scream: &[f32], hertz: &[f32]) -> Vec<f32> {
    let [clean, scream] = [clean, scream].map(|x| x.iter().map(|x| *x as f64).collect::<Vec<_>>());
    let rough = p.way.rough;
    let mut dice = Dice(p.key ^ 0x7ea2);
    let voice = like(&rasp(&clean, hertz, 0.6 * rough.sqrt(), &mut dice), &scream);
    let share = 0.7 * rough.powf(1.5);
    // what is written soft is not screamed, but in a scream nothing is soft
    let much = each(p, clean.len(), 0.02, |vel| (share * (1.0 + (1.0 - rough * 0.7) * 3.6 * (vel - 0.92))).clamp(0.0, 0.92));
    both(&voice, &scream, &much, level(&clean))
}

/// The voice with the cords apart: more in the soft notes, where a breath starts and
/// where it ends, that is when somebody has less of it.
pub fn airy(p: &Phrase, voice: &[f32], whisper: &[f32]) -> Vec<f32> {
    let [voice, whisper] = [voice, whisper].map(|x| x.iter().map(|x| *x as f64).collect::<Vec<_>>());
    let share = p.way.whisper;
    let mut much = each(p, voice.len(), 0.03, |vel| share * (1.0 + 1.2 * (0.65 - vel)));
    for (i, note) in p.notes.iter().enumerate() {
        let end = note.at + note.len;
        let fresh = i.checked_sub(1).is_none_or(|k| note.at - (p.notes[k].at + p.notes[k].len) > 0.1);
        let last = p.notes.get(i + 1).is_none_or(|next| next.at - end > 0.1);
        for (k, much) in much.iter_mut().enumerate().skip((note.at * SR) as usize).take((note.len * SR) as usize) {
            let t = k as f64 / SR;
            let starts = if fresh { (1.0 - (t - note.at) / 0.18).max(0.0) } else { 0.0 };
            let ends = if last { (1.0 - (end - t) / (0.5 * note.len).min(0.4)).max(0.0) } else { 0.0 };
            *much += share * (0.6 * starts + 0.9 * ends);
        }
    }
    much.iter_mut().for_each(|m| *m = m.clamp(0.0, 0.95));
    let loud = level(&voice);
    both(&voice, &whisper, &much, loud)
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodigee_core::lyrics::Tongue;
    use prodigee_core::sung::{Syllable, Way};

    fn phrase(way: Way) -> Phrase {
        let say = |at: f64, vel: f32| Syllable { at, len: 0.8, pitch: 57, held: false, vel, sounds: vec!["en_AA1"] };
        Phrase { key: 7, start: 0.0, len: 2.4, voice: 10, tongue: Tongue::English, turn: 1, way, from: vec![0, 1], mouths: Vec::new(), notes: vec![say(0.2, 0.5), say(1.0, 1.0)] }
    }

    /// A tone of 200 hertz with its harmonics, and noise.
    fn sounds() -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let mut dice = Dice(3);
        let n = 120 * HOP;
        let on = |i: usize| ((0.2 * SR) as usize..(1.8 * SR) as usize).contains(&i) as u8 as f32;
        let tone = (0..n).map(|i| on(i) * (1..20).map(|k| (TAU * 200.0 * k as f64 * i as f64 / SR).sin() as f32 / k as f32).sum::<f32>() * 0.1).collect();
        (tone, (0..n).map(|i| on(i) * (dice.next() as f32 - 0.5) * 0.3).collect(), (0..120).map(|i| if (10..90).contains(&i) { 200.0 } else { 0.0 }).collect())
    }

    /// How much of it is the same after 5 ms, that is a turn, between two moments.
    fn order(x: &[f32], from: f64, to: f64) -> f32 {
        let x = &x[(from * SR) as usize..(to * SR) as usize];
        let (a, b) = (&x[120..], &x[..x.len() - 120]);
        a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>() / x.iter().map(|x| x * x).sum::<f32>()
    }

    #[test]
    fn the_strong_notes_are_torn() {
        let (tone, noise, hertz) = sounds();
        let of = |rough: f64| torn(&phrase(Way { rough, ..Way::default() }), &tone, &noise, &hertz);
        let (some, all) = (of(0.3), of(0.9));
        assert_eq!(some, of(0.3), "the same phrase is always the same");
        assert!(some.iter().chain(&all).all(|x| x.is_finite() && x.abs() < 4.0));
        let [clean, a, b] = [&tone, &some, &all].map(|x| order(x, 1.1, 1.7));
        assert!(clean > 0.95 && a < clean - 0.05 && b < a - 0.1, "{clean} {a} {b}");
        assert!(order(&some, 0.3, 0.9) > a + 0.03, "the soft one less");
        // as loud as it was
        let loud = |x: &[f32]| level(&x.iter().map(|x| *x as f64).collect::<Vec<_>>());
        assert!((loud(&all) / loud(&tone)).log2().abs() < 0.4, "{} {}", loud(&all), loud(&tone));
        assert!(all[..2400].iter().all(|x| x.abs() < 0.02), "nothing where there was silence");
    }

    #[test]
    fn a_breath_starts_and_ends_with_air() {
        let (tone, noise, _) = sounds();
        let x = airy(&phrase(Way { whisper: 0.35, ..Way::default() }), &tone, &noise);
        assert!(order(&x, 1.65, 1.78) < order(&x, 1.15, 1.35) - 0.1);
        assert!(order(&x, 0.4, 0.8) < order(&x, 1.1, 1.35) - 0.05, "the soft note has more");
    }
}

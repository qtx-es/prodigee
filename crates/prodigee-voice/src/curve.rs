//! The pitch of a phrase as somebody sings it: it comes from below, goes a little
//! over each note, shakes in the long ones and is never still. The network follows
//! it. Left alone, it held the notes 14 cents around, and people move from 24 to 68.

use prodigee_core::sung::{Phrase, is_vowel, long};
use std::f64::consts::TAU;

/// Points of the way in each second, and how many of them make a frame of the network.
const FINE: usize = 200;
const EACH: usize = 4;

/// Numbers that are always the same for the same phrase.
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ (x >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.next()
    }
}

/// Something that wanders around zero, about so many times in a second.
pub struct Wander([(f64, f64); 5]);

impl Wander {
    pub fn new(dice: &mut Dice, hertz: f64) -> Wander {
        Wander(std::array::from_fn(|i| (TAU * hertz * (0.35 + 0.35 * i as f64) * dice.between(0.85, 1.15), dice.between(0.0, TAU))))
    }

    pub fn at(&self, t: f64) -> f64 {
        self.0.iter().map(|(w, p)| (w * t + p).sin()).sum::<f64>() * 0.63
    }
}

/// Without a tone of its own: the pitch has a hole there.
pub fn mute(sound: &str) -> bool {
    match sound.split_at_checked(3) {
        Some(("es_", s)) => matches!(s, "p" | "t" | "k" | "C" | "f" | "s" | "T" | "x"),
        Some((_, s)) => matches!(s, "S" | "T" | "K" | "P" | "F" | "TH" | "SH" | "CH" | "HH"),
        None => false,
    }
}

/// When each sound of a syllable starts, in seconds from it.
pub fn moments(sounds: &[&'static str], len: f64) -> Vec<f64> {
    let heart = sounds.iter().position(|s| is_vowel(s)).unwrap_or(0);
    let rest: f64 = sounds.iter().enumerate().filter(|(i, _)| *i != heart).map(|(_, s)| long(s)).sum();
    let k = (0.65 * len / rest.max(1e-9)).min(1.0);
    let mut at = 0.0;
    sounds.iter().enumerate().map(|(i, s)| {
        let start = at;
        at += if i == heart { len - rest * k } else { long(s) * k };
        start
    }).collect()
}

/// In hertz, one for each frame of the network; 0 where there is none.
pub fn curve(p: &Phrase, frames: usize) -> Vec<f32> {
    let mut dice = Dice(p.key);
    let n = frames * EACH;
    let way = &p.way;
    let Some(first) = p.notes.first() else { return vec![0.0; frames] };
    let point = |t: f64| ((t * FINE as f64).max(0.0) as usize).min(n);
    let mut goal = vec![first.pitch as f64; n];
    let mut on = vec![false; n];
    let mut wide = vec![0.0; n];
    let mut rate = vec![way.rate; n];
    let human = way.human / 0.4;
    // what is said has its own middle, and goes further from it than the notes do
    let middle = p.notes.iter().map(|n| n.pitch as f64).sum::<f64>() / p.notes.len() as f64;
    for (i, note) in p.notes.iter().enumerate() {
        let end = note.at + note.len;
        let before = i.checked_sub(1).map(|b| &p.notes[b]);
        let fresh = before.is_none_or(|b| note.at - (b.at + b.len) > 0.1);
        let last = p.notes.get(i + 1).is_none_or(|next| next.at - end > 0.1);
        let when = moments(&note.sounds, note.len);
        let heart = note.sounds.iter().position(|s| is_vowel(s)).unwrap_or(0);
        let vowel = note.at + when.get(heart).copied().unwrap_or(0.0);
        // it goes to the next note while the consonant is said, to be there with the vowel
        let turns = if fresh { note.at } else { (note.at + vowel) / 2.0 - (0.05f64).min(0.3 * before.map_or(0.0, |b| b.len)) };
        let (s, e) = (point(turns), point(end));
        let key = note.pitch as f64 + dice.between(-0.08, 0.08) * human;
        goal[s..].fill(key);
        on[point(note.at)..e].fill(true);
        let below = if fresh { 2.8 * way.scoop.sqrt() * dice.between(0.55, 1.4) } else if dice.next() < 0.35 && note.len > 0.3 { 1.4 * way.scoop.sqrt() * dice.between(0.3, 1.0) } else { 0.0 };
        let long = end - vowel;
        let much = if long > 0.45 { (1.0 - way.talk) * way.vibrato * dice.between(0.85, 1.38) * ((long - 0.3) / 0.6).clamp(0.4, 1.0) } else { 0.0 };
        let wait = way.wait * dice.between(0.65, 1.1) * (long.max(0.0).sqrt() + 0.2).min(1.3);
        let (grows, quick) = (dice.between(0.3, 0.5), dice.between(0.98, 1.1));
        let gives = if last { dice.between(0.3, 1.4) * human.min(1.5) } else { 0.0 };
        // up to the accent, and down from it: nobody who raps holds a note
        let (top, rise, fall) = if way.talk > 0.0 {
            let accent = ((note.vel as f64 - 0.8) / 0.2).clamp(0.0, 1.0);
            (middle + (note.pitch as f64 - middle) * 1.25 + 2.2 * accent + dice.between(-1.2, 1.2), (3.0 + 2.0 * accent) * dice.between(0.7, 1.3), if last { 8.5 } else { 3.5 } * dice.between(0.7, 1.3))
        } else {
            (0.0, 0.0, 0.0)
        };
        for i in s..e {
            let t = i as f64 / FINE as f64;
            let left = end - t;
            goal[i] -= below * (-(t - vowel.min(turns + 0.1)).max(0.0) / if fresh { 0.045 } else { 0.07 }).exp();
            // at the end of a breath the pitch gives way
            goal[i] -= gives * (1.0 - left / 0.13).clamp(0.0, 1.0).powi(2);
            if way.talk > 0.0 {
                let (t, peak) = (t - note.at, vowel - note.at + 0.05);
                let said = if t < peak { top - rise * (1.0 - t.max(0.0) / peak).powf(1.5) } else { top - fall * ((t - peak) / (note.len - peak).max(0.08)).clamp(0.0, 1.0).powf(1.2) };
                goal[i] += (said - goal[i]) * way.talk;
            }
            wide[i] = much * ((t - vowel - wait) / grows).clamp(0.0, 1.0).powf(1.3) * if last { (left / 0.12).clamp(0.3, 1.0) } else { 1.0 };
            rate[i] = way.rate * quick * (1.0 + 0.09 * (((t - vowel) / long.max(0.01) - 0.6) / 0.4).clamp(0.0, 1.0));
        }
        if let Some(x) = goal.get(e.saturating_sub(1)).copied() {
            goal[e..].fill(x);
        }
        for (k, _) in note.sounds.iter().enumerate().filter(|s| mute(s.1)) {
            let to = when.get(k + 1).copied().unwrap_or(note.len);
            on[point(note.at + when[k])..point(note.at + to)].fill(false);
        }
    }
    // a throat arrives late, and goes a little over
    let (w, z) = ((2.04 / (way.glide + (0.012 - way.glide) * way.talk).max(0.005)).min(180.0), 0.62);
    let (mut pitch, mut speed, mut shake, mut turn) = (goal[0], 0.0, 0.0, 0.0);
    let pace = Wander::new(&mut dice, 1.2);
    let much = Wander::new(&mut dice, 1.5);
    let drift = [(0.5, 0.07), (3.0, 0.045), (9.0, 0.035), (20.0, 0.03)].map(|(hertz, size)| (Wander::new(&mut dice, hertz), size * human + if hertz > 10.0 { 0.27 * way.talk } else { 0.0 }));
    let dt = 1.0 / FINE as f64;
    let mut all = Vec::with_capacity(frames);
    for i in 0..n {
        for _ in 0..4 {
            speed += (w * w * (goal[i] - pitch) - 2.0 * z * w * speed) * dt / 4.0;
            pitch += speed * dt / 4.0;
        }
        let t = i as f64 * dt;
        shake += (wide[i] - shake) * dt / 0.04;
        turn += TAU * rate[i] * (1.0 + 0.035 * human * pace.at(t)) * dt;
        let wave = shake * (1.0 + 0.18 * human * much.at(t)) * (turn.sin() + 0.08 * (2.0 * turn).sin());
        if i % EACH == 0 {
            let key = pitch + wave + drift.iter().map(|(d, size)| d.at(t) * size).sum::<f64>();
            all.push(if on[i] { (440.0 * ((key - 69.0) / 12.0).exp2()) as f32 } else { 0.0 });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodigee_core::lyrics::Tongue;
    use prodigee_core::sung::{Syllable, Way};

    fn phrase(way: Way) -> Phrase {
        let say = |sounds: &[&'static str], at: f64, len: f64, pitch: u8| Syllable { at, len, pitch, held: false, vel: 0.8, sounds: sounds.to_vec() };
        Phrase { key: 7, start: 0.0, len: 3.6, voice: 4, tongue: Tongue::English, turn: 1, way, from: vec![0, 1], mouths: Vec::new(), notes: vec![say(&["en_S", "en_T", "en_EY1"], 0.3, 1.0, 60), say(&["en_L", "en_OW1"], 1.3, 1.8, 64)] }
    }

    #[test]
    fn it_moves_as_people_do() {
        let p = phrase(Way::default());
        let y = curve(&p, 180);
        assert_eq!(y, curve(&p, 180), "the same phrase is always the same");
        let key = |f: f32| 69.0 + 12.0 * (f as f64 / 440.0).log2();
        assert!(y[..15].iter().all(|f| *f == 0.0) && y[17] == 0.0 && y[160] == 0.0, "nothing before, in the S, nor after");
        let part = |a: usize, b: usize| y[a..b].iter().map(|f| key(*f)).collect::<Vec<f64>>();
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        assert!((mean(&part(35, 60)) - 60.0).abs() < 0.3 && (mean(&part(100, 145)) - 64.0).abs() < 0.3);
        let held = part(110, 145);
        let far = (held.iter().map(|x| (x - mean(&held)).powi(2)).sum::<f64>() / held.len() as f64).sqrt();
        assert!((0.2..0.7).contains(&far), "{far}");
        // and with nothing of that, it is still
        let y = curve(&phrase(Way { vibrato: 0.0, human: 0.0, scoop: 0.0, ..Way::default() }), 180);
        assert!(y[110..145].iter().all(|f| (key(*f) - 64.0).abs() < 0.02));
    }
}

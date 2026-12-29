//! From the phrases of a song to their sound.

use crate::model::{Example, MEL, Model, RATE, Score};
use crate::curve::{curve, moments};
use crate::net::Rows;
use crate::throat;
use crate::weights::Store;
use prodigee_core::dsp::{Noise, Resampler, fft};
use prodigee_core::lyrics::Tongue;
use prodigee_core::sung::Phrase;
use prodigee_core::take::Take;
use std::path::Path;

/// The steps that the network was taught to do it in.
const STEPS: usize = 4;
/// The number of the example of who screams, after the three forces.
const SCREAM: u8 = 3;
/// The number of the first sound of Spanish, that was taught here.
const SPANISH: usize = 2830;
const FRAMES: f64 = 50.0;

const SOUNDS: &str = "en_AA1 11 en_AE1 14 en_AH0 16 en_AH1 17 en_AO1 20 en_AW1 23 en_AY1 26 en_B 28 en_CH 29 en_D 30 en_DH 31 en_EH1 33 en_ER1 36 en_EY1 39 en_F 41 en_G 42 en_HH 43 en_IH1 45 en_IY1 48 en_JH 50 en_K 51 en_L 52 en_M 53 en_N 54 en_NG 55 en_OW1 57 en_OY1 60 en_P 62 en_R 63 en_S 64 en_SH 65 en_T 66 en_TH 67 en_UH1 69 en_UW1 73 en_V 75 en_W 76 en_Y 77 en_Z 78 en_ZH 79";
const SILENCE: u16 = 1;
/// Around the sounds of each word, and after its syllable.
const BEGIN: u16 = 4;
const END: u16 = 5;
const PART: u16 = 9;

fn number(sound: &str) -> Option<u16> {
    if let Some(s) = sound.strip_prefix("es_") {
        return "aeioujwptkbdgBDGCfsTxmnJlYrR".find(s).map(|i| (SPANISH + i) as u16);
    }
    let mut all = SOUNDS.split(' ');
    all.find(|s| *s == sound).and_then(|_| all.next()?.parse().ok())
}

/// Each syllable is a word for the network. In English its sounds go round until the
/// next, and it is who knows how long each one is; the Spanish was taught with the
/// moment of each sound.
pub fn score(p: &Phrase) -> Score {
    let frames = (p.len * FRAMES) as usize;
    let mut s = Score { sounds: vec![0], notes: vec![0], kinds: vec![1], places: vec![0; frames], hertz: Vec::new() };
    struct Part {
        at: f64,
        sounds: Vec<u16>,
        kind: u8,
        moments: Vec<f64>,
    }
    let silence = |at: f64| Part { at, sounds: vec![SILENCE], kind: 1, moments: Vec::new() };
    let spanish = p.tongue == Tongue::Spanish;
    let mut all = vec![silence(0.0)];
    let mut end = 0.0;
    for n in &p.notes {
        if n.at - end > 0.12 && end > 0.0 {
            all.push(silence(end));
        }
        all.push(Part { at: n.at, sounds: n.sounds.iter().filter_map(|s| number(s)).chain([PART]).collect(), kind: if n.held && !spanish { 3 } else { 2 }, moments: if spanish { moments(&n.sounds, n.len) } else { Vec::new() } });
        end = n.at + n.len;
    }
    all.push(silence(end));
    let place = |t: f64| ((t * FRAMES).round_ties_even() as usize).min(frames);
    let mut token = 1;
    for (k, part) in all.iter().enumerate() {
        let n = part.sounds.len();
        s.sounds.extend([BEGIN].iter().chain(&part.sounds).chain(&[END]));
        s.notes.resize(s.sounds.len(), 0);
        s.kinds.resize(s.sounds.len(), part.kind);
        let (from, end) = (place(part.at), all.get(k + 1).map_or(frames, |next| place(next.at)));
        if part.moments.is_empty() {
            if from < end {
                s.places[from] = token as u32;
                // only whole turns, as it was taught
                for at in (from + 1..end).step_by(n).take_while(|at| at + n < end) {
                    (0..n).for_each(|j| s.places[at + j] = (token + 1 + j) as u32);
                }
                s.places[end - 1] = (token + n + 1) as u32;
            }
        } else {
            for (j, at) in part.moments.iter().enumerate() {
                let to = part.moments.get(j + 1).map_or(end, |next| place(part.at + next));
                (place(part.at + at)..to.min(end)).for_each(|i| s.places[i] = (token + 1 + j) as u32);
            }
        }
        token += n + 2;
    }
    // the pitch says the notes, and not their numbers
    s.hertz = curve(p, frames);
    if spanish {
        for i in 1..frames {
            if s.places[i] == 0 {
                s.places[i] = s.places[i - 1];
            }
        }
    }
    s
}

/// Somebody who sings, in one of their ways, by a few seconds of them.
pub struct Person {
    pub name: String,
    /// 0 soft, 1 as usual, 2 pushed, 3 screamed: not everybody has it.
    pub force: u8,
    pub example: Example,
    /// What takes all of them to the same loudness.
    pub gain: f32,
}

/// They come in a file: for each one a line with its name and sizes, and its numbers.
pub fn people(data: &[u8]) -> Option<Vec<Person>> {
    let head = data.iter().position(|b| *b == 0)?;
    let mut rest = data[head + 1..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]));
    std::str::from_utf8(&data[..head]).ok()?.lines().map(|line| {
        let mut l = line.split(' ');
        let name = l.next()?.to_string();
        let gain = l.next()?.parse().ok()?;
        let mut size = || l.next()?.parse::<usize>().ok();
        let (force, tokens, frames) = (size()? as u8, size()?, size()?);
        let mut some = |n: usize| (0..n).map(|_| rest.next()).collect::<Option<Vec<i16>>>();
        let score = Score { sounds: some(tokens)?.into_iter().map(|x| x as u16).collect(), notes: some(tokens)?.into_iter().map(|x| x as u8).collect(), kinds: some(tokens)?.into_iter().map(|x| x as u8).collect(), places: some(frames)?.into_iter().map(|x| x as u32).collect(), hertz: some(frames)?.into_iter().map(|x| x as f32 / 10.0).collect() };
        let mel = Rows { wide: MEL, x: some(frames * MEL)?.into_iter().map(|x| x as f32 / 4096.0).collect() };
        Some(Person { name, force, gain, example: Example { score, mel } })
    }).collect()
}

/// The network and those who sing with it.
pub struct Singers {
    model: Model,
    people: Vec<Person>,
    spanish: bool,
}

impl Singers {
    pub fn open(file: &Path) -> Result<Singers, String> {
        let mut model = Model::new(&mut Store::open(file)?)?;
        let people = prodigee_core::library::file("voices/people").and_then(|d| people(&d)).ok_or("the folder library/voices is not in this computer")?;
        let spanish = prodigee_core::library::folders().into_iter().map(|f| f.join("voices/spanish")).find(|f| f.exists());
        if let Some(file) = &spanish {
            model.learn(&mut Store::open(file)?, SPANISH)?;
        }
        Ok(Singers { model, people, spanish: spanish.is_some() })
    }

    /// `None` if `go_on` says that nobody wants it.
    pub fn sing(&self, p: &Phrase, go_on: &dyn Fn(f32) -> bool) -> Result<Option<Take>, String> {
        let name = prodigee_core::voice::NAMES[p.voice];
        let find = |force: u8| self.people.iter().find(|x| x.name == name && x.force == force);
        // who can scream has an example of it, and what is torn starts from there
        let person = (p.way.rough > 0.0).then(|| find(SCREAM)).flatten().or_else(|| find(p.way.force)).ok_or_else(|| format!("{name} does not sing aside"))?;
        let language = (p.tongue == Tongue::Spanish) as usize;
        if language == 1 && !self.spanish {
            return Err("the folder library/voices does not have Spanish".into());
        }
        let score = score(p);
        // the same phrase is always sung the same, and another time is another one
        let mut dice = Noise::new((p.key as u32).wrapping_mul(0x9e37_79b1));
        for _ in 0..32 {
            dice.tick();
        }
        let noise = gauss(&mut dice, score.places.len() * MEL);
        // the other ways of the same phrase: with the same noise they go at once, sound by sound
        let air = (p.way.whisper > 0.0).then(|| find(0)).flatten();
        let parts = 1 + (p.way.rough > 0.0) as usize + air.is_some() as usize;
        let done = std::cell::Cell::new(0);
        let sing = |example: &Example, score: &Score| {
            let mel = self.model.sing(example, score, language, Rows { wide: MEL, x: noise.clone() }, STEPS, &|x| go_on((done.get() as f32 + x) / parts as f32))?;
            done.set(done.get() + 1);
            Some(self.model.sound(&mel))
        };
        let Some(mut x) = sing(&person.example, &score) else { return Ok(None) };
        if parts > 1 {
            // without a pitch that says how, a throat that screams does it, and another one whispers
            let bare = Score { hertz: vec![0.0; score.hertz.len()], ..score.clone() };
            if p.way.rough > 0.0 {
                let Some(scream) = sing(&person.example, &bare) else { return Ok(None) };
                x = throat::torn(p, &x, &scream, &score.hertz);
            }
            if let Some(near) = air {
                let Some(whisper) = sing(&near.example, &bare) else { return Ok(None) };
                x = throat::airy(p, &x, &whisper);
            }
        }
        let mut y = finish(&x, person.gain);
        strength(p, &mut y);
        Ok(Some(Take::new(2.0 * RATE as f32, y.clone(), y)))
    }
}

/// The strength of each note, that changes as fast as a breath does.
fn strength(p: &Phrase, y: &mut [f32]) {
    let much = |vel: f32| (1.0 - p.way.vel + p.way.vel * vel as f64 / 0.8).max(0.05);
    let Some(first) = p.notes.first() else { return };
    let (mut now, mut next) = (much(first.vel), p.notes.iter().peekable());
    let mut to = now;
    for (i, y) in y.iter_mut().enumerate() {
        let t = i as f64 / (2 * RATE) as f64;
        while let Some(n) = next.next_if(|n| n.at <= t + 0.03) {
            to = much(n.vel);
        }
        now += (to - now) / (0.045 * (2 * RATE) as f64);
        *y *= now as f32;
    }
}

fn gauss(dice: &mut Noise, n: usize) -> Vec<f32> {
    // of two even ones, by Box and Muller
    let mut all = Vec::with_capacity(n + 1);
    while all.len() < n {
        let (a, b) = (dice.tick().abs().max(1e-12), dice.tick() * std::f64::consts::PI);
        let r = (-2.0 * a.ln()).sqrt();
        all.extend([(r * b.cos()) as f32, (r * b.sin()) as f32]);
    }
    all.truncate(n);
    all
}

/// At 48 kHz, and with what the network does not hear: over 11 kHz it is a softer
/// copy of what is under it, that in a voice is almost all air.
fn finish(x: &[f32], gain: f32) -> Vec<f32> {
    const LONG: usize = 1024;
    const HOP: usize = LONG / 4;
    let mut up = Resampler::whole(0.5);
    let mut y: Vec<f64> = Vec::with_capacity(2 * x.len() + 64);
    x.iter().map(|x| (x * gain) as f64).chain([0.0; 80]).for_each(|x| up.push([x, x], |f| y.push(f[0])));
    y.resize(2 * x.len(), 0.0);
    let window: Vec<f64> = (0..LONG).map(|i| (std::f64::consts::PI * (i as f64 + 0.5) / LONG as f64).sin()).collect();
    let bin = 48000.0 / LONG as f64;
    let (cut, last) = ((11000.0 / bin) as usize, (19500.0 / bin) as usize);
    let shift = (5200.0 / bin) as usize;
    let mut air = vec![0f64; y.len() + 2 * LONG];
    let mut dice = Noise::new(4231);
    let (mut re, mut im) = (vec![0.0; LONG], vec![0.0; LONG]);
    for at in (0..y.len() + LONG).step_by(HOP) {
        let from = at as isize - LONG as isize / 2;
        for i in 0..LONG {
            re[i] = usize::try_from(from + i as isize).ok().and_then(|k| y.get(k)).copied().unwrap_or(0.0) * window[i];
        }
        im.fill(0.0);
        fft(&mut re, &mut im);
        let much = |a: usize, b: usize| ((a..b).map(|i| re[i] * re[i] + im[i] * im[i]).sum::<f64>() / (b - a) as f64 + 1e-18).sqrt();
        // it goes on falling as it falls between these two
        let (low, high) = (much((5000.0 / bin) as usize, (7000.0 / bin) as usize), much((8500.0 / bin) as usize, (10500.0 / bin) as usize));
        let octave = (20.0 * (high / low).log10() / (9500f64 / 6000.0).log2()).clamp(-30.0, -4.0);
        let size: Vec<f64> = (0..=LONG / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).collect();
        let mut turned = [vec![0.0; LONG], vec![0.0; LONG]];
        for i in cut..last {
            let mut source = i - shift;
            while source >= cut {
                source -= shift;
            }
            let fell = 10f64.powf(octave * (i as f64 / source as f64).log2() / 20.0);
            let edge = ((i - cut) as f64 / 12.0).min((last - i) as f64 / 60.0).min(1.0);
            let a = size[source] * fell * edge;
            let (sin, cos) = (dice.tick() * std::f64::consts::PI).sin_cos();
            (turned[0][i], turned[1][i]) = (a * cos, -a * sin);
            (turned[0][LONG - i], turned[1][LONG - i]) = (a * cos, a * sin);
        }
        let [a, b] = &mut turned;
        fft(a, b);
        for i in 0..LONG {
            air[at + i] += a[i] / LONG as f64 * window[i] * 0.5;
        }
    }
    y.iter().zip(&air[LONG / 2..]).map(|(x, a)| (x + a) as f32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodigee_core::sung::Syllable;

    #[test]
    fn each_sound_has_its_moment() {
        let say = |sounds: &[&'static str], at: f64, len: f64| Syllable { at, len, pitch: 70, held: false, vel: 0.8, sounds: sounds.to_vec() };
        let phrase = |tongue, notes: Vec<Syllable>| Phrase { key: 0, start: 0.0, len: 1.1, voice: 0, tongue, turn: 1, way: Default::default(), from: (0..notes.len()).collect(), mouths: Vec::new(), notes };
        let heard = |s: &Score| -> Vec<u16> { s.places.iter().map(|p| s.sounds[*p as usize]).collect() };
        let s = score(&phrase(Tongue::Spanish, vec![say(&["es_b", "es_e", "es_n"], 0.3, 0.4), say(&["es_k", "es_e"], 0.7, 0.2)]));
        let all = heard(&s);
        let [b, e, n, k] = ["es_b", "es_e", "es_n", "es_k"].map(|s| number(s).unwrap());
        assert_eq!((all[14], all[15], all[17], all[19], all[30], all[32], all[35], all[42], all[50]), (END, b, b, e, e, n, k, e, SILENCE), "{all:?}");
        // the English one goes round, inside of its word
        let s = score(&phrase(Tongue::English, vec![say(&["en_M", "en_IY1"], 0.3, 0.4)]));
        assert_eq!(heard(&s)[15..23], [BEGIN, 53, 48, PART, 53, 48, PART, 53]);
        assert_eq!(heard(&s)[34], END);
    }
}

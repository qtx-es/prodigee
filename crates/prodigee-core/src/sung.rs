//! What a singer sings when somebody has time to sing it well: each phrase of its
//! clips is worked out aside, and is kept here as sound. This says which phrases a
//! song has and what is asked of each one; who sings them is another crate.

use crate::lyrics::{Mouth, Sung, Tongue};
use crate::project::{Clip, Content, Module, Note, Project};
use crate::take::Take;
use crate::time::Time;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Another number, and all is sung again.
const EDITION: u64 = 2;
/// Seconds of silence that a phrase has before its first sound, and after the last.
pub const BEFORE: f64 = 0.3;
pub const AFTER: f64 = 0.4;
/// A rest as long as this parts two phrases.
const REST: f64 = 0.7;
/// And none is longer than this, if there is where to cut it.
const LONG: f64 = 13.0;

/// A syllable, or one more note of the one before.
#[derive(Clone, Debug, PartialEq)]
pub struct Syllable {
    /// Seconds from the start of the phrase.
    pub at: f64,
    pub len: f64,
    pub pitch: u8,
    pub held: bool,
    pub vel: f32,
    pub sounds: Vec<&'static str>,
}

/// How it is sung, by the knobs of the module.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    /// 0 soft and with air, 1 as usual, 2 pushed.
    pub force: u8,
    pub glide: f64,
    pub scoop: f64,
    pub human: f64,
    pub vibrato: f64,
    pub rate: f64,
    pub wait: f64,
    /// How much the strength of each note counts.
    pub vel: f64,
    /// How torn it is: first the throat, and then more and more of a scream.
    pub rough: f64,
    /// How much of it is only air.
    pub whisper: f64,
    /// 0 sung, 1 said: the pitch goes up to each accent and falls, as who raps or shouts.
    pub talk: f64,
}

impl Default for Way {
    fn default() -> Way {
        Way { force: 1, glide: 0.06, scoop: 0.25, human: 0.4, vibrato: 0.45, rate: 5.4, wait: 0.35, vel: 0.5, rough: 0.0, whisper: 0.0, talk: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Phrase {
    pub key: u64,
    /// Seconds from the start of its clip, and how many it lasts.
    pub start: f64,
    pub len: f64,
    pub voice: usize,
    pub tongue: Tongue,
    /// Each time it is sung in another way.
    pub turn: usize,
    pub way: Way,
    pub notes: Vec<Syllable>,
    /// Its notes in the clip.
    pub from: Vec<usize>,
    /// For who sings it at once: when the vowel of each note starts and when it ends,
    /// in seconds of the phrase, and what the mouth does.
    pub mouths: Vec<(f64, f64, Sung)>,
}

/// The sounds as the network knows them.
fn names(mouth: &Mouth, tongue: Tongue) -> Vec<&'static str> {
    let s = mouth.sounds();
    if tongue == Tongue::Spanish {
        const ES: [(&str, u8); 28] = [("es_a", b'a'), ("es_e", b'e'), ("es_i", b'i'), ("es_o", b'o'), ("es_u", b'u'), ("es_j", b'j'), ("es_w", b'w'), ("es_p", b'p'), ("es_t", b't'), ("es_k", b'k'), ("es_b", b'b'), ("es_d", b'd'), ("es_g", b'g'), ("es_B", b'B'), ("es_D", b'D'), ("es_G", b'G'), ("es_C", b'C'), ("es_f", b'f'), ("es_s", b's'), ("es_T", b'T'), ("es_x", b'x'), ("es_m", b'm'), ("es_n", b'n'), ("es_J", b'J'), ("es_l", b'l'), ("es_Y", b'Y'), ("es_r", b'r'), ("es_R", b'R')];
        return s.iter().filter_map(|s| ES.iter().find(|e| e.1 == *s).map(|e| e.0)).collect();
    }
    let mut all = Vec::new();
    for (i, x) in s.iter().enumerate() {
        let glides = s.get(i + 1).is_some_and(|n| b";:".contains(n));
        all.push(match (x, glides) {
            (b';' | b':', _) => continue,
            (b'A', _) => "en_AY1",
            (b'Q', _) => "en_AW1",
            (b'O', true) => "en_OY1",
            (b'O', false) => "en_AO1",
            (b'e', _) => "en_EY1",
            (b'o', _) => "en_OW1",
            (b'a', _) => "en_AA1",
            (b'@', _) => "en_AE1",
            (b'^', _) => "en_AH1",
            (b'x', _) => "en_AH0",
            (b'E', _) => "en_EH1",
            (b'I', _) => "en_IH1",
            (b'i', _) => "en_IY1",
            (b'U', _) => "en_UH1",
            (b'u', _) => "en_UW1",
            (b'3', _) => "en_ER1",
            (b'*' | b't', _) => "en_T",
            (b'p', _) => "en_P",
            (b'b', _) => "en_B",
            (b'd', _) => "en_D",
            (b'k', _) => "en_K",
            (b'g', _) => "en_G",
            (b'C', _) => "en_CH",
            (b'J', _) => "en_JH",
            (b'T', _) => "en_TH",
            (b'D', _) => "en_DH",
            (b'S', _) => "en_SH",
            (b'Z', _) => "en_ZH",
            (b'N', _) => "en_NG",
            (b'h', _) => "en_HH",
            (b'j', _) => "en_Y",
            (b'f', _) => "en_F",
            (b'v', _) => "en_V",
            (b's', _) => "en_S",
            (b'z', _) => "en_Z",
            (b'm', _) => "en_M",
            (b'n', _) => "en_N",
            (b'l', _) => "en_L",
            (b'r', _) => "en_R",
            (b'w', _) => "en_W",
            _ => continue,
        });
    }
    all
}

pub fn is_vowel(sound: &str) -> bool {
    match sound.split_at_checked(3) {
        Some(("es_", s)) => matches!(s, "a" | "e" | "i" | "o" | "u"),
        Some((_, s)) => s.ends_with(|c: char| c.is_ascii_digit()),
        None => false,
    }
}

/// Seconds that a singer takes for a consonant, to have the vowel in time.
pub fn long(sound: &str) -> f64 {
    if let Some(s) = sound.strip_prefix("es_") {
        // measured in 1390 sentences, and a little more, as who sings does
        return match s {
            "C" | "x" | "T" | "f" | "s" => 0.13,
            "R" | "J" => 0.115,
            "m" => 0.09,
            "b" | "d" | "B" | "r" | "D" => 0.055,
            _ => 0.075,
        };
    }
    match &sound[3..] {
        "S" | "SH" | "CH" | "F" => 0.09,
        "TH" | "Z" | "JH" | "HH" | "R" => 0.075,
        "Y" | "W" | "D" | "B" | "G" => 0.045,
        _ => 0.06,
    }
}

/// The people that are heard at once: the first one, and those that double it.
pub fn turns(module: &Module) -> Vec<usize> {
    let get = |key: &str| module.spec().param(key).map_or(0.0, |p| module.get(p)) as usize;
    let first = get("turn").max(1);
    (0..get("singers").clamp(1, crate::modules::singer::MOST)).map(|k| first + k * 100).collect()
}

/// It is sung aside, and not as it is played.
pub fn studio(module: &Module) -> bool {
    module.kind == "singer" && module.spec().param("engine").is_some_and(|p| module.get(p) < 0.5) && crate::voice::person(voice(module))
}

fn voice(module: &Module) -> f64 {
    module.spec().param("voice").map_or(0.0, |p| module.get(p)) as f64
}

/// The phrases of a clip, for one of those who sing.
pub fn phrases(project: &Project, time: &Time, module: &Module, clip: &Clip, words: &[Sung], turn: usize) -> Vec<Phrase> {
    let Content::Notes(notes) = &clip.content else { return Vec::new() };
    let get = |key: &str| module.spec().param(key).map_or(0.0, |p| module.get(p));
    let voice = crate::voice::which(voice(module));
    // anybody can sing in both languages: it is that of the words
    let tongue = words.iter().find_map(|w| w.tongue).unwrap_or(crate::voice::tongue(voice as f64));
    let moved = (get("oct") * 12.0 + get("semi")).round() as i32;
    let swing = module.groove.swing.unwrap_or(project.swing) as f64 * 0.5;
    let base = time.seconds(clip.start as f64);
    // one at a time: of those that start together, the highest
    let mut order: Vec<usize> = (0..notes.len()).filter(|i| notes[*i].step < clip.cycle.unwrap_or(clip.len).min(clip.len)).collect();
    order.sort_by(|a, b| notes[*a].step.total_cmp(&notes[*b].step).then(notes[*b].pitch.cmp(&notes[*a].pitch)));
    order.dedup_by(|b, a| notes[*b].step - notes[*a].step < 0.05);
    let place = |step: f64| {
        let at = clip.start as f64 + step;
        time.seconds(at + if (at + 1e-3).floor().rem_euclid(2.0) == 1.0 { swing } else { 0.0 } + module.groove.late as f64) - base
    };
    struct Said {
        which: usize,
        at: f64,
        end: f64,
        pitch: u8,
        held: bool,
        vel: f32,
        sounds: Vec<&'static str>,
        mouth: (f64, f64, Sung),
    }
    let mut all: Vec<Said> = Vec::new();
    for (k, &i) in order.iter().enumerate() {
        let n: &Note = &notes[i];
        let sung = words.get(i).copied().unwrap_or_default();
        let mouth = if tongue == Tongue::Spanish { sung.spanish } else { sung.english };
        let at = place(n.step as f64);
        let mut end = place(n.step as f64 + n.len as f64);
        if let Some(next) = order.get(k + 1) {
            let next = place(notes[*next].step as f64);
            // a hole that nobody would leave is not one
            end = if next - end < 0.12 { next } else { end };
        }
        let mut sounds = names(&mouth, tongue);
        let mut held = false;
        if sounds.is_empty() && (mouth.holds() || !words.iter().any(|w| *w != Sung::default())) {
            // more of the vowel before, whose end comes with it
            if let Some(last) = all.last_mut().filter(|_| mouth.holds()) {
                if let Some(v) = last.sounds.iter().position(|s| is_vowel(s)) {
                    sounds = last.sounds[v..].to_vec();
                    // after a rest the vowel is said again
                    held = at - last.end < 0.05;
                    if held {
                        last.sounds.truncate(v + 1);
                    }
                }
            }
        }
        if sounds.is_empty() {
            sounds = match (get("vowel") as usize, tongue) {
                (0, Tongue::Spanish) => vec!["es_a"],
                (1, Tongue::Spanish) => vec!["es_e"],
                (2, Tongue::Spanish) => vec!["es_i"],
                (3, Tongue::Spanish) => vec!["es_o"],
                (4, Tongue::Spanish) => vec!["es_u"],
                (5, Tongue::Spanish) => vec!["es_l", "es_a"],
                (6, Tongue::Spanish) => vec!["es_n", "es_a"],
                (0, _) => vec!["en_AA1"],
                (1, _) => vec!["en_EH1"],
                (2, _) => vec!["en_IY1"],
                (3, _) => vec!["en_OW1"],
                (4, _) => vec!["en_UW1"],
                (5, _) => vec!["en_L", "en_AA1"],
                (6, _) => vec!["en_N", "en_AA1"],
                (_, Tongue::Spanish) => vec!["es_m"],
                _ => vec!["en_M"],
            };
        }
        all.push(Said { which: i, at, end: end.max(at + 0.06), pitch: (n.pitch as i32 + moved).clamp(24, 96) as u8, held, vel: n.vel, sounds, mouth: (at, end.max(at + 0.06), sung) });
    }
    // what is said before the vowel takes its time from the note before
    for k in 0..all.len() {
        if all[k].held {
            continue;
        }
        let lead = all[k].sounds.iter().take_while(|s| !is_vowel(s)).map(|s| long(s)).sum::<f64>().min(0.24);
        let lead = if k > 0 { lead.min((all[k].at - all[k - 1].at) * 0.4) } else { lead };
        all[k].at -= lead;
        if k > 0 {
            all[k - 1].end = all[k - 1].end.min(all[k].at);
        }
    }
    let step_of = |i: usize| notes[i].step;
    let mut cuts = vec![0];
    for k in 1..all.len() {
        let from = *cuts.last().expect("it has the first one");
        if all[k].at - all[k - 1].end >= REST {
            cuts.push(k);
        } else if all[k].end - all[from].at > LONG {
            let rest = |k: usize| all[k].at - all[k - 1].end;
            // where there is most air, and better late than soon
            let best = (from + 1..=k).filter(|k| !all[*k].held).max_by(|a, b| (rest(*a) + *a as f64 * 1e-6).total_cmp(&(rest(*b) + *b as f64 * 1e-6)));
            cuts.extend(best);
        }
    }
    cuts.push(all.len());
    cuts.windows(2).filter(|w| w[1] > w[0]).map(|w| {
        let part = &all[w[0]..w[1]];
        let start = part[0].at - BEFORE;
        let notes: Vec<Syllable> = part.iter().map(|s| Syllable { at: s.at - start, len: s.end - s.at, pitch: s.pitch, held: s.held, vel: s.vel, sounds: s.sounds.clone() }).collect();
        let len = part[part.len() - 1].end - start + AFTER;
        // what is written softer is sung softer, and not only with less level
        let all: f64 = notes.iter().map(|n| n.len).sum();
        let strong = notes.iter().map(|n| n.vel as f64 * n.len).sum::<f64>() / all.max(1e-9);
        // these can change along the song, and each phrase is sung as they are when it starts
        let moment = clip.start + step_of(part[0].which);
        let now = |key: &str| module.spec().param(key).map_or(0.0, |p| module.at(p, moment));
        let force = now("force") as f64 + (strong - 0.8) * get("vel") as f64;
        let fine = |key: &str| (now(key) as f64 * 1000.0).round() / 1000.0;
        let way = Way { force: if force < 0.4 { 0 } else if force < 0.65 { 1 } else { 2 }, glide: fine("glide"), scoop: fine("scoop"), human: fine("human"), vibrato: fine("vibrato"), rate: fine("rate"), wait: fine("wait"), vel: fine("vel"), rough: fine("rough"), whisper: fine("whisper"), talk: fine("talk") };
        let mut key = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |x: u64| x.to_le_bytes().iter().for_each(|b| key = (key ^ *b as u64).wrapping_mul(0x100_0000_01b3));
        [EDITION, voice as u64, turn as u64].into_iter().for_each(&mut eat);
        [way.force as f64, way.glide, way.scoop, way.human, way.vibrato, way.rate, way.wait, way.vel].into_iter().for_each(|x| eat((x * 1000.0).round() as u64));
        // what has none of these was sung before they were here, and is the same
        if way.rough + way.whisper + way.talk > 0.0 {
            [way.rough, way.whisper, way.talk].into_iter().for_each(|x| eat(1_000_000 + (x * 1000.0).round() as u64));
        }
        for n in &notes {
            eat((n.vel * 100.0).round() as u64);
            // a millisecond more or less is the same
            [(n.at * 500.0).round() as u64, (n.len * 500.0).round() as u64, n.pitch as u64, n.held as u64].into_iter().for_each(&mut eat);
            n.sounds.iter().flat_map(|s| s.bytes()).for_each(|b| eat(b as u64));
        }
        Phrase { key, start, len, voice, tongue, turn, way, notes, from: part.iter().map(|s| s.which).collect(), mouths: part.iter().map(|s| (s.mouth.0 - start, s.mouth.1 - start, s.mouth.2)).collect() }
    }).collect()
}

/// All that has to be sung in a song.
pub fn all(project: &Project) -> Vec<Phrase> {
    let time = project.time();
    let heard = project.heard();
    let mut all: Vec<Phrase> = Vec::new();
    for module in heard.modules.iter().filter(|m| studio(m)) {
        for turn in turns(module) {
            for clip in module.clips.iter().filter(|c| !c.mute) {
                let Content::Notes(notes) = &clip.content else { continue };
                all.extend(phrases(&heard, &time, module, clip, &crate::engine::words(notes), turn));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    all.retain(|p| seen.insert(p.key));
    all
}

/// Something changed that makes a singer sing another thing, or in another time.
pub fn moved(a: &Project, b: &Project) -> bool {
    let other = |a: &Module, b: &Module| ["engine", "voice", "vowel", "oct", "semi", "turn", "singers", "force", "glide", "scoop", "human", "vibrato", "rate", "wait", "vel", "rough", "whisper", "talk"].iter().any(|k| a.params.get(*k) != b.params.get(*k));
    a.modules.iter().zip(&b.modules).any(|(x, y)| x.kind == "singer" && (other(x, y) || (studio(x) && (a.tempo, a.swing, &a.tempos) != (b.tempo, b.swing, &b.tempos))))
}

fn kept() -> &'static RwLock<HashMap<u64, Arc<Take>>> {
    static KEPT: std::sync::OnceLock<RwLock<HashMap<u64, Arc<Take>>>> = std::sync::OnceLock::new();
    KEPT.get_or_init(Default::default)
}

/// The sound of a phrase, if somebody sang it: now, or for the songs that come with
/// the program.
pub fn get(key: u64) -> Option<Arc<Take>> {
    if let Some(take) = kept().read().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Some(take.clone());
    }
    let take = Arc::new(crate::sounds::read(&crate::library::file(&format!("sung/{key:016x}.flac"))?).ok()?);
    put(key, take.clone());
    Some(take)
}

pub fn put(key: u64, take: Arc<Take>) {
    kept().write().unwrap_or_else(|e| e.into_inner()).insert(key, take);
}

fn drawn() -> &'static RwLock<HashMap<u64, Arc<Take>>> {
    static DRAWN: std::sync::OnceLock<RwLock<HashMap<u64, Arc<Take>>>> = std::sync::OnceLock::new();
    DRAWN.get_or_init(Default::default)
}

/// A phrase by the live engine, for while nobody sang it. As it knows what comes, its
/// consonants have the time that they need.
pub fn sketch(key: u64) -> Option<Arc<Take>> {
    drawn().read().unwrap_or_else(|e| e.into_inner()).get(&key).cloned()
}

/// Makes the sketch of a phrase, if there is none. It takes some tenths of a second.
pub fn draw(p: &Phrase) {
    if sketch(p.key).is_some() {
        return;
    }
    let take = Arc::new(crate::engine::sketch(p));
    let mut all = drawn().write().unwrap_or_else(|e| e.into_inner());
    // they are large, and are made again in no time
    if all.len() >= 300 {
        all.clear();
    }
    all.insert(p.key, take);
}

/// How many phrases there are, and how many are sung.
pub fn done(project: &Project) -> (usize, usize) {
    let all = all(project);
    (all.len(), all.iter().filter(|p| get(p.key).is_some()).count())
}

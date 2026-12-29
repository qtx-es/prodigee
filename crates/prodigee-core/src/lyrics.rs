//! Words for the instruments that sing: how a text is cut in syllables, one for
//! each note, and what the mouth does in each of them. The Spanish is that of
//! Spain, and is read with rules; the English is that of the United States, and
//! comes from a list of words.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The syllable of a note. It has room for any of them, and it is copied as a
/// number: the audio thread takes it with the note. If its word goes on in the
/// next note it ends in `-`; a `-` alone is the same vowel in another note.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Word {
    len: u8,
    text: [u8; Word::ROOM],
}

impl Word {
    pub const ROOM: usize = 15;
    pub const HOLD: Word = Word { len: 1, text: [b'-', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] };

    /// What does not fit is left out.
    pub fn new(text: &str) -> Word {
        let mut word = Word::default();
        for c in text.trim().chars().filter(|c| !c.is_whitespace() && !c.is_control()) {
            let at = word.len as usize;
            if at + c.len_utf8() > Word::ROOM {
                break;
            }
            c.encode_utf8(&mut word.text[at..]);
            word.len += c.len_utf8() as u8;
        }
        word
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.text[..self.len as usize]).unwrap_or("")
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn holds(&self) -> bool {
        *self == Word::HOLD
    }

    /// Its word goes on in the next note.
    pub fn goes_on(&self) -> bool {
        self.len > 1 && self.as_str().ends_with('-')
    }
}

impl std::fmt::Debug for Word {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

impl Serialize for Word {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Word {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Word::new(&String::deserialize(d)?))
    }
}

fn vowel(c: char) -> bool {
    "aeiouáéíóúü".contains(c)
}

fn strong(c: char) -> bool {
    "aeoáéóíú".contains(c)
}

/// The syllables of a word, as they are taught at school.
fn cut(word: &str) -> Vec<String> {
    let c: Vec<char> = word.chars().collect();
    let low: Vec<char> = word.to_lowercase().chars().collect();
    if low.len() != c.len() {
        return vec![word.into()];
    }
    // the u of que and gui does not sound; a y with no vowel after it is one
    let mute = |i: usize| low[i] == 'u' && i > 0 && (low[i - 1] == 'q' || low[i - 1] == 'g') && low.get(i + 1).is_some_and(|n| "eiéí".contains(*n));
    let sounds = |i: usize| (vowel(low[i]) && !mute(i)) || (low[i] == 'y' && !low.get(i + 1).is_some_and(|n| vowel(*n)));
    let mut hearts: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if !sounds(i) {
            i += 1;
            continue;
        }
        let from = i;
        // two that are strong are two syllables; a weak one leans on its neighbour
        let mut heavy = strong(low[i]);
        while i + 1 < c.len() && sounds(i + 1) && !(heavy && strong(low[i + 1])) {
            i += 1;
            heavy |= strong(low[i]);
        }
        i += 1;
        hearts.push((from, i));
    }
    let mut starts = vec![0];
    for pair in hearts.windows(2) {
        let (from, to) = (pair[0].1, pair[1].0);
        let between: String = low[from..to].iter().collect();
        let n = to - from;
        // what can start a syllable stays together
        let last = |k: usize| low[to - k..to].iter().collect::<String>();
        let two = n >= 2 && (["ch", "ll", "rr", "qu", "gu"].contains(&last(2).as_str()) || ("pbfckgtd".contains(low[to - 2]) && (low[to - 1] == 'r' || (low[to - 1] == 'l' && !"td".contains(low[to - 2])))));
        let keep = if n == 0 { 0 } else if two { 2 } else { 1 };
        // an h in the middle goes with what follows
        let _ = between;
        starts.push(to - keep);
    }
    starts.push(c.len());
    starts.windows(2).map(|w| c[w[0]..w[1]].iter().collect()).collect()
}

/// A text as the syllables of its notes. What is already cut with `-` stays as
/// it is, `-` alone holds the one before, and `~` joins two words in one note.
pub fn syllables(text: &str, tongue: Tongue) -> Vec<Word> {
    let cut = |word: &str| if tongue == Tongue::English { cut_english(word) } else { cut(word) };
    let mut all = Vec::new();
    for word in text.split_whitespace() {
        // a note that says nothing
        if word == "·" {
            all.push(Word::default());
            continue;
        }
        let clean: String = word.chars().map(|c| if c == '’' { '\'' } else { c }).filter(|c| c.is_alphabetic() || "-~_'".contains(*c)).collect();
        if clean.is_empty() {
            continue;
        }
        if clean.chars().all(|c| c == '-' || c == '_') {
            all.extend(clean.chars().map(|_| Word::HOLD));
            continue;
        }
        let parts: Vec<String> = if clean.contains('-') {
            let open = clean.ends_with('-');
            let mut parts: Vec<String> = clean.split('-').filter(|p| !p.is_empty()).map(String::from).collect();
            if open && let Some(last) = parts.last_mut() {
                last.push('-');
            }
            parts
        } else if clean.contains('~') {
            // the last syllable of one and the first of the next are the same
            let mut parts: Vec<String> = Vec::new();
            for word in clean.split('~').filter(|w| !w.is_empty()) {
                let mut new = cut(word).into_iter();
                let first = new.next().unwrap_or_default();
                match parts.last_mut() {
                    Some(last) => *last = format!("{last}~{first}"),
                    None => parts.push(first),
                }
                parts.extend(new);
            }
            parts
        } else {
            cut(&clean)
        };
        let n = parts.len();
        all.extend(parts.into_iter().enumerate().map(|(i, p)| Word::new(&if i + 1 < n { format!("{p}-") } else { p })));
    }
    all
}

/// The words of some notes, in order, as a text that `syllables` understands.
pub fn text(words: impl Iterator<Item = Word>) -> String {
    let mut out = String::new();
    for w in words {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(if w.is_empty() { "·" } else { w.as_str() });
    }
    out
}

/// The sounds of the voices, in the order of their files. `_` is silence; `B`,
/// `D` and `G` are the soft ones between vowels, `C` is ch, `J` is ñ, `Y` is y,
/// `T` is z, `r` is that of caro and `R` that of carro.
pub const SOUNDS: &[u8; 29] = b"_aeioujwptkbdgBDGCfsTxmnJlYrR";

pub fn is_vowel(sound: u8) -> bool {
    b"aeiou".contains(&sound)
}

/// What the mouth does in a syllable.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Mouth {
    sounds: [u8; 14],
    len: usize,
    /// The vowel that lasts.
    pub heart: usize,
    /// It is the one before in another note.
    held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tongue {
    Spanish,
    English,
}

/// The same syllable for the singers of each language: which one it is can change
/// while it sings.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Sung {
    pub spanish: Mouth,
    pub english: Mouth,
    /// The language of what is written, if it can be told: the other one is then
    /// the same sounds in the mouth of somebody from there.
    pub tongue: Option<Tongue>,
}

/// The language of a text, by its small words and by how it is spelled. `None` if
/// it could be any of them, as `la la la`.
pub fn guess<'a>(text: impl Iterator<Item = &'a str>) -> Option<Tongue> {
    const SPANISH: &str = " el los las un una unos unas de del al que y o en con por para sin sobre se te le les lo su sus tu tus mi mis yo ti si ya nada nadie todo toda soy eres es son está estoy muy más pero como cuando donde quien porque hay ven voy vas va van luz voz noche amor vez dos tres ser hoy ayer ella ellos nos ni aire miel sol mar fue era quiero ";
    const ENGLISH: &str = " the a an and or of to in on at by for from with my your his her its our their you we they he she it i is are was were be been am do does did have has had will would can could not no this that these those there here when where what who how why all up down out if but so as me us them let get got go goes come stay hold one two three never ever over under still just like love night light time day ";
    let (mut spanish, mut english) = (0.0, 0.0);
    let mut whole = String::new();
    for part in text {
        whole.push_str(&part.to_lowercase());
        if whole.len() > 1 && whole.ends_with('-') {
            whole.pop();
            continue;
        }
        for word in whole.split('~') {
            let word: String = word.chars().map(|c| if c == '’' { '\'' } else { c }).filter(|c| c.is_alphabetic() || *c == '\'').collect();
            if word.is_empty() {
                continue;
            }
            let any = |all: &[&str]| all.iter().any(|x| word.contains(x));
            let ends = |all: &[&str]| all.iter().any(|x| word.len() > x.len() + 1 && word.ends_with(x));
            let small = format!(" {word} ");
            spanish += if SPANISH.contains(&small) { 2.0 } else { 0.0 } + if any(&["á", "é", "í", "ó", "ú", "ñ", "ü"]) { 4.0 } else { 0.0 } + if ends(&["a", "o", "as", "os", "ar", "ir"]) { 1.0 } else { 0.0 };
            english += if ENGLISH.contains(&small) { 2.0 } else { 0.0 } + if any(&["th", "sh", "wh", "gh", "ck", "w", "k", "oo", "ee", "ou", "'"]) { 2.0 } else { 0.0 } + if ends(&["y", "ing", "ed", "t", "ll", "ss", "m", "p", "g", "f", "c", "ve", "me"]) { 1.0 } else { 0.0 };
        }
        whole.clear();
    }
    // when in doubt it is that of who sings
    if spanish > english * 1.3 + 0.5 { Some(Tongue::Spanish) } else if english > spanish * 1.3 + 0.5 { Some(Tongue::English) } else { None }
}

impl Mouth {
    pub fn sounds(&self) -> &[u8] {
        &self.sounds[..self.len]
    }

    /// Nobody wrote anything in its note.
    pub fn is_empty(&self) -> bool {
        self.len == 0 && !self.held
    }

    pub fn holds(&self) -> bool {
        self.held
    }

    /// Only a vowel, or `m` and the others that can be held.
    pub fn of(sounds: &[u8]) -> Mouth {
        let mut mouth = Mouth::default();
        sounds.iter().for_each(|s| mouth.push(*s));
        mouth.heart = sounds.iter().position(|s| is_vowel(*s)).unwrap_or(0);
        mouth
    }

    /// The same, with the sounds of another language that are nearest.
    fn abroad(&self, to: Tongue) -> Mouth {
        let mut mouth = Mouth { held: self.held, ..Mouth::default() };
        for (i, s) in self.sounds().iter().enumerate() {
            let next = self.sounds().get(i + 1).copied().unwrap_or(b'_');
            let last = if i > 0 { self.sounds[i - 1] } else { b'_' };
            if i == self.heart {
                mouth.heart = mouth.len.min(mouth.sounds.len() - 1);
            }
            let same = [*s];
            let sounds: &[u8] = match (to, *s) {
                (Tongue::English, b'a') if next == b'j' => b"A",
                (Tongue::English, b'a') if next == b'w' => b"Q",
                (Tongue::English, b'e') if next != b'j' => b"E",
                (Tongue::English, b'o') => b"O",
                (Tongue::English, b'j') if is_vowel(last) => b";",
                (Tongue::English, b'w') if last == b'a' => b":",
                (Tongue::English, b'B') => b"b",
                (Tongue::English, b'G') => b"g",
                (Tongue::English, b'x') => b"h",
                (Tongue::English, b'J') => b"nj",
                (Tongue::English, b'Y') => b"j",
                (Tongue::English, b'r') => b"*",
                (Tongue::English, b'R') => b"r",
                (Tongue::Spanish, b'@' | b'^' | b'A' | b'Q') => b"a",
                (Tongue::Spanish, b'x' | b'E') => b"e",
                (Tongue::Spanish, b'I') => b"i",
                (Tongue::Spanish, b'O') => b"o",
                (Tongue::Spanish, b'U') => b"u",
                (Tongue::Spanish, b'3') => b"er",
                (Tongue::Spanish, b';') => b"j",
                (Tongue::Spanish, b':') => b"w",
                (Tongue::Spanish, b'*') => b"r",
                (Tongue::Spanish, b'j') => if last == b'_' { b"Y" } else { b"j" },
                (Tongue::Spanish, b'J' | b'Z') => b"Y",
                (Tongue::Spanish, b'S' | b'z') => b"s",
                (Tongue::Spanish, b'N') => b"n",
                (Tongue::Spanish, b'h') => b"x",
                (Tongue::Spanish, b'v') => b"B",
                _ => &same,
            };
            sounds.iter().for_each(|s| mouth.push(*s));
        }
        mouth.heart = mouth.heart.min(mouth.len.saturating_sub(1));
        mouth
    }

    fn push(&mut self, sound: u8) {
        if self.len < self.sounds.len() {
            self.sounds[self.len] = sound;
            self.len += 1;
        }
    }

    /// It does not allocate: the audio thread asks for it. `before` is the last
    /// sound of the note before, `_` if there was silence, and `inside` says that
    /// its word goes on in this one.
    pub fn read(word: Word, before: u8, inside: bool) -> Mouth {
        let mut c = ['\0'; Word::ROOM + 2];
        let mut n = 0;
        for x in word.as_str().chars() {
            for x in x.to_lowercase() {
                if n < Word::ROOM {
                    c[n] = x;
                    n += 1;
                }
            }
        }
        let mut mouth = Mouth::default();
        let mut best = 0;
        let mut starts = !inside;
        let mut i = 0;
        while i < n {
            let (x, next, after) = (c[i], c[i + 1], if i + 2 < c.len() { c[i + 2] } else { '\0' });
            let last = if mouth.len > 0 { mouth.sounds[mouth.len - 1] } else { before };
            let hard = matches!(last, b'_' | b'm' | b'n' | b'J');
            let front = |c: char| "eiéí".contains(c) && c != '\0';
            let mut used = 1;
            let old = mouth.len;
            match x {
                'a' | 'á' => mouth.push(b'a'),
                'e' | 'é' => mouth.push(b'e'),
                'o' | 'ó' => mouth.push(b'o'),
                'í' => mouth.push(b'i'),
                'ú' => mouth.push(b'u'),
                'i' | 'u' | 'ü' | 'y' if x != 'y' || !vowel(next) => {
                    // next to another vowel they are only the way there
                    let (full, glide) = if x == 'i' || x == 'y' { (b'i', b'j') } else { (b'u', b'w') };
                    let leans = vowel(next) || (mouth.len > 0 && is_vowel(last));
                    mouth.push(if leans { glide } else { full });
                }
                'b' | 'v' => mouth.push(if hard { b'b' } else { b'B' }),
                'd' => mouth.push(if hard || last == b'l' { b'd' } else { b'D' }),
                'g' if front(next) => mouth.push(b'x'),
                'g' => {
                    mouth.push(if hard { b'g' } else { b'G' });
                    if next == 'u' && front(after) {
                        used = 2;
                    }
                }
                'q' => {
                    mouth.push(b'k');
                    if next == 'u' {
                        used = 2;
                    }
                }
                'c' if next == 'h' => {
                    mouth.push(b'C');
                    used = 2;
                }
                'c' if front(next) => mouth.push(b'T'),
                'c' | 'k' => mouth.push(b'k'),
                'z' | 'ç' => mouth.push(b'T'),
                's' => mouth.push(b's'),
                'x' if mouth.len == 0 && starts => mouth.push(b's'),
                'x' => {
                    mouth.push(b'k');
                    mouth.push(b's');
                }
                'j' => mouth.push(b'x'),
                'l' if next == 'l' => {
                    mouth.push(b'Y');
                    used = 2;
                }
                'l' => mouth.push(b'l'),
                'y' => mouth.push(b'Y'),
                'ñ' => mouth.push(b'J'),
                'n' if "pbvm".contains(next) && next != '\0' => mouth.push(b'm'),
                'n' => mouth.push(b'n'),
                'r' if next == 'r' => {
                    mouth.push(b'R');
                    used = 2;
                }
                'r' if mouth.len == 0 && (starts || matches!(before, b'n' | b'l' | b's')) => mouth.push(b'R'),
                'r' => mouth.push(b'r'),
                'p' | 't' | 'f' | 'm' => mouth.push(x as u8),
                'w' => mouth.push(b'w'),
                '~' => starts = true,
                _ => {}
            }
            // the one with an accent, or the one that is most open
            if mouth.len > old {
                let weight = match x { 'á' | 'é' | 'í' | 'ó' | 'ú' => 9, 'a' => 5, 'o' => 4, 'e' => 3, 'i' | 'u' | 'ü' | 'y' if is_vowel(mouth.sounds[old]) => 2, _ => 0 };
                if weight > best {
                    (best, mouth.heart) = (weight, old);
                }
                if x != '~' {
                    starts = false;
                }
            }
            i += used;
        }
        // the ones that have no other vowel: muy, viuda
        if best == 0 {
            if let Some(at) = mouth.sounds().iter().rposition(|s| matches!(s, b'j' | b'w')) {
                mouth.sounds[at] = if mouth.sounds[at] == b'j' { b'i' } else { b'u' };
                mouth.heart = at;
            } else {
                // m, s: it lasts itself
                mouth.heart = mouth.len.saturating_sub(1);
            }
        }
        // two that are the same are one
        let mut k = 1;
        while k < mouth.len {
            if mouth.sounds[k] == mouth.sounds[k - 1] {
                mouth.sounds.copy_within(k + 1.., k);
                mouth.len -= 1;
                if mouth.heart >= k {
                    mouth.heart -= 1;
                }
            } else {
                k += 1;
            }
        }
        mouth
    }
}

/// How the words of English sound, with the letters of the voices.
fn heard() -> &'static HashMap<Box<str>, Box<str>> {
    static WORDS: OnceLock<HashMap<Box<str>, Box<str>>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let text = crate::library::file("voices/en.words").and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
        text.lines().filter_map(|l| l.split_once('\t')).map(|(w, s)| (w.into(), s.into())).collect()
    })
}

fn english_vowel(sound: u8) -> bool {
    b"a@^xEeIiOoUuAQ3".contains(&sound)
}

/// The sounds of a word. One that is not in the list is read as it is written.
fn say(word: &str) -> Vec<u8> {
    let word = word.trim_matches('\'');
    let known = |w: &str| heard().get(w).map(|s| s.as_bytes().to_vec());
    if let Some(sounds) = known(word) {
        return sounds;
    }
    for (end, more) in [("'s", "z"), ("s", "z"), ("in'", "In"), ("ing", "IN"), ("ed", "d"), ("er", "3"), ("ly", "li")] {
        if let Some(mut sounds) = word.strip_suffix(end).and_then(|w| known(w).or_else(|| known(&format!("{w}e")))) {
            sounds.extend(more.bytes());
            return sounds;
        }
    }
    const RULES: [(&str, &str); 54] = [
        ("tion", "Sxn"), ("igh", "A;"), ("ough", "o:"), ("sh", "S"), ("ch", "C"), ("th", "T"), ("ph", "f"), ("ck", "k"), ("ng", "N"), ("qu", "kw"), ("wh", "w"), ("ee", "i"), ("ea", "i"), ("oo", "u"), ("ou", "Q:"), ("ow", "o:"), ("oa", "o:"),
        ("ai", "e;"), ("ay", "e;"), ("oi", "O;"), ("oy", "O;"), ("er", "3"), ("ir", "3"), ("ur", "3"), ("ar", "ar"), ("or", "Or"), ("ll", "l"), ("ss", "s"), ("tt", "t"), ("a", "@"), ("e", "E"), ("i", "I"), ("o", "a"), ("u", "^"), ("y", "i"), ("b", "b"), ("c", "k"),
        ("d", "d"), ("f", "f"), ("g", "g"), ("h", "h"), ("j", "J"), ("k", "k"), ("l", "l"), ("m", "m"), ("n", "n"), ("p", "p"), ("r", "r"), ("s", "s"), ("t", "t"), ("v", "v"), ("w", "w"), ("x", "ks"), ("z", "z"),
    ];
    let mut left = word;
    let mut sounds = Vec::new();
    while !left.is_empty() {
        // the last e does not sound, if there was another vowel
        if left == "e" && sounds.iter().any(|s| english_vowel(*s)) {
            break;
        }
        match RULES.iter().find_map(|(from, to)| left.strip_prefix(from).map(|rest| (rest, to))) {
            Some((rest, to)) => {
                sounds.extend(to.bytes());
                left = rest;
            }
            None => left = left.chars().next().map_or("", |c| &left[c.len_utf8()..]),
        }
    }
    sounds
}

/// The sounds of a word in its syllables: what can start one goes with the vowel
/// that comes after.
fn parts(sounds: &[u8]) -> Vec<Vec<u8>> {
    let hearts: Vec<usize> = (0..sounds.len()).filter(|i| english_vowel(sounds[*i])).collect();
    let mut starts = vec![0];
    for pair in hearts.windows(2) {
        // the way out of a diphthong is of the one before
        let from = pair[0] + 1 + sounds[pair[0] + 1..pair[1]].iter().take_while(|s| b";:".contains(s)).count();
        let between = &sounds[from..pair[1]];
        let starts_one = |s: &[u8]| match s {
            [] | [_] => s != b"N",
            [a, b] => (b"ptkbdgfTS".contains(a) && *b == b'r') || (b"pkbgfs".contains(a) && *b == b'l') || (*a == b's' && b"ptkmnw".contains(b)) || (b"tkdgT".contains(a) && *b == b'w') || (b"pbkmfhv".contains(a) && *b == b'j'),
            [b's', b, c] => b"ptk".contains(b) && b"rlwj".contains(c),
            _ => false,
        };
        let keep = (0..=between.len()).find(|k| starts_one(&between[*k..])).unwrap_or(between.len());
        starts.push(from + keep);
    }
    starts.push(sounds.len());
    starts.windows(2).map(|w| sounds[w[0]..w[1]].to_vec()).collect()
}

/// The letters of a word in as many parts as it has when it is said.
fn cut_english(word: &str) -> Vec<String> {
    let c: Vec<char> = word.chars().collect();
    let low: Vec<char> = c.iter().map(|c| c.to_ascii_lowercase()).collect();
    let n = parts(&say(&word.to_lowercase())).len().max(1);
    let vowel = |i: usize| "aeiouy".contains(low[i]) && !(i == 0 && low[i] == 'y');
    let mut hearts: Vec<(usize, usize)> = Vec::new();
    for i in 0..c.len() {
        match hearts.last_mut() {
            _ if !vowel(i) => {}
            Some(last) if last.1 == i => last.1 = i + 1,
            _ => hearts.push((i, i + 1)),
        }
    }
    while hearts.len() > n {
        // an e that does not sound: the last one, or that of -ed and -es
        let mute = (1..hearts.len()).rev().find(|k| hearts[*k].1 - hearts[*k].0 == 1 && low[hearts[*k].0] == 'e').unwrap_or(hearts.len() - 1);
        hearts.remove(mute);
    }
    while hearts.len() < n {
        let Some(k) = (0..hearts.len()).filter(|k| hearts[*k].1 - hearts[*k].0 > 1).max_by_key(|k| hearts[*k].1 - hearts[*k].0) else { break };
        let (a, b) = hearts[k];
        hearts[k].1 = a + (b - a) / 2;
        hearts.insert(k + 1, (a + (b - a) / 2, b));
    }
    let mut cuts = vec![0];
    for pair in hearts.windows(2) {
        let (from, to) = (pair[0].1, pair[1].0);
        let two = to - from >= 2 && ["ch", "sh", "th", "ph", "wh", "qu"].contains(&low[to - 2..to].iter().collect::<String>().as_str());
        cuts.push(to - (to - from).min(if two { 2 } else { 1 }));
    }
    cuts.push(c.len());
    cuts.windows(2).map(|w| c[w[0]..w[1]].iter().collect()).collect()
}

/// What the mouth does in each of some notes that are sung one after another.
/// Each one is its syllable, and whether there is silence before it.
pub fn read(words: &[(Word, bool)]) -> Vec<Sung> {
    let mut all = vec![Sung::default(); words.len()];
    // in Spanish it is enough to look at the one before
    let (mut last, mut inside) = (b'_', false);
    for (sung, (word, alone)) in all.iter_mut().zip(words) {
        if *alone {
            last = b'_';
        }
        if word.holds() {
            sung.spanish.held = true;
            sung.english.held = true;
            continue;
        }
        if !word.is_empty() {
            sung.spanish = Mouth::read(*word, last, inside);
            last = sung.spanish.sounds().last().copied().unwrap_or(b'_');
        }
        inside = word.goes_on();
    }
    // in English a word is only known when it is whole
    let mut from = 0;
    while from < words.len() {
        let mut notes = Vec::new();
        let mut whole = String::new();
        let mut i = from;
        while i < words.len() {
            let word = words[i].0;
            i += 1;
            if word.holds() && !notes.is_empty() {
                continue;
            }
            if word.is_empty() || word.holds() {
                break;
            }
            notes.push(i - 1);
            whole.push_str(word.as_str().trim_end_matches('-'));
            if !word.goes_on() {
                break;
            }
        }
        from = i;
        let sounds: Vec<u8> = whole.to_lowercase().split('~').filter(|w| !w.is_empty()).flat_map(say).collect();
        let mut parts = parts(&sounds);
        // more than notes: the last ones go together
        while parts.len() > notes.len() && parts.len() > 1 {
            let end = parts.pop().unwrap_or_default();
            if let Some(last) = parts.last_mut() {
                last.extend(end);
            }
        }
        for (k, note) in notes.into_iter().enumerate() {
            match parts.get(k) {
                Some(sounds) if !sounds.is_empty() => {
                    let mut mouth = Mouth::of(sounds);
                    mouth.heart = sounds.iter().position(|s| english_vowel(*s)).unwrap_or(sounds.len() - 1).min(mouth.len - 1);
                    all[note].english = mouth;
                }
                _ => all[note].english.held = true,
            }
        }
    }
    let tongue = guess(words.iter().map(|w| w.0.as_str()));
    for sung in &mut all {
        sung.tongue = tongue;
        match tongue {
            Some(Tongue::Spanish) => sung.english = sung.spanish.abroad(Tongue::English),
            Some(Tongue::English) => sung.spanish = sung.english.abroad(Tongue::Spanish),
            None => {}
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_cut_where_they_should() {
        for (word, parts) in [("corazón", "co ra zón"), ("sangre", "san gre"), ("lluvia", "llu via"), ("ciudad", "ciu dad"), ("queremos", "que re mos"), ("aire", "ai re"), ("océano", "o cé a no"), ("día", "dí a"), ("noche", "no che"), ("transporte", "trans por te"), ("perro", "pe rro"), ("guitarra", "gui ta rra"), ("agua", "a gua"), ("atlas", "at las"), ("yo", "yo"), ("muy", "muy"), ("ahora", "a ho ra"), ("instante", "ins tan te"), ("nublado", "nu bla do"), ("rey", "rey")] {
            assert_eq!(cut(word).join(" "), parts);
        }
        assert_eq!(text(syllables("¿Qué~es el amor? - ven-go", Tongue::Spanish).into_iter()), "Qué~es el a- mor - ven- go");
    }

    #[test]
    fn the_language_is_that_of_the_words() {
        for (text, tongue) in [
            ("Hay~un motor en mi pecho que no me deja dormir", Some(Tongue::Spanish)), ("co- ra- zón", Some(Tongue::Spanish)), ("La calle dormida respira despacio", Some(Tongue::Spanish)), ("Ven, ven", Some(Tongue::Spanish)),
            ("Slow lightning, stay with me tonight", Some(Tongue::English)), ("Still hungry, still hungry.", Some(Tongue::English)), ("Gold in the mouth of the night", Some(Tongue::English)), ("to- night", Some(Tongue::English)), ("la la la", None), ("oh - -", None), ("", None),
        ] {
            assert_eq!(guess(text.split_whitespace()), tongue, "{text}");
        }
        // each one says what is written, with the sounds that they have
        let say = |text: &str, tongue| read(&syllables(text, tongue).into_iter().map(|w| (w, false)).collect::<Vec<_>>());
        let sounds = |m: Mouth| String::from_utf8(m.sounds().to_vec()).unwrap();
        assert_eq!(say("mi corazón", Tongue::Spanish).iter().map(|s| sounds(s.english)).collect::<Vec<_>>(), ["mi", "kO", "*a", "TOn"]);
        assert_eq!(say("the night away", Tongue::English).iter().map(|s| sounds(s.spanish)).collect::<Vec<_>>(), ["De", "najt", "e", "wej"]);
    }

    #[test]
    fn letters_become_sounds() {
        for (word, before, inside, sounds, heart) in [("co-", b'_', false, "ko", 1), ("ra-", b'o', true, "ra", 1), ("ra-", b'o', false, "Ra", 1), ("zón", b'a', true, "Ton", 1), ("que~es", b'_', false, "kes", 1), ("bue-", b'_', false, "bwe", 2), ("no", b'n', true, "no", 1),
            ("gui-", b'a', false, "Gi", 1), ("llue-", b'_', false, "Ywe", 2), ("ciu-", b'_', false, "Tju", 2), ("dad", b'u', true, "DaD", 1), ("ven", b'_', false, "ben", 1), ("ai-", b'_', false, "aj", 0), ("muy", b'_', false, "muj", 1), ("chi-", b's', false, "Ci", 1), ("la~al-", b'_', false, "lal", 1), ("mm", b'_', false, "m", 0)] {
            let m = Mouth::read(Word::new(word), before, inside);
            assert_eq!((std::str::from_utf8(m.sounds()).unwrap(), m.heart), (sounds, heart), "{word}");
        }
    }

    #[test]
    fn english_is_said_and_not_spelled() {
        let sung = |text: &str| -> Vec<String> {
            let words: Vec<_> = syllables(text, Tongue::English).into_iter().map(|w| (w, false)).collect();
            words.iter().zip(read(&words)).map(|(w, s)| format!("{}={}", w.0.as_str(), if s.english.holds() { "-" } else { std::str::from_utf8(s.english.sounds()).unwrap() })).collect()
        };
        assert_eq!(sung("beautiful").join(" "), "beau-=bju ti-=*x ful=fxl");
        assert_eq!(sung("I don't know - tonight").join(" "), "I=A; don't=do:nt know=no: -=- to-=tx night=nA;t");
        assert_eq!(sung("the ocean moved away").join(" "), "the=Dx o-=o: cean=Sxn moved=muvd a-=x way=we;");
        assert_eq!(sung("more fire").join(" "), "more=mOr fire=fA;r");
    }
}

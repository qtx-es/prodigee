//! The recorded guitar: strokes, bodies, slurs and stops of a real one, string by
//! string and fret by fret. See `tools/guitar/build.py` for how the file is made,
//! and `library/guitars/CREDITS.md` for whose it is.

use serde::Deserialize;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub const FILE: &str = "guitars/mahogany.guitar";
/// What each piece is, in the order of the table.
pub const KINDS: [&str; 15] = ["body", "stroke", "down", "up", "mute", "hammer", "pull", "slide", "stop", "pinch", "squeak", "scrape", "bend", "unbend", "pick"];
pub const BODY: usize = 0;
pub const STROKE: usize = 1;
pub const DOWN: usize = 2;
pub const UP: usize = 3;
pub const MUTE: usize = 4;
pub const HAMMER: usize = 5;
pub const PULL: usize = 6;
pub const SLIDE: usize = 7;
pub const STOP: usize = 8;
pub const PINCH: usize = 9;
pub const SQUEAK: usize = 10;
pub const SCRAPE: usize = 11;
pub const BEND: usize = 12;
pub const UNBEND: usize = 13;
/// The noise of a pick, and nothing of the string. Its mark says how strong it was: in
/// parts of ten thousand of the note that it started.
pub const PICK: usize = 14;
pub const FRETS: usize = 24;
/// Samples of each step of the envelopes.
pub const STEP: usize = 320;

#[derive(Clone, Copy)]
pub struct Clip {
    /// From 0, the low one.
    pub string: usize,
    pub fret: i32,
    pub to: i32,
    pub at: usize,
    pub len: usize,
    /// When the finger does it.
    pub mark: usize,
    pub cents: f64,
    pub peak: f64,
    /// What brings it closer to the others of its string: no hand hits that unevenly.
    pub even: f64,
    /// dB over the usual stroke of its string.
    pub force: f64,
}

#[derive(Deserialize)]
struct Head {
    rate: f64,
    pieces: Vec<[usize; 3]>,
    clips: Vec<(String, usize, i32, i32, usize, usize, usize, usize, f64)>,
}

pub struct Recorded {
    pub rate: f64,
    data: Vec<i16>,
    pub clips: Vec<Clip>,
    /// Where those of each kind, string and fret start in `order`.
    table: Vec<u32>,
    order: Vec<u16>,
    /// How strong it is all along, in steps.
    env: Vec<f32>,
}

fn place(kind: usize, string: usize, fret: usize) -> usize {
    (kind * 6 + string) * FRETS + fret
}

impl Recorded {
    pub fn read(file: &[u8]) -> Option<Recorded> {
        let n = u32::from_le_bytes(file.strip_prefix(b"PRODGTR1")?.get(..4)?.try_into().ok()?) as usize;
        let head: Head = serde_json::from_slice(file.get(12..12usize.checked_add(n)?)?).ok()?;
        let sound = &file[12 + n..];
        // where each piece will be, and then all of them at once
        let mut starts = Vec::new();
        let mut whole = 0usize;
        for [_, _, long] in &head.pieces {
            starts.push(whole);
            whole = whole.checked_add(*long).filter(|w| *w < 1 << 28)?;
        }
        let next = AtomicUsize::new(0);
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
        let read = |[at, len, long]: [usize; 3]| -> Option<Vec<i16>> {
            let take = crate::sounds::read(sound.get(at..at.checked_add(len)?)?).ok()?;
            let mut x: Vec<i16> = take.left.iter().map(|x| (x * 32767.0).round() as i16).collect();
            x.resize(long, 0);
            Some(x)
        };
        let mut parts: Vec<(usize, Option<Vec<i16>>)> = std::thread::scope(|scope| {
            let all: Vec<_> = (0..workers).map(|_| scope.spawn(|| {
                let mut mine = Vec::new();
                loop {
                    let i = next.fetch_add(1, Relaxed);
                    let Some(p) = head.pieces.get(i) else { break mine };
                    mine.push((i, read(*p)));
                }
            })).collect();
            all.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
        });
        parts.sort_unstable_by_key(|p| p.0);
        if parts.len() != head.pieces.len() {
            return None;
        }
        let mut data = Vec::with_capacity(whole);
        for (_, p) in parts {
            data.extend(p?);
        }
        let mut clips = Vec::new();
        let mut keyed = Vec::new();
        for (kind, string, fret, to, piece, at, len, mark, cents) in head.clips {
            let kind = KINDS.iter().position(|k| *k == kind)?;
            let long = head.pieces.get(piece)?[2];
            if !(1..=6).contains(&string) || !(0..FRETS as i32).contains(&fret) || !(0..FRETS as i32).contains(&to) || at.checked_add(len)? > long || mark > len || len < 64 || clips.len() >= u16::MAX as usize {
                return None;
            }
            let at = starts[piece] + at;
            let peak = data[at..at + len].iter().map(|x| x.unsigned_abs()).max()? as f64 / 32767.0;
            keyed.push((place(kind, 6 - string, fret as usize), clips.len() as u16));
            clips.push(Clip { string: 6 - string, fret, to, at, len, mark, cents: cents.clamp(-30.0, 30.0), peak, even: 1.0, force: 0.0 });
        }
        keyed.sort_unstable();
        let mut table = vec![0u32; place(KINDS.len(), 0, 0) + 1];
        for (k, _) in &keyed {
            table[k + 1] += 1;
        }
        for i in 1..table.len() {
            table[i] += table[i - 1];
        }
        let env = data.chunks(STEP).map(|x| (x.iter().map(|x| (*x as f64 / 32767.0).powi(2)).sum::<f64>() / x.len() as f64).sqrt() as f32).collect();
        let mut all = Recorded { rate: head.rate, data, clips, table, order: keyed.iter().map(|k| k.1).collect(), env };
        for kind in [BODY, STROKE, DOWN, UP, MUTE, HAMMER, PULL, SLIDE, PINCH, BEND, UNBEND] {
            for s in 0..6 {
                // muted ones are as strong as muted ones are; the rest, as the bodies
                let like = if matches!(kind, MUTE | PINCH) { kind } else { BODY };
                let mut peaks: Vec<f64> = (0..FRETS).flat_map(|f| all.of(like, s, f as i32)).map(|c| all.clips[*c as usize].peak).collect();
                if peaks.is_empty() {
                    continue;
                }
                peaks.sort_unstable_by(f64::total_cmp);
                let middle = peaks[peaks.len() / 2];
                for i in all.table[place(kind, s, 0)] as usize..all.table[place(kind, s, FRETS - 1) + 1] as usize {
                    let c = &mut all.clips[all.order[i] as usize];
                    c.force = 20.0 * (c.peak.max(1e-4) / middle).log10();
                    c.even = (middle / c.peak.max(1e-4)).powf(0.7).clamp(0.3, 3.0);
                }
            }
        }
        // the pitch of a blow is hard to measure: that of the note that follows is better
        for kind in [STROKE, DOWN, UP] {
            for s in 0..6 {
                for f in 0..FRETS {
                    if let Some(&b) = all.of(BODY, s, f as i32).first() {
                        let c = all.clips[b as usize].cents;
                        let (a, z) = (all.table[place(kind, s, f)] as usize, all.table[place(kind, s, f) + 1] as usize);
                        for i in a..z {
                            let k = all.order[i] as usize;
                            all.clips[k].cents = all.clips[k].cents.clamp(c - 4.0, c + 4.0);
                        }
                    }
                }
            }
        }
        Some(all)
    }

    /// Those of a kind in a place.
    pub fn of(&self, kind: usize, string: usize, fret: i32) -> &[u16] {
        if !(0..FRETS as i32).contains(&fret) {
            return &[];
        }
        let k = place(kind, string, fret as usize);
        &self.order[self.table[k] as usize..self.table[k + 1] as usize]
    }

    /// Between two samples of a piece; nothing out of it.
    #[inline]
    pub fn at(&self, c: &Clip, at: f64) -> f64 {
        let i = at as usize;
        if at < 0.0 || i + 9 >= c.len {
            return 0.0;
        }
        let wide = crate::take::WIDE;
        let first = c.at + i;
        if first < wide / 2 {
            return 0.0;
        }
        let from = first - (wide / 2 - 1);
        crate::take::fine(&self.data[from..from + wide], at.fract() as f32) as f64 / 32767.0
    }

    /// One sample, for looking.
    pub fn raw(&self, c: &Clip, i: usize) -> f64 {
        if i < c.len { self.data[c.at + i] as f64 / 32767.0 } else { 0.0 }
    }

    /// How strong a piece is around a moment.
    pub fn strong(&self, c: &Clip, at: f64) -> f64 {
        let i = c.at + (at.max(0.0) as usize).min(c.len - 1);
        self.env.get(i / STEP).copied().unwrap_or(0.0) as f64
    }
}

/// The first time it reads the file: not in the audio thread.
pub fn recorded() -> Option<&'static Recorded> {
    static ALL: OnceLock<Option<Recorded>> = OnceLock::new();
    ALL.get_or_init(|| Recorded::read(&crate::library::file(FILE)?)).as_ref()
}

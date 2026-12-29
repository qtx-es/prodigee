//! What the modules that go before an instrument share: they take notes and give
//! others. Whatever happens, each note that they start they also end.

pub mod arp;
pub mod beat;
pub mod chance;
pub mod chords;
pub mod drummer;
pub mod lanes;
pub mod note_echo;
pub mod four_minds;
pub mod low_line;
pub mod mutator;
pub mod note_tool;
pub mod progress;
pub mod stacked;
pub mod steps;

use crate::engine::{BLOCK, Context, MAX_EVENTS, NoteEvent, SAID};

/// The notes that sound, and how many asked for each.
struct Sounding([u8; 128]);

impl Default for Sounding {
    fn default() -> Self {
        Sounding([0; 128])
    }
}

impl Sounding {
    fn has(&self, pitch: u8) -> bool {
        self.0[pitch as usize & 127] > 0
    }

    /// Starts it, again if it was sounding. The ones that do not exist are not
    /// played.
    fn on(&mut self, out: &mut Vec<NoteEvent>, at: usize, pitch: i32, vel: f64) {
        if self.join(out, at, pitch, vel) {
            return;
        }
        if (0..128).contains(&pitch) && out.len() < MAX_EVENTS {
            out.push(NoteEvent { at, pitch: pitch as u8, vel: 0.0, ..Default::default() });
            out.push(NoteEvent { at, pitch: pitch as u8, vel: vel.clamp(0.01, 1.0), ..Default::default() });
        }
    }

    /// Starts it only if it was not sounding. Returns whether it did.
    fn join(&mut self, out: &mut Vec<NoteEvent>, at: usize, pitch: i32, vel: f64) -> bool {
        if !(0..128).contains(&pitch) {
            return true;
        }
        let count = &mut self.0[pitch as usize];
        *count = count.saturating_add(1);
        if *count > 1 {
            return false;
        }
        if out.len() < MAX_EVENTS {
            out.push(NoteEvent { at, pitch: pitch as u8, vel: vel.clamp(0.01, 1.0), ..Default::default() });
        }
        true
    }

    /// Ends it, when nobody else wants it.
    fn off(&mut self, out: &mut Vec<NoteEvent>, at: usize, pitch: i32) {
        if !(0..128).contains(&pitch) || self.0[pitch as usize] == 0 {
            return;
        }
        self.0[pitch as usize] -= 1;
        if self.0[pitch as usize] > 0 {
            return;
        }
        // one that did not last anything was never there
        if let Some(i) = out.iter().rposition(|e| e.pitch == pitch as u8)
            && out[i].vel > 0.0
            && out[i].at >= at
        {
            out.remove(i);
        } else if out.len() < out.capacity() {
            out.push(NoteEvent { at, pitch: pitch as u8, vel: 0.0, ..Default::default() });
        }
    }

    fn all_off(&mut self, out: &mut Vec<NoteEvent>, at: usize) {
        for pitch in 0..128 {
            self.0[pitch as usize] = self.0[pitch as usize].min(1);
            self.off(out, at, pitch);
        }
    }

    fn tell(&self, said: &mut [f64]) {
        for (said, part) in said.iter_mut().zip(self.0.as_chunks::<16>().0) {
            *said += part.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, _)| (1u32 << i) as f64).sum::<f64>();
        }
    }
}

/// What every player does the same.
#[derive(Default)]
struct Base {
    /// Those that pass as they are, and those that it makes.
    through: Sounding,
    made: Sounding,
    /// The keys that come in.
    keys: Sounding,
    on: bool,
    playing: bool,
}

/// What to do with the block.
#[derive(PartialEq)]
enum Turn {
    /// The notes passed already. If it was on until now, it has to forget.
    Bypassed { now: bool },
    Work {
        /// The song just stopped.
        stopped: bool,
    },
}

impl Base {
    fn begin(&mut self, cx: &Context, on: bool, out: &mut Vec<NoteEvent>) -> Turn {
        let stopped = std::mem::replace(&mut self.playing, cx.playing) && !cx.playing;
        let was = std::mem::replace(&mut self.on, on);
        for e in cx.notes {
            let count = &mut self.keys.0[e.pitch as usize & 127];
            *count = (e.vel > 0.0) as u8;
        }
        if on {
            return Turn::Work { stopped };
        }
        if was {
            self.made.all_off(out, 0);
        }
        for e in cx.notes {
            self.pass(e, out);
        }
        Turn::Bypassed { now: was }
    }

    fn pass(&mut self, e: &NoteEvent, out: &mut Vec<NoteEvent>) {
        if e.vel > 0.0 {
            // a key has a single end, however many times it was pressed
            self.through.off(out, e.at, e.pitch as i32);
            self.through.on(out, e.at, e.pitch as i32, e.vel);
        } else {
            self.through.off(out, e.at, e.pitch as i32);
        }
    }

    /// The end of a note that had passed as it was, perhaps before it was on.
    fn ends_through(&mut self, e: &NoteEvent, out: &mut Vec<NoteEvent>) -> bool {
        let mine = self.through.has(e.pitch);
        self.through.off(out, e.at, e.pitch as i32);
        mine && e.vel == 0.0
    }

    /// For the screens: in the first eight numbers, 16 keys each, what goes out;
    /// in the next eight, what comes in.
    fn tell(&self, said: &mut [f64; SAID]) {
        let mut both = Sounding::default();
        for (i, x) in both.0.iter_mut().enumerate() {
            *x = self.through.0[i] | self.made.0[i];
        }
        both.tell(&mut said[..8]);
        self.keys.tell(&mut said[8..16]);
    }
}

/// Whether a key is in what `Base::tell` says.
pub fn lit(said: &[f64], pitch: u8) -> bool {
    said.get(pitch as usize / 16).is_some_and(|x| *x as u32 >> (pitch % 16) & 1 == 1)
}

/// Something that has to happen later.
#[derive(Clone, Copy)]
struct Later {
    /// Samples left.
    left: f64,
    pitch: i32,
    /// 0 ends it.
    vel: f64,
    /// Which key it comes from.
    key: u8,
}

/// Those that are waiting. It never grows.
struct Queue(Vec<Later>);

impl Queue {
    fn new(most: usize) -> Self {
        Queue(Vec::with_capacity(most))
    }

    fn room(&self) -> usize {
        self.0.capacity() - self.0.len()
    }

    fn push(&mut self, later: Later) -> bool {
        let fits = self.room() > 0;
        if fits {
            self.0.push(later);
        }
        fits
    }

    /// The next one that happens before the sample `to`, in order, and the ends
    /// before the starts.
    fn due(&mut self, to: usize) -> Option<(usize, Later)> {
        let first = (0..self.0.len()).filter(|&i| self.0[i].left < to as f64).min_by(|&a, &b| {
            let (a, b) = (&self.0[a], &self.0[b]);
            a.left.total_cmp(&b.left).then((a.vel > 0.0).cmp(&(b.vel > 0.0)))
        })?;
        let later = self.0.swap_remove(first);
        Some((later.left.max(0.0) as usize, later))
    }

    /// At the end of the block.
    fn next(&mut self) {
        self.0.iter_mut().for_each(|l| l.left -= BLOCK as f64);
    }
}

/// The beats of a player: they follow the song while it plays, with its swing,
/// and go by themselves when it is stopped.
#[derive(Default)]
struct Pulse {
    /// Steps since the first key, with the song stopped.
    free: f64,
}

/// Lengths of a beat, in steps, with their names.
const RATES: &[&str] = &["1/64", "1/32", "1/16T", "1/32.", "1/16", "1/8T", "1/16.", "1/8", "1/4T", "1/8.", "1/4", "1/2T", "1/4.", "1/2", "1 bar", "2 bars", "4 bars"];
const LENGTHS: [f64; 17] = [0.25, 0.5, 2.0 / 3.0, 0.75, 1.0, 4.0 / 3.0, 1.5, 2.0, 8.0 / 3.0, 3.0, 4.0, 16.0 / 3.0, 6.0, 8.0, 16.0, 32.0, 64.0];

/// As if the second half of each pair of beats were not late.
fn straight(time: f64, half: f64, late: f64) -> f64 {
    if late <= 0.0 {
        return time;
    }
    let pair = (time / (2.0 * half)).floor() * 2.0 * half;
    let (at, corner) = (time - pair, half * (1.0 + late));
    pair + if at < corner { at / (1.0 + late) } else { half + (at - corner) / (1.0 - late) }
}

impl Pulse {
    /// Steps of the song when a sample starts.
    fn time(&self, cx: &Context, at: usize) -> f64 {
        match cx.spans.iter().rev().find(|s| s.at <= at) {
            Some(s) => s.from + (at - s.at) as f64 * cx.per_sample,
            None => self.free + at as f64 * cx.per_sample,
        }
    }

    /// Beats, with decimals, that went by. `shuffle` from 0 to 1.
    fn beats(&self, cx: &Context, time: f64, rate: f64, shuffle: f64) -> f64 {
        let swing = if cx.playing { cx.swing } else { 0.0 };
        straight(straight(time, 1.0, swing), rate, shuffle * 0.6) / rate
    }

    /// The beat that starts in this sample, if one does.
    fn tick(&self, cx: &Context, at: usize, rate: f64, shuffle: f64) -> Option<i64> {
        let time = self.time(cx, at);
        let first = self.beats(cx, time, rate, shuffle).ceil();
        (first < self.beats(cx, time + cx.per_sample, rate, shuffle)).then_some(first as i64)
    }

    /// The song is stopped and somebody plays: the first beat is now.
    fn restart(&mut self, cx: &Context, at: usize) {
        self.free = -(at as f64) * cx.per_sample;
    }

    fn next(&mut self, cx: &Context) {
        if cx.spans.is_empty() {
            self.free += BLOCK as f64 * cx.per_sample;
        }
    }
}

/// `Plays` of those that play by themselves.
const PLAYS: &[&str] = &["with the song", "while a key is held"];

/// What plays by itself, step after step, with the song or while a key is held.
struct Alone {
    base: Base,
    pulse: Pulse,
    /// What has to end, or to be repeated.
    later: Queue,
    /// The step of each lane, with the song stopped.
    step: [i64; LANES],
    /// The keys that are down, the last one at the end.
    held: Vec<u8>,
    /// The step that sounds, from 1.
    shown: usize,
}

/// Those that a player can have, each at its own pace.
const LANES: usize = 4;

/// A step that has to be played.
struct Now {
    at: usize,
    lane: usize,
    /// Steps since the start of the song, or since the key.
    step: i64,
    /// The last key that is held.
    key: Option<u8>,
    /// Those that are held, from the lowest, and how many.
    held: [u8; 8],
    many: usize,
}

/// How long the steps of a lane are, how late the even ones, and how many it has.
#[derive(Clone, Copy)]
struct Pace {
    rate: f64,
    shuffle: f64,
    length: i64,
}

impl Alone {
    fn new() -> Self {
        Alone { base: Base::default(), pulse: Pulse::default(), later: Queue::new(128), step: [0; LANES], held: Vec::with_capacity(128), shown: 0 }
    }

    #[allow(clippy::too_many_arguments)]
    fn run(&mut self, cx: &Context, on: bool, by_key: bool, rate: f64, shuffle: f64, length: i64, out: &mut Vec<NoteEvent>, play: impl FnMut(Now, &mut Base, &mut Queue, &mut Vec<NoteEvent>)) {
        self.lanes(cx, on, by_key, &[Pace { rate, shuffle, length }], out, play);
    }

    fn lanes(&mut self, cx: &Context, on: bool, by_key: bool, paces: &[Pace], out: &mut Vec<NoteEvent>, mut play: impl FnMut(Now, &mut Base, &mut Queue, &mut Vec<NoteEvent>)) {
        let turn = self.base.begin(cx, on, out);
        if let Turn::Bypassed { now } = turn {
            if now {
                self.later.0.clear();
            }
            self.held.clear();
            self.shown = 0;
            return;
        }
        let mut next = 0;
        for at in 0..BLOCK {
            while let Some((_, l)) = self.later.due(at + 1) {
                if l.vel > 0.0 {
                    self.base.made.on(out, at, l.pitch, l.vel);
                } else {
                    self.base.made.off(out, at, l.pitch);
                }
            }
            while let Some(e) = cx.notes.get(next).filter(|e| e.at <= at) {
                next += 1;
                self.held.retain(|k| *k != e.pitch);
                if self.base.ends_through(e, out) {
                    continue;
                }
                if !by_key {
                    if e.vel > 0.0 {
                        self.base.pass(e, out);
                    }
                } else if e.vel > 0.0 {
                    if self.held.is_empty() && !cx.playing {
                        self.step = [0; LANES];
                        self.pulse.restart(cx, at);
                    }
                    self.held.push(e.pitch);
                }
            }
            if if by_key { self.held.is_empty() } else { !cx.playing } {
                self.shown = 0;
                continue;
            }
            for (lane, pace) in paces.iter().enumerate() {
                let Some(beat) = self.pulse.tick(cx, at, pace.rate, pace.shuffle) else { continue };
                let step = if cx.playing { beat } else { self.step[lane] };
                self.step[lane] += 1;
                if lane == 0 {
                    self.shown = step.rem_euclid(pace.length.max(1)) as usize + 1;
                }
                let (mut held, many) = ([255; 8], self.held.len().min(8));
                held[..many].copy_from_slice(&self.held[..many]);
                held.sort_unstable();
                play(Now { at, lane, step, key: self.held.last().copied(), held, many }, &mut self.base, &mut self.later, out);
            }
        }
        self.later.next();
        self.pulse.next(cx);
    }

    /// After the keys: the step that sounds, from 1.
    fn tell(&self, said: &mut [f64; SAID]) {
        self.base.tell(said);
        said[16] = self.shown as f64;
    }
}

/// Chance that is the same each time that the song passes by the same place, so
/// that what is written to a file is what was heard.
fn dice(parts: [i64; 3]) -> f64 {
    let mut h = 0x9e37_79b9_7f4a_7c15u64;
    for part in parts {
        h = (h ^ part as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h ^= h >> 31;
    }
    (h >> 40) as f64 / (1u64 << 24) as f64
}

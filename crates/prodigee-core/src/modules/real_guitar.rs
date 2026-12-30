//! A guitar that was recorded, and somebody who plays it. It is not a sampler with
//! a note for each key: there are six strings, and each of them goes from one
//! recording to another without a seam, because it looks for the place where the
//! waves agree. A stroke goes on into the body of its note; a finger that falls,
//! leaves or slides is one that did it between those two frets; and what stops a
//! note is the finger that stopped it. No stroke comes twice in a row.

use super::guitar::{Fingers, Rng, tuning};
use super::hand::Hand;
use crate::catalog::{Place, Preset, Spec, Track, audio, choice, cv, lin, notes, whole};
use crate::dsp::*;
use crate::engine::{BLOCK, Context, Inputs, Processor, Signal};
use crate::recorded::*;
use std::f64::consts::TAU;

/// Samples between two looks at the hands.
const STEP: usize = 16;
/// Metres of string, and from the bridge to each pickup: they were found by
/// comparing the recordings of one with those of the other.
const SCALE: f64 = 0.628;
const BRIDGE: f64 = 0.038;
const NECK: f64 = 0.130;
const STANDARD: [f64; 6] = [40.0, 45.0, 50.0, 55.0, 59.0, 64.0];

/// A place of a recording that sounds.
#[derive(Clone, Copy)]
struct Head {
    clip: usize,
    at: f64,
    /// Samples of the recording for each one of here, without bends.
    rate: f64,
    gain: f64,
    /// Where it goes: how much there is of it, and how much that changes in each sample.
    part: f64,
    turn: f64,
}

/// What comes when a piece ends.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    Body,
    End,
}

struct Str {
    /// The one that sounds, and those that go away.
    now: Option<Head>,
    old: [Option<Head>; 3],
    next: Next,
    key: u8,
    fret: i32,
    held: bool,
    /// Seconds since the stroke, and since the last finger.
    age: f64,
    /// dB over a usual stroke that the hand asked for; those that the recording lacks; and how
    /// far its colour is from that force, now and in a moment: more force is above all more highs.
    asked: f64,
    force: f64,
    tilt: [f64; 2],
    dark: [f64; 2],
    /// The fingers only touch it: there is a blow and no note.
    dead: bool,
    /// Semitones that a finger has bent it.
    bent: i32,
    /// The loudspeaker makes it sing: how much, phase, and which partial.
    howl: (f64, f64, f64),
    /// dB per second that it loses besides its own, and how much it has lost.
    loses: f64,
    lost: f64,
    /// Depth in cents, rate, phase and time until it begins.
    vib: [f64; 4],
    /// Frets that it still has to slide, and seconds for each one.
    glide: (f64, f64, f64),
    /// It is a finger that pushes, not one that goes over the frets.
    smooth: bool,
    /// The last ones of each kind that were used.
    last: [u16; 4],
    /// The pickups see the wave go and come back.
    line: Vec<f64>,
    fed: f64,
    pen: usize,
    /// Semitones that the finger is out of tune: where the fret is, and how it pushes now.
    press: f64,
    /// The pick that touches it, over the string.
    tick: Option<Head>,
    /// Another recording comes: what sounded last, and what is left of the step between
    /// both, that would be a click.
    fresh: bool,
    seen: f64,
    slope: f64,
    step: f64,
    /// What is under its fifth partial.
    round: f64,
    /// The levels that it had: they go to the new ones without stairs.
    was: [f64; 5],
}

/// An open string that nobody plays, and that the others move through the wood.
struct Ring {
    line: Vec<f64>,
    pen: usize,
    dark: f64,
    /// How much of it stays in each turn: a finger does not arrive at once.
    keeps: f64,
}

#[derive(Clone, Copy)]
struct Soon {
    wait: isize,
    string: usize,
    key: u8,
    vel: f64,
    /// It was written so strong that it has to squeal.
    squeals: bool,
    alone: bool,
    tied: bool,
    gone: bool,
    /// What somebody did with it: then there are no dice.
    hand: Option<Hand>,
}

#[derive(Clone, Copy)]
struct Hands {
    pickup: usize,
    low: f64,
    palm: f64,
    under: f64,
    tight: f64,
    pinch: f64,
    scratch: f64,
    edge: f64,
    vel: f64,
    ties: usize,
    home: f64,
    vib: f64,
    slides: f64,
    strum: f64,
    loose: f64,
    sustain: f64,
    feedback: f64,
    bend: f64,
    finger: f64,
    ring: f64,
    /// dB that the highs lose.
    old: f64,
}

struct Player {
    sr: f64,
    which: usize,
    s: Vec<Str>,
    open: [f64; 6],
    hand: f64,
    rng: Rng,
    take: usize,
    gap: f64,
    up: bool,
    soon: Vec<Soon>,
    /// Fingers that squeak and picks that scrape.
    noise: Option<Head>,
    wheel: f64,
    rings: Vec<Ring>,
    /// How much they move, not to work for nothing.
    moves: f64,
    all: Option<&'static Recorded>,
}

impl Str {
    fn new() -> Self {
        Str { now: None, old: [None; 3], next: Next::End, key: 0, fret: 0, held: false, age: 9.0, asked: 0.0, force: 0.0, tilt: [0.0; 2], dead: false, dark: [0.0; 2], bent: 0, howl: (0.0, 0.0, 0.0), loses: 0.0, lost: 0.0, vib: [0.0; 4], glide: (0.0, 0.0, 0.0), smooth: false, last: [u16::MAX; 4], line: vec![0.0; 2048], fed: 0.0, pen: 0, press: 0.0, tick: None, fresh: false, seen: 0.0, slope: 0.0, step: 0.0, round: 0.0, was: [0.0; 5] }
    }

    /// Another recording takes its place. `seconds` that both sound; with `tie`,
    /// it looks around for where the waves agree, and with `even` they are as strong.
    fn go(&mut self, all: &Recorded, mut to: Head, seconds: f64, sr: f64, tie: bool, even: bool) {
        self.fresh = true;
        if let Some(now) = self.now {
            if tie {
                let (a, b) = (&all.clips[now.clip], &all.clips[to.clip]);
                // two turns of the string, in every second sample
                let turn = all.rate / (440.0 * ((self.key as f64 - 69.0) / 12.0).exp2()) * to.rate * sr / all.rate;
                let turn = (turn as usize).clamp(8, 900);
                let n = (turn * 2).clamp(120, 700) / 2;
                let mut x = [0.0f32; 350];
                let step = now.rate / to.rate * 2.0;
                for (i, x) in x[..n].iter_mut().enumerate() {
                    *x = all.raw(a, (now.at + i as f64 * step).max(0.0) as usize) as f32;
                }
                let from = (to.at - turn as f64 * 0.5).max(0.0) as usize;
                let mut best = (f64::MIN, from, 1.0);
                for lag in 0..turn {
                    let (mut xy, mut yy) = (0.0f32, 1e-9f32);
                    for (i, x) in x[..n].iter().enumerate() {
                        let y = all.raw(b, from + lag + i * 2) as f32;
                        xy += x * y;
                        yy += y * y;
                    }
                    let good = (xy / yy.sqrt()) as f64;
                    if good > best.0 {
                        best = (good, from + lag, yy as f64);
                    }
                }
                to.at = best.1 as f64;
                if even {
                    let xx: f64 = x[..n].iter().map(|x| (x * x) as f64).sum();
                    to.gain = now.gain * (xx / best.2).sqrt().clamp(0.02, 4.0);
                }
            }
            let turn = -1.0 / (seconds * sr).max(1.0);
            // the weakest of those that go away leaves its place
            let k = (0..3).min_by(|a, b| {
                let part = |i: &usize| self.old[*i].map_or(-1.0, |h| h.part * h.gain);
                part(a).total_cmp(&part(b))
            }).unwrap();
            self.old[k] = Some(Head { turn, ..now });
            to.part = 0.0;
            to.turn = -turn;
        } else {
            to.part = 1.0;
            to.turn = 0.0;
        }
        self.now = Some(to);
    }

    fn quiet(&self) -> bool {
        self.now.is_none() && self.old.iter().all(|h| h.is_none()) && self.tick.is_none() && self.howl.0 < 1e-6 && self.seen.abs() < 1e-6
    }
}

impl Player {
    fn new(sr: f64, which: usize) -> Self {
        Player { sr, which, s: (0..6).map(|_| Str::new()).collect(), open: STANDARD, hand: 2.0, rng: Rng(Noise::new(1)), take: 0, gap: 9.0, up: false, soon: Vec::with_capacity(64), noise: None, wheel: 0.0, rings: (0..6).map(|_| Ring { line: vec![0.0; 4096], pen: 0, dark: 0.0, keeps: 0.986 }).collect(), moves: 0.0, all: recorded() }
    }

    /// One of a kind for a string and a fret, and how many frets away it was found:
    /// the ones beside, a little retuned, are other strokes too.
    fn pick(&mut self, kind: usize, string: usize, fret: i32, to: Option<i32>, spread: i32, force: Option<f64>) -> Option<(usize, i32)> {
        let all = self.all?;
        let slot = match kind {
            BODY => 0,
            MUTE | PINCH => 1,
            STROKE | UP | DOWN => 2,
            _ => 3,
        };
        let last = self.s[string].last;
        let mut best: Option<(f64, u16, i32)> = None;
        // the real place first; farther ones only when there is nothing near
        for reach in [spread, 3, 7, 23] {
            for off in -reach..=reach {
                for &c in all.of(kind, string, fret + off) {
                    let clip = &all.clips[c as usize];
                    if to.is_some_and(|to| clip.to - clip.fret != to - fret) {
                        continue;
                    }
                    let mut cost = self.rng.uni() + off.abs() as f64 * 0.45;
                    if c == last[slot] {
                        cost += 5.0;
                    } else if kind == STROKE && c == last[1] {
                        cost += 1.0;
                    }
                    // one that was played like that, before one that has to be changed
                    cost += force.map_or(0.0, |f| (clip.force - f).abs() * 0.13);
                    // the two guitars do not share their recordings
                    cost += if spread > 0 && (c as usize + self.which) % 2 == 1 { 0.6 } else { 0.0 };
                    if best.is_none_or(|b| cost < b.0) {
                        best = Some((cost, c, off));
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        let (_, c, off) = best?;
        self.s[string].last[slot] = c;
        Some((c as usize, off))
    }

    /// Samples of the recording for each one of here.
    fn rate(&self, clip: usize, string: usize, off: i32) -> f64 {
        let all = self.all.unwrap();
        let tune = self.open[string] - STANDARD[string] - off as f64 - all.clips[clip].cents / 100.0 + self.s[string].press;
        all.rate / self.sr * (tune / 12.0).exp2()
    }

    /// No fret is in its place, and no finger pushes twice the same.
    fn finger(&mut self, string: usize, fret: i32, much: f64, hand: Option<Hand>) {
        if let Some(p) = hand {
            self.s[string].press = (p.cents as f64).clamp(-30.0, 30.0) * much / 100.0;
            return;
        }
        let mut place = Rng(Noise::new((((self.which as i64 + 3) * 97 + string as i64 * 31 + fret as i64) as u32).wrapping_mul(2654435769)));
        (0..4).for_each(|_| {
            place.uni();
        });
        let (own, now) = if fret == 0 { (2.5, 0.8) } else { (5.0, 3.0) };
        self.s[string].press = (place.gauss() * own + self.rng.gauss() * now).clamp(-16.0, 16.0) * much / 100.0;
    }

    fn head(&self, clip: usize, string: usize, off: i32, at: f64, gain: f64) -> Head {
        Head { clip, at, rate: self.rate(clip, string, off), gain, part: 1.0, turn: 0.0 }
    }

    fn chord(&mut self, notes: &[(u8, f64, Option<Hand>)], at: usize, beat: Option<f64>, h: &Hands) {
        let n = notes.len().min(6);
        let mut keys = [0; 6];
        (0..n).for_each(|i| keys[i] = notes[i].0);
        let keys = &keys[..n];
        let mut held = self.s.iter().enumerate().filter(|(_, s)| s.held && !s.quiet());
        let one = held.next().filter(|_| held.next().is_none()).map(|(i, s)| (i, s.key));
        let alone = n == 1 && self.soon.is_empty();
        let tie = one.filter(|&(i, key)| h.ties > 0 && alone && !notes[0].2.is_some_and(|h| h.rings) && key != keys[0] && key.abs_diff(keys[0]) <= 12 && keys[0] as f64 >= self.open[i] && keys[0] as f64 - self.open[i] <= 22.0);
        let mut fingers = Fingers { open: self.open, hand: self.hand, home: h.home, held: std::array::from_fn(|i| Some(self.s[i].key).filter(|_| self.s[i].held)) };
        let put = match tie {
            Some((i, _)) => [i; 6],
            None => fingers.choose(keys),
        };
        fingers.go(keys, &put);
        self.hand = fingers.hand;
        // the hand goes down in the eighths and comes up between them, also where it plays nothing;
        // what is not in that grid goes down, and up if it comes at once
        let sixteenth = beat.map(|b| (b.round(), b - b.round())).filter(|b| b.1.abs() < 0.2);
        self.up = match sixteenth {
            Some((n, _)) => n.rem_euclid(2.0) == 1.0,
            None if self.gap > 0.045 => self.gap < 0.19 && !self.up,
            None => self.up,
        } && !notes[..n].iter().any(|n| n.2.is_some_and(|h| h.down));
        self.gap = 0.0;
        // a hand is late and early around the time, and it can only be late here
        let late = h.loose * (1.0 + self.rng.gauss() * 0.45).clamp(0.0, 2.0) * self.sr;
        // hard strokes cross the strings faster
        let hard = notes[..n].iter().map(|x| x.1).fold(0.0, f64::max);
        let step = h.strum * (1.5 - hard * 0.7) * self.sr;
        // a person crosses them in their own time, unless it is asked to be slower than usual
        let slow = (h.strum - 0.005).max(0.0) * (1.5 - hard * 0.7) * self.sr;
        for i in 0..n {
            let turn = (0..n).filter(|&j| if self.up { put[j] > put[i] } else { put[j] < put[i] }).count();
            if self.soon.len() < self.soon.capacity() {
                // the first strings of a stroke get more of it
                let vel = notes[i].1 * (1.0 - turn as f64 * if self.up { 0.05 } else { 0.02 }) * (1.0 + self.rng.gauss() * 0.025);
                let wait = at as f64 + late + turn as f64 * step * self.rng.range(0.8, 1.2);
                let hand = notes[i].2;
                let (vel, wait) = hand.map_or((vel, wait), |h| (notes[i].1, at as f64 + (h.wait as f64).clamp(0.0, 0.2) * self.sr + turn as f64 * slow));
                self.soon.push(Soon { wait: wait as isize, string: put[i], key: keys[i], vel, squeals: h.pinch <= 1.0 && notes[i].1 >= h.pinch, alone: alone && one.is_none(), tied: tie.is_some(), gone: false, hand });
            }
        }
    }

    fn off(&mut self, key: u8) {
        if let Some(n) = self.soon.iter_mut().find(|n| n.key == key && !n.gone) {
            n.gone = true;
        } else if let Some(i) = self.s.iter().position(|s| s.held && s.key == key) {
            self.stop(i);
        }
    }

    /// The finger that stops a string is a real one too.
    fn stop(&mut self, i: usize) {
        self.s[i].held = false;
        let Some(all) = self.all else { return };
        let Some(now) = self.s[i].now else { return };
        let sr = self.sr;
        let fret = self.s[i].fret;
        // short ones, and those that are nearly gone, have nothing to stop
        if all.clips[now.clip].len as f64 - now.at < all.rate * 0.05 || self.s[i].loses > 0.0 {
            let s = &mut self.s[i];
            s.loses = s.loses.max(260.0);
            s.next = Next::End;
            return;
        }
        match self.pick(STOP, i, fret, None, 1, None) {
            Some((c, off)) => {
                let at = all.clips[c].mark.saturating_sub(200) as f64;
                let to = self.head(c, i, off, at, now.gain);
                let s = &mut self.s[i];
                s.go(all, to, 0.006, sr, true, true);
                s.next = Next::End;
                s.loses = 150.0;
            }
            None => self.s[i].loses = 300.0,
        }
    }

    fn play(&mut self, note: Soon, h: &Hands) {
        let Some(all) = self.all else { return };
        let (i, sr) = (note.string, self.sr);
        let fret = (note.key as f64 - self.open[i]).round() as i32;
        let vel = note.vel.clamp(0.02, 1.1);
        let dead = vel < h.scratch;
        let muted = !dead && (vel < h.under || h.palm >= 0.5);
        let force = if dead { 0.45 + vel / h.scratch * 0.45 } else if vel < h.under { vel / h.under * 0.95 } else { vel };
        let before = self.s[i].fret;
        let sounds = self.s[i].now.is_some();
        self.s[i].vib = if (note.alone || note.tied) && fret > 0 {
            [h.vib * self.rng.range(0.7, 1.25), self.rng.range(4.7, 5.9), 0.0, self.rng.range(0.28, 0.5)]
        } else {
            [0.0; 4]
        };
        if note.tied && sounds && self.s[i].held && fret != before {
            self.tie(i, before, fret, &note, vel, h);
            if note.gone {
                self.stop(i);
            }
            return;
        }
        // the hand squeaks on the wound strings when it goes far
        let shift = (fret - before).abs();
        if i < 4 && shift >= 1 && shift < 13 && before > 0 && fret > 0 && self.s[i].age < 2.0 && h.slides > 0.0 && self.noise.is_none() && self.rng.uni() < 0.35 + 0.1 * shift.min(5) as f64 {
            self.rub(shift, h.slides);
        }
        let again = sounds && fret == before && self.gap_of(i) < 0.24;
        let pinch = note.squeals;
        let kind = if pinch { PINCH } else if muted { MUTE } else if again { if self.up { UP } else { DOWN } } else { STROKE };
        // the open strings of the others are no use for this one: they ring in another way
        let spread = if muted { 2 } else { 1 };
        // what is written against a stroke like most of them, in dB
        let v = 1.0 - h.vel * (0.8 - force) / 0.8;
        let asked = ((v - 1.0) * 25.0 + self.rng.gauss() * 0.5).clamp(-26.0, 7.0);
        let asked = note.hand.map_or(asked, |p| ((v - 1.0) * 25.0 + p.force as f64).clamp(-26.0, 7.0));
        self.finger(i, fret, h.finger, note.hand);
        let found = self.pick(kind, i, fret, None, spread, Some(asked)).or_else(|| self.pick(STROKE, i, fret, None, 1, Some(asked)));
        let Some((clip, off)) = found else { return };
        let to = self.head(clip, i, off, 0.0, 1.0);
        let tick = self.touch(i, &all.clips[clip], vel, h);
        let s = &mut self.s[i];
        s.tick = tick.or(s.tick);
        // what goes away goes on as weak as it was
        let left = db(-s.lost);
        s.now.iter_mut().chain(s.old.iter_mut().flatten()).for_each(|n| n.gain *= left);
        s.key = note.key;
        s.fret = fret;
        s.held = true;
        s.age = 0.0;
        s.glide = (0.0, 0.0, 0.0);
        s.asked = asked;
        s.force = asked - all.clips[clip].force;
        s.tilt = [s.force; 2];
        s.bent = 0;
        s.smooth = false;
        s.howl = (0.0, 0.0, 0.0);
        s.lost = 0.0;
        // through a lot of gain a note seems not to fall: the hand has to close it
        s.loses = if dead { 620.0 } else if muted { 20.0 + h.tight * h.tight * 300.0 } else { h.palm * 60.0 };
        s.dead = dead;
        s.next = if dead || kind == MUTE || kind == PINCH { Next::End } else { Next::Body };
        s.go(all, to, 0.0025, sr, false, false);
        if let Some(now) = &mut s.now {
            // the stroke is already in the recording: it comes at once
            (now.part, now.turn) = (0.0, 1.0 / (0.0008 * sr));
        }
        if note.gone {
            self.stop(i);
        }
    }

    /// The pick on the string: a real one, and another each time.
    fn touch(&mut self, i: usize, clip: &Clip, vel: f64, h: &Hands) -> Option<Head> {
        let all = self.all?;
        let of = all.of(PICK, 5, 0);
        if of.is_empty() || h.edge <= 0.0 {
            return None;
        }
        let c = of[(self.rng.uni() * (of.len() as f64 - 0.01)) as usize] as usize;
        // the wound strings scrape more
        let much = 0.003 * (all.clips[c].mark as f64 / 30.0).sqrt() * clip.peak * clip.even.sqrt() * (0.35 + 0.8 * vel) * h.edge * 2.6 * if i < 3 { 1.25 } else { 0.9 };
        Some(Head { clip: c, at: 0.0, rate: all.rate / self.sr * self.rng.range(0.92, 1.09), gain: much / all.clips[c].peak.max(1e-3), part: 1.0, turn: 0.0 })
    }

    fn gap_of(&self, i: usize) -> f64 {
        self.s[i].age
    }

    /// From one fret to another without the pick.
    fn tie(&mut self, i: usize, before: i32, fret: i32, note: &Soon, vel: f64, h: &Hands) {
        let key = note.key;
        let (all, sr) = (self.all.unwrap(), self.sr);
        let far = fret - before;
        self.finger(i, fret, h.finger, note.hand);
        let now = self.s[i].now.unwrap();
        // which finger: the one that was asked for, or what the strength says
        let how = if h.ties == 4 { if vel < 0.65 { 1 } else if vel < 0.88 { 2 } else { 3 } } else { h.ties };
        let bent = self.s[i].bent;
        self.s[i].howl.0 *= 0.2;
        self.s[i].smooth = false;
        if how == 3 && (1..=3).contains(&(bent + far)) && far > 0 || bent > 0 && far < 0 && bent + far >= 0 {
            // the finger stays in its fret, and pushes the string or lets it go
            let from = before - bent;
            let clip = if far > 0 && bent == 0 { self.pick(BEND, i, before, Some(fret), 2, None) } else if far < 0 && bent + far == 0 { self.pick(UNBEND, i, before, Some(fret), 2, None) } else { None };
            if let Some((c, off)) = clip {
                let to = self.head(c, i, off, (all.clips[c].mark as f64 - 160.0).max(0.0), now.gain);
                self.s[i].go(all, to, 0.006, sr, true, true);
            } else {
                let each = 0.07 / far.abs() as f64 + 0.03;
                self.lasts(i, each * far.abs() as f64);
                self.s[i].glide = (far as f64, each, 0.0);
                self.s[i].smooth = true;
            }
            let s = &mut self.s[i];
            (s.next, s.key, s.fret, s.bent) = (Next::Body, key, fret, fret - from);
            return;
        }
        self.s[i].bent = 0;
        let kind = if how == 2 { SLIDE } else if far > 0 { HAMMER } else { PULL };
        let near = if kind == SLIDE { 2 } else { 3 };
        let found = if far.abs() <= near { self.pick(kind, i, before, Some(fret), 1, None) } else { None };
        if let Some((c, off)) = found {
            let early = if kind == SLIDE { 900.0 } else { 130.0 };
            let to = self.head(c, i, off, (all.clips[c].mark as f64 - early).max(0.0), now.gain);
            let s = &mut self.s[i];
            // the wave is still that of the fret before
            s.go(all, to, 0.004, sr, true, true);
            if kind != SLIDE && let Some(now) = &mut s.now {
                // a finger that falls or leaves gives strength of its own, whatever was left
                let own = (0.5 + 0.5 * vel) * 1.4 * all.clips[c].even;
                now.gain = now.gain.powf(0.35) * own.powf(0.65);
            }
            s.next = Next::Body;
        } else {
            // a longer way: the finger goes over all of the frets
            let each = (0.10 / far.abs() as f64).clamp(0.009, 0.03);
            self.lasts(i, each * far.abs() as f64);
            self.s[i].glide = (far as f64, each, 0.0);
            self.s[i].next = Next::Body;
            if i < 3 && self.noise.is_none() {
                self.rub(far.abs(), h.slides * 0.7);
            }
        }
        let s = &mut self.s[i];
        s.key = key;
        s.fret = fret;
        s.loses = h.palm * 60.0;
    }

    fn rub(&mut self, shift: i32, much: f64) {
        let Some(all) = self.all else { return };
        let string = (self.rng.uni() * 5.99) as usize;
        let k = (0..6).map(|j| (string + j) % 6).find(|s| !all.of(SQUEAK, *s, 0).is_empty());
        if let Some(of) = k.map(|k| all.of(SQUEAK, k, 0)) {
            let c = of[(self.rng.uni() * (of.len() as f64 - 0.01)) as usize] as usize;
            let gain = db(-31.0 + shift.min(7) as f64) * much * self.rng.range(0.4, 1.3) / all.clips[c].peak.max(1e-3);
            self.noise = Some(Head { clip: c, at: 0.0, rate: all.rate / self.sr * self.rng.range(0.85, 1.2), gain, part: 1.0, turn: 0.0 });
        }
    }

    /// The edge of the pick along a string.
    fn scrape(&mut self, key: u8, vel: f64) {
        let Some(all) = self.all else { return };
        let n: usize = (0..6).map(|s| all.of(SCRAPE, s, 0).len()).sum();
        if n == 0 {
            return;
        }
        let mut k = (key as usize * 5 + self.which) % n;
        for s in 0..6 {
            let of = all.of(SCRAPE, s, 0);
            if k < of.len() {
                let c = of[k] as usize;
                self.noise = Some(Head { clip: c, at: 0.0, rate: all.rate / self.sr, gain: vel * 0.3 / all.clips[c].peak.max(1e-3), part: 1.0, turn: 0.0 });
                return;
            }
            k -= of.len();
        }
    }

    fn render(&mut self, out: &mut [f64], h: &Hands, wheel: f64) {
        let Some(all) = self.all else { return };
        let sr = self.sr;
        let dt = STEP as f64 / sr;
        self.gap += dt;
        let mut i = 0;
        while i < self.soon.len() {
            self.soon[i].wait -= STEP as isize;
            if self.soon[i].wait < 0 {
                let note = self.soon.remove(i);
                self.play(note, h);
            } else {
                i += 1;
            }
        }
        out.fill(0.0);
        let still = (-1.0 / (0.0012 * sr)).exp();
        self.wheel = (self.wheel + 5.4 * dt).fract();
        let wide = wheel * 45.0 * (0.5 - 0.5 * (self.wheel * TAU).cos());
        let top = (0..6).filter(|i| self.s[*i].held).max_by_key(|i| self.s[*i].key).unwrap_or(9);
        for i in 0..6 {
            if self.s[i].quiet() {
                // what the pickup still sees
                if self.s[i].fed.abs() < 1e-9 {
                    continue;
                }
            }
            self.s[i].age += dt;
            self.go_on(i, h);
            let mains = self.s[i].vib;
            let s = &mut self.s[i];
            // a finger takes its time, and then moves the string more and more; it can only stretch it
            s.vib[3] -= dt;
            if s.vib[3] < 0.0 {
                s.vib[2] = (s.vib[2] + s.vib[1] * dt).fract();
            }
            let grown = (-mains[3] / 0.5).clamp(0.0, 1.0);
            // over a bend it can only go down
            let way = if s.bent > 0 { -1.0 } else { 1.0 };
            let mut bend = h.bend + (wide + way * mains[0] * grown * (0.5 - 0.5 * (mains[2] * TAU).cos())) / 100.0;
            let mut arrived = false;
            if s.glide.0 != 0.0 {
                // from fret to fret, not along a line
                s.glide.2 += dt;
                let done = (s.glide.2 / s.glide.1).min(s.glide.0.abs());
                let part = if s.smooth {
                    let t = done / s.glide.0.abs();
                    t * t * (3.0 - 2.0 * t) * s.glide.0.abs()
                } else {
                    done.floor() + ((done.fract() - 0.6) / 0.4).clamp(0.0, 1.0)
                };
                bend += part * s.glide.0.signum();
                arrived = done >= s.glide.0.abs();
            }
            let turn = (bend / 12.0).exp2();
            if s.loses > 0.0 {
                s.lost += s.loses * dt;
            } else if h.sustain > 0.0 && s.held {
                // as if the loudspeaker pushed the string: it never grows, it only falls less
                let strong = s.now.map_or(0.0, |n| all.strong(&all.clips[n.clip], n.at) * n.gain);
                if strong > 0.004 && s.age > 0.3 {
                    s.lost = (s.lost - h.sustain * 7.0 * dt).max(-18.0);
                }
            }
            let g = db(-s.lost);
            // the palm closes it little by little, and a weak pick never opens it
            let palm = (1.0 - (s.lost.max(0.0) / 30.0)).clamp(0.15, 1.0);
            // the lows hardly know how hard it was, and the highs know it more than anything
            s.tilt[0] += (s.tilt[1] - s.tilt[0]) * (dt * 30.0).min(1.0);
            let (force, tilt) = (s.force, s.tilt[0]);
            let k = [1.0 - (-TAU * 300.0 / sr).exp(), 1.0 - (-TAU * 2200.0 / sr).exp()];
            let parts = [db(force - tilt * 0.45), db(force) * palm.sqrt(), db(force + (tilt * 0.6).min(5.0)) * palm];
            // the edge of the pick, that is gone at once
            let edge = h.edge * (-s.age / 0.010).exp() * if s.dead { 0.35 } else { 1.0 };
            let parts = [parts[0] * if s.dead { 0.35 } else { 1.0 }, parts[1] * db(edge * 4.0), parts[2] * db(edge * 11.0)];
            // of all that sounds, the loudspeaker takes the highest string, and one of its partials
            let sings = h.feedback > 0.0 && s.held && s.loses == 0.0 && s.age > 0.7 && i == top;
            let base = 440.0 * ((s.key as f64 - 69.0) / 12.0).exp2();
            if sings {
                if s.howl.2 == 0.0 || s.howl.0 < 1e-4 {
                    s.howl.2 = (2..=5).map(f64::from).min_by(|a, b| (base * a / 720.0).ln().abs().total_cmp(&(base * b / 720.0).ln().abs())).unwrap();
                }
                let most = 0.11 * h.feedback;
                s.howl.0 = (s.howl.0.max(2e-4) * (1.0 + 6.5 * dt)).min(most);
                // what sings takes the strength of the rest
                s.lost = (s.lost + 9.0 * dt * s.howl.0 / most).min(16.0);
            } else {
                s.howl.0 *= 1.0 - (dt * 28.0).min(1.0);
            }
            // the high partials of a string of some days are gone in half a second
            let round = 1.0 - (-TAU * (base * 4.0).clamp(420.0, 3200.0) / sr).exp();
            let rings = db(-h.old * (1.0 - (-s.age / 0.45).exp()));
            let howl = (s.howl.0, base * s.howl.2 * turn / sr);
            let open = 440.0 * ((self.open[i] - 69.0) / 12.0).exp2();
            let far = |d: f64| (d / (SCALE * open) * sr).min(2000.0);
            let (near, other) = (far(BRIDGE), far(NECK));
            let goal = [g, parts[0], parts[1], parts[2], rings];
            if s.fresh {
                s.was = goal;
            }
            let mut now = s.was;
            let grows: [f64; 5] = std::array::from_fn(|k| (goal[k] - now[k]) / out.len() as f64);
            s.was = goal;
            for o in out.iter_mut() {
                now.iter_mut().zip(grows).for_each(|(n, by)| *n += by);
                let [g, low, middle, high, rings] = now;
                let mut x = 0.0;
                if let Some(n) = &mut s.now {
                    x += all.at(&all.clips[n.clip], n.at) * n.gain * (n.part * std::f64::consts::FRAC_PI_2).sin();
                    n.at += n.rate * turn;
                    n.part = (n.part + n.turn).min(1.0);
                }
                for old in &mut s.old {
                    if let Some(n) = old {
                        x += all.at(&all.clips[n.clip], n.at) * n.gain * (n.part * std::f64::consts::FRAC_PI_2).sin();
                        n.at += n.rate * turn;
                        n.part += n.turn;
                        if n.part <= 0.0 {
                            *old = None;
                        }
                    }
                }
                x *= g;
                s.dark[0] += k[0] * (x - s.dark[0]);
                s.dark[1] += k[1] * (x - s.dark[1]);
                let mut y = s.dark[0] * low + (s.dark[1] - s.dark[0]) * middle + (x - s.dark[1]) * high;
                s.round += round * (y - s.round);
                y = s.round + (y - s.round) * rings;
                if s.fresh {
                    (s.fresh, s.step) = (false, s.seen + s.slope - y);
                }
                y += s.step;
                s.step = if s.step.abs() < 1e-9 { 0.0 } else { s.step * still };
                (s.slope, s.seen) = (y - s.seen, y);
                if let Some(n) = &mut s.tick {
                    y += all.at(&all.clips[n.clip], n.at) * n.gain;
                    n.at += n.rate;
                    if n.at + 9.0 >= all.clips[n.clip].len as f64 {
                        s.tick = None;
                    }
                }
                if howl.0 > 1e-6 {
                    s.howl.1 = (s.howl.1 + howl.1).fract();
                    y += howl.0 * (s.howl.1 * TAU).sin();
                }
                if h.pickup > 0 {
                    // what the pickup of the bridge saw is undone, and it is seen from the other place
                    let read = |line: &[f64], pen: usize, d: f64| {
                        let (a, t) = (d as usize, d.fract());
                        let get = |a: usize| line[(pen + line.len() - a) % line.len()];
                        get(a) * (1.0 - t) + get(a + 1) * t
                    };
                    let whole = y + 0.86 * read(&s.line, s.pen, near - 1.0);
                    s.pen = (s.pen + 1) % s.line.len();
                    s.line[s.pen] = whole;
                    let neck = (whole - 0.9 * read(&s.line, s.pen, other)) * 0.62;
                    y = if h.pickup == 2 { neck } else { (y + neck) * 0.62 };
                    s.fed = y;
                } else {
                    s.fed = 0.0;
                }
                *o += y;
            }
            if s.now.is_some_and(|n| n.at + 16.0 >= all.clips[n.clip].len as f64) || g < 1e-4 {
                s.now = None;
            }
            if s.now.is_none() && s.old.iter().all(|h| h.is_none()) && s.fed.abs() < 1e-7 {
                s.fed = 0.0;
                s.line.fill(0.0);
            }
            if arrived {
                self.arrive(i);
            }
        }
        self.ring(out, h);
        if let Some(n) = &mut self.noise {
            for o in out.iter_mut() {
                *o += all.at(&all.clips[n.clip], n.at) * n.gain;
                n.at += n.rate;
            }
            if n.at >= all.clips[n.clip].len as f64 {
                self.noise = None;
            }
        }
    }

    /// What moves the bridge moves the strings that nobody touches.
    fn ring(&mut self, out: &mut [f64], h: &Hands) {
        let loud = out.iter().fold(0f64, |m, x| m.max(x.abs()));
        if h.ring <= 0.0 || loud < 1e-6 && self.moves < 1e-6 {
            return;
        }
        let much = 0.0014 * h.ring;
        let mut more = [0.0; STEP];
        for (i, r) in self.rings.iter_mut().enumerate() {
            let long = self.sr / (440.0 * ((self.open[i] - 69.0) / 12.0).exp2()) - 1.0;
            let (a, t) = (long as usize, long.fract());
            // one that is played is not one of them, and the palm is on all
            let keeps = if self.s[i].held || h.palm >= 0.5 { 0.6 } else { 0.986 };
            let size = r.line.len();
            for (x, more) in out.iter().zip(&mut more) {
                let y = r.line[(r.pen + size - a) % size] * (1.0 - t) + r.line[(r.pen + size - a - 1) % size] * t;
                r.dark += 0.62 * (y - r.dark);
                r.keeps += 0.004 * (keeps - r.keeps);
                r.pen = (r.pen + 1) % size;
                r.line[r.pen] = x * much + r.dark * r.keeps;
                *more += y;
            }
        }
        self.moves = more.iter().fold(self.moves * 0.999, |m, x| m.max(x.abs()));
        out.iter_mut().zip(&more).for_each(|(o, x)| *o += x);
    }

    /// A finger is on its way for this long. If the stroke ended before, there would be nothing
    /// to take to the new fret: the body of the note comes now.
    fn lasts(&mut self, i: usize, seconds: f64) {
        let all = self.all.unwrap();
        let s = &self.s[i];
        let Some(now) = s.now.filter(|_| s.next == Next::Body) else { return };
        // up there it is read faster, and the hand can be stretching all of the strings
        if (all.clips[now.clip].len as f64 - now.at) / now.rate < self.sr * (seconds * 1.3 + 0.04) {
            self.body(all, i, 0.012);
        }
    }

    /// The end of a long slide: the body of the new fret.
    fn arrive(&mut self, i: usize) {
        let all = self.all.unwrap();
        let far = self.s[i].glide.0;
        self.s[i].glide = (0.0, 0.0, 0.0);
        if let Some(now) = &mut self.s[i].now {
            now.rate *= (far / 12.0).exp2();
        }
        for old in self.s[i].old.iter_mut().flatten() {
            old.rate *= (far / 12.0).exp2();
        }
        self.body(all, i, 0.02);
    }

    /// If what sounds is about to end, the body of the note takes its place.
    fn go_on(&mut self, i: usize, h: &Hands) {
        let all = self.all.unwrap();
        let s = &self.s[i];
        let Some(now) = s.now else { return };
        if s.next != Next::Body || s.glide.0 != 0.0 {
            return;
        }
        let left = (all.clips[now.clip].len as f64 - now.at) / (now.rate * (h.bend / 12.0).exp2());
        if left < self.sr * 0.032 {
            self.body(all, i, 0.018);
        }
    }

    fn body(&mut self, all: &'static Recorded, i: usize, seconds: f64) {
        let sr = self.sr;
        let bent = self.s[i].bent;
        let fret = self.s[i].fret - bent;
        let Some(now) = self.s[i].now else { return };
        let Some((c, off)) = self.pick(BODY, i, fret, None, 1, None) else { return };
        // a string that has already lost its strength is that of later
        let clip = &all.clips[c];
        let strong = all.strong(&all.clips[now.clip], now.at - 200.0) * now.gain;
        let mut at = now.at.max(0.09 * all.rate).min(clip.len as f64 * 0.3);
        while at < clip.len as f64 * 0.45 && all.strong(clip, at) > strong * 1.15 {
            at += STEP as f64 * 10.0;
        }
        let to = self.head(c, i, off - bent, at, now.gain);
        let s = &mut self.s[i];
        s.go(all, to, seconds, sr, true, true);
        // it goes on as strong as it was, with the colour of the force that was asked for
        s.tilt[1] = (s.asked - clip.force).clamp(-24.0, 9.0);
        s.next = Next::End;
    }
}

crate::params! {
    take: whole("Take", "Guitar", 1.0, 16.0, 1.0, ""),
    pickup: choice("Pickup", "Guitar", &["bridge", "both", "neck"], 0),
    low: whole("Lowest note", "Guitar", 28.0, 40.0, 40.0, "note"),
    tone: lin("Tone", "Guitar", 0.0, 1.0, 1.0, ""),
    fresh: lin("Strings", "Guitar", -1.0, 1.0, 0.0, ""),
    vel: lin("Velocity", "Right hand", 0.0, 1.0, 0.8, ""),
    under: lin("Palm under", "Right hand", 0.0, 1.0, 0.6, ""),
    palm: lin("Palm", "Right hand", 0.0, 1.0, 0.0, ""),
    tight: lin("Tightness", "Right hand", 0.0, 1.0, 0.5, ""),
    pinch: lin("Harmonics over", "Right hand", 0.5, 1.01, 1.01, ""),
    scratch: lin("Scratch under", "Right hand", 0.0, 1.0, 0.0, ""),
    edge: lin("Pick edge", "Right hand", 0.0, 1.0, 0.4, ""),
    strum: lin("Strum", "Right hand", 0.0, 0.08, 0.005, "s"),
    ties: choice("Ties", "Left hand", &["off", "hammers", "slides", "bends", "by strength"], 1),
    hand: whole("Position", "Left hand", 0.0, 15.0, 2.0, "fret"),
    vib: lin("Vibrato", "Left hand", 0.0, 90.0, 22.0, "ct"),
    slides: lin("Finger noise", "Left hand", 0.0, 2.0, 1.0, "x"),
    finger: lin("Out of tune", "Left hand", 0.0, 2.0, 1.0, "x"),
    range: whole("Bend", "Left hand", 0.0, 24.0, 2.0, "st"),
    pedal: lin("Pedal", "Left hand", -24.0, 24.0, 0.0, "st"),
    two: choice("Two guitars", "Output", &["off", "on"], 0),
    loose: lin("Loose", "Output", 0.0, 0.03, 0.004, "s"),
    ring: lin("Open strings", "Output", 0.0, 1.0, 0.3, ""),
    sustain: lin("Sustain", "Output", 0.0, 1.0, 0.0, ""),
    feedback: lin("Feedback", "Output", 0.0, 1.0, 0.0, ""),
    person: lin("Hand", "Right hand", 0.0, 1.0, 0.0, ""),
    style: choice("Playing", "Right hand", super::hand::WAYS, 0),
    level: lin("Level", "Output", -60.0, 6.0, 0.0, "dB"),
}

const PRESETS: &[Preset] = &[
    Preset { name: "Riff", group: "Heavy", params: "edge=0.6 strum=0.003 tight=0.6 person=1 style=in_the_studio" },
    Preset { name: "Two of them", group: "Heavy", params: "two=on loose=0.007 edge=0.6 strum=0.003 tight=0.6 person=1 style=in_the_studio" },
    Preset { name: "Low wall", group: "Heavy", params: "low=35 two=on loose=0.007 edge=0.6 strum=0.003 tight=0.65 person=1 style=heavy_riff" },
    Preset { name: "All muted", group: "Heavy", params: "palm=1 tight=0.65 two=on loose=0.005 edge=0.6 strum=0.003 level=5 person=1 style=to_the_grid" },
    Preset { name: "Squeals", group: "Heavy", params: "pinch=0.95 person=1 style=angry" },
    Preset { name: "Singing", group: "Lead", params: "vib=42 hand=7 sustain=0.6 under=0 person=1 style=ballad" },
    Preset { name: "Round lead", group: "Lead", params: "pickup=neck tone=0.7 vib=36 hand=9 sustain=0.5 under=0 person=1 style=laid_back" },
    Preset { name: "Slides", group: "Lead", params: "ties=slides vib=36 hand=5 sustain=0.3 under=0 person=1 style=soul" },
    Preset { name: "Bends", group: "Lead", params: "ties=bends vib=40 hand=7 sustain=0.5 under=0 person=1 style=on_the_stage" },
    Preset { name: "By strength", group: "Lead", params: "ties=by_strength vib=38 hand=7 sustain=0.5 under=0 person=1" },
    Preset { name: "In front of the amplifier", group: "Lead", params: "ties=bends vib=36 hand=5 sustain=0.6 feedback=0.8 under=0 person=1 style=one_take" },
    Preset { name: "Clean arpeggio", group: "Clean", params: "pickup=both fresh=0.8 ties=off strum=0.012 under=0 vib=0 person=1 style=by_the_fire" },
    Preset { name: "Slow strum", group: "Clean", params: "pickup=both fresh=0.7 ties=off strum=0.028 under=0 vib=0 person=1 style=slow_strum" },
    Preset { name: "Late at night", group: "Clean", params: "pickup=neck tone=0.45 under=0 vib=14 vel=0.9 person=1 style=laid_back" },
    Preset { name: "Scratching", group: "Clean", params: "pickup=both fresh=1 under=0 scratch=0.6 edge=0.6 strum=0.0045 vib=0 ties=off loose=0.003 person=1 style=tight_funk" },
];

pub static SPEC: Spec = Spec {
    kind: "real_guitar",
    title: "Real Guitar",
    about: "An electric guitar of mahogany with two humbuckers, recorded string by string and fret by fret from its jack, and somebody who plays it: put `amp` after it. For riffs, the presets `Tight riff` of `amp`: with more `input` in it the palm loses its blow. The best one for anything that has to seem played by a person; `guitar` is the one by calculation. Each string goes from stroke to body, slur and stop through real recordings, and no stroke repeats. A hand chooses strings and frets, six notes at most, and up and down strokes. `fresh` goes from old strings to new ones, which clean sounds like. `low` is the lowest string (40 is E). `under` is the strength below which notes are muted with the palm: with 0.6, velocity 0.5 is muted and 0.9 open; `palm` mutes them all and `tight` makes them shorter. Under `scratch` there is no note at all, only the blow of the pick on strings that the fingers touch: funk is made of those between the chords, with the same notes as the chord, in all of the sixteenths. `edge` is how much the pick is heard. `finger` is how far from the exact pitch the fingers are, and `ring` how much the open strings that nobody touches ring with the others. What sounds as a machine is what is written as one: no two notes with the same velocity, and not all of them on the grid. In a song the hand goes down in the eighths and up between them, as a real one. Velocity over `pinch` gives artificial harmonics. A note that starts before the previous one ends is tied to it without the pick: `ties` says how: hammers, slides, bends (one to three semitones up are bent, and back down is let go; the rest, hammers), or by strength (velocity under 0.65 hammers, up to 0.88 slides, and over it bends). `feedback` makes the highest note, if it lasts, end up singing an octave or more above, as in front of a loud amplifier. Vibrato (`vib`) comes only in notes that last and are alone. `two` plays it with two guitars, one at each side, never the same; two modules with the same notes want another `take` each, or they would be the same one. `person` is how much the notes of the track are played as people do, by a network that learnt it from six of them: when each one comes, how the strings of a chord are crossed, how strong and how in tune, all of it together; then `loose` says nothing and `strum` only makes the slow ones slower, and with 0 all is thrown as dice. `style` is the way in which it is played: how loose, in front of the time or behind it, where it leans, how chords are crossed. Both can have a line of automation, so that the same guitar plays the verse in one way and the chorus in another. `pedal` moves the pitch of all of the strings, as a foot on a pedal does: with a line of automation, an octave up and back. Notes 12 to 20 scrape the string with the edge of the pick. Write as a guitarist plays: fifths on low strings, muted notes between the open ones, rests, chords of notes that a hand reaches.",
    color: [112, 38, 34],
    params: PARAMS,
    inputs: &[cv("pitch_cv"), notes("notes")],
    outputs: &[audio("out")],
    track: Track::Notes,
    place: Place::Rack,
    buses: 0,
    presets: PRESETS,
    sampler: false,
    zones: 0,
    latency: |_| 0,
    plugin: None,
    build: |sr| Box::new(Real { players: [Player::new(sr, 0), Player::new(sr, 1)], circuit: Default::default(), steel: Default::default(), wood: Default::default(), tone: [Biquad::peak(1300.0, 0.7, -4.0, sr), Biquad::shelf(-1.0, 3000.0, 3.0, sr)], level: Ramp::default() }),
};

struct Real {
    players: [Player; 2],
    circuit: [BiquadState; 2],
    steel: [BiquadState; 2],
    wood: [[BiquadState; 2]; 2],
    tone: [Biquad; 2],
    level: Ramp,
}

impl Processor for Real {
    fn process(&mut self, cx: &Context, p: &[f64], inputs: &Inputs, out: &mut [Signal]) {
        let g = |i: P| p[i as usize];
        let h = Hands {
            pickup: g(P::pickup) as usize, low: g(P::low), palm: g(P::palm), under: g(P::under), tight: g(P::tight), pinch: g(P::pinch), scratch: g(P::scratch), edge: g(P::edge), vel: g(P::vel), ties: g(P::ties) as usize, home: g(P::hand), vib: g(P::vib),
            slides: g(P::slides), strum: g(P::strum), loose: g(P::loose), sustain: g(P::sustain), feedback: g(P::feedback), bend: inputs.cv(0) + cx.bend * g(P::range) / 2.0 + g(P::pedal), finger: g(P::finger), ring: g(P::ring), old: 10.0 - 8.0 * g(P::fresh),
        };
        let two = g(P::two) > 0.5;
        let open = tuning(h.low);
        for (which, player) in self.players.iter_mut().enumerate().take(if two { 2 } else { 1 }) {
            if player.open != open {
                player.open = open;
                player.soon.clear();
                player.s.iter_mut().for_each(|s| (s.now, s.old, s.held) = (None, [None; 3], false));
            }
            let take = g(P::take) as usize * 2 + which;
            if player.take != take {
                // somebody else, or the same one another time
                player.take = take;
                player.which = take / 2 + which;
                player.rng = Rng(Noise::new((take as u32 + 77).wrapping_mul(2654435769)));
            }
            let mut i = 0;
            while i < cx.notes.len() {
                let e = cx.notes[i];
                if e.vel <= 0.0 {
                    player.off(e.pitch);
                    i += 1;
                    continue;
                }
                let mut chord = [(0, 0.0, None); 6];
                let mut n = 0;
                while let Some(e) = cx.notes.get(i).filter(|x| x.vel > 0.0 && x.at == e.at) {
                    if (12..=20).contains(&e.pitch) {
                        player.scrape(e.pitch, e.vel);
                    } else if n < 6 && !chord[..n].iter().any(|c| c.0 == e.pitch) {
                        chord[n] = (e.pitch, e.vel, e.hand.map(|h| h[which]));
                        n += 1;
                    }
                    i += 1;
                }
                chord[..n].sort_unstable_by_key(|c| c.0);
                if n > 0 {
                    let beat = cx.playing.then_some(cx.from + e.at as f64 * cx.per_sample - if (cx.from + e.at as f64 * cx.per_sample).round().rem_euclid(2.0) == 1.0 { cx.swing } else { 0.0 });
                    player.chord(&chord[..n], e.at, beat, &h);
                }
            }
            let side = if which == 0 { &mut out[0].l } else { &mut out[0].r };
            for part in side.chunks_mut(STEP) {
                player.render(part, &h, cx.wheel);
            }
        }
        if !two {
            out[0].r = out[0].l;
        }
        // the one that was recorded has more around 1.3 kHz than others, and less over it
        let wood = &self.tone;
        for (state, side) in self.wood.iter_mut().zip([&mut out[0].l, &mut out[0].r]) {
            let [a, b] = state;
            side.iter_mut().for_each(|x| *x = wood[1].tick(b, wood[0].tick(a, *x)));
        }
        let fresh = g(P::fresh);
        if fresh.abs() > 0.01 {
            // new strings ring more up there, and old ones less
            let f = Biquad::shelf(-1.0, 2300.0, fresh * 10.0, cx.sr);
            for (state, side) in self.steel.iter_mut().zip([&mut out[0].l, &mut out[0].r]) {
                side.iter_mut().for_each(|x| *x = f.tick(state, *x));
            }
        }
        let tone = g(P::tone).powi(2);
        if tone < 0.999 {
            // the capacitor of the knob, with the coil
            let f = Biquad::lowpass((500.0 * (tone * 3.4).exp2().powf(1.6)).min(cx.sr * 0.45), 0.6 + 0.5 * tone, cx.sr);
            for (state, side) in self.circuit.iter_mut().zip([&mut out[0].l, &mut out[0].r]) {
                side.iter_mut().for_each(|x| *x = f.tick(state, *x));
            }
        }
        for (i, level) in self.level.to(db(g(P::level)) * LOUD, BLOCK).enumerate() {
            out[0].l[i] *= level;
            out[0].r[i] *= level;
        }
    }
}

/// So that it comes out of its jack as strong as the other guitar.
const LOUD: f64 = 0.62;

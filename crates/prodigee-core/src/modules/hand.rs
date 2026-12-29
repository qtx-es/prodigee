//! How a person plays what is written: a small network that learnt from six people
//! (`tools/guitar/hand/`) says of each note how late it comes, how the strings of its
//! stroke are crossed, how strong it is and how far from the exact pitch the finger is.
//! It sees 16 notes to each side, and what came out for those before: in a person those
//! things go together. It is asked when the plan is made, never in the audio thread.

use super::guitar::{Fingers, tuning};
use crate::dsp::Noise;
use crate::project::{Module, Note};
use crate::time::Time;
use std::sync::{Arc, Mutex, OnceLock};

pub const FILE: &str = "guitars/hand.net";
/// How many things it is told of a note, and what it says of it: late (ms), strum (ms), force
/// (dB), press and settle (cents), vibrato (cents), stop (ms) and how fast it falls (dB/s).
pub const SEEN: usize = 29;
pub const SAID: usize = 8;
const LATE: usize = 0;
const STRUM: usize = 1;
const FORCE: usize = 2;
const SETTLE: usize = 4;
/// Notes that it looks at to each side.
const NEAR: usize = 16;
const WIDE: usize = 96;
const HEADS: usize = 3;
const EACH: usize = WIDE / HEADS;
const INSIDE: usize = 96;
const MIX: usize = 6;
/// Those who were recorded played alone, and here there is a band: with all that they move it is
/// too much. It was heard like this.
const CALM_LATE: f64 = 0.6;
const CALM_FORCE: f64 = 0.5;

/// What a hand did with a note, over what is written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// Seconds after the first string that sounds of its stroke, whoever plays it.
    pub wait: f32,
    /// dB over what its velocity says.
    pub force: f32,
    /// How far from the exact pitch the finger leaves it.
    pub cents: f32,
}

/// A note as it is played.
#[derive(Clone, Copy, Debug)]
pub struct Played {
    /// Steps that it is moved: with less than 0 it is early.
    pub shift: f64,
    /// In steps, from where it starts now.
    pub len: f64,
    /// Those of the two guitars that one module can be.
    pub hands: [Hand; 2],
}

/// A table of numbers that multiplies what comes.
struct Lin {
    /// By columns: each one is added at once.
    w: Vec<f32>,
    b: Vec<f32>,
}

impl Lin {
    fn put(&self, x: &[f32], out: &mut [f32]) {
        out.copy_from_slice(&self.b);
        for (x, column) in x.iter().zip(self.w.chunks_exact(self.b.len())) {
            if *x != 0.0 {
                out.iter_mut().zip(column).for_each(|(o, w)| *o += x * w);
            }
        }
    }
}

struct Norm {
    w: Vec<f32>,
    b: Vec<f32>,
}

impl Norm {
    fn put(&self, x: &[f32]) -> [f32; WIDE] {
        let mid = x.iter().sum::<f32>() / WIDE as f32;
        let wide = (x.iter().map(|x| (x - mid) * (x - mid)).sum::<f32>() / WIDE as f32 + 1e-5).sqrt();
        std::array::from_fn(|i| (x[i] - mid) / wide * self.w[i] + self.b[i])
    }
}

struct Layer {
    near: Vec<f32>,
    a: Norm,
    b: Norm,
    q: Lin,
    o: Lin,
    f: [Lin; 2],
}

/// The error function, with an error under 2e-7.
fn erf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.5 * x.abs());
    let c = [-1.26551223, 1.00002368, 0.37409196, 0.09678418, -0.18628806, 0.27886807, -1.13520398, 1.48851587, -0.82215223, 0.17087277];
    let y = 1.0 - t * (-x * x + c.iter().rev().fold(0.0, |s, c| s * t + c)).exp();
    if x < 0.0 { -y } else { y }
}

fn gelu(x: &mut [f32]) {
    x.iter_mut().for_each(|x| *x = (*x as f64 * 0.5 * (1.0 + erf(*x as f64 * std::f64::consts::FRAC_1_SQRT_2))) as f32);
}

type Row = [f32; WIDE];

impl Layer {
    fn ask(&self, x: &Row) -> [f32; 3 * WIDE] {
        let mut out = [0.0; 3 * WIDE];
        self.q.put(&self.a.put(x), &mut out);
        out
    }

    /// What comes out for the note `i`, that looks at those of `asked` from `from`.
    fn go(&self, x: &Row, asked: &[[f32; 3 * WIDE]], i: usize, from: usize) -> Row {
        let mut seen = [0.0; WIDE];
        for h in 0..HEADS {
            let q = &asked[i][h * EACH..(h + 1) * EACH];
            let mut part = [0.0f32; 2 * NEAR + 1];
            let part = &mut part[..asked.len().min(i + NEAR + 1) - from];
            for (j, p) in part.iter_mut().enumerate() {
                let k = &asked[from + j][WIDE + h * EACH..WIDE + (h + 1) * EACH];
                *p = q.iter().zip(k).map(|(q, k)| q * k).sum::<f32>() / (EACH as f32).sqrt() + self.near[h * (2 * NEAR + 1) + from + j + NEAR - i];
            }
            let top = part.iter().fold(f32::MIN, |m, p| m.max(*p));
            part.iter_mut().for_each(|p| *p = (*p - top).exp());
            let all: f32 = part.iter().sum();
            for (j, p) in part.iter().enumerate() {
                let v = &asked[from + j][2 * WIDE + h * EACH..2 * WIDE + (h + 1) * EACH];
                seen[h * EACH..(h + 1) * EACH].iter_mut().zip(v).for_each(|(s, v)| *s += p / all * v);
            }
        }
        let mut out = [0.0; WIDE];
        self.o.put(&seen, &mut out);
        out.iter_mut().zip(x).for_each(|(o, x)| *o += x);
        let mut inside = [0.0; 2 * WIDE];
        self.f[0].put(&self.b.put(&out), &mut inside);
        gelu(&mut inside);
        let mut more = [0.0; WIDE];
        self.f[1].put(&inside, &mut more);
        out.iter_mut().zip(more).for_each(|(o, m)| *o += m);
        out
    }
}

pub struct Net {
    mid: Vec<f32>,
    wide: Vec<f32>,
    see: Lin,
    score: Vec<Layer>,
    was: Lin,
    hand: Vec<Layer>,
    end: Norm,
    dice: Vec<[Lin; 2]>,
}

/// What is likely for a number: how much of each bell, where it is and how wide (as logarithms).
type Bells = [[f32; MIX]; 3];

impl Net {
    pub fn read(file: &[u8]) -> Option<Net> {
        let mut all = file.strip_prefix(b"PRODHND1")?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let mut take = |n: usize| -> Option<Vec<f32>> {
            let some: Vec<f32> = all.by_ref().take(n).filter(|x| x.is_finite()).collect();
            (some.len() == n).then_some(some)
        };
        fn lin(take: &mut impl FnMut(usize) -> Option<Vec<f32>>, from: usize, to: usize) -> Option<Lin> {
            let rows = take(from * to)?;
            Some(Lin { w: (0..from).flat_map(|i| (0..to).map(move |o| (o, i))).map(|(o, i)| rows[o * from + i]).collect(), b: take(to)? })
        }
        fn norm(take: &mut impl FnMut(usize) -> Option<Vec<f32>>) -> Option<Norm> {
            Some(Norm { w: take(WIDE)?, b: take(WIDE)? })
        }
        fn layer(take: &mut impl FnMut(usize) -> Option<Vec<f32>>) -> Option<Layer> {
            Some(Layer { near: take(HEADS * (2 * NEAR + 1))?, a: norm(take)?, b: norm(take)?, q: lin(take, WIDE, 3 * WIDE)?, o: lin(take, WIDE, WIDE)?, f: [lin(take, WIDE, 2 * WIDE)?, lin(take, 2 * WIDE, WIDE)?] })
        }
        let t = &mut take;
        let net = Net {
            mid: t(SAID)?,
            wide: t(SAID)?,
            see: lin(t, SEEN, WIDE)?,
            score: vec![layer(t)?, layer(t)?],
            was: lin(t, 2 * SAID, WIDE)?,
            hand: vec![layer(t)?, layer(t)?],
            end: norm(t)?,
            dice: (0..SAID).map(|i| Some([lin(t, WIDE + 2 * i, INSIDE)?, lin(t, INSIDE, 3 * MIX)?])).collect::<Option<_>>()?,
        };
        all.next().is_none().then_some(net)
    }

    /// What it understands of all that is written, before anybody plays.
    fn score(&self, seen: &[[f32; SEEN]]) -> Vec<Row> {
        let mut x: Vec<Row> = seen.iter().map(|s| { let mut o = [0.0; WIDE]; self.see.put(s, &mut o); o }).collect();
        for l in &self.score {
            let asked: Vec<_> = x.iter().map(|x| l.ask(x)).collect();
            x = x.iter().enumerate().map(|(i, x)| l.go(x, &asked, i, i.saturating_sub(NEAR))).collect();
        }
        x
    }

    fn bells(&self, i: usize, h: &Row, y: &[f32; SAID], has: &[bool; SAID]) -> Bells {
        let mut x = [0.0; WIDE + 2 * SAID];
        x[..WIDE].copy_from_slice(h);
        x[WIDE..WIDE + i].copy_from_slice(&y[..i]);
        (0..i).for_each(|k| x[WIDE + i + k] = has[k] as u8 as f32);
        let mut inside = [0.0; INSIDE];
        self.dice[i][0].put(&x[..WIDE + 2 * i], &mut inside);
        gelu(&mut inside);
        let mut out = [0.0; 3 * MIX];
        self.dice[i][1].put(&inside, &mut out);
        let mut bells: Bells = std::array::from_fn(|k| std::array::from_fn(|m| out[k * MIX + m]));
        let top = bells[0].iter().fold(f32::MIN, |m, x| m.max(*x));
        let all: f32 = bells[0].iter().map(|x| (x - top).exp()).sum();
        bells[0].iter_mut().for_each(|x| *x = (*x - top).exp() / all);
        bells[2].iter_mut().for_each(|x| *x = x.clamp(-4.0, 2.0));
        bells
    }

    /// Note after note: `say` decides what each one is, from what the network finds likely.
    fn follow(&self, score: &[Row], has: &[[bool; SAID]], mut say: impl FnMut(usize, usize, &Bells) -> f32) -> Vec<[f32; SAID]> {
        let mut asked: [Vec<[f32; 3 * WIDE]>; 2] = Default::default();
        let mut out: Vec<[f32; SAID]> = Vec::with_capacity(score.len());
        for (n, h) in score.iter().enumerate() {
            let mut was = [0.0; 2 * SAID];
            if n > 0 {
                was[..SAID].copy_from_slice(&out[n - 1]);
                (0..SAID).for_each(|k| was[SAID + k] = has[n - 1][k] as u8 as f32);
            }
            let mut x = [0.0; WIDE];
            self.was.put(&was, &mut x);
            x.iter_mut().zip(h).for_each(|(x, h)| *x += h);
            for (l, asked) in self.hand.iter().zip(&mut asked) {
                asked.push(l.ask(&x));
                x = l.go(&x, asked, n, n.saturating_sub(NEAR));
            }
            let x = self.end.put(&x);
            let mut y = [0.0; SAID];
            for i in 0..SAID {
                if has[n][i] {
                    y[i] = say(n, i, &self.bells(i, &x, &y, &has[n]));
                }
            }
            out.push(y);
        }
        out
    }

    /// How unlikely (in nats) it finds what somebody played: to compare it with where it learnt.
    pub fn nats(&self, seen: &[[f32; SEEN]], played: &[[Option<f32>; SAID]]) -> Vec<[f32; SAID]> {
        let has: Vec<[bool; SAID]> = played.iter().map(|p| p.map(|p| p.is_some())).collect();
        let mut out = vec![[0.0; SAID]; seen.len()];
        self.follow(&self.score(seen), &has, |n, i, b| {
            let y = played[n][i].unwrap_or(0.0);
            let much: f64 = (0..MIX).map(|m| {
                let z = (y - b[1][m]) as f64 * (-b[2][m] as f64).exp();
                b[0][m] as f64 * (-0.5 * z * z - b[2][m] as f64 - 0.918939).exp()
            }).sum();
            out[n][i] = -much.ln() as f32;
            y
        });
        out
    }
}

/// None if the file is not in this computer: then there are the dice of always.
fn net() -> Option<&'static Net> {
    static NET: OnceLock<Option<Net>> = OnceLock::new();
    NET.get_or_init(|| Net::read(&crate::library::file(FILE)?)).as_ref()
}

/// A note as a score has it. Beats and lengths are in beats.
#[derive(Clone, Copy, Debug, Default)]
pub struct Written {
    pub string: usize,
    pub fret: f64,
    pub key: f64,
    pub beat: f64,
    pub length: f64,
    pub tempo: f64,
    /// Which stroke, its place in it from the low string, and how many they are.
    pub chord: usize,
    pub place: usize,
    pub many: usize,
    pub tied: bool,
    pub triplets: bool,
    pub solo: bool,
}

/// The same numbers, in the same order, as `written` in `train.py`.
pub fn seen(notes: &[Written]) -> Vec<[f32; SEEN]> {
    let mut strokes: Vec<(usize, f64)> = notes.iter().map(|n| (n.chord, n.beat)).collect();
    strokes.dedup_by_key(|s| s.0);
    let mut last: [Option<usize>; 6] = [None; 6];
    let mut which = 0;
    notes.iter().enumerate().map(|(i, n)| {
        which += (i > 0 && notes[i - 1].chord != n.chord) as usize;
        let gap = |a: usize, b: usize| strokes[b].1 - strokes[a].1;
        let since = if which > 0 { gap(which - 1, which) } else { 4.0 };
        let after = if which + 1 < strokes.len() { gap(which, which + 1) } else { 4.0 };
        let (same, jump) = last[n.string].map_or((4.0, 0.0), |l| (n.beat - notes[l].beat, n.key - notes[l].key));
        last[n.string] = Some(i);
        let leap = if i > 0 { n.key - notes[i - 1].key } else { 0.0 };
        let second = 60.0 / n.tempo;
        let log = |x: f64| x.max(0.02).ln();
        let is = |x: bool| x as u8 as f64;
        let turn = |x: f64| (x * std::f64::consts::TAU).sin_cos();
        let (a, b, c) = (turn(n.beat), turn(n.beat * 2.0), turn(n.beat / 4.0));
        let rest = [
            n.fret / 10.0, is(n.fret == 0.0), log(n.length), log(n.length * second), log(since * second), log(after * second), log(same * second), jump / 5.0, leap / 12.0,
            n.many as f64 / 3.0, n.place as f64 / 3.0, is(n.many == 1), is(n.place == 0), is(n.triplets), second.ln(), is(n.tied), is(n.solo), a.0, a.1, b.0, b.1, c.0, c.1,
        ];
        std::array::from_fn(|k| if k < 6 { is(n.string == k) as f32 } else { rest[k - 6] as f32 })
    }).collect()
}

fn mixed(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// What of a module makes that its notes are played in another way.
pub fn asks(module: &Module) -> [f32; 6] {
    if module.kind != "real_guitar" {
        return [0.0; 6];
    }
    let get = |key: &str| module.spec().param(key).map_or(0.0, |p| module.get(p));
    let much = get("person");
    if much <= 0.0 { [0.0; 6] } else { [much, get("take"), get("two"), get("low"), get("hand"), get("ties").min(1.0)] }
}

/// The notes of the clips of a guitar, each with where its clip starts, as somebody plays them.
/// Empty if nobody does.
pub fn play(module: &Module, clips: &[(f64, Vec<Note>)], time: &Time) -> Vec<Vec<Option<Played>>> {
    let [much, take, two, low, home, ties] = asks(module);
    let none = Vec::new;
    if much <= 0.0 {
        return none();
    }
    let Some(net) = net() else { return none() };
    let mut notes: Vec<(f64, u8, f64, (usize, usize))> = clips.iter().enumerate().flat_map(|(c, (start, notes))| notes.iter().enumerate().map(move |(i, n)| (start + n.step as f64, n.pitch, n.len as f64, (c, i)))).filter(|n| !(12..=20).contains(&n.1)).collect();
    // nobody writes so much; something else did
    if notes.is_empty() || notes.len() > 20_000 {
        return none();
    }
    notes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let key = {
        let numbers = notes.iter().flat_map(|n| [n.0.to_bits(), n.1 as u64, n.2.to_bits(), time.bpm(n.0).to_bits(), (n.3.0 as u64) << 32 | n.3.1 as u64]);
        numbers.chain([much, take, two, low, home, ties].map(|x| x.to_bits() as u64)).fold(0, |k, x| mixed(k ^ x).wrapping_add(0x9e37_79b9_7f4a_7c15))
    };
    // a plan is made each time that something moves, and nearly always these are the same
    static KEPT: Mutex<Vec<(u64, Arc<Vec<Vec<Option<Played>>>>)>> = Mutex::new(Vec::new());
    let kept = || KEPT.lock().unwrap_or_else(|e| e.into_inner());
    {
        let mut kept = kept();
        if let Some(at) = kept.iter().position(|k| k.0 == key) {
            let one = kept.remove(at);
            kept.push(one);
            return kept[kept.len() - 1].1.as_ref().clone();
        }
    }
    let out = asked(net, &notes, clips, time, [much, take, two, low, home, ties].map(f64::from));
    let mut kept = kept();
    if kept.len() >= 48 {
        kept.remove(0);
    }
    kept.push((key, Arc::new(out.clone())));
    out
}

fn asked(net: &Net, notes: &[(f64, u8, f64, (usize, usize))], clips: &[(f64, Vec<Note>)], time: &Time, [much, take, two, low, home, ties]: [f64; 6]) -> Vec<Vec<Option<Played>>> {
    let mut out: Vec<Vec<Option<Played>>> = clips.iter().map(|c| vec![None; c.1.len()]).collect();
    // what is written on the grid of sixteenths or on that of triplets, whoever moved it a little
    let on = |step: f64, each: f64| (step - (step / each).round() * each).abs();
    let strokes: Vec<&[(f64, u8, f64, (usize, usize))]> = notes.chunk_by(|a, b| (a.0 - b.0).abs() < 1e-3).collect();
    let triplets = strokes.iter().filter(|s| on(s[0].0, 1.0) > 0.2 && on(s[0].0, 4.0 / 3.0) < 0.1).count() * 6 > strokes.len();
    let grid = |step: f64| [1.0, 4.0 / 3.0].into_iter().find(|&g| on(step, g) < 0.2).map_or(step, |g| (step / g).round() * g);
    let alone = strokes.iter().filter(|s| s.len() == 1).count();
    let short = strokes.windows(2).filter(|w| w[0][0].0 + w[0][0].2 < w[1][0].0 + 1.0).count();
    let solo = alone * 10 > strokes.len() * 8 && short * 10 >= strokes.len().saturating_sub(1) * 7 && notes.iter().map(|n| n.1 as usize).sum::<usize>() > 57 * notes.len();
    let open = tuning(low);
    let mut hand = home;
    let mut written = Vec::with_capacity(notes.len());
    // of each one of those: its stroke, and which of its notes
    let mut who = Vec::with_capacity(notes.len());
    let mut last: Option<(f64, f64, u8, usize)> = None;
    for (chord, stroke) in strokes.iter().enumerate() {
        let few = &stroke[..stroke.len().min(6)];
        let mut keys = [0; 6];
        few.iter().enumerate().for_each(|(i, n)| keys[i] = n.1);
        let keys = &keys[..few.len()];
        let mut fingers = Fingers { open, hand, home, held: [None; 6] };
        let mut put = fingers.choose(keys);
        let start = few[0].0;
        let tied = last.filter(|l| ties > 0.0 && few.len() == 1 && l.1 > start + 0.05 && l.2 != keys[0] && l.2.abs_diff(keys[0]) <= 12 && l.3 < 6);
        if let Some(l) = tied.filter(|l| (0.0..=22.0).contains(&(keys[0] as f64 - open[l.3]))) {
            put[0] = l.3;
        }
        fingers.go(keys, &put);
        hand = fingers.hand;
        last = Some((start, few.iter().fold(0.0, |m, n| n.2.max(m)) + start, keys[0], if few.len() == 1 { put[0] } else { 6 }));
        let mut order: Vec<usize> = (0..few.len()).collect();
        order.sort_by_key(|&i| put[i]);
        let beat = grid(start) / 4.0;
        let each = if triplets { 3.0 } else { 4.0 };
        let tempo = time.bpm(start).max(1.0);
        let many = few.len();
        let mut mine: Vec<_> = order.iter().enumerate().map(|(place, &i)| (Written {
            string: put[i], fret: (keys[i] as f64 - open[put[i]]).max(0.0), key: keys[i] as f64, beat, length: (few[i].2 / 4.0 * each).round().max(1.0) / each,
            tempo, chord, place, many, tied: tied.is_some(), triplets, solo,
        }, (chord, i))).collect();
        // it learnt them as they came: between the eighths the hand goes up
        if (beat * 4.0).round().rem_euclid(2.0) == 1.0 {
            mine.reverse();
        }
        mine.into_iter().for_each(|(w, k)| (written.push(w), who.push(k)).1);
    }
    let score = net.score(&seen(&written));
    let has: Vec<[bool; SAID]> = written.iter().map(|w| std::array::from_fn(|i| match i {
        LATE => w.place == 0,
        STRUM => w.many > 1,
        _ => true,
    })).collect();
    let players = if two > 0.5 { 2 } else { 1 };
    let mut late = vec![[0.0f64; 2]; strokes.len()];
    let mut hands = vec![[Hand::default(); 2]; written.len()];
    for p in 0..players {
        let seed = mixed(take as u64 * 2 + p as u64 + 77);
        let said = net.follow(&score, &has, |n, i, bells| {
            // the same note throws always the same dice, whatever there is far from it
            let w = &written[n];
            let mut dice = Noise::new(mixed(seed ^ mixed((w.beat * 96.0).round() as u64) ^ ((w.key as u64) << 8 | i as u64)) as u32 | 1);
            let mut uni = || (dice.tick() * 0.5 + 0.5).clamp(1e-9, 1.0);
            (0..4).for_each(|_| { uni(); });
            let mut left = uni() as f32;
            let m = bells[0].iter().position(|b| { left -= b; left <= 0.0 }).unwrap_or(MIX - 1);
            let bell = (-2.0 * uni().ln()).sqrt() * (uni() * std::f64::consts::TAU).cos();
            (bells[1][m] as f64 + bells[2][m].exp() as f64 * bell) as f32
        });
        let real = |n: usize, i: usize| (said[n][i].clamp(-3.0, 3.0) * net.wide[i] + net.mid[i]) as f64;
        let middle = |mut v: Vec<f64>| {
            v.sort_unstable_by(f64::total_cmp);
            v.get(v.len() / 2).copied().unwrap_or(0.0)
        };
        let first = |n: &usize| written[*n].place == 0;
        let usual = middle((0..written.len()).filter(first).map(|n| real(n, LATE)).collect());
        let strong = middle((0..written.len()).map(|n| real(n, FORCE)).collect());
        let mut soonest = vec![f64::MAX; strokes.len()];
        for n in 0..written.len() {
            if has[n][LATE] {
                late[written[n].chord][p] = (real(n, LATE) - usual) * CALM_LATE * much / 1000.0;
            }
            let strum = if has[n][STRUM] { real(n, STRUM).max(0.0) } else { 0.0 };
            soonest[written[n].chord] = soonest[written[n].chord].min(strum);
            hands[n][p] = Hand { wait: strum as f32, force: ((real(n, FORCE) - strong) * CALM_FORCE * much) as f32, cents: (real(n, SETTLE) * much) as f32 };
        }
        for n in 0..written.len() {
            hands[n][p].wait = ((hands[n][p].wait as f64 - soonest[written[n].chord]) * much / 1000.0) as f32;
        }
    }
    // the plan moves a stroke to when the first of both plays it, and the other waits
    let steps: Vec<f64> = strokes.iter().zip(&mut late).map(|(s, late)| {
        let soon = if players == 2 { late[0].min(late[1]) } else { late[0] };
        let each = 15.0 / time.bpm(s[0].0).max(1.0);
        late.iter_mut().for_each(|l| *l = (*l - soon).max(0.0));
        (soon / each).clamp(-1.0, 1.0)
    }).collect();
    let mut put = |chord: usize, i: usize, mut hands: [Hand; 2]| {
        let (start, _, len, (c, k)) = strokes[chord][i];
        hands.iter_mut().zip(late[chord]).for_each(|(h, l)| h.wait += l as f32);
        // what was tied to the next one goes on being it, and what had a hole keeps it
        let end = start + len;
        let next = strokes.partition_point(|s| s[0].0 < end - 0.7).max(chord + 1);
        let other = (next..strokes.len().min(next + 3)).min_by(|a, b| (strokes[*a][0].0 - end).abs().total_cmp(&(strokes[*b][0].0 - end).abs())).filter(|&s| (strokes[s][0].0 - end).abs() < 0.7);
        let len = len + other.map_or(0.0, |s| steps[s] - steps[chord]);
        out[c][k] = Some(Played { shift: steps[chord], len: len.max(0.1), hands });
    };
    for (n, &(chord, i)) in who.iter().enumerate() {
        put(chord, i, hands[n]);
    }
    for (chord, s) in strokes.iter().enumerate() {
        (6..s.len()).for_each(|i| put(chord, i, [Hand::default(); 2]));
    }
    out
}

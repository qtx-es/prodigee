//! The network that sings. It is given somebody singing a few seconds, with the
//! words and notes of that, and other words and notes, and it goes on as they would.
//! What it makes is the spectrum of the voice, and another part turns it into sound.

use crate::net::{Around, Linear, Norm, Rows, Weights, attend, gelu, silu};
use crate::weights::Store;
use rayon::prelude::*;
use std::f32::consts::PI;

pub const RATE: usize = 24000;
/// Samples of a moment: there are 50 in a second.
pub const HOP: usize = 480;
const LONG: usize = 1920;
const BINS: usize = LONG / 2 + 1;
/// Bands of the spectrum.
pub const MEL: usize = 128;
const HEADS: usize = 16;
const LAYERS: usize = 22;
/// How the spectrum is centred for the network.
const MIDDLE: f32 = 4.92;
const SPREAD: f32 = 8.14;

/// A piece that looks around, thinks and adds what it thought.
struct Block {
    around: Around,
    norm: Norm,
    wide: Linear,
    back: Linear,
    /// How much of it is added, for each column.
    gain: Vec<f32>,
    /// The columns compete: of the ones that read the text only.
    race: Option<(Vec<f32>, Vec<f32>)>,
}

impl Block {
    fn go(&self, x: &mut Rows) {
        let mut h = self.around.go(x);
        self.norm.go(&mut h);
        let mut h = self.wide.go(&h);
        h.each(gelu);
        if let Some((gamma, beta)) = &self.race {
            let mut long = vec![0f32; h.wide];
            h.x.chunks_exact(h.wide).for_each(|r| long.iter_mut().zip(r).for_each(|(l, x)| *l += x * x));
            long.iter_mut().for_each(|l| *l = l.sqrt());
            let mean = long.iter().sum::<f32>() / long.len() as f32 + 1e-6;
            let wide = h.wide;
            h.x.par_chunks_exact_mut(wide).for_each(|r| {
                for (i, x) in r.iter_mut().enumerate() {
                    *x += gamma[i] * *x * long[i] / mean + beta[i];
                }
            });
        }
        let mut h = self.back.go(&h);
        if !self.gain.is_empty() {
            let wide = h.wide;
            h.x.par_chunks_exact_mut(wide).for_each(|r| r.iter_mut().zip(&self.gain).for_each(|(x, g)| *x *= g));
        }
        x.add(&h);
    }
}

struct Twice(Linear, Linear);

impl Twice {
    fn go(&self, x: &Rows) -> Rows {
        let mut h = self.0.go(x);
        h.each(silu);
        self.1.go(&h)
    }
}

struct Layer {
    before: Linear,
    after: Linear,
    q: Linear,
    k: Linear,
    v: Linear,
    o: Linear,
    gate: Linear,
    up: Linear,
    down: Linear,
}

/// The same power for all the moments, and the columns as the time asks.
fn level(how: &Linear, x: &Rows, time: &Rows) -> Rows {
    let gain = how.go(time);
    let mut y = x.clone();
    let wide = y.wide;
    y.x.par_chunks_exact_mut(wide).for_each(|r| {
        let k = 1.0 / (r.iter().map(|x| x * x).sum::<f32>() / wide as f32 + 1e-6).sqrt();
        r.iter_mut().zip(&gain.x).for_each(|(x, g)| *x *= k * g);
    });
    y
}

/// What a language that was taught later adds to a layer: narrow, so it is little.
struct Hint(Linear, Linear);

impl Hint {
    /// What the layer gives, and this with it.
    fn with(hint: Option<&Hint>, layer: &Linear, x: &Rows) -> Rows {
        let mut y = layer.go(x);
        if let Some(Hint(down, up)) = hint {
            y.add(&up.go(&down.go(x)));
        }
        y
    }
}

/// The parts of a layer that have a hint, in the order in which they are used.
const HINTED: [&str; 6] = ["self_attn.q_proj", "self_attn.k_proj", "self_attn.v_proj", "self_attn.o_proj", "mlp.gate_proj", "mlp.down_proj"];

/// What reads the words. Each language has its own, and all the rest is the same but
/// for a few hints.
struct Reader {
    /// Of each layer, one after another; none in the first language.
    hints: Vec<Hint>,
    sounds: Rows,
    /// The number of its first sound.
    from: usize,
    blocks: Vec<Block>,
    open: Linear,
}

pub struct Model {
    readers: Vec<Reader>,
    notes: Rows,
    kinds: Rows,
    hertz: Rows,
    cond: Twice,
    inside: Twice,
    time: Twice,
    stride: Linear,
    layers: Vec<Layer>,
    last: Linear,
    outside: Twice,
    first: Linear,
    first_norm: Norm,
    voice: Vec<Block>,
    last_norm: Norm,
    head: Linear,
    window: Vec<f32>,
    bands: Linear,
    /// From a spectrum to its samples.
    turn: Linear,
}

/// What is sung, or what is given as an example: a sound for each piece of the words,
/// and which of them is in each moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub sounds: Vec<u16>,
    pub notes: Vec<u8>,
    pub kinds: Vec<u8>,
    pub places: Vec<u32>,
    /// The pitch of each moment in hertz, 0 where there is none; empty to let the
    /// network choose it from the notes.
    pub hertz: Vec<f32>,
}

/// Somebody singing: the spectrum, and what it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Example {
    pub score: Score,
    pub mel: Rows,
}

fn moment(t: f32) -> [f32; 1024] {
    let mut e = [0.0; 1024];
    for i in 0..512 {
        let a = t * (i as f32 * -(10000f32.ln() / 511.0)).exp();
        (e[i], e[512 + i]) = a.sin_cos();
    }
    e
}

/// In steps of 20 cents, from a C1.
fn step(hertz: f32) -> usize {
    if hertz <= 0.0 { 0 } else { ((60.0 * (hertz.max(32.703_197) / 32.703_197).log2()).round_ties_even() + 1.0).clamp(1.0, 360.0) as usize }
}

/// The parts of a piece; `race` is only of those that read.
fn block(s: &mut Store, k: String, race: bool) -> Result<Block, String> {
    Ok(Block {
        around: Around { w: s.whole(&format!("{k}.dwconv.weight"))?, bias: s.whole(&format!("{k}.dwconv.bias"))? },
        norm: s.norm(&format!("{k}.norm"))?,
        wide: s.linear(&format!("{k}.pwconv1"))?,
        back: s.linear(&format!("{k}.pwconv2"))?,
        gain: if race { Vec::new() } else { s.whole(&format!("{k}.gamma"))? },
        race: if race { Some((s.whole(&format!("{k}.grn.gamma"))?, s.whole(&format!("{k}.grn.beta"))?)) } else { None },
    })
}

impl Reader {
    fn new(s: &mut Store, from: usize) -> Result<Reader, String> {
        let names = (0..if from > 0 { LAYERS } else { 0 }).flat_map(|i| HINTED.map(|part| format!("cfm_decoder.model.diff_estimator.layers.{i}.{part}")));
        let hints = names.map(|k| Ok(Hint(s.plain(&format!("{k}.down"))?, s.plain(&format!("{k}.up"))?))).collect::<Result<_, String>>()?;
        Ok(Reader { hints, sounds: s.rows("note_text_encoder.weight")?, from, blocks: (0..4).map(|i| block(s, format!("preflow.{i}"), true)).collect::<Result<_, _>>()?, open: s.linear("cfm_decoder.model.cond_emb")? })
    }
}

impl Model {
    pub fn new(s: &mut Store) -> Result<Model, String> {
        let twice = |s: &mut Store, k: &str| Ok::<_, String>(Twice(s.linear(&format!("{k}.0"))?, s.linear(&format!("{k}.2"))?));
        const D: &str = "cfm_decoder.model.diff_estimator";
        const V: &str = "vocoder.model.backbone";
        let layers = (0..LAYERS).map(|i| {
            let mut l = |part: &str| s.linear(&format!("{D}.layers.{i}.{part}"));
            Ok(Layer { before: l("input_layernorm.to_weight")?, after: l("post_attention_layernorm.to_weight")?, q: l("self_attn.q_proj")?, k: l("self_attn.k_proj")?, v: l("self_attn.v_proj")?, o: l("self_attn.o_proj")?, gate: l("mlp.gate_proj")?, up: l("mlp.up_proj")?, down: l("mlp.down_proj")? })
        }).collect::<Result<_, String>>()?;
        let mut turn = vec![0f32; LONG * BINS * 2];
        turn.par_chunks_exact_mut(BINS * 2).enumerate().for_each(|(i, r)| {
            for b in 0..BINS {
                let (sin, cos) = (2.0 * std::f64::consts::PI * ((b * i) % LONG) as f64 / LONG as f64).sin_cos();
                let k = if b == 0 || b == BINS - 1 { 1.0 } else { 2.0 } / LONG as f64;
                (r[b], r[BINS + b]) = ((cos * k) as f32, (-sin * k) as f32);
            }
        });
        // the first layer of the voice looks at seven moments at once
        let w = s.whole(&format!("{V}.embed.weight"))?;
        let first = Linear { into: MEL * 7, out: w.len() / (MEL * 7), weights: Weights::Whole(w), bias: s.whole(&format!("{V}.embed.bias"))? };
        Ok(Model {
            readers: vec![Reader::new(s, 0)?],
            notes: s.rows("note_pitch_encoder.weight")?,
            kinds: s.rows("note_type_encoder.weight")?,
            hertz: s.rows("f0_encoder.weight")?,
            cond: twice(s, &format!("{D}.cond_mlp"))?,
            inside: twice(s, &format!("{D}.mel_mlp"))?,
            time: twice(s, &format!("{D}.diff_step_mlp"))?,
            stride: s.linear(&format!("{D}.interval"))?,
            layers,
            last: s.linear(&format!("{D}.norm.to_weight"))?,
            outside: twice(s, &format!("{D}.mel_out_mlp"))?,
            first,
            first_norm: s.norm(&format!("{V}.norm"))?,
            voice: (0..30).map(|i| block(s, format!("{V}.convnext.{i}"), false)).collect::<Result<_, _>>()?,
            last_norm: s.norm(&format!("{V}.final_layer_norm"))?,
            head: s.linear("vocoder.model.head.out")?,
            window: s.whole("vocoder.model.head.istft.window")?,
            bands: s.linear("mel.model.mel_basis")?,
            turn: Linear { into: BINS * 2, out: LONG, weights: Weights::Whole(turn), bias: Vec::new() },
        })
    }

    /// One more language, whose own sounds start at this number.
    pub fn learn(&mut self, s: &mut Store, from: usize) -> Result<(), String> {
        self.readers.push(Reader::new(s, from)?);
        Ok(())
    }

    /// What is known of each moment, of the example and then of the song.
    pub fn read(&self, example: &Score, song: &Score, language: usize) -> Rows {
        let reader = &self.readers[language];
        let mut x = Rows::new(example.sounds.len() + song.sounds.len(), self.notes.wide);
        for (i, k) in example.sounds.iter().chain(&song.sounds).enumerate() {
            let k = *k as usize;
            x.row_mut(i).copy_from_slice(if k >= reader.from { reader.sounds.row(k - reader.from) } else { self.readers[0].sounds.row(k) });
        }
        let all = |f: fn(&Score) -> Vec<usize>| f(example).into_iter().chain(f(song));
        for (rows, which) in [(&self.notes, all(|s| s.notes.iter().map(|x| *x as usize).collect())), (&self.kinds, all(|s| s.kinds.iter().map(|x| *x as usize).collect()))] {
            for (i, k) in which.enumerate() {
                x.row_mut(i).iter_mut().zip(rows.row(k)).for_each(|(x, y)| *x += y);
            }
        }
        reader.blocks.iter().for_each(|b| b.go(&mut x));
        let mut y = Rows::new(example.places.len() + song.places.len(), x.wide);
        let mut at = 0;
        for (score, from) in [(example, 0), (song, example.sounds.len())] {
            for (i, place) in score.places.iter().enumerate() {
                let pitch = self.hertz.row(step(score.hertz.get(i).copied().unwrap_or(0.0)));
                y.row_mut(at).iter_mut().zip(x.row(from + *place as usize)).zip(pitch).for_each(|((y, x), p)| *y = x + p);
                at += 1;
            }
        }
        self.cond.go(&reader.open.go(&y))
    }

    /// Where the noise has to go, from a moment of the way and for a stretch of it.
    fn way(&self, x: &Rows, cond: &Rows, language: usize, t: f32, h: f32) -> Rows {
        let mut x = self.inside.go(x);
        x.add(cond);
        let mut time = self.time.go(&Rows { wide: 1024, x: moment(t).to_vec() });
        let zero = moment(0.0);
        time.add(&self.stride.go(&Rows { wide: 1024, x: moment(h).iter().zip(zero).map(|(a, b)| a - b).collect() }));
        for (l, i) in self.layers.iter().zip(0..) {
            let go = |part: usize, layer: &Linear, x: &Rows| Hint::with(self.readers[language].hints.get(i * HINTED.len() + part), layer, x);
            let y = level(&l.before, &x, &time);
            let (mut q, mut k, v) = (go(0, &l.q, &y), go(1, &l.k, &y), go(2, &l.v, &y));
            x.add(&go(3, &l.o, &attend(&mut q, &mut k, &v, HEADS, 10000.0)));
            let y = level(&l.after, &x, &time);
            let mut gate = go(4, &l.gate, &y);
            gate.each(silu);
            let up = l.up.go(&y);
            gate.x.par_chunks_mut(4096).zip(up.x.par_chunks(4096)).for_each(|(a, b)| a.iter_mut().zip(b).for_each(|(a, b)| *a *= b));
            x.add(&go(5, &l.down, &gate));
        }
        self.outside.go(&level(&self.last, &x, &time))
    }

    /// The spectrum of the song. `noise` has as many moments as it, and is where it
    /// starts: with another one it is sung in another way. `go_on` is told how much is
    /// done, and says whether somebody still wants it.
    pub fn sing(&self, example: &Example, song: &Score, language: usize, noise: Rows, steps: usize, go_on: &dyn Fn(f32) -> bool) -> Option<Rows> {
        let cond = self.read(&example.score, song, language);
        let from = example.mel.x.len();
        let mut x = example.mel.clone();
        x.x.extend(noise.x);
        let h = 1.0 / steps as f32;
        for i in 0..steps {
            if !go_on(i as f32 * h) {
                return None;
            }
            let y = self.way(&x, &cond, language, i as f32 * h, h);
            x.x[from..].iter_mut().zip(&y.x[from..]).for_each(|(x, y)| *x += h * y);
        }
        Some(Rows { wide: MEL, x: x.x.split_off(from) })
    }

    /// The sound of a spectrum, 480 samples for each moment.
    pub fn sound(&self, mel: &Rows) -> Vec<f32> {
        let n = mel.len();
        let mut seven = Rows::new(n, MEL * 7);
        for i in 0..n {
            for k in 0..7 {
                if let Some(at) = (i + k).checked_sub(3).filter(|at| *at < n) {
                    (0..MEL).for_each(|c| seven.x[i * MEL * 7 + c * 7 + k] = mel.x[at * MEL + c]);
                }
            }
        }
        let mut x = self.first.go(&seven);
        self.first_norm.go(&mut x);
        self.voice.iter().for_each(|b| b.go(&mut x));
        self.last_norm.go(&mut x);
        let mut s = self.head.go(&x);
        s.x.par_chunks_exact_mut(BINS * 2).for_each(|r| {
            let (a, p) = r.split_at_mut(BINS);
            a.iter_mut().zip(p).for_each(|(a, p)| {
                let (sin, cos) = p.sin_cos();
                let much = a.exp().min(100.0);
                (*a, *p) = (much * cos, much * sin);
            });
        });
        let grains = self.turn.go(&s);
        let mut out = vec![0f32; n * HOP + LONG];
        let mut sum = vec![0f32; n * HOP + LONG];
        for i in 0..n {
            for (k, (y, w)) in grains.row(i).iter().zip(&self.window).enumerate() {
                out[i * HOP + k] += y * w;
                sum[i * HOP + k] += w * w;
            }
        }
        let cut = (LONG - HOP) / 2;
        (cut..cut + n * HOP).map(|i| out[i] / sum[i].max(1e-9)).collect()
    }

    /// The spectrum of a sound at 24 kHz.
    pub fn listen(&self, x: &[f32]) -> Rows {
        let n = x.len() / HOP;
        let cut = (LONG - HOP) as isize / 2;
        let last = x.len() as isize - 1;
        let mut grains = Rows::new(n, LONG);
        for i in 0..n {
            for (k, y) in grains.row_mut(i).iter_mut().enumerate() {
                let at = (i * HOP + k) as isize - cut;
                let at = if at < 0 { -at } else if at > last { 2 * last - at } else { at };
                let w = 0.5 - 0.5 * (2.0 * PI * k as f32 / LONG as f32).cos();
                *y = x[at.clamp(0, last) as usize] * w;
            }
        }
        // the way back of `turn` is itself on its side
        let Weights::Whole(turn) = &self.turn.weights else { unreachable!("it was made whole") };
        let mut there = vec![0f32; turn.len()];
        there.par_chunks_exact_mut(LONG).enumerate().for_each(|(b, r)| {
            let k = if matches!(b % BINS, 0 | 960) { 1.0 } else { 0.5 } * LONG as f32;
            r.iter_mut().enumerate().for_each(|(i, y)| *y = turn[i * BINS * 2 + b] * k);
        });
        let s = Linear { into: LONG, out: BINS * 2, weights: Weights::Whole(there), bias: Vec::new() }.go(&grains);
        let much = Rows { wide: BINS, x: s.x.chunks_exact(BINS * 2).flat_map(|r| (0..BINS).map(|b| (r[b].powi(2) + r[BINS + b].powi(2) + 1e-9).sqrt())).collect() };
        let mut mel = self.bands.go(&much);
        mel.each(|x| *x = (x.max(1e-5).ln() + MIDDLE) / SPREAD.sqrt());
        mel
    }
}

//! Blocks: parts of the song that are written once and placed many times. While
//! one is looked at, its clips take the place of those of the song in the
//! tracks, so everything that edits, records or plays them works the same.

use crate::ops::Op;
use crate::project::*;
use crate::time::Time;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// How many there can be.
pub const BLOCKS: u32 = 32;
/// Four bars, in steps.
const LEN: f32 = 64.0;

/// What a track has in a block, or in the song while a block is looked at.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strip {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<Clip>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub lanes: BTreeMap<String, Vec<Point>>,
}

type Tracks = BTreeMap<String, Strip>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// From 1 to `BLOCKS`.
    pub block: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<u8>,
    /// Steps until it starts again. What is after them is not heard.
    pub len: f32,
    /// By module. Empty while it is looked at: then the modules have them.
    #[serde(default)]
    pub tracks: Tracks,
}

impl Block {
    fn new(block: u32) -> Self {
        Block { block, name: None, color: None, len: LEN, tracks: Tracks::new() }
    }

    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| format!("Block {}", self.block))
    }

    pub fn paint(&self) -> u8 {
        self.color.unwrap_or(((self.block.max(1) - 1) * 3 % COLORS as u32) as u8)
    }
}

/// A block in the song, as many times as fit in `len`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub place: u32,
    pub block: u32,
    pub start: f32,
    pub len: f32,
    /// Steps of the block that are skipped at the beginning.
    #[serde(default)]
    pub offset: f32,
    /// What does not sound here: `module` for its clips, `module.param` for the
    /// curve of a knob.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mute: Vec<String>,
}

impl Placed {
    pub fn end(&self) -> f32 {
        self.start + self.len
    }
}

/// The song, while a block is looked at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aside {
    pub block: u32,
    #[serde(rename = "loop")]
    looping: Loop,
    tempos: Vec<Point>,
    meters: Vec<Meter>,
    markers: Vec<Marker>,
    tracks: Tracks,
}

/// One of the times that a block sounds: its first step would be at `origin`,
/// and it is heard between `from` and `to`.
struct Turn<'a> {
    placed: &'a Placed,
    block: &'a Block,
    origin: f32,
    from: f32,
    to: f32,
}

/// What is left between two moments without what is under others, which are in
/// the order of their start.
fn left(from: f32, to: f32, over: impl Iterator<Item = (f32, f32)>) -> Vec<(f32, f32)> {
    let mut at = from;
    let mut free = Vec::new();
    for (a, b) in over.filter(|o| o.1 > from && o.0 < to).chain([(to, to)]) {
        if a.min(to) - at > 0.02 {
            free.push((at, a.min(to)));
        }
        at = at.max(b);
    }
    free
}

impl Clip {
    /// What it plays between two of its steps, as clips. `start` is where it is
    /// in the song.
    fn piece(&self, from: f32, to: f32, start: f32, time: &Time) -> Vec<Clip> {
        if from < 0.001 && to > self.len - 0.001 {
            return vec![Clip { start, ..self.clone() }];
        }
        let cut = |from: f32, to: f32, content| Clip { start: start + from, len: to - from, cycle: None, content, ..self.clone() };
        match &self.content {
            Content::Notes(_) => {
                let notes = crate::arrange::flat(self).into_iter().filter(|n| n.step >= from - 0.001 && n.step < to - 0.001);
                let notes = notes.map(|n| Note { step: (n.step - from).max(0.0), len: n.len.min(to - n.step).max(0.05), ..n }).collect();
                vec![cut(from, to, Content::Notes(notes))]
            }
            Content::Audio(sound) => {
                let inside = self.inside();
                let first = (from / inside + 1e-4).floor() as usize;
                let turns = (first..).map(|k| k as f32 * inside).take_while(|at| *at < to - 0.001);
                turns.map(|at| {
                    let (a, b) = (from.max(at), to.min(at + inside));
                    let late = time.seconds((start + a) as f64) - time.seconds((start + at) as f64);
                    let mut new = sound.later(late as f32);
                    // it comes in and goes out only at its own ends
                    if a > at + 0.001 {
                        new.fade_in = 0.0;
                    }
                    if b < (at + inside).min(self.len) - 0.001 {
                        new.fade_out = 0.0;
                    }
                    cut(a, b, Content::Audio(new))
                }).collect()
            }
        }
    }
}

impl Project {
    /// The block that is being looked at, instead of the song.
    pub fn viewing(&self) -> Option<&Block> {
        self.aside.as_ref().and_then(|a| self.block(a.block))
    }

    pub fn block(&self, n: u32) -> Option<&Block> {
        self.blocks.iter().find(|b| b.block == n)
    }

    pub fn free_block(&self) -> Option<u32> {
        (1..=BLOCKS).find(|n| self.block(*n).is_none())
    }

    pub fn free_place(&self) -> u32 {
        self.placed.iter().map(|p| p.place + 1).max().unwrap_or(1)
    }

    /// Those of the tracks, which stay empty.
    fn lift(&mut self) -> Tracks {
        let mut tracks = Tracks::new();
        for m in &mut self.modules {
            let strip = Strip { clips: std::mem::take(&mut m.clips), lanes: std::mem::take(&mut m.lanes) };
            if strip != Strip::default() {
                tracks.insert(m.id.clone(), strip);
            }
        }
        tracks
    }

    fn put(&mut self, mut tracks: Tracks) {
        for m in &mut self.modules {
            let strip = tracks.remove(&m.id).unwrap_or_default();
            (m.clips, m.lanes) = (strip.clips, strip.lanes);
        }
    }

    /// The tracks show a block, or the song again. One that is not there is made.
    pub(crate) fn look(&mut self, block: Option<u32>) -> Result<(), String> {
        if let Some(n) = block {
            self.need_block(n)?;
        }
        if self.aside.as_ref().map(|a| a.block) == block {
            return Ok(());
        }
        if let Some(aside) = self.aside.take() {
            let tracks = self.lift();
            if let Some(b) = self.blocks.iter_mut().find(|b| b.block == aside.block) {
                b.tracks = tracks;
            }
            (self.looping, self.tempos, self.meters, self.markers) = (aside.looping, aside.tempos, aside.meters, aside.markers);
            self.put(aside.tracks);
        }
        if let Some(n) = block {
            let song = self.lift();
            let b = self.need_block(n)?;
            let (len, tracks) = (b.len, std::mem::take(&mut b.tracks));
            // its bars are as the first ones of the song
            let meters = self.meters.iter().filter(|m| m.step == 0.0).copied().collect();
            self.aside = Some(Box::new(Aside {
                block: n,
                looping: std::mem::replace(&mut self.looping, Loop { on: false, start: 0.0, end: len }),
                tempos: std::mem::take(&mut self.tempos),
                meters: std::mem::replace(&mut self.meters, meters),
                markers: std::mem::take(&mut self.markers),
                tracks: song,
            }));
            self.put(tracks);
        }
        Ok(())
    }

    fn need_block(&mut self, n: u32) -> Result<&mut Block, String> {
        if !(1..=BLOCKS).contains(&n) {
            return Err(format!("the blocks go from 1 to {BLOCKS}, and there is no {n}"));
        }
        let at = self.blocks.partition_point(|b| b.block < n);
        if self.blocks.get(at).is_none_or(|b| b.block != n) {
            self.blocks.insert(at, Block::new(n));
        }
        Ok(&mut self.blocks[at])
    }

    pub(crate) fn set_block(&mut self, n: u32, name: &Option<String>, color: Option<u8>, len: Option<f32>) -> Result<(), String> {
        if len.is_some_and(|l| !(1.0..=4096.0).contains(&l)) {
            return Err("a block lasts from 1 to 4096 steps".into());
        }
        let b = self.need_block(n)?;
        crate::ops::look(&mut b.name, &mut b.color, name, &color);
        b.len = len.unwrap_or(b.len);
        Ok(())
    }

    /// The same as another one, in the place of what `new` had.
    pub(crate) fn copy_block(&mut self, n: u32, new: u32) -> Result<(), String> {
        let mut copy = self.block(n).ok_or_else(|| format!("there is no block {n}"))?.clone();
        if self.block(new).is_some() {
            return Err(format!("there is already a block {new}"));
        }
        if self.aside.as_ref().is_some_and(|a| a.block == n) {
            copy.tracks = self.clone().lift();
        }
        (copy.block, copy.color) = (new, None);
        copy.name = copy.name.map(|name| clean_name(&format!("{name} 2")));
        *self.need_block(new)? = copy;
        Ok(())
    }

    /// Also from the places where it was.
    pub(crate) fn remove_block(&mut self, n: u32) -> Result<(), String> {
        self.block(n).ok_or_else(|| format!("there is no block {n}"))?;
        if self.aside.as_ref().is_some_and(|a| a.block == n) {
            self.look(None)?;
        }
        self.blocks.retain(|b| b.block != n);
        self.placed.retain(|p| p.block != n);
        Ok(())
    }

    /// Makes a block of what the tracks have between two moments. The song stays
    /// as it was.
    pub(crate) fn gather_block(&mut self, n: u32, from: f32, to: f32) -> Result<(), String> {
        if self.aside.is_some() {
            return Err("a block is made of the song, and what is looked at is another block".into());
        }
        if self.block(n).is_some() {
            return Err(format!("there is already a block {n}"));
        }
        let (len, time) = (to - from, self.time());
        let mut tracks = Tracks::new();
        for m in &self.modules {
            let mut clips: Vec<Clip> = Vec::new();
            for c in &m.clips {
                let (a, b) = (from.max(c.start), to.min(c.end()));
                if b - a > 0.02 {
                    clips.extend(c.piece(a - c.start, b - c.start, c.start, &time));
                }
            }
            for (i, c) in clips.iter_mut().enumerate() {
                (c.clip, c.start) = (i as u32 + 1, (c.start - from).max(0.0));
            }
            if !clips.is_empty() {
                tracks.insert(m.id.clone(), Strip { clips, lanes: BTreeMap::new() });
            }
        }
        self.set_block(n, &None, None, Some(len))?;
        self.need_block(n)?.tracks = tracks;
        Ok(())
    }

    pub(crate) fn set_place(&mut self, new: Placed) -> Result<(), String> {
        let len = self.block(new.block).ok_or_else(|| format!("there is no block {}: make it first", new.block))?.len;
        if ![new.start, new.len].iter().all(|x| (0.0..=100_000.0).contains(x)) || !(-100_000.0..=1e6).contains(&new.offset) {
            return Err(format!("a block cannot start at {} and last {}", new.start, new.len));
        }
        let mut new = Placed { len: new.len.max(0.25), offset: if new.offset < 0.0 { new.offset.rem_euclid(len) } else { new.offset }, ..new };
        new.mute.sort();
        new.mute.dedup();
        self.placed.retain(|p| p.place != new.place);
        self.placed.push(new);
        self.placed.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.place.cmp(&b.place)));
        if self.placed.len() > 1000 {
            return Err("the blocks are placed at most 1000 times".into());
        }
        Ok(())
    }

    /// What was of a module that is no longer there.
    pub(crate) fn forget_in_blocks(&mut self, id: &str) {
        self.blocks.iter_mut().for_each(|b| _ = b.tracks.remove(id));
        if let Some(aside) = &mut self.aside {
            aside.tracks.remove(id);
        }
        let own = |m: &String| m.split('.').next() != Some(id);
        self.placed.iter_mut().for_each(|p| p.mute.retain(own));
    }

    /// The tempo of the song is only one, also from a block.
    pub(crate) fn forget_tempos(&mut self) {
        self.tempos.clear();
        if let Some(aside) = &mut self.aside {
            aside.tempos.clear();
        }
    }

    /// All the clips that there are, those that are not seen now too.
    pub fn every_clip(&self) -> impl Iterator<Item = &Clip> {
        let aside = self.aside.iter().flat_map(|a| a.tracks.values());
        let strips = self.blocks.iter().flat_map(|b| b.tracks.values()).chain(aside);
        self.modules.iter().flat_map(|m| &m.clips).chain(strips.flat_map(|s| &s.clips))
    }

    /// What comes from a file is checked as if it had been written now.
    pub(crate) fn check_blocks(&mut self) -> Result<(), String> {
        for b in std::mem::take(&mut self.blocks) {
            if self.block(b.block).is_some() {
                return Err(format!("there are two blocks {}", b.block));
            }
            self.set_block(b.block, &b.name, b.color, Some(b.len))?;
            self.need_block(b.block)?.tracks = b.tracks;
            self.look(Some(b.block))?;
            self.modules.iter_mut().try_for_each(Module::check)?;
            self.look(None)?;
        }
        for p in std::mem::take(&mut self.placed) {
            self.set_place(p)?;
        }
        Ok(())
    }

    /// Where the blocks sound, in order. Where two of them are, the last to start,
    /// and when it ends the other one goes on.
    fn turns(&self) -> Vec<Turn<'_>> {
        let mut turns = Vec::new();
        if self.blocks_off || self.aside.is_some() {
            return turns;
        }
        for (i, placed) in self.placed.iter().enumerate() {
            let Some(block) = self.block(placed.block) else { continue };
            // the block can be shorter now than when it was placed
            let first = placed.start - placed.offset % block.len;
            let over = self.placed[i + 1..].iter().take_while(|n| n.start < placed.end()).map(|n| (n.start, n.end()));
            for (from, to) in left(placed.start, placed.end(), over) {
                let k = ((from - first) / block.len).floor().max(0.0) as usize;
                let origins = (k..).map(|k| first + k as f32 * block.len).take_while(|o| *o < to - 0.001);
                turns.extend(origins.map(|origin| Turn { placed, block, origin, from: origin.max(from), to: (origin + block.len).min(to) }));
            }
        }
        turns.retain(|t| t.to - t.from > 0.001);
        turns.sort_by(|a, b| a.from.total_cmp(&b.from));
        turns
    }

    /// What the blocks play in a track, with the place of each one. The clips of
    /// the song go over them; those that a place silences are muted. Their numbers
    /// are free.
    pub fn from_blocks(&self, id: &str) -> Vec<(u32, Clip)> {
        let turns = self.turns();
        let Some(module) = self.module(id).filter(|_| !turns.is_empty()) else { return Vec::new() };
        let time = self.time();
        let over: Vec<(f32, f32)> = module.clips.iter().filter(|c| !c.mute).map(|c| (c.start, c.end())).collect();
        let mut free = module.free_clip();
        let mut all = Vec::new();
        for t in turns {
            let quiet = t.placed.mute.iter().any(|m| m == id);
            for c in t.block.tracks.get(id).into_iter().flat_map(|s| &s.clips).filter(|c| !c.mute) {
                let start = t.origin + c.start;
                let to = (c.end().min(t.block.len) + t.origin).min(t.to);
                for (from, to) in left(start.max(t.from), to, over.iter().copied()) {
                    for mut piece in c.piece(from - start, to - start, start, &time) {
                        (piece.clip, piece.mute) = (free, quiet);
                        free += 1;
                        all.push((t.placed.place, piece));
                    }
                }
            }
        }
        all
    }

    /// The curves that the blocks give to the knobs of a module that the song
    /// itself does not move. Between two blocks they stay where they were.
    fn curves_from_blocks(&self, module: &Module) -> BTreeMap<String, Vec<Point>> {
        let mut curves = BTreeMap::<String, Vec<Point>>::new();
        for t in self.turns() {
            for (key, points) in t.block.tracks.get(&module.id).into_iter().flat_map(|s| &s.lanes) {
                let Some(p) = module.spec().param(key).filter(|_| !module.lanes.contains_key(key)) else { continue };
                if t.placed.mute.iter().any(|m| m.split_once('.') == Some((&module.id, key))) {
                    continue;
                }
                let curve = curves.entry(key.clone()).or_default();
                let (from, to) = (t.from - t.origin, t.to - t.origin);
                if let Some(last) = curve.last().copied().filter(|l| l.step < t.from) {
                    curve.push(Point { step: t.from, ..last });
                }
                curve.push(Point { step: t.from, value: along(points, p, from) });
                curve.extend(points.iter().filter(|p| p.step > from && p.step < to).map(|p| Point { step: p.step + t.origin, ..*p }));
                // what jumps at the end is of the next turn
                let before = points.iter().rev().find(|p| p.step <= to).copied();
                let last = before.filter(|b| b.step == to).and_then(|_| points.iter().find(|p| p.step == to)).map_or_else(|| along(points, p, to), |p| p.value);
                curve.push(Point { step: t.to, value: last });
            }
        }
        curves
    }

    /// As it has to sound: with the blocks written in the tracks, or only the one
    /// that is looked at, again and again.
    pub fn heard(&self) -> Cow<'_, Project> {
        if let Some(aside) = &self.aside {
            let len = self.block(aside.block).map_or(LEN, |b| b.len);
            let looping = if self.looping.on { self.looping } else { Loop { on: true, start: 0.0, end: len } };
            return Cow::Owned(Project { looping, aside: None, blocks: Vec::new(), placed: Vec::new(), ..self.clone() });
        }
        if self.placed.is_empty() || self.blocks_off {
            return Cow::Borrowed(self);
        }
        let mut new = Project { blocks: Vec::new(), placed: Vec::new(), ..self.clone() };
        for (m, old) in new.modules.iter_mut().zip(&self.modules) {
            m.clips.extend(self.from_blocks(&old.id).into_iter().map(|c| c.1).filter(|c| !c.mute));
            m.clips.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.clip.cmp(&b.clip)));
            for (key, points) in self.curves_from_blocks(old) {
                m.lanes.insert(key.clone(), points);
                m.settle_lane(&key);
            }
        }
        Cow::Owned(new)
    }

    /// The song, even if a block is looked at.
    pub fn whole(&self) -> Cow<'_, Project> {
        if self.aside.is_none() {
            return Cow::Borrowed(self);
        }
        let mut song = self.clone();
        let _ = song.look(None);
        Cow::Owned(song)
    }

    /// Writes in the tracks what the blocks play, to change it there. `places`:
    /// only of these; without any, of all of them, with their curves, and the
    /// blocks are then turned off.
    pub fn ops_to_write_blocks(&self, places: &[u32]) -> Vec<Op> {
        let mut ops = Vec::new();
        for m in &self.modules {
            let id = &m.id;
            for (place, c) in self.from_blocks(id) {
                if c.mute || !(places.is_empty() || places.contains(&place)) {
                    continue;
                }
                ops.extend(c.ops_to_write(id));
            }
            if places.is_empty() {
                ops.extend(self.curves_from_blocks(m).iter().map(|(key, points)| Op::automate(id, key, points, None)));
            }
        }
        if places.is_empty() && !self.placed.is_empty() {
            ops.push(Op::Blocks { on: false });
        }
        ops
    }

    /// The modules with these names get others like them: in the blocks that are
    /// not looked at, and in the song if it is not, they have the same too.
    pub(crate) fn ops_to_duplicate_in_blocks(&self, names: &std::collections::HashMap<String, String>) -> Vec<Op> {
        let view = self.aside.as_ref().map(|a| a.block);
        let song = self.aside.iter().map(|a| (None, &a.tracks));
        let mut ops = Vec::new();
        for (block, tracks) in self.blocks.iter().filter(|b| Some(b.block) != view).map(|b| (Some(b.block), &b.tracks)).chain(song) {
            let mut inside = Vec::new();
            for (new, strip) in tracks.iter().filter_map(|(id, strip)| Some((names.get(id)?, strip))) {
                inside.extend(strip.clips.iter().flat_map(|c| c.ops_to_write(new)));
                inside.extend(strip.lanes.iter().map(|(key, points)| Op::automate(new, key, points, None)));
            }
            if !inside.is_empty() {
                ops.push(Op::Look { block });
                ops.extend(inside);
            }
        }
        if !ops.is_empty() {
            ops.push(Op::Look { block: view });
            if view.is_some() {
                ops.push(Op::Loop { on: self.looping.on, start: self.looping.start, end: self.looping.end });
            }
        }
        for p in &self.placed {
            let more: Vec<String> = p.mute.iter().filter_map(|m| {
                let (id, rest) = m.split_at(m.find('.').unwrap_or(m.len()));
                Some(format!("{}{rest}", names.get(id)?))
            }).collect();
            if !more.is_empty() {
                ops.push(Op::Place { place: p.place, block: None, start: None, len: None, offset: None, mute: Some(p.mute.iter().cloned().chain(more).collect()) });
            }
        }
        ops
    }

    /// Makes a block of a part of the song and leaves it in its place.
    pub fn ops_to_make_block(&self, from: f32, to: f32) -> Vec<Op> {
        let Some(n) = self.free_block().filter(|_| self.aside.is_none()) else { return Vec::new() };
        let mut ops = vec![Op::GatherBlock { block: n, from, to }];
        ops.extend(self.modules.iter().flat_map(|m| self.ops_to_clear(&m.id, from, to)));
        ops.push(Op::place(self.free_place(), n, from, to - from));
        ops
    }

    pub fn ops_to_split_place(&self, place: u32, at: f32) -> Vec<Op> {
        let Some(p) = self.placed.iter().find(|p| p.place == place).filter(|p| at > p.start + 0.2 && at < p.end() - 0.2) else { return Vec::new() };
        let first = at - p.start;
        let second = Op::Place { place: self.free_place(), block: Some(p.block), start: Some(at), len: Some(p.len - first), offset: Some(p.offset + first), mute: Some(p.mute.clone()) };
        vec![Op::Place { place, block: None, start: None, len: Some(first), offset: None, mute: None }, second]
    }

    /// The places after taking out what is between two moments, or opening a hole.
    pub(crate) fn ops_to_shift_places(&self, from: f32, to: f32, by: f32) -> Vec<Op> {
        let mut free = self.free_place();
        let mut ops = Vec::new();
        for p in &self.placed {
            let before = from.min(p.end()) - p.start;
            let after = p.end() - to.max(p.start);
            if p.end() <= from {
                continue;
            }
            if before > 0.05 {
                ops.push(Op::Place { place: p.place, block: None, start: None, len: Some(before), offset: None, mute: None });
            } else if after <= 0.05 || p.start == to {
                ops.push(Op::Unplace { place: p.place });
            }
            if after > 0.05 {
                let skipped = to.max(p.start) - p.start;
                // one that starts right at the cut stays over the rest of another
                let new = before > 0.05 || p.start == to;
                let place = if new { free } else { p.place };
                free += new as u32;
                ops.push(Op::Place { place, block: Some(p.block), start: Some((p.end() - after + by).max(0.0)), len: Some(after), offset: Some(p.offset + skipped), mute: Some(p.mute.clone()) });
            }
        }
        ops
    }
}

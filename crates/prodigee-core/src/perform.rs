//! What somebody plays by hand, turned into the notes of a clip.

use crate::arrange::Touch;
use crate::catalog::Param;
use crate::engine::{Engine, Hit, Message, NoteEvent, OVER, Plan};
use crate::ops::Op;
use crate::project::{Clip, Content, Loop, Module, Note, OUT, Point, Project};
use crate::take::Takes;
use std::collections::HashMap;

/// A note in the time of the song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    pub start: f32,
    pub len: f32,
    pub pitch: u8,
    pub vel: f32,
}

/// Joins each key that goes down with when it goes up.
#[derive(Default)]
pub struct Performer {
    down: Vec<Hit>,
    pub over: bool,
}

impl Performer {
    /// `delay`: steps from when the song sounds to when what was played over it
    /// arrives. `from`: where the recording started.
    pub fn hear(&mut self, hit: Hit, from: f32, delay: f32, looping: Option<Loop>) -> Vec<(u16, Played)> {
        let mut done = Vec::new();
        let mut i = 0;
        while i < self.down.len() {
            let d = self.down[i];
            if hit.tag == OVER || (d.tag, d.pitch) == (hit.tag, hit.pitch) {
                self.down.remove(i);
                let turn = looping.map_or(0.0, |l| (l.end - l.start) as f64);
                let len = hit.step - d.step + if hit.step < d.step { turn } else { 0.0 };
                let mut start = d.step as f32 - delay;
                if let Some(l) = looping && start < l.start && d.step as f32 >= l.start {
                    // it belongs to the end of the last turn
                    start += l.end - l.start;
                }
                // a bit before the start is the start; before that, it was a test
                if start > from.min(looping.map_or(from, |l| l.start)) - 1.0 {
                    done.push((d.tag, Played { start: start.max(0.0).max(if looping.is_none() { from } else { 0.0 }), len: (len as f32).max(0.1), pitch: d.pitch, vel: d.vel as f32 }));
                }
            } else {
                i += 1;
            }
        }
        match hit.tag {
            OVER => self.over = true,
            _ if hit.vel > 0.0 => self.down.push(hit),
            _ => {}
        }
        done
    }
}

/// To the nearest multiple of `grid` steps; 0 leaves it as it was played.
pub fn quantize(step: f32, grid: f32) -> f32 {
    if grid > 0.0 { (step / grid).round() * grid } else { step }
}

impl Project {
    /// Writes them in the clips that are there, over what they have, or in new
    /// ones of whole bars. `made`: the clip that this recording made in each
    /// track, which grows instead of making another.
    pub fn ops_to_play(&self, id: &str, played: &[Played], made: &mut HashMap<String, u32>) -> Vec<Op> {
        let mut project = self.clone();
        let mut ops = Vec::new();
        let bars = self.bars();
        for p in played {
            let Some(module) = project.module(id) else { break };
            let note = |step| Note { step, pitch: p.pitch, len: p.len, vel: p.vel, word: Default::default(), hand: None };
            let write = |clip: &Clip, start, len, cycle| {
                let Content::Notes(old) = &clip.content else { return None };
                let step = ((p.start - clip.start) % clip.cycle.unwrap_or(f32::INFINITY)).max(0.0);
                let mut notes: Vec<Note> = old.iter().copied().filter(|n| n.pitch != p.pitch || (n.step - step).abs() > 0.2).collect();
                notes.push(note(step));
                Some(Op::Clip { id: id.into(), clip: clip.clip, start, len, cycle, notes: Some(notes), audio: None })
            };
            let next = module.clips.iter().map(|c| c.start).filter(|s| *s > p.start).fold(f32::INFINITY, f32::min);
            let bar_end = (bars.around((p.start + p.len.min(16.0)) as f64 - 0.01).1.max(bars.around(p.start as f64).1) as f32).min(next);
            let here = module.clips.iter().rev().find(|c| c.start <= p.start && p.start < c.end());
            let mine = made.get(id).and_then(|n| module.clip(*n)).filter(|c| c.end() <= p.start && c.cycle.is_none());
            // nothing else can be between both
            let mine = mine.filter(|m| !module.clips.iter().any(|c| c.start >= m.end() && c.start <= p.start));
            let op = if let Some(clip) = here {
                write(clip, None, None, None)
            } else if let Some(clip) = mine {
                write(clip, None, Some(bar_end - clip.start), None)
            } else {
                let last = module.clips.iter().map(Clip::end).filter(|e| *e <= p.start).fold(0.0, f32::max);
                let start = (bars.around(p.start as f64).0 as f32).max(last);
                let n = module.free_clip();
                made.insert(id.into(), n);
                Some(Op::Clip { id: id.into(), clip: n, start: Some(start), len: Some(bar_end - start), cycle: None, notes: Some(vec![note(p.start - start)]), audio: None })
            };
            if let Some(op) = op && project.apply(std::slice::from_ref(&op)).is_ok() {
                ops.push(op);
            }
        }
        ops
    }

    /// Moves the notes of a clip to the nearest multiple of `grid` steps.
    pub fn ops_to_quantize(&self, id: &str, clip: u32, grid: f32) -> Vec<Op> {
        self.ops_to_touch(id, clip, &[], Touch::Quantize { grid, strength: 1.0, ends: false })
    }
}

impl Project {
    /// Writes in the clips of an instrument what comes out of its players, and
    /// turns these off: the same is heard, and now it can be edited.
    pub fn ops_to_write_down(&self, id: &str, takes: &Takes) -> Result<Vec<Op>, String> {
        let players = self.players(id);
        let module = self.module(id).ok_or("there is no such module")?;
        if players.is_empty() {
            return Err(format!("`{id}` has nothing before it"));
        }
        let blocks: Vec<Clip> = self.from_blocks(id).into_iter().map(|c| c.1).filter(|c| !c.mute).collect();
        if !blocks.is_empty() {
            // what they play here is written too, and then they leave this track
            let mut ops: Vec<Op> = blocks.iter().flat_map(|c| c.ops_to_write(id)).collect();
            ops.extend(self.placed.iter().map(|p| Op::Place { place: p.place, block: None, start: None, len: None, offset: None, mute: Some(p.mute.iter().cloned().chain([id.to_string()]).collect()) }));
            let mut now = self.clone();
            now.apply(&ops)?;
            ops.extend(now.ops_to_write_down(id, takes)?);
            return Ok(ops);
        }
        let own = players.iter().any(|p| ["drummer", "beat", "steps"].contains(&p.kind.as_str()) && p.params.get("plays").is_none_or(|x| *x < 0.5));
        // only those that play by themselves do it without clips
        let (from, to) = match module.clips.first() {
            _ if own && self.looping.on => (self.looping.start, self.looping.end),
            _ if own => (0.0, if self.end() > 0.0 { self.end() } else { 64.0 }),
            Some(first) => (first.start, module.clips.iter().map(Clip::end).fold(0.0, f32::max)),
            None => return Err(format!("`{id}` has no clips")),
        };
        // nothing else has to sound
        let mut alone = self.clone();
        let keep: Vec<String> = players.iter().map(|p| p.id.clone()).chain([id.to_string(), OUT.to_string()]).collect();
        alone.modules.retain(|m| keep.contains(&m.id));
        alone.cables.retain(|c| keep.contains(&c.from.module) && keep.contains(&c.to.module));
        let sr = 48000.0;
        let mut engine = Engine::new(Box::new(Plan::new(&alone, takes, sr, |_| Default::default())), sr);
        engine.handle(Message::Loop(Loop::default()));
        engine.handle(Message::Seek(from as f64));
        engine.handle(Message::Play);
        let mut down: Vec<(NoteEvent, f64)> = Vec::new();
        let mut notes: Vec<Note> = Vec::new();
        // the echoes of the last notes, up to four bars
        let end = to as f64 + 64.0;
        while engine.step < end && (engine.step < to as f64 || !down.is_empty()) {
            let start = engine.step;
            engine.step_block(|_, _| {});
            let per_sample = (engine.step - start) / crate::engine::BLOCK as f64;
            for e in engine.notes(id) {
                let time = start + e.at as f64 * per_sample;
                while let Some(i) = down.iter().position(|d| d.0.pitch == e.pitch) {
                    let (on, since) = down.remove(i);
                    notes.push(Note { step: since as f32, pitch: on.pitch, len: (time - since) as f32, vel: on.vel as f32, word: Default::default(), hand: None });
                }
                if e.vel > 0.0 {
                    down.push((*e, time));
                }
            }
        }
        notes.extend(down.into_iter().map(|(on, since)| Note { step: since as f32, pitch: on.pitch, len: (end - since) as f32, vel: on.vel as f32, word: Default::default(), hand: None }));
        // the swing of the song will be added again
        for n in &mut notes {
            let late = module.groove.swing.unwrap_or(self.swing) * 0.5;
            // a sample is a thousandth of a step or less: it is where it wanted to be
            let near = |x: f32| (x * 96.0).round() / 96.0;
            if n.step as u32 % 2 == 1 && n.step.fract() >= late - 0.002 {
                n.step -= late;
            } else if n.step as u32 % 2 == 1 {
                n.step = n.step.floor() - 0.001;
            }
            if (n.step - near(n.step)).abs() < 0.002 {
                n.step = near(n.step);
            }
        }
        notes.sort_by(|a, b| a.step.total_cmp(&b.step));
        let mut ops: Vec<Op> = Vec::new();
        let write = |clip: u32, start: f32, len: f32, notes: &[Note]| {
            let inside = notes.iter().map(|n| Note { step: (n.step - start).max(0.0), ..*n }).collect();
            Op::Clip { id: id.into(), clip, start: Some(start), len: Some(len), cycle: Some(0.0), notes: Some(inside), audio: None }
        };
        if own {
            ops.extend(self.ops_to_clear(id, from, to));
            let mut now = self.clone();
            now.apply(&ops)?;
            let mut clip = now.module(id).map_or(1, Module::free_clip);
            // eight bars in each, which can be handled
            let mut at = from;
            while at < to {
                let next = (at + 128.0).min(to);
                let part: Vec<Note> = notes.iter().copied().filter(|n| n.step >= at && n.step < next).collect();
                if !part.is_empty() {
                    ops.push(write(clip, at, next - at, &part));
                    clip += 1;
                }
                at = next;
            }
        } else {
            for (i, clip) in module.clips.iter().enumerate() {
                let next = module.clips.get(i + 1).map_or(f32::INFINITY, |c| c.start);
                let part: Vec<Note> = notes.iter().copied().filter(|n| n.step >= clip.start - 0.002 && n.step < next - 0.002).collect();
                let last = part.iter().map(|n| n.step + n.len).fold(0.0, f32::max);
                let bars = ((last - clip.start) / 16.0 - 0.01).ceil() * 16.0;
                let len = if last > clip.end() + 0.1 { bars.max(clip.len).min(next - clip.start) } else { clip.len };
                ops.push(write(clip.clip, clip.start, len, &part));
            }
        }
        ops.extend(players.iter().map(|p| Op::set(&p.id, "on", 0.0)));
        Ok(ops)
    }

    /// Leaves in a lane what a knob did between two moments, without the points
    /// that say nothing. After the last one, it goes back to what there was.
    pub fn ops_to_move(&self, id: &str, param: &str, moved: &[Point]) -> Vec<Op> {
        let Some((module, p)) = self.module(id).and_then(|m| Some((m, m.spec().param(param)?))) else { return Vec::new() };
        let (Some(first), Some(last)) = (moved.first(), moved.last()) else { return Vec::new() };
        let mut points = thin(moved, p);
        let had = module.lanes.get(param);
        if let Some(had) = had {
            points.insert(0, Point { step: first.step, value: module.at(p, first.step) });
            if had.iter().any(|h| h.step > last.step) {
                points.push(Point { step: last.step, value: module.at(p, last.step) });
            }
        }
        vec![Op::automate(id, param, &points, Some((first.step, last.step)))]
    }
}

/// Without the points that are in a straight line with others.
pub fn thin(points: &[Point], param: &Param) -> Vec<Point> {
    let place = |p: &Point| param.to_knob(p.value);
    if points.len() < 3 {
        return points.to_vec();
    }
    if param.jumps() {
        // only where it changes
        let changes = (1..points.len()).filter(|&i| points[i].value != points[i - 1].value).map(|i| points[i]);
        return [points[0]].into_iter().chain(changes).collect();
    }
    let mut keep = vec![false; points.len()];
    (keep[0], keep[points.len() - 1]) = (true, true);
    let mut parts = vec![(0, points.len() - 1)];
    while let Some((a, b)) = parts.pop() {
        let line = |i: usize| {
            let t = if points[b].step > points[a].step { (points[i].step - points[a].step) / (points[b].step - points[a].step) } else { 0.0 };
            (place(&points[a]) + (place(&points[b]) - place(&points[a])) * t - place(&points[i])).abs()
        };
        if let Some(far) = (a + 1..b).max_by(|x, y| line(*x).total_cmp(&line(*y))).filter(|i| line(*i) > 0.004) {
            keep[far] = true;
            parts.extend([(a, far), (far, b)]);
        }
    }
    points.iter().zip(keep).filter(|p| p.1).map(|p| *p.0).collect()
}

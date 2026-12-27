//! What somebody plays by hand, turned into the notes of a clip.

use crate::engine::{Hit, OVER};
use crate::ops::Op;
use crate::project::{Clip, Content, Loop, Note, Project};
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
                    done.push((d.tag, Played { start: start.max(0.0).max(if looping.is_none() { from } else { 0.0 }), len: (len as f32).max(0.1), pitch: d.pitch, vel: d.vel }));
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
        for p in played {
            let Some(module) = project.module(id) else { break };
            let note = |step| Note { step, pitch: p.pitch, len: p.len, vel: p.vel };
            let write = |clip: &Clip, start, len, cycle| {
                let Content::Notes(old) = &clip.content else { return None };
                let step = ((p.start - clip.start) % clip.cycle.unwrap_or(f32::INFINITY)).max(0.0);
                let mut notes: Vec<Note> = old.iter().copied().filter(|n| n.pitch != p.pitch || (n.step - step).abs() > 0.2).collect();
                notes.push(note(step));
                Some(Op::Clip { id: id.into(), clip: clip.clip, start, len, cycle, notes: Some(notes), audio: None })
            };
            let next = module.clips.iter().map(|c| c.start).filter(|s| *s > p.start).fold(f32::INFINITY, f32::min);
            let bar_end = (((p.start + p.len.min(16.0)) / 16.0).ceil() * 16.0).max((p.start / 16.0).floor() * 16.0 + 16.0).min(next);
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
                let start = ((p.start / 16.0).floor() * 16.0).max(last);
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
        let Some(c) = self.module(id).and_then(|m| m.clip(clip)) else { return Vec::new() };
        let Content::Notes(old) = &c.content else { return Vec::new() };
        let mut notes: Vec<Note> = Vec::new();
        for n in old {
            // what would fall in the end is the start of the next turn
            let step = quantize(n.step, grid);
            let step = if n.step < c.inside() && step >= c.inside() { if c.cycle.is_some() { 0.0 } else { step - grid } } else { step };
            if !notes.iter().any(|o| (o.step, o.pitch) == (step.max(0.0), n.pitch)) {
                notes.push(Note { step: step.max(0.0), ..*n });
            }
        }
        vec![Op::Clip { id: id.into(), clip, start: None, len: None, cycle: None, notes: Some(notes), audio: None }]
    }
}

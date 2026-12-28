//! A project being edited: with its undo and redo.

use crate::library;
use crate::ops::Op;
use crate::project::{Content, Project, Sound, VERSIONS, Version};
use crate::take::{Take, Takes};
use std::sync::Arc;

const DEPTH: usize = 200;

struct Step {
    label: String,
    before: Project,
}

#[derive(Default)]
pub struct Document {
    project: Project,
    /// They stay here even if their clips are removed, for undo.
    takes: Takes,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// While a knob is being turned, all its values are one step.
    gesture: Option<String>,
    pub dirty: bool,
}

impl Document {
    pub fn new(project: Project, mut takes: Takes) -> Self {
        library::fill(&project, &mut takes);
        Document { project, takes, ..Default::default() }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn takes(&self) -> &Takes {
        &self.takes
    }

    /// Returns the name that it is given.
    pub fn add_take(&mut self, take: Take) -> String {
        let name = (1..).map(|n| format!("take{n}")).find(|n| !self.takes.contains_key(n)).expect("numbers do not end");
        self.takes.insert(name.clone(), Arc::new(take));
        self.dirty = true;
        name
    }

    /// With a name that comes from that of its file.
    pub fn add_sample(&mut self, name: &str, take: Take) -> String {
        let clean: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(32).collect();
        let clean = if clean.trim_matches('_').is_empty() { "sample".into() } else { clean.trim_matches('_').to_string() };
        let name = std::iter::once(clean.clone()).chain((2..).map(|n| format!("{clean}_{n}"))).find(|n| !self.takes.contains_key(n)).expect("numbers do not end");
        self.takes.insert(name.clone(), Arc::new(take));
        self.dirty = true;
        name
    }

    /// Takes of the library that were read before, so that an edit does not wait for them.
    pub fn lend(&mut self, takes: Vec<(String, Arc<Take>)>) {
        self.takes.extend(takes);
    }

    /// Applies the operations as a single step of undo.
    pub fn edit(&mut self, label: &str, ops: &[Op]) -> Result<(), String> {
        self.seal();
        self.change(label, ops)
    }

    /// The same, but it joins the previous step if it has the same label and
    /// nobody called `seal` in between.
    pub fn drag(&mut self, label: &str, ops: &[Op]) -> Result<(), String> {
        if self.gesture.as_deref() == Some(label) {
            return self.project.apply(ops);
        }
        self.change(label, ops)?;
        self.gesture = Some(label.into());
        Ok(())
    }

    /// Puts in a track what was recorded in it. `start` is where the song was,
    /// `delay` the seconds that the sound came late, and `turns` when the loop
    /// started again, in seconds, and at which step: then each turn is a version
    /// of the same clip. What there was before in that place is another one.
    pub fn ops_to_record(&mut self, id: &str, take: Take, start: f32, delay: f32, turns: &[(f32, f32)]) -> Result<(u32, Vec<Op>), String> {
        let time = self.project.time();
        let seconds = |from: f32, to: f32| (time.seconds(to as f64) - time.seconds(from as f64)) as f32;
        let mut take = take;
        // where its clip starts and ends, and the seconds of each version in it
        let (begin, end, mut at) = match turns {
            [] => (start, start + self.project.steps_of(start, take.seconds() - delay), vec![delay]),
            [(first, from), ..] => {
                // the start of the loop has to be in the first turn too
                let lead = seconds(*from, start).max(0.0);
                if lead > 0.0 {
                    let silence = vec![0.0; (lead * take.sr).round() as usize];
                    let longer = |x: &[f32]| [&silence, x].concat();
                    take = Take::new(take.sr, longer(&take.left), longer(&take.right));
                }
                let end = start + self.project.steps_of(start, *first);
                let looping = self.project.looping;
                let end = if (end - looping.end).abs() < 0.05 { looping.end } else { end };
                let first = delay + seconds(start, *from).max(0.0);
                let others = turns.iter().filter(|t| t.1 == *from).map(|t| t.0 + lead + delay);
                (*from, end, std::iter::once(first).chain(others).collect())
            }
        };
        let long = seconds(begin, end);
        if long <= 0.0 || end - begin < 0.25 {
            return Err("Too short: nothing was kept".into());
        }
        // a last turn that had only started is not one
        let there = |x: f32| (take.seconds() - x) / long;
        if at.len() > 1 && there(at[at.len() - 1]) < 0.1 {
            at.pop();
        }
        at.drain(..at.len().saturating_sub(VERSIONS));
        // the last that is whole sounds, and it is heard at once
        let best = at.iter().rposition(|x| there(*x) > 0.98).unwrap_or(at.len() - 1);
        let from = begin.min(start);
        let before = delay;

        // what was there, if it was recorded over
        let old = self.project.module(id).into_iter().flat_map(|m| &m.clips).filter_map(|c| match &c.content {
            Content::Audio(s) if c.cycle.is_none() && c.start <= begin + 0.001 && c.end().min(end) - begin > 0.5 * (end - begin) => Some(s.later(seconds(c.start, begin))),
            _ => None,
        }).next();
        let mut versions = old.map_or(Vec::new(), |s| if s.versions.is_empty() { vec![Version { take: s.take, offset: s.offset }] } else { s.versions });

        let clear = self.project.ops_to_clear(id, from, end);
        // after those that are made by the cuts
        let made = clear.iter().filter_map(|op| if let Op::Clip { clip, .. } = op { Some(clip + 1) } else { None });
        let clip = made.chain(self.project.module(id).map(|m| m.free_clip())).max().unwrap_or(1);
        let take = self.add_take(take);
        let mut ops = clear;
        let mut put = |clip: u32, start: f32, end: f32, sound: Sound| ops.push(Op::Clip { id: id.into(), clip, start: Some(start), len: Some(end - start), cycle: None, notes: None, audio: Some(sound) });
        let mut sound = Sound::new(&take, at[best]);
        versions.extend(at.iter().map(|x| Version { take: take.clone(), offset: *x }));
        versions.drain(..versions.len().saturating_sub(VERSIONS));
        if versions.len() > 1 {
            sound.versions = versions;
        }
        put(clip, begin, end, sound);
        // what goes before the loop was played only once
        if begin - from > 0.05 {
            put(clip + 1, from, begin, Sound::new(&take, before));
        }
        Ok((clip, ops))
    }

    /// Something that changed by itself and is not a step of undo.
    pub fn note(&mut self, ops: &[Op]) -> Result<(), String> {
        self.dirty |= !ops.is_empty();
        self.project.apply(ops)?;
        library::fill(&self.project, &mut self.takes);
        Ok(())
    }

    /// Does something with a block in the tracks, or with the song, whatever is
    /// looked at now: what takes a while belongs to where it was asked for.
    pub fn within<R>(&mut self, view: Option<u32>, does: impl FnOnce(&mut Self) -> R) -> R {
        let now = self.view();
        if now == view {
            return does(self);
        }
        let _ = self.note(&[Op::Look { block: view }]);
        let done = does(self);
        let _ = self.note(&[Op::Look { block: now }]);
        done
    }

    /// The block that is looked at.
    pub fn view(&self) -> Option<u32> {
        self.project.viewing().map(|b| b.block)
    }

    pub fn seal(&mut self) {
        self.gesture = None;
    }

    fn change(&mut self, label: &str, ops: &[Op]) -> Result<(), String> {
        let before = self.project.clone();
        self.project.apply(ops)?;
        library::fill(&self.project, &mut self.takes);
        if self.project != before {
            self.undo.push(Step { label: label.into(), before });
            if self.undo.len() > DEPTH {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dirty = true;
        }
        Ok(())
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }

    pub fn undo(&mut self) {
        self.seal();
        if let Some(mut step) = self.undo.pop() {
            std::mem::swap(&mut self.project, &mut step.before);
            self.redo.push(step);
            self.dirty = true;
        }
    }

    pub fn redo(&mut self) {
        self.seal();
        if let Some(mut step) = self.redo.pop() {
            std::mem::swap(&mut self.project, &mut step.before);
            self.undo.push(step);
            self.dirty = true;
        }
    }
}

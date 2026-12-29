//! What is done to clips, to their notes and to the whole song at once.

use crate::ops::Op;
use crate::project::*;

/// A change to the notes of a clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// Towards the nearest multiple of `grid`, all of the way with a strength of
    /// 1; also their ends, if asked.
    Quantize { grid: f32, strength: f32, ends: bool },
    /// Away from their place by up to so many steps, and their velocities.
    Loosen { time: f32, vel: f32 },
    Transpose(i32),
    Velocity { times: f32, plus: f32 },
    /// From a velocity at the first one to another at the last.
    Ramp { from: f32, to: f32 },
    Length { times: f32, plus: f32 },
    /// Each one until the next, less a gap.
    Legato { gap: f32 },
    /// Twice as slow with 2, with the clip.
    Scale(f32),
    Reverse,
    /// Upside down around the middle.
    Invert,
}

fn dice(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / 8388608.0 - 1.0
}

fn written(id: &str, clip: u32, notes: Vec<Note>) -> Op {
    Op::Clip { id: id.into(), clip, start: None, len: None, cycle: None, notes: Some(notes), audio: None }
}

/// All the notes that a clip plays, with its turns written one after another.
pub fn flat(c: &Clip) -> Vec<Note> {
    let Content::Notes(notes) = &c.content else { return Vec::new() };
    let inside = c.inside();
    let turns = (c.len / inside).ceil().max(1.0) as usize;
    let all = (0..turns).flat_map(|k| notes.iter().filter(|n| n.step < inside).map(move |n| Note { step: n.step + k as f32 * inside, ..*n }));
    all.filter(|n| n.step < c.len - 0.001).map(|n| Note { len: n.len.min(c.len - n.step), ..n }).collect()
}

impl Clip {
    /// Makes it in a track. Without the notes that no longer fit, which nobody hears.
    pub fn ops_to_write(&self, id: &str) -> Vec<Op> {
        let (notes, audio) = match &self.content {
            Content::Notes(n) => (Some(n.iter().copied().filter(|n| n.step < self.inside()).collect()), None),
            Content::Audio(a) => (None, Some(a.clone())),
        };
        let mut ops = vec![Op::Clip { id: id.into(), clip: self.clip, start: Some(self.start), len: Some(self.len), cycle: self.cycle, notes, audio }];
        if self.name.is_some() || self.color.is_some() || self.mute {
            ops.push(Op::Mark { id: id.into(), clip: self.clip, name: self.name.clone(), color: self.color, mute: Some(self.mute) });
        }
        ops
    }

    /// The same notes in their moments of the song, with the clip starting at
    /// another one. What repeats is turned around, so that it goes on where it was.
    pub fn starting(&self, start: f32) -> Clip {
        let by = start - self.start;
        let mut new = Clip { start, len: self.len - by, ..self.clone() };
        if let Content::Notes(notes) = &mut new.content {
            let inside = self.inside();
            notes.retain(|n| n.step < inside);
            for n in notes.iter_mut() {
                n.step -= by;
                if self.cycle.is_some() {
                    n.step = n.step.rem_euclid(inside);
                    // what rounding leaves at the end is the start
                    if n.step > inside - 0.001 {
                        n.step = 0.0;
                    }
                } else if n.step.abs() < 0.001 {
                    n.step = 0.0;
                }
            }
            notes.retain(|n| n.step >= 0.0);
        }
        new
    }
}

impl Project {
    /// `chosen`: which notes, in the order of the clip; all of them if there is none.
    pub fn ops_to_touch(&self, id: &str, clip: u32, chosen: &[usize], touch: Touch) -> Vec<Op> {
        let Some(c) = self.module(id).and_then(|m| m.clip(clip)) else { return Vec::new() };
        let Content::Notes(old) = &c.content else { return Vec::new() };
        let inside = c.inside();
        // those that do not fit in a clip that was made shorter are left alone
        let picked = |i: usize| (chosen.is_empty() || chosen.contains(&i)) && old[i].step < inside;
        let some = || old.iter().enumerate().filter(|(i, _)| picked(*i)).map(|(_, n)| *n);
        if some().next().is_none() {
            return Vec::new();
        }
        let first = some().map(|n| n.step).fold(f32::INFINITY, f32::min);
        let last = some().map(|n| n.step).fold(0.0, f32::max);
        let end = some().map(|n| n.step + n.len).fold(0.0, f32::max);
        let (low, high) = (some().map(|n| n.pitch).min().unwrap_or(0), some().map(|n| n.pitch).max().unwrap_or(0));
        // the whole clip turns around itself, and a part of it, around that part
        let (from, to) = if chosen.is_empty() { (0.0, inside) } else { (first, end) };
        let mut seed = 77 + clip;
        let mut notes: Vec<Note> = Vec::new();
        for (i, n) in old.iter().enumerate() {
            if !picked(i) {
                // in a clip that changes whole, they would come to be heard
                if !(chosen.is_empty() && matches!(touch, Touch::Scale(_))) {
                    notes.push(*n);
                }
                continue;
            }
            let mut n = *n;
            match touch {
                Touch::Quantize { grid, strength, ends } => {
                    if grid <= 0.0 {
                        return Vec::new();
                    }
                    let near = |x: f32| x + ((x / grid).round() * grid - x) * strength;
                    let stop = near(n.step + n.len);
                    let step = near(n.step);
                    // what would fall in the end is the start of the next turn
                    let step = if n.step < inside && step >= inside { if c.cycle.is_some() { 0.0 } else { step - grid } } else { step };
                    if ends {
                        n.len = if stop - step > 0.05 { stop - step } else { grid };
                    }
                    n.step = step;
                }
                Touch::Loosen { time, vel } => {
                    n.step = (n.step + dice(&mut seed) * time).clamp(0.0, (inside - 0.05).max(0.0));
                    n.vel = (n.vel + dice(&mut seed) * vel).clamp(0.05, 1.0);
                }
                Touch::Transpose(by) => n.pitch = (n.pitch as i32 + by).clamp(0, 127) as u8,
                Touch::Velocity { times, plus } => n.vel = (n.vel * times + plus).clamp(0.01, 1.0),
                Touch::Ramp { from, to } => n.vel = (from + (to - from) * if last > first { (n.step - first) / (last - first) } else { 0.0 }).clamp(0.01, 1.0),
                Touch::Length { times, plus } => n.len = (n.len * times + plus).max(0.05),
                Touch::Legato { gap } => {
                    let next = old.iter().map(|o| o.step).filter(|s| *s > n.step + 0.01).fold(inside, f32::min);
                    n.len = (next - n.step - gap).max(0.05);
                }
                Touch::Scale(k) => {
                    let k = k.clamp(0.0625, 16.0);
                    (n.step, n.len) = (from + (n.step - from) * k, n.len * k);
                }
                Touch::Reverse => n.step = (from + to - n.step - n.len).max(0.0),
                Touch::Invert => n.pitch = low + high - n.pitch,
            }
            if !notes.iter().any(|o| (o.step - n.step).abs() < 0.001 && o.pitch == n.pitch) {
                notes.push(n);
            }
        }
        if let (Touch::Scale(k), true) = (touch, chosen.is_empty()) {
            let k = k.clamp(0.0625, 16.0);
            return vec![Op::Clip { id: id.into(), clip, start: None, len: Some(c.len * k), cycle: Some(c.cycle.map_or(0.0, |c| c * k)), notes: Some(notes), audio: None }];
        }
        notes.retain(|n| n.step < inside || old.contains(n));
        vec![written(id, clip, notes)]
    }

    /// Several clips of notes of a track in one, with their turns written.
    pub fn ops_to_join(&self, id: &str, clips: &[u32]) -> Vec<Op> {
        let Some(module) = self.module(id) else { return Vec::new() };
        let mut some: Vec<&Clip> = clips.iter().filter_map(|n| module.clip(*n)).filter(|c| matches!(c.content, Content::Notes(_))).collect();
        some.sort_by(|a, b| a.start.total_cmp(&b.start));
        let Some(first) = some.first() else { return Vec::new() };
        let end = some.iter().map(|c| c.end()).fold(0.0, f32::max);
        let notes = some.iter().flat_map(|c| flat(c).into_iter().map(|n| Note { step: n.step + c.start - first.start, ..n })).collect();
        let mut ops: Vec<Op> = some[1..].iter().map(|c| Op::RemoveClip { id: id.into(), clip: c.clip }).collect();
        ops.push(Op::Clip { id: id.into(), clip: first.clip, start: None, len: Some(end - first.start), cycle: Some(0.0), notes: Some(notes), audio: None });
        ops
    }

    /// A module with what it has before it and, if it is a track, with the effects
    /// up to its channel; and the knobs that move them, if they move only them.
    fn chain(&self, id: &str) -> Vec<&Module> {
        let Some(module) = self.module(id).filter(|_| id != OUT) else { return Vec::new() };
        let mut group: Vec<&Module> = self.players(id);
        group.push(module);
        if module.spec().track != crate::catalog::Track::None {
            let mut at = id;
            while let Some(next) = self.cables.iter().find(|c| c.from.module == at && c.to.port == "in").and_then(|c| self.module(&c.to.module)) {
                if group.iter().any(|m| m.id == next.id) || next.id == OUT {
                    break;
                }
                group.push(next);
                at = &next.id;
                if next.kind == "channel" {
                    break;
                }
            }
        }
        let knobs = self.modules.iter().filter(|m| {
            let mut to = self.links.iter().filter(|l| l.id == m.id).peekable();
            to.peek().is_some() && to.all(|l| group.iter().any(|g| g.id == l.to))
        });
        let knobs: Vec<_> = knobs.collect();
        group.extend(knobs);
        group
    }

    /// All that a track goes through up to the desk, with what is before it, what
    /// moves only it, and its parallel channels.
    pub fn along(&self, track: &str) -> Vec<&str> {
        let mut all: Vec<&str> = self.chain(track).into_iter().map(|m| m.id.as_str()).collect();
        let mut next = 0;
        while let Some(&at) = all.get(next) {
            next += 1;
            if self.module(at).is_none_or(|m| m.kind == "channel") {
                continue;
            }
            for to in self.cables.iter().filter(|c| c.from.module == at && c.to.port != "sidechain" && c.to.module != OUT).map(|c| c.to.module.as_str()) {
                // what records it is another track
                if !all.contains(&to) && self.module(to).is_some_and(|m| m.spec().track == crate::catalog::Track::None) {
                    all.push(to);
                }
            }
        }
        all
    }

    /// The track that a module is part of. Of several, `now` if it is one of them.
    pub fn track_of(&self, id: &str, now: Option<&str>) -> Option<&Module> {
        let module = self.module(id)?;
        if module.spec().track != crate::catalog::Track::None {
            return Some(module);
        }
        let tracks = || self.modules.iter().filter(|m| m.spec().track != crate::catalog::Track::None);
        let now = tracks().filter(|m| now == Some(m.id.as_str()));
        now.chain(tracks()).find(|m| self.along(&m.id).contains(&id))
    }

    /// A piece of the project, to keep it in a file: the whole chain of a module,
    /// without its clips.
    pub fn part(&self, id: &str) -> Project {
        let group = self.chain(id);
        let inside = |id: &str| group.iter().any(|m| m.id == id);
        let mut part = Project::default();
        for m in &group {
            part.modules.push(Module { clips: Vec::new(), lanes: Default::default(), route: None, ..(*m).clone() });
        }
        part.cables = self.cables.iter().filter(|c| inside(&c.from.module) && inside(&c.to.module)).cloned().collect();
        part.links = self.links.iter().filter(|l| inside(&l.id) && inside(&l.to)).cloned().collect();
        part
    }

    /// Adds all that another project has, with ids that are free here. Returns
    /// also the new names. The takes have to be here already.
    pub fn ops_to_bring(&self, part: &Project) -> (Vec<Op>, std::collections::HashMap<String, String>) {
        let mut taken: std::collections::HashSet<String> = self.modules.iter().map(|m| m.id.clone()).collect();
        let mut names = std::collections::HashMap::new();
        let group = || part.modules.iter().filter(|m| m.id != OUT);
        for m in group() {
            // `bass` gives `bass2`, and `bass_ch` gives `bass2_ch`
            let new = if taken.contains(&m.id) {
                let (stem, end) = m.id.strip_suffix("_ch").map_or((m.id.as_str(), ""), |s| (s, "_ch"));
                let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
                let stem = &stem[..stem.len().min(18)];
                (2..).map(|n| format!("{stem}{n}{end}")).find(|n| !taken.contains(n)).expect("numbers do not end")
            } else {
                m.id.clone()
            };
            taken.insert(new.clone());
            names.insert(m.id.clone(), new);
        }
        let mut ops = Vec::new();
        for m in group() {
            let new = &names[&m.id];
            ops.push(Op::Add { kind: m.kind.clone(), id: new.clone(), params: m.params.iter().map(|(k, v)| (k.clone(), crate::ops::Value::Number(*v))).collect() });
            if let Some(plugin) = m.plugin.as_ref().filter(|p| !p.state.is_empty()) {
                ops.push(Op::State { id: new.clone(), state: plugin.state.clone() });
            }
            if m.sample.is_some() {
                ops.push(Op::Sample { id: new.clone(), take: m.sample.clone() });
            }
            if !m.zones.is_empty() {
                ops.push(Op::Zones { id: new.clone(), zones: m.zones.clone() });
            }
            ops.push(Op::Track { id: new.clone(), name: m.name.clone(), color: m.color, groove: Some(m.groove) });
            for c in &m.clips {
                ops.extend(c.ops_to_write(new));
            }
            ops.extend(m.lanes.iter().map(|(key, points)| Op::automate(new, key, points, None)));
        }
        for c in &part.cables {
            if let (Some(from), Some(to)) = (names.get(&c.from.module), names.get(&c.to.module)) {
                ops.push(Op::connect(PortRef::new(from, &c.from.port), PortRef::new(to, &c.to.port)));
            }
        }
        for l in &part.links {
            if let (Some(id), Some(to)) = (names.get(&l.id), names.get(&l.to)) {
                ops.push(Op::Link { id: id.clone(), param: l.param.clone(), to: to.clone(), key: l.key.clone(), low: crate::ops::Value::Number(l.low), high: crate::ops::Value::Number(l.high) });
            }
        }
        (ops, names)
    }

    /// Another module like this one, with its clips and its automation, and with
    /// the rest of its chain.
    pub fn ops_to_duplicate(&self, id: &str) -> Vec<Op> {
        let group = self.chain(id);
        let mut part = self.part(id);
        for (to, from) in part.modules.iter_mut().filter(|m| m.id != OUT).zip(&group) {
            (to.clips, to.lanes) = (from.clips.clone(), from.lanes.clone());
            to.name = from.name.as_ref().map(|n| format!("{n} 2"));
        }
        let (mut ops, names) = self.ops_to_bring(&part);
        for c in self.cables.iter().filter(|c| !names.contains_key(&c.from.module)) {
            // what comes from outside also comes to the new ones; what goes out, not
            if let Some(to) = names.get(&c.to.module) {
                ops.push(Op::connect(c.from.clone(), PortRef::new(to, &c.to.port)));
            }
        }
        ops.extend(group.iter().filter(|m| m.route.is_some()).map(|m| Op::Route { id: names[&m.id].clone(), to: m.route.clone() }));
        // after the first ones
        let last = group.iter().filter_map(|m| self.modules.iter().position(|o| o.id == m.id)).max().unwrap_or(0);
        ops.extend(group.iter().enumerate().map(|(i, m)| Op::Move { id: names[&m.id].clone(), index: last + 1 + i }));
        ops.extend(self.ops_to_duplicate_in_blocks(&names));
        ops
    }

    /// Opens a hole in the whole song.
    pub fn ops_to_open(&self, at: f32, len: f32) -> Vec<Op> {
        self.shifted(at, at, len)
    }

    /// Takes away a piece of the whole song, and what comes after closes the hole.
    pub fn ops_to_close(&self, from: f32, to: f32) -> Vec<Op> {
        self.shifted(from, to, from - to)
    }

    /// Removes what there is between two moments, and moves the rest by `by`.
    fn shifted(&self, from: f32, to: f32, by: f32) -> Vec<Op> {
        if by == 0.0 || to < from {
            return Vec::new();
        }
        let mut ops = Vec::new();
        let mut now = self.clone();
        for module in &self.modules {
            let id = &module.id;
            for at in [from, to] {
                let clips: Vec<u32> = now.module(id).into_iter().flat_map(|m| &m.clips).map(|c| c.clip).collect();
                for clip in clips {
                    let split = now.ops_to_split(id, clip, at);
                    if now.apply(&split).is_ok() {
                        ops.extend(split);
                    }
                }
            }
            for c in now.module(id).into_iter().flat_map(|m| &m.clips) {
                if c.start >= to - 0.06 {
                    ops.push(Op::Clip { id: id.clone(), clip: c.clip, start: Some((c.start + by).max(0.0)), len: None, cycle: None, notes: None, audio: None });
                } else if c.start >= from - 0.06 && c.end() <= to + 0.06 {
                    ops.push(Op::RemoveClip { id: id.clone(), clip: c.clip });
                }
            }
            for (key, points) in &module.lanes {
                if let Some(p) = module.spec().param(key) {
                    let mut moved = shift(points, from, to, by);
                    if to > from && points.last().is_some_and(|l| l.step > from) {
                        // the curve jumps where the cut is
                        moved.push(Point { step: from, value: module.at(p, from) });
                        moved.push(Point { step: from, value: module.at(p, to) });
                        moved.sort_by(|a, b| a.step.total_cmp(&b.step));
                    }
                    ops.push(Op::automate(id, key, &moved, None));
                }
            }
        }
        if !self.tempos.is_empty() {
            let mut moved = shift(&self.tempos, from, to, by);
            if moved.is_empty() {
                moved.push(Point { step: 0.0, value: self.time().bpm(to as f64) as f32 });
            }
            ops.push(Op::Tempos { points: moved });
        }
        match self.viewing() {
            // what is not in it goes on being where it was
            Some(b) => {
                ops.push(Op::Block { block: b.block, name: None, color: None, len: Some((b.len + if to > from { from.min(b.len) - to.min(b.len) } else { by }).max(1.0)) });
                return ops;
            }
            None => ops.extend(self.ops_to_shift_places(from, to, by)),
        }
        if !self.meters.is_empty() {
            let meters = self.meters.iter().filter(|m| m.step < from || m.step >= to).map(|m| Meter { step: if m.step >= to && m.step > 0.0 { m.step + by } else { m.step }, ..*m }).collect();
            ops.push(Op::Meters { meters });
        }
        if !self.markers.is_empty() {
            let markers = self.markers.iter().filter(|m| m.step < from || m.step >= to).map(|m| Marker { step: if m.step >= to { m.step + by } else { m.step }, ..m.clone() }).collect();
            ops.push(Op::Markers { markers });
        }
        ops
    }
}

fn shift(points: &[Point], from: f32, to: f32, by: f32) -> Vec<Point> {
    points.iter().filter(|p| p.step < from || p.step >= to).map(|p| Point { step: if p.step >= to { p.step + by } else { p.step }, ..*p }).collect()
}

//! Standard MIDI files, in and out: notes, tempo, bars and names.

use crate::arrange::flat;
use crate::catalog::Track;
use crate::ops::Op;
use crate::project::*;
use std::collections::BTreeMap;

const PPQ: u32 = 960;

fn number(out: &mut Vec<u8>, n: u32) {
    for shift in [21, 14, 7] {
        if n >> shift > 0 {
            out.push((n >> shift & 127) as u8 | 128);
        }
    }
    out.push((n & 127) as u8);
}

fn chunk(out: &mut Vec<u8>, mut events: Vec<(u32, u8, Vec<u8>)>) {
    // where they coincide, first the ends
    events.sort_by_key(|e| (e.0, e.1));
    let mut data = Vec::new();
    let mut last = 0;
    for (at, _, bytes) in events {
        number(&mut data, at - last);
        data.extend(bytes);
        last = at;
    }
    data.extend([0, 0xff, 0x2f, 0]);
    out.extend(b"MTrk");
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(data);
}

fn meta(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0xff, kind];
    number(&mut out, data.len() as u32);
    out.extend(data);
    out
}

pub fn write(project: &Project) -> Vec<u8> {
    let heard = project.heard();
    let project = &*heard;
    let tick = |step: f32| (step.max(0.0) as f64 * PPQ as f64 / 4.0).round() as u32;
    let tracks: Vec<&Module> = project.modules.iter().filter(|m| m.spec().track == Track::Notes && !m.clips.is_empty()).collect();
    let mut out = b"MThd\0\0\0\x06\0\x01".to_vec();
    out.extend((tracks.len() as u16 + 1).to_be_bytes());
    out.extend((PPQ as u16).to_be_bytes());
    let time = project.time();
    let bpm = |bpm: f64| meta(0x51, &((60_000_000.0 / bpm) as u32).to_be_bytes()[1..]);
    let mut first = vec![(0, 1, bpm(time.bpm(0.0)))];
    for pair in project.tempos.windows(2) {
        // a ramp goes in steps of a sixteenth
        let (from, to) = (pair[0].step, pair[1].step);
        let n = if pair[0].value == pair[1].value { 1 } else { (to - from).ceil().max(1.0) as u32 };
        first.extend((0..n).map(|i| from + i as f32).map(|s| (tick(s), 1, bpm(time.bpm(s as f64)))));
    }
    first.extend(project.tempos.last().map(|p| (tick(p.step), 1, bpm(p.value as f64))));
    for m in &project.meters {
        first.push((tick(m.step), 1, meta(0x58, &[m.beats, m.unit.ilog2() as u8, 24, 8])));
    }
    for m in &project.markers {
        first.push((tick(m.step), 1, meta(0x06, m.name.as_bytes())));
    }
    chunk(&mut out, first);
    let mut melodic = (0..16u8).filter(|c| *c != 9).cycle();
    for m in tracks {
        let channel = if m.kind == "pads" || crate::modules::kit_of(m).is_some() { 9 } else { melodic.next().unwrap_or(0) };
        let mut events = vec![(0, 0, meta(3, m.title().as_bytes()))];
        for c in m.clips.iter().filter(|c| !c.mute) {
            for n in flat(c) {
                let (from, to) = (tick(c.start + n.step), tick(c.start + n.step + n.len));
                events.push((from, 2, vec![0x90 | channel, n.pitch, (n.vel * 127.0).round().clamp(1.0, 127.0) as u8]));
                events.push((to.max(from + 1), 1, vec![0x80 | channel, n.pitch, 64]));
            }
        }
        chunk(&mut out, events);
    }
    out
}

/// What there is in a file: each track is one channel of one of its tracks.
#[derive(Debug, Default, PartialEq)]
pub struct Song {
    pub tempos: Vec<Point>,
    pub meters: Vec<Meter>,
    pub markers: Vec<Marker>,
    pub tracks: Vec<Part>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    /// From 0; 9 is that of the drums.
    pub channel: u8,
    pub notes: Vec<Note>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (a, b) = self.0.split_at_checked(n).ok_or("the MIDI file is cut")?;
        self.0 = b;
        Ok(a)
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn number(&mut self) -> Result<u32, String> {
        let mut n = 0;
        for _ in 0..4 {
            let b = self.byte()?;
            n = n << 7 | (b & 127) as u32;
            if b < 128 {
                return Ok(n);
            }
        }
        Err("the MIDI file has a number that does not end".into())
    }
}

pub fn read(data: &[u8]) -> Result<Song, String> {
    let mut r = Reader(data);
    if r.take(4)? != b"MThd" {
        return Err("this is not a MIDI file".into());
    }
    let size = u32::from_be_bytes(r.take(4)?.try_into().expect("four bytes")) as usize;
    let head = r.take(size)?;
    if size < 6 {
        return Err("the MIDI file has no head".into());
    }
    let division = u16::from_be_bytes([head[4], head[5]]);
    if division & 0x8000 != 0 || division == 0 {
        return Err("the MIDI file counts in frames and not in beats".into());
    }
    let step = |tick: u64| (tick as f64 * 4.0 / division as f64) as f32;
    let mut song = Song::default();
    while r.0.len() >= 8 {
        let kind = r.take(4)?;
        let size = u32::from_be_bytes(r.take(4)?.try_into().expect("four bytes")) as usize;
        // many files say more than what they have
        let size = size.min(r.0.len());
        let mut t = Reader(r.take(size)?);
        if kind != b"MTrk" {
            continue;
        }
        let mut now = 0u64;
        let mut running = 0u8;
        let mut name = String::new();
        let mut parts: BTreeMap<u8, Vec<Note>> = BTreeMap::new();
        let mut down: Vec<(u8, u8, u64, u8)> = Vec::new();
        while !t.0.is_empty() {
            now += t.number()? as u64;
            let mut status = t.byte()?;
            let mut data = None;
            if status < 128 {
                (data, status) = (Some(status), running);
            }
            if status < 128 {
                return Err("the MIDI file has data without a message".into());
            }
            match status {
                0xff => {
                    let kind = t.byte()?;
                    let n = t.number()? as usize;
                    let data = t.take(n)?;
                    let text = || String::from_utf8_lossy(data).trim().chars().take(48).collect::<String>();
                    match (kind, data) {
                        (0x2f, _) => break,
                        (3, _) => name = text(),
                        (6, _) => song.markers.push(Marker { step: step(now), name: text() }),
                        (0x51, [a, b, c]) => {
                            let micros = u32::from_be_bytes([0, *a, *b, *c]).max(1);
                            song.tempos.push(Point { step: step(now), value: (60_000_000.0 / micros as f64) as f32 });
                        }
                        (0x58, [beats, unit, ..]) if *beats > 0 && *unit <= 4 => song.meters.push(Meter { step: step(now), beats: (*beats).min(32), unit: 1 << unit }),
                        _ => {}
                    }
                }
                0xf0 | 0xf7 => {
                    let n = t.number()? as usize;
                    t.take(n)?;
                }
                _ => {
                    running = status;
                    let a = match data {
                        Some(a) => a,
                        None => t.byte()?,
                    };
                    let b = if matches!(status >> 4, 0xc | 0xd) { 0 } else { t.byte()? };
                    let channel = status & 15;
                    if matches!(status >> 4, 8 | 9) {
                        if let Some(i) = down.iter().position(|d| (d.0, d.1) == (channel, a)) {
                            let (_, pitch, since, vel) = down.remove(i);
                            let len = step(now) - step(since);
                            parts.entry(channel).or_default().push(Note { step: step(since), pitch, len: len.max(0.05), word: Default::default(), hand: None, vel: vel as f32 / 127.0 });
                        }
                        if status >> 4 == 9 && b > 0 {
                            down.push((channel, a & 127, now, b));
                        }
                    }
                }
            }
        }
        let many = parts.len() > 1;
        for (channel, mut notes) in parts {
            notes.sort_by(|a, b| a.step.total_cmp(&b.step).then(a.pitch.cmp(&b.pitch)));
            let name = if many || name.is_empty() { format!("{name} {}", channel + 1).trim().to_string() } else { name.clone() };
            song.tracks.push(Part { name, channel, notes });
        }
    }
    Ok(song)
}

impl Project {
    /// Puts a MIDI file in the song from a step on, with an instrument for each
    /// track. If the song was empty, it also takes its tempo and its bars.
    pub fn ops_to_import(&self, song: &Song, at: f32) -> Vec<Op> {
        let mut ops = Vec::new();
        let mut now = self.clone();
        if self.end() == 0.0 {
            match song.tempos.as_slice() {
                [] => {}
                [one] => ops.push(Op::Tempo { bpm: one.value }),
                many => {
                    // they jump: a point where each one ends and another where it starts
                    let mut points: Vec<Point> = Vec::new();
                    for p in many {
                        points.extend(points.last().copied().map(|l| Point { step: p.step, value: l.value }));
                        points.push(*p);
                    }
                    points.truncate(4000);
                    ops.push(Op::Tempos { points });
                }
            }
            if song.meters.iter().any(|m| (m.beats, m.unit) != (4, 4)) {
                ops.push(Op::Meters { meters: song.meters.iter().take(1000).copied().collect() });
            }
            if !song.markers.is_empty() {
                ops.push(Op::Markers { markers: song.markers.iter().take(1000).cloned().collect() });
            }
            // a block has none of them, and the notes come all the same
            ops.retain(|op| now.apply(std::slice::from_ref(op)).is_ok());
        }
        let bars = now.bars();
        for part in song.tracks.iter().filter(|p| !p.notes.is_empty()) {
            let mut new = now.ops_to_add(if part.channel == 9 { "drums" } else { "twin" });
            let Some(Op::Add { id, .. }) = new.first() else { continue };
            let id = id.clone();
            new.push(Op::Track { id: id.clone(), name: Some(part.name.clone()), color: None, groove: None });
            // up to a clip each 64 bars, which can be handled
            let end = part.notes.iter().map(|n| n.step + n.len).fold(0.0, f32::max);
            let (mut from, mut clip) = (bars.around(part.notes[0].step as f64).0 as f32, 1);
            while from < end {
                let to = bars.step(bars.place(from as f64).0 - 1 + 64) as f32;
                let notes: Vec<Note> = part.notes.iter().filter(|n| n.step >= from && n.step < to).map(|n| Note { step: n.step - from, ..*n }).take(4096).collect();
                if !notes.is_empty() {
                    let last = notes.iter().map(|n| n.step).fold(0.0, f32::max) + from;
                    let stop = bars.around((last as f64).max(end.min(to) as f64 - 0.01)).1 as f32;
                    new.push(Op::Clip { id: id.clone(), clip, start: Some(at + from), len: Some(stop.min(to) - from), cycle: None, notes: Some(notes), audio: None });
                    clip += 1;
                }
                from = to;
            }
            if now.apply(&new).is_ok() {
                ops.extend(new);
            }
        }
        ops
    }
}

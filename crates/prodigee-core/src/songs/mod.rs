//! Whole songs that come with the program, to hear what it can do and to see
//! how it is done: they are written with the same operations as any other.

use crate::analysis::render;
use crate::ops::Op;
use crate::project::{OUT, Project};
use crate::take::{Take, Takes};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

mod lanterns;
mod neon;
mod table;
mod velvet;

pub struct DemoSong {
    pub name: &'static str,
    pub about: &'static str,
    /// It takes a moment: it makes its own samples, or reads those of the library.
    pub make: fn() -> (Project, Takes),
}

pub const SONGS: &[DemoSong] = &[
    DemoSong { name: "Neon weather", about: "Electronic, 126 bpm: big saws, a voice in pieces, a vocoder, and everything that breathes with the kick", make: neon::song },
    DemoSong { name: "Seven lanterns", about: "Acoustic and orchestral, in seven: felt piano, flute, strings of a network, choirs, an organ and big drums, in 7.1.4", make: lanterns::song },
    DemoSong { name: "A place at the table", about: "One tune from hand to hand with the recorded instruments: a piano, a café, a square, an orchestra, a band, and all of them at once", make: table::song },
    DemoSong { name: "Velvet engine", about: "A low riff of keys through a fuzz, and the synthesizers of a night drive: from a whisper under water to a wall of everything, with somebody who sings it in Spanish", make: velvet::song },
];

/// Step, key, length and velocity.
type N = (f32, u8, f32, f32);

#[derive(Default)]
struct Song {
    ops: Vec<Value>,
    takes: Takes,
    clips: HashMap<String, u32>,
}

impl Song {
    /// `preset` can be empty; the parameters go over it.
    fn add(&mut self, kind: &str, id: &str, preset: &str, params: Value) {
        self.ops.push(json!({"op": "add", "kind": kind, "id": id}));
        if !preset.is_empty() {
            self.ops.push(json!({"op": "preset", "id": id, "name": preset}));
        }
        self.set(id, params);
    }

    fn set(&mut self, id: &str, params: Value) {
        self.ops.push(json!({"op": "set", "id": id, "params": params}));
    }

    /// Cables, as `a.out>b.in`, with spaces between them.
    fn wire(&mut self, cables: &str) {
        for cable in cables.split_whitespace() {
            let (from, to) = cable.split_once('>').expect("tested");
            self.ops.push(json!({"op": "connect", "from": from, "to": to}));
        }
    }

    /// The sound goes through all of these, in order.
    fn chain(&mut self, ids: &str) {
        let ids: Vec<_> = ids.split_whitespace().collect();
        for pair in ids.windows(2) {
            self.wire(&format!("{}.out>{}.in", pair[0], pair[1]));
        }
    }

    /// With a `cycle` over 0 the notes repeat until the end of the clip. What starts
    /// after the end is left out.
    fn clip(&mut self, id: &str, name: &str, start: f32, len: f32, cycle: f32, notes: &[N]) {
        let clip = self.clips.entry(id.into()).or_default();
        *clip += 1;
        let notes: Vec<_> = notes.iter().filter(|n| n.0 < if cycle > 0.0 { cycle } else { len }).map(|&(step, pitch, len, vel)| json!({"step": step, "pitch": pitch, "len": len, "vel": vel})).collect();
        self.ops.push(json!({"op": "clip", "id": id, "clip": *clip, "start": start, "len": len, "cycle": cycle, "notes": notes}));
        self.ops.push(json!({"op": "mark", "id": id, "clip": *clip, "name": name}));
    }

    /// The last clip of a singer says this.
    fn says(&mut self, id: &str, text: &str) {
        self.ops.push(json!({"op": "sing", "id": id, "clip": self.clips[id], "text": text}));
    }

    fn sound(&mut self, id: &str, name: &str, start: f32, len: f32, take: &str, gain: f32) {
        let clip = self.clips.entry(id.into()).or_default();
        *clip += 1;
        self.ops.push(json!({"op": "clip", "id": id, "clip": *clip, "start": start, "len": len, "audio": {"take": take, "gain": gain}}));
        self.ops.push(json!({"op": "mark", "id": id, "clip": *clip, "name": name}));
    }

    fn moves(&mut self, id: &str, param: &str, points: &[(f32, f32)]) {
        let points: Vec<_> = points.iter().map(|(step, value)| json!({"step": step, "value": value})).collect();
        self.ops.push(json!({"op": "automate", "id": id, "param": param, "points": points}));
    }

    fn color(&mut self, color: u8, ids: &str) {
        for id in ids.split_whitespace() {
            self.ops.push(json!({"op": "track", "id": id, "color": color}));
        }
    }

    /// What `id` sounds like in a small song of its own, to be used as a sample.
    fn record(&mut self, name: &str, id: &str, song: Song, steps: f32, tail: f32, shape: impl Fn(Take) -> Take) {
        let (project, takes) = song.done();
        let mut r = render(&project, &takes, 48000.0, 0.0, steps, tail, &[id]);
        let [left, right] = r.tracks.remove(id).expect("tested");
        self.takes.insert(name.into(), Arc::new(shape(Take::of(48000.0, &left, &right).normalized(-3.0))));
    }

    fn done(mut self) -> (Project, Takes) {
        let ops: Vec<Op> = self.ops.into_iter().map(|op| serde_json::from_value(op).expect("tested")).collect();
        let mut project = Project::default();
        project.apply(&ops).expect("tested");
        for op in &ops {
            if let Op::Sing { id, clip, text } = op {
                assert_eq!(project.spare_syllables(id, *clip, text), Some(0), "{text}");
            }
        }
        project.apply(&[Op::Move { id: OUT.into(), index: usize::MAX }]).expect("the output is always there");
        crate::library::fill(&project, &mut self.takes);
        (project, self.takes)
    }
}

/// The same notes `by` steps later, `up` semitones higher.
fn moved(notes: &[N], by: f32, up: i32) -> Vec<N> {
    notes.iter().map(|&(s, p, l, v)| (s + by, (p as i32 + up) as u8, l, v)).collect()
}

fn hits(pitch: u8, vel: f32, steps: &[f32]) -> Vec<N> {
    steps.iter().map(|s| (*s, pitch, 0.5, vel)).collect()
}

/// Each chord lasts `each` steps.
fn chords(each: f32, vel: f32, chords: &[&[u8]]) -> Vec<N> {
    chords.iter().enumerate().flat_map(|(i, c)| c.iter().map(move |p| (i as f32 * each, *p, each - 0.25, vel))).collect()
}
